# hio_mac

hio ራንታይም የ macOS ባክ-ኤንድ፣ በ `kqueue` ስር `kevent64` መገናኛ ላይ በቀጥታ የተገነባ፤ ለአንድ-ኮር የስሪት ዙር ትፖሎጂ እና የግብ ልማት አስተዳደር፣ ከትሪድ-ከትሪድ ገፊያ፣ የሶኬት ጽዳት ማጣቀሻ፣ TCP፣ UDP፣ Unix ዶሜን ሶኬቶች እና በአስፈላጊነቱ የሚጀመር የፋይል መደብር ያቀርባል።

macOS `eventfd` የለውም፣ ሶኬቶችን ዘፈጥኛ ማስገባትም አይቻልም። `hio_mac` አንድ `kqueue` መግለጫ ሲጠቀም ዙሩን ይሸፍናል፤ ማስገባት፣ ማጽዳት እና ገፊያ በሁሉም ተመሳሳይ መንገድ ይገናኛሉ፤ ተፈጥሯ ፋይሎች በ `kqueue` አይገመግሙም፣ ለበአስፈላጊነቱ የሚጀመሩ የፋይል መደብር ቲሪዶች ይላካሉ።

## መሠረታዊ ባህሪያት

- ሁፃ ዲስክሪፕተር የፍጥን ግብጻት፤ ግብጻት፣ ማግኘት እና መቀባበብ ሁሉም አንድ `kqueue` ይጋራሉ፤ ለውጦች በ 128 ርብሻዎች ወደ ከርኔል ይሰጣሉ እና `EV_ERROR` መልስ ይነባል፣ የፍጥን ርብሻ ላይ-ገደብም 128 ነው።
- ድሮ-ጥቃት ጽዳት፡ የመጀመሪያ ጊዜ ሲጠቀም `EVFILT_READ` እና `EVFILT_WRITE` (`EV_CLEAR`) ያድባል፣ በሚቀጥል `submit_wait` ዙር በጋሻ ማስገባት ጊዜ ይመዘገባል፤ በቋሚ ክልል ግብና ላክ ለውጥ ሳይገባ፤ መጣጠፊያ ሂፍ የተጋራ ኢንጂን `hio_reactor::Sock` ይጠቀማል፣ ቀጥታ `Rc<SockReady>` የአንድ-ኮር ማጣቀሻ ይገናኛል፣ ውሃማ መስመር ያለጥቁል ነው። ማስገባት ሲከናወን ከተጠቀመ በፊት-ግድባት በቀጥታ `set_registered(true)` ይጻፋል፣ `udata` አይተርፌም እንጂ ሰገድ አይፈልግም፣ ጥንድ-ማጣሪያ ምልክት ወጪ ከለውጥ ርዝሙ ጋር አይገናኝም፤ የተጠቀመ በፊት-ግድባት በ `change_head` መመሪያ ይገታል፣ መጨረሻው አይንቀሳቀስም። በፊት-ግድባቱ በጥንድ መካከል ሲቋረጥ ጥንዱን ዘግያ ያደርጋል እና የተጠቀመውን ቁጥር ብቻ ያቀንሳል፤ ሶኬት ሲፈታ ለለውጡ ብቻ መቀብ ይጻፋል እና ተጓዳኝ ዘግያን ያስወግዳል፣ መጨረሻው በሚቀጥል ማስገባት በአንድ ጊዜ ይጠቀላል፣ ለእያንዳንዱ ሶኬት ሌሎች መቀመጫዎችን ዳግም አይቀርጥም።
- ክፍል-ከፊል ማስተላለፍ፡ መግለጫ በተጠቀመ ዙር ሲዘጋ፣ የተፈታ ድምጾች በሚመለከታቸው ዙር ይከፋፈላሉ፣ እያንዳንዱ ዙር የራሱን ክፍል ብቻ ይወስዳል፣ ሌሎች ዙሮች ቀሪ ማስተላለፊያዎች በማስታወሻ ውስጥ አይገባም፣ የጠፉ ዙሮች ክፍሎች ኒውክሊስ ከማጠናቀቁ በፊት በዚህ ቲሪድ ይቆያሉ።
- የመሠረታዊ ገጽና አሰላለፍ ራስ-ማስተካከያ፦ የ`getattrlistbulk` ቡድናዊ ቋት በ`hio_buf::page_byte()` ወደ ላይ ይጠጋጋል፤ የ`F_PREALLOCATE` ክልል በ`hio_buf::io_align()` (ከ4 KiB ያላነሰ መሠረታዊ ገጽ) ወደ ውጭ ይጠጋጋል፣ 4 KiB ከእንግዲህ የApple Silicon ገጽ መጠን ተደርጎ አይወሰድም።
- በገጾች መካከል መቀባበብ፤ `MacWake` ጋራ መቀባበብ ምልክትን እና የተመዘገበ `EVFILT_USER` ይይዛል፤ ግብጻቱ ሲሥራ ምልክቱ ብቻ ይቀያየራል፣ ግብጻቱ ሲተኛ ወይም ሲያደብቅ `NOTE_TRIGGER` በከርኔሉ ውስጥ ይገባል።
- የግብ ልማት አቀማመጥ፡ `MacTopo` ከ `hw.perflevel*` የፍጥነት ኮሮችን እና የጠቀሜታ ኮሮችን ያብራራል፣ ሲያቀምጥ `pthread` የግብ ልማት ሕዝታ ያቀምጣል እና Mach ማጣቀሻ ግርጭት ምልክት ይጨምራል፤ ክስተት ዙር `QOS_CLASS_USER_INTERACTIVE` ይወስዳል፣ የማገጃ ሥሪት ቲሪዶች በ `background_worker_init` `QOS_CLASS_UTILITY`ን ይወስዳሉ፣ ኒውክሊስ ሲገደብ መርሯ-ሕዝታ ብቻ ይቆያል፤ የዲስክ መደብር ወራሪ ሕዝታ በ `hio_fsblock` ራሱ ይጠምቀታል።
- አማራጭ የዲስክ መደብር፡ `hio_fsblock::FsPool` በየመጀመሪያ የፋይል ሥራ ይጀመራል፣ ወራሪ ቲሪዶች `QOS_CLASS_USER_INITIATED` በመጠቀም በፍጥነት ኮሮች ላይ ይገኛሉ፣ ተመጣጣኝ ኪሳራ የክላስተር-ከክላስተር ገፊያ ጊዜን ለማስወገድ፤ ሥርዓት እና ወራሪ ቲሪዶች በሁለት 128 ባት-ተጣጣፍ SPSC ኮሎች ይገናኛሉ፣ ኮላ ግድፍ በአንድ የማጣቀሻ ሂደት ውስጥ ገደቦ ( `FsOp` ≤ 48 ባት፣ `SubJob` እና `DoneJob` ≤ 64 ባት )፣ ደወላ `OpenPath` እና `IovSet` ቦክሶች ወደ መደብር ተመላሽ ይደረጋሉ።
- የተመጣጠነ መበስበስ፡ የ`MacFile` እና `MacSock` `Drop` በቀጥታ በጥሬ `file_drop` / `sock_drop` በሚሞክር ዘፈቃ መገለጫዎችን እና ቅጥያ መዝገብ ይልቀቃል፣ ስራ አያከፋፍል፣ ለዙሪያ ሥራም አይተላሳፋ
- ኦርቶጎናል የባህሪ ቁርጥራጮች፦ `net`、`tcp`、`udp`、`uds`、`fs`、`watch`、`shm`、`proc`、`tty`、`signal` እያንዳንዳቸው በተናጥል በር ይቆጣጠራሉ፣ ተጓዳኝ ፕሪሚቲቮች እንደ ፍላጎት ይገባሉ።

## ባህሪ ግባ-ገዢ

- ነባሪ ባዶ ባህሪያት፦ `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`
- `net` (በአንድነት `hio_posix/net`、`hio_reactor/net`、`ihash`、`hio_slab` ይከፍታል)፦ `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、`hio_reactor` የጋራ ዝግጁነት ሠንጠረዥ
- `tcp` (በአንድነት `net`、`hio_posix/tcp`、`hio_reactor/tcp` ይከፍታል)፦ የ`TcpDriver` አተገባበር、በ`connectx` መገናኘት、የቬክተር መላክና መቀበል、በ`kevent64_s::data` ፍንጭ የሚተዳደር ጥቅል መቀበያ
- `idle` (በአንድነት `tcp`、`hio_posix/idle`、`hio_slab/idle` ይከፍታል)፦ `IdlePoll`፣ ለትርፍ ጊዜ ቡድናዊ ክትትል የሚያገለግል የግል አንድ ጊዜ ብቻ የሚሆን `kqueue` መርማሪ
- `udp` (በአንድነት `net`、`hio_posix/udp`、`hio_reactor/udp` ይከፍታል)፦ የ`UdpDriver` አተገባበር、ቡድናዊ መላክና መቀበል、የECN መላክና መቀበል、የተገናኘ ሶኬት መዳረሻ ማረጋገጫ
- `uds` (በአንድነት `net`、`hio_posix/uds`、`hio_reactor/uds` ይከፍታል)፦ `UdsDriver`、`UdsHandlePassDriver` (የ`SCM_RIGHTS` ብዙ አያያዦች አቶማዊ ማስተላለፍ)
- `fs` (በአንድነት `hio_fsblock`、`hio_posix/fs` ይከፍታል)፦ `MacFile`、የ`hio_fsblock` የ`FsOp`/`FsPool`、ሙሉ ያልተመሳሰለ ፋይልና `FsExtDriver`、`FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (በአንድነት `hio_posix/fs`、`hio_fsblock` እና `hio_slab` ይከፍታል)፦ `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/ቧንቧ) እና `MountWatchDriver` (`EVFILT_FS` + `getfsstat`)፤ የማውጫና የመጫኛ ሰንጠረዥ ቅኝት በዲስክ ገንዳ ላይ ይከናወናል
- `shm` (በአንድነት `hio_posix/shm` ይከፍታል)፦ `ShmDriver` እና `MacShm` (`shm_open` + `mmap`)
- `proc` (በአንድነት `hio_posix/proc` ይከፍታል)፦ `ProcSpawnDriver` (የ`posix_spawnp` ነጭ ዝርዝር ውርስ、`Suspend`/`Resume`/`Kill`)
- `tty` (በአንድነት `hio_posix/tty` ይከፍታል)፦ `TtyDriver` እና `MacRawGuard`
- `signal` (በአንድነት `hio_posix/signal`、`parking_lot`、`hio_slab` ይከፍታል)፦ `SignalDriver` እና `MacSignal` (`EVFILT_SIGNAL`)

`fs` እና `tcp` በአንድ ጊዜ ሲከፈቱ፣ `MacDriver` በተጨማሪ `SendFileHost` እና `SendFileDriver`ን ይተገብራል፣ በDarwin `sendfile` አማካኝነት የፋይል ክልልን ወደ ሶኬት ያስገባል።

## ፋይል አቀማመጥ

- `src/lib.rs`፤ ሞዱል አቀማመጥ፣ ባህሪ ግባ-ገዢ እና ክሬይት መሠረት ጋራ ወጪ።
- `src/tune.rs`፡ ከፕላትፎርም የተነጻ ሙሉ-መፍትሔ፡ የግብ ልማት ሕዝታ ማገጣጠሚያ፣ የመጠባበቅ ጊዜ-መፈናጸፍ በለክ ማጠጋጋት፣ `io_align` ክልል ማጠጋጋት እና ፍለጋ መመለሻ፣ በሕንዳይ ያልሆነ ዳሪኒን ሃስት ላይ ብቻ-መሞከሪያ ይቻላል።
- `src/topo.rs`፡ `MacTopo` ትፖሎጂ ማብራራት እና የግብ ልማት አቀማመጥ፣ መሠረት ገጽ እና ዝቅተኛ ባትሪ ፍለጋ፣ `MacClock`፣ `mono_now_ns`።
- `src/wake.rs`፤ ጋራ መቀባበብ ምልክት እና `EVFILT_USER` መቀባበብ ግንባታ `MacWake`።
- `src/kqueue.rs`፦ `MacPlatform`、`MacDriver` እና የ`kevent64` ክስተት ዑደት、የጋራ ዝግጁነት ሁኔታ `ReactorInner`፤ ጊዚያዊ ዝርዝሩ በ`change_head` ጠቋሚና በመቃብር ምልክት ሶኬት-በ-ሶኬት መንቀሳቀስን ያስወግዳል፣ `compact_dead_change` በሚቀጥለው ማስገቢያ ጊዜ አንድ ጊዜ ይጨምቃል፣ ልቀትና የመጻፍ ፍላጎት ለውጦች ወደ `hio_slab::DeferQueue` ይገባሉ፣ ረዳት የማፍሰሻ ምዝገባ `hio_posix::aux`ን እንደገና ይጠቀማል።
- `src/watch.rs`፦ የማውጫ、የሂደት መውጣትና የእርቃን ገላጭ ክትትል `WatchDriver` አተገባበር፤ የማስገቢያ ሰንጠረዡ `hio_slab::GenSlab`ን እንደገና ይጠቀማል፣ የክትትል ማስመሪያው ከፍተኛ ቢት የwatch ምልክትን ይይዛል፣ የተዘጉ አያያዦች ወደ `DeferQueue` መዘግየት ወረፋ ይገባሉ።
- `src/net.rs`፡ `UnboundSock`፣ `MacSock`፣ `MacBufPool`፣ `MacManagedBuf`፣ `ReactorHost` መፈጠር፣ እንዲሁም `NetDriver` / `NetStdDriver` ወደ የተጋራ ኢንጂን ማስተላለፍ።
- `src/tcp.rs`፦ የ`TcpDriver` ማስተላለፍ、በ`connectx` መገናኘት、የ`SendFileHost` አተገባበር (አንድ ጊዜ `sendfile`፣ የላይኛው ገደብ `u64::MAX`) እና የ`StreamVecHost` `writev` ተበታትኖ መላክ።
- `src/udp.rs`፡ `UdpDriver` ማስተላለፍ እና `UdpBatchHost` ስር `recvmsg_x`/`sendmsg_x` ጋሻ-ሥራ እና በፓኬት-ብቻ መመለሻ።
- `src/uds.rs`፡ `UdsDriver` ማስተላለፍ፤ Unix ዶሜን አድራሻ፣ ጣጣፊ እና የተረፉ መንገዶችን መገኛት በተጋራ ኢንጂን እና `hio_posix::uds` ይሰጣሉ።
- `src/fs.rs`፡ ውስብስብ `MacFile` ሂፍ፣ `FsBlockHost` ጣጣፊ፣ `FsDriver` እና `SendFileDriver` ማስተላለፍ፤ `file_alloc` ወደ የዲስክ መደብር ከመስጠቱ በፊት ክልሉን በ `io_align` ይጠጋጋል፣ የዲስክ መደብር እና አጠቃላይ የፋይል ሥራዎች ከ `hio_fsblock`፣ POSIX የፋይል ረዳቶች ከ `hio_posix` ይመጣሉ።
- `src/fs_bulk.rs`፡ `FsBulkDirDriver` ስር `getattrlistbulk` ጋሻ-ማስታወስ እና የቮሌም መረጃ ማንባት፤ የጋሻ ቡፈር በመሠረት ገጽ ወደ ላይ ይጠጋጋል።
- `src/fs_ext.rs`፦ የ`FsExtDriver` ተበታትኖ ማንበብና መጻፍ、የክልል መቆለፊያ、አገናኞችና የጊዜ ማህተሞች።
- `src/net_ext.rs`፦ የ`NetExtDriver` ሶኬት ማስተካከያ、ወጪ የማይፈጅ ማየትና ተበታትኖ ዳታግራም።
- `src/uds_pass.rs`፦ የ`SCM_RIGHTS` ብዙ አያያዦች ማስተላለፍና `MAX_PASS_FD`።
- `src/mount.rs`፦ የ`EVFILT_FS` + `getfsstat` የመጫኛ ሰንጠረዥ ቅጽበታዊ ምስልና ልዩነት ውህደት (`hio_trait::diff_mount_li`ን እንደገና ይጠቀማል፣ ቀሪና ጠቅላላ አቅም ለውጦች እንደ እንደገና መጫን አይቆጠሩም)፤ የአያያዥ ማስገቢያ ቦታ `hio_slab::GenSlab`ን እንደገና ይጠቀማል፣ የብሎክ መጠን、ጠቅላላ አቅምና አስተማማኝ አቅም ከ`statfs` በตรง ይወሰዳሉ፤ ማጣሪያው ከመጀመሪያው ቅጽበታዊ ምስል በፊት ይመዘገባል፣ ቅጽበታዊ ምስሉና `pathconf` ሁለቱም በዲስክ ገንዳ ላይ ይከናወናሉ።
- `tests/unit/` ውስጥ ያሉት `kqueue.rs`፣ `net.rs`፣ `mount.rs`፣ `watch.rs`፣ `topo.rs`፣ `tune.rs`፣ `signal.rs` እና `tcp.rs` ለጊዜያዊ ማከማቻ ምርጫ፣ ለዝግጁ ሰንጠረዥ፣ ለመድረክ ማዳሰቢያ፣ ለምላሽ ምልክት፣ ለዘግይቶ መለቀቅ እና ለመዝጋት ሃንድል የሚያስፈልጉትን የዒላማ ትንተና ይሸፍናሉ፤ `tests/net_ready.rs` ያሉ የውህደት ሙከራዎች በ `tests/` ሥር ዋና ሥርዓት ውስጥ ይገኛሉ።
- `examples/wake_cancel.rs`፤ በገጾች መካከል መቀባበብ፣ ማገጃ ማጸፈገፍ፣ ጊዜ-መቆም ግብጻት እና ነፃ ማግኘት ዘርፊ።

## መጠቀም እና ኢንተርፌስ

ከዚህ በታች ያለው ሙሉ በሙሉ የሚሠራ ምሳሌ ከ [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs) ጋር ይዛመዳል፦

```rust
//! ! በአንድ macOS ክስተት ዙር ላይ ከትሪድ-ከትሪድ ገፊያ፣ የረዳት ማፍረጅ እና ያደቡ ማስገባት።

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

  /// ላኪ ሥራ ለሚፈቀድ ያለው ጊዜ።
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// ላኪ ሁለት ገፊያዎች መካከል ያለው ልዩነት።
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// ሙከራውን ለመጨረስ የሚሰጠው አጭር-መጠባበቅ ገደብ።
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// ጋሪ (ፕሮዳዬረር) በእያንዳንዱ ገፊያ የሚገባ የእረጋ ቁጥር።
  const ITEM_CNT: usize = 3;

  /// ዙሩ በእያንዳንዱ መጠባበቅ ከፊትና ከፊት የሚያፈፍስ የረዳት ምንጭ።
  struct DrainHook {
    /// ጋሪያ (ፕሮዳዬረር) ያገባው ነገር ግን ዙሩ ዘላለው ባለፊት የፈታው እረጋዎች ቁጥር።
    pending: Arc<AtomicUsize>,
    /// ይህ ግዙፍ በዙሩ ሕይወት-አስተዳደር ውስጥ የፈታው እረጋዎች ቁጥር።
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// ሙከራውን ሥራ።
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ቲሪድ መለያን በቋሚ መስረቅ አይችልም፣ ሲያቀምጥ የተመረጠውን ኮር የግብ ልማት ሕዝታ ይጠይቃል፣
    // እና አጠገቡ Mach ማጣቀሻ ግርጭት ምልክት ይጨምራል።
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // ዙሩ ደካማ መገብነት ብቻ ይይዛል፣ ምንጩም የራሱን ሕይወት-አስተዳደር በራሱ ያደንጋል።
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // ተፈጥሯ የኦ.ኤ.ሲ. ቲሪድ ዙሩን አይይዝም፣ ስለዚህ የገፊያ ቁጥርን ብቻ ይፍጥራል፣
    // እና ለረዳት ማፍረጅ ሥራ ይገባል።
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
    // ዙሩ ወደ ደወላ ከመመልሱ በፊት የሚደርስ ገፊያ፣ የሚቀጥል ዙር ያለ ኒውክሊስ ክስተት
    // ያልጋጠመ ማስታወስ እንጂ ሊሆን ስለሚችል፣ ላኪ እውነተኛ ገፊያ ክስተት እስኪገኝ ድረስ ይገፋል።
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

    // መሠረታዊ ግንባታ ምንኳን ኒውክሊስ ለውጥ አይያዝም፣ ስለዚህ ማፍስሳት ምንም አይገባም።
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // ድንበር-ሌባለ መጠባበቅ እንኳ ሳይጠናቀቅ፣ ገዴው ሲያልፍ ይመለሳል።
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // የደወላ መገኛት ከኪሳራ ማፍረጅ የተረፉ ቡፈሮችን ያፈታል።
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

### መሠረታዊ ግንባታ እና በገጾች መካከል መቀባበብ

- `MacPlatform` `Platform` ያከናውናል፣ `probe_topo` `MacTopo` ይመልሳል፣ `new_driver` ከአሁን ቲሪድ የተጣጣፈ `Rc<MacDriver>` እና ከትሪድ-ተረፈ የሚላከ `MacWake` ይፈጥራል፣ ከአሁን ቲሪድ ወደ `QOS_CLASS_USER_INTERACTIVE` ማቀመጥንም በብቃት ይሞክራል። `MacDriver::new` ተመጣጣኛ ነው፤ `new_with_tick` የመጠባበቅ ሌክ በቀጥታ ይቀበላል።
- `MacDriver` `IoDriver` ያከናውናል፣ `flush_submit`፣ `submit_wait`፣ `reclaim_idle` እና `local_wake` ይሰጣል። `submit_wait(None)` እስኪጠናቀቅ፣ እስኪገፋ ወይም እስኪፈጠር ድረስ ይጠብቃል፣ `Some(d)` የመጠባበቅ ጊዜ ይገድባል፤ ሌክ ከተጫነ በኋላ ዜሮ-ያልሆነ መጠባበቅ ወደ ሌኩ ይጠጋጋል፣ ሌክ ሳይገደበ ወይም ዜሮ መጠባበቅ ጊዜውን ይቆይታል፣ ከ `i32::MAX` ሰከንድ በላይ የሆነ ጊዜ-መፈናጸፍ ይቆራል።
- `MacDriver` በተጨማሪ `cfg`፣ `timer_tick_ns`፣ `kq_fd`፣ `wake_event_cnt`፣ `pending_change_cnt` እና `register_aux_drain` አሉት። `net` ከተከፈተ `ready_live_cnt` እና `ready_seg_cnt` ይሰጣል፤ `fs` ከተከፈተ `fs_pool_started` እና `fs_pool` ይሰጣል።
- `AuxDrain::drain` በዚህ ዙር የተቀለጠ ቁጥርን ይመልሳል። `submit_wait` ከመተኛ በፊት እና ከመመለስ በኋላ የተመዘገቡን ምንጮች ሁለት ጊዜ ያጸፋል፣ ስለዚህ ግብጻቱ ገጽ የሚግፋ ነገሮች ለጠባብ አይጠበቁም፣ ሌሎች ገጾች የሚግፉ ነገሮች ከማቀባበብ ጋር ይደርሳሉ።
- `MacWake` `RemoteWake` ይገንባል፣ `wake` በማንኛውም ገጽ ሊጠበቅ ይችላል። መሣሪያ ሲዝጋ ጥያቄው ባዶ ይሆናል፤ ግብጻቱ ሲሥራ ምልክቱ ብቻ ይቀያየራል፣ ግብጻቱ ነፃ ሲሆን `EVFILT_USER` ይነቀቃል።

### ቶፕሎጂ ማግኘት እና ሰዓት

- `MacTopo` `Topology` ይገንባል፣ `hw.nperflevels` እና `hw.perflevel{level}.logicalcpu`፣ `hw.perflevel{level}.physicalcpu` ይነባል፤ ደረጃ ዜሮ ግብር-ኮር ተብሎ ይጠራል፣ ሌሎቹ ኢፊሸን-ኮር፤ ይህ ቅጂ ሲጠፋ ወደ `hw.logicalcpu`፣ `hw.ncpu` እና `hw.physicalcpu` ይመለሳል።
- `pin_current` ከኮር ዓይነት ጋር `QOS_CLASS_USER_INTERACTIVE` ወይም `QOS_CLASS_UTILITY` ይገልጻል፣ `thread_affinity_policy` ማረኪያ-ፍጥን-መስመርን ይጽፋል፤ `pin_verify` ፍጥን-መስመርን ይነባል፣ ከርኔሉ ጥያቄን ሲያግዝ ገጹ የግብር ጥራት ምልክት ይጠቀማል።
- `probe_page_byte` በመጀመሪያ `hw.pagesize` ያነባል፣ ሲጥፋ ወደ `hio_buf::page_byte()` ይመለሳል፣ ወደ 4 KiB ይመለሳል፤ `probe_low_power` `HIO_LOW_POWER` ብቻ ያነባል፣ ሳይኖር ወይም `0` ከሆነ `false`፣ ፍለጋ ሲጥፋ የሚሆን ማኪን-ፖሊንግ አይከፈትም።
- `profile_env` መሠረት ገጽ፣ ዝቅተኛ ባትሪ እና ቀደም-ማስቀመጥን ወደ `ProfileEnv` ይጠቃል፤ macOS NUMA እና cgroup የለውም፣ ሁለቱም ዝግ ይቆያሉ።
- `background_worker_init` በቀጥታ ወደ `hio_exec::BlockingCfg::with_worker_init` ይላካል፤ `MacDriver` ሲፈጠር በተመሳሳይ አሜሬ አሁን ቲሪድን ወደ ግብነት-ጾራ ያድርጋል። ሁለቱም `pthread_set_qos_class_np` በመጠቀም አሁን ቲሪድ ያስቀምጣሉ፣ ሲጥፋ መርሯ-ሕዝታ ብቻ ይቆያል።
- `MacClock` `Clock` ይገንባል፣ `now_ns` እና `mono_now_ns` ሁሉም `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` ይነባሉ። ይህ ሰዓት በ commpage ይሰጣል፣ ውሂብ-መሳብ ወደ ሥር-ጥያቄ አይገባም፣ ከፕሮሰስ መኖሪያ-ጊዜ ውስጥ አይደለም ይቆያል።
- `platform` ሞዱል በ macOS ግንባታ ብቻ አለ፣ `IS_NATIVE` ሁልጊዜ ትክክል ነው።

### የሃርድዌር ራሱን-ማስማማተኛ ደረጃ

- ገጽ መጠን `hw.pagesize` በመሠረት ሲሆን፣ `io_align` `max(4 KiB, page_byte)` ይወስዳል፤ Apple Silicon 16 KiB ገጽ ስለዚህ በአንድ ጊዜ ቀጥታ I/O ቡፈርን እና ቀደም-የተገደበ ክልልን ይገድባል።
- ክስተት ዙር በመጀመሪያ ጠሪው ትክክለኛ መጠባበቅን ይቆይታል፤ `new_with_tick` ዜሮ-ያልሆነ ሌክ ሲያስገባ፣ ድንበር-ሌባለ ጊዜ-መፈናጸፍ ወደ ሌኩ ይጠጋጋል፣ ዜሮ ጊዜ-መፈናጸፍ አንድ ጊዜ ብቻ ያልጋጠመ ማስታወስ ያደርጋል።
- P/E ኮሮች በ `hw.perflevel*` ይወሰናሉ፣ ሳይኖር ሁሉም ወደ ፍጥነት-ኮር ይመለሳሉ፤ ክስተት ዙር ግብነት-ጾራ ይወስዳል፣ የማገጃ ቲሪዶች መሣሪያ-ጾራ ማቀመጥ ይችላሉ፣ ማስቀመጥ በሥራ ሂደት ውስጥ በርግን መጥፋት ይችላል፣ ቀደም ከኮር የተጣጣፉ ቲሪዶች የራሳቸውን ኮር-ጾራ ይቆይታሉ።
- ዝቅተኛ ባትሪ በጀመሪያው በ `HIO_LOW_POWER` ይገለጻል (ባዶ-ያልሆነ እና `0`-ያልሆነ ከሆነ ይከፈታል)፤ ሲቀመጥ ራንታይሙ `Interrupt`ን ያስገድዳል እና NAPI ይዘጋል፣ macOS ባክ-ኤንድ የባትሪ ሁኔታ በራሱ አይገመትም።

### ጋራ ሶጅቶች እና ቡፎሮች

`net` ባህሪ ግብጻት ያስፈልጋል።

- `UnboundSock` ወደ ማንኛውም ግብጻት ያልተመሠረተ ዲስክሪፕተርን ይሸፍናል፣ `AsRawFd` እና `AsFd` ይገንባል፣ `domain`፣ `sock_type` በፕሮቶኮል ስምዋይ እና ዓይነት ይመለከታሉ፣ በግብጻቶች መካከል በቁጥር ይገዛሉ።
- `MacSock` በግብጻቱ የተሳፈነ ሶጅት ነው፣ `raw_fd`፣ `domain`፣ `sock_type` እና `AsRawFd` ይቀርባል። ይህ ዓይነት በገጾች መካከል አይጓዝም፣ ሲጠፋ ግብጻት ክፍሉን ይመልሳል።
- `MacBufPool` እና `MacManagedBuf` በቅደም ተከተል `hio_buf::ManagedBufPool` እና `ManagedBuf` የሆኑ የዓይነት ስሞች ሲሆኑ፣ ከሌሎች የኋላ-ወገን አገልግሎቶች ጋር ተመሳሳይ አፈጻጸምን ይጋራሉ። ሙጫው `buf_cap`፣ `buf_len`፣ `live_buf_cnt`፣ `total_arena_cnt` እና `mapped_byte_cnt`ን ይሰጣል፤ ባፈሩ ደግሞ `len`፣ `cap`፣ `is_empty`፣ `class`፣ `as_slice`ን ይሰጣል፣ እንዲሁም `Deref<[u8]>`፣ `AsRef<[u8]>`፣ `IoBuf`፣ `IoBufMut` እና `SetLen`ን ያከናውናል።
- `MacDriver` `NetDriver`ን ያከናውናል፤ `sock_open`፣ `sock_adopt`፣ `sock_from_std_tcp`፣ `sock_from_std_udp`፣ `buf_pool_new`፣ `sock_close` እና መደበኛውን `sock_drop` ይሰጣል። አዳዲስ ዲስክሪፕተሮች በሁሉም ጊዜ ያልተገቱ ሆነው፣ `FD_CLOEXEC` እና `SO_NOSIGPIPE` እንዲሆኑ ይዘጋጃሉ፤ እንዲሁም በ `SockCfg` መሠረት የአድራሻ መደጋገም፣ `TCP_NODELAY`፣ የመቀበያና የመላኪያ ባፈር እና `IPV6_V6ONLY` ይተገበራሉ። በተጨማሪም `suspend_sock` እና `resume_sock` አሉ፤ በዕረፍት ላይ ሲቀመጡ የዋናውን ዑደት ማጣሪያ ብቻ ያስወግዳሉ፣ ሃንድሉንና የዝግጁነት ቦታውን ግን ይጠብቃሉ፤ ከዕረፍት ሲነቃ ደግሞ በቦታው እንደገና ይገናኛሉ፣ ሳይመለሱ አይቀበሉም፣ የዝግጁነት ሁኔታም አያከፍሉም።
- አድራሻ መጻጫ ወደ `sin_len` ወይም `sin6_len` ይጻፋል፤ ማንቀስጣጅ ጊዜ ርጅም ይቆጠባል ከአድራሻ ስምዋይ እና ተገባው ቅጂ ጋር፣ ከዚያ ግለ-ገጽ ይነባል።

### TCP ግብጻት እና ፋይል ማስተላለፍ

- `tcp` ባህሪ ሲገፈት፣ `MacDriver` `TcpDriver` ይገንባል፤ `tcp_bind`፣ `tcp_listen`፣ `tcp_local_addr`፣ `tcp_peer_addr`፣ `tcp_set_nodelay`፣ `tcp_accept_unbound`፣ `tcp_connect`፣ `tcp_connect_with`፣ `tcp_recv`፣ `tcp_recv_managed`፣ `tcp_recv_vec`፣ `tcp_send`፣ `tcp_send_zc`፣ `tcp_send_vec` እና `tcp_shutdown`።
- `tcp_connect_with` `connectx`ን በመጠቀም የመጀመሪያውን ፓኬት ከ SYN ጋር በአንድ ጊዜ ይልካል፤ ከርነሉ ሲነቃ በቀጥታ ያውን ስህተት ወደ ላይ ያስተላልፋል፣ በመደበኛው `connect` እንደገና ለመሞከር ሳይጠብቅ የመጀመሪያውን ምክንያት አይተካም። የአሲንክሮናስ ግንኙነት ሲጠናቀቅ `SO_ERROR`ን በመጠቀም ስኬትን ከምንቆሰክት ይለያያል።
- ቬክተር ላም/ወረዳ `readv` እና `writev` ይጠቀማል፤ 16 ውስጥ `iovec` በስፓቅ ላይ ይቆያል፣ ከዚያ በላይ በሂፕ ላይ ይጓዛል እና `IOV_MAX` ይገደባል። `tcp_send_zc` በ Darwin ላይ ዜሮ-ኮፒ መንገድ የለውም፣ ከ `tcp_send` ይመሳሳል።
- `tcp_recv_managed` ግብጻቱ ፍጥን የሚያስተላልፈውን ባይት ምልክት ይነባል፣ ከፈጣሪ `FIONREAD` እና አንድ `MSG_PEEK` ይጠቀማል፣ ከዚያ ምልክቱን በመጠቀም ከፍተኛ ሳይዝ ላይ ቡፎር ክፍል ይበዛል፤ ምልክቱ ሲያጣ ቡፎር ክፍሉን ይመልሳል እና ዳግም ይተኛል።
- `fs` እና `tcp` በአንድ ጊዜ ሲከፈቱ፣ `MacDriver::send_file_fd` የቀጥታ ዲስክሪፕተር መግቢያን ይጠብቃል፣ በውስጥም ወደ የጋራው መሠረታዊ `send_file_range` ያስተላልፋል፤ `SendFileDriver::send_file_raw` ደግሞ የፋይል ሃንድሉን ወደ ዲስክሪፕተር ከተነተነ በኋላ ወደዚያው መግቢያ ይሄዳል። ማረጋገጥ፣ የመጻፊያ ፍቃድን ማስወገድ እና ስህተቶችን መመደብ በ hio_reactor ውስጥ ይከናወናሉ፤ ይህ crate ደግሞ አንድ ጊዜ ብቻ `sendfile` ያደርጋል፦ የቀረውን መጠን በአንድ ጊዜ ይላካል (`SendFileHost::TRANSFER_MAX` `u64::MAX` ነው)፤ Darwin በ `EAGAIN` ወይም በምልክት ምልክት ሲቋረጥም የተላኩትን ባይቶች ይመልሳል፣ ይህ መጠንም በዚህ ደረጃ የተራመደው መጠን ሆኖ ወደ መሠረታዊው ይላካል።
- ዜሮ ርዝመት ከመያዝ በፊት `Ok(0)`ን ይመልሳል፤ `sendfile` ይህንን እንደ ፋይሉ መጨረሻ ላይ ለመላክ የሚደረግ ጥሪ ይወስደዋል። ርዝመቱ ከዜሮ በላይ ሲሆን፣ ማፈንገጫው ከ `off_t` ከፍተኛ ወሰን ሲበላይ `InvalidInput` ይሰጣል፤ ክልሉም በ `off_t::MAX` ላይ ይቆራረጣል፣ ወደ አሉታዊ ማፈንገጫም አይዞርም። በእያንዳንዱ ማጠባበቂያ በኋላ የዒላማውን ዲስክሪፕተር እንደገና ይተነተናል፤ ዝግ የሆነ ሃንድል ከከርነል ጥሪው በፊት `EBADF`ን ይመልሳል።

### UDP ርብሻ-ፍጥን እና ECN

`udp` ባህሪ ግብጻት ያስፈልጋል።

- `MacDriver` `UdpDriver`ን ያከናውናል፤ ይህም የማመሳሰያ ኮንፊግሬሽን (`udp_bind`፣ `udp_connect`፣ `udp_local_addr`፣ `set_gro`፣ `gso_max_seg`፣ `set_tos_ecn`፣ `set_ttl`፣ `dont_frag_ok`)፣ የአሲንክሮናስ የአንድ ፓኬትና የቡድን መቀበያና መላኪያ (`udp_recv_from`፣ `udp_recv_connected`፣ `udp_send_to`፣ `udp_recv_batch`፣ `udp_send_batch`፣ `udp_send_gso`) እንዲሁም ያልተገቡ ፈጣን መንገዶች (`try_recv_from`፣ `try_recv_connected`፣ `try_send_to`፣ `try_recv_batch`፣ `try_send_batch`፣ `try_send_gso`)ን ያካትታል።
- የአንድ ባች የላይኛው ገደብ በባች አቅም ይወሰናል። `recvmsg_x` እና `sendmsg_x` በ `dlsym(RTLD_DEFAULT, ...)` አማካኝነት በሚያስተናግደው ዑደት ክር ለመጀመሪያ ጊዜ ሲጠቀሙ አንድ ጊዜ ተብራርተው በክር አካባቢ ክፍል ውስጥ ይሸጎጣሉ፤ የባች መግቢያው ስለዚህ አቶሚክ መጠን አያነብም። ምልክቱ ሲጠፋ ወይም `ENOSYS`፣ `ENOTSUP`፣ `EOPNOTSUPP` ሲመልስ በየጥቅሉ ወደ `recvmsg` እና `sendmsg` ይመለሳል። የማረሚያ ግንባታ `HIO_MAC_UDP_NO_MSG_X` ን ማዘጋጀት ወደ መመለሻ መንገድ ለመሄድ ያስገድዳል፤ ተለዋዋጮቹና ምልክቶቹ አንድ ላይ በዑደት ክር አንድ ጊዜ ይነበባሉ።
- `udp_send_connected` እና `try_send_connected` በተገናኘ ሶኬት ላይ የመድረሻ አድራሻውን አያካትቱም፣ XNU ግልጽ አድራሻን በ `EISCONN` እንዳይክድ ለማስወገድ፤ `udp_recv_connected` እና `try_recv_connected` የምንጭ አድራሻውን አያካትቱም እና የባይት ብዛትን ብቻ ይመልሳሉ፣ ከከርነሉ የተገናኘ ትርጉም ጋር በተጣጣመ መልኩ።
- `MsghdrX` ከ XNU `struct msghdr_x` ይገለጻል፣ ግንባታ-ጊዜ ማረጋገጫ ጋራ `msghdr` እያንዳንዱን ገጽ ማዕጫና ሙሉውን መጠን፣ ማዕጫና ቅርጽ ወደ ይህ ቅጂ ይያያዛል።
- ላማ ወጪ `IP_RECVTOS` ወይም `IPV6_RECVTCLASS` በመጠቀም ጥቅስ-በ-ጥቅስ የፍሰት ክፍል ይነባል፣ ከፍተኛ ሁለት ሳጥኖችን እንደ ECN ኮድ ይወስዳል፤ `set_tos_ecn` `IP_TOS` እና `IPV6_TCLASS` ይጻፋል።
- የተገናኘ ሶጅት ርብሻ ግብጻት መጀመሪያ `getpeername` በመጠቀም ግራ-ጫን ይነባል እና ጥቅስ-በ-ጥቅስ ይነጻጸራል፣ ሲተጣ `EISCONN` ይነግራል፣ `sendmsg_x` በግንባታ ፈጥ-መንገድ ላይ ዕድገት አድራሻን በማይገባ ማስወገድ ይከላከላል።
- `set_gro` ጥያቄውን ይቀበላል ነገር ግን ህልዋ አይገዛም፣ `gso_max_seg` 1 ይመልሳል፤ `udp_send_gso` እያንዳንዱን ቅጂ እንደ ነጻ ጥቅስ ለርብሻ ጥያቄ ይሰጣል።

### Unix ወሰን ሶጅቶች

`uds` ባህሪ ግብጻት ያስፈልጋል።

- `MacDriver` `UdsDriver` ይገንባል፣ `uds_bind`፣ `uds_listen`፣ `uds_accept_unbound`፣ `uds_connect`፣ `uds_recv`፣ `uds_send` እና `uds_shutdown` ይቀርባል።
- መንገድ ከፍተኛ ያልሆነ የፋይል-ስርዓት መንገድ መሆን አለበት፤ የመጀመሪያ ባይት NUL የሆነ አብስትራክት ስም ይገደባል፣ ውስጣዊ NUL እና መንገድ በ `sun_path` ርጅም ሲገባ ወይም መጨረሻ NUL ሲያጣ ግጠም ይገፋል፤ መጻጫ ጊዜ `sun_len` ይጻፋል፣ ርጅም ከአድራሻ ስምዋይ፣ መንገድ እና መጨረሻ NUL ጋር ይሸፍናል።
- `uds_bind` `EADDRINUSE` ሲገጣ ይህን መንገድ ጥቅስ ጠቅስ ግንባታ ያደርጋል፤ ጥቅስ-ፋይል ሆኖ `ECONNREFUSED` የሚመልስ ያረገ መዝገብ ብቻ ይሰረዝ እና ዳግም ይሞከራል፣ ንቁ ሰማሪ፣ ባዶ ፋይል፣ ዳይሬክቶሪ እና ሲም-ገዙይ በሆነበሉ ይቆያሉ።

### የሃንድል የዘግየት መልቀቅ

- የዳይሬክቶሪ እና የማውንት አዳማጮች ሃንድሎች የሉፕ ሁኔታ በተውሶ ጊዜ ሲጠፉ፣ ስሎቶቹን እና ዲስክሪፕተሮቹን ለክር-አካባቢያዊው `hio_slab::DeferQueue` የዘግየት ወረፋ ያስረክባሉ፣ በሚቀጥለው ዙር `submit_wait` ይዘጋሉ፤ ዲስክሪፕተሮቹ `EV_DELETE` እስኪጠናቀቅ ድረስ ክፍት ሆነው ይቆያሉ፣ ይህም ተመሳሳዩን ዲስክሪፕተር ቁጥር የሚጠቀመውን አዲስ አዳማጭ ከመሰረዝ ይከላከላል።
- `MacSignal` የሉፕ ሁኔታ በተውሶ ጊዜ ሲጠፋ፣ ስሎቱን እና የትውልድ ምልክቱን ወደ ክር-አካባቢያዊ የዘግየት ወረፋ ይገፋል፣ በሚቀጥለው ዙር `submit_wait` የስሎት መልቀቅ፣ `EV_DELETE` እና የመስተናገድ ደረጃ የ arm ቁጥር መቀነስ ይጠናቀቃሉ፤ ሉፕ ሲዘጋ በዚህ ሉፕ የቀሩት የወረፋ ንጥሎች በቀጥታ ይጣላሉ፣ ምክንያቱም መዘጋት አስቀድሞ በአንድነት ለቋል።
- የሶኬት ማስተላለፊያ ድር ባዶ ሲሆን ደካማ-መገብነት መቀነስ እና ባለቤት ማነጻጸር ይለፋል፣ የደወላ ዙሮች ከዚህ የወጪ ክፍያ ይለፋሉ።
- `MacDirWatch` የመመደቢያ ደረጃ ባህሪያ ያላቸ ቆሻሻ ክስተቶችን ብቻ ያመነጫል (`name` ባዶ ሲሆን፣ ዜሮ ሂፕ አሎኬሽን)፤ የሚጠይቀው ወገንም ከ `FsBulkDirDriver` ጋር በመተግበር እንደገና እንዲያስኬድ ይሠራል፤ የXNU `EVFILT_VNODE` የተጠቀሰ ፋይል ስምን አያቀርብም፣ ስለዚህ ሃንድሉ መንገዱን አይቀመጥም፣ የስካን ሁኔታንም አይዘግየውም። `RENAME`ን ብቻ ሲመዘገብ፣ የመመደቢያውን `NOTE_WRITE`ም በአንድ ጊዜ ይመዘገባል፤ በዚህም በመመደቢያው ውስጥ
- የማውጣት ሰንጠረዥ `getfsstat` እና በእያንዳንዱ የማውጣት ነጥብ `pathconf` ሁሉንም `MacDriver::fs_pool` ይስጣቸዋል፤ በአውታረ መረብ ማውጣት ወይም በረሃፍ ውስጥ ያሉ ውጫዊ ቮሎሞች ላይ ያሉ የመጠበቂያ ጥሪዎች የክስተት ዑደትን ቀስተኛ አይያዙም።
- የማውጣት ክትትል በ `mount_watch_open` ውስጥ መጀመሪያ `EVFILT_FS`ን ይመዘግባል፤ የመጀመሪያው `mount_watch_next` መሠረታዊ ሁኔታን ብቻ ይገነባል፤ ከዚያ በኋላ በየዙሩ መጀመሪያ `dirty`ን ያጽዳል፣ ከዚያም አዲስ ቅጽበታዊ ምስል ወስዶ የልዩነት ውህደት ያደርጋል፣ ምንም ለውጥ ከሌለ ብቻ ይጠብቃል፤ በቅጽበታዊ ምስሉ ወቅት የሚደርሱ ማሳወቂያዎች ቀጣዩ ዙር ወዲያውኑ እንዲነቃ ያደርጋሉ፣ በምትኩ አይዋጡም። በአንድ መያዣ ላይ የሚደረጉ ተጓዳኝ ጥበቃዎች በቀረቡበት ቅደም ተከተል ለቅጽበታዊ ምስሎች ቁጥር ይሰጣሉ፤ ከተሻሻለው ቅጽበታዊ ምስል በኋላ የሚመለሱ የቆዩ ቅጽበታዊ ምስሎች ይጣላሉ፣ መሠረታዊው ሁኔታም ወደ ኋላ አይመለስም።
- የማውጫ ጥበቃዎች `waker`ን በጥበቃ ቶከን መሠረት ይመዘግባሉ፤ የመጀመሪያው ጥበቃ በቀጥታ ይከናወናል፣ የመወዳደር ግጭት ሲፈጠር ብቻ `GenSlab<Waker>`ን በዘግይቶ ይጠቀማሉ፤ ማሰረዝ የራስን መዝገብ ብቻ ያስወግዳል፣ ክስተቱ ሁሉንም በሕይወት ያሉ ጥበቃዎች ያነቃል፣ `pending`ን ግን አንድ ጥበቃ ብቻ ይወስደዋል፤ የማውጣት ጥበቃ ስሎቶች `WaitSet`ን በጥበቃ ተጠቃሚዎች መሠረት ይመዘግባሉ፣ ተጓዳኝ ጥበቃዎችና ማሰረዝ የራስን መዝገብ ብቻ ያስወግዳሉ።
- `dir_watch_close` እና `mount_watch_close` የሃንድሉን ባለቤትነት ይፈትሻሉ፤ ከ `MacDriver` ውጭ የሚደረግ ጥሪ `InvalidInput`ን ይመልሳል፤ የተጠቀሙት ሃንድሎች ግን በባለቤታቸው ዑደት በዲስትራክተር ጊዜ ይለቀቃሉ።

### ፋይል ሥራ እና ዲስክ ጦር-ክፍፍል

`fs` ወይም `watch` ባህሪ መክፈት ያስፈልጋል፤ የ `watch` የዳይሬክቶሪ እና የማውጣት ሰንጠረዥ ስካኖች ተመሳሳይ የዲስክ ፑልን ይጠቀማሉ።

- `MacFile` `raw_fd`፣ `AsRawFd` እና `Debug` ይቀርባል። ዲስክሪፕተር በ `Rc<OwnedFd>` ይቆያል፣ በጊዜ ሥራ ጠባብ የራሱን ቅጂ ይይዛል፣ ፋዩር ሲሰረዝ እና መሣሪያ ሲገደብ ግን ልቀ ጠባብ በመጨረሻ ጠባብ ይዝጋል።
- `hio_fsblock::FsPool` በ `MacDriver::fs_pool` በአስፈላጊነቱ ይጀመራል። `submit` `FsFuture` ይመልሳል፣ `submit_batch` በግቤት ቅደም-ተኸተል የተያዘ `Vec<FsFuture<R>>` ይመልሳል፣ ማስፈጸሙ `(FsOutcome, R)` ነው፤ `live_slot_cnt`፣ `in_flight_cnt`፣ `skipped_cancel_cnt` እና `worker_qos` ለማስተዋወቅ ይጠቀማሉ።
- `FsOp` `nop`፣ `callback` ይቀርባል፣ ከተጠቃቀሚ ዲስክሪፕተር እና ቡፎር ማቆያ ማረጋገጫ ጋር የሚፈልግ ያልተጠበቀ ግንባታ `read_at`፣ `write_at`። ፋዩር ሲሸራረቅ በክፍሉ መሰረት ግብጻት መዝጋት ይገዳል፣ ያለቀ ነገር በክፍሉ ሸፋ ይቀርባል፣ ግብጻቱ ገጽ ማግኘት ፍጥን ሲያጸወት ይሰራል።
- በግብጻቱ እና በሥራ ገጾች መካከል በ 256 ገጽ አንድ-ገቢ አንድ-ወጪ ክሮች ናቸው፣ ሁለቱ ማርኬሮች ገጽ-ባይት ካሽ ሮች ይገድባሉ፤ ሥራ ገጽ ከመተኛ በፊት እና ግብጻቱ ገጽ ከመጫት በፊት `SeqCst` ጊዜ ለገጽ፣ በ ARM64 ላይ ማስገቢያ እና ማንቀስጣጅ ምትክነት ከመቀባበብ ጋር መጠፋት ይከላከላል። ሥራ ገጽ ሥራ ፓኒክ ሲያጋጥም ግጢ-ፍጥን መጨረሻ ይለቃል፣ ክፍሉ ቋሚ ማጣት ይከላከላል።
- `MacDriver` `FsDriver` ያከናውናል፡ `file_open`፣ `file_read_at`፣ `file_write_at`፣ `file_sync`፣ `file_set_len`፣ `file_alloc`፣ `file_advise`፣ `file_stat`፣ `file_close`፣ በነበረው `file_drop`፣ እንዲሁም `fs_stat`፣ `fs_mkdir`፣ `fs_mkdir_all`፣ `fs_unlink`፣ `fs_rmdir`፣ `fs_rename`፣ `fs_sync_dir`፣ `fs_read_dir`።
- Darwin `O_DIRECT` የለውም፣ `Cap::direct_io` እውነት ሲሆን፣ ሲከፈት በ `F_NOCACHE` የዚህ መግለጫ ጋራ ቡፈር ማጣቀሻ ይዘጋል፣ ማሳወቂያውን ማንጸባርጻት ማጠፋትን ለማስገደብ ይደርሳል፤ `no_cache` በብቃቱ ማጣቀሻውን ብቻ ይዘጋል። ተፈጥሯ ማንበብና መጻፀፍ በተገላገጥ `pread` እና `pwrite` ወደ ወራሪ ቲሪዶች ይላካሉ፣ በአንድ ጊዜ ርዝሙ ከ `i32::MAX` አይጠጋም፤ `O_APPEND` ያለው ሂፎች ወደ `write` ይቀየራሉ፣ XNU በ `pwrite` ላይ የማጨመር ትርጉምን ስለሚያጣ።
- `file_sync` ላይ `SyncMode::Data` እና `SyncMode::Barrier` `F_BARRIERFSYNC` ይጠቀማሉ፣ `SyncMode::Full` `F_FULLFSYNC` ይጠቀማል፤ ማጎዳሻው ተገባውን ይዝግ በጊዜ ወደ `fsync` ይመለሳል። `fs_sync_dir` `O_DIRECTORY` በመክፈት ዳይሬክቶሩን ከፈቶ `F_FULLFSYNC` ያደርጋል።
- `file_alloc` መጀመሪያ `[off, off + len)` ክልሉን በ `io_align` ወደ ውጭ ይጠጋጋል፣ ወደፊት በ `F_PREALLOCATE` እና `F_PEOFPOSMODE` ወደ ተፈጸሙት መጨረሻ ይያዛል፣ መጀመሪያ ቀጥ-መሳጭነት ይጠይቃል፣ ሲጥፋ ቀጥ-መሳጭነቱን ያስወግዳል እንደገና ይሞክራል፤ ማጠጋጋቱ ከ `i64::MAX` ባላይ ሲሆን ዋና ክልሉን በመጠቀም ወደ ክልል-ፍተሻ ይላካል፣ ጀግናኑ ከድንበር ውጭ ከነበረ ሳይቻል ውጤት ይመልሳል፣ አይነቀፍም።
- በ `F_NOCACHE` የተከፈቱ መግለጫዎች ጋራ ማጣቀሻ አይሻገሩም፣ የማንበብ/መጻፀፍ ቡፈሮች እና የፋይል ክልሎች በ `io_align` ድንበሮች ላይ መገኘት አለባቸው፤ የቡፈር ወገን በ `hio_buf::AlignedBuf` ይገደባል፣ `file_advise` ደግሞ በ `F_RDAHEAD` ተከታታይ ንፁ-በፊት-መንባትን ይበይታል፣ `Advise::DontNeed` በቀጥታ ይመለሳል።

### ካ macOS ክፍል-ግንባታ

በ macOS ያልሆነ ዓላማ ስር ወሪ፣ አውታረ-መረብ እና ፋይል ሞዱሎች አይገነባም፣ `platform` ሞዱልም የለም፣ ክሬቱ ባዶ ሥር ሞዱል ብቻ ይቆያል። የላይ-ደረጃ አደሚ-ክልል ስለዚህ በ Linux፣ Windows ወዘፊ. አካላት ውስጥ የተለያዩ-ፕላትፎርም ግንባታ እና ማረጋገጫ ያጠናቅቃል።
