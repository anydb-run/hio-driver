[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio රන්ටයම්හි Windows පසුපස, MSVC උරුමකරණ දඟනය සඳහා, සම්පූර්ණ කාර්ය පිටිපුරු සහ Windows 11 `IoRing` මත සෘජුව ඉටු කෙරී, තනි-ක්ෂේත්‍ර භ්‍රමණ චක්‍රයට සකසළකාරී කාණ්ඩ ද්‍රව්‍යතාවය, හරස්-භ්‍රමණ අවදානය, TCP, UDP, Unix වේදිකා ගැටුම් සහ ගොනුව මූලකොටස් සපයයි。

Windows සම්පූර්ණ කාර්ය පිටිපුරු සිද්ධි වර්ග වෙන්කර නොගනී; එකම රැඳීමකදී එකවර බොහෝ සම්පූර්ණ පටිකා ග්‍රහණය කළ හැක. `hio_win` ඉතියක් සඳහා ජනප්‍රවාහතාවය 1 වන පුද්ගලික පිටිපුරුවක් නිර්මාණය කර, යෙදීම, ග්‍රහණය සහ අවදානය එකම භ්‍රමණයට සංකේන්ද්‍රණය කරයි; තාර්කික සකසළකාරී 64 අධික විට, අධිපරමතාවය සකසළකාරී කාණ්ඩ කේතනයෙන් ව්‍යාකෘත කෙරේ. ගොනු ස්ථරය Windows 11 මත `IoRing` සම්පූර්ණ සිද්ධි `NtAssociateWaitCompletionPacket` හරහා එකම පිටිපුරුවට ගබඩා කරයි; පරණ න්‍යෂ්ත්‍ර සහ අසඟ්ගීය සැලැස්ම Overlapped වෙත පසුබැසේ。

## මූලික ලක්ෂණ

- බහු-සකසළකාරී කාණ්ඩ: `WinTopo` හරහා `GetLogicalProcessorInformationEx` මගින් සකසළකාරී න්‍යෂ්ත්‍ර, NUMA නෝඩ සහ කාණ්ඩ අධිපරමතාවය කියවන අතර, `GetProcessGroupAffinity` මගින් ක්‍රියාකාරී ක්‍රියාවලියට අවමත සකසළකාරී පවරයි; CPU හඳුනාගැනීම `කාණ්ඩ අංකය << 6 | කාණ්ඩ අභ්‍යන්තර අංකය` ලෙස කේතනය කෙරී, ප්‍රතිස්ථාපනයේදී `SetThreadGroupAffinity` හැමද්දෝම。
- ශුන්‍ය වෙන්කිරීම සම්පූර්ණ තැන: ඉතිරි සැලැස්මක් සෑමකටම කැෂ් පේළියට සමතුලිත 64 බයට් තැනක් අවශ්‍ය; පෙර 32 බයට් 64-බිට් `OVERLAPPED` ඉලක්කනයෙන් සම්පූර්ණයෙන්ම ආවරණය කරයි, න්‍යෂ්ත්‍රයෙන් ආපසු ලැබෙන ලිපිනය යනු තැනේ ලිපියයි; 4KB පිටුව මූලික ලිපි කැෂ් අනුකූලනයෙන් ලිපිය නැවත තැනක් බලනු ලබයි, බාහිර හෝ පරණ ලිපි නොවිශ්ලේෂණය කෙරී සෘජුව ඉවත් කරයි. `GetQueuedCompletionStatusEx` එකක් 256 පටිකා අධිකතම ග්‍රහණය කරයි。
- පද්ධති ඇඟවීම රහිත අවදානය: `WinWake` සක්‍රීය, දැනුවත් කරන ලද, නිෂ්ක්‍රීය යන ත්‍රි-අවස්ථා පොහොසු ලකුණුවෙන් යවන්නා සහ අරමුණු ඉතිය අතර සම්බන්ධිත කරයි; අරමුණු ඉතිය සක්‍රීය හෝ ඉතිරි දැනුවත් කිරීමක් තිබේ නම් පරමාණුක ලකුණුව පමණක් වෙනස් කරන අතර, අරමුණු නිෂ්ක්‍රීයතාවයට පුළුල් විට පමණක් `PostQueuedCompletionStatus` මගින් අවදාන පටිකාවක් යැවේ。
- ප්‍රසාධන ඉංග්‍රීෂ් අනාහාරික විශ්ලේෂණය: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` සියල්ල ලිපිකරණ පරිවාරය අනුව ඉතියක් තුළ එක් වරක්ම විමසා ප්‍රතිඵල කැෂ් කරයි, අසඟ්ගිය ද කැෂ් කරයි. ආරම්භයේදී `XP1_IFS_HANDLES` මගින් සෑම ලිපිකරණ පරිවාරයක්ම පරීක්ෂා කර, සඟ්ගීය විට `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` සහ `FILE_SKIP_SET_EVENT_ON_HANDLE` පිහිටුවයි; සමමාන සම්පූර්ණතාවයට තවදුරටත් පටිකා යැවීමක් නොවේ。
- පාලිත භාරය: `tcp_recv_managed` බිඳ් ශුන්‍ය `WSARecv` මගින් කියවීමට සැලැස්වුමක් රැඳී සිටී, පුරවයක් අලව නොගනී; අනතුරුව `FIONREAD` මගින් කියවිය හැකි බයට් සංඛ්‍යාව කියවා, ඉඟියට අවමත ප්‍රමාණ පන්තිය භාරා ලබා, එකවර කියවයි。
- UDP කැඩුම් සහ ඒකාබද්ධ කිරීම: `UDP_SEND_MSG_SIZE` යැවීම පාර්ශ්වයේ කැඩුම් (USO) සපයයි, එක වරේ අධිකතම කැඩුම් 512, IPv4 ප්‍රමාණ සීමාව 65507 බයට්, IPv6 සඳහා 65487 බයට්; `UDP_RECV_MAX_COALESCED_SIZE` භාර පාර්ශ්වයේ ඒකාබද්ධ කිරීම (URO) සක්‍රීය කරයි, `UDP_COALESCED_INFO` සහ ප්‍රවාහ වර්ගය `WSAMSG` පාලන පුරවයෙන් සීමා පරීක්ෂාවෙන් විකෝඩ් කරයි. ගැටුම් ඇනවුම් කිරීමේදී `SIO_UDP_CONNRESET` මගින් ICMP මායින නොගැළපුම් දෝෂ වාර්තා කිරීම අවලංගු කරයි。
- Unix වේදිකා ගැටුම්: Windows 10 සිට `AF_UNIX` ප්‍රවාහ ගැටුම්, මාර්ග UTF-8 කේතනයෙන් NUL මැදින් අවසන් කෙරේ, ශුන්‍ය මාර්ග, අභිභාවික නාම, අභ්‍යන්තර NUL සහ අධි දිග මාර්ග ප්‍රතික්ෂේප කරයි; පසුකරු සම්බන්ධනයට පෙර ත්‍රි-බයට් ශුන්‍ය ලිපියක් සන්ධාන කෙරේ. `WSAEADDRINUSE` වන විට තවමත් නැවත විශ්ලේෂණ ලක්ෂ්‍යයක් ලෙස තිබෙන අතර පරීක්ෂා සම්බන්ධනයෙන් `WSAECONNREFUSED` ආපසු ලැබෙන පරණ ගැටුම් ගොනු පමණක් ඉවත් කරයි。
- ගොනුව සහ මැකුණු මූලකොටස්: Windows 11 හි `IoRing` ඉලක්කගත කියවීම/ලියීම සහ ස්පර්ශය භාර ගනී, අඛන්ඩ ලියීම, මෙටා-දත්ත සැලැස්ම සහ පරණ න්‍යෂ්ත්‍ර Overlapped හරහා යයි; විවෘත මර්දන මාර්ග, දිග වෙනස් කිරීම, මැකුණු ලැයිස්තු කිරීම වැනි අඛන්ද ඇඟවීම් පළමු වේල්ප්වරණයේදී ආරම්භ වන තනි-භ්‍රමණ `FsOffload` ට භාර දේ. `TransmitFile` ගොනු අන්තරය ගැටුමකට යවයි, එක වරේ අධිකතම 0x7FFF_FFFE බයට්。

## විශේෂ්ඨ ද්වාරකරණය

| විශේෂ්ඨ නාමය | සම්බන්ධිතව සක්‍රීය | නව ධරිත                                                                                          |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| අභිමත ශුන්‍ය විශේෂ්ඨය | නෑ | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | නෑ | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` ඉටු කිරීම                   |
| `tcp`      | `net`    | `TcpDriver` ඉටු කිරීම, `AcceptEx`/`ConnectEx` සම්බන්ධනය, සංකේත යැවීම/භාරය, පාලිත භාර          |
| `udp`      | `net`    | `UdpDriver` ඉටු කිරීම, දත්තපැකට් 64 සමූහ යැවීම/භාරය, USO/URO, ECN                              |
| `uds`      | `net`    | `UdsDriver` ඉටු කිරීම, `AF_UNIX` මාර්ග කේතනය සහ පරණ මාර්ග ප්‍රතිස්ථාපනය                     |
| `fs`       | නෑ | `WinFile`, `IoRingSummary`, `FsDriver` ඉටු කිරීම, `IoRing` පරීක්ෂාව සහ `FsOffload`             |
| `signal`   | නෑ | `WinSignal`, `SignalDriver` ඉටු කිරීම, `simulate_ctrl_event`                                       |

`fs` සහ `tcp` දෙකම එකවර සක්‍රීය විට, `WinDriver` අමතරයක් ලෙස `SendFileDriver` ඉටු කර, `send_file_handle` සහ `send_file_raw` සපයයි, `TransmitFile` මගින් ගොනුවෙන් ගැටුම දක්වා ප්‍රවාහනය සම්පූර්ණ කරයි。

## ගොනු සැකසුම

- `src/lib.rs`: මාදුලි සංවිධානය, විශේෂ්ඨ ද්වාරකරණය සහ crate මූලයේ ජනප්‍රවාහ නිශ්ශේෂණය。
- `src/error.rs`: `WinError` සහ `io::Error` වෙත පරිවර්තනය。
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, තැන පද්ධතිය, පිටුව ලිපි කැෂ් සහ සම්පූර්ණ කාර්ය පිටිපුරු ග්‍රහණය。
- `src/topo.rs`: `WinTopo`, සකසළකාරී කාණ්ඩ සහ NUMA පරීක්ෂාව, `WinClock`, `mono_now_ns`。
- `src/wake.rs`: ත්‍රි-අවස්ථා අවදාන ලකුණුව සහ `PostQueuedCompletionStatus` අවදානය, `WinWake` ඉටු කිරීම。
- `src/ioring.rs`: `IoRing` චතුර්ධාගම්කාරී අඳිලය, `IoRingBridge`, `IoRingSummary` සහ රැඳුම් සම්පූර්ණ පැකට් සම්බන්ධනය。
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock ප්‍රසාධන කැෂ් සහ ලිපි කේතනය。
- `src/tcp.rs`: `TcpDriver` ඉටු කිරීම, `AcceptEx`/`ConnectEx`, සංකේත යැවීම/භාරය, පාලිත භාරය සහ `TransmitFile`。
- `src/udp.rs`: `UdpDriver` ඉටු කිරීම, සමූහ යැවීම/භාරය, USO/URO පාලන පණිවිඩ සහ දත්තපැකට් පද්ධතියෙන් පසුබැසීම。
- `src/uds.rs`: `UdsDriver` ඉටු කිරීම, තොටුස් ලිපි කේතනය සහ පරණ මාර්ග ප්‍රතිස්ථාපනය。
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` සහ Overlapped ගොනු මූලකොටස්。
- `src/signal.rs`: පාලක සඳහා සිද්ධි පූනුනිවෘත්තය සහ `WinSignal`。
- `examples/wake_cancel.rs`: හරස්-භ්‍රමණ අවදානය, උපසංසුද්ධි අවසානය, ප්‍රාථමික ගබඩා යෙදීම සහ නිෂ්ක්‍රීයතා ප්‍රතිස්ථාපනය පෙරදර්ශනය。

## භාවිතය සහ අතුරු මුහුණත

පහත සම්පූර්ණ ධාවනය කළ හැකි පෙරදර්ශනය `examples/wake_cancel.rs` ට අනුරූපයි:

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

### මූලික ධාවකය සහ හරස්-භ්‍රමණ අවදානය

- `WinPlatform` `Platform` ඉටු කරයි, `probe_topo` `WinTopo` ආපසු ලබා දේ, `new_driver` වර්තමාන භ්‍රමණයට සන්ධාන `Rc<WinDriver>` සහ හරස්-භ්‍රමණ ප්‍රවාහනයට සැලැස්වූ `WinWake` නිර්මාණය කරයි; `WinDriver::new` සමාන ලෙස භාවිතා කළ හැක。
- `WinDriver` `IoDriver` ඉටු කරයි: `flush_submit` පෙර පළමුව උපසංසුද්ධි මූලාශ්‍ර සහ සංඥා යැවීම් අවසන් කරයි, `fs` සක්‍රීය විට වෘත්තාකාර පෙළ ගිලවයි; `submit_wait(None)` සම්පූර්ණතාවය, අවදානය හෝ සංඥාවක් දක්වා රැඳේ, `Some(d)` රැඳීමේ කාලය සීමා කරයි, ශුන්‍ය කාලය එක වරක්ම අඅඛන්ද ග්‍රහණය පමණක් කරයි; `reclaim_idle` නිෂ්ක්‍රීය තැන පිටු, අන්පාර ප්‍රමාණය සහ පරණ දුර්වල හැඳි නැවත ලබා ගනී; එමෙන්ම `has_dirty_reclaim`, `raw_poll_handle` සහ `local_wake` ද සපයයි。
- `WinDriver` තමා අතර `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` සහ `nop_with_buf` දරයි; `net` සක්‍රීය කළ පසු `wsa_ext_query_cnt` සපයයි。
- `AuxDrain::drain` වර්තමාන වේල්ප්වරණයේ සැලැස්සු ව්‍යුහයන් සංඛ්‍යාව ආපසු ලබා දේ. `submit_wait` න්‍යෂ්ත්‍රයට ඇතුළු වීමට පෙර සහ ආපසු ලැබීමට පසු පුනුනිවෘත්ත මූලාශ්‍ර දෙකටම එක වරක් අවසන් කරයි, එබැවින් මූලික භ්‍රමණයෙන් ඇතුළු කරන ව්‍යුහයන්ට නියාමකයක් දක්වා රැඳීමක් අවශ්‍ය නොවන අතර, අනෙකුත් භ්‍රමණවලින් ඇතුළු කරන ව්‍යුහයන් අවදානය සමඟ ආපසු පැවතිය。
- `WinWake` `RemoteWake` ඉටු කරයි, `wake` ඕනෑම භ්‍රමණයකින් හැමද්දෝම. අල්ලනය වසා දැමූ පසු ඇඟවීම ශුන්‍ය ක්‍රියාවක් බවට පත් වේ; අරමුණු ඉතිය සක්‍රීය හෝ ඉතිරි දැනුවත් කිරීමක් තිබේ නම් පොහොසු ලකුණුව පමණක් වෙනස් කරන අතර, අරමුණු නිෂ්ක්‍රීය විට පමණක් අවදාන පටිකාවක් යැවේ. `post_cnt` න්‍යෂ්ත්‍රයට සෘජුව ඇතුළු වන යැවීම් සංඛ්‍යාව සංඛ්‍යාත කරයි。

### ද්‍රව්‍යතා පරීක්ෂාව සහ ඔවුත්ස

- `WinTopo` `Topology` ඉටු කරයි, සකසළකාරී න්‍යෂ්ත්‍ර, NUMA නෝඩ සහ සකසළකාරී කාණ්ඩ කියවයි, ක්‍රියාකාරී ක්‍රියාවලියට අවමත කාණ්ඩය අනුව පවරා, නෝඩ, භෞතික න්‍යෂ්ත්‍ර, අංක අනුව `allowed_cpu_li` ප්‍රතිව්‍යවස්ථා කරයි. `pin_current` කාණ්ඩ අධිපරමතාවයෙන් වර්තමාන භ්‍රමණය සන්ධාන කරයි, `pin_verify` කාණ්ඩ අංකය සහ මැස්ක් තහවුරු කර කියවයි。
- `WinClock` `Clock` ඉටු කරයි, `now_ns` සහ `mono_now_ns` දෙකම සංඛ්‍යාකරණ ගණන්යුක්තය කියවයි; සංඛ්‍යායාප්තය පළමු විමසීමේදී පමණක් කියවා කැෂ් කරයි, පරිවර්තනය 128-බිට් මැද අගයක් භාවිතයෙන් අධික ප්‍රමාණය වැළැක්වේ。
- `platform` මාදුලිය Windows නිර්මාණයවල පමණක් පවතී, `IS_NATIVE` සැමවිට සත්‍යය。

### පොදු ගැටුම් සහ පුරවය

`net` විශේෂ්ඨය සක්‍රීය කිරීම අවශ්‍ය。

- `UnboundSock` ඉතියකට තවමත් අය不属于 නොවන විස්තාරකයක් ඇන්ද්‍රවනය කරයි, `AsRawSocket` සහ `AsSocket` ඉටු කරයි, `domain`, `sock_type` මගින් සම්මත පරිවාරය සහ වර්ගය බලාගත හැක, හරස්-භ්‍රමණ අගය පද්ධතියෙන් ගෙනයාමට සැලැස්වේ。
- `WinSock` ඉතියක් විසින් ඇනවුම් කරන ලද ගැටුමකි, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` සහ `is_bound` සපයයි, `AsRawSocket` ඉටු කරයි; `tcp` සක්‍රීය කළ පසු `AsKtlsFd` ද ඉටු කරයි. විනාශනයේදී ඊයට අල්ලනයේ ඉතිරි සැලැස්ම සියල්ල අවලංගු කර, අනතුරුව විස්තාරකය වසා දමයි。
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` සහ `mapped_byte_cnt` සපයයි; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` සපයයි, `Deref<[u8]>` සහ `AsRef<[u8]>` ඉටු කරයි。
- `WinDriver` `NetDriver` ඉටු කරයි, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` සහ `sock_close` සපයයි. ගැටුම් සියල්ල පුනරාවර්තන, උරුම නොකරන විද්මූතිකයෙන් විවෘත කර අඅඛන්ද ස්ථිතියට යොදා ගනී; ඇනවුම් කිරීමේදී වර්තමාන ඉතියේ පිටිපුරුවට සන්ධාන කර, `SockCfg` අනුව ලිපි නැවත භාවිතය, `TCP_NODELAY`, යැවීම/භාර පුරවය සහ `IPV6_V6ONLY` යොදා ගනී。

### TCP ප්‍රවාහනය

- `tcp` විශේෂ්ඨය සක්‍රීය කළ පසු, `WinDriver` `TcpDriver` ඉටු කරයි: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` සහ `tcp_shutdown`。
- `tcp_accept_unbound` `AcceptEx` මගින් භාරා ගනී, නව විස්තාරකය පිටිපුරුවෙන් පිටත විවෘත කර, අනෙකුත් ඛේත්‍රයකට මාරු කළ පසු ඇනවුම් කළ හැක; `tcp_connect` සහ `tcp_connect_with` `ConnectEx` මගින් සම්බන්ධනය ගොඩනඟයි, අවසානය පළමු දත්තපැකට් අත්-අල්ලීම සමඟ යවයි。
- සංකේත යැවීම/භාරය ළෙල්නු 16 `WSABUF` එකක් සීමාවයි, ඊට අධික විට ගොප්පයට ගෙනයයි; `tcp_send_zc` `tcp_send` ට සමානයි, පුනරාවර්තන යැවීමේදී ඇඟවුම්කරු පුරවය නැවත පිටපත් නොකරයි。
- `tcp_recv_managed` ශුන්‍ය-බයට් `WSARecv` මගින් කියවීමට සැලැස්වුමක් දක්වා රැඳේ, `FIONREAD` කියවා ඉඟියට අවමත ප්‍රමාණයේ බිත්තිය භාරා ගනී; දත්ත අනෙකුත් කියවන්නකු විසින් ගෙන ගොස් නම් බිත්තිය ආපසු ලබා දී නැවත රැඳේ。
- `fs` සහ `tcp` දෙකම එකවර සක්‍රීය විට, `WinDriver::send_file_handle` සහ `SendFileDriver::send_file_raw` `TransmitFile` මගින් කඩ වෙන්වා ගෙනයයි, එක කඩක අධිකතම 0x7FFF_FFFE බයට්; ගොනුව ඉදිරියෙන් අවසන් වන විට යැවූ බයට් සංඛ්‍යාව ආපසු ලබා දේ。

### UDP සමූහ සැලැස්ම සහ කැඩුම්

`udp` විශේෂ්ඨය සක්‍රීය කිරීම අවශ්‍ය。

- `WinDriver` `UdpDriver` ඉටු කරයි, සමමාන වින්‍යාසය (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), අසමමාන තනි-දත්තපැකට් සහ සමූහ යැවීම/භාරය (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) සහ අඅඛන්ද ඉක්මන් මාර්ග (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ඇතුළත්。
- එක සමූහකට අධිකතම දත්තපැකට් 64, කැඩුම් යැවීම අධිකතම කැඩුම් 512. `gso_max_seg` `UDP_SEND_MSG_SIZE` කියවා සපයන්නාට USO සඟ්ගියද යන්න තීරණය කරයි, සඟ්ගීය විට සම්පූර්ණ ප්‍රමාණය ආපසු ලබා දෙන අතර, නැති විට 1 ආපසු ලබා දේ; කැඩුම් අසඟ්ගීය හෝ සීමාව ඉක්මවන දෝෂයෙන් ස්වයංක්‍රීයව දත්තපැකට් පද්ධතියෙන් යැවීමට පසුබැසේ。
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` මගින් භාර ඒකාබද්ධ කිරීම සක්‍රීය/අක්‍රීය කරයි; අලබුතු හැකි සපයන්නා මෙම සැකසුම නොසලකා හරිනු ලැබේ. භාර පණිවිඩ පාලන පුරවය දිග සහ විස්ථාපනය අනුව එකින් එක පරීක්ෂා කරයි, කපනීය හෝ බිඳුණු විට විකෝඩ් කිරීම නවත්වයි。
- `set_tos_ecn` IPv4 සඳහා `IP_TOS` ලියයි, IPv6 සඳහා `IPV6_TCLASS` ලියයි; භාර පාර්ශ්වය `IP_RECVTOS` හෝ `IPV6_RECVTCLASS` අමතර කරන ප්‍රවාහ වර්ගයෙන් පහළ බිට් 2 ට ECN කෝඩ්-බිල්ගය ලෙස ගනී。
- දත්තපැකට් ගැටුම් ඇනවුම් කිරීමේදී `SIO_UDP_CONNRESET = FALSE` මගින් ICMP මායින නොගැළපුම අනතුරු භාරවල `WSAECONNRESET` ලෙස පෙනීම වැළැක්වේ; එමෙන්ම `IP_RECVTOS` සක්‍රීය කරයි, IPv6 සඳහා `IPV6_RECVTCLASS` සහ `IP_RECVTOS` ද වෙන්ව සක්‍රීය කරයි。

### Unix වේදිකා ගැටුම්

`uds` විශේෂ්ඨය සක්‍රීය කිරීම අවශ්‍ය。

- `WinDriver` `UdsDriver` ඉටු කරයි, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` සහ `uds_shutdown` සපයයි。
- මාර්ගය UTF-8 කේතනයට සැලැස්වු ගොනු-පද්ධති මාර්ගයක් විය යුතුය; ශුන්‍ය මාර්ග, පළමු බයට් NUL වන අභිභාවික නාම, අභ්‍යන්තර NUL, සහ අවසාන NUL සමඟ `sun_path` තුළ ගොන්නු නොවන දිග සියල්ල ප්‍රතික්ෂේප වේ。
- Windows `ConnectEx` අරමුණු ගැටුමට පෙර තොටුස් ලිපියක් අවශ්‍ය කරයි, එබැවින් පසුකරු පළමුව ත්‍රි-බයට් ශුන්‍ය ලිපියක් සන්ධාන කරයි; `AcceptEx` සෑම භාරයකදීම දෙපැත්තේ සම්පූර්ණ ලිපි ගබඩාව සහ ලිපියේ අවශ්‍ය ඉතිරි වෙන් කරයි。
- `uds_bind` `WSAEADDRINUSE`ට ගිය විට ඒ ව්‍යුහය පරීක්ෂා කරයි: තවමත් නැවත විශ්ලේෂණ ලක්ෂ්‍යයක් ලෙස තිබෙන අතර පරීක්ෂා සම්බන්ධනයෙන් `WSAECONNREFUSED` ආපසු ලැබෙන ගැටුම් ගොනු පමණක් ඉවත් කර නැවත උත්සාහ කරයි; සක්‍රීය සවන්කරු, සාමාන්‍ය ගොනු, මැකුණු සහ සංකේත සම්බන්ධිත සම්පූර්ණයෙන් අස්වාභාවිකව තබා ගනී。

### ගොනු සැලැස්ම සහ ශුන්‍ය-පිටපත් යැවීම

`fs` විශේෂ්ඨය සක්‍රීය කිරීම අවශ්‍ය。

- `WinFile` `AsRawHandle` සහ `Debug` ඉටු කරයි. අල්ලනය `Rc<OwnedHandle>` ලෙස ගබඩා කරයි, ඉතිරි සැලැස්ම සෑමකටම ඔහුගේම පිටපත් එකක් රැඳගනී, future අවලංගු කර අගය ඉවත් කළ පසු අවසන් අරුත්ධාරකය විසින් වසා දමයි。
- `WinDriver` `FsDriver` ඉටු කරයි: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, සහ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`。
- `file_read_at` සහ `file_write_at` ලබාගත හැකි විට `IoRing` ට යෙදේ, අඛන්ඩ ලියීම සහ අසඟ්ගීය ගොනු අල්ලන Overlapped වෙත යයි; `file_sync` ප්‍රමුඛතාවයෙන් වෘත්තාකාර ස්පර්ශය භාවිතා කර, අසඟ්ගියෙන් `FsOffload` ට භාර දේ; `file_set_len` සහ `file_alloc` `SetFileInformationByHandle` හි `FileEndOfFileInfo` සහ `FileAllocationInfo` මගින් සම්පූර්ණ කරයි, අවසානය ප්‍රමාණය අඛන්ඩව සිදු කරන නමුඩු සුංචු නොකරයි; `file_advise` දත්ත වෙනස් නොකර, සෘජුව සඟ්ගිය ආපසු ලබා දේ。
- `overlapped_read_at` සහ `overlapped_write_at` සම්පූර්ණ කාර්ය පිටිපුරු මාර්ගය බලහත්කරමින් යයි, වෘත්තය සඟ්ගීය න්‍යෂ්ත්‍රවල පසුබැසුම් අඳුරු පරීක්ෂා කිරීමට පහසු. `fs_offload_pending_cnt` සහ `fs_offload_orphan_cnt` අසම්පූර්ණ සහ අවලංගු කර නැවත ග්‍රහණය නොවූ කාර්ය නිරීක්ෂණය කරයි。
- `FsOffload` පළමු අඛන්ද ගොනු ඇඟවීමේදී ආරම්භ වේ, තනි-භ්‍රමණ විවෘත, සමමාන, දිග වෙනස්, පූර්ව-වෙන්කිරීම, මෙටා-දත්ත සහ මැකුණු සැලැස්ම ඉවර කරයි; කාර්ය නාල හරහා ගොස්, සම්පූර්ණ ප්‍රතිඵලය සහ අවදානයක් ඉතියට ආපසු යයි, ඉතියෙන් නික්මෙන විට පළමුව නාලය වසා, ඊට පසු භ්‍රමණය අවසන් වීම දක්වා රැඳේ。
- `ioring_info` `Option<IoRingSummary>` ආපසු ලබා දේ, `version`, `sq_size`, `cq_size` සහ `can_read`, `can_write`, `can_flush`, `can_cancel` වර්තමාන වෘත්තය විස්තර කරයි; `ioring_sentinel_cnt` සහ `ioring_cqe_cnt` අවදාන පටිකා සහ සම්පූර්ණ අයිතම ගණන් කරයි. වෘත්තය අලබුතු විට සැලැස්ම සියල්ල Overlapped පසුබැසීමට සංරක්ෂණය කරයි。

### පාලක සංඥා

`signal` විශේෂ්ඨය සක්‍රීය කිරීම අවශ්‍ය。

- `WinSignal` පාලක සිද්ධි පූනුනිවෘත්ත අල්ලනයකි, `WinDriver` `SignalDriver` ඉටු කරයි: `signal_supported` `SignalSet::SHUTDOWN` ආපසු ලබා දේ, ඛේදනය, ප්‍රාප්තිය, වසා දැමීම, පිටවීම සහ අවසන් කිරීම ආවරණය කරයි (`CTRL_CLOSE_EVENT` `SignalKind::Close` ලෙස ගෙන යයි, `SignalKind::Hangup` Unix පමණක් සපයයි, මෙහි අසඟ්ගීය ලෙස ආපසු ලබා දේ); `signal_open` ඉල්ලුම් සමූහය තහවුරු කරයි, `signal_next` ඊළඟ යැවීම දක්වා රැඳේ. අල්ලනය අයදුරු ඉතිය දුර්වල සංදර්ශනයක් පමණක් රැඳගනී, ඉතිය විනාශ වූ පසු ඇඟවීම දෝෂයක් ආපසු ලබා දේ; අනෙකුත් ඉතියක ධාවකය මගින් ඒ අල්ලනය භාවිතා කිරීම ප්‍රතික්ෂේප වේ, `signal_close` ආයිදුරු සමතල් විමෝචනය කරයි. නව අල්ලනය විවෘත කිරීමට පෙර ඉතිහාසයේ යැවීම් ග්‍රහණය කරයි, සිද්ධි ඊට නැවත ලදින්නේ නැත。

### Windows-නොවන හරස්-නිර්මාණය

Windows-නොවන අරමුණු සඳහා ධාවක, නාට්‍ය, ගොනු සහ සංඥා මාදුලි නිර්මාණය නොවේ; `WinError` සහ `From<WinError> for io::Error` පමණක් නිශ්ශේෂණය කරයි, `platform` මාදුලිය ද නොපවතී. ඉහළ ක්‍රියාකාරී භූමිය එබැවින් Linux, macOS වැනි වටපරිලැක්ෂයන්හි හරස්-පුට්පොඩි නිර්මාණය සහ පරීක්ෂා සම්පූර්ණ කළ හැක。
