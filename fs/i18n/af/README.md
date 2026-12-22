# hio_fs

Die asistiese lêerbedienstel-laag van hio.

Met een oopmaak, 'n paar vaste-oordragte en 'n stel vrye operasies, dek dit al die skifvereistes van die stoor-ontwerper: lees en skryf by verskuiwings, drie vastsleggingseinde, spasie-reservering, kas-opdragte, gidsmaakt, hernoem en lys.

Die hele interfasie bevat geen bestuurstelsel-bedingde kompilasie nie; dieselfde oproep kan beide geheue-simulasie asook kqueue, io_uring en IOCP-agterstes aanstuur.

Oopmaakopsies word aan 'n drywer gekoppel en gee direk 'n `File` terug. `File` implementeer die vaste-huring-eienskap, sodat algemene hulpies nie 'n spesifieke drywertipe hoef aan te wys nie.

`DirectBufWriter` voeg willekeurige kort snippers saam tot volledige sektore en skryf na lêers wat sonder bufferring oopgemaak is. `FileBufReader` en `FileBufWriter` ontleen slegs een blok per keer aan die buffervat; wanneer die handel ongewoon word, word die buffering vrygestel.

`send_file` begin slegs 'n kern-oordrag wanneer die lêer en die sokkel by dieselfde drywer val; `send_file_fallback` verskaf 'n gevulde oordrag-omleiding vir agterstes sonder sendfile.

Elke pad-parameter het 'n onafhanklike lewensduur. Kort-lewende plaaslike paaie kan direk aan enige operasie oorhandig word, sonder om die drywer se onlening te verleng.

`std` word wordelik ingeskakel en bied `Path`/`OsString`-gerieflike interfasie en wekselinge omtersette met `std::io::Error`; as dit afgeskakel word, word dit met `no_std + alloc` gebou en paaie word via `PathArg` oorgegee. `ext` skakel uitgebreide metadata, reikslotte, verspreide-vergaderde I/O en skakeloperasies aan; `watch` skakel `FileWatch` aan. Beide vereis `std`.

## Prestasie-evaluering

${ ./bench.md }

## Kernkenmerke

- Drywer as konteks: `OpenOpt::new(driver)` onthou die drywer, `open` gee direk 'n `File` terug; `File` implementeer gelyktydig `AsyncReadAtRent`, `AsyncWriteAtRent` en `AsDriverFile` — lees by verskuiwing skuif die wyser nie, en verskeie leesers kan dieselfde handel deel.
- Drie vastsleggingseinde: `sync_data` verfris slegs data, `sync_barrier` skryf metadata ook na skyf, `sync_all` gaan tot verby die toepastoet skrifkas (op macOS is dit `F_FULLFSYNC`).
- Outo-sektor-vulling: `DirectBufWriter` hou intern 'n sektor-uitgelikte buffering, skryf 'n volledige sektor onmiddellik na skyf, en `flush` vul die laaste blok op volgens `FlushMode` — nul-vulling, of die oorspronklike sektor word teruggelees om sy stertbytes te bewaar. Geen stel-toewysing op die warm pad nie.
- Gepoolde stroomles- en -skryf: `FileBufReader` en `FileBufWriter` leen blokke op aanvrag van [BufPool](https://docs.rs/hio_buf), herwin dit sodra dit leeg is, en inaktiewe handvatsels gebruik geen geheue nie.
- Nul-kopies sonder kruisafhanklikheid: `send_file` vereis slegs `SendFileDriver`, `AsDriverFile` en `AsDriverSock`, toets eers dat die lêer en sokkel van dieselfde drywer kom, en stuur dan na die agterste om `sendfile`, `SPLICE` of `TransmitFile` te aktiveer; hierdie pakket het dus geen afhanklikheid van enige netwerk-protokolpakke nie.
- Liniêre eienaarskap van handvatsels: `close` verbruik die handvat en wag totdat die drywer asinkroon sluit; dekonstruksie stel die handvat sinchroon vry via `file_drop` op die aanroepdraad, nul-toewysing, en is ook nie afhanklik van 'n eksekuteur nie.

## Lêerindeling

- `src/error.rs`: die `Io`, `InvalidSectorSize` en `DriverMismatch`-takke van `FsError`, die `Result`-alias en die omsetting na `std::io::Error`.
- `src/opt.rs`: die `OpenOpt` ketting-bouwer, deklaas lees/skryf, skep, eksklussie-skep, knip, byvoeg, direkte skryf, kasvry en regtebitte.
- `src/file.rs`: `File` se oopmaak, vaste-oordragte, vul-lees en uitleg-skryf, vastslegging, knip, reservering, opdragte, metadata en sluit.
- `src/op.rs`: vrye funksies vir hele lêer-lees/skryf en gidsbestuur, ontvang drywer en pad.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` en `DEFAULT_MAX_INFLIGHT_COST`, beperk in-vlug-teenslagte volgens I/O-kategorie.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` en `FileBufWriter`, met 'n gedeelde onderbrekingsherpoging- en stasie-lus.
- `src/ext.rs`: Uitgebreide operasies onder die `ext`-kenmerk, insluitend tydstempels, inodes, reikslotte en harde skakels, simboliese skakels.
- `src/watch.rs`: `FileWatch` onder die `watch`-kenmerk; beperk die gidsbewaking tot 'n enkele lêernaam.
- `src/send_file.rs`: `send_file` en `send_file_fallback`.
- `examples/fs_direct.rs`: 'n volledige demo van nie-gebufferde skryf van onewe fragmente, teruggelees en geverifieer deur 'n gevulde leeser.

## Gebruik en koppelvlak

Die volgende volledige, uitvoerbare voorbeeld stem ooreen met `examples/fs_direct.rs`:

```rust
//! Skryf fragmente van onewe lengte via 'n sektor-gelykde skrywer na 'n ongobufferde lêer, en lees dit terug met 'n gepoolde leser.
//!
//! Die mock-toegangspunt bewaar die volledige voorbeeld in geheue, dus hoef geen werklike beskrywers aangetik te word nie om in enige omgewing te loop. Elke future word deur
//! die kleiner lus hieronder aangedryf, sonder 'n uitvoer-crate.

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

/// Die fragmente-grootte wat aan die skrywer gegee word, almal nie sektor-gelyk nie.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Die gids waarheen die voorbeeld skryf.
const DIR: &str = "/demo";

/// Rol `fut` af tussen lusstappe, draf dit aan totdat dit voltooi is.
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
  // Voor die toegangspunt ondersteuning verklaar, word ongobufferde oopmaak deur die mock-toegangspunt geweier.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Fragmente van willekeurige lengte, stroomsgewys saamgesit in volle sektors.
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
  // Knip die nul-vul van die laaste sektor terug tot die logiese lengte.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Lees terug met een poelblok, en kry presies daardie byte.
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

## Interfasie

### Oopmaak

Elke metode van `OpenOpt` verbruik en gee die bouwer terug; `open` ontleen die bouwer om te open. `direct(true)` vereis dat die agterste nie-gebufferde oordragte inheems aktiveer; as die toestel nie kan voldoen nie, misluk oopmaak direk eerder as om stil na die bladsykas terug te val, sodat die neergraderingstak van die roeper altyg bereikbaar is.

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

`raw_opt` haal die onderliggende `hio_trait::OpenOpt` uit, en `driver` haal die gekoppelde bestuurder uit.

### Vaste-oordragte en stoorbestuur

`File::read_at` en `write_at` begin elk een vastpunt-oordrag en gee die werklike teenslagtetal en buffer terug. `read_exact_at` en `write_all_at` loop binne-in en gee elke keer slegs 'n onafgehandelde segment aan dieselfde buffer-uitsig; teenslagte word nie gedurende die hele proses gekopieer nie. `readv_at` en `writev_at` vereis dat die driver `FsExtDriver` implementeer, aanvaar verspreide-vergaderde buffers en word met `&self` aangeroep; `read_to_end(off, prealloc_max)` lees van die gespesifieerde verskuiwing tot aan die lêeieinde.

`sync_data`, `sync_barrier` en `sync_all` stem ooreen met drie vlakke van permanenting; `set_len` kort af of brei uit, `allocate` reserveer spasie sonder om die lêer te verleng, `advise` gee 'n wenk oor die toegangsmodus, `stat` lees metadata, `close` verbruik die handvat en wag vir vrygawe; dekonstruksie stel dit sinchroon terug via `file_drop`, geen van die twee spore lek 'n deskriptor nie.

`File::open` maak slegs-lees oop, `File::create` skryf en knip, en `File::from_raw` neem die agterste se reeds oopgemaakte handel oor.

### I/O-beskikking

`IoSched` beperk in-vlug-teenslagte volgens `IoClass` en `IoOpKind`; versoeke wat die begroting oorskry, word eers opgeskort en vrygestel nadat die voltooide I/O die kwotasie teruggegee het.

- `new(max_inflight_cost)` en `with_default` skep die beskikker; `DEFAULT_MAX_INFLIGHT_COST` is 4 MiB.
- `acquire` gee `IoPermitFut` terug; nadat op `IoPermit` gewag is, kan 'n operasie begin word.
- `read_at`, `write_at`, `readv_at` en `writev_at` voer binne die toegestane grense die ooreenstemmende vaste-aanwysingsoordragte uit. Al vier aanvaar slegs `&File<D>`, en lees- en skryfoperasies met verskillende verskuiwings op dieselfde hanteerder kan gelyktydig uitgevoer word; `readv_at` en `writev_at` vereis ook `FsExtDriver`.
- `set_share`, `share` en `set_class_cfg` pas die aandeel- en kosteparameters van elke I/O-kategorie aan.

### Uitgebreide operasies

Met `ext` ingeskakel, bied `hio_fs::ext` `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` en `unsafe fn from_raw` aan. Reikslotte en skakeloperasies vereis `FsExtDriver`.

Met `watch` ingeskakel, aanvaar `FileWatch::open` die driver, paadjie en `WatchFilter`; `next` skryf gidsgebeieneties in die `Vec<DirEvent>` wat die aanroeper verskaf, en `close` vrylaat die bewaking.

### Sektor-skryf

`DirectBufWriter::new` gebruik 4KB sektore, en `with_sector` aanvaar enige mag van 2 wat nie kleiner as 4KB is nie; ongeldige waardes gee `FsError::InvalidSectorSize` terug.

`write` aanvaar snystukke van enige lengte; 'n volledige sector word geskryf voor dit op die skif geplaas word; `flush` vul die laaste blokkie op, en skryf kan daarna voortgegaan word; `close` vul op, sny af tot die skryflengte indien nodig, en sluit. Wanneer 'n skrywing misluk, bly daardie sector nogtans intern; die volgende `write` of `flush` sal eers weer probeer, en die oproeper hoef nie weer in te dien nie.

`flush_mode` kies die vullingstelsel: `FlushMode::ZeroPad` doen slegs nul-vulling, `FlushMode::ReadModifyWrite` lees die oorspronklike sektor terug en bewaar die byte ná die logiese einde. `sync_on_flush` maak dat elke skryf na skyf tot by die toepastoet skrifkas gaan. `exact_len` maak die lêerlengte gelyk aan die logiese skryflengte, en geld slegs by nul-vulling — lees-modifiseer-skryf bestaan juis om die stert van die sektor te bewaar.

### Gevulde stroom-lees/skryf

`FileBufReader::new` gebruik 64KB blokke, en `with_class` spesifiseer die `SizeClass`. `fill_buf` ontleen die huidige venster, `consume` gee die voorvoegsel terug, en `read` en `read_exact` kopieer direk na die roeper se snipper. 'n Leeggeleesde venster stel die buffering onmiddellik terug; `release_idle` gee ook 'n onleeggeleesde venster aan die buffervat terug en skuif die lêerverskuiwing terug na die ongeleeste bytes, sodat hulle die volgende keer weer opgehaal word.

`FileBufWriter::new` en `with_class` werk dieselfde. `write_all` stoor bytes in die vulblok en stel vas sodat dit vol is; `flush` stel die oorblywende bytes vas en gee die buffering terug. Kort-lees gaan voort vanaf die gestopte verskuiwing, en `Interrupted` word binne-in weer probeer, sodat die bufferring nie weer ontleen word nie.

Gebruik `DirectBufWriter` vir nie-gebufferde lêers: 'n gevulde skrywer kan by `flush` minder as 'n volledige sektor se lengte vasstel.

### Nul-kopies lêeroordrag

`send_file` aanvaar `AsDriverFile` en `AsDriverSock`, toets dat beide by dieselfde drywer val, en herhaal kern-oortragte totdat die gevrae lengte oor is of die lêereinde bereik word, en gee die werklike getal oorgedrade bytes terug.

`send_file_fallback` is vir oordragte wat slegs `AsyncWriteRent` het: ontleen 64KB blokke van die buffervat, lees en skryf, en gee elke blok terug nadat dit vasgestel is. Elke lees se skryfbaarreik word ingeperk tot die gevrae reik, sodat die drywer nie buite die reik lees nie.

### Vrye operasies

`read` lees die hele lêer, `write` oorskryf die hele lêer, `metadata` lees padmindata, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` en `read_dir` stem ooreen met gelykenamige gidsoperasies, en `list_file_li` gee slegs die name van gewone lêers in die gids terug.

## Prestasie-evalueringsbesonderhede

${ ./bench/detail.md }
