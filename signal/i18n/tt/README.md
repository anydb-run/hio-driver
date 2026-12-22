# hio_signal

hio — платформаара процесс сигналларын күзәтү, җылы яңарту һәм тәртипле туктату китапханәсе.

Төп катламда төрле операция системалары `hio_trait::SignalDriver` аша тышкы дөньяга бердәм сигнал килешүе тәкъдим итә. Шуның нигезендә `hio_signal` платформа аермаларын яшереп, сакланучы күп сигнал агымын, бер тапкыр асинхрон көтүне, бердәм хезмәт идарәсе агымы `Control`-ны, потокаралык бикетсез яңарту һәм туктату билгеләрен, шулай ук синхрон коралландырылган кире элемтә күзәтүен тәэмин итә.

Яңарту һәм ябу шарт катламында ике аерым сигнал җыелмасы: Unix `SIGHUP` белән яңарта, Windows консоль ябу вакыйгасы белән яба. Шуңа күрә демон тәрмәк ябуны тиз яңарту дип ялгыш аңлама, җилгән сигналы ябу дип ялгыш аңлама.

`watch_with`, `ShutdownFlag::watch` яки `ReloadFlag::watch` чакырда, системаның сигнал җитештерүчесе укытуы синхрон рәвештә башларады. Сигнал кайту аннан соң бирәк килсә дә, арткы өлеш аны җитештерү талпынуга җибәрә, асинхрон эш беренче планлаштыру чартында югалмый.

## Җитештерүчәнлекне бәяләү

${ ./bench.md }

## Төп үзенчәлекләр

- Платформага бәйле шартлы компиляция юк: код `SignalDriver` һәм `SignalSet` өчен бердәм рәвештә языла; `hio_chan` канал күпере генә `chan` үзенчәлеге (дәүләт буенча ябык) белән идарә ителә.
- Арасыз көтү сигнал югалтмый: `Signal` тормыш вакытында алынган сигналларны даими тота, ике `recv` арасында килгән вакыйгалар киләсе көтүдә бирәк кайтыр.
- Бердәм идарә агымы: `Control` бер `recv` белән яңарту һәм ябу сигналларын бергә кабыла, сигнал төре буенча `ControlEvent` аңлата; бер сигнал ике җыелмада да булса яңарту буларак эшкә ала.
- Потоклар арасы тәнәфессез тикшерү: `ShutdownFlag` ябылган-ябылмаганны һәм конкрет `SignalKind`ны бер битлек атомар халәт белән тота, `ReloadFlag` үсә торган буын номерыннан файдаланып күп потоклар аермалы курсорлар белән яңартуны тикшерә.
- Синхрон коралландыру ярышуны булдырмый: арткы күзәтү биремнәр барлыкка килгәнче ачыла; әгәр хәзерге потокта `hio_exec` башкаручысы эшләмәсә, дескриптор шунда ук иреккә чыгарыла һәм `SignalError::NoRuntime` кайтарыла.

## Файл урнашуы

| Файл | Эчтәлек |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs` | Пакет турында гомуми мәгълумат һәм җитди символлар чыгару. |
| `src/error.rs` | `SignalError` хата билгеләү һәм `io::Error` күчерү. |
| `src/signal.rs` | Даимлы сигнал агымы `Signal`, бер мәртәбәлек асинхрон көтү һәм бердәм идарә агымы `Control`. |
| `src/flag.rs` | Ябу тамгасы `ShutdownFlag`, яңарту буыны `ReloadFlag`, эш саклагыч `SignalWatch` һәм callback-күзәтүчеләр. |
| `src/chan.rs`       | `chan` үзенчәлеге астындагы канал күпере, сигналларны `hio_chan` агымы итеп тапшыра.                              |
| `examples/watch.rs` | Тикшерү арткы өлешендә бердәм идарә агымы, яңарту буыны тикшерү һәм ябу тамгасын көзгүләү. |

## Куллану һәм интерфейс

```rust
//! Тикшерү арткы өлешендә бердәм хезмәт идарә агымын эшләтү: бер [`Control`] җитештерүчесе аша яңарту һәм ябу вакыйгаларын таратырга,
//! [`ReloadFlag`] белән потоклар арасы яңарту буенын күзәтергә, [`ShutdownFlag`] белән ябу сигналын теркәргә.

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

/// Яңарту сигналын көтүче поток тикшерүчәсенең көтү чиге.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Ике тамга да уртак атомар халәт, эш потоклары аермалы курсорлар белән яңарту буены тикшереркә, үтәргеч
  // җитештерүчеләрне тотар; потокларны башлаудан алда беренче буын номерын укырга, поток соң башлауса беренче яңартуны югалтмас өчен.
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

  // Бер идарә җитештерүчесе ике төр сигналы бергә эшкә ала: яңарту килсә эшли торуга ясар, ябу килсә чыгар.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Сигнал укытасы беренче await алда синхрон рәвештә башлана, кайтудан соң бирәк килгән сигналлар арткы өлеш талпынуга җибәрелә һәм югалмый.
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

  // Сигналларны бер-бер итеп кертү һәм ике кертү арасында үтәргечне этерү, һәр тапшыруны аермалы күзәтәргә.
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

Көзгү тикшерү арткы өлешендә эшли, чыгару `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` кебек күренә. `polled` - тикшерүче поток аңлаган буын, тапшыруны көтү озынрак булса икенче яңартуны күрер, шуңа `Some(1)` яки `Some(2)` булырга мөмкин.

## Интерфейс

### Даимлы сигнал агымы

`Signal<D>` `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` һәм `close` тәкъдим итә.

- `open` җыелма буш түгеллеген һәм барлык сигналларның бу арткы өлештә этәрелүен гадәти тикшерә, аңсыз аермалы `SignalError::EmptySet` яки `SignalError::Unsupported` кайтарыла.
- `open_supported` соравы җыелмасын арткы өлеш мөмкинлекләре белән кисерә, кисерү буш булса `SignalError::Unsupported` кайтарыла; `shutdown` - `SignalSet::TERM`, `shutdown_all` - `SignalSet::SHUTDOWN`, `reload` - `SignalSet::RELOAD` тәэмин итә.

### Бер мәртәбәлек асинхрон көтү

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` һәм `reload` бер `await` вакытында җитештерүчеләрне укыта һәм кайту яки юклау вакытында җибәрә. `wait_any` кертү җыелмасын гадәти тикшерә, калган уңайлы функцияләр автомат рәвештә бу платформаның этәрә торган аермасына чистарта.

### Бердәм хезмәт идарә агымы

`Control<D>` бер яңарту җыелмасын һәм бер ябу җыелмасын бер җитештерүгә берләштерә.

- `open` гадәти берләшмәне куллана: `SignalSet::SHUTDOWN` ябу өчен, `SignalSet::RELOAD` яңарту өчен.
- `with_set` аерма җыелмаларны кабул итә; кушымтасы буш булса `SignalError::EmptySet`, арткы өлеш берсе дә этәрмәсе `SignalError::Unsupported` кайтарыла.
- `set` чыннан ук укыткан сигнал җыелмасын кайтарыла.
- `recv` киләсе вакыйганы көтә, `ControlEvent::Reload` яки `ControlEvent::Shutdown(SignalKind)` кайтарыла. Җыелмалар кисерү булса сигнал `Reload` буларак эшкә ала, шуңа аерма җыелмалар кисермәве кирәк, аңсыз ябу сигналы яңартуга җыелма.
- `recv` `&mut self` ала, шуңа күрә бер үк дескриптордан берьюлы ике await башлап булмый; драйверның бер генә уятучыны теркәү килешүен тип системасы гарантияли.
- `close` җитештерүчеләрне җибәрә.

### Потоклар арасы ябу һәм яңарту тамгалары

`ShutdownFlag` `new`, `hit`, `kind`, `set`, `set_kind`, `reset` функцияләрен, шулай ук хәзерге башкаручыга бәйләнгән `watch`, `watch_shutdown`, `watch_shutdown_all` функцияләрен тәкъдим итә.

`ReloadFlag` үсә торган буын санлагычы, `new`, `epoch`, `trigger`, `changed`, `watch` һәм `watch_set` тәкъдим итә. `changed(&mut seen)` буын алга киткәндә курсорны яңарта һәм `true` кайтарыла; күп потоклар аермалы курсорлар тотып бер яңартуны аермалы күзәтеркә, ике тикшерү арасында килгән берничә яңарту бер күзәтүгә берләшә, әмма буын кыйммәте югалмый.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` һәм `watch_control_with` `SignalWatch` кайтара. `watch_control_with` `ControlEvent` буенча кире элемтә ясый һәм `Control`-ны синхрон рәвештә ачып, вакыйгаларны берәм-берәм тапшыруга тиң. `SignalWatch` юк ителгәндә бирем аерыла, ә күзәтү гамәлдә кала; шулай ук `cancel`, `abort` яки `is_finished` ярдәмендә күзәтүне актив рәвештә туктатып яки хәлен тикшереп була.

### Канал күпере

`chan` үзенчәлеге кабызылганнан соң сигналларны `hio_chan` асинхрон агымы итеп тапшырып була.

- `watch_to_chan` сигналлар җыелмасын ача һәм һәр `SignalKind`-ны чакыручы тәкъдим иткән `MAsyncTx`-ка яза.
- `watch_chan` `SignalKindChan` кайтара, ягъни `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`
- `watch_control_chan` `ControlChan` кайтара, ягъни `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`
- `watch_shutdown_close`, `watch_shutdown_all_close` берьюлы күзәтү дескрипторын һәм каналны ябу дескрипторын кайтара; алар туктату вакытында түбән агымдагы компонентларга хәбәр итү өчен кулланыла. Беренче тапшыру, арткы системаның хатасы яки күзәтүнең бөтенләй ябылуы/туктатылуы очрагында ябылу хәбәре таратыла.

Кабул итүче як барлык дескрипторларын иреккә чыгарганнан яки `SignalWatch::cancel`/`abort` чакырганнан соң, тапшыру биреме киләсе сигнал тапшырылышында тәмамлана.

### Хаталар

`SignalError` дүрт төрле хәлне аера: `Io` төп системаның хаталарын үтә күренмәле рәвештә тапшыра, `EmptySet` буш сигналлар җыелмасын белдерә, `Unsupported` арткы системаның соралган сигналны хупламавын күрсәтә, ә `NoRuntime` хәзерге потоқтың `hio_exec` башкару контекстына кермәгәнен аңлата; шулай ук `From<SignalError> for io::Error` гамәлдә ителә.

## Җитештерүчәнлекне бәяләү нечкәлекләре

${ ./bench/detail.md }
