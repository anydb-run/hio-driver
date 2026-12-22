[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio ሪንታይም ለዊንዶውስ የኋላ-ክፍል፣ ለMSVC የመሣሪያ-ሰንጠረዥ የተዘጋጀ፣ በቀጥታ በማጠናቀቅ-ፖርት እና በዊንዶውስ 11 `IoRing` ላይ የተገነባ፣ ለአንድ-ኒውክሊየስ የተጠናከረ ዑደት የፕሮሰሰር-ግሉፕ ጥፈውጒሚ፣ ክፍት-ዜጋ ማፈናቻ፣ TCP፣ UDP፣ Unix ዴይሜን-ሶኬት እና ፋይል መሰረታዊ ክፈላፎችን ያቀርብ።

የዊንዶውስ ማጠናቀቅ-ፖርት የጉርህ ዓይነት አይለይም፣ በአንድ ጠብቃ በአንድ ጊዜ ከፍተኛ ቁጥር ያላቸው ማጠናቀቅ-መዝገቦችን መሰብሰብ ይችላል። `hio_win` ለእያንዳንዱ ዑደት የመካሄድ ደረጃ 1 ያለው ራሱ-፡ፍ ፖርት ይፈጥራል፣ ማስገባት፣ መሰብሰብ እና ማፈናቻ ወደ ተመሳሳይ ዜጋ ይሰባራሉ፤ ሎጂካል ፕሮሰሰሮች ከ64 ቢበልጡ፣ የግሇ-ክፅ በፕሮሰሰር-ግሉፕ ይተምንጫል። የፋይል ክፍል በዊንዶውስ 11 ላይ `IoRing` ማጠናቀቅ-ጉርህን በ`NtAssociateWaitCompletionPacket` አጋናው ፖርት ውስጥ ይሰብስባል፣ ከዋን ፀሜታዎችና ያልተፀደቀ ክፈላፎች ወደ Overlapped ይመለሳሉ።

## መሠረታዊ ባህሪያት

- ባለብዙ-ፕሮሰሰር-ግሉፕ፡ `WinTopo` በ`GetLogicalProcessorInformationEx` በመጠቀም ፕሮሰሰር ኒውክሊየሶችን፣ NUMA ኖዶችን እና የግሉፕ ግሇ-ክፅ ያነብባል፣ እንዲሁም በ`GetProcessGroupAffinity` ለፕሮፀስ የማይጠቀሙት ፕሮሰሰሮችን ያጣጥማል፤ CPU መብካዊነት `ግሉፕ-ቁጥር << 6 | በግሉፕ ውስጥ ቦታ` በሚል ይተምንጫል፣ ሲያስይት `SetThreadGroupAffinity` ይጠበቅ።
- ዜሮ-ብዕር/ፌት ማጠናቀቅ-ቆጣሚ፡ ማንኛውም በጊዜ ያለው ክፈላፎ 64 ባይት፣ የካሽ-ስጉል መስፈርት ያለው ቆጣሚ ይይዛል፤ የመጀመሪያው 32 ባይት በትክክል 64-ቢት `OVERLAPPED`ን ይጠብቃል፣ ፀሜታው የሚመለሰው አድራሻ የቆጣሚው አድራሻ ነው፤ 4KB ፌት-መሠረት ካሽ አድራሻውን ወደ ቆጣሚ ያመልሳል፣ ውጭኛዊ ወይም ያለፉ አድራሾች ብጁ ይዘግዳሉ፣ መተንተን አይደረግም። በአንድ `GetQueuedCompletionStatusEx` ከ256 መዝገቦች ይሰብሳሉ።
- በስርወ-ክፈላፎ ያለ ማፈናቻ፡ `WinWake` በሥራ-ባይ፣ ተጠቋል፣ ነፃ ሶስት-ጉድለት ላጋ-ባንዲራ ማሳለፊያን እና ግሙት ዑደትን ያስተካክላል፤ ግሙት ዑደት በሥራ ላይ ከገባ ወይም ያለበሽ ጥብቃ ከሆነ አቶሚክ ባንዲራን ብቻ ይቀይራል፤ ግሙቱ ነፃነት ውስጥ ሲገብ ከጊዜ በ`PostQueuedCompletionStatus` የማፈናቻ መዝገብ ይላካል።
- የተስፋፋ ፖንተር ዘግታ-ምክንያት፡ `AcceptEx`፣ `GetAcceptExSockaddrs`፣ `ConnectEx`፣ `TransmitFile`፣ `WSARecvMsg`፣ `WSASendMsg` በእያንዳንዱ አድራሻ-ስድራገት በእያንዳንዱ ዑደት ውስጥ አንድ ጊዜ ብቻ ይጠይቃሉ እና ውጤቱን ይከማቹ፣ አልተሳካም ብሎም ይከማቻል። በመጀመሪያ ጊዜ `XP1_IFS_HANDLES` በመጠቀም እያንዳንዱን አድራሻ-ስድራገት ይፈትሳል፣ ያለበሽ ሲሆን `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` እና `FILE_SKIP_SET_EVENT_ON_HANDLE` ይጠብቃል፣ ተመሳሳይ-ጊዜ ማጠናቀቅ ደግሞ መዝገብ አይላክም።
- የተተባበረ መቀበያ፡ `tcp_recv_managed` በመጀመሪያ ዜሮ-ባይት `WSARecv` በመጠቀም ማንቀባት ይጠብቃል፣ ቅጭቶት አይይዝም፤ ቀጥሎም በ`FIONREAD` ማንቀባት ባይቶችን ያነባል፣ በመጠን-መምከራ የቅርብታውን መጠን-ክፈላፎ ይበራል፣ ቀጥሎም በአንድ ጊዜ ይነባል።
- UDP ስገድ እና ማጣመር፡ `UDP_SEND_MSG_SIZE` የማላኪያ ጎን ስገድ (USO) ይሰጣል፣ በአንድ ጊዜ ከ512 ስገዶች ይደጋገማል፣ IPv4 ክፍያ ገደብ 65507 ባይት፣ IPv6 65487 ባይት ነው፤ `UDP_RECV_MAX_COALESCED_SIZE` የመቀበያ ጎን ማጣመር (URO) ይጠብቃል፣ `UDP_COALESCED_INFO` እና ግብጽነት-ደረጃ ከ`WSAMSG` ክብደት-ቅጭቶት በገደብ-ፍተሻ የተመሰረተ መተንተን ይደረጋል። ሶኬት ሲቀበል `SIO_UDP_CONNRESET` በመጠቀም ICMP ፖርት-ያልተቀረበ ስህተት ማስገባት ይዘጋል።
- Unix ዴይሜን-ሶኬት፡ ከዊንዶውስ 10 ጀምሮ `AF_UNIX` የፍሰት-ሶኬት፣ መንገድ በUTF-8 የተተምነካና በNUL የሚያብቃ፣ ባዶ መንገድ፣ ንግግራዊ ስም፣ ውስጣዊ NUL እና ከፍተኛ-መጠን መንገድ ይጠላል፤ ክሊየንት ሲገጣጠም በመጀመሪያ ሶስት-ባይት ባዶ አድራሻ ይዘጋጃል። `WSAEADDRINUSE` ሲፈጠር የሰረቀ ሶኬት-ፋይል ወይም ዛሬ የእንደገና-ማንቀሳቀስ ነጥብ የሆነውና የፍተሻ-ግጣጥ `WSAECONNREFUSED` ያመልሰው ብቻ ይሰረቃል።
- የፋይል እና ዶርኬክመንት መሰረታዊ ክፈላፎች፡ የዊንዶውስ 11 `IoRing` የቦታ-ዝርዝር ማንቀባት-መጻጸፍ እና መቅላት ይስጥልታል፣ መጨመር-መጻጸፍ፣ መሠረታዊ-መረጃ ክፈላፎች እና ከዋን ፀሜታ Overlappedን ይጠቀማሉ፤ መክፈታ-ጊዜ-መሰረታዊ መንገድ፣ ርዝመት መቀየር፣ ዶርኬክመንት-ማብራሪያ እና ሌሎች ማጸዳ-ክፈላፎች በመጀመሪያ ጊዜ ሲጠቀሙ የሚጀምሩ የአንድ-ዜጋ `FsOffload` ይስጧሉ። `TransmitFile` የፋይል ክፍልን ወደ ሶኬት ይላካል፣ በአንድ ጊዜ ገደብ 0x7FFF_FFFE ባይት ነው።

## የሰርወ ቅጣት

| የሰርወ ስም     | ተከባባይ ክፈተት | አዲስ አቅም                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| ትጠቃቢ ባዶ ሰርወ | የለው      | `WinPlatform`፣ `WinDriver`፣ `WinWake`፣ `WinTopo`፣ `WinClock`፣ `mono_now_ns`፣ `AuxDrain`፣ `WinError` |
| `net`      | የለው      | `UnboundSock`፣ `WinSock`፣ `WinBufPool`፣ `WinManagedBuf`፣ `NetDriver` ኢምፕሊሜንቴሽን                           |
| `tcp`      | `net`    | `TcpDriver` ኢምፕሊሜንቴሽን፣ `AcceptEx`/`ConnectEx` ግጣጠም-መፍጠር፣ ቪክተር ማስገባት/መቀበያ፣ የተተባበረ ማስቀበያ                                   |
| `udp`      | `net`    | `UdpDriver` ኢምፕሊሜንቴሽን፣ 64-ፓኬት ጥቅል-ማስገባት/መቀበያ፣ USO/URO፣ ECN                                                         |
| `uds`      | `net`    | `UdsDriver` ኢምፕሊሜንቴሽን፣ `AF_UNIX` መንገድ-ተምንነት እና የሰረቀ-መንገድ ተመላሽ                                                  |
| `fs`       | የለው      | `WinFile`፣ `IoRingSummary`፣ `FsDriver` ኢምፕሊሜንቴሽን፣ `IoRing` ፍተሻ እና `FsOffload`                            |
| `signal`   | የለው      | `WinSignal`፣ `SignalDriver` ኢምፕሊሜንቴሽን፣ `simulate_ctrl_event`                                             |

`fs` እና `tcp` በአንድ ጊዜ ሲከፈቱ፣ `WinDriver` ተጨማሪ `SendFileDriver`ን ያሳድጋል፣ `send_file_handle` እና `send_file_raw`ን ይሰጣል፣ በ`TransmitFile` ፋይልን ወደ ሶኬት ማስተላለፍ ይጠናቅቃል።

## የፋይል ቅርጽ

- `src/lib.rs`፡ የሞዱል አቀማመጥ፣ የሰርወ ቅጣት እና የክሬት ሥር ለህለ ያለው መግቢያ።
- `src/error.rs`፡ `WinError` እና ወደ `io::Error` መቀየሪያ።
- `src/iocp.rs`፡ `WinPlatform`፣ `WinDriver`፣ `AuxDrain`፣ የቆጣሚ ሰንጠረዥ፣ የፌት-አድራሻ ካሽ እና የማጠናቀቅ-ፖርት መሰብሰብ።
- `src/topo.rs`፡ `WinTopo`፣ የፕሮሰሰር-ግሉፕ እና NUMA ፍተሻ፣ `WinClock`፣ `mono_now_ns`።
- `src/wake.rs`፡ ሶስት-ጉድለት የምልክት ባንዲራ እና `PostQueuedCompletionStatus` ማፈናቻ፣ `WinWake`ን ያሳድጋል።
- `src/ioring.rs`፡ `IoRing` ዳይናሚክ ማጫወቻ፣ `IoRingBridge`፣ `IoRingSummary` እና የመጠባበቅ-ማጠናቀቅ-ፓኬት ማገናኛ።
- `src/net.rs`፡ `UnboundSock`፣ `WinSock`፣ `WinBufPool`፣ `WinManagedBuf`፣ Winsock ስፋፋት-ካሽ እና አድራሻ-ተምንነት።
- `src/tcp.rs`፡ `TcpDriver` ኢምፕሊሜንቴሽን፣ `AcceptEx`/`ConnectEx`፣ ቪክተር ማስገባት/መቀበያ፣ የተተባበረ ማስቀበያ እና `TransmitFile`።
- `src/udp.rs`፡ `UdpDriver` ኢምፕሊሜንቴሽን፣ ጥቅል-ማስገባት/መቀበያ፣ USO/URO ቁጥጥር-መልእክቶች እና ፓኬት-በ-ፓኬት ተመላሽ።
- `src/uds.rs`፡ `UdsDriver` ኢምፕሊሜንቴሽን፣ ባይታ-አድራሻ-ተምንነት እና የሰረቀ-መንገድ ተመላሽ።
- `src/fs.rs`፡ `WinFile`፣ `FsDriver`፣ `SendFileDriver`፣ `FsOffload` እና Overlapped የፋይል መሰረታዊ ክፈላፎች።
- `src/signal.rs`፡ ኮንሶል-ጉርህ ገበጋ እና `WinSignal`።
- `examples/wake_cancel.rs`፡ ክፍት-ዜጋ ማፈናቻ፣ ረጅም-ገብዳ ባዶ-ፈሳሽ፣ መቆጣጠሪያ ማስገባት እና ነፃ-ተመላሽ ማሳያ።

## ጥቅም እና መግቢያ

ቀጣዩ ሙላና ማስጀመሪያ-ሚዛ ምሳሌ `examples/wake_cancel.rs` ይገመባል፡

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

### መሠረታዊ መሣሪያ እና ክፍት-ዜጋ ማፈናቻ

- `WinPlatform` `Platform`ን ያሳድጋል፣ `probe_topo` `WinTopo`ን ይመልሳል፣ `new_driver` ለአሁን-ዜጋ የተዘጋጀ `Rc<WinDriver>` እና ክፍት-ዜጋ የሚላክ `WinWake`ን ይፈጥራል፤ `WinDriver::new` እኩልነት ጠቅላ ሊጠቀም ይችላል።
- `WinDriver` `IoDriver`ን ያሳድጋል፡ `flush_submit` በመጀመሪያ ረጅም-ገብዳ መንገድጉ እና ሲግናል-ማስገባትን ያባክነ፣ `fs` ሲከፈት ድፍ-ኳጅን ይፈሳል፤ `submit_wait(None)` ማጠናቀቅ፣ ማፈናቻ ወይም ሲግናል ይጠበቃል፣ `Some(d)` የመጠባበቅ ጊዜ ይገደባል፣ ዜሮ-ጊዜ አንድ-ጊዜ በማይጸፉ መሰብሰብ ያደርጋል፤ `reclaim_idle` ነፃ-ቆጣሚ ፌቶችን፣ ወንድ-ፍቅር ክፍያዎችን እና ያለፉ ደካማ-ሎር-ገገያዎችን ይመልሳል፤ ተጨማሪ ሆኖ `has_dirty_reclaim`፣ `raw_poll_handle` እና `local_wake` ይሰጣል።
- `WinDriver` `cfg`፣ `iocp_raw`፣ `register_reclaim`፣ `wake_event_cnt`፣ `live_slot_cnt`፣ `live_page_cnt`፣ `orphan_cnt`፣ `register_aux_drain`፣ `nop` እና `nop_with_buf`ን ያካትታል፤ `net` ሲከፈት `wsa_ext_query_cnt`ን ይሰጣል።
- `AuxDrain::drain` ይህን ዙሪያ የተሠሩትን ግጉያት ቁጥር ይመልሳል። `submit_wait` ወደ ፀሜታ ከገባ በኋላ እና ከመመለሱ በኋላ ለእያንዳንዱ የተመዘገበ መንገድ አንድ ጊዜ ይፈሳል፣ ስለዚህ የማዕከል-ዜጋ የገቡት ግጉያት ሰማይ-ቁጥር መጠበቅ አያስፈልጋቸውም፣ ሌሎች ዜጋዎች የገቡት ግጉያት ማፈናቻውን ተከትለው ይደርሳሉ።
- `WinWake` `RemoteWake`ን ያሳድጋል፣ `wake` በማንኛውም ዜጋ ሊጠበቅ ይችላል። ሰንሰላታ ከተጠቆየ በኋላ ማስተዋወቂ ባዶ-ክፈላፎ ይሆናል፤ ግሙት ዑደት በሥራ ላይ ከገባ ወይም ያለበሽ ጥብቃ ከሆነ ላጋ-ባንዲራን ብቻ ይቀይራል፣ ግሙቱ ነፃ ሲሆን ደግሞ ማፈናቻ-መዝገብ ይላካል። `post_cnt` በእውነት ወደ ፀሜታ የገቡትን ማስገባት-ቁጥር ይቆጥራል።

### ጥፈውጒሚ ፍተሻ እና ሰዓት

- `WinTopo` `Topology`ን ያሳድጋል፣ ፕሮሰሰር ኒውክሊየሶችን፣ NUMA ኖዶችን እና ፕሮሰሰር-ግሉፖችን ያነባል፣ በፕሮፀስ-ተጠቀምት ያለ ግሉፕ ያጣጥማል፣ እና በኖድ፣ የፊዚካል ኒውክሊየስ፣ ቁጥር ሰርወ `allowed_cpu_li`ን ያስቀምጣል።`pin_current` በግሉፕ-ግሇ-ክፅ አሁን-ዜጋን ይያያዛል፣ `pin_verify` ግሉፕ-ቁጥርን እና ማስክን ያነብ በማረጋገጫ ይፈትሳል።
- `WinClock` `Clock`ን ያሳድጋል፣ `now_ns` እና `mono_now_ns` ሁለቱም የፍጥነት-ቁጥር ያነባሉ፤ ፍሬኮንሲ በመጀመሪያ-ጠያቂ ጊዜ ብቻ ይነበባል እና ይከማቻል፣ ምላሽ-ጊዜ 128-ቢት መካከለኛ ዋጋ በመጠቀም ከመጥፋት ይቋጠባል።
- `platform` ሞዱል በዊንዶውስ-ግንባታ ብቻ ይገኛል፣ `IS_NATIVE` ሁልጊዜ እውነት ነው።

### አጠቃላይ ሶኬቶች እና ቅጭቶች

ሰርወ `net` መክፈቱ አስፈላጊ ነው።

- `UnboundSock` ለማንኛውም ዑደት ወይ ያለመመደቡ ያለውን መግለጫ ይጠባል፣ `AsRawSocket` እና `AsSocket`ን ያሳድጋል፣ `domain`፣ `sock_type` በመጠቀም የፕሮቶኮል-ስድራገት እና ዓይነት ማየት ይቻላል፣ እና ክፍት-ዜጋ በዋጋ ሊተሻጋ ይችላል።
- `WinSock` በዑደት የተቀበለ ሶኬት ነው፣ `raw_socket`፣ `raw_handle`፣ `domain`፣ `sock_type`፣ `skip_iocp_on_success` እና `is_bound`ን ይሰጣል፣ `AsRawSocket`ን ያሳድጋል፤ `tcp` ሲከፈት `AsKtlsFd`ንም ያሳድጋል።ሲፈደ (ዲስትራክተር) በመጀመሪያ ለዚህ ሰንሰላታ ያሉትን ሁሉም በጊዜ-ክፈላፎች ይጣፋል፣ ቀጥሎ ገደብ ይዘጋል።
- `WinBufPool` `buf_cap`፣ `buf_len`፣ `live_block_cnt`፣ `total_arena_cnt` እና `mapped_byte_cnt`ን ይሰጣል፤ `WinManagedBuf` `len`፣ `cap`፣ `is_empty`፣ `class`፣ `as_slice`ን ይሰጣል፣ እና `Deref<[u8]>` እና `AsRef<[u8]>`ን ያሳድጋል።
- `WinDriver` `NetDriver`ን ያሳድጋል፣ `sock_open`፣ `sock_adopt`፣ `sock_from_std_tcp`፣ `sock_from_std_udp`፣ `buf_pool_new` እና `sock_close`ን ይሰጣል። ሁሉም ሶኬቶች በውድፍ-ማይተዛባ ቀጣይነት ገባ በፊት ይከፈታሉ እና በማይጸፉ ይቆሳሉ፤ ሲቀበል ለዚህ ዑደት ፖርት ይገናዛል፣ እና በ`SockCfg` አድራሻ-ተጣባቂነት፣ `TCP_NODELAY`፣ ማስገባት/መቀበያ ቅጭቶች እና `IPV6_V6ONLY` ይተገበራሉ።

### TCP ግብዝት

- ሰርወ `tcp` ሲከፈት፣ `WinDriver` `TcpDriver`ን ያሳድጋል፡ `tcp_bind`፣ `tcp_listen`፣ `tcp_local_addr`፣ `tcp_peer_addr`፣ `tcp_set_nodelay`፣ `tcp_accept_unbound`፣ `tcp_connect`፣ `tcp_connect_with`፣ `tcp_recv`፣ `tcp_recv_managed`፣ `tcp_recv_vec`፣ `tcp_send`፣ `tcp_send_zc`፣ `tcp_send_vec` እና `tcp_shutdown`።
- `tcp_accept_unbound` `AcceptEx`ን በመጠቀም ይቀበላል፣ አዲስ መግለጫ ከፖርት ውጭ ይከፈታል፣ ወደ ሌላ ኒውክሊየስ ሲተሻጋ በኋላ መቀበል ይቻላል፤ `tcp_connect` እና `tcp_connect_with` `ConnectEx`ን በመጠቀም ግጣጠም ይፈጥራሉ፣ ሁለተኛው የመጀመሪያ ፓኬትን ከhandshake ጋር ይላካል።
- ቪክተር ማስገባት/መቀበያ 16 ውስጣዊ `WSABUF` ይገደባል፣ ከዚያ በላይ ገጣ ቤት ይተሻጋል፤ `tcp_send_zc` ከ `tcp_send` ጋር እኩል ነው፣ የውድፍ ማስገባት ባህሪ ልክ በካላ-ቅጭቶችን አይቀይርም።
- `tcp_recv_managed` ዜሮ-ባይት `WSARecv` በመጠቀም ማንቀባት ይጠብቃል፣ `FIONREAD`ን ከማንበቡ በኋላ በመጠን-መምከራ ስፋት-ምስጢራትን ይበራል፤ ዳታው በሌላ ማንባች ሲታረግ ስፋት-ምስጢራቱን ይመልሳል እንደገና ይጠብቃል።
- `fs` እና `tcp` በአንድ ጊዜ ሲከፈቱ፣ `WinDriver::send_file_handle` እና `SendFileDriver::send_file_raw` `TransmitFile`ን በመጠቀም በጥቅላት ይተላለፋሉ፣ ጥቅል ለአንድ ገደብ 0x7FFF_FFFE ባይት ነው፤ ፋይል ቀድሞ ሲጠናቀቅ የተላኩትን ባይቶች ቁጥር ይመልሳል።

### UDP ጥቅል-ስራ እና ስገድ

ሰርወ `udp` መክፈቱ አስፈላጊ ነው።

- `WinDriver` `UdpDriver`ን ያሳድጋል፣ ተመሳሳይ-ጊዜ ማስተካከያ (`udp_bind`፣ `udp_connect`፣ `udp_local_addr`፣ `set_gro`፣ `gso_max_seg`፣ `set_tos_ecn`)፣ ያልተመሳሰለ-ጊዜ ፓኬት-አንድ እና ጥቅል-ማስገባት/መቀበያ (`udp_recv_from`፣ `udp_send_to`፣ `udp_recv_batch`፣ `udp_send_batch`፣ `udp_send_gso`) እና በማይጸፉ ዝግ-መንገድ (`try_recv_from`፣ `try_send_to`፣ `try_recv_batch`፣ `try_send_batch`፣ `try_send_gso`) ያካትታል።
- ጥቅል ለአንድ ገደብ 64 ዳታግራሞች ናቸው፣ ስገድ-ማስገባት ከ512 ስገዶች ይደጋገማል።`gso_max_seg` `UDP_SEND_MSG_SIZE`ን በማንበብ አገልጋይ-ፕሮቫይደሩ USOን ለሚደግፍ መሆኑን ይፈትሳል፣ ያደገፈ ሲሆን ሙሉ ክፍያ-ቅሪቶን ይመልሳል፣ አልሆንም ቢል 1 ይመልሳል፤ ስገድ ያልተደገፈ ወይም ከገደብ ያለበለጠ ስህተት በራስ-ሰር ፓኬት-በ-ፓኬት ማስገባት ይመለሳል።
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE`ን በመጠቀም የመቀበያ ማጣመርን ይከፈታል፤ ባይጠቀም ሆኖ ያለ አገልጋይ-ፕሮቫይደር ማስተካከያውን ይቃወማል። የመቀበያ መልዕክት ክብደት-ቅጭቶችን በርዝመት እና በመሰረት-ግላጭነት በአንድ-አንድ ያረጋግጣል፣ ሲቆረጥ ወይም ሲበሰብስ መተንተን ይቆጠባል።
- `set_tos_ecn` ለIPv4 `IP_TOS`ን ይጻፍ፣ ለIPv6 `IPV6_TCLASS`ን ይጻፍ፤ የመቀበያ ጎን ከ`IP_RECVTOS` ወይም `IPV6_RECVTCLASS` ተጨማሪ የግብጽነት-ደረጃ ውስጥ የታችኛውን ሁለት ቢቶች እንደ ECN ኮድ-ነጥብ ይይዛል።
- የዳታግራም ሶኬት ሲቀበል `SIO_UDP_CONNRESET = FALSE` በመጠቀም ICMP ፖርት-ያልተቀረበ ስህተት በሚቀጥሉ መቀበያዎች ውስጥ `WSAECONNRESET` እንደሚታይ ይከላግጣል፤ በአንድ ጊዜም `IP_RECVTOS` ይከፈታል፣ IPv6 ተጨማሪ ሆኖ `IPV6_RECVTCLASS` እና `IP_RECVTOS` ይከፈታል።

### Unix ዴይሜን-ሶኬት

ሰርወ `uds` መክፈቱ አስፈላጊ ነው።

- `WinDriver` `UdsDriver`ን ያሳድጋል፣ `uds_bind`፣ `uds_listen`፣ `uds_accept_unbound`፣ `uds_connect`፣ `uds_recv`፣ `uds_send` እና `uds_shutdown`ን ይሰጣል።
- መንገድ ሊተምን ስለሚችል UTF-8 የሚሆን የፋይል-ስርወ መንገድ መሆን አለበት፤ ባዶ መንገድ፣ የመጀመሪያ ባይት NUL ያለው ንግግራዊ ስም፣ ውስጣዊ NUL፣ እና ሙሉው-የመጨረሻ NUL ከ`sun_path` ውስጥ አይገባም የሚል ርዝመት ይጠላል።
- ዊንዶውስ `ConnectEx` ግሙት-ሶኬት ቀድሞ ያለበሽ ባይታ-አድራሻ መኖሩን ይጠይቃል፣ ስለዚህ ክሊየንት በመጀመሪያ ሶስት-ባይት ባዶ አድራሻ ይያያዛል፤ `AcceptEx` እያንዳንዱን ጊዜ ሁለቱንም ወገኖች ሙሉ-አድራሻ-ክማታ እና በፊደል-ስነ-ጽሑፍ የሚጠይቀውን ቅሪት ይጨምራል።
- `uds_bind` `WSAEADDRINUSE` ሲያገኝ ገባቸውን ይፈትሳል፡ ዛሬ የእንደገና-ማንቀሳቀስ ነጥብ ሆኖ የፍተሻ-ግጣጥ `WSAECONNREFUSED` የሚመልስ ሶኬት-ፋይል ብቻ ይሰረቃል እና እንደገና ይሞከራል፤ ሥራ-የሚያደላግጥ ጥብቃ፣ ጠቅላላ ፋይል፣ ዶርኬክመንት እና ሲም-ሊንኮች እንደሆኑ ይቆዩ።

### የፋይል ክፈላፎች እና ዜሮ-ማጣቀሻ ማስገባት

ሰርወ `fs` መክፈቱ አስፈላጊ ነው።

- `WinFile` `AsRawHandle` እና `Debug`ን ያሳድጋል።ሰንሰላታ በ`Rc<OwnedHandle>` ይቆጥባል፣ እያንዳንዱ በጊዜ-ክፈላፎ ራሱን መጋጠሚያ ይይዛል፣ ፊውቸር ሲጠፋ እና ዋጋ ሲጥፋ ራሱ-ላካች የመጨረሻ ገባዚዝ ይዘጋል።
- `WinDriver` `FsDriver`ን ያሳድጋል፡ `direct_supported`፣ `file_open`፣ `file_read_at`፣ `file_write_at`፣ `file_sync`፣ `file_set_len`፣ `file_alloc`፣ `file_advise`፣ `file_stat`፣ `file_close`፣ እና `fs_stat`፣ `fs_mkdir`፣ `fs_mkdir_all`፣ `fs_unlink`፣ `fs_rmdir`፣ `fs_rename`፣ `fs_sync_dir`፣ `fs_read_dir`።
- `file_read_at` እና `file_write_at` ሲጠቀሙ ወደ `IoRing` ይላካሉ፣ መጨመር-ጻፊያ እና ያልተደገፉ ፋይል-ሰንሰላቶች ወደ Overlapped ይሄዳሉ፤ `file_sync` በመጀመሪያ ድፍ-ጠጠርን ይጠቀማል፣ ሲያለፋም `FsOffload` ይሰጣል፤ `file_set_len` እና `file_alloc` `SetFileInformationByHandle` ስር `FileEndOfFileInfo` እና `FileAllocationInfo`ን በመጠቀም ይጠናቃሉ፣ ሁለተኛው ስፋትን ይስፋል ብቻ አያሳንፍም፤ `file_advise` ዳታ አይቀይርም፣ በቀጥታ ግግ ግብዣ ይመልሳል።
- `overlapped_read_at` እና `overlapped_write_at` በመጠን-ፖርት መንገድ በግጅ ሊሄዱ ይደረጋል፣ ተመላሽ ገጽ በፊት ድፍ-ጠጠርን ያደግፋል የሚል ፀሜታ ላይ ማረጋገጫ ይቻላል።`fs_offload_pending_cnt` እና `fs_offload_orphan_cnt` ያልተጠናቀቁ እና ያለፉ እንጂ ስር ላይ ያልተሰበሰቡ ሥራዎችን ያመክራሉ።
- `FsOffload` ለመጀመሪያ-ጊዜ ማጸዳ-ፋይል-ክፈላፎ ሲከፈት ይጀምራል፣ በአንድ-ዜጋ ማክፈት፣ ማስተካከል፣ ርዝመት-መቀየር፣ ቅድመ-ብዕር፣ መሠረታዊ-መረጃ እና ዶርኬክመንት-ክፈላፎችን ያካሄዳል፤ ሥራዎች በካናል ይደርሳሉ፣ የጨረሻ ውጤት እና አንድ-ጊዜ ማፈናቻ ወደ ዑደት ይመለሳሉ፣ ዑደት ሲወጣ በመጀመሪያ ካናል ይዘጋል ቀጥሎ ዜጋው እስኪያቀርብ ይጠብቃል።
- `ioring_info` `Option<IoRingSummary>`ን ይመልሳል፣ ላዕለ ከዚያው `version`፣ `sq_size`፣ `cq_size` እና `can_read`፣ `can_write`፣ `can_flush`፣ `can_cancel` አሁን ድፍ-ጠጠርን ይገልጻሉ፤ `ioring_sentinel_cnt` እና `ioring_cqe_cnt` ማፈናቻ-መዝገቦችን እና የተጠናቀቁ ክፈላፎችን ይቆጥራሉ። ድፍ-ጠጠር ሲረክዝ ሁሉም ክፈላፎች Overlapped ተመላሽ ይቆያሉ።

### ኮንሶል ሲግናሎች

ሰርወ `signal` መክፈቱ አስፈላጊ ነው።

- `WinSignal` የኮንሶል-ጉርህ ገቢ-ሰንሰላታ ነው፣ `WinDriver` `SignalDriver`ን ያሳድጋል፡ `signal_supported` `SignalSet::SHUTDOWN`ን ይመልሳል፣ መከላከያ፣ ግማጽ፣ ዝጋጅ፣ መዋገድ እና መቀረትን ይሸፍናል (`CTRL_CLOSE_EVENT` ወደ `SignalKind::Close` ይለዋወጣል፣ `SignalKind::Hangup` በUnix ብቻ ይሰጣል፣ እዚህ ደግሞ የማይደገፍ ይመልሳል)፤ `signal_open` የጠያቂ ስብስብን ያረጋግጣል፣ `signal_next` የሚቀጥለውን ማስገባት ይጠብቃል። ሰንሰላታ ለየት ያለውን ዑደት ደካማ-መግለጫ ብቻ ይጠቀማል፣ ዑደት ሲጠፋ ማስተዋወቂ ስህተት ይመልሳል፤ በሌላ ዑደት መሣሪያ ይህን ሰንሰላታ መጠቀም ይጠላል፣ `signal_close` ኃይል-መፈደደፊያ ገቢን ይፈታል። አዲስ ሰንሰላታ ከመክፈቱ በፊት ታሪክ-ማስገባቶች ይሰበሰባሉ፣ ጉርህ ላዕለው ላይ እንደገና አይጫወትም።

### ዓይነት-ዌንዶውስ ክፍት-ግንባታ

ዓይነት-ዌንዶውስ ቅጥያ-ግንባታ ሥር መሣሪያ፣ ማርከት፣ ፋይል እና ሲግናል ሞዱሎች አይቆጠሩም፣ `WinError` እና `From<WinError> for io::Error` ብቻ ይውጫሉ፣ `platform` ሞዱልም አይገኝ። ከላይኛው ድር-ስርወ መሣሪያ ስለዚህ በLinux፣ macOS እና ሌሎች ምባራት ውስጥ ከተለያየ-ፕላትፎርም ግንባታ እና ምርመራ ሊያቤታ ይችላል።
