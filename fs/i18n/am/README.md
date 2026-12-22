# hio_fs

የ hio አሲንክ ፋይል ሲስተም ደረጃ።

በአንድ ማከፋፍያ፣ በጥቅል የቅርፁ ማስተላለፊያዎች እና በነፃ-ዓመላፍቶች ስብስብ፣ የማከማቻ-ሞተር ለዲስክ ያስፈልገውን ሁሉንም ጉዳይ ያሳካል፦ በቅርፁ ማንብብ/ጻፍ፣ ሶስት-ደረጃ ቋሚነት፣ ቦታ-መያዝ፣ የካሽ-ምልክቶች፣ የመሳጥ-ፈጸማ፣ ስም-መቀየር እና ዝርዝር።

በዚህ ገምጋም-ክፈት ሁሉም ውስጥ ምንም የኦፕሬቲንግ-ሲስተም ሁኔታዊ-ምርጫ የለም፤ ተመሳሳይ ጥረት ብቻ ግን የማሳ-ምሳሌ፣ kqueue፣ io_uring እና IOCP በክፍተኛ-ዋና-ገጽታዎችን ማሳደግ ይችላል።

የመክፈት-ማደሊያዎች ለተወሰነ ግራፊቨር ተጣብተው በቀጥታ `File` ይመልሳሉ። `File` የቅርፁ-ማስተላለፊያ ባህሪን ያከፍላል፤ አጠቃላይ ረክሳቶች ልዩ ግራፊቨር ዋና-ገጽታዎችን ማጠራጠር አያስፈልጋቸውም።

`DirectBufWriter` ማንኛውንም ረዘም ያላቸውን ትንሽ ክፍሎችን ወደ ሙሉ ሰክተር ይጣመራል፣ ያለ-ጥሪ ሁኔታ ላይ የተከፈተውን ፋይል ይጻፋል። `FileBufReader` እና `FileBufWriter` እያንዳንዳቸው ከኮህ-ጊብ ጥቅል ብቻ ይቀበላሉ፤ ሳለታው ሲቆም ኮህ-ጊብ አይይዝም።

`send_file` ፋይል እና ሶኬት በአንድ ግራፊቨር ስር ሲሆን ብቻ የኪነል-ማስተላለፊያ ይጀምራል፤ `send_file_fallback` ለsendfile የሌላቸው በክፍተኛ-ዋና-ገጽታዎች ኮህ-ጊብ መስፋፋት ይሰጣል።

ሁሉም የመንገድ-ፓራሜትሮች የራሳቸውን ዕድገት-ልፋት አላቸው። አጭር-ህይወት ንግግር-መንገዶች ግራፊቨሩን የቁርጥራጭ-ጊዜ ያለመጨመር ለማንኛውም ዓመላፍት በቀጥታ ሊሰጡ ይችላሉ።

`std` በነባሪነት ይነቃል፤ ለ `Path`/`OsString` ምቹ በይነገጾችን እና ከ `std::io::Error` ጋር በሁለት አቅጣጫ መለዋወጥን ይሰጣል፤ ሲጠፋ በ `no_std + alloc` ይገነባል፣ መንገዶችም በ `PathArg` ይተላለፋሉ። `ext` የተስፋፉ ሜታዳታዎችን፣ የክልል መቆለፊያዎችን፣ scatter-gather I/O እና የአገናኝ ኦፕሬሽኖችን ያነቃል፣ `watch` ደግሞ `FileWatch`ን ያነቃል፤ ሁለቱም `std` ይፈልጋሉ።

## የአፈጻጸም ግምገማ

${ ./bench.md }

## ዋና ዋና ባህሪያት

- ግራፊቨር ማጣቀሻ፦ `OpenOpt::new(driver)` ግራፊቨሩን ያስታወሻል፣ `open` በቀጥታ `File` ይመልሳል፤ `File` በአንድ ጊዜ `AsyncReadAtRent`፣ `AsyncWriteAtRent` እና `AsDriverFile` ያከፍላል፤ በቅርፁ ማንብብ ኩርሰርን አይጨምርም፣ ብዙ ጸያፊዎች ተመሳሳይ ሳለታን ሊጋሩ ይችላሉ።
- ሶስት-ደረጃ አስተላኪያ፦ `sync_data` ዋና-ንጽፈት ብቻ ይፈላል፣ `sync_barrier` ሜታ-ዳታንም ይጨምረው ወደ ዲስክ ያጠፋል፣ `sync_all` ከመሣሪያ-ጥሪ-ካሽ ወደፊት ይሄዳል (በmacOS ላይ ይህ `F_FULLFSYNC` ነው)።
- ሰክተር-ኦቶማቲክ-ጥምቀት፦ `DirectBufWriter` ውስጣ የሰክተር-ተስላል ኮህ-ጊብ ይይዛል፣ ሙሉ ሰክተር ሲጠራ ወዲያውኑ ወደ ዲስክ ይፈላል፣ `flush` በ `FlushMode` መሰረት ከመጨረሻውን ክፍል ያጣፋል — ኛ-ማላቀቅ፣ ወይም መገንዘቢያውን ሰክተር ተመላሽ በመጺን ላኑን ባይቶችን ይጠብቃል። በብራሣ-ዘመን ላይ ሕዊ-ማከማቸያ የለም።
- የጥርታ ፈሳሪ መነበብ እና ጻፊ፡ `FileBufReader` እና `FileBufWriter` ከ [BufPool](https://docs.rs/hio_buf) ፊልዶችን በሕቶ ይወርራሉ፣ ሲያልቁ ይመልሳሉ፣ ባዶ መደወቂያዎች ግልጽ ማስኬት አይወስዱም።
- ያለ-ጋራ-ማከማቸያ ነፃ-አገናዎታት፦ `send_file` `SendFileDriver`፣ `AsDriverFile` እና `AsDriverSock` ብቻ ይገድባል፣ መጀመሪያ ፋይል እና ሶኬት ከተመሳሳይ ግራፊቨር መምጣቱን ያረጋግጣል፣ ከዚያም ለበክ-ኤንድ `sendfile`፣ `SPLICE` ወይም `TransmitFile` እንዲነቃ ያስቀምጣል፤ ስለዚህ ይህ ስብስብ ከማንኛውም የአውቃ-ገናዎታ-ስብስብ ጋር አይገፋፋም።
- ሕብሪ ሊንያር ኦክቹመንት፦ `close` ሕብሪ ይወስድ ንዳይቫይተር ብኣሲንክሮኖስ ክዕጸው ይጽበ፤ ዲስትሩክሽን ድማ ብ `file_drop` ኣብ ዝተደጋፈ ቲከስት ብሳንክሮኖስ ሕብሪ ይፈትሕ፣ ዜሮ ኣሊኦኬሽን፣ ኤክዚኩተር ኣይጽዓሮን።

## የፋይል አቀማመጥ

- `src/error.rs`፡ የ`FsError` `Io`፣ `InvalidSectorSize`፣ `DriverMismatch` ክፍሎች፣ የ`Result` አሉይምና እና ወደ `std::io::Error` መቀየሪያ።
- `src/opt.rs`፦ `OpenOpt` ተከታታይ-ማሳሰቢያ፣ ማንብብ/ጻፈ፣ ፈጸማ፣ ልዩ-ፈጸማ፣ ጭንቅጥ፣ መጨረስ፣ ቀጥታ-ጻፍ፣ ካሽ-ከፍተኛ እና የፈቃድ-ብሮቻትን ያቸፍላል።
- `src/file.rs`፦ `File` ማከፈት፣ የቅርፁ ማስተላለፊያ፣ ጥሪ-ማንብብ እና ማጻፊያ-ጻፈ፣ አስተላኪያ፣ ጭንቅጥ፣ ቦታ-መያዝ፣ ምልክት፣ ሜታ-ዳታ እና ማዕጆት።
- `src/op.rs`፦ ሙሉ-ፋይል ማንብብ/ጻፈ እና የመሳጥ-አስተዳደር ነፃ-ዓመላፍቶች፣ ግራፊቨር እና መንገድ ይቀበላሉ።
- `src/sched.rs`: `IoSched`፣ `IoPermit`፣ `IoPermitFut` እና `DEFAULT_MAX_INFLIGHT_COST`፤ በ I/O ምድብ መሰረት በመተላለፍ ላይ ያሉ ባይቶችን ይገድባል።
- `src/buf_io/`፡ `DirectBufWriter`፣ `FlushMode`፣ `FileBufReader` እና `FileBufWriter`፣ የተጋራ መታገሻ ግጭት እና ጊዜያዊ ምክፈታ ድምጹይ።
- `src/ext.rs`: በ `ext` ባህሪ ስር ያሉ የተስፋፉ ኦፕሬሽኖች፣ ጊዜ ማህተሞችን፣ inodeን፣ የክልል መቆለፊያዎችን፣ ሃርድ ሊንኮችን እና ሲምቦሊክ ሊንኮችን ያካትታሉ።
- `src/watch.rs`: በ `watch` ባህሪ ስር ያለው `FileWatch` የዳይሬክቶሪ ክትትልን ወደ አንድ የፋይል ስም ያዝናል።
- `src/send_file.rs`፦ `send_file` እና `send_file_fallback`።
- `examples/fs_direct.rs`፦ ያለ-ጥሪ ጻፈት ያል-ግማሽ ክፍሎች፣ ከዚያም በኮህ-ጊብ ጸያፊ ተመላሽ ማንብብ-መርመራ የሙሉ-አጠቃላይ ምሳሌ።

## ጥቅም እና መገባደጥ

ከታች ያለው ሙሉ-ሥራ-ማለት ከ `examples/fs_direct.rs` ጋር ይጣጣማል፦

```rust
//! በጂንደር ልኬት ጻግጫኛ ራዕዩን ክፍሎች ወደ ያልተዋገዙ ፋይሎች ጻፍ፣ ከዚያም በጥርታ ማንበሪያ ተመልሶ ያንብብ።
//!
//! አሳቢው መሠረታዊ ሥርዓት ሙሉውን ምሳሌ በማስታወሻ ውስጥ ይጠብቃል፣ ስለዚህ ሙታን የፋይል መግለጫዎችን ሳይጠጣ በማንኛውም ሁኔታ ሊሠራ ይችላል። እያንዳንዱ future በ
//! በታች ያለው ትንሽ ድምጹይ ይነቀሳቀሳል፣ የአሠራሪ crate አያስፈልግም።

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

/// ወደ ጻግጫኛ የሚቀርበው የፊልድ መጠን፣ ሁሉም በፓጀት አይዛመዱም።
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// ምሳሌው የሚጻፈበት ዶርሚ።
const DIR: &str = "/demo";

/// በድምጹይ ደረጃዎች መካከል `fut` ይጠይቁ፣ እስከ ማጠናቀቁ ድረስ ይነቀሳቀሱ።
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
  // መሠረታዊ ሥርዓቱ እቅድ ያለፈውን ባዶ ማከል ለማገናዘብ ከመፈጠሩ በፊት፣ አሳቢው መሠረታዊ ሥርዓት ያልተዋገዘ ግብቦችን ይገዳዳል።
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // ማንኛውንም ርጥዝ ያላቸው ፊልዶች፣ በፈሳሪ ግጭት ወደ ሙሉ ፓጀት ይገጣጠማሉ።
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
  // የመጨረሻውን ፓጀት ዜሮ መሙሌት ወደ ሥርዓታዊ ርጥዝ ይቆራል።
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // በአንድ ጊዜ በአንድ የጥርታ ፊልድ ተመልሶ ሲነበብ፣ በትክክል ያንብት ባይቶች ይገኛሉ።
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

## ክፈት-ገምጋም

### ማከፈት

`OpenOpt` ሁሉም ዘዴዎች ገንባታ-ዋና ሳላፋትን ይጠቀማሉ እና ይመልሳሉ፣ `open` ገንባታ-ዋናን ተጠቅሞ ማከፈቱን ያጠናል። `direct(true)` በክፍተኛ-ዋና-ገጽታ ግሌ-ተፈጥሮ ያለ-ጥሪ ማስተላለፊያ እንዲነቃ ይጠይቃል፤ መሣሪያው ሊያደግ ሲቻል ማከፈቱ በቀጥታ ይሳራል፣ በደፊ-ደፊ መዋጥ ፍጥረኛ ወደ ገጽ-ካሽ ማስመላሽ ያለመጠቀም፤ ስለዚህ የተጠቃሚ-ኩርጥ ክፍል ሁልጊዜ ይደርስ።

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

`raw_opt` መሠረታዊውን `hio_trait::OpenOpt` ያውርዳል፣ `driver` የተገጣጠመውን መሥሪት ያውርዳል።

### የቅርፁ ማስተላለፊያ እና የማከማቻ አስተዳደር

`File::read_at` እና `write_at` እያንዳንዳቸው አንድ ማስተላለፊያ ይጀምራሉ፣ ትክክለኛውን የባይት ብዛት እና ባፈሩን ይመልሳሉ። `read_exact_at` እና `write_all_at` በውስጣቸው በዑደት ይሰራሉ፤ በእያንዳንዱ ዙር ያልተሰራውን ክፍል ብቻ ለተመሳሳዩ ባፈር እይታ ይሰጣሉ፣ በሂደቱ ሁሉ ምንም ባይት አይቀዱም። `readv_at` እና `writev_at` ደራቢው `FsExtDriver`ን እንዲተገብር ይፈልጋሉ፣ scatter-gather ባፈሮችን ይቀበላሉ እና በ `&self` ይጠራሉ፤ `read_to_end(off, prealloc_max)` ከተሰጠው ኦፍሴት ጀምሮ እስከ ፋይሉ መጨረሻ ያነባል።

`sync_data`፣ `sync_barrier`፣ `sync_all` ሰለስተ ደረጃ ፐርሳይስተንስ ይውክሉ፤ `set_len` የጭጋግ ወይ ይስፍሕ፣ `allocate` ቦታ ይድግፍ ግን ፋይል ኣይመልሕን፣ `advise` ኣገልጋሊ ኣክሰስ ፓተርን ይሕብር፣ `stat` ሜታዳታ የንብብ፣ `close` ሕብሪ ይወስድን ይፈትሕ ማኺሩ ክጽበን፤ ዲስትሩክተር ድማ ብ `file_drop` ብሳንክሮኖስ ይምለስ፣ ክልቲኡ መገዲ ዴስክሪፕተር ኣይጥፍእን።

`File::open` በማንብብ-ብቻ ይከፍታል፣ `File::create` ጻፈት እና ማጭንቅጥ፣ `File::from_raw` በበክ-ኤንድ የተከፈተውን ሳለታ ይቀበላል።

### የ I/O መርሃግብር

`IoSched` በ `IoClass` እና `IoOpKind` መሰረት በመተላለፍ ላይ ያሉ ባይቶችን ይገድባል፤ በጀቱን ያለፉ ጥያቄዎች መጀመሪያ ይታገዳሉ፣ የተጠናቀቀ I/O መጠኑን ሲመልስ በኋላ ይፈታሉ።

- `new(max_inflight_cost)` እና `with_default` መርሃግብር ይፈጥራሉ፣ `DEFAULT_MAX_INFLIGHT_COST` ደግሞ 4 MiB ነው።
- `acquire` `IoPermitFut` ይመልሳል፤ `IoPermit` ካገኘ በኋላ ኦፕሬሽኑን መጀመር ይችላል።
- `read_at`፣ `write_at`፣ `readv_at` እና `writev_at` በፈቃዱ ወሰን ውስጥ ተዛማጅ የተወሰነ ቦታ ዝውውርን ያከናውናሉ፤ አራቱም `&File<D>`ን ብቻ ይቀበላሉ፣ በአንድ ሃንድል ላይ በተለያዩ ማዛወሪያዎች የሚደረጉ የማንበብና የመጻፍ ሥራዎች በአንድ ጊዜ ሊከናወኑ ይችላሉ፤ `readv_at` እና `writev_at` እንዲሁም `FsExtDriver`ን ይፈልጋሉ።
- `set_share`፣ `share` እና `set_class_cfg` የእያንዳንዱን I/O ምድብ ድርሻ እና የወጪ ፓራሜትሮች ያስተካክላሉ።

### የተስፋፉ ኦፕሬሽኖች

`ext` ከነቃ በኋላ `hio_fs::ext` `birthtime_ns`፣ `ino`፣ `try_lock_range`፣ `unlock_range`፣ `read_link`፣ `symlink`፣ `hard_link`፣ `set_time` እና `unsafe fn from_raw` ይሰጣል። የክልል መቆለፊያዎች እና የአገናኝ ኦፕሬሽኖች `FsExtDriver` ይፈልጋሉ።

`watch` ከነቃ በኋላ `FileWatch::open` ደራቢውን፣ መንገዱን እና `WatchFilter`ን ይቀበላል፤ `next` የዳይሬክቶሪ ክስተቶችን በጠሪው በሚሰጠው `Vec<DirEvent>` ውስጥ ይጽፋል፤ `close` ክትትሉን ይለቅቃል።

### የሰክተር ጻፈት

`DirectBufWriter::new` 4KB ሰክተር ይጠቀማል፣ `with_sector` 4KB ሆነ ወይም ከዚያ ላይ ሲሆን 2 ያሉ ኃይሎችን ይቀበላል፣ ስሜራት ዋጋዎች `FsError::InvalidSectorSize` ይመልሳሉ።

`write` ማንኛውንም ረዘም ያለውን ክፍል ይቀበላል፣ ሙሉ ሰክተር ሲጠራ ወዲያውኑ ወደ ዲስክ ይፈላል፤ `flush` ከመጨረሻውን ክፍል ያጣፋል፣ ከዚያም ሌላ ጻፈት ይቀጥላል፤ `close` ያጣፋል፣ በሁኔታ ለጻፈት-ረዘም ይጭንቅጣል እና ያዘጋ። ጻፈት ሲጋጭ ሰክተር በውስጥ ባልተሰራ ሁኔታ ይቆያል፣ ቀጣዩ `write` ወይም `flush` መጀመሪያ ሌላ ጊዜ ይሞክራል፣ ተጠቃሚው እንደገና ማስቀመጥ አያስፈልገውም።

`flush_mode` የማጣፊያ መንገድን ይግላጃል፦ `FlushMode::ZeroPad` ኛ-ማላቀቅ ብቻ ያደርጋል፣ `FlushMode::ReadModifyWrite` መጀመሪያ መገንዘቢያውን ሰክተር ይጺናል፣ በጂኦ-መጨረሻው በኋላ ካሉ ባይቶችን ይጠብቃል። `sync_on_flush` ሁሉንም ጻፈት-ወደ-ዲስክ ወደ መሣሪያ-ጥሪ-ካሽ እንዲሄድ ያደርጋል። `exact_len` የፋይል ረዘም ትክክል የጂኦ-ጻፈት ረዘም እንዲሆን ያደርጋል፣ ኛ-ማላቀቅ ስር ብቻ ይሰራል — ጺን-አስተካካይ-ጻፈት ለሰክተር-መጨረሻ መጠበቅ ነበረው።

### ኮህ-ጊብ ስትሪም ማንብብ/ጻፈት

`FileBufReader::new` 64KB ቁርጥራጭ ይጠቀማል፣ `with_class` `SizeClass` ያሳያል። `fill_buf` የአሁን መስኮቱን ይቀበላል፣ `consume` የፊት-ክፍልን ይመልሳል፣ `read` እና `read_exact` በቀጥታ ወደ ተጠቃሚው ክፍል ይቀዘፋሉ። መስኮቱ ሲጠፋ ወዲያውኑ ኮህ-ጊብን ይመልሳል፤ `release_idle` ያልተጸባ ክፍል-መስኮቻትንም ወደ ኮህ-ጊብ ይመልሳል፣ ፋይል-ቅርፁን ወደ ያልተጸበ ባይቶች ይመልሳል፣ ቀጣዩ ማንብብ እንደገና ያገኛቸዋል።

`FileBufWriter::new` እና `with_class` ተመሳሳይ ጥቅም አላቸው። `write_all` ባይቶችን ወደ ኮህ-ጊብ ቁርጥራጭ ይያዛል፣ ሲሞላ ወዲያውኑ ያቀርባል፤ `flush` የቀሩ ባይቶችን ያቀርባል እና ኮህ-ጊብን ይመልሳል። ጥቂት-ማንብብ ከቆመው ቅርፁ ተመላሽ ይጸኛል፣ `Interrupted` በውስጥ ሌላ ጊዜ ይሞካል፣ ኮህ-ጊብ ቁርጥራጭ ስለዚህ እንደገና አይቀበልም።

ያለ-ጥሪ ፋይል ለ `DirectBufWriter` ይጣጣማል፦ ኮህ-ጊብ ጻፊዎች በ `flush` ሰክተር ጠቅል ያልሆነ ረዘም ሊያቀርቡ ይችላሉ።

### ያለ-ጋራ-ማከማቸያ ፋይል-ማስተላለፊያ

`send_file` `AsDriverFile` እና `AsDriverSock` ይቀበላል፣ ሁለቱም ከተመሳሳይ ግራፊቨር መምጣቱን በማረጋገጥ የኪነል-ማስተላለፊያዎችን በማጥለፍ ይጀምራል፣ እስከ ጠያቃ-ረዘም እስኪገባ ወይም ፋይል-መጨረሻ ሲገኝ፣ ትክክለኛ ማስተላለፊያ ባይቶችን ይመልሳል።

`send_file_fallback` `AsyncWriteRent` ብቻ ያላቸው ማስተላለፊያ ለት፦ በ 64KB ከኮህ-ጊብ ቁርጥራጭ ይቀበላል፣ ሲያንብብ ወዲያውኑ ይጻፋል፣ ቁርጥራጭው በእያንዳንዱ ክፍል በኋላ ይመልሳል። ሁሉም ማንብብ-ጥረት ወደ ጠያቃ-ክፍል ይጠቀላል፣ ግራፊቨሩ ከክፍሉ ውጭ ማንብብ አይጀምርም።

### ነፃ ዓመላፍቶች

`read` ሙሉውን ፋይል ይጺናል፣ `write` ሙሉውን ፋይል ይሸፍታል፣ `metadata` የመንገድ ሜታ-ዳታ ይገኛል፣ `create_dir`፣ `create_dir_all`፣ `remove_file`፣ `remove_dir`፣ `rename`፣ `sync_dir` እና `read_dir` ተመሳሳይ-ስም የመሳጥ ዓመላፍቶችን ይገልጻሉ፣ `list_file_li` በመሳጥ ውስጥ ካሉ ዋና-ፋይሎች ስሞችን ብቻ ይመልሳል።

## የአፈጻጸም ግምገማ ዝርዝር

${ ./bench/detail.md }
