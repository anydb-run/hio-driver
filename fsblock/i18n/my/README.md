# hio_fsblock

hio readiness backend များအတွက် shared ဖြစ်သော blocking file engine၊ Linux `epoll` နှင့် macOS `kqueue` မှ reuse လုပ်သည်: lazy-start single worker thread disk pool, cross-thread cancellation-safe file handles, နှင့် `FsDriver`၊ `FsExtDriver` ၏ common implementation။

readiness loop သည် ပုံမှန်ဖိုင်များကို တိုက်ရိုက်တွန်းကန်၍ မရသဖြင့် block ဖြစ်နိုင်သော call များအားလုံးကို disk pool ၏ worker thread တွေထဲ ချထားသည်။ engine ကို တစ်နေရာတည်းတွင် စုစည်းလိုက်နောက် backend နှစ်ခုသည် event loop နှင့် readiness table ကိုသာ ထားရှိပြီး file system ကုဒ်ကို နှစ်ဖက်စီ သိမ်းဆည်းရတော့မည်မဟုတ်တော့ပါ။

## Core Features

- နှေးကွေးစွာစတင်သော ဒစ်တ်ပူးလ် — `FsPool` သည် ပထမဆုံး ဖိုင်လုပ်ဆောင်မှုတွင်သာ တစ်ခုတည်းသော worker thread ကို ဖန်တီးပြီး၊ ကွန်ရက် loop သက်သက်တွင် ဒစ်တ် thread နှင့် ring memory များကို မသုံးစွဲပါ။
- drain hook: `FsPool` သည် `hio_trait::AuxDrain` ကို implement လုပ်ထားပြီး (`hio_posix::aux` မှ re-export လုပ်ထားသည်)၊ readiness loop သည် sleep သွားမီ completed items များကို drain လုပ်သည်။
- Single cache-line ring slot: Core နှင့် worker thread များသည် 128 B aligned SPSC ring နှစ်ခုဖြင့် task များကို handoff လုပ်ပြီး၊ `FsOp`၊ `SubJob` နှင့် `DoneJob` တို့သည် single cache line အတွင်းတွင် limit ပြုလုပ်ထားသည်။
- Cancellation-safe handles: `BlockFile` သည် `Rc<OwnedFd>` ဖြင့် descriptor ကို share လုပ်ပြီး၊ future တွင် dropped ဖြစ်သွားသည့်အခါ in-flight operations များသည်လည်း descriptor ကို pin ထားနိုင်ပြီး၊ last owner သာမှ actually close လုပ်မည်။
- Buffers remain on their owning core: Decomposed buffers များသည် [hio_slab](https://docs.rs/hio_slab) ဖြင့် guard ကို completion သို့မဟုတ် cancellation အခါတွင် reconstruct လုပ်ပြီး release လုပ်သည်; abandoned payloads များသည် slot အနီးတွင် park လုပ်ထားပြီး၊ always create လုပ်သော core တွင် deallocate လုပ်မည်။
- Unified file contract: `FsBlockHost` သည် backend loop နှင့် disk pool ကို abstract လုပ်ပြီး၊ `op` module သည် generic ဖြင့် open/read/write/sync/alloc/advise/stat, directory operations, hash read/write, byte range locks နှင့် link operations များကို implement လုပ်သည်။
- Append write semantics: Append handle များ၏ hash write များသည် `writev` ကို use လုပ်ပြီး၊ `O_APPEND` သည် XNU တွင် `pwritev` မှာ discarded ဖြစ်သွားခြင်းမရှိ၊ offset parameter များသည်လည်း existing content ကို overwrite မလုပ်ပါ။
- Platform differences are contained: `sync`၊ `alloc`၊ `advise`၊ `O_DIRECT`/`F_NOCACHE` စသည့် Linux နှင့် Darwin differences များကို `hio_posix` ၏ `cfg` branches များတွင် retain လုပ်ထားပြီး၊ this package သည် scheduling နှင့် handle lifecycle များကိုသာ manage လုပ်သည်။

## Feature Gating

| feature အမည်     | တွဲဖက် အဖွင့် | ဝန်ဆောင်မှု အသစ် |
| ---------- | -------- | -------------------------------------------------------------- |
| default ကွာ့ feature | မရှိ       | `FsPool`၊ `FsOp`၊ `FsFuture`၊ `FsOutcome`၊ `BlockFile`၊ `FsBlockHost`၊ `run_fd_blocking`၊ `detached_worker_cnt` |

Non-Unix targets မှာ ဘယ် module မဆို compile မလုပ်ရပါ၊ crate သည်လည်း normally build လုပ်နိုင်ပြီး၊ entire workspace slicing check များအတွက် convenient ဖြစ်သည်။

## File Layout

- `src/lib.rs`: Module organization နှင့် platform gating။
- `src/pool.rs`: Lazy-start disk pool, SPSC ring နှစ်ခု, commit, cancellation, reclaim နှင့် worker thread။
- `src/file.rs`： cancellation ကို ကျော်ဖြတ်ပြီး share လုပ်ထားသော descriptor ကို `BlockFile` handle အဖြစ် ပေးသည်။
- `src/op/`： `FsBlockHost`၊ `file.rs` / `dir.rs` တွင် generic `FsDriver`/`FsExtDriver` operations များ၊ ထို့အပြင် `macros.rs` မှာ `impl_fsblock_file!`၊ `fs_driver_impl!` နှင့် `fs_ext_driver_impl!` များ။

## အသုံးပြုမှုနှင့် interface

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimal wakeup handle: disk pool operation completed ပြီးနောက် own event loop ကို wake လုပ်ရန် use လုပ်သည်။
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Construction အခါ worker thread ကို start လုပ်ပြီး; subsequent file operations များအားလုံးကို SPSC ring နှစ်ခုသို့ submit လုပ်သည်။
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Disk Pool

`FsPool::start` သည် တစ်ခုတည်းသော worker thread ကို စတင်ပေးသည်။ `submit` နှင့် `submit_batch` တို့သည် `FsFuture` ကို ပြန်ပေးပြီး၊ future ကို စွန့်ပစ်လိုက်လျှင် cancel ဖြစ်သွားသည်။ `in_flight_cnt`၊ `live_slot_cnt`၊ `skipped_cancel_cnt` နှင့် `worker_qos` တို့သည် လည်ပတ်မှုအခြေအနေများကို ဖော်ပြပေးပြီး၊ `reclaim_idle` သည် အလုပ်မလုပ်သော slot များကို ပြန်လည်ရယူပေးသည်။

### File Handles

`BlockFile::from_owned_fd` သည် descriptor ကို wrap လုပ်ပြီး၊ `cloned_fd` မှ in-flight operations များအတွက် `Rc<OwnedFd>` ခြောက်ပါချင်းစီကို hold လုပ်သည်၊ `detach_fd` သည် close မတိုင်မီ descriptor ကို detach လုပ်သည်; `belongs_to` သည် handle သည် current driver အတွက် belong ဖြစ်မဖြစ်ကို check လုပ်သည်။

### Driver Operations

`FsBlockHost` သည် backend loop နှင့် disk pool ကို abstract လုပ်ပေးသည်; `hio_fsblock::op` ရဲ့ `file_open`၊ `file_read_at`၊ `file_write_at`၊ `file_sync`၊ `file_stat`၊ `fs_read_dir` စသည် generic function များက request များကို pool ထဲသို့ submit လုပ်ပြီး ချစ်စေသော `FsDriver`/`FsExtDriver` implementation များကို ပြန်လည်ပေးသည်။ `run_fd_blocking` သည် closure တစ်ခုကို `Rc<OwnedFd>` ကို ဆောင်ထားရင်း worker thread ထဲသို့ တင်ပေးပြီး၊ `file_target` က handle ownership ကို ပထမဆုံး validate လုပ်မှ descriptor ကိုယူသည်။

`()` သို့မဟုတ် `bool` ကို ပြန်ပေးသော လုပ်ဆောင်ချက်များသည် `run_blocking_unit_with` / `run_blocking_bool_with` (၎င်းတို့၏ descriptor ဗားရှင်းများမှာ `run_fd_blocking_unit` / `run_fd_blocking_bool` ဖြစ်သည်) မှတစ်ဆင့် လုပ်ဆောင်သည် — ရလဒ်သည် ပြီးစီးသော item နှင့်အတူ ပြန်ပေးသဖြင့် ရလဒ် slot ကို သီးခြား မခွဲဝေတော့ပါ။

hash ဖတ်/ရေးလုပ်ဆောင်ချက်များသည် buffer ကို ပူးလ်ပြုထားသော segment table ထဲသို့ တိုက်ရိုက် ခွဲဝေပေးသည်။ segment table ၏ ဖွဲ့စည်းပုံသည် kernel ၏ `iovec` နှင့် တူညီပြီး၊ အကြောင်းအရာပမာဏထက် ကျော်လွန်သော vector များအတွက်လည်း အလယ်အလတ် slice table ကို မဖန်တီးတော့ပါ။
