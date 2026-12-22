# hio_fs

hio:s asynkrona filsystemlager.

Med ett enda öppningstillfälle, ett par positionsspecifika överföringar och en samling frioperationer täcker det alla krav som lagringmotorn ställer på diskan: läs- och skrivning med offset, tre nivåer av persistens, utrymesreservering, cachelägen, katalogskapande, omnamn och listning.

Hela gränssnittet innehåller ingen OS-specifik konditional kompilering; samma anrop kan driva både minnessimuleringar och kqueue-, io_uring- och IOCP-bakändar.

Öppningsoptioner binder till en specifik drivrutin och returnerar direkt `File`. `File` implementerar positionsspecifika uthyrningstraitar, så generella hjälpfunktioner behöver inte ange en specifik drivrutinstyp.

`DirectBufWriter` sätter ihop tillgodorubba av godtycklig längd till hela sektorer och skriver till filer som öppnats i obuffrat läge. `FileBufReader` och `FileBufWriter` lånar bara ett block ur buffertanken per anrop; ett vilande handtag upptar ingen buffert.

`send_file` initierar en kärnöverföring endast om fil och socket tillhör samma drivrutin; `send_file_fallback` erbjuder en buffertankbaserad mellanstation för bakändar utan sendfile.

Alla sparparametrar har var för sig självständiga livscykler. Lokala spår med kort livslängd kan lämnas direkt till valfri operation utan att drivrutinens lån behöver förlängas.

Std är aktiverat som standard och tillhandahåller smidiga gränssnitt för `Path`/`OsString` samt ömsesidig konvertering med `std::io::Error`; när det är inaktiverat byggs med `no_std + alloc` och sökvägar tillförs via `PathArg`. `ext` aktiverar utökad metadata, intervallåser, scatter/gather I/O och länkoprationer, `watch` aktiverar `FileWatch`, båda kräver `std`.

## Prestandautvärdering

${ ./bench.md }

## Centrala egenskaper

- Drivrutin är kontext: `OpenOpt::new(driver)` minns drivrutinen, `open` returnerar direkt `File`; `File` implementerar samtidigt `AsyncReadAtRent`, `AsyncWriteAtRent` och `AsDriverFile` – läsning med offset flyttar inte pekar utan flera läsare kan dela samma handtag.
- Tre nivåer av synkronisering: `sync_data` flöser bara data, `sync_barrier` skriver även metadata till disk, `sync_all` går igenom enhetens skrivbuffert (på macOS motsvarar det `F_FULLFSYNC`).
- Automatisk sektorsammansättning: `DirectBufWriter` håller internt en sektorjämnad buffert; en hel sektor som skrivs flöser omedelbart till disk. Vid `flush` kompletteras den sista blocken enligt `FlushMode` – antingen nollfyllnad eller att den ursprungliga sektorn läses tillbaka för att bevara dess tält-byte. Inga dynamiska allokeringar på den kritiska sökvägen.
- Poolad strömvis läsning och skrivning: `FileBufReader` och `FileBufWriter` lånar block från [BufPool](https://docs.rs/hio_buf) efter behov, lämnar dem tillbaka när de är tömda, och inaktiva handtag upptar inget minne.
- Kopieringsfritt utan korsberoenden: `send_file` kräver bara `SendFileDriver`, `AsDriverFile` och `AsDriverSock` – verifierar först att fil och socket kommer från samma drivrutin, sedan lämnas det till bakänden som utlöser `sendfile`, `SPLICE` eller `TransmitFile`. Paketen har därför inget beroende av nätverksprotokollpaket.
- Linjär äganderätt för handtag: `close` konsumerar handtaget och väntar på att drivrutinen ska stänga det asynkront; destruktorn släpper handtaget synkront i den anropande tråden via `file_drop`, nollallokering och utan beroende av exekverare.

## Filstruktur

- `src/error.rs`: `FsError`-grenarna `Io`, `InvalidSectorSize`, `DriverMismatch`, aliaset `Result` samt konverteringen till `std::io::Error`.
- `src/opt.rs`: `OpenOpt` kedjbyggare som täcker läs- och skrivning, skapande, exklusivt skapande, trunkering, tillägg, direktskrivning, cachebypass och behörighetsbitar.
- `src/file.rs`: `File` – öppning, positionsspecifika överföringar, fyllningsläsning och tömskrivning, synkronisering, trunkering, reservering, tips, metadata och stängning.
- `src/op.rs`: Frioperationer för hel-fils läsning/skrivning och kataloghantering, tar emot drivrutin och spår.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` och `DEFAULT_MAX_INFLIGHT_COST`, begränsar antalet byte i flyt per I/O-kategori.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` och `FileBufWriter`, delad återförsöks- och bufferingsloop.
- `src/ext.rs`: Utökade operationer under egenskapen `ext`, inklusive tidsstämplar, inode, intervallåser samt hårda och symboliska länkar.
- `src/watch.rs`: `FileWatch` under egenskapen `watch`, begränsar katalogbevakning till ett enskilt filnamn.
- `src/send_file.rs`: `send_file` och `send_file_fallback`.
- `examples/fs_direct.rs`: En komplett demonstration av obuffrad skrivning av skräpbitar med udda längd, följt av att en buffertankläsare läser tillbaka och verifierar.

## Användning och gränssnitt

Följande komplett körbara exempel motsvarar `examples/fs_direct.rs`:

```rust
//! Skriver fragment med ojämn längd till en obuftrad fil via en sektoralignerad skrivare och läser dem sedan tillbaka via en poolad läsare.
//!
//! Den simulerade backenden lagrar hela exemplet i minnet, så det kan köras i valfri miljö utan att röka några faktiska deskriptorer. Varje future drivs av
//! den lilla loopen nedan, utan att kräva en exekutor-crate.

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

/// Fragmentstorlekar som lämnas till skrivaren, alla ej sektoralignerade.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Katalogen där exemplet skriver.
const DIR: &str = "/demo";

/// Pollar `fut` mellan loopensteg och driver den tills den är klar.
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
  // Innan backenden deklarerar stöd, nekar den simulerade backenden obuftrad öppning.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Fragment i vilken som helst längd, strömvis sammanslagna till hela sektorer.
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
  // Klipper den sista sektorns nollutfyllning tillbaka till den logiska längden.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Läsas tillbaka på en gång via ett poolblock och ger exakt just de byte.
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

## Gränssnitt

### Öppning

Varje metod i `OpenOpt` konsumerar och returnerar byggaren; `open` låner byggaren för att slutföra öppningen. `direct(true)` kräver att bakänden nativt aktiverar obuffrad överföring; om enheten inte kan uppfylla det misslyckas öppningen direkt istället för att tyst falla tillbaka på sidcachen, så kallsärandets degraderingsgren är alltid nåbar.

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

`raw_opt` hämtar den underliggande `hio_trait::OpenOpt` och `driver` hämtar den bundna drivrutinen.

### Positionsspecifika överföringar och lagringsstyrning

`File::read_at` och `write_at` utför var sin överföring och returnerar antalet faktiska byte samt bufferten. `read_exact_at` och `write_all_at` loopar internt och lämnar varje varv bara en ännu obehandlad sektion till en vy över samma buffert, utan att byte kopieras under hela processen. `readv_at` och `writev_at` kräver att drivrutinen implementerar `FsExtDriver`, accepterar scatter/gather-buffertar och anropas med `&self`; `read_to_end(off, prealloc_max)` läser från angiven offset till filens slut.

`sync_data`, `sync_barrier` och `sync_all` motsvarar tre persistensnivåer; `set_len` skär av eller utökar, `allocate` reserverar utrymme utan att förlänga filen, `advise` anger åtkomstmönster, `stat` läser metadata, `close` konsumerar handtaget och väntar på frigivning; destruktorn lämnar tillbaka det synkront via `file_drop`, ingen av spåra läcker en beskrivare.

`File::open` öppnar skrivskyddat, `File::create` skriver och trunkerar, `File::from_raw` tar över ett handtag som bakänden redan har öppnat.

### I/O-schemaläggning

`IoSched` begränsar antalet byte i flyt enligt `IoClass` och `IoOpKind`; förfrågningar som överstiger budgeten pausas först och släpps igen när slutförda I/O-operationer återger sina kvoteringar.

- `new(max_inflight_cost)` och `with_default` skapar schemaläggaren; `DEFAULT_MAX_INFLIGHT_COST` är 4 MiB.
- `acquire` returnerar `IoPermitFut`; när `IoPermit` är tillgängligt kan operationen utföras.
- `read_at`, `write_at`, `readv_at` och `writev_at` utför motsvarande fixerade överföringar inom tillåtna gränser. Alla fyra tar endast emot `&File<D>`, och läs- och skrivoperationer med olika förskjutningar på samma handtag kan köras parallellt. `readv_at` och `writev_at` kräver dessutom `FsExtDriver`.
- `set_share`, `share` och `set_class_cfg` justerar andel och kostnadsparametrar för respektive I/O-kategori.

### Utökade operationer

När `ext` är aktiverat tillhandahåller `hio_fs::ext` `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` och `unsafe fn from_raw`. Intervallåser och länkoprationer kräver `FsExtDriver`.

När `watch` är aktiverat tar `FileWatch::open` emot drivrutin, sökväg och `WatchFilter`; `next` skriver kataloghändelser till det `Vec<DirEvent>` som anroparen tillhandahåller; `close` frigör bevakningen.

### Sektorsskrivning

`DirectBufWriter::new` använder 4 KB-sektorer; `with_sector` accepterar någon potens av två som inte är mindre än 4 KB, ogiltiga värden returnerar `FsError::InvalidSectorSize`.

`write` accepterar en skärning av godtycklig längd; en komplett sektor flöser omedelbart till disk. `flush` kompletterar den sista blocken, därefter kan man fortsätta skriva; `close` kompletterar, trunkerar vid behov till den skrivna längden och stänger. Vid skrivefel förblir sektorn internt, nästa `write` eller `flush` försöker först igen och kallsärandet behöver inte skicka om.

`flush_mode` väljer kompletteringsmetod: `FlushMode::ZeroPad` nollfyller enbart, `FlushMode::ReadModifyWrite` läser tillbaka den ursprungliga sektorn först för att bevara sparade byte efter logiska slutet. `sync_on_flush` gör att varje skrivning till disk går igenom enhetens skrivbuffert. `exact_len` gör att fillängden matchar den logiska skrivlängden, giltigt bara vid nollfyllnad – läs-skriver-skriv finns just för att bevara sektorns tält.

### Buffertankbaserad strömmande läs- och skrivning

`FileBufReader::new` använder 64 KB-block; `with_class` anger `SizeClass`. `fill_buf` lånar ut det aktuella fönstret, `consume` lämnar tillbaka prefixet, `read` och `read_exact` kopierar direkt till kallsärandets skärning. När ett fönstre tömts återlämnas bufferten omedelbart; `release_idle` återlämnar även ett ej helt läst fönstre till buffertanken och återsätter fil-offseten till de olästa byte så att nästa läsning hämtar dem igen.

`FileBufWriter::new` och `with_class` används på samma sätt. `write_all` buffrar byte i tankblock och skickar dem när blocket är fyllt; `flush` skickar återstående byte och återlämnar bufferten. Kortläsningar fortsätter från den stannade offseten; `Interrupted` hanteras internt genom att försöka igen utan att buffertblocket behöver lånas ut på nytt.

Använd `DirectBufWriter` för obuffrade filer: en buffertankskrivare kan vid `flush` skicka en längd som är kortare än en hel sektor.

### Kopieringsfri filöverföring

`send_file` tar emot `AsDriverFile` och `AsDriverSock`; efter att ha verifierat att de tillhör samma drivrutin initierar den återkommande kärnöverföringar tills den efterfrågade längden är levererad eller filslutet nås, och returnerar det faktiskt antalet överförda byte.

`send_file_fallback` riktar sig till överföringar med endast `AsyncWriteRent`: lånar block ur buffertanken i 64 KB-steg, läser ut och skriver direkt, lämnar tillbaka blocket efter varje sändning. Läsbar omfång per läsning begränsas till det efterfrågade intervallet, så att drivrutinen inte läser utanför det.

### Frioperationer

`read` läser in hela filen, `write` skriver över hela filen, `metadata` läser spårets metadata, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` och `read_dir` motsvarar katalogoperationer med samma namn, `list_file_li` returnerar endast namnen på vanliga filer i katalogen.

## Prestandautvärderingsdetaljer

${ ./bench/detail.md }
