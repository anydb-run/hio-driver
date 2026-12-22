# hio_mac

Backend de macOS per a l'executor hio, implementat directament sobre la interfície `kevent64` de `kqueue`, que proporciona gestió de topologia i qualitat de servei, despertar entre fils, memòria cau de disposició de sockets, TCP, UDP, sockets de domini Unix i un pool de fitxers sota demanda.

macOS no té `eventfd` ni permet enviar sol·licituds asíncrones a sockets. `hio_mac` fa servir un descriptor `kqueue` per suportar el bucle; l'enviament, la recollida i el despertar convergen en un mateix camí; els fitxers ordinaris no es poden gestionar amb `kqueue`, per la qual cosa es deleguen en els fils del pool de fitxers sota demanda.

## Característiques principals

- Bucle d'esdeveniments de descriptor únic: sol·licituds, recollida i despertament comparteixen un sol `kqueue`; els canvis es lliuren al nucli per lots de 128 i es llegeix el reconeixement `EV_ERROR`; el límit dels lots d'esdeveniments també és 128.
- Disposició amb activació per flanc: en la primera adopció es conserven temporalment `EVFILT_READ` i `EVFILT_WRITE` (`EV_CLEAR`) i s'envien com a registre massiu al següent `submit_wait`; en estat estacionari no s'envien canvis. El mapeig de descriptors reutilitza `hio_reactor::Sock` del motor compartit, connectat directament a la memòria cau mononucle `Rc<SockReady>` sense pèrdues en el camí crític. Després d'un enviament amb èxit s'escriu directament `set_registered(true)` segons el prefix consumit, sense desxifrar `udata` ni consultar taules; el sobrecost de marcació dels filtres en parella és independent de la longitud del canvi; el prefix consumit s'avança amb el cursor `change_head`, sense desplaçar la cua. Quan el prefix es trenca enmig d'una parella, aquesta es manté pendent i només es resten els elements consumits; alliberar un socket només marca amb tomba el seu canvi i elimina el pendent corresponent, i la cua es comprimeix de cop en el proper enviament, sense reordenar la resta d'índexs per socket.
- Alliberament diferit per partició: quan es tanca un bucle amb descriptors en préstec, els elements d'alliberament s'encueuen agrupats pel bucle al qual pertanyen; cada torn només recull el grup del propi bucle, els pendants d'alliberament d'altres bucles no participen de l'escaneig i els grups de bucles desapareguts s'alliberen uniformement per aquest fil abans que el nucli ho completi.
- Adaptació automàtica de la pàgina base i l’alineació: el búfer per lots de `getattrlistbulk` s’arrodoneix cap amunt segons `hio_buf::page_byte()`; els intervals de `F_PREALLOCATE` s’arrodoneixen cap enfora segons `hio_buf::io_align()` (amb una pàgina base de com a mínim 4 KiB), i ja no es considera 4 KiB com a mida de pàgina d’Apple Silicon.
- Despertament entre fils: `MacWake` manté un senyal de vigília compartit i un `EVFILT_USER` ja registrat; quan el bucle objectiu executa, només es modifica el senyal, i només quan el bucle objectiu està inactiu o a punt d'aturar-se s'entra al nucli amb `NOTE_TRIGGER`.
- Col·locació per qualitat de servei: `MacTopo` interpreta els nuclis de rendiment i d'eficiència a partir de `hw.perflevel*`, i en col·locar assigna la classe de qualitat de servei de `pthread` i adjunta una indicació d'afinitat de memòria cau Mach; el bucle d'esdeveniments usa `QOS_CLASS_USER_INTERACTIVE`, els fils de treball bloquejants poden obtenir `QOS_CLASS_UTILITY` mitjançant `background_worker_init`, i si el nucli la rebutja només es manté la classe heretada; la classe del pool de disc es detecta per `hio_fsblock` per si mateix.
- Pool de disc opcional: `hio_fsblock::FsPool` s'activa en la primera operació de fitxers; els fils de treball es fixen en nuclis de rendiment amb `QOS_CLASS_USER_INITIATED` per evitar el cost del despertar entre clústers en rafes síncrones; el nucli i els fils de treball comuniquen mitjançant dues files circulars d'un productor i un consumidor alineades a 128 octets, amb ranures limitades a una línia de memòria cau (`FsOp` ≤ 48 octets, `SubJob` i `DoneJob` ≤ 64 octets), i els contenidors lliures d'`OpenPath` i `IovSet` tornen al pool per a la reutilització.
- Destrucció síncrona: el `Drop` de `MacFile` i `MacSock` allibera directament els descriptors i els registres de preparació al fil crident mitjançant `file_drop` / `sock_drop` per defecte, sense assignar tasques i sense dependre de l'execució del cicle.
- Talls ortogonals de funcionalitats: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` i `signal` es controlen per separat, i les primitives corresponents s’incorporen segons calgui.

## Control de funcions

- Funcionalitats buides per defecte: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns` i `AuxDrain`
- `net` (activant també `hio_posix/net`, `hio_reactor/net`, `ihash` i `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf` i taula de disponibilitat compartida de `hio_reactor`
- `tcp` (activant també `net`, `hio_posix/tcp` i `hio_reactor/tcp`): implementació de `TcpDriver`, establiment de connexions amb `connectx`, recepció i transmissió per vectors i paquets gestionats segons l’indicació de `kevent64_s::data`
- `idle` (activant també `tcp`, `hio_posix/idle` i `hio_slab/idle`): `IdlePoll`, un selector `kqueue` privat i d’un sol ús destinat a la supervisió per lots en estat inactiu
- `udp` (activant també `net`, `hio_posix/udp` i `hio_reactor/udp`): implementació de `UdpDriver`, recepció i transmissió per lots, recepció i transmissió ECN i verificació de la destinació dels sòcols connectats
- `uds` (activant també `net`, `hio_posix/uds` i `hio_reactor/uds`): `UdsDriver` i `UdsHandlePassDriver` (transmissió atòmica de múltiples descriptors amb `SCM_RIGHTS`)
- `fs` (activant també `hio_fsblock` i `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` de `hio_fsblock`, tot el conjunt d'operacions asíncrones sobre fitxers i `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (activant també `hio_posix/fs`, `hio_fsblock` i `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/canonades) i `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); tant l'escaneig de directoris com el de la taula de muntatges s'executen al pool de disc
- `shm` (activant també `hio_posix/shm`): `ShmDriver` i `MacShm` (`shm_open` + `mmap`)
- `proc` (activant també `hio_posix/proc`): `ProcSpawnDriver` (herència de llista blanca de `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (activant també `hio_posix/tty`): `TtyDriver` i `MacRawGuard`
- `signal` (activant també `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` i `MacSignal` (`EVFILT_SIGNAL`)

Quan s'activen alhora `fs` i `tcp`, `MacDriver` implementa a més `SendFileHost` i `SendFileDriver`, i envia intervals de fitxer a un sòcol mitjançant `sendfile` de Darwin.

## Estructura de fitxers

- `src/lib.rs`: organització de mòduls, control de funcions i exportacions públiques a l'arrel del crate.
- `src/tune.rs`: deduccions pures independents de la plataforma: mapeig de classes de qualitat de servei, arrodoniment de temporitzacions d'espera a l'escala, arrodoniment d'intervals de `io_align` i retrocés de detecció, amb proves unitàries en amfitrions no Darwin.
- `src/topo.rs`: interpretació de la topologia i col·locació per qualitat de servei de `MacTopo`, detecció de pàgina base i baixa bateria, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: senyal de vigília compartit i implementació de despertament amb `EVFILT_USER` de `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` i el bucle d'esdeveniments de `kevent64`, l'estat de disponibilitat compartit `ReactorInner`; la llista temporal utilitza el cursor `change_head` i marcadors de làpida per eliminar el moviment socket a socket, `compact_dead_change` compacta d'una vegada en la propera tramesa, els alliberaments i els canvis d'interès d'escriptura entren a `hio_slab::DeferQueue`, i el buidatge auxiliar de registres reutilitza `hio_posix::aux`.
- `src/watch.rs`: implementació de `WatchDriver` per al monitoratge de directoris, sortides de processos i descriptors de fitxer en brut; la taula de ranures reutilitza `hio_slab::GenSlab`, els tokens de monitoratge reserven el bit superior com a marca de watch, i els handles tancats entren a la cua de diferiment `DeferQueue`.
- `src/net.rs`: implementacions de `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf` i `ReactorHost`, així com el reenvi de `NetDriver` / `NetStdDriver` al motor compartit.
- `src/tcp.rs`: reenviament de `TcpDriver`, establiment de connexions amb `connectx`, implementació de `SendFileHost` (un sol `sendfile`, amb límit `u64::MAX`) i enviament dispers amb `writev` de `StreamVecHost`.
- `src/udp.rs`: reenvi de `UdpDriver` i processament per lots de `recvmsg_x`/`sendmsg_x` de `UdpBatchHost` amb retrocés paquet per paquet.
- `src/uds.rs`: reenvi de `UdsDriver`; les adreces de domini Unix, l'associació i la recollida de rutes obsoletes les proporciona el motor compartit i `hio_posix::uds`.
- `src/fs.rs`: descriptors opaques de `MacFile`, associació de `FsBlockHost`, reenvi de `FsDriver` i `SendFileDriver`; `file_alloc` arrodoneix l'interval a `io_align` abans de passar-lo al pool de disc, el pool de disc i les operacions de fitxers generals venen de `hio_fsblock`, i les utilitats de fitxers POSIX de `hio_posix`.
- `src/fs_bulk.rs`: escombratge massiu i lectura de informació de volum amb `getattrlistbulk` de `FsBulkDirDriver`; el búfer massiu s'arrodoneix cap amunt a la pàgina base.
- `src/fs_ext.rs`: lectura i escriptura disperses, bloqueig per rangs, enllaços i marques de temps de `FsExtDriver`.
- `src/net_ext.rs`: ajust de sòcols, inspecció sense consum i datagrames dispersos de `NetExtDriver`.
- `src/uds_pass.rs`: transferència de múltiples handles amb `SCM_RIGHTS` i `MAX_PASS_FD`.
- `src/mount.rs`: instantànies de la taula de muntatges amb `EVFILT_FS` + `getfsstat` i fusió de diferències (reutilitzant `hio_trait::diff_mount_li`; els canvis en l'espai restant i en la capacitat total no es compten com a remuntatges); les ranures de handles reutilitzen `hio_slab::GenSlab`, i la mida de bloc, la capacitat total i la capacitat disponible es prenen directament de `statfs`; el filtre es registra abans de la primera instantània, i tant les instantànies com `pathconf` s'executen al pool de disc.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` i `tcp.rs` cobreixen l'anàlisi d'objectius per a submissió en búfer, taula de preparació, detecció de plataforma, confirmació de senyals i alliberament retardat de descriptors tancats; les proves d'integració com ara `tests/net_ready.rs` es troben al directori arrel de `tests/`.
- `examples/wake_cancel.rs`: demostració de despertament entre fils, buidat auxiliar, sol·licituds en espera i recollida en ocisi.

## Ús i interfícies

El següent exemple complet i executable correspon a [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Dessert entre fils, buidat auxiliar i enviament temporal en un sol bucle d'esdeveniments de macOS.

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

  /// Temps que es permet executar al bander.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Interval entre dos desperts del bander.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Límit de curta espera per acabar la demostració.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Nombre d'entrades que el productor empunya en cada despertar.
  const ITEM_CNT: usize = 3;

  /// Fonts auxiliars que el bucle buida abans i després de cada espera.
  struct DrainHook {
    /// Nombre d'entrades que el productor ha empunyat però el bucle encara no ha alliberat.
    pending: Arc<AtomicUsize>,
    /// Nombre d'entrades que aquest ganxo allibera durant el cicle de vida del bucle.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Executa la demostració.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS no pot fixar el id d'un fil; en col·locar, es sol·licita la classe de qualitat de servei del nucli triat,
    // i s'adapta una indicació d'afinitat de memòria cau Mach al seu costat.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // El bucle només reté una referència feble; la font gestiona el seu propi cicle de vida.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Un fil d'SO ordinari no reté el bucle, per tant només incrementa el comptador de desperts,
    // i empunya feina per al buidat auxiliar.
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
    // Un despertar que arriba abans que el bucle torni a l'oci només convertirà el següent torn en un
    // escaneig no bloquejant sense esdeveniments del nucli; per això el bander continua despertant fins que recull un veritable esdeveniment de despertar.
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

    // Una construcció bàsica no conserva cap canvi del nucli, per tant la brossada no entrega res.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Una espera limitada, fins i tot sense completar-se, tornarà quan expiri el temporitzador.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // La recollida d'oci allibera els búfers que la rafa buidada ha deixat.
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

### Controlador bàsic i despertament entre fils

- `MacPlatform` implementa `Platform`; `probe_topo` retorna `MacTopo`; `new_driver` crea un `Rc<MacDriver>` lligat al fil actual i un `MacWake` transmissible entre fils, i intenta establir el fil actual a `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` és equivalentment utilitzable; `new_with_tick` rep directament l'escala d'espera.
- `MacDriver` implementa `IoDriver` i ofereix `flush_submit`, `submit_wait`, `reclaim_idle` i `local_wake`. `submit_wait(None)` espera fins a completar, despertar o senyal; `Some(d)` limita la durada de l'espera; un cop s'instal·la l'escala, una espera no nul·la s'arrodoneix cap amunt a aquesta, sense escala instal·lada o espera nul·la es manté la durada original, i un temporitzament que superi `i32::MAX` segons es retalla.
- `MacDriver` té també `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` i `register_aux_drain`. Amb `net` activat ofereix `ready_live_cnt` i `ready_seg_cnt`; amb `fs` activat ofereix `fs_pool_started` i `fs_pool`.
- `AuxDrain::drain` retorna el nombre d'entrades tractades en el cicle actual. `submit_wait` buida les fonts registrades abans d'adormir-se i una altra vegada en tornar, de manera que les entrades inserides pel fil principal no calgui esperar un temporitzador, i les entrades inserides per altres fils arribin conjuntament amb el despertament.
- `MacWake` implementa `RemoteWake`; `wake` es pot cridar des de qualsevol fil. En tancar el mànec, la crida esdevé un no-operació; quan el bucle objectiu executa, només es configura el senyal compartit, i només quan el bucle objectiu està inactiu es dispara `EVFILT_USER`.

### Detecció de topologia i rellotge

- `MacTopo` implementa `Topology`, llegeix `hw.nperflevels` i `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; marca el nivell zero com a nucli de rendiment i la resta com a nuclis d'eficiència; si falta aquest arbre, retrocedeix a `hw.logicalcpu`, `hw.ncpu` i `hw.physicalcpu`.
- `pin_current` configura `QOS_CLASS_USER_INTERACTIVE` o `QOS_CLASS_UTILITY` segons el tipus de nucli i escriu una etiqueta d'afinitat de memòria cau amb `thread_affinity_policy`; `pin_verify` llegeix la política d'afinitat; si el nucli no admet la consulta, s'usa l'indicació de qualitat de servei del propi fil.
- `probe_page_byte` prioritza llegir `hw.pagesize`; si falla, retrocedeix a `hio_buf::page_byte()`, i després a 4 KiB; `probe_low_power` només llegeix `HIO_LOW_POWER`, absent o `0` dona `false`, i no s'activa el bucle actiu per un error de detecció.
- `profile_env` combina pàgina base, baixa bateria i predefinició en `ProfileEnv`; macOS no té NUMA ni cgroup, per tant ambdós es mantenen tancats.
- `background_worker_init` es pot passar directament a `hio_exec::BlockingCfg::with_worker_init`; `MacDriver` en crear estableix el fil actual a la classe interactiva amb el mateix primitiu. Ambdós fan servir `pthread_set_qos_class_np` per establir el fil actual, i en fallar només es manté la classe heretada.
- `MacClock` implementa `Clock`; `now_ns` i `mono_now_ns` llegeixen `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Aquest rellotge el proporciona commpage; la mostra no entra al nucli i manté la monotonia durant tot el cicle de vida del procés.
- El mòdul `platform` només existeix en compilacions per a macOS; `IS_NATIVE` és sempre cert.

### Nivells adaptius de maquinari

- La mida de pàgina es baseja en `hw.pagesize`; `io_align` pren `max(4 KiB, page_byte)`; les pàgines de 16 KiB d'Apple Silicon limiten així tant els búfers d'E/S directa com els intervals de preallocació.
- El bucle d'esdeveniments per defecte manté l'espera exacta del cridador; quan `new_with_tick` rep una escala no nul·la, un temporitzament limitat s'arrodoneix cap amunt a aquesta, i una espera de zero continua fent només un escaneig no bloquejant.
- Els nuclis P/E es determinen per `hw.perflevel*`; si falten, tots es tornen nuclis de rendiment; el bucle d'esdeveniments pren la classe interactiva, els fils bloquejants poden instal·lar la classe utilitat, l'assignació pot fallar segurament en execució, i els fils ja lligats a nucli mantenen la seva classe.
- La baixa bateria es declara pel cridador mitjançant `HIO_LOW_POWER` (no buida i no `0` per activar); en posar, l'executor força `Interrupt` i tanca NAPI; el backend de macOS no especula per si mateix sobre l'estat de la bateria.

### Socquets i memòries intermèdies generals

Cal activar la funció `net`.

- `UnboundSock` encapsula un descriptor que encara no ha estat assignat a cap bucle; implementa `AsRawFd` i `AsFd`, permet consultar la família de protocol i el tipus amb `domain` i `sock_type`, i es pot traslladar per valor entre nuclis.
- `MacSock` és un socquet adoptat pel bucle; ofereix `raw_fd`, `domain`, `sock_type` i `AsRawFd`. Aquest tipus no es pot traslladar entre fils; en destruir-se, es retorna la ranura de disponibilitat.
- `MacBufPool` i `MacManagedBuf` són, respectivament, els alias de tipus de `hio_buf::ManagedBufPool` i `ManagedBuf`, i comparteixen la mateixa implementació que altres backends. El grup ofereix `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` i `mapped_byte_cnt`; els búfers ofereixen `len`, `cap`, `is_empty`, `class` i `as_slice`, i implementen `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` i `SetLen`.
- `MacDriver` implementa `NetDriver` i ofereix `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` i el `sock_drop` per defecte. Els descriptors nous es configuren uniformement com a no bloquejants, amb `FD_CLOEXEC` i `SO_NOSIGPIPE`, i s'aplica, segons `SockCfg`, la reutilització d'adreces, `TCP_NODELAY`, els búfers d'entrada i sortida i `IPV6_V6ONLY`. També hi ha `suspend_sock` i `resume_sock`: quan s'hibernen en estat inactiu, només es treu el filtre del bucle principal i es conserven el descriptor i la ranura de preparació; en reprendre'ls, es tornen a connectar in situ, sense tornar a adoptar-los ni assignar-los un estat de preparació.
- La codificació d'adreces escriu `sin_len` o `sin6_len`; en decodificar, primer es valida que la longitud sigui suficient per cobrir la família d'adreces i la variant corresponent, i després es llegeixen els camps.

### Transmissió TCP i enviament de fitxers

- En activar la funció `tcp`, `MacDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- `tcp_connect_with` crida `connectx` per enviar el primer paquet juntament amb el SYN; quan el nucli el rebutja, l'error es propaga directament, sense tornar a provar-lo mitjançant el `connect` habitual ni substituir-ne la causa original. Un cop completada la connexió asíncrona, `SO_ERROR` permet distingir entre èxit i rebuig.
- L'enviament i la rebuda vectorials fan servir `readv` i `writev`; fins a 16 `iovec` es col·loquen a la pila; en excedir-lo, es mouen al heap i estan limitats per `IOV_MAX`. `tcp_send_zc` no té camí de còpia zero a Darwin i és equivalent a `tcp_send`.
- `tcp_recv_managed` llegeix l'indicació de bytes que acompanya l'esdeveniment de disponibilitat; si cal, verifica amb `FIONREAD` i una `MSG_PEEK`, i després pren a préstec el bloc del pool de mida mínima segons l'indicació; si l'indicació no és vàlida, retorna el bloc del pool i torna a adormir-se.
- Quan s'activen simultàniament `fs` i `tcp`, `MacDriver::send_file_fd` conserva l'entrada de descriptor nu i, internament, reenvia a la lògica compartida `send_file_range`; `SendFileDriver::send_file_raw` analitza el descriptor de fitxer com a descriptor i passa per la mateixa entrada. La validació, l'evitació de la posició escrivible i la classificació d'errors es fan a hio_reactor; aquest crate només executa un únic `sendfile`: transmet d'una vegada la quantitat restant (`SendFileHost::TRANSFER_MAX` és `u64::MAX`). Darwin també retorna els bytes ja avançats quan es produeix `EAGAIN` o una interrupció per senyal; aquesta quantitat es passa com a avançament d'aquest pas a la lògica compartida.
- Una longitud zero retorna `Ok(0)` abans de capturar-la: `sendfile` ho interpretarà com una tramesa fins al final del fitxer. Quan la longitud és superior a zero, un desplaçament que superi el límit d'`off_t` genera `InvalidInput`; l'interval es talla a `off_t::MAX` i no es converteix en un desplaçament negatiu per sota del límit. Després de cada espera, es torna a analitzar el descriptor de destinació; si el descriptor ja s'ha tancat, abans de cridar el nucli es retorna `EBADF`.

### Processament per lots de UDP i ECN

Cal activar la funció `udp`.

- `MacDriver` implementa `UdpDriver`, que inclou configuració síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), tramesa i recepció asíncrona de paquets individuals i en lots (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), i vies ràpides no bloquejants (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- El límit màxim per lot el determina la capacitat del lot. `recvmsg_x` i `sendmsg_x` es resolen una sola vegada mitjançant `dlsym(RTLD_DEFAULT, ...)` en el primer ús al fil de control al qual pertanyen i es cacheen en una unitat local de fil; per tant, l'entrada per lots no llegeix cap variable atòmica. Si falta el símbol o es retorna `ENOSYS`, `ENOTSUP` o `EOPNOTSUPP`, es fa retrocés paquet a paquet a `recvmsg` i `sendmsg`. En una compilació de depuració, definir `HIO_MAC_UDP_NO_MSG_X` força el camí de retrocés; la variable i el símbol es llegeixen un cop per fil de control.
- `udp_send_connected` i `try_send_connected` ometen l'adreça de destinació en sòcis connectats per evitar que XNU rebutgi adreces explícites amb `EISCONN`; `udp_recv_connected` i `try_recv_connected` ometen l'adreça d'origen i només retornen el nombre de bytes, coherent amb la semàntica connectada del nucli.
- `MsghdrX` es declara segons `struct msghdr_x` de XNU; assercions en temps de compilació fixen el desplaçament de cada camp del `msghdr` públic i la mida i l'alineació globals a aquesta estructura.
- El receptor llegeix la classe de trànsit de cada paquet amb `IP_RECVTOS` o `IPV6_RECVTCLASS` i pren els dos bits inferiors com a punt de codi ECN; `set_tos_ecn` escriu a `IP_TOS` i `IPV6_TCLASS` respectivament.
- En enviament per lots d'un socquet connectat, primer s'obté el punt extrem amb `getpeername` i es compara paquet a paquet; en cas de discrepància es notifica `EISCONN`, evitant que `sendmsg_x` ignorï silenciosament l'adreça de destí en el camí ràpid de connexió.
- `set_gro` accepta la sol·licitud però no executa la fusion; `gso_max_seg` retorna 1; `udp_send_gso` entrega cada segment com a datagrama independent a la crida per lots.

### Socquets de domini Unix

Cal activar la funció `uds`.

- `MacDriver` implementa `UdsDriver` i ofereix `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`.
- El camí ha de ser un camí del sistema de fitxers no buit: els noms abstractes amb el primer byte NUL es rebutgen, i també s'informa d'error si un NUL intern o la longitud del camí més el NUL final no hi caben a `sun_path`; en codificar s'escriu `sun_len`, que cobreix la família d'adreces, el camí i el NUL final.
- `uds_bind`, en trobar `EADDRINUSE`, primer fa una connexió de prova per datagrama al camí: només les entrades obsoletes que continuen sent fitxers de socquet i retornen `ECONNREFUSED` es suprimiran i es tornarà a provar; els escoltadors actius, fitxers comuns, directoris i enllaços simbòlics no es toquen.

### Alliberament diferingit dels descriptors

- Els descriptors de la vigilància de directoris i de muntatges es destrueixen quan s'aprés l'estat del cicle, i cedeixen la ranura i el descriptor a la cua de diferiment local de fil `hio_slab::DeferQueue`; es tanquen en el següent cicle de `submit_wait`. El descriptor es manté obert fins que es completi `EV_DELETE`, per evitar eliminar una nova vigilància que reutilitzi el mateix símbol de descriptor.
- `MacSignal` es destrueix quan s'aprés l'estat del cicle i empeny la ranura i el marcador de generació a la cua de diferiment local de fil; el següent cicle de `submit_wait` completa l'alliberament de la ranura, `EV_DELETE` i el decrement del comptador d'arm a nivell de procés. En tancar el cicle, es descarten directament els elements restants de la cua d'aquest cicle, ja que l'apagada ja ha alliberat de manera unificada.
- Quan la cua d'alliberament de sockets és buida, s'ometeix el degradable de referències febles i el comparatiu de propietari; els torns d'oci no paguen aquest cost.
- `MacDirWatch` només genera esdeveniments de brutícia a nivell de directori (`name` buit, zero allocations de memòria apilada), i el cridador col·labora amb `FsBulkDirDriver` per tornar a escanejar; `EVFILT_VNODE` de XNU no proporciona el nom dels fitxers fills, de manera que el descriptior no guarda la ruta ni porta informació sobre l'estat de la instantània. Quan només se subscriu a `RENAME`, també es subscriu a `NOTE_WRITE` del directori; així, quan canvia el nom d'un element del directori, es genera una notificació de reescaneig `RenameTo` amb un nom buit.
- `getfsstat` de la taula de muntatges i `pathconf` de cada punt de muntatge es deleguen íntegrament a `MacDriver::fs_pool`; les cridades bloquejants en muntatges de xarxa o en volums externs en hibernació no aturen el fil del bucle d'esdeveniments.
- El monitoratge de muntatge registra primer `EVFILT_FS` dins de `mount_watch_open`; la primera crida a `mount_watch_next` només estableix la línia de base. En cada ronda posterior, primer es buida `dirty`, després s'obté una nova instantània i es fusionen les diferències; només si no hi ha canvis es pausa. Les notificacions arribades durant la creació de la instantània fan que la ronda següent es reactivi immediatament, en lloc de quedar-se sense processar. Les esperes concurrents sobre el mateix descriptior reben números d'instantània segons l'ordre de submissió; les instantànies antigues recuperades després d'una actualització es descarten i no fan retrocedir la línia de base.
- Les esperes de directori registren el waker mitjançant un token d'espera: la primera espera s'incorpora en línia i només en cas de contenció s'utilitza de manera mandrosa `GenSlab<Waker>`; en cancel·lar, només s'esborxa el registre propi, mentre que l'activació de l'esdeveniment desperta totes les esperes actives, però `pending` continua sent recollit per un únic esperant; les ranures d'espera de muntatge registren `WaitSet` segons l'esperant, i tant les esperes concurrents com les cancel·lacions només esborxen el registre propi.
- `dir_watch_close` i `mount_watch_close` comproven que el descriptiu pertanyi al propietari corresponent; les crides que travessen `MacDriver` retornen `InvalidInput`; els descriptius ja consumits continuen sent alliberats pel bucle del seu propietari durant la destrucció.

### Operacions de fitxers i pool de disc

Cal activar la funcionalitat `fs` o `watch`; l'escaneig de directoris i de la taula de muntatges de `watch` reutilitza el mateix grup de recursos de disc.

- `MacFile` ofereix `raw_fd`, `AsRawFd` i `Debug`. El descriptor es desa com `Rc<OwnedFd>`; les operacions en curs mantenen el seu propi clon, i fins i tot en cancel·lar el future i descartar el mànec, el tancament el fa l'últim propietari.
- `hio_fsblock::FsPool` s'activa sota demanda per `MacDriver::fs_pool`. `submit` retorna `FsFuture`; `submit_batch` retorna un `Vec<FsFuture<R>>` ordenat per l'ordre d'entrada, amb sortides `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` i `worker_qos` serveixen per a observació.
- `FsOp` ofereix `nop`, `callback`, i constructors insegurs `read_at` i `write_at` que exigeixen que el cridador garanteixi la supervivència del descriptor i la memòria intermèdia. Quan un future es descarta primer, es fa un curtircuit pel senyal de cancel·lació de la ranura de l'anell; la càrrega abandonada roman a la ranura i el fil principal la allibera quan buida els esdeveniments de finalització.
- Entre el fil principal i els fils de treball hi ha dos anells un productor–un consumidor de 256 ranures; cada un dels dos índexs ocupa una línia de memòria cau de 128 bytes; abans que el fil de treball s'adormi i abans que el fil principal tocï el timbre, s'executa una barrera `SeqCst` per evitar que a ARM64 el reordenament d'escriutes i lectures faci perdre el despertament. El fil de treball captura el pànic de l'operació i publica una finalització d'error, evitant que la ranura de l'anell es perdi permanentment.
- `MacDriver` implementa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` per defecte, així com `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin no té `O_DIRECT`; `Cap::direct_io` és veritable, i en obrir es tanca la memòria cau unificada del descriptor amb `F_NOCACHE`; rebutjar aquesta sol·licitud faria fallar l'obertura; `no_cache` només intenta tancar la memòria cau. La lectura i l'escriptura ordinaris es deleguen als fils de treball amb `pread` i `pwrite` respectivament, amb una longitud per operació no superior a `i32::MAX`; els descriptors amb `O_APPEND` fan servir `write`, perquè XNU descarta la semàntica d'adapar en `pwrite`.
- A `file_sync`, `SyncMode::Data` i `SyncMode::Barrier` fan servir `F_BARRIERFSYNC`, i `SyncMode::Full` fa servir `F_FULLFSYNC`; si el volum no admet l'ordre corresponent, es retrocedeix a `fsync`. `fs_sync_dir` obre el directori amb `O_DIRECTORY` i executa `F_FULLFSYNC`.
- `file_alloc` primer arrodoneix `[off, off + len)` cap a l'exterior a `io_align`, i després reserva fins al final objectiu amb `F_PREALLOCATE` i `F_PEOFPOSMODE`, primer demanant contigüitat i, en fallar, provant sense contigüitat; si l'arrodoniment supera `i64::MAX`, es manté l'interval original per al control de rang, i les sol·licituds que ja estaven fora de límit tornen entrada no vàlida sense reobertura.
- Els descriptors oberts amb `F_NOCACHE` no passen per la memòria cau unificada; els búfers de lectura/escriptura i els intervals de fitxer haurien de caure en fronteres d'`io_align`; el costat del búfer el garanteix `hio_buf::AlignedBuf`, i `file_advise` fa servir `F_RDAHEAD` per activar/desactivar la lectura seqüencial anticipada, mentre que `Advise::DontNeed` torna directament.

### Compilació creuada en objectius no macOS

En destinacions no macOS no es compilen els mòduls de conductor, xarxa ni fitxers, ni existeix el mòdul `platform`; el crate només reté un mòdul arrel buit. Així, el workspace superior pot completar la compilació i comprovació de plataforma múltiple en entorns com Linux, Windows, etc.
