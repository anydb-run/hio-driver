# hio_linux

ខ្នាតខាងក្រោយ Linux សម្រាប់ runtime របស់ hio ដែលផ្តល់វគ្គ event `io_uring` បែបបញ្ចប់ និង `epoll` បែបត្រៀមខ្លួន ដោយផ្តល់ការស្វែងរក topology, ការកេងឃាតស្រឡះរវាង thread, ទីតាំងឯកជន file, TCP, TLS ក្នុង kernel, ការដំណើរការបាច់ និងការប្រមូលផ្តុំ segment របស់ UDP, Unix domain socket និង primitive អសំណាក់កាលសម្រាប់ file។

ការបង្កើតផលិតផលមួយជ្រើសរើស backend ដោយស្វ័យប្រវែងតាម environment ដំណើរការ៖ kernel ថ្មីប្រើ `io_uring`, kernel ចាស់ ឬ container ដែលមានកំណត់ វិលត្រឡប់ទៅ `epoll`។ វគ្គទាំងពីរចែករំដៅសំណុំ types បើកជាសាធារណៈមួយ, `LinuxDriver` និង handles ផ្សេងៗគឺជា enum នៃ backend ក្នុង compile-time, កម្រិត protocol មិនត្រូវការដឹងពីការអនុវត្តជាក់ស្តែង។

ការស្នើសុំ kernel បែបបញ្ចប់រក្សាទុក buffer និងស្ថានភាព description រហូតដល់ពេលបញ្ជូនត្រឡប់, ប៉ុន្តែ thread ប្រព័ន្ធមានៗមិនស្ថិតនៅក្នុង ring ណាមួយទេ។ `hio_linux` រក្សា ring instance, ទីតាំងដែលកំពុងដំណើរការ និង buffer pool នៅលើ worker core មួយ, ចែករំដៅ handles កេងឃាតស្រឡះ `LinuxWake` រវាង thread តែប៉ុណ្ណោះ៖ ការកេងឃាតស្រឡះអ្នកវិនិច្ឆ័យ atomic flag រួមជាលេខរៀងទីមួយ, worker core ក្នុង process ដដែលអាចបញ្ជូន event បញ្ចប់តាម message ring ផ្ទាល់។

## មូលដ្ឋានគុណសម្បត្តិ

- ការសម្របសម្រួល backend ទាំងពីរដោយស្វ័យប្រវែង៖ `LinuxBackend` បែងចែក ដោយស្វ័យប្រវែង, បង្ខំ `io_uring` និងបង្ខំ `epoll`។ របៀបដោយស្វ័យប្រវែងរក្សាទុកផលវិភាគការស្វែងរកទៅក្នុង cache កម្រិត process ដែលមានស្ថានភាពត្រី (មិនដឹង, អាចប្រើ, មិនអាចប្រើ)។ ពេលមិនដឹង ពិនិត្យ `io_uring_disabled` ជាមុនសិន រួចបង្កើត ring ជាក់ស្តែង ប្រសិនបើជោគជ័យ គណនាថាអាចប្រើ, ប្រសិនបើ capability បដិសេធ គណនាថាមិនអាចប្រើ។ ពេលអាចប្រើ បង្កើត ring ផ្ទាល់, ប្រសិនបើបាន disable ក្នុងពេលដំណើរការ ប្តូរគណនាថាមិនអាចប្រើ។ ពេលមិនអាចប្រើ ប្រើ `epoll` ផ្ទាល់។ ការខ្វះខាតធនធានជាបណ្តោះអាសន្នគ្រាន់តែវិលត្រឡប់, មិនប្តូរ cache។
- បរាជ័យក្នុងភ្លាមវិលត្រឡប់៖ ពេល `io_uring_setup` បង្វិលត្រឡប់ `ENOSYS`, `EPERM`, `EACCES` ឬ `EINVAL` គណនាថាមិនអាចប្រើជានិច្ច និងប្តូរទៅ `epoll`។ ប្រព័ន្ធដែលមាន `io_uring_disabled=2` មិនស្វែងរកទេ។ កំហុសផ្សេងៗក្រៅពីការខ្វះខាតជាបណ្តោះអាសន្ន បង្វិលត្រឡើងដដែល ហើយមិនរក្សាទុកក្នុង cache។
- Handles ដែលប្រែប្រួល backend រាយកំហុសភ្លាមៗ៖ បើនាំ socket ឬ file របស់វគ្គ `epoll` ទៅឱ្យ driver `io_uring` នឹងទទួលបាន `InvalidInput`, មិនប៉ះ descriptor ដែលមិនមែនស្ថិតនៅក្នុងវគ្គនោះទេ។
- ចំណុចចូល kernel គ្មានការកកស្រែ: submission queue entry, completion queue entry និងរងសំណួររួម ត្រូវបានបំលែង byte-by-byte តាម kernel ABI ត្រូវបានផ្ទៀងផ្ទាត់ដោយ compile-time size និង offset ព្រាកាម មិនឆ្លងកាត់ត្រីភាគី library ណាមួយ។
- ការសន្សព្ទ់ពិសេសជានិចរួម: ការកសាងរងតាមវេសិន kernel គាំទ្រ ត្រឡប់ `EINVAL` flag, opcode ការកំណត់ និងរង descriptor ចាត់សរសេរ សុទ្ធតែព្យាយាមបើក ហើយកាលតម្លៃវិសាសយ ត្រឡប់ទៅផ្លូវធម្មជាតិ។
- ការដោះលែងរវាងណុយប្រភេទរួម: `LinuxWake` រក្សា awake flag, `eventfd` និង target ring descriptor; កាលណុយ target មិនត្រង់ មិនប្រើ system call, រវាងណុយខាងមុខទទួលព្រឹត្តហេតុ `IORING_OP_MSG_RING` zero-handle ផ្ទាល់, ធនធានធម្មជាតិ ត្រឡប់ទៅ `eventfd`។
- ការបោះបង់ជានិចរួម និងការសម្តារពព្រល: `OpFuture` កាល in-flight state ត្រូវបានដកចេញ ប្តូរ buffer ownership ទៅ slot context ហើយ queue ការបោះបង់ជានិចរួម, kernel ពេលវេលាវិវត្តបន្ទាប់ ដោះសាយ buffer, buffer ring loan block ឬ new receive descriptor។
- ការរង់ចាំ submit ម្តងតែម្តង៖ ការ poll ជំរុញ និងការ submit ប្រមូលទុក ចូលក្នុង kernel តាមរយៈ `submit_and_wait(1, ...)` ដដែលមួយ មូលជុំរង់ចាំមិនចាំបាច់បង់ system call បន្ថែមសម្រាប់ការ submit ទៀតទេ។
- ការប្រើឡើងវិញ buffer ស្លាប់៖ ការបើកផ្លូវខ្លី និង scatter-gather តូច ចែករំលែក `ScratchPool` នៅក្នុង driver buffer ផ្លូវ និងតារាង `iovec` ត្រូវបានប្រើឡើងវិញតាមមូលជុំ ពេលក្លែក វិញយកដោយកំណត់ throttle នៅព្រំដែន reserve។
- ការរក slot ម្តងតែម្តង៖ ព្រឹត្តការណ៍ completion ប្រើ `get_checked_mut` ម្តងតែម្តង ដើម្បីផ្ទៀងផ្ទាត់ generation និងយក slot ក្នុងពេលជាមួយគ្នា completion ដែលបានរំដោះ ឬផុតកាលកើត ត្រូវបោះចោលតែម្តង មិនរកតារាងម្តងទៀតទេ។
- ការពុតបែកសញ្ញាដោយសមកាលករណ៍៖ `LinuxFile`  និង `LinuxSock` ចែករំលែក `Rc<OwnedFd>` មួយស្លឹក ប្រតិបត្តិការ in-flight នីមួយៗមាន clone របស់វា `Drop` តាមរយៈ `file_drop` / `sock_drop` លើកចេញខ្លះ រំដោះដោយ cancel-safe លើ thread ដែលបានកីក មិនដាក់ task ចូល queue ទេ។
- ការវិញយក idle ដោយលក្ខខណ្ឌ៖ `has_dirty_reclaim` ត្រូវបានដាក់ true តែនៅពេល slab មាន page ដែលអាចវិញយកបាន បានចុះឈ្មោះ reclaim hook ឬ buffer ប្រមូលទុកលើសព្រំដែន reserve spin loop ដូច្នេះអាច block រហូតដល់គ្មានដែនកំណត់ ដោយមិន spin។
- ការកាត់បំណែក feature ដែល orthogonal៖ `uring`, `poll` និង `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` ម្តងៗ gate ដំណើរការ compile ដាច់ដោយឡែកពីគ្នា។ គោលដៅមិនមែន Linux compile ទៅជា empty lib, ធានាឱ្យ workspace ក្រើមអាចបញ្ចប់ cross-platform check។
- ការរកឃើញរឹង និងបរិយាកាស៖ ការរកឃើញតូប៉ូឡូស៊ីរួមអាន `cpu_capacity` របស់ CPU ដែលអនុញ្ញាតនីមួយៗក្នុងដំណើរកាត់តែមួយ ហើយ snapshot ផ្តល់ផ្ទាល់នូវការចាត់ថ្នាក់ Perf/Eff ចុងក្រោយ（បញ្ជី `/sys/devices/cpu_atom/cpus` និងតម្លៃ extreme របស់ `cpu_capacity` បើគ្មានព័ត៌មានទាំងពីរ ត្រូវចាត់ទុកជា Perf）；ម៉ូឌុល `tune` ពិនិត្យការកំណត់ប្រចាំ CPU តាមខ្សែបុព្វបុរសរបស់ `cpu.max` ក្នុង cgroup v2 របស់ process នេះ（ឬ `cpu.cfs_quota_us` ក្រោមការ mount `cpu,cpuacct` របស់ v1） ហើយកំណត់របៀបថាមពលទាបតាមកម្រិត platform ACPI ឬស្ថានភាពថ្ម；`ProfileEnv` ត្រូវបានរៀបចំដោយ builder ដំណើរការរបស់ `hio` ដោយផ្ទុកតែទំហំ page មូលដ្ឋាន និងការកំណត់ជាមុន ខណៈការកំណត់ប្រចាំ របៀបថាមពលទាប និង snapshot តូប៉ូឡូស៊ីត្រូវបានគណនាបម្លែងនៅពេលទាញយក `HardwareProfile`។ `probe_eff_cpu_li` ផ្តល់បញ្ជី core ប្រសិទ្ធភាពថាមពលក្នុងការរកឃើញតែមួយ ខណៈ `confine_eff_cpu` ដាក់កម្រិត worker ដែល block ក្នុងសំណុំនេះ；`bind_local_numa` កំណត់ `MPOL_PREFERRED` លើ node NUMA ដែលមាន core អនុញ្ញាតដំបូង ហើយអ្នកហៅដែលមានតូប៉ូឡូស៊ីស្រាប់ប្តូរមកប្រើ `bind_local_numa_node` ដើម្បីកំណត់ node ផ្ទាល់；បើ kernel មិនគាំទ្រ អាជ្ញាបណ្ណមិនគ្រប់ ឬ node ហួសព្រំដែន ត្រឡប់ `false` ដោយមិនបង្កកំហុស។
- Primitive ដែលចែករំដៅ Linux៖ topology, ពេលវេលា, កម្មវិធីសញ្ញា, ការសរសេរ directory បាច់, ការបង្កើត process, មាសធម្មន៍ចែករំដៅ, ការរើស file និង TLS ក្នុង kernel ត្រូវបាន implement ប្រមូលផ្តុំនៅ [hio_linux_sys](https://docs.rs/hio_linux_sys), crate នេះគ្រាន់តែ bind contracts និង re-export។

## ពិសេស gate

- លក្ខណៈសម្បត្តិស្តង់ដារ（`uring`、`poll`）៖ backend ពីរអាចជ្រើសរើស
- `uring`（រួមទាំងបើក `hio_uring`）៖ រង្វិលជុំប្រភេទ completion របស់ `io_uring` និង constant opcode របងរង្វិលជុំដើម `hio_uring`
- `poll`（រួមទាំងបើក `hio_epoll`）៖ រង្វិលជុំប្រភេទ ready របស់ `epoll`
- `net`（រួមទាំងបើក `hio_posix/net` និង `net` backend ពីរ）៖ `UnboundSock`、`LinuxSock`、`LinuxBufPool`、`LinuxManagedBuf`、`LinuxManagedBufRaw` ដែល backend ពីរចែករំលែករួមគ្នា；តារាង slot ឯកសារថេររបស់ `io_uring`
- `tcp`（រួមទាំងបើក `net`、`hio_posix/tcp` និង `tcp` backend ពីរ）៖ `TcpDriver`；ការគ្រប់គ្រងការទទួល packet តាមរង្វិល buffer របស់ `io_uring`（រួមទាំងបំពេញឡើងវិញពេល `ENOBUFS`）និង `SEND_ZC` ព្រមទាំងការបើកបរទទួល-ផ្ញើតាម ready event របស់ `epoll`
- `ktls`（រួមទាំងបើក `hio_linux_sys/ktls`）៖ ការដំឡើងគន្លឹះ `SOL_TLS` / `TCP_ULP`។ បើបើក `tcp` រួមគ្នា `LinuxSock` អនុវត្ត `AsKtlsFd` ហើយបើបើកលក្ខណៈនេះ `ktls_supported` រាយការណ៍លទ្ធផលរកឃើញ ចំណែក `install_ktls` ដំឡើងគន្លឹះទទួល-ផ្ញើតាមរយៈ `install_ktls_stream`
- `udp`（រួមទាំងបើក `net`、`hio_posix/udp` និងប្រព័ន្ធពីរខាងក្រោយ `udp` ទាំងពីរ）៖ `UdpDriver` ការទទួល-ផ្ញើជាបាច `set_ttl` / `dont_frag_ok` និងផ្លូវលឿន non-blocking burst។ `io_uring` មាន GSO/GRO ការបំបែក-បញ្ចូលបន្ថែម
- `uds`（រួមទាំងបើក `net`、`hio_posix/uds` និងប្រព័ន្ធពីរខាងក្រោយ `uds` ទាំងពីរ）៖ ការអនុវត្ត `UdsDriver` ផ្លូវ `AF_UNIX` និងការតភ្ជាប់អស៊ីនគ្នាសម្រាប់សូកែតអរូបី
- `fs`（រួមទាំងបើក `hio_posix/fs`、`hio_linux_sys/fs` និងប្រព័ន្ធពីរខាងក្រោយ `fs` ទាំងពីរ）៖ `LinuxFile` ការអាន-សរសេរតាមទីតាំងកំណត់របស់ `FsDriver` `O_DIRECT` `fsync`/`fdatasync` ការរក្សាទំហំជាមុន និងការគ្រប់គ្រងមាឌ
- `signal`（រួមទាំងបើក `hio_posix/signal`、`hio_linux_sys/signal` និងប្រព័ន្ធពីរខាងក្រោយ `signal` ទាំងពីរ）៖ `SignalDriver` និង `LinuxSignal`។ ប្រព័ន្ធពីរខាងក្រោយទាំងពីរចែករំលែក handler `sigaction` និង slot ពិពណ៌នាសម្រាប់ wake
- `shm`（រួមទាំងបើក `hio_linux_sys/shm` និងប្រព�
- `proc`（រួមទាំងបើក `hio_linux_sys/proc` ព្រមទាំង `proc` ផ្នែកខាងក្រោយទាំងពីរ）៖ `ProcSpawnDriver`、`proc_spawn` និង `proc_kill`
- `tty`（រួមទាំងបើក `hio_posix/tty` ព្រមទាំង `tty` ផ្នែកខាងក្រោយទាំងពីរ）៖ `TtyDriver` និង `PosixRawGuard`
- `watch`（រួមទាំងបើក `hio_linux_sys/watch` ព្រមទាំង `watch` ផ្នែកខាងក្រោយទាំងពីរ）៖ `WatchDriver`、ការស្តាប់ឌីរ៉ិចទូរី、ការរង់ចាំដំណើរការចេញ、ការរង់ចាំឌិសគ្រីបទ័រដើម ព្រមទាំង `LinuxMountWatch` / `LinuxMountWatchHandle`

ត្រូវការយ៉ាងតិច `uring` ឬ `poll` មួយ, មិនទៀងពេលនោះ Linux target compile នឹងបរាជ័យ។ ពេលបើក `fs` និង `tcp` ជាមួយគ្នា `LinuxDriver` implement បន្ថែម `SendFileDriver`៖ `io_uring` ប្រើ pipe pool `splice`, `epoll` ប្រើ `sendfile`។

## រចនាបទ file

crate នេះរក្សាតែការជ្រើសរើស backend និងកម្រិត handles portable, ការ implement វគ្គ event ទាំងពីរស្ថិតនៅក្នុង backend crate របស់វាផ្ទាល់។

- `src/lib.rs`: រៀបចំ module, ពិសេស gate និង crate root ព្រឹត្ត export។
- `src/tune.rs`៖ ប្រភេទ P/E core និងបញ្ជី core ប្រសិទ្ធភាពថាមពល, CPU quota របស់ cgroup, ស្ថានភាពថាមពលទាប និងការស្វែងរក NUMA local binding។
- `src/select/mod.rs`៖ ជម្រើស `LinuxBackend`、ការសាកល្បងម្តង、ការបញ្ជូនកិច្ចសន្យារវាង `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ព្រមទាំងការបញ្ជីដៃគ្រប់ប្រភេទ៖ ម៉ាក្រូប្រកាសដូចជា `forward!`、`forward_pair!`、`forward_async_triple!` បង្កើតការអនុវត្តការបញ្ជូនតាមប្រភេទបម្លែង។
- `src/select/cache.rs`៖ កាស្ស៊ីស្ថានភាពបីនៃភាពអាចប្រើបានរបស់ `io_uring` កម្រិតដំណើរការ（មិនទាន់ដឹង、អាចប្រើបាន、មិនអាចប្រើបាន）ស្នូលប្រតិបត្តិករនីមួយៗចែករំលែកសេចក្តីសន្និដ្ឋានពីការសាកល្បងតែមួយដូចគ្នា។
- `src/select/fut.rs`៖ បញ្ជូន future ដោយផ្ទាល់ទៅផ្នែកខាងក្រោយ មិនបង្កប់ក្នុងកូរ៉ូទីនមួយស្រទាប់ទៀត ដើម្បីលុបបំបាត់ការបោះឆ្នោតបន្ថែមមួយដង ព្រមទាំងម៉ាស៊ីនស្ថានភាពដែលធ្វើដដែលៗ។
- `src/select/net.rs`៖ `UnboundSock`、`LinuxSock`、`LinuxBufPool`、`LinuxManagedBuf` / `LinuxManagedBufRaw` ដែលផ្នែកខាងក្រោយទាំងពីរចែករំលែក ព្រមទាំងការដំឡើង `AsKtlsFd` របស់ `LinuxSock` តាមក្បាលចង្អុំ។
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`៖ ការផ្ទេរ contracts របស់ driver ផ្សេងៗតាម backend បច្ចុប្បន្នទៅ `io_uring` ឬ `epoll`។
- តូប៉ូឡូស៊ី នាឡិកា ម៉ាស៊ីនសញ្ញា ការស្កេនឌីរ៉ិចទូរីជាកញ្ចប់ ការបង្កើតប្រក្រតីបន្ត អង្គចងចាំចែករំលែក ការតាមដានឯកសារ និង TLS កម្រិតខឺណែល ត្រូវបានអនុវត្តដោយ hio_linux_sys ខណៈដែលឫស crate គ្រាន់តែនាំចេញឡើងវិញនូវ `LinuxTopo`、`LinuxClock`、`mono_now_ns`、`LinuxSignal`、`LinuxShm`、`LinuxDirWatch`、`LinuxMountWatch`、`LinuxMountWatchHandle` និងចំណុចប្រទាក់ kTLS។
- ការ implement បែបបញ្ចប់ `io_uring` (ABI ក្នុង kernel, ring, cancellation, ការកេងឃាតស្រឡះ, socket, buffer ring និង primitive របស់ file) ស្ថិតនៅ [hio_uring](https://docs.rs/hio_uring)។
- ការ implement បែបត្រៀមខ្លួន `epoll` ស្ថិតនៅ [hio_epoll](https://docs.rs/hio_epoll)។
- `examples/wake_cancel.rs`: cross-thread ដោះលែង, ជានិចរួម nop និង timeout buffer ត្រឡប់ បង្ហាញ។

## ប្រើប្រាស់ និង interface

ដើម ចាក់ ដ៏ពេញលេញខាងក្រោម ឆ្លើយតបនឹង `examples/wake_cancel.rs`:

```rust
//! ការកេងឃាតស្រឡះ mixed, ការធ្វើសកម្មភាពទទេអសំណាក់កាល និងការបញ្ជូន buffer ត្រឡប់ពេលហួសពេល លើវគ្គ event Linux មួយ។

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// វដ្ត io_uring។
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// បង្ហាញការដំណើរការ។
  pub fn run() -> io::Result<()> {
    // ការធ្វើសកម្មភាពទទេដើម និងទីតាំង timeout ស្ថិតនៅ backend បែបបញ្ចប់តែប៉ុណ្ណោះ។
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Thread ប្រព័ន្ធមានៗមិនរក្សា ring ទេ ដូច្នេះអាចបង្កើនរាប់ event តែប៉ុណ្ណោះ។
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // ការធ្វើសកម្មភាពទទេអសំណាក់កាលត្រូវបានបញ្ចប់តាមវគ្គដដែល។
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout រក្សា buffer រស់ ហើយបញ្ជូនត្រឡើងដដែលពេលដល់ពេល។
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### ការជ្រើសរើស backend

- `LinuxBackend::Auto` ស្វែងរកដោយស្វ័យប្រវែងតាមលក្ខណៈលើកតាំង៖ ប្រើ environment variable `HIO_LINUX_BACKEND` ជាលេខរៀងទីមួយ, រួចអាន `/proc/sys/kernel/io_uring_disabled`, ដូច្នេះ verify ដោយ `io_uring_setup` ពិតម្តង។ Ring ដែលបង្កើតបានជោគជ័យប្រើផ្ទាល់ មិនបង្កើត ring ស្វែងរកបន្ថែមទេ។
- `HIO_LINUX_BACKEND` ទទួល `auto`, `uring`, `io_uring`, `epoll` និង `poll`, តម្លៃផ្សេងៗបង្វិលត្រឡប់ `InvalidInput`។
- `LinuxDriver::with_backend` អាចបង្ខំ backend ដោយច្បាស់លាស់៖ ការស្នើសុំ backend ដែលមិនបាន compile បង្វិលត្រឡប់ `Unsupported`។
- `LinuxDriver::backend` បង្វិលត្រឡប់ `IoUring` ឬ `Epoll` ដែលបានប្រើជាពិតប្រាកដ។
- `LinuxPlatform::new_driver` មានន័យស្មើនឹង `LinuxDriver::new`, ប្រើរបៀបដោយស្វ័យប្រវែង។

### មូលដ្ឋាន driver និង cross-core ដោះលែង

- `LinuxPlatform` កសាង `Platform`, តាមរយៈ `new_driver` កើត `Rc<LinuxDriver>` ច្រានទៅ thread បច្ចុប្បន្ន និង `LinuxWake` ដែលអាចផ្ទេររវាង thread។
- `LinuxDriver` អនុវត្ត `IoDriver`（`submit_wait`、`flush_submit`、`reclaim_idle`、`has_dirty_reclaim`、`local_wake`）ហើយផ្តល់នូវ `cfg`、`live_slot_cnt`、`as_uring` និង `as_epoll`។ វិធីសាស្ត្រប្រភេទបញ្ចប់ និងវិធីសាស្ត្រសង្កេតវដ្ត（`nop`、`timeout_with_buf`、`submit_nop`、`submit_poll_in`、`take_slot_res`、`setup_flag`、`feat_flag`、`supports_op`、`ring_registered`、`no_iowait`、`live_page_cnt`、`msg_wake_cnt`、`event_wake_cnt`）ស្ថិតនៅក្នុងវដ្តជាក់លាក់ ដោយត្រូវហៅបន្ទាប់ពីទទួលបាន `UringDriver` តាមរយៈ `as_uring()`។
- `LinuxWake` implement `RemoteWake`, `wake` សម្រាប់ thread ធម្មតា, `wake_from_core` ពេល calling thread រក្សា driver ហើយទាំងពីរសុទ្ធ `io_uring` ប្រើ message ring ផ្ទាល់ជាលេខរៀងទីមួយ មិនទៀងពេលនោះវិលត្រឡប់ `eventfd`។

### ការកំណត់ទម្រង់សាងសង់ និងម៉ាស៊ីន

- `LinuxTopo` កសាង `Topology`, អាន system CPU, NUMA ក្នុង, ព្យាករណ៍ group និង cpuset/cgroup កំណត់ ហើយផ្ដល់ core affinity ច្រាន។
- `LinuxClock` កសាង `Clock`, `mono_now_ns` ត្រឡប់ monotonic វិនាសកិច្ច ពេលវេលា។
- `platform::IS_NATIVE` បង្ហាញថា build បច្ចុប្បន្ន មានគោលដៅ Linux កំណត់។

### បទព្រឹត្ត socket និង fixed file table

ត្រូវបើក `net` ពិសេស។

- `UnboundSock` ក្រុបរួម socket descriptor ដែលមិនទាន់ bind ទៅវគ្គ event ជាក់លាក់ណាមួយ (implement `AsRawFd` និង `AsFd`, `domain` / `sock_type` មើល protocol family និង type) អាច move ទៅ target core តាមរយៈ `sock_adopt`។
- `LinuxSock` រួមផ្តុំដោយ variant `io_uring` ឬ `epoll` ផ្តល់ `raw_fd`, `domain`, `sock_type` និង `detach_fd`៖ variant `io_uring` មាន index ទីតាំងឯកជន file `fixed_idx` បន្ថែម ដែល auto-deregister ទីតាំង និង close descriptor នៅពេល ownership រលាយ។
- `LinuxBufPool`、`LinuxManagedBuf` និង `LinuxManagedBufRaw` ផ្តល់នូវបំពង់ទទួលដែលគ្រប់គ្រងតាមអាស៊ីនបណ្តាញទំហំទំព័រ សង្កេត `buf_cap`、`buf_len`、`live_buf_cnt`、`live_arena_cnt`、`mapped_byte_cnt` ហើយអាច `alloc` ជួលមួយដោយផ្ទាល់（បង្ហាញ `IoResult`）។ នៅពេលបើក `tcp` ជាមួយគ្នា កំណែ `io_uring` មាន `pbuf_active`、`pbuf_inc` និង `enobuf_cnt` បន្ថែម ដោយការសង្កេតទាំងបីនេះបង្ហាញ `None` លើបំពង់របស់ `epoll`（ខាងក្រោយប្រភេទត្រៀមរួចមិនមាន provided buffer ring ទេ） ខណៈបំពង់ប្រភេទបញ្ចប់តែងតែបង្ហាញតម្លៃជាក់លាក់។ កំណែ `epoll` ជួលតាមតម្រូវការដ
- Backend ទាំងពីររបស់ `LinuxDriver` ទាំងពីរ implement `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` លើកតាំង)៖ ការតាមដានតារាង file ឯកជន (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) បង្វិលត្រឡប់ 0 ក្រោម `epoll`។

### TCP ផ្ទេរ និង kernel មកស្រមើលមកស្រមា

- បើក `tcp` ពិសេស ក្រោយ, `LinuxDriver` កសាង `TcpDriver`, រួម `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (គាំទ្រ TFO កត់សរសេរ), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` និង `tcp_shutdown`។
- នៅពេលបើក `tcp` និង `ktls` ជាមួយគ្នា ត្រូវនាំចេញថេរ `install_ktls_key`、`SOL_TLS`、`TCP_ULP`、`TLS_TX`/`TLS_RX`、`TLS_1_2_VERSION`/`TLS_1_3_VERSION`、`TLS_CIPHER_*` និងស៊េរីរចនាសម្ព័ន្ធ `TlsCryptoInfo`។ ការអនុវត្ត `AsKtlsFd` របស់ `LinuxSock` ប្រើ `ktls_supported` ដើម្បីរាយការណ៍លទ្ធផលកាស្សេរបស់ `probe_kernel_tls` ចំណែក `install_ktls` តាមរយៈ `install_ktls_stream` បដិសេធខ្សែដៃដែលមិនមែនជាប្រភេទហ្វ្លូ រួចចាក់បញ្ចូលសោស្នៀតទទួល-ផ្ញើ។

### UDP ប្រភេទរួម និង បំបែកកំណត់

ត្រូវបើក `udp` ពិសេស។

- `LinuxDriver` អនុវត្ត `UdpDriver` រួមមានកំណត់រចនាសម្ព័ន្ធស៊ីងគ្នា（`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`）ការទទួល-ផ្ញើមួយកញ្ចប់ និងជាក្រុមដោយអស៊ីងគ្នា（`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`）និងផ្លូវលឿនមិនរង់ចាំ（`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`）។
- ដែនកំណត់អតិបរមារបស់កញ្ចប់តែមួយត្រូវបានកំណត់ដោយសមត្ថភាពកញ្ចប់ ចំណែកដែនកំណត់អតិបរមានៃបន្ទុកកញ្ចប់តែមួយរបស់ GSO ត្រូវបានកំណត់តាមគ្រួសារពិធីការទៅជា 65507 បាយតសម្រាប់ IPv4 / 65487 បាយតសម្រាប់ IPv6 ដើម（ការសាកល្បង `gso_max_seg` បរាជ័យ ឬបន្ទាប់ពីបញ្ចុះកម្រិត វានឹងប្រគល់តម្លៃ 1）៖ ខឺណែលមិនគាំទ្រ `UDP_SEGMENT` ឬរាយការណ៍កំហុសលើសដែនកំណត់ វានឹងបំបែកដោយស្វ័យប្រវត្តិ ឬប្តូរទៅផ្លូវ `sendmmsg` ដើម្បីផ្ញើ។

### Unix ដូម socket

ត្រូវបើក `uds` ពិសេស។

- `LinuxDriver` កសាង `UdsDriver`, ផ្ដល់ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` និង `uds_shutdown`, គាំទ្រ path និង abstract namespace socket។

### File ប្រតិបត្តិការ និង zero-copy send

- ពេលបើក feature `fs` export `LinuxFile` (`raw_fd` និង `AsRawFd`) `LinuxDriver` implement `FsDriver` បើ `Cap::direct_io` គឺ true `file_open`, `file_read_at`, `file_write_at`, `file_sync` (ក្រោម `io_uring` `SyncMode::Data` និង `SyncMode::Barrier` ប្រើ `IORING_FSYNC_DATASYNC`, ក្រោម `epoll` ត្រូវគ្នានឹង `fdatasync`, `SyncMode::Full` ប្រើ `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` លើកតាំង ដូចជា `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`។
- ពេលបើក `fs` និង `tcp` ជាមួយគ្នា `LinuxDriver` implement `SendFileDriver::send_file_raw`៖ `io_uring` រក្សាទុក pipe ជាក្រុមក្នុង core ហើយផ្ទេរ file range ទៅ streaming socket ដោយអសំណាក់កាលតាមរយៈ `splice`, `epoll` ប្តូរប្រើ `sendfile(2)` បញ្ចប់ការផ្ញើ zero-copy ដូចគ្នា។
- `io_uring` គាំទ្រ fixed buffer៖ `register_buf_li` register `IORING_REGISTER_BUFFERS` តាមរយៈ `IoSliceRaw` list, `file_read_fixed_at` និង `file_write_fixed_at` ដើរតាម slot index ទៅ `READ_FIXED` / `WRITE_FIXED` កាត់ចំណាយ lock page រៀងរាល់ transfer៖ `unregister_buf_li` deregister ហើយពេល driver រលាយ ក៏ auto-deregister មុន close ring ដែរ។
- `register_buf_li` ជា method `unsafe`៖ ពេល register buffer address និង length ត្រូវរក្សាសុទ្ធ មិនអាច release ឬ reallocate បានទេ។ Backend `epoll` មិនមាន fixed buffer table register បង្វិលត្រឡប់ `Unsupported`, deregister ជា empty operation។

### មិនមែន Linux cross-build

ក្រោម target មិនមែន Linux មិន export driver, បណ្តាញ និង file type, ខ្លឹមសារ crate ទទេ ធានាឱ្យ workspace ក្រើមអាចបញ្ចប់ cross-platform compile និង check នៅ macOS, Windows ជាដើម។
