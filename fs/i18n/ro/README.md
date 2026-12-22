# hio_fs

Stratul de sistem de fișiere asincron al hio.

Cu o singură deschidere, o pereche de transferuri la poziție fixă și un set de operații libere, acoperă toate cerințele motorului de stocare față de disc: citire/scriere la offset, trei niveluri de persistență, rezervare de spațiu, indicații de cache, creare de directoare, redenumire și listare.

Întreaga interfață nu conține nicio compilare condiționată pe sistem de operare; același apel poate conduce o simulare în memorie, la fel cum poate conduce back-ends kqueue, io_uring și IOCP.

Opțiunile de deschidere se leagă de un anumit driver și returnează direct `File`. `File` implementează trăsăturile de închiriere la poziție fixă, iar helperii generali nu trebuie să specifice un tip de driver concret.

`DirectBufWriter` compune fragmente de orice lungime în sectoare complete și le scrie în fișierele deschise nepufizat. `FileBufReader` și `FileBufWriter` împrumută câte un bloc din piscina de buffer de fiecare dată; când manegerul este în pauză, nu mai ocupă buffer.

`send_file` inițiază transferul la nivel de nucleu doar când fișierul și soclul aparțin aceluiași driver; `send_file_fallback` oferă un transfer prin piscină pentru back-ends fără sendfile.

Toate parametrile de cale au vieți independentе. O cale locală cu viață scurtă poate fi trecută direct în orice operație, fără a fi necesară prelungirea împrumutului driverului.

Implicit activat `std`, oferă interfețe convenabile pentru `Path`/`OsString` și conversie reciprocă cu `std::io::Error`; la dezactivare, compilarea se face cu `no_std + alloc`, iar calea se transmite prin `PathArg`. `ext` activează metadate extinse, lock-uri pe intervale, I/O scatter-gather și operații de link-uri, `watch` activează `FileWatch`; ambele necesită `std`.

## Evaluarea performanței

${ ./bench.md }

## Caracteristici esențiale

- Driverul este context: `OpenOpt::new(driver)` reține driverul, iar `open` returnează direct `File`; `File` implementează simultan `AsyncReadAtRent`, `AsyncWriteAtRent` și `AsDriverFile` — citirea la offset nu avansează cursorul, iar mai mulți cititori pot împărți același maneger.
- Trei niveluri de sincronizare: `sync_data` scrie doar datele, `sync_barrier` persistă și metadatele, `sync_all` merge până la cache-ul de scriere al dispozitivului (pe macOS echivalează cu `F_FULLFSYNC`).
- Îmbinarea automată de sectoare: `DirectBufWriter` deține intern un buffer aliniat la sector; când un sector se completează, se scrie imediat pe disc. La `flush`, ultima porțiune este completată conform `FlushMode` — cu padding cu zero sau prin recitirea sectorului original pentru a păstra octeții din coadă. Pe calea fierbinte nu există alocări în heap.
- Citire și scriere flux poolizate: `FileBufReader` și `FileBufWriter` împrumută blocuri din [BufPool](https://docs.rs/hio_buf) la cerere, le returnează imediat ce se golesc, iar manerele inactive nu ocupă memorie.
- Zero-copy fără dependențe încrucișate: `send_file` impune doar `SendFileDriver`, `AsDriverFile` și `AsDriverSock`; verifică mai întâi că fișierul și soclul provin din același driver, apoi lasă backend-ul să declanșeze `sendfile`, `SPLICE` sau `TransmitFile`; pachetul nu depinde de niciun pachet de protocol de rețea.
- Deținere liniară a mânerelor: `close` consumă mânerul și așteaptă închiderea asincronă la nivelul driverului; distrugerea eliberează sincron mânerul în firul apelant, prin `file_drop`, fără alocare și fără dependență de executor.

## Dispoziția fișierelor

- `src/error.rs`: ramurile `Io`, `InvalidSectorSize` și `DriverMismatch` ale `FsError`, aliasul `Result` și convertirea către `std::io::Error`.
- `src/opt.rs`: constructor în lanț pentru `OpenOpt`, acoperind citire/scriere, creare, creare exclusivă, trunchiere, adăugare, scriere directă, fără cache și biți de permisiuni.
- `src/file.rs`: deschiderea, transferurile la poziție fixă, citirea cu completare și scrierea cu golire, sincronizarea, trunchierea, rezervarea, indicațiile, metadatele și închiderea pentru `File`.
- `src/op.rs`: funcții libere pentru citire/scriere de fișiere întregi și administrarea directorilor, primind driver și cale.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` și `DEFAULT_MAX_INFLIGHT_COST`, limitează bytes în tranzit pe categorie de I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` și `FileBufWriter`, buclele partajate de reîncercare la întrerupere și de stocare intermediară.
- `src/ext.rs`: operații extinse sub trăsătura `ext`, inclusiv timestamp-uri, inode, lock pe intervale și link-uri hard, link-uri simbolice.
- `src/watch.rs`: `FileWatch` sub trăsătura `watch`, restrânge supravegherea directorului la un singur nume de fișier.
- `src/send_file.rs`: `send_file` și `send_file_fallback`.
- `examples/fs_direct.rs`: demonstrație completă de scriere nepufizată a fragmentelor cu lungime impară, urmată de recitire și verificare prin cititorul din piscină.

## Utilizare și interfață

Următorul exemplu complet, funcțional, corespunde fișierului `examples/fs_direct.rs`:

```rust
//! Scrie fragmente de lungime impară în fișiere fără buffer printr-un scriitor aliniat pe secitori, apoi le citește înapoi printr-un cititor poolizat.
//!
//! Backendul simulat păstrează întregul exemplu în memorie, astfel încât poate rula în orice mediu fără a atinge descriptori reali. Fiecare future este
//! condus de bucla mică de mai jos, fără a necesita un crate de executor.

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

/// Dimensiunile fragmentelor pasate scriitorului, niciuna aliniată pe secitori.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Directorul în care se scrie exemplul.
const DIR: &str = "/demo";

/// Interoghează `fut` între pașii buclei, îl conduce până la finalizare.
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
  // Înainte ca backendul să declare suport, backendul simulat refuză deschiderile fără buffer.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Fragmente de orice lungime, asamblate flux în secitori întregi.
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
  // Taie umplutura cu zero din ultimul secător înapoi la lungimea logică.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Cite înapoi o dată printr-un bloc poolizat, obținând exact acei octeți.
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

## Interfață

### Deschidere

Fiecare metodă a lui `OpenOpt` consumă și returnează constructorul; `open` împrumută constructorul pentru a finaliza deschiderea. `direct(true)` impune ca backend-ul să activeze nativ transferul nepufizat; dacă dispozitivul nu poate satisface cerința, deschiderea eșuează direct, în loc să se retragă discret în cache-ul de pagini — ramificația de degradare a apelantului este astfel întotdeauna accesibilă.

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

`raw_opt` extrage `hio_trait::OpenOpt` de bază, `driver` extrage driverul legat.

### Transfer la poziție fixă și administrare a stocării

`File::read_at` și `write_at` declanșează fiecare o singură transferare, returnând numărul efectiv de bytes și bufferul. `read_exact_at` și `write_all_at` rulează intern în buclă, fiecare iterație oferind aceleiași buffer doar porția încă neprocesată printr-o vizualizare, fără nicio copiere de bytes pe parcurs. `readv_at` și `writev_at` cer ca driverul să implementeze `FsExtDriver`, acceptă bufere scatter-gather și se invocă cu `&self`; `read_to_end(off, prealloc_max)` citește de la offset-ul dat până la finalul fișierului.

`sync_data`, `sync_barrier`, `sync_all` corespund a trei niveluri de persistență; `set_len` trunchiază sau extinde, `allocate` rezervă spațiu fără a prelungi fișierul, `advise` indică modelul de acces, `stat` citește metadatele, `close` consumă mânerul și așteaptă eliberarea; distrugerea îl returnează sincron prin `file_drop`; niciuna dintre cele două căi nu scurge descriptoare.

`File::open` deschide în mod read-only, `File::create` scrie și trunchiază, iar `File::from_raw` preia manegerul deja deschis de backend.

### Planificare I/O

`IoSched` limitează bytes în tranzit pe `IoClass` și `IoOpKind`; cererile care depășesc bugetul sunt suspendate, apoi eliberate după ce I/O-urile finalizate returnează cota.

- `new(max_inflight_cost)` și `with_default` creează planificatorul, `DEFAULT_MAX_INFLIGHT_COST` este 4 MiB.
- `acquire` returnează `IoPermitFut`; așteptând până la `IoPermit`, se poate iniția operația.
- `read_at`, `write_at`, `readv_at`, `writev_at` execută transferurile punctuale corespunzătoare în limitele permise; toate cele patru acceptă doar `&File<D>`, iar operațiile de citire și scriere la decalaje diferite pe același descriptor pot fi executate concurent; `readv_at` și `writev_at` necesită, de asemenea, `FsExtDriver`.
- `set_share`, `share`, `set_class_cfg` ajustează cota și parametrii de cost pentru fiecare categorie de I/O.

### Operații extinse

La activarea `ext`, `hio_fs::ext` oferă `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` și `unsafe fn from_raw`. Lock-urile pe intervale și operațiile de link cer `FsExtDriver`.

La activarea `watch`, `FileWatch::open` primește driver, cale și `WatchFilter`, `next` scrie evenimente de director într-un `Vec<DirEvent>` furnizat de apelant, `close` eliberează supravegherea.

### Scriere pe sectoare

`DirectBufWriter::new` folosește sectoare de 4 KB; `with_sector` acceptă orice putere a lui 2 nu mai mică decât 4 KB, iar valorile invalide returnează `FsError::InvalidSectorSize`.

`write` acceptă bucle de orice lungime; când un sector se completează, se scrie imediat pe disc. `flush` completează ultima porțiune, după care se poate continua scrierea; `close` completează, trunchiază la necesitate la lungimea scrisă și închide. În caz de eșec la scriere, sectorul rămâne stocat temporar intern; următoarea `write` sau `flush` reîncearcă mai întâi, iar apelantul nu trebuie să resubmită.

`flush_mode` alege modul de completare: `FlushMode::ZeroPad` face doar padding cu zero, iar `FlushMode::ReadModifyWrite` recite sectorul original, păstrând octeții deja stocați dincolo de finalul logic. `sync_on_flush` face ca fiecare scriere să meargă până la cache-ul de scriere al dispozitivului. `exact_len` egalează lungimea fișierului cu lungimea logică a datelor scrise, activ doar la padding cu zero — citire-modificare-scriere există tocmai pentru a păstra coada sectorului.

### I/O în flux prin piscină

`FileBufReader::new` folosește blocuri de 64 KB; `with_class` specifică `SizeClass`. `fill_buf` împrumută fereastra curentă, `consume` returnează prefixul, iar `read` și `read_exact` copiază direct în bufferul apelantului. Când fereastra este golită, bufferul se returnează imediat; `release_idle` returnează în piscină și ferestrele încă necitite complet, revenind offsetul fișierului la octeții necitiți, iar următoarea citire îi va obține din nou.

`FileBufWriter::new` și `with_class` au același mod de utilizare. `write_all` stochează temporar octeții într-un bloc din piscină; când blocul se completează, se trimite. `flush` trimite octeții rămași și returnează bufferul. O citire scurtă reia de la offsetul la care s-a oprit; `Interrupted` se reîncearcă intern, iar blocul de buffer nu este reimprumutat din cauza asta.

Pentru fișiere nepufizate, folosiți `DirectBufWriter`: scriitorul din piscină poate trimite la `flush` o lungime mai mică decât un sector.

### Transfer zero-copy de fișiere

`send_file` acceptă `AsDriverFile` și `AsDriverSock`; după ce verifică că ambele provin din același driver, inițiază transferuri la nivel de nucleu în buclă până când lungimea cerută este transmisă sau se atinge sfârșitul fișierului, returnând numărul de octeți efectivi transferați.

`send_file_fallback` este destinat transferurilor care expun doar `AsyncWriteRent`: împrumută blocuri de 64 KB din piscina de buffer, citind și scriind de fiecare dată; blocul se returnează după fiecare trimitere. Intervalul scriabil la fiecare citire se restrânge la intervalul cerut — driverul nu citește dincolo de acesta.

### Operații libere

`read` citește întreg fișierul, `write` suprascrie întreg fișierul, `metadata` citește metadatele căii; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` și `read_dir` corespund operațiilor de director cu același nume, iar `list_file_li` returnează doar numele fișierelor obișnuite din director.

## Detalii privind evaluarea performanței

${ ./bench/detail.md }
