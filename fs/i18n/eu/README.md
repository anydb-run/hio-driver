# hio_fs

hio-ren sistema fitxategi asinkronoaren geruza.

Irekera bakar, desplazamendu finkoko transferentzia-pare bat eta aske-eragitzearren multzo batez estaltzen ditu biltegiratze-motorrak diskoari egotzi ditzaketen behar guztiak: desplazamenduaren arabera irakurketa/idazketa, hiru mailako iraungarritasuna, espazioaren aurrez-aurrekoa, cacheko iradokizunak, direktorioen sortzea, izendatzea eta zerrendatzea.

Interfaze osoan ez dago inongo sistema-arautako kondizional-egokitze; deitura berdinak memoria-simulazioa gidatzeko ere balio du, eta kqueue, io_uring eta IOCP atzekoak ere.

Ireketa-aukerak gidatzaile bati lotzen zaizkio, eta zuzenean `File` itzultzen du. `File`-k desplazamendu finkoko mailegu-ezaugarria inplementatzen du; laguntzaile orokorrek gidatzaile mota zehatzak ez izendatu behar dute.

`DirectBufWriter`-k edozein luzerako tarte txikiak sektore osoetan konbinatzen ditu, buferik gabe irekitako fitxategietan idazteko. `FileBufReader` eta `FileBufWriter`-k bloke bat maileguan hartzen dute bufer-pilatik; esku-leihoa inaktiboa denean ez dute bufera okupatzen.

`send_file`-k kernel-transferentzia abiarazten du soilik fitxategia eta socket-ak gidatzaile bera dutenean; `send_file_fallback`-k sendfile ez duten atzekoentzat piletako transferentzia-berrikoa eskaintzen du.

Bide-argumentu guztiek bizitzaldi-berezia dute. Bizitzaldi-lurako bide lokalak edozein eragitzeari zuzenean eman zaiezkioke, gidatzailearen mailegua luzatu gabe.

`std` lehenetsita aktibatuta; `Path`/`OsString` interfaze errazak ematen ditu `std::io::Error`-ra bihurtzeko; dezaktibatuta, `no_std + alloc` eraikitzen da eta bideak `PathArg` bidez pasatzen dira. `ext` metadatu hedatuak, tarteko blokeoak, sakabanatutako/bildutako I/O eta lotura-akzioak gaitu, `watch` `FileWatch` gaitzen du; bienek `std` eskatzen dute.

## Errendimenduaren ebaluazioa

${ ./bench.md }

## Ezaugarri nuklearrak

- Gidatzailea da testuingurua: `OpenOpt::new(driver)` gidatzailea gogoratzen du, eta `open`-ek zuzenean `File` itzultzen du. `File`-k `AsyncReadAtRent`, `AsyncWriteAtRent` eta `AsDriverFile` inplementatzen ditu oraino; desplazamenduan irakurketa egiteak ez du kursorea aurrera eramaten, irakule anitzek esku-leiho bera partekatu dezakete.
- Hiru mailako sinkronizazioa: `sync_data`-k datuak soilik bustitzen ditu, `sync_barrier`-k metadatuak ere diskoan finkatzen ditu, eta `sync_all`-k gailuko idazketa-cachearen atik doa (macOS-n `F_FULLFSYNC` da).
- Sektoreen automatiko-konbinatzea: `DirectBufWriter`-k sektore-marratuko bufer barnean du; sektore osoa bete ahala berehala diskoan finkatzen da, eta `flush`-en `FlushMode`-ren arabera betetzen da azken blokea: zero-betetzea edo jatorrizko sektorea berriro irakurrita bere amaierako byteak gordetzen dira. Bide berroan ez dago pila-eskura.
- Piletako irakurketa-idazketa isurtzailea: `FileBufReader` eta `FileBufWriter` [BufPool](https://docs.rs/hio_buf)-etik eskaletan blokeak hartzen dituzte, hutsik dagoenean itzultzen dituzte, eta erabili gabeko eskurakerek ez dute memoria erabiltzen.
- Menpekotasun-bikoiak gabeko kopiatu gabe: `send_file`-k `SendFileDriver`, `AsDriverFile` eta `AsDriverSock` soilik baldintzatzen ditu; lehenik egiaztatzen du fitxategia eta socket-ak gidatzaile bera datozela, eta gero atekoari ematen dio `sendfile`, `SPLICE` edo `TransmitFile` abiarazteko; pake honek, beraz, ez du sare-protokolorik behar.
- Handlearen jabetza lineala: `close`-ek handlea kontsumitzen du eta kontrolatzailearen itxiera asinkronoaren zain egoten da; suntsiketan, berriz, `file_drop` bidez handlea deitzailearen harian sinkronikoki askatzen da, esleipenik gabe eta exekutzailearen mende egon gabe.

## Fitxategien antolaketa

- `src/error.rs`: `FsError`-ren `Io`, `InvalidSectorSize` eta `DriverMismatch` adarrak, `Result` aliasa eta `std::io::Error`-ra bihurtzea.
- `src/opt.rs`: `OpenOpt` kate-formako eraikitzailea, irakurketa/idazketa, sortzea, sortu-esklusiboa, moztzea, gehitzea, zuzenean idaztea, cache-a ez ezabatzea eta baimen-bitak estaltzen dituena.
- `src/file.rs`: `File`-ren irekiera, desplazamendu finkoko transferentziak, betetako irakurketa eta hutsatutako idazketa, sinkronizazioa, moztzea, aurrez-aurrekoa, iradokizunak, metadatuak eta itxiera.
- `src/op.rs`: fitxategi osoaren irakurketa/idazketa eta direktorio-kudeaketarako funtzio askeak; gidatzailea eta bidea jasoten dituzte.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` eta `DEFAULT_MAX_INFLIGHT_COST`, I/O motaren arabera bidelikatutako byte mugatzeko.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` eta `FileBufWriter`; partekatutako interruptzio-erruzi- eta biltegiratze-begizta.
- `src/ext.rs`: `ext` ezaugarpean, akzio hedatuak: orduz-puntuak, inodeak, tarteko blokeoak, lotura zorrotzak eta lotura sinbolikoak.
- `src/watch.rs`: `watch` ezaugarpean, `FileWatch`, direktorio-ikuskapena fitxategi-izen bakar batera mugatzen duena.
- `src/send_file.rs`: `send_file` eta `send_file_fallback`.
- `examples/fs_direct.rs`: buferik gabeko idazketa bidez luzera arraroako zatikiak idaztea eta gero piletako irakulearen bidez berriro irakurrita egiaztatzea, erakutsaldia osoa.

## Erabilera eta interfazea

Hona hemen `examples/fs_direct.rs`-ri dagokion adibide osoko eta egiteko:

```rust
//! Sectorrekin lerrokatutako idazle bidez luzeera bakoitiko zatiketak tamponerik gabeko fitxategi batean idazten dira, eta gero piletako irakurle bidez itzuli-irakurri.
//!
//! Simulatutako atzeak adibide osoa memorian gordetzen du; beraz, deskribadore errealekin jokatu gabe ingurune edozeinetan exekuta daiteke. Futur bakoitzak
//! beheko begizta txikiak gidatzen du; exekutatzaile cratea ez da beharrezkoa.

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

/// Idazleari ematen diren zatiketen tamainak, guztiak sectorrekin lerrokatu gabeak.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Adibidea idazten duen direktorioa.
const DIR: &str = "/demo";

/// Begiztako urratzen artean `fut`-ri poll egin, osatu arte gidatuz.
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
  // Atzeak eustea adierazi aurretik, simulatutako atzek tamponerik gabeko irekierak baztertzen ditu.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Luzeera edozeingo zatiketak, isurtzen dira sector osoetan konposatzeko.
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
  // Azken sectoraren zero-beteera luze logikoera moztu.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Pool-eko bloke bat bidez irakurri eta itzuli, zehazki byte horiek lortuz.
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

## Interfazea

### Irekiera

`OpenOpt`-ren metodo bakoitzak eraikitzailea kontsumatu eta itzultzen du; `open`-k eraikitzailea maileguan hartzen du irekiera burutzeko. `direct(true)`-k atekoak buferik gabeko transferentzia jatorrizki aktibatzea eskatzen du; gailuak ezin badu bete, ireketa zuzenean huts egiten du, orri-cache-ra isilean itzuliko balitz bezala ez; deitzailearen beherakada-adarra, beraz, beti iragarria da.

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

`raw_opt`-k oinarrian dagoen `hio_trait::OpenOpt` ateratzen du, eta `driver`-rek lotutako gidaria ateratzen du.

### Desplazamendu finkoko transferentziak eta biltegiratze-kudeaketa

`File::read_at` eta `write_at` bakoitzak transferentzia bat abiarazten du eta benetako byte kopurua eta buffer-a itzultzen ditu. `read_exact_at` eta `write_all_at` barrualdeko ziklo batean, bakoitzak oraindik prozesatu gabeko zatia buffer beraren ikuspegi batera ematen du, byteak kopiatu gabe. `readv_at` eta `writev_at` `FsExtDriver` inplementatzea eskatzen dute, sakabanatutako/bildutako buffer-ak onartzen dituzte eta `&self` deietan; `read_to_end(off, prealloc_max)` zehaztutako offset-tik fitxategiaren amaierara irakasten du.

`sync_data`, `sync_barrier` eta `sync_all` iraunkortasunaren hiru mailei dagozkie; `set_len`-ek fitxategia moztu edo luzatzen du, `allocate`-ek lekua erreserbatzen du fitxategia luzatu gabe, `advise`-ek sarbide-eredua adierazten du, `stat`-ek metadatuak irakurtzen ditu, eta `close`-ek handlea kontsumitzen du eta askatzearen zain egoten da; suntsiketan, berriz, handlea `file_drop` bidez sinkronikoki itzultzen da, eta bi bideetako batean ere ez da deskriptorerik ihes egiten.

`File::open`-k irakurketa-soko moduan irekitzen du, `File::create`-k idazten eta mozten du, eta `File::from_raw`-k atekoak dagoeneko irekitako esku-leihoa hartzeko erabiltzen da.

### I/O programazioa

`IoSched` `IoClass` eta `IoOpKind` araberako bidelikatutako byte mugatzen ditu; aurrekoa gainditzen duten eskaerak lehenik gelditzen dira, osatutako I/O-k berriz kuota itzuli arte.

- `new(max_inflight_cost)` eta `with_default` programatzaileak sortzen dituzte; `DEFAULT_MAX_INFLIGHT_COST` 4 MiB da.
- `acquire` `IoPermitFut` itzultzen du; `IoPermit` lortu arte itxaroten du eta gero akzioa abiarazten du.
- `read_at`, `write_at`, `readv_at` eta `writev_at` funtzioek baimendutako barruan egiten dute dagokien desplazamendu finkoko transferentzia; lauak `&File<D>` bakarrik onartzen dute, eta fitxategi-atzapil berean desplazamendu desberdinetako irakurketa- eta idazketa-eragiketak aldi berean egin daitezke. Gainera, `readv_at` eta `writev_at` funtzioek `FsExtDriver` behar dute.
- `set_share`, `share`, `set_class_cfg` I/O moten kuota eta kostu-parametroak doikatzen dituzte.

### Akzio hedatuak

`ext` gaituta, `hio_fs::ext`-k `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` eta `unsafe fn from_raw` ematen ditu. Tarteko blokeoak eta lotura-akzioek `FsExtDriver` eskatzen dute.

`watch` gaituta, `FileWatch::open` gidatzailea, bidea eta `WatchFilter` jaso; `next`-ek direktorio-gertaerak deitzaileak emandako `Vec<DirEvent>`-an idotzen ditu; `close`-k ikuskapena askatzen du.

### Sektorera idaztea

`DirectBufWriter::new` 4KB-eko sektoreak erabiltzen ditu; `with_sector`-k 4KB baino ez den 2ren berreketa edozein onartzen du, eta balio balitekoek `FsError::InvalidSectorSize` itzultzen dute.

`write`-k edozein luzerako tarteak onartzen ditu; sektore osoa bete ahala berehala diskoan finkatzen da. `flush`-k azken blokea betetzen du, eta gero jarraitu dezake idazten. `close`-k betetzen du, behar izanez mozten du idazketa-luzera eta ixten du. Idazketa hutsa bada, sektorea oraindik barnean dago, eta hurrengo `write` edo `flush`-ek lehenik berriro saiatzen du; deitzaileak ez du berrieno bidali behar.

`flush_mode`-k betetze-moda aukeratzen du: `FlushMode::ZeroPad`-k zero-betetzea soilik egiten du; `FlushMode::ReadModifyWrite`-k lehenik jatorrizko sektorea berriro irakurtzen du, logika-amaieratik aurrerako gordetako byteak gordetzen dituena. `sync_on_flush`-k idazketa-bideoro gailuko idazketa-cachearen artean eramaten du. `exact_len`-k fitxategiaren luzera logikoko idazketa-luzera bezala bermatzen du; soilik zero-betetzean balio du: irakurri-alderatu-idatzi modua sektorearen amaiera gordetzeko baliatzen da.

### Piletako irteera/sarrera

`FileBufReader::new` 64KB-ko blokeak erabiltzen ditu; `with_class`-k `SizeClass` adierazten du. `fill_buf`-k uneko leihoa maileguan ematen du, `consume`-k aurrainoa itzultzen du, eta `read` eta `read_exact`-k deitzailearen tartean zuzenean kopiatzen dute. Leihoa hutsa denean berehala itzultzen du bufera; `release_idle`-k oraindik hutsa ez den leihoa ere bufer-pilari itzultzen dio, eta fitxategiaren desplazamendua irakurri gabeko byte-era atzeratzen du, hurrengo irakurketak berriro lortzen dituzten bitartetan.

`FileBufWriter::new` eta `with_class` erabilerarekin berdinak dira. `write_all`-k byteak piletako blokeetan momentu-biraketan gordetzen ditu; beteta denean entregatzen da. `flush`-k geratzen diren byteak entregatzen eta bufera itzultzen ditu. Irakurketa laburra geldutako desplazamendutik jarraitzen du, eta `Interrupted` barruan berriro saiatzen da; bufer-blokea ez da berriro maileguan hartzen horregatik.

Buferik gabeko fitxategientzat `DirectBufWriter` erabili: piletako idazleak `flush`-ean sektore bat baino gutxiagoko luzera entregatu dezake.

### Kopiatu gabe fitxategia transmititzea

`send_file`-k `AsDriverFile` eta `AsDriverSock` onartzen ditu; biak gidatzaile bera direla egiaztatuta, kernel-transferentziak ziklokan abiarazten ditu, eskatutako luzera iritsi arte edo fitxategiaren amaiera izan arte, eta byte errealak itzultzen ditu.

`send_file_fallback`-k `AsyncWriteRent` soilik duten transferentziei zuzentzen da: 64KB-tan bufer-pilatik blokeak maileguan hartzen ditu, irakurri bezala idazten da, eta blokea entregatu ondoren itzultzen da. Irakurketa bakoitzeko idazketa-tartea eskatutako tartera estaltzen da; gidatzaileak ez du tarteari kanpotik irakurtzen.

### Aske-eragitzearak

`read`-k fitxategi osoa sartzen du, `write`-k fitxategi osoa ordezten du, `metadata`-k bidearen metadatuak irakurtzen ditu, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` eta `read_dir` izen bereko direktorio-eragitzearak dira, eta `list_file_li`-k direktorio azpiko fitxategi arruntak soilik zerrendatzen ditu.

## Errendimenduaren ebaluazioaren xehetasunak

${ ./bench/detail.md }
