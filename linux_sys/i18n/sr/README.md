# hio_linux_sys

Temelj Linux-specifičnih sistemskih primitiva hio runtime-a, zajednički korišćen od `io_uring` completion-tipa i `epoll` readiness-tipa backend-a: otkrivanje topologije, monotonin sat, kernel TLS, batch skeniranje direktorijuma, izvođenje procesa, anonimna deljena memorija, signalni mehanizam, kao i praćenje datoteka i procesa preko `inotify` i `pidfd`.

Dva Linux backend-a imaju različite mehanizme završavanja, ali podnožni sistemski pozivi su gotovo identični. Ovi primitivi su centralizovani na jednom mestu, a backend-i zadržavaju samo event loop i vezivanje ugovora; kernel razlike se izražavaju kroz `cfg` i feature gate-ove.

## Osnovne osobine

- Topologija se jednom pročita: `probe_cpu_li` čita samo afinitet maske i sysfs atribute koje je prijavilo jedro; cpuset kontejnera i `taskset` ograničenja prirodnim putem važe; veliki i mali jezgri, NUMA čvorovi i SMT istog jezgra se analiziraju zajedno, `LinuxTopo` i `LinuxClock` direktno implementiraju `Topology` i `Clock`.
- Povezivanje jezgri i sat odvojeni su: `pin_current` postavlja afinitet maske i memoriju politiku, `confine_current` ograničava thread na skup CPU-a i zadržava raspoređivačku fleksibilnost, `pin_verify` proverava da li je trenutni thread vezan samo za ciljno CPU, `mono_now_ns` čita `CLOCK_MONOTONIC` nanosekunde.
- TLS на језгрном нивоу директно претвара језгарни ABI: `TlsCryptoInfo` и три структуре кључева записа распоређене су бајт по бајт према `linux/tls.h`, а величина, поравнање и померај проверавају се асерцијама у фази компајлирања; бајтови кључа се обришу `volatile` укомбинованим записима током деструкције. `probe_kernel_tls` једном кешира резултат детекције унутар процеса; `install_ktls_stream` одбија неструјне дескрипторе, а затим прослеђује рад `install_ktls_key`; после успона се покушава омогућити `TLS_TX_ZEROCOPY` (језгарно `TLS_TX_ZEROCOPY_RO`, 5.19+) и `TLS_RX_EXPECT_NO_PAD` (6.0+); одбијање на старијим језгрима не утиче на инсталацију.
- Procesni signalni mehanizam: `sigaction` handler samo inkrementeše bezblovni generacijski brojač i piše u registrovani buđenje deskriptor; `LinuxSignalState` po generaciji latching-uje isporuku u bitove na čekanju, `0 -> 1` instaliranje i `1 -> 0` vraćanje dele isti procesni tretman.
- Скенирање директоријума у једном пролазу: `read_dir_bulk` циклусно позива `getdents64` на једном дескриптору директоријума; за сваки унос метаподаци се допуњавају помоћу `statx` на истом дескриптору, а на старијим језгрима враћа се на `fstatat`. Пуфер за групе поново се користи на нивоу нити и алоцира се и обришава само први пут. `volume_info` користи `statfs` и `FS_IOC_GETFLAGS` за одређивање расположивог простора и слагања великих/малих слова.
- Bez-race izvođenje procesa: pretraga putanje, spajanje okruženja, kodiranje argumenata, validacija nasleđenih deskriptora i spajanje standardnih tokova završeno pre `fork`; podproces ide samo asinhrono signalno sigurnim sistemskim pozivima, neuspeh `execve`-a se vraća kroz close-on-exec grešku cev i podproces se reciklira.
- Zapečaćena anonimna deljena memorija: `shm_create` koristi `memfd_create` za alokaciju i zapečaćuje sa `F_SEAL_SHRINK`, izbegavši imenske konflikte na `/dev/shm` i reziduale nakon kršenja; `shm_from_raw` proverava validnost deskriptora pre preuzimanja vlasništva.
- Посматрање једног дескриптора: `LinuxDirWatch` чува само један неблокирајући `inotify` дескриптор и један идентификатор језгарског посматрача; имена догађаја анализирају се као изворни бајтови. `open_pidfd` и `reap_pidfd` чекају завршетак подпроцеса преко `pidfd`; на старијим језгрима враћа се на `waitpid`. Више чекања на истом руки региструју се засебно, а отказивање поништава само тренутну регистрацију; док се пренос вођства избором не заврши, регистровани токени прослеђују се следећем активном чекајућем.

## Feature gate-ovi

| Ime feature-a    | Povezano uključuje         | Dodate mogućnosti                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Подразумевана празna карактеристика | Нема | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) и модул `topo` (топологија, везивање за језгро, `parse_cpu_list`, монотоно време) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Нема | Модул `ktls`: константе `SOL_TLS`, `TCP_ULP`, `TLS_*`, структуре кључева записа, `probe_kernel_tls`, `install_ktls_stream` и `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` и поново извезена `POSIX_SUPPORTED` |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

За не-Linux циљеве не компајлира се ниједан модул, али се crate и даље може нормално изградити, што олакшава проверу преко свих делова радног простора.

## Raspored datoteka

- `src/lib.rs`: organizacija modula i feature gate-ovi.
- `src/topo.rs`: маске афинитета, парсирање великих/малих језгара и NUMA-е из sysfs-а, везивање за језгро, `parse_cpu_list` без алокације у једном пролазу, тренутни CPU, `LinuxTopo`, `LinuxClock` и `mono_now_ns`.
- `src/eventfd.rs`: kreiranje i pražnjenje buđenja brojača zajedničkog za dva Linux backend-a.
- `src/volume.rs`: volumen blok geometrija i detekcija malih/velikih slova, zajednički za batch skeniranje direktorijuma i snapshot montiranih sistema.
- `src/ktls.rs`: константе TLS-а на језгрном нивоу, структуре кључева записа, `probe_kernel_tls`, `install_ktls_stream` и `install_ktls_key` (карактеристика `ktls`).
- `src/signal.rs`: `sigaction` handler, slot za buđenje deskriptora, procesni registar i signalni handle (`signal` feature).
- `src/fs_bulk.rs`: `getdents64` batch skeniranje i `statx` metapodaci (`fs` feature).
- `src/proc.rs`: bez-race `fork`/`execve` izvođenje, beleza lista deskriptora i signalna isporuka (`proc` feature).
- `src/shm.rs`: `memfd` zapečaćena deljena memorija – alokacija, import i mapiranje (`shm` feature).
- `src/watch.rs`: `inotify` надгледање директоријума, `pidfd` чекање на излазак процеса и маска анкетирања сирових дескриптора (`watch` карактеристика); `drive_dir_watch`, `wait_proc_exit` и `wait_raw_fd` обједињују преостале разлике у токовима чекања између два Linux бекенда.
- `src/mount.rs`: снимак датотеке `/proc/self/mountinfo`, сортиране разлике и посматрање монтирања помоћу `LinuxMountWatch` (карактеристика `watch`).

## Korišćenje i interfejs

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Vraća samo logičke jezgre koje dozvoljava kernel afinitet maska; cpuset kontejnera i taskset prirodno važe.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Vezuje trenutni thread i čita nazad za proveru.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotonin nanosekundni sat, polazna tačka proizvoljna, poredi se samo sa čitanjima istog sata.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologija i sat

`probe_cpu_li` vraća dozvoljene logičke jezgre; `LinuxTopo` i `LinuxClock` implementiraju `Topology` i `Clock` odvojeno. `pin_current` vezuje thread, `confine_current` ograničava thread na skup jezgri i zadržava raspoređivačku fleksibilnost, `pin_verify` čita nazad za proveru.

### Kernel TLS

`TlsCryptoInfo` и кључеви за слање/примање записа распоређени су према `linux/tls.h`; `probe_kernel_tls` једном кешира резултат детекције, `install_ktls_stream` најпре проверава да ли је дескриптор струјни, а затим `install_ktls_key` инсталира кључ на сокету.

### Praćenje direktorijuma i procesa

`LinuxDirWatch::open` креира `inotify` посматрање; `drain_event_li` анализира догађаје као изворне бајтове. `open_pidfd` и `reap_pidfd` чекају завршетак подпроцеса; на старијим језгрима враћа се на `waitpid`. Руh који тренутно учествује у изборном гласању за заједнички дескриптор добија подстицај и враћа стање затварања када се затвори; поништавање језгарског посматрања врши се пре било ког повратног позива за подстицај, а поновно отварање посматрања истог пута унутар повратног позива одржава његову ваљаност.

### Deljena memorija

`shm_create` koristi `memfd_create` za alokaciju i zapečaćuje sa `F_SEAL_SHRINK`, `shm_from_raw` proverava validnost deskriptora pre preuzimanja.
