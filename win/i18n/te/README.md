[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio రన్‌టైమ్‌కు సంబంధించిన Windows బ్యాక్‌ఎండ్, MSVC టూల్‌చేయిన్‌కు అనుకూలంగా, కంప్లీషన్ పోర్టులు మరియు Windows 11 `IoRing` పై నేరుగా ఆధారపడి నిర్మించబడింది; సింగ్ల్‌కోర్ ఎగ్జియూషన్ లూప్‌కు ప్రాసెసర్ గ్రూప్ టోపోలాజీ, క్రాస్-థ్రెడ్ వేకింగ్, TCP, UDP, Unix డొమేన్ సాక్సెట్లు మరియు ఫైల్ ప్రైమ్రివ్‌లను అందిస్తుంది.

Windows కంప్లీషన్ పోర్టులు ఈవెంట్ రకాలను వేరుచేయవు; ఒకే వేట్‌లో అనేక కంప్లీషన్ రికార్డులను ఒకేసారి సేకరించవచ్చు. `hio_win` ప్రతి లూప్‌కు కన్కరెన్సీ 1 వైపున ప్రైవేట్ పోర్ట్‌ను సృష్టిస్తుంది; సబ్మిట్, హార్వెస్ట్, వేకింగ్ అన్నీ అదే థ్రెడ్‌కు కేంద్రీకృతం అవుతాయి; లాజికల్ ప్రాసెసర్లు 64 కంటే ఎక్కువగా ఉన్నప్పుడు అఫీనిటీ ప్రాసెసర్ గ్రూప్ ఆధారంగా ఎన్‌కోడ్ చేయబడుతుంది. ఫైల్ లేయర్ Windows 11 పై `IoRing` కంప్లీషన్ ఈవెంట్‌లను `NtAssociateWaitCompletionPacket` ద్వారా అదే పోర్ట్‌లో సేకరిస్తుంది; పాత కర్నెల్‌లు మరియు మద్దతు లేని ఆపరేషన్లు Overlapped కి రీఫాల్ చేస్తాయి.

## ప్రధాన ప్రత్యేకతలు

- మల్టీ-ప్రాసెసర్ గ్రూప్‌లు: `WinTopo` `GetLogicalProcessorInformationEx` ద్వారా ప్రాసెసర్ కోర్లు, NUMA నోడ్లు మరియు గ్రూప్ అఫీనిటీని చదువుతుంది, `GetProcessGroupAffinity` ద్వారా ప్రాసెస్‌కు అందుబాటులో లేని ప్రాసెసర్లను తొలగిస్తుంది; CPU గుర్తింపు `గ్రూప్_నంబర్ << 6 | గ్రూప్_పైన_బిట్` గా ఎన్‌కోడ్ చేయబడుతుంది, ప్లేస్‌మెంట్ సమయంలో `SetThreadGroupAffinity` ని పిలుస్తుంది.
- జీరో-అలొకేషన్ కంప్లీషన్ స్లాటులు: ప్రతి అన్-ఫ్లైట్ ఆపరేషన్ ఒక 64 బైట్, క్యాష్-లైన్ అలైన్డ్ స్లాట్‌ను ఆక్రమిస్తుంది, ముందు 32 బైట్లు ఖచ్చితంగా 64-బిట్ `OVERLAPPED` ని కవర్ చేస్తాయి, కర్నెల్ రిటర్న్ చేసే డ్రెస్సు అనేది స్లాట్ డ్రెస్సు; 4KB పేజ్ బేస్ డ్రెస్సు క్యాష్ డ్రెస్సును స్లాట్‌కు రీసాల్వ్ చేస్తుంది, బయటి లేదా పురాతన డ్రెస్సులు డీరిఫరెన్స్ చేయకుండా నేరుగా తిరస్కరించబడతాయి. ఒక `GetQueuedCompletionStatusEx` గరిష్టంగా 256 రికార్డులను సేకరిస్తుంది.
- సిస్టమ్ కాలింగ్ లేని వేకింగ్: `WinWake` రన్‌నింగ్, నోటిఫైడ్, ఐడిల్ త్రి-స్థితి షేర్డ్ ఫ్లాగ్‌తో సెండర్ మరియు టార్గెల్ లూప్‌ను కోఆర్డినేట్ చేస్తుంది; టార్గెల్ లూప్ రన్‌నింగ్‌లో లేదా పెండింగ్ నోటిఫికేషన్ ఉన్నప్పుడు అటామిక్ ఫ్లాగ్‌ను మాత్రమే మారుస్తుంది, టార్గెల్ ఐడిల్‌లోకి వెళ్లితేనే `PostQueuedCompletionStatus` తో వేక్ రికార్డ్‌ను డెలివర్ చేస్తుంది.
- ఎక్స్టెండెడ్ పాయింటర్ లేజీ రిసల్యూషన్: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` అన్నీ ప్రతి అడ్రెస్ ఫ్యామిలీలో ప్రతి లూప్‌లో ఒకసారి క్వెరీ చేయబడి క్యాష్ చేయబడతాయి, ఫెయిల్‌అర్లు కూడా క్యాష్ చేయబడతాయి. ఇనిషియలైజేషన్‌లో `XP1_IFS_HANDLES` తో ప్రతి అడ్రెస్ ఫ్యామిలీని ప్రోబ్ చేస్తుంది, మద్దతు ఉంటే `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` మరియు `FILE_SKIP_SET_EVENT_ON_HANDLE` ను సెట్ చేస్తుంది, సింక్రోనస్ కంప్లీషన్ మరింత రికార్డులను డెలివర్ చేయదు.
- మేనేజ్డ్ రీసీవ్: `tcp_recv_managed` ముందుగా జీరో-బైట్ `WSARecv` తో రీడబుల్ వేచి ఉంటుంది, బఫర్ ఆక్రమించదు; తరువాత `FIONREAD` తో రీడబుల్ బైట్ల సంఖ్యను చదువుతుంది, హింట్ ప్రకారం అతి సమీప సైజ్ క్లాస్‌ను బాడ్రో చేస్తుంది, తర్వాత ఒకసారిగా రీడ్ చేస్తుంది.
- UDP సెగ్మెంటేషన్ మరియు కోలీస్యింగ్: `UDP_SEND_MSG_SIZE` సెండ్-సైడ్ సెగ్మెంటేషన్ (USO) అందిస్తుంది, ఒకసారి గరిష్టంగా 512 సెగ్మెంట్లు, IPv4 పేలోడ్ పరిమితి 65507 బైట్లు, IPv6 కోసం 65487 బైట్లు; `UDP_RECV_MAX_COALESCED_SIZE` రీసీవ్-సైడ్ కోలీస్యింగ్ (URO) ని ఆన్ చేస్తుంది, `UDP_COALESCED_INFO` మరియు ట్రాఫిక్ క్లాస్ `WSAMSG` కంట్రోల్ బఫర్లు నుంచి బౌండరీ వాలిడేషన్ తో డీకోడ్ చేయబడతాయి. సాక్సెట్ అడాప్షన్‌లో `SIO_UDP_CONNRESET` తో ICMP పోర్ట్ అన్‌రిచబుల్ ఎర్రర్ రిపోర్టింగ్ ఆఫ్ చేయబడుతుంది.
- Unix డొమేన్ సాక్సెట్లు: Windows 10 నుండి `AF_UNIX` స్ట్రిమ్ సాక్సెట్లు, పాత్లు UTF-8 లో ఎన్‌కోడ్ చేయబడి NUL తో ముగిస్తాయి; ఖాళీ పాత్లు, ఆబ్ట్రాక్ట్ నేమ్స్, ఇంటర్నల్ NUL మరియు అతిపొడవు పాత్లను తిరస్కరిస్తాయి; క్లయింట్ కనెక్ట్ ముందుగా త్రి-బైట్ ఖాళీ అడ్రెస్‌ను బైండ్ చేస్తుంది. `WSAEADDRINUSE` సందర్భంలో ఇంకా రీపార్స్ పాయింట్‌గా ఉన్న మరియు ప్రోబ్ కనెక్షన్ `WSAECONNREFUSED` ని రిటర్న్ చేసే అస్టేల్ సాక్సెట్ ఫైల్‌లను మాత్రమే తొలగిస్తుంది.
- ఫైల్ మరియు డైరెక్టరీ ప్రైమ్రివ్‌లు: Windows 11 `IoRing` పొజిషన్డ్ రీడ్/రాइट మరియు ఫ్లాష్‌ను సవలంబిస్తుంది, అప్‌పెండ్ రాइट, మెటాడేటా ఆపరేషన్లు మరియు పాత కర్నెల్లు Overlapped కి వెళ్తాయి; ఓపెన్ టైమాంటర్ పాత్లు, లెంగ్త్ రీవ్రైట్, డైరెక్టరీ ఎన్యుమరేషన్ వంటి బ్లాకింగ్ కాలింగ్‌లు మొదటి వాడకంలో ప్రారంభించే సింగ్ల్-థ్రెడ్ `FsOffload` కి అదనం చేయబడతాయి. `TransmitFile` ఫైల్ రేంజ్‌ను సాక్సెట్‌కు పంపుతుంది, సింగిల్ ఆపరేషన్ పరిమితి 0x7FFF_FFFE బైట్లు.

## ఫీచర్ గేటింగ్

| ఫీచర్ నేమ్ | సంబంధిత ఆన్ | కొత్త సామర్థ్యం |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| డిఫాల్ట్ ఖాళీ ఫీచర్ | లేదు | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | లేదు | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` ఇంప్లీమెంటేషన్ |
| `tcp` | `net` | `TcpDriver` ఇంప్లీమెంటేషన్, `AcceptEx`/`ConnectEx` కనెక్షన్, వెక్టర్ I/O, మేనేజ్డ్ రీసీవ్ |
| `udp` | `net` | `UdpDriver` ఇంప్లీమెంటేషన్, 64 ప్యాక్ెట్ బ్యాచ్ I/O, USO/URO, ECN |
| `uds` | `net` | `UdsDriver` ఇంప్లీమెంటేషన్, `AF_UNIX` పాత్ ఎన్‌కోడింగ్ మరియు అస్టేల్ పాత్ రికవరీ |
| `fs` | లేదు | `WinFile`, `IoRingSummary`, `FsDriver` ఇంప్లీమెంటేషన్, `IoRing` ప్రోబింగ్ మరియు `FsOffload` |
| `signal` | లేదు | `WinSignal`, `SignalDriver` ఇంప్లీమెంటేషన్, `simulate_ctrl_event` |

`fs` మరియు `tcp` రెండూ ఆన్ చేయినప్పుడు, `WinDriver` అదనంగా `SendFileDriver` ని ఇంప్లీమెంట్ చేస్తుంది, `send_file_handle` మరియు `send_file_raw` ను అందిస్తుంది, `TransmitFile` తో ఫైల్-ఫ్రమ్-సాక్సెట్ ట్రాన్స్‌ఫర్‌ను పూర్తి చేస్తుంది.

## ఫైల్ లేఅవుట్

- `src/lib.rs`: మోడ్యూల్ ఆర్గనైజేషన్, ఫీచర్ గేటింగ్ మరియు క్రేట్ రూట్ పబ్లిక్ ఎక్స్పోర్టులు.
- `src/error.rs`: `WinError` మరియు `io::Error` కి ట్రాన్స్‌ఫార్మేషన్.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, స్లాట్ టేబుల్, పేజ్ డ్రెస్సు క్యాష్ మరియు కంప్లీషన్ పోర్ట్ హార్వెస్టింగ్.
- `src/topo.rs`: `WinTopo`, ప్రాసెసర్ గ్రూప్ మరియు NUMA ప్రోబింగ్, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: త్రి-స్థితి వేక్ ఫ్లాగ్ మరియు `PostQueuedCompletionStatus` వేకింగ్, `WinWake` ఇంప్లీమెంటేషన్.
- `src/ioring.rs`: `IoRing` డైనమిక్ లోడింగ్, `IoRingBridge`, `IoRingSummary` మరియు వేట్ కంప్లీషన్ ప్యాకెట్ అసోసియేషన్.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock ఎక్స్టెన్షన్ క్యాష్ మరియు అడ్రెస్ ఎన్‌కోడింగ్.
- `src/tcp.rs`: `TcpDriver` ఇంప్లీమెంటేషన్, `AcceptEx`/`ConnectEx`, వెక్టర్ I/O, మేనేజ్డ్ రీసీవ్ మరియు `TransmitFile`.
- `src/udp.rs`: `UdpDriver` ఇంప్లీమెంటేషన్, బ్యాచ్ I/O, USO/URO కంట్రోల్ మెసేజ్లు మరియు పెర్-ప్యాక్ెట్ రీఫాల్.
- `src/uds.rs`: `UdsDriver` ఇంప్లీమెంటేషన్, లొకల్ అడ్రెస్ ఎన్‌కోడింగ్ మరియు అస్టేల్ పాత్ రికవరీ.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` మరియు Overlapped ఫైల్ ప్రైమ్రివ్‌లు.
- `src/signal.rs`: కన్సోల్ ఈవెంట్ సబ్‌స్క్రిప్షన్ మరియు `WinSignal`.
- `examples/wake_cancel.rs`: క్రాస్-థ్రెడ్ వేకింగ్, ఆక్సిలరీ డ్రెయినింగ్, స్టేజ్డ్ సబ్మిట్ మరియు ఐడిల్ రీక్లెయిమ్ డెమో.

## వాడకం మరియు ఇంటర్ఫేస్

క్రింద ఉన్న పూర్తి రన్నబుల్ ఉదాహరణ `examples/wake_cancel.rs` కి అనుగుణంగా ఉంది:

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

### బేసిక్ డ్రైవర్ మరియు క్రాస్-థ్రెడ్ వేకింగ్

- `WinPlatform` `Platform` ని ఇంప్లీమెంట్ చేస్తుంది, `probe_topo` `WinTopo` ని రిటర్న్ చేస్తుంది, `new_driver` కరెంట్ థ్రెడ్‌కు బైండ్ చేయబడిన `Rc<WinDriver>` మరియు క్రాస్-థ్రెడ్ ట్రాన్స్‌ఫర్ చేయగల `WinWake` ని సృష్టిస్తుంది; `WinDriver::new` సమానంగా ఉపయోగించవచ్చు.
- `WinDriver` `IoDriver` ని ఇంప్లీమెంట్ చేస్తుంది: `flush_submit` ముందుగా ఆక్సిలరీ సోర్స్లు మరియు సిగ్నల్ డెలివరీలను డ్రెయిన్ చేస్తుంది, `fs` ఆన్ ఉంటే రింగ్ క్యూ‌ను ఫ్లాష్ చేస్తుంది; `submit_wait(None)` కంప్లీషన్, వేక్ లేదా సిగ్నల్ వేచి ఉంటుంది, `Some(d)` వేట్ వ్యవధిని నిర్దేశిస్తుంది, జీరో వ్యవధి ఒకసారిగా నాన్-బ్లాకింగ్ హార్వెస్ట్‌ను మాత్రమే చేస్తుంది; `reclaim_idle` ఐడిల్ స్లాట్ పేజ్లు, ఆర్పాన్ పేలోడ్లు మరియు పురాతన వేక్ హుక్‌లను రీక్లెయిమ్ చేస్తుంది; అదనంగా `has_dirty_reclaim`, `raw_poll_handle`, `local_wake` అందుబాటులో ఉన్నాయి.
- `WinDriver` తో పాటు `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop`, `nop_with_buf` అందుబాటులో ఉన్నాయి; `net` ఆన్ చేయగా `wsa_ext_query_cnt` అందుబాటులోకి వస్తుంది.
- `AuxDrain::drain` రికరెంట్ లూప్‌లో ప్రాసెస్ చేసిన ఎంట్రీల సంఖ్యను రిటర్న్ చేస్తుంది. `submit_wait` కర్నెల్‌లోకి వెళ్ళే ముందు మరియు రిటర్న్ తరువాత రెండుసార్లు రజిస్టర్డ్ సోర్స్లను డ్రెయిన్ చేస్తుంది, కాబట్టి కోర్ థ్రెడ్ నుండి పుష్ చేసిన ఎంట్రీలు టైమర్ వేచి ఉండక్కర లేదు, ఇతర థ్రెడ్ల నుండి పుష్ చేసిన ఎంట్రీలు వేకింగ్‌తో కలిసి అందుతాయి.
- `WinWake` `RemoteWake` ని ఇంప్లీమెంట్ చేస్తుంది, `wake` ఏ థ్రెడ్‌లోనైనా పిలువబడవచ్చు. హాండిల్ క్లోజ్ తర్వాత పిలిస్తే నాప్ అవుతుంది; టార్గెల్ లూప్ రన్‌నింగ్‌లో లేదా పెండింగ్ నోటిఫికేషన్ ఉన్నప్పుడు షేర్డ్ ఫ్లాగ్‌ను మాత్రమే మారుస్తుంది, టార్గెల్ ఐడిల్‌లో ఉన్నప్పుడే వేక్ రికార్డును డెలివర్ చేస్తుంది. `post_cnt` కర్నెల్‌లోకి ఎంతసార్లు వాస్తవంగా డెలివర్ అయినట్లు లెక్కిస్తుంది.

### టోపోలాజీ ప్రోబింగ్ మరియు క్లాక్

- `WinTopo` `Topology` ని ఇంప్లీమెంట్ చేస్తుంది, ప్రాసెసర్ కోర్లు, NUMA నోడ్లు మరియు ప్రాసెసర్ గ్రూప్లను చదువుతుంది, ప్రాసెస్ అందుబాటులోని గ్రూప్‌లతో ఫిల్టర్ చేసి, నోడ్, ఫిజికల్ కోర్, నంబర్ ఆధారంగా `allowed_cpu_li` ని సార్ట్ చేస్తుంది. `pin_current` గ్రూప్ అఫీనిటీ తో కరెంట్ థ్రెడ్‌ను బైండ్ చేస్తుంది, `pin_verify` గ్రూప్ నంబర్ మరియు మెస్క్ వేచే చెక్ చేస్తుంది.
- `WinClock` `Clock` ని ఇంప్లీమెంట్ చేస్తుంది, `now_ns` మరియు `mono_now_ns` రెండూ పర్ఫార్మెన్స్ కౌంటర్ చదువుతాయి; ఫ్రీక్వెన్సీ మొదటి క్వెరీ సమయంలో మాత్రమే చదివి క్యాష్ చేయబడుతుంది, కన్వర్జన్ 128-బిట్ ఇంటర్మీడియేట్ విలువతో ఓవర్‌ఫ్లూ నివారణ కోసం.
- `platform` మోడ్యూల్ Windows బిల్డ్లలో మాత్రమే ఉంటుంది, `IS_NATIVE` ఎల్లప్పుడూ ట్రూ.

### జనరల్ సాక్సెట్ మరియు బఫర్లు

`net` ఫీచర్ ఆన్ చేయాలి.

- `UnboundSock` ఏ లూప్‌కీనీ ఇంకా అట్రిబ్యూట్ చేయని డిస్క్రిప్టర్‌ను క్యాప్సల్ చేస్తుంది, `AsRawSocket` మరియు `AsSocket` ని ఇంప్లీమెంట్ చేస్తుంది, `domain`, `sock_type` తో ప్రోటోకాల్ ఫ్యామిలీ మరియు రకం చూడవచ్చు, థ్రెడ్ల మధ్య బై-వాల్యూ ట్రాన్స్‌ఫర్ చేయవచ్చు.
- `WinSock` ఏ లూప్ తీసుకుని పోయిన సాక్సెట్, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success`, `is_bound` అందిస్తుంది, `AsRawSocket` ని ఇంప్లీమెంట్ చేస్తుంది; `tcp` ఆన్ చేయగా అదనంగా `AsKtlsFd` ని ఇంప్లీమెంట్ చేస్తుంది. డీస్ట్రక్టర్‌లో ఆ హాండిల్‌కు సంబంధించిన అన్-ఫ్లైట్ ఆపరేషన్లన్నీ రిపల్ చేసి, తరువాత డిస్క్రిప్టర్‌ను క్లోజ్ చేస్తుంది.
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt`, `mapped_byte_cnt` అందిస్తుంది; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` అందిస్తుంది, `Deref<[u8]>` మరియు `AsRef<[u8]>` ని ఇంప్లీమెంట్ చేస్తుంది.
- `WinDriver` `NetDriver` ని ఇంప్లీమెంట్ చేస్తుంది, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` అందిస్తుంది. అన్ని సాక్సెట్లు ఓవర్ల్యాప్డ్, నాన్-హెరిటేబుల్ మోడ్‌లో ఓపెన్ చేయబడి నాన్-బ్లాకింగ్‌కు సెట్ చేయబడతాయి; అడాప్షన్ సమయంలో కరెంట్ లూప్ పోర్ట్‌కు బైండ్ చేయబడి, `SockCfg` ప్రకారం అడ్రెస్ రీయుస్, `TCP_NODELAY`, I/O బఫర్లు, `IPV6_V6ONLY` అప్లై చేయబడతాయి.

### TCP ట్రాన్స్‌పోర్ట్

- `tcp` ఫీచర్ ఆన్ చేయగా, `WinDriver` `TcpDriver` ని ఇంప్లీమెంట్ చేస్తుంది: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, `tcp_shutdown`.
- `tcp_accept_unbound` `AcceptEx` తో అసెప్ట్ చేస్తుంది, కొత్త డిస్క్రిప్టర్ పోర్ట్ బయట ఓపెన్ చేయబడి ముందుగా ఇతర కోర్‌కు మోవ్ చేసి తరువాత అడాప్ట్ చేయవచ్చు; `tcp_connect` మరియు `tcp_connect_with` `ConnectEx` తో కనెక్ట్ చేస్తాయి, రెండోది ఫస్ట్ ప్యాక్ెట్‌ను హ్యాండ్‌షేక్ తో కలిసి పంపుతుంది.
- వెక్టర్ I/O 16 ఇన్‌లైన్ `WSABUF` పరిమితిలో, అదే వివరమైతే హీప్‌కి మొలెట్ చేస్తుంది; `tcp_send_zc` మరియు `tcp_send` ఒకేవిధంగా, ఓవర్ల్యాప్డ్ సెండ్ కాల్-సైడ్ బఫర్‌ను నకల చేయదు.
- `tcp_recv_managed` జీరో-బైట్ `WSARecv` తో రీడబుల్ వేచి ఉంటుంది, `FIONREAD` చదివి హింట్ ప్రకారం అతి చిన్న సైజ్ పుల్ బ్లాక్‌ను బాడ్రో చేస్తుంది; డేటా ఇతర రీడర్ తీసుకునిపోతే పుల్ బ్లాక్‌ను రిటర్న్ చేసి మళ్ళీ వేచి ఉంటుంది.
- `fs` మరియు `tcp` రెండూ ఆన్ ఉంటే, `WinDriver::send_file_handle` మరియు `SendFileDriver::send_file_raw` `TransmitFile` తో చంక్డ్ ట్రాన్స్‌ఫర్ చేస్తాయి, సింగిల్ చంక్ పరిమితి 0x7FFF_FFFE బైట్లు; ఫైల్ ముందుగా ముగిస్తే సెంట్ బైట్ల సంఖ్యను రిటర్న్ చేస్తుంది.

### UDP బ్యాచ్ మరియు సెగ్మెంటేషన్

`udp` ఫీచర్ ఆన్ చేయాలి.

- `WinDriver` `UdpDriver` ని ఇంప్లీమెంట్ చేస్తుంది, సింక్రోనస్ కాన్ఫిగరేషన్ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), అసింక్ సింగిల్-ప్యాక్ెట్ మరియు బ్యాచ్ I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), నాన్-బ్లాకింగ్ ఫాస్ట్-పాత్ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)తో పాటు.
- సింగిల్ బ్యాచ్ పరిమితి 64 డేటాగ్రామ్లు, సెగ్మెంటెడ్ సెండ్ గరిష్టంగా 512 సెగ్మెంట్లు. `gso_max_seg` `UDP_SEND_MSG_SIZE` చదివి ప్రొవైడర్ USO మద్దతు పరీక్షిస్తుంది, మద్దతు ఉంటే అంతా పేలోడ్ బడ్జెట్‌ను రిటర్న్ చేస్తుంది, లేకపోతే 1 ని రిటర్న్ చేస్తుంది; సెగ్మెంటేషన్ మద్దతు లేక లేదా పరిమితి మించిన ఎర్రర్లు ఆటామటిక్‌గా పెర్-ప్యాక్ెట్ సెండ్‌కు రీఫాల్ చేస్తాయి.
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` తో రీసీవ్-సైడ్ కోలీస్యింగ్‌ను ఆన్ చేస్తుంది; మద్దతు లేని ప్రొవైడర్లు ఆ సెటింగ్‌ను ఇగ్నోర్ చేస్తాయి. రీసీవ్డ్ మెసేజ్ కంట్రోల్ బఫర్లు లెంత్ మరియు ఆఫ్సెట్ ప్రకారం ప్రత్యేకంగా వాలిడేట్ చేయబడతాయి, ట్రంకేషన్ లేదా కరప్షన్ వచ్చినప్పుడు డీకోడింగ్ ఆగిపోతుంది.
- `set_tos_ecn` IPv4 కోసం `IP_TOS` ఇవ్రైట్ చేస్తుంది, IPv6 కోసం `IPV6_TCLASS` ఇవ్రైట్ చేస్తుంది; రీసీవర్‌లో `IP_RECVTOS` లేదా `IPV6_RECVTCLASS` ద్వారా అటాచ్ చేయబడిన ట్రాఫిక్ క్లాస్ నుంచి అతి తక్కువ రెండు బిట్లను ECN కోడ్‌పాయింట్‌గా తీసుకుంటుంది.
- డేటాగ్రామ్ సాక్సెట్లు అడాప్షన్ సమయంలో `SIO_UDP_CONNRESET = FALSE` తో ICMP పోర్ట్ అన్‌రిచబుల్ తరువాత రీసీవ్‌లలో `WSAECONNRESET` గా కనిపించకుండా నిరోధిస్తాయి; `IP_RECVTOS` కూడా ఆన్ చేస్తాయి, IPv6 కోసం అదనంగా `IPV6_RECVTCLASS` మరియు `IP_RECVTOS` ఆన్ చేస్తాయి.

### Unix డొమేన్ సాక్సెట్

`uds` ఫీచర్ ఆన్ చేయాలి.

- `WinDriver` `UdsDriver` ని ఇంప్లీమెంట్ చేస్తుంది, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, `uds_shutdown` అందిస్తుంది.
- పాస్స్స్ UTF-8 లో ఎన్‌కోడ్ చేయగల ఫైల్-సిస్టమ్ పాస్‌గా ఉండాలి; ఖాళీ పాస్స్, మొదటి బైట్ NUL ఆబ్ట్రాక్ట్ నేమ్స్, ఇంటర్నల్ NUL, మరియు NUL తో కలిసి `sun_path` లో ఇంకాకుండా ఉండే పొడవులు అన్నీ తిరస్కరించబడతాయి.
- Windows `ConnectEx` టార్గెల్ సాక్సెట్‌కు ముందుగా లొకల్ అడ్రెస్ ఉండాలని అడిగినందున, క్లయింట్ ముందుగా త్రి-బైట్ ఖాళీ అడ్రెస్‌ను బైండ్ చేస్తుంది; `AcceptEx` ప్రతి అసెప్ట్‌లో రెండు వైపుల పూర్తి అడ్రెస్ స్టోరేజ్ మరియు డాక్యూమెంట్‌లో అడిగిన మార్జిన్‌ను రిజర్వ్ చేస్తుంది.
- `uds_bind` `WSAEADDRINUSE` కనిపించినప్పుడు ఆ ఎంట్రీని చూస్తుంది: ఇంకా రీపార్స్ పాయింట్‌గా ఉన్న మరియు ప్రోబ్ కనెక్షన్ `WSAECONNREFUSED` ని రిటర్న్ చేసే సాక్సెట్ ఫైల్‌లు మాత్రమే తొలగించబడి రీ‌ట్రైయ్ అవుతాయి; యాక్టివ్ లిస్టనర్లు, రూపర్త ఫైల్లు, డైరెక్టరీలు మరియు సింబలిక్ లింక్లు అనివారితప్పని ఉంటాయి.

### ఫైల్ ఆపరేషన్లు మరియు జీరో-కాపీ సెండ్

`fs` ఫీచర్ ఆన్ చేయాలి.

- `WinFile` `AsRawHandle` మరియు `Debug` ని ఇంప్లీమెంట్ చేస్తుంది. హాండిల్ `Rc<OwnedHandle>` లో నిల్వ చేయబడుతుంది, ప్రతి అన్-ఫ్లైట్ ఆపరేషన్ తన స్వంత క్లోన్‌ను హోల్డ్ చేస్తుంది, ఫ్యూచర్ క్యాన్సిల్ చేసి వ్యు వేస్తే ఇంకా అడుచిన హోల్డర్ క్లోజ్ చేస్తుంది.
- `WinDriver` `FsDriver` ని ఇంప్లీమెంట్ చేస్తుంది: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, అలాగే `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` మరియు `file_write_at` అందుబాటులో ఉంటే `IoRing` కి సబ్మిట్ చేయబడతాయి, అప్‌పెండ్ రాइट మరియు మద్దతు లేని ఫైల్ హాండిల్లు Overlapped కి వెళ్తాయి; `file_sync` రింగ్ ఫ్లాష్‌ను ప్రధానతగా వాడుతుంది, ఫెయిల్ అయితే `FsOffload` కి అదనం చేస్తుంది; `file_set_len` మరియు `file_alloc` `SetFileInformationByHandle` యొక్క `FileEndOfFileInfo` మరియు `FileAllocationInfo` తో పూర్తి చేయబడతాయి, రెండోది రిజర్వ్‌ను మాత్రమే పెంచుతుంది చిన్న చేయదు; `file_advise` డేటాను మార్చదు, నేరుగా సక్సెస్‌ను రిటర్న్ చేస్తుంది.
- `overlapped_read_at` మరియు `overlapped_write_at` కంప్లీషన్ పోర్ట్ పాత్‌ను ఫోర్స్ చేస్తాయి, రీఫాల్ బ్రాంచ్‌ను ఇయర్-సపోర్టింగ్ కర్నెల్ పైన వెరిఫై చేయడానికి సౌలభ్యం అందిస్తాయి. `fs_offload_pending_cnt` మరియు `fs_offload_orphan_cnt` పూర్తి కాని మరియు క్యాన్సిల్ చేయబడిన కానీ హార్వెస్ట్ కాలని టాస్క్లను నాబ్జర్వ్ చేస్తాయి.
- `FsOffload` మొదటి బ్లాకింగ్ ఫైల్ కాలింగ్‌లో ప్రారంభించబడుతుంది, సింగ్ల్-థ్రెడ్‌గా ఓపెన్, సింక్, లెంగ్త్-సెట్, ప్రీ-అలొకేషన్, మెటాడేటా మరియు డైరెక్టరీ ఆపరేషన్లను ఎగ్జియూట్ చేస్తుంది; టాస్క్లు ఛానెల్ ద్వారా పంపబడతాయి, కంప్లీషన్ రిజల్ట్ మరియు ఒక వేకింగ్ లూప్‌కు రిటర్న్ అవుతాయి, లూప్ ఎగ్జిట్ సమయంలో ముందుగా ఛానెల్ క్లోజ్ చేసి తరువాత థ్రెడ్ ఎగ్జిట్ వేచి ఉంటుంది.
- `ioring_info` `Option<IoRingSummary>` ని రిటర్న్ చేస్తుంది, అందులో `version`, `sq_size`, `cq_size` మరియు `can_read`, `can_write`, `can_flush`, `can_cancel` కరెంట్ రింగ్‌ను వివరిస్తాయి; `ioring_sentinel_cnt` మరియు `ioring_cqe_cnt` వేక్ రికార్డులు మరియు కంప్లీషన్ ఐటెమ్లను లెక్కిస్తాయి. రింగ్ అందుబాటులో లేకపోతే అన్ని ఆపరేషన్లు Overlapped రీఫాల్‌లో ఉంటాయి.

### కన్సోల్ సిగ్నల్

`signal` ఫీచర్ ఆన్ చేయాలి.

- `WinSignal` కన్సోల్ ఈవెంట్ సబ్‌స్క్రిప్షన్ హాండిల్, `WinDriver` `SignalDriver` ని ఇంప్లీమెంట్ చేస్తుంది: `signal_supported` `SignalSet::SHUTDOWN` ని రిటర్న్ చేస్తుంది, ఇంటర్ప్ట్, ఎగ్జిట్, క్లోజ్, లాగ్‌అఫ్, టర్మినేట్ కవర్ చేస్తుంది (`CTRL_CLOSE_EVENT` `SignalKind::Close` కి మ్యాప్ చేయబడుతుంది, `SignalKind::Hangup` Unix మాత్రమే అందిస్తుంది, ఇక్కడ అసపోర్ట్‌డ్ అని రిటర్న్ చేస్తుంది); `signal_open` రిక్వెస్టెడ్ సెట్‌ను వాలిడేట్ చేస్తుంది, `signal_next` తరువాత డెలివరీ వేచి ఉంటుంది. హాండిల్ ఓనిక్ల్ రిఫరెన్స్ మాత్రమే యజమాని లూప్‌ను హోల్డ్ చేస్తుంది, లూప్ డిస్ట్రాయ్ తర్వాత పిలిస్తే ఎర్రర్ రిటర్న్ అవుతుంది; ఇతర లూప్ డ్రైవర్ ద్వారా ఆ హాండిల్ వాడకం రిజెక్ట్ అవుతుంది, `signal_close` ఇడెంపాటెంట్‌గా సబ్‌స్క్రిప్షన్‌ను రిలీజ్ చేస్తుంది. కొత్త హాండిల్ ఓపెన్ ముందు పురాతన డెలివరీలను హార్వెస్ట్ చేస్తుంది, ఈవెంట్లు అది పై రీప్లే కాలవు.

### నాన్-Windows క్రాస్-బిల్డ్

నాన్-Windows టార్గెట్లలో డ్రైవర్, నెట్‌వర్క్, ఫైల్, సిగ్నల్ మోడ్యూల్లు కాంపైల్ కాలవు, `WinError` మరియు `From<WinError> for io::Error` మాత్రమే ఎక్స్పోర్ట్ అవుతాయి, `platform` మోడ్యూల్ కూడా ఉండదు. ఉపయోగించే వర్క్‌స్‌పేస్ Linux, macOS వంటి వాతావరణాల్లో క్రాస్-ప్లాట్‌ఫామ్ కాంపైలషన్ మరియు చెకులను పూర్తి చేయగలదు.
