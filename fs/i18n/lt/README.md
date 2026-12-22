# hio_fs

hio asynchroninis failų sistemos sluoksnis.

Vienas atidarymas, pora poslinkinių perdavimų ir laisvųjų operacijų rinkinys apima visus saugyklos variklio disko reikalavimus: skaitymas ir rašymas pagal poslinkį, trys tvarinimo lygiai, erdvės rezervavimas, kešų nurodymai, katalogų kūrimas, pavadinti ir sąrašavimas.

Visoje sąsajoje nėra jokio operacinės sistemos sąlyginio kompiliavimo – tie patys kvietimai gali valdyti tiek atminties simuliaciją, tiek kqueue, io_uring ir IOCP galinius taškus.

Atidarymo parinktys siejamos su konkrečiu valdytuvu ir tiesiogiai grąžina `File`. `File` įgyvendina poslinkinio nuomos savybę, todėl bendrieji pagalbininkai nenumato konkrečio valdytuvo tipo.

`DirectBufWriter` sujungia bet kokio ilgio mažus fragmentus į pilnus sektorius, užrašydama į failą, atidarytą bebuferiu režimu. `FileBufReader` ir `FileBufWriter` kiekvieną kartą iš buferių rezervuaro paima tik vieną bloką; kai rankenėlė nenaudojama, ji nebe užima buferio.

`send_file` branduolinį perdavimą inicijuoja tik tada, kai failas ir skaitiklis priklauso tam pačiam valdytuvui; `send_file_fallback` galiniams taškams be sendfile funkcijos teikia rezervuaro tarpinį kanalą.

Kiekvienas kelio parametro gyvumo ciklas yra nepriklausomas. Trumpo gyvumo vietiniai keliai gali būti perduodami bet kuriai operacijai, nepratęsinant valdytuvo paskolinimo.

Pagal nutylėjimą įjungta `std`, suteikiama paprasta `Path`/`OsString` sąsaja ir abipusė konversija su `std::io::Error`; išjungus, statoma su `no_std + alloc`, keliai perduodami per `PathArg`. `ext` įjungia išplėstas metaduomenis, diapazono raktus, skaidymo ir surinkimo I/O bei ryšių operacijas, `watch` įjungia `FileWatch`, abiem reikalinga `std`.

## Našumo vertinimas

${ ./bench.md }

## Pagrindinės savybės

- Valdytuvas kaip kontekstas: `OpenOpt::new(driver)` prisimena valdytuvą, `open` tiesiogiai grąžina `File`; `File` kartu įgyvendina `AsyncReadAtRent`, `AsyncWriteAtRent` ir `AsDriverFile`, poslinkinis skaitymas nemaudina žymeklio, keli skaitytojai gali dalintis ta pačia rankenėle.
- Trys sinchronizavimo lygiai: `sync_data` išmeta tik duomenis, `sync_barrier` į diską įrašo ir metaduomenis, `sync_all` eina iki įrenginio rašymo kešo (macOS – `F_FULLFSYNC`).
- Automatinis sektorių sujungimas: `DirectBufWriter` viduje laiko sektoriuje išlygintą buferį, užpildžius pilną sektorių duomenys iš karto patenka ant disko, `flush` pagal `FlushMode` papildžia paskutįjį bloką – nulinuoja arba perskaitydamas originalų sektorių išsaugo jo galinius bajtus. Karštame takelyje nėra krūvos priskyrimų.
- Blokų grupės srautinė skaitymo ir rašymo: `FileBufReader` ir `FileBufWriter` pagal poreikį skolinasi blokelius iš [BufPool](https://docs.rs/hio_buf), ištuštinus – grąžina, neveikiančios rankenos neužima atminties.
- Nulinis kopijavimas be kryžminių priklausomybių: `send_file` riboja `SendFileDriver`, `AsDriverFile` ir `AsDriverSock`, pirmiausia patikrina, ar failas ir skaitiklis iš to paties valdytuvo, tada perduoda galiniam taškui inicijuoti `sendfile`, `SPLICE` ar `TransmitFile`; todėl šis paketas nepriklauso nuo jokių tinklo protokolo paketų.
- Lineari valdymo nuosavybė: `close` suvartoja valdymą ir laukia, kol draiveris jį asinchroniškai uždaro; dekonstrukcija per `file_drop` sinchroniškai paleidžia valdymą išskambintojo gijoje, be priskyrimų, ir nepriklauso nuo vykdiklio.

## Failų išdėstymas

- `src/error.rs`: `FsError` `Io`, `InvalidSectorSize`, `DriverMismatch` šakos, `Result` alias ir konversija į `std::io::Error`.
- `src/opt.rs`: `OpenOpt` grandininis statytojas, apimantis skaitymą/rašymą, kūrimą, ekskluzyvų kūrimą, apkarpymą, pridėjimą, tiesioginį rašymą, be kešo ir prieigos bitus.
- `src/file.rs`: `File` atidarymas, poslinkiniai perdavimai, pilno skaitymo ir tuščio rašymo, sinchronizavimas, apkarpymas, rezervavimas, nurodymai, metaduomenys ir uždarymas.
- `src/op.rs`: Viso failo skaitymo/rašymo ir katalogų valdymo laisvieji funkcijos, priimančios valdytovą ir kelią.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` ir `DEFAULT_MAX_INFLIGHT_COST`, riboja perkeliamus bajtus pagal I/O kategorijas.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` ir `FileBufWriter`, bendri nutraukimo pakartojimo ir tarpinio saugojimo ciklai.
- `src/ext.rs`: išplėstinės operacijos esant `ext` savybei, įskaitant laiko žymėjimus, `inode`, diapazono raktus, kietus ir simbolinius ryšius.
- `src/watch.rs`: `FileWatch` esant `watch` savybei, darželio stebėjimas apribotas vienu failo pavadinimu.
- `src/send_file.rs`: `send_file` ir `send_file_fallback`.
- `examples/fs_direct.rs`: Pilnas demonstracinis pavyzdys – bebuferis nešlytinių fragmentų rašymas ir vėlesnis perskaitymas rezervuaro skaitytuvu patikrinimui.

## Naudojimas ir sąsaja

Žemiau – pilnas, paleidžiamas pavyzdys, atitinkantis `examples/fs_direct.rs`:

```rust
//! Sektorius išdėstytą rašyklį naudojama nelyginio ilgio fragmentams įrašyti į nebuferizuotą failą, po to blokų grupės skaityklė juos atgauna.
//!
//! Simuliacinis backendas visą pavyzdį saugo atmintyje, todėl jį galima paleisti bet kokioje aplinkoje, nesielgiant su tikrais aprašytuvais. Kiekvieną future
//! valdo žemiau esantis nedidelis ciklas, atlikėjo crate nereikia.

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

/// Rašyklui perduodami fragmentų dydžiai, visi nesutampa su sektorių riba.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Katalogas, į kurį rašomas pavyzdys.
const DIR: &str = "/demo";

/// Tarp ciklo žingsnių užklausiamas `fut`, varomas iki baigimo.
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
  // Kol backendas nepaskelbia palaikymo, simuliacinis backendas atmeta nebuferizuotą atidarymą.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Bet kokio ilgio fragmentai sraute sujungiami į pilnus sektorius.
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
  // Paskutinio sektoriaus nuliniu užpildymas apkirpamas iki loginio ilgio.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Vieni per vieno blokų grupės bloką perskaityta – gaunami būtent tie baitai.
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

## Sąsaja

### Atidarymas

Kiekvienas `OpenOpt` metodas suvartoja ir grąžina statytoją, `open` paskolina statytoją atidarymui. `direct(true)` reikalauja, kad galinis taškas natūraliai įjungtų bebuferį perdavimą; jei įrenginis negali patenkinti, atidarymas tiesiogiai failiuoja, o ne tyliu būdu grįžta prie puslapio kešo, todėl šaukiamosios pusės degradacijos šaka visada pasiekiama.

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

`raw_opt` išgauna pagrindinį `hio_trait::OpenOpt`, `driver` – prisegamą variklį.

### Poslinkiniai perdavimai ir saugyklos valdymas

`File::read_at` ir `write_at` – kiekvienas inicijuoja vieną perdavimą ir grąžina faktinį perduotų baitų skaičių bei buferį. `read_exact_at` ir `write_all_at` vidinėje cikle kiekvieną kartą tik neprobandomą dalį perduoda to paties buferio vaizdavimui, per visą procesą nekopijuodami baitų. `readv_at` ir `writev_at` reikalauja, kad variklis įgyvendintų `FsExtDriver`, priima skaidymo ir surinkimo buferius ir kviečiami per `&self`; `read_to_end(off, prealloc_max)` skaito nuo nurodyto poslinkio iki failo pabaigos.

`sync_data`, `sync_barrier`, `sync_all` atitinka tris išlaikymo lygius; `set_len` nutraukia arba praplečia, `allocate` rezervuoja erdvę, nepratęsdama failo, `advise` nurodo prieigos modelį, `stat` perskaito metaduomenis, `close` suvartoja valdymą ir laukia, kol bus paleistas; dekonstrukcija per `file_drop` sinchroniškai jį grąžina – nei viena kryptis aprašiklio nepraleidžia.

`File::open` atidaro tik skaitymui, `File::create` rašo ir apkarpom, `File::from_raw` perima jau atidarytą galinio taško rankenėlę.

### I/O planavimas

`IoSched` riboja perkeliamus bajtus pagal `IoClass` ir `IoOpKind`, prašymai, viršijantys biudžetą, pirmiausia sustabdomi, o leidžiami tik tada, kai užbaigti I/O grąžina kvotą.

- `new(max_inflight_cost)` ir `with_default` sukuria planuotoją, `DEFAULT_MAX_INFLIGHT_COST` yra 4 MiB.
- `acquire` grąžina `IoPermitFut`, gavus `IoPermit` galima inicijuoti operaciją.
- `read_at`, `write_at`, `readv_at` ir `writev_at` leidimo ribose atlieka atitinkamus fiksuoto posūkio perdavimus; visi keturi priima tik `&File<D>`, o skirtingų posūkių skaitymai ir rašymai naudojant tą patį rankeną gali vykti lygiagrečiai; `readv_at` ir `writev_at` taip pat reikalauja `FsExtDriver`.
- `set_share`, `share`, `set_class_cfg` keičia kiekvienos I/O kategorijos dalis ir kaštų parametrus.

### Išplėstinės operacijos

Įjungus `ext`, `hio_fs::ext` siūlo `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` ir `unsafe fn from_raw`. Diapazono raktai ir ryšių operacijos reikalauja `FsExtDriver`.

Įjungus `watch`, `FileWatch::open` priima variklį, kelią ir `WatchFilter`, `next` rašo darželio įvykius į kvietimo pusingo pateiktą `Vec<DirEvent>`, `close` atleidžia stebėjimą.

### Sektorio rašymas

`DirectBufWriter::new` naudoja 4 KB sektorių, `with_sector` priima bet kurį 2 laipsnį, ne mažesnę nei 4 KB, nevalidaus reikšmė grąžina `FsError::InvalidSectorSize`.

`write` priima bet kokio ilgio fragmentą, užpildžius pilną sektorių iš karto patenka ant disko; `flush` papildžia paskutįjį bloką, po to vis dar galima rašyti; `close` papildžia, pagal poreikį apkarpom iki įrašyto ilgio ir uždaro. Rašymo nesekmės atveju sektorius išlieka vidiniame buveryje, kitas `write` ar `flush` pirmiausia bandys iš naujo – šaukiamajam nereikia iš naujo pateikti.

`flush_mode` parenka papildymo būdą: `FlushMode::ZeroPad` tik nulinuoja, `FlushMode::ReadModifyWrite` pirmiausia perskaityti originalų sektorių, išsaugo išsaugotus bajtus už loginės pabaigos. `sync_on_flush` leidžia kiekvienam išmetimui eiti iki įrenginio rašymo kešo. `exact_len` leidžia failo ilgio lyginti su loginiu įrašymo ilgiu, veikia tik nulinuojant – skaitymas-pataisymas-rašymas ir skirtas sektoriaus galui išsaugoti.

### Rezervuaro srauto skaitymas ir rašymas

`FileBufReader::new` naudoja 64 KB blokus, `with_class` nurodo `SizeClass`. `fill_buf` paskolina dabartinį langą, `consume` grąžina priešpriešą, `read` ir `read_exact` tiesiogiai kopijuoja į šaukiančiojo fragmentą. Tuščiam langui iš karto grąžomas buferis; `release_idle` grąžina ir neperskaitytą langą rezervuariui, o failo poslinkį atgaugina iki neskaitomų bajtų – kitas skaitymas juos gaus iš naujo.

`FileBufWriter::new` ir `with_class` naudojami taip pat. `write_all` laikinai saugo bajtus rezervuaro bloke, užpildžius perduodama; `flush` perduoda likusius bajtus ir grąžina buferį. Trumpas skaitymas tęsiami nuo sustojusio poslinkio, `Interrupted` viduje kartojamas – rezervuaro blokas nekartoja paskolinimo.

Bebuferiui failui naudokite `DirectBufWriter`: rezervuaro rašytojas `flush` metu gali perduoti tik trumpesnę nei vieno sektoriaus ilgį.

### Nulinio kopijavimo failų perdavimas

`send_file` priima `AsDriverFile` ir `AsDriverSock`, patikrinus, ar abu priklauso tam pačiam valdytuvui, cikluoja branduolinius perdavimus, kol prašytas ilgis perduotas arba pasiekta failo pabaiga, grąžina faktinį perduotą bajtų skaičių.

`send_file_fallback` skirtas tik `AsyncWriteRent` perdavimams: 64 KB blokus paima iš rezervuaro, perskaito ir iš karto rašo, blokas grąžinamas po kiekvieno perdavimo. Kiekvieno skaitymo rašomas diapazonas susiaurėjamas iki prašomo intervalo, valdytuvas neskaitys už intervalo ribų.

### Laisvosios operacijos

`read` perskaityti visą failą, `write` perrašo visą failą, `metadata` perskaityti kelio metaduomenis, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` ir `read_dir` atitinka to paties pavadinimo katalogo operacijas, `list_file_li` grąžina tik įprastų failų pavadinimus kataloge.

## Našumo vertinimo detalės

${ ./bench/detail.md }
