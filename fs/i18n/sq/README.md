# hio_fs

Shtresa e sistemit të skedarëve asinkrone të hio.

Me një hapje, një çift transferimesh fikse dhe një grup veprimesh të lira, ajo mbulon kërkesat e plotë të motorit të ruajtjes për disk: lexim dhe shkrim sipas ofsetit, tre nivele persistence, rezervim hapësire, këshillë keshi, krijim direktorësesh, ndryshim emri dhe listim.

Në gjithë ndërfaces nuk ka asnjë kompilim kushtor sipas OS; e njëjta thirrje mund të udhëzojë si simulimin në memorie, ashtu edhe backend-et kqueue, io_uring dhe IOCP.

Opsionet e hapjesit lidhen me një driver dhe kthejnë drejtëpërdrejt `File`. `File` zbaton vetinë e qirasë fikse; ndihmësit e përgjithshëm nuk kanë nevojë të specifikojnë llojin konkret të driverit.

`DirectBufWriter` bashkon copëza me gjatësi të ndryshme në sektorë të plotë, të shkrueshen në skedarë të hapur me transferim pa bufer. `FileBufReader` dhe `FileBufWriter` huazojnë në çdo rast vetëm një bllok nga puçi i buferëve; kur doreza nuk është aktive, nuk zetet më bufer.

`send_file` aktivizon transferim bërthame vetëm kur skedari dhe soketi përbëjnë të njëjtin driver; `send_file_fallback` ofron transitim të puçizuar për backend-et pa sendfile.

Të gjitha argumentet e shtegut kanë cikël të jetës të pavarur. Shtegat lokalë me jetëzgjatje të shkurter mund t'u dorëzohen çdo veprimi pa e zgjatuar huazimin e driverit.

Njësia `std` është e aktivizuar parazgjedhësisht, ofron ndërfaqe të rehatshme `Path`/`OsString` dhe konvertim me `std::io::Error`; kur mbyllet, ndërtet me `no_std + alloc`, shtegët hyjnë përmes `PathArg`. `ext` aktivizon metadaten e zgjeruar, kyçet e intervalit, I/O të shpërndarë-përgritur dhe operacione lidhjesh; `watch` aktivizon `FileWatch`; të dyja kërkojnë `std`.

## Vlerësimi i performancës

${ ./bench.md }

## Karakteristika kryesore

- Driveri është konteksti: `OpenOpt::new(driver)` kujton driverin, `open` kthen drejtëpërdrejt `File`; `File` zbaton njëkohësisht `AsyncReadAtRent`, `AsyncWriteAtRent` dhe `AsDriverFile`; leximi sipas ofsetit nuk shtyn kursorin, dhe lexuesit e shumtë mund të ndajnë të njëjtën dorezë.
- Tre nivele sinxhnizimi: `sync_data` fshin vetëm të dhënat, `sync_barrier` shkruan në disk së bashku me metadatenë, `sync_all` shkon përtej keshit të shkrimit të pajisjes (në macOS është `F_FULLFSYNC`).
- Bashkim automatik i sektorëve: `DirectBufWriter` mban brenda një bufer të ngjitur me sektor; kur plotësohet një sektor i plotë, shkruhet menjëherë në disk. `flush` plotëson bllokun e fundët sipas `FlushMode` — mbushje me zero, ose lexim i pasqyrës së sektorit origjinal për të ruajtur byte-at e fundit të tij. Në shtegun e nxehtë nuk ka asnjë alokim në grumb.
- Lexim/shkrim rrjedhës me rezervuar: `FileBufReader` dhe `FileBufWriter` marrin blloqe sipas nevojës nga [BufPool](https://docs.rs/hio_buf), i kthehen menjëherë kur zbrazen, dorezat e papërdorura nuk zënë memorie.
- Zero-copy pa varësi kryzore: `send_file` kufizohet vetëm me `SendFileDriver`, `AsDriverFile` dhe `AsDriverSock`; verifikon fillimisht se skedari dhe soketi vijnë nga i njëjti driver, pastaj ia dorëzon backend-it për të aktivizuar `sendfile`, `SPLICE` ose `TransmitFile`; paketa prandaj nuk varas asnjë paketë protokoll rrjeti.
- Pronësia lineare e dorezës: `close` konsumon dorezën dhe pret që drajveri ta mbyllë në mënyrë asinkrone; destruktori, nëpërmjet `file_drop`, e liron dorezën sinkronikisht në fijen thirrëse, me zero alokime dhe pa u varur nga ekzekutori.

## Vendosja e skedarëve

- `src/error.rs`: degat `Io`, `InvalidSectorSize`, `DriverMismatch` të `FsError`, alias-i `Result` dhe konvertimi në `std::io::Error`.
- `src/opt.rs`: ndërtuesi zinxhi `OpenOpt`, që mbulon lexim/shkrim, krijim, krijim ekskluziv, prerje, shtim, shkrim i drejtpërdrejtë, pa kesh dhe bita e lejeve.
- `src/file.rs`: hapja e `File`, transferime fikse, lexim me mbushje dhe shkrim me boshetim, sinxhnizim, prerje, rezervim, këshillë, metadatenë dhe mbyllje.
- `src/op.rs`: funksione të lira për lexim/shkrim të skedarit të tërë dhe administrim direktorësesh; marrin driver dhe shteg.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` dhe `DEFAULT_MAX_INFLIGHT_COST`; kufizon bajtet në tranzit sipas kategorive të I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` dhe `FileBufWriter`, cikli i përbashkët i riprovojës së ndërprerjes dhe stërvitjes.
- `src/ext.rs`: operacionet e zgjeruara nën vetinë `ext`, përfshirë heshet kohore, inode, kyçet e intervalit dhe lidhjet e forta, lidhjet e simboleve.
- `src/watch.rs`: `FileWatch` nën vetinë `watch`; ngushton vëzhgimin e directory-t te një emër faqeje i vetëm.
- `src/send_file.rs`: `send_file` dhe `send_file_fallback`.
- `examples/fs_direct.rs`: demonstrim i plotë: shkrim pa bufer i fragmenteve me gjatësi jo-të plotë, pastaj lexim përmes lexuesit të puçizuar për verifikim.

## Përdorimi dhe interfaqet

Shembulli i mëposhtëm, i plotë dhe i ekzekutueshëm, korrespondon me `examples/fs_direct.rs`:

```rust
//! Shkruan copa me gjatësi te çuditë në një skedar pa buffer duke përdorur shkruesin e përputhur me sektor, pastaj i lexon përsëri me lexuesin me rezervuar.
//!
//! Backend i simuluar mban të gjithë shembullin në memorie, kështu që mund të ekzekutohet në çdo mjedis pa prekur përshkrues të vërtetë. Çdo future drejtohet nga
//! cikli i vogël më poshtë, pa pasur nevojë për një crate ekzekutori.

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

/// Madhësitë e copave që i jepejmë shkruesit, asnjëra e përputhur me sektor.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Drektoria ku shembulli shkruan.
const DIR: &str = "/demo";

/// Pyet periodikisht `fut` midis hapve të ciklit, duke ta shtyrë deri në përfundim.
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
  // Para se backend të deklarojë mbështetjen, backend i simuluar refuzon hapjen pa buffer.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Copa me gjatësi të çfarëdo, bashkohen në rrjedhë në sektorë të plotë.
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
  // Prish mbushjen me zero të sektorit të fundit kthehtas gjatësinë logjike.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Lexohet përsëri një herë me një bllok rezervuari, duke marrë pikërisht ato copa.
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

## Ndërfaqja

### Hapja

Çdo metodë e `OpenOpt` konsumon dhe kthen ndërtuesin; `open` huazon ndërtuesin për të përfunduar hapjen. `direct(true)` kërkon nga backend-i të aktivizojë natyrshëm transferimin pa bufer; nëse pajisja nuk e mbështon, hapja dështon direkt në vend që të kthehet qetësisht te keshi faqesh — degja e degradimit te thirrësi prandaj është gjithmonë e arritshme.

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

`raw_opt` merr `hio_trait::OpenOpt` bazës, `driver` merr driverin e lidhur.

### Transferime fikse dhe menaxhim i ruajtjes

`File::read_at` dhe `write_at` secila nisin një transferim dhe kthejnë numrin e vërtetë të bajteve me buferin. `read_exact_at` dhe `write_all_at` kryejnë cikël intern; secilën herë japin vetëm segmentin e pandezgjeghur te pamja e të njëjtës bufere, pa kopjuar asnjë byte. `readv_at` dhe `writev_at` kërkojnë që driveri të zbatojë `FsExtDriver`, pranojnë bufere të shpërndara-përgritura dhe thirrje me `&self`; `read_to_end(off, prealloc_max)` lexon nga ofshimi i caktuar deri në fund të faqes.

`sync_data`, `sync_barrier` dhe `sync_all` korrespondojnë me tre nivele qëndrueshmërie; `set_len` cungon ose zgjeron skedarin, `allocate` rezervon hapësirë pa e zgjatur atë, `advise` jep një sugjerim për modelin e aksesit, `stat` lexon metadatat, ndërsa `close` konsumon dorezën dhe pret lirimin e saj; destruktori e kthen atë sinkronikisht përmes `file_drop`, dhe në asnjërën nga këto dy rrugë nuk ka rrjedhje përshkruesish.

`File::open` hap vetëm për lexim, `File::create` shkrueen dhe pruan, `File::from_raw` merr dorezën që backend-i e ka hapur tashmë.

### Orkestrimi i I/O

`IoSched` kufizon bajtet në tranzit sipas `IoClass` dhe `IoOpKind`; kërkesat që tejkalojnë buxhetin pezullohen fillimisht, derisa I/O e përfunduar të rikthejë kotën, pastaj lirohen.

- `new(max_inflight_cost)` dhe `with_default` krijojnë orkestruesin; `DEFAULT_MAX_INFLIGHT_COST` është 4 MiB.
- `acquire` kthen `IoPermitFut`; pasi të pritet për `IoPermit`, operacioni mund të niset.
- `read_at`, `write_at`, `readv_at` dhe `writev_at` ekzekutojnë transmetimin përkatës me zhvendosje brenda lejes; të katërta pranojnë vetëm `&File<D>`, ndërsa leximet dhe shkrimet me zhvendosje të ndryshme mbi të njëjtin dorezë mund të kryhen në mënyrë konkorrente; `readv_at` dhe `writev_at` kërkojnë gjithashtu `FsExtDriver`.
- `set_share`, `share`, `set_class_cfg` rregullojnë pjesët dhe parametrat e kostos për secilën kategori I/O.

### Operacionet e zgjeruara

Me `ext` të aktivizuar, `hio_fs::ext` ofron `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` dhe `unsafe fn from_raw`. Kyçet e intervalit dhe operacionet e lidhjeve kërkojnë `FsExtDriver`.

Me `watch` të aktivizuar, `FileWatch::open` pranon driverin, shtegun dhe `WatchFilter`; `next` shfaq ngjarjet e directory-t te `Vec<DirEvent>` që ofron thirrësi, `close` liro vëzhgimin.

### Shkrim me sektorë

`DirectBufWriter::new` përdor sektorë 4KB; `with_sector` prançon çdo fuqi të 2-të jo më të vogël se 4KB; vlerat e paligjshme kthejnë `FsError::InvalidSectorSize`.

`write` pranon copëza me gjatësi të çdo madhësie; kur plotësohet një sektor i plotë, shkruhet menjëherë në disk; `flush` plotëson bllokun e fundit, pas të cilit mund të vazhdohet shkrimi; `close` plotëson, pruan sipas nevojës te gjatësia e shkrirë dhe mbyll. Nëse shkrimi dështon, sektori mbetet përkohësisht brenda; `write` ose `flush` i ardhshëm do ta riprovojë fillimisht — thirrësi nuk ka nevojë ta paraqesë përsëri.

`flush_mode` zgjedh mënyrën e plotësimit: `FlushMode::ZeroPad` bën vetëm mbushje me zero; `FlushMode::ReadModifyWrite` lexon fillimisht sektorin origjinal, duke ruajtur byte-at e ruajtura pas fundit logjik. `sync_on_flush` bën që çdo shkruarje në disk të shkojë te keshi i shkrimit të pajisjes. `exact_len` bën gjatësinë e skedarit të barabartë me gjatësinë logjike të shkrirjes, vlen vetëm me mbushjen me zero — lexo-shndërro-shkruaj ekziston pikërisht për të ruajtur fundin e sektorit.

### Lexim/shkrim me rrjedhje të puçizuar

`FileBufReader::new` përdor blloqe 64KB; `with_class` specifikon `SizeClass`. `fill_buf` huazon dritaren aktuale, `consume` kthen parafiksën, `read` dhe `read_exact` kopiojnë direkt te copëza e thirrësit. Kur dritarja zboshohet, buferi kthehet menjëherë; `release_idle` kthen edhe dritaren jo të boshëtuar te puçi i buferëve dhe tërheq ofsetin e skedarit te byte-at e pa lexuar, të cilat do të merren përsëri te leximi tjetër.

`FileBufWriter::new` dhe `with_class` përdoren njësoj. `write_all` i ruaj provizor byte-at në bllokun e puçit; kur plotësohet, i dorëzon; `flush` dorëzon byte-at e mbetura dhe kthen buferin. Leximet e shkurtra vazhdojnë nga ofseti ku u ndalën; `Interrupted` riprovohet mbrapsht, dhe blloqi i buferit nuk huazohet përsëri.

Për skedarë pa bufer, përdorni `DirectBufWriter`: shkruesit e puçizuar gjatë `flush` mund të dorëzojnë gjatësi më të vogël se një sektor.

### Transfere skedarish pa kopje

`send_file` pranon `AsDriverFile` dhe `AsDriverSock`; pas verifikimit se të dyja përbëjnë të njëjtin driver, aktivizon në mënyrë ciclike transferim bërthame deri sa të dërgohet gjatësia e kërkuar ose të takohet fundi i skedarit, duke kthyer numrin e vërtetë të byte-ave të transferuara.

`send_file_fallback` drejtohet te transferimet që kanë vetëm `AsyncWriteRent`: huazon blloqe 64KB nga puçi i buferëve, lexon dhe shkruar menjëherë, blloqi kthehet pas çdo dorëzimi. Gama e shkrueshme e çdo leximi ngushtohet te intervali i kërkuar; driveri nuk lexon jashtë tij.

### Veprime të lira

`read` lexon tërë skedarin, `write` e mbulon tërë skedarin, `metadata` lexon metadatenë e shtegut, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` dhe `read_dir` përkat veprimet me të njëjtin emër të direktorësve, `list_file_li` kthen vetëm emrat e skedarëve të rregullt nën një direktorë.

## Detajet e vlerësimit të performancës

${ ./bench/detail.md }
