# hio_fsblock

Współdzielony silnik blokującego dostępu do plików dla backendów gotowości w hio, obsługiwany przez Linux `epoll` i macOS `kqueue`: opóźniony start pojedynczego wątku pracowniczego poola dyskowego, bezpieczne wobec anulowania międzywątkowo uchwyty plików oraz ogólna implementacja `FsDriver` i `FsExtDriver`.

Pętla gotowości nie może bezpośrednio napędzać zwykłych plików, dlatego wszystkie operacje potencjalnie blokujące są delegowane do wątku pracowniczego poola dyskowego. Po scentralizowaniu silnika w jednym miejscu oba backendy zachowują jedynie pętlę zdarzeń i tabelę gotowości, nie przechowując już osobno kodu systemu plików.

## Kluczowe cechy

- Opóźnione uruchamianie puli dyskowej: `FsPool` tworzy pojedynczy wątek roboczy dopiero przy pierwszej operacji na pliku; czysty cykl sieciowy nie zajmuje wątków dyskowych ani pamięci pierścienia.
- Hak drenowania: `FsPool` implementuje `hio_trait::AuxDrain` (przeeksportowany przez `hio_posix::aux`); pętla gotowości drenuje ukończone elementy przed zaśnięciem.
- Pojedyncze sloty pierścieni w granicach wiersza cache: rdzeń i wątek pracowniczy przekazują zadania przez dwa wyśrodkowane do 128 B pierścienie single-producer/single-consumer; `FsOp`, `SubJob` i `DoneJob` są ograniczone do jednego wiersza cache.
- Uchwyty bezpieczne wobec anulowania: `BlockFile` współdzieli deskryptory przez `Rc<OwnedFd>`; operacje w toku nadal kotwiczą deskryptor nawet po późniejszym porzuceniu uchwytu; dopiero ostatni właściciel faktycznie go zamyka.
- Bufory pozostają na przypisanym rdzeniu: zdemontowane bufor są przywracane przez gwaranta [hio_slab](https://docs.rs/hio_slab) i uwalniane po zakończeniu lub anulowaniu; porzucone obciążenia oczekują przy slocie i zawsze są destruowane na rdzeniu, który je utworzył.
- Zjednoczony kontrakt plikowy: `FsBlockHost` abstrahuje pętlę backendu i pool dyskowy; moduł `op` dostarcza implementacje generyczne: open/read/write/sync/alloc/advise/stat, operacje katalogowe, odczyt/zapis hash, blokady zakresów bajtów oraz operacje linków.
- Semantyka zapisu append: zapisy hash przez uchwyty appendowe idą przez `writev`; flaga `O_APPEND` nie jest odrzucana przez `pwritev` na XNU, a parametr offsetu nie nadpisuje istniejącej zawartości.
- Skupienie różnic platformowych: różnice Linux/Darwin dotyczące `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` itd. pozostają w gałęziach `cfg` w `hio_posix`; ten pakiet odpowiada wyłącznie za harmonogramowanie i cykl życia uchwytów.

## Bramki funkcji

| Nazwa funkcji     | Włączane łącznie | Nowe możliwości                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Domyślny pusty trait | Brak       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Na celach innych niż Unix nie kompiluje się żadnego modułu; crate nadal buduje się poprawnie, co ułatwia sprawdzanie przekrojów całego workspace.

## Układ plików

- `src/lib.rs`: organizacja modułów i bramki platformowe.
- `src/pool.rs`: opóźniony start poola dyskowego, dwa pierścienie SPSC, przesyłanie, anulowanie, odzyskiwanie i wątek pracowniczy.
- `src/file.rs`: uchwyt `BlockFile` ze współdzielonymi między anulowaniami deskryptorami.
- `src/op/`: generyczne operacje `FsDriver`/`FsExtDriver` dla `FsBlockHost`, `file.rs` / `dir.rs`, a także `impl_fsblock_file!`, `fs_driver_impl!` i `fs_ext_driver_impl!` w `macros.rs`.

## Użycie i interfejs

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimalny uchwyt wybudzania: po zakończeniu operacji pool dyskowy służy do wybudzania przypisanej pętli zdarzeń.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstrukcja uruchamia wątek pracowniczy; kolejne operacje plikowe są jednorodnie przesyłane do dwóch pierścieni SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Pool dyskowy

`FsPool::start` uruchamia pojedynczy wątek roboczy; `submit` i `submit_batch` zwracają `FsFuture`, a odrzucenie `future` powoduje anulowanie. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` oraz `worker_qos` udostępniają stan pracy, a `reclaim_idle` odzyskuje puste sloty.

### Uchwyt pliku

`BlockFile::from_owned_fd` opakowuje deskryptor; `cloned_fd` — każda operacja w toku trzyma po jednym `Rc<OwnedFd>`; `detach_fd` odczepia deskryptor przed zamknięciem; `belongs_to` sprawdza, czy uchwyt należy do bieżącego drajwera.

### Operacje drajwera

`FsBlockHost` abstrahuje pętlę backendową i pulę dyskową; generyczne funkcje `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` itp. z `hio_fsblock::op` składają żądania do puli i zwracają pełne implementacje `FsDriver`/`FsExtDriver`. `run_fd_blocking` pozwala zamknięciu wejść do wątku roboczego przy trzymaniu `Rc<OwnedFd>`, a `file_target` najpierw weryfikuje przynależność uchwytu, a następnie pobiera deskryptor.

Operacje zwracające `()` lub `bool` korzystają z `run_blocking_unit_with` / `run_blocking_bool_with` (ich wersje dla deskryptorów to `run_fd_blocking_unit` / `run_fd_blocking_bool`): wynik jest zwracany wraz z zakończonym zadaniem, bez dodatkowego przydzielania slotu na wynik.

Rozproszone odczyty i zapisy rozkładają bufor bezpośrednio na segmenty w pulowanej tabeli segmentów; układ tabeli jest zgodny z `iovec` jądra, a wektory przekraczające pojemność zawartości wiersza nie tworzą już pośredniej tabeli wycinków.
