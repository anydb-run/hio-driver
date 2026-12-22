[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio के चालण्याच्या וध्यासाठी Windows बैकएंड, MSVC टूलचे인을 दृष्टीने, थेट प下半场端口 आणि Windows 11 `IoRing` वर आधारित, सिंगल-कोरExecution लूपसाठी प्रcessor गरुप टोपोलॉजी, क्रॉस-थ्रेड वाकिंग, TCP, UDP, Unix डोमेन sockets आणि फाइल primitivesपुरवते.

Windowsचा पूर्तिपॉרט इवेंट प्रकार न बदलत, एक वेटिंग एका سات multiple comप्लेशन रेकॉर्ड काढू शकते. `hio_win` प्रत्येक लूपसाठी सम并发 अشبек्त = 1 असलेला बिल्ड्स private port तयार करतो, जमवणी, काढणी आणि waking एकाच थ्रेडमध्ये एकत्र करतो; logic processors 64 च्यावर गेल्यास, affinity प्रcessor गरुप कोडिंगनुसार करते. फाइल स्तरावर Windows 11 वर `IoRing` च्या comप्लेशन इवेंटना `NtAssociateWaitCompletionPacket` द्वारे त्याच port मध्ये जोडले जाते, जुन्या kernel आणि अस्पष्ट ऑपरेशन्स Overlapped मध्ये घेतले जातात.

## मुख्य वैशिष्ट्ये

- मल्टी-प्रcessor गरुप: `WinTopo` `GetLogicalProcessorInformationEx` द्वारे प्रcessor कोर, NUMA nodes आणि गरुप affinity细读 करतो, आणि `GetProcessGroupAffinity` द्वारे प्रक्रियेला उपलब्ध नसलेले پرcessors फिल्टर करतो; CPU ओळ कोडिंग `गरुप नंबर << 6 | गरुप-अंतर्गत bit` अशी केली जाते, placement च्या वेळी `SetThreadGroupAffinity` called केले जाते.
- जेरो-अलॉमेंट comप्लेशन स्लॉट्स: प्रत्येक in-flight operation एक 64-byte, cache line-aligned स्लॉट व्यापते, पहिली 32 bytes व्य恰 64-bit `OVERLAPPED` कव्हर करते, kernelकडून परतावा address म्हणजे स्लॉट address; 4KB पेज बेस कॅश address ला पुन्हा स्लॉट मध्ये parsing करते, बाहेरचे किंवा过期 addresss थेट dereferencing न करता टाकून दिले जातात. एका `GetQueuedCompletionStatusEx` मध्ये सर्वाधिक 256 रेकॉर्ड काढले जातात.
- नो-सिस्टम-कॉल waking: `WinWake`วิ่ง, notified,空闲 तीन-स्थिति shared flags द्वारे सендер आणि लक्ष्य लूप协调 करते; लक्ष्य लूप चालू असेल किंवा अद्याप Pending notification असेल तर फक्त атॉमिक flag बदलले जाते, फक्त目标 known空闲 unleसेलча `PostQueuedCompletionStatus` द्वारे waking रेकॉर्ड पाठवले जाते.
- एक्सटेंด์ட் पॉइंटर लेज解析: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` सर्व अधिրேስ फॅमीलीनुसार प्रत्येक लूपमध्ये एकदा query आणि च cache results, अपयश देखील cache केले जाते. इं디ယलाझेशनच्या वेळी `XP1_IFS_HANDLES` द्वारे प्रत्येक अधिரேस फॅमिलची探测 केली जाते, समर्थन असल्यास `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` आणि `FILE_SKIP_SET_EVENT_ON_HANDLE` set केले जातात, sync comप्लेशन पुन्हा रेकॉर्ड पाठवत नाही.
- मेंजड रिसीव்: `tcp_recv_managed`प्रथम शून्य-byte `WSARecv` द्वारे रीडेबलची वाट पाहतो, buffer न घेता; मग `FIONREAD` द्वारे रीडेबल byte数 वाचतो, hintनुसार सर्वात जवळचा साईझ क्लास उचलतो, आणि एकदाच रीड करतो.
- UDPSegmentation ઇ ਕોயलેशन: `UDP_SEND_MSG_SIZE`សេंड-saidен segmenதेशन (USO) पुरवते, एका वेळी सर्वाधिक 512 segments, IPv4 payload ceiling 65507 bytes, IPv6 65487 bytes; `UDP_RECV_MAX_COALESCED_SIZE`リcv side coalescing (URO) enable करते, `UDP_COALESCED_INFO` आणि ट्रॅफिक वर्ग `WSAMSG` कंट्रोल buffer માં boundary verification आणि decoding करावे. Sockets adopted asпет `SIO_UDP_CONNRESET` द्वारे ICMP port अतिप्रास error reporting बंद करते.
- Unix डोमेन sockets: Windows 10 पासून `AF_UNIX` streaming sockets, path UTF-8 मध्ये encode करून NUL ने समाप्त केले जाते, शून्य path, abstract नाव, अंतर्गत NUL आणि अतिशय लांब paths reject केले जातात; क्लायंट कनेक्शनच्या आधी तीन-byte शून्य address binding करतो. `WSAEADDRINUSE` च्या वेळी फक्त अजूनही reparse point असलेले आणि探测 connection `WSAECONNREFUSED` परतावा देणारे过期 socket files肠道 काढले जातात.
- file ઇ directory primitives: Windows 11 चे `IoRing` قويعان read/write ઇ flush साMDHARD한다, अडिشنल writes, metadata operations आणि जुन्या kernel Overlapped मधून जातात; ओपन timeouts, length rewrite, directory enumeration सारख्या blocking calls पहिल्या वापरालाहीं start केलेला single-threaded `FsOffload` कडे देण्यात येतो. `TransmitFile` फाइल इंटरव्हल्स sockets मध्ये पाठवते, एका वेळी ceiling 0x7FFF_FFFE bytes.

## features gating

| फीचर नाव     | फ法兰கल्प enable  | नवी क्षमता                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| default empty features | नाही       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | नाही       | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` meatळ               |
| `tcp`      | `net`    | `TcpDriver` meatळ, `AcceptEx`/`ConnectEx` connection establishment, vector send/recv, managed packet receive                                   |
| `udp`      | `net`    | `UdpDriver` meatळ, 64-packet batch send/recv, USO/URO, ECN                                                         |
| `uds`      | `net`    | `UdsDriver` meatळ, `AF_UNIX` path encoding ઇ过期 paths recovery                                                  |
| `fs`       | नाही       | `WinFile`, `IoRingSummary`, `FsDriver` meatळ, `IoRing`探测 ઇ `FsOffload`                            |
| `signal`   | नाही       | `WinSignal`, `SignalDriver` meatळ, `simulate_ctrl_event`                                             |

`fs` आणि `tcp` एकदमच enable केल्यावर, `WinDriver` अतिरिक्त `SendFileDriver` meatळ करते, आणि `send_file_handle` ઇ `send_file_raw` पुरवते, `TransmitFile` द्वारे फाइलपासून sockets पर्यंत ट्रान्सफर पूर्ण करते.

## फ़ाइल संरचना

- `src/lib.rs`: मॉड्यूल्स organization, features gating ઇ crate root public export.
- `src/error.rs`: `WinError` ઇ `io::Error` मधे conversion.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, स्लॉट टेबल, पेज address cache ઇ completion port harvesting.
- `src/topo.rs`: `WinTopo`, processor groups ઇ NUMA探测, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: तीन-स्थिति waking flags ઇ `PostQueuedCompletionStatus` waking, `WinWake` meatळ.
- `src/ioring.rs`: `IoRing` डायनамिक loading, `IoRingBridge`, `IoRingSummary` ઇ waiting completion packet association.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock extensions cache ઇ address encoding.
- `src/tcp.rs`: `TcpDriver` meatळ, `AcceptEx`/`ConnectEx`, vector send/recv, managed packet receive ઇ `TransmitFile`.
- `src/udp.rs`: `UdpDriver` meatळ, batch send/recv, USO/URO control messages ઇ per-packet fallback.
- `src/uds.rs`: `UdsDriver` meatळ, local address encoding ઇ过期 paths recovery.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` ઇ Overlapped file primitives.
- `src/signal.rs`: console events subscription ઇ `WinSignal`.
- `examples/wake_cancel.rs`: cross-thread waking, auxiliary drain, staged submits ઇ idle reclaim demo.

## उपयोग ઇ इंटरफेस

खालील पूर्ण चालण्यायोग्य उदाहरण `examples/wake_cancel.rs` कडे对应 करते:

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

### बेसिक ड्राइवर ઇ क्रॉस-थ्रेड waking

- `WinPlatform` `Platform` meatळ करते, `probe_topo` `WinTopo` कडे परतावा देते, `new_driver` वर्तमान थ्रेडला bind करणारे `Rc<WinDriver>` ઇ क्रॉस-थ्रेड ट्रान्सफरयोग्य `WinWake` तयार करते; `WinDriver::new` समान دارەجەدە उपलब्ध आहे.
- `WinDriver` `IoDriver` meatळ करते: `flush_submit` प्रथम auxiliary sources ઇ signal投递 drain करते, `fs` enable असल्यावर मग ring queue flush करते; `submit_wait(None)` completion, waking किंवा signal च्या प्रतिसादासाठी वाट पाहते, `Some(d)`เวटिंग duration限定 करते, शून्य duration फक्त एक non-blocking harvesting करते; `reclaim_idle`空闲 स्लॉट pages, orphan loads ઇ过期 weak hooks reclaimed करते; अतिरिक्त `has_dirty_reclaim`, `raw_poll_handle` ઇ `local_wake` पुरवते.
- `WinDriver` साच्यात `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` ઇ `nop_with_buf` असतात; `net` enable झाल्यावर `wsa_ext_query_cnt` पुरवते.
- `AuxDrain::drain` या runde मध्ये प्रक्रिये केलेल्या एन्ट्री संख्येवर परतावा देते. `submit_wait` kernel मध्ये प्रवेश करण्यापूर्वी ઇ परताव्यानंतर Registered sources एकदा drain करते, त्यामुळे कोर थ्रेडने pushed एन्ट्री定时器च्या वाट पाहण्याची गरज नाही, इतर थ्रेडने pushed एन्ट्री waking सोबतच येतात.
- `WinWake` `RemoteWake` meatळ करते, `wake`任意 thread वर call करता येते. handle बंद झाल्यास call empty operation मध्ये बदलतो; लक्ष्य लूप चालू असेल किंवा Pending notification असेल तर फक्त shared flags बदलले जातात, लक्ष्य空闲 असेल तेव्हाच waking रेकॉर्ड पाठवले जाते. `post_cnt` खरेदी内核 मध्ये प्रवेश करणाऱ्या投递 वारची गणना करते.

### टोपोलॉजी探测 ઇ clock

- `WinTopo` `Topology` meatळ करते, processor cores, NUMA nodes ઇ processor groups细读 करते, प्रक्रियेच्या उपलब्ध गrufen फिल्टर करते, आणि nodes, physical cores, numbers सोर्ट `allowed_cpu_li` करते. `pin_current` गरुप affinity द्वारे वर्तमान थ्रेड bind करते, `pin_verify` गरुप नंबर ઇ mask reread verification करते.
- `WinClock` `Clock` meatळ करते, `now_ns` ઇ `mono_now_ns` दोन्ही performence counters细读 करते; frequency फक्त पहिल्या query च्यावेळी वाचून cache केली जाते, conversion मध्ये 128-bit intermediate values वापरून ओव्हरफ्लॉ avoided केला जातो.
- `platform` मॉड्यूल फक्त Windows build मध्ये असतो, `IS_NATIVE` कायम true असतो.

### जनरल sockets ઇ buffers

`net` feature enable करणे आवश्यक आहे.

- `UnboundSock` अजून कोणत्याही लूपला मानवलेला नसलेला descriptor оྲपते, `AsRawSocket` ઇ `AsSocket` meatळ करते, `domain`, `sock_type` द्वारे प्रोटोकॉल फॅمیلி ઇ प्रकार पहाता येतो, आणि क्रॉस-थ्रेड व्हॅल्यू璜 पण transfeable आहे.
- `WinSock` लूपने adopted केलेला socket आहे, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` ઇ `is_bound` पुरवते, `AsRawSocket` meatळ करते; `tcp` enable झाल्यावर अतिरिक्त `AsKtlsFd` meatळ करते. डिस्ट्रॉक्टरमध्ये प्रथम त्या handle च्या सर्व in-flight operations cancel करते, मग descriptor बंद करते.
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ઇ `mapped_byte_cnt` पुरवते; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` पुरवते, आणि `Deref<[u8]>` ઇ `AsRef<[u8]>` meatळ करते.
- `WinDriver` `NetDriver` meatळ करते, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ઇ `sock_close` पुरवते. सर्व sockets overlapped, non-inheritableطرائटांचे उघडले जातात आणि non-blocking set केले जातात; adoption च्यावेळी या लूपच्या port ला bind केले जाते, आणि `SockCfg`नुसार address reuse, `TCP_NODELAY`, send/recv buffers ઇ `IPV6_V6ONLY` apply केले जाते.

### TCP ट्रान्सपोर्ट

- `tcp` feature enable झाल्यावर, `WinDriver` `TcpDriver` meatळ करते: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ઇ `tcp_shutdown`.
- `tcp_accept_unbound` `AcceptEx` द्वारे receive करते, नवीन descriptor port बाहेर उघडले जाते, पहले其他 cores वर ट्रान्सफर केले जाऊ शकते त्यास្يىن adoption; `tcp_connect` ઇ `tcp_connect_with` `ConnectEx` द्वारे connection establishment करते, शेवटचा पहिला packet handshake सोबत पाठवतो.
- வெக்டர் send/recv 16 inline `WSABUF` torchीच्या मर्यादेत असते, ашып गेल्यां Stack बाहेर moving केले जाते; `tcp_send_zc` `tcp_send` बराबर आहे, overlapped sends स्वतः caller buffer पुन्हा कॉपी नाही करते.
- `tcp_recv_managed` शून्य-byte `WSARecv` द्वारे रीडेबलची वाट पाहते, `FIONREAD` reading नंतर hintनुसार smallest आकाराचा pool block उचलते; डेटा इतर reader 레스ेक्ट त्याच वेळी pool block परत करते आणि पुन्हा वाट पाहते.
- `fs` ઇ `tcp` एकदमच enable केल्यावर, `WinDriver::send_file_handle` ઇ `SendFileDriver::send_file_raw` `TransmitFile` द्वारे chunks मध्ये搬运 करते, एका chunk ची ceiling 0x7FFF_FFFE bytes; फाइल आधीच समाप्त झाल्यास send केलेले bytes count वर परतावा देते.

### UDP batching ઇ segmentation

`udp` feature enable करणे आवश्यक आहे.

- `WinDriver` `UdpDriver` meatळ करते, ज्यामध्ये sync config (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet ઇ batch send/recv (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) आणि non-blocking fast paths (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) समाविष्ट आहेत.
- एका बॅचची ceiling 64 datagrams आहे, segmented sends सर्वाधिक 512 segments. `gso_max_seg` `UDP_SEND_MSG_SIZE` reading द्वारे provider USO support करता का नाही तेตัดสิน करते, समर्थन असल्यास संपूर्ण payload budget परतावा देते, नाही तर 1; segmentation न的支持 किंवा ceiling पेक्षा जास्त error automatically per-packet send मध्ये rollback करते.
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` द्वारे recv coalescing switch करते; नसलेला provider या setting ना कर्त्त करतो. received messages controller buffer length ઇ offset द्वारे प्रति-ент्री verification करते, truncation किंवा corruption च्यावेळी decoding थांबवते.
- `set_tos_ecn` IPv4 साठी `IP_TOS` मध्ये write करते, IPv6 साठी `IPV6_TCLASS` मध्ये write करते; receiver `IP_RECVTOS` किंवा `IPV6_RECVTCLASS` द्वारे जोडलेल्या ट्रॅफिक वर्ग मधून the lowest two bits ECN codepoint च्या रुपात घेते.
- Datagram sockets adopted aspet `SIO_UDP_CONNRESET = FALSE` द्वारे ICMP port unreachable नंतरच्या receive मध्ये `WSAECONNRESET` म्हणूनแสดง होणे blocked करते; `IP_RECVTOS` पण enable केले जाते, IPv6 साठी अतिरिक्त `IPV6_RECVTCLASS` ઇ `IP_RECVTOS` enable केले जातात.

### Unix डोमेन sockets

`uds` feature enable करणे आवश्यक आहे.

- `WinDriver` `UdsDriver` meatळ करते, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ઇ `uds_shutdown` पुरवते.
- path कェ UTF-8 मध्ये encode करता येणारा फ़ाइल सिस्टम path असणे आवश्यक आहे; शून्य path, पहिला byte NUL असलेले abstract नाव, अंतर्गत NUL, आणि trailing NUL सह `sun_path` मध्ये बसत नाही अशा लांबी rejection केले जातात.
- Windows च्या दृष्टीने `ConnectEx` चे लक्ष्य socket पहिला local address असणे आवश्यक आहे, त्यामुळे क्लायंट प्रथम तीन-byte शून्य address bind करतो; `AcceptEx` प्रत्येक receive साठी दोन्ही बाजूंची पूर्ण address storage ઇ documents талап केलेले reservation करतो.
- `uds_bind` `WSAEADDRINUSE` का울मध्ये त्या एन्ट्रीची तपशीलरデクशन करते: फक्त अजूनही reparse point असलेले आणि探测 connection `WSAECONNREFUSED` परतावा देणारे socket files肠道 delete केल्यानंतर retry केले जातात; active listeners, सामान्य files, directories ઇ symbolic links त्याच รูปराखाली ठेवले जातात.

### फ़ाइल operations ઇ zero-copy send

`fs` feature enable करणे आवश्यक आहे.

- `WinFile` `AsRawHandle` ઇ `Debug` meatळ करते. handle `Rc<OwnedHandle>` मध्ये save केले जाते, प्रत्येक in-flight operation स्वतःचे काئون येते, future cancel करणे ઇ value discarding नंतरही शेवटचा holder बंद करतो.
- `WinDriver` `FsDriver` meatळ करते: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, आणि `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` ઇ `file_write_at` उपलब्ध असल्यास `IoRing` मध्ये submit केले जातात, appends writes ઇ अsupported file handles Overlapped मध्ये जातात; `file_sync` आधी ring flush优先 करते, अपयशा नंतर `FsOffload` कडे देतात; `file_set_len` ઇ `file_alloc` `SetFileInformationByHandle` च्या `FileEndOfFileInfo` ઇ `FileAllocationInfo` द्वारे पूर्ण केले जातात, शेवटचा फक्त reservation विस्तारतो jyava संकुचित करत नाही; `file_advise` डेटा बदलत नाही, थेट यश परतावा देते.
- `overlapped_read_at` ઇ `overlapped_write_at` comप्लेशन port path अधिकृतपणे वापरतात, fallback branch support ring असलेल्या kernel वर verification सोयीस्कर करण्यासाठी. `fs_offload_pending_cnt` ઇ `fs_offload_orphan_cnt` incomplete ઇ canceled परंतु harvested नसलेल्या tasks चे निरीक्षण करतात.
- `FsOffload` पहिल्या blocking file call च्यावेळी launch होते, single-threaded ئېچىپ, sync, length rewrite, preallocation, metadata ઇ directory operations执行 करते; tasks channel द्वारे पोहोचवले जातात, completion results ઇ एक waking लूप कडे परतावा देते, लूप exit च्यावेळी प्रथम channel बंद करते मग thread completion च्या वाट पाहते.
- `ioring_info` `Option<IoRingSummary>` कडे परतावा देते, ज्यामध्ये `version`, `sq_size`, `cq_size` ઇ `can_read`, `can_write`, `can_flush`, `can_cancel` वर्तमान ring वर्णन करते; `ioring_sentinel_cnt` ઇ `ioring_cqe_cnt` waking records ઇ comप्लेशन एन्ट्री ची गणना करते. ring उपलब्ध नसल्यास सर्व operations Overlapped fallback ठेवतात.

### कॉन्ट्रोल सिग्नल्स

`signal` feature enable करणे आवश्यक आहे.

- `WinSignal` console events subscription handle आहे, `WinDriver` `SignalDriver` meatळ करते: `signal_supported` `SignalSet::SHUTDOWN` कडे परतावा देते, interrupt, exit, close, logout ઇ termination कव्हर करते (`CTRL_CLOSE_EVENT` `SignalKind::Close` मध्ये mapping केले जाते, `SignalKind::Hangup` फक्त Unix पुरवते, येथे अsupport परतावा देते); `signal_open` request set verification करते, `signal_next` पुढील投递 च्या वाट पाहते. handle फक्त owning लूपवर weak reference ठेवते, लूप नष्ट झाल्यास call error कडे परतावा देते; इतर लूपच्या ड्राइवरद्वारे handle वापर rejection केले जाते, `signal_close` idempotent subscription release करते. नवीन handle उघडण्यापूर्वी प्रथम historical投递 harvesting केली जाते, events त्यावर पुन्हा playback केले नाही.

### Non-Windows क्रॉस-बUILD

Non-Windows targets वर ड्राइवर, networking, files ઇ signals modules ची compilation केली जात नाही, फक्त `WinError` ઇ `From<WinError> for io::Error` export केले जातात, `platform` मॉड्यूल देखील अस्तित्वात नाही. वरील workspace यामुळे Linux, macOS इत्यादी परिस्थितींमध्ये क्रॉस-प्लॅटफॉर्म compilation ઇ verification पूर्ण करू शकते.
