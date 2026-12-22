# hio_fs

Asynchrónna vrstva súborového systému hio.

Jedným otvorením, párom bodových prenosov a sadou voľných operácií pokrýva všetky požiadavky storage engine na disk: čítanie a zápis podľa offsetu, tri úrovne perzistentnosti, rezervovanie miesta, nápoveda cache, vytváranie adresárov, premenúvanie a enumerácia.

Celé rozhranie neobsahuje žiadny podmienkový preklad podľa operačného systému; rovnaké volanie poháňa aj simulaciu v pamäti, aj backendy kqueue, io_uring aj IOCP.

Možnosti otvorenia sú viazané na konkrétny driver a vracajú priamo `File`. `File` implementuje bodové požičané rozhranie, takže všeobecné pomocné funkcie netrebuje menovať konkrétny typ drivera.

`DirectBufWriter` spája krátke úseky ľubovoľnej dĺžky do celých sektorov a zapisuje ich do súboru otvoreného v nebufrovom režime. `FileBufReader` aj `FileBufWriter` si z buffer pool požičajú vždy len jeden blok; keď je úchyt neaktívny, buffer sa uvoľní.

`send_file` spustí jadrový prenos len vtedy, keď súbor a socket patria do toho istého drivera; `send_file_fallback` poskytuje poolovanú prepravu pre backendy bez sendfile.

Každý parameter cesty má vlastný životný cyklus. Lokálne cesty s krátkym životným cyklom možno priamo predať ktorejkoľvek operácii bez nutnosti predĺžovať požičanie drivera.

Predvolene je povolená `std`, ktorá poskytuje pohodlné rozhrania `Path`/`OsString` s obousmernou konverziou s `std::io::Error`; po vypnutí sa builduje s `no_std + alloc`, cesty sa preávajú cez `PathArg`. `ext` zapne rozšírené metadátá, zámky rozsahov, rozptýleno-zhromažďovací I/O a operácie s odkazmi, `watch` zapne `FileWatch`; obe vyžadujú `std`.

## Hodnotenie výkonu

${ ./bench.md }

## Kľúčové vlastnosti

- Driver je kontext: `OpenOpt::new(driver)` si driver zapamätá, `open` vracia priamo `File`; `File` súčasne implementuje `AsyncReadAtRent`, `AsyncWriteAtRent` aj `AsDriverFile` – čítanie podľa offsetu neposúva kurzor, viac čitateľov môže zdieľať ten istý úchyt.
- Tri úrovne synchronizácie: `sync_data` prehodí len dáta, `sync_barrier` zapíše aj metadáta na disk, `sync_all` sa prehodí až za write cache zariadenia (na macOS je to `F_FULLFSYNC`).
- Automatické spájanie sektorov: `DirectBufWriter` interné drží buffer zarovnaný na sektor; po napísaní celého sektora sa okamžite prehodí na disk, pri `flush` sa posledný blok doplní podľa `FlushMode` – nulové doplnenie, alebo prečítanie pôvodného sektora s zachovaním záverečných bajtov. Na horúcej ceste nejaká alokácia z heapu nenastane.
- Poolované streamovacie čítanie a zápis: `FileBufReader` a `FileBufWriter` požičiavajú bloky na vyžiadanie z [BufPool](https://docs.rs/hio_buf), po vyprázdnení ich okamžite vráťajú, nečinné handlery nezabierajú pamäť.
- Zero-copy bez krížových závislostí: `send_file` vyžaduje len `SendFileDriver`, `AsDriverFile` a `AsDriverSock`; najprv overí, či súbor a socket pochádzajú z toho istého drivera, potom prenechá backendu výzvu `sendfile`, `SPLICE` alebo `TransmitFile`; tento balík preto nezávisí od žiadneho balíka sietových protokolov.
- Lineárne vlastníctvo úchytov: `close` spotrebuje úchyt a čaká, kým ovládač asynchrónne uzavrie; deštruktór prostredníctvom `file_drop` synchronne uvoľní úchyt v volajúcom vlákne, s nulovou alokáciou a bez závislosti od vykonávača.

## Rozloženie súborov

- `src/error.rs`: vetvy `Io`, `InvalidSectorSize`, `DriverMismatch` pre `FsError`, alias `Result` a konverzia do `std::io::Error`.
- `src/opt.rs`: reťazový builder `OpenOpt` pokrývajúci čítanie/zápis, vytvorenie, výhradné vytvorenie, zrezanie, pridávanie na koniec, priamy zápis, obíjanie cache a povolenia.
- `src/file.rs`: otváranie, bodové prenosy, plnené čítanie a vypúšťaný zápis, synchronizácia, zrezanie, rezervovanie, nápoveda, metadáta a zatváranie v `File`.
- `src/op.rs`: voľné funkcie na čítanie/zápis celých súborov a správu adresárov, prijímajúce driver a cestu.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` a `DEFAULT_MAX_INFLIGHT_COST`, obmedzuje bajty v preprave podľa kategórie I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` a `FileBufWriter`, spoločná slučka pre opätovné skúšanie po prerušení a dočasné uloženie.
- `src/ext.rs`: rozšírené operácie v rámci vlastnosti `ext`, vrátane časových pečiatok, inode, zámkov rozsahov a pevných odkazov, symbolických odkazov.
- `src/watch.rs`: `FileWatch` v rámci vlastnosti `watch`, zúži sledovanie adresára na jeden názov súboru.
- `src/send_file.rs`: `send_file` a `send_file_fallback`.
- `examples/fs_direct.rs`: kompletná ukázka nebufrového zápisu nepárnych krátkych úsekov a ich následného načítania a overenia cez poolovaného čitateľa.

## Použitie a rozhranie

Nasledujúci kompletný spustiteľný príklad zodpovedá `examples/fs_direct.rs`:

```rust
//! Sektorovo zarovnávajúcim zápisovačom zapíšte fragmenty nepárnej dĺžky do nebufferovaného súboru a potom ich prečítajte späť cez poolovaného čítača.
//!
//! Simulovaná backendová vrstva udržiava celý príklad v pamäti, takže ho možno spustiť v ľubovoľnom prostredí bez prístupu k skutočným popisovačom. Každý future je
//! poháňaný malou slučkou nižšie, bez potreby po crate spúštača.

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

/// Velikosti fragmentov odovzdaných zápisovaču; žiadny nie je sektorovo zarovnaný.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Adresár, do ktorého príklad zapisuje.
const DIR: &str = "/demo";

/// Medzi krokami slučky dotazujte `fut` a poháňajte ho do dokončenia.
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
  // Skôr než backend deklaruje podporu, simulovaný backend odmieta nebufferované otvorenie.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Fragmenty ľubovoľnej dĺžky sa streamovo skladajú do celých sektorov.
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
  // Nulové doplnenie posledného sektora sa oseká na logickú dĺžku.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Prečítanie späť naraz cez jeden poolový blok – presne tie bajty.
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

## Rozhranie

### Otváranie

Každá metóda `OpenOpt` spotrebuje a vracia builder; `open` požičia buildera a dokončí otvorenie. `direct(true)` vyžaduje, aby backend natívne zapol nebufrový prenos; ak zariadenie to nedokáže zabezpečiť, otvorenie priamo zlyhá namiesto tichého reťu na page cache – degradačná vetva volajúceho je preto vždy dosiahnuteľná.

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

`raw_opt` odhaľuje spodnú vrstvu `hio_trait::OpenOpt`, `driver` odhaľuje viazaný ovládač.

### Bodové prenosy a správa úložiska

`File::read_at` a `write_at` každý vykonajú jeden prenos a vrátia skutočný počet bajtov a buffer. `read_exact_at` a `write_all_at` bežia vo vnútornej slučke, pri každom kroku sa iba ešte nepredpracovaný úsek podá ako zobrazenie toho istého buffera, celý čas bez kopírovania bajtov. `readv_at` a `writev_at` vyžadujú, aby ovládač implementoval `FsExtDriver`, prijímajú rozptýleno-zhromažďovacie buffery a volajú sa s `&self`; `read_to_end(off, prealloc_max)` číta od zadaného posunu do konca súboru.

`sync_data`, `sync_barrier` a `sync_all` zodpovedajú trom stupňom perzistentnosti; `set_len` skráti alebo rozšíri súbor, `allocate` rezervuje priestor bez rozširovania súboru, `advise` oznamuje režim prístupu, `stat` prečíta metadáta, `close` spotrebuje úchyt a čaká na uvoľnenie; deštruktór prostredníctvom `file_drop` synchronne vráti úchyt, a v žiadnej z oboch dráh nedochádza k úniku deskriptorov.

`File::open` otvorí iba na čítanie, `File::create` zapíše a zreže, `File::from_raw` prevzme už otvorený úchyt backendu.

### Plánovanie I/O

`IoSched` obmedzuje bajty v preprave podľa `IoClass` a `IoOpKind`; žiadosti, ktoré presiahnu rozpočet, sa najprv pozastavia a púšťajú sa až po tom, ako dokončené I/O vráti kvótu.

- `new(max_inflight_cost)` a `with_default` vytvoria plánovač, `DEFAULT_MAX_INFLIGHT_COST` je 4 MiB.
- `acquire` vráti `IoPermitFut`, po vyčkaní na `IoPermit` sa dá spustiť operácia.
- `read_at`, `write_at`, `readv_at` a `writev_at` v rámci povolenia vykonajú príslušný prenos s pevným posunom; všetky štyri prijímajú iba `&File<D>` a čítanie či zápis s rôznymi posunmi na tom istom handle môžu prebiehať súbežne; `readv_at` a `writev_at` navyše vyžadujú `FsExtDriver`.
- `set_share`, `share`, `set_class_cfg` upravujú podiel a parametre nákladov pre jednotlivé kategórie I/O.

### Rozšírené operácie

Po povolení `ext` ponúka `hio_fs::ext` funkcie `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` a `unsafe fn from_raw`. Zámky rozsahov a operácie s odkazmi vyžadujú `FsExtDriver`.

Po povolení `watch` prijíma `FileWatch::open` ovládač, cestu a `WatchFilter`, `next` zapíše udalosti adresára do `Vec<DirEvent>` poskytovaného volajúcim, `close` uvoľní sledovanie.

### Zápis sektorov

`DirectBufWriter::new` používa 4 kB sektor; `with_sector` prijme ľubovoľnú mocninu 2, ktorá je aspoň 4 kB, neplatná hodnota vráti `FsError::InvalidSectorSize`.

`write` prijme rez ľubovoľnej dĺžky; po napísaní celého sektora sa okamžite prehodí na disk. `flush` doplní posledný blok, ďalej možno pokračovať vo výpise. `close` doplní, podľa potreby zreže na zapísanú dĺžku a uzavrie. Po zlyhaní zápisu zostáva sektor interné prechodne uložený; ďalšie `write` alebo `flush` ho najprv skúsia znova – volajúci nemusí odovzdávať znova.

`flush_mode` vyberá spôsob dopĺňania: `FlushMode::ZeroPad` len nuly doplní, `FlushMode::ReadModifyWrite` najprv prečíta pôvodný sektor a zachová bajty uložené za logickým koncom. `sync_on_flush` zabezpečí, že každý zápis na disk prejde cez write cache zariadenia. `exact_len` nastaví dĺžku súboru presne na logickú dĺžku zápisu – platí len pri nulovom doplnení; read-modify-write slúži práve na zachovanie záveru sektora.

### Poolované prúdové čítanie a zápis

`FileBufReader::new` používa 64 kB bloky; `with_class` určí `SizeClass`. `fill_buf` požičia aktuálne okno, `consume` vráti spotrebovaný predpon, `read` a `read_exact` skopírujú priamo do rezu volajúceho. Po vyprázdnení okna sa buffer okamžite vráti; `release_idle` vráti do buffer pool aj nespomnané okno a posunie offset súboru naspäť k neprečítaným bajtom – pri ďalšom čítaní sa k nim opäť dostanú.

`FileBufWriter::new` a `with_class` sa používajú rovnako. `write_all` prechodne uloží bajty do poolovaného bloku; po napísaní celého bloku sa odovzdá. `flush` odovzdá zostávajúce bajty a vráti buffer. Skraté čítanie pokračuje od pozastaveného offsetu; `Interrupted` sa interné znova skúsi – poolovaný blok sa preto nepožičia znova.

Pre nebufrové súbory používajte `DirectBufWriter`: poolovaný zapisovateľ pri `flush` môže odovzdať dĺžku kratšiu ako jeden sektor.

### Zero-copy prenos súborov

`send_file` prijme `AsDriverFile` a `AsDriverSock`; po overení, že oba patria do toho istého drivera, cyklicky spúšťa jadrové prenosy, kým sa nedoručí požadovaná dĺžka alebo sa nedosiahe koniec súboru, a vráti skutočný počet prenesených bajtov.

`send_file_fallback` slúži pre prenos s len `AsyncWriteRent`: po 64 kB požičia blok z buffer pool, prečíta ho a ihneď zapíše; po každom odovzdaní sa blok vráti. Priestor na zápis pri každom čítaní sa zužuje na požadovanú hranicu – driver nečíta za jej hranice.

### Voľné operácie

`read` načíta celý súbor, `write` prepíše celý súbor, `metadata` prečíta metadáta cesty; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` a `read_dir` zodpovedajú adresárovým operáciám s rovnakým menom; `list_file_li` vráti len názvy bežných súborov v adresári.

## Podrobnosti hodnotenia výkonu

${ ./bench/detail.md }
