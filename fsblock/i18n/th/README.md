# hio_fsblock

เอนจินไฟล์แบบบล็อกกิ้งที่แบ็กเอนด์ readiness ของ hio ใช้ร่วมกัน รองรับทั้ง Linux `epoll` และ macOS `kqueue`: พูลดิสก์แบบ lazy-start ที่ใช้เธรดทำงานเพียงเธรดเดียว แฮนเดิลไฟล์ที่ปลอดภัยต่อการยกเลิกข้ามเธรด และการ implement ร่วมของ `FsDriver` และ `FsExtDriver`

ลูป readiness ไม่สามารถขับเคลื่อนไฟล์ธรรมดาได้โดยตรง จึงส่งคำเรียกทั้งหมดที่อาจบล็อกไปยังเธรดทำงานของพูลดิสก์ เมื่อรวมเอนจินไว้ที่เดียวแล้ว ทั้งสองแบ็กเอนด์เหลือเพียงลูปอีเวนต์และตาราง readiness ไม่ต้องมีโค้ดระบบไฟล์แยกของแต่ละฝ่ายอีกต่อไป

## จุดเด่นหลัก

- การเริ่มกลุ่มดิสก์แบบขี้เกียจ: `FsPool` จะสร้างเธรดทำงานเพียงตัวเดียวเมื่อมีการปฏิบัติการไฟล์ครั้งแรกเท่านั้น วงจรเครือข่ายล้วน ๆ ไม่ใช้เธรดดิสก์และหน่วยความจำแบบวงแหวน
- Hook ล้างข้อมูล: `FsPool` ดำเนินการ `hio_trait::AuxDrain` (นำออกใหม่โดย `hio_posix::aux`) ลูปพร้อมใช้งานจะล้างรายการที่เสร็จแล้วก่อนเข้าโหมดรอ
- ริงสล็อตแบบ cache line เดียว: core และเธรดทำงานส่งมอบงานผ่านริง SPSC 128 B align สองเส้น `FsOp`, `SubJob` และ `DoneJob` ถูกจำกัดให้อยู่ใน cache line เดียว
- แฮนเดิลที่ปลอดภัยต่อการยกเลิก: `BlockFile` แชร์ดีสคริปเตอร์ผ่าน `Rc<OwnedFd>` เมื่อถูก drop ในอนาคต โอเปอเรชันที่ค้างอยู่ยังคง pin ดีสคริปเตอร์ไว้ เจ้าของคนสุดท้ายเท่านั้นจึงจะ close จริง
- บัฟเฟอร์อยู่บน core เดิม: บัฟเฟอร์ที่ถูกแยกชิ้นจะถูกรีสโตรกและปล่อยโดย guard ของ [hio_slab](https://docs.rs/hio_slab) เมื่อเสร็จสิ้นหรือถูกยกเลิก; payload ที่ถูกทิ้งจะถูกจอดไว้ข้างสล็อต และถูก destruct บน core ที่สร้างมันเสมอ
- contract ไฟล์รวม: `FsBlockHost` เป็น abstraction ของลูปแบ็กเอนด์และพูลดิสก์ โมดูล `op` implement แบบ generic สำหรับ open/read/write/sync/alloc/advise/stat โอเปอเรชันไดเรกทอรี scatter/gather I/O byte-range lock และโอเปอเรชัน symbolic link
- เซแมนติกของ append write: scatter write บนแฮนเดิล append ใช้ `writev` ป้องกันไม่ให้ `O_APPEND` ถูก drop บน XNU ผ่าน `pwritev` และพารามิเตอร์ offset จะไม่ทับเนื้อหาที่มีอยู่แล้ว
- ความแตกต่างระหว่างแพลตฟอร์มถูกเก็บรวมไว้: ความแตกต่างระหว่าง Linux กับ Darwin เช่น `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` ถูกเก็บไว้ใน branch `cfg` ของ `hio_posix` แพ็กเกจนี้รับผิดชอบเพียงการ schedule และ lifecycle ของแฮนเดิล

## Feature Gates

| ชื่อ feature | เปิดพร้อมกัน | ความสามารถใหม่ |
| ---------- | -------- | -------------------------------------------------------------- |
| feature หลักว่าง | ไม่มี       | `FsPool`、`FsOp`、`FsFuture`、`FsOutcome`、`BlockFile`、`FsBlockHost`、`run_fd_blocking`、`detached_worker_cnt` |

ทาร์เกตที่ไม่ใช่ Unix ไม่ compile โมดูลใด ๆ ทั้งสิ้น crate ยังคง build ได้ปกติ ช่วยให้ตรวจสอบ slice ทั่วทั้ง workspace ได้สะดวก

## โครงสร้างไฟล์

- `src/lib.rs`: การจัดโมดูลและ feature gate ตามแพลตฟอร์ม
- `src/pool.rs`: พูลดิสก์แบบ lazy-start ริง SPSC สองเส้น submit cancel reclaim และเธรดทำงาน
- `src/file.rs`: แฮนเดิล `BlockFile` ที่แชร์ดีสคริปเตอร์ข้ามการยกเลิก
- `src/op/`: `FsBlockHost`, operation แบบ generic ของ `FsDriver`/`FsExtDriver` ใน `file.rs` / `dir.rs` และ `impl_fsblock_file!`, `fs_driver_impl!` กับ `fs_ext_driver_impl!` ใน `macros.rs`。

## การใช้งานและอินเทอร์เฟซ

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// แฮนเดิล wake ขนาดเล็ก: หลังพูลดิสก์ทำโอเปอเรชันเสร็จ ใช้เรียก event loop ที่เกี่ยวข้องให้ตื่น
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // เมื่อ construct แล้วจะเริ่มเธรดทำงานทันที; โอเปอเรชันไฟล์ทั้งหมดจะถูก submit เข้า ริง SPSC สองเส้น
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### พูลดิสก์

`FsPool::start` จะเริ่มเธรดทำงานเพียงตัวเดียว; `submit` และ `submit_batch` คืนค่า `FsFuture` การทิ้ง future เท่ากับยกเลิกคำสั่ง `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` และ `worker_qos` เผยสถานะการรัน ส่วน `reclaim_idle` จะดึงสล็อตว่างกลับมาใช้

### แฮนเดิลไฟล์

`BlockFile::from_owned_fd` ห่อดีสคริปเตอร์ `cloned_fd` ให้โอเปอเรชันที่ค้างแต่ละตัวถือ `Rc<OwnedFd>` หนึ่งตัว `detach_fd` ถอดดีสคริปเตอร์ก่อน close; `belongs_to` ตรวจสอบว่าแฮนเดิลนั้นเป็นของ driver ปัจจุบันหรือไม่

### โอเปอเรชันไดรเวอร์

`FsBlockHost` แยก abstraction ของ backend loop และ disk pool; ฟังก์ชัน generic อย่าง `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` ใน `hio_fsblock::op` จะส่งคำขอเข้า pool และส่งกลับ implementation ของ `FsDriver`/`FsExtDriver` ที่ครบถ้วน `run_fd_blocking` ปล่อยให้ closure เข้า worker thread ขณะถือ `Rc<OwnedFd>` อยู่ `file_target` จะตรวจสอบความเป็นเจ้าของ handle ก่อนจึงดึง descriptor

การปฏิบัติการที่คืนค่า `()` หรือ `bool` จะใช้ `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` เป็นเวอร์ชันดีสคริปเตอร์): ผลลัพธ์ถูกส่งกลับพร้อมรายการที่เสร็จสิ้น ไม่ต้องจัดสรรสล็อตผลลัพธ์แยกต่างหากอีกต่อไป

การอ่านเขียนแบบกระจายจะแยกบัฟเฟอร์โดยตรงเข้าสู่ตารางเซกเมนต์แบบพูล ซึ่งโครงสร้างตารางเซกเมนต์ตรงกับ `iovec` ของเคอร์เนล สำหรับเวกเตอร์ที่มีปริมาณเกินขนาดเนื้อหาในแถวก็จะไม่สร้างตารางสไลด์ตัวกลางอีกต่อไป
