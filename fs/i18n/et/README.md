# hio_fs

hio asünkroonne failisüsteemikiht.

Ühe avamise, paari positsioneeritud edastuse ja vabade operatsioonide rühma kaudu hõlmab see salvestusmootori kõige diskil olevad vajadused: nihekauguse järgi lugemine ja kirjutamine, kolm püsivuse taset, mahu varumine, puhvrite viited, kataloogi loomine, ümbernimetamine ja loetelu.

Kogu liideses puudub ühtegi operativsüsteemi tingimlikku kompilatsiooni; sama kõne suudab ajendada nii mälusimulatsiooni kui ka kqueue, io_uring ja IOCP taustlauseid.

Avamiste valikud seotakse kindla draiveriga ja tagastavad otse `File`. `File` teostab positsioneeritud rendi omadused, üldised abivahendid ei pea nimekustama konkreetset draivertüüpi.

`DirectBufWriter` koondab suvalise pikkuse väikesed lõigud tervaks sektoriks ja kirjutab need mittepuhverdatult avatud faili. `FileBufReader` ja `FileBufWriter` laenavad puhverpangalt iga kord vaid ühe ploki; kui käsuaja kasutamine peatub, ei hõiva see enam puhvrit.

`send_file` algatab tuumaedastuse ainult siis, kui fail ja sokkel kuuluvad samasse draiverisse; `send_file_fallback` pakub pangutatud vahendit taustlausele, millel sendfile puudub.

Kõikide teeparade omavad sõltumatut eluaega. Lühikese eluajaga kohalik tee saab anda mis tahes operatsioonile, ilma et draiveri laenu tuleks pikendada.

Vaikimisi on `std` lubatud, pakkudes `Path`/`OsString` mugavusliideseid ja `std::io::Error` teisendusi; deaktiveerimisel kompilatakse `no_std + alloc`-iga, asukohad edastatakse `PathArg` kaudu. `ext` lubab laiendatud metaandmed, vahemikulukud, hajutatud/koondatud I/O ja lingioperatsioonid, `watch` lubab `FileWatch`-i; mõlemad vajavad `std`-i.

## Jõudluse hindamine

${ ./bench.md }

## Põhijoomed

- Draiver on kontekst: `OpenOpt::new(driver)` mäletab draiveri, `open` tagastab otse `File`. `File` teostab samal ajal `AsyncReadAtRent`, `AsyncWriteAtRent` ja `AsDriverFile`; nihekauguse järgi lugemine ei liiguta kursorit, mitu lugijat võib jagada sama käsuaja.
- Kolm sünkronisatsiooni taset: `sync_data` puhastab ainult andmed, `sync_barrier` kirjutab diskile ka metandmed, `sync_all` jõuab seadme kirjutamispuhvri taha (macOS-il on see `F_FULLFSYNC`).
- Sektorite automaatne liitmine: `DirectBufWriter` hoiab siseselt ühe sektorijoondatud puhvrit; täie sektori kirjutamisel toimub kohe diskikirjutus, `flush` täiustab viimase bloki vastavalt `FlushMode` – kas nullitäide või algsel sektori lugemine tagasi, et säilitada selle lõpus olevaid baite. Kuumal teel puudub kopaeramus.
- Punditud vooglugemine ja kirjutamine: `FileBufReader` ja `FileBufWriter` laenavad blokke [BufPool](https://docs.rs/hio_buf) vajaduspõhiselt, tühjaks jäänud blokid tagastatakse kohe, vabad käsitlused ei hõivi mälupaika.
- Nullkopia ilma ristuvast sõltuvusest: `send_file` nõuab ainult `SendFileDriver`it, `AsDriverFile`t ja `AsDriverSock`i, kontrollib, et fail ja sokkel pärinevad samast draiverist, ja annab seejärel taustlausele signaali käivitada `sendfile`, `SPLICE` või `TransmitFile`; seetõttu see pakett ei sõltu ühestki võrguprotokollipaketist.
- Käsitule lineaarne omandus: `close` tarbib käsituule ja ootab draiveri asünkroonset sulgemist; lõpetaja vabastab käsituule sünkroonselt kutsuva lõngu kaudu `file_drop`i abil, ilma mälujagamiseta ega täitjast sõltuvuseta.

## Failide paigutus

- `src/error.rs`: `FsError` variandid `Io`, `InvalidSectorSize`, `DriverMismatch`, `Result`-alias ja teisendus `std::io::Error`-tüübiks.
- `src/opt.rs`: `OpenOpt` ahelakujuline ehitaja, hõlmab lugemist-kirjutamist, loomist, eksklusiivset loomist, lõikamist, lisamist, otsekirjutamist, puhverduta režiimi ja õigusebitse.
- `src/file.rs`: `File` avamine, positsioneeritud edastamine, täiustav lugemine ja tühjendav kirjutamine, sünkroniseerimine, lõikamine, varumine, viited, metandmed ja sulgemine.
- `src/op.rs`: kogu faili lugemise ja kirjutamise ning kataloogihalduse vabad funktsioonid, võtavad vastu draiveri ja tee.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` ja `DEFAULT_MAX_INFLIGHT_COST`, piirab lennus olevaid baite I/O klassi järgi.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` ja `FileBufWriter`, jagatud katkestusejärgne katse ja vahemaandumisring.
- `src/ext.rs`: `ext` funktsiooni all olevad laiendusoperatsioonid, sealhulgas ajahingud, inode, vahemikulukud ja kõvalingid, sümboolsed lingid.
- `src/watch.rs`: `watch` funktsiooni all olev `FileWatch`, kitsendab kausta järelvalve ühele failinimele.
- `src/send_file.rs`: `send_file` ja `send_file_fallback`.
- `examples/fs_direct.rs`: täielik näide, mis kirjutab mittepuhverdatult paaritu pikkusega fragmente ja seejärel lugemise tagasi kaudu pangutatud lugijat kontrollimiseks.

## Kasutus ja liides

Järgnev täielik, täidetav näide vastab `examples/fs_direct.rs`:

```rust
//! Kirjutab paaritu pikkusega murdüksusi puhverteta faili sektorikohanenud kirjutaja kaudu, loe seejärel tagasi punditud lugemise kaudu.
//!
//! Simuleeritud tagakont hoiab kogu näidise mälus, nii et seda saab töötada mis tahes keskkonnas, puudutamata reaalseid kirjeldusid. Igal future'il on
//! järgnev väike ring, mis teda ajendab lõpuni, eksekutorit kasutamata.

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

/// Kirjutajale antud murdüksuste suurused, kõik sektoriga kohanemata.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Kaust, kuhu näidis kirjutatakse.
const DIR: &str = "/demo";

/// Küsitluse `fut` sammu vahelt, ajendades seda kuni lõpuni.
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
  // Enne kui tagakont toetust deklareerib, keeldub simuleeritud tagakont puhverta avamisest.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Suvalise pikkusega murdüksused, mis voogustatakse täis sektoriteks.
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
  // Viimase sektori nullitäide lõigatakse tagasi loogilise pikkuse juurde.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Ühe pundibloki kaudu tagasi lugedes saadakse täpselt need baidid.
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

## Liides

### Avamine

Iga `OpenOpt` meetod tarbib ehitaja ja tagastab selle, `open` laenab ehitaja avamise lõpetamiseks. `direct(true)` nõuab taustlausest algupärase mittepuhverdatud edastuse aktiveerimist; kui seade seda ei suuda, avamine ebaõnnestub otse, mitte ei naase tagasi lehekülgpuhvrisse, seega kõnelejate langetusharu on alati saavutatav.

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

`raw_opt` võtab aluse `hio_trait::OpenOpt`, `driver` võtab seotud draiveri.

### Positsioneeritud edastamine ja salvestushaldus

`File::read_at` ja `write_at` algatavad kumbki ühe ülekanne, tagastades tegeliku baite arvu ja puutri. `read_exact_at` ja `write_all_at` tsükliavad siseselt, iga kord edastades vaid töötlemata lõigu sama puufrivaatele, kogu protsessis baidid ei kopeerita. `readv_at` ja `writev_at` nõuavad, et draiver realiseeriks `FsExtDriver`-i, aktsepteerivad hajutatud/koondatud puutreid ja kutsutakse `&self`-iga; `read_to_end(off, prealloc_max)` loeb määratud nihkest faili lõpuni.

`sync_data`, `sync_barrier` ja `sync_all` vastavad kolmele püsivuse tasemele; `set_len` lõikab või laiendab, `allocate` reserveerib ruumi, ilma faili pikendamata, `advise` annab ligipääsurežiimi vihje, `stat` loeb metaandmed, `close` tarbib käsituule ja ootab vabastamist; lõpetaja tagastab käsituule sünkroonselt `file_drop`i kaudu, ükski rada ei leki deskriptoreid.

`File::open` avab ainult lugemisrežiimis, `File::create` kirjutab ja lõikab, `File::from_raw` võtab üle taustlausele juba avatud käsuaja.

### I/O planeerimine

`IoSched` piirab lennus olevaid baite `IoClass`-i ja `IoOpKind`-i järgi, eelarvet ületavad taotlused peatatakse esmalt ning lubatakse pärast lõpetatud I/O kvooti tagastamist.

- `new(max_inflight_cost)` ja `with_default` loovad planeeri, `DEFAULT_MAX_INFLIGHT_COST` on 4 MiB.
- `acquire` tagastab `IoPermitFut`-i, pärast `IoPermit`-i ootamist saab operatsiooni algata.
- `read_at`, `write_at`, `readv_at` ja `writev_at` täidavad litsentsi piires vastavaid fikseeritud asukohaga ülekandeid; kõik neli võtavad vastu ainult `&File<D>` ning erinevate nihetega lugemised ja kirjutamised sama käepideme korral võivad toimuda paralleelselt; `readv_at` ja `writev_at` eeldavad lisaks `FsExtDriver`-it.
- `set_share`, `share`, `set_class_cfg` kohandavad iga I/O klassi osakaalu ja kuluparameetreid.

### Laiendusoperatsioonid

`ext` lubamisel pakub `hio_fs::ext` funktsioone `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` ja `unsafe fn from_raw`. Vahemikulukud ja lingioperatsioonid nõuavad `FsExtDriver`-i.

`watch` lubamisel aktsepteerib `FileWatch::open` draiveri, asukoha ja `WatchFilter`-i, `next` kirjutab kausta sündmused kutsuja poolt pakutavasse `Vec<DirEvent>`-isse, `close` vabastab järelvalve.

### Sektorikirjutamine

`DirectBufWriter::new` kasutab 4KB sektorit, `with_sector` aktsepteerib mis tahes 2 aste, mis on vähemalt 4KB; ebaseaduslik väärtus tagastab `FsError::InvalidSectorSize`.

`write` aktsepteerib suvalise pikkuse lõigu, täie sektori kirjutamisel toimub kohe diskikirjutus; `flush` täiustab viimase bloki, pärast seda saab kirjutamist jätkata; `close` täiustab, vajadusel lõikab kirjutatud pikkuseni ja sulgeb. Kirjutuse ebaõnnestumisel jääb sektor siseselt ajutiselt hoiule, järgmine `write` või `flush` üritab esmalt uuesti, kõneleja ei pea andmeid uuesti esitama.

`flush_mode` valib täiustamise viisi: `FlushMode::ZeroPad` teeb ainult nullitäite, `FlushMode::ReadModifyWrite` loeb esmalt algse sektori tagasi, säilitades loogilise lõpupunktijärgsed salvestatud baite. `sync_on_flush` muudab iga diskikirjutuse seadme kirjutamispuhvri taha jõudmiseks. `exact_len` paneb faili pikkuse võrdseks loogilise kirjutatud pikkusega, toimib ainult nullitäite režiimis – lugemine-muudatus-kirjutamine ongi mõeldud sektori lõpukaare säilitamiseks.

### Pangutatud voolulugemine ja kirjutamine

`FileBufReader::new` kasutab 64KB blokeid, `with_class` määratleb `SizeClass`. `fill_buf` laenab praeguse akna, `consume` tagastab eesliidu, `read` ja `read_exact` kopeerivad otse kõneleja lõigu. Akna tühistamisel tagastatakse puhver kohe; `release_idle` tagastab ka lugemata akna puhverpangale, nihutab faili nihekauguse lugemata baitideni, järgmine lugemine toob need uuesti.

`FileBufWriter::new` ja `with_class` kasutatakse samamoodi. `write_all` ajutab baite pangabloki, täie kirjutamisel esitatakse; `flush` esitab jäänud baite ja tagastab puhvri. Lühike lugemine jätkab peatunud nihekaugusest, `Interrupted` proovitakse siseselt uuesti, puhverploki ei laenata seetõttu uuesti.

Mittepuhverdatud failide puhul kasutage `DirectBufWriter`it: pangutatud kirjutaja võib `flush` ajal esitada vaid alla ühe sektori pikkuse.

### Nullkopia failiedastus

`send_file` aktsepteerib `AsDriverFile`t ja `AsDriverSock`i, kontrollib, et mõlemad kuuluvad samasse draiverisse, ja käivitab tuumaedastuse loopi, kuni nõutud pikkus on jõudnud või on saavutatud faili lõpp, tagastades tegeliku edastatud baite arvu.

`send_file_fallback` on suunatud edastustele, millel on ainult `AsyncWriteRent`: laenab 64KB ploki puhverpangalt, loetut kirjutatakse kohe, ploki tagastatakse iga esitamise järel. Iga lugemise kirjutatav ulatus kitsendatakse taotlusvahemikule, draiver ei loe vahemiku välist.

### Vabad operatsioonid

`read` loeb kogu faili, `write` asendab kogu faili, `metadata` loeb tee metandmed, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` ja `read_dir` vastavad samanimelised kataloogide operatsioonid, `list_file_li` tagastab ainult kataloogi all asuvate tavaliste failide nimed.

## Jõudluse hindamise üksikasjad

${ ./bench/detail.md }
