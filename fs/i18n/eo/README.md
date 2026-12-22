# hio_fs

La asinkrona dosiersistemo-kampo de hio.

Per unu malfermo, para fiksaj translokoj kaj aro da liberaj operacioj, ĝi kovras ĉiujn postulojn de la stokadmotoro al la disko: legado kaj skribado laŭ ŝovetoj, tri daŭrigivo-niveloj, spaco-reservo, kasko-avizoj, direktorio-kreado, renomado kaj listo.

La tuta interfaco enhavas neniun operacisisteman kondiĉan kompilon; la sama alvoko povas stimuli memortan simulon kaj ankaŭ kqueue, io_uring kaj IOCP fonojn.

La malfermo-opsioj estas ligitaj al certa kondukilo kaj revas `File`n rekte. `File` plenumas la fiksan leas-trajton; ĝeneralaj helpiloj ne bezonas nomi konkretan kondukilan tipon.

`DirectBufWriter` kunmetas arbitre longajn malgrandajn trankontojn en plenajn sekciojn, skribante en dosieron malfermitan per senbufera metodo. `FileBufReader` kaj `FileBufWriter` ĉiufoje prenas de la kaska pulto nur unu blokon; ĉu la premo ne plu estas uzata, ĝi ne plu okupas la kaskon.

`send_file` komencas kernan translokion nur se la dosiero kaj la socketo apartenas al la sama kondukilo; `send_file_fallback` provizas pultan retranson por fonoj sen sendfile.

Ĉiu voja argumento havas sian propran sendependan vivodaŭron. Lokaj vojoj kun mallonga vivodaŭro povas rekte transdoniĝi al iu ajn operacio, sen devigo etendi la prenaron de la kondukilo.

Per defakto `std` estas ebligita, kaj provizas komfortajn interfacojn de `Path`/`OsString` kun reciproka interkonvertiĝo al `std::io::Error`; post malŝaltado oni kompilas per `no_std + alloc`, kaj vojoj transdonas la `PathArg`. `ext` ŝaltas etenditajn metadatumojn, intervalajn ŝlosilojn, disig-aglomajn I/O-operadojn kaj ligoperadojn; `watch` ŝaltas `FileWatch`; ambaŭ postulas `std`.

## Rendimeco-pruvo

${ ./bench.md }

## Kernaj trajtoj

- La kondukilo estas la kunteksto: `OpenOpt::new(driver)` memoras la kondukilon, `open` revas `File`n rekte; `File` samtempe plenumas `AsyncReadAtRent`, `AsyncWriteAtRent` kaj `AsDriverFile`; legado laŭ ŝoveto ne antaŭenigas la kursoron, kaj pluraj legantoj povas dividi saman premon.
- Tri daŭrigivo-niveloj: `sync_data` nur elverŝas datenojn; `sync_barrier` skribas ankaŭ metadatumojn al la disko; `sync_all` iras ĝis post la skribkasko de la aparato (sur macOS tio estas `F_FULLFSYNC`).
- Aŭtomata sekciuma kunmeto: `DirectBufWriter` interne tenas sekciume kongruan buferon; tute pleniĝinta sekciesto tuj skribas al la disko. Dum `flush`, la lasta bloko kompletas laŭ `FlushMode` — nulplenigo aŭ relado de la origina sekciesto por konservi ĝiajn finajn bytojn. Sur la varmpado ne estas stakaj alokoj.
- Pooligita flua legado kaj skribo: `FileBufReader` kaj `FileBufWriter` pruntas blokojn el [BufPool](https://docs.rs/hio_buf) laŭ bezono, revenigas ilin kiam malplenigitaj; inaktivaj maniroj ne okupas memoron.
- Nulkopia sen krucdependeco: `send_file` limas nur `SendFileDriver`, `AsDriverFile` kaj `AsDriverSock`; ĝi unue kontrolas, ke la dosiero kaj socketo venas de la sama kondukilo, poste la fona sistemo trairas `sendfile`, `SPLICE` aŭ `TransmitFile`; tiu pakaĵo do ne dependas de iu ajn retprotokola pakaĵo.
- Lineara posedaĵo de la manpoŝo: `close` konsumas la manpoŝon kaj atendas asinkronan fermadon de la ŝofilo; la destrukto per `file_drop` sinkrone liberigas la manpoŝon en la vokanta fadeno, nula allokado, nek dependas de plenumilo.

## Dosierdispozicio

- `src/error.rs`：la branĉoj `Io`, `InvalidSectorSize`, `DriverMismatch` de `FsError`, la kromnomo `Result` kaj la konvertado al `std::io::Error`.
- `src/opt.rs`: ĉena konstruilo de `OpenOpt`, kovranta legado/skribado, kreado, ekskluziva kreado, trankoto, aldono, rekta skribo, senkasko kaj permesbitoj.
- `src/file.rs`: malfermo, fiksaj translokoj, plenigo-legado kaj malplenigo-skribado, sinkronigo, trankoto, reservo, avizo, metadatumoj kaj fermo de `File`.
- `src/op.rs`: liberaj funkcioj por tuta-dosiera legado kaj skribado kaj direktorio-administrado, ricevanta kondukilon kaj vojon.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` kaj `DEFAULT_MAX_INFLIGHT_COST`, limas bajtojn en transiro laŭ I/O-kategorioj.
- `src/buf_io/`：`DirectBufWriter`, `FlushMode`, `FileBufReader` kaj `FileBufWriter`, la komuna interromporeprovo kaj provizora cirklo.
- `src/ext.rs`: etenditaj operadoj sub la eco `ext`, inkluzive horstampusojn, inodojn, intervalajn ŝlosilojn kaj malfortajn ligilojn, simbolojn.
- `src/watch.rs`: `FileWatch` sub la eco `watch`, kiu mallarĝigas la direktorian observon al unu dosiernomo.
- `src/send_file.rs`: `send_file` kaj `send_file_fallback`.
- `examples/fs_direct.rs`: plena demostro de senbufera skribo de nepara-fragmentoj, poste religado kaj kontrolo per pultaj leganto.

## Uzado kaj interfaco

La sekvanta plena, rulsebla ekzemplo kongruas kun `examples/fs_direct.rs`:

```rust
//! Per sektore kongrua skribilo verki pecojn de nepara longo en nebulecan dosieron, poste per pooligita legilo ilin redoni.
//!
//! La imita fono tenas la tutan ekzemplon en memoro, do funkcias en iu ajn medio sen tuŝi verajn priskribojn. Ĉiu futuro estas
//! la suba eta cirklo, neniu ekzektila krate bezonata.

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

/// La grandecoj de pecoj donitaj al la skribilo, ĉiuj ne sektore kongruaj.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// La direktorio, en kiu la ekzemplo skribas.
const DIR: &str = "/demo";

/// Inter la paŝoj de la cirklo, demandu `fut`, ŝovu ĝin ĝis plenumiĝo.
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
  // Antaŭ ol la fono deklaras subtenon, la imita fono rifuzos nebulan malfermon.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Pecoj de ajna longo, flue kunmetitaj al plenaj sektoroj.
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
  // Alklipu la nulplenigon de la lasta sektoro al la logika longo.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Unufoje per unu pool-bloko legi reen, akvaj precize tiujn bajtojn.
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

## Interfaco

### Malfermo

Ĉiu metodo de `OpenOpt` konsumas kaj revas la konstruilon; `open` prenas la konstruilon por kompletigi la malfermon. `direct(true)` postulas, ke la fona sistemo nacie enŝaltu senbujan translokion; kiam la aparato ne povas plenumi ĝin, la malfermo simple malsukcesas anstataŭ sekrete reveri al paĝkasko, do la degrada branĉo de la alvokanto estas ĉiam atingebla.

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

`raw_opt` elprenas la bazan `hio_trait::OpenOpt`, `driver` elprenas la ligitan ŝofilon.

### Fiksaj translokoj kaj stokadministrado

`File::read_at` kaj `write_at` ĉiu lanĉas unu transdonon kaj revenigas la rean bajtnombron kaj kushjonon. `read_exact_at` kaj `write_all_at` cirklas interne; ĉe ĉiu iteracio nur la neeplaborita segmento transdonas al vido de la sama kushjono, sen iu ajn bajta kopiado tra la tuta proceso. `readv_at` kaj `writev_at` postulas ke la ŝoforo faru `FsExtDriver`, akceptas disig-aglomajn kushjonojn kaj vokas per `&self`; `read_to_end(off, prealloc_max)` legas de la donita deplikiĝo ĝis la dosiera fino.

`sync_data`, `sync_barrier`, `sync_all` kongruas kun tri niveloj da daŭreco; `set_len` trankas aŭ etendas, `allocate` rezervas spacon sen etendi la dosieron, `advise` konsilas pri la alira reĝimo, `stat` legas metadatumojn, `close` konsumas la poŝon kaj atendas liberigon; la disfaktigado per `file_drop` sinkone revenigas, ambaŭ vojoj ne perdas priskribojn.

`File::open` malfermas en nurlegebla reĝimo; `File::create` skribas kaj trunkas; `File::from_raw` prenas la de la fona sistemo jam malfermitan premon.

### I/O disponego

`IoSched` limas bajtojn en transiro laŭ `IoClass` kaj `IoOpKind`; petoj, kiuj superas la budĵeton, unue suspendiĝas kaj permesatas nur post kiam plenumitaj I/O-operadoj revenigas sian kvoton.

- `new(max_inflight_cost)` kaj `with_default` kreas la disponegilon; `DEFAULT_MAX_INFLIGHT_COST` estas 4 MiB.
- `acquire` revenigas `IoPermitFut`; post atingi `IoPermit` eblas lanĉi la operacion.
- `read_at`, `write_at`, `readv_at` kaj `writev_at` plenumas la respondajn fikspoziciajn transdonojn laŭ la permesoj; ĉiuj kvar akceptas nur `&File<D>`, kaj legado kaj skribado je malsamaj ofsetoj sur la sama prunto povas okazi samtempe; `readv_at` kaj `writev_at` ankaŭ postulas `FsExtDriver`.
- `set_share`, `share` kaj `set_class_cfg` regulas la kvotojn kaj kostajn parametrojn de ĉiu I/O-kategorio.

### Etenditaj operadoj

Post ebligado de `ext`, `hio_fs::ext` provizas `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` kaj `unsafe fn from_raw`. Intervalaj ŝlosiloj kaj ligoperadoj postulas `FsExtDriver`.

Post ebligado de `watch`, `FileWatch::open` akceptas ŝoforon, vojon kaj `WatchFilter`; `next` skribas direktoriajn eventojn en la de la vokanto provizita `Vec<DirEvent>`; `close` liberigas la observon.

### Sekcia skribo

`DirectBufWriter::new` uzas 4KB-ajn sekciojn; `with_sector` akceptas ajnan potenco de 2 ne pli malgrandan ol 4KB; nevalida valoro revas `FsError::InvalidSectorSize`.

`write` akceptas arbitre longan trankonton; kiam tuta sekciesto plenigis, ĝi tuj skribas al la disko. `flush` kompletigas la lastan blokon; poste skribado daŭreblas. `close` kompletigas, trunkas al la skribita longo laŭ bezono kaj fermas. Ĉe skriba malsukceso la sekciesto restas provizore interne; la sekva `write` aŭ `flush` unue reprovos, do la alvokanto ne bezonas denove submeti.

`flush_mode` elektas la kompletigan metodon: `FlushMode::ZeroPad` nur nulplenigas; `FlushMode::ReadModifyWrite` unue relegas la originan sekcieson, konservante la jam stokitajn bytojn post la logika fino. `sync_on_flush` garantias, ke ĉiu disk-skribo atingas la skribkaskon de la aparato. `exact_len` egaligas la dosierlongon al la logika skribita longo, funkcianta nur sub nulplenigo — legi-ŝanĝi-skribi ja celis konservi la sekciajn finojn.

### Pultaj fluintaj legado kaj skribado

`FileBufReader::new` uzas 64KB-ajn blokojn; `with_class` indikas `SizeClass`. `fill_buf` elpruntas la nunan fenestron; `consume` revivigas la antaŭsufikson; `read` kaj `read_exact` rekte kopias en la trankonton de la alvokanto. Kiam la fenestro legiĝis malplena, la bufero tuj revivas; `release_idle` ankaŭ revivigas la ne tute legeblan fenestron al la kaska pulto kaj retroigas la dosieran ŝoveton al nelegitaj bytoj — la sekva legado ilin reakiro.

`FileBufWriter::new` kaj `with_class` havas saman uzon. `write_all` provizore stoku bytojn en pultajn blokojn; plena bloko tuj submitas. `flush` submitas restajn bytojn kaj revivigas la buferon. Kurta legado denove ekas de la ŝoveto kie ĝi haltis; `Interrupted` interne reprovos, kaj la bufera bloko ne re-elpruntos pro tio.

Por senbuferaj dosieroj, uzu `DirectBufWriter`: la pultaj skribantoj dum `flush` eble submitas longon pli malgrandan ol unu sekcio.

### Nulkopia dosiertransloko

`send_file` akceptas `AsDriverFile` kaj `AsDriverSock`; post kontrolo, ke ambaŭ apartenas al la sama kondukilo, ĝi ciklake komencas kernajn translokojn ĝis la petita longo sendis aŭ la dosiera fino renkontiĝis, kaj revidas la fakte translokitajn bytojn.

`send_file_fallback` celas translokojn kun nur `AsyncWriteRent`: laŭ 64KB blokoj elprutas el la kaska pulto, legitaj bytoj tuj skribiĝas, kaj la bloko revivas post ĉiu submeto. La skribebla areo de ĉiu legado etaliĝas al la petita intervalo; la kondukilo ne legos ekster la intervalo.

### Liberaj operacioj

`read` legas la tutan dosieron; `write` kovras la tutan dosieron; `metadata` legas la vojan metadatumojn; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` kaj `read_dir` respondas al samnomaj direktorio-operacioj; `list_file_li` revas nur la nomojn de normalaj dosieroj sub la direktorio.

## Detaloj de rendimeco-pruvoj

${ ./bench/detail.md }
