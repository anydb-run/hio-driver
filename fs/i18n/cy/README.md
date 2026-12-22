# hio_fs

Haen system ffeiliau amherthynol hio.

Drwy un agor, pâr o drosglwyddiadau ffinol a set o weithrediadau rhydd, mae'n cwmpasu pob gofyniad peiriant storio at y disg: darllen ac ysgrifennu yn ôl goshodiad, tri lefel o barhaedd, cadw gofod, awgrymiadau bwfr, crado cyfeiriadau, ail-enwi a rhestru.

Nid oes unrhyw gyfilyngu amodol system weithredoedd yn y rhyngwyneb gyfan; mae'r un alw yn gallu arwain simwleiddio mewn cof fel cysylltwyr kqueue, io_uring ac IOCP.

Mae opsiynau agor yn gysylltiedig i gychwr penodol, ac yn dychwelyd `File` yn uniongyrchol. Mae `File` yn rhoi arfer llawes ffinol yn eu blaen, felly nid oes angen i helpwyr cyffredin enwi math gychwr penodol.

Mae `DirectBufWriter` yn tynnu slyniadau bach o unrhyw hyd i'w troi'n sectorau cyfan, wedi'u ysgrifennu i ffeil a agorodd mewn modd di-bwfr. Mae `FileBufReader` a `FileBufWriter` yn ffiguno un bloc o bwll bwfr ar un waith, ac nid yw llawes dan gamber yn llwytho bwfr eto.

Mae `send_file` dim ond yn dechrau trosglwyddiad y kernel pan fo ffeil a socket yn perthyn i'r un gychwr; mae `send_file_fallback` yn darparu trosglwyddiad pwlyddus ar gyfer cysylltwyr heb sendfile.

Mae gan bob paramedd llwybr ei gylch oes annibynnol. Gellir pasio llwybrau leol o gylch oes byr uniongyrchol i unrhyw weithred, heb ei angen hirhau boriad y gychwr.

Mae `std` wedi'i anianu yn ddiofyn, gan darparu rhyngwynebau hwylus `Path`/`OsString` a throsi â `std::io::Error`; pan gaiff ei anabletu, adeirir gyda `no_std + alloc` ac mae llwybrau yn cael eu pasio drwy `PathArg`. Mae `ext` yn anian metadeg eang, cloi cyfnodau, I/O gwasgaredig-gasglu a gweithrediadau dolen, ac mae `watch` yn anian `FileWatch`; mae'r ddau yn gofyn am `std`.

## Gwerthuso Perfformiad

${ ./bench.md }

## Nodweddion craidd

- Y gychwr yw'r cyd-destun: mae `OpenOpt::new(driver)` yn cofio'r gychwr, ac mae `open` yn dychwelyd `File` yn uniongyrchol; mae `File` yn rhoi arfer `AsyncReadAtRent`, `AsyncWriteAtRent` a `AsDriverFile` at yr un tro, mae darllen yn ôl goshodiad heb symud y gysgod, ac mae llawer o ddarllenwyr yn gallu rhannu'r un llawes.
- Tri lefel o gydweddu: mae `sync_data` yn brwsio data yn unig, mae `sync_barrier` yn llyfnhau metadata i'r disg hefyd, mae `sync_all` yn cyrraedd y tu hwnt i bwfr ysgrifennu'r dyfais (sef `F_FULLFSYNC` ar macOS).
- Tynnu sectorau awtomatig: mae `DirectBufWriter` yn dal bwfr gyd-lyniadu sectorau mewnol, pan fo sector cyfan wedi'i lenwi mae'n llyfnhau'n syth i'r disg, pan fo `flush` mae'n cwmpasu'r bloc diwethaf yn ôl `FlushMode` — llenwi â sero, neu ddarllen y sector gwreiddiol i gadw ei bythiau cefn. Nid oes gytbwys ar y lôn poeth.
- Darllen/ysgrifennu strwiming olchi: mae `FileBufReader` a `FileBufWriter` yn noddio ffiniau o [BufPool](https://docs.rs/hio_buf) yn ôl anghenion, yn eu dychwedd ar olchi, a llawnes anghynnil heb ddefnyddio cymhell.
- Copi sero heb ddibyniaeth croes: mae `send_file` dim ond yn cymhysgu `SendFileDriver`, `AsDriverFile` a `AsDriverSock`, yn gwirio bod ffeil a socket o'r un gychwr cyn trosglwyddo i'r cysylltyr i dddechrau `sendfile`, `SPLICE` neu `TransmitFile`; felly nid yw'r pecyn hwn yn dibynnu ar unrhyw becyn protocol rhwydwaith.
- Perchennogaeth llinol ar henwl: mae `close` yn defalu'r henwl ac yn aros i'r gyrrwr ei gau yn anghydsynol; mae'r dinistrydd yn rhyddhau'r henwl yn gydsynol ar y gwŵyn galw drwy `file_drop`, dim adnodiad, nac yn dibynnu ar weithredydd.

## Trefadur ffeil

- `src/error.rs`: canghennau `Io`, `InvalidSectorSize`, a `DriverMismatch` o `FsError`, enw gellir `Result` a throsolchi i `std::io::Error`.
- `src/opt.rs`: adeiladwr cadwyn `OpenOpt`, yn cwmpasu darllen/ysgrifennu, cradio, cradio gwythiol, torri, ychwanegu, ysgrifennu uniongyrchol, di-bwfr a bitiau hawdd.
- `src/file.rs`: agor, trosglwyddiad ffinol, darllen llyfn a ysgrifennu wag, cydweddu, torri, cadwadau, awgrymiadau, metadata a chau ar gyfer `File`.
- `src/op.rs`: ffwythiannau rhydd ar gyfer darllen/ysgrifennu holl ffeil a rheoli cyfeiriadau, yn derbyn gychwr a llwybr.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` a `DEFAULT_MAX_INFLIGHT_COST`, yn rheoli nifer y bytiau mewn ffrwd yn ôl dosbarth I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` a `FileBufWriter`, cylchoad cyfrannol ail-cesio tagad a stêio.
- `src/ext.rs`: gweithrediadau eang o dan nodwedd `ext`, gan gynnwys tystysgrifau amser, inode, cloi cyfnodau a dolenni caled, a dolenni symbolig.
- `src/watch.rs`: `FileWatch` o dan nodwedd `watch`, yn cyfyngu gwarchod cyfeiriadur i un enw ffeil yn unig.
- `src/send_file.rs`: `send_file` a `send_file_fallback`.
- `examples/fs_direct.rs`: dangos ardderfynol o ysgrifennu bloci rhyfedd di-bwfr ac ail ddarllen a chyfaddawyd trwy ddarllennydd pwlyddus.

## Defnydd a rhyngwyneb

Mae'r enghraifft barhannol gyflawn canlynol yn cyfateb i `examples/fs_direct.rs`:

```rust
//! Ysgrifennu darnau bach o hyd odrif i ffeil an-wstrin drwy ysgrifennydd cyfatebol sector, yna eu darllen yn ôl drwy darllenydd olchi.
//!
//! Mae cefndr model yn cadw'r enghraifft gyfan mewn cymhell, felly gall reol mewn unrhyw amgylchyn heb gyfferyd â disgrifwyr go iawn. Mae bob ffydol yn cael ei gyrru gan
//! gylch fach isod, heb angyn crate gweithredydd.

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

/// Maint y darnau bach a roddir i'r ysgrifennydd, pawb nhw heb gyfateb sector.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Y ffolder a ysgrifennir gan yr enghraifft.
const DIR: &str = "/demo";

/// Polen `fut` rhwng camau'r gylch, yn ei gyrru nes ei gorffodi.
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
  // Cyn i'r cefndr ddatgan cefnogaeth, bydd y cefndr model yn gwrthod agor an-wstrin.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Darnau bach o unrhyw hyd, yn cael eu llifo gyfuno'n sectorau cyflawn.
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
  // Llofn y llawn sero yn y sector diwethaf yn ôl hyd llacol.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Darllen yn ôl mewn un ffin olchi, gan gael yn union y bythynau hynny.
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

## Rhyngwyneb

### Agor

Mae pob dull `OpenOpt` yn defnyddio ac yn dychwelyd yr adeiladwr, ac mae `open` yn bori'r adeiladwr i gwblhau agor. Mae `direct(true)` yn gofyn i'r cysylltyr agor trosglwyddiad di-bwfr yn brodorol; pan na all y dyfais gytuno, mae agor yn methu'n uniongyrchol yn hytrach na dychwelyd yn araf i bwfr tudalennau, felly mae gangen ddiraddio'r alwyr bob amser yn gyrraedd.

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

Mae `raw_opt` yn tynnu `hio_trait::OpenOpt` gwaelodol, mae `driver` yn tynnu'r gyrrydd cysylltedig.

### Trosglwyddiad ffinol a gweinyggiaeth storio

Mae `File::read_at` a `write_at` pob un yn cychwyn un gludiant pennaethol, ac yn dychwelyd nifer y bytiau go iawn a'r buffer. Mae `read_exact_at` a `write_all_at` yn cylchdroi mewnol; bob tro, maent yn pasio'r segment heb ei phrosesu eto i golygfa o'r un buffer, heb gopïo bytiau drwy'r broses gyfan. Mae `readv_at` a `writev_at` yn gofyn i'r gyrrwr ddfreinu `FsExtDriver`, yn derbyn buffer gwasgaredig-gasglu ac yn cael eu galw gyda `&self`; mae `read_to_end(off, prealloc_max)` yn darllen o'r gollyniant penodedig i ddiwedd y ffeil.

Mae `sync_data`, `sync_barrier`, `sync_all` yn cyfateb i dair lefel parhad; mae `set_len` yn taro neu yn ymestyn, mae `allocate` yn cadw gofod heb ymestyn y ffeil, mae `advise` yn rhoi awgrymiad am batern mynediad, mae `stat` yn darllen metadada, mae `close` yn defalu'r henwl ac yn aros i'w ryddhau; mae'r dinistrydd yn ei drosi'n olof yn gydsynol drwy `file_drop`, dim un llwybr yn gollwng disgrifwyr.

Mae `File::open` yn agor mewn modd darllen dim ond, mae `File::create` yn ysgrifennu ac yn torri, ac mae `File::from_raw` yn dderbyn llawes a agorodd y cysylltyr eisoes.

### Sgilio I/O

Mae `IoSched` yn cyfyngu nifer y bytiau mewn ffrwd yn ôl `IoClass` a `IoOpKind`; mae ceisiadau sy'n mynd y tu hwnt i'r bargen yn cael eu hymatal yn y dechrau, a gellir eu hachrynu pan fydd I/O wedi'ch cwblhau yn dychwelyd y bargen.

- Mae `new(max_inflight_cost)` a `with_default` yn creu'r sgiliwr, a `DEFAULT_MAX_INFLIGHT_COST` yw 4 MiB.
- Mae `acquire` yn dychwelyd `IoPermitFut`; unwaith y caiff `IoPermit` ei dderbyn, gellir cychwyn gweithred.
- `read_at`, `write_at`, `readv_at`, `writev_at` yn gweithredu'r trosglwyddiadau pwynt-i-bwynt cyfatebol o fewn y caniatâd; maen nhw i gyd yn derbyn `&File<D>` yn unig, a gellir darllen a ysgrifennu ar wahanol fethoddau ar yr un ddelw yn gyfochrog; mae `readv_at` a `writev_at` hefyd yn gofyn am `FsExtDriver`.
- Mae `set_share`, `share`, `set_class_cfg` yn addasu cyfrannau a pharamedrau cost pob dosbarth I/O.

### Gweithrediadau Eang

Ar ôl agor `ext`, mae `hio_fs::ext` yn darparu `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` a `unsafe fn from_raw`. Mae cloi cyfnodau a gweithrediadau dolen yn gofyn am `FsExtDriver`.

Ar ôl agor `watch`, mae `FileWatch::open` yn derbyn cyrrwr, llwybr a `WatchFilter`; mae `next` yn ysgrifennu digwyddiadau cyfeiriadur i `Vec<DirEvent>` a ddarperir gan y galwyr, a `close` yn rhyddhau'r gwyliwr.

### Ysgrifennu sectorau

Mae `DirectBufWriter::new` yn defnyddio sectorau 4KB, mae `with_sector` yn derbyn unrhyw bwer o 2 na llai na 4KB, ac mae gwerthoedd annilysol yn dychwelyd `FsError::InvalidSectorSize`.

Mae `write` yn derbyn slyniad o unrhyw hyd, a pan fo sector cyfan wedi'i lenwi mae'n llyfnhau i'r disg; mae `flush` yn cwmpasu'r bloc diwethaf, ac gellir parhau i ysgrifennu ar y cyfan; mae `close` yn cwmpasu, torri i hyd y ysgrifeniad ar ddisgwyddiad ac yn cau. Pan fydd ysgrifennu'n methu, mae'r sector hwnnw'n dal i fod mewnol, ac bydd y `write` neu `flush` nesaf yn ailgymell cyn gyntaf, felly nid oes angen i'r alwyr ailgynnal.

Mae `flush_mode` yn dewis y ffordd o gwmpasu: mae `FlushMode::ZeroPad` yn llenwi â sero dim ond, mae `FlushMode::ReadModifyWrite` yn darllen y sector gwreiddiol yn gyntaf i gadw bythiau a gororwyd ar ôl pen diweddol y logig. Mae `sync_on_flush` yn sicrhau bod pob llyfnhau i'r disg yn cyrraedd bwfr ysgrifennu'r dyfais. Mae `exact_len` yn gwneud hyd y ffeil yn hafal i hyd y ysgrifeniad logigol, yn gweithredu yn unig dan llenwi sero — mae darllen-newid-ysgrifennu'n bennaf i gadw gylch y sector.

### Darllen/ysgrifennu llifo pwlyddus

Mae `FileBufReader::new` yn defnyddio blociau 64KB, mae `with_class` yn penodi `SizeClass`. Mae `fill_buf` yn ffiguno'r ffenestr gyfredol, mae `consume` yn dychwelyd yr olwyn, mae `read` a `read_exact` yn copio'n uniongyrchol i slyniad yr alwyr. Pan fo'r ffenestr wedi'i darllen i ffwy, mae'r bwfr yn cael ei dychwelyd yn unwaith; mae `release_idle` hefyd yn dychwelyd ffenestri heb eu darllen i'r pwll bwfr, ac yn tynnu'r goshodiad ffeil yn ôl i'r bythiau heb eu darllen, felly bydd y darllen nesaf yn eu rhadlu eto.

Mae defnydd `FileBufWriter::new` a `with_class` yr un fath. Mae `write_all` yn gadw bythiau mewn bloc pwll, ac yn eu cyflwyno pan fo'n llawn; mae `flush` yn cyflwyno'r bythiau sydd ar ôl ac yn dychwelyd y bwfr. Mae darllen byr yn parhau o'r goshodiad a arhosodd, mae `Interrupted` yn ailgymell yn fewnol, ac nid yw'r bloc pwll yn cael ei ffiguno eto.

Ar gyfer ffeiliau di-bwfr, defnyddiwch `DirectBufWriter`: gall ysgrifennwyr pwlyddus gyflwyno hyd na hyd na sector cyfan pryd `flush`.

### Trosglwyddo ffeiliau heb gopi

Mae `send_file` yn derbyn `AsDriverFile` a `AsDriverSock`, yn gwirio bod y ddau yn perthyn i'r un gychwr cyn cylchdroi trosglwyddiadau'r kernel nes bod hyd y cais wedi'i ddarparu neu ben y ffeil yn cael ei gyrraedd, yn dychwelyd nifer y bythiau a drosglwyddodd.

Mae `send_file_fallback` ar gyfer trosglwyddiadau sydd dim ond â `AsyncWriteRent`: yn ffiguno blociau o 64KB o bwll bwfr, yn darllen a ysgrifennu'n uniongyrchol, yn dychwelyd y bloc ar ôl pob cyflwyniad. Bydd y ystod ysgrifennadwy ar gyfer pob darllen yn cael ei throi i'r interval a ofynnodd, ac nid yw'r gychwr yn darllen y tu hwnt i'r interval.

### Gweithrediadau rhydd

Mae `read` yn darllen y ffeil gyfan, mae `write` yn trosi'r ffeil gyfan, mae `metadata` yn darllen metadata llwybr, mae `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` a `read_dir` yn cyfateb i weithrediadau cyfeirnod o'r enw un, ac mae `list_file_li` yn dychwelyd enwau ffeiliau arferol o dan gyfeirnod dim ond.

## Manylion Gwerthuso Perfformiad

${ ./bench/detail.md }
