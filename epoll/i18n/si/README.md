# hio_epoll

hio runtime එකේ Linux ready-type backend එක. එය single `epoll` descriptor එකකින් single-core event loop එක run කරලා, cross-thread wakeup, topology සහ clock, socket readiness management, TCP, UDP, Unix domain sockets, file operations, signal listening සහ `sendfile` sending provide කරලා.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) කෙළින්ම භාවිත කළ හැකි අතර, ස්වයංක්‍රීය මාදිලියේදී කර්නලය `io_uring` සඳහා සහාය නොදක්වන විට (උදා: 5.1ට පෙර) හෝ කොන්ටේනරයේ අවසර සීමිත වන විට මෙම crate වෙත පසුබසිය හැක. දෙකම එකම ප්‍රසිද්ධ වර්ග සහ [hio_trait](https://docs.rs/hio_trait) ඩ්‍රයිවර ගිවිසුම බෙදාගනී; ඉහළ මට්ටම් ප්‍රොටෝකෝලවලට සැබෑ පසුබිම කුමක්දැයි දැනගත යුතු නැත.

`epoll` regular files drive කරන්න බැහැ; disk-related calls on-demand start වෙන shared disk pool thread එකට hand off කරලා, completion events wake-up එක්ක event loop එකට ආපු එනවා.

## ප්‍රධාන ලක්ෂණ

- Single descriptor event loop: `epoll_create1` loop එක create කරලා, `epoll_pwait2` nanosecond timeout එකකින් readiness events harvest කරලා (old kernels වල ceil-to-millisecond `epoll_wait` එකට fall back), single round එකේ events 128 දක්වා, idle reclaim කරපු ඊටපස්සේ slots 32 retain කරලා.
- අයිතින්-ප්‍රේරිත ක්‍රියාකලාපය: සොකට් එකක් පිළිගත් විට `EPOLLIN | EPOLLET | EPOLLRDHUP` කියවීමේ රුචිය එක් වරක් ලියාපදිංචි කරයි; කියවීමේ අයිතින් වාහකයින් සැබෑ තත්ත්ව පරිවර්තන පමණක් වාර්තා කරයි. `EPOLLET` සිදුවීම් බිටුවලට නොව ලියාපදිංචි කළ අයිතමවලට අනුව ක්‍රියාත්මක වන බැවින්, ලිවීමේ රුචිය වන `EPOLLOUT` ද අයිතින්-ප්‍රේරිත වේ: එය ලිවීමකරු පළමුවෙන් නතර වන විට එකම ලියාපදිංචියට එකතු වී ස්ථිරව පවතී; ඉන්පසු `EAGAIN` මුහුණ දෙන සෑම ලිවීමකදීම කර්නලය නව ලිවිය හැකි අයිතින් වාර්තා කරන අතර, ස්ථාවර තත්ත්වයේ ලිවීම නතර බලාසිටීම් තවදුරටත් `EPOLL_CTL_MOD` ජනනය නොකරයි. සෑම සොකට් එකක් සඳහාම කර්නලය ලියාපදිංචි කර ඇති රුචිතා මෝඩය සටහන් කර, පළමු සක්‍රීයකරණයේදී පමණක් ලියාපදිංචිය වෙනස් කරයි; වෙනස් කිරීම අසාර්ථක වුවහොත් කැෂ් කළ සූදානම් බිටුව ඉවත් කර දෝෂය ඊළඟ බලාසිටීමට භාර දෙන අතර, එය කිසිදා සූදානම් ලෙස සලකන්නේ නැත.
- Read-side readiness cache gating: read එක buffer capacity එකට වඩා කුඩා නම් socket එක drain වුණා prove කරලා, `RD_READY` / `RD_ASSUMED` clear කරලා, next receive එක `epoll_pwait2` එකේ park වෙනවා; full window read වුණා නම් cache bits retain කරලා, edge-triggered kernel එක same readable state එකට duplicate report කරන්නේ නෑ, cache bits next receive එක kernel එකට direct enter කරලා permanent parking වෙන්න වළක්වා. Zero-byte results (peer half-close) ඔක්කොටම cache bits retain කරලා, subsequent reads 0 return කරලා. Module docs එකේ "drain කරන්නේ `EAGAIN` එකට හෝ full window retain" invariant එක document කරලා තියෙනවා.
- සූදානම් කැෂ් සහ පරම්පරා සත්‍යාපනය: හැන්ඩ්ලර් වැස්ම එන්ජිමේ [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` බෙදාගනී, `Rc<SockReady>` කෙළින්ම රඳවයි; උණුසුම් මාර්ගයේදී කැෂ් බිටුව කියවන අතර ඩ්‍රයිවරය ණයට ගැනීමක් හෝ තාක්ෂණපත්‍රයක් සෙවීමක් අවශ්‍ය නොවේ. `SockReadyTable` සෑම ස්ලොට් එකක් සඳහාම `ReadyKey` පරම්පරාව සත්‍යාපනය කරන බැවින්, ප්‍රමාද වූ කර්නල සිදුවීම් දැනටමත් මුදාහැර ඇති හෝ ප්‍රතිභාවිත කළ ස්ලොට්වලට ගැළපෙන්නේ නැත.
- Half-close සහ stale error isolation: `EPOLLRDHUP` `RD_EOF` විදියට record කරලා, peer write-side close වුණා විතරයි indicate කරලා, write wait wake කරන්නේ නෑ; `WouldBlock` encounter වුණා වෙලා නම් cache bits සහ stale `RD_ERR` clear කරලා, still present errors next `EPOLLERR` එකෙන් report වෙනවා.
- Signal-free sending: `send` paths ඔක්කොම `MSG_NOSIGNAL` එක්ක uniform, peer reset error විදියට return කරලා, `SIGPIPE` generate කරන්නේ නෑ.
- Socket busy-polling: `DriverCfg.net_busy_poll_us` zero නැති විට, adopted sockets (`sock_from_std_tcp` / `sock_from_std_udp` ඔක්කොම) එක වෙලාවක `SO_BUSY_POLL` set කරලා, calling thread එකේ current core එකට අනුව `SO_INCOMING_CPU` set කරලා, network stack එක මේ socket එකේ receive soft-interrupt එක same core එකේ hold කරනවා. Kernel එක options ඕනෑම එකක් support කරන්නේ නැති වෙලා නම් හෝ reject කරලා නම් default interrupt path එක hold කරලා, adoption එක success.
- Cross-thread wakeup: `EpollWake` `eventfd` එකකින් සහ shared `AwakeFlag` එකකින් compose වෙනවා. Target loop running විට flag එක විතරයි set කරලා, target sleep වෙන්න මත්තේ විට counter එකට write කරනවා; loop close වුණා ඊටපස්සේ wakeup no-op.
- Clean round zero-borrow: signal arming state `EpollDriver` එකේ cached, no listener වුණා නම් whole round එක signal state borrow skip කරලා; thread-local deferred-release queues 4 සිට first empty check කරලා, empty round එකේ weak-reference downgrade කරන්නේ නෑ queue borrow කරන්නේ නෑ.
- Generation slot table reuse: directory / process / raw descriptor watchers සහ mount watchers slots [hio_slab](https://docs.rs/hio_slab) `GenSlab` එකෙන් maintain කරලා, index සහ generation එකෙන් O(1) locate කරලා, late kernel events freed or reused slots hit වෙන්නේ නෑ.
- බෙදාගත් නිරීක්ෂණ ස්ථිර ලියාපදිංචි කිරීම: ඩ්‍රයිවරයේම ඩිරෙක්ටරි නිරීක්ෂණය එකම `inotify` විස්තරකයක් බෙදාගනී; පළමු භාවිතයේදී එක් වරක් ලියාපදිංචි කර, ඉන්පසු එක්වරම රුචිය නැවත සක්‍රීය කරන අතර, බලාසිටීම අවසන් වූ පසු කර්නල ලියාපදිංචි කිරීම්වලට අමතරයක් හෝ ඉවත් කිරීමක් සිදු නොකරයි. පිටත `LinuxDirWatch` සෑම බලාසිටීමකදී අදිතය ස්ලොට් එකකින් තම විස්තරකය ලියාපදිංචි කරන අතර, වහන විට විස්තරකය සමඟ එයද මුදාහැරේ; සමකාලීන ක්‍රියාකාරකම් සෑම එකකටම වෙනම waker එකක් තිබේ. ප්‍රමාදිත මුදාහැරීම් පෝලිම විස්තරකයේ හිමිකාරීත්වය රඳවන බැවින්, ප්‍රමාද වූ අවලංගු කිරීමක් නැවත භාවිතයට ගත් නව ලියාපදිංචි කිරීමක් වැරදියෙන් ඉවත් නොකරයි.
- Shared base reuse: [hio_posix](https://docs.rs/hio_posix) file thread pool සහ socket helpers provide කරලා, [hio_linux_sys](https://docs.rs/hio_linux_sys) topology, clock, signal engine, batch directory scanning, process spawning, shared memory, file watching සහ raw descriptor polling provide කරලා, Linux backends 2 දෙකම same implementation share කරනවා.
- කර්නල තුළ ශුන්‍ය-පිටපත් කිරීම: `fs` සහ `tcp` යන දෙකම සක්‍රීය කළ විට `SendFileHost` ක්‍රියාත්මක කරන අතර, `libc::sendfile` භාවිතයෙන් ගොනුවේ පරාසයක් ප්‍රවාහමය සොකට් එකකට යවයි; එක් කැඳවීමක උපරිම ප්‍රමාණය මෙම හුක්වල `TRANSFER_MAX` විසින් නියම කරයි (1 MiB). සෑම කොටසක් කැඳවීමට පෙර කැෂ් කළ ලිවිය හැකි බිටුව පරීක්ෂා කරන අතර, සූදානම් නොවේ නම් පමණක් ක්‍රියාව නතර කරයි; යවන කැෂ් පිරුණු පසු ඊළඟ ලිවීම සූදානම් වූ වටයෙන් සම්ප්‍රේෂණය දිගටම කරගෙන යයි.
- Synchronous destruction: `EpollSock` `Drop` calling thread එකේ cancel-safe විදියට interest unregister කරලා, slot return කරලා, descriptor close කරලා, parked tasks wake කරනවා; `EpollFile` `Rc<OwnedFd>` එකකින් descriptor share කරලා, in-flight operations each clone hold කරලා, last holder close කරනවා. Upper layer default `sock_drop` / `file_drop` හරහා handles direct drop කරලා, release task dispatch කරන්නේ නෑ.
- ඔස්තොගෝනල් විශේෂත්ව කැබලි: `net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` එකින් එක දර්ගාගත, අවශ්‍යතාව අනුව සම්බන්ධ මූලික ක්‍රියාවලි හඳුන්වා දෙනු ලැබේ; අ-ලිනක්ස් මාතෘකා තවමත් සංයෝජනය කළ හැක.

## Feature Gating

- පෙරනිමි හිස් ලක්ෂණ: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (`hio_posix/net`, `hio_reactor/net`, `hio_buf` ද සමඟ සක්‍රීය): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, සොකට් සූදානම් තත්ත්ව සහ `NetDriver` / `NetStdDriver`
- `tcp` (`net`, `hio_posix/tcp`, `hio_reactor/tcp` ද සමඟ සක්‍රීය): `TcpDriver` ක්‍රියාත්මක කිරීම, වෙක්ටර් සම්ප්‍රේෂණය සහ පිළිගැනීම, අනුවර්තීය ප්‍රමාණ පන්ති අනුව කුලීට ගන්නා පරිපාලිත පැකට් පිළිගැනීම
- `udp` (`net`, `hio_posix/udp`, `hio_reactor/udp` ද සමඟ සක්‍රීය): `UdpDriver` ක්‍රියාත්මක කිරීම, සමූහ සම්ප්‍රේෂණය සහ පිළිගැනීම, ECN සම්ප්‍රේෂණය සහ පිළිගැනීම, කොටස්වලට බෙදා යවීම
- `uds` (`net`, `hio_posix/uds`, `hio_reactor/uds` ද සමඟ සක්‍රීය): `UdsDriver` ක්‍රියාත්මක කිරීම, මාර්ග සහ අමූර්ත නාම අවකාශ සොකට්
- `fs` (`hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` ද සමඟ සක්‍රීය): `EpollFile`, `FsDriver`, `FsExtDriver`, [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) එන්ජිම බෙදාගැනීම
- `ktls` (`hio_linux_sys/ktls` ද සමඟ සක්‍රීය): `tcp` ද සමඟ සක්‍රීය කළ විට `EpollSock` විසින් `AsKtlsFd` ක්‍රියාත්මක කරයි; `ktls_supported` සොයාගැනීම් ප්‍රතිඵල වාර්තා කරන අතර, `install_ktls` විසින් `install_ktls_stream` මඟින් සම්ප්‍රේෂණ සහ පිළිගැනීමේ යතුරු ස්ථාපනය කරයි.
- `signal` (`hio_posix/signal`, `hio_linux_sys/signal` ද සමඟ සක්‍රීය): `SignalDriver`; සංඥා හැන්ඩ්ලර් hio_linux_sys හි `LinuxSignal` වේ.
- `shm` (`hio_linux_sys/shm` ද සමඟ සක්‍රීය): `ShmDriver` සහ `EpollShm`
- `proc` (`hio_linux_sys/proc` ද සමඟ සක්‍රීය): `ProcSpawnDriver`, `proc_spawn` සහ `proc_kill`
- `tty` (`hio_posix/tty` ද සමඟ සක්‍රීය): `TtyDriver` සහ `EpollRawGuard`
- `watch` (`hio_linux_sys/watch` ද සමඟ සක්‍රීය): `WatchDriver`, ඩිරෙක්ටරි නිරීක්ෂණය, ක්‍රියාවලි අවසන් වීම බලාසිටීම, මූලික විස්තරක බලාසිටීම සහ මවුන්ට් වගුව නිරීක්ෂණය වන `EpollMountWatch`

`fs` සහ `tcp` යන දෙකම සක්‍රීය කළ විට, `EpollDriver` විසින් අතිරේකව `SendFileHost` සහ `SendFileDriver` ක්‍රියාත්මක කරයි.

## File Layout

- `src/lib.rs`: module organization, feature gating සහ crate root public exports.
- `src/epoll/`: `EpollPlatform`、`EpollDriver`、`epoll` සිද්ධි චක්‍රය、පොදු සූදානම් තත්ත්වය `ReactorInner`、සහායුස ඉවත් කිරීම සහ `hio_slab::DeferQueue` ප්‍රමාදිත කොටු (ලේඛන ඉල්ලීම් වෙනස්වීම、සොකට්/සවාරි මුක්තිය).
- `src/wake.rs`: `eventfd` සහ `AwakeFlag` එකෙන් composed `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` implementation, `NetDriver` / `NetStdDriver` shared engine එකට forwarding, සහ read-side readiness cache gating (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` forwarding සහ `StreamVecHost` `MSG_NOSIGNAL` scatter send.
- `src/udp.rs`: `UdpDriver` forwarding සහ `UdpBatchHost` per-packet fallback.
- `src/uds.rs`: `UdsDriver` forwarding; path සහ abstract namespace shared engine එකෙන් encode කරනවා.
- `src/fs.rs`: opaque `EpollFile` handles, `FsBlockHost` binding සහ `FsDriver` forwarding; generic operations `hio_fsblock::op` එකෙන් provide කරනවා.
- `src/fs_ext.rs`: `FsExtDriver`, scatter-gather I/O, range locks, links සහ timestamps.
- `src/fs_bulk.rs`: hio_linux_sys batch directory scanning සහ volume info queries disk pool එකට execute කරලා hand off කරනවා.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys process-level signal registry එකට connect කරනවා.
- `src/watch.rs`: `WatchDriver` සහ `GenSlab`-based token slot table; directory, process exit සහ raw descriptor waiting.
- `src/mount.rs`: මවුන්ට් තාලය `EpollMountWatch` සහ `GenSlab` මත පදනම් වූ මවුන්ට් ස්ලොට් තාලය නිරීක්ෂණය කරයි; එකම නිරීක්ෂණයක් මත බහු බලාසිටීම් සඳහා එක් එක් `hio_slab::wait::WaitSet` එකක් ලියාපදිංචි කර ඇත; අවලංගු කිරීමේදී තමා පමණක් ඉවත් කරන අතර, සිදුවීම් පැමිණි විට ජීවත් බලාසිටීම් සියල්ල අවදි කරයි.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys process spawning implementation එකට bind කරනවා.
- `src/shm.rs`: `ShmDriver` සහ `EpollShm`.
- `src/splice.rs`: `SendFileHost` ක්‍රියාත්මක කිරීම, එක් කැඳවීමක උපරිම 1 MiB සහ එක් `libc::sendfile` කැඳවීමක්; `SendFileDriver` බෙදාගත් මූලාකෘති `send_file_range` වෙත ඉදිරිපත් කරන අතර, නැවත උත්සාහ කිරීම සහ පසුබැසීම hio_reactor තුළ සිදු වේ.
- `src/net_ext.rs`: `NetExtDriver` socket tuning සහ native handle export.
- `src/uds_pass.rs`: multi-descriptor passing, `MAX_PASS_FD` සහ send/receive helpers shared engine එකෙන්.
- `src/tty.rs`: terminal raw mode සහ size read/write.
- `tests/unit/`: `net.rs`、`mount.rs`、`watch.rs` සහ `epoll.rs` සූදානම් දර්ගා、ස්ලෝට් වගු සහ ප්‍රමාදිත කොටු පවතී; අන්තර්ගත පරීක්ෂණ `tests/` මූල පැතිකඩේ පිහිටා ඇත.
- Topology සහ clock hio_linux_sys එකෙන් provide කරනවා, මේ crate එක duplicate export කරන්නේ නෑ.

## Usage සහ Interface

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Other threads `EpollWake` clone කරලා `wake` call කරන්න පුළුවන්.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Base Driver සහ Cross-thread Wakeup

- `EpollPlatform` `Platform` implement කරනවා: `probe_topo` hio_linux_sys `LinuxTopo` return කරලා, `new_driver` current thread එකට bound `Rc<EpollDriver>` එකකුත් cross-thread clone කරන්න පුළුවන් `EpollWake` එකකුත් create කරනවා. `EpollDriver::new` private, construction all through මේ entry point එකෙන්.
- `EpollDriver` `IoDriver` implement කරනවා: `flush_submit` (ready model එකේ submission queue නැහැ, current round එකේ locked signal delivery count return කරනවා), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` descriptor return කරනවා) සහ `local_wake`.
- `EpollDriver::cfg()` විසින් ක්‍රියාත්මක වන `DriverCfg` ආපසු ලබා දෙයි: ගොඩනැගීමට පෙර පරාමිති වලංගු කිරීම, `SqPoll`, `IoPoll` සහ `napi` අඛණ්ඩ බලාසිටීම් ලෙස ඒකාකෘතික කිරීම, සොකට් බිසි-පරීක්ෂණ වෙන්කර ඇති වෙලාව සහ `setup_tier` එලෙසම තබා ගැනීම; `register_aux_drain` මඟින් දුර්වල ආශ්‍රිත ආශ්‍රය හරහා අතිරේක ඩ්‍රේන් හුක් ලියාපදිංචි කරයි; `fs` සක්‍රිය කළ පසු, `fs_pool_started` සහ `fs_pool` මඟින් අදාළ රවුන්ඩයේ ඩිස්ක් පූල් ක්‍රමය පිළිවෙළින් වාර්තා කර සක්‍රිය කරයි.
- `EpollWake` `RemoteWake` implement කරනවා, `wake` arbitrary thread එකක call කරන්න පුළුවන්. Handles `new_driver` එකෙන් generate කරලා, clones same `eventfd` share කරනවා; loop close වුණා ඊටපස්සේ calls no-op වෙනවා.
- `hio_posix::aux::AuxDrain::drain` current round එකේ processed entry count return කරනවා. `submit_wait` sleep කට පෙර සහ return කුරු වුණා ඊටපස්සේ registered sources drain කරනවා, core threads push කරපු entries timers wait කරන්නේ නෑ.

### Topology සහ Clock

- hio_linux_sys `LinuxTopo` `Topology` implement කරනවා, allowed logical CPUs read කරලා `pin_current`, `pin_verify` core-pinning provide කරනවා.
- hio_linux_sys `LinuxClock` `Clock` implement කරනවා, `now_ns` monotonic clock read කරනවා; `mono_now_ns` same clock එකේ nanosecond timestamp return කරනවා.
- `platform::IS_NATIVE` current build එක Linux platform එකට target වෙනවාද කියලා indicate කරනවා.

### Sockets සහ Buffers

`net` feature enable වෙන්න අවශ්‍යයි.

- `UnboundSock` any loop එකට belong කරන්නේ නැති descriptor wrap කරනවා, `AsRawFd` සහ `AsFd` implement කරනවා, `domain`, `sock_type` protocol family සහ type බැලුන්න, target core එකට by-value migrate කරනවා.
- `EpollSock` loop එකට adopted socket එකක්, `raw_fd`, `domain`, `sock_type` සහ `AsRawFd` provide කරනවා. මේ type එක cross-thread නෑ; close වුණා ඊටපස්සේ `raw_fd` `-1` return කරනවා.
- `EpollBufPool` සහ `EpollManagedBuf` [hio_buf](https://docs.rs/hio_buf) එකේ `ManagedBufPool` සහ `ManagedBuf` type aliases, backends අතර සමාන implementation share කරනවා.
- `EpollDriver` `NetDriver` implement කරනවා: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` සහ default `sock_drop`; additionally `NetStdDriver` implement කරලා, `sock_from_std_tcp` සහ `sock_from_std_udp` provide කරනවා.
- New descriptors all non-blocking සහ `FD_CLOEXEC` set කරලා, `SockCfg` අනුව address reuse, send/receive buffer, `IPV6_V6ONLY` ආදී options apply කරනවා.

### TCP සහ File Sending

`tcp` feature enable වෙන්න අවශ්‍යයි.

- `EpollDriver` `TcpDriver` implement කරනවා: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` සහ `tcp_shutdown`.
- `tcp_connect_with` first normal connection complete කරලා then first packet send කරනවා; async connection writable readiness signal ලෙස, `SO_ERROR` success rejection වෙන් කරලා.
- `tcp_recv_managed` kernel-delivered read readiness විතරයි accept කරලා, per-socket 3-bit adaptive size-class (K1/K2/K4/K16/K64, initial K4) pool blocks lease කරනවා: block capacity full read වුණා විට upgrade කරලා, consecutive short reads වුණා විට downgrade කරලා, `EAGAIN` current tier hold කරනවා. Hot path `FIONREAD` call කරන්නේ නෑ, `MSG_PEEK` stale edge verification අවශ්‍ය නෑ; `FIONREAD` `NetExtDriver::sock_fionread` public capability query interface ලෙස විතරයි remain කරනවා.
- Vector receive `readv` use කරලා, vector send `MSG_NOSIGNAL` එක්ක `sendmsg` use කරනවා, `iovec` 16 දක්වා stack එකේ, ඊට වැඩි විට heap එකට move කරලා `UIO_MAXIOV` limit එකට subject. `tcp_send_zc` `epoll` එකේ zero-copy path නෑ, `tcp_send` එකට සමාන.
- `fs` සහ `tcp` යන දෙකම එකවර සක්‍රීය කළ විට, `SendFileDriver::send_file_raw` ගොනු පරාසය බෙදාගත් සකස් `send_file_range` ට භාර දෙයි; සත්‍යාපනය, ලිවිය හැකි බිටුපත් පසුබස්වීම සහ දෝෂ වර්ගීකරණය සියල්ල hio_reactor තුළ සිදු වන අතර, මෙම crate එකෙන් `sendfile` එකක් පමණක් ධාවනය වේ. ශුන්‍ය දිගක් කපා හරිනුමට පෙර `Ok(0)` ආපසු ලබා දෙන අතර, `sendfile` එය ගොනුවේ අවසානය දක්වා යවන ලෙස අර්ථකථනය කරයි; දිග `i64` නිරූපණය කළ හැකි පරාසයට කපා හරිනු ලබන අතර, විත්‍යාසය පරාසයෙන් බාහිර වන්නේ දිග ශුන්‍යයට වඩා වැඩි විට පමණක් දෝෂයක් ලෙස දැනුම් දේ.
- `ktls` සක්‍රිය කළ පසු, `EpollSock` හි `AsKtlsFd` ක්‍රියාන්විතය `ktls_supported` මඟින් `probe_kernel_tls` හි කැෂ් ප්‍රතිඵලය වාර්තා කරයි; `install_ktls` විසින් `install_ktls_stream` හරහා ප්‍රවාහ-විරහිත හැන්ඩ්ලර් ප්‍රතික්ෂේප කිරීමෙන් පසු උත්පාදන සහ උත්පාදන යතුරු ස්ථාපනය කරයි; `EpollDriver` හි හැකියාතා බිටුව `ktls` යනු `all(tcp, ktls)` ට සමාන වන අතර, සක්‍රිය නොවන්නේ නම් එය false වේ.

### UDP Transfer

`udp` feature enable වෙන්න අවශ්‍යයි.

- `EpollDriver` `UdpDriver` පිළිවෙල කරයි: සමකාලීන සැකසුම් `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`; අසමකාලීන ආහාර/ප්‍රචාරණ `udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`; අ-අවහිර ඉක්මන් මාර්ග `try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`.
- එක කණ්ඩායමක ඉහළ සීමාව තීරණය වන්නේ කණ්ඩායම් ධාරිතාව මඟිනි. කණ්ඩායම් ප්‍රවේශ/ප්‍රතිදාන සඳහා ප්‍රමුඛව එක් වරක් `recvmmsg` සහ `sendmmsg` භාවිතයෙන් සම්පූර්ණ කණ්ඩායම සම්පූර්ණ කරන අතර, න්‍යෂ්ටිය විසින් ක්‍රියාත්මක නොකරන විට එකින් එක පැකට් `recvmsg` සහ `sendmsg` ට පසුබසී.
- `set_gro` මඟින් `UDP_GRO` සකසයි; `gso_max_seg` එක් වරක් පරීක්ෂණයක් සිදු කර `UDP_SEGMENT` සහාය හඳුනාගෙන, ලිපින පවුල අනුව භාරයේ ඉහළ සීමාව ආපසු ලබා දෙයි (IPv4 සඳහා 65507, IPv6 සඳහා 65487); පරීක්ෂණය අසාර්ථක වුවහොත් හෝ යළි සකසා ඇස්තුව අසාර්ථක වුවහොත් 1 ආපසු ලබා දෙයි; `udp_send_gso` කොටස් එකතු කර `UDP_SEGMENT` සහිත එක් `sendmsg` ක්‍රියාවකට යවයි, කොටස් ගණන කොටස් ධාරිතාව මඟින් සීමා වේ.
- Connected sockets destination addresses adoption සහ `udp_connect` cached peer වලින් validate කරලා, batch send per-batch `getpeername` call කරන්නේ නෑ; destination address mismatch වුණා විට `EISCONN` ලෙස reject කරනවා.

### Unix Domain Sockets

`uds` feature enable වෙන්න අවශ්‍යයි.

- `EpollDriver` `UdsDriver` implement කරනවා: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` සහ `uds_shutdown`, filesystem paths සහ first byte NUL abstract names support කරනවා.
- `uds_bind` `EADDRINUSE` encounter වුණා විට first probe කරනවා; still socket file විදියට තියෙන connection-refused stale entries විතරයි delete කරලා retry, active listeners සහ regular files unchanged.

### File Operations

`fs` feature enable වෙන්න අවශ්‍යයි.

- `EpollFile` `raw_fd`, `AsRawFd` සහ `Debug` provide කරනවා. Close වුණා ඊටපස්සේ `raw_fd` `-1` return කරනවා.
- `EpollDriver` `FsDriver` implement කරනවා: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, සහ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` `O_DIRECT` සහ cache-close hints support කරනවා; positioned I/O `pread` සහ `pwrite` use කරලා, shared file cursor move කරන්නේ නෑ; `file_sync` `SyncMode::Data` සහ `Barrier` `fdatasync` වලා, `Full` `fsync` වලා.
- `EpollDriver` `FsExtDriver` implement කරනවා: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` සහ `fs_set_time`.

### Signals

`signal` feature enable වෙන්න අවශ්‍යයි.

- `EpollDriver` `SignalDriver` implement කරනවා, `Cap::signal` `POSIX_SUPPORTED`, `signal_open`, `signal_next` සහ `signal_close` provide කරනවා; signal handles `hio_linux_sys::signal::LinuxSignal`, `io_uring` backend එකේ shared process-level signal registration සහ handlers එකම.
- Arming state driver එකේ cached, `signal_open` true set කරලා, `signal_close` සහ loop close විට real state refresh කරනවා; no listeners rounds signal state borrow කරන්නේ නෑ.

### බහු-ප්ලැට්‍ෆොර්ම ව්‍යුහය

Non-Linux targets වල crate body එක empty, driver, network, file, signal types නෑ. Upper workspaces macOS, Windows ආදී environments වල cross-platform compilation සහ checks complete කරන්න පුළුවන්.
