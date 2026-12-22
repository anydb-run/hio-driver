# hio_reactor

Ang shared socket engine ng ready-state backends ng hio, na ginagamit mula sa Linux `epoll` at macOS `kqueue`: per-core ready cache, generational ready table, lahat ng operasyon ng stream / datagram / Unix domain, at return hooks ng managed buffer pool.

Ang readiness waiting, `EAGAIN` retry, batch metadata decoding, at buffer rental logic ng dalawang backend ay eksaktong pareho; ang pagkakaiba ay nasa registration calls at ilang policy constants lamang. Pagkatapos pag-isag ang engine sa iisang lugar, ang mga backend ay may event loop, public handle types, at platform system calls lamang.

## Pangunahing Kakayahan

- Per-core ready cache: bawat socket ay may sariling cached ready bits at wake-up; ang hot path ay direkang nabububas ang handle nang hindi pinagmamay-ari ang driver o hinahanap sa table; ang loop ay may weak slots lamang upang ibalik ang kernel events bilang handle.
- Segmented generational ready table: ang mga slot ay nahahati sa mga `READY_PER_SEG` segments; ang generational number ay nag-a-increment at nag-re-wrap upang maiwasan ang lumang events na tumama sa recycled slots; ang idle tail segments ay pinapaiksi sa recycling round, ang mga empty middle segments ay naa-reset in-place, at ang active loop ay hindi piniwakes ng recycling timer.
- Static monomorphization: ang `ReactorHost` ay naglalarawan lamang ng registration, write-ready arming, recycling hooks, at platform policy; ang mga shared types tulad ng `Sock<H>` at `SockReadyTable` ay na-monomorphize sa bawat backend sa compile time, walang dynamic dispatch.
- Unified protocol implementation: stream, datagram, Unix domain, extended options, at `SCM_RIGHTS` descriptor passing ay isang implementation lamang; ang mga backend ay nangangailangan lamang ng `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` macros; ang contract forwarding ay na-generate sa compile time.
- Platform differences are cohesive: ang Linux on-demand write-ready, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, at ang Darwin always-on dual filters, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` ay lahat nag-collapse sa `ReactorHost` constants at `UdpBatchHost` / `StreamVecHost` / `SendFileHost` hooks; ang `SendFileHost` ay may declaration ng single-call limit at single kernel call lamang.
- Managed buffers stay on the owning core: ang buffer pool ay may weak recycle hook lamang (`hio_slab::WeakHookList`); ang actual blocks ay may-ari pa rin ng pool at na-recycle sa core na gumawa nito; ang idle connections ay walang read buffer.
- Connected datagrams: ang `udp_send_connected` / `try_send_connected` ay hindi kasama ang destination address, diretso papuntang `send`, upang maiwasan ang `EISCONN` sa connected socket.
- Peer cache: ang adoption at `udp_connect` ay nagre-record ng peer ng connected datagram socket; gamit ito upang i-verify ang destination address kapag nagpapadala, hindi na tinatawag ang `getpeername` bawat tawag; kapag nabigo ang connection, muling nababasa ang kernel; ang cache ay sumasalamin sa tunay na estado lamang.
- Datagram tuning: ang `SockReady` ay naglilingkod ng Linux `UdpAux` GSO probe state; ang `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, at `dont_frag_ok` ay ipinasa sa `hio_posix::udp` at `hio_posix::net`; ang dalawang backend ay may parehong konklusyon para sa iisang socket.
- Speculative read fast path: ang managed packet reception ay kung ang cached kernel read-ready ay valid pa, susubukang magbasa bago mag-park; ang data na nating na-cause sa full window ay hindi na naghihintay ng susunod na kernel event; ang tinanggihan ng interest change ay ipapadala pa rin ang error.

## Feature Gates

- Default ay walang laman: `ReactorInner` (empty state kapag walang network part)
- `net` (sabay buksan ang `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, ready table, stream send/receive at extended options
- `tcp` (sabay buksan ang `net`, `hio_posix/tcp`, `hio_posix/fs`): TCP bind/listen/connect, managed receive, scatter-gather I/O, `StreamVecHost` at send file skeleton `send_file_range`
- `udp` (sabay buksan ang `net`, `hio_posix/udp`): datagram send/receive, batch window, ECN, GSO (Linux; macOS ay equivalent no-op), `UdpBatchHost`
- `uds` (sabay buksan ang `net`, `hio_posix/uds`): Unix domain bind/connect/listen at `SCM_RIGHTS` descriptor passing

Non-Unix targets ay walang module na nocompile; ang crate ay naging possible pa ring buksan, convenient para sa full workspace slice check.

## File Layout

- `src/lib.rs`: module organization at platform gating.
- `src/host.rs`: `ReactorHost` contract at `ReactorInner` shared state.
- `src/ready.rs`: `SockReady` cache (kasama ang Linux GSO probe state at datagram peer cache), `ReadyEvent` decoding at `SockReadyTable` generational table.
- `src/net.rs`: `Sock`, `UnboundSock`, socket open/adopt/close, readiness waiting at managed buffer pool, peer cache access.
- `src/op.rs`: shared ready retry loop (ready bits → system call → `EINTR` retry / `EAGAIN` park) para sa lahat ng socket operations.
- `src/send_file.rs`: `SendFileHost` hooks at `send_file_range`; ang file range validation, writable bit backoff, short transfer accumulation, file end detection, at error classification ay lahat nasa iisang lugar.
- `src/tcp.rs`: stream operations at `StreamVecHost` scatter send hooks.
- `src/udp.rs`: datagram batch table, ECN decoding, GSO window, connected send at `UdpBatchHost` hooks.
- `src/uds.rs`: Unix domain stream operations.
- `src/net_ext.rs`: extended socket options, non-consuming peek at scatter datagrams.
- `src/uds_pass.rs`: `SCM_RIGHTS` descriptor passing.
- `tests/unit/ready.rs`: ready cache at generational slot table unit tests; `tests/ready.rs`, `tests/udp.rs`, at `tests/tcp_vec.rs` ay saklaw ng public paths.

## Paggamit at Interface

Ang mga example sa ibaba ay nangangailangan ng `net` feature:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Buksan ang socket na hindi pa naka-adopt sa loop; maaaring ilipat sa ibang thread patungo sa target core bago i-adopt.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Mga Socket Handle

`UnboundSock` ay kumakatawan sa hindi pa naka-register na descriptor, maaaring i-move sa ibang thread; `sock_adopt` ay nag-a-adopt sa target core, `sock_from_std_tcp` at `sock_from_std_udp` ay kumukuha ng standard library handle. `Sock<H>` ay kumakatawan lamang sa isang core, `ready` ay naghahatid ng sariling readiness cache, `belongs_to` ay nag-verify ng pag-aari.

### Readiness Table

`SockReadyTable` ay gumagamit ng segmented slots at code upang ipangalaga ang handle, `ReadyKey` ay nagsasagawa ng encoding sa kernel event key; `SockReady` ay nag-cache ng read/write readiness, EOF at error bits, ang hot path ay direktang nabububas ang handle, hindi humihingi ng driver.

### Pagpadala ng File

Kailangang i-enable ang `tcp` feature. `send_file_range` ay nagpapadala ng file range sa stream socket, bawat block ay isang kernel call, ang payload ay hindi dumadaan sa user space:

- Ang ownership check ng handle at ang close check ay nanguna bago ang anumang paghihintay: kapag ang handle ay hindi naka-own sa loop na ito o ang descriptor ay naka-close na, direktang nagbabagong error.
- Tanggap lang ang stream socket, ang datagram handle ay nagbabalik ng `InvalidInput`.
- Ang zero-length ay bago ang clamp ay nagbabalik ng `Ok(0)`: ang `sendfile` ay tinuturing na zero-length ay padala hanggang sa dulo ng file, kaya hindi ito maipagbigay sa kernel, kaya kahit out-of-bounds ang offset pero zero ang length, walang error.
- Ang length ay in-clamp base sa remaining representable range ng signed offset ng kernel, kapag out-of-range ang offset ay nagbabagong error, kapag zero ang result ng clamp ay parehong nagbabalik ng `Ok(0)`.
- Bawat round, una nang sinusuri ang cached writable bit, kahit hindi ready ay naghihintay ng write-ready, ang spurious wake-up ay hindi magpapatakas ng isang kernel call na tiyak na mababigo.
- Bawat block ay nagsisimula sa `off + naka-send`, ang length ay hindi lalampas sa `SendFileHost::TRANSFER_MAX`; bawat round pagkatapos ng paghihintay ay muli na in-resolve ang target descriptor, ang naka-close na handle ay hindi magpapaabot ng stale descriptor sa kernel.
- Una nang idarag ang progress ng current step bago ang check ng file end: kapag ang call ay tagumpay pero walang progress, tatapos base sa naka-send na amount.
- `EINTR` ay direksong retry, `WouldBlock` ay nililinis ang writable bit bago paandarin sa susunod na round, ang iba pang error ay na-throw pataas.
- Ang backend ay naglalaan lang ng `SendFileHost::TRANSFER_MAX` at `send_file_step`: ang una ay ang limit per block, ang pangalawa ay nagbabalik ng resulta ng kernel call at ang bilang ng bytes na na-progress, ang signal interruption ay parehong na-report, ang classification ay pinagkakailalanan ng skeleton.

### Pag-integrate ng Backend

`ReactorHost` ay naglalarawan lang ng registration, write-ready arming, reclamation hook at platform policy; `ReactorInner` ay nag-iipon ng shared state at weak reclamation hook. Pagkatapos mag-implement ng `ReactorHost` sa bawat backend, ang stream, datagram at Unix domain operations ay ginagawa ng monomorphization ng crate na ito.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` ay gumagawa ng forwarding implementation para sa `*Driver`, ang backend ay nananatiling may public handle, platform system call at ilang hook lang; ang descriptor tuning sa pag-adopt ay kinakatawan ng `ReactorHost::tune_adopted`, default ay walang bagay. Ang contract ng Unix domain at file system ay ginawa ng `uds_driver_impl!` at `hio_fsblock::fs_driver_impl!`.
