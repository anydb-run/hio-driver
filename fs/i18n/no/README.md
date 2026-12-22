# hio_fs

Asynkront filsystemlag i hio.

Med én åpning, ett par posisjonerte overføringer og ett sett med frie operasjoner, dekker det alle diskkravene fra lagringmotoren: les/skriv etter forskyvning, tre persistensnivåer, romreservering, hurtigbuftehints, mappelagning, omdøpning og listeover.

Hele grensesnittet inneholder ingen operativsystem-betinget kompilering. Det samme kallet kan både styre in-memory-simulering og kqueue-, io_uring- og IOCP-bakter.

Åpnevalg bindes til en driver og returnerer direkte `File`. `File` implementerer den posisjonerte leietraiten, slik at generelle hjelpefunksjoner ikke trenger å angi en spesifikk drivertype.

`DirectBufWriter` setter sammen små skiver av vilkårlig lengde til hele sektorer og skriver til filer åpnet i ubuffert modus. `FileBufReader` og `FileBufWriter` lener bare én blokk fra hurtigbuftpoolen av gangen, og en pause frigjør buffelen.

`send_file` initierer kun kjerneoverføring når fil og sokkel tilhører samme driver; `send_file_fallback` tilbyr poolbasert videresending for bakhender uten sendfile.

Alle stisparametere har hver sin uavhengige levetid. Lokale stier med kort levetid kan leveres direkte til enhver operasjon uten å forlenge driverens leie.

Som standard er `std` aktivert, med lette grensesnitt for `Path`/`OsString` og gjensidig konvertering med `std::io::Error`; når deaktiveret bygges med `no_std + alloc`, og stier overføres via `PathArg`。`ext` aktiverer utvidede metadata, intervall-låser, scatter-gather-I/O og lenkeoperasjoner, `watch` aktiverer `FileWatch`. Begge krever `std`。

## Ytelsesvurdering

${ ./bench.md }

## Kjernefunksjoner

- Driver som kontekst: `OpenOpt::new(driver)` husker driveren, og `open` returnerer direkte `File`; `File` implementerer både `AsyncReadAtRent`, `AsyncWriteAtRent` og `AsDriverFile`, slik at lesing etter forskyvning ikke fremskyter markøren, og flere lesere kan dele samme håndtering.
- Tre sync-trinn: `sync_data` flusher kun data, `sync_barrier` skriver også metadata til disk, og `sync_all` skriver forbi enhetens skrivesjekk (på macOS `F_FULLFSYNC`).
- Automatisk sektorfylling: `DirectBufWriter` holder internt en sektorjustert buffer, og når en hel sektor er full skrives den umiddelbart til disk. Ved `flush` fylles siste blokk etter `FlushMode` — nulltelling, eller lese tilbake den opprinnelige sektoren for å bevare bitteløpet. Ingen heap-allocering i varmen.
- Poolt strømvis lesing/skriving: `FileBufReader` og `FileBufWriter` låner blokker fra [BufPool](https://docs.rs/hio_buf) etter behov, returnerer dem når de er tomme, og inaktive håndtak bruker ikke minne.
- Nullkopi uten kryssavhengigheter: `send_file` krever kun `SendFileDriver`, `AsDriverFile` og `AsDriverSock`, validerer først at fil og sokkel kommer fra samme driver, før bakhenten triggerer `sendfile`, `SPLICE` eller `TransmitFile`; pakken har dermed ingen avhengigheter av nettverksprotokollpakker.
- Lineær eierskap for hendler: `close` forbruker hendelen og venter på at driveren lukker asynkront; destruksjon frigir hendelen synkront i kallelsertråden via `file_drop`, null allokering, og ingen avhengighet av eksekveringsmotor.

## Fyllayout

- `src/error.rs`: `Io`, `InvalidSectorSize` og `DriverMismatch`-treen i `FsError`, `Result`-aliasen og konvertering til `std::io::Error`.
- `src/opt.rs`: `OpenOpt`-kjedebygger, dekker les/skriv, lag, eksklusive lag, tynge, legge til, direkte skriv, unngå hurtigbuffer og rettighetsbiter.
- `src/file.rs`: Åpne `File`, posisjonerte overføringer, fyll-læs og tømm-skriv, sync, tynge, reserver, hint, metadata og lukke.
- `src/op.rs`: Frie funksjoner for hel-fil les/skriv og mappestyring, mottar driver og sti.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` og `DEFAULT_MAX_INFLIGHT_COST` – begrenser antallet inngående byte per I/O-klasse.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` og `FileBufWriter`, delt avbryt-gjenprøving og midlertidig lagringsløkke.
- `src/ext.rs`: utvidede operasjoner under egenskapen `ext`, inkludert tidsstemplar, inode, intervall-låser og hardlinks, symbolske lenker.
- `src/watch.rs`: `FileWatch` under egenskapen `watch`, innsnarrower katalogovervåking til en enkelt filnavn.
- `src/send_file.rs`: `send_file` og `send_file_fallback`.
- `examples/fs_direct.rs`: Fullstendig demo: ubuffert skriving av skiver med ulik lengde, deretter lest tilbake og verifisert med en poolbasert leser.

## Bruk og grensesnitt

Følgende fullt kjørbar eksempel svarer til `examples/fs_direct.rs`:

```rust
//! Skriv blokker med ujevne lengder til ubuffert fil via sektorjustert skriver, les dem tilbake via poolt leser.
//!
//! Simuleringsbackenden holder hele eksemplet i minnet, slik at det kan kjøres i ethvert miljø uten å røre ekte deskriptorer. Hver future drives av
//! den lille løkken nedenfor og krever ikke en eksekutorkrate.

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

/// Størrelsen på blokkene som sendes til skriveren, ingen er sektorjusterte.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Mållen som eksemplet skriver til.
const DIR: &str = "/demo";

/// Røst `fut` mellom løkketrinn, driv den til fullføring.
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
  // Før backenden deklarerer støtte, avslår simuleringsbackenden ubuffert åpning.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Blokker av vilkårlig lengde, strømmes og slås sammen til hele sektorer.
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
  // Klipp nullfyllingen på siste sektor ned til logisk lengde.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Leses tilbake i ett via én pullettblokk, gir nøyaktig de bytes.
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

## Grensesnitt

### Åpne

Hver metode i `OpenOpt` forbruker og returnerer byggeren; `open` låner byggeren for å fullføre åpningen. `direct(true)` krever at bakhenten native aktiverer ubuffert overføring; hvis enheten ikke kan oppfylle dette, feiler åpningen direkte i stedet for å stille falle tilbake til sidesjølbuffer, slik at nedgraderingsgrenen alltid er nåbar.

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

`raw_opt` henter den underliggende `hio_trait::OpenOpt`, `driver` henter den bundne driveren.

### Posisjonert overføring og lagringsstyring

`File::read_at` og `write_at` utløser hver én overføring og returnerer faktisk antall byte og plassen. `read_exact_at` og `write_all_at` løyper internt, og hender kun et uprosessert segment av samme plassen sin visning hver gang, uten å kopiere byte underveis. `readv_at` og `writev_at` krever at driveren implementerer `FsExtDriver`, mottar scatter-gather-plasser og kalles med `&self`; `read_to_end(off, prealloc_max)` leser fra angitt forskyvning til filens slutt.

`sync_data`, `sync_barrier` og `sync_all` samsvarer med tre persistensnivåer; `set_len` kutter eller forlenger, `allocate` reserverer plass uten å forlenge fila, `advise` angir tilgangsmønster, `stat` leser metadata, `close` forbruker hendelen og venter på frigjøring; destruksjon returnerer synkront via `file_drop`, og ingen av de to banene leaker deskriptor.

`File::open` åpner i skrivebeskyttet modus, `File::create` skriver og tynge, og `File::from_raw` overtar en allerede åpnet håndtering fra bakhenten.

### I/O-scheduling

`IoSched` begrenser inngående byte etter `IoClass` og `IoOpKind`; forespørsler som overstiger budsjettet henges opp, og slippes først når fullført I/O har returnert kvoten sin.

- `new(max_inflight_cost)` og `with_default` oppretter scheduleren, `DEFAULT_MAX_INFLIGHT_COST` er 4 MiB。
- `acquire` returnerer en `IoPermitFut`; når en `IoPermit` er oppnådd, kan operasjoner utføres.
- `read_at`, `write_at`, `readv_at` og `writev_at` utfører de tilsvarende faste posisjonsbaserte overføringene innenfor tillatelsene. Alle de fire tar bare imot `&File<D>`, og lesing og skriving med ulike forskyvninger på samme håndtak kan utføres parallelt. `readv_at` og `writev_at` krever dessuten `FsExtDriver`.
- `set_share`, `share` og `set_class_cfg` justerer andel- og kostparameter for hver I/O-klasse.

### Utvidede operasjoner

Når `ext` er aktivert, gir `hio_fs::ext` `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` og `unsafe fn from_raw`. Intervall-låser og lenkeoperasjoner krever `FsExtDriver`.

Når `watch` er aktivert, mottar `FileWatch::open` driver, sti og `WatchFilter`; `next` skriver kataloghendelser inn i kallerens `Vec<DirEvent>`, og `close` frigjør overvåkingen.

### Sektorskriv

`DirectBufWriter::new` bruker 4KB-sektorer; `with_sector` godtar noen som helst potens av 2 på 4KB eller større — ugyldige verdier returnerer `FsError::InvalidSectorSize`.

`write` godtar skiver av vilkårlig lengde; når en hel sektor er full skrives den til disk. `flush` fyller siste blokk, og skriving kan fortsette deretter; `close` fyller, tynge etter behov til skrive-lengden og lukker. Ved skrivefeil ligger sektoren fortsatt internt, og neste `write` eller `flush` vil først prøve igjen — avsenderen trenger ikke å sende på nytt.

`flush_mode` velger fyllingsmåte: `FlushMode::ZeroPad` gjør kun nulltelling, mens `FlushMode::ReadModifyWrite` leser tilbake den opprinnelige sektoren for å bevare byteene etter logisk slutt. `sync_on_flush` gjør at hver disk-skriv når forbi enhetens skrivesjekk. `exact_len` gjør at fillengden likestilles med logisk skrive-lengde, og virker kun ved nulltelling — lese-endre-skrive er nettopp for å bevare sektorens hale.

### Poolbasert streaming

`FileBufReader::new` bruker 64KB-blokker; `with_class` angir `SizeClass`. `fill_buf` låner det gjeldende vinduet, `consume` returnerer prefikset, og `read` og `read_exact` kopierer direkte til avsenderens skive. Når vinduet er tomt returneres buffelen umiddelbart; `release_idle` gir tilbake også det uferdigede vinduet til hurtigbuftpoolen og tilbakeruller filforskyvningen til de ulste byteene, slik at de hentes på nytt ved neste lesing.

`FileBufWriter::new` og `with_class` brukes på samme måte. `write_all` demper byteene i en poolblokk og sender den når den er full; `flush` sender resten og returnerer buffelen. Kort lesing fortsetter fra den stoppeta forskyvningen, `Interrupted` retryes internt, og poolblokken gjentas ikke.

Bruk `DirectBufWriter` for ubufferte filer: poolbaserte skribere kan ved `flush` sende mindre enn en hel sektor.

### Nullkopi filoverføring

`send_file` mottar `AsDriverFile` og `AsDriverSock`, validerer at begge tilhører samme driver før den kjører en kjerneoverføring, fortsetter til den forespurte lengden er levert eller filslutt treffes, og returnerer antall overførte bytes.

`send_file_fallback` rettes mot overføringer med kun `AsyncWriteRent`: leser fra hurtigbuftpoolen i 64KB-blokker, skriver ut det som leses, og blokken returneres etter hver sending. Det skrivebare området ved hver lesing innsnevnes til forespørselsintervallet, slik at driveren ikke leser utenfor intervallet.

### Frie operasjoner

`read` leser hele fila, `write` overskriver hele fila, `metadata` leser stismetadata, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` og `read_dir` tilsvarer respektive mappoperasjoner, og `list_file_li` returnerer kun navnene på vanlige filer i mappen.

## Detaljer for ytelsesvurdering

${ ./bench/detail.md }
