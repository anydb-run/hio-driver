# hio_mac

hio runtime ၏ macOS backend။ `kqueue` ၏ `kevent64` interface ကို တိုက်ရိုက်အခြေခံ implement လုပ်ထားပြီး၊ single-core event loop အတွက် topology နှင့် quality of service management၊ cross-thread wakeup၊ socket readiness cache၊ TCP၊ UDP၊ Unix domain socket နှင့် on-demand စတင်သည့် file pool များကို ခံစားပေးသည်။

macOS တွင် `eventfd` မရှိဘဲ socket အပေါ် async submit မပြုလုပ်နိုင်ပါ။ `hio_mac` သည် `kqueue` descriptor တစ်ခုဖြင့် event loop ကို carry လုပ်ပြီး၊ submit၊ reap နှင့် wakeup တို့အားလုံး pathway တစ်ခုတည်းသို့ converge ဖြစ်သည်။ Regular file များက `kqueue` ဖြင့် drive မပြုလုပ်နိုင်သဖြင့် on-demand စတင်သည့် file pool thread သို့ hand off လုပ်သည်။

## အဓိကလက္ခဏာများ

- Single-descriptor event loop: submission၊ completion reaping နှင့် wake-up များသည် `kqueue` တစ်ခုတည်းကို အသုံးပြုကြသည်။ ပြောင်းလဲမှုများကို 128 ခုစီ batch လောက် kernel သို့ ပေးပို့ပြီး `EV_ERROR` ပြန်ကြားချက်ကို ဖတ်သည်။ event batch တစ်ခု၏ အများဆုံးအရေအတွက်လည်း 128 ဖြစ်သည်။
- Edge-triggered readiness: initial adoption တွင် `EVFILT_READ` နှင့် `EVFILT_WRITE` (`EV_CLEAR`) ကို stash လုပ်ပြီး၊ next `submit_wait` batch တွင် batch register လုပ်သည်။ Steady-state I/O တွင် change submit မပြုလုပ်တော့ပါ။ Handle wrapper သည် shared engine ၏ `hio_reactor::Sock` ကို share လုပ်ပြီး၊ `Rc<SockReady>` single-core cache သို့ direct connect ဖြစ်ကာ hot path တွင် lock-free ဖြစ်သည်။ Submit successful ဖြစ်ရောက်သည့်အခါ consumed prefix အရ `set_registered(true)` ကို တိုက်ရိုက် write လုပ်ပြီး၊ `udata` decode သို့မဟုတ် lookup မပြုလုပ်တော့ပါ။ Paired filter ၏ mark overhead သည် change length နှင့် unrelated ဖြစ်သည်။ Consumed prefix သည် `change_head` cursor ဖြင့် advance လုပ်ပြီး၊ tail ကို move မပြုလုပ်တော့ပါ။ Prefix သည် paired အလယ်တွင် truncated ဖြစ်ပါက ထို pair ကို pending ထားပြီး consumed count သာ subtract လုပ်သည်။ Socket release လုပ်သည့်အခါ ၎င်း၏ change သို့မူရ် (tombstone) တပ်ပြီး pending item ကို remove လုပ်ကာ၊ tail ကို next submit တွင် one-pass compact လုပ်သည်။ Socket တစ်ခုချင်းအတွက် remaining index များကို reshuffle မပြုလုပ်တော့ပါ။
- Partitioned deferred release: descriptor ကို borrowed state တွင် loop close လုပ်သည့်အခါ၊ release item များကို owning loop အရ group လုပ်ပြီး queue ထည့်သည်။ ခေတ္တတစ်ခုစီတွင် စွဲ loop ၏ group သာ take ဖြစ်ပြီး၊ အခြား loop ၏ pending release item များက scan တွင် မပါဝင်ပါ။ Already vanishing loop ၏ group များကို kernel complete မတိုင်မီ ယခု thread ဖြင့် unified release လုပ်သည်။
- အခြေခံစာမျက်နှာနှင့် တိုက်ဆိုင်မှုလိုက်လျောညီထွေ: `getattrlistbulk` ၏ အစုလိုက်ဘတ်ဖာကို `hio_buf::page_byte()` အရ အပေါ်သို့ ပြည့်အပ်သည်။ `F_PREALLOCATE` ဧရိယာကို `hio_buf::io_align()` (4 KiB ထက်မနည်းသော အခြေခံစာမျက်နှာ) အရ အပြင်ဘက်သို့ ပြည့်အပ်ပြီး၊ 4 KiB ကို Apple Silicon ၏ စာမျက်နှာအရွယ်အစားဟု မသတ်မှတ်တော့ပါ။
- Cross-thread wake-up: `MacWake` တွင် shared awake flag နှင့် မှတ်ပုံတင်ထားသည့် `EVFILT_USER` ပါဝင်သည်။ target loop အလုပ်လုပ်နေစဉ် flag ကိုသာ ပြောင်းလဲပြီး target အိပ်နေသည့်အခါ သို့မဟုတ် အိပ်တော့မည့်အခါမှသာ `NOTE_TRIGGER` ဖြင့် kernel ထဲ ဝင်ရောက်သည်။
- QoS placement: `MacTopo` သည် `hw.perflevel*` မှ performance core နှင့် efficiency core ကို parse လုပ်ပြီး၊ placement တွင် `pthread` QoS class သတ်မှတ်ကာ Mach cache affinity hint ကို add လုပ်သည်။ Event loop သည် `QOS_CLASS_USER_INTERACTIVE` ကို take လုပ်ပြီး၊ blocking worker thread များက `background_worker_init` ကိုတိုင် `QOS_CLASS_UTILITY` ကို take လုပ်နိုင်သည်။ Kernel ငှားဆောင်ပါက inherited class သာ remain လုပ်သည်။ Disk pool ၏ worker class သည် `hio_fsblock` ကိုယ်တိုင် probe လုပ်သည်။
- Optional disk pool: `hio_fsblock::FsPool` သည် initial file operation တွင် start လုပ်ပြီး၊ worker thread များက `QOS_CLASS_USER_INITIATED` ဖြင့် performance core တွင် resident လုပ်ကာ synchronous burst ၏ cross-cluster wakeup latency ကို ကာကွယ်သည်။ Core နှင့် worker thread များသည် 128 byte aligned single-producer single-consumer ring နှစ်ခုဖြင့် communicate လုပ်ပြီး၊ ring slot သည် single cache line (`FsOp` ≤ 48 byte၊ `SubJob` နှင့် `DoneJob` ≤ 64 byte) တွင် limit လုပ်ထားသည်။ Idle state တွင် `OpenPath` နှင့် `IovSet` box များကို pool သို့ recycle လုပ်သည်။
- Synchronous destruction: `MacFile` နဲ့ `MacSock` ၏ `Drop` မှာ default `file_drop` / `sock_drop` နဲ့ calling thread မှာ descriptor နဲ့ readiness registration ကို direct release လုပ်သည် ၊ task မ allocate လုပ်ပါ ၊ loop လည်နေခြင်းကို မ rely လုပ်ပါ။
- ထောင့်မှန်လက္ခဏာ အပိုင်းခွဲများ: `net`၊ `tcp`၊ `udp`၊ `uds`၊ `fs`၊ `watch`၊ `shm`၊ `proc`၊ `tty`၊ `signal` တစ်ခုစီကို ဂိတ်ထားပြီး လိုအပ်ချက်အရ သက်ဆိုင်ရာ မူလအခြေအတင်များကို ထည့်သွင်းသည်။

## Feature Gate များ

- မူလလက်ကျန်လက္ခဏာများ: `MacPlatform`၊ `MacDriver`၊ `MacWake`၊ `MacTopo`၊ `MacClock`၊ `mono_now_ns`၊ `AuxDrain`
- `net` (`hio_posix/net`၊ `hio_reactor/net`၊ `ihash`၊ `hio_slab` တို့လည်း ဖွင့်ပေးသည်): `UnboundSock`၊ `MacSock`၊ `MacBufPool`၊ `MacManagedBuf`၊ `hio_reactor` မျှဝေသော အသင့်ဖြစ်စာရင်း
- `tcp` (`net`၊ `hio_posix/tcp`၊ `hio_reactor/tcp` တို့လည်း ဖွင့်ပေးသည်): `TcpDriver` အကောင်အထည်ဖော်မှု၊ `connectx` ချိတ်ဆက်မှု၊ ဗက်တာဖြင့် ပို့/လက်ခံ၊ `kevent64_s::data` အရ အညွှန်းပြသော စီမံထားသည့် ပက်ကက်လက်ခံမှု
- `idle` (`tcp`၊ `hio_posix/idle`၊ `hio_slab/idle` တို့လည်း ဖွင့်ပေးသည်): `IdlePoll`၊ အလုပ်မရှိချိန် အစုလိုက်စောင့်ကြည့်မှုအတွက် သီးသန့် တစ်ကြိမ်သုံး `kqueue` စစ်ဆေးသူ
- `udp` (`net`၊ `hio_posix/udp`၊ `hio_reactor/udp` တို့လည်း ဖွင့်ပေးသည်): `UdpDriver` အကောင်အထည်ဖော်မှု၊ အစုလိုက်ပို့/လက်ခံ၊ ECN ပို့/လက်ခံ၊ ချိတ်ဆက် socket ၏ ဂန္ထဝင်နေရာ စစ်ဆေးမှု
- `uds` (`net`၊ `hio_posix/uds`၊ `hio_reactor/uds` တို့လည်း ဖွင့်ပေးသည်): `UdsDriver`၊ `UdsHandlePassDriver` (`SCM_RIGHTS` ဖြင့် handle အများအပြားကို အတိုင်းအတာတစ်ခုတည်းဖြင့် လွှဲပြောင်းခြင်း)
- `fs` (`hio_fsblock`၊ `hio_posix/fs` တို့လည်း ဖွင့်ပေးသည်): `MacFile`၊ `hio_fsblock` ၏ `FsOp`/`FsPool`၊ အဆက်မပြတ်ဖိုင်လုပ်ဆောင်မှုအားလုံးနှင့် `FsExtDriver`၊ `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (`hio_posix/fs`၊ `hio_fsblock` နှင့် `hio_slab` တို့လည်း ဖွင့်ပေးသည်): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/ပိုက်လိုင်း) နှင့် `MountWatchDriver` (`EVFILT_FS` + `getfsstat`)။ ဒိုင်ရက်တိုရီနှင့် မောင့်ဇ်ဇယား စစ်ဆေးမှုများကို disk pool ပေါ်တွင် ဆောင်ရွက်သည်။
- `shm` (`hio_posix/shm` လည်း ဖွင့်ပေးသည်): `ShmDriver` နှင့် `MacShm` (`shm_open` + `mmap`)
- `proc` (`hio_posix/proc` လည်း ဖွင့်ပေးသည်): `ProcSpawnDriver` (`posix_spawnp` whitelist မှ အမွေဆက်ခံခြင်း၊ `Suspend`/`Resume`/`Kill`)
- `tty` (`hio_posix/tty` လည်း ဖွင့်ပေးသည်): `TtyDriver` နှင့် `MacRawGuard`
- `signal` (`hio_posix/signal`၊ `parking_lot`၊ `hio_slab` တို့လည်း ဖွင့်ပေးသည်): `SignalDriver` နှင့် `MacSignal` (`EVFILT_SIGNAL`)

`fs` နှင့် `tcp` တို့ကို တစ်ပြိုင်နက်ဖွင့်ထားသည့်အခါ `MacDriver` သည် `SendFileHost` နှင့် `SendFileDriver` ကို ထပ်မံအကောင်အထည်ဖော်ပြီး Darwin ၏ `sendfile` မှတဆင့် ဖိုင်အပိုင်းအခြားကို socket သို့ ပို့ဆောင်သည်။

## ဖိုင်ဖွဲ့စည်းပုံ

- `src/lib.rs`: module ဖွဲ့စည်းမှု၊ feature gate များနှင့် crate root ၏ public export များ။
- `src/tune.rs`: platform-independent pure derivation: QoS class mapping၊ wait timeout tick round၊ `io_align` range round နှင့် probe fallback၊ non-Darwin host တွင် unit test လုပ်နိုင်သည်။
- `src/topo.rs`: `MacTopo` topology parse နှင့် QoS placement၊ base page နှင့် low power probe၊ `MacClock`၊ `mono_now_ns`။
- `src/wake.rs`: shared awake flag နှင့် `EVFILT_USER` wake-up ကို implement လုပ်ထားသည့် `MacWake`။
- `src/kqueue.rs`: `MacPlatform`၊ `MacDriver` နှင့် `kevent64` event loop၊ မျှဝေထားသော အသင့်ဖြစ်အခြေအနေ `ReactorInner`။ ယာယီသိမ်းဆည်းထားသော စာရင်းများအတွက် `change_head` cursor နှင့် tombstone အမှတ်အသားတို့ဖြင့် socket တစ်ခုချင်းစီကို ရွှေ့ပြောင်းမှုကို ဖယ်ရှားထားသည်။ `compact_dead_change` သည် နောက်တစ်ကြိမ် submit လုပ်သည့်အခါ တစ်ခါတည်း compressed လုပ်ပြီး release နှင့် write interest ပြောင်းလဲမှုများကို `hio_slab::DeferQueue` သို့ ထည့်သွင်းသည်။ drain လုပ်ရာတွင် `hio_posix::aux` ကို ပြန်လည်အသုံးပြုသည်။
- `src/watch.rs`: ဒိုင်ရက်တိုရီ၊ process exit နှင့် raw descriptor စောင့်ကြည့်မှုများအတွက် `WatchDriver` အကောင်အထည်ဖော်မှု။ slot table ကို `hio_slab::GenSlab` ဖြင့် ပြန်လည်အသုံးပြုပြီး၊ စောင့်ကြည့်မှု token ၏ upper bits တွင် watch အမှတ်အသားကို ထိန်းသိမ်းထားသည်။ ပိတ်ထားသော handle များကို `DeferQueue` နှောင့်နှေးစေသူ စာရင်းထဲ ထည့်သွင်းသည်။
- `src/net.rs`: `UnboundSock`၊ `MacSock`၊ `MacBufPool`၊ `MacManagedBuf`၊ `ReactorHost` implement၊ `NetDriver` / `NetStdDriver` မှ shared engine သို့ forward။
- `src/tcp.rs`: `TcpDriver` forwarding၊ `connectx` ချိတ်ဆက်မှု၊ `SendFileHost` အကောင်အထည်ဖော်မှု (တစ်ကြိမ်တည်း `sendfile`၊ အများဆုံး `u64::MAX`) နှင့် `StreamVecHost` ၏ `writev` scatter ပို့ဆောင်မှု။
- `src/udp.rs`: `UdpDriver` forward နှင့် `UdpBatchHost` ၏ `recvmsg_x`/`sendmsg_x` batch နှင့် per-packet fallback။
- `src/uds.rs`: `UdsDriver` forward။ Unix domain address၊ bind နှင့် stale path reclaim ကို shared engine နှင့် `hio_posix::uds` ကိုတိုင် provide လုပ်သည်။
- `src/fs.rs`: opaque `MacFile` handle၊ `FsBlockHost` bind၊ `FsDriver` နှင့် `SendFileDriver` forward။ `file_alloc` သည် disk pool သို့ hand off မတိုင်မီ range ကို `io_align` အရ round လုပ်ပြီး၊ disk pool နှင့် generic file operation များက `hio_fsblock` ကိုတိုင် provide လုပ်ကာ၊ POSIX file aux များက `hio_posix` ကိုတိုင် provide လုပ်သည်။
- `src/fs_bulk.rs`: `FsBulkDirDriver` ၏ `getattrlistbulk` batch scan နှင့် volume info read။ Batch buffer ကို base page အရ round up လုပ်သည်။
- `src/fs_ext.rs`: `FsExtDriver` ၏ scatter read/write၊ range lock၊ link နှင့် timestamp များ။
- `src/net_ext.rs`: `NetExtDriver` ၏ socket tuning၊ မစားသုံးဘဲ ကြည့်ရှုခြင်း (peek) နှင့် scatter datagram များ။
- `src/uds_pass.rs`: `SCM_RIGHTS` ဖြင့် handle အများအပြား လွှဲပြောင်းခြင်းနှင့် `MAX_PASS_FD`။
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` ဖင့် မောင့်ဇ်ဇယား snapshot နှင့် ကွာခြားချက်ပေါင်းစည်းမှု (`hio_trait::diff_mount_li` ကို ပြန်လည်အသုံးပြုပြီး ကျန် capacity နှင့် စုစုပေါင်း capacity ပြောင်းလဲမှုများကို remount အဖြစ် မရေတွက်)။ handle slot များကို `hio_slab::GenSlab` ဖင့် ပြန်လည်အသုံးပြုပြီး block size၊ စုစုပေါင်း capacity နှင့် အသုံးပြုနိုင်သော capacity တို့ကို `statfs` မှ တိုက်ရိုက်ရယူသည်။ filter ကို ပထမဆုံး snapshot မတိုင်မီ register လုပ်ထားပြီး snapshot နှင့် `pathconf` တို့ကို disk pool ပေါ်တွင် ဆောင်ရွက်သည်။
- `tests/unit/` တွင် `kqueue.rs`၊ `net.rs`၊ `mount.rs`၊ `watch.rs`၊ `topo.rs`၊ `tune.rs`၊ `signal.rs` နှင့် `tcp.rs` တို့သည် staged commit၊ ready table၊ platform probe၊ signal ack နှင့် delayed release နှင့် handle close တို့၏ target resolution ကို ဖုံးအုပ်ထားသည်။ `tests/net_ready.rs` စသည့် integration test များသည် `tests/` root directory တွင် တည်ရှိသည်။
- `examples/wake_cancel.rs`: cross-thread wake-up၊ auxiliary drain၊ staged submission နှင့် idle reclaim စသည်တို့၏ သရုပ်ပြမှု။

## အသုံးပြုနည်းနှင့် Interface များ

အောက်ပါ အပြည့်အစုံ execute လုပ်နိုင်သော example သည် [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs) နှင့် ကိုက်ညီသည်။

```rust
//! Single macOS event loop ပေါ်တွင် cross-thread wakeup၊ aux drain နှင့် stash submit။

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

  /// Demo တွင် sender က run လုပ်ရန် ခွင့်ပြုချိန်။
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Sender ၏ wakeup နှစ်ကြား gap။
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Demo end လုပ်ရန် short wait limit။
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Producer က wakeup တစ်ခုစီတွင် push လုပ်သော item count။
  const ITEM_CNT: usize = 3;

  /// Loop က wait အရှေ့နောက်တွင် drain လုပ်သော aux source။
  struct DrainHook {
    /// Producer က push ထားပြီး loop က release မလုပ်သေးသော item count။
    pending: Arc<AtomicUsize>,
    /// ယခု hook သည် loop lifecycle အတွင်း release လုပ်သော item count။
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Demo ကို run လုပ်ရန်။
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS တွင် thread id ကို pin မလုပ်နိုင်သဖြင့် placement တွင် selected core ၏ QoS class ကို request လုပ်ပြီး၊
    // ၎င်းအနားတွင် Mach cache affinity hint ကို add လုပ်သည်။
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Loop သည် weak reference သာ hold လုပ်ပြီး၊ source ကိုယ်တိုင် ၎င်း lifecycle ကို manage လုပ်သည်။
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Regular OS thread များက loop ကို hold မလုပ်သဖြင့် wakeup count ကို မြှင့်တင်ပြီး၊
    // aux drain အတွက် work ကို push လုပ်သည်။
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
    // Loop ကို idle state သို့ reset မတိုင်မီ သီတင်း wakeup များသည် next round ကို kernel event မပါသော
    // non-blocking scan ဖြစ်စေပြီး၊ sender က genuine wakeup event reap ဖြစ်သည်အထိ continuous wakeup လုပ်သည်။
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

    // Base build တွင် kernel change မဟုတ်သည့် stash မည်သို့မျှ မရှိသဖြင့် flush တွင် မည်သည့်အရာကို submit မလုပ်ပါ။
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Bounded wait သည် completion မရှိချေလည်း timer expiry နောက်တွင် return လုပ်သည်။
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclaim သည် already drained burst မှ ထွက်လာသော buffer များကို release လုပ်သည်။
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

### အခြေခံ Driver နှင့် Cross-thread Wake-up

- `MacPlatform` သည် `Platform` ကို implement လုပ်ပြီး၊ `probe_topo` က `MacTopo` ကို return၊ `new_driver` က current thread နှင့် bind ထားသော `Rc<MacDriver>` နှင့် cross-thread pass လုပ်နိုင်သော `MacWake` ကို create လုပ်သည်။ Current thread ကို `QOS_CLASS_USER_INTERACTIVE` သတ်မှတ်ရန် best effort လုပ်သည်။ `MacDriver::new` သည် equivalent မှာသုံးနိုင်သည်။ `new_with_tick` ကိုတိုင် wait tick ကို direct accept လုပ်သည်။
- `MacDriver` သည် `IoDriver` ကို implement လုပ်ပြီး၊ `flush_submit`၊ `submit_wait`၊ `reclaim_idle` နှင့် `local_wake` ကို offer လုပ်သည်။ `submit_wait(None)` သည် completion၊ wakeup သို့မဟုတ် signal တွင် wait လုပ်ပြီး၊ `Some(d)` ကိုတိုင် wait duration ကို limit လုပ်သည်။ Tick install လုပ်ပြီးနောက် non-zero wait ကို ထို tick သို့ round up လုပ်ပြီး၊ tick မinstall လုပ်ပါက သို့မဟုတ် zero wait ဖြစ်ပါက original duration ကို retain လုပ်သည်။ `i32::MAX` second ထက်ကြာသော timeout ကို truncate လုပ်သည်။
- `MacDriver` တွင် `cfg`၊ `timer_tick_ns`၊ `kq_fd`၊ `wake_event_cnt`၊ `pending_change_cnt` နှင့် `register_aux_drain` သည်။ `net` enable လုပ်ပြီးနောက် `ready_live_cnt`၊ `ready_seg_cnt` ကို offer လုပ်ပြီး၊ `fs` enable လုပ်ပြီးနောက် `fs_pool_started` နှင့် `fs_pool` ကို offer လုပ်သည်။
- `AuxDrain::drain` သည် ယခုအကြိမ်တွင် လုပ်ဆောင်ပြီးသော entry အရေအတွက်ကို return လုပ်သည်။ `submit_wait` သည် အိပ်မည့်အချိန်မတိုင်မီနှင့် return လုပ်ပြီးနောက် မှတ်ပုံတင်ထားသည့် source များကို တစ်ကြိမ်စီ drain လုပ်သောကြောင့် core thread မှ ထည့်သွင်းသည့် entry များအတွက် timer ကို စောင့်ရန် မလိုအပ်ပဲ အခြား thread များမှ ထည့်သွင်းသည့် entry များသည် wake-up နှင့်အတူ ရောက်ရှိလာသည်။
- `MacWake` သည် `RemoteWake` ကို implement လုပ်ပြီး `wake` ကို မည်သည့် thread မှမဆို ခေါ်ယူနိုင်သည်။ handle ပိတ်သွားပြီးနောက် ခေါ်ယူမှုများသည် no-op ဖြစ်သွားသည်။ target loop အလုပ်လုပ်နေစဉ် shared flag ကိုသာ သတ်မှတ်ပြီး target idle အခြေအနေတွင်ရှိမှသာ `EVFILT_USER` ကို trigger လုပ်သည်။

### Topology စစ်ဆေးရှာဖွေမှုနှင့် Clock

- `MacTopo` သည် `Topology` ကို implement လုပ်ပြီး `hw.nperflevels` နှင့် `hw.perflevel{level}.logicalcpu`၊ `hw.perflevel{level}.physicalcpu` တို့ကို ဖတ်ရှုပြီး level သုညကို performance core အဖြစ်လည်းကောင်း၊ ကျန်အရာများကို efficiency core အဖြစ်လည်းကောင်း မှတ်သားသည်။ ယခု tree မရှိပါက `hw.logicalcpu`၊ `hw.ncpu` နှင့် `hw.physicalcpu` သို့ fallback လုပ်သည်။
- `pin_current` သည် core အမျိုးအစားအလိုက် `QOS_CLASS_USER_INTERACTIVE` သို့မဟုတ် `QOS_CLASS_UTILITY` ကို သတ်မှတ်ပြီး `thread_affinity_policy` ဖြင့် cache affinity tag ကို ရေးသားသည်။ `pin_verify` သည် affinity policy ကို ပြန်လည်ဖတ်ရှုပြီး kernel က query ကို မပံ့ပိုးပါက လက်ရှိ thread ၏ QoS hint ကို အစားထိုးအသုံးပြုသည်။
- `probe_page_byte` ကိုတိုင် `hw.pagesize` ကို prioritize read လုပ်ပြီး၊ fail ဖြစ်ပါက `hio_buf::page_byte()` သို့ fallback၊ ထပ်မံ fail ဖြစ်ပါက 4 KiB သို့ fallback လုပ်သည်။ `probe_low_power` ကိုတိုင် `HIO_LOW_POWER` သာ read လုပ်ပြီး၊ မရှိပါက သို့မဟုတ် `0` ဖြစ်ပါက `false` ဖြစ်ကာ၊ probe fail ကိုကြောင့် busy polling ကို မတကယ် open လုပ်ပါ။
- `profile_env` သည် base page၊ low power နှင့် preset ကို `ProfileEnv` အဖြစ် compose လုပ်သည်။ macOS တွင် NUMA နှင့် cgroup မရှိသဖြင့် နှစ်ခုလုံးကို disabled ထားသည်။
- `background_worker_init` ကိုတိုင် `hio_exec::BlockingCfg::with_worker_init` သို့ direct pass လုပ်နိုင်သည်။ `MacDriver` create လုပ်သည့်အခါ identical primitive ဖြင့် current thread ကို interactive class သတ်မှတ်သည်။ နှစ်ခုလုံးက `pthread_set_qos_class_np` ဖြင့် current thread ကို set လုပ်ပြီး၊ fail ဖြစ်ပါက inherited class သာ retain လုပ်သည်။
- `MacClock` သည် `Clock` ကို implement လုပ်ပြီး `now_ns` နှင့် `mono_now_ns` နှစ်ခုလုံးက `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` ကို ဖတ်ရှုသည်။ ဤ clock ကို commpage မှ ပံ့ပိုးပေးသောကြောင့် sample ယူသည့်အခါ system call ထဲ ဝင်ရောက်ရန် မလိုအပ်ပဲ process သက်တမ်းတလျှောက် monotonic အနေဖြင့် တည်ငြိမ်သည်။
- `platform` module သည် macOS build များတွင်သာ ရှိပြီး `IS_NATIVE` သည် အမြဲတမ်း true ဖြစ်သည်။

### Hardware အလိုက် adaptive tier များ

- Page size ကို `hw.pagesize` ကိုသုံး၍ သတ်မှတ်ပြီး၊ `io_align` ကို `max(4 KiB, page_byte)` အဖြစ် take လုပ်သည်။ Apple Silicon ၏ 16 KiB page သည် direct I/O buffer နှင့် preallocate range နှစ်ခုလုံးကို constrain လုပ်သည်။
- Event loop သည် caller ၏ exact wait ကို default retain လုပ်သည်။ `new_with_tick` ဖြင့် non-zero tick ပေးပါက bounded timeout ကို ထို tick သို့ round up လုပ်ပြီး၊ zero timeout ကိုတိုင် non-blocking scan တစ်ခုသာ ပြုလုပ်သည်။
- P/E core များကို `hw.perflevel*` ဖြင့် determine လုပ်ပြီး၊ မရှိပါက performance core အားလုံးသို့ fallback လုပ်သည်။ Event loop သည် interactive class ကို take လုပ်ပြီး၊ blocking thread များက utility class ကို install လုပ်နိုင်သည်။ Set လုပ်ခြင်းသည် runtime တွင် safely fail နိုင်သည်။ Already core-pinned thread များက ၎င်း core class ကို retain လုပ်သည်။
- Low power ကို starter က `HIO_LOW_POWER` ဖြင့် declare လုပ်သည် (non-empty နှင့် `0` မဟုတ်လျှင် enable)။ Set လုပ်ပြီးနောက် runtime သည် `Interrupt` ကို force လုပ်ပြီး NAPI ကို off လုပ်ကာ၊ macOS backend ကိုယ်တိုင် battery state ကို မ estimate လုပ်ပါ။

### ယေဘုယျ Socket နှင့် Buffer များ

`net` feature ကို ဖွင့်ရန် လိုအပ်သည်။

- `UnboundSock` သည် loop တစ်ခုခု၏ ပိုင်ဆိုင်မှုအောက်သို့ မရောက်ရသေးသော descriptor ကို encapsulate လုပ်ပြီး `AsRawFd` နှင့် `AsFd` ကို implement လုပ်သည်။ `domain` နှင့် `sock_type` ဖြင့် protocol family နှင့် အမျိုးအစားကို ကြည့်ရှုနိုင်ပြီး core များအကြား value အနေဖြင့် လွှဲပြောင်းနိုင်သည်။
- `MacSock` သည် loop မှ လက်ခံယူထားပြီးသော socket ဖြစ်ပြီး `raw_fd`၊ `domain`၊ `sock_type` နှင့် `AsRawFd` ကို ပံ့ပိုးပေးသည်။ ဤအမျိုးအစားကို thread များအကြား လွှဲပြောင်း၍ မရပဲ destructor လုပ်ဆောင်သည့်အခါ readiness slot ကို ပြန်လည်ပေးအပ်သည်။
- `MacBufPool` နှင့် `MacManagedBuf` တို့သည် `hio_buf::ManagedBufPool` နှင့် `ManagedBuf` တို့၏ type alias များဖြစ်ပြီး backend အခြားများနှင့် implementation တစ်ခုတည်းကို မျှဝေသည်။ Pool မှ `buf_cap`၊ `buf_len`၊ `live_buf_cnt`၊ `total_arena_cnt` နှင့် `mapped_byte_cnt` တို့ကို ပေးသည်။ Buffer မှ `len`၊ `cap`၊ `is_empty`၊ `class`၊ `as_slice` တို့ကို ပေးပြီး `Deref<[u8]>`၊ `AsRef<[u8]>`၊ `IoBuf`၊ `IoBufMut` နှင့် `SetLen` တို့ကို implement ပြုလုပ်ထားသည်။
- `MacDriver` သည် `NetDriver` ကို implement ပြုလုပ်ပြီး `sock_open`၊ `sock_adopt`၊ `sock_from_std_tcp`၊ `sock_from_std_udp`၊ `buf_pool_new`၊ `sock_close` နှင့် default `sock_drop` တို့ကို ပေးသည်။ ဖန်တီးသော descriptor များအားလုံးကို non-blocking၊ `FD_CLOEXEC` နှင့် `SO_NOSIGPIPE` အဖြစ် တစ်သမတ်တည်း သတ်မှတ်ပြီး `SockCfg` အရ address reuse၊ `TCP_NODELAY`၊ send/receive buffer နှင့် `IPV6_V6ONLY` တို့ကို အသုံးချပေးသည်။ ထို့အပြင် `suspend_sock` နှင့် `resume_sock` တို့လည်း ရှိသည်။ Idle park သောအခါ main loop မှ filter ကိုသာ ဖယ်ရှားပြီး handle နှင့် ready slot တို့ကို ထိန်းသိမ်းထားသည်။ Unpark သောအခါ နေရာတည်းတွင် ပြန်တပ်ဆင်ပြီး re-adopt မပြုလုပ်ပါ၊ ready state ကို allocate မပြုလုပ်ပါ။
- Address encoding လုပ်သည့်အခါ `sin_len` သို့မဟုတ် `sin6_len` ကို ရေးသားပြီး decoding လုပ်သည့်အခါ address family နှင့် သက်ဆိုင်ရာ variant ကို လုံလောက်စွာ လွှမ်းခြုံနိုင်သည့် length ရှိမရှိကို ဦးစွာစစ်ဆေးပြီးမှ field များကို ဖတ်ရှုသည်။

### TCP Transport နှင့် File ပေးပို့မှု

- `tcp` feature ကို ဖွင့်ပြီးနောက် `MacDriver` သည် `TcpDriver` ကို implement လုပ်သည်: `tcp_bind`၊ `tcp_listen`၊ `tcp_local_addr`၊ `tcp_peer_addr`၊ `tcp_set_nodelay`၊ `tcp_accept_unbound`၊ `tcp_connect`၊ `tcp_connect_with`၊ `tcp_recv`၊ `tcp_recv_managed`၊ `tcp_recv_vec`၊ `tcp_send`၊ `tcp_send_zc`၊ `tcp_send_vec` နှင့် `tcp_shutdown`။
- `tcp_connect_with` သည် `connectx` ကို ခေါ်ဆို၍ ပထမ packet ကို SYN နှင့်အတူ ပို့ဆောင်သည်။ Kernel က ပယ်ချလျှင် ဤ error ကို တိုက်ရိုက် ပြန်ပို့ပြီး normal `connect` retry မှတစ်ဆင့် ပြန်လည်စမ်းသပ်ကာ မူလအကြောင်းရင်းကို မဖုံးကွယ်ပေ။ Async connection ပြီးဆုံးသောအခါ `SO_ERROR` ဖြင့် success နှင့် rejection ကို ခွဲခြားသည်။
- Vectored ပေးပို့/လက်ခံရရှိမှုတွင် `readv` နှင့် `writev` ကို အသုံးပြုသည်။ `iovec` 16 ခုအထိ stack ပေါ်တွင် ထားရှိပြီး ကျော်လွန်ပါက heap သို့ ရွှေ့ပြောင်းကာ `IOV_MAX` ဖြင့် ကန့်သတ်ထားသည်။ `tcp_send_zc` တွင် Darwin ပေါ်ရှိ zero-copy path မရှိသောကြောင့် `tcp_send` နှင့် အတူတူဖြစ်သည်။
- `tcp_recv_managed` သည် readiness event နှင့်အတူပါလာသည့် byte hint ကို ဖတ်ရှုပြီး လိုအပ်ပါက `FIONREAD` နှင့် `MSG_PEEK` တစ်ကြိမ်ဖြင့် ပြန်လည်စစ်ဆေးကာ hint အတိုင်း အသေးဆုံးအရွယ်အစား pool block ကို ချေးယူသည်။ Hint တွင် data မရှိပါက pool block ကို ပြန်လည်ပေးအပ်ပြီး ထပ်မံအိပ်စက်သည်။
- `fs` နှင့် `tcp` နှစ်ခုစလုံးကို တစ်ပြိုင်နက်ဖွင့်ထားသောအခါ `MacDriver::send_file_fd` သည် raw descriptor entry ကို ထိန်းသိမ်းထားပြီး အတွင်းပိုင်းတွင် shared skeleton `send_file_range` သို့ forward ပြုလုပ်သည်။ `SendFileDriver::send_file_raw` သည် file handle ကို descriptor အဖြစ် resolve ပြီးနောက် အလားတူ entry ကို အသုံးပြုသည်။ Validation၊ writable bit backoff နှင့် error classification တို့ကို hio_reactor တွင် ဆောင်ရွက်ပြီး ဤ crate တွင် `sendfile` ကို တစ်ကြိမ်သာ ဆောင်ရွက်သည်။ ကျန်ရှိသော quantity တစ်ခုလုံးကို တစ်ကြိမ်တည်း ပို့ဆောင်သည် (`SendFileHost::TRANSFER_MAX` သည် `u64::MAX` ဖြစ်သည်)၊ Darwin တွင် `EAGAIN` သို့မဟုတ် signal interruption ဖြစ်ပေါ်သောအခါလည်း ရေးသွင်းပြီးသား byte count ကို ပြန်ရေးပေးပြီး ဤ count ကို ယခုအဆင့်၏ progress amount အဖြစ် skeleton သို့ ပေးပို့သည်။
- Zero length ကို clamp မတိုင်မီ `Ok(0)` ပြန်ပေးသည်။ `sendfile` သည် ယင်းကို file end သို့ ပို့ဆောင်ခြင်းအဖြစ် အဓိပ္ပာယ်ဖွင့်ဆိုမည်။ Length သည် သုညထက်ကြီးသောအခါ offset သည် `off_t` upper limit ကို ကျော်လွန်လျှင် `InvalidInput` ပြန်ပေးသည်။ Interval ကို `off_t::MAX` တွင် truncate ပြုလုပ်ပြီး negative offset အဖြစ် wrap around မဖြစ်ပေ။ wait တစ်ခုပြီးသောက်တိုင်း target descriptor ကို ပြန် resolve ပြီး ပိတ်ပြီးသား handle များကို kernel ခေါ်ဆိုမှုမတိုင်မီ `EBADF` ပြန်ပေးသည်။

### UDP Batch Processing နှင့် ECN

`udp` feature ကို ဖွင့်ရန် လိုအပ်သည်။

- `MacDriver` သည် `UdpDriver` ကို implement ပြုလုပ်ပြီး synchronous configuration (`udp_bind`၊ `udp_connect`၊ `udp_local_addr`၊ `set_gro`၊ `gso_max_seg`၊ `set_tos_ecn`၊ `set_ttl`၊ `dont_frag_ok`)၊ asynchronous single-packet နှင့် batch send/receive (`udp_recv_from`၊ `udp_recv_connected`၊ `udp_send_to`၊ `udp_recv_batch`၊ `udp_send_batch`၊ `udp_send_gso`) နှင့် non-blocking fast path (`try_recv_from`၊ `try_recv_connected`၊ `try_send_to`၊ `try_recv_batch`၊ `try_send_batch`၊ `try_send_gso`) တို့ပါဝင်သည်။
- တစ် batch ၏ upper limit ကို batch capacity က ဆုံးဖြတ်သည်။ `recvmsg_x` နှင့် `sendmsg_x` တို့သည် `dlsym(RTLD_DEFAULT, ...)` မှတစ်ဆင့် သက်ဆိုင်ရာ loop thread တွင် ပထမဆုံးအကြိမ် အသုံးပြုသောအခါ တစ်ကြိမ်သာ resolve ပြုလုပ်ကာ thread-local unit တွင် cache ထားသဖြင့် batch entry များသည် atomic value ကို မဖတ်ရှုပေ။ Symbol မတွေ့ရှိခြင်း သို့မဟုတ် `ENOSYS`၊ `ENOTSUP`၊ `EOPNOTSUPP` ပြန်ပေးခြင်းတို့တွင် packet တစ်ခုစီအလိုက် `recvmsg` နှင့် `sendmsg` သို့ ပြန်ဆုတ်သည်။ Debug build တွင် `HIO_MAC_UDP_NO_MSG_X` ကို သတ်မှတ်ခြင်းဖြင့် fallback path ကို အတင်းအသုံးပြုနိုင်ပြီး variable နှင့် symbol တို့ကို loop thread အလိုက် တစ်ကြိမ်ဖတ်ရှုသည်။
- `udp_send_connected` နှင့် `try_send_connected` တို့သည် connected socket များပေါ်တွင် destination address ကို ဖယ်ရှားထားသဖြင့် XNU က explicit address ကို `EISCONN` ဖြင့် ပယ်ချခြင်းမှ ကာကွယ်ပေးသည်။ `udp_recv_connected` နှင့် `try_recv_connected` တို့သည် source address ကို ဖယ်ရှားပြီး byte count ကိုသာ ပြန်ပေးသဖြင့် kernel ၏ connected semantics နှင့် ကိုက်ညီသည်။
- `MsghdrX` ကို XNU ၏ `struct msghdr_x` အတိုင်း declare လုပ်ထားပြီး compile-time assertion များက public `msghdr` ၏ field offset တစ်ခုချင်းစီနှင့် စုစုပေါင်း size၊ alignment တို့ကို ယင်း structure ပေါ်တွင် တိကျစွာ ချိန်ညှိထားသည်။
- လက်ခံဘက်တွင် `IP_RECVTOS` သို့မဟုတ် `IPV6_RECVTCLASS` မှတဆင့် packet တစ်ခုချင်းစီ၏ traffic class ကို ဖတ်ရှုပြီး bit နိမ့်နှစ်ခုကို ECN codepoint အဖြစ် ယူဆသည်။ `set_tos_ecn` သည် `IP_TOS` နှင့် `IPV6_TCLASS` သို့ အသီးသီး ရေးသားသည်။
- Connected socket ၏ batch ပေးပို့မှုတွင် `getpeername` ဖြင့် peer ကို ဦးစွာဖတ်ရှုပြီး packet တစ်ခုချင်းစီနှင့် နှိုင်းယှဉ်စစ်ဆေးကာ မကိုက်ညီပါက `EISCONN` ကို အစီရင်ခံပေးသည်။ ဤသို့လုပ်ခြင်းဖြင့် `sendmsg_x` က connected fast path တွင် destination address ကို တိတ်တဆိတ် လျစ်လျူရှုသွားခြင်းကို ကာကွယ်ပေးသည်။
- `set_gro` သည် request ကို လက်ခံသော်လည်း merging ကို မလုပ်ဆောင်ပဲ `gso_max_seg` က 1 ကို return လုပ်သည်။ `udp_send_gso` သည် segment တစ်ခုချင်းစီကို သီးခြား datagram အဖြစ် batch ခေါ်ယူမှုသို့ ပေးပို့သည်။

### Unix Domain Socket များ

`uds` feature ကို ဖွင့်ရန် လိုအပ်သည်။

- `MacDriver` သည် `UdsDriver` ကို implement လုပ်ပြီး `uds_bind`၊ `uds_listen`၊ `uds_accept_unbound`၊ `uds_connect`၊ `uds_recv`၊ `uds_send` နှင့် `uds_shutdown` ကို ပံ့ပိုးပေးသည်။
- Path သည် အလွတ်မဟုတ်သော filesystem path ဖြစ်ရမည်။ ပထမဆုံး byte သည် NUL ဖြစ်သော abstract name များကို ငြင်းဆန်ပြီး path အတွင်းရှိ NUL များနှင့် အဆုံးသတ် NUL အပါအဝင် path ကို `sun_path` အတွင်း မထည့်နိုင်သော length များကလည်း error ဖြစ်စေသည်။ Encoding လုပ်သည့်အခါ `sun_len` ကို ရေးသားပြီး length တွင် address family၊ path နှင့် အဆုံးသတ် NUL ပါဝင်သည်။
- `uds_bind` သည် `EADDRINUSE` ကို ကြုံတွေ့ပါက datagram probe ဖြင့် ယင်း path သို့ ဦးစွာ ချိတ်ဆက်ကြည့်သည်။ Socket file အဖြစ်ဆက်လက်တည်ရှိနေပြီး `ECONNREFUSED` return လုပ်သည့် ခါစ သွားသော entry များကိုသာ ဖျက်ပစ်ပြီး ပြန်လည်ကြိုးစားသည်။ လက်ရှိအလုပ်လုပ်နေသော listener၊ regular file၊ directory နှင့် symbolic link များကို မူလအတိုင်း ထားရှိသည်။

### Handle များ၏ delayed release

- Directory watch နှင့် mount watch handle များသည် loop state ကို borrow လုပ်ထားစဉ် destructor ခေါ်ဆိုသောအခါ slot နှင့် descriptor တို့ကို thread-local `hio_slab::DeferQueue` deferred queue သို့ ပေးပို့ပြီး နောက်တစ်ကြိမ် `submit_wait` တွင် ပိတ်ပစ်သည်။ Descriptor ကို `EV_DELETE` ပြီးဆုံးသည်အထိ ဖွင့်ထားဆဲထားသဖြင့် တစ်ခုတည်းသော descriptor symbol ကို ပြန်အသုံးပြုသည့် new watch ကို delete မိခြင်းမှ ကာကွယ်ပေးသည်။
- `MacSignal` သည် loop state ကို borrow လုပ်ထားစဉ် destructor ခေါ်ဆိုသောအခါ slot နှင့် generation mark တို့ကို thread-local deferred queue သို့ push ပြုလုပ်ပြီး နောက်တစ်ကြိမ် `submit_wait` တွင် slot release၊ `EV_DELETE` နှင့် process-level arm count decrement တို့ကို ပြီးဆုံးစေသည်။ Loop ပိတ်သောအခါ ယခု loop တွင် ကျန်ရှိနေသော queue item များကို တိုက်ရိုက်ပစ်ချသည်။ အကြောင်းမှာ shutdown ပြုလုပ်ချိန်တွင် unified release ပြုလုပ်ပြီးဖြစ်သောကြောင့် ဖြစ်သည်။
- Socket release queue ကို empty ဖြစ်ပါက weak reference downgrade နှင့် owner compare ကို skip လုပ်ပြီး၊ idle round တွင် ယင်း overhead ကို ပြုမလုပ်တော့ပါ။
- `MacDirWatch` သည် directory-level dirty event များကိုသာ ဖြစ်ပေါ်စေသည် (`name` သည် ကွယ်လွတ်ပြီး၊ heap allocation သုည)၊ ခေါ်ဆိုသည့်ဘက်က `FsBulkDirDriver` နှင့်ပေါင်းစပ်၍ ပြန်လည် scan လုပ်သည်။ XNU ၏ `EVFILT_VNODE` ကို child file name များ မပေးပါ၊ ထို့ကြောင့် handle သည် path ကို မသိမ်းဆည်းဘဲ snapshot state ကိုလည်း မပါဝင်။ `RENAME` သာ subscribe လုပ်ရာတွင် directory ၏ `NOTE_WRITE` ကိုလည်း တစ်ပြိုင်နက် subscribe လုပ်သည်၊ directory ထဲက entry များ rename ဖြစ်သည်နှင့် empty name `RenameTo` rescan hint တစ်ခု ထွက်လာသည်။
- Mount table ၏ `getfsstat` နှင့် mount point တစ်ခုချင်းစီ၏ `pathconf` ကို `MacDriver::fs_pool` ထဲ တိုက်ရိုက်ပေးပို့သည်၊ network mount သို့မဟုတ် sleep ဆဲ external volume ပေါ်က blocking call များက event loop thread ကို မတားဆီးပါ။
- Mount watching မှာ `mount_watch_open` ထဲမှာ `EVFILT_FS` ကို အရင် register လုပ်သည်၊ ပထမဆုံး `mount_watch_next` သည် baseline သာ ထောင်သည်၊ နောက်ပိုင်း လှည့်သွန်းတိုင်း `dirty` ကို အရင် clear လုပ်၊ ပြီးရင် နောက် snapshot အသစ်ယူ၍ diff merge လုပ်၊ ပြောင်းလဲမှုမရှိမှ suspend လုပ်၊ snapshot ကာလထဲမှာ ရောက်လာသည့် notification များက ကြိုတင် နောက်အပတ်ကို တိုက်ရိုက် နိုးလှုပ်စေပြီး မတားဆီးမိပါ။ တစ်ခုတည်း handle ပေါ်က concurrent wait များကို snapshot commit order အတိုင်း နံပါတ်ပေးသည်၊ update ခဲ့သော snapshot ထက် နောက်ကျသော ပါး snapshot များကို throw away လုပ်ပြီး baseline မပြန်သွားပါ။
- Directory waiting ကို wait token တစ်ခုချင်းစီနဲ့ waker ကို register လုပ်သည်၊ ပထမဆုံး wait က inline၊ race ဖြစ်မှသာ `GenSlab<Waker>` ကို lazy use လုပ်သည်၊ cancel လုပ်သည့်အခါ ကိုယ့် register တစ်ခုတည်းကိုသာ remove လုပ်သည်၊ event ကို နေထိုင်သော waiters အားလုံး နိုးလှုပ်စေသည်၊ `pending` သည် နောက်ဆုံး တစ်ဦးတည်းမှယူသည်၊ mount wait slot များကို waiter တစ်ခုချင်းနဲ့ `WaitSet` register လုပ်သည်၊ concurrent wait နှင့် cancel များက ကိုယ့် register တစ်ခုတည်းကိုသာ remove လုပ်သည်။
- `dir_watch_close` နှင့် `mount_watch_close` တို့က handle ownership ကို check လုပ်သည်၊ `MacDriver` ကြား call များက `InvalidInput` ပြန်သည်၊ သုံးပြီးသော handle များကိုလည်း ownership loop က destruction တစ်ခုသောအခါ release လုပ်သည်။

### File Operation များနှင့် Disk Pool

`fs` သို့မဟုတ် `watch` feature ကို enable လုပ်ရသည်၊ `watch` ၏ directory နှင့် mount table scan များက disk pool တစ်ခုတည်းကို reuse လုပ်သည်။

- `MacFile` သည် `raw_fd`၊ `AsRawFd` နှင့် `Debug` ကို ပံ့ပိုးပေးသည်။ Descriptor ကို `Rc<OwnedFd>` အဖြစ် သိမ်းဆည်းထားပြီး in-flight operation များက မိမိတို့ကိုယ်ပိုင် clone များကို ကိုင်ထားသောကြောင့် future ကို cancel လုပ်ပြီး handle ကို စွန့်ပစ်ပြီးနောက်တွင်ပင် နောက်ဆုံး ပိုင်ဆိုင်သူမှ ပိတ်ပစ်သည်။
- `hio_fsblock::FsPool` ကို `MacDriver::fs_pool` ဖင့် on-demand start လုပ်သည်။ `submit` သည် `FsFuture` ကို return၊ `submit_batch` သည် input order အရ sort လုပ်ထားသော `Vec<FsFuture<R>>` ကို return၊ output များလုံးက `(FsOutcome, R)` ဖြစ်သည်။ `live_slot_cnt`၊ `in_flight_cnt`၊ `skipped_cancel_cnt` နှင့် `worker_qos` ကို observe အတွက် သုံးသည်။
- `FsOp` သည် `nop`၊ `callback` နှင့် descriptor နှင့် buffer များ ဆက်လက်တည်ရှိနေမည်ကို ခေါ်ယူသူမှ အာမခံရမည့် unsafe constructor `read_at`၊ `write_at` တို့ကို ပံ့ပိုးပေးသည်။ Future ကို အစောပိုင်း စွန့်ပစ်ပါက ring slot cancellation flag အတိုင်း short-circuit လုပ်ပြီး စွန့်လွှတ်ခံထားရသော payload ကို slot အနားတွင် ခေတ္တထားရှိကာ core thread မှ completion event များကို drain လုပ်သည့်အခါ release လုပ်ပေးသည်။
- Core thread နှင့် worker thread အကြားတွင် 256-slot single-producer single-consumer ring နှစ်ခု ရှိပြီး index နှစ်ခုစလုံးသည် 128-byte cache line တစ်ခုစီကို သီးခြားယူထားသည်။ Worker thread အိပ်စက်ခြင်းသို့ မဝင်မီနှင့် core thread doorbell signal မပေးမီ `SeqCst` fence ကို လုပ်ဆောင်ပေးခြင်းဖြင့် ARM64 ပေါ်တွင် store နှင့် load reordering ကြောင့် wake-up ပျောက်ဆုံးခြင်းကို တားဆီးသည်။ Worker thread သည် operation panic ကို capture လုပ်ပြီး error completion ကို ထုတ်ပြန်သောကြောင့် ring slot များ အမြဲတမ်း ပျောက်ဆုံးသွားခြင်းကို ကာကွယ်ပေးသည်။
- `MacDriver` သည် `FsDriver` ကို implement လုပ်ပြီး၊ `file_open`၊ `file_read_at`၊ `file_write_at`၊ `file_sync`၊ `file_set_len`၊ `file_alloc`၊ `file_advise`၊ `file_stat`၊ `file_close`၊ default `file_drop`၊ `fs_stat`၊ `fs_mkdir`၊ `fs_mkdir_all`၊ `fs_unlink`၊ `fs_rmdir`၊ `fs_rename`၊ `fs_sync_dir`၊ `fs_read_dir` ကို provide လုပ်သည်။
- Darwin တွင် `O_DIRECT` မရှိသဖြင့်၊ `Cap::direct_io` သည် true ဖြစ်ပြီး၊ open တွင် `F_NOCACHE` ကိုသုံး၍ ထို descriptor ၏ unified buffer cache ကို off လုပ်သည်။ ထို hint ကို reject လုပ်ပါက open fail ဖြစ်သည်။ `no_cache` သည် best effort ဖင့် cache ကို off လုပ်သည်။ Regular read/write များကို `pread` နှင့် `pwrite` ဖင့် worker thread များသို့ hand off လုပ်ပြီး၊ single length သည် `i32::MAX` ထက် မကျော်လွမ်းပါ။ `O_APPEND` flag ပါသော handle များက `write` ကိုသုံးပြီး၊ XNU သည် `pwrite` တွင် append semantics ကို drop လုပ်သောကြောင့် ဖြစ်သည်။
- `file_sync` ၏ `SyncMode::Data` နှင့် `SyncMode::Barrier` သည် `F_BARRIERFSYNC` ကို အသုံးပြုပြီး `SyncMode::Full` သည် `F_FULLFSYNC` ကို အသုံးပြုသည်။ Volume က သက်ဆိုင်ရာ command ကို မပံ့ပိုးပါက `fsync` သို့ fallback လုပ်သည်။ `fs_sync_dir` သည် directory ကို `O_DIRECTORY` ဖြင့် ဖွင့်ပြီးနောက် `F_FULLFSYNC` ကို လုပ်ဆောင်သည်။
- `file_alloc` သည် initial `[off, off + len)` ကို `io_align` အရ outward round လုပ်ပြီး၊ `F_PREALLOCATE` နှင့် `F_PEOFPOSMODE` ဖင့် target end သို့ reserve လုပ်ကာ၊ initial contiguous ဖစ်ရန် require လုပ်ပြီး၊ fail ဖစ်ပါက contiguity ကို drop လုပ်ပြီး retry လုပ်သည်။ Round up လုပ်သည့်အခါ `i64::MAX` ကို ကျော်လွန်ပါက original range ကို retain လုပ်ပြီး range check ကိုသုံး၍ determine လုပ်သည်။ Original ဟောင်းကျော်လွန်သော request များက invalid input ကို return လုပ်ပြီး၊ wraparound မဖြစ်ပါ။
- `F_NOCACHE` ဖင့် open လုပ်သော descriptor များသည် unified cache ကို မတိုင်သဖြင့်၊ read/write buffer နှင့် file range များကို `io_align` boundary တွင် place လုပ်သင့်သည်။ Buffer ဘက်ကို `hio_buf::AlignedBuf` ဖင့် guarantee လုပ်ပြီး၊ `file_advise` သည် `F_RDAHEAD` ကိုသုံး၍ sequential pread ကို switch လုပ်ကာ၊ `Advise::DontNeed` ကိုတိုင် direct return လုပ်သည်။

### macOS မဟုတ်သော Cross-build

Non-macOS target များတွင် driver၊ network နှင့် file module များကို compile မလုပ်သလို၊ `platform` module လည်း မရှိဘဲ၊ crate သည် empty root module သာ retain လုပ်သည်။ Upper-level workspace သည် Linux၊ Windows စသည့် environment များတွင် cross-platform compile နှင့် check ကို ပြီးအောင် လုပ်နိုင်သည်။
