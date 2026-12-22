# hio_fs

Ang asinkronong file system layer ng hio.

Sa pamamagitan ng isang pagbubukas, isang pares ng positional transfer, at isang set ng standalone na operasyon, sakop ang lahat ng requirement ng storage engine para sa disk: pagbasa at pagsulat base sa offset, tatlong antas ng persistence, reserba ng espasyo, cache hint, pagbuo ng directory, pagpapalit-pangalan, at paglilista.

Wala sa buong interface ang conditional compilation base sa operating system; iisang set ng calls ay maaaring ipagpatuloy ang memory simulation at kung saan man kailangan ng kqueue, io_uring, at IOCP backends.

Ang mga open option ay nakabind sa isang driver at direktang nagbabalik ng `File`. Ang `File` ay nagpapatupad ng positional lease trait, kaya ang mga generic helper ay hindi kailangang tumukoy ng tiyak na driver type.

Ang `DirectBufWriter` ay pinagsasama ang mga slice ng anumang haba hanggang buong sector, at isinusulat sa isang file na nabuksan sa unbuffered mode. Ang `FileBufReader` at `FileBufWriter` ay tumatanggap lamang ng isang bloke sa buffer pool bawat beses; kapag na-pause ang paggamit ng handle, hindi na nila okupado ang buffer.

Ang `send_file` ay naglilipat lamang ng kernel transfer kapag ang file at socket ay kaparehong driver; ang `send_file_fallback` ay nagbibigay ng pooled relay para sa mga backend na walang sendfile.

Bawat path parameter ay may sariling lifecycle. Ang maikis na buhay na local path ay maaaring i-pass sa anumang operasyon nang walang pagpapalawak ng driver borrow.

Aktibo nang karaniwan ang `std`, nagbibigay ng madaling `Path`/`OsString` na interface at interconversion ng `std::io::Error`; kapag nakasara, binubuo gamit ang `no_std + alloc`, ang mga path ay nilalagay sa pamamagitan ng `PathArg`. Ang `ext` ay nagpapagana ng extended metadata, range lock, scatter-gather I/O, at link operations; ang `watch` ay nagpapagana ng `FileWatch`; parehong nangangailangan ng `std`.

## Pagtatasa ng Pagganap

${ ./bench.md }

## Pangunahing Mga Katangian

- Ang driver ay ang context: ang `OpenOpt::new(driver)` ay nalalangan ang driver, at ang `open` ay direktang nagbabalik ng `File`; ang `File` ay kaparehong nagpapatupad ng `AsyncReadAtRent`, `AsyncWriteAtRent`, at `AsDriverFile`, ang pagbasa base sa offset ay hindi nagpapagalaw ng cursor, at maraming mambabasa ang maaaring magbahagi ng iisang handle.
- Tatlong antas ng sync: ang `sync_data` ay nagpapalimot ng data lang, ang `sync_barrier` ay kasama ang metadata at naglalagay sa disk, ang `sync_all` ay sumisikat hanggang device write cache (macOS ang `F_FULLFSYNC`).
- Awtomatikong pagkakasama ng sector: ang `DirectBufWriter` ay naglalaman ng isang sector-aligned buffer sa loob, kapag puno ang buong sector agad na naglalagay sa disk, ang `flush` ay nagpapaganda ng huling bloke base sa `FlushMode` — zero-padding, o pagbabasbinar ng orihinal na sector upang panatilihin ang huling bytes. Walang heap allocation sa hot path.
- Pool na streaming na pagbabasa at pagsulat: `FileBufReader` at `FileBufWriter` ay humihiram ng bloke mula sa [BufPool](https://docs.rs/hio_buf) ayon sa pangangailangan, ibinabalik kapag walang laman na, at ang idle na handle ay hindi sumasakop ng memorya.
- Zero-copy na walang cross-dependency: ang `send_file` ay nagbibigay-limit lamang ng `SendFileDriver`, `AsDriverFile`, at `AsDriverSock`, una nagpapatunay na ang file at socket ay nagmula sa iisang driver, tapos inipinapasa sa backend upang patakbuhin ang `sendfile`, `SPLICE`, o `TransmitFile`; kaya hindi nagdepende ang pakete sa anumang network protocol package.
- Lihit na pag-asa ng handle: ang `close` ay nagku-konsumo ng handle at naghihintay sa asinkronong pagsara ng driver; ang destructor naman ay ginagawa gamit ang `file_drop` upang i-release nang pagsabay ang handle sa calling thread — walang allocation, at hindi nananampahan sa executor.

## Layout ng Mga File

- `src/error.rs`: ang mga sangay ng `Io`, `InvalidSectorSize`, at `DriverMismatch` sa `FsError`, ang `Result` na alias, at ang conversion patungo sa `std::io::Error`.
- `src/opt.rs`: `OpenOpt` chain builder, sakop ang pagbasa/pagsulat, paglikha, exclusive na paglikha, pag-truncate, pag-append, direct write, no-cache, at permission bits.
- `src/file.rs`: pagbubukas ng `File`, positional transfer, pagpuno-basa at pagpaloob-sulat, pag-sync, pag-truncate, pag-reserve, hint, metadata at pagpapatag.
- `src/op.rs`: standalone function ng buong-file I/O at directory management, tumatanggap ng driver at path.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` at `DEFAULT_MAX_INFLIGHT_COST`, sinusukat ang in-flight bytes base sa kategorya ng I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader`, at `FileBufWriter`; ang shared na interrupt retry at staging loop.
- `src/ext.rs`: mga extended operation sa ilalim ng `ext` feature, kasama ang timestamp, inode, range lock at hard link, at symlink.
- `src/watch.rs`: `FileWatch` sa ilalim ng `watch` feature, pinipigilan ang directory watch sa isang filename lamang.
- `src/send_file.rs`: `send_file` at `send_file_fallback`.
- `examples/fs_direct.rs`: buong demo ng unbuffered na pagsulat ng mga maliliit na odd fragments, tapos binabaling-balik at inia-assess ng pooled reader.

## Paggamit at Interfeis

Ang sumusunod na kumpletong maipagbabagay na halimbawa ay kumakatawan sa `examples/fs_direct.rs`:

```rust
//! Ipinasusulat ang mga fragment na may katamtam na haba sa non-buffered file gamit ang sector-aligned na writer, pagkatapos ay babasahin muli gamit ang pooled reader.
//!
//! Ang mock backend ay naglilinis ng buong halimbawa sa memorya, kaya't maaaring gumana sa anumang kapaligiran nang hindi nakakasakop ng tunay na descriptor. Bawat future ay pinapatakbo ng
//! maliliit na loop sa ibaba, hindi nangangailangan ng executor crate.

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

/// Mga laki ng fragment na ipinapasa sa writer; lahat ay hindi sector-aligned.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Ang directory kung saan isusulat ng halimbawa.
const DIR: &str = "/demo";

/// Pinopole ang `fut` sa pagitan ng mga hakbang ng loop, pinapatakbo hanggang sa tapos.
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
  // Bago ang pagdedeklar ng suporta sa backend, ang mock backend ay tatanggihan ang non-buffered na pagbubukas.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Mga fragment ng anumang haba, pinapa-stream at pinagsasama sa buong sector.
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
  // Pinuputol ang zero-padding ng huling sector pabalik sa logical na haba.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Babasahin pabalik sa isang pool block bawat pagkakataon, eksaktong nakuha ang mga bytes na iyan.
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

### Pagbubukas

Bawat method ng `OpenOpt` ay nagco-consume at nagbabalik ng builder, ang `open` ay nangangailangan ng builder upang matupad ang pagbubukas. Ang `direct(true)` ay humihingi na ang backend ay natively nagsimula ng unbuffered transfer; kapag hindi maipatupad ng device, direktang nababagsak ang pagbubukas, hindi nagtatago na bumalik sa page cache, kaya laging reachable ang fallback branch ng caller.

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

`raw_opt` ay nakukuha ang underlying na `hio_trait::OpenOpt`, `driver` ay nakukuha ang naka-bind na driver.

### Positional Transfer at Pag-aari ng Storage

Ang `File::read_at` at `write_at` ay bawat isa ay nagtataglay ng isang transfer at nagbabalik ng aktwal na bilang ng bytes at buffer. Ang `read_exact_at` at `write_all_at` ay naglo-loop sa loob, bawat beses ay pinagbibigayan ang hindi pa processed na segment ng view ng parehong buffer, walang pag-copy ng bytes sa buong proseso. Ang `readv_at` at `writev_at` ay nangangailalang mag-implement ng `FsExtDriver` ang driver, tinatanggap ang scatter-gather buffer at tinatawag gamit ang `&self`; ang `read_to_end(off, prealloc_max)` ay bumubasa mula sa tinukoy na offset hanggang sa dulo ng file.

Ang `sync_data`, `sync_barrier`, at `sync_all` ay kumakatawan sa tatlong antas ng pagpapatibay; ang `set_len` ay nag-ctruncate o nag-e-extend, ang `allocate` ay nagrereserba ng espasyo nang hindi pagpapahaba ang file, ang `advise` ay nagbibigay ng hint sa access pattern, ang `stat` ay nagbabasa ng metadata, at ang `close` ay nagku-konsumo ng handle at naghihintay sa pag-release; ang destructor naman ay ginagawa gamit ang `file_drop` upang i-return nang pagsabay — walang naglalaglag na descriptor sa dalawang landas.

Ang `File::open` ay nagbubukas sa read-only, ang `File::create` ay nagsusulat at nag-truncate, ang `File::from_raw` ay kumakatawan ng handle na nabukas na sa backend.

### Pag-schedule ng I/O

Ang `IoSched` ay sinusukat ang in-flight bytes base sa `IoClass` at `IoOpKind`; ang mga request na lumampas sa budget ay iniahi muna at nilalabas pagkatapos maibalik ang quota ng mga naganap na I/O.

- Ang `new(max_inflight_cost)` at `with_default` ay lumilikha ng scheduler; ang `DEFAULT_MAX_INFLIGHT_COST` ay 4 MiB.
- Ang `acquire` ay nagbabalik ng `IoPermitFut`; kapag naabot ang `IoPermit`, maaari nang magpatupad ng operasyon.
- `read_at`, `write_at`, `readv_at`, at `writev_at` ay nagsasagawa ng kaukulang fixed-point transfer sa loob ng pinahihintulutan; lahat ng apat ay tumatanggap lamang ng `&File<D>`, at ang mga read/write sa magkakaibang offset sa iisang handle ay maaaring isagawa nang sabay-sabay; ang `readv_at` at `writev_at` ay nangangailangan din ng `FsExtDriver`.
- Ang `set_share`, `share`, at `set_class_cfg` ay nag-aadjust sa share at cost parameters ng bawat kategorya ng I/O.

### Mga Extended Operation

Kapag naka-enable ang `ext`, ang `hio_fs::ext` ay nagbibigay ng `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time`, at `unsafe fn from_raw`. Ang range lock at link operations ay nangangailangan ng `FsExtDriver`.

Kapag naka-enable ang `watch`, ang `FileWatch::open` ay tinatanggap ang driver, path, at `WatchFilter`; ang `next` ay isinusulat ang mga directory event sa `Vec<DirEvent>` na ibinigay ng caller, habang ang `close` ay nagre-release ng watch.

### Pagsulat ng Sector

Ang `DirectBufWriter::new` ay gumagamit ng 4KB na sector, ang `with_sector` ay tumatanggap ng anumang power of 2 na hindi paikli sa 4KB, ang illegal na halaga ay nagbabalik ng `FsError::InvalidSectorSize`.

Ang `write` ay tumatanggap ng anumang haba na slice, kapag puno ang buong sector agad na naglalagay sa disk; ang `flush` ay nagpapaganda ng huling bloke, kaya pa ring maaaring magpaskil; ang `close` ay nagpapaganda, kailangan pang i-truncate sa nasulat na haba at nagpapatag. Kapag nabigo ang pagsulat, ang sector ay nananatiling sa loob, ang susunod na `write` o `flush` ay muling lalabutin, hindi kailangan ng caller na muling mag-submit.

Ang `flush_mode` ay pumipili ng paraan ng pagpapaganda: ang `FlushMode::ZeroPad` ay zero-padding lang, ang `FlushMode::ReadModifyWrite` ay muna ang pagbabasbinar ng orihinal na sector, panatilihin ang mga na-save na bytes pagkatapos ng logical end. Ang `sync_on_flush` ay gagawing patakasin ang bawat paglalagay hanggang device write cache. Ang `exact_len` ay gagawing iisang haba ng file sa logical na nasulat na haba, gumagana sa zero-padding lang — ang read-modify-write ay para dito ang pagpapanatili ng sector tail.

### Pooled Streaming I/O

Ang `FileBufReader::new` ay gumagamit ng 64KB na bloke, ang `with_class` ay nagtatakda ng `SizeClass`. Ang `fill_buf` ay tinipon ang kasalukuyang window, ang `consume` ay ibinabalik ang prefix, ang `read` at `read_exact` ay direktang nakopya sa slice ng caller. Kapag nabaon ang window, agad na ibinabalik ang buffer; ang `release_idle` ay ibinabalik din ang hindi pa nabaon na window sa buffer pool, at ibinabalik ang file offset sa hindi pa nabasang bytes, susunod na pagbasa ay muling kakuhin ito.

Ang `FileBufWriter::new` at `with_class` ay magkaparehong paggamit. Ang `write_all` ay naglalaman ng bytes sa pool block, kapag puno ang submit; ang `flush` ay nag-susumite ng natirang bytes at ibinabalik ang buffer. Ang short read ay magpapatuloy mula sa naka-hold na offset, ang `Interrupted` ay muling lalabutin sa loob, ang buffer block ay hindi muling tinipon.

Para sa unbuffered na file, magparehas sa `DirectBufWriter`: ang pooled writer ay sa `flush` ay maaaring masumite lamang ang hihina ng isang sector na haba.

### Zero-Copy na File Transfer

Ang `send_file` ay tumatanggap ng `AsDriverFile` at `AsDriverSock`, pagkatapos ng pagpapatunay na parehong driver ay naglilipat ng kernel transfer hanggang sa maabot ang hinagling na haba o matapos ang file, nagbabalik ng aktwal na nasulat na bytes.

Ang `send_file_fallback` ay para sa mga transfer na `AsyncWriteRent` lang: 64KB ang tinipon mula sa buffer pool, binasbinagay ay sinusulat, ang bloke ay ibinabalik pagkatapos ng bawat submit. Ang bawat pagbabasang maaaring isulat na saklaw ay inilalimit sa request na saklaw, ang driver ay hindi mababasa labas nito.

### Malayang Operasyon

Ang `read` ay nagbabasa ng buong file, ang `write` ay nagpapatubos ng buong file, ang `metadata` ay nagbabasa ng path metadata, ang `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir`, at `read_dir` ay kumakatawan sa iisang pangalan na directory operations, ang `list_file_li` ay kumukuha lamang ng pangalan ng mga regular file sa directory.

## Mga Detalye ng Pagtatasa ng Pagganap

${ ./bench/detail.md }
