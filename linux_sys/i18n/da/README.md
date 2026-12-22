# hio_linux_sys

hio-runtidets Linux-specifikke systemprimitivgrundlag, delt af `io_uring`-fuldførelsesbagende og `epoll`-læskedbagende: topologiopsporing, monoton ur, kerne-TLS, mappebulkscanning, procesfrembringelse, anonym delt hukommelse, signalmotor samt fil- og prosessovervågning baseret på `inotify` og `pidfd`.

De to Linux-bagender har forskellige fuldførelsesmekanismer, men de underliggende systemskaldninger er næsten identiske. Ved at centralisere disse primitiver ét sted, bevarer bagenderne kun hendelsesloop og kontraktbinding, mens kerneforskelle udtrykkes via `cfg` og egenskabsport.

## Kerneegenskaber

- Topologi læses engang: `probe_cpu_li` læser kun de kernerapporterede affinitetsmasker og sysfs-egenskaber, container-cpuset og `taskset`-begrænsninger gælder naturligt; store/små kerne, NUMA-noder og SMT-sysling-grupper udledes samlet, `LinuxTopo` og `LinuxClock` implementerer direkte `Topology` og `Clock`.
- Kernetilknapping og ur adskilt: `pin_current` sætter affinitetsmaske og hukommelsesstrategi, `confine_current` begrænser tråd til en gruppe CPU'er og bevarer skeduleringssjælvstændighed, `pin_verify` genverificerer om nuværende tråd kun er tilknyttet mål-CPU, `mono_now_ns` læser `CLOCK_MONOTONIC`-nanosekunder.
- Kernel TLS mapper kernel-ABI 1:1: `TlsCryptoInfo` og de tre rekordnøgle-strukturer er byte-for-byte layouteret efter `linux/tls.h`; størrelse, aligning og offset valideres med kompileringstid-assertioner, og nøglebytes nulstilles ved destruktion via volatile-skriv. `probe_kernel_tls` cacherer ét probe-resultat pr. proces; `install_ktls_stream` afviser ikke-streaming-håndtag og overgår til `install_ktls_key`, som efter succes forsøger at aktivere `TLS_TX_ZEROCOPY` (kerne `TLS_TX_ZEROCOPY_RO`, 5.19+) og `TLS_RX_EXPECT_NO_PAD` (6.0+); afvisning på ældre kerne påvirker ikke installationen.
- Signalmotor på procesniveau: `sigaction`-håndteringen inkrementerer kun en låsfri generationsæller og skriver til den registrerede vågnebeskrivelse; `LinuxSignalState` lækker levering til ventende bits pr. generation, `0 -> 1`-installation og `1 -> 0`-restaurering deler én procesbehandling.
- En-passus katalogscanning: `read_dir_bulk` itererer `getdents64` på én katalogbeskrivelseskode; hver post suppleres med metadata via `statx` på samme beskrivelseskode, mens ældre kerne bruger fallback til `fstatat`; batch-bufferen genbruges trådlokal og allokere kun ved første gang med nulstilling. `volume_info` bestemmer tilgængelig plads og casefold via `statfs` og `FS_IOC_GETFLAGS`.
- Konkurrencefri procesfrembringelse: stisøgning, miljøfletning, argumentkodning, validering af arvede beskrivelser og tilslutning af standardstrømme udføres alle før `fork`; barnet bruger kun asynkron signalsejre systemskaldninger, `execve`-fejl returneres via en close-on-exec-fejlpipe og barnet reaperes.
- Forseglet anonym delt hukommelse: `shm_create` allokerer med `memfd_create` og forsegles med `F_SEAL_SHRINK`, undgående `/dev/shm`-navnestødder og krasrester; `shm_from_raw` sonderer beskrivelses gyldighed før ejerskabsovertagelse.
- Enkelt deskriptor-lytning: `LinuxDirWatch` holder kun én ikke-blokerende `inotify`-deskriptor og én kernel-watch-identifikator; begivenhedsnavne fortolkes som rå bytes; `open_pidfd` og `reap_pidfd` venter via `pidfd` på, at underprocesser afsluttes, mens ældre kerner falder tilbage til `waitpid`. Flere ventinger på samme handle registreres hver for sig, og annullering fjerner kun den aktuelle registrering; hvis overdragelsen af polling-lederskab endnu ikke er afsluttet, overføres det til den næste aktive venter baseret på det registrerede token.

## Egenskabsport

| Egenskabsnavn | Samtidig aktivering | Nye evner |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Standard tomme features | Ingen              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) og `topo`-module (topologi, kernebinding, `parse_cpu_list`, monoton ur) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls`    | Ingen               | `ktls`-module: `SOL_TLS`, `TCP_ULP`, `TLS_*`-konstanter, rekordnøgle-strukturer, `probe_kernel_tls`, `install_ktls_stream` og `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` og geneksporterede `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Ikke-Linux-mål kompilere ingen moduler; krate kan stadig bygges korrekt, hvilket letter om sliceskontrol i hele arbejdsrummet.

## Filstruktur

- `src/lib.rs`: modulorganisation og egenskabsport.
- `src/topo.rs`: affinitetsmasker, sysfs stor/klein-kernet og NUMA-parsing, kernebinding, en-passus nulallokering `parse_cpu_list`, aktuel CPU, `LinuxTopo`, `LinuxClock` og `mono_now_ns`.
- `src/eventfd.rs`: vågnetejllers oprettelse og afløbning, delt af de to Linux-bagender.
- `src/volume.rs`: volumenblokkeometri og case-folding-sondering, delt af mappebulkscanning og monteringssnapshot.
- `src/ktls.rs`: kerne-TLS-konstanter, rekordnøgle-strukturer, `probe_kernel_tls`, `install_ktls_stream` og `install_ktls_key` (`ktls`-feature).
- `src/signal.rs`: `sigaction`-håndtering, vågnebeskrivelsespladser, procestilpasningsregister og signalhåndtag (`signal`-egenskab).
- `src/fs_bulk.rs`: `getdents64`-bulkscanning og `statx`-metadata (`fs`-egenskab).
- `src/proc.rs`: konkurrencefri `fork`/`execve`-frembringelse, beskrivelseswhitelist og signaludlevering (`proc`-egenskab).
- `src/shm.rs`: `memfd`-forseglet delt hukommelse — allokering, import og mapping (`shm`-egenskab).
- `src/watch.rs`: `inotify`-mappeovervågning, `pidfd`-ventetid på procesafslutning og polling-maske for rå deskriptorer (`watch`-feature); `drive_dir_watch`, `wait_proc_exit` og `wait_raw_fd` samler de eneste tilbageværende forskelle i venteprocessen mellem de to Linux-backends.
- `src/mount.rs`: `/proc/self/mountinfo`-snapshot, sorteret diffference og `LinuxMountWatch` mount-overvågning (`watch`-feature).

## Brug og grænseflade

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Returnerer kun logiske kerne tilladt af kernes affinitetsmaske, container-cpuset og taskset gælder naturligt.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Tilknytter nuværende tråd og genlæser for at verificere.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monoton nanosekundur, oprindelse vilkårlig, kan kun sammenlignes med læsninger fra samme ur.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologi og ur

`probe_cpu_li` returnerer tilladte logiske kerne; `LinuxTopo` og `LinuxClock` implementerer henholdsvis `Topology` og `Clock`. `pin_current` tilknytter tråd, `confine_current` begrænser tråd til en gruppe kerne og bevarer skeduleringssjælvstændighed, `pin_verify` genlæser for at verificere.

### Kerne-TLS

`TlsCryptoInfo` og send/modtag-rekordnøgler er layouteret efter `linux/tls.h`; `probe_kernel_tls` cacherer ét probe-resultat; `install_ktls_stream` validerer først streaming-håndtaget, hvorefter `install_ktls_key` installerer nøglen på socketen.

### Mappe- og prosessovervågning

`LinuxDirWatch::open` opretter en `inotify`-lytning, og `drain_event_li` fortolker begivenheder som rå bytes; `open_pidfd` og `reap_pidfd` venter på, at underprocesser afsluttes, mens ældre kerner falder tilbage til `waitpid`. Når en handle, der poller en fælles deskriptor, lukkes, modtages en opvågning, og en lukket tilstand returneres; fjernelse af kernel-lytningen sker før enhver opvågningscallback, og genoprettelse af lytningen på samme sti i callbacken bevarer dens gyldighed.

### Delt hukommelse

`shm_create` allokerer med `memfd_create` og forsegles med `F_SEAL_SHRINK`, `shm_from_raw` validerer beskrivelse før overtagelse.
