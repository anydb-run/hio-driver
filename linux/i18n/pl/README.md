# hio_linux

Backend Linuksa runtime'u hio; zapewnia jednocześnie pętlę zdarzeń `io_uring` (tryb ukończenia) i pętlę zdarzeń `epoll` (tryb gotowości), dostarczając pętli wykonawczej na pojedynczym jądrze: wykrywanie topologii, wybudzanie międzywątkowe, stałe sloty plików, TCP, TLS jądra, partycjonowane przetwarzanie i agregację segmentów UDP, gniazda domen Unix oraz primitive asynchroniczne plików.

Jeden artefakt publikacyjny automatycznie wybiera backend w zależności od środowiska uruchomieniowego: nowe jądra korzystają z `io_uring`, starsze jądra lub ograniczone kontenery przechodzą na `epoll`. Obie pętle współdzielą ten sam zestaw typów publicznych; `LinuxDriver` i poszczególne uchwyty są enumami backendów w fazie kompilacji, więc warstwa protokołowa nie musi znać implementacji faktycznej.

Żądania jądra w trybie ukończenia utrzymują bufor i stan deskryptora do momentu powrotu, a zwykłe wątki systemowe nie przynależą do żadnego pierścienia. `hio_linux` przypina instancje pierścieni, sloty w toku oraz pulę buforów do pojedynczego jądra roboczego, współdzieląc między wątkami jedynie uchwyt wybudzania `LinuxWake`; wybudzanie preferuje wspólną atomową flagę czujności, a jądra robocze w tym samym procesie mogą bezpośrednio dostarczać zdarzenia ukończenia przez pierścień komunikacyjny.

## Kluczowe cechy

- Automatyczna adaptacja podwójnego backendu: `LinuxBackend` rozróżnia tryb automatyczny, wymuszenie `io_uring` i wymuszenie `epoll`; tryb automatyczny zapisuje wynik wykrywania do procesowego cache'u trójsztatnego (nieznany, dostępny, niedostępny). W stanie nieznanym najpierw sprawdza `io_uring_disabled`, a następnie faktycznie tworzy pierścień – sukces oznacza dostępność, odrzucenie możliwości oznacza niedostępność; gdy stan to dostępny, tworzy pierścień bezpośrednio, a jeśli w trakcie działania zostanie zablokowany, zmienia stan na niedostępny; gdy stan to niedostępny, bezpośrednio używa `epoll`. Tymczasowy brak zasobów powoduje jedynie przejście, bez zmiany cache'u.
- Błąd natychmiast oznacza przejście: gdy `io_uring_setup` zwróci `ENOSYS`, `EPERM`, `EACCES` lub `EINVAL`, stan oznaczany jest jako trwale niedostępny i przełączanie na `epoll`; systemy z `io_uring_disabled=2` nie podlegają wykrywaniu. Pozostałe błędy poza tymczasowym brakiem zasobów są przekazywane dalej bez zmian i nie są cache'owane.
- Uchwyty między backendami natychmiast zgłaszają błąd: przekazanie gniazda lub pliku z pętli `epoll` sterownikowi `io_uring` zwraca `InvalidInput` i nie dotyka deskryptorów nienależących do danej pętli.
- Interfejs jądra bez obudowy: wpisy kolejki wysyłki, kolejki ukończenia i współdzielona głowa ringa są odwzorowane bajt w bajt zgodnie z ABI jądra, weryfikowane asercjami rozmiaru i przesunięcia w czasie kompilacji, bez bibliotek obudowywanych przez stronę trzecią.
- Progresywna negocjacja funkcji: inicjalizacja ringa cofa flagi `EINVAL` w zależności od poziomu wsparcia wersji jądra; detekcja kodów operacji i rejestracja deskryptorów ringa są włączane best-effort, a przy braku wsparcia cofają się do ścieżki uniwersalnej。
- Hybrydowe budzenie międzyrdzeniowe: `LinuxWake` przechowuje flagę przebudzenia, `eventfd` i deskryptor docelowego ringa; gdy docelowy rdzeń nie śpi, nie jest wywoływany system call; między rdzeniami roboczymi woli dostawę zero-handle przez `IORING_OP_MSG_RING`, a zwykłe wątki cofają się do `eventfd`。
- Asynchroniczne anulowanie i odzyskiwanie osieroconych zasobów: `OpFuture` w stanie in-flight po odrzuceniu przekazuje własność bufora do kontekstu slotu i ustawia asynchroniczne anulowanie w kolejce; po opóźnionym powrocie jądra uwalnia bufor, wypożyczony blok ringu buforów lub nowo otrzymany deskryptor。
- Pojedyncze przesłanie z oczekiwaniem: odpytywanie zdarzenia wybudzenia i przesłanie zgromadzonych operacji trafiają do jądra w ramach jednego wywołania `submit_and_wait(1, ...)`, więc cykl oczekiwania nie wymaga już dodatkowego wywołania systemowego do przesłania operacji.
- Ponowne wykorzystywanie buforów tymczasowych: otwieranie plików przy użyciu krótkich ścieżek i niewielkie operacje typu scatter-gather współdzielą pulę `ScratchPool` w sterowniku; bufory ścieżek i tablice `iovec` są ponownie wykorzystywane w kolejnych turach, a w czasie bezczynności ich odzyskiwanie jest ograniczane zgodnie z limitem retencji.
- Jednokrotne wyszukiwanie slotu: zdarzenie zakończenia jednym wywołaniem `get_checked_mut` jednocześnie sprawdza generację i pobiera slot; zakończenia zwolnionych lub nieaktualnych operacji są bezpośrednio odrzucane, bez ponownego przeszukiwania tabeli.
- Synchroniczna destrukcja: `LinuxFile` i `LinuxSock` współdzielą jednowątkowy `Rc<OwnedFd>`, a każda operacja w toku przechowuje własny klon; `Drop`, korzystając z domyślnych metod `file_drop` / `sock_drop`, anuluje operację i bezpiecznie zwalnia zasób w wątku wywołującym, bez kolejkowania zadań.
- Warunkowe odzyskiwanie zasobów w czasie bezczynności: `has_dirty_reclaim` jest ustawiana tylko wtedy, gdy w alokatorze slab znajdują się strony nadające się do odzyskania, zarejestrowano hak odzyskiwania lub bufor tymczasowy przekracza limit retencji; dzięki temu pętla bezczynności może blokować się bezterminowo, nie wykonując pustych obrotów.
- Prostopadłe fragmenty funkcji: `uring`, `poll` oraz `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` są niezależnie bramkowane w kompilacji; cele inne niż Linux kompilują do pustej biblioteki, zapewniając, że górna przestrzeń robocza może ukończyć sprawdzanie wieloplatformowe.
- Wykrywanie sprzętu i środowiska: wspólne wykrywanie topologii odczytuje `cpu_capacity` każdej dozwolonej jednostki CPU podczas jednej iteracji; migawka bezpośrednio dostarcza ostateczną klasyfikację Perf/Eff (lista `/sys/devices/cpu_atom/cpus` oraz wartości skrajne `cpu_capacity`; gdy brak jest obu informacji, uznaje się Perf); moduł `tune` w łańcuchu anatomicznym cgroup v2 bieżącego procesu sprawdza `cpu.max` (lub w przypadku v1 — `cpu.cfs_quota_us` w montowaniu `cpu,cpuacct`), aby określić przydział CPU, a także wykrywa tryb niskiego poboru mocy na podstawie poziomu platformy ACPI lub stanu baterii; `ProfileEnv` jest składany przez konstruktor uruchomieniowy `hio` i przenosi wyłącznie podstawowy rozmiar strony oraz wartości wstępne — przydział, tryb niskiego poboru mocy i migawka topologii są uwzględniane przy wyprowadzaniu `HardwareProfile`. `probe_eff_cpu_li` w ramach tego samego wykrywania dostarcza listę rdzeni o wysokiej efektywności energetycznej, `confine_eff_cpu` ogranicza blokujące wątki robocze do tego zbioru, a `bind_local_numa` ustawia `MPOL_PREFERRED` dla węzła NUMA pierwszego dozwolonego rdzenia; wywołujący, którzy już posiadają topologię, używają zamiast tego `bind_local_numa_node` do bezpośredniego określenia węzła; w przypadku braku wsparcia jądra, niewystarczających uprawnień lub przekroczenia zakresu węzłów zwracane jest `false` bez zgłaszania błędu.
- Wspólne primitive Linuksa: topologia, zegar, silnik sygnałów, partycjonowane skanowanie katalogów, wywoływanie procesów, pamięć współdzielona, monitorowanie plików i TLS jądra są centralnie implementowane przez [hio_linux_sys](https://docs.rs/hio_linux_sys); ten crate tylko wiąże umowy i reeksportuje.

## Gateowanie funkcji

- Domyślne funkcje (`uring`, `poll`): można wybrać jeden z dwóch backendów
- `uring` (wraz z włączeniem `hio_uring`): pętla typu completion `io_uring` oraz stałe kody operacji surowego pierścienia `hio_uring`
- `poll` (wraz z włączeniem `hio_epoll`): pętla typu ready `epoll`
- `net` (wraz z włączeniem `hio_posix/net` oraz obu backendów `net`): współdzielone przez oba backendy `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; tabela stałych slotów plików `io_uring`
- `tcp` (wraz z włączeniem `net`, `hio_posix/tcp` oraz obu backendów `tcp`): `TcpDriver`; zarządzanie pierścieniem buforów `io_uring` do odbioru pakietów (w tym ponowne uzupełnianie przy `ENOBUFS`) oraz `SEND_ZC`; sterowanie odbiorem i wysyłaniem przez pętlę ready `epoll`
- `ktls` (wraz z włączeniem `hio_linux_sys/ktls`): instalacja kluczy `SOL_TLS` / `TCP_ULP`; przy jednoczesnym włączeniu `tcp` klasa `LinuxSock` implementuje `AsKtlsFd`; po włączeniu tej funkcji `ktls_supported` raportuje wyniki wykrywania, a `install_ktls` instaluje klucze odbioru i wysyłania za pośrednictwem `install_ktls_stream`
- `udp` (wraz z włączeniem `net`, `hio_posix/udp` oraz obu backendów `udp`): `UdpDriver`, masowy odbiór i wysyłanie, `set_ttl` / `dont_frag_ok` oraz szybka ścieżka nieblokujących wyskoków; `io_uring` dodatkowo obsługuje segmentację i agregację GSO/GRO
- `uds` (wraz z włączeniem `net`, `hio_posix/uds` oraz obu backendów `uds`): implementacja `UdsDriver`, asynchroniczne nawiązywanie połączeń, odbiór i wysyłanie dla ścieżek `AF_UNIX` oraz gniazd abstrakcyjnych
- `fs` (wraz z włączeniem `hio_posix/fs`, `hio_linux_sys/fs` oraz obu backendów `fs`): `LinuxFile`, operacje odczytu i zapisu w określonych punktach w `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, alokacja wstępna oraz zarządzanie katalogami
- `signal` (wraz z włączeniem `hio_posix/signal`, `hio_linux_sys/signal` oraz obu backendów `signal`): `SignalDriver`, `LinuxSignal`; oba backendy współdzielą obsługę `sigaction` oraz sloty deskryptorów przebudzenia
- `shm` (wraz z włączeniem `hio_linux_sys/shm` oraz obu backendów `shm`): `ShmDriver` i `LinuxShm`
- `proc` (wraz z włączeniem `hio_linux_sys/proc` oraz obu backendów `proc`): `ProcSpawnDriver`, `proc_spawn` i `proc_kill`
- `tty` (wraz z włączeniem `hio_posix/tty` oraz obu backendów `tty`): `TtyDriver` i `PosixRawGuard`
- `watch` (wraz z włączeniem `hio_linux_sys/watch` oraz obu backendów `watch`): `WatchDriver`, nasłuchiwanie katalogów, oczekiwanie na zakończenie procesów, oczekiwanie na surowe deskryptory oraz `LinuxMountWatch` / `LinuxMountWatchHandle`

Wymagana co najmniej jedna z funkcji: `uring` lub `poll`, inaczej kompilacja celu Linuxa zakończy się niepowodzeniem. Przy jednoczesnym włączeniu `fs` i `tcp`, `LinuxDriver` dodatkowo implementuje `SendFileDriver`: `io_uring` – przez pool rurek i `splice`, `epoll` – przez `sendfile`.

## Układ plików

Ten crate zawiera jedynie wybór backendu i przenośną warstwę uchwytów; implementacje obu pętli zdarzeń znajdują się w odpowiednich crate'ach backendowych.

- `src/lib.rs`: organizacja modułów, gateowanie funkcji i publiczne eksporty z korzenia crate.
- `src/tune.rs`: typy jąder P/E i lista jąder efektywnościowych, kwota CPU cgroup, stan niskiego zużycia oraz wykrywanie lokalnego przypisania NUMA.
- `src/select/mod.rs`: wybór `LinuxBackend`, jednorazowe wykrywanie oraz przekazywanie kontraktów między `LinuxDriver` / `LinuxWake` / `LinuxPlatform` a poszczególnymi wyliczeniami deskryptorów; makra deklaratywne takie jak `forward!`, `forward_pair!`, `forward_async_triple!` generują implementacje przekazywania w zależności od wariantu.
- `src/select/cache.rs`: trzystanowe cache dostępności `io_uring` na poziomie procesu (nieznana, dostępna, niedostępna); wszystkie rdzenie robocze współdzielą wynik tego samego wykrywania.
- `src/select/fut.rs`: bezpośrednie przekazywanie do future w zależności od backendu, bez dodatkowej warstwy korytyn — co eliminuje potrzebę kolejnego odpytywania i powielania maszyny stanów.
- `src/select/net.rs`: współdzielone przez oba backendy `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` oraz instalacja kluczy `AsKtlsFd` w `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: przekazywanie umów sterowników do `io_uring` lub `epoll` w zależności od aktywnego backendu.
- Topologia, zegar, silnik sygnałów, wsadowe skanowanie katalogów, tworzenie procesów, pamięć współdzielona, monitorowanie plików oraz TLS w jądrze są zaimplementowane przez hio_linux_sys; korzeń crate jedynie ponownie eksportuje `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` oraz interfejs kTLS.
- Implementacja `io_uring` w trybie ukończenia (ABI jądra, pierścienie, anulowanie, wybudzanie, gniazda, pierścienie buforów i primitive plików) znajduje się w [hio_uring](https://docs.rs/hio_uring).
- Implementacja `epoll` w trybie gotowości znajduje się w [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demonstracja budzenia międzywłókien, asynchronicznej operacji noop i zwracania buforów po przekroczeniu limitu czasu.

## Użycie i interfejs

Poniższy kompletny, działający przykład odpowiada `examples/wake_cancel.rs`:

```rust
//! Mieszane wybudzanie, asynchroniczne no-op i zwrot buforu po czasie na pojedynczej pętli zdarzeń Linuksa.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Pętla io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Uruchomienie dema.
  pub fn run() -> io::Result<()> {
    // Surowe no-op i sloty czasu istnieją tylko w backendzie trybu ukończenia.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Zwykłe wątki systemowe nie posiadają pierścienia, więc mogą jedynie zwiększać licznik zdarzeń.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynchroniczne no-op są ukończone przez tę samą pętlę.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Czas zachowuje bufor na żywo; po wygaśniu zwraca go bez zmian.
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Wybór backendu

- `LinuxBackend::Auto` domyślnie wykonuje automatyczne wykrywanie: zmienna środowiskowa `HIO_LINUX_BACKEND` ma priorytet, następnie odczyt `/proc/sys/kernel/io_uring_disabled`, w końcu jednorazowa weryfikacja przez rzeczywiste `io_uring_setup`; pomyślnie utworzony pierścień jest używany bezpośrednio, bez tworzenia dodatkowego pierścienia testowego.
- `HIO_LINUX_BACKEND` przyjmuje `auto`, `uring`, `io_uring`, `epoll` i `poll`; inne wartości zwracają `InvalidInput`.
- `LinuxDriver::with_backend` może jawno wymusić backend; request backendu nieprzekompilowanego zwraca `Unsupported`.
- `LinuxDriver::backend` zwraca faktycznie używany `IoUring` lub `Epoll`.
- `LinuxPlatform::new_driver` jest równoważne `LinuxDriver::new`, używając trybu automatycznego.

### Podstawowy driver i międzyrdzeniowe budzenie

- `LinuxPlatform` implementuje `Platform`, tworząc przez `new_driver` powiązany z bieżącym wątkiem `Rc<LinuxDriver>` oraz przekazywalny między wątkami `LinuxWake`.
- `LinuxDriver` implementuje `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) oraz udostępnia `cfg`, `live_slot_cnt`, `as_uring` i `as_epoll`. Metody typu completion oraz metody obserwacji pętli (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) należą do konkretnej pętli i są wywoływane po uzyskaniu `UringDriver` przez `as_uring()`.
- `LinuxWake` implementuje `RemoteWake`; `wake` jest do użytku zwykłych wątków, `wake_from_core` – gdy wątek wywołujący posiada sterownik i obie strony to `io_uring` – preferuje bezpośrednie dostarczenie przez pierścień komunikacyjny, inaczej przechodzi na `eventfd`.

### Wykrywanie topologii i zegar

- `LinuxTopo` implementuje `Topology`, odczytując CPU systemu, węzły NUMA, grupy hyperthreadingu oraz ograniczenia cpuset/cgroup i zapewniając wiązanie afinicji rdzeni.
- `LinuxClock` implementuje `Clock`; `mono_now_ns` zwraca monotoniczny znacznik czasu w nanosekundach.
- `platform::IS_NATIVE` wskazuje, czy bieżący build jest skierowany na platformę Linux.

### Uniwersalne gniazda i tabela plików o stałym rozmiarze

Wymaga włączenia funkcji `net`.

- `UnboundSock` encapsuluje surowy deskryptor gniazda jeszcze nieprzypięty do konkretnej pętli zdarzeń (implementuje `AsRawFd` i `AsFd`; `domain` / `sock_type` – przeglądanie rodziny i typu protokołu); można go przenieść do docelowego jądra przez `sock_adopt`.
- `LinuxSock` składa się z wariantu `io_uring` lub `epoll`; zapewnia `raw_fd`, `domain`, `sock_type` i `detach_fd`; wariant `io_uring` ma dodatkowo indeks stałego slotu pliku `fixed_idx`, a przy destrukcji własności automatycznie wyrejestrowuje slot i zamyka deskryptor.
- `LinuxBufPool`, `LinuxManagedBuf` oraz `LinuxManagedBufRaw` udostępniają bufor odbiorczy zarządzany w arenach na poziomie stron, umożliwiają obserwację `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` oraz bezpośrednie `alloc` wynajęcia jednego bufora (zwracając `IoResult`); przy jednoczesnym włączeniu `tcp` wariant `io_uring` posiada dodatkowo `pbuf_active`, `pbuf_inc` i `enobuf_cnt` — trzy obserwatory zwracają `None` dla puli `epoll` (backend typu ready nie posiada provided buffer ring), pula completion zawsze zwraca konkretne wartości; wariant `epoll` wynajmuje bufor na żądanie, na podstawie podpowiedzi jądra dotyczących liczby bajtów.
- Oba backendy `LinuxDriver` implementują `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, domyślny `sock_drop`); obserwacja stałej tabeli plików (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) pod `epoll` zwraca zera.

### Transmisja TCP i szyfrowanie jądra

- Po włączeniu funkcji `tcp`, `LinuxDriver` implementuje `TcpDriver`, obejmując `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (wspiera nawiązywanie TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- Przy jednoczesnym włączeniu `tcp` i `ktls` eksportowane są stałe `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` oraz struktury z serii `TlsCryptoInfo`. Implementacja `AsKtlsFd` w `LinuxSock` za pomocą `ktls_supported` raportuje buforowany wynik `probe_kernel_tls`, a `install_ktls` po odrzuceniu przez `install_ktls_stream` uchwytów niebędących strumieniami wstrzykuje klucze nadawcze i odbiorcze.

### Partia UDP i agregacja segmentów

Wymaga włączenia funkcji `udp`.

- `LinuxDriver` implementuje `UdpDriver`, obejmując konfigurację synchroniczną (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynchroniczne przesyłanie pojedynczych pakietów i wsadowe (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) oraz szybkie ścieżki nieblokujące (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Maksymalny rozmiar pojedynczej partii jest określany przez pojemność partii; limit ładunku pojedynczego pakietu GSO konwerguje w zależności od rodziny protokołów do 65507 bajtów dla IPv4 i 65487 bajtów dla natywnego IPv6 (w przypadku niepowodzenia lub degradacji sondowania `gso_max_seg` zwracana jest wartość 1); gdy jądro nie obsługuje `UDP_SEGMENT` lub zgłasza błąd przekroczenia limitu, następuje automatyczny podział lub przełączenie na ścieżkę `sendmmsg` w celu wysłania danych.

### Gniazda domeny Unix

Wymaga włączenia funkcji `uds`.

- `LinuxDriver` implementuje `UdsDriver`, dostarczając `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`; obsługuje gniazda ścieżkowe i abstrakcyjnej przestrzeni nazw.

### Operacje na plikach i zero-copy wysyłka

- Po włączeniu funkcji `fs` eksportowane jest `LinuxFile` (`raw_fd` i `AsRawFd`); `LinuxDriver` implementuje `FsDriver`: `Cap::direct_io` jako true, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (pod `io_uring` `SyncMode::Data` i `SyncMode::Barrier` przez `IORING_FSYNC_DATASYNC`, pod `epoll` odpowiednio `fdatasync`; `SyncMode::Full` przez `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, domyślny `file_drop`, oraz `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Przy jednoczesnym włączeniu `fs` i `tcp`, `LinuxDriver` implementuje `SendFileDriver::send_file_raw`: `io_uring` – cache'uje parne rurki w jądrze i asynchronicznie przenosi zakresy plików do gniazda strumieniowego przez `splice`; `epoll` – używa `sendfile(2)` do tego samego zero-copy.
- `io_uring` obsługuje buforowanie stałe: `register_buf_li` rejestruje `IORING_REGISTER_BUFFERS` z listą `IoSliceRaw`; `file_read_fixed_at` i `file_write_fixed_at` używają indeksu slotu przez `READ_FIXED` / `WRITE_FIXED`, eliminując koszt blokowania stron przy każdej transakcji; `unregister_buf_li` wyrejestrowuje, a destrukcja sterownika automatycznie wyrejestrowuje przed zamknięciem pierścienia.
- `register_buf_li` to metoda `unsafe`: podczas rejestracji adres i długość bufora muszą pozostać ważne i nie mogą być zwalniane ani przydzielane ponownie. Backend `epoll` nie ma stałej tabeli buforów – rejestracja zwraca `Unsupported`, wyrejestracja jest no-op.

### Cross-build poza Linuksem

Na celach innych niż Linux nie są eksportowane sterowniki, typy sieciowe i plikowe; ciało crate'u jest puste, zapewniając, że górna przestrzeń robocza może ukończyć kompilację i sprawdzanie wieloplatformowe (macOS, Windows itp.).
