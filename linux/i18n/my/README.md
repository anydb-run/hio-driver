# hio_linux

hio runtime ၏ Linux backend၊ `io_uring` completion-based event loop နှင့် `epoll` readiness-based event loop များကို ပေးစွဲပြီး၊ single-core execution loop အတွက် topology detection, cross-thread wake, fixed file slot, TCP, kernel TLS, UDP batch processing နှင့် segment aggregation, Unix domain socket, file async primitive များကို ဖြည့်တင်ပေးသည်။

release build တစ်ခုသည် runtime environment အလိုက် backend ကို အလိုအလျောက်ရွေးချယ်သည်။ အသစ်သော kernel များသည် `io_uring` ကို အသုံးပြုပြီး၊ ခေတ်မရောက်သော kernel များ သို့မဟုတ် restricted container များမှာတော့ `epoll` သို့ fallback လုပ်သည်။ event loop နှစ်မျိုးစလုံးသည် public type set အတူတူ ရှိပြီး၊ `LinuxDriver` နှင့် handle တစ်ခုချင်းစီသည် compile-time backend enum ဖြစ်ကာ protocol layer သည် implementation အမှန်ကို သိစရာမလိုပါ။

completion-type kernel request များသည် return သည့်အထိ buffer နှင့် descriptor state ကို ထိန်းသိမ်းပြီး၊ general system thread များသည် ring မှာ မပါဝင်ပါ။ `hio_linux` သည် ring instance, in-flight slot နှင့် buffer pool ကို single work core တွင် pin လုပ်ထားပြီး၊ cross-thread wake handle `LinuxWake` ကိုသာ ချိတ်ဆက်ထားသည်။ wake သည် shared atomic wake flag ကို အလွယ်စီပြီး၊ same-process work core မှာ message ring ဖြင့် completion event ကို တိုက်ရိုက် ပို့ပေးနိုင်သည်။

## Key Features

- dual-backend auto-adaptation: `LinuxBackend` သည် auto, forced `io_uring`, forced `epoll` များကို ခွဲခြားသည်။ auto mode သည် process-level tri-state cache (unknown, available, unavailable) တွင် probe conclusion ကို သိမ်းဆည်းသည်။ unknown ဖြစ်နေစဉ် `io_uring_disabled` ကို အဆင့်အလိုက် စစ်ဆေးပြီး ring တည်ဆောက်ကာ၊ အောင်မြင်ပါက available ဟု မှတ်တမ်းပေးသည်၊ capability denial ဖြစ်ပါက unavailable ဟု မှတ်တမ်းပေးသည်။ available ဖြစ်နေပါက ring ကို တိုက်ရိုက် တည်ဆောက်ပြီး၊ runtime တွင် disable ဖြစ်ပါက unavailable ဟု ပြန်မှတ်သည်။ unavailable ဖြစ်နေပါက `epoll` ကို တိုက်ရိုက် အသုံးပြုသည်။ transient resource shortage ဖြစ်ပါက fallback သက်သက် ဖြစ်ပြီး cache ကို မပြောင်းလဲပါ။
- failure fallback: `io_uring_setup` မှ `ENOSYS`, `EPERM`, `EACCES` သို့မဟုတ် `EINVAL` ပြန်လည်လာပါက permanent unavailable ဟု မှတ်တမ်းပေးပြီး `epoll` သို့ ပြောင်းသည်။ `io_uring_disabled=2` စနစ်များသည် probe မလုပ်ပါ။ transient resource shortage အသက်အလွန် အခြား error များကို အတိုင်းအတာအတိုင်း ပြန်ပေးပြီး cache မသိမ်းပါ။
- cross-backend handle error immediate: `epoll` loop ၏ socket သို့မဟုတ် file ကို `io_uring` driver သို့ ပေးလျှင် `InvalidInput` ပြန်လည်လာပြီး၊ loop မှာ မပါဝင်သော descriptor များကို မထိတွေ့ပါ။
- Zero-wrapper kernel interfaces: submission queue entries၊ completion queue entries နှင့် shared ring heads များကို kernel ABI အရ byte-by-byte map လုပ်ထားပြီး၊ compile-time size နှင့် offset assertions မှ verify လုပ်သည်။ Third-party wrapper libraries မသုံးပါ။
- Progressive feature negotiation: ring initialization သည် kernel version support level အရ `EINVAL` flags ကို fallback လုပ်သည်။ Opcode probing နှင့် ring descriptor registration သည် best-effort ဖြင့် enable လုပ်ပြီး missing ဖြစ်ပါက generic path တွင် fallback လုပ်သည်။
- Hybrid cross-core wake-up: `LinuxWake` သည် awake flag၊ `eventfd` နှင့် target ring descriptor များကို hold လုပ်သည်။ Target core မ sleep ထားပါက system call မ trigger ဖြစ်စေဘဲ၊ cross worker core များအတွက် `IORING_OP_MSG_RING` zero-handle delivery ကို prioritize လုပ်ပြီး၊ ordinary threads သည် `eventfd` တွင် fallback လုပ်သည်။
- Async cancellation နှင့် orphan reclamation: `OpFuture` သည် in-flight state မ drop ဖြစ်ပါက buffer ownership ကို slot context သို့ transfer လုပ်ပြီး async cancellation ကို queue ထည့်သည်။ Kernel delayed return တို့နောက်တွင် buffer၊ buffer ring borrowed blocks သို့မဟုတ် new receive descriptors များကို release လုပ်သည်။
- တစ်ကြိမ်တည်း submit-wait: အသိပေး polling နှင့် stage submit တို့သည် `submit_and_wait(1, ...)` တစ်ခုတည်းဖြင့် kernel သို့ဝင်သွားပြီး၊ wait round တစ်ခုတွင် submit အတွက် syscall ထပ်ပေးစရာမလိုတော့ပါ။
- Scratch buffer ပြန်သုံးခြင်း: ရိုးရှင်းသော path open နှင့် သေးငယ်သော scatter-gather တို့သည် driver အတွင်း `ScratchPool` ကိုအတူသုံးပြီး၊ path buffer နှင့် `iovec` table တို့သည် round တိုင်းပြန်သုံးကာ၊ အားလပ်ချိန်တွင် retain limit အရ throttle လုပ်၍ reclaim လုပ်ပါသည်။
- Slot ရှာဖွေမှုတစ်ကြိမ်: completion event တစ်ခုအတွက် `get_checked_mut` တစ်ကြိမ်ဖြင့် generation စစ်ဆေးခြင်းနှင့် slot ရယူခြင်းတို့ကိုအတူလုပ်ပြီး၊ release သွားပြီးသော သို့မဟုတ် အသက်တမ်းပြီးသော completion တွေကိုတိုက်ရိုက်ပစ်ချကာ table ထပ်ရှာစရာမလိုပါ။
- Synchronous destruct: `LinuxFile` နှင့် `LinuxSock` တို့သည် single-core `Rc<OwnedFd>` ကိုဝေစပ်ပြီး၊ in-flight operation တစ်ခုချင်းစီတွင် clone ထားသည်။ `Drop` သည် default `file_drop` / `sock_drop` မှတစ်ဆင့် calling thread တွင် cancellation-safe ဖြစ်စွာ release လုပ်ပြီး၊ task တင်စရာမလိုပါ။
- Idle reclaim အခြေခံ: `has_dirty_reclaim` သည် slab တွင် reclaim လုပ်နိုင်သော page ရှိသောအခါ၊ reclaim hook ဖြည့်တင်ထားသောအခါ၊ သို့မဟုတ် stage buffer က retain limit ကျော်သွားသောအခါမှသာ true သတ်မှတ်ပြီး၊ idle loop သည် block လုပ်နိုင်သဖြင့် spin မလုပ်တော့ပါ။
- orthogonal feature slice: `uring`, `poll` နှင့် `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` တစ်ခုချင်းစီသည် independent compilation gate ဖြစ်သည်။ non-Linux target သည် empty library ဖြစ်ပြီး၊ upper workspace cross-platform check ကို ပြီးမြောက်စေသည်။
- နည်းပညာနှင့် ပတ်ဝန်းကျင် စစ်ဆေးခြင်း: မျှဝေ topology probe သည် အတူတစ်လှည့် တစ်ခါတွင် allow ချက်ရှိ CPU တစ်ခုစီ၏ `cpu_capacity` ကို ဖတ်ရှုသည်။ snapshot က Perf/Eff အကဏ္ဍ နောက်ဆုံးတရားဖြတ်ချက်ကို တိုက်ရိုက်ပေးသည် (`/sys/devices/cpu_atom/cpus` စာရင်းနှင့် `cpu_capacity` အမြင့်/အနိမ့်တန်ဖိုးများ၊ အချက်အလက် မရှိလျှင် Perf ဟု သတ်မှတ်သည်)။ `tune` မဏ္ဍပ်သည် ပရိုဆက်စ်၏ cgroup v2 `cpu.max` (သို့မဟုတ် v1 `cpu,cpuacct` mount အောက် `cpu.cfs_quota_us`) ancestor chain လမ်းကြောင်းအတိုင်း CPU quota ကို ဆုံးဖြတ်ပြီး၊ ACPI platform tier သို့မဟုတ် battery state မှ low power mode ကို ဆုံးဖြတ်သည်။ `ProfileEnv` ကို `hio` ၏ runtime builder မှ ချုပ်စီသွင်းပြီး၊ base page size နှင့် presets များသာ ပါဝင်သည်။ quota၊ low power၊ topology snapshot များကို `HardwareProfile` ကို မိတ္တူထုတ်ရာတွင် တွက်ချက်သည်။ `probe_eff_cpu_li` က တစ်ခါစစ်ဆေးမှုအတွင်း efficiency core စာရင်းကို ပေးပြီး၊ `confine_eff_cpu` က blocking worker ကို ထိုစုစည်းမှုထဲ ကန့်သတ်သည်၊ `bind_local_numa` က allow ချက်ရှိ ပထမ core ၏ NUMA node အတွက် `MPOL_PREFERRED` ကို သတ်မှတ်သည်။ topology ကို ပြင်ပမှသိပြီးသား caller များက `bind_local_numa_node` ဖြင့် node ကို တိုက်ရိုက်ခန့်မှန်းသည်။ kernel မပံ့ပိုးခြင်း၊ permission မလုံခြုံခြင်း သို့မဟုတ် node limit ကျော်သွားခြင်း ဖစ်လျှင် failure မဖြစ်ဘဲ `false` ကို ပြန်ပေးသည်။
- shared Linux primitive များ: topology, clock, signal engine, batch directory scan, process spawn, shared memory, file watch နှင့် kernel TLS များကို [hio_linux_sys](https://docs.rs/hio_linux_sys) မှာ central implementation လုပ်ပြီး၊ ဤ crate သည် contract binding နှင့် re-export သက်သက် ပြုလုပ်သည်။

## Feature Gates

- Default features (`uring`၊ `poll`): နှစ် backend ရွေးချယ်နိုင်သည်
- `uring` (အတူတကွ `hio_uring` ဖွင့်သည်): `io_uring` completion-driven loop နှင့် `hio_uring` raw ring opcode constants
- `poll` (အတူတကွ `hio_epoll` ဖွင့်သည်): `epoll` readiness-driven loop
- `net` (အတူတကွ `hio_posix/net`၊ နှစ် backend တွေ `net` ဖွင့်သည်): နှစ် backend တွေအတွက် မျှဝေသော `UnboundSock`၊ `LinuxSock`၊ `LinuxBufPool`၊ `LinuxManagedBuf`၊ `LinuxManagedBufRaw`။ `io_uring` fixed file slot table
- `tcp` (အတူတကွ `net`၊ `hio_posix/tcp`၊ နှစ် backend တွေ `tcp` ဖွင့်သည်): `TcpDriver`။ `io_uring` buffered ring managed receive (`ENOBUFS` re-fill ပါဝင်သည်) နှင့် `SEND_ZC`၊ `epoll` readiness-driven send/receive
- `ktls` (အတူတကွ `hio_linux_sys/ktls` ဖွင့်သည်): `SOL_TLS` / `TCP_ULP` key installation။ `tcp` ကိုလည်း ဖွင့်ထားလျှင် `LinuxSock` သည် `AsKtlsFd` ကို မိတ်ဆက်သည်။ ဤ feature ကို ဖွင့်ပြီးနောက် `ktls_supported` သည် probe ရလဒ်များကို ပြန်ပေးပြီး၊ `install_ktls` သည် `install_ktls_stream` ဖြင့် send/receive key များကို ထည့်သွင်းသည်။
- `udp` (အတူတကွ `net`၊ `hio_posix/udp`၊ နှစ် backend တွေ `udp` ဖွင့်သည်): `UdpDriver`၊ batch send/receive၊ `set_ttl` / `dont_frag_ok` နှင့် non-blocking burst fast path။ `io_uring` တွင် GSO/GRO segmentation aggregation ထပ်မံပါဝင်သည်။
- `uds` (အတူတကွ `net`၊ `hio_posix/uds`၊ နှစ် backend တွေ `uds` ဖွင့်သည်): `UdsDriver` implementation၊ `AF_UNIX` path နှင့် abstract socket async connection/receive
- `fs` (အတူတကွ `hio_posix/fs`၊ `hio_linux_sys/fs`၊ နှစ် backend တွေ `fs` ဖွင့်သည်): `LinuxFile`၊ `FsDriver` fixed-point read/write၊ `O_DIRECT`၊ `fsync`/`fdatasync`၊ pre-allocation နှင့် directory management
- `signal` (အတူတကွ `hio_posix/signal`၊ `hio_linux_sys/signal`၊ နှစ် backend တွေ `signal` ဖွင့်သည်): `SignalDriver`၊ `LinuxSignal`။ နှစ် backend တွေ `sigaction` handler နှင့် wake descriptor slot ကို မျှဝေသည်။
- `shm` (အတူတကွ `hio_linux_sys/shm`၊ နှစ် backend တွေ `shm` ဖွင့်သည်): `ShmDriver` နှင့် `LinuxShm`
- `proc` (အတူတကွ `hio_linux_sys/proc`၊ နှစ် backend တွေ `proc` ဖွင့်သည်): `ProcSpawnDriver`၊ `proc_spawn` နှင့် `proc_kill`
- `tty` (အတူတကွ `hio_posix/tty`၊ နှစ် backend တွေ `tty` ဖွင့်သည်): `TtyDriver` နှင့် `PosixRawGuard`
- `watch` (အတူတကွ `hio_linux_sys/watch`၊ နှစ် backend တွေ `watch` ဖွင့်သည်): `WatchDriver`၊ directory monitoring၊ process exit waiting၊ raw descriptor waiting နှင့် `LinuxMountWatch` / `LinuxMountWatchHandle`

`uring` သို့မဟုတ် `poll` အနည်းဆုံး တစ်ခု ရှိရမည်၊ အလွန် Linux target compilation မဖြစ်ရပါ။ `fs` နှင့် `tcp` နှစ်ခုလုံး enable မှာ `LinuxDriver` သည် `SendFileDriver` ကို ထပ်မံ implement လုပ်သည်: `io_uring` သည် pipe pool `splice` ကို အသုံးပြုပြီး၊ `epoll` သည် `sendfile` ကို အသုံးပြုသည်။

## File Layout

ဤ crate သည် backend selection နှင့် portable handle layer သက်သက် ထားရှိပြီး၊ event loop နှစ်မျိုး implementation များသည် backend crate များတွင် ရှိသည်။

- `src/lib.rs`: module organization၊ feature gating နှင့် crate root public exports။
- `src/tune.rs`: P/E core types နှင့် energy-efficient core list, cgroup CPU quota, low-power state နှင့် NUMA local binding probe။
- `src/select/mod.rs`: `LinuxBackend` selection၊ one-time probe၊ `LinuxDriver` / `LinuxWake` / `LinuxPlatform` နှင့် handle enum တစ်ခုစီ၏ contract forwarding။ `forward!`၊ `forward_pair!`၊ `forward_async_triple!` စသည်တို့ declarative macro များသည် variant ဖြင့် forwarding implementation များကို မိတ်ဆက်ပေးသည်။
- `src/select/cache.rs`: process-level `io_uring` availability three-state cache (unknown၊ available၊ unavailable)၊ worker core တစ်ခုစီသည် probe ရလဒ်တစ်ခုတည်းကို မျှဝေသည်။
- `src/select/fut.rs`: future ကို backend သို့ တိုက်ရိုက် submit လုပ်ပြီး coroutine တစ်လွှာ ပိုမထည့်ဘဲ၊ poll တစ်ကြိမ်ပို နှင့် state machine နှစ်ကြိမ် မဖစ်အောင် သတ်မှတ်သည်။
- `src/select/net.rs`: နှစ် backend တွေအတွက် မျှဝေသော `UnboundSock`၊ `LinuxSock`၊ `LinuxBufPool`၊ `LinuxManagedBuf` / `LinuxManagedBufRaw`၊ နှင့် `LinuxSock` ၏ `AsKtlsFd` key installation။
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: driver contract များကို current backend အလိုက် `io_uring` သို့မဟုတ် `epoll` သို့ forward လုပ်သည်။
- တိုပိုလိုဂျီ၊ နာရီ၊ အချက်ပြအင်ဂျင်၊ ဒိုင်ရက်တိုရီများကိုအစုလိုက်စကင်းန်းခြင်း၊ ပရိုဆက်စ်ခွဲထုတ်ခြင်း၊ မျှဝေသောမှတ်ဉာဏ်၊ ဖိုင်စောင့်ကြည့်ခြင်းနှင့် ကာနယ် TLS တို့ကို hio_linux_sys ဖြင့်အကောင်အထည်ဖော်ထားပြီး crate အမြစ်တွင် `LinuxTopo`၊ `LinuxClock`၊ `mono_now_ns`၊ `LinuxSignal`၊ `LinuxShm`၊ `LinuxDirWatch`၊ `LinuxMountWatch`၊ `LinuxMountWatchHandle` နှင့် kTLS အင်တာဖေ့စ်များကိုသာပြန်လည်တင်ပြထားသည်။
- `io_uring` completion-type implementation (kernel ABI, ring, cancel, wake, socket, buffer ring နှင့် file primitive များ) [hio_uring](https://docs.rs/hio_uring) တွင် ရှိသည်။
- `epoll` readiness-type implementation [hio_epoll](https://docs.rs/hio_epoll) တွင် ရှိသည်။
- `examples/wake_cancel.rs`: cross-thread wake-up၊ async no-op နှင့် timeout buffer return demo။

## အသုံးပြုမှုနှင့်အင်တာဖေ့စ်

အောက်ပါ complete runnable example သည် `examples/wake_cancel.rs` နှင့် correspond ဖြစ်သည်-

```rust
//! Linux event loop တစ်ခုတည်းပေါ်မှာ mixed wake, async nop နှင့် timeout buffer return။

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

  /// io_uring လှည့်ပတ်လု။
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// demo အစစ်ဆောင်ရွက်မည်။
  pub fn run() -> io::Result<()> {
    // raw nop နှင့် timeout slot သည် completion backend တွင်သာ ရှိသည်။
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // general system thread သည် ring မရှိ၊ ထို့ကြောင့် event count ကို တိုးသွင်းနိုင်သက်သက် ဖြစ်သည်။
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // async nop သည် loop တစ်ခုတည်းတို့ ပြီးစေသည်။
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // timeout သည် buffer ကို တစ်ချိန်တည်း အသက်ရှင်အောင် ထိန်းပြီး၊ deadline မှာ အတိုင်းအတာအတိုင်း ပြန်ပေးသည်။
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

### backend selection

- `LinuxBackend::Auto` သည် default auto-detect ဖြစ်သည်: environment variable `HIO_LINUX_BACKEND` ကို အလွယ်စီပြီး၊ `/proc/sys/kernel/io_uring_disabled` ကို ဆက်ဖတ်ကာ၊ နောက်ဆုံး တစ်ကြိမ်အစစ် `io_uring_setup` ဖြင့် verify လုပ်သည်။ အောင်မြင်စွာ တည်ဆောက်သော ring ကို တိုက်ရိုက် အသုံးပြုပြီး၊ probe ring ထပ်တည်ဆောက်ခြင်း မရှိပါ။
- `HIO_LINUX_BACKEND` သည် `auto`, `uring`, `io_uring`, `epoll` နှင့် `poll` ကို လက်ခံပြီး၊ အခြား value များသည် `InvalidInput` ပြန်လည်လက်ခံသည်။
- `LinuxDriver::with_backend` သည် backend ကို တိုက်ရိုက် force လုပ်နိုင်သည်။ compile မပြီးသော backend ကို တောင်းခံပါက `Unsupported` ပြန်လည်လက်ခံသည်။
- `LinuxDriver::backend` သည် အသုံးပြုနေသော `IoUring` သို့မဟုတ် `Epoll` ကို ပြန်လည်ပေးသည်။
- `LinuxPlatform::new_driver` သည် `LinuxDriver::new` နှင့် အတူတူ ဖြစ်ပြီး၊ auto mode ကို အသုံးပြုသည်။

### အခြေခံဒရိုင်ဗာနှင့်ကာချင်းချင်းနိုးဆော်ခြင်း

- `LinuxPlatform` သည် `Platform` ကို implement လုပ်ပြီး၊ `new_driver` မှတစ်ဆင့် current thread နှင့် bind လုပ်ထားသော `Rc<LinuxDriver>` နှင့် cross-thread passable `LinuxWake` ကို create လုပ်သည်။
- `LinuxDriver` သည် `IoDriver` ကိုအကောင်အထည်ဖော်ထားပြီး (`submit_wait`၊ `flush_submit`၊ `reclaim_idle`၊ `has_dirty_reclaim`၊ `local_wake`)၊ `cfg`၊ `live_slot_cnt`၊ `as_uring` နှင့် `as_epoll` တို့ကိုပံ့ပိုးပေးသည်။ ပြီးစီးမှုဆိုင်ရာနည်းလမ်းများနှင့်လှည့်ပတ်မှုလေ့လာစောင့်ကြည့်နည်းလမ်းများ (`nop`၊ `timeout_with_buf`၊ `submit_nop`၊ `submit_poll_in`၊ `take_slot_res`၊ `setup_flag`၊ `feat_flag`၊ `supports_op`၊ `ring_registered`၊ `no_iowait`၊ `live_page_cnt`၊ `msg_wake_cnt`၊ `event_wake_cnt`) သည်အသေးစိတ်လှည့်ပတ်လုများနှင့်သက်ဆိုင်ပြီး `as_uring()` ဖြင့် `UringDriver` ကိုရရှိပြီးနောက်ခေါ်ဆိုအသုံးပြုသည်။
- `LinuxWake` သည် `RemoteWake` implement လုပ်ပြီး၊ `wake` သည် general thread အတွက် ဖြစ်ကာ၊ `wake_from_core` သည် calling thread မှာ driver ရှိပြီး နှစ်အစားလုံး `io_uring` ဖြစ်ပါက message ring direct delivery ကို အလွယ်စီပြီး၊ အလွန် `eventfd` သို့ fallback လုပ်သည်။

### တိုပိုလိုဂျီရှာဖွေခြင်းနှင့်နာရီ

- `LinuxTopo` သည် `Topology` ကို implement လုပ်ပြီး၊ system CPUs၊ NUMA nodes၊ hyperthreading groups နှင့် cpuset/cgroup limits များကို read လုပ်ကာ core affinity binding ကို provide လုပ်သည်။
- `LinuxClock` သည် `Clock` ကို implement လုပ်ပြီး၊ `mono_now_ns` သည် monotonic nanosecond timestamp ကို return လုပ်သည်။
- `platform::IS_NATIVE` သည် current build သည် Linux platform အတွက်ဖြစ်ခြင်းမဟုတ်ခြင်းကို indicate လုပ်သည်။

### ယေဘုယျဆိုက်ကက်များနှင့်ပုံသေဖိုင်ဇယား

`net` feature ကို enable လုပ်ရန်လိုသည်။

- `UnboundSock` သည် event loop သို့ ချိတ်ဆက်မသေးသော socket descriptor ကို wrap လုပ်ပြီး (`AsRawFd` နှင့် `AsFd` implement လုပ်ကာ၊ `domain` / `sock_type` မှ protocol family နှင့် type ကို ကြည့်နိုင်သည်)၊ `sock_adopt` ဖြင့် target core သို့ migrate လုပ်နိုင်သည်။
- `LinuxSock` သည် `io_uring` သို့မဟုတ် `epoll` variant မှာ ပေါင်းစပ်ပြီး၊ `raw_fd`, `domain`, `sock_type` နှင့် `detach_fd` ကို ပေးစွဲသည်။ `io_uring` variant တွင် fixed file slot index `fixed_idx` အားလွန်ရှိပြီး၊ ownership destruct တွင် slot ကို အလိုအလျောက် unregister လုပ်ကာ descriptor ကို ပိတ်သည်။
- `LinuxBufPool`၊ `LinuxManagedBuf` နှင့် `LinuxManagedBufRaw` တို့သည်စာမျက်နှာအခြေပြုအင်အားကွင်းဖြင့်စီမံထားသောလက်ခံရရှိမှုဘက်ဖာများကိုပံ့ပိုးပေးပြီး `buf_cap`၊ `buf_len`၊ `live_buf_cnt`၊ `live_arena_cnt`၊ `mapped_byte_cnt` တို့ကိုလေ့လာစောင့်ကြည့်နိုင်သည်။ ထို့ပြင် `alloc` ဖြင့်ဘက်တစ်ခုကိုတိုက်ရိုက်ငှားရမ်းနိုင်ပြီး (`IoResult` ပြန်လည်ပေးသည်)။ `tcp` နှင့်အတူဖွင့်ထားသောအခါ `io_uring` ကွဲပြားမှုတွင် `pbuf_active`၊ `pbuf_inc` နှင့် `enobuf_cnt` တို့လည်းရှိသည်။ ဤလေ့လာစောင့်ကြည့်မှုသုံးခုသည် `epoll` ၏ဘက်အစုပေါ်တွင် `None` ကိုပြန်လည်ပေးသည် (ပြင်ဆင်ပြီးသားနောက်ခံစနစ်တွင် provided buffer ring မရှိသဖြင့်)။ ပြီးစီးမှုအစုများမှာမူတိကျသောတန်ဖိုးများကိုအမြဲပြန်လည်ပေးသည်။ `epoll` ကွဲပြားမှုသည်ကာနယ်၏ဘိုက်အချက်ပြမှုအရလိုအပ်သလိုငှားရမ်းအသုံးပြုသည်။
- `LinuxDriver` ၏ backend နှစ်ခုလုံးသည် `NetDriver` implement လုပ်သည် (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`)။ fixed file table observation (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) သည် `epoll` တွင် zero ပြန်လည်လက်ခံသည်။

### TCP ပို့ဆောင်မှုနှင့်ကာနယ်အချုပ်ခြယ်မှု

- `tcp` feature ကို enable လုပ်ပြီးနောက် `LinuxDriver` သည် `TcpDriver` ကို implement လုပ်ပြီး၊ `tcp_bind`၊ `tcp_listen`၊ `tcp_local_addr`၊ `tcp_peer_addr`၊ `tcp_set_nodelay`၊ `tcp_accept_unbound`၊ `tcp_connect`၊ `tcp_connect_with` (TFO connection ကို support လုပ်သည်)၊ `tcp_recv`၊ `tcp_recv_managed`၊ `tcp_recv_vec`၊ `tcp_send`၊ `tcp_send_zc`၊ `tcp_send_vec` နှင့် `tcp_shutdown` များကို cover လုပ်သည်။
- `tcp` နှင့် `ktls` နှစ်ခုစလုံးကိုတစ်ပြိုင်နက်ဖွင့်ထားသည့်အခါ `install_ktls_key`၊ `SOL_TLS`၊ `TCP_ULP`၊ `TLS_TX`/`TLS_RX`၊ `TLS_1_2_VERSION`/`TLS_1_3_VERSION`၊ `TLS_CIPHER_*` ကိန်းသေများနှင့် `TlsCryptoInfo` အစဉ်အစဉ်ဖွဲ့စည်းပုံများကိုတင်ပြထားသည်။ `LinuxSock` ၏ `AsKtlsFd` အကောင်အထည်ဖော်မှုသည် `probe_kernel_tls` ၏ကက်ရှ်ရလဒ်ကို `ktls_supported` ဖြင့်အစီရင်ခံပြီး `install_ktls` သည် `install_ktls_stream` မှတစ်ဆင့်စီးဆင်းမှုမဟုတ်သော handle များကိုငြင်းပယ်ပြီးနောက်လွှဲပို့မှုနှင့်လက်ခံမှုသော့ချက်များကိုထည့်သွင်းသည်။

### UDP အစုလိုက်ကိုင်တွယ်မှုနှင့်အစိတ်အပိုင်းများပေါင်းစည်းခြင်း

`udp` feature ကို enable လုပ်ရန်လိုသည်။

- `LinuxDriver` သည် `UdpDriver` ကိုအကောင်အထည်ဖော်ထားပြီးချိန်ညှိမှုဆိုင်ရာကိန်းရှင်များ (`udp_bind`၊ `udp_connect`၊ `udp_local_addr`၊ `set_gro`၊ `gso_max_seg`၊ `set_tos_ecn`၊ `set_ttl`၊ `dont_frag_ok`)၊ အဆင့်မတူသောပက်ကက်တစ်ခုချင်းနှင့်အစုလိုက်လက်ခံရရှိခြင်း/ပို့ဆောင်ခြင်း (`udp_recv_from`၊ `udp_send_to`၊ `udp_recv_batch`၊ `udp_send_batch`၊ `udp_send_gso`)၊ ထို့ပြင်အတားအဆီးမရှိသောလျင်မြန်သည့်လမ်းကြောင်းများ (`try_recv_from`၊ `try_send_to`၊ `try_recv_batch`၊ `try_send_batch`၊ `try_send_gso`) ပါဝင်သည်။
- အစုတစ်ခု၏အမြင့်ဆုံးအရွယ်အစားကိုအစု၏စွမ်းဆောင်ရည်ကသတ်မှတ်သည်။ GSO ပက်ကက်တစ်ခု၏အမြင့်ဆုံးပို့ဆောင်မှုအရွယ်အစားမှာပရိုတိုကောမျိုးနွယ်အလိုက် IPv4 65507 ဘိုက် / မူလ IPv6 65487 ဘိုက်အထိလျော့ကျသွားသည် (`gso_max_seg` စစ်ဆေးမှုမအောင်မြင်ခြင်းသို့မဟုတ်အဆင့်လျှော့ချခံရပါက 1 ကိုပြန်လည်ပေးသည်)။ ကာနယ်က `UDP_SEGMENT` ကိုမပံ့ပိုးခြင်းသို့မဟုတ်အရွယ်အစားကျော်လွန်သဖြင့်အမှားပြန်လာပါကအလိုအလျောက်ခွဲခြားခြင်းသို့မဟုတ် `sendmmsg` လမ်းကြောင်းသို့ပြောင်းလဲပို့ဆောင်သည်။

### Unix Domain Sockets

`uds` feature ကို enable လုပ်ရန်လိုသည်။

- `LinuxDriver` သည် `UdsDriver` ကို implement လုပ်ပြီး၊ `uds_bind`၊ `uds_listen`၊ `uds_accept_unbound`၊ `uds_connect`၊ `uds_recv`၊ `uds_send` နှင့် `uds_shutdown` များကို provide လုပ်ကာ， path နှင့် abstract namespace sockets များကို support လုပ်သည်။

### ဖိုင်လုပ်ဆောင်မှုများနှင့်ဘိုက်ကူးယူမှုမရှိသောပို့ဆောင်မှု

- `fs` feature enable မှာ `LinuxFile` (`raw_fd` နှင့် `AsRawFd`) export လုပ်ပြီး၊ `LinuxDriver` သည် `FsDriver` implement လုပ်သည်။ `Cap::direct_io` တွင် true၊ `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` တွင် `SyncMode::Data` နှင့် `SyncMode::Barrier` သည် `IORING_FSYNC_DATASYNC` အသုံးပြုပြီး၊ `epoll` တွင် `fdatasync` နှင့် တူစွာ၊ `SyncMode::Full` သည် `fsync` အသုံးပြုသည်)၊ `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop` နှင့် `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`။
- `fs` နှင့် `tcp` နှစ်ခုလုံး enable မှာ `LinuxDriver` သည် `SendFileDriver::send_file_raw` implement လုပ်သည်: `io_uring` သည် core မှာ paired pipe များကို cache လုပ်ပြီး `splice` ဖင့် file range ကို stream socket သို့ async ပြောင်းရွှေ့ကာ၊ `epoll` သည် `sendfile(2)` ဖင့် အတူတူ zero-copy send လုပ်သည်။
- `io_uring` သည် fixed buffer ကို အားမာသည်: `register_buf_li` သည် `IoSliceRaw` list ဖင့် `IORING_REGISTER_BUFFERS` ကို register လုပ်ပြီး၊ `file_read_fixed_at` နှင့် `file_write_fixed_at` သည် slot index ဖင့် `READ_FIXED` / `WRITE_FIXED` အသုံးပြုကာ၊ transfer တစ်ခါတိုင်း page lock overhead ကို ဖယ်ရှားပေးသည်။ `unregister_buf_li` သည် unregister လုပ်ပြီး၊ driver destruct တွင် ring ပိတ်ပြီး မျှတ၍ auto-unregister လုပ်သည်။
- `register_buf_li` သည် `unsafe` method ဖြစ်သည်: registration စဉ် buffer address နှင့် length သည် တစ်ချိန်တည်း valid ဖြစ်ရမည်၊ free သို့မဟုတ် reallocate မဖြစ်ရပါ။ `epoll` backend တွင် fixed buffer table မရှိ၊ registration သည် `Unsupported` ပြန်လည်လက်ခံပြီး၊ unregistration သည် no-op ဖြစ်သည်။

### Linux မဟုတ်သောစနစ်များအတွက်ခရော့စ်ဘီးလ်ခြင်း

non-Linux target တွင် driver, network နှင့် file type များ export မလုပ်ပြီး၊ crate body သည် တစ်ခုမှ မရှိ၊ upper workspace သည် macOS, Windows စသည့် environment တွင် cross-platform compilation နှင့် check ကို ပြီးမြောက်စေသည်။
