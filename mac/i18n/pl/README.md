# hio_mac

Backend macOS dla runtime hio, implementowany bezpośrednio na interfejsie `kevent64` kqueue, zapewniający pętli wykonawczej na jednym rdzeniu zarządzanie topologią i klasami QoS, buzenie międzywątkowe, bufor gotowości gniazd, obsługę TCP, UDP, gniazd domeny Unix oraz uruchamianą na żądanie pulę plików.

macOS nie posiada `eventfd` i nie pozwala na asynchroniczne zgłoszenia dla gniazd. `hio_mac` wykorzystuje pojedynczy deskryptor `kqueue` do obsługi pętli – zgłoszenia, zbieranie i buzenie zbiegają się w jednej ścieżce; zwykłe pliki nie mogą być sterowane przez `kqueue`, przekazują je wątki puli plików uruchamiane na żądanie.

## Główne cechy

- Pętla zdarzeń z jednym deskryptorem: submit, harvest i wake współdzielą jeden `kqueue`; zmiany są partycjonowane po 128 rekordów i przekazywane do jądra z odczytem potwierdzenia `EV_ERROR`; limit partii zdarzeń również wynosi 128.
- Gotowość wyzwalana krawędzią: przy pierwszym adoptowaniu tymczasowo przechowuje się `EVFILT_READ` i `EVFILT_WRITE` (`EV_CLEAR`), rejestrowane partiami w kolejnym `submit_wait`; w stanie ustalonym nie zgłasza się kolejnych zmian; opakowanie deskryptora współdzieli `hio_reactor::Sock` z silnika, bezpośrednio łączy się z jednowątkowym buforem `Rc<SockReady>`, ścieżka gorąca bez blokad. Po pomyślnym zgłoszeniu zapisuje się `set_registered(true)` dla zużytego prefiksu – bez dekodowania `udata` i przeszukiwania tabeli; koszt znaczkowania filtru parowego nie zależy od długości zmiany; zużyty prefiks przesuwany jest przez kursor `change_head`, bez przesuwania ogona. Jeśli prefiks zostanie obcięty w środku pary, ta para pozostaje w oczekiwaniu i odejmowany jest tylko zużyty liczb; zwolnienie gniazda stawia nagrobek na jego zmiany i usuwa odpowiadające pozycje oczekujące, ogon kompresowany jednorazowo przy następnym zgłoszeniu, bez ponownego sortowania pozostałych indeksów dla każdego gniazda.
- Podziałowe opóźnione zwalnianie: gdy deskryptor jest w użyciu zamykanej pętli, pozycje do zwolnienia są grupowane i ustawiane w kolejce według własnej pętli; w każdej rundzie odbierany jest tylko własny grup, pozycje oczekujące innych pętli nie biorą udziału w skanowaniu; grupy zniesionych pętli są zwalniane centralnie przez bieżący wątek przed ukończeniem w jądrze.
- Adaptacja rozmiaru strony bazowej i wyrównania: bufor wsadowy `getattrlistbulk` jest zaokrąglany w górę do `hio_buf::page_byte()`; zakres `F_PREALLOCATE` jest zaokrąglany na zewnątrz do `hio_buf::io_align()` (strona bazowa nie mniejsza niż 4 KiB), a 4 KiB nie jest już traktowane jako rozmiar strony Apple Silicon.
- Przebudzenie między wątkami: `MacWake` trzyma wspólną flagę czujności i zarejestrowane `EVFILT_USER`; gdy docelowa pętla działa, modyfikowana jest wyłącznie flaga; `NOTE_TRIGGER` wchodzi do jądra dopiero gdy cel jest uśpiony lub wkrótce się uśpi.
- Umiejscowianie QoS: `MacTopo` rozstrzyga rdzenie wydajnościowe i efektywnościowe z `hw.perflevel*`, przy umiejscowieniu ustawia klasę QoS wątku `pthread` i dołącza podpowiedzi afinicji bufora Mach; pętla zdarzeniowa przyjmuje `QOS_CLASS_USER_INTERACTIVE`, blokujące wątki robocze mogą przez `background_worker_init` przyjąć `QOS_CLASS_UTILITY`, przy odrzuceniu przez jądro zachowywana jest tylko odziedziczona klasa; klasa wątków roboczych puli dyskowej jest wykrywana samodzielnie przez `hio_fsblock`.
- Opcjonalna pula dysków: `hio_fsblock::FsPool` uruchamiany przy pierwszej operacji plikowej, wątki robocze rezydują na rdzeniach wydajnościowych z `QOS_CLASS_USER_INITIATED`, unikając opóźnienia buzenia międzygrupowego przy synchronicznych szczytach; rdzeń i wątki robocze komunikują się przez dwa ringi SPSC wyrównane do 128 bajtów, sloty ringów ograniczone do pojedynczej linii cache (`FsOp` ≤ 48 bajtów, `SubJob` i `DoneJob` ≤ 64 bajty), wolne skrzynki `OpenPath` i `IovSet` zwracane do puli do ponownego użycia.
- Synchroniczne niszczenie: `Drop` dla `MacFile` i `MacSock` bezpośrednio przez domyślne `file_drop` / `sock_drop` uwalnia deskryptory i rejestracje gotowości w wątku wywołującym, bez alokacji zadań i bez zależności od działającej pętli.
- Ortogonalne wycinki funkcjonalności: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` – każda bramkowana osobno, z wprowadzaniem odpowiadających prymitywów w razie potrzeby.

## Bramkowanie funkcji

- Domyślne puste funkcjonalności: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (włączane łącznie z `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, współdzielona tabela gotowości `hio_reactor`
- `tcp` (włączane łącznie z `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementacja `TcpDriver`, nawiązywanie połączeń przez `connectx`, transmisja wektorowa, zarządzane odbieranie pakietów zgodnie z podpowiedzią `kevent64_s::data`
- `idle` (włączane łącznie z `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, prywatny, jednorazowy mechanizm odpytywania `kqueue` przeznaczony do masowego nasłuchiwania w stanie bezczynności
- `udp` (włączane łącznie z `net`, `hio_posix/udp`, `hio_reactor/udp`): implementacja `UdpDriver`, masowy odbiór i wysyłanie, odbiór i wysyłanie z ECN oraz weryfikacja docelowych gniazd połączeń
- `uds` (włączane łącznie z `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (atomowe przekazywanie wielu deskryptorów za pomocą `SCM_RIGHTS`)
- `fs` (włączane łącznie z `hio_fsblock`, `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` w `hio_fsblock`, pełny zestaw asynchronicznych operacji na plikach oraz `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (włączane łącznie z `hio_posix/fs`, `hio_fsblock` oraz `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/potoki) i `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); skanowanie katalogów i tabeli montowań odbywa się na puli dyskowej
- `shm` (włączane łącznie z `hio_posix/shm`): `ShmDriver` i `MacShm` (`shm_open` + `mmap`)
- `proc` (włączane łącznie z `hio_posix/proc`): `ProcSpawnDriver` (dziedziczenie z białej listy `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (włączane łącznie z `hio_posix/tty`): `TtyDriver` i `MacRawGuard`
- `signal` (włączane łącznie z `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` i `MacSignal` (`EVFILT_SIGNAL`)

Podczas jednoczesnego włączenia `fs` i `tcp`, `MacDriver` dodatkowo implementuje `SendFileHost` i `SendFileDriver`, które za pomocą Darwin `sendfile` wysyłają fragmenty plików do gniazda.

## Układ plików

- `src/lib.rs`: organizacja modułów, bramkowanie funkcji i publiczne eksporty z korzenia crate.
- `src/tune.rs`: czyste wywody niezależne od platformy: mapowanie klas QoS, zaokrąglanie przekroczeń czasu oczekiwania do skali, zaokrąglenie zakresów `io_align` i cofnięcie w detekcji – testy jednostkowe możliwie na hostach innych niż Darwin.
- `src/topo.rs`: analiza topologii i umiejscowianie QoS przez `MacTopo`, detekcja strony bazowej i trybu niskiego zużycia, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: wspólna flaga czujności i implementacja `MacWake` budzącego przez `EVFILT_USER`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` oraz pętla zdarzeń `kevent64`, współdzielony stan gotowości `ReactorInner`; do tymczasowego przechowywania listy używane są kursor `change_head` i znaczniki grobowe, co eliminuje przenoszenie poszczególnych gniazd; `compact_dead_change` kompresuje je za jednym razem przy następnym zatwierdzeniu, a zwolnienia i zmiany zainteresowania zapisami trafiają do `hio_slab::DeferQueue`; do opróżniania i ponownego wykorzystania rejestracji służy `hio_posix::aux`.
- Implementacja `WatchDriver` do monitorowania katalogów, zakończeń procesów i surowych deskryptorów; tablica slotów ponownie wykorzystuje `hio_slab::GenSlab`, żetony monitorowania zachowują znacznik watch w wyższym porządku bitów, zamykane uchwyty trafiają do opóźnionej kolejki `DeferQueue`.
- `src/net.rs`: implementacje `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` oraz przekazywanie `NetDriver` / `NetStdDriver` do współdzielonego silnika.
- Przekazywanie w `TcpDriver`, nawiązywanie połączeń przez `connectx`, implementacja `SendFileHost` (jedno wywołanie `sendfile`, limit `u64::MAX`) oraz rozproszone wysyłanie `writev` w `StreamVecHost`.
- `src/udp.rs`: przekazywanie `UdpDriver` oraz przetwarzanie partiami `recvmsg_x`/`sendmsg_x` przez `UdpBatchHost` z cofnięciem pakiet po pakiecie.
- `src/uds.rs`: przekazywanie `UdsDriver`; adresy domeny Unix, wiązanie i odzyskiwanie nieaktualnych ścieżek zapewnia współdzielony silnik i `hio_posix::uds`.
- `src/fs.rs`: nieprzezroczysty deskryptor `MacFile`, wiązanie `FsBlockHost`, przekazywanie `FsDriver` i `SendFileDriver`; `file_alloc` zaokrągla zakres do `io_align` przed przekazaniem do puli dysków, pula dysków i ogólne operacje plikowe pochodzą z `hio_fsblock`, pomocnicze operacje POSIX z `hio_posix`.
- `src/fs_bulk.rs`: partiaowe skanowanie `getattrlistbulk` i odczyt informacji o wolumenie przez `FsBulkDirDriver`; bufor partii zaokrąglany w górę do strony bazowej.
- `src/fs_ext.rs`: Rozproszone odczyty i zapisy, blokady zakresu, dowiązania oraz znaczniki czasu w `FsExtDriver`.
- `src/net_ext.rs`: Dostrojenie gniazd, niekonsumpcyjne podglądanie oraz rozproszone datagramy w `NetExtDriver`.
- `src/uds_pass.rs`: Przekazywanie wielu uchwytów przez `SCM_RIGHTS` oraz `MAX_PASS_FD`.
- Migawka tabeli montowań i łączenie różnic za pomocą `EVFILT_FS` + `getfsstat` (ponowne wykorzystanie `hio_trait::diff_mount_li`; zmiany pojemności pozostałej i całkowitej nie są traktowane jako ponowne montowanie); sloty uchwytów ponownie wykorzystują `hio_slab::GenSlab`, rozmiar bloku, pojemność całkowita i dostępna pobierane są bezpośrednio z `statfs`; filtr jest rejestrowany przed pierwszą migawką, a zarówno migawka, jak i `pathconf` są wykonywane na puli dyskowej.
- Pliki w `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` oraz `tcp.rs` obejmują analizę docelową: buforowanie commitów, tablicę gotowości, wykrywanie platformy, potwierdzenie sygnału oraz opóźnione zwalnianie i zamykanie deskryptorów; testy integracyjne, takie jak `tests/net_ready.rs`, znajdują się w głównym katalogu `tests/`.
- `examples/wake_cancel.rs`: demo przebudzenia między wątkami, opróżniania pomocniczego, tymczasowego submitu i odzyskiwania elementów w bezczynności.

## Użycie i interfejsy

Poniższy pełny, działający przykład odpowiada plikowi [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Buzenie międzywątkowe, wspomagające opróżnianie i tymczasowe zgłaszanie w pojedynczej pętli zdarzeniowej macOS.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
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

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Czas, przez który demonstracja pozwala nadawcy działać.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Interwał między kolejnymi buzzeniami nadawcy.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Krótki limit oczekiwania kończący demonstrację.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Liczba wpisów wkładanych przez producenta przy każdym buzeniu.
  const ITEM_CNT: usize = 3;

  /// Wspomagające źródła opróżniane przez pętlę przed i po każdym oczekiwaniu.
  struct DrainHook {
    /// Liczba wpisów włożonych przez producenta, jeszcze nie zwolnionych przez pętlę.
    pending: Arc<AtomicUsize>,
    /// Liczba wpisów zwolnionych przez ten haczyk w trakcie życia pętli.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Uruchomienie demonstracji.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS nie pozwala przypiąć identyfikatora wątku, przy umiejscowieniu prosi się o klasę QoS wybranego rdzenia,
    // i dołącza obok podpowiedzi afinicji bufora Mach.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Pętla trzyma tylko słabe referencje, źródła zarządzają własnym cyklem życia.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Zwykłe wątki systemowe nie trzymają pętli, więc jedynie podnoszą licznik buzenia,
    // i wkładają pracę do wspomagającego opróżniania.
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

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // Buzenie dotarłe zanim pętla zresetuje się do stanu bezczynności spowoduje jedynie, że kolejna runda stanie się skanowaniem
    // nieblokującym bez zdarzeń w jądrze, dlatego nadawca buzi nieprzerwanie, aż rzeczywiście zebrano zdarzenie buzenia.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // Podstawowa kompilacja nie przechowuje żadnych zmian w jądrze, więc spłukiwanie nie zgłasza niczego.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Ograniczone oczekiwanie zwraca się po wygaśnięciu timera, nawet bez ukończenia.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Odzyskiwanie bezczynności zwalnia buffery pozostawione przez opróżnione szczyty.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Podstawowy sterownik i przebudzenie między wątkami

- `MacPlatform` implementuje `Platform`, `probe_topo` zwraca `MacTopo`, `new_driver` tworzy `Rc<MacDriver>` związanego z bieżącym wątkiem i `MacWake` przenośne między wątkami, starając się ustawić bieżący wątek jako `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` jest równoważnie dostępne; `new_with_tick` bezpośrednio przyjmuje skalę oczekiwania.
- `MacDriver` implementuje `IoDriver`, dostarczając `flush_submit`, `submit_wait`, `reclaim_idle` i `local_wake`. `submit_wait(None)` czeka na ukończenie, buzenie lub sygnał; `Some(d)` ogranicza czas oczekiwania; po instalacji skali niezerowe oczekiwanie jest zaokrąglane w górę do tej skali, brak skali lub zerowe oczekiwanie zachowuje pierwotny czas, przekroczenie `i32::MAX` sekund jest obcięte.
- `MacDriver` posiada dodatkowo `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` i `register_aux_drain`. Po włączeniu `net` dostępne są `ready_live_cnt`, `ready_seg_cnt`; po włączeniu `fs` dostępne są `fs_pool_started` i `fs_pool`.
- `AuxDrain::drain` zwraca liczbę przetworzonych w bieżącej rundzie pozycji. `submit_wait` opróżnia zarejestrowane źródła przed uśpieniem i po powrocie, więc pozycje wsuwane przez wątek główny nie wymagają oczekiwania na timer; pozycje z innych wątków docierają razem z przebudzeniem.
- `MacWake` implementuje `RemoteWake`; `wake` można wywołać z dowolnego wątku. Po zamknięciu uchwodu wywołanie staje się no-op; gdy docelowa pętla działa, ustawiana jest tylko wspólna flaga; `EVFILT_USER` jest wyzwalane jedynie gdy cel jest bezczynny.

### Wykrywanie topologii i zegary

- `MacTopo` implementuje `Topology`, czytając `hw.nperflevels` oraz `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; poziom zero oznaczany jest jako rdzenie wydajnościowe, pozostałe jako efektywne; przy braku tego drzewa stosuje fallback do `hw.logicalcpu`, `hw.ncpu` i `hw.physicalcpu`.
- `pin_current` ustawia `QOS_CLASS_USER_INTERACTIVE` lub `QOS_CLASS_UTILITY` w zależności od typu rdzenia i zapisuje etykietę affinitetu cache przez `thread_affinity_policy`; `pin_verify` odczytuje strategię affinitetu, a gdy jądro nie wspiera zapytania, stosuje podpowiedź QoS bieżącego wątku.
- `probe_page_byte` w pierwszej kolejności odczytuje `hw.pagesize`, przy niepowodzeniu cofa się do `hio_buf::page_byte()`, a następnie do 4 KiB; `probe_low_power` czyta wyłącznie `HIO_LOW_POWER`, brak lub wartość `0` daje `false` – niepowodzenie detekcji nie uruchomi przypadkiem pętli zajętych.
- `profile_env` składa stronę bazową, niskie zużycie i preset w `ProfileEnv`; macOS nie posiada NUMA ani cgroup – obie pozostają wyłączone.
- `background_worker_init` można bezpośrednio przekazać do `hio_exec::BlockingCfg::with_worker_init`; przy tworzeniu `MacDriver` ten sam prymityw ustawia bieżący wątek na klasę interaktywną. Oba używają `pthread_set_qos_class_np` dla bieżącego wątku – niepowodzenie zachowuje jedynie odziedziczoną klasę.
- `MacClock` implementuje `Clock`; `now_ns` i `mono_now_ns` czytają `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Ten zegar jest dostarczony przez commpage; próbkowanie nie przechodzi przez wywołanie systemowe i pozostaje monotoniczne przez cały czas życia procesu.
- Moduł `platform` istnieje wyłącznie w buildzie macOS; `IS_NATIVE` jest zawsze prawdziwy.

### Adaptacyjne poziomy sprzętowe

- Rozmiar strony opiera się na `hw.pagesize`, `io_align` przyjmuje `max(4 KiB, page_byte)`; strona 16 KiB w Apple Silicon jednocześnie ogranicza buffery I/O bezpośredniego i zakresy prealokacji.
- Pętla zdarzeniowa domyślnie zachowuje precyzyjne oczekiwanie wywołującego; gdy `new_with_tick` przekazuje niezerową skalę, ograniczony timeout jest zaokrąglany w górę do tej skali, zerowy timeout nadal wykonuje tylko nieblokujące skanowanie.
- Rdzenie P/E rozstrzygane są przez `hw.perflevel*`, przy braku wszystkie cofają się do rdzeni wydajnościowych; pętla zdarzeniowa przyjmuje klasę interaktywną, wątki blokujące mogą zainstalować klasę narzędziową, ustawienie może bezpiecznie nie powieść się w trakcie działania, wątki z przypisanym rdzeniem zachowują swoją klasę rdzenia.
- Niskie zużycie jest deklarowane przez uruchamiającego przez `HIO_LOW_POWER` (niepuste i różne od `0` oznacza włączenie); po ustawieniu runtime wymusza `Interrupt` i wyłącza NAPI, backend macOS nie zgaduje sam stanu baterii.

### Ogólne gniazda i bufory

Wymaga włączenia funkcji `net`.

- `UnboundSock` inkapsuluje deskryptory nieprzypisane jeszcze do żadnej pętli; implementuje `AsRawFd` i `AsFd`; rodzinę protokołu i typ można odczytać przez `domain` i `sock_type`; obiekt można przenosić między rdzeniami po wartości.
- `MacSock` to gniazdo już zaadoptowane przez pętlę; oferuje `raw_fd`, `domain`, `sock_type` i `AsRawFd`. Ten typ nie jest współdzielony między wątkami; przy destrukcji zwalnia slot gotowości.
- `MacBufPool` i `MacManagedBuf` to odpowiednio aliasy typów `hio_buf::ManagedBufPool` i `ManagedBuf`, współdzielące tę samą implementację z innymi backendami. Pula udostępnia `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` oraz `mapped_byte_cnt`; bufor udostępnia `len`, `cap`, `is_empty`, `class`, `as_slice` i implementuje `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` oraz `SetLen`.
- `MacDriver` implementuje `NetDriver` i udostępnia `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` oraz domyślny `sock_drop`. Nowo utworzone deskryptory są jednolicie ustawiane jako nieblokujące, z `FD_CLOEXEC` i `SO_NOSIGPIPE`, a zgodnie z `SockCfg` stosowane są ponowne użycie adresu, `TCP_NODELAY`, bufory wysyłania i odbioru oraz `IPV6_V6ONLY`. Dostępne są również `suspend_sock` i `resume_sock`: podczas uśpienia gniazdo usuwa jedynie filtr z głównego cyklu, zachowując deskryptor i sloty gotowości; po wznowieniu zostaje ponownie podłączone na miejscu, bez ponownego przejmowania ani przydzielania stanu gotowości.
- Kodowanie adresu zapisuje `sin_len` lub `sin6_len`; przy dekodowaniu najpierw weryfikuje się, czy długość pokrywa rodzinę adresu i odpowiedni wariant, a następnie odczytuje pola.

### Transmisja TCP i wysyłanie plików

- Po włączeniu funkcji `tcp`, `MacDriver` implementuje `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- `tcp_connect_with` wywołuje `connectx`, aby wysłać pierwszy pakiet wraz z SYN; gdy jądro odrzuci połączenie, błąd jest natychmiast propagowany w górę, bez ponowienia próby przez zwykłe `connect`, co mogłoby nadpisać pierwotną przyczynę. Po zakończeniu asynchronicznego nawiązywania połączenia `SO_ERROR` służy do rozróżnienia sukcesu i odrzucenia.
- Wektorowe nadawanie/odbieranie używa `readv` i `writev`; do 16 `iovec` mieści się na stosie, powyżej tego limitu przenoszone są na stertę i ograniczone przez `IOV_MAX`. `tcp_send_zc` w Darwin nie ma ścieżki zero-copy i działa identycznie jak `tcp_send`.
- `tcp_recv_managed` odczytuje podpowiedź o liczbie bajtów ze zdarzenia gotowości; w razie potrzeby weryfikuje przez `FIONREAD` i jednokrotne `MSG_PEEK`, a następnie pożycza blok poola o minimalnym wymaganym rozmiarze; gdy podpowiedź jest mylna, zwraca blok poola i ponownie uśpia pętlę.
- Gdy jednocześnie włączone są `fs` i `tcp`, `MacDriver::send_file_fd` zachowuje punkt wejścia z surowym deskryptorem, a wewnętrznie przekazuje do współdzielonego szkieletu `send_file_range`; `SendFileDriver::send_file_raw` po przekształceniu uchwytu pliku na deskryptor korzysta z tego samego punktu wejścia. Walidacja, rezygnacja z bitu zapisywalności oraz klasyfikacja błędów odbywają się w hio_reactor; ten crate wykonuje tylko jedno `sendfile`: jednorazowo przekazuje pozostałą ilość (`SendFileHost::TRANSFER_MAX` to `u64::MAX`). Darwin w przypadku `EAGAIN` lub przerwania sygnałem również zwraca liczbę już przesłanych bajtów, która jest przekazywana dalej jako postęp w tym kroku.
- Przy zerowej długości, przed przycięciem, zwracany jest `Ok(0)` — `sendfile` interpretuje to jako wysłanie danych do końca pliku. Gdy długość jest większa od zera, przesunięcie przekraczające górny limit `off_t` powoduje błąd `InvalidInput`; zakres jest przycinany przy `off_t::MAX` i nie nawija się do ujemnego przesunięcia. Po każdym oczekiwaniu deskryptor docelowy jest ponownie analizowany; zamknięty uchwyt zwraca `EBADF` przed wywołaniem jądra.

### Partycjonowanie UDP i ECN

Wymaga włączenia funkcji `udp`.

- `MacDriver` implementuje `UdpDriver`, obejmując konfigurację synchroniczną (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynchroniczne wysyłanie i odbieranie pojedynczych pakietów oraz partii (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) oraz nieblokujące szybkie ścieżki (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Górna granica pojedynczej partii zależy od jej pojemności. `recvmsg_x` i `sendmsg_x` za pomocą `dlsym(RTLD_DEFAULT, ...)` są analizowane jednorazowo przy pierwszym użyciu w danym wątku cyklicznym i buforowane w lokalnej jednostce wątku, dlatego punkty wejścia do obsługi partii nie odczytują wartości atomowych. W przypadku braku symbolu lub zwrócenia `ENOSYS`, `ENOTSUP` lub `EOPNOTSUPP` następuje powrót do obsługi pojedynczych pakietów za pomocą `recvmsg` i `sendmsg`. W konfiguracji debugującej ustawienie `HIO_MAC_UDP_NO_MSG_X` wymusza ścieżkę rezerwową; zmienna i symbol są odczytywane jednorazowo dla każdego wątku cyklicznego.
- `udp_send_connected` i `try_send_connected` pomijają adres docelowy na podłączonym gnieździe, aby uniknąć odrzucenia przez XNU z błędem `EISCONN` w przypadku podania jawnego adresu; `udp_recv_connected` i `try_recv_connected` pomijają adres źródłowy i zwracają jedynie liczbę bajtów, co jest zgodne z semantyką podłączonego gniazda w jądrze.
- `MsghdrX` jest zadeklarowany zgodnie ze `struct msghdr_x` w XNU; asercje w czasie kompilacji przypinają przesunięcia każdego pola publicznego `msghdr` oraz całkowity rozmiar i wypoziomowanie do tej struktury.
- Strona odbierająca czyta klasę przepływu per pakiet przez `IP_RECVTOS` lub `IPV6_RECVTCLASS`, biorąc dwa najmniejsze bity jako punkty ECN; `set_tos_ecn` zapisuje odpowiednio do `IP_TOS` i `IPV6_TCLASS`.
- Partycjonowane nadawanie połączonych gniazd najpierw odczytuje parę przez `getpeername` i porównuje pakiet po pakiecie; przy niepasowaniu zgłasza `EISCONN`, aby zapobiec cichej ignoracji adresu docelowego przez `sendmsg_x` na szybkiej ścieżce połączenia.
- `set_gro` akceptuje żądanie, ale nie wykonuje agregacji; `gso_max_seg` zwraca 1; `udp_send_gso` przekazuje każdy segment jako osobny datagram do wywołania partycyjnego.

### Gniazda domeny Unix

Wymaga włączenia funkcji `uds`.

- `MacDriver` implementuje `UdsDriver`, oferując `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`.
- Ścieżka musi być niepustą ścieżką systemu plików: abstrakcyjne nazwy z pierwszym bajtem NUL są odrzucane, wewnętrzny NUL oraz przypadki, gdy ścieżka z końcowym NUL nie mieści się w długości `sun_path`, również zwracają błąd; przy kodowaniu zapisuje się `sun_len`, a długość pokrywa rodzinę adresu, ścieżkę i końcowy NUL.
- Gdy `uds_bind` natrafi na `EADDRINUSE`, najpierw łączy się z tą ścieżką datagramem-rozpoznanym: tylko przestarzałe wpisy, które nadal są plikami gniazd i zwracają `ECONNREFUSED`, są usuwane i ponawiane; aktywny nasłuchiwaniec, zwykłe pliki, katalogi i linki symboliczne pozostają nietknięte.

### Opóźnione zwalnianie uchwytów

- Uchwyty nasłuchu katalogu i nasłuchu montowania, których destrukcja następuje, gdy stan cykliczny jest pożyczony, przekazują sloty i deskryptory do lokalnej kolejki opóźnień `hio_slab::DeferQueue` w danym wątku; są one zamykane w następnej iteracji `submit_wait`. Deskryptory pozostają otwarte do zakończenia `EV_DELETE`, co zapobiega usunięciu nowego nasłuchu ponownie używającego tego samego symbolu deskryptora.
- `MacSignal`, którego destrukcja następuje, gdy stan cykliczny jest pożyczony, umieszcza sloty i znaczniki generacji w lokalnej kolejce opóźnień wątku; następna iteracja `submit_wait` dokonuje zwolnienia slotów, wywołania `EV_DELETE` oraz zmniejszenia licznika arm na poziomie procesu. Podczas zamykania cyklu wszystkie pozosta
- Pusta kolejka zwalniania gniazd omija degradację słabych referencji i porównanie właściciela, bezczynne rundy nie ponoszą już tego kosztu.
- `MacDirWatch` generuje wyłącznie zdarzenia „dirty" na poziomie katalogu (`name` jest puste, zero alokacji na stercie), a strona wywołująca współpracuje z `FsBulkDirDriver` w celu ponownego przeskanowania; `EVFILT_VNODE` w XNU nie dostarcza nazw plików podrzędnych, dlatego uchwyt nie przechowuje ścieżki ani nie zawiera stanu migawki. Przy subskrypcji wyłącznie `RENAME` jednoczesna subskrypcja `NOTE_WRITE` dla katalogu powoduje, że zmiana nazwy elementu w katalogu generuje powiadomienie o ponownym skanowaniu `RenameTo` z pustą nazwą.
- `getfsstat` tabeli montowań oraz `pathconf` każdego punktu montowania są w całości przekazywane do `MacDriver::fs_pool`; blokujące wywołania na wolumenach sieciowych lub uśpionych wolumenach zewnętrznych nie zablokują wątku pętli zdarzeń.
- Nasłuchiwanie montowania w `mount_watch_open` najpierw rejestruje `EVFILT_FS`; pierwsze wywołanie `mount_watch_next` jedynie ustanawia bazę porównawczą. W kolejnych cyklach najpierw czyszczona jest flaga `dirty`, następnie pobierana jest nowa migawka i wykonywane jest scalenie różnic; cykl zostaje wstrzymany tylko wtedy, gdy nie ma zmian. Powiadomienia otrzymane w trakcie tworzenia migawki natychmiast budzą następny cykl zamiast zostać zignorowane. Konkurencyjne oczekiwania na tym samym uchwycie otrzymują numery migawek zgodnie z kolejnością zgłoszenia; stare migawki przywrócone po aktualizacji nowszej migawki są odrzucane, a baza porównawcza nie jest cofana.
- Oczekiwanie na katalog rejestruje wakera za pomocą tokena oczekiwania: pierwsze oczekiwanie jest obsługiwane inline, a dopiero przy wystąpieniu konfliktu leniwie używany jest `GenSlab<Waker>`. Anulowanie usuwa jedynie własne zgłoszenie; przebudzenie przez zdarzenie budzi wszystkie aktywne oczekiwania, a `pending` nadal jest odbierany wyłącznie przez jednego oczekującego. Sloty oczekiwania na montowanie rejestrują `WaitSet` według oczekujących; współbieżne oczekiwania i anulowanie usuwają jedynie własne zgłoszenia.
- `dir_watch_close` oraz `mount_watch_close` sprawdzają właściciela uchytu; wywołania przekraczające granice `MacDriver` zwracają `InvalidInput`; zużyte uchwyty nadal są zwalniane przez pętlę ich właściciela podczas destrukcji.

### Operacje plikowe i pool dyskowy

Należy włączyć funkcję `fs` lub `watch`; skanowanie katalogów i tabeli montowań w `watch` współdzieli tę samą pulę dyskową.

- `MacFile` oferuje `raw_fd`, `AsRawFd` i `Debug`. Deskryptory są przechowywane jako `Rc<OwnedFd>`; operacje w toku trzymają własne klony; po anulowaniu future i odrzuceniu uchwodu zamyka go ostatni posiadacz.
- `hio_fsblock::FsPool` uruchamiany na żądanie przez `MacDriver::fs_pool`. `submit` zwraca `FsFuture`, `submit_batch` zwraca `Vec<FsFuture<R>>` w kolejności wejściowej, wyjście każdego to `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` i `worker_qos` służą do obserwacji.
- `FsOp` oferuje `nop`, `callback` oraz niebezpieczne konstruktory `read_at` i `write_at`, wymagające od wywołującego zagwarantowania żywotności deskryptora i bufora. Gdy future zostanie wczesne odrzucone, flaga anulowania w pierścieniu omija operację; porzucone obciążenie zostaje w slotie i zwalniane jest przez wątek główny podczas opróżniania zdarzeń zakończenia.
- Między wątkiem głównym a roboczymi znajdują się dwa pierścienie SPSC o 256 slotach; każdy z dwóch indeksów zajmuje wiersz cache o 128 bajtów. Przed zaśnięciem wątek roboczy i przed zabudzeniem się wątek główny wykonują barierę `SeqCst`, aby uniknąć utraty przebudzenia przez ponowne sekwencjonowanie zapisów i odczytów na ARM64. Wątek roboczy łapie panikę operacji i publikuje ukończenie z błędem, zapobiegając trwałej utracie slotu pierścienia.
- `MacDriver` implementuje `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, domyślny `file_drop` oraz `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nie posiada `O_DIRECT`, `Cap::direct_io` jest prawdziwy, przy otwieraniu `F_NOCACHE` wyłącza zintegrowaną pamięć podręczną deskryptora, odrzucenie tej podpowiedzi spowoduje niepowodzenie otwarcia; `no_cache` stara się wyłączyć pamięć podręczną. Zwykłe odczyty i zapisy są przekazywane do wątków roboczych odpowiednio przez `pread` i `pwrite`, pojedyncza długość nie przekracza `i32::MAX`; deskryptory z `O_APPEND` używają `write`, ponieważ XNU gubi semantykę doklejania na `pwrite`.
- `file_sync` – `SyncMode::Data` i `SyncMode::Barrier` korzystają z `F_BARRIERFSYNC`, `SyncMode::Full` z `F_FULLFSYNC`; gdy wolumen nie wspiera odpowiedniej komendy, stosowany jest fallback do `fsync`. `fs_sync_dir` otwiera katalog z `O_DIRECTORY` i wykonuje `F_FULLFSYNC`.
- `file_alloc` najpierw zaokrągla `[off, off + len)` na zewnątrz do `io_align`, następnie rezerwuje do końca docelowego przez `F_PREALLOCATE` i `F_PEOFPOSMODE`, początkowo wymagając ciągłości, a po niepowodzeniu ponawia bez ciągłości; gdy zaokrąglenie przekroczy `i64::MAX`, zachowuje się pierwotny zakres i oddaje go kontroli zakresu, żądanie już pierwotnie poza zakresem zwraca nieprawidłowe dane wejściowe, bez zawijania.
- Deskryptory otwarte z `F_NOCACHE` nie przechodzą przez zintegrowaną pamięć podręczną, buffery odczytu/zapisu i zakresy pliku powinny leżeć na granicach `io_align`; strona bufora jest gwarantowana przez `hio_buf::AlignedBuf`, `file_advise` używa `F_RDAHEAD` do przełączania sekwencyjnego wczytywania z wyprzedzeniem, `Advise::DontNeed` zwraca bezpośrednio.

### Cross-build spoza macOS

Na celach innych niż macOS moduły sterowników, sieci i plików nie są kompilowane, moduł `platform` również nie istnieje, crate zachowuje jedynie pusty moduł główny. Wyższe przestrzenie robocze mogą dzięki temu ukończyć kompilację i sprawdzanie wieloplatformowe na Linux, Windows i innych środowiskach.
