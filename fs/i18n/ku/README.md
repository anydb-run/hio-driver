# hio_fs

Rêka sistema pelan a asînkron a hio.

Bi vekirinek, cotek veguhastina xalî û komek karîgeriya azad, hemû pêwîstiyên engine ya anbarê ji bo dîsku dipêkire: xwendin/nivîsîn bi offsetê, domandina sê astê, bêjîna cihê, pêşniyara keşê, çêkirina directory, navguhertin û lîsteya xwendinê.

Di hemû interface de tu kompîlasîyona şertî ya pergala perwerde nîne; heman bixwazin dikarin simulasyona bîr bikar bînin û her car backendên kqueue, io_uring û IOCP jî bixebitînin.

Vebijêrkên vekirinê girêdayî driver in û raster `File` vedigerînin. `File` traita rêza xalî dimeşîne; alîkarên giştî nikarîbin navê taybetî yê rêza driver binavbînin.

`DirectBufWriter` xalên piçûk ên her cureyê dirêjahiyê tevlihevkirî dike sektorên temam û li dosyayên ku bi awayê nabûfer vedibin dinivîse. `FileBufReader` û `FileBufWriter` her carê tenê yek ji keşa xwe dipirse; gava driver bêkar be, di keş de cih nayê xwe girtin.

`send_file` tenê gava dosya û socket heman driver di nava xwe de hebin veguhastina nûkerî dimeşîne; `send_file_fallback` ji bo backendên bê sendfile derbasbûna keşê peydakirî ye.

Hemû parametreyên rêyê xwedî jiyana serxwey in. Rêyên navxweyî yên jiyana kurt dikarin raster ji her karîgeriyek ve bên dayîn, bêyî ku bijîya driverê dirêj bikin.

Bi awayê xwe `std` tê bikaranîn, navberên gerdûnî yên `Path`/`OsString` û veguherîna bi `std::io::Error` peyda dike; piştî girtinê bi `no_std + alloc` avahî tê kirin, rê bi `PathArg` ve tê dayîn. `ext` metadata berfirehkirî, qeandina qadê, I/O belav û komkirî û operasyonên girêdanê vedike, `watch` jî `FileWatch` vedike; her du jî `std` hewce dikin.

## Nirxandina performansê

${ ./bench.md }

## Taybetmendiya bingehîn

- Driver wekî kontekt e: `OpenOpt::new(driver)` driverê bîranî, `open` raster `File` vedigerîne; `File` her carê `AsyncReadAtRent`, `AsyncWriteAtRent` û `AsDriverFile` dimeşîne, xwendina bi offsetê kurserê naguherîne, carinan xwendekar dikarin heman driver bi hev re bi kar bînin.
- Sê astên sync: `sync_data` tena datayan radije, `sync_barrier` metadata jî li dîsku dike, `sync_all` digihîje piştî keşa write-cacheyê ya deriyê (li macOS `F_FULLFSYNC` e).
- Xwedî-tevlihevkirina sektorê: `DirectBufWriter` di nav xwe de keşekê ku li ser sektorê ve hatiye hevkirin digire; gava sektor temam bixwe lê dike. Gava `flush` dike, li gorî `FlushMode` dawiya xalê temam dike—sifir-pelbûn, an xwendina sektorê ya berê ji bo parastina byteên dawiya wê. Li ser rêyê germ tu destpêka heap nîne.
- Xwendin û nivîsina herikî ya komkerî: `FileBufReader` û `FileBufWriter` ji [BufPool](https://docs.rs/hio_buf) bi hewce beşan distînin, dema vala bibin vedigerin, destûrên bêkar cihê bîranînê nagirin.
- Zero-copy bêyî girêdana çarçoveyî: `send_file` tena `SendFileDriver`, `AsDriverFile` û `AsDriverSock` sînor dike; berê kontrola ku dosya û socket ji heman driver in dimeşîne, paşê beşa backendê `sendfile`, `SPLICE` an `TransmitFile` xwe dide; ji ber vê yê pakêta me li ser tu pakêta protokola torê ve girêdayî nîne.
- Xweyîbûna xetî ya handle: `close` handle xerc dike û hêvî dike ku driver bi awayê asînkron ve bigire; rûxandin jî bi rêya `file_drop` li ser xêla dawîkar bi awayê sînhronî ve handle berda, alokasyona sifir, û li ser ajoker namîne.

## Rêkûpêka pelan

- `src/error.rs`: qatên `Io`, `InvalidSectorSize`, `DriverMismatch` yên `FsError`, navê din yê `Result` û guherandina bo `std::io::Error`.
- `src/opt.rs`: `OpenOpt` çêkerê zincîrî, ku xwendin/nivîsîn, çêkirin, çêkirina ekskluzîf, qutkirin, zêdekirin, dirêvandin, bê keş û bitên destûrê digire.
- `src/file.rs`: vekirina `File`, veguhastina xalî, xwendina pûç û nivîsina valakirî, sync, qutkirin, bêjîna cihê, pêşniya, metadata û girtin.
- `src/op.rs`: fonksiyonên azad ên xwendin/nivîsîna dosyaya temam û birêvebirina directory; driver û rêyê digire.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` û `DEFAULT_MAX_INFLIGHT_COST`, li gorî koma I/O baytên di rê de sînordar dike.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` û `FileBufWriter`, nûbûna birînê û xulafa paşvebirinê ya hevbeş.
- `src/ext.rs`: operasyonên berfirehkirî li binê taybetmendî `ext`, tê de demjimêr, inode, qeandina qadê û girêdanên sax, girêdanên sembolîk.
- `src/watch.rs`: `FileWatch` li binê taybetmendî `watch`, lêgerîna dîrektorêyê tenê li ser navkeveka yekî dadike.
- `src/send_file.rs`: `send_file` û `send_file_fallback`.
- `examples/fs_direct.rs`: nîşana temam a nivîsîna nabûfer a parçeyên neyartî, paşê xwendina vegerandinê bi xwendekara keşê ve kontrolkirî.

## Bikaranîn û Rûber

Mînak a temam a pêkanînê li jêr li gorî `examples/fs_direct.rs` e:

```rust
//! Bi nivîsereke li ser sektorê vehatî, beşên bi dirêjîya neyeksan ber dide pelê nebûferkirî, paşê bi xwendereke komkerî vegerîne.
//!
//! Dûvê sîmulasyonê tevahiya nimûneyê di bîranînê de diparêze, ji ber vê di her hawîrdorê de bêyî destxwestina nîşanderên rast derbas dibe. Her future ji hêla
//! xulafa biçûk a jêrîn tê meha kirin, crate-a executor nîne.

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

/// Mezinahiya beşên hatine dayîn nivîser, hemû ne li ser sektorê vehatî.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Peldara ku nimûne tê de nivîsîn.
const DIR: &str = "/demo";

/// Di navgavên xulafê de `fut` lê dipirsin, wê meha dike heta qencbûnê.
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
  // Beriya ku dûvê sîmulasyonê piştrastîya piştevaniyê bike, ew destpêkirina nebûferkirî red dike.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Beşên bi her dirêjahiyê, bi herikînê dike sektorên tevahî.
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
  // Vêrkirina sifir a sektorê dawî dibe dirêjahiya mantîkî.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Carekî bi yek beşa komkerî dixe nav xwe, tam ew byte-an digere.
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

## Interface

### Vekirin

Her rêya `OpenOpt` çêkerê xwe dide û vedigere; `open` bi bicihkirina çêkerî vekirinê temam dike. `direct(true)` ji backendê dixwaze veguhastina nabûferê xwedî bike; gava derî hewc nakaribin vekirin raster dibêje, ne bi bexteweyî keşa perreyê xwe dide, ji ber vê yê beşa derguhêzî ya xweparê raster digihîje.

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

`raw_opt` `hio_trait::OpenOpt` a jêrîn derdixe, `driver` ajandera girêdayî derdixe.

### Veguhastina xalî û birêvebirina anbarê

`File::read_at` û `write_at` her yek veguhestina yekî destpê dike, hejmara rastî ya baytan û pûfê vedigerîne. `read_exact_at` û `write_all_at` di nav xulana navxweyî de, her car tenê beşa ne-pêkhatî dide nêrîna heman pûfê, bi tenê bê kopyakirina baytan. `readv_at` û `writev_at` ji driver `FsExtDriver` hewce dikin, pûfên belav û komkirî qebûl dikin û bi `&self` tên dayîn; `read_to_end(off, prealloc_max)` ji offseta diyarkirî heta dawîya pelê dixwîne.

`sync_data`, `sync_barrier`, `sync_all` li gorî sê astên domîniyê ne; `set_len` qut dike an fireh dike, `allocate` cihê parastî ye lê parçeyê dirêj nake, `advise` modên gihîştinê nîşan dike, `stat` metadata dixwîne, `close` handle xerc dike û hêvî dike rake; nixumandin jî bi rêya `file_drop` bi awayê sînhronî ve vedigere, tu rêyek jî descriptor lê naqewime.

`File::open` bi awayê tena-xwendinê vedike; `File::create` dinivîse û qut dike; `File::from_raw` drivera ku backend jê berê vekiye digire.

### Rêkxistineya I/O

`IoSched` li gorî `IoClass` û `IoOpKind` baytên di rê de sînordar dike, daxwazên derketî budceyê pêş de têne rawestandin, piştî veguherandina baytan ji I/O-ên temamkirî destûr didin.

- `new(max_inflight_cost)` û `with_default` scheduler ava dike, `DEFAULT_MAX_INFLIGHT_COST` 4 MiB e.
- `acquire` `IoPermitFut` vedigerîne, piştî şertê `IoPermit` pêkhatinê operasyon tê destpêkirin.
- `read_at`、`write_at`、`readv_at`、`writev_at` di çarçoveya destûrê de veguhastinên xalî yên têkildar pêk tînin; her çar tenê `&File<D>` qebûl dikin, û xwendin û nivîsandina bi ofsetên cuda li ser heman handle dikarin bi awayekî hevdem pêk bên; `readv_at` û `writev_at` herwiha `FsExtDriver` dixwazin.
- `set_share`, `share`, `set_class_cfg` beşa û parametreyên lêçûnê ji bo her koma I/O guhêrînin.

### Operasyonên Berfirehkirî

Piştî vekirina `ext`, `hio_fs::ext` `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` û `unsafe fn from_raw` peyda dike. Qeandina qadê û operasyonên girêdanê `FsExtDriver` hewce dikin.

Piştî vekirina `watch`, `FileWatch::open` driver, rê û `WatchFilter` qebûl dike, `next` bûyerên dîrektorêyê li `Vec<DirEvent>` a ji alîkar ve hatî dayîn dinivîse, `close` lêgerînê berdana dide.

### Nivîsîna sektorê

`DirectBufWriter::new` sektora 4KB bikar tîne; `with_sector` her hêza 2 ya ji 4KB mezintir qebûl dike, nirxa ne-asayî `FsError::InvalidSectorSize` vedigerîne.

`write` xalekê bi her dirêjahiya qebûl dike; gava sektor temam dibe lê dike. `flush` dawiya xalê temam dike; pişta vê dikare bide nivîsîn. `close` temam dike, li gorî dirêjahiya nivîsînê qut dike û digire. Gava nivîsîn serkevtin nabe, ew sektor di nav xwe de dimîne; carina `write` an `flush` berê xwe dadike, xwepar nake ku ji nû ve xwe bike.

`flush_mode` awayê temamkirinê hilbijêre: `FlushMode::ZeroPad` tena sifir-pelbûn dike; `FlushMode::ReadModifyWrite` berê sektorê xwe dixwîne û byteên piştî dawiya lojîkî diparêze. `sync_on_flush` her lêkirin digihîje keşa write-cacheyê ya deriyê. `exact_len` dirêjahiya dosyayê wekî dirêjahiya nivîsîna lojîkî dike; tena li ser sifir-pelbûnê çalak e—xwendin-veguherîn-çapkirin ji bo parastina dawiya sektorê ye.

### Xwendin/nivîsîna herkarî ya keş

`FileBufReader::new` xaleke 64KB bikar tîne; `with_class` `SizeClass` diyar dike. `fill_buf` pencereya niha dike, `consume` pêşxanê vedigere, `read` û `read_exact` raster dike xweparê xalê ve. Gava pencere vala bibe raster keşê vedigere; `release_idle` pencereya ku nemaye jî dike ve keşa xwe ve, û offseta dosyayê vedigere byteên nexwendî—carina xwendin dîsa digihîje wan.

`FileBufWriter::new` û `with_class` wekî heman awayî têne bikaranîn. `write_all` bytean dike xalekê keşê; gava temam bibe xwe dide. `flush` byteên mayî xwe dide û keşê vedigere. Xwendina kurt ji offsetê rawestandî xwe didome; `Interrupted` di nav xwe de xwe dadike, xalekê keşê ji ber vê venapirse.

Li ser dosyayên nabûfer `DirectBufWriter` bikar bînin: nivîskarê keşê di `flush` de dibe ku tena dirêjahiyek ji sektorê kêmtir xwe bide.

### Veguhastina dosyayê ya zero-copy

`send_file` `AsDriverFile` û `AsDriverSock` qebûl dike; piştî kontrola ku her du ji heman driver in, veguhastina nûkerî xwe dide heya dirêjahiya xwestinê bigihîje an dawiya dosyayê bigihîje; byteên rastî veguhastinê vedigerîne.

`send_file_fallback` ji bo veguhastinên tena `AsyncWriteRent` e: bi 64KB ji keşê xwestinê xwe dike, xwendiye nivîsîn dike; xalek di her xwedarînê de vedigere. Her carê xwendina destûrkirî nêzîka xwestinê tê sînor kirin; driver ji derveyî wê naxwîne.

### Karîgeriyên azad

`read` dosyaya temam dixwîne, `write` dosyaya temam vediqere, `metadata` metadata ya rêyê dixwîne; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` û `read_dir` li carî directory-yên heman navê in; `list_file_li` tena navê dosyayên asayî yên di directory de vedigerîne.

## Hûrguliyên nirxandina performansê

${ ./bench/detail.md }
