# hio_mac

Pêşxaneya macOS a runtime-ê hio, raster li ser navgihê `kevent64` yê `kqueue` hatiye çêkirin; ji çerxa çalakkirina yek-tekneyê re topoloji û birêvebirina kalîteya xizmetê, bexşandina nav-xebatî, pejmarê amadebûna soketan, TCP, UDP, soketên qada Unix û herma pelan a li gorî hewceyê destpêkirî peyda dike.

macOS `eventfd` nîne, û ne jî dikare veguhestinê asînkron li soketan pêk bîne. `hio_mac` bi navgihê `kqueue` yek çerxa loop dide; veguhestin, biristîn û bexşandin hemû li ser heman rêyê kom dibin; pelên asayî bi `kqueue` nayên çalakirin, lê li xebatên herma pelan a li gorî hewceyê destpêkirî tên dîtin.

## Taybetmendiyên sereke

- Xalê bûyeran a yek-dastnîşanê: şandin, berhevandin û lêkdan hemû yek `kqueue` bi kar tînin; guherîn bi partiyên 12î bo navberê tên danîn û bersiva `EV_ERROR` tê xwendin; sînorê partiyê bûyeran jî 128 e.
- Amadebûna ser-çerx: dema destpêka wergirtinê, `EVFILT_READ` û `EVFILT_WRITE` (bi `EV_CLEAR`) tên pejmarandina destpêkê, di gerdûna paşîn a `submit_wait` de wekî toman tên veguhestin, di xal-stendina berfireh de veguhestinê nayên kirin; pakçeya soka bi `hio_reactor::Sock` a motorê parvekirî ve tê, raster bi `Rc<SockReady>` ya pejmarê yek-tekneyê ve girêdayî ye, rêya germ bê qefel e. Piştî serkeftina veguhestinê, li gorî pêşgirkê vexwarî raster `set_registered(true)` lê tên nivîsîn, `udata` nayên şifre-şikandin an jî tablo nayên lêgerîn, lêvêna nîşana qewrên cotî bi dirêjahiya guherînê re têkiliya wê tune; pêşgirkê vexwarî bi `change_head` ve tê pêşxistin, paşî nayê veguhestin. Dema pêşgirk di navbera cotan de were qutkirin, cot wekî nerêbûyî dimîne û tenê hejmara vexwarî derdikeve; valakirina soka tenê guherînên wê bi nîşana mezarê nîşan dike û nûnerên nerêbûyî yên têkildar tên derxistin, paşî di veguhestina paşîn de yek car tê berhevkirin, nayê ku ji bo her soka din hejmarên din tên nû-ralandin.
- Valakirina parçeyî: dema nîşanker di qarzkirina çerxê de were girtin, nûnerên valakirinê li gorî çerxa xwedî tên rêzkirin; her gerdûn tenê tomana vê çerxê derdixe, nûnerên valakirina çerxên din di lêgerînê de rolekê nînin, tomara çerxên tunebûyî berî temamîbûna navendî ji hêla vê xebatê ve bi yekcarî tên valakirin.
- Adaptasyona rûpelê bingehîn û hevrêziyê: tampona komî ya `getattrlistbulk` li gorî `hio_buf::page_byte()` ber bi jor ve tê xwarandin; navbera `F_PREALLOCATE` li gorî `hio_buf::io_align()` (rûpela bingehîn a herî kêm 4 KiB) ber bi derve ve tê xwarandin, êdî 4 KiB wekî mezinahiya rûpelê ya Apple Silicon nayê hesibandin.
- Lêkdana nav-mîkan: `MacWake` nîşana hevpar a xew-şopand û `EVFILT_USER` ya tomarkirî digire; dema xalê armanc çal e, tenê nîşan tê guhertin; tenê dema armanc dixweve an nêzîkî xewê ye, bi `NOTE_TRIGGER` ve di navberê de tê deketin.
- Rêzandina kalîteya xizmetê: `MacTopo` ji `hw.perflevel*` ve tekneyên lez û tekneyên bêner derdixe, dema rêzandinê qasima kalîteya xizmetê ya `pthread` dide û nîşana hevgirtîbûna pejmarê Mach zêde dike; çerxa bûyeran `QOS_CLASS_USER_INTERACTIVE` digire, xebatên rawestîner dikarin bi `background_worker_init` ve `QOS_CLASS_UTILITY` bistînin, dema navendî naqil bike tenê qasima mirasgirtî dimîne; qasima worker a herma diskê ji hêla `hio_fsblock` ve xweşopî tê lêgerîn.
- Herma diskê ya bijartî: `hio_fsblock::FsPool` dema operasyona pelan a yekem tê destpêkirin, xebatên kar bi `QOS_CLASS_USER_INITIATED` li ser tekneyên lez diminin, xetereya derengiya bexşandina nav-kom a fêrîya heman-demê qut dike; nûk û xebatên kar bi du gungên yek-hilberîner yek-xweyî yên 128 bayt hevsengî têlêr dibin, qutiyên gungê tenê yek rêza pejmarê de (`FsOp` ≤ 48 bayt, `SubJob` û `DoneJob` ≤ 64 bayt), qutiya `OpenPath` û `IovSet` a bêkar tên vegerandina bermahiyê.
- Berdankirina heman-dem: `Drop` a `MacFile` û `MacSock` raster bi default `file_drop` / `sock_drop` li ser girta bixwazî destpêka û tomarbûna amadebûnê berdidin; karnamek nabeje û ne bi xulê ve girêdayî ye.
- Parçeyên taybetmendiyên ortogonal: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` û `signal` her yek bi gatekê tê kontrolkirin, primerên têkildar li gorî pêdiviyê tên danîn.

## Darbasî taybetmendiyan

- Taybetmendiyên standard ên vala: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (bi vekirina `hio_posix/net`, `hio_reactor/net`, `ihash` û `hio_slab` re): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf` û tabloya amadebûnê ya hevpar a `hio_reactor`
- `tcp` (bi vekirina `net`, `hio_posix/tcp` û `hio_reactor/tcp` re): pêkanîna `TcpDriver`, avakirina girêdanê bi `connectx`, şandin û wergirtina vektorî, û wergirtina pakêtên birêvebirî li gorî nîşana `kevent64_s::data`
- `idle` (bi vekirina `tcp`, `hio_posix/idle` û `hio_slab/idle` re): `IdlePoll`, amûra yekcarî ya taybet a kişandina `kqueue` ji bo guhdarîkirina komî ya demên vala
- `udp` (bi vekirina `net`, `hio_posix/udp` û `hio_reactor/udp` re): pêkanîna `UdpDriver`, şandin û wergirtina komî, şandin û wergirtina ECN, û piştrastkirina armancê ya soketên bi girêdanê
- `uds` (bi vekirina `net`, `hio_posix/uds` û `hio_reactor/uds` re): `UdsDriver` û `UdsHandlePassDriver` (derbasandina atomî ya gelek handle bi `SCM_RIGHTS`)
- `fs` (bi vekirina `hio_fsblock` û `hio_posix/fs` re): `MacFile`, `FsOp`/`FsPool` yên `hio_fsblock`, hemû fonksiyonên dosyeyên asînkron û `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (bi vekirina `hio_posix/fs`, `hio_fsblock` û `hio_slab` re): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/kanal) û `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); skanîkirina peldan û tabloya montajê her du jî li ser poola dîskê tên kirin
- `shm` (bi vekirina `hio_posix/shm` re): `ShmDriver` û `MacShm` (`shm_open` + `mmap`)
- `proc` (bi vekirina `hio_posix/proc` re): `ProcSpawnDriver` (mîrasgirtina lîsteya spî ya `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (bi vekirina `hio_posix/tty` re): `TtyDriver` û `MacRawGuard`
- `signal` (bi vekirina `hio_posix/signal`, `parking_lot` û `hio_slab` re): `SignalDriver` û `MacSignal` (`EVFILT_SIGNAL`)

Dema ku `fs` û `tcp` bi hev re tên vekirin, `MacDriver` herwiha `SendFileHost` û `SendFileDriver` pêk tîne û bi `sendfile` ya Darwin navbera dosyeyê dibe soketê.

## Rêya dosyan

- `src/lib.rs`: rêya modulan, darbasî taybetmendiyan û derxistina vekirî ya kokê crate-ê.
- `src/tune.rs`: Fermonkirina paqij a ne-platforma: nîşandina qasimên kalîteya xizmetê, dem-derbasbûna rawestandinê li gorî qat birîn, dervebirina navbera `io_align` û veguherîna lêgerînê, dikare li mehfaz-beriya ne-Darwin ceribandina yekane were kirin.
- `src/topo.rs`: `MacTopo` şirovekirina topolojiyê û rêzandina kalîteya xizmetê, lêgerîna bingeh-perr û hêz-kêm, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: nîşana hevpar a xew-şopand û mehnûskirina lêkdana `EVFILT_USER` ya `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` û çerxa bûyeran a `kevent64`, rewşa amadebûnê ya hevpar `ReactorInner`; lîsteya demkî bi kursora `change_head` û nîşanên goristanê veguhastina her soketê yek bi yek radike, `compact_dead_change` di radestkirina din de hemûyan carekê kompres dike, rizgarkirin û guhertinên eleqehdariya nivîsandinê tên şandin `hio_slab::DeferQueue`, û qeydanên alîkarîya valakirinê `hio_posix::aux` ji nû ve bi kar tînin.
- `src/watch.rs`: pêkanîna `WatchDriver` ji bo guhdarîkirina peldan, derketina pêvajoyan û descriptorên sade; tabloya şûnan `hio_slab::GenSlab` ji nû ve bi kar tîne, tokena guhdarîkirinê nîşana watch a bitên bilind diparêze, û handleyên girtî tên şandin rêzeqa derengxistî ya `DeferQueue`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, pêkanîna `ReactorHost`, û fîrdastandina `NetDriver` / `NetStdDriver` bo motorê parvekirî.
- `src/tcp.rs`: veguhastina `TcpDriver`, avakirina girêdanê bi `connectx`, pêkanîna `SendFileHost` (yek `sendfile`, sînor `u64::MAX`) û şandina belavkirî ya `writev` ya `StreamVecHost`.
- `src/udp.rs`: Fîrdastandina `UdpDriver` û tomanîkirina `recvmsg_x`/`sendmsg_x` ya `UdpBatchHost` û veguherîna pakêteke pakêt.
- `src/uds.rs`: Fîrdastandina `UdsDriver`; navnîşanên qada Unix, girêdan û berhevkirina rêyên kevn ji hêla motorê parvekirî û `hio_posix::uds` ve tên peydan.
- `src/fs.rs`: Kontrolê `MacFile` a ne-dîtbar, girêdana `FsBlockHost`, fîrdastandina `FsDriver` û `SendFileDriver`; `file_alloc` navberê berî danîna herma diskê li gorî `io_align` dervebir dike, herma diskê û operasyonên pelan ên giştî ji `hio_fsblock` in, alîkarên pelan ên POSIX ji `hio_posix` in.
- `src/fs_bulk.rs`: Lêgerîna tomanî ya `getattrlistbulk` û xwendina agahdariya volê ya `FsBulkDirDriver`; pejmarê tomanî li gorî bingeh-perrê jêrîn-bir dibe.
- `src/fs_ext.rs`: xwendin û nivîsand
- `src/net_ext.rs`: Sazkirina soketan, temaşekirina bê-wergirtin û datagramên hashkirî yên `NetExtDriver`.
- `src/uds_pass.rs`: Derbaskirina gelek handleyan bi `SCM_RIGHTS` û `MAX_PASS_FD`.
- `src/mount.rs`: Wêneya kêliyê ya tabloya montajê bi `EVFILT_FS` + `getfsstat` û yekkirina cudahiyan (bikaranîna ji nû ve ya `hio_trait::diff_mount_li`, guherînên kapasîteya mayî û giştî her du jî wekî ji nû ve montajkirin nayên jimartin); cihên handleyan bi `hio_slab::GenSlab` tên ji nû ve bikaranîn, mezinahiya blokan, kapasîteya giştî û kapasîteya berdest rasterast ji `statfs` tên girtin; parzûn berî wêneya kêliyê ya yekem tê qeydkirin, hem wêneya kêliyê hem jî `pathconf` li ser havza dîskê tên pêkanîn.
- `tests/unit/`: `kqueue.rs`、`net.rs`、`mount.rs`、`watch.rs`、`topo.rs`、`tune.rs`、`signal.rs` û `tcp.rs` analîza hedefan ji bo sererastkirina paşverû ya komitên demkî, tabloya amadebûnê, tespîtkirina platformê, pejirandina nîşanan, berdana dereng û girtina handleyan pêk tînin; ceribandinên entegre yên wekî `tests/net_ready.rs` di peldanka kokê ya `tests/` de ne.
- `examples/wake_cancel.rs`: nîşandana lêkdana nav-mîkan, valakirina alîkar, şandina di bin de û veberdina bêtegihîştî.

## Bikaranîn û navber

Mînakên tevahî yên jêrîn, ku dikarin bên xebitandin, bi [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs) re têkildar in:

```rust
//! Bexşandina nav-xebatî, valakirina alîkar û pejmarandina destpêkê ya veguhestinê li ser çerxa bûyeran a macOS a yekane.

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

  /// Dema ku nîşankerek destûra nûvegerandinê dide.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Navbera du bexşandinên nûvegerandê.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Sînorê rawestandina kurt ji bo bidawîkirina nîşankerek.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Hejmara nûneran ku hilberîner bi her bexşandinê vedixîne.
  const ITEM_CNT: usize = 3;

  /// Çavkaniyên alîkar ku çerx berî û paşî her rawestandînê vala dike.
  struct DrainHook {
    /// Hejmara nûneran ku hilberîner vexistîne lê çerx hînê valakiriye.
    pending: Arc<AtomicUsize>,
    /// Hejmara nûneran ku vê koma li ser jiyanê çerxê vala dike.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Nîşankerek bide mebest.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS nikare nîşana xebatê bihêle, ji ber vê yê dema rêzandinê qasima kalîteya xizmetê ya tekneya hilbijartî dixwaze,
    // û nîşana hevgirtîbûna pejmarê Mach li dû ve zêde dike.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Çerx tenê referensa qels dide, çavkanî xwe bi xweyî bihêz dike.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Xebata asayî ya xebata xebatê çerxê qezenc nake, ji ber vê yê tenê hejmara bexşandinê zêde dike,
    // û kar ji bo valakirina alîkar vedixîne.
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
    // Bexşandinê ku berî vegerandina çerxê bo rewşa bêkar bigihêje, tenê gerdûna paşînê dibe
    // lêgerîna ne-blokeker bê bûyerên navendî, ji ber vê yê nûveger bi domdarî bexşîne, heta ku bûyereke bexşandînê bi rastî were biristîn.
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

    // Ceribandina bingehîn tu guherîna navendî napejmarîne, ji ber vê yê berdana tu tiştê nayê pêşxistin.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Rawestandina sînorî her çend temam nebe jî dema demjimêrê bi dawî bibe vedigere.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Berhevkirina bêkar pejmaran ku fêrîya valakirî berhiştibe vala dike.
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

### Pêvegera bingehîn û lêkdana nav-mîkan

- `MacPlatform` `Platform` pêkanîne, `probe_topo` `MacTopo` vedigere, `new_driver` `Rc<MacDriver>` yê ku bi xebata nû ve girêdayî ye û `MacWake` yê ku dikare nav-xebatî were veguhestin çêdike, û hewl dide ku xebata nû wekî `QOS_CLASS_USER_INTERACTIVE` bihêle. `MacDriver::new` bi heman awayî tê bikaranîn; `new_with_tick` raster qatê rawestandînê distîne.
- `MacDriver` `IoDriver` pêkanîne, `flush_submit`, `submit_wait`, `reclaim_idle` û `local_wake` pêşkêş dike. `submit_wait(None)` heta temamîbûn, bexşandin an nîşanekê rawestîne, `Some(d)` dema rawestandînê sînordar dike; piştî danîna qatê, rawestandina ne-sifir li qatê jêrîn-bir dibe, bê qat an sifir dema rawestandînê wekî berê dimîne, dem-derbasbûna zêdetir ji `i32::MAX` saniyan tê kurtkirin.
- `MacDriver` ji bilî `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` û `register_aux_drain` jî heye. Piştî vekirina `net`, `ready_live_cnt` û `ready_seg_cnt` pêşkêş dike; piştî vekirina `fs`, `fs_pool_started` û `fs_pool` pêşkêş dike.
- `AuxDrain::drain` hejmarê nûvebarên vê zextê vedigere. `submit_wait` berî xewê û piştî veguhastinê çavkarîya çavkarîkî du caran dide, ji ber vê yê nûvebarên ku mezin dixe nayên çavkarîkirin, nûvebarên ku mîlên din dixin bi lêkdanê digihîn.
- `MacWake` `RemoteWake` mehnûs dike; `wake` di her mîlek de dikare were danîn. Piştî girtina destekê, banga wê vala dibe; dema xalê armanc çal e, tenê nîşana hevpar tê guhertin; dema armanc bêtegihîştî be, `EVFILT_USER` tê derxistin.

### Dîtina toposê û demsal

- `MacTopo` `Topology` mehnûs dike; `hw.nperflevels` û `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` dixwîne; asta sifir wekî gerdûna xerakî û yên din wekî gerdûna kar-bilind destnîşan dike; dema ev dar tune be, vegerîna `hw.logicalcpu`, `hw.ncpu` û `hw.physicalcpu` tê kirin.
- `pin_current` li gorî cûreya gerdûnê `QOS_CLASS_USER_INTERACTIVE` an `QOS_CLASS_UTILITY` datîne û bi `thread_affinity_policy` nîşana nêzîkbûna keşa lê dike; `pin_verify` polîtikeya nêzîkbûnê vedixwîne, dema navber pirsandina wê neçar nake, nîşana kalîteya xizmetê ya mîla cihê heyî tê bikaranîn.
- `probe_page_byte` pêşî `hw.pagesize` dixwîne, bi têkçûn vegerîne `hio_buf::page_byte()`, dîsa vegerîne 4 KiB; `probe_low_power` tenê `HIO_LOW_POWER` dixwîne, tunebûn an `0` wateya wê `false` e, ji ber têkçûna lêgerînê xelesî rawestandina xebatê nayê vekirin.
- `profile_env` bingeh-perr, hêz-kêm û pêş-birêhatî wekî `ProfileEnv` dihevre; macOS ne NUMA ne jî cgroup heye, her du dimînin girtî.
- `background_worker_init` raster dikare bo `hio_exec::BlockingCfg::with_worker_init` were veguhestin; `MacDriver` dema çêbûnê bi heman yek-destê xebata nû wekî qasima nûveger bihêlîne. Her du jî `pthread_set_qos_class_np` ji bo xebata nû bikar tînin, têkçûn tenê qasima mirasgirtî disepîne.
- `MacClock` `Clock` mehnûs dike; `now_ns` û `mono_now_ns` hemû `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` dixwînin. Ev demsal ji commpage tê dide; çavkaniya wê nakeve ser banga sîstemê û di jiyana procesê de monoton dimîne.
- Modula `platform` tenê di ava ji bo macOS-ê de heye; `IS_NATIVE` her dem rast e.

### Qasimên xwe-şopî yên amûrê

- Mezinahiya perra bi `hw.pagesize` ve tê qebûlkirin, `io_align` `max(4 KiB, page_byte)` digire; perra 16 KiB ya Apple Silicon ji ber vê yê hem berfirehiya I/O ya raster û navbera pêş-veqetandî sînordar dike.
- Çerxa bûyeran bi bingehîn dema rawestandina texsîsî ya nûvegerê diparêze; dema `new_with_tick` qatek ne-sifir bide, dem-derbasbûna sînorî li qatê jêrîn-bir dibe, sifir tenê carekê lêgerîna ne-blokeker dike.
- Tekneyên P/E bi `hw.perflevel*` ve tên diyarkirin, dema tunebûnê hemû wekî tekneyên lez tên vegerandin; çerxa bûyeran qasima nûveger digire, xebatên rawestîner dikarin qasima alîkar saz bikin, sazkirin dikare di dema çalakkirinê de bi ewlehî têk bike, xebatên ku ji berê bihûriya tekneyê heye qasima xwe ya nûkê diparêze.
- Hêz-kêm ji hêla destpêker ve bi `HIO_LOW_POWER` ve tê nîşandan (ne-vala û ne `0` wateya wê vekirin e); dema ku were danîn, runtime `Interrupt` bi zorê dike û NAPI digirê, paşxana macOS xwe hawîrdarî rewşa pîlê nake.

### Socketên gelemperî û hêzgerên qoçikê

Destpêkirina taybetmendiya `net` hewce dike.

- `UnboundSock` dastnîşanê yê hîn neyî nêçîrandina xalêyek wicîtkirin; `AsRawFd` û `AsFd` mehnûs dike; bi `domain` û `sock_type` malbat û cûreya protokolê tê dîtin û di navbera mezinan de bi nirxê tê veguhestin.
- `MacSock` socket e ku hate nêçîrandina xalê ye; `raw_fd`, `domain`, `sock_type` û `AsRawFd` dide. Ev cure navmîk nabe; dema tê valakirin cihê amadebûnê tê vegerandin.
- `MacBufPool` û `MacManagedBuf` bi rêzê ve navên alternatîf ên `hio_buf::ManagedBufPool` û `ManagedBuf` in û bi backendên din re heman pêkanînê parve dikin. Klînek `buf_cap`、`buf_len`、`live_buf_cnt`、`total_arena_cnt` û `mapped_byte_cnt` peyda dike; buffer jî `len`、`cap`、`is_empty`、`class` û `as_slice` peyda dike û `Deref<[u8]>`、`AsRef<[u8]>`、`IoBuf`、`IoBufMut` û `SetLen` pêk tîne.
- `MacDriver` pêk tîne `NetDriver` û `sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close` û `sock_drop`-a default peyda dike. Descripterên nû bi awayekî yekgirtî wekî ne-asteng, `FD_CLOEXEC` û `SO_NOSIGPIPE` tên sazkirin; li gorî `SockCfg` jî dubarekirina adresê, `TCP_NODELAY`, bafêrên şandin û wergirtinê û `IPV6_V6ONLY` tên sepandin. Herwiha `suspend_sock` û `resume_sock` hene: dema rawestana bêkêr, tenê fîltera çerxa sereke tê rakirin û handle bi şûna amadebûnê tên parastin; dema ji rawestinê tê vegerandin, li cihê xwe dîsa tên girêdan, ne dîsa tên qebûlkirin û ne jî rewşa amadebûnê tê veqetandin.
- Kodkirina navnîşanê `sin_len` an `sin6_len` tê nivîsîn; dema destşûnkirinê, berî xwendina qadan, dirêjahî bi karanîna navnîşanê û cihê têkildar tê kontrolkirin.

### Veguhestina TCP û şandina dosya

- Bi destpêkirina `tcp`, `MacDriver` `TcpDriver` mehnûs dike: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` û `tcp_shutdown`.
- `tcp_connect_with` `connectx` bang dike da ku paketa yekem bi SYN re bişîne; dema ku kernal red dike, ew xeletiyê rasterast ber bi jor ve dide û êdî bi `connect` a asayî ji nû ve hewl nade ku sedema orîjînal veşêre. Piştî ku girêdana asînkron temam bibe, `SO_ERROR` serkeftin ji redkirinê cuda dike.
- Şandin û wergirtina vektorî `readv` û `writev` bi kar tîne; 16 `iovec` an kêmtir li ser stêrkê tên danîn, zêdetir li ser heap-ê tên guhastin û bi `IOV_MAX` sînordar in. `tcp_send_zc` li Darwin-ê rêya bêtevger tune ye; wekî `tcp_send` e.
- `tcp_recv_managed` nîşana baytên ku di bûyera amadebûnê de hene dixwîne; hewce be bi `FIONREAD` û `MSG_PEEK` yek carî tê kontrolkirin, û li gorî nîşanê beşê herî biçûk ê pool-ê tê bikaranîn; dema nîşan xelet be, beşê pool-ê tê vegerandin û xew tê dayîn.
- Dema ku `fs` û `tcp` bi hev re hatine çalakkirin, `MacDriver::send_file_fd` xala ketinê ya deskreptora vala diparêze, di hundirê xwe de wê dişîne hêla hevpar `send_file_range`; `SendFileDriver::send_file_raw` piştî ku handleya pelê wekî deskreptor analîz dike, heman xala ketinê bi kar tîne. Kontrolkirin, dûrxistina bita binivîsandinê û dabeşkirina xeletiyan di hio_reactor de ne; ev crate tenê carekê `sendfile` dike: mîqdara mayî di yek derxistinê de tê şandin (`SendFileHost::TRANSFER_MAX` wekî `u64::MAX` e), Darwin di `EAGAIN` an jî di qutbûna nîşaneya de jî hejmara byteyan ku hatine pêşvebiran vedigere; ev hejmar wekî mîqdara pêşveçûna vê gavê tê dayîn hêlê.
- Dirêjahiya sifir berî clampingê `Ok(0)` vedigere: `sendfile` wê wekî şandina ber bi dawiya pelê ve şîrove dike. Dema ku dirêjahî ji sifir mezintir be, offseta ku ji sînorê jorîn ê `off_t` derbas dibe `InvalidInput` dide; navber li `off_t::MAX` tê qutkirin û nabe offseteke neyînî. Piştî her carê mayînê, deskreptora hedefê ji nû ve tê analîzkirin; handleyên ku hatine girtin berî bangkirina kernalê `EBADF` vedigerin.

### Partî-çalakiya UDP û ECN

Destpêkirina taybetmendiya `udp` hewce dike.

- `MacDriver` `UdpDriver` pêk tîne; ev pêkhatina hevaheng (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), şandin û wergirtina asînkron a pakêtên takekesî û komî (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) û rêyên bilez ên ne-blokker (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) dihewîne.
- Sînorê jorîn a her komekê ji kapasîteya komê tê diyarkirin. `recvmsg_x` û `sendmsg_x` bi rêya `dlsym(RTLD_DEFAULT, ...)` di cara yekem a bikaranînê de di têla çerxa xwe de tên analîzkirin û di yekîneya her têlê de tên parastin; ji ber vê yekê xalên destpêkê yên komî qasên atomî naxwînin. Dema sembol tune bin an `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` vegerein, ji bo her pakêtê paşve biçin `recvmsg` û `sendmsg`. Di avakirina debugê de, danîna `HIO_MAC_UDP_NO_MSG_X` rêya paşve bi zorê hebijêre; guherok û sembol li gorî her têla çerxê carekê bi hev re tên xwendin.
- `udp_send_connected` û `try_send_connected` li ser soketên girêdayî navnîşana armancê distêkin, da ku XNU bi `EISCONN` navnîşana eşkere red neke; `udp_recv_connected` û `try_recv_connected` navnîşana çavkanî distêkin û tenê hejmara baytan vedigerînin, ku bi semantîka girêdayî ya navokê re lihevhatî ye.
- `MsghdrX` li gorî `struct msghdr_x` ya XNU tê daxwazkirin; dîtinên dem-çêkirinê her qada navnîşana `msghdr` a vekirî û mezinahî û rastbûna tevahî li ser vê pêkhateyê datînin.
- Alîgirê wergirtinê bi `IP_RECVTOS` an `IPV6_RECVTCLASS` cûreya her pakêtê dixwîne; du bitên jêrîn wekî xalên kodê yên ECN tên girtin; `set_tos_ecn` li `IP_TOS` û `IPV6_TCLASS` bi cih ve tê nivîsîn.
- Şandina partiyî ya socketa girêdayî berî şandinê bi `getpeername` alîgirê duyem dixwîne û pakêt-pakêtî bi hev re dibîne; dema neyê wekhevkirin, `EISCONN` tê rapordan da ku `sendmsg_x` li ser rêya bilez a girêdanê navnîşana armancê bi bêtevgerî nebişîne.
- `set_gro` daxwazê qebûl dike lê hevgirtinê nake; `gso_max_seg` 1 vedigere; `udp_send_gso` her beşek wekî datagrama serbixwe dide banga partiyî.

### Socketên qada Unix

Destpêkirina taybetmendiya `uds` hewce dike.

- `MacDriver` `UdsDriver` mehnûs dike; `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` û `uds_shutdown` dide.
- Rê divê rêya dosyayan a ne-vala be: navên abstrakt yên ku bayta yekem NUL e tên neqetandin; NUL navxweyî û rê bi NUL-a dawî re li `sun_path` nayê girtin, ev jî xeletiyê dide; dema kodkirinê `sun_len` tê nivîsîn, dirêjahî malbata navnîşanê, rê û NUL-a dawî vedigire.
- `uds_bind` dema `EADDRINUSE` bibîne, ber bi wê rêyê ve bi datagrama testê ve girêdanê çêdike: tenê nûvebarên kevn yên ku hîn jî dosyeya socketê ne û `ECONNREFUSED` vedigerînin tên jêbirin û dîsa tê mehnûskirin; dinîroserên çal, dosyayên asayî, peldarîk û girêdanên sîmbolîk wekî ne tên guhertin.

### Berdana dereng a destan

- Destên guhdarê peldankê û guhdarê montajê dema rewşa çerxê were deynkirin tên hilweşandin; şûn û nîşander tên dayîn rêza derengmayî ya her têlê `hio_slab::DeferQueue`, û di gera din a `submit_wait` de tên girtin. Nîşander heta temamkirina `EV_DELETE` vekirî dimînin, da ku ji jêbirina guhdarên nû yên ku heman nîşana nîşanderê ji nû ve bikar tînin were dûrketin.
- `MacSignal` dema rewşa çerxê were deynkirin tê hilweşandin; şûn û nîşana nifşê tên xistin rêza derengmayî ya her têlê, û gera din a `submit_wait` valakirina şûnê, `EV_DELETE` û kêmkirina hejmarê armê yê asta pêvajoyê temam dike; dema çerx tê girtin, hêmanên mayî yên rêzê yên vê çerxê rasterast tên avêtin, ji ber ku vemirandin hemû bi awayekî yekgirtî berda ye.
- Dema rêza valakirina soketan vala be, neçûna referensa qels û berawirdkirina xwedî tên derbas kirin, gerdûnên bêkar hîn vê barê nadin.
- `MacDirWatch` tenê bûyerên qirêjbûna asta peldankê çêdike (`name` vala ye, veqetandina heapê sifir e); bangker bi `FsBulkDirDriver` re ji nû ve skan dike; `EVFILT_VNODE` ya XNU navê pelên binpeldankê nade, ji ber vê yekê handle rêyê nagire û rewşa snapshotê jî bi xwe re naxe. Dema tenê `RENAME` tê aboneyîkirin, `NOTE_WRITE` ya peldankê jî tê aboneyîkirin; guhertina navê hêmanekê di peldankê de ji ber vê yekê carekê nîşana skankirina nû ya `RenameTo` bi navê vala çêdike.
- `getfsstat` a tabloya mountê û `pathconf` a her xala mountê bi tevahî tên spartin `MacDriver::fs_pool`; bangkirinên blokker ên li ser mountên torê an jî volimên derveyî yên di rewşa xewê de, threada loopa bûyeran naqefînin.
- Guhdarîkirina montajê di `mount_watch_open` de pêşî `EVFILT_FS` qeyd dike; `mount_watch_next` ya yekem tenê xeta bingehîn ava dike; piştî wê di her dorê de pêşî `dirty` tê paqijkirin, paşê snapshota nû tê standin û cudahî tên yekxistin; tenê dema tu guhertin tune be tê rawestandin. Agahiyên ku di dema snapshotê de digihîjin, dorê din yekser hişyar dikin û nayên qutkirin. Li ser heman handle, bendewariyên hevdem li gorî rêza şandinê hejmarên snapshotê distînin; snapshotên kevn ku piştî nûkirina snapshotê vegeriyane tên avêtin û xeta bingehîn paşde nayê vegerandin.
- Bendewariyên peldankê li gorî tokena bendewariyê wakeran qeyd dikin: ya yekem inline ye; tenê dema pêşbirk çêbibe `GenSlab<Waker>` bi awayê inert tê bikaranîn. Betalkirin tenê qeyda xwe radike; hişyarkirina bûyerê hemû bendewariyên sax hişyar dike, lê `pending` hîn jî tenê ji aliyê yek bendewar ve tê standin; slotên bendewariyê yên montajê li gorî bendewaran `WaitSet` qeyd dikin; bendewariyên hevdem û betalkirin tenê qeyda xwe radikin.
- `dir_watch_close` û `mount_watch_close` xwediyetiya handle kontrol dikin; bangkirinên derveyî ji `MacDriver` re `InvalidInput` vedigerînin; handle-ên ku hatin bikaranîn hîn jî ji aliyê loopa xwediyê wan ve di dema destruktorê de tên berdan.

### Operasyonên dosya û poola diskê

Divê taybetmendiyên `fs` an `watch` bên çalak kirin; skenkirina peldankê û tabloya mountê ya `watch` heman poola dîskê ji nû ve bi kar tîne.

- `MacFile` `raw_fd`, `AsRawFd` û `Debug` dide. Dastnîşan bi `Rc<OwnedFd>` tên parastin; operasyona li ser rê dibe xweza xwe digire; piştî beşxistina future û valakirina destekê, hîn jî dawî nûveberekî dide girtina.
- `hio_fsblock::FsPool` ji hêla `MacDriver::fs_pool` ve li gorî hewceyê tê destpêkirin. `submit` `FsFuture` vedigere, `submit_batch` `Vec<FsFuture<R>>` li gorî rêza têkistanê vedigere, daketina wan hemû `(FsOutcome, R)` in; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` û `worker_qos` ji bo dîtinê tên bikaranîn.
- `FsOp` `nop`, `callback` û avakirina ne-gewreyî ya ku ji bikêr xwestina ku dastnîşan û hêzger zindî bin digire: `read_at`, `write_at`. Dema future berî wextê were valakirin, bi nîşana beşxistina çerxê yekeyê tê qutkirin; barê beşxistî li aliyê cihê dimîne û mezin dema çavkarîya bûyeran qedandinê tê valakirin.
- Di navbera mezin û mîla kar de du çerxên yek-çêker-yek-xweşkî yên 256 cih in; her du nîşanker her cihê cache-yê ya 128 baytî digirin; mîla kar berî xewê û mezin berî lêdana qeraxê `SeqCst` fence kirin da ku li ser ARM64 re-çêkirina danişîn û xwendinê lêkdana neyê windakirin. Mîla kar panîka operasyonê digire û xeletiya temamkirinê belav dike da ku cihê çerxê qet neyê windakirin.
- `MacDriver` `FsDriver` pêkanîne: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, bingehîn `file_drop`, û `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin `O_DIRECT` nîne, `Cap::direct_io` rast e, dema vekirinê bi `F_NOCACHE` pejmarê berfireh ê nîşankerê digirê, qeyrana vê nîşana dibêje vekirin têk dike; `no_cache` tenê bi hêz pejmarê digirê. Xwendin û nivîsandina asayî bi rêz `pread` û `pwrite` bo xebatên kar tên dan, dirêjahiya carekê ne zêdetir ji `i32::MAX` e; kontrolên bi `O_APPEND` li şûna wê `write` bikar tînin, ji ber ku XNU li ser `pwrite` wateya zêdekirinê diavêje.
- `SyncMode::Data` û `SyncMode::Barrier` yên `file_sync` bi `F_BARRIERFSYNC` ve diçin; `SyncMode::Full` bi `F_FULLFSYNC` ve diçe; dema qat fermana têkildar neçar neke, vegerîna `fsync` tê kirin. `fs_sync_dir` peldarîkê bi `O_DIRECTORY` vedike û paşê `F_FULLFSYNC` dike.
- `file_alloc` pêşî `[off, off + len)` li gorî `io_align` dervebir dike, paşê bi `F_PREALLOCATE` û `F_PEOFPOSMODE` heta dawîya armancê vala dike, pêşî berdewamî dixwaze, bi têkçûn berdewamî tê tunekirin û dîsa tê ceribandin; dema dervebir derbasî `i64::MAX` bibe navbera orjînal ji bo lêkolîna mezinahiyê tê parastin, daxwaza ku bi xwe derketiba sînor têkistinek ne-soz vedigere, naçivirîne.
- Nîşankerên bi `F_NOCACHE` vekirî ne li pejmarê berfireh derbas dibin, berfirehîya xwendin/nivîsînê û navbera pelan divê li sînorên `io_align` bin; aliyê pejmarê ji hêla `hio_buf::AlignedBuf` ve tê garantîkirin, `file_advise` jî `F_RDAHEAD` bikar tîne ji bo xwendina pêşîya rêzî, `Advise::DontNeed` raster vedigere.

### Ava ji-der ve ya ne-macOS

Li ser armancên ne-macOS, modûlên rêber, tor û pel nayên ceribandin, modûla `platform` jî tune ye, crate tenê modûla kokê vala diparêze. Ji ber vê yê qada kareya jorîn dikare li hawirgehan wekî Linux, Windows û hwd. ceribandin û lêkolîna nav-platforma temam bike.
