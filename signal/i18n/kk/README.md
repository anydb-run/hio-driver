# hio_signal

hio-ның кросс-платформалы процестік сигналдарды бақылау, жылы қайта жүктеу және жүйелі тоқтау кітапханасы.

Төменгі деңгейдегі әртүрлі операциялық жүйелер `hio_trait::SignalDriver` арқылы сыртқа бірыңғай сигнал келісімшартын ұсынады. Осы негізінде `hio_signal` платформалық айырмашылықтарды жасырып, тұрақты көпсигнал ағынын, бірреттік асинхронды күтуді, бірыңғай қызмет басқару ағынын `Control`, тораптар аралық құлыпсыз қайта жүктеу және тоқтау белгілерін, сондай-ақ синхронды қорғалған қайтарымды бақылауды ұсынады.

Қайта жүктеу мен тоқтау келісім деңгейінде екі өзара қайшы сигнал жиыны: Unix `SIGHUP` арқылы қайта жүктеуді, Windows консоль жабу оқиғасын тоқтау ретінде пайдаланады. Дәл осылай демондар жаю терезесін ыстық қайта жүктеу деп қате анықтамайды, ілмек үзілуді де тоқтау деп қате анықтамайды.

`watch_with`, `ShutdownFlag::watch` немесе `ReloadFlag::watch` шақырған кезде ОС сигнал өңдегішінің тіркелуі қайтарудан бұрын синхронды түрде аяқталады. Сигнал қайтарудан кейін бірден жетсе, ол да артқы жағы арқылы сөйлеу сәуіне кезекке қойылып, асинхрон тапсырманың бірінші жоспарлануы алдындағы терезеде жоғалмайды.

## Өнімділікті бағалау

${ ./bench.md }

## Негізгі ерекшеліктер

- Платформаға тәуелсіз шартты компиляция: код `SignalDriver` және `SignalSet` негізінде бірыңғай түрде жазылады; тек `chan` сипаттамасы (дефолтты түрде өшірілген) `hio_chan` арна көпірін басқарады.
- Үздіксіз күтуде сигнал жоғалмайды: `Signal` өмірлік циклда жазылған сигналдарды үздіксіз сақтайды, екі `recv` арасында келген оқиғалар келесі күтуде бірден қайтарылады.
- Бірыңғай бақылау ағыны: `Control` бір `recv` арқылы қайта жүктеу мен тоқтау сигналдарын бір мезгілде қабылдайды, сигнал түрі бойынша `ControlEvent` ретінде талданады; бір сигнал екі жиынға да түссе, қайта жүктеу ретінде өңделеді.
- Тізбектер арасында қалтасыз сұрыптау: `ShutdownFlag` бір байттық атомдық күймен тоқтау фактісі мен нақты `SignalKind`-ті жазып, `ReloadFlag` монотон арта отан ұрпақтарын пайдаланып, бірнеше тізбектер тәуелсіз жедел белгіні қайта жүктеуді тексеру үшін сақтайды.
- Синхронды қорғау арқылы жарыс жағдайларын болдырмау: артқы жақ бақылауы тапсырма жасалғанға дейін іске қосылады; егер ағымдағы торапта `hio_exec` орындаушысы істемесе, дескриптор дереу босатылып, `SignalError::NoRuntime` қайтарылады.

## Файлдар құрылымы

| Файл                | Мазмұны                                                                             |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Пакет деңгейіндегі қорытынды және ашық символдарды экспорттау.                       |
| `src/error.rs`      | `SignalError` қатесін анықтау және `io::Error`-ге айналдыру.                        |
| `src/signal.rs`     | Тұрақты сигнал ағыны `Signal`, бір реттік асинхрон күту және бірыңғай бақылау ағыны `Control`. |
| `src/flag.rs`       | Тоқтау белгісі `ShutdownFlag`, қайта жүктеу ұрпағы `ReloadFlag`, тапсырма орайы `SignalWatch` және кері байланыс бақылауы. |
| `src/chan.rs`       | `chan` сипаттамасы кезіндегі арна көпірі сигналдарды `hio_chan` ағынына жеткізеді.                              |
| `examples/watch.rs` | Симуляциялық артқы жақта бірыңғай бақылау ағынын, қайта жүктеу ұрпағын сұрыптау мен тоқтау белгісін іске қосу демо. |

## Қолдану және интерфейс

```rust
//! ! Анықталған симуляциялық артқы жақта бірыңғай қызмет бақылау ағынын іске қосу: бір [`Control`] сөйлеу арқылы қайта жүктеу мен тоқтау оқиғаларын бөлу,
//! ! [`ReloadFlag`] арқылы тізбектер арасында қайта жүктеу ұрпағын бақылау, [`ShutdownFlag`] арқылы тоқтау сигналдарын жазу.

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

/// Сұрыптау тізбегінің қайта жүктеу сигналын күту уақытының шекті мөлшері.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Екі белгі де ортақ атомдық күй, жұмыс тізбегі тәуелсіз жедел белгі арқылы қайта жүктеу ұрпағын сұрыптауы мүмкін, іске қосқыш әлі де
  // бақылау сөйлеуін ұстайды; тізбекті іске қосар алдында бастапқы ұрпақты оқу, тізбек кеш іске қосылғанда бірінші қайта жүктеуді жібермеу үшін.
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

  // Бір бақылау сөйлеуі екі түрлі сигналды бір мезгілде өңдейді: қайта жүктеу келсе жалғастырады, тоқтау келсе шығады.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Сигналдар тіркелуі алғашқы await-тан бұрын синхронды түрде аяқталады, қайтарудан кейін бірден келген сигналдар артқы жағы арқылы кезекке қойылып жоғалмайды.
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

  // Сигналдарды біреуін біреуді енгізіп, екі енгізу арасында іске қосқышты айналдырады, әр жеткізуді жеке бақылау үшін.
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

Демо анықталған симуляциялық артқы жақта іске қосылады, шығу нәтижесі `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` түрінде болады. `polled` — сұрыптау тізбегі байқаған ұрпақ, ұзағырақ күтсе екінші қайта жүктеуді көреді, сондықтан `Some(1)` немесе `Some(2)` болуы мүмкін.

## Интерфейс

### Тұрақты сигнал ағыны

`Signal<D>` `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` және `close` ұсынады.

- `open` жиынның бос емес екенін және барлық сигналдар ағымдағы артқы жақпен қолдаулатындығын қатаң тексереді, соның орнына `SignalError::EmptySet` немесе `SignalError::Unsupported` қайтарады.
- `open_supported` сұраныс жиыны мен артқы жақ мүмкіндіктерін қиылыстырады, қиылыс бос болса `SignalError::Unsupported` қайтарады; `shutdown` → `SignalSet::TERM`, `shutdown_all` → `SignalSet::SHUTDOWN`, `reload` → `SignalSet::RELOAD`.

### Бір реттік асинхрон күту

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` және `reload` бір `await` кезінде сөйлеуді қаруландырып, қайтару немесе тыйым салу кезінде босатады. `wait_any` кіріс жиынын қатаң тексереді, қалған ыңғайлы функциялар ағымдағы платформада қолдаулатын жиынтығын автоматты түрде бөліп шығарады.

### Бірыңғай қызмет бақылау ағыны

`Control<D>` қайта жүктеу жиыны мен тоқтау жиынын бір бақылау сөйлеуіне біріктіреді.

- `open` әдепкі комбинацияны пайдаланады: `SignalSet::SHUTDOWN` — тоқтау, `SignalSet::RELOAD` — қайта жүктеу.
- `with_set` қолданылушы екі жиынды қабылдайды; бірігу бос болса `SignalError::EmptySet` қайтарады, артқы жақ ешқайсысын қолдамауы мүмкін болса `SignalError::Unsupported` қайтарады.
- `set` нақты қаруланған сигнал жиынын қайтарады.
- `recv` келесі оқиғаны күтіп, `ControlEvent::Reload` немесе `ControlEvent::Shutdown(SignalKind)` қайтарады. Жиындарда қиылыс болса, ол сигнал `Reload` ретінде өңделеді, сондықтан қолданылушы жиындар өзара қиылыспайтын болуы керек, әйтпесе тоқтау сигналы қайта жүктеуге төмендетіледі.
- `recv` әдісі `&mut self` алады, сондықтан бір дескриптордан бір уақытта екі await бастауға болмайды; драйвердің тек бір ояту құралын тіркеу келісімшартын тип жүйесі кепілдік етеді.
- `close` бақылау сөйлеуін босатады.

### Тізбектер арасындағы тоқтау мен қайта жүктеу белгілері

`ShutdownFlag` `new`, `hit`, `kind`, `set`, `set_kind`, `reset` әдістерін, сондай-ақ ағымдағы орындаушымен байланысқан `watch`, `watch_shutdown` және `watch_shutdown_all` әдістерін ұсынады.

`ReloadFlag` — монотон ұрпақ санаушы, `new`, `epoch`, `trigger`, `changed`, `watch` және `watch_set` ұсынады. `changed(&mut seen)` ұрпақ алға жылғанда жедел белгіні жаңартып `true` қайтарады; бірнеше тізбектер жедел белгіні өздері ұстап, бір қайта жүктеуді тәуелсіз бақылауы мүмкін, екі сұрыптау арасында келген бірнеше қайта жүктеу бір бақылауға біріктіріледі, бірақ ұрпақ мәні жоғалмайды.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` және `watch_control_with` әдістері `SignalWatch` қайтарады. `watch_control_with` `ControlEvent` бойынша қайтарымды шақырады және бұл `Control`-ды синхронды түрде ашып, оқиғаларды бірінен соң бірі жөнелтуге балама. `SignalWatch` жойылғанда тапсырма ажыратылады, ал бақылау қуатты сақтайды; сондай-ақ `cancel`, `abort` немесе `is_finished` арқылы бақылауды белсенді түрде тоқтатуға және күйін тексеруге болады.

### Арна көпірі

`chan` сипаттамасы қосылғаннан кейін сигналдарды `hio_chan` асинхронды ағынына жөнелтуге болады.

- `watch_to_chan` сигналдар жиынын ашып, әрбір `SignalKind`-ті шақырушы ұсынған `MAsyncTx`-ке жазады.
- `watch_chan` `SignalKindChan` қайтарады, яғни `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` `ControlChan` қайтарады, яғни `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` және `watch_shutdown_all_close` бір уақытта бақылау дескрипторы мен арнаны жабу дескрипторын қайтарады; олар тоқтау кезінде төменгі буынға хабарлау үшін қажет. Алғашқы жеткізу, артқы жақ қатесі немесе бақылауды тоқтату/бас тарту кезінде жабу сигналы таратылады.

Қабылдаушы жақ барлық ресурстарды босатқан немесе `SignalWatch::cancel`/`abort` әдістерін шақырғаннан кейін, келесі жеткізу кезінде жөнелту тапсырмасы аяқталады.

### Қателер

`SignalError` төрт күйді ажыратады: `Io` төменгі деңгейдегі жүйелік қателерді ашық түрде жөнелтеді, `EmptySet` бос сигналдар жиынын білдіреді, `Unsupported` артқы жақтың сұралған сигналды қолдамайтынын көрсетеді, ал `NoRuntime` ағымдағы тораптың `hio_exec` орындау контексіне кірмегенін білдіреді; сонымен қатар `From<SignalError> for io::Error` жүзеге асырылған.

## Өнімділікті бағалау егжей-тегжейлері

${ ./bench/detail.md }
