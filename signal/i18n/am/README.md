# hio_signal

hio የባለብዙ መድረክ ፕሮሰስ ምልክት ምክትተል፣ ሞቃት እንደገና ጭነት እና ለስላሳ ማጥፋት ላይብረሪ።

በመሠረቱ የተለያዩ የኦፕሬቲንግ ሲስተሞች `hio_trait::SignalDriver`ን በመጠቀም ወደ ውጭ አንድ ዓይነት የምልክት ውሎችን ያቀርባሉ። በዚህ ላይ `hio_signal` የመድረክ ልዩነቶችን በመደበቅ ቀጣይነት ያላቸውን ብዙ ምልክት ፍሰቶች፣ አንድ ጊዜ የሚከናወን አሲንክሮኒስ ምታረት፣ አንድ ዓይነት የአገልግሎት ቁጥጥር ፍሰት `Control`፣ በቲራድ መካከል ሎክ የሌለው እንደገና ጭነት እና ማጥፋት ምልክቶች፣ እንዲሁም በሲንክሮናይዜሽን የተጠናከሩ ካልባክ ምክትተሎችን ያቀርባል።

ሆት ሬሎድ እና ማቋረጥ በዋና ሰገን ደረጃ ሁለት ያልተገናኙ ሰገን ስብስቦች ናቸው፡ Unix `SIGHUP`ን ለሬሎድ ይጠቀማል፣ Windows ደግሞ የኮንሶል ማቋረጥ ሂደትን ለማቋረጥ ይጠቀማል። ጋዳጭ ፕሮሰስ ስለዚህ ማቋረጥን ሆት ሬሎድ አይገምትም፣ የሰለጠፈንም ማቋረጥ አይገምትም።

`watch_with`፣ `ShutdownFlag::watch` ወይም `ReloadFlag::watch`ን ሲጠሩ፣ ንዑስ ሥርዓቱ የሰገን ሙከራን ገብታ-ጥገት ጋር ያጸድቃል። ሰገን ከመመለሱ በኋላ ከጥቂት ዋና ይጠግባለች፣ በኋላ ማምቤቅ በመስመር ቅደም-ተከተል ይቀመጣል፣ ከአሲንክሮነስ ስራ ቀዳሚ ስገራ በፊት ያለውን መስኮት ጊዜ አይጠፋም።

## የአፈጻጸም ግምገማ

${ ./bench.md }

## ዋና ባህሪያት

- የመድረክ ሁኔታ ላይ የተመሠረተ ኮምፓይል ማድረግ የለም፦ ሁሉም በ`SignalDriver` እና `SignalSet` ላይ ይጻፋል፤ `hio_chan` የቻናል ድልድይን የሚቆጣጠረው `chan` ባህሪ (በነባሪ የተዘጋ) ብቻ ነው።
- ቀጣይነት ያለው ጥረት ሰገን አይጠፋም፡ `Signal` በህይወት ዘመኑ ውስጥ ተመዝገቡ ሰገኖችን ቀጣይነት ያጸድቃል፣ በሁለት `recv` መካከል የደረሱ ሂደቶች በቀጣዩ ጥረት ወጥ ይመለሳሉ።
- ዋና ቁጥር ስትሪም፡ `Control` በአንድ `recv` ቀጥቶ ሆት ሬሎድ እና ማቋረጥ ሰገኖችን ይቀበላል፣ በሰገን ዓይነት ወደ `ControlEvent` ይቀየራል፤ አንድ ሰገን በሁለቱም ስብስቦች ውስጥ ከተገኘ በሬሎድ ይቆጠራል።
- የብዙ-መስመር ነቅሪ-ገብ ምርመራ፡ `ShutdownFlag` በአንድ ባይት አቶሚክ ሁነታ ማቋረጥ እና ዝርዝር `SignalKind`ን ይመዘግባል፣ `ReloadFlag` ደግሞ ዘግይቶ የሚጨምር ዘመን ይጠቀማል፣ ብዙ መስመሮች እያንዳንዳቸው የራሳቸውን ጋሪት ለሬሎድ ምርመራ ያሸግባሉ።
- በሲንክሮናይዜሽን የተጠናከረ የውድድር ሁኔታ መከላከያ፦ የኋላ ምክትተሉ ከተልዋ ሥራዎች መጀመር በፊት ይከፈታል፤ የአሁኑ ቲራድ `hio_exec` አፈጻጸም አልነበረውም ከሆነ፣ ሃንድልን ወዲያውኑ ይለቃል እና `SignalError::NoRuntime`ን ይመልሳል።

## የማስፋሻ ንጽሥፈት

| ማስፋሻ                | ተለጣፊ                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | የጋባድ ደረጃ አጫጭር እና ትክክለኛ ምልክት ግብ።                                                            |
| `src/error.rs`      | `SignalError` ስሌት ግምገማ እና `io::Error` ለውጥ።                                         |
| `src/signal.rs`     | ጸደይ ሰገን ስትሪም `Signal`፣ አንድ-ጊዜ አሲንክሮነስ ጥረት እና ዋና ቁጥር ስትሪም `Control`።                         |
| `src/flag.rs`       | ማቋረጥ ምልክት `ShutdownFlag`፣ ሆት ሬሎድ ዘመን `ReloadFlag`፣ ስራ ጋዳጭ `SignalWatch` እና ተመለሳ-ጥረት። |
| `src/chan.rs`       | በ`chan` ባህሪ ሥር የቻናል ድልድይ፣ ምልክቶችን ወደ `hio_chan` ፍሰት ይላካል።                              |
| `examples/watch.rs` | በሞከራ ኋላ ላይ ዋና ቁጥር ስትሪም፣ ሆት ሬሎድ ዘመን ምርመራ እና ማቋረጥ ምልክት የሚያሳይ ጋገብ።                          |

## መጠቀም እና መገናኛ

```rust
//! በወጥ ቀሪ ሞከራ ኋላ ላይ ዋና አገልግሎት ቁጥር ስትሪም ማሰራት፡ በአንድ [`Control`] ክብ-ቆንጫ ሆት ሬሎድ እና ማቋረጥ ሂደቶችን ማስተላለፍ፣
//! በ[`ReloadFlag`] ብዙ-መስመር ሆት ሬሎድ ዘመንን ማከታተል፣ በ[`ShutdownFlag`] ማቋረጥ ሰገንን መመዝገብ።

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

/// የምርመራ መስመር ለሬሎድ ሰገን ጥረት ወደፊት ጊዜ ገደብ።
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // ሁለቱም ምልክቶች የተጋላጭ አቶሚክ ሁነታ ናቸው፣ የሥራ መስመሮች ነፃ ጋሪቶችን በመጠቀም ሆት ሬሎድ ዘመንን ማሳያ፣ ሙከራ ማሰራችን ይገባል
  // ጥረት ክብ-ቆንጫ፤ መስመር ከመጀመር በፊት መነሻ ዘመን ያንበባለህ፣ መስመር በሚዘገው ጊዜ የመጀመሪያውን ሬሎድ እንዳትያያው።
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

  // አንድ ቁጥር ክብ-ቆንጫ ብዙ ሰገኖችን በአንድ ጊዜ ያያዛል፡ ሬሎድ ከተቀበለ ሥራ ይቀጥላል፣ ማቋረጥ ከተቀበለ ይወጣል።
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // የሰገን ምዝገባ ከመጀመሪያ await በፊት በገብታ-ጥገት ይጠናል፣ ከመመለሱ በኋላ ወጥ የደረሰ ሰገን በኋላ ማምቤቅ በምስር ቅደም-ተከተል ይቀመጣልና አይጠፋም።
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

  // ሰገኖችን አንድ-አንድ በመግባት እና በሁለቱ መግባቶች መካከል ሙከራ ማሰራችንን በማንቀሳቀስ፣ እያንዳንዱን መልሳ በቀላላ እንዲታይ አረጋግጥ።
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

ጋገቡ በወጥ ቀሪ ሞከራ ኋላ ላይ ይሠራል፣ ውጤት መልኩ `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` ነው። `polled` የምርመራ መስመር ያየው ዘመን ነው፣ ትቶም ጊዜ መጠንቅቆ የሁለተኛውን ሬሎድ ለማየት ስለሚያስፈልግ፣ `Some(1)` ወይም `Some(2)` ሊሆን ይችላል።

## መገናኛ

### ጸደይ ሰገን ስትሪም

`Signal<D>` `open`፣ `open_supported`፣ `ctrl_c`፣ `shutdown`፣ `shutdown_all`፣ `reload`፣ `set`፣ `recv` እና `close` ይሰጣል።

- `open` ስብስቡ ባዶ እንደሆነ እና ሁሉም ሰገኖች በአሁን ኋላ ማምቤቅ እንደሚደገፉ በጥብቅ ያረጋግጣል፣ ካልሆነ በተለየ `SignalError::EmptySet` ወይም `SignalError::Unsupported` ይመልሳል።
- `open_supported` የተጠየቀውን ስብስብ ከኋላ ማምቤቅ ክብረት ጋር ያጋጣል፣ መጋጠሙ ባዶ ሲሆን `SignalError::Unsupported` ይመልሳል፤ `shutdown` ለ `SignalSet::TERM`፣ `shutdown_all` ለ `SignalSet::SHUTDOWN`፣ `reload` ለ `SignalSet::RELOAD` ይገባል።

### አንድ-ጊዜ አሲንክሮነስ ጥረት

`ctrl_c`፣ `wait`፣ `wait_any`፣ `shutdown`፣ `shutdown_all` እና `reload` በአንድ `await` ጊዜ ክብ-ቆንጫ ያስገባሉና መመለስ ወይም ማቋረጥ ሲሆን ይተጠበቃሉ። `wait_any` የግቤት ስብስብ በጥብቅ ያረጋግጣል፣ ወዲሱ የመቸነት ተግባራት በአካላዊ ለፕላቶፉ የሚደገፉን ምንጩ ቅጅ በራስ-ስርዓት ያጣጥማሉ።

### ዋና አገልግሎት ቁጥር ስትሪም

`Control<D>` ሆት ሬሎድ ስብስብን ከማቋረጥ ስብስብ አንድ ጥረት ክብ-ቆንጫ ውስጥ ይገባሉ።

- `open` ወጥ ጥረት ይጠቀማል፡ `SignalSet::SHUTDOWN` ለማቋረጥ፣ `SignalSet::RELOAD` ለሬሎድ።
- `with_set` በራስ የተፈጠሩ ሁለት ስብስቦችን ይቀበላል፤ ስብስቦቹ ስብስብ ሲሆን `SignalError::EmptySet` ይመልሳል፣ ኋላ ማምቤቅ አንዱንም ሰገን ካላደገፈ `SignalError::Unsupported` ይመልሳል።
- `set` በእውነት የተገባው የሰገን ስብስብን ይመልሳል።
- `recv` ለቀጣዩ ሂደት ይጠበቃል፣ `ControlEvent::Reload` ወይም `ControlEvent::Shutdown(SignalKind)` ይመልሳል። ስብስቦች መጋጠም ሲኖር ያ ሰገን እንደ `Reload` ይቆጠራል፣ ስለዚህ በራስ የተፈጠሩ ስብስቦች አይጋጠሙ ማለት ይመረጣል፣ ካልሆነ ማቋረጥ ሰገን ወደ ሬሎድ ይቀንሳል።
- `recv` `&mut self`ን ይወስዳል፤ በአንድ ሃንድል ላይ በአንድ ጊዜ ሁለት await መጀመር አይቻልም። ድራይቨሩ አንድ የማነቃቂያ ማስታወሻ ብቻ እንደሚመዘግብ የዓይነት ሥርዓቱ ያረጋግጣል።
- `close` ጥረት ክብ-ቆንጫን ይተጠባሉ።

### ብዙ-መስመር ማቋረጥ እና ሆት ሬሎድ ምልክቶች

`ShutdownFlag` `new`፣ `hit`፣ `kind`፣ `set`፣ `set_kind`፣ `reset` እንዲሁም ከአሁኑ አፈጻጸም ጋር የሚያስተሳስሩትን `watch`፣ `watch_shutdown`፣ `watch_shutdown_all` ያቀርባል።

`ReloadFlag` ዘግይቶ የሚጨምር ዘመን ቁጣሪ ነው፣ `new`፣ `epoch`፣ `trigger`፣ `changed`፣ `watch` እና `watch_set` ይሰጣል። `changed(&mut seen)` ዘመን ሲጨምር ጋሪቱን ያዘጋጃል እና `true` ይመልሳል፤ ብዙ መስመሮች እያንዳንዳቸው ጋሪት ሲያሸግቡ አንድ ሬሎድ በነፃነት ማየት ይችላሉ፣ በሁለት ምርመራዎች መካከል የደረሱ ብዙ ሬሎዶች ወደ አንድ ተገለጫ ይገባሉ፣ ግን ዘመን ዋጋ አይጠፋም።

`watch_with`፣ `watch_shutdown_with`፣ `watch_shutdown_all_with`፣ `watch_reload_with` እና `watch_control_with` `SignalWatch`ን ይመልሳሉ። `watch_control_with` በ`ControlEvent` መሠረት ካልባክ ይሰጣል፤ ይህም `Control`ን በሲንክሮናስ ከፍቶ እያንዳንዱን ክስተት በተከታታይ ማስተላለፍ ጋር እኩል ነው። `SignalWatch` በሚጠናቀቅበት ጊዜ ተልዕኮውን ይለያያል፣ ምክትተሉን ግን ቀጣይነት ያለው ያደርገዋል፤ እንዲሁም `cancel`፣ `abort` ወይም `is_finished`ን በመጠቀም በእጅ መከላከያውን ማስወገድ እና ሁኔታውን መፈተሽ ይቻላል።

### የቻናል ድልድይ

`chan` ባህሪ ከተቀረጸ በኋላ፣ ምልክቶች ወደ `hio_chan` አሲንክሮኒስ ፍሰት ሊላኩ ይችላሉ።

- `watch_to_chan` የምልክት ስብስብን ይከፍታል፣ እያንዳንዱን `SignalKind` ደግሞ በጥሪ አድራጊው የቀረበውን `MAsyncTx` ውስጥ ይጽፋል።
- `watch_chan` `SignalKindChan`ን ይመልሳል፤ ይኸውም `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`።
- `watch_control_chan` `ControlChan`ን ይመልሳል፤ ይኸውም `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`።
- `watch_shutdown_close` እና `watch_shutdown_all_close` በአንድ ጊዜ የምክትተል ሃንድልን እና የቻናል መዝጊያ ሃንድልን ይመልሳሉ፤ ይህም ማጥፋት በሚከናወንበት ጊዜ ወደ ቀጣዩ ክፍል ለማሳወቅ ነው። የመጀመሪያው ምስጋጅ፣ የኋላ ሥርዓት ስህተት ወይም ምክትተሉ ሲሰረዝ/ሲቋረጥ መዝጊያውን ያሰራጫል።

ተቀባዮቹ ሁሉ ሃንድሎቻቸውን ከለቀቁ ወይም `SignalWatch::cancel`/`abort`ን ከጠሩ በኋላ፣ የማስተላለፍ ተልዕኮው በሚቀጥለው ምስጋጅ ይጠናቀቃል።

### ስሌት

`SignalError` አራት ዓይነት ሁኔታዎችን ይለያያል፦ `Io` የመሠረቱን የስርዓት ስህተት በግልጽ ያስተላልፋል፤ `EmptySet` ባዶ የምልክት ስብስብን ያመለክታል፤ `Unsupported` የኋላ ሥርዓቱ የሚጠየቀውን ምልክት እንደማይደግፍ ያመለክታል፤ `NoRuntime` ደግሞ የአሁኑ ቲራድ በ`hio_exec` የአፈጻጸም አውድ ውስጥ እንዳልገባ ያመለክታል። እንዲሁም `From<SignalError> for io::Error`ን ያገናዝባል።

## የአፈጻጸም ግምገማ ዝርዝር

${ ./bench/detail.md }
