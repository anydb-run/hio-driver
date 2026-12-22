# hio_mac

hio runtime ର macOS backend, ଯାହା ସିଧାସଳଖ `kqueue` ର `kevent64` interface ଉପରେ ଗଠିତ, single-core execution loop କୁ topology ଓ ସେବା-ଗୁଣ management, cross-thread wakeup, socket readiness cache, TCP, UDP, Unix domain socket ଏବଂ on-demand start ହେଉଥିବା file pool ପ୍ରଦାନ କରେ।

macOS ରେ `eventfd` ନାହିଁ, ଏବଂ socket ଉପରେ async submit ମଧ୍ୟ କରାଯାଏ ନାହିଁ। `hio_mac` ଏକ `kqueue` descriptor ଦ୍ୱାରା loop carry କରେ; submit, reap ଓ wakeup ସବୁ same path ରେ converge କରନ୍ତି; ordinary file `kqueue` ଦ୍ୱାରା drive ହେବ ନାହିଁ, ତେଣୁ on-demand start file pool thread କୁ hand off କରାଯାଏ।

## ମୂଳ ଲକ୍ଷଣ

- Single-descriptor event loop: submit, harvest, ଓ wakeup ସମସ୍ତେ ek hi `kqueue` ବ୍ୟବହାର କରନ୍ତି; changes 128 items-ରେ batch କରାଇ kernel-କୁ ଦିଆଯାଏ ଓ `EV_ERROR` receipt ପଢ଼ାଯାଏ, event batch maximum ମଧ୍ୟ 128 ଅଟେ।
- Edge-triggered readiness: ପ୍ରଥମ adoption ସମୟରେ `EVFILT_READ` ଓ `EVFILT_WRITE` (`EV_CLEAR`) stage କରାଯାଏ, ପରବର୍ତ୍ତୀ `submit_wait` ରେ batch submit registration ହୁଏ; steady-state I/O ରେ change submit ହେବ ନାହିଁ; handle shared engine ର `hio_reactor::Sock` wrap କରେ, ସିଧାସଳଖ `Rc<SockReady>` single-core cache ଉପରେ direct connect, hot path lock-free। submit ସଫଳ ହେଲେ consumed prefix ଅନୁସାରେ direct `set_registered(true)` ଲେଖାଯାଏ, `udata` decode କିମ୍ବା lookup table କରାଯାଏ ନାହିଁ, paired filter ର marking overhead change length ଠାରୁ independent; consumed prefix `change_head` cursor ଦ୍ୱାରା advance ହୁଏ, tail move କରାଯାଏ ନାହିଁ। prefix pair ମଧ୍ୟରେ truncated ହେଲେ ସେହି pair pending ରହେ ଏବଂ କେବଳ consumed count ବିୟୋଗ ହୁଏ; socket release କଲେ କେବଳ ଏହାର changes କୁ tombstone mark କରାଯାଏ ଏବଂ corresponding pending item remove କରାଯାଏ, tail ପରବର୍ତ୍ତୀ submit ରେ one-shot compact ହୁଏ, ପ୍ରତ୍ୟେକ socket ପାଇଁ ବାକି indices reorder କରାଯାଏ ନାହିଁ।
- Partitioned deferred release: descriptor ର borrowing loop close ହେଲେ, release item ଡହରିଥିବା loop ଅନୁସାରେ group କରାଯାଇ queue ହୁଏ; ପ୍ରତ୍ୟେକ round ରେ କେବଳ ନିଜ loop ର group ନିଆଯାଏ, ଅନ୍ୟ loop ର pending release item scan ରେ include ହୁଏ ନାହିଁ; vanished loop ର group kernel complete ହେବା ପୂର୍ବରୁ current thread ଦ୍ୱାରା uniformly release ହୁଏ।
- ମୌଳିକ ପୃଷ୍ଠା ଓ ସମାନ ଯାଞ୍ଚ ସ୍ୱୟଂଚାଳିତ: `getattrlistbulk`ର ବ୍ୟାଚ୍ ବଫର୍‌କୁ `hio_buf::page_byte()` ଅନୁସାରେ ଉପରକୁ ପୂର୍ଣ୍ଣାଙ୍କିତ କରାଯାଏ; `F_PREALLOCATE` ଅନ୍ତରାଳକୁ `hio_buf::io_align()` (ନ୍ୟୂନତମ 4 KiB ମୌଳିକ ପୃଷ୍ଠା) ଅନୁସାରେ ବାହାରକୁ ପୂର୍ଣ୍ଣାଙ୍କିତ କରାଯାଏ, ଆଉ 4 KiBକୁ Apple Siliconର ପୃଷ୍ଠା ଆକାର ଭାବେ ଧରାଯାଏ ନାହିଁ।
- Cross-thread wakeup: `MacWake` shared awake flag ଓ registered `EVFILT_USER` hold କରେ; target loop running ଅବସ୍ଥାରେ କେବଳ flag modify କରାଯାଏ, target dormant କିମ୍ବା about-to-dormant ଅବସ୍ଥାରେ `NOTE_TRIGGER` ମାଧ୍ୟମରେ kernel-କୁ enter କରାଯାଏ।
- QoS placement: `MacTopo` `hw.perflevel*` ରୁ performance core ଓ efficiency core parse କରେ, placement ସମୟରେ `pthread` QoS class set କରେ, ଏବଂ Mach cache affinity hint attach କରେ; event loop `QOS_CLASS_USER_INTERACTIVE` ନେଇଥାଏ, blocking worker thread `background_worker_init` ମାଧ୍ୟମରେ `QOS_CLASS_UTILITY` ନେଇପାରେ, kernel reject କଲେ inherited class retained ରହେ; disk pool ର worker class `hio_fsblock` ନିଜେ probe କରେ।
- Optional disk pool: `hio_fsblock::FsPool` ପ୍ରଥମ file operation ସମୟରେ start ହୁଏ, worker thread `QOS_CLASS_USER_INITIATED` ରେ performance core ଉପରେ reside କରେ, synchronous burst ର cross-cluster wakeup latency ପରିହାର କରିଥାଏ; core ଓ worker thread ଦୁଇଟି 128-byte aligned single-producer single-consumer ring ଦ୍ୱାରା communicate କରନ୍ତି, ring slot single cache line ରେ limit (`FsOp` ≤ 48 bytes, `SubJob` ଓ `DoneJob` ≤ 64 bytes), idle `OpenPath` ଓ `IovSet` box pool ରେ recycle ହୁଏ।
- Sync destructor: `MacFile` ଓ `MacSock` ର `Drop` call thread ରେ ସିଧାସଳଖ default `file_drop` / `sock_drop` ମାଧ୍ୟମରେ descriptor ଓ readiness registration release କରେ, task allocate କରେ ନାହିଁ, loop running ର ଉପରେ ନିର୍ଭର କରେ ନାହିଁ।
- ଅର୍ଥୋଗୋନାଲ୍ ବୈଶିଷ୍ଟ୍ୟ ସ୍ଲାଇସ୍: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` ପ୍ରତ୍ୟେକ ନିଜସ୍ୱ ଗେଟ୍‌ଗାର୍ଡ ବିଶିଷ୍ଟ, ଆବଶ୍ୟକତା ଅନୁସାରେ ସମ୍ପୃକ୍ତ ପ୍ରାଇମିଟିଭ୍‌ଗୁଡ଼ିକୁ ଅନ୍ତର୍ଭୁକ୍ତ କରାଯାଏ।

## Feature gating

- ଡିଫଲ୍ଟ ଖାଲି ବୈଶିଷ୍ଟ୍ୟ: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (`hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab` ସହିତ ସକ୍ରିୟ): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor`ର ସେୟାର୍ଡ ରେଡିନେସ୍ ତାଲିକା
- `tcp` (`net`, `hio_posix/tcp`, `hio_reactor/tcp` ସହିତ ସକ୍ରିୟ): `TcpDriver` କାର୍ଯ୍ୟାନ୍ୱୟନ, `connectx` ସଂଯୋଗ ସ୍ଥାପନା, ଭେକ୍ଟର ଆଧାରିତ ପଠନ-ଗ୍ରହଣ, `kevent64_s::data`ର ସୂଚନା ଅନୁସାରେ ପରିଚାଳିତ ପ୍ୟାକେଟ୍ ଗ୍ରହଣ
- `idle` (`tcp`, `hio_posix/idle`, `hio_slab/idle` ସହିତ ସକ୍ରିୟ): `IdlePoll`—ନିଷ୍କ୍ରିୟ ବ୍ୟାଚ୍ ଶୁଣନ୍ତା ପାଇଁ ବ୍ୟବହୃତ ବ୍ୟକ୍ତିଗତ ଏକକାଳୀନ `kqueue` ପୋଲର୍
- `udp` (`net`, `hio_posix/udp`, `hio_reactor/udp` ସହିତ ସକ୍ରିୟ): `UdpDriver` କାର୍ଯ୍ୟାନ୍ୱୟନ, ବ୍ୟାଚ୍ ପଠନ-ଗ୍ରହଣ, ECN ପଠନ-ଗ୍ରହଣ, କନେକ୍ଟେଡ୍ ସକେଟ୍‌ର ଗନ୍ତବ୍ୟ ଯାଞ୍ଚ
- `uds` (`net`, `hio_posix/uds`, `hio_reactor/uds` ସହିତ ସକ୍ରିୟ): `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` ମାଧ୍ୟମରେ ଏକାଧିକ ହ୍ୟାଣ୍ଡଲ୍‌ର ପରମାଣୁକ ପରିବହନ)
- `fs` (`hio_fsblock`, `hio_posix/fs` ସହିତ ସକ୍ରିୟ): `MacFile`, `hio_fsblock`ର `FsOp`/`FsPool`, ସମ୍ପୂର୍ଣ୍ଣ ଅସମକାଳୀନ ଫାଇଲ୍ ସେଟ୍ ଏବଂ `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (`hio_posix/fs`, `hio_fsblock` ଓ `hio_slab` ସହିତ ସକ୍ରିୟ): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/ପାଇପ୍) ଏବଂ `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); ଡିରେକ୍ଟୋରି ଓ ମାଉଣ୍ଟ୍ ତାଲିକା ସ୍କାନ୍ ଉଭୟ ଡିସ୍କ ପୁଲ୍‌ରେ କରାଯାଏ
- `shm` (`hio_posix/shm` ସହିତ ସକ୍ରିୟ): `ShmDriver` ଏବଂ `MacShm` (`shm_open` + `mmap`)
- `proc` (`hio_posix/proc` ସହିତ ସକ୍ରିୟ): `ProcSpawnDriver` (`posix_spawnp` ୱାଇଟ୍‌ଲିଷ୍ଟ ଉତ୍ତରାଧିକାର, `Suspend`/`Resume`/`Kill`)
- `tty` (`hio_posix/tty` ସହିତ ସକ୍ରିୟ): `TtyDriver` ଏବଂ `MacRawGuard`
- `signal` (`hio_posix/signal`, `parking_lot`, `hio_slab` ସହିତ ସକ୍ରିୟ): `SignalDriver` ଏବଂ `MacSignal` (`EVFILT_SIGNAL`)

`fs` ଓ `tcp` ଉଭୟକୁ ଏକାସାଙ୍ଗେ ସକ୍ରିୟ କଲେ, `MacDriver` ଅତିରିକ୍ତ ଭାବେ `SendFileHost` ଓ `SendFileDriver` କାର୍ଯ୍ୟାନ୍ୱୟନ କରେ, ଯାହା Darwin `sendfile` ମାଧ୍ୟମରେ ଫାଇଲ୍ ଅନ୍ତରାଳକୁ ସକେଟ୍‌କୁ ପଠାଏ।

## File layout

- `src/lib.rs`: module organization, feature gating, ଓ crate root public exports।
- `src/tune.rs`: platform-agnostic pure derivation: QoS class mapping, wait timeout tick ଅନୁସାରେ round, `io_align` range round ଓ probe fallback, non-Darwin host ରେ unit-test ସମ୍ଭବ।
- `src/topo.rs`: `MacTopo` topology parse ଓ QoS placement, base page ଓ low-power probe, `MacClock`, `mono_now_ns`।
- `src/wake.rs`: shared awake flag ଓ `EVFILT_USER` wakeup implementation `MacWake`।
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` ଓ `kevent64` ଇଭେଣ୍ଟ ଲୁପ୍, ସେୟାର୍ଡ ରେଡିନେସ୍ ଅବସ୍ଥା `ReactorInner`; ଅସ୍ଥାୟୀ ତାଲିକାରେ `change_head` କର୍ସର ଓ ଟୁମ୍ବଷ୍ଟୋନ୍ ଚିହ୍ନକ ବ୍ୟବହାର କରି ପ୍ରତ୍ୟେକ ସକେଟ୍‌ର ଡାଟା ସ୍ଥାନାନ୍ତରଣ ଦୂର କରାଯାଏ, `compact_dead_change` ପରବର୍ତ୍ତୀ ସବ୍‌ମିସନ୍‌ରେ ଏକକ ଭାବେ ସଂକୁଚିତ କରାଯାଏ, ମୁକ୍ତି ଓ ଲେଖନ-ଇଚ୍ଛା ପରିବର୍ତ୍ତନ `hio_slab::DeferQueue`କୁ ପଠାଯାଏ, ସହାୟକ ଖାଲିକରିବା ପଞ୍ଜୀକରଣ ପୁନଃବ୍ୟବହାର `hio_posix::aux` ମାଧ୍ୟମରେ ହୁଏ।
- `src/watch.rs`: ଡିରେକ୍ଟୋରି, ପ୍ରକ୍ରିୟା ସମାପ୍ତୀ ଓ ନଗ୍ନ ଡିସ୍କ୍ରିପ୍ଟର ଲିସେନିଂ ପାଇଁ `WatchDriver` କାର୍ଯ୍ୟାନ୍ୱୟନ; ସ୍ଲଟ୍ ତାଲିକା `hio_slab::GenSlab` ପୁନଃବ୍ୟବହାର କରେ, ଲିସେନିଂ ଟୋକେନ୍‌ର ଉଚ୍ଚ ବିଟ୍‌ରେ watch ଚିହ୍ନକ ସଂରକ୍ଷିତ ରହେ, ବନ୍ଦ ହୋଇଥିବା ହ୍ୟାଣ୍ଡଲ୍ `DeferQueue` ବିଳମ୍ବିତ କତାକୁ ପ୍ରବେଶ କରେ।
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` implementation, ଏବଂ `NetDriver` / `NetStdDriver` shared engine କୁ forward।
- `src/tcp.rs`: `TcpDriver` ଫରୱାର୍ଡିଂ, `connectx` ଦ୍ୱାରା ସଂଯୋଗ ସ୍ଥାପନ, `SendFileHost` କାର୍ଯ୍ୟାନ୍ୱୟନ (ଏକଥରରେ `sendfile`, ସର୍ବାଧିକ ସୀମା `u64::MAX`) ଓ `StreamVecHost`ର `writev` scatter-gather ପଠନ।
- `src/udp.rs`: `UdpDriver` forward ଓ `UdpBatchHost` ର `recvmsg_x`/`sendmsg_x` batch ଏବଂ per-packet fallback।
- `src/uds.rs`: `UdsDriver` forward; Unix domain address, bind ଓ stale path reclaim shared engine ଓ `hio_posix::uds` ଦ୍ୱାରା provide ହୁଏ।
- `src/fs.rs`: opaque `MacFile` handle, `FsBlockHost` bind, `FsDriver` ଓ `SendFileDriver` forward; `file_alloc` disk pool କୁ hand କରିବା ପୂର୍ବରୁ range କୁ `io_align` ଅନୁସାରେ round କରେ, disk pool ଓ generic file operations `hio_fsblock` ରୁ ଆସେ, POSIX file helper `hio_posix` ରୁ।
- `src/fs_bulk.rs`: `FsBulkDirDriver` ର `getattrlistbulk` batch scan ଓ volume info read; batch buffer base page ଅନୁସାରେ upward round ହୁଏ।
- `src/fs_ext.rs`: `FsExtDriver`ର scatter-gather ପଠନ-ଲେଖନ, ପରିସର ଲକ୍, ଲିଙ୍କ୍ ଓ ଟାଇମ୍‌ଷ୍ଟାମ୍ପ।
- `src/net_ext.rs`: `NetExtDriver`ର ସକେଟ୍ ଟ୍ୟୁନିଂ, ଅ-ଭୋଜନ peek ଓ scatter-gather ଡାଟାଗ୍ରାମ୍।
- `src/uds_pass.rs`: `SCM_RIGHTS` ମାଧ୍ୟମରେ ବହୁ ହ୍ୟାଣ୍ଡଲ୍ ପରିବହନ ଓ `MAX_PASS_FD`।
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` ମାଧ୍ୟମରେ ମାଉଣ୍ଟ୍ ତାଲିକାର ସ୍ନାପ୍‌ଶଟ୍ ଓ ପାର୍ଥକ୍ୟ ସଂଯୋଜନ (`hio_trait::diff_mount_li` ପୁନଃବ୍ୟବହାର କରି, ଅବଶିଷ୍ଟ ଓ ମୋଟ କ୍ଷମତା ପରିବର୍ତ୍ତନକୁ ପୁନଃମାଉଣ୍ଟ୍ ଭାବେ ଗଣନା କରାଯାଏ ନାହିଁ); ହ୍ୟାଣ୍ଡଲ୍ ସ୍ଲଟ୍ `hio_slab::GenSlab` ପୁନଃବ୍ୟବହାର କରେ, ବ୍ଲକ୍ ଆକାର, ମୋଟ କ୍ଷମତା ଓ ଉପଲବ୍ଧ କ୍ଷମତା ସିଧାସଳଖ `statfs`ରୁ ନିଆଯାଏ; ଫିଲ୍ଟର୍ ପ୍ରଥମ ସ୍ନାପ୍‌ଶଟ୍‌ରୁ ପୂର୍ବରୁ ପଞ୍ଜୀକୃତ ହୁଏ, ସ୍ନାପ୍‌ଶଟ୍ ଓ `pathconf` ଉଭୟ ଡିସ୍କ୍ ପୁଲ୍‌ରେ ନିଷ୍ପାଦିତ ହୁଏ।
- `tests/unit/` ରେ `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` ଓ `tcp.rs` ଠିକା ଧରଣୀ କମିଟ୍, ପ୍ରସ୍ତୁତତା ଟେବୁଲ, ପ୍ଲାଟଫର୍ମ ଚିହ୍ନଟ, ସିଗନାଲ ପ୍ରତିକ୍ରିୟା ଓ ବିଳମ୍ବିତ ମୁକତି ଓ ବନ୍ଦ ହ୍ୟାଣ୍ଡିଲର ଲକ୍ଷ୍ୟ ବିଧବିଶ୍ଳେଷଣକୁ ଆବରଣ କରେ; `tests/net_ready.rs` ଇତ୍ୟାଦି ସମନ୍ୱୟ ପରୀକ୍ଷା `tests/` ମୂଳ ନିର୍ଦ୍ଦେଶୀରେ ଅବସ୍ଥିତ।
- `examples/wake_cancel.rs`: cross-thread wakeup, auxiliary drain, staged submit, ଓ idle reclamation demonstration।

## Usage ଓ interface

ନିମ୍ନଲିଖିତ ସମ୍ପୂର୍ଣ୍ଣ ଚାଲିକାମି ଉଦାହରଣ [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs) ସହିତ ସମ୍ପର୍କିତ:

```rust
//! ଏକ macOS event loop ଉପରେ cross-thread wakeup, auxiliary drain ଓ staging submit।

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

  /// Demo sender କୁ run କରିବାର ଅନୁମୋଦିତ ସମୟ।
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Sender ଦୁଇଟି wakeup ମଧ୍ୟରେ ଥିବା interval।
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Demo ଶେଷ କରିବାର short wait upper bound।
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Producer ପ୍ରତ୍ୟେକ wakeup ରେ push କରିବାର entry ସଂଖ୍ୟା।
  const ITEM_CNT: usize = 3;

  /// Loop ପ୍ରତ୍ୟେକ wait ପୂର୍ବରୁ ଓ ପରେ drain କରିବାର auxiliary source।
  struct DrainHook {
    /// Producer push କରିସାରି loop release କରି ନଥିବା entry ସଂଖ୍ୟା।
    pending: Arc<AtomicUsize>,
    /// ଏହି hook loop lifecycle ଭିତରେ release କରିବାର entry ସଂଖ୍ୟା।
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Demo run କରିବା।
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ରେ thread id pin କରିବା ସମ୍ଭବ ନାହିଁ, placement ସମୟରେ chosen core ର QoS class request କରିଥାଏ,
    // ଏହାର ସହିତ Mach cache affinity hint attach କରିଥାଏ।
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Loop weak reference ମାତ୍ର hold କରେ, source ନିଜ lifecycle ନିଜେ manage କରେ।
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Ordinary OS thread loop hold କରେ ନାହିଁ, ତେଣୁ କେବଳ wakeup count ବୃଦ୍ଧି କରାଏ,
    // ଏବଂ auxiliary drain ପାଇଁ work push କରେ।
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
    // Loop idle ରେ reset ହେବା ପୂର୍ବରୁ incoming wakeup, କେବଳ ପରବର୍ତ୍ତୀ round କୁ kernel event ନଥିବା
    // non-blocking scan ରେ ବିନ୍ମୁକ୍ତ, ତେଣୁ sender continuous wakeup କରେ, ବାସ୍ତବରେ wakeup event reap ହେବା ପର୍ଯ୍ୟନ୍ତ।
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

    // Base build କୌଣସି kernel change stage କରେ ନାହିଁ, ତେଣୁ flush କୌଣସି submit କରେ ନାହିଁ।
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Bounded wait ଯଦି complete ହେବ ନାହିଁ, ମଧ୍ୟ timer expire ହେଲେ return ହୁଏ।
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclaim drain ହୋଇଯାଇଥିବା burst ର ବାକି buffer release କରେ।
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

### Basic driver ଓ cross-thread wakeup

- `MacPlatform` `Platform` implement କରେ, `probe_topo` `MacTopo` return କରେ, `new_driver` current thread ରେ bound `Rc<MacDriver>` ଓ cross-thread passable `MacWake` create କରେ, ଏବଂ best-effort ଭାବେ current thread କୁ `QOS_CLASS_USER_INTERACTIVE` set କରେ। `MacDriver::new` equivalent ଭାବେ use ହୁଏ; `new_with_tick` wait tick direct accept କରେ।
- `MacDriver` `IoDriver` implement କରେ, `flush_submit`, `submit_wait`, `reclaim_idle` ଓ `local_wake` provide କରେ। `submit_wait(None)` completion, wakeup କିମ୍ବା signal ପର୍ଯ୍ୟନ୍ତ wait କରେ, `Some(d)` wait duration limit କରେ; tick install ହେଲେ non-zero wait ସେହି tick ଅନୁସାରେ upward round ହୁଏ, tick install ନହେଲେ କିମ୍ବା zero wait original duration retain କରେ, `i32::MAX` second ରୁ ଅଧିକ timeout truncated ହୁଏ।
- `MacDriver` ର ଅନ୍ୟାନ୍ୟ `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ଓ `register_aux_drain`। `net` enable କଲେ `ready_live_cnt`, `ready_seg_cnt` provide ହୁଏ; `fs` enable କଲେ `fs_pool_started` ଓ `fs_pool` provide ହୁଏ।
- `AuxDrain::drain` current round-ରେ processed entries count return କରେ। `submit_wait` dormant ହେବା ପୂର୍ବରୁ ଓ return ପରେ registered sources-କୁ drain କରେ, ତେଣୁ core thread-ରେ pushed entries-କୁ timer wait କରିବାକୁ ପଡ଼େ ନାହିଁ, ଅନ୍ୟା threads-ରେ pushed entries wakeup-ସହିତ arrive କରନ୍ତି।
- `MacWake` `RemoteWake` implement କରେ, `wake` କୌଣସି thread-ରେ call କରାଯାଇପାରେ। Handle close ହେଲେ call no-op ହୁଏ; target loop running ଅବସ୍ଥାରେ କେବଳ shared flag set ହୁଏ, target idle ଅବସ୍ଥାରେ `EVFILT_USER` trigger ହୁଏ।

### Topology probing ଓ clock

- `MacTopo` `Topology` implement କରେ, `hw.nperflevels` ଏବଂ `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` ପଢ଼େ; level zero-କୁ performance cores ଭାବରେ mark କରେ, ଅନ୍ୟା-କୁ efficiency cores ଭାବରେ; tree missing ହେଲେ `hw.logicalcpu`, `hw.ncpu`, ଓ `hw.physicalcpu`-କୁ fallback କରେ।
- `pin_current` core type ଅନୁଯାୟୀ `QOS_CLASS_USER_INTERACTIVE` କିମ୍ବା `QOS_CLASS_UTILITY` set କରେ, ଏବଂ `thread_affinity_policy` ଦ୍ୱାରା cache affinity tag write କରେ; `pin_verify` affinity policy read-back କରେ, kernel query support ନାହିଁ ହେଲେ current thread-ର QoS hint ବ୍ୟବହାର କରେ।
- `probe_page_byte` `hw.pagesize` ପ୍ରଥମେ read କରେ, fail ହେଲେ `hio_buf::page_byte()` fallback, ପରେ 4 KiB fallback; `probe_low_power` କେବଳ `HIO_LOW_POWER` read କରେ, missing କିମ୍ବା `0` ହେଲେ `false`, probe fail ହେଲେ busy polling auto-enable ହେବ ନାହିଁ।
- `profile_env` base page, low-power ଓ preset କୁ `ProfileEnv` ରେ combine କରେ; macOS ରେ NUMA ଓ cgroup ନାହିଁ, ଦୁଇଟି ଦୁଇଟି disabled ରହନ୍ତି।
- `background_worker_init` direct ଭାବେ `hio_exec::BlockingCfg::with_worker_init` କୁ pass କରିହେବ; `MacDriver` create ସମୟରେ same primitive ଦ୍ୱାରା current thread କୁ interactive class set କରେ। ଦୁଇଟି ମିଶି `pthread_set_qos_class_np` use କରି current thread set କରନ୍ତି, fail ହେଲେ inherited class retain ହୁଏ।
- `MacClock` `Clock` implement କରେ, `now_ns` ଓ `mono_now_ns` ଉଭା `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` ପଢ଼ନ୍ତି। ଏହି clock commpage ଦ୍ୱାରା provided; sampling system call-ରେ enter ହୁଏ ନାହିଁ, ଏବଂ process lifetime-ରେ monotonic ରହେ।
- `platform` module କେବଳ macOS build-ରେ exists; `IS_NATIVE` always true।

### ହାର୍ଡୱେର ସ୍ୱୟଂଚାଳିତ ଟିୟର

- Page size `hw.pagesize` ଅନୁସାରେ, `io_align` = `max(4 KiB, page_byte)`; Apple Silicon ର 16 KiB page ଏହା ଦ୍ୱାରା direct I/O buffer ଓ prealloc range ଉଭୟ constrain କରେ।
- Event loop default ରେ caller ର exact wait retain କରେ; `new_with_tick` ମାଧ୍ୟମରେ non-zero tick pass କଲେ, bounded timeout ସେହି tick ଅନୁସାରେ upward round ହୁଏ, zero timeout କେବଳ single non-blocking scan କରେ।
- P/E core `hw.perflevel*` ଦ୍ୱାରା determine ହୁଏ, missing ହେଲେ ସବୁ performance core ରେ fallback; event loop interactive class ନେଇଥାଏ, blocking thread utility class install କରିପାରେ, setting runtime ରେ safe fail କରିପାରେ, already pinned thread ନିଜ core class retain କରେ।
- Low-power starter ଦ୍ୱାରା `HIO_LOW_POWER` ମାଧ୍ୟମରେ declare ହୁଏ (non-empty ଏବଂ `0` ନହେଲେ enabled); set ହେଲେ runtime `Interrupt` force କରେ ଏବଂ NAPI disable କରେ, macOS backend ନିଜେ battery state guess କରେ ନାହିଁ।

### Generic sockets ଓ buffers

`net` feature on କରିବା ଦରକାର।

- `UnboundSock` ek hi loop-କୁ belong କରନ୍ତା ନାହିଁ descriptor-କୁ wrap କରେ, `AsRawFd` ଓ `AsFd` implement କରେ, `domain`, `sock_type` ଦ୍ୱାରା protocol family ଓ type dekhାଯାଇପାରେ, ଓ cores ମଧ୍ୟରେ by-value migrate ହୁଏ।
- `MacSock` ek hi loop ଦ୍ୱାରା adopted socket; `raw_fd`, `domain`, `sock_type`, ଓ `AsRawFd` provide କରେ। ଏହି type cross-thread ହୁଏ ନାହିଁ; destruct ସମୟରେ readiness slot return ହୁଏ।
- `MacBufPool` ଓ `MacManagedBuf` ଯଥାକ୍ରମେ `hio_buf::ManagedBufPool` ଓ `ManagedBuf` ର ପ୍ରକାର ଅଲିଆସ୍, ଅନ୍ୟ ବାକେଣ୍ଡମାନଙ୍କ ସହ ସମାନ ପ୍ରତିକୃତି ବାହାରେ। ପୋଲଟି `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` ଓ `mapped_byte_cnt` ପ୍ରଦାନ କରେ; ବ୍ୟୁଫରଟି `len`, `cap`, `is_empty`, `class`, `as_slice` ପ୍ରଦାନ କରେ, ଏବଂ `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ଓ `SetLen` ପ୍ରତିକୃତି କରେ।
- `MacDriver` `NetDriver` ପ୍ରତିକୃତି କରେ, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ଓ ଡିଫଲ୍ଟ `sock_drop` ପ୍ରଦାନ କରେ। ନୂତନ ବିବରଣୀକୁ ସମସ୍ତେ ନିଅଣ-ବିରୋଧୀ, `FD_CLOEXEC` ଓ `SO_NOSIGPIPE` ରେ ସେଟ୍ କରାଯାଏ, ଏବଂ `SockCfg` ଅନୁଯାୟୀ ପ୍ରେକ୍ଷୀ ପୁନର୍ବ୍ୟବହାର, `TCP_NODELAY`, ପ୍ରସ୍ଥାପନ/ସ୍ୱୀକାରଣ ବ୍ୟୁଫର ଓ `IPV6_V6ONLY` ପ୍ରୟୋଗ କରାଯାଏ। ଏହା ସହିତ `suspend_sock` ଓ `resume_sock` ଅଛି: ଓମ୍ଭଳ ପାର୍କିଂ ସମୟରେ କେବଳ ମୁଖ୍ୟ ଲୁପ୍ ର ଫିଲ୍ଟର ଉନ୍ମୋଚନ କରାଯାଏ ଏବଂ ହ୍ୟାଣ୍ଡିଲ ଓ ପ୍ରସ୍ତୁତତା ସ୍ଳଟ୍ ରଖାଯାଏ; ଅପ-ପାର୍କିଂ ସମୟରେ ସ୍ଥାନରେ ପୁନର୍ବାର ଲାଗାଯାଏ, ପୁନଃ ପ୍ରତିଗ୍ରହ କରାଯାଏ ନାହିଁ, ପ୍ରସ୍ତୁତତା ଅବସ୍ଥା ବ୍ୟବହାର କରାଯାଏ ନାହିଁ।
- Address encoding `sin_len` କିମ୍ବା `sin6_len`-ରେ write ହୁଏ; decoding ସମୟରେ ପ୍ରଥମେ length enough ହେଉଛି କି validation କରାଯାଏ, ତାପରେ fields ପଢ଼ାଯାଏ।

### TCP transport ଓ file sending

- `tcp` feature on କଲେ, `MacDriver` `TcpDriver` implement କରେ: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, ଓ `tcp_shutdown`।
- `tcp_connect_with` `connectx` କୋଲ କରି ପ୍ରଥମ ପ୍ୟାକେଟକୁ SYN ସହିତ ପଠାଏ; କର୍ନେଲ ପ୍ରତ୍ୟାଖ୍ୟାନ କରିଲେ ସେହି ତ୍ରୁଟିକୁ ସିଧାସଳଖ ଉପରକୁ ପଠାଯାଏ, ସାଧାରଣ `connect` ମାଧ୍ୟମରୁ ପୁନଃପ୍ରୟତ୍ନ କରି ପ୍ରାଥମିକ କାରଣ ଉପରସ୍ଥିତ କରାଯାଏ ନାହିଁ। ଅସିଂକ୍ରନସ୍ ସଂଯୋଗ ସମ୍ପୂର୍ଣ୍ଣ ହେବା ପରେ `SO_ERROR` ଦ୍ୱାରା ସଫଳତା ଓ ପ୍ରତ୍ୟାଖ୍ୟାନ ପୃଥକ କରାଯାଏ।
- Vector I/O `readv` ଓ `writev` ବ୍ୟବହାର କରେ; 16 ଟି ପର୍ଯ୍ୟନ୍ତ `iovec` stack-ରେ, beyond heap-କୁ move ହୁଏ ଓ `IOV_MAX` limit-ରେ bound ହୁଏ। `tcp_send_zc` Darwin-ରେ zero-copy path ନାହିଁ, `tcp_send`-ସହିତ same।
- `tcp_recv_managed` readiness event-ସହିତ carried byte hint ପଢ଼େ; ଦରକାର ହେଲେ `FIONREAD` ଓ ek hi `MSG_PEEK`-ରେ re-check କରେ, ତାପରେ hint-ଅନୁଯାୟୀ minimum-size pool block borrow କରେ; hint miss ହେଲେ pool block return କରେ ଓ re-dormant ହୁଏ।
- `fs` ଓ `tcp` ଉଭୟ ଚାଳୁ କଲେ, `MacDriver::send_file_fd` ନକରା ବିବରଣୀ ଏଣ୍ଟ୍ରି ରଖେ, ଭିତରରୁ ସାଧାରଣ କଡା `send_file_range` କୁ ଅଗ୍ରଗତ କରେ; `SendFileDriver::send_file_raw` ଫାଇଲ ହ୍ୟାଣ୍ଡିଲକୁ ବିବରଣୀରେ ପରିଣତ କରି ସେହି ଏକ ଏଣ୍ଟ୍ରି ଦେଇ ଯାଏ। ପ୍ରମାଣନ, ଲେଖାଯିବା ସ୍ଥାନ ବ୍ୟବଧାନ ଓ ତ୍ରୁଟି ଶ୍ରେଣୀବିଭାଗ hio_reactor ରେ, ଏହି crate କେବଳ ଗୋଟିଏ `sendfile` କରେ: ଏକକ ପଦକ୍ଷେପରେ ବାକି ପରିମାଣ ଦେଇସାରିବା (`SendFileHost::TRANSFER_MAX` ହେଉଛି `u64::MAX`), Darwin `EAGAIN` କିମ୍ବା ସିଗନାଲ ବ୍ୟାହତରେ ମଧ୍ୟ ଅଗ୍ରଗତ ଡାଟା ଡିଲିଭର୍ଡ ପରିମାଣ ଲେଖେ, ସେହି ପରିମାଣ ଏହି ପଦକ୍ଷେପର ଅଗ୍ରଗତି ଭାବେ କଡାକୁ ଦିଆଯାଏ।
- ଶୂନ୍ୟ ଦୈର୍ଘ୍ୟ ଚିପା ହେବା ପୂର୍ବରୁ `Ok(0)` ପ୍ରତିଲେଖନ କରେ: `sendfile` ଏହାକୁ ଫାଇଲର ଶେଷ ପର୍ଯ୍ୟନ୍ତ ପଠାଇବା ଭାବେ ବୁଝିବ। ଦୈର୍ଘ୍ୟ ଶୂନ୍ୟଠାରୁ ଅଧିକ ହେଲେ, ଅଫସେଟ `off_t` ସୀମା ଅତିକ୍ରମ କଲେ `InvalidInput` ପ୍ରତିଲେଖନ କରେ, ଅଞ୍ଚଳ `off_t::MAX` ରେ କଟାଯାଏ, ଋଣାତ୍ମକ ଅଫସେଟକୁ ପରିବର୍ତ୍ତନ ହୁଏ ନାହିଁ; ପ୍ରତ୍ୟେକ ଅପେକ୍ଷା ପରେ ଲକ୍ଷ୍ୟ ବିବରଣୀ ପୁନଃ ବିଧବିଶ୍ଳେଷଣ କରାଯାଏ, ବନ୍ଦ ହ୍ୟାଣ୍ଡିଲ କର୍ନେଲ କୋଲ ପୂର୍ବରୁ `EBADF` ପ୍ରତିଲେଖନ କରେ।

### UDP batching ଓ ECN

`udp` feature on କରିବା ଦରକାର।

- `MacDriver` `UdpDriver` ପ୍ରତିକୃତି କରେ, ସମକାଳୀନ ବିନ୍ୟାସ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), ଅସିଂକ୍ରନସ୍ ଏକକ ପ୍ୟାକେଟ ଓ ବ୍ୟାଚ୍ ପଠା/ଆସନ୍ତା (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ଓ ନିଅଣ-ବିରୋଧୀ ଦ୍ରୁତ ପାଥ୍ (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ସହିତ।
- ଏକକ ବ୍ୟାଚ୍ ସର୍ବାଧିକ ସୀମା ବ୍ୟାଚ୍ କ୍ଷମତା ଦ୍ୱାରା ନିର୍ଦ୍ଧାରିତ। `recvmsg_x` ଓ `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` ଦ୍ୱାରା ସେହି ଲୁପ୍ ଥ୍ରେଡ୍ ରେ ପ୍ରଥମ ବାର ବ୍ୟବହାର ସମୟରେ ଗୋଟିଏ ବାର ବିଧବିଶ୍ଳେଷଣ କରାଯାଏ ଓ ଥ୍ରେଡ୍-ସ୍ଥାନୀୟ ଅଧିକାରୀରେ ରଖାଯାଏ, ତେଣୁ ବ୍ୟାଚ୍ ଏଣ୍ଟ୍ରି ଅଟୋମିକ୍ ପରିମାଣ ପଢ଼େ ନାହିଁ; ପ୍ରତୀକ୍ ଅଭାବ କିମ୍ବା `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` ଫେରାଇଲେ ପ୍ୟାକେଟ-ଦ୍ୱାରା-ପ୍ୟାକେଟ `recvmsg` ଓ `sendmsg` କୁ ପଛକୁ ଫିରି ଯାଏ। ଡିବଗ୍ ବିନ୍ୟାସରେ `HIO_MAC_UDP_NO_MSG_X` ସେଟ୍ କରି ପଛକୁ ଫିରି ପାଥ୍ ବୂଲି କରିପାରିବ, ଚଳୀ ଓ ପ୍ରତୀକ୍ ଉଭୟ ଲୁପ୍ ଥ୍ରେଡ୍ ଦ୍ୱାରା ଗୋଟିଏ ବାର ପଢ଼ାଯାଏ।
- `udp_send_connected` ଓ `try_send_connected` ସଂଯୁକ୍ତ ସୋକେଟ୍ ଉପରେ ଲକ୍ଷ୍ୟ ପ୍ରେକ୍ଷୀ ଛାଡ଼ିଦିଏ, XNU ରେ ଡିସ୍ପଲେସିଟ ପ୍ରେକ୍ଷୀକୁ `EISCONN` ରେ ପ୍ରତ୍ୟାଖ୍ୟାନ କରିବା ଅଟଳ; `udp_recv_connected` ଓ `try_recv_connected` ଉତ୍ସ ପ୍ରେକ୍ଷୀ ଛାଡ଼ିଦିଏ ଓ କେବଳ ବାଇଟ୍ ପରିମାଣ ଫେରାଏ, କର୍ନେଲର ସଂଯୁକ୍ତ ସେମାଣ୍ଟିକ୍ ସହ ମେଳ ଖାଏ।
- `MsghdrX` XNU-ର `struct msghdr_x` ଅନୁଯାୟୀ declared; compile-time assertion public `msghdr`-ର each field offset ଓ overall size, alignment-କୁ structure-ରେ pin କରେ।
- Receiver `IP_RECVTOS` କିମ୍ବା `IPV6_RECVTCLASS` ଦ୍ୱାରା per-packet traffic class ପଢ଼େ, low 2 bits-କୁ ECN codepoint ଭାବରେ ନେଏ; `set_tos_ecn` `IP_TOS` ଓ `IPV6_TCLASS`-ରେ write କରେ।
- Connected socket-ର batch send-ରେ ପ୍ରଥମେ `getpeername` ଦ୍ୱାରା peer ପଢ଼ାଯାଏ ଓ per-packet compare କରାଯାଏ; mismatch-ରେ `EISCONN` report ହୁଏ, `sendmsg_x` connected fast path-ରେ destination address-କୁ silently ignore କରିବାରୁ avoid କରାଯାଏ।
- `set_gro` request accept କରେ କିନ୍ତୁ merging execute କରେ ନାହିଁ; `gso_max_seg` 1 return କରେ; `udp_send_gso` each segment-କୁ independent datagram ଭାବରେ batch call-କୁ hand over କରେ।

### Unix domain sockets

`uds` feature on କରିବା ଦରକାର।

- `MacDriver` `UdsDriver` implement କରେ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, ଓ `uds_shutdown` provide କରେ।
- Path non-empty filesystem path ହେବା ଦରକାର: first byte NUL abstract name reject ହୁଏ, internal NUL ଓ path+trailing NUL `sun_path`-ରେ fit ନାହିଁ କଲେ ମଧ୍ୟ error; encoding-ରେ `sun_len` write ହୁଏ, length address family, path, ଓ trailing NUL-କୁ cover କରେ।
- `uds_bind` `EADDRINUSE` encounter କଲେ datagram probe ଦ୍ୱାରା path-କୁ connect କରେ: socket file ଓ `ECONNREFUSED` return କରୁଥିବା stale entries delete ହୋଇ retry ହୁଏ; active listeners, regular files, directories, symbolic links unchanged ରହନ୍ତି।

### ହ୍ୟାଣ୍ଡିଲର ବିଳମ୍ବିତ ମୁକ୍ତି

- ଡିରେକ୍ଟୋରୀ ଡିଟେକ୍ସନ୍ ଓ ମାଉଣ୍ଟ ଡିଟେକ୍ସନ୍ ହ୍ୟାଣ୍ଡିଲ ଲୁପ୍ ଅବସ୍ଥା ଉଦ୍ୟାତ ହୋଇଥିବା ସମୟରେ ବିନଷ୍ଟ ହେଲେ, ସ୍ଳଟ୍ ଓ ବିବରଣୀକୁ ଥ୍ରେଡ୍-ସ୍ଥାନୀୟ `hio_slab::DeferQueue` ବିଳମ୍ବିତ କୂ ସ୍ଥାନକୁ ଦେଇ ସାଏ, ନିକଟତମ `submit_wait` ରେ ବନ୍ଦ; ବିବରଣୀ `EV_DELETE` ସମ୍ପୂର୍ଣ୍ଣ ହେବା ପର୍ଯ୍ୟନ୍ତ ଖୋଲା ରହେ, ନୂତନ ଡିଟେକ୍ସନ୍ ପାଇଁ ସେହି ବିବରଣୀ ପ୍ରତୀକ୍ ପୁନଃବ୍ୟବହାର କରି ଉନ୍ମୋଚନକୁ ରୋକିବା ପାଇଁ।
- `MacSignal` ଲୁପ୍ ଅବସ୍ଥା ଉଦ୍ୟାତ ହୋଇଥିବା ସମୟରେ ବିନଷ୍ଟ ହେଲେ, ସ୍ଳଟ୍ ଓ ପିଢ଼ି ମାର୍କକୁ ଥ୍ରେଡ୍-ସ୍ଥାନୀୟ ବିଳମ୍ବିତ କୂ ସ୍ଥାନକୁ ଧକ୍କା ଦିଏ, ନିକଟତମ `submit_wait` ସ୍ଳଟ୍ ମୁକ୍ତି, `EV_DELETE` ଓ ପ୍ରକ୍ରିୟା-ସ୍ତର arm ଗଣନା ହ୍ରାସ ପୂର୍ଣ୍ଣ କରେ; ଲୁପ୍ ବନ୍ଦ ହେଲେ ଏହି ଲୁପ୍ ର ବାକି କୂ ସ୍ଥାନ ଆଇଟମକୁ ସିଧାସଳଖ ଫିଙ୍ଗି ଦିଏ, କାରଣ ସ୍ୱଚ୍ଛନ୍ଦ ଅବସ୍ଥାରେ ସମସ୍ତେ ମୁକ୍ତ ହୋଇସାରିଛି।
- Socket release queue empty ହେଲେ weak reference downgrade ଓ owner compare skip ହୁଏ, idle round ରେ ଏହି overhead ନେବ ନାହିଁ।
- `MacDirWatch` କେବଳ ଡିରେକ୍ଟୋରୀ-ସ୍ତରୀୟ ଡର୍ଟି ଇଭେଣ୍ଟ ଉତ୍ପନ୍ନ କରେ (`name` ଖାଲି, ଶୂନ୍ୟ ହିପ୍ ଆଲୋକେସନ); କଲ୍‌ର୍ ପକ୍ଷ `FsBulkDirDriver` ସହ ମିଶି ପୁନଃସ୍କାନ୍ କରେ; XNUର `EVFILT_VNODE` ଉପ-ଫାଇଲ୍ ନାମ ପ୍ରଦାନ କରେନାହିଁ, ତେଣୁ ହ୍ୟାଣ୍ଡଲ୍ ପାଥ୍ ସଂରକ୍ଷଣ କରେନାହିଁ ଏବଂ ସ୍ନାପଶଟ୍ ଅବସ୍ଥା ବହନ କରେନାହିଁ। କେବଳ `RENAME` ସବ୍‌ସ୍କ୍ରାଇବ୍ କରିବାବେଳେ ଡିରେକ୍ଟୋରୀର `NOTE_WRITE`କୁ ମଧ୍ୟ ସବ୍‌ସ୍କ୍ରାଇବ୍ କରାଯାଏ; ଫଳରେ ଡିରେକ୍ଟୋରୀରେ ଥିବା ଏଣ୍ଟ୍ରିର ନାମ ବଦଳିଲେ ଖାଲି ନାମଯୁକ୍ତ ଏକ `RenameTo` ପୁନଃସ୍କାନ୍ ସଙ୍କେତ ଉତ୍ପନ୍ନ ହୁଏ।
- ମାଉଣ୍ଟ ଟେବୁଲ୍‌ର `getfsstat` ଏବଂ ପ୍ରତ୍ୟେକ ମାଉଣ୍ଟ୍ ପଏଣ୍ଟର `pathconf` ସମ୍ପୂର୍ଣ୍ଣ ଭାବେ `MacDriver::fs_pool`କୁ ସୁପରଦା କରାଯାଏ, ନେଟୱର୍କ ମାଉଣ୍ଟ୍ କିମ୍ବା ନିଦ୍ରାବସ୍ଥାରେ ଥିବା ବାହ୍ୟ ଭଲ୍ୟୁମ୍‌ର ବ୍ଲକିଂ କଲ୍ ଇଭେଣ୍ଟ ଲୁପ୍ ଥ୍ରେଡ୍‌କୁ ଅଟକାଇବେନାହିଁ।
- ମାଉଣ୍ଟ ଲିସେନିଂ `mount_watch_open`ରେ ପ୍ରଥମେ `EVFILT_FS` ରେଜିଷ୍ଟର୍ କରେ; ପ୍ରଥମ `mount_watch_next` କେବଳ ବେସ୍‌ଲାଇନ୍ ସ୍ଥାପନ କରେ; ତା'ପରେ ପ୍ରତ୍ୟେକ ରାଉଣ୍ଡରେ ପ୍ରଥମେ `dirty`କୁ ସଫା କରାଯାଏ, ତା'ପରେ ନୂଆ ସ୍ନାପଶଟ୍ ନେଇ ପାର୍ଥକ୍ୟ ମର୍ଜ କରାଯାଏ, ଏବଂ କୌଣସି ପରିବର୍ତ୍ତନ ନଥିଲେ ହିଁ ସସ୍ପେଣ୍ଡ କରାଯାଏ। ସ୍ନାପଶଟ୍ ସମୟରେ ଆସୁଥିବା ନୋଟିଫିକେସନ୍‌ଗୁଡ଼ିକ ପରବର୍ତ୍ତୀ ରାଉଣ୍ଡକୁ ତୁରନ୍ତ ଜଗାଇଦେବେ, ଖୋଇଯିବ ନାହିଁ। ସମାନ ହ୍ୟାଣ୍ଡଲ୍‌ରେ ଥିବା ସମାନ୍ତରାଳ ପ୍ରତୀକ୍ଷାଗୁଡ଼ିକୁ ଜମା କରାଯାଇଥିବା କ୍ରମ ଅନୁସାରେ ସ୍ନାପଶଟ୍ ନମ୍ବର ଦିଆଯାଏ; ଅପଡେଟ୍ ହୋଇଥିବା ସ୍ନାପଶଟ୍‌ରୁ ପୁନଃସ୍ଥାପନ ପରେ ପୁରୁଣା ସ୍ନାପଶଟ୍‌ଗୁଡ଼ିକ ଛାଡ଼ିଦିଆଯାଏ ଏବଂ ବେସ୍‌ଲାଇନ୍ ପଛକୁ ଯାଏ ନାହିଁ।
- ଡିରେକ୍ଟୋରୀ ପ୍ରତୀକ୍ଷାଗୁଡ଼ିକ ପ୍ରତୀକ୍ଷା ଟୋକେନ୍ ଅନୁସାରେ waker ରେଜିଷ୍ଟର୍ କରେ: ପ୍ରଥମ ପ୍ରତୀକ୍ଷାକୁ ଇନ୍‌ଲାଇନ୍‌ରେ ରଖାଯାଏ, ପ୍ରତିଯୋଗିତା ଘଟିଲେ ହିଁ `GenSlab<Waker>`କୁ ଇନ୍‌ଲେଟେଡ୍ ଭାବେ ବ୍ୟବହାର କରାଯାଏ; କ୍ୟାନ୍ସଲ୍ କରିବାବେଳେ କେବଳ ନିଜର ରେଜିଷ୍ଟ୍ରେସନ୍ ହଟାଯାଏ, ଇଭେଣ୍ଟ ସବୁ ଜୀବିତ ପ୍ରତୀକ୍ଷାକୁ ଜଗାଏ, ଏବଂ `pending`କୁ ଏବେ ମଧ୍ୟ କେବଳ ଜଣେ ପ୍ରତୀକ୍ଷାକାରୀ ନେଇଯାଏ; ମାଉଣ୍ଟ ପ୍ରତୀକ୍ଷା ସ୍ଲଟ୍‌ଗୁଡ଼ିକ ପ୍ରତୀକ୍ଷାକାରୀ ଅନୁସାରେ `WaitSet`ରେ ରେଜିଷ୍ଟର୍ କରେ, ଏବଂ ସମାନ୍ତରାଳ ପ୍ରତୀକ୍ଷା ଓ କ୍ୟାନ୍ସଲ୍ କରିବାବେଳେ କେବଳ ନିଜର ରେଜିଷ୍ଟ୍ରେସନ୍ ହଟାଯାଏ।
- `dir_watch_close` ଏବଂ `mount_watch_close` ହ୍ୟାଣ୍ଡଲ୍‌ର ମାଲିକାନା ଯାଞ୍ଚ କରନ୍ତି; `MacDriver` ପାର୍ଶ୍ୱରୁ କଲ୍ କଲେ `InvalidInput` ଫେରାଏ; ଖପ୍ ହୋଇଥିବା ହ୍ୟାଣ୍ଡଲ୍‌କୁ ତାହାର ମାଲିକ ଲୁପ୍ ଡିଷ୍ଟ୍ରକ୍ଟର୍ ସମୟରେ ମୁକ୍ତ କରେ।

### File operations ଓ disk pool

`fs` କିମ୍ବା `watch` ଫିଚର ସକ୍ରିୟ କରିବା ଆବଶ୍ୟକ; `watch`ର ଡିରେକ୍ଟୋରି ଏବଂ ମାଉଣ୍ଟ୍ ଟେବୁଲ୍ ସ୍କାନ୍ ସମାନ ଡିସ୍କ୍ ପୁଲ୍‌କୁ ପୁନଃବ୍ୟବହାର କରେ।

- `MacFile` `raw_fd`, `AsRawFd`, ଓ `Debug` provide କରେ। Descriptor `Rc<OwnedFd>`-ରେ stored; in-flight operations own clone hold କରନ୍ତି, future cancelled ଓ handle dropped ହେଲେ final owner close କରେ।
- `hio_fsblock::FsPool` `MacDriver::fs_pool` ଦ୍ୱାରା on-demand start ହୁଏ। `submit` `FsFuture` return କରେ, `submit_batch` input order ରେ arrange ହୋଇଥିବା `Vec<FsFuture<R>>` return କରେ, output ସବୁ `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ଓ `worker_qos` observe ପାଇଁ।
- `FsOp` `nop`, `callback`, ଓ caller-କୁ descriptor ଓ buffer lifetime guarantee କରିବାକୁ ଦେଇଥିବା unsafe constructors `read_at`, `write_at` provide କରେ। Future early dropped ହେଲେ ring slot cancel flag-ରେ short-circuit ହୁଏ; abandoned payload slot-ଠାରେ parked ହୁଏ, core thread drain complete events ସମୟରେ release କରେ।
- Core ଓ worker threads ମଧ୍ୟରେ two 256-slot single-producer single-consumer rings; two indexes each 128-byte cache line hold କରନ୍ତି। Worker thread dormant ହେବା ପୂର୍ବରୁ ଓ core thread doorbell ring-କୁ ପୂର୍ବରୁ `SeqCst` fence execute ହୁଏ, ARM64-ରେ store-load reordering ଦ୍ୱାରା wakeup miss-କୁ avoid କରେ। Worker thread operation panic capture କରେ ଓ error completion publish କରେ, ring slot permanently lost ହେବାରୁ avoid କରେ।
- `MacDriver` `FsDriver` implement କରେ: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, ଏବଂ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- Darwin ରେ `O_DIRECT` ନାହିଁ, `Cap::direct_io` true, open ସମୟରେ `F_NOCACHE` ଦ୍ୱାରା descriptor ର unified buffer cache off କରାଯାଏ, ଏହି hint reject କଲେ open fail ହୁଏ; `no_cache` best-effort ଭାବେ cache off କରେ। Ordinary read/write `pread` ଓ `pwrite` ମାଧ୍ୟମରେ worker thread କୁ hand ହୁଏ, single length `i32::MAX` ଅତିକ୍ରମ କରିବ ନାହିଁ; `O_APPEND` ଥିବା handle `write` use କରେ, କାରଣ XNU `pwrite` ରେ append semantics drop କରେ।
- `file_sync`-ର `SyncMode::Data` ଓ `SyncMode::Barrier` `F_BARRIERFSYNC` path ନିଏ, `SyncMode::Full` `F_FULLFSYNC` path ନିଏ; volume command support ନାହିଁ ହେଲେ `fsync`-କୁ fallback କରେ। `fs_sync_dir` directory-କୁ `O_DIRECTORY`-ରେ open କରି `F_FULLFSYNC` execute କରେ।
- `file_alloc` ପ୍ରଥମେ `[off, off + len)` କୁ `io_align` ଅନୁସାରେ outward round କରେ, ପରେ `F_PREALLOCATE` ଓ `F_PEOFPOSMODE` ଦ୍ୱାରା target end ପର୍ଯ୍ୟନ୍ତ reserve କରେ, ପ୍ରଥମେ contiguous demand କରେ, fail ହେଲେ contiguous ହଟାଇ ପୁନର୍ବର୍ତ୍ତୀ try କରେ; round `i64::MAX` ପାର ହେଲେ original range retain କରି range check ରେ decide ହୁଏ, origin ରେ ବାହାର range ର invalid input return ହୁଏ, wrap-around ହେବ ନାହିଁ।
- `F_NOCACHE` ଦ୍ୱାରା open ହୋଇଥିବା descriptor unified cache ଦେଇ ଯାଏ ନାହିଁ, read/write buffer ଓ file range `io_align` boundary ରେ ରହିବା ଉଚିତ୍; buffer side `hio_buf::AlignedBuf` ଦ୍ୱାରା guarantee ହୁଏ, `file_advise` `F_RDAHEAD` ଦ୍ୱାରା sequential pre-read toggle କରେ, `Advise::DontNeed` direct return ହୁଏ।

### macOS ବାହାରେ କ୍ରସ୍-ବିଲ୍ଡ

Non-macOS target ରେ driver, network ଓ file module compile ହୁଏ ନାହିଁ, `platform` module ମଧ୍ୟ absent, crate କେବଳ empty root module retain କରେ। Upper workspace ଏହା ଦ୍ୱାରା Linux, Windows ଆଦି environment ରେ cross-platform compile ଓ check complete କରିପାରେ।
