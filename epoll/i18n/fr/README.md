# hio_epoll

Backend Linux basé sur la disponibilité pour le runtime hio. Il porte une boucle d'événements mono-cœur sur un unique descripteur `epoll` et fournit le réveil inter-threads, la topologie et l'horloge, la gestion de disponibilité des sockets, TCP, UDP, sockets de domaine Unix, opérations fichiers, écoute de signaux et envoi via `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) peut être utilisé directement, ou servir de repli en mode automatique lorsque le noyau ne prend pas en charge `io_uring` (par exemple, en deçà de la version 5.1) ou lorsque les permissions du conteneur sont restreintes. Les deux partagent le même ensemble de types publics et le contrat de pilote [hio_trait](https://docs.rs/hio_trait) ; les protocoles de niveau supérieur n'ont pas à connaître le backend réel.

`epoll` ne peut pas piloter les fichiers réguliers ; les appels impliquant le disque sont délégués à un pool de threads partagé, démarré à la demande, et les événements d'achèvement reviennent à la boucle d'événements via le réveil.

## Caractéristiques principales

- Boucle d'événements mono-descripteur : `epoll_create1` crée la boucle, `epoll_pwait2` récolte la disponibilité avec un délai en nanosecondes (sur les anciens noyaux, repli sur `epoll_wait` en arrondissant à la milliseconde supérieure), au maximum 128 événements par cycle, 32 emplacements conservés après réclamation au repos.
- Déclenchement sur front : lors de l'adoption d'un socket, un intérêt de lecture `EPOLLIN | EPOLLET | EPOLLRDHUP` est enregistré une seule fois ; le front de lecture ne signale que de véritables transitions d'état. `EPOLLET` s'applique par élément d'inscription et non par bit d'événement ; l'intérêt d'écriture `EPOLLOUT` est donc également déclenché sur front : il est fusionné dans la même inscription lors de la première suspension de l'émetteur et y reste de manière permanente. Par la suite, à chaque écriture rencontrant `EAGAIN`, le noyau signale un nouveau front d'écriture disponible ; en régime permanent, la suspension d'écriture ne génère plus de `EPOLL_CTL_MOD`. Pour chaque socket, le motif d'intérêt déjà déclaré au noyau est conservé en mémoire et l'inscription n'est modifiée que lors du premier armement ; en cas d'échec de modification, le bit de disponibilité en cache est effacé et l'erreur est transmise à l'attente suivante, sans jamais être traitée comme une disponibilité.
- Garde de cache de disponibilité côté lecture : une lecture inférieure à la capacité du tampon prouve que le socket est vidé, `RD_READY` / `RD_ASSUMED` sont immédiatement effacés et la réception suivante s'arrête à `epoll_pwait2` ; une lecture remplissant la fenêtre entière conserve les bits de cache, le noyau en front ne re-signale pas le même état de lisibilité et ces bits permettent à la réception suivante de pénétrer directement dans le noyau sans rester bloquée indéfiniment. Un résultat de zéro octet (demi-fermeture du pair) conserve également les bits de cache, et les lectures ultérieures continuent de retourner 0 directement. La documentation du module spécifie cette invariante « vidange jusqu'à `EAGAIN` ou conservation pleine fenêtre ».
- Cache de disponibilité et vérification par génération : l'enceinte de gestionnaire partage le `Sock` du moteur [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) et détient directement un `Rc<SockReady>` ; le chemin critique lit le bit en cache sans emprunter le pilote ni interroger une table. `SockReadyTable` vérifie la génération du `ReadyKey` pour chaque emplacement, de sorte qu'un événement noyau tardif ne touchera pas un emplacement déjà libéré ou réutilisé.
- Isolation de la demi-fermeture et des erreurs périmées : `EPOLLRDHUP` est enregistré comme `RD_EOF`, indiquant uniquement la fermeture du côté écriture par le pair, sans réveiller les attendus d'écriture ; à la rencontre de `WouldBlock`, les bits de cache et le `RD_ERR` périmé sont effacés, et toute erreur encore présente est signalée par le prochain `EPOLLERR`.
- Envoi sans signal : tous les chemins `send` portent `MSG_NOSIGNAL`, une réinitialisation du pair est renvoyée sous forme d'erreur, sans émettre `SIGPIPE`.
- Interrogation des sockets : lorsque `DriverCfg.net_busy_poll_us` est non nul, les sockets adoptés (y compris `sock_from_std_tcp` / `sock_from_std_udp`) reçoivent `SO_BUSY_POLL` en une seule passe, et `SO_INCOMING_CPU` est défini sur le cœur du thread appelant, afin de conserver l'interruption logicielle de réception sur ce même cœur. Si le noyau ne prend pas en charge ou refuse l'une de ces options, le chemin d'interruption par défaut est conservé et l'adoption réussit quand même.
- Réveil inter-threads : `EpollWake` est constitué d'un `eventfd` et d'un `AwakeFlag` partagé. Tant que la boucle cible est active, seul le drapeau est positionné ; l'écriture du compteur n'intervient que juste avant la mise en veille. Après la fermeture de la boucle, le réveil est une opération nulle.
- Cycle propre sans emprunt : l'état d'armement des signaux est mis en cache dans `EpollDriver` ; en l'absence d'écoute, le cycle entier ignore l'emprunt de l'état de signaux. Les quatre files de libération différée thread-locales sont d'abord testées pour le vide ; sur un cycle vide, aucune dégradation en référence faible ni emprunt de file n'est effectué.
- Réutilisation de table d'emplacements par génération : les emplacements d'écoute de répertoires / processus / descripteurs bruts et de surveillance des montages sont gérés par `GenSlab` de [hio_slab](https://docs.rs/hio_slab), localisés en O(1) par index et génération ; un événement du noyau en retard ne peut pas toucher un emplacement libéré ou réutilisé.
- Inscription permanente partagée pour la surveillance : la surveillance de répertoires propre au pilote partage un descripteur `inotify` ; celui-ci est enregistré une seule fois lors de la première utilisation, puis seuls les intérêts one-shot sont réarmés, sans ajout ni suppression d'inscription noyau après la fin de l'attente. `LinuxDirWatch` externe enregistre son propre descripteur dans un emplacement indépendant à chaque attente ; la fermeture entraîne sa libération avec le descripteur, et chaque instance concurrente dispose de son propre waker. La file de libération différée porte la propriété du descripteur, si bien qu'une désinscription tardive ne supprimera pas par erreur une nouvelle inscription réutilisant le même numéro.
- Réutilisation du socle partagé : [hio_posix](https://docs.rs/hio_posix) fournit le pool de threads fichiers et les utilitaires socket, [hio_linux_sys](https://docs.rs/hio_linux_sys) fournit la topologie, l'horloge, le moteur de signaux, le balayage de répertoires par lot, la création de processus, la mémoire partagée, l'écoute de fichiers et la sonde de descripteurs bruts ; les deux backends Linux partagent la même implémentation.
- Zéro copie dans le noyau : lorsque `fs` et `tcp` sont activés simultanément, `SendFileHost` est implémenté pour acheminer des intervalles de fichiers vers un socket orienté flux via `libc::sendfile` ; la limite par appel est définie par `TRANSFER_MAX` de ce hook (1 MiB). Avant chaque bloc, le bit d'écriture disponible est vérifié dans le cache ; la suspension n'intervient que si la disponibilité n'est pas encore atteinte. Une fois le tampon d'envoi saturé, la transmission reprend au prochain cycle de disponibilité d'écriture.
- Destruction synchrone : le `Drop` de `EpollSock` désenregistre l'intérêt, restitue l'emplacement, ferme le descripteur et réveille les tâches en attente, de manière sûre vis-à-vis de l'annulation sur le thread appelant ; `EpollFile` partage le descripteur via `Rc<OwnedFd>`, chaque opération en cours détient un cloné, et le dernier détenteur le ferme. Les niveaux supérieurs abandonnent simplement les poignées via `sock_drop` / `file_drop` par défaut, sans distribution de tâches.
- Tranches de fonctionnalités orthogonales : `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` sont chacune pilotées par une option, introduisant les primitives correspondantes à la demande ; les cibles non Linux restent compilables.

## Garde de fonctionnalités

- Fonctionnalité vide par défaut : `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (active en même temps `hio_posix/net`, `hio_reactor/net`, `hio_buf`) : `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, état de disponibilité des sockets et `NetDriver` / `NetStdDriver`
- `tcp` (active en même temps `net`, `hio_posix/tcp`, `hio_reactor/tcp`) : implémentation de `TcpDriver`, envoi/réception par vecteurs, réception gérée avec location de blocs par classe de taille adaptative
- `udp` (active en même temps `net`, `hio_posix/udp`, `hio_reactor/udp`) : implémentation de `UdpDriver`, envoi/réception par lots, envoi/réception ECN et envoi segmenté
- `uds` (active en même temps `net`, `hio_posix/uds`, `hio_reactor/uds`) : implémentation de `UdsDriver`, sockets par chemin et par espace de noms abstrait
- `fs` (active en même temps `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`) : `EpollFile`, `FsDriver`, `FsExtDriver`, partage du moteur [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (active en même temps `hio_linux_sys/ktls`) : lorsque `tcp` est également activé, `EpollSock` implémente `AsKtlsFd`, `ktls_supported` rapporte le résultat de la détection, `install_ktls` installe les clés d'envoi/réception via `install_ktls_stream`
- `signal` (active en même temps `hio_posix/signal`, `hio_linux_sys/signal`) : `SignalDriver`, le descripteur de signal étant `LinuxSignal` de hio_linux_sys
- `shm` (active en même temps `hio_linux_sys/shm`) : `ShmDriver` et `EpollShm`
- `proc` (active en même temps `hio_linux_sys/proc`) : `ProcSpawnDriver`, `proc_spawn` et `proc_kill`
- `tty` (active en même temps `hio_posix/tty`) : `TtyDriver` et `EpollRawGuard`
- `watch` (active en même temps `hio_linux_sys/watch`) : `WatchDriver`, surveillance de répertoires, attente de sortie de processus, attente de descripteurs bruts et surveillance de la table de montage `EpollMountWatch`

Lorsque `fs` et `tcp` sont activés simultanément, `EpollDriver` implémente en plus `SendFileHost` et `SendFileDriver`.

## Organisation des fichiers

- `src/lib.rs` : organisation des modules, gardes de fonctionnalités et exports publics racine du crate.
- `src/epoll/` : `EpollPlatform`, `EpollDriver`, boucle d'événements `epoll`, état partagé de disponibilité `ReactorInner`, vidage auxiliaire et file de différations `hio_slab::DeferQueue` (changements d'intérêt en écriture, libération de sockets/écouteurs).
- `src/wake.rs` : `EpollWake` composé de `eventfd` et `AwakeFlag`.
- `src/net.rs` : `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implémentation de `ReactorHost`, transfert de `NetDriver` / `NetStdDriver` vers le moteur partagé, et garde de cache de disponibilité côté lecture (`note_stream_read`).
- `src/tcp.rs` : transfert de `TcpDriver` et envoi vectoriel `MSG_NOSIGNAL` de `StreamVecHost`.
- `src/udp.rs` : transfert de `UdpDriver` et repli paquet par paquet de `UdpBatchHost`.
- `src/uds.rs` : transfert de `UdsDriver` ; l'encodage des chemins et de l'espace de noms abstrait est assuré par le moteur partagé.
- `src/fs.rs` : poignée opaque `EpollFile`, liaison `FsBlockHost` et transfert de `FsDriver` ; les opérations génériques sont fournies par `hio_fsblock::op`.
- `src/fs_ext.rs` : `FsExtDriver`, lecture/écriture vectorielle, verrouillage d'intervalle, liens et horodatage.
- `src/fs_bulk.rs` : délègue le balayage de répertoires par lot et la consultation d'informations de volume de hio_linux_sys au pool de disque.
- `src/signal.rs` : `SignalDriver`, rattaché à la table d'enregistrement de signaux de niveau processus de hio_linux_sys.
- `src/watch.rs` : `WatchDriver` et table de jetons d'emplacements basée sur `GenSlab` ; attente de répertoires, de fin de processus et de descripteurs bruts.
- `src/mount.rs` : la table de montage écoute `EpollMountWatch` et une table de slots de montage fondée sur `GenSlab` ; chaque attente multiplexée sur un même écouteur dispose d'un enregistrement propre dans une `hio_slab::wait::WaitSet` ; l'annulation ne supprime que l'attente elle-même, et l'arrivée d'un événement réveille toutes les attentes encore actives。
- `src/proc.rs` : `ProcSpawnDriver`, lié à l'implémentation de création de processus de hio_linux_sys.
- `src/shm.rs` : `ShmDriver` et `EpollShm`.
- `src/splice.rs` : implémentation de `SendFileHost`, plafond de 1 MiB par appel et un seul `libc::sendfile` ; `SendFileDriver` redirige vers le squelette partagé `send_file_range`, les réessais et le backoff étant gérés par hio_reactor.
- `src/net_ext.rs` : réglage des sockets et export de poignées natives de `NetExtDriver`.
- `src/uds_pass.rs` : passage multi-descripteurs, `MAX_PASS_FD` et utilitaires d'envoi/réception fournis par le moteur partagé.
- `src/tty.rs` : mode brut du terminal et lecture/écriture de la taille.
- `tests/unit/` : `net.rs`, `mount.rs`, `watch.rs` et `epoll.rs` couvrent le pilotage par disponibilité, les tables de slots et les files de différations ; les tests intégrés sont situés à la racine de `tests/`.
- La topologie et l'horloge sont fournies par hio_linux_sys, ce crate ne les ré-exporte pas.

## Utilisation et interfaces

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Un autre thread peut cloner EpollWake puis appeler wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Pilote de base et réveil inter-threads

- `EpollPlatform` implémente `Platform` : `probe_topo` renvoie `LinuxTopo` de hio_linux_sys, `new_driver` crée un `Rc<EpollDriver>` lié au thread courant et un `EpollWake` clonable inter-threads. `EpollDriver::new` est privée, la construction passe par cet unique point d'entrée.
- `EpollDriver` implémente `IoDriver` : `flush_submit` (le modèle de disponibilité n'a pas de file de soumission, renvoie le nombre de livraisons de signaux verrouillées ce cycle), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (renvoie le descripteur `epoll`) et `local_wake`.
- `EpollDriver::cfg()` renvoie le `DriverCfg` effectif : les paramètres sont validés avant la construction ; `SqPoll`, `IoPoll` et `napi` sont normalisés en attente par interruption ; le budget de busy-polling des sockets et `setup_tier` sont laissés en l'état ; `register_aux_drain` enregistre un hook d'évacuation auxiliaire par référence faible ; une fois `fs` activé, `fs_pool_started` et `fs_pool` signalent respectivement et démarrent le pool de disques de la boucle courante。
- `EpollWake` implémente `RemoteWake`, `wake` peut être appelé depuis n'importe quel thread. La poignée est générée par `new_driver`, les clonés partagent le même `eventfd` ; après fermeture de la boucle, l'appel devient une opération nulle.
- `hio_posix::aux::AuxDrain::drain` renvoie le nombre d'entrées traitées ce cycle. `submit_wait` vide une fois les sources enregistrées avant la mise en veille et une fois au retour ; les entrées poussées par les threads principaux n'ont pas à attendre le minuteur.

### Topologie et horloge

- `LinuxTopo` de hio_linux_sys implémente `Topology`, lit les CPU logiques autorisés et fournit `pin_current` et `pin_verify` pour la fixation sur cœur.
- `LinuxClock` de hio_linux_sys implémente `Clock`, `now_ns` lit l'horloge monotone ; `mono_now_ns` renvoie l'horodatage en nanosecondes de la même horloge.
- `platform::IS_NATIVE` indique si la construction actuelle cible la plateforme Linux.

### Sockets et tampons

Nécessite la fonctionnalité `net`.

- `UnboundSock` encapsule un descripteur non encore rattaché à une boucle, implémente `AsRawFd` et `AsFd`, permet de consulter la famille et le type de protocole via `domain` et `sock_type`, et se déplace par valeur vers le cœur cible.
- `EpollSock` est un socket adopté par la boucle, offrant `raw_fd`, `domain`, `sock_type` et `AsRawFd`. Ce type n'est pas clonable inter-threads ; après fermeture, `raw_fd` renvoie `-1`.
- `EpollBufPool` et `EpollManagedBuf` sont respectivement des alias de types de `ManagedBufPool` et `ManagedBuf` dans [hio_buf](https://docs.rs/hio_buf), partageant la même implémentation que les autres backends.
- `EpollDriver` implémente `NetDriver` : `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` et `sock_drop` par défaut ; implémente également `NetStdDriver`, offrant `sock_from_std_tcp` et `sock_from_std_udp`.
- Les nouveaux descripteurs sont uniformément configurés en non-bloquant avec `FD_CLOEXEC`, et les options telles que la réutilisation d'adresse, les tampons d'envoi/réception et `IPV6_V6ONLY` sont appliquées selon `SockCfg`.

### TCP et envoi de fichiers

Nécessite la fonctionnalité `tcp`.

- `EpollDriver` implémente `TcpDriver` : `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` et `tcp_shutdown`.
- `tcp_connect_with` achève d'abord la connexion normale puis envoie le premier paquet ; la connexion asynchrone utilise la disponibilité d'écriture comme signal et distingue succès et refus via `SO_ERROR`.
- `tcp_recv_managed` ne s'appuie que sur la disponibilité de lecture fournie par le noyau et loue des blocs du pool selon une classe de taille adaptative de 3 bits par socket (K1/K2/K4/K16/K64, initiale K4) : montée d'un niveau lorsque la capacité du bloc est atteinte, décrue après lectures courtes consécutives, `EAGAIN` maintient le niveau. Le chemin chaud n'appelle plus `FIONREAD` ni ne nécessite de `MSG_PEEK` pour vérifier les fronts périmés ; `FIONREAD` n'est conservé que comme interface de consultation publique `NetExtDriver::sock_fionread`.
- La réception vectorielle utilise `readv`, l'envoi vectoriel utilise `sendmsg` avec `MSG_NOSIGNAL` ; jusqu'à 16 `iovec` sont placés sur la pile, au-delà ils sont transférés sur le tas et limités par `UIO_MAXIOV`. `tcp_send_zc` n'a pas de chemin zéro copie sous `epoll`, il est identique à `tcp_send`.
- Lorsque `fs` et `tcp` sont activés simultanément, `SendFileDriver::send_file_raw` délègue l'intervalle de fichiers au squelette partagé `send_file_range` ; la validation, l'évitement des bits d'écriture et la classification des erreurs sont gérés par hio_reactor, ce crate n'exécutant qu'un seul `sendfile`. Une longueur nulle renvoie `Ok(0)` avant le prélèvement, `sendfile` interprétant cela comme un envoi jusqu'à la fin du fichier ; la longueur est tronquée selon l'intervalle représentable par `i64`, et un dépassement du décalage n'est signalé qu'en cas de longueur supérieure à zéro.
- Une fois `ktls` activé, l'implémentation `AsKtlsFd` de `EpollSock` expose via `ktls_supported` le résultat en cache de `probe_kernel_tls` ; `install_ktls`, par l'intermédiaire de `install_ktls_stream`, refuse les descripteurs non stream puis installe les clés d'émission et de réception ; le bit de capacité `ktls` d'`EpollDriver` vaut `all(tcp, ktls)` et est faux si `ktls` n'est pas activé。

### Transport UDP

Nécessite la fonctionnalité `udp`.

- `EpollDriver` implémente `UdpDriver` : configuration synchrone `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok` ; envoi/réception asynchrone `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso` ; chemins rapides non bloquants `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- La limite par lot est déterminée par la capacité du lot. L'envoi et la réception par lot tentent d'abord de traiter l'intégralité du lot en un seul appel à `recvmmsg` ou `sendmmsg` ; si le noyau ne les implémente pas, ils reviennent à `recvmsg` et `sendmsg` paquet par paquet.
- `set_gro` active `UDP_GRO` ; `gso_max_seg` sonde une fois la prise en charge de `UDP_SEGMENT` et renvoie la charge utile maximale en fonction de la famille d'adresses (65507 pour IPv4, 65487 pour IPv6) ; en cas d'échec du sondage ou de la réinitialisation, il renvoie 1. `udp_send_gso` regroupe les segments dans un seul `sendmsg` avec `UDP_SEGMENT`, le nombre de segments étant limité par la capacité de segmentation.
- L'adresse de destination d'un socket connecté est vérifiée via le pair mis en cache lors de l'adoption et de `udp_connect` ; l'envoi par lot n'appelle pas `getpeername` à chaque lot ; en cas de non-correspondance, l'envoi est refusé avec `EISCONN`.

### Sockets de domaine Unix

Nécessite la fonctionnalité `uds`.

- `EpollDriver` implémente `UdsDriver` : `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` et `uds_shutdown`, supportant les chemins du système de fichiers et les noms abstraits dont le premier octet est NUL.
- `uds_bind`, en cas de `EADDRINUSE`, sonde d'abord le chemin ; seules les entrées obsolètes encore fichiers socket avec un refus de connexion sont supprimées puis réessayées, les écoutants actifs et les fichiers ordinaires restent intacts.

### Opérations fichiers

Nécessite la fonctionnalité `fs`.

- `EpollFile` fournit `raw_fd`, `AsRawFd` et `Debug`. Après fermeture, `raw_fd` renvoie `-1`.
- `EpollDriver` implémente `FsDriver` : `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` par défaut, ainsi que `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` prend en charge `O_DIRECT` et l'indice de désactivation de cache ; la lecture/écriture positionnée utilise `pread` et `pwrite` sans déplacer le pointeur de fichier partagé ; `SyncMode::Data` et `Barrier` de `file_sync` passent par `fdatasync`, `Full` par `fsync`.
- `EpollDriver` implémente `FsExtDriver` : `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` et `fs_set_time`.

### Signaux

Nécessite la fonctionnalité `signal`.

- `EpollDriver` implémente `SignalDriver`, `Cap::signal` est `POSIX_SUPPORTED`, et fournit `signal_open`, `signal_next` et `signal_close` ; la poignée de signal est `hio_linux_sys::signal::LinuxSignal`, partageant le même enregistrement et le même gestionnaire de signaux de niveau processus que le backend `io_uring`.
- L'état d'armement est mis en cache dans le pilote ; `signal_open` le positionne, `signal_close` et la fermeture de la boucle le rafraîchissent selon l'état réel ; un cycle sans écoute n'emprunte pas l'état de signaux.

### Construction multiplateforme

Sous les cibles non Linux, le corps du crate est vide : les types pilote, réseau, fichiers et signaux n'existent pas. Les espaces de travail supérieurs peuvent ainsi effectuer une compilation et une vérification multiplateformes sous macOS, Windows, etc.
