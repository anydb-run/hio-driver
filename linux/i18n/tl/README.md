# hio_linux

Ang Linux backend ng hio runtime, na nag-aalok ng `io_uring` completion-style event loop at `epoll` readiness-style event loop, na nagbibigay ng topology probing, cross-thread wake-up, fixed file slots, TCP, kernel TLS, UDP batching at segment aggregation, Unix domain sockets, at file async primitives sa isang single-core execution loop.

Isang release ay awtomatikong pumipili ng backend ayon sa runtime environment: ang bagong kernel ay gumagamit ng `io_uring`, ang lumang kernel o limitadong container ay fallback sa `epoll`. Ang dalawang loop ay nagbabahagi ng iisang set ng public types; ang `LinuxDriver` at bawat handle ay isang compile-time backend enum, kaya ang protocol layer ay hindi kailangang malaman ang aktwal na implementation.

Ang completion-style kernel requests ay nanatiling may hawak ng buffer at descriptor state bago bumalik; ang ordinaryong system threads naman ay hindi nakabuhos sa aling ring man. Pinipili ng `hio_linux` na itago ang ring instance, in-flight slots, at buffer pool sa isang solong worker core, at binabahagi lamang ang cross-thread wake-up handle `LinuxWake`; ang wake-up ay unahin ang shared atomic awake flag, at maaaring magdirektang mag-deliver ng completion event ang worker core ng iisang process gamit ang message ring.

## Mga Pangunahing Katangian

- Awtomatikong adaptasyon ng dual-backend: inilalarawan ng `LinuxBackend` ang auto, forced `io_uring`, at forced `epoll`; ang auto mode ay nilalagay ang resulta ng probe sa isang process-level tri-state cache (unknown, available, unavailable). Kung unknown, unang tingnan ang `io_uring_disabled` bago palangang bumuo ng ring; ang tagumpay ay talaan bilang available, ang capability rejection ay talaan bilang unavailable; kung available, direktang bumuo ng ring, kung disabled during runtime ay palitan sa unavailable; kung unavailable, direktang gumamit ng `epoll`. Ang transient resource shortage ay fallback lamang, hindi palalawan ang cache.
- Ang pagkabigo ay agad na fallback: kung ang `io_uring_setup` ay nagbabalik ng `ENOSYS`, `EPERM`, `EACCES`, o `EINVAL`, italaan bilang permanently unavailable at maglipat sa `epoll`; ang mga sistema na may `io_uring_disabled=2` ay hindi nilolokot. Ang iba pang errors na hindi transient shortage ay isasama nang ganap at walang cache.
- Ang cross-backend handle error: kung ibigay ang socket o file ng `epoll` loop sa `io_uring` driver, kakakuha ng `InvalidInput`, at hindi maaasahan ang mga descriptor na hindi karaniwan ng loop na iyon.
- Zero-encapsulation na kernel interface: Ang submission queue items, completion queue items, at shared ring headers ay na-mapa byte-by-byte ayon sa kernel ABI, na-verify sa pamamagitan ng compile-time na size at offset assertions, walang paggamit ng third-party encapsulation library.
- Progressive na feature negotiation: Ang ring initialization ay may fallback ng `EINVAL` flags ayon sa antas ng suporta ng kernel version; ang opcode probing at ring descriptor registration ay ini-try na i-enable at bumabalik sa generic path kapag kulang.
- Hybrid na cross-core wake: Ang `LinuxWake` ay may hawak ang wake flag, `eventfd`, at target ring descriptor; kapag hindi natutulog ang target core, walang system call na triggered; ang cross-worker core ay prioridad na gumamit ng `IORING_OP_MSG_RING` zero-handle delivery, habang ang ordinaryong thread ay fallback sa `eventfd`.
- Async na cancel at orphan reclaim: Ang `OpFuture` kapag na-drop ang in-flight na estado, inilalipat ang buffer ownership sa slot context at nag-a-queue ng async cancel; pagkatapos ng delayed return ng kernel, nilalaya ang buffer, buffer ring na borrow block, o bagong incoming descriptor.
- Isang submit-and-wait: Ang wake polling at ang staged submit ay pumasok sa kernel nang sabay sa iisang `submit_and_wait(1, ...)`, kaya hindi na nagbabayad ng karagdagang system call ang bawat wait round para sa submit.
- Pagbabalik-gamit ng temp buffers: Ang short-path open at maliit na scatter-gather ay nagbabahagi ng `ScratchPool` sa loob ng driver; ang path buffers at `iovec` tables ay inuulit-gamit sa bawat round, at ang pag-recycle kapag idle ay iniaangkop base sa retention cap.
- Isang slot lookup: Ang completion events ay gumagamit ng isang `get_checked_mut` upang sabay na i-verify ang generation at kunin ang slot; ang freed o expired na completion ay direkta nang tinatago, walang paulit na pag-tingin sa table.
- Synchronous destruction: Ang `LinuxFile` at `LinuxSock` ay nagbabahagi ng isang-core `Rc<OwnedFd>`; ang bawat in-flight operation ay may sariling clone; ang `Drop` ay ligtas na nagre-release gamit ang default na `file_drop` / `sock_drop` sa calling thread, cancellation-safe, at walang nagq-queue na tasks.
- Conditional na idle reclamation: Ang `has_dirty_reclaim` ay naka-true lamang kapag may reclaimable pages na sa slab, may naka-register na reclaim hook, o lumalampas ang staging buffer sa retention cap, kaya ang idle loop ay maaaring mag-block nang walang hanggan nang walang spinning.
- Orthogonal feature slices: ang `uring`, `poll` at `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` ay bawat isa ay independent na feature-gated compilation; ang non-Linux targets ay binubuo bilang empty library, upang makumpleto ng upper workspace ang cross-platform check.
- Pagtukoy sa hardware at environment: binabasa ng shared topology detection ang `cpu_capacity` ng bawat pinapayagang CPU sa iisang pagdaan; direktang ibinibigay ng snapshot ang pinal na klasipikasyon sa Perf/Eff (listahan ng `/sys/devices/cpu_atom/cpus` at mga sukdulang halaga ng `cpu_capacity`; kung walang alinman na impormasyon, itinuturing itong Perf); sinusuri ng `tune` module ang CPU quota sa pamamagitan ng ancestral chain ng `cpu.max` sa cgroup v2 ng proseso (o `cpu.cfs_quota_us` sa ilalim ng v1 `cpu,cpuacct` mount), at tinutukoy ang low-power mode mula sa ACPI platform state o status ng baterya; binubuo ng runtime builder ng `hio` ang `ProfileEnv`, na nagdadala lamang ng base page size at mga preset, habang ang quota, low-power, at topology snapshot ay isinasama sa pagbuo ng `HardwareProfile`. Ibinibigay ng `probe_eff_cpu_li` ang listahan ng mga energy-efficient core sa loob ng iisang pagtukoy; nililimitahan ng `confine_eff_cpu` ang mga blocking worker sa set na iyan; itinakda ng `bind_local_numa` ang `MPOL_PREFERRED` sa NUMA node ng unang pinapayagang core, samantang ang mga caller na mayroon nang topology ay gumagamit ng `bind_local_numa_node` para direktang tukuyin ang node; kapag hindi suportado ng kernel, kulang ang pahintulot, o lampas sa saklaw ang node, inuuli ang `false` sa halip na mabigo.
- Ang shared Linux primitives: topology, clock, signal engine, batch directory scan, process spawn, shared memory, file watching, at kernel TLS ay naka-implimentahan ng [hio_linux_sys](https://docs.rs/hio_linux_sys); ang crate na ito ay nagdedagdag lamang ng contract binding at re-export.

## Mga Feature Gate

- Mga default na feature (`uring`, `poll`): maaaring piliin ang alinmang backend
- `uring` (kasama ang pag-enable ng `hio_uring`): `io_uring` completion-ring loop at mga constant na raw ring opcode ng `hio_uring`
- `poll` (kasama ang pag-enable ng `hio_epoll`): `epoll` readiness loop
- `net` (kasama ang pag-enable ng `hio_posix/net` at ang `net` ng dalawang backend): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` na pinagsasaluhan ng dalawang backend; fixed file slot table ng `io_uring`
- `tcp` (kasama ang pag-enable ng `net`, `hio_posix/tcp`, at ang `tcp` ng dalawang backend): `TcpDriver`; buffered-ring ng `io_uring` para sa pag-host ng pagtanggap ng packet (kasama ang muling pagpuno para sa `ENOBUFS`) at `SEND_ZC`, habang `epoll` readiness ang nagpapatakbo sa pagpapadala at pagtanggap
- `ktls` (kasama ang pag-enable ng `hio_linux_sys/ktls`): pag-install ng key sa pamamagitan ng `SOL_TLS` / `TCP_ULP`; kapag sabay na naka-enable ang `tcp`, ipinapatupad ng `LinuxSock` ang `AsKtlsFd`; pagkatapos i-enable ang feature na ito, iniuulat ng `ktls_supported` ang resulta ng pagtukoy, at ini-install ng `install_ktls` ang mga key para sa pagpapadala at pagtanggap sa pamamagitan ng `install_ktls_stream`
- `udp` (kasama ang pag-enable ng `net`, `hio_posix/udp`, at ang `udp` ng dalawang backend): `UdpDriver`, batch send/receive, `set_ttl` / `dont_frag_ok`, at nonblocking burst fast path; mayroon ding GSO/GRO segmentation at aggregation ang `io_uring`
- `uds` (kasama ang pag-enable ng `net`, `hio_posix/uds`, at ang `uds` ng dalawang backend): implementasyon ng `UdsDriver`, `AF_UNIX` path, at asynchronous na pagbuo ng koneksyon, pagpapadala, at pagtanggap sa abstract socket
- `fs` (kasama ang pag-enable ng `hio_posix/fs`, `hio_linux_sys/fs`, at ang `fs` ng dalawang backend): `LinuxFile`, fixed-point read/write ng `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, preallocation, at pamamahala ng directory
- `signal` (kasama ang pag-enable ng `hio_posix/signal`, `hio_linux_sys/signal`, at ang `signal` ng dalawang backend): `SignalDriver`, `LinuxSignal`; pinagsasaluhan ng dalawang backend ang `sigaction` handler at ang wake-up descriptor slot
- `shm` (kasama ang pag-enable ng `hio_linux_sys/shm` at ang `shm` ng dalawang backend): `ShmDriver` at `LinuxShm`
- `proc` (kasama ang pag-enable ng `hio_linux_sys/proc` at ang `proc` ng dalawang backend): `ProcSpawnDriver`, `proc_spawn`, at `proc_kill`
- `tty` (kasama ang pag-enable ng `hio_posix/tty` at ang `tty` ng dalawang backend): `TtyDriver` at `PosixRawGuard`
- `watch` (kasama ang pag-enable ng `hio_linux_sys/watch` at ang `watch` ng dalawang backend): `WatchDriver`, directory monitoring, paghihintay sa pag-exit ng proseso, paghihintay sa raw descriptor, at `LinuxMountWatch` / `LinuxMountWatchHandle`

Kailangan ng kahit isang `uring` o `poll`, kung hindi, ang Linux target ay magkaka-fail sa compilation. Kapag pagsama na ang `fs` at `tcp`, ang `LinuxDriver` ay nag-i-implement din ng `SendFileDriver`: ang `io_uring` ay gumagamit ng pipe pool `splice`, ang `epoll` ay gumagamit ng `sendfile`.

## File Layout

Ang crate na ito ay naglalaman lamang ng backend selection at portable handle layer; ang implementation ng dalawang event loop ay nasa kanilang sariling backend crate.

- `src/lib.rs`: Module organization, feature gating at crate root public exports.
- `src/tune.rs`: P/E core types at efficient-core list, cgroup CPU quota, low-power status, at NUMA local binding probe.
- `src/select/mod.rs`: pagpili ng `LinuxBackend`, one-time probe, at contractual forwarding ng `LinuxDriver` / `LinuxWake` / `LinuxPlatform` kasama ang mga handle enum; ang mga declarative macro tulad ng `forward!`, `forward_pair!`, at `forward_async_triple!` ay bumubuo ng forwarding implementation ayon sa variant.
- `src/select/cache.rs`: process-level na tri-state cache para sa availability ng `io_uring` (hindi alam, available, unavailable); pinagsasaluhan ng bawat worker core ang resulta ng iisang probe.
- `src/select/fut.rs`: direktang pagpapasa ng future ayon sa backend nang walang karagdagang coroutine wrapper, kaya naiwasan ang extra poll at ang paulit-ulit na state machine.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` na pinagsasaluhan ng dalawang backend, pati na rin ang key-based install ng `AsKtlsFd` sa `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: pagninila ng bawat driver contract ayon sa kasalukuyang backend tungo sa `io_uring` o `epoll`.
- Ang topology, clock, signal engine, batch directory scanning, process spawning, shared memory, file monitoring, at kernel TLS ay ipinapatupad ng hio_linux_sys; ang root ng crate ay nagre-re-export lamang ng `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle`, at ng kTLS interface.
- Ang `io_uring` completion-style implementation (kernel ABI, ring, cancellation, wake-up, sockets, buffer ring, at file primitives) ay nasa [hio_uring](https://docs.rs/hio_uring).
- Ang `epoll` readiness-style implementation ay nasa [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: Cross-thread wake, async no-op at timeout buffer return demo.

## Paggamit at Interface

Ang mga sumusunang fully runnable na example ay kumakatawan sa `examples/wake_cancel.rs`:

```rust
//! Mixed wake-up, async no-op, at timeout buffer reclaim sa isang Linux event loop.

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

  /// io_uring loop.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Run demo.
  pub fn run() -> io::Result<()> {
    // Ang raw no-op at timeout slots ay nasa completion-style backend lamang.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Ang ordinaryong system thread ay walang hawak na ring, kaya maaari lamang nitong tumaas ang event count.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Ang async no-op ay nasasagwa sa iisang loop.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Ang timeout ay pinanatili ang buffer na buhay, at pagdating ng expiry ay ibabalik nang buo.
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

### Backend Selection

- Ang `LinuxBackend::Auto` ay default auto-probe: ang environment variable `HIO_LINUX_BACKEND` ang unang tingnan, next ay binabasa ang `/proc/sys/kernel/io_uring_disabled`, at huli ay isang real na `io_uring_setup` verification; ang matagumpay na nabuo ring ay direktang ginagamit, walang extra probe ring na nabubuo.
- Tinatanggap ng `HIO_LINUX_BACKEND` ang `auto`, `uring`, `io_uring`, `epoll`, at `poll`; ang ibang values ay nagbabalik ng `InvalidInput`.
- Maaaring piliting backend ng `LinuxDriver::with_backend`; ang hiniling na backend na hindi naka-compile ay nagbabalik ng `Unsupported`.
- Nagbabalik ang `LinuxDriver::backend` ng aktwal na ginamit na `IoUring` o `Epoll`.
- Ang `LinuxPlatform::new_driver` ay pantay sa `LinuxDriver::new`, gumagamit ng auto mode.

### Basic Driver at Cross-core Wake

- Ang `LinuxPlatform` in-implements ang `Platform`, sa pamamagitan ng `new_driver` ay nag-a-create ng current-thread bound na `Rc<LinuxDriver>` at cross-thread transferable na `LinuxWake`.
- Ang `LinuxDriver` ay nagpapatupad ng `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) at nagbibigay ng `cfg`, `live_slot_cnt`, `as_uring`, at `as_epoll`. Ang mga completion method at ring-observation method (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) ay partikular sa concrete loop; tinatawag matapos makuha ang `UringDriver` sa pamamagitan ng `as_uring()`.
- Nag-i-implement ang `LinuxWake` ng `RemoteWake`; ang `wake` ay para sa ordinaryong threads, ang `wake_from_core` ay unahin ang message ring direct delivery kung ang calling thread ay may hawak na driver at parehong `io_uring` ang parehong dulo, kung hindi, fallback sa `eventfd`.

### Topological Discovery at Clock

- Ang `LinuxTopo` in-implements ang `Topology`, bumabasa ng system CPUs, NUMA nodes, hyperthread groups at cpuset/cgroup limits at nagpapakala ng core affinity binding.
- Ang `LinuxClock` in-implements ang `Clock`, ang `mono_now_ns` ay bumabalik ng monotonic nanosecond timestamp.
- Ang `platform::IS_NATIVE` ay nagpapakita kung ang kasalukuyang build ay nakadirekta sa Linux platform.

### Generic Sockets at Fixed File Table

Kailangan ng `net` feature.

- Ikinakabalot ng `UnboundSock` ang underlying socket descriptor na hindi pa nakabind sa isang event loop (nag-i-implement ng `AsRawFd` at `AsFd`, `domain` / `sock_type` para sa protocol family at type), at maaaring i-migrate pa target core gamit ang `sock_adopt`.
- Binubuo ang `LinuxSock` ng `io_uring` o `epoll` variant, nag-aalok ng `raw_fd`, `domain`, `sock_type`, at `detach_fd`; ang `io_uring` variant ay may fixed file slot index `fixed_idx`, na awtomatikong nag-u-unregister at nagse-shutdown ng descriptor kapag nawala ang ownership.
- Ang `LinuxBufPool`, `LinuxManagedBuf`, at `LinuxManagedBufRaw` ay nagbibigay ng receive buffer na pinamamahalaan ayon sa page arena, at nag-oobserba ng `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, at `mapped_byte_cnt`; maaari ring direktang mag-`alloc` para umupa ng isang buffer (nagbabalik ng `IoResult`). Kapag naka-enable ang `tcp`, ang `io_uring` variant ay mayroon ding `pbuf_active`, `pbuf_inc`, at `enobuf_cnt`; ang tatlong observer na ito ay nagbabalik ng `None` sa pool ng `epoll` (walang provided buffer ring ang ready-type backend), habang ang completion pool ay palaging nagbabalik ng konkretong halaga; ang `epoll` variant naman ay umuupa ayon sa pangangailangan batay sa kernel byte hint.
- Ang dalawang backend ng `LinuxDriver` ay nag-i-implement ng `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`); ang fixed file table observation (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) ay nagbabalik ng zero sa `epoll`.

### TCP Transfer at Kernel Encryption

- Pagkatapos i-enable ang `tcp` feature, ang `LinuxDriver` in-implements ang `TcpDriver`, kasama ang `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (sumusuporta TFO connect), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` at `tcp_shutdown`.
- Kapag sabay na naka-enable ang `tcp` at `ktls`, inilalabas ang `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, mga constant na `TLS_CIPHER_*`, at ang serye ng `TlsCryptoInfo` structure. Ang `AsKtlsFd` implementation ng `LinuxSock` ay nag-uulat ng cached result ng `probe_kernel_tls` sa pamamagitan ng `ktls_supported`, at ang `install_ktls` ay ipinapasok ang transmit at receive key sa pamamagitan ng `install_ktls_stream` matapos tanggihan ang mga non-stream handle.

### UDP Batch at Segment Aggregation

Kailangan ng `udp` feature.

- Ang `LinuxDriver` ay nagpapatupad ng `UdpDriver`, kabilang ang synchronous configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynchronous single-packet at batch send/receive (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), at non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ang maximum na bilang ng mga packet sa isang batch ay tinutukoy ng kapasidad ng batch. Ang maximum payload ng isang GSO packet ay umaabot sa 65507 bytes para sa IPv4 at 65487 bytes para sa native IPv6, depende sa protocol family (kapag nabigo o na-downgrade ang probe sa `gso_max_seg`, nagbabalik ito ng 1). Kapag hindi sinusuportahan ng kernel ang `UDP_SEGMENT` o nagkaroon ng error dahil sa paglampas sa limitasyon, awtomatiko itong naghahati-hati o lumilipat sa `sendmmsg` path para sa pagpapadala.

### Unix Domain Sockets

Kailangan ng `uds` feature.

- Ang `LinuxDriver` in-implements ang `UdsDriver`, nagpapakala ng `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` at `uds_shutdown`, sumusuporta sa path at abstract namespace sockets.

### File Operations at Zero-copy Send

- Kapag na-on ang `fs` feature, inaabot ang `LinuxFile` (`raw_fd` at `AsRawFd`), ang `LinuxDriver` ay nag-i-implement ng `FsDriver`, `Cap::direct_io` ay totoo, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (sa `io_uring`, ang `SyncMode::Data` at `SyncMode::Barrier` ay gumagamit ng `IORING_FSYNC_DATASYNC`, sa `epoll` ay `fdatasync`, ang `SyncMode::Full` ay `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, at `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kapag pagsama na ang `fs` at `tcp`, ang `LinuxDriver` ay nag-i-implement ng `SendFileDriver::send_file_raw`: ang `io_uring` ay nag-ka-cache ng paired pipes sa loob ng core at nag-a-async na naglalakbay ng file region tungo sa stream socket gamit ang `splice`, ang `epoll` ay gumagamit ng `sendfile(2)` para sa katulad na zero-copy send.
- Ang `io_uring` ay sumusuporta ng fixed buffers: ang `register_buf_li` ay nagsasagista ng `IORING_REGISTER_BUFFERS` gamit ang `IoSliceRaw` list, ang `file_read_fixed_at` at `file_write_fixed_at` ay gumagamit ng slot index para sa `READ_FIXED` / `WRITE_FIXED`, na naililinis ang page lock cost per transfer; ang `unregister_buf_li` ay nag-u-unregister, at kapag nade-destroy ang driver ay awtomatikong nag-u-unregister bago isara ang ring.
- Ang `register_buf_li` ay `unsafe` method: sa panahon ng registration, ang buffer address at length ay dapat manatiling valid, hindi maaaring i-free o i-reallocate. Walang fixed buffer table ang `epoll` backend, ang registration ay nagbabalik ng `Unsupported`, at ang unregister ay no-op.

### Non-Linux Cross-build

Sa non-Linux targets, walang exported driver, network, at file types; ang katawan ng crate ay walang laman, upang makumpleto ng upper workspace ang cross-platform compilation at check sa macOS, Windows, atbp.
