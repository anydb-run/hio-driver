# hio_mac

macOS pozadina hio runtimea, implementirana izravno na temelju `kevent64` interfejsa `kqueue`, osigurava jednolezgrinoj izvođačkoj petlji upravljanje topologijom i razinom usluge, buđenje između niti, keš spremnosti soketa, TCP, UDP, Unix domenske sokete te po potrebi pokretani datotečni bazen.

macOS nema `eventfd`, niti podržava asinkrono slanje na sokete. `hio_mac` koristi jedan `kqueue` opisu za pokretanje petlje – slanje, berba i buđenje konvergiraju u istu stazu; uobičajene datoteke `kqueue` ne može pokretati, pa se prepustaju niti datotečnog bazena koja se pokreće po potrebi.

## Ključne značajke

- Ciklus jednog deskriptora događaja: slanje, žetva i buđenje dijele isti `kqueue`; promjene se po 128 šalju jezgri i čita se povratna `EV_ERROR` potvrda, a gornja granica partije događaja također iznosi 128
- Krajnji okidač spremnosti: pri prvom usvajanju privremeno se zabilježe `EVFILT_READ` i `EVFILT_WRITE` (`EV_CLEAR`), a prva sljedeća `submit_wait` skupno registrira upise; u stacionarnom stanju primanje i slanje više ne šalju promjene. Omotaška ručke dijeli s dijelom inžinija `hio_reactor::Sock`, izravno se povezuje s kešom `Rc<SockReady>` jedne jezgre, vrući put je bez zaključavanja. Nakon uspješnog slanja na potrošeni prefiks izravno se upiše `set_registered(true)`, bez dekodiranja `udata` ili traženja u tablicama; trošak oznake uparene filtere nezavisno je od duljine promjene. Potrošeni prefiks pomakne se kursorom `change_head` bez premještavanja repa. Ako se prefiks prekine u sredini upare, ta upara ostaje u čekanju i samo se oduzme potrošeni broj; oslobađanje soketa samo označi njegove promjene grobnicom i ukloni odgovarajući čekaći članak, rep se jednom sabije pri idućem slanju, bez ponovnog poredka ostalih indeksa za svaki socket.
- Područno odgođeno oslobađanje: kada se zatvori petlja koja ima pozajmljeni opisu, stavke za oslobađanje grupiraju se i redaju prema pripadajućoj petlji; svaki prolaz uzima samo skupove vlastite petlje, stavke za oslobađanje drugih petlja ne sudjeluju u pretrazi, a skupove već nestale petlje ova nit oslobađa zajedno prije dovršetka jezgre.
- Prilagodljiva osnovna stranica i poravnanje: grupni predmemorijski spremnik za `getattrlistbulk` zaokružuje se prema gore na `hio_buf::page_byte()`; rasponi `F_PREALLOCATE` zaokružuju se prema van na `hio_buf::io_align()` (osnovna stranica od najmanje 4 KiB), pri čemu se 4 KiB više ne smatra veličinom stranice na Apple Siliconu.
- Buđenje između natjera: `MacWake` drži dijeljeni signal budnosti i registrirani `EVFILT_USER`; kad ciljni ciklus radi, mijenja se samo signal, tek kad je cilj u mirovanju ili se sprema u mirovanje, ulazi se u jezgru putem `NOTE_TRIGGER`
- Raspoređivanje razine usluge: `MacTopo` iz `hw.perflevel*` razlučuje jezgre za izvedbu i jezgre za učinkovitost; pri raspoređivanju postavlja se klasa razine usluge `pthread` te se dodaju napomene o Mach keš afinitetu. Petlja događaja uzima `QOS_CLASS_USER_INTERACTIVE`, blokirajuće radne niti mogu putem `background_worker_init` uzeti `QOS_CLASS_UTILITY`, pri odbijanju jezgro samo zadržava naslijeđenu klasu; radnu klasu diskovnog bazena `hio_fsblock` otkriva samostalno.
- Izborni diskovni bazen: `hio_fsblock::FsPool` pokreće se pri prvoj datotečnoj operaciji, radna nit s `QOS_CLASS_USER_INITIATED` stani na jezgri za izvedbu, čime se izbjegava plaćanje međugrupnog odgode buđenja pri sinkronim izlozima. Jezgra i radna nit komuniciraju kroz dva prstena jednog proizvođača i jednog potrošača poravnana na 128 bajtova, prstenačka ograničena na jedan kešni redak (`FsOp` ≤ 48 B, `SubJob` i `DoneJob` ≤ 64 B); prazni `OpenPath` i `IovSet` sandučići vraćaju se u bazen radi ponovne upotrebe.
- Sunkrono razrušenje: `Drop` za `MacFile` i `MacSock` izravno oslobađa deskriptore i registracije spremnosti putem zadanih `file_drop` / `sock_drop` na pozivnoj jedi, ne dodjeljuje zadatke, niti ovisi o izvršavanju petlje.
- Ortogonalna rezanja značajki: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` i `signal` imaju zasebna vrata; odgovarajuće primitive uvode se prema potrebi.

## Ograničenja značajki

- Zadane prazne značajke: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (uz uključivanje `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, zajednička tablica spremnosti u `hio_reactor`
- `tcp` (uz uključivanje `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementacija `TcpDriver`, uspostavljanje veze s `connectx`, prijenos podataka u vektorima i upravljanje primanjem paketa prema podacima iz `kevent64_s::data`
- `idle` (uz uključivanje `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, privatni jednokratni `kqueue` upitač za grupno praćenje u stanju mirovanja
- `udp` (uz uključivanje `net`, `hio_posix/udp`, `hio_reactor/udp`): implementacija `UdpDriver`, grupni prijenos podataka, ECN prijenos i provjera odredišta povezanog soketa
- `uds` (uz uključivanje `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (atomski prijenos više rukohvata putem `SCM_RIGHTS`)
- `fs` (uz uključivanje `hio_fsblock`, `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` iz `hio_fsblock`, cijeli skup asinkronih operacija s datotekama, `FsExtDriver` i `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (uz uključivanje `hio_posix/fs`, `hio_fsblock` i `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/cijevi) i `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); skeniranje direktorija i tablica montiranja izvodi se na spremniku na disku
- `shm` (uz uključivanje `hio_posix/shm`): `ShmDriver` i `MacShm` (`shm_open` + `mmap`)
- `proc` (uz uključivanje `hio_posix/proc`): `ProcSpawnDriver` (nasljeđivanje s bijele liste putem `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (uz uključivanje `hio_posix/tty`): `TtyDriver` i `MacRawGuard`
- `signal` (uz uključivanje `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` i `MacSignal` (`EVFILT_SIGNAL`)

Kada su istodobno uključeni `fs` i `tcp`, `MacDriver` dodatno implementira `SendFileHost` i `SendFileDriver`, kojima se rasponi datoteka šalju u soket putem Darwinova `sendfile`.

## Raspored datoteka

- `src/lib.rs`: organizacija modula, ograničenja značajki i javni izvozi iz korijena cratea
- `src/tune.rs`: platformski neovisno čisto izvođenje: mapiranje klasa razine usluge, zaokruživanje vremenskog ograničenja čekanja na tik, zaokruživanje opsega `io_align` i povrat na otkrivanje, moguće je samostalno testirati na ne-Darwin domaćinu.
- `src/topo.rs`: razlučivanje topologije i raspoređivanje razine usluge u `MacTopo`, otkrivanje osnovne stranice i niskog punjenja, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: dijeljeni signal budnosti i implementacija buđenja `EVFILT_USER` — `MacWake`
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` i ciklus događaja `kevent64`, zajedničko stanje spremnosti `ReactorInner`; privremene liste koriste pokazivač `change_head` i oznake grobnica kako bi se uklonilo premještanje pojedinačnih soketa, `compact_dead_change` sve komprimira pri sljedećem slanju, oslobađanje i promjene interesa za zapisivanje ulaze u `hio_slab::DeferQueue`, a pražnjenje i ponovna uporaba registracija pomaže `hio_posix::aux`.
- `src/watch.rs`: implementacija `WatchDriver` za praćenje direktorija, izlaska procesa i sirovih deskriptora; tablica utora ponovno koristi `hio_slab::GenSlab`, oznake praćenja zadržavaju se u visokim bitima žetona, zatvoreni rukohvati ulaze u odgođeni red `DeferQueue`.
- `src/net.rs`: implementacije `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` te usmjeravanje `NetDriver` / `NetStdDriver` na zajednički inžinijer.
- `src/tcp.rs`: proslijeđivanje `TcpDriver`, uspostavljanje veze s `connectx`, implementacija `SendFileHost` (jedan `sendfile` s gornjom granicom `u64::MAX`) i distribuirani prijenos `StreamVecHost` putem `writev`.
- `src/udp.rs`: usmjeravanje `UdpDriver` i `UdpBatchHost` grupno obrada `recvmsg_x`/`sendmsg_x` te povratak pakir po pakir.
- `src/uds.rs`: usmjeravanje `UdsDriver`; Unix domenske adrese, vezanje i oporavak zastarjelih putanja osigurava zajednički inžinijer i `hio_posix::uds`.
- `src/fs.rs`: neprozirni `MacFile` ručka, vezanje `FsBlockHost`, usmjeravanje `FsDriver` i `SendFileDriver`; `file_alloc` prije predaje diskovnom bazenu opseg zaokružuje prema `io_align`, diskovni bazen i opće datotečne operacije dolaze iz `hio_fsblock`, POSIX datotečna pomoć iz `hio_posix`.
- `src/fs_bulk.rs`: `FsBulkDirDriver` skupno skeniranje `getattrlistbulk` i čitanje zapreznika; skupno spremno zaokružuje se prema gore do osnovne stranice.
- `src/fs_ext.rs`: distribuirano čitanje i zapisivanje, blokiranje raspona, poveznice i vremenske oznake u `FsExtDriver`.
- `src/net_ext.rs`: podešavanje soketa, nepotrošačko prisluškivanje i distribuirani datagrami u `NetExtDriver`.
- `src/uds_pass.rs`: prijenos više rukohvata putem `SCM_RIGHTS` i `MAX_PASS_FD`.
- `src/mount.rs`: snimke tablice montiranja i spajanje razlika putem `EVFILT_FS` + `getfsstat` (ponovna uporaba `hio_trait::diff_mount_li`; ni promjene preostalog ni ukupnog kapaciteta ne računaju se kao ponovno montiranje); utori rukohvata ponovno koriste `hio_slab::GenSlab`, a veličina bloka, ukupan i slobodan kapacitet izravno se uzimaju iz `statfs`; filtri se registriraju prije prve snimke, a snimke i `pathconf` izvršavaju se na spremniku na disku.
- Testovi u `tests/unit/` (`kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` i `tcp.rs`) pokrivaju ciljanu analizu privremenog spremanja commita, tablice spremnosti, otkrivanja platforme, potvrda signala te odgođenog oslobađanja i zatvaranja rukohvata; integracijski testovi poput `tests/net_ready.rs` nalaze se u korijenskom direktoriju `tests/`.
- `examples/wake_cancel.rs`: demo buđenja između natjera, pomoćnog pražnjenja, spremljenog slanja i povrata u mirovanju

## Upotreba i sučelja

Sljedeći potpuno izvršni primjer odgovara [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Buđenje između niti, pomoćno praznjenje i privremeno slanje na jednoj macOS petlji događaja.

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

  /// Vrijeme koje demo dopušta pošiljatelju da radi.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Razmak između dva buđenja pošiljatelja.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Kratko ograničenje čekanja za završavanje demoa.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Broj stavki koje proizvođač unese pri svakom buđenju.
  const ITEM_CNT: usize = 3;

  /// Pomoćni izvori koje petlja prazni prije i poslije svakog čekanja.
  struct DrainHook {
    /// Broj stavki koje je proizvođač već unio, a petlja ih još nije oslobodila.
    pending: Arc<AtomicUsize>,
    /// Broj stavki koje ovaj hook oslobodi tijekom životnog ciklusa petlje.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Pokretanje demoa.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ne može fiksirati ID niti; pri raspoređivanju umjesto toga traži klasu razine usluge odabrane jezgre,
    // i uz nju dodaje napomenu o Mach keš afinitetu.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Petlja drži samo slabe reference; izvori sami upravljaju vlastitim životnim ciklusom.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Obične operacijske niti ne drže petlju, pa samo povećavaju broj buđenja,
    // i unose rad u pomoćno praznjenje.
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
    // Buđenje koje stigne prije nego se petlja vrati u mirovanje samo će sljedeći prolaz učiniti
    // nesinkronim skeniranjem bez događaja jezgre, pa pošiljatelj nastavlja buđenje dok se stvarno ne ubere buđeni događaj.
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

    // Osnovna izgradnja ne privremeno bilježi nikakve promjene jezgre, pa ispraznjenje ne podnosi ništa.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Ograničeno čekanje vraća se nakon isteka mjerača čak i ako se nije dovršilo.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Oporavak mirovanja oslobađa spremnike koje je praznjenje izloga ostavilo.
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

### Osnovni upravljač i buđenje između natjera

- `MacPlatform` implementira `Platform`, `probe_topo` vraća `MacTopo`, `new_driver` stvara `Rc<MacDriver>` vezan na tekuću nit i `MacWake` koji se može prenijeti između niti, te se pokušava postaviti tekuću nit na `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` ekvivalentno je koristan; `new_with_tick` izravno prima tik čekanja.
- `MacDriver` implementira `IoDriver` i osigurava `flush_submit`, `submit_wait`, `reclaim_idle` i `local_wake`. `submit_wait(None)` čeka dok se ne dovrši, ne bude ili ne javi signal; `Some(d)` ograničava trajanje čekanja; nakon instaliranja tika, ne-nula čekanja zaokružuju se prema gore na taj tik, bez instaliranog tika ili nula čekanja zadržava izvorno trajanje, vremensko ograničenje iznad `i32::MAX` sekundi se odsijeca.
- `MacDriver` također nudi `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` i `register_aux_drain`. Nakon omogućavanja `net` dostupni su `ready_live_cnt` i `ready_seg_cnt`; nakon omogućavanja `fs` dostupni su `fs_pool_started` i `fs_pool`.
- `AuxDrain::drain` vraća broj obradenih stavki u tom prolazu. `submit_wait` prije spavanja i nakon povratka svaki puta ispuni registrirane izvore, pa stavke koje jezgrini nater ubaci ne moraju čekati tajmer, dok stavke iz drugih natjera stižu zajedno s buđenjem
- `MacWake` implementira `RemoteWake`, `wake` poziva se s bilo kojeg natjera. Zatvaranjem ručke poziv postaje no-op; kad je ciljni ciklus aktivan postavlja se samo dijeljeni signal, `EVFILT_USER` se okida tek kad je cilj u mirovanju

### Razlučivanje topologije i sat

- `MacTopo` implementira `Topology`, čita `hw.nperflevels` te `hw.perflevel{level}.logicalcpu` i `hw.perflevel{level}.physicalcpu`, razinu nula označava kao performansnu jezgru, ostatak kao učinkovitu; kad to stablo nedostaje, povlači se na `hw.logicalcpu`, `hw.ncpu` i `hw.physicalcpu`
- `pin_current` prema vrsti jezgre postavlja `QOS_CLASS_USER_INTERACTIVE` ili `QOS_CLASS_UTILITY` te putem `thread_affinity_policy` upisuje oznaku afiniteta predmemorije; `pin_verify` čita nazad politiku afiniteta, kad jezgra ne podržava upit, koristi se kvaliteta usluge tekog natjera
- `probe_page_byte` prvo pokušava pročitati `hw.pagesize`, pri neuspjehu vraća se na `hio_buf::page_byte()`, a zatim na 4 KiB; `probe_low_power` čita samo `HIO_LOW_POWER`, ako nedostaje ili je `0` vraća `false`, neuspjelo otkrivanje ne pogrešno uključuje busy-polling.
- `profile_env` kombinira osnovnu stranicu, nisko punjenje i predpostavke u `ProfileEnv`; macOS nema NUMA ni cgroup, ta su dva elementa ostaju isključena.
- `background_worker_init` može se izravno proslijediti u `hio_exec::BlockingCfg::with_worker_init`; pri stvaranju `MacDriver` ista primitiv postavi tekuću nit na interaktivnu klasu. Oba koriste `pthread_set_qos_class_np` za postavljanje tekuće niti, pri neuspjehu zadržava se samo naslijeđena klasa.
- `MacClock` implementira `Clock`, `now_ns` i `mono_now_ns` oba čitaju `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. taj sat osigurava commpage, uzorkovanje ne ulazi u sustavni poziv i monotono je tijekom cijelog životnog ciklusa procesa
- Modul `platform` postoji isključivo u macOS izdanjima, `IS_NATIVE` je stalno točno

### Automatska raspona hardverske prilagodbe

- Veličina stranice temelji se na `hw.pagesize`, `io_align` uzima `max(4 KiB, page_byte)`; 16 KiB stranica na Apple Siliconu time istovremeno ograničava i spremnike direktnog I/O i opsege prealokacije.
- Petlja događaja prema zadanoj postavci zadržava precizno čekanje pozivnika; kada `new_with_tick` primijeni netik, ograničeno vremensko ograničenje zaokružuje se prema gore na taj tik, nula vremenskog ograničenja i dalje izvodi samo jedan nesinkroni pregled.
- P/E jezgre određuju se iz `hw.perflevel*`; pri nedostanku sve se vraća na jezgre za izvedbu. Petlja događaja uzima interaktivnu klasu, blokirajuće niti mogu instalirati servisnu klasu; postavljanje može sigurno neuspjeti u radu, niti koje su već vezane na jezgru zadržavaju svoju jezgrinu klasu.
- Nisko punjenje prijava pokretač putem `HIO_LOW_POWER` (nije prazno i nije `0` znači uključeno); nakon postavljanja, runtime prisilno koristi `Interrupt` i isključuje NAPI, macOS pozadina ne nagađa samostalno stanje baterije.

### Opći soketi i buferi

Zahtijeva uključenu značajku `net`

- `UnboundSock` pakira deskriptor koji još ne pripada nekom ciklusu, implementira `AsRawFd` i `AsFd`, porodicu protokola i tip se provjeravaju preko `domain` i `sock_type`, a po vrijednosti migrira između jezgri
- `MacSock` je soket koji je ciklus već preuzeo, pruža `raw_fd`, `domain`, `sock_type` i `AsRawFd`. taj tip nije prijenosiv između natjera, pri uništavanju vraća spremno ležište
- `MacBufPool` i `MacManagedBuf` tipni su aliasi za `hio_buf::ManagedBufPool` odnosno `ManagedBuf` te s drugim backendima dijele istu implementaciju. Pohrana pruža `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` i `mapped_byte_cnt`; međuspremnik pruža `len`, `cap`, `is_empty`, `class` i `as_slice` te implementira `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` i `SetLen`.
- `MacDriver` implementira `NetDriver` i pruža `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` te zadani `sock_drop`. Novi deskriptori ujedno se postavljaju u neblokirajući način, s postavkama `FD_CLOEXEC` i `SO_NOSIGPIPE`, te prema `SockCfg` primjenjuju se ponovna uporaba adrese, `TCP_NODELAY`, veličine prijemnog i slajnog međuspremnika te `IPV6_V6ONLY`. Postoje i `suspend_sock` i `resume_sock`: pri mirovanju iz glavne petlje uklanja se samo filtar, a ručka i utor za spremnost zadržavaju se; pri aktiviranju ponovno se vežu na istom mjestu, bez ponovnog preuzimanja niti dodjele spremnosti.
- Kodiranje adrese upisuje u `sin_len` ili `sin6_len`; kod dekodiranja prvo se provjerava da duljina pokriva porodicu adrese i odgovarajući varijante, tek onda se čitaju polja

### TCP prijenos i slanje datoteka

- S uključenom značajkom `tcp`, `MacDriver` implementira `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`
- `tcp_connect_with` poziva `connectx` kako bi prvi paket poslao zajedno sa SYN porukom; ako kernel odbije, pogreška se odmah prenosi dalje bez ponovnog pokušaja putem običnog `connect` koji bi prekrio izvorni uzrok. Nakon dovršetka asinkrone izgradnje veze, `SO_ERROR` razlikuje uspjeh od odbijanja.
- Vektorsko slanje/primanje koristi `readv` i `writev`; do 16 `iovec` stavki ide na stack, preko toga se preselju na heap uz ograničenje `IOV_MAX`. `tcp_send_zc` na Darwinu nema nultkopirni put, ponaša se isto kao `tcp_send`
- `tcp_recv_managed` čita uputu o broju bajtova koju nosi događaj spremnosti, pri potrebi provjerava s `FIONREAD` i jednim `MSG_PEEK`, zatim po uputi posuđuje najmanji mogući blok iz bazena; kad uputa pogriješava, blok se vraća i ponovno se ulazi u mirovanje
- Kada su istovremeno uključeni `fs` i `tcp`, `MacDriver::send_file_fd` zadržava ulaz s golim deskriptorom te internim putem prosljeđuje zajedničku osnovu `send_file_range`; `SendFileDriver::send_file_raw` ručku datoteke rješava u deskriptor te ide istim ulazom. Provjere, povlačenje bita upisivosti i razvrstavanje pogrešaka obavljaju se u hio_reactor, dok ovaj crate izvršava samo jedan `sendfile`: u jednom se koraku predaje preostali iznos (`SendFileHost::TRANSFER_MAX` iznosi `u64::MAX`), a Darwin pri `EAGAIN` ili prekidu signalom također zapiše broj već prenesenih bajtova, koji se kao napredak u tom koraku predaje osnovi.
- Nulta duljina vraća `Ok(0)` prije hvatanja: `sendfile` to tumači kao slanje do kraja datoteke. Kada je duljina veća od nule, pomak iznad gornje granice `off_t` prijava se kao `InvalidInput`, a raspon se odsiječe na `off_t::MAX` bez prelijeva u negativni pomak; nakon svakog čekanja ciljni deskriptor ponovno se rješava, a zatvorena ručka prije poziva kernelu vraća `EBADF`.

### UDP partijska obrada i ECN

Zahtijeva uključenu značajku `udp`

- `MacDriver` implementira `UdpDriver`, uključujući sinhronu konfiguraciju (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asinkroni prijem i slanje pojedinačnih paketa te grupne operacije (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) i neblokirajuće brze staze (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Gornja granica po seriji određena je kapacitetom serije. `recvmsg_x` i `sendmsg_x` putem `dlsym(RTLD_DEFAULT, ...)` prvi put se razrješavaju pri prvoj upotrebi u pripadajućem ciklusnom vlaknu te se predmemoriraju u lokalnoj jedinici vlakna, pa ulazna točka za serije stoga ne čita atomsku varijablu; ako simbol nedostaje ili se vrati `ENOSYS`, `ENOTSUP` ili `EOPNOTSUPP`, po paketu se vraća na `recvmsg` i `sendmsg`. U debug konfiguraciji postavka `HIO_MAC_UDP_NO_MSG_X` može prisiliti povratni put, pri čemu se varijabla i simbol zajedno čitaju jednom po ciklusnom vlaknu.
- `udp_send_connected` i `try_send_connected` na povezanoj utičnici izostavljaju odredišnu adresu kako bi spriječili da XNU odbije eksplicitnu adresu s `EISCONN`; `udp_recv_connected` i `try_recv_connected` izostavljaju izvornu adresu i vraćaju samo broj bajtova, u skladu s jezgrenom semantikom povezanih utičnica.
- `MsghdrX` deklariran je prema XNU `struct msghdr_x`; tvrdnja u vrijeme kompajliranja veže svaki poljni pomak javnog `msghdr` te ukupnu veličinu i poravnanje na tu strukturu
- Primajuća strana čita po-paketnu klasu prometa putem `IP_RECVTOS` ili `IPV6_RECVTCLASS` i uzima donja dva bita kao ECN kodnu točku; `set_tos_ecn` upisuje u `IP_TOS` i `IPV6_TCLASS`
- Partijsko slanje na povezanim socketima prvo `getpeername`om izvuče protusobnika i po paketu usporedi, pri neskladu javlja `EISCONN`, čime se izbjegava da `sendmsg_x` na brzoj stazi za povezane sokete tiho zanemari adresu odredišta
- `set_gro` prihvaća zahtjev, ali ne izvodi spajanje; `gso_max_seg` vraća 1; `udp_send_gso` svaki segment kao neovisan datagram proslijeđuje partijskom pozivu

### Unix domenski soketi

Zahtijeva uključenu značajku `uds`

- `MacDriver` implementira `UdsDriver` i pruža `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`
- Putanja mora biti prazna datotečna putanja: apstraktna imena s NUL prvim bajtom odbijaju se, unutrašnji NUL i putanja koja s završnim NUL ne stane u `sun_path` također daju pogrešku; kod kodiranja upisuje se `sun_len`, duljina pokriva porodicu adrese, putanju i završni NUL
- `uds_bind` pri `EADDRINUSE` prvo datagramske sondom pokušava povezivanje na tu putanju: samo zastarjela stavke koje su još uvijek datoteke soketa i vraćaju `ECONNREFUSED` brišu se i ponovno pokušava; aktivni slušatelji, obične datoteke, direktoriji i simboličke veze ostaju netaknuti

### Odgođeno oslobađanje ručki

- Kada se ručke za praćenje direktorija i praćenje montiranja dekonstruiraju dok je ciklusno stanje posuđeno, utor i deskriptor predaju se lokalnoj vlaknskoj `hio_slab::DeferQueue` odgođenoj redoviti, a zatvaranje se obavlja u sljedećem `submit_wait` pozivu; deskriptor ostaje otvoren do dovršetka `EV_DELETE`, čime se sprječava brisanje novog praćenja koje ponovno koristi isti simbol deskriptora.
- Kada se `MacSignal` dekonstruira dok je ciklusno stanje posuđeno, utor i oznaka generacije ubacuju se u lokalnu vlaknsku odgođenu redoviti, a sljedeći `submit_wait` dovršava oslobađanje utora, `EV_DELETE` i smanjenje procesne arm brojačke; pri zatvaranju ciklusa preostale stavke redoviti tog ciklusa izravno se odbacuju jer ih je isključivanje već sve zajedno oslobodilo.
- Kada je red za oslobađanje soketa prazan, preskače se spuštanje slabe reference i usporedba vlasnika; prazni prolazi više ne plaćaju taj dio troška.
- `MacDirWatch` generira samo događaje prljavštine na razini direktorija (`name` je prazan, nula dodjela na hrpi), a pozivatelj u suradnji s `FsBulkDirDriverom` ponovno skenira; `EVFILT_VNODE` u sustavu XNU ne pruža nazive poddatoteka, pa se putem ne sprema u deskriptoru, niti nosi stanje snimka. Kada se pretplatite samo na `RENAME`, istodobno se pretplatite i na `NOTE_WRITE` za direktorij, zbog čega preimenovanje stavke unutar direktorija generira jedan ponovni sken s praznim nazivom kao `RenameTo`.
- `getfsstat` tablice montiranja i `pathconf` svake točke montiranja u cijelosti se prepuštaju `MacDriver::fs_pool`, a blokirajući pozivi na mrežnim montiranjima ili uspavanim vanjskim volumenima neće zaglaviti nit događajne petlje.
- Praćenje montiranja u `mount_watch_open` najprije registrira `EVFILT_FS`, a prvi poziv `mount_watch_next` samo uspostavlja referentnu razinu; nakon toga se u svakoj rundi najprije briše `dirty`, zatim se uzima novi snimak i spajaju razlike, a sustav se stavlja u stanje mirovanja samo ako nema promjena. Notifikacije primljene tijekom snimanja odmah će probuditi sljedeću rundu umjesto da budu izgubljene. Konkurentna čekanja na istom deskriptoru dobivaju brojeve snimaka prema redoslijedu podnošenja; stariji snimci koji se oporavljaju nakon ažuriranja snimka odbacuju se i referentna razina se neće vraćati unatrag.
- Čekanja na direktorij registriraju waker putem žetona čekanja: prvo čekanje izvršava se inline, a pri sukobu se lijenivo upotrebljava `GenSlab<Waker>`; pri otkazivanju uklanja se samo vlastita registracija, a buđenje događajem budi sva aktivna čekanja, dok `pending` i dalje preuzima samo jedno čekanje; utori za čekanje montiranja registriraju `WaitSet` prema čekaocu, a pri konkurentnim čekanjima i otkazivanju uklanja se samo vlastita registracija.
- `dir_watch_close` i `mount_watch_close` provjeravaju vlasnika ručke, a poziv preko granice `MacDriver` vraća `InvalidInput`; potrošenu ručku i dalje oslobađa njezina vlasnička petlja tijekom uništavanja.

### Datotečne operacije i diskovski bazen

Potrebno je omogućiti značajku `fs` ili `watch`; skeniranje direktorija i tablice montiranja za `watch` ponovno koristi isti bazen diska.

- `MacFile` pruža `raw_fd`, `AsRawFd` i `Debug`. Deskriptor se čuva kao `Rc<OwnedFd>`; operacije u tijeku drže vlastiti klon, nakon poništavanja futurea i odvajanja ručke zatvara ga posljednji posjednik
- `hio_fsblock::FsPool` pokreće se po potrebi putem `MacDriver::fs_pool`. `submit` vraća `FsFuture`, `submit_batch` vraća `Vec<FsFuture<R>>` poredan po ulaznom redoslijedu, izlazi su svi `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` i `worker_qos` služe za promatranje.
- `FsOp` pruža `nop`, `callback` te nesigurne konstruktore `read_at` i `write_at` koji zahtijevaju da pozivatelj osigura živost deskriptora i bufera. Budući se naprijed odbaci, skraćeno se proupravnici prema flagu poništavanja u slotu prstena; napuštene opterećenja parkiraju se uz ležište, jezgrini nater ih oslobađa pri pražnjenju dovršenih događaja
- Između jezgrinog i radnog natjera nalaze se dva prstena jednoproducentni–jednokonzumenci od 256 slotova, svaka od dviju indeksa zauzima po jednu redicu predmemorije od 128 bajtova; radni nater prije ulaska u mirovanje i jezgrini nater prije kucanja u zvonče izvršavaju `SeqCst` ogradu, čime se sprječava gubitak buđenja zbog preraspoređivanja pohrane i učitavanja na ARM64. Radni nater hvata paniku operacije i objavljuje dovršetak s pogreškom, čime se sprječava trajni gubitak slotova prstena
- `MacDriver` implementira `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, zadani `file_drop`, kao i `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nema `O_DIRECT`, `Cap::direct_io` je za, pri otvaranju se pomoću `F_NOCACHE` isključi unificirano keširanje tog opisa; odbijanje tog savjeta dovelo bi do neuspjelog otvaranja; `no_cache` samo po najboljem znanju isključuje keširanje. Obično čitanje i pisanje odvojeno se upućuju radnoj niti putem `pread` i `pwrite`, dužina po operaciji ne prelazi `i32::MAX`; ručke s `O_APPEND` koriste `write` jer XNU na `pwrite` odbacuje semantiku dodavanja.
- `file_sync` s `SyncMode::Data` i `SyncMode::Barrier` koristi `F_BARRIERFSYNC`, `SyncMode::Full` koristi `F_FULLFSYNC`; kad volumen ne podržava odgovarajuću naredbu, povlači se na `fsync`. `fs_sync_dir` otvori direktorij s `O_DIRECTORY` te izvrši `F_FULLFSYNC`
- `file_alloc` prvo opseg `[off, off + len)` zaokružuje prema van prema `io_align`, zatim pomoću `F_PREALLOCATE` i `F_PEOFPOSMODE` rezervira do ciljnog kraja – prvo traži kontinuitet, nakon neuspjeha uklanja kontinuitet i ponovno pokušava. Ako zaokruživanje prekorači `i64::MAX`, zadržava se izvorni opseg za presudnu provjeru raspona; zahtjev koji je izvan raspona vraća neispravan ulaz bez prekriljanja.
- Opisi otvoreni putem `F_NOCACHE` ne prolaze kroz unificirano keširanje; spremnici za čitanje/pisanje i datotečni opsezi trebaju biti poravnani na granice `io_align`; spremničku stranicu osigurava `hio_buf::AlignedBuf`, `file_advise` koristi `F_RDAHEAD` za uključivanje redoslijednog predčitanja, `Advise::DontNeed` vraća se izravno.

### Križno kompajliranje vani macOS-a

Na ciljevima koji nisu macOS, moduli vozača, mreže i datoteka ne kompiliraju se, niti modul `platform` postoji; crate zadržava samo prazni korijenski modul. Viši radni prostori time mogu dovršiti preplatformsko kompajlanje i provjeru u okruženjima kao što su Linux, Windows i sl.
