# hio_signal

Library ng hio para sa cross-platform na pag-monitor ng signal ng proseso, hot reload, at graceful shutdown.

Sa antas ng iba't ibang operating system, binibigyan ng unified na signal contract sa pamamagitan ng `hio_trait::SignalDriver`. Sa itaas nito, tinutuyo ng `hio_signal` ang mga pagkakaiba sa platform at nagbibigay ng persistent na multi-signal stream, one-shot na async na paghihintay, unified na service control flow na `Control`, lock-free na reload at shutdown flag sa pagitan ng mga thread, at synchronized na callback monitoring.

Sa antas ng contract, ang reload at shutdown ay dalawang mutually exclusive na set ng signal: ang Unix ay gumagamit ng `SIGHUP` para sa reload, ang Windows naman ay gumagamit ng console close event para sa shutdown. Kaya't hindi maaaring ipagkakawalan ng daemon ang pagpapatay ng window bilang hot reload, o ang hangup bilang shutdown.

Ang pagtumitiwala sa `watch_with`, `ShutdownFlag::watch`, o `ReloadFlag::watch` ay magaganap nang synchronous ang pagrehistro ng signal handler ng operating system bago ang pagbabalik. Kung may signal na agad na dumating pagkatapos mabalik, ilalagay ito sa queue ng handle ng backend, hindi nawawala sa window bago ang unang scheduling ng asynchronous task.

## Pagsusuri sa Performance

${ ./bench.md }

## Mga Pangunahing Tampok

- Walang platform-conditional na pag-compile: pagsulat na naka-unify para sa `SignalDriver` at `SignalSet`; ang `chan` feature lamang (naka-off sa default) ang kumokontrol sa `hio_chan` channel bridge.
- Permenanteng paghihintay na walang nawawalong signal: ang `Signal` ay nangyeyelong nang patuloy ang subscribed na signal sa buong lifecycle nito; ang mga event na dumating sa pagitan ng dalawang `recv` ay agad na babalik sa susunang paghihintay.
- Unipadong control flow: gamit ng isang `recv`, ang `Control` ay kinukuhang parehong reload at shutdown signal at pinapaliwanag ayon sa kategorya ng signal bilang `ControlEvent`; kung ang parehong signal ay nasa parehong set, tinutreating ito bilang reload.
- Cross-thread na walang lock na polling: gumagamit ang `ShutdownFlag` ng single-byte atomic state upang irekord kung nasa shutdown o hindi at ang partikular na `SignalKind`, habang ang `ReloadFlag` ay gumagamit ng monotonically increasing na generation upang ang bawat thread ay magdapat ng sariling cursor para tignan ang reload.
- Synchronized na arming laban sa race condition: mas maagang binubuksan ang backend na listener kaysa sa pag-spawn ng task; kung hindi pa pinapatakbo ng kasalukuyang thread ang `hio_exec` executor, agad na ilalabas ang handle at ibabalik ang `SignalError::NoRuntime`.

## Layout ng mga File

| File                | Nilalaman                                                                           |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Paksa ng package at pag-ekport ng mga public symbol.                               |
| `src/error.rs`      | Pagkakakilanlan ng `SignalError` at conversion sa `io::Error`.                     |
| `src/signal.rs`     | Permenanteng signal stream `Signal`, iisang paghihintay na asynchronous, at unipadong control flow `Control`. |
| `src/flag.rs`       | Shutdown flag `ShutdownFlag`, reload generation `ReloadFlag`, task guard `SignalWatch`, at callback listener. |
| `src/chan.rs`       | Channel bridge sa ilalim ng `chan` feature; naghahatid ng mga signal bilang `hio_chan` stream.                              |
| `examples/watch.rs` | Demo ng unipadong control flow, reload generation polling, at shutdown flag sa simulated backend. |

## Paggamit at Interface

```rust
//! Ipaunlad ang unipadong service control flow sa deterministic simulated backend: gamitin ang iisang [`Control`] handle upang ipamahagi ang reload at shutdown event,
//! gamitin ang [`ReloadFlag`] para sa cross-thread na pag-track ng reload generation, at [`ShutdownFlag`] para irekord ang shutdown signal.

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

/// Timeout limit ng polling thread na naghihintay sa reload signal.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Ang parehong flag ay shared atomic state, maaari ang worker thread na gumamit ng sariling cursor para sa polling ng reload generation, habang ang executor ay nagpapanatiling may taglay
  // na listener handle; bago ang pag-launch ng thread, basahin muna ang initial generation upang maiwasan ang pagmiss ng unang reload kapag huli ang pag-launch ng thread.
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

  // Ang iisang control handle ay tumutugot sa parehong uri ng signal: kung may reload, patuloy ang pagkakaganap; kung shutdown, tayo.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Ang pagrehistro ng signal ay nangyayari nang synchronous bago ang unang await; ang signal na agad na dumating pagkatapos mabalik ay ina-queue ng backend at hindi nawawala.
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

  // Isa-isa ang pag-inject ng signal at pagdudrive ng executor sa pagitan ng bawat inject, upang tiyak na ang bawat delivery ay hiwalay na na-observe.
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

Ang demo ay nagpapatakbo sa deterministic simulated backend; ang output ay parang `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. Ang `polled` ay ang generation na nakita ng polling thread; mas matagal na hintayin bago makita ang pangalawang reload, kaya maaaring `Some(1)` o `Some(2)`.

## Interface

### Permenanteng Signal Stream

Ang `Signal<D>` ay nag-aalok ng `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv`, at `close`.

- Ang `open` ay mahigpit na pinagsusuri kung ang set ay hindi empty at ang lahat ng signal ay suportado ng kasalukuyang backend, kung hindi, ibabalik ang `SignalError::EmptySet` o `SignalError::Unsupported`.
- Ang `open_supported` ay kumukuha ng intersection ng request set at capability ng backend; kung ang intersection ay empty, ibabalik ang `SignalError::Unsupported`; ang `shutdown` ay kumakatawan sa `SignalSet::TERM`, ang `shutdown_all` ay kumakatawan sa `SignalSet::SHUTDOWN`, at ang `reload` ay kumakatawan sa `SignalSet::RELOAD`.

### Iisang Paghihintay na Asynchronous

Ang `ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all`, at `reload` ay nagsasarli sa handle sa loob ng isang `await` at naglalaya nito kapag bumalik o na-cancel. Ang `wait_any` ay mahigpit na pinagsusuri ang input set; ang ibang convenience function ay awtomatikong nagf-filter sa subset na suportado ng kasalukuyang platform.

### Unipadong Control Flow ng Serbisyo

Ang `Control<D>` ay pinagsasama ang isang reload set at isang shutdown set sa iisang listener handle.

- Ang `open` ay gumagamit ng default combination: `SignalSet::SHUTDOWN` para sa shutdown, `SignalSet::RELOAD` para sa reload.
- Ang `with_set` ay tumatanggap ng custom na dalawang set; kung ang union ay empty, ibabalik ang `SignalError::EmptySet`; kung walang supported na signal sa backend, ibabalik ang `SignalError::Unsupported`.
- Ang `set` ay ibinabalik ang actual na armed signal set.
- Ang `recv` ay naghihintay sa susunang event at ibinabalik ang `ControlEvent::Reload` o `ControlEvent::Shutdown(SignalKind)`. Kung may intersection ang mga set, ang signal ay tinutreating bilang `Reload`; kaya ang custom set ay dapat walang overlap, kung hindi, ang shutdown signal ay baba sa reload.
- Kinukuha ng `recv` ang `&mut self`; hindi maaaring sabay na magsimula ng dalawang await sa iisang handle, at tinitiyak ng type system ang kontrata na iisang wake-up handler lamang ang nare-rehistro ng driver.
- Ang `close` ay naglalaya sa listener handle.

### Cross-Thread na Shutdown at Reload Flag

Naglalaman ang `ShutdownFlag` ng `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, pati na rin ang `watch`, `watch_shutdown`, at `watch_shutdown_all` na naka-bind sa kasalukuyang executor.

Ang `ReloadFlag` ay monotonically increasing na generation counter, nag-aalok ng `new`, `epoch`, `trigger`, `changed`, `watch`, at `watch_set`. Ang `changed(&mut seen)` ay nag-a-update ng cursor at nagbabalik ng `true` kapag lumakad ang generation; ang multiple thread na may sariling cursor ay maaaring hiwalay na ma-observe ang iisang reload; ang multiple reload na dumating sa pagitan ng dalawang poll ay pinagsasama sa iisang observation, ngunit ang generation value ay hindi nawawala.

Ang `watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with`, at `watch_control_with` ay nagbabalik ng `SignalWatch`. Ang `watch_control_with` ay nagko-callback ayon sa `ControlEvent`, ekwalenteng sabay na pagbubukas ng `Control` at pag-forward ng bawat event. Kapag na-destruct ang `SignalWatch`, hihiwalayin nito ang task habang pinapanatiling aktibo ang monitoring; maaari ring tawagin ang `cancel`, `abort`, o `is_finished` para aktibong i-disarm at suriin ang status.

### Channel Bridge

Kapag na-enable ang `chan` feature, maaaring i-forward ang mga signal bilang `hio_chan` na async stream.

- Binubuksan ng `watch_to_chan` ang signal set at isinusulat ang bawat `SignalKind` sa `MAsyncTx` na ibinigay ng caller.
- Ang `watch_chan` ay nagbabalik ng `SignalKindChan`, o `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- Ang `watch_control_chan` ay nagbabalik ng `ControlChan`, o `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- Ang `watch_shutdown_close` at `watch_shutdown_all_close` ay sabay na nagbabalik ng handle ng listener at handle ng pagsasara ng channel, upang ipaalam sa downstream kapag shutdown; ang unang delivery, error sa backend, o pag-cancel/abort ng monitoring ay ipipapahiwatig ang pagsasara ng channel.

Pagkalabas na ng lahat ng receiver o pagtawag ng `SignalWatch::cancel`/`abort`, tatapos ang forwarding task sa susunod na delivery.

### Mga Error

Pinag-iiba ng `SignalError` ang apat na uri: ang `Io` ay transparent na nagfo-forward ng system error sa ilalim; ang `EmptySet` ay ipinapahiwatig ang walang laman na signal set; ang `Unsupported` ay ipinapahiwatig na hindi sinusuportahan ng backend ang hinihiling na signal; ang `NoRuntime` ay ipinapahiwatig na hindi pa pumasok ang kasalukuyang thread sa `hio_exec` execution context; at nagpapatupad ito ng `From<SignalError> for io::Error`.

## Detalye ng Pagsusuri sa Performance

${ ./bench/detail.md }
