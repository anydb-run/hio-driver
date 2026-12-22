# hio_linux_sys

hio izpildes vides Linux specifiskās sistēmas primitīvu pamatne, ko kopīgi lieto `io_uring` pabeigšanas veida aizmure un `epoll` gatavības veida aizmure: topoloģijas izmeklēšana, monotons pulkstenis, kodola TLS, katalogu kopēja skenēšana, procesu atvasināšana, anonīma koplietojamā atmiņa, signālu dzinējs, kā arī uz `inotify` un `pidfd` balstīta failu un procesu novērošana.

Aba Linux aizmuru pabeigšanas mehānismi atšķiras, bet zem esošie sistēmas izsaukumi ir gandrīz identiski. Šīs primitīvas tiek centralizētas vienā vietā, aizmure saglabā tikai notikumu apli un kontrakta saistīšanu, kodola atšķirības izsaka ar `cfg` un īpašumu vārtiem.

## Galvenās īpašības

- Topoloģiju nolasiet vienā kārtā: `probe_cpu_li` lasa tikai kodola ziņoto afinitātes masku un sysfs atribūtus, konteinera cpuset un `taskset` ierobežojumi darbojas dabiski; lielo un mazo kodolu, NUMA mezglu un SMT brāļu grupu parsēšana notiek kopā, `LinuxTopo` un `LinuxClock` tieši realizē `Topology` un `Clock`.
- Kodolu piesaiste un pulkstenis atdalīti: `pin_current` iestata afinitātes masku un atmiņas politiku, `confine_current` ierobežo vīteni uz CPU grupas, saglabājot plānošanas elastību, `pin_verify` pārbauda, vai pašreizējā vītene ir piesaistīta tikai mērķa CPU, `mono_now_ns` nolasīt `CLOCK_MONOTONIC` nanosekundēs.
- Kodola TLS tiešām atspoguļo kodola ABI: `TlsCryptoInfo` un trīs pierakstu atslēgu struktūras ir izvietotas baitu pa baitam saskaņā ar `linux/tls.h`; izmērs, izlīdzinājums un nobīdes tiek pārbaudīti ar kompilācijas laika apgalvojumiem, bet atslēgu baiti tiek izdzēsti, izmantojot `volatile` rakstīšanu, destrukcijas laikā. `probe_kernel_tls` procesā vienreiz kešglabā izpētes rezultātu; `install_ktls_stream` noraida nepplūsmas rokturus un pēc tam nodošanu veic `install_ktls_key`; veiksmes gadījumā tiek mēģināts iekļaut `TLS_TX_ZEROCOPY` (kodola `TLS_TX_ZEROCOPY_RO`, 5.19+) un `TLS_RX_EXPECT_NO_PAD` (6.0+); vecāka kodola noraidījums neietekmē instalēšanu.
- Procesa līmeņa signālu dzinējs: `sigaction` apkalpotājs tikai palielina bez slēdzene paaudžu skaitītāju un ieraksta reģistrētajā pamodināšanas deskriptorā; `LinuxSignalState` pēc paaudzes fiksē piegādi gaidīšanas bitā, `0 -> 1` uzstādīšana un `1 -> 0` atjaunošana koplieto vienu procesa apstrādi.
- Vienas kārtas direktoriju skenēšana: `read_dir_bulk` cikliski izsauc `getdents64` vienā direktorijas deskriptorā, un katra ieraksta metadatus papildina, izmantojot `statx` to pašā deskriptorā; vecākiem kodoliem tiek izmantots `fstatat`. Partiju buferi tiek atkārtoti izmantoti, balstoties uz pavediena lokālajiem resursiem, un tiek allokēti un iztīrīti tikai pirmajā reizē. `volume_info` noteikšanai izmanto `statfs` un `FS_IOC_GETFLAGS`, lai noteiktu vietu un lielo/mazo burtu salokīšanu.
- Bez sacensībām procesu atvasināšana: ceļa meklēšana, vides apvienošana, argumentu kodēšana, pārmantoto deskriptoru validācija un standarta plūsmu savienošana pabeigta pirms `fork`; meitas process izmanto tikai asinhroni signālam drošus sistēmas izsaukumus, `execve` kļūda tiek nodota caur close-on-exec kļūdu cauruli un meitas process tiek atgūts.
- Aizslēgta anonīma koplietojamā atmiņa: `shm_create` piešķir ar `memfd_create` un aizslēdz ar `F_SEAL_SHRINK`, izvārs no `/dev/shm` nosaukumu konfliktiem un krāšas atlikumiem; `shm_from_raw` pirms apmaiņas tiesību pieņemšanas vispirms pārbauda deskriptora derīgumu.
- Klausīšanās ar vienu descriptoru: `LinuxDirWatch` uztur tikai vienu nebloķējošu `inotify` descriptoru un vienu kodola watch identifikatoru; notikumu nosaukumi tiek interpretēti kā oriģinālie baji; `open_pidfd` un `reap_pidfd` izmanto `pidfd`, lai gaidītu bērna procesa beigu, vecākos kodolos atgriežoties pie `waitpid`. Vairākas gaidīšanas uz viena roktura tiek reģistrētas atsevišķi; atcelšana noņem tikai šo konkrēto reģistrāciju; ja apsekošanas vadības nodošana nav pabeigta, vadība saskaņā ar reģistrēto žetonu tiek nodota nākamajam dzīvajam gaidītājam.

## Īpašumu vārti

| Īpašuma nosaukums    | Kopā ieslēgti         | Jaunā funkcionalitāte                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Noklusējuma tukšas funkcijas | Nav              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) un `topo` modulis (topoloģija, kodolu piesaiste, `parse_cpu_list`, monotons pulkstenis) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Nav               | `ktls` modulis: `SOL_TLS`, `TCP_ULP`, `TLS_*` konstantes, pierakstu atslēgu struktūras, `probe_kernel_tls`, `install_ktls_stream` un `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` un atkārtoti eksportētais `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Ne-Linux mērķiem neviens modulis netiek kompilēts; crate joprojām var tikt normāli uzbūvēts, lai atvieglotu visa darba telpas šķēlu pārbaudi.

## Failu izkārtojums

- `src/lib.rs`: moduļu organizācija un īpašumu vārti.
- `src/topo.rs`: afinitātes maskas, sysfs lielo un mazo kodolu un NUMA analīze, kodolu piesaiste, vienas pārejas nulles atmiņas piešķieršanas `parse_cpu_list`, pašreizējais CPU, `LinuxTopo`, `LinuxClock` un `mono_now_ns`.
- `src/eventfd.rs`: abu Linux aizmuru kopīgais pamodināšanas skaitītāja izveidošana un iztukošana.
- `src/volume.rs`: apjoma bloku ģeometrija un lielo/mazo burtu apvienošanas izmeklēšana, kopīgs bulk kataloga skenēšanai un pievienošanas momentuzņēmumiem.
- `src/ktls.rs`: kodola TLS konstantes, ierakstu atslēgu struktūras, `probe_kernel_tls`, `install_ktls_stream` un `install_ktls_key` (`ktls` funkcionalitāte).
- `src/signal.rs`: `sigaction` apkalpotājs, pamodināšanas deskriptora sloti, procesa līmeņa reģistrs un signālu rokturi (`signal` īpašums).
- `src/fs_bulk.rs`: `getdents64` kopēja skenēšana un `statx` metadati (`fs` īpašums).
- `src/proc.rs`: bez sacensībām `fork`/`execve` atvasināšana, deskriptoru baltā saraksta un signālu piegāde (`proc` īpašums).
- `src/shm.rs`: `memfd` aizslēgtas koplietotās atmiņas piešķiršana, importēšana un kartēšana (`shm` īpašums).
- `src/watch.rs`: `inotify` direktoriju novērošana, `pidfd` procesa iziešanas gaidīšana un neapstrādātu deskriptoru aptaujas maska (`watch` iespēja); `drive_dir_watch`, `wait_proc_exit` un `wait_raw_fd` apkopo vienīgās atlikušās gaidīšanas plūsmas atšķirības starp divām Linux aizmugurēm.
- `src/mount.rs`: `/proc/self/mountinfo` momentuzņēmums, sakārtota starpība un `LinuxMountWatch` montēšanas uzraudzība (`watch` funkcionalitāte).

## Lietošana un saskarne

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Atgriež tikai kodola afinitātes maskas atļautos loģiskos kodolus, konteinera cpuset un taskset darbojas dabiski.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Piesaista pašreizējo vīteni un izlasa atpakaļ pārbaudei.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotons nanosekundu pulkstenis, sākotnējais punkts brīvs, salīdzināms tikai ar tā paša pulksteņa nolasījumiem.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topoloģija un pulkstenis

`probe_cpu_li` atgriež atļautos loģiskos kodolus; `LinuxTopo` un `LinuxClock` atbilstoši realizē `Topology` un `Clock`. `pin_current` piesaista vīteni, `confine_current` ierobežo vīteni uz kodolu grupas, saglabājot plānošanas elastību, `pin_verify` izlasa atpakaļ pārbaudei.

### Kodola TLS

`TlsCryptoInfo` un sūta/saņem ierakstu atslēgas ir izvietotas saskaņā ar `linux/tls.h` izkārtojumu; `probe_kernel_tls` kešatmiņā saglabā vienas izmeklēšanas rezultātu, `install_ktls_stream` vispirms pārbauda straumes rokturi, pēc tam `install_ktls_key` instalē atslēgu uz ligzdas.

### Katalogu un procesu novērošana

`LinuxDirWatch::open` izveido `inotify` klausīšanos, bet `drain_event_li` interpretē notikumus kā oriģinālos baji; `open_pidfd` un `reap_pidfd` gaida bērna procesa beigu, vecākos kodolos atgriežoties pie `waitpid`. Ja tiek aizvērts rokturis, kas pašlaik apseko kopīgo descriptoru, tas saņem modinājumu un atgriež aizvēršanas stāvokli; kodola klausīšanās atcelšana notiek pirms jebkura modinājuma atgriezeniskā izsaukuma, un tajā atkārtota tās pašas ceļzīles klausīšanās saglabājas spēkā.

### Koplietojamā atmiņa

`shm_create` piešķir ar `memfd_create` un aizslēdz ar `F_SEAL_SHRINK`, `shm_from_raw` pirms deskriptora pieņemšanas vispirms pārbauda derīgumu.
