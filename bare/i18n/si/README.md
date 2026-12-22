# hio_bare

hio හි බේර්-මෙටල් සහ unikernel පසුබිම්. එය මවුපුවරු-පෙළ කේතය මඟින් සපයන `BarePlatHook` එකක් භාවිතයෙන් මෙහෙයුම් පද්ධති කැඳවීම් ප්‍රතිස්ථාපනය කරයි: ඒකාකාර ක්ලොක්, `wfi` දිගු නින්ද සහ කෝර් අතර කඩඉම්, එමෙන්ම බ්ලොක් උපාංග සහ නෙට්වර්ක් කාඩ්පත් සඳහා සම්පූර්ණතා වළලු දෙකක්. වොලියුම් සංඛ්‍යානය, මවුන්ට් නිරීක්ෂණය, බෙදාගත් මතකය, කාර්ය වෙන්කිරීම, කොන්සෝල් සහ සංඥා වැනි ක්ෂේත්‍ර හැකියාවන් සවි කළ හැකි ක්ෂේත්‍ර හුක් මඟින් සම්බන්ධ කරනු ලබන අතර, සියලු උපාංග එකම අතුරුමුහුණතකට තද කිරීම අවශ්‍ය නොවේ.

Driver `core` සහ `alloc` වලට පමණක් dependency ඇති අතර, `target_os = "none"` මත සෘජුව compile වේ. Submission loop thread විසින් පාලනය වේ: runtime submission queue එකෙන් descriptor ලබා ගනී සහ device programming කරයි; device complete වන විට hook completion ring වෙත `BareDoneItem` පුරවයි; hook allocation-free, blocking-lock-free interrupt-side operations පමණක් කරයි. Domain hooks owning core මත synchronously execute වන අතර, board-level lock කෙටි කාලයක් සතුව තබා ගත හැක, නමුත් block හෝ sleep නොකළ යුතුය.

## මූලික ලක්ෂණ

- Submission rings දෙක සහ completion rings දෙක: block device සහ network requests වෙනස්ව queue වන අතර, board-level code queue වලින් descriptor ලබා ගනී, interrupt side slot key අනුව completion පුරවයි.
- On-demand slot table expansion: driver start වන විට slots reserve නොකරයි, initial write අනුව capacity page-wise `sq_cap` limit දක්වා වර්ධනය වන අතර, slot address සම්පූර්ණ descriptor lifecycle තුළ stable පවතී.
- Generation number anti-reuse: slot free වන විට generation increment වන අතර, task cancellation පසු late completion generation mismatch නිසා stale completion ලෙස count වන අතර, reused slot වලට hit නොවේ.
- ශුන්‍ය-හානි අවදි කිරීම: අවදි කිරීමේ කේතය සහ සම්පූර්ණතා ගණන `AtomicU64` එකකට තල්ලු කර, එක් CAS ක්‍රියාවකින් දැනුම්දීම භාරගෙන පරම්පරාව ඉදිරියට ගෙන යයි; නින්දට පෙර එම අර්ධචක්‍රීය කලාපය තුළම පරීක්ෂා කරන අතර, දිගු බලාසිටීම සඳහා `wfi` සහ කෝර් අතර කඩඉම් භාවිත කරයි.
- Orthogonal features: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` සෑම එකක්ම independent; default එක සියල්ල off, arbitrary combinations `aarch64-unknown-none` සහ `x86_64-unknown-none` වෙත compile කළ හැක.
- හිස්කරිය හැකි ක්ෂේත්‍ර ඝූක්: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` යන ඝූක් `BareDriver::set_*_hook` හරහා බඳවා ගැනේ; ඝූක් නොමැති විට අදාළ හැකියාව `Unsupported` යන ප්‍රතිඵලය දක්වන අතර, `cap()` ද එම හැකියාව අවිනිශ්චිත කරයි.
- Handle ownership verification: mount watch සහ signal watch handles owner identifier දරන අතර, වෙනත් driver වෙත hand-off කළ විට `InvalidInput` ට්‍රිකර් වන අතර, අදාළ නොවන slots වලට misoperation නොවේ.
- ප්‍රමිති පුස්තකාලය යිෆිහන්ඩන්ට්සය: ධාවක අභ්‍යන්තර දෝෂ සඳහා අතකින් ලියූ `Display` ක්‍රියාකාරීත්වයක් සකසා `hio_trait::IoError` වෙත පරිවර්තනය කරයි, උපාංගයේ මුල් ප්‍රතිඵල කේතයන් රැකගනිමින්; ක්ෂේත්‍ර හුක්ස් සෘජුව `IoResult` වේ; පොදු මුහුණත අභ්‍යන්තර දෝෂ enum වි නිරූපණය නොකරයි.

## ලක්ෂණ පාලනය

| ලක්ෂණ නාමය   | සහ-ක්‍රියාත්මක වීම     | නව හැකියාවන් |
| -------- | ------------ | ------------------------------------------------------------------------ |
| අභාවේන්‍යය   | නැත           | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool` |
| `fs`     | `hio_slab`   | `FsDriver`、`BareFile`、`FsBulkDirDriver` සහ `BareBlkVolumeHook` |
| `watch`  | `hio_slab`   | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm`    | නැත           | `ShmDriver`、`BareShmRegion`、`BareShmHook` සහ සමතලීකරණ නියත |
| `proc`   | නැත           | `ProcSpawnDriver`、`BareProcHook` |
| `tty`    | `hio_slab`   | `TtyDriver`、`BareRawGuard`、`BareTtyEvent` |
| `signal` | `hio_slab`   | `SignalDriver`、`BareSignal`、`BareSignalHook` |

`hio_slab` යනු නැවත ලබා ගත හැකි ස්ලොට් වගු අවශ්‍ය කැපපත් කූණු සඳහා පමණක් හඳුන්වා දේ; `shm` සහ `proc` පූර්ණයෙන්ම භෞමික හූක් මගින් සැකසේ, එම අවශ්‍යතාව ලබා නොගනී.

## File layout

| File                     | Content                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Module exports සහ public interfaces.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` සහ portable `BareNullHook`.           |
| `src/driver/`            | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`, විස්තෘතා ලිඳ සහ අවශ්‍යතාව අනුව වර්ධනය වන ස්ලොට් වගු. |
| `src/future.rs`          | Completion wait operations: state, fixed-length results, read buffer සහ write buffer.                 |
| `src/error.rs`           | Internal error classification සහ completion status decoding.                                         |
| `src/event_queue.rs`     | Mount, directory සහ console සඳහා common event queue.                                   |
| `src/op.rs`              | Descriptor opcodes, option bits සහ completion flag bits.                                   |
| `src/fs.rs`              | `FsDriver` implementation සහ `BareFile`.                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` implementation: batch directory සහ volume info.                           |
| `src/net.rs`             | `NetDriver` implementation, `BareSock`, `BareUnboundSock` සහ `BareBufPool`.    |
| `src/watch.rs`           | `WatchDriver` implementation, `BareDirWatch` සහ directory event queue.                  |
| `src/mount.rs`           | `MountWatchDriver` implementation, `BareMountWatch` සහ hot-plug event queue.         |
| `src/shm.rs`             | `ShmDriver` implementation සහ `BareShmRegion`.                                 |
| `src/proc.rs`            | `ProcSpawnDriver` implementation සහ exit status query.                               |
| `src/tty.rs`             | `TtyDriver` implementation, `BareRawGuard` සහ console event queue.                  |
| `src/signal.rs`          | `SignalDriver` implementation, `BareSignal` සහ interrupt bitmap delivery.                   |
| `tests/bare_sim.rs`      | Deterministic simulation: completion injection, inter-core interrupts, timeout සහ cancellation.                         |
| `tests/bare_ext_sim.rs`  | Domain hook simulation: volume enumeration, mount, shared page, task, console සහ signal.             |

## භාවිතය සහ අතුරුමුහුණත

Board-level code initial hook implement කර, driver loop thread වෙත hand-off කරයි:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// පුවරු මට්ටමේ කොක්ක ඇටසැකිල්ල: සෑම ක්‍රමයක්ම අදාළ දෘඪාංගය කියවයි හෝ මෙහෙයවයි.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // පුවරු මට්ටමේ ටයිමරය කියවන්න
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // අවදි කිරීමේ කේතය නැවත තහවුරු කර, පසුව wfi හෝ hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // අන්තර්-මූලික බාධාව අවුලුවන්න
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // බලාපොරොත්තුවෙන් පවතින කොටස් සම්පූර්ණ කිරීම් out_li වෙත ගෙනයන්න
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // බලාපොරොත්තුවෙන් පවතින ජාල සම්පූර්ණ කිරීම් out_li වෙත ගෙනයන්න
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // ලූප් තන්තුව පළමුව තාවකාලික විස්තරක බැහැර කරයි, ඒවා භාවිතයෙන් උපාංගය වැඩසටහන්ගත කරයි, පසුව සම්පූර්ණ වීමක් හෝ හරස්-මූලික අවදි කිරීමක් සඳහා රැඳී සිටියි.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // item_li[..n] භාවිතයෙන් කොටස් උපාංගය වැඩසටහන්ගත කරන්න.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` `Arc<dyn BarePlatHook>` ට්‍රිකර් කරන අතර, board-level code hook එකම handle interrupt injection සඳහා preserve කරන අතර, loop thread `Rc<BareDriver>` දිගටම holds.

### Driver

- `new` / `new_on`: `DriverCfg` අනුව driver සහ wakeup handle create කරයි, logical processor default zero.
- `with_shared_hook`: shared hook මඟින් driver create කරයි, board-level side interrupt entry preserve කිරීමට පහසුවයි.
- `now_ns`: board-level monotonic clock කියවයි, `Clock` ද සපුරයි.
- `flush_submit`: staged descriptors available submission queue වෙත move කරයි; `submit_all` false විට each time maximum 32 items move කරයි.
- `drain_blk_submit_li` / `drain_net_submit_li`: device category අනුව descriptor ලබා ගනී, written count ට්‍රිකර් කරයි.
- `submit_wait`: පළමුව ඉදිරිපත් කර, ඉන්පසු සම්පූර්ණතා වළලු දෙකම හිස් කරයි; සම්පූර්ණතා නොමැති විට කාලසීමාව අනුව `wfi` වෙත පිවිසේ, කෝර් අතර කඩඉමකින් අවදි වුවහොත් ශුන්‍ය ආපසු ලබා දෙයි.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: ගමන් හි ඉන ස්ලොට්, පරණ සම්පූර්ණතා, අතුරුදහන් වූ පසු සම්පූර්ණතාව මගින් ව්‍යාජිත වන අනිකුදු, තාවකාලික විස්තෘතා සහ ලබා ගැනීමට නොමැති විස්තෘතා ගණන.
- `local_wake`: current loop වෙත pointer `BareWake` ට්‍රිකර් කරයි.
- `BareQueue` බ්ලොක් උපාංග හා ජාල පිමි කූණු වෙනම තේරුම් ගනී; `slot_leak_cnt` ධාවක විනාශය වූ විට තවමත් ආපසු නොලැබුණු ස්ලොට් වාරික වාර්තා කරයි, මාට්ටු-පිටත් කරනීමේ පරීක්ෂණවලට හෙලා වරද පරීක්ෂා කිරීමට.

### වේදිකාව සහ ස්ථල විද්‍යාව

- `BarePlatform<H>` `Platform` implement කරයි: `probe_topo` single-core `BareTopo` ට්‍රිකර් කරයි, `new_driver` `H::default()` මඟින් hook construct කරයි; runtime parameters අවශ්‍ය boards සඳහා සෘජුව `BareDriver::new_on` භාවිතා කරයි.
- `BareTopo::new` (සහ `Default`) එක-න්‍යෂ්ටි සමා-සංරචනා දක්ෂතා භූමිකා රූපයක් නිර්මාණය කරයි, `with_cpu_li` මාට්ටුවට අතර්ගත වී ඇති සැකසුම් වගුව හැප්පයි; `pin_current` වර්තමාන න්‍යෂ්ටිය පෙල ගැන්වේ, `pin_verify` පෙල පරීක්ෂා කරයි.
- `BareWake` මඟින් `RemoteWake` ක්‍රියාත්මක කරයි: `wake` අවදි කිරීමේ කේතය වැඩි කර කෝර් අතර කඩඉමක් ඇති කරයි; `wake_from_core` මූලාරම්භ කෝර් එකම හිමිකරු කෝර් වන විට සැකසිය යුතු සංඥාව පමණක් සක්‍රිය කර, කඩඉමක් ඇති නොකරයි.

### Filesystem

`fs` enable කර විට `FsDriver` implement කරයි, handle type `BareFile`, `Cap::direct_io` true.

- Open, read, write, sync, truncate, preallocate, access hint සහ close සියල්ල block submission queue හරහා යයි, buffers සහ paths completion පෙර task විසින් holds.
- `file_stat` සහ `fs_stat` device write-back `FileStat` slot result buffer මෙන් copy කරයි; result buffer fixed 128 bytes.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` සහ `fs_sync_dir` status පමණක් backfill කරයි.
- `fs_read_dir` `Unsupported` ට්‍රිකර් කරයි: directory records variable-length filename දරන අතර, fixed-length descriptor ABI නිවැරදිව express නොකළ හැක, board own record format අවශ්‍යයි.

### Network

`net` enable කර විට `NetDriver` implement කරයි.

- `sock_open` socket number pair allocate කර network submission queue වෙත control descriptor post කරයි, option bits `op` module මඟින් බලන්න; `sock_adopt` unbound handle loop-owned `BareSock` වෙත convert කරයි.
- `buf_pool_new` `BareBufPool` ට්‍රිකර් කරන අතර, chunk count සහ per-chunk bytes record කරයි; chunk count හෝ per-chunk bytes zero විට reject කරයි. `ManagedBuf` `Vec<u8>`.
- `sock_close` network completion ring හරහා යයි, completion අනුප්‍රාප්ත handle ට්‍රිකර් කරයි.

### Watching

`watch` enable කර විට `WatchDriver` implement කරයි.

- `dir_watch_open` path සහ filter bits store කරයි, empty filter reject කරයි; board loop thread මඟින් directory changes ලබා ගත් පසු `inject_dir_event` call කරයි, driver events latch කර corresponding task wakeup කරයි.
- Watch handle drop විට own events සහ waiters clear කරයි, explicit `dir_watch_close` නොකළත් residue නොවේ.
- `dir_watch_next` එක වාරයකදී අදාළ නිරීක්ෂණයේ සියලු සිදුවීම් ගෙන යයි; එකම නිරීක්ෂණය කිහිප රැකීම් වාඩිකරන රැපුම් වලටම එකවර රැඳිය හැක, එක් එක් රැපුම ස්වායත්තව ලියාපදිංචි වන අතර, අවලංගු කිරීම තම ආයතනය පමණක් ඉවත් කර සිදුවීම් ඉතිරි නොවේ.
- `dir_watch_close` idempotent, close අනුප්‍රාප්ත events discard වේ, subsequent waits `Closed` ට්‍රිකර් කරයි.
- `proc_wait_exit` සහ `raw_fd_wait` නෙට්වර්ක් සම්පූර්ණතා වළල් භාවිත කර, පිළිවෙළින් පිටවීමේ තත්ත්වය සහ සූදානම් සංඥා විකේතනය කරයි; මූලික විස්තරකය නිරීක්ෂණ හැන්ඩ්ල් එක `BareRawHandle` වේ. උප-ක්‍රියාවලියක් පිටවන විට මවුපුවරුව නෙට්වර්ක් වළල් වෙත `PROC_WAIT` සම්පූර්ණතාවක් යවන අතර, සමකාලීන පරීක්ෂා කිරීමේ ශාඛාවක් නොමැත.

### Domain hooks

භෞමික හූක් ඔක්කොම `&'static dyn` ස්වරූපයෙන් ධාවක තුළ ගබඩා කරයි, `set_*_hook` මගින් ඇලවේ. ඇලවූ නොමැති හූක් අදාළ ඉල්ලීම්වලට `Unsupported` ආපසු යවවයි, `IoDriver::cap()` අදාළ බිට් ඉවත් කරයි; `CAP` නියත තවමත් සංග්‍රහණ-කාලීය ලක්ෂණ පරාවේශනය කරයි. `BareNullHook` යනු ප්‍රතිකාර්මික හූක්වල සම්පූර්ණ නිවැර්තන අදාරණයකි, පරීක්ෂණ සහ තවමත් ඛණ්ඩ සම්බන්ධ නොකළ මාට්ටු-පිටත් කරනීමට.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` සහ `volume_info` `FsBulkDirDriver` support කරයි; `mount_list` mount watch initial snapshot supply කරයි. Directory records board-level read-only volume layer මඟින් direct produce වන අතර, block descriptors හරහා නොයයි.
- `MountWatchDriver` (`watch`): `mount_watch_open` පළමු වරට විවෘත කිරීමේදී හුක් මගින් ස්නැප්‌ෂොට් එකක් බෝ කරයි; බෝඩ් එක `inject_mount_event` මගින් හොට්-ප්ලග් වාර්තා කරයි, ධාවකය ස්නැප්‌ෂොට් යාවත්කාලීන කර සියලු රැකීම් වාඩිකරන රැපුම් අවදි කරයි, එකම නිරීක්ෂණය කිහිප සමාන්තර රැපුම් සපෝර්ට් කරයි. එක නිරීක්ෂණයකට අක්කුමුල 8 ට වඩා තිබේ නම් එක `Overflow` ලෙස සම්පීඩනය වේ, අමර්ශකය `mount_list` නැවත කියවිය යුතුය. හැන්ඩ්ල් එක අයිතිකරු හඳුනුම් සලකුණ රැගෙන යයි, අනිකාම ධාවකයකට පාරිභාදිකා කරන විට `InvalidInput` වාර්තා කරයි.
- `BareShmHook` (`shm`): `shm_alloc` වෙන් කළ භෞතික පිටි පෝල හාමින් අර්ධ-සම්බන්ධන මූලික ලක්ෂ්‍යය සහ භෞතික හැසිරවුම ආපසු යවයි; ධාවක සමතලීකරණය සහ දිග පරීක්ෂා කරයි, `BareShmRegion` විනාශ වන විට `shm_free` ඔස්සේ භාගය ආපසු ලබා දේ. අභාවේන්‍ය සමතලීකරණය 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` 16 KiB (`BARE_SHM_ALIGN_MAX`) දක්වා සහාය දෙයි; `shm_from_raw` `shm_adopt` ඔස්සේ පරිවහිත ප්‍රදේශය ගෙන ආයි, අභාවේන්‍යයෙන් `Unsupported` ආපසු යවයි.
- `BareProcHook` (`proc`): `spawn` මඟින් pid සහ ප්‍රමිත ප්‍රවාහ පයිප්ලයින් හැන්ඩ්ල් ආපසු ලබා දෙයි; `signal` මඟින් `ProcSignal` එකක් යවයි; උප-ක්‍රියාවලියක් පිටවන විට මවුපුවරුව නෙට්වර්ක් වළල් වෙත `PROC_WAIT` සම්පූර්ණතාවක් යවන අතර, `proc_wait_exit` මඟින් `ProcExitStatus` විකේතනය කරයි.
- `BareConsoleHook` (`tty`): `info` `TtyInfo` ආපසු ලබා දෙයි, `set_raw` මාරු කිරීමට පෙර මුල්ම තත්ත්වය ආපසු ලබා දෙයි; `BareRawGuard` නිර්මාපකයේදී එම තත්ත්වය නිපුණව යළි පිහිටුවයි, ආරක්ෂිතව නිගර්ධනය කළ හැක. බෝඩ් එක `inject_tty_event` මගින් කීබෝර්ඩ් තට්ටු, අවලංගු තට්ටුව හෝ වින්ඩෝ ප්‍රමාණය වෙනස් වීම් වාර්තා කරයි, `tty_next_event` සියලු රැකීම් වාඩිකරන රැපුම් අවදි කරයි, එකම පාලක පුවරුවට කිහිප සමාන්තර රැපුම් සපෝර්ට් කරයි; එක සිදුවීමේ උපරිම සීමාව `BARE_TTY_EVENT_MAX` වන අතර, සිදුවීම් වර්ග `BareTtyEvent` / `BareTtyEventKind` වේ.
- `BareSignalHook` (`signal`): කඩඉම් පරිපාලකය පරමාණුක බිටු සටහනක් පමණක් සක්‍රිය කරයි; `take_pending` චක්‍රීය කෝර් මතින් එය හිස් කරයි; ධාවකය සෑම සංඥාවක්ම එය ඉල්ලා සිටින නිරීක්ෂකය වෙත ස්ථිර කර කාර්යය අවදි කරයි; පුනරාවර්තිත සංඥා ඒකාබද්ධ වේ. `inject_signal` චක්‍රීය ත්‍රෙඩ් එකකට සෘජුවම සංඥා යැවීමට සපයයි. නිරීක්ෂණ හැන්ඩ්ල් එකද හිමිකරු බව පරීක්ෂා කරයි; බාහිර හැන්ඩ්ල් එකක් `InvalidInput` ආපසු ලබා දෙයි.

## Descriptor ABI

`BareSubmitItem` යනු `#[repr(C)]` 12 ක්ෂේත්‍ර විස්තරකයකි（`_pad` පැහැදිලි පිරවුම් ක්ෂේත්‍රය ඇතුළත්ව）, `slot_key` ශුන්‍ය වීමෙන් අදහස් වන්නේ පාලනය පමණක් සිදු කරන බවත් සම්පූර්ණ කිරීම් නැවත ලබා නොගන්නා බවත්ය. `op` මොඩියුලය ස්ථායී මෙහෙයුම් කේත ලබා දෙයි:

- File operations 1 සිට 16, network operations 32 සහ 33, watch operations 48 සහ 49.
- `flag` open options, sync level, access hint හෝ ready direction hold කරයි; `handle` file, socket, watch හෝ process handle; `off` සහ `arg0`, `arg1` offsets සහ additional scalars hold කරයි; `addr` සහ `len` input describe කරයි, `out_addr` සහ `out_len` fixed-length output describe කරයි.

`BareDoneItem` `#[repr(C)]` 16-byte record: `slot_key` slot ට්‍රිකර් කරයි, `res` byte count, handle හෝ negative status, `flag` ready හෝ exit flag. Negative status `IoError` වෙත map වේ, original code preserve වේ.
