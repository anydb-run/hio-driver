# hio_linux

hio runtime හි Linux backend, `io_uring` completion-type event loop සහ `epoll` readiness-type event loop දෙකම සපයා, single-core execution loop එකට topology detection, cross-thread wakeup, fixed file slots, TCP, kernel TLS, UDP batching සහ segment aggregation, Unix domain sockets සහ file async primitives පරිච්ඡේද කරයි.

Release එකක් runtime environment එකට අනුව backend එක ස්වයංක්‍රීයව තෝරා ගනී: නව kernel `io_uring` ගනී, පැරණි kernel හෝ restricted containers `epoll` වෙත පසුබටයි. event loop දෙකටම shared public types set එකක් ඇත; `LinuxDriver` සහ handle එකින් එක compile-time backend enum වන අතර, protocol layer එකට actual implementation දැනගැනීම අවශ්‍ය නොවේ.

Completion-type kernel request එක return වීමට පෙර buffer සහ description state පවත්වා ගනී, normal system threads ring එකකට අයත් නොවේ. `hio_linux` ring instances, in-flight slots සහ buffer pools එකම worker core එකකට pin කරයි, cross-thread share කරන්නේ `LinuxWake` wakeup handle එක පමණි; wakeup shared atomic awake flag ඉහළින්ම ගෙන යයි, same-process worker cores message ring හරහා completion events සෘජුව post කළ හැක.

## න්‍යායාත්මක ලක්ෂණ

- Dual-backend auto-adaptation: `LinuxBackend` auto, forced `io_uring` සහ forced `epoll` අදුරු කරයි; auto mode detection conclusion එක process-level tri-state cache එකේ (unknown, available, unavailable) ගබඩා කරයි. Unknown විට මුලින්ම `io_uring_disabled` පරීක්ෂා කර නැවත actual ring build කරයි, සාර්ථක නම් available ලෙස සටහන් කරයි, capability denial නම් unavailable ලෙස සටහන් කරයි; available විට සෘජුව ring build කරයි, runtime වේලාවේ disable වුණා නම් unavailable ලෙස වෙනස් කරයි; unavailable විට සෘජුව `epoll` භාවිතා කරයි. Transient resource shortage පමණක් fallback කරයි, cache එක වෙනස් නොකරයි.
- Failure fallback: `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` හෝ `EINVAL` return කරන විට permanently unavailable ලෙස සටහන් කර `epoll` වෙත මාරු වේ; `io_uring_disabled=2` systems probe කරන්න නැත. Transient shortage එකට වෙනත් errors original state එකෙන් upload කර cache කරන්න නැත.
- Handles cross-backend immediate error: `epoll` loop එකේ socket හෝ file එක `io_uring` driver එකට දුන්නා `InvalidInput` ලැබේ, එම loop එකට අයත් නොවන descriptor වලට ස්පර්ශ නොකරයි.
- Zero-encapsulation kernel interfaces: submission queue items, completion queue items & shared ring headers kernel ABI byte-by-byte map වේ, compile-time size & offset assertions මගින් validate කරයි, third-party encapsulation libraries භාවිතා නොකරයි.
- Progressive feature negotiation: ring initialization kernel version support level අනුව `EINVAL` flags ට fall back කරයි, opcode probing & ring descriptor registration best-effort enable කර, absent විට generic path වෙත fall back කරයි.
- Hybrid cross-core wakeup: `LinuxWake` wake flag, `eventfd` & target ring descriptor hold කරයි; target core sleep වී නොමැති විට system call trigger නොවේ, cross worker cores priority `IORING_OP_MSG_RING` zero-handle delivery වෙත යයි, regular threads `eventfd` වෙත fall back කරයි.
- Async cancellation & orphan reclamation: `OpFuture` in-flight state discard වූ විට buffer ownership slot context වෙත transfer කර, async cancellation queue කරයි; kernel delayed return හින්තුව buffer, buffer ring borrowed blocks හෝ new receive descriptors release කරයි.
- තනි submit wait: wake polling සහ staged submissions එකම `submit_and_wait(1, ...)` හරහා kernel එකට ඇතුළු වේ; wait round මත submission සඳහා අමතර syscall එකක් ගෙවනු ලබන්නේ නැත.
- භාවිත buffer නැවත භාවිතය: short-path open සහ small scatter-gather driver තුළ ඇති `ScratchPool` එක පවරා ගනී; path buffer සහ `iovec` table round අනුව reuse වන අතර, idle විට retain limit අනුව throttle reclaim කරයි.
- තනි slot lookup: completion event `get_checked_mut` එකක් භාවිතයෙන් generation සහ slot එකම validate කරයි; released හෝ expired completion සෘජුවම ඉවත් කරනු ලබන අතර, table lookup නැවත නොකරයි.
- Synchronous destructor: `LinuxFile` සහ `LinuxSock` single-core `Rc<OwnedFd>` එක සංවේශ කර ගනී, in-flight operations එකක් එක් clone එකක් රැක ගනී; `Drop` default `file_drop` / `sock_drop` හරහා calling thread එකේ cancellation-safe ලෙස release කරන අතර, task queueing නොකරයි.
- Conditional idle reclaim: `has_dirty_reclaim` slab එකේ reclaimable pages හමු වූ විට, reclaim hook register වී ඇති විට, හෝ staged buffer retain limit ඉක්මවා ගිය විටත් තවම true ලෙස සකසයි; idle loop එක infinite block කළ හැකි අතර idle spin නොකරයි.
- Orthogonal feature slices: `uring`, `poll` සහ `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` එකින් එක independently gated compilation; non-Linux targets empty library ලෙස compile වන අතර, upper workspace cross-platform checks සම්පූර්ණ කළ හැක.
- ද්‍රව්‍ය හා පරිසර අනාවරණය: සමවිභාජන topology අනාවරණය එකම traversal එකකින් allow කර ඇති සෑම CPU එකක `cpu_capacity` කියවයි; snapshot එකෙන් Perf/Eff වර්ගීකරණය සෘජුවම ලැබේ (`/sys/devices/cpu_atom/cpus` ලැයිස්තුව හා `cpu_capacity` උපරිම/අවම අගයන්, දෙකම තොදක් නොමි නම් Perf ලෙස සලකයි); `tune` module එක මෙම process එකේ cgroup v2 `cpu.max` (හෝ v1 `cpu,cpuacct` mount යට `cpu.cfs_quota_us`) ancestor chain මත CPU quota නිර්ණය කරයි; ACPI platform tier හෝ battery status එකෙන් low-power mode නිර්ණය කරයි; `ProfileEnv` එක `hio` හි runtime builder එකෙන් සංග්‍රහ කරන අතර basic page size හා presets මිද්දම් අදාළ වන අතර, quota/low-power/topology snapshot වර `HardwareProfile` derive කරන විට convert කරයි. `probe_eff_cpu_li` එකම probe එක තුළ energy-efficient core ලැයිස්තුව දේ; `confine_eff_cpu` blocking worker වර එම සංයුතියට සීමා කරයි; `bind_local_numa` පළමු allow core එකේ NUMA node එකට `MPOL_PREFERRED` set කරයි; topology දැනටමත් maintain කරන caller වර `bind_local_numa_node` භාවිතයෙන් node එක සෘජුවම නිවසින හැකිය; kernel support නොමි, permission ප්‍රමාණයක් නොමි හෝ node boundary ඉක්මවුම් විට `false` return කරයි, fail වන්නේ නැත.
- Shared Linux primitives: topology, clock, signal engine, batch directory scanning, process spawn, shared memory, file watching සහ kernel TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) හි සමස්තයෙන්ම implement කර ඇති අතර, මෙම crate contract binding සහ re-export පමණක් කරයි.

## Feature Gating

- අභ්‍යන්තර features (`uring`, `poll`): ද්වි-backend වර තෝරා ගත හැක
- `uring` (එකවර `hio_uring` විවෘතයි): `io_uring` completion-type loop හා `hio_uring` හි raw ring opcode constants
- `poll` (එකවර `hio_epoll` විවෘතයි): `epoll` readiness-type loop
- `net` (එකවර `hio_posix/net` හා ද්වි-backend `net` විවෘතයි): ද්වි-backend වර සමවිභාජන `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring` fixed file slot table
- `tcp` (එකවර `net`, `hio_posix/tcp` හා ද්වි-backend `tcp` විවෘතයි): `TcpDriver`; `io_uring` buffer-ring managed receive (සමඟ `ENOBUFS` re-supply) හා `SEND_ZC`, `epoll` readiness-driven send/receive
- `ktls` (එකවර `hio_linux_sys/ktls` විවෘතයි): `SOL_TLS` / `TCP_ULP` key installation; `tcp` එකවර විවෘත නම් `LinuxSock` `AsKtlsFd` implement කරයි, මෙම feature විවෘත කළ පසු `ktls_supported` probe එන ප්‍රතිඵලය වාර්තා කරයි, `install_ktls` `install_ktls_stream` හරහා send/receive keys ස්ථාපනය කරයි
- `udp` (එකවර `net`, `hio_posix/udp` හා ද්වි-backend `udp` විවෘතයි): `UdpDriver`, batch send/receive, `set_ttl` / `dont_frag_ok` හා non-blocking burst fast path; `io_uring` හි GSO/GRO segmentation aggregation වර්ධිත
- `uds` (එකවර `net`, `hio_posix/uds` හා ද්වි-backend `uds` විවෘතයි): `UdsDriver` implementation, `AF_UNIX` path හා abstract socket async connect/send/receive
- `fs` (එකවර `hio_posix/fs`, `hio_linux_sys/fs` හා ද්වි-backend `fs` විවෘතයි): `LinuxFile`, `FsDriver` fixed-point read/write, `O_DIRECT`, `fsync`/`fdatasync`, pre-allocation හා directory management
- `signal` (එකවර `hio_posix/signal`, `hio_linux_sys/signal` හා ද්වි-backend `signal` විවෘතයි): `SignalDriver`, `LinuxSignal`; ද්වි-backend වර සමවිභාජන `sigaction` handler හා wake descriptor slot
- `shm` (එකවර `hio_linux_sys/shm` හා ද්වි-backend `shm` විවෘතයි): `ShmDriver` හා `LinuxShm`
- `proc` (එකවර `hio_linux_sys/proc` හා ද්වි-backend `proc` විවෘතයි): `ProcSpawnDriver`, `proc_spawn` හා `proc_kill`
- `tty` (එකවර `hio_posix/tty` හා ද්වි-backend `tty` විවෘතයි): `TtyDriver` හා `PosixRawGuard`
- `watch` (එකවර `hio_linux_sys/watch` හා ද්වි-backend `watch` විවෘතයි): `WatchDriver`, directory watch, process exit wait, raw descriptor wait හා `LinuxMountWatch` / `LinuxMountWatchHandle`

`uring` හෝ `poll` කමෙන් අවම එකක් අවශ්‍ය, නැතහොත් Linux target compilation fail වේ. `fs` සහ `tcp` දෙකම enable වන විට, `LinuxDriver` අමතරව `SendFileDriver` implement කරයි: `io_uring` pipe pool `splice` භාවිතා කරයි, `epoll` `sendfile` භාවිතා කරයි.

## File Layout

මෙම crate backend selection සහ portable handle layer පමණක් maintain කරන අතර, event loop දෙකේ implementations backend crates වලදී පවතී.

- `src/lib.rs`: module organization, feature gating හා crate root public exports.
- `src/tune.rs`: P/E core types සහ energy-efficiency core list, cgroup CPU quota, low-power state සහ NUMA local binding detection.
- `src/select/mod.rs`: `LinuxBackend` selection, one-time probe, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` හා සෑම handle enum එකෙහි contract forwarding; `forward!`, `forward_pair!`, `forward_async_triple!` ආදී declarative macros variant එකක් අනුව forwarding implementations generate කරයි.
- `src/select/cache.rs`: process-level `io_uring` availability tri-state cache (unknown, available, unavailable), සෑම worker core එකම එකම probe එන conclusion එක බෙදාගනී.
- `src/select/fut.rs`: backend එකට සෘජුව future inject කරයි, coroutine wrapper එකක් නොයෙදයි, additional poll cycle එක හා duplicate state machine එක වැලැක්වේ.
- `src/select/net.rs`: ද්වි-backend වර සමවිභාජන `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw`, සහ `LinuxSock` හි `AsKtlsFd` key-based installation.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: driver contracts current backend අනුව `io_uring` හෝ `epoll` වෙත forward කරයි.
- ටොපොලොජි, ක්ලොක්, සංඥා එන්ජිම, සමූහ නාමාවලි ස්කෑන්, ප්‍රොසෙස් ව්‍යුත්පන්නය, බෙදාගත් මතකය, ගොනු නිරීක්ෂණය සහ කර්නල් TLS යනාදිය hio_linux_sys මඟින් ක්‍රියාත්මක කෙරේ; crate මූලයෙන් `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` සහ kTLS අතුරුමුහුණත් පමණක් නැවත ආනයනය කෙරේ.
- `io_uring` completion-type implementation (kernel ABI, ring, cancellation, wakeup, sockets, buffer ring සහ file primitives) [hio_uring](https://docs.rs/hio_uring) වල පවතී.
- `epoll` readiness-type implementation [hio_epoll](https://docs.rs/hio_epoll) වල පවතී.
- `examples/wake_cancel.rs`: ත්‍රෙඩ් අතර අවදි කිරීම, අසමකාලීන හිස් ක්‍රියා සහ කාලසීමා කල්මරා ප්‍රතිපාප ආපසු භාරදීම පෙන්වා දෙයි.

## භාවිතය සහ අතුරුමුහුණත්

පහත complete runnable example `examples/wake_cancel.rs` ට correspondence වේ:

```rust
//! Single Linux event loop එකක hybrid wakeup, async nop සහ timeout buffer return.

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

  /// io_uring චක්‍රය.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Run demo.
  pub fn run() -> io::Result<()> {
    // Raw nop සහ timeout slots completion-type backend හි පමණක් පවතී.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Normal system threads ring hold නොකරන නිසා event count increase පමණක් සිදු කරයි.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Async nop same loop හරහා complete වේ.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout buffer alive තබා, expiry දැන original state එකෙන් return කරයි.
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

### Backend selection

- `LinuxBackend::Auto` default auto detection: environment variable `HIO_LINUX_BACKEND` priority, next `/proc/sys/kernel/io_uring_disabled` කියවයි, අවසානයේ actual `io_uring_setup` verification; successfully built ring directly used, additional detection ring නොනිර්මාණයයි.
- `HIO_LINUX_BACKEND` `auto`, `uring`, `io_uring`, `epoll` සහ `poll` accept කරයි, වෙනත් values `InvalidInput` return කරයි.
- `LinuxDriver::with_backend` explicit backend force කරයි; compiled-out backend request `Unsupported` return කරයි.
- `LinuxDriver::backend` actual `IoUring` හෝ `Epoll` return කරයි.
- `LinuxPlatform::new_driver` `LinuxDriver::new` හි සමාන, auto mode භාවිතා කරයි.

### මූලික ධාවක සහ අන්තර්-කෝර් අවදි කිරීම

- `LinuxPlatform` `Platform` implement කර, `new_driver` තුළින් current thread ට bound `Rc<LinuxDriver>` & thread-cross passable `LinuxWake` create කරයි.
- `LinuxDriver` මඟින් `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) ක්‍රියාත්මක කරන අතර `cfg`, `live_slot_cnt`, `as_uring` සහ `as_epoll` ද සපයයි. සම්පූර්ණකරණ ක්‍රම සහ චක්‍ර නිරීක්ෂණ ක්‍රම (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) නිශ්චිත චක්‍රවලට අයත් වන අතර, `as_uring()` මඟින් `UringDriver` ලබාගත් පසු ඒවා කැඳවේ.
- `LinuxWake` `RemoteWake` implement කරයි, `wake` normal threads සඳහා, `wake_from_core` calling thread driver hold කර දෙකම `io_uring` විට message ring direct post priority, නැතනම් `eventfd` fallback.

### ටොපොලොජි සොයාගැනීම සහ පැය

- `LinuxTopo` `Topology` implement කර, system CPU, NUMA nodes, hyperthread groups & cpuset/cgroup limits read කර, core affinity binding provide කරයි.
- `LinuxClock` `Clock` implement කර, `mono_now_ns` monotonic nanosecond timestamp return කරයි.
- `platform::IS_NATIVE` current build Linux platform වෙත ආවේ හෝ නොවේ ඉදිරිපත් කරයි.

### සාමාන්‍ය සොකට් සහ ස්ථිර ගොනු තාලිකාව

`net` feature enable විය යුතුය.

- `UnboundSock` specific event loop එකකට bind නොකළ underlying socket descriptor encapsulate කරයි (`AsRawFd` සහ `AsFd` implement කරයි, `domain` / `sock_type` protocol family සහ type දසුනට), `sock_adopt` මාරා target core වෙත migrate කරයි.
- `LinuxSock` `io_uring` හෝ `epoll` variants සංයුතියකින්, `raw_fd`, `domain`, `sock_type` සහ `detach_fd` provide කරයි; `io_uring` variant fixed file slot index `fixed_idx` ද ඇත, ownership destruction වලට automatic slot unregistration සහ descriptor closure.
- `LinuxBufPool`, `LinuxManagedBuf` සහ `LinuxManagedBufRaw` මඟින් පිටුව චක්‍රය මඟින් කළමනාකරණය කරන ලද ලැබීමේ බෆර සපයන අතර `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` නිරීක්ෂණය කරයි; සෘජුවම `alloc` මඟින් එකක් කල්භාරයට ගත හැක (ප්‍රතිඵලය `IoResult` ලෙස). `tcp` සක්‍රිය කළ විට `io_uring` විකල්පයට `pbuf_active`, `pbuf_inc` සහ `enobuf_cnt` ද අඩංගු වේ; නිරීක්ෂණ තුනම `epoll` පුල්වලදී `None` ආපසු ලබා දේ (පූර්වසූදානම් පසුපිටපද්ධතියකට provided buffer ring එකක් නොමැත); සම්පූර්ණකරණ පුල්වලදී සැම විටම නිශ්චිත අගයන් ලබා දේ; `epoll` විකල්පය න්‍යෂ්ටික බයිට් ඉඟි මඟින් අවශ්‍යතාවට අනුව කල්භාරයට ගනී.
- `LinuxDriver` backends දෙකම `NetDriver` implement කරයි (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`); fixed file table observation (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` හි zero return කරයි.

### TCP සම්ප්‍රේෂණය සහ න්‍යෂ්ටික කේතනය

- `tcp` feature enable කළ විට, `LinuxDriver` `TcpDriver` implement කර, `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO connect support), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` & `tcp_shutdown` අඩංගුය.
- `tcp` සහ `ktls` යන දෙකම එකවර සක්‍රිය කළ විට `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` නියත සහ `TlsCryptoInfo` ශ්‍රේණි ව්‍යුහ අපනයනය කෙරේ. `LinuxSock` හි `AsKtlsFd` ක්‍රියාත්මක කිරීම `ktls_supported` මඟින් `probe_kernel_tls` හි කැෂ් අගය වාර්තා කරයි; `install_ktls` මඟින් `install_ktls_stream` හරහා ප්‍රවාහ-නොවන හැන්ඩ්ලයර් ප්‍රතික්ෂේප කරනු ලැබූ පසු යවන්නා සහ ලැබූ කුණ්‍ය අතුරුපිට කරයි.

### UDP කණ්ඩායම්කරණය සහ කොටස්-ඒකාග්‍රතාව

`udp` feature enable විය යුතුය.

- `LinuxDriver` මඟින් `UdpDriver` ක්‍රියාත්මක කරයි; සමකාලීන වින්‍යාසය (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), අසමකාලීන තනි-පැකට් සහ කණ්ඩායම් යවන්න/ලබන්න (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) සහ අවහිර-නොවන වේග මාර්ග (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ඇතුළත් වේ.
- තනි කණ්ඩායමේ උපරිම සීමාව කණ්ඩායම් ධාරිතාව මඟින් තීරණය කෙරේ; GSO තනි-පැකට් බර උපරිමය ප්‍රොටෝකෝල පවුල අනුව IPv4 බයිට් 65507 / මුල් IPv6 බයිට් 65487 දක්වා සංචලනය වේ (`gso_max_seg` පරීක්ෂාව අසාර්ථක වීම හෝ පහත වැටීමෙන් පසු 1 ආපසු ලබා දේ); න්‍යෂ්ටියට `UDP_SEGMENT` සහාය නොමැති විට හෝ සීමාව ඉක්මවූ විට දෝෂයක් උපදින්නේ නම් ස්වයංක්‍රීයව කොටස් කිරීම හෝ `sendmmsg` මාර්ගයට මාරු වී යවයි.

### Unix Domain Sockets

`uds` feature enable විය යුතුය.

- `LinuxDriver` `UdsDriver` implement කර, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` & `uds_shutdown` provide කරයි, path & abstract namespace sockets support කරයි.

### ගොනු මෙහෙයුම් සහ ශූන්‍ය-පිටපත් යවන්න

- `fs` feature enable වන විට `LinuxFile` (`raw_fd` සහ `AsRawFd`) export කරයි, `LinuxDriver` `FsDriver` implement කරයි, `Cap::direct_io` සත්‍ය, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` හි `SyncMode::Data` සහ `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` ගනී, `epoll` හි corresponding `fdatasync`, `SyncMode::Full` `fsync` ගනී), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, සහ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` සහ `tcp` දෙකම enable වන විට, `LinuxDriver` `SendFileDriver::send_file_raw` implement කරයි: `io_uring` core-level paired pipes cache කර `splice` හරහා file range streaming socket වෙත async transfer, `epoll` `sendfile(2)` මාරා same zero-copy send.
- `io_uring` fixed buffers support: `register_buf_li` `IoSliceRaw` list `IORING_REGISTER_BUFFERS` register කරයි, `file_read_fixed_at` සහ `file_write_fixed_at` slot index අනුව `READ_FIXED` / `WRITE_FIXED` ගනී, each transfer lock page overhead ඉවත් කරයි; `unregister_buf_li` unregisters, driver destruction ring close කිරීමට පෙර automatic unregistration.
- `register_buf_li` `unsafe` method: registration duration buffer address සහ length valid තබා ගත යුතුය, release හෝ reallocation වළක්වා ගත යුතුය. `epoll` backend fixed buffer table නැත, registration `Unsupported` return කරයි, unregistration no-op.

### Linux-නොවන ක්‍රොස්-නිර්මාණය

Non-Linux targets drivers, network සහ file types export නොකරයි, crate body empty, upper workspace macOS, Windows වැනි environments cross-platform compilation සහ checks සම්පූර්ණ කළ හැක.
