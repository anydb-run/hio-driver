# hio_fs

hio aszinkron fájlrendszerrétege.

Egy megnyitással, egy rögzített pozíciós átvitel-párossal és egy szabad műveletek-családdal lefedi a tárolási motorok diszk iránti teljes követeléseit: eltolás szerinti olvasás-írás, három fokozatú tartósítás, területfoglalás, cache-utalás, könyvtár-alkotás, átnevezés és listázás.

A teljes interfészben egyetlen operációs rendszerre vonatkozó feltételes fordítás sincs; ugyanaz a hívás egyszerre hajtja meg a memóriás szimulációt és a kqueue, io_uring és IOCP háttérrendszereket is.

A megnyitási opciók egy adott driverhez kötődnek, és közvetlenül `File`-t adnak vissza. A `File` megvalósítja a rögzített pozíciós bérlési traitet, így az általános segédmetódusok nem neveznek meg konkrét driver-típusokat.

A `DirectBufWriter` tetszőleges hosszúságú kis töredékeket egész szektorokká állít össze, és a nem buferített módban megnyitott fájlokba írja. A `FileBufReader` és a `FileBufWriter` mindössze egy darabot kölcsönöz a buferpoolból egyszerre; ha a handlerrel nem operálnak, már nem foglal buferrel.

A `send_file` csak akkor indít el kernel-szintű átvitelt, ha a fájl és a socket ugyanahhoz a driverhez tartozik; a `send_file_fallback` buferpoolos közvetítést biztosít azoknak a háttérrendszereknek, amelyeknél nincs sendfile.

Minden útvonal-parameter saját, független élettartammal rendelkezik. A rövid élettartamú lokális útvonalak közvetlenül átadhatók bármelyik műveletnek anélkül, hogy a driver kölcsönzését meghosszabbítani kellene.

Alapértelmezetten a `std` engedélyezve van, kényelmes `Path`/`OsString` interfészt és `std::io::Error`-konverziót biztosít; kikapcsolva `no_std + alloc`-ként épül, az utakat `PathArg`-on keresztül adjuk át. Az `ext` a kiterjesztett metaadatok, sávzárak, szóró-gyűjtő I/O és link-műveletek engedélyezése, a `watch` a `FileWatch` engedélyezése; mindkettőhöz `std` szükséges.

## Teljesítményértékelés

${ ./bench.md }

## Fő jellemzők

- A driver maga a kontextus: az `OpenOpt::new(driver)` megjegyzi a drivert, az `open` pedig közvetlenül `File`-t ad vissza; a `File` egyszerre megvalósítja az `AsyncReadAtRent`-et, az `AsyncWriteAtRent`-et és az `AsDriverFile`-t is — az eltolás szerinti olvasás nem tolja előre a kurzort, így több olvasó is megoszthatja ugyanazt a handlert.
- Három fokozatú szinkronizálás: a `sync_data` csak az adatokat írja le, a `sync_barrier` a metaadatokat is lefekteti lemezre, a `sync_all` pedig az eszköz íróbujyeréig jut el (macOS-en ez a `F_FULLFSYNC`).
- Sektorgyűjtés: a `DirectBufWriter` belsejében egy szektorra igazított bufer van; ha egy teljes szektor megtel, az azonnal lemezre kerül, a `flush`-nél pedig a `FlushMode` szerint pótolódik az utolsó darab — nullázással, vagy az eredeti szektor visszakérdezésével annak végbyte-ainak megőrzésével. A forró útvonalon nincs heap-allocáció.
- Poolosított áramlós olvasás/írás: a `FileBufReader` és a `FileBufWriter` a [BufPool](https://docs.rs/hio_buf) poolból igény szerint kölcsönöz blokkokat, kiürítéskor azonnal visszatéríti őket, a tétlen fogantyúk nem foglalnak memóriát.
- Keresztezett függőségek nélküli másolat mentes átvitel: a `send_file` csak a `SendFileDriver`-t, az `AsDriverFile`-t és az `AsDriverSock`-et korlátozza; először ellenőrzi, hogy a fájl és a socket ugyanabból a driverből származik-e, majd a háttérrendszerre bízza a `sendfile`, `SPLICE` vagy `TransmitFile` indítását; a csomag ezért nem függ egyetlen hálózati protokollcsomagtól sem.
- Lecke lineáris tulajdonlása: a `close` felveszi a lecke-t, és várja a hajtómű aszinkron lezárását; a destruktor a `file_drop` révén szinkron módon szabadítja fel a lecke-t a hívó szálon, nulla allokapcióval, futtatótól való függés nélkül.

## Fájl-elrendezés

- `src/error.rs`：a `FsError` `Io`, `InvalidSectorSize`, `DriverMismatch` ágai, a `Result` alias és a `std::io::Error` felé való konverzió.
- `src/opt.rs`: az `OpenOpt` láncolt builder, amely lefedi az olvasás-írás, létrehozás, kizáró létrehozás, lecsúsztatás, hozzáfűzés, közvetlen írás, cache-mentesség és jogosultási bitek.
- `src/file.rs`: a `File` megnyitása, rögzített pozíciós átvitellek, feltöltési olvasás és kiürítési írás, szinkronizálás, lecsúsztatás, területfoglalás, utalás, metaadatok és bezárás.
- `src/op.rs`: teljes fájl olvasása-írására és könyvtárkezelésre szolgáló szabad függvények, driver és útvonal paraméterekkel.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` és `DEFAULT_MAX_INFLIGHT_COST`, I/O kategóriánként korlátozza az in-flight byte-okat.
- `src/buf_io/`：a `DirectBufWriter`, a `FlushMode`, a `FileBufReader` és a `FileBufWriter`, valamint a közös megszakítási újrapróbálkozási és átmeneti pufferezési ciklus.
- `src/ext.rs`: az `ext` feature alatti kiterjesztett műveletek, köztük időbélyegek, inode, sávzárak és kemény linkek, szimbolikus linkek.
- `src/watch.rs`: a `watch` feature alatti `FileWatch`, amely a könyvtárfigyelést egyetlen fájlnévre szűkíti.
- `src/send_file.rs`: `send_file` és `send_file_fallback`.
- `examples/fs_direct.rs`: teljes bemutató, amely nem buferített módban szektorra nem igazított darabokat ír, majd buferpoolos olvasóval visszakérdezi és ellenőrzi.

## Használat és interfész

Az alábbi teljes, futtatható példa az `examples/fs_direct.rs`-nek felel meg:

```rust
//! A szektoregyezített írón keresztül páratlan hosszúságú töredékeket írunk pufferetlen fájlba, majd poolosított olvasóval visszafüvenjük.
//!
//! A szimulált backend az egész példát memóriában tárolja, így bármilyen környezetben futtatható valós leírók megérintése nélkül. Minden future-t
//! az alábbi kis ciklus hajtja; futtatási keret crate nem szükséges.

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

/// Az írónak átadott töredékek méretei, mindegyik szektoregyezítetlen.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// A minta célkönyvtára.
const DIR: &str = "/demo";

/// A ciklus lépései között poll-oljuk a `fut`-ot, addig hajtva, amíg be nem fejeződik.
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
  // Amíg a backend nem jelent be támogatást, a szimulált backend elutasítja a pufferetlen megnyitást.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Tetszőleges hosszúságú töredékek, amelyek áramlósan összeállítva teljes szektorokká válnak.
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
  // Az utolsó szektor nullapadlását a logikai hosszra vágjuk vissza.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Egy poolblokkon keresztül egyben visszafüvenjük, és pontosan azokat a bájtokat kapjuk.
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

## Interfész

### Megnyitás

Az `OpenOpt` minden metódusa elfogyasztja és visszatéríti a buildert; az `open` a buildert kölcsönzi a megnyításhoz. A `direct(true)` megköveteli, hogy a háttérrendszer natívan engedélyezze a nem buferített átvitelt; ha az eszköz nem tudja biztosítani, a megnyitás egyenesen hibával ér véget, nem csúszik vissza csendben a lapcache-be, így a hívó oldali lefokozási ága mindig elérhető.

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

A `raw_opt` kiveszi a belső `hio_trait::OpenOpt`-ot, a `driver` pedig a kötött drivert.

### Rögzített pozíciós átvitel és tárolási irányítás

`File::read_at` és `write_at` mindegyike egyetlen átvitelt indít, a tényleges byte-számot és a puffert adja vissza. `read_exact_at` és `write_all_at` belső ciklussal működik, minden alkalommal csak a még feldolgozatlan részt adja át ugyanannak a puffernak a nézetén, az egész során egyetlen byteot sem másol. `readv_at` és `writev_at` azt igényli, hogy a meghajtó implementálja a `FsExtDriver`-t, szóró-gyűjtő puffereket fogad el és `&self`-vel hívható; `read_to_end(off, prealloc_max)` a megadott eltolástól a fájl végéig olvas.

`sync_data`, `sync_barrier`, `sync_all` három szintű tartósságnak felelnek meg; a `set_len` levág vagy kiterjeszt, az `allocate` teret fenntart a fájl kiterjesztése nélkül, az `advise` hozzáférési mintát jelez, a `stat` metaadatokat olvas, a `close` felveszi a lecke-t és a felszabadulásra vár; a destruktor a `file_drop` révén szinkron módon adja vissza – egyik pálya sem szivárog leíró.

A `File::open` csak olvasható módban nyit, a `File::create` írási módban nyit és lecsúsztat, a `File::from_raw` pedig átvállalja a háttérrendszer által már megnyitott handlert.

### I/O ütemezés

`IoSched` az `IoClass` és `IoOpKind` szerint korlátozza az in-flight byte-okat, a keretet meghaladó kéréseket előbb felfüggeszti, majd a befejezett I/O kvóta visszatérítése után engedi tovább.

- `new(max_inflight_cost)` és `with_default` létrehozza az ütemezőt, a `DEFAULT_MAX_INFLIGHT_COST` 4 MiB.
- `acquire` `IoPermitFut`-t ad vissza, amint `IoPermit`-et kapunk, indítható a művelet.
- `read_at`, `write_at`, `readv_at`, `writev_at` a megengedett tartományon belül végrehajtják a megfelelő fixpontú átvitelt; mind a négy csak `&File<D>` paramétert fogad el, és ugyanazon a kezelőn különböző eltolásokon végzett olvasási és írási műveletek párhuzamosan futtathatók; a `readv_at` és a `writev_at` emellett `FsExtDriver` használatát is megköveteli.
- `set_share`, `share`, `set_class_cfg` az egyes I/O kategóriák részesedését és költségparamétereit állítja.

### Kiterjesztett műveletek

`ext` engedélyezése után a `hio_fs::ext` `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` és `unsafe fn from_raw` függvényt kínál. Sávzárak és link-műveletek `FsExtDriver`-t igényelnek.

`watch` engedélyezése után a `FileWatch::open` a meghajtót, az útvonalat és a `WatchFilter`-t fogadja, a `next` a könyvtáreseményeket a hívó által biztosított `Vec<DirEvent>`-be írja, a `close` felszabadítja a figyelőt.

### Szektori írás

A `DirectBufWriter::new` 4 KB-os szektorokat használ; a `with_sector` bármilyen 4 KB-nál nem kisebb 2-es hatványt elfogad, érvénytelen értékre `FsError::InvalidSectorSize`-t ad vissza.

A `write` tetszőleges hosszúságú vágatot fogad; ha egy teljes szektor megtel, azonnal lemezre kerül. A `flush` pótolja az utolsó darabot, és utána továbbítható az írás. A `close` pótol, szükség esetén lecsúsztat az írt hosszig, és bezár. Ha az írás hiba véget ér, az adott szektor belsőleg megmarad; a következő `write` vagy `flush` először megpróbálja újra, a hívónak nem kell újból benyújtania.

A `flush_mode` meghatározza a pótlás módját: a `FlushMode::ZeroPad` csak nullázással tölt ki, a `FlushMode::ReadModifyWrite` először visszakérdezi az eredeti szektort, megőrizve a logikai vég utáni már meglévő byte-okat. A `sync_on_flush` biztosítja, hogy minden lemezírás eljusson az eszköz íróbujyeréig. Az `exact_len` a fájl hosszát a logikai írási hosszra állítja, és kizárólag nullázásnál érvényesül — az olvasás-módosítás-írás éppen a szektor végét megőrizni való.

### Buferpoolos áramlásos olvasás-írás

A `FileBufReader::new` 64 KB-os blokkokat használ; a `with_class` a `SizeClass`-t adja meg. A `fill_buf` kölcsönzi a jelenlegi ablakot, a `consume` visszaadja a prefixust, a `read` és a `read_exact` közvetlenül másol a hívó vágatába. Ha az ablak kiürült, a bufer azonnal visszakérdez; a `release_idle` a még nem kiürült ablakot is visszaadja a buferpoolba, és a fájl eltolást a nem olvasott byte-okig csúsztatja vissza — a következő olvasás újra megszerzi őket.

A `FileBufWriter::new` és a `with_class` használata azonos. A `write_all` byte-okat a pool-blokkba rak, és ha megtel, azonnal leír; a `flush` a maradék byte-okat is leírja és visszakérdezi a bufer. A rövid olvasás abból az eltolásból folytatódik, ahol megszakadt; az `Interrupted` belsőleg újrapróbálkozik, és a buferblokkot nem kell újból kölcsönözni.

Nem buferített fájlhoz a `DirectBufWriter`-t használja: a buferpoolos író `flush`-nél kevesebb mint egy szektor hosszát is leírhat.

### Másolat mentes fájl-átvitel

A `send_file` `AsDriverFile`-t és `AsDriverSock`-ot fogad el; miután ellenőrizte, hogy mindkettő ugyanahhoz a driverhez tartozik, ciklikusan indít kernel-szintű átvitelt, amíg a kért hossz el nem jut, vagy a fájl végére nem ér, és a ténylegesen átvitt byte-ok számát adja vissza.

A `send_file_fallback` olyan átvitelekhez szól, ahol csak `AsyncWriteRent` érhető el: 64 KB-os blokkokat kölcsönöz a buferpoolból, kitesz és azonnal leír; a blokkot minden leírást követően visszaadja. Minden olvasás írható területe a kért intervallumra szűkül, így a driver nem olvas az intervallumon kívül.

### Szabad műveletek

A `read` az egész fájlt beolvassa, a `write` az egész fájlt felülírja, a `metadata` az útvonal metaadatait olvassa; a `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` és `read_dir` a nevük szerint működő könyvtárműveletek, a `list_file_li` pedig kizárólag a könyvtárban lévő szabályos fájlok neveit adja vissza.

## Teljesítményértékelés részletei

${ ./bench/detail.md }
