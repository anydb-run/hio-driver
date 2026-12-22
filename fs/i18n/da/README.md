# hio_fs

hio's asynkrone filsystemlag.

Det dækker lagermotorens fulde krav til disk med én åbning, et par fastpunkts-overførsler og en gruppe fristående operationer: læs/skriv efter offset, tre persistensniveauer, pladsreservering, cache-hint, katalogoprettelse, omnavngivelse og enumeration.

Hele grænsefladen er uden OS-betinget kompilering; samme opkald kan drive både minde-simulering og kqueue-, io_uring- og IOCP-bagende.

Åbningsindstillinger binderes til en driver og returnerer direkte `File`. `File` implementerer fastpunkts-leje-trættet, så generiske hjælpere ikke behøver at angive en specifik drivertype.

`DirectBufWriter` samler vilkårligt lange småskiver til hele sektorer og skriver dem til filer åbnet i ubuffret tilstand. `FileBufReader` og `FileBufWriter` låner hver gang kun én blok fra bufferpoolen; når et hank er i pause, besætter det ikke længere en buffer.

`send_file` initierer kernetransmission kun, hvis fil og sokkel hører til samme driver; `send_file_fallback` giver poolbaseret relæ for bagende uden sendfile.

Alle stieparametre har uafhængige levetider. Lokale stier med kort levetid kan direkte overflades til enhver operation uden at forlænge driverens låning.

`std` er aktiveret som standard og giver en bekvem `Path`/`OsString`-grænseflade samt konvertering til og fra `std::io::Error`; når den er deaktiveret, bygges der med `no_std + alloc`, og stier overgives via `PathArg`. `ext` aktiverer udvidet metadata, intervallåse, scatter/gather I/O og linkoperationer, mens `watch` aktiverer `FileWatch`; begge kræver `std`.

## Ydelsesmåling

${ ./bench.md }

## Kerneegenskaber

- Driver som kontekst: `OpenOpt::new(driver)` husker driveren, `open` returnerer direkte `File`; `File` implementerer samtidig `AsyncReadAtRent`, `AsyncWriteAtRent` og `AsDriverFile`; læsning efter offset fremrykker ikke markøren, flere læsere kan dele samme hank.
- Tre synkroniseringsniveauer: `sync_data` flusher kun data, `sync_barrier` flusher også metadata til disk, `sync_all` går forbi enhedens skrive-cache (på macOS er det `F_FULLFSYNC`).
- Automatisk sektorsammensætning: `DirectBufWriter` indeholder internt en sektoralignet buffer; når en hel sektor er skrevet, tømmes den øjeblikkelig til disk; `flush` fuldender den sidste blok efter `FlushMode` – nulopfyldning, eller læsning tilbage af den oprindelige sektor for at bevare dens ålebytes. Ingen heap-allokering på den hurtige sti.
- Poolet strømningsbaseret læs/skriv: `FileBufReader` og `FileBufWriter` låner blokke fra [BufPool](https://docs.rs/hio_buf) efter behov, afleverer dem straks når de er tomme, og inaktive håndterer optager ikke hukommelse.
- Null-kopi uden krydsafhængigheder: `send_file` begrænser kun `SendFileDriver`, `AsDriverFile` og `AsDriverSock`; den validerer først, at fil og sokkel stammer fra samme driver, før bagenden triggerer `sendfile`, `SPLICE` eller `TransmitFile`; pakken afhænger derfor ikke af nogen netværksprotokolpakke.
- Lineær ejendomsret for håndtag: `close` forbruger håndtaget og venter på driverens asynkrone lukning; destruktøren frigiver håndtaget synkront i den kaldende tråd via `file_drop` – nulallokering, og ingen afhængighed af eksekverer.

## Filstruktur

- `src/error.rs`: `FsError`-grene `Io`, `InvalidSectorSize`, `DriverMismatch`, `Result`-alias og konvertering til `std::io::Error`.
- `src/opt.rs`: `OpenOpt` kædebaseret bygger, der dækker læs/skriv, opret, eksklusiv opretning, truncering, tilføjelse, direkte skrivning, cache-undgåelse og tilladelsesbits.
- `src/file.rs`: `File`s åbning, fastpunkts-overførsler, udfyldningslæsning og udtømningsskrivning, synkronisering, truncering, reservering, hint, metadata og lukning.
- `src/op.rs`: fristående funktioner til hel-fil-læs/skriv og katalogadministration, der modtager driver og sti.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` og `DEFAULT_MAX_INFLIGHT_COST` – begrænsning af byte i transit efter I/O-kategori.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` og `FileBufWriter`, delte afbrydselsgenforsøg og bufferingsløkker.
- `src/ext.rs`: Udvidede operationer under `ext`-egenskaben, herunder tidsstempler, inode, intervallåse, hårde links og symbolske links.
- `src/watch.rs`: `FileWatch` under `watch`-egenskaben, der indsnævrer katalogovervågning til et enkelt filnavn.
- `src/send_file.rs`: `send_file` og `send_file_fallback`.
- `examples/fs_direct.rs`: en komplet demonstration af ubuffret skrivning af ulige fragmenter, hvorefter læsning og verifikation gennem poolbaseret læser.

## Brug og grænseflade

Følgende komplette, kørbare eksempel svarer til `examples/fs_direct.rs`:

```rust
//! Skriver fragmenter af ulige længde til ubuffrede filer via en sektoralignet skriver og læser dem derefter tilbage via en poolet læser.
//!
//! Simuleret bagende gemmer hele eksemplet i hukommelsen, så det kan køres i ethvert miljø uden at røre reelle deskriptorer. Hver future drives af
//! den lille løkke herunder og kræver ikke en executor-crate.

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

/// Fragmentstørrelser sendt til skriveren, alle sektor-misalignerede.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Katalog, eksemplet skriver til.
const DIR: &str = "/demo";

/// Poller `fut` mellem løkskridt og driver den til fuldførelse.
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
  // Inden bagenden erklærer understøttelse afviser simuleret bagende ubuffret åbning.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Fragmenter i vilkårlig længde strømmekombineres til hele sektorer.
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
  // Klipper nulpadningen på den sidste sektor tilbage til den logiske længde.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Læses tilbage på én gang via en poolblok – netop de pågældende bytes.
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

## Grænseflade

### Åbning

Hver metode på `OpenOpt` forbruger og returnerer byggeren; `open` låner byggeren til at fuldføre åbningen. `direct(true)` kræver, at bagenden nativt aktiverer ubuffret overførsel; når enheden ikke kan opfylde dette, fejler åbningen direkte i stedet for at stille falde tilbage til sidecache, så tilkalderens nedgraderingsgren er altid nåelig.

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

`raw_opt` henter den underliggende `hio_trait::OpenOpt`, `driver` henter den boundede driver.

### Fastpunkts-overførsler og lagerforvaltning

`File::read_at` og `write_at` initierer hver især én overførsel og returnerer det faktiske byteantal samt bufferen. `read_exact_at` og `write_all_at` itererer internt, hvor hver iterering kun overgiver den endnu ubehandlede del som et udsnit af samme buffer, uden at der kopieres byte i hele forløbet. `readv_at` og `writev_at` kræver, at driveren implementerer `FsExtDriver`, accepterer scatter/gather-bufferer og kaldes med `&self`; `read_to_end(off, prealloc_max)` læser fra den angivne forskydning til filens ende.

`sync_data`, `sync_barrier` og `sync_all` svarer til tre persistensniveauer; `set_len` truncere eller udvider, `allocate` forbeholder plads uden at forlænge filen, `advise` angiver adgangsmønster, `stat` læser metadata, `close` forbruger håndtaget og venter på frigivelsen; destruktøren returnerer synkront via `file_drop` – ingen af de to spor lækker deskriptor.

`File::open` åbner kun-til-læsning; `File::create` skriver og truncerer; `File::from_raw` overtager en hank, bagenden allerede har åbnet.

### I/O-scheduling

`IoSched` begrænser byte i transit efter `IoClass` og `IoOpKind`; anmodninger der overskrider budgettet sættes i ventemodus, indtil gennemførte I/O-operationer returnerer kvoten, hvorefter de gives tilladelse til at fortsætte.

- `new(max_inflight_cost)` og `with_default` opretter scheduleren; `DEFAULT_MAX_INFLIGHT_COST` er 4 MiB.
- `acquire` returnerer `IoPermitFut`; når ventetiden er overstået, kan `IoPermit` bruges til at initiere en operation.
- `read_at`, `write_at`, `readv_at` og `writev_at` udfører de tilsvarende faste positionsoverførsler inden for tilladte grænser. Alle fire tager kun `&File<D>` imod, og læsning/skrivning med forskellige forskydninger på samme handle kan foregå parallelt; `readv_at` og `writev_at` kræver desuden `FsExtDriver`.
- `set_share`, `share` og `set_class_cfg` justerer andele og kostparametre for hver I/O-kategori.

### Udvidede operationer

Når `ext` er aktiveret, giver `hio_fs::ext` adgang til `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` og `unsafe fn from_raw`. Intervallåse og linkoperationer kræver `FsExtDriver`.

Når `watch` er aktiveret, modtager `FileWatch::open` driver, sti og `WatchFilter`; `next` skriver katalogbegivenheder ud i den `Vec<DirEvent>`, som kalderen leverer, og `close` frigiver overvågningen.

### Sektorskrivning

`DirectBufWriter::new` bruger 4KB-sektorer; `with_sector` accepterer enhver potens af 2 påmindst 4KB; ugyldige værdier returnerer `FsError::InvalidSectorSize`.

`write` accepterer skiver med vilkårlig længde; når en hel sektor er skrevet, tømmes den øjeblikkelig; `flush` fuldender den sidste blok, hvorefter skrivning kan fortsætte; `close` fuldender, eventuelt truncerer til skrevne længde og lukker. Ved skrivefejl holdes sektoren stadig internt; næste `write` eller `flush` forsøger igen først; tilkalderen behøver ikke at genindsende.

`flush_mode` vælger fuldendelsesmetode: `FlushMode::ZeroPad` udfører kun nulopfyldning; `FlushMode::ReadModifyWrite` læser først den oprindelige sektor tilbage og bevarer bytes efter det logiske slutpunkt. `sync_on_flush` får hver tømning til at gå igennem enhedens skrive-cache. `exact_len` gør filens længde lig med den logiske skrevne længde, kun i nulopfyldningstilstand – læs-skift-skriv er meningsfuld for at bevare sektorens åle.

### Poolbaseret strømnings-I/O

`FileBufReader::new` bruger 64KB-blokke; `with_class` angiver `SizeClass`. `fill_buf` låner det aktuelle vindue; `consume` returnerer den forbrugte præfiks; `read` og `read_exact` kopierer direkte til tilkalderens skive. Når vinduet er tømt, returneres bufferen øjeblikkeligt; `release_idle` returnerer også delvist læste vinduer til bufferpoolen og trækker filens offset tilbage til de ulæste bytes; næste læsning henter dem igen.

`FileBufWriter::new` og `with_class` fungerer på samme måde. `write_all` gemmer bytes i poolblokke; når de er fulde, forcommiteres de; `flush` forcommiterer resterende bytes og returnerer bufferen. Korte læsninger genoptages fra det standsede offset; `Interrupted` gentages internt; bufferblokke lånes ikke igen på grund af det.

Til ubuffrede filer skal `DirectBufWriter` bruges: poolbaserede skribenter kan ved `flush` forcommitere mindre end en fuld sektor.

### Null-kopi filoverførsel

`send_file` modtager `AsDriverFile` og `AsDriverSock`; efter at have valideret, at begge hører til samme driver, itererer den med kernetransmissions indtil den ønskede længde er leveret eller filslutning er nået; returnerer faktisk overført byteantal.

`send_file_fallback` sigter mod overførsler med kun `AsyncWriteRent`: låner 64KB-blokke fra bufferpoolen, læser og skriver efterhånden; blokke returneres efter hver forcommitering. Hver læsningens skrivbare interval snævrer ind til det anmodede område; driveren læser ikke ud for det.

### Frie operationer

`read` læser hele filen; `write` overskriver hele filen; `metadata` læser stiens metadata; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` og `read_dir` svarer til respektive katalogoperationer med samme navn; `list_file_li` returnerer kun navne på almindelige filer under kataloget.

## Ydelsesmåling – detaljer

${ ./bench/detail.md }
