# hio_mac

hio ajaveo macOS tagaosa, mis on ehitatud otse `kqueue` `kevent64` liideselt ning pakub üksiktuuma tegevussilmusele topoloogia- ja teenusekvaliteedi haldust, lõimede vahelist ärkamist, soketi valmisoleku puhverdamist, TCP-d, UDP-d, Unixi domeni soketeid ning vajadusel käivitatava failipüsi.

macOS-s puudub `eventfd` ja asünkroonse esituse algatamine soketitele ei ole võimalik. `hio_mac` kannab silmust ühe `kqueue` kirjelduse kaudu; esitamine, korjamine ja ärkamine koonduvad ühele teele; tava failid ei ole `kqueue`-ga juhitavad ning antakse vajadusel käivitatava failipüsi lõimele.

## Põhiomadused

- Ühe kirjeldise sündmustsükkel: esitamine, korjamine ja ärkamine jagavad üht `kqueue`-t; muudatused saadetakse tuumale 128-itemeliste partiiena ja lugetakse `EV_ERROR` kinnitusi, sündmuste parti määra on samuti 128.
- Rebaselt tulenev valmisolek: esimesel omandamisel starditakse `EVFILT_READ` ja `EVFILT_WRITE` (`EV_CLEAR`), edastatakse järgmisel `submit_wait` voorus bulkis; stabiilses olekus ei esitata enam muudatusi. Käepide kasutab jagatud mootori `hio_reactor::Sock`-i, otseühendus `Rc<SockReady>` üksiktuuma puurile, kuum teel on lukuta. Esituse õnnestumisel kirjutatakse tarbitud eesliigile otse `set_registered(true)` ilma `udata` dekodeerimata ega tabeli otsinguta; paari filteri märkimise kulu ei sõltu muudatuse pikkusest. Tarbitud eesliige edeneb `change_head` kursoriga, lõppu ei nihutata enam. Kui eesliige lõigatakse paari keskel, jääb paar ootele ja lahutatakse vaid tarbitud arv; soketi vabastamisel pannakse selle muudatusele ainult mäehauamärk ja eemaldatakse vastav ootav element, lõpp tihendatakse järgmisel esitusel korraga, ilma iga soketi jaoks ülejäänud indekseid uuesti korraldamata.
- Jagatud lükatud vabastamine: kui kirjeldus on silmus olekus laenanud, suletamisel rühmitatakse vabastamistavad kuuluvuse järgi ja pandakse järjekorda; igas voorus võetakse välja ainult käesoleva silmuse rühm, teiste silmuste ootavad vabastamistavad ei osale skannimisel, kadunud silmuste rühmad vabastatakse käesoleva lõime poolt ühtlasi enne tuuma lõpetamist.
- Baaslehekülje ja joonduse automaatne kohandamine: `getattrlistbulk` partii puhver ümardatakse ülespoole vastavalt `hio_buf::page_byte()`-le; `F_PREALLOCATE` vahemik ümardatakse väljapoole vastavalt `hio_buf::io_align()`-le (baaslehekülg vähemalt 4 KiB), 4 KiB-i ei käsitleta enam Apple Silicumi leheküljesuurusena.
- Lõimede vaheline ärkamine: `MacWake` hoiab jagatud ärkveipaarti ja registreeritud `EVFILT_USER`-t; sihttseks tsükli käimisel muudetakse ainult märki, sihttseks on uneas või varsti uhtesse jäämas, siis siseneb tuumasse `NOTE_TRIGGER`-iga.
- Teenusekvaliteedi paigutamine: `MacTopo` tuvastab jõudluse ja efektiivsuse tuumad `hw.perflevel*` kaudu, paigutamisel seatakse `pthread` teenusekvaliteedi klass ning lisatakse Machi puhvi afiinsusviide; sündmustesilmus võtab `QOS_CLASS_USER_INTERACTIVE`, blokeeriv töölõim saab `background_worker_init` kaudu `QOS_CLASS_UTILITY`, tuuma keeldumisel jäänakse päritud klassi juurde; kettapüsi töötaja klass tuvastab `hio_fsblock` ise.
- Valikuline kettapüsi: `hio_fsblock::FsPool` käivitub esimesel failitoimingul, töölõim püsib jõudlustuumal `QOS_CLASS_USER_INITIATED` klassis, vältides sünkroonse rünnaku ületuuma ärkamise latentsust; tuum ja töölõim suhtlevad kahe 128-baidi joondatud ühe-tootja ühe-tarbija rõnga kaudu, rõnga slotid piiratakse ühe puhviarvule (`FsOp` ≤ 48 baidi, `SubJob` ja `DoneJob` ≤ 64 baiti), vabade `OpenPath` ja `IovSet` kastide tagastatakse püsi taaskasutamiseks.
- Sünkroonne lagundamine: `MacFile` ja `MacSock` `Drop` vabastab kirjeldajad ja valmisoleku registreeringud otse kutsuva kaarda kaudu vaikimisi `file_drop` / `sock_drop` abil, ilma ülesande jagamiseta ja ilma sõltuvuseta tsükli töötamisest.
- Ortogonaalsete omaduste viilud: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` ja `signal` on igaüks eraldi väravatud ning vajaduspõhiselt kaasatakse vastavad primitiivid.

## Omaduseliigenduste lukustus

- Vaikimisi tühjad omadused: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (kaasaktiveerib `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` jagatud valmisolekutabel
- `tcp` (kaasaktiveerib `net`, `hio_posix/tcp`, `hio_reactor/tcp`): `TcpDriver`-i rakendus, `connectx`-i ühenduse loomine, vektorpõhine saatmine ja vastuvõtt ning `kevent64_s::data` vihjete järgi hallatav vastuvõtt
- `idle` (kaasaktiveerib `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, privaatne ühekordselt kasutatav `kqueue` poller tühikäigu partiijälgimiseks
- `udp` (kaasaktiveerib `net`, `hio_posix/udp`, `hio_reactor/udp`): `UdpDriver`-i rakendus, partiipõhine saatmine ja vastuvõtt, ECN-i saatmine ja vastuvõtt ning ühendatud sokli sihtkoha valideerimine
- `uds` (kaasaktiveerib `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS`-i mitme käsitleja aatomne edastamine)
- `fs` (kaasaktiveerib `hio_fsblock`, `hio_posix/fs`): `MacFile`, `hio_fsblock`-i `FsOp`/`FsPool`, täielik asünkroonsete failide komplekt ning `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (kaasaktiveerib `hio_posix/fs`, `hio_fsblock` ja `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/torud) ja `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); nii kataloogi- kui mäetabeliskaneerimine teostatakse kettapoolis
- `shm` (kaasaktiveerib `hio_posix/shm`): `ShmDriver` ja `MacShm` (`shm_open` + `mmap`)
- `proc` (kaasaktiveerib `hio_posix/proc`): `ProcSpawnDriver` (`posix_spawnp` valge nimekirja pärimine, `Suspend`/`Resume`/`Kill`)
- `tty` (kaasaktiveerib `hio_posix/tty`): `TtyDriver` ja `MacRawGuard`
- `signal` (kaasaktiveerib `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` ja `MacSignal` (`EVFILT_SIGNAL`)

Kui `fs` ja `tcp` on korraga aktiveeritud, rakendab `MacDriver` lisaks `SendFileHost` ja `SendFileDriver`, mis edastavad Darwini `sendfile` kaudu failivahemiku soklisse.

## Failide paigutus

- `src/lib.rs`: moodulite organiseerimine, omaduseliigenduste lukustus ja crate'i juure avalikud eksportid.
- `src/tune.rs`: platavõimatu puhas tuletamine: teenusekvaliteedi klasside kaardistamine, ooteaegumise ümmardamine skaalale, `io_align` vahemiku ümmardamine ja avastuslängemine, ühiktestitav mitte-Darwin peremesil.
- `src/topo.rs`: `MacTopo` topoloogia tuvastamine ja teenusekvaliteedi paigutamine, baaspõhja ja madala voolu avastus, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: jagatud ärkveipaart ja `EVFILT_USER` ärkamise rakendus `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` ja `kevent64` sündmustetsükkel, jagatud valmisolekuolek `ReactorInner`; vahendusnimekiri kasutab `change_head` kursorit ja hauamärgist, et vältida soklihaaval ümbertõstmist; `compact_dead_change` tihendab need järgmisel esitamisel korraga; vabastamised ja kirjutushuvi muudatused lähevad `hio_slab::DeferQueue`-sse ning abistav tühjendusregistreerimine kasutab uuesti `hio_posix::aux`.
- `src/watch.rs`: `WatchDriver`-i rakendus kataloogide, protsessi lõppemise ja toorkirjeldajate jälgimiseks; pesatabel kasutab uuesti `hio_slab::GenSlab`-i, jälgimistoken hoiab kõrges bitis watch-märgist ning suletud käsitlejad lähevad `DeferQueue` viitjärjekorda.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` teostused ning `NetDriver` / `NetStdDriver` jagatud mootori edastus.
- `src/tcp.rs`: `TcpDriver`-i edastus, `connectx`-i ühenduse loomine, `SendFileHost`-i rakendus (üks `sendfile`-i kutse, ülempiir `u64::MAX`) ning `StreamVecHost`-i `writev` hajusaade.
- `src/udp.rs`: `UdpDriver` edastus ja `UdpBatchHost` `recvmsg_x`/`sendmsg_x` pakkmatöötlus ning pakke kaupa tagasilükkumine.
- `src/uds.rs`: `UdsDriver` edastus; Unixi domeni aadressid, sidumine ja vananenud tee taastamine pakutakse jagatud mootori ja `hio_posix::uds` kaudu.
- `src/fs.rs`: läbipaistmatu `MacFile` käepide, `FsBlockHost` sidumine, `FsDriver` ja `SendFileDriver` edastus; `file_alloc` ümmardab vahemiku `io_align` järgi, enne kettapisile edasiasumist, kettapüsi ja üldised failitoimingud tulevad `hio_fsblock`-ist, POSIXi failiabi `hio_posix`-ist.
- `src/fs_bulk.rs`: `FsBulkDirDriver` `getattrlistbulk` bulkskannimine ja ketta informatsiooni lugemine; bulkpufer ümmardatakse baaspõhja suunas ülespoole.
- `src/fs_ext.rs`: `FsExtDriver`-i hajus lugemine ja kirjutamine, vahemiklukud, lingid ja ajatemplid.
- `src/net_ext.rs`: `NetExtDriver`-i sokli häälestamine, mittekulutav piilus ja hajusdatagrammid.
- `src/uds_pass.rs`: `SCM_RIGHTS`-i mitme käsitleja edastamine ja `MAX_PASS_FD`.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` mäetabeli hetktõmmis ja erinevuste ühendamine (kasutab uuesti `hio_trait::diff_mount_li`-d; nii jääva kui kogumahtuvuse muutusi ei loeta ümbermountimiseks); käsitlejapesad kasutavad uuesti `hio_slab::GenSlab`-i, ploki suurus, kogumahtuvus ja vaba maht võetakse otse `statfs`-ist; filter registreeritakse enne esimest hetktõmmist ning hetktõmmis ja `pathconf` teostatakse mõlemad kettapoolis.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` ja `tcp.rs` katavad ajutisi salvestusi, valmisolekutabeli, platvormi tuvastamist, signaalide kinnitusi ning viivitusega vabastamise ja suletud handle'ide sihtanalüüsi; `tests/net_ready.rs` jt integratsioonitestid asuvad `tests/` juurkatalo
- `examples/wake_cancel.rs`: lõimede vahelise ärkamise, abidraeni tühjenemise, lompude esitamise ja tühjaoleku tagasivõtu demonstratsioon.

## Kasutamine ja liidesed

Järgnev täielikult käivitatav näide vastab failile [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Ühe macOS sündmustesilmuse lõimede vaheline ärkamine, abiline tühjendamine ja stardistatud esitus.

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

  /// Demolubja poolt saatjale määratud tööaeg.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Saatja kahe ärkamise vaheline intervall.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Lühike oote piir demole lõpetamiseks.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Toote iga ärkamisel sisestatud sissekannete arv.
  const ITEM_CNT: usize = 3;

  /// Abiline allikas, mida silmus tühjendab iga oote eel ja järel.
  struct DrainHook {
    /// Toote juba sisestatud, kuid silmuse poolt veel vabastamata sissekannete arv.
    pending: Arc<AtomicUsize>,
    /// Selle haki poolt silmuse eluajavahemikus vabastatud sissekannete arv.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Demole käivitamine.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ei suuda fikseerida lõime id-d, paigutamisel küsitakse valitud tuuma teenusekvaliteedi klassi,
    // ning lisatakse sellele Machi puhvi afiinsusviide.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Silmus hoiab ainult nõrka viidet, allikas juhib ise oma eluajavahemikku.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Tavaline operatiivsüsteemi lõim ei hoi silmust, seega tõstab ainult ärkamise lugerit,
    // ning lisab abilisele tühjendamisele töö.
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
    // Ärkamised, mis jõuavad enne silmuse taastamist vaba oleku, muudavad järgmise vooru tuumata sündmusteta
    // mittablokeeriva skaneeringu, seega saatja ärkab pidevalt, kuni tõeline ärkamissündmus on korjatud.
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

    // Baaspakettiga ei stardistata ühtki tuumamudatust, seega äravoolu ei esitata midagi.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Piiratud ootus tagastab ajasturi aegumisel isegi siis, kui see ei ole lõpetatud.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Vabaoleku taastamine vabastab tühjendatud puuri järgi jäänud pufrid.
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

### Põhiasja draiver ja lõimede vaheline ärkamine

- `MacPlatform` teostab `Platform`-i, `probe_topo` tagastab `MacTopo`-o, `new_driver` loob käesolevale lõimele sidetud `Rc<MacDriver>`-i ja lõimede vahel edastatava `MacWake`-i ning püüab käesoleva lõime seada `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` on samaväärne; `new_with_tick` võtab oote skaala otse vastu.
- `MacDriver` teostab `IoDriver`-i ja pakub `flush_submit`, `submit_wait`, `reclaim_idle` ning `local_wake`. `submit_wait(None)` ootab lõppu, ärkamist või signaali, `Some(d)` piirab oote kestust; pärast skaala paigutamist ümmardatakse mittenulline ootus ülespoole sellele skaalale, paigutamata skaala või nulline ootus jääb esialgsele kestusele, `i32::MAX` sekundit ületav aegumine lõigatakse.
- `MacDriver`-il on lisaks `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ning `register_aux_drain`. `net` lubamise korral pakub `ready_live_cnt` ja `ready_seg_cnt`; `fs` lubamise korral pakub `fs_pool_started` ja `fs_pool`.
- `AuxDrain::drain` tagastab käesolevas voorus töödeldud kirjedekogu. `submit_wait` tühjendab registreeritud allikad enne und ja peale naasmist, mistõttu tuumaliime poolt lükatud kirjed ei vaja ajastit, teiste liimede poolt lükatud kirjed jõuavad koos ärkamisega.
- `MacWake` rakendab `RemoteWake`-i, `wake`-i saab helistada suvalisel liimel. Kaasaja suletud helistus muutub nulltoiminguks; sihttseks tsükkel on käimas, muudetakse ainult jagatud märki, sihttseks on tühjaolekus, siis aktiveeritakse `EVFILT_USER`.

### Topoloogia tuvastamine ja kell

- `MacTopo` rakendab `Topology`-t, loeb `hw.nperflevels` ning `hw.perflevel{level}.logicalcpu` ja `hw.perflevel{level}.physicalcpu`, märgitab taseme nulla jõudlustuumaks ja ülejäänud efektiivsustuumadeks; puuduliku puu korral lülitatakse tagasi `hw.logicalcpu`-le, `hw.ncpu`-le ja `hw.physicalcpu`-le.
- `pin_current` määrab tuuma tüübi põhjal `QOS_CLASS_USER_INTERACTIVE` või `QOS_CLASS_UTILITY` ning kirjutab puhverpaigutuse märgist `thread_affinity_policy`-iga; `pin_verify` loeb paigutuse poliitika tagasi, kui tuum ei toeta päringut, kasutatakse selle liime teenusekvaliteedi vihjet.
- `probe_page_byte` lugema esmalt `hw.pagesize`-i, ebaõnnestumisel lükkub tagasi `hio_buf::page_byte()`-le ja seejärel 4 KiB-ile; `probe_low_power` lugema ainult `HIO_LOW_POWER`-i, puudulikkus või `0` tähendab `false`, avastuse ebaõnnestumine ei käivita ekslikult tühja tsüklit.
- `profile_env` ühendab baaspõhja, madala voolu ja eelseadistuse `ProfileEnv`-iks; macOS-s puudub NUMA ja cgroup, mõlemad jäävad suletuks.
- `background_worker_init`-i saab otse edastada `hio_exec::BlockingCfg::with_worker_init`-ile; `MacDriver` loomisel seatakse sama primitiivi abil käesolev lõim interaktiivklassi. Mõlemad kasutavad `pthread_set_qos_class_np` käesoleva lõime seadmiseks, ebaõnnestumisel jääb ainult päritud klass.
- `MacClock` rakendab `Clock`-i, `now_ns` ja `mono_now_ns` loevad mõlemad `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. See kell pakub commpage, proovivõtt ei sisene süsteemikutsesse ja jääb protsessi eluajaks monotoonseks.
- `platform` moodul on olemas ainult macOSi koormisel, `IS_NATIVE` on alati tõene.

### Riistvarale kohanemisaste

- Põhi suurus määratakse `hw.pagesize` järgi, `io_align` võtab `max(4 KiB, page_byte)`; Apple Siliconi 16 KiB põhi seetõttu piirab samaaegselt otse I/O pufrid ja eelmääratud vahemikud.
- Sündmustesilmus hoiab vaikimisi kutseja täpse oote; `new_with_tick` kaudu sisestatud mittenulline skaalal ümmardatakse piiratud aegumine ülespoole sellele skaalale, nulline aegumine teeb endiselt ainult ühe mittablokeeriva skaneeringu.
- P/E tuumad määratakse `hw.perflevel*` järgi, puudumisel lükatakse kõik tagasi jõudlustuuma; sündmustesilmus võtab interaktiivklassi, blokeerivad lõimed saavad paigutada utilitatsklassi, seadmine võib tööl turvaliselt ebaõnnestuda, juba tuumaga seotud lõimed jäävad oma tuumaklassi juurde.
- Madal vool deklareerib käivitaja `HIO_LOW_POWER` kaudu (mitu tühi ja mitte `0` tähendab lubamist); märkide seadmisel sunnib ajaveo `Interrupt`-i ja sulgeb NAPI, macOS tagaosa ei järeletoo ise aku seisundit.

### Üldised pesad ja puhvrid

Nõuab `net` omaduse lubamist.

- `UnboundSock` kapseldab kirjelise, mis ei ole veel ühelegi tsükli jaoks omistatud, rakendab `AsRawFd`-t ja `AsFd`-t, aadressiperekonda ja tüüpi saab vaadata `domain` ja `sock_type` abil ning see saab tuumade vahel väärtuse järgi liigutada.
- `MacSock` on tsükli poolt adopteeritud pesa, pakkudes `raw_fd`-t, `domain`-i, `sock_type`-t ja `AsRawFd`-t. See tüüp ei saa lõimede vahel edastada, hävitamisel tagastatakse valmisoleku slot.
- `MacBufPool` ja `MacManagedBuf` on vastavalt `hio_buf::ManagedBufPool` ja `ManagedBuf` tüüpaliasid, mis jagavad teiste tagakülgedega sama rakendust. Pulk pakub `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` ja `mapped_byte_cnt`; puhver pakub `len`, `cap`, `is_empty`, `class`, `as_slice` ning rakendab `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ja `SetLen`.
- `MacDriver` rakendab `NetDriver`-it ja pakub `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ning vaikimisi `sock_drop`. Uued kirjelused seatakse ühtselt mitteblokeerivaks, neile määratakse `FD_CLOEXEC` ja `SO_NOSIGPIPE` ning rakendatakse `SockCfg` kohaselt aadressi taaskasutust, `TCP_NODELAY`-i, saatmis- ja vastuvõtupuhvrit ja `IPV6_V6ONLY`-d. Lisaks on olemas `suspend_sock` ja `resume_sock`: tühjapidamisel eemaldatakse ainult peatsükli filter, säilitades hoidiku ja valmisolekuava; taaselustamisel kinnitatakse seade uuesti samas kohas, ilma uuesti omaksvõtmata ega valmisolekuoleku eraldamata.
- Aadresside kodeerimisel kirjutatakse `sin_len`-i või `sin6_len`-i; dekodeerimisel kontrollitakse esmalt, et pikkus kataks piisavalt aadressiperekonda ja vastava variandi, seejärel loetakse väljad.

### TCP edastus ja failide saatmine

- `tcp` omaduse lubamisel rakendab `MacDriver` `TcpDriver`-i: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- `tcp_connect_with` kutsub `connectx`, et saata esimene pakett koos SYN-iga; kui tuum keeldub, tõstetakse see viga otse üles, ilma et tavaline `connect` üritaks seda uuesti ja varjutaks algset põhjust. Pärast asünkroonse ühenduse loomist eristatakse edu ja keeldumist `SO_ERROR` abil.
- Vektori saade-vastuvõtt kasutab `readv`-t ja `writev`-t; kuni 16 `iovec`-i pannakse stackile, üle selle liigutatakse heapile ja kehtib `IOV_MAX` piirang. `tcp_send_zc`-l pole Darwil nullkoopia teed, see on `tcp_send`-ga samaväärne.
- `tcp_recv_managed` loeb valmisoleku sündmuse kaasaantava baitide vihje, vajadusel korrastatakse `FIONREAD`-i ja ühe `MSG_PEEK`-iga ning laenatakse vihjega vastava miinimumsuurusega poodi; kui viide ei klapi, tagastatakse poodi ja uhtestatakse ümber.
- Kui `fs` ja `tcp` on korraga lubatud, säilitab `MacDriver::send_file_fd` toore kirjelduse sisendpunkti, edendades sisemiselt ühist skeletifunktsiooni `send_file_range`; `SendFileDriver::send_file_raw` teisendab failihoidiku kirjelduseks ja kasutab seejärel sama sisendpunkti. Kontrollid, kirjutamisvõimalusest taganemine ja vigade klassifitseerimine toimuvad hio_reactoris; see crate teeb ainult ühe `sendfile` kutsu: ühekorras edastatakse kogu järelejäänud maht (`SendFileHost::TRANSFER_MAX` on `u64::MAX`). Darwin tagastab ka `EAGAIN`-i või signaali katkestuse korral juba edasi liikunud baitide arvu, mida antakse selles sammus edasiliikumise suurusena skeletile.
- Nullpikkuse korral tagastatakse enne väljavõtmist `Ok(0)`, sest `sendfile` tõlgendab seda tähisena saata faili lõpuni. Kui pikkus on suurem kui null, teatatakse `off_t` ülempiiri ületamisest veana `InvalidInput`; vahemik lõigatakse `off_t::MAX` juures ära ega kerita negatiivseks nihkeks. Pärast iga ootust tõlgendatakse sihtkirjeldust uuesti ning suletud hoidik tagastab enne tuumakutsed viga `EBADF`.

### UDP parteerimine ja ECN

Nõuab `udp` omaduse lubamist.

- `MacDriver` rakendab `UdpDriver`-it ja sisaldab sünkroonseid konfiguratsioonifunktsioone (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asünkroonseid üksik- ja partiiandmete vastuvõttu ning saatmist (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ning mitteblokeerivaid kiirteid (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ühe eraldise ülemmine piir sõltub eraldise mahust. `recvmsg_x` ja `sendmsg_x` lahendatakse `dlsym(RTLD_DEFAULT, ...)` abil vastava tsüklitöötlustööriida esimesel kasutamisel ning peletakse töötlustööriidapõhisesse üksusse, mistõttu massi-sisenepunktid aatommuutujaid ei loe; kui sümbol puudub või tagastatakse `ENOSYS`, `ENOTSUP` või `EOPNOTSUPP`, tehakse igat paki kohta tagasilangus `recvmsg`ile ja `sendmsg`ile. Debugimiskompileerimisel määratud `HIO_MAC_UDP_NO_MSG_X` sunnib tagasilangusrajale mineku; muutuja ja sümbol loetakse mõlemad tsüklitöötlustööriida järgi üks kord.
- `udp_send_connected` ja `try_send_connected` jätavad ühendatud soketite puhul siht-aadressi välja, et vältida XNU poolt `EISCONN`-veaga selgesõnalise aadressi tagasilükkamist; `udp_recv_connected` ja `try_recv_connected` jätavad lähteaadressi välja ning tagastavad ainult baitide arvu, mis vastab tuuma ühendatud soketi semantikale.
- `MsghdrX` on deklareeritud XNU `struct msghdr_x` järgi, kopeerisperioodi assertid kindlustavad avaliku `msghdr` iga väli nihke, terviku mõõdu ja joonduse selle struktuuri suhtes.
- Vastuvõtja loeb `IP_RECVTOS`-i või `IPV6_RECVTCLASS`-i kaudu iga paki liiklusklassi, võtab madalamad kaks biti ECN-i kohaks; `set_tos_ecn` kirjutab vastavalt `IP_TOS`-i ja `IPV6_TCLASS`-i.
- Ühendatud pesa parteeritud saatmisel lugemakse esmalt `getpeername`-iga vastasosa ja võrreldakse pakikeha kaupa; mittesobimisel teavitatakse `EISCONN`-i, et vältida `sendmsg_x` ühenduse kiirtee peal sihtmärgi hääletu ignoreerimist.
- `set_gro` aktsepteerib taotluse, kuid ei teosta koonerit; `gso_max_seg` tagastab 1; `udp_send_gso` edastab iga segment eraldi datagrammina parteeritud kutsel.

### Unixi domeni pesad

Nõuab `uds` omaduse lubamist.

- `MacDriver` rakendab `UdsDriver`-i, pakkudes `uds_bind`-i, `uds_listen`-i, `uds_accept_unbound`-i, `uds_connect`-i, `uds_recv`-i, `uds_send`-i ja `uds_shutdown`-i.
- Teekonnal peab olema mittetühi failisüsteemi teekond: esimese baýti NUL abstraktne nimi keelatakse, sisemine NUL ja teekonna koos lõpp-NUL-iga mitte kappamist `sun_path` pikkusesse samuti toovad viga; kodeerimisel kirjutatakse `sun_len`, pikkus katab aadressiperekonna, teekonna ja lõpp-NUL-i.
- `uds_bind`-i puhul `EADDRINUSE`-i koheselt proovitakse datagrammi kauba ühendada sellele teekonnale: ainult vananenud kirje, mis on endiselt pesa fail ja tagastab `ECONNREFUSED`, kustutatakse ning proovitakse uuesti; aktiivne kuulaja, tavaline fail, kaust ja sümboliline link jäävad muutmata.

### Käepidmete viivitatud vabastamine

- Kataloogi ja kinnituse jälgimise käepidmed hävitatakse, kui tsükli oleku on laenas; siis antakse pesa ja kirjeldaja töötlustööriidapõhisesse `hio_slab::DeferQueue` viivitatud järjekorda, järgmine `submit_wait` sulgeb need; kirjeldajad jäävad avatuks kuni `EV_DELETE` on lõpetatud, et vältida uue jälgimise kustutamist, mis taaskasutab sama kirjeldaja sümbooli.
- `MacSignal` hävitatakse, kui tsükli oleku on laenas; pesa ja põlvkonna märk lükatakse töötlustööriidapõhisesse viivitatud järjekorda, järgmine `submit_wait` viib lõpule pesa vabastamise, `EV_DELETE` ning protsessitasandi arm-i loenduri vähenemise; tsükli sulgemisel visatakse selle tsükli allesjäänud järjekorreaugud otse ära, kuna väljalülitamine vabastab kõik ühtselt.
- Soketi vabastamise järjekorra tühjuse korral jäetakse nõrga viide allavääramine ja omaniku võrdlus vahele, vaba voorud ei kanna enam selle osa kuluda.
- `MacDirWatch` genereerib ainult kataloogitasandi mustasündmusi (`name` on tühi, heapi ei eraldata); kutsuja koostöös `FsBulkDirDriver`-iga skaneerib uuesti; XNU `EVFILT_VNODE` ei anna alamfaili nime, mistõttu käepide ei salvesta teed ega kanna hetkeseisu olekut. Kui tellitakse ainult `RENAME`-i, tellitakse ühtlasi kataloogi `NOTE_WRITE`-i; kataloogi sisetuste ümbernimetamine tekitab sellega ühe tühja nimega `RenameTo` uuesti-skaneerimise märguande.
- Kinnitustabeli `getfsstat` ja iga kinnituspunkti `pathconf` edastatakse täielikult `MacDriver::fs_pool`-ile; võrgukinnituse või unirežiimis oleva välisketta blokeerivad kõned ei tohi sündmustsükli jooksu peatada.
- Kinnitamise jälgimine registreerib `mount_watch_open`-is esmalt `EVFILT_FS`-i; esimene `mount_watch_next` loob ainult baasjoone. Edaspidi puhastatakse igal voorul esmalt `dirty`, seejärel võetakse uus hetkeseis ja tehakse erinevuste liitmine; alles muutuste puudumisel oodatakse. Hetkeseisu ajal saabunud teated äratab järgmise vooru kohe, mitte et need neelataks. Sama käepideme paralleelsed ootused saavad esitamise järjekorras hetkeseisu numbri; vanemad hetkeseisud, mis taastuvad pärast uuemat hetkeseisu, visatakse ära, et baasjoon ei liiguks tagasi.
- Kataloogi ootused registreerivad wakeri ootustokeni alusel: esimene ootus toimub reas, konkurentsi tekkimisel kasutatakse loidult `GenSlab<Waker>`-it; tühistamisel eemaldatakse ainult enda registreering, sündmus äratab kõik elavad ootused, `pending`-i võtab endiselt ära ainult üks ootaja. Kinnitamise ootuspesad registreerivad ootaja alusel `WaitSet`-i; paralleelsete ootuste ja tühistamiste korral eemaldatakse ainult enda registreering.
- `dir_watch_close` ja `mount_watch_close` kontrollivad käepideme omanikku; `MacDriver`-i ületav käsitlus tagastab `InvalidInput`-i; juba tarbitud käepide vabastatakse selle omaniku tsükli poolt destruktsiooni ajal.

### Failitoimingud ja kettapood

Vajalik on lubada `fs` või `watch` funktsionaalsus; `watch` kataloogi- ja kinnitustabeli skaneerimine kasutab sama kettapuhvrit.

- `MacFile` pakub `raw_fd`-t, `AsRawFd`-t ja `Debug`-i. Kirjeldis salvestatakse `Rc<OwnedFd>`-na, käimasolevate toimingute puhul hoiab igaühem oma klooni, tühistatud future ja kätte heidetud käepide järel suletakse ikka viimase kandja poolt.
- `hio_fsblock::FsPool` käivitub `MacDriver::fs_pool` kaudu vajadusel. `submit` tagastab `FsFuture`-i, `submit_batch` tagastab sisendi järjekorra järgi sorteeritud `Vec<FsFuture<R>>`, nende väljund on `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ning `worker_qos` on jälgitamiseks.
- `FsOp` pakub `nop`-i, `callback`-i ning kirjelise ja puhi eluajaks garanteerivate ebaturvaliste konstruktorite `read_at` ja `write_at`. Future'i varajase hüljamise korral lühendatakse rõnga sloti tühistamise märgiga, hüljatud koormus parkitakse sloti kõrval, tuumaliiem vabastab seda sündmuste tühjenemisel.
- Tuum ja tööliiem vahel on kaks 256 sloti ühe tootja ja ühe tarbija rõngast, mõlemad indeksid hõivavad igaühest 128 baýti puhverjoone; tööliiem enne und ja tuumaliiem enne ukse helistamist teostavad mõlemad `SeqCst` aia, et vältida ARM64-il salvestuse ja lugemise ümberjärjestamisest ärkamise kaotamist. Tööliiem püüab toimingute paniku ja teavitab vea lõpetamist, et vältida rõnga sloti jäädavate kaotust.
- `MacDriver` teostab `FsDriver`-i: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, vaikne `file_drop`, ning `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwinil puudub `O_DIRECT`, `Cap::direct_io` on tõene; avamisel lülitatakse `F_NOCACHE` kaudu selle kirjelduse ühtlased puferdamispuhver välja, selle vihje keeldumine muudab avamise ebaõnnestunuks; `no_cache` proovib puhtalt puhvri sulgemist. Tavalised lugemine ja kirjutamine antakse töölõimele vastavalt `pread`-ina ja `pwrite`-ina, üksik pikkus ei ületa `i32::MAX`-i; `O_APPEND` käepide kasutab `write`-i, sest XNU viskab `pwrite`-l liitmissemantika maha.
- `file_sync` puhul `SyncMode::Data` ja `SyncMode::Barrier` läbivad `F_BARRIERFSYNC`-i, `SyncMode::Full` läbib `F_FULLFSYNC`-i; kui käik ei toeta vastavat käsku, lülitatakse tagasi `fsync`-ile. `fs_sync_dir` avab kausta `O_DIRECTORY`-iga ja teostab `F_FULLFSYNC`.
- `file_alloc` ümmardab esmalt `[off, off + len)` vahemiku `io_align` järgi väljapoole, siis varuu `F_PREALLOCATE` ja `F_PEOFPOSMODE` abil sihtpärani, nõuab esmalt pidevust, ebaõnnestumisel eemaldab pidevuse ja proovib uuesti; kui ümmardamine läheb `i64::MAX`-i maha, jäetakse esialgne vahemik vahemiku kontrolli otsustusele; esialgu piiridest väljas olev nõudmine tagastab kehtetu sisendi, ei toimu ringlõikumist.
- `F_NOCACHE` kaudu avatud kirjeldused ei läbi ühtlase puhvri, lugemine-kirjutamine pufrid ja failivahemikud peaksid jääma `io_align` piirile; puferi poolt garanteerib `hio_buf::AlignedBuf`, `file_advise` kasutab `F_RDAHEAD` lugeva eel-lugemise lülitust, `Advise::DontNeed` tagastatakse otse.

### MittemacOSi ristkompilatsioon

Mitte-macOS sihtudel ei koondata driveere, võrgu- ja failimooduleid, `platform` moodul puudub samuti, crate hoiab ainult tühja juure moodulit. Ülemine tööruum saab seetõttu Linux, Windows jms keskkondades läbi viia platavormseli kompilatsiooni ja kontrolli.
