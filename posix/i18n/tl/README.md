# hio_posix

Pundasyon pambihisang POSIX ng runtime ng hio; naglalaman ng mga karaniwang kakayahang Unix na pinagsasama ng backend ng Linux at macOS: pag-urong muli ng system call, mga address at opyon ng socket, Unix domain sockets, tawag sa filesystem, at pagmamapa ng signal. Ang mga exclusive sa Linux na topolohiya probing, signal engine, batch directory scanning, process spawning, at file monitoring ay ibinigay ng [hio_linux_sys](https://docs.rs/hio_linux_sys); ang shared memory mapping at ang portable na bahagi ng environment encoding ng child process ay nananatong dito; ang blocking file pool at generic na file contract ay ibinigay ng [hio_fsblock](https://docs.rs/hio_fsblock).

Ang readiness loop ng dalawang system backend ay magkakaiba, ngunit ang mga base-level system call ay halos magkapareho. Pinapalagay ang mga code na ito sa isang lugar; ang bawat backend ay pinapanatili lamang ang sariling completion mechanism, at ang mga pagkakaiba sa kernel adaptation ay ipinapakita nang magkakaroon sa `cfg` branches.

## Pangunahing Katangian

- Isang beses na pag-encode ng socket address: ang `SockAddrBuf` ay sumusuporta nang sabay sa fixed-length address ng Linux at `sin_len` prefix ng Darwin; ginagamit nang sabay sa bind, connect, accept, at paghahanap ng pangalan.
- Alisin ang mga duplicate na kopya ng Unix domain socket: pinag-iisa ng `SockAddrUn`, `bind_fd`, at `reclaim_stale` ang paghawak sa mga file path, abstract namespace ng Linux, at pagtuklas ng mga natirang socket.
- Unified na pagmamapa ng signal: ang conversion ng POSIX signal number at `SignalKind` ay isang kopya lamang ang pinangangasiwan. Ang `sigaction` handler, wake descriptor slots, at process-level registry ng Linux ay dala ng hio_linux_sys; ang `kqueue` ng macOS ay pinanatili ang sariling install at delivery mechanism.
- Portable na shared memory: ang `PosixShm` ang mag-uunify ng `MAP_SHARED` mapping, backup object length validation, descriptor adoption at paglalabas, habang ang paraan ng paglikha ay nanatiling ibinigay ng bawat backend.
- Pundasyon ng child process: ang `encode_env_pair` / `build_envp` ay nagtatapos ng environment encoding bago ang fork o `posix_spawn`; ang `proc_kill` ang mag-a-deliver nang magkakaroon ng standard na signal.
- Rehistro ng weak hook: ginagamit ng `AuxList` ang `WeakHookList` ng [hio_slab](https://docs.rs/hio_slab) para mag-imbak ng mga weak hook; sa bawat round, itinataas nito ang mga buhay na hook bilang `Rc` at ibinibigay sa tumatawag; tumatakbo ang mga callback pagkatapos ng borrowing at kayang mag-reenter ang loop, habang tinatanggal kasabay ng isang pag-aalis ang mga patay na hook.

## Pagpapaksa ng mga Feature

- Mga default na walang-katangiang feature: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, mga integer socket option, `configure_fd`, `apply_sock_cfg`, `iov_dst`; sa `net_ext` naman: keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, batch limit, at tulong para sa auxiliary data.
- `tcp` (kasama ang pag-enable sa `net`): `connect_in_progress` / `take_sock_error` (pinagsasalo sa `uds`)
- `udp` (kasama ang pag-enable sa `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; mayroon ding `UdpAux`, `set_gro`, at mga status na `GSO_OFF` / `GSO_STUCK` ang Linux.
- `uds` (kasama ang pag-enable sa `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` ng `uds_pass` (nasa kontrata ng `hio_trait` ang depinisyon ng limitasyong `MAX_PASS_FD`), at tulong sa pag-encode, pag-decode, at pag-validate ng `SCM_RIGHTS` control message; direktang idadaragdag ng `extract_pass_fd_into` ang mga descriptor sa listahan ng tumatawag nang hindi nangangailangan ng pansamantalang `Vec`.
- `fs`: tulong para sa POSIX open/sync/preallocate/advise/byte-range lock/link.
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Ang non-Unix target ay hindi sinusunod ang alinmang module; ang crate ay maa pang mag-build nang tama, upang madaling i-slice ang buong workspace check.

## Pagkakamit ng mga File

- `src/lib.rs`: organisasyon ng module at feature gating.
- `src/err.rs`: pagkuha ng error, signal interruption retry, at pagbuo ng invalid parameter.
- `src/aux.rs`: auxiliary completion hook registry `AuxList` (base: `hio_slab::WeakHookList`) at pagbawi ng wake list.
- `src/guard.rs`: raw descriptor helpers `check_raw_fd` at `set_cloexec`.
- `src/net.rs`: mga socket address, paghahanap ng pangalan, mga integer option, pag-apply ng configuration, at pag-uuri ng laki ng pagpapadala at pagtanggap.
- `src/net_ext.rs`: keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, batch limit, at pag-decode ng auxiliary data.
- `src/udp.rs`: estado ng pagtuklas sa GSO/GRO ng mga datagram sa Linux—`UdpAux` at `set_gro`.
- `src/uds.rs`: Unix domain socket address, open, bind, at pagbawi ng stale file.
- `src/uds_pass.rs`: pagpasa ng descriptor gamit ang `SCM_RIGHTS`, control buffer na `CmsgPassBuf`, pag-validate, at tulong sa pag-encode at pag-decode ng control message.
- `src/fs.rs`: POSIX file at directory system call helpers.
- `src/signal.rs`: POSIX signal number at signal kind mapping, ginagamit ng bawat backend at hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` mapping at shared memory descriptor adoption.
- `src/proc.rs`: child process environment encoding at signal delivery.
- `src/tty.rs`: pagkuha ng impormasyon ng terminal at proteksyon para sa raw mode.

## Paggamit at Interface

Ang mga sumusunod na halimbawa ay kailangan ng `net` feature:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Isang beses na pag-encode ng IPv4 at IPv6 address; ginagamit nang sabay sa bind, connect, accept ang iisang buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Kapag na-interrupt ng signal ang system call, iuulit; ang ibang error ay ibinabalik pa rin.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Tinatanggihan ang na-close na descriptor upang maiwasan na pasahin ang -1 sa kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket Address

Ang `SockAddrBuf` ay kayang maglaman nang sabay ng fixed-length address ng Linux at ng `sin_len` prefix ng Darwin; sinasaklaw ng `from_addr`, `as_ptr`, `addr_len`, at `to_addr` ang bind, connect, accept, at paghahanap ng pangalan. Ina-initialize ang imbakan ng address ayon sa pangangailangan: isinusulat lang ng `from_addr` ang aktibong variant, habang binabasa lang ng `to_addr` ang naunang naisulat na prefix ayon sa haba; hindi na nililinis ng send path ang natitirang bahagi ng imbakan.

### Pag-optimize ng socket

Nagbibigay ang `net` module ng mga pangunahing function para sa address encoding at integer option; ipinapatupad naman ng `net_ext` sa ibabaw nito ang keepalive, linger, broadcast, TTL, IPv4 multicast, `sock_fionread`, at `sock_peer`. Inilalapat ng `apply_sock_cfg` ang `SockCfg` sa descriptor, habang hinahawakan ng `connect_in_progress` at `take_sock_error` ang asynchronous na pagbuo ng koneksyon; pagka-enable sa `udp`, mayroon ding `set_sock_tos` / `set_sock_ttl` na nagsusulat sa IPv4 o IPv6 field ayon sa address family.

### Pag-offload ng datagram

Ini-cache ng `UdpAux` ang estado ng pagtuklas sa `UDP_SEGMENT` para sa bawat Linux datagram socket: ang `GSO_OFF` ay nangangahulugang tinanggihan o naka-disable na ito ng kernel, habang ang `GSO_STUCK` ay nangangahulugang nabigo ang neutral reset at hahatiin na ng kernel ang data ayon sa na-detect na segment length; parehong itinuturing na naka-disable ang dalawang estado, at nagbabalik ang `gso_max_seg` ng 1 at `GSO_PROBE_SEG` ayon sa pagkakasunod-sunod. Binubuksan o isinasara ng `set_gro` ang receive-side merging; kung hindi suportado ng kernel ang option na ito, mananatili ang dating gawi.

### Pag-urong Muli ng System Call

Ang `retry_eintr` ay iuulit ang closure kapag naibalik ang `EINTR`; ang `retry_eintr_size` ay kumakatawan sa mga system call na nagbabalik ng `isize`; ang ibang error ay agad na ibinabalik bilang `IoError`; ang `interrupted` at `would_block` ay ginagamit upang maibigay ang pagkakaiba sa pag-urong at readiness.

### Descriptor Helpers

Ang `check_raw_fd` ay tinatanggi ang na-close na descriptor bago ito ipasa sa kernel; ang `set_cloexec` ay nananatong ang descriptor bilang close-on-exec.

### Pagpasa ng descriptor

Pinapabalot ng `uds_pass` module ang pagpasa ng descriptor gamit ang `SCM_RIGHTS`: nagbibigay ang `CmsgPassBuf` ng word-aligned control buffer, at kayang magdala ang bawat mensahe ng hanggang `MAX_PASS_FD` na descriptor ayon sa kontrata. Bago pumasok sa system call, kino-validate ng `validate_send_pass` at `validate_recv_pass` ang haba ng payload, listahan ng handle, at kapasidad sa pagtanggap; isinusulat ng `fill_pass_cmsg` ang `SCM_RIGHTS` message sa `CmsgPassBuf` nang hindi na muling nagsasagawa ng boundary check; kinukuha ng `extract_pass_fd_li` ang mga descriptor at tinatatak ang `FD_CLOEXEC` sa mga platform na hindi Linux; kapag may `MSG_CTRUNC` truncation o asynchronous cancellation (sa pamamagitan ng `close_pass_fd_li`), isinasara nito ang mga na-install na descriptor gamit ang O(1) na espasyo at walang heap allocation.

### Weak Hook Registry

Ginagamit ng `AuxList` ang `Weak<dyn AuxDrain>` para irehistro ang mga drain hook; idinaragdag ito ng `register`, ina-upgrade ng `take_live` ang mga live hook, ibinabalik ito ng `give_back`, tinatanggal ng `reclaim_idle` ang mga dead item ayon sa kapasidad, tinitingnan ng `has_idle_capacity` kung kailangan ng event loop na mag-drain, at pinapatakbo ng `wake_li` ang callback pagkatapos ng paghiram.
