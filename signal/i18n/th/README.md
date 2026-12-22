# hio_signal

ไลบรารีรับสัญญาณโปรเซสข้ามแพลตฟอร์ม การรีโหลดแบบร้อน และการปิดระบบอย่างนุ่มนวลของ hio。

ระบบปฏิบัติการที่แตกต่างกันในระดับล่างเปิดสัญญาสัญญาณที่เป็นหนึ่งเดียวผ่าน `hio_trait::SignalDriver` บนพื้นฐานนี้ `hio_signal` จะบดบังความแตกต่างของแพลตฟอร์ม โดยให้บริการสตรีมสัญญาณหลายตัวแบบถาวร การรอแบบอะซิงโครนัสเพียงครั้งเดียว โฟลว์การควบคุมบริการ `Control` ที่เป็นหนึ่งเดียว ตัวบ่งชี้การรีโหลดและการปิดระบบแบบไร้ล็อกข้ามเธรด รวมถึงการรับฟังแบบคอลแบ็กที่เสริมด้วยการซิงโครไนซ์。

การรีโหลดและปิดเครื่องในระดับสัญญาญคือเซตสัญญาณที่กีดกันซึ่งกันและกันสองเซต: Unix ใช้ `SIGHUP` สำหรับรีโหลด ส่วน Windows ใช้เหตุการณ์ปิดคอนโซลสำหรับปิดเครื่อง เดมอนจึงจะไม่เข้าใจผิดว่าการปิดหน้าต่างคือการรีโหลดแบบฮ็อต และจะไม่เข้าใจผิดว่าการตัดสายคือการปิดเครื่อง

การเรียก `watch_with`, `ShutdownFlag::watch` หรือ `ReloadFlag::watch` จะลงทะเบียนตัวจัดการสัญญาณของระบบปฏิบัติการแบบซิงโครนัสก่อนคืนกลับ หากสัญญาณมาถึงทันทีหลังคืนกลับ ฝั่งหลังจะจัดวางไว้ในคิวแห่งแฮนเดิล และไม่สูญหายในช่วงหน้าต่างก่อนที่งานอสังโครนัสจะถูกซัปดาห์ครั้งแรก

## การประเมินประสิทธิภาพ

${ ./bench.md }

## คุณสมบัติหลัก

- ไม่มีเงื่อนไขคอมไพล์ตามแพลตฟอร์ม: เขียนโค้ดโดยอิงกับ `SignalDriver` และ `SignalSet` เป็นหนึ่งเดียว มีเพียงฟีเจอร์ `chan` (ปิดเป็นค่าเริ่มต้น) ที่ควบคุมการเชื่อมต่อช่องสัญญาณ `hio_chan`。
- การรอต่อเนื่องไม่ตกหล่นสัญญาณ: `Signal` ล็อกซิ่งสัญญาณที่สมัครสมาชิไว้ตลอดอายุการใช้งาน เหตุการณ์ที่มาถึงในช่วงว่างระหว่าง `recv` สองครั้งจะคืนกลับทันทีในการรอรอบถัดไป
- สตรีมควบคุมแบบรวมศูนย์: `Control` รับทั้งสัญญาณรีโหลดและปิดเครื่องด้วย `recv` ครั้งเดียว แล้วแยกเป็น `ControlEvent` ตามหมวดสัญญาณ หากสัญญาณเดียวกันตกในสองเซตพร้อมกัน จะจัดการในฐานะรีโหลด
- โพลลิ่งแบบไร้ล็อกข้ามเธรด: `ShutdownFlag` ใช้สถานะอะตอมิกหนึ่งไบต์บันทึกว่าปิดเครื่องแล้วหรือยังพร้อมระบุ `SignalKind` ส่วน `ReloadFlag` ใช้ยุคที่เพิ่มขึ้นแบบโมโนโทนิกเพื่อให้เธรดหลายตัวมีเคอร์เซอร์ของตัวเองในการตรวจการรีโหลด
- ป้องกันการแข่งขันด้วยการซิงโครไนซ์: เปิดการรับฟังฝั่งหลังก่อนการสร้างงาน หากเธรดปัจจุบันไม่ได้รันตัวประมวลผล `hio_exec` จะปล่อยแฮนเดิลทันทีและคืนค่า `SignalError::NoRuntime`。

## โครงสร้างไฟล์

| ไฟล์                | เนื้อหา                                                                              |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | ภาพรวมระดับแพ็กเกจและการส่งออกสัญลักษณ์สาธารณะ。                                  |
| `src/error.rs`      | นิยามข้อผิดพลาด `SignalError` และการแปลงเป็น `io::Error`。                        |
| `src/signal.rs`     | สตรีมสัญญาณถาวร `Signal`, การรอแบบอสังโครนัสครั้งเดียว และสตรีมควบคุมรวมศูนย์ `Control`。 |
| `src/flag.rs`       | แฟล็กปิดเครื่อง `ShutdownFlag`, ยุคการรีโหลด `ReloadFlag`, การ์ดงาน `SignalWatch` และตัวฟังเรียกกลับ。 |
| `src/chan.rs`       | การเชื่อมต่อช่องสัญญาณภายใต้ฟีเจอร์ `chan` ซึ่งส่งสัญญาณให้เป็นสตรีม `hio_chan`。                              |
| `examples/watch.rs` | บทสาธิตการรันสตรีมควบคุมรวมศูนย์, โพลลิ่งยุคการรีโหลด และแฟล็กปิดเครื่องบนbackendจำลอง。 |

## การใช้งานและอินเทอร์เฟซ

```rust
//! รันสตรีมควบคุมบริการรวมศูนย์บน backend จำลองแบบกำหนดผลได้: ใช้แฮนเดิล [`Control`] ตัวเดียวแจกจ่ายเหตุการณ์รีโหลดและปิดเครื่อง
//! ใช้ [`ReloadFlag`] ติดตามยุคการรีโหลดข้ามเธรด, ใช้ [`ShutdownFlag`] บันทึกสัญญาณปิดเครื่อง

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// ระยะเวลาสูงสุดที่เธรดโพลลิ่งรอสัญญาณรีโหลด
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // ทั้งสองแฟล็กเป็นสถานะอะตอมิกแบบแชร์ เธรดทำงานใช้เคอร์เซอร์อิสระโพลลิ่งยุคการรีโหลดได้ เอ็กเซ็กิวเตอร์ยังคงถือ
  // แฮนเดิลสำหรับรับสัญญาณ; ก่อนเริ่มเธรดให้อ่านเจนเนอเรชันเริ่มต้นก่อน เพื่อหลีกเลี่ยงการพลาดการรีโหลดครั้งแรกเมื่อเธรดเริ่มช้า。
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // แฮนเดิลควบคุมตัวเดียวจัดการสัญญาณสองประเภท: ได้รับรีโหลดก็ทำงานต่อ, ได้รับปิดเครื่องก็ออก
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // การลงทะเบียนสัญญาณเสร็จแบบซิงโครนัปก่อน await ครั้งแรก สัญญาณที่มาถึงทันทีหลังคืนกลับจะถูกรอสันต่อในคิวโดยฝั่งหลัง ไม่สูญหาย
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // ฉีดสัญญาณทีละตัวแล้วขับเอ็กเซ็กิวเตอร์ระหว่างฉีดแต่ละครั้ง เพื่อให้มั่นใจว่าแต่ละครั้งถูกสังเกตแยก
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

บทสาธิตรันบน backend จำลองแบบกำหนดผลได้ ผลลัพธ์มีลักษณะเช่น `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`。`polled` คือยุคที่เธรดโพลลิ่งสังเกตได้ หากรอนานขึ้นถึงจะเห็นการรีโหลดครั้งที่สอง จึงอาจเป็น `Some(1)` หรือ `Some(2)`

## อินเทอร์เฟซ

### สตรีมสัญญาณถาวร

`Signal<D>` ให้ `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` และ `close`

- `open` ตรวจว่าเซตไม่ว่างและสัญญาณทั้งหมดได้รับการรองรับจาก backend ปัจจุบัน หากไม่ตรงเงื่อนไขจะคืน `SignalError::EmptySet` หรือ `SignalError::Unsupported` ตามลำดับ
- `open_supported` หาส่วนร่วมระหว่างเซตที่ขอและขีดความสามารถของ backend หากส่วนร่วมว่างจะคืน `SignalError::Unsupported`; `shutdown` ตรงกับ `SignalSet::TERM`, `shutdown_all` ตรงกับ `SignalSet::SHUTDOWN`, `reload` ตรงกับ `SignalSet::RELOAD`

### การรอแบบอสังโครนัสครั้งเดียว

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` และ `reload` จะติดตั้งแฮนเดิลในช่วง `await` ครั้งเดียวแล้วปลดปล่อยเมื่อก่อนคืนกลับหรือยกเลิก `wait_any` ตรวจเซตอินพุตอย่างเข้มงวด ฟังก์ชันอำนวยความสะดวกตัวอื่นกรองอัตโนมัติให้เป็นเซตย่อยที่แพลตฟอร์มปัจจุบันรองรับ

### สตรีมควบคุมบริการรวมศูนย์

`Control<D>` รวมเซตรรีโหลดกับเซตปิดเครื่องเข้าด้วยกันในแฮนเดิลตัวฟังเดียว

- `open` ใช้ชุดค่าเริ่มต้น: `SignalSet::SHUTDOWN` สำหรับปิดเครื่อง, `SignalSet::RELOAD` สำหรับรีโหลด
- `with_set` รับเซตที่กำหนดเองสองเซต; หากผลรวมว่างคืน `SignalError::EmptySet`, หาก backend ไม่รองรับแม้แต่ตัวเดียวคืน `SignalError::Unsupported`
- `set` คืนเซตสัญญาณที่ติดตั้งจริง
- `recv` รอด้านเหตุการณ์ถัดไป คืน `ControlEvent::Reload` หรือ `ControlEvent::Shutdown(SignalKind)` หากเซตทับซ้อนกัน สัญญาณนั้นจะจัดการในฐานะ `Reload` ดังนั้นเซตที่กำหนดเองควรคงไม่ทับซ้อน มิเช่นนั้นสัญญาณปิดเครื่องจะถูกลดระดับเป็นรีโหลด
- `recv` รับ `&mut self` ทำให้แฮนเดิลเดียวกันไม่สามารถเริ่ม `await` สองรายการพร้อมกันได้ สัญญาที่ไดรเวอร์ลงทะเบียนตัวปลุกเพียงตัวเดียวรับประกันโดยระบบประเภท。
- `close` ปลดปล่อยแฮนเดิลตัวฟัง

### แฟล็กปิดเครื่องและรีโหลดข้ามเธรด

`ShutdownFlag` มีฟังก์ชัน `new`、`hit`、`kind`、`set`、`set_kind`、`reset` รวมถึง `watch`、`watch_shutdown`、`watch_shutdown_all` ที่ผูกกับตัวประมวลผลปัจจุบัน。

`ReloadFlag` คือตัวนับยุคแบบโมโนโทนิก ให้ `new`, `epoch`, `trigger`, `changed`, `watch` และ `watch_set`。`changed(&mut seen)` จะอัปเดตเคอร์เซอร์และคืน `true` เมื่อยุคล่วงหน้า; เธรดหลายตัวถือเคอร์เซอร์ของตัวเองสามารถสังเกตการรีโหลดครั้งเดียวกันได้เป็นอิสระ การรีโหลดหลายครั้งที่มา ระหว่างโพลลิ่งสองครั้งจะถูกรวมเป็นครั้งเดียวแต่ค่ายุคจะไม่สูญหาย

`watch_with`、`watch_shutdown_with`、`watch_shutdown_all_with`、`watch_reload_with` และ `watch_control_with` คืนค่า `SignalWatch`。`watch_control_with` เรียกคอลแบ็กตาม `ControlEvent` ซึ่งเทียบเท่ากับการเปิด `Control` แบบซิงโครนัสแล้วส่งต่อทีละเหตุการณ์ เมื่อ `SignalWatch` ถูกทำลาย จะตัดการเชื่อมต่อกับงานแต่ยังคงการรับฟังไว้ นอกจากนี้ยังสามารถเรียก `cancel`、`abort` หรือ `is_finished` เพื่อยกเลิกการป้องกันและตรวจสอบสถานะได้ด้วยตนเอง。

### การเชื่อมต่อช่องสัญญาณ

เมื่อเปิดใช้งานฟีเจอร์ `chan` แล้ว สัญญาณสามารถส่งต่อเป็นสตรีมอะซิงโครนัส `hio_chan` ได้。

- `watch_to_chan` เปิดชุดสัญญาณและเขียน `SignalKind` แต่ละตัวไปยัง `MAsyncTx` ที่ผู้เรียกใช้จัดหาให้。
- `watch_chan` คืนค่า `SignalKindChan` ซึ่งคือ `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`。
- `watch_control_chan` คืนค่า `ControlChan` ซึ่งคือ `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`。
- `watch_shutdown_close`、`watch_shutdown_all_close` คืนค่าทั้งแฮนเดิลการรับฟังและแฮนเดิลการปิดช่องสัญญาณพร้อมกัน เพื่อใช้แจ้งฝั่ง downstream เมื่อปิดระบบ การส่งครั้งแรก、ข้อผิดพลาดฝั่งหลัง หรือการยกเลิก/หยุดการรับฟัง ล้วนจะแพร่สัญญาณการปิดทั้งสิ้น。

หลังจากฝั่งรับปล่อยทรัพยากรทั้งหมดหรือเรียก `SignalWatch::cancel`/`abort` แล้ว งานส่งต่อจะสิ้นสุดลงในการส่งครั้งถัดไป。

### ข้อผิดพลาด

`SignalError` แบ่งสถานะออกเป็นสี่ประเภท: `Io` ส่งต่อข้อผิดพลาดจากระบบล่างโดยตรง、`EmptySet` หมายถึงชุดสัญญาณว่าง、`Unsupported` หมายถึงฝั่งหลังไม่รองรับสัญญาณที่ร้องขอ และ `NoRuntime` หมายถึงเธรดปัจจุบันยังไม่ได้อยู่ในบริบทการประมวลผลของ `hio_exec` และ implement `From<SignalError> for io::Error`。

## รายละเอียดการประเมินประสิทธิภาพ

${ ./bench/detail.md }
