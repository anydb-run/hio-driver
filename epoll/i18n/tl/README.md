# hio_epoll

Backend ng hio runtime na Linux readiness-based. Ginagamit nito ang isang `epoll` descriptor upang magpataas ng single-core event loop, na naglalaman ng cross-thread wake-up, topology at clock, socket readiness management, TCP, UDP, Unix domain socket, file operations, signal listening, at `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) Maaaring direktang gamitin ang crate na ito, o sa auto mode, bumalik dito kapag hindi sinusuportahan ng kernel ang `io_uring` (hal., mas mababa sa 5.1) o limitado ang permissions sa container. Parehong nagbabahagi ang dalawa ng iisang set ng pampublikong type at ng [hio_trait](https://docs.rs/hio_trait) driver contract; hindi kailangang malaman ng mga upper-layer protocol kung ano ang aktwal na backend.

Hindi maaaring idrinip ng `epoll` ang mga ordinaryong file; ang mga disk-related na tumatawag ay ipinapasa sa on-demand na shared disk pool threads, at ang mga completion events ay bumabalik sa event loop sa pag-wake-up.

## Mga Pangunahing Katangian

- Isang descriptor na event loop: Ang `epoll_create1` ay lumilikha ng loop, ang `epoll_pwait2` ay nag-aamang ng readiness na may nanosecond timeout (sa mas lumang kernel, fall back sa rounded-up millisecond na `epoll_wait`), hanggang 128 events sa bawat round, 32 slots ay pinapanatili pagkatapos ng idle reclamation.
- Edge-triggered: Kapag na-adopt ang socket, isang beses irehistro ang read interest na `EPOLLIN | EPOLLET | EPOLLRDHUP`; sa read side, ang edge ay nag-uulat lamang ng mga tunay na pagbabago sa estado. Ang `EPOLLET` ay nagiging epektibo batay sa registration item, hindi batay sa event bit, kaya ang write interest na `EPOLLOUT` ay edge-triggered din: kapag unang huminto ang writer, isasama ito sa iisang registration at nananatili doon; pagkatapos, sa bawat write na tumagpo ng `EAGAIN`, mag-uulat ang kernel ng bagong writable edge, at ang steady-state write stall ay hindi na nagdudulot ng `EPOLL_CTL_MOD`. Itinataglay ng bawat socket ang interest pattern na narehistro ng kernel, at binabago lamang ang registration sa unang pag-equip; kung mabigo ang pagbabago, aalisin ang cached ready bits at papasa ang error sa susunod na paghihintay, at hinding-hindi ito ituturing na ready.
- Read-side readiness cache gating: Kapag isang pagbasa ay mas maikli kaysa sa buffer capacity, patunayan nito na inuwi na ng socket ang data, agad na inu-clear ang `RD_READY` / `RD_ASSUMED`; ang susunod na pagtanggap ay humihinto sa `epoll_pwait2`; kapag ang pagbasa ay puno ang buong window, ang cache bit ay pinanatili, at ang edge-triggered kernel ay hindi na mag-uulat ulit ng parehong readable state, kaya ang cache bit ay nagpapahagis na ang susunod na pagtanggap ay pumapasok diretso sa kernel nang hindi nag-a-park. Ang zero-byte result (peer half-close) ay pinanatili rin ang cache bit, at ang mga susunod na pagbasa ay patuloy na zero na ibinalik. Natatag na isinulat ng module document ang invariant na ito ng "drain hanggang sa `EAGAIN` o panatilihin ang punong window".
- Ready cache at generation check: Ang handle wrapper ay nagbabahagi ng [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` ng engine, at direktang humahawak ng `Rc<SockReady>`; sa hot path, binabasa ang cached bits nang hindi nanghihiram ng driver o naghahanap sa table; tinitiyak naman ng `SockReadyTable` ang `ReadyKey` generation para sa bawat slot, kaya ang mga late na kernel event ay hindi tatama sa mga slot na napalaya na o muling ginamit.
- Half-close at stale error isolation: Ang `EPOLLRDHUP` ay nakasaad bilang `RD_EOF`, nangangahulugan lamang na inakop ng peer ang write side, hindi nag-activate ng write waiters; sa paghaharap ng `WouldBlock`, inu-clear ang cached bits at stale `RD_ERR`; ang mga nanatiling error ay ipinalalahat ng susunod na `EPOLLERR`.
- Walang signal na ipinapadala: Ang `send` path ay naka-include ng `MSG_NOSIGNAL`; ang peer reset ay ibinalik bilang error, walang `SIGPIPE` na ginagawa.
- Socket busy-polling: Kapag ang `DriverCfg.net_busy_poll_us` ay hindi zero, ang mga adopted na socket (kabilang ang `sock_from_std_tcp` / `sock_from_std_udp`) ay isang beses na itinatag na may `SO_BUSY_POLL`, at itinatag ang `SO_INCOMING_CPU` ayon sa core kung saan nasa calling thread, upang panatilihin ng network stack ang receive softirq ng socket sa parehong core. Kapag hindi suportado ng kernel o tinanggihan ang alinmang option, ang default interrupt path ay pinanatili, at ang adoption ay matagumpay pa rin.
- Cross-thread wake-up: Ang `EpollWake` ay binubuo ng `eventfd` at shared `AwakeFlag`. Kapag ang target loop ay gumagana, tinatatak lamang ang flag; ang counter ay isinumite lamang kapag ang target ay magpapakaila na matulog; ang wake-up pagkatapos ma-close ang loop ay no-op.
- Malinis na round na walang borrow: Ang signal arming state ay naka-cache sa `EpollDriver`; kapag walang listeners, ang buong round ay nalalayo ang signal state borrowing; ang apat na thread-local deferred release queues ay unang sinusuri kung empty; ang empty round ay hindi gumagawa ng weak reference downgrade o tumatanggap ng queue borrow.
- Generation slot table reuse: Ang mga directory / process / raw descriptor listeners at mount listener slots ay pinamamahalaan ng `GenSlab` ng [hio_slab](https://docs.rs/hio_slab), nakalokasyon gamit ang index at generation sa O(1); ang mga hinalat na kernel events ay hindi mapipigil ang mga freed o reused na slot.
- Shared persistent registration para sa directory watch: Ang sariling directory watch ng driver ay nagbabahagi ng iisang `inotify` descriptor; isang beses itong nirehistro sa unang paggamit, at pagkatapos ay muling ikinakabit lamang ang one-shot na interest; pagkatapos ng wait, hindi na nagdaragdag o nag-aalis ng kernel registration. Ang panlabas na `LinuxDirWatch` naman ay nagre-rehistro ng sarili nitong descriptor sa isang hiwalay na slot sa bawat wait; kapag isinara, kasama itong napapalaya kasama ng descriptor, at bawat concurrent path ay may sariling waker. Dala ng delayed-release queue ang ownership ng descriptor, kaya ang mga late na unregistration ay hindi aksidenteng makakabura sa bagong registration na muling gumagamit ng parehong numero.
- Paggamit ng shared na pundasyon: Ang [hio_posix](https://docs.rs/hio_posix) ay nagbibigay ng file thread pool at socket helpers; ang [hio_linux_sys](https://docs.rs/hio_linux_sys) ay nagbibigay ng topology, clock, signal engine, batch directory scanning, process spawning, shared memory, file watching, at raw descriptor polling; parehong Linux backend ang nagbabahagi ng parehong implementation.
- Zero-copy sa loob ng kernel: Kapag sabay na naka-enable ang `fs` at `tcp`, ipinapatupad ang `SendFileHost`. Gamit ang `libc::sendfile`, ipinapadala nito ang isang file range sa streaming socket; ang maximum bawat call ay tinutukoy ng `TRANSFER_MAX` ng hook na ito (1 MiB). Bago ang bawat block call, tinitingnan muna ang cached writable bit, at hihinto lamang kung hindi pa ready; kapag napuno ang send buffer, ipagpapatuloy ng susunod na write-ready round.
- Synchronous destruction: Ang `Drop` ng `EpollSock` ay sa calling thread ay ligtas na nag-cancel ng interest registration, ibinalik ang slot, inakop ang descriptor, at nag-activate ng mga parked na tasks; ang `EpollFile` ay nagbabahagi ng descriptor gamit ang `Rc<OwnedFd>`, ang mga in-flight na operasyon ay may sariling clone bawat isa, ang huling holder ang nagsasara. Ang upper layer ay direktang nagpapawalang-kaya ng handle gamit ang default na `sock_drop` / `file_drop`; ang release ay hindi nag-dispatch ng tasks.
- Mga orthogonal na feature slice: bawat isa sa `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` ay may sariling gate; inaakma ang mga sumangayong primitive ayon sa pangangailangan. Maaari pa ring i-compile ang mga non-Linux target.

## Feature Gating

- Mga default na walang feature: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (kasama ang pag-enable sa `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, socket ready state, at `NetDriver` / `NetStdDriver`
- `tcp` (kasama ang pag-enable sa `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementasyon ng `TcpDriver`, vector send/receive, at managed receive packet na kumukuha ng block ayon sa adaptive size class
- `udp` (kasama ang pag-enable sa `net`, `hio_posix/udp`, `hio_reactor/udp`): implementasyon ng `UdpDriver`, batch send/receive, ECN send/receive, at segmented send
- `uds` (kasama ang pag-enable sa `net`, `hio_posix/uds`, `hio_reactor/uds`): implementasyon ng `UdsDriver`, path at abstract namespace socket
- `fs` (kasama ang pag-enable sa `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, at pagbabahagi ng [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) engine
- `ktls` (kasama ang pag-enable sa `hio_linux_sys/ktls`): kapag sabay na naka-enable ang `tcp`, ipinapatupad ng `EpollSock` ang `AsKtlsFd`; iniuulat ng `ktls_supported` ang resulta ng detection, at ini-install ng `install_ktls` ang mga send/receive key sa pamamagitan ng `install_ktls_stream`
- `signal` (kasama ang pag-enable sa `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`, kung saan ang signal handle ay `LinuxSignal` mula sa hio_linux_sys
- `shm` (kasama ang pag-enable sa `hio_linux_sys/shm`): `ShmDriver` at `EpollShm`
- `proc` (kasama ang pag-enable sa `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn`, at `proc_kill`
- `tty` (kasama ang pag-enable sa `hio_posix/tty`): `TtyDriver` at `EpollRawGuard`
- `watch` (kasama ang pag-enable sa `hio_linux_sys/watch`): `WatchDriver`, directory watching, paghihintay sa pag-exit ng proseso, paghihintay sa raw descriptor, at mount table watch na `EpollMountWatch`

Kapag sabay na naka-enable ang `fs` at `tcp`, karagdagang ipinapatupad ng `EpollDriver` ang `SendFileHost` at `SendFileDriver`.

## Pagkakabuo ng mga File

- `src/lib.rs`: Module organization, feature gating at crate root public exports.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` event loop, shared readiness state na `ReactorInner`, helper drain at `hio_slab::DeferQueue` delayed queue (write interest change, socket/listener release).
- `src/wake.rs`: `EpollWake` na binubuo ng `eventfd` at `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` implementation, `NetDriver` / `NetStdDriver` forwarding sa shared engine, at read-side readiness cache gating (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` forwarding at `MSG_NOSIGNAL` scatter send ng `StreamVecHost`.
- `src/udp.rs`: `UdpDriver` forwarding at per-packet fallback ng `UdpBatchHost`.
- `src/uds.rs`: `UdsDriver` forwarding; ang path at abstract namespace ay in-encode ng shared engine.
- `src/fs.rs`: Opaque `EpollFile` handle, `FsBlockHost` binding at `FsDriver` forwarding; ang generic operations ay ipinagkaloob ng `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, scattered/gathered read/write, range locking, linking at timestamps.
- `src/fs_bulk.rs`: Pagpapasa ng batch directory scanning at volume info query ng hio_linux_sys sa disk pool execution.
- `src/signal.rs`: `SignalDriver`, pinagsasama ang process-level signal registry ng hio_linux_sys.
- `src/watch.rs`: `WatchDriver` at `GenSlab`-based token slot table; directory, process exit at raw descriptor waiting.
- `src/mount.rs`: Ang mount table ay nakikinig sa `EpollMountWatch` at sa mount slot table na nakabatay sa `GenSlab`; bawat multi-wait sa iisang listener ay may sariling `hio_slab::wait::WaitSet` na nakarehistro, ang pagkansela ay inaalis ang sarili lamang, at ang pagdating ng event ay ginigising ang lahat ng nabubuhay na naghihintay.
- `src/proc.rs`: `ProcSpawnDriver`, pinagkonekta sa process spawning implementation ng hio_linux_sys.
- `src/shm.rs`: `ShmDriver` at `EpollShm`.
- `src/splice.rs`: implementasyon ng `SendFileHost`, na may 1 MiB na maximum bawat call at isang `libc::sendfile`; ipinapasa naman ng `SendFileDriver` ang tawag sa shared skeleton na `send_file_range`, habang ang retry at backoff ay nasa hio_reactor.
- `src/net_ext.rs`: Socket tuning at native handle export ng `NetExtDriver`.
- `src/uds_pass.rs`: Multi-descriptor passing, ang `MAX_PASS_FD` at send/recv helpers ay galing sa shared engine.
- `src/tty.rs`: Terminal raw mode at size read/write.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` at `epoll.rs` na naglalarawan ng readiness gating, slot table at delayed queue; ang mga integration test ay nasa root directory ng `tests/`.
- Ang topology at clock ay ipinagkaloob ng hio_linux_sys; ang crate na ito ay hindi paulit na export.

## Paggamit at Interfaces

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Maaaring mag-clone ng EpollWake ang ibang thread bago tumawag ng wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Basic Driver at Cross-thread Wake-up

- Ang `EpollPlatform` ay nag-i-implementa ng `Platform`: ang `probe_topo` ay nagbabalik ng `LinuxTopo` ng hio_linux_sys, ang `new_driver` ay lumilikha ng `Rc<EpollDriver>` na nakabuhat sa current thread at cross-thread cloneable na `EpollWake`. Ang `EpollDriver::new` ay private, ang construction ay pinag-isang lumalpas sa entry point na ito.
- Ang `EpollDriver` ay nag-i-implementa ng `IoDriver`: `flush_submit` (walang submit queue sa readiness model, ibinalik ang locked-in na signal delivery count ng round), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (nagbabalik ng `epoll` descriptor) at `local_wake`.
- `EpollDriver::cfg()` ay bumubunga ng epektibong `DriverCfg`: bago itong buuin, sinusuri muna ang mga parameter; ang `SqPoll`, `IoPoll`, at `napi` ay pinapaunifika bilang interrupt-based wait; ang busy-polling budget para sa socket at ang `setup_tier` ay nananatiling hindi nababago; irerehistro ng `register_aux_drain` ang weak-reference na auxiliary drain hook; pagkatapos i-enable ang `fs`, ipinapaalam ng `fs_pool_started` at isinumusla ng `fs_pool` ang disk pool para sa presenteng loop.
- Ang `EpollWake` ay nag-i-implementa ng `RemoteWake`, ang `wake` ay maaaring tumawag sa alinmang thread. Ang handle ay ginawa ng `new_driver`, ang clone ay nagbabahagi ng parehong `eventfd`; pagkatapos ma-close ang loop, ang pagtawag ay no-op.
- Ang `hio_posix::aux::AuxDrain::drain` ay nagbabalik ng bilang ng mga na-process na item ng round na ito. Ang `submit_wait` ay nag-drain sa bawat registered source bago ang sleep at pagkatapos ng return; ang mga entries na ipinagtalim ng core thread ay hindi kailangang maghintay ng timer.

### Topology at Clock

- Ang `LinuxTopo` ng hio_linux_sys ay nag-i-implementa ng `Topology`, nagbabasa ng mga available na logical CPU at naglalaman ng `pin_current`, `pin_verify` core binding.
- Ang `LinuxClock` ng hio_linux_sys ay nag-i-implementa ng `Clock`, ang `now_ns` ay nagbabasa ng monotonic clock; ang `mono_now_ns` ay nagbabalik ng nanosecond timestamp ng parehong clock.
- Ang `platform::IS_NATIVE` ay nagpapakita kung ang current na build ay nakatuon sa Linux platform.

### Sockets at Buffers

Kailangang i-enable ang `net` feature.

- Ang `UnboundSock` ay naka-encapsulate ng mga descriptor na wala pa na assigned sa loop, nag-i-implementa ng `AsRawFd` at `AsFd`, maaaring tingnan ang protocol family at type gamit ang `domain`, `sock_type`, at inililipat sa target core.
- Ang `EpollSock` ay socket na na-adopt na ng loop, naglalaman ng `raw_fd`, `domain`, `sock_type` at `AsRawFd`. Ang type na ito ay hindi cross-thread; pagkatapos ma-close, ang `raw_fd` ay `-1` ang ibinalik.
- Ang `EpollBufPool` at `EpollManagedBuf` ay mga type alias ng `ManagedBufPool` at `ManagedBuf` sa [hio_buf](https://docs.rs/hio_buf), parehong implementation ng ibang backends.
- Ang `EpollDriver` ay nag-i-implementa ng `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` at default na `sock_drop`; dagdag na nag-i-implementa ng `NetStdDriver`, naglalaman ng `sock_from_std_tcp` at `sock_from_std_udp`.
- Ang mga bagong descriptor ay ipinapatupad na non-blocking at `FD_CLOEXEC`, at ayon sa `SockCfg` ay inilalapat ang address reuse, send/recv buffer at mga option tulad ng `IPV6_V6ONLY`.

### TCP at Send File

Kailangang i-enable ang `tcp` feature.

- Ang `EpollDriver` ay nag-i-implementa ng `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` at `tcp_shutdown`.
- Ang `tcp_connect_with` ay unang nag-completa ng ordinaryong connection bago ang first packet send; ang asynchronous connection ay may writable readiness bilang signal, at ginagamit ang `SO_ERROR` upang magbigay ng distinction sa pagtagumpay at pagtatalima.
- Ang `tcp_recv_managed` ay tumatanggap lamang ng kernel-delivered na read readiness, gumagamit ng per-socket 3-bit adaptive size class (K1/K2/K4/K16/K64, initial K4) upang mag-lease ng pool block: kapag puno ang block capacity, aangat nang isang level; pagkatapos ng consecutive na short reads, babaan nang isang level; ang `EAGAIN` ay mananatili ang level. Ang hot-path ay hindi na nagta-call ng `FIONREAD`, at walang kailangan na `MSG_PEEK` recheck ng stale edges; ang `FIONREAD` ay pinanatili lamang bilang public capability query interface ng `NetExtDriver::sock_fionread`.
- Ang vector receive ay gumagamit ng `readv`, ang vector send ay gumagamit ng `sendmsg` na may `MSG_NOSIGNAL`, hanggang 16 `iovec` ay nakalagay sa stack, kapag lumampas ay inililipat sa heap at naka-limit ng `UIO_MAXIOV`. Ang `tcp_send_zc` ay walang zero-copy path sa `epoll`, pareho sa `tcp_send`.
- Kapag sabay na naka-enable ang `fs` at `tcp`, ipinapasa ng `SendFileDriver::send_file_raw` ang saklaw ng file sa shared skeleton na `send_file_range`; ang validation, pag-bakak ng writable bits, at pag-uuri ng error ay nasa hio_reactor, habang isang beses lang ang ginagawa ng crate na ito—ang `sendfile`. Bago ang clamping, ibinabalik ang `Ok(0)` para sa zero-length, na ipinapahiwatig ng `sendfile` bilang pagpapadala hanggang sa dulo ng file; ang haba ay pinuputol ayon sa representable range ng `i64`, at ang out-of-bounds offset ay nag-uulat ng error lamang kung mas malaki sa zero ang haba.
- Pagkatapos i-enable ang `ktls`, ang implementation ng `AsKtlsFd` sa `EpollSock` ay ipinapaalam ang cached result ng `probe_kernel_tls` gamit ang `ktls_supported`; ang `install_ktls`, pagkatapos panggisingin ang non-stream handle sa pamamagitan ng `install_ktls_stream`, ay nag-i-install ng mga key para sa pagpapadala at pagtanggap; ang capability bit na `ktls` ng `EpollDriver` ay katumbas ng `all(tcp, ktls)`, at ang pagiging false nito kapag hindi naka-enable.

### UDP Transmission

Kailangang i-enable ang `udp` feature.

- Ginagawa ng `EpollDriver` ang `UdpDriver`: synchronous setup ng `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynchronous I/O ng `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; non-blocking fast path ng `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Ang limitasyon sa isang batch ay tinutukoy ng batch capacity. Para sa batch send at receive, inuunang kumpleto ang buong batch gamit ang isang `recvmmsg` o `sendmmsg`; kapag hindi ito ipinatupad ng kernel, babalik sa per-packet `recvmsg` at `sendmsg`.
- Itinatakda ng `set_gro` ang `UDP_GRO`; sinusubukan ng `gso_max_seg` sa isang trial set ang suporta sa `UDP_SEGMENT` at ibinabalik ang maximum payload ayon sa address family (65507 para sa IPv4, 65487 para sa IPv6); kung mabigo ang probe o ang reset, ibinabalik ang 1. Pinagsasama ng `udp_send_gso` ang mga segment sa isang `sendmsg` na may `UDP_SEGMENT`, at limitado ang bilang ng segment ng segment capacity.
- Ang destination address ng connected socket ay sinuri ng peer na naka-cache sa adoption at `udp_connect`; ang batch send ay hindi per-batch tumatawag ng `getpeername`; kapag hindi nag-co-match ang destination address, pa rin ay `EISCONN` ang pagtatalima.

### Unix Domain Sockets

Kailangang i-enable ang `uds` feature.

- Ang `EpollDriver` ay nag-i-implementa ng `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` at `uds_shutdown`, sumusuporta sa filesystem path at abstract names na may unang byte na NUL.
- Ang `uds_bind` kapag nag-encounter ng `EADDRINUSE` ay unaang sinusuri ang path; lamang ang mga stale entries na pa rin socket file at nagtatalima ng connection ay inu-delete bago ang retry; ang mga active listeners at ordinaryong files ay nanatili sa orihinal.

### File Operations

Kailangang i-enable ang `fs` feature.

- Ang `EpollFile` ay naglalaman ng `raw_fd`, `AsRawFd` at `Debug`. Pagkatapos ma-close, ang `raw_fd` ay `-1` ang ibinalik.
- Ang `EpollDriver` ay nag-i-implementa ng `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default na `file_drop`, at `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Ang `file_open` ay sumusuporta sa `O_DIRECT` at cache-bypass hints; ang positional read/write ay gumagamit ng `pread` at `pwrite`, hindi gumagawak ng shared file cursor; ang `SyncMode::Data` at `Barrier` ng `file_sync` ay lumalpas sa `fdatasync`, ang `Full` ay lumalpas sa `fsync`.
- Ang `EpollDriver` ay nag-i-implementa ng `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` at `fs_set_time`.

### Signals

Kailangang i-enable ang `signal` feature.

- Ang `EpollDriver` ay nag-i-implementa ng `SignalDriver`, ang `Cap::signal` ay `POSIX_SUPPORTED`, at naglalaman ng `signal_open`, `signal_next` at `signal_close`; ang signal handle ay `hio_linux_sys::signal::LinuxSignal`, parehong process-level signal registration at handler ng `io_uring` backend.
- Ang arming state ay naka-cache sa driver, ang `signal_open` ay nag-set sa true, ang `signal_close` at pag-close ng loop ay ayon sa actual na state ay inu-update; ang mga round na walang listener ay hindi nag-borrow ng signal state.

### Cross-platform Build

Sa mga non-Linux na target, ang crate body ay walang laman; ang driver, network, file at signal types ay wala. Kaya ang upper-layer workspace ay maaaring mag-completa ng cross-platform compilation at check sa macOS, Windows at iba pang environment.
