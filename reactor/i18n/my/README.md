# hio_reactor

hio readiness-based backend အသီးသီး shared ဖြစ်သော socket engine၊ Linux `epoll` နှင့် macOS `kqueue` တွင် reuse လုပ်သည်- single-core readiness cache၊ generational readiness table၊ stream / datagram / Unix domain ၏ operations တစ်ခုလုံး၊ နှင့် managed buffer pool ၏ return hooks။

backend နှစ်ခု၏ readiness wait၊ `EAGAIN` retry၊ batch metadata decode နှင့် buffer lease logic တို့သည် အတိအလင်တူညီပြီး၊ ကွဲလွဲချက်မှာ registration call နှင့် policy constant အနည်းငယ်သာရှိသည်။ engine တစ်နေရာတွင် centralized မှတ်ပြီးနောက်၊ backend သည် event loop၊ public handle type နှင့် platform system call တို့သာ ထားရှိသည်။

## အဓိက သိရှိစရာ

- Single-core readiness cache- socket တစ်ခုစီတွင် cached readiness bit နှင့် wakeup တို့ပါဝင်ပြီး၊ hot path တွင် handle ကို တိုက်ရိုက်ဖတ်ကာ driver မငှပါ၊ table မဖြေရှင်းပါ။ loop သည် weak slot တစ်ခုအချင်းချင်းကို kernel event မှ handle အဖြစ် ပြန်လည်သတ်မှတ်သည်။
- ဆင့်ခွဲ ဂျီနရေးရှင်း ရိတ်ဒီနက်စ ပေတက်ဇုန်- slot တစ်ခုစီကို `READY_PER_SEG` အလိုက် ဆင့်ခွဲ ချထားပြီး၊ ဂျီနရေးရှင်း တိုးလာကာ wrap-around လုပ်ကာ၊ ပြောင်းရွှေ့ပြီးသော event များက reuse ထားသော slot များကို hit မဖြစ်အောင်။ မောက်ပိုင်းတွင် နေရာလွတ် segment များကို GC pass တွင် truncate လုပ်ပြီး၊ အလယ်ဗဟိုတွင် အသား segment များကို အခြေခံနေရာတွင် ပြန်လည်သုံးကာ၊ လှုပ်ရှားနေသော loop သည် GC timer ဖြင့် မထန်ဘူး။
- Static monomorphization- `ReactorHost` သည် registration၊ write-ready setup၊ GC hooks နှင့် platform policy တို့ကိုသာ describe လုပ်ပြီး၊ `Sock<H>`၊ `SockReadyTable` စသည့် shared types သည် compile-time တွင် backend တစ်ခုစီအတွက် monomorphized ဖြစ်ပြီး dynamic dispatch မရှိ။
- Unified protocol implementation- stream၊ datagram၊ Unix domain၊ extended options နှင့် `SCM_RIGHTS` descriptor passing တို့သည် တစ်ခုတည်းသာ ဓာတ်မှတ်သည်။ backend သည် `uds_driver_impl!`၊ `tcp_driver_impl!`၊ `udp_driver_impl!`၊ `net_driver_impl!` macro များကို reference လုပ်ရုံရှိပြီး၊ contract forwarding သည် compile-time တွင် generate လုပ်သည်။
- Platform differences ကို centralized- Linux ၏ on-demand write-ready၊ `MSG_NOSIGNAL`၊ `MSG_CMSG_CLOEXEC`၊ Darwin ၏ resident dual filter၊ `SO_NOSIGPIPE`၊ `recvmsg_x` / `sendmsg_x` / `writev` တို့သည် `ReactorHost` constant များနှင့် `UdpBatchHost` / `StreamVecHost` / `SendFileHost` hooks များတွင် converge လုပ်သည်။ `SendFileHost` သည် single-pass limit နှင့် kernel call တစ်ကြိမ်သာ declare လုပ်သည်။
- Managed buffers သည် owning core တွင် မှတ်သား- buffer pool သည် weak GC hooks များ (`hio_slab::WeakHookList`) ကိုသာ register လုပ်ပြီး၊ actual blocks များသည် pool တွင် owned ဖြစ်ကာ သက်ဆိုင်ရာ core တွင် GC လုပ်သည်။ idle connections များက read buffer မသုံးတော့။
- Connected datagram- `udp_send_connected` / `try_send_connected` သည် destination address ကို skip လုပ်ကာ တိုက်ရိုက် `send` ကို သုံးပြီး၊ connected socket တွင် `EISCONN` ကို avoid လုပ်သည်။
- Peer cache- adoption နှင့် `udp_connect` တွင် connected datagram socket ၏ peer ကို record လုပ်ကာ၊ send ပိုင်းတွင် destination address ကို verify လုပ်ရန် သုံးပြီး၊ မည်သည့်အခါမျှ `getpeername` ကို မမိမိခေါ်တော့။ connection မအောင်သောအခါ kernel ကို ပြန်လည် ဖတ်ပြီး၊ cache သည် actual state တစ်ခုတည်းကိုသာ reflect လုပ်သည်။
- Datagram tuning centralized- `SockReady` သည် Linux `UdpAux` ၏ GSO probe state ကို store လုပ်သည်။ `set_gro`၊ `gso_max_seg`၊ `set_tos_ecn`၊ `set_ttl` နှင့် `dont_frag_ok` များကို `hio_posix::udp` နှင့် `hio_posix::net` တို့ထဲသို့ forward လုပ်ပြီး၊ backend နှစ်ခုသား တူညီသော socket အတွက် တူညီသော conclusion ရရှိသည်။
- Speculative read fast path- managed receive သည် cached kernel read-ready မှသေးသောအခါ မှတ်သားဖတ်ပြီးနောက်မှ park လုပ်ကာ၊ full window ကို ဖတ်ပြီး ကျန်ရှိသော data သည် next kernel event ကို မစောင့်ရတော့။ denied interest change များသည် error ကို ပြန်လည် report လုပ်သည်။

## Feature gates

- Default မှ မှန်ကန်- `ReactorInner` (networking မပါဝင်သောအခါ empty state)
- `net` (relatedly enabling `hio_posix/net`၊ `hio_buf`၊ `hio_slab`၊ `libc`)၊ `ReactorHost`၊ `Sock`၊ `UnboundSock`၊ readiness table၊ streaming I/O နှင့် extended options
- `tcp` (relatedly enabling `net`၊ `hio_posix/tcp`၊ `hio_posix/fs`)၊ TCP bind/listen/connect၊ managed receive၊ scatter-gather I/O၊ `StreamVecHost` နှင့် file send skeleton `send_file_range`
- `udp` (relatedly enabling `net`၊ `hio_posix/udp`)၊ datagram I/O၊ batch window၊ ECN၊ GSO (Linux; macOS သည် equivalent no-op)၊ `UdpBatchHost`
- `uds` (relatedly enabling `net`၊ `hio_posix/uds`)၊ Unix domain bind/connect/listen နှင့် `SCM_RIGHTS` descriptor passing

Non-Unix target များတွင် module မည်သည့်ဟုမဖြစ်စွာ မပြုလုပ်တော့ပါ၊ crate သည် ပုံမှန် build ဖြစ်နိုင်ပြီး၊ full workspace slice check ကို လွယ်ကူစေသည်။

## File layout

- `src/lib.rs`- module organization နှင့် platform gating။
- `src/host.rs`- `ReactorHost` contract နှင့် `ReactorInner` shared state။
- `src/ready.rs`- `SockReady` cache (Linux GSO probe state နှင့် datagram peer cache ပါဝင်)၊ `ReadyEvent` decoding နှင့် `SockReadyTable` generational table။
- `src/net.rs`- `Sock`၊ `UnboundSock`၊ socket open/adoption/close၊ readiness wait နှင့် managed buffer pool၊ peer cache access။
- `src/op.rs`- socket operations အားလုံးတွင် shared ဖြစ်သော readiness retry loop (readiness bit → syscall → `EINTR` retry / `EAGAIN` park)။
- `src/send_file.rs`- `SendFileHost` hooks နှင့် `send_file_range`၊ file range verification၊ writable-bit backoff၊ short transfer accumulation၊ EOF detection နှင့် error classification တို့သည် ဤနေရာတစ်ခုတည်းတွင် centralized လုပ်ထားသည်။
- `src/tcp.rs`- stream operations နှင့် `StreamVecHost` scatter-gather send hooks။
- `src/udp.rs`- datagram batch table၊ ECN decoding၊ GSO window၊ connected send နှင့် `UdpBatchHost` hooks။
- `src/uds.rs`- Unix domain stream operations။
- `src/net_ext.rs`- extended socket options၊ non-consuming peek နှင့် scatter-gather datagram။
- `src/uds_pass.rs`- `SCM_RIGHTS` descriptor ပြောင်းရွှေ့။
- `tests/unit/ready.rs`- readiness cache နှင့် generational slot table တို့၏ unit tests များ။ `tests/ready.rs`၊ `tests/udp.rs` နှင့် `tests/tcp_vec.rs` သည် public paths များကို cover လုပ်သည်။

## အသုံးပြုမှုနှင့် interface

အောက်ပါ example များအတွက် `net` feature ကို enable လုပ်ရန် လိုအပ်သည်-

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // loop တွင် မပေါင်းစပ်သေးသော socket ကို ဖွင့်ထားပြီး၊ thread ဖြတ် target core သို့ ရွှေ့ကာ လက်ခံနိုင်သည်။
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### ဆောကက် handle

`UnboundSock` သည် မှတ်ပုံတင်မထားသေးသော descriptor ကို ကိုယ်စားပြုပြီး thread ဖြတ် ရွှေ့နိုင်သည်။ `sock_adopt` သည် target core တွင် လက်ခံပြီး၊ `sock_from_std_tcp` နှင့် `sock_from_std_udp` တို့က standard library handle များကို လွှဲပြောင်းယူသည်။ `Sock<H>` သည် core တစ်ခုတည်းကိုသာ ပေါင်းစပ်ပြီး၊ `ready` က ၎င်း၏ built-in ready cache ကို ပြန်ပေးကာ `belongs_to` က ပေါင်းစပ်မှုကို စစ်ဆေးသည်။

### Ready Table

`SockReadyTable` သည် segmented slot နှင့် identifier များဖြင့် handle များကို သိမ်းဆည်းပြီး၊ `ReadyKey` က kernel event key ကို encode လုပ်သည်။ `SockReady` က read/write ready၊ EOF နှင့် error bit များကို cache လုပ်ထားပြီး၊ hot path တွင် handle ကို တိုက်ရိုက်ဖတ်ကာ driver မှ မယူဘဲ အသုံးပြုသည်။

### File ပို့ခြင်း

`tcp` feature ကို enable လုပ်ထားရမည်။ `send_file_range` သည် file range ကို streaming socket သို့ ပို့ပြီး block တစ်ခုစီအတွက် kernel call တစ်ခုသာ

- handle ပိုင်ဆိုင်မှုနှင့် ပိတ်ခြင်းစစ်ဆေးမှုကို မည်သည့်စောင့်ဆိုင်းမှုမတိုင်မီ ပြုလုပ်ရသည်။ handle က ယခု loop ၏ ပိုင်ဆိုင်မှုမဟုတ်ပါက သို့မဟုတ် descriptor ကိုပိတ်ပြီးဖြစ်ပါက တိုက်ရိုက် error ပေးရ။
- Stream socket များကိုသာလက်ခံပြီး datagram handle များအတွက် `InvalidInput` ကို ပြန်ပေးသည်။
- သုညအလျားကို clamp မတိုင်မီ `Ok(0)` ဟု ပြန်ပေးသည်။ `sendfile` သည် သုညအလျားကို ဖိုင်အဆုံးသို့ပို့သည့်အဖြစ် အဓိပ္ပာယ်ဖွင့်ဆိုသဖြင့် kernel ထံပေးပို့၍မရ။ ထို့ကြောင့် offset သည် range ကျော်သွားသော်လည်း အလျားသုညဖြစ်ပါက error မပေးရ။
- အလျားကို kernel ၏ signed offset တွင် ကျန်ရှိသော ကိုယ်စားပြုနိုင်သည့် range အတိုင်း clamp လုပ်ပြီး၊ offset ထို range ကျော်လွန်ပါက error ပေးရ။ clamp ပြီးနောက် သုညဖြစ်ပါကလည်း `Ok(0)` ကို ပြန်ပေးသည်။
- လှည့်ပတ်မှုတစ်ခုစီတွင် cache writable bit ကို ဦးစွာစစ်ဆေးပြီး မရရှိမှသာ write-ready ဖြစ်လာမည်ကို စောင့်ဆိုင်းသည်။ spurious wakeup ဖြစ်ပေါ်လျှင် အောင်မြင်မည်မဟုတ်ကြောင်းသေချာသော kernel call တစ်ခုကို မခေါ်ဆိုရ။
- block တစ်ခုစီကို `off + ပို့ပြီးသား` မှစတင်တွက်ပြီး အလျားသည် `SendFileHost::TRANSFER_MAX` ထက် မကျော်လွန်ရ။ လှည့်ပတ်မှုတစ်ခုစီတွင် စောင့်ပြီးနောက် target descriptor ကို ပြန်လည် resolve လုပ်ပြီး ပိတ်ထားပြီးသော handle များက မူရင်း descriptor ကို kernel ထံ မပေးပို့ရ။
- ဤအဆင့်တွင် တိုးတက်သွားသောပမာဏကို ဦးစွာစုဆောင်းပြီးမှ ဖိုင်အဆုံးဖြစ်မဖြစ် ဆုံးဖြတ်ရမည်။ call အောင်မြင်သော်လည်း တိုးတက်မှုမရှိပါက ပို့ပြီးသားပမာဏအတိုင်း အဆုံးသတ်ရ။
- `EINTR` ကို တိုက်ရိုက် ပြန်လည်ကြိုးစား၊ `WouldBlock` ဖြစ်ပါက writable bit ကိုရှင်းလင်းပြီး နောက်တစ်လှည့်အထိ ရပ်တန့်၊ အခြား error များကို အပေါ်သို့ ပြန်လွှတ်။
- backend က `SendFileHost::TRANSFER_MAX` နှင့် `send_file_step` ကိုသာ ပံ့ပိုးပေးသည်။ ပထမတစ်ခုသည် block တစ်ခုစီ၏ အမြင့်ဆုံးအလျားဖြစ်ပြီး ဒုတိယတစ်ခုက kernel call ရလဒ်နှင့် ၎င်းတိုးတက်သွားသော byte ပမာဏကို ပြန်ပေးသည်။ signal ကြောင့်ကြားဖြတ်ခံရခြင်းကိုလည်း မူရင်းအတိုင်း အစီရင်ခံပြီး classification ကို skeleton ကပင် တစ်သမတ်တည်း လုပ်ဆောင်သည်။

### backend ချိတ်ဆက်ခြင်း

`ReactorHost` သည် registration၊ write-ready စောင့်ကြည့်မှု၊ reclaim hook နှင့် platform policy တို့ကိုသာ ဖော်ပြသည်။ `ReactorInner` သည် shared state နှင့် weak reclaim hook များကို သိမ်းဆည်းထားသည်။ backend တစ်ခုစီက `ReactorHost` ကို implement ပြီးနောက် stream၊ datagram နှင့် Unix domain လုပ်ဆောင်ချက်များကို ယခု crate တွင်

`tcp_driver_impl!`၊ `udp_driver_impl!` နှင့် `net_driver_impl!` တို့က `*Driver` အတွက် forwarding implementation များကို ဖန်တီးပေးသည်၊ backend တွင် public handle များ၊ platform system call များနှင့် hook အနည်းငယ်ကိုသာ ထားရှိသည်။ လက်ခံရယူချိန် (adoption) တွင် descriptor tuning ကို `ReactorHost::tune_adopted` က တာဝန်ယူပြီး၊ မူလကခြေစွန့်ထားမှုအရ မည်သည့်ပြောင်းလဲမှုမျှ မပြုလုပ်။ Unix domain နှင့် file system တို့၏ contract များကို `uds_driver_impl!` နှင့် `hio_fsblock::fs_driver_impl!` တို့က ဖန်တီးပေးသည်။
