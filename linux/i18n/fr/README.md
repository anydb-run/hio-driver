# hio_linux

Backend Linux du runtime hio, fournissant à la fois une boucle d'événements de type complétion `io_uring` et une boucle d'événements de type prêt `epoll`, et offrant au cycle d'exécution mononoyau la détection de topologie, l'éveil inter-threads, les slots de fichiers fixes, le TCP, le TLS noyau, le lot UDP avec agrégation de segmentation, les sockets de domaine Unix et les primitives asynchrones de fichiers.

Un même artefact de distribution sélectionne automatiquement le backend selon l'environnement d'exécution : les noyaux récents utilisent `io_uring`, tandis que les noyaux anciens ou les conteneurs restreints replient sur `epoll`. Les deux boucles partagent le même jeu de types publics ; `LinuxDriver` et chaque poignée sont des énumérations de backend à la compilation, la couche protocole n'a pas à connaître l'implémentation réelle.

Les requêtes de type complétion du noyau conservent les tampons et l'état descriptif jusqu'à leur retour, tandis qu'un thread système ordinaire n'appartient à aucune boucle. `hio_linux` fixe les instances de boucle, les slots en vol et le pool de tampons sur un unique noyau de travail ; seule la poignée d'éveil inter-thread `LinuxWake` est partagée. L'éveil privilégie le drapeau atomique partagé ; un noyau de travail du même processus peut injecter directement les événements de complétion via la boucle de messages.

## Caractéristiques principales

- Adaptation automatique au double backend : `LinuxBackend` distingue le mode auto, `io_uring` forcé et `epoll` forcé ; le mode auto stocke le résultat de la détection dans un cache tri-état au niveau du processus (inconnu, disponible, indisponible). En état inconnu, on consulte d'abord `io_uring_disabled` puis crée réellement la boucle ; succès = disponible, refus de capacité = indisponible. En état disponible, on crée directement la boucle ; si elle est désactivée à l'exécution, on bascule en indisponible. En état indisponible, on passe directement à `epoll`. Une pénurie transitoire de ressources déclenche uniquement un repli, sans modifier le cache.
- Échec = repli immédiat : si `io_uring_setup` renvoie `ENOSYS`, `EPERM`, `EACCES` ou `EINVAL`, c'est marqué comme permairement indisponible et on bascule sur `epoll` ; sur un système où `io_uring_disabled=2`, aucune détection n'est effectuée. Les autres erreurs, hors pénurie transitoire, sont remontées telles quelles et non mises en cache.
- Erreur immédiate pour les poignées inter-backend : transmettre un socket ou un fichier de la boucle `epoll` au pilote `io_uring` renvoie `InvalidInput`, sans toucher aux descripteurs appartenant à l'autre boucle.
- Interfaces noyau sans encapsulation : les éléments de file de soumission, de file de complétion et l'en-tête partagé de l'anneau sont mappés octet par octet selon l'ABI du noyau, validés par des assertions de taille et de décalage en temps de compilation, sans passer par de bibliothèque d'encapsulation tierce.
- Négociation progressive des fonctionnalités : l'initialisation de l'anneau rétrograde les drapeaux `EINVAL` selon le niveau de support de la version du noyau ; la sonde des opcodes et l'enregistrement des descripteurs d'anneau sont activés en mode best-effort et repliés sur le chemin générique en cas d'absence.
- Réveil inter-cœurs hybride : `LinuxWake` détient le drapeau d'éveil, un `eventfd` et le descripteur de l'anneau cible ; lorsque le cœur cible n'est pas en veille, aucun appel système n'est déclenché ; entre cœurs de travail, l'envoi par `IORING_OP_MSG_RING` en zéro-handle est privilégié, les threads classiques repliant sur `eventfd`.
- Annulation asynchrone et récupération des orphelins : lorsque `OpFuture` est abandonné dans son état en vol, la propriété du buffer est transférée au contexte du slot et une annulation asynchrone est mise en file ; le buffer, le bloc emprunté au buffer-ring ou le descripteur de réception en cours est libéré après le retour en différé du noyau.
- Attente de soumission unique : le réveil par polling et la soumission tamponnée entrent dans le noyau via un même `submit_and_wait(1, ...)` ; le tour d'attente ne supporte plus de surcoût d'appel système pour la soumission.
- Réutilisation des tampons temporaires : l'ouverture en court chemin et les opérations de dispersion-réunion de petite taille partagent le `ScratchPool` interne au pilote ; le tampon de chemin et la table `iovec` sont réutilisés tour après tour, le recyclage étant throtteulé selon la limite de rétention en cas d'inactivité.
- Recherche de slot unique : un événement de complétement utilise un seul `get_checked_mut` pour valider la génération et acquérir le slot simultanément ; les compléments libérés ou expirés sont directement jetés, sans recherche répétée dans la table.
- Destruction synchrone : `LinuxFile` et `LinuxSock` partagent un `Rc<OwnedFd>` unique ; chaque opération en cours détient un clone ; `Drop` libère en toute sécurité (insensible à l'annulation) via `file_drop` / `sock_drop` par défaut sur le thread appelant, sans mettre de tâche en file d'attente.
- Récupération conditionnelle en cas d'inactivité : `has_dirty_reclaim` n'est positionné à vrai que lorsqu'une page récupérable apparaît dans la slab, qu'un hook de récupération est enregistré, ou que le tampon tamponné dépasse la limite de rétention ; la boucle de veille peut donc bloquer indéfiniment sans tourner à vide.
- Tranches de fonctionnalités orthogonales : `uring`, `poll` et `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` sont chacun pilotés de manière indépendante à la compilation ; sur les cibles non Linux, le crate se compile en bibliothèque vide, garantissant que l'espace de travail supérieur peut effectuer des vérifications multiplateforme.
- Détection du matériel et de l'environnement : la détection de topologie partagée lit la `cpu_capacity` de chaque CPU autorisé au cours d'un même parcours ; l'instantané fournit directement la classification finale Perf/Eff (liste `/sys/devices/cpu_atom/cpus` et valeurs extrêmes de `cpu_capacity` ; en l'absence de toute information, le profil est considéré comme Perf) ; le module `tune` détermine le quota CPU en remontant la chaîne des ancêtres du `cpu.max` du cgroup v2 du processus courant (ou du `cpu.cfs_quota_us` sous le montage v1 `cpu,cpuacct`), et déduit le mode basse consommation des paliers de plateforme ACPI ou de l'état de la batterie ; `ProfileEnv` est assemblé par le constructeur d'exécution de `hio` et ne transporte que la taille de page de base et les préréglages ; quota, basse consommation et instantané de topologie sont intégrés lors de la dérivation de `HardwareProfile`. `probe_eff_cpu_li` fournit la liste des cœurs efficaces au sein d'une même détection, `confine_eff_cpu` restreint les workers bloquants à cet ensemble, `bind_local_numa` définit `MPOL_PREFERRED` sur le nœud NUMA du premier cœur autorisé, et les appelants détenant déjà la topologie utilisent `bind_local_numa_node` pour désigner directement le nœud ; en cas d'absence de support du noyau, de permissions insuffisantes ou de nœud hors limites, la fonction renvoie `false` sans échouer.
- Primitives Linux partagées : la topologie, l'horloge, le moteur de signaux, le balayage de répertoires par lots, la dérivation de processus, la mémoire partagée, la surveillance de fichiers et le TLS noyau sont implémentés de manière centralisée dans [hio_linux_sys](https://docs.rs/hio_linux_sys) ; ce crate se contente de lier les contrats et de réexporter.

## Gates de fonctionnalités

- Fonctionnalités par défaut (`uring`, `poll`) : choix entre les deux backends
- `uring` (active `hio_uring` en conséquence) : boucle de type complétion `io_uring` et constantes d'opcodes de ring bruts de `hio_uring`
- `poll` (active `hio_epoll` en conséquence) : boucle de type disponibilité `epoll`
- `net` (active `hio_posix/net` et `net` pour les deux backends) : `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` partagés par les deux backends ; table de slots de fichiers fixes d'`io_uring`
- `tcp` (active `net`, `hio_posix/tcp` et `tcp` pour les deux backends) : `TcpDriver` ; réception gérée par le ring de buffers d'`io_uring` (y compris recomplétion sur `ENOBUFS`) et `SEND_ZC`, envoi/réception pilotés par la disponibilité `epoll`
- `ktls` (active `hio_linux_sys/ktls` en conséquence) : installation des clés `SOL_TLS` / `TCP_ULP` ; avec `tcp` activé, `LinuxSock` implémente `AsKtlsFd` ; une fois cette fonctionnalité activée, `ktls_supported` rapporte le résultat de la détection et `install_ktls` installe les clés d'envoi et de réception via `install_ktls_stream`
- `udp` (active `net`, `hio_posix/udp` et `udp` pour les deux backends) : `UdpDriver`, envoi/réception par lots, `set_ttl` / `dont_frag_ok` et chemin rapide en rafale non bloquant ; `io_uring` dispose en outre de la segmentation/agrégation GSO/GRO
- `uds` (active `net`, `hio_posix/uds` et `uds` pour les deux backends) : implémentation de `UdsDriver`, connexion, envoi et réception asynchrones pour les chemins `AF_UNIX` et les sockets abstraits
- `fs` (active `hio_posix/fs`, `hio_linux_sys/fs` et `fs` pour les deux backends) : `LinuxFile`, lectures/écritures ciblées via `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, préallocation et gestion de répertoires
- `signal` (active `hio_posix/signal`, `hio_linux_sys/signal` et `signal` pour les deux backends) : `SignalDriver`, `LinuxSignal` ; les deux backends partagent les gestionnaires `sigaction` et les slots de descripteurs de réveil
- `shm` (active `hio_linux_sys/shm` et `shm` pour les deux backends) : `ShmDriver` et `LinuxShm`
- `proc` (active `hio_linux_sys/proc` et `proc` pour les deux backends) : `ProcSpawnDriver`, `proc_spawn` et `proc_kill`
- `tty` (active `hio_posix/tty` et `tty` pour les deux backends) : `TtyDriver` et `PosixRawGuard`
- `watch` (active `hio_linux_sys/watch` et `watch` pour les deux backends) : `WatchDriver`, surveillance de répertoires, attente de sortie de processus, attente de descripteurs bruts et `LinuxMountWatch` / `LinuxMountWatchHandle`

Au moins `uring` ou `poll` doit être activé, sinon la compilation de la cible Linux échoue. Si `fs` et `tcp` sont simultanément activés, `LinuxDriver` implémente en plus `SendFileDriver` : `io_uring` utilise le pool de tuyaux via `splice`, `epoll` utilise `sendfile`.

## Organisation des fichiers

Ce crate ne conserve que la couche de sélection de backend et de poignées portables ; les implémentations des deux boucles d'événements résident dans leurs crates de backend respectifs.

- `src/lib.rs` : organisation des modules, gates de fonctionnalités et exports publics à la racine du crate.
- `src/tune.rs` : types de cœurs P/E et liste des cœurs à efficacité énergétique, quota CPU cgroup, état basse consommation et détection de liaison NUMA locale.
- `src/select/mod.rs` : sélection de `LinuxBackend`, détection unique, et transfert du contrat entre `LinuxDriver` / `LinuxWake` / `LinuxPlatform` et les différentes énumérations de handles ; les macros déclaratives `forward!`, `forward_pair!`, `forward_async_triple!` et autres génèrent les implémentations de transfert selon les variantes.
- `src/select/cache.rs` : cache à trois états de la disponibilité d'`io_uring` au niveau du processus (inconnu, disponible, indisponible), chaque cœur de travail partageant le résultat de la même détection.
- `src/select/fut.rs` : envoi direct du future selon le backend, sans envelopper d'une couche de coroutine, ce qui évite un tour de sondage supplémentaire et une machine à états redondante.
- `src/select/net.rs` : `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` partagés par les deux backends, ainsi que l'installation des clés `AsKtlsFd` de `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs` : relaie les contrats de chaque pilote vers `io_uring` ou `epoll` selon le backend actif.
- La topologie, l'horloge, le moteur de signaux, l'analyse par lots des répertoires, la dérivation de processus, la mémoire partagée, la surveillance des fichiers et le TLS noyau sont implémentés par hio_linux_sys ; la racine du crate ne réexporte que `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` et l'interface kTLS.
- L'implémentation de type complétion `io_uring` (ABI noyau, boucles, annulation, éveil, sockets, boucles de tampons et primitives de fichiers) se trouve dans [hio_uring](https://docs.rs/hio_uring).
- L'implémentation de type prêt `epoll` se trouve dans [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs` : démonstration du réveil inter-threads, de l'opération nulle asynchrone et de la restitution de buffer en cas de délai.

## Utilisation et interfaces

L'exemple complet et exécutable ci-dessous correspond à `examples/wake_cancel.rs` :

```rust
//! Éveil mixte, opération nulle asynchrone et restitution de tampon en dépassement sur une seule boucle d'événements Linux.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Boucle io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Démo d'exécution.
  pub fn run() -> io::Result<()> {
    // Les opérations nulles brutes et les slots en dépassement n'existent que sur le backend de type complétion.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Un thread système ordinaire ne détient pas de boucle, il ne peut donc qu'incrémenter le compteur d'événements.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // L'opération nulle asynchrone est complétée via la même boucle.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Le dépassement conserve le tampon en vie, puis le restitue tel quel à expiration.
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Sélection du backend

- `LinuxBackend::Auto` effectue par défaut une détection automatique : la variable d'environnement `HIO_LINUX_BACKEND` prime, puis lecture de `/proc/sys/kernel/io_uring_disabled`, enfin une vérification par un `io_uring_setup` réel ; la boucle créée avec succès est immédiatement exploitée, sans créer de boucle de sonde supplémentaire.
- `HIO_LINUX_BACKEND` accepte `auto`, `uring`, `io_uring`, `epoll` et `poll` ; toute autre valeur renvoie `InvalidInput`.
- `LinuxDriver::with_backend` permet de forcer explicitement un backend ; si le backend demandé n'a pas été compilé, `Unsupported` est renvoyé.
- `LinuxDriver::backend` renvoie le backend réellement utilisé, `IoUring` ou `Epoll`.
- `LinuxPlatform::new_driver` est équivalent à `LinuxDriver::new`, en mode auto.

### Pilote de base et réveil inter-cœurs

- `LinuxPlatform` implémente `Platform` ; `new_driver` crée un `Rc<LinuxDriver>` lié au thread courant ainsi qu'un `LinuxWake` transmissible inter-threads.
- `LinuxDriver` implémente `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) et fournit `cfg`, `live_slot_cnt`, `as_uring` et `as_epoll`. Les méthodes de type complétion et d'observation de la boucle (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) appartiennent à la boucle concrète et sont appelées après avoir obtenu un `UringDriver` via `as_uring()`.
- `LinuxWake` implémente `RemoteWake` ; `wake` est destiné aux threads ordinaires, `wake_from_core` privilégie l'injection directe via la boucle de messages lorsque le thread appelant détient le pilote et que les deux extrémités sont `io_uring`, sinon repli sur `eventfd`.

### Détection topologique et horloge

- `LinuxTopo` implémente `Topology` ; il lit les CPU système, les nœuds NUMA, les groupes hyperthreaded et les restrictions cpuset/cgroup, et fournit le rattachement par affinité de cœur.
- `LinuxClock` implémente `Clock` ; `mono_now_ns` renvoie un horodatage monotone en nanosecondes.
- `platform::IS_NATIVE` indique si la compilation courante cible la plateforme Linux.

### Sockets génériques et table de fichiers fixés

Nécessite l'activation de la fonctionnalité `net`.

- `UnboundSock` encapsule un descripteur de socket bas niveau non encore lié à une boucle d'événements spécifique (implémente `AsRawFd` et `AsFd`, `domain` / `sock_type` pour consulter la famille et le type de protocole) ; il peut être migré vers le noyau cible via `sock_adopt`.
- `LinuxSock` est composé de variantes `io_uring` ou `epoll`, offrant `raw_fd`, `domain`, `sock_type` et `detach_fd` ; la variante `io_uring` dispose en plus d'un index de slot de fichier fixe `fixed_idx`, qui est automatiquement désenregistré et le descripteur fermé lors de la destruction de la propriété.
- `LinuxBufPool`, `LinuxManagedBuf` et `LinuxManagedBufRaw` fournissent des tampons de réception gérés par arènes de pages, permettent d'observer `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` et `mapped_byte_cnt`, et autorisent l'allocation directe d'une zone via `alloc` (renvoyant un `IoResult`) ; lorsque `tcp` est activé, la variante `io_uring` propose en outre `pbuf_active`, `pbuf_inc` et `enobuf_cnt`. Ces trois observateurs renvoient `None` sur le pool `epoll` (les backends de type prêt n'ont pas de provided buffer ring), tandis que le pool de type complétion renvoie toujours des valeurs concrètes ; la variante `epoll` loue des tampons à la demande, sur indication du noyau concernant le nombre d'octets.
- Les deux backends de `LinuxDriver` implémentent `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` par défaut) ; l'observation de la table de fichiers fixes (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) renvoie zéro sous `epoll`.

### Transport TCP et chiffrement noyau

- Une fois `tcp` activée, `LinuxDriver` implémente `TcpDriver`, couvrant `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (connexion TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` et `tcp_shutdown`.
- Lorsque `tcp` et `ktls` sont activés simultanément, sont exportés `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, les constantes `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` ainsi que la série de structures `TlsCryptoInfo`. La mise en œuvre `AsKtlsFd` de `LinuxSock` rapporte, via `ktls_supported`, le résultat mis en cache de `probe_kernel_tls` ; `install_ktls` injecte les clés d'envoi et de réception après avoir rejeté, via `install_ktls_stream`, tout descripteur non orienté flux.

### UDP en lot et agrégation de segmentation

Nécessite l'activation de la fonctionnalité `udp`.

- `LinuxDriver` implémente `UdpDriver`, incluant la configuration synchrone (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), l'envoi et la réception asynchrones de paquets uniques et par lots (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), ainsi que les chemins rapides non bloquants (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- La limite maximale par lot est déterminée par la capacité du lot ; la charge utile maximale d'un paquet GSO converge, selon la famille de protocoles, à 65 507 octets pour IPv4 et 65 487 octets pour IPv6 natif (en cas d'échec ou de rétrogradation de la sonde `gso_max_seg`, la valeur renvoyée est 1) ; lorsque le noyau ne prend pas en charge `UDP_SEGMENT` ou renvoie une erreur en cas de dépassement, la transmission est automatiquement fractionnée ou bascule vers le chemin `sendmmsg`.

### Sockets de domaine UNIX

Nécessite l'activation de la fonctionnalité `uds`.

- `LinuxDriver` implémente `UdsDriver`, offrant `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` et `uds_shutdown`, avec prise en charge des sockets par chemin et par espace de noms abstrait.

### Opérations de fichiers et envoi zéro-copie

- Avec la fonctionnalité `fs` activée, `LinuxFile` (`raw_fd` et `AsRawFd`) est exporté ; `LinuxDriver` implémente `FsDriver` : `Cap::direct_io` étant vrai, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (sous `io_uring`, `SyncMode::Data` et `SyncMode::Barrier` passent par `IORING_FSYNC_DATASYNC`, sous `epoll` l'équivalent est `fdatasync`, `SyncMode::Full` passe par `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` par défaut, ainsi que `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Si `fs` et `tcp` sont simultanément activés, `LinuxDriver` implémente `SendFileDriver::send_file_raw` : `io_uring` met en cache un couple de tuyaux par noyau et transporte asynchronement des plages de fichiers vers le socket en mode flux via `splice` ; `epoll` utilise `sendfile(2)` pour un envoi sans copie identique.
- `io_uring` supporte les tampons fixes : `register_buf_li` enregistre `IORING_REGISTER_BUFFERS` via une liste `IoSliceRaw`, `file_read_fixed_at` et `file_write_fixed_at` passent par `READ_FIXED` / `WRITE_FIXED` selon l'index de slot, économisant le coût de verrouillage de pages à chaque transfert ; `unregister_buf_li` désenregistre, et le pilote effectue automatiquement la désenregistrement avant la fermeture de la boucle lors de sa destruction.
- `register_buf_li` est une méthode `unsafe` : pendant l'enregistrement, l'adresse et la longueur du tampon doivent rester valides, ne pouvant être ni libérées ni réallouées. Le backend `epoll` ne dispose pas de table de tampons fixes ; l'enregistrement renvoie `Unsupported` et la désenregistrement est une opération nulle.

### Compilation croisée non Linux

Sur les cibles non Linux, les types de pilote, réseau et fichier ne sont pas exportés ; le corps du crate est vide, garantissant que l'espace de travail supérieur peut effectuer des compilations et vérifications multiplateforme sous macOS, Windows, etc.
