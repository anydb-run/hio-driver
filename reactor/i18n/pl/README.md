# hio_reactor

wspólny silnik gniazd dla backendów gotowościowych hio, współużywany przez Linux `epoll` i macOS `kqueue`: rdzeniowy cache gotowości, generacyjna tablica gotowości, pełny zestaw operacji na strumieniach / datagramach / domenach Unix oraz hooki zwrotne zarządzanej puli buforów.

Oczekiwanie na gotowość, ponawianie po `EAGAIN`, wsadowe dekodowanie metadanych i logika wypożyczania buforów są identyczne w obu backendach; różnice dotyczą wyłącznie wywołań rejestracji i kilku stałych polityki. Po scentralizowaniu silnika w jednym miejscu backendy zachowują tylko pętlę zdarzeń, publiczne typy uchwytów i wywołania systemowe platformy.

## Kluczowe cechy

- Rdzeniowy cache gotowości: każde gniazdo ma własne cache'owane bity gotowości i waker; gorąca ścieżka odczytuje bezpośrednio uchwyt, bez pożyczania sterownika i bez wyszukiwania w tablicy; pętla przechowuje tylko słabe sloty, które mapują zdarzenia jądra z powrotem na uchwyty.
- Segmentowana generacyjna tablica gotowości: sloty są przydzielane segmentami według `READY_PER_SEG`, a generacja rośnie i zawija się, aby zapobiec trafianiu starych zdarzeń w ponownie użyte sloty; nieużywane segmenty na końcu są obcinane podczas rundy odzyskiwania, puste segmenty w środku są ponownie używane na miejscu, a aktywne pętle nie są wybudzane przez timer odzyskiwania.
- Statyczna monomorfizacja integracji: `ReactorHost` opisuje wyłącznie rejestrację, uzbrojenie gotowości do zapisu, hooki odzyskiwania i politykę platformy; wspólne typy, takie jak `Sock<H>` i `SockReadyTable`, są monomorfizowane dla każdego backendu w czasie kompilacji, bez dynamicznego dispatchu.
- Ujednolicona implementacja protokołów: strumienie, datagramy, domeny Unix, opcje rozszerzone i przekazywanie deskryptorów `SCM_RIGHTS` są napisane tylko raz; backendy muszą jedynie odwołać się do makr `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, a przekazywanie kontraktów jest generowane w czasie kompilacji.
- Kohezja różnic platformowych: linuxowa gotowość do zapisu na żądanie, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC` oraz darwinowskie dwa stałe filtry, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` są skupione w stałych `ReactorHost` i hookach `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` deklaruje tylko limit pojedynczej operacji i jedno wywołanie jądra.
- Zarządzane bufory pozostają na swoim rdzeniu: pula buforów rejestruje tylko słabe hooki odzyskiwania (`hio_slab::WeakHookList`), a rzeczywiste bloki nadal należą do puli i są odzyskiwane na rdzeniu, który je utworzył; bezczynne połączenia nie zajmują bufora odczytu.
- Połączone datagramy: `udp_send_connected` / `try_send_connected` pomijają adres docelowy i korzystają bezpośrednio z `send`, unikając `EISCONN` na połączonym gnieździe.
- Cache peera: adopcja i `udp_connect` zapisują peera połączonego gniazda datagramowego; przy wysyłaniu służy on do weryfikacji adresu docelowego, bez każdorazowego wywoływania `getpeername`; w przypadku niepowodzenia połączenia ponownie odczytuje się jądro, a cache odzwierciedla wyłącznie rzeczywisty stan.
- Centralizacja dostrajania datagramów: `SockReady` przechowuje stan wykrywania GSO dla linuxowego `UdpAux`; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` i `dont_frag_ok` są przekazywane do `hio_posix::udp` i `hio_posix::net`, dzięki czemu oba backendy uzyskują spójny wynik dla tego samego gniazda.
- Spekulatywna szybka ścieżka odczytu: zarządzany odbiór najpierw próbuje odczytać, gdy cache'owana gotowość odczytu jądra jest nadal ważna, a dopiero potem parkuje; dane pozostałe po odczytaniu całego okna nie wymagają oczekiwania na następne zdarzenie jądra; odrzucona zmiana zainteresowania nadal najpierw zgłasza błąd.

## Bramki cech

- Domyślnie pusty: `ReactorInner` (stan pusty, gdy nie zawiera części sieciowej)
- `net` (wraz z włączeniem `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, tablica gotowości, strumieniowy odbiór/wysyłka i opcje rozszerzone
- `tcp` (wraz z włączeniem `net`, `hio_posix/tcp`, `hio_posix/fs`): wiązanie/nasłuchiwanie/łączenie TCP, zarządzany odbiór, wektorowy odbiór/wysyłka, `StreamVecHost` i szkielet wysyłania pliku `send_file_range`
- `udp` (wraz z włączeniem `net`, `hio_posix/udp`): wysyłanie i odbieranie datagramów, okno wsadowe, ECN, GSO (Linux; w macOS równoważna operacja pusta), `UdpBatchHost`
- `uds` (wraz z włączeniem `net`, `hio_posix/uds`): wiązanie/łączenie/nasłuchiwanie w domenie Unix oraz przekazywanie deskryptorów `SCM_RIGHTS`

Na celach nie-Unix nie kompiluje się żadnych modułów, crate nadal buduje się poprawnie, co ułatwia sprawdzanie wycinków całego obszaru roboczego.

## Układ plików

- `src/lib.rs`: organizacja modułów i bramkowanie platformowe.
- `src/host.rs`: kontrakt `ReactorHost` i współdzielony stan `ReactorInner`.
- `src/ready.rs`: pamięć podręczna `SockReady` (w tym stan sondowania GSO w Linuxie i pamięć podręczna peerów datagramów), dekodowanie `ReadyEvent` oraz tablica generacji `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, otwieranie/przejmowanie/zamykanie gniazd, oczekiwanie na gotowość i zarządzana pula buforów, dostęp do pamięci podręcznej peerów.
- `src/op.rs`: wspólna dla wszystkich operacji na gniazdach pętla ponawiania gotowości (bit gotowości → wywołanie systemowe → ponowienie przy `EINTR` / zatrzymanie przy `EAGAIN`).
- `src/send_file.rs`: hak `SendFileHost` i `send_file_range`; walidacja zakresu pliku, backoff bitu zapisywalności, sumowanie krótkich transferów, określanie końca pliku i klasyfikacja błędów są zebrane w tym jednym miejscu.
- `src/tcp.rs`: operacje strumieniowe i hak `StreamVecHost` do wysyłania wektorowego.
- `src/udp.rs`: tabela wsadowa datagramów, dekodowanie ECN, okno GSO, wysyłanie na połączonym gnieździe oraz hak `UdpBatchHost`.
- `src/uds.rs`: operacje strumieniowe w domenie Unix.
- `src/net_ext.rs`: rozszerzone opcje gniazd, podglądanie bez konsumowania i wektorowe datagramy.
- `src/uds_pass.rs`: przekazywanie deskryptorów `SCM_RIGHTS`.
- `tests/unit/ready.rs`: testy jednostkowe pamięci podręcznej gotowości i tablicy slotów generacji; `tests/ready.rs`, `tests/udp.rs` i `tests/tcp_vec.rs` pokrywają ścieżki publiczne.

## Użycie i interfejs

Poniższe przykłady wymagają włączenia cechy `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Otwórz gniazdo, które nie zostało jeszcze przypisane do pętli; można je przenieść między wątkami do docelowego rdzenia, a następnie przejąć.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Uchwyt gniazda

`UnboundSock` oznacza niezarejestrowany deskryptor, który można przenosić między wątkami; `sock_adopt` przejmuje go w docelowym rdzeniu, a `sock_from_std_tcp` i `sock_from_std_udp` przejmują uchwyty z biblioteki standardowej. `Sock<H>` należy tylko do jednego rdzenia; `ready` zwraca własny bufor gotowości, a `belongs_to` weryfikuje przynależność.

### Tabela gotowości

`SockReadyTable` przechowuje uchwyty w segmentowanych slotach i za pomocą kodów; `ReadyKey` koduje klucze zdarzeń jądra; `SockReady` buforuje bity gotowości do odczytu i zapisu, EOF oraz błędów, a ścieżka krytyczna odczytuje uchwyty bezpośrednio, bez pożyczania sterownika.

### Wysyłanie pliku

Należy włączyć funkcjonalność `tcp`. `send_file_range` wysyła zakres pliku do gniazda strumieniowego, wykonując jedno wywołanie jądra na każdy blok; dane nie przechodzą przez przestrzeń użytkownika:

- Sprawdzenie przynależności uchwytu i zamknięcia odbywa się przed jakimkolwiek oczekiwaniem: jeśli uchwyt nie należy do tej pętli lub deskryptor został już zamknięty, zwracany jest błąd.
- Akceptowane są tylko gniazda strumieniowe; uchwyty datagramów zwracają `InvalidInput`.
- Długość zerowa zwraca `Ok(0)` przed pobraniem: `sendfile` interpretuje zerową długość jako wysłanie danych do końca pliku, więc nie można tego przekazać do jądra; dlatego przekroczenie przesunięcia przy zerowej długości również nie powoduje błędu.
- Długość jest ograniczana do dostępnego zakresu reprezentowanego przez sygnowane przesunięcie jądra; jeśli przesunięcie wykracza poza ten zakres, zwracany jest błąd, a po ograniczeniu do zera również zwracany jest `Ok(0)`.
- W każdej rundzie najpierw sprawdzany jest bit piszalności w buforze; jeśli gotowość nie została osiągnięta, następuje oczekiwanie na gotowość do zapisu. Fałszywe przebudzenie nie prowadzi do wywołania jądra, które i tak zakończyłoby się niepowodzeniem.
- Każdy blok jest liczony od `off + wysłano`, a jego długość nie przekracza `SendFileHost::TRANSFER_MAX`; po każdym oczekiwaniu ponownie analizowany jest docelowy deskryptor, a zamknięty uchwyt nie przekazuje starego deskryptora do jądra.
- Najpierw sumuje się postęp bieżącego kroku, a dopiero potem sprawdza się koniec pliku: jeśli wywołanie się powiodło, ale nie nastąpił żaden postęp, operacja kończy się na podstawie już wysłanej liczby bajtów.
- `EINTR` jest ponawiane bezpośrednio; `WouldBlock` czyści bit piszalności i wstrzymuje operację do następnej rundy; pozostałe błędy są propagowane w górę.
- Backend udostępnia jedynie `SendFileHost::TRANSFER_MAX` i `send_file_step`: pierwszy określa maksymalny rozmiar pojedynczego bloku, a drugi zwraca wynik wywołania jądra oraz liczbę przesuniętych przez nie bajtów; przerwanie sygnałem jest również przekazywane bez zmian, a klasyfikacja jest realizowana jednolicie przez szkielet.

### Podłączenie backendu

`ReactorHost` opisuje jedynie rejestrację, konfigurację gotowości do zapisu, mechanizmy odzyskiwania oraz polityki platformy; `ReactorInner` przechowuje współdzielony stan i słabe mechanizmy odzys

`tcp_driver_impl!`, `udp_driver_impl!` oraz `net_driver_impl!` generują implementacje przekazywania dla `*Driver`; w backendzie pozostawiane są jedynie publiczne uchwyty, systemowe wywołania platformy oraz kilka haków; optymalizacja deskryptorów podczas przejmowania jest obsługiwana przez `ReactorHost::tune_adopted`, który domyślnie nie wprowadza żadnych zmian. Kontrakty dla gniazd domenowych Unix oraz systemu plików są generowane przez `uds_driver_impl!` i `hio_fsblock::fs_driver_impl!`.
