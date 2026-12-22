# hio_epoll

hio በrun time ላይ Linux-ready backend ነው። ነጠላ `epoll` descriptor በነጠላ-core event loop ላይ ይጠቀማል፤ በክሮች መካከል ማነቃቃት፣ topologyና clock፣ የሶኬት readiness አስተዳደር፣ TCP፣ UDP፣ Unix domain sockets፣ የፋይል ስራዎች፣ signal ማዳመጥና በ`sendfile` መላክን ይሰጣል።

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) ይህን crate በቀጥታ መጠቀም ይቻላል፤ በራስ-ሰር ሁኔታም ከርከል `io_uring` ሲደግፍ የማይገኝበት (ለምሳሌ ከ5.1 በታች) ወይም በኮንቴይነር ውስጥ ፈቃዶች ገደብ ሲኖር ወደዚህ crate መመለስ ይችላል። ሁለቱም ተመሳሳይ የህዝብ ዓይነቶችን እና [hio_trait](https://docs.rs/hio_trait) ድራይቨር ውሎችን ይጋራሉ፤ ስለዚህ የላይኛው ፕሮቶኮል የእውነተኛውን ኋላ ማዕድን መረዳት አያስፈልገውም።

`epoll` መደበኛ ፋይሎችን ማሽከርከር አይችልም፤ ዲስክን የሚነኩ ጥሪዎች በፍላጎት ጊዜ ለሚጀመሩ የጋራ disk-pool ክሮች ይላካሉ፤ የማጠናቀቂያ ክስተቶቹም በማነቃቃት አማካኝነት ወደ event loop ይመለሳሉ።

## ዋና ባሕሪያት

- ነጠላ-descriptor event loop፦ `epoll_create1` loop ይፈጥራል፤ `epoll_pwait2` readinessን በnanosecond timeout ይሰበስባል (ቆዩ kernels ላይ ወደላይ በሚዞር millisecond ላይ `epoll_wait` ይመለሳል)፤ በአንድ ዙር እስከ 128 ክስተቶች ይቀበላል፤ ከidle reclaim በኋላ 32 slots ይቆያሉ።
- በዳርቻ ማነሳሳት፦ ሶኬት ሲያዘጋጁ አንድ ጊዜ `EPOLLIN | EPOLLET | EPOLLRDHUP` የንባብ ፍላጎት ይመዘገባል፤ የንባብ ዳርቻውም እውነተኛውን የሁኔታ ለውጥ ብቻ ዘግባል። `EPOLLET` በክስተት ቢት ሳይሆን በመመዘገቢያው ላይ ይሠራል፤ ስለዚህ የጽሑፍ ፍላጎት `EPOLLOUT` እንዲሁ በዳርቻ ይነሳሳል፦ ጽሏቹ ለመጀመሪያ ጊዜ ሲቆም ከተመዘገበው ጋር ተደምሮ ለሁሌ ይቆያል፤ ከዚያ በኋላ በእያንዳንዱ ጽሑፍ `EAGAIN` ሲገጥም ከርከል አዲስ የመጻፍ ዳርቻ ይዘገባል፤ በቀላል ሁኔታ ጽሑፍ ሲቆም ወይም ሲጠበቅ `EPOLL_CTL_MOD` አይፈጠርም። ለእያንዳንዱ ሶኬት ከርከል የተመዘገበውን የፍላጎት ሁነታ ይቀመጣል፤ መመዝገቢያውን የሚቀይረው በመጀመሪያው ጊዜ ብቻ ነው። ለውጡ ካልተሳካ የቀረበውን የዝግጁነት ቢት ያስወግዳል፣ ስህተቱንም ለሚቀጥለው ማጠበቂያ ይላካል፤ በምንም ሁኔታ እንደ ዝግጁ ሁኔታ አይቆጠርም።
- የread readiness cache gate፦ አንድ read ከbuffer አቅም ያነሰ ከሆነ ሶኬቱ መዝራቱን ያረጋግጣል፤ `RD_READY` / `RD_ASSUMED` ወዲያውኑ ይጠረጋሉ፤ ቀጣዩ receive በ`epoll_pwait2` ላይ ይጠብቃል። ሙሉ window ሲነበብ ግን cached bit ይቆያል፤ edge-triggered kernel ለተመሳሳይ readable ሁኔታ እንደገና ስለማያሳውቅ cached bit ቀጣዩ receive በቋሚነት ሳይቆም በቀጥታ ወደkernel እንዲገባ ያደርጋል። የዜሮ-byte ውጤት (peer half-close) ደግሞ cached bit ይቆይታል፤ ቀጣዮቹ reads 0 መመለሳቸውን ይቀጥላሉ። የmodule ሰነዱ “እስከ`EAGAIN` ማዝራት ወይም ሙሉ window ማቆየት” የሚለውን invariant ይገልጣል።
- የዝግጁነት ካሽ እና የዘመን ማረጋገጫ፦ ሃንድል የኢንጅኑን [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` ይጋራል፣ `Rc<SockReady>`ንም በቀጥታ ይይዛል፤ በሙቅ መንገድ የካሹን ቢት ያንብባል፣ ድራይቨርን አይጠቀምም እና ሰንጠረዥን አይፈትሽም። `SockReadyTable` ለእያንዳንዱ ስሎት የ`ReadyKey`ን የዘመን ቁጥር ያረጋግጣል፤ የዘገየ የከርከል ክስተቶች ከተለቀቁ ወይም እንደገና ከተጠቀሙ ስሎቶች ጋር አይወዳደሩም።
- Half-closeና አሮጌ ስህተቶች መለየት፦ `EPOLLRDHUP` እንደ`RD_EOF` ይመዘገባል፤ peer የwrite ጎኑን መዝጋቱን ብቻ ያመለክታል፤ write ጠባቂዎችን አያነቃቃም። `WouldBlock` ሲደርስ cached bitsንና አሮጌውን `RD_ERR` ያጸዳል፤ ገና ያለ ስህተት በሚቀጥለው `EPOLLERR` ይላካል።
- የsignal አልባ መላክ፦ ሁሉም የ`send` መንገዶች `MSG_NOSIGNAL` ይይዛሉ፤ peer reset ስህተት ሆኖ ይመለሳል፤ `SIGPIPE` አይፈጥርም።
- የሶኬት busy polling፦ `DriverCfg.net_busy_poll_us` ከዜሮ የሚበልጥ ከሆነ፣ ሶኬት ሲዋሀድ (`sock_from_std_tcp` / `sock_from_std_udp` ጨምሮ) `SO_BUSY_POLL` አንድ ጊዜ ይዘጋጃል፤ `SO_INCOMING_CPU` ደግሞ ጥሪው በሚያደርግበት ክር ባለው ኮር መሠረት ይወሰናል፤ network stack የዚያን ሶኬት የፓኬት-መቀበያ soft interrupt በተመሳሳዩ ኮር እንዲያከናውን ያደርጋል። kernel አማራጮቹን ካልደገፈ ወይም አንዱንም ካለቀበለ ነባሩ የinterrupt መንገድ ብቻ ይቆያል፤ ማዋሀዱ ግን ይሳካል።
- በክሮች መካከል ማነቃቃት፦ `EpollWake` ከ`eventfd`ና ከጋራ `AwakeFlag` ይከተታል። ዒላማው loop ሲሰራ ምልክቱ ብቻ ይቀመጣል፤ ወደsleep መግባት ሲል ብቻ counter ይጻፋል፤ loop ከተዘጋ በኋላ ማነቃቃት ምንም አያደርግም።
- ንጹህ ዙር፣ zero borrow፦ የsignal arming ሁኔታ በ`EpollDriver` ላይ cached ይደረጋል፤ listener ከሌለ ሙሉው ዙር የsignal ሁኔታ borrowን ያለፋል። አራቱ thread-local delayed-release queues መጀመሪያ መባዣቸውን ይፈትሻሉ፤ ባዶ ዙር weak-reference downgrade አያደርግም፣ queueም አይበድርም።
- የgeneration slot table እንደገና ጥቅም፦ የdirectory / process / raw-descriptor watchና የmount watch slots በ[hio_slab](https://docs.rs/hio_slab) `GenSlab` ይተዳደራሉ፤ በindexና generation በO(1) ይፈለጋሉ፤ ከጊዜው ዘግይቶ የመጣ kernel event ነፃ የተደረገ ወይም እንደገና ጥቅም ላይ የዋለ slot አይመታም።
- የጋራ የማክሰክር ቋሚ መመዝገቢያ፦ የድራይቨሩ የመሠረተ መሰረት የማኅደር ማክሰክር አንድ `inotify` ዲስክሪፕተር ይጋራል፤ ለመጀመሪያ ጊዜ ሲጠቀምበት አንድ ጊዜ ይመዘገባል፣ ከዚያ በኋላ የአንድ ጊዜ ፍላጎትን ብቻ እንደገና ያጠናክራል፤ ማጠበቂያው ከተጠናቀቀ በኋላ በከርከል ውስጥ መመዝገቢያዎችን አይጨምርም እና አይሰርድም። ውጫዊው `LinuxDirWatch` በእያንዳንዱ ማጠበቂያ ለራሱ ዲስክሪፕተር በተናጠል ስሎት ይመዘገባል፤ ሲዘጋም ከዲስክሪፕተሩ ጋር ይለቀቃል፣ በተመሳሳይ ጊዜ ለሚሠሩትም እያንዳንዱ የራሱ waker አለው። የዘገየ ለቀቂያ ተራ ዲስክሪፕተሩን የባለቤትነት መብት ይዟል፤ ስለዚህ የዘገየ ማስወገጃ በተደጋጋሚ ለተጠቀመ አዲስ መመዝገቢያን በስህተት አይሰርድም።
- የጋራ መሠረት እንደገና ጥቅም፦ [hio_posix](https://docs.rs/hio_posix) የፋይል thread poolና የሶኬት ረዳቶችን ይሰጣል፤ [hio_linux_sys](https://docs.rs/hio_linux_sys) ደግሞ topology፣ clock፣ signal engine፣ የጅምላ directory scan፣ process spawning፣ shared memory፣ file watchና raw-descriptor polling ይሰጣል፤ ሁለቱ Linux backends ተመሳሳዩን implementation ያጋራሉ።
- በከርከል ውስጥ ዜሮ-ኮፒ፦ `fs` እና `tcp` በአንድ ጊዜ ሲከፈቱ `SendFileHost` ይተገበራል፤ `libc::sendfile`ን በመጠቀም የፋይል ክፍልን ወደ ስትሪም ሶኬት ይላካል። የአንድ ጊዜ ከፍተኛው መጠን በዚህ ማጣፈጫ `TRANSFER_MAX` (1 MiB) ይወሰናል። እያንዳንዱ ቁራጭ ከመጠቀሙ በፊት የካሹን የመጻፍ ቢት ይፈትሻል፤ ዝግጁ ካልሆነ ይቆማል፣ የልኬት ቡፈሩ ከሞላ በኋላም በሚቀጥለው የጽሑፍ ዝግጁነት ዙር ልኬቱን ይቀጥላል።
- Sync destruction፦ የ`EpollSock` `Drop` በጥሪው ክር ውስጥ interestን በcancel-safe መንገድ ያስሰርዛል፤ slotን ይመልሳል፤ descriptorን ይዘጋል፤ የተቆሙ tasksንም ያነቃቃል። `EpollFile` descriptorን በ`Rc<OwnedFd>` ያጋራል፤ በመንገድ ላይ ያሉ operations እያንዳንዳቸው clone ይይዛሉ፤ የመጨረሻው ያዥ ይዘጋዋል። ላዕለዎት ንብረቶች በነባሩ `sock_drop` / `file_drop` handleን በቀጥታ ያስወግዳሉ፤ መለቀቁ task አይላክም።
- የግራጅ ፋቸራ ክፍሎች፡ `net`፣ `tcp`፣ `udp`፣ `uds`፣ `fs`፣ `ktls`፣ `signal`፣ `shm`፣ `proc`፣ `tty`፣ `watch` እያንዳንዱ በራሱ ቁልፍ ይገጉል፣ ፍላጎት መሰረት ተገቢውን መሠረታዊ ትስስር ያስገባል፤ በሉኒክስ ውጪ ግቦች ወደጊም ሊገጹ ይችላሉ።

## Feature gating

- በነባሪ ባዶ ባህሪያት፦ `EpollPlatform`፣ `EpollDriver`፣ `EpollWake`
- `net`（`hio_posix/net`፣ `hio_reactor/net` እና `hio_buf`ንም በመክፈት）፦ `UnboundSock`፣ `EpollSock`፣ `EpollBufPool`፣ `EpollManagedBuf`፣ የሶኬት ዝግጁነት ሁኔታ እና `NetDriver` / `NetStdDriver`
- `tcp`（`net`፣ `hio_posix/tcp` እና `hio_reactor/tcp`ንም በመክፈት）፦ የ`TcpDriver` ትግበራ፣ የቬክተር ልኬትና ቅበላ፣ በራስ-ሰር የሚስተካከል መጠን ምድቦችን በመጠቀም የሚከራየት የተቆጣጠረ የቅበላ ፓኬጅ
- `udp`（`net`፣ `hio_posix/udp` እና `hio_reactor/udp`ንም በመክፈት）፦ የ`UdpDriver` ትግበራ፣ የቡድን ልኬትና ቅበላ፣ ECN ልኬትና ቅበላ እና የተከፋፈለ ልኬት
- `uds`（`net`፣ `hio_posix/uds` እና `hio_reactor/uds`ንም በመክፈት）፦ የ`UdsDriver` ትግበራ፣ የመንገድ እና የአብስትራክት ስም ስፔስ ሶኬቶች
- `fs`（`hio_posix/fs`፣ `hio_linux_sys/fs` እና `hio_fsblock`ንም በመክፈት）፦ `EpollFile`፣ `FsDriver`፣ `FsExtDriver`፣ የ[hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) ኢንጅንን ይጋራል
- `ktls` (እና `hio_linux_sys/ktls`ንም ይታገሳል)፦ `tcp`ን ሲታገስ፣ `EpollSock` `AsKtlsFd`ን ያሳካል፣ `ktls_supported` የመፈተሻ ውጤትን ይገልጻል፣ `install_ktls` በ `install_ktls_stream` አማካኝነት የመላኪያና የመቀባይ ቁልፎችን ያቀመጣል
- `signal` (እና `hio_posix/signal`ንና `hio_linux_sys/signal`ንም ይታገሳል)፦ `SignalDriver`፣ የሲግናል ቆዳ የ hio_linux_sys `LinuxSignal` ነው
- `shm` (እና `hio_linux_sys/shm`ንም ይታገሳል)፦ `ShmDriver` እና `EpollShm`
- `proc` (እና `hio_linux_sys/proc`ንም ይታገሳል)፦ `ProcSpawnDriver`፣ `proc_spawn` እና `proc_kill`
- `tty` (እና `hio_posix/tty`ንም ይታገሳል)፦ `TtyDriver` እና `EpollRawGuard`
- `watch` (እና `hio_linux_sys/watch`ንም ይታገሳል)፦ `WatchDriver`፣ የዕቃ-ክፍል መከታተል፣ የሂደት መውጫ ማጠበቅ፣ የጥሬ መግለጫ ማጠበቅ እና የማስገጃ ሰንጠረዥ መከታተል `EpollMountWatch`

`fs`ንና `tcp`ን በአንድ ጊዜ ሲታገሱ፣ `EpollDriver` ተጨማሪ `SendFileHost`ንና `SendFileDriver`ን ያሳካል።

## የፋይል አቀማመጥ

- `src/lib.rs`፦ የmodule ድርድር፣ feature gatingና የcrate root public exports።
- `src/epoll/`፡ `EpollPlatform`፣ `EpollDriver`፣ `epoll` ክፈል ዲፎሊንግ፣ ጋብጣ ዝግጁ ሁኔታ `ReactorInner`፣ ረዳት መቅረጫ እና `hio_slab::DeferQueue` ቅጣት ክፍል (የጻህኛ ልቀቶች፣ የሶክት/ማዳበቅ ልቀቶች)።
- `src/wake.rs`፦ ከ`eventfd`ና `AwakeFlag` የተformed `EpollWake`።
- `src/net.rs`፦ `UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`፣ የ`ReactorHost` implementation፣ `NetDriver` / `NetStdDriver` ወደጋራ engine forwarding፣ እንዲሁም የread readiness cache gate (`note_stream_read`)።
- `src/tcp.rs`፦ `TcpDriver` forwardingና የ`StreamVecHost` `MSG_NOSIGNAL` ያለው vector send።
- `src/udp.rs`፦ `UdpDriver` forwardingና የ`UdpBatchHost` ፓኬት-በፓኬት fallback።
- `src/uds.rs`፦ `UdsDriver` forwarding፤ pathና abstract namespace በጋራ engine ይኮዳሉ።
- `src/fs.rs`፦ opaque `EpollFile` handle፣ `FsBlockHost` bindingና `FsDriver` forwarding፤ አጠቃላይ operations በ`hio_fsblock::op` ይሰጣሉ።
- `src/fs_ext.rs`፦ `FsExtDriver`፣ scatter-gather read/write፣ range locks፣ linksና timestamps።
- `src/fs_bulk.rs`፦ የhio_linux_sys batch directory scanና volume-information queries ለdisk pool ይሰጣል።
- `src/signal.rs`፦ `SignalDriver`፤ ከhio_linux_sys process-level signal registry ጋር ያገናኛል።
- `src/watch.rs`፦ `WatchDriver`ና በ`GenSlab` ላይ የተመሠረተ token slot table፤ directory፣ process exitና raw-descriptor waits።
- `src/mount.rs`፦ የማውጣት ሰንጠረዡን የሚከታተለው `EpollMountWatch` እና በ`GenSlab` ላይ የተመሠረተ የማውጣት ስሎት ሰንጠረዥ፤ በአንድ የክትትል ላይ ሚኖሩ ብዙ ማታረፊያዎች እያንዳንዱ በ`hio_slab::wait::WaitSet` ይመዘገባል፤ ማሰናበት የራሱን ግቤት ብቻ ያስወግዳል፣ ክስተቱ ሲደርስ ደግሞ ሁሉም በሕይወት ያሉ ማታረፊያዎች ይነቃሉ።
- `src/proc.rs`፦ `ProcSpawnDriver`፤ ከhio_linux_sys process-spawning implementation ጋር ይታሰራል።
- `src/shm.rs`፦ `ShmDriver`ና `EpollShm`።
- `src/splice.rs`፦ `SendFileHost` አሳካ፣ በአንድ ጊዜ ከ1 MiB አይበልጥም ከአንድ `libc::sendfile` ጋር፤ `SendFileDriver` ወደ የጋራ መሠረታዊ ኮድ `send_file_range` ይላካል፣ እንደገና ሙከራና መግለጫ በ hio_reactor ውስጥ ይከናወናሉ።
- `src/net_ext.rs`፦ የ`NetExtDriver` socket tuningና native-handle export።
- `src/uds_pass.rs`፦ multi-descriptor passing፤ `MAX_PASS_FD`ና የsend/receive ረዳቶች ከጋራ engine ይመጣሉ።
- `src/tty.rs`፦ terminal raw modeና መጠን read/write።
- `tests/unit/`፡ `net.rs`፣ `mount.rs`፣ `watch.rs` እና `epoll.rs` የዝግጁ ግቅጾት፣ ስሌት ሠሌታ እና ቅጣት ክፍል ይሸፍታሉ፤ የመጣመር ፈተናዎች `tests/` መሠረት ውስጥ ይገኛሉ።
- Topologyና clock በhio_linux_sys ይሰጣሉ፤ ይህ crate እንደገና አያወጣቸውም።

## አጠቃቀምና በይነገጾች

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // ሌሎች ክሮች EpollWake ከኮፊ አድርገው wake መጥራት ይችላሉ።
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### መሠረታዊ driverና በክሮች መካከል ማነቃቃት

- `EpollPlatform` `Platform`ን ይተገብራል፦ `probe_topo` የhio_linux_sys `LinuxTopo` ይመልሳል፤ `new_driver` ከአሁኑ ክር ጋር የተታሰረ `Rc<EpollDriver>`ና በክሮች መካከል clone ሊደረግ የሚችል `EpollWake` ይፈጥራል። `EpollDriver::new` private ነው፤ ግንባታ ሁሉ በዚህ በር ያልፋል።
- `EpollDriver` `IoDriver`ን ይተገብራል፦ `flush_submit` (readiness model submission queue የለውም፤ በዚህ ዙር የተlocked የsignal delivery ብዛት ይመልሳል)፣ `submit_wait`፣ `reclaim_idle`፣ `has_dirty_reclaim`፣ `raw_poll_handle` (`epoll` descriptor ይመልሳል)ና `local_wake`።
- `EpollDriver::cfg()` የሚመልሰው በኃይል የሚገባውን `DriverCfg` ነው፦ ከመገንባት በፊት መለኪያዎቹን ይፈትሻል፤ `SqPoll`፣ `IoPoll` እና `napi` ሁሉ ወደ መቋረጥ ማታረፊያ ይወሰናሉ፣ የሶኬት የጥባት ማሟያ ጥረት መጠን እና `setup_tier` ግን እንደነበሩ ይቆያሉ፤ `register_aux_drain` ደካማ ማጣቀሻ ያለውን የረዳት ማስወገጃ ማጣፈጫ ይመዘግባል፤ `fs` ከተከፈተ በኋላ `fs_pool_started` እና `fs_pool` በቅደም ተከተል የዚህን ዑደት የዲስክ ስብስብ ይገልጻሉ እና ይጀምሩታል።
- `EpollWake` `RemoteWake`ን ይተገብራል፤ `wake` በማንኛውም ክር መጠራት ይችላል። Handle በ`new_driver` ይፈጠራል፤ clones ተመሳሳዩን `eventfd` ያጋራሉ፤ loop ከተዘጋ በኋላ ጥሪው ምንም አያደርግም።
- `hio_posix::aux::AuxDrain::drain` በዚህ ዙር የተprocessed የentries ብዛት ይመልሳል። `submit_wait` ከsleep በፊትና ከተመለሰ በኋላ የተመዘገቡ ምንጮችን አንድ ጊዜ ያዝራል፤ core ክሮች ያስገቧቸው entries timer መጠበቅ አያስፈልጋቸውም።

### Topologyና clock

- የhio_linux_sys `LinuxTopo` `Topology`ን ይተገብራል፤ ጥቅም ላይ ሊውሉ የሚችሉ logical CPUsን ያነባል፤ `pin_current`ና `pin_verify` core binding ይሰጣል።
- የhio_linux_sys `LinuxClock` `Clock`ን ይተገብራል፤ `now_ns` monotonic clock ያነባል፤ `mono_now_ns` የተመሳሳዩን clock nanosecond timestamp ይመልሳል።
- `platform::IS_NATIVE` አሁኑ build Linux platformን ያነጣጠረ መሆኑን ያመለክታል።

### ሶኬቶችና buffers

`net` feature መክፈት ያስፈልጋል።

- `UnboundSock` ገና ለloop ያልተሰጠ descriptorን ይጠቅላል፤ `AsRawFd`ና `AsFd` ይተገብራል፤ በ`domain`ና `sock_type` protocol familyንና typeን ማየት ይቻላል፤ በvalue ደግሞ ወደዒላማ ኮር ይተላለፋል።
- `EpollSock` በloop የተዋሀደ ሶኬት ነው፤ `raw_fd`፣ `domain`፣ `sock_type`ና `AsRawFd` ይሰጣል። ይህ type በክሮች መካከል መንቀሳቀስ አይችልም፤ ከተዘጋ በኋላ `raw_fd` `-1` ይመልሳል።
- `EpollBufPool`ና `EpollManagedBuf` በ[hio_buf](https://docs.rs/hio_buf) ውስጥ የ`ManagedBufPool`ና `ManagedBuf` type aliases ናቸው፤ ከሌሎች backends ጋር ተመሳሳዩን implementation ያጋራሉ።
- `EpollDriver` `NetDriver`ን ይተገብራል፦ `sock_open`፣ `sock_adopt`፣ `buf_pool_new`፣ `sock_close`ና ነባሩ `sock_drop`፤ በተጨማሪም `NetStdDriver`ን ይተገብራል፤ `sock_from_std_tcp`ና `sock_from_std_udp` ይሰጣል።
- አዲስ የተፈጠሩ descriptors ሁሉ nonblockingና `FD_CLOEXEC` ይደረጋሉ፤ በ`SockCfg` መሠረትም address reuse፣ send/receive buffersና `IPV6_V6ONLY` እና ሌሎች አማራጮች ይተገበራሉ።

### TCPና ፋይል መላክ

`tcp` feature መክፈት ያስፈልጋል።

- `EpollDriver` `TcpDriver`ን ይተገብራል፦ `tcp_bind`፣ `tcp_listen`፣ `tcp_local_addr`፣ `tcp_peer_addr`፣ `tcp_set_nodelay`፣ `tcp_accept_unbound`፣ `tcp_connect`፣ `tcp_connect_with`፣ `tcp_recv`፣ `tcp_recv_managed`፣ `tcp_recv_vec`፣ `tcp_send`፣ `tcp_send_zc`፣ `tcp_send_vec`ና `tcp_shutdown`።
- `tcp_connect_with` መጀመሪያ መደበኛ ግንኙነት ያደርጋል፤ ከዚያ የመጀመሪያውን ፓኬት ይልካል፤ async connect writable readinessን እንደsignal ይጠቀማል፤ `SO_ERROR` ደግሞ ስኬትንና ውድቀትን ይለያል።
- `tcp_recv_managed` kernel ባደረሰው read readiness ብቻ ይተማመናል፤ በእያንዳንዱ ሶኬት 3-bit adaptive size class (K1/K2/K4/K16/K64፤ መነሻ K4) pool block ይከራያል፦ block አቅሙ ሙሉ ሲነበብ አንደ ደረጃ ያደጋል፤ ተከታታይ አጫጭር reads ከተከሰቱ አንድ ደረጃ ይወርዳል፤ `EAGAIN` ደረጃውን ያቆያል። Hot path ከእንግዲህ `FIONREAD` አይጠራም፤ አሮጌ ጠርዞችን በ`MSG_PEEK` እንደገና ማረጋገጥም አያስፈልግም፤ `FIONREAD` እንደ`NetExtDriver::sock_fionread` public capability-query interface ብቻ ቀርቷል።
- Vector receive `readv`ን ይጠቀማል፤ vector send ደግሞ `MSG_NOSIGNAL` ያለው `sendmsg` ይጠቀማል፤ እስከ 16 `iovec` በstack ላይ ይቀመጣሉ፤ ከዚያ በላይ ወደheap ይዛወራሉና በ`UIO_MAXIOV` ይገደባሉ። `tcp_send_zc` በ`epoll` ላይ zero-copy path የለውም፤ ከ`tcp_send` ጋር ተመሳሳይ ነው።
- `fs` እና `tcp` በአንድ ጊዜ ሲከፈቱ፣ `SendFileDriver::send_file_raw` የፋይል ክልሉን ለጋራው መሠረታዊ ሪፕሩቲን `send_file_range` ያስገኛል፤ ማረጋገጥ፣ ለጽሑፍ የሚሆኑ ቢቶችን መገልበጥ እና የስህተት ምደባ ሁሉ በhio_reactor ውስጥ ይከናወናሉ፤ ይህ crate ደግሞ `sendfile`ን አንድ ጊዜ ብቻ ይጠቀማል። ርዝመቱ ዜሮ ከሆነ ከመቆጣጠሩ በፊት `Ok(0)` ይመለሳል፤ `sendfile` ይህንን ፋይሉን እስከ መጨረሻው ማስተላለፍ ማለት ይረዳል፤ ርዝመቱ በ`i64` ሊወከል የሚችለውን ክልል መሠረት ተደርጎ ይቀርጻል፣ የኦፍስት ገደብን መገባበል ደግሞ ርዝመቱ ከዜሮ በላይ ሲሆን ብቻ ስህተት ይፈጠራል።
- `ktls` ከተከፈተ በኋላ፣ የ`EpollSock` `AsKtlsFd` እውነተኛነት `ktls_supported`ን በመጠቀም የ`probe_kernel_tls`ን የካሽ ውጤት ይገልጻል፤ `install_ktls` ደግሞ በ`install_ktls_stream` አማካይነት ስትሪም ያልሆኑ ሃንድልዎችን ከመከለል በኋላ የመልእክት ማስተላለፊያና የመቀበያ ቁልፎችን ይጫናል፤ የ`EpollDriver` የችሎታ ቢት `ktls` እኩል ለ`all(tcp, ktls)` ነው፤ ሳይከፈት ከቀረ ደግሞ false ነው።

### UDP transport

`udp` feature መክፈት ያስፈልጋል።

- `EpollDriver` `UdpDriver` ይገንባል፡ ተጣዳፊ ቅንብር `udp_bind`፣ `udp_connect`፣ `udp_local_addr`፣ `set_gro`፣ `gso_max_seg`፣ `set_tos_ecn`፣ `set_ttl`፣ `dont_frag_ok`፤ ያልተጣዳፈ ማስገኛ/ማቅረቢያ `udp_recv_from`፣ `udp_send_to`፣ `udp_recv_batch`፣ `udp_send_batch`፣ `udp_send_gso`፤ ያለ-አስተጓጎል ስፍት መንገድ `try_recv_from`፣ `try_send_to`፣ `try_recv_batch`፣ `try_send_batch`፣ `try_send_gso`።
- በአንድ ቡድን ውስጥ የሚደገፈው ከፍተኛው መጠን በቡድኑ አቅም ይወሰናል። የቡድን ማስተላለፍና ማግኘት በመጀመሪያ በአንድ ጊዜ `recvmmsg` እና `sendmmsg`ን በመጠቀም መላውን ቡድን ለማጠናቀቅ ይሞካሉ፤ ከርባራው ይህንን ካልተፈጸመ ደግሞ በየፓኬቱ `recvmsg` እና `sendmsg`ን በመጠቀም ወደ ዝቅተኛው ዘዴ ይመለሳል።
- `set_gro` `UDP_GRO`ን ያጭርባል፤ `gso_max_seg` በአንድ ሙከራ አቀማመጥ `UDP_SEGMENT` ድጋፍን በመመርመር የጭነት ከፍተኛውን ወሰን ያመልሳል፤ በአድራሻ ቡድን መሠረት ለIPv4 65507፣ ለIPv6 ደግሞ 65487 ነው። ሙከራው ወይም ሪሴቱ ካልተሳካ 1 ይመለሳል፤ `udp_send_gso` ደግሞ ክፍሎቹን በ`UDP_SEGMENT` ያለው `sendmsg` አንድ ጊዜ ውስጥ ያዋሃዳል፣ የክፍሎቹ ብዛትም በክፍል አቅም ይገደባል።
- የconnected socket የመድረሻ አድራሻ በadoptionና `udp_connect` cached peer ይረጋገጣል፤ batch send በእያንዳንዱ batch `getpeername` አይጠራም፤ የመድረሻ አድራሻ ካልተመሳሰለ እንደ`EISCONN` ይቀበላል።

### Unix domain sockets

`uds` feature መክፈት ያስፈልጋል።

- `EpollDriver` `UdsDriver`ን ይተገብራል፦ `uds_bind`፣ `uds_listen`፣ `uds_accept_unbound`፣ `uds_connect`፣ `uds_recv`፣ `uds_send`ና `uds_shutdown`፤ filesystem pathsና የመጀመሪያ byte NUL የሆነ abstract namesን ይደግፋል።
- `uds_bind` `EADDRINUSE` ሲያጋጥም መጀመሪያ pathን ይፈትሻል፤ ገና socket file ሆኖ ግንኙነትን የሚከልክል stale entry ብቻ ከተሰረዘ በኋላ እንደገና ይሞከራል፤ active listenersና መደበኛ ፋይሎች እንዳሉ ይቆያሉ።

### የፋይል operations

`fs` feature መክፈት ያስፈልጋል።

- `EpollFile` `raw_fd`፣ `AsRawFd`ና `Debug` ይሰጣል። ከተዘጋ በኋላ `raw_fd` `-1` ይመልሳል።
- `EpollDriver` `FsDriver`ን ይተገብራል፦ `file_open`፣ `file_read_at`፣ `file_write_at`፣ `file_sync`፣ `file_set_len`፣ `file_alloc`፣ `file_advise`፣ `file_stat`፣ `file_close`፣ ነባሩ `file_drop`፣ እንዲሁም `fs_stat`፣ `fs_mkdir`፣ `fs_mkdir_all`፣ `fs_unlink`፣ `fs_rmdir`፣ `fs_rename`፣ `fs_sync_dir`፣ `fs_read_dir`።
- `file_open` `O_DIRECT`ና cache-drop hintsን ይደግፋል፤ positioned read/write `pread`ና `pwrite` ይጠቀማል፤ የጋራ file cursor አይንቀሳቀስም፤ የ`file_sync` `SyncMode::Data`ና `Barrier` `fdatasync` ይጠቀማሉ፤ `Full` ደግሞ `fsync`።
- `EpollDriver` `FsExtDriver`ን ይተገብራል፦ `file_from_raw`፣ `file_readv_at`፣ `file_writev_at`፣ `file_try_lock_range`፣ `file_unlock_range`፣ `fs_read_link`፣ `fs_symlink`፣ `fs_hard_link`ና `fs_set_time`።

### Signals

`signal` feature መክፈት ያስፈልጋል።

- `EpollDriver` `SignalDriver`ን ይተገብራል፤ `Cap::signal` `POSIX_SUPPORTED` ነው፤ `signal_open`፣ `signal_next`ና `signal_close`ንም ይሰጣል፤ signal handle `hio_linux_sys::signal::LinuxSignal` ነው፤ ከ`io_uring` backend ጋር ተመሳሳዩን process-level signal registrationና handler ያጋራል።
- Arming ሁኔታ በdriver ላይ cached ይደረጋል፤ `signal_open` true ያደርገዋል፤ `signal_close`ና loop መዝጋት በእውነተኛው ሁኔታ ያድሳሉ፤ listener በሌለባቸው ዙሮች signal state አይበደርም።

### ከተለያዩ ፕላትፎርሞች ላይ ማስሳት

Linux ያልሆኑ targets ላይ የcrate ዋና አካል ባዶ ነው፤ driver፣ network፣ fileና signal types አይኖሩም። ስለዚህ ላዕለዎት workspace በmacOS፣ Windowsና በሌሎች አካባቢዎች cross-platform compileና check ማከናወን ይችላል።
