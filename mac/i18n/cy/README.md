# hio_mac

Cefndiwr macOS amser rhedeg `hio`, wedi'i adeiladu'n uniongyrchol ar y rhyngwyneb `kevent64` o `kqueue`, yn darparu rheolaeth topoleg ac ansawr gwasanaeth, deffro croes-hilen, cyleiddiad barod sŵcys, TCP, UDP, sŵcys meudraen Unix a phol ffeiliau sy'n cael eu dechrau ar gais i gylch gweithredol un-crag.

Nid oes gan macOS `eventfd`, ac nid yw'n gwneud cais anghydlynol at sŵcys hefyd. Mae `hio_mac` yn defnyddio disgrifwr `kqueue` unigol i dal y cylch; mae cyflwyno, casglu a deffro pob un yn cydgrynhoi i'r un llwybr; ni ellir gyrru ffeiliau rheolaidd drwy `kqueue`, felly rhennir hynny i hilen y pol ffeiliau sy'n cael ei dechrau ar gais.

## Nodweddau craidd

- Cylch digwyddiadau perthnasyn unigol: mae cyflwyno, collido a gadael yn rhannu un `kqueue`; mae newidiadau yn cael eu rhoi i'r kernel mewn bachau o 128 ac yn darllen `EV_ERROR` atebion, gyda chyfrif uchaf batch digwyddiadau hefyd o 128.
- Barodolrwydd triggio mymryn: ar y ddefnydd cyntaf, mae `EVFILT_READ` a `EVFILT_WRITE` (`EV_CLEAR`) yn cael eu stocio dros dro, a'u cyflwyno mewn llun ar gylch `submit_wait` nesaf i gofrestru; yn y sefyllfa sefydlog, nid yw anfon a darllen yn cyflwyno newidiadau mwyach; mae'r rhwymyn llaw yn rhannu `hio_reactor::Sock` yr injan gyffredin, yn cysylltu'n uniongyrchol â choelud un-crag `Rc<SockReady>`, llwybr poeth heb lo. Ar lwyddiannus cyflwyno, mae `set_registered(true)` yn cael ei ysgrifennu'n uniongyrchol yn ôl y rhagen a ddefnyddiwyd, heb ddecodi `udata` na phrisu tabl; mae cost marcio'r hidlydd paru yn annibynol ar hyd y newidiad; mae'r rhagen a ddefnyddiwyd yn cael ei symud ymlaen gan gercwr `change_head`, heb symud y gornel mwyach. Pan gaiff y rhagen ei thori ym canol paru, mae'r paru yn aros ar y gweled a dim ond y cyfrif a ddefnyddiwyd yn cael ei dynnu; mae rhyddhau sŵcs yn dim ond gosod cerrig ffan ar ei newidiadau ac yn tynnu'r eitem ar y gweled gyfatebol, mae'r gornel yn cael ei chwasgu unwaith ar y cyflwyniad nesaf, heb ail-ghyfraddoli'r arwyddion eraill am bob sŵcs.
- Rhyddhau oedi wedi'i rhannu: pan gaiff disgrifwr a morthwyid ei gau, mae eitemau rhyddhau yn cael eu grwpio yn ôl y cylch sydd eu perthyn ac yn cael eu porio; ar bob cylch, dim ond grŵp y cylch cyfredol sy'n cael ei ddal, nid yw eitemau rhyddhau ar y gweled o gilgylchoedd eraill yn cymryd rhan yn y sganiad, a grwpiau cylchoedd a wnaeth golli'n cael eu rhyddhau'n unedig gan y hilen gyfredol cyn i'r crwn orffen.
- Tudalen sylfaenol ac aliniad addasu: mae bwffer swmp `getattrlistbulk` yn cael ei gylchdroi i fyny yn ôl `hio_buf::page_byte()`; mae'r ystod `F_PREALLOCATE` yn cael ei gylchdroi allan yn ôl `hio_buf::io_align()` (tudalen sylfaenol o leiaf 4 KiB), heb ystyried 4 KiB bellach fel maint tudalen Apple Silicon.
- Gadael rhwng llinellau: mae `MacWake` yn dal flag clir rhannol a `EVFILT_USER` a gofrestrwyd; pan mae'r cylch targed yn rhedeg, dim ond y flag sy'n cael ei newid; dim ond pan mae'r targed mewn cysgu neu ar fin cysgu caiff `NOTE_TRIGGER` fynd i mewn i'r kernel.
- Lleoli ansawr gwasanaeth: mae `MacTopo` yn parsio crannau perfformiad a chrannau effigion o `hw.perflevel*`, gan osod dosbarth ansawr gwasanaeth `pthread` wrth leoli, ac yn atodi awgrym cyfystyron cof Mach; mae'r cylch digwyddiadau yn cymryd `QOS_CLASS_USER_INTERACTIVE`, gall hilennau gweithwroc blocio gael `QOS_CLASS_UTILITY` drwy `background_worker_init`, pan gaiff y crwn gwrthod dim ond y dosbarth etifeddedig sy'n aros; mae dosbarth y gweithwroc pol disg yn cael ei archwilio'n hunan gan `hio_fsblock`.
- Pol disg dewisol: mae `hio_fsblock::FsPool` yn dechrau ar y gweithrediad ffeil cyntaf, mae hilennau gweithwroc yn cael eu cadw mewn crannau perfformiad gyda `QOS_CLASS_USER_INITIATED`, gan osgoi cost oedi deffro croes-clustwr ar derfyn cydlynol; mae'r craig a'r hilennau gweithwroc yn cyfathrebu drwy ddwy gylch un-cynhyrchydd-un-defnyddiwr wedi'u llinoli 128 beit, mae sbotiau'r cylch yn cael eu cyfyngu i linell cof unigol (`FsOp` ≤ 48 beit, `SubJob` a `DoneJob` ≤ 64 beit), a sbots `OpenPath` a `IovSet` sydd wrth galed yn cael eu dychwelyd i'r pol i'w aildddefnyddio.
- Dilenwiad cydlywodraethus: mae `Drop` `MacFile` a `MacSock` yn rhyddhau disgriflyddion a chofrestrion barudrwydd ar y heffordd galw trwy `file_drop` / `sock_drop` ddiofynol uniongyrchol, heb ddosbarthu tasg, ac nid yw'n dibynnu ar y dolen yn gweithredu.
- Tafelli nodweddion orthogonol: mae gan `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` eu giatiau eu hunain, a chyflwynir y primitifau cyfatebol yn ôl yr angen.

## Adael nodwedd

- Nodweddion gwag rhagosodedig: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (gan alluogi `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab` hefyd): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` yn rhannu'r tabl parodrwydd
- `tcp` (gan alluogi `net`, `hio_posix/tcp`, `hio_reactor/tcp` hefyd): gweithrediad `TcpDriver`, sefydlu cysylltiad `connectx`, anfon/derbyn fectoraidd, a derbyn pecynnau wedi'i reoli yn unol ag awgrym `kevent64_s::data`
- `idle` (gan alluogi `tcp`, `hio_posix/idle`, `hio_slab/idle` hefyd): `IdlePoll`, pôlwr `kqueue` untro preifat ar gyfer gwrando swp segur
- `udp` (gan alluogi `net`, `hio_posix/udp`, `hio_reactor/udp` hefyd): gweithrediad `UdpDriver`, anfon/derbyn swp, anfon/derbyn ECN, dilysu cyrchfan socedau cysylltiedig
- `uds` (gan alluogi `net`, `hio_posix/uds`, `hio_reactor/uds` hefyd): `UdsDriver`, `UdsHandlePassDriver` (trosglwyddo atomig o handlau lluosog `SCM_RIGHTS`)
- `fs` (gan alluogi `hio_fsblock`, `hio_posix/fs` hefyd): `MacFile`, `FsOp`/`FsPool` `hio_fsblock`, y pecyn llawn o ffeiliau anghydamserol a `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (gan alluogi `hio_posix/fs`, `hio_fsblock` a `hio_slab` hefyd): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pibell) a `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); mae sganiau cyfeiriaduron a thablau mowntio i gyd yn cael eu gweithredu ar y pwll disg
- `shm` (gan alluogi `hio_posix/shm` hefyd): `ShmDriver` a `MacShm` (`shm_open` + `mmap`)
- `proc` (gan ymlagor `hio_posix/proc` hefyd): `ProcSpawnDriver` (etifeddiaeth rhestr wen `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (gan ymlagor `hio_posix/tty` hefyd): `TtyDriver` a `MacRawGuard`
- `signal` (gan ymlagor `hio_posix/signal`, `parking_lot` a `hio_slab` hefyd): `SignalDriver` a `MacSignal` (`EVFILT_SIGNAL`)

Pan fydd `fs` a `tcp` yn cael eu hymlagor ar yr un pryd, mae `MacDriver` hefyd yn gweithredu `SendFileHost` a `SendFileDriver`, gan anfon cyfnodau ffeil i soced drwy `sendfile` Darwin.

## Dosbarthiad ffeiliau

- `src/lib.rs`: trefnu modwlau, adael nodwedd a chynhesiad cyhoeddus gwreiddyn crafft.
- `src/tune.rs`: deilliad pur annibyn ar y platfform: mapio dosbarth ansawr gwasanaeth, amser terfyn aros wedi'i rhundir i'r cloc, rhundir ystod `io_align` a chwymp yn ôl archwilio, gellir ei brofi mewn uned ar weinydd gwledig Darwin.
- `src/topo.rs`: parsio topoleg a lleoli ansawr gwasanaeth `MacTopo`, archwilio tudalen sail a pŵer isel, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: flag clir rhannol a gweithredu gadael `EVFILT_USER` o `MacWake`。
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` a dolen ddigwyddiadau `kevent64`, a `ReactorInner` sy'n rhannu'r cyflwr parod; mae'r rhestr storio dros dro yn defnyddio cyrchwr `change_head` a marciau beddrod i ddileu symud pob soced fesul un, mae `compact_dead_change` yn cywasgu ar unwaith ar y cyflwyniad nesaf, mae rhyddhau a newidiadau i ddiddordeb ysgrifennu yn mynd i `hio_slab::DeferQueue`, ac mae'r cofrestriadau gwagio ategol yn ailddefnyddio `hio_posix::aux`.
- `src/watch.rs`: gweithrediad `WatchDriver` ar gyfer gwylio cyfeiriaduron, gadael prosesau a disgrifyddion noeth; mae'r tabl slotiau yn ailddefnyddio `hio_slab::GenSlab`, mae tocynnau gwylio yn cadw'r marc watch yn y bit uchel, ac mae dolenni cau yn mynd i'r ciw oedi `DeferQueue`.
- `src/net.rs`: gweithrediad `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, a chyrradd `NetDriver` / `NetStdDriver` i'r injan gyffredin.
- `src/tcp.rs`: anfon ymlaen `TcpDriver`, cysylltu â `connectx`, gweithrediad `SendFileHost` (un `sendfile`, uchafswm `u64::MAX`) ac anfon `writev` gwasgaredig `StreamVecHost`.
- `src/udp.rs`: cyrradd `UdpDriver` a prosesu llun `recvmsg_x`/`sendmsg_x` gyda `UdpBatchHost` a gwymp yn ôl fesyn.
- `src/uds.rs`: cyrradd `UdsDriver`; mae cyfeiriadau meudraen Unix, cysylltu a chasglu llwybrau hen yn cael eu darparu gan yr injan gyffredin a `hio_posix::uds`.
- `src/fs.rs`: llaw anweledig `MacFile`, rhwymyn `FsBlockHost`, cyrradd `FsDriver` a `SendFileDriver`; mae `file_alloc` yn rhundir yr ystod yn ôl `io_align` cyn ei rhoi i'r pol disg, mae'r pol disg a gweithrediadau ffeil cyffredin yn dod o `hio_fsblock`, mae help ffeil POSIX yn dod o `hio_posix`.
- `src/fs_bulk.rs`: sganiad llun `getattrlistbulk` a darllen gwybodaeth cyfaint gan `FsBulkDirDriver`; mae'r byffer llun yn cael ei rhundir uwch yn ôl y tudalen sail.
- `src/fs_ext.rs`: darllen a ysgrifennu gwasgaredig, cloiau ystod, dolenni a stampiau amser `FsExtDriver`.
- `src/net_ext.rs`: tiwnio socedi, gwyliad heb fwyta a datagramau gwasgaredig `NetExtDriver`.
- `src/uds_pass.rs`: trosglwyddo llawer o ddolenni drwy `SCM_RIGHTS` a `MAX_PASS_FD`.
- `src/mount.rs`: sblais o'r tabl mowntio drwy `EVFILT_FS` + `getfsstat` a chyfuno gwahaniaethau (gan ailddefnyddio `hio_trait::diff_mount_li`; nid yw newidiadau yng nghapasiti gweddilliol a chyfanswm yn cyfrif fel ailfowntio); mae slotiau dolenni yn ailddefnyddio `hio_slab::GenSlab`, ac mae maint bloc, cyfanswm capasiti a chapasiti sydd ar gael yn dod yn uniongyrchol o `statfs`; cofrestrir y hidlydd cyn y sblais gyntaf, ac mae'r sblais a `pathconf` ill dau'n cael eu gweithredu ar y pwll disg.
- Mae `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` a `tcp.rs` yn cwmpasu dadansoddiad y targed ar gyfer cyflwyno cofnodion dros dro, y tabl parod, canfod platfform, cadarnhad signal, a rhyddhau â oedi a chau delwyr; mae profion integreiddio fel `tests/net_ready.rs` yn y gwraidd `tests/`.
- `examples/wake_cancel.rs`: arddangos gadael rhwng llinellau, hollt arafol, cyflwyno dros ben ac adennym gwaith.

## Defnydd a rhyngwynebau

Mae'r enghraifft lawn redegadwy ganlynol yn cyfateb i [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Deffro croes-hilen, gwaddo ategol a storiad cyflwyno ar un cylch digwyddiadau macOS.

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

  /// Amser y gall y gollongydd weithredu yn y demo.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Gofod rhwng dau ddeffro gan y gollongydd.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Terfyn byr oed yn ôl i orffen y demo.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Nifer eitemau a gynnig gan y cynhyrchydd ar bob deffro.
  const ITEM_CNT: usize = 3;

  /// Ffynonellau ategol sy'n cael eu gwaddo cyn ac ar ôl pob aros yn y cylch.
  struct DrainHook {
    /// Nifer eitemau a gynnig gan y cynhyrchydd ond heb eu rhyddhau gan y cylch eto.
    pending: Arc<AtomicUsize>,
    /// Nifer eitemau a rhyddhawyd gan y gwyliwr hwn yn olyniant bywyd y cylch.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Rhedwch y demo.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Nid yw macOS yn gallu cadw id hilen, felly wrth leoli caiff dosbarth ansawr gwasanaeth y craig a ddewisodd ei gofyn,
    // ac yn atodi awgrym cyfystyron cof Mach ei ochr.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Dim ond gyferbyniad gwan mae'r cylch yn ei gario, mae'r ffynhonnell yn rheoli ei olyniant bywyd ei hun.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Nid yw hilennau rhagorol y system weithredu yn caru'r cylch, felly dim ond codi cyfrif deffro,
    // a chynnig gwaith i gwaddo ategol.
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
    // Mae deffro sy'n cyrradd cyn i'r cylch ailosod i fod yn oedyn, dim ond yn gadael i'r cylch nesaf fod yn
    // sganiad heb flocio, felly mae'r gollongydd yn deffro'n barhaus, nes cael casglu digwyddiad deffro'n wirioneddol.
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

    // Nid yw'r adeilad sylfaenol yn storio unrhyw newidiadau crwn, felly nid yw golchi'n cyflwyno dim.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Mae aros rhoddig yn dychwelyd ar ôl i'r timer gynhyrchu hyd yn oed os nad yw wedi gorffen.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Mae adfer oedyn yn rhyddhau byfferau a adawyd gan derfyn wedi'i gwaddo.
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

### Gyrrwr sylfaenol a gadael rhwng llinellau

- Mae `MacPlatform` yn gweithredu `Platform`, mae `probe_topo` yn dychwelyd `MacTopo`, mae `new_driver` yn creu `Rc<MacDriver>` wedi'i ffinio at y hilen gyfredol a `MacWake` sy'n gallu cael ei basio croes-hilen, ac yn gwn yn gobeithio gosod y hilen gyfredol i `QOS_CLASS_USER_INTERACTIVE`. Mae `MacDriver::new` yn gymharol ar gael; mae `new_with_tick` yn derbyn cloc aros yn uniongyrchol.
- Mae `MacDriver` yn gweithredu `IoDriver`, yn darparu `flush_submit`, `submit_wait`, `reclaim_idle` a `local_wake`. Mae `submit_wait(None)` yn aros nes gorffen, deffro neu signal, mae `Some(d)` yn cyfyngu hyd yr aros; ar ôl gosod cloc, mae aros annilys yn cael ei rhundir uwch i'r cloc hwnnw, nid yw cloc heb ei osod neu aros sero yn cadw'r hyd gwreiddiol, mae amser terfyn yn fwy na `i32::MAX` eiliad yn cael ei dorri.
- Mae gan `MacDriver` hefyd `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` a `register_aux_drain`. Ar ôl gychwyn `net`, mae `ready_live_cnt` a `ready_seg_cnt` ar gael; ar ôl gychwyn `fs`, mae `fs_pool_started` a `fs_pool` ar gael.
- Mae `AuxDrain::drain` yn dychwelyd nifer y mynegion a broseswyd yn y tro cyfredol. Mae `submit_wait` yn hollt unrhyw fynhonnau a gofrestrwyd unwaith cyn cysgu ac unwaith ar ôl dychwelyd, felly nid oes angen aros am ddyfynnu i'r mynegion a rwymo gan y llinell grafft; mae mynegion eraill llinellau yn cyrraedd gyda'r gadael.
- Mae `MacWake` yn gweithredu `RemoteWake`, gellir galw `wake` ar unrhyw linell。Ar ôl cau'r darpar, mae'r galw yn operation wag; pan mae'r cylch targed yn rhedeg, dim ond y flag rhannol sy'n cael ei osod; dim ond pan mae'r targed yn ffôn yn achosi `EVFILT_USER`。

### Archwilio topoleg a chloc

- Mae `MacTopo` yn gweithredu `Topology`, yn darllen `hw.nperflevels` a `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, yn labelu lefel sero fel grafft perfformiad a'r gweddill fel graffteau core; pan nad oes y coeden honno, yn gorchwilio at `hw.logicalcpu`, `hw.ncpu` a `hw.physicalcpu`。
- Mae `pin_current` yn gosod `QOS_CLASS_USER_INTERACTIVE` neu `QOS_CLASS_UTILITY` yn ôl math y grafft, ac yn ysgrifennu label perthynedd cyflenwedd gyda `thread_affinity_policy`; mae `pin_verify` yn darllen y strategaeth perthynedd, ac os na all y kernel archwilio, mae'n defnyddio awgrymiad gwasanaeth y llinell gyfredol.
- Mae `probe_page_byte` yn darllen `hw.pagesize` yn gyntaf, ar fethiant mae'n ôl i `hio_buf::page_byte()`, yna yn ôl i 4 KiB; mae `probe_low_power` yn dim ond darllen `HIO_LOW_POWER`, os yw'n absennol neu `0` mae'n `false`, ni chaiff pŵllio'ch bwy ei gychwyn yn anghywir oherwydd methiant archwilio.
- Mae `profile_env` yn cyfuno tudalen sail, pŵer isel a rhagosodiadau i `ProfileEnv`; nid oes gan macOS NUMA na cgroup, mae'r ddwy bwynt ar gau.
- Gellir pasio `background_worker_init` yn uniongyrchol i `hio_exec::BlockingCfg::with_worker_init`; wrth greu `MacDriver`, gyda'r un uned sylfaenol mae'r hilen gyfredol yn cael ei osod i'r dosbarth rhyngweithiol. Mae'r ddwy yn defnyddio `pthread_set_qos_class_np` i osod y hilen gyfredol, ar fethiant dim ond dosbarth etifedded sy'n cael ei gadw.
- Mae `MacClock` yn gweithredu `Clock`, mae `now_ns` a `mono_now_ns` pob un yn darllen `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`。Cynhyrchir y cloc hwn gan commpage, nid mae samplu yn mynychu galw system, ac mae'n aros yn unffurf oherwydd oes y broses。
- Mae modwl `platform` yn bodi ar gynydd macOS yn unig, mae `IS_NATIVE` bob amser yn wir.

### Tarddfannau addasu goffer

- Mae maint tudalen yn seiliedig ar `hw.pagesize`, mae `io_align` yn cymryd `max(4 KiB, page_byte)`; felly mae tudalen 16 KiB Apple Silicon yn cyfyngu byfferau I/O uniongyrchol a'rstodau rhagalluo ar yr un pryd.
- Mae'r cylch digwyddiadau yn cadw aros manwl y galwyr yn rhagosodedig; pan gaiff cloc annilys ei basio drwy `new_with_tick`, mae amser terfyn rhoddig yn cael ei rhundir uwch i'r cloc hwnnw, mae amser terfyn sero dim ond yn gwneud sganiad heb flocio unwaith.
- Mae crannau P/E yn cael eu pennu gan `hw.perflevel*`, pan fo'n absennol mae'r holl yn ôl i gannau perfformiad; mae'r cylch digwyddiadau yn cymryd y dosbarth rhyngweithiol, gall hilennau blocio gosod y dosbarth offeryn, gellir i gosod yn methu'n ddiogel wrth weithredu, mae hilennau â chraig gysylltiedig yn cadw dosbarth eu craig.
- Mae pŵer isel yn cael ei ddatgan gan y dechryno drwy `HIO_LOW_POWER` (dim wag ac yn fwy na `0` sy'n gychwyn); ar ôl gosod, mae'r amser rhedeg yn gorfodi `Interrupt` a chau NAPI, nid yw'r cefndiwr macOS yn rhagwyrdo statws y batri ei hun.

### Sŵc cyffredinol a chyflenweddau

Angen adael y nodwedd `net`.

- Mae `UnboundSock` yn casáu pherthnasyn sydd heb ei chysylltu â chylch, yn gweithredu `AsRawFd` a `AsFd`, gellir gweld teulu protocol a math gyda `domain`, `sock_type`, ac yn cael ei symud gan werth rhwng graffteau.
- Mae `MacSock` yn sŵc a archifodd gan gylch, sy'n darparu `raw_fd`, `domain`, `sock_type` a `AsRawFd`。Nid yw'r math hwn yn gellir ei basio rhwng llinellau; wrth ddadseilio, caiff y slot parod ei atgyfnerthu。
- Mae `MacBufPool` a `MacManagedBuf` yn enwau math ar gyfer `hio_buf::ManagedBufPool` a `ManagedBuf` yn y drefn honno, ac maent yn rhannu'r un gweithrediad â backendiau eraill. Mae'r pwll yn darparu `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` a `mapped_byte_cnt`; mae'r bwffer yn darparu `len`, `cap`, `is_empty`, `class`, `as_slice`, ac yn gweithredu `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` a `SetLen`.
- Mae `MacDriver` yn gweithredu `NetDriver`, gan ddarparu `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` a `sock_drop` rhagosodedig. Mae disgrifwyr newydd yn cael eu gosod yn unffurf fel rhai anghyfyngol, gyda `FD_CLOEXEC` a `SO_NOSIGPIPE`, ac yn ôl `SockCfg` yn cael eu cymhwyso ar gyfer ailddefnyddio cyfeiriad, `TCP_NODELAY`, byfferau derbyn ac anfon, a `IPV6_V6ONLY`. Yn ogystal mae `suspend_sock` a `resume_sock`: pan yn segura heb ei ddefnyddio, dim ond hidlydd y brif ddolen sy'n cael ei dynnu a chedwir y deliwr a'r slot parod; wrth ddadsaethu, mae'n ailgysylltu yn ei le heb ailfabwysiadu nac ailddyrannu cyflwr parod.
- Mae codi cyfeiriad yn ysgrifennu i `sin_len` neu `sin6_len`; wrth ddechrydu, dilysir yn gyntaf bod y hyd yn ddigonol i orchuddio teulu cyfeiriad a'r amrywiad cyfatebol, yna caiff meysydd eu darllen.

### Trosglwyddo TCP a anfon ffeil

- Ar ôl adael y nodwedd `tcp`, mae `MacDriver` yn gweithredu `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`。
- Mae `tcp_connect_with` yn galw `connectx` i anfon y pecyn cyntaf gyda'r SYN; pan fydd y cnewyllyn yn gwrthod, mae'n taflu'r gwall hwnnw'n syth i fyny yn lle ceisio eto trwy `connect` arferol a gorchuddio'r rheswm gwreiddiol. Ar ôl cwblhau'r cysylltiad async, defnyddir `SO_ERROR` i wahaniaethu rhwng llwyddiant a gwrthodiad.
- Mae anfon/darllen fector yn defnyddio `readv` a `writev`; hyd at 16 `iovec` ar y stack, yna symud i'r tro a chyfyngedig gan `IOV_MAX`. Nid oes llwybr zero-copy ar Darwin ar gyfer `tcp_send_zc`, yr un peth â `tcp_send`.
- Mae `tcp_recv_managed` yn darllen gwybodaeth beit a gario gan digwyddiad parod, pan fo'n angen defnyddio `FIONREAD` a `MSG_PEEK` unwaith i ddilysu, yna'n poeri bloc pool maint lleiaf yn ôl y gwybodaeth; pan fo'r gwybodaeth yn anafal, caiff y bloc pool ei atgyfnerthu ac ail-cysgu.
- Pan fydd `fs` a `tcp` ill dau yn cael eu galluogi, mae `MacDriver::send_file_fd` yn cadw'r mynediad disgrifydd noeth, gan anfon y tu mewn drwy'r sgerbwd a rennir `send_file_range`; mae `SendFileDriver::send_file_raw` yn dadansoddi'r deliwr ffeil yn ddisgrifydd ac yna'n mynd drwy'r un mynediad. Mae'r dilysu, y cefnu ar y did ysgrifennadwy, a'r dosbarthu gwallau yn hio_reactor, dim ond un waith y mae'r crate hwn yn gwneud `sendfile`: mae'n trosglwyddo'r gweddill mewn un tro (`SendFileHost::TRANSFER_MAX` yw `u64::MAX`), ac mae Darwin, hefyd pan fydd `EAGAIN` neu ymyrraeth signal, yn ysgrifennu'n ôl y nifer o feitiau sydd eisoes wedi symud ymlaen, a ddefnyddir fel y symudiad ar gyfer y cam hwn gan y sgerbwd.
- Mae hyd sero yn dychwyl `Ok(0)` cyn cael ei dal: bydd `sendfile` yn ei ddarllen fel anfon i ben y ffeil. Pan fo hyd mwy na sero, os yw'r gwrthwedd yn eithaf y cyfyngiad uchaf `off_t`, adroddir `InvalidInput`; mae'r cyfnod yn cael ei ddoi ar `off_t::MAX`, ac nid yw'n droi'n ôl i wrthwedd negatif; ail-ddarllenir y disgrifiwr targed ar ôl pob aros, ac mae llawr sydd wedi cau yn dychwyl `EBADF` cyn galw'r cenhedr.

### Prosesu batch UDP a ECN

Angen adael y nodwedd `udp`.

- Mae `MacDriver` yn rhoi gweithrediad i `UdpDriver`, gan gynnwys gosodiadau cydamser (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), derbyn ac anfon un pecyn ac mwyegau anghydamser (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) a llwybr cyflym heb blocio (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Mae uchafswm mwyeg yn cael ei bennu gan gallu'r mwyeg. Mae `recvmsg_x` a `sendmsg_x` yn cael eu datrys drwy `dlsym(RTLD_DEFAULT, ...)` ar y gweithlenni cylch sy'n eu cadw ar eu defnydd cyntaf ac eu storio mewn uned lleol y gweithlenni, felly nid yw mewnbwn mwyegau'n darllen newidynnau atomig; pan fo symbol yn absennol neu'n dychwyl `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, adlewchir pecyn wrth ychydig o `recvmsg` a `sendmsg`. Gall cyfansoddiad marfod gosod `HIO_MAC_UDP_NO_MSG_X` i orfodi'r llwybr adlewch, a darlennir y newidyn a'r symbol unwaith gyda'r gweithlenni cylch.
- Mae `udp_send_connected` a `try_send_connected` yn gadael yr cyfeiriad targed allan ar setio sydd wedi'i gysylltu, i osgod i XNU wrthod cyfeiriad explicid gyda `EISCONN`; mae `udp_recv_connected` a `try_recv_connected` yn gadael y cyfeiriad gwreiddiol allan a dim ond yn dychwyl nifer y bytiau, yn cyfateb i semanteg y cenhedr sydd wedi'i gysylltu.
- Mae `MsghdrX` wedi'i ddatgani yn ôl `struct msghdr_x` XNU, mae gwrthdarn cyfnod cynllunio yn ffonio pob newidyn cyfeiriad y `msghdr` cyhoeddus a maint a alinio cyffredinol i'r strwythur hwnnw.
- Mae'r derbynydd yn darllen dosbarth llif pob pecyn drwy `IP_RECVTOS` neu `IPV6_RECVTCLASS`, yn cymryd y ddau bit isaf fel codpwynt ECN; mae `set_tos_ecn` yn ysgrifennu i `IP_TOS` a `IPV6_TCLASS` yn wahanol。
- Mae anfon batch sŵc cysylltiedig yn ddefnyddio `getpeername` i darllen yr ogwydd a'i chymharu pecyn-wr-pecyn; pan na fydd yn cyfateb, caiff `EISCONN` ei hadnabod, i atal `sendmsg_x` rhag anwybyddu'r cyfeiriad targed yn dawel ar y llwybr cysylltiad cyflym.
- Mae `set_gro` yn derbyn y cais ond yn gweithredynghymeri; mae `gso_max_seg` yn dychwelyd 1; mae `udp_send_gso` yn rhoi pob segment fel datagram annibynnol i'r galw batch.

### Sŵc ardal Unix

Angen adael y nodwedd `uds`.

- Mae `MacDriver` yn gweithredu `UdsDriver`, gan darparu `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`。
- Rhaid i'r llwybr fod yn llwybr system ffeil nad yw'n wag: caiff enwau hollweddol gyda'r byt cyntaf NUL eu cymryd, mae NUL mewnol a llwybr gyda NUL terfynol sydd yn fwy na hyd `sun_path` yn gwneud gwall hefyd; wrth godi, caiff `sun_len` ei ysgrifennu, gyda'r hyd yn gorchuddio teulu cyfeiriad, llwybr a NUL terfynol.
- Pan gaiff `uds_bind` `EADDRINUSE`, mae'n ymdrosgynhaws gyda phrofiad datagram at y llwybr hwnnw: dim ond eitemau hen sy'n dal yn ffeil sŵc a'n dychwelyd `ECONNREFUSED` a gaiff eu dileu ac ailgeisio; mae gwrandoeg gweithredol, ffeiliau arferol, cyfeiriadau a gysylltiadau symbolig yn aros fel maent.

### Rhyddhau oedi ar lawri

- Mae lawri gwylio cyfeiriadau ac gwylio montio yn cael eu dadlunio pan fo cyflwch y cylch yn cael ei fentio, gan roi'r slot ac y disgrifiwr i'r ciw oedi lleol gweithlenni `hio_slab::DeferQueue`, ac mae'r cyfnod nesaf o `submit_wait` yn eu cau; mae'r disgrifiwr yn aros atgofedig hyd nes bod `EV_DELETE` wedi cwblhau, i osgod dileu gwylydd newydd sy'n ailgyrch yr un symbol disgrifiwr.
- Mae `MacSignal` yn cael ei dadlunio pan fo cyflwch y cylch yn cael ei fentio, gan rholi'r slot a marcyn generation i'r ciw oedi lleol gweithlenni, ac mae'r cyfnod nesaf o `submit_wait` yn cwblhau rhyddhau'r slot, `EV_DELETE` a lleihau cyfrifon arm lefel proses; pan fo'r cylch yn cau, gollir elwennau'r ciw sydd wedi aros ar y cylch hwnny yn uniongyrchol, gan mai dyluniad cau sydd wedi gwerthwyo hynny yn gyson.
- Pan fo cilyn rhyddhau sŵcs yn wag mae'n anghydnod y gwymp i lawr gyferbyniad gwan a chymhariaeth perchennog, nid yw cylchoedd oedyn yn talu'r cost honno eto.
- Mae `MacDirWatch` yn cynhyrchu digwyddiadau mudrwydd ar lefel y cyfeiriadur yn unig (`name` yn wag, dim neilltuadur stac), ac mae'r galwyr yn cydweithio â `FsBulkDirDriver` i ail-sganio; nid yw `EVFILT_VNODE` XNU yn darparu enwau ffeiliau is-dosbarth, felly nid yw'r llawes yn cadw llwybr nac yn cario cyflwr snapshot chwaith. Pan fo tanysgrifio i `RENAME` yn unig, tanysgrifir hefyd i `NOTE_WRITE` y cyfeiriadur; o ganlyniad, pan fydd cofnod o fewn y cyfeiriadur yn cael ei ailenwi, cynhyrchir hysbysiad ail-scanio `RenameTo` unigol ag enw gwag.
- Caiff `getfsstat` y tabl mowntio a `pathconf` pob pwynt mowntio eu rhoi i `MacDriver::fs_pool`; ni fydd galwadau blocio ar fentrau rhwydwaith neu fentrau allanol cysgolledig yn rhwystro'r thread cylch digwyddiadau.
- Mae gwylio mowntio yn cofrestru `EVFILT_FS` yn gyntaf yn `mount_watch_open`; pan ddelir `mount_watch_next` am y tro cyntaf, dim ond y llinell sylfaen a sefydlir. Yn y cylchoedd dilynol, glanhir `dirty` yn gyntaf, yna tynir snapshot newydd i gyfuno gwahaniaethau, ac os nad oes newid y caiff y gwylio ei osod ar ymligiad. Os cyrraedd hysbysiad yn ystod y snapshot, bydd y cylch nesaf yn cael ei ddeffro ar unwaith yn hytrach na'i fwrw i ffwrdd. Ar yr un llawes, rhifir snapshotiau ar gyfer arosion cyfochrog yn ôl drefn eu cyflwyno; caiff snapshotiau hen a gafwyd yn ôl ar ôl adfer snapshot diweddarach eu taflu, heb adael i'r llinell sylfaen fynd yn ôl.
- Ar gyfer arosiadau cyfeiriadur, cofrestir waker yn ôl tocyn yr arosiad: mae'r cyntaf yn cael ei ymgorffori'n uniongyrchol, ac dim ond pan fydd cystadleuaeth yn codi y defnyddir `GenSlab<Waker>` yn fudr; wrth ganslo, dim ond cofrestriad eich hun y caiff ei dynnu. Pan fydd digwyddiad yn deffro, caiff pob arosiad byw ei ddeffro, ac mae `pending` yn dal i gael ei gymryd gan un arosiadwr yn unig; ar gyfer slotiau arosiadau mowntio, cofrestir `WaitSet` yn ôl yr arosiadwr, ac wrth arosiadau cyfochrog a chanslo, dim ond cofrestriad eich hun y caiff ei dynnu.
- Mae `dir_watch_close` a `mount_watch_close` yn gwirio a yw'r ddelw yn perthyn i'r perchennog cywir; os caiff ei galw ar draws `MacDriver`, mae'n dychwelyd `InvalidInput`; mae delw a ddefnyddiwyd yn dal i gael ei ryddhau gan ei gylch perchennog wrth ddadfeilio.

### Gweithrediadau ffeil a pool disg

Rhaid galluogi nodwedd `fs` neu `watch`; mae sganio dosrwyd a thabl mowntio `watch` yn ail-ddefnyddio'r un pwll disgl.

- Mae `MacFile` yn darparu `raw_fd`, `AsRawFd` a `Debug`。Caiff y perthnasyn ei gadw fel `Rc<OwnedFd>`, mae gweithrediadau ar y llwybr yn dal eu hatgopau, ac ar ôl cancel future a goll y darpar, caiff y cynhaliwr olaf yn dal ei gau。
- Mae `hio_fsblock::FsPool` yn cael ei dechrau ar gais gan `MacDriver::fs_pool`. Mae `submit` yn dychwelyd `FsFuture`, mae `submit_batch` yn dychwelyd `Vec<FsFuture<R>>` wedi'i drefnu yn ôl trefn y mewnlan, mae eu hadolygiad cyffredin yn `(FsOutcome, R)`; defnyddir `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` a `worker_qos` ar gyfer arsyl.
- Mae `FsOp` yn darparu `nop`, `callback`, ac adeiladwyr anffurfiannol `read_at`, `write_at` sy'n gofyn i'r alwyr sicrhau bod y perthnasyn a'r cyflenwedd yn goroesi。Pan fo'r future wedi'i golli'n barod, mae flag cancel slot y cylch yn byrhau; mae'r gwarchod a gollir wedi'i osod wrth y slot, ac yn cael ei ryddhau gan y llinell grafft wrth hollt digwyddiad cwblhau。
- Rhwng y grafft a'r llinell waith mae dau gylch un-crefyddwr un-frynedd o 256 slot, pob un o'r ddau gysylltwyn yn cymryd llinell cyflenwedd 128 beit; cyn i'r llinell waith fynd i gysgu a chyn i'r grafft droi'r bell, mae `SeqCst` rhew i'w gyflawn, i atal ailaddasu storio a chwylio ar ARM64 rhag colli'r gadael. Mae'r llinell waith yn dal panic gweithred ac yn cyhoeddi cwblhau gwall, i atal slot y cylch rhag gollwng yn barhau.
- Mae `MacDriver` yn gweithredu `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` rhagosodedig, ac `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Nid oes gan Darwin `O_DIRECT`, mae `Cap::direct_io` yn wir, wrth agor mae côf byffer unedig y disgrifwr yn cael ei cau gyda `F_NOCACHE`, gwrthod yr awgrym hwnnw fyddai'n methu agor; mae `no_cache` dim ond yn gwn yn gobeithio cau'r côf. Mae darllen ac ysgrifennu arferol yn cael eu rhoi i hilennau gweithwroc trwy `pread` a `pwrite` yn annibynnol, hyd unigol yn fwy na `i32::MAX`; mae llaw gyda `O_APPEND` yn defnyddio `write` yn lle hynny, oherwydd bod XNU yn cael ei semegoleg ychwanegu wedi'i chod ar `pwrite`.
- Mae `SyncMode::Data` a `SyncMode::Barrier` yn `file_sync` yn mynd i `F_BARRIERFSYNC`, mae `SyncMode::Full` yn mynd i `F_FULLFSYNC`; pan nad yw'r tom wedi'i gefnogi'n gytunddymau, caiff gorchwilio at `fsync`。Mae `fs_sync_dir` yn agor y cyfeiriad gyda `O_DIRECTORY` ac yn gweithredu `F_FULLFSYNC`。
- Mae `file_alloc` yn rhundir `[off, off + len)` allanol yn ôl `io_align` yn gyntaf, yna'n defnyddio `F_PREALLOCATE` a `F_PEOFPOSMODE` i wrthod i diwedd y targed, yn gofyn am gysondeb yn gyntaf, ar fethiant yn codi cysondeb a phrofi eto; pan fo'r rhundir yn gorwedd ar `i64::MAX` mae'r ystod wreiddiol yn cael ei chadw i benderfyniad gwerthusiad ystod, mae cais a oedd eiswes yn gorwedd yn dychwelyd mewnlan annilys, dim o amgylch.
- Nid yw disgrifwr a agorwyd trwy `F_NOCACHE` yn pasio côf unedig, dylai byfferau darllen/ysgrifennu ac ystod ffeil fod ar ffiniau `io_align`; mae ochr y byffer yn cael ei gwirdd gan `hio_buf::AlignedBuf`, mae `file_advise` yn defnyddio `F_RDAHEAD` i newid rhuddiant dyluniadol, mae `Advise::DontNeed` yn dychwelyd yn uniongyrchol.

### Adeiladu croes nad yw'n macOS

O dan targed yn macOS, nid yw modiwlaidd gweithredwr, rhwyd a ffeil yn cael eu cyfieithu, nid yw'r modiwl `platform` yn bodoli naill ai, mae'r crate yn dim ond cadw'r modiwl gwreiddiol wag. Felly gall gweithle uwch gyflawni cyfieithu a gwerthusiad croes-fformat mewn amgylcheddau Linux, Windows ac eraill.
