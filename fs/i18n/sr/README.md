# hio_fs

Асинхронски слој система датотека за hio.

Jednim otvaranjem, parom prenosa po pomenu i skupom slobodnih operacija pokriva sve zahteve skladišnog inženjela za disk: čitanje i pisanje po pomenu, tri nivoa trajnosti, rezervisanje prostora, namere za keš, kreiranje direktorijuma, preimenovanje i nabrajanje.

U celom interfejsu ne postoji uslovno kompajliranje prema operativnom sistemu; isti poziv pokreće i memorijsku simulaciju, ali i kqueue, io_uring i IOCP pozadine.

Opcije otvaranja vezuju se za određeni drajver i direktno vraćaju `File`. `File` implementira karakteristike pozajmljivanja po pomenu, tako da opšti pomoćnici ne moraju da navode konkretan tip drajvera.

`DirectBufWriter` slaže isečke proizvoljne dužine u cele sektore i piše u fajlove otvorene na nekeširan način. `FileBufReader` i `FileBufWriter` svaki put pozajmljuju samo jedan blok iz buferskog fonda, a ručica u stanju mirovanja ne zauzima više bufer.

`send_file` pokreće prenos u jezgru samo kada fajl i soket pripadaju istom drajveru; `send_file_fallback` pruža fondovani posredni prenos za pozadine bez sendfile.

Svaki parametar puta ima nezavisni životni vek. Lokalni putovi kratkog životnog veka mogu se direktno predati bilo kojoj operaciji, bez produžavanja pozajmice drajvera.

Подразумевано је укључено `std`, које пружа погодан API за `Path`/`OsString` са узајамном претворањом са `std::io::Error`; када се искључи, гради се као `no_std + alloc`, а путање се прослеђују преко `PathArg`. `ext` укључује проширене метаподатке, закључавање опсега, расејано-скупљајући I/O и операције везе, `watch` укључује `FileWatch`, оба захтевају `std`.

## Evaluacija performansi

${ ./bench.md }

## Ključne karakteristike

- Drajver jeste kontekst: `OpenOpt::new(driver)` zapamti drajver, `open` direktno vraća `File`; `File` istovremeno implementira `AsyncReadAtRent`, `AsyncWriteAtRent` i `AsDriverFile` — čitanje po pomenu ne pomeri kursor, a više čitalaca može deliti istu ručicu.
- Tri nivoa sinhronizacije: `sync_data` ispiruje samo podatke, `sync_barrier` na disk stavlja i metapodatke, `sync_all` prodire do pišućeg keša uređaja (na macOS-u to je `F_FULLFSYNC`).
- Automatsko spajanje sektora: `DirectBufWriter` internim drži jedan sektorski poravnan bufer; kada se ceo sektor ispuni, odmah se stavlja na disk. Pri `flush` poslednji blok se dopunjava prema `FlushMode` — nulom ili čitanjem natrag originalnog sektora radi očuvanja njegovih završnih bajtova. Na vrućoj stazi nema alokacija sa stoga.
- Пулско стриминг читање и писање: `FileBufReader` и `FileBufWriter` позајмљују блокове из [BufPool](https://docs.rs/hio_buf) по потреби, враћају их чиме се исцеде, а неактивни дескриптори не заузимају меморију.
- Zero-copy bez ukrštenih zavisnosti: `send_file` traži samo `SendFileDriver`, `AsDriverFile` i `AsDriverSock`; prvo proverava da li fajl i soket potiču od istog drajvera, pa pozadini prepusti da pokrene `sendfile`, `SPLICE` ili `TransmitFile`. Paket stoga ne zavisi od nijednog mrežnog protokolskog paketa.
- Linearno vlasništvo deskriptora: `close` potroši deskriptor i čeka asinhrono zatvaranje drajvera; dekonstrucija putem `file_drop` sinkhrono oslobađa deskriptor u pozivačkoj niti, bez alociranja i bez zavisnosti od izvršavača.

## Распоред датотека

- `src/error.rs`: гране `Io`, `InvalidSectorSize`, `DriverMismatch` за `FsError`, алијас `Result` и конверзија у `std::io::Error`.
- `src/opt.rs`: lančani građač `OpenOpt` — čitaj/piši, kreiranje, ekskluzivno kreiranje, skraćivanje, dodavanje, direktan zapis, izvan keša i bitovi ovlašćenja.
- `src/file.rs`: otvaranje `File`, prenos po pomenu, puno čitanje i pražnjenje pisanja, sinhronizacija, skraćivanje, rezervisanje, namere, metapodaci i zatvaranje.
- `src/op.rs`: slobodne funkcije za čitanje i pisanje celog fajla i upravljanje direktorijumima; primaju drajver i put.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` и `DEFAULT_MAX_INFLIGHT_COST`, ограничавају бајтове у току по I/O категорији.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` и `FileBufWriter`, заједнички циклус за поновљање након прекида и привремено складиштење.
- `src/ext.rs`: проширене операције у оквиру функције `ext`, укључујући временске печате, inode, закључавање опсега и тврде везе, симboličke везе.
- `src/watch.rs`: `FileWatch` у оквиру функције `watch`, сузавља надзор директоријума на једно назив фајла.
- `src/send_file.rs`: `send_file` i `send_file_fallback`.
- `examples/fs_direct.rs`: kompletan primer nekeširanog pisanja neparnih komada i čitanja natrag radi provere putem fondovanog čitača.

## Коришћење и сучеље

Sledeći kompletan, pokretan primer odgovara `examples/fs_direct.rs`:

```rust
//! Писање фрагмената непарне дужине у небуферизовану датотеку преко секторски поравнаног писача, затим њихово читање назад преко пулског читаоца.
//!
//! Симулациони бекенд чува цео пример у меморији, тако да ниједан стварни дескриптор није потребан за извођење у било којој средини. Сваки фијучер покретан је
//! доњим малим циклусом, без извршавачке crate.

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

/// Величине фрагмената прдатих писачу, ниједан секторски поравнан.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Директоријум у који пример пише.
const DIR: &str = "/demo";

/// Између корака петље опитујати `fut`, покретећи га до завршетка.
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
  // Пре него што бекенд декларира подршку, симулациони бекенд одбија небуферизовано отварање.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Фрагменти било какве дужине, спојени у потоку у потпуне секторе.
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
  // Скратити нулопуњење последњег сектора на логичку дужину.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Прочитати назад у једном пул блоку, добивши тачно те бајтове.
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

### Otvaranje

Svaka metoda `OpenOpt` potroši i vrati građača; `open` pozajmi građača da završi otvaranje. `direct(true)` zahteva da pozadina nativno omogući nekeširani prenos; ako uređaj ne može da ispuní, otvaranje se direktno uspe — a ne tiho vraća na strani keš — pa je grana poslovanja pozivnika uvek dostižna.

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

`raw_opt` издваја основни `hio_trait::OpenOpt`, `driver` издваја везани драјвер.

### Prenos po pomenu i upravljanje skladištenjem

`File::read_at` и `write_at` сваки иницирају један пренос и враћају стваран број бајтова и буфер. `read_exact_at` и `write_all_at` користе унутрашњи циклус: сваки пут се један непобрађен сегмент прослеђује као поглед на исти буфер, без икаквог копирања бајтова. `readv_at` и `writev_at` захтевају од дривера реализацију `FsExtDriver`, прихватају расејано-скупљајуће буфере и позивају се са `&self`; `read_to_end(off, prealloc_max)` чита од наведеног помераја до краја фајла.

`sync_data`, `sync_barrier` i `sync_all` odgovaraju tri nivoa perzistentnosti; `set_len` skraćuje ili produžava, `allocate` rezerviše prostor bez produženja datoteke, `advise` navodi obrazac pristupa, `stat` čita metapodatke, `close` potroši deskriptor i čeka oslobađanje; dekonstrucija putem `file_drop` sinkhrono vrati deskriptor, a nijedna od dve staze ne curi deskriptore.

`File::open` otvara u načinu samo za čitanje; `File::create` piše i skraćuje; `File::from_raw` preuzme ručicu koju pozadina već otvore.

### И/О распоређивање

`IoSched` ограничава бајтове у току преко `IoClass` и `IoOpKind`; захтеви који премашују буџет се прво суспендују, па се пуштају након што завршени I/O врате квоту.

- `new(max_inflight_cost)` и `with_default` креирају распоредивач, `DEFAULT_MAX_INFLIGHT_COST` износи 4 MiB.
- `acquire` враћа `IoPermitFut`; након чекања за `IoPermit` може се покренути операција.
- `read_at`, `write_at`, `readv_at` i `writev_at` у оквиру дозвољених операција извршавају одговарајуће преносе на задатој позицији; сва четири прихватају само `&File<D>`, а читања и писања на различитим помацима преко истог дескриптора могу се обављати истовремено; `readv_at` и `writev_at` такође захтевају `FsExtDriver`.
- `set_share`, `share`, `set_class_cfg` прилагодавају удео и параметре трошка за сваку I/O категорију.

### Проширене операције

Након укључивања `ext`, `hio_fs::ext` пружа `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` и `unsafe fn from_raw`. Закључавање опсега и операције везе захтевају `FsExtDriver`.

Након укључивања `watch`, `FileWatch::open` прихвата дривер, путању и `WatchFilter`, `next` уписује догађаје директоријума у `Vec<DirEvent>` кога пружа позивар, `close` ослобађа надзор.

### Zapis po sektoru

`DirectBufWriter::new` koristi sektor od 4KB; `with_sector` prihvata bilo koju potencu od dva koja nije manja od 4KB, nevažeća vrednost vraća `FsError::InvalidSectorSize`.

`write` prihvata isečke proizvoljne dužine; kada se sektor ispuni, odmah se stavlja na disk. `flush` dopuni poslednji blok, nakon čega se može nastaviti pisanje. `close` dopuni, po potrebi skroti na dužinu zapisanog i zatvori. Pri neuspelom pisanju sektor i dalje postoji internim — sledeći `write` ili `flush` prvo ponovo pokuša; pozivnik ne mora da ponovo podnese.

`flush_mode` izabera način dopune: `FlushMode::ZeroPad` samo nulira, `FlushMode::ReadModifyWrite` prvo čita natrag originalni sektor i sačuva bajtove posle logičkog kraja. `sync_on_flush` nudi da svako stavljanje na disk prođe do pišućeg keša uređaja. `exact_len` čini da dužina fajla bude jednaka logičkoj dužini zapisanog — važi samo kod nuliranja, jer čitaj-izmeni-piši upravo služi da sačuva rep sektora.

### Fondovano strujno čitanje i pisanje

`FileBufReader::new` koristi blokove od 64KB; `with_class` navede `SizeClass`. `fill_buf` izdaje trenutni prozor, `consume` vraća prefiks, `read` i `read_exact` direktno kopiraju u isečke pozivnika. Kada se prozor isprazni, bufer se odmah vrati; `release_idle` vrati i nepun prozor nazad u fond, a pomak fajla se povuče na nepročitane bajtove — sledeće čitanje ih ponovo uzme.

`FileBufWriter::new` i `with_class` koriste se na isti način. `write_all` privremeno drži bajtove u blokove fonda; kada se blok ispuni, odmah se podnese. `flush` podnese preostale bajtove i vrati bufer. Kratko čitanje nastavlja od prekinutog pomena; `Interrupted` se internim ponovo pokrene, a blok bufera se ne ponovo pozajmi.

Za nekeširane fajlove uparite `DirectBufWriter`: fondovani pivač pri `flush` može da podnese dužinu manju od jednog sektora.

### Prenos fajla bez kopiranja

`send_file` prihvata `AsDriverFile` i `AsDriverSock`; nakon provre da pripadaju istom drajveru, u petlji pokreće prenos u jezgru dok tražena dužina ne bude prenesena ili se ne dođe do kraja fajla, vraćajući stvaran broj prenesenih bajtova.

`send_file_fallback` namenjen je prenosima koji imaju samo `AsyncWriteRent`: pozajmi blok od 64KB iz fonda, pročitano se odmah piše, blok se vrati nakon svakog podnošenja. Pokrivni opseg za pisanje svog čitanja sužava se na traženi interval, pa drajver ne čita van intervala.

### Slobodne operacije

`read` čita ceo fajl, `write` prepiše ceo fajl, `metadata` čita metapodatke puta; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` i `read_dir` odgovaraju istim direktorijskim operacijama; `list_file_li` vraća samo imena redovnih fajlova u direktorijumu.

## Detalji evaluacije performansi

${ ./bench/detail.md }
