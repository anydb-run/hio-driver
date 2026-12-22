# hio_mac

ម៉ូឌុលខាងក្រោម macOS សម្រាប់ runtime hio ដែលអនុវត្តផ្ទាល់លើវេទិកា `kevent64` នៃ `kqueue` ដោយផ្តល់ការគ្រប់គ្រង topology និង quality of service, ការភ្ញាក់ឡើងឆ្លង thread, cache ភាពរួចរាល់សូកែត, TCP, UDP, សូកែត domain Unix និង file pool ដែលចាប់ផ្តើមតាមទំនិញ។

macOS មិនមាន `eventfd` ទេ ហើយមិនអាចបញ្ជូនសូកែតប្រកពពេលជាដឺហ្វូលនោះទេ។ `hio_mac` ប្រើកាដាហ្វេមួយនៃ `kqueue` ដើម្បីយក loop; ការបញ្ជូន, ការប្រមូល និងការភ្ញាក់ឡើងទាំងអស់ ត្រូវបានផ្តុំទៅក្នុងផ្លូវតែមួយ; ផាយឺលធម្មតាមិនអាចដំណើរការដោយ `kqueue` បានទេ ដូច្នេះបញ្ជូនទៅ thread នៃ file pool ដែលចាប់ផ្តើមតាមទំនិញ។

## លក្ខណៈសំខាន់ៗ

- រង្វិលជុំព្រឹត្តិការណ៍ descriptor តែមួយ៖ ការដាក់ស្នើ ការប្រមូល និងការដាស់ ប្រើ `kqueue` រួមគ្នា; ការផ្លាស់ប្តូរត្រូវបានដាក់ជាក្រុម 128 ធាតុហើយបញ្ជូនទៅ kernel ព្រមទាំងអានការឆ្លើយតប `EV_ERROR`; ដែនកំណត់សម្រាប់បាច់ព្រឹត្តិការណ៍ក៏ 128 ដែរ។
- ភាពរួចរាល់ edge-triggered: ពេលដើរតែម្តង ទុកជា provision `EVFILT_READ` និង `EVFILT_WRITE` (`EV_CLEAR`) បញ្ជូនជាមួយការចាត់ទុកជាក្រុមនៅ `submit_wait` កម្រិតបន្ទាប់; ពេលដល់ steady-state មិនបញ្ជូនការប្តូរទៀតទេ; handle ម៉ាស៊ីនប្រើ engine រួម `hio_reactor::Sock` តភ្ជាប់ផ្ទាល់នឹង cache `Rc<SockReady>` សម្រាប់ពណ៌តែមួយ ផ្លូវរកាប មិនមាន lock។ បន្ទាប់ពីបញ្ជូនជោគជ័យ ប៉ង `set_registered(true)` តាម prefix ដែលបានប្រើ មិនដោះស្រាយ `udata` ឬគ្រប់គ្រង table ទៀតទេ; overhead នៃ marker សម្រាប់ paired filter មិនពាក់ព័ន្ធនឹងប្រវែងការប្តូរ; prefix ដែលបានប្រើ ត្រូវបានរុញដោយ cursor `change_head` មិនបង្កើតកាដាហ្វេទីខាងក្រោយទៀតទេ។ ពេល prefix ត្រូវបានផ្តាច់ក្នុងជំនាន់ pairing ការចាត់ទុកនោះនៅ pending ហើយដកត្រឹមតែចំនួនដែលបានប្រើ; ការដុតសូកែត ដាក់ marker លើការប្តូររបស់វា និងដក pending ដែលត្រូវគ្នា កាដាហ្វេទីខាងក្រោយ ត្រូវបានរួមបញ្ចូលនៅពេលបញ្ជូនក្រោយ មិនរៀបចំ index ផ្សេងៗសម្រាប់សូកែតមួយម្តងទៀត។
- ការដុតពេលវេលាខ្លះ: ពេល loop ដែលកាដាហ្វេត្រូវបានប្រើប្រាស់ បានបិទ ចំណុចដុតត្រូវបានរៀបជាក្រុមតាម loop របស់វា; រាល់កម្រិត យកតែក្រុមរបស់ loop បច្ចុប្បន្ន ចំណុចដុតរបស់ loop ផ្សេងៗមិនចូលរួមការស្កេនទេ; ក្រុមរបស់ loop ដែលបានបាត់ ត្រូវបានដុតដោយ thread បច្ចុប្បន្នមុនពេល kernel បញ្ចប់។
- ទំព័រមូលដ្ឋាន និង ការសម្របសម្រួលកម្រិតសម័សម័រ៖ ប៊ូហ្វរដក់របស់ `getattrlistbulk` ក្រឡុះឡើងតាម `hio_buf::page_byte()`; ចន្លោះ `F_PREALLOCATE` ក្រឡុះចេញតាម `hio_buf::io_align()` (ទំព័រមូលដ្ឋានមិនតូចជាង 4 KiB) មិនតែងតែយល់ 4 KiB ជាទំហំទំព័ររបស់ Apple Silicon ទៀតទេ។
- ការដាស់ឆ្លង thread៖ `MacWake` កាន់ទង់ភ្ញាក់ដែលចែករំលែក និង `EVFILT_USER` ដែលបានចុះបញ្ជីរួច; ពេលរង្វិលជុំគោលដៅកំពុងដំណើរការ វាគ្រាន់តែផ្លាស់ប្តូរទង់ប៉ុណ្ណោះ ហើយមានតែពេលគោលដៅកំពុងដេក ឬជិតដេកទេ ទើបចូលទៅ kernel ដោយ `NOTE_TRIGGER`។
- ការដាក់ QoS: `MacTopo` ដោះស្រាយ performance core និង efficiency core ពី `hw.perflevel*` ពេលដាក់ កំណត់ QoS class នៃ `pthread` និងបន្ថែម Mach cache affinity hint; ព័ត៌មាន loop យក `QOS_CLASS_USER_INTERACTIVE` blocking worker thread អាចយក `QOS_CLASS_UTILITY` តាម `background_worker_init` ពេល kernel បដិសេធ រក្សាតែ class ដែលបានចូលទាញ; worker class នៃ disk pool ត្រូវបាន probe ដោយ `hio_fsblock` ខ្លួនឯង។
- អាគារក្តារមិនកំណត់៖ `hio_fsblock::FsPool` ចាប់ផ្តើមនៅពេលប្រតិបត្តិកម្មឯកសារដំបូង ខ្សែសង្វាក់ការងាររក្សាទុកលើក្នុងផលិតភាពដោយ `QOS_CLASS_USER_INITIATED` កាត់ការទទួលពន្យារពេលភ្ញាក់ឡើងអតិបរមាពីកំហុសកាលកម្ម; ក្នុងផលិតភាព និង ខ្សែសង្វាក់ការងារទំនាក់ទំនងតាមចង្មៀងផលិតម្នាក់ ចង្មៀងប្រើម្នាក់ ចំនួនពីរដែលសម្របសម្រួល 128 បៃ ចង្មៀងទំហំកំណត់ត្រឹមបណ្តាញរក្សាទុកមួយ (`FsOp` ≤ 48 បៃ, `SubJob` និង `DoneJob` ≤ 64 បៃ) `OpenPath` និង `IovSet` ទទេត្រឡប់ទៅអាគារដើម្បីប្រើម្តងទៀត។
- ការរៀបចំដោយស្រប (synchronous drop)៖ `Drop` របស់ `MacFile` និង `MacSock` ដោះលែងអ្នកពណ៌នា និងការចុះបញ្ជីរួចរាល់នៅខ្សែអ្នកហៅដោយផ្ទាល់តាមរយៈ `file_drop` / `sock_drop` ដោយមិនបង្កើតงาน និងមិនពឹងផ្អែកលើ loop ដំណើរការនោះទេ។
- កម្រិតលក្ខណៈឥតស្ថិត៖ `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` កំណត់ដោយ ព្យាករណ៍ ពន្លៀនមូលដ្ឋានសញ្ញាតាមចាំបាច់។

## ការគ្រប់គ្រងលក្ខណៈពិសេស

- លក្ខណៈទទេដោយកំណត់៖ `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (បើកទៅជាមួយ `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`)៖ `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` ចម្លើងរួមតារាងចង្អៀតស្មៅ
- `tcp`（រួមទាំងបើក `net`、`hio_posix/tcp`、`hio_reactor/tcp`）៖ ការអនុវត្ត `TcpDriver`、ការបង្កើតការតភ្ជាប់ដោយ `connectx`、ការផ្ញើ/ទទួលបែប vector、ការទទួល packet បែបគ្រប់គ្រងតាមការណែនាំពី `kevent64_s::data`
- `idle`（រួមទាំងបើក `tcp`、`hio_posix/idle`、`hio_slab/idle`）៖ `IdlePoll`，ជាឧបករណ៍ poll `kqueue` ឯកជនប្រើតែម្តង សម្រាប់ការតាមដានទំនេរជាបាច់
- `udp`（រួមទាំងបើក `net`、`hio_posix/udp`、`hio_reactor/udp`）៖ ការអនុវត្ត `UdpDriver`、ការផ្ញើ/ទទួលជាបាច់、ការផ្ញើ/ទទួល ECN、ការផ្ទៀងផ្ទាត់គោលដៅរបស់ socket ដែលបានតភ្ជាប់
- `uds`（រួមទាំងបើក `net`、`hio_posix/uds`、`hio_reactor/uds`）៖ `UdsDriver`、`UdsHandlePassDriver`（ការផ្ទេរ handle ច្រើនជាអាតូមិកតាម `SCM_RIGHTS`）
- `fs`（រួមទាំងបើក `hio_fsblock`、`hio_posix/fs`）៖ `MacFile`、`FsOp`/`FsPool` របស់ `hio_fsblock`、សំណុំពេញលេញនៃប្រតិបត្តិការឯកសារ asynchronous និង `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）
- `watch`（រួមទាំងបើក `hio_posix/fs`、`hio_fsblock` និង `hio_slab`）៖ `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/pipe）និង `MountWatchDriver`（`EVFILT_FS` + `getfsstat`）；ការស្កេនថតឯកសារ និងតារាង mount ត្រូវបានអនុវត្តទាំងអស់នៅលើ disk pool
- `shm` (បើកជាមួយ `hio_posix/shm`): `ShmDriver` និង `MacShm` (`shm_open` + `mmap`)
- `proc` (បើកជាមួយ `hio_posix/proc`): `ProcSpawnDriver` (`posix_spawnp` ការស្នងមរតកបញ្ជីអនុញ្ញាត, `Suspend`/`Resume`/`Kill`)
- `tty` (បើកជាមួយ `hio_posix/tty`): `TtyDriver` និង `MacRawGuard`
- `signal` (បើកជាមួយ `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` និង `MacSignal` (`EVFILT_SIGNAL`)

នៅពេលបើក `fs` និង `tcp` ក្នុងពេលតែមួយ `MacDriver` អនុវត្តបន្ថែម `SendFileHost` និង `SendFileDriver` ដោយបញ្ជូនជួរឯកសារទៅកាន់ socket តាមរយៈ Darwin `sendfile`។

## ប្លង់ឯកសារ

- `src/lib.rs`៖ ការរៀបចំ module, ការគ្រប់គ្រងលក្ខណៈពិសេស និងការនាំចេញសាធារណៈនៅ root របស់ crate។
- `src/tune.rs`: ការណែនាំសុទ្ធទម្បងដែលមិនពាក់ព័ន្ធនឹង platform: ការដាក់ QoS class, ការ round ពេលរង់ចាំ timeout តាម tick, ការ round ចន្លោះ `io_align` និង fallback នៃ probe, អាចសាកល្បង unit នៅ host មិនមែន Darwin។
- `src/topo.rs`: ការដោះស្រាយ topology និងការដាក់ QoS នៃ `MacTopo`, ការ probe base page និងថ្មឡើង, `MacClock`, `mono_now_ns`។
- `src/wake.rs`៖ ការអនុវត្ត `MacWake` សម្រាប់ទង់ភ្ញាក់ដែលចែករំលែក និងការដាស់ដោយ `EVFILT_USER`។
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` និងរង្វិលជុំព្រឹត្តិការណ៍ `kevent64`, ស្ថានភាពរួចរាល់ដែលបានចែករំលែក `ReactorInner`; បញ្ជីបណ្តោះអាសន្នប្រើទ្រនិច `change_head` និងសញ្ញាសម្គាល់ផ្នូរ ដើម្បីលុបបំបាត់ការផ្លាស់ទី socket ម្តងមួយៗ, `compact_dead_change` បង្រួមតែម្តងនៅពេលដាក់ស្នើលើកបន្ទាប់, ការផ្លាស់ប្តូរការដោះលែង និងចំណាប់អារម្មណ៍លើការសរសេរ ចូលទៅក្នុង `hio_slab::DeferQueue`, ការចុះបញ្ជីបញ្ចេញជំនួយ ប្រើឡើងវិញ `hio_posix::aux`។
- `src/watch.rs`: ការអនុវត្ត `WatchDriver` សម្រាប់ការតាមដានថត, ការចាកចេញរបស់ដំណើរការ និង descriptor ដើម; តារាង slot ប្រើឡើងវិញ `hio_slab::GenSlab`, token តាមដានរក្សាសញ្ញា watch នៅប៊ីតខ្ពស់, handle ដែលបិទចូលទៅជួរពន្យារ `DeferQueue`។
- `src/net.rs`: អនុវត្តន៍ `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` ព្រមទាំង forwarding នៃ `NetDriver` / `NetStdDriver` ទៅ engine រួម។
- `src/tcp.rs`: ការបញ្ជូនបន្តរបស់ `TcpDriver`, ការបង្កើតការតភ្ជាប់ `connectx`, ការអនុវត្ត `SendFileHost` (មួយដង `sendfile`, ដែនកំណត់ខ្ពស់បំផុត `u64::MAX`) និងការបញ្ជូនបែបខ្ចាត់ខ្ចាយ `writev` របស់ `StreamVecHost`។
- `src/udp.rs`: forwarding នៃ `UdpDriver` និងការប្រើជាក្រុម `recvmsg_x`/`sendmsg_x` របស់ `UdpBatchHost` ព្រមទាំង fallback កាល់កម្រាល។
- `src/uds.rs`: forwarding នៃ `UdsDriver`; អាសយដ្ឋាន domain Unix, binding និងការប្រមូលផល pathway ចាស់ ត្រូវបានផ្តល់ដោយ engine រួម និង `hio_posix::uds`។
- `src/fs.rs`: កាដាហ្វេ `MacFile` មិនដឹងស្នាច, binding នៃ `FsBlockHost`, forwarding នៃ `FsDriver` និង `SendFileDriver`; `file_alloc` round ចន្លោះតាម `io_align` មុនពេលបញ្ជូនទៅ disk pool, disk pool និងការប្រើផាយឺលទូទៅមកពី `hio_fsblock`, auxiliary ផាយឺល POSIX មកពី `hio_posix`។
- `src/fs_bulk.rs`: ការស្កេនជាច្រើន `getattrlistbulk` និងការអានព័ត៌មាន volume នៃ `FsBulkDirDriver`; buffer ច្រើន round up តាម base page។
- `src/fs_ext.rs`: ការអាន-សរសេរបែបខ្ចាត់ខ្ចាយ, សោតាមជួរ, តំណភ្ជាប់ និងត្រាពេលវេលារបស់ `FsExtDriver`។
- `src/net_ext.rs`: ការកែសម្រួល socket, ការមើលដោយមិនដកចេញ និង datagram បែបខ្ចាត់ខ្ចាយរបស់ `NetExtDriver`។
- `src/uds_pass.rs`: ការបញ្ជូន handle ច្រើន `SCM_RIGHTS` និង `MAX_PASS_FD`។
- `src/mount.rs`៖ `EVFILT_FS` + `getfsstat` រូបថតតារាង mount និងការផ្សំភាពខុសគ្នា (ប្រើ `hio_trait::diff_mount_li` ឡើងវិញ ការផ្លាស់ប្តូរបរិមាណសម្ងាស និងបរិមាណសរុបមិនត្រូវបានគណនាជា mount ឡើងវិញ)។ ទីតាំង handle ប្រើ `hio_slab::GenSlab` ឡើងវិញ ទំហំ block បរិមាណសរុប និងបរិមាណអាចប្រើបាន យកមកពី `statfs` ផ្ទាល់។ ហ្វីលទ័រត្រូវបានចុះឈ្មោះមុនរូបថតដំបូង រូបថត និង `pathconf` ទាំងពីរត្រូវបានដំណើរការលើ disk pool។
- `tests/unit/`៖ `kqueue.rs` `net.rs` `mount.rs` `watch.rs` `topo.rs` `tune.rs` `signal.rs` និង `tcp.rs` គ្របដណ្តប់ការ stage commit តារាង ready ការ probe platform ការ ACK signal និងការ resolve target សម្រាប់ release យឺត និង close handle។ `tests/net_ready.rs` និង integration test ផ្សេងទៀតស្ថិតនៅ root នៃ `tests/`។
- `examples/wake_cancel.rs`៖ ការបង្ហាញពីការដាស់ឆ្លង thread, ការបង្ហូរជំនួយ, ការដាក់ស្នើបណ្តោះអាសន្ន និងការប្រមូលឡើងវិញពេលទំនេរ។

## ការប្រើប្រាស់ និងចំណុចប្រទាក់

ការពិធីសាស្ត្រគ្រប់គ្រងដែលអាច run បានពេញលេញខាងក្រោមត្រូវបានតំណាងឱ្យដោយ [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs)៖

```rust
//! ការភ្ញាក់ឡើងឆ្លង thread, auxiliary drain និងការបញ្ជូន provision លើ event loop macOS តែមួយ។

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

  /// ពេលវេលាដែលអនុញ្ញាតឱ្យ sender ដំណើរការ។
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// ចន្លោះរវាងការភ្ញាក់ឡើងពីររបស់ sender។
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// ដែនខ្ពស់នៃការរង់ចាំខ្លីសម្រាប់បញ្ចប់ demo។
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// ចំនួន entry ដែល producer push នីមួយៗពេលភ្ញាក់ឡើង។
  const ITEM_CNT: usize = 3;

  /// សហជីព auxiliary ដែល loop drain មុន និងក្រោយរាល់ការរង់ចាំ។
  struct DrainHook {
    /// ចំនួន entry ដែល producer បាន push ហើយ loop មិនទាន់ដុត។
    pending: Arc<AtomicUsize>,
    /// ចំនួន entry ដែល hook មួយនេះដុតក្នុង lifecycle នៃ loop។
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// ដំណើរការ demo។
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS មិនអាច pin thread id បានទេ ពេលដាក់ គ្រាន់តែ request QoS class នៃ core ដែលបានជ្រើសរើស,
    // ហើយបន្ថែម Mach cache affinity hint នៅម្ខាង។
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Loop រក្សាតែ weak reference សហជីពគ្រប់គ្រង lifecycle របស់វាខ្លួនឯង។
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Thread OS ធម្មតាមិនម្ចាស់ loop ដូច្នេះគ្រាន់តែដាក់ count ការភ្ញាក់ឡើង,
    // ហើយ push ការងារសម្រាប់ auxiliary drain។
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
    // ការភ្ញាក់ឡើងដែលមកដល់មុនពេល loop reset ទៅ idle គ្រាន់តែធ្វើឱ្យកម្រិតបន្ទាប់ក្លាយជាការស្កេន
    // មិន blocking គ្មាន event ពី kernel ដូច្នេះ sender បន្តការភ្ញាក់ឡើង រហូតដល់ប្រមូលបាន wake event ពិតប្រាកដ។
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

    // Base build មិន provision ការប្តូរ kernel អ្វីទេ ដូច្នេះ flush មិនបញ្ជូនអ្វីទេ។
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // ការរង់ចាំមានដែន ទោះបីមិនទាន់បញ្ចប់ ក៏ត្រឡប់មកវិញពេល timer ហួស។
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclaim ដុត buffer ដែល burst ដែលបាន drain ទុក។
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

### ដ្រាយមូលដ្ឋាន និងការដាស់ឆ្លង thread

- `MacPlatform` អនុវត្ត `Platform`, `probe_topo` ត្រឡប់ `MacTopo`, `new_driver` បង្កើត `Rc<MacDriver>` ដែលប្រភពដោយ thread បច្ចុប្បន្ន និង `MacWake` ដែលអាចផ្តល់ឱ្យ thread ផ្សេងៗ ហើយព្យាយាម set thread បច្ចុប្បន្នជា `QOS_CLASS_USER_INTERACTIVE`។ `MacDriver::new` ប្រើបានស្មើគ្នា; `new_with_tick` ទទួល tick រង់ចាំផ្ទាល់។
- `MacDriver` អនុវត្ត `IoDriver` ផ្តល់ `flush_submit`, `submit_wait`, `reclaim_idle` និង `local_wake`។ `submit_wait(None)` រង់ចាំដល់ចប់, ភ្ញាក់ឡើង ឬ signal, `Some(d)` កំណត់ពេលរង់ចាំ; បន្ទាប់ពី install tick ការរង់ចាំមិន zero round up ទៅ tick នោះ, មិន install tick ឬ zero wait រក្សាពេលដើម, timeout លើស `i32::MAX` វិនាទី ត្រូវបាន truncation។
- `MacDriver` មានផ្ទែង `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` និង `register_aux_drain`។ បើ `net` ផ្តល់ `ready_live_cnt`, `ready_seg_cnt`; បើ `fs` ផ្តល់ `fs_pool_started` និង `fs_pool`។
- `AuxDrain::drain` ត្រឡប់ចំនួនធាតុដែលបានដំណើរការក្នុងវដ្តនេះ។ `submit_wait` បង្ហូរប្រភពដែលបានចុះបញ្ជីម្តងមុនពេលដេក និងម្តងទៀតបន្ទាប់ពីត្រឡប់មកវិញ ដូច្នេះធាតុដែល thread ស្នូលរុញចូលមិនចាំបាច់រង់ចាំ timer ទេ ហើយធាតុដែល thread ផ្សេងរុញចូលនឹងមកដល់ព្រមជាមួយការដាស់។
- `MacWake` អនុវត្ត `RemoteWake` ហើយ `wake` អាចហៅបានពី thread ណាមួយ។ បន្ទាប់ពី handle ត្រូវបានបិទ ការហៅនឹងក្លាយជាប្រតិបត្តិការទទេ; នៅពេលរង្វិលជុំគោលដៅកំពុងដំណើរការ វាគ្រាន់តែកំណត់ទង់ដែលចែករំលែក ហើយនឹងបង្ក `EVFILT_USER` តែពេលគោលដៅទំនេរប៉ុណ្ណោះ។

### ការរកឃើញ topology និងនាឡិកា

- `MacTopo` អនុវត្ត `Topology` ដោយអាន `hw.nperflevels` ព្រមទាំង `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; វាសម្គាល់ level សូន្យជាស្នូលដំណើរការខ្ពស់ និង level ដទៃទៀតជាស្នូលសន្សំសំចៃ; បើខ្វះ tree នេះ វានឹងថយក្រោយទៅប្រើ `hw.logicalcpu`, `hw.ncpu` និង `hw.physicalcpu`។
- `pin_current` កំណត់ `QOS_CLASS_USER_INTERACTIVE` ឬ `QOS_CLASS_UTILITY` តាមប្រភេទស្នូល ហើយសរសេរស្លាក cache affinity ដោយប្រើ `thread_affinity_policy`; `pin_verify` អានត្រឡប់ពីគោលនយោបាយ affinity ហើយប្រសិនបើ kernel មិនគាំទ្រការសាកសួរ វានឹងប្តូរទៅប្រើតម្រុយគុណភាពសេវារបស់ thread នេះជំនួសវិញ។
- `probe_page_byte` អាន `hw.pagesize` ជាចម្បង បាត់ជោគជ័យ fallback `hio_buf::page_byte()` បន្ទាប់ទៀត 4 KiB; `probe_low_power` អានតែ `HIO_LOW_POWER` ខ្វះ ឬ `0` គឺ `false` មិន open busy polling ដោយកំហុសបណ្តាល់ពី probe បាត់ជោគជ័យ។
- `profile_env` ផ្សំ base page, low power និង preset ជាក្រុម `ProfileEnv`; macOS មិនមាន NUMA និង cgroup ទាំងពីររក្សា off។
- `background_worker_init` អាចបញ្ជូនផ្ទាល់ទៅ `hio_exec::BlockingCfg::with_worker_init`; ពេលបង្កើត `MacDriver` ប្រើ primitive ដូចគ្នា set thread បច្ចុប្បន្នជា interactive class។ ទាំងពីរ ប្រើ `pthread_set_qos_class_np` set thread បច្ចុប្បន្ន បាត់ជោគជ័យ រក្សាតែ class ដែលបានចូលទាញ។
- `MacClock` អនុវត្ត `Clock`; ទាំង `now_ns` និង `mono_now_ns` អាន `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`។ នាឡិកានេះផ្តល់ដោយ commpage; ការយកគំរូមិនចូលទៅ system call ទេ ហើយរក្សាភាព monotonic ក្នុងរយៈពេលជីវិតរបស់ process។
- module `platform` មានតែក្នុងការសាងសង់សម្រាប់ macOS ប៉ុណ្ណោះ ហើយ `IS_NATIVE` គឺពិតជានិច្ច។

### ព្រំដែនសម្រាល hardware

- ទំហំ page ដើរតាម `hw.pagesize`, `io_align` យក `max(4 KiB, page_byte)`; page 16 KiB នៃ Apple Silicon ដូច្នេះ constraint ទាំង buffer direct I/O និងចន្លោះ prealloc ព្រមគ្នា។
- Event loop ដោយឬស្សីរក្សាពេលរង់ចាំត្រឹមត្រូវរបស់ caller; ពេល `new_with_tick` បញ្ជូន tick មិន zero, bounded timeout round up ទៅ tick នោះ, zero timeout នៅតែ scan មិន blocking តែម្តង។
- P/E core ត្រូវបានកំណត់ដោយ `hw.perflevel*` ខ្វះ ទាំងអស់ fallback ជា performance core; event loop យក interactive class, blocking thread អាច install utility class, ការ set អាចបាត់ជោគជ័យដោយសុវត្ថិភាពពេលប្រើ, thread ដែលបាន pin core រក្សា core class របស់វា។
- Low power ត្រូវបានប្រកាសដោយ starter តាម `HIO_LOW_POWER` (មិនទទេ ហើយមិនមែន `0` គឺ on); ពេល set runtime force `Interrupt` និង close NAPI, backend macOS មិន guess ស្ថានភាពថ្មខ្លួនឯង។

### socket ទូទៅ និង buffer

ត្រូវបើកលក្ខណៈពិសេស `net`។

- `UnboundSock` រុំ descriptor ដែលមិនទាន់ជាកម្មសិទ្ធិរបស់រង្វិលជុំណាមួយ អនុវត្ត `AsRawFd` និង `AsFd`; អាចប្រើ `domain`, `sock_type` ដើម្បីមើល protocol family និងប្រភេទ ហើយអាចផ្លាស់ទីរវាងស្នូលដោយតម្លៃ។
- `MacSock` គឺជា socket ដែលត្រូវបានរង្វិលជុំទទួលយករួចហើយ ផ្តល់ `raw_fd`, `domain`, `sock_type` និង `AsRawFd`។ ប្រភេទនេះមិនអាចឆ្លង thread បានទេ ហើយនៅពេល destruct វានឹងប្រគល់ slot ត្រៀមរួចជាស្រេចវិញ។
- `MacBufPool` និង `MacManagedBuf` គឺជា type alias នៃ `hio_buf::ManagedBufPool` និង `ManagedBuf` រៀងៗខ្លួន ប្រើ implementation ដូចគ្នាជាមួយ backend ផ្សេងៗ។ Pool ផ្តល់ `buf_cap` `buf_len` `live_buf_cnt` `total_arena_cnt` និង `mapped_byte_cnt`។ Buffer ផ្តល់ `len` `cap` `is_empty` `class` `as_slice` និង implement `Deref<[u8]>` `AsRef<[u8]>` `IoBuf` `IoBufMut` និង `SetLen`។
- `MacDriver` implement `NetDriver` ផ្តល់ `sock_open` `sock_adopt` `sock_from_std_tcp` `sock_from_std_udp` `buf_pool_new` `sock_close` និង `sock_drop` តាមលក្ខណៈមូលដ្ឋាន។ Descriptor ថ្មីទាំងអស់ត្រូវបានកំណត់ជា non-blocking `FD_CLOEXEC` និង `SO_NOSIGPIPE` ហើយតាម `SockCfg` អនុវត្ត address reuse `TCP_NODELAY` buffer ទទួលផ្ញើ និង `IPV6_V6ONLY`។ ជាមួយនោះ `suspend_sock` និង `resume_sock`៖ ពេល idle ដាក់ចតុ វាដក filter ចេញពី main loop ប៉ុន្តែរក្សា handle និង ready slot ពេលដកចតុវិញ វាទំពាក់វិញនៅកន្លែងសូម្បី មិន adopt ម្តងទៀត មិន assign ready state ថ្មី។
- ការអ៊ិនកូដអាសយដ្ឋានសរសេរទៅ `sin_len` ឬ `sin6_len`; ពេលឌិកូដ ដំបូងផ្ទៀងផ្ទាត់ថាប្រវែងគ្រប់គ្រាន់គ្របដណ្តប់ address family និង variant ដែលពាក់ព័ន្ធ សិននោះទើបអាន field។

### ការផ្ទេរ TCP និងការផ្ញើឯកសារ

- បន្ទាប់ពីបើកលក្ខណៈពិសេស `tcp` `MacDriver` អនុវត្ត `TcpDriver`៖ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` និង `tcp_shutdown`។
- `tcp_connect_with` ហៅ `connectx` ដើម្បីផ្ញើ packet ដំបូងជាមួយ SYN។ នៅពេល kernel បដិសេធ វា throw error នោះឡើងផ្ទាល់ មិន retry តាម `connect` ធម្មតាដែលនឹង overwrite មូលហេតុដើមទេ។ បន្ទាប់ពី async connect រួច វាប្រើ `SO_ERROR` ដើម្បីស្ទង់ភាពជោគជ័យ និងការបដិសេធ។
- ការផ្ញើ/ទទួលជាវ៉ិចទ័រប្រើ `readv` និង `writev`; បើមាន `iovec` មិនលើសពី 16 វាត្រូវដាក់លើ stack ហើយបើលើសពីនោះ វាត្រូវផ្លាស់ទៅ heap និងកំណត់ដោយ `IOV_MAX`។ `tcp_send_zc` នៅលើ Darwin មិនមានផ្លូវ zero-copy ទេ ដូច្នេះវាដូចគ្នានឹង `tcp_send`។
- `tcp_recv_managed` អានតម្រុយ byte ដែលភ្ជាប់មកជាមួយព្រឹត្តិការណ៍ភាពរួចរាល់; បើចាំបាច់ វាផ្ទៀងផ្ទាត់ឡើងវិញដោយ `FIONREAD` និង `MSG_PEEK` ម្តង បន្ទាប់មកខ្ចី pool block ដែលមានទំហំតូចបំផុតតាមតម្រុយ; បើតម្រុយមិនត្រូវ វានឹងប្រគល់ pool block វិញ ហើយដេកឡើងវិញ។
- ពេលបើក `fs` និង `tcp` ជាមួយគ្នា `MacDriver::send_file_fd` រក្សា raw descriptor entry ហើយ internally បញ្ជូនទៅ shared skeleton `send_file_range`។ `SendFileDriver::send_file_raw` resolve file handle ទៅជា descriptor រួចដើរតាម entry ដូចគ្នា។ Validation ការ backoff write bit និង error classification ស្ថិតនៅ hio_reactor បែប crate នេះធ្វើ `sendfile` ត្រឹមតែម្តង៖ បញ្ចូល residual មួយដង (`SendFileHost::TRANSFER_MAX` គឺ `u64::MAX`) Darwin ក្នុង `EAGAIN` ឬ signal interrupt ក៏ write back bytes ដែលបាន advance រួច ចំនួននេះជា advance មួយជំហាន ផ្តល់ទៅ skeleton។
- Zero length ត្រឡប់ `Ok(0)` មុនពេល grab៖ `sendfile` នឹង interpret វាជា send ទៅ end of file។ បើ length លើសពី zero ដងឈរ លើ `off_t` upper limit វានឹង report `InvalidInput` range នឹង truncate នៅ `off_t::MAX` មិន wrap around ទៅ negative offset។ រាល់ពេល wait រួច វា resolve target descriptor ម្តងទៀត handle ដែលបាន close រួចនឹងត្រឡប់ `EBADF` មុនពេល call kernel។

### ការដំណើរការជាបាច់ UDP និង ECN

ត្រូវបើកលក្ខណៈពិសេស `udp`។

- `MacDriver` implement `UdpDriver` រួមទាំង sync configuration (`udp_bind` `udp_connect` `udp_local_addr` `set_gro` `gso_max_seg` `set_tos_ecn` `set_ttl` `dont_frag_ok`) ការ send/recv packet តែមួយ និង batch ឥត sync (`udp_recv_from` `udp_recv_connected` `udp_send_to` `udp_recv_batch` `udp_send_batch` `udp_send_gso`) និង non-blocking fast path (`try_recv_from` `try_recv_connected` `try_send_to` `try_recv_batch` `try_send_batch` `try_send_gso`)។
- Batch limit ត្រូវបានកំណត់ដោយ batch capacity។ `recvmsg_x` និង `sendmsg_x` ត្រូវបាន resolve តែម្តងតាម `dlsym(RTLD_DEFAULT, ...)` ពេលប្រើលើកដំបូងនៅ loop thread ដែលវាស្ថិតនៅ ហើយ cache នៅ thread-local។ Batch entry ដូច្នេះមិន read atomic ទេ។ បើ symbol ខ្វះ ឬត្រឡប់ `ENOSYS` `ENOTSUP` `EOPNOTSUPP` វា fallback ជា packet-by-packet ទៅ `recvmsg` និង `sendmsg`។ Debug build កំណត់ `HIO_MAC_UDP_NO_MSG_X` អាច force ទៅ fallback path តាម variable និង symbol រួមគ្នាត្រូវបាន read ម្តងមួយលើ loop thread។
- `udp_send_connected` និង `try_send_connected` លើ connected socket ត្របក់ destination address ដើម្បីជៀសវាស XNU reject `EISCONN` ចំពោះ explicit address។ `udp_recv_connected` និង `try_recv_connected` ត្របក់ source address ហើយត្រឡប់តែ byte count ដូច connected semantics នៃ kernel។
- `MsghdrX` ត្រូវបានប្រកាសតាម `struct msghdr_x` របស់ XNU ហើយការអះអាងនៅ compile-time ត្រូវបានធ្វើឡើងដើម្បីដាក់ offset នៃគ្រប់ field ក្នុង `msghdr` សាធារណៈ ព្រមទាំងទំហំ និងការតម្រឹមទាំងមូល ឱ្យស៊ីគ្នាជាប់នឹង structure នេះ។
- ផ្នែកទទួលអាន traffic class នៃ packet នីមួយៗតាមរយៈ `IP_RECVTOS` ឬ `IPV6_RECVTCLASS` ហើយយក bit ពីរតូចជាងគេធ្វើជា ECN codepoint; `set_tos_ecn` សរសេរទៅ `IP_TOS` និង `IPV6_TCLASS` ដោយឡែកពីគ្នា។
- ការផ្ញើជាបាច់លើ connected socket ជាដំបូងអានភាគីម្ខាងដោយ `getpeername` ហើយប្រៀបធៀបម្តងមួយ packet; បើមិនត្រូវគ្នា វារាយការណ៍ `EISCONN` ដើម្បីជៀសវាងកុំឱ្យ `sendmsg_x` មិនអើពើនឹងអាសយដ្ឋានគោលដៅដោយស្ងាត់ៗ នៅលើ fast path នៃ connection។
- `set_gro` ទទួលសំណើ ប៉ុន្តែមិនធ្វើការរួមបញ្ចូលទេ; `gso_max_seg` ត្រឡប់ 1; `udp_send_gso` បញ្ជូនផ្នែកនីមួយៗជា datagram ឯករាជ្យទៅកាន់ការហៅជាបាច់។

### Unix domain socket

ត្រូវបើកលក្ខណៈពិសេស `uds`។

- `MacDriver` អនុវត្ត `UdsDriver` ដោយផ្តល់ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` និង `uds_shutdown`។
- path ត្រូវតែជា filesystem path មិនទទេ៖ ឈ្មោះ abstract ដែល byte ដំបូងជា NUL ត្រូវបានបដិសេធ; NUL នៅខាងក្នុង និងករណីដែល path រួមជាមួយ NUL បញ្ចប់មិនអាចដាក់ក្នុងប្រវែង `sun_path` បាន ក៏រាយកំហុសដូចគ្នា; ពេលអ៊ិនកូដ វាសរសេរទៅ `sun_len` ដោយប្រវែងគ្របដណ្តប់ address family, path និង NUL បញ្ចប់។
- នៅពេល `uds_bind` ជួប `EADDRINUSE` ជាដំបូងវាភ្ជាប់ទៅ path នោះដោយប្រើ datagram probe៖ មានតែធាតុចាស់ដែលនៅតែជា socket file ហើយត្រឡប់ `ECONNREFUSED` ប៉ុណ្ណោះដែលនឹងត្រូវលុប រួចព្យាយាមឡើងវិញ; អ្នកស្តាប់ដែលកំពុងសកម្ម ឯកសារធម្មតា directory និង symlink នឹងរក្សាដើមដដែល។

### ការ release យឺតនៃ handle

- អ្នកតាមដាន directory និង mounting ពេល handle របស់វាត្រូវបាន destructure ខណៈ loop state កំពុងត្រូវបាន borrow slot និង descriptor នឹងត្រូវប្រគល់ទៅជួររង្វង់ពន្យារពេល thread-local `hio_slab::DeferQueue` ហើយជុំ `submit_wait` បន្ទាប់នឹងបិទ; descriptor នឹងរក្សាឱ្យបើករហូតដល់ `EV_DELETE` បញ្ចប់ ដើម្បីជៀសវាងការលុបចោលការតាមដានថ្មីដែល reuse ដើមទី descriptor ដដែល។
- `MacSignal` ពេលត្រូវបាន destructure ខណៈ loop state កំពុងត្រូវបាន borrow នឹង push slot និងស្លាក generation ទៅជួររង្វង់ពន្យារពេល thread-local ហើយ `submit_wait` ជុំបន្ទាប់នឹងបញ្ចប់ការដោះស្រាយ slot `EV_DELETE` និងការកាត់បន្ថយ arm ការគណនាក្នុងកម្រិត process; នៅពេល loop បិទ វានឹងបោះបង់ចោល item ដែលនៅសល់ក្នុងជួររង្វង់នេះតែម្តង ព្រោះការ shutdown បានដោះស្រាយទាំងអស់ជាផ្នែកមួយរួចហើយ។
- ពេល queue ដុតសូកែតទទេ មិនធ្វើការ downcast weak ref និងការផ្ទឹម owner, កម្រិត idle មិនបង់ overhead ផ្នែកនេះទៀតទេ។
- `MacDirWatch` បង្កើតតែព្រឹត្តិការណ៍ dirty កម្រិតថតប៉ុណ្ណោះ (`name` ទទេ ការចំណាយ heap ស្មើសូន្យ) ភាគីហៅសហការជាមួយ `FsBulkDirDriver` ដើម្បីស្កេនឡើងវិញ; `EVFILT_VNODE` របស់ XNU មិនផ្តល់ឈ្មោះឯកសារកូនទេ ដូច្នេះ handle មិនរក្សា path ឡើយ ក៏មិនផ្ទុកស្ថានភាព snapshot ផង។ ពេលសរសេរសុំតែ `RENAME` ត្រូវសរសេរសុំ `NOTE_WRITE` របស់ថតជាមួយ ការប្តូរឈ្មោះ item នៅក្នុងថតនឹងបង្កើតការណែនាំស្កេនឡើងវិញ `RenameTo` ឈ្មោះទទេមួយដង។
- `getfsstat` របស់ mounting table និង `pathconf` របស់ mounting point នីមួយៗ សុទ្ធតែប្រគល់ទៅ `MacDriver::fs_pool` ដែរ; blocking call លើ network mounting ឬ external volume ដែល suspend មិនធ្វើឱ្យ event loop thread ជាប់ឡើយ។
- ការតាមដាន mounting ចុះឈ្មោះ `EVFILT_FS` ជាមុននៅក្នុង `mount_watch_open` ហើយ `mount_watch_next` លើកដំបូងបង្កើតតែ baseline ប៉ុណ្ណោះ; បន្ទាប់មកក្នុងរាល់វគ្គ ត្រូវលុប `dirty` ជាមុន រួចយក snapshot ថ្មីមកធ្វើ diff-merge ហើយ suspend តែពេលគ្មានការផ្លាស់ប្តូរ។ ការជូនដំណឹងដែលមកដល់ក្នុងអំឡុង snapshot នឹងដកឡើងវិញវគ្គបន្ទាប់ភ្លាមៗ ជំនួសឱ្យត្រូវបានបាត់បង់។ ការរង់ចាំ concurrent លើ handle តែមួយត្រូវបានផ្តល់លេខ snapshot តាមលំដាប់ submit; snapshot ចាស់ដែលត្រូវបានស្តារឡើងវិញក្រោយ snapshot ដែលបាន update នឹងត្រូវបានបោះបង់ baseline មិនត្រឡប់ថយក្រោយទេ។
- ការរង់ចាំថតចុះឈ្មោះ waker តាម waiting token៖ ការរង់ចាំដំបូងធ្វើ inline ហើយប្រើ `GenSlab<Waker>` តែពេលមានការប្រកួតប្រជែងប៉ុណ្ណោះ (lazy) ការ cancel ត្រូវលុបតែការចុះឈ្មោះរបស់ខ្លួន ព្រឹត្តិការណ៍ដកឡើងវិញការរង់ចាំដែលនៅរស់ទាំងអស់ `pending` នៅតែត្រូវបានយកចេញដោយអ្នករង់ចាំតែម្នាក់ប៉ុណ្ណោះ; ស្លុតរង់ចាំ mounting ចុះឈ្មោះ `WaitSet` តាមអ្នករង់ចាំ ការរង់ចាំ concurrent និងការ cancel ត្រូវលុបតែការចុះឈ្មោះរបស់ខ្លួន។
- `dir_watch_close` និង `mount_watch_close` ផ្ទៀងផ្ទាត់ម្ចាស់ handle ហើយការហៅឆ្លង `MacDriver` នឹង return `InvalidInput`; handle ដែលត្រូវបាន consume នៅតែត្រូវបានដោះស្រាយដោយ loop ម្ចាស់របស់វានៅពេល destructure។

### ប្រតិបត្តិការឯកសារ និងអាងឌីស

ចាំបាច់ត្រូវ enable feature `fs` ឬ `watch`; ការស្កេន directory និង mounting table របស់ `watch` reuse disk pool តែមួយ។

- `MacFile` ផ្តល់ `raw_fd`, `AsRawFd` និង `Debug`។ descriptor ត្រូវបានរក្សាទុកជា `Rc<OwnedFd>`; ប្រតិបត្តិការដែលកំពុងដំណើរការកាន់ clone ផ្ទាល់ខ្លួន ហើយបន្ទាប់ពីបោះបង់ future និងទម្លាក់ handle វានៅតែត្រូវបានបិទដោយអ្នកកាន់ចុងក្រោយ។
- `hio_fsblock::FsPool` ត្រូវបានចាប់ផ្តើមតាមទំនិញដោយ `MacDriver::fs_pool`។ `submit` ត្រឡប់ `FsFuture`, `submit_batch` ត្រឡប់ `Vec<FsFuture<R>>` តាមលំដាប់ input របស់វា, output ទាំងអស់គឺ `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` និង `worker_qos` ប្រើសម្រាប់ observation។
- `FsOp` ផ្តល់ `nop`, `callback` ព្រមទាំង constructor មិនមានសុវត្ថិភាព `read_at`, `write_at` ដែលតម្រូវឱ្យអ្នកហៅធានាថា descriptor និង buffer នៅរស់។ នៅពេល future ត្រូវបានបោះបង់មុនកាលកំណត់ វានឹង short-circuit តាមទង់ cancel របស់ ring slot; payload ដែលត្រូវបានបោះបង់នឹងឈប់នៅក្បែរ slot ហើយត្រូវបានដោះលែងដោយ thread ស្នូល នៅពេលបង្ហូរព្រឹត្តិការណ៍បញ្ចប់។
- រវាង thread ស្នូល និង thread ការងារ មាន ring single-producer single-consumer ពីរ ដែលមាន 256 slot; index ទាំងពីរនីមួយៗកាន់កាប់ 128 byte cache line មួយ; thread ការងារអនុវត្ត fence `SeqCst` មុនពេលចូលដេក ហើយ thread ស្នូលក៏អនុវត្ត fence `SeqCst` មុនពេលគោះកណ្តឹង ដើម្បីជៀសវាងការបំប្លែងលំដាប់ store និង load នៅលើ ARM64 ធ្វើឱ្យបាត់ការដាស់។ thread ការងារចាប់ panic នៃប្រតិបត្តិការ ហើយផ្សព្វផ្សាយការបញ្ចប់ជាកំហុស ដើម្បីជៀសវាងការបាត់បង់ ring slot ជាអចិន្ត្រៃយ៍។
- `MacDriver` អនុវត្ត `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` ដោយឬស្សី, ព្រមទាំង `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`។
- Darwin មិនមាន `O_DIRECT` ទេ, `Cap::direct_io` ជាពិត, ពេល open ប្រើ `F_NOCACHE` ដើម្បីបិទ buffer cache រួមនៃកាដាហ្វេនោះ បដិសេធម៉ាស៊ីននេះ នឹងធ្វើឱ្យ open បាត់ជោគជ័យ; `no_cache` គ្រាន់តែព្យាយាមបិទ cache។ ការអាន និងសរសេរធម្មតាប្រើ `pread` និង `pwrite` ប្រគេនទៅ worker thread តើមួយមិនលើស `i32::MAX`; handle ដែលមាន `O_APPEND` ប្តូរទៅ `write` ព្រោះ XNU នឹងដក append semantics នៅ `pwrite`។
- `SyncMode::Data` និង `SyncMode::Barrier` របស់ `file_sync` ប្រើ `F_BARRIERFSYNC`; `SyncMode::Full` ប្រើ `F_FULLFSYNC`; ប្រសិនបើ volume មិនគាំទ្រពាក្យបញ្ជាដែលត្រូវគ្នា វានឹងថយក្រោយទៅ `fsync`។ `fs_sync_dir` បើក directory ដោយ `O_DIRECTORY` រួចអនុវត្ត `F_FULLFSYNC`។
- `file_alloc` ដំបូង round out `[off, off + len)` តាម `io_align` បន្ទាប់ប្រើ `F_PREALLOCATE` និង `F_PEOFPOSMODE` prealloc ដល់ខ្ទង់ target, ដំបូង require contiguity, បាត់ជោគជ័យ ដក contiguity ព្យាយាមឡើងវិញ; ពេល round នឹង cross `i64::MAX` រក្សាចន្លោះដើម ប្រគេនទៅ range check ដើម្បីផ្តេច, ការស្នើដែល out-of-range ដើម ត្រឡប់ invalid input, មិន wrap ទេ។
- កាដាហ្វេដែល open ដោយ `F_NOCACHE` មិនកាត់កាស៊ី buffer cache រួម, buffer អាន/សរសេរ និងចន្លោះផាយឺលគួរនៅ `io_align` boundary; ផ្នែក buffer ធានាដោយ `hio_buf::AlignedBuf`, `file_advise` ប្រើ `F_RDAHEAD` toggle sequential pread, `Advise::DontNeed` ត្រឡប់មកវិញផ្ទាល់។

### ការសាងសង់ឆ្លងប្រព័ន្ធមិនមែន macOS

លើ target មិនមែន macOS មិន compile module ដឹកនាំ, network និង file, module `platform` ក៏មិនមាន, crate រក្សាតែ root module ទទេ។ Workspace កម្រិតខាងលើ ដូច្នេះអាចបំពេញការ compile និង check ឆ្លង platform នៅ Linux, Windows និងបរិយាកាសផ្សេងៗ។
