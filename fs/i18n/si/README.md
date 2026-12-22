# hio_fs

hio හි අසමන්විත ග්‍රාහක පද්ධති ස්ථරය.

එය විවෘත කිරීමක්, නියත විස්ථාපන සංසරණ දෙකක් සහ නිදහස් ක්‍රියා කෞශල කාණ්ඩයක් මගින් ගබඩා ඉන්ජිනයට ඩිස්ක් අවශ්‍යතා සියල්ල ආවරණය කරයි: විස්ථාපනය අනුව කියවීම/ලිඛනය, තියර් තුනක දිගුකාලීනත්වය, අවකාශ වෙන් කිරීම, කේෂ් සඳහනුලුස්සුම්, දිටිනි මැඩපත්තර සිදු කිරීම, නැමය වෙනස් කිරීම සහ ලැයිස්තුගත කිරීම.

මුළු අපි ස්ථරයේ කිසිදු සායන්කර්ම සඳහා වූ අන්තර්නිග්‍රහී සංස්කරණයක් නැත; එකම ක්‍රියා කෞශලය ආකෘතික ප්‍රතිමාවක් හෝ kqueue, io_uring සහ IOCP භටපට් ස්ථරයන් දෙකෙන් ඕනෑම එකක් පාලනය කරයි.

විවෘත කිරීමේ විකල්ප එක ඩ්‍රයිවර් එකකට බැඳේ, සහ `File` පිරිවෙන්ම ආපසු ලබා දේ. `File` නියත භාර ධර්මය ප්‍රයෝජනය කරයි, සාමාන්‍ය සහායකරු විශේෂිත ඩ්‍රයිවර් ආකාරයක් නම් කිරීම අවශ්‍ය නොවේ.

`DirectBufWriter` ඕනෑම දිගකුත් කුඩා කැප්පු සම්පූර්ණ සෙක්ටර් සමූහයක් බවට එකතු කර, බෆර්-රහිත ආකාරයෙන් විවෘත කළ ගොඩනැගුමකට ලිඛනය කරයි. `FileBufReader` සහ `FileBufWriter` සෑම වේලාවකම බෆර් තටාකයෙන් එක කොටසක් පමණක් භාර ගනී; හැන්ඩ්ල් එක විරාමකාලීනව නිවැර්දි කිරීමේදී තවදුරටත් බෆර් කඩා නොගනී.

`send_file` ගොඩනැගුම සහ සොකට් එකම ඩ්‍රයිවර් එකට අයත් වන විට පමණක් න්‍යුලීය සංසරණය ආරම්භ කරයි; `send_file_fallback` sendfile නොමැති භටපට් ස්ථරවලට තටාකගත මාරු-පත් කරයි.

සියලු මාවත පරාමිති සෑම අයෙකුටම ව්‍යාපෘත ජීවිත කාලයක් ඇත. කෙටි ජීවිත කාලයක ස්ථානීය මාවත ඕනෑම ක්‍රියාවකට පිරිවෙන්ම භාර දිය හැක, ඩ්‍රයිවර් භාරය දිගු කිරීම අවශ්‍ය නොවේ.

පෙරනිමිව `std` සබල කර ඇත; `Path`/`OsString` පහසු ජාලාන්තර සහ `std::io::Error` එකිනෙක පරිවර්තනය සපයයි. වසා දැමූ විට `no_std + alloc` මගින් build කරන අතර, පාත්‍ර `PathArg` හරහා ගනු ලැයි. `ext` මගින් පුළුල් මෙටාදත්ත, පරාස අඹරුම්, scatter-gather I/O සහ බන්ධන ක්‍රියාකාරකම් සබල කරන අතර, `watch` මගින් `FileWatch` සබල කරයි; දෙකටම `std` අවශ්‍යයි.

## කාර්ය සාධන ඇගයීම

${ ./bench.md }

## මූලික විශේෂාංග

- ඩ්‍රයිවර් එක ඓතිහාසික වර්තමානයයි: `OpenOpt::new(driver)` ඩ්‍රයිවර් එක සොහොන් ගනී, `open` `File` පිරිවෙන්ම ආපසු ලබා දේ; `File` `AsyncReadAtRent`, `AsyncWriteAtRent` සහ `AsDriverFile` යන සියල්ලම ප්‍රයෝජනය කරයි, විස්ථාපනය අනුව කියවීම ඛණ්ඩාංකය ඉදිරියට ගෙන නොයයි, කියවන්නන් ගණනාකෞන් එකම හැන්ඩ්ල් එක බෙදා ගත හැක.
- තියර් තුනක සමමුහුර්තතාව: `sync_data` දත්ත පමණක් බිමත යවයි, `sync_barrier` මෙටාදත්ත සමඟ බිමත යවයි, `sync_all` උෂ්මාංක ලිඛන කේෂ් පසු යයි (macOS හි `F_FULLFSYNC` යන අර්ථය).
- සෙක්ටර් ස්වයංක්‍රීය එකතු කිරීම: `DirectBufWriter` අභ්‍යන්තරව සෙක්ටර්-සංවෘත බෆර් එකක් ගනී, සම්පූර්ණ සෙක්ටර් එකක් ලියූ වහාම බිමත යවයි, `flush` විට `FlushMode` අනුව අවසාන කොටස සම්පූර්ණ කරයි—ශූන්‍ය පුරවුම, හෝ මුල් සෙක්ටර් කියවා එහි අගපැසුම් බයිට් රැක ගනී. උෂ්ම මාර්ගයේ කිසිදු තීර් ද්‍රව්‍ය බෙදා ගැනීමක් නැත.
- පූල-ප්‍රවාහ කියවීම/ලියීම: `FileBufReader` සහ `FileBufWriter` [BufPool](https://docs.rs/hio_buf) වෙතින් අවශ්‍යතාව අනුව ක්ෂේත්‍ර ඉෂ්ඨ කරන අතර, හිස් වූ පසු ආපසු ලබා දේ; නිවුල් හැසිරවුම් මතකය නොඅය කරයි.
- හරස් අවශ්‍යතා රහිත ශූන්‍ය පිටපත්: `send_file` `SendFileDriver`, `AsDriverFile` සහ `AsDriverSock` පමණක් සීමා කරයි, පළමුව ගොඩනැගුම සහ සොකට් එකම ඩ්‍රයිවර් එකෙන් එන බව පරීක්ෂා කර, භටපට් ස්ථරයට `sendfile`, `SPLICE` හෝ `TransmitFile` ආරම්භ කිරීමට භාර දේ; මෙම පැකේජය නිසා ඕනෑම ජාලක මාර්ග පැකේජයකට අවශ්‍යතාවයක් නැත.
- හැසිරවුම් රේඛීය මැට්ටේය: `close` හැසිරවුම පාහා කර ගෙන ධාවක අසමමුහුර්තව වසා දැමීම අපේක්ෂා කරයි; විනාශකාරකය `file_drop` හරහා ක්‍රියාකාරී ත්‍රේඩ් හි හැසිරවුම සමමුහුර්තව අත් හරවයි, ශුන්ය වෙන්කර ගැනීම්, ආධිකාරිකයක මත යැපීමකින් තොරව.

## ග්‍රාහක විලාසය

- `src/error.rs`: `FsError` හි `Io`, `InvalidSectorSize`, `DriverMismatch` අංශ, `Result` ආදේශය සහ `std::io::Error` වෙත පරිවර්තනය.
- `src/opt.rs`: `OpenOpt` දාමගත නිර්මාපක, කියවීම/ලිඛනය, නිර්මාණය, අපීති නිර්මාණය, පැතලීම, අනුපිපිණි, සෘජු ලිඛනය, කේෂ්-රහිත සහ අයිතිකරු අංක ආවරණය.
- `src/file.rs`: `File` හි විවෘත කිරීම, නියත සංසරණ, පුරවුම් කියවීම සහ හුදුක් ලිඛනය, සමමුහුර්තතාව, පැතලීම, වෙන් කිරීම, සඳහනුලුස්සුම, මෙටාදත්ත සහ වැසීම.
- `src/op.rs`: මුළු ගොඩනැගුම් කියවීම/ලිඛනය සහ දිටිනි මැඩපත්තර කළමනාකරණ නිදහස් ක්‍රියා කෞශල, ඩ්‍රයිවර් සහ මාවත ලබා ගනී.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` සහ `DEFAULT_MAX_INFLIGHT_COST`, I/O වර්ගය අනුව in-flight බයිට සීමා කරයි.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` සහ `FileBufWriter`, සහභාගි අවලම්බන නැවත උත්සාහ සහ සහකරණ ව්‍රත්තය.
- `src/ext.rs`: `ext` feature යටතේ පුළුල් ක්‍රියාකාරකම් — කාලදර්ශන, inode, පරාස අඹරුම් සහ hard link, symbolic link — අඩංගුයි.
- `src/watch.rs`: `watch` feature යටතේ `FileWatch`, directory නිරීක්ෂණය තනි ගොනු නාමයකට සංකෝචනය කරයි.
- `src/send_file.rs`: `send_file` සහ `send_file_fallback`.
- `examples/fs_direct.rs`: බෆර්-රහිත ලිඛනයේ ඒකක ධාවක කැප්පු ලිවීම, ඉන්පසු තටාකගත කියවන්නෙකු හරහා කියවා පරීක්ෂා කිරීමේ සම්පූර්ණ දර්ශනය.

## භාවිතය සහ අතුරුමුහුණත

පහත සම්පූර්ණව ධාවනය කළ හැකි උදාහරණය `examples/fs_direct.rs` ගේ අනුරූපයයි:

```rust
//! ක්ෂේත්‍ර-සංයුක්ත ලේඛකය මඟින් ඒක ඛණ්ඩ දිගැයුම් කුඩා කොටස් අබුෆර්ඩ ග්‍රාහකයකට ලියා, පසුව පූල-කියවුම්කරුවෙකු මඟින් ආපසු කියවයි.
//!
//! අනුකරණ පසුපසුපස පද්ධතිය උදාහරණය පුරා මතකය තුළ ග්‍රාහකය, එබැවින් සැබෑ විස්තාරකය වෙත ස්පර්ශ කිරීමකින් තොරව ඕනෑම පරිසරයක ධාවනය කළ හැක. සෑම ඉදිරියක්ම
//! පහත කුඩා ව්‍රත්තය මඟින් ධාවනය කරන අතර, ඉග්න්රුව හැසිරවුම්කරුවෙක් අවශ්‍ය නොවේ.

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

/// ලේඛකයට ලබා දෙන කුඩා කොටස් ප්‍රමාණය, ඕනෑම ක්ෂේත්‍ර-සංයුක්ත නොවන.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// උදාහරණ ලිවීමේ අගමාලය.
const DIR: &str = "/demo";

/// ව්‍රත්ත පියවර අතර `fut` ප්‍රමාණවත් කරයි, එය සම්පූර්ණ වන විට දක්වයි.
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
  // පසුපසුපස පද්ධතිය සපයා දක්වන විට ඉදිරියෙන්, අනුකරණ පසුපසුපස පද්ධතිය අබුෆර්ඩ ඉල්ලීම් ප්‍රතික්ෂේප කරයි.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // ඕනෑම දිගැයුමක කුඩා කොටස්, ප්‍රවාහ-එකතු කොට සම්පූර්ණ ක්ෂේත්‍ර බවට.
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
  // අවසාන ක්ෂේත්‍රයේ ශුන්‍ය පිරවීම තාර්කික දිගට අත්‍යාවි.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // එක් පූල ක්ෂේත්‍රයකින් ආපසු කියවයි, වර්ධිත බයිට එම නමුද ලැබේ.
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

## අපි

### විවෘත කිරීම

`OpenOpt` හි සෑම ක්‍රියා කෞශලයක්ම නිර්මාපකය කොටවා ආපසු ලබා දේ, `open` නිර්මාපකය භාර ගනිමින් විවෘත කිරීම සම්පූර්ණ කරයි. `direct(true)` භටපට් ස්ථරයට ස්වාභාවිකව බෆර්-රහිත සංසරණ ආරම්භ කිරීමට ඉල්ලයි; උෂ්මාංකය තෘප්තිමත් නොකළ විට විවෘත කිරීම පිරිවෙන්ම අසාර්ථක වේ, සැනසිලිදායක ලෙස පේජ් කේෂ් වෙත ආපසු යන්නේ නොව, ප්‍රයෝජකාංශිකයාගේ අඩු කළ අංශ සෑම විටම ධාවනය කළ හැකි අයුරු පවතී.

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

`raw_opt` මූලික `hio_trait::OpenOpt` ලබා ගනී, `driver` බැඳුණු ද්‍රවාහකය ලබා ගනී.

### නියත සංසරණ සහ ගබඩා නිරපදානය

`File::read_at` සහ `write_at` එක එක transfer එකක් ආරම්භ කර, සැබෑ බයිට සංඛ්‍යාව සහ buffer ලබා දේ. `read_exact_at` සහ `write_all_at` internal loop එකකින්, සෑම වරෙකම තවදුරටත් සැකසුණු නොමග සෙක්ෂනය එකම buffer view එකට පමණක් දෙන අතර, මුළු ක්‍රියාවලියේම බයිට පිටපත් නොකරයි. `readv_at` සහ `writev_at` driver `FsExtDriver` implement කරන අවශ්‍යතාවය ඇත; scatter-gather buffer accept කර `&self` මගින් call කරයි. `read_to_end(off, prealloc_max)` නියමිත offset එකේ සිට ගොනු අවසානය දක්වා read කරයි.

`sync_data`, `sync_barrier`, `sync_all` පවතිතා ධාරිතා තුනට අනුරූප වේ; `set_len` කපා දැමීම හෝ සුදුසුම් කිරීම, `allocate` ප්‍රමාණය නොවැඩි කෙරේ ද අවකාශය වෙන් කරයි, `advise` ප්‍රවේශ ප්‍රතිචාරයන් සඳහන් කරයි, `stat` ලක්ෂණ දත්ත කියවයි, `close` හැසිරවුම පාහා කර ගෙන අත් හැර දැමීම අපේක්ෂා කරයි; විනාශකාරකය `file_drop` හරහා සමමුහුර්තව ආපසු ලබා දේ, මාර්ග දෙකෙන් දෛශික හිස් නොවේ.

`File::open` කියවීම-මාත්‍ර ආකාරයෙන් විවෘත කරයි, `File::create` ලියා පැතලයි, `File::from_raw` භටපට් ස්ථරය විසින් මීට පෙර විවෘත කරන ලද හැන්ඩ්ල් එක ගනී.

### I/O නිර්දේශනය

`IoSched` `IoClass` සහ `IoOpKind` අනුව in-flight බයිට සීමා කරන අතර, budget ඉක්මවා ගිය ඉල්ලීම් පළමුව suspend කරනු ලෙයි; ඉවර වූ I/O quota ආපසු ලැබුණු පසු ඉදිරියට යවයි.

- `new(max_inflight_cost)` සහ `with_default` මගින් scheduler නිර්මාණය කරන අතර, `DEFAULT_MAX_INFLIGHT_COST` 4 MiB වේ.
- `acquire` `IoPermitFut` return කරන අතර, `IoPermit` ලැබුණු පසු ක්‍රියාකාරකම් ආරම්භ කළ හැකිය.
- `read_at`, `write_at`, `readv_at`, `writev_at` අවසරය ඇතුළත අදාළ නිශ්චිත-ස්ථාන ප්‍රේෂණ සිදු කරයි; සිව්වන්ම `&File<D>` පමණක් පිළිගන්නා අතර, එකම හැන්ඩ්ලයක විවිධ ඉස්ථානවල කියවීම් සහ ලිවීම් සමකාලීනව සිදු කළ හැකිය; `readv_at` සහ `writev_at` සඳහා `FsExtDriver` ද අවශ්‍ය වේ.
- `set_share`, `share`, `set_class_cfg` මගින් I/O වර්ගය සෑම එකක share සහ cost parameter සකසයි.

### පුළුල් ක්‍රියාකාරකම්

`ext` සබල කළ පසු, `hio_fs::ext` `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` සහ `unsafe fn from_raw` සපයයි. පරාස අඹරුම් සහ බන්ධන ක්‍රියාකාරකම් `FsExtDriver` අවශ්‍ය කරයි.

`watch` සබල කළ පසු, `FileWatch::open` driver, path සහ `WatchFilter` accept කරන අතර, `next` directory events caller provide කරන `Vec<DirEvent>` එකට ලිව්ව අතර, `close` නිරීක්ෂණය මුදාහැරයි.

### සෙක්ටර් ලිඛනය

`DirectBufWriter::new` 4KB සෙක්ටර් භාවිතා කරයි, `with_sector` 4KB ට වඩා අඩු නොවන ඕනෑම 2 හි බලයක් ගනී, අවලංගු අගයන් `FsError::InvalidSectorSize` ආපසු ලබා දේ.

`write` ඕනෑම දිගකුත් කැප්පුවක් ගනී, සම්පූර්ණ සෙක්ටර් එකක් ලියූ වහාම බිමත යවයි; `flush` අවසාන කොටස සම්පූර්ණ කරයි, ඉන්පසු තවත් ලිඛනයට ඉඩ ඇත; `close` සම්පූර්ණ කර, අවශ්‍යනම් ලිඛිත දිගට පැතලා සහ වසයි. ලිඛනය අසාර්ථක වූ විට එම සෙක්ටර් අභ්‍යන්තරව තාවකාලිකව තබා ගනී, අනතුරු ඉන් `write` හෝ `flush` එක පළමුව නැවත උත්සාහ කරයි, ප්‍රයෝජකාංශිකයා නැවත ඉවත් කිරීම අවශ්‍ය නොවේ.

`flush_mode` සම්පූර්ණ කිරීම් ආකාරය තෝරයි: `FlushMode::ZeroPad` ශූන්‍ය පුරවුම පමණක් කරයි, `FlushMode::ReadModifyWrite` මුල් සෙක්ටර් කියවා, තාර්කික අවසානයෙන් පසු ඇති බයිට් රැක ගනී. `sync_on_flush` සෑම බිමත යැවීමකටම උෂ්මාංක ලිඛන කේෂ් දක්වා යන අයුරු කරයි. `exact_len` ගොඩනැගුමේ දිග තාර්කික ලිඛන දිගට සමාන වන අයුරු කරයි, ශූන්‍ය පුරවුම් ආකාරයේදී පමණක් ඵලදායී වේ—කියව-වෙනස්-ලිය එය මෙරා සෙක්ටර් අගපැසුම රැකීම සඳහාය.

### තටාකගත ප්‍රවාහ කියවීම/ලිඛනය

`FileBufReader::new` 64KB කොටස් භාවිතා කරයි, `with_class` `SizeClass` නියම කරයි. `fill_buf` වර්තමාන කවුළුව භාර ගනී, `consume` පෙරසූත්‍ර ආපසු දේ, `read` සහ `read_exact` ප්‍රයෝජකාංශිකයාගේ කැප්පුවට පිරිවෙන්ම පිටපත් කරයි. කවුළුව හුදුක් වූ වහාම බෆර් ආපසු දේ; `release_idle` තවම හුදුක් වූ නොමැති කවුළුව ද බෆර් තටාකයට ආපසු දේ, සහ ගොඩනැගුම විස්ථාපනය නොකියවුනු බයිට් දක්වා ආපසු ගෙන යයි, ඊළඟ කියවීමේදී ඒවා නැවත ලැබේ.

`FileBufWriter::new` සහ `with_class` භාවිතය සමානයි. `write_all` බයිට් තටාක කොටසකට තාවකාලිකව තබයි, ලියුණු විට ඉවත් කරයි; `flush` ඉතිරි බයිට් ඉවත් කර සහ බෆර් ආපසු දේ. කෙටි කියවීම් නතර වූ විස්ථාපනයෙන් දිගටම කියවයි, `Interrupted` අභ්‍යන්තරව නැවත උත්සාහ කරයි, බෆර් කොටස් නැවත භාර නොගනී.

බෆර්-රහිත ගොඩනැගුම් `DirectBufWriter` සමඟ භාවිතා කරන්න: තටාකගත ලිඛකයා `flush` විට සෙක්ටර් එකකට අඩු දිගක් පමණක් ඉවත් කරයි.

### ශූන්‍ය පිටපත් ගොඩනැගුම් සංසරණ

`send_file` `AsDriverFile` සහ `AsDriverSock` ගනී, දෙක එකම ඩ්‍රයිවර් එකට අයත් බව පරීක්ෂා කර න්‍යුලීය සංසරණ චක්‍රයට ආරම්භ කරයි, ඉල්ලූ දිග ලැබුණු විට හෝ ගොඩනැගුම අවසන් වන තුරු, සැබෑ සංසරිත බයිට් ගණන ආපසු ලබා දේ.

`send_file_fallback` `AsyncWriteRent` පමණක් ඇති සංසරණවලට: 64KB ට බෆර් තටාකයෙන් කොටස් භාර ගනී, කියවූ දේ ලියයි, කොටස් සෑම ඉවත් කිරීමකින් පසු ආපසු දේ. සෑම කියවීමක ලිඛනයට හැකි පරාසය ඉල්ලූ පරාසයට සීමා වේ, ඩ්‍රයිවර් එක ඉල්ලූ පරාසයෙන් ඔබ්බට කියවන්නේ නැත.

### නිදහස් ක්‍රියා

`read` මුළු ගොඩනැගුම කියවයි, `write` මුළු ගොඩනැගුම ඉවත් කරයි, `metadata` මාවතේ මෙටාදත්ත කියවයි, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` සහ `read_dir` සමාන නමක දිටිනි ක්‍රියා ආවරණය කරයි, `list_file_li` දිටිනිය තුළ සාමාන්‍ය ගොඩනැගුම් නම් පමණක් ආපසු ලබා දේ.

## කාර්ය සාධන ඇගයීම් විස්තර

${ ./bench/detail.md }
