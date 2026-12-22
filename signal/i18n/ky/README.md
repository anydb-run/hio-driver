# hio_signal

hio — платформалар аралык процесс сигналдарын көзөмөлдөө, ысык кайра жүктөө жана жайлуу өчүрүү китепканасы.

Түпкү деңгээлде ар башка операциялык системалар `hio_trait::SignalDriver` аркылуу сыртка бирдиктүү сигнал келишимин сунуштайт. Ошонун негизинде `hio_signal` платформалык айырмачылыктарды жашырып, туруктуу көп сигнал агымын, бир жолку асинхрондуу күтүүнү, бирдиктүү кызматты башкаруу агымы `Control`ду, потоктор аралык кулпусуз кайра жүктөө жана өчүрүү белгилерин, ошондой эле синхрондуу коргоо менен жабдылган колдонуу-белги көзөмөлдөөнү камсыздайт.

Кайра жүктүү жана өчүрүү шарт деңгээлинде өз ара жоктоочу эки сигнал жыйындысы: Unix `SIGHUP` менен кайра жүктөйт, Windows консоль жабуу окуясы менен өчүрөт. Ошондуктан сактагыч процесс терезе жабууну ысык кайра жүктүү деп туура эмес аныктабайт, ыдыраган байланышты өчүрүү деп да карабайт.

`watch_with`, `ShutdownFlag::watch` же `ReloadFlag::watch` чакырылганда, кайтарылганга чейин OS сигнал процесстөрүн каттоо синхрондуу аяктайт. Сигнал кайтарылгандан дароо келсе да, бек-энд аны дескриптор кезегине коёт, ошондуктан асинхрондуу милдеттин биринчи диспетчерлениши мурунку аралыкта жоголбойт.

## Өндүрүмдүүлүктү баалоо

${ ./bench.md }

## Негизги өзгөчөлүктөр

- Платформага көз каранды шарттуу компиляция жок: код `SignalDriver` жана `SignalSet` боюнча бирдиктүү түрдө жазылат; `hio_chan` каналдык көпүрөсүн `chan` өзгөчөлүгү гана башкарат (дефолтто өчүрүлгөн).
- Үзгүлтүксүз күтүүдө сигнал жоготулбайт: `Signal` жашоо циклинде жазылган сигналдарды бекип турат, эки `recv` ортосунда келген окуя кийинки күтүүдө дароо кайтарылат.
- Бирдиктүү башкаруу агымы: `Control` бир `recv` менен бир убакта кайра жүктүү жана өчүрүү сигналдарын кабыл алып, сигнал категориясы боюнча `ControlEvent` катары чечмелейт; бир сигнал эки жыйындыга тең кирсе, ал кайра жүктүү катары каралат.
- Потоктор аралык lock-free поллинг: `ShutdownFlag` бир байт атомдук абал менен өчүрүү болгон же болбогонун жана конкреттүү `SignalKind`ди эске тутат, `ReloadFlag` болсо монотондуу өсүүчү epoch аркылуу бир нече потоктун ар бири өзүнүн курсор менен кайра жүктүүнү текшерүүсүн камсыз кылат.
- Синхрондуу коргоо менен атаандашуу жагдайларынан сактоо: арткы жагындагы көзөмөлдөө тапшырма бөлүнүп чыкканга чейин иштетилет; эгер азыркы поток `hio_exec` аткаруучусун иштетпесе, колдонуу укугу дароо бошотулуп, `SignalError::NoRuntime` кайтарылат.

## Файлдар жайгашуусу

| Файл                | Мазмуну                                                                               |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Пакет деңгээлиндеги жалпы маалымат жана ачык символдорду экспорттоо.                 |
| `src/error.rs`      | `SignalError` ката аныктамасы жана `io::Error` айырмалоосу.                       |
| `src/signal.rs`     | Туруктуу сигнал агымы `Signal`, бир жолку асинхрондуу күтүү жана бирдиктүү башкаруу агымы `Control`. |
| `src/flag.rs`       | Өчүрүү белгиси `ShutdownFlag`, кайра жүктүү epoch `ReloadFlag`, милдет коргоочу `SignalWatch` жана callback угуучулар. |
| `src/chan.rs`       | `chan` өзгөчөлүгүндөгү каналдык көпүрө; сигналдарды `hio_chan` агымына өткөрөт.                              |
| `examples/watch.rs` | Моделдөөчү бек-эндте бирдиктүү башкаруу агымы, кайра жүктүү epoch поллинги жана өчүрүү белгисин көрсөтүүчү демонстрация. |

## Колдонуу жана интерфейс

```rust
//! Анык модельдөөчү бек-эндте бирдиктүү кызмат башкаруу агымын иштетүү: бир [`Control`] дескриптору менен кайра жүктүү жана өчүрүү окуяларын бөлүп берүү,
//! [`ReloadFlag`] менен потоктор аралык кайра жүктүү epoch'unу жазуу, [`ShutdownFlag`] менен өчүрүү сигналдарын эске тутуу.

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

/// Поллинг потогу кайра жүктүү сигналдарын күтүүчү timeout чегин.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Эки белги тең орток атомдук абал; иш потогу өз алдынча курсор менен кайра жүктүү epoch'unу поллингилей алат, аткаруучу угуучу
  // дескрипторду сактап турат; потокту баштоодон мурун баштапкы epoch'unун окуу, поток кеч башталганда биринчи кайра жүктүүнү жоготпоо үчүн.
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

  // Бир башкаруу дескриптору эки түрлүү сигналды бир убакта иштетет: кайра жүктүү алса иштөөнү улантат, өчүрүү алса чыгат.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Сигнал каттоосу биринчи await мурун синхрондуу аяктайт, кайтарылгандан дароо келген сигналдар бек-энд тарабынан кезекке коюлуп жоготулбайт.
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

  // Сигналдарды бирден киргизип, эки киргизүү ортосунда аткаруучуну иштетүү, ар бир жеткириши жеке байкалганын камсыз кылуу.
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

Демонстрация анык модельдөөчү бек-эндте иштейт, чыгышы мындай түрдө болот: `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`." `polled` — поллинг потогу байкаган epoch, узунураак күтсө экинчи кайра жүктүү көрүнөт, ошондуктан `Some(1)` же `Some(2)` болушу мүмкүн.

## Интерфейс

### Туруктуу сигнал агымы

`Signal<D>` `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` жана `close` берет.

- `open` жыйындынын бош эмес экенин жана бардык сигналдардын азыркы бек-энд колдоруу мүмкүнчүлүгүндө экенин так текшерет, жок болсо `SignalError::EmptySet` же `SignalError::Unsupported` кайтарат.
- `open_supported` суралган жыйындыны бек-энд мүмкүнчүлүгү менен кесилтат, кесилиш бош болсо `SignalError::Unsupported` кайтарат; `shutdown` `SignalSet::TERM`ке, `shutdown_all` `SignalSet::SHUTDOWN`ке, `reload` `SignalSet::RELOAD`ке туура келет.

### Бир жолку асинхрондуу күтүү

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` жана `reload` бир `await` учурунда дескрипторду даярдап, кайтарууда же болтурганда бошотот. `wait_any` киргизүү жыйындысын так текшерет, калган ыңгайлуу функциялар азыркы платформа колдонгон кичине жыйындыга автоматтык фильтрациялайт.

### Бирдиктүү кызмат башкаруу агымы

`Control<D>` бир кайра жүктүү жыйындысын жана бир өчүрүү жыйындысын ошол эле угуучу дескрипторго бириктирет.

- `open` жок дегенде комбинацияны колдонот: `SignalSet::SHUTDOWN` өчүрүү үчүн, `SignalSet::RELOAD` кайра жүктүү үчүн.
- `with_set` өзүнчө эки жыйындыны кабыл алат; бириктирилген жыйындысы бош болсо `SignalError::EmptySet`, бек-энд эч бирин колдосуң келбесе `SignalError::Unsupported` кайтарат.
- `set` чын даярдалган сигнал жыйындысын кайтарат.
- `recv` кийинки окуяны күтүп, `ControlEvent::Reload` же `ControlEvent::Shutdown(SignalKind)` кайтарат. Жыйындылар кесилишсе, ошол сигнал `Reload` катары каралат, ошондуктан өз жыйындылары кесилишпей калышы керек, эгер кесилишсе өчүрүү сигналы кайра жүктүүгө түшүрүлөт.
- `recv` `&mut self` алат, ошондуктан бир эле колдонуу укугу менен эки `await`ти бир убакта баштоого болбойт; драйвердин бир гана ойготкучту каттоо келишимин типтик система камсыздайт.
- `close` угуучу дескрипторду бошотот.

### Потоктор аралык өчүрүү жана кайра жүктүү белгилери

`ShutdownFlag` `new`, `hit`, `kind`, `set`, `set_kind`, `reset` ыкмаларын, ошондой эле азыркы аткаруучуга байланышкан `watch`, `watch_shutdown`, `watch_shutdown_all` ыкмаларын сунуштайт.

`ReloadFlag` монотондуу epoch эсептегичи, `new`, `epoch`, `trigger`, `changed`, `watch` жана `watch_set` берет. `changed(&mut seen)` epoch алгандык сайын курсорду жаңылап `true` кайтарат; бир нече поток өз курсорлору менен бир эле кайра жүктүүнү көз карандысыз байкай алат, эки поллинг ортосунда келген бир нече кайра жүктүү бир байкоого бириктирилет, бирок epoch мааниси жоголбойт.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` жана `watch_control_with` ыкмалары `SignalWatch` кайтарат. `watch_control_with` `ControlEvent` боюнча колдонуу-белги жасайт жана `Control`ду синхрондуу ачып, андан кийин окуяларды бирден өткөрүүгө барабар. `SignalWatch` жок кылынганда тапшырма бөлүнүп чыгат, бирок көзөмөлдөө жарактуу бойдон калат; ошондой эле `cancel`, `abort` же `is_finished` аркылуу көзөмөлдөөнү өз алдынча токтотуп, абалын текшерүүгө болот.

### Каналдык көпүрө

`chan` өзгөчөлүгү иштетилгенден кийин сигналдарды `hio_chan` асинхрондуу агымына өткөрүүгө болот.

- `watch_to_chan` сигналдар жыйындысын ачып, ар бир `SignalKind`ти чакыруучу тарап берген `MAsyncTx`ке жазат.
- `watch_chan` `SignalKindChan`ди, башкача айтканда `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)` комбинациясын кайтарат.
- `watch_control_chan` `ControlChan`ди, башкача айтканда `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)` комбинациясын кайтарат.
- `watch_shutdown_close` жана `watch_shutdown_all_close` көзөмөлдөө колдонуу укугун жана каналды жабуу колдонуу укугун бир убакта кайтарат; бул өчүрүү учурунда төмөнкү агымдарга билдирүү берүү үчүн керек. Биринчи жеткирүүдө, арткы жагындагы катада же көзөмөлдөө токтотулганда/бүтүрүлгөндө жабылуу билдирүүсү таратылат.

Кабыл алуучу тарап бардык колдонуу укуктарын бошоткондон же `SignalWatch::cancel`/`abort` ыкмаларын чакыргандан кийин, кийинки жеткирүүдө өткөрүү тапшырмасы аяктайт.

### Ката

`SignalError` төрт түрдүү абалды айырмалайт: `Io` түпкү системалык каталарды тунук түрдө өткөрөт, `EmptySet` сигналдардын бош жыйындысын билдирет, `Unsupported` арткы жагында талап кылынган сигнал колдоого алынбай турганын билдирет, ал эми `NoRuntime` азыркы поток `hio_exec` аткаруу контекстине кирбегенин билдирет; ошондой эле `From<SignalError> for io::Error` ишке ашырылган.

## Өндүрүмдүүлүктү баалоонун чоо-жайы

${ ./bench/detail.md }
