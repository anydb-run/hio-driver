# hio_bare

hio ၏ bare metal နှင့် unikernel နောက်ခံပိုင်း။ ၎င်းသည် board-level ကုဒ်မှ ပံ့ပိုးပေးသော `BarePlatHook` တစ်ခုဖြင့် operating system call များကို အစားထိုးသည်—monotonic clock၊ `wfi` အချိန်ကြာရှည်စွာ အိပ်စက်မှုနှင့် core များကြား interrupt၊ ထို့ပြင် block device နှင့် NIC အတွက် completion ring နှစ်ခု။ Volume enumeration၊ mount listener၊ shared memory၊ task isolation၊ console နှင့် signal စသည့် domain capability များကို ချိတ်ထုတ်နိုင်သော domain hook များမှတစ်ဆင့် ချိတ်ဆက်ပြီး device အားလုံးကို interface တစ်ခုတည်းထဲ ထည့်သွင်းရန် မလိုတော့ပါ။

Driver များသည် `core` နှင့် `alloc` သာသာ depend လုပ်ပြီး `target_os = "none"` ပေါ်တွင် တိုက်ရိုက် compile နိုင်သည်။ Submission ကို loop thread က ချုပ်ုပ်ဆွဲဆဲဖြစ်သည် - runtime သည် submission queue မှ descriptor များကို ဆွဲယူပြီး device ကို program လုပ်သည်၊ device complete ဖြစ်လျှင် hook ၏ completion ring ထဲသို့ `BareDoneItem` ကို write-back လုပ်သည်၊ hook သည် allocation မျှတကောင်း မရှိ၊ blocking lock မျှတကောင်း မရှိဘဲ interrupt-side operation များသာ လုပ်သည်။ Domain hooks များသည် owner core ပေါ်တွင် synchronous ဖြင့် execute ရပြီး board-level lock ကို အတိုငယ် ယူဆွဲနိုင်သော်လည်း block သို့မဟုတ် sleep ဖြစ်စေခွင့် မပြုပါ။

## အဓိက Features

- Submission ring နှစ်ခုနှင့် completion ring နှစ်ခု - block device နှင့် network request များကို queue တစ်ခုချင်းစီတွင် စီစဉ်ပြီး board-level code သည် queue ဖြင့် descriptor များကို ဆွဲယူကာ၊ interrupt-side သည် slot key ဖြင့် completion ကို write-back လုပ်သည်။
- On-demand slot table growth - driver start တွင် slot များကို reserve မလုပ်ဘဲ capacity သည် first write တွင် page ဖြင့် increment လုပ်ပြီး `sq_cap` limit တွင် ရှိရမည်၊ slot address သည် descriptor lifecycle အတွင်း တည်ငြိမ်ပြီး သက်တမ်းတစ်ခုလုံးတွင် မပြောင်းလဲပါ။
- Generation number anti-reuse - slot release တွင် generation ကို increment လုပ်ပြီး task cancel ဖြစ်ပြီးမှ late completion သည် generation မ ကိုက်ညီမှုကြောင့် stale completion အဖြစ် count လုပ်ပြီး reused slot ကို hit မလုပ်တော့ပါ။
- Lossless wake-up — wake-up code နှင့် completion count ကို `AtomicU64` တစ်ခုထဲ ထည့်သွင်းပြီး CAS တစ်ကြိမ်တည်းဖြင့် notification ကို လက်ခံယူကာ generation ကို တိုးမြှင့်သည်။ အိပ်စက်မည်မတိုင်မီ အတူတူ critical section ထဲတွင် စစ်ဆေးပြီး၊ အချိန်ကြာရှည်စွာ စောင့်ဆိုင်းမှုအတွက် `wfi` နှင့် core များကြား interrupt ကို အသုံးပြုသည်။
- Orthogonal features - `fs`၊ `net`၊ `watch`၊ `shm`၊ `proc`၊ `tty`၊ `signal` များသည် တစ်ခုချင်းစီ independent ဖြစ်ပြီး default တွင် အားလုံး disable ဖြစ်ကာ `aarch64-unknown-none` နှင့် `x86_64-unknown-none` တွင် ကိုယ့်လိုအသွင်ကို compile နိုင်သည်။
- ချိတ်ဆက်နိုင်သော domain hook များ - `BareBlkVolumeHook`၊ `BareShmHook`၊ `BareProcHook`၊ `BareConsoleHook`၊ `BareSignalHook` များကို `BareDriver::set_*_hook` မှတစ်ဆင့် တပ်ဆင်သည်။ hook လွတ်နေလျှင် နှိုင်းယှဉ်သော capability မှ `Unsupported` ပြန်လာပြီး၊ `cap()` သည်လည်း ထို capability ကို ပိတ်မည်။
- Handle ownership verification - mount watching နှင့် signal watching handle များတွင် owner identifier ပါဝင်ပြီး အခြား driver တစ်ခုအတွက် hand လက်ခံလျှင် `InvalidInput` နှင့် return လုပ်ကာ unrelated slot များကို misoperate မလုပ်တော့ပါ။
- standard library မူတည်မှုမရှိပါ— driver အတွင်းပိုင်း error များအတွက် `Display` ကို ကိုယ်တိုင်ရေးသားအကောင်အထည်ဖော်ပြီး `hio_trait::IoError` သို့ ပြောင်းလဲကာ device ၏ မူရင်း status code များကို ထိန်းသိမ်းထားသည်။ domain hook များက `IoResult` ကို တိုက်ရိုက်ပြန်ပေးပြီး public interface များက internal error enum ကို ထုတ်ဖော်မပြပါ။

## အင်္ဂါရပ်ဂိတ်ချုပ်မှု

| အင်္ဂါရပ်အမည်   | ပူးတွဲဖွင့်သည်     | ထပ်တိုးစွမ်းရည်များ                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| မူလအားဖြင့် ဗလာ   | မရှိ           | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`、`BareFile`、`FsBulkDirDriver` နှင့် `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm`    | မရှိ           | `ShmDriver`、`BareShmRegion`、`BareShmHook` နှင့် ချိန်ညှိမှု ကိန်းသေများ                    |
| `proc`   | မရှိ           | `ProcSpawnDriver`、`BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`、`BareRawGuard`、`BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`、`BareSignal`、`BareSignalHook`                            |

`hio_slab` ကို ပြန်လည်ရယူနိုင်သော ဆလော့ဇယား လိုအပ်သည့် ဖြတ်တောက်မှုများတွင်သာ ထည့်သွင်းသည်။ `shm` နှင့် `proc` ကို ဒိုမိန်း ချိတ်များက လုံးလုံးလျားလျား ထမ်းဆောင်ပြီး ထို မှီခိုမှုကို မဆွဲသွင်းပါ။

## File Layout

| ဖိုင် | အကြောင်းအရာ |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs` | Module export နှင့် public interface များ။ |
| `src/hook.rs` | `BarePlatHook`၊ `BareDoneItem` နှင့် portable `BareNullHook`။ |
| `src/driver/`            | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`、ဒီစခရစ်တာ တန်းစီများ နှင့် လိုအပ်သလို ကြီးထွားသော ဆလော့ဇယား။ |
| `src/future.rs` | Completion ကို wait လုပ်ရသော operation task များ - state၊ fixed-length result၊ read buffer နှင့် write buffer။ |
| `src/error.rs` | Internal error classification နှင့် completion status decoding။ |
| `src/event_queue.rs` | Mount၊ directory နှင့် console က ယူဆွဲသော shared event queue။ |
| `src/op.rs` | Descriptor opcode၊ option bits နှင့် completion flag bits။ |
| `src/fs.rs` | `FsDriver` implementation နှင့် `BareFile`။ |
| `src/fs_bulk.rs` | `FsBulkDirDriver` implementation - bulk directory နှင့် volume info။ |
| `src/net.rs` | `NetDriver` implementation၊ `BareSock`၊ `BareUnboundSock` နှင့် `BareBufPool`။ |
| `src/watch.rs` | `WatchDriver` implementation၊ `BareDirWatch` နှင့် directory event queue။ |
| `src/mount.rs` | `MountWatchDriver` implementation၊ `BareMountWatch` နှင့် hot-plug event queue။ |
| `src/shm.rs` | `ShmDriver` implementation နှင့် `BareShmRegion`။ |
| `src/proc.rs` | `ProcSpawnDriver` implementation နှင့် exit status query။ |
| `src/tty.rs` | `TtyDriver` implementation၊ `BareRawGuard` နှင့် console event queue။ |
| `src/signal.rs` | `SignalDriver` implementation၊ `BareSignal` နှင့် interrupt bitmap delivery။ |
| `tests/bare_sim.rs` | Deterministic simulation - completion injection၊ inter-core interrupt၊ timeout နှင့် cancellation။ |
| `tests/bare_ext_sim.rs` | Domain hooks simulation - volume enumeration၊ mount၊ shared pages၊ task၊ console နှင့် signal။ |

## အသုံးပြုမှုနှင့် အင်တာဖေ့စ်

Board-level code သည် hook ကို ပထမ implement လုပ်ပြီး driver ကို loop thread အတွက် hand over လုပ်သည် -

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// ဘုတ်အဆင့် ဟွတ်ခ် အရိုးစု- မက်သဒ်တစ်ခုစီသည် သက်ဆိုင်ရာ ဟာ့ဒ်ဝဲကို ဖတ်ခြင်း သို့မဟုတ် မောင်းနှင်ခြင်း ပြုလုပ်သည်။
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // ဘုတ်အဆင့် တိုင်မာကို ဖတ်သည်
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // နိုးထမှု ကုဒ်ကို ပြန်လည်စစ်ဆေးပြီး ထို့နောက် wfi သို့မဟုတ် hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // နျူကလိယပ်စ်များကြား ကြားဖြတ်ကို စတင်လှုံ့ဆော်သည်
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ဆိုင်းငံ့နေသော ဘလော့ခ်ပြီးစီးမှုများကို out_li သို့ ရွှေ့သည်
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ဆိုင်းငံ့နေသော ကွန်ရက်ပြီးစီးမှုများကို out_li သို့ ရွှေ့သည်
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // လှည့်ပတ်သီဒ်သည် ခေတ္တသိမ်း ဒီစခရစ်ပ်တာများကို ဦးစွာ ထုတ်ယူပြီး ၎င်းတို့ဖြင့် စက်ပစ္စည်းကို ပရိုဂရမ်လုပ်ကာ ထို့နောက် ပြီးစီးမှု သို့မဟုတ် နျူကလိယပ်စ်ဖြတ်ကျော် နိုးထမှုကို စောင့်ဆိုင်းသည်။
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // item_li[..n] ဖြင့် ဘလော့ခ်စက်ပစ္စည်းကို ပရိုဂရမ်လုပ်သည်။
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` သည် `Arc<dyn BarePlatHook>` ကို accept လုပ်ပြီး board-level code သည် hook ကို interrupt injection အတွက် ယူဆွဲထားနိုင်ကာ loop thread သည် `Rc<BareDriver>` ကို ဆက်လက်ယူဆွဲသည်။

### Driver

- `new` / `new_on` - `DriverCfg` ဖြင့် driver နှင့် wakeup handle ကို create လုပ်ပြီး logical processor သည် default တွင် zero ဖြစ်သည်။
- `with_shared_hook` - Shared hook ဖြင့် driver ကို create လုပ်ပြီး board-level side မှ interrupt entry ကို ယူဆွဲထားနိုင်သည်။
- `now_ns` - Board-level monotonic clock ကို read လုပ်ပြီး `Clock` ကို တစ်ချိန်တည်း satisfy လုပ်သည်။
- `flush_submit` - Staged descriptors များကို available submission queue သို့ move လုပ်ပြီး၊ `submit_all` မှာ false ဖြစ်လျှင် တစ်ချိန်တည်းတွင် အများဆုံး 32 items မျှသာ move လုပ်သည်။
- `drain_blk_submit_li` / `drain_net_submit_li` - Device category အလိုက် descriptor များကို ဆွဲယူပြီး written count ကို return လုပ်သည်။
- `submit_wait` — ပထမ submit ပြီးနောက် completion ring နှစ်ခုကို ချွတ်လှောသည်။ completion မရှိပါက timeout အရ `wfi` သို့ဝင်ပြီး core များကြား interrupt ဖြင့် နိုးကြားခံရပါက သုည ပြန်ပေးသည်။
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`- လုပ်ငန်းစဉ်အတွင်း ဆလော့များ၊ ဟောင်းနွမ်းသော ပြီးစီးမှုများ၊ ပယ်ဖျက်ပြီးနောက် ပြီးစီးမှုက ပြန်လွှတ်ပေးသော မိဘမဲ့များ၊ ယာယီသိမ်းထားသော ဒီစခရစ်တာများနှင့် ရယူရန် စောင့်ဆိုင်းနေသော ဒီစခရစ်တာများ၏ အရေအတွက်များ။
- `local_wake` - မိမိ loop သို့ အညှိ `BareWake` ကို return လုပ်သည်။
- `BareQueue` သည် ဘလောက်ကိရိယာနှင့် ကွန်ရက် တင်သွင်းမှု တန်းစီများကို ခွဲခြားသည်။ `slot_leak_cnt` သည် ဒရိုက်ဗာ ပျက်စီးချိန်တွင် မပြန်အပ်ရသေးသော ဆလော့များကို အစီရင်ခံပြီး ဘုတ်အဆင့် စမ်းသပ်မှုများက ယိုစိမ့်မှုကို စစ်ဆေးနိုင်သည်။

### ပလက်ဖောင်းနှင့် တိုပိုလိုဂျီ

- `BarePlatform<H>` သည် `Platform` ကို implement လုပ်သည် - `probe_topo` သည် single-core `BareTopo` ကို return လုပ်ပြီး၊ `new_driver` သည် `H::default()` ဖြင့် hook ကို construct လုပ်သည်။ Runtime parameters လိုအပ်သော board များသည် `BareDriver::new_on` ကို တိုက်ရိုက်သုံးသည်။
- `BareTopo::new`（နှင့် `Default`）သည် တစ်ကိုးတည်း တူညီသော စွမ်းဆောင်ရည် တိုပိုလိုဂျီကို တည်ဆောက်ပြီး `with_cpu_li` သည် ဘုတ်၏ ကိုယ်ပိုင် ပရိုဆက်ဆာဇယားကို လက်ခံသည်။ `pin_current` က လက်ရှိကိုးကို မှတ်တမ်းတင်ပြီး `pin_verify` က မှတ်တမ်းကို စစ်ဆေးသည်။
- `BareWake` သည် `RemoteWake` ကို အကောင်အထည်ဖော်သည်—`wake` သည် wake-up code ကို တိုးမြှင့်ပြီး core များကြား interrupt ကို trigger လုပ်သည်။ `wake_from_core` သည် source core သည် owner core ဖြစ်နေလျှင် pending flag ကိုသာ သတ်မှတ်ပြီး interrupt မ trigger လုပ်ပေ။

### File System

`fs` ကို enable လုပ်လျှင် `FsDriver` ကို implement လုပ်ပြီး handle type သည် `BareFile` ဖြစ်ကာ `Cap::direct_io` သည် true ဖြစ်သည်။

- Open၊ read၊ write၊ sync၊ truncate၊ preallocate၊ access hints နှင့် close များသည် block submission queue မှတစ်ဆင့် ဖြတ်သန်းပြီး buffer များနှင့် path များသည် completion မမီသော အထိ task က ယူဆွဲထားသည်။
- `file_stat` နှင့် `fs_stat` သည် device မှ write-back လုပ်သော `FileStat` ကို slot result buffer မှ copy လုပ်သည်။ Result buffer သည် fixed 128 bytes ဖြစ်သည်။
- `fs_mkdir`၊ `fs_mkdir_all`၊ `fs_unlink`၊ `fs_rmdir`၊ `fs_rename` နှင့် `fs_sync_dir` များသည် status ကိုသာ write-back လုပ်သည်။
- `fs_read_dir` သည် `Unsupported` နှင့် return လုပ်သည် - directory entries သည် variable-length filenames ပါဝင်ပြီး fixed-length descriptor ABI ဖြင့် express မရဘဲ board သည် ကိုယ်ပိုင် record format လိုအပ်သည်။

### Network

`net` ကို enable လုပ်လျှင် `NetDriver` ကို implement လုပ်သည်။

- `sock_open` သည် socket number pair ကို assign လုပ်ပြီး network submission queue တွင် control descriptor ကို submit လုပ်ကာ၊ option bits များကို `op` module တွင် ကြည့်ပါ။ `sock_adopt` သည် unbound handle ကို loop-owned `BareSock` သို့ convert လုပ်သည်။
- `buf_pool_new` သည် `BareBufPool` ကို return လုပ်ပြီး chunk count နှင့် bytes per chunk ကို record လုပ်သည်။ Chunk count သို့မဟုတ် bytes per chunk zero ဖြစ်ပါက reject လုပ်သည်။ `ManagedBuf` သည် `Vec<u8>` ဖြစ်သည်။
- `sock_close` သည် network completion ring မှတစ်ဆင့် ဖြတ်သန်းပြီး complete ဖြစ်ပါက handle ကို hand back လုပ်သည်။

### Watch

`watch` ကို enable လုပ်လျှင် `WatchDriver` ကို implement လုပ်သည်။

- `dir_watch_open` သည် path နှင့် filter bits ကို store လုပ်ပြီး empty filter ကို reject လုပ်သည်။ Board သည် loop thread ပေါ်တွင် directory changes ကို ရယူပြီး `inject_dir_event` ကို call လုပ်ကာ၊ driver သည် events ကို latch လုပ်ပြီး corresponding task များကို wake လုပ်သည်။
- Watch handle drop တွင် မိမိ events နှင့် waiters များကို clear လုပ်ပြီး `dir_watch_close` မဟုတ်မှန်ပင် residual မဖြစ်တော့ပါ။
- `dir_watch_next` သည် ထို watch ၏ event အားလုံးကို တစ်ကြိမ်တည်း ယူယူသည်။ တူညီသော watch တစ်ခုကို task အမြောက်အမြား တစ်ပြိုင်နက်တည်း စောင့်ဆိုင်းနိုင်ပြီး၊ စောင့်ဆိုင်းမှုတစ်ခုစီ သီးခြားစီ မှတ်တမ်းတင်ခံရသည်။ cancel သည် မိမိကိုယ်ကိုသာ ဖျက်သိမ်းပြီး event မည်သည့်တစ်ခုမှ မကျန်ရန် သေချာသည်။
- `dir_watch_close` သည် idempotent ဖြစ်ပြီး၊ close ဖြစ်ပြီးမှ events များကို discard လုပ်ကာ subsequent waits များသည် `Closed` နှင့် return လုပ်သည်။
- `proc_wait_exit` နှင့် `raw_fd_wait` တို့သည် network completion ring ဖြင့် ဖြတ်သန်းပြီး exit status နှင့် ready flag ကို အသီးသီး decode လုပ်သည်။ raw descriptor listener handle သည် `BareRawHandle` ဖြစ်သည်။ child process က exit လုပ်သောအခါ board က network ring သို့ `PROC_WAIT` completion ကို ပို့ဆောင်ပြီး synchronization query branch မရှိပါ။

### Domain Hooks

ဒိုမိန်း ချိတ်များကို ဒရိုက်ဗာအတွင်း `&'static dyn` ပုံစံဖြင့် သိမ်းဆည်းပြီး `set_*_hook` ဖြင့် တပ်ဆင်သည်။ မတပ်ဆင်ထားသော ချိတ်များက သက်ဆိုင်ရာ ခေါ်ဆိုမှုကို `Unsupported` ပြန်စေသည်။ `IoDriver::cap()` က သက်ဆိုင်ရာ ဘစ်ကို ရှင်းပစ်မည်။ `CAP` ကိန်းသေက ကွန်ပိုင်းလ်အချိန် အင်္ဂါရပ်များကို ဆက်လက်ထင်ဟပ်နေသည်။ `BareNullHook` သည် ပလက်ဖောင်း ချိတ်များ၏ အလွတ်အကောင်အထည်ဖော်မှုဖြစ်ပြီး စမ်းသပ်မှုများနှင့် ဟာ့ဒ်ဝဲနှင့် မချိတ်ဆက်ရသေးသော ဘုတ်အဆင့် စတင်မှုအတွက် သုံးသည်။

- `BareBlkVolumeHook` (`fs`/`watch`) - `read_dir_bulk` နှင့် `volume_info` သည် `FsBulkDirDriver` ကို support လုပ်ပြီး၊ `mount_list` သည် mount watching အတွက် initial snapshot ကို ပေးသည်။ Directory entries များသည် board-level read-only volume layer မှ တိုက်ရိုက် produce လုပ်ပြီး block descriptors မှတစ်ဆင့် မဖြတ်သန်းပါ။
- `MountWatchDriver` (`watch`): `mount_watch_open` ပထမဆုံးဖွင့်သည့်အခါ hook seed ဖြင့် snapshot ကို စတင်ထည့်သွင်းသည်။ board သည် `inject_mount_event` ဖြင့် hot-plug ကို အသိပေးပြီး၊ driver သည် snapshot ကို update လုပ်ကာ စောင့်ဆိုင်းနေသော task များအားလုံးကို ဘယ်လ်ထုတ်သည်။ တစ်ပါးမတူသော watch တစ်ခုတွင် concurrent စောင့်ဆိုင်းမှုများ ပံ့စွဲနိုင်သည်။ တစ်ပါးမတူသော watch တစ်ခုအတွက် backlog သည် ၈ ချော်ပါက `Overflow` တစ်ခုတည်းအဖြစ် ပေါင်းစည်းပြီး၊ caller သည် `mount_list` ကို နောက်တစ်ကြိမ် ဖတ်ရှုသင့်သည်။ handle သည် owner identifier ကို ထားရှိပြီး၊ အခြား driver သို့ ပေးသွားပါက `InvalidInput` ပြန်ရမည်။
- `BareShmHook`（`shm`）：`shm_alloc` သည် သီးသန့်ထားသော ရုပ်ပိုင်းစာမျက်နှာ ပေါင်းကန်မှ တိုက်ရိုက်မြေပုံခြေနှင့် ရုပ်ပိုင်းလက်ကိုင်ကို ပြန်ပေးသည်။ ဒရိုက်ဗာက ချိန်ညှိမှုနှင့် အရှည်ကို စစ်ဆေးပြီး `BareShmRegion` ပျက်စီးချိန်တွင် `shm_free` မှတစ်ဆင့် ခွဲတမ်းကို ပြန်အပ်သည်။ မူလချိန်ညှိမှုမှာ 4 KiB（`BARE_SHM_ALIGN`）ဖြစ်ပြီး `shm_create_aligned` သည် 16 KiB（`BARE_SHM_ALIGN_MAX`）အထိ ပံ့ပိုးသည်။ `shm_from_raw` သည် `shm_adopt` မှတစ်ဆင့် လွှဲပြောင်းပြီးသော ဧရိယာကို လွှဲယူသည်။ မူလအားဖြင့် `Unsupported` ပြန်သည်။
- `BareProcHook`（`proc`）— `spawn` သည် pid နှင့် standard stream pipe handle ကို ပြန်ပေးပြီး `signal` သည် `ProcSignal` ကို ပို့ဆောင်သည်။ child process က exit လုပ်သောအခါ board က network ring ထဲသို့ `PROC_WAIT` completion ကို ပို့ဆောင်ပြီး `proc_wait_exit` က `ProcExitStatus` ကို decode လုပ်သည်။
- `BareConsoleHook` (`tty`): `info` သည် `TtyInfo` ပြန်လွှဲပြီး၊ `set_raw` သည် switch မပြုမီ ရှိခဲ့သော state ကို ပြန်လွှဲသည်။ `BareRawGuard` destructor သည် ထို state ကို တိတိကျကျ ပြန်လည်ရရှိနိုင်ပြီး၊ nested ပုံစံဖြင့် အသုံးပြု၍ လုံခြုံသည်။ board သည် `inject_tty_event` ဖြင့် key input၊ abort key သို့မဟုတ် window size ပြောင်းလဲမှုများကို အသိပေးပြီး၊ `tty_next_event` သည် စောင့်ဆိုင်းနေသော task များအားလုံးကို ဘယ်လ်ထုတ်သည်။ တစ်ပါးမတူသော console တစ်ခုတွင် concurrent စောင့်ဆိုင်းမှုများ ပံ့စွဲနိုင်ပြီး၊ တစ်ကြိမ်သုံး event အတိုင်းအတာမှာ `BARE_TTY_EVENT_MAX` ဖြစ်ပြီး၊ event မျိုးစုံမှာ `BareTtyEvent` / `BareTtyEventKind` ဖြစ်သည်။
- `BareSignalHook`（`signal`）— interrupt handler သည် atomic bitmap ကိုသာ set လုပ်ပြီး `take_pending` က loop core ပေါ်တွင် ချွတ်လှောသည်။ driver သည် signal အမျိုးအစားတစ်ခုစီကို ၎င်းကို request လုပ်ထားသော listener တွင် latch လုပ်ပြီး task ကို wake up လုပ်သည်။ ထပ်ခါထပ်ခါ signal များကို ပေါင်းစပ်သည်။ `inject_signal` ကို loop thread များက တိုက်ရိုက် ပို့ဆောင်ရန် အသုံးပြုသည်။ listener handle များကလည်း owner ကို စစ်ဆေးပြီး external handle များအတွက် `InvalidInput` ကို ပြန်ပေးသည်။

## Descriptor ABI

`BareSubmitItem` သည် `#[repr(C)]` 12-field descriptor ဖြစ်ပြီး (`_pad` explicit padding field ပါဝင်ကာ)၊ `slot_key` zero ဖြစ်လျှင် control-only ဖြစ်ပြီး completion reclaim မလုပ်ပါ။ `op` module သည် stable opcodes များကို ပေးသည် -

- File operations 1 မှ 16၊ network operations 32 နှင့် 33၊ watch operations 48 နှင့် 49။
- `flag` သည် open options၊ sync level၊ access hints သို့မဟုတ် readiness direction ကို carry လုပ်ပြီး၊ `handle` သည် file၊ socket၊ watch သို့မဟုတ် process handle ဖြစ်ကာ၊ `off` နှင့် `arg0`၊ `arg1` များသည် offsets နှင့် additional scalars ကို carry လုပ်ပြီး၊ `addr` နှင့် `len` များသည် input ကို describe လုပ်ကာ၊ `out_addr` နှင့် `out_len` များသည် fixed-length output ကို describe လုပ်သည်။

`BareDoneItem` သည် `#[repr(C)]` 16-byte record ဖြစ်သည် - `slot_key` သည် slot သို့ back-point ပြီး၊ `res` သည် byte count၊ handle သို့မဟုတ် negative status ဖြစ်ကာ၊ `flag` သည် readiness သို့မဟုတ် exit flag ဖြစ်သည်။ Negative status များသည် `IoError` သို့ map လုပ်ပြီး original code ကို preserve လုပ်သည်။
