# hio_linux_sys

hio runtime එකේ Linux විෂේෂී පද්ධති මූලික ඉලක්කුව, `io_uring` completion-based backend සහ `epoll` readiness-based backend දෙකෙන් එකට භාවිතා වේ: topology probing, monotonic clock, kernel TLS, directory bulk scanning, process spawning, නිර්නාමක shared memory, signal engine, සහ `inotify` සහ `pidfd` මත පදනම් වූ ගොනු සහ process monitoring.

Linux backend දෙකේ completion mechanism වෙනස් වුවත්, පහත පද්ධති ඇදුම් (system calls) ඉතා සමාන වේ. මෙම මූලික සංකල්ප එක තැනකට ඒකාග්‍රණය කරයි; backend සිටින්නේ event loop සහ contract binding පමණි; kernel වෙනස්කම් `cfg` සහ feature gate වලින් ප්‍රකාශ වේ.

## මූලික ලක්ෂණ

- Topology එක වරමින් කියවීම: `probe_cpu_li` kernel වාර්තා කරන affinity mask සහ sysfs attribute පමණක් කියවයි; container cpuset සහ `taskset` සීමා ස්වභාවිකව යෙදේ; big/little core, NUMA node සහ SMT සම-කර් සමූහ එකට විච්චේදනය කරයි; `LinuxTopo` සහ `LinuxClock` ක්‍රමවත් `Topology` සහ `Clock` implement කරයි.
- Core pinning සහ clock වෙන් කිරීම: `pin_current` affinity mask සහ memory policy සකසයි; `confine_current` thread එක CPU කණ්ඩායම් එකකට සීමා කර scheduling elasticity පවත්වා ගනී; `pin_verify` වර්තමාන thread එක target CPU එකට පමණක් බැඳී තිබේද යන්න පුනරීක්ෂා කරයි; `mono_now_ns` `CLOCK_MONOTONIC` නැනෝතත්පර කියවයි.
- කර්නල් TLS එක කර්නල් ABI එකට සෘජුවම සමානුරූපණය කරයි: `TlsCryptoInfo` සහ වාර්තා යතුරු ව්‍යුහ තුන `linux/tls.h` අනුව බයිට-පෙළට සකස් කර ඇත. ඒවායේ ප්‍රමාණය, පෙළගැස්වීම සහ ඉස්ථානාන්තර සංකලන කාලීන ප්‍රකාශ මඟින් පරීක්ෂා කරනු ලැබේ. විනාශක ක්‍රියාවලියේදී යතුරු බයිට් `volatile` ලෙස ලිවීමෙන් ශුන්‍ය කෙරේ. `probe_kernel_tls` එක් වරක් සිදු කරන අනාවරණ ප්‍රතිඵල ප්‍රක්‍රියාව තුළ කැෂ් කරයි; `install_ktls_stream` ප්‍රවාහ-වර්ගයේ නොවන හැන්ඩ්ල් ප්‍රතික්ෂේප කිරීමෙන් පසු `install_ktls_key` වෙත භාර දෙයි. සාර්ථක වූ පසු `TLS_TX_ZEROCOPY` (කර්නල් `TLS_TX_ZEROCOPY_RO`, 5.19+) සහ `TLS_RX_EXPECT_NO_PAD` (6.0+) ක්‍රියාත්මක කිරීමට හැකි තරම් උත්සාහ කරයි; පැරණි කර්නල්වලදී මෙය ප්‍රතික්ෂේප වුවත් ස්ථාපනයට බාධා නොවේ.
- Process-level signal engine: `sigaction` handler lock-free generation counter එක දැකරණය කර, ලියාපදිංචි wakeup descriptor එකට ලියයි; `LinuxSignalState` generation අනුව delivery pending bit එකට latch කරයි; `0 -> 1` installation සහ `1 -> 0` restoration process-level disposition එකක් බෙදා ගනී.
- එක් වාරයක පුරෝගාමී ස්කෑන් කිරීම: `read_dir_bulk` එකක් directory විස්තරකයක් මත `getdents64` පුනරාවර්තනය කරයි. සෑම ඇතුළත් කිරීමක් සඳහාම එම විස්තරකයෙන්ම `statx` භාවිතයෙන් අතිරේක දත්ත පුරවන අතර, පැරණි කර්නල්වලදී `fstatat` වෙත පසුබසියි. කණ්ඩායම් බෆර් තන්තු-විශේෂී ලෙස ප්‍රතිභාවිත කරන අතර, පළමු වරට වෙන් කර ශුන්‍ය කළ පසු පමණක් භාවිත කෙරේ. `volume_info` සඳහා `statfs` සහ `FS_IOC_GETFLAGS` භාවිතයෙන් ඉඩ ප්‍රමාණය සහ අක්ෂර-විශාල/පුංචි සංයුක්තතාවය තීරණය කරයි.
- Race-free process spawning: path lookup, environment merging, argument encoding, inherited descriptor validation සහ standard stream wiring `fork` පෙර සම්පූර්ණ වේ; child process async-signal-safe system calls පමණක් භාවිතා කරයි; `execve` අසාර්භූල වූ විට close-on-exec error pipe එකෙන් වපරුම වන අතර child process reap කරයි.
- Sealed anonymous shared memory: `shm_create` `memfd_create` මගින් allocate කර `F_SEAL_SHRINK` මගින් seal කරයි; `/dev/shm` naming conflict සහ crash residue වලින් තොරව; `shm_from_raw` ownership ගෙන යන පෙර descriptor validity probe කරයි.
- එක් විස්තරකයක් සවන්කිරීම: `LinuxDirWatch` විසින් අවහිර නොවන `inotify` විස්තරකයක් සහ කර්නල් watch හඳුනාගැනීමක් පමණක් තබාගනී; සිදුවීම් නම් මුල් බයිට් අනුව විශ්ලේෂණය කෙරේ; `open_pidfd` සහ `reap_pidfd` මඟින් `pidfd` භාවිතයෙන් උප ක්‍රියාවලි අවසන් වීම බලා සිටින අතර, පැරණි කර්නල් සඳහා `waitpid` වෙත පසුබසී. එකම හැන්ඩ්ලයක් යටතේ ඇති බලා සිටීම් කිහිපයක් ස්වයං වෙන්වෙන්ව ලියාපදිංචි වන අතර, අවලංගු කිරීමකදී වර්තමාන ලියාපදිංචිය පමණක් අවලංගු වේ; පුළුල් පරීක්ෂණයේ නායකත්ව හුවමාරුව අවසන් නොවී තිබියදී, ලියාපදිංචි ටෝකනය අනුව වගකීම ඊළඟ ජීවමාන බලා සිටින්නා වෙත භාර දේ.

## Feature Gates

| Feature නාම    | ඒකාභිබහව සක්‍රිය      | නව ලක්ෂණ                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| ඩිෆෝල්ට් හිස් විශේෂාංග | නැත              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) සහ `topo` මොඩියුලය (ටොපොලොජි, කෝර්-බන්ධනය, `parse_cpu_list`, ඒකාකාර ක්ලොක්) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | නැත               | `ktls` මොඩියුලය: `SOL_TLS`, `TCP_ULP`, `TLS_*` නියත, වාර්තා යතුරු ව්‍යුහ, `probe_kernel_tls`, `install_ktls_stream` සහ `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` සහ නැවත export කරන ලද `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Linux නොවන ඉලක්ක සඳහා කිසිදු මොඩියුලයක් සංකලනය නොකෙරේ. කෙසේ වෙතත් crate එක සාමාන්‍යයෙන් ගොඩනඟාගත හැකි බැවින්, මුළු workspace එකම slice-වලින් පරීක්ෂා කිරීම පහසු වේ.

## ගොනු ආකෘතිය

- `src/lib.rs`: module organization සහ feature gates.
- `src/topo.rs`: සමීපතා මාස්ක්, sysfs විශාල/පුංචි කෝර් සහ NUMA විශ්ලේෂණය, කෝර්-බන්ධනය, එක් වාරයකින් ශුන්‍ය වෙන්කිරීමක් සිදු නොකරන `parse_cpu_list`, වත්මන් CPU, `LinuxTopo`, `LinuxClock` සහ `mono_now_ns`.
- `src/eventfd.rs`: Linux backend දෙකට සාමාන්‍යයෙන් භාවිතා වන wakeup counter creation සහ drain.
- `src/volume.rs`: volume block geometry සහ case-folding probe; bulk directory scanning සහ mount snapshot වලට සමපාතව.
- `src/ktls.rs`: කර්නල් TLS නියත, වාර්තා යතුරු ව්‍යුහ, `probe_kernel_tls`, `install_ktls_stream` සහ `install_ktls_key` (`ktls` විශේෂාංගය).
- `src/signal.rs`: `sigaction` handler, wakeup descriptor slots, process-level registry සහ signal handles (`signal` feature).
- `src/fs_bulk.rs`: `getdents64` bulk scanning සහ `statx` metadata (`fs` feature).
- `src/proc.rs`: race-free `fork`/`execve` spawning, descriptor allowlist සහ signal delivery (`proc` feature).
- `src/shm.rs`: `memfd` sealed shared memory allocation, import සහ mapping (`shm` feature).
- `src/watch.rs`: `inotify` ඩිරෙක්ටරි නිරීක්ෂණය, `pidfd` ක්රියාවලි අවසන් වීම රැඳී සිටීම සහ අමු විස්තරකාරක විමසුම් ආවරණය (`watch` විශේෂාංගය); `drive_dir_watch`, `wait_proc_exit` සහ `wait_raw_fd` මගින් Linux පසුතල දෙක අතර ඉතිරිව ඇති රැඳී සිටීමේ ක්රියාවලි වෙනස්කම් ඒකාබද්ධ කරයි.
- `src/mount.rs`: `/proc/self/mountinfo` ස්නැප්ෂොට්, පෙළගැස්වූ වෙනස්කම් සහ `LinuxMountWatch` මවුන්ට් නිරීක්ෂණය (`watch` විශේෂාංගය).

## භාවිතය සහ interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // kernel affinity mask ඉඩ දෙන logical core පමණක් ආපසු ලබා දේ; container cpuset සහ taskset ස්වභාවිකව යෙදේ.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // වර්තමාන thread එක core එකකට pin කර, read-back verify කරයි.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // monotonic nanosecond clock; origin කිසි දිශාවකටත් පටහැරි; එකම clock එකේ පූර්ව-පරිච්ඡේදීයන් සමඟ පමණක් සංසන්දනය කළ හැක.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topology සහ Clock

`probe_cpu_li` ඉඩ දෙන logical core ආපසු ලබා දේ; `LinuxTopo` සහ `LinuxClock` ක්‍රමවත් `Topology` සහ `Clock` implement කරයි. `pin_current` thread එක pin කරයි, `confine_current` thread එක core කණ්ඩායම් එකකට සීමා කර scheduling elasticity පවත්වා ගනී, `pin_verify` read-back verify කරයි.

### Kernel TLS

`TlsCryptoInfo` සහ ප්‍රථි/ග්‍රහණ වාර්තා යතුරු `linux/tls.h` අනුව සකස් කර ඇත. `probe_kernel_tls` එක් වරක් සිදු කරන අනාවරණ ප්‍රතිඵල කැෂ් කරන අතර, `install_ktls_stream` පළමුව ප්‍රවාහ-වර්ගයේ හැන්ඩ්ල් එක පරීක්ෂා කරයි. ඉන්පසු `install_ktls_key` මඟින් socket එක මත යතුර ස්ථාපනය කරයි.

### Directory සහ Process Monitoring

`LinuxDirWatch::open` මඟින් `inotify` සවන්කිරීමක් නිර්මාණය කරන අතර, `drain_event_li` මඟින් සිදුවීම් මුල් බයිට් අනුව විශ්ලේෂණය කරයි; `open_pidfd` සහ `reap_pidfd` මඟින් උප ක්‍රියාවලි අවසන් වීම බලා සිටින අතර, පැරණි කර්නල් සඳහා `waitpid` වෙත පසුබසී. බෙදාගත් විස්තරකයක් පුළුල් පරීක්ෂණය කරමින් සිටින හැන්ඩ්ලයක් වසා දැමූ විට, එයට අවදි කිරීමක් ලැබී වසා දැමීමේ තත්ත්වය ආපසු ලැබේ; කර්නල් සවන්කිරීම අවලංගු කිරීම කිසිදු අවදි කිරීමේ කැල්බැක් වීමකට පෙර ස

### Shared Memory

`shm_create` `memfd_create` මගින් allocate කර `F_SEAL_SHRINK` මගින් seal කරයි; `shm_from_raw` descriptor ownership ගෙන යන පෙර validity verify කරයි.
