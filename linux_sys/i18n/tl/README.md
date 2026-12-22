# hio_linux_sys

Pundasyon ng mga Linux-specific na system primitive para sa hio runtime, na ginagamit nang sabay ng `io_uring` completion-based backend at `epoll` readiness-based backend: topology detection, monotonic clock, kernel TLS, bulk directory scanning, process spawning, anonymous shared memory, signal engine, at file at process watching na batay sa `inotify` at `pidfd`.

Magkaiba ang completion mechanism ng dalawang Linux backend, ngunit halos pare-pareho ang nasa baba na system calls. Pinalagay sa isang lugar ang mga primitive na ito; ang backend ay nananatili lamang ng event loop at contract binding, habang ang pagkakaiba ng kernel ay ipinapahiwatig sa pamamagitan ng `cfg` at feature gating.

## Pangunahing Katangian

- Isang beses ang pagbasa ng topology: ang `probe_cpu_li` ay bumabasa lamang ng affinity mask na inuulat ng kernel at mga sysfs attributes; ang container cpuset at `taskset` restrictions ay naka-efekto nang malinaw; ang big at maliit na core, NUMA nodes, at SMT same-core group ay isinasama sa pag-parse; ang `LinuxTopo` at `LinuxClock` ay direktang nag-i-implement sa `Topology` at `Clock`.
- Hiwalay ang core binding at clock: ang `pin_current` ay nagse-set ng affinity mask at memory policy; ang `confine_current` ay naglilimita ng thread sa isang grupo ng CPU habang pinapanatili ang scheduling flexibility; ang `pin_verify` ay nagsisimulate kung ang kasalukuyang thread ay nakabind sa target CPU lamang; ang `mono_now_ns` ay bumabasa ng `CLOCK_MONOTONIC` sa nanosecond.
- Direktang pagmamapa ng kernel TLS sa kernel ABI: ang `TlsCryptoInfo` at tatlong istruktura ng record key ay naka-layout byte-by-byte ayon sa `linux/tls.h`; ang laki, alignment, at offset ay sinusuri ng mga compile-time assertion, at ang mga key byte ay nililinis gamit ang volatile write sa pag-destruct. Isang beses lang ini-cache ng `probe_kernel_tls` ang resulta ng pag-detect sa loob ng proseso; tinatanggihan ng `install_ktls_stream` ang mga non-streaming handle bago ipasa sa `install_ktls_key`. Kung matagumpay, sinusubukan nitong i-enable ang `TLS_TX_ZEROCOPY` (`TLS_TX_ZEROCOPY_RO` sa kernel, 5.19+) at `TLS_RX_EXPECT_NO_PAD` (6.0+). Hindi naaapektuhan ng pagtanggi sa mga lumang kernel ang pag-install.
- Process-level na signal engine: ang `sigaction` handler ay nag-a-increment lamang ng lock-free generation counter at nagsusulat sa naka-register na wakeup descriptor; ang `LinuxSignalState` ay naka-latch sa pending bit ayon sa generation; ang `0 -> 1` na installation at `1 -> 0` na restoration ay nakikialaman ng iisang process-level na disposition.
- Isang pasada lang sa pag-scan ng directory: paulit-ulit na tinatawag ng `read_dir_bulk` ang `getdents64` sa isang directory descriptor, at para sa bawat entry, kinukumpleto ang metadata gamit ang `statx` sa parehong descriptor; sa mga lumang kernel, lumilipat ito sa `fstatat`. Ang batch buffer ay muling ginagamit sa paraang thread-local at inilalaan at nililinis lang sa unang pagkakataon. Tinutukoy ng `volume_info` ang espasyo at case folding gamit ang `statfs` at `FS_IOC_GETFLAGS`.
- Hindi may race condition na process spawning: ang path search, environment merge, parameter encoding, inherited descriptor validation, at standard stream wiring ay natapos bago ang `fork`; ang child process ay gumagamit lamang ng async-signal-safe system calls; ang pagkakabigo ng `execve` ay ipinapaabot sa pamamagitan ng close-on-exec error pipe at naaasikaso ang child process.
- Sealed anonymous shared memory: ang `shm_create` ay gumagamit ng `memfd_create` para sa allocation at naka-seal gamit ang `F_SEAL_SHRINK`, upang maiwasan ang naming conflict sa `/dev/shm` at crash residue; ang `shm_from_raw` ay nagpapaatupag bago ang pagkuha ng ownership kung valid ang descriptor.
- Isang-descriptor monitoring: Ang `LinuxDirWatch` ay nagtatago lamang ng isang non-blocking na `inotify` descriptor at isang kernel watch identifier; ang mga pangalan ng event ay inaabala gamit ang raw bytes; ginagamit ng `open_pidfd` at `reap_pidfd` ang `pidfd` upang hintayin ang pag-exit ng child process, sa mas lumang kernel ay bumabalik sa `waitpid`. Ang bawat paghihintay sa iisang handle ay nakarehistro nang magkahiwalay; ang pagkansela ay tumatanggal lamang ng kasalukuyang rehistro; kung hindi pa tapos ang paglilipat ng pamumuno sa polling, ipinapasa sa susunod na buhay na naghihintay ayon sa nakarehistrong token.

## Feature Gating

| Pangalan ng feature | Kasama pangbukas | Bagong kakayahan                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Default na walang feature | Wala              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) at `topo` module (topology, core binding, `parse_cpu_list`, monotonic clock) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Wala               | `ktls` module: `SOL_TLS`, `TCP_ULP`, `TLS_*` constants, mga istruktura ng record key, `probe_kernel_tls`, `install_ktls_stream`, at `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState`, at ang muling inilabas na `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Para sa mga target na hindi Linux, walang anumang module ang kino-compile; mananatiling maayos pa ring mabuo ang crate, na nagpapadali sa pag-slice at pagsuri sa buong workspace.

## Layout ng mga File

- `src/lib.rs`: module organization at feature gating.
- `src/topo.rs`: affinity mask, pag-parse ng sysfs para sa malalaki at maliliit na core at NUMA, core binding, isang pasada lang at zero-allocation na `parse_cpu_list`, kasalukuyang CPU, `LinuxTopo`, `LinuxClock`, at `mono_now_ns`.
- `src/eventfd.rs`: shared wakeup counter creation at draining para sa dalawang Linux backend.
- `src/volume.rs`: volume block geometry at case-folding detection, ginagamit sa bulk directory scanning at mount snapshot.
- `src/ktls.rs`: mga kernel TLS constant, mga istruktura ng record key, `probe_kernel_tls`, `install_ktls_stream`, at `install_ktls_key` (feature na `ktls`).
- `src/signal.rs`: `sigaction` handler, wakeup descriptor slots, process-level registry at signal handles (`signal` feature).
- `src/fs_bulk.rs`: `getdents64` bulk scanning at `statx` metadata (`fs` feature).
- `src/proc.rs`: race-free `fork`/`execve` spawning, descriptor whitelist at signal delivery (`proc` feature).
- `src/shm.rs`: `memfd` sealed shared memory allocation, import at mapping (`shm` feature).
- `src/watch.rs`: pagsubaybay sa direktoryo ng `inotify`, paghihintay sa pagtatapos ng proseso ng `pidfd`, at mask ng pag-poll ng raw descriptor (`watch` na feature); pinagsasama-sama ng `drive_dir_watch`, `wait_proc_exit`, at `wait_raw_fd` ang natitirang pagkakaiba sa daloy ng paghihintay ng dalawang Linux backend.
- `src/mount.rs`: snapshot ng `/proc/self/mountinfo`, naka-sort na pagkakaiba, at mounting watch gamit ang `LinuxMountWatch` (feature na `watch`).

## Paggamit at Interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Nagbabalik lamang ng mga logical core na pinag-ahintulayan ng kernel affinity mask; ang container cpuset at taskset ay naka-efekto nang malinaw.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Nagbind sa kasalukuyang thread, at na-verify back ang resulta.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotonic nanosecond clock; ang origin ay kahit anong, ang ibabaw lamang ang maaaring i-compare sa kasamang clock reading.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topology at Clock

Ang `probe_cpu_li` ay nagbabalik ng mga pinag-ahintulayan na logical cores; ang `LinuxTopo` at `LinuxClock` ay nag-i-implement ng `Topology` at `Clock` respectively. Ang `pin_current` ay nagbind ng thread; ang `confine_current` ay naglilimita ng thread sa isang grupo ng cores habang pinapanatili ang scheduling flexibility; ang `pin_verify` ay nag-verify back.

### Kernel TLS

Ang `TlsCryptoInfo` at ang mga transmit at receive record key ay naka-layout ayon sa `linux/tls.h`. Isang beses lang ini-cache ng `probe_kernel_tls` ang resulta ng pag-detect; sinusuri muna ng `install_ktls_stream` kung stream handle ang ginamit, bago i-install ng `install_ktls_key` ang key sa socket.

### Directory at Process Watching

Ang `LinuxDirWatch::open` ay nililikha ang isang `inotify` listener, at inaabala ng `drain_event_li` ang mga event gamit ang raw bytes; hinahayaan ng `open_pidfd` at `reap_pidfd` ang pag-exit ng child process, sa mas lumang kernel ay bumabalik sa `waitpid`. Kapag isinara ang isang handle na nagpo-poll ng shared descriptor, makakatanggap ito ng wake-up at ibabalik ang estado ng pagsasara; ang pag-unregister sa kernel listener ay nangyayari bago ang anumang wake-up callback, at ang pagmuling pagbubukas ng listener sa iisang path sa loob ng callback ay mananatiling baid.

### Shared Memory

Ang `shm_create` ay gumagamit ng `memfd_create` para sa allocation at naka-seal gamit ang `F_SEAL_SHRINK`; ang `shm_from_raw` ay nagpapaatupag bago ang pagkuha ng descriptor ownership.
