# hio_bare

ฝั่งหลัง bare-metal และ unikernel ของ hio ใช้ `BarePlatHook` ที่มาจากโค้ดระดับบอร์ดแทนที่การเรียก OS: นาฬิกาแบบ monotonic, การนอนหลับระยะยาวด้วย `wfi` และการขัดจังหวะระหว่างคอร์ (IPI), ตลอดจนรีงคอมพลีชันของอุปกรณ์บล๊อกและ NIC สองรีง ความสามารถระดับโดเมนเช่น การสำรวจโวลุ่ม, การเฝ้าการเมานต์, หน่วยความจำแบบแชร์, การแยกงาน, คอนโซล และสัญญาณ จะเชื่อมต่อผ่านโดเมนฮุคแบบปลั๊กอิน โดยไม่ต้องยัดอุปกรณ์ทั้งหมดเข้าอินเทอร์เฟซเดียวกัน

ไดรเวอร์พึ่งพาเฉพาะ `core` และ `alloc` เท่านั้น สามารถคอมไพล์ได้ทันทีบน `target_os = "none"` การ submit ยังคงควบคุมโดย event loop thread: runtime ดึง descriptor ออกจาก submit queue แล้วสั่ง hardware เมื่ออุปกรณ์เสร็จ จะเติม `BareDoneItem` กลับลง completion ring ของ hook hook ทำเฉพาะงานฝั่ง interrupt ที่ไม่มีการ allocate และไม่ถือ blocking lock Domain hook ทำงานแบบ synchronous บน owner core อาจถือบอร์ดเลเวล lock เป็นระยะสั้น แต่ห้าม block หรือ sleep

## ลักษณะสำคัญ

- Submit ring สองวงและ completion ring สองวง: คำขอบล็อกและเครือข่ายเข้าคิวแยกกัน โค้ดระดับบอร์ดดึง descriptor ตาม queue ฝั่ง interrupt เติมการสำเร็จตาม slot key
- Slot table เติบโตตามความต้องการ: เมื่อเริ่มทำงาน ไดรเวอร์ไม่จอง slot ล่วงหน้า ความจุขยายเป็นหน้า (page) ตามการเขียนครั้งแรกจนถึงเพดาน `sq_cap` ที่อยู่ของ slot คงที่ตลอดวงจรชีวิตของ descriptor
- Generation token กันการ reuse: เมื่อ slot ถูกปล่อย จะเพิ่ม generation เลข เมื่อ task ถูกยกเลิก การสำเร็จที่ล่าช้าเนื่องจาก generation ไม่ตรงกันจะถูกนับเป็น stale completion จะไม่ไปชนกับ slot ที่ถูก reuse
- การปลุกแบบไม่สูญเสีย: รหัสปลุกและตัวนับคอมพลีชันถูกอัดลงใน `AtomicU64` ตัวเดียว ใช้ CAS ครั้งเดียวเพื่อรับแจ้งและดันเจนเนอเรชัน; ก่อนเข้านอนจะตรวจสอบในคริติคัลโซนเดียวกัน, การรอนานใช้ `wfi` ร่วมกับ IPI
- Feature แยกอิสระ: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` แยกจากกันทั้งหมด ปิดเป็นค่าเริ่มต้น สามารถคอมไบล์เป็นชุดผสมใดก็ได้ลง `aarch64-unknown-none` และ `x86_64-unknown-none`
- ฮุคโดเมนแบบถอดเปลี่ยนได้: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` ติดตั้งผ่าน `BareDriver::set_*_hook` เมื่อไม่มีการติดตั้งฮุค ความสามารถที่เกี่ยวข้องจะคืนค่า `Unsupported` และ `cap()` จะปิดความสามารถนั้นตามไปด้วย.
- ตรวจสอบ ownership ของ handle: Handle ของ mount watch และ signal watch ระบุ owner อยู่ ถ้าส่งไปใช้กับไดรเวอร์อื่นจะคืน `InvalidInput` ป้องกันการไปยุ่งกับ slot ที่ไม่เกี่ยวข้อง
- ไม่พึ่งพาไลบรารีมาตรฐาน: ข้อผิดพลาดภายในไดรเวอร์ใช้การเขียน `Display` ด้วยมือแล้วแปลงเป็น `hio_trait::IoError` โดยรักษาโค้ดสถานะดั้งเดิมของอุปกรณ์ไว้; ฮุคโดเมนคืนค่า `IoResult` โดยตรง และอินเทอร์เฟซสาธารณะไม่เปิดเผย enum ข้อผิดพลาดภายใน

## การควบคุมฟีเจอร์

| ชื่อฟีเจอร์   | เปิดตามด้วย     | ความสามารถที่เพิ่ม                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| ค่าเริ่มต้นว่าง   | ไม่มี           | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`、`BareFile`、`FsBulkDirDriver` และ `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm`    | ไม่มี           | `ShmDriver`、`BareShmRegion`、`BareShmHook` และค่าคงที่การจัดแนว                    |
| `proc`   | ไม่มี           | `ProcSpawnDriver`、`BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`、`BareRawGuard`、`BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`、`BareSignal`、`BareSignalHook`                            |

`hio_slab` ถูกนำเข้าเฉพาะในสไลซ์ที่ต้องการตารางสล็อตที่เรียกคืนได้; `shm` และ `proc` อาศัยฮุกเฉพาะโดเมนทั้งหมด และไม่ดึง dependency นี้เข้ามา。

## โครงสร้างไฟล์

| ไฟล์                     | เนื้อหา                                                             |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | module export และ interface สาธารณะ                               |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` และ `BareNullHook` ที่ portable        |
| `src/driver/`            | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`、คิวดีสคริปเตอร์และตารางสล็อตที่ขยายตามความต้องการ。 |
| `src/future.rs`          | Task ออปเรชันที่รอการสำเร็จ: state, ผลแบบความยาวคงที่, read buffer และ write buffer |
| `src/error.rs`           | การจัดหมวด internal error และการ decode completion status          |
| `src/event_queue.rs`     | Event queue ที่ mount, directory และ console ใช้ร่วมกัน              |
| `src/op.rs`              | Opcode ของ descriptor, option bits และ completion flag bits         |
| `src/fs.rs`              | implementation ของ `FsDriver` และ `BareFile`                        |
| `src/fs_bulk.rs`         | implementation ของ `FsBulkDirDriver`: bulk directory และ volume info |
| `src/net.rs`             | implementation ของ `NetDriver`, `BareSock`, `BareUnboundSock` และ `BareBufPool` |
| `src/watch.rs`           | implementation ของ `WatchDriver`, `BareDirWatch` และ directory event queue |
| `src/mount.rs`           | implementation ของ `MountWatchDriver`, `BareMountWatch` และ hot-plug event queue |
| `src/shm.rs`             | implementation ของ `ShmDriver` และ `BareShmRegion`                  |
| `src/proc.rs`            | implementation ของ `ProcSpawnDriver` และการ query exit status       |
| `src/tty.rs`             | implementation ของ `TtyDriver`, `BareRawGuard` และ console event queue |
| `src/signal.rs`          | implementation ของ `SignalDriver`, `BareSignal` และ signal bitmap delivery |
| `tests/bare_sim.rs`      | Simulation แบบ deterministic: completion injection, inter-core interrupt, timeout และ cancellation |
| `tests/bare_ext_sim.rs`  | Simulation ของ domain hook: volume enumeration, mount, shared page, task, console และ signal |

## การใช้งานและ interface

โค้ดระดับบอร์ด implement hook ก่อน แล้วจึงส่ง driver ไปให้ event loop thread:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// โครงของบอร์ด hook: แต่ละ method อ่านหรือสั่ง hardware ที่สอดคล้อง
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // อ่าน timer ระดับบอร์ด
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // ตรวจสอบ wake-up token ใหม่ แล้ว wfi หรือ hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // กระตุ้น inter-core interrupt
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ย้าย blk completion ที่ค้างไป out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ย้าย network completion ที่ค้างไป out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Event loop thread ระบาย descriptor ที่ staged ก่อน แล้วใช้สั่ง device จากนั้นรอ completion หรือ cross-core wake
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // ใช้ item_li[..n] สั่ง blk device
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` รับ `Arc<dyn BarePlatHook>` โค้ดระดับบอร์ดสามารถเก็บ handle ของ hook เดียวกันไว้สำหรับ interrupt injection ขณะ event loop thread ยังถือ `Rc<BareDriver>` อยู่

### ไดรเวอร์

- `new` / `new_on`: สร้าง driver และ wake handle ตาม `DriverCfg` จำนวน logical processor ค่าเริ่มต้นเป็นศูนย์
- `with_shared_hook`: สร้าง driver ด้วย shared hook เพื่อให้ง่ายต่อการเก็บ entry point ของ interrupt ฝั่งบอร์ด
- `now_ns`: อ่านนาฬิกา monotonous ระดับบอร์ด ตอบโจทย์ `Clock` พร้อมกัน
- `flush_submit`: ย้าย descriptor ที่ staged ไป submit queue ที่พร้อมรับ; เมื่อ `submit_all` เป็น false จะย้ายไม่เกิน 32 รายการต่อครั้ง
- `drain_blk_submit_li` / `drain_net_submit_li`: ดึง descriptor ออกตามประเภทอุปกรณ์ คืนจำนวนรายการที่เขียน
- `submit_wait`: ส่งงานก่อน แล้วจึงล้างรีงคอมพลีชันสองรีง; เมื่อไม่มีการคอมพลีชันจะเข้าสู่ `wfi` ตามค่า timeout, หากถูกปลุกด้วย IPI จะคืนค่าเป็นศูนย์
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: จำนวนสล็อตที่อยู่ระหว่างดำเนินการ、การเสร็จสิ้นที่ล้าสมัย、ออร์แฟนที่ถูกปล่อยโดยการเสร็จสิ้นหลังการยกเลิก、ดีสคริปเตอร์ที่พักไว้ และดีสคริปเตอร์ที่รอการดึง。
- `local_wake`: คืน `BareWake` ที่ชี้มาที่ event loop นี้
- `BareQueue` แยกคิวการส่งสำหรับอุปกรณ์บล็อกและเครือข่าย; `slot_leak_cnt` รายงานสล็อตที่ยังไม่ถูกคืนเมื่อ driver ถูกทำลาย เพื่อให้การทดสอบระดับบอร์ดตรวจสอบการรั่วไหล。

### แพลตฟอร์มและโทโพโลยี

- `BarePlatform<H>` implement `Platform`: `probe_topo` คืน single-core `BareTopo`, `new_driver` สร้าง hook ด้วย `H::default()`; บอร์ดที่ต้องการ runtime parameter ใช้ `BareDriver::new_on` โดยตรง
- `BareTopo::new` (และ `Default`) สร้างโทโพโลยีสมรรถนะแบบเอกพันธ์แกนเดียว, `with_cpu_li` รับตารางโปรเซสเซอร์ที่มากับบอร์ด; `pin_current` บันทึกแกนปัจจุบัน, `pin_verify` ตรวจสอบบันทึก。
- `BareWake` implement `RemoteWake`: `wake` จะเพิ่มค่ารหัสปลุกและกระตุ้น IPI; `wake_from_core` เมื่อคอร์ต้นทางคือคอร์เจ้าของจะตั้งแฟล็ก pending เท่านั้น ไม่กระตุ้น IPI

### ระบบไฟล์

เมื่อเปิด feature `fs` จะ implement `FsDriver` ประเภท handle คือ `BareFile` และ `Cap::direct_io` เป็นจริง

- open, read, write, sync, truncate, preallocate, access hint และ close ทั้งหมดใช้ blk submit queue buffer และ path task ถือไว้จนกว่าจะเสร็จ
- `file_stat` และ `fs_stat` คัดลอก `FileStat` ที่อุปกรณ์เขียนกลับออกจาก slot result buffer; result buffer คงที่ 128 bytes
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` และ `fs_sync_dir` เติมกลับเพียง status
- `fs_read_dir` คืน `Unsupported`: directory record มีชื่อไฟล์ความยาวแปรผัน descriptor ABI ความยาวคงที่แสดงไม่ได้ บอร์ดต้องกำหนด record format ของตนเอง

### เครือข่าย

เมื่อเปิด feature `net` จะ implement `NetDriver`

- `sock_open` จัดสรร socket number แล้วส่ง control descriptor เข้า network submit queue option bits ดูที่ module `op`; `sock_adopt` แปลง handle ที่ยังไม่ได้ bind เป็น `BareSock` ที่ event loop ถืออยู่
- `buf_pool_new` คืน `BareBufPool` บันทึกจำนวน chunk และจำนวน bytes ต่อ chunk; เมื่อจำนวน chunk หรือ bytes ต่อ chunk เป็นศูนย์จะปฏิเสธ `ManagedBuf` คือ `Vec<u8>`
- `sock_close` ใช้ network completion ring เมื่อเสร็จคืน handle กลับ

### การติดตาม

เมื่อเปิด feature `watch` จะ implement `WatchDriver`

- `dir_watch_open` บันทึก path และ filter bits ปฏิเสธ filter ว่าง; เมื่อ event loop thread ได้รับ directory change บอร์ดเรียก `inject_dir_event` driver latch เหตุการณ์และ wake task ที่เกี่ยวข้อง
- เมื่อ watch handle ถูก drop จะล้างเหตุการณ์และ waiter ของตัวเอง แม้ไม่ได้เรียก `dir_watch_close` แสดงออกก็ไม่งอกค้าง
- `dir_watch_next` ดึงเหตุการณ์ทั้งหมดของ listener นี้ทิ้งในครั้งเดียว; listener เดียวกันสามารถมี task หลายตัวรอพร้อมกันได้ แต่ละการรอตسجيلแยกส่วน การยกเลิกจะลบลำดับของตัวเองเท่านั้นและไม่เหลือเหตุการณ์ค้าง
- `dir_watch_close` เป็น idempotent เหตุการณ์หลังปิดถูกทิ้ง การรอต่อจากนั้นคืน `Closed`
- `proc_wait_exit` และ `raw_fd_wait` ใช้รีงคอมพลีชันทางเครือข่าย ดีโค้ดสถานะการออกและแฟล็ก ready ตามลำดับ; แฮนเดิลเฝ้าดิสคริปเตอร์ดิบคือ `BareRawHandle` เมื่อ child process ออก บอร์ดจะส่งคอมพลีชัน `PROC_WAIT` ไปยังรีงเครือข่าย ไม่มีสาขา query แบบซิงโครนัส

### Domain Hook

hook เฉพาะโดเมนทั้งหมดถูกเก็บไว้ใน driver ในรูป `&'static dyn` และติดตั้งด้วย `set_*_hook` hook ที่ยังไม่ถูกติดตั้งทำให้การเรียกที่เกี่ยวข้องคืนค่า `Unsupported` โดย `IoDriver::cap()` จะล้างบิตที่เกี่ยวข้อง; ค่าคงที่ `CAP` ยังสะท้อนฟีเจอร์ตอนคอมไพล์ `BareNullHook` เป็น implementation ว่างทั้งหมดของ hook แพลตฟอร์ม สำหรับการทดสอบและการบูตระดับบอร์ดที่ยังไม่ต่อฮาร์ดแวร์。

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` และ `volume_info` รองรับ `FsBulkDirDriver`; `mount_list` ให้ snapshot เริ่มต้นสำหรับการติดตาม mount; directory record ถูกผลิตจาก read-only volume layer ระดับบอร์ดโดยตรง ไม่ผ่าน block descriptor
- `MountWatchDriver` (`watch`): `mount_watch_open` เมื่อเปิดครั้งแรกจะใช้ hook ทำ seed ให้ snapshot; แพลตฟอร์มใช้ `inject_mount_event` รายงานการ hot-plug ไดรเวอร์จะอัปเดต snapshot และปลุก task ที่กำลังรอทั้งหมด listener เดียวกันรองรับการรอแบบ concurrent หลายตัว เมื่อ listener เดียวมีเหตุการณ์ค้างเกิน 8 รายการ จะถูกรวมเป็น `Overflow` 1 รายการ ผู้เรียกควรอ่าน `mount_list` ใหม่; handle มีตัวระบุเจ้าของติดมา ถ้าส่งให้ไดรเวอร์อื่นจะคืนค่า `InvalidInput`
- `BareShmHook` (`shm`): `shm_alloc` คืนฐานที่แมปโดยตรงและ handle ทางกายภาพจากพูลหน้าทางกายภาพที่สงวนไว้; driver ตรวจสอบการจัดแนวและความยาว, `BareShmRegion` คืนโควตาผ่าน `shm_free` เมื่อถูกทำลาย ค่าเริ่มต้นการจัดแนว 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` รองรับถึง 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` รับช่วงพื้นที่ที่ถูกโอนมาแล้วผ่าน `shm_adopt` โดยค่าเริ่มต้นคืน `Unsupported`。
- `BareProcHook` (`proc`): `spawn` คืนค่า pid และแฮนเดิลไพป์ของสตรีมมาตรฐาน, `signal` ส่ง `ProcSignal`; เมื่อ child process ออก บอร์ดจะส่งคอมพลีชัน `PROC_WAIT` ไปยังรีงเครือข่าย โดย `proc_wait_exit` จะดีโค้ด `ProcExitStatus`
- `BareConsoleHook` (`tty`): `info` คืนค่า `TtyInfo`, `set_raw` คืนค่าสถานะ raw ก่อนสลับ; `BareRawGuard` เมื่อ destructor ทำงานจะกู้คืนสถานะดังกล่าวอย่างแม่นยำ ใช้งานแบบ nested ได้อย่างปลอดภัย แพลตฟอร์มใช้ `inject_tty_event` รายงานการกดคีย์ คีย์ abort หรือการเปลี่ยนแปลงขนาดหน้าต่าง, `tty_next_event` ปลุก task ที่กำลังรอทั้งหมด, คอนโซลเดียวกันรองรับการรอแบบ concurrent หลายตัว; ค่าสูงสุดของเหตุการณ์ต่อครั้งคือ `BARE_TTY_EVENT_MAX`, ชนิดเหตุการณ์คือ `BareTtyEvent` / `BareTtyEventKind`
- `BareSignalHook` (`signal`): ISR ตั้งบิตในอะตอมมิกบิตマップเท่านั้น, `take_pending` จะล้างค่าบนคอร์ลูป; ไดรเวอร์จะ latch แต่ละสัญญาณไว้กับ listener ที่ร้องขอแล้วปลุก task, สัญญาณซ้ำจะถูก merge. `inject_signal` ให้เธรดลูปส่งตรง โดยไม่ต้องผ่าน ISR แฮนเดิล listener จะตรวจสอบความเป็นเจ้าของเช่นกัน แฮนเดิลจากภายนอกคืนค่า `InvalidInput`

## Descriptor ABI

`BareSubmitItem` เป็น descriptor 12 field แบบ `#[repr(C)]` (รวม explicit pad field `_pad`) `slot_key` เป็นศูนย์หมายถึงทำ control-only ไม่ reclaim completion; module `op` ให้ opcode เสถียร:

- file op 1 ถึง 16, network op 32 และ 33, watch op 48 และ 49
- `flag` รองรับ open options, sync level, access hint หรือ readiness direction; `handle` คือ handle ของไฟล์, socket, watch หรือ proc; `off` กับ `arg0`, `arg1` รองรับ offset และ scalar เพิ่ม; `addr` กับ `len` ระบุ input, `out_addr` กับ `out_len` ระบุ output ความยาวคงที่

`BareDoneItem` เป็น record 16 bytes แบบ `#[repr(C)]`: `slot_key` ชี้กลับ slot, `res` คือจำนวน bytes, handle หรือ status ติดลบ, `flag` คือ readiness หรือ exit flag; status ติดลบ map ไป `IoError` รักษาค่า code ดิบไว้
