# hio_mac

hio įvykdytojo macOS galinė pusė, tiesiogiai įgyvendinta remiantis `kqueue` `kevent64` sąsaja, vieno branduolio vykdomam ciklui teikianti topologijos ir paslaugų kokybės valdymą, tarpųždinių pabudimą, šepetynų pasirengimo talpyklą, TCP, UDP, Unix srities šepetynus bei pagal poreikį įsakomą failų rinkinį.

macOS neturi `eventfd`, negali ir asinchroniškai pateikti šepetynams. `hio_mac` ciklą veža vienu `kqueue` deskriptoriumi; pateikimas, surenkimas ir pabudimas susijungia į vieną kelią; paprasti failai negali būti varomi per `kqueue`, juos patenkina pagal poreikį įsakoma failų rinkinio gija.

## Pagrindinės savybės

- Vienas deskriptoriaus įvykio ciklas: pateikimas, derlius ir pabudimas bendro naudojimo `kqueue`; pakeitimai į branduolį perduodami po 128 ir skaitoma `EV_ERROR` ataskaita, įvykio partijos riba taip pat 128.
- Kraštinis pasirengimas: pirmuoju perėmimu laikinai saugoma `EVFILT_READ` ir `EVFILT_WRITE` (`EV_CLEAR`), kitą `submit_wait` ratą registruojama partiniu pateikimu; stabilioje būsenoje duomenų perdavimas ir priėmimas nebesuteikia pakeitimų; rankena supakuoja bendrojo variklio `hio_reactor::Sock`, tiesiogiai sujungta su `Rc<SockReady>` vieno branduolio talpykla, karštas kelias be užraktų. Sėkmingai pateikus pagal suvartotą priešgalį tiesiogiai rašoma `set_registered(true)`, nebedekoduojama `udata` ir neišdomoma lentelė, porinių filtrų žymėjimo kaina nepriklauso nuo pakeitimo ilgio; suvartotas priešgalis stumiamas `change_head` žymekliu, uodega nebeperkeliama. Priešgaliui nutraukus porą viduryje, ta pora lieka laukianti ir atimamas tik suvartotas skaičius; šepetyną atleidžiant jo pakeitimams žymima kapinė žyma ir pašalinamas atitinkamas laukiantis elementas, uodega suspaudžiama kartą kitam pateikimui, nebeperkainant kitų indeksų kiekvienam šepetynui.
- Particinis vėlavoto atleidimas: deskriptorui esant paimtam į paskolą ciklui uždarant, atleidimo elementai gružiuojami pagal priklausomą ciklą; kiekviename rate imama tik šio ciklo grupė, kitų ciklų laukiantieji atleidimo elementai nedalyvauja skenavime, išnykusio ciklo grupė iki branduolio užbaigimo atleidžiama šios gijos ateiše.
- Bazinio puslapio ir išlyginimo adaptavimas: `getattrlistbulk` partinis buferis suapvalinamas aukštyn pagal `hio_buf::page_byte()`; `F_PREALLOCATE` intervalas suapvalinamas išorėn pagal `hio_buf::io_align()` (bazinis puslapis ne mažesnis kaip 4 KiB), o 4 KiB nebesilaikoma Apple Silicon puslapio dydžiu.
- Tarpmenčių pabudimas: `MacWake` laiko bendrą budrumo ženkliuką ir registruotą `EVFILT_USER`; kai tikslinis ciklas veikia, keičiamas tik ženkliukas, o tikslinis ciklas miegant ar artėjant miegui – naudojamas `NOTE_TRIGGER`, kad patektų į branduolį.
- Paslaugų kokybės išdėstymas: `MacTopo` iš `hw.perflevel*` išskaido našumo ir efektyvumo branduolius, išdėstydama nustato `pthread` paslaugų kokybės klasę ir pridėmia Mach talpyklos afiniteto patarimą; įvykdymo ciklas ima `QOS_CLASS_USER_INTERACTIVE`, blokavimo darbo gija per `background_worker_init` gali imti `QOS_CLASS_UTILITY`, branduolio atmetus lieka tik paveldėta klasė; disko rinkinio darbininko klasę `hio_fsblock` nustato pats.
- Nebūtinas disko rinkinys: `hio_fsblock::FsPool` įsijungia atlikus pirmą failo operaciją, darbo gija `QOS_CLASS_USER_INITIATED` rezduoja našumo branduolyje, vengdama sinchroninio smūgio mokėti tarpklasterių pabudimo vėlavimą; branduolys ir darbo gija bendrauja per du 128 baitų išlygintus vieno gamintojo vieno vartotojo žiedus, žiedo lankas ribotas vienai talpyklos eilutei (`FsOp` ≤ 48 baitai, `SubJob` ir `DoneJob` ≤ 64 baitai), laisvos `OpenPath` ir `IovSet` dėžutės grąžinamos į rinkinį pakartotiniam naudojimui.
- Sinchroninis naikinimas: `MacFile` ir `MacSock` `Drop` per numatytus `file_drop` / `sock_drop` tiesiogiai išlaisvina deskriptorius ir pasirengimo registravimą perkviečiančiame gaidinyje, nealokuoja užduočių ir nepriklauso nuo ciklo veikimo.
- Nepriklausomų savybių skirstymas: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` valdomi atskirais vartais, o atitinkamos primityviosios operacijos įtraukiamos pagal poreikį.

## Savybių vartai

- Numatytosios tuščios savybės: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (kartu įjungiami `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, bendras `hio_reactor` paruoštumo sąrašas
- `tcp` (kartu įjungiami `net`, `hio_posix/tcp`, `hio_reactor/tcp`): `TcpDriver` realizacija, ryšio užmezgimas per `connectx`, vektorinis siuntimas ir priėmimas, prieglobiu valdomas paketų priėmimas pagal `kevent64_s::data` pateiktus požymius
- `idle` (kartu įjungiami `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll` – privati vienkartinė `kqueue` apklausos priemonė, skirta partiniam stebėjimui, kai sistema neaktyvi
- `udp` (kartu įjungiami `net`, `hio_posix/udp`, `hio_reactor/udp`): `UdpDriver` realizacija, partinis siuntimas ir priėmimas, ECN siuntimas ir priėmimas, jungiamojo soketo paskirties patikra
- `uds` (kartu įjungiami `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (atomarinis kelių deskriptorių perdavimas per `SCM_RIGHTS`)
- `fs` (kartu įjungiami `hio_fsblock`, `hio_posix/fs`): `MacFile`, `hio_fsblock` `FsOp`/`FsPool`, visas asinchroninių failų operacijų rinkinys, `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (kartu įjungiami `hio_posix/fs`, `hio_fsblock` ir `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/vamzdeliai) ir `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); katalogų ir montavimo lentelių nuskaitymas atliekamas disko pūke
- `shm` (kartu įjungiamas `hio_posix/shm`): `ShmDriver` ir `MacShm` (`shm_open` + `mmap`)
- `proc` (kartu įjungiamas `hio_posix/proc`): `ProcSpawnDriver` (`posix_spawnp` baltojo sąrašo paveldėjimas, `Suspend`/`Resume`/`Kill`)
- `tty` (kartu įjungiamas `hio_posix/tty`): `TtyDriver` ir `MacRawGuard`
- `signal` (kartu įjungiamas `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` ir `MacSignal` (`EVFILT_SIGNAL`)

Kai kartu įjungti `fs` ir `tcp`, `MacDriver` papildomai įgyvendina `SendFileHost` ir `SendFileDriver`, per Darwin `sendfile` failo intervalus siunčia į soketus.

## Failų išdėstymas

- `src/lib.rs`: modulio organizacija, savybių vartai ir crate šaknies viešos eksportai.
- `src/tune.rs`: nuo platformos nepriklausomas grynasis išvedimas: paslaugų kokybės klasių atvaizdavimas, laukimo laiko trūkumo suapvalinimas pagal žingsnį, `io_align` intervalo suapvalinimas ir atradimo atgalinis kryžtis, gali būti testuojamas vienetiniu būdu ne Darwin šeimininke.
- `src/topo.rs`: `MacTopo` topologijos skaidymas ir paslaugų kokybės išdėstymas, pagrindinio puslapio ir žemo energijos atradimas, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: bendras budrumo ženkliukas ir `EVFILT_USER` pabudimo įgyvendinimas `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` ir `kevent64` įvykių ciklas, bendra paruoštumo būsena `ReactorInner`; laikinas sąrašas naudoja `change_head` žymeklį ir tombstone žymas, panaikindamas atskirų soketų perkėlimą, `compact_dead_change` per kitą pateikimą suspaudžia vienu metu, išleidimas ir rašymo interesų pokyčiai patenka į `hio_slab::DeferQueue`, pagalbinė ištuštinimo registracija pakartotinai naudoja `hio_posix::aux`.
- `src/watch.rs`: `WatchDriver` implementacija katalogų, procesų užbaigimo ir tiesioginių deskriptorių stebėjimui; langelių lentelė pakartotinai naudoja `hio_slab::GenSlab`, stebėjimo žetonuose išlaikomas aukščio bito watch žymuo, uždaromi rankenėlės patenka į `DeferQueue` delso eilę.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` įgyvendinimas, bei `NetDriver` / `NetStdDriver` persiuntimas bendrajam varikliui.
- `src/tcp.rs`: `TcpDriver` perdavimas, `connectx` ryšio kūrimas, `SendFileHost` implementacija (vienas `sendfile`, riba – `u64::MAX`) ir `StreamVecHost` `writev` scatter siuntimas.
- `src/udp.rs`: `UdpDriver` persiuntimas ir `UdpBatchHost` `recvmsg_x`/`sendmsg_x` partinio apdorojimo bei paketo po paketo atgalinis kryžtis.
- `src/uds.rs`: `UdsDriver` persiuntimas; Unix srities adresai, prisiungimas ir pasenusių kelių atleidimas teikiami bendrojo variklio ir `hio_posix::uds`.
- `src/fs.rs`: nepermatoma `MacFile` rankena, `FsBlockHost` prisiungimas, `FsDriver` ir `SendFileDriver` persiuntimas; `file_alloc` prieš perduodant disko rinkiniui intervalą suapvalina pagal `io_align`, disko rinkinys ir bendros failo operacijos gaunamos iš `hio_fsblock`, POSIX failo pagalba iš `hio_posix`.
- `src/fs_bulk.rs`: `FsBulkDirDriver` `getattrlistbulk` partinis skenavimas ir tomų informacijos skaitymas; partinė talpykla suapvalinama aukštyn pagal pagrindinį puslapį.
- `src/fs_ext.rs`: `FsExtDriver` scatter skaitymas ir rašymas, intervalų blokavimas, nuorodos ir laiko žymos.
- `src/net_ext.rs`: `NetExtDriver` soketų derinimas, nesuvartojantis žvilgsnis ir scatter duomenų paketai.
- `src/uds_pass.rs`: `SCM_RIGHTS` kelių rankenėlių perdavimas ir `MAX_PASS_FD`.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` montavimo lentelės momentinis vaizdas ir skirtumų sujungimas (pakartotinai naudojamas `hio_trait::diff_mount_li`, nei likusios, nei bendros talpos pokyčiai nelaikomi pakartotiniu montavimu); rankenėlių langeliai pakartotinai naudoja `hio_slab::GenSlab`, bloko dydis, bendra talpa ir laisva talpa tiesiogiai paimami iš `statfs`; filtruotas registruojamas prieš pirmąjį momentinį vaizdą, momentinis vaizdas ir `pathconf` vykdomi disko baseine.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` ir `tcp.rs` apima laikinų komitų, paruoštumo lentelės, platformos aptikimo, signalų patvirtinimo, atidėto atleidimo ir uždaromų rankenų tikslų analizavimą; tokiu integruotų testų kaip `tests/net_ready.rs` yra katalogo `tests/` šaknyje.
- `examples/wake_cancel.rs`: tarpmenčių pabudimas, pagalbinis ištuvinimas, pakopinis pateikimas ir laisvės atkūrimo demonstracija.

## Naudojimas ir sąsajos

Toliau pateiktas pilnas veikiantis pavyzdys atitinka [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! ! Vienam macOS įvykdymo cikliui tarpųždinių pabudimas, pagalbinis ištuštinimas ir laikinai saugomas pateikimas.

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

  /// Demonstravimo leidžiama siuntėjo veikimo trukmė.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervalas tarp dviejų siuntėjo pabudimų.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Trumpas laukimo viršutinė riba demonstravimui baigti.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Elementų skaičius, kuriuos gamintojas įdeda kiekvieną pabudimą.
  const ITEM_CNT: usize = 3;

  /// Pagalbiniai šaltiniai, kuriuos ciklas ištuština prieš kiekvieną laukimą ir po jo.
  struct DrainHook {
    /// Elementų skaičius, kuriuos gamintojas jau įdėjo, bet ciklas dar neatleido.
    pending: Arc<AtomicUsize>,
    /// Elementų skaičius, kurį šis pakabas ciklo gyvavimo ciklo metu atleidžia.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Paleisti demonstravimą.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS negali fiksinti gijos id, išdėstydama prašo pasirinkto branduolio paslaugų kokybės klasę,
    // ir prie jos prideda Mach talpyklos afiniteto patarimą.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Ciklas laiko tik silpną nuorodą, šaltinis pats valdo savo gyvavimo ciklą.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Paprasta OS gija nelaiko ciklo, todėl tik padidina pabudimo skaitiklį,
    // ir įdeda darbą į pagalbinį ištuštinimą.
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
    // Pabudimui, atvykstančiam prieš ciklui atstatant laisvę, kitas ratas taps neblokinis skenavimas
    // be branduolio įvykių, todėl siuntėjas tęsia pabudimus, kol tikrai surenka pabudimo įvykį.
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

    // Būtinis įgyvendinimas nesaugo jokių branduolio pakeitimų, todėl išplaunimas nepateikia nieko.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Ribotas laukimas, net nespalikus baigiamui, grąžina po laiko matiklio baigimo.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Laisvo atleidimas atleidžia buvusio smūgio likusią talpyklą.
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

### Pagrindinis variklis ir tarpmenčių pabudimas

- `MacPlatform` įgyvendina `Platform`, `probe_topo` grąžina `MacTopo`, `new_driver` sukuria prie dabartinės gijos prisiungintą `Rc<MacDriver>` ir tarpųždinį perduodamą `MacWake`, ir geriausiai galimomis sąlygomis nustato dabartinę giją į `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` ekvališkai naudojamas; `new_with_tick` tiesiogiai priima laukimo žingsnį.
- `MacDriver` įgyvendina `IoDriver`, teikia `flush_submit`, `submit_wait`, `reclaim_idle` ir `local_wake`. `submit_wait(None)` laukia, kol bus baigta, pabudinta ar gautas signalas, `Some(d)` apriboja laukimo trukmę; įrengus žingsnį, nulinis laukimas suapvalinamas aukštyn į tą žingsnį, nereikštinus žingsnio arba nulinis laukimas išlaiko originalią trukmę, viršijant `i32::MAX` sekundžių laukimo laiko trūkus truncuojamas.
- `MacDriver` turi ir `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` bei `register_aux_drain`. Įjungus `net` teikiami `ready_live_cnt`, `ready_seg_cnt`; įjungus `fs` teikiami `fs_pool_started` ir `fs_pool`.
- `AuxDrain::drain` grąžina šio raundo apdorotų įrašų skaičių. `submit_wait` prieš miegą ir po grąžinimo po vieną kartą ištuvinima registratus šaltinius, todėl branduolinės gredelės įtraukti įrašai nelaukia laiko matuoklio, o kitų gredelės įtraukti įrašai atvyksta kartu su pabudimu.
- `MacWake` įgyvendina `RemoteWake`, `wake` gali būti kviečiama bet kurioje gredelėje. Uždarius ženkliuką, kvietimas tampa tuščiu veiksmu; kai tikslinis ciklas veikia, nustatomas tik bendras ženkliukas, o tikslinis ciklas būna laisvas – tik tada paleidžiamas `EVFILT_USER`.

### Topologijos aptikimas ir laikrodis

- `MacTopo` įgyvendina `Topology`, skaito `hw.nperflevels` bei `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, lygio nulį žymi kaip našumo branduolį, likusius – kaip efektyvumo branduolius; kai to medžio nėra, grįžtama prie `hw.logicalcpu`, `hw.ncpu` ir `hw.physicalcpu`.
- `pin_current` pagal branduolio tipą nustato `QOS_CLASS_USER_INTERACTIVE` arba `QOS_CLASS_UTILITY` ir per `thread_affinity_policy` užrašo talpyklos afiniteto ženkliuką; `pin_verify` perskaito afiniteto politiką, kai branduolys nepalaiko užklausos, panaudojama šios gredelės QoS pasiūlymas.
- `probe_page_byte` pirmiausia skaito `hw.pagesize`, nepavykus grįžta prie `hio_buf::page_byte()`, toliau grįžta prie 4 KiB; `probe_low_power` skaito tik `HIO_LOW_POWER`, jei jo nėra arba yra `0`, tada `false`, dėl atradimo nepalankumo nesižadinama aktyvių ciklų.
- `profile_env` pagrindinį puslapį, žemą energiją ir išankstinę konfigūraciją sujungia į `ProfileEnv`; macOS neturi NUMA ir cgroup, abu elementai lieka išjungti.
- `background_worker_init` gali būti tiesiogiai perduotas į `hio_exec::BlockingCfg::with_worker_init`; `MacDriver` kūrimui ta pati pirminė funkcija dabartinę giją nustato į sąveikos klasę. Abu naudoja `pthread_set_qos_class_np` nustatyti dabartinę giją, nepavykus lieka tik paveldėta klasė.
- `MacClock` įgyvendina `Clock`, `now_ns` ir `mono_now_ns` abu skaito `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Šis laikrodis teikiamas commpage, bandymas neprasideda sistemos kvietimo ir procesio gyvavimo metu išlieka monotoniškas.
- `platform` modulis egzistuoja tik macOS statymuose, `IS_NATIVE` visada tikra.

### Aparatinės įrangos adaptaciniai režimai

- Puslapio dydis nustatomas pagal `hw.pagesize`, `io_align` imamas `max(4 KiB, page_byte)`; Apple Silicon 16 KiB puslapis taip pat apriboja tiek tiesioginių I/O talpyklas, tiek išankstinio rezervavimo interalus.
- Įvykdymo ciklas numatytai išlaiko kreipties tikslų laukimą; kai `new_with_tick` perduodamas ne nulinis žingsnis, ribotas laukimo laiko trūkus suapvalinamas aukštyn į tą žingsnį, nulis laukimo laiko trūkumo vis tiek atlieka tik vieną neblokinį skenavimą.
- P/E branduoliai nustatomi pagal `hw.perflevel*`, trūksta visi grįžta prie našumo branduolių; įvykdymo ciklas ima sąveikos klasę, blokavimo gijos gali įrengti įrankių klasę, nustatymas gali saugiai nepavykti veikiant, jau branduoliui prisiungtos gijos išlaiko savo branduolio klasę.
- Žema energija deklaruoja paleidėjas per `HIO_LOW_POWER` (ne tuščia ir ne `0` reiškia įjungta); nustatius, įvykdytojas privalo `Interrupt` ir išjungia NAPI, macOS galinė pusė pats nežada baterijos būsenos.

### Bendri skelto ir buferiai

Būtina įjungti `net` savybę.

- `UnboundSock` apgaubia dar nepriklausančio jokiam ciklui deskriptorą, įgyvendina `AsRawFd` ir `AsFd`, galima peržiūrėti protokolo šeimą ir tipą per `domain`, `sock_type`, ir perkelti pagal vertę tarp gredelės.
- `MacSock` yra ciklo priimtas skeltas, teikiantis `raw_fd`, `domain`, `sock_type` ir `AsRawFd`. Šis tipas negali būti perkeliamas tarp gredelės, destruktoriui grąžinama paruoštumo vieta.
- `MacBufPool` ir `MacManagedBuf` yra atitinkamai `hio_buf::ManagedBufPool` ir `ManagedBuf` tipų aliasai, bendrai naudojami su ta pačia implementacija kaip ir kiti galiniai mechanizmai. Poveikis suteikia `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` ir `mapped_byte_cnt`; buferis suteikia `len`, `cap`, `is_empty`, `class`, `as_slice` ir implementuoja `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` bei `SetLen`.
- `MacDriver` implementuoja `NetDriver` ir suteikia `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` bei numatytąjį `sock_drop`. Naujai sukurti deskriptoriai vienodai nustatomi neblokuojamu, su `FD_CLOEXEC` ir `SO_NOSIGPIPE` žymėmis, o pagal `SockCfg` taikomas adreso pakartotinis naudojimas, `TCP_NODELAY`, siuntimo ir priėmimo buferiai bei `IPV6_V6ONLY`. Taip pat yra `suspend_sock` ir `resume_sock`: prastovos metu tik išimamas pagrindinio ciklo filtras, o rankena ir paruošta vieta išlieka; atnaujinant jungtį ji prijungiama vietoje, be pakartotinio priėmimo ir paruoštos būsenos priskyrimo.
- Adreso kodavimas užrašomas į `sin_len` arba `sin6_len`; dekoduojant pirmiausia patikrinama, kad ilgis pakanka dengti adreso šeimą ir atitinkamą variantą, tada skaitomi laukai.

### TCP perdavimas ir failų siuntimas

- Įjungus `tcp` savybę, `MacDriver` įgyvendina `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ir `tcp_shutdown`.
- `tcp_connect_with` iškviečia `connectx`, kad pirmasis pakelis būtų išsiųstas kartu su SYN; branduoliui atmetus, klaida iškart perduodama aukščiau, nebandant pakartoti per įprastą `connect` ir neužrašant pradinės priežasties. Asinchroniškai užmezgus jungtį, sėkmė ir atmetimas atskiriami pagal `SO_ERROR`.
- Vektorių siuntimas ir priėmimas naudoja `readv` ir `writev`; iki 16 `iovec` laikomi stekelyje, viršijant – perkeliama ant kaupos ir ribojama `IOV_MAX`. `tcp_send_zc` „Darwin" neturi nulio kopijavimo kelio, tas pats kaip `tcp_send`.
- `tcp_recv_managed` skaito paruoštumo įvykio nešamą baitų pasiūlymą, esant poreikiui patikrina `FIONREAD` ir vieną `MSG_PEEK`, tada pagal pasiūlymą skolinasi mažiausios talpos baseino bloką; kai pasiūlymas netikslus, baseino blokas grąžinamas ir vėl miegama.
- Kartu įjungus `fs` ir `tcp`, `MacDriver::send_file_fd` išlaiko tiesioginio deskriptoriaus prieigą, viduje perduodama į bendrą `send_file_range` skeletą; `SendFileDriver::send_file_raw`, išskaidęs failo rankeną į deskriptorių, naudoja tą pačią prieigą. Patikrinimai, rašymo leidimo atidėjimas ir klaidų klasifikavimas atliekami hio_reactor; šiame crate `sendfile` vykdoma tik kartą: vienu kartu perduodamas likęs kiekis (`SendFileHost::TRANSFER_MAX` yra `u64::MAX`), Darwin gavus `EAGAIN` arba nutraukus dėl signalo taip pat grąžina jau perduotų baitų skaičių, kuris perduodamas skeletui kaip šio žingsnio pažanga.
- Nulinis ilgis prieš ribojimą grąžina `Ok(0)`: `sendfile` tai interpretuotų kaip siuntimą iki failo pabaigos. Kai ilgis didesnis nei nulis, poslinkis, viršijantis `off_t` ribą, sukelia `InvalidInput`, intervalas nukerpamas ties `off_t::MAX` ir negali apsisukti į neigiamą poslinkį; po kiekvieno laukimo tikslinis deskriptorius iš naujo skaičiuojamas, o uždaryta rankena, dar prieš iškviečiant branduolį, grąžina `EBADF`.

### UDP partijų apdorojimas ir ECN

Būtina įjungti `udp` savybę.

- `MacDriver` įgyvendina `UdpDriver` ir apima sinchroninę konfigūraciją (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asinchroninį vieno paketo ir partijų siuntimą bei priėmimą (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ir neblokuojamą greitąjį kelią (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Vienos partijos viršutinė riba nustatoma pagal partijos talpą. `recvmsg_x` ir `sendmsg_x` per `dlsym(RTLD_DEFAULT, ...)` sprendžiami vieną kartą pirmą kartą panaudojant atitinkamame ciklo gije ir talpinami gijo vietiniame vienete, todėl partijos įėjimo taškai neskaito atominio kintamojo. Kai simbolis trūksta arba grąžinamas `ENOSYS`, `ENOTSUP` ar `EOPNOTSUPP`, kiekvienas paketas apdorojamas atskirai, pereinant prie `recvmsg` ir `sendmsg`. Derinimo surinkime nustatymas `HIO_MAC_UDP_NO_MSG_X` priverčia eiti per atsarginį kelią; kintamasis ir simbolis perskaitomi kartu vieną kartą atitinkamame ciklo gijoje.
- `udp_send_connected` ir `try_send_connected` prijungte sokete praleidžia tikslo adresą, kad XNU neatmestų aiškiai nurodyto adreso dėl `EISCONN`; `udp_recv_connected` ir `try_recv_connected` praleidžia šaltinio adresą ir grąžina tik baitų skaičių, atitinkamai branduolio prijungto jungties semantiką.
- `MsghdrX` deklaruojama pagal XNU `struct msghdr_x`, kompiliacijos laikais teiginiai užfiksuojant kiekvieno viešo `msghdr` lauko poslinkį bei bendrą dydį ir suderinimą į tą struktūrą.
- Priėmimo pusė per `IP_RECVTOS` arba `IPV6_RECVTCLASS` skaito kiekvieno paketo srauto klasę, paima žemiausius du bitus kaip ECN kodą; `set_tos_ecn` atskirai užrašo `IP_TOS` ir `IPV6_TCLASS`.
- Sujungto skelto partijų siuntimas pirmiausia per `getpeername` perskaito kito galo ir lygina paketais; nesutapant pranešama `EISCONN`, kad išvengtume `sendmsg_x` sujungto greito keliu tyliai ignoruotų paskirties adresų.
- `set_gro` priima užklausą, bet nevykdo sujungimo, `gso_max_seg` grąžina 1; `udp_send_gso` kiekvieną segmentą perduoda kaip nepriklausomą datagramą partijos kvietimui.

### „Unix" srities skelto

Būtina įjungti `uds` savybę.

- `MacDriver` įgyvendina `UdsDriver`, teikdamas `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ir `uds_shutdown`.
- Kelias turi būti netuščias failų sistemos kelias: abstraktus pavadinimas, kurio pirmas baitas NUL, atmetamas, vidutinis NUL ir kelias, kartu su galiniu NUL, neįtilpstantis į `sun_path` ilgį, taip pat klaida; koduojant užrašomas `sun_len`, ilgis dengia adreso šeimą, kelią ir galinį NUL.
- `uds_bind` susidūrus su `EADDRINUSE` pirmiausia datagramos žondeliu bando prisijungti prie to kelio: tik pasenusi įrašai, kurie vis dar yra skelto failas ir grąžina `ECONNREFUSED`, yra pašalinami ir bandomi iš naujo, aktyvūs klausytojai, įprasti failai, katalogai ir simbolinės nuorodos lieka nepakitę.

### Rankenų pavėluotas atlaisvinimas

- Katalogo stebėjimo ir montavimo stebėjimo rankenos, kai ciklo būsena pasiskolinta, destrukcijos metu perduoda lizdą ir deskriptorių gijo vietiniam `hio_slab::DeferQueue` pavėluotam eiliui; kitas `submit_wait` ciklas juos uždaro. Deskriptorius išlieka atidarytas iki `EV_DELETE` užbaigimo, kad ištrinus naują stebėtoją, vėl naudojantį tą patį deskriptoriaus simbolį, nebūtų atliktas šalinimas.
- `MacSignal`, kai ciklo būsena pasiskolinta, destrukcijos metu į gijo vietinį pavėluotą eilį deda lizdą ir kartos žymą, o kitas `submit_wait` ciklas užbaigia lizdo atlaisvinimą, `EV_DELETE` ir proceso lygmens arm skaitiklio sumažinimą; ciklui uždarius, šio ciklo likutiniai eilės įrašai tiesiog atmetami, nes išjungimas jau vieningai atlaisvino visus išteklius.
- Šepetynų atleidimo eilčiai tuščiai peršokama silpno nuorodo degradacija ir savininko palyginimas, laisvi ratai nebeapmoka šios dalies kainos.
- `MacDirWatch` generuoja tik katalogo lygio nešvarių įvykių (`name` tuščias, nulis krūvos paskirstymų), kviečiantysis kodas kartu su `FsBulkDirDriver` atlieka pakartotinį skenavimą; XNU `EVFILT_VNODE` nepateikia subfailų pavadinimų, todėl rankena nesaugo kelio ir neperduoda momentinės nuotraukos būsenos. Užsakant tik `RENAME`, kartu užsakomas ir katalogo `NOTE_WRITE`, todėl pakitus katalogo įrašo pavadinimui generuojamas tuščio pavadinimo `RenameTo` pakartotinio skenavimo pranešimas.
- Įmontavimo lentelės `getfsstat` ir kiekvieno įmontavimo taško `pathconf` visiškai perduodami `MacDriver::fs_pool`, todėl blokuojantys skambučiai, esant tinklo įmontavimams ar miego režimo išoriniams tūrimams, neužblokuoja įvykių ciklo gijos.
- Mount stebėjimas `mount_watch_open` funkcijoje pirmiausia užregistruoja `EVFILT_FS`, o pirmas `mount_watch_next` iškvietimas tik nustato bazinę liniją; kiekviename tolesniame cikle pirmiausia išvalomas `dirty`, tada gaunama nauja momentinė nuotrauka ir sujungiami skirtumai, o jei pokyčių nėra, operacija sustabdoma. Per momentinės nuotraukos laikotarpį gauti pranešimai kitą ciklą sužadina iškart, o ne prarandami. Ties ta pačia rankena vykdomi lygiagretūs laukimai susiejami su momentinės nuotraukos numeriais pagal pateikimo tvarką; senos momentinės nuotraukos, atkurtos atnaujinus momentinę nuotrauką, atmetamos ir bazinė linija neatstatoma atgal.
- Katalogo laukimai pagal laukimo žetoną registruoja wakerius: pirmas laukimas atliekamas tiesiogiai, o kilus konkurencijai tingiai pasitelkiamas `GenSlab<Waker>`; atšaukiant pašalinamas tik savas registravimas, o įvykis sužadina visus išlikusius laukimus, tačiau `pending` vis tiek pasiima tik vienas laukiantysis; mount laukimo lizdai pagal laukiantįjį registruoja `WaitSet`, o atšaukiant lygiagretų laukimą pašalinamas tik savas registravimas.
- `dir_watch_close` ir `mount_watch_close` patikrina rankenos savininką; skambučiai tarp skirtingų `MacDriver` grąžina `InvalidInput`; panaudota rankena vis tiek atleidžiama jos savininko ciklo destrukcijos metu.

### Failų veiksmai ir disko baseinas

Reikia įjungti `fs` arba `watch` savybę; `watch` katalogų ir įmontavimo lentelės skenavimui naudojamas tas pats disko baseinas.

- `MacFile` teikia `raw_fd`, `AsRawFd` ir `Debug`. Deskriptoras saugomas kaip `Rc<OwnedFd>`, vykstanti operacija laiko savo kopiją, atšaukus ateitį ir atmetus ženkliuką, paskutinis laikytojas vis tiek uždaro.
- `hio_fsblock::FsPool` įsijungiamas pagal poreikį per `MacDriver::fs_pool`. `submit` grąžina `FsFuture`, `submit_batch` grąžina pagal įvesties tvarką išdėstytą `Vec<FsFuture<R>>`, jų išeitis visos `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ir `worker_qos` naudojami stebėjimui.
- `FsOp` teikia `nop`, `callback`, bei reikalaujančius kviečiojo užtikrinti deskriptoriaus ir buferio gyvumą nesaugius konstruktoriai `read_at`, `write_at`. Kai ateitis iš anksto atmesta, žiedo vietos atšaukimo ženkliukas trumpina, atmetama našta paliekama vietoje, o branduolinė grelė ištuvinant baigties įvykius ją paleidžia.
- Tarp branduolio ir darbinės gredelės – du 256 vietų vieno gamintojo vieno vartotojo žiedai, du indeksai užima po vieną 128 baitų talpyklos eilutę; darbinė grelė prieš miegą ir branduolinė grelė prieš durvėlę vykdo `SeqCst` barjerą, kad išvengtume ARM64 krovimo ir užrašymo pertvarkymo, kuris prarastų pabudimą. Darbinė grelė fiksuoja operacijos panikos ir paskelbia klaidingą baigtį, kad žiedo vieta nebūtų prarasta amžinai.
- `MacDriver` įgyvendina `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, numatytojo `file_drop`, bei `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin neturi `O_DIRECT`, `Cap::direct_io` yra tiesa, atidarant per `F_NOCACHE` išjungiamas to deskriptoriaus vieningo talpyklo cache, atmetus šį patarimą atidarymas nepavyks; `no_cache` tik geriausiai galimomis sąlygomis išjungia talpyklą. Paprastas skaitymas ir rašymas atskirai perduodami darbininko gijoms per `pread` ir `pwrite`, vienkartinis ilgis neviršija `i32::MAX`; rankenos su `O_APPEND` naudoja `write`, nes XNU `pwrite` numeta prieaugies semantiką.
- `file_sync` `SyncMode::Data` ir `SyncMode::Barrier` eina per `F_BARRIERFSYNC`, `SyncMode::Full` per `F_FULLFSYNC`; kai tomė nepalaiko atitinkamos komandos, grįžtama prie `fsync`. `fs_sync_dir` atidaro katalogą su `O_DIRECTORY` ir vykdo `F_FULLFSYNC`.
- `file_alloc` pirmiausia `[off, off + len)` suapvalina išorine kryptimi pagal `io_align`, tada per `F_PREALLOCATE` ir `F_PEOFPOSMODE` rezervuoja iki tikslinio pabaigos, pirmiausia reikalauja tęsinybės, nepavykus atsisako tęsinybės ir bando dar kartą; suapvalinimas, viršijančias `i64::MAX`, išlaiko originalų interalą, paliekant raiškoos patikrai, nuo pat pradžių ribą viršijantis prašymas grąžina neteisingą įvestį, neapsisuka.
- Per `F_NOCACHE` atidarytas deskriptorius neeina per vieningą talpyklą, skaitymo ir rašymo talpyklos bei failo interalai turėtų kristi ant `io_align` ribų; talpyklos pusė užtikrinama `hio_buf::AlignedBuf`, `file_advise` naudoja `F_RDAHEAD` perjungimą sekliniam išankstiniam skaitymui, `Advise::DontNeed` tiesiog grąžina.

### Ne macOS kryžmenis statymas

Nemačiant macOS tikslo, negaunami vairavimo, tinklo ir failų moduliai, `platform` modulis taip pat neegzistuoja, crate išlieka tuščias šakninis modulis. Aukštesnė darbynė gali Linux, Windows ir kt. aplinkose baigti tarpplatforminį kompiliavimą ir patikra.
