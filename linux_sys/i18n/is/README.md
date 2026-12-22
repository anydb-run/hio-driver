# hio_linux_sys

Linux-eiginlegur kerfisfrumstilla grunnur fyrir hio-vélrann, sem bæði `io_uring`-lokunarhálfur og `epoll`-klærðisshálfur deila: netfrumgerðargreining, einbeint klukka, kjarnat TLS, rýmissköpun, ferlisfæðing, ónefnd samdeilt minni, merkjahreyfl, og skjal- og ferlisvarðskipti byggð á `inotify` og `pidfd`.

Lokunarvirkni tveggja Linux-hálfa er ólík, en kerfisgögnin undir eru nær eins. Þessar frumstillur eru samfelldar á einum stað, hálfarnir halda aðeins atburðahringum og samningsbókum, og kjarnamunur er táknaður með `cfg` og eiginleikasíun.

## Grunnatriði

- Netfrumgerð lesin í einu: `probe_cpu_li` les aðeins samstöðumasku og sysfs-eiginleika sem kjarninn tilkennir, íbúðar cpuset- og `taskset`-takmarkanir gilda sjálfkrafa; stór- og lítilkjarnar, NUMA-nútur og SMT-kjarnahópar greindir í einu, `LinuxTopo` og `LinuxClock` gilda beint sem `Topology` og `Clock`.
- Kjarnabinding og klukka aðskilin: `pin_current` stillir samstöðumasku og minnisstefnu, `confine_current` takmarkar þráð í kjarnaás og kemur við stjórnþreifimögnun, `pin_verify` athvarpar hvort núverandi þráð sé aðeins bundinn við markkjarna, `mono_now_ns` les `CLOCK_MONOTONIC` í nánósekúndum.
- Innbyggju-TLS er beint myndað yfir á ABI innbyggjans: `TlsCryptoInfo` og þrjár gerðir skráarlykilmóta eru raðaðar byte fyrir byte samkvæmt `linux/tls.h`; stærð, samröðun og fjarlægð eru staðfest með staðfestingum á þýðingartíma, og lykilmörkin eru núlluð með `volatile` skrifti við eyðingu. `probe_kernel_tls` geymir niðurstöður athugunar einu sinni í ferlinu; `install_ktls_stream` hafnar handföngum sem ekki eru streymisbundin og sendir þau til `install_ktls_key`, og ef það tekst er reynt að virkja `TLS_TX_ZEROCOPY` (innbyggja `TLS_TX_ZEROCOPY_RO`, 5.19+) og `TLS_RX_EXPECT_NO_PAD` (6.0+); að eldri innbyggjur hafni þessu hefur engin áhrif á uppsetninguna.
- Ferlismerkjahreyfl: `sigaction`-vistunari eykur aðeins án skrunings aldarfjölda og skrefar inn á skráðan vekjarás; `LinuxSignalState` festur skipun í biðstæðu samkvæmt aldri, `0 -> 1` setning og `1 -> 0` endurkjöfun deila einni ferlisvistun.
- Einaferðar skráasafnaskönnun: `read_dir_bulk` fer í hlið með `getdents64` á einu skráasafnsvísir, hver innslóð notar `statx` á sama vísir til að fylla út lýsigögn; á eldri kjarnum er farið yfir í `fstatat`. Hópmörk er endurnýtt þræðisérstaklega og aðeins úthlutað og núllsett við fyrstu notkun. `volume_info` notar `statfs` og `FS_IOC_GETFLAGS` til að ákvarða pláss og há/letustafa aðskilnað.
- Kamplaus ferlisfæðing: gögnaleit, umhverfissamruni, stillingakóðun, skilingsátta skýring og stöðlstraumursetning lokið áður en `fork`; undirferli notar aðeins ótímabundnar merkjauðkennar sem kerfisgögn, `execve` mistók skrefar aftur með slótt-á-virkjun villu pípu og undirferli er sótt.
- Innlokkuð ónefnd samdeilt minni: `shm_create` skrefar með `memfd_create` og lokar með `F_SEAL_SHRINK`, kemur í veg fyrir `/dev/shm` nafnkipp og hvorkaup; `shm_from_raw` skoðar ása gildni áður en eign tekur við.
- Eftirlit með einum lýsara: `LinuxDirWatch` heldur aðeins einum óhindrandi `inotify`-lýsara og einu eftirlitsauðkenni kjarnans; atburðarnöfn eru greind sem upprunalegir baitar. `open_pidfd` og `reap_pidfd` nota `pidfd` til að bíða eftir að undirferli hætti; á eldri kjörnum er `waitpid` notað sem staðgengi. Fjölmörg bið á sama handfönginu skrást hver fyrir sig; afnám eyðir aðeins þessari skráningu. Ef skipting um leiðtoga við könnun er ókláruð er umboðið sent til næsta virka biðanda samkvæmt skráðum auðkenni.

## Eiginleikasíun

| Eiginleikasafn    | Samtengt virkjað         | Nýjir getur                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Sjálfgefnir tómir eiginleikar | Engir              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) og `topo`-eining (kerfisskipulag, kjarnabinding, `parse_cpu_list`, aukandi klukka) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Engir               | `ktls`-eining: `SOL_TLS`, `TCP_ULP`, `TLS_*`-fastar, skrárlyklagerð, `probe_kernel_tls`, `install_ktls_stream` og `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` og endurútflutt `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Á fyrirsökum sem ekki eru Linux eru engar einingar þýddar inn, en crate getur samt smíðast eðlilega, sem auðveldar skiptingarathugun á öllu vinnusvæðinu.

## Skjalauppsetning

- `src/lib.rs`: Einingskipan og eiginleikasíun.
- `src/topo.rs`: tengslumáskur, greining á stórum og smáum kjörnum í sysfs og NUMA, kjarnabinding, `parse_cpu_list` í einni ferð án úthlutana, núverandi CPU, `LinuxTopo`, `LinuxClock` og `mono_now_ns`.
- `src/eventfd.rs`: Vekjaratalskrefa og hreinsun sem bæði Linux-hálfur deila.
- `src/volume.rs`: Rýmis blokkfrumgerð og háls/læg skiptingarvottun, sameiginlegt rýmissköpun og festmynd.
- `src/ktls.rs`: fastar fyrir TLS hjá kjarnanum, skrárlyklaöðull, `probe_kernel_tls`, `install_ktls_stream` og `install_ktls_key` (`ktls`-eiginleikinn).
- `src/signal.rs`: `sigaction`-vistunari, vekjaáslóðir, ferlisskrá og merkagripir (`signal` eiginleiki).
- `src/fs_bulk.rs`: `getdents64` mælski skoðun og `statx` lýsigögn (`fs` eiginleiki).
- `src/proc.rs`: Kamplaus `fork`/`execve` fæðing, skilingsátta hvíttlær og merkipóst (`proc` eiginleiki).
- `src/shm.rs`: `memfd` innlokuð samdeilt minni: skref, innflutning og varpa (`shm` eiginleiki).
- `src/watch.rs`: `inotify` möppuvöktun, `pidfd` bið eftir að ferli hætti og pollunarmaska fyrir hráa skráarlykla (`watch` eiginleiki); `drive_dir_watch`, `wait_proc_exit` og `wait_raw_fd` sameina þann mismun sem eftir er á biðflæði tveggja Linux bakenda.
- `src/mount.rs`: skotmynd af `/proc/self/mountinfo`, röðuð mismunagreining og `LinuxMountWatch` eftirlit á festingum (`watch`-eiginleikinn).

## Notkun og skynslóð

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Aðeins skrifar heim eiginlegum kjarnum sem kjarnasamstöðumaskur leyfir; íbúðar cpuset og taskset gilda sjálfkrafa.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Binda núverandi þráð og endurlauma til staðfestingar.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Einbeint nánósekúnduklukka, uppruni hvern sem er, aðeins samanburðar við sömu klukku lesningu.
  let _now = mono_now_ns();
  Ok(())
}
```

### Netfrumgerð og klukka

`probe_cpu_li` skrefar heim leyfða eiginlegum kjarna; `LinuxTopo` og `LinuxClock` gilda sem `Topology` og `Clock`. `pin_current` bindur þráð, `confine_current` takmarkar þráð í kjarnaás og kemur við stjórnþreifimögnun, `pin_verify` endurlaumar til staðfestingar.

### Kjarnat TLS

`TlsCryptoInfo` og sendingar- og móttökulyklar skráa eftir skipulagi `linux/tls.h`; `probe_kernel_tls` gleytur niðurstöðu einnar könnunar, `install_ktls_stream` sannreynir fyrst streymisvísi og `install_ktls_key` setur síðan lykilinn á tengið.

### Rými- og ferlisvarðskipti

`LinuxDirWatch::open` býr til `inotify`-eftirlit og `drain_event_li` greinir atburði sem upprunalega baita; `open_pidfd` og `reap_pidfd` bíða eftir að undirferli hætti, á eldri kjörnum er `waitpid` notað sem staðgengi. Handföng sem eru að kanna sameiginlegan lýsara fá vöktunarskeyti og skila lokunarástandi þegar þau eru lokuð; afnám eftirlits hjá kjarnanum fer fram á undan öllum vöktunarárósum, og endurupphaf eftirlits á sömu slóð innan árórsins heldur því virku.

### Samdeilt minni

`shm_create` skrefar með `memfd_create` og lokar með `F_SEAL_SHRINK`, `shm_from_raw` staðfestir ása gildni áður en eign tekur við.
