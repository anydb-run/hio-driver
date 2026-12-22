# hio_fs

De asynchrone bestandslagslaag van hio.

Met één openbewerking, een paar positionele overdrachten en een reeks vrije operaties dekt het alle schijfvereisten van een opslag-engine: lezen/schrijven op offset, drie persistentieniveaus, ruimte-reservering, cache-aanwijzingen, mapcreatie, hernoemen en opsommen.

De volledige interface bevat geen enkele OS-afhankelijke voorwaardelijke compilatie; dezelfde aanroep kan zowel een geheugensimulatie aandrijven als de kqueue-, io_uring- en IOCP-achterkanten.

De openopties zijn gekoppeld aan een driver en leveren direct `File` op. `File` implementeert de positionele-huur-trait, zodat generieke helpers geen specifieke drivetype hoeven op te geven.

`DirectBufWriter` voegt segmenten van willekeurige, kleine lengte samen tot volledige sectoren en schrijft die naar bestanden die ongebufferd zijn geopend. `FileBufReader` en `FileBufWriter` lenen per keer slechts één blok uit de bufferpool; wanneer een handle pauzeert, bezet deze geen buffer meer.

`send_file` start een kernel-overdracht alleen als het bestand en de socket tot dezelfde driver behoren; `send_file_fallback` biedt een gepoolde tussenschakeling voor achterkanten zonder sendfile.

Elke padparameter heeft een eigen onafhankelijke levenscyclus. Een lokaal pad met korte levensduur kan rechtstreeks aan elke operatie worden doorgegeven zonder de huurperiode van de driver te verlengen.

Standaard is `std` ingeschakeld en biedt handige interfaces voor `Path`/`OsString` en onderlinge conversie met `std::io::Error`; nadat `std` is uitgeschakeld, wordt er gebouwd met `no_std + alloc` en worden paden doorgegeven via `PathArg`. `ext` schakelt uitbreidingsmetadata, intervallelocks, scatter-gather I/O en linkoperaties in; `watch` schakelt `FileWatch` in. Beide vereisen `std`.

## Prestatiemeting

${ ./bench.md }

## Kernkenmerken

- Driver als context: `OpenOpt::new(driver)` onthoudt de driver, `open` levert direct `File` op; `File` implementeert gelijktijdig `AsyncReadAtRent`, `AsyncWriteAtRent` en `AsDriverFile`, waarbij lezen op offset de cursor niet verplaatst en meerdere lezers dezelfde handle kunnen delen.
- Drie synchronisatieniveaus: `sync_data` vult alleen gegevens door, `sync_barrier` schrijft metadata eveneens naar schijf, `sync_all` gaat tot voorbij de apparaatschrijfcache (op macOS is dat `F_FULLFSYNC`).
- Automatische sectorassemblage: `DirectBufWriter` houdt intern een sectoruitgelijnde buffer bij; zodra een volledige sector is opgevuld, wordt die direct naar schijf geschreven. Bij `flush` wordt het laatste blok voltoegd volgens `FlushMode` — nulinvulling, of de oorspronkelijke sector wordt opgelezen om de staartbytes te behouden. Op de hot path zijn geen heap-toewijzingen.
- Gepoolde stroomende I/O: `FileBufReader` en `FileBufWriter` lenen blokken op aanvraag uit [BufPool](https://docs.rs/hio_buf), geven ze direct terug zodra ze leeg zijn, en inactieve handlers vereisen geen geheugen.
- Zero-copy zonder kruisafhankelijkheden: `send_file` is gebonden aan `SendFileDriver`, `AsDriverFile` en `AsDriverSock`; het valideert eerst dat bestand en socket van dezelfde driver afkomstig zijn, daarna geeft het aan de backend door die `sendfile`, `SPLICE` of `TransmitFile` triggert; dit pakket heeft daarom geen afhankelijkheid van enig netwerkprotocol-pakket.
- Lineaire eigendom van handles: `close` verbruikt de handle en wacht op asynchrone sluiting door de driver; destructie geeft de handle synchroon vrij in de aanroepthread via `file_drop`, met nultoewijzingen en zonder afhankelijkheid van de executor.

## Bestandsopbouw

- `src/error.rs`: de `Io`-, `InvalidSectorSize`- en `DriverMismatch`-varianten van `FsError`, de `Result`-alias en de conversie naar `std::io::Error`.
- `src/opt.rs`: de `OpenOpt`-kettingbuilder, omvat lezen/schrijven, aanmaken, exclusief aanmaken, afknippen, toevoegen, direct schrijven, cachevrij en permissiebits.
- `src/file.rs`: openen van `File`, positionele overdrachten, vullezen en leegschrijven, synchronisatie, afknippen, reserveren, adviseren, metadata en sluiten.
- `src/op.rs`: vrije functies voor volledig-bestand-lezen/-schrijven en mapbeheer, die een driver en een pad ontvangen.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` en `DEFAULT_MAX_INFLIGHT_COST`; beperken het aantal bytes in verkeer per I/O-categorie.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` en `FileBufWriter`, met een gedeelde herstel-na-onderbreking- en opslaglus.
- `src/ext.rs`: uitbreidingsoperaties onder het `ext`-feature, waaronder tijdstempels, inodes, intervallelocks en harde links, symbolische links.
- `src/watch.rs`: `FileWatch` onder het `watch`-feature, beperkt directorybewaking tot een enkel bestandsnaam.
- `src/send_file.rs`: `send_file` en `send_file_fallback`.
- `examples/fs_direct.rs`: volledige demonstratie: ongebufferd schrijven van oneven fragmenten, waarna een gepoolde reader de gegevens terugleest en valideert.

## Gebruik en interface

Het volgende complete, draaibare voorbeeld komt overeen met `examples/fs_direct.rs`:

```rust
//! Schrijft fragmenten van oneven lengte via een sectorgelijkende schrijver naar een ongebufferd bestand en leest ze terug via een gepoolde lezer.
//!
//! De gesimuleerde backend houdt het volledige voorbeeld in het geheugen, zodat er in elke omgeving geen echte bestandsdescriptors nodig zijn. Elke future wordt door
//! de onderstaande kleine lus aangedreven, zonder een executor-crate.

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

/// De fragmentgroottes die aan de schrijver worden doorgegeven; geen is sectorgelijkend.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// De map waarin het voorbeeld schrijft.
const DIR: &str = "/demo";

/// Pols `fut` tussen de lusstappen en drijf het door tot voltooiing.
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
  // Voordat de backend ondersteuning heeft aangekondigd, weigert de gesimuleerde backend ongebufferd openen.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Fragmenten van willekeurige lengte worden stromend samengevoegd tot volledige sectoren.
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
  // De nulafvulling van de laatste sector wordt teruggestraald tot de logische lengte.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // In één keer via een poolblok teruggelezen, precies die bytes.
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

## Interface

### Openen

Elke methode van `OpenOpt` consumeert en levert de builder op; `open` huurt de builder en voltooit het openen. `direct(true)` vereist dat de backend native ongebufferde overdracht inschakelt; kan het apparaat dit niet, dan faalt het openen direct in plaats van stilletjes terug te vallen op de pagina-cache — de degradatietak van de oproeper blijft daardoor altijd bereikbaar.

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

`raw_opt` haalt de onderliggende `hio_trait::OpenOpt` op, en `driver` haalt de gekoppelde driver op.

### Positionele overdrachten en opslagbeheer

`File::read_at` en `write_at` initiëren elk één transfer en retourneren het werkelijke aantal bytes en de buffer. `read_exact_at` en `write_all_at` lussen intern en geven per iteratie alleen een nog niet verwerkte segment door aan een view op dezelfde buffer, zonder tijdens de volledige uitvoering bytes te kopiëren. `readv_at` en `writev_at` vereisen dat de driver `FsExtDriver` implementeert, accepteren scatter-gather buffers en worden aangeroepen via `&self`; `read_to_end(off, prealloc_max)` leest vanaf de opgegeven offset tot aan het einde van het bestand.

`sync_data`, `sync_barrier` en `sync_all` corresponderen met drie niveaus van persistie; `set_len` knipt af of breidt uit, `allocate` reserveert ruimte zonder het bestand te verlengen, `advise` geeft het toegangsprofiel door, `stat` leest metagegevens, `close` verbruikt de handle en wacht op vrijgave; destructie geeft synchroon terug via `file_drop`, en geen van beide paden lekt descriptoren.

`File::open` opent in alleen-lezenmodus, `File::create` opent voor schrijven en knipt af, `File::from_raw` neemt een door de backend al geopende handle over.

### I/O-scheduling

`IoSched` beperkt het aantal bytes in verkeer op basis van `IoClass` en `IoOpKind`; verzoeken die het budget overschrijden worden eerst opgeschort en pas na voltooiing van reeds afgeronde I/O, waarmee het quota wordt teruggeschreven, weer toegelaten.

- `new(max_inflight_cost)` en `with_default` instantiëren de scheduler; `DEFAULT_MAX_INFLIGHT_COST` bedraagt 4 MiB.
- `acquire` retourneert een `IoPermitFut`; zodra een `IoPermit` is verkregen, kan de operatie worden gestart.
- `read_at`, `write_at`, `readv_at` en `writev_at` voeren binnen de toegestane grenzen de corresponderende vaste-overdrachten uit. Alle vier accepteren ze alleen `&File<D>`, en lees- en schrijfoperaties met verschillende offsets op hetzelfde handle kunnen gelijktijdig worden uitgevoerd; `readv_at` en `writev_at` vereisen bovendien `FsExtDriver`.
- `set_share`, `share` en `set_class_cfg` passen de aandelen en kostenparameters per I/O-categorie aan.

### Uitbreidingsoperaties

Nadat `ext` is ingeschakeld, biedt `hio_fs::ext` `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` en `unsafe fn from_raw` aan. Intervallelocks en linkoperaties vereisen `FsExtDriver`.

Nadat `watch` is ingeschakeld, accepteert `FileWatch::open` een driver, een pad en een `WatchFilter`; `next` schrijft directorygebeurtenissen in de door de aanroeper verstrekte `Vec<DirEvent>`, en `close` lost de bewaking op.

### Schrijven per sector

`DirectBufWriter::new` gebruikt 4KB-sectoren; `with_sector` accepteert elke macht van 2 die minstens 4KB bedraagt; ongeldige waarden leveren `FsError::InvalidSectorSize` op.

`write` accepteert segmenten van willekeurige lengte; zodra een volledige sector is opgevuld, wordt die naar schijf geschreven. `flush` voltooit het laatste blok, waarna doorgeschreven kan worden. `close` voltooit, knipt indien nodig af tot de geschreven lengte en sluit. Bij een schrijffout blijft de sector intern bewaard; de volgende `write` of `flush` probeert het eerst opnieuw — de oproeper hoeft niets opnieuw in te dienen.

`flush_mode` bepaalt de voltooiingsmethode: `FlushMode::ZeroPad` doet uitsluitend nulinvulling, `FlushMode::ReadModifyWrite` leest eerst de oorspronkelijke sector op om de reeds opgeslagen bytes na het logische einde te behouden. `sync_on_flush` zorgt dat elke schijfschrijving tot aan de apparaatschrijfcache gaat. `exact_len` zorgt dat de bestandslengte gelijk is aan de logische schrijflengte; dit geldt alleen bij nulinvulling — read-modify-write is immers juist bedoeld om de sectortaart te behouden.

### Gepoolde stromende lezing/schrijving

`FileBufReader::new` gebruikt 64KB-blokken; `with_class` specificeert `SizeClass`. `fill_buf` leent het huidige venster uit, `consume` geeft het verbruikte voorvoegsel terug, `read` en `read_exact` kopiëren direct in het segment van de oproeper. Zodra het venster leeg is, wordt de buffer onmiddellijk teruggegeven; `release_idle` geeft ook het nog niet volledig gelezen venster terug aan de bufferpool en stelt de bestandsoffset terug naar de ongelezen bytes, die bij de volgende lezing opnieuw worden opgehaald.

`FileBufWriter::new` en `with_class` werken op dezelfde manier. `write_all` bufferen bytes in poolblokken; zodra een blok vol is, wordt het ingediend. `flush` dient de resterende bytes in en geeft de buffer terug. Een korte lezing hervat vanaf het gestopte offset; `Interrupted` wordt intern opnieuw geprobeerd, waarbij poolblokken niet opnieuw uit de pool worden geleend.

Voor ongebufferde bestanden: gebruik `DirectBufWriter`; de gepoolde schrijver kan bij `flush` een lengte van minder dan één sector indienen.

### Zero-copy bestandsdoorgeven

`send_file` accepteert `AsDriverFile` en `AsDriverSock`, valideert dat beide tot dezelfde driver behoren en initieert in een lus kernel-overdrachten tot de gevraagde lengte is verzonden of het einde van het bestand is bereikt; het aantal daadwerkelijk overgedragen bytes wordt teruggegeven.

`send_file_fallback` is bedoeld voor overdrachten met alleen `AsyncWriteRent`: per 64KB wordt een blok uit de bufferpool geleend, de gelezen bytes worden direct geschreven en het blok wordt na elke inlichting teruggegeven. De schrijfbare ruimte per lezing wordt ingeperkt tot het gevraagde interval; de driver leest niet buiten dat interval.

### Vrije operaties

`read` leest het gehele bestand, `write` overschrijft het gehele bestand, `metadata` leest de padmetadata, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` en `read_dir` corresponderen met de gelijknamige mapoperaties, en `list_file_li` retourneert alleen de namen van reguliere bestanden in de map.

## Details prestatiemeting

${ ./bench/detail.md }
