# hio_signal

hio-ийн платформ хоорондын процессын дохио хянах, халуун дахин ачаалах болон эвдэн хаах сан.

Доод түвшинд янз бүрийн үйлдлийн систем `hio_trait::SignalDriver`-ээр дамжуулан нэгдсэн дохионы гэрээг гадагш санал болгодог. Үүний суурин дээр `hio_signal` платформын ялгааг далдлан, тогтвортой олон дохионы урсгал, нэг удаагийн асинхрон хүлээлт, нэгдсэн үйлчилгээний удирдлагын урсгал `Control`, урсгал хооронд түгжээгүй дахин ачаалах болон хаах тэмдэглэгээ, мөн синхрон хамгаалалттай сүлжээний дохиог хянах боломжийг олгодог.

Дулаан дахин ачаалал ба зогсолт нь гэрээний түвшинд хоёр бие биетэйгээ утгатай дохионы олонлог: Unix-д `SIGHUP`-аар дахин ачаалал, Windows-д консолын хаах үйл явдалаар зогсолт. Тиймээр демон процесс хаах цонгыг дулаан дахин ачаалал гэж алдаагаар ойлгохгүй, мөн салгах үйлдлийг зогсолт гэж ойлгохгүй.

`watch_with`, `ShutdownFlag::watch` эсвэл `ReloadFlag::watch` дуудахад буцаж ирэхээс өмнө ОС-ын дохионы боловсруулагчийг синхрон бүртгэнэ. Хариу буцаад шууд ирсэн дохио хэрхээд хэрэгслийн цуваанд оруулах ба асинхрон байдлын анхны зохион байгуулалтас өмнөх завсарлагад алдагдахгүй.

## Гүйцэтгэлийн үнэлгээ

${ ./bench.md }

## Гол онцлогууд

- Платформоос үл хамаарах нөхцөлтэй компиляци: `SignalDriver` болон `SignalSet`-д нэгдсэн хэлбэрээр бичдэг бөгөөд зөвхөн `chan` онцлог (дундаж хаалттай) нь `hio_chan` сувгийн холбоосыг удирдана.
- Үргэлжлэх хүлээлтэнд дохио алдагдахгүй: `Signal` нь амьдралын хугацаанд хамгийн дээрх дохиог үргэлжлэн тавьж, хоёр `recv` завсарт ирсэн үйл явдал дараагийн хүлээлгийн үед шууд буцаж ирнэ.
- Нэгдэн удирдлагын урсгал: `Control` нь нэг `recv`-д дахин ачаалал ба зогсолтын дохиог илрүүлж, дохионы ангилалаар `ControlEvent` болгон тайлбарладаг; ижил дохио хоёр олонлогт илрүүлсэн үед дахин ачаалалаар тооцогдоно.
- Хөшүүрэл зээрд хөшиглөлгүй хяналт: `ShutdownFlag` нь нэг хэвтэр атомийн төлөв дээр зогсолт болон тодорхой `SignalKind`-ийг бүртгэдэг, `ReloadFlag` нь нэг чиглэлээр нэмэгдэх үеийн утгыг ашиглан олон хөшүүрэл тус бүрд сүлжээг хянахад хэрэглэдэг.
- Синхрон хамгаалалтаар өрсөлдөөний нөхцөлөөс сэргийлэх: арын хяналтыг даалгавар үүсгэхээс өмнө нээнэ; хэрэв одоогийн урсгал `hio_exec` гүйцэтгэгчийг ажиллуулаагүй бол баримжааг даруй суллаж, `SignalError::NoRuntime` буцаана.

## Файлын бүтэц

| Файл                | Агуулга                                                                              |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Багийн түвшинд хязгаарлалт ба нийтлэг тэмдэгийн экспорт.                            |
| `src/error.rs`      | `SignalError` алдааны тодорхойлолт ба `io::Error`-д хөрвүүлэлт.                    |
| `src/signal.rs`     | Тогтвортой дохионы урсгал `Signal`, нэг удаагийн асинхрон хүлээлт ба нэгдэн удирдлагын урсгал `Control`. |
| `src/flag.rs`       | Зогсолтын тэмдэглэгээ `ShutdownFlag`, дахин ачааллын үе `ReloadFlag`, ажлын бамбаан `SignalWatch` ба колбэк хяналт. |
| `src/chan.rs`       | `chan` онцлогийн үед дохиог `hio_chan` урсгал болгон шилжүүлдэг сувгийн холбоос.                              |
| `examples/watch.rs` | Загвар хэрхээд дээр нэгдэн удирдлагын урсгал, дахин ачааллын үеийн хяналт ба зогсолтын тэмдэглэгээ дэлгэрэнгүй. |

## Хэрэглээ ба интэрфейс

```rust
//! Тогтмол загвар хэрхээд дээр нэгдэн үйлчилгээний удирдлагын урсгалыг гүйцэтгэх: нэг [`Control`] хэрэгслээр дахин ачаалал ба зогсолтын үйл явдлыг илрүүлж,
//! [`ReloadFlag`] ашиглан хөшүүрэл зээрд дахин ачааллын үеийг хянах, [`ShutdownFlag`] дээр зогсолтын дохиог бүртгэх.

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

/// Хяналтын хөшүүрэл дахин ачааллын дохиог хүлээх хугацааны дээд хязгаар.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Хоёр тэмдэглэгээ нь хуваасан атомийн төлөв, ажилч хөшүүрэл сүлжээгээр дахин ачааллын үеийг хянах боломжтой, гүйцэтгэгч
  // хяналтын хэрэгсэл; хөшүүрэл эхлүүлэхийн өмнө анхны үеийг унш, хөшүүрэл хойхон эхлэхэд анхны дахин ачааллыг алдахаас сэргийл.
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

  // Нэг удирдлагын хэрэгсэл хоёр төрлийн дохиог зэрэг боловсруулна: дахин ачаалал ирсэн үед үргэлжлүүлж, зогсолт ирсэн үед гарах.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Дозиог илрүүлэхийн өмнө синхрон бүртгэл хийх, буцаж ирсэн удаад ирсэн дохио хэрхээд цуваанд оруулах ба алдагдахгүй.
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

  // Дозиог тус бүр илрүүлж, хоёр илрүүлэлт завсарт гүйцэтгэгчийг хөдөлгөж, тус бүр илрүүлэлт тусдаа ажиглагдахыг ханга.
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

Дэлгэрэнгүй нь тогтмол загвар хэрхээд дээр гүйцэгдэх, гаралгааны хэлбэр нь `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` байна. `polled` нь хяналтын хөшүүрэл илрүүлсэн үе, илүү удаан хүлээхэд хоёр дахин ачааллыг харах тул `Some(1)` эсвэл `Some(2)` байж болно.

## Интэрфейс

### Тогтвортой дохионы урсгал

`Signal<D>` нь `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ба `close` өгнө.

- `open` нь олонлог хоосон биш бөгөөд бүх дохио одоогийн хэрхээд дэмжигдэж байгааг хатуу шалгах, өөрөөр бол `SignalError::EmptySet` эсвэл `SignalError::Unsupported` буцаана.
- `open_supported` нь хүссэн олонлог ба хэрхээд чадварын огтлолыг олох, огтлол хоосон үед `SignalError::Unsupported` буцаана; `shutdown` нь `SignalSet::TERM`, `shutdown_all` нь `SignalSet::SHUTDOWN`, `reload` нь `SignalSet::RELOAD`-тэй тэнцүү.

### Нэг удаагийн асинхрон хүлээлт

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ба `reload` нь нэг `await` хугацаанд хэрэгслийг бусардаг ба буцлах эсвэл цуцлахад чөлөөлнө. `wait_any` нь оролтын олонлогыг хатуу шалгах, бусад амжилтай функцүүд автоматаар одоогийн платформ дэмждэг дорой олонлог болгоно.

### Нэгдэн үйлчилгээний удирдлагын урсгал

`Control<D>` нь нэг дахин ачааллын олонлог ба нэг зогсолтын олонлогыг ижил хяналтын хэрэгслүүдэд нэгтгэнэ.

- `open` нь санамсаргүй зохиол: `SignalSet::SHUTDOWN` зогсолт, `SignalSet::RELOAD` дахин ачаалал.
- `with_set` нь өөрийн олонлогыг хоёрыг хүлээн зөвшөөрнө; нэгдлэгийн нэгдэл хоосон бол `SignalError::EmptySet`, хэрхээд аль ч дэмжихгүй бол `SignalError::Unsupported` буцаана.
- `set` нь бодит бусарсан дохионы олонлогыг буцаана.
- `recv` нь дараагийн үйл явдлыг хүлээх, `ControlEvent::Reload` эсвэл `ControlEvent::Shutdown(SignalKind)` буцаана. Олонлогид огтлол байгаа үед тэр дохиог `Reload`-аар боловсруулах, тиймээ өөрийн олонлогыг огтлолцохгүй байх ёстой, өөрөөр бол зогсолтын дохиог дахин ачаалалд бууруулах болно.
- `recv` нь `&mut self` авдаг тул нэг баримжаагаар хоёр await-ыг зэрэг эхлүүлэх боломжгүй; драйвер зөвхөн нэг сэрээгчийг бүртгэх гэрээг төрлийн систем баталгаажуулна.
- `close` нь хяналтын хэрэгслийг чөлөөлнө.

### Хөшүүрэл зээрд зогсолт ба дахин ачааллын тэмдэглэгээ

`ShutdownFlag` нь `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, мөн одоогийн гүйцэтгэгчтэй холбосон `watch`, `watch_shutdown`, `watch_shutdown_all` функцүүдийг санал болгодог.

`ReloadFlag` нь нэг чиглэлээр нэмэгдэх үеийн тоологч, `new`, `epoch`, `trigger`, `changed`, `watch` ба `watch_set` өгнө. `changed(&mut seen)` нь үе нэмэгдэхэд сүлжээг шинэчлэж `true` буцаана; олон хөшүүрэл тус бүрд сүлжээ барьдаг ба тусдаа дахин ачааллыг ажиглаж, хоёр хяналтын завсарт ирсэн олон дахин ачааллыг нэг ажиглалтанд нэгтгэнэ, гэхдээ үеийн утга алдагдахгүй.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` болон `watch_control_with` нь `SignalWatch` буцаана. `watch_control_with` нь `ControlEvent`-ээр сүлжээний дохио өгч, `Control`-ыг синхрон нээгээд үйл явдал бүрийг дараалан шилжүүлэхтэй адил. `SignalWatch` сүйрэхэд даалгавраас тусгаарлагдах боловч хяналт хүчинтэй хэвээр; мөн `cancel`, `abort` эсвэл `is_finished` дуудаж идэвхгүй болгох болон төлөвийг шалгах боломжтой.

### Сувгийн холбоос

`chan` онцлогийг идэвхжүүлсний дараа дохиог `hio_chan` асинхрон урсгал болгон шилжүүлж болно.

- `watch_to_chan` нь дохионы багцыг нээж, `SignalKind` бүрийг дуудлагч талын өгсөн `MAsyncTx`-д бичнэ.
- `watch_chan` нь `SignalKindChan`, өөрөөр хэлбэл `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)` буцаана.
- `watch_control_chan` нь `ControlChan`, өөрөөр хэлбэл `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)` буцаана.
- `watch_shutdown_close`, `watch_shutdown_all_close` нь хяналтын баримжаа болон сувгийн хаах баримжааг зэрэг буцааж, хаах үед доод талын хэсэгт мэдэгдэх боломж олгодог; эхний хүргэлт, арын алдаа, эсвэл хяналтыг цуцлах/зогсоох үед хаах дохиог цацна.

Хүлээн авагч тал бүгдийг суллах эсвэл `SignalWatch::cancel`/`abort` дуудсаны дараа шилжүүлэх даалгавар дараагийн хүргэлтийн үед дуусна.

### Алдаа

`SignalError` нь дөрвөн төрлийн төлөвийг ялган танина: `Io` нь доод түвшний системийн алдааг ил тод шилжүүлнэ, `EmptySet` нь хоосон дохионы багц гэсэн үг, `Unsupported` нь арын систем хүссэн дохиог дэмждэггүй гэсэн үг, `NoRuntime` нь одоогийн урсгал `hio_exec` гүйцэтгэх орчинд ороогүй гэсэн үг; мөн `From<SignalError> for io::Error` хэрэгжүүлсэн.

## Гүйцэтгэлийн үнэлгээний дэлгэрэнгүй

${ ./bench/detail.md }
