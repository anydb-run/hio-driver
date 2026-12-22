# hio_fs

Den asynkrone filsystemetappen til hio.

Med eitt opne, eitt par posisjonerte overføringar og ei gruppe frie operasjonar dekkjer det alle diskkrav som lagringsmotor stiller: lesing og skriving med forskyving, tre persteniseringsnivå, plassenreservering, cache-hint, katalogoppretting, namneskifte og oppteljing.

Gjennom heile grensesnittet finst det ingen operativsystem-avhengig kondisjonell kompileringskoding; same kall drivar både minnesimulering og kqueue-, io_uring- og IOCP-bakgrunn.

Opnealternativ knyttast til ein drivar og retnar direkte `File`. `File` implementerer det posisjonsbaserte leasingtrekket, slik at generelle hjelparar ikkje treng å nemne ein konkret drivartype.

`DirectBufWriter` samlar små snitt av vilkårleg lengd til heile sektorar og skriv til filar opna i ubufraert modus. `FileBufReader` og `FileBufWriter` lener berre eitt blokk frå bufferpoolen i kvar runde; når hanteren set i pause, okkuperer han ikkje lenger plassen i bufferen.

`send_file` startar kjerneroverføring berre når fil og sokkel til høvør er knytt til same drivar; `send_file_fallback` gir ei poolbasert midlere overføring for bakgrunnar utan sendfile.

Alle sti-argument har kvar for seg eigen livetid. Lokale stiar med kort livetid kan leverast direkte til kva som helst operasjon utan å forlengje lånet til drivaren.

`std` er aktivert som standard og gjev handige grensesnitt for `Path`/`OsString` og konvertering til og frå `std::io::Error`; når det er slått av, byggast med `no_std + alloc`, og stigar vert overførte via `PathArg`. `ext` slår på utvida metadata, område-lås, spreidd/samla I/O og lenkeoperasjonar, `watch` slår på `FileWatch`, og begge krev `std`.

## Ytingsevaluering

${ ./bench.md }

## Kjernetrekka

- Drivar som kontekst: `OpenOpt::new(driver)` lagrar drivaren, `open` retnar direkte `File`; `File` implementerer både `AsyncReadAtRent`, `AsyncWriteAtRent` og `AsDriverFile`, lesing med forskyving flyttar ikkje posisjonen, og fleire lesarar kan dele same hanter.
- Tre synkroniseringsnivå: `sync_data` slår berre data, `sync_barrier` slår både metadata og data til disk, `sync_all` går ned til skrivesjauken i utstyret (på macOS er det `F_FULLFSYNC`).
- Automatisk sektorsamlings: `DirectBufWriter` inneheld eit sektorjustert buffer internt; når heile sektor er full, skrivast det umiddelbart til disk, og `flush` utfyller det siste blokket i samsvar med `FlushMode` – nullutfylling, eller les-tilbake-og-bevar endebyte frå originalsektoren. Ingen høgtilvising på den varme stigen.
- Poola strømseks lesing og skriving: `FileBufReader` og `FileBufWriter` lånar blokkar frå [BufPool](https://docs.rs/hio_buf) etter behov, gir dei tilbake når dei er tomme, og inaktive handtak brukar ikkje minne.
- Nullkopiering utan kryssavhengigheit: `send_file` krever berre `SendFileDriver`, `AsDriverFile` og `AsDriverSock`, verifierar at fil og sokkel kjem frå same drivar, før bakgrunnen får starta `sendfile`, `SPLICE` eller `TransmitFile`; pakka avhengar difor av ingen nettverksprotokollpakke.
- Lineær eigarenskap for handtaket: `close` konsumerer handtaket og ventar på asynkron lukking frå driveren; destruksjonen frigjer i staden handtaket synkront i kallthreaden via `file_drop`, med null allokering og er ikkje avhengig av executor。

## Filstruktur

- `src/error.rs`: Grenene `Io`, `InvalidSectorSize` og `DriverMismatch` i `FsError`, aliasen `Result` og konvertering til `std::io::Error`.
- `src/opt.rs`: `OpenOpt` kjedebygger, dekkjer lesing/skriving, oppretting, eksklusiv oppretting, skjering, tilleggsskriving, direktskriving, cache-fri og rettighetsbitar.
- `src/file.rs`: Opning, posisjonert overføring, utfyllingslesing og tømmingsskriving, synkronisering, skjering, reservering, hint, metadata og stenging for `File`.
- `src/op.rs`: Frie funksjonar for heilfil lesing/skriving og kataloghandstering, tek drivar og sti.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` og `DEFAULT_MAX_INFLIGHT_COST`, avgrensar byte i flyt etter I/O-klasse.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` og `FileBufWriter`, den delte avbrotsgjenprøving- og bufferingslusa.
- `src/ext.rs`: Utvida operasjonar under `ext`-eigenskapen, inkludert tidsstempel, inode, område-lås, harde lenkjer og symbolske lenkjer.
- `src/watch.rs`: `FileWatch` under `watch`-eigenskapen, smalar katalogovervakinga inn til eit filnamn.
- `src/send_file.rs`: `send_file` og `send_file_fallback`.
- `examples/fs_direct.rs`: Full demonstrasjon av ubufraert skriving av ujevne fraktar, deretter lesing attende og verifisering via poolbasert lesar.

## Bruk og grensesnitt

Føljande fullt kjørleg eksempel samsvarer med `examples/fs_direct.rs`:

```rust
//! Skriv blokkar av ulik lengd til ubufferte filar via ein sektorjustert skrivar, og les dei tilbake med ein poola lesar.
//!
//! Den simulerte bakkenden lagrar heile dømet i minnet, så ingen sanne deskriptorar trengstast – det kan køyrast i kva miljø som helst. Kvar future blir
//! driven av den lille sluksen nedenfor, utan behov for ein eksekutorkrate.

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

/// Blokkstorleikar som vert overleverte til skrivar, ingen av dei er sektorjusterte.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Katalogen som dømet skriv til.
const DIR: &str = "/demo";

/// Pollar `fut` mellom trinn i sluken og driv han til fullføring.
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
  // Før bakkenden erklærar støtte, vil den simulerte bakkenden avvise ubuffert opning.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Blokkar av vilkårleg lengd, strømseks samanlagde til heile sektorar.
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
  // Klipp nullfyllinga i den siste sektoren ned til den logiske lengda.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Lesast tilbake i eitt via éin poolblokk, og få nøyaktig dei byttane.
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

### Opning

Kvar metode på `OpenOpt` forbrukar og retnar attende byggeren; `open` lånar byggeren for å fullføre opninga. `direct(true)` krev at bakgrunnen natively startar ubufraert overføring; når utstyret ikkje kan oppnå dette, mislukkar opninga direkte i staden for stille falle på sidesjauken, slik at kallar sin nedgraderingsgren alltid er nåleg.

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

`raw_opt` hentar den underliggjande `hio_trait::OpenOpt`, medan `driver` hentar den bundne drivaren.

### Posisjonert overføring og lagringhandstering

`File::read_at` og `write_at` startar kvar ein overføring og returnerer talet på faktiske byte og bufferen. `read_exact_at` og `write_all_at` loopar intern, kvar gang vert berre den ubehandla delen overleitt til eit utsyn av same buffer, utan å kopiere byte i heile løpet. `readv_at` og `writev_at` krev at drivaren implementerer `FsExtDriver`, mottar spreidd/samla bufferar og vert kalla med `&self`; `read_to_end(off, prealloc_max)` les frå oppgitt forskyving til slutten av fila.

`sync_data`, `sync_barrier` og `sync_all` svarar til tre nivåer for persistering; `set_len` kutter av eller utvidar, `allocate` reserverer rom utan å utvida filen, `advise` indikerer tilkomstmønster, `stat` les metadata, `close` konsumerer handtaket og ventar på frigjering; destruksjonen returnerer i staden synkront via `file_drop`, og ingen av dei to spora lekkjer descriptorar。

`File::open` opnar berre for lesing, `File::create` skriv og skjer av, `File::from_raw` tek over hanteren som bakgrunnen allereie har opna.

### I/O-kjettering

`IoSched` avgrensar byte i flyt etter `IoClass` og `IoOpKind`; forespurnadar som overskir budsjettet vert sette i vent til fullførte I/O har gjeve tilbake kvotene.

- `new(max_inflight_cost)` og `with_default` opprettar kjetteraren, `DEFAULT_MAX_INFLIGHT_COST` er 4 MiB.
- `acquire` returnerer `IoPermitFut`; etter å ha fått `IoPermit` kan ein starte operasjonen.
- `read_at`, `write_at`, `readv_at` og `writev_at` utfører dei tilhøyrande faste posisjonsbaserte overføringane innanfor løyvet. Alle dei fire tek berre imot `&File<D>`, og lesing og skriving ved ulike forskyvingar på same handtak kan utførast samstundes. `readv_at` og `writev_at` krev dessutan `FsExtDriver`.
- `set_share`, `share`, `set_class_cfg` justerer andelar og kostnadsparametrar for kvar I/O-klasse.

### Utvida operasjonar

Med `ext` aktivert gjev `hio_fs::ext` `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` og `unsafe fn from_raw`. Område-lås og lenkeoperasjonar krev `FsExtDriver`.

Med `watch` aktivert mottar `FileWatch::open` drivar, stig og `WatchFilter`, `next` skriv kataloghendingar inn i `Vec<DirEvent>` som kallarparten overleier, `close` frigjev overvakinga.

### Skrivar på sektor

`DirectBufWriter::new` brukar 4KB-sektor, `with_sector` tek mottak av nokon som helst 2-potens større enn eller lik 4KB, ulovleg verdi gjev `FsError::InvalidSectorSize`.

`write` tek snitt av vilkårleg lengd; når heile sektor er full, skrivast det umiddelbart til disk. `flush` utfyller det siste blokket, og ein kan halde på med skriving etterpå. `close` utfyller, skjer av til skrivelengd etter behov og stengjer. Ved skrivefeil held sektoren fram å vere intern; neste `write` eller `flush` prøvast først, kaller treng ikkje innsende på nytt.

`flush_mode` velje utfyllingsmåte: `FlushMode::ZeroPad` gjer berre nullutfylling, `FlushMode::ReadModifyWrite` les først att originalsektoren og bevarar allereie lagra byte etter den logiske enden. `sync_on_flush` gjer at kvar disk-skriv går ned til skrivesjauken i utstyret. `exact_len` gjer at filen er nøyaktig like lang som den logiske skrivelengda, gjev berre under nullutfylling – les-modifiser-skriv er akkurat for å bevarer sektorens ende.

### Poolbasert streameskriving og lesing

`FileBufReader::new` brukar 64KB-blokkar, `with_class` spesifiserer `SizeClass`. `fill_buf` lener ut gjeldande vindu, `consume` gjev att prefikset, `read` og `read_exact` kopierer direkte til kallarens snitt. Når vinduet er tomt gjev det bufferen umiddelbart attende; `release_idle` gjev att òg ikkje-tomma vinda til bufferpoolen og tek tilbake filforskyvinga til ikkje-lesne byte, så neste lesing vil hente dei på nytt.

`FileBufWriter::new` og `with_class` har same bruksmåte. `write_all` lagre byte midlertidig i poolblokkar; når full, sende. `flush` sender resterande byte og gjev bufferen att. Kort lesing fortset frå den forskyvinga ho stoppa; `Interrupted` prøvast intern, bufferblokken vart ikkje lånt att på grunn av dette.

For ubufraert fil, bruk `DirectBufWriter`: poolskrivar kan ved `flush` berre sende mindre enn heil sektors lengd.

### Nullkopieringsfiloverføring

`send_file` tek mottak av `AsDriverFile` og `AsDriverSock`, verifierer at dei begge tilhøyrer same drivar, og startar kjerneroverføring i ein løype inntil forespurt lengd er sendt eller filslutt er rekka; retnar faktisk overførte byte.

`send_file_fallback` er retta mot overføringar med berre `AsyncWriteRent`: låner 64KB-blokkar frå bufferpoolen, les og skriv, gjev blokken att etter kvar sending. Det skrivbare området for kvar lesing innsnevras til forespurt intervall; drivaren les ikkje utanfor intervallet.

### Frie operasjonar

`read` les heile fila, `write` skriv over heile fila, `metadata` les metadata for stien, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` og `read_dir` svarer til katalogoperasjonar med same namn, `list_file_li` listar berre namn på vanlege filar i katalogen.

## Detaljar om ytingsevaluering

${ ./bench/detail.md }
