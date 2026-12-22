# hio_mac

Cúl-ghné macOS do threorú hio, curtha i bhfeidhm go díreach ar an gcomhéadan `kevent64` de `kqueue`, ag soláthar do chiorcal rith aon-chluach: bainisteacht toipeolaíochta is cáilíochta seirbhíse, arbháil idir-sneachta, gléaslán réidh socket, TCP, UDP, soccais ceannais Unix agus pull comhaid a chuirtear ar siúl ar dhíothú.

Níl `eventfd` ag macOS, agus ní féidir seoladh asionach a thosú ar shoccais. Iolraíonn `hio_mac` an ciorcal le haon eascribir `kqueue`; tagann seoladh, bua is arbháil le chéile ar an mbealach céanna; ní féidir comhaid ginearálta a thiomáint le `kqueue`, tugtar iad chuig sneachtaí an phulla comhaid ar dhíothú.

## Príomhghnéithe

- Lúb imeachtaí aon-tuairisceora: úsáideann aighneacht, baint agus múscailt an `kqueue` céanna; seoltar athruithe chuig an eithne i mbaisc 128 agus léitear admháil `EV_ERROR`, agus is é 128 an uasteorainn chéanna do bhaisc imeachtaí.
- Réidhecthecht imeáin: ar an nglacadh chéad uair, gléasaítear `EVFILT_READ` is `EVFILT_WRITE` (`EV_CLEAR`), agus clárítear iad i mbaic leis an gciorcal eile de `submit_wait`; ní sheolann gnothaíocht iisteach/amach sa staid choinneach athrú níos mó; roinneann an tscamall láimhseáin `hio_reactor::Sock` an innil chomhroinnte, ceangailte go díreach le gléaslán aon-chluach `Rc<SockReady>`, gan slat ar an mbealach te. Tar éis seolta rathúil, scríobhann sé `set_registered(true)` go díreach de réir an réamhfhíric taitnithe, gan `udata` a dhíchódú ná táscaire a lorg; ní bhraitheann costas comhartha an chnagadóra péaraithe ar fhaid an athraithe; aistítear an réamhfhíric taitnithe ag an gcomharthóir `change_head`, gan an t-eaball a bhogadh a thuilleadh. Nuair a ghearrtar an réamhfhíric in aice láir an phéire, fanann an péir sin ar feabhas agus díolann sé líon taitnithe amháin; ní thugann scaoileadh socket ach cloch mháire ar a chuid athruithe agus bainionn sé na haicmí ar feabhas a oireann, comhbhrúnn an t-eaball uair amháin ag an seoladh eile, gan athshocrú eile ar na réamhghlúinéaráin in aghaidh gach socket.
- Scaoileadh moillithe eangalta: nuair a dhúnann an ciorcal atá iompartha ag an eascribir in úsáid, grúpaítear na leideanna scaoilte de réir a gcuid ciorcal úinéara; ní ghlacann gach ciorcal ach a ghrúpa féin, ní ghlacann leideanna scaoilte eile le scannál, agus scaoiltear grúpaí ciorcal imithe go díreach ag an tsneachta seo sula gcomhlánóidh an núicléas é.
- Oiriúnú leathanach bunúsach agus comhthreomhachta: déantar buifeach bainistíochta `getattrlistbulk` a shlánú suas de réir `hio_buf::page_byte()`; déantar réimse `F_PREALLOCATE` a shlánú amach de réir `hio_buf::io_align()` (leathanach bunúsach nach lú ná 4 KiB), agus ní mheastar a thuilleadh 4 KiB mar mhéid leathain Apple Silicon.
- Múscailt tras-snáithe: coinníonn `MacWake` bratach dúisithe chomhroinnte agus `EVFILT_USER` cláraithe; nuair a bhíonn an lúb sprice ag rith ní athraítear ach an bhratach, agus ní théitear isteach san eithne le `NOTE_TRIGGER` ach amháin nuair a bhíonn an sprioc ina chodladh nó ar tí codladh.
- Cuidiú cáilíochta seirbhíse: parsálann `MacTopo` chluachanna féachraíochta is chluachanna éifeachtúlachta ó `hw.perflevel*`, socraíonn sé clas `pthread` cáilíochta seirbhíse ag an gcuidiú, agus cuirtear comhartha cuimsíochta gléas Mach leis; glacann an ciorcal imeachta `QOS_CLASS_USER_INTERACTIVE`, is féidir le sneachtaí oibreach blocacha glacáil `QOS_CLASS_UTILITY` trí `background_worker_init`, nuair a dhiúltaíonn an núicléas fanann an clas oidhreachta amháin; déanann `hio_fsblock` clasaigh an tionscnóra don phull dísc féin.
- Pull dísc roghnach: cuireann `hio_fsblock::FsPool` i bhfeidhm ar an gcéad ghníomh comhaid, tá na sneachtaí oibreacha suite ar chluachanna féachraíochta le `QOS_CLASS_USER_INITIATED`, chun seachaint ag íoc moill arbhála idir-chluicre maidir le bualadh ginearálta; cumarsáid idir an núicléas is na sneachtaí oibreacha trí dhá fháinne tionscnóra amháin tomhalta amháin ailinithe 128 bheart, tá suíocháin na fáinne teoranta do líne gléasláin amháin (`FsOp` ≤ 48 beart, `SubJob` is `DoneJob` ≤ 64 beart), agus filleann boscaí folama `OpenPath` is `IovSet` ar an bpull chun athúsáide.
- Milleadh sioncrónach: scaoil `Drop` ar `MacFile` agus `MacSock` deascriúchán agus clárú gáire go díreach ar an léaráin a thógann iad, trí `file_drop` / `sock_drop` réamhshocraithe; níl aon chur i gcló á dhéanamh, agus níl braithe ar an luasgluaire a bheith ag rith.
- Snáithíní gnéithe ortagánacha: tá `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` agus `signal` faoi seach faoi smacht geata, agus tugtar na bunphrimití comhfhreagracha isteach de réir mar is gá.

## Geataí gnéithe

- Gnéithe folmha réamhshocraithe: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (agus `hio_posix/net`, `hio_reactor/net`, `ihash` agus `hio_slab` á gcur ar siúl ag an am céanna): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf` agus an liosta réidh comhroinnte `hio_reactor`
- `tcp` (agus `net`, `hio_posix/tcp` agus `hio_reactor/tcp` á gcur ar siúl ag an am céanna): cur i bhfeidhm `TcpDriver`, nascú le `connectx`, seoladh agus glacadh veicteora, agus pacáistí iompartha a ghlacadh de réir leideanna `kevent64_s::data`
- `idle`（le `tcp`, `hio_posix/idle` agus `hio_slab/idle` á gcumasaigh）：`IdlePoll`, pollaire `kqueue` príobháideach aonuaire le haghaidh baisc-éisteachta díomhaoin
- `udp`（le `net`, `hio_posix/udp` agus `hio_reactor/udp` á gcumasaigh）：cur i bhfeidhm `UdpDriver`, baiscsheoladh agus baiscghlacadh, ECN a sheoladh agus a ghlacadh, fíorú ceann scríbe an tsocaid nasctha
- `uds`（le `net`, `hio_posix/uds` agus `hio_reactor/uds` á gcumasaigh）：`UdsDriver`, `UdsHandlePassDriver`（tarchur adamhach illáimhseálaithe `SCM_RIGHTS`）
- `fs`（le `hio_fsblock` agus `hio_posix/fs` á gcumasaigh）：`MacFile`, `FsOp`/`FsPool` de chuid `hio_fsblock`, an tsraith iomlán comhad asioncronach agus `FsExtDriver`, `FsBulkDirDriver`（`getattrlistbulk`）
- `watch`（le `hio_posix/fs`, `hio_fsblock` agus `hio_slab` á gcumasaigh）：`WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/píopa）agus `MountWatchDriver`（`EVFILT_FS` + `getfsstat`）；déantar scanadh na n-eolaire agus an tábla nasc ar an linn diosca araon
- `shm`（le `hio_posix/shm` á chumasú）：`ShmDriver` agus `MacShm`（`shm_open` + `mmap`）
- `proc`（le `hio_posix/proc` á chumasú）：`ProcSpawnDriver`（oidhreacht de réir liosta bán le `posix_spawnp`, `Suspend`/`Resume`/`Kill`）
- `tty`（le `hio_posix/tty` á chumasú）：`TtyDriver` agus `MacRawGuard`
- `signal`（le `hio_posix/signal`, `parking_lot` agus `hio_slab` á gcumasaigh）：`SignalDriver` agus `MacSignal`（`EVFILT_SIGNAL`）

Nuair a bhíonn `fs` agus `tcp` cumasaithe le chéile, cuireann `MacDriver` `SendFileHost` agus `SendFileDriver` i bhfeidhm ina theannta sin, agus seolann sé raonta comhad isteach i socaid trí `sendfile` Darwin.

## Leagan amach comhad

- `src/lib.rs`: eagrú modúl, geataí gnéithe agus onnmhairí poiblí fhréamh an chráta.
- `src/tune.rs`: díorthú glan neamh-thoipeolaíoch: léimhriú clasaigh cáilíochta seirbhíse, slánú am fanachta de réir scála, slánú raon `io_align` is cúltaca déimhrithe, féin-ábhartha ar óstaí neamh-Darwin do thástálacha aonaid.
- `src/topo.rs`: parsáil toipeolaíochta `MacTopo` is cuidiú cáilíochta seirbhíse, déimhriú leabhar comhpháirteach is fuinnimh íseal, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: bratach dúisithe chomhroinnte agus cur i bhfeidhm múscailte `EVFILT_USER` mar `MacWake`.
- `src/kqueue.rs`：`MacPlatform`, `MacDriver` agus lúb imeachtaí `kevent64`, agus an staid réidh chomhroinnte `ReactorInner`；úsáideann an liosta sealadach cúrsóir `change_head` agus marcanna uaighe chun aistriú socaid ar shocad a sheachaint, comhbhrúnn `compact_dead_change` uair amháin iad ag an gcéad aighneacht eile, téann scaoileadh agus athruithe spéise scríofa isteach i `hio_slab::DeferQueue`, agus athúsáidtear `hio_posix::aux` chun clárú a dhraenáil go cúntach.
- `src/watch.rs`：cur i bhfeidhm `WatchDriver` le haghaidh éisteachta ar eolairí, ar scor próiseas agus ar thuairisceoirí loma；athúsáidtear `hio_slab::GenSlab` don tábla sliotán, coinníonn na comharthaí éisteachta marc watch sna giotáin arda, agus téann láimhseálaithe dúnta isteach sa scuaine mhoillithe `DeferQueue`.
- `src/net.rs`: cur i bhfeidhm `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, chomh maith le seoladh `NetDriver` / `NetStdDriver` chuig an innil chomhroinnte.
- `src/tcp.rs`：seoladh ar aghaidh `TcpDriver`, nascadh le `connectx`, cur i bhfeidhm `SendFileHost`（aon `sendfile` amháin, leis an teorainn `u64::MAX`）agus seoladh scaipthe `writev` de chuid `StreamVecHost`.
- `src/udp.rs`: seoladh `UdpDriver` is próiseáil bhaic `recvmsg_x`/`sendmsg_x` ó `UdpBatchHost` le cúltaca in aghaidh an phacáiste.
- `src/uds.rs`: seoladh `UdsDriver`; soláthraítear seoltaí ceannais Unix, ceangal is aisghearráil bealaí sean ón innil chomhroinnte is ó `hio_posix::uds`.
- `src/fs.rs`: láimhseán neamhthréthrach `MacFile`, ceangal `FsBlockHost`, seoladh `FsDriver` is `SendFileDriver`; slánaíonn `file_alloc` an raon de réir `io_align` sula gcuirtear ar an bpull dísc, tagann an pull dísc is gníomhaíocht ginearálta comhaid ó `hio_fsblock`, cabhrú comhaid POSIX ó `hio_posix`.
- `src/fs_bulk.rs`: scanadh baic `getattrlistbulk` is léamh eolais toir ó `FsBulkDirDriver`; slánaítear an buafáil bhaic suas de réir an leabhair chomhpháirteach.
- `src/fs_ext.rs`：léamh agus scríobh scaipthe, glasáil raoin, naisc agus stampaí ama de chuid `FsExtDriver`.
- `src/net_ext.rs`：socrú socaid, breathnú gan tomhaltas agus datagramanna scaipthe de chuid `NetExtDriver`.
- `src/uds_pass.rs`：tarchur illáimhseálaithe `SCM_RIGHTS` agus `MAX_PASS_FD`.
- `src/mount.rs`：léargas tábla na nasc agus comhtháthú difríochtaí le `EVFILT_FS` + `getfsstat`（athúsáidtear `hio_trait::diff_mount_li`; ní mheastar athrú ar an spás atá fágtha ná ar an toilleadh iomlán mar athshuiteáil）；athúsáidtear `hio_slab::GenSlab` do shliotáin láimhseálaithe, agus tógtar méid na mbloc, an toilleadh iomlán agus an toilleadh atá ar fáil go díreach ó `statfs`；cláraítear an scagaire sula ndéantar an chéad léargas, agus déantar an léargas agus `pathconf` ar an linn diosca araon.
- `tests/unit/`: Cuimsíonn `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` agus `tcp.rs` commit deiseáilte, táblaí réidh, scrúdú platfóir, deimhniú comharthaí, scaoilteach moillithe agus réiteach sprioc dhúnadh lámha; tá teastaíochtaí comhtháthaithe ar nós `tests/net_ready.rs` suite i bhonn `tests/`.
- `examples/wake_cancel.rs`: taispeántas de mhúscailt tras-snáithe, de dhraenáil chúnta, d'aighneacht shealadach agus d'aisghabháil díomhaoin.

## Úsáid agus comhéadan

Is é seo a leanas sampla iomlán oibríoch a fhreagraíonn do [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Arbháil idir-sneachta, draineáil chomhchabhair is seoladh gléasaithe ar chiorcal imeachta macOS amháin.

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

  /// Tréimhse a cheadaítear don seoltóir a rith.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Idirbhliain idir dá arbháil ón seoltóir.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Fanacht ghearr chun an léiriú a stopadh.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Líon na n-aicmeanna a chuirtear isteach ag gach arbháil ón táirgeoir.
  const ITEM_CNT: usize = 3;

  /// Foinse draineáil chomhchabhair a dréanann an ciorcal sula is iarrach gach fanacht.
  struct DrainHook {
    /// Líon na n-aicmeanna a chuir an táirgeoir isteach ach nach scaoíl an ciorcal fós.
    pending: Arc<AtomicUsize>,
    /// Líon na n-aicmeanna a scaoil an gúc seo sa mhaurlaí ciorcal.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Rith an léiriú.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Ní féidir aithint sneachta a chur in ionad ar macOS, ag an gcuidiú cuirtear clas cáilíochta seirbhíse an chluacha roghnaithe i gcustaim,
    // agus cuirtear comhartha cuimsíochta gléas Mach leis.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Ní choinníonn an ciorcal ach tagairt lag, rialaíonn an fhoinse a mhaurlaí féin.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Ní iompraíonn sneachta córais oibriúcháin ábhartha an ciorcal, mar sin nódlaíonn sé an t-áireamh arbhála amháin,
    // agus cuireann sé oibreach isteach don draineáil chomhchabhair.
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
    // Arbháil a shéan sula n-aschurfaidh an ciorcal ar ais, ní dhéanann sé ach scanadh neamh-blocach gan imeachta núicléise,
    // mar sin leanann an seoltóir ag arbháil, go dtí go mbriseann imeachta arbhála go díreach.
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

    // Ní ghléasaíonn an tógáil bhunúsach aon athrú núicléise, mar sin ní sheolann an glanadh aon rud.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Filltear fanacht theoranta nuair a bhíonn an t-uaireadóir tar éile, fiú mura gcríochnófar an gníomh.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Scaoileann glanadh folama na buafoinse a fág an bualadh ginearálta dréanthe ina dhiaidh.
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

### Tiománaí bunúsach agus múscailt tras-snáithe

- Cuireann `MacPlatform` `Platform` i bhfeidhm, a dtugann `probe_topo` `MacTopo`, a chruthaíonn `new_driver` `Rc<MacDriver>` ceangailte leis an tsneachta reatha is `MacWake` atá in-ghluaiseacht idir sneachtaí, agus déanann sé an tsneachta reatha a shocrú mar `QOS_CLASS_USER_INTERACTIVE` de réir a cumhachta. Tá `MacDriver::new` comhionann in úsáid; glacann `new_with_tick` scála fanachta go díreach.
- Cuireann `MacDriver` `IoDriver` i bhfeidhm, ag soláthar `flush_submit`, `submit_wait`, `reclaim_idle` is `local_wake`. Fanann `submit_wait(None)` go dtí go gcríochnóidh gno, arbháil nó comhartha; teorantaíonn `Some(d)` fad na fanachta; tar éis scála a chur, slánaítear fanacht neamh-nol suas chuig an scála, leanann fanacht nialasach nó gan scála leis an bhfad bunaidh, agus giorraíonn imeart teiméir níos faide ná `i32::MAX` soicind.
- Tá `cfg` eile ag `MacDriver`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` is `register_aux_drain`. Nuair a bhíonn `net` oscailte, soláthraítear `ready_live_cnt`, `ready_seg_cnt`; nuair a bhíonn `fs` oscailte, soláthraítear `fs_pool_started` is `fs_pool`.
- Filleann `AuxDrain::drain` líon na n-iontrálacha a próiseáladh sa bhabhta seo. Déanann `submit_wait` draenáil ar fhoinsí cláraithe uair amháin roimh chodladh agus uair eile tar éis filleadh, mar sin ní gá fanacht le hamadóir le haghaidh iontrálacha a bhrúnn an snáithe lárnach isteach; sroicheann iontrálacha a bhrúnn snáitheanna eile isteach in éineacht leis an múscailt.
- Cuireann `MacWake` `RemoteWake` i bhfeidhm; is féidir `wake` a ghlaoch ar aon snáithe. Tar éis an láimhseáil a dhúnadh, ní dhéanann an glao aon rud; nuair a bhíonn an lúb sprice ag rith, ní shocraítear ach an bhratach chomhroinnte, agus ní spreagtar `EVFILT_USER` ach amháin nuair a bhíonn an sprioc díomhaoin.

### Iniúchadh toipeolaíochta agus clog

- Cuireann `MacTopo` `Topology` i bhfeidhm; léann sé `hw.nperflevels` chomh maith le `hw.perflevel{level}.logicalcpu` agus `hw.perflevel{level}.physicalcpu`, agus cuireann sé leibhéal náid síos mar eithrí feidhmíochta agus an chuid eile mar eithrí éifeachtúlachta. Nuair nach bhfuil an crann sin ann, téitear ar ais chuig `hw.logicalcpu`, `hw.ncpu` agus `hw.physicalcpu`.
- Socraíonn `pin_current` `QOS_CLASS_USER_INTERACTIVE` nó `QOS_CLASS_UTILITY` de réir chineáil an eithre, agus scríobhann sé lipéad cleamhnais taisce trí `thread_affinity_policy`; léann `pin_verify` an beartas cleamhnais ar ais, agus nuair nach dtacaíonn an eithne leis an bhfiosrú, úsáidtear leid cáilíochta seirbhíse an tsnáithe reatha.
- Luíonn `probe_page_byte` `hw.pagesize` ar dtús, téann sé ar ais chuig `hio_buf::page_byte()` ar theip, ansin chuig 4 KiB; léann `probe_low_power` `HIO_LOW_POWER` amháin, má tá sé ar iarraidh nó `0` is é `false`, ní bhuanóidh sé póiliú gnáthmhaireachta ar theip déimhrithe.
- Cuimíonn `profile_env` an leabhar comhpháirteach, fuinneamh íseal is réamhshocruithe le chéile mar `ProfileEnv`; ní dhíltear NUMA ná cgroup ar macOS, fanann an dá rud dúntha.
- Is féidir `background_worker_init` a chur ar aghaidh go díreach chuig `hio_exec::BlockingCfg::with_worker_init`; nuair a chruthaítear `MacDriver` socraíonn an prionsabal céanna an tsneachta reatha mar chlas idirghearrtha. Úsáidean siad araon `pthread_set_qos_class_np` chun an tsneachta reatha a shocrú, ar theip fanann an clas oidhreachta amháin.
- Cuireann `MacClock` `Clock` i bhfeidhm; léann `now_ns` agus `mono_now_ns` araon `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Soláthraíonn commpage an clog seo, ní théann an sampláil isteach i nglao córais, agus fanann sé monataónach feadh shaolré an phróisis.
- Ní bhíonn an modúl `platform` ann ach i dtógálacha macOS, agus bíonn `IS_NATIVE` fíor i gcónaí.

### Rúin oibríochta eangail an chineál

- Is é `hw.pagesize` an t-eas tá i bhfeidhm ar mhéid an leabhair, glactar `io_align` le `max(4 KiB, page_byte)`; mar sin cuireann leabhar 16 KiB Apple Silicon srian ar bhuafóin I/O díreacha is ar raonta réamhshuite.
- Coinníonn an ciorcal imeachta an fanacht bheasach an glaoighora de ghnáth; nuair a chuirtear scála neamh-nolach isteach le `new_with_tick`, slánaítear teimer teoranta suas chuig an scála sin, níl scanadh neamh-blocach uair amháin ach teimer nialasach.
- Deimhnítear chluachanna P/E ó `hw.perflevel*`, má tá siad ar iarraidh téann gach rud ar ais mar chluachanna féachraíochta; glacann an ciorcal imeachta an chlas idirghearrtha, is féidir le sneachtaí blocacha an chlas uirlis a chur, is féidir leis an suíomh teip go sábháilte in rith an rathaithe, coinníonn sneachtaí ceangailte láimhse a gclasaigh féin.
- Glacann an túsáitheoir leis `HIO_LOW_POWER` chun fuinneamh íseal a ráiteas (níl é folamh agus níl sé `0` is é oscailte); nuair a chuirtear, cuireann an treorú `Interrupt` i bhfeidhm agus dúnann sé NAPI, ní dhéanann an cúl-ghné macOS a staid ceallraí a thomhas féin.

### Soicéid ghinearálta agus maoláin

Ní mór an ghné `net` a chumasú.

- Iamhann `UnboundSock` tuairisceoir nach mbaineann le haon lúb fós; cuireann sé `AsRawFd` agus `AsFd` i bhfeidhm; is féidir `domain` agus `sock_type` a úsáid chun an teaghlach prótacal agus an cineál a fheiceáil, agus aistrítear idir eithrí é de réir luacha.
- Is soicéad é `MacSock` atá uchtáilte ag lúb cheana féin, agus soláthraíonn sé `raw_fd`, `domain`, `sock_type` agus `AsRawFd`. Ní féidir an cineál seo a thrasnú idir snáitheanna, agus tugtar an sliotán réidheachta ar ais nuair a scriostar é.
- Is éard atá i `MacBufPool` agus `MacManagedBuf` ná ailíse aicme do `hio_buf::ManagedBufPool` agus do `ManagedBuf` faoi seach, a roinneann an t-achtar chéanna leis na cúl-bhealaí eile. Soláthraíonn an poll `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` agus `mapped_byte_cnt`; soláthraíonn an pholann `len`, `cap`, `is_empty`, `class`, `as_slice`, agus curfheid `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` agus `SetLen`.
- Curfaíonn `MacDriver` an t-`NetDriver` agus soláthraíonn `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` agus `sock_drop` mar réamhshocru. Socraítear na haisic nua go neamhchoscach, `FD_CLOEXEC` agus `SO_NOSIGPIPE` go coibhneasta, agus cuirtear athúsáid seolta, `TCP_NODELAY`, buafairg seol/glac agus `IPV6_V6ONLY` i bhfeidhm de réir `SockCfg`. Tá `suspend_sock` agus `resume_sock` ann freisin: ag poirteáil saor, díoltar scagair an chaird phríomha amháin agus coimeádta an lámh agus an tairseach réidh, agus ag athphoirteáil, athchuingítear sa suíomh féin, gan ath-achomhaigh agus gan stádas réidh a ghlac.
- Scríobhtar ionchódú an tseoladh isteach i `sin_len` nó `sin6_len`; agus é á dhíchódú, seiceáiltear ar dtús go bhfuil an fad sách fada chun an teaghlach seoladh agus an t-athraitheach comhfhreagrach a chlúdach, ansin léitear na réimsí.

### Iompar TCP agus seoladh comhad

- Tar éis an ghné `tcp` a chumasú, cuireann `MacDriver` `TcpDriver` i bhfeidhm: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` agus `tcp_shutdown`.
- Glaoighonn `tcp_connect_with` `connectx` chun an chéad phacáiste a sheoladh leis an SYN; nuair a dhiúltaíonn an crios, seoltar an botún sin ar shiúl gan iarracht eile trí `connect` ginearálta a chuireann deireadh leis an gcúis bhunaidh. Nuair a bhíonn an ceangal asioncronach críochnaithe, déantar an t-éiteas idir rath agus diúltú trí `SO_ERROR`.
- Úsáideann veicteoir-ghlacadh agus veicteoirsheoladh `readv` agus `writev`; coinnítear suas le 16 `iovec` ar an chruach, agus aistrítear iad siúd thar a bhfuil chuig an gcarn faoi theorainn `IOV_MAX`. Níl aon chosán nialas-chóipeála ag `tcp_send_zc` ar Darwin, agus tá sé mar an gcéanna le `tcp_send`.
- Léann `tcp_recv_managed` an leid beart atá ag gabháil leis an imeacht réidheachta, agus má bhíonn gá leis déanann sé athsheiceáil le `FIONREAD` agus le haon `MSG_PEEK` amháin, ansin faigheann sé ar iasacht an bloc linne is lú de réir an leide; má thiteann an leid ar gcúl, tugtar an bloc linne ar ais agus téitear a chodladh arís.
- Nuair a bhíonn `fs` agus `tcp` osclaithe ag an am céanna, coimeádann `MacDriver::send_file_fd` an t-ionsaigh amh do na haisic, agus cuirtear ar aghaidh go hinmheánach an cnámhanna comhroinnte `send_file_range`; fuascmaitheann `SendFileDriver::send_file_raw` an lámh chomhais ina aisic ansin a théann sí tríd an ionsaigh chéanna. Tá an seiceáil, an t-athbhriseadh bití scríofa agus an catagórú earráid in hio_reactor; ní dhéanann an crate seo ach aon `sendfile` amháin: cuirtear an méid atá fágtha i nglacadh aonair (`SendFileHost::TRANSFER_MAX` ná `u64::MAX`), agus ar Darwin, scríobhtar an líon mbit a d'fhorbair cheana ar ais ar `EAGAIN` nó bhriseadh comhartha, agus tugtar an uimhir sin mar an t-athrú céime seo don chnámhanna.
- Má tá an fad nialasach, seolann sé `Ok(0)` ar ais sula ndéantar é a ghlacadh: léireoidh `sendfile` é mar chomhad a sheoladh go deireadh an chomhaid. Nuair atá an fad níos mó ná nialas, má sháraíonn an t-imeall uasteorainn `off_t`, tuairiscítear `InvalidInput`; gearrtar an raon ag `off_t::MAX` agus ní dhéantar é a timpeallú go himeall diúltach; tar éis gach fanachta, déantar an cur síos ar an gceann scríbe a pharsáil arís, agus má tá an láimhseáil dúnta, seoltar `EBADF` ar ais sula nglactar teagmháil leis an gcroí.

### Baiscphróiseáil UDP agus ECN

Ní mór an ghné `udp` a chumasú.

- `MacDriver` a chur chun feidhme `UdpDriver`, lena n-áirítear socrú comhthráthach (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), seoladh agus glacadh asionraí aonair agus sraitheanna asionraí as comhthráthach (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), agus an bealach tapa neamh-bhlocáilte (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Sainítear uasteorainn gach sraithe de réir toilleadh na sraithe. Déantar `recvmsg_x` agus `sendmsg_x` a réiteach uair amháin, trí `dlsym(RTLD_DEFAULT, ...)` nuair a úsáidtear iad den chéad uair ag an snáithe timthrialla a bhaineann leo, agus stóráiltear iad go seasta sa chomhaid shonrach don snáithe; dá bhrí sin, ní léann an pointe iontrála sraitheach an luach adamhach. Má tá an siombail in easnamh nó má thugtar `ENOSYS`, `ENOTSUP` nó `EOPNOTSUPP` ar ais, déantar dul siar go `recvmsg` agus `sendmsg` do gach pacáiste. Is féidir le `HIO_MAC_UDP_NO_MSG_X` a shocrú i dtógáil chun críocha deiseanna an bealach cúltaca a fhorchur; léitear an t-athróg agus an tsiombail uair amháin le chéile ag an snáithe timthrialla.
- Ní shonraíonn `udp_send_connected` agus `try_send_connected` seoladh an chinn scríbe ar shocaidh cheangailte, chun cosc a chur ar XNU seoladh sainráite a dhiúltú le `EISCONN`; ní shonraíonn `udp_recv_connected` agus `try_recv_connected` an seoladh foinsí agus ní thugann siad ar ais ach líon na mbeart, ag teacht le semantice ceangailte an chroí.
- Dearbhaítear `MsghdrX` de réir `struct msghdr_x` XNU, agus ceanglaíonn dearbhuithe ag am tiomsaithe fritháireamh gach réimse den `msghdr` phoiblí, chomh maith le méid agus ailíniú an fhionraíonaigh iomláin, leis an struchtúr sin.
- Léann an taobh glactha aicme tráchta gach pacáid trí `IP_RECVTOS` nó `IPV6_RECVTCLASS`, agus tógtar an dá ghiotán is ísle mar chódphointe ECN; scríobhann `set_tos_ecn` `IP_TOS` agus `IPV6_TCLASS` faoi seach.
- I mbaiscsheoladh ar shocéad nasctha, léitear an taobh eile ar dtús le `getpeername` agus déantar é a chur i gcomparáid pacáid ar phacáid; má bhíonn neamhréir ann, tuairiscítear `EISCONN`, chun nach dtugann `sendmsg_x` neamhaird chiúin ar an seoladh cinn scríbe ar an gcosán tapa nasctha.
- Glacann `set_gro` le hiarratas ach ní dhéanann sé aon chomhtháthú, filleann `gso_max_seg` 1; tugann `udp_send_gso` gach deighleog don ghlao bhaisc mar dhatafram neamhspleách.

### Soicéid fhearann Unix

Ní mór an ghné `uds` a chumasú.

- Cuireann `MacDriver` `UdsDriver` i bhfeidhm agus soláthraíonn sé `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` agus `uds_shutdown`.
- Ní mór an cosán a bheith ina chosán comhaid neamhfholamh: diúltaítear d'ainm teibí a bhfuil NUL sa chéad bheart; déantar earráid freisin má tá NUL inmheánach ann nó mura n-oireann an cosán móide an NUL deiridh isteach i bhfad `sun_path`; agus é á ionchódú scríobhtar `sun_len`, agus clúdaíonn an fad an teaghlach seoladh, an cosán agus an NUL deiridh.
- Nuair a thagann `EADDRINUSE` ar `uds_bind`, déantar iniúchadh ar an gcosán ar dtús le hiniúchóir datafram: ní scriostar agus ní atriailtear ach iontrálacha atá imithe i léig ar comhad soicéid iad fós agus a fhilleann `ECONNREFUSED`; fanann éisteoirí gníomhacha, gnáthchomhaid, eolairí agus nascshiombailí mar atá siad.

### Scaoileadh maolaithe an láimhseálaithe

- Nuair a scriostar láimhseálaithe monatóireachta cartlainne agus monatóireachta naisc, má tá staid na lúba á iúch, cuirtear an sliotán agus an t‑tuairiscitheoir isteach i gcainéal maolaithe `hio_slab::DeferQueue` atá ar leith don tsnáithín; déanann an gcéad bhabhta eile de `submit_wait` iad a dhúnadh. Fanann an tuairiscitheoir oscailte go dtí go gcríochnófar `EV_DELETE`, chun cosc a chur ar mhoneatóireacht nua a úsáideann an tuairiscitheoir céanna a bheith scriosta.
- Nuair a scriostar `MacSignal` agus staid na lúba á iúch, brúitear an sliotán agus an marc glúine isteach i gcainéal maolaithe atá ar leith don tsnáithín; déanann an gcéad bhabhta eile de `submit_wait` an sliotán a scaoileadh, `EV_DELETE` a chríochnú, agus an comhaireamh arm ar leibhéal an phróisis a laghdú. Nuair a dhúnfar an lúb, díbrítear go díreach na míreanna cainéil a fhágann an lúb seo, mar go bhfuil siad caillte go haonfhoirmeach ag an gcur deiridh.
- Nuair atá an cuaire scaoilte socket folamh, scaoiltear an díghrádú tagartha lag is an comparáid úinéara, ní íocann ciorcal folamh a chuid chostas a thuilleadh.
- Ní ghineann `MacDirWatch` ach eachtraí salacha ar leibhéal an fhaiscís (`name` folamh, níl aon leithdháileadh stac ann); comhoibríonn an glaoiche le `FsBulkDirDriver` chun ath-scanadh a dhéanamh; ní thugann `EVFILT_VNODE` de XNU ainm an leathpháirteacha ar fáil, agus mar sin ní choinníonn an láimhseáil an cosán ná stádas an tsnapshoic. Nuair a shíntiúitear `RENAME` amháin, síntiúitear `NOTE_WRITE` ar an fhascis freisin; mar thoradh air sin, nuair a athainmnítear earra sa fhascis, gineann sé fógra ath-scanaithe `RenameTo` le hainm folamh uair amháin.
- Tabhartaítear `getfsstat` an tábla naisc agus `pathconf` gach pointí naisc do `MacDriver::fs_pool`; ní chuirfidh glaocháin bhlocáilte ar naisc líonra nó ar thréimhseanna seachtracha ina gcodladh bac ar shnáithe an timthrialla eachtraí.
- I `mount_watch_open`, cláraítear `EVFILT_FS` ar dtús le haghaidh monatóireachta naisc; nuair a tharlaíonn `mount_watch_next` den chéad uair, ní dhéantar ach bunlíne a bhunú; i ngach babhta ina dhiaidh sin, glantar `dirty` ar dtús, ansin glactar le snapshoic nua agus déantar comhcheangal difreoidh, agus ní chuirtear an próiseas ar sos ach mura bhfuil aon athrú ann. Má thagann fógra le linn an tsnapshoic, spreagfar an babhta eile láithreach seachas é a shnámh. Déantar uimhriú na snapshoic do choinníollacha fanachta comhuaineacha ar an láimhseáil céanna de réir ord na gcuirim; cailltear sean-snapshoic a athbhunaíonn tar éis snapshoic nua a bheith nuashonraithe, agus ní aisgabhann an bhunlíne ar gcúl.
- Cláraítear wakers do choinníollacha fanachta faisnéise de réir teidil fanachta: déantar an chéad cheann a chomhthráthú, agus ní úsáidtear `GenSlab<Waker>` go leisciúil ach nuair a tharlaíonn iomaíocht; nuair a chuirtear deireadh le fanacht, ní bhaintear ach an clárú féin; nuair a spreagtar eachtra, spreagtar gach fanacht fós beo, agus ní thógann ach aon fhanachtoir amháin `pending`; cláraítear `WaitSet` do shliotáin fanachta naisc de réir an fhanachtoir, agus nuair a bhíonn fanacht comhuaineach nó deireadh le fanacht ann, ní bhaintear ach an clárú féin.
- Seiceálann `dir_watch_close` agus `mount_watch_close` cé leis an láimhseáil; má tharlaíonn glaoch trasna `MacDriver`, filleann `InvalidInput`; scaoileann timthriall a bhaineann leis an láimhseáil í le linn an díthógála fós.

### Oibríochtaí comhaid agus comhlann diosca

Ní mór an ghné `fs` nó `watch` a chur ar siúl; athúsáideann scanadh na bhfaisnéisphointí agus an tábla naisc le `watch` an bonn diosca céanna.

- Soláthraíonn `MacFile` `raw_fd`, `AsRawFd` agus `Debug`. Sábháiltear an tuairisceoir mar `Rc<OwnedFd>`; coinníonn oibríochtaí atá ar siúl a gclón féin, agus má chealaítear future agus má chaitear an láimhseáil uaidh, dúnann an sealbhóir deireanach fós é.
- Cuireann `hio_fsblock::FsPool` i bhfeidhm le `MacDriver::fs_pool` ar dhíothú. Tugann `submit` `FsFuture` ar ais, tugann `submit_batch` `Vec<FsFuture<R>>` i gclár na n-ionsúlaithe ar ais, is iad `(FsOutcome, R)` a n-aschur; úsáidtear `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` is `worker_qos` mar áireamhairí.
- Soláthraíonn `FsOp` `nop` agus `callback`, chomh maith leis na cruthaitheoirí neamhshábháilte `read_at` agus `write_at` a éilíonn ar an nglaoiteoir a chinntiú go bhfanann an tuairisceoir agus an maolán beo. Nuair a chaitear future uaidh roimh ré, déantar aicearú air de réir bhrataigh chealaithe an tsliotáin; feistítear an t-ualach tréigthe in aice an tsliotáin, agus scaoileann an snáithe lárnach é nuair a dhraenáiltear imeachtaí críochnaithe.
- Idir an snáithe lárnach agus na snáitheanna oibre tá dhá fháinne 256 sliotán d'aon-táirgeoir/aon-tomhaltóir; tá gach ceann den dá innéacs ar a líne taisce 128 beart. Sula dtéann snáithe oibre a chodladh agus sula mbuaileann an snáithe lárnach an clog, déantar fál `SeqCst`, chun nach gcaillfear múscailt de bharr atheagrú stórála agus lódála ar ARM64. Gabhann snáithe oibre panic in oibríocht agus foilsíonn sé críochnú earráide, chun nach gcaillfear sliotán fáinne go buan.
- Cuireann `MacDriver` `FsDriver` i bhfeidhm: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, an `file_drop` bunúiseach, chomh maith le `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Níl `O_DIRECT` ag Darwin, tá `Cap::direct_io` fíor, déanann an oscailt `F_NOCACHE` chun an gléaslán chomhroinnte ar an eascribir a dhúnadh, diúltóidh an comhairle sin an oscailt a theip; ní dhéanann `no_cache` ach a cheile a dhéanamh chun an gléaslán a dhúnadh. Tugtar léamh is scríobh ginearálta chuig an tsneachta oibreach le `pread` is `pwrite` faoi seach, fad in aghaidh an ghlaoigh níos lú ná `i32::MAX`; úsáideann láimhseáin le `O_APPEND` `write` in ionad, mar scríobhann XNU an teideal ceangail ar `pwrite`.
- Téann `SyncMode::Data` agus `SyncMode::Barrier` de `file_sync` trí `F_BARRIERFSYNC`, agus téann `SyncMode::Full` trí `F_FULLFSYNC`; nuair nach dtacaíonn an t-imleabhar leis an ordú comhfhreagrach, téitear ar ais chuig `fsync`. Osclaíonn `fs_sync_dir` eolaire le `O_DIRECTORY` agus ansin déanann sé `F_FULLFSYNC`.
- Slánaíonn `file_alloc` `[off, off + len)` amach de réir `io_align` ar dtús, ansin cuirtear `F_PREALLOCATE` is `F_PEOFPOSMODE` chun réamhshuite suas go dtí deireadh an sprioc, ag iarraidh leanúnachta ar dtús, ar theip scaoiltear an leanúnacht agus triailtear arís; nuair a ghearrann an tslánú thar `i64::MAX`, coinnítear an raon bunaidh chun an tseiceáil raon a réiteach, agus tugann iarratas atá thar an raon cheana féin ionchur neamhchreidiúnach ar ais, gan cearc.
- Ní thagann eascribithe a oscailtear le `F_NOCACHE` tríd an gléaslán chomhroinnte, ba chóir go mbeadh buafóin léamh/scríobh is raonta comhaid ar sheárais `io_align`; ráthaíonn `hio_buf::AlignedBuf` an taobh buafoin, agus úsáideann `file_advise` `F_RDAHEAD` chun réamh-léamh seicheimh a chur chun cinn, filltear `Advise::DontNeed` go díreach.

### Tras-thógáil nach macOS

Ar theic neamh-macOS, ní dhéantar na gnóllaigh, na móidí reipte is comhaid a bhunaithe, agus ní bhíonn módúil `platform` ann, ní fhágann an crate ach módúil fréin folamh. Mar sin is féidir leis an spás oibre uachtarach cruinneas tras-phláta a dhéanamh is a sheiceáil ar Linux, Windows srl.
