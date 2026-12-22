# hio_signal

hio-ի համարհարթակային պրոցեսային ազդանշանների լսարանի, տաք վերբեռնման և քաղաքավարի անջատման գրադարանը։

Տարբեր օպերացիոն համակարգերի հիմնարար մակարդակում `hio_trait::SignalDriver`-ը դրսևորում է ազդանշանների միասնական պայմանագիր։ Դրա հիման վրա `hio_signal`-ը թաքցնում է հարթակային տարբերությունները՝ ապահովելով մնայուն բազմազդանշանային հոսքեր, մեկանգամյա ասինխրոն սպասում, ծառայության միասնական կառավարման հոսք `Control`, թրեդների միջև առանց կողպեքի վերբեռնման և անջատման նշաններ, ինչպես նաև սինխրոն լիցավորված վերադարձի լսարան։

Վերագրոհումը և միջնորոշումը պայմանագրի մակարդակում երկու հակադիր ահազանգային բազմություններ են՝ Unix-ում `SIGHUP`-ը վերագրոհման համար, Windows-ում՝ կոնսոլի փակման իրադարձը միջնորոշման համար։ Հսկիչ (daemon) գործընթացը, հետևաբար, փակման իրադարձը խոճընդարարված չի ընդունի որպես արդյունավետ վերագրոհում, իսկ կապի խափանումը՝ որպես միջնորոշում։

`watch_with` կանչելը, `ShutdownFlag::watch` կամ `ReloadFlag::watch`-ը նախքան վերադարձը համաչափ կատարում է օպերացիոն համակարգի ահազանգային մշակիչների գրանցումը։ Ահազանգը, եթե վերադարձից անմիջապես հասնի, հետին հարթակի կողմից դասավորվում է ձեռքի ուղղաճոշի մեջ և չի կորչում համատեղակայան խնդրանքի առաջին կատարման նախնական պատուհանում։

## Կարգադրությունների գնահատում

${ ./bench.md }

## Հիմնական առանձնահատկություններ

- Առանց հարթակային պայմանական կոմպիլացման. կոդը միասնական կերպով գրվում է `SignalDriver`-ի և `SignalSet`-ի համար, միայն `chan` հատկությունը (ստանդարտորեն անջատված) վերահսկում է `hio_chan` ալիքային կամրջումը։
- Շարունակական ակնկալիք առանց ահազանգի կորուստ. `Signal`-ը կյանքի ընթացքում մշտական բարձրացնում է գրանցված ահազանգները, և երկու `recv` կոչերի միջև հասած իրադարձը հաջորդ ակնկալիքի ժամանակ անմիջապես վերադարձվում է։
- Ընդհանուր վերահսկման հոսք. `Control`-ը մեկ `recv`-ով միաժամանակ ընդունում է վերագրոհման և միջնորոշման ահազանգները և դրանց աշխարհակարգումն է՝ `ControlEvent`: Նույն ահազանգը, երբ միաժամանակ ընկնում է երկու բազմություններում, մշակվում է որպես վերագրոհում։
- Տերեքանի առանց բարդման ցանկացում. `ShutdownFlag`-ը մեկ բայթի ատոմար վիճակով գրանցում է, արդյոք միջնորոշված է և որ `SignalKind`, իսկ `ReloadFlag`-ը մենգի աճող սերունդ է, ինչը թույլ է տալիս շատ հսկիչներ առանձին ցուցիչներով ստուգել վերագրոհումը։
- Սինխրոն լիցավորում մրցակցային վիճակներից պաշտպանվելու համար. հետին լսարանի միացումը կատարվում է առավել վաղ, քան առաջադրանքի ստեղծումը։ Եթե ներկա թրեդում `hio_exec` կատարողը չի գործարկված, ձեռքբերումն անմիջապես ազատվում է և վերադարձվում է `SignalError::NoRuntime`։

## Ֆայլերի կազմակերպում

| Ֆայլ                | Գույն                                                                                  |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Փաթեթի ընդհանուր նկարագրություն և հանրային նշանների արտահանում։                      |
| `src/error.rs`      | `SignalError` սխալի սահմանում և `io::Error` փոխակերպում։                             |
| `src/signal.rs`     | Մշտական ահազանգային օղի `Signal`, միանվաճ համատեղակայան ակնկալիք և ընդհանուր վերահսկման հոսք `Control`։ |
| `src/flag.rs`       | Միջնորոշման նշան `ShutdownFlag`, վերագրոհման սերունդ `ReloadFlag`, խնդրանքի պաշտպան `SignalWatch` և հետադարձ կապի հսկում։ |
| `src/chan.rs`       | `chan` հատկության դեպքում ալիքային կամրջումը, ազդանշանները հանձնվում են որպես `hio_chan` հոսք։                              |
| `examples/watch.rs` | Միջակայքային հետին հարթակի վրա ընդհանուր վերահսկման հոսքի, վերագրոհման սերնդի ցանկացման և միջնորոշման նշանի ցուցադրություն։ |

## Օգտագործում և ինտերֆեյս

```rust
//! Գործում է որոշիչ միջակայքային հետին հարթակի վրա՝ ընդհանուր ծառայության վերահսկման հոսք. մեկ [`Control`] ձեռքով բաշխում վերագրոհման և միջնորոշման իրադարձներ,
//! [`ReloadFlag`] հետ տերեքանի հետևել վերագրոհման սերունդներ, [`ShutdownFlag`] հետ գրանցել միջնորոշման ահազանգը։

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

/// Ցանկացիչ հսկչի վերագրոհման ահազանգ ակնկալելու սպասման սահմանաչափ։
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Երկու նշաններն էլ ընդհանուր ատոմար վիճակ են, աշխատանքային հսկիչները կարող են առանձին ցուցիչներով ցանկացել վերագրոհման սերունդներ, կատարիչը շարունակում է պահել
  // լսիչ ձեռքը. հսկիչը սկսելուց առաջ կարդա սկզբնական սերունդը, որպեսզի ուշ բացված հսկիչի դեպքում առաջին վերագրոհումը չկորչի։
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

  // Մեկ վերահսկման ձեռքը միաժամանակ մշակում է երկու տեսակի ահազանգ. վերագրոհման դեպքում շարունակում է աշխատել, միջնորոշման դեպքում՝ դադարում է։
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Ահազանգների գրանցումը համաչափորեն կատարվում է առաջին await-ից առաջ, իսկ վերադարձից անմիջապես հասած ահազանգը հետին հարթակի կողմից դասավորվում է ուղղաճոշի և չի կորչում։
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

  // Ահազանգները ներարկվում են մեկ առ մեկ, և երկու ներարկումների միջև կատարիչը բարձրացվում է, որպեսզի յուրաքանչյուր հղում առանձին դիտվի։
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

Ցուցադրությունը գործում է որոշիչ միջակայքային հետին հարթակի վրա, արտաքին ձևը՝ `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`։ `polled`-ը ցանկացիչ հսկչի կողմից դիտված սերունդն է. ավելի երկար ակնկալելիս կարելի է տեսնել երկրորդ վերագրոհումը, հետևաբար կարող է լինել `Some(1)` կամ `Some(2)`։

## Ինտերֆեյս

### Մշտական ահազանգային օղի

`Signal<D>`-ը ապահովում է `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` և `close`:

- `open`-ը խիստ ստուգում է, որ բազմությունը դատարկ չէ և բոլոր ահազանգները աջակցվում են ընթացիկ հետին հարթակի կողմից, այլապես համապատասխանաբար վերադարձվում է `SignalError::EmptySet` կամ `SignalError::Unsupported`:
- `open_supported`-ը խնդրանքի բազմությունը միավորում է հետին հարթակի ուժերի հետ, և եթե միավորումը դատարկ է, վերադարձվում է `SignalError::Unsupported`; `shutdown`-ը համապատասխանում է `SignalSet::TERM`, `shutdown_all`-ը՝ `SignalSet::SHUTDOWN`, `reload`-ը՝ `SignalSet::RELOAD`:

### Միանվաճ համատեղակայան ակնկալիք

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` և `reload` մեկ `await` ընթացքում ակտիվացնում են ձեռքը և արտոնագրում վերադարձի կամ ընդմիջման ժամանակ։ `wait_any`-ը խիստ ստուգում է ինպուտ բազմությունը, իսկ մնացած ընդհանուր ֆունկցիաները ավտոմատ նվազեցնում են ընթացիկ հարթակի աջակցվող ենթաբազմության։

### Ընդհանուր ծառայության վերահսկման հոսք

`Control<D>`-ը մեկ վերագրոհման բազմություն և մեկ միջնորոշման բազմություն միավորում են նույն լսիչ ձեռքի միջոցով։

- `open`-ը օգտագործում է չստանդարտ կոմբինացիան՝ `SignalSet::SHUTDOWN` միջնորոշման համար և `SignalSet::RELOAD` վերագրոհման համար։
- `with_set`-ը ընդունում է ինքնատիպ երկու բազմություններ. միավորումը դատարկ լինելիս վերադարձվում է `SignalError::EmptySet`, իսկ եթե հետին հարթակը ոչինչ չի աջակցում՝ `SignalError::Unsupported`:
- `set`-ը վերադարձնում է իրականում ակտիվացված ահազանգային բազմությունը։
- `recv`-ը ակնկալում է հաջորդ իրադարձը և վերադարձնում է `ControlEvent::Reload` կամ `ControlEvent::Shutdown(SignalKind)`։ Բազմությունները ընդհանուր տարր ունենալիս այդ ահազանգը մշակվում է որպես `Reload`, հետևաբար ինքնատիպ բազմությունները պետք է պահել առանց ընդհանուր տարրերի, չուշաղ միջնորոշման ահազանգը կնվազեցվի վերագրոհման։
- `recv`-ը վերցնում է `&mut self`. Նույն ձեռքբերմամբ միաժամանակ հնարավոր չէ սկսել երկու await, իսկ այն պայմանագիրը, ըստ որի շարժիչը գրանցում է միայն մեկ արթնացնող, երաշխավորվում է տիպային համակարգով։
- `close`-ը արտոնագրում է լսիչ ձեռքը։

### Տերեքանի միջնորոշման և վերագրոհման նշաններ

`ShutdownFlag`-ն ապահովում է `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, ինչպես նաև ներկա կատարողին կապող `watch`, `watch_shutdown` և `watch_shutdown_all` մեթոդները։

`ReloadFlag`-ը մենգի աճող սերնդի հաշվիչ է, ապահովում է `new`, `epoch`, `trigger`, `changed`, `watch` և `watch_set`: `changed(&mut seen)` սերնդի առաջընթացի ժամանակ զգջում է ցուցիչը և վերադարձնում է `true`; շատ հսկիչներ առանձին ցուցիչներ ունեն, ինչը թույլ է տալիս առանձնապես դիտել նույն վերագրոհումը, և երկու ցանկացումների միջև հասած բազմապիտակ վերագրոհումները միավորվում են մեկ դիտվածության, բայց սերնդի արժեքը չի կորչում։

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` և `watch_control_with`-ը վերադարձնում են `SignalWatch`։ `watch_control_with`-ը վերադարձի կանչ է կատարում ըստ `ControlEvent`-ի՝ համարժեք `Control`-ի սինխրոն միացման և յուրաքանչյուր իրադարձության հետագա փոխանցման։ `SignalWatch`-ի ապակառուցման ժամանակ առաջադրանքը անջատվում է, իսկ լսարանը մնում է գործող. կարելի է նաև ակտիվորեն հանել պաշտպանությունը և ստուգել վիճակը՝ կանչելով `cancel`, `abort` կամ `is_finished`։

### Ալիքային կամրջում

`chan` հատկությունը միացնելուց հետո ազդանշանները կարելի է փոխանցել որպես `hio_chan` ասինխրոն հոսք։

- `watch_to_chan`-ը միացնում է ազդանշանների հավաքածուն և յուրաքանչյուր `SignalKind` գրում կանչողի տրամադրած `MAsyncTx`-ում։
- `watch_chan`-ը վերադարձնում է `SignalKindChan`՝ այսինքն `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`։
- `watch_control_chan`-ը վերադարձնում է `ControlChan`՝ այսինքն `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`։
- `watch_shutdown_close` և `watch_shutdown_all_close`-ը միաժամանակ վերադարձնում են լսարանի ձեռքբերումը և ալիքի փակման ձեռքբերումը՝ անջատման ժամանակ հետին կողմին տեղեկացնելու համար. առաջին հանձնումը, հետին կողմի սխալը կամ լսարանի չեղարկումը/կասեցումը հանգեցնում են փակման հեռարձակման։

Երբ ընդունող կողմը ամբողջությամբ ազատում է ձեռքբերումները կամ կանչում է `SignalWatch::cancel`/`abort`, փոխանցման առաջադրանքն ավարտվում է հաջորդ հանձնման ժամանակ։

### Սխալներ

`SignalError`-ը տարբերակում է վիճակների չորս կատեգորիա. `Io`-ն թափանցիկ փոխանցում է հիմքում գտնվող համակարգային սխալները, `EmptySet`-ը նշանակում է դատարկ ազդանշանների հավաքածու, `Unsupported`-ը՝ որ հետին կողմը չի աջակցում խնդրվող ազդանշանին, իսկ `NoRuntime`-ը՝ որ ներկա թրեդը չի մտել `hio_exec` կատարման համատեքստ։ Այն նաև իրականացնում է `From<SignalError> for io::Error`։

## Կարգադրությունների գնահատման մանրամասներ

${ ./bench/detail.md }
