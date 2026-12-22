# hio_linux_sys

Grunnlaget for Linux-spesifikke systemprimitiver i hio-runtime, delt mellom `io_uring`-basert fullføringsbakende og `epoll`-basert readiness-bakende: topologiundersøkelse, monoton klokke, kjernel-TLS, katalog-masseskanne, prosessavledning, anonym delt minne, signalmotor, samt fil- og prosessovervåking basert på `inotify` og `pidfd`.

De to Linux-bakendene har ulike fullføringsmekanismer, men de underliggende systemkallene er nesten identiske. Primitivene konsolideres på ett sted, bakendene beholder kun eventløkke og kontraktbinding, kjernelforskjeller uttrykkes med `cfg` og funksjonsgater.

## Kjerneegenskaper

- Topologi leses én gang: `probe_cpu_li` leser kun de affinitetsmasker og sysfs-egenskaper som kjernen rapporterer, container-cpuset- og `taskset`-restriksjoner gjelder naturlig; store/små kjerner, NUMA-noder og SMT-sammenkjernegrupper tolkes sammen, `LinuxTopo` og `LinuxClock` implementerer `Topology` og `Clock` direkte.
- Kjernebinding og klokke er adskilte: `pin_current` setter affinitetsmaske og minnepolicy, `confine_current` begrenser tråden til en gruppe CPU-er og bevarer planleggingselastisitet, `pin_verify` kontrollerer at gjeldende tråd kun er bundet til mål-CPU-en, `mono_now_ns` leser `CLOCK_MONOTONIC` i nanosekunder.
- TLS i kjernen kartlegges direkte mot kjernens ABI: `TlsCryptoInfo` og de tre strukturene for rekordnøkler er utformet byte for byte i henhold til `linux/tls.h`. Størrelse, justering og forskyvning valideres med kompilertidsassertjoner, og nøkkelbyteene nullstilles med volatile-skriving ved destruksjon. `probe_kernel_tls` bufrer resultatet av én deteksjon per prosess; `install_ktls_stream` avviser ikke-strømbaserte håndtak og overlater deretter til `install_ktls_key`. Ved suksess forsøkes `TLS_TX_ZEROCOPY` (i kjernen `TLS_TX_ZEROCOPY_RO`, 5.19+) og `TLS_RX_EXPECT_NO_PAD` (6.0+) å aktiveres. At eldre kjerner avviser dette påvirker ikke installasjonen.
- Prosessnivå signalmotor: `sigaction`-håndtering øker kun en låsfri generasjonsteller og skriver til registrert våknedeskriptor; `LinuxSignalState` fastlåser utleveringen til ventende biter per generasjon, `0 -> 1`-installasjon og `1 -> 0`-restaurering deler én prosessdisposisjon.
- Én-gangs katalogskanning: `read_dir_bulk` gjentar `getdents64` på ett katalogbeskrivelsehåndtak, og for hver post hentes metadata med `statx` på samme håndtak; på eldre kjerner tilbakestilles dette til `fstatat`. Batchbuffere gjenbrukes trådlokalt og allokeres og nullstilles bare første gang. `volume_info` avgjør ledig plass og bokstavfold med `statfs` og `FS_IOC_GETFLAGS`.
- Konfliktfri prosessavledning: leting etter stier, samling av miljø, argumentkodeering, validerting av arvede deskriptorer og kobling av standardstrømmer fullføres alle før `fork`; barnproessen bruker kun asynkront signaltrygge systemkall, `execve`-feil sendes tilbake via close-on-exec-feilpipe og barnproessen hentes.
- Seglert anonym delt minne: `shm_create` allokerer med `memfd_create` og seglert med `F_SEAL_SHRINK`, unngår `/dev/shm`-navnestøt og rester etter krasj; `shm_from_raw` sjekker deskriptor gyldighet før overtagelse av eierskap.
- Enkelt deskriptorlytting: `LinuxDirWatch` holder bare én ikke-blokkerende `inotify`-deskriptor og ett overvåkings-ID i kjernen; hendelsesnavn analyseres som råbyte. `open_pidfd` og `reap_pidfd` bruker `pidfd` for å vente på at underprosesser avsluttes, mens eldre kjerner faller tilbake til `waitpid`. Flere ventinger på samme handle registreres hver for seg; avbryting trekker bare den aktuelle registreringen. Når overdragelsen av rundspøringslederskap ikke er fullført, videresendes ventingen til neste aktive venter basert på registreringsmerket.

## Funksjonsgater

| Funksjonsnavn    | Medfølgende aktiv         | Ny tilleggsfunksjon                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Standard tom funksjon | Ingen              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) og `topo`-modulen (topologi, kjernebinding, `parse_cpu_list`, monotont klokke) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Ingen               | `ktls`-modulen: `SOL_TLS`, `TCP_ULP`, `TLS_*`-konstanter, strukturer for rekordnøkler, `probe_kernel_tls`, `install_ktls_stream` og `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` og den reeksporterte `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

På ikke-Linux-mål kompileres ingen moduler, men crate-en kan fortsatt bygges normalt, noe som forenkler modulkontroll av hele arbeidsområdet.

## Filstruktur

- `src/lib.rs`: modulorganisasjon og funksjonsgater.
- `src/topo.rs`: affinitetsmasker, analyse av store og små kjerner og NUMA via sysfs, kjernebinding, `parse_cpu_list` med én gjennomgang og null allokeringer, aktuell CPU, `LinuxTopo`, `LinuxClock` og `mono_now_ns`.
- `src/eventfd.rs`: våkneteller-oppretting og uttømming delt mellom de to Linux-bakendene.
- `src/volume.rs`: volumblokkeometri og case-fold-undersøkelse, delt mellom katalog-masseskanne og monteringsnapshot.
- `src/ktls.rs`: konstanter for TLS i kjernen, strukturer for rekordnøkler, `probe_kernel_tls`, `install_ktls_stream` og `install_ktls_key` (`ktls`-funksjonen).
- `src/signal.rs`: `sigaction`-håndtering, våknedeskriptorskjøter, prosessnivå register og signalhåndtak (`signal`-funksjon).
- `src/fs_bulk.rs`: `getdents64`-masseskanne og `statx`-metadata (`fs`-funksjon).
- `src/proc.rs`: konfliktfri `fork`/`execve`-avledning, deskriptorhvitliste og signalutlevering (`proc`-funksjon).
- `src/shm.rs`: `memfd`-seglert delt minne – allokering, import og kartlegging (`shm`-funksjon).
- `src/watch.rs`: `inotify` katalogovervåking, `pidfd` venting på prosessavslutning og pollmaske for rå deskriptorer (`watch`-funksjonen); `drive_dir_watch`, `wait_proc_exit` og `wait_raw_fd` samler de gjenværende forskjellene i venteflyten mellom de to Linux-backendene.
- `src/mount.rs`: øyeblikksbilder av `/proc/self/mountinfo`, sortert differansiering og overvåking av monteringer med `LinuxMountWatch` (`watch`-funksjonen).

## Bruk og grensesnitt

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Returnerer kun logiske kjerner tillatt av kjernens affinitetsmaske, container-cpuset og taskset gjelder naturlig.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Binder gjeldende tråd og leser tilbake for verifisering.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monoton nanosekundklokke, vilkårlig opphav, kan kun sammenlignes med leser av samme klokke.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologi og klokke

`probe_cpu_li` returnerer tillatte logiske kjerner; `LinuxTopo` og `LinuxClock` implementerer `Topology` og `Clock` henholdsvis. `pin_current` binder tråden, `confine_current` begrenser tråden til en gruppe kjerner med planleggingselastisitet, `pin_verify` leser tilbake for verifisering.

### Kjernel-TLS

`TlsCryptoInfo` og nøklene for sende- og mottaksrekorder er utformet i henhold til `linux/tls.h`. `probe_kernel_tls` bufrer resultatet av én deteksjon, `install_ktls_stream` validerer først at håndtaket er strømbasert, deretter installerer `install_ktls_key` nøkkelen på sokkelen.

### Katalog- og prosessovervåking

`LinuxDirWatch::open` oppretter en `inotify`-overvåking, og `drain_event_li` analyserer hendelser som råbyte. `open_pidfd` og `reap_pidfd` venter på at underprosesser avsluttes, mens eldre kjerner faller tilbake til `waitpid`. En handle som rundspør en delt deskriptor mottar en vekking og returnerer lukket tilstand når den lukkes. Avregistrering av kjernens overvåking skjer før noen vekkekallesl; en ny overvåking av samme sti åpnet i kalleslet forblir gyldig.

### Delt minne

`shm_create` allokerer med `memfd_create` og seglert med `F_SEAL_SHRINK`, `shm_from_raw` sjekker gyldighet før deskriptor overtagelse.
