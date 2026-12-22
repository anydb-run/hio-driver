# hio_epoll

hio runtime માટે Linux ready-type backend. તે એકમાત્ર `epoll` descriptor પર single-core event loop ધરાવે છે, cross-thread wakeup, topology અને clock, socket readiness management, TCP, UDP, Unix domain socket, file operations, signal monitoring અને `sendfile` transfer પ્રદાન કરે છે.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) ને સીધું આ crate તરીકે વાપરવામાં આવી શકાય છે, અથવા ઓટોમેટિક મોડમાં કર્નેલે `io_uring` નો સમર્થન ન હોય (દા.ત. 5.1 થી નીચે) અથવા કન્ટેનર પર્મિશન મર્યાદિત હોય ત્યારે આ crate પર fallback થાય છે. બંને એક જ public type set અને [hio_trait](https://docs.rs/hio_trait) driver contract શેર કરે છે; upper-layer protocol ને actual backend વિશે જાણવાની જરૂર નથી.

`epoll` regular files દ્વારા driven થઈ શકતું નથી, disk-related calls on-demand start થતા shared disk pool thread પર hand-off થાય છે, completion events wakeup સાથે event loop માં પાછા આવે છે.

## મુખ્ય લક્ષણો

- Single-descriptor event loop: `epoll_create1` લૂપ create કરે છે, `epoll_pwait2` નેનોસેકન્ડ timeout સાથે readiness collect કરે છે (પૂર્વ kernel માં ceiling-મિલિસેકન્ડ `epoll_wait` પર fallback), એક round માં 128 events સુધી, idle reclaim પછી 32 slots preserve કરે છે.
- Edge-triggered: સોકેટ adopt થાય ત્યારે `EPOLLIN | EPOLLET | EPOLLRDHUP` read interest એકવાર જ register થાય છે; read-side edge માત્ર વાસ્તવિક state transition જ report કરે છે. `EPOLLET` registration item પ્રમાણે કાર્યરત થાય છે, event bit પ્રમાણે નહીં, તેથી write interest `EPOLLOUT` પણ edge-triggered છે: તે writer પ્રથમ વાર park થાય ત્યારે એ જ registration માં merge થઈ persistent બને છે; તે પછી દરેક write `EAGAIN` મળે ત્યારે કર્નેલ નવો writable edge report કરે છે, steady-state write parking `EPOLL_CTL_MOD` ઉત્પન્ન કરતી નથી. દરેક સોકેટ માટે કર્નેલે નોંધાયેલો interest pattern રકોડ કરવામાં આવે છે; માત્ર પ્રથમ વાર equip થાય ત્યારે જ registration બદલવામાં આવે છે; modification નિષ્ફળ થાય ત્યારે cached ready bit clear થાય છે અને error આગામી wait ને સોંપવામાં આવે છે, ક્યારેય ready તરીકે ગણાવાતી નથી.
- Read-side readiness cache gating: એક read buffer capacity થી ઓછું return કરે ત્યારે socket drain થઈ ગયું તે દર્શાય છે, તાબાદ `RD_READY` / `RD_ASSUMED` clear થાય છે, next receive `epoll_pwait2` પર park થાય છે; full window read થાય ત્યારે cache bit preserve થાય છે, edge-triggered kernel same readable state માટે ફરી report કરતું નથી, cache bit ને next receive kernel માં સીધું પ્રવેશ કરાવે છે અને permanently park થતું નથી. Zero-byte result (peer half-close) માં પણ cache bit preserve થાય છે, subsequent reads સીધા 0 return કરે છે. Module documentation આ "drain to `EAGAIN` અથવા full window preserve" invariant નો ઉલ્લેખ કરે છે.
- Ready cache અને generation validation: handle wrapper shared engine ની [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` શેર કરે છે, સીધું `Rc<SockReady>` ધરાવે છે; hot path cached bit વાંચે છે, driver ને borrow ન કરે અને table પણ query ન કરે; `SockReadyTable` દરેક slot માટે `ReadyKey` generation validate કરે છે, late-arriving kernel event released કે reused slot પર hit ન થાય.
- Half-close અને stale error isolation: `EPOLLRDHUP` ને `RD_EOF` તરીકે record થાય છે, ફક્ત peer ની write-side close દર્શાવે છે, write wait ને wake નથી કરતું; `WouldBlock` મળતા cache bits અને stale `RD_ERR` clear થાય છે, હજી existing error next `EPOLLERR` દ્વારા report થાય છે.
- Signal-free sending: `send` path unified રીતે `MSG_NOSIGNAL` સાથે, peer reset error તરીકે return થાય છે, `SIGPIPE` ઉત્પન્ન થતું નથી.
- Socket busy-polling: `DriverCfg.net_busy_poll_us` non-zero હોય ત્યારે, adopted sockets (including `sock_from_std_tcp` / `sock_from_std_udp`) માટે એકવાર `SO_BUSY_POLL` set થાય છે, અને calling thread ના current core પર `SO_INCOMING_CPU` set થાય છે, network stack ને તે socket ના receive softirq ને same core પર રાખવા માટે. Kernel ને કોઈ પણ option support ન હોય અથવા reject કરે ત્યારે ફક્ત default interrupt path preserve થાય છે, adoption સફળ રહે છે.
- Cross-thread wakeup: `EpollWake` `eventfd` અને shared `AwakeFlag` માંથી બને છે. Target loop running હોય ત્યારે ફક્ત flag set થાય છે, target about-to-sleep વખતે counter write થાય છે; loop close પછી wakeup no-op છે.
- Clean round zero-borrow: Signal arming state `EpollDriver` પર cache થાય છે, no listener હોય ત્યારે entire round signal state borrow skip થાય છે; four thread-local deferred-release queues first empty-check, empty round માં no weak-ref downgrade અને queue borrow નથી થતું.
- Generation slot table reuse: Directory / process / raw descriptor listeners અને mount listener ના slots [hio_slab](https://docs.rs/hio_slab) ના `GenSlab` દ્વારા maintain થાય છે, index અને generation પર O(1) locate, delayed kernel events released અથવા reused slot પર hit થતી નથી.
- Shared listen persistent registration: driver નું પોતાનું directory watch એક `inotify` descriptor શેર કરે છે, પ્રથમ વાર વાપરવામાં આવે ત્યારે એકવાર register થાય છે, તે પછી માત્ર one-shot interest re-arm થાય છે, wait સમાપ્ત થયા પછી kernel registration માં addition કે deletion ન થાય; external `LinuxDirWatch` દરેક wait માં સ્વતંત્ર slot નો ઉપયોગ કરી પોતાનો descriptor register કરે છે, close થાય ત્યારે descriptor સાથે release થઈ જાય છે, multiple concurrent paths ને અલગ waker મળે છે; deferred release queue દ્વારા descriptor ની ownership રહે છે, late-arriving unregistration reuse થયેલા same-number ના નવા registration ને ખોટી રીતે delete ન કરે.
- Shared foundation reuse: [hio_posix](https://docs.rs/hio_posix) file thread pool અને socket helpers પ્રદાન કરે છે, [hio_linux_sys](https://docs.rs/hio_linux_sys) topology, clock, signal engine, batch directory scan, process spawn, shared memory, file watching અને raw descriptor polling પ્રદાન કરે છે, બંને Linux backends એ જ implementation share કરે છે.
- Kernel-internal zero-copy: `fs` અને `tcp` બંને એકસાથે enable થાય ત્યારે `SendFileHost` implement થાય છે, `libc::sendfile` દ્વારા file range ને streaming socket માં મોકલવામાં આવે છે, single-call upper limit તે hook ના `TRANSFER_MAX` દ્વારા આપવામાં આવે છે (1 MiB); દરેક chunk call પહેલા cached writable bit check કરવામાં આવે છે, ready ન હોય ત્યારે જ park થાય છે, send buffer પૂરું થયા પછી આગલા round ના write-ready થી resume થાય છે.
- Synchronous destruction: `EpollSock` નું `Drop` calling thread પર cancellation-safe રીતે interest deregister, slot return, descriptor close અને parked task wake કરે છે; `EpollFile` `Rc<OwnedFd>` દ્વારા descriptor share કરે છે, in-flight operations દરેક clone ધરાવે છે, last holder close કરે છે. Upper-layer default `sock_drop` / `file_drop` દ્વારા handle directly discard કરે છે, release માં task dispatch નથી થતું.
- ઑર્થોગોનલ ફીચર સ્લાઇસો: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` દરેક અલગથી ગેટેડ છે અને જરૂર મુજબ સંબંધિત પ્રિમિટિવ્ઝ ઉમેરાય છે; નોન-Linux ટાર્ગેટ્સ પર પણ કમ્પાઇલ થઈ શકે છે。

## Feature gating

- ડિફૉલ્ટ ખાલી સુવિધા: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (સાથે `hio_posix/net`, `hio_reactor/net`, `hio_buf` enable થાય છે): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, સોકેટ ready state અને `NetDriver` / `NetStdDriver`
- `tcp` (સાથે `net`, `hio_posix/tcp`, `hio_reactor/tcp` enable થાય છે): `TcpDriver` implementation, vector I/O, adaptive size-class leased chunk દ્વારા managed receive
- `udp` (સાથે `net`, `hio_posix/udp`, `hio_reactor/udp` enable થાય છે): `UdpDriver` implementation, batch I/O, ECN I/O અને segment send
- `uds` (સાથે `net`, `hio_posix/uds`, `hio_reactor/uds` enable થાય છે): `UdsDriver` implementation, path અને abstract namespace socket
- `fs` (સાથે `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` enable થાય છે): `EpollFile`, `FsDriver`, `FsExtDriver`, [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) engine શેર
- `ktls` (સાથે `hio_linux_sys/ktls` enable થાય છે): `tcp` સાથે enable થાય ત્યારે `EpollSock` `AsKtlsFd` implement કરે છે, `ktls_supported` probe result report કરે છે, `install_ktls` `install_ktls_stream` દ્વારા send/receive key install કરે છે
- `signal` (સાથે `hio_posix/signal`, `hio_linux_sys/signal` enable થાય છે): `SignalDriver`, signal handle hio_linux_sys નું `LinuxSignal` છે
- `shm` (સાથે `hio_linux_sys/shm` enable થાય છે): `ShmDriver` અને `EpollShm`
- `proc` (સાથે `hio_linux_sys/proc` enable થાય છે): `ProcSpawnDriver`, `proc_spawn` અને `proc_kill`
- `tty` (સાથે `hio_posix/tty` enable થાય છે): `TtyDriver` અને `EpollRawGuard`
- `watch` (સાથે `hio_linux_sys/watch` enable થાય છે): `WatchDriver`, directory watch, process exit wait, raw descriptor wait અને mount table watch `EpollMountWatch`

`fs` અને `tcp` બંને એકસાથે enable થાય ત્યારે, `EpollDriver` addition માં `SendFileHost` અને `SendFileDriver` implement કરે છે.

## File layout

- `src/lib.rs`: Module organization, feature gating અને crate root public exports.
- `src/epoll/`：`EpollPlatform`、`EpollDriver`、`epoll` ઇવેન્ટ લૂપ、શેર્ડ રેડીનેસ સ્થિતિ `ReactorInner`、સહાયક ડ્રેનિંગ અને `hio_slab::DeferQueue` ડિફર્ડ ક્યૂ（રાઇટ-ઇન્ટરેસ્ટ ફેરફારો、સોકેટ/લિસનર મુક્તિ）。
- `src/wake.rs`: `eventfd` અને `AwakeFlag` માંથી બનેલો `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` implementation, `NetDriver` / `NetStdDriver` shared engine પ્રમાણે forwarding, અને read-side readiness cache gating (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` forwarding અને `StreamVecHost` નું `MSG_NOSIGNAL` scatter sending.
- `src/udp.rs`: `UdpDriver` forwarding અને `UdpBatchHost` નો per-packet fallback.
- `src/uds.rs`: `UdsDriver` forwarding; path અને abstract namespace shared engine દ્વારા encode થાય છે.
- `src/fs.rs`: Opaque `EpollFile` handle, `FsBlockHost` binding અને `FsDriver` forwarding; general operations `hio_fsblock::op` દ્વારા પ્રદાન થાય છે.
- `src/fs_ext.rs`: `FsExtDriver`, scattered/gathered I/O, range locking, symlinks અને timestamps.
- `src/fs_bulk.rs`: hio_linux_sys નું batch directory scan અને volume query disk pool પર execute કરાવે છે.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys ના process-level signal registry ને connect કરે છે.
- `src/watch.rs`: `WatchDriver` અને `GenSlab`-based token slot table; directory, process exit અને raw descriptor wait.
- `src/mount.rs`: માઉન્ટ ટેબલ `EpollMountWatch` અને `GenSlab` પર આધારિત માઉન્ટ સ્લોટ ટેબલને ટ્રેક કરે છે; એક જ લિસનર પરનાં બહુવિધ વેઇટમાં દરેકની એક `hio_slab::wait::WaitSet` એન્ટ્રી નોંધાયેલી હોય છે, કેન્સલેશન માત્ર પોતાની એન્ટ્રી દૂર કરે છે, અને ઇવેન્ટ આવતાં બધા જીવિત વેઇટર્સ જાગે છે.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys ના process spawn implementation બાંધે છે.
- `src/shm.rs`: `ShmDriver` અને `EpollShm`.
- `src/splice.rs`: `SendFileHost` implementation, single-call upper limit 1 MiB અને એક `libc::sendfile`; `SendFileDriver` shared skeleton `send_file_range` તરફ forward કરે છે, retry અને backoff hio_reactor માં છે.
- `src/net_ext.rs`: `NetExtDriver` નું socket tuning અને native handle export.
- `src/uds_pass.rs`: Multi-descriptor passing, `MAX_PASS_FD` અને I/O helpers shared engine માંથી.
- `src/tty.rs`: Terminal raw mode અને size I/O.
- `tests/unit/`：`net.rs`、`mount.rs`、`watch.rs` અને `epoll.rs` રેડીનેસ ગેટિંગ、સ્લોટ ટેબલ્સ અને ડિફર્ડ ક્યૂઝને આવરી લે છે；ઇન્ટિગ્રેશન ટેસ્ટ્સ `tests/` રૂટ ડિરેક્ટરીમાં છે。
- Topology અને clock hio_linux_sys દ્વારા પ્રદાન થાય છે, આ crate ફરી export નથી કરતું.

## Usage અને interface

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // અન્ય thread માં `EpollWake` clone કરી `wake` કૉલ કરી શકાય છે.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Foundation driver અને cross-thread wakeup

- `EpollPlatform` `Platform` implement કરે છે: `probe_topo` hio_linux_sys નું `LinuxTopo` return કરે છે, `new_driver` current thread ને bound `Rc<EpollDriver>` અને cross-thread clonable `EpollWake` create કરે છે. `EpollDriver::new` private છે, construction unified રીતે આ entry થી થાય છે.
- `EpollDriver` `IoDriver` implement કરે છે: `flush_submit` (ready model માં submit queue નથી, current round માં locked signal delivery count return કરે છે), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` descriptor return કરે છે) અને `local_wake`.
- `EpollDriver::cfg()` અસરમાં આવતો `DriverCfg` પાછો આપે છે: કન્સ્ટ્રક્શન પહેલાં પેરામીટરોની ચકાસણી કરવામાં આવે છે, `SqPoll`, `IoPoll` અને `napi` ને ઇન્ટરપ્ટ-વેઇટમાં એકરૂપ કરવામાં આવે છે, જ્યારે સોકેટ બઝી-પોલિંગ બજેટ અને `setup_tier` જેમનાં છે તેમ જ રાખવામાં આવે છે; `register_aux_drain` વેક રેફરેન્સવાળો સહાયક ડ્રેઇન હૂક નોંધાવે છે; `fs` સક્રિય કર્યા પછી, `fs_pool_started` અને `fs_pool` અનુક્રમે આ લૂપના ડિસ્ક પૂલની જાણ કરે છે અને તેને શરૂ કરે છે.
- `EpollWake` `RemoteWake` implement કરે છે, `wake` કોઈ પણ thread પર કૉલ કરી શકાય છે. Handle `new_driver` દ્વારા generate થાય છે, clone same `eventfd` share કરે છે; loop close પછી calls no-op થાય છે.
- `hio_posix::aux::AuxDrain::drain` current round માં processed entry count return કરે છે. `submit_wait` sleep પહેલાં અને return પછી registered sources દરેક વારે drain કરે છે, core thread દ્વારા push થયેલો entries timer નું રાહ ન લેવાય.

### Topology અને clock

- hio_linux_sys નું `LinuxTopo` `Topology` implement કરે છે, available logical CPUs વાંચે છે અને `pin_current`, `pin_verify` core binding પ્રદાન કરે છે.
- hio_linux_sys નું `LinuxClock` `Clock` implement કરે છે, `now_ns` monotonic clock વાંચે છે; `mono_now_ns` same clock નું નેનોસેકન્ડ timestamp return કરે છે.
- `platform::IS_NATIVE` current build Linux platform માટે છે કે નહીં તે દર્શાવે છે.

### Socket અને buffer

`net` feature enable કરવું પડશે.

- `UnboundSock` અનુબદ્ધ કોઈ loop ના descriptor ને wrap કરે છે, `AsRawFd` અને `AsFd` implement કરે છે, `domain`, `sock_type` દ્વારા protocol family અને type જોઈ શકાય છે, અને by-value target core પર migrate થઈ શકે છે.
- `EpollSock` loop દ્વારા adopted socket છે, `raw_fd`, `domain`, `sock_type` અને `AsRawFd` પ્રદાન કરે છે. આ type cross-thread નથી થઈ શકતું; close પછી `raw_fd` `-1` return કરે છે.
- `EpollBufPool` અને `EpollManagedBuf` [hio_buf](https://docs.rs/hio_buf) માં `ManagedBufPool` અને `ManagedBuf` ના type aliases છે, અન્ય backends સાથે same implementation share કરે છે.
- `EpollDriver` `NetDriver` implement કરે છે: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` અને default `sock_drop`; additionally `NetStdDriver` implement કરે છે, `sock_from_std_tcp` અને `sock_from_std_udp` પ્રદાન કરે છે.
- Nવા descriptors unified રીતે non-blocking અને `FD_CLOEXEC` set થાય છે, અને `SockCfg` પ્રમાણે address reuse, I/O buffer અને `IPV6_V6ONLY` જેવા options apply થાય છે.

### TCP અને file sending

`tcp` feature enable કરવું પડશે.

- `EpollDriver` `TcpDriver` implement કરે છે: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` અને `tcp_shutdown`.
- `tcp_connect_with` first regular connection complete કરી પછી first packet મોકલે છે; async connection writable readiness ને signal તરીકે વાપરે છે, અને `SO_ERROR` દ્વારા success અને rejection વચ્ચે અંતર જોડે છે.
- `tcp_recv_managed` માત્ર કેનલ દ્વારા પૂરા પાડવામાં આવેલું રીડ-રેડીનેસ ક્ષેત્ર સ્વીકારે છે; દરેક સોકેટ માટે 3-બિટ અદાપ્ટિવ સાઇઝ ક્લાસ (K1/K2/K4/K16/K64, પ્રારંભિક K4) નો ઉપયોગ કરીને પૂલ બ્લોક ભાડે લે છે: બ્લોક ક્ષમતા સંપૂર્ણપણે વાંચાય ત્યારે એક સ્તર ઉપર, સીધા ટૂંકા વાંચનો પછી એક સ્તર નીચે, `EAGAIN` વર્તમાન સ્તર જાળવે છે. હોટ પાથ હવે `FIONREAD` કોલ કરતું નથી, અને `MSG_PEEK` વડે પૂર્વ-અવસથા કિનારાઓ ફરી ચકાસવાની પણ જરૂર નથી; `FIONREAD` ફક્ત `NetExtDriver::sock_fionread` પ્રકાશિત ક્ષમતા-પૂછપેછ ઇન્ટરફેસ તરીકે જ રાખવામાં આવે છે.
- Vector receive `readv` વાપરે છે, vector send `MSG_NOSIGNAL` સાથે `sendmsg` વાપરે છે, 16 `iovec` સુધી stack પર, તેથી વધુ heap પર move થાય છે અને `UIO_MAXIOV` થી limit થાય છે. `tcp_send_zc` `epoll` પર zero-copy path નથી, `tcp_send` સમાન છે.
- `fs` અને `tcp` બંને એકસાથે સક્રિય હોય ત્યારે, `SendFileDriver::send_file_raw` ફાઇલની રેન્જને શેર કરેલા સ્કેલેટન `send_file_range` પર સોંપે છે; ચકાસણી, લખામણી બિટનું પીછેહઠ અને ત્રુટિ વર્ગીકરણ hio_reactorમાં થાય છે, આ crate માત્ર એક વાર `sendfile` કરે છે. શૂન્ય લંબાઈને ક્લેમ્પ કરતા પહેલાં `Ok(0)` પરત કરવામાં આવે છે, અને `sendfile` તેને ફાઇલના અંત સુધી મોકલવા તરીકે અર્થઘટન કરે છે; લંબાઈ `i64` દ્વારા દર્શાવી શકાય તેવા અંતરાલ પ્રમાણે કાપવામાં આવે છે, અને ઓફસેટની સીમા પાર થવાની ત્રુટિ માત્ર લંબાઈ શૂન્યથી વધુ હોય ત્યારે જ મુકાય છે.
- `ktls` સક્રિય કર્યા પછી, `EpollSock` ના `AsKtlsFd` અમલીકરણ `ktls_supported` દ્વારા `probe_kernel_tls` ના કૅશ કરેલા પરિણામની જાણ કરે છે; `install_ktls` પહેલાં `install_ktls_stream` દ્વારા નોન-સ્ટ્રીમિંગ હેન્ડલને નકાર્યા પછી ટ્રાન્સમિટ અને રિસીવ કીઓ ઇન્સ્ટોલ કરે છે; `EpollDriver` નો કેપેબિલિટી-બિટ `ktls` એ `all(tcp, ktls)` બરાબર હોય છે, અને સક્રિય ન હોય ત્યારે તેનું મૂલ્ય ખોટું હોય છે.

### UDP transfer

`udp` feature enable કરવું પડશે.

- `EpollDriver` `UdpDriver` અમલમાં મૂકે છે：`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok` સિંક્રનસ રીતે ગોઠવે છે；`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso` અસિંક્રનસ ટ્રાન્સમિશન/પ્રાપ્તિ；`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso` નોન-બ્લોકિંગ ફાસ્ટ પાથ。
- એક જ બેચની મહત્તમ મર્યાદા બેચ ક્ષમતા દ્વારા નક્કી થાય છે. બેચના રિસિપ્શન અને સેન્ડિંગ માટે પ્રાથમિકતાથી એક જ `recvmmsg` અને `sendmmsg` વડે આખી બેચ પૂર્ણ કરવામાં આવે છે, કર્નેલમાં અમલવારી ન હોય ત્યારે પેકેટ-દર-પેકેટ `recvmsg` અને `sendmsg` પર પાછળ હટવામાં આવે છે.
- `set_gro` `UDP_GRO` સેટ કરે છે; `gso_max_seg` એક જ પ્રયત્ન-આધારિત સેટ કરીને `UDP_SEGMENT` સમર્થનની તપાસ કરે છે અને એડ્રેસ ફેમિલી મુજબ પેલોડ મહત્તમ મર્યાદા પરત કરે છે (IPv4 માટે 65507, IPv6 માટે 65487); તપાસ અસફળ અથવા રીસેટ અસફળ હોય ત્યારે 1 પરત કરે છે; `udp_send_gso` સેગમેન્ટોને એક જ `UDP_SEGMENT` સાથેના `sendmsg`માં મળાવે છે, અને સેગમેન્ટની સંખ્યા સેગમેન્ટેશન ક્ષમતા દ્વારા મર્યાદિત છે.
- Connected socket નું destination address adoption અને `udp_connect` cache કરેલો peer દ્વારા validate થાય છે, batch sending માં per-batch `getpeername` કૉલ નથી થતું; destination address match ન થાય ત્યારે પણ `EISCONN` દ્વારા reject થાય છે.

### Unix domain socket

`uds` feature enable કરવું પડશે.

- `EpollDriver` `UdsDriver` implement કરે છે: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` અને `uds_shutdown`, file system path અને NUL first-byte abstract names support કરે છે.
- `uds_bind` `EADDRINUSE` મળ્યા પછી first path probe કરે છે; ફક્ત હજી socket file હોય અને stale entry connection reject કરતું હોય ત્યારે delete કરીને retry થાય છે, active listener અને regular files unchanged રહે છે.

### File operations

`fs` feature enable કરવું પડશે.

- `EpollFile` `raw_fd`, `AsRawFd` અને `Debug` પ્રદાન કરે છે. Close પછી `raw_fd` `-1` return કરે છે.
- `EpollDriver` `FsDriver` implement કરે છે: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, તથા `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` `O_DIRECT` અને cache-bypass hints support કરે છે; positioned I/O `pread` અને `pwrite` વાપરે છે, shared file cursor move નથી કરતું; `file_sync` માં `SyncMode::Data` અને `Barrier` `fdatasync` વાપરે છે, `Full` `fsync` વાપરે છે.
- `EpollDriver` `FsExtDriver` implement કરે છે: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` અને `fs_set_time`.

### Signals

`signal` feature enable કરવું પડશે.

- `EpollDriver` `SignalDriver` implement કરે છે, `Cap::signal` `POSIX_SUPPORTED` છે, અને `signal_open`, `signal_next` અને `signal_close` પ્રદાન કરે છે; signal handle `hio_linux_sys::signal::LinuxSignal` છે, `io_uring` backend સાથે same process-level signal registration અને handler share કરે છે.
- Arming state driver પર cache થાય છે, `signal_open` true set કરે છે, `signal_close` અને loop close વખતે actual state પ્રમાણે refresh થાય છે; no listener round માં signal state borrow નથી થતું.

### ક્રોસ-પ્લેટફોર્મ બિલ્ડ

Non-Linux targets પર crate body ખાલી છે, driver, network, file અને signal types અસ્તિત્વમાં નથી. Upper-layer workspace આથી macOS, Windows વગેરે environments માં cross-platform compilation અને check complete કરી શકે છે.
