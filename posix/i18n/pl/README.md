# hio_posix

Współdzielona podstawa POSIX dla runtime'u hio, gromadząca podstawowe funkcje Unix wspólne dla backendów Linux i macOS: ponawianie wywołań systemowych, adresy i opcje gniazd, gniazda domeny Unix, wywołania systemowe systemu plików oraz mapowanie sygnałów. Właściwe wyłącznie dla Linuxu wykrywanie topologii, silnik sygnałów, wsadowe skanowanie katalogów, wyprowadzanie procesów i monitorowanie plików są dostarczane przez [hio_linux_sys](https://docs.rs/hio_linux_sys); przenośna część mapowania pamięci współdzielonej oraz kodowania środowiska podprocesów pozostaje tutaj; blokująca pula plików i ogólny kontrakt operacji na plikach są dostarczane przez [hio_fsblock](https://docs.rs/hio_fsblock).

Pętle gotowości dwóch backendów systemowych różnią się, lecz leżące pod spodem wywołania systemowe są niemal identyczne. Przeniesienie tego kodu w jedno miejsce sprawia, że każdy backend zachowuje jedynie własny mechanizm sygnalizacji ukończenia, a różnice w adaptacji do jądra są centralnie wyrażone przez gałęzie `cfg`.

## Główne cechy

- Jedno kodowanie adresu gniazda: `SockAddrBuf` obsługuje jednocześnie stałodługościowe adresy w Linuxie i prefiks `sin_len` w Darwinie; wspólne dla operacji bind, connect, accept oraz zapytań o nazwę.
- Eliminacja duplikatów gniazd domenowych Unix: `SockAddrUn`, `bind_fd` i `reclaim_stale` ujednolicają obsługę ścieżek plików, abstrakcyjnych przestrzeni nazw Linuxa oraz wykrywania zalegających gniazd.
- Zjednostczona mapa sygnałów: konwersja między numerami sygnałów POSIX a `SignalKind` jest utrzymywana w jednym miejscu. Procesory `sigaction` Linuxa, sloty deskryptorów wybudzania oraz rejestr na poziomie procesu są przenoszone przez hio_linux_sys; `kqueue` macOS zachowuje własny mechanizm instalacji i przekazywania.
- Przenośna pamięć współdzielona: `PosixShm` jednolicie obsługuje mapowanie `MAP_SHARED`, weryfikację długości obiektu zapasowego, przejęcie i uwalnianie deskryptorów; sposób tworzenia pozostaje po stronie poszczególnych backendów.
- Podstawa podprocesów: `encode_env_pair` / `build_envp` kończy kodowanie środowiska przed fork lub `posix_spawn`; `proc_kill` jednolicie dostarcza standardowe sygnały.
- Rejestr słabych haków: `AuxList` wykorzystuje `WeakHookList` z [hio_slab](https://docs.rs/hio_slab) do przechowywania słabych haków; w każdej rundzie żywe haki są promowane do `Rc` i przekazywane wywołującemu; funkcje zwrotne uruchamia się po zakończeniu pożyczenia, obsługując rekurencyjne pętle, a martwe haki są usuwane podczas tego samego opróżniania.

## Bramki cech

- Domyślne puste funkcjonalności: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, opcje gniazda jako liczby całkowite, `configure_fd`, `apply_sock_cfg`, `iov_dst`; w `net_ext` wsparcie dla keep-alive, linger, rozgłoszenia, TTL, multicastu, `sock_fionread`, limitu partii oraz danych pomocniczych.
- `tcp` (wraz z włączeniem `net`): `connect_in_progress` / `take_sock_error` (współdzielone z `uds`)
- `udp` (wraz z włączeniem `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux oferuje dodatkowo `UdpAux`, `set_gro` oraz stany `GSO_OFF` / `GSO_STUCK`
- `uds` (wraz z włączeniem `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` w `uds_pass` (limit `MAX_PASS_FD` zdefiniowany w kontrakcie `hio_trait`) oraz pomoc w kodowaniu, dekodowaniu i walidacji komunikatów kontrolnych `SCM_RIGHTS`; `extract_pass_fd_into` bezpośrednio dołącza deskryptory do listy wywołującego, bez potrzeby tymczasowego `Vec`
- `fs`: pomoc w operacjach POSIX dotyczących otwierania, synchronizacji, prealokacji, sugestii, blokad zakresu i linków
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Na celach innych niż Unix nie kompiluje się żadnych modułów; crate można nadal poprawnie zbudować, co ułatwia kontrolę przekrojów funkcji w całym obszarze roboczym.

## Układ plików

- `src/lib.rs`: organizacja modułów i bramkowanie cech.
- `src/err.rs`: przechwytywanie błędów, ponawianie po przerwaniu sygnałem oraz konstruowanie błędów nieprawidłowych parametrów.
- `src/aux.rs`: rejestr haka pomocniczego ukończenia `AuxList` (oparty na `hio_slab::WeakHookList`) oraz odzyskiwanie listy wybudzania.
- `src/guard.rs`: pomocnicze operacje na surowych deskryptorach `check_raw_fd` i `set_cloexec`.
- `src/net.rs`: adresy gniazd, zapytania o nazwy, opcje jako liczby całkowite, stosowanie konfiguracji oraz podział na poziomy rozmiarów wysyłania i odbierania.
- `src/net_ext.rs`: keep-alive, linger, rozgłoszenie, TTL, multicast, `sock_fionread`, limit partii oraz dekodowanie danych pomocniczych.
- `src/udp.rs`: stan detekcji GSO/GRO dla gniazd datagramowych Linuxa — `UdpAux` oraz `set_gro`.
- `src/uds.rs`: adresy gniazd domeny Unix, otwieranie, wiązanie i odzyskiwanie pozostałych plików.
- `src/uds_pass.rs`: przekazywanie deskryptorów przez `SCM_RIGHTS`, bufor kontrolny `CmsgPassBuf`, walidacja oraz pomoc w kodowaniu i dekodowaniu komunikatów kontrolnych.
- `src/fs.rs`: pomocnicze wywołania systemowe plików i katalogów POSIX.
- `src/signal.rs`: mapowanie numerów sygnałów POSIX na rodzaje sygnałów, współdzielone przez wszystkie backendy i hio_linux_sys.
- `src/shm.rs`: mapowanie `MAP_SHARED` oraz przejmowanie deskryptorów pamięci współdzielonej.
- `src/proc.rs`: kodowanie środowiska podprocesów i dostarczanie sygnałów.
- `src/tty.rs`: pobieranie informacji o terminalu oraz strażnik trybu surowego.

## Użycie i interfejs

Poniższy przykład wymaga włączenia cechy `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Jedno kodowanie adresów IPv4 i IPv6; bind, connect i accept współdzielą ten sam bufor.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Ponawia wywołanie systemowe, gdy zostanie przerwane sygnałem; inne błędy zwracane są bez zmian.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Odrzuca zamknięte deskryptory, unikając przekazywania -1 do jądra.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adres gniazda

`SockAddrBuf` obsługuje zarówno stałodługościowe adresy Linuxa, jak i prefiks `sin_len` w Darwin; `from_addr`, `as_ptr`, `addr_len` i `to_addr` obejmują bind, connect, accept oraz zapytania o nazwy. Przechowywanie adresu jest inicjowane na żądanie: `from_addr` zapisuje tylko aktywny wariant, `to_addr` odczytuje tylko zapisany prefiks zgodnie z długością, a ścieżka wysyłania nie wyczyszcza już końcówki bufora.

### Dostrajanie gniazd

Moduł `net` udostępnia podstawowe funkcje kodowania adresów i obsługi opcji jako liczb całkowitych; `net_ext` implementuje na tej bazie keep-alive, linger, rozgłoszenie, TTL, multicast IPv4, `sock_fionread` oraz `sock_peer`. `apply_sock_cfg` stosuje `SockCfg` na deskryptorze, a `connect_in_progress` i `take_sock_error` obsługują asynchroniczne nawiązywanie połączenia; po włączeniu `udp` pojawiają się również `set_sock_tos` / `set_sock_ttl`, które zapisują pola IPv4 lub IPv6 w zależności od rodziny adresów.

### Odciążanie datagramów

`UdpAux` buforuje stan detekcji `UDP_SEGMENT` dla każdego gniazda datagramowego Linuxa: `GSO_OFF` oznacza, że jądro odmówiło lub funkcja została wyłączona, a `GSO_STUCK` oznacza, że neutralny reset się nie powiódł i jądro od tego momentu dzieli dane według długości segmentu testowego; oba stany są traktowane jako wyłączone, a `gso_max_seg` zwraca odpowiednio 1 oraz `GSO_PROBE_SEG`. `set_gro` włącza lub wyłącza łączenie po stronie odbiorczej; gdy jądro nie implementuje tej opcji, zachowuje dotychczasowe zachowanie.

### Ponawianie wywołań systemowych

`retry_eintr` ponownie wykonuje funkcję zamkniętą przy zwróconym `EINTR`; `retry_eintr_size` obsługuje wywołania systemowe zwracające `isize`; inne błędy są natychmiast zwracane jako `IoError`, a `interrupted` i `would_block` służą do rozróżnienia ponowienia od gotowości.

### Pomoc deskryptorów

`check_raw_fd` odrzuca zamknięte deskryptory przed przekazaniem do jądra; `set_cloexec` oznacza deskryptor jako zwalniany przy zamknięciu procesu.

### Przekazywanie deskryptorów

Moduł `uds_pass` abstrahuje przekazywanie deskryptorów przez `SCM_RIGHTS`: `CmsgPassBuf` zapewnia wyrównany do granic słowa bufor kontrolny, a pojedynczy komunikat może zawierać maksymalnie `MAX_PASS_FD` deskryptorów zgodnie z kontraktem. `validate_send_pass` i `validate_recv_pass` sprawdzają przed wywołaniem systemowym długość ładunku, listę uchwytów oraz pojemność odbiorczą; `fill_pass_cmsg` zapisuje komunikat `SCM_RIGHTS` do `CmsgPassBuf` bez ponownego sprawdzania granic, a `extract_pass_fd_li` wyodrębnia deskryptory i na platformach innych niż Linux ustawia dla nich `FD_CLOEXEC`. W przypadku skrócenia komunikatu przez `MSG_CTRUNC` lub asynchronicznej anihilacji (`close_pass_fd_li`) zamyka zainstalowane deskryptory w stałym czasie O(1) i bez alokacji na stercie.

### Rejestr słabych haka

`AuxList` rejestruje haki opróżniania za pomocą `Weak<dyn AuxDrain>`; `register` dodaje je, `take_live` promuje do haków aktywnych, `give_back` zwraca je, `reclaim_idle` usuwa nieaktywne elementy zgodnie z pojemnością, `has_idle_capacity` informuje pętlę zdarzeń, czy potrzebne jest opróżnienie, a `wake_li` wykonuje funkcję zwrotną po zakończeniu pożyczenia.
