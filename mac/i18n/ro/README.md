# hio_mac

Backendul macOS pentru runtime-ul hio, implementat direct pe interfața `kevent64` a `kqueue`, furnizează buclei de execuție pe un singur nucleu gestionarea topologiei și a calității serviciului, trezirea între-țișii, memoria cache a gatației socket-urilor, TCP, UDP, socket-uri Unix Domain și o piscină de fișiere pornită la cerere.

macOS nu dispune de `eventfd` și nu permite operații asincrone către socket-uri. `hio_mac` susține bucla printr-un descriptor `kqueue`; trimiterea, recoltarea și trezirea se converg pe aceeași cale; fișierele obișnuite nu pot fi conduse de `kqueue` și sunt preluate de țișea piscinii de fișiere pornite la cerere.

## Trăsături esențiale

- Bucle de evenimente cu descriptor unic: trimiterea, recoltarea și trezirea împart un singur `kqueue`; modificările se transmit kernel-ului în loturi de 128, cu citirea răspunsului `EV_ERROR`; plafonul lotului de evenimente este tot 128.
- Gatație pe front activ: la prima adoptare se stochează provizoriu `EVFILT_READ` și `EVFILT_WRITE` (`EV_CLEAR`), iar înregistrările se trimit în lot odată cu următoarea rundă de `submit_wait`; în regim staționar, transmiterea și primirea nu mai transmit modificări; împachetarea descriptorului partajează `hio_reactor::Sock` din motorul comun, conectat direct la memoria cache pe un singur nucleu `Rc<SockReady>`, calea caldă fiind fără lock. După trimiterea cu succes, se scrie direct `set_registered(true)` conform prefixului consumat, fără a mai decodifica `udata` sau a căuta în tabel; costul marcării filtrului pereche este independent de lungimea modificării. Prefixul consumat este avansat de cursorul `change_head`, fără a mai deplasa coada. Când prefixul este trunchiat în mijlocul unei perechi, perechea rămâne așteptată și se scade doar numărul consumat; eliberarea unui socket marchează cu tombstone doar modificările lui și elimină elementele așteptate corespunzătoare, coada fiind comprimată într-o singură operație la următoarea trimitere, fără a mai rearanja restul indexurilor pentru fiecare socket.
- Eliberare partitionată amânată: când bucla care împrumută un descriptor este închisă, elementele de eliberare sunt grupate pe buclele de apartenență și puse în coadă; fiecare rundă preia doar grupul buclei curente, elementele de eliberat din alte bucle nu participă la scanare, iar grupurile ale buclor dispărute sunt eliberate uniform de țișul curent înainte de finalizarea în nucleu.
- Pagini de bază și aliniere adaptivă: bufferul batch al `getattrlistbulk` se rotunjește în sus conform `hio_buf::page_byte()`; intervalele `F_PREALLOCATE` se rotunjește în afară conform `hio_buf::io_align()` (pagini de bază de cel puțin 4 KiB), fără a mai trata 4 KiB ca dimensiune de pagiu pentru Apple Silicon.
- Trezire inter-threads: `MacWake` deține un indicator comun de stare activă și un `EVFILT_USER` înregistrat; când bucla țintă rulează, se modifică doar indicatorul, iar intrarea în kernel prin `NOTE_TRIGGER` are loc doar când ținta este în somn sau pe cale să intre în somn.
- Plasare pe calitatea serviciului: `MacTopo` derivează nucleele de performanță și nucleele de eficiență din `hw.perflevel*`; la plasare se setează clasa de calitate a serviciului `pthread` și se atașează indicatorii de afinitate a cache-ului Mach; bucla de evenimente preia `QOS_CLASS_USER_INTERACTIVE`, țișele de lucru blocante pot prea `QOS_CLASS_UTILITY` prin `background_worker_init`; când nucleul respinge, se păstrează doar clasa moștenită; clasa worker a piscinii de disc este detectată de `hio_fsblock`.
- Piscină de disc opțională: `hio_fsblock::FsPool` pornește la prima operație de fișier, țișele de lucru rezidă pe nucleele de performanță cu `QOS_CLASS_USER_INITIATED`, evitând plata întârzierii de trezire inter-cluster la momente de vârf sincrone; nucleul și țișele de lucru comunică prin două inele single-producer single-consumer aliniate la 128 de octeți, sloturile inelului fiind limitate la o singură linie de cache (`FsOp` ≤ 48 octeți, `SubJob` și `DoneJob` ≤ 64 octeți), iar cutiile `OpenPath` și `IovSet` libere sunt reciclate în piscină.
- Distruccie sincronă: `Drop` pentru `MacFile` și `MacSock` eliberează direct descriptorii și înregistrările de gata-socket prin `file_drop` / `sock_drop` implicite, pe firul apelant, fără a aloca sarcini și fără a depinde de bucla de execuție.
- Felii de caracteristici ortogonale: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` sunt controlate individual, introducând primitivele corespunzătoare la nevoie.

## Poarte de funcționalități

- Caracteristici goale implicite: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (activează concomitent `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabelul de gatare partajat al `hio_reactor`
- `tcp` (activează concomitent `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementarea `TcpDriver`, stabilirea conexiunilor prin `connectx`, transmitere și recepție vectorială, recepție gestionată pe baza indiciilor din `kevent64_s::data`
- `idle` (activează concomitent `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, selector privat unicat `kqueue` destinat ascultării batch în perioadele de inactivitate
- `udp` (activează concomitent `net`, `hio_posix/udp`, `hio_reactor/udp`): implementarea `UdpDriver`, transmitere și recepție batch, ECN pentru transmitere și recepție, validarea destinației socket-ului conectat
- `uds` (activează concomitent `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (transfer atomic multi-handle prin `SCM_RIGHTS`)
- `fs` (activează concomitent `hio_fsblock`, `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` din `hio_fsblock`, setul complet de operațiuni asincrone pe fișiere și `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (activează concomitent `hio_posix/fs`, `hio_fsblock` și `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipe-uri) și `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); scanarea directoarelor și a tabelelor de montare se execută pe pool-ul de discuri
- `shm` (activează concomitent `hio_posix/shm`): `ShmDriver` și `MacShm` (`shm_open` + `mmap`)
- `proc` (activează concomitent `hio_posix/proc`): `ProcSpawnDriver` (moștenire pe listă albă prin `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (activează concomitent `hio_posix/tty`): `TtyDriver` și `MacRawGuard`
- `signal` (activează concomitent `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` și `MacSignal` (`EVFILT_SIGNAL`)

Când `fs` și `tcp` sunt activate simultan, `MacDriver` implementează suplimentar `SendFileHost` și `SendFileDriver`, trimițând intervale de fișiere către socket-uri prin `sendfile` din Darwin.

## Dispoziție fișiere

- `src/lib.rs`: organizarea modulelor, poartele de funcționalități și exporturile publice la rădăcina crate-ului.
- `src/tune.rs`: Deducție pură, independentă de platformă: maparea claselor de calitate a serviciului, rotunjirea timpilor de așteptare la tick, rotunjirea intervalului `io_align` și recarea la detectare, testabilă pe gazde non-Darwin.
- `src/topo.rs`: Analizarea topologiei `MacTopo` și plasarea pe calitate a serviciului, detectarea paginii de bază și a modului de consum redus, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: indicatorul comun de stare activă și implementarea trezirii `EVFILT_USER` prin `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` și bucla de evenimente `kevent64`, starea de gatare partajată `ReactorInner`; lista de stocare temporară elimină mutarea per-socket prin cursorul `change_head` și marcajele tombstone, `compact_dead_change` comprimă totul la următoarea trimitere, eliberările și modificările interesului de scriere intră în `hio_slab::DeferQueue`, golirea auxiliară a înregistrărilor reutilizează `hio_posix::aux`.
- `src/watch.rs`: implementarea `WatchDriver` pentru monitorizarea directoarelor, ieșirea proceselor și descriptorii nudați; tabelul de sloturi reutilizează `hio_slab::GenSlab`, tokenurile de monitorizare păstrează bitul superior ca marcaj de watch, handle-urile închise intră în coada de întârziere `DeferQueue`.
- `src/net.rs`: Implementările `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, precum și forward-ul `NetDriver` / `NetStdDriver` către motorul comun.
- `src/tcp.rs`: redirecționarea `TcpDriver`, stabilirea conexiunilor prin `connectx`, implementarea `SendFileHost` (un singur `sendfile`, cu limita `u64::MAX`) și trimiterea dispersată prin `writev` a `StreamVecHost`.
- `src/udp.rs`: Forward-ul `UdpDriver` și procesarea în lot a `recvmsg_x`/`sendmsg_x` din `UdpBatchHost` cu recare pachet cu pachet.
- `src/uds.rs`: Forward-ul `UdsDriver`; adresele Unix Domain, legarea și reciclarea căilor vechi sunt furnizate de motorul comun și `hio_posix::uds`.
- `src/fs.rs`: Descriptorul opac `MacFile`, legarea `FsBlockHost`, forward-ul `FsDriver` și `SendFileDriver`; `file_alloc` rotunjește intervalul la `io_align` înainte de a-l transmite piscinei de disc, piscina de disc și operațiile de fișier generale provin din `hio_fsblock`, operațiile auxiliare POSIX din `hio_posix`.
- `src/fs_bulk.rs`: Scăparea în lot `getattrlistbulk` și citirea informațiilor de volum din `FsBulkDirDriver`; buffer-urile în lot se rotunjesc la pagina de bază.
- `src/fs_ext.rs`: citire și scriere dispersată, blocări de interval, legături și marcaje temporale în `FsExtDriver`.
- `src/net_ext.rs`: optimizarea socket-urilor, inspecția fără consum și datagramele dispersate în `NetExtDriver`.
- `src/uds_pass.rs`: transferul multi-handle prin `SCM_RIGHTS` și `MAX_PASS_FD`.
- `src/mount.rs`: instantanee ale tabelului de montare și fuzionarea diferențelor prin `EVFILT_FS` + `getfsstat` (reutilizând `hio_trait::diff_mount_li`, fără a considera modificările spațiului rămas sau total drept remontări); sloturile de handle reutilizează `hio_slab::GenSlab`, dimensiunea blocului, capacitatea totală și cea disponibilă sunt preluate direct din `statfs`; filtrele se înregistrează înainte de prima instantanee, iar instantaneele și `pathconf` se execută pe pool-ul de discuri.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` și `tcp.rs` acoperă analiza țintelor pentru commit-uri temporare, tabelele de gata, detectarea platformei, confirmările de semnal, eliberarea întârziată și închiderea handle-urilor; testele de integrare precum `tests/net_ready.rs` se află în directorul rădăcină `tests/`.
- `examples/wake_cancel.rs`: demonstrație a trezirii inter-threads, golirii auxiliare, trimiteri în stadiu intermediar și recuperării la inactivitate.

## Utilizare și interfață

Următorul exemplu complet rulabil corespunde [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Trezirea între-țișii, golirea auxiliară și trimiterea provizorie pe o singură buclă de evenimente macOS.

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

  /// Durata permisă țișului trimițător să ruleze.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervalul dintre două treziri ale țișului trimițător.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Limita scurtă de așteptare pentru încheierea demonstrației.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Numărul de intrări împinse de producător la fiecare trezire.
  const ITEM_CNT: usize = 3;

  /// Sursele auxiliare golite de buclă înainte și după fiecare așteptare.
  struct DrainHook {
    /// Numărul de intrări împinse de producător dar neeliberate încă de buclă.
    pending: Arc<AtomicUsize>,
    /// Numărul de intrări eliberate de acest hook pe durata ciclului de viață al buclei.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Rulează demonstrația.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS nu poate fixa ID-ul țișului; la plasare se solicită clasa de calitate a serviciului pe nucleul ales,
    // și se atașează indicatorii de afinitate a cache-ului Mach.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Bucla deține doar o referință slabă; sursele își gestionează singure ciclul de viață.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Țirurile de sistem obișnuite nu dețin bucla, deci doar cresc contorul de treziri,
    // și împing lucrări pentru golirea auxiliară.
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
    // Trezirile care ajung înainte ca bucla să revină la așteptare vor transforma doar următoarea rundă într-o
    // scanare neblocantă fără evenimente din nucleu, deci țișul trimițător trezește continuu până se recoltează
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

    // Construcția de bază nu stochează provizoriu nicio modificare de nucleu, deci golirea nu transmite nimic.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Așteptarea cu limită de timp revine la expirarea cronometrului chiar dacă nu s-a finalizat nimic.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Recuperarea din așteptare eliberează buffer-urile lăsate de momentele de vârf golite.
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

### Motor de bază și trezire inter-threads

- `MacPlatform` implementează `Platform`, `probe_topo` returnează `MacTopo`, `new_driver` creează un `Rc<MacDriver>` legat de țișul curent și un `MacWake` transmisibil între-țișii, și încearcă să seteze țișul curent pe `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` este echivalent și disponibil; `new_with_tick` primește direct tick-ul de așteptare.
- `MacDriver` implementează `IoDriver`, oferind `flush_submit`, `submit_wait`, `reclaim_idle` și `local_wake`. `submit_wait(None)` așteaptă finalizare, trezire sau semnal, `Some(d)` limitează durata așteptării; după instalarea tick-ului, așteptările neblocate se rotunjesc în sus la tick, așteptările zero sau tick-ul neinstalat păstrează durata originală, iar timpii de expirare care depășesc `i32::MAX` secunde sunt trunchiate.
- `MacDriver` mai oferă `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` și `register_aux_drain`. Cu `net` activat se oferă `ready_live_cnt`, `ready_seg_cnt`; cu `fs` activat se oferă `fs_pool_started` și `fs_pool`.
- `AuxDrain::drain` returnează numărul de intrări procesate în această rundă. `submit_wait` golește sursele înregistrate o dată înainte de somn și o dată la returnare, astfel încât intrările push-uite de firul de nucleu nu trebuie să aștepte un temporizator, iar cele push-uite de alte fire ajung odată cu trezirea.
- `MacWake` implementează `RemoteWake`; `wake` poate fi apelat din orice fir. După închiderea mănușii, apelul devine o operație nulă; dacă bucla țintă rulează, se setează doar indicatorul comun, iar `EVFILT_USER` se declanșează doar când ținta este inactivă.

### Detectarea topologiei și ceasul

- `MacTopo` implementează `Topology`; citește `hw.nperflevels` precum și `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, marcând nivelul zero ca nucleu de performanță și restul ca nuclee de eficiență; în absența acestui arbore, se revine la `hw.logicalcpu`, `hw.ncpu` și `hw.physicalcpu`.
- `pin_current` setează `QOS_CLASS_USER_INTERACTIVE` sau `QOS_CLASS_UTILITY` în funcție de tipul nucleului și scrie eticheta de afinitate la cache prin `thread_affinity_policy`; `pin_verify` citește înapoi politica de afinitate, iar dacă kernel-ul nu suportă interogarea, se folosește indiciul de clasă de service al firului curent.
- `probe_page_byte` citește preferințial `hw.pagesize`, recuiază la `hio_buf::page_byte()` la eșec, apoi la 4 KiB; `probe_low_power` citește doar `HIO_LOW_POWER`, lipsa sau valoarea `0` înseamnă `false`, nu se activează polling-ul activ la eșecul detectării.
- `profile_env` combină pagina de bază, consumul redus și presetările într-un `ProfileEnv`; macOS nu are NUMA și nici cgroup, cele două rămân dezactivate.
- `background_worker_init` poate fi transmis direct către `hio_exec::BlockingCfg::with_worker_init`; la crearea `MacDriver`, același primativ setează țișul curent pe clasa interactivă. Ambele folosesc `pthread_set_qos_class_np` pentru a seta țișul curent; la eșec se păstrează doar clasa moștenită.
- `MacClock` implementează `Clock`; `now_ns` și `mono_now_ns` citesc `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Acest ceas este furnizat de commpage; eșantionarea nu intră în apel de sistem și rămâne monoton pe durata vieții procesului.
- Modulul `platform` există doar în compilări macOS; `IS_NATIVE` este întotdeauna adevărat.

### Trepte de adaptare hardware

- Mărimea paginii este dată de `hw.pagesize`, iar `io_align` preia `max(4 KiB, page_byte)`; paginile de 16 KiB de pe Apple Silicon constrain astfel și buffer-urile de I/O direct și intervalele de prealocare.
- Bucla de evenimente păstrează implicit așteptarea exactă a apelantului; când `new_with_tick` primește un tick nenul, timpii de expirare cu limită se rotunjesc în sus la acel tick, așteptarea zero rămâne o singură scanare neblocantă.
- Nucleele P/E sunt determinate din `hw.perflevel*`; la lipsă, toate recuizează la nucleu de performanță. Bucla de evenimente preia clasa interactivă, țișele blocante pot instala clasa utilitară, configurarea poate eșua în siguranță în execuție, iar țișurile deja legate de nucleu își păstrează clasa de nucleu.
- Consumul redus este declarat de pornitor prin `HIO_LOW_POWER` (non-vide și diferit de `0` pentru activare); odată setat, runtime-ul forțează `Interrupt` și dezactivează NAPI, backendul macOS nu speculatează singur starea bateriei.

### Socket-uri generice și bufe

Necesită funcționalitatea `net` activată.

- `UnboundSock` encapsulează un descriptor care nu aparține încă unei bucle; implementează `AsRawFd` și `AsFd`, permite verificarea familiei de protocol și a tipului prin `domain` și `sock_type`, și se mută pe valoare între nuclee.
- `MacSock` este un socket adoptat de bucla; oferă `raw_fd`, `domain`, `sock_type` și `AsRawFd`. Tipul nu poate fi transmis între fire; la destrucție, slotul de gata este returnat.
- `MacBufPool` și `MacManagedBuf` sunt, respectiv, aliasuri de tip pentru `hio_buf::ManagedBufPool` și `ManagedBuf` și partajează aceeași implementare cu alte back-end-uri. Pool-ul oferă `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` și `mapped_byte_cnt`; buffer-ul oferă `len`, `cap`, `is_empty`, `class`, `as_slice` și implementă `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` și `SetLen`.
- `MacDriver` implementează `NetDriver` și oferă `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` și `sock_drop` implicit. Toate descriptorii noi sunt setați uniform ca non-blocanți, cu `FD_CLOEXEC` și `SO_NOSIGPIPE`; conform `SockCfg` se aplică reutilizarea adresei, `TCP_NODELAY`, bufferele de trimitere/recepție și `IPV6_V6ONLY`. Există, de asemenea, `suspend_sock` și `resume_sock`: în timpul suspendării inactive se elimină doar filtrul din bucla principală, păstrând handle-ul și slotul de gata; la reluare, se reatașează pe loc, fără re-adoptare și fără alocare nouă de stare de gata.
- Codificarea adreselor scrie în `sin_len` sau `sin6_len`; la decodificare se verifică mai întâi că lungimea acoperă familia de adrese și varianta corespunzătoare, apoi se citesc câmpurile.

### Transfer TCP și trimitere de fișiere

- Cu funcționalitatea `tcp` activată, `MacDriver` implementează `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` și `tcp_shutdown`.
- `tcp_connect_with` apelează `connectx` pentru a trimite primul pachet odată cu SYN; dacă nucleul respinge, eroarea este propagată direct, fără o nouă încercare prin `connect` obișnuit care ar suprascrie cauza originală. După finalizarea conexiunii asincrone, `SO_ERROR` distinge între succes și respingere.
- Primirea/trimiterea pe vectori folosește `readv` și `writev`; până la 16 `iovec` se alocă pe stivă, peste care se mută pe heap, limitat de `IOV_MAX`. `tcp_send_zc` nu are o cale zero-copy pe Darwin și este identic cu `tcp_send`.
- `tcp_recv_managed` citește indiciul de octeți din evenimentul de gata; dacă este necesar, verifică cu `FIONREAD` și un `MSG_PEEK`, apoi împrumută un bloc din piscină cu dimensiunea minimă corespunzătoare indiciului; dacă indiciul nu corespunde, se returnează blocul în piscină și se intră din nou în somn.
- Când `fs` și `tcp` sunt activate simultan, `MacDriver::send_file_fd` păstrează punctul de intrare cu descriptorul brut, redirecționând intern către scheletul partajat `send_file_range`; `SendFileDriver::send_file_raw` analizează handle-ul fișierului ca descriptor și folosește același punct de intrare. Validarea, evitarea bitului de scriere și clasificarea erorilor se fac în hio_reactor; acest crate execută un singur `sendfile`: transmite restul într-o singură tranșă (`SendFileHost::TRANSFER_MAX` este `u64::MAX`), iar Darwin, chiar și la `EAGAIN` sau întrerupere prin semnal, returnează numărul de octeți avansați, transmis scheletului ca progres al etapei curente.
- O lungime zero returnează `Ok(0)` înainte de capturare: `sendfile` o interpretează ca trimitere până la sfârșitul fișierului. Când lungimea este mai mare decât zero, un offset care depășește limita `off_t` generează `InvalidInput`; intervalul este trunchiat la `off_t::MAX` și nu se face wrap-around spre un offset negativ. După fiecare așteptare, descriptorul țintă este reanalizat; un handle deja închis returnează `EBADF` înainte de apelul către nucleu.

### Procesare pe loturi UDP și ECN

Necesită funcționalitatea `udp` activată.

- `MacDriver` implementează `UdpDriver`, incluzând configurarea sincronă (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), recepția și trimiterea asincrone de pachete unice și în loturi (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) precum și căile rapide non-blocante (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Limita superioară a unui lot este determinată de capacitatea lotului. `recvmsg_x` și `sendmsg_x` folosesc `dlsym(RTLD_DEFAULT, ...)` pentru a rezolva simbolul o singură dată la prima utilizare în firul de execuție al buclei corespunzătoare, stocându-l în stocarea locală a firului; punctele de intrare pentru loturi nu citesc așadar contoare atomice. Dacă simbolul lipsește sau returnează `ENOSYS`, `ENOTSUP` sau `EOPNOTSUPP`, se revine la `recvmsg` și `sendmsg` pe fiecare pachet. O construcție de depanare care setează `HIO_MAC_UDP_NO_MSG_X` forțează calea de rezervă; variabila și simbolul sunt citite o singură dată, per fir de execuție al buclei.
- `udp_send_connected` și `try_send_connected` omit adresa de destinație pe socket-urile deja conectate, pentru a evita ca XNU să respingă adresa explicită cu `EISCONN`; `udp_recv_connected` și `try_recv_connected` omit adresa sursă și returnează doar numărul de octeți, în concordanță cu semantica de conexiune a nucleului.
- `MsghdrX` este declarat conform `struct msghdr_x` din XNU; aserțiuni la compilare fixează offsetul fiecărui câmp din `msghdr` public, precum și dimensiunea și alinierea întregii structuri, la acest tip.
- La primire, clasa de trafic per pachet se citește prin `IP_RECVTOS` sau `IPV6_RECVTCLASS`; ultimele două biți formează codul ECN. `set_tos_ecn` scrie, respectiv, în `IP_TOS` și `IPV6_TCLASS`.
- Trimiterea pe loturi pentru socket-uri conectate citește mai întâi partenerul prin `getpeername` și compară pachet cu pachet; la neconcordanță se raportează `EISCONN`, evitând ca `sendmsg_x` să ignore silențios adresa de destinație pe calea rapidă de conectare.
- `set_gro` acceptă cererea, dar nu execută agregarea; `gso_max_seg` returnează 1; `udp_send_gso` transmite fiecare segment ca datagramă independentă prin apelul pe loturi.

### Socket-uri de domeniul Unix

Necesită funcționalitatea `uds` activată.

- `MacDriver` implementează `UdsDriver` și oferă `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` și `uds_shutdown`.
- Căile trebuie să fie căi de sistem de fișiere nengoale: numele abstracte cu primul octet NUL sunt respinse, iar NUL-urile interne sau o care, împreună cu NUL-ul final, nu încăpează în lungimea `sun_path` generează eroare; la codificare se scrie `sun_len`, iar lungimea acoperă familia de adrese, calea și NUL-ul final.
- `uds_bind` la întâlnirea cu `EADDRINUSE` probează mai întâi calea cu un datagram test: doar intrările părăsite care sunt încă fișiere de socket și returnează `ECONNREFUSED` sunt eliminate și se reîncearcă; ascultătorii activi, fișierele obișnuite, directoarele și legăturile simbolice rămân neschimbate.

### Eliberarea întârziată a handle-urilor

- Handle-urile pentru monitorizarea directoarelor și a montărilor, la distrugerea în timp ce starea buclei este împrumutată, transferă slotul și descriptorul către coada de întârziere `hio_slab::DeferQueue` locală firului de execuție; închiderea are loc la următorul `submit_wait`. Descriptorul rămâne deschis până la finalizarea `EV_DELETE`, pentru a evita ca o nouă monitorizare care reutilizează același simbol de descriptor să fie ștearsă prematur.
- `MacSignal`, la distrugerea în timp ce starea buclei este împrumutată, adaugă slotul și marcajul de generație în coada de întârziere locală firului de execuție; eliberarea slotului, `EV_DELETE` și decrementarea contorului arm la nivel de proces se finalizează la următorul `submit_wait`. La închiderea buclei, elementele rămase în coada acestui ciclu sunt pur și simplu abandonate, deoarece închiderea a eliberat deja totul în mod unificat.
- Când coada de eliberare a socket-urilor este goală, se omit degradarea referinței slabe și compararea proprietarului, rundele libere ne mai suportă acest cost.
- `MacDirWatch` producește doar evenimente dirty la nivel de director (`name` este vid, zero alocări pe heap), iar apelantul colaborează cu `FsBulkDirDriver` pentru rescan; `EVFILT_VNODE` din XNU nu expune numele fișierelor fiice, deci handle-ul nu stochează calea și nu poartă starea de snapshot. La abonare doar la `RENAME`, se abonează simultan și la `NOTE_WRITE` al directorului; redenumirea unei intrări din interior generează astfel o notificare de rescan `RenameTo` cu nume vid.
- `getfsstat` al tabelului de montare și `pathconf` pentru fiecare punct de montare sunt delegate integral lui `MacDriver::fs_pool`; apelurile blocante pe montări în rețea sau pe volume externe aflate în hibernare nu vor bloca firul buclei de evenimente.
- Ascultarea montării în `mount_watch_open` înregistrează mai întâi `EVFILT_FS`; prima apelare la `mount_watch_next` stabilește doar linia de bază; în fiecare rundă ulterioară se curăță mai întâi `dirty`, apoi se ia un snapshot nou pentru fuziunea diferențelor, iar suspendarea se face doar dacă nu există modificări. Notificările primite în timpul snapshot-ului trezesc imediat runda următoare, în loc să fie înghițite. Așteptările concurente pe același handle primesc numerotare de snapshot în ordinea trimiterii; snapshot-urile vechi recuperate după un snapshot mai nou sunt abandonate, iar linia de bază nu se retrogradează.
- Așteptările pe director înregistrează waker-ul prin jeton de așteptare: prima așteptare este inline, iar doar la concurență se folosește leneș `GenSlab<Waker>`; anularea elimină doar înregistrarea proprie, iar evenimentul trezește toate așteptările active; `pending` este preluat totuși de un singur așteptător. Slotul de așteptare pentru montare înregistrează `WaitSet` per așteptător; așteptarea concurentă și anularea elimină doar înregistrarea proprie.
- `dir_watch_close` și `mount_watch_close` verifică proprietarul handle-ului; apelurile care traversează `MacDriver` returnează `InvalidInput`; handle-urile deja consumate sunt eliberate totuși de bucla proprietarului la distrugere.

### Operații de fișiere și piscină de disc

Trebuie activată caracteristica `fs` sau `watch`; scanarea directoarelor și a tabelului de montare pentru `watch` reutilizează aceeași piscină de operații pe disc.

- `MacFile` oferă `raw_fd`, `AsRawFd` și `Debug`. Descriptorul se păstrează ca `Rc<OwnedFd>`; operațiile în curs de execuție dețin propriile clone, iar după anularea unui future și abandonarea mănușii, închiderea este efectuată de ultimul deținător.
- `hio_fsblock::FsPool` este pornit la cerere de `MacDriver::fs_pool`. `submit` returnează `FsFuture`, `submit_batch` returnează un `Vec<FsFuture<R>>` ordonat conform intrării, ieșirile fiind `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` și `worker_qos` sunt pentru observabilitate.
- `FsOp` oferă `nop`, `callback`, precum și constructori nesiguri `read_at`, `write_at` care impun ca apelantul să garanteze viața descriptorului și a buferului. Dacă un future este abandonat prematur, se curcircuitează pe baza flag-ului de anulare din slotul inelului; sarcina abandonată stă parcată lângă slot și este eliberată de firul de nucleu la golirea evenimentelor de finalizare.
- Între firul de nucleu și firele de lucru există două inele SPSC de 256 de sloturi, fiecare indice ocupând o linie de cache de 128 de octeți; atât înainte ca firul de lucru să intre în somn, cât și înainte ca firul de nucleu să bată la clopot, se execută o barieră `SeqCst`, pentru a evita pierderea trezirii prin rearanjarea stocărilor și încărcărilor pe ARM64. Firele de lucru capturează panicele operațiilor și publică o finalizare cu eroare, evitând pierderea definitivă a unui slot din inel.
- `MacDriver` implementează `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` implicit, precum și `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nu are `O_DIRECT`; `Cap::direct_io` este adevărat, iar la deschidere `F_NOCACHE` dezactivează memoria cache unificată a descriptorului; respingerea acestui indiciu face deschiderea să eșueze; `no_cache` doar încearcă să dezactiveze memoria cache. Citierea și scrierea obișnuite sunt predate țișilor de lucru prin `pread` și `pwrite`, lungimea unică fiind limitată la `i32::MAX`; descriptorii cu `O_APPEND` folosesc `write`, deoarece XNU ar abandona semantica de adăugare la `pwrite`.
- `file_sync`: `SyncMode::Data` și `SyncMode::Barrier` folosesc `F_BARRIERFSYNC`, iar `SyncMode::Full` folosește `F_FULLFSYNC`; dacă volumul nu suportă comanda corespunzătoare, se revine la `fsync`. `fs_sync_dir` deschide directorul cu `O_DIRECTORY` și apoi execută `F_FULLFSYNC`.
- `file_alloc` rotunjește mai întâi `[off, off + len)` extern la `io_align`, apoi rezervă până la capătul țintă cu `F_PREALLOCATE` și `F_PEOFPOSMODE`, cerând mai întâi continuitate, iar la eșec eliminând cerința de continuitate; rotunjirea care ar depăși `i64::MAX` păstrează intervalul original pentru decizia verificării de interval, cererile deja în afara limitelor returnează intrare invalidă, fără înconjurare.
- Descriptorii deschisi cu `F_NOCACHE` nu trec prin memoria cache unificată; buffer-urile de citire/scriere și intervalele de fișier trebuie să fie aliniate la `io_align`; partea de buffer este garantată de `hio_buf::AlignedBuf`, iar `file_advise` comută pre-citirea secvențială cu `F_RDAHEAD`, `Advise::DontNeed` returnând direct.

### Compilare cross pentru platforme non-macOS

Pentru țintele non-macOS, modulele de driver, rețea și fișiere nu se compilează, modulul `platform` nu există, iar crate-ul păstrează doar modulul rădăcină gol. Astfel, spațiul de lucru superior poate finaliza compilarea și verificarea cross-platform pe Linux, Windows etc.
