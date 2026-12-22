# hio_fs

ស្រទាប់ប្រព័ន្ធផ្លូវថ្នល់ឯកសារអស៊ីនករុងរបស់ hio។

វាគ្របដណ្តប់តម្រូវការទាំងអស់របស់ storage engine ទៅកាន់ឌីសក្តិច ដោយការបើកម្តង ការផ្ទេរកំណត់ទីតាំងមួយគូ និងការប្រើប្រាស់សេរីមួយក្រុម៖ អាន/សរសេរតាម offset, ភ្នុទទុក 3 កម្រិត, ក្តាប់ស្ថាន, ជូនដំណឹងកាស, បង្កើតថត, ប្តូរឈ្មោះ និងបង្ហាញបញ្ជី។

ក្នុង interface ទាំងមូលមិនមាន conditional compilation សម្រាប់ប្រព័ន្ធសកម្មទេ ការប្រើប្រាស់ដូចគ្នាមួយអាចបញ្ជា backend ប្រភេទការពិពណ៌នា memory បាន ក៏អាចបញ្ជា kqueue, io_uring និង IOCP backend បានដែរ។

ជម្រើសបើកត្រូវបានចំណតទៅ driver មួយ និងត្រឡាប់វិញ `File` ផ្ទាល់។ `File` អនុវត្តលក្ខណៈកម្សត់កំណត់ទីតាំង ឯក្តីជំនួយទូទៅមិនចាំបាច់បញ្ជាក់អត្ថប្រភេទ driver ជាក់លាក់ទេ។

`DirectBufWriter` រៀប slice ខ្នាតខ្លីវែងប៉ុនណាជាន់ sector ពេញ រួចសរសេរទៅ file ដែលបើកដោយរបៀបមិនមានកាស។ `FileBufReader` និង `FileBufWriter` រាល់ដងវិញយក block មួយគត់ពី buffer pool ពេល handle ឈប់ប្រើប្រាស់ វាមិនប្រើ buffer ទៀតទេ។

`send_file` ចាប់ផ្តើមការផ្ទេរក្នុង kernel ត្រឹមតែពេល file និង socket ស្ថិតក្នុង driver ដូចគ្នា ឯ `send_file_fallback` ផ្តល់ការផ្ទេរតាម buffer pool សម្រាប់ backend ដែលគ្មាន sendfile។

ប៉ារ៉ាម៉ែត្រ path គ្រប់យ៉ាងមានវដ្តជីវិតដាច់ដោយឡែកពីគ្នា។ Path ដែលមានវដ្តជីវិតខ្លីអាចប្រគូនទៅការប្រើប្រាស់ណាមួយបានផ្ទាល់ ដោយមិនចាំបាច់ពន្យារការវិញយក driver ទេ។

`std` បើកដោយលំនាំដើម ផ្តល់ចំណុចប្រទាក់ងាយស្រួល `Path`/`OsString` សម្រាប់បំប្លែងទៅវិញទៅមកជាមួយ `std::io::Error`។ បិទហើយ បង្កើតដោយ `no_std + alloc` ផ្លូវបញ្ចូលតាម `PathArg`។ `ext` បើក metadata បន្ថែម ចាក់សោតំបន់ I/O ចាយសាយ-ប្រមូល និងប្រតិបត្តិការតំណ `watch` បើក `FileWatch` ទាំងពីរទាមទារ `std`។

## ការវាយតម្លៃសមត្ថភាព

${ ./bench.md }

## លក្ខណៈសំខាន់

- Driver ជា context៖ `OpenOpt::new(driver)` ចងចាំ driver, `open` ត្រឡាប់វិញ `File` ផ្ទាល់។ `File` អនុវត្ត `AsyncReadAtRent`, `AsyncWriteAtRent` និង `AsDriverFile` អានតាម offset មិនជំរុញ cursor, អ្នកអានច្រើនអាចប្រើប្រាស់ handle ដូចគ្នាបាន។
- ការ sync 3 កម្រិត៖ `sync_data` គ្រាន់តែ flush ទិន្នន័យ, `sync_barrier` យក metadata ទៅសរសេរលើឌីសក្តិច, `sync_all` ធ្វើដល់ឆ្លងកាសសរសេររបស់ឧបករណ៍ (លើ macOS គឺ `F_FULLFSYNC`)។
- ការតភ្ជាប់ sector ដោយស្វ័យប្រវត្តិ៖ `DirectBufWriter` រក្សា buffer មួយត្រូវនឹង sector នៅក្នុងខ្លួន ពេលសរសេរ sector ពេញវាសរសេរទៅឌីសក្តិចភ្លាម ពេល `flush` វាបំពេញ block ចុងក្រោយតាម `FlushMode` — zero-fill ឬអាន sector ដើមត្រឡប់វិញដើម្បីរក្សា bytes ខាងក្រោយ។ Hot path គ្មានការបង្កើត memory លើ heap។
- ការអាន និងសរសេររាល់ដូចស្ត្រីមប្រើផ្ទាំង៖ `FileBufReader` និង `FileBufWriter` កម្ចីដក់ពី [BufPool](https://docs.rs/hio_buf) តាមតម្រូវការ បង្វិលត្រឡភ្លាមពេលទទេ ដៃស្មាដែលទទេមិនប្រើ memory ទេ។
- Zero-copy ដោយគ្មាន cross-dependency៖ `send_file` កំណត់ត្រឹម `SendFileDriver`, `AsDriverFile` និង `AsDriverSock` ដើម្បីផ្ទៀងផ្ទាត់ file និង socket មកពី driver ដូចគ្នា រួចប្រគូន backend ធ្វើឱ្យ `sendfile`, `SPLICE` ឬ `TransmitFile` ដំណើរការ។ ដូច្នេះ package រូបនេះមិនពឹងផ្អែកលើ network protocol package ណាមួយទេ។
- ម្ចាស់កម្មវិធីបែបបន្តិច៖ `close` ប្រើ handle ហើយរង់ចាំការបិទដង្វៃរបស់ driver; destructor បញ្ចេញ handle ដោយសំបូសតាម `file_drop` នៅ thread ដែលហៅ ដោយមិនចែកចាយ ក៏មិនពឹងផ្អែកលើ executor ទេ។

## រចនាសម្ព័ន្ធនៃឯកសារ

- `src/error.rs`៖ ផ្នែក `Io`, `InvalidSectorSize`, `DriverMismatch` របស់ `FsError` ឈ្មោះ `Result` និងការបំប្លែងទៅ `std::io::Error`។
- `src/opt.rs`៖ កុងស្ត្រុកទ័រ chain របស់ `OpenOpt` គ្របដណ្តប់ការអាន/សរសេរ, បង្កើត, បង្កើតដោយ exclusive, truncate, append, ប្រព្ត (direct write), ដកចេញកាស និង permission bits។
- `src/file.rs`៖ ការបើក, ការផ្ទេរកំណត់ទីតាំង, ការអាន fill និងសរសេរ drain, ការ sync, truncate, ក្តាប់ស្ថាន, ជូនដំណឹង, metadata និងការបិទរបស់ `File`។
- `src/op.rs`៖ អនុគមន៍សេរីសម្រាប់ការអាន/សរសេរពេញ file និងគ្រប់គ្រងថត ដែលដើរសារ driver និង path។
- `src/sched.rs`៖ `IoSched` `IoPermit` `IoPermitFut` និង `DEFAULT_MAX_INFLIGHT_COST` កំណត់ byte កំពុងផ្ទេរតាមប្រភេទ I/O។
- `src/buf_io/`៖ `DirectBufWriter`, `FlushMode`, `FileBufReader` និង `FileBufWriter` រួមគ្នាជាវដ្តធ្វើឡើងវិញពេលដក់ និងវដ្តកន្សោម។
- `src/ext.rs`៖ ប្រតិបត្តិការបន្ថែមក្រោម feature `ext` រួមមាន timestamp inode ចាក់សោតំបន់ hard link និង symbolic link។
- `src/watch.rs`៖ `FileWatch` ក្រោម feature `watch` បង្រួមការតាមដានថតទៅមើលតែឈ្មោះឯកសារតែមួយ។
- `src/send_file.rs`៖ `send_file` និង `send_file_fallback`។
- `examples/fs_direct.rs`៖ ការបង្ហាញពេញលេញនៃការសរសេរ fragment ដែលមិនមានកាស រួចអានត្រឡប់មកផ្ទៀងផ្ទាត់តាម pool reader។

## ការប្រើ និងមמשាប

ឧទាហរណ៍ដែលអាចដំណើរការពេញលេញខាងក្រោមត្រូវគ្នានឹង `examples/fs_direct.rs`៖

```rust
//! តាមរយៈអ្នកសរសេរស្មើរផ្ទាំង សរសេរផ្នែកខ្លីដែលមានប្រវែងសេសទៅឯកសារមិនមាន buffer បន្ទាប់មកអានត្រឡដោយអ្នកអានផ្ទាំង។
//!
//! backend សិមុយលេសរក្សាគ្រឹះគម្ពីរទាំងមូលនៅក្នុង memory ដូច្នេះមិនចាំបាច់ប៉ះ descriptor ពិត អាចដើរនៅគ្រប់បរិយាកាស។ រាល់ future ដោយ
//! វដ្តតូចខាងក្រោមបង្វិល មិនចាំបាច់ crate អ្នកបំពេញ។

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

/// ទំហំផ្នែកខ្លីដែលផ្តល់ទៅអ្នកសរសេរ សុទ្ធតែមិនស្មើរផ្ទាំង។
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// ទិរក្សិដែលគ្រឹះគម្ពីរសរសេរ។
const DIR: &str = "/demo";

/// រក្សា `fut` រវាងជំហានវដ្ត បង្វិលវាដល់ចប់។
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
  // មុនពេល backend ប្រកាត់ការគាំទ្រ backend សិមុយលេសនឹងបដិសេធការបើកមិនមាន buffer។
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // ផ្នែកខ្លីប្រវែងណាមួយ ត្រូវបានរាល់ដូចស្ត្រីមបញ្ចូលគ្នាជាកម្រិតផ្ទាំងពេញ។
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
  // កាត់ padding zero របស់ផ្ទាំងចុងក្រោយត្រឡទៅប្រវែងជាក់ស្តែង។
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // អានត្រឡក្នុងដងមួយតាមរយៈដក់ផ្ទាំងមួយ បានបាកដែលខាងលើពិត។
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

### ការបើក

រាល់ method របស់ `OpenOpt` ប្រើប្រាស់ហើយត្រឡាប់វិញ builder, `open` វិញយក builder ដើម្បីបើក។ `direct(true)` ទាមទារ backend ដើមដាក់បើកការផ្ទេរមិនមានកាស។ ពេលឧបករណ៍មិនអាចសម្តង់ ការបើកខាតបង់ផ្ទាល់ មិនមែនស្ងាត់ត្រឡប់ទៅ page cache ទេ ដូច្នេះ fallback branch របស់ caller តែងតែទទួលបាន។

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

`raw_opt` យក `hio_trait::OpenOpt` ខាងក្រោមចេញ ដោយ `driver` យក driver ដែលបានភ្ជាប់ចេញ។

### ការផ្ទេរកំណត់ទីតាំង និងការគ្រប់គ្រង storage

`File::read_at` និង `write_at` រាល់មួយចាប់ផ្តើមការផ្ទេរម្តង ត្រឡប់ចំនួន byte ជាក់ស្តែង និង buffer។ `read_exact_at` និង `write_all_at` វិក្កលក្តៅខាងក្នុង រាល់ដងផ្តល់តែផ្នែកដែលមិនទាន់ដំណើរការទៅ view នៃ buffer ដដែល មិន duplicate byte ទាំងមូល។ `readv_at` និង `writev_at` ទាមទារឱ្យ driver អនុវត្ត `FsExtDriver` ទទួល buffer ចាយសាយ-ប្រមូល និងហៅដោយ `&self` ចំណែក `read_to_end(off, prealloc_max)` អានពី offset កំណត់ដល់ចុងឯកសារ។

`sync_data`, `sync_barrier`, `sync_all` ត្រឹមការរក្សាទុកបីកម្រិត; `set_len` កាត់ឬពង្រីក, `allocate` ចម្អាលកន្លែងប៉ុន្តែមិនពង្រីកឯកសារ, `advise` បង្ហាញលំនាំចូលប្រើ, `stat` អានមេទាឌាទា, `close` ប្រើ handle ហើយរង់ចាំការបញ្ចេញ; destructor បញ្ចុះត្រឡាដោយសំបូសតាម `file_drop`, ផ្លូវទាំងពីរមិនបង្កការរហូត descriptor។

`File::open` បើកដោយរបៀប read-only, `File::create` សរសេរ និង truncate, `File::from_raw` ប្រគូន handle ដែល backend បានបើករួចហើយ។

### ការគ្រប់គ្រង I/O

`IoSched` កំណត់ byte កំពុងផ្ទេរតាម `IoClass` និង `IoOpKind` សំណង់ដែលលើស budget បង្កកជាបណ្តោះអាសន្ន រង់ចាំ I/O ដែលបានបញ្ចប់ស្តារ quota មកវិញ រួចតើបមុខ។

- `new(max_inflight_cost)` និង `with_default` បង្កើត scheduler `DEFAULT_MAX_INFLIGHT_COST` គឺ 4 MiB។
- `acquire` ត្រឡប់ `IoPermitFut` រង់ចាំរហូតដល់ទទួលបាន `IoPermit` បន្ទាប់មកអាចចាប់ផ្តើមប្រតិបត្តិការ។
- `read_at`、`write_at`、`readv_at`、`writev_at` ត្រូវប្រតិបត្តិការផ្ទេរតាមទីតាំងដែលត្រូវក្រោមលក្ខខណ្ឌអនុញ្ញាត ហើយទាំងបួនសុទ្ធតែទទួលតែ `&File<D>` ប៉ុណ្ណោះ។ ការអាននិងសរសេរដែលមានអូហ្វសេតខុសគ្នាលើហ្វាយល៍ដៃដោះដូចគ្នាអាចដំណើរការទៅមុខទាំងស្របគ្នាបាន។ `readv_at` និង `writev_at` ក៏តម្រូវឱ្យមាន `FsExtDriver` ផងដែរ។
- `set_share` `share` `set_class_cfg` កែប្រែភាគរយ និង parameter ដើមនៃប្រភេទ I/O រាល់ប្រភេទ។

### ប្រតិបត្តិការបន្ថែម

បន្ទាប់ពីបើក `ext` ហើយ `hio_fs::ext` ផ្តល់ `birthtime_ns` `ino` `try_lock_range` `unlock_range` `read_link` `symlink` `hard_link` `set_time` និង `unsafe fn from_raw`។ ចាក់សោតំបន់ និងប្រតិបត្តិការតំណ ទាមទារ `FsExtDriver`។

បន្ទាប់ពីបើក `watch` ហើយ `FileWatch::open` ទទួល driver ផ្លូវ និង `WatchFilter` `next` សរសេរព្រឹត្តិការណ៍ថតទៅ `Vec<DirEvent>` ដែល caller ផ្តល់ `close` លែងតាមដាន។

### ការសរសេរ sector

`DirectBufWriter::new` ប្រើ sector 4KB, `with_sector` ទទួលតម្លៃ power of 2 ណាដែលមិនតូចជាង 4KB, តម្លៃមិនត្រឹមត្រូវត្រឡាប់វិញ `FsError::InvalidSectorSize`។

`write` ទទួល slice វែងប៉ុនណា ពេលសរសេរ sector ពេញវាសរសេរទៅឌីសក្តិចភ្លាម។ `flush` បំពេញ block ចុងក្រោយ រួចអាចសរសេរទៀតបាន។ `close` បំពេញ, កាត់ត្រឹមតម្លៃដែលបានសរសេរ និងបិទ។ ពេលសរសេរខាតបង់ sector នោះនៅតែរក្សាទុកក្នុងខ្លួន ការ `write` ឬ `flush` បន្ទាប់នឹង retry មុន ហើយ caller មិនចាំបាច់ submit វិញទេ។

`flush_mode` ជ្រើសរើសរបៀបបំពេញ៖ `FlushMode::ZeroPad` គ្រាន់ zero-fill, `FlushMode::ReadModifyWrite` អាន sector ដើមត្រឡប់មកសិន រក្សា bytes ដែលបានរក្សាទុកខាងក្រោយ logical end។ `sync_on_flush` ធ្វើឱ្យរាល់ការសរសេរទៅឌីសក្តិចធ្វើដល់ឆ្លងកាសសរសេររបស់ឧបករណ៍។ `exact_len` ធ្វើឱ្យ file length ស្មើនឹង logical written length ដំណើរការគ្រាន់តែក្នុង zero-fill — ព្រោះ Read-Modify-Write គឺដើម្បីរក្សា sector tail។

### ការអាន/សរសេរ streaming តាម buffer pool

`FileBufReader::new` ប្រើ block 64KB, `with_class` បញ្ជាក់ `SizeClass`។ `fill_buf` វិញយក window បច្ចុប្បន្ន, `consume` ត្រឡាប់វិញ prefix, `read` និង `read_exact` copy ផ្ទាល់ទៅ slice របស់ caller។ ពេល window អស់វាត្រឡាប់ buffer ភ្លាម។ `release_idle` ត្រឡាប់វិញ window ដែលមិនទាន់អានអស់ទៅ buffer pool រួចកំណត់ file offset ត្រឡប់ទៅ bytes ដែលមិនទាន់អាន ពេលអានបន្ទាប់នឹងយកវិញបាន។

`FileBufWriter::new` និង `with_class` ប្រើដូចគ្នា។ `write_all` រក្សា bytes នៅក្នុង pool block ពេលពេញក៏ submit, `flush` submit bytes ដែលនៅសល់ និងត្រឡាប់ buffer។ ការអានខ្លីនឹងបន្តអានពី offset ដែលបានឈប់ `Interrupted` retry ក្នុងខ្លួន buffer block មិនត្រូវបានវិញយកឡើងវិញទេ។

សម្រាប់ file មិនមានកាស សូមប្រើ `DirectBufWriter`៖ pool writer នៅពេល `flush` អាច submit ត្រឹមតែមិនម្ល៉េះ sector មួយ។

### ការផ្ញើ file zero-copy

`send_file` ទទួល `AsDriverFile` និង `AsDriverSock` ផ្ទៀងផ្ទាត់ថាទាំងពីរស្ថិតក្នុង driver ដូចគ្នា រួច loop ផ្ទេរក្នុង kernel រហូតដល់ requested length ដល់ ឬជួប file end, ត្រឡាប់វិញ bytes ដែលបានផ្ទេរពិតប្រាកដ។

`send_file_fallback` សម្រាប់ការផ្ទេរដែលមានតែ `AsyncWriteRent`៖ វិញយក block 64KB ពី buffer pool, អានហើយសរសេរ, block ត្រឡាប់វិញបន្ទាប់រាល់ការ submit។ កម្រិតសរសេរដែលអាចធ្វើបានរាល់ការអាន ត្រូវបានបង្រួមទៅក្នុង requested range, driver មិនអានចេញពី range នោះទេ។

### ការប្រើប្រាស់សេរី

`read` អាន file ទាំងមូល, `write` ជ្រលប file ទាំងមូល, `metadata` អាន path metadata, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` និង `read_dir` ត្រូវនឹងការប្រើប្រាស់ថតដែលមានឈ្មោះដូចគ្នា, `list_file_li` ត្រឡាប់វិញត្រឹមតែឈ្មោះ regular files ក្នុងថតនោះ។

## ព័ត៌មានលម្អិតនៃការវាយតម្លៃសមត្ថភាព

${ ./bench/detail.md }
