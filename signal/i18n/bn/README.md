# hio_signal

hio-র ক্রস-প্ল্যাটফর্ম প্রসেস সিগন্যাল লিসেনিং, হট-রিলোড এবং ইভলি শাটডাউন লাইব্রেরি।

নিম্নস্তরে বিভিন্ন অপারেটিং সিস্টেম `hio_trait::SignalDriver`-এর মাধ্যমে বাহ্যিকভাবে একই সিগন্যাল চুক্তি প্রদান করে। এর ওপরে, `hio_signal` প্ল্যাটফর্মগত পার্থক্যগুলো ঢেকে দিয়ে স্থায়ী বহু-সিগন্যাল স্ট্রিম, একবারের অ্যাসিঙ্ক্রোনাস অপেক্ষা, একীকৃত পরিষেবা নিয়ন্ত্রণ স্ট্রিম `Control`, থ্রেড-জুড়ে লকবিহীন রিলোড ও শাটডাউন ফ্ল্যাগ, এবং সিঙ্ক্রোনাসভাবে সজ্জিত কলব্যাক লিসেনার প্রদান করে।

চুক্তি স্তরে রিলোড ও শাটডাউন মূলত দুটি পারস্পরিক বাদপ্রাপ্য সিগন্যাল সেট: Unix-এ `SIGHUP` দিয়ে রিলোড, Windows-এ কনসোল বন্ধ ইভেন্ট দিয়ে শাটডাউন। এজন্য ডেমন প্রসেস উইন্ডো বন্ধকে হট রিলোড হিসেবে ভুলবোঝা করবে না, আর হ্যাঙকে শাটডাউন হিসেবেও ভুলবোঝা করবে না।

`watch_with`, `ShutdownFlag::watch` বা `ReloadFlag::watch` কল করলে ফিরে আসার আগেই অপারেটিং সিস্টেম সিগন্যাল প্রসেসর নিবন্ধন সিঙ্ক্রোনাসভাবে সম্পন্ন হয়। সিগন্যাল ফিরিয়ে দেওয়ার পরেই পৌঁছালেও ব্যাকএন্ড তা হ্যান্ডেল কিউতে রাখবে, অ্যাসিঙ্ক টাস্কের প্রথম স্যুডিউলিংের পূর্বের এই জোয়াল পর্বে হারিয়ে যাবে না।

## কর্মদক্ষতা মূল্যায়ন

${ ./bench.md }

## মূল বৈশিষ্ট্যসমূহ

- প্ল্যাটফর্ম-নিরপেক্ষ শর্তভিত্তিক কম্পাইলেশন: সবকিছু `SignalDriver` ও `SignalSet`-কে লক্ষ্য করে লেখা হয়; কেবল `chan` ফিচারটি (ডিফল্টতে বন্ধ) `hio_chan` চ্যানেল ব্রিজ নিয়ন্ত্রণ করে।
- সাময়িক অপেক্ষায় সিগন্যাল হারায় না: `Signal` তার লাইফস্প্যান জুড়ে সাবস্ক্রাইব করা সিগন্যালগুলোকে কন্টিনিউয়ালি ল্যাচ রাখে; দুটি `recv`-এর মধ্যবর্তী পর্বে আগত ইভেন্ট পরের অপেক্ষায় দ্রুত ফিরিয়ে দেয়।
- একক কন্ট্রোল ফ্লো: `Control` একটি `recv`-এ রিলোড ও শাটডাউন সিগন্যাল একসঙ্গে গ্রহণ করে এবং সিগন্যাল ক্যাটাগরি অনুযায়ী `ControlEvent`-এর মধ্যে পার্স করে; একই সিগন্যাল দুটি সেটে একসঙ্গে পড়লে সেটি রিলোড হিসেবে ধরা হয়।
- ক্রস-থ্রেড লক-মুক্ত পোলিং: `ShutdownFlag` একটি সিঙ্গেল-বাইট অ্যাটমিক স্টেটে শাটডাউন হয়েছে কি না এবং নির্দিষ্ট `SignalKind` নথিভুক্ত রাখে; `ReloadFlag` মনোটনিকালি বৃদ্ধিমান ইপোচ ব্যবহার করে বহু থ্রেডকে স্বতন্ত্র কার্সর দিয়ে রিলোড যাচাই করতে দেয়।
- সিঙ্ক্রোনাস সজ্জা দিয়ে রেস-কন্ডিশন প্রতিরোধ: ব্যাকএন্ড লিসেনিং টাস্ক সৃষ্টির আগেই চালু করা হয়; বর্তমান থ্রেডে `hio_exec` এক্সিকিউটর চালু না থাকলে হ্যান্ডলটি অবিলম্বে মুক্ত করে `SignalError::NoRuntime` ফেরত দেওয়া হয়।

## ফাইল বিন্যাস

| ফাইল                | বিষয়বস্তু                                                                            |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | প্যাকেজ-স্তরের সারমর্ম ও পাবলিক সিম্বল এক্সপোর্ট।                                    |
| `src/error.rs`      | `SignalError` ত্রুটির সংজ্ঞা ও `io::Error` কনভার্সন।                             |
| `src/signal.rs`     | স্থায়ী সিগন্যাল স্ট্রিম `Signal`, একবারের অ্যাসিঙ্ক অপেক্ষা এবং একক কন্ট্রোল ফ্লো `Control`। |
| `src/flag.rs`       | শাটডাউন ফ্ল্যাগ `ShutdownFlag`, রিলোড ইপোচ `ReloadFlag`, টাস্ক গার্ড `SignalWatch` ও কলব্যাক লিসেনার। |
| `src/chan.rs`       | `chan` ফিচারের অধীনে চ্যানেল ব্রিজিং, যা সিগন্যালগুলোকে `hio_chan` স্ট্রিমে পৌঁছে দেয়।                              |
| `examples/watch.rs` | সিমুলেটেড ব্যাকএন্ডে একক কন্ট্রোল ফ্লো, রিলোড ইপোচ পোলিং ও শাটডাউন ফ্ল্যাগ চালানোর ডেমো। |

## ব্যবহার ও ইন্টারফেস

```rust
//! নিশ্চিত সিমুলেটেড ব্যাকএন্ডে একক সার্ভিস কন্ট্রোল ফ্লো চালান: একটি মাত্র [`Control`] হ্যান্ডেল দিয়ে রিলোড ও শাটডাউন ইভেন্ট ডিসপ্যাচ করা হয়,
//! [`ReloadFlag`] দিয়ে ক্রস-থ্রেড রিলোড ইপোচ ট্র্যাক করা হয়, আর [`ShutdownFlag`] দিয়ে শাটডাউন সিগন্যাল নথিভুক্ত করা হয়।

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

/// পোলিং থ্রেড রিলোড সিগন্যাল অপেক্ষার টাইমআউট সীমা।
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // দুটি ফ্ল্যাগই শেয়ারড অ্যাটমিক স্টেট; ওয়ার্কার থ্রেড স্বতন্ত্র কার্সর দিয়ে রিলোড ইপোচ পোল করতে পারে, এক্সিকিউটর হ্যান্ডেল ধরে রাখে
  // ; থ্রেড শুরুর আগে প্রাথমিক ইপোচ পড়তে হয়, যাতে থ্রেড দেরিতে শুরু হলে প্রথম রিলোড ছেড়ে না যায়।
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

  // একটি মাত্র কন্ট্রোল হ্যান্ডেল দুই ধরনের সিগন্যাল একসঙ্গে হ্যান্ডেল করে: রিলোড পেলে চালিয়ে যায়, শাটডাউন পেলে বের হয়ে যায়।
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // সিগন্যাল নিবন্ধন প্রথম `await`-এর আগেই সিঙ্ক্রোনাসভাবে সম্পন্ন হয়; ফিরে আসার পরেই আগত সিগন্যাল ব্যাকএন্ড কিউতে জমা হয়, হারায় না।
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

  // সিগন্যাল একেক করে ইনজেক্ট করা হয় এবং দুইবার ইনজেকশনের মাঝে এক্সিকিউটর চালানো হয়, যাতে প্রতিটি ডেলিভারি আলাদাভাবে পর্যবেক্ষিত হয়।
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

ডেমোটি একটি নিশ্চিত সিমুলেটেড ব্যাকএন্ডে চলে; আউটপুটের রূপ `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`। `polled` হলো পোলিং থ্রেড যে ইপোচ দেখল; দ্বিতীয় রিলোদ দেখতে বেশি অপেক্ষা করতে হয়, তাই এটি `Some(1)` বা `Some(2)` হতে পারে।

## ইন্টারফেস

### স্থায়ী সিগন্যাল স্ট্রিম

`Signal<D>`-এ `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ও `close` পাওয়া যায়।

- `open` কঠোরভাবে যাচাই করে যে সেট খালি নয় এবং সমস্ত সিগন্যাল বর্তমান ব্যাকএন্ডে সমর্থিত; অন্যথাক্রমে যথাক্রমে `SignalError::EmptySet` বা `SignalError::Unsupported` ফেরে।
- `open_supported` চাওয়া সেট ও ব্যাকএন্ড সক্ষমতার সংযোজক নিয়েছে; সংযোজক খালি হলে `SignalError::Unsupported` ফেরে; `shutdown` মানে `SignalSet::TERM`, `shutdown_all` মানে `SignalSet::SHUTDOWN`, `reload` মানে `SignalSet::RELOAD`।

### একবারের অ্যাসিঙ্ক অপেক্ষা

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ও `reload` একটি `await`-এর সময় হ্যান্ডেল আর্ম করে এবং ফেরা বা বাতিলের সময় মুক্তি দেয়। `wait_any` ইনপুট সেট কঠোরভাবে যাচাই করে; বাকি সুবিধাজনক ফাংশনগুলো স্বয়ংক্রিয়ভাবে বর্তমান প্ল্যাটফর্মে সমর্থিত উপসেটে ফিল্টার করে।

### একক সার্ভিস কন্ট্রোল ফ্লো

`Control<D>` একটি রিলোড সেট ও একটি শাটডাউন সেট একই লিসেনিং হ্যান্ডলে একীভূত করে।

- `open` ডিফল্ট সংযোগ ব্যবহার করে: `SignalSet::SHUTDOWN` শাটডাউনের জন্য, `SignalSet::RELOAD` রিলোডের জন্য।
- `with_set` কাস্টম দুটি সেট গ্রহণ করে; সংযোগ খালি হলে `SignalError::EmptySet`, ব্যাকএন্ড কোনোটিই সমর্থন না করলে `SignalError::Unsupported` ফেরে।
- `set` প্রকৃতপক্ষে আর্ম করা সিগন্যাল সেট ফেরত দেয়।
- `recv` পরবর্তী ইভেন্টের অপেক্ষা করে এবং `ControlEvent::Reload` বা `ControlEvent::Shutdown(SignalKind)` ফেরত দেয়। সেটের মধ্যে অন্তর্কর্ষ থাকলে সেই সিগন্যাল `Reload` হিসেবে ধরা হয়; তাই কাস্টম সেটগুলো পরস্পর-বাদপ্রাপ্য রাখা উচিত, নাহলে শাটডাউন সিগন্যাল রিলোডে ডাউনগ্রেড হয়ে যাবে।
- `recv`-এর জন্য `&mut self` গ্রহণ করা হয়; একই হ্যান্ডল দিয়ে একই সঙ্গে দুটি await শুরু করা যায় না, এবং ড্রাইভার কেবল একটি ওয়েক-আপার নিবন্ধন করবে—এই চুক্তি টাইপ সিস্টেম নিশ্চিত করে।
- `close` লিসেনিং হ্যান্ডেল মুক্তি দেয়।

### ক্রস-থ্রেড শাটডাউন ও রিলোড ফ্ল্যাগ

`ShutdownFlag`-এ `new`, `hit`, `kind`, `set`, `set_kind`, `reset`-এর পাশাপাশি বর্তমান এক্সিকিউটরের সঙ্গে বন্ড করা `watch`, `watch_shutdown` এবং `watch_shutdown_all` রয়েছে।

`ReloadFlag` একটি মনোটনিকালি ইপোচ কাউন্টার; এতে `new`, `epoch`, `trigger`, `changed`, `watch` ও `watch_set` আছে। `changed(&mut seen)` ইপোচ এগোলে কার্সর আপডেট করে `true` ফেরত দেয়; বহু থ্রেড স্বতন্ত্র কার্সর রেখে একই রিলোড স্বাধীনভাবে পর্যবেক্ষণ করতে পারে, দুই পোলিংয়ের মাঝে আগত একাধিক রিলোড একটি পর্যবেক্ষণে মিলে যায়, তবে ইপোচ মান হারায় না।

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` এবং `watch_control_with` `SignalWatch` ফেরত দেয়। `watch_control_with` `ControlEvent` অনুযায়ী কলব্যাক দেয়; এটি সিঙ্ক্রোনাসভাবে `Control` চালু করে প্রতিটি ইভেন্ট পাঠিয়ে দেওয়ার সমতুল্য। `SignalWatch` ডিস্ট্রাক্ট হলে টাস্কটি বিচ্ছিন্ন করে লিসেনিংটি কার্যকর রাখে; পাশাপাশি সক্রিয়ভাবে সুরক্ষা বাতিল করতে বা অবস্থা পরীক্ষা করতে `cancel`, `abort` অথবা `is_finished`-ও ডাকা যায়।

### চ্যানেল ব্রিজিং

`chan` ফিচার সক্রিয় করার পর সিগন্যালগুলোকে `hio_chan` অ্যাসিঙ্ক্রোনাস স্ট্রিমে ফরোয়ার্ড করা যায়।

- `watch_to_chan` একটি সিগন্যাল সেট খুলে প্রতিটি `SignalKind` কলকারীর প্রদত্ত `MAsyncTx`-এ লিখে।
- `watch_chan` একটি `SignalKindChan` ফেরত দেয়, অর্থাৎ `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`।
- `watch_control_chan` একটি `ControlChan` ফেরত দেয়, অর্থাৎ `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`।
- `watch_shutdown_close` এবং `watch_shutdown_all_close` একই সঙ্গে লিসেনিং হ্যান্ডল ও চ্যানেল ক্লোজার হ্যান্ডল ফেরত দেয়, যা শাটডাউনের সময় ডাউনস্ট্রিমকে অবহিত করতে ব্যবহৃত হয়; প্রথম ডেলিভারি, ব্যাকএন্ড ত্রুটি অথবা লিসেনিং বাতিল/বন্ধ হলেই ক্লোজার ব্রডকাস্ট করা হয়।

রিসিভার পক্ষের সব হ্যান্ডল মুক্ত হলে অথবা `SignalWatch::cancel`/`abort` ডাকা হলে, পরবর্তী ডেলিভারিতে ফরোয়ার্ডিং টাস্কটি শেষ হয়ে যায়।

### ত্রুটি

`SignalError` চার ধরনের অবস্থা আলাদা করে: `Io` নিম্নস্তরের সিস্টেম ত্রুটি স্বচ্ছভাবে ফরোয়ার্ড করে, `EmptySet` শূন্য সিগন্যাল সেট নির্দেশ করে, `Unsupported` ব্যাকএন্ড অনুরোধকৃত সিগন্যাল সমর্থন করে না বলে জানায়, আর `NoRuntime` বর্তমান থ্রেড `hio_exec` এক্সিকিউশন কনটেক্স্টে নেই বলে নির্দেশ করে; এটি `From<SignalError> for io::Error`-ও বাস্তবায়ন করে।

## কর্মদক্ষতা মূল্যায়নের বিস্তারিত

${ ./bench/detail.md }
