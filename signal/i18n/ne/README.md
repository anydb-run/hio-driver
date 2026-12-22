# hio_signal

hio को क्रस-प्लेटफर्म प्रोसेस सिग्नल लिसनिङ, हट रीलोड र इलिगेन्ट शटडाउनका लागि लाइब्रेरी।

निचलो तहमा विभिन्न अपरेटिङ सिस्टमहरूले `hio_trait::SignalDriver` मार्फत एउटै सिग्नल अनुबंध उपलब्ध गराउँछन्। यसको आधारमा `hio_signal` ले प्लेटफर्म भिन्नताहरू लुकाउँदै स्थायी बहु-सिग्नल स्ट्रिम, एकपटकको एसिङ्क्रोनस प्रतीक्षा, एउटै सेवा नियन्त्रण प्रवाह `Control`, थ्रेडहरूबीच लकबिनाको रीलोड र शटडाउन फ्ल्याग, र सिङ्क्रोनस रूपमा सज्ज्यापत्ति गरिएका कलब्याक लिसनरहरू उपलब्ध गराउँछ।

रिलोड र शटडाउन अनुबंध तहमा दुई विलोम सिग्नल सङ्ग्रह हुन्: Unix ले `SIGHUP` रिलोडका लागि प्रयोग गर्छ, Windows ले कन्सोल बन्द घटना शटडाउनका लागि प्रयोग गर्छ। गार्डियन प्रक्रियाले त्यसैले बन्दाङ्कुलाई हट रिलोडको रूपमा गलत व्याख्या गर्दैन, र हँगअपलाई शटडाउनको रूपमा पनि गलत व्याख्या गर्दैन।

`watch_with`, `ShutdownFlag::watch` वा `ReloadFlag::watch` कल गर्दा रिटर्न हुनुअघि सञ्चार प्रणाली सिग्नल प्रक्रक पंजीकरण सिंक्रोनस रूपमा पूरा हुन्छ। रिटर्न पछि तुरुन्तै आउने सिग्नल पनि ब्याकएन्डले हैंडल कतुमा राख्छ, असिंक्रोनस कार्यको पहिलो शिड्युलइङअघिको खिडकी अवधिमा गुमाउँदैन।

## प्रदर्शन मूल्याङ्कन

${ ./bench.md }

## मुख्य विशेषताहरू

- प्लेटफर्म-निरपेक्ष कन्डिसनल कम्पाइलेसन: सबै कोड `SignalDriver` र `SignalSet` का लागि एउटै ढङ्गले लेखिन्छ; केवल `chan` फिचर (डिफल्ट रूपमा बन्द) ले `hio_chan` च्यानल ब्रिज नियन्त्रण गर्छ।
- निरन्तर प्रतीका गर्दा सिग्नल गुमाउँदैन: `Signal` ले आफ्नो जीवनकालभित्र सब्सक्राइभ्ड सिग्नलहरू निरन्तर ल्याच राख्छ, दुई `recv` बिचमा आउने घटनाहरू अर्को प्रतीका तुरुन्तै रिटर्न हुन्छन्।
- एकीकृत नियन्त्रण प्रवाह: `Control` ले एक `recv` ले रिलोड र शटडाउन सिग्नल एकैचोत ग्रहण गर्छ, सिग्नल वर्ग अनुसार `ControlEvent` मा पार्स गर्छ; एकै सिग्नल दुवै सङ्ग्रहमा पर्दा रिलोड रूपमा प्रक्रिया हुन्छ।
- क्रस-थ्रेड लक-रहित पोलीङ: `ShutdownFlag` ले एक-बाइट एटोमिक अवस्थाले शटडाउन भएको कि न भएको र विशिष्ट `SignalKind` दर्जन गर्छ, `ReloadFlag` ले एकान्त बढ्दो पुर्वले धेरै थ्रेडहरूले आफ्नै कर्सर राखेर रिलोड जाँच गर्न सक्ने गर्छ।
- सिङ्क्रोनस रूपमा सज्ज्यापत्ति गरेर रेस-कन्डिसनबाट बच्न: ब्याकएन्ड लिसनिङ टास्क स्पन भएकोभन्दा पहिले खोल्छ; यदि वर्तमान थ्रेडले `hio_exec` एक्जिक्युटर चलाएको छैन भने, ह्यान्डल तुरुन्तै रिलिज गरी `SignalError::NoRuntime` फर्काइन्छ।

## फाइल संरचना

| फाइल                | सामग्री                                                                             |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | पैकेज स्तरको सारांश र सार्वजनिक प्रतीक निर्यात।                                    |
| `src/error.rs`      | `SignalError` त्रुटि परिभाषा र `io::Error` रूपान्तरण।                              |
| `src/signal.rs`     | टिकाई सिग्नल प्रवाह `Signal`, एकपटक असिंक्रोनस प्रतीका र एकीकृत नियन्त्रण प्रवाह `Control`। |
| `src/flag.rs`       | शटडाउन प्रतीक `ShutdownFlag`, रिलोड पुर्व `ReloadFlag`, कार्य रक्षक `SignalWatch` र कलब्याक सुनवि। |
| `src/chan.rs`       | `chan` फिचरअन्तर्गतको च्यानल ब्रिज, जसले सिग्नलहरूलाई `hio_chan` स्ट्रिममा प्रेषण गर्छ।                              |
| `examples/watch.rs` | सिमुलेटेड ब्याकएन्डमा एकीकृत नियन्त्रण प्रवाह, रिलोड पुर्व पोलीङ र शटडाउन प्रतीकको प्रदर्शन। |

## प्रयोग र इन्टरफेस

```rust
//! निश्चित सिमुलेटेड ब्याकएन्डमा एकीकृत सेवा नियन्त्रण प्रवाह चलाउनु: एक [`Control`] हैंडलले रिलोड र शटडाउन घटनाहरू वितरण गर्छ,
//! [`ReloadFlag`] ले क्रस-थ्रेड रिलोड पुर्व ट्र्याक गर्छ, [`ShutdownFlag`] ले शटडाउन सिग्नल दर्जन गर्छ।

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

/// पोलीङ थ्रेडले रिलोड सिग्नलको लागि प्रतीका गर्दा टाइमआउट सीमा।
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // दुवै प्रतीकहरू साझा एटोमिक अवस्था हुन्, कार्य थ्रेडहरूले स्वतन्त्र कर्सरले रिलोड पुर्व पोलीङ गर्न सक्छन्, एक्स्युटेरले
  // सुनवि हैंडल राख्छ; थ्रेड सुरु गर्ने अघि प्रारम्भिक पुर्व पढ्नु, थ्रेड बिहाम सुरु भए पहिलो रिलोड गुमाउने बाट बच्न।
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

  // एक नियन्त्रण हैंडलले दुई प्रकारका सिग्नल एकैचोत प्रक्रिया गर्छ: रिलोड पाएँ चल्न जारी, शटडाउन पाएँ बाहिरिने।
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // सिग्नल पंजीकरण पहिलो await अघि सिंक्रोनस रूपमा पूरा हुन्छ, रिटर्न पछि तुरुन्तै आउने सिग्नल ब्याकएन्डले कतुमा राख्छ र गुमाउँदैन।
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

  // सिग्नलहरू एक-एक गरेर नज्याईन गर्छ र दुई नज्याईन बिच एक्स्युटेर चलाउँछ, प्रत्येक डिलिभरी एकल रूपमा अवलोकन हुने सुनिश्चित गर्छ।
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

प्रदर्शन निश्चित सिमुलेटेड ब्याकएन्डमा चल्छ, आउटपुट यसरी हुन्छ `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`। `polled` पोलीङ थ्रेडले अवलोकन गरेको पुर्व हो, दोस्रो रिलोड देख्न बढी प्रतीका हुनुपर्छ, त्यसैले `Some(1)` वा `Some(2)` हुन सक्छ।

## इन्टरफेस

### टिकाई सिग्नल प्रवाह

`Signal<D>` ले `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` र `close` प्रदान गर्छ।

- `open` ले सङ्ग्रह खाली नभएको र सबै सिग्नल वर्तमान ब्याकएन्डले समर्थन गरेको कडा रूपमा जाँच गर्छ, नत्र क्रमश: `SignalError::EmptySet` वा `SignalError::Unsupported` रिटर्न हुन्छ।
- `open_supported` ले अनुरोध सङ्ग्रह र ब्याकएन्ड क्षमताको छेदन निकाल्छ, छेदन खाली भए `SignalError::Unsupported` रिटर्न हुन्छ; `shutdown` ले `SignalSet::TERM` सँग, `shutdown_all` ले `SignalSet::SHUTDOWN` सँग, `reload` ले `SignalSet::RELOAD` सँग मेल खान्छ।

### एकपटक असिंक्रोनस प्रतीका

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` र `reload` ले एकल `await` को समयमा हैंडल हतियारबन्धन गर्छ र रिटर्न वा रद्त भएसँगै छाड्छ। `wait_any` ले इनपुट सङ्ग्रह कडा रूपमा जाँच गर्छ, बाँकी सुविधा फन्कसनहरूले वर्तमान प्लेटफर्मले समर्थन गर्ने उपसङ्ग्रहमा स्वत: फिल्टर गर्छ।

### एकीकृत सेवा नियन्त्रण प्रवाह

`Control<D>` ले एक रिलोड सङ्ग्रह र एक शटडाउन सङ्ग्रह एउटै सुनवि हैंडलमा मर्ज गर्छ।

- `open` ले डिफोल्ट संयोजन प्रयोग गर्छ: `SignalSet::SHUTDOWN` शटडाउन, `SignalSet::RELOAD` रिलोड।
- `with_set` ले कस्टम दुई सङ्ग्रह स्वीकार गर्छ; संयोजन खाली भए `SignalError::EmptySet` रिटर्न हुन्छ, ब्याकएन्डले कुनै समर्थन नगरे `SignalError::Unsupported` रिटर्न हुन्छ।
- `set` ले वास्तवमा हतियारबन्धन गरिएको सिग्नल सङ्ग्रह रिटर्न गर्छ।
- `recv` ले अर्को घटनाको प्रतीका गर्छ, `ControlEvent::Reload` वा `ControlEvent::Shutdown(SignalKind)` रिटर्न गर्छ। सङ्ग्रहमा छेदन भए उक्त सिग्नल `Reload` रूपमा प्रक्रिया हुन्छ, त्यसैले कस्टम सङ्ग्रहहरू असङ्गत राख्नुपर्छ, नत्र शटडाउन सिग्नल रिलोडमा घटीत हुन्छ।
- `recv` ले `&mut self` लिन्छ, त्यसैले एउटै ह्यान्डलबाट एकै समयमा दुईवटा await सुरु गर्न सकिँदैन; ड्राइभरले केवल एउटा वेकनर दर्ता गर्ने अनुबंध टाइप सिस्टमले सुनिश्चित गर्छ।
- `close` ले सुनवि हैंडल छाड्छ।

### क्रस-थ्रेड शटडाउन र रिलोड प्रतीकहरू

`ShutdownFlag` ले `new`, `hit`, `kind`, `set`, `set_kind`, `reset` र वर्तमान एक्जिक्युटरसँग बाँधिएका `watch`, `watch_shutdown` र `watch_shutdown_all` उपलब्ध गराउँछ।

`ReloadFlag` ले एकान्त बढ्दो पुर्व काउन्टर हो, `new`, `epoch`, `trigger`, `changed`, `watch` र `watch_set` प्रदान गर्छ। `changed(&mut seen)` ले पुर्व बढ्दा कर्सर अपडेट गरेर `true` रिटर्न गर्छ; धेरै थ्रेडहरूले आफ्नै कर्सर राखेर एउटै रिलोड स्वतन्त्र रूपमा अवलोकन गर्न सक्छन्, दुई पोलीङ बिचमा आएका धेरै रिलोडहरू एउटा अवलोकनमा मर्ज हुन्छ, तर पुर्व मान गुमाउँदैन।

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` र `watch_control_with` ले `SignalWatch` फर्काउँछन्। `watch_control_with` ले `ControlEvent` अनुसार कलब्याक गर्छ, जुन `Control` लाई सिङ्क्रोनस रूपमा खोलेर प्रत्येक इभेन्टलाई क्रमशः फरवार्ड गर्नुसँग बराबर हो। `SignalWatch` डिस्ट्रक्ट हुँदा टास्क छुट्याइन्छ तर लिसनिङ प्रभावकारी नै रहन्छ; सक्रिय रूपमा हटाउन र अवस्था जाँच्न `cancel`, `abort` वा `is_finished` पनि कल गर्न सकिन्छ।

### च्यानल ब्रिज

`chan` फिचर सक्रिय गरेपछि सिग्नलहरूलाई `hio_chan` एसिङ्क्रोनस स्ट्रिममा फरवार्ड गर्न सकिन्छ।

- `watch_to_chan` ले सिग्नल सेट खोल्छ र प्रत्येक `SignalKind` लाई कलरले उपलब्ध गराएको `MAsyncTx` मा लेख्छ।
- `watch_chan` ले `SignalKindChan` फर्काउँछ, अर्थात् `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`।
- `watch_control_chan` ले `ControlChan` फर्काउँछ, अर्थात् `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`।
- `watch_shutdown_close` र `watch_shutdown_all_close` ले लिसनिङ ह्यान्डल र च्यानल क्लोज ह्यान्डल दुवै फर्काउँछन्, जसलाई शटडाउनका बेला डाउनस्ट्रिमलाई सूचित गर्न प्रयोग गरिन्छ; पहिलो प्रेषण, ब्याकएन्ड त्रुटि वा लिसनिङ रद्द/अबॉर्ट हुँदा क्लोज सन्देश ब्रोडकास्ट हुन्छ।

रिसिभर पक्षका सबै ह्यान्डल रिलिज भएपछि वा `SignalWatch::cancel`/`abort` कल गरिएपछि, अर्को प्रेषणमा फरवार्डिङ टास्क समाप्त हुन्छ।

### त्रुटि

`SignalError` ले चार प्रकारका अवस्था छुट्याउँछ: `Io` ले निचलो तहका सिस्टम त्रुटिहरू पारदर्शी रूपमा फरवार्ड गर्छ, `EmptySet` ले खाली सिग्नल सेट जनाउँछ, `Unsupported` ले ब्याकएन्डले अनुरोध गरिएको सिग्नल समर्थन नगर्ने जनाउँछ, र `NoRuntime` ले वर्तमान थ्रेड `hio_exec` एक्जिक्युसन सन्दर्भमा नभएको जनाउँछ; साथै यसले `From<SignalError> for io::Error` कार्यान्वयन गर्छ।

## प्रदर्शन मूल्याङ्कनको विस्तृत विवरण

${ ./bench/detail.md }
