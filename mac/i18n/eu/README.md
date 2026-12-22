# hio_mac

hio runtime-eko macOS atzealdea, `kqueue`-ren `kevent64` interfazearen oinarrian zuzenean egina; nukleo-erdiko exekuzio-zikloari topologia-eta zerbitzu-kalitate kudeaketa, hiletazain oherketa, soketa-presttasun cache-a, TCP, UDP, Unix-eremuko soketak eta beharrean abiarazitako fitxategi-pilak ematen zaizkio.

macOS-ek ez du `eventfd`, eta ezin da soketei asinkro bidalketak egin. `hio_mac`-k `kqueue` deskriptore batekin eramaten du zikloa; bidalketa, bilketa eta oherketak bide berean biltzen dira; fitxategi arruntak ezin du `kqueue`-k gidatu, beharrean abiarazitako fitxategi-pilako hiletaren esku utzita.

## Ezaugarri nagusiak

- Deskriptore-berriko gertaera-zikloa: aurkepena, bilketa eta piztea `kqueue` berdinak partekatzen dituzte; aldaketak 128 artxopeka kernelari ematen zaizkio eta `EV_ERROR` erantzunak irakurten dira, gertaera-artxo muga ere 128 da.
- Ertz-jakindarritasun prestutasuna: lehenengo atxiketan `EVFILT_READ` eta `EVFILT_WRITE` (`EV_CLEAR`) atxikitzen dira, hurrengo `submit_wait` biran bidalketa-tarte handian erregistratzen dira; egoera-egonkorreko bidalketa-eta jasoetan aldaketa-erabilerik ez dago; eskuila-pastakiz `hio_reactor::Sock` partekatuen motorra, `Rc<SockReady>` nukle-erdiko cache-a zuzenean, bide beroan giltzarik. Bidalketa arrakastatsuen ondoren kontsumitu aurrenekoan zuzenean `set_registered(true)` idazten da, ez da `udata` deskodekatzen edo taula-bilketarik egiten, parekatutako iragazleen markakostua aldaketa-luzerarekiko menpekoa ez da; kontsumitu aurrenekoa `change_head` kursorraren bidez aurreratzen da, ez da amaiera-mugara mugitzen. Aurrenekoa parekatze-erdian moztu bada, parekatzea itxaronetan mantentzen da eta kontsumitu kopurua besterik ez ken egiten; soketa askatzeak bere aldaketetan hileta-marka bat jartzen du eta dagokion itxaron-eremua kendu, amaiera hurrengo bidalketan behin-behinean konprimitzen da, ez da soketa bakoitzeko gainerako indexuak berriro antolatzen.
- Zati-jakindarri berreturketako askapena: deskriptorea mailegatu dagoen zikloa itxita badago, askapen-eremuak dagokion zikloaren arabera taldeka lerratan jarri ohi dira; bira bakoitzan ziklo propioaren taldea besterik ez hartzen da, beste zikloen itxaronetan dauden askapen-eremuak ez dute eskaneatzean parte hartzen, galdu diren zikloen taldeak nukleoak osatu arte hileta honek askatu egiten ditu.
- Orrialde-oinarria eta lerrokatze-egokitzapena: `getattrlistbulk`-ren multzo-buferra `hio_buf::page_byte()` bidez gorantz biribildu egiten da; `F_PREALLOCATE` tartea `hio_buf::io_align()` bidez kanporantz biribildu egiten da (4 KiB baino ez handiagoa den orrialde-oinarria), eta 4 KiB jada ez da Apple Silicon-en orrialde-tamaina gisa hartzen.
- Thread arteko piztea: `MacWake`-k partekatutako pizte-izena eta erregistratutako `EVFILT_USER` gordetzen ditu; helburu zikloa martxan dagoenean izena soilik aldatzen da, helburua loan edo lo-etekean dagoenean besterik ez `NOTE_TRIGGER` bidez kernelari sartzen da.
- Zerbitzu-kalitate kokapena: `MacTopo`-k `hw.perflevel*`-tik errendimendu- eta eraginkortasun-nukleak irakasten ditu, kokatzean `pthread` zerbitzu-kalitate maila ezartzen du, Mach cache-afinitate iradokia eranstasiz; gertaera-zikloak `QOS_CLASS_USER_INTERACTIVE` erabiltzen du, blokeatzen duen lan-hiletak `background_worker_init` bidez `QOS_CLASS_UTILITY` har dezake, nukleoak ukatzen duenean jasotako maila besterik ez mantentzen; disko-pilako langile-maila `hio_fsblock`-ek bere borondatean detektatzen du.
- Aukarako disko-pila: `hio_fsblock::FsPool` lehenengo fitxategi-eraketa egitean abiarazten da, lan-hileta `QOS_CLASS_USER_INITIATED` mailarekin errendimendu-nuklean egoertzen da, sinkrono iraintzeak elkartasun-erdiko oherketa-atzerapena ordatzeko saihesten; nuklea eta lan-hileta 128 byte lerrokatutako bi ekoizle-zenbakatzaile erriixa bidez komunikatzen dira, erriixa-eremuak cache-lerro bakar batean mugatuta (`FsOp` ≤ 48 byte, `SubJob` eta `DoneJob` ≤ 64 byte), aske `OpenPath` eta `IovSet` ontziak pilara berriro erabiltzeko itzultzen dira.
- Sinkronizatutako deseraiketa: `MacFile` eta `MacSock`-ren `Drop`-ek deitzen duen hiletan zuzenean deskritoreak eta prestutasun-erregistroak askatzen ditu lehenetsitako `file_drop` / `sock_drop` bidez, ez du zereginik esleitzen, eta ez da zikloaren exekuzioaren araberakoa.
- Ezaugarri ortogonalen zatiketak: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` eta `signal` bakoitza bere atalpean kontrolatzen da, eta behar denean dagokion primitiboak sartzen dira.

## Ezaugarri-kontrola

- Lehenetsitako ezaugarri hutsak: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns` eta `AuxDrain`.
- `net` (baita `hio_posix/net`, `hio_reactor/net`, `ihash` eta `hio_slab` aktibatuta ere): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf` eta `hio_reactor`-ren prestutasun-taula partekatua.
- `tcp` (`net`, `hio_posix/tcp`, `hio_reactor/tcp` ere gaitzen ditu): `TcpDriver` inplementazioa, `connectx` bidezko konexioa, bektore-bidezko bidalketa/harrera, `kevent64_s::data`-ren iradokizunaren araberako harrera kudeatua
- `idle` (`tcp`, `hio_posix/idle`, `hio_slab/idle` ere gaitzen ditu): `IdlePoll`, idle egoeran sortaka entzuteko erabiltzen den `kqueue` polling pribatu eta behin-behinekoa
- `udp` (`net`, `hio_posix/udp`, `hio_reactor/udp` ere gaitzen ditu): `UdpDriver` inplementazioa, sortaka bidaltzea/hartzea, ECN bidalketa/harrera, konektatutako socketaren helmugaren egiaztapena
- `uds` (`net`, `hio_posix/uds`, `hio_reactor/uds` ere gaitzen ditu): `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` bidez hainbat handle modu atomikoan pasatzea)
- `fs` (`hio_fsblock`, `hio_posix/fs` ere gaitzen ditu): `MacFile`, `hio_fsblock`-en `FsOp`/`FsPool`, fitxategi asinkronoen multzo osoa eta `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (`hio_posix/fs`, `hio_fsblock` eta `hio_slab` ere gaitzen ditu): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/kanalak) eta `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); direktorioen eta muntatze-taulen eskaneatzea disko-poolan egiten dira
- `shm` (`hio_posix/shm` ere gaitzen du): `ShmDriver` eta `MacShm` (`shm_open` + `mmap`)
- `proc` (`hio_posix/proc` ere gaitzen du): `ProcSpawnDriver` (`posix_spawnp` zerrenda zuriaren oinordetza, `Suspend`/`Resume`/`Kill`)
- `tty` (`hio_posix/tty` ere gaitzen du): `TtyDriver` eta `MacRawGuard`
- `signal` (`hio_posix/signal`, `parking_lot`, `hio_slab` ere gaitzen ditu): `SignalDriver` eta `MacSignal` (`EVFILT_SIGNAL`)

`fs` eta `tcp` aldi berean gaituta daudenean, `MacDriver`-ek gainera `SendFileHost` eta `SendFileDriver` inplementatzen ditu, Darwin-en `sendfile` erabiliz fitxategi-tarteak socketetara bidaltzeko.

## Fitxategi-kokapena

- `src/lib.rs`: moduluen antolaketa, ezaugarri-kontrolak eta crate erroan esportazio publikoak.
- `src/tune.rs`: plataforma-eragile orokorren ahoztaketa garbia: zerbitzu-kalitate maila-mapa, itxaron-muga gradu-araizko biribiltzea, `io_align` tarte-biribiltzea eta detekzio-iraulketa, Darwin ez den ostalari-biltegian sakon-mailegatzeak ahal dituzte.
- `src/topo.rs`: `MacTopo` topologia-irakurketa eta zerbitzu-kalitate kokapena, oinarrizko orrialde- eta bateria-baxu detekzioa, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: partekatutako pizte-izena eta `EVFILT_USER` pizte-inplementazioa `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` eta `kevent64` gertaera-begizta, partekatutako prestasun-egoera `ReactorInner`; behin-behineko zerrendak `change_head` kurtsorea eta hilobi-markak erabiltzen ditu socket bakoitzeko lekualdatzea saihesteko, `compact_dead_change` hurrengo bidalketan behin konprimatzen du, askapena eta idazketa-interesaren aldaketak `hio_slab::DeferQueue`-ra pasatzen dira, eta laguntzako hustuketa-erregistratzeak `hio_posix::aux` berrerabiltzen du.
- `src/watch.rs`: direktorioak, prozesuen irteera eta deskriptore gordinak entzuteko `WatchDriver` inplementazioa; zirrikitu-taula `hio_slab::GenSlab` berrerabiltzen du, entzun-tokenak goiko bitetako watch marka gordetzen du, eta itxitako handleak `DeferQueue` atzerapen-ilarara pasatzen dira.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` inplementazioak, eta `NetDriver` / `NetStdDriver` partekatutako motorrerako bideraketa.
- `src/tcp.rs`: `TcpDriver` bidalketa, `connectx` bidezko konexioa, `SendFileHost` inplementazioa (`sendfile` bakarra, goi-muga `u64::MAX`) eta `StreamVecHost`-en `writev` bidezko sakabanatze-bidalketa.
- `src/udp.rs`: `UdpDriver` bideraketa eta `UdpBatchHost`-en `recvmsg_x`/`sendmsg_x` talde-eragiketa eta pake-bakoitzeko iraulketa.
- `src/uds.rs`: `UdsDriver` bideraketa; Unix-eremu helbideak, loturak eta zahar bide birkudeaketa partekatutako motorrak eta `hio_posix::uds`-k ematen ditu.
- `src/fs.rs`: opako `MacFile` eskuila, `FsBlockHost` lotura, `FsDriver` eta `SendFileDriver` bideraketa; `file_alloc`-k disko-pilari eman aurretik tarteak `io_align`-ra biribiltzen ditu, disko-pila eta orokor fitxategi-eraketa `hio_fsblock`-etik datoz, POSIX fitxategi-laguntza `hio_posix`-tik.
- `src/fs_bulk.rs`: `FsBulkDirDriver`-en `getattrlistbulk` tarte-erdiko eskaneatzea eta bolumen-informazio irakurketa; tarte-erdiko cache-a oinarrizko orrialdera goiko alderantzera biribiltzen da.
- `src/fs_ext.rs`: `FsExtDriver`-en sakabanatze-irakurketa/idazketa, tarte-blokeoak, estekak eta denbora-zigiluak.
- `src/net_ext.rs`: `NetExtDriver`-en socketen doikuntza, kontsumitu gabeko miaketa eta sakabanatze-datagramak.
- `src/uds_pass.rs`: `SCM_RIGHTS` bidez hainbat handle pasatzea eta `MAX_PASS_FD`.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` muntatze-taularen kaptura eta diferentzien bateratzea (`hio_trait::diff_mount_li` berrerabiltzen da; gainerako eta guztizko edukieraren aldaketak ez dira birmuntatze gisa zenbatzen); handleen zirrikituek `hio_slab::GenSlab` berrerabiltzen dute, eta bloke-tamaina, guztizko edukiera eta erabilgarri dagoen edukiera zuzenean hartzen dira `statfs`-tik; iragazkia lehen kapturaren aurretik erregistratzen da, eta kaptura zein `pathconf` disko-poolan exekutatzen dira.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` eta `tcp.rs` fitxek behin-behineko kontribuzioak, prest-zerrendak, plataformaren detekzioa, seinaleen berrespenak eta atzeratutako askapenak eta deskribatzaileak ixteko helburuen anplifikazioa estaltzen dute; `tests/net_ready.rs` eta antzeko integrazio-probak `tests/` errotako direktorioan daude.
- `examples/wake_cancel.rs`: thread arteko pizketa, laguntza-baliatzea, behin-behineko aurkepena eta inaktibo-birkudeaketa demostrazioa.

## Erabilerak eta interfazeak

Hona hemen [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs) fitxarekin bat datorren adibide erabilgarri osoa:

```rust
//! macOS gertaera-ziklo bateko hiletazain oherketa, laguntzaile-purgaketa eta atxikitutako bidalketak.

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

  /// Erakusketa baimendutako bidaltzailearen denbora-muga.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Bidaltzailearen bi oherketaren arteko tartea.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Erakusketa amaitzeko txiki-itxaron muga.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Ekoizleak oherketa bakoitzean sartzen dituen eremuen kopurua.
  const ITEM_CNT: usize = 3;

  /// Zikloak itxaron bakoitzaren aurretik eta ondoren purgatzen dituen laguntza-iturriak.
  struct DrainHook {
    /// Ekoizleak sartu baina zikloak oraindik askatu gabeko eremuen kopurua.
    pending: Arc<AtomicUsize>,
    /// Hook honek zikloaren bizitza-osasun osoan askatutako eremuen kopurua.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Erakusketa exekutzeko.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS-ek ezin du hileta-id finkatu, kokatzean aukeratutako nuklearen zerbitzu-kalitate maila eskatzen du,
    // eta bere ertzean Mach cache-afinitate iradokia eranstasiz.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Zikloak erreferentzia ahulak besterik ez ditu, iturriak bere bizitza-osasuna kudeatzen du.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // OS ohiko hiletak ez dute ziklorik, beraz oherketa-kontaketa goratzen dute besterik ez,
    // eta laguntzaile-purgaketarako lana sartzen dute.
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
    // Zikloak askean itzulitu aurretik iristen diren oherketak, hurrengo birak nukleo-gertaerarik
    // blokeatu-eragozkorriko eskaneaketa izatea besterik ez dute, beraz bidaltzaileak etengabe oheratzen du, benetan oherketa-gertaera bat biltzen da arte.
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

    // Oinarrizko eraikuntzak ez du nukleo-aldakerik atxikitzen, beraz purgaketak ezer ez du aurkezten。
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Mugatutako itxaronak, osatuta ez badago ere, denbora-eremua iragandakoan itzultzen du.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Aske berreskuraketak purgatutako irainetik geldo diren cache-ak askatzen ditu.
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

### Oinarrizko gidaria eta thread arteko pizketa

- `MacPlatform`-k `Platform` inplementatzen du, `probe_topo`-k `MacTopo` itzultzen du, `new_driver`-k uneko hiletari lotutako `Rc<MacDriver>` eta hiletazain igarotzeko `MacWake` sortzen du, eta ahal bada uneko hileta `QOS_CLASS_USER_INTERACTIVE`-ra ezartzen du. `MacDriver::new` baliozkotzat hartzen da; `new_with_tick`-k zuzenean itxaron-graduak jaso egiten ditu.
- `MacDriver`-k `IoDriver` inplementatzen du, `flush_submit`, `submit_wait`, `reclaim_idle` eta `local_wake` emanez. `submit_wait(None)` osaketa, oherketa edo seinalea itxaroten du, `Some(d)`-k itxaron-tartea mugatzen du; gradua instalatuta badu, ez-zerokun itxarona gradu-araizko goiko alderantzera biribiltzen da, gradurik instalatu gabe edo zerokun itxaronean tartea mantentzen da, `i32::MAX` segundo baino gehiagoko muga moztu egiten da.
- `MacDriver`-k gainera `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` eta `register_aux_drain` ditu. `net` aktibatzean `ready_live_cnt` eta `ready_seg_cnt` ematen ditu; `fs` aktibatzean `fs_pool_started` eta `fs_pool` ematen ditu.
- `AuxDrain::drain`-k zirkulu honetan prozesatutako sarrera kopurua itas dezake. `submit_wait`-k lo-etekean eta itulian berenba baliatzen du, beraz nukleo-threadtik sartutako sarrerak ez dute itxaron-timerik itxaron behar, beste threadek sartutako sarrerak piztearekin iristen dira.
- `MacWake`-k `RemoteWake` inplementatzen du, `wake` edozein threadean deitu daiteke. Eremua ixtean deialdia zer-egiteko bihurtzen da; helburu zikloa martxan dagoenean partekatutako izena soilik ezartzen da, helburua inaktiboan dagoenean `EVFILT_USER` pizten da.

### Topo-maketa detekzioa eta erloia

- `MacTopo`-k `Topology` inplementatzen du, `hw.nperflevels` eta `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` irakurrita, maila zeroa errendimendu-nuklo gisa eta gainerakoak eraginkortasun-nuklo gisa markatuz; zuhaitza ez dagoenean `hw.logicalcpu`, `hw.ncpu` eta `hw.physicalcpu`-ra itzulera egiten du.
- `pin_current`-ek nuklo-motaren arabera `QOS_CLASS_USER_INTERACTIVE` edo `QOS_CLASS_UTILITY` ezartzen du, eta `thread_affinity_policy`-kin cache afinitate-etiketak idazten ditu; `pin_verify`-k afinitate-estrategia irakurten du, kernelak ez bale baloratzean, thread bera zerbitzu-maila gogorarazpena erabiltzen du.
- `probe_page_byte`-k lehenago `hw.pagesize` irakurten du, porrotan `hio_buf::page_byte()`-ra biratzen du, gero 4 KiB-ra; `probe_low_power`-k `HIO_LOW_POWER` besterik ez irakurten du, ez badago edo `0` bada `false` da, detekzio-akatsak ez du begizta-lana akatsuan pizten.
- `profile_env`-k oinarrizko orrialdea, bateria-baxua eta aurretik-presetak `ProfileEnv`-tan biltzen ditu; macOS-ek ez du NUMA ezta cgroup ere, biak itxita mantentzen dira.
- `background_worker_init` zuzenean `hio_exec::BlockingCfg::with_worker_init`-ri pasatzen da; `MacDriver` sortzean uneko hileta interaktibo-maila ezartzen du primitibo bera erabiliz. Biak `pthread_set_qos_class_np` erabiltzen dute uneko hileta ezartzeko, porrotan jasotako maila mantentzen besterik ez da。
- `MacClock`-k `Clock` inplementatzen du, `now_ns` eta `mono_now_ns` `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` irakurten dituzte. Erlaia hau commpage-k ematen du, laginketa ez da sistemari deitu, eta prozesu bizi-aldian monotono mantentzen da.
- `platform` modula macOS eraikuntzak soilik dago, `IS_NATIVE` beti egia da.

### Hardware egokitzapen mailak

- Orrialde-tamaina `hw.pagesize`-ra begira, `io_align`-k `max(4 KiB, page_byte)` hartzen du; Apple Silicon-en 16 KiB orrialdeak zuzenean I/O cache-a eta aurretik-esleitutako tarteak mugatzen ditu.
- Gertaera-zikloak deitzailaren zehaztasun-itzarona gordetzen du lehenetsita; `new_with_tick` bidez ez-zeroko gradua sartuta badago, mugatutako muga gradu-araizko goiko alderantzera biribiltzen da, zerokun mugatik behin-behineko blokeatu-eragozkorriko eskaneaketa besterik ez egiten da.
- P/E nukleak `hw.perflevel*`-k zehazten ditu, ezean guztiak errendimendu-nukletzat hartzen dira; gertaera-zikloak interaktibo-maila hartzen du, blokeatzen duen hileta tresna-maila instalatu dezake, ezarpenak seguru porrotatu dezake exekuzioan, nukleari lotutako hiletak bere nukle-maila mantentzen du.
- Bateria-baxua abiarazleak `HIO_LOW_POWER` bidez adierazten du (hutsik ez eta `0` ez bada aktibatuta); markatuta badago runtime-ak `Interrupt` behartzen du eta NAPI itxiten du, macOS atzealdeak ez du bateria-egoera bera asmoz iragartzen.

### Socket orokorrak eta bufferak

`net` ezaugarria aktibatzea eskatzen du.

- `UnboundSock`-k ziklo batera ez lotutako deskriptorea bildzen du, `AsRawFd` eta `AsFd` inplementatuz; `domain` eta `sock_type` bidez protokolo-familia eta mota begiratu daitezke, eta nukloen artean balioan garraiatzen da.
- `MacSock` zikloak harrapatutako socketa da, `raw_fd`, `domain`, `sock_type` eta `AsRawFd` eskaintzen ditu. Mota hau ezin da threaden artean transferi, suntsitzean gero-sa berreskuratzen du.
- `MacBufPool` eta `MacManagedBuf` mota-alizenak dira, hurrenez hurren, `hio_buf::ManagedBufPool` eta `ManagedBuf` motenak; beste backend batzuekin implementazio bera partekatzen dute. Bilduak `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` eta `mapped_byte_cnt` eskaintzen ditu; buferrek, berriz, `len`, `cap`, `is_empty`, `class` eta `as_slice` eskaintzen dute, eta `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` eta `SetLen` inplementatzen dituzte.
- `MacDriver`-k `NetDriver` inplementatzen du eta `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` eta lehenetsia den `sock_drop` eskaintzen ditu. Deskriptore berriak blokeorik gabe, `FD_CLOEXEC` eta `SO_NOSIGPIPE` aukerekin ezartzen dira, eta `SockCfg`-ren arabera helbideen berrerabilera, `TCP_NODELAY`, bidalketa- eta jasotze-buferrak eta `IPV6_V6ONLY` aplikatzen dira. Halaber, `suspend_sock` eta `resume_sock` daude: atsedenaldian, ziklo nagusiko iragazkia kendu besterik ez da egiten, deskriptorea eta prestutasun-atzaparra gordetuz; atsedenaldia amaitzean, bere leku bera berriz muntatzen da, berriz onartu edo prestutasun-egoera esleitu gabe.
- Helbide-kodifikazioak `sin_len` edo `sin6_len` idazten du; deskodifikatzean, lehen helbide-familia eta balio berenbako luzera nahikoa den egiaztapena egiten da, gero eremuak irakurtzen dira.

### TCP transmisioa eta fitxategi-igorera

- `tcp` ezaugarria aktibatzean, `MacDriver`-k `TcpDriver` inplementatzen du: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` eta `tcp_shutdown`.
- `tcp_connect_with`-k `connectx` deitzen du lehen paketa SYNarekin batera bidaltzeko; kernelak uko egiten badio, errorea zuzenean gorantz propagatzen da, eta ez da `connect` arruntaren bidez berriro saiatzen arrazoia jatorrizkoa estaltzearren. Konexio asinkronoa amaitutakoan, `SO_ERROR` bidez bereizten da arrakasta ukoaren ondoriozkoa den ala ez.
- Bektore-irakurketa/igorera `readv` eta `writev` erabiltzen ditu; 16 edo gutxiago `iovec` stackean jartzen dira, gehiago bada heap-ean mugitzen dira eta `IOV_MAX`-ekin mugatzen dira. `tcp_send_zc`-k Darwin-en ez du zero-copy bidea, `tcp_send`-kin berdin da.
- `tcp_recv_managed`-k gertaera-geroak dakartzan byte gogorarazpena irakurten du, beharrez bada `FIONREAD` eta `MSG_PEEK` batekin berrikus egiten du, gogorarazpenarekin tamainarik pixkarrenak pilako blokea mailegatzen du; gogorarazpena huts egiten badu, pilako blokea berreskuratu eta berriro loan uzten du.
- `fs` eta `tcp` aldi berean aktibatuta daudenean, `MacDriver::send_file_fd`-k deskriptore hutseko sarrera gordetzen du, barrutik `send_file_range` hezurdura partekatua bideratuz; `SendFileDriver::send_file_raw`-k fitxategi-deskriptorea deskriptorera bihurtu ondoren, sarrera bera erabiltzen du. Baliozkotzea, idazteko aukera baztertzea eta erroreak sailkatzea hio_reactor-ean egiten dira; crate honek `sendfile` behin bakarrik deitzen du: geratzen den kopurua behin bakarrik bidaltzen du (`SendFileHost::TRANSFER_MAX` balioa `u64::MAX` da). Darwinek, `EAGAIN` edo seinale baten etengunean ere, aurreratutako byte kopurua idazten du, eta kopuru hori urrats horren aurrerapen gisa ematen zaio hezurdurari.
- Luzera zero bada, `Ok(0)` itzultzen da moztu aurretik: `sendfile`-k hori fitxategiaren amaierara bidaltzat interpretatzen du. Luzera zero baino handiagoa bada, `off_t`-ren muga gainditzen duen desplazamenduari `InvalidInput` errorea ematen zaio; tartea `off_t::MAX`-ean moztu egiten da, eta ez da desplazamendu negatibora itzuliko. Itxaronaldi bakoitzaren ondoren, helmugako deskriptorea berriz analizatzen da; itxita dagoen deskriptoreak `EBADF` itzultzen du kernelera deitu aurretik.

### UDP artxo-prozesaketa eta ECN

`udp` ezaugarria aktibatzea eskatzen du.

- `MacDriver`-k `UdpDriver` inplementatzen du, konfigurazio sinkronoa (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), pakete bakarreko eta taldekako bidalketa eta jasotze asinkronoa (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), eta blokeorik gabeko bide azkarrak (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) barne.
- Talde bakoitzeko muga gorena taldearen edukierak zehazten du. `recvmsg_x` eta `sendmsg_x` funtzioak `dlsym(RTLD_DEFAULT, ...)` bidez behin bakarrik deskargatzen dira, dagokien ziklo-hariak lehen aldiz erabiltzen dituenean, eta hariaren tokiko unitatean gordetzen dira; beraz, taldekako sarrerek ez dute aldagaia atomikoa irakurtzen. Ikurra falta bada edo `ENOSYS`, `ENOTSUP` edo `EOPNOTSUPP` itzultzen bada, paketez pakete `recvmsg` eta `sendmsg` funtzioetara atzera egiten da. Konpilazio-debugerakoan `HIO_MAC_UDP_NO_MSG_X` ezarrita, atzera-bidea nahitaez erabiltzen da; aldagaiak eta ikurrak ziklo-hari bakoitzean behin irakurtzen dira.
- `udp_send_connected` eta `try_send_connected` funtzioek helmugako helbidea baztertzen dute konektatutako soketeetan, XNUk helbide esplizitua `EISCONN` errorearekin baztertu ez dezan; `udp_recv_connected` eta `try_recv_connected` funtzioek iturburuko helbidea baztertzen dute eta byte-kopurua baino ez dute itzultzen, nukleoaren konektatutako-egoeraren semantikarekin bat etorriz.
- `MsghdrX` XNU-ren `struct msghdr_x` arabera deklaraturik dago, konpilazio-denborako asmendioak `msghdr` publikoko eremu baten desplazamendua eta osoko tamaina, lerrokatzea egitura horiaren mende finkatzen du.
- Jasotzaileak `IP_RECVTOS` edo `IPV6_RECVTCLASS` bidez paketa bakoitzeko trafiko-kategoria irakurten du, bi biten bidez ECN kode-puntua ateratzen da; `set_tos_ecn` `IP_TOS` eta `IPV6_TCLASS` idazten ditu.
- Konektatutako socketen artxo-igorera `getpeername` bidez kontrakoa irakurri eta paketa bakoitza alderatu egiten du, bat egiten ez bada `EISCONN` txerra ematen da, `sendmsg_x` konektatutako bide azkarran helbidea isildasunez utzi ez dezan.
- `set_gro` eskaera onartzen du baina ez du konbinatzea egiten, `gso_max_seg` 1 itas dezake; `udp_send_gso` segmentu bakoitza datagrama independentetzat artxo-deialdian ematen du.

### Unix domeinuko socketak

`uds` ezaugarria aktibatzea eskatzen du.

- `MacDriver`-k `UdsDriver` inplementatzen du, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` eta `uds_shutdown` eskaintzen ditu.
- Bidea ez hutsen fitxategi-sistemako bidea izan behar du: lehen bytea NUL den abstraktu izenak ukatzen dira, barruko NUL eta bideak amaiera NUL barne `sun_path` luzeran sartzen ez bada txerra ere; kodifikatzean `sun_len` idazten da, luzerak helbide-familia, bidea eta amaiera NUL estaltzen dituena.
- `uds_bind`-k `EADDRINUSE` aurkitzean lehen datagrama proba bidez bide horretara konektatzen saiatzen da: soilik socket-fitxategia eta `ECONNREFUSED` itulian dagoen zaharretako sarrera ezabatzen dira eta saioa egiten da, zaindari aktiboak, fitxategi arruntak, direktorioak eta lotura sinbolikoak berdin utzita.

### Esku-hartzeen askapen atzeratua

- Direktorio-entzumenen eta muntatze-entzumenen esku-hartzeak ziklo-egoera maileguan dagoenean deskonstratzen dira; haien atalak eta deskriptoreak hariaren tokiko `hio_slab::DeferQueue` atzerapen-ilarari ematen zaizkio, eta hurrengo `submit_wait` txandak itxi egiten ditu. Deskriptoreak irekita mantentzen dira `EV_DELETE` amaitu arte, deskriptore bera berrerabiltzen duen entzumen berria ezabatzea eta berrerabiltzea saihesteko.
- `MacSignal` ziklo-egoera maileguan dagoenean deskonstratzen da; haren atala eta belaunaldi-marka hariaren tokiko atzerapen-ilaran sartzen dira. Hurrengo `submit_wait` txandak atala askatzen du, `EV_DELETE` egiten du eta prozesu-mailako arm-kontagailua jaisten du. Zikloa ixtean, ziklo horretan geratutako ilarako elementuak zuzenean baztertzen dira, itzalpen-prozesuak denak batera askatu baititu.
- Soketa askapen-ilara hutsik badago, erreferentzia-ahul murrizketa eta jabe-aldereak gainditu egiten dira, aske birak ez du zatiketa horren kostua ordaintzen.
- `MacDirWatch`-ek direktorio-mailako dirty gertaerak baino ez ditu sortzen (`name` hutsik dago, zero biltegiratze-eskaera); deitzaileak `FsBulkDirDriver`-rekin batera berriz eskaneatzen du; XNUko `EVFILT_VNODE`-k ez ditu azpidirektorioen izenak ematen, eta, beraz, handleak ez du biderik gordetzen, ezta snapshot-aren egoerarik ere.
- Muntaketa-taulako `getfsstat` eta muntaketa-puntu bakoitzeko `pathconf` guztiak `MacDriver::fs_pool`-ri esleitzen zaizkio; muntaketa sareko edo lo moduko kanpoko bolumenetako deialdi blokeatuek ez dute event loop-aren hariak geldiarazten.
- Muntaketa-entzuleak `mount_watch_open`-ean lehenik `EVFILT_FS` erregistratzen du; lehen `mount_watch_next`-ek oinarri-lerro bat baino ez du sortzen. Ondorengo bira bakoitzean, lehenik `dirty` garbitzen du, gero snapshot berria hartzen du eta aldeak bateratzen; aldaketarik ez badago, soilik eteten da. Snapshot-aren bitartean iristen den jakinarazpen batek hurrengo biran berehala esnatzen du, eta ez da xurgatzen.
- Direktorio- eta muntaketa-itxaropen-sailak `waker_gen` erregistratzen dute: zeregin berek entzule berari aldi berean itxaropena egiten badute, bertan behera utzitako futureak berak idatzitako instalazioa baino ez du garbitzen, eta ez du hurrengo itxaropeneko wakerra akatsenez garbitzen; waker berria instalatzean soilik klonatzen da behin.
- `dir_watch_close` eta `mount_watch_close`-ek handlearen jabea egiaztatzen dute; `MacDriver`-ren arteko deialdiek `InvalidInput` itzultzen dute. Kontsumitutako handleak hala ere bere jabearen loop-ak askatzen ditu deskonstruktorean.

### Fitxategi-eragiketak eta disko-pila

`fs` edo `watch` ezaugarria aktibatu behar da; `watch`-eko direktorio- eta muntaketa-taulen eskaneamenduek disko-pool bera berrerabiltzen dute.

- `MacFile`-k `raw_fd`, `AsRawFd` eta `Debug` eskaintzen ditu. Deskriptorea `Rc<OwnedFd>` gisa gordetzen da, zirkuluko eragiketa propioa klonatzen du, future cancelatu eta eremua baztertzean azken harrapilarriak ixten du.
- `hio_fsblock::FsPool` `MacDriver::fs_pool`-k beharrean abiarazten du. `submit`-k `FsFuture` itzultzen du, `submit_batch`-k sarrera-orduan antolatutako `Vec<FsFuture<R>>` itzultzen du, haien irteerak `(FsOutcome, R)` dira; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` eta `worker_qos` behaketa helburuz erabiltzen dira.
- `FsOp`-k `nop`, `callback`, eta deskriptorea eta bufferak bizirik mantentzea deileiari eskatzen zaizkion ezseguruen konstruktoreak `read_at`, `write_at` eskaintzen ditu. future goiz baztertzen bada errenako slot cancel-izena bidez txertatzen da, bazterturiko karga slotetik gertu gelditzen da, nukleo-threadak gertaera-osatzeak baliatzean askatuz.
- Nukloa eta lan-threadak artean 256 slot ekoizle-berriko kontsumitzaile-berriko bi errenak daude, bi eraketa indizeek bakoitza 128 byte cache-lerroa dute; lan-threadak loan sartu aurretik eta nukleo-threadak kanpa-jotze aurretik `SeqCst` hesiak exekutatzen dira, ARM64-n bidezki eta irakurketa berantzeratzeak piztea gal ez dezan. Lan-threadak eragiketa panic harrapatzen du eta akats-osatzea argitaratzen du, errenako slot ez gal daitezen.
- `MacDriver`-k `FsDriver` inplementatzen du: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, lehenetsitako `file_drop`, eta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin-ek ez du `O_DIRECT`, `Cap::direct_io` egia da, irekitzean `F_NOCACHE` deskriptorea erabiliz cache bateratua itxiten da, iradokia ukatuz irekiera porrotxeko; `no_cache` ahal dena cache-a ixteko. irakurketa-eta idazketa arruntak `pread` eta `pwrite` bidez lan-hiletari pasatzen dira, behin-behineko luzera `i32::MAX` ez igaroz; `O_APPEND` duten eskuilak `write` erabiltzen dute, XNU-ak `pwrite`-n gehigarriaren semantika utziko duelako.
- `file_sync`-ren `SyncMode::Data` eta `SyncMode::Barrier` `F_BARRIERFSYNC` bideratu, `SyncMode::Full` `F_FULLFSYNC` bideratu; bolua komandu hori eusten ez badu `fsync`-era itzuli. `fs_sync_dir`-k `O_DIRECTORY` bidez direktorioa irekitzen du eta `F_FULLFSYNC` exekutatzen du.
- `file_alloc`-k lehen `[off, off + len)` tarteak `io_align`-ra kanpoko alderantzera biribiltzen ditu, gero `F_PREALLOCATE` eta `F_PEOFPOSMODE` erabiliz helburu-amaierara esleitzen du, lehenago jarraitutasuna eskatuz, porrotan jarraitutasuna kentzen du eta berriro saiatzen da; biribiltzeak `i64::MAX`-gaindoan igarotzen bada, jatorrizko tarte mantentzen du eta muga-egiaztasunari ematen dio, jatorriz ere muga gainditzen zuen eskerekin sarrera baliogabea itzultzen du, ez da inguratu.
- `F_NOCACHE`-rekin irekitako deskriptoreak ez du cache bateratuan pasatzen, irakurketa-eta idazketa cache-ak eta fitxategi-tarteak `io_align` mugen artean egon behar dute; cache-ertzeak `hio_buf::AlignedBuf`-k ziurtatzen du, `file_advise`-k `F_RDAHEAD` txandagailuarekin jarraian irakurketa-aurrerakoa egiten du, `Advise::DontNeed` zuzenean itzultzen du.

### macOS ez diren xehetasun-eraikuntzak

macOS ez den helburutan ez da gidari-, sare- eta fitxategi-moduluak konpilatzen, `platform` modulea ez dago, crate-ak goiko module hutsa besterik ez du gordetzen. Goiko lan-gelak Linux, Windows eta bestelako inguruetan plataforma-arteko konpilazioa eta egiaztatzea osatu ditzake.
