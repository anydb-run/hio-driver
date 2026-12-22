# hio_fs

Asinkroni sloj datotečnog sustava za hio.

Jednim otvaranjem, jednim parom pozicionih prijenosa i skupom slobodnih operacija pokriva sve zahtjeve pohrane na disk: čitanje i pisanje po pomaku, tri stupnja trajnosti, rezervacija prostora, namjena kešu, kreiranje direktorija, preimenovanje i izlistavanje.

Cijelo sučelje ne sadrži nikakvu uvjetnu kompilaciju po operacijskom sustavu; isti pozivi mogu pokretati i simulaciju u memoriji i pozadinske module kqueue, io_uring i IOCP.

Opcije otvaranja vezane su na driver i izravno vraćaju `File`. `File` implementira trait pozicionog najma, pa općeniti pomoćnici ne moraju navoditi specifični tip drivera.

`DirectBufWriter` sastavlja komadiće proizvoljne duljine u cijele sektore i upisuje ih u datoteke otvorene u nekeširanom načinu. `FileBufReader` i `FileBufWriter` svaki put posužuju samo jedan blok iz skupine buferskog prostora; kad ručka mirovuje, više ne zauzima buferski prostor.

`send_file` pokreće prijenos u jezgri samo ako datoteka i utikala pripadaju istom driveru; `send_file_fallback` osigurava prolazni prijenos preko skupine za pozadinske module bez sendfilea.

Svi parametri putanja imaju neovisna trajanja. Lokalne putanje kratkog trajanja mogu se izravno predati bilo kojoj operaciji bez produljivanja pozajmice drivera.

`std` je aktivan po zadanoj postavci i osigurava udobna sučelja za `Path`/`OsString` s međusobnom pretvorbom u `std::io::Error`; nakon isključivanja, izgradnja se odvija s `no_std + alloc`, a putanje se proslijeđuju putem `PathArg`. `ext` omogućuje proširene metapodatke, blokade raspona, scatter-gather I/O i operacije poveznicama, dok `watch` omogućuje `FileWatch`; oba zahtijevaju `std`.

## Evaluacija performansi

${ ./bench.md }

## Ključne značajke

- Driver kao kontekst: `OpenOpt::new(driver)` zapamti driver, `open` izravno vraća `File`; `File` istovremeno implementira `AsyncReadAtRent`, `AsyncWriteAtRent` i `AsDriverFile`; čitanje po pomaku ne pomiče kursor, više čitača može dijeliti istu ručku.
- Tri stupnja sinhronizacije: `sync_data` isključivo isprazni podatke, `sync_barrier` upisuje na disk i metapodatke zajedno s podacima, `sync_all` ide iza zapisne keše uređaja (na macOS-u to je `F_FULLFSYNC`).
- Automatsko sastavljanje sektora: `DirectBufWriter` unutar sebe drži buferski prostor poravnat na sektor; kad se popuni cijeli sektor, odmah upisuje na disk; `flush` popunjava zadnji blok prema `FlushMode`u — nultim ispunjavanjem ili vraćanjem izvornog sektora radi spremanja završnih bajtova. Na toploj stazi nema dodjele iz heapa.
- Bazenom upravljanje strujnim čitanjem i pisanjem: `FileBufReader` i `FileBufWriter` posuduju blokove iz [BufPool](https://docs.rs/hio_buf) po potrebi, odmah ih vraćaju kad se isprazne; neaktivni ručci ne zauzimaju memoriju.
- Bez kopiranja bez međuzavisnosti: `send_file` ograničava samo `SendFileDriver`, `AsDriverFile` i `AsDriverSock`; prvo provjerava da datoteka i utikala potječu iz istog drivera, zatim prepusti pozadinskom modulu pokretanje `sendfilea`, `SPLICE`a ili `TransmitFile`a; ovaj paketer stoga ne ovisi ni o kojem paketu mrežnog protokola.
- Linearno vlasništvo nad handleom: `close` troši handle i čeka da ga upravljački program asinkrono zatvori; destruktor ga pak sinkrono oslobađa putem `file_drop` u pozivajućoj niti, bez alokacija i bez oslanjanja na izvršitelj.

## Raspored datoteka

- `src/error.rs`: grane `Io`, `InvalidSectorSize` i `DriverMismatch` od `FsError`, alias `Result` te pretvorba u `std::io::Error`.
- `src/opt.rs`: lančani izgraditelj `OpenOpt` koji pokriva čitanje/pisanje, kreiranje, isključivo kreiranje, skraćivanje, dodavanje na kraj, izravno pisanje, bez keša i bitove ovlasti.
- `src/file.rs`: otvaranje `File`a, pozicioni prijenos, čitanje s popunjenjem i pisanje s pražnjenjem, sinhronizacija, skraćivanje, rezervacija, namjena, metapodaci i zatvaranje.
- `src/op.rs`: slobodne funkcije za čitanje/pisanje cijele datoteke i upravljanje direktorijima, primaju driver i putanju.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` i `DEFAULT_MAX_INFLIGHT_COST`, ograničavanje bajtova u toku prema I/O klasi.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` i `FileBufWriter`, zajednička petlja ponavljanja pri prekidu i međuskladišta.
- `src/ext.rs`: proširene operacije pod featureom `ext`, uključujući vremenske oznake, inode, blokade raspona te tvrdi i simboličke poveznice.
- `src/watch.rs`: `FileWatch` pod featureom `watch`, usmjerava nadzor kataloga na jedan naziv datoteke.
- `src/send_file.rs`: `send_file` i `send_file_fallback`.
- `examples/fs_direct.rs`: kompletna demonstracija nekeširanog pisanja neravnomjernih fragmenata te provjere vraćanjem čitanja preko čitača sa skupin.

## Upotreba i sučelje

Sljedeći potpuni pokretan primjer odgovara `examples/fs_direct.rs`:

```rust
//! Pisanje fragmenta neparnih duljina u nepufaniziranu datoteku putem upisnika poravnatog po sektoru, zatim čitanje natrag putem čitača s bazenom.
//!
//! Simulirani pozadinski sustav drži cijeli primjer u memoriji, pa može raditi u bilo kojem okruženju bez dodirivanja stvarnih deskriptora. Svaki future pokreće ga
//! mala petlja u nastavku, bez potrebe za crate izvršitelja.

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

/// Veličine fragmenta predate upisniku, nijedan nije poravnan po sektoru.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Direktorij u koji primjer upisuje.
const DIR: &str = "/demo";

/// Opituje `fut` između koraka petlje, pokrećući ga do završetka.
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
  // Prije nego što pozadinski sustav proglasi podršku, simulirani pozadinski sustav odbija nepufanizirano otvaranje.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Fragmenti bilo koje duljine, strujano spajani u cijele sektore.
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
  // Odmicanje nultog popunjavanja zadnjeg sektora natrag na logičku duljinu.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Jedan pročit natrag kroz jedan blok bazena, točno se dobiju ti byteovi.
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

## Sučelje

### Otvor

Svaka metoda `OpenOpt`a potroši i vrati izgraditelja; `open` pozajmi izgraditelja za dovršavanje otvaranja. `direct(true)` zahtijeva da pozadinski modul izravno pokrene nekeširani prijenos; ako uređaj to ne može ispuniti, otvaranje odmah ne uspije umjesto da se tiho povuče na stranicu keša, pa je grana opada u pozivniku uvijek doseživa.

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

`raw_opt` izvlači osnovni `hio_trait::OpenOpt`, a `driver` izvlači vezani driver.

### Pozicioni prijenos i upravljanje pohranom

`File::read_at` i `write_at` svaki pokreću jedan prijenos te vraćaju stvarni broj bajtova i bafer. `read_exact_at` i `write_all_at` unutra rade u petlji, svaki put proslijeđujući samo još neobrađeni segment na pogled istog bafera, bez ikakvog kopiranja bajtova. `readv_at` i `writev_at` zahtijevaju da drajver implementira `FsExtDriver`, prihvaćaju scatter-gather baferove i pozivaju se s `&self`; `read_to_end(off, prealloc_max)` čita od navedenog pomaka do kraja datoteke.

`sync_data`, `sync_barrier` i `sync_all` odgovaraju trima razinama trajnosti; `set_len` skraćuje ili proširuje datoteku, `allocate` rezervira prostor bez njezina produljenja, `advise` daje naputak o obrascu pristupa, `stat` čita metapodatke, a `close` troši handle i čeka njegovo oslobađanje; destruktor ga sinkrono vraća putem `file_drop`, pa ni na jednoj od dviju staza ne dolazi do curenja deskriptora.

`File::open` otvara samo za čitanje, `File::create` upisuje i skraćuje, `File::from_raw` preuzima ručku koju pozadinski modul već ima otvorenu.

### Raspoređivanje I/O-a

`IoSched` ograničava bajtove u toku prema `IoClass` i `IoOpKind`; zahtjevi koji premašuju proračun prvo se suspendiraju, a nakon što dovršeni I/O vrate kvotu, odobrava se nastavak.

- `new(max_inflight_cost)` i `with_default` kreiraju raspoređivač; `DEFAULT_MAX_INFLIGHT_COST` iznosi 4 MiB.
- `acquire` vraća `IoPermitFut`; nakon što se dobije `IoPermit`, mogu se pokrenuti operacije.
- `read_at`, `write_at`, `readv_at` i `writev_at` izvršavaju odgovarajuće prijenose na zadanom pomaku u okviru dopuštenja; sva četiri primaju samo `&File<D>`, a čitanja i pisanja na različitim pomacima unutar iste ručke mogu se izvršavati istodobno; `readv_at` i `writev_at` također zahtijevaju `FsExtDriver`.
- `set_share`, `share`, `set_class_cfg` prilagođavaju udjele i parametre troška za svaku I/O klasu.

### Proširene operacije

Nakon aktivacije `ext`, `hio_fs::ext` osigurava `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` i `unsafe fn from_raw`. Blokade raspona i operacije poveznicama zahtijevaju `FsExtDriver`.

Nakon aktivacije `watch`, `FileWatch::open` prima drajver, putanju i `WatchFilter`, `next` upisuje događaje kataloga u `Vec<DirEvent>` koji pruža pozivatelj, a `close` oslobađa nadzor.

### Pisanje sektora

`DirectBufWriter::new` koristi sektore od 4 kB; `with_sector` prihvata bilo koju potenciju broja 2 ne manju od 4 kB; nevaljene vrijednosti vrate `FsError::InvalidSectorSize`.

`write` prima komadiće proizvoljne duljine; kad se popuni cijeli sektor, upisuje se na disk; `flush` popunjava zadnji blok, nakon čega se može nastaviti pisanje; `close` popunjava, po potrebi skraćuje na upisanu duljinu i zatvara. Ako pisanje ne uspije, taj sektor ostaje zadržan unutra; sljedeće `write` ili `flush` prvo ga ponovno pokuša, pozivnik ne mora ponovno predati.

`flush_mode` odabire način popunjavanja: `FlushMode::ZeroPad` samo ispunjava nulama; `FlushMode::ReadModifyWrite` prvo vraća izvorni sektor, čuvajući bajtove nakon logičkog kraja. `sync_on_flush` osigurava da svaki upis prođe iza zapisne keše uređaja. `exact_len` čini duljinu datoteke jednakom logičkoj upisanoj duljini, vrijedi samo kod nultog ispunjavanja — čitanje-modificiranje-pisanje postoji baš da bi se sačuvali završni bajtovi sektora.

### Strujno čitanje i pisanje sa skupin

`FileBufReader::new` koristi blokove od 64 kB; `with_class` specificira `SizeClass`. `fill_buf` posuži trenutačni prozor, `consume` vrati prednjik, `read` i `read_exact` kopiraju izravno u komadić pozivnika. Kad se prozor isčita do kraja, buferski prostor se odmah vrati; `release_idle` vrati i nečitani prozor u skupinu te povuče pomak datoteke do nečitanih bajtova, pa će sljedeće čitanje ponovno ih dobiti.

`FileBufWriter::new` i `with_class` rade se istog načina. `write_all` privremeno smješta bajtove u blokove skupine; kad se popuni, potvrdi; `flush` potvrdi preostale bajtove i vrati buferski prostor. Kratka čitanja nastavljaju s zaustavljenog pomaka; `Interrupted` se unutar sebe ponovno pokušava, blok buferskog prostora se zbog toga ne posužuje ponovno.

Za nekeširane datoteke upotrijebite `DirectBufWriter`: pisač sa skupin može pri `flush`u potvrditi manje od duljine jednog sektora.

### Prijenos datoteka bez kopiranja

`send_file` prima `AsDriverFile` i `AsDriverSock`; nakon provjere da oba pripadaju istom driveru, kružno pokreće prijenos u jezgri dok se ne pošalje zatražena duljina ili ne dođe do kraja datoteke, vraćajući stvarno prenesene bajtove.

`send_file_fallback` namijenjen je prijenosima s jedino `AsyncWriteRent`om: posuži blokove od 64 kB iz skupine, pročitano se izravno upisuje, blok se vraća nakon svake potvrde. Raspon svakog čitanja suži se na zatraženi interval; driver neće čitati van interвала.

### Slobodne operacije

`read` pročitava cijelu datoteku, `write` prepiše cijelu datoteku, `metadata` pročitava metapodatke putanje, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` i `read_dir` odgovaraju imenim operacijama na direktorijima; `list_file_li` vraća samo imena redovnih datoteka u direktoriju.

## Detalji evaluacije performansi

${ ./bench/detail.md }
