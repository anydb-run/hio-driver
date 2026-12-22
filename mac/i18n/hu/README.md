# hio_mac

Az hio futtató macOS hátlapja közvetlenül a `kqueue` `kevent64` felületén alapul; az egyes magon futó végrehajtási ciklus számára topológia- és szolgáltatási minőség-kezelést, szálközi ébresztést, fogadókapu-készenléti gyorsítótárat, TCP-t, UDP-t, Unix területi fogadókaput és igény szerint indítható fájlkazettát biztosít.

A macOS nem rendelkezik `eventfd`-del, és fogadókapura aszinkron beküldést sem indíthat. A `hio_mac` egyetlen `kqueue` leíróval viszi a ciklust: a beküldés, a begyűjtés és az ébresztés egyetlen útvonalra konvergál; a szokásos fájlokat nem hajtja meg a `kqueue`, ezért az igény szerint indított fájlkazetta-szálra bízza őket.

## Fő jellemzők

- Egyetlen leírót használó eseményciklus: a beküldés, a befejezések betakarítása és az ébresztés ugyanazt a `kqueue`-t használja; a módosításokat 128 elemű kötegekben adja át a kernelnek, és kiolvassa az `EV_ERROR`-nyugtákat, az eseménykötegek mérete szintén legfeljebb 128.
- Éle-érzékeli készenlét: az első felvételkor az `EVFILT_READ` és `EVFILT_WRITE` (`EV_CLEAR`) kerül átmeneti tárolásra, a következő `submit_wait` körben batch-ben beküldésre és regisztrálásra; a rendezett állapotú adás-vétel már nem küld módosítást. A fogantyúburkolat a megosztott motor `hio_reactor::Sock` típusát használja, közvetlenül a `Rc<SockReady>` egyes magon futó gyorsítómémoirehoz kapcsolódik, a forró útvonalon zárlat nélkül. Sikeres beküldés után a már fogyasztott előtag alapján közvetlenül `set_registered(true)`-t ír; nem dekódolja a `udata`-t és nem keres a táblázatban. A párosított szűrő jelölési költsége és a módosítás hossza egymástól független; a már fogyasztott előtagot a `change_head` mutató viszi tovább, a farok áthelyezése nélkül. Ha az előtag a páros közepén vágódik el, a páros függőben marad, és csak a már fogyasztott számot vonják le. A fogadókapu felszabadításánál annak módosításaira síremléket jelölnek, és a megfelelő függő elemet eltávolítják; a farkot a következő beküldésnél egyszerre tömörítik, nem minden fogadókapura újrarendezik a többi indexet.
- Zónánkénti késleltetett felszabadítás: amikor a leíró kölcsönben lévő ciklus bezár, a felszabadítandó elemek az illető ciklus szerint csoportosítva sorba állnak. Minden körben csak a saját ciklus csoportját veszik le; a többi ciklusra váró elemek nem vesznek részt a szkennelésben. Az eltűnt ciklusok csoportjait a szál maga szabadítja fel, mielőtt a mag befejezi a műveletet.
- Alaplap és igazítás adaptáció: a `getattrlistbulk` kötegelt pufferét a `hio_buf::page_byte()` szerint felfelé kerekítik; a `F_PREALLOCATE` tartományt a `hio_buf::io_align()` (legalább 4 KiB alaplap) szerint kifelé kerekítik, a 4 KiB-t pedig már nem kezelik Apple Silicon lapméretként.
- Szálközi ébresztés: a `MacWake` egy megosztott ébrenléti jelzőt és egy regisztrált `EVFILT_USER`-eseményt kezel; amíg a célciklus fut, csak a jelzőt módosítja, és csak akkor lép be a kernelbe `NOTE_TRIGGER` segítségével, ha a cél alszik vagy elalvás előtt áll.
- Szolgáltatási minőség elhelyezése: a `MacTopo` a `hw.perflevel*` értékeiből olvassa ki a teljesítmény- és hatékonyságmagokat; az elhelyezéskor `pthread` szolgáltatási minőség-osztályt állít be, és Mach gyorsítómemória-illeszkedési utalást csatol. Az eseményciklus `QOS_CLASS_USER_INTERACTIVE`-t kap; a blokkoló munkaszál a `background_worker_init` keresztül `QOS_CLASS_UTILITY`-t vehet fel – a mag elutasításakor csak az örökölt osztály marad fenn. A lemezkazetta worker-osztályát a `hio_fsblock` maga állapítja meg.
- Opcionális lemezkazetta: a `hio_fsblock::FsPool` az első fájlműveletkor indul el; a munkaszál `QOS_CLASS_USER_INITIATED` minőséggel a teljesítménymagon tartózkodik, hogy a szinkron rohamok ne fizessék meg a szálközi ébresztési késleltetést. A mag és a munkaszál két 128 bájtban igazított, egyetlen producer / egyetlen fogyasztós gyűrűn kommunikál; a gyűrű fiókjai egyetlen gyorsítómemória-sorra korlátozottak (`FsOp` ≤ 48 bájt, `SubJob` és `DoneJob` ≤ 64 bájt). Az inaktív `OpenPath` és `IovSet` dobozok visszatérnek a kazettába újratermelésre.
- Szinkron selejtezés: a `MacFile` és a `MacSock` `Drop`-je közvetlenül az alapértelmezett `file_drop` / `sock_drop`-on keresztül a hívó szálban felszabadítja a leírókat és a készenlét-bejegyzéseket; nem oszt fel feladatot, és nem függ a futó ciklustól.
- Ortogonális funkciószeletek: a `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` és `signal` külön-külön kapuzolt, és szükség szerint kerülnek be a megfelelő primitívek.

## Funkciókapcsolás

- Alapértelmezett üres funkciók: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (együtt a `hio_posix/net`, `hio_reactor/net`, `ihash` és `hio_slab` bekapcsolásával): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, a `hio_reactor` megosztott készenléti táblázata
- `tcp` (együtt a `net`, `hio_posix/tcp` és `hio_reactor/tcp` bekapcsolásával): `TcpDriver` megvalósítás, `connectx` kapcsolatteremtés, vektoros küldés-fogadás, valamint a `kevent64_s::data` alapján irányított kezelt fogadócsomagok
- `idle` (együtt a `tcp`, `hio_posix/idle` és `hio_slab/idle` bekapcsolásával): `IdlePoll`, privát, egyszer használatos `kqueue`-kérdező az üresjáratú kötegelt figyeléshez
- `udp` (együtt a `net`, `hio_posix/udp` és `hio_reactor/udp` bekapcsolásával): `UdpDriver` megvalósítás, kötegelt küldés-fogadás, ECN küldés-fogadás, kapcsolati socket célállomás-ellenőrzés
- `uds`（`net`, `hio_posix/uds`, `hio_reactor/uds` bekapcsolásával együtt）: `UdsDriver`, `UdsHandlePassDriver`（`SCM_RIGHTS` alapján több leíró atomi átadása）
- `fs`（`hio_fsblock`, `hio_posix/fs` bekapcsolásával együtt）: `MacFile`, az `hio_fsblock` `FsOp`/`FsPool` elemei, a teljes aszinkron fájl-műveletcsomag, valamint `FsExtDriver`, `FsBulkDirDriver`（`getattrlistbulk`）
- `watch`（`hio_posix/fs`, `hio_fsblock` és `hio_slab` bekapcsolásával együtt）: `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/csövek）és `MountWatchDriver`（`EVFILT_FS` + `getfsstat`）; könyvtár- és csatolási táblaszkennelés egyaránt lemeztárolón fut
- `shm`（`hio_posix/shm` bekapcsolásával együtt）: `ShmDriver` és `MacShm`（`shm_open` + `mmap`）
- `proc`（`hio_posix/proc` bekapcsolásával együtt）: `ProcSpawnDriver`（`posix_spawnp` fehérlista-alapú öröklés, `Suspend`/`Resume`/`Kill`）
- `tty`（`hio_posix/tty` bekapcsolásával együtt）: `TtyDriver` és `MacRawGuard`
- `signal`（`hio_posix/signal`, `parking_lot`, `hio_slab` bekapcsolásával együtt）: `SignalDriver` és `MacSignal`（`EVFILT_SIGNAL`）

Amikor az `fs` és a `tcp` egyszerre van engedélyezve, a `MacDriver` kiegészítőként megvalósítja a `SendFileHost` és a `SendFileDriver` interfészt is, és a Darwin `sendfile` segítségével fájltartományokat juttat a szocketbe.

## Fájlszerkezet

- `src/lib.rs`: a modulok szervezése, a funkciókapcsolás és a crate gyökerének nyilvános exportjai.
- `src/tune.rs`: platformfüggetlen tiszta levezetés: szolgáltatási minőség-osztály-mapping, várakozási időtúllépés lépcső szerinti kerekítése, `io_align` intervallum-kerekítés és felfedező visszaesés; nem Darwin gazdagépen is egységtesztelhető.
- `src/topo.rs`: `MacTopo` topológia-elemzés és szolgáltatási minőség elhelyezése, alapoldalméret- és alacsony töltöttség-felfedezés, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: a `MacWake`, a megosztott ébrenléti jelzőn és az `EVFILT_USER`-en alapuló ébresztés megvalósítása.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` és a `kevent64` eseménykörforgás, a megosztott készenléti állapotot kezelő `ReactorInner`; az átmeneti lista a `change_head` kurzorral és a sírjelöléssel megszünteti a szocketek egyenkénti áthelyezését, a `compact_dead_change` a következő beküldéskor egyszercsapásos tömörítést hajt végre, a felszabadítások és az írási érdeklődési változások a `hio_slab::DeferQueue`-ba kerülnek, a regisztrációk kiürítését pedig a `hio_posix::aux` szolgáltatja.
- `src/watch.rs`: a könyvtár-, folyamat-kilépés- és nyers leírófigyelést megvalósító `WatchDriver`; a slot-tábla a `hio_slab::GenSlab`-t használja újra, a figyelési tokenek megőrzik a watch-jelölés magas bitjeit, a bezárt fogantyúk pedig a `DeferQueue` késleltetett sorába kerülnek.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` megvalósítás, valamint a `NetDriver` / `NetStdDriver` továbbítása a megosztott motor felé.
- `src/tcp.rs`: a `TcpDriver` továbbítása, a `connectx` kapcsolatteremtése, a `SendFileHost` megvalósítása (egyszeri `sendfile`, felső korlátként `u64::MAX`), valamint a `StreamVecHost` `writev`-alapú szétszórt küldése.
- `src/udp.rs`: `UdpDriver` továbbítás és a `UdpBatchHost` `recvmsg_x`/`sendmsg_x` batch-feldolgozása csomagonkénti visszaeséssel.
- `src/uds.rs`: `UdsDriver` továbbítás; az Unix területi címek, csatolás és elavult útvonalak visszaszerzése a megosztott motor és a `hio_posix::uds` feladata.
- `src/fs.rs`: átlátszatlan `MacFile` fogantyú, `FsBlockHost` csatolás, `FsDriver` és `SendFileDriver` továbbítás; a `file_alloc` a lemezkazettának átadása előtt az intervallumot `io_align` szerint kerekíti. A lemezkazetta és az általános fájlműveletek a `hio_fsblock`-ból származnak, a POSIX fájlsegítség a `hio_posix`-ból.
- `src/fs_bulk.rs`: a `FsBulkDirDriver` `getattrlistbulk` tömeges szkennelése és kötetinformáció-olvasása; a batch-puffer az alapoldalméretre felfelé kerekít.
- `src/fs_ext.rs`: az `FsExtDriver` szétszórt olvasása és írása, tartományzárjai, linkkezelése és időbélyegei.
- `src/net_ext.rs`: a `NetExtDriver` szocket-hangolása, nem fogyasztó kémlelése és szétszórt datagramküldése.
- `src/uds_pass.rs`: a `SCM_RIGHTS`-alapú többfogantyús átadás és a `MAX_PASS_FD`.
- `src/mount.rs`: az `EVFILT_FS` + `getfsstat` segítségével készített csatolástábla-pillanatkép és eltérés-egyesítés (a `hio_trait::diff_mount_li` újrahasznosításával; sem a fennmaradó, sem a teljes kapacitás változása nem minősül újracsatolásnak); a fogantyú-slotok a `hio_slab::GenSlab`-t használják újra, a blokkméret, a teljes és a rendelkezésre álló kapacitás közvetlenül a `statfs` adataiból származik; a szűrőt az első pillanatkép előtt regisztrálják, a pillanatképet és a `pathconf`-ot mindkettőt a lemezpoolon hajtják végre.
- A `tests/unit/` könyvtárban a `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` és `tcp.rs` fájlok a gyorsítótárazott commitok, a készletlisták, a platformfelismerés, a jelzés-visszaigazolások, valamint a késleltetett felszabadítás és lezárási kezelők cél szerinti elemzését fedik le; az ilyen integrációs tesztek, mint a `tests/net_ready.rs`, a `tests/` gyök
- `examples/wake_cancel.rs`: szálközi ébresztést, kiegészítő ürítést, gyűjtött beküldéseket és üresjárati visszanyerést bemutató példa.

## Használat és felületek

A következő teljes, futtatható példa az [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs) fájlhoz tartozik:

```rust
//! Egyszeres macOS eseménycikluson keresztüli szálközi ébresztés, aux ürítés és átmeneti beküldés.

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

  /// A küldő futásának a demóban engedélyezett időtartama.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// A küldő két ébresztése közötti időköz.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// A demo befejezéséhez szükséges rövid várakozási felső korlát.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// A producer által minden ébresztéskor bejutatott elemek száma.
  const ITEM_CNT: usize = 3;

  /// Az aux források, amelyeket a ciklus minden várakozás előtt és után ürít.
  struct DrainHook {
    /// A producer által bejutatott, de a ciklus által még nem felszabadított elemek száma.
    pending: Arc<AtomicUsize>,
    /// Ezen a hookon keresztül a ciklus élettartama alatt felszabadított elemek száma.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// A demo futtatása.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // A macOS nem tud rögzíteni szál-id-t; az elhelyezéskor a kiválasztott mag szolgáltatási minőség-osztályát kérheti,
    // és Mach gyorsítómemória-illeszkedési utalást csatol hozzá.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // A ciklus csak gyenge referenciát tárol; a forrás önmaga kezeli élettartamát.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A szokásos OS-szál nem tartja a ciklust, ezért csak az ébresztőszámlálót növeli,
    // és aux ürítésre dolgozatot küld be.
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
    // Az ébresztések, amelyek a ciklus inaktív állapotba való visszaállása előtt érkeznek,
    // csak nem blokkoló szkenneléssé teszik a következőt; ezért a küldő folyamatosan ébreszt, amíg tényleges ébresztési eseményt nem gyűjtenek be.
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

    // Az alapértelmezett build nem tárol átmenetileg mag-módosítást, ezért a flush semmit nem ad ki.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A korlátos várakozás akkor is visszatér, ha nem fejeződött be – időzítő lejáratásakor.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Az inaktív visszanyerés felszabadítja az ürített roham által hátrahagyott buffereket.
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

### Alapillesztő és szálközi ébresztés

- A `MacPlatform` a `Platform`-ot valósítja meg; a `probe_topo` `MacTopo`-t ad vissza; a `new_driver` a jelenlegi szálhoz csatolt `Rc<MacDriver>`-t és szálközi átadható `MacWake`-t hoz létre, és megpróbálja a jelenlegi szált `QOS_CLASS_USER_INTERACTIVE`-ra állítani. A `MacDriver::new` ekvivalens; a `new_with_tick` közvetlenül várakozási lépcsőt fogad.
- A `MacDriver` az `IoDriver`-t valósítja meg; `flush_submit`, `submit_wait`, `reclaim_idle` és `local_wake` felületet biztosít. A `submit_wait(None)` befejezésre, ébresztésre vagy jelzésre vár; a `Some(d)` a várakozási időt korlátozza. Lépcső telepítése után a nem nulla várakozást a lépcsőre kerekítik felfelé; lépcső nélkül vagy nulla várakozáskor az eredeti időt megtartja. Az `i32::MAX` másodpercnél nagyobb időtúllépés levágásra kerül.
- A `MacDriver` emellett `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` és `register_aux_drain` felülettel is rendelkezik. A `net` engedélyezése után `ready_live_cnt` és `ready_seg_cnt` érhető el; a `fs` engedélyezése után `fs_pool_started` és `fs_pool`.
- Az `AuxDrain::drain` az adott körben feldolgozott bejegyzések számát adja vissza. A `submit_wait` elalvás előtt és visszatérés után is egyszer kiüríti a regisztrált forrásokat, ezért a mag szála által betett bejegyzésekhez nem kell időzítőre várni, a többi szál által betett bejegyzések pedig az ébresztéssel együtt érkeznek meg.
- A `MacWake` megvalósítja a `RemoteWake` felületet, a `wake` bármelyik szálból meghívható. A leíró lezárása után a hívás üres műveletté válik; ha a célciklus éppen fut, csak a megosztott jelzőt állítja be, és csak akkor váltja ki az `EVFILT_USER`-t, ha a cél üresjáratban van.

### A topológia felderítése és az óra

- A `MacTopo` megvalósítja a `Topology` felületet, beolvassa a `hw.nperflevels`, valamint a `hw.perflevel{level}.logicalcpu` és `hw.perflevel{level}.physicalcpu` értékeket, a nulladik szintet teljesítménymagokként, a többit pedig hatékonysági magokként jelöli meg; a fa hiányában a `hw.logicalcpu`, `hw.ncpu` és `hw.physicalcpu` értékekre áll vissza.
- A `pin_current` a mag típusától függően `QOS_CLASS_USER_INTERACTIVE` vagy `QOS_CLASS_UTILITY` értéket állít be, és a `thread_affinity_policy` segítségével gyorsítótár-affinitási címkét ír; a `pin_verify` visszaolvassa az affinitási szabályzatot, ha pedig a kernel nem támogatja a lekérdezést, az aktuális szál szolgáltatásminőségi útmutatását használja helyette.
- A `probe_page_byte` először a `hw.pagesize`-t olvassa; hibás esetben a `hio_buf::page_byte()`-ra esik vissza, majd 4 KiB-ra. A `probe_low_power` csak a `HIO_LOW_POWER`-t olvassa: hiány esetén vagy `0` értéknél `false`-t ad, és nem nyit be szünetmentes lekérdezést felfedezési hiba miatt.
- A `profile_env` az alapoldalméretről, az alacsony töltöttségről és az előre beállított értékekről `ProfileEnv`-t állít össze; a macOS-en nincs NUMA és cgroup, így mindkettő kikapcsolva marad.
- A `background_worker_init` közvetlenül átadható a `hio_exec::BlockingCfg::with_worker_init`-nek; a `MacDriver` létrehozásakor ugyanezen primitívvel állítja a jelenlegi szált interaktív osztályra. Mindkettő a `pthread_set_qos_class_np`-t használja a jelenlegi szál beállítására; hIBA esetén csak örökölt osztály marad fenn.
- A `MacClock` megvalósítja a `Clock` felületet, a `now_ns` és a `mono_now_ns` is a `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` értékét olvassa. Ezt az órát a commpage biztosítja, a mintavételezés nem igényel rendszerhívást, és az óra a folyamat teljes élettartama alatt monoton marad.
- A `platform` modul csak macOS-re készült buildekben létezik, az `IS_NATIVE` értéke mindig igaz.

### Hardveradaptív beállítások

- Az oldalméret a `hw.pagesize` szerint határozódik meg; az `io_align` a `max(4 KiB, page_byte)`-t veszi. Az Apple Silicon 16 KiB-s oldala így egyszerre korlátozza a közvetlen I/O buffereket és az előzetes foglalási intervallumokat.
- Az eseményciklus alapértelmezetten megőrzi a hívó pontos várakozását; ha a `new_with_tick` nem nulla lépcsőt ad át, a korlátos időtúllépést a lépcsőre kerekítik felfelé. Nulla időtúllépésnél egyetlen nem blokkoló szkennelés történik.
- A P/E magokat a `hw.perflevel*` értékből állapítják meg; hiány esetén mind teljesítménymagként kezelik. Az eseményciklus interaktív osztályt kap; a blokkoló szálra eszközosztály telepíthető. A beállítás a futás alatt biztonságosan elbukhat; a már maghoz rögzített szál megőrzi mag-osztályát.
- Az alacsony töltöttséget az indító a `HIO_LOW_POWER`-on keresztül jelenti be (nem üres és nem `0` esetén bekapcsol). Beállítás után a futtató erőlteti az `Interrupt`-ot és kikapcsolja a NAPI-t; a macOS hátlap nem sejti elölről az akkumulátor állapotát.

### Általános socketek és pufferek

A `net` funkció bekapcsolása szükséges.

- Az `UnboundSock` egy még egyetlen ciklushoz sem rendelt leírót burkol, megvalósítja az `AsRawFd` és `AsFd` felületeket, a `domain` és `sock_type` segítségével lekérdezhető a protokollcsalád és a típus, és érték szerint mozgatható a magok között.
- A `MacSock` egy ciklus által már átvett socket, és biztosítja a `raw_fd`, `domain`, `sock_type` és `AsRawFd` műveleteket. Ez a típus nem vihető át szálak között, destruktora pedig visszaadja a készültségi rekeszt.
- A `MacBufPool` és a `MacManagedBuf` rendre a `hio_buf::ManagedBufPool` és a `ManagedBuf` típusaliasai, és a többi backenddel együtt ugyanazt a megvalósítást használják. A pool a `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` és `mapped_byte_cnt` értékeket biztosítja; a buffer a `len`, `cap`, `is_empty`, `class` és `as_slice` tagokat kínálja, továbbá megvalósítja a `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` és `SetLen` trait-eket.
- A `MacDriver` megvalósítja a `NetDriver` traitet, és a `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` valamint az alapértelmezett `sock_drop` műveleteket biztosítja. Az újonnan létrehozott leírókat egységesen nem blokkoló módba, `FD_CLOEXEC` és `SO_NOSIGPIPE` beállítással látják el, a `SockCfg` alapján pedig alkalmazva a címújrahasználatot, a `TCP_NODELAY`-t, a küldő- és fogadó puffereket, valamint az `IPV6_V6ONLY`-t. Emellett elérhetők a `suspend_sock` és a `resume_sock` műveletek: üresjáratú leállításkor csak a fő ciklus szűrőjét távolítják el, miközben a leírót és a készenléti rést megőrzik; az újbóli aktiváláskor a helyszínen csatolják vissza, anélkül, hogy újra fogadnák el vagy új készenléti állapotot rendelnek hozzá.
- A címkódolás beírja a `sin_len` vagy `sin6_len` értéket; dekódoláskor először ellenőrzi, hogy a hossz elegendő-e a címcsalád és a megfelelő változat lefedéséhez, és csak ezután olvassa ki a mezőket.

### TCP-átvitel és fájlküldés

- A `tcp` funkció bekapcsolása után a `MacDriver` megvalósítja a `TcpDriver` felületet: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` és `tcp_shutdown`.
- A `tcp_connect_with` a `connectx` hívásával az első csomagot már a SYN-csomaggal együtt elküldi; ha a kernel elutasítja, a hiba közvetlenül továbbítódik, és a hagyományos `connect` újrapróbálkozása már nem írja felül az eredeti hibát. Az aszinkronos kapcsolatlétesítés befejezése után a `SO_ERROR` alapján különböztetik meg a sikert az elutasítástól.
- A vektoros küldés és fogadás `readv`-t és `writev`-t használ; legfeljebb 16 `iovec` a veremre kerül, efölött a halomra, és az `IOV_MAX` korlátozza a számukat. A `tcp_send_zc` Darwin alatt nem rendelkezik nullmásolásos útvonallal, és megegyezik a `tcp_send` művelettel.
- A `tcp_recv_managed` kiolvassa a készültségi eseményben kapott bájtszám-útmutatást, szükség esetén `FIONREAD`-del és egy `MSG_PEEK` művelettel újra ellenőrzi, majd az útmutatás alapján a lehető legkisebb megfelelő méretű készletblokkot kölcsönzi; ha az útmutatás alapján még sincs fogadható adat, visszaadja a blokkot, és újra alvó állapotba kerül.
- Ha a `fs` és a `tcp` egyszerre van engedélyezve, a `MacDriver::send_file_fd` megőrzi a nyers leíró belépési pontját, és a belső logikában a közös `send_file_range` vázlatba továbbítja; a `SendFileDriver::send_file_raw` a fájlkéznyeget leíróvá alakítja, majd ugyanazon a belépési ponton halad tovább. Az ellenőrzést, az írhatósági bit visszalépését és a hiba besorolását a hio_reactor végzi; ez a crate egyetlen `sendfile`-hívást hajt végre: a fennmaradó mennyiséget egyben adja át (a `SendFileHost::TRANSFER_MAX` értéke `u64::MAX`). A Darwin az `EAGAIN` vagy jelzáshoz való megszakítás esetén is visszaírja az eddig továbbított bájtok számát, amelyet a vázlatnak e lépés előrehaladási mennyiségeként ad át.
- Zérus hossz esetén a metszés előtt `Ok(0)` kerül visszaadásra: a `sendfile` ezt úgy értelmezi, hogy a fájl végéig kell továbbítani. Nulnál nagyobb hossz esetén, ha az eltolás meghaladja az `off_t` felső határát, `InvalidInput` hiba kerül visszaadásra; a tartományt az `off_t::MAX` értéknél levágják, nem fordul negatív eltolássá. Minden várakozás után újra kiértékeli a célleíró állapotát; a már bezárt kéznyeget a kernel meghívása előtt `EBADF`-del ad vissza.

### UDP-kötegkezelés és ECN

Az `udp` funkció bekapcsolása szükséges.

- A `MacDriver` az `UdpDriver` megvalósítása, amely szinkron konfigurációt (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), aszinkron egyes csomag és tömeges küldés–fogadás (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) valamint nem blokkoló gyorsutakat (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) tartalmaz.
- Az egy tömeg felső határát a tömegkapacitás határozza meg. A `recvmsg_x` és a `sendmsg_x` szimbólumokat a `dlsym(RTLD_DEFAULT, ...)` függvénnyel az adott ciklusszal első használatkor egyszer kiértékeli, és szálhelyi egységben gyorsít; emiatt a tömeges belépési pontok nem olvasnak atomi változókat. Ha a szimbólum hiányzik, vagy `ENOSYS`, `ENOTSUP` vagy `EOPNOTSUPP` hiba kerül visszaadásra, csomagonként `recvmsg`-re és `sendmsg`-re történik visszalépés. A `HIO_MAC_UDP_NO_MSG_X` beállítás debug-kinézet esetén a visszalépési utat kényszeríti; a változót és a szimbólumot a ciklusszal együtt egyszer olvassa el.
- Az `udp_send_connected` és a `try_send_connected` a már csatlakoztatott foglalatoknál elhagyja a célcímet, hogy az XNU ne utasítsa vissza `EISCONN` hibával a kifejezetten megadott címet; az `udp_recv_connected` és a `try_recv_connected` elhagyja a forráscímet, és csak a bájtok számát adja vissza, összhangban a kernel csatlakoztatott állapotú szemantikájával.
- Az `MsghdrX` az XNU `struct msghdr_x` deklarációját követi, a fordításidejű állítások pedig a nyilvános `msghdr` minden mezőeltolását, valamint a teljes struktúra méretét és igazítását ehhez a struktúrához rögzítik.
- A fogadóoldal az `IP_RECVTOS` vagy `IPV6_RECVTCLASS` segítségével olvassa ki a csomagonkénti forgalomosztályt, és annak alsó két bitjét használja ECN-kódpontként; a `set_tos_ecn` rendre az `IP_TOS` és `IPV6_TCLASS` mezőbe ír.
- A csatlakoztatott socketek kötegelt küldése először `getpeername` segítségével kiolvassa a társcímet, és csomagonként összehasonlítja; eltérés esetén `EISCONN` hibát jelez, így elkerüli, hogy a `sendmsg_x` a csatlakoztatott gyorsútvonalon csendben figyelmen kívül hagyja a célcímet.
- A `set_gro` elfogadja a kérést, de nem végez összevonást, a `gso_max_seg` pedig 1-et ad vissza; az `udp_send_gso` minden szegmenst önálló datagramként ad át a kötegelt hívásnak.

### Unix-tartományi socketek

Az `uds` funkció bekapcsolása szükséges.

- A `MacDriver` megvalósítja az `UdsDriver` felületet, és biztosítja az `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` és `uds_shutdown` műveleteket.
- Az útvonalnak nem üres fájlrendszer-útvonalnak kell lennie: az első bájtja NUL-lal kezdődő absztrakt nevek elutasításra kerülnek; a belső NUL, illetve az olyan hossz is hibát okoz, amely mellett az útvonal a záró NUL-lal együtt nem fér el a `sun_path` mezőben; kódoláskor beírja a `sun_len` értéket, amelynek hossza lefedi a címcsaládot, az útvonalat és a záró NUL-t.
- Az `uds_bind` `EADDRINUSE` esetén először datagramos próbakapcsolatot létesít ezzel az útvonallal: csak azokat az elavult bejegyzéseket törli, majd próbálja újra a műveletet, amelyek továbbra is socketfájlok, és amelyek `ECONNREFUSED` hibát adnak vissza; az aktív figyelőket, a hagyományos fájlokat, a könyvtárakat és a szimbolikus linkeket változatlanul hagyja.

### A kéznyegek késleltetett felszabadítása

- A könyvtárfigyelés és a csatlakozásfigyelés kéznyegeit a ciklusos állapot kölcsönzésekor destruktálják; a rést és a leíró átadják a szálhelyi `hio_slab::DeferQueue` késleltetett sorba, amelyet a következő `submit_wait` kör zár be. A leíró addig nyitva marad, amíg az `EV_DELETE` nem fejeződik be, így elkerülhető, hogy egy új figyelés a ugyanazon leíró jeget használja fel újra.
- A `MacSignal`-t a ciklusos állapot kölcsönzésekor destruktálják; a rést és a generációs jelölést a szálhelyi késleltetett sorba tolja, amelyet a következő `submit_wait` kör fejez be: a rés felszabadítása, az `EV_DELETE` végrehajtása, valamint a folyamat szintű arm-számláló csökkentése. A ciklus bezárásakor az adott ciklusban maradt sorbejegyzéseket közvetlenül eldobják, mivel a leállás során már egységesen felszabadították őket.
- Ha a fogadókapu-felszabadítási sor üres, kihagyja a gyenge referenciák lefokozását és a tulajdonosi egyeztetést; az inaktív körök nem viselik ennek a költségét.
- A `MacDirWatch` kizárólag könyvtárszintű szennyes eseményeket termel (`name` üres, nulla heap-foglalás), a hívó fél a `FsBulkDirDriver` együttműködésével újraszkennel; az XNU `EVFILT_VNODE`-je nem adja meg az almunkanevet, ezért a fogantyú nem tárol útvonalat, és nem hordoz snapshot-állapotot. Ha csak a `RENAME`-t előfizetjük, akkor a könyvtár `NOTE_WRITE` eseményére is előfizetünk, így a könyvtárban lévő bejegyzések átnevezése egy üres névvel járó `RenameTo` újraszkennelési jelet generál.
- A csatolási táblázat `getfsstat`-ját és az egyes csatolási pontok `pathconf`-ját teljes egészében az `MacDriver::fs_pool` kezeli; a hálózati csatolások vagy az alvó külső köteteken végrehajtott blokkoló hívások nem akadályozzák meg az eseménykör szálát.
- A csatlakoztatási figyelés a `mount_watch_open`-ben először regisztrálja az `EVFILT_FS`-t, az első `mount_watch_next` csak bázist állít; a következő körökben először törli a `dirty`-t, majd új snapshot-ot készít és differencia-egyesítést végez, csak ha nincs változás, akkor függeszti meg; a snapshot ideje alatt megérkező értesítések a következő kört azonnal felébresztik, nem nyelik le. Ugyanazon fogantyúon futó párhuzamos várakozások beküldési sorrendben számozzák a snapshot-okat, a frissebb snapshot-nál később visszaállított régi snapshot-ot elvetik, így nem csúszik vissza a bázis.
- A könyvtárvárakozás várakozási tokenek szerint regisztrálja a wakert: az első várakozás inline, csak versenyt (race) esetén lazán használja a `GenSlab<Waker>`-t, a lemondás csak a saját regisztrációt távolítja el, az esemény mind az él várakozást felébreszti, a `pending`-et továbbra is egyetlen várakozó veszi át; a csatlakoztatási várakozási slotok várakozói szerint regisztrálnak `WaitSet`-et, a párhuzamos várakozás és lemondás csak a saját regisztrációt távolítja el.
- A `dir_watch_close` és a `mount_watch_close` ellenőrzi a kezelő tulajdonosát; az `MacDriver`-eken átívelő hívás `InvalidInput`-ot ad vissza; a már lefoglalt kezelőt a tulajdonosának futóciklusa szabadítja fel a destrukciókor.

### Fájlműveletek és lemezes szálkészlet

Az `fs` vagy a `watch` funkciót kell engedélyezni; a `watch` könyvtár- és csatolástábla-szkennelése ugyanazt a lemeztárat használja.

- A `MacFile` biztosítja a `raw_fd`, `AsRawFd` és `Debug` műveleteket. A leírót `Rc<OwnedFd>` tárolja, a folyamatban lévő műveletek saját klónt tartanak fenn, így a future visszavonása és a fogópont eldobása után is az utolsó tulajdonos zárja le.
- A `hio_fsblock::FsPool`-t a `MacDriver::fs_pool` igény szerint indítja. A `submit` `FsFuture`-t ad vissza; a `submit_batch` bemeneti sorrendű `Vec<FsFuture<R>>`-t, kimeneti elemei `(FsOutcome, R)` párok. A `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` és `worker_qos` megfigyelésre szolgál.
- Az `FsOp` biztosítja a `nop` és `callback` műveleteket, valamint a `read_at` és `write_at` nem biztonságos konstruktorokat, amelyeknél a hívó félnek kell garantálnia a leíró és a pufferek életben maradását. A future korai eldobásakor a művelet a gyűrűrekesz visszavonási jelzője alapján rövidre záródik; az elhagyott hasznos terhek a rekesz mellé kerülnek, és a mag szála szabadítja fel őket a befejezési események kiürítésekor.
- A mag és a munkaszálak között két 256 rekeszes, egy termelő–egy fogyasztó elvű gyűrű található, és a két index mindegyike külön 128 bájtos gyorsítótársort foglal el; a munkaszál elalvás előtt, a mag szála pedig a csengetés előtt `SeqCst` korlátot hajt végre, hogy ARM64-en a tárolások és betöltések átrendeződése ne okozhassa az ébresztés elvesztését. A munkaszál elkapja a műveletek pánikját, és hibás befejezést tesz közzé, így a gyűrűrekeszek nem vesznek el véglegesen.
- A `MacDriver` a `FsDriver`-t valósítja meg: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, alapértelmezett `file_drop`, valamint `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- A Darwin-en nincs `O_DIRECT`; a `Cap::direct_io` igaz – megnyitásnál az `F_NOCACHE`-sal kikapcsolják a leíró egyesített buffer-gyorsítótárat; az e hint elutasítása megnyitási hibát eredményez. A `no_cache` csak best-effort alapon kapcsolja ki a gyorsítótárat. A szokásos olvasást és írást `pread`-del illetve `pwrite`-vel adják át a munkaszálnak; egyedi hosszuk nem haladja meg az `i32::MAX`-ot. `O_APPEND`-es fogantyún `write`-t használnak, mivel az XNU a `pwrite`-nél eldobja a hozzáfűzési jelentést.
- A `file_sync` `SyncMode::Data` és `SyncMode::Barrier` módja `F_BARRIERFSYNC`-et, a `SyncMode::Full` pedig `F_FULLFSYNC`-et használ; ha a kötet nem támogatja az adott parancsot, `fsync`-re áll vissza. Az `fs_sync_dir` `O_DIRECTORY`-val megnyitja a könyvtárat, majd `F_FULLFSYNC`-et hajt végre.
- A `file_alloc` először az `[off, off + len)` intervallumot `io_align` szerint kifelé kerekíti, majd `F_PREALLOCATE` és `F_PEOFPOSMODE` használatával a célvégig foglal elő; először contiguus elrendezést kér, hiba esetén megszünteti a contiguus követelményt és megpróbálja újra. Ha a kerekítés `i64::MAX`-on túl lenne, az eredeti intervallumot megőrzik a tartományellenőrzés eldönthessen; eredetileg túlrejtett kérést érvénytelen bemenetként adnak vissza – nincs túlcsorgás.
- Az `F_NOCACHE`-mal megnyitott leíró nem az egyesített gyorsítótáron keresztül fut; az olvasási-írású buffereknek és a fájlintervallumoknak `io_align` határokra kell esniük. A buffer oldalt a `hio_buf::AlignedBuf` garantálja; a `file_advise` a `F_RDAHEAD` kapcsolóval soros előolvasást végez, az `Advise::DontNeed` közvetlen visszatéréssel fejeződik be.

### Nem macOS rendszerre történő keresztfordítás

Nem macOS célpontokon nem fordítódik a hajtó-, hálózati- és fájlmódul; a `platform` modul sincs jelen. A crate csak egy üres gyökérmodult őriz meg. A felső réteg munkaterülete így Linuxon, Windowson és más platformokon is platformfüggetlen fordítást és ellenőrzést végezhet.
