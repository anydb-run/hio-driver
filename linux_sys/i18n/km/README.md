# hio_linux_sys

មូលដ្ឋានពន្លឹកប្រព័ន្ធខាស Linux នៃ hio ដែលដើរការ ដែល backend ប្រភេទ completion នៃ `io_uring` និង backend ប្រភេទ readiness នៃ `epoll` រួមប្រើគ្នា៖ ការស្វែងរក topology ម៉ោង monotonic កូរ TLS ការស្កេន directory ជាច្រើន ការបង្កើត process shared memory ទេនិម ម៉ាស៊ីនសញ្ញា និងការតាមដាន file និង process ដោយផ្អែកលើ `inotify` និង `pidfd` ។

ការយុត្តិវិធី completion របស់ backend ទាំងពីរ Linux ខុសគ្នា ប៉ុន្តែការហៅប្រព័ន្ធជាក់ជាស្ទើរតែដូចគ្នា។ ការប្រមូលផ្តុំពន្លឹកទាំងនេះនៅកន្លែងតែមួយ backend រក្សាត្រឹមតែ event loop និងការតភ្ជាក់ contract ខណៈពេលភាពខុសគ្នារបស់ kernel ត្រូវបានបង្ហាញដោយ `cfg` និង feature gate។

## ពណ៌នាសំខាន់

- ការស្វែងរក topology ម្ដងរួច៖ `probe_cpu_li` តែងតែអាន affinity mask ដែល kernel បានរាយការណ៍ និង sysfs attributes ព្រមទាំង cpuset នៃ container និង `taskset` restrictions ធ្វើឱ្យប្រព័ន្ធរាល។ ការបកស្រាយ large-core NUMA nodes និង SMT same-core groups រួមគ្នា `LinuxTopo` និង `LinuxClock` អនុវត្ត `Topology` និង `Clock` ផ្ទាល់។
- ការបិទ CPU និងម៉ោងឃ្លាផ្តាច់៖ `pin_current` កំណត់ affinity mask និង memory policy `confine_current` កំណត់ thread ក្នុងក្រុម CPU មួយ និងរក្សា flexibility នៃ scheduling `pin_verify` ពិនិត្យមើលថា thread បច្ចុប្បន្នត្រូវបានបិទទៅ CPU គោលដៅប៉ុន្មាន `mono_now_ns` អាន `CLOCK_MONOTONIC` នៅកម្រិត nanosecond។
- TLS ខឺណែលឆ្លងកាត់ ABI ខឺណែលដោយផ្ទាល់៖ `TlsCryptoInfo` និងរចនាសម្ព័ន្ធខ្លឹមសោរកំណត់ត្រាទាំងបីត្រូវបានរៀបចំតាមបៃតូមដូចក្នុង `linux/tls.h` ហើយទំហំ ការតម្រឹម និងអូហ្វសេតត្រូវបានផ្ទៀងផ្ទាត់ដោយការបញ្ជាក់នៅពេលកុំប៊ីល។ បៃតូមខ្លឹមសោរត្រូវបានសរសេរសូន្យដោយ volatile នៅពេលបំផ្លាញ។ `probe_kernel_tls` រក្សាទុកលទ្ធផលរកឃើញមួយដងក្នុងប្រូសេស ហើយ `install_ktls_stream` បដិសេធខ្សែដែលមិនមែនជាខ្សែ រួចបញ្ជូនទៅ `install_ktls_key` បន្ទាប់ពីជោគជ័យ វាព្យាយាមបើក `TLS_TX_ZEROCOPY` (ខឺណែល `TLS_TX_ZEROCOPY_RO` 5.19+) និង `TLS_RX_EXPECT_NO_PAD` (6.0+) ការបដិសេធដោយខឺណែលចាស់មិនប៉ះពាល់ដល់ការដំឡើងទេ។
- ម៉ាស៊ីនសញ្ញាកម្រិត process៖ handler `sigaction` គ្រាន់តែ increment ក្រិតមិនមាន lock ដូចជា generation count ហើយ write ទៅ wake-up descriptor ដែលបាន register រួចហើយ។ `LinuxSignalState` តាម generation កំណត់ delivery ទៅ pending bit `0 -> 1` install និង `1 -> 0` restore ចែករំលែក process disposition មួយ។
- ការស្កេនឌីរ៉ិចតែមួយដង្ហើម៖ `read_dir_bulk` រង្វិលជុំ `getdents64` លើឌីរ៉ិចទូរដែលមានដែនពិពណ៌នាមួយ ហើយបំពេញមេតាដាតាឱ្យមួយៗដោយប្រើ `statx` លើដែនពិពណ៌នាដដែល សម្រាប់ខឺណែលចាស់វាប្រើ `fstatat` ជំនួស។ បំណែកប៊ូហ្វស្រុងត្រូវបានប្រើឡើងវិញតាមថ្នាំងដែលមានស្រាប់ ហើយត្រូវបានកំណត់ទំហំ និងសូន្យក្នុងលើកដំបូងប៉ុណ្ណោះ។ `volume_info` កំណត់ទំហំផ្ទុក និងការបិទអក្សរធំតូចដោយប្រើ `statfs` និង `FS_IOC_GETFLAGS`។
- ការបង្កើត process គ្មាន race៖ ការស្វែងរក path ការរួមបញ្ចូល environment ការ encode parameters ការ validate inherited វិសោធិសញ្ញា និងការភ្ជាប់ standard វិសោធិសញ្ញា ទាំងអស់បំពេញមុន `fork`។ កូន process ត្រឹមតែដំណើរការសាបសូរ signal-safe system calls `execve` បរាជ័យ ត្រូវបាន relay តាម close-on-exec error វិសោធិសញ្ញា និង recycle កូន process។
- ការសោ shared memory ទេនិម៖ `shm_create` ប្រើ `memfd_create` ដើម្បី allocate និងសោដោយ `F_SEAL_SHRINK` ជៀសវាង conflict នៃ `/dev/shm` naming និង residue នៃ crash។ `shm_from_raw` ត្រឹមតែ probe វិសោធិសញ្ញា validity មុន takeover ownership។
- ការស្តាប់ឌីសគ្រីបទ័រតែមួយ៖ `LinuxDirWatch` រក្សាទុកតែឌីសគ្រីបទ័រ `inotify` non-blocking មួយ និងស្លាក watch របស់ kernel មួយ ឈ្មោះព្រឹត្តិការណ៍ត្រូវបានវិភាគតាម raw bytes; `open_pidfd` និង `reap_pidfd` ប្រើ `pidfd` រង់ចាំ child process ចាកចេញ ក្នុង kernel ចាស់ fallback ទៅ `waitpid`។ ការរង់ចាំច្រើននៅលើ handle តែមួយនីមួយៗបានចុះបញ្ជី ការបោះបង់លុបតែការចុះបញ្ជីនៅឱកាសនេះ; នៅពេល handover ធនភាព poll មិនបានបញ្ចប់ បញ្ជូនតាម token ចុះបញ្ជីទៅអ្នករង់ចាំដែលនៅរស់បន្ទាប់។

## ការបិទ feature

| ឈ្មោះ feature    | បើកតាម          | សមត្ថភាពថ្មី                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| លក្ខណៈសម្បត្តិទទេស្តង់ដារ | គ្មាន              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) និងម៉ូឌុល `topo` (តូប៉ូឡូស៊ី ការភ្ជាប់ទៅខឺណែល `parse_cpu_list` និងនាឡិកាម៉ូណូតូនិក) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk` `volume_info`                                                                  |
| `ktls`    | គ្មាន               | ម៉ូឌុល `ktls`៖ `SOL_TLS`, `TCP_ULP`, ថេរ `TLS_*`, រចនាសម្ព័ន្ធខ្លឹមសោរកំណត់ត្រា, `probe_kernel_tls`, `install_ktls_stream` និង `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` និង `POSIX_SUPPORTED` ដែលត្រូវបាននាំចេញឡើងវិញ                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

សម្រាប់គោលដៅដែលមិនមែនជា Linux គ្មានម៉ូឌុលណាមួយត្រូវបានកុំប៊ីលទេ ប៉ុន្តែ crate នៅតែអាចកុំប៊ីលបានធម្មតា ដើម្បីងាយស្រួលពិនិត្យមើលវិសាលភាពទាំងមូលនៃការងារ។

## រចនាសម្ព័ន្ធ file

- `src/lib.rs`៖ ការរៀបរាប់ module និងការបិទ feature។
- `src/topo.rs`៖ ម៉ាស់ភាពសមស្រប ការវិភាគស្នូលធំតូចនិង NUMA តាម sysfs ការភ្ជាប់ទៅខឺណែល `parse_cpu_list` ដែលមិនបង្កើតបំណែកថ្មីសូន្យ CPU បច្ចុប្បន្ន `LinuxTopo`, `LinuxClock` និង `mono_now_ns`។
- `src/eventfd.rs`៖ ការបង្កើត និងការ drain wake-up counter ដែល backend ទាំងពីរ Linux រួមប្រើ។
- `src/volume.rs`៖ volume block geometry និង case-folding probe រួមប្រើសម្រាប់ directory ក្រើនសម្គាល់ និង mount snapshot។
- `src/ktls.rs`៖ ថេរ TLS ក្នុងខឺណែល រចនាសម្ព័ន្ធខ្លឹមសោរកំណត់ត្រា `probe_kernel_tls`, `install_ktls_stream` និង `install_ktls_key` (លក្ខណៈសម្បត្តិ `ktls`)។
- `src/signal.rs`៖ `sigaction` handler wake-up descriptor រង់ចាំ slots process-level registry និង signal handles (feature `signal`)។
- `src/fs_bulk.rs`៖ `getdents64` ក្រើនសម្គាល់ជាច្រើន និង `statx` metadata (feature `fs`)។
- `src/proc.rs`៖ ការបង្កើត `fork`/`execve` គ្មាន race វិសោធិសញ្ញា whitelist និង signal ការបញ្ជាផ្តល់ (feature `proc`)។
- `src/shm.rs`៖ `memfd` ការសោ shared memory ការ allocate ការ import និង mapping (feature `shm`)។
- `src/watch.rs`៖ ការតាមដានថតឯកសារដោយ `inotify`、ការរង់ចាំការចាកចេញរបស់ដំណើរការដោយ `pidfd` និងរបាំងស្ទង់មតិឧបករណ៍ពិពណ៌នាដើម (លក្ខណៈពិសេស `watch`); `drive_dir_watch`、`wait_proc_exit` និង `wait_raw_fd` បង្រួមភាពខុសគ្នានៃលំហូររង់ចាំដែលនៅសល់តែមួយគត់រវាងផ្នែកខាងក្រោយ Linux ទាំងពីរ។
- `src/mount.rs`៖ ការថតស្នាប់ `/proc/self/mountinfo` ការរៀបចំ និងប្រៀបធៀបភាពខុសគ្នា ព្រមទាំងការស្តាប់ការដំឡើងតាម `LinuxMountWatch` (លក្ខណៈសម្បត្តិ `watch`)។

## ការប្រើ និង interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // ត្រឡាតែ logical cores ដែល kernel affinity mask អនុញ្ញាត បង្រួបង្រួម cpuset និង taskset ទន់ខ្ជាយ។
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // បិទ thread បច្ចុប្បន្ន ហើយក្រឡាឆ្អែតពិនិត្យ។
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // ម៉ោង monotonic នៅកម្រិត nanosecond ដើមដៃតែងដៃ អាតែប្រៀបធៀបទៅនឹងការអានពីម៉ោងដូចគ្នា។
  let _now = mono_now_ns();
  Ok(())
}
```

### Topology និងម៉ោង

`probe_cpu_li` ត្រឡា logical cores ដែលអនុញ្ញាត `LinuxTopo` និង `LinuxClock` អនុវត្ត `Topology` និង `Clock` តាមៗ។ `pin_current` បិទ thread `confine_current` កំណត់ thread ក្នុងក្រុម cores មួយ និងរក្សា scheduling flexibility `pin_verify` ក្រឡាឆ្អែតពិនិត្យ។

### កូរ TLS

`TlsCryptoInfo` និងខ្លឹមសោរកំណត់ត្រាទាំងទទួល និងផ្ញើត្រូវបានរៀបចំតាម `linux/tls.h`។ `probe_kernel_tls` រក្សាទុកលទ្ធផលរកឃើញមួយដង ហើយ `install_ktls_stream` ផ្ទៀងផ្ទាត់ខ្សែជាមុន រួច `install_ktls_key` ដំឡើងខ្លឹមសោរលើសូកេត។

### ការតាមដាន directory និង process

`LinuxDirWatch::open` បង្កើតការស្តាប់ `inotify` `drain_event_li` វិភាគព្រឹត្តិការណ៍តាម raw bytes; `open_pidfd` និង `reap_pidfd` រង់ចាំ child process ចាកចេញ ក្នុង kernel ចាស់ fallback ទៅ `waitpid`។ ពេល handle ដែលកំពុង poll shared descriptor ត្រូវបានបិទ នឹងទទួល wake-up និងបង្វាស closed status; ការ unregister kernel watch មកមុន callback wake-up ណា ការបើកឡើងវិញការស្តាប់ផ្លូវដដែលក្នុង callback នៅតែមានប្រសិទ្ធភាព។

### Shared Memory

`shm_create` ប្រើ `memfd_create` ដើម្បី allocate និងសោដោយ `F_SEAL_SHRINK` `shm_from_raw` ពិនិត្យវិសោធិសញ្ញា validity មុន takeover។
