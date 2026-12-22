# hio_signal

hio की क्रॉस-प्लेटफ़ॉर्म प्रोसेस सिग्नल लिसनिंग, हॉट रीलोड और इलिगेंट शटडाउन लाइब्रेरी।

नीचे की स्तर पर अलग-अलग ऑपरेटिंग सिस्टम `hio_trait::SignalDriver` के ज़रिए बाहरी तौर पर एक यूनिफ़ाइड सिग्नल कॉन्ट्रैक्ट प्रदान करते हैं। इसके ऊपर, `hio_signal` प्लेटफ़ॉर्म के अंतर को छिपाता है और ड्यूरेबल मल्टी-सिग्नल स्ट्रीम, वन-टाइम एसिंक्रोनस वेटिंग, यूनिफ़ाइड सर्विस कंट्रोल फ़्लो `Control`, क्रॉस-थ्रेड लॉक-फ़्री रीलोड और शटडाउन फ़्लैग, तथा सिंक्रोनस आर्म्ड कॉलबैक लिसनिंग प्रदान करता है।

रीलोड और शटडाउन अनुबंध स्तर पर दो परस्पर विलोपी सिग्नल सेट हैं: Unix `SIGHUP` से रीलोड करता है, Windows कंसोल बंद होने की घटना से शटडाउन करता है। डीमन प्रक्रियाएँ इस प्रकार विंडो बंद होने को गलती से हॉट रीलोड नहीं मानतीं, न ही हैंगअप को गलती से शटडाउन।

`watch_with`, `ShutdownFlag::watch` या `ReloadFlag::watch` का बुलाया जाने पर लौटने से पहले ऑपरेटिंग सिस्टम सिग्नल हैंडलर रजिस्ट्रेशन सिंक्रोनस रूप से पूर्ण हो जाता है। यदि सिग्नल लौटने के तुरंत बाद आ जाए, तो भी बैकएंड इसे हैंडल कतार में डालेगा, और असिंक्रोनस टास्क की प्रथम शेड्यूलिंग से पहले के अंतराल में वह नहीं खोएगा।

## परफ़ॉर्मेंस मूल्यांकन

${ ./bench.md }

## मुख्य विशेषताएँ

- कोई प्लेटफ़ॉर्म-कंडीशनल कंपाइलेशन नहीं: सब कुछ `SignalDriver` और `SignalSet` के लिए यूनिफ़ाइड रूप में लिखा जाता है, केवल `chan` फ़ीचर (डिफ़ॉल्ट रूप से बंद) `hio_chan` चैनल ब्रिजिंग को नियंत्रित करता है।
- लगातार वेटिंग में सिग्नल नहीं खोते: `Signal` अपने जीवनकाल में सब्सक्राइब किए सिग्नलों को लगातार लैच करता रहता है; दो `recv` के बीच आने वाली घटना अगली वेटिंग में तुरंत लौटती है।
- समान नियंत्रण फ़्लो: `Control` एक ही `recv` से एक साथ रीलोड और शटडाउन सिग्नल प्राप्त करता है, सिग्नल श्रेणी के अनुसार `ControlEvent` में पार्स करता है; जब एक ही सिग्नल दोनों सेट में एक साथ पड़े तो उसे `Reload` के रूप में संभाला जाता है।
- क्रॉस-थ्रेड लॉक-फ्री पोलिंग: `ShutdownFlag` सिंगल-बाइट एटॉमिक स्थिति से शटडाउन की स्थिति तथा विशिष्ट `SignalKind` दर्ज करता है; `ReloadFlag` एकदुर्दिशीय बढ़ते इपॉक का उपयोग करके कई थ्रेड्स को स्वतंत्र कर्सर बनाए रखने की अनुमति देता है ताकि वे रीलोड जांच सकें।
- सिंक्रोनस आर्म्ड से रेस-कंडीशन रोक: बैकएंड लिसनिंग टास्क डीवाइज़ेशन से पहले खोल दी जाती है; यदि वर्तमान थ्रेड ने `hio_exec` एक्ज़ीक्यूटर नहीं चलाया है, तो हैंडल तुरंत रिलीज़ कर दिया जाता है और `SignalError::NoRuntime` लौटाया जाता है।

## फ़ाइल लेआउट

| फ़ाइल               | विषय                                                                               |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | पैकेज-स्तरीय सारांश और सार्वजनिक चिह्न निर्यात।                                     |
| `src/error.rs`      | `SignalError` त्रुटि परिभाषा और `io::Error` रूपांतरण।                              |
| `src/signal.rs`     | स्थायी सिग्नल स्ट्रीम `Signal`, एक-बार असिंक्रोनस वेटिंग और समान नियंत्रण फ़्लो `Control`। |
| `src/flag.rs`       | शटडाउन फ्लैग `ShutdownFlag`, रीलोड इपॉक `ReloadFlag`, टास्क गार्ड `SignalWatch` और कॉलबैक निगरानी। |
| `src/chan.rs`       | `chan` फ़ीचर के तहत चैनल ब्रिजिंग, जो सिग्नल को `hio_chan` स्ट्रीम में डिलीवर करती है।                              |
| `examples/watch.rs` | सिमुलेटेड बैकएंड पर समान नियंत्रण फ़्लो, रीलोड इपॉक पोलिंग और शटडाउन फ्लैग का डेमो। |

## उपयोग और इंटरफ़ेस

```rust
//! निर्धारित सिमुलेटेड बैकएंड पर समान सेवा नियंत्रण फ़्लो चलाएँ: एकल [`Control`] हैंडल से रीलोड और शटडाउन इवेंट डिस्पैच करें,
//! [`ReloadFlag`] से क्रॉस-थ्रेड रीलोड इपॉक ट्रैक करें, [`ShutdownFlag`] से शटडाउन सिग्नल दर्ज करें।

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

/// पोलिंग थ्रेड की रीलोड सिग्नल प्रतीक्षा की टाइमाउट सीमा।
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // दोनों फ्लैग साझा एटॉमिक स्थिति हैं; वर्क थ्रेड स्वतंत्र कर्सर से रीलोड इपॉक पोल कर सकते हैं, एक्ज़ीक्यूटर
  // लिसनिंग हैंडल बनाए रखता है; थ्रेड शुरू करने से पहले प्रारंभिक इपॉक पढ़ लें, ताकि थ्रेड देरी से शुरू होने पर पहला रीलोड न छूटे।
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

  // एकल नियंत्रण हैंडल दोनों प्रकार के सिग्नल एक साथ संभालता है: रीलोड मिलने पर चलते रहें, शटडाउन मिलने पर बाहर निकलें।
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // सिग्नल रजिस्ट्रेशन प्रथम await से पहले सिंक्रोनस रूप से पूर्ण होता है; लौटने के तुरंत बाद आने वाले सिग्नल बैकएंड द्वारा कतार में डाले जाएंगे और नहीं खोएंगे।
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

  // सिग्नल एक-एक करके इंजेक्ट करें और दो इंजेक्शन के बीच एक्ज़ीक्यूटर चलाएँ, यह सुनिश्चित करें कि हर डिलीवरी अलग से देखी जाए।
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

डेमो एक निर्धारित सिमुलेटेड बैकएंड पर चलाता है; आउटपुट इस प्रकार दिखता है `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`। `polled` पोलिंग थ्रेड द्वारा देखे गए इपॉक है; अधिक देर तक प्रतीक्षा करने पर ही दूसरा रीलोड दिखेगा, अतः यह `Some(1)` या `Some(2)` हो सकता है।

## इंटरफ़ेस

### स्थायी सिग्नल स्ट्रीम

`Signal<D>` में `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` और `close` उपलब्ध हैं।

- `open` कठोरता से जांचता है कि सेट खाली नहीं है और सभी सिग्नल वर्तमान बैकएंड द्वारा समर्थित हैं, वरना क्रमशः `SignalError::EmptySet` या `SignalError::Unsupported` लौटाता है।
- `open_supported` अनुरोधित सेट और बैकएंड क्षमता का सामान्य भाग (इंटरसेक्शन) निकालता है; इंटरसेक्शन खाली होने पर `SignalError::Unsupported` लौटाता है; `shutdown` `SignalSet::TERM` से, `shutdown_all` `SignalSet::SHUTDOWN` से, `reload` `SignalSet::RELOAD` से मेल खाता है।

### एक-बार असिंक्रोनस वेटिंग

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` और `reload` एकल `await` के दौरान हैंडल आर्म करते हैं और लौटने या रद्द होने पर रिलीज़ करते हैं। `wait_any` इनपुट सेट की कठोर जांच करता है; बाकी सुविधा फंक्शन वर्तमान प्लेटफ़ॉर्म द्वारा समर्थित उपसमूह में स्वतः छँटाई करते हैं।

### समान सेवा नियंत्रण फ़्लो

`Control<D>` एक रीलोड सेट और एक शटडाउन सेट को एक ही लिसनिंग हैंडल में मर्ज करता है।

- `open` डिफ़ॉल्ट संयोजन का उपयोग करता है: `SignalSet::SHUTDOWN` शटडाउन के लिए, `SignalSet::RELOAD` रीलोड के लिए।
- `with_set` कस्टम दो सेट स्वीकार करता है; यूनियन खाली होने पर `SignalError::EmptySet` लौटाता है, बैकएंड किसी का भी समर्थन न करे तो `SignalError::Unsupported` लौटाता है।
- `set` वास्तव में आर्म किए गए सिग्नल सेट लौटाता है।
- `recv` अगली घटना की प्रतीक्षा करता है और `ControlEvent::Reload` या `ControlEvent::Shutdown(SignalKind)` लौटाता है। जब सेट में सामान्य भाग हो तो वह सिग्नल `Reload` के रूप में संभाला जाता है; अतः कस्टम सेट असमान (डिसजॉइंट) रहने चाहिए, वरना शटडाउन सिग्नल रीलोड में डीग्रेड हो जाएगा।
- `recv` `&mut self` लेता है, इसलिए एक ही हैंडल से एक साथ दो `await` शुरू नहीं किए जा सकते; ड्राइवर केवल एक वक़नर रजिस्टर करने का कॉन्ट्रैक्ट टाइप सिस्टम द्वारा गारंटी देता है।
- `close` लिसनिंग हैंडल रिलीज़ करता है।

### क्रॉस-थ्रेड शटडाउन और रीलोड फ्लैग

`ShutdownFlag` में `new`, `hit`, `kind`, `set`, `set_kind`, `reset` के साथ-साथ वर्तमान एक्ज़ीक्यूटर से बाइंड होने वाले `watch`, `watch_shutdown` और `watch_shutdown_all` उपलब्ध हैं।

`ReloadFlag` एक एकदुर्दिशीय इपॉक काउंटर है, जिसमें `new`, `epoch`, `trigger`, `changed`, `watch` और `watch_set` उपलब्ध हैं। `changed(&mut seen)` इपॉक आगे बढ़ने पर कर्सर अपडेट करता है और `true` लौटाता है; कई थ्रेड्स स्वतंत्र कर्सर रखकर एक ही रीलोड को स्वतंत्र रूप से देख सकते हैं, दो पोलिंग के बीच आने वाले कई रीलोड एक ही ऑब्ज़र्वेशन में मर्ज हो जाते हैं, परंतु इपॉक मान नहीं खोता।

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` और `watch_control_with` से `SignalWatch` लौटाया जाता है। `watch_control_with` `ControlEvent` पर कॉलबैक देता है, जो `Control` को सिंक्रोनस रूप से खोलकर हर इवेंट को फ़ॉरवर्ड करने के बराबर है। `SignalWatch` डिस्ट्रक्ट होने पर टास्क अलग कर दिया जाता है और लिसनिंग सक्रिय रहती है; `cancel`, `abort` या `is_finished` कॉल कर सक्रिय रूप से अनआर्म्ड किया जा सकता है और स्टेटस जाँचा जा सकता है।

### चैनल ब्रिजिंग

`chan` फ़ीचर को इनेबल करने के बाद, सिग्नल को `hio_chan` एसिंक्रोनस स्ट्रीम में फ़ॉरवर्ड किया जा सकता है।

- `watch_to_chan` सिग्नल सेट खोलता है और हर `SignalKind` को कॉलर द्वारा प्रदान किए गए `MAsyncTx` में लिखता है।
- `watch_chan` से `SignalKindChan` लौटता है, यानी `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`।
- `watch_control_chan` से `ControlChan` लौटता है, यानी `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`।
- `watch_shutdown_close` और `watch_shutdown_all_close` एक साथ लिसनिंग हैंडल और चैनल क्लोज़ हैंडल लौटाते हैं, ताकि शटडाउन के समय डाउनस्ट्रीम को सूचित किया जा सके; पहली डिलीवरी, बैकएंड एरर या लिसनिंग कैंसल/एबॉर्ट होने पर क्लोज़ इवेंट ब्रॉडकास्ट होता है।

रिसीवर साइड के सभी हैंडल रिलीज़ होने या `SignalWatch::cancel`/`abort` कॉल होने के बाद, फ़ॉरवर्डिंग टास्क अगली डिलीवरी पर समाप्त हो जाता है।

### त्रुटि

`SignalError` चार प्रकार की स्थितियों में अंतर करता है: `Io` नीचे की स्तर के सिस्टम एरर को पारदर्शी रूप से फ़ॉरवर्ड करता है, `EmptySet` खाली सिग्नल सेट को दर्शाता है, `Unsupported` बताता है कि बैकएंड अनुरोधित सिग्नल को सपोर्ट नहीं करता, और `NoRuntime` बताता है कि वर्तमान थ्रेड `hio_exec` एक्ज़ीक्यूशन कॉन्टेक्स्ट में नहीं है; साथ ही `From<SignalError> for io::Error` भी लागू किया गया है।

## परफ़ॉर्मेंस मूल्यांकन का विवरण

${ ./bench/detail.md }
