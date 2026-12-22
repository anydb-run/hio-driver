[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Backend Windows dla środowiska wykonawczego hio, przeznaczony dla łańcucha narzędzi MSVC, zaimplementowany bezpośrednio na portach zakończeń i `IoRing` systemu Windows 11, dostarczający jednowątkowej pętli wykonawczej topologię grup procesorowych, wybudzanie między wątkami oraz prymitywy TCP, UDP, gniazd domeny Unix i plików.

Porty zakończeń w systemie Windows nie rozróżniają typów zdarzeń; jedno oczekiwanie może jednocześnie zbierać wiele rekordów zakończeń. `hio_win` tworzy dla każdej pętli prywatny port o współczynniku współbieżności 1, sprowadzając wysyłanie, zbieranie i wybudzanie do jednego wątku; gdy liczba logicznych procesorów przekracza 64, afinicjność jest kodowana w obrębie grupy procesorów. Warstwa plików w systemie Windows 11 przekierowuje zdarzenia zakończeń `IoRing` do tego samego portu za pomocą `NtAssociateWaitCompletionPacket`, a starsze jądra i nieobsługiwane operacje wycofują się do Overlapped.

## Główne cechy

- Wielokrotne grupy procesorowe: `WinTopo` odczytuje rdzenie procesorów, węzły NUMA i afinicjność grup za pomocą `GetLogicalProcessorInformationEx`, a następnie filtruje procesory niedostępne dla procesu przez `GetProcessGroupAffinity`; identyfikator CPU jest kodowany jako `numer_grupy << 6 | bit_w_groupie`, a przy umieszczaniu wywoływane jest `SetThreadGroupAffinity`.
- Zeroalokacyjne sloty zakończeń: każda operacja w trakcie zajmuje 64-bajtowy slot wyrównany do wiersza bufora podręcznego; pierwsze 32 bajty dokładnie pokrywają 64-bitowe `OVERLAPPED`, a adres zwracany przez jądro jest adresem slotu; bufor baz adres stron 4 KB rozstrzyga adresy z powrotem do slotów, obce lub przeterminowane adresy są odrzucane bez dereferencjowania. Jedno wywołanie `GetQueuedCompletionStatusEx` zbiera co najwyżej 256 rekordów.
- Wybudzanie bez wywołań systemowych: `WinWake` koordynuje nadawcę i pętlę docelową za pomocą współdzielonej flagi trójstanowej (działa, powiadomiono, bezczynna); gdy pętla docelowa działa lub ma już oczekujące powiadomienie, modyfikowana jest jedynie flaga atomowa, a rekord wybudzania jest dostarczany przez `PostQueuedCompletionStatus` dopiero, gdy pętla docelowa przejdzie w stan bezczynności.
- Leniwe rozwiązywanie rozszerzonych wskaźników: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` i `WSASendMsg` są pobierane i buforowane raz w każdej pętli według rodziny adresowej; niepowodzenia również są buforowane. Podczas inicjacji każda rodzina adresowa jest testowana za pomocą `XP1_IFS_HANDLES`; gdy jest wspierana, ustawiane są `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` i `FILE_SKIP_SET_EVENT_ON_HANDLE`, dzięki czemu synchroniczne zakończenia nie dostarczają rekordów.
- Przyjęcie zarządzane: `tcp_recv_managed` najpierw czeka na odczytywalność przez `WSARecv` z zerowym rozmiarem bufora; następnie odczytuje liczbę bajtów do odczytu przez `FIONREAD`, pożycza klasę rozmiaru najbliższą podpowiedzi i odczytuje dane w jednej operacji.
- Segmentacja i konsolidacja UDP: `UDP_SEND_MSG_SIZE` zapewnia segmentację po stronie nadawania (USO), maksymalnie 512 segmentów na raz, z limitem obciążenia 65507 bajtów dla IPv4 i 65487 dla IPv6; `UDP_RECV_MAX_COALESCED_SIZE` włącza konsolidację po stronie odbierania (URO), a `UDP_COALESCED_INFO` i klasa ruchu są dekodowane z buforów kontrolnych `WSAMSG` z walidacją granic. Przy adopcji gniazda `SIO_UDP_CONNRESET` wyłącza raportowanie błędów ICMP o niedostępności portu.
- Gniazda domeny Unix: strumieniowe gniazda `AF_UNIX` dostępne od systemu Windows 10; ścieżka jest kodowana jako UTF-8 i zakończona NUL; odrzucane są puste ścieżki, nazwy abstrakcyjne, wewnętrzne NUL i zbyt długie ścieżki; klient przed połączeniem najpierw wiąże trójbajtowy pusty adres. W przypadku `WSAEADDRINUSE` usuwane są wyłącznie przestarzałe pliki gniazd, które nadal są punktami ponownej analizy i dla których testowe połączenie zwraca `WSAECONNREFUSED`.
- Prymitywy plików i katalogów: `IoRing` w systemie Windows 11 obsługuje pozycjonowane odczyty/zapisy i odświeżanie; dopisywanie, operacje metadanych i starsze jądra korzystają z Overlapped; blokujące wywołania takie jak otwarcie z przekroczeniem limitu czasu, zmiana długości i wyliczanie katalogów są przekazywane do jednowątkowego `FsOffload` uruchamianego przy pierwszym użyciu. `TransmitFile` wysyła zakres pliku do gniazda, z limitem 0x7FFF_FFFE bajtów na raz.

## Gating funkcji

| Nazwa funkcji | Włączane łącznie | Nowe możliwości                                                                                       |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Domyślne (brak) | Brak | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Brak     | Implementacje `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`                   |
| `tcp`      | `net`    | Implementacja `TcpDriver`, łączenie przez `AcceptEx`/`ConnectEx`, przekazywanie wektorowe, zarządzane przyjmowanie |
| `udp`      | `net`    | Implementacja `UdpDriver`, wsadowe odczyty/zapisy 64 pakietów, USO/URO, ECN                          |
| `uds`      | `net`    | Implementacja `UdsDriver`, kodowanie ścieżek `AF_UNIX` i odzyskiwanie przestarzałych ścieżek         |
| `fs`       | Brak     | `WinFile`, `IoRingSummary`, implementacja `FsDriver`, wykrywanie `IoRing` i `FsOffload`              |
| `signal`   | Brak     | `WinSignal`, implementacja `SignalDriver`, `simulate_ctrl_event`                                    |

Gdy jednocześnie włączono `fs` i `tcp`, `WinDriver` dodatkowo implementuje `SendFileDriver` i dostarcza `send_file_handle` oraz `send_file_raw`, wykonując transfer z pliku do gniazda przez `TransmitFile`.

## Układ plików

- `src/lib.rs`: organizacja modułów, gating funkcji i publiczne eksporty z korzenia crate.
- `src/error.rs`: `WinError` i konwersja do `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tabela slotów, bufor adresów stron i zbieranie portów zakończeń.
- `src/topo.rs`: `WinTopo`, wykrywanie grup procesorów i NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: trójstanowa flaga wybudzenia i wybudzanie przez `PostQueuedCompletionStatus`, implementacja `WinWake`.
- `src/ioring.rs`: dynamiczne ładowanie `IoRing`, `IoRingBridge`, `IoRingSummary` i kojarzenie pakietów oczekiwania.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, buforowanie rozszerzeń Winsock i kodowanie adresów.
- `src/tcp.rs`: implementacja `TcpDriver`, `AcceptEx`/`ConnectEx`, przekazywanie wektorowe, zarządzane przyjmowanie i `TransmitFile`.
- `src/udp.rs`: implementacja `UdpDriver`, wsadowe odczyty/zapisy, komunikaty kontrolne USO/URO i wycofanie pakiet po pakiecie.
- `src/uds.rs`: implementacja `UdsDriver`, kodowanie adresów lokalnych i odzyskiwanie przestarzałych ścieżek.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` i prymitywy plików Overlapped.
- `src/signal.rs`: subskrypcja zdarzeń konsoli i `WinSignal`.
- `examples/wake_cancel.rs`: demonstracja wybudzania między wątkami, opróżniania pomocniczego, tymczasowego wysyłania i odzyskiwania bezczynnych.

## Użycie i interfejs

Poniższy kompletny, uruchomiany przykład odpowiada `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### Podstawowy sterownik i wybudzanie między wątkami

- `WinPlatform` implementuje `Platform`, `probe_topo` zwraca `WinTopo`, `new_driver` tworzy `Rc<WinDriver>` przypięty do bieżącego wątku oraz `WinWake` możliwy do przekazania między wątkami; równoważnie można użyć `WinDriver::new`.
- `WinDriver` implementuje `IoDriver`: `flush_submit` najpierw opróżnia źródła pomocnicze i dostarczanie sygnałów, a przy włączonym `fs` dodatkowo spłukuje kolejkę pierścieniową; `submit_wait(None)` czeka na zakończenie, wybudzenie lub sygnał, `Some(d)` ogranicza czas oczekiwania, a zerowy czas wykonuje jedno nielczące zbieranie; `reclaim_idle` odzyskuje strony bezczynnych slotów, osierocone obciążenia i przeterminowane słabe haczyki; dostępne są również `has_dirty_reclaim`, `raw_poll_handle` i `local_wake`.
- `WinDriver` zawiera w sobie `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` i `nop_with_buf`; po włączeniu `net` dostępny jest `wsa_ext_query_cnt`.
- `AuxDrain::drain` zwraca liczbę elementów przetworzonych w bieżącej rundzie. `submit_wait` opróżnia zarejestrowane źródła przed wejściem do jądra i po powrocie, dzięki czemu elementy wysłane przez wątek główny nie muszą czekać na timer, a elementy z innych wątków docierają razem z wybudzeniem.
- `WinWake` implementuje `RemoteWake`, `wake` można wywołać z dowolnego wątku. Po zamknięciu deskryptora wywołanie staje się operacją pustą; gdy pętla docelowa działa lub ma oczekujące powiadomienie, modyfikowana jest tylko wspólna flaga, a rekord wybudzania jest dostarczany dopiero, gdy pętla docelowa jest bezczynna. `post_cnt` liczy rzeczywiste dostarczenia do jądra.

### Wykrywanie topologii i zegar

- `WinTopo` implementuje `Topology`, odczytuje rdzenie procesorów, węzły NUMA i grupy procesorów, filtruje według grup dostępnych dla procesu i sortuje `allowed_cpu_li` po węźle, fizycznym rdzeniu i numerze. `pin_current` przypina bieżący wątek przez afinicjność grupową, `pin_verify` odczytuje i weryfikuje numer grupy oraz maskę.
- `WinClock` implementuje `Clock`, `now_ns` i `mono_now_ns` odczytują licznik wydajności; częstotliwość jest odczytywana i buforowana tylko przy pierwszym zapytaniu, konwersja używa 128-bitowej wartości pośredniej, aby uniknąć przepełnienia.
- Moduł `platform` istnieje wyłącznie w buildach Windows, `IS_NATIVE` jest zawsze prawdziwy.

### Ogólne gniazda i bufor

Wymaga włączenia funkcji `net`.

- `UnboundSock` kapsułkuje deskryptory jeszcze nie przypisane do żadnej pętli, implementuje `AsRawSocket` i `AsSocket`, umożliwia przeglądanie rodziny protokołów i typu przez `domain` i `sock_type` oraz przenoszenie między wątkami przez wartość.
- `WinSock` to gniazdo już zaadoptowane przez pętlę; dostarcza `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` i `is_bound`, implementuje `AsRawSocket`; po włączeniu `tcp` dodatkowo implementuje `AsKtlsFd`. Przy destruowaniu najpierw anuluje wszystkie operacje w trakcie dla tego deskryptora, a następnie zamyka deskryptor.
- `WinBufPool` dostarcza `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` i `mapped_byte_cnt`; `WinManagedBuf` dostarcza `len`, `cap`, `is_empty`, `class`, `as_slice` oraz implementuje `Deref<[u8]>` i `AsRef<[u8]>`.
- `WinDriver` implementuje `NetDriver`, dostarczając `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` i `sock_close`. Wszystkie gniazda są otwierane w trybie nakładającym i nieodziedziczanym oraz ustawiane jako nielczące; przy adopcji są wiązane do portu bieżącej pętli, a zgodnie z `SockCfg` stosowane są ponowne użycie adresów, `TCP_NODELAY`, buforowanie odbioru/nadawania i `IPV6_V6ONLY`.

### Transmisja TCP

- Po włączeniu funkcji `tcp`, `WinDriver` implementuje `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- `tcp_accept_unbound` przyjmuje przez `AcceptEx`; nowy deskryptor jest otwierany poza portem i może być najpierw przeniesiony do innego rdzenia, a następnie zaadoptowany; `tcp_connect` i `tcp_connect_with` nawiązują połączenie przez `ConnectEx`, ten drugi wysyła pierwszy pakiet wraz z uściskiem.
- Przekazywanie wektorowe ma limit 16 wewnętrznych `WSABUF`; powyżej tego limitu bufor jest przenoszony na stertę. `tcp_send_zc` jest równoważne `tcp_send` – nakładające nadawanie samo w sobie już nie kopiuje bufora strony wywołującej.
- `tcp_recv_managed` czeka na odczytywalność przez `WSARecv` z zerowym rozmiarem; po odczycie `FIONREAD` pożycza blok puli o najmniejszym rozmiarze zgodnie z podpowiedzią; gdy dane zostały pobrane przez innego czytelnika, zwraca blok puli i ponownie czeka.
- Gdy jednocześnie włączono `fs` i `tcp`, `WinDriver::send_file_handle` i `SendFileDriver::send_file_raw` przenoszą dane blokami przez `TransmitFile`, z limitem 0x7FFF_FFFE bajtów na blok; przy przedwczesnym zakończeniu pliku zwracana jest liczba wysłanych bajtów.

### Przetwarzanie wsadowe i segmentacja UDP

Wymaga włączenia funkcji `udp`.

- `WinDriver` implementuje `UdpDriver`, obejmujący synchroniczną konfigurację (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchroniczne pojedyncze i wsadowe odczyty/zapisy (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) oraz nieblokujące ścieżki szybkie (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Limit wsadowy to 64 datagramów, segmentowane nadawanie co najwyżej 512 segmentów. `gso_max_seg` odczytuje `UDP_SEND_MSG_SIZE`, aby sprawdzić, czy dostawca obsługuje USO; przy obsłudze zwraca pełny budżet obciążenia, w przeciwnym razie 1; błędy braku obsługi segmentacji lub przekroczenia limitu automatycznie wycofują się do nadawania pakiet po pakiecie.
- `set_gro` przełącza konsolidację odbioru przez `UDP_RECV_MAX_COALESCED_SIZE`; niedostępny dostawca ignoruje to ustawienie. Bufory kontrolne wiadomości odbieranych są weryfikowane pozycję po pozycji zgodnie z długością i przesunięciem; przy obcięciu lub uszkodzeniu dekodowanie jest zatrzymywane.
- `set_tos_ecn` zapisuje `IP_TOS` dla IPv4 oraz `IPV6_TCLASS` dla IPv6; strona odbierająca pobiera dwa dolne bity klasy ruchu dołączonej przez `IP_RECVTOS` lub `IPV6_RECVTCLASS` jako kod ECN.
- Gniazda datagramowe przy adopcji ustawiają `SIO_UDP_CONNRESET = FALSE`, zapobiegając pojawianiu się ICMP o niedostępności portu jako `WSAECONNRESET` przy kolejnych odbiorach; jednocześnie włączane jest `IP_RECVTOS`, a dla IPv6 dodatkowo `IPV6_RECVTCLASS` i `IP_RECVTOS`.

### Gniazda domeny Unix

Wymaga włączenia funkcji `uds`.

- `WinDriver` implementuje `UdsDriver`, dostarczając `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`.
- Ścieżka musi być ścieżką systemu plików kodowalną jako UTF-8; puste ścieżki, nazwy abstrakcyjne z NUL jako pierwszym bajtem, wewnętrzne NUL oraz długości, których wraz z końcowym NUL nie zmieści się w `sun_path`, są odrzucane.
- Windows wymaga, aby gniazdo docelowe `ConnectEx` miało najpierw adres lokalny, dlatego klient najpierw wiąże trójbajtowy pusty adres; `AcceptEx` przy każdym przyjęciu rezerwuje pełne przechowywanie adresów po obu stronach oraz margines wymagany przez dokumentację.
- Przy `WSAEADDRINUSE` `uds_bind` sprawdza dany wpis: usuwane i ponawiane są wyłącznie przestarzałe pliki gniazd, które nadal są punktami ponownej analizy i dla których testowe połączenie zwraca `WSAECONNREFUSED`; aktywni nasłuchujący, zwykłe pliki, katalogi i linki symboliczne pozostają bez zmian.

### Operacje na plikach i nadawanie bez kopiowania

Wymaga włączenia funkcji `fs`.

- `WinFile` implementuje `AsRawHandle` i `Debug`. Deskryptor jest przechowywany jako `Rc<OwnedHandle>`, każda operacja w trakcie posiada własną kopię; po anulowaniu future i porzuceniu wartości zamknięcie wykonuje ostatni właściciel.
- `WinDriver` implementuje `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` oraz `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` i `file_write_at` są wysyłane do `IoRing`, gdy jest dostępne; dopisywanie i nieobsługiwane deskryptory plików korzystają z Overlapped; `file_sync` woli odświeżanie pierścieniowe, a przy niepowodzeniu przekazuje do `FsOffload`; `file_set_len` i `file_alloc` są realizowane przez `SetFileInformationByHandle` z `FileEndOfFileInfo` i `FileAllocationInfo`, to drugie powiększa rezerwację bez możliwości zmniejszenia; `file_advise` nie zmienia danych i zwraca sukces.
- `overlapped_read_at` i `overlapped_write_at` wymuszają ścieżkę portu zakończeń, ułatwiając zweryfikowanie gałęzi wycofania na jądrze obsługującym pierścień. `fs_offload_pending_cnt` i `fs_offload_orphan_cnt` monitorują niezakończone oraz anulowane, ale niezgromadzone zadania.
- `FsOffload` jest uruchamiany przy pierwszym blokującym wywołaniu plikowym; jeden wątek wykonuje otwieranie, synchronizację, zmianę długości, prealokację oraz operacje metadanych i katalogowe; zadania są dostarczane przez kanał, wyniki zakończenia i jedno wybudzenie wracają do pętli; przy wyjściu z pętli najpierw zamykany jest kanał, a następnie oczekuje się na zakończenie wątku.
- `ioring_info` zwraca `Option<IoRingSummary>`, w którym `version`, `sq_size`, `cq_size` oraz `can_read`, `can_write`, `can_flush`, `can_cancel` opisują bieżący pierścień; `ioring_sentinel_cnt` i `ioring_cqe_cnt` liczą rekordy wybudzania i elementy zakończeń. Gdy pierścień jest niedostępny, wszystkie operacje pozostają w trybie wycofania do Overlapped.

### Sygnały konsolowe

Wymaga włączenia funkcji `signal`.

- `WinSignal` jest deskryptorem subskrypcji zdarzeń konsoli, `WinDriver` implementuje `SignalDriver`: `signal_supported` zwraca `SignalSet::SHUTDOWN`, obejmujący przerwanie, wyjście, zamknięcie, wylogowanie i terminację (`CTRL_CLOSE_EVENT` jest mapowane do `SignalKind::Close`, `SignalKind::Hangup` jest dostarczane wyłącznie przez Unix, w tym przypadku zwracane jest jako nieobsługiwane); `signal_open` weryfikuje żądany zestaw, `signal_next` czeka na kolejne dostarczenie. Deskryptor odnosi się słabo do swej pętli; po zniszczeniu pętli wywołanie zwraca błąd; użycie deskryptora przez sterownik innej pętli jest odrzucane, `signal_close` potrafi zwalniać subskrypcję w sposób idempotentny. Przed otwarciem nowego deskryptora najpierw zbiera się historyczne dostarczenia, wydarzenia nie są odtwarzane na nowym deskryptorze.

### Cross-build poza Windows

W celach innych niż Windows nie kompiluje się modułów sterowników, sieci, plików i sygnałów; eksportowane są wyłącznie `WinError` oraz `From<WinError> for io::Error`, moduł `platform` również nie istnieje. Dzięki temu wyższe warstwy workspace mogą wykonać kompilację i weryfikację międzyplatformową w środowiskach takich jak Linux, macOS itp.
