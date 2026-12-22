# hio_signal

Llyfrgell ar draws platfformau hio ar gyfer gwrando ar signalau prosesau, ail-lwytho poeth a chau yn gracyddus.

Mae systemau gweithredu gwahanol ar y lefel isaf yn darparu contract signalau unffurf i'r tu allan trwy `hio_trait::SignalDriver`. Ar y sylfaen hon, mae `hio_signal` yn cuddio gwahaniaethau platfform ac yn darparu llifiau signalau parhaus a lluosog, aros asincron unwaith, llif rheoli gwasanaeth unffurf `Control`, nodau ail-lwytho a chau di-lloc rhwng nwyddau, yn ogystal â gwrando ar ôl-galwau wedi'u heidio'n gydamserol.

Ar y lefel contract, mae ail-lwytho a stopio yn ddau set signalau escliwsif: mae Unix yn defnyddio `SIGHUP` ar gyfer ail-lwytho, a mae Windows yn defnyddio digwyddiad cau cynfas ar gyfer stopio. Felly nid yw daemon yn camderfynnu cau ffenestr yn ail-lwytho byw, na bydd yn camderfynnu hanio yn stopio.

Bydd galw `watch_with`, `ShutdownFlag::watch` neu `ReloadFlag::watch` yn gorffen cofrestru gweinyddwr signalau'r system weithredol yn sync cyn dychwelyd. Os bydd signal yn cyrraedd yn syth ar ôl dychwelyd, bydd y cefndir yn ei roi i gerdyn llawdy, heb ei golli yn y parth cyn cyntaf threfnu tasg asyncron.

## Gwerthusiad perfformiad

${ ./bench.md }

## Prif nodweddion

- Codiad amodol heb ddibyniaeth ar y platfform: ysgrifennir yn unffurf yn erbyn `SignalDriver` a `SignalSet`; dim ond nodwedd `chan` (wedi'i cau yn ddiofyn) sy'n rheoli pont sianel `hio_chan`.
- Aros parhaus heb golli signalau: mae `Signal` yn lacheso signalau dangysw yn barhaus o fewn ei oes; bydd digwyddiadau sy'n cyrraedd yn y bwlch rhwng dau `recv` yn dychwelyd ar unwaith ar yr aros nesaf.
- Llif rheoli unedig: mae `Control` yn derbyn signalau ail-lwytho a stopio ar yr un pryd gydag un `recv`, eu dadgodi fel `ControlEvent` yn ôl categor signal; pan fydd un signal yn disgyn i'r ddau set ar yr un pryd, tretrir ef fel ail-lwytho.
- Polio heb-lwc croes-linyn: mae `ShutdownFlag` yn defnyddio cyflwr atomig un beitshyn i gofnodi a oes yn stopio a'r `SignalKind` penodol; mae `ReloadFlag` yn defnyddio cyfnod cynyddol ungyfeiriadol i gael nifer o linynnau yn cadw cursiwr eu hunain i wirio ail-lwytho.
- Heidio cydamserol i ateb cystadleuaeth: agor y gwrando cefndir cyn deilliad tasgau; os nad yw'r nwydd presennol yn rhedeg gweithredydd `hio_exec`, rhyddheir y ddelw yn syth a dychwelir `SignalError::NoRuntime`.

## Trefniant Ffeiliau

| Ffeil              | Cynnwys                                                                             |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`       | Trosolwg lefel y pecyn ac allforio symbolau cyhoeddus.                              |
| `src/error.rs`     | Diffiniad gwall `SignalError` a throsglwyddo i `io::Error`.                        |
| `src/signal.rs`    | Llif signal parhaus `Signal`, aros asyncron unwaith a llif rheoli unedig `Control`. |
| `src/flag.rs`      | Band stopio `ShutdownFlag`, cyfnod ail-lwytho `ReloadFlag`, gwyrydd tasg `SignalWatch` a gwylio adolygydd. |
| `src/chan.rs`       | Pont sianel o dan nodwedd `chan`, sy'n cyflwyno signalau fel llif `hio_chan`.                              |
| `examples/watch.rs` | Arddangosyn ar grefn cefndir efelychu llif rheoli unedig, pollio cyfnod ail-lwytho a bandiau stopio. |

## Defnydd a Rhyngwyneb

```rust
//! Ar grefn cefndir efelychu bodedig, gweithredu llif rheoli gwasanaeth unedig: defnyddio un [`Control`] llawndy i wahanu digwyddiadau ail-lwytho a stopio,
//! defnyddio [`ReloadFlag`] i olrhain cyfnodau ail-lwytho croes-linyn, defnyddio [`ShutdownFlag`] i gofnodi signalau stopio.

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

/// Terfyn amser oes y llinyn polio yn aros am signal ail-lwytho.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Mae'r ddau fand yn gyflwr atomig cyffredin; gall llinyn gwaith ddefnyddio cursiwr annibynnol i bolio cyfnodau ail-lwytho, yn parhau i'r gweithredydd
  // gadw llawndy gwylio; darllen y cyfnod cychwynnol cyn dechrau'r llinyn, i osgoi colli'r ail-lwytho cyntaf os yw'r llinyn yn dechrau yn hwyr.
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

  // Mae un llawndy rheoli yn processu'r ddau fath o signal ar yr un pryd: derbyn ail-lwytho yn parhau, derbyn stopio yn gadael.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Mae cofrestru signalau yn gorffen yn sync cyn y `await` cyntaf; signalau sy'n cyrraedd yn syth ar ôl dychwelyd bydd y cefndir yn eu paratoi heb eu colli.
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

  // Cyflwyno signalau'n unigol ac yn cyrru'r gweithredydd rhwng dau gyflwyniad, sicrhau bod pob trefnu yn cael ei ganfod yn unigol.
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

Mae'r arddangosyn yn gweithredu ar grefn cefndir efelychu bodedig, allbwn yn debyg i `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. Mae `polled` yn y cyfnod a ganfodd y llinyn polio; bydd aros hirach yn golygu gweld yr ail ail-lwytho, felly gall fod yn `Some(1)` neu `Some(2)`.

## Rhyngwyneb

### Llifo Signal Parhaus

Mae `Signal<D>` yn darparu `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` a `close`.

- Mae `open` yn gwirio'n llym nad yw'r set yn wag ac mai pob signal yn cael ei gefnogi gan y cefndir presennol, fel arall dychwylyddir `SignalError::EmptySet` neu `SignalError::Unsupported` yn neilltuol.
- Mae `open_supported` yn cyfrifo croeselyd y set a gefnogir a galluoedd y cefndir; pan fydd y croeselyd yn wag, dychwylyddir `SignalError::Unsupported`; mae `shutdown` yn cyfateb i `SignalSet::TERM`, `shutdown_all` yn cyfateb i `SignalSet::SHUTDOWN`, `reload` yn cyfateb i `SignalSet::RELOAD`.

### Aros Asyncron Unwaith

Mae `ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` a `reload` yn arfau llawndy yn ystod un `await` ac yn ei rhyddhau ar dychwelyd neu ganslo. Mae `wait_any` yn gwirio'r set mewnbwn yn llym; mae'r swyddogaethau cyfleus eraill yn hidlo'n awtomatig i is-set a gefnogir gan y platfform presennol.

### Llif Rheoli Gwasanaeth Unedig

Mae `Control<D>` yn cyfuno un set ail-lwytho ac un set stopio i'r un llawndy gwylio.

- Mae `open` yn defnyddio'r cyfuniad rhagosodedig: `SignalSet::SHUTDOWN` ar gyfer stopio, `SignalSet::RELOAD` ar gyfer ail-lwytho.
- Mae `with_set` yn derbyn ddau set arbenigol; os yw'r unefyd yn wag, dychwylyddir `SignalError::EmptySet`, os nad yw'r cefndir yn cefnogi un na llall, dychwylyddir `SignalError::Unsupported`.
- Mae `set` yn dychwelyd y set signalau a arfwyd yn ymarferol.
- Mae `recv` yn aros am y digwyddiad nesaf, yn dychwelyd `ControlEvent::Reload` neu `ControlEvent::Shutdown(SignalKind)`. Pan fydd croeselyd rhwng y setiau, trifyr y signal fel `Reload`; felly dylai setiau arbenigol aros yn anghroeselyd, fel nad yw signalau stopio yn cael eu gadaeleiddio i ail-lwytho.
- Mae `recv` yn cymryd `&mut self`; ni ellir dechrau dau await ar yr un ddelw ar yr un pryd, ac mae contract bod y gyriant yn cofrestru un ysgogwr yn unig yn cael ei warantu gan y system fathau.
- Mae `close` yn rhyddhau'r llawndy gwylio.

### Bandiau Stopio a Ail-lwytho Croes-linyn

Mae `ShutdownFlag` yn darparu `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, yn ogystal â `watch`, `watch_shutdown`, `watch_shutdown_all` sy'n rhwymo i'r gweithredydd presennol.

Mae `ReloadFlag` yn gyfrifnydd cyfnod ungyfeiriadol, yn darparu `new`, `epoch`, `trigger`, `changed`, `watch` a `watch_set`. Mae `changed(&mut seen)` yn diweddaro'r cursiwr ac yn dychwelyd `true` pan fydd y cyfnod yn symud ymlaen; gall nifer o linynnau bob un gynhesysu cursiwr i ganfod yr un ail-lwytho'n annibynnol; bydd nifer o ail-lwytho sy'n cyrraedd rhwng ddau bolio yn cael eu cyfuno i un canfod, ond ni cholliwer y gwerth cyfnod.

Mae `watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` a `watch_control_with` yn dychwelyd `SignalWatch`. Mae `watch_control_with` yn ôl-galw yn ôl `ControlEvent`, sy'n gyfwerth ag agor `Control` yn gydamserol ac yna anfon pob digwyddiad ymlaen un wrth un. Pan fydd `SignalWatch` yn cael ei ddadfeilio, mae'n ymwahanu'r dasg ac yn cadw'r gwrando'n ddilys; gellir hefyd alw `cancel`, `abort` neu `is_finished` i ddileu'r amddiffyn yn weithredol a gwirio'r cyflwr.

### Pontio sianel

Ar ôl galluogi nodwedd `chan`, gellir anfon signalau ymlaen fel llif asincron `hio_chan`.

- Mae `watch_to_chan` yn agor casgliad signalau ac yn ysgrifennu pob `SignalKind` i'r `MAsyncTx` a ddarperir gan y galwr.
- Mae `watch_chan` yn dychwelyd `SignalKindChan`, h.y. `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- Mae `watch_control_chan` yn dychwelyd `ControlChan`, h.y. `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- Mae `watch_shutdown_close` a `watch_shutdown_all_close` yn dychwelyd y ddelw gwrando a'r ddelw cau sianel ar yr un pryd, er mwyn hysbysu'r rhan isaf wrth gau; bydd y gyflwyniad cyntaf, camgymeriad cefndir, neu ddileu/atal y gwrando yn darlledio cau.

Ar ôl i bob derbynnydd gael ei ryddhau neu alw `SignalWatch::cancel`/`abort`, mae'r dasg anfon yn dod i ben ar y gyflwyniad nesaf.

### Gwallau

Mae `SignalError` yn gwahanu pedair math o gyflwr: mae `Io` yn trosglwyddo camgymeriadau system isaf yn ddirgel, mae `EmptySet` yn golygu casgliad signalau gwag, mae `Unsupported` yn golygu nad yw'r cefndir yn cefnogi'r signal gofynnol, ac mae `NoRuntime` yn golygu nad yw'r nwydd presennol wedi myned i gyd-destun gweithredu `hio_exec`; mae hefyd yn gweithredu `From<SignalError> for io::Error`.

## Manylion gwerthusiad perfformiad

${ ./bench/detail.md }
