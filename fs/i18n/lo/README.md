# hio_fs

ຊັ້ນລະບົບໄຟລ໌ແບບອາຊິນ໌ຂອງ hio.

ດ້ວຍການເປີດຄັ້ງດຽວ, ການສຳເນຽມຈຸດປະເສດຄູ່ໜຶ່ງ ແລະ ການດຳເນີນການອິດເລຍກຸ່ມໜຶ່ງ, ປຸມຄວາມຕ້ອງການທັງໝົດຂອງແຮງຈູງເກັບຂໍ້ມູນຕໍ່ຖອກບັນທຶກ: ອ່ານ/ຂຽນຕາມ offset, ການຄົງເກັບສາມລະດັບ, ການຄັດເກັບພື້ນທີ່, ການແນະນຳ cache, ສ້າງ directory, ປ່ຽນຊື່ ແລະ ລະບຽບ.

ໃນຕົວປະກອບທັງໝົດບໍ່ມີການ compile ຕາມເງື່ອນໄຂ OS, ການເອີ້ນດຽວກັນສາມາດຂັບ in-memory simulation ແລະ ຂັບ backend ຂອງ kqueue, io_uring ແລະ IOCP ໄດ້.

ຕົວເລືອກການເປີດຖືກ bind ເຂົ້າກັບ driver ດ້ວຍກັນ, ແລ້ວຄືນ `File` ໂດຍກົງ. `File` ຕັ້ງໄວ້ trait ການເຊັງເກີຈຸດປະເສດ, ອຸປະກອນຊ່ວຍທົ່ວໄປບໍ່ຈຳເປັນຕ້ອງຊື່ຊະນິດ driver ສະເພາະ.

`DirectBufWriter` ງ່າງ slice ນ້ອຍຂະໜາດໃດກໍໄດ້ເປັນ sector ແບບເຕັມ, ຂຽນເຂົ້າໄປໃນໄຟລ໌ທີ່ເປີດແບບ unbuffered. `FileBufReader` ແລະ `FileBufWriter` ຕາມຄັ້ງໜຶ່ງໃຊ້ block ໜຶ່ງ ຈາກ buffer pool, ເມື່ອ handle ຢຸດໃຊ້ກໍບໍ່ຄວບຄຸມ buffer ຕໍ່.

`send_file` ຈະເລີ່ມ kernel transfer ພຽງໃນກໍລະນີ file ແລະ socket ຢູ່ໃນ driver ດຽວກັນ, `send_file_fallback` ໃຫ້ backend ທີ່ບໍ່ມີ sendfile ໂດຍໃຊ້ buffer pool ເປັນຕູ້ກາງ.

ທຸກປາຣາເມເຕີ path ມີ lifecycle ຂອງຕົນເອງ. Path ເຂດທີ່ມີຊີວິດສັ້ນສາມາດໃຫ້ໂທມໃນການດຳເນີນໄດ້ໂດຍກົງ ໂດຍບໍ່ຈຳເປັນຕ້ອງຍາດ borrow ຂອງ driver.

`std` ຖືກສະຫຼັບໂດຍເປັນກຽດ, ໃຫ້ຕົວເຊື່ອມຕໍ່ `Path`/`OsString` ສະດວກ ແລະ ປ່ຽນໄປມາກັບ `std::io::Error`; ເມື່ອປິດ ຈະສ້າງດ້ວຍ `no_std + alloc`, ດິນຖ້ວມຖືກສົ່ງເຂົ້າດ້ວຍ `PathArg`. `ext` ເປີດຂໍ້ມູນພຸດຄວາມກວ້າງ, ແກ້ວກັນໄລຍະ, I/O ສຳແດງ-ລວບລວມ ແລະ ການປະຕິບັດລິ້ງ, `watch` ເປີດ `FileWatch`, ສອງຢ່າງນີ້ຕ້ອງການ `std`.

## ການປະເມີນປະສິດທິພາບ

${ ./bench.md }

## ຈຸດເດັ່ນຫຼັກ

- Driver ຄື context: `OpenOpt::new(driver)` ສຳເນີນ driver ໄວ້, `open` ຄືນ `File` ໂດຍກົງ; `File` ຕັ້ງໄວ້ `AsyncReadAtRent`, `AsyncWriteAtRent` ແລະ `AsDriverFile` ກຳກັນ, ອ່ານຕາມ offset ບໍ່ຍຶດ cursor ໄປໜ້າ, ຫຼາຍຜູ້ອ່ານສາມາດໃຊ້ handle ດຽວກັນໄດ້.
- ການ sync ສາມລະດັບ: `sync_data` ຮີມຂໍ້ມູນພຽງ, `sync_barrier` ຮີມລວມ metadata ໃນ, `sync_all` ໄປຈົນເຖິງ device write cache (ໃນ macOS ຄື `F_FULLFSYNC`).
- Sector ງ່າງດ້ວຍຕົນເອງ: `DirectBufWriter` ຍຶດ buffer ທີ່ sector-aligned ຢູ່ພາຍໃນ, ຂຽນໄດ້ຄົບ sector ຮີມທັນທີ, ເວລາ `flush` ຈຳເປັນຕ້ອງພາກສ່ວນສຸດທ້າຍຕາມ `FlushMode` — zero pad ຫຼື ອ່ານກັບ sector ບ່ອນເດີມ ແລະ ຮັກສາ byte ຫຼັງ. ໃນ hot path ບໍ່ມີ heap allocation.
- ການອ່ານ-ຂຽນແບບແຫຼວທີ່ໃຊ້ pool: `FileBufReader` ແລະ `FileBufWriter` ກຳກັນບລັອກຈາກ [BufPool](https://docs.rs/hio_buf) ຕາມຄວາມຕ້ອງການ, ຫຼັງຈາກຫຼຸດໝົດແລ້ວກໍ່ຖອຍກັບ, ເອກະລັກທີ່ບໍ່ໃຊ້ງານບໍ່ໃຊ້ສະຖານທີ່ໃນແມ່ນວຽງ.
- Zero-copy ບໍ່ມີ cross-dependency: `send_file` ຈຳກັດພຽງ `SendFileDriver`, `AsDriverFile` ແລະ `AsDriverSock`, ຕົກກ່ອນວ່າ file ແລະ socket ມາຈາກ driver ດຽວກັນ, ແລ້ວໃຫ້ backend ເຕີບເຕົ້າ `sendfile`, `SPLICE` ຫຼື `TransmitFile`; ໂປແກຢ໌ນີ້ສະນັ້ນບໍ່ຕ້ອງການ network protocol package ໃດໆ.
- ສິດເຂົ້າໃຊ້ຮອບຕາແບບເສັ້ນ: `close` ໃຊ້ຈົບຮອບຕາແລະລໍາ driver ຕັ້ງແບບບໍ່ດຽວກັນ; ຕາຍຈະປ່ອຍຮອບຕາແບບດຽວກັນຜ່ານ `file_drop` ໃນ thread ທີ່ສະກັດເອົາ, ບໍ່ມີການແຈກງານ, ແລະບໍ່ອາໄສ executor.

## ການຈັດໄວ້ໄຟລ໌

- `src/error.rs`: ເສັ້ນໂຮມ `Io`, `InvalidSectorSize`, `DriverMismatch` ຂອງ `FsError`, ເອລີເອັສ `Result` ແລະ ການປ່ຽນແປງສູ່ `std::io::Error`.
- `src/opt.rs`: `OpenOpt` chain builder, ປຸມອ່ານ/ຂຽນ, ສ້າງ, ສ້າງແບບລັອກ, truncate, append, direct write, no-cache ແລະ permission bits.
- `src/file.rs`: ການເປີດ, ການສຳເນຽມຈຸດປະເສດ, ອ່ານ fill ແລະ ຂຽນ drain, sync, truncate, allocate, advise, metadata ແລະ close ຂອງ `File`.
- `src/op.rs`: free function ສຳລັບອ່ານ/ຂຽນ file ທັງໆ ແລະ ການຈັດການ directory, ຮັບ driver ແລະ path.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` ແລະ `DEFAULT_MAX_INFLIGHT_COST`, ແກ້ວກັນຈຳນວນໄບັດໃນທາງຕາມປະເພດ I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` ແລະ `FileBufWriter`, ລູບແບບ retry ເມື່ອຂາດການ ແລະ ລູບແບບສະໝັກຊ້ອນທີ່ຮ່ວມກັນ.
- `src/ext.rs`: ການປະຕິບັດກວ້າງຂະໜາດຕາມຄຸນສົມບັດ `ext`, ລວມເຖິງເວລາສະທ້ອບ, inode, ແກ້ວກັນໄລຍະ ແລະ ລິ້ງຮຸບ, ລິ້ງສັນຍາລັກ.
- `src/watch.rs`: `FileWatch` ຕາມຄຸນສົມບັດ `watch`, ຫຼຸດແຫວງການຂວດສອບໂຟ້ລເດີໃຫ້ແກ່ຊື່ໄຟລ໌ດຽວ.
- `src/send_file.rs`: `send_file` ແລະ `send_file_fallback`.
- `examples/fs_direct.rs`: ຕົວຢ່າງຄົບຂອງການຂຽນ unbuffered ເປັນ fragment ທີ່ບໍ່ຄົບ sector, ຕໍ່ມາອ່ານກັບໂດຍ pool reader ເພື່ອກວດກາ.

## ການໃຊ້ງານ ແລະ ເຄື່ອງປະສານ

ຕົວຢ່າງຄົບທີ່ run ໄດ້ລຸ່ມນີ້ ຕາມ `examples/fs_direct.rs`:

```rust
//! ຂຽນບລັອກຂະໜາດຄີກທີ່ບໍ່ແປ້ນເສັ້ນຂອງ sector ເຂົ້າໄປໃນໄຟລ໌ແບບບໍ່ເກັບຊ້ອນ ຜ່ານ writer ແບບແປ້ນເສັ້ນ, ແລ້ວອ່ານກັບມາຜ່ານ reader ແບບໃຊ້ pool.
//!
//! backend ສິ່ງຈຳລອງບັນທຶກຕົວຢ່າງທັງໝົດໄວ້ໃນແມ່ນວຽງ, ດັ່ງນັ້ນບໍ່ຕ້ອງໃຊ້ລະບົບຈິງກໍ່ຮັບໃຊ້ໄດ້ໃນສະພາບແວດລ້ອມໃດກໍ່ໄດ້. ແຕ່ລະ future ຖືກປັບໂດຍ
//! ລູບແບບນ້ອຍທີ່ຢູ່ລຸ່ມ, ບໍ່ຕ້ອງໃຊ້ crate ຂອງ executor.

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

/// ຂະໜາດບລັອກທີ່ໃຫ້ແກ່ writer, ເຫດທັງໝົດບໍ່ແປ້ນເສັ້ນຂອງ sector.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// ຖິ່ງທີ່ຕົວຢ່າງຂຽນເຂົ້າ.
const DIR: &str = "/demo";

/// ວັດ `fut` ລະຫວ່າງຂັ້ນຕອນໃນ loop, ປັບຈົນເຄັ່ງຖ້ຽວ.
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
  // ກ່ອນທີ່ backend ຍອມຮັບວ່າໄດ້ຮັບ, backend ສິ່ງຈຳລອງຈະປະຕິເສດການເປີດແບບບໍ່ເກັບຊ້ອນ.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // ບລັອກຂະໜາດໃດກໍ່ໄດ້, ຖືກຮວບຮວມແບບແຫຼວເປັນ sector ທັງໝົດ.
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
  // ຈື່ zero-padding ຂອງ sector ວ່າງສຸດກັບຄືນເປັນຍາວແທ້.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // ອ່ານກັບມາໂດຍບລັອກ pool ຄ້າວໜຶ່ງ, ໄດ້ byte ທັງໝົດພໍດີ.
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

## ຕົວປະກອບ

### ການເປີດ

ແຕ່ລະ method ຂອງ `OpenOpt` consume ແລ້ວຄືນ builder, `open` borrow builder ເພື່ອສຳເລັດການເປີດ. `direct(true)` ຕ້ອງການໃຫ້ backend ເປີດ unbuffered transfer ດ້ວຍຕົນເອງ; ຖ້າ device ບໍ່ສາມາດເຮັດໄດ້ ການເປີດຈະ fail ທັນທີ ບໍ່ແມ່ນຍອມ drop back ໄປ page cache, fallback branch ຂອງຜູ້ເອີ້ນຈຶ່ງຈະມີຜູ້ມາໄປສະເໝີ.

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

`raw_opt` ລາກ `hio_trait::OpenOpt` ເກນອອກມາ, `driver` ລາກລະບົບຈີບທີ່ຖືກຈັບອອກມາ.

### ການສຳເນຽມຈຸດປະເສດ ແລະ ການຈັດການ storage

`File::read_at` ແລະ `write_at` ແຕ່ລະຄັ້ງເລີກການສື່ສານໜຶ່ງຄັ້ງ, ກັບຄືນຈຳນວນໄບັດຈິງ ແລະ ເບຟເຟ. `read_exact_at` ແລະ `write_all_at` ລູບວຽນພາຍໃນ, ທຸກຄັ້ງສົ່ງພຽງແຕ່ສ່ວນທີ່ຍັງບໍ່ໄດ້ປະຕິບັດໄປຫາຮູບເງື່ອນຂອງເບຟເຟດຽວກັນ, ບໍ່ຄືນໄບັດຕົນເອງໃນທຸກຂັ້ນຕອນ. `readv_at` ແລະ `writev_at` ຕ້ອງການຕົວປະຕິບັດ `FsExtDriver`, ຮັບເບຟເຟບໍ່ຕໍ່ເນື່ອງ ແລະ ເອີ້ນດ້ວຍ `&self`; `read_to_end(off, prealloc_max)` ເອົາຈາກຕຳແໜ່ງທີ່ກຳນົດໄປຈົນສຸດໄຟລ໌.

`sync_data`, `sync_barrier`, `sync_all` ຕົກທົງກັບການບັນທຶກສາມລະດັບ; `set_len` ຈີບສັ້ນ ຫຼື ຂະຫຍາຍ, `allocate` ດັງຫວັງບໍລິມາດແຕ່ບໍ່ຂະຫຍາຍເຟ້, `advise` ໃຫ້ຄຳແນະນຳແບບການເຂົ້າເຖິງ, `stat` ຕົກທຸນ metadata, `close` ໃຊ້ຈົບຮອບຕາແລະລໍາປ່ອຍ; ຕາຍຈະຜ່ານ `file_drop` ຄືນແບບດຽວກັນ, ທັງສອງເສັ້ນບໍ່ລະເຫີນ descriptor.

`File::open` ເປີດແບບ read-only, `File::create` ຂຽນ ແລະ truncate, `File::from_raw` ຕາມ handle ທີ່ backend ເປີດໄວ້ແລ້ວ.

### ການກໍານົດລຳດັບ I/O

`IoSched` ແກ້ວກັນຈຳນວນໄບັດໃນທາງຕາມ `IoClass` ແລະ `IoOpKind`, ຂໍ້ເຂົ້າຮອດທີ່ເກີນງົບຈະຖືກຍືດໄວ້, ຈົນກວ່າ I/O ທີ່ສຳເລັດແລ້ວກັບຄືນອັດຕາສ່ວນລັ້ງຈຶ່ງປ່ອຍ.

- `new(max_inflight_cost)` ແລະ `with_default` ສ້າງກຳນົດລຳດັບ, `DEFAULT_MAX_INFLIGHT_COST` ເປັນ 4 MiB.
- `acquire` ກັບຄືນ `IoPermitFut`, ຮັບອາລາຈົນໄດ້ `IoPermit` ກໍ່ສາມາດເລີກປະຕິບັດການໄດ້.
- `read_at`, `write_at`, `readv_at`, `writev_at` ຈະດຳເນີນການສົ່ງຂໍ້ມູນແບບກຳນົດຈຸດທີ່ກົງກັນພາຍໃຕ້ຂອບເຂດທີ່ໄດ້ຮັບອະນຸຍາດ; ທັງສີ່ຟັງຊັນຮັບພຽງ `&File<D>` ເທົ່ານັ້ນ, ແລະການອ່ານ/ຂຽນທີ່ຈຸດ offset ຕ່າງກັນເທິງ handle ໜ່ວຍດຽວກັນສາມາດດຳເນີນໄປພ້ອມກັນໄດ້; `readv_at` ແລະ `writev_at` ຍັງຕ້ອງການ `FsExtDriver` ອີກດ້ວຍ.
- `set_share`, `share`, `set_class_cfg` ຈັດການປ່ຽນແກ້ຊື້ນສ່ວນ ແລະ ປາຣາມິເຕີຄ່າໃຊ້ຈ່າຍຂອງທຸກປະເພດ I/O.

### ການປະຕິບັດກວ້າງຂະໜາດ

ເມື່ອສະຫຼັບ `ext`, `hio_fs::ext` ໃຫ້ `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` ແລະ `unsafe fn from_raw`. ແກ້ວກັນໄລຍະ ແລະ ການປະຕິບັດລິ້ງ ຕ້ອງການ `FsExtDriver`.

ເມື່ອສະຫຼັບ `watch`, `FileWatch::open` ຮັບຕົວປະຕິບັດ, ດິນຖ້ວມ ແລະ `WatchFilter`, `next` ຂຽນເຫດການໂຟ້ລເດີລົງໃນ `Vec<DirEvent>` ທີ່ຜູ້ເອີ້ນໃຫ້, `close` ປ່ອຍການຂວດສອບ.

### ການຂຽນ sector

`DirectBufWriter::new` ໃຊ້ sector 4KB, `with_sector` ຮັບ power of 2 ທີ່ບໍ່ນ້ອຍກວ່າ 4KB, ຂໍ້ທີ່ບໍ່ຕັ້ງຄືນ `FsError::InvalidSectorSize`.

`write` ຮັບ slice ຂະໜາດໃດກໍໄດ້, ຂຽນໄດ້ຄົບ sector ຮີມລົງທັນທີ; `flush` ຈຳເປັນຕ້ອງພາກສ່ວນສຸດທ້າຍ, ຫຼັງຈາກນັ້ນຍັງສາມາດຂຽນຕໍ່ໄດ້; `close` ຈຳເປັນຕ້ອງພາກ, truncate ຕາມທີ່ຂຽນ ແລ້ວປິດ. ຖ້າຂຽນ fail, sector ນັ້ນຍັງຖືກຮັກສາໄວ້ພາຍໃນ, ວ່າງຕໍ່ໄປ `write` ຫຼື `flush` ຈະ retry ກ່ອນ, ຜູ້ໃຊ້ບໍ່ຈຳເປັນຕ້ອງ submit ໃໝ່.

`flush_mode` ຕັ້ງແບບ fill: `FlushMode::ZeroPad` ສຳເນີນ zero ພຽງ, `FlushMode::ReadModifyWrite` ອ່ານກັບ sector ບ່ອນເດີມກ່ອນ, ຮັກສາ byte ທີ່ຂຽນໄວ້ຫຼັງຈາກ logical end. `sync_on_flush` ໃຫ້ແຕ່ລະ sync ໄປຈົນເຖິງ device write cache. `exact_len` ໃຫ້ file length ເທົ່າກັບ logical write length, ໃຊ້ໄດ້ພຽງແທ້ໃນ zero pad — read-modify-write ມີຈຸດປະສົງເພື່ອຮັກສາຫຼັງຂອງ sector.

### ອ່ານ/ຂຽນແບບ pool streaming

`FileBufReader::new` ໃຊ້ block 64KB, `with_class` ຕັ້ງ `SizeClass`. `fill_buf` ໃຊ້ window ທີ່ກຳລັງ, `consume` ຄືນ prefix, `read` ແລະ `read_exact` copy ໄປໃນ slice ຂອງຜູ້ໃຊ້ໂດຍກົງ. ເມື່ອ window ເຈົ້າເຫມາ້ ຄືນ buffer ທັນທີ; `release_idle` ຄືນ window ທີ່ຍັງບໍ່ເຈົ້າເຫມາ້ກັບ buffer pool ແລະ ແຕ້ງ file offset ກັບໄປ unread bytes, ວ່າງຕໍ່ໄປຈະໄດ້ອີກ.

`FileBufWriter::new` ແລະ `with_class` ໃຊ້ແບບດຽວກັນ. `write_all` ຊຶ່ງ bytes ລົງໃນ pool block, ຂຽນໄດ້ຄົບ submit; `flush` ສົ່ງ bytes ທີ່ເຈົ້າເຫມາ້ ແລະ ຄືນ buffer. ອ່ານ short ຕໍ່ອ່ານຈາກ offset ທີ່ຢຸດ, `Interrupted` retry ພາຍໃນ, buffer block ຈະບໍ່ borrow ໃໝ່.

ໄຟລ໌ unbuffered ໃຫ້ໃຊ້ `DirectBufWriter`: pool writer ເວລາ `flush` ອາດຈະ submit ຄວາມຍາວບໍ່ຄົບ sector ດຽວ.

### ສຳເນຽມ file ເສື່ອສູນ

`send_file` ຮັບ `AsDriverFile` ແລະ `AsDriverSock`, ຕົກກ່ອນວ່າທັງສອງຢູ່ໃນ driver ດຽວກັນ ແລ້ວ loop ເລີ່ມ kernel transfer ຈົນເຖິງ requested length ຫຼື ເຖິງ file end, ຄືນ bytes ທີ່ transfer ແທ້.

`send_file_fallback` ສຳລັບ transfer ທີ່ມີພຽງ `AsyncWriteRent`: ຕາມ 64KB borrow block ຈາກ buffer pool, ອ່ານໄດ້ຂຽນຕັ້ງທັນທີ, block ຄືນຫຼັງແຕ່ລະ commit. Writable range ຂອງແຕ່ລະ read ຈະ narrow ລົງໃນ requested range, driver ຈະບໍ່ອ່ານອອກຈາກ range ນັ້ນ.

### ການດຳເນີນການອິດເລຍ

`read` ອ່ານ file ທັງໆ, `write` overwrite file ທັງໆ, `metadata` ອ່ານ metadata ຂອງ path, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` ແລະ `read_dir` ຕໍ່ຄູ່ກັບ directory operations ດຽວກັນ, `list_file_li` ຄືນພຽງ names ຂອງ regular files ໃນ directory.

## ລາຍລະອຽດການປະເມີນປະສິດທິພາບ

${ ./bench/detail.md }
