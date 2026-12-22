# hio_signal

hio uchun platformalararo jarayon signallarini kuzatish, issiq qayta yuklash va xizmatni tartibli to‘xtatish kutubxonasi.

Quyi qatlamda turli operatsion tizimlar `hio_trait::SignalDriver` orqali tashqariga yagona signallar shartnomasini taqdim etadi. Shu asosda `hio_signal` platformalararo farqlarni yashirib, doimiy ko‘p signalli oqim, bir martalik asinxron kutish, xizmatni boshqarishning yagona `Control` oqimi, o‘zaklararo kilitsiz qayta yuklash va to‘xtatish belgilari, shuningdek, sinxron himoyalanigan callback-kuzatuvni ta’minlaydi.

Qayta yuklash va to'xtatish shartnoma darajasida ikki o'zaro zid signal to'plami hisoblanadi: Unix'da `SIGHUP` qayta yuklash uchun, Windows'da konsol yopish hodisasi to'xtatish uchun ishlatiladi. Shu tufayli daemon yopish oynasini issiq qayta yuklash deb xato tushunmasligi va uzilishni to'xtatish deb xato tushunmasligi kafolatlanadi.

`watch_with`, `ShutdownFlag::watch` yoki `ReloadFlag::watch` chaqirilganda operatsion tizim signal protsessorini ro'yxatdan olish qaytarilishidan oldin sinxron tarzda bajariladi. Signal qaytarilgandan keyin darhol kelib tushsa, uni backend handle navbatiga joylaydi va async vazifa birinchi marta jadvalga tushishidan oldingi oyna davrida yo'qolishiga yo'l bermaydi.

## Ishlash samaradorligini baholash

${ ./bench.md }

## Asosiy xususiyatlar

- Platformaga bog‘liq shartli kompilyatsiyasizlik: kod `SignalDriver` va `SignalSet` asosida yagona tarzda yoziladi; faqat `chan` xususiyati (standartda o‘chiq) `hio_chan` kanal ko‘pragini boshqaradi.
- Uzluksiz kutishda signal yo'qolmaydi: `Signal` o'z umr davomida abunona signalni doimiy ushlab turadi, ikkita `recv` orasida kelib tushgan hodisalar keyingi kutishda darhol qaytariladi.
- Birlik nazorat oqimi: `Control` bitta `recv` orqali qayta yuklash va to'xtatish signalini bir vaqtda qabul qilib, signal turiga ko'ra `ControlEvent` ga tushiradi; bir xil signal ikkala to'plamga ham tushsa, qayta yuklash sifatida ishlanadi.
- Oralash xonalarda qulfisiz so'rov: `ShutdownFlag` bitta baytli atom holat orqali to'xtatilganligi va aniq `SignalKind` ni yozib boradi, `ReloadFlag` esa monoton o'suvchi avlod orqali bir nechta xonaga har bir o'z kursori bilan qayta yuklashni mustaqil tekshirish imkonini beradi.
- Sinxron himoya orqali raqobat holati oldi olinadi: orqa tomonli kuzatuv vazifa yaratilishidan oldin yoqiladi; agar joriy o‘zaktiruvchida `hio_exec` ijrochisi ishlamagan bo‘lsa, desriptor darhol chiqariladi va `SignalError::NoRuntime` qaytariladi.

## Fayllar tuzilishi

| Fayl                | Mazmun                                                                              |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Paket darajasidagi umumiy tavsif va ochiq simvollarni eksport qilish.              |
| `src/error.rs`      | `SignalError` xatoliklar ta'rifi va `io::Error` ga o'tkazish.                     |
| `src/signal.rs`     | Doimiy signal oqimi `Signal`, bir martalik async kutish va birlik nazorat oqimi `Control`. |
| `src/flag.rs`       | To'xtatish bayrogi `ShutdownFlag`, qayta yuklash avlozi `ReloadFlag`, vazifa garsi `SignalWatch` va callback kuzatuvi. |
| `src/chan.rs`       | `chan` xususiyati doirasidagi kanal ko‘pragi; signallarni `hio_chan` oqimiga yetkazadi.                              |
| `examples/watch.rs` | Simulyatsion backendda birlik nazorat oqimi, qayta yuklash avlozi so'rovi va to'xtatish bayrog'i demo. |

## Foydalanish va interfeys

```rust
//! Aniq simulyatsion backendda birlik xizmat nazorat oqimini ishga tushirish: bitta [`Control`] handle orqali qayta yuklash va to'xtatish hodisalarini taqsimlash,
//! [`ReloadFlag`] oralash xonalarda qayta yuklash avlozini kuzatish, [`ShutdownFlag`] orqali to'xtatish signalini yozish.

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

/// So'rov xonasining qayta yuklash signalini kutish uchun vaqt o'tish chegarasi.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Ikkala bayrok ham umuman olinadigan atom holat hisoblanadi; ish xonalari mustaqil kursor orqali qayta yuklash avlozini so'rashlari mumkin, ijrochi esa
  // kuzatish handle ni saqlab boradi; xonani ishga tushirishdan oldin boshlang'ich avlodni o'qish kerak, bu xona kech ishga tushganda birinchi qayta yuklashni o'tkazib yubormasligi uchun.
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

  // Bitta nazorat handle ikki turdagi signalni bir vaqtda ishlaydi: qayta yuklash kelganda ishlashni davom ettirish, to'xtatish kelganda chiqish.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signal ro'yxatdan olish birinchi await dan oldin sinxron tarzda bajariladi; qaytarilgandan keyin darhol kelgan signalni backend navbatga qo'yadi va yo'qolishiga yo'l bermaydi.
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

  // Signalni birma-bir kiritish va ikkita kirish orasida ijrochini harakatga keltirish, har bir yetkazib berish alohida kuzatilib turishini ta'minlash.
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

Demo aniq simulyatsion backendda ishlaydi, chiqariladigan matn ko'rinishi `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` — so'rov xonasida kuzatilgan avlod; ikkinchi qayta yuklashni ko'rish uchun uzoqroq kutish kerak, shuning uchun qiymat `Some(1)` yoki `Some(2)` bo'lishi mumkin.

## Interfeys

### Doimiy signal oqimi

`Signal<D>` quyidagilarni taqdim etadi: `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` va `close`.

- `open` to'plamning bo'sh emasligini va barcha signalning joriy backend tomonidan qo'llab-quvvatlanishini qat'iy tekshiradi, aks holda mos ravishda `SignalError::EmptySet` yoki `SignalError::Unsupported` qaytaradi.
- `open_supported` so'ralgan to'plam va backend imkoniyatlarining kesishmasini hisoblaydi; kesishma bo'sh bo'lsa `SignalError::Unsupported` qaytariladi; `shutdown` — `SignalSet::TERM` ga, `shutdown_all` — `SignalSet::SHUTDOWN` ga, `reload` — `SignalSet::RELOAD` ga mos keladi.

### Bir martalik async kutish

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` va `reload` bitta `await` davomida handle ni qurollaydi va qaytarish yoki bekor qilishda chetlashtiradi. `wait_any` kiritilgan to'plamni qat'iy tekshiradi, qolgan qulay funksiyalar esa joriy platforma tomonidan qo'llab-quvvatlanadigan qism to'plamini avtomatik saralaydi.

### Birlik xizmat nazorat oqimi

`Control<D>` bitta qayta yuklash to'plami va bitta to'xtatish to'plamini bir xil kuzatish handle ga birlashtiradi.

- `open` defolt kombinatsiyasidan foydalanadi: to'xtatish uchun `SignalSet::SHUTDOWN`, qayta yuklash uchun `SignalSet::RELOAD`.
- `with_set` o'zlashtirilgan ikki to'plamni qabul qiladi; birlashma bo'sh bo'lsa `SignalError::EmptySet`, backend bittasini ham qo'llab-quvvatlamasa `SignalError::Unsupported` qaytariladi.
- `set` haqiqatan qurollangan signal to'plamini qaytaradi.
- `recv` keyingi hodisani kutadi va `ControlEvent::Reload` yoki `ControlEvent::Shutdown(SignalKind)` ni qaytaradi. To'plamlar kesishganda shu signal `Reload` sifatida ishlanadi, shuning uchun o'zlashtirilgan to'plamlar kesishtirilmagani maqul, aks holda to'xtatish signali qayta yuklashga pastlashtiriladi.
- `recv` `&mut self` ni oladi; bir xil desriptordan bir vaqtda ikkita await boshlash mumkin emas. Haydovchi faqat bitta uyg‘otish registratorini ro‘yxatga oladi degan shartnomani tur tizimi kafolatlaydi.
- `close` kuzatish handle ni chetlashtiradi.

### Oralash xonalarda to'xtatish va qayta yuklash bayroqlari

`ShutdownFlag` `new`, `hit`, `kind`, `set`, `set_kind`, `reset` funksiyalarini, shuningdek joriy ijrochiga bog‘langan `watch`, `watch_shutdown` va `watch_shutdown_all` funksiyalarini taqdim etadi.

`ReloadFlag` monoton avlod hisoblagichi bo'lib, `new`, `epoch`, `trigger`, `changed`, `watch` va `watch_set` ni taqdim etadi. `changed(&mut seen)` avlod sur'atlanganda kursori yangilanadi va `true` qaytaradi; bir nechta xona har biri o'z kursoriga ega bo'lib bitta qayta yuklashni mustaqil kuzatishlari mumkin, ikki so'rov orasida kelib tushgan bir nechta qayta yuklash bitta kuzatuvga birlashtiriladi, ammo avlod qiymati yo'qolmaydi.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` va `watch_control_with` funksiyalari `SignalWatch` ni qaytaradi. `watch_control_with` `ControlEvent` bo‘yicha callback ishlaydi va `Control` ni sinxron ravishda yoqib, voqealarni birma-bir uzatishga teng. `SignalWatch` destriksiyalanishda vazifani ajratib, kuzatuvni faol saqlaydi; shuningdek, `cancel`, `abort` yoki `is_finished` orqali himoyani bekor qilish va holatni so‘rash mumkin.

### Kanal ko‘prigi

`chan` xususiyati yoqilgach, signallarni `hio_chan` asinxron oqimiga uzatish mumkin bo‘ladi.

- `watch_to_chan` signallar to‘plamini yoqadi va har bir `SignalKind` ni chaqiruvchi tomon taqdim etgan `MAsyncTx` ga yozadi.
- `watch_chan` `SignalKindChan` ni, ya’ni `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)` ni qaytaradi.
- `watch_control_chan` `ControlChan` ni, ya’ni `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)` ni qaytaradi.
- `watch_shutdown_close` va `watch_shutdown_all_close` bir vaqtda kuzatuv desriptorini hamda kanal yopilish desriptorini qaytaradi; ular to‘xtatish paytida quyi oqimlarga xabar berish uchun ishlatiladi. Birinchi yetkazib berish, orqa tomondagi xato yoki kuzatuvni bekor qilish/uzish yopilish xabarini tarqatadi.

Qabul qiluvchi tomondagi barcha desriptorlar chiqarilgach yoki `SignalWatch::cancel`/`abort` chaqirilgach, uzatish vazifasi keyingi yetkazib berishda tugaydi.

### Xatoliklar

`SignalError` to‘rt xil holatni ajratadi: `Io` quyi darajadagi tizim xatolarini shaffof uzatadi, `EmptySet` bo‘sh signallar to‘plamini bildiradi, `Unsupported` orqa tomon so‘ralgan signallarni qo‘llab-quvvatlamasligini bildiradi, `NoRuntime` esa joriy o‘zaktiruvchining `hio_exec` ijro kontekstiga kirib kemasligini bildiradi; shuningdek, `From<SignalError> for io::Error` amalga oshirilgan.

## Ishlash samaradorligini baholash tafsilotlari

${ ./bench/detail.md }
