# hio_signal

hio ची क्रॉस-प्लॅटफॉर्म प्रोसेस सिग्नल लिसनिंग, हॉट रीलोड आणि एलिगंट शटडाउन लायब्ररी.

वेगवेगळ्या ऑपरेटिंग सिस्टम्सच्या लोअर-लेव्हलमध्ये `hio_trait::SignalDriver` द्वारे एकसमान सिग्नल कॉन्ट्रॅक्ट उपलब्ध करून दिले जाते. त्याच्या आधारे, `hio_signal` प्लॅटफॉर्ममधील फरक लपवून स्थायी मल्टी-सिग्नल स्ट्रीम्स, एकदाची अॅसिंक्रोनस वेटिंग, एकसमान सर्व्हिस कंट्रोल फ्लो `Control`, थ्रेड्समधील लॉक-फ्री रीलोड आणि शटडाउन फ्लॅग्स तसेच सिंक्रोनाइझेशन-सशस्त्र कॉलबॅक लिसनिंग प्रदान करते.

रीलोड व शटडाउन करार स्तरावर दोन परस्परवैरी सिग्नल संच आहेत: Unix `SIGHUP` रीलोडसाठी वापरतो, Windows कन्सोल बंद करणारा इवेंट शटडाउनसाठी वापरतो. त्यामुळे डेमन बंद करणारे विंडो हॉट रीलोड समजू शकत नाही, नुकावणीही शटडाउन समजू शकत नाही.

`watch_with`, `ShutdownFlag::watch` किंवा `ReloadFlag::watch` कडे कॉल केल्यास परत येण्यापूर्वी ऑपरेशनल सिस्टम सिग्नल हँडलर नोंदवणी सिंक पूर्ण होते. परत येण्यानंतर तत्काळ आलेले सिग्नलही बॅकएंडने हँडल क्यूपमध्ये ठेवले जातात, असिंक टास्कची पहिली शेड्यूलिंगपूर्वीच्या विंडोमध्ये कधीही गमावले जात नाहीत.

## कार्यक्षमता मूल्यांकन

${ ./bench.md }

## मुख्य वैशिष्ट्ये

- नो-प्लॅटफॉर्म कंडिशनल कंपाइलेशन: `SignalDriver` आणि `SignalSet` यांच्यासाठी एकसमान पद्धतीने लिहिले जाते; केवळ `chan` फीचर (डीफॉल्टने बंद) `hio_chan` चॅनेल ब्रिज नियंत्रित करते.
- सलग प्रतीक्षा सिग्नल गमावत नाही: `Signal` आपल्या आयुऱ्यात सबस्क्राइब केलेले सिग्नल सतत लॉच करतो, दोन `recv` मधील अंतरात आलेले इव्हेंट पुढील प्रतीक्षेत तत्काळ परत येतात.
- एकसंगत कंट्रोल प्रवाह: `Control` एका `recv` मध्ये रीलोड व शटडाउन सिग्नल दोन्ही प्राप्त करतो, सिग्नल प्रकारानुसार `ControlEvent` म्हणून पार्स करतो; एकच सिग्नल दोन्ही संचात आल्यास रीलोड म्हणून हाताळलं जातं.
- क्रास-थ्रेड लॉक-मुक्त पोलिंग: `ShutdownFlag` एका बाइटच्या अटॉमिक स्थितीने शटडाउन झाले का आणि कोणता `SignalKind` हे नोंदवतो, `ReloadFlag` मोनोटोनिक वाढणाऱ्या युगांकद्वारे अनेक थ्रेड्स स्वतःचा कर्सर ठेवून रीलोड तपासतात.
- सिंक्रोनाइझेशन-सशस्त्र रेस-कंडिशन रोखणे: बॅकएंड लिसनिंग टास्क स्पॉन करण्यापूर्वी सुरू केली जाते; सध्याच्या थ्रेडमध्ये `hio_exec` एग्झिक्युटर चालत नसल्यास, हँडल त्वरित रिलीज करून `SignalError::NoRuntime` परत केले जाते.

## फाइल लेआउट

| फाइल                | मजकूर                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | पॅक-स्तरीय सार व जाहिर प्रतीद निर्यात.                                                            |
| `src/error.rs`      | `SignalError` त्रुटी व्याख्या व `io::Error` रुपांतरण.                                         |
| `src/signal.rs`     | टिकाऊ सिग्नल प्रवाह `Signal`, एकदाची असिंकप्रतीक्षा व एकसंगत कंट्रोल प्रवाह `Control`.                         |
| `src/flag.rs`       | शटडाउन फ्लॅग `ShutdownFlag`, रीलोड युगांक `ReloadFlag`, टास्क गार्ड `SignalWatch` व कॉलबॅक निरीक्षण. |
| `src/chan.rs`       | `chan` फीचरअंतर्गत चॅनेल ब्रिज, जो सिग्नल्स `hio_chan` स्ट्रीममध्ये पोस्ट करतो.                              |
| `examples/watch.rs` | सिम्युलेटेड बॅकएंडवर एकसंगत कंट्रोल प्रवाह, रीलोड युगांक पोलिंग व शटडाउन फ्लॅगचा डेमो.                          |

## वापर व इंटरफेस

```rust
//! निश्चित सिम्युलेटेड बॅकएंडवर एकसंगत सर्व्हिस कंट्रोल प्रवाह चालवा: एका [`Control`] हँडलने रीलोड व शटडाउन इव्हेंट डिस्पॅच करा,
//! [`ReloadFlag`] ने क्रास-थ्रेड रीलोड युगांक ट्रॅक करा, [`ShutdownFlag`] ने शटडाउन सिग्नल नोंदवा.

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

/// पोलिंग थ्रेड रीलोड सिग्नलची प्रतीक्षा करण्याची टाइमआउट मर्यादा.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // दोन्ही फ्लॅग शेअर्ड अटॉमिक स्थिती आहेत, वर्क थ्रेड स्वतंत्र कर्सरने रीलोड युगांक पोल करू शकतो, इक्झिक्यूटर हँडल
  // जपून ठेवतो; थ्रेड सुरू करण्यापूर्वी प्रारंभिक युगांक वाचा, थ्रेड उशिरा सुरू झाल्यास पहिली रीलोड गमावण्या टाळा.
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

  // एक कंट्रोल हँडल दोन्ही प्रकारचे सिग्नल समानांतर हाताळतो: रीलोड आल्यास चालू ठेव, शटडाउन आल्यास निघा.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // सिग्नल नोंदवणी पहिल्या await पूर्वी सिंक पूर्ण होते, परत येताच आलेले सिग्नल बॅकएंडने क्यूपमध्ये ठेवले जातात व गमावले जात नाहीत.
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

  // सिग्नल एक एक करून इंजेक्ट करा व दोन इंजेक्शनमधील अंतरात इक्झिक्यूटर चालवा, जेणेकरून प्रत्येक डिलिव्हरी स्वतंत्रपणे ऑब्झर्व्हेड होईल.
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

डेमो निश्चित सिम्युलेटेड बॅकएंडवर चालतो, आउटपुट `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` यांसारखं असतं. `polled` ही पोलिंग थ्रेडने ऑब्झर्व्हेड केलेली युगांक आहे, दुसरी रीलोड दिसण्यासाठी अधिक प्रतीक्षा करावी लागते, त्यामुळे `Some(1)` किंवा `Some(2)` असू शकते.

## इंटरफेस

### टिकाऊ सिग्नल प्रवाह

`Signal<D>` मध्ये `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` व `close` उपलब्ध आहेत.

- `open` संच रिक्त नसून सर्व सिग्नल सध्याच्या बॅकएंडकडे समर्थित आहेत हे कडकपणे तपासतो, अन्यथा वेगवेगळे `SignalError::EmptySet` किंवा `SignalError::Unsupported` परत येतात.
- `open_supported` विचारलेला संच बॅकएंड क्षमतेशी इंटरसेक्ट करतो, इंटरसेक्शन रिक्त असल्यास `SignalError::Unsupported` परत येतो; `shutdown` हे `SignalSet::TERM` शी संबंधित, `shutdown_all` हे `SignalSet::SHUTDOWN` शी, `reload` हे `SignalSet::RELOAD` शी.

### एकदाची असिंकप्रतीक्षा

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` व `reload` एका `await` दरम्यान हँडल आर्म करतात आणि परत येण्यास किंवा कॅन्सेल झाल्यास सोडतात. `wait_any` इनपुट संच कडकपणे तपासतो, इतर सुविधा फंक्शन सध्याच्या प्लॅटफॉर्मवर समर्थित उपसंचात अतिरुपण करतो.

### एकसंगत सर्व्हिस कंट्रोल प्रवाह

`Control<D>` एक रीलोड संच व एक शटडाउन संच एकाच निरीक्षण हँडलमध्ये मॅज करते.

- `open` डीफॉल्ट कॉम्बिनेशन वापरतो: `SignalSet::SHUTDOWN` शटडाउनसाठी, `SignalSet::RELOAD` रीलोडसाठी.
- `with_set` कस्टम दोन संच स्वीकारतो; युनियन रिक्त असल्यास `SignalError::EmptySet` परत येतो, बॅकएंडने एकही समर्थित नसल्यास `SignalError::Unsupported`.
- `set` खरं आर्म केलेले सिग्नल संच परत देतो.
- `recv` पुढील इव्हेंटची प्रतीक्षा करतो, `ControlEvent::Reload` किंवा `ControlEvent::Shutdown(SignalKind)` परत देतो. संचात ओव्हरलॅप असल्यास तो सिग्नल `Reload` म्हणून हाताळला जातो, त्यामुळे कस्टम संच एकमेकांपासून स्वतंत्र ठेवावेत, अन्यथा शटडाउन सिग्नल रीलोडमध्ये डीग्रेड होईल.
- `recv` मध्ये `&mut self` घेतले जाते; त्यामुळे एकाच हँडलवर एकाच वेळी दोन await सुरू करता येत नाहीत. ड्राइव्हर केवळ एकच वेकनर नोंदवतो, हा कॉन्ट्रॅक्ट टाइप सिस्टमद्वारे सुनिश्चित केला जातो.
- `close` निरीक्षण हँडल सोडतो.

### क्रास-थ्रेड शटडाउन व रीलोड फ्लॅग

`ShutdownFlag` मध्ये `new`, `hit`, `kind`, `set`, `set_kind`, `reset` तसेच सध्याच्या एग्झिक्युटरशी बाइंड केलेले `watch`, `watch_shutdown` आणि `watch_shutdown_all` उपलब्ध आहेत.

`ReloadFlag` ही मोनोटोनिक युगांक काउंटर आहे, `new`, `epoch`, `trigger`, `changed`, `watch` व `watch_set` पुरवते. `changed(&mut seen)` युगांक पुढे गेल्यावर कर्सर अपडेट करून `true` परत देतो; अनेक थ्रेड्स स्वतःचा कर्सर ठेवून समान रीलोड स्वतंत्रपणे ऑब्झर्व्ह करू शकतात, दोन पोलिंगमधील अंतरात आलेल्या अनेक रीलोड एकच ऑब्झर्वेशनमध्ये मॅज होतात, पण युगांक व्हॅल्यू गमावली जात नाही.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` आणि `watch_control_with` हे `SignalWatch` परत करतात. `watch_control_with` हे `ControlEvent` नुसार कॉलबॅक करते; ते `Control` सिंक्रोनसपणे सुरू करून प्रत्येक इव्हेंट पुढे फॉरवर्ड करण्यास समतुल्य आहे. `SignalWatch` डिस्ट्रक्ट होताना टास्क डिसकनेक्ट करते आणि लिसनिंग सक्रिय ठेवते; तसेच `cancel`, `abort` किंवा `is_finished` कॉल करून सक्रियपणे रक्षण हटवता किंवा स्थिती तपासता येते.

### चॅनेल ब्रिजिंग

`chan` फीचर सक्रिय केल्यानंतर, सिग्नल्स `hio_chan` अॅसिंक्रोनस स्ट्रीममध्ये फॉरवर्ड करता येतात.

- `watch_to_chan` सिग्नल सेट सुरू करते आणि प्रत्येक `SignalKind` कॉलरने दिलेल्या `MAsyncTx` मध्ये लिहिते.
- `watch_chan` हे `SignalKindChan` परत करते, म्हणजेच `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` हे `ControlChan` परत करते, म्हणजेच `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` आणि `watch_shutdown_all_close` हे लिसनिंग हँडलसह चॅनेल क्लोजर हँडलही परत करतात; शटडाउनवेळी डाउनस्ट्रीमला सूचित करण्यासाठी ते वापरले जाते. पहिला सिग्नल पोस्ट होताच, बॅकएंडमध्ये त्रुटी आल्यास किंवा लिसनिंग रद्द/अभॉर्ट केल्यास क्लोजर ब्रॉडकास्ट केले जाते.

रिसीव्हरकडील सर्व हँडल रिलीज झाल्यावर किंवा `SignalWatch::cancel`/`abort` कॉल केल्यानंतर, पुढच्या सिग्नल पोस्ट होताच फॉरवर्डिंग टास्क समाप्त होते.

### त्रुटी

`SignalError` चार प्रकारच्या स्थितींमध्ये विभागले जाते: `Io` लोअर-लेव्हल सिस्टम त्रुटी पारदर्शकपणे फॉरवर्ड करते, `EmptySet` रिकामा सिग्नल सेट दर्शवतो, `Unsupported` बॅकएंडमध्ये विचारलेला सिग्नल समर्थित नसल्याचे दर्शवतो, आणि `NoRuntime` सध्याच्या थ्रेडमध्ये `hio_exec` एग्झिक्युशन कॉन्टेक्स्ट नसल्याचे दर्शवतो. तसेच `From<SignalError> for io::Error` कार्यान्वित केले आहे.

## कार्यक्षमता मूल्यांकनाचा तपशील

${ ./bench/detail.md }
