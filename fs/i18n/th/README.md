# hio_fs

เลเยอร์ระบบไฟล์แบบเอซิงโครนัสของ hio

ด้วย open เพียงครั้งเดียว, transfer แบบ fixed-point เพียงคู่หนึ่ง และ free operations เพียงกลุ่มเดียว ก็ครอบคลุมข้อกำหนดทั้งหมดของ storage engine ต่อ disk: อ่าน-เขียนตาม offset, การ persist สามระดับ, การ reserve พื้นที่, คำแนะนำ cache, การสร้าง directory, การ rename และ list

ทั้งชุด interface ไม่มี conditional compilation ตาม OS เลย การ call เดียวกันสามารถ drive ทั้ง in-memory simulation, kqueue, io_uring และ IOCP backend

ตัวเลือก open จะ bind กับ driver ใด driver หนึ่ง และคืนค่า `File` โดยตรง `File` implement feature fixed-point rent ไว้แล้ว helper ทั่วไปจึงไม่ต้องระบุประเภท driver เฉพาะ

`DirectBufWriter` จะประกอบ slice ขนาดเล็กความยาวใดก็ได้ให้เต็ม sector แล้วเขียนลงไฟล์ที่เปิดแบบ non-buffered `FileBufReader` และ `FileBufWriter` จะ borrow block เดียวจาก buffer pool ในแต่ละครั้ง เมื่อ handle หยุดชั่วคราวจะไม่ครอบครอง buffer

`send_file` จะ trigger การ transfer ระดับ kernel ก็ต่อเมื่อไฟล์และ socket อยู่ใน driver เดียวกันเท่านั้น `send_file_fallback` ให้การ relay แบบ pool สำหรับ backend ที่ไม่มี sendfile

ทุก path parameter มี lifecycle เป็นของตัวเอง path ในท้องถิ่นที่อายุสั้นสามารถส่งให้งานใดก็ได้โดยตรง โดยไม่ต้องยืดการ borrow ของ driver

เปิดใช้งาน `std` โดยค่าเริ่มต้น โดยมีอินเทอร์เฟซที่สะดวกสำหรับ `Path`/`OsString` และรองรับการแปลงไปมากับ `std::io::Error`; เมื่อปิดไว้ จะบิลด์ด้วย `no_std + alloc` และส่งพาธเข้ามาผ่าน `PathArg`。`ext` เปิดใช้งานเมทาดาทาส่วนขยาย การล็อกช่วง I/O แบบ scatter-gather และการดำเนินการกับลิงก์ ส่วน `watch` เปิดใช้งาน `FileWatch` โดยทั้งสองต้องใช้ `std`。

## การประเมินประสิทธิภาพ

${ ./bench.md }

## จุดเด่นหลัก

- Driver คือ context: `OpenOpt::new(driver)` จะจำ driver ไว้, `open` คืนค่า `File` โดยตรง; `File` implement ทั้ง `AsyncReadAtRent`, `AsyncWriteAtRent` และ `AsDriverFile` การอ่านตาม offset ไม่ advance cursor ผู้อ่านหลายคนใช้ handle เดียวกันได้
- การ sync สามระดับ: `sync_data` flush เฉพาะข้อมูล, `sync_barrier` ครอบคลุม metadata ด้วย, `sync_all` ยืนยันถึงหลัง device write cache (บน macOS คือ `F_FULLFSYNC`)
- การประกอบ sector อัตโนมัติ: `DirectBufWriter` ถือ buffer sector-aligned ไว้ภายใน เขียนเต็ม sector จะ flush ทันที `flush` จะเติม block สุดท้ายตาม `FlushMode` — zero pad หรืออ่าน sector เดิมกลับเพื่อ preserve ไบต์ท้าย sector ไม่มี heap allocation ใน hot path
- การอ่าน/เขียนแบบสตรีมผ่านพูล: `FileBufReader` และ `FileBufWriter` ยืมบล็อกจาก [BufPool](https://docs.rs/hio_buf) ตามความต้องการ เมื่อใช้จบแล้วคืนทันที ฮานเดิลที่ว่างอยู่ไม่กินหน่วยความจำ
- Zero-copy โดยไม่มีความขึ้นต่อกันข้าม: `send_file` constrain เฉพาะ `SendFileDriver`, `AsDriverFile` และ `AsDriverSock` เท่านั้น ตรวจสอบก่อนว่าไฟล์และ socket มาจาก driver เดียวกัน ก่อนส่งต่อให้ backend trigger `sendfile`, `SPLICE` หรือ `TransmitFile`; package นี้จึงไม่ depend กับ network protocol package ใดเลย
- ความเป็นเจ้าของเชิงเส้นของแฮนเดิล: `close` จะบริโภคแฮนเดิลและรอให้การปิดแบบ asynchron ของไดรเวอร์เสร็จสมบูรณ์; ส่วน destructor จะปล่อยแฮนเดิลแบบซิงโครนัสผ่าน `file_drop` ใน thread ผู้เรียกใช้ โดยไม่มีการจัดสรรหน่วยความจำและไม่พึ่งพา executor

## การจัดวางไฟล์

- `src/error.rs`: ไบรน์ช์ `Io`, `InvalidSectorSize`, `DriverMismatch` ของ `FsError`, อเลียส `Result` และการแปลงเป็น `std::io::Error`
- `src/opt.rs`: chain builder ของ `OpenOpt` ครอบคลุม read/write, create, exclusive create, truncate, append, direct write, no cache และ permission bits
- `src/file.rs`: การ open, transfer แบบ fixed-point, fill read และ drain write, sync, truncate, reserve, advise, metadata และ close ของ `File`
- `src/op.rs`: free functions สำหรับอ่าน-เขียนทั้งไฟล์และการจัดการ directory รับ driver และ path
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` และ `DEFAULT_MAX_INFLIGHT_COST` สำหรับจำกัดจำนวนไบต์ที่อยู่ระหว่างดำเนินการตามประเภท I/O。
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` และ `FileBufWriter`, ลูปลองใหม่เมื่อถูกขัดจังหวะและบัฟเฟอร์ชั่วคราวร่วมกัน
- `src/ext.rs`: การดำเนินการส่วนขยายภายใต้ฟีเจอร์ `ext` รวมถึงไทม์สแตมป์ inode การล็อกช่วง ฮาร์ดลิงก์ และซิมบอลิกลิงก์。
- `src/watch.rs`: `FileWatch` ภายใต้ฟีเจอร์ `watch` ซึ่งจำกัดการเฝ้าดูไดเรกทอรีให้เหลือเพียงชื่อไฟล์เดียว。
- `src/send_file.rs`: `send_file` และ `send_file_fallback`
- `examples/fs_direct.rs`: demo ฉบับสมบูรณ์ ที่เขียนแบบ non-buffered เป็น fragment ความยาวคี่ แล้วอ่านกลับผ่าน pooled reader เพื่อตรวจสอบ

## การใช้งานและอินเทอร์เฟซ

ตัวอย่างที่รันได้สมบูรณ์ด้านล่างตรงกับ `examples/fs_direct.rs`:

```rust
//! เขียนบล็อกขนาดคี่ผ่านตัวเขียนที่จัดแนวตามเซกเตอร์ลงไฟล์แบบไม่บัฟเฟอร์ แล้วอ่านกลับผ่านตัวอ่านแบบพูล
//!
//! เบ็กเอนด์จำลองเก็บตัวอย่างทั้งหมดในหน่วยความจำ จึงทำงานได้โดยไม่ต้องสัมผัสดีสคริปเตอร์จริงในทุกสภาพแวดล้อม ทุก future จะถูกขับเคลื่อนโดย
//! ลูปเล็กด้านล่างขับเคลื่อน ไม่ต้องใช้ crate อีคิวเตอร์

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

/// ขนาดบล็อกที่ส่งให้ตัวเขียน ทั้งหมดไม่จัดแนวตามเซกเตอร์
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// ดิเรกทอรีที่ตัวอย่างเขียนลง
const DIR: &str = "/demo";

/// โพล `fut` ระหว่างขั้นตอนของลูป ขับเคลื่อนจนกว่าจะเสร็จ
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
  // ก่อนที่เบ็กเอนด์จะประกาศรองรับ เบ็กเอนด์จำลองจะปฏิเสธการเปิดแบบไม่บัฟเฟอร์
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // บล็อกความยาวใดก็ตาม ถูกสตรีมมิ่งประกบเป็นเซกเตอร์เต็ม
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
  // ตัด zero-fill ของเซกเตอร์สุดท้ายให้กลับเข้าความยาวเชิงตรรกะ
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // อ่านกลับครั้งเดียวผ่านบล็อกพูลหนึ่งบล็อก ได้ไบต์ที่ต้องการพอดี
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

### การ open

ทุก method ของ `OpenOpt` จะ consume แล้วคืน builder, `open` borrow builder เพื่อทำ open ให้เสร็จ `direct(true)` กำหนดว่า backend ต้องเปิด non-buffered transfer แบบ native; เมื่ออุปกรณ์ไม่รองรับ open จะ fail ทันที โดยไม่ silently retreat ไปที่ page cache ทำให้ fallback branch ของผู้เรียกใช้ถึงได้เสมอ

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

`raw_opt` ดึง `hio_trait::OpenOpt` ฐานออกมา, `driver` ดึงไดรเวอร์ที่จับคู่ไว้

### Fixed-point transfer และการจัดการ storage

`File::read_at` และ `write_at` เริ่มการถ่ายโอนหนึ่งครั้งต่อการเรียก และคืนค่าจำนวนไบต์จริงพร้อมบัฟเฟอร์。`read_exact_at` และ `write_all_at` วนลูปภายใน โดยแต่ละรอบส่งเฉพาะส่วนที่ยังไม่ได้ประมวลผลผ่านวิวของบัฟเฟอร์ตัวเดิม และไม่คัดลอกไบต์ตลอดกระบวนการ。`readv_at` และ `writev_at` กำหนดให้ไดรเวอร์ต้อง implement `FsExtDriver` รองรับบัฟเฟอร์แบบ scatter-gather และเรียกด้วย `&self`; ส่วน `read_to_end(off, prealloc_max)` อ่านจากออฟเซ็ตที่ระบุจนถึงท้ายไฟล์。

`sync_data`, `sync_barrier`, `sync_all` สอดคล้องกับการ persist ข้อมูลสามระดับ; `set_len` ตัดทอนหรือขยาย, `allocate` สำรองพื้นที่โดยไม่เพิ่มความยาวไฟล์, `advise` แจ้งรูปแบบการเข้าถึง, `stat` อ่าน metadata, `close` บริโภคแฮนเดิลและรอให้ปล่อย; ส่วน destructor จะส่งคืนแบบซิงโครนัสผ่าน `file_drop` ทั้งสองเส้นทางไม่รั่ว descriptor

`File::open` เปิดแบบ read-only, `File::create` เปิดเพื่อเขียนและ truncate, `File::from_raw` ครอบครอง handle ที่ backend เปิดไว้แล้ว

### การจัดกำหนดการ I/O

`IoSched` จำกัดจำนวนไบต์ที่อยู่ระหว่างดำเนินการตาม `IoClass` และ `IoOpKind` โดยคำขอที่เกินงบประมาณจะถูกระงับไว้ก่อน แล้วจึงอนุญาตให้ดำเนินการต่อเมื่อ I/O ที่เสร็จสิ้นคืนโควตาแล้ว。

- `new(max_inflight_cost)` และ `with_default` ใช้สร้างตัวจัดกำหนดการ โดย `DEFAULT_MAX_INFLIGHT_COST` มีค่า 4 MiB。
- `acquire` คืนค่า `IoPermitFut` เมื่อรอจนได้รับ `IoPermit` แล้วจึงเริ่มดำเนินการได้。
- `read_at`, `write_at`, `readv_at`, `writev_at` จะดำเนินการส่งข้อมูลแบบระบุตำแหน่งที่สอดคล้องกันภายใต้ข้อจำกัดของใบอนุญาต โดยทั้งสี่ฟังก์ชันจะรับเฉพาะ `&File<D>` เท่านั้น การอ่านและเขียนที่ตำแหน่งออฟเซ็ตต่างกันบนแฮนเดิลเดียวกันสามารถทำงานพร้อมกันได้ นอกจากนี้ `readv_at` และ `writev_at` ยังต้องการ `FsExtDriver` อีกด้วย
- `set_share`, `share`, `set_class_cfg` ปรับส่วนแบ่งและพารามิเตอร์ต้นทุนของ I/O แต่ละประเภท。

### การดำเนินการส่วนขยาย

เมื่อเปิดใช้งาน `ext` แล้ว `hio_fs::ext` จะจัดเตรียม `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` และ `unsafe fn from_raw` ไว้ให้ใช้งาน。การล็อกช่วงและการดำเนินการกับลิงก์ต้องใช้ `FsExtDriver`。

เมื่อเปิดใช้งาน `watch` แล้ว `FileWatch::open` จะรับไดรเวอร์ พาธ และ `WatchFilter` ส่วน `next` จะเขียนเหตุการณ์ของไดเรกทอรีลงใน `Vec<DirEvent>` ที่ผู้เรียกจัดเตรียมไว้ และ `close` จะปล่อยการเฝ้าดู。

### การเขียน sector

`DirectBufWriter::new` ใช้ sector 4KB, `with_sector` รับ power of 2 ที่ไม่น้อยกว่า 4KB ค่าที่ไม่ถูกต้องคืน `FsError::InvalidSectorSize`

`write` รับ slice ความยาวใดก็ได้ เขียนเต็ม sector จะ flush ทันที; `flush` เติม block สุดท้ายให้ครบ จากนั้นยังเขียนต่อได้; `close` เติมให้ครบ, truncate ตามความยาวที่เขียน (ถ้าต้องการ) และปิด เมื่อเขียน fail sector นั้นยังคงถูกเก็บใน buffer ภายใน ครั้งถัดไป `write` หรือ `flush` จะ retry ก่อน ผู้เรียกใช้ไม่ต้องส่งใหม่

`flush_mode` เลือกรูปแบบการเติม: `FlushMode::ZeroPad` zero pad เท่านั้น, `FlushMode::ReadModifyWrite` อ่าน sector เดิมกลับก่อน เพื่อ preserve ไบต์ที่เก็บไว้หลังจุดสิ้นสุด logic `sync_on_flush` ให้ทุกครั้งที่ flush ยืนยันถึง device write cache `exact_len` ให้ความยาวไฟล์เท่ากับ logic write length มีผลเฉพาะใน mode zero pad — การ read-modify-write ตั้งใจไว้เพื่อ preserve ท้าย sector อยู่แล้ว

### การอ่าน-เขียนแบบ pool/streaming

`FileBufReader::new` ใช้ block 64KB, `with_class` ระบุ `SizeClass` `fill_buf` borrow window ปัจจุบัน, `consume` คืน prefix, `read` และ `read_exact` copy ตรงไป slice ของผู้เรียก เมื่อ window หมดจะคืน buffer ทันที; `release_idle` คืน window ที่ยังไม่อ่านหมดไปยัง buffer pool และถอย file offset กลับไปที่ยังไม่ได้_read ครั้งถัดไปจะอ่านเจออีกครั้ง

`FileBufWriter::new` และ `with_class` ใช้งานเหมือนกัน `write_all` เก็บ bytes ไว้ใน pool block ชั่วคราว เต็มแล้ว commit; `flush` ส่ง bytes ที่เหลือและคืน buffer การอ่านแบบ short จะต่อจาก offset ที่หยุดไว้, `Interrupted` retry ภายใน buffer block ไม่ถูก borrow ใหม่เพราะเหตุนี้

ไฟล์แบบ non-buffered ควรใช้กับ `DirectBufWriter`: pooled writer อาจ commit ความยาวน้อยกว่า 1 sector ตอน `flush`

### การส่งไฟล์แบบ zero-copy

`send_file` รับ `AsDriverFile` และ `AsDriverSock` ตรวจสอบว่าทั้งสองมาจาก driver เดียวกัน แล้ว loop trigger kernel transfer จนครบ requested length หรือพบ EOF, คืนจำนวน bytes ที่ transfer จริง

`send_file_fallback` สำหรับ transmission ที่มีแค่ `AsyncWriteRent`: borrow block 64KB จาก buffer pool, อ่านแล้วเขียน, คืน block หลัง commit ทุกครั้ง writable range ของแต่ละ read จะถูก narrow เข้า request interval, driver ไม่อ่านเกิน interval

### Free operations

`read` อ่านทั้งไฟล์, `write` ครอบทั้งไฟล์, `metadata` อ่าน path metadata, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` และ `read_dir` ตรงกับ directory operations ที่ชื่อเดียวกัน, `list_file_li` คืนเฉพาะชื่อ regular files ใน directory

## รายละเอียดการประเมินประสิทธิภาพ

${ ./bench/detail.md }
