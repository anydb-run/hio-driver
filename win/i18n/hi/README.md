[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio रनटाइम का Windows बैकएंड, MSVC टूलचेन के लिए, पूर्णता पोर्ट और Windows 11 `IoRing` पर सीधे आधारित, एकल-कोर निष्पादन लूप को प्रोसेसर ग्रुप टोपोलॉजी, क्रॉस-थ्रेड वेकअप, TCP, UDP, यूनिक्स डोमेन सॉकेट और फ़ाइल प्राइमिटिव प्रदान करता है।

Windows का कंप्लीशन पोर्ट इवेंट प्रकार में भेद नहीं करता, एक ही प्रतीक्षा में एक साथ कई पूर्णता रिकॉर्ड इकट्ठे किए जा सकते हैं। `hio_win` हर लूप के लिए संयोजनता 1 वाला निजी पोर्त बनाता है, सबमिशन, सैंपलिंग और वेकअप को एक ही थ्रेड में संचित करता है; लॉजिकल प्रोसेसर 64 से अधिक हों तो एफ़िनिटी प्रोसेसर ग्रुप के अनुसार कोडित होता है। फ़ाइल स्तर Windows 11 पर `IoRing` की पूर्णता इवेंट को `NtAssociateWaitCompletionPacket` के ज़रिए उसी पोर्त में दर्ज करता है, पुराने कर्नल और असमर्थ संचालन Overlapped पर वापस हो जाते हैं।

## मुख्य विशेषताएँ

- बहु-प्रोसेसर ग्रुप: `WinTopo` `GetLogicalProcessorInformationEx` के ज़रिए प्रोसेसर कोर, NUMA नोड और ग्रुप एफिनिटी पढ़ता है, तथा `GetProcessGroupAffinity` से प्रक्रिया-अनुनय्य प्रोसेसर छँटाई करता है; CPU पहचान को `ग्रुप_संख्या << 6 | ग्रुप_भीतर_बिट` के रूप में कोडित किया जाता है, प्लेसमेंट पर `SetThreadGroupAffinity` की पुकार की जाती है।
- शून्य-एलोकेशन कंप्लीशन स्लॉट: प्रत्येक प्रगतिशील संचालन 64 बाइट, कैश-लाइन संरेखित स्लॉट कब्ज़ा करता है, पहले 32 बाइट बिल्कुल 64-बिट `OVERLAPPED` को ढकते हैं, कर्नल द्वारा वापस भेजा गया पता ही स्लॉट का पता है; 4KB पेज बेस पता कैश पते को स्लॉट में वापस विघटित करता है, विदेशी या अति-काल पते को बिना डेरीफ़रेंस किए सीधे त्याग दिया जाता है। एक `GetQueuedCompletionStatusEx` अधिकतम 256 रिकॉर्ड इकट्ठा कर सकती है।
- सिस्टम-कॉल-रहित वेकअप: `WinWake` चालू, सूचित, निष्क्रिय — तीन-अवस्था साझा फ़्लैग द्वारा प्रेषक और लक्ष्य लूप को समन्वित करता है; लक्ष्य लूप चालू हो या पहले से प्रतीक्षित सूचना हो तो केवल ऐटमिक फ़्लैग बदलता है, केवल तब जब लक्ष्य निष्क्रिय अवस्था में प्रवेश कर चुका हो, `PostQueuedCompletionStatus` से वेकअप रिकॉर्ड भेजा जाता है।
- एक्सटेन्डेड पॉइंटर लीज़ी रिज़ॉल्यूशन: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` — ये सभी एड्रेस फ़ैमिली के अनुसार प्रत्येक लूप के भीतर एक बार पूछताछ करके परिणाम को कैश करते हैं, विफलता भी कैश की जाती है। आरंभिकरण पर `XP1_IFS_HANDLES` से प्रत्येक एड्रेस फ़ैमिली का पता लगाया जाता है, समर्थन होने पर `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` और `FILE_SKIP_SET_EVENT_ON_HANDLE` सेट किए जाते हैं, सिंक्रोनस पूर्णता अब रिकॉर्ड नहीं भेजती।
- प्रबंधित स्वीकृत: `tcp_recv_managed` पहले शून्य-बाइट `WSARecv` से पठन योग्यता का प्रतीक्षा करता है, कोई बफ़र नहीं घेरता; फिर `FIONREAD` से पठन योग्य बाइट संख्या पढ़ता है, सहायक संकेत के अनुसार सबसे निकट आकार वर्ग उधार लेता है, और एक बार में पढ़ लेता है।
- UDP विभाजन और मर्ज: `UDP_SEND_MSG_SIZE` पक्षी-पक्ष विभाजन (USO) प्रदान करता है, एक बार में अधिकतम 512 खंड, IPv4 लोड-समर्थन सीमा 65507 बाइट, IPv6 की 65487 बाइट; `UDP_RECV_MAX_COALESCED_SIZE` ग्राहक-पक्ष मर्ज (URO) सक्रिय करता है, `UDP_COALESCED_INFO` और ट्रैफ़िक वर्ग `WSAMSG` नियंत्रण बफ़र से सीमा-सत्यापन के साथ डिकोड किए जाते हैं। सॉकेट अपनाते समय `SIO_UDP_CONNRESET` से ICMP पोर्ट-अनासक्त त्रुटि रिपोर्ट बंद की जाती है।
- यूनिक्स डोमेन सॉकेट: Windows 10 से `AF_UNIX` स्ट्रीम सॉकेट, पथ UTF-8 में कोडित और NUL-अंतित, खाली पथ, सैद्धांतिक नाम, आंतरिक NUL और अति-दीर्घ पथ अस्वीकार; क्लाइंट कनेक्ट से पहले तीन-बाइट खाली पता बाइंड करता है। `WSAEADDRINUSE` पर केवल वही पुराना सॉकेट फ़ाइल हटाई जाती है जो अभी भी री-रिज़ॉल्व पॉइंट हो और प्रॉब कनेक्ट `WSAECONNREFUSED` लौटाए।
- फ़ाइल और निर्देशक प्राइमिटिव: Windows 11 का `IoRing` संकृत पठन-लेखन और फ़्लैश संभालता है, अतिरिक्त लेखन, मेटाडाटा संचालन और पुराने कर्नल Overlapped से गुज़रते हैं; ओपन-समयसीमा पथ, लंबाई रचयन, निर्देशक सूचीकरण जैसे ब्लॉकिंग कॉल पहले उपयोग पर प्रारंभ होने वाले एकल-थ्रेड `FsOffload` को सौंपे जाते हैं। `TransmitFile` फ़ाइल अंतराल को सॉकेट में भेजता है, एक बार की सीमा 0x7FFF_FFFE बाइट।

## फ़ीचर गेटिंग

| फ़ीचर नाम     | संयुक्त रूप से सक्रिय | नवीन क्षमताएँ                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| डिफ़ॉल्ट रिक्त फ़ीचर | कोई नहीं       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | कोई नहीं       | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` कार्यान्वयन                           |
| `tcp`      | `net`    | `TcpDriver` कार्यान्वयन, `AcceptEx`/`ConnectEx` कनेक्शन, वेक्टर पक्षी/स्वीकृति, प्रबंधित स्वीकृति                                   |
| `udp`      | `net`    | `UdpDriver` कार्यान्वयन, 64 पैकेट बैच पक्षी/स्वीकृति, USO/URO, ECN                                                         |
| `uds`      | `net`    | `UdsDriver` कार्यान्वयन, `AF_UNIX` पथ कोडिंग और पुराने पथ पुनर्प्राप्ति                                                  |
| `fs`       | कोई नहीं       | `WinFile`, `IoRingSummary`, `FsDriver` कार्यान्वयन, `IoRing` संवेदन और `FsOffload`                            |
| `signal`   | कोई नहीं       | `WinSignal`, `SignalDriver` कार्यान्वयन, `simulate_ctrl_event`                                             |

जब `fs` और `tcp` एक साथ सक्रिय हों, `WinDriver` अतिरिक्त रूप से `SendFileDriver` कार्यान्वयन करता है, तथा `send_file_handle` और `send_file_raw` प्रदान करता है, `TransmitFile` से फ़ाइल से सॉकेट तक स्थानांतरण पूर्ण करता है।

## फ़ाइल व्यवस्था

- `src/lib.rs`: मॉड्यूल संरचना, फ़ीचर गेटिंग और क्रेट मूल सार्वजनिक निर्यात।
- `src/error.rs`: `WinError` और `io::Error` में परिवर्तन।
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, स्लॉट तालिका, पेज पता कैश और कंप्लीशन पोर्ट सैंपलिंग।
- `src/topo.rs`: `WinTopo`, प्रोसेसर ग्रुप और NUMA संवेदन, `WinClock`, `mono_now_ns`।
- `src/wake.rs`: तीन-अवस्था जागृति फ़्लैग और `PostQueuedCompletionStatus` वेकअप, `WinWake` कार्यान्वयन।
- `src/ioring.rs`: `IoRing` गतिशील लोडिंग, `IoRingBridge`, `IoRingSummary` और प्रतीक्षा-पूर्णता-पैकेट जोड़।
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock एक्सटेनशन कैश और एड्रेस कोडिंग।
- `src/tcp.rs`: `TcpDriver` कार्यान्वयन, `AcceptEx`/`ConnectEx`, वेक्टर पक्षी/स्वीकृति, प्रबंधित स्वीकृति और `TransmitFile`।
- `src/udp.rs`: `UdpDriver` कार्यान्वयन, बैच पक्षी/स्वीकृति, USO/URO नियंत्रण संदेश और पैकेट-दर-पैकेट रिवायर।
- `src/uds.rs`: `UdsDriver` कार्यान्वयन, स्थानीय एड्रेस कोडिंग और पुराने पथ पुनर्प्राप्ति।
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` और Overlapped फ़ाइल प्राइमिटिव।
- `src/signal.rs`: कंसोल इवेंट सब्सक्रिप्शन और `WinSignal`।
- `examples/wake_cancel.rs`: क्रॉस-थ्रेड वेकअप, सहायक खालीकरण, स्टेज्ड सबमिशन और निष्क्रिय पुनर्प्राप्ति प्रदर्शन।

## उपयोग और इंटरफ़ेस

निम्नलिखित पूर्ण चालू-क्षम उदाहरण `examples/wake_cancel.rs` के संगत है:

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

### मूल ड्राइवर और क्रॉस-थ्रेड वेकअप

- `WinPlatform` `Platform` कार्यान्वयन करता है, `probe_topo` `WinTopo` लौटाता है, `new_driver` वर्तमान थ्रेड से बद्ध `Rc<WinDriver>` तथा क्रॉस-थ्रेड हस्तांतरण योग्य `WinWake` निर्माण करता है; `WinDriver::new` समतुल्य रूप से उपलब्ध है।
- `WinDriver` `IoDriver` कार्यान्वयन करता है: `flush_submit` पहले सहायक स्रोतों और सिग्नल वितरण को खाली करता है, `fs` सक्रिय होने पर रिंग कतार को फ़्लैश करता है; `submit_wait(None)` पूर्णता, वेकअप या सिग्नल का प्रतीक्षा करता है, `Some(d)` प्रतीक्षा अवधि सीमित करता है, शून्य अवधि में केवल एक बार गैर-ब्लॉकिंग सैंपलिंग; `reclaim_idle` निष्क्रिय स्लॉट पेज, विमार्गित भार और अति-काल दुर्बल हुक पुनर्प्राप्त करता है; साथ ही `has_dirty_reclaim`, `raw_poll_handle` और `local_wake` उपलब्ध हैं।
- `WinDriver` में संप्रतिष्ठित `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` तथा `nop_with_buf` हैं; `net` सक्रिय होने पर `wsa_ext_query_cnt` उपलब्ध होता है।
- `AuxDrain::drain` वर्तमान चक्र में संसाधित आइटम संख्या लौटाता है। `submit_wait` कर्नल प्रवेश से पहले और लौटने के बाद प्रत्येक पंजीकृत स्रोत को एक बार खाली करता है, अतः मुख्य थ्रेड द्वारा धकेले गए आइटमों को टाइमर की प्रतीक्षा नहीं करनी, अन्य थ्रेडों द्वारा धकेले गए आइटम वेकअप के साथ एक साथ पहुँचते हैं।
- `WinWake` `RemoteWake` कार्यान्वयन करता है, `wake` किसी भी थ्रेड से पुकारा जा सकता है। हैंडल बंद होने के बाद पुकारना रिक्त संचालन हो जाता है; लक्ष्य लूप चालू हो या पहले से प्रतीक्षित सूचना हो तो केवल साझा फ़्लैग बदलता है, लक्ष्य निष्क्रिय होने पर ही वेकअप रिकॉर्ड भेजा जाता है। `post_cnt` वास्तव में कर्नल में प्रविष्ट वितरण की संख्या दर्ज करता है।

### टोपोलॉजी संवेदन और घड़ी

- `WinTopo` `Topology` कार्यान्वयन करता है, प्रोसेसर कोर, NUMA नोड और प्रोसेसर ग्रुप पढ़ता है, प्रक्रिया-उपलब्ध ग्रुप से छँटाई करता है, और नोड, भौतिक कोर, क्रमांक के अनुसार `allowed_cpu_li` क्रमबद्ध करता है। `pin_current` ग्रुप एफिनिटी से वर्तमान थ्रेड बंधता है, `pin_verify` ग्रुप संख्या और मास्क वापस पढ़कर सत्यापन करता है।
- `WinClock` `Clock` कार्यान्वयन करता है, `now_ns` तथा `mono_now_ns` दोनों प्रदर्शन काउंटर पढ़ते हैं; आवृत्ति केवल प्रथम पूछताछ पर पढ़कर कैश की जाती है, रूपांतरण में 128-बिट मध्यम मान का प्रयोग ओवरफ़्लो से बचाने के लिए किया जाता है।
- `platform` मॉड्यूल केवल Windows निर्माण में उपस्थित है, `IS_NATIVE` सदा सत्य है।

### सार्वत्रिक सॉकेट और बफ़र

`net` फ़ीचर सक्रिय करना आवश्यक है।

- `UnboundSock` किसी लूप को आवंटित न किए गए विवरणक को संदर्भित करता है, `AsRawSocket` तथा `AsSocket` कार्यान्वयन करता है, `domain`, `sock_type` से प्रोटोकॉल परिवार और प्रकार देख सकते हैं, तथा क्रॉस-थ्रेड मान-अनुरूप स्थानांतरण संभव है।
- `WinSock` वह सॉकेट है जिसे लूप ने अपना लिया है, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` तथा `is_bound` प्रदान करता है, `AsRawSocket` कार्यान्वयन करता है; `tcp` सक्रिय होने पर अतिरिक्त रूप से `AsKtlsFd` कार्यान्वयन करता है। विनाशन पर पहले हैंडल के सभी प्रगतिशील संचालन रद्द किए जाते हैं, फिर विवरणक बंद किया जाता है।
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` तथा `mapped_byte_cnt` प्रदान करता है; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` प्रदान करता है, तथा `Deref<[u8]>` और `AsRef<[u8]>` कार्यान्वयन करता है।
- `WinDriver` `NetDriver` कार्यान्वयन करता है, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` तथा `sock_close` प्रदान करता है। सभी सॉकेट ओवरलेप्ड, गैर-विरासत प्रक्रिया में खोले जाते हैं और गैर-ब्लॉकिंग सेट किए जाते हैं; अपनाते समय वर्तमान लूप पोर्त से बंधते हैं, तथा `SockCfg` के अनुसार एड्रेस पुनर्भोग, `TCP_NODELAY`, पक्षी/स्वीकृति बफ़र और `IPV6_V6ONLY` लागू होते हैं।

### TCP संचरण

- `tcp` फ़ीचर सक्रिय होने पर, `WinDriver` `TcpDriver` कार्यान्वयन करता है: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` तथा `tcp_shutdown`।
- `tcp_accept_unbound` `AcceptEx` से स्वीकृत करता है, नया विवरणक पोर्त के बाहर खोला जाता है, पहले अन्य कोर पर स्थानांतरित कर फिर अपनाया जा सकता है; `tcp_connect` तथा `tcp_connect_with` `ConnectEx` से कनेक्शन बनाते हैं, पश्चिम वाला प्रथम पैकेट हस्तंजली के साथ भेजता है।
- वेक्टर पक्षी/स्वीकृति 16 इनलाइन `WSABUF` तक सीमित है, अधिक होने पर हीप में स्थानांतरित; `tcp_send_zc` और `tcp_send` समान हैं, ओवरलेप्ड प्रेषण स्वयं आवेदक बफ़र की प्रति नहीं बनाता।
- `tcp_recv_managed` शून्य-बाइट `WSARecv` से पठन योग्यता का प्रतीक्षा करता है, `FIONREAD` पढ़ने के बाद संकेत के अनुसार न्यूनतम आकार का पूल ब्लॉक उधार लेता है; डेटा किसी अन्य पाठक द्वारा ले ली जा चुकी हो तो पूल ब्लॉक लौटाकर पुनः प्रतीक्षा करता है।
- जब `fs` और `tcp` एक साथ सक्रिय हों, `WinDriver::send_file_handle` तथा `SendFileDriver::send_file_raw` `TransmitFile` से ब्लॉक-दर-ब्लॉक स्थानांतरण करते हैं, एक ब्लॉक की सीमा 0x7FFF_FFFE बाइट; फ़ाइल समय से पूर्व समाप्त होने पर प्रेषित बाइट संख्या लौटाई जाती है।

### UDP बैच प्रक्रिया और विभाजन

`udp` फ़ीचर सक्रिय करना आवश्यक है।

- `WinDriver` `UdpDriver` कार्यान्वयन करता है, जिसमें सिंक्रोनस संरचना (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), असिंक्रोनस एकल-पैकेट और बैच पक्षी/स्वीकृति (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) तथा गैर-ब्लॉकिंग फ़ास्ट-पथ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) शामिल हैं।
- एक बैच की सीमा 64 डेटाग्राम है, विभाजित प्रेषण अधिकतम 512 खंड तक। `gso_max_seg` `UDP_SEND_MSG_SIZE` पढ़कर प्रदाता का USO समर्थन जाँचता है, समर्थित होने पर पूरा लोड बजट लौटाता है, वरना 1; विभाजन-असमर्थन या सीमा-अतिरंजन त्रुटि स्वतः पैकेट-दर-पैकेट प्रेषण पर वापस जाती है।
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` से स्वीकृति-पक्ष मर्ज चालू करता है; अनुपलब्ध प्रदाता इस संरचना की अनदेखी करता है। स्वीकृत संदेश का नियंत्रण बफ़र लंबाई और विस्थापन के अनुसार प्रत्येक एंट्री सत्यापित होता है, छिन्नता या क्षति पर डिकोडिंग रुक जाती है।
- `set_tos_ecn` IPv4 के लिए `IP_TOS` में लिखता है, IPv6 के लिए `IPV6_TCLASS` में; स्वीकृतक `IP_RECVTOS` या `IPV6_RECVTCLASS` से संलग्न ट्रैफ़िक वर्ग के निचले दो बिट को ECN कोड-पॉइंट के रूप में प्राप्त करता है।
- डेटाग्राम सॉकेट अपनाते समय `SIO_UDP_CONNRESET = FALSE` से ICMP पोर्ट-अनासक्त को परवर्ती स्वीकृति में `WSAECONNRESET` के रूप में प्रकट होने से रोक लगाई जाती है; साथ ही `IP_RECVTOS` सक्रिय किया जाता है, IPv6 के लिए अतिरिक्त रूप से `IPV6_RECVTCLASS` तथा `IP_RECVTOS` भी चालू किए जाते हैं।

### यूनिक्स डोमेन सॉकेट

`uds` फ़ीचर सक्रिय करना आवश्यक है।

- `WinDriver` `UdsDriver` कार्यान्वयन करता है, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` तथा `uds_shutdown` प्रदान करता है।
- पथ आवश्यकतानुसार UTF-8 में कोडित फ़ाइल-सिस्टम पथ होना चाहिए; खाली पथ, प्रथम बाइट NUL वाला सैद्धांतिक नाम, आंतरिक NUL, तथा अंत NUL सहित `sun_path` में समाविष्ट न होने वाली लंबाई — सभी अस्वीकृत हैं।
- Windows में `ConnectEx` का लक्ष्य सॉकेट पहले से स्थानीय पता धारण करना आवश्यक है, अतः क्लाइंट पहले तीन-बाइट खाली पता बाइंड करता है; `AcceptEx` प्रत्येक स्वीकृति पर दोनों पक्षों का पूर्ण एड्रेस भंडार तथा दस्तावेज़-निर्धारित अतिरिक्त क्षमता अलग करता है।
- `uds_bind` `WSAEADDRINUSE` पर उस एंट्री की जाँच करता है: केवल वही सॉकेट फ़ाइल हटाकर पुनः प्रयास की जाती है जो अभी भी री-रिज़ॉल्व पॉइंट हो और प्रॉब कनेक्ट `WSAECONNREFUSED` लौटाए; सक्रिय लिसनर, सामान्य फ़ाइल, निर्देशक और प्रतीक-लिंक अपरिवर्तित रहते हैं।

### फ़ाइल संचालन और शून्य-कॉपी प्रेषण

`fs` फ़ीचर सक्रिय करना आवश्यक है।

- `WinFile` `AsRawHandle` तथा `Debug` कार्यान्वयन करता है। हैंडल `Rc<OwnedHandle>` में संचित रहता है, प्रत्येक प्रगतिशील संचालन अपना क्लोन धारण करता है, फ़्यूचर रद्द कर मान त्यागने के बाद भी अंतिम धारक द्वारा ही बंद किया जाता है।
- `WinDriver` `FsDriver` कार्यान्वयन करता है: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, तथा `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- `file_read_at` तथा `file_write_at` उपलब्ध होने पर `IoRing` में प्रविष्ट किए जाते हैं, अतिरिक्त लेखन तथा असमर्थ फ़ाइल हैंडल Overlapped पर चले जाते हैं; `file_sync` प्रथम रिंग फ़्लैश करता है, विफल होने पर `FsOffload` को सौंपता है; `file_set_len` तथा `file_alloc` `SetFileInformationByHandle` के `FileEndOfFileInfo` और `FileAllocationInfo` से पूर्ण होते हैं, पश्चिम वाला केवल आरक्षित क्षेत्र बढ़ाता है, कभी घटाता नहीं; `file_advise` डेटा परिवर्तित नहीं करता, सीधे सफलता लौटाता है।
- `overlapped_read_at` तथा `overlapped_write_at` अनिवार्य रूप से कंप्लीशन पोर्त पथ से गुज़रते हैं, जिससे रिवायर शाखा को रिंग-समर्थक कर्नल पर स्थिर सत्यापन करना सुगम होता है। `fs_offload_pending_cnt` तथा `fs_offload_orphan_cnt` अपूर्ण तथा रद्द-परंतु-असंग्रहीत कार्यों का अवलोकन करते हैं।
- `FsOffload` प्रथम ब्लॉकिंग फ़ाइल कॉल पर प्रारंभ होता है, एकल-थ्रेड में ओपन, सिंक, लंबाई-रचयन, पूर्व-आरक्षण, मेटाडाटा और निर्देशक संचालन चलाता है; कार्य चैनल द्वारा पहुँचते हैं, पूर्ण परिणाम तथा एक वेकअप लूप में लौटते हैं, लूप समाप्ति पर पहले चैनल बंद कर फिर थ्रेड समाप्ति का प्रतीक्षा की जाती है।
- `ioring_info` `Option<IoRingSummary>` लौटाता है, जिसमें `version`, `sq_size`, `cq_size` तथा `can_read`, `can_write`, `can_flush`, `can_cancel` वर्तमान रिंग का वर्णन करते हैं; `ioring_sentinel_cnt` तथा `ioring_cqe_cnt` वेकअप रिकॉर्ड और पूर्णता आइटम की गिनती करते हैं। रिंग अनुपलब्ध होने पर सभी संचालन Overlapped रिवायर बनाए रहते हैं।

### कंसोल सिग्नल

`signal` फ़ीचर सक्रिय करना आवश्यक है।

- `WinSignal` कंसोल इवेंट सब्सक्रिप्शन हैंडल है, `WinDriver` `SignalDriver` कार्यान्वयन करता है: `signal_supported` `SignalSet::SHUTDOWN` लौटाता है, जो इंटर्रप्ट, एग्ज़िट, क्लोज़, लॉगऑफ़ और टर्मिनेट को ढकता है (`CTRL_CLOSE_EVENT` को `SignalKind::Close` में मानचित्रित, `SignalKind::Hangup` केवल Unix द्वारा उपलब्ध, यहाँ असमर्थ लौटाया जाता है); `signal_open` अनुरोध सेट सत्यापित करता है, `signal_next` अगले वितरण की प्रतीक्षा करता है। हैंडल केवल दुर्बल संदर्भ से अंगीकृत लूप को धारण करता है, लूप विनाश के बाद पुकारने पर त्रुटि लौटती है; अन्य लूप के ड्राइवर द्वारा इस हैंडल का उपयोग अस्वीकृत होता है, `signal_close` शक्ति-सम सब्सक्रिप्शन मुक्त करता है। नया हैंडल खोलने से पहले पूर्व वितरण इकट्ठे किए जाते हैं, इवेंट उस पर पुनः-प्रकट नहीं होता।

### न-Windows क्रॉस-बिल्ड

न-Windows लक्ष्य में ड्राइवर, नेटवर्क, फ़ाइल और सिग्नल मॉड्यूल संपीड़ित नहीं होते, केवल `WinError` तथा `From<WinError> for io::Error` निर्यात किए जाते हैं, `platform` मॉड्यूल भी उपस्थित नहीं होता। ऊपर-स्तर वर्कस्पेस अतः Linux, macOS आदि वातावरणों में क्रॉस-प्लेटफ़ॉर्म संपीड़न और जाँच पूर्ण कर सकते हैं।
