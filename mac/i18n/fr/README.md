# hio_mac

Backend macOS du runtime hio, implémenté directement sur l'interface `kevent64` de `kqueue`, offrant à la boucle d'exécution mono-cœur la gestion de topologie et de qualité de service, le réveil inter-thread, le cache de disponibilité des sockets, le TCP, l'UDP, les sockets de domaine Unix et un pool de fichiers activé à la demande.

macOS ne dispose pas de `eventfd` et ne permet pas de soumissions asynchrones sur les sockets. `hio_mac` fait porter la boucle sur un unique descripteur `kqueue` ; soumission, récolte et réveil convergent vers le même chemin ; les fichiers ordinaires, ne pouvant être pilotés par `kqueue`, sont confiés au thread du pool de fichiers activé à la demande.

## Caractéristiques principales

- Boucle d'événements à descripteur unique : soumission, récolte et réveil partagent un même `kqueue` ; les modifications sont transmises au noyau par lots de 128 avec lecture des accusés `EV_ERROR`, et la taille maximale d'un lot d'événements est également de 128.
- Prêt à front : à l'adoption initiale, `EVFILT_READ` et `EVFILT_WRITE` (`EV_CLEAR`) sont mis en attente puis soumis en lot à la prochaine `submit_wait` pour l'enregistrement ; en régime permanent, aucune modification n'est plus soumise. L'habillage des poignées partage le `hio_reactor::Sock` du moteur, rattaché directement au cache mono-cœur `Rc<SockReady>`, sans verrou sur le chemin chaud. Après une soumission réussie, `set_registered(true)` est écrit directement sur le préfixe consommé, sans décodage de `udata` ni consultation de table ; le surcoût de marquage des filtres appariés est indépendant de la longueur de la modification. Le préfixe consommé avance par le curseur `change_head`, sans déplacement de la queue. Si le préfixe est tronqué en milieu de paire, cette paire reste en attente et seuls les éléments consommés sont soustraits ; la libération d'un socket ne marque que sa modification d'un tombeau et retire les éléments en attente correspondants, la queue étant compressée en une passe à la soumission suivante, sans réindexation socket par socket.
- Libération différée par partition : lors de la fermeture d'une boucle dont un descripteur est emprunté, les éléments de libération sont regroupés par boucle d'appartenance et mis en file ; à chaque tour, seule la partition de la boucle courante est prélevée, les libérations en attente des autres boucles ne participent pas au balayage, et les partitions des boucles disparues sont libérées de manière centralisée par le thread courant avant la complétion du noyau.
- Adaptation de la page de base et de l'alignement : le tampon par lots de `getattrlistbulk` est arrondi à l'entier supérieur selon `hio_buf::page_byte()` ; l'intervalle de `F_PREALLOCATE` est arrondi à l'extérieur selon `hio_buf::io_align()` (page de base d'au moins 4 KiB), et 4 KiB n'est plus considéré comme la taille de page d'Apple Silicon.
- Réveil inter-threads : `MacWake` détient le drapeau d'éveil partagé et le `EVFILT_USER` enregistré ; si la boucle cible est en cours d'exécution, seul le drapeau est modifié ; le noyau n'est sollicité via `NOTE_TRIGGER` que lorsque la boucle cible est endormie ou sur le point de s'endormir.
- Placement de qualité de service : `MacTopo` décode les cœurs de performance et d'efficacité depuis `hw.perflevel*`, configure la classe de qualité de service `pthread` au placement et y adjoint un indice d'affinité de cache Mach ; la boucle d'événements prend `QOS_CLASS_USER_INTERACTIVE`, les threads de travail bloquants peuvent prendre `QOS_CLASS_UTILITY` via `background_worker_init`, et en cas de refus du noyau seule la classe héritée est conservée ; la classe du worker du pool disque est détectée par `hio_fsblock` lui-même.
- Pool disque optionnel : `hio_fsblock::FsPool` démarre à la première opération fichier ; les threads de travail résident sur les cœurs de performance en `QOS_CLASS_USER_INITIATED`, évitant de payer la latence de réveil inter-groupe lors d'un pic synchrone ; le cœur et les threads de travail communiquent par deux anneaux SPSC alignés sur 128 octets, les slots limités à une ligne de cache (`FsOp` ≤ 48 octets, `SubJob` et `DoneJob` ≤ 64 octets), les boîtes `OpenPath` et `IovSet` inactives sont retournées au pool pour réutilisation.
- Destruction synchrone : le `Drop` de `MacFile` et `MacSock` libère directement les descripteurs et les enregistrements de préparation via `file_drop` / `sock_drop` par défaut, sur le thread appelant, sans allouer de tâche, et sans dépendre du cycle d'exécution.
- Découpage orthogonal des fonctionnalités : `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` et `signal` sont chacun sous contrôle de porte logique, et les primitives correspondantes sont importées selon les besoins.

## Portes de fonctionnalités

- Fonctionnalités vides par défaut : `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (active en outre `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`) : `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, table de disponibilité partagée de `hio_reactor`
- `tcp` (active en outre `net`, `hio_posix/tcp`, `hio_reactor/tcp`) : implémentation de `TcpDriver`, établissement de connexion via `connectx`, envoi et réception par vecteurs, réception gérée selon l'indication de `kevent64_s::data`
- `idle` (active en outre `tcp`, `hio_posix/idle`, `hio_slab/idle`) : `IdlePoll`, sondeur `kqueue` privé et unique destiné à l'écoute par lots en mode inactif
- `udp` (active en outre `net`, `hio_posix/udp`, `hio_reactor/udp`) : implémentation de `UdpDriver`, envoi et réception par lots, prise en charge d'ECN, vérification de la destination des sockets connectés
- `uds` (active en outre `net`, `hio_posix/uds`, `hio_reactor/uds`) : `UdsDriver`, `UdsHandlePassDriver` (transmission atomique de plusieurs descripteurs via `SCM_RIGHTS`)
- `fs` (active en outre `hio_fsblock`, `hio_posix/fs`) : `MacFile`, `FsOp`/`FsPool` de `hio_fsblock`, ensemble complet des opérations asynchrones sur fichiers et `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (active `hio_posix/fs`, `hio_fsblock` et `hio_slab`) : `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/tubes) et `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) ; le balayage des répertoires et de la table de montage s'effectue sur le pool de disques
- `shm` (active `hio_posix/shm`) : `ShmDriver` et `MacShm` (`shm_open` + `mmap`)
- `proc` (active `hio_posix/proc`) : `ProcSpawnDriver` (héritage de liste blanche de `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (active `hio_posix/tty`) : `TtyDriver` et `MacRawGuard`
- `signal` (active `hio_posix/signal`, `parking_lot`, `hio_slab`) : `SignalDriver` et `MacSignal` (`EVFILT_SIGNAL`)

Lorsque `fs` et `tcp` sont activés simultanément, `MacDriver` implémente en outre `SendFileHost` et `SendFileDriver`, acheminant des intervalles de fichiers vers un socket via `sendfile` de Darwin.

## Organisation des fichiers

- `src/lib.rs` : organisation des modules, portes de fonctionnalités et exports publics à la racine du crate.
- `src/tune.rs` : dérivations pures indépendantes de la plateforme : mappage des classes de qualité de service, arrondi des délais d'attente à la granularité, arrondi des intervalles `io_align` et repli de détection, testable sur un hôte non Darwin.
- `src/topo.rs` : `MacTopo` – analyse de topologie et placement de qualité de service, détection de la page de base et de la faible consommation, `MacClock`, `mono_now_ns`.
- `src/wake.rs` : drapeau d'éveil partagé et implémentation du réveil `EVFILT_USER` via `MacWake`.
- `src/kqueue.rs` : `MacPlatform`, `MacDriver` et la boucle d'événements `kevent64`, état de disponibilité partagé `ReactorInner` ; la liste tampon utilise le curseur `change_head` et des marqueurs tombstone pour éliminer le déplacement socket par socket, `compact_dead_change` compresse en un seul passage à la soumission suivante, les libérations et changements d'intérêt d'écriture sont acheminés vers `hio_slab::DeferQueue`, l'évacuation auxiliaire et l'enregistrement réutilisent `hio_posix::aux`.
- `src/watch.rs` : implémentation de `WatchDriver` pour la surveillance des répertoires, de la fin de processus et de descripteurs bruts ; la table de slots réutilise `hio_slab::GenSlab`, les jetons de surveillance conservent un marqueur watch en bit de poids fort, les poignées de fermeture entrent dans la file différée `DeferQueue`.
- `src/net.rs` : `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, implémentation de `ReactorHost`, ainsi que la transmission de `NetDriver` / `NetStdDriver` vers le moteur partagé.
- `src/tcp.rs` : transfert de `TcpDriver`, connexion via `connectx`, implémentation de `SendFileHost` (un seul `sendfile`, plafond de `u64::MAX`) et envoi dispersé de `writev` de `StreamVecHost`.
- `src/udp.rs` : transmission `UdpDriver` et lotisation `recvmsg_x`/`sendmsg_x` de `UdpBatchHost` avec repli paquet par paquet.
- `src/uds.rs` : transmission `UdsDriver` ; adresses de domaine Unix, bindage et réclamation de chemins obsolètes fournis par le moteur partagé et `hio_posix::uds`.
- `src/fs.rs` : poignée `MacFile` opaque, liaison `FsBlockHost`, transmission de `FsDriver` et `SendFileDriver` ; `file_alloc` arrondit les intervalles à `io_align` avant de les confier au pool disque, le pool disque et les opérations fichiers génériques proviennent de `hio_fsblock`, les utilitaires fichiers POSIX de `hio_posix`.
- `src/fs_bulk.rs` : balayage par lots et lecture d'informations de volume via `getattrlistbulk` de `FsBulkDirDriver` ; le tampon de lot est arrondi par multiples de la page de base.
- `src/fs_ext.rs` : lecture/écriture dispersées, verrous de plage, liens et horodatages de `FsExtDriver`.
- `src/net_ext.rs` : réglage des sockets, inspection non consommatrice et datagrammes dispersés de `NetExtDriver`.
- `src/uds_pass.rs` : transmission multi-poignées de `SCM_RIGHTS` et `MAX_PASS_FD`.
- `src/mount.rs` : instantané de la table de montage et fusion des différences via `EVFILT_FS` + `getfsstat` (réutilisation de `hio_trait::diff_mount_li`, les variations de capacité restante et totale ne sont pas comptées comme remontages) ; les slots de poignées réutilisent `hio_slab::GenSlab`, la taille de bloc, la capacité totale et la capacité disponible sont extraites directement de `statfs` ; le filtre est enregistré avant le premier instantané, l'instantané et `pathconf` s'effectuent sur le pool de disques.
- `tests/unit/` : `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` et `tcp.rs` couvrent l'analyse ciblée de la soumission en attente, de la table de prêt, de la détection de plateforme, de l'accusé de réception des signaux ainsi que de la libération différée et de la fermeture des descripteurs ; les tests d'intégration tels que `tests/net_ready.rs` se trouvent à la racine de `tests/`.
- `examples/wake_cancel.rs` : démonstration du réveil inter-threads, du vidage auxiliaire, de la soumission tamponnée et de la réclamation des ressources inactives.

## Utilisation et interfaces

L'exemple complet et exécutable ci-dessous correspond à [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs) :

```rust
//! Réveil inter-thread, drainage auxiliaire et soumission en attente sur une boucle d'événements macOS unique.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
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

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Durée autorisée pour l'envoi du côté émetteur.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervalle entre deux réveils de l'émetteur.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Plafond de courte attente pour terminer la démonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Nombre d'entrées poussées par le producteur à chaque réveil.
  const ITEM_CNT: usize = 3;

  /// Sources auxiliaires vidées par la boucle avant et après chaque attente.
  struct DrainHook {
    /// Nombre d'entrées poussées par le producteur mais non encore libérées par la boucle.
    pending: Arc<AtomicUsize>,
    /// Nombre d'entrées libérées par ce hook pendant le cycle de vie de la boucle.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Lance la démonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ne permet pas de fixer un identifiant de thread ; au placement, on demande à la place la classe de qualité de service du cœur choisi,
    // et y adjoint un indice d'affinité de cache Mach.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // La boucle ne tient qu'une référence faible ; la source gère elle-même son cycle de vie.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Un thread OS ordinaire ne détient pas la boucle ; il n'augmente donc que le compteur de réveil,
    // et pousse du travail pour le drainage auxiliaire.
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

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // Un réveil arrivant avant le retour de la boucle à l'état inactif ne fait que transformer le tour suivant en un
    // balayage non bloquant sans événement noyau ; l'émetteur réveille donc en continu jusqu'à récolter un véritable événement de réveil.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // Le build de base ne met en attente aucune modification noyau, le flush ne soumet donc rien.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Une attente bornée, même sans achèvement, revient à l'expiration du minuteur.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // La réclamation inactif libère les tampons laissés par un pic de drainage.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Pilote de base et réveil inter-threads

- `MacPlatform` implémente `Platform`, `probe_topo` renvoie `MacTopo`, `new_driver` crée un `Rc<MacDriver>` lié au thread courant et un `MacWake` transmissible inter-thread, et tente de passer le thread courant en `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` est équivalent ; `new_with_tick` reçoit directement la granularité d'attente.
- `MacDriver` implémente `IoDriver`, fournit `flush_submit`, `submit_wait`, `reclaim_idle` et `local_wake`. `submit_wait(None)` attend l'achèvement, le réveil ou un signal, `Some(d)` borne la durée d'attente ; une granularité installée arrondit au-dessus les attentes non nulles, une granularité absente ou une attente nulle conserve la durée d'origine, un dépassement de `i32::MAX` secondes est tronqué.
- `MacDriver` expose en outre `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` et `register_aux_drain`. Avec `net` activé : `ready_live_cnt`, `ready_seg_cnt` ; avec `fs` : `fs_pool_started` et `fs_pool`.
- `AuxDrain::drain` renvoie le nombre d'entrées traitées au cours du cycle. `submit_wait` vide les sources enregistrées avant de s'endormir et après retour, si bien que les entrées poussées par le thread cœur n'attendent pas un minuteur, tandis que celles poussées par d'autres threads arrivent avec le réveil.
- `MacWake` implémente `RemoteWake` ; `wake` est appellable depuis n'importe quel thread. Après fermeture du handle, l'appel devient un no-op ; si la boucle cible est en cours d'exécution, seul le drapeau partagé est positionné, et `EVFILT_USER` n'est déclenché que si la cible est inactive.

### Détection de topologie et horloge

- `MacTopo` implémente `Topology` et lit `hw.nperflevels` ainsi que `hw.perflevel{level}.logicalcpu` et `hw.perflevel{level}.physicalcpu` ; le niveau zéro est marqué cœur de performance, les autres cœurs efficaces. En l'absence de cette arborescence, repli sur `hw.logicalcpu`, `hw.ncpu` et `hw.physicalcpu`.
- `pin_current` configure `QOS_CLASS_USER_INTERACTIVE` ou `QOS_CLASS_UTILITY` selon le type de cœur, et écrit l'indicateur d'affinité de cache via `thread_affinity_policy` ; `pin_verify` relit la politique d'affinité et, si le noyau ne supporte pas la consultation, utilise l'indicateur de qualité de service du thread courant.
- `probe_page_byte` lit en priorité `hw.pagesize`, repli sur `hio_buf::page_byte()`, puis 4 KiB ; `probe_low_power` ne lit que `HIO_LOW_POWER`, absent ou égal à `0` → `false`, un échec de détection n'active pas le busy-polling.
- `profile_env` combine page de base, faible consommation et préréglage en `ProfileEnv` ; macOS n'a ni NUMA ni cgroup, les deux restent désactivés.
- `background_worker_init` peut être passé directement à `hio_exec::BlockingCfg::with_worker_init` ; à la création, `MacDriver` utilise le même primitive pour passer le thread courant en classe interactive. Les deux utilisent `pthread_set_qos_class_np` sur le thread courant, en cas d'échec seule la classe héritée est conservée.
- `MacClock` implémente `Clock` ; `now_ns` et `mono_now_ns` lisent tous deux `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Ce chronomètre est fourni par la commpage ; l'échantillonnage n'entre pas dans un appel système et reste monotone sur l'ensemble du cycle de vie du processus.
- Le module `platform` n'existe que dans les builds macOS ; `IS_NATIVE` est toujours vrai.

### Paliers d'adaptation matérielle

- La taille de page suit `hw.pagesize`, `io_align` prend `max(4 KiB, page_byte)` ; les pages de 16 KiB d'Apple Silicon contraignent donc à la fois les tampons d'E/S directs et les intervalles de préallocation.
- La boucle d'événements conserve par défaut l'attente exacte de l'appelant ; avec `new_with_tick` et une granularité non nulle, un délai borné est arrondi au-dessus de cette granularité, un délai nul ne fait qu'un balayage non bloquant.
- Les cœurs P/E sont déterminés par `hw.perflevel*`, en l'absence de ceux-ci tous sont traités comme cœurs de performance ; la boucle d'événements prend la classe interactive, les threads bloquants peuvent installer la classe utilitaire, le réglage peut échouer sans risque à chaud, les threads déjà liés à un cœur conservent leur classe de cœur.
- La faible consommation est déclarée par le lanceur via `HIO_LOW_POWER` (non vide et ≠ `0` → activée) ; une fois positionnée, le runtime force `Interrupt` et désactive NAPI, le backend macOS ne devine pas l'état de la batterie.

### Sockets et tampons génériques

Nécessite l'activation de la fonctionnalité `net`.

- `UnboundSock` encapsule un descripteur non encore rattaché à une boucle ; il implémente `AsRawFd` et `AsFd`, permet de consulter la famille de protocole et le type via `domain` et `sock_type`, et peut migrer par valeur entre cœurs.
- `MacSock` représente un socket adopté par la boucle ; il expose `raw_fd`, `domain`, `sock_type` et `AsRawFd`. Ce type n'est pas transmissible inter-threads ; à la destruction, il restitue le créneau de prêtes.
- `MacBufPool` et `MacManagedBuf` sont respectivement des alias de type de `hio_buf::ManagedBufPool` et `ManagedBuf`, et partagent la même implémentation que les autres backends. Le pool fournit `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` et `mapped_byte_cnt` ; le buffer fournit `len`, `cap`, `is_empty`, `class`, `as_slice`, et implémente `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` et `SetLen`.
- `MacDriver` implémente `NetDriver` et fournit `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ainsi que le `sock_drop` par défaut. Les nouveaux descripteurs sont uniformément configurés en non bloquant, avec `FD_CLOEXEC` et `SO_NOSIGPIPE`, et les options de réutilisation d'adresse, `TCP_NODELAY`, les tampons d'envoi et de réception ainsi que `IPV6_V6ONLY` sont appliquées selon `SockCfg`. On trouve également `suspend_sock` et `resume_sock` : en mode veille, seul le filtre de la boucle principale est retiré, tandis que le descripteur et le slot de prêt sont conservés ; à la reprise, le descripteur est rattaché sur place, sans nouvelle adoption ni allocation d'état de prêt.
- L'encodage d'adresse écrit `sin_len` ou `sin6_len` ; au décodage, on vérifie d'abord que la longueur couvre la famille et le variant correspondant, puis on lit les champs.

### Transmission TCP et envoi de fichiers

- Avec `tcp` activé, `MacDriver` implémente `TcpDriver` : `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` et `tcp_shutdown`.
- `tcp_connect_with` appelle `connectx` pour envoyer le premier paquet avec le SYN ; en cas de refus du noyau, l'erreur est directement propagée, sans nouvelle tentative via le `connect` ordinaire qui masquerait la cause initiale. Une fois la connexion asynchrone terminée, `SO_ERROR` permet de distinguer le succès du refus.
- L'envoi/réception vectoriel utilise `readv` et `writev` ; jusqu'à 16 `iovec` sont placés sur la pile, au-delà ils sont déplacés sur le tas et limités par `IOV_MAX`. Sur Darwin, `tcp_send_zc` n'a pas de chemin zéro-copie et est équivalent à `tcp_send`.
- `tcp_recv_managed` lit l'indice de nombre d'octets porté par l'événement de prêtes ; au besoin, `FIONREAD` et un `MSG_PEEK` permettent de confirmer, puis le plus petit bloc du pool compatible est emprunté. Si l'indice est trompeur, le bloc est restitué et la boucle reprend son sommeil.
- Lorsque `fs` et `tcp` sont activés simultanément, `MacDriver::send_file_fd` conserve un point d'entrée pour les descripteurs bruts et redirige en interne vers le squelette partagé `send_file_range` ; `SendFileDriver::send_file_raw` convertit le descripteur de fichier en descripteur avant d'emprunter le même point d'entrée. La validation, l'évitement du bit d'écriture et la classification des erreurs relèvent de hio_reactor ; ce crate n'effectue qu'un seul `sendfile` : il transmet d'un coup le reste des données (`SendFileHost::TRANSFER_MAX` vaut `u64::MAX`). Sur Darwin, même en cas d'`EAGAIN` ou d'interruption par signal, le nombre d'octats effectivement envoyés est renvoyé et utilisé comme avance de cette étape par le squelette.
- Une longueur nulle renvoie `Ok(0)` avant tout clippage : `sendfile` l'interpréterait comme une écriture jusqu'à la fin du fichier. Pour une longueur supérieure à zéro, un décalage dépassant la limite de `off_t` génère `InvalidInput` ; l'intervalle est tronqué à `off_t::MAX` sans débordement vers un décalage négatif. Après chaque attente, le descripteur cible est réanalysé, et un descripteur déjà fermé renvoie `EBADF` avant l'appel au noyau.

### Traitement par lots UDP et ECN

Nécessite l'activation de la fonctionnalité `udp`.

- `MacDriver` implémente `UdpDriver`, avec la configuration synchrone (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), les opérations asynchrones sur paquets uniques et par lots (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), ainsi que les chemins rapides non bloquants (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- La limite par lot est déterminée par la capacité du lot. `recvmsg_x` et `sendmsg_x` sont résolus une seule fois via `dlsym(RTLD_DEFAULT, ...)` lors de leur première utilisation dans le thread de la boucle concernée, puis mis en cache dans l'unité locale du thread ; les points d'entrée par lots ne lisent donc pas de valeur atomique. En cas d'absence du symbole ou de retour de `ENOSYS`, `ENOTSUP` ou `EOPNOTSUPP`, on revient paquet par paquet à `recvmsg` et `sendmsg`. En configuration de débogage, définir `HIO_MAC_UDP_NO_MSG_X` force le chemin de repli ; la variable et le symbole sont lus une fois par thread de boucle.
- `udp_send_connected` et `try_send_connected` omettent l'adresse de destination sur les sockets déjà connectés, afin d'éviter que XNU ne refuse l'opération avec `EISCONN` lorsqu'une adresse explicite est fournie ; `udp_recv_connected` et `try_recv_connected` omettent l'adresse source et ne renvoient que le nombre d'octets, conformément à la sémantique de connexion du noyau.
- `MsghdrX` est déclaré selon `struct msghdr_x` de XNU ; des assertions à la compilation épinglent chaque offset de champ du `msghdr` public ainsi que la taille et l'alignement globaux sur cette structure.
- Côté réception, la catégorie de trafic de chaque paquet est lue via `IP_RECVTOS` ou `IPV6_RECVTCLASS` ; les deux bits de poids faible forment le code ECN. `set_tos_ecn` écrit dans `IP_TOS` et `IPV6_TCLASS` respectivement.
- Pour l'envoi par lot sur socket connecté, `getpeername` lit l'adresse du pair et chaque paquet est comparé ; en cas de non-correspondance, `EISCONN` est signalé, évitant que `sendmsg_x` n'ignore silencieusement l'adresse de destination sur le chemin rapide connecté.
- `set_gro` accepte la requête sans exécuter de regroupement ; `gso_max_seg` renvoie 1. `udp_send_gso` traite chaque segment comme un datagramme indépendant via l'appel par lot.

### Sockets de domaine Unix

Nécessite l'activation de la fonctionnalité `uds`.

- `MacDriver` implémente `UdsDriver` et fournit `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` et `uds_shutdown`.
- Le chemin doit être un chemin de système de fichiers non vide : un nom abstrait dont le premier octet est NUL est rejeté ; un NUL interne ou une longueur (chemin plus NUL final) excédant `sun_path` provoque également une erreur. Lors de l'encodage, `sun_len` est écrit et couvre la famille d'adresse, le chemin et le NUL final.
- En cas de `EADDRINUSE` sur `uds_bind`, une sonde datagramme tente de se connecter au chemin : seule une entrée obsolète qui reste un fichier socket et qui retourne `ECONNREFUSED` est supprimée avant de réessayer ; un écouteur actif, un fichier ordinaire, un répertoire ou un lien symbolique sont laissés tels quels.

### Libération différée des descripteurs

- Lorsque les descripteurs de surveillance de répertoire ou de montage sont détruits alors que leur slot est emprunté par la boucle, le slot et le descripteur sont placés dans la file d'attente différée `hio_slab::DeferQueue` du thread local, puis fermés lors de l'appel suivant à `submit_wait` ; le descripteur reste ouvert jusqu'à la fin de `EV_DELETE`, afin d'éviter qu'une nouvelle surveillance réutilisant le même identifiant de descripteur ne soit supprimée prématurément.
- Lorsque `MacSignal` est détruit alors que son slot est emprunté par la boucle, le slot et le marqueur de génération sont ajoutés à la file d'attente différée du thread local ; la libération du slot, `EV_DELETE` ainsi que la décrémentation du compteur de brasage global au niveau du processus sont effectuées lors de l'appel suivant à `submit_wait`. Lors de la fermeture de la boucle, les éléments restants de la file sont simplement abandonnés, car l'arrêt global a déjà procédé à leur libération.
- File de libération de sockets vide → on saute la dégradation de référence faible et la comparaison de propriétaire, les tours inactifs ne paient plus ce surcoût.
- `MacDirWatch` ne produit que des événements de modification au niveau du répertoire (`name` vide, zéro allocation sur le tas) ; l'appelant s'appuie sur `FsBulkDirDriver` pour relancer une analyse. `EVFILT_VNODE` de XNU ne fournit pas le nom des fichiers enfants, le descripteur ne conserve donc ni chemin ni état d'instantané. Si l'on ne s'abonne qu'à `RENAME`, on s'abonne en même temps à `NOTE_WRITE` du répertoire ; le renommage d'une entrée interne déclenche alors un signal de rescan `RenameTo` à nom vide.
- `getfsstat` de la table de montage et `pathconf` de chaque point de montage sont délégués à `MacDriver::fs_pool` ; les appels bloquants sur des volumes réseau montés ou des volumes externes en veille ne gèlent pas le thread de la boucle d'événements.
- La surveillance de montage enregistre d'abord `EVFILT_FS` dans `mount_watch_open` ; le premier `mount_watch_next` établit uniquement la référence de base. Par la suite, chaque cycle commence par effacer `dirty`, prend un nouvel instantané pour fusionner les différences, et ne passe en veille qu'en l'absence de modification. Les notifications arrivées pendant la prise d'instantané réveillent immédiatement le cycle suivant plutôt que d'être ignorées. Les attentes concurrentes sur un même descripteur reçoivent un numéro d'instantané selon l'ordre de soumission ; un instantané ancien restauré après un plus récent est écarté, la référence de base ne reculant jamais.
- Les attentes sur répertoire enregistrent leur waker par jeton d'attente : la première attente est inline, la concurrence déclenche une utilisation paresseuse de `GenSlab<Waker>` ; l'annulation ne retire que son propre enregistrement, l'événement réveille toutes les attentes vivantes, et `pending` n'est toujours récupéré que par une seule attente. Les emplacements d'attente de montage enregistrent `WaitSet` par attente ; les attentes concurrentes et les annulations ne retirent que leur propre enregistrement.
- `dir_watch_close` et `mount_watch_close` vérifient le propriétaire du descripteur ; un appel inter-`MacDriver` renvoie `InvalidInput`. Un descripteur déjà consommé reste libéré par la boucle de son propriétaire lors de sa destruction.

### Opérations de fichiers et pool de disque

Il faut activer la fonctionnalité `fs` ou `watch` ; le balayage des répertoires et de la table de montage pour `watch` réutilise le même pool de disque.

- `MacFile` fournit `raw_fd`, `AsRawFd` et `Debug`. Le descripteur est conservé dans un `Rc<OwnedFd>` ; les opérations en cours détiennent leur propre clone, et même après annulation du future et abandon du handle, c'est le dernier détenteur qui fermera le descripteur.
- `hio_fsblock::FsPool` est activé à la demande par `MacDriver::fs_pool`. `submit` renvoie `FsFuture`, `submit_batch` renvoie un `Vec<FsFuture<R>>` ordonné selon l'entrée, les sorties étant toutes `(FsOutcome, R)` ; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` et `worker_qos` servent l'observation.
- `FsOp` fournit `nop`, `callback` ainsi que les constructeurs non sûrs `read_at` et `write_at`, qui exigent que le côté appelant garantisse la vivacité du descripteur et du tampon. Si le future est abandonné prématurément, le drapeau d'annulation du créneau de l'anneau court-circuite l'opération ; la charge orpheline reste accostée sur le créneau et est libérée par le thread cœur lors du vidage des événements d'achèvement.
- Entre le thread cœur et les threads workers circulent deux anneaux mono-producteur mono-consommateur de 256 créneaux ; chaque index occupe sa propre ligne de cache de 128 octets. Avant de s'endormir (thread worker) et avant de taper la sonnette (thread cœur), on exécute une barrière `SeqCst` pour éviter qu'un réordonnancement store/load sur ARM64 ne fasse perdre le réveil. Le thread worker capture les panics de l'opération et publie une fin en erreur, empêchant la perte définitive du créneau de l'anneau.
- `MacDriver` implémente `FsDriver` : `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` par défaut, ainsi que `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin n'a pas `O_DIRECT`, `Cap::direct_io` est vrai ; à l'ouverture, on désactive le cache unifié par `F_NOCACHE` sur ce descripteur, refuser cet indice ferait échouer l'ouverture ; `no_cache` ne fait que tenter de désactiver le cache. Les lectures et écritures ordinaires sont confiées au thread de travail respectivement via `pread` et `pwrite`, longueur unitaire plafonnée à `i32::MAX` ; une poignée avec `O_APPEND` bascule sur `write`, car XNU abandonne la sémantique d'append sur `pwrite`.
- Pour `file_sync`, `SyncMode::Data` et `SyncMode::Barrier` passent par `F_BARRIERFSYNC`, et `SyncMode::Full` par `F_FULLFSYNC` ; si le volume ne supporte pas la commande correspondante, repli sur `fsync`. `fs_sync_dir` ouvre le répertoire avec `O_DIRECTORY` puis exécute `F_FULLFSYNC`.
- `file_alloc` arrondit d'abord `[off, off + len)` à `io_align` vers l'extérieur, puis réserve via `F_PREALLOCATE` et `F_PEOFPOSMODE` jusqu'à la fin cible, en demandant d'abord la contiguïté, puis en retentant sans contiguïté en cas d'échec ; si l'arrondi dépasse `i64::MAX`, l'intervalle d'origine est conservé pour tranchage par vérification de portée, une demande déjà hors bornes renvoie une entrée invalide, sans retour arrière.
- Un descripteur ouvert via `F_NOCACHE` ne transite pas par le cache unifié, les tampons de lecture/écriture et les intervalles de fichier doivent tomber sur les bordures `io_align` ; le côté tampon est garanti par `hio_buf::AlignedBuf`, `file_advise` commute la prélecture séquentielle via `F_RDAHEAD`, `Advise::DontNeed` renvoie directement.

### Build croisé non macOS

Sur les cibles non macOS, les modules pilote, réseau et fichiers ne sont pas compilés, le module `platform` n'existe pas non plus, le crate ne conserve qu'un module racine vide. L'espace de travail supérieur peut ainsi accomplir la compilation et les vérifications cross-platform sous Linux, Windows, etc.
