[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio चलुनको Windows ब्याकएन्ड, MSVC टुलचेनको लागि, सिधा रूपमा कोम्प्लीसन पोर्ट र Windows 11 `IoRing` मा आधारित, एकल-कोर एक्जुसन लुपलाई प्रोसेसर ग्रुप टपोलोजी, क्रस-थ्रेड वेकअप, TCP, UDP, Unix डमेन सोकेट र फाइल प्रिमिटिभहरू प्रदान गर्छ।

Windows को कोम्प्लीसन पोर्टले इभेन्ट प्रकारमा भिन्नता नदेखाउँछ, एकचोटि पर्खिएकामा धेरै कोम्प्लीसन रेकर्ड एकसाथ संकलन गर्न सकिन्छ। `hio_win` ले प्रत्येक लुपको लागि कन्क्युरेन्सी 1 को निजी पोर्ट सिर्जना गर्छ, सबमिट, ह्यारभिन र वेकअपलाई एउटै थ्रेडमा काबु गर्छ; लोजिकल प्रोसेसर 64 भन्दा बढी भएमा, एफिनिटि प्रोसेसर ग्रुपमा एन्कोड गरिन्छ। फाइल तह Windows 11 मा `IoRing` को कोम्प्लीसन इभेन्टलाई `NtAssociateWaitCompletionPacket` मार्फत उही पोर्टमा संयोजन गर्छ, पुरानो केनल र असमर्थित अपरेशन Overlapped मा फर्किन्छन्।

## मुख्य विशेषताहरू

- बहु-प्रोसेसर ग्रुप: `WinTopo` ले `GetLogicalProcessorInformationEx` मार्फत प्रोसेसर कोर, NUMA नोड र ग्रुप एफिनिटि पढ्छ, र `GetProcessGroupAffinity` प्रयोग गरेर प्रोसेसको लागि उपलब्ध नभएका प्रोसेसरहरू छान्छ; CPU पहिचान `ग्रुप_नम्बर << 6 | ग्रुप_भित्र_बिट` मा एन्कोड गरिन्छ, थ्रेड पिन गर्दा `SetThreadGroupAffinity` कल गरिन्छ।
- जिरा-अलोकेशन कोम्प्लीसन स्लट: प्रत्येक इन-फ्लाइट अपरेशनले 64-बाइट, क्यास-लाइन एलाइन स्लट ओक्युपाई गर्छ, पहिलो 32 बाइटले ठ्याक्कै 64-बिट `OVERLAPPED` कभर गर्छ, केनलले फिर्ता दिने ठेगाना नै स्लट ठेगाना हुन्छ; 4KB पेज बेस-ठेगाना क्यासले ठेगानालाई स्लटमा रिजोल्व गर्छ, बाहिरिएका वा म्याद सकिएका ठेगानाहरूलाई सीधै छोडिन्छ अन्रिफरन्स नगरि। एक पटक `GetQueuedCompletionStatusEx` ले बढीमा 256 रेकर्ड संकलन गर्छ।
- सिस्टम-कल-रहित वेकअप: `WinWake` ले रनिङ, नोटिफाइड, आइडल तीन-स्टेट साझा फ्ल्याग मार्फत सेन्डर र टारगेट लुप साधन गर्छ; टारगेट लुप रनिङ भईरहेको वा पहिले नै प्रोसेस हुनुपर्ने नोटिफिकेसन भएमा केवल एटमिक फ्ल्याग परिवर्तन गर्छ, टारगेट आइडलमा पुगेपछि मात्र `PostQueuedCompletionStatus` ले वेकअप रेकर्ड पठाउँछ।
- एक्सटेन्डेड प्वाइन्टर लजी रिजोलुसन: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` सबैले ठेगाना परिवार अनुसार प्रत्येक लुपभित्र एकपटक खोजी गरी नतिजा क्यास गर्छन्, असफलता पनि क्यास हुन्छ। इनिशियलाइजेसनमा `XP1_IFS_HANDLES` प्रयोग गरेर प्रत्येक ठेगाना परिवार प्रोब गर्छ, समर्थित भएमा `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` र `FILE_SKIP_SET_EVENT_ON_HANDLE` सेट गर्छ, सिंक क्रमिक पूर्णतामा बढी रेकर्ड पठाइँदैन।
- म्यानेज्ड रिसेभ: `tcp_recv_managed` ले पहिले जिरा-बाइट `WSARecv` ले रिडेबल पर्ख्छ, बफर ओक्युपाई गर्दैन; त्यसपछि `FIONREAD` ले रिडेबल बाइट संख्या पढ्छ, हिंट अनुसार नजिकैको साइज क्लास उधारो लिन्छ, र एकपटकमा पढ्छ।
- UDP सेगमेन्टेसन र कोएलसेन्स: `UDP_SEND_MSG_SIZE` ले सेन्ड-साइड सेगमेन्टेसन (USO) प्रदान गर्छ, एक पटकमा बढीमा 512 सेगमेन्ट, IPv4 लेड पाइन्ट सीमा 65507 बाइट, IPv6 को 65487 बाइट; `UDP_RECV_MAX_COALESCED_SIZE` ले रिसेभ-साइड कोएलसेन्स (URO) सक्रिय गर्छ, `UDP_COALESCED_INFO` र ट्र्याफिक क्लास `WSAMSG` कन्ट्रोल बफरबाट बाउन्ड्री भ्यालिडेसन अनुसार डिकोड हुन्छ। सोकेट एडोप्सनमा `SIO_UDP_CONNRESET` ले ICMP पोर्ट-अनापुग्य एरर रिपोर्ट बन्द गर्छ।
- Unix डमेन सोकेट: Windows 10 देखि `AF_UNIX` स्ट्रिमिङ सोकेट, पाथ UTF-8 मा एन्कोड गरी NUL ले अन्त्य हुन्छ, खाली पाथ, एबस्ट्र्याक्ट नाम, भित्री NUL र अति-लाम्बा पाथ अस्वीकार गरिन्छ; क्लाइन्ट कनेक्ट गर्नुअघि तीन-बाइट खाली ठेगाना बन्ड गर्छ। `WSAEADDRINUSE` भएमा केवल अझै रि-रिजोलुसन-प्वोइन्ट भएको र प्रोब कनेक्सनले `WSAECONNREFUSED` फिर्ता दिएको पुरानो सोकेट फाइल मात्र मेटिन्छ।
- फाइल र डिरेक्टरी प्रिमिटिभ: Windows 11 को `IoRing` ले पोजिसन-बेस्ड रिड/राइट र फ्लस संभाल्छ, एपेन्ड-राइट, मेटाडाटा अपरेशन र पुरानो केनल Overlapped मा जान्छन्; खोलिँदा टाइम-आउट पाथ, लम्बाइ फेरि लेखन, डिरेक्टरी इनुमरेसन जस्ता ब्लोकिङ कलहरू पहिलो प्रयोगमा सुरु हुने सिंगल-थ्रेड `FsOffload` लाई दिइन्छ। `TransmitFile` ले फाइल दायरालाई सोकेटमा पठाउँछ, एक पटकमा बढीमा 0x7FFF_FFFE बाइट।

## फिचर गेटिङ

| फिचर नाम     | सँगै सक्रिय | नयाँ क्षमता                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| डिफाअल खाली फिचर | कुनै छैन       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | कुनै छैन       | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` इम्प्लिमेन्ट                           |
| `tcp`      | `net`    | `TcpDriver` इम्प्लिमेन्ट, `AcceptEx`/`ConnectEx` कनेक्सन, भेक्टर सेन्ड/रिसिभ, म्यानेज्ड रिसेभ                                   |
| `udp`      | `net`    | `UdpDriver` इम्प्लिमेन्ट, 64-प्याकेज ब्याच सेन्ड/रिसिभ, USO/URO, ECN                                                         |
| `uds`      | `net`    | `UdsDriver` इम्प्लिमेन्ट, `AF_UNIX` पाथ एन्कोडिङ र पुरानो पाथ कलेक्सन                                                  |
| `fs`       | कुनै छैन       | `WinFile`, `IoRingSummary`, `FsDriver` इम्प्लिमेन्ट, `IoRing` प्रोब र `FsOffload`                            |
| `signal`   | कुनै छैन       | `WinSignal`, `SignalDriver` इम्प्लिमेन्ट, `simulate_ctrl_event`                                             |

`fs` र `tcp` एकसाथ सक्रिय गर्दा, `WinDriver` ले अतिरिक्त `SendFileDriver` इम्प्लिमेन्ट गर्छ, र `send_file_handle` र `send_file_raw` प्रदान गर्छ, `TransmitFile` ले फाइलबाट सोकेटसम्मको ट्रान्सफर पूरा गर्छ।

## फाइल लेआउट

- `src/lib.rs`: मोड्युल संगठन, फिचर गेटिङ र crate root सार्वजनिक एक्सपोर्ट।
- `src/error.rs`: `WinError` र `io::Error` मा रूपांतरण।
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, स्लट टेबल, पेज-ठेगाना क्यास र कोम्प्लीसन पोर्ट ह्यारभिन।
- `src/topo.rs`: `WinTopo`, प्रोसेसर ग्रुप र NUMA प्रोब, `WinClock`, `mono_now_ns`।
- `src/wake.rs`: तीन-स्टेट अवेरनेस फ्ल्याग र `PostQueuedCompletionStatus` वेकअप, `WinWake` इम्प्लिमेन्ट।
- `src/ioring.rs`: `IoRing` डायनामिक लोड, `IoRingBridge`, `IoRingSummary` र वेइट-कोम्प्लीसन-प्याकेट एसोसिएसन।
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock एक्सटेन्सन क्यास र ठेगाना एन्कोडिङ।
- `src/tcp.rs`: `TcpDriver` इम्प्लिमेन्ट, `AcceptEx`/`ConnectEx`, भेक्टर सेन्ड/रिसिभ, म्यानेज्ड रिसेभ र `TransmitFile`।
- `src/udp.rs`: `UdpDriver` इम्प्लिमेन्ट, ब्याच सेन्ड/रिसिभ, USO/URO कन्ट्रोल मेसेज र प्याकेज-बाइ-प्याकेज फ्ल-ब्याक।
- `src/uds.rs`: `UdsDriver` इम्प्लिमेन्ट, लोकल ठेगाना एन्कोडिङ र पुरानो पाथ कलेक्सन।
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` र Overlapped फाइल प्रिमिटिभ।
- `src/signal.rs`: कन्सोल इभेन्ट सब्सक्रिप्सन र `WinSignal`।
- `examples/wake_cancel.rs`: क्रस-थ्रेड वेकअप, सहायक ड्रेन, टेम्पोरी सबमिट र आइडल कलेक्सन डेमो।

## प्रयोग र इन्टरफेस

तलको सम्पूर्ण चलाउन-योग्य उदाहरण `examples/wake_cancel.rs` सँग मिल्छ:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### बेसिक ड्राइभर र क्रस-थ्रेड वेकअप

- `WinPlatform` ले `Platform` इम्प्लिमेन्ट गर्छ, `probe_topo` ले `WinTopo` फिर्ता दिन्छ, `new_driver` ले चालू थ्रेडसँग बन्ड `Rc<WinDriver>` र क्रस-थ्रेडमा पठाउन योग्य `WinWake` सिर्जना गर्छ; `WinDriver::new` समान रूपमा प्रयोग हुन्छ।
- `WinDriver` ले `IoDriver` इम्प्लिमेन्ट गर्छ: `flush_submit` ले पहिले सहायक स्रोत र सिग्नल डिलिभरी खाली गर्छ, `fs` सक्रिय भएमा पुन: रिङ क्यु फ्लस गर्छ; `submit_wait(None)` ले पूर्णता, वेकअप वा सिग्नल पर्ख्छ, `Some(d)` ले पर्खने अवधि सीमित गर्छ, शून्य अवधिमा एकपटक मात्र नन-ब्लोकिङ ह्यारभिन गर्छ; `reclaim_idle` ले आइडल स्लट-पेज, ओरफन लेड र म्याद-सकिएका वेक-हुक कलेक्ट गर्छ; अतिरिक्त `has_dirty_reclaim`, `raw_poll_handle` र `local_wake` उपलब्ध।
- `WinDriver` मा `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` र `nop_with_buf` बनिबनै छन्; `net` सक्रिय पछि `wsa_ext_query_cnt` उपलब्ध।
- `AuxDrain::drain` ले यस राउन्डमा प्रोसेस गरिएका इन्ट्री संख्या फिर्ता दिन्छ। `submit_wait` ले केनलमा प्रवेश गर्नुअघि र फिर्तापछि दुवै पटक दर्ता स्रोतहरू खाली गर्छ, त्यसैले कोर-थ्रेडले पठाएका इन्ट्रीले टाइमर पर्खनु पर्दैन, अरु थ्रेडले पठाएका इन्ट्री वेकअपसँगै पुग्छन्।
- `WinWake` ले `RemoteWake` इम्प्लिमेन्ट गर्छ, `wake` लाई कुनै पनि थ्रेडबाट कल गर्न सकिन्छ। ह्यान्डल बन्द गरेपछि कल खाली-अपरेशन हुन्छ; टारगेट लुप रनिङ भईरहेको वा पहिले नै प्रोसेस हुनुपर्ने नोटिफिकेसन भएमा केवल साझा फ्ल्याग परिवर्तन गर्छ, टारगेट आइडल भएपछि मात्र वेकअप रेकर्ड पठाउँछ। `post_cnt` ले वास्तवमै केनलमा प्रवेश गरेका डिलिभरी संख्या गन्छ।

### टपोलोजी प्रोब र क्लक

- `WinTopo` ले `Topology` इम्प्लिमेन्ट गर्छ, प्रोसेसर कोर, NUMA नोड र प्रोसेसर ग्रुप पढ्छ, प्रोसेस-उपलब्ध ग्रुप अनुसार फिल्टर गर्छ, र नोड, फिजिकल कोर, नम्बर अनुसार `allowed_cpu_li` सजाउँछ। `pin_current` ले ग्रुप एफिनिटि प्रयोग गरेर चालू थ्रेड बन्ड गर्छ, `pin_verify` ले ग्रुप नम्बर र म्यास्क फिर्ता पढेर भ्यालिडेट गर्छ।
- `WinClock` ले `Clock` इम्प्लिमेन्ट गर्छ, `now_ns` र `mono_now_ns` दुवैले परफरमेन्स कान्टर पढ्छन्; फ्रेक्वेन्सी पहिलो पटक खोजी गर्दा मात्र पढेर क्यास गरिन्छ, रूपांतरणमा 128-बिट म्याडियम भ्यालु प्रयोग गरेर ओभरफ्लो टालिन्छ।
- `platform` मोड्युल केवल Windows बिल्डमा मात्र हुन्छ, `IS_NATIVE` सधैं सत्य हुन्छ।

### सामान्य सोकेट र बफर

`net` फिचर सक्रिय हुनुपर्छ।

- `UnboundSock` ले कुनै पनि लुपमा अझै समर्पित नभएको डिस्क्रिप्टर इनक्याप्सुलेट गर्छ, `AsRawSocket` र `AsSocket` इम्प्लिमेन्ट गर्छ, `domain`, `sock_type` ले प्रोटोकल परिवार र प्रकार हेर्न सकिन्छ, र क्रस-थ्रेडमा भ्यालु-बाइ-भ्यालु सार्न सकिन्छ।
- `WinSock` ले लुपद्वारा सङ्ग्रहीत सोकेट हो, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` र `is_bound` प्रदान गर्छ, `AsRawSocket` इम्प्लिमेन्ट गर्छ; `tcp` सक्रिय पछि अतिरिक्त `AsKtlsFd` इम्प्लिमेन्ट गर्छ। डिस्ट्रक्सनमा पहिले उक्त ह्यान्डलका सबै इन-फ्लाइट अपरेशन रद्द गरिन्छ, त्यसपछि डिस्क्रिप्टर बन्द गरिन्छ।
- `WinBufPool` ले `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` र `mapped_byte_cnt` प्रदान गर्छ; `WinManagedBuf` ले `len`, `cap`, `is_empty`, `class`, `as_slice` प्रदान गर्छ, र `Deref<[u8]>` र `AsRef<[u8]>` इम्प्लिमेन्ट गर्छ।
- `WinDriver` ले `NetDriver` इम्प्लिमेन्ट गर्छ, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` र `sock_close` प्रदान गर्छ। सबै सोकेट ओभरल्यापिङ, नन-इहेरिटेबल तरिकाले खोलिएर नन-ब्लोकिङ सेट गरिन्छ; एडोप्सनमा यस लुपको पोर्टमा बन्ड गरिन्छ, र `SockCfg` अनुसार ठेगाना-पुन:प्रयोग, `TCP_NODELAY`, सेन्ड/रिसिभ बफर र `IPV6_V6ONLY` लागू गरिन्छ।

### TCP ट्रान्सफर

- `tcp` फिचर सक्रिय पछि, `WinDriver` ले `TcpDriver` इम्प्लिमेन्ट गर्छ: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` र `tcp_shutdown`।
- `tcp_accept_unbound` ले `AcceptEx` प्रयोग गरेर रिसेभ गर्छ, नयाँ डिस्क्रिप्टर पोर्ट बाहिर खोल्छ, पहिले अरु कोरमा सारेर पछि एडोप्ट गर्न सकिन्छ; `tcp_connect` र `tcp_connect_with` ले `ConnectEx` प्रयोग गरेर कनेक्सन बनाउँछ, पछिल्लोले पहिलो प्याकेज हाँडशेकसँगै पठाउँछ।
- भेक्टर सेन्ड/रिसिभ 16 इनलाइन `WSABUF` सीमामा बन्दै, बढी भएमा हिपमा सार्छ; `tcp_send_zc` र `tcp_send` समान हुन्, ओभरल्यापिङ सेन्डमा कलर बफर दोहोर्नु पर्दैन।
- `tcp_recv_managed` ले जिरा-बाइट `WSARecv` ले रिडेबल पर्ख्छ, `FIONREAD` पढेर हिंट अनुसार न्यूनतम-साइजको पूल ब्लक उधारो लिन्छ; डेटा अरु रिसरले लिइहालेको भए पूल ब्लक फिर्ता गरी पुन: पर्ख्छ।
- `fs` र `tcp` एकसाथ सक्रिय गर्दा, `WinDriver::send_file_handle` र `SendFileDriver::send_file_raw` ले `TransmitFile` प्रयोग गरेर चंक-बाइ-चंक स्थानान्तरण गर्छ, एक चंकमा बढीमा 0x7FFF_FFFE बाइट; फाइल अघि सकिन भए पठाइसकेका बाइट संख्या फिर्ता दिन्छ।

### UDP ब्याच प्रोसेसिङ र सेगमेन्टेसन

`udp` फिचर सक्रिय हुनुपर्छ।

- `WinDriver` ले `UdpDriver` इम्प्लिमेन्ट गर्छ, सिंक क्रमिक सेटिङ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), एसिंक सिंगल-प्याकेज र ब्याच सेन्ड/रिसिभ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) र नन-ब्लोकिङ फास्ट-पाथ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) समावेश।
- एक ब्याचमा बढीमा 64 डेटाग्राम, सेगमेन्टेड सेन्डमा बढीमा 512 सेगमेन्ट। `gso_max_seg` ले `UDP_SEND_MSG_SIZE` पढेर प्रोभाइडरले USO समर्थन गर्छ किनही भन्ने जाँच्छ, समर्थित भए सारा लेड-पाइन्ट बजेट फिर्ता दिन्छ, नभए 1 फिर्ता दिन्छ; सेगमेन्टेसन असमर्थित वा सीमा-अतिक्रमण एररले आफैं प्याकेज-बाइ-प्याकेज सेन्डमा फर्किन्छ।
- `set_gro` ले `UDP_RECV_MAX_COALESCED_SIZE` प्रयोग गरेर रिसेभ-कोएलसेन्स खोल्छ; उपलब्ध नभएका प्रोभाइडरले उक्त सेटिङ बेवास्ता गर्छ। रिसेभ-मेसेजको कन्ट्रोल बफर लम्बाइ र अफसेट अनुसार कट्टर-रूपमा भ्यालिडेट गरिन्छ, ट्रंकटेड वा भ्रष्ट भए डिकोडिङ रोकिन्छ।
- `set_tos_ecn` ले IPv4 मा `IP_TOS` लेख्छ, IPv6 मा `IPV6_TCLASS` लेख्छ; रिसेभरले `IP_RECVTOS` वा `IPV6_RECVTCLASS` बाट जोडिएको ट्र्याफिक-क्लासका तल्ला दुई बिट ECN कोडप्वोइन्टको रूपमा लिन्छ।
- डेटाग्राम सोकेट एडोप्सनमा `SIO_UDP_CONNRESET = FALSE` ले ICMP पोर्ट-अनापुग्यले पछिका रिसेभमा `WSAECONNRESET` को रूपमा देखिन नदिन्छ; एकसाथ `IP_RECVTOS` खोल्छ, IPv6 मा अतिरिक्त `IPV6_RECVTCLASS` र `IP_RECVTOS` खोल्छ।

### Unix डमेन सोकेट

`uds` फिचर सक्रिय हुनुपर्छ।

- `WinDriver` ले `UdsDriver` इम्प्लिमेन्ट गर्छ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` र `uds_shutdown` प्रदान गर्छ।
- पाथ UTF-8 मा एन्कोड गर्न सकिने फाइलसिस्टम पाथ हुनुपर्छ; खाली पाथ, पहिलो बाइट NUL भएको एबस्ट्र्याक्ट नाम, भित्री NUL, र अन्त्य NUL सहित `sun_path` मा नफ्याक्किने लम्बाइ सबै अस्वीकार गरिन्छ।
- Windows मा `ConnectEx` को टारगेट सोकेटमा पहिले नै लोकल ठेगाना हुनुपर्छ, त्यसैले क्लाइन्टले पहिले तीन-बाइट खाली ठेगाना बन्ड गर्छ; `AcceptEx` ले प्रत्येक रिसेभमा दुवै पक्षका पूरा ठेगाना-स्टोरेज र दस्तावेजमा आवश्यक नगद राख्छ।
- `uds_bind` ले `WSAEADDRINUSE` भेट्यो भने उक्त एन्ट्री जाँच्छ: केवल अझै रि-रिजोलुसन-प्वोइन्ट भएको र प्रोब कनेक्सनले `WSAECONNREFUSED` फिर्ता दिएको सोकेट फाइल मात्र मेटेर पुन:प्रयास गरिन्छ; सक्रिय लिस्टेनर, साधारण फाइल, डिरेक्टरी र सिम्बोलिक लिंक उही रहन्छन्।

### फाइल अपरेशन र जिरा-कपी सेन्ड

`fs` फिचर सक्रिय हुनुपर्छ।

- `WinFile` ले `AsRawHandle` र `Debug` इम्प्लिमेन्ट गर्छ। ह्यान्डल `Rc<OwnedHandle>` मा राखिन्छ, प्रत्येक इन-फ्लाइट अपरेशनले आफ्नै क्लोन राख्छ, फ्युचर रद्द गरी भ्यालु फ्याँकेपछि पनि अन्तिम होल्डरले बन्द गर्छ।
- `WinDriver` ले `FsDriver` इम्प्लिमेन्ट गर्छ: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, तथा `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- `file_read_at` र `file_write_at` उपलब्ध भएमा `IoRing` मा सबमिट हुन्छन्, एपेन्ड-राइट र असमर्थित फाइल-ह्यान्डल Overlapped मा जान्छन्; `file_sync` ले पहिले रिङ-फ्लस प्रयास गर्छ, असफल भए `FsOffload` लाई दिन्छ; `file_set_len` र `file_alloc` ले `SetFileInformationByHandle` को `FileEndOfFileInfo` र `FileAllocationInfo` प्रयोग गर्छन्, पछिल्लोले केवल रिजोभ्ड क्षेत्र बढाउँछ, घटाउँदैन; `file_advise` ले डेटा परिवर्तन गर्दैन, सिधै सफलता फिर्ता दिन्छ।
- `overlapped_read_at` र `overlapped_write_at` ले कोम्प्लीसन-पोर्ट पाथमा बाध्य गर्छन्, रिङ-समर्थित केनलमा फ्ल-ब्याक ब्रान्च निल्न सजिलो हुन्छ। `fs_offload_pending_cnt` र `fs_offload_orphan_cnt` ले अपूर्ण र रद्द-भए-पनि-अझै-संकलन-नभएका टास्कहरू अनुगमन गर्छन्।
- `FsOffload` ले पहिलो ब्लोकिङ फाइल-कलमा सुरु हुन्छ, सिंगल-थ्रेडमा खोल्ने, सिंक, लम्बाइ-फेरने, प्री-एलोकेशन, मेटाडाटा र डिरेक्टरी अपरेशन चलाउँछ; टास्क च्यानल मार्फत पुग्छन्, पूर्णता-नतिजा र एक वेकअपसँग लुपमा फर्किन्छ, लुप निस्कँदा पहिले च्यानल बन्द गरेर थ्रेड समाप्त पर्न पर्खिन्छ।
- `ioring_info` ले `Option<IoRingSummary>` फिर्ता दिन्छ, जसमा `version`, `sq_size`, `cq_size` र `can_read`, `can_write`, `can_flush`, `can_cancel` ले चालू रिङ वर्णन गर्छन्; `ioring_sentinel_cnt` र `ioring_cqe_cnt` ले वेकअप-रेकर्ड र कोम्प्लीसन-आइटम गन्छन्। रिङ उपलब्ध नभए सबै अपरेशन Overlapped फ्ल-ब्याकमा रहन्छन्।

### कन्सोल सिग्नल

`signal` फिचर सक्रिय हुनुपर्छ।

- `WinSignal` कन्सोल-इभेन्ट सब्सक्रिप्सन ह्यान्डल हो, `WinDriver` ले `SignalDriver` इम्प्लिमेन्ट गर्छ: `signal_supported` ले `SignalSet::SHUTDOWN` फिर्ता दिन्छ, इन्टरप्ट, एक्जिट, क्लोज, लगअफ र टर्मिनेट कभर गर्छ (`CTRL_CLOSE_EVENT` लाई `SignalKind::Close` मा म्याप गरिन्छ, `SignalKind::Hangup` केवल Unix ले प्रदान गर्छ, यहाँ असमर्थित फिर्ता दिन्छ); `signal_open` ले अनुरोध-सेट भ्यालिडेट गर्छ, `signal_next` ले पछिको डिलिभरी पर्ख्छ। ह्यान्डलले आफ्नो लुपसँग केवल वेक-रेफरेंस राख्छ, लुप नष्ट भएपछि कल एरर फिर्ता दिन्छ; अरु लुपको ड्राइभरबाट उक्त ह्यान्डल प्रयोग गर्दा अस्वीकार गरिन्छ, `signal_close` ले इडेपोटेन्ट रूपमा सब्सक्रिप्सन रिलीज गर्छ। नयाँ ह्यान्डल खोल्नुअघि इतिहास-डिलिभरी संकलन गरिन्छ, इभेन्ट उता पुन:पठाइँदैन।

### non-Windows क्रस-बिल्ड

non-Windows टारगेटमा ड्राइभर, नेटवर्क, फाइल र सिग्नल मोड्युल कम्पाइल हुँदैन, केवल `WinError` र `From<WinError> for io::Error` एक्सपोर्ट गरिन्छ, `platform` मोड्युल पनि हुँदैन। माथिल्लो वर्कस्पेसले यसकारण Linux, macOS जस्ता वातावरणमा क्रस-प्लेटफर्म कम्पाइल र जाँच पूरा गर्न सक्छ।
