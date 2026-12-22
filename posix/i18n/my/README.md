# hio_posix

hio runtime ၏ POSIX ယေဘုယျ အခြေခံ၊ Linux နှင့် macOS backend များအတွက် မျှဝေထားသော သာမန် Unix ကျွမ်းစွမ်းများ (system call retry, socket address နှင့် options, Unix domain socket, file system call နှင့် signal mapping) ကို စုစည်းထားသည်။ Linux သီးသန့် topology detection, signal engine, batch directory scanning, process spawning နှင့် file watching တွင်း [hio_linux_sys](https://docs.rs/hio_linux_sys) ၏ တာဝန်ဖြစ်ပြီး၊ shared memory mapping နှင့် child process environment encoding ၏ portable အပိုင်းများကို ဤနေရာတွင် ထားရှိသည်။ blocking file pool နှင့် general file contract များကို [hio_fsblock](https://docs.rs/hio_fsblock) ၏ တာဝန်ဖြစ်သည်။

backend နှစ်ခု၏ readiness loop သည် ကွဲပြားသော်လည်း အောက်ခြေ system call များကား သိပ်မကွဲချွေ။ ဤ code များကို နေရာတစ်ခုတည်းတွင် ထားရှိခြင်းဖြင့် backend တစ်ခုတစ်လျှောက်သည် မိမိ၏ completion mechanism ကိုသာ ဖြန့်ဝေပြီး၊ kernel adaptation ကွဲချွေကို `cfg` branch ၌ ပေါင်းစည်းဖော်ပြသည်။

## ဗဟို အထူးရည်ရွယ်ချက်များ

- Socket address တစ်ကြိမ် encode - `SockAddrBuf` သည် Linux ၏ fixed-length address နှင့် Darwin ၏ `sin_len` prefix ၏ နှစ်မျိုးလုံးကို ပံ့ပိုးပြီး၊ bind, connect, accept နှင့် name query များအတွက် မျှဝေအသုံးပြုသည်။
- Unix domain socket duplicate copies ဖယ်ရှား: `SockAddrUn`၊ `bind_fd`၊ `reclaim_stale` များဖြင့် file path၊ Linux abstract namespace နှင့် stale socket detection ကို ဗဟိုပြုစီမံ။
- Signal mapping ပေါင်းစည်းခြင်း - POSIX signal number နှင့် `SignalKind` ကို ပြောင်းလဲခြင်းကို တစ်ခုတည်းသာ maintain လုပ်သည်။ Linux ၏ `sigaction` handler, wakeup descriptor slot နှင့် process-level registry ကို hio_linux_sys ၏ တာဝန်ဖြစ်ပြီး; macOS `kqueue` သည် မိမိ၏ installation နှင့် passing mechanism ကို ထိန်းသိမ်းသည်။
- Portable shared memory - `PosixShm` သည် `MAP_SHARED` mapping, backing object length validation, descriptor adoption နှင့် release ကို ပေါင်းစည်းဖြေရှင်းပြီး၊ creation method များကား backend တစ်ခုတစ်လျှောက်၏ တာဝန်ဖြစ်သည်။
- Child process အခြေခံ - `encode_env_pair` / `build_envp` သည် fork များ သို့မဟုတ် `posix_spawn` မှာ အသုံးပြုမှီ environment encoding ကို ပြီးမြတ်စေပြီး၊ `proc_kill` သည် standard signal delivery ကို ပေါင်းစည်းဖြေရှင်းသည်။
- Weak hook registry: `AuxList` သည် [hio_slab](https://docs.rs/hio_slab) ၏ `WeakHookList` ဖြင့် weak hooks ကို ထိန်းသိမ်း၊ round တစ်သတ်လျှင် surviving hooks များကို `Rc` အဖြစ် promote လုပ်၍ caller ကို ပေး၊ callback များသည် borrow ပြီးမှ လည်ပတ်ပြီး reentrant loop ဖြစ်နိုင်၊ dead hooks များကို drain တစ်ကြိမ်တည်းဖြင့် ဖယ်ရှားသည်။

## Feature gate များ

- မူလ empty feature များ: `retry_eintr`၊ `retry_eintr_size`၊ `AuxDrain`၊ `AuxList`၊ `check_raw_fd`၊ `set_cloexec`၊ `MAX_IOV_CNT`
- `net`: `SockAddrBuf`၊ `sock_name`၊ integer socket options၊ `configure_fd`၊ `apply_sock_cfg`၊ `iov_dst`။ `net_ext` ၏ keepalive၊ linger၊ broadcast၊ TTL၊ multicast၊ `sock_fionread`၊ batch limit နှင့် ancillary data helpers
- `tcp` (`net` ကိုလည်း ဖွင့်လှစ်): `connect_in_progress` / `take_sock_error` (`uds` နှင့် မျှဝေ)
- `udp` (`net` ကိုလည်း ဖွင့်လှစ်): `enable_dgram_ecn`၊ `is_dont_frag`၊ `set_sock_tos` / `set_sock_ttl`။ Linux ၌ အထူး `UdpAux`၊ `set_gro` နှင့် `GSO_OFF` / `GSO_STUCK` states ရှိသည်
- `uds` (`net` ကိုလည်း ဖွင့်လှစ်): `SockAddrUn`၊ `open_unix`၊ `bind_fd`၊ `reclaim_stale`၊ `connect_in_progress` / `take_sock_error`၊ `uds_pass` ၏ `CmsgPassBuf` (`MAX_PASS_FD` limit သည် `hio_trait` contract တွင် သတ်မှတ်ထားသည်) နှင့် `SCM_RIGHTS` control message encode/decode နှင့် validation helpers။ `extract_pass_fd_into` သည် caller ၏ descriptor list သို့ တိုက်ရိုက် ထပ်ပေါင်း၊ ယာယီ `Vec` မလို
- `fs`: POSIX open/sync/preallocate/advise/range lock/link helper များ
- `signal`: `POSIX_SUPPORTED`၊ `kind_to_sig`၊ `sig_to_kind`
- `shm`: `PosixShm`၊ `check_shm_len`၊ `map_shared_fd`၊ `shm_from_raw_fd`
- `proc`: `encode_env_pair`၊ `build_envp`၊ `proc_kill`
- `tty`: `PosixRawGuard`၊ `tty_info`၊ `tty_set_raw`

Non-Unix target များတွင် module မည်သည့်အရာမျှ compile မည်မဟုတ်သော်လည်း crate သည် မှန်ကန်စွာ ဖြစ်ဆောင်နိုင်ပြီး၊ full workspace slice check ၏ အတွက် အဆင်ပြေသည်။

## File layout

- `src/lib.rs` - module organization နှင့် feature gate များ။
- `src/err.rs` - error capture, signal interrupt retry နှင့် invalid parameter construction။
- `src/aux.rs` - auxiliary completion hook registry `AuxList` (အောက်ခြေမှာ `hio_slab::WeakHookList`) နှင့် wakeup list reclamation။
- `src/guard.rs` - raw descriptor helpers `check_raw_fd` နှင့် `set_cloexec`။
- `src/net.rs`: socket address၊ name lookup၊ integer options၊ config application နှင့် I/O size tiering
- `src/net_ext.rs`: keepalive၊ linger၊ broadcast၊ TTL၊ multicast၊ `sock_fionread`၊ batch limit နှင့် ancillary data decode
- `src/udp.rs`: Linux datagram ၏ GSO/GRO probe state `UdpAux` နှင့် `set_gro`
- `src/uds.rs` - Unix domain socket address, open, bind နှင့် residual file reclamation။
- `src/uds_pass.rs`: `SCM_RIGHTS` descriptor passing၊ `CmsgPassBuf` control buffer၊ validation နှင့် control message encode/decode helpers
- `src/fs.rs` - POSIX file နှင့် directory system call helpers။
- `src/signal.rs` - POSIX signal number နှင့် signal kind mapping, backend များနှင့် hio_linux_sys အတွက် မျှဝေအသုံးပြုရန်။
- `src/shm.rs` - `MAP_SHARED` mapping နှင့် shared memory descriptor adoption။
- `src/proc.rs` - child process environment encoding နှင့် signal delivery။
- `src/tty.rs`: terminal info lookup နှင့် raw mode guard

## Usage နှင့် Interface

အောက်ပါ example များအတွက် `net` feature ကို ဖွင့်ထားရမည် -

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4 နှင့် IPv6 address များကို တစ်ကြိမ်တည်း encode၊ bind, connect, accept တွင် တစ်ခုတည်းသော buffer ကို မျှဝေအသုံးပြုသည်။
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // System call သည် signal ဖြင့် ဖျက်ပစ်ခံရပါက retry၊ အခြား errors များကို မူရင်းအတိုင်း ပြန်လည်ပေးသည်။
  assert_eq!(retry_eintr(|| 0)?, 0);

  // ပိတ်ပြီးသော descriptor များကို ကင်းမဲ့ကြားခံပြီး -1 ကို kernel သို့ ပေးလွှတ်ရန် ကာကွယ်သည်။
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### ဆောကက် လိပ်စာ

`SockAddrBuf` သည် Linux ၏ fixed-length address နှင့် Darwin ၏ `sin_len` prefix ကို တစ်ပြိုင်နက် ထည့်သွင်းနိုင်သည်၊ `from_addr`၊ `as_ptr`၊ `addr_len` နှင့် `to_addr` သည် bind၊ connect၊ accept နှင့် name lookup များကို ခြောက်ခြင်။ Address storage သည် lazy initialization ဖြစ်သည်၊ `from_addr` သည် active variant သာ ရေး၊ `to_addr` သည် length အရ ရေးပြီးသော prefix သာ ပြန်ဖတ်၊ send path မှာ storage tail ကို ဖယ်ရှားတော့မဟုတ်တော့

### ဆောကက် တင်ညှိ

`net` module သည် address encoding နှင့် integer options အတွက် basic functions များကို ပေးသည်၊ `net_ext` သည် ထိုအပေါ် keepalive၊ linger၊ broadcast၊ TTL၊ IPv4 multicast၊ `sock_fionread` နှင့် `sock_peer` ကို implement လုပ်သည်။ `apply_sock_cfg` သည် `SockCfg` ကို descriptor သို့ apply၊ `connect_in_progress` နှင့် `take_sock_error` သည် async connection ကို handle၊ `udp` ဖွင့်ထားလျှင် အထူး `set_sock_tos` / `set_sock_ttl`၊ address family အရ IPv4 သို့မဟုတ် IPv6 fields သို့ ရေးသည်။

### ဒေတာဂရမ် ဝန်လွှဲခြင်း

`UdpAux` သည် Linux datagram socket တိုင်းအတွက် `UDP_SEGMENT` probe state ကို cache ဖြစ်သည်၊ `GSO_OFF` ဆိုသည်မှာ kernel reject သို့မဟုတ် disabled ဖြစ်ကြောင်း၊ `GSO_STUCK` ဆိုသည်မှာ neutral reset မအောင်မြင်ပြီး kernel သည် probe segment length ဖြင့် ခွဲဝေတော့ကြောင်း ပြသည်၊ နှစ် state များကို နှစ်မျိုးလုံး disabled ဟု သတ်မှတ်၊ `gso_max_seg` သည် 1 နှင့် `GSO_PROBE_SEG` ကို တစ်ခုချင်း ဖြစ်ရန် ပြန်သည်။ `set_gro` သည် receive-side merging ကို toggle၊ kernel သည် option ဤကို implement မလုပ်လျှင် original behavior ကို ထိန်းသည်။

### စနစ်စောင့်ခေါ် ပြန်လည်စမ်းသပ်ခြင်း

`retry_eintr` သည် `EINTR` ပြန်လည်ပေးသောအခါ closure ကို ထပ်မံဆောင်ရွက်ပြီး၊ `retry_eintr_size` သည် `isize` ပြန်လည်ပေးသော system call များကို ဖြေရှင်းသည်။ အခြား errors များကို `IoError` အဖြစ် ပြီးစီးလွန်းစွာ ပြန်လည်ပေးပြီး၊ `interrupted` နှင့် `would_block` သည် retry နှင့် readiness ကို ကွဲခွဲသတ်မှတ်ရန် အသုံးပြုသည်။

### Descriptor helper များ

`check_raw_fd` သည် kernel သို့ ပေးလွှတ်အမီ ပိတ်ပြီးသော descriptor များကို ကင်းမဲ့ကြားခံပြီး၊ `set_cloexec` သည် descriptor ကို close-on-release အဖြစ် label ထားသည်။

### ကော်ဒါ လွှဲပြန်ခြင်း

`uds_pass` module သည် `SCM_RIGHTS` descriptor passing ကို encapsulate၊ `CmsgPassBuf` သည် word-aligned control buffer ကို ပေးသည်၊ message တစ်ခုလျှင် contract အရ `MAX_PASS_FD` အထိ descriptors များကို ပါဝင်နိုင်သည်။ `validate_send_pass` နှင့် `validate_recv_pass` သည် system call ထဲသို့ ဝင်မီ payload length၊ handle list နှင့် receive capacity ကို validate၊ `fill_pass_cmsg` သည် `SCM_RIGHTS` message ကို `CmsgPassBuf` ထဲသို့ ရေး၊ ဒုတိယ boundary check မပြု၊ `extract_pass_fd_li` သည် descriptors များကို extract၊ non-Linux platform များတွင် `FD_CLOEXEC` ကို mark၊ `MSG_CTRUNC` truncation သို့မဟုတ် async cancel (`close_pass_fd_li`) တွေ့လျှင် O(1) space၊ zero heap allocation ဖြင့် installed descriptors များကို close လုပ်သည်။

### ငယ် hook ခွဲမှတ်ဇယား

`AuxList` သည် `Weak<dyn AuxDrain>` ဖြင့် အပြီးသတ်မှု hook များကို မှတ်ပုံတင်ပြီး၊ `register` ဖြင့် ထည့်သွင်းကာ၊ `take_live` ဖြင့် အသက်ရှင်နေသော hook များကို အဆင့်မြှင့်ပေးပြီး၊ `give_back` ဖြင့် ပြန်အမ်းပေးကာ၊ `reclaim_idle` ဖြင့် စွမ်းအင်အရ အသက်မရှိတော့သော items များကို ဖြတ်တောက်ပေးသည်။ `has_idle_capacity` သည် event loop အတွက် အပြီးသတ်ရန် လိုအပ်မလို ဆုံးဖြတ်ရန် အသုံးပြုပြီး၊ `wake_li` သည် အသုံးပြုမှုပြီးဆုံးပြီးနောက် callback ကို အကောင်အထည်ဖော်သည်။
