# hio_signal

hio ၏ cross-platform process signal monitoring, hot reload နှင့် graceful shutdown library။

နိမ့်လွယ် layer တွင် မတူတည့်သော operating systems များသည် `hio_trait::SignalDriver` မှတစ်ဆင့် unified signal contract ကို ပြင်ပသို့ ပေးအပ်သည်။ ထိုပေါ်တွင် `hio_signal` သည် platform ကွဲခြားမှုကို လွှတ်ပုတ်ထားပြီး persistent multi-signal stream, one-shot async wait, unified service control flow `Control`, cross-thread lock-free reload နှင့် shutdown flag များ၊ နှင့် synchronous arming callback monitoring များကို ပေးအပ်သည်။

Reload နှင့် shutdown သည် contract layer တွင် mutually exclusive signal set နှစ်ခုဖြစ်သည်။ Unix သည် `SIGHUP` ကို reload အတွက်အသုံးပြုပြီး၊ Windows သည် console close event ကို shutdown အတွက်အသုံးပြုသည်။ daemon ကို close window ကို hot reload ဟုထင်မြင်ယူဆရန်မဖြစ်စေဘဲ၊ hangup ကို shutdown ဟုထင်မြင်ယူဆရန်လည်းမဖြစ်စေပါ။

`watch_with`၊ `ShutdownFlag::watch` သို့မဟုတ် `ReloadFlag::watch` ကိုခေါ်လိုက်သည့်အခါ return မဖြစ်မီ operating system signal handler တစ်ရပ်တည်းသွင်ပြီးစီးသွားသည်။ Signal နောက်ပိုင်းတွင်ချက်ချင်းရောက်ရှိလာသည့်အခါ backend က handle queue သို့စီစဉ်ပေးပြီး၊ async task ကိုပထမတစ်ကြိမ်သတ်မှတ်မီ window period တွင်ဆုံးရှုံးသွားမည်မဟုတ်ပါ။

## Performance Benchmark

${ ./bench.md }

## Key Features

- Platform conditional compilation မရှိ - `SignalDriver` နှင့် `SignalSet` အပေါ်အခြေခံ၍ unified codebase အဖြစ် ရေးသားပြီး၊ `chan` feature (default disabled) တစ်ခုတည်းကသာ `hio_chan` channel bridge ကို control လုပ်သည်။
- Continuous wait တွင် signal မဆုံးရှုံးပါ။ `Signal` သည် lifetime အတွင်း subscribe လုပ်ထားသော signal များကိုတစ်ဆင့်တစ်ဆင့် latch လုပ်ထားပြီး၊ `recv` နှစ်ကြိမ်ကြားတွင်ရောက်ရှိသော event များကိုနောက်အကြိမ် wait တွင်ချက်ချင်း return လုပ်သည်။
- Unified control flow: `Control` သည် `recv` တစ်ကြိမ်ဖြင့် reload နှင့် shutdown signal များကိုတစ်ပြိုင်နက်လက်ခံပြီး signal category အရ `ControlEvent` ကို resolve လုပ်သည်။ တစ်ခုတည်းသော signal သည် set နှစ်ခုထဲ တစ်ပြိုင်နက်ဝင်နေလျှင် reload အဖြစ်ကိုင်တွယ်သည်။
- Lock-free cross-thread polling: `ShutdownFlag` သည် single-byte atomic state ဖြင့် shutdown ဖြစ်/မဖြစ်နှင့် `SignalKind` specific ကို record လုပ်သည်။ `ReloadFlag` သည် monotonically increasing generation ဖြင့် thread များစားလက်တစ်ဦးစီ cursor ကိုသိမ်းဆည်း၍ reload ကိုစစ်ဆေးသည်။
- Synchronous arming race prevention - backend monitoring ကို task spawn မတိုင်မီ ပထမဆုံး ဖွင့်လိုက်သည်။ လက်ရှိ thread တွင် `hio_exec` executor မ run နှင်ျပါက handle ကို ချက်ချင်း release လုပ်ပြီး `SignalError::NoRuntime` ကို return လုပ်သည်။

## ဖိုင်စီစဉ်

| ဖိုင်                  | အကြောင်းအရာ                                                                      |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`         | package-level overview နှင့် public symbol export။                                 |
| `src/error.rs`       | `SignalError` definition နှင့် `io::Error` conversion။                             |
| `src/signal.rs`      | Persistent signal stream `Signal`၊ one-shot async wait နှင့် unified control flow `Control`။ |
| `src/flag.rs`        | Shutdown flag `ShutdownFlag`၊ reload generation `ReloadFlag`၊ task guard `SignalWatch` နှင့် callback listening။ |
| `src/chan.rs`       | `chan` feature အောက် channel bridge၊ signals များကို `hio_chan` stream သို့ deliver လုပ်သည်။                              |
| `examples/watch.rs`  | Deterministic mock backend အပေါ်တွင် unified control flow၊ reload generation polling နှင့် shutdown flag demo။ |

## အသုံးပြုခြင်းနှင့် API

```rust
//! Deterministic mock backend အပေါ်တွင် unified service control flow ကို run လုပ်သည်။ single [`Control`] handle ဖြင့် reload နှင့် shutdown event များကို dispatch လုပ်ပြီး၊
//! [`ReloadFlag`] ဖြင့် cross-thread reload generation ကို track လုပ်ကာ၊ [`ShutdownFlag`] ဖြင့် shutdown signal ကို record လုပ်သည်။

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

/// Polling thread က reload signal အတွင် wait လုပ်မည့် timeout upper limit။
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Flag နှစ်ခုစလုံးသည် shared atomic state ဖြစ်ပြီး worker thread များသည် independent cursor ဖြင့် reload generation ကို poll လုပ်နိုင်သည်၊ executor သည်
  // listening handle ကိုလက်တွက်ထားသည်။ Thread မွှေမီ initial generation ကိုပထမစာသတ်ပြီး thread ကြာမှ start လျှင် reload ပထမတစ်ကြိမ်ကို မလွတ်မိစေရန်။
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

  // single control handle ဖြင့် signal နှစ်မျိုးကိုတစ်ပြိုင်နက် handle လုပ်သည်။ Reload ရရောက်လျှင် ဆက်လက် run လုပ်ပြီး၊ shutdown ရရောက်လျှင် exit လုပ်သည်။
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signal registration သည် ပထမ await မီတစ်ရပ်တည်းပြီးစီးသွားပြီး၊ return ချက်ချင်းနောက်မှရောက်ရှိသော signal များကို backend က queue တွင်သွင်းပေးသောကြောင့် မဆုံးရှုံးပါ။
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

  // Signal များကို တစ်ခုချင်းစီ inject လုပ်ပြီး inject နှစ်ကြိမ်ကြားတွင် executor ကို drive လုပ်ကာ dispatch တစ်ခုချင်းစီကို individual observe လုပ်နိုင်စေရန်။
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

Demo သည် deterministic mock backend အပေါ်တွင် run လုပ်ပြီး output သည် `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` ကဲ့သို့ဖြစ်သည်။ `polled` သည် polling thread ကို observe လုပ်သော generation ဖြစ်ပြီး၊ ကြာရှည်စွာ wait လုပ်မှ reload ဒုတိယကြိမ်ကိုမြင်နိုင်သောကြောင့် `Some(1)` သို့မဟုတ် `Some(2)` ဖြစ်နိုင်သည်။

## API

### ကြာရှည်သော Signal Stream

`Signal<D>` သည် `open`၊ `open_supported`၊ `ctrl_c`၊ `shutdown`၊ `shutdown_all`၊ `reload`၊ `set`၊ `recv` နှင့် `close` ကိုပေးအပ်သည်။

- `open` သည် set မှားမည်မဟုတ်၍လုံလောက်ပြီး backend current တွင်လက်ခံသော signal များအားလုံးပါဝင်ကြောင်း တိတိကျကျ validate လုပ်ပြီး၊ မဟုတ်လျှင် `SignalError::EmptySet` သို့မဟုတ် `SignalError::Unsupported` ကိုတစ်ခုချင်းစီ return လုပ်သည်။
- `open_supported` သည် request set နှင့် backend capability ကို intersection တင်ပြီး၊ intersection သည် empty ဖြစ်လျှင် `SignalError::Unsupported` ကို return လုပ်သည်။ `shutdown` သည် `SignalSet::TERM` နှင့်အတူ၊ `shutdown_all` သည် `SignalSet::SHUTDOWN` နှင့်အတူ၊ `reload` သည် `SignalSet::RELOAD` နှင့်အတူ။

### တစ်အကြိမ်တည်း Async Wait

`ctrl_c`၊ `wait`၊ `wait_any`၊ `shutdown`၊ `shutdown_all` နှင့် `reload` သည် single `await` period တွင် handle ကို arm လုပ်ပြီး return သို့မဟုတ် cancel တွင် release လုပ်သည်။ `wait_any` သည် input set ကိုတိတိကျကျ validate လုပ်ပြီး၊ convenience function အခြားများသည် platform current တွင် support လုပ်သော subset သို့ auto filter လုပ်သည်။

### တူညီသော Service Control Flow

`Control<D>` သည် reload set တစ်ခုနှင့် shutdown set တစ်ခုကို same listening handle တွင် merge လုပ်သည်။

- `open` သည် default combination ကိုအသုံးပြုသည်။ `SignalSet::SHUTDOWN` shutdown၊ `SignalSet::RELOAD` reload။
- `with_set` သည် custom set နှစ်ခုကို accept လုပ်သည်။ Union သည် empty ဖြစ်လျှင် `SignalError::EmptySet` ကို return လုပ်ပြီး၊ backend တစ်ခုမှ support မလုပ်လျှင် `SignalError::Unsupported` ကို return လုပ်သည်။
- `set` သည် actually armed signal set ကို return လုပ်သည်။
- `recv` သည် next event အတွင့် wait လုပ်ပြီး `ControlEvent::Reload` သို့မဟုတ် `ControlEvent::Shutdown(SignalKind)` ကို return လုပ်သည်။ Set များ intersection ရှိလျှင် signal ၎င်းကို `Reload` အဖြစ် handle လုပ်သောကြောင့် custom set များကို disjoint ထားသင့်ပြီး၊ အမှန်တရားအတွက် shutdown signal သည် reload သို့ degrade လွန်းသွားမည်။
- `recv` သည် `&mut self` ကို accept လုပ်သဖြင့်၊ handle တစ်ခုတည်းနှင့် await နှစ်ခုကို တစ်ပြိုင်နက် စတင်၍ မရနိုင်။ Driver သည် waker တစ်ခုတည်းသာ register လုပ်မည့် contract ကို type system က guarantee လုပ်ပေးသည်။
- `close` သည် listening handle ကို release လုပ်သည်။

### Cross-thread shutdown နှင့် reload flags

`ShutdownFlag` သည် `new`, `hit`, `kind`, `set`, `set_kind`, `reset`၊ နှင့် current executor ကို bind လုပ်သော `watch`, `watch_shutdown`, `watch_shutdown_all` တို့ကို ပေးအပ်သည်။

`ReloadFlag` သည် monotonically increasing generation counter ဖြစ်ပြီး `new`၊ `epoch`၊ `trigger`၊ `changed`၊ `watch` နှင့် `watch_set` ကိုပေးအပ်သည်။ `changed(&mut seen)` သည် generation တိုးလျှင် cursor ကို update လုပ်ပြီး `true` ကို return လုပ်သည်။ Thread များစားလက်တစ်ဦးစီ cursor ကိုတစ်ဦးချင်းစီသိမ်းဆည်း၍ reload တစ်ကြိမ်ကို independent observe လုပ်နိုင်ပြီး၊ polling နှစ်ကြိမ်ကြားတွင်ရောက်ရှိသော reload များသည် observation တစ်ကြိမ်လက်စွဲအဖြစ် merge လုပ်သော်လည်း generation value သည် မဆုံးရှုံးပါ။

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` နှင့် `watch_control_with` များသည် `SignalWatch` ကို return လုပ်သည်။ `watch_control_with` သည် `ControlEvent` callback ဖြင့် ဖောင်ရှားပြီး၊ `Control` ကို synchronously ဖွင့်ကာ event-by-event forward လုပ်ခြင်းနှင့် equivalent ဖြစ်သည်။ `SignalWatch` destructor တွင် task ကို detach လုပ်ပြီး monitoring ကို active တန်ပေးကာ ရှိတုန်း၊ `cancel`, `abort` သို့မဟုတ် `is_finished` ကို ခေါ်ဆို၍ actively disarm နှင့် status query လုပ်နိုင်သည်။

### Channel Bridge

`chan` feature ကို enable ဖြစ်လျှင် signals များကို `hio_chan` async stream သို့ forward လုပ်နိုင်သည်။

- `watch_to_chan` သည် signal set ကို ဖွင့်ပြီး `SignalKind` အသီးသီးကို caller ပေးအပ်ထားသော `MAsyncTx` တွင် write လုပ်သည်။
- `watch_chan` သည် `SignalKindChan` ကို return လုပ်သည်၊ ဆိုလိုသည်မှာ `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)` ဖြစ်သည်။
- `watch_control_chan` သည် `ControlChan` ကို return လုပ်သည်၊ ဆိုလိုသည်မှာ `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)` ဖြစ်သည်။
- `watch_shutdown_close`, `watch_shutdown_all_close` များသည် monitoring handle နှင့် channel close handle နှစ်ခုလုံးကို return လုပ်ပြီး shutdown စဉ် downstream သို့ notify လုပ်ရန် သုံးသည်။ ပထမဆုံး delivery, backend error သို့မဟုတ် cancel/abort monitoring များလည်း close ကို broadcast လုပ်သည်။

Receiver များအားလုံး release ဖြစ်သွားခြင်း သို့မဟုတ် `SignalWatch::cancel`/`abort` ကို ခေါ်ဆိုပြီးနောက်၊ forwarding task သည် next delivery တွင် သတ်ပေါ်မည်။

### Error

`SignalError` သည် state အမျိုးအစား ၄ မျိုးကို ခွဲခြားသည် - `Io` သည် underlying system error ကို transparently forward လုပ်သည်၊ `EmptySet` သည် empty signal set ကို ကိုယ်စားသည်၊ `Unsupported` သည် backend တွင် request ချသော signal ကို support မရှိဘူးဆိုတာကို ကိုယ်စားသည်၊ `NoRuntime` သည် current thread တွင် `hio_exec` execution context မှာ မဝင်သေးဘူးဆိုတာကို ကိုယ်စားပြီး၊ `From<SignalError> for io::Error` ကို implement လုပ်ထားသည်။

## Performance Benchmark အသေးစိတ်

${ ./bench/detail.md }
