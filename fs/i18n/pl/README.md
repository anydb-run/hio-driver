# hio_fs

Asynchroniczna warstwa systemu plików hio.

Jedno otwarcie, para transferów pozycyjnych i zestaw operacji swobodnych pokrywają wszystkie wymagania silnika przechowywania wobec dysku: odczyt i zapis wg przesunięcia, trzy poziomy trwałości, rezerwacja przestrzeni, wskazówki cache'a, tworzenie katalogów, zmiana nazwy i enumeracja.

Cały interfejs nie zawiera żadnego warunkowego kodowania zależnego od systemu operacyjnego; ten sam zestaw wywołań napędza zarówno symulację w pamięci, jak i backendy kqueue, io_uring oraz IOCP.

Opcje otwarcia są przypięte do danego sterownika i zwracają bezpośrednio `File`. `File` implementuje cechę najmu pozycyjnego, dzięki czemu uniwersalne funkcje pomocnicze nie muszą wskazywać konkretnego typu sterownika.

`DirectBufWriter` skleja dowolnie krótkie fragmenty w pełne sektory i zapisuje je do pliku otwartego w trybie niebuforowanym. `FileBufReader` i `FileBufWriter` wypożyczają za każdym razem tylko jeden blok z puli buforów; gdy uchwyt jest wstrzymany, nie zajmuje bufora.

`send_file` uruchamia transfer na poziomie jądra wyłącznie wtedy, gdy plik i gniazdo należą do tego samego sterownika; `send_file_fallback` zapewnia przełączanie oparte na puli buforów dla backendów bez sendfile.

Wszystkie argumenty ścieżek mają niezależne od siebie czas życia. Krótkożyjące ścieżki lokalne można bezpośrednio przekazać dowolnej operacji, bez wydłużania wypożyczenia sterownika.

Domyślnie włączona cecha `std` zapewnia wygodne interfejsy `Path`/`OsString` ze wzajemną konwersją z `std::io::Error`; po wyłączeniu projekt budowany jest w trybie `no_std + alloc`, a ścieżki przekazywane są przez `PathArg`. Cecha `ext` włącza rozszerzone metadane, blokady zakresów, I/O typu scatter-gather oraz operacje na łączych, a `watch` włącza `FileWatch`. Oba wymagają `std`.

## Ocena wydajności

${ ./bench.md }

## Główne cechy

- Sterownik jako kontekst: `OpenOpt::new(driver)` pamięta sterownik, `open` zwraca bezpośrednio `File`; `File` implementuje jednocześnie `AsyncReadAtRent`, `AsyncWriteAtRent` i `AsDriverFile` – odczyt wg przesunięcia nie przesuwa kursora, a wielu czytelników może współdzielić ten sam uchwyt.
- Trzy poziomy synchronizacji: `sync_data` zapisuje wyłącznie dane, `sync_barrier` zapisuje na dysk również metadane, `sync_all` dociera za bufor zapisu urządzenia (na macOS to `F_FULLFSYNC`).
- Automatyczne sklecanie sektorów: `DirectBufWriter` wewnętrznie utrzymuje bufor wyrównany do sektora; po wypełnieniu całego sektora natychmiast zapisuje go na dysk, a `flush` domyka ostatni fragment zgodnie z `FlushMode` – zerowaniem lub odczytem oryginalnego sektora w celu zachowania jego bity końcowych. Na ścieżce krytycznej nie ma przydziałów z kopca.
- Strumień odczytu i zapisu z pulą buforów: `FileBufReader` i `FileBufWriter` wypożyczają bloki z [BufPool](https://docs.rs/hio_buf) w miarę potrzeb, zwracają je po opróżnieniu, a bezczynne uchwyty nie zajmują pamięci.
- Zero-copy bez zależności krzyżowych: `send_file` ogranicza się do `SendFileDriver`, `AsDriverFile` i `AsDriverSock`; najpierw weryfikuje, że plik i gniazdo pochodzą z tego samego sterownika, a następnie przekazuje backendowi wywołanie `sendfile`, `SPLICE` lub `TransmitFile`; pakiet ten w związku z tym nie zależy od żadnych pakietów protokołu sieciowego.
- Liniowy model własności uchwytu: `close` konsumuje uchwyt i czeka, aż sterownik asynchronicznie go zamknie; destruktor natomiast zwalnia uchwyt synchronicznie w wątku wywołującym przez `file_drop`, bez alokacji i bez zależności od executora.

## Struktura plików

- `src/error.rs`: warianty `Io`, `InvalidSectorSize` i `DriverMismatch` typu `FsError`, alias `Result` oraz konwersja na `std::io::Error`.
- `src/opt.rs`: łańcuchowy budowniczy `OpenOpt`, obsługujący odczyt/zapis, tworzenie, wykluczające tworzenie, cięcie, dopisywanie, zapis bezpośredni, pomijanie cache'a i bity uprawnień.
- `src/file.rs`: otwieranie, transfer pozycyjny, odczyt z wypełnianiem i zapis z opróżnianiem, synchronizacja, cięcie, rezerwacja, wskazówki, metadane i zamykanie `File`.
- `src/op.rs`: funkcje swobodne do odczytu i zapisu całego pliku oraz zarządzania katalogami; przyjmują sterownik i ścieżkę.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` oraz `DEFAULT_MAX_INFLIGHT_COST` – ograniczanie bajtów w toku wg kategorii I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` i `FileBufWriter` oraz wspólne pętle ponawiania przerwanych operacji i buforowania tymczasowego.
- `src/ext.rs`: operacje rozszerzone pod cechą `ext`, w tym stempel czasowy, inode, blokady zakresów, łącza twarde i symboliczne.
- `src/watch.rs`: `FileWatch` pod cechą `watch` – zawęża obserwację katalogu do pojedynczej nazwy pliku.
- `src/send_file.rs`: `send_file` i `send_file_fallback`.
- `examples/fs_direct.rs`: kompletna demonstracja zapisu niebuforowanego fragmentów o nieparzystej długości, a następnie odczytu i weryfikacji przez czytnik oparty na puli.

## Użycie i interfejsy

Poniższy kompletny, działający przykład odpowiada `examples/fs_direct.rs`:

```rust
//! Zapisuje fragmenty o nieparzystej długości do pliku niebuforowanego przez obiekt zapisujący z wyrównaniem do sektorów, a następnie odczytuje je z powrotem przez czytnik korzystający z puli.
//!
//! Symulowany backend przechowuje cały przykład w pamięci, dzięki czemu można go uruchomić w dowolnym środowisku bez używania rzeczywistych deskryptorów. Każdy future jest
//! napędzany przez poniższą małą pętlę i nie wymaga crate’a z executorem.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Rozmiary fragmentów przekazywanych do obiektu zapisującego; wszystkie są niewyrównane do sektorów.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Katalog, do którego zapisuje przykład.
const DIR: &str = "/demo";

/// Odpytuje `fut` między krokami pętli, doprowadzając go do zakończenia.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // Dopóki backend nie zadeklaruje obsługi, symulowany backend odrzuca otwarcie w trybie niebuforowanym.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Fragmenty dowolnej długości, łączone strumieniowo w pełne sektory.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Przycina wypełnienie zerami ostatniego sektora z powrotem do długości logicznej.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Odczyt z powrotem przez jeden blok z puli na raz daje dokładnie te bajty.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Interfejs

### Otwieranie

Każda metoda `OpenOpt` konsumuje i zwraca budowniczy; `open` wypożycza budowniczy, aby zakończyć otwarcie. `direct(true)` wymaga, by backend natywnie włączył transfer niebuforowany; gdy urządzenie nie spełnia tego warunku, otwarcie kończy się błędem zamiast cichego cofnięcia do bufora stronic, dzięki czemu gałąż awaryjna po stronie wywołującej jest zawsze osiągalna.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` zwraca bazowy `hio_trait::OpenOpt`, a `driver` — powiązany sterownik.

### Transfer pozycyjny i zarządzanie przechowywaniem

`File::read_at` i `write_at` inicjują po jednym transferze, zwracając faktyczną liczbę bajtów i bufor. `read_exact_at` i `write_all_at` działają w wewnętrznej pętli – za każdym razem przekazując do widoku tego samego bufora jedynie nieprzetworzony segment, bez kopiowania bajtów w całym procesie. `readv_at` i `writev_at` wymagają, by sterownik implementował `FsExtDriver`, akceptują bufor scatter-gather i są wywoływane jako `&self`; `read_to_end(off, prealloc_max)` odczytuje od podanego przesunięcia do końca pliku.

`sync_data`, `sync_barrier` i `sync_all` odpowiadają trzem poziomom trwałości; `set_len` obcina lub rozszerza plik, `allocate` rezerwuje miejsce bez wydłużania pliku, `advise` wskazuje wzorzec dostępu, `stat` odczytuje metadane, a `close` konsumuje uchwyt i czeka na jego zwolnienie; destruktor natomiast oddaje go synchronicznie przez `file_drop` — żadna z tych dwóch ścieżek nie powoduje wycieku deskryptorów.

`File::open` otwiera w trybie tylko do odczytu, `File::create` tworzy z cięciem, `File::from_raw` przejmuje uchwyt już otwarty przez backend.

### Harmonogram I/O

`IoSched` ogranicza bajty w toku wg `IoClass` i `IoOpKind`; żądania przekraczające budżet są wstrzymywane do czasu zwolnienia limitu przez zakończone operacje I/O.

- `new(max_inflight_cost)` i `with_default` tworzą harmonogram; `DEFAULT_MAX_INFLIGHT_COST` wynosi 4 MiB.
- `acquire` zwraca `IoPermitFut`; po otrzymaniu `IoPermit` można zainicjować operację.
- `read_at`, `write_at`, `readv_at` i `writev_at` wykonują w ramach dozwolonych odpowiednich transferów o stałym przesunięciu; wszystkie cztery przyjmują jedynie `&File<D>`, a operacje odczytu i zapisu na tym samym deskryptorze, lecz przy różnych przesunięciach, mogą być wykonywane współbieżnie; `readv_at` i `writev_at` wymagają ponadto `FsExtDriver`.
- `set_share`, `share` i `set_class_cfg` dostosowują udziały i parametry kosztu poszczególnych kategorii I/O.

### Operacje rozszerzone

Po włączeniu `ext` moduł `hio_fs::ext` udostępnia `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` oraz `unsafe fn from_raw`. Blokady zakresów i operacje na łączych wymagają `FsExtDriver`.

Po włączeniu `watch` funkcja `FileWatch::open` przyjmuje sterownik, ścieżkę i `WatchFilter`; `next` zapisuje zdarzenia katalogu do `Vec<DirEvent>` dostarczonego przez wywołującego, a `close` uwalnia obserwację.

### Zapis sektorowy

`DirectBufWriter::new` używa sektora 4 KB, `with_sector` przyjmuje dowolną potęgę 2 nie mniejszą niż 4 KB; nieprawidłowa wartość zwraca `FsError::InvalidSectorSize`.

`write` przyjmuje fragment dowolnej długości; po wypełnieniu całego sektora zapisuje go na dysk. `flush` domyka ostatni fragment, po czym można kontynuować zapis. `close` domyka, w razie potrzeby tnie do długości zapisu i zamyka. Gdy zapis się nie powiedzie, dany sektor pozostaje w pamięci wewnętrznej – kolejny `write` lub `flush` najpierw go powtórzy, a wywołujący nie musi go ponownie przedkładać.

`flush_mode` wybiera sposób domykania: `FlushMode::ZeroPad` wykonuje wyłącznie wypełnianie zerami, `FlushMode::ReadModifyWrite` najpierw odczytuje oryginalny sektor, zachowując zapisane bajty za logicznym końcem. `sync_on_flush` sprawia, że każdy zapis dociera do bufora zapisu urządzenia. `exact_len` ustawia długość pliku na logiczną długość zapisu – działa wyłącznie przy wypełnianiu zerami, bo read-modify-write służy właśnie zachowaniu końcówki sektora.

### Odczyt i zapis oparte na puli

`FileBufReader::new` używa bloków 64 KB, `with_class` określa `SizeClass`. `fill_buf` wypożycza bieżące okno, `consume` zwraca przedrostek, `read` i `read_exact` bezpośrednio kopiują do fragmentu wywołującego. Gdy okno zostanie opróżnione, bufor jest natychmiast zwracany; `release_idle` oddaje do puli również niewykorzystane okno i cofa przesunięcie pliku do nieprzeczytanych bajtów – przy następnym odczycie zostaną one pobrane ponownie.

`FileBufWriter::new` i `with_class` działają analogicznie. `write_all` tymczasowo przechowuje bajty w bloku puli; po wypełnieniu commituje. `flush` commituje pozostałe bajty i zwraca bufor. Niekompletny odczyt wznawia się od przesunięcia, w którym się zatrzymał; `Interrupted` jest ponawiany wewnętrznie, a blok bufora nie jest ponownie wypożyczany.

Do plików niebuforowanych należy stosować `DirectBufWriter`: pisarz oparty na puli podczas `flush` może commitować długość mniejszą niż jeden sektor.

### Transfer plików zero-copy

`send_file` przyjmuje `AsDriverFile` i `AsDriverSock`; po zweryfikowaniu, że oba należą do tego samego sterownika, iteracyjnie inicjuje transfer na poziomie jądra, aż do osiągnięcia żądanej długości lub końca pliku, zwracając faktyczną liczbę przetransferowanych bajtów.

`send_file_fallback` przeznaczony jest dla transferów obsługujących wyłącznie `AsyncWriteRent`: wypożycza bloki 64 KB z puli buforów, odczytując i natychmiast zapisując; blok jest zwracany po każdym commitcie. Zakres zapisu przy każdym odczycie jest zawężany do żądanego przedziału – sterownik nie odczytuje poza ten przedział.

### Operacje swobodne

`read` wczytuje cały plik, `write` nadpisuje cały plik, `metadata` odczytuje metadane ścieżki; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` i `read_dir` odpowiadają operacjom katalogów o tej samej nazwie, a `list_file_li` zwraca wyłącznie nazwy zwykłych plików w katalogu.

## Szczegóły oceny wydajności

${ ./bench/detail.md }
