# hio_linux_sys

hio sin Linux-eige systemprimitivgrunnlag, delt mellom `io_uring`-fullføringsbakende og `epoll`-beredskapsbakende: topologiavlesing, monotone klokke, kjernet TLS, mappemassskanning, prosessavledning, anonymt delt minne, signalmotor, og fil- og prosessovervaking basert på `inotify` og `pidfd`.

Dei to Linux-bakendane har ulike fullføringsmekanismar, men systemkalla under er nesten identiske. Desse primitive er samla på eitt stadle, medan bakendane berre behalde løkkjernen og kontraktsbinding; kjernetilpassing uttrykkjast med `cfg` og eigenskapsgate.

## Kjerneeigenskapar

- Topologi lesast i éin gong: `probe_cpu_li` les berre kjernarapporterte affinitetsmasker og sysfs-egenskapar; kontainer cpuset- og `taskset`-restriksjonar gjeld automatisk; store/litne kjerner, NUMA-nodar og SMT-same kjernegrupper blir alle tolka, og `LinuxTopo` og `LinuxClock` implementerer `Topology` og `Clock` direkte.
- Kjernbinding og klokke er skilte: `pin_current` setjar affinitetsmaske og minnestrategi, `confine_current` grensar tråden til ei samansetnad av CPU-er med bevaring av skeduleringselastisitet, `pin_verify` korrigerer at gjeldande tråd berre er bunden til måle CPU-ene, og `mono_now_ns` les `CLOCK_MONOTONIC` i nanosekund.
- Kjerne-TLS blir kartlagt direkte mot kjerne-ABI-en: `TlsCryptoInfo` og dei tre strukturtypane for oppføringsnøkler er lagde byte for byte i samsvar med `linux/tls.h`. Storleik, justering og forskyving blir verifisert med assertar under kompilering, og nøkkelbytea blir nullstilda med volatile-skrivingar ved destruksjon. `probe_kernel_tls` bufrer deteksjonsresultatet eitt gong per prosess; `install_ktls_stream` avslår ikkje-strøymande handtak og overlever dei til `install_ktls_key`. Ved suksess prøver han å slå på `TLS_TX_ZEROCOPY` (kjerne-`TLS_TX_ZEROCOPY_RO`, 5.19+) og `TLS_RX_EXPECT_NO_PAD` (6.0+); at eldre kjernar avslår desse, påverkar ikkje installasjonen.
- Prosessnivå signalmotor: `sigaction`-håndteraren aukar berre ein låsfrå generasjonstellerar og skriv inn ein registrert veklingsbeskrivar; `LinuxSignalState` lagra kvar levering per generasjon i ein ventande bit, og `0 -> 1`-installasjon og `1 -> 0`-gjenoppretting deler eitt prosessbehandlingssett.
- Eitt pass med katalogskanning: `read_dir_bulk` køyrer `getdents64` i ein sløyfe over eitt katalogbeskriving, og fyller ut metadataa for kvar post med `statx` på same beskrivinga; på eldre kjernar blir `fstatat` brukt som fallback. Batchbufferten blir gjenbrukt trådlokalt og blir berre allokerer og nullstilla første gong. `volume_info` fastslår ledig plass og skiljingsfølsemd for store/små bokstavar med `statfs` og `FS_IOC_GETFLAGS`.
- Konfliktfrå prosessavledning: søke i stigar, miljøsmilting, parameterkoding, arveskrivarvalidering og standardstrømtilkopling skjedur alt før `fork`; underprosess går berre gjennom asynkrone signaltrygge systemkall, og `execve`-feilastilbakeførast gjennom close-on-exec-feilrøyr og underprosessen blir innsamla.
- Innsperre anonymt delt minne: `shm_create` allokere med `memfd_create` og sperre med `F_SEAL_SHRINK` for å unngå navnekollisjonar i `/dev/shm` og krasjrester; `shm_from_raw` sonder skrivarvalidiheit før eigenskapsovertaking.
- Éin enkelt deskriptor: `LinuxDirWatch` held berre éin ikkje-blokkerande `inotify`-deskriptor og éin watch-identifikator i kjernen; hendingar blir tolka ut frå råbyte. `open_pidfd` og `reap_pidfd` ventar på at underprosessar avsluttast ved hjelp av `pidfd`, medan eldre kjernar går tilbake til `waitpid`. Fleire ventingar på same handtak blir registrerte kvar for seg, og avbryting fjernar berre den gjeldande registreringa. Dersom overføringa av ringleiaransvaret under polling ikkje er fullført, blir oppgåva overlevert til neste aktive ventar basert på registreringsmarkøren.

## Eigenskapsgate

| Eigenskapsnamn | Medfølgjande påslått | Ny eigne funksjonalitet                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Standard, ingen funksjonalitet | Ingen              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) og `topo`-modulen (topologi, kjernebinding, `parse_cpu_list`, monoton klokke) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Ingen               | `ktls`-modulen: `SOL_TLS`, `TCP_ULP`, `TLS_*`-konstantar, strukturar for oppføringsnøkler, `probe_kernel_tls`, `install_ktls_stream` og `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` og den omutstilte `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

For ikkje-Linux-mål blir ingen modular kompilerte, men crate-en kan framleis byggjast som normalt, noko som gjer det enkelt å gjennomføre snittkontrollar i heile arbeidsområdet.

## Filstruktur

- `src/lib.rs`: Modulorganisering og eigenskapsgate.
- `src/topo.rs`: affinitetsmasker, analyse av store og små kjernar og NUMA i sysfs, kjernebinding, `parse_cpu_list` med eitt pass og null allokeringar, noverande CPU, `LinuxTopo`, `LinuxClock` og `mono_now_ns`.
- `src/eventfd.rs`: Vaknaropptellar generering og uttøming delt mellom dei to Linux-bakendane.
- `src/volume.rs`: Volumblokkgeometri og versalsveivingssondring, delt mellom mappemassskanning og monteringssnapshot.
- `src/ktls.rs`: konstantar for kjerne-TLS, strukturar for oppføringsnøkler, `probe_kernel_tls`, `install_ktls_stream` og `install_ktls_key` (`ktls`-funksjonalitet).
- `src/signal.rs`: `sigaction`-håndtererar, veklingsbeskrivarslot, prosessnivå register og signaldelar (`signal`-eigenskap).
- `src/fs_bulk.rs`: `getdents64`-massskanning og `statx`-metadata (`fs`-eigenskap).
- `src/proc.rs`: Konfliktfrå `fork`/`execve`-avledning, skrivarvitskapsliste og signallevering (`proc`-eigenskap).
- `src/shm.rs`: `memfd`-innsperre delt minne – allokering, import og kartlegging (`shm`-eigenskap).
- `src/watch.rs`: `inotify` katalogovervaking, `pidfd` venting på prosessavslutning og pollingsmaske for råe deskriptorar (`watch`-funksjonen); `drive_dir_watch`, `wait_proc_exit` og `wait_raw_fd` samlar dei einaste attverande skilnadene i venteflyten mellom dei to Linux-bakendane.
- `src/mount.rs`: snapshot av `/proc/self/mountinfo`, sortert differansering og monteringsovervaking med `LinuxMountWatch` (`watch`-funksjonalitet).

## Bruk og grensesnitt

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Berre logiske kjerner som kjernaraffinitetsmasken tillèt; kontainer cpuset og taskset gjeld automatisk.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Binde gjeldande tråd og les heilt korrigersteg.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotone nanosekundklokke, opphavspunkt vilkårleg, kan berre samanliknast med lesingar frå same klokke.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologi og klokke

`probe_cpu_li` returnerer tillytte logiske kjerner; `LinuxTopo` og `LinuxClock` implementerer høvesvis `Topology` og `Clock`. `pin_current` binde tråd, `confine_current` grensar tråden til ei samansetnad av kjerner med bevaring av skeduleringselastisitet, `pin_verify` les heilt korrigersteg.

### Kjernet TLS

`TlsCryptoInfo` og oppførings- og mottaksnøklane er lagde i samsvar med `linux/tls.h`. `probe_kernel_tls` bufrer deteksjonsresultatet eitt gong, medan `install_ktls_stream` først verifiserer at handtaket er strøymande, og deretter lèt `install_ktls_key` installere nøkkelen på sokkelen.

### Mappe- og prosessovervaking

`LinuxDirWatch::open` opprettar ei `inotify`-lytting, og `drain_event_li` tolkar hendingar ut frå råbyte. `open_pidfd` og `reap_pidfd` ventar på at underprosessar avsluttast, medan eldre kjernar går tilbake til `waitpid`. Når eit handtak som pollar ein delt deskriptor blir lukka, mottar det ei vekkjing og returnerer lukketilstand. Avregistreringa av kjernelyttinga skjer før nokon vekkjingsreturkall, og ei ny lytting for same sti som blir starta i returkallet, held seg gyldig.

### Delt minne

`shm_create` allokere med `memfd_create` og sperre med `F_SEAL_SHRINK`, `shm_from_raw` validerer skrivarvalidiheit før eigenskapsovertaking.
