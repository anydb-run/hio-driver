# hio_signal

hio యొక్క క్రాస్-ప్లాట్‌ఫారమ్ ప్రాసెస్ సిగ్నల్ లిస్నింగ్, హాట్-రీలోడ్, మరియు ఎలిగెంట్ షట్‌డౌన్ లైబ్రరీ.

అధోలేయంలోని వివిధ ఆపరేటింగ్ సిస్టమ్‌లు `hio_trait::SignalDriver` ద్వారా బాహ్యంగా ఏకీకృత సిగ్నల్ కాంట్రాక్ట్‌ను అందిస్తాయి. దీనిపై ఆధారపడి, `hio_signal` ప్లాట్‌ఫారమ్ తేడాలను దాచి, స్థిర బహుళ-సిగ్నల్ స్ట్రీమ్‌లు, ఒకసారి మాత్రమే అసింక్ అవైట్, ఏకీకృత సర్వీస్ కంట్రోల్ ఫ్లో `Control`, క్రాస్-థ్రెడ్ లాక్-ఫ్రీ రీలోడ్ మరియు షట్‌డౌన్ ఫ్లాగ్‌లు, అలాగే సింక్‌రోనస్ అర్మ్డ్ కాల్‌బ్యాక్ లిస్నింగ్‌ను అందిస్తుంది.

రీలోడ్ మరియు నిలిపివేత ఒప్పంద స్థరంలో రెండు పరస్పర-నిషేధ సిగ్నల్ సెట్లు: Unix `SIGHUP`తో రీలోడ్, Windows కన్సోల్ మూసివేత ఇవెంట్‌తో నిలిపివేత. అందువల్ల డీమన్ విండో మూసివేతను హోట్ రీలోడ్‌గా తప్పుగా గుర్తించదు, అలాగే హాంగ్‌అప్‌ను నిలిపివేతగా తప్పుగా గుర్తించదు.

`watch_with`, `ShutdownFlag::watch` లేదా `ReloadFlag::watch` పిలవడం రిటర్న్ ముందు సింక్రోనస్‌గా ఆపరేటింగ్ సిస్టమ్ సిగ్నల్ హ్యాండలర్ నమోదును పూర్తి చేస్తుంది. రిటర్న్ తర్వాత వెంటనే సిగ్నల్ వస్తే, బ్యాక్‌ఎండ్ దాన్ని హ్యాండల్ క్యూలో అమర్చుతుంది, అసింక్ టాస్క్ మొదటి సెడ్యూలింగ్ ముందు ఉన్న ఖాళీ విండావులో కోల్పోదు.

## పనితీరు మూల్యాంకనం

${ ./bench.md }

## ప్రధాన లక్షణాలు

- ప్లాట్‌ఫారమ్-నిరపేక్ష కండీషనల్ కంపైలేషన్ లేదు: `SignalDriver` మరియు `SignalSet`లను లక్ష్యంగా చేసుకుని ఏకీకృతంగా రాస్తారు; `hio_chan` చానెల్ బ్రిడ్జింగ్‌ను నియంత్రించేది కేవలం `chan` ఫీచర్‌నే (డిఫాల్ట్‌గా ఆఫ్).
- నిరంతర వేచివుండడంలో సిగ్నల్ కోల్పోదు: `Signal` సొంత లైఫ్‌సపాన్‌లో సభ్యత్వం తీసుకున్న సిగ్నల్‌లను నిరంతరం లాచ్ చేస్తుంది, రెండు `recv` మధ్య వచ్చిన ఇవెంట్లు తదుపరి వేచివుండకే వెంటనే రిటర్న్ అవుతాయి.
- యూనిఫైడ్ కంట్రోల్ ఫ్లో: `Control` ఒక `recv`తో రీలోడ్ మరియు నిలిపివేత సిగ్నల్‌లను ఎక్కువగా అందుకుంటుంది, సిగ్నల్ రకం ఆధారంగా `ControlEvent`గా విశ్లేషిస్తుంది; ఒకే సిగ్నల్ రెండు సెట్లలోనూ ఉంటే రీలోడ్‌గా చూస్తుంది.
- క్రాస్-థ్రెడ్ లాక్‌ఫ్రీ పోలింగ్: `ShutdownFlag` ఒక బైట్ అటామిక్ స్టేట్‌తో నిలిపివేత జరిగిందో లేదో మరియు నిర్దిష్ట `SignalKind`ను నమోదు చేస్తుంది, `ReloadFlag` బర్హావించే జనరేషన్‌తో బహుళ థ్రెడ్లు ప్రత్యేక కర్సర్‌లతో రీలోడ్‌ను పర్యవేక్షిస్తాయి.
- సింక్‌రోనస్ అర్మ్డ్ రేస్-కండిషన్ నివారణ: బ్యాక్‌ఎండ్ లిస్నింగ్‌ను టాస్క్ స్పాన్ చేయడానికి ముందే ప్రారంభిస్తారు; ప్రస్తుత థ్రెడ్‌లో `hio_exec` ఎగ్జిక్యూటర్ నడవకపోతే, హ్యాండిల్‌ను వెంటనే విడుదల చేసి `SignalError::NoRuntime`ను తిరిగి ఇస్తుంది.

## ఫైల్ అమరిక

| ఫైల్                | విషయం                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | ప్యాకేజీ స్థాయి సమగ్రం మరియు పబ్లిక్ సింబల్ ఎగుమతులు.                                                            |
| `src/error.rs`      | `SignalError` ఎర్రర్ నిర్వచనం మరియు `io::Error` మార్పిడి.                                         |
| `src/signal.rs`     | శాశ్వత సిగ్నల్ స్ట్రీమ్ `Signal`, ఒక్కసరి అసింక్ వేచివుండడం మరియు యూనిఫైడ్ కంట్రోల్ ఫ్లో `Control`.                         |
| `src/flag.rs`       | నిలిపివేత ఫ్లాగ్ `ShutdownFlag`, రీలోడ్ జనరేషన్ `ReloadFlag`, టాస్క్ గార్డ్ `SignalWatch` మరియు కాల్‌బ్యాక్ పర్యవేక్షణ. |
| `src/chan.rs`       | `chan` ఫీచర్ కింద చానెల్ బ్రిడ్జింగ్; సిగ్నల్‌లను `hio_chan` స్ట్రీమ్‌లుగా డెలివర్ చేస్తుంది.                              |
| `examples/watch.rs` | సిమ్యులేషన్ బ్యాక్‌ఎండ్‌పై యూనిఫైడ్ కంట్రోల్ ఫ్లో, రీలోడ్ జనరేషన్ పోలింగ్ మరియు నిలిపివేత ఫ్లాగ్ డెమో.                          |

## ఉపయోగం మరియు ఇంటర్ఫేస్

```rust
//! డిటర్మినిస్టిక్ సిమ్యులేషన్ బ్యాక్‌ఎండ్‌పై యూనిఫైడ్ సర్వీస్ కంట్రోల్ ఫ్లోను నడుపుతారు: ఒకే [`Control`] హ్యాండల్‌తో రీలోడ్ మరియు నిలిపివేత ఇవెంట్‌లను విభజిస్తారు,
//! [`ReloadFlag`]తో క్రాస్-థ్రెడ్ రీలోడ్ జనరేషన్‌ను పర్యవేక్షిస్తారు, [`ShutdownFlag`]తో నిలిపివేత సిగ్నల్‌ను నమోదు చేస్తారు.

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

/// పోలింగ్ థ్రెడ్ రీలోడ్ సిగ్నల్ కోసం వేచివుండే టైమావుట్ పరిమితి.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // రెండు ఫ్లాగ్‌లూ షేర్డ్ అటామిక్ స్టేట్; వర్క్ థ్రెడ్లు స్వతంత్ర కర్సర్‌లతో రీలోడ్ జనరేషన్‌ను పోల్ చేయవచ్చు, ఎక్జెక్యూటర్
  // పర్యవేక్షణ హ్యాండల్‌లను కొనీంది; థ్రెడ్‌ను ప్రారంభించే ముందు తొలి జనరేషన్‌ను చదవడం ద్వారా థ్రెడ్ ఆలస్యంగా ప్రారంభమై మొదటి రీలోడ్‌ను మిస్ అవడాన్ని నివారించవచ్చు.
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

  // ఒకే కంట్రోల్ హ్యాండల్ రెండు రకాల సిగ్నల్‌లను హ్యాండుల్ చేస్తుంది: రీలోడ్ వస్తే కొనీండానికి, నిలిపివేత వస్తే సాగవడం.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // సిగ్నల్ నమోదు మొదటి await ముందు సింక్రోనస్‌గా పూర్తి అవుతుంది; రిటర్న్ తర్వాత వెంటనే వచ్చే సిగ్నల్‌లను బ్యాక్‌ఎండ్ క్యూలో ఉంచుతుంది కాబట్టి కోల్పోదు.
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

  // ఒక్కొక్కటిగా సిగ్నల్‌లను ఇంజెక్ట్ చేసి రెండు ఇంజెక్షన్ల మధ్య ఎక్జెక్యూటర్‌ను డ్రైవ్ చేయడం ద్వారా ప్రతి డెలివరీని ప్రత్యేకంగా పర్యవేక్షించేలా చేస్తుంది.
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

డెమో డిటర్మినిస్టిక్ సిమ్యులేషన్ బ్యాక్‌ఎండ్‌పై నడుస్తుంది, ఓపుట్ `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` రూపంలో ఉంటుంది. `polled` అనేది పోలింగ్ థ్రెడ్ గమనించిన జనరేషన్; ఎక్కువ సమయం వేచి ఉంటే రెండవ రీలోడ్‌ను చూస్తారు, కాబట్టి `Some(1)` లేదా `Some(2)` కావచ్చు.

## ఇంటర్ఫేస్

### శాశ్వత సిగ్నల్ స్ట్రీమ్

`Signal<D>` `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` మరియు `close`ను అందిస్తుంది.

- `open` సెట్ ఖాళీ కాకపోవడం మరియు అన్ని సిగ్నల్‌లు ప్రస్తుత బ్యాక్‌ఎండ్‌ద్వారా మద్దతు పొందడం అని సఖ్యంగా ఛేక్ చేస్తుంది, లేకపోతే వరుసగా `SignalError::EmptySet` లేదా `SignalError::Unsupported`ను రిటర్న్ చేస్తుంది.
- `open_supported` అభ్యర్థి సెట్‌ను బ్యాక్‌ఎండ్ అధికారాలతో ఇంటర్సెక్ట్ చేస్తుంది, ఇంటర్సెక్షన్ ఖాళీ అయితే `SignalError::Unsupported`ను రిటర్న్ చేస్తుంది; `shutdown` అనేది `SignalSet::TERM`కు సమానం, `shutdown_all` అనేది `SignalSet::SHUTDOWN`కు, `reload` అనేది `SignalSet::RELOAD`కు.

### ఒక్కసరి అసింక్ వేచివుండడం

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` మరియు `reload` ఒక `await` సమయంలో హ్యాండల్‌ను అర్మ్ చేసి రిటర్న్ లేదా క్యాన్సిల్ సమయంలో విడుదల చేస్తాయి. `wait_any` ఇన్‌పుట్ సెట్‌ను సఖ్యంగా ఛేక్ చేస్తుంది, మిగతా కన్వియెన్స్ ఫంక్షన్‌లు ప్రస్తుత ప్లాట్‌ఫారమ్‌కు మద్దతు ఉన్న అండాలుగా స్వయంచలితంగా ఫిల్టర్ చేస్తాయి.

### యూనిఫైడ్ సర్వీస్ కంట్రోల్ ఫ్లో

`Control<D>` ఒక రీలోడ్ సెట్‌ను మరియు ఒక నిలిపివేత సెట్‌ను ఒకే పర్యవేక్షణ హ్యాండల్‌లో మిక్స్ చేస్తుంది.

- `open` డిఫాల్ట్ కంబినేషన్‌ను ఉపయోగిస్తుంది: `SignalSet::SHUTDOWN` నిలిపివేత, `SignalSet::RELOAD` రీలోడ్.
- `with_set` కస్టమ్ రెండు సెట్లను అంగీకరిస్తుంది; యూనియన్ ఖాళీ అయితే `SignalError::EmptySet`ను, బ్యాక్‌ఎండ్ ఏదీ మద్దతు ఇవ్వకపోతే `SignalError::Unsupported`ను రిటర్న్ చేస్తుంది.
- `set` పరావailing అర్మ్ చేసిన సిగ్నల్ సెట్‌ను రిటర్న్ చేస్తుంది.
- `recv` తదుపరి ఇవెంట్ కోసం వేచి ఉండి, `ControlEvent::Reload` లేదా `ControlEvent::Shutdown(SignalKind)`ను రిటర్న్ చేస్తుంది. సెట్లకు ఇంటర్సెక్షన్ ఉంటే ఆ సిగ్నల్‌ను `Reload`‌గా చూస్తుంది, కాబట్టి కస్టమ్ సెట్లు సమానం కావటాన్ని నివారించాలి, లేకపోతే నిలిపివేత సిగ్నల్‌లు రీలోడ్‌గా డెగ్రేడ్ అవుతాయి.
- `recv`కు `&mut self` అవసరం; అందువల్ల ఒకే హ్యాండిల్‌తో ఒకేసారి రెండు await‌లను ప్రారంభించలేరు. డ్రైవర్ ఒకే ఒక్క వేక్‌నర్‌ను నమోదు చేసే కాంట్రాక్ట్‌ను టైప్ సిస్టమ్ నిర్ధారిస్తుంది.
- `close` పర్యవేక్షణ హ్యాండల్‌ను విడుదల చేస్తుంది.

### క్రాస్-థ్రెడ్ నిలిపివేత మరియు రీలోడ్ ఫ్లాగ్‌లు

`ShutdownFlag`లో `new`, `hit`, `kind`, `set`, `set_kind`, `reset` అలాగే ప్రస్తుత ఎగ్జిక్యూటర్‌కు బంధించే `watch`, `watch_shutdown`, `watch_shutdown_all` ఉంటాయి.

`ReloadFlag` ఒక బర్హావించే జనరేషన్ కౌంటర్; `new`, `epoch`, `trigger`, `changed`, `watch` మరియు `watch_set`ను అందిస్తుంది. `changed(&mut seen)` జనరేషన్ ముందుకు సాగినప్పుడు కర్సర్‌ను అప్డేట్ చేసి `true`ను రిటర్న్ చేస్తుంది; బహుళ థ్రెడ్లు ప్రత్యేక కర్సర్‌లను ధరించి ఒకే రీలోడ్‌ను స్వతంత్రంగా పర్యవేక్షించవచ్చు, రెండు పోలింగ్ల మధ్య వచ్చిన బహుళ రీలోడ్‌లను ఒక పర్యవేక్షణగా మిక్స్ చేస్తుంది, కానీ జనరేషన్ విలువ కోల్పోదు.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` మరియు `watch_control_with`లు `SignalWatch`ను తిరిగి ఇస్తాయి. `watch_control_with` `ControlEvent` ఆధారంగా కాల్‌బ్యాక్ చేస్తుంది; ఇది `Control`ను సింక్‌రోనస్‌గా తెరిచి, ప్రతి ఈవెంట్‌ను వరుసగా ఫార్వర్డ్ చేయడానికి సమానం. `SignalWatch` డీస్ట్రాక్టర్ అయినప్పుడు టాస్క్‌ను వేరు చేసి లిస్నింగ్‌ను చురుకుగా ఉంచుతుంది; అలాగే `cancel`, `abort` లేదా `is_finished`లను పిలిచి స్వయంగా రద్దు చేయవచ్చు లేదా స్థితిని తనిఖీ చేయవచ్చు.

### చానెల్ బ్రిడ్జింగ్

`chan` ఫీచర్‌ను సక్రియం చేసిన తర్వాత, సిగ్నల్‌లను `hio_chan` అసింక్ స్ట్రీమ్‌లుగా ఫార్వర్డ్ చేయవచ్చు.

- `watch_to_chan` సిగ్నల్ సెట్‌ను తెరిచి, ప్రతి `SignalKind`ను కాల్‌లర్ అందించిన `MAsyncTx`లోకి రాస్తుంది.
- `watch_chan` `SignalKindChan`ను తిరిగి ఇస్తుంది; అంటే `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` `ControlChan`ను తిరిగి ఇస్తుంది; అంటే `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close`, `watch_shutdown_all_close`లు లిస్నింగ్ హ్యాండిల్‌తో పాటు చానెల్ క్లోజ్ హ్యాండిల్‌ను కూడా తిరిగి ఇస్తాయి; షట్‌డౌన్ సమయంలో డౌన్‌స్ట్రీమ్‌కు సమాచారం ఇవ్వడానికి ఉపయోగపడుతుంది. మొదటి డెలివరీ, బ్యాక్‌ఎండ్ తప్పు లేదా లిస్నింగ్ రద్దు/అబార్ట్‌లలో ఏదైనా జరిగినప్పుడు క్లోజ్ బ్రాడ్‌కాస్ట్ అవుతుంది.

రిసీవర్ వైపున ఉన్నవన్నీ విడుదలైతే లేదా `SignalWatch::cancel`/`abort`ను పిలిస్తే, తదుపరి డెలివరీ సమయంలో ఫార్వర్డింగ్ టాస్క్ ముగుస్తుంది.

### ఎర్రర్లు

`SignalError` నాలుగు రకాల స్థితులను వేరు చేస్తుంది: `Io` అధోలేయం సిస్టమ్ తప్పులను పారదర్శకంగా ఫార్వర్డ్ చేస్తుంది; `EmptySet` ఖాళీ సిగ్నల్ సెట్‌ను సూచిస్తుంది; `Unsupported` బ్యాక్‌ఎండ్ అభ్యర్థించిన సిగ్నల్‌ను మద్దతు ఇవ్వదని సూచిస్తుంది; `NoRuntime` ప్రస్తుత థ్రెడ్ `hio_exec` ఎగ్జిక్యూషన్ కాంటెక్స్ట్‌లో లేదని సూచిస్తుంది. అలాగే `From<SignalError> for io::Error` అమలు చేయబడింది.

## పనితీరు మూల్యాంకన వివరాలు

${ ./bench/detail.md }
