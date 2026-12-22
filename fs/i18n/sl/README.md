# hio_fs

Asinhrona datotečna plast knjižnice hio.

Z enim odpiranjem, para prenosa na določeni poziciji in nizom prostih operacij pokriva vse zahteve shranjevalnega stroja za disk: branje in pisanje po odmiku, tri stopnje trajnosti, rezerviranje prostora, namig za medpomnilo, ustvarjanje imenika, preimenovanje in izpis.

Celotna vmesna plošča ne vsebuje pogojev za kompilacijo glede na operacijski sistem; isti klic lahko poganja tako simulacijo v pomnilniku kot tudi zadnje plati kqueue, io_uring in IOCP.

Možnosti odpiranja so vezane na določeno gonilo in neposredno vrnejo `File`. `File` implementira lastnosti za najem na določeni poziciji, zato splošni pomočniki ne morajo navesti specifične vrste gonila.

`DirectBufWriter` sestavi polne sektorje iz poljubno dolgih kosov in jih zapiše v datoteko, odprto na nepuščeni način. `FileBufReader` in `FileBufWriter` na vsak korak iz puštrine bazena izposojita le en blok; ko ročaj preneha biti v uporabi, puštrine ne zadrži več.

`send_file` zahteva jedrski prenos le, ko datoteka in ohišje spadata pod isto gonilo; `send_file_fallback` zagotavlja bazensko posredovanje za zadnje plati brez podprtosti za sendfile.

Vsak parameter poti ima svojo neodvisno življenjsko dobo. Lokalno pot s kratko življenjsko dobo lahko neposredno posredujemo kateri koli operaciji, brez podaljševanja rabe gonila.

Privzeto je omogočen `std`, ki zagotavlja priročne vmesnike `Path`/`OsString` in medsebojno pretvorbo s `std::io::Error`; po izklopitvi se gradi s `no_std + alloc`, pot pa se preda prek `PathArg`. `ext` omogoči razširjene metapodatke, območne zaklenitve, scatter-gather I/O in operacije povezav, `watch` omogoči `FileWatch`, oba pa zahtevata `std`.

## Ocenjevanje zmogljivosti

${ ./bench.md }

## Osnovne lastnosti

- Gonilo je kontekst: `OpenOpt::new(driver)` si zapomni gonilo, `open` pa neposredno vrne `File`; `File` hkrati implementira `AsyncReadAtRent`, `AsyncWriteAtRent` in `AsDriverFile` — branje po odmiku ne premakne kazalca, zato lahko isti ročaj delijo več bralcev.
- Tri stopnje trajnosti: `sync_data` osveži le podatke, `sync_barrier` na disk prenese tudi metapodatke, `sync_all` pa prenese vse do pisarnega medpomnila naprave (na macOS to pomeni `F_FULLFSYNC`).
- Samodejno sestavljanje sektorjev: `DirectBufWriter` notranje drži puštrino, poravnanost s sektorjem; polni sektor se takoj prenese na disk, ob `flush` pa se zadnji kos dopolni po `FlushMode` — bodisi polnjenje z ničlami, bodisi ponovno lesenje prvotnega sektorja s shranjenimi končnimi baji. Na vroči poti ni alokacij na kupu.
- Pretok branja in pisanja s poolingom: `FileBufReader` in `FileBufWriter` po potrebi izposojata bloke iz [BufPool](https://docs.rs/hio_buf); izpraznjene se takoj vrnejo, neaktivne ročice pa ne zasedajo pomnilnika.
- Zero-copy brez medsebojnih odvisnosti: `send_file` zahteva le `SendFileDriver`, `AsDriverFile` in `AsDriverSock` — najprej preveri, da datoteka in ohišje spadata pod isto gonilo, nato pa preda zadnji plati sprožitev `sendfile`, `SPLICE` ali `TransmitFile`; ta paket zato ni odvisen od nobenega omrežnega protokolskega paketa.
- Linearno lastništvo ročic: `close` porabi ročico in počaka na asinhrono zapiranje gonika; destruktor pa prek `file_drop` sinhkrone sprosti ročico na kličočem nitu – brez dodeljevanja in brez odvisnosti od izvajalca.

## Razporeditev datotek

- `src/error.rs`: veja `Io`, `InvalidSectorSize` in `DriverMismatch` tipa `FsError`, preimek `Result` in pretvorba v `std::io::Error`.
- `src/opt.rs`: verižni graditelj `OpenOpt`, ki pokriva branje in pisanje, ustvarjanje, izključno ustvarjanje, odrezanje, dodajanje, neposredno pisanje, omem medpomnila in bitov dovoljenj.
- `src/file.rs`: odpiranje `File`, prenosi na določeni poziciji, polnjeno branje in izpraznjeno pisanje, sinhronizacija, odrezanje, rezerviranje, namigi, metapodatki in zapiranje.
- `src/op.rs`: proste funkcije za branje in pisanje celotne datoteke ter upravljanje imenikov, ki sprejamejo gonilo in pot.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` in `DEFAULT_MAX_INFLIGHT_COST`, omejuje bajte v teku po I/O kategorijah.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` in `FileBufWriter`, skupna zanka za ponovni poskus po prekinjitvi in privzemno zanka.
- `src/ext.rs`: razširjene operacije pod lastnostjo `ext`, vključno s časovnimi žigami, inode, območnimi zaklenitvami in trdimi povezavami ter simboličnimi povezavami.
- `src/watch.rs`: `FileWatch` pod lastnostjo `watch`, ki opazovanje imenika zoži na en sam imeno datoteke.
- `src/send_file.rs`: `send_file` in `send_file_fallback`.
- `examples/fs_direct.rs`: celoten prikaz nepušenega zapisa kosov neparnih dimenzij z nato ponovnim lesenjem prek bazenskega bralca za preverjanje.

## Uporaba in vmesnik

Naslednji celoten izvedljiv primer ustreza `examples/fs_direct.rs`:

```rust
//! Pisatelj, poravnan na sektorje, v nepredpomnilniško datoteko zapiše lomke lihe dolžine; poolirani bralnik jih nato prebere nazaj.
//!
//! Simulirani backend celoten primer hrani v pomnilniku, zato deluje v katerem koli okolju brez dotika s pravih deskriptorjev. Vsak prihodnji (future) se
//! poganja s spodaj prikazano majhno zanko, brez izvajalčne crate.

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

/// Velikosti lomkov za pisatelja – nobena ni poravnana na sektorje.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Imenik, v katerega primer piše.
const DIR: &str = "/demo";

/// Med koraki zanke opazuje `fut` in ga poganja do konca.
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
  // Preden backend razglasi podporo, simulirani backend zavrne nepredpomnilniško odpiranje.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Lomki poljubne dolžine se pretovorno sestavijo v cele sektorje.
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
  // Polnilo z ničlami v zadnjem sektorju se odstriže nazaj na logično dolžino.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // En blok iz poola preberemo naenkrat in dobimo natanko tiste bajte.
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

## Vmesnik

### Odpiranje

Vsaka metoda `OpenOpt` porabi in vrne graditelj, `open` pa posuži graditelja za odpiranje. `direct(true)` zahteva od zadnje plate, da samodejno omogoči nepuščeni prenos; če naprava tega ne more izpolniti, odpiranje takoj odpove, namesto da tiho umakne na stranica medpomnila, zato je degradacijska veja kličalca vedno dosegljiva.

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

`raw_opt` izloži spodnjo vrednost `hio_trait::OpenOpt`, `driver` pa pripet gonilnik.

### Prenosi na določeni poziciji in upravljanje shranjevanja

`File::read_at` in `write_at` vsak sprožita en sam prenos ter vrneta dejansko število bajtov in pufer. `read_exact_at` in `write_all_at` notranje krožita, pri vsakem ponoviranju pa le še nesporazdeljen odsek predajo pogledu istega puferja, pri čemer v celotnem postopku ne kopirajo bajtov. `readv_at` in `writev_at` zahtevata, da gonilnik implementira `FsExtDriver`, sprejemata scatter-gather puferje in se kličeta prek `&self`; `read_to_end(off, prealloc_max)` prebere od določenega odmika do konca datoteke.

`sync_data`, `sync_barrier` in `sync_all` ustreza trem stopnjam trajnosti; `set_len` krajša ali podaljša, `allocate` rezervira prostor, ne da bi podaljšal datoteko, `advise` kaže vzorce dostopa, `stat` prebere metapodatke, `close` porabi ročico in počaka na sprostitev; destruktor pa prek `file_drop` sinhkrone vrne ročico – nobena od dveh poti ne pušča opisnika.

`File::open` odpre v načinu samo za branje, `File::create` zapiše in odreže, `File::from_raw` prevzame ročaj, ki ga je zadnja plata že odprla.

### Razporejanje I/O

`IoSched` omejuje bajte v teku po `IoClass` in `IoOpKind`; zahtevke, ki prekoračijo proračun, se najprej odložijo, dokler končani I/O ne vrnejo kvote, nato pa se spustijo.

- `new(max_inflight_cost)` in `with_default` ustvarita razporejevalnik, `DEFAULT_MAX_INFLIGHT_COST` znaša 4 MiB.
- `acquire` vrne `IoPermitFut`, ko pa se čaka do `IoPermit`, se lahko sproži operacija.
- `read_at`, `write_at`, `readv_at` in `writev_at` v okviru dovoljenja izvedejo ustrezne prenose na določenem pomiku; vsi štirje sprejemajo le `&File<D>`, branje in zapisovanje z različnimi pomiki na istem ročaju pa lahko potekata sočasno; `readv_at` in `writev_at` zahtevata tudi `FsExtDriver`.
- `set_share`, `share`, `set_class_cfg` nastavijo deleže in strošovne parametre za posamezne I/O kategorije.

### Razširjene operacije

Po omogočitvi `ext` mod `hio_fs::ext` zagotavlja `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` in `unsafe fn from_raw`. Območne zaklenitve in operacije povezav zahtevata `FsExtDriver`.

Po omogočitvi `watch` `FileWatch::open` sprejme gonilnik, pot in `WatchFilter`, `next` dogodke imenika zapiše v `Vec<DirEvent>`, ki ga zagotovi kličalec, `close` pa sprosti opazovanje.

### Zapisovanje sektorjev

`DirectBufWriter::new` uporablja 4 KB sektorje, `with_sector` pa sprejme poljubno potenca dvojk, ki ni manjša od 4 KB; neveljavne vrednosti vrnejo `FsError::InvalidSectorSize`.

`write` sprejme rezin poljubne dolžine; polni sektor se takoj prenese na disk. `flush` dopolni zadnji kos, po katerem se lahko nadaljuje zapisovanje; `close` dopolni, ob potrebi odreže na zapisano dolžino in zapre. Ko zapis odpove, se ta sektor še vedno notranje hrani — naslednji `write` ali `flush` ga najprej poskusi znova, klicalec ni treba znova poslati.

`flush_mode` določi način dopolnjevanja: `FlushMode::ZeroPad` samo polni z ničlami, `FlushMode::ReadModifyWrite` najprej prebere prvotni sektor, da ohrani baje za logičnim koncem. `sync_on_flush` poskrbi, da vsak prenos na disk doseže pisarno medpomnila naprave. `exact_len` narekuje, da dolžina datoteke ustreza logični zapisani dolžini — velja le pri polnjenju z ničlami, saj je brisanje-sprememba-zapis namreč prav za ohranjanje konca sektorja.

### Bazensko pretočno branje in pisanje

`FileBufReader::new` uporablja bloke 64 KB, `with_class` določi `SizeClass`. `fill_buf` izposodi trenutno okno, `consume` vrne predpono, `read` in `read_exact` pa neposredno kopirata v rezin kličalca. Ko se okno izprazni, se puštrina takoj vrne; `release_idle` tudi nepopolnoma prebrano okno vrne v bazen puštrin in zamik datoteke povrne na neprebrane baje, naslednje branje jih bo znova pridobilo.

`FileBufWriter::new` in `with_class` sta uporabljena enako. `write_all` začasno shrani baje v bazenski blok; napolnjen blok se takoj odda. `flush` odda preostale baje in vrne puštrino. Kratka branja se nadaljujejo od ustavljenega zamika; `Interrupted` se notranje ponovi, bazenski blok pa se zato znova ne izposoja.

Za nepuščene datoteke uporabite `DirectBufWriter`: bazenski pisalec ob `flush` lahko odda le krajšino od enega sektorja.

### Prenos brez kopiranja

`send_file` sprejme `AsDriverFile` in `AsDriverSock`, po preverjanju, da oba spadata pod isto gonilo, pa v zanki sproža jedrske prenos, dokler zahtevana dolžina ne doseže ali dokler ne naletimo na konec datoteke; vrne dejansko preneseno število bajtov.

`send_file_fallback` je namenjen prenosom, ki nudijo le `AsyncWriteRent`: po 64 KB iz bazena puštrin izposozi blok, prebrano takoj zapiše, blok pa po vsakem oddajanju vrne. Zapisljiv obseg pri vsakem lesenju se zoži na zahtevano območje, gonilo pa ne prebere zunaj tega območja.

### Proste operacije

`read` prebere celotno datoteko, `write` prepisuje celotno datoteko, `metadata` prebere metapodatke poti; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` in `read_dir` ustrezajo imenikovim operacijam s podobnimi imeni, `list_file_li` pa vrne le imena navadnih datotek v imeniku.

## Podrobnosti ocenjevanja zmogljivosti

${ ./bench/detail.md }
