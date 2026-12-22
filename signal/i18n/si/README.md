# hio_signal

hio සඳහා වේදිකා-හරහා ක්‍රියාදාම සංඥා නිරීක්ෂණය, රතු-නැවත පූරණය සහ සුමට වසා දැමීම සපයන පුස්තකාලය.

පහළ මට්ටමින් විවිධ මෙහෙයුම් පද්ධති `hio_trait::SignalDriver` හරහා ඒකීය සංඥා ගිවිසුමක් සපයයි. එම පදනම මත, `hio_signal` වේදිකා වෙනස්කම් සඟවා, දිගටම පවතින බහු-සංඥා ප්‍රවාහ, එක්-වර අසමකාලීන බලාපොරොත්තුව, ඒකීය සේවා පාලන ප්‍රවාහයක් වන `Control`, නූල් හරහා අගුල්-රහිත නැවත පූරණ හා වසා දැමීමේ ධජ, සහ සමකාලීනව සන්නද්ධ කළ කැල්බැක් නිරීක්ෂණ සපයයි.

reload සහ shutdown contract මට්ටමේම දෙකක mutual-exclusion signal set වේ: Unix `SIGHUP` reload සඳහා භාවිතා කරයි, Windows console close event shutdown සඳහා භාවිතා කරයි. ඒ නිසා daemon process close window hot reload ලෙස වැරදි හඳුනා නොගනී, hangup shutdown ලෙස වැරදි හඳුනා නොගනී.

`watch_with`, `ShutdownFlag::watch` හෝ `ReloadFlag::watch` භාවිතා කිරීම return කිරීමට පෙර sync ලෙස OS signal handler registration සම්පූර්ණ කරයි. return වීමෙන් පසු immediately signal එකක් පැමිණේ නම්, backend එක handle queue එකට එය enqueue කරයි, async task first scheduling පෙර window period එකේදී අහිමි නොවේ.

## කාර්යසාධන ඇගයීම

${ ./bench.md }

## ප්‍රධාන ලක්ෂණ

- වේදිකා කොන්දේසි-බැඳි සම්පාදනය නොමැත: `SignalDriver` සහ `SignalSet` වෙත ඒකීය ආකාරයෙන් ලියනු ලැබේ; `hio_chan` නාලිකා සම්බන්ධකය පාලනය කරන්නේ `chan` විශේෂාංගයෙන් පමණි (පෙරනිමියෙන් අක්‍රියයි).
- continuous wait signal loss නොවේ: `Signal` lifecycle එක තුළ subscribe කළ signal සුළු latch කර දержит, `recv` දෙවරක් අතර interval එකේදී ඇති වන event ඉතින් wait එකේදී immediately return වේ.
- unified control flow: `Control` එක `recv` එකක් භාවිතයෙන් reload සහ shutdown signal දෙකම එකවර receive කර signal category අනුව `ControlEvent` ලෙස parse කරයි; එකම signal දෙකේ set එකේම එකවර වේ නම් `Reload` ලෙස handle කරයි.
- cross-thread lock-free polling: `ShutdownFlag` single-byte atomic state එකකින් shutdown වී ඇති බව සහ specific `SignalKind` සටහන් කරයි, `ReloadFlag` monotonic-incrementing epoch එකක් භාවිතයෙන් thread බහුතරයක් ඔබ එක් එක cursor maintain කර reload check කරයි.
- සමකාලීන සන්නද්ධකරණයෙන් තරඟ තත්ත්ව වළක්වයි: කාර්යයක් උත්පාදනය කිරීමට පෙර පසුබිම් නිරීක්ෂණය විවෘත කෙරේ; වත්මන් නූල `hio_exec` ක්‍රියාත්මකකරුවෙකු ධාවනය නොකරන්නේ නම්, හැන්ඩ්ල් එක වහාම නිදහස් කර `SignalError::NoRuntime` ආපසු දෙයි.

## file layout

| file                | අන්තර්ගතය                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | package මට්ටම් summary සහ public symbol export.                                                            |
| `src/error.rs`      | `SignalError` error definition සහ `io::Error` conversion.                                         |
| `src/signal.rs`     | දිගුකාලීන signal stream `Signal`, ඒක-පාරිභෝගික async wait සහ unified control flow `Control`.                         |
| `src/flag.rs`       | shutdown flag `ShutdownFlag`, reload epoch `ReloadFlag`, task guard `SignalWatch` සහ callback monitoring. |
| `src/chan.rs`       | `chan` විශේෂාංගය යටතේ නාලිකා සම්බන්ධකය; සංඥා `hio_chan` ප්‍රවාහයක් ලෙස යවයි.                              |
| `examples/watch.rs` | simulated backend එකක unified control flow, reload epoch polling සහ shutdown flag demo.                          |

## භාවිතය සහ interface

```rust
//! deterministic simulated backend එකක unified service control flow එක මෙහෙයවයි: [`Control`] handle එකකින් reload සහ shutdown event dispatch කර,
//! [`ReloadFlag`] cross-thread reload epoch track කර, [`ShutdownFlag`] shutdown signal record කරයි.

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

/// පෝලිං නූල නැවත පූරණ සංඥාවක් සඳහා බලා සිටින උපරිම කාලය.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // flag දෙකම shared atomic state වේ, worker thread එක independent cursor වලින් reload epoch poll කළ හැක, executor එක
  // listen handle එක continue hold කරයි; thread start කිරීමට පෙර initial epoch එක read කර, thread late start වන විට first reload miss වීම වළකයි.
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

  // control handle එකකින් signal වර්ග දෙකම එකවර handle කරයි: reload ලැබුණා නම් continue run, shutdown ලැබුණා නම් exit.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // signal registration first await පෙර sync ලෙස සම්පූර්ණ වේ, return වීමෙන් පසු immediately signal පැමිණේ නම් backend එක queue කර අහිමි නොවේ.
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

  // signal වෙනුවෙන් inject කර inject දෙක අතර executor drive කර, delivery එකක් එකක් වෙනුවෙන් observe වන බව අස්සුරු කරයි.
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

demo deterministic simulated backend එකක මෙහෙයවනවා, output `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` ආකාරයේ. `polled` polling thread observe කළ epoch වේ, longer wait කළා විතරයි second reload බලන්න හැකි, එහෙයින් `Some(1)` හෝ `Some(2)` විය හැක.

## interface

### දිගුකාලීන signal stream

`Signal<D>` `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` සහ `close` සපයයි.

- `open` set එක හිස් නොවන බව සහ සියලු signal current backend support කරන බව strict validate කරයි, නැත්නම් උත්තරයට `SignalError::EmptySet` හෝ `SignalError::Unsupported` return වේ.
- `open_supported` requested set එක backend capability එක සමග intersection කරයි, intersection හිස් නම් `SignalError::Unsupported` return වේ; `shutdown` `SignalSet::TERM` ට, `shutdown_all` `SignalSet::SHUTDOWN` ට, `reload` `SignalSet::RELOAD` ට අදාළයි.

### ඒක-පාරිභෝගික async wait

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` සහ `reload` single `await` period එකේදී handle arm කර return හෝ cancel විට release කරයි. `wait_any` input set strict validate කරයි, අනිත convenience function current platform support කරන subset එකට auto filter වේ.

### ඒකාකාරී service control flow

`Control<D>` reload set එකක් සහ shutdown set එකක් එකම listen handle එකකට merge කරයි.

- `open` default combination භාවිතා කරයි: `SignalSet::SHUTDOWN` shutdown සඳහා, `SignalSet::RELOAD` reload සඳහා.
- `with_set` custom set දෙකක් accept කරයි; union හිස් නම් `SignalError::EmptySet` return වේ, backend support නොකරන නම් `SignalError::Unsupported` return වේ.
- `set` actual armed signal set return කරයි.
- `recv` next event සඳහා wait කර, `ControlEvent::Reload` හෝ `ControlEvent::Shutdown(SignalKind)` return කරයි. set intersection තිබේ නම් signal එක `Reload` ලෙස handle වේ, එහෙයින් custom set disjoint තබාගත යුතුයි, නැත නම් shutdown signal reload වලට downgrade වේ.
- `recv` විසින් `&mut self` ගන්නා නිසා එකම හැන්ඩ්ල් එකකින් එකවර await දෙකක් කළ නොහැකි අතර, ධාවකය අවදිකරුවෙකු එක් අයෙකු පමණක් ලියාපදිංචි කරන බවේ ගිවිසුම වර්ග පද්ධතිය මඟින් සහතික කෙරේ.
- `close` listen handle release කරයි.

### cross-thread shutdown සහ reload flag

`ShutdownFlag` විසින් `new`, `hit`, `kind`, `set`, `set_kind`, `reset` සහ වත්මන් ක්‍රියාත්මකකරුව සමඟ බැඳී ඇති `watch`, `watch_shutdown`, `watch_shutdown_all` සපයයි.

`ReloadFlag` monotonic epoch counter වේ, `new`, `epoch`, `trigger`, `changed`, `watch` සහ `watch_set` සපයයි. `changed(&mut seen)` epoch advance වන විට cursor update කර `true` return කරයි; thread බහුතරයක් ඔබ එක cursor hold කර same reload independently observe කර ගත හැක, poll දෙක අතර ඇති වන reload බහුතරයක් single observation එකට merge වේ, නමුත් epoch value අහිමි නොවේ.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` සහ `watch_control_with` විසින් `SignalWatch` ආපසු දෙයි. `watch_control_with` විසින් `ControlEvent` අනුව කැල්බැක් කරන අතර, එය `Control` සමකාලීනව විවෘත කර සෑම සිදුවීමක්ම ඉදිරියට යැවීමට සමානය. `SignalWatch` විනාශ වන විට කාර්යය වෙන් කර නිරීක්ෂණය වලංගුව පවත්වාගෙන යන අතර, `cancel`, `abort` හෝ `is_finished` කැඳවීමෙන් ක්‍රියාකාරීව සන්නද්ධභාවය ඉවත් කර තත්ත්වය විමසිය හැක.

### නාලිකා සම්බන්ධකය

`chan` විශේෂාංගය සක්‍රිය කළ පසු, සංඥා `hio_chan` අසමකාලීන ප්‍රවාහයක් ලෙස ඉදිරියට යැවිය හැක.

- `watch_to_chan` විසින් සංඥා කට්ටලයක් විවෘත කර, එක් එක් `SignalKind` ඇමතුම්කරු සපයන `MAsyncTx` වෙත ලියයි.
- `watch_chan` විසින් `SignalKindChan`, එනම් `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)` ආපසු දෙයි.
- `watch_control_chan` විසින් `ControlChan`, එනම් `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)` ආපසු දෙයි.
- `watch_shutdown_close`, `watch_shutdown_all_close` යන දෙකම නිරීක්ෂණ හැන්ඩ්ල් එක සහ නාලිකාව වැසීමේ හැන්ඩ්ල් එක ආපසු දෙන අතර, ඒවා වසා දැමීමේදී පහළ අංශයට දැනුම් දීමට භාවිත කෙරේ; පළමු බෙදාහැරීම, පසුබිම් දෝෂයක් හෝ නිරීක්ෂණය අවලංගු කිරීම/නවත්වා දැමීම වැසීම ප්‍රචාරය කරයි.

සියලු ලබන්නන් නිදහස් කළ හෝ `SignalWatch::cancel`/`abort` කැඳවූ පසු, ඉදිරියට යැවීමේ කාර්යය ඊළඟ බෙදාහැරීමේදී අවසන් වේ.

### error

`SignalError` තත්ත්ව වර්ග හතරක් වෙන් කරයි: `Io` පහළ මට්ටමේ පද්ධති දෝෂ පාරදෘශ්‍ය ලෙස ඉදිරියට යවන අතර, `EmptySet` හිස් සංඥා කට්ටලයක් දැක්වෙයි, `Unsupported` පසුබිම ඉල්ලූ සංඥාවට සහාය නොදක්වන බව දැක්වෙයි, `NoRuntime` වත්මන් නූල `hio_exec` ක්‍රියාත්මක සන්දර්භයට ඇතුළු වී නොමැති බව දැක්වෙයි. එය `From<SignalError> for io::Error` ද ක්‍රියාත්මක කරයි.

## කාර්යසාධන ඇගයීමේ විස්තර

${ ./bench/detail.md }
