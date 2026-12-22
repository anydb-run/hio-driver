# hio_linux_sys

Osnova izključno za Linux sistemskih primitivov hio runtimesa, ki jo skupno uporabljata ozadje `io_uring` z dokončanjem in ozadje `epoll` s pripravljenostjo: raziskava topologije, monotono uriranje, jedrski TLS, množično raziskovanje imenikov, izpeljavanje procesov, anonimen skupni pomnilnik, signalni motor ter opazovanje datotek in procesov s pomočjo `inotify` in `pidfd`.

Ozadji dveh Linux imata različna mehanizma dokončanja, a ležeči sistemski klici so skoraj enaki. Zbiranje teh primitivov na enem mestu omogoči ozadjem, da ohrani samo zanko dogodkov in vezavo pogodb, jedrske razlike pa izražajo `cfg` in vrzelna ograjenost.

## Glavne lastnosti

- Topologija se prebere enkratno: `probe_cpu_li` prebere le afinitetno masko, ki jo poroča jedro, in lastnosti sysfs, omejitvi kontejnerskega cpuset in `taskset` delujejo naravno; velika in majhna jedra, NUMA vozli ter SMT skupine enega jedra se razrešijo skupaj, `LinuxTopo` in `LinuxClock` neposredno ujemata `Topology` in `Clock`.
- Pripetanje z jedrom in uriranje sta ločena: `pin_current` nastavi afinitetno masko in strategijo pomnilnika, `confine_current` omezi navoj na skupino CPU in ohrani fleksibilnost razporejanja, `pin_verify` preveri, ali je tekoči navoj pripet izključno na ciljni CPU, `mono_now_ns` prebere nanosekunde `CLOCK_MONOTONIC`.
- Izvirno preslikavo jedrskega TLS v jedrni ABI: struktura `TlsCryptoInfo` in tri strukture ključev zapisov so po `linux/tls.h` razporejene bajt za bajtom; velikost, poravnava in premike preverjajo trditve na času prevajanja, bajti ključev pa se ob uničenju z ničlami prek `volatile` zapisa. `probe_kernel_tls` enkrat v procesu predpomni rezultat zaznavanja; `install_ktls_stream` zavrne ne-potokovito ročico in posreduje klicu `install_ktls_key`, uspešno pa poskuša omogočiti `TLS_TX_ZEROCOPY` (jedro `TLS_TX_ZEROCOPY_RO`, 5.19+) in `TLS_RX_EXPECT_NO_PAD` (6.0+); zavrnitev na starejšem jedru ne vpliva na namestitev.
- Procesni signalni motor: `sigaction` obdelovalec samo poviša nezaklenjen generacijski števec in zapiše v registrirani budilni deskriptor; `LinuxSignalState` po generaciji zaklene oddajo v čakalni bit, namestitev `0 -> 1` in povrnitev `1 -> 0` si delita en procesni postopek.
- Enoprehodno brskanje po imenikih: `read_dir_bulk` v zanki klicanja `getdents64` na eni deskriptorji imenika; vsak vnos dopolni s `statx` na istem deskriptorju, na starejšem jedru pa se preklopi na `fstatat`; vmesni pomnilnik za serije se ponovno uporablja v niti in se dodeli ter izniči le ob prvem klicu. `volume_info` s `statfs` in `FS_IOC_GETFLAGS` ugotovi razpoložljiv prostor ter srtanje velikih in majhnih črk.
- Izpeljavanje procesov brez tekmovanja: iskanje poti, združevanje okolja, kodiranje parametrov, preverjanje dedovanih deskriptorjev in povezovanje standardnih tokov se izvede pred `fork`; podproces klice le sistemske klice varne pred asinhronimi signali, neuspeh `execve` se povrne prek cevi napake close-on-exec in podproces se pobere.
- Zaprt anonimen skupni pomnilnik: `shm_create` dodeli s `memfd_create` in zapre s `F_SEAL_SHRINK`, da se izogne naslovnim sporem in ostankom ob sesutju v `/dev/shm`; `shm_from_raw` pred prevzemom lastništva preveri veljavnost deskriptorja.
- Slišanje z enim deskriptorjem: `LinuxDirWatch` drži samo en neblokirajoč deskriptor `inotify` in eno jedrsko oznako opazovanja, imena dogodkov pa se razčlenjujejo po izvornih bajtah; `open_pidfd` in `reap_pidfd` z `pidfd` čakata na izhod podprocesov, na starejših jedrih pa se odstopa na `waitpid`. Več čakanj na istem ročaju se registrira ločeno, preklic pa odpravi le to registracijo; če predaja vodilne vloge izpraševanja še ni dokončana, se po registriranih žetonih preda naslednjemu živemu čakalcu.

## Vrzelna ograjenost

| Ime vrzele | Povezani vklop | Nove zmogljivosti |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Privzeto prazne značilnosti | Ni              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) in modul `topo` (topologija, vezanje na jedra, `parse_cpu_list`, monotonična ura) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls`    | Ni               | Modul `ktls`: konstante `SOL_TLS`, `TCP_ULP`, `TLS_*`, strukture ključev zapisov, `probe_kernel_tls`, `install_ktls_stream` in `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` in ponovno izvožena `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Za tarče, ki niso Linux, se ne prevede noben modul; paket crate je kljub temu mogoče normalno zgraditi, kar omogoča preverjanje rezov celotnega delovnega prostora.

## Razporeditev datotek

- `src/lib.rs`: organizacija modulov in vrzelna ograjenost.
- `src/topo.rs`: maske sorodnosti, razčlenjevanje velikih in majhnih jeder ter NUMA iz sysfs, vezanje na jedra, enoprehodni `parse_cpu_list` brez dodeljevanja pomnilnika, trenutna CPU, `LinuxTopo`, `LinuxClock` in `mono_now_ns`.
- `src/eventfd.rs`: ustvarjanje in praznjenje skupnega budilnega števca za oba Linux ozadja.
- `src/volume.rs`: detekcija blokovske geometrije zavoja in prepogibanja velikosti črk, skupno za množično raziskovanje imenikov in posnetek namestitev.
- `src/ktls.rs`: jedrske konstante TLS, strukture ključev zapisov, `probe_kernel_tls`, `install_ktls_stream` in `install_ktls_key` (značilnost `ktls`).
- `src/signal.rs`: `sigaction` obdelovalec, sloti za budilni deskriptor, procesni registrirnik in ročaji za signale (vrzela `signal`).
- `src/fs_bulk.rs`: množično raziskovanje z `getdents64` in kovarni podatki `statx` (vrzela `fs`).
- `src/proc.rs`: izpeljavanje z `fork`/`execve` brez tekmovanja, bel seznam deskriptorjev in oddaja signalov (vrzela `proc`).
- `src/shm.rs`: dodelitev, uvoz in mapiranje zapretega skupnega pomnilnika `memfd` (vrzela `shm`).
- `src/watch.rs`: spremljanje imenika z `inotify`, čakanje na izhod procesa s `pidfd` in maska za anketiranje surovih deskriptorjev (funkcionalnost `watch`); `drive_dir_watch`, `wait_proc_exit` in `wait_raw_fd` združujejo preostale razlike v čakalnih tokovih med obema Linux zaledjema.
- `src/mount.rs`: posnetek `/proc/self/mountinfo`, urejena razlika in sledenje namestitvam z `LinuxMountWatch` (značilnost `watch`).

## Uporaba in vmesnik

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Vrne le logična jedra, ki jih dovoli jedrska afinitetna maska; omejitvi kontejnerskega cpuset in taskset delujejo naravno.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Pripete tekoči navoj in preveri s ponovnim prebiranjem.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotono uriranje v nanosekundah, izhodišče poljubno, primerljive le s branji iste ure.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologija in uriranje

`probe_cpu_li` vrne dovoljena logična jedra; `LinuxTopo` in `LinuxClock` ujemata `Topology` oziroma `Clock`. `pin_current` pripete navoj, `confine_current` omezi navoj na skupino jedri in ohrani fleksibilnost razporejanja, `pin_verify` preveri s ponovnim prebiranjem.

### Jedrski TLS

`TlsCryptoInfo` ter ključi za oddajanje in sprejemanje zapisov so razporejeni po `linux/tls.h`; `probe_kernel_tls` enkrat predpomni rezultat zaznavanja, `install_ktls_stream` najprej preveri potokovito ročico, nato pa `install_ktls_key` na gnezdu namesti ključ.

### Opazovanje imenikov in procesov

`LinuxDirWatch::open` ustvari opazovanje `inotify`, `drain_event_li` pa dogodke razčlenjuje po izvornih bajtah; `open_pidfd` in `reap_pidfd` čakata na izhod podprocesov, na starejših jedrih pa se odstopa na `waitpid`. Ko se zapre ročaj, ki trenutno izprašuje skupni deskriptor, ta prejme prebujenje in vrne stanje zaprtja; odjava jedrskega opazovanja poteka pred vsemi povratnimi klici prebujenja, ponovno odprto opazovanje iste poti v povratnem klicu pa ostane veljavno.

### Skupni pomnilnik

`shm_create` dodeli s `memfd_create` in zapre s `F_SEAL_SHRINK`, `shm_from_raw` pred prevzemom deskriptorja preveri veljavnost.
