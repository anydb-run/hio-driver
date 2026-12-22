# hio_epoll

Backend getowy Linux dla runtime'u hio. Pętla zdarzeń na pojedynczym rdzeniu opiera się na jednym deskrytorze `epoll`; zapewnia budzenie między wątkami, topologię i zegary, zarządzanie gotowością gniazd, TCP, UDP, gniazda domeny Unix, operacje na plikach, nasłuchiwanie sygnałów oraz wysyłanie przez `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) można używać bezpośrednio, a w trybie automatycznym, gdy jądro nie obsługuje `io_uring` (np. w wersji poniżej 5.1) lub uprawnienia w kontenerze są ograniczone, system przechodzi do tego crate'a. Oba rozwiązania współdzielą ten sam zestaw typów publicznych oraz umowę sterownika [hio_trait](https://docs.rs/hio_trait), dzięki czemu protokoły wyższego poziomu nie muszą znać rzeczywistego backendu.

`epoll` nie może sterować zwykłych plików — wywołania dotyczące dysku są przekazywane do współdzielonego wątku puli dyskowej uruchamianego na żądanie, a zdarzenia zakończenia wracają do pętli zdarzeń wraz z budzeniem.

## Kluczowe cechy

- Pętla zdarzeń na jednym deskrytorze: pętlę tworzy `epoll_create1`, `epoll_pwait2` zbiera gotowość z wygaszeniem w nanosekundach (starsze jądra cofają się do `epoll_wait` z wygaszeniem zaokrąglonym w górę do milisekund), w jednej rundzie co najwyżej 128 zdarzeń, po odzyskaniu niezajętych pozostawia 32 miejsca.
- Wyzwalanie krawędziowe: przy przyjęciu gniazda rejestruje się jednorazowo zainteresowanie odczytem `EPOLLIN | EPOLLET | EPOLLRDHUP`; krawędź po stronie odczytu zgłasza wyłącznie rzeczywiste przejścia stanów. `EPOLLET` działa w oparciu o pozycje rejestracji, a nie o bity zdarzeń, dlatego zainteresowanie zapisem `EPOLLOUT` również jest wyzwalane krawędziowo: przy pierwszym zatrzymaniu nadawcy jest dołączane do tej samej rejestracji i pozostaje w niej na stałe. Od tej pory za każdym razem, gdy zapis napotka `EAGAIN`, jądro zgłasza nową krawędź gotowości do zapisu, a wstrzymanie zapisu w stanie ustalonym nie generuje już operacji `EPOLL_CTL_MOD`. Dla każdego gniazda rejestrowany jest tryb zainteresowania zgłoszony jądru, a rejestrację modyfikuje się tylko przy pierwszym wyposażeniu. Niepowodzenie modyfikacji czyści buforowany bit gotowości, a błąd jest przekazywany do następnego oczekiwania; nigdy nie jest traktowany jako gotowość.
- Bramkowanie bufora gotowości po stronie czytania: gdy pojedyncze odczytanie jest krótsze niż pojemność bufora, dowodzi to, że gniazdo zostało wypompowane — natychmiast czyści się `RD_READY` / `RD_ASSUMED`, a kolejna operacja odbierania zatrzymuje się w `epoll_pwait2`; gdy odczyt wypełnia całe okno, buforowy bit pozostaje, bo jądro w trybie krawędziowym nie zgłosi ponownie tego samego stanu czytelności — dzięki buforowemu bitowi kolejne odbieranie wchodzi od razu do jądra bez stałego zatrzymania. Wynik zero bajtów (połowa zamknięcia po drugiej stronie) również pozostawia buforowy bit, a kolejne odczyty nadal zwracają natychmiast 0. Dokumentacja modułu opisuje ten niezmiennik: „wypompuj do `EAGAIN` lub zachowaj pełne okno".
- Bufor gotowości i walidacja generacji: opakowanie uchwytu współdzieli `Sock` silnika [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) i bezpośrednio przechowuje `Rc<SockReady>`. W ścieżce krytycznej odczytuje się bity z bufora, bez pożyczania sterownika ani odpytywania tabeli. `SockReadyTable` weryfikuje dla każdego slotu generację `ReadyKey`, dzięki czemu spóźnione zdarzenia z jądra nie trafią do slotów, które zostały zwolnione lub ponownie wykorzystane.
- Izolacja zamknięcia połowy i przeterminowanych błędów: `EPOLLRDHUP` jest zapisywany jako `RD_EOF`, oznaczający wyłącznie zamknięcie strony pisania po drugiej stronie — nie budzi oczekujących na pisanie. Napotkanie `WouldBlock` czyści buforowy bit i przeterminowany `RD_ERR`; wciąż obecny błąd zostanie zgłoszony przez kolejne `EPOLLERR`.
- Wysyłanie bez sygnałów: ścieżki `send` zawsze zawierają `MSG_NOSIGNAL`; reset po drugiej stronie zwracany jest jako błąd, nie generując `SIGPIPE`.
- Aktywne opytywania gniazd: gdy `DriverCfg.net_busy_poll_us` jest różne od zera, przysposobione gniazda (w tym `sock_from_std_tcp` / `sock_from_std_udp`) jednokrotnie ustawiają `SO_BUSY_POLL`, a następnie `SO_INCOMING_CPU` wg bieżącego rdzenia wątku wywołującego, dzięki czemu stos sieciowy utrzymuje miękkie przerwanie odbierania pakietów tego gniazda na tym samym rdzeniu. Jeśli jądro nie obsługuje lub odrzuci którykolwiek z opcji, pozostawia się domyślną ścieżkę przerwania, a przysposobienie i tak się powiedzie.
- Budzenie między wątkami: `EpollWake` składa się z `eventfd` i współdzielonego `AwakeFlag`. Gdy docelowa pętla działa, ustawia się jedynie flagę; licznik zapisuje się dopiero, gdy docelowa pętla ma wejść w uśpienie. Budzenie po zamknięciu pętli jest operacją pustą.
- Czysta runda bez pożyczania: stan nasłuchiwania sygnałów jest buforowany w `EpollDriver`; przy braku nasłuchiwania cała runda pomija pożyczanie stanu sygnałów. Cztery lokalne dla wątku kolejki opóźnionego zwalniania są najpierw sprawdzane pod kątem pustki — pusta runda nie wykonuje degradacji referencji słabej ani nie bierze pożyczki kolejki.
- Ponowne użycie tabeli slotów generacyjnych: sloty dla nasłuchiwania katalogów / procesów / surowych deskryptorów oraz nasłuchiwania montowań prowadzi `GenSlab` z [hio_slab](https://docs.rs/hio_slab), lokalizacja O(1) wg indeksu i generacji; spóźnione zdarzenia z jądra nie trafią w zwolniony lub ponownie użyty slot.
- Współdzielona, stała rejestracja nasłuchu: wbudowany nasłuch na katalogi w sterowniku współdzieli jeden deskryptor `inotify`. Jest on rejestrowany jednorazowo przy pierwszym użyciu, a następnie jedynie ponownie konfigurowane jest jednorazowe zainteresowanie; po zakończeniu oczekiwania rejestracje w jądrze nie są dodawane ani usuwane. Zewnętrzny `LinuxDirWatch` przy każdym oczekiwaniu rejestruje własny deskryptor w osobnym slocie; po zamknięciu jest on zwalniany wraz z deskryptorem, a każda równoległa ścieżka dysponuje własnym wakerem. Kolejka opóźnionego zwalniania przenosi własność deskryptora, dzięki czemu spóźnione wycofanie rejestracji nie usunie przypadkowo nowej rejestracji o tym samym numerze.
- Współdzielona podstawa: [hio_posix](https://docs.rs/hio_posix) dostarcza pulę wątków plikowych i pomocnicze funkcje gniazd, [hio_linux_sys](https://docs.rs/hio_linux_sys) dostarcza topologię, zegary, silnik sygnałów, batchowe skanowanie katalogów, tworzenie procesów, pamięć współdzieloną, nasłuchiwanie plików i opytywania surowych deskryptorów — oba backendi Linuxowe współdzielą tę samą implementację.
- Zero-copy w jądrze: przy jednoczesnym włączeniu `fs` i `tcp` implementowana jest `SendFileHost`, która za pomocą `libc::sendfile` przesyła zakres pliku do gniazda strumieniowego. Maksymalny rozmiar pojedynczego transferu określa stała `TRANSFER_MAX` tego hooka (1 MiB). Przed każdym wywołaniem sprawdzany jest buforowany bit gotowości do zapisu; operacja wstrzymuje się tylko, gdy bit nie jest ustawiony. Po zapełnieniu bufora nadawania przesyłanie jest wznawiane w następnej rundzie gotowości do zapisu.
- Synchroniczne niszczenie: `Drop` w `EpollSock` w sposób bezpieczny wobec anulowania na wątku wywołującym odrejestrowuje zainteresowanie, zwraca slot, zamyka deskryptor i budzi oczekujące zadania; `EpollFile` współdzieli deskryptor przez `Rc<OwnedFd>`, operacje w toku trzymają klon — ostatni posiadacz zamyka. Wyższe warstwy bezpośrednio porzucają uchwyt za domyślnym `sock_drop` / `file_drop`; zwolnienie nie dispatchuje zadań.
- Ortonogonalne fragmenty cech: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — każdy bramkowany niezależnie, z wprowadzaniem odpowiednich prymitywów na żądanie; cele inne niż Linux nadal się kompilują.

## Bramkowanie funkcjonalności

- Domyślne puste funkcjonalności: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (jednocześnie włącza `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, stan gotowości gniazda oraz `NetDriver` / `NetStdDriver`
- `tcp` (jednocześnie włącza `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementacja `TcpDriver`, wysyłanie i odbieranie wektorowe, zarządzane odbieranie pakietów z wynajmem bloków o adaptacyjnym rozmiarze
- `udp` (jednocześnie włącza `net`, `hio_posix/udp`, `hio_reactor/udp`): implementacja `UdpDriver`, masowe wysyłanie i odbieranie, obsługa ECN oraz wysyłanie fragmentów
- `uds` (jednocześnie włącza `net`, `hio_posix/uds`, `hio_reactor/uds`): implementacja `UdsDriver`, gniazda oparte na ścieżkach i abstrakcyjnych przestrzeniach nazw
- `fs` (jednocześnie włącza `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, współdzielony silnik [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (jednocześnie włącza `hio_linux_sys/ktls`): przy jednoczesnym włączeniu `tcp` implementacja `EpollSock` obsługuje `AsKtlsFd`; `ktls_supported` informuje o wyniku wykrywania, a `install_ktls` instaluje klucze nadawczo-odbiorcze za pomocą `install_ktls_stream`
- `signal` (jednocześnie włącza `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`, uchwyt sygnału to `LinuxSignal` z hio_linux_sys
- `shm` (jednocześnie włącza `hio_linux_sys/shm`): `ShmDriver` oraz `EpollShm`
- `proc` (jednocześnie włącza `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` oraz `proc_kill`
- `tty` (jednocześnie włącza `hio_posix/tty`): `TtyDriver` oraz `EpollRawGuard`
- `watch` (jednocześnie włącza `hio_linux_sys/watch`): `WatchDriver`, nasłuch na katalogi, oczekiwanie na zakończenie procesów, oczekiwanie na surowe deskryptory oraz nasłuch na tabelę montowań `EpollMountWatch`

Przy jednoczesnym włączeniu `fs` i `tcp` `EpollDriver` dodatkowo implementuje `SendFileHost` oraz `SendFileDriver`.

## Układ plików

- `src/lib.rs`: organizacja modułów, bramkowanie funkcji i publiczne eksporty korzenia crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, pętla zdarzeń `epoll`, współdzielony stan gotowości `ReactorInner`, pomocnicze opróżnianie oraz kolejka opóźnień `hio_slab::DeferQueue` (zmiany zainteresowania zapisem, zwalnianie gniazd/dosłuchań).
- `src/wake.rs`: `EpollWake` złożony z `eventfd` i `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementacja `ReactorHost`, przekazywanie `NetDriver` / `NetStdDriver` do wspólnego silnika oraz bramkowanie bufora gotowości po stronie czytania (`note_stream_read`).
- `src/tcp.rs`: przekazywanie `TcpDriver` i rozproszone wysyłanie `MSG_NOSIGNAL` w `StreamVecHost`.
- `src/udp.rs`: przekazywanie `UdpDriver` i cofanie pakiet-po-pakiecie w `UdpBatchHost`.
- `src/uds.rs`: przekazywanie `UdsDriver`; ścieżki i przestrzeń nazw abstrakcyjnej kodowane przez wspólny silnik.
- `src/fs.rs`: nieprzezroczysty uchwyt `EpollFile`, wiązanie `FsBlockHost` i przekazywanie `FsDriver`; operacje ogólne zapewnia `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, rozproszony i zbiorczy odczyt/zapis, blokady zakresów, dowiązania i znaczniki czasowe.
- `src/fs_bulk.rs`: przekazanie batchowego skanowania katalogów i zapytań o woluminy z hio_linux_sys do puli dyskowej.
- `src/signal.rs`: `SignalDriver`, połączony z procesową tablicą rejestracji sygnałów z hio_linux_sys.
- `src/watch.rs`: `WatchDriver` i tabela slotów tokenów oparta o `GenSlab`; oczekiwanie na katalogi, zakończenie procesu i surowe deskryptory.
- `src/mount.rs`: nasłuchiwanie tabeli montowania przez `EpollMountWatch` oraz tabela slotów montowania oparta na `GenSlab`; każda ścieżka oczekiwania na tym samym nasłuchu ma zarejestrowaną osobną wpis w `hio_slab::wait::WaitSet`, anulowanie usuwa tylko własne zgłoszenie, a nadejście zdarzenia budzi wszystkie aktywne oczekiwania.
- `src/proc.rs`: `ProcSpawnDriver`, wiązany z implementacją tworzenia procesów z hio_linux_sys.
- `src/shm.rs`: `ShmDriver` i `EpollShm`.
- `src/splice.rs`: implementacja `SendFileHost` – limit 1 MiB na pojedyncze wywołanie i jedno `libc::sendfile`; `SendFileDriver` przekazuje żądania do współdzielonego szkieletu `send_file_range`, a ponawianie i backoff realizowane są w hio_reactor.
- `src/net_ext.rs`: dostrojanie gniazd i eksport uchwytów natywnych w `NetExtDriver`.
- `src/uds_pass.rs`: przekazywanie wielu deskryptorów; `MAX_PASS_FD` i pomocnicze funkcje wysyłki/odbioru pochodzą ze wspólnego silnika.
- `src/tty.rs`: tryb surowy terminala i odczyt/zapis rozmiarów.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` i `epoll.rs` pokrywają bramkowanie gotowości, tablicę gniazd i kolejki opóźnień; testy integracyjne znajdują się w katalogu głównym `tests/`.
- Topologia i zegary są dostarczane przez hio_linux_sys; ten crate nie eksportuje ich ponownie.

## Użycie i interfejs

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Inny wątek może sklonować EpollWake i wywołać wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Podstawowy sterownik i budzenie między wątkami

- `EpollPlatform` implementuje `Platform`: `probe_topo` zwraca `LinuxTopo` z hio_linux_sys, `new_driver` tworzy `Rc<EpollDriver>` powiązanego z bieżącym wątkiem oraz klonowalny między wątkami `EpollWake`. `EpollDriver::new` jest prywatna — konstrukcja zawsze odbywa się przez ten wejście.
- `EpollDriver` implementuje `IoDriver`: `flush_submit` (model gotowości nie ma kolejki wysyłek, zwraca liczbę wysłanych w tej rundzie sygnałów), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (zwraca deskryptor `epoll`) i `local_wake`.
- `EpollDriver::cfg()` zwraca obowiązującą konfigurację `DriverCfg`: przed konstruowaniem weryfikowane są parametry, `SqPoll`, `IoPoll` i `napi` są ujednolicane do oczekiwania na przerwanie, budżet busy-waitu gniazd oraz `setup_tier` pozostają bez zmian; `register_aux_drain` rejestruje hak pomocniczy do opróżniania za pomocą słabych referencji; po włączeniu `fs`, `fs_pool_started` i `fs_pool` odpowiednio zgłaszają i uruchamiają pulę dyskową bieżącego cyklu.
- `EpollWake` implementuje `RemoteWake`, `wake` może być wywoływane w dowolnym wątku. Uchwyt generuje `new_driver`, klon współdzieli ten sam `eventfd`; po zamknięciu pętli wywołanie jest operacją pustą.
- `hio_posix::aux::AuxDrain::drain` zwraca liczbę przetworzonych w tej rundzie wpisów. `submit_wait` wypompowuje zarejestrowane źródła raz przed uśpieniem i raz po powrocie; wpisy wpychane przez wątki główne nie wymagają czekania na timer.

### Topologia i zegary

- `LinuxTopo` z hio_linux_sys implementuje `Topology`, odczytuje dozwolone logiczne CPU i zapewnia `pin_current`, `pin_verify` (przyklejenie do rdzenia).
- `LinuxClock` z hio_linux_sys implementuje `Clock`; `now_ns` odczytuje zegar monotoniczny; `mono_now_ns` zwraca znacznik czasowy w nanosekundach tego samego zegara.
- `platform::IS_NATIVE` wskazuje, czy bieżące kompilacja dotyczy platformy Linux.

### Gniazda i bufor

Wymagana włączona funkcja `net`.

- `UnboundSock` kapsuluje deskryptor jeszcze nie przypisany do żadnej pętli; implementuje `AsRawFd` i `AsFd`, pozwala sprawdzić rodzinę protokołu i typ przez `domain`, `sock_type`, a także przenieść po wartości na docelowy rdzeń.
- `EpollSock` to gniazdo już przysposobione przez pętlę; zapewnia `raw_fd`, `domain`, `sock_type` i `AsRawFd`. Ten typ nie jest przenośny między wątkami; po zamknięciu `raw_fd` zwraca `-1`.
- `EpollBufPool` i `EpollManagedBuf` to odpowiednio aliasy typów `ManagedBufPool` i `ManagedBuf` z [hio_buf](https://docs.rs/hio_buf), współdzielone z innymi backendami.
- `EpollDriver` implementuje `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` i domyślne `sock_drop`; dodatkowo implementuje `NetStdDriver`, zapewniając `sock_from_std_tcp` i `sock_from_std_udp`.
- Nowo utworzone deskryptory są zawsze ustawiane jako nieblokujące z `FD_CLOEXEC`, a `SockCfg` nakłada opcje takie jak ponowne użycie adresów, bufor wysyłki/odbioru i `IPV6_V6ONLY`.

### TCP i wysyłanie pliku

Wymagana włączona funkcja `tcp`.

- `EpollDriver` implementuje `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- `tcp_connect_with` najpierw ukończa zwykłe połączenie, a potem wysyła pierwszy pakiet; asynchroniczne łączenie sygnalizuje gotowość do pisania i używa `SO_ERROR` do rozróżnienia sukcesu od odrzucenia.
- `tcp_recv_managed` akceptuje wyłącznie gotowość czytania dostarczaną przez jądro i wynajmuje bloki z puli według 3-bitowej adaptacyjnej klasy rozmiaru per gniazdo (K1/K2/K4/K16/K64, początkowo K4): gdy odczyt wypełnia pojemność bloku, klasa rośnie; po kolejnych krótkich odczytach spada; `EAGAIN` utrzymuje bieżącą klasę. Ścieżka krytyczna nie wywołuje już `FIONREAD` i nie wymaga `MSG_PEEK` do weryfikacji przestarzałej krawędzi; `FIONREAD` pozostaje jedynie jako publiczny interfejs zapytania o możliwości `NetExtDriver::sock_fionread`.
- Wektorowy odbiór używa `readv`, wektorowa wysyłka używa `sendmsg` z `MSG_NOSIGNAL`; do 16 `iovec` trafia na stos, powyżej przenoszona jest na stertę z limitem `UIO_MAXIOV`. `tcp_send_zc` w `epoll` nie ma ścieżki zero-copy — zachowuje się jak `tcp_send`.
- Gdy jednocześnie włączone są `fs` i `tcp`, `SendFileDriver::send_file_raw` przekazuje zakres pliku do wspólnego szkieletu `send_file_range`; walidacja, wycofywanie bitu pisowalności i klasyfikacja błędów odbywają się w hio_reactor, a ten crate wykonuje tylko jedno wywołanie `sendfile`. Zerowa długość zwraca `Ok(0)` przed ograniczeniem; `sendfile` interpretuje to jako wysłanie do końca pliku. Długość jest obcinana do zakresu możliwego do przedstawienia jako `i64`, a przekroczenie przesunięcia zgłaszane jest jako błąd wyłącznie gdy długość jest większa od zera.
- po włączeniu `ktls` implementacja `AsKtlsFd` w `EpollSock` raportuje za pomocą `ktls_supported` zbuforowany wynik `probe_kernel_tls`, a `install_ktls` po odrzuceniu przez `install_ktls_stream` uchwytów nieprzepływowych instaluje klucze nadawczo-odbiorcze; bit zdolności `ktls` w `EpollDriver` jest równy `all(tcp, ktls)` i przyjmuje wartość fałszywą, gdy funkcja nie jest włączona.

### Przesyłanie UDP

Wymagana włączona funkcja `udp`.

- `EpollDriver` implementuje `UdpDriver`: synchroniczne ustawienia `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynchroniczne odbieranie i wysyłanie `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; nieblokująca ścieżka szybka `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Górna granica pojedynczej partii jest określana przez pojemność partii. Obsługa partii preferuje ukończenie całej partii jednym wywołaniem `recvmmsg` lub `sendmmsg`; gdy jądro nie implementuje tych wywołań, następuje powrót do pakietowego `recvmsg` i `sendmsg`.
- `set_gro` ustawia `UDP_GRO`; `gso_max_seg` bada obsługę `UDP_SEGMENT` jednym próbnym ustawieniem i zwraca limit ładunku według rodziny adresów (IPv4 65507, IPv6 65487), a w przypadku niepowodzenia próby lub resetu zwraca 1; `udp_send_gso` scala segmenty w jedno wywołanie `sendmsg` z flagą `UDP_SEGMENT`, a liczba segmentów jest ograniczona pojemnością segmentacji.
- Adres docelowy gniazda połączanego jest weryfikowany przez buforowane dane o przeciwniku z przysposobienia i `udp_connect`; wysyłka batchowa nie wywołuje `getpeername` dla każdej partii. Przy niezgodności adresu docelowego odrzucenie następuje zgodnie z `EISCONN`.

### Gniazda domeny Unix

Wymagana włączona funkcja `uds`.

- `EpollDriver` implementuje `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`; obsługiwane są ścieżki w systemie plików oraz abstrakcyjne nazwy z początkowym bajtem NUL.
- Gdy `uds_bind` napotka `EADDRINUSE`, najpierw sprawdza ścieżkę; tylko starą pozycję, która nadal jest plikiem gniazda i odrzuca połączenia, usuwa i ponawia — aktywny nasłuchujący i zwykłe pliki pozostają nietknięte.

### Operacje na plikach

Wymagana włączona funkcja `fs`.

- `EpollFile` zapewnia `raw_fd`, `AsRawFd` i `Debug`. Po zamknięciu `raw_fd` zwraca `-1`.
- `EpollDriver` implementuje `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, domyślne `file_drop`, oraz `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` obsługuje `O_DIRECT` i podpowiedzi wyłączania cache'a; odczyt i zapis pozycyjny używają `pread` i `pwrite`, nie przesuwając współdzielonego kursora pliku; `SyncMode::Data` i `Barrier` w `file_sync` korzystają z `fdatasync`, `Full` z `fsync`.
- `EpollDriver` implementuje `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` i `fs_set_time`.

### Sygnały

Wymagana włączona funkcja `signal`.

- `EpollDriver` implementuje `SignalDriver`, `Cap::signal` wynosi `POSIX_SUPPORTED`; zapewniane są `signal_open`, `signal_next` i `signal_close`. Uchwyt sygnału to `hio_linux_sys::signal::LinuxSignal` — ten sam procesowy rejestr sygnałów i obsługa co w backendzie `io_uring`.
- Stan nasłuchiwania jest buforowany na sterowniku: `signal_open` ustawia prawdę, `signal_close` i zamknięcie pętli odświeżają według faktycznego stanu; runda bez nasłuchiwania nie pożycza stanu sygnałów.

### Kompilacja międzyplatformowa

Na celach innych niż Linux korpus crate jest pusty — typy sterownika, sieci, plików i sygnałów nie istnieją. Dzięki temu wyższe workspace'y mogą ukończyć kompilację i kontrolę międzyplatformową na macOS, Windows itp.
