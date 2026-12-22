# hio_mac

hio izpildes vides macOS aizmugure, tieši balstīta uz `kqueue` `kevent64` saskarni, nodrošina viena kodola izpildes cilpai topoloģijas un servisa klases pārvaldību, starpdedienu modināšanu, ligzdu gatavības kešatmiņu, TCP, UDP, Unix domēna ligzdas un pēc pieprasījuma palaistu failu baseinu.

macOS nav `eventfd`, un ligzdām nevar sākt asinhronu nosūtīšanu. `hio_mac` izmanto vienu `kqueue` deskriptoru kā cilpas nesēju — nosūtīšana, novākšana un modināšana ir apvienotas vienā ceļā; parastus failus `kqueue` nevar vadīt, tāpēc tos piešķir pēc pieprasījuma palaistu failu baseina dedēm.

## Pamatīpašības

- Viena deskriptora notikumu cikls: iesniegšana, novākšana un pamošanās kopā izmanto vienu `kqueue`; izmaiņas partijām pa 128 tiek nodotas kodolam un lasīti `EV_ERROR` atbilžu, notikumu partiju augšējaislimits ir tāds pats — 128.
- Malas izraisīta gatavība: pie pirmās pieņemšanas tiek paglabāts `EVFILT_READ` un `EVFILT_WRITE` (`EV_CLEAR`), nākamajā `submit_wait` ciklā tiek kolektīvi reģistrēti; stabilajā režīmā saņemšana un nosūtīšana vairs nesniedz izmaiņas; rokas apvalks koplieto dzinēja `hio_reactor::Sock`, tieši pievieno `Rc<SockReady>` viena kodola kešatmiņu, karajā ceļā bez bloķēšanas. Pēc veiksmīgas nosūtīšanas saskaņā ar patērāto priekšgalu tieši tiek rakstīts `set_registered(true)` — vairs netiek dekodēts `udata` ne meklēts tabulā; pāra filtru atzīmēšanas izmaksas un izmaiņu garums nav saistīti; patērātais priekšgals tiek virzīts ar `change_head` kursoru, vairs nepārvirza aste. Ja priekšgals tiek nogriezts pāra vidū, šis pāris paliek nenoteikts un tiek atņemts tikai patērātais skaits; ligzdas atbrīvošana tikai atzīmē tās izmaiņas ar kapavietu un noņem atbilstošo nenoteikto vienumu, aste tik tikko tiek sasaukta nākamajā nosūtīšanā — vairs katram ligzdam nepārvieto pārējos indeksus.
- Partiju aizkavēta atbrīvošana: kad deskriptors tiek aizņemts cilpai, kas tiek slēgta, atbrīvojamie elementi tiek rindojuši pēc piederīgās cilpas; katrā ciklā tiek ņemta tikai šīs cilpas grupē, citas cilpas gaidāmie atbrīvojumi nepiedalās skenēšanā, izzudušu cilpu grupas pirms kodola pabeigšanas tiek atbrīvotas vienīgi šajā dedē.
- Pamatlapas un izlīdzināšanas adaptācija: `getattrlistbulk` masveida buferi tiek noapaļoti uz augšu saskaņā ar `hio_buf::page_byte()`; `F_PREALLOCATE` diapazoni tiek noapaļoti uz āru saskaņā ar `hio_buf::io_align()` (pamatlappas izmērs nav mazāks par 4 KiB), vairs neuzskatot 4 KiB par Apple Silicon lapas izmēru.
- Pamošanās starp vadiem: `MacWake` tur kopīgu modrības karogu un reģistrēto `EVFILT_USER`; mērķa cikla darbības laikā tiek mainīts tikai karogs, un `NOTE_TRIGGER` tiek nosūtīts kodolā tikai tad, kad mērķis guļ vai ir gandrīz nogājis miegā.
- Servisa klases novietošana: `MacTopo` no `hw.perflevel*` analizē veiktspējas kodolus un efektivitātes kodolus, novietošanas laikā iestatīta `pthread` servisa klase un pievienota Mach kešatmiņas afinitātes norāde; notikumu cilpa ņem `QOS_CLASS_USER_INTERACTIVE`, blokojošās darba dedes var caur `background_worker_init` ņemt `QOS_CLASS_UTILITY`, ja kodols noraida, saglabā tikai mantojamo klasi; diska baseina darba dedes klasi `hio_fsblock` pats nosaka.
- Neobligais diska baseins: `hio_fsblock::FsPool` tiek palaists pie pirmās faila darbības, darba dedes ar `QOS_CLASS_USER_INITIATED` paliek veiktspējas kodolos, lai izvairītos no sinhrona sprādziena starpklasteru modināšanas aizkaves; kodols un darba dedes sakommunicē caur diviem 128 baitu līdzinātu viena ražotāja viena patērētāja ringleņiem, ringleņu vietas ierobežota vienā kešatmiņas rindā (`FsOp` ≤ 48 biti, `SubJob` un `DoneJob` ≤ 64 biti), brīvie `OpenPath` un `IovSet` kaste atgriež baseinam.
- Sinhrona iznīcināšana: `MacFile` un `MacSock` `Drop` tieši cao noklusējuma `file_drop` / `sock_drop` izsaukuma vadā atbrīvo deskriptorus un gatavības reģistrāciju, neuzdod uzdevumus un nav atkarīgs no cikla darbības.
- Ortogonālo funkcionalitāšu šķēlumi: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` katram ir sava vārsta vadība, un atbilstošās primitīvās tiek ieviestas pēc vajadzības.

## Funkcionalitātes slēdži

- Noklusējuma tukšās funkcionalitātes: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (līdztekus iespējojot `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` koplietotais gatavības saraksts
- `tcp` (līdztekus iespējojot `net`, `hio_posix/tcp`, `hio_reactor/tcp`): `TcpDriver` implementācija, `connectx` savienojuma izveide, vektoru sūtīšana un saņemšana, kā arī pārvaldīta datu pakotņu saņemšana, pamatojoties uz `kevent64_s::data` norādēm
- `idle` (līdztekus iespējojot `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll` — privāts vienreizēja lietojuma `kqueue` apsekošanas mehānisms bezdarbības masveida klausīšanās vajadzībām
- `udp` (līdztekus iespējojot `net`, `hio_posix/udp`, `hio_reactor/udp`): `UdpDriver` implementācija, masveida sūtīšana un saņemšana, ECN sūtīšana un saņemšana, kā arī savienoto soketu mērķa validācija
- `uds` (līdztekus iespējojot `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (vairāku deskriptoru atomāra nodošana ar `SCM_RIGHTS`)
- `fs` (līdztekus iespējojot `hio_fsblock`, `hio_posix/fs`): `MacFile`, `hio_fsblock` komponentes `FsOp`/`FsPool`, pilnais asinhrono failu komplekts un `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (līdztekus iespējojot `hio_posix/fs`, `hio_fsblock` un `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/caurules) un `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); katalogu un montāžas sarakstu skenēšana tiek veikta diska resursu pulkā
- `shm` (līdztekus iespējojot `hio_posix/shm`): `ShmDriver` un `MacShm` (`shm_open` + `mmap`)
- `proc` (līdztekus iespējojot `hio_posix/proc`): `ProcSpawnDriver` (`posix_spawnp` baltā saraksta iedzimšana, `Suspend`/`Resume`/`Kill`)
- `tty` (līdztekus iespējojot `hio_posix/tty`): `TtyDriver` un `MacRawGuard`
- `signal` (līdztekus iespējojot `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` un `MacSignal` (`EVFILT_SIGNAL`)

Vienlaikus iespējojot `fs` un `tcp`, `MacDriver` papildus implementē `SendFileHost` un `SendFileDriver`, izmantojot Darwin `sendfile`, lai faila diapazonus nosūtītu uz soketu.

## Failu izkārtojums

- `src/lib.rs`: moduļu organizācija, funkcionalitātes slēdži un crate saknes publiskā eksportēšana.
- `src/tune.rs`: platformu neatkarīga tīra atvasināšana: servisa klases kartēšana, gaidījuma laika noapaļošana pēc soļa, `io_align` intervālu noapaļošana un meklēšanas atgriezenis, testējams uz nedarwinam hostam.
- `src/topo.rs`: `MacTopo` topoloģijas analīze un servisa klases novietošana, bāzes lapas un zemas enerģijas meklēšana, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: kopīgais modrības karogs un `EVFILT_USER` pamošanās īsinājums `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` un `kevent64` notikumu cilpa, koplietotais gatavības stāvoklis `ReactorInner`; pagaidu sarakstos ar `change_head` kursoru un kapakmeņu atzīmēm tiek novērsta katra soketa pārvietošana, `compact_dead_change` visu saspiež nākamās nodošanas reizē, bet atbrīvošanas un rakstīšanas interešu pārmaiņu darbības tiek ievietotas `hio_slab::DeferQueue`, palīgu iztukšošanas reģistrāciju atkārtoti izmanto `hio_posix::aux`.
- `src/watch.rs`: `WatchDriver` implementācija katalogu, procesu iziešanas un brīvu deskriptoru novērošanai; slota tabulā tiek atkārtoti izmantots `hio_slab::GenSlab`, novērošanas žetoniem augstājie biti tiek atstāti novērošanas atzīmei, bet aizvērti deskriptori tiek ievietoti aizkavēto darbību rindā `DeferQueue`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` implementācija, kā arī `NetDriver` / `NetStdDriver` pārvirzīšana uz kopīgo dzinēju.
- `src/tcp.rs`: `TcpDriver` pārraide, `connectx` savienojuma izveide, `SendFileHost` implementācija (viens `sendfile` izsaukums ar augšējo robežu `u64::MAX`) un `StreamVecHost` dispersā sūtīšana ar `writev`.
- `src/udp.rs`: `UdpDriver` pārvirzīšana un `UdpBatchHost` `recvmsg_x`/`sendmsg_x` partiju apstrāde un pakot pa pakot atgriezenis.
- `src/uds.rs`: `UdsDriver` pārvirzīšana; Unix domēna adreses, saistīšana un senas ceļa atgūšana nodrošina kopīgais dzinējs un `hio_posix::uds`.
- `src/fs.rs`: nedaudzma `MacFile` roka, `FsBlockHost` saistīšana, `FsDriver` un `SendFileDriver` pārvirzīšana; `file_alloc` pirms nodošanas diska baseinam noapaļo intervālu pēc `io_align`, diska baseins un vispārīgas faila darbības nāk no `hio_fsblock`, POSIX faila palīdzības no `hio_posix`.
- `src/fs_bulk.rs`: `FsBulkDirDriver` `getattrlistbulk` partiju skenēšana un diska informācijas lasīšana; kopīgais buferis noapaļots uz augstu pēc bāzes lapas.
- `src/fs_ext.rs`: `FsExtDriver` dispersā lasīšana un rakstīšana, diapazona bloķēšana, saites un laika zīmogi.
- `src/net_ext.rs`: `NetExtDriver` soketu optimizācija, nekonsumējoša apskate un dispersi datagrammas.
- `src/uds_pass.rs`: vairāku deskriptoru nodošana ar `SCM_RIGHTS` un `MAX_PASS_FD`.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` montāžas saraksta momentuzņēmums un atšķirību apvienošana (tiek atkārtoti izmantots `hio_trait::diff_mount_li`; ne atlikušās, ne kopējās ietilpības izmaiņas netiek uzskatītas par atkārtotu montāžu); deskriptoru sloti tiek atkārtoti izmantoti, izmantojot `hio_slab::GenSlab`, bet bloku izmērs, kopējā ietilpība un pieejamā ietilpība tiek tieši ņemti no `statfs`; filtrs tiek reģistrēts pirms pirmā momentuzņēmuma, un gan momentuzņēmums, gan `pathconf` tiek izpildīti diska resursu pulkā.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` un `tcp.rs` aptver pagaidu komitejas iesniegšanu, gatavības tabulas, platformas noteikšanu, signālu apstiprinājumu un aizkavētas atbrīvošanas un aizvērtu descriptoru mērķa analīzi; integrācijas testi, piemēram, `tests/net_ready.rs`, atrodas `tests/` saknē.
- `examples/wake_cancel.rs`: pamošanās starp vadiem, palīgas iztukšošana, pagaidu iesniegumi un brīvā laika atpakaļiegūšana — demonstrācija.

## Lietošana un saskarnes

Tālāk sniegtais pilnībā izpildāmais piemērs atbilst [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Viena macOS notikumu cilpas starpdedienu modināšana, palīdzības iztukšošana un paglābšanas nosūtīšana.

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

  /// Demo pieļaujamais laiks, kam sūtītājs var darboties.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervāls starp sūtītāja divām modināšanām.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Īsā gaidījuma robeža demo beigās.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Ražotāja ievadīto vienumu skaits katrā modināšanā.
  const ITEM_CNT: usize = 3;

  /// Cilpas pirms un pēc katras gaidīšanas iztukšošanas palīdzības avots.
  struct DrainHook {
    /// Ražotāja ievadītie, bet cilpai vēl neatbrīvotie vienumi.
    pending: Arc<AtomicUsize>,
    /// Šī āķa cilpas dzīves cikla laikā atbrīvoto vienumu skaits.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Demo palaišana.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS nevar fiksēt dedes id, novietošanas laikā viemēr prasiet izvēlētā kodola servisa klasi,
    // un pievienojiet tai blakus Mach kešatmiņas afinitātes norādi.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Cilpa tur tikai vāju atsauču, avots pats pārvalda savu dzīves ciklu.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Parastās OS dedes ne tur cilpu, tāpēc tikai paaugstina modināšanas skaitītāju,
    // un ievieto darbu palīdzības iztukšošanai.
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
    // Modināšana, kas nonāk pirms cilpas atgriešanas brīvajā stāvoklī, tikai nākamajā kredītā padarīs
    // neblokojošu skenēšanu bez koda notikumiem, tāpēc sūtītājs turpina modināšanu, līdz tiešām novāk modināšanas notikumu.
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

    // Bāzes versija neglabā nevienu koda izmaiņu, tāpēc izskalošana neiesniedz nekādu saturu.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Robežots gaidījums pat nesekojot pabeigšanai atgriežas pēc taimerim beidzoties.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Brīvā atgūšana atbrīvo buferi, ko atstājis iztukšotais sprādziens.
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

### Pamata vadītājs un pamošanās starp vadiem

- `MacPlatform` implementē `Platform`, `probe_topo` atgriež `MacTopo`, `new_driver` izveido šai dedei saistītu `Rc<MacDriver>` un starpdedēm pārsniegumu `MacWake`, un pēc iespējas iestatīja šo dedi `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` ir ekvāli lietotā; `new_with_tick` tieši saņem gaidījuma soļu.
- `MacDriver` implementē `IoDriver`, nodrošina `flush_submit`, `submit_wait`, `reclaim_idle` un `local_wake`. `submit_wait(None)` gaida līdz pabeigšanai, modināšanai vai signālam, `Some(d)` ierobežo gaidījuma lauku; pēc soļa iestatīšanas nulle nebūt gaidījums tiek noapaļots uz augstu līdz šim soļa, neiestatīts soļa vai nulls gaidījums saglabā sākotnējo laiku, lauks, kas pārsniedz `i32::MAX` sekundes, tiek nogriezts.
- `MacDriver` papildus `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` un `register_aux_drain`. Ieslēdzot `net`, pieejami `ready_live_cnt`, `ready_seg_cnt`; ieslēdzot `fs`, pieejami `fs_pool_started` un `fs_pool`.
- `AuxDrain::drain` atgriež šajā ciklā apstrādāto ierakstu skaitu. `submit_wait` pirms gulēšanas un pēc atgriešanās katru reizi iztukšo reģistrētos avotus, tāpēc kodola vada iesniegtie ieraksti negaida taimeru, bet citu vadu iesniegtie ieraksti nonāk kopā ar pamošanos.
- `MacWake` īsina `RemoteWake`, un `wake` var izsaukt jebkurā vadā. Pēc roktura aizvēršanas izsaukums kļūst tukša darbība; ja mērķa cikls darbojas, tiek mainīts tikai kopīgais karogs, un `EVFILT_USER` tiek izraisīts tikai tad, kad mērķis ir brīvs.

### Topoloģijas noteikšana un pulkstenis

- `MacTopo` īsina `Topology`, lasa `hw.nperflevels` kā arī `hw.perflevel{level}.logicalcpu` un `hw.perflevel{level}.physicalcpu`, atzīmē līmeni nulli par veiktspējas kodolu un pārējos par efektivitātes kodoliem; ja šis koks nav pieejams, tiek pārgāts uz `hw.logicalcpu`, `hw.ncpu` un `hw.physicalcpu`.
- `pin_current` atbilstoši kodola tipam iestata `QOS_CLASS_USER_INTERACTIVE` vai `QOS_CLASS_UTILITY` un ar `thread_affinity_policy` ieraksta kešatmiņas afinitātes etiķeti; `pin_verify` atgriezt lasa afinitātes politiku, un, ja kodols neatbalsto izmeklēšanu, izmanto šī vada servisa kvalitātes norādi.
- `probe_page_byte` dod priekšroku `hw.pagesize`, kļūdas gadījumā atgriežas uz `hio_buf::page_byte()`, tad uz 4 KiB; `probe_low_power` lasa tikai `HIO_LOW_POWER`, trūkumā vai `0` ir `false`, kļūda meklēšanā nenoķer slāpēšanas cilpi.
- `profile_env` apvieno bāzes lapu, zemo enerģiju un iepriekšnoteikumu `ProfileEnv` kompleksā; macOS nav NUMA un cgroup, abi paliek izslēgti.
- `background_worker_init` var tieši nodot `hio_exec::BlockingCfg::with_worker_init`; `MacDriver` radīšanas laikā ar to pašu praksi šī dede tiek iestatīta interaktīvajā klasē. Abi izmanto `pthread_set_qos_class_np`, lai iestatītu šo dedi, kļūdas gadījumā saglabā tikai mantojamo klasi.
- `MacClock` īsina `Clock`; `now_ns` un `mono_now_ns` abi lasa `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Šo pulksteni nodrošina commpage; paraugņemšana neiet sistēmas izsaukumā un procesa mūža laikā paliek monotona.
- `platform` modulis pastāv tikai macOS kompilācijā; `IS_NATIVE` vienmēr ir patiess.

### Aparatūras adaptīvie režīmi

- Lapas izmērs tiek noteikts pēc `hw.pagesize`, `io_align` ņem `max(4 KiB, page_byte)`; Apple Silicon 16 KiB lapa tāpēc vienlaicīgi ierobežo tiešā I/O bufferi un iepriekšējo piešķiršanas intervālu.
- Notikumu cilpa pa noklusējumu saglabā izsaucešās precīzo gaidījumu; ja `new_with_tick` pārnēsā ne-null soļu, robežots lauks tiek noapaļots uz augstu līdz šim soļa, nulls lauks joprojām veic tikai vienu neblokojošu skenēšanu.
- P/E kodolus nosaka `hw.perflevel*`, trūkumā visi atgriežas uz veiktspējas kodoliem; notikumu cilpa ņem interaktīvo klasi, blokojošās dedes var iestatīt rīku klasi, iestatīšana droši var nēikt darboties, jau pievienotā kodola dede saglabā sava kodola klasi.
- Zemo enerģiju sāknis deklarē caur `HIO_LOW_POWER` (ne-tukšs un nav `0`, lai ieslēgtu); iestatīšanas gadījumā runtime piespiedu `Interrupt` un slēdz NAPI, macOS aizmugure pati ne mino baterijas stāvokli.

### Vispārējās ligzes un buferi

Jāieslēdz `net` funkcionalitāte.

- `UnboundSock` ietver deskriptoru, kas vēl nav piešķirts kādam cikliem; īsina `AsRawFd` un `AsFd`; ar `domain` un `sock_type` var apskatīt protokola ģimeni un tipu, un starp kodoliem to var pārvietot pēc vērtības.
- `MacSock` ir ligze, ko cikls jau ir pieņēmis; sniedz `raw_fd`, `domain`, `sock_type` un `AsRawFd`. Šis tips nevar pāriet starp vadiem; destrukcijas laikā gatavības vieta tiek atgriezta.
- `MacBufPool` un `MacManagedBuf` ir attiecīgi `hio_buf::ManagedBufPool` un `ManagedBuf` tipu pseudonīmi, kas koplieto vienu un to pašu implementāciju ar citām aizmugurām. Pool piedāvā `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` un `mapped_byte_cnt`; buferis piedāvā `len`, `cap`, `is_empty`, `class`, `as_slice` un realizē `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` un `SetLen`.
- `MacDriver` realizē `NetDriver` un piedāvā `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` un noklusēto `sock_drop`. Jauni izveidotie deskriptori vienmēr tiek iestatīti kā neblokējoši ar `FD_CLOEXEC` un `SO_NOSIGPIPE`, un saskaņā ar `SockCfg` tiek piemērots adreses atkārtota izmantošana, `TCP_NODELAY`, saņemšanas un sūtīšanas buferi un `IPV6_V6ONLY`. Turklāt ir `suspend_sock` un `resume_sock`: tukšgaitas beramā laikā tiek noņemti tikai galvenā cikla filtri, saglabājot rokturus un gatavības slotus; beramās atbrīvošanas laikā tie tiek pievienoti atpakaļ tajā pašā vietā, bez pāraudzināšanas un gatavības stāvokļa piešķīšanas.
- Adrešu kodēšanā tiek ierakstīts `sin_len` vai `sin6_len`; atkodēšanas laikā vispirms tiek pārbaudīts, ka garums ir pietiekams, lai segtu adrešu ģimeni un atbilstošo variantu, tad tiek lasīti lauki.

### TCP pārsūtīšana un failu sūtīšana

- Ieslēdzot `tcp` funkcionalitāti, `MacDriver` īsina `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` un `tcp_shutdown`.
- `tcp_connect_with` izsauc `connectx`, lai pirmo pakotu sūtītu kopā ar SYN; ja kodols noraida, kļūda tiek tieši pārnests augšup, nevis pārmērīga parastā `connect` mēģinājumi, kas pārklātu sākotnējo cēloni. Asinhronās savienojuma izveides beigās `SO_ERROR` tiek izmantots, lai atšķirtu veiksmi no noraidīšanas.
- Vektoru saņemšanai un sūtīšanai tiek izmantots `readv` un `writev`; ne vairāk kā 16 `iovec` tiek ievietoti stogā, lielākam skaitam pārcelti uz krājumu ar `IOV_MAX` ierobežojumu. `tcp_send_zc` Darwin nav nulles kopēšanas ceļš — tas ir tāds pats kā `tcp_send`.
- `tcp_recv_managed` lasa gatavības notikumā ietverto baitsu norādi; pie vajadzības izmanto `FIONREAD` un vienu `MSG_PEEK`, lai pārbaudītu, pēc tam pēc norādas izmanto mazākā izmēra pulka bloku; ja norāde nav precīza, pulka bloks tiek atgriezts un cikls atkal ieiet gulēšanā.
- Pie viena ieslēgti `fs` un `tcp`, `MacDriver::send_file_fd` saglabā irdeni deskriptora ieeju, iekšējā apgriezienā pārsūtot kopīgo karkasu `send_file_range`; `SendFileDriver::send_file_raw` atrisina faila rokturi par deskriptoru un izmanto to pašu ieeju. Validācija, rakstāmo bitu atkāpes un kļūdu kategorizācija atrodas hio_reactor; šis kreiss veic tikai vienu `sendfile`: vienkārša atlikuma nodošana (`SendFileHost::TRANSFER_MAX` ir `u64::MAX`), Darwin `EAGAIN` vai signāla pārtraukuma gadījumā arī raksta atpakaļ jau nobīdīto bajtu skaitu, un šis skaits tiek uzskatīts par šīs soļa nobīdi un nodots karkasam.
- Nulles garums pirms izņemšanas atgriež `Ok(0)`: `sendfile` to interpretētu kā sūtīšanu līdz faila beigām. Ja garums ir lielāks par nulli, nobīde, kas pārsniedz `off_t` augšējo robežu, dod `InvalidInput`; diapazons tiek apgriezts pie `off_t::MAX`, nesasniedzot negatīvu nobīdi; pēc katras gaidīšanas mērķa deskriptors tiek pārrisināts, un slēgti rokturi pirms kodola izsaukuma atgriež `EBADF`.

### UDP sīpolu apstrāde un ECN

Jāieslēdz `udp` funkcionalitāte.

- `MacDriver` realizē `UdpDriver`, ietverot sinhrono konfigurāciju (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asinhrono vienpakas un partiju saņemšanu/sūtīšanu (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) un neblokējošo ātro ceļu (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Vienas partijas augšējā robeža tiek noteikta ar partijas kapacitāti. `recvmsg_x` un `sendmsg_x` ar `dlsym(RTLD_DEFAULT, ...)` pirmo reizi tiek atrisināti izmantojošajā cikliņa šādā un kešoti thread-lokalajā vienībā; tādēļ partiju ieejas nlasa atomu mainīgos. Ja simbols nav atrasts vai tiek atgriezti `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, notiek pakas pa pakai atkārtotie mēģinājumi ar `recvmsg` un `sendmsg`. Atkļūdošanas konfigurācijā `HIO_MAC_UDP_NO_MSG_X` var liekt izmantot atkāpes ceļu; mainīgais un simbols tiklasa vienu reizi cikla šādā.
- `udp_send_connected` un `try_send_connected` savienotā soketā izlaiž galamērķa adresi, lai izvairītos no XNU `EISCONN` noraidīšanas eksplīta adreses dēļ; `udp_recv_connected` un `try_recv_connected` izlaiž avota adresi un atgriež tikai bajtu skaitu, kas atbilst kodola savienoto semantikai.
- `MsghdrX` tiek deklarēts atbilstoši XNU `struct msghdr_x`; kompilācijas laika apstiprinājumi nostiprina publiskā `msghdr` katra lauka nobīdi un kopējo izmēru un izlīdzinājumu pret šo struktūru.
- Saņēmēja pusē ar `IP_RECVTOS` vai `IPV6_RECVTCLASS` tiek lasīta katra pakša plūsmas klase, ņemot zemākās divas bitus kā ECN kodu; `set_tos_ecn` atsevišķi raksta `IP_TOS` un `IPV6_TCLASS`.
- Savienotas ligzes sīpolu sūtīšanā vispirms ar `getpeername` tiek izlasīts pretinieks un katrs pakots salīdzināts; nesakritībai tiek paziņots `EISCONN`, lai novērstu `sendmsg_x` klusās galapunkta adrešu ignorēšanu savienojuma ātrajā ceļā.
- `set_gro` pieņem pieprasījumu, bet apvienošanu neizpilda; `gso_max_seg` atgriež 1; `udp_send_gso` katru segmentu nodod kā atsevišķu datapaku sīpolu izsaukumam.

### Unix domēna ligzes

Jāieslēdz `uds` funkcionalitāte.

- `MacDriver` īsina `UdsDriver`, sniedzot `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` un `uds_shutdown`.
- Ceļam jābūt ne tukšam failu sistēmas ceļam: abstrākts nosaukums ar pirmo NUL bāiti tiek noraidīts; iekšējs NUL un ceļš kopā ar beigu NUL, kas neietilpst `sun_path` garumā, arī izsauc kļūdu; kodēšanas laikā tiek rakstīts `sun_len`, kura garums seg adrešu ģimeni, ceļu un beigu NUL.
- `uds_bind`, sastopot `EADDRINUSE`, vispirms izmanto datapakas sondu, lai savienotu ar šo ceļu: tiek dzesti un mēģināts vēlreiz tikai tie senie ieraksti, kas joprojām ir ligzes faili un atgriež `ECONNREFUSED`; aktīvie klausītāji, parastie faili, katalogi un simboliskās saites paliek nemainīti.

### Rokturu aizkavētā atbrīvošana

- Direktoriju un montāžas novērotāju rokturi, kad cikla stāvoklis tiek aizņemts, tiek destruēti, un sloti kopā ar deskriptoriem tiek nodoti thread-lokalajam `hio_slab::DeferQueue` aizkavēšanas koplukojumam; nākamajā `submit_wait` tie tiek aizvērti. Deskriptori paliek atvērti līdz `EV_DELETE` pabeigšanai, lai izvairītos no tā, ka jaunu novērotāju, kas atkārto to pašu deskriptora simbolu, dzēšana notiktu pārāk agri.
- `MacSignal`, kad cikla stāvoklis tiek aizņemts, tiek destruēts, un sloti kopā ar paaudzes marķieriem tiek ielikti thread-lokalajā aizkavēšanas koplukojumā; nākamajā `submit_wait` tiek pabeigta slotu atbrīvošana, `EV_DELETE` un procesa līmeņa arm skaitītāja samazināšana. Cikla slēgšanas laikā šā cikla palikušās koplukojuma pozīcijas tiek tieši atmestas, jo izslēgšana jau ir vienoti atbrīvojusi.
- Ligzdu atbrīvošanas rinda tukša, tiek pārtvērsta vājo atsauču deģradācija un īpašnieka salīdzināšana, brīvajam kreditam vairs nav jāmaksā šīs izmaksas.
- `MacDirWatch` ģenerē tikai direktorijas līmeņa netīros notikumus (`name` ir tukls, nulles kaudes piešķīšana), izsauces puse kopā ar `FsBulkDirDriver` veic pārskenēšanu; XNU `EVFILT_VNODE` nesniedz apakšfailu nosaukumus, tāpēc roktājs nesaglabā ceļu un nesatur nokšāves stāvokli. Ja abonēts tikai `RENAME`, vienlaikus tiek abonēta direktorijas `NOTE_WRITE`, un vienuma pārsaukšana direktorijā izraisa vienu tukla nosaukuma `RenameTo` pārskenēšanas norādi.
- Uzmontēšanas tabulas `getfsstat` un katra uzmontēšanas punkta `pathconf` tiek pilnībā nodoti `MacDriver::fs_pool`, tāpēc bloķējošie izsaukumi tīkla uzmontējumos vai miega režīmā esošos ārējos tomos neaiztur notikumu cilpas pavedienu.
- Pievienojumskats `mount_watch_open` vispirms reģistrē `EVFILT_FS`; pirmajā `mount_watch_next` izsaukumā tiek izveidota tikai bāzes līnija. Turpmāk katrā cilpā vispirms tiek notīrīts `dirty` apzīmējums, tad iegūts jauns sataurējs, lai veiktu starpību sapīšanu; aizturēšanās notiek tikai tad, ja izmaiņas nav. Paziņojumi, kas ienāk sataurēšanas laikā, nākamajā cilpā izraisa tūlītēju pamošanās, nevis tiek norīti. Viena un tā paša roktava paralēlās gaidas sataurējumus numurē pēc iesnieguma secības; seni sataurēji, kas atgriežas vēlāk nekā jaunie, tiek izmestti, un bāzes līnija neatkarpjas.
- Direktorijas gaida reģistrē waker pēc gaidas tokena: pirmā gaida tiek apstrādāta tieši, un `GenSlab<Waker>` tiek neaktīvi izmantots tikai tad, ja rodas konkurence; atcelšana noņem tikai savu reģistrāciju, notikums pamoda visas dzīvajās gaidas, bet `pending` joprojām tiek paņemts tikai ar vienu gaidītāju; pievienojumskata gaidas vietas reģistrē `WaitSet` pēc gaidītājiem, un paralēlās gaidas un atcelšana noņem tikai savu reģistrāciju.
- `dir_watch_close` un `mount_watch_close` pārbauda roktura īpašnieku; izsaukums, kas šķērso `MacDriver` robežas, atgriež `InvalidInput`. Pat pēc izmantošanas rokturi sava īpašnieka cilpa atbrīvo destruktora laikā.

### Faila darbības un diska pulks

Jāieslēdz funkcionalitāte `fs` vai `watch`; `watch` direktoriju un uzmontēšanas tabulas skenēšanai tiek izmantots viens un tas pats diska resursu pulks.

- `MacFile` sniedz `raw_fd`, `AsRawFd` un `Debug`. Deskriptors tiek saglabāts kā `Rc<OwnedFd>`; iejoņotas darbības tur savus klonus, un pēc nākotnes atcelšanas un roktura izmetšanas to aizver pēdējais turētājs.
- `hio_fsblock::FsPool` tiek palaists pēc pieprasījuma caur `MacDriver::fs_pool`. `submit` atgriež `FsFuture`, `submit_batch` atgriež ievades secībā sakārtotu `Vec<FsFuture<R>>`, to izvadi ir `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` un `worker_qos` ir novērošanai.
- `FsOp` sniedz `nop`, `callback` kā arī nesekurus konstruktorus `read_at` un `write_at`, kas prasa no izsaukuma puces garantēt, ka deskriptors un buferis paliek dzīvā stāvoklī. Ja nākotne tiek izmesta priekšlaicīgi, atbilstoši apļa vietas atcelšanas karogam notiek īsa pāreja; pamestā slodze tiek atstāta blakus vietai, un kodola vadu to atbrīvo, iztukšojot pabeigšanas notikumus.
- Starp kodola un darba vadu ir divi 256 vietu viena producenta viena patērētāja apļi, un divi indeksi katrs aizņem vienu 128 baītu kešatmiņas rindu; darba vadu pirms gulēšanas un kodola vadu pirms zvana izpilda `SeqCst` ģeiti, lai ARM64 izvairītos no uzkrājumu un ielādu pārkārtošanās, kas izraisītu pamošanās zudumu. Darba vadu noķer darbības paniku un publicē kļūdas pabeigumu, lai novērstu apļa vietu pastāvīgu zaudējumu.
- `MacDriver` implementē `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, noklusējuma `file_drop`, kā arī `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nav `O_DIRECT`, `Cap::direct_io` ir patiesa, atveršanas laikā ar `F_NOCACHE` tiek izslēgts šī deskriptora kopīgais buffer kešatmiņa, šīs norādes noraidīšana izraisa atvēršanas kļūdu; `no_cache` tikai pēc iespējas izslēdz kešatmiņu. Parastie lasīšanas un rakstīšanas tiek atvesti darba dedēm attiecīgi ar `pread` un `pwrite`, vienas garums ne pārsniedz `i32::MAX`; ar `O_APPEND` roka izmanto `write`, jo XNU `pwrite` iznīcina pievienošanas semantiku.
- `file_sync`: `SyncMode::Data` un `SyncMode::Barrier` izmanto `F_BARRIERFSYNC`; `SyncMode::Full` izmanto `F_FULLFSYNC`; ja datnes neatbalsto atbilstošo komandu, tiek pārgāts uz `fsync`. `fs_sync_dir` atver katalogu ar `O_DIRECTORY` un izpilda `F_FULLFSYNC`.
- `file_alloc` vispirms noapaļo `[off, off + len)` intervālu ārpus pēc `io_align`, tad ar `F_PREALLOCATE` un `F_PEOFPOSMODE` rezervē līdz mērķa beigai, vispirms prasa nepārtrauktību, kļūdas gadījumā noņem nepārtrauktību un mēģina vēlreiz; ja noapaļojums pārsniedz `i64::MAX`, saglabā sākotnējo intervālu diapazona pārbaudes nozīmē, sākotnēji neietilpīgs pieprasījums atgriež neDerīgu ievadi, nav pārraksta.
- Ca `F_NOCACHE` atvērtie deskriptori neiet caur kopīgo kešatmiņu, lasīšanas/rakstīšanas bufferi un faila intervāli jābūt uz `io_align` robežas; bufferi pusi garantē `hio_buf::AlignedBuf`, `file_advise` izmanto `F_RDAHEAD`, lai ieslēgtu/izslēgtu sekvenālo iepriekšlasīšanu, `Advise::DontNeed` tieši atgriežas.

### Ne-macOS krustveida kompilācija

NemacOS mērķos netiek kompilēti dzinēji, tīkla un failu moduļi, `platform` modulis neeksistē, crate satur tikai tukšu saknes moduli. Tādēļ augšējais darba lauks var pabeigt platformu nekarotu kompilāciju un pārbaudi Linux, Windows utt. vides.
