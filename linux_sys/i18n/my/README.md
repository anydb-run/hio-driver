# hio_linux_sys

hio runtime ၏ Linux အထူးစနစ်ပင်မိုင်းအခြေခံ၊ `io_uring` completion-type backend နှင့် `epoll` readiness-type backend နှစ်ခု ချင်း အသုံးပြုကြသော - topology detection၊ monotonic clock၊ kernel TLS၊ directory bulk scan၊ process spawning၊ anonymous shared memory၊ signal engine၊ နှင့် `inotify` နှင့် `pidfd` အခြေပြု file နှင့် process monitoring။

Linux backend နှစ်ခု၏ completion mechanism မတူညီသော်လည်း အောက်ခြေ system call များ သိပ်တူညီသည်။ ပင်မိုင်းများကို တစ်နေရာတည်းသို့ စုစည်းပြီး backend သည် event loop နှင့် contract binding သာ ထားရှိကာ kernel difference များကို `cfg` နှင့် feature gate ဖြင့် ဖော်ပြသည်။

## အဓိက ဂုဏ်သတ္တိများ

- Topology ကို တစ်ကြိမ်တည်း အဖတ်သုံး - `probe_cpu_li` သည် kernel က ပေးစွဲသော affinity mask နှင့် sysfs properties များ သာ ရှာဖွေပြီး container cpuset နှင့် `taskset` ကိန်းသေသတ်မှတ်မှုများ သဘာဝအတိုင်း အသက်ဝင်သည်။ Big/little cores၊ NUMA nodes နှင့် SMT same-core groups များကို တစ်ပတ်တည်း လွှဲချပြီး `LinuxTopo` နှင့် `LinuxClock` သည် `Topology` နှင့် `Clock` ကို တိုက်ရိုက် implement လုပ်သည်။
- Core pinning နှင့် clock ကို မှားခြား - `pin_current` သည် affinity mask နှင့် memory policy ကို သတ်မှတ်ပြီး၊ `confine_current` သည် thread ကို CPU အုပ်စုတစ်ခုတွင် ကန့်သတ်ပြီး scheduling flexibility ကို မြှင့်တင်ပေးသည်၊ `pin_verify` သည် current thread က target CPU တစ်ခုတည်းတွင် ပေါင်းစပ်ထားသလား ဆိုသည်ကို ပြန်စစ်ဆေးပြီး၊ `mono_now_ns` သည် `CLOCK_MONOTONIC` မှ nanoseconds ကို ရှာဖွေသည်။
- Kernel TLS ကို kernel ABI နဲ့ တိုက်ဆိုင် mapping လုပ်ထားသည်။ `TlsCryptoInfo` နဲ့ record key structure သုံးမျိုးကို `linux/tls.h` အတိုင်း byte-by-byte layout ချထားပြီး၊ size၊ alignment နဲ့ offset တွေကို compile-time assertion နဲ့ စစ်ဆေးထားပါသည်။ Key byte တွေကို destructor မှာ volatile write နဲ့ zero-clear လုပ်သည်။ `probe_kernel_tls` က process အတွင်းမှာ detection result တစ်ကြိမ်ပဲ cache ထားသည်။ `install_ktls_stream` က non-stream handle တွေကို reject လုပ်ပြီးနောက် `install_ktls_key` ဆီ handoff လုပ်သည်။ အောင်မြင်ပါက `TLS_TX_ZEROCOPY` (kernel `TLS_TX_ZEROCOPY_RO`၊ 5.19+) နဲ့ `TLS_RX_EXPECT_NO_PAD` (6.0+) တွေကို best-effort enable လုပ်သည်။ Kernel ဟောင်းတွေမှာ reject ဖြစ်လည်း installation ကို ထိခိုက် မလုပ်ပါ။
- Process-level signal engine - `sigaction` handler သည် lock-free generation counter ကို တိုးပြီး registered wakeup descriptor သို့ ကိုက်ပေးသည်။ `LinuxSignalState` သည် generation အလိုက် delivery ကို pending bit သို့ latch လုပ်ပြီး၊ `0 -> 1` installation နှင့် `1 -> 0` restoration သည် process handling တစ်ခုတည်းကို အမျှဝေသည်။
- Single-pass directory scan: `read_dir_bulk` က directory descriptor တစ်ခုပေါ်မှာ `getdents64` ကို loop လုပ်ပြီး၊ entry တစ်ခုစီကို အဲဒီ descriptor တည်းနဲ့ `statx` သုံးကာ metadata ဖြည့်ပေးသည်။ Kernel ဟောင်းတွေမှာ `fstatat` ကို fallback လုပ်သည်။ Batch buffer ကို thread-local နဲ့ reuse လုပ်ပြီး၊ ပထမဆုံး allocate လုပ်တဲ့အခါမှာပဲ zero-clear လုပ်သည်။ `volume_info` ကို `statfs` နဲ့ `FS_IOC_GETFLAGS` တွေနဲ့ free space နဲ့ case-folding အခြေအနေကို သတ်မှတ်သည်။
- Race-free process spawning - path search၊ environment merge၊ argument encoding၊ inherited descriptor validation နှင့် standard stream wiring များ `fork` မတိုင်မီတွင် ပြီးမြောက်သည်။ Child process သည် asynchronous-signal-safe system calls များသာ ဖြတ်သန်းပြီး၊ `execve` မအောင်မြင်ပါက close-on-exec error pipe မှတစ်ဆင့် ပြန်လည်ပေးပို့ကာ child process ကို reap လုပ်သည်။
- Sealed anonymous shared memory - `shm_create` သည် `memfd_create` ဖြင့် allocate လုပ်ပြီး `F_SEAL_SHRINK` ဖြင့် seal လုပ်ကာ `/dev/shm` naming conflict နှင့် crash residue များကို ကာကွယ်သည်။ `shm_from_raw` သည် ownership ကို လက်ခံမယ့် မတိုင်မီ descriptor validity ကို probe လုပ်သည်။
- တစ်ခုတည်းသော descriptor နားထောင်ခြင်း- `LinuxDirWatch` သည် non-blocking `inotify` descriptor တစ်ခုနှင့် kernel watch identifier တစ်ခုကိုသာ ထိန်းသိမ်းထားပြီး event အမည်များကို မူလ byte အတိုင်း ဖတ်ရှုသည်။ `open_pidfd` နှင့် `reap_pidfd` တို့သည် `pidfd` ကိုသုံး၍ child process များ ပိတ်ဆို့မည်ကို စောင့်ဆိုင်းပြီး kernel ဗားရှင်းအဟောင်းများတွင် `waitpid` သို့ ပြန်သုံးသည်။ handle တစ်ခုတည်းပေါ်ရှိ စောင့်ဆိုင်းမှုများစွာကို သီးခြားစီ မှတ်ပုံတင်ထားပြီး ဖျက်သိမ်းခြင်းသည် ယခုအကြိမ် မှတ်ပုံတင်ထားသည့် စောင့်ဆိုင်းမှုကိုသာ ဖျက်သိမ်းသည်။ polling leadership လွှဲပြောင်းမှု မပြီးစီးသေးသည့်အခါ မှတ်ပုံတင်ထားသော token အရ အသက်ရှင်နေသော နောက်တစ်ဦး စောင့်ဆိုင်းသူဆီသို့ လွှဲပြောင်းပေးသည်။

## Feature Gates

| Feature နာမည်    | အတွဲလိုက် enable         | အသစ်ထည့်သွင်းနိုင်စွမ်း                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Default empty feature | မရှိ              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) နဲ့ `topo` module (topology၊ core binding၊ `parse_cpu_list`၊ monotonic clock) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`၊ `volume_info` |
| `ktls`    | မရှိ               | `ktls` module: `SOL_TLS`၊ `TCP_ULP`၊ `TLS_*` constant တွေ၊ record key structure တွေ၊ `probe_kernel_tls`၊ `install_ktls_stream` နဲ့ `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`၊ `shm_create`၊ `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`、`hio_slab`、`parking_lot` | `LinuxSignal`、`LinuxSignalState` နှင့် re-export လုပ်ထားသော `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Linux မဟုတ်သော target များတွင် module မည်သည့်အရာမျှ compile မလုပ်ပါ။ crate သည် ပုံမှန်အတိုင်း build လုပ်နိုင်နေဆဲဖြစ်ပြီး workspace တစ်ခုလုံးကို slice check လုပ်ရန် အဆင်ပြေစေသည်။

## File Layout

- `src/lib.rs` - Module organization နှင့် feature gates။
- `src/topo.rs`: affinity mask၊ sysfs big.LITTLE core နှင့် NUMA parsing၊ core binding၊ single-pass zero-allocation `parse_cpu_list`၊ current CPU၊ `LinuxTopo`၊ `LinuxClock` နှင့် `mono_now_ns`။
- `src/eventfd.rs` - Linux backend နှစ်ခု ချင်း အသုံးပြုသော wakeup counter creation နှင့် drain။
- `src/volume.rs` - Volume block geometry နှင့် case-folding detection၊ bulk directory scan နှင့် mount snapshot အတွက် အသုံးပြုသည်။
- `src/ktls.rs`: kernel TLS constants၊ record key struct၊ `probe_kernel_tls`၊ `install_ktls_stream` နှင့် `install_ktls_key` (`ktls` feature)။
- `src/signal.rs` - `sigaction` handler၊ wakeup descriptor slots၊ process-level registry နှင့် signal handles (`signal` feature)။
- `src/fs_bulk.rs` - `getdents64` bulk scan နှင့် `statx` metadata (`fs` feature)။
- `src/proc.rs` - Race-free `fork`/`execve` spawning၊ descriptor whitelist နှင့် signal delivery (`proc` feature)။
- `src/shm.rs` - `memfd` sealed shared memory allocation၊ import နှင့် mapping (`shm` feature)။
- `src/watch.rs`：`inotify` ဒါရိုက်ထရီ စောင့်ကြည့်ခြင်း၊ `pidfd` ပရိုဆက်စ် ထွက်ခွာမှုကို စောင့်ဆိုင်းခြင်း နှင့် raw descriptor polling mask (`watch` အင်္ဂါရပ်) တို့ ပါဝင်သည်။ `drive_dir_watch`၊ `wait_proc_exit` နှင့် `wait_raw_fd` တို့သည် Linux backend နှစ်ခုတွင် ကျန်ရှိတော့သော စောင့်ဆိုင်းမှု လုပ်ငန်းစဉ် ကွဲပြားချက်များကို စုစည်းထားသည်။
- `src/mount.rs`: `/proc/self/mountinfo` snapshot၊ sorted diff နှင့် `LinuxMountWatch` mount watching (`watch` feature)။

## အသုံးပြုနည်းနှင့် API

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Kernel affinity mask ဖြင့် ခွင့်ပြုသော logical cores များသာ ပြန်အပ်ပြီး၊ container cpuset နှင့် taskset သဘာဝအတိုင်း အသက်ဝင်သည်။
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Current thread ကို pin လုပ်ပြီး ပြန်စစ်ဆေးသည်။
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotonic nanosecond clock၊ origin သည် မည်သည့်နေရာမဆို ဖြစ်နိုင်ပြီး၊ same clock ၏ readings များသာ နှိုင်းယှဉ်နိုင်သည်။
  let _now = mono_now_ns();
  Ok(())
}
```

### Topology နှင့် Clock

`probe_cpu_li` သည် ခွင့်ပြုထားသော logical cores များကို ပြန်အပ်သည်။ `LinuxTopo` နှင့် `LinuxClock` သည် `Topology` နှင့် `Clock` ကို သက်သက်အသီးသီး implement လုပ်သည်။ `pin_current` သည် thread ကို pin လုပ်ပြီး၊ `confine_current` သည် thread ကို core အုပ်စုတစ်ခုတွင် ကန့်သတ်ကာ scheduling flexibility ကို မြှင့်တင်ပေးသည်၊ `pin_verify` သည် ပြန်စစ်ဆေးသည်။

### Kernel TLS

`TlsCryptoInfo` နှင့် TX/RX record key များကို `linux/tls.h` layout အတိုင်း ဖွဲ့စည်းထားသည်၊ `probe_kernel_tls` သည် probe result ကို cache လုပ်ထားပြီး၊ `install_ktls_stream` သည် stream handle ကို ဦးစွာ validate လုပ်ပြီးနောက် `install_ktls_key` ဖြင့် socket ပေါ်တွင် key ကို install လုပ်သည်။

### Directory နှင့် Process Monitoring

`LinuxDirWatch::open` သည် `inotify` နားထောင်မှုကို ဖန်တီးပြီး `drain_event_li` သည် event များကို မူလ byte အတိုင်း ဖတ်ရှုသည်။ `open_pidfd` နှင့် `reap_pidfd` တို့သည် child process များ ပိတ်ဆို့မည်ကို စောင့်ဆိုင်းပြီး kernel ဗားရှင်းအဟောင်းများတွင် `waitpid` သို့ ပြန်သုံးသည်။ shared descriptor ကို polling လုပ်နေသော handle ကို ပိတ်သည့်အခါ wake-up signal ရရှိပြီး ပိတ်ဆို့ပြီးသား status ကို ပြန်ပေးသည်။ kernel နားထောင်မှုကို unregister လုပ်ခြင်းသည် wake-up callback များမတိုင်မီ ဖြစ်ပွားပြီး callback အတွင်း တူညီသော path ကို ပြန်လည်နားထောင်ခြင်းဖြင့် ယင်း၏ validity ကို ထိန်းသိမ်းထားသည်။

### Shared Memory

`shm_create` သည် `memfd_create` ဖြင့် allocate လုပ်ပြီး `F_SEAL_SHRINK` ဖြင့် seal လုပ်ကာ၊ `shm_from_raw` သည် descriptor ကို လက်ခံမယ့် မတိုင်မီ validity ကို verify လုပ်သည်။
