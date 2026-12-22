# hio_fs

hio asinhā file sistēmas kārta.

Ar vienu atvēršanu, lokālo pārsūtīšanas pāri un brīvo operāciju kopu tas apsedz visa diska datu glabātāja pilnībā: lasīšana/rakstīšana pēc nobīdes, trīs līmeņu pastāvīgums, telpas rezervēšana, kešas norādījumi, direktoriju izveide, pārsaukšana un saraksta ģenerēšana.

Visā interfeisā nav neviena operētājsistēmas apstākļa kompilācijas — tieši tā paši izsaukumi spēj virzīt gan atmiņas simulāciju, gan kqueue, io_uring un IOCP aizmuguris.

Atvēršanas opcijas ir saistītas ar konkrētu vadītāju un tieši atgriež `File`. `File` īsteno lokālā pārsūtīšanas rakstzīmi, tātad vispārīgie palīgi nav jānosauc ar konkrētu vadītāja tipu.

`DirectBufWriter` savieno patvaļīga garuma fragmentus pilnos sektoros, rakstot tos failā, kas atvērts bez buferizācijas. `FileBufReader` un `FileBufWriter` katru reizi paņem tikai vienu bloku no buferu pakopas, un, kamēr rokas tiek turētas, bloks vairs nerodas buferī.

`send_file` sākinā kodola pārsūtīšanu tikai tad, ja fails un ligas ir pie konkrēta vadītāja, un `send_file_fallback` sniedz buferu pakopas pārlīdumu tām aizmugurim, kas nav sendfile.

Visi ceļa parametri ir neatkarīgi no savas dzīves. Īslaicīga vietēja ceļa var tieši nodot jebkurai operācijai, nav jāpagarina vadītāja aizņēmums.

Iespausto pēc noklusējuma `std`, kas sniedz ērtu saskari `Path`/`OsString` un savstarpēju pārveidošanu ar `std::io::Error`; izslēdzot to, kompilē ar `no_std + alloc`, un ceļi tiek pārsūtīti caur `PathArg`. `ext` iespēlo paplašinātus metadatus, diapazona bloķēšanu, izklietā un savāktā I/O un saišu darbības, `watch` iespēlo `FileWatch`; abas prasa `std`.

## Veiktspējas novērtējums

${ ./bench.md }

## Galvenās īpašības

- Vadītājs ir konteksts: `OpenOpt::new(driver)` atceras vadītāju, `open` tieši atgriež `File`; `File` vienlaikus īsteno `AsyncReadAtRent`, `AsyncWriteAtRent` un `AsDriverFile`, lasīšana pēc nobīdes nepārvirza kursoru, un vairāki lasītāji var lietot to pašu rokas.
- Trīs līmeņu sinhronizācija: `sync_data` atspiež tikai datus, `sync_barrier` kopā ar metadatiem ieraksta uz ierīces, `sync_all` sasniedz ierīces rakstāmo kešu pusi (macOS — tas ir `F_FULLFSYNC`).
- Sektora automātiskā sapulcināšana: `DirectBufWriter` iekšā notur sektora izlīdzinātu buferi, pilns sektors nekavējoties tiek ierakstīts, un `flush` piepilda pēdējo bloku atbilstoši `FlushMode` — nulles aizpilde vai sektora nolasīšana, lai saglabātu tā pēdējās bajtes. Karsto ceļā nav nekādas krājvieta piešķiršanas.
- Pulkotā strūpveida lasīšana un rakstīšana: `FileBufReader` un `FileBufWriter` no [BufPool](https://docs.rs/hio_buf) pēc pieprasījuma aizlieg blokus, iztukšojot – nekavējoties atdod; neizmantoti rokturi neaizņem atmiņu.
- Nekoda kopīgo atkarību nulles kopija: `send_file` ierobežo tikai `SendFileDriver`, `AsDriverFile` un `AsDriverSock`, vispirms pārbauda, ka fails un ligas ir no viena vadītāja, un tad nodod aizmugurim, lai tas saktītu `sendfile`, `SPLICE` vai `TransmitFile`; tāpēc šī pakotne nav atkarīga no neviena tīkla protokola pakotnes.
- Lineāra roktavas tiesība: `close` patērē roktavu un gaida vadītāja asinhrono slēgšanu; destruktors caur `file_drop` sinhroni atbrīvo roktavu izsaucešajā pavedienā, bez piešķiršanas un neatkarīgs no izpildītāja.

## Datņu izkārtojums

- `src/error.rs`: `FsError` šakas `Io`, `InvalidSectorSize`, `DriverMismatch`, `Result` pseudoniems un pārvēršana uz `std::io::Error`.
- `src/opt.rs`: `OpenOpt` virknes būvejs, kas aptver lasīšanu/rakstīšanu, izveidi, ekskluzīvu izveidi, saīsināšanu, pievienošanu, tiešu rakstīšanu, bezkešu un tiesību bitus.
- `src/file.rs`: `File` atvēršana, lokālā pārsūtīšana, pārpilnīga lasīšana un iztukšota rakstīšana, sinhronizācija, saīsināšana, rezervēšana, norādījumi, metadati un aizvērt.
- `src/op.rs`: Vēla faila lasīšana/rakstīšana un direktoriju pārvaldīšanas brīvās funkcijas, kas saņem vadītāju un ceļu.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` un `DEFAULT_MAX_INFLIGHT_COST` — ierobežo in-flight baitus pēc I/O kategorijas.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` un `FileBufWriter`, kopīgs pārtraukumu atkārtošanas un starptukojuma cikls.
- `src/ext.rs`: paplašinātās darbības `ext` funkcijā, ieskaitot laika zīmogus, inode, diapazona bloķēšanu, cietās saites un simboliskās saites.
- `src/watch.rs`: `FileWatch` `watch` funkcijā, kas ierobežo kataloga uzraudzību līdz vienam faila nosaukumam.
- `src/send_file.rs`: `send_file` un `send_file_fallback`.
- `examples/fs_direct.rs`: Pilna demonstrācija, kas raksta nepāra fragmentus bez buferizācijas un pēc tam ar buferu pakopas lasītāju to atpakaļlasa.

## Lietošana un saskarne

Šis pilnībā izpildāms piemērs atbilst `examples/fs_direct.rs`:

```rust
//! Ar sektoru izlīdzinātu rakstītāju nepāra garuma fragmentus ieraksta nebujfēles datnē, tad izlasa atpakaļ ar pulkotu lasītāju.
//!
//! Simulētā aizmugurējā daļa visu piemēru glabā atmiņā, tāpēc bez reālu deskriptoru pieskāriena darbojas jebkurā vidē. Katru future
//! virza zemāk redzamais mazais cikls – izpildītāja crate nav nepieciešams.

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

/// Fragmentu izmēri, kas nodoti rakstītājam – nevienam nav sektoru izlīdzināts.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Katalogs, kurā piemērs raksta.
const DIR: &str = "/demo";

/// Starp cikla soļiem noprasa `fut`, virzot to līdz pārlikumam.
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
  // Pirms aizmugurējās daļas atbalsta deklarēšanas simulētā aizmugurējā daļa noraida nebujfēles atvēršanu.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Jebkura garuma fragmenti, strūpveidā savienoti pilnos sektoros.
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
  // Pēdējā sektora nulļu aizpildi apgriež līdz loģiskajam garumam.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Vienreiz izlasīts ar vienu pulka bloku – tieši šie baits.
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

## Interfeiss

### Atvēršana

Katra `OpenOpt` metode patērē un atgriež būveju, `open` aizņem būveju un pabeidz atvēršanu. `direct(true)` prasa, lai aizmuguris atbalstu tiešo pārsūtīšanu; ja ierīce nespēj to apmierināt, atvēršana tieši neizdodas, nevis klusi atgriežas lapu kešā, tāpēc izsauktāja degradācijas zars vienmēr ir sasniedzams.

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

`raw_opt` izņem pamata `hio_trait::OpenOpt`, `driver` izņem saistīto vadītāju.

### Lokālā pārsūtīšana un krātuves pārvaldība

`File::read_at` un `write_at` katrs uzsāk vienu pārsūtīšanu un atgriež faktiskā baitu skaitu kopā ar buferi. `read_exact_at` un `write_all_at` strādā iekšējā ciklā, katru reizi tam pašam bufera skatam nododot tikai vēl apstrādājamo sekciju, visa procesa laikā nekopējot baitus. `readv_at` un `writev_at` prasa, lai vadītājs īstenotu `FsExtDriver`, pieņem izklietās/savāktās buferes un tiek izsaukti ar `&self`; `read_to_end(off, prealloc_max)` lasa no norādītā nobīdes līdz faila beigām.

`sync_data`, `sync_barrier` un `sync_all` atbilst trim pastāvīguma līmeņiem; `set_len` saīsina vai paplašina, `allocate` rezervē vietu, nepagarinot failu, `advise` norāda piekļuves režīmu, `stat` izlasa metadatus, `close` patērē roktavu un gaida atbrīvošanu; destruktors caur `file_drop` sinhroni atgriež roktavu, un neviens no abiem ceļiem neizraisa deskriptoru noplūdi.

`File::open` atver tikai lasīšanai, `File::create` raksta un saīsina, `File::from_raw` pārņem jau atvērto rokas no aizmugurim.

### I/O harmonizēšana

`IoSched` ierobežo in-flight baitus pēc `IoClass` un `IoOpKind`; pieprasījumi, kas pārsniedz budžetu, vispirms tiek apturēti, līdz pabeigtais I/O atdod savu piešķirto daļu, pēc kā tie tiek atlaisti.

- `new(max_inflight_cost)` un `with_default` izveido harmonizētāju; `DEFAULT_MAX_INFLIGHT_COST` ir 4 MiB.
- `acquire` atgriež `IoPermitFut`; saņemot `IoPermit`, var uzsākt darbību.
- `read_at`, `write_at`, `readv_at` un `writev_at` atļauto robežās veic attiecīgo fiksēta punkta pārraides darbības; visi četri pieņem tikai `&File<D>`, un dažādu nobīžu lasīšanas un rakstīšanas darbības ar vienu un to pašu descriptoru var notikt paralēli; `readv_at` un `writev_at` papildus prasa `FsExtDriver`.
- `set_share`, `share`, `set_class_cfg` pielāgo katra I/O kategorijas daļu un izmaksas parametrus.

### Paplašinātās darbības

Iespējojot `ext`, `hio_fs::ext` sniedz `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` un `unsafe fn from_raw`. Diapazona bloķēšana un saišu darbības prasa `FsExtDriver`.

Iespējojot `watch`, `FileWatch::open` pieņem vadītāju, ceļu un `WatchFilter`; `next` raksta kataloga notikumus izsaucejam sniegtajā `Vec<DirEvent>`; `close` atbrīvo uzraudzību.

### Sektora rakstīšana

`DirectBufWriter::new` lieto 4 KB sektoru, `with_sector` pieņem jebkādu 2 pakāpi, kas nav mazāka par 4 KB, nelegāla vērtība atgriež `FsError::InvalidSectorSize`.

`write` pieņem patvaļīga garuma fragmentus, pilns sektors nekavējoties tiek ierakstīts; `flush` piepilda pēdējo bloku, un pēc tam var turpināt rakstīt; `close` piepilda, ja nepieciešams, saīsina līdz rakstītajam garumam un aizver. Rakstīšanas kļūmā šis sektors joprojām tiek noturēts iekšā, nākamā `write` vai `flush` vispirms mēģinās vēlreiz — izsauktājam nav jāiesniedz atkārtoti.

`flush_mode` izvēlē pārpilnības metodi: `FlushMode::ZeroPad` tikai nulles aizpilde, `FlushMode::ReadModifyWrite` vispiras nolasītu sākotnējo sektoru, saglabājot tajā esošās bajtes pēc loģiskā galapunkta. `sync_on_flush` liek katram ierakstam sasniedz ierīces rakstāmo kešu. `exact_len` liek faila garumam būt vienādam ar loģisko rakstīšanas garumu, kas darbojas tikai nulles aizpildes režīmā — nolasīt-pārbaudīt-rakstīt ir paredzēts tieši, lai saglabātu sektora pēdējās bajtes.

### Buferizēta straumes lasīšana/rakstīšana

`FileBufReader::new` lieto 64 KB blokus, `with_class` nosaka `SizeClass`. `fill_buf` atgriež pašreizējo logu, `consume` atdod prefixu, `read` un `read_exact` tieši kopē izsauktāja fragmentā. Tukšs logs nekavējoties atdod buferi; `release_idle` atdod arī logu, kas nav izlasīts, un atgriež faila nobīdi pie neliestajām bajtēm — nākamā lasīšana tos atkal uzņems.

`FileBufWriter::new` un `with_class` lieto tāpat. `write_all` pagatavojam bajtes buferu blokos, pilns bloks nekavējoties tiek nosūtīts; `flush` nosūta atlikušās bajtes un atdod buferi. īsa lasīšana turpinās no apstāties nobīdes, `Interrupted` iekšā atkārto, un buferu bloki netiek atkal paņemti.

Faili bez buferizācijas izmantojiet `DirectBufWriter`: buferu rakstītājs `flush` var nosūtīt garumu, kas ir mazāks par vienu sektoru.

### Nulkopiju failu pārsūtīšana

`send_file` pieņem `AsDriverFile` un `AsDriverSock`, pēc pārliecināšanās, ka abi ir no viena vadītāja, cikliski sāk kodola pārsūtīšanu, līdz pieprasītais garums tiek sasniegts vai tiek saskarta faila gals, atgriežot reāli pārsūtīto bajtu skaitu.

`send_file_fallback` ir paredzēts pārsūtīšanai, kur ir tikai `AsyncWriteRent`: 64 KB bloki tiek paņemti no buferu pakopas, lasīts tieši tiek rakstīts, un bloks tiek atdots pēc katras nosūtīšanas. Katra lasīšanas rakstamā diapazona tiek sašaurināta līdz pieprasītajam intervālam — vadītājs nolasīs ārpus intervāla.

### Brīvas operācijas

`read` lasa visu failu, `write` pārslāp visu failu, `metadata` lasa ceļa metadatus, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` un `read_dir` atbilstoši nosaukumiem attiecas uz direktoriju operācijām, `list_file_li` atgriež tikai direktorijā esošo parasto failu nosaukumus.

## Veiktspējas novērtējuma detaļas

${ ./bench/detail.md }
