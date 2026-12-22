# hio_linux_sys

Het Linux-specifieke systeemprimitiefundament van de hio-runtime, gezamenlijk hergebruikt door de `io_uring`-voltoeiingsbackend en de `epoll`-readinessbackend: topolgiescan, monotone klok, kernel TLS, bulkmapscans, procesafleiding, anoniem gedeeld geheugen, signaalengine, en bestands- en procesbewaking via `inotify` en `pidfd`.

De voltooiingsmechanismen van de twee Linux-backends verschillen, maar de onderliggende systeemopropes zijn grotendeels identiek. Deze primitieven zijn centraal gehuisvest, zodat de backends alleen de eventloop en contractbinding behouden; kernelverschillen worden uitgedrukt via `cfg` en featuregating.

## Kernkenmerken

- Topologie in één keer gelezen: `probe_cpu_li` leest alleen de door de kernel gemelde affiniteitsmaskers en sysfs-attributen; container-cpuset- en `taskset`-restricties gelden vanzelf. Grote/kleine cores, NUMA-knooppunten en SMT-coregroepen worden tegelijk ontdekt; `LinuxTopo` en `LinuxClock` implementeren `Topology` en `Clock` direct.
- Corebinding en klok gescheiden: `pin_current` stelt het affiniteitsmasker en de geheugenstrategie in, `confine_current` beperkt de thread tot een groep CPU's met behoud van scheduling-flexibiliteit, `pin_verify` controleert of de huidige thread uitsluitend aan de doelse CPU is gebonden, en `mono_now_ns` leest nanosecondes van `CLOCK_MONOTONIC`.
- De kernel-TLS-mapping weerspiegelt de kernel-ABI een-op-een: `TlsCryptoInfo` en de drie recordkey-structuren zijn bytevoorbyte ingedeeld volgens `linux/tls.h`; de grootte, uitlijning en offset worden tijdens de compilatie geverifieerd met statische asserties, en de key-bytes worden bij destructie met een volatile-schrijving op nul gezet. `probe_kernel_tls` cacheert het proefresultaat één keer per proces; `install_ktls_stream` weigert niet-streamende handles en draait daarna door naar `install_ktls_key`. Na succes wordt in het verlengde `TLS_TX_ZEROCOPY` (kernel `TLS_TX_ZEROCOPY_RO`, 5.19+) en `TLS_RX_EXPECT_NO_PAD` (6.0+) geactiveerd; een afwijzing door een oudere kernel beïnvloedt de installatie niet.
- Signaalengine op procesniveau: `sigaction`-handlers incrementen uitsluitend de lockvrije generatieteller en schrijven naar de geregistreerde wake-up-descriptor; `LinuxSignalState` latcht bezorging per generatie naar de pending-bit; de `0 -> 1`-installatie en de `1 -> 0`-herstel delen één procesafhandeling.
- Eenmalige directoryscan: `read_dir_bulk` herhaalt `getdents64` op één directorydescriptor. Voor elk item worden de metadata aangevuld met `statx` op dezelfde descriptor; bij oudere kernels wordt teruggevallen op `fstatat`. De batchbuffer wordt per thread hergebruikt en alleen bij de eerste allocatie aangemaakt en op nul gezet. `volume_info` bepaalt de beschikbare ruimte en hoofdlettergevoeligheid op basis van `statfs` en `FS_IOC_GETFLAGS`.
- Race-vrije procesafleiding: padzoeken, omgevingsfusie, argumentcodering, validatie van geërfde descriptors en aansluiting van de standaardstromen zijn vóór `fork` voltooid; het dochterproces gebruikt uitsluitend asynchroon signaalveilige systeemopropes, en een `execve`-fout wordt via een close-on-exec foutpipe teruggegeven waarna het dochterproces wordt gereapt.
- Gesealde anonieme gedeelde geheugens: `shm_create` allocatieert via `memfd_create` en sealde met `F_SEAL_SHRINK`, zodat `/dev/shm`-naamconflicten en crash-residuen worden voorkomen; `shm_from_raw` valideert de descriptor-geldigheid vóór het overnemen van eigendom.
- Luisteren op een enkele descriptor: `LinuxDirWatch` houdt slechts één niet-blokkerende `inotify`-descriptor en één kernel-watch-identificator vast; gebeurtenisnamen worden geanalyseerd op basis van de oorspronkelijke bytes. `open_pidfd` en `reap_pidfd` gebruiken `pidfd` om te wachten op het afsluiten van subprocessen; bij oudere kernels wordt teruggevallen op `waitpid`. Meerdere wachtoperaties op hetzelfde handle worden afzonderlijk geregistreerd; bij annulering wordt alleen de betreffende registratie opgeheven. Zolang de overdracht van het polling-leiderschap nog niet is voltooid, wordt het via het geregistreerde token overgedragen aan de volgende actieve wachter.

## Featuregating

| Featurenaam | Meegeschakeld | Nieuwe functionaliteit |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Standaard lege feature | Geen              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) en de `topo`-module (topologie, core binding, `parse_cpu_list`, monotone klok) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls`    | Geen               | `ktls`-module: `SOL_TLS`, `TCP_ULP`, `TLS_*`-constanten, recordkey-structuren, `probe_kernel_tls`, `install_ktls_stream` en `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` en de hergeëxporteerde `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Op niet-Linux-doelplatformen worden geen modules gecompileerd. De crate bouwt nog steeds normaal, wat handig is voor slice-controles in de hele workspace.

## Bestandssstructuur

- `src/lib.rs`: moduleindeling en featuregating.
- `src/topo.rs`: affiniteitsmaskers, analyse van sysfs-grote en kleine cores en NUMA, core binding, eenmalige `parse_cpu_list` zonder allocatie, de huidige CPU, `LinuxTopo`, `LinuxClock` en `mono_now_ns`.
- `src/eventfd.rs`: aanmaken en leegmaken van de wakeup-teller, gedeeld door beide Linux-backends.
- `src/volume.rs`: volume-blockgeometrie en casefolding-detectie, gedeeld door bulkmapscans en mount-snapshots.
- `src/ktls.rs`: kernel-TLS-constanten, recordkey-structuren, `probe_kernel_tls`, `install_ktls_stream` en `install_ktls_key` (`ktls`-feature).
- `src/signal.rs`: `sigaction`-handlers, wake-up-descriptorslots, procesniveauregister en signaalhandels (feature `signal`).
- `src/fs_bulk.rs`: `getdents64`-bulkscans en `statx`-metadata (feature `fs`).
- `src/proc.rs`: race-vrije `fork`/`execve`-afleiding, descriptor-whitelist en signaalbezorging (feature `proc`).
- `src/shm.rs`: allocatie, import en mapping van gesealde `memfd`-gedeelde geheugens (feature `shm`).
- `src/watch.rs`: `inotify`-directorybewaking, wachten op procesbeëindiging via `pidfd` en pollmasker voor ruwe descriptoren (de `watch`-feature); `drive_dir_watch`, `wait_proc_exit` en `wait_raw_fd` bundelen de enige overgebleven verschillen in wachtprocedures tussen de twee Linux-backends.
- `src/mount.rs`: snapshot van `/proc/self/mountinfo`, gesorteerde verschillen en `LinuxMountWatch` mount-monitoring (`watch`-feature).

## Gebruik en interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Geeft alleen de logische cores terug die door het kernel-affiniteitsmasker worden toegestaan; container-cpuset en taskset gelden vanzelf.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Bindt de huidige thread en leest ter controle terug.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotone nanosecondeklok; het nulpunt is willekeurig en aflezingen zijn alleen vergelijkbaar met waarden uit dezelfde klok.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologie en klok

`probe_cpu_li` geeft de toegestane logische cores terug; `LinuxTopo` en `LinuxClock` implementeren respectievelijk `Topology` en `Clock`. `pin_current` bindt de thread, `confine_current` beperkt de thread tot een groep cores met behoud van scheduling-flexibiliteit, en `pin_verify` leest ter controle terug.

### Kernel TLS

`TlsCryptoInfo` en de verzend- en ontvangstrecordkeys zijn ingedeeld volgens `linux/tls.h`. `probe_kernel_tls` cacheert het proefresultaat één keer. `install_ktls_stream` controleert eerst de streamhandle, waarna `install_ktls_key` de sleutel op de socket installeert.

### Map- en procesbewaking

`LinuxDirWatch::open` creëert een `inotify`-luisteraar; `drain_event_li` analyseert gebeurtenissen op basis van de oorspronkelijke bytes. `open_pidfd` en `reap_pidfd` wachten op het afsluiten van subprocessen; bij oudere kernels wordt teruggevallen op `waitpid`. Een handle die een gedeelde descriptor polt en vervolgens wordt gesloten, ontvangt een weksignaal en geeft de gesloten status terug. Het opheffen van de kernel-luisteraar gebeurt vóór elke wek-callback; het opnieuw openen van een luisteraar voor hetzelfde pad binnen de callback blijft geldig.

### Gedeeld geheugen

`shm_create` allocatieert via `memfd_create` en sealde met `F_SEAL_SHRINK`; `shm_from_raw` valideert de descriptor vóór het overnemen.
