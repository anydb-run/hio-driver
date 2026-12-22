# hio_linux_sys

Linux-exklusiv systemprimitivbas för hio-runtiden, delad mellan en `io_uring`-baserad kompletionsbackend och en `epoll`-baserad readiness-backend: topologistegning, monotklocka, kärn-TLS, batchskanning av kataloger, processderiv, anonym delad minne, signalmotor samt fil- och processövervakning baserad på `inotify` och `pidfd`.

De två Linux-backendarna har olika kompletionsmekanismer, men de underliggande systemsätningsanrop är i stort sett identiska. Genom att samla dessa primitiver på en plats behåller backendarna endast evenemangsslingan och kontraktbindning, medan kärnskillnader uttrycks genom `cfg` och features gates.

## Nyckelfunktioner

- Topologi läses in i ett steg: `probe_cpu_li` läser enbart de affinmasker som kärnan rapporterar samt sysfs-attribut; containrars cpuset- och `taskset`-begränsningar gäller som standard. Stora/små kärnor, NUMA-noder och SMT-syskens kärngroupningar parsas tillsammans; `LinuxTopo` och `LinuxClock` implementerar `Topology` respektive `Clock` direkt.
- Kärnbinding och klocka är åtskilda: `pin_current` ställer in affinmask och minnespolicy, `confine_current` begränsar tråden till en grupp av CPU:er med behållen schemaläggningsflexibilitet, `pin_verify` verifierar att aktuell tråd endast är bunden till målkärnan, `mono_now_ns` läser `CLOCK_MONOTONIC` i nanosekunder.
- Kärnans TLS mappar kärnans ABI byte för byte: `TlsCryptoInfo` och de tre strukturerna för postnycklar ligger ut i enlighet med `linux/tls.h` byte för byte, där storlek, inriktning och offset verifieras med assertions vid kompilering, och nyckelbyten nollställs med en `volatile`-skrivning vid destruktion. `probe_kernel_tls` cachar detekteringsresultatet en gång per process; `install_ktls_stream` avvisar icke-strömbaserade handtag och vidarebefordrar sedan till `install_ktls_key`. Vid framgång försöker den aktivera `TLS_TX_ZEROCOPY` (kärnans `TLS_TX_ZEROCOPY_RO`, 5.19+) och `TLS_RX_EXPECT_NO_PAD` (6.0+); om en äldre kärna avvisar dem påverkar det inte installationen.
- Processnivå signalmotor: `sigaction`-hanteraren inkrementerar enbart en låslös generationsräknare och skriver till en registrerad vaktdeskriptor; `LinuxSignalState` låser inleverans per generation till en out-of-band bit, och installation (`0 -> 1`) samt återställning (`1 -> 0`) delar en processdisposition.
- Enpasssskanning av kataloger: `read_dir_bulk` anropar `getdents64` i en loop på en katalogbeskrivare, och varje post kompletteras med metadata via `statx` på samma beskrivare; på äldre kärnor faller den tillbaka på `fstatat`. Batchbufferten återanvänds trådlokalt och allokeras samt nollställs endast vid första anropet. `volume_info` avgör utrymme och skiftlägeskänslighet med `statfs` och `FS_IOC_GETFLAGS`.
- Race-free processderiv: sökvägssökning, miljömerge, argumentenkodning, verifiering av ärvda deskriptorer och anslutning av standardflöden slutförs före `fork`. Barnprocessen använder uteslutande asynkront signalsäkra systemsätningsanrop; vid misslyckad `execve` för fel meddelas via en close-on-exec-felpipeline och barnprocessen återställs.
- Förseglat anonymt delat minne: `shm_create` allokerar via `memfd_create` och förseglar med `F_SEAL_SHRINK` för att undvika namnkonflikter och kvarlämnade resurser i `/dev/shm`; `shm_from_raw` verifierar deskriptorens giltighet innan övertagande av äganderätten.
- Enskild deskriptorövervakning: `LinuxDirWatch` håller endast en icke-blockerande `inotify`-deskriptor och en kärnwatch-identifierare; händelsenamn tolkas som råa bytes. `open_pidfd` och `reap_pidfd` väntar med `pidfd` på att underprocesser avslutas, äldre kärnor återfaller till `waitpid`. Flera väntningar på samma handtag registreras var för sig, avbrytning återskalar endast den aktuella registreringen; när överlämningen av röstningsledarskapet inte är slutförd, överförs kontrollen enligt registrerad token till nästa levande väntare.

## Features gates

| Funktionsnamn | Aktiverar tillsammans | Ny funktionalitet |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Standard (inga funktioner) | Inga              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) och `topo`-modulen (topologi, kärnbindning, `parse_cpu_list`, monoton klocka) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls`    | Inga               | `ktls`-modulen: `SOL_TLS`, `TCP_ULP`, `TLS_*`-konstanter, strukturer för postnycklar, `probe_kernel_tls`, `install_ktls_stream` och `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` samt den omexporterade `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

För icke-Linux-mål kompileras inga moduler, men crate kan fortfarande byggas normalt, vilket underlättar snittkontroller i hela arbetsrymden.

## Fillytning

- `src/lib.rs`: Moduldistribution och features gates.
- `src/topo.rs`: affinitetsmasker, tolkning av sysfs-stora/små kärnor och NUMA, kärnbindning, enpassallokeringsfri `parse_cpu_list`, aktuell CPU, `LinuxTopo`, `LinuxClock` och `mono_now_ns`.
- `src/eventfd.rs`: Skapande och dränning av väckräknare, delad mellan de två Linux-backendarna.
- `src/volume.rs`: Volymblockgeometri och storlekskänslighetsdetektering, delad mellan batchkatalogskanning och monteringssnabbbilder.
- `src/ktls.rs`: kärnans TLS-konstanter, strukturer för postnycklar, `probe_kernel_tls`, `install_ktls_stream` och `install_ktls_key` (funktionen `ktls`).
- `src/signal.rs`: `sigaction`-hanterare, vaktdeskriptorslot, processnivå registertabell och signalhandlare (`signal`-functionality).
- `src/fs_bulk.rs`: `getdents64`-batchskanning och `statx`-metadata (`fs`-functionality).
- `src/proc.rs`: Race-free `fork`/`execve`-deriv, deskriptorvitlistor och signalleverans (`proc`-functionality).
- `src/shm.rs`: Allokering, import och mappning av `memfd`-förseglat delat minne (`shm`-functionality).
- `src/watch.rs`: `inotify`-katalogbevakning, väntan på processavslut via `pidfd` och pollningsmask för råa deskriptorer (`watch`-funktionen); `drive_dir_watch`, `wait_proc_exit` och `wait_raw_fd` samlar de enda kvarvarande skillnaderna i vänteflödena mellan de två Linux-backendarna.
- `src/mount.rs`: ögonblicksbild av `/proc/self/mountinfo`, sorterad differens och `LinuxMountWatch` för att lyssna på monteringar (funktionen `watch`).

## Användning och gränssnitt

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Returnerar enbart de logiska kärnor som kärnans affinmask tillåter; containrars cpuset och taskset gäller som standard.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Binder aktuell tråd och verifierar genom läsning.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monot nanosekundklocka, godtycklig origo, jämförbar endast med läsningar från samma klocka.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologi och klocka

`probe_cpu_li` returnerar tillåtna logiska kärnor; `LinuxTopo` och `LinuxClock` implementerar `Topology` respektive `Clock`. `pin_current` binder tråden, `confine_current` begränsar tråden till en grupp av kärnor med behållen schemaläggningsflexibilitet, `pin_verify` verifierar genom läsning.

### Kärn-TLS

`TlsCryptoInfo` samt sändnings- och mottagningsnycklar för postlayouten följer layouten i `linux/tls.h`. `probe_kernel_tls` cachar detekteringsresultatet en gång, och `install_ktls_stream` validerar först att handtaget är strömbaserat innan `install_ktls_key` installerar nyckeln på soketten.

### Katalog- och processövervakning

`LinuxDirWatch::open` skapar en `inotify`-övervakning, `drain_event_li` tolkar händelser som råa bytes. `open_pidfd` och `reap_pidfd` väntar på att underprocesser avslutas, äldre kärnor återfaller till `waitpid`. Ett handtag som är i färd med att röstninga en delad deskriptor får en väckning och returnerar stängt tillstånd när det stängs; avregistrering av kärnövervakningen sker före alla väckningsanrop, att inom anropet återaktivera övervakningen för samma sökväg förblir giltigt.

### Delat minne

`shm_create` allokerar via `memfd_create` och förseglar med `F_SEAL_SHRINK`; `shm_from_raw` verifierar deskriptorens giltighet innan övertagande.
