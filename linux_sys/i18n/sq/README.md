# hio_linux_sys

Baza e primitiveve sistemike ekskluzive Linux për kohën ekzekutuese të hio, e përdorur së bashku nga backend-i i plotësimimit `io_uring` dhe backend-i i gatishmërisë `epoll`: zbulimi i topologjisë, orari monoton, TLS bërësi, skanim me tërësi i direktorive, shpërbja e proceseve, kujtesa e përbashkët anonime, inxhinierja e sinjaleve, si dhe monitorimi i skedarëve dhe proceseve bazuar në `inotify` dhe `pidfd`.

Mekanizmat e plotësimit të dy backend-eve Linux janë të ndryshëm, por thirrjet sistemike nën to janë pothuajse identike. Duke qendëruar këto primitive në një vend, backend-et ruajnë vetëm ciklin e ngjarjeve dhe lidhjen e kontratës, ndërsa dallimet e bërësit shprehen me `cfg` dhe portat e veçorive.

## Veçori kryesore

- Topologjia lexohet një herë: `probe_cpu_li` lexon vetëm maskën e afërsisë që raporton bërësi dhe vetitë e sysfs, kufizimet e cpuset të kontejnerit dhe `taskset` aplikohen natyrshëm; bërësit e mëdhenj dhe të vegjël, nyjet NUMA dhe grupet e bërësve me SMT parandalesohen njëkohësisht, `LinuxTopo` dhe `LinuxClock` implementojnë direkt `Topology` dhe `Clock`.
- Ngjitja e bërësve dhe orari janë të ndara: `pin_current` vendos maskën e afërsisë dhe politikën e kujtesës, `confine_current` e kufizon thikën në një grup CPU-esh duke ruajtur elasticitetin e shpërndarjes, `pin_verify` verifikon nëse thika aktuale është e lidhur vetëm me CPU-në e synuar, `mono_now_ns` lexon nanosekondat e `CLOCK_MONOTONIC`.
- TLS-i i bërthamës pasqyret ABI-në e bërthamës siç është: `TlsCryptoInfo` dhe tre strukturat e çelësave të regjistrimit vendosen byte për byte sipas `linux/tls.h`; madhësia, rreshtimi dhe zhvendosja verifikohen me pretendime në kohën e kompilimit, ndërsa byte-t e çelësit zero-sohen me shkrime volatile gjatë shkatërrimit. `probe_kernel_tls` keshon rezultatet e sondimit një herë brenda procesit; `install_ktls_stream` refuzon dorëzat jo-rrjedhëse dhe pastaj ua kalon `install_ktls_key`, i cili pas suksesit përpiqet të aktivizojë `TLS_TX_ZEROCOPY` (bërthamë `TLS_TX_ZEROCOPY_RO`, 5.19+) dhe `TLS_RX_EXPECT_NO_PAD` (6.0+); refuzimi nga bërthamat e vjetra nuk e pengon instalimin.
- Inxhinierja e sinjaleve në nivel procesi: procesuesi `sigaction` vetëm rrit numërruesin e brezit pa kyç dhe shkron në deskriptorin e regjistruar të zgjalljes; `LinuxSignalState` e llogarit dorëzimin sipas brezit te biti e pritjes, `0 -> 1` installimi dhe `1 -> 0` rikthimi përdorin një trajtim procesi të përbashkët.
- Skanimi i njëpasazhi i direktorisë: `read_dir_bulk` përdor në mënyrë ciklike `getdents64` mbi një deskriptor direktorie, dhe çdo hyrje plotëson meta-datat me `statx` mbi të njëjtin deskriptor; në bërthamat e vjetra kthehet te `fstatat`. Tamponi i grumbullimit ripërdoret në mënyrë lokale për thread dhe alokohet si zero-sohet vetëm për herë të parë. `volume_info` përcakton hapësirën dhe ndjeshmërinë ndaj shkronjave të mëdha/të vogla me `statfs` dhe `FS_IOC_GETFLAGS`.
- Shpërbje procesesh pa konflikt: kërkimi i rrugës, bashkimi i ambientit, kodimi i argumenteve, verifikimi i deskriptorëve të trashuruar dhe lidhja e rrjedhave standarde përfundojnë para `fork`; nën-procesi përdor vetëm thirrje sistemike të sigurta ndaj sinjaleve asinkrone, dështimi i `execve` kthehet përmes kanalit të gabimeve me close-on-exec dhe nën-procesi rikthehet.
- Kujtesë e përbashkët anonime e sigeluar: `shm_create` e ndan me `memfd_create` dhe e sigelon me `F_SEAL_SHRINK`, duke evituar konfliktet e emërtimit në `/dev/shm` dhe mbetje nga dështimet; `shm_from_raw` zbulon vlefshmërinë e deskriptorit para se të marrë pronësinë.
- Monitorim me një deskriptor të vetëm: `LinuxDirWatch` mban vetëm një deskriptor `inotify` jo-bllokues dhe një identifikues watch të kernelit, emrat e ngjarjeve analizohen sipas bajtëve origjinalë; `open_pidfd` dhe `reap_pidfd` presin përfundimin e procesit fëmijë me `pidfd`, ndërsa për kernelët e vjetër bëhet fallback te `waitpid`. Pritjet e shumta mbi të njëjtin handle regjistrohen secila veçmas, anulimi heq vetëm regjistrimin e kësaj here; kur dorëzimi i udhëheqjes së polling-ut nuk ka përfunduar, ai i kalon pritjes së radhës aktive sipas tokenit të regjistrimit.

## Portat e veçorive

| Emri i veçorisë    | Aktivizohet bashkë         | Aftësi e re                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Karakteristikë parazgjedhëse bosh | Asnjë | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) dhe moduli `topo` (topologji, lidhje me bërthama, `parse_cpu_list`, orë monotone) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls` | Asnjë | Moduli `ktls`: konstantet `SOL_TLS`, `TCP_ULP`, `TLS_*`, strukturat e çelësave të regjistrimit, `probe_kernel_tls`, `install_ktls_stream` dhe `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm` | `hio_posix/shm` | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` dhe `POSIX_SUPPORTED` i ri-eksportuar |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Objektivat jashtë Linux-it nuk kompjilojnë asnjë modul; crate-i prapë ndërtohet normalisht, duke lehtësuar verifikimin e fetaëve në nivel të hapësirës së punës.

## Struktura e skedarëve

- `src/lib.rs`: organizimi i moduleve dhe portat e veçorive.
- `src/topo.rs`: maska e afinitetit, analiza e bërthamave të mëdha/të vogla në sysfs dhe NUMA, lidhja me bërthama, `parse_cpu_list` me njëpasazh dhe pa alokim, CPU-ja aktuale, `LinuxTopo`, `LinuxClock` dhe `mono_now_ns`.
- `src/eventfd.rs`: krijimi dhe zhverdhja e numërruesit të zgjalljes të përbashkët për dy backend-et Linux.
- `src/volume.rs`: gjeometria e blloqeve të vëllimit dhe zbulimi i palosjes së madhësisë së shkronjave, e përdorur së bashku për skanim me tërësi të direktorive dhe snapshot-e të montimeve.
- `src/ktls.rs`: konstantet e TLS-së së bërthamës, strukturat e çelësave të regjistrimit, `probe_kernel_tls`, `install_ktls_stream` dhe `install_ktls_key` (karakteristika `ktls`).
- `src/signal.rs`: procesuesi `sigaction`, slotet e deskriptorëve të zgjalljes, regjistri në nivel procesi dhe duart e sinjaleve (veçoria `signal`).
- `src/fs_bulk.rs`: skanim me tërësi `getdents64` dhe metadatat `statx` (veçoria `fs`).
- `src/proc.rs`: shpërbje pa konflikt `fork`/`execve`, lista e bardhë e deskriptorëve dhe dorëzimi i sinjaleve (veçoria `proc`).
- `src/shm.rs`: ndarja, importimi dhe mapimi i kujtesës së përbashkët të sigeluar `memfd` (veçoria `shm`).
- `src/watch.rs`: vëzhgim direktorie me `inotify`, pritje për daljen e procesit me `pidfd` dhe maskë polling-u për deskriptorë të papërpunuar (tipari `watch`); `drive_dir_watch`, `wait_proc_exit` dhe `wait_raw_fd` konsolidojnë dallimet e vetme të mbetura në rrjedhat e pritjes midis dy backend-eve Linux.
- `src/mount.rs`: snapshot-i i `/proc/self/mountinfo`, dallimi i renditur dhe ndjekja e montimeve me `LinuxMountWatch` (karakteristika `watch`).

## Përdorimi dhe ndërfaqja

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Kthen vetëm bërësit logjikë që lejon maska e afërsisë së bërësit, cpuset i kontejnerit dhe taskset aplikohen natyrshëm.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Lidh thikën aktuale dhe bën verifikim me riletim.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Orari monoton në nanosekonda, origjina arbitrare, mund të krahasohet vetëm me lexime të të njëjtit orari.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologji dhe orari

`probe_cpu_li` kthen bërësit logjikë të lejuar; `LinuxTopo` dhe `LinuxClock` implementojnë përkatësisht `Topology` dhe `Clock`. `pin_current` lidh thikën, `confine_current` e kufizon thikën në një grup bërësish duke ruajtur elasticitetin e shpërndarjes, `pin_verify` bën verifikim me riletim.

### TLS bërësi

`TlsCryptoInfo` dhe çelësat e regjistrimeve të dërgimit/marrjes vendosen sipas `linux/tls.h`; `probe_kernel_tls` keshon rezultatet e sondimit një herë; `install_ktls_stream` verifikon fillimisht nëse dorëza është rrjedhëse, pastaj `install_ktls_key` e instalon çelësin në socket.

### Monitorimi i direktorive dhe proceseve

`LinuxDirWatch::open` krijon monitorimin `inotify`, `drain_event_li` i analizon ngjarjet sipas bajtëve origjinalë; `open_pidfd` dhe `reap_pidfd` presin përfundimin e procesit fëmijë, ndërsa për kernelët e vjetër bëhet fallback te `waitpid`. Kur mbyllet një handle që po bën polling mbi një deskriptor të përbashkët, ai merr një zgjim dhe kthen gjendjen e mbyllur; çregjistrimi i monitorimit të kernelit ndodh përpara çdo callback-u zgjimi, dhe rihapja e monitorimit për të njëjtën rrugë brenda callback-ut mbetet e vlefshme.

### Kujtesa e përbashkët

`shm_create` e ndan me `memfd_create` dhe e sigelon me `F_SEAL_SHRINK`, `shm_from_raw` verifikon vlefshmërinë para se të marrë deskriptorin.
