# hio_linux_sys

Warstwa prymityw systemowych Linux dedykowana runtime hio, współdzielona przez backend oparty na ukończeniach `io_uring` i backend oparty na gotowości `epoll`: wykrywanie topologii, monotonny zegar, jądrowy TLS, zbiorcze skanowanie katalogów, odpisywanie procesów, anonimowa pamięć współdzielona, mechanizm sygnałów oraz monitorowanie plików i procesów oparte na `inotify` i `pidfd`.

Dwa backendy Linux różnią się mechanizmem ukończeń, ale leżące pod spodem wywołania systemowe są niemal identyczne. Prymitywy te są scentralizowane w jednym miejscu; backendy zachowują jedynie pętlę zdarzeń i wiązanie kontraktu, a różnice w jądrze wyrażone są przez `cfg` i bramkowanie funkcji.

## Główne cechy

- Topologia odczytywana w jednej operacji: `probe_cpu_li` pobiera wyłącznie maskę afinity zgłoszoną przez jądro oraz atrybuty sysfs; ograniczenia cpuset kontenera i `taskset` działają naturalnie; rdzenie dużej i małej mocy, węzły NUMA i grupy SMT są analizowane łącznie, `LinuxTopo` i `LinuxClock` bezpośrednio implementują `Topology` i `Clock`.
- Przywiązywanie do rdzeni i zegar rozdzielone: `pin_current` ustawia maskę afinity i strategię pamięci, `confine_current` ogranicza wątek do zestawu CPU z zachowaniem elastyczności harmonogramowania, `pin_verify` weryfikuje, czy bieżący wątek jest przypięty wyłącznie do docelowych CPU, `mono_now_ns` odczytuje nanosekundy z `CLOCK_MONOTONIC`.
- Bezpośrednie odwzorowanie TLS w jądrze na ABI jądra: struktury `TlsCryptoInfo` i trzy struktury kluczy rekordów są rozmieszczone bajt po bajcie zgodnie z `linux/tls.h`, a ich rozmiary, wyrównanie i przesunięcia są weryfikowane przez asercje w czasie kompilacji; bajty kluczy są wyzerowywane za pomocą zapisu typu `volatile` podczas destrukcji. `probe_kernel_tls` buforuje wyniki sondowania raz na proces; `install_ktls_stream` odrzuca deskryptory niebędące strumieniami, a następnie przekazuje wywołanie do `install_ktls_key`. Po powodzeniu próbuje włączyć `TLS_TX_ZEROCOPY` (w jądrze `TLS_TX_ZEROCOPY_RO`, od wersji 5.19) oraz `TLS_RX_EXPECT_NO_PAD` (od wersji 6.0); odmowa w starszych jądrach nie wpływa na instalację.
- Mechanizm sygnałów na poziomie procesu: obsługa `sigaction` jedynie zwiększa bezryglowy licznik generacji i zapisuje do zarejestrowanego deskryptora pobudzenia; `LinuxSignalState` wedle generacji zapamiętuje dostarczenie do bitów oczekujących; instalacja `0 -> 1` i przywracanie `1 -> 0` współdzielą jedno usprawnienie procesu.
- Jednoprzebiegowy skan katalogu: `read_dir_bulk` wielokrotnie wywołuje `getdents64` na tym samym deskryptorze katalogu, a dla każdego wpisu uzupełnia metadane za pomocą `statx` na tym samym deskryptorze; w starszych jądrach następuje powrót do `fstatat`. Bufory partii są ponownie wykorzystywane lokalnie na wątek i alokowane z zerowaniem tylko przy pierwszym użyciu. `volume_info` określa dostępną przestrzeń i obsługę ignorowania wielkości liter za pomocą `statfs` oraz `FS_IOC_GETFLAGS`.
- Odpisywanie procesu bez wyścigów: przeszukiwanie ścieżki, scalanie środowiska, kodowanie argumentów, weryfikacja dziedziczonych deskryptorów i podłączenie strumieni standardowych wykonuje się przed `fork`; proces potomny używa wyłącznie bezpiecznych asynchronicznie wywołań systemowych dla sygnałów, niepowodzenie `execve` jest przesyłane z powrotem przez potok błędów close-on-exec i odbiera się proces potomny。
- Zapieczętowana anonimowa pamięć współdzielona: `shm_create` alokuje przez `memfd_create` i zapieczętowuje `F_SEAL_SHRINK`, unikając kolizji nazw w `/dev/shm` i relikty po awarii; `shm_from_raw` przed przejęciem własności sprawdza ważność deskryptora.
- Nasłuchiwanie pojedynczego deskryptora: `LinuxDirWatch` utrzymuje wyłącznie jeden nieblokujący deskryptor `inotify` oraz jeden identyfikator obserwatora jądra; nazwy zdarzeń są interpretowane jako surowe bajty; `open_pidfd` i `reap_pidfd` oczekują na zakończenie procesów potomnych przez `pidfd`, z fallbackiem do `waitpid` na starszych jądrach. Wiele oczekujących na tym samym deskryptorze rejestruje się niezależnie; anulowanie cofa tylko bieżącą rejestrację; jeśli przekazanie przywództwa w mechanizmie pollingowym nie zostało zakończone, token rejestracji jest przekazywany kolejnemu aktywnemu oczekującemu.

## Bramkowanie funkcji

| Nazwa funkcji | Włączane łącznie | Nowa funkcjonalność                                                                          |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Domyślna pusta cecha | Brak              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) oraz moduł `topo` (topologia, powiązanie z rdzeniem, `parse_cpu_list`, zegar monotoniczny) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                 |
| `ktls`    | Brak               | Moduł `ktls`: stałe `SOL_TLS`, `TCP_ULP`, `TLS_*`, struktury kluczy rekordów, `probe_kernel_tls`, `install_ktls_stream` oraz `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` oraz ponownie eksportowane `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Dla celów innych niż Linux żaden moduł nie jest kompilowany, ale crate nadal można zbudować poprawnie, co ułatwia sprawdzanie wycinków w całym obszarze roboczym.

## Układ plików

- `src/lib.rs`: organizacja modułów i bramkowanie funkcji.
- `src/topo.rs`: maska powinowactwa, analiza dużych i małych rdzeni oraz NUMA z sysfs, powiązanie z rdzeniem, jednoprzebiegowy `parse_cpu_list` bez alokacji, bieżący procesor, `LinuxTopo`, `LinuxClock` oraz `mono_now_ns`.
- `src/eventfd.rs`: tworzenie i opróżnianie licznika pobudzenia wspólnego dla dwóch backendów Linux.
- `src/volume.rs`: geometria bloków woluminu i detekcja składania wielkich i małych liter, wspólne dla zbiorczego skanowania katalogów i migawki montowań.
- `src/ktls.rs`: stałe TLS w jądrze, struktury kluczy rekordów, `probe_kernel_tls`, `install_ktls_stream` oraz `install_ktls_key` (cecha `ktls`).
- `src/signal.rs`: obsługa `sigaction`, sloty deskryptora pobudzenia, rejestr na poziomie procesu i uchwyty sygnałów (funkcja `signal`).
- `src/fs_bulk.rs`: zbiorcze skanowanie `getdents64` i metadane `statx` (funkcja `fs`).
- `src/proc.rs`: odpisywanie `fork`/`execve` bez wyścigów, biała lista deskryptorów i dostarczanie sygnałów (funkcja `proc`).
- `src/shm.rs`: alokacja, importowanie i mapowanie zapieczętowanej pamięci współdzielonej `memfd` (funkcja `shm`).
- `src/watch.rs`: monitorowanie katalogów przez `inotify`, oczekiwanie na zakończenie procesu przez `pidfd` oraz maska odpytywania surowych deskryptorów (cecha `watch`); `drive_dir_watch`, `wait_proc_exit` i `wait_raw_fd` skupiają jedyne pozostałe różnice w przepływie oczekiwania między dwoma backendami linuksowymi.
- `src/mount.rs`: migawka `/proc/self/mountinfo`, sortowanie różnic oraz nasłuchiwanie montowań za pomocą `LinuxMountWatch` (cecha `watch`).

## Zastosowanie i interfejs

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Zwraca wyłącznie rdzenie logiczne dozwolone przez maskę afinity jądra; ograniczenia cpuset kontenera i taskset działają naturalnie.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Przywiązuje bieżący wątek i wykonuje weryfikację przez odczyt.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotonny zegar nanosekundowy; punkt odniesienia dowolny, porównywalny wyłącznie z odczytami tego samego zegara.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologia i zegar

`probe_cpu_li` zwraca dozwolone rdzenie logiczne; `LinuxTopo` i `LinuxClock` odpowiednio implementują `Topology` i `Clock`. `pin_current` przywiązuje wątek, `confine_current` ogranicza wątek do zestawu rdzeni z zachowaniem elastyczności harmonogramowania, `pin_verify` wykonuje weryfikację przez odczyt.

### Jądrowy TLS

`TlsCryptoInfo` oraz klucze rekordów wysyłanych i odbieranych są rozmieszczone zgodnie z `linux/tls.h`; `probe_kernel_tls` buforuje wyniki sondowania raz, a `install_ktls_stream` najpierw weryfikuje deskryptor strumienia, po czym `install_ktls_key` instaluje klucz na gnieździe.

### Monitorowanie katalogów i procesów

`LinuxDirWatch::open` tworzy nasłuch `inotify`, a `drain_event_li` interpretuje zdarzenia jako surowe bajty; `open_pidfd` i `reap_pidfd` oczekują na zakończenie procesów potomnych, z fallbackiem do `waitpid` na starszych jądrach. Gdy deskryptor współdzielony w mechanizmie pollingowym zostanie zamknięty, powiązany deskryptor otrzymuje sygnał przebudzenia i zwraca stan zamknięcia; odinstalowanie obserwatora jądra następuje przed wszelkimi wywołaniami zwrotnymi przebudzenia, a ponowne otwarcie obserwatora dla tej samej ścieżki wewnątrz wywołania zwrotnego pozostaje ważne.

### Pamięć współdzielona

`shm_create` alokuje przez `memfd_create` i zapieczętowuje `F_SEAL_SHRINK`; `shm_from_raw` przed przejęciem deskryptora sprawdza jego ważność.
