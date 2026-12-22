[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio இயக்க நேரத்தின் Windows பின்னணி, MSVC கருவித்தொடருக்காக உருவாக்கப்பட்டது; நிறைவு போர்ட்களையும் Windows 11 `IoRing`-ஐயும் நேரடியாக அடிப்படையாகக் கொண்டது. ஒற்றைக் கோரில் இயங்கும் சுழலுக்குச் செயலிக் குழு இடவியல், நூல்களுக்கிடையிலான விழிப்பூட்டல், TCP, UDP, Unix டொமைன் சாக்கெட்டுகள் மற்றும் கோப்பு அடிப்படைச் செயல்களை வழங்குகிறது.

Windows-இன் நிறைவு போர்ட்கள் நிகழ்வு வகைகளை வேறுபடுத்துவதில்லை; ஒரே காத்திருப்பில் பல நிறைவுப் பதிவுகளைச் சேகரிக்கலாம். `hio_win` ஒவ்வொரு சுழலுக்கும் இணைத்திறன் 1 கொண்ட தனியார் போர்ட்டை உருவாக்கி, சமர்ப்பித்தல், சேகரித்தல், விழிப்பூட்டல் ஆகியவற்றை ஒரே நூலில் ஒருங்கிணைக்கிறது. லாஜிக்கல் செயலிகள் 64-ஐ விட அதிகமாக இருந்தால், affinity செயலிக் குழுக்களின் அடிப்படையில் குறியிடப்படுகிறது. Windows 11-இல் கோப்பு அடுக்கு, `IoRing` நிறைவு நிகழ்வுகளை `NtAssociateWaitCompletionPacket` வழியாக அதே போர்ட்டுடன் இணைக்கிறது; பழைய கர்னல்களும் ஆதரிக்கப்படாத செயல்பாடுகளும் Overlapped-க்குத் திரும்புகின்றன.

## முக்கிய அம்சங்கள்

- பல செயலிக் குழுக்கள்: `WinTopo`, `GetLogicalProcessorInformationEx` மூலம் செயலிக் கோர்கள், NUMA முனைகள் மற்றும் குழு affinity தகவல்களைப் படித்து, `GetProcessGroupAffinity` மூலம் செயல்முறைக்குக் கிடைக்காத செயலிகளை வடிகட்டுகிறது. CPU அடையாளங்கள் `குழு எண் << 6 | குழுவுக்குள் உள்ள பிட்` எனக் குறியிடப்படுகின்றன; நிலைநிருத்தும்போது `SetThreadGroupAffinity` அழைக்கப்படுகிறது.
- ஒதுக்கீடின்றி நிறைவு ஸ்லாட்டுகள்: ஒவ்வொரு செயலில் உள்ள செயல்பாடும் cache வரிசைக்கு சீரமைக்கப்பட்ட 64-பைட் ஸ்லாட்டைப் பயன்படுத்துகிறது. முதல் 32 பைட்டுகள் 64-பிட் `OVERLAPPED`-ஐச் சரியாக உள்ளடக்குகின்றன; கர்னல் திருப்பியனுப்பும் முகவரியே ஸ்லாட் முகவரியாகும். 4KB பக்க அடிப்படை முகவரித் தேக்ககம், முகவரியை மீண்டும் ஸ்லாட்டாகத் தீர்க்கிறது; வெளியிலிருந்து வந்த அல்லது காலாவதியான முகவரிகள் dereference செய்யப்படாமல் நேரடியாக நிராகரிக்கப்படுகின்றன. ஒரு `GetQueuedCompletionStatusEx` அழைப்பு அதிகபட்சமாக 256 பதிவுகளைச் சேகரிக்கும்.
- அமைப்பு அழைப்பின்றி விழிப்பூட்டல்: `WinWake`, இயக்கம், அறிவிக்கப்பட்டது, செயலற்ற நிலை என்ற மூன்று நிலைகளைக் கொண்ட பகிரப்பட்ட கொடியைப் பயன்படுத்தி அனுப்புநரையும் இலக்குச் சுழலையும் ஒருங்கிணைக்கிறது. இலக்குச் சுழல் இயங்கிக் கொண்டிருந்தால் அல்லது ஏற்கனவே நிலுவையில் அறிவிப்பு இருந்தால், atomic கொடி மட்டுமே மாற்றப்படுகிறது. இலக்கு செயலற்ற நிலைக்குச் சென்றிருந்தால் மட்டுமே `PostQueuedCompletionStatus` மூலம் விழிப்பூட்டல் பதிவு அனுப்பப்படுகிறது.
- விரிவாக்கச் சுட்டிகளின் தேவைப்படும்போது தீர்ப்பு: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` ஆகியவை ஒவ்வொரு முகவரிக் குடும்பத்துக்கும் ஒவ்வொரு சுழலிலும் ஒரு முறை மட்டுமே கேட்கப்பட்டு, முடிவுகள் தேக்ககப்படுத்தப்படுகின்றன; தோல்விகளும் தேக்ககப்படுத்தப்படுகின்றன. துவக்கத்தின் போது `XP1_IFS_HANDLES` மூலம் ஒவ்வொரு முகவரிக் குடும்பமும் சோதிக்கப்படுகிறது. ஆதரவு இருந்தால் `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` மற்றும் `FILE_SKIP_SET_EVENT_ON_HANDLE` அமைக்கப்படுவதால், ஒத்திசைவான நிறைவுகள் இனி பதிவுகளை அனுப்பா.
- நிர்வகிக்கப்பட்ட பெறுதல்: `tcp_recv_managed` முதலில் பூஜ்ஜிய-பைட் `WSARecv` மூலம் வாசிக்கத் தயாராகும் வரை காத்திருக்கிறது; இதனால் இடையகம் ஆக்கிரமிக்கப்படுவதில்லை. பின்னர் `FIONREAD` மூலம் வாசிக்கக்கூடிய பைட் எண்ணிக்கையைப் பெற்று, அந்தக் குறிப்புக்கு மிக நெருக்கமான அளவு வகுப்பிலிருந்து இடையகத்தை இரவல் எடுத்து, தரவை ஒரே முறையில் வாசிக்கிறது.
- UDP பிரித்தலும் இணைத்தலும்: `UDP_SEND_MSG_SIZE`, அனுப்பும் பக்கத்தில் பிரித்தலை (USO) வழங்குகிறது. ஒரு அழைப்பில் அதிகபட்சமாக 512 பிரிவுகள் அனுப்பலாம்; IPv4 payload வரம்பு 65507 பைட்டுகள், IPv6-க்கு 65487 பைட்டுகள். `UDP_RECV_MAX_COALESCED_SIZE` பெறும் பக்கத்தில் இணைத்தலை (URO) இயக்குகிறது. `UDP_COALESCED_INFO` மற்றும் traffic class ஆகியவை `WSAMSG` கட்டுப்பாட்டு இடையகத்திலிருந்து எல்லைச் சரிபார்ப்புடன் decode செய்யப்படுகின்றன. சாக்கெட் தத்தெடுக்கப்படும்போது `SIO_UDP_CONNRESET` மூலம் ICMP போர்ட் அடையமுடியாத பிழை அறிக்கையிடல் முடக்கப்படுகிறது.
- Unix டொமைன் சாக்கெட்டுகள்: Windows 10 முதல் கிடைக்கும் `AF_UNIX` ஸ்ட்ரீம் சாக்கெட்டுகளில், பாதைகள் UTF-8 ஆகக் குறியிடப்பட்டு NUL உடன் முடிக்கப்படுகின்றன. வெற்றுப் பாதைகள், abstract பெயர்கள், உள்ளே உள்ள NUL மற்றும் அதிகப்படியான நீளமுடைய பாதைகள் நிராகரிக்கப்படுகின்றன. கிளையன்ட் இணைப்பதற்கு முன் மூன்று-பைட் வெற்று முகவரியை bind செய்கிறது. `WSAEADDRINUSE` ஏற்பட்டால், இன்னும் reparse point ஆகவே இருந்து, சோதனை இணைப்பு `WSAECONNREFUSED` திருப்பும் காலாவதியான சாக்கெட் கோப்புகள் மட்டுமே நீக்கப்படுகின்றன.
- கோப்பு மற்றும் அடைவு அடிப்படைச் செயல்கள்: Windows 11-இன் `IoRing`, நிலைநிருத்தப்பட்ட வாசிப்பு, எழுதுதல் மற்றும் flush செயல்பாடுகளைக் கையாளுகிறது. இறுதியில் சேர்க்கும் எழுதுதல், மெட்டாடேட்டா செயல்பாடுகள் மற்றும் பழைய கர்னல்கள் Overlapped பாதையைப் பயன்படுத்துகின்றன. தாமதமாகத் திறக்கப்படும் பாதைகள், நீளத்தை மாற்றுதல், அடைவுகளை வரிசைப்படுத்துதல் போன்ற தடைப்படும் அழைப்புகள், முதல் பயன்பாட்டின் போது துவங்கப்படும் ஒற்றைநூல் `FsOffload`-க்கு அனுப்பப்படுகின்றன. `TransmitFile`, கோப்பின் ஒரு வரம்பைச் சாக்கெட்டுக்கு அனுப்புகிறது; ஒரு அழைப்பின் அதிகபட்ச வரம்பு 0x7FFF_FFFE பைட்டுகள்.

## அம்சக் கட்டுப்பாடு

| அம்சப் பெயர் | கூட இயக்கப்படுவது | புதிய திறன்கள் |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| இயல்புநிலை வெற்று அம்சம் | இல்லை | `WinPlatform`、`WinDriver`、`WinWake`、`WinTopo`、`WinClock`、`mono_now_ns`、`AuxDrain`、`WinError` |
| `net` | இல்லை | `UnboundSock`、`WinSock`、`WinBufPool`、`WinManagedBuf`、`NetDriver` செயலாக்கம் |
| `tcp` | `net` | `TcpDriver` செயலாக்கம், `AcceptEx`/`ConnectEx` மூலம் இணைப்பு உருவாக்கம், வெக்டர் அனுப்புதல்/பெறுதல், நிர்வகிக்கப்பட்ட பாக்கெட் பெறுதல் |
| `udp` | `net` | `UdpDriver` செயலாக்கம், 64 பாக்கெட்டுகள் வரை தொகுப்பாக அனுப்புதல்/பெறுதல், USO/URO, ECN |
| `uds` | `net` | `UdsDriver` செயலாக்கம், `AF_UNIX` பாதைக் குறியீடு மற்றும் காலாவதியான பாதைகளை மீட்டெடுத்தல் |
| `fs` | இல்லை | `WinFile`、`IoRingSummary`、`FsDriver` செயலாக்கம், `IoRing` கண்டறிதல் மற்றும் `FsOffload` |
| `signal` | இல்லை | `WinSignal`、`SignalDriver` செயலாக்கம்、`simulate_ctrl_event` |

`fs` மற்றும் `tcp` இரண்டும் ஒன்றாக இயக்கப்பட்டால், `WinDriver` கூடுதலாக `SendFileDriver`-ஐச் செயல்படுத்தி, `send_file_handle` மற்றும் `send_file_raw`-ஐ வழங்குகிறது. `TransmitFile` மூலம் கோப்பிலிருந்து சாக்கெட்டுக்கு தரவு பரிமாற்றப்படுகிறது.

## கோப்பு அமைப்பு

- `src/lib.rs`: தொகுதி அமைப்பு, அம்சக் கட்டுப்பாடு மற்றும் crate வேரின் பொது ஏற்றுமதிகள்.
- `src/error.rs`: `WinError` மற்றும் `io::Error`-க்கான மாற்றம்.
- `src/iocp.rs`: `WinPlatform`、`WinDriver`、`AuxDrain`, ஸ்லாட் அட்டவணை, பக்க முகவரித் தேக்ககம் மற்றும் நிறைவு போர்ட் சேகரிப்பு.
- `src/topo.rs`: `WinTopo`, செயலிக் குழு மற்றும் NUMA கண்டறிதல், `WinClock`、`mono_now_ns`.
- `src/wake.rs`: மூன்று-நிலை விழிப்புக் கொடி மற்றும் `PostQueuedCompletionStatus` விழிப்பூட்டல் ஆகியவற்றால் `WinWake` செயல்படுத்தப்படுகிறது.
- `src/ioring.rs`: `IoRing` டைனமிக் ஏற்றம், `IoRingBridge`、`IoRingSummary` மற்றும் காத்திருப்பு நிறைவு பாக்கெட் இணைப்பு.
- `src/net.rs`: `UnboundSock`、`WinSock`、`WinBufPool`、`WinManagedBuf`, Winsock விரிவாக்கத் தேக்ககம் மற்றும் முகவரிக் குறியீடு.
- `src/tcp.rs`: `TcpDriver` செயலாக்கம், `AcceptEx`/`ConnectEx`, வெக்டர் அனுப்புதல்/பெறுதல், நிர்வகிக்கப்பட்ட பாக்கெட் பெறுதல் மற்றும் `TransmitFile`.
- `src/udp.rs`: `UdpDriver` செயலாக்கம், தொகுப்பாக அனுப்புதல்/பெறுதல், USO/URO கட்டுப்பாட்டுச் செய்திகள் மற்றும் பாக்கெட் தோறும் மீண்டும் செய்யும் மாற்றுப்பாதை.
- `src/uds.rs`: `UdsDriver` செயலாக்கம், உள்ளக முகவரிக் குறியீடு மற்றும் காலாவதியான பாதைகளை மீட்டெடுத்தல்.
- `src/fs.rs`: `WinFile`、`FsDriver`、`SendFileDriver`、`FsOffload` மற்றும் Overlapped கோப்பு அடிப்படைச் செயல்கள்.
- `src/signal.rs`: கன்சோல் நிகழ்வு சந்தா மற்றும் `WinSignal`.
- `examples/wake_cancel.rs`: நூல்களுக்கிடையிலான விழிப்பூட்டல், துணை வெற்றிடுதல், தற்காலிகமாகச் சேமிக்கப்பட்ட சமர்ப்பிப்புகள் மற்றும் செயலற்ற நிலை மீட்டெடுப்பு ஆகியவற்றின் விளக்கம்.

## பயன்பாடும் இடைமுகங்களும்

கீழுள்ள முழுமையாக இயக்கக்கூடிய எடுத்துக்காட்டு `examples/wake_cancel.rs`-க்கு ஒத்தது:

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

### அடிப்படை இயக்கி மற்றும் நூல்களுக்கிடையிலான விழிப்பூட்டல்

- `WinPlatform`, `Platform`-ஐச் செயல்படுத்துகிறது. `probe_topo`, `WinTopo`-வைத் திருப்புகிறது. `new_driver`, தற்போதைய நூலுடன் பிணைக்கப்பட்ட `Rc<WinDriver>`-ஐயும் நூல்களுக்கிடையில் அனுப்பக்கூடிய `WinWake`-ஐயும் உருவாக்குகிறது; இதற்குச் சமானமாக `WinDriver::new`-ஐயும் பயன்படுத்தலாம்.
- `WinDriver`, `IoDriver`-ஐச் செயல்படுத்துகிறது: `flush_submit` முதலில் துணை மூலங்களையும் சமிக்ஞை டெலிவரிகளையும் வெற்றிடுகிறது; `fs` இயக்கப்பட்டிருந்தால் வளைய வரிசையையும் வெளியேற்றுகிறது. `submit_wait(None)`, நிறைவு, விழிப்பூட்டல் அல்லது சமிக்ஞை வரும் வரை காத்திருக்கிறது. `Some(d)` காத்திருப்பு நேரத்தை வரையறுக்கிறது; பூஜ்ஜிய நேரம் ஒரு தடையற்ற சேகரிப்பை மட்டும் செய்கிறது. `reclaim_idle`, செயலற்ற ஸ்லாட் பக்கங்கள், உரிமையற்ற payload-கள் மற்றும் காலாவதியான பலவீன ஹூக்குகளை மீட்டெடுக்கிறது. மேலும் `has_dirty_reclaim`、`raw_poll_handle`、`local_wake` ஆகியவை வழங்கப்படுகின்றன.
- `WinDriver` தானாகவே `cfg`、`iocp_raw`、`register_reclaim`、`wake_event_cnt`、`live_slot_cnt`、`live_page_cnt`、`orphan_cnt`、`register_aux_drain`、`nop`、`nop_with_buf` ஆகியவற்றை வழங்குகிறது; `net` இயக்கப்பட்ட பிறகு `wsa_ext_query_cnt`-ஐயும் வழங்குகிறது.
- `AuxDrain::drain`, இந்தச் சுற்றில் செயலாக்கப்பட்ட உள்ளீடுகளின் எண்ணிக்கையைத் திருப்புகிறது. `submit_wait`, கர்னலுக்குள் நுழைவதற்கு முன்பும் திரும்பிய பிறகும் பதிவுசெய்யப்பட்ட மூலங்களை ஒரு முறை வெற்றிடுகிறது. எனவே, கோர் நூல் சேர்க்கும் உள்ளீடுகள் டைமருக்காகக் காத்திருக்க வேண்டியதில்லை; பிற நூல்கள் சேர்க்கும் உள்ளீடுகள் விழிப்பூட்டலுடன் வந்தடைகின்றன.
- `WinWake`, `RemoteWake`-ஐச் செயல்படுத்துகிறது; `wake`-ஐ எந்த நூலிலிருந்தும் அழைக்கலாம். ஹேண்டில் மூடப்பட்ட பிறகு அழைப்புகள் no-op ஆக மாறுகின்றன. இலக்குச் சுழல் இயங்கினால் அல்லது ஏற்கனவே நிலுவையில் அறிவிப்பு இருந்தால் பகிரப்பட்ட கொடி மட்டுமே மாற்றப்படுகிறது; இலக்கு செயலற்ற நிலையில் இருந்தால் மட்டுமே விழிப்பூட்டல் பதிவு அனுப்பப்படுகிறது. `post_cnt`, உண்மையில் கர்னலுக்குள் செல்லும் அனுப்புதல்களின் எண்ணிக்கையைக் கணக்கிடுகிறது.

### இடவியல் கண்டறிதலும் கடிகாரமும்

- `WinTopo`, `Topology`-ஐச் செயல்படுத்தி, செயலிக் கோர்கள், NUMA முனைகள் மற்றும் செயலிக் குழுக்களைப் படித்து, செயல்முறைக்குக் கிடைக்கும் குழுக்களின் அடிப்படையில் வடிகட்டுகிறது. `allowed_cpu_li`-ஐ முனை, இயற்பியல் கோர், எண் ஆகியவற்றின் வரிசையில் வரிசைப்படுத்துகிறது. `pin_current`, குழு affinity மூலம் தற்போதைய நூலைப் பிணைக்கிறது; `pin_verify`, குழு எண்ணையும் mask-ஐயும் மீண்டும் படித்துச் சரிபார்க்கிறது.
- `WinClock`, `Clock`-ஐச் செயல்படுத்துகிறது. `now_ns` மற்றும் `mono_now_ns` இரண்டும் performance counter-ஐப் படிக்கின்றன. அதிர்வெண் முதல் வினவலின் போது மட்டுமே படித்துத் தேக்ககப்படுத்தப்படுகிறது; overflow-ஐத் தவிர்க்க மாற்றக் கணக்கீட்டில் 128-பிட் இடைநிலை மதிப்புகள் பயன்படுத்தப்படுகின்றன.
- `platform` தொகுதி Windows உருவாக்கங்களில் மட்டுமே இருக்கும்; `IS_NATIVE` எப்போதும் true ஆகும்.

### பொதுவான சாக்கெட்டுகளும் இடையகங்களும்

`net` அம்சத்தை இயக்க வேண்டும்.

- `UnboundSock`, இன்னும் எந்தச் சுழலுக்கும் சொந்தமாகாத விவரிப்பானை மூடுகிறது. `AsRawSocket` மற்றும் `AsSocket`-ஐச் செயல்படுத்துகிறது. `domain`、`sock_type` மூலம் நெறிமுறைக் குடும்பத்தையும் வகையையும் பார்க்கலாம்; மதிப்பாக நூல்களுக்கிடையிலும் நகர்த்தலாம்.
- `WinSock`, ஒரு சுழல் தத்தெடுத்த சாக்கெட்டாகும். `raw_socket`、`raw_handle`、`domain`、`sock_type`、`skip_iocp_on_success`、`is_bound` ஆகியவற்றை வழங்கி, `AsRawSocket`-ஐச் செயல்படுத்துகிறது; `tcp` இயக்கப்பட்ட பிறகு `AsKtlsFd`-ஐயும் செயல்படுத்துகிறது. அழிக்கப்படும்போது, அந்த ஹேண்டிலின் செயலில் உள்ள அனைத்துச் செயல்பாடுகளும் முதலில் ரத்துசெய்யப்பட்டு, பின்னர் விவரிப்பான் மூடப்படுகிறது.
- `WinBufPool`, `buf_cap`、`buf_len`、`live_block_cnt`、`total_arena_cnt`、`mapped_byte_cnt` ஆகியவற்றை வழங்குகிறது. `WinManagedBuf`, `len`、`cap`、`is_empty`、`class`、`as_slice` ஆகியவற்றை வழங்கி, `Deref<[u8]>` மற்றும் `AsRef<[u8]>`-ஐச் செயல்படுத்துகிறது.
- `WinDriver`, `NetDriver`-ஐச் செயல்படுத்தி, `sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close` ஆகியவற்றை வழங்குகிறது. அனைத்துச் சாக்கெட்டுகளும் Overlapped முறையிலும் பாரம்பரியம் பெறாத வகையிலும் திறக்கப்பட்டு, தடையற்ற நிலைக்கு அமைக்கப்படுகின்றன. தத்தெடுக்கும்போது அவை இந்தச் சுழலின் போர்ட்டுடன் பிணைக்கப்பட்டு, `SockCfg`-இன் படி முகவரி மீண்டும் பயன்படுத்தல், `TCP_NODELAY`, அனுப்பும்/பெறும் இடையகங்கள் மற்றும் `IPV6_V6ONLY` பயன்படுத்தப்படுகின்றன.

### TCP போக்குவரத்து

- `tcp` அம்சத்தை இயக்கினால், `WinDriver`, `TcpDriver`-ஐச் செயல்படுத்துகிறது: `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` மற்றும் `tcp_shutdown`.
- `tcp_accept_unbound`, `AcceptEx` மூலம் ஏற்றுக்கொள்கிறது. புதிய விவரிப்பான் போர்ட்டுக்கு வெளியே திறக்கப்படுவதால், தத்தெடுப்பதற்கு முன் அதை வேறு கோருக்கு நகர்த்தலாம். `tcp_connect` மற்றும் `tcp_connect_with`, `ConnectEx` மூலம் இணைப்பை உருவாக்குகின்றன; இவற்றில் பிந்தையது முதல் பாக்கெட்டை handshake-உடன் அனுப்புகிறது.
- வெக்டர் அனுப்புதல்/பெறுதல் 16 இன்லைன் `WSABUF` வரை செய்யப்படுகிறது; அதற்கு மேல் heap-க்கு நகர்த்தப்படுகிறது. `tcp_send_zc`, `tcp_send` போலவே செயல்படுகிறது; Overlapped அனுப்புதல் அழைப்பாளர் இடையகத்தைக் கூடுதலாக நகலெடுக்காது.
- `tcp_recv_managed`, பூஜ்ஜிய-பைட் `WSARecv` மூலம் வாசிக்கத் தயாராகும் வரை காத்திருக்கிறது. `FIONREAD`-ஐப் படித்த பிறகு, அந்தக் குறிப்புக்கு ஏற்ற மிகச் சிறிய அளவுடைய தொகுதி தொகுப்பிலிருந்து இரவல் எடுக்கப்படுகிறது. வேறு வாசிப்பாளர் தரவை எடுத்துவிட்டால், தொகுப்புத் தொகுதி திருப்பப்பட்டு மீண்டும் காத்திருக்கப்படுகிறது.
- `fs` மற்றும் `tcp` இரண்டும் ஒன்றாக இயக்கப்பட்டால், `WinDriver::send_file_handle` மற்றும் `SendFileDriver::send_file_raw`, `TransmitFile` மூலம் தரவைத் தொகுதிகளாக நகர்த்துகின்றன. ஒரு தொகுதியின் அதிகபட்ச அளவு 0x7FFF_FFFE பைட்டுகள்; கோப்பு முன்கூட்டியே முடிந்தால், ஏற்கனவே அனுப்பப்பட்ட பைட்டுகளின் எண்ணிக்கை திருப்பப்படுகிறது.

### UDP தொகுப்புச் செயலாக்கமும் பிரித்தலும்

`udp` அம்சத்தை இயக்க வேண்டும்.

- `WinDriver`, `UdpDriver`-ஐச் செயல்படுத்துகிறது. இதில் ஒத்திசைவான கட்டமைப்பு (`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`), அசிங்க்ரனஸ் ஒற்றைப் பாக்கெட் மற்றும் தொகுப்பு அனுப்புதல்/பெறுதல் (`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`) மற்றும் தடையற்ற விரைவுப் பாதைகள் (`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`) அடங்கும்.
- ஒரு தொகுப்பின் அதிகபட்சம் 64 டேட்டாகிராம்கள்; பிரித்து அனுப்பும்போது அதிகபட்சமாக 512 பிரிவுகள் இருக்கலாம். `gso_max_seg`, `UDP_SEND_MSG_SIZE`-ஐப் படித்து வழங்குநர் USO-ஐ ஆதரிக்கிறாரா எனத் தீர்மானிக்கிறது. ஆதரவு இருந்தால் முழு payload நிதியையும், இல்லையென்றால் 1-ஐயும் திருப்புகிறது. பிரித்தல் ஆதரிக்கப்படாவிட்டால் அல்லது வரம்பு மீறினால் ஏற்படும் பிழைகள் தானாகவே பாக்கெட் தோறும் அனுப்புதலுக்கு மாற்றப்படுகின்றன.
- `set_gro`, `UDP_RECV_MAX_COALESCED_SIZE` மூலம் பெறுதல் இணைத்தலை இயக்குகிறது அல்லது முடக்குகிறது. இதை ஆதரிக்காத வழங்குநர்கள் அந்த அமைப்பைப் புறக்கணிக்கின்றனர். பெறப்பட்ட செய்தியின் கட்டுப்பாட்டு இடையகத்தில் உள்ள ஒவ்வொரு உள்ளீடும் நீளம் மற்றும் offset அடிப்படையில் சரிபார்க்கப்படுகிறது; தரவு துண்டிக்கப்பட்டிருந்தால் அல்லது சிதைந்திருந்தால் decoding நிறுத்தப்படுகிறது.
- `set_tos_ecn`, IPv4-க்கு `IP_TOS`-ஐயும் IPv6-க்கு `IPV6_TCLASS`-ஐயும் எழுதுகிறது. பெறும் முனை, `IP_RECVTOS` அல்லது `IPV6_RECVTCLASS` மூலம் இணைக்கப்பட்ட traffic class-இன் கடைசி இரண்டு பிட்களை ECN code point ஆக எடுக்கிறது.
- டேட்டாகிராம் சாக்கெட்டுகள் தத்தெடுக்கப்படும்போது `SIO_UDP_CONNRESET = FALSE` அமைக்கப்படுவதால், ICMP போர்ட் அடையமுடியாத நிலை பின்னாளைய பெறுதல்களில் `WSAECONNRESET` ஆகத் தோன்றுவது தடுக்கப்படுகிறது. அத்துடன் `IP_RECVTOS` இயக்கப்படுகிறது; IPv6-க்கு கூடுதலாக `IPV6_RECVTCLASS` மற்றும் `IP_RECVTOS` இயக்கப்படுகின்றன.

### Unix டொமைன் சாக்கெட்டுகள்

`uds` அம்சத்தை இயக்க வேண்டும்.

- `WinDriver`, `UdsDriver`-ஐச் செயல்படுத்தி, `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` மற்றும் `uds_shutdown` ஆகியவற்றை வழங்குகிறது.
- பாதை, UTF-8 ஆகக் குறியிடக்கூடிய கோப்பமைப்புப் பாதையாக இருக்க வேண்டும். வெற்றுப் பாதைகள், முதல் பைட் NUL ஆகக் கொண்ட abstract பெயர்கள், உள்ளே உள்ள NUL மற்றும் இறுதி NUL உட்பட `sun_path`-இல் பொருந்தாத நீளங்கள் அனைத்தும் நிராகரிக்கப்படுகின்றன.
- Windows, `ConnectEx`-இன் இலக்குச் சாக்கெட்டுக்கு ஏற்கனவே உள்ளக முகவரி இருக்க வேண்டும் எனக் கோருகிறது. எனவே, கிளையன்ட் முதலில் மூன்று-பைட் வெற்று முகவரியை bind செய்கிறது. `AcceptEx`, ஒவ்வொரு accept செயல்பாட்டுக்கும் இரு பக்கங்களுக்கும் முழு முகவரிச் சேமிப்பையும் ஆவணத்தில் குறிப்பிடப்பட்ட கூடுதல் இடத்தையும் ஒதுக்குகிறது.
- `uds_bind`, `WSAEADDRINUSE`-ஐ எதிர்கொண்டால் அந்த உள்ளீட்டைச் சரிபார்க்கிறது. இன்னும் reparse point ஆகவே இருந்து, சோதனை இணைப்பு `WSAECONNREFUSED` திருப்பும் சாக்கெட் கோப்புகள் மட்டுமே நீக்கப்பட்டு மீண்டும் முயற்சிக்கப்படுகிறது. செயலில் உள்ள listener-கள், சாதாரண கோப்புகள், அடைவுகள் மற்றும் symbolic link-கள் அப்படியே விடப்படுகின்றன.

### கோப்புச் செயல்பாடுகளும் பூஜ்ஜிய-நகல் அனுப்புதலும்

`fs` அம்சத்தை இயக்க வேண்டும்.

- `WinFile`, `AsRawHandle` மற்றும் `Debug`-ஐச் செயல்படுத்துகிறது. ஹேண்டில் `Rc<OwnedHandle>` ஆகச் சேமிக்கப்படுகிறது; செயலில் உள்ள ஒவ்வொரு செயல்பாடும் தனது சொந்த clone-ஐ வைத்திருக்கிறது. future ரத்துசெய்யப்பட்டு மதிப்பு கைவிடப்பட்ட பிறகும், கடைசி உரிமையாளரே ஹேண்டிலை மூடுகிறார்.
- `WinDriver`, `FsDriver`-ஐச் செயல்படுத்துகிறது: `direct_supported`、`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close` மற்றும் `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`.
- `file_read_at` மற்றும் `file_write_at`, கிடைக்கும்போது `IoRing`-க்குச் சமர்ப்பிக்கப்படுகின்றன. இறுதியில் சேர்க்கும் எழுதுதலும் ஆதரிக்கப்படாத கோப்பு ஹேண்டில்களும் Overlapped பாதைக்கு மாற்றப்படுகின்றன. `file_sync` முதலில் வளைய flush-ஐப் பயன்படுத்துகிறது; தோல்வியடைந்தால் `FsOffload`-க்கு அனுப்பப்படுகிறது. `file_set_len` மற்றும் `file_alloc`, முறையே `SetFileInformationByHandle`-இன் `FileEndOfFileInfo` மற்றும் `FileAllocationInfo` மூலம் செயல்படுத்தப்படுகின்றன. பிந்தையது ஒதுக்கீட்டைப் பெரிதாக்கும் மட்டுமே, சுருக்காது. `file_advise` தரவை மாற்றாமல் நேரடியாக வெற்றியைத் திருப்புகிறது.
- `overlapped_read_at` மற்றும் `overlapped_write_at`, கட்டாயமாக நிறைவு போர்ட் பாதையைப் பயன்படுத்துகின்றன. இதனால், வளையத்தை ஆதரிக்கும் கர்னல்களிலும் fallback கிளைகளை நிலையாகச் சரிபார்க்க முடிகிறது. `fs_offload_pending_cnt` மற்றும் `fs_offload_orphan_cnt`, முறையே முடிக்கப்படாத பணிகளையும் ரத்துசெய்யப்பட்டாலும் இன்னும் சேகரிக்கப்படாத பணிகளையும் கண்காணிக்க உதவுகின்றன.
- `FsOffload`, முதல் தடைப்படும் கோப்பு அழைப்பின் போது துவங்கப்படுகிறது. திறத்தல், ஒத்திசைத்தல், நீளம் மாற்றுதல், முன்ஒதுக்கீடு, மெட்டாடேட்டா மற்றும் அடைவுச் செயல்பாடுகளை ஒரே நூலில் செய்கிறது. பணிகள் channel வழியாக அனுப்பப்படுகின்றன; நிறைவு முடிவும் ஒரு விழிப்பூட்டலும் சுழலுக்குத் திரும்புகின்றன. சுழல் வெளியேறும்போது, முதலில் channel மூடப்பட்டு பின்னர் நூல் முடிவடையக் காத்திருக்கப்படுகிறது.
- `ioring_info`, `Option<IoRingSummary>`-ஐத் திருப்புகிறது. இதில் `version`、`sq_size`、`cq_size` மற்றும் `can_read`、`can_write`、`can_flush`、`can_cancel` ஆகியவை தற்போதைய வளையத்தை விவரிக்கின்றன. `ioring_sentinel_cnt` மற்றும் `ioring_cqe_cnt`, முறையே விழிப்பூட்டல் பதிவுகளையும் நிறைவு உள்ளீடுகளையும் கணக்கிடுகின்றன. வளையம் கிடைக்காவிட்டால், அனைத்துச் செயல்பாடுகளும் Overlapped fallback-இலேயே தொடர்கின்றன.

### கன்சோல் சமிக்ஞைகள்

`signal` அம்சத்தை இயக்க வேண்டும்.

- `WinSignal`, கன்சோல் நிகழ்வு சந்தாவுக்கான ஹேண்டில் ஆகும். `WinDriver`, `SignalDriver`-ஐச் செயல்படுத்துகிறது. `signal_supported`, `SignalSet::SHUTDOWN`-ஐத் திருப்புகிறது; இது குறுக்கீடு, வெளியேறுதல், மூடுதல், விடுபதிவு மற்றும் நிறுத்தம் ஆகியவற்றை உள்ளடக்குகிறது (`CTRL_CLOSE_EVENT`, `SignalKind::Close` ஆக mapping செய்யப்படுகிறது; `SignalKind::Hangup` Unix மட்டுமே வழங்குவதால், இங்கு ஆதரவில்லை எனத் திருப்பப்படுகிறது). `signal_open`, கோரப்பட்ட தொகுப்பைச் சரிபார்க்கிறது; `signal_next`, அடுத்த டெலிவரிக்காகக் காத்திருக்கிறது. ஹேண்டில் தனது சுழலைப் பலவீனமாக மட்டுமே குறிப்பிடுகிறது; சுழல் அழிக்கப்பட்ட பிறகு அழைப்புகள் பிழையைத் திருப்புகின்றன. வேறு சுழலின் இயக்கி மூலம் இந்த ஹேண்டிலைப் பயன்படுத்த மறுக்கப்படுகிறது. `signal_close`, சந்தாவை idempotent முறையில் விடுவிக்கிறது. புதிய ஹேண்டில் திறப்பதற்கு முன் பழைய டெலிவரிகள் சேகரிக்கப்படுவதால், நிகழ்வுகள் அதில் மீண்டும் இயக்கப்படாது.

### Windows அல்லாத குறுக்கு உருவாக்கங்கள்

Windows அல்லாத இலக்குகளில் இயக்கி, பிணையம், கோப்பு மற்றும் சமிக்ஞைத் தொகுதிகள் compile செய்யப்படாது. `WinError` மற்றும் `From<WinError> for io::Error` மட்டுமே ஏற்றுமதி செய்யப்படுகின்றன; `platform` தொகுதியும் இருக்காது. எனவே, மேல்மட்ட workspace-ஆனது Linux, macOS போன்ற சூழல்களில் குறுக்கு-தள தொகுப்பு மற்றும் சரிபார்ப்புகளை முடிக்க முடியும்.
