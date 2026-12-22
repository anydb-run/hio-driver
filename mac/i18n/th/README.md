# hio_mac

เบ็กเอนด์ macOS ของ hio runtime พัฒนาโดยตรงบนอินเทอร์เฟซ `kevent64` ของ `kqueue` ให้บริการจัดการโทโพโลยีและ QoS การปลุกข้ามเธรด แคชสถานะพร้อมของซ็อกเก็ต TCP UDP ซ็อกเก็ตดอมเมน Unix และพูลไฟล์ที่เริ่มตามความต้องการ สำหรับลูปประมวลผลคอร์เดียว

macOS ไม่มี `eventfd` และไม่รองรับการส่งคำสั่งแบบ asynchronus ไปยังซ็อกเก็ต `hio_mac` ใช้ดีสคริปเตอร์ `kqueue` เดียวเป็นพาหะของลูป การ submit harvest และ wake-up รวมลงสู่เส้นทางเดียว; ไฟล์ปกติขับเคลื่อนด้วย `kqueue` ไม่ได้ จึงมอบให้เธรดพูลไฟล์ที่เริ่มตามความต้องการ

## จุดเด่นหลัก

- Single-descriptor event loop: submit, reclaim และ wake ใช้ `kqueue` เดียวร่วมกัน; การเปลี่ยนแปลงส่งเข้า kernel เป็น batch 128 รายการ พร้อมอ่าน `EV_ERROR` acknowledgment, event batch limit ก็ 128
- ความพร้อมแบบ edge-trigger: เมื่อรับดูแลเป็นครั้งแรก เก็บ `EVFILT_READ` และ `EVFILT_WRITE` (`EV_CLEAR`) ไว้ชั่วคราว แล้วส่งเข้าระบบพร้อมกันในรอบ `submit_wait` ถัดไป; สภาวะคงที่การส่ง-รับไม่ส่งการเปลี่ยนแปลงอีก; ตัวหุ้ม handle ใช้ `hio_reactor::Sock` จากเอนจินร่วมกัน เชื่อมตรงเข้า `Rc<SockReady>` แคชคอร์เดียว แพลตฟอร์มร้อนปราศจากล็อก; หลัง submit สำเร็จ เขียน `set_registered(true)` โดยตรงตาม prefix ที่ใช้ไปแล้ว ไม่ต้องถอดรหัส `udata` หรือค้นตาราง ค่าใช้จ่ายเครื่องหมายตัวกรองแบบคู่ไม่ขึ้นกับความยาวการเปลี่ยนแปลง; prefix ที่ใช้แล้วเลื่อนด้วย cursor ของ `change_head` ไม่ต้องย้ายส่วนท้าย; เมื่อ prefix ตัดกลางคู่ คู่นั้นคง pending และหักเฉพาะจำนวนที่ใช้แล้ว; การปล่อยซ็อกเก็ตเพียงทำ tombstone ให้การเปลี่ยนแปลงของมันและลบรายการ pending ที่สอดคล้อง ส่วนท้ายบีบอัดครั้งเดียวในรอบ submit ถัดไป ไม่ต้องจัดเรียงดัชนีอื่นใหม่สำหรับซ็อกเก็ตแต่ละตัว
- การปล่อยแบบแบ่งส่วนหน่วงเวลา: เมื่อลูปที่ borrow ดีสคริปเตอร์อยู่ถูกปิด รายการปล่อยเข้าคิวแยกตามลูปเจ้าของ; แต่ละรอบรับเฉพาะกลุ่มของลูปตนเอง รายการ pending ของลูปอื่นไม่เข้าร่วมการสแกน กลุ่มของลูปที่หายไปแล้วจะปล่อยรวมโดยเธรดนี้ก่อน kernel เสร็จ
- หน้าฐานและการปรับตัวแนว: บัฟเฟอร์แบทช์ของ `getattrlistbulk` ปัดขึ้นตาม `hio_buf::page_byte()`; ช่วง `F_PREALLOCATE` ปัดออกตาม `hio_buf::io_align()` (หน้าฐานไม่ต่ำกว่า 4 KiB) ไม่ถือว่า 4 KiB เป็นขนาดหน้าของ Apple Silicon อีกต่อไป
- Cross-thread wake: `MacWake` ถือ shared awake flag และ `EVFILT_USER` ที่ register อยู่; เมื่อ target loop กำลัง run จะเปลี่ยนเฉพาะ flag, ค่อยส่ง `NOTE_TRIGGER` เข้า kernel เฉพาะเมื่อ target asleep หรือกำลังจะ asleep
- การจัด QoS: `MacTopo` วิเคราะห์คอร์ประสิทธิภาพและคอร์ประหยัดจาก `hw.perflevel*` ตั้ง QoS class ของ `pthread` ตอนจัดวาง และเพิ่ม Mach cache affinity hint; ลูปเหตุการณ์ใช้ `QOS_CLASS_USER_INTERACTIVE` เธรด worker แบบ blocking ใช้ `background_worker_init` เพื่อรับ `QOS_CLASS_UTILITY` เมื่อ kernel ปฏิเสธจะคง class ที่รับมามีอยู่; class ของ worker ในพูลดิสก์ให้ `hio_fsblock` ตรวจเอง
- พูลดิสก์แบบไม่บังคับ: `hio_fsblock::FsPool` เริ่มทำงานเมื่อมีการใช้งานไฟล์ครั้งแรก เธรด worker อยู่บนคอร์ประสิทธิภาพด้วย `QOS_CLASS_USER_INITIATED` หลีกเลี่ยง latency จากการปลุกข้าม cluster ของ burst แบบ sync; คอร์และเธรด worker สื่อสารผ่าน ring SPSC สองเส้น ฐาน alignment 128 ไบต์ slot ใน ring จำกัดที่ cache line เดียว (`FsOp` ≤ 48 ไบต์, `SubJob` และ `DoneJob` ≤ 64 ไบต์) กล่อง `OpenPath` และ `IovSet` ที่ว่างคืนพูลเพื่อใช้ซ้ำ
- การทำลายแบบซิงโครนัส: `Drop` ของ `MacFile` และ `MacSock` ปลดปล่อยดีสคริปเตอร์และการลงทะเบียนความพร้อมในเธรดที่เรียกผ่าน `file_drop` / `sock_drop` โดยค่าเริ่มต้น ไม่จัดสรรงาน และไม่พึ่งพาการทำงานของวงจร
- สไลซ์ฟีเจอร์ออยอร์โธกอนัล: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` แต่ละตัวถูกกักกันแยกส่วน ดึงไพรม์ริทีฟที่ตรงกันเข้าใช้ตามต้องการ

## Feature gates

- ฟีเจอร์ว่างเริ่มต้น: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (เปิดใช้งาน `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab` ควบด้วย): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, ตารางพร้อมใช้ร่วมกันของ `hio_reactor`
- `tcp` (เปิดใช้งาน `net`, `hio_posix/tcp`, `hio_reactor/tcp` ควบด้วย): การ implement ของ `TcpDriver`, สร้างการเชื่อมต่อด้วย `connectx`, ส่ง-รับแบบเวกเตอร์, รับแพ็กเก็ตแบบจัดการตามคำใบ้จาก `kevent64_s::data`
- `idle` (เปิดใช้งาน `tcp`, `hio_posix/idle`, `hio_slab/idle` ควบด้วย): `IdlePoll` โพลเลอร์ `kqueue` ส่วนตัวแบบครั้งเดียว สำหรับฟังแบบแบทช์ในสถานะว่าง
- `udp` (เปิดใช้งาน `net`, `hio_posix/udp`, `hio_reactor/udp` ควบด้วย): การ implement ของ `UdpDriver`, ส่ง-รับแบบแบทช์, ส่ง-รับ ECN, ตรวจสอบปลายทางสำหรับซ็อกเก็ตแบบเชื่อมต่อ
- `uds` (เปิดใช้งาน `net`, `hio_posix/uds`, `hio_reactor/uds` ควบด้วย): `UdsDriver`, `UdsHandlePassDriver` (ส่งแฮนเดิลหลายตัวแบบอะตอมมิกผ่าน `SCM_RIGHTS`)
- `fs` (เปิดใช้งาน `hio_fsblock`, `hio_posix/fs` ควบด้วย): `MacFile`, `FsOp`/`FsPool` ของ `hio_fsblock`, ไฟล์แอสินโครนัสครบชุดพร้อม `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (เปิดใช้งาน `hio_posix/fs`, `hio_fsblock` และ `hio_slab` ควบด้วย): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/ท่อ) และ `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); การสแกนไดเรกทอรีและตารางเมาท์ทั้งหมดทำงานบนดิสก์พูล
- `shm` (เปิดใช้งาน `hio_posix/shm` ควบด้วย): `ShmDriver` และ `MacShm` (`shm_open` + `mmap`)
- `proc` (เปิดใช้งานร่วม `hio_posix/proc`): `ProcSpawnDriver` (สืบทอดลิสต์ขาว `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (เปิดใช้งานร่วม `hio_posix/tty`): `TtyDriver` และ `MacRawGuard`
- `signal` (เปิดใช้งานร่วม `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` และ `MacSignal` (`EVFILT_SIGNAL`)

เมื่อเปิดใช้ `fs` และ `tcp` พร้อมกัน `MacDriver` จะ implement `SendFileHost` และ `SendFileDriver` เพิ่มเติม โดยส่งช่วงไฟล์เข้าซ็อกเก็ตผ่าน `sendfile` ของ Darwin

## โครงสร้างไฟล์

- `src/lib.rs`: module organization, feature gates และ public export ของ crate root
- `src/tune.rs`: การคำนวณแบบ platform-independent ล้วน: การ mapping QoS class การปัด timeout เป็น tick การปัดช่วง `io_align` และการ fallback ของการตรวจวัด ทดสอบ unit test บน host ที่ไม่ใช่ Darwin ได้
- `src/topo.rs`: `MacTopo` วิเคราะห์โทโพโลยีและจัด QoS ตรวจหน้าพื้นฐานและโหมดประหยัดไฟฟ้า `MacClock` `mono_now_ns`
- `src/wake.rs`: shared awake flag และ `EVFILT_USER` wake impl `MacWake`
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` และ event loop ของ `kevent64`, สถานะพร้อมใช้งานที่แชร์ `ReactorInner`; รายการชั่วคราวใช้เคอร์เซอร์ `change_head` และเครื่องหมาย tombstone เพื่อกำจัดความจำเป็นในการย้ายทีละซ็อกเก็ต, `compact_dead_change` บีบอัดครั้งเดียวใน commit ถัดไป, การปล่อยและความเปลี่ยนแปลงความสนใจในการเขียนเข้า `hio_slab::DeferQueue`, การลงทะเบียนระบายทิ้งใช้ร่วมกันกับ `hio_posix::aux`
- `src/watch.rs`: การ implement `WatchDriver` สำหรับเฝ้าฟัง directory, การหยุดของ process และเฝ้าฟัง file descriptor เปล่า; ตารางสล็อตใช้ร่วมกันกับ `hio_slab::GenSlab`, โทเคนเฝ้าฟังรักษาเครื่องหมาย watch ที่บิตสูง, การปิดแฮนเดิลเข้า `DeferQueue`
- `src/net.rs`: `UnboundSock` `MacSock` `MacBufPool` `MacManagedBuf` `ReactorHost` implementation และ forwarding ของ `NetDriver` / `NetStdDriver` ไปยังเอนจินร่วม
- `src/tcp.rs`: การส่งต่อของ `TcpDriver`, การเชื่อมต่อผ่าน `connectx`, การ implement `SendFileHost` (ส่ง `sendfile` ครั้งเดียว จำกัดที่ `u64::MAX`) และการส่งแบบ scatter ของ `StreamVecHost` ผ่าน `writev`
- `src/udp.rs`: forwarding ของ `UdpDriver` และการ batch ของ `UdpBatchHost` ด้วย `recvmsg_x`/`sendmsg_x` และการ fallback ทีละ packet
- `src/uds.rs`: การส่งต่อของ `UdsDriver`; ที่อยู่ Unix domain, การ bind และการเรียกคืนเส้นทางล้าสมัยให้บริการโดยเอนจินแชร์และ `hio_posix::uds`
- `src/fs.rs`: handle `MacFile` ไม่โปร่งใส การ bind `FsBlockHost` forwarding ของ `FsDriver` และ `SendFileDriver`; `file_alloc` ปัดช่วงตาม `io_align` ก่อนมอบให้พูลดิสก์ พูลดิสก์และการใช้งานไฟล์ทั่วไปมาจาก `hio_fsblock` ฟีเจอร์ไฟล์ POSIX มาจาก `hio_posix`
- `src/fs_bulk.rs`: การสแกนแบบ batch ของ `getattrlistbulk` และการอ่านข้อมูล volume ของ `FsBulkDirDriver`; buffer batch ปัดขึ้นตามหน้าพื้นฐาน
- `src/fs_ext.rs`: การอ่าน/เขียนแบบ scatter, ล็อกช่วง, ลิงก์และตราเวลาของ `FsExtDriver`
- `src/net_ext.rs`: การปรับแต่งซ็อกเก็ต, การดักดูแบบไม่บริโภคและ datagram แบบ scatter ของ `NetExtDriver`
- `src/uds_pass.rs`: การส่งต่อแฮนเดิลหลายตัวผ่าน `SCM_RIGHTS` และ `MAX_PASS_FD`
- `src/mount.rs`: สแนปชอตตารางเมาท์และการรวมผลต่างผ่าน `EVFILT_FS` + `getfsstat` (ใช้ร่วมกันกับ `hio_trait::diff_mount_li`, การเปลี่ยนแปลงพื้นที่คงเหลือและพื้นที่ทั้งหมดไม่นับเป็นการเมาท์ใหม่); สล็อตแฮนเดิลใช้ร่วมกันกับ `hio_slab::GenSlab`, ขนาดบล็อก พื้นที่ทั้งหมดและพื้นที่ว่างอ่านจาก `statfs` โดยตรง; ตัวกรองลงทะเบียนก่อนสแนปชอตแรก, สแนปชอตและ `pathconf` ทำงานบนพูลดิสก์
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` และ `tcp.rs` ครอบคลุมการวิเคราะห์เป้าหมายสำหรับการ commit แบบ stage, ตาราง readiness, การตรวจจับแพลตฟอร์ม, การตอบรับสัญญาณ, การปลดปล่อยแบบหน่วงเวลา และการปิดแฮนเดิล; การทดสอบแบบรวม เช่น `tests/net_ready.rs` อยู่ในไดเรกทอรีราก `tests/`
- `examples/wake_cancel.rs`: cross-thread wake, auxiliary drain, staged submit และ idle reclaim demo

## การใช้งานและ interface

ตัวอย่างที่รันได้สมบูรณ์ด้านล่างตรงกับ [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Cross-thread wake-up, aux drain และ staging submit บน macOS event loop เดียว

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// ระยะเวลาที่อนุญาตให้ sender ทำงาน
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// ช่วงเวลาว่างระหว่าง wake-up สองครั้งของ sender
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// ค่า timeout สั้นสำหรับสิ้นสุด demo
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// จำนวน entry ที่ producer push ต่อ wake-up หนึ่งครั้ง
  const ITEM_CNT: usize = 3;

  /// แหล่ง aux ที่ลูป drain ก่อนและหลังแต่ละรอบ wait
  struct DrainHook {
    /// จำนวน entry ที่ producer push ไปแล้วแต่ลูปยังไม่ reclaim
    pending: Arc<AtomicUsize>,
    /// จำนวน entry ที่ hook นี้ reclaim ภายใน lifecycle ของลูป
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// รัน demo
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ไม่สามารถ fix thread id ได้ ตอนจัดวางจึงเปลี่ยนเป็นขอ QoS class ของคอร์ที่เลือก
    // และเพิ่ม Mach cache affinity hint ไว้ข้าง ๆ
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // ลูปถือเพียง weak reference แหล่งจัดการ lifecycle ของตัวเองเอง
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // เธรด OS ปกติไม่ถือลูป จึงเพียงเพิ่ม wake-up count
    // และ push งานเข้า aux drain
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // การปลุกที่เข้ามาก่อนที่ลูป reset เป็น idle จะทำให้รอบถัดไปเป็น
    // non-blocking scan ที่ไม่มี kernel event ดังนั้น sender จึงปลุกต่อเนื่อง
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // build พื้นฐานไม่ stage kernel change ใด ๆ ดังนั้น flush ไม่ส่งอะไรเข้าระบบ
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // bounded wait ที่ไม่มี completion ก็กลับเมื่อ timer หมด
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // idle reclaim ปล่อย buffer ที่เหลือจาก burst ที่ drain แล้ว
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Basic driver และ cross-thread wake

- `MacPlatform` implement `Platform` `probe_topo` คืน `MacTopo` `new_driver` สร้าง `Rc<MacDriver>` ที่ bind เธรดปัจจุบันกับ `MacWake` ที่ส่งข้ามเธรดได้ และพยายามตั้งเธรดปัจจุบันเป็น `QOS_CLASS_USER_INTERACTIVE`; `MacDriver::new` ใช้แทนกันได้; `new_with_tick` รับ wait tick โดยตรง
- `MacDriver` implement `IoDriver` ให้ `flush_submit` `submit_wait` `reclaim_idle` และ `local_wake`; `submit_wait(None)` รอจน complete wake-up หรือ signal `Some(d)` จำกัดเวลา wait; หลังติดตั้ง tick wait ที่ไม่ใช่ศูนย์จะปัดขึ้นเป็น tick นั้น wait ศูนย์หรือไม่มีการติดตั้ง tick คงเวลาเดิม timeout ที่เกิน `i32::MAX` วินาทีจะถูกตัด
- `MacDriver` มี `cfg` `timer_tick_ns` `kq_fd` `wake_event_cnt` `pending_change_cnt` และ `register_aux_drain` เพิ่มเติม; เปิด `net` แล้วมี `ready_live_cnt` `ready_seg_cnt`; เปิด `fs` แล้วมี `fs_pool_started` และ `fs_pool`
- `AuxDrain::drain` return จำนวนรายการที่ process รอบนี้; `submit_wait` drain registered source ก่อน asleep กับหลัง return แต่ละครั้ง, รายการที่ core thread push จึงไม่ต้องรอตIMER, รายการจาก thread อื่นถึงพร้อม wake
- `MacWake` implement `RemoteWake`, `wake` เรียกได้จาก thread ใดก็ได้; หลัง handle ปิด, invocation เป็น no-op; เมื่อ target loop กำลัง run จะ set shared flag เฉพาะ, trigger `EVFILT_USER` เฉพาะเมื่อ target idle

### Topology probing และ clock

- `MacTopo` implement `Topology` โดยอ่าน `hw.nperflevels` รวมถึง `hw.perflevel{level}.logicalcpu` และ `hw.perflevel{level}.physicalcpu` จากนั้นทำเครื่องหมายระดับ 0 เป็น P-core (คอร์ประสิทธิภาพ) ส่วนระดับอื่นเป็น E-core (คอร์ประหยัดพลังงาน); เมื่อไม่มีโครงสร้างนี้ จะ fallback ไปยัง `hw.logicalcpu`, `hw.ncpu` และ `hw.physicalcpu`
- `pin_current` set `QOS_CLASS_USER_INTERACTIVE` หรือ `QOS_CLASS_UTILITY` ตาม core type, และใช้ `thread_affinity_policy` เขียน cache affinity label; `pin_verify` อ่าน affinity policy กลับ, เมื่อ kernel ไม่ support query ใช้ QoS hint ของ thread นั้นเอง
- `probe_page_byte` อ่าน `hw.pagesize` เป็นอันดับแรก fail แล้ว fallback เป็น `hio_buf::page_byte()` fail อีก fallback เป็น 4 KiB; `probe_low_power` อ่านเฉพาะ `HIO_LOW_POWER` ไม่มีหรือเป็น `0` คือ `false` ไม่เปิด busy-poll โดย mistake เมื่อ probe fail
- `profile_env` รวมหน้าพื้นฐาน low power และ preset เป็น `ProfileEnv`; macOS ไม่มี NUMA และ cgroup ทั้งสองคงปิด
- `background_worker_init` ส่งให้ `hio_exec::BlockingCfg::with_worker_init` ได้โดยตรง; ตอนสร้าง `MacDriver` ใช้ primitive เดียวกันตั้งเثرดปัจจุบันเป็น interactive class; ทั้งสองใช้ `pthread_set_qos_class_np` ตั้งเธรดปัจจุบัน fail แล้วคง class ที่รับมามี
- `MacClock` implement `Clock`, `now_ns` กับ `mono_now_ns` อ่าน `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`; clock นี้ให้โดย commpage, sampling ไม่เข้า syscall, และคง monotonic ตลอด process lifetime
- `platform` module อยู่เฉพาะ macOS build, `IS_NATIVE` เป็น true เสมอ

### ระดับปรับตาม hardware

- ขนาดหน้าเป็นไปตาม `hw.pagesize` `io_align` ใช้ `max(4 KiB, page_byte)`; หน้า 16 KiB ของ Apple Silicon จึงจำกัดทั้ง buffer I/O โดยตรงและช่วง pre-allocation
- ลูปเหตุการณ์โดยพื้นฐานคงเวลา wait ที่ caller ส่งมา; เมื่อ `new_with_tick` รับ tick ไม่ศูนย์ bounded timeout จะปัดขึ้นเป็น tick นั้น timeout ศูนย์ยังคงทำ non-blocking scan ครั้งเดียว
- คอร์ P/E วินิจฉัยจาก `hw.perflevel*` ไม่มี fallback เป็น performance core ทั้งหมด; ลูปเหตุการณ์ใช้ interactive class เธรด blocking ติดตั้ง utility class ได้ การตั้งค่า fail ปลอดภัยขณะรัน เธรดที่ bind core อยู่แล้วคง class ของ core นั้น
- low power ให้ startup side ประกาศผ่าน `HIO_LOW_POWER` (ไม่ว่างและไม่ใช่ `0` คือเปิด); ตั้งแล้ว runtime บังคับ `Interrupt` และปิด NAPI เบ็กเอนด์ macOS ไม่เดาสถานะแบตเอง

### Generic socket และ buffer

ต้องเปิด `net` feature

- `UnboundSock` encapsulate descriptor ที่ยังไม่ได้ bind loop, implement `AsRawFd` กับ `AsFd`, ใช้ `domain`, `sock_type` ดู protocol family กับ type, และ migratable across cores by value
- `MacSock` คือ socket ที่ถูก adopt โดย loop แล้ว, ให้ `raw_fd`, `domain`, `sock_type` และ `AsRawFd`; type นี้ไม่ข้าม thread, ตอน drop จะ reclaim readiness slot
- `MacBufPool` และ `MacManagedBuf` เป็น type alias ของ `hio_buf::ManagedBufPool` และ `ManagedBuf` ตามลำดับ ใช้ implementation เดียวกันกับแบ็กเอนด์อื่น ๆ พูลมี `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` และ `mapped_byte_cnt` ส่วนบัฟเฟอร์มี `len`, `cap`, `is_empty`, `class`, `as_slice` และ implement `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` และ `SetLen`
- `MacDriver` implement `NetDriver` โดยให้ `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` และ `sock_drop` (ค่าเริ่มต้น) ดีสคริปเตอร์ใหม่ทุกตัวจะถูกตั้งค่าให้เป็น non-blocking, `FD_CLOEXEC` และ `SO_NOSIGPIPE` เสมอ พร้อม apply การนำแอดเดรสกลับมาใช้ใหม่, `TCP_NODELAY`, บัฟเฟอร์รับ/ส่ง และ `IPV6_V6ONLY` ตาม `SockCfg` นอกจากนี้ยังมี `suspend_sock` และ `resume_sock`: เมื่อจอดพักระหว่าง idle จะถอด filter ออกจาก event loop หลักเท่านั้น โดยยังคงรักษา handle และ readiness slot ไว้ เมื่อกลับมาจะ reattach ที่ตำแหน่งเดิม ไม่ adopt ใหม่ และไม่ allocate สถานะ readiness
- Address encoding เขียน `sin_len` หรือ `sin6_len`; ตอน decode ตรวจสอบ length ครอบคลุม address family กับ variant ก่อน แล้วค่อยอ่าน field

### TCP transport และ file send

- เปิด `tcp` feature แล้ว, `MacDriver` implement `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` และ `tcp_shutdown`
- `tcp_connect_with` เรียก `connectx` เพื่อส่งแพ็กเก็ตแรกพร้อม SYN; เมื่อ kernel ปฏิเสธ จะ throw error นั้นขึ้นไปโดยตรง ไม่ retry ผ่าน `connect` ธรรมดาซึ่งจะ overwrite สาเหตุดั้งเดิม หลัง async connect เสร็จแล้ว ใช้ `SO_ERROR` เพื่อแยกแยะความสำเร็จจากการปฏิเสธ
- Vectored I/O ใช้ `readv` กับ `writev`; `iovec` ไม่เกิน 16 ตัววางบน stack, เกินนั้นย้ายไป heap และถูกจำกัดด้วย `IOV_MAX`; `tcp_send_zc` บน Darwin ไม่มี zero-copy path, เหมือน `tcp_send`
- `tcp_recv_managed` อ่าน byte hint จาก readiness event, ใช้ `FIONREAD` กับ `MSG_PEEK` ครั้งเดียวตรวจ, แล้ว borrow pool block ขนาดที่จำเป็นที่สุดตาม hint; เมื่อ hint miss คืน pool block แล้ว sleep อีกครั้ง
- เมื่อเปิด `fs` และ `tcp` พร้อมกัน `MacDriver::send_file_fd` คง entry point สำหรับ raw descriptor ไว้ ภายในจะ forward ไปยัง shared skeleton `send_file_range` ส่วน `SendFileDriver::send_file_raw` จะ resolve file handle เป็น descriptor แล้วเข้าสู่ entry เดียวกัน การตรวจสอบ backoff บิต writable และการจำแนก error อยู่ในห้อง hio_reactor ส่วน crate นี้เรียก `sendfile` เพียงครั้งเดียว: ส่งปริมาณที่เหลือทั้งหมดในครั้งเดียว (`SendFileHost::TRANSFER_MAX` คือ `u64::MAX`) Darwin จะ write back จำนวนไบต์ที่ progress ไปแล้วแม้ในกรณี `EAGAIN` หรือถูก interrupt ด้วย signal ซึ่งจำนวนนี้ถือเป็น progress amount ของขั้นตอนนี้ที่ส่งให้ skeleton
- ความยาวศูนย์จะคืน `Ok(0)` ก่อนการ clamp: `sendfile` จะตีความว่าเป็นการส่งถึงปลายไฟล์ เมื่อความยาวมากกว่าศูนย์ หาก offset เกินขีดจำกัดสูงสุดของ `off_t` จะรายงาน `InvalidInput` ช่วงถูก truncate ที่ `off_t::MAX` ไม่ wrap around เป็น offset ติดลบ หลังแต่ละรอบ wait จะ resolve descriptor เป้าหมายใหม่ handle ที่ถูกปิดแล้วจะคืน `EBADF` ก่อนเรียก kernel

### UDP batching และ ECN

ต้องเปิด `udp` feature

- `MacDriver` implement `UdpDriver` ประกอบด้วย synchronous config (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), async single-packet และ batch I/O (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) และ non-blocking fast path (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)
- ขีดจำกัดสูงสุดต่อ batch กำหนดโดย batch capacity `recvmsg_x` และ `sendmsg_x` ใช้ `dlsym(RTLD_DEFAULT, ...)` resolve ครั้งเดียวเมื่อ first use ใน event loop thread ที่เกี่ยวข้อง แล้ว cache ไว้ใน thread-local storage ดังนั้น batch entry point ไม่อ่าน atomic value; เมื่อ symbol ไม่พบหรือคืน `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` จะ fallback เป็น `recvmsg` และ `sendmsg` แบบ packet-by-packet ใน debug build การตั้ง `HIO_MAC_UDP_NO_MSG_X` บังคับใช้ fallback path ตัวแปรและ symbol ถูกอ่านครั้งเดียวตาม event loop thread
- `udp_send_connected` และ `try_send_connected` จะข้ามแอดเดรสปลายทางบน socket ที่เชื่อมต่อแล้ว เพื่อป้องกันไม่ให้ XNU ปฏิเสธด้วย `EISCONN` เมื่อระบุแอดเดรสชัดเจน ส่วน `udp_recv_connected` และ `try_recv_connected` จะข้ามแอดเดรสต้นทางและคืนค่าเพียงจำนวนไบต์ ซึ่งสอดคล้องกับเซแมนติกของการเชื่อมต่อที่เคอร์เนลกำหนด
- `MsghdrX` declare ตาม XNU `struct msghdr_x`, compile-time assertion ผูก offset ทุก field ของ public `msghdr` กับ overall size/alignment ไว้กับ struct นี้
- Receiver อ่าน per-packet traffic class ผ่าน `IP_RECVTOS` หรือ `IPV6_RECVTCLASS`, take 2 bit สุดท้ายเป็น ECN codepoint; `set_tos_ecn` เขียน `IP_TOS` กับ `IPV6_TCLASS` แยกกัน
- Connected socket batch send ใช้ `getpeername` อ่าน peer ก่อนแล้ว compare ทีละ packet, เมื่อ mismatch รายงาน `EISCONN`, กัน `sendmsg_x` ซ่อน destination บน connected fast path
- `set_gro` รับ request แต่ไม่ทำ coalescing, `gso_max_seg` return 1; `udp_send_gso` ส่งแต่ละ segment เป็น datagram แยกผ่าน batch call

### Unix domain socket

ต้องเปิด `uds` feature

- `MacDriver` implement `UdsDriver`, ให้ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` และ `uds_shutdown`
- Path ต้องเป็น filesystem path ที่ไม่ว่าง: abstract name ที่ byte แรกเป็น NUL ถูก reject, internal NUL กับ path ที่รวม trailing NUL ไม่ลง `sun_path` ก็ error; ตอน encode เขียน `sun_len`, length ครอบคลุม address family, path และ trailing NUL
- `uds_bind` เจอ `EADDRINUSE` จะ probe ด้วย datagram connect ต่อ path นั้น: เฉพาะ stale entry ที่ยังเป็น socket file และ return `ECONNREFUSED` จะถูก delete แล้ว retry, active listener, regular file, directory และ symlink อยู่เหมือนเดิม

### การปลดปล่อย handle แบบหน่วงเวลา

- เมื่อ handle ของการเฝ้าดูไดเรกทอรีและการเฝ้าดูการเมานต์ถูกทำลายในช่วงที่สถานะลูปถูกยืมไปใช้ จะส่งมอบสล็อตและดีสคริปเตอร์ไปให้คิวหน่วงเวลา `hio_slab::DeferQueue` ระดับเธรด เพื่อปิดในรอบถัดไปของ `submit_wait` ส่วนดีสคริปเตอร์จะยังคงเปิดไว้จน `EV_DELETE` เสร็จสมบูรณ์ เพื่อป้องกันไม่ให้การลบส่งผลกระทบต่อการเฝ้าดูรายการใหม่ที่ใช้ดีสคริปเตอร์ตัวเดียวกัน
- เมื่อ `MacSignal` ถูกทำลายในช่วงที่สถานะลูปถูกยืมไปใช้ จะดันสล็อตและแท็กเจนเนอเรชันเข้าคิวหน่วงเวลาระดับเธรด โดยรอบถัดไปของ `submit_wait` จะดำเนินการปล่อยสล็อต `EV_DELETE` และลดนับ arm ระดับโพรเซส; เมื่อลูปปิด จะทิ้งรายการในคิวที่ค้างอยู่ของลูปนั้นทันที เพราะตอนปิดเครื่องมีการปล่อยทรัพยากรอย่างเป็นเอกภาพแล้ว
- เมื่อ queue ของการปล่อยซ็อกเก็ตว่าง ข้ามการลด weak reference และการตรวจสอบ owner; รอบ idle ไม่ต้องเสียค่าใช้จ่ายส่วนนี้
- `MacDirWatch` จะสร้างเพียงเหตุการณ์ dirty ระดับไดเรกทอรีเท่านั้น (`name` เป็นค่าว่างและไม่มีการจัดสรร heap) โดยฝั่งผู้เรียกใช้จะประสานงานกับ `FsBulkDirDriver` เพื่อสแกนใหม่; `EVFILT_VNODE` ของ XNU ไม่ให้ชื่อไฟล์ลูกมาด้วย ดังนั้น handle จึงไม่เก็บเส้นทางและไม่มีสถานะ snapshot ด้วย เมื่อสมัครรับเฉพาะ `RENAME` จะต้องสมัครรับ `NOTE_WRITE` ของไดเรกทอรีไปพร้อมกันด้วย ด้วยเหตุนี้ เมื่อมีการเปลี่ยนชื่อรายการภายในไดเรกทอรี จึงเกิดการแจ้งเตือนให้สแกนใหม่แบบ `RenameTo` ที่มีชื่อว่างขึ้นหนึ่งครั้ง
- การเรียก `getfsstat` ของตารางเมานต์และ `pathconf` ของแต่ละจุดเมานต์ทั้งหมดจะถูกส่งให้ `MacDriver::fs_pool` การเรียกแบบบล็อกบนเมานต์เครือข่ายหรือวอลลุ่มภายนอกที่อยู่ในโหมดสลีปจะไม่ทำให้เธรดของ event loop ค้าง
- การติดตามการเมานต์จะลงทะเบียน `EVFILT_FS` ก่อนใน `mount_watch_open` และเมื่อเรียก `mount_watch_next` ครั้งแรกจะสร้างเพียง baseline เท่านั้น; หลังจากนั้นในแต่ละรอบจะล้าง `dirty` ก่อน แล้วจึงดึง snapshot ใหม่มาเพื่อรวมความแตกต่าง หากไม่มีการเปลี่ยนแปลงจึงจะเข้าสู่สถานะ suspend การแจ้งเตือนที่มาถึงระหว่างการถ่าย snapshot จะทำให้รอบถัดไปตื่นขึ้นทันทีแทนที่จะถูกทิ้งไป การรอพร้อมกันบน handle เดียวกันจะได้รับหมายเลข snapshot ตามลำดับที่ส่งเข้ามา snapshot เก่าที่ฟื้นคืนหลังจาก snapshot ใหม่อัปเดตแล้วจะถูกทิ้งไป และจะไม่ย้อนกลับ baseline
- การรอในไดเรกทอรีจะลงทะเบียน waker ตามโทเค็นการรอ: การรอครั้งแรกจะเป็นแบบ inline หากเกิดการแย่งชิงจึงจะใช้ `GenSlab<Waker>` แบบ lazy เมื่อยกเลิกจะลบเพียงการลงทะเบียนของตนเองเท่านั้น ส่วนการปลุกจากเหตุการณ์จะปลุกการรอที่ยังมีอยู่ทั้งหมด แต่ `pending` ยังคงถูกดึงไปโดยผู้รอเพียงรายเดียว; สล็อตการรอการเมานต์จะลงทะเบียน `WaitSet` ตามผู้รอ การรอพร้อมกันและการยกเลิกจะลบเพียงการลงทะเบียนของตนเองเท่านั้น
- `dir_watch_close` และ `mount_watch_close` จะตรวจสอบว่า handle เป็นของผู้ใด หากเรียกข้าม `MacDriver` จะคืนค่า `InvalidInput`; handle ที่ถูกใช้ไปแล้วยังคงถูกลูปเจ้าของเป็นผู้ปล่อยเมื่อถูกทำลาย

### File I/O และ disk pool

ต้องเปิดใช้ feature `fs` หรือ `watch`; การสแกนไดเรกทอรีและตารางเมานต์ของ `watch` จะใช้ disk pool เดียวกัน

- `MacFile` ให้ `raw_fd`, `AsRawFd` และ `Debug`; descriptor เก็บใน `Rc<OwnedFd>`, in-flight op ถือ clone ส่วนตัว, cancel future แล้ว drop handle, ผู้ถือคนสุดท้ายยัง close
- `hio_fsblock::FsPool` เริ่มจาก `MacDriver::fs_pool` ตามความต้องการ `submit` คืน `FsFuture` `submit_batch` คืน `Vec<FsFuture<R>>` ตามลำดับ input output ทั้งสองเป็น `(FsOutcome, R)`; `live_slot_cnt` `in_flight_cnt` `skipped_cancel_cnt` และ `worker_qos` สำหรับ observing
- `FsOp` ให้ `nop`, `callback`, และ unsafe constructor `read_at`, `write_at` ที่ผู้เรียกต้อง guarantee descriptor กับ buffer alive; เมื่อ future ถูก drop ล่วงหน้า short-circuit ด้วย ring slot cancel flag, payload ที่ถูก abandon ปักอยู่ข้าง slot, core thread release ตอน drain complete event
- ระหว่าง core กับ worker เป็น 2 ring ขนาด 256 slot แบบ single-producer single-consumer, สอง index แต่ละตัวอยู่ cache line 128 byte; worker thread ก่อน asleep และ core thread ก่อน ring ต่างทำ `SeqCst` fence, กัน ARM64 store/load reordering ทำลาย wake; worker thread capture op panic แล้ว publish error complete, กัน ring slot หายถาวร
- `MacDriver` implement `FsDriver`: `file_open` `file_read_at` `file_write_at` `file_sync` `file_set_len` `file_alloc` `file_advise` `file_stat` `file_close` default `file_drop` และ `fs_stat` `fs_mkdir` `fs_mkdir_all` `fs_unlink` `fs_rmdir` `fs_rename` `fs_sync_dir` `fs_read_dir`
- Darwin ไม่มี `O_DIRECT` `Cap::direct_io` เป็น true ตอน open ใช้ `F_NOCACHE` ปิด unified buffer cache ของดีสคริปเตอร์นั้น ปฏิเสธ hint นี้จะทำให้ open fail; `no_cache` พยายามปิดแคชเท่านั้น การอ่าน-เขียนปกติมอบให้เธรด worker ด้วย `pread` และ `pwrite` ตามลำดับ ความยาวครั้งเดียวไม่เกิน `i32::MAX`; handle ที่มี `O_APPEND` ใช้ `write` แทน เพราะ XNU จะทิ้ง semantics การ append บน `pwrite`
- `file_sync` `SyncMode::Data` กับ `SyncMode::Barrier` ใช้ `F_BARRIERFSYNC`, `SyncMode::Full` ใช้ `F_FULLFSYNC`; เมื่อ volume ไม่ support command นั้น fallback เป็น `fsync`; `fs_sync_dir` open directory ด้วย `O_DIRECTORY` แล้วทำ `F_FULLFSYNC`
- `file_alloc` ปัด `[off, off + len)` ตาม `io_align` ออกนอกก่อน แล้วใช้ `F_PREALLOCATE` และ `F_PEOFPOSMODE` reserve ถึงท้าย target ขอ contiguous ก่อน fail แล้วลองแบบไม่ contiguous; เมื่อการปัดจะเกิน `i64::MAX` คงช่วงเดิมให้ range check ตัดสิน คำขอที่เกินขอบเขตเดิมกลับ invalid input ไม่ wrap-around
- ดีสคริปเตอร์ที่ open ด้วย `F_NOCACHE` ไม่ผ่าน unified cache buffer อ่าน-เขียนและช่วงไฟล์ควรอยู่บนขอบเขต `io_align`; ด้าน buffer ใช้ `hio_buf::AlignedBuf` รับรอง `file_advise` ใช้ `F_RDAHEAD` สลับ sequential pre-read `Advise::DontNeed` กลับตรง

### Cross-build บน non-macOS

บน target ที่ไม่ใช่ macOS ไม่ compile module driver network และไฟล์ module `platform` ไม่มีด้วย crate คงแค่ root module ว่าง; workspace บนจึง compile และ check แบบ cross-platform บน Linux Windows และอื่น ๆ ได้
