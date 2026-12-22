# hio_fs

hio ৰ অসংকল্প ফাইল সিস্টেম স্তৰ।

ই একেটা খোলা, এযোৰ অফচেট-নিৰ্ধাৰিত প্ৰেৰণ আৰু এটা স্বাধীন ক্ৰিয়াৰ সংহতাই সংগ্ৰহ ইঞ্জিনেৰ দীৰ্ঘকালীন প্ৰয়োজনীয়তাৰ সকলো দাৱা পূৰণ কৰে: অফচেট অনুসৰি পঢ়া-লেখা, তিনি-স্তৰীয়া দৃঢ়ীকৰণ, স্থান পূৰ্ব-আৰোপ, কেছ সূচনা, ফল্ডাৰ সৃষ্টি, নাম সলনি আৰু তালিকা।

গোটেই ইণ্টাফেছত কোনো অপাৰেটিং চিষ্টেম চৰ্তসাপেক্ষ কম্পাইলিং নাই, একেটা কল যিয়ে মেমৰি চিমুলেশন চালোৱাও পাৰে, kqueue, io_uring আৰু IOCP ব্যাকএণ্ডো।

খোলা বিকল্পে কোনো এক ড্ৰাইভাৰৰ সৈতে সংযুক্ত থাকে, আৰু প্ৰত্যক্ষভাৱে `File` প্ৰতিস্থাপন কৰে। `File`-এ অফচেট-নিৰ্ধাৰিত উপাধি চৰিত্ৰ প্ৰয়োগ কৰে, সাধাৰণ সহায়কেৰে নিৰ্দিষ্ট ড্ৰাইভাৰ প্ৰকাৰ উল্লেখ নকৰাকৈ হ'ব পাৰে।

`DirectBufWriter`-এ যিকোনো দৈৰ্ঘ্যৰ সৰু স্লীচক পূৰ্ণ ছেক্টৰলৈ সংযোগ কৰে, আৰু অ-বেফাৰ্ড পদ্ধতিৰে খোলা ফাইললৈ লেখে। `FileBufReader` আৰু `FileBufWriter` প্ৰতিবাৰে কেৱল একটা ব্লক বেফাৰ পুলৰ পৰা ধাৰ লয়, হেণ্ডল বন্ধ কৰাৰ পিছত বেফাৰ আকৌ অধিকাৰ নকৰে।

`send_file`-এ কেৱল ফাইল আৰু সকেট একেটা ড্ৰাইভাৰৰ অন্তৰ্গত হ'লেহে নিউক্লিয়াছ প্ৰেৰণ আৰম্ভ কৰে, `send_file_fallback`-এ sendfile নথকা ব্যাকএণ্ডৰ বাবে পুলৰ পৰা মধ্যস্থতাইয়া প্ৰদান কৰে।

সকলো পাথ পৰামিতিৰ স্বতন্ত্ৰ জীৱন-চক্ৰ আছে। চুটি জীৱন-চক্ৰৰ স্থানীয় পাথক যিকোনো ক্ৰিয়াৰ সৈতে প্ৰত্যক্ষভাৱে দিব পাৰি, ড্ৰাইভাৰৰ ধাৰ বৰ্ধিত নকৰাকৈ।

প্ৰাৰম্ভিকভাৱে `std` সক্ৰিয়, `Path`/`OsString` ৰ সুবিধাজনক ইণ্টাৰফেছ আৰু `std::io::Error`-ৰ সৈতে পারস্পৰিক ৰূপান্তৰ প্ৰদান কৰে; বন্ধ কৰিলে `no_std + alloc` ৰে বিল্ড কৰা হয়, পাথ `PathArg` ৰে প্ৰৱেশ কৰা হয়। `ext`-এ এক্সটেন্ডেড মেটাডাটা, ৰেঞ্জ ল'ক, scatter-gather I/O আৰু লিংক অপাৰেশ্বন সক্ষম কৰে, `watch`-এ `FileWatch` সক্ষম কৰে, দুয়োটাতে `std` প্ৰয়োজন।

## কাৰ্যক্ষমতা মূল্যায়ন

${ ./bench.md }

## মূল বৈশিষ্ট্য

- ড্ৰাইভাৰই কন্টেক্সট: `OpenOpt::new(driver)`-এ ড্ৰাইভাৰ মনত ৰাখে, `open`-এ প্ৰত্যক্ষভাৱে `File` প্ৰতিস্থাপন কৰে; `File`-এ একেলগে `AsyncReadAtRent`, `AsyncWriteAtRent` আৰু `AsDriverFile` প্ৰয়োগ কৰে, অফচেট অনুসৰি পঢ়িলে কাৰ্সা আগবঢ়োৱা নহয়, বহুগুণ পঢ়ুৱালীয়ে একেটা হেণ্ডল ভাগ কৰিব পাৰে।
- তিনি-স্তৰীয়া ছিংক: `sync_data`-এ কেৱল ডাটা ফ্ৰুছ কৰে, `sync_barrier`-এ মেটাডাটা লগতে ডিচ্কত সোমায়, `sync_all`-এ যন্ত্ৰৰ লেখা-কেছৰ পিছলৈ যায় (macOS-ত ই `F_FULLFSYNC`)।
- ছেক্টৰ স্বয়ংক্ৰিয় সংযোগ: `DirectBufWriter`-ৰ ভিতৰত এটা ছেক্টৰ-সমজ্ঞ বেফাৰ ৰাখি, পূৰ্ণ ছেক্টৰ লিখিলে আকৌ ডিচ্কত সোমায়, `flush`-ত `FlushMode` অনুসৰি শেষ ব্লক সম্পূৰ্ণ কৰে—শূন্য-পূৰণ, বা মূল ছেক্টৰ পঢ়ি তাৰ শেষ পাইটৰ সংৰক্ষণ কৰে। হট পথত কোনো হীপ বণ্টন নাই।
- Pool-কৰা streaming পঢ়া-লিখা: `FileBufReader` আৰু `FileBufWriter` [BufPool](https://docs.rs/hio_buf) ৰ পৰা প্ৰয়োজনমতে block ধৰি লয়, খালী হ'লেই ঘূৰাই দিয়ে, নিষ্ক্ৰিয় handle-বোৰে memory নকৰে।
- পৰস্পৰ নিৰ্ভৰশীল নথকা জীৰো-কপি: `send_file`-এ কেৱল `SendFileDriver`, `AsDriverFile` আৰু `AsDriverSock`-ত সীমিত, পূৰ্বে পৰীক্ষা কৰে ফাইল আৰু সকেট একেটা ড্ৰাইভাৰৰ পৰা অহা নে, তাৰ পিছত ব্যাকএণ্ডলৈ দি `sendfile`, `SPLICE` বা `TransmitFile` চালিত কৰাও; এই পেকেজত কোনো নেটৱৰ্ক প্ৰট'ক'ল পেকেজৰ নিৰ্ভৰ নাই।
- হেণ্ডেল ৰৈখিক স্বামিত্ব: `close`-এ হেণ্ডেল উপভোগ কৰি ড্ৰাইভাৰৰ অনিৰ্ধারিত বন্ধৰ অপ্ৰত্যাশা কৰে; ভাঙনিতে `file_drop` ৰ জৰিয়তে কল কৰা থ্ৰেডত হেণ্ডেল সিংকৰনেজিত মুক্ত কৰে, শূন্য বৰণি, আৰু এক্সিকিউটাৰৰ ওপৰতো নিৰ্ভৰ নকৰে।

## ফাইল লেআউট

- `src/error.rs`: `FsError` ৰ `Io`, `InvalidSectorSize`, `DriverMismatch` শাখাসমূহ, `Result` alias আৰু `std::io::Error` লৈ ৰূপান্তৰ।
- `src/opt.rs`: `OpenOpt` চেইন বিল্ডাৰ, পঢ়া-লেখা, সৃষ্টি, বিবৃতিসৃষ্টি, ছিট, প্ৰসংগ, প্ৰত্যক্ষ-লেখা, অ-কেছ আৰু অনুমতি বিট কৰি কৰে।
- `src/file.rs`: `File` ৰ খোলা, অফচেট-নিৰ্ধাৰিত প্ৰেৰণ, পূৰণ পঢ়া আৰু খাৰি লেখা, ছিংক, ছিট, পূৰ্ব-আৰোপ, সূচনা, মেটাডাটা আৰু বন্ধ।
- `src/op.rs`: গোটেই ফাইল পঢ়া-লেখা আৰু নিৰ্দেশক পৰিচালনাৰ স্বাধীন ফলন, ড্ৰাইভাৰ আৰু পাথ গ্ৰহণ কৰে।
- `src/sched.rs`:`IoSched`、`IoPermit`、`IoPermitFut` আৰু `DEFAULT_MAX_INFLIGHT_COST`, I/O শ্ৰেণী অনুসৰি in-flight পাইট সংখ্যা সীমা কৰা হয়।
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` আৰু `FileBufWriter`, সৰ্বসাধাৰণ interrupted retry আৰু staging loop।
- `src/ext.rs`:`ext` ফিচৰৰ অধীন এক্সটেন্ডেড অপাৰেশ্বন, সময়মুহূৰ্ত, inode, ৰেঞ্জ ল'ক আৰু হাৰ্ড লিংক, ছিম্বলিক লিংক।
- `src/watch.rs`:`watch` ফিচৰৰ অধীন `FileWatch`, ডিৰেক্টৰী চাৰ্ভেইলাণ্ডক এটা চূড়ান্ত ফাইলনামলৈ সংকুচিত কৰে।
- `src/send_file.rs`: `send_file` আৰু `send_file_fallback`।
- `examples/fs_direct.rs`: অ-বেফাৰ্ড লেখাত অসমান ভাঙা টুকুৰা, তাৰ পিছত পুলৰ পৰা পঢ়ি পৰীক্ষা কৰা সম্পূৰ্ণ প্ৰদৰ্শন।

## ব্যৱহাৰ আৰু interface

তলত সম্পূৰ্ণ চলনীয় উদাহৰণ `examples/fs_direct.rs` ৰ সৈতে মিলে:

```rust
//! sector-aligned writer ৰে odd-length chunk-বোৰ non-buffered ফাইলত লিখি, পিচত pooled reader ৰে পুনৰ পঢ়ি আনে।
//!
//! mock backend-এ গোটেই example-টো memory-ত ৰাখে, সেয়েহে প্ৰকৃত descriptor ছোৱাবলৈ নাপৰিয়াকৈ যিকোনো situation-ত চলোৱা যায়। প্ৰতিটো future-ই
//! তলৰ সৰু loop-ডালে driven কৰে, কোনো executor crate প্ৰয়োজন নাই।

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

/// writer-লৈ দিয়া chunk size, সকলোই sector-aligned নহয়।
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// example-ত লিখা directory।
const DIR: &str = "/demo";

/// loop-ৰ stage-বোৰৰ মাজত `fut` poll কৰি, শেষ পৰ্যন্ত driven কৰে।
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
  // backend-এ support declare কৰাৰ আগতে, mock backend-এ non-buffered open reject কৰে।
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // যিকোনো length-ৰ chunk, streaming-ত পূৰ্ণ sectorত সংলগ্ন কৰা হয়।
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
  // শেষ sector-ৰ zero padding logical length লৈ সূক্ষ্ম কৰি আনে।
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // একেটা pool block-ৰ জৰিয়তে একেবাৰে পঢ়ি, ঠিক সেই bytes-বোৰ পায়ে।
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

## ইণ্টাফেছ

### খোলা

`OpenOpt` ৰ প্ৰতিটো ফলন খৰচ কৰি বিল্ডাৰ প্ৰতিস্থাপন কৰে, `open`-এ বিল্ডাৰ ধাৰি খোলা সম্পূৰ্ণ কৰে। `direct(true)`-এ ব্যাকএণ্ডত প্ৰকৃততে অ-বেফাৰ্ড প্ৰেৰণ চলোৱা দাবী কৰে; যন্ত্ৰই পূৰণ নকৰালে খোলা প্ৰত্যক্ষভাৱে বিফল হয়, পেজ কেছলৈ গোপনভাৱে ঘূৰি না যায়, কলৰৰ ৰি-ফলৰ শাখা সদায়ে পৰায়।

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

`raw_opt` ৰে তলৰ `hio_trait::OpenOpt` ওলাই দিয়ে, `driver` ৰে bound-কৰা driver ওলাই দিয়ে।

### অফচেট-নিৰ্ধাৰিত প্ৰেৰণ আৰু সংগ্ৰহ পৰিচালনা

`File::read_at` আৰু `write_at` প্ৰতিটোৱে এটা ট্ৰান্সফাৰ আৰম্ভ কৰে, প্ৰকৃত পাইট সংখ্যা আৰু বুফাৰ প্ৰত্যাহৰণ কৰে। `read_exact_at` আৰু `write_all_at` আভ্যন্তৰীণ লুপত, প্ৰতিবাৰতে প্ৰক্ৰিয়া নকৰা এটাখণক একেই বুফাৰৰ ভিউত প্ৰদান কৰে, সম্পূৰ্ণ প্ৰক্ৰিয়াত পাইট কপি নকৰে। `readv_at` আৰু `writev_at` ড্ৰাইভাৰে `FsExtDriver` প্ৰয়োগ কৰাৰ প্ৰয়োজন, scatter-gather বুফাৰ গ্ৰহণ কৰে আৰু `&self`-ৰে কল কৰা হয়; `read_to_end(off, prealloc_max)` নিৰ্ধাৰিত অফছেটৰ পৰা ফাইলৰ শেষলৈ পঢ়ে।

`sync_data`, `sync_barrier`, `sync_all` তিনি পৰিমাণৰ স্থায়ীকৰণক প্ৰতিনিধিত্ব কৰে; `set_len` সঞ্চোৰণ বা বিস্তাৰ কৰে, `allocate` ঠাই সংৰক্ষণ কৰে কিন্তু ফাইল বৰ্ধিত নকৰে, `advise` অতিপ্ৰৱেশ প্ৰক্ৰিয়াৰ প্ৰতি উৎসাহিত কৰে, `stat` মেটাডেটা পঢ়ে, `close` হেণ্ডেল উপভোগ কৰি মুক্ত কৰিবলৈ অপ্ৰত্যাশা কৰে; ভাঙনিতে `file_drop` ৰ জৰিয়তে সিংকৰনেজিত হেণ্ডেল ঘূৰাই দিয়া হয়, দুয়োটা পথতে ডেচ্ক্ৰিপ্টৰ হেৰাই নাযায়।

`File::open` মাত্ৰ পঢ়ি খোলা, `File::create` লেখা আৰু ছিট, `File::from_raw` ব্যাকএণ্ডে ইতিমধ্যে খোলা হেণ্ডল গ্ৰহণ কৰে।

### I/O চিডুলিং

`IoSched`-এ `IoClass` আৰু `IoOpKind` অনুসৰি in-flight পাইট সীমা কৰে, বাজেট অতিক্ৰম কৰা আবেদন প্ৰথমস্থায়ী ৰখা হয়, সম্পূৰ্ণ I/O-ৰ পৰা অধিকাৰ ঘূৰাই আনাৰ পিছত প্ৰদান কৰা হয়।

- `new(max_inflight_cost)` আৰু `with_default`-ে ছিডুলেৰ সৃষ্টি কৰে, `DEFAULT_MAX_INFLIGHT_COST` 4 MiB।
- `acquire`-এ `IoPermitFut` প্ৰত্যাহৰণ কৰে, `IoPermit` পাওঁতে অপাৰেশ্বন আৰম্ভ কৰা হয়।
- `read_at`、`write_at`、`readv_at`、`writev_at`-এ অনুমতিৰ ভিতৰত সংশ্লিষ্ট নিৰ্দিষ্ট-অফছেট স্থানান্তৰ সম্পন্ন কৰে; চাৰিওটাই কেৱল `&File<D>` গ্ৰহণ কৰে, আৰু একে হেণ্ডলৰ বিভিন্ন অফছেটত পঢ়া-লিখা একে সময়তে কৰিব পাৰি; `readv_at` আৰু `writev_at`-ৰ বাবে `FsExtDriver`-ও প্ৰয়োজন।
- `set_share`、`share`、`set_class_cfg`-এ প্ৰতিটো I/O শ্ৰেণীৰ শ্ৰেয আৰু খৰচ প্যামেটাৰ সলনি কৰে।

### এক্সটেন্ডেড অপাৰেশ্বন

`ext` সক্ৰিয় কৰিলে, `hio_fs::ext`-এ `birthtime_ns`、`ino`、`try_lock_range`、`unlock_range`、`read_link`、`symlink`、`hard_link`、`set_time` আৰু `unsafe fn from_raw` প্ৰদান কৰে। ৰেঞ্জ ল'ক আৰু লিংক অপাৰেশ্বনৰ বাবে `FsExtDriver` প্ৰয়োজন।

`watch` সক্ৰিয় কৰিলে, `FileWatch::open`-এ ড্ৰাইভাৰ, পাথ আৰু `WatchFilter` গ্ৰহণ কৰে, `next`-এ ডিৰেক্টৰী ইভেন্ট কলকাৰীয়ে প্ৰদান কৰা `Vec<DirEvent>`-ত লিখে, `close`-এ চাৰ্ভেইলাণ্ড মুক্ত কৰে।

### ছেক্টৰ লেখা

`DirectBufWriter::new`-এ 4KB ছেক্টৰ ব্যৱহাৰ কৰে, `with_sector`-এ 4KB-তকৈ কম নহ'লে যিকোনো 2-ৰ ঘাত গ্ৰহণ কৰে, অবৈধ মানত `FsError::InvalidSectorSize` প্ৰতিস্থাপন কৰে।

`write`-এ যিকোনো দৈৰ্ঘ্যৰ স্লীচ গ্ৰহণ কৰে, পূৰ্ণ ছেক্টৰ লিখিলে ডিচ্কত সোমায়; `flush` শেষ ব্লক সম্পূৰ্ণ কৰে, তাৰ পিছতো লেখাৰ কাম চলি যায়; `close` সম্পূৰ্ণ কৰি প্ৰয়োজনে লিখা দৈৰ্ঘ্যলৈ ছিট আৰু বন্ধ কৰে। লেখাৰ সময়ত বিফল হ'লে ছেক্টৰটো ভিতৰত ঠাইত থাকে, পৰৱৰ্তী `write` বা `flush`-ত আগতেই পুনৰ চেষ্টা কৰে, কলৰে পুনৰ নিৱেশন কৰিব প্ৰয়োজন নাই।

`flush_mode`-এ সম্পূৰ্ণ কৰাৰ ধৰন বাছি লয়: `FlushMode::ZeroPad` কেৱল শূন্য-পূৰণ, `FlushMode::ReadModifyWrite`-এ আগতে মূল ছেক্টৰ পঢ়ি, যুক্তিৰ শেষৰ পিছৰ সংৰক্ষিত পাইট ৰাখি দিয়ে। `sync_on_flush`-এ প্ৰতিবাৰে ডিচ্কত সোমালে যন্ত্ৰৰ লেখা-কেছলৈ যায়। `exact_len`-এ ফাইল দৈৰ্ঘ্য যুক্তিৰ লিখা দৈৰ্ঘ্যৰ সমান কৰে, কেৱল শূন্য-পূৰণতহে কাম কৰে—পঢ়া-সলনি-লেখাৰ আখৰকৈই ছেক্টৰৰ শেষ সংৰক্ষণ।

### পুলৰ পৰা ষ্ট্ৰীমিং পঢ়া-লেখা

`FileBufReader::new`-এ 64KB ব্লক ব্যৱহাৰ কৰে, `with_class`-ে `SizeClass` নিৰ্ধাৰণ কৰে। `fill_buf`-এ বৰ্তমান জিন্দা ধাৰ কৰি দিয়ে, `consume`-এ আগৰ অংশ সোমাই, `read` আৰু `read_exact`-এ কলৰৰ স্লীচলৈ প্ৰত্যক্ষভাৱে প্ৰতিলিপি কৰে। জিন্দা খাৰি হ'লে বেফাৰ আকৌ পুললৈ যায়; `release_idle`-এ অখাৰি জিন্দাও পুললৈ সোমাই, ফাইল অফচেটক অ-পঢ়া পাইটলৈ ঘূৰাই দিয়ে, পৰৱৰ্তী পঢ়াত আকৌ সেইবোৰ পোৱা যায়।

`FileBufWriter::new` আৰু `with_class` একে ধৰনে ব্যৱহাৰ কৰা হয়। `write_all`-এ পাইট পুলৰ ব্লকত ৰাখে, পূৰ্ণ হ'লে নিৱেশন কৰে; `flush`-এ বাকী পাইট নিৱেশন আৰু বেফাৰ সোমায়। চুটি পঢ়াৰ পৰা থিয় হোৱা অফচেটৰ পৰাই পঢ়া, `Interrupted` ভিতৰতে পুনৰ চেষ্টা কৰে, বেফাৰ ব্লক আকৌ ধাৰ নকৰা।

অ-বেফাৰ্ড ফাইলৰ বাবে `DirectBufWriter` যোগান ধৰক: পুলৰ লেখক `flush`-ত ছেক্টৰতকৈ কম দৈৰ্ঘ্য নিৱেশন কৰিব পাৰে।

### জীৰো-কপি ফাইল প্ৰেৰণ

`send_file`-এ `AsDriverFile` আৰু `AsDriverSock` গ্ৰহণ কৰে, দুটা একেটা ড্ৰাইভাৰৰ অন্তৰ্গত বুলি পৰীক্ষা কৰি নিউক্লিয়াছ প্ৰেৰণৰ চক্ৰ আৰম্ভ কৰে, চাৰ্ট দৈৰ্ঘ্য পৰিলৈকে বা ফাইলৰ শেষ পৰিলৈকে, প্ৰকৃত প্ৰেৰিত পাইটৰ সংখ্যা প্ৰতিস্থাপন কৰে।

`send_file_fallback`-এ কেৱল `AsyncWriteRent` থকা প্ৰেৰণৰ বাবে: 64KB অনুসৰি পুলৰ পৰা ব্লক ধাৰ লৈ, পঢ়ি লিখে, প্ৰতি নিৱেশনৰ পিছত ব্লক সোমায়। প্ৰতিবাৰে পঢ়াৰ লেখা-যোগ্য পৰিসৰ চাৰ্ট পৰিসৰলৈ সীমিত, ড্ৰাইভাৰে পৰিসৰৰ বাহিৰত পঢ়া নকৰে।

### স্বাধীন ক্ৰিয়া

`read`-এ গোটেই ফাইল পঢ়ি দিয়ে, `write`-এ গোটেই ফাইল ক'ৰা যায়, `metadata`-এ পাথৰ মেটাডাটা পঢ়ে, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` আৰু `read_dir` সমনাম নিৰ্দেশক ক্ৰিয়াৰ সমতুল্য, `list_file_li`-এ নিৰ্দেশকত সাধাৰণ ফাইলৰ নামহে প্ৰতিস্থাপন কৰে।

## কাৰ্যক্ষমতা মূল্যায়নৰ বিৱৰণ

${ ./bench/detail.md }
