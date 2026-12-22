# hio_fs

hio ၏ async file system အလွှာ။

open တစ်ကြိမ်၊ fixed-point transfer တစ်စုံနှင့် free operation များတစ်စုဖြင့်—storage engine ၏ disk-related လိုအပ်ချက်အားလုံးကို ခြုံငုံနိုင်သည်: offset ဖြင့်ဖတ်/ရေးခြင်း၊ persistence အဆင့်သုံး၊ space reserve၊ cache hint၊ directory ဖန်တီးခြင်း၊ rename နှင့် listing။

interface အကုန်တွင် OS-level conditional compilation မပါဝင်ပါ—call များတစ်ပုံတည်းဖြင့် memory simulation ကိုမောင်းနှင်နိုင်သလို kqueue, io_uring နှင့် IOCP backend များကိုလည်း မောင်းနှင်နိုင်သည်။

open options များသည် driver တစ်ခုနှင့် ချိတ်ဆက်ပြီး `File` ကို တိုက်ရိုက် ပြန်ဆော့သည်။`File` သည် fixed-point lease trait ကို implement ပြီး၊ general-purpose helper များသည် driver type ကို တိတိကျကျ ညွှန်ချက်ထုတ်စရာ မလိုတော့ပါ။

`DirectBufWriter` သည် length မသေချာသော little slice များကို full sector အဖြစ် ပေါင်းစပ်ပြီး unbuffered ဖြင့်ဖွင့်ထားသော file တွင် ရေးသားသည်။`FileBufReader` နှင့် `FileBufWriter` တစ်ကြိမ်တိုင်း buffer pool မှ block တစ်ခုသာ ယူပြီး၊ handle ကို ပြန်ပေးလိုက်သည့်အခါ buffer ကို မပိုအသုံးမပြုတော့ပါ။

`send_file` သည် file နှင့် socket တစ်ခုတည်းသော driver တွင်ရှိမှသာ kernel transfer ကို ပြုလုပ်ပြီး၊ `send_file_fallback` သည် sendfile မရှိသော backend များအတွက် pooled relay ကို ပေးသကား။

path parameter များအားလုံးသည် သီးသန့် lifetime ကို ပိုင်ဆိုင်သည်။ short-lived local path များကို operation များထဲ တိုက်ရိုက်ပေးနိုင်ပြီး driver ၏ borrow ကို ချဲ့ထွင်စရာ မလိုတော့ပါ။

`std` ကို default ချထားပြီး `Path`/`OsString` အတွက် အဆင်ပြေသော interface နှင့် `std::io::Error` နှင့် mutual conversion လုပ်ပေးသည်။ ပိတ်လိုက်ပါက `no_std + alloc` ဖြင့် build လုပ်ပြီး path တွေကို `PathArg` မှတဆင့် pass လုပ်သည်။ `ext` ကို activate လျှင် extended metadata၊ range lock၊ scatter-gather I/O နှင့် link operations တွေ ဖွင့်လှစ်ပြီး၊ `watch` က `FileWatch` ကို ဖွင့်လှစ်ပေးသည်။ နှစ်ခုလုံး `std` လိုအပ်သည်။

## စွမ်းဆောင်ရည် အကဲဖြတ်ခြင်း

${ ./bench.md }

## အဓိက လက္ခဏာများ

- Driver သည် context—`OpenOpt::new(driver)` သည် driver ကို မှတ်သားပြီး၊ `open` သည် တိုက်ရိုက် `File` ပြန်ဆော့သည်။`File` သည် `AsyncReadAtRent`, `AsyncWriteAtRent` နှင့် `AsDriverFile` တို့ကို တစ်ပြိုင်နက် implement ပြီး၊ offset ဖြင့်ဖတ်ခြင်းသည် cursor ကို မရှေ့ဆောင်စေပါ—reader များ များစွာက handle တစ်ခုတည်းကို မျှဝေနိုင်သည်။
- sync အဆင့်သုံး—`sync_data` သည် data သာ flush၊ `sync_barrier` သည် metadata ကိုလည်း disk တွင်ချအောင်၊ `sync_all` သည် device write cache နောက်ဆုံးအထိ ချီရောက်သည် (macOS တွင် `F_FULLFSYNC` ဖြစ်သည်)။
- sector အလိုအလျောက် ပေါင်းစပ်ခြင်း—`DirectBufWriter` သည် internally sector-aligned buffer တစ်ခုကို ပိုင်ဆိုင်ပြီး၊ full sector ပြည့်ချီးတွင် ချီးတင်သည်။`flush` တွင် `FlushMode` ဖြင့် မောက်ဆုံး block ကို ပြည့်အပ်သည်—zero-padding သို့မဟုတ် မူရင်း sector ကို ပြန်ဖတ်ပြီး tail bytes များကို ထိန်းသိမ်းသည်။hot path တွင် heap allocation မရှိပါ။
- Pooling streaming ဖတ်/ရေး: `FileBufReader` နှင့် `FileBufWriter` သည် [BufPool](https://docs.rs/hio_buf) မှ လိုအပ်ချက်အလိုက် block ယူပြီး၊ ဖွတ်လျှင် ပြန်လှဲကာ၊ အားမသုံး handle များက memory မယူပါ။
- cross-dependency မဲ့ zero-copy—`send_file` သည် `SendFileDriver`, `AsDriverFile` နှင့် `AsDriverSock` တို့ကိုသာ ကန့်သတ်ပြီး၊ file နှင့် socket တစ်ခုတည်းသော driver မှလာသည်ကို ပြန်လည်စစ်ဆေးမှ backend သို့ `sendfile`, `SPLICE` သို့မဟုတ် `TransmitFile` ကို ဖြစ်စေသည်။package သည် network protocol package များနှင့် မချိတ်ဆက်ပါ။
- handle ၏ linear ownership:`close` သည် handle ကို စားသုံးပြီး driver က asynchronous အနေဖြင့် ပိတ်ပြီးစီးမှုကို စောင့်ဆိုင်းသည်;destructor ကမူ `file_drop` မှတစ်ဆင့် ခေါ်ဆိုသည့် thread ပေါ်တွင် handle ကို synchronous အနေဖြင့် လွှတ်ပေးကာ allocation လုံးဝမရှိသည့်အပြင် executor ပေါ်တွင်လည်း မမှီခိုပါ။

## File layout

- `src/error.rs`: `FsError` ၏ `Io`, `InvalidSectorSize`, `DriverMismatch` branch များ၊ `Result` alias နှင့် `std::io::Error` သို့ convert လုပ်ခြင်း။
- `src/opt.rs`: `OpenOpt` chainable builder—read/write, create, exclusive create, truncate, append, direct write, no-cache နှင့် permission bits များကို ခြုံငုံသည်။
- `src/file.rs`: `File` ၏ open, fixed-point transfer, fill read နှင့် drain write, sync, truncate, reserve, hint, metadata နှင့် close။
- `src/op.rs`: full-file read/write နှင့် directory management free functions—driver နှင့် path ကို လက်ခံသည်။
- `src/sched.rs` မှာ `IoSched`၊ `IoPermit`၊ `IoPermitFut` နှင့် `DEFAULT_MAX_INFLIGHT_COST` တို့ကို define လုပ်ပြီး I/O ခြားခြားအလိုက် in-flight byte count ကို restrict လုပ်သည်။
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` နှင့် `FileBufWriter`၊ မျှဝေထားသော interrupt retry နှင့် staging loop။
- `src/ext.rs` မှာ `ext` feature အောက်တွင် extended operations တွေ ပါဝင်ပြီး timestamp၊ inode၊ range lock နှင့် hard link၊ symlink တို့လည်း ပါဝင်သည်။
- `src/watch.rs` မှာ `watch` feature အောက်တွင် `FileWatch` ကို ပေးထားပြီး directory watch ကို single file name အထိ narrow down လုပ်သည်။
- `src/send_file.rs`: `send_file` နှင့် `send_file_fallback`။
- `examples/fs_direct.rs`: unbuffered ဖြင့် odd-length fragment များရေးသားပြီး pooled reader ဖြင့် ပြန်ဖတ်စစ်ဆေးသည့် ပြီးပြည့်စုံသော demo။

## အသုံးပြုမှုနှင့် interface

အောက်ပါ ပြီးပြည့်စုံသော executable နမူနာသည် `examples/fs_direct.rs` နှင့် ကိုက်ညီသည်—

```rust
//! Sector-aligned writer ကိုသုံး၍ odd-length fragment များကို non-buffered file ထဲသို့ ရေးပြီး pooled reader ဖြင့် ပြန်ဖတ်ရန်။
//!
//! Mock backend က sample တစ်ခုလုံးကို in-memory တွင် သိမ်းထားသဖြင့် real descriptor မမိဘဲ environment မည်သည့်တွင်မဆို ချိတ်ဆက်နိုင်သည်။ Future တစ်ခုစီကို
//! အောက်ပါ loop ချော့သော သဘောဖြစ်ပြီး executor crate မလိုအပ်။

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

/// Writer သို့ ပေးသော fragment size များ၊ sector-aligned မဟုတ်။
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Sample ရေးသားသည့် directory။
const DIR: &str = "/demo";

/// Loop step များကြားတွင် `fut` ကို poll လုပ်ပြီး ပြီးသက်အထိ ချော့။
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
  // Backend က support ထုတ်ပြန်မသေးဘဲ mock backend က non-buffered open ကို reject လုပ်မည်။
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // ကိုယ်ကျယ်သော fragment များကို streaming ဖြင့် sector ဖြည့်ပေးရသည်။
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
  // နောက်ဆုံး sector ၏ zero-padding ကို logical length ပြန်လျှော့ရန်။
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Pool block တစ်ခုဖြင့် ပြန်ဖတ်လျှင် ထို byte များကို တိတိပြတ်ပြတ် ရရှိမည်။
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

## interface

### open

`OpenOpt` ၏ method အစဉ်သုံးသင်္ကန်း consume ပြီး builder ကို ပြန်ဆော့သည်၊ `open` သည် builder ကို borrow လုပ်ပြီး open ကို ပြီးစေသည်။`direct(true)` သည် backend ကို native unbuffered transfer ဖွင့်ရန် လိုအပ်သည်—device လိုအပ်ချက်ကို မဖြည့်နိုင်ပါက open တိုက်ရိုက် မအောင်မြင်၊ page cache သို့ နှေးနွေး ပြန်လည်မသွားပါ—caller ၏ fallback branch သည် ထို့ကြောင့် အမြဲရောက်နိုင်သည်။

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

`raw_opt` သည် lower-level `hio_trait::OpenOpt` ကို ရယူပြီး၊ `driver` သည် bound driver ကို ရယူသည်။

### fixed-point transfer နှင့် storage governance

`File::read_at` နှင့် `write_at` တစ်ခုစီက transfer တစ်ကြိမ်စီကို initiate လုပ်ပြီး actual byte count နှင့် buffer ကို return လုပ်သည်။ `read_exact_at` နှင့် `write_all_at` တွေက internal loop လုပ်ပြီး တစ်ကြိမ်စီ process မလုပ်ရသေးသော segment တစ်ခုကို same buffer ပေါ် မှာ view တစ်ခုအဖြစ် pass လုပ်ကာ byte မှတ်ပုံကို copy မလုပ်ဘူး။ `readv_at` နှင့် `writev_at` တွေက driver က `FsExtDriver` ကို implement လုပ်ထားရပြီး scatter-gather buffer တွေကို accept လုပ်ကာ `&self` ဖြင့် call လုပ်သည်။ `read_to_end(off, prealloc_max)` က specified offset မှ file end အထိ ဖတ်သည်။

`sync_data`、`sync_barrier`、`sync_all` တို့သည် persistence အဆင့်သုံးဆင့်နှင့် သက်ဆိုင်ပြီး;`set_len` သည် truncate သို့မဟုတ် extend လုပ်ဆောင်ပြီး `allocate` သည် ဖိုင်အလျား မတိုးစေဘဲ နေရာကို ကြိုတင်သတ်မှတ်ပေးကာ `advise` သည် access pattern ကို အကြံပြုပြီး `stat` သည် metadata ကို ဖတ်ရှုကာ `close` သည် handle ကို စားသုံးပြီး လွှတ်ပေးခြင်းပြီးစီးမှုကို စောင့်ဆိုင်းသည်;destructor ကမူ `file_drop` မှတစ်ဆင့် synchronous အနေဖြင့် ပြန်လည်အပ်နှံသဖြင့် လမ်းကြောင်းနှစ်ခုစလုံးတွင် descriptor leak လုံးဝမဖြစ်စေပါ။

`File::open` သည် read-only ဖြင့်ဖွင့်၊ `File::create` သည် write နှင့် truncate၊ `File::from_raw` သည် backend တွင် ဖွင့်ပြီးသော handle ကို လက်ခံသည်။

### I/O Scheduling

`IoSched` က `IoClass` နှင့် `IoOpKind` အလိုက် in-flight byte count ကို restrict လုပ်ပြီး budget ကို နောက်ကျသွားသော request တွေကို အရင် suspend လုပ်ကာ completed I/O တွေက quota ပြန်ပေးမှမှ release လုပ်သည်။

- `new(max_inflight_cost)` နှင့် `with_default` ဖြင့် scheduler ကို create လုပ်ပြီး `DEFAULT_MAX_INFLIGHT_COST` က 4 MiB ဖြစ်သည်။
- `acquire` က `IoPermitFut` ကို return လုပ်ပြီး `IoPermit` ကို wait လျှင် operation ကို initiate လုပ်နိုင်သည်။
- `read_at`၊ `write_at`၊ `readv_at` နှင့် `writev_at` တို့သည် ခွင့်ပြုထားသော အကန့်အသတ်အတွင်း သက်ဆိုင်ရာ သတ်မှတ်နေရာမှ ဒေတာပို့ဆောင်မှုများကို ဆောင်ရွက်ကြပြီး၊ ၎င်းတို့လေးမျိုးစလုံးသည် `&File<D>` ကိုသာ လက်ခံသည်။ တစ်ခုတည်းသော handle ပေါ်တွင် offset မတူညီသည့် ဖတ်ရေးမှုများကို တစ်ပြိုင်နက် ဆောင်ရွက်နိုင်သည်။ `readv_at` နှင့် `writev_at` တို့အတွက် `FsExtDriver` လည်း လိုအပ်သည်။
- `set_share`၊ `share`၊ `set_class_cfg` တွေက I/O ခြားခြားအလိုက် share နှင့် cost parameters တွေကို adjust လုပ်သည်။

### Extended Operations

`ext` ကို enable လုပ်လျှင် `hio_fs::ext` မှာ `birthtime_ns`၊ `ino`၊ `try_lock_range`၊ `unlock_range`၊ `read_link`၊ `symlink`၊ `hard_link`၊ `set_time` နှင့် `unsafe fn from_raw` တို့ကို provide လုပ်သည်။ Range lock နှင့် link operations တွေက `FsExtDriver` လိုအပ်သည်။

`watch` ကို enable လုပ်လျှင် `FileWatch::open` က driver၊ path နှင့် `WatchFilter` ကို accept လုပ်ပြီး၊ `next` က directory events တွေကို caller က ပေးထားသော `Vec<DirEvent>` မှာ write လုပ်ကာ၊ `close` က watch ကို release လုပ်သည်။

### sector writing

`DirectBufWriter::new` သည် 4KB sector သုံးပြီး၊ `with_sector` သည် 4KB ထက်မနည်းသော 2 ၏ power များကို လက်ခံသည်—မမှန်ကန်သော တန်ဖိုးများအတွက် `FsError::InvalidSectorSize` ပြန်ဆော့သည်။

`write` သည် length မသေချာသော slice များကို လက်ခံပြီး၊ full sector ပြည့်ချီးတွင် ချီးတင်သည်။`flush` သည် မောက်ဆုံး block ကို ပြည့်အပ်ပြီး၊ ထို့နောက် ဆက်လက်ရေးနိုင်သည်။`close` သည် ပြည့်အပ်၊ လိုအပ်ပါက written length အထိ truncate လုပ်ပြီး close သည်။write မအောင်မြင်ပါက sector ကို internal တွင် တင်ဆက်ထားပြီး၊ မောက်နီး `write` သို့မဟုတ် `flush` သည် ပြန်စစ်ပြီးမှ ဆက်လုပ်မည်—caller က ပြန်ပေးစရာ မလိုတော့။

`flush_mode` သည် padding နည်းစရားကို ရွေးသည်—`FlushMode::ZeroPad` သည် zero-padding သာလုပ်၊ `FlushMode::ReadModifyWrite` သည် မူရင်း sector ကို ပြန်ဖတ်ပြီး၊ logical end နောက်တွင်ရှိသော bytes များကို ထိန်းသိမ်းသည်။`sync_on_flush` သည် တစ်ကြိမ်တိုင်း flush တွင် device write cache အထိ ချီရောက်စေသည်။`exact_len` သည် file length ကို logical write length နှင့် ညီအောင်—zero-padding တွင်သာ အလုပ်လုပ်သည်။read-modify-write သည် sector tail ကို ထိန်းသိမ်းရန် ဖြစ်သည်။

### Pooling ဖြင့် streaming ဖတ်ခြင်း/ရေးခြင်း

`FileBufReader::new` သည် 64KB block သုံးပြီး၊ `with_class` သည် `SizeClass` ကို ဆိုထားသည်။`fill_buf` သည် current window ကို လွှဲပေး၊ `consume` သည် prefix ကို ပြန်လှပ်၊ `read` နှင့် `read_exact` သည် caller ၏ slice ထဲ တိုက်ရိုက် copy ပြီး၊ window ပြည့်လွဲမှ buffer ကို ပြန်လှပ်သည်။`release_idle` သည် မပြည့်လွဲသေးသော window ကိုလည်း buffer pool သို့ ပြန်လှပ်ပြီး၊ file offset ကို မဖတ်သေးသော bytes များဆီသို့ ပြန်ယူကာ၊ မောက်နီး read တွင် ထပ်ယူမည်။

`FileBufWriter::new` နှင့် `with_class` သည် အသုံးပြုမှုတူသည်။`write_all` သည် bytes များကို pool block တွင် တင်ဆက်ပြီး၊ ပြည့်ချီးတွင် commit၊ `flush` သည် ကျန်ရှိသော bytes များကို commit လုပ်ပြီး buffer ကို ပြန်လှပ်သည်။short read သည် stop offset မှ ဆက်လက်ဖတ်ပြီး၊ `Interrupted` ကို internal တွင် ပြန်စစ်သည်—buffer block ကို ထပ်ယူစရာ မလိုတော့။

unbuffered file များအတွက် `DirectBufWriter` သုံးပါ—pooled writer သည် `flush` တွင် sector တစ်ခုလုံး မပြည့်သော length ကိုသာ commit နိုင်သည်။

### Zero-copy ဖြင့် ဖိုင်လွှဲပြောင်းခြင်း

`send_file` သည် `AsDriverFile` နှင့် `AsDriverSock` ကို လက်ခံပြီး၊ နှစ်ခုလုံး တစ်ခုတည်းသော driver တွင်ရှိသည်ကို စစ်ဆေးပြီး kernel transfer ကို loop ဖြင့် ပြုလုပ်သည်—request length ပို့သွားသည့်အထိ သို့မဟုတ် file end သို့ ရောက်မည်၊ actual transfer byte count ကို ပြန်ဆော့သည်။

`send_file_fallback` သည် `AsyncWriteRent` သာရှိသော transfer များအတွက်—64KB ဖြင့် buffer pool မှ block များယူ၊ ဖတ်သည့်အခါ ရေးသည်၊ block ကို တစ်ကြိမ်တိုင်း commit ပြီး ပြန်လှပ်သည်။တစ်ကြိမ်တိုင်း read တွင် writable range ကို request interval အထိ နှောင့်ချုပ်ပြီး၊ driver သည် interval အပြင်တွင် မဖတ်မည်။

### free operations

`read` သည် file အတိုင်းအတာလုံး ဖတ်၊ `write` သည် file အတိုင်းအတာလုံး overwrite၊ `metadata` သည် path metadata ဖတ်၊ `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` နှင့် `read_dir` သည် တူညီသော directory operations များကို ကိုက်ညီပြီး၊ `list_file_li` သည် directory အောက်တွင် regular file များ၏ နာမည်များသာ ပြန်ဆော့သည်။

## စွမ်းဆောင်ရည် အကဲဖြတ်ခြင်း အသေးစိတ်

${ ./bench/detail.md }
