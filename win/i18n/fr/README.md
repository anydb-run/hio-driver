[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Backend Windows du runtime hio, destiné à la chaîne d'outils MSVC, implémenté directement sur les ports de complétion et `IoRing` de Windows 11, offrant au cycle d'exécution mono-cœur la topologie des groupes de processeurs, le réveil interthreads, TCP, UDP, sockets Unix et primitives de fichiers.

Les ports de complétion Windows ne distinguent pas le type d'événement : une seule attente peut récupérer simultanément plusieurs enregistrements de complétion. `hio_win` crée pour chaque cycle un port privé à concurrence 1, concentrant la soumission, la récupération et le réveil dans le même thread ; lorsque le nombre de processeurs logiques dépasse 64, l'affinité est encodée par groupe de processeurs. La couche fichiers regroupe, sous Windows 11, les événements de complétion `IoRing` vers le même port via `NtAssociateWaitCompletionPacket` ; les noyaux anciens et les opérations non prises en charge basculent sur Overlapped.

## Caractéristiques principales

- Multi-groupes de processeurs : `WinTopo` lit les cœurs, les nœuds NUMA et l'affinité par groupe via `GetLogicalProcessorInformationEx`, puis filtre les processeurs indisponibles pour le processus avec `GetProcessGroupAffinity` ; l'identifiant CPU est encodé sous la forme `groupe << 6 | bit_dans_le_groupe` et le placement s'effectue par `SetThreadGroupAffinity`.
- Emplacements de complétion sans allocation : chaque opération en cours occupe un emplacement de 64 octets aligné sur une ligne de cache, dont les 32 premiers octets couvrent exactement un `OVERLAPPED` 64 bits ; l'adresse renvoyée par le noyau est l'adresse de l'emplacement lui-même. Un cache de bases de pages 4 Ko résout l'adresse vers l'emplacement ; les adresses étrangères ou expirées sont jetées sans déréférencement. Un appel `GetQueuedCompletionStatusEx` récupère au maximum 256 enregistrements.
- Réveil sans appel système : `WinWake` coordonne l'émetteur et le cycle cible au moyen d'un drapeau atomique partagé à trois états (en cours, notifié, en veille). Si le cycle cible est en cours ou dispose déjà d'une notification en attente, seul le drapeau atomique est modifié ; l'enregistrement de réveil n'est posté via `PostQueuedCompletionStatus` que lorsque le cycle est entré en veille.
- Résolution paresseuse des pointeurs étendus : `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` et `WSASendMsg` sont interrogés une seule fois par famille d'adresses dans chaque cycle, avec mise en cache du résultat, y compris en cas d'échec. À l'initialisation, chaque famille est sondée via `XP1_IFS_HANDLES` ; si prise en charge, `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` et `FILE_SKIP_SET_EVENT_ON_HANDLE` sont configurés, si bien qu'une complétion synchrone ne génère plus d'enregistrement.
- Réception gérée : `tcp_recv_managed` attend la lisibilité via `WSARecv` sur zéro octet, sans occuper de tampon ; il lit ensuite le nombre d'octets disponibles avec `FIONREAD`, emprunte la classe de taille la plus proche de l'indice fourni, puis effectue une lecture unique.
- Segmentation et regroupement UDP : `UDP_SEND_MSG_SIZE` fournit la segmentation côté envoi (USO), au maximum 512 segments par opération, avec une charge utile max de 65 507 octets en IPv4 et 65 487 en IPv6 ; `UDP_RECV_MAX_COALESCED_SIZE` active le regroupement côté réception (URO), et `UDP_COALESCED_INFO` ainsi que la classe de trafic sont décodés depuis le tampon de contrôle de `WSAMSG` avec vérification des bornes. Lors de l'adoption d'un socket, `SIO_UDP_CONNRESET` désactive la remontée des erreurs ICMP de port inaccessible.
- Sockets Unix : sockets de flux `AF_UNIX` disponibles depuis Windows 10, avec chemins encodés en UTF-8 et terminés par un NUL ; les chemins vides, les noms abstraits (premier octet NUL), les NUL internes et les chemins trop longs sont rejetés. Le côté client lie d'abord une adresse vide de trois octets avant de se connecter. En cas de `WSAEADDRINUSE`, seul le fichier de socket obsolète qui est encore un point de réanalyse et dont une connexion sonde renvoie `WSAECONNREFUSED` est supprimé.
- Primitives de fichiers et de répertoires : sous Windows 11, `IoRing` assure les lectures et écritures positionnées ainsi que les synchronisations ; les écritures en mode append, les opérations de métadonnées et les noyaux anciens passent par Overlapped. Les appels bloquants (ouverture de chemins avec délai d'attente, modification de longueur, énumération de répertoires) sont délégués à `FsOffload`, un thread unique lancé au premier usage. `TransmitFile` transfère une plage de fichier vers un socket, avec une limite de 0x7FFF_FFFE octets par opération.

## Gating par fonctionnalités

| Fonctionnalité     | Implique        | Capacité ajoutée                                                                                      |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Jeu par défaut vide | Aucune | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Aucune | Implémentation de `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`             |
| `tcp`      | `net`    | Implémentation de `TcpDriver`, connexion via `AcceptEx`/`ConnectEx`, I/O vectoriel, réception gérée |
| `udp`      | `net`    | Implémentation de `UdpDriver`, envoi/réception par lot de 64 paquets, USO/URO, ECN                 |
| `uds`      | `net`    | Implémentation de `UdsDriver`, encodage des chemins `AF_UNIX` et réclamation des chemins obsolètes |
| `fs`       | Aucune | `WinFile`, `IoRingSummary`, implémentation de `FsDriver`, détection de `IoRing` et `FsOffload`     |
| `signal`   | Aucune | `WinSignal`, implémentation de `SignalDriver`, `simulate_ctrl_event`                               |

Quand `fs` et `tcp` sont activés simultanément, `WinDriver` implémente en plus `SendFileDriver` et expose `send_file_handle` et `send_file_raw` pour effectuer le transfert fichier vers socket via `TransmitFile`.

## Organisation des fichiers

- `src/lib.rs` : organisation des modules, gating par fonctionnalités et exports publics racine du crate.
- `src/error.rs` : `WinError` et conversion vers `io::Error`.
- `src/iocp.rs` : `WinPlatform`, `WinDriver`, `AuxDrain`, table d'emplacements, cache de bases de pages et récupération du port de complétion.
- `src/topo.rs` : `WinTopo`, détection des groupes de processeurs et NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs` : drapeau de réveil à trois états et réveil via `PostQueuedCompletionStatus`, implémentation de `WinWake`.
- `src/ioring.rs` : chargement dynamique de `IoRing`, `IoRingBridge`, `IoRingSummary` et association des paquets d'attente de complétion.
- `src/net.rs` : `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cache des extensions Winsock et encodage des adresses.
- `src/tcp.rs` : implémentation de `TcpDriver`, `AcceptEx`/`ConnectEx`, I/O vectoriel, réception gérée et `TransmitFile`.
- `src/udp.rs` : implémentation de `UdpDriver`, envoi/réception par lot, messages de contrôle USO/URO et bascule paquet par paquet.
- `src/uds.rs` : implémentation de `UdsDriver`, encodage des adresses locales et réclamation des chemins obsolètes.
- `src/fs.rs` : `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` et primitives de fichiers Overlapped.
- `src/signal.rs` : abonnement aux événements de console et `WinSignal`.
- `examples/wake_cancel.rs` : démonstration du réveil interthreads, du vidage auxiliaire, de la soumission en attente et de la réclamation en veille.

## Utilisation et interfaces

L'exemple exécutable complet ci-dessous correspond à `examples/wake_cancel.rs` :

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### Pilote de base et réveil interthreads

- `WinPlatform` implémente `Platform` ; `probe_topo` renvoie un `WinTopo` ; `new_driver` crée une `Rc<WinDriver>` liée au thread courant et un `WinWake` transmissible entre threads ; `WinDriver::new` est équivalent.
- `WinDriver` implémente `IoDriver` : `flush_submit` vide d'abord les sources auxiliaires et les livraisons de signaux, puis, si `fs` est activé, purge la file circulaire ; `submit_wait(None)` attend une complétion, un réveil ou un signal, `Some(d)` borne la durée d'attente, une durée nulle ne fait qu'une récupération non bloquante ; `reclaim_idle` réclame les pages d'emplacements libres, les charges orphelines et les crochets faibles expirés ; sont également disponibles `has_dirty_reclaim`, `raw_poll_handle` et `local_wake`.
- `WinDriver` expose par défaut `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` et `nop_with_buf` ; l'activation de `net` ajoute `wsa_ext_query_cnt`.
- `AuxDrain::drain` renvoie le nombre d'éléments traités durant le cycle. `submit_wait` vide une fois les sources enregistrées avant l'appel système et une fois après le retour ; ainsi, les éléments poussés par le thread du cycle n'ont pas à attendre un minuteur, tandis que ceux poussés par d'autres threads arrivent avec le réveil.
- `WinWake` implémente `RemoteWake` ; `wake` peut être appelé depuis n'importe quel thread. Après la fermeture du gestionnaire, l'appel devient un no-op. Si le cycle cible est actif ou dispose déjà d'une notification en attente, seul le drapeau partagé est modifié ; l'enregistrement de réveil n'est posté que lorsque le cycle est en veille. `post_cnt` compte les livraisons réellement passées au noyau.

### Détection topologique et horloge

- `WinTopo` implémente `Topology` : il lit les cœurs, les nœuds NUMA et les groupes de processeurs, filtre selon les groupes disponibles pour le processus et trie `allowed_cpu_li` par nœud, cœur physique et numéro. `pin_current` attache le thread courant via l'affinité de groupe ; `pin_verify` relit le numéro de groupe et le masque pour vérification.
- `WinClock` implémente `Clock` ; `now_ns` et `mono_now_ns` lisent le compteur de performances. La fréquence n'est lue et mise en cache qu'à la première consultation ; la conversion utilise une valeur intermédiaire 128 bits pour éviter les débordements.
- Le module `platform` n'existe que dans les builds Windows ; `IS_NATIVE` est toujours vrai.

### Sockets et tampons génériques

Exige l'activation de `net`.

- `UnboundSock` encapsule un descripteur encore rattaché à aucun cycle ; il implémente `AsRawSocket` et `AsSocket`, permet de consulter `domain` et `sock_type`, et se transfère par valeur entre threads.
- `WinSock` est un socket adopté par un cycle ; il expose `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` et `is_bound`, et implémente `AsRawSocket` ; avec `tcp`, il ajoute `AsKtlsFd`. À la destruction, toutes les opérations en cours sur ce gestionnaire sont d'abord annulées, puis le descripteur est fermé.
- `WinBufPool` fournit `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` et `mapped_byte_cnt` ; `WinManagedBuf` fournit `len`, `cap`, `is_empty`, `class`, `as_slice`, et implémente `Deref<[u8]>` et `AsRef<[u8]>`.
- `WinDriver` implémente `NetDriver` et expose `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` et `sock_close`. Tous les sockets sont ouverts en mode overlap, non héritable, et configurés en non bloquant ; à l'adoption, ils sont rattachés au port du cycle courant et les options `SockCfg` (réutilisation d'adresse, `TCP_NODELAY`, tampons de I/O, `IPV6_V6ONLY`) sont appliquées.

### Transfert TCP

- Avec `tcp` activé, `WinDriver` implémente `TcpDriver` : `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` et `tcp_shutdown`.
- `tcp_accept_unbound` utilise `AcceptEx` ; le nouveau descripteur est ouvert en dehors du port et peut être migré vers un autre cœur avant adoption. `tcp_connect` et `tcp_connect_with` utilisent `ConnectEx` ; ce dernier envoie le premier paquet en même temps que la poignée de main.
- L'I/O vectoriel se limite à 16 `WSABUF` en ligne ; au-delà, les tampons sont alloués en tas. `tcp_send_zc` est équivalent à `tcp_send` : l'envoi overlap n'effectue pas de copie du tampon de l'appelant.
- `tcp_recv_managed` attend la lisibilité via `WSARecv` sur zéro octet, lit `FIONREAD` puis emprunte le bloc de pool de la plus petite taille suffisante. Si les données ont été prises par un autre lecteur, le bloc est rendu au pool et l'attente reprend.
- Quand `fs` et `tcp` sont activés, `WinDriver::send_file_handle` et `SendFileDriver::send_file_raw` transfèrent le fichier par blocs via `TransmitFile`, avec une limite de 0x7FFF_FFFE octets par bloc ; si le fichier se termine en amont, le nombre d'octets effectivement envoyés est renvoyé.

### UDP par lots et segmentation

Exige l'activation de `udp`.

- `WinDriver` implémente `UdpDriver`, couvrant la configuration synchrone (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), l'envoi/réception asynchrone unitaire et par lot (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ainsi que les chemins rapides non bloquants (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Un lot comprend au maximum 64 datagrammes ; l'envoi segmenté limite à 512 segments. `gso_max_seg` interroge `UDP_SEND_MSG_SIZE` pour déterminer si le fournisseur prend en charge USO : s'il le fait, la totalité du budget de charge utile est renvoyée, sinon 1 ; en cas d'erreur de non-support de la segmentation ou de dépassement de la limite, le traitement retombe automatiquement sur un envoi datagramme par datagramme.
- `set_gro` active le regroupement en réception via `UDP_RECV_MAX_COALESCED_SIZE` ; les fournisseurs non pris en charge ignorent ce paramètre. Le tampon de contrôle des messages reçus est vérifié élément par élément (longueur et décalage) ; en cas de troncature ou de corruption, le décodage s'arrête.
- `set_tos_ecn` écrit `IP_TOS` pour IPv4 et `IPV6_TCLASS` pour IPv6 ; côté réception, les deux bits bas de la classe de trafic jointe par `IP_RECVTOS` ou `IPV6_RECVTCLASS` constituent le code ECN.
- Les sockets datagrammes sont configurés à l'adoption avec `SIO_UDP_CONNRESET = FALSE` pour empêcher que les erreurs ICMP de port inaccessible se manifestent en `WSAECONNRESET` lors des réceptions ultérieures. `IP_RECVTOS` est activé en même temps ; pour IPv6, `IPV6_RECVTCLASS` et `IP_RECVTOS` sont également ouverts.

### Sockets Unix

Exige l'activation de `uds`.

- `WinDriver` implémente `UdsDriver` et expose `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` et `uds_shutdown`.
- Le chemin doit être encodable en UTF-8 ; les chemins vides, les noms abstraits (premier octet NUL), les NUL internes et les longueurs (NUL final compris) qui dépassent `sun_path` sont rejetés.
- Windows exige que le socket cible de `ConnectEx` dispose d'abord d'une adresse locale ; le côté client lie donc une adresse vide de trois octets avant de se connecter. `AcceptEx` réserve à chaque acceptation le stockage complet des adresses des deux côtés plus la marge prescrite par la documentation.
- `uds_bind`, à la réception de `WSAEADDRINUSE`, inspecte l'entrée : seul un fichier de socket qui est encore un point de réanalyse et dont une connexion sonde renvoie `WSAECONNREFUSED` est supprimé puis la tentative est refaite ; les écouteurs actifs, fichiers ordinaires, répertoires et liens symboliques sont laissés intacts.

### Opérations de fichiers et envoi sans copie

Exige l'activation de `fs`.

- `WinFile` implémente `AsRawHandle` et `Debug`. Le gestionnaire est conservé dans un `Rc<OwnedHandle>` ; chaque opération en cours détient son propre clone, de sorte qu'après annulation du futur et libération de la valeur, le dernier détenteur procède à la fermeture.
- `WinDriver` implémente `FsDriver` : `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ainsi que `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` et `fs_read_dir`.
- `file_read_at` et `file_write_at` sont soumis à `IoRing` quand celui-ci est disponible ; les écritures en mode append et les gestionnaires de fichiers non pris en charge passent par Overlapped. `file_sync` utilise en priorité la synchronisation de l'anneau ; en cas d'échec, la tâche est déléguée à `FsOffload`. `file_set_len` et `file_alloc` s'effectuent via `SetFileInformationByHandle` (`FileEndOfFileInfo` et `FileAllocationInfo`) ; ce dernier n'agrandit que la réserve sans la réduire. `file_advise` ne modifie pas les données et renvoie directement un succès.
- `overlapped_read_at` et `overlapped_write_at` forcent le passage par le port de complétion, facilitant la validation des branches de repli sur des noyaux prenant en charge l'anneau. `fs_offload_pending_cnt` et `fs_offload_orphan_cnt` permettent d'observer les tâches inachevées et celles annulées mais non encore récupérées.
- `FsOffload` est lancé au premier appel de fichier bloquant et exécute en thread unique l'ouverture, la synchronisation, le changement de longueur, la préallocation, les opérations de métadonnées et de répertoires. Les tâches arrivent par canal ; le résultat de complétion et un réveil sont renvoyés au cycle. À la sortie du cycle, le canal est d'abord fermé puis le thread est attendu jusqu'à son terme.
- `ioring_info` renvoie `Option<IoRingSummary>` ; `version`, `sq_size`, `cq_size` ainsi que `can_read`, `can_write`, `can_flush` et `can_cancel` décrivent l'anneau courant. `ioring_sentinel_cnt` et `ioring_cqe_cnt` comptent respectivement les enregistrements de réveil et les éléments de complétion. Quand l'anneau est indisponible, toutes les opérations conservent le repli Overlapped.

### Signaux de console

Exige l'activation de `signal`.

- `WinSignal` est un gestionnaire d'abonnement aux événements de console ; `WinDriver` implémente `SignalDriver` : `signal_supported` renvoie `SignalSet::SHUTDOWN`, couvrant interruption, sortie, fermeture, déconnexion et terminaison (`CTRL_CLOSE_EVENT` est mappé vers `SignalKind::Close` ; `SignalKind::Hangup` n'existe que sur Unix et renvoie ici « non pris en charge »). `signal_open` valide l'ensemble demandé et `signal_next` attend la prochaine livraison. Le gestionnaire ne référence que faiblement son cycle ; après destruction du cycle, tout appel renvoie une erreur. L'utilisation de ce gestionnaire via le pilote d'un autre cycle est refusée ; `signal_close` libère l'abonnement de manière idempotente. Avant l'ouverture d'un nouveau gestionnaire, les livraisons historiques sont d'abord récupérées afin qu'aucun événement ne soit rejoué dessus.

### Compilations croisées non-Windows

Sous les cibles non-Windows, les modules pilote, réseau, fichiers et signaux ne sont pas compilés ; seuls `WinError` et `From<WinError> for io::Error` sont exportés, et le module `platform` n'existe pas. Le workspace parent peut donc effectuer la compilation et les vérifications multiplateformes sur Linux, macOS, etc.
