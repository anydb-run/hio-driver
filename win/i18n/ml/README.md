[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio റണ്‍ടൈമിന്റെ Windows ബാക്ക്എൻഡ്, MSVC ടൂൾചെയിനിനായി; കംപ്ലിഷൻ പോർട്ടുകളും Windows 11 `IoRing`-ഉം അടിസ്ഥാനമാക്കി നേരിട്ട് നടപ്പാക്കിയതാണ്; സിംഗിൾ-കോർ എക്സിക്യൂഷൻ ലൂപ്പിന് പ്രോസസർ ഗ്രൂപ്പ് ടോപ്പോളജി, ക്രോസ്-ത്്രെഡ് വേക്ക്-അപ്പ്, TCP, UDP, Unix ഡൊമെയ്ൻ സോക്കറ്റുകളും ഫയൽ പ്രിമിറ്റീവുകളും നൽകുന്നു.

Windows കംപ്ലിഷൻ പോർട്ടുകൾ ഇവന്റ് ടൈപ്പുകൾ തിരിച്ചറിയില്ല; ഒരു വെയ്റ്റ് സമയത്ത് ഒന്നിലധികം കംപ്ലിഷൻ റെക്കോർഡുകൾ ഒരുമിച്ച് ശേഖരിക്കാം. `hio_win` ഓരോ ലൂപ്പിനും കോൺക്കറൻസി 1 ആയ പ്രൈവേറ്റ് പോർട്ട് സൃഷ്ടിക്കുന്നു; സബ്മിറ്റ്, ഹാർവസ്റ്റ്, വേക്ക്-അപ്പ് എന്നിവ ഒരേ ത്രെഡിലേക്ക് ചേർക്കുന്നു. ലോജിക്കൽ പ്രോസസർ 64-ത്തേക്കാൾ കൂടുതലുമ്പോൾ, അഫിനിറ്റി പ്രോസസർ ഗ്രൂപ്പ് ഫോർമാറ് എൻകോഡ് ചെയ്യുന്നു. ഫയൽ ലെയർ Windows 11-ൽ `IoRing`-ന്റെ കംപ്ലിഷൻ ഇവന്റുകൾ `NtAssociateWaitCompletionPacket` വഴി ഒരേ പോർട്ടിലേക്ക് ഒലിച്ചിടുന്നു; പഴയ കേർണലും പിൻഗമനമില്ലാത്ത ഓപ്പറേഷനും Overlapped-ലേക്ക് മടങ്ങുന്നു.

## കേന്ദ്ര സവിശേഷതകൾ

- മൾട്ടി-പ്രോസസർ ഗ്രൂപ്പ്: `WinTopo` `GetLogicalProcessorInformationEx` വഴി പ്രോസസർ കോറുകളും, NUMA റീഗിയണുകളും, ഗ്രൂപ്പ് അഫിനിറ്റിയും വായിക്കുകയും, `GetProcessGroupAffinity` ഉപയോഗിച്ച് പ്രോസസിന് ലഭ്യമല്ലാത്ത പ്രോസസർ തള്ളിമാറ്റുകയും ചെയ്യുന്നു; CPU ഐഡന്റിഫൈയർ `ഗ്രൂപ്പ് നമ്പർ << 6 | ഗ്രൂപ്പിലെ ബിറ്റ്` ഫോർമാറ് എൻകോഡ് ചെയ്യുന്നു; പ്ലേസ്മെന്റ് സമയത്ത് `SetThreadGroupAffinity` വിളിക്കുന്നു.
- അലോക്കേഷൻ ഇല്ലാത്ത കംപ്ലിഷൻ സ്ലോട്ടുകൾ: ഓരോ in-flight ഓപ്പറേഷനും 64 ബൈറ്റ്, കാഷ്-ലൈൻ അലൈൻഡ് ആയ ഒരു സ്ലോട്ട് കൈക്കൊള്ളുന്നു; ആദ്യ 32 ബൈറ്റ് 64-ബിറ്റ് `OVERLAPPED`-നെ കൃത്യമായി കവർ ചെയ്യുന്നു; കേർണൽ തിരികെ നൽകുന്ന എഡ്രസ്സാണ് സ്ലോട്ട് എഡ്രസ്സ്; 4KB പേജ്-ബേസ് കാഷ് എഡ്രസ്സിനെ സ്ലോട്ടിലേക്ക് റീസോൾവ് ചെയ്യുന്നു; ബാഹ്യമോ എക്സ്പയർഡ് ആയോ എഡ്രസ്സുകൾ റഫറൻസ് ചെയ്താൽ ഉടൻ തള്ളിമാറ്റപ്പെടുന്നു. ഒരു `GetQueuedCompletionStatusEx` വിളിയിൽ കൃത്യമായി 256 റെക്കോർഡുകൾ വരെ ശേഖരിക്കാം.
- സിസ്റ്റ്ം കോൾ ഇല്ലാതെ വേക്ക്-അപ്പ്: `WinWake` പ്രോഗ്രസ്, നോട്ടിഫൈഡ്, ഐഡിൾ എന്ന മൂന്ന് സ്റ്റേറ്റുള്ള ഷെയർഡ് ഫ്ലാഗ് ഉപയോഗിച്ച് സെൻഡറും ടാർഗെറ്റ് ലൂപ്പും കോർഡിനേറ്റ് ചെയ്യുന്നു; ടാർഗെറ്റ് ലൂപ്പ് പ്രോഗ്രസ്സിലോ ഇതിനകം പെൻഡിംഗ് നോട്ടിഫിക്കേഷൻ ഉണ്ടോ എങ്കിൽ ഏറ്റവും അറ്റോമിക് ഫ്ലാഗ് മാറ്റം മാത്രം ചെയ്യുന്നു; ടാർഗെറ്റ് ഐഡിലിലേക്ക് പ്രവേശിച്ച ശേഷം മാത്രം `PostQueuedCompletionStatus` ഉപയോഗിച്ച് വേക്ക്-അപ്പ് റെക്കോർഡ് ലോഡ് ചെയ്യുന്നു.
- എക്സ്റ്റൻഡഡ് പോയ്ണ്ടർ ലേസി റീസോലഷൻ: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` എന്നിവ ഓരോ ലൂപ്പിനും എഡ്രസ്സ് ഫാമിലി അടിസ്ഥാനത്തിൽ ഒരു തവണ ചോദിച്ചിട്ട് റിസൾട്ട് കാഷ് ചെയ്യുന്നു; ഫെയിലിയും കാഷ് ചെയ്യുന്നു. ഇനീഷ്യലൈസേഷൻ സമയത്ത് `XP1_IFS_HANDLES` ഉപയോഗിച്ച് ഓരോ എഡ്രസ്സ് ഫാമിലിയും പ്രോബ് ചെയ്യുന്നു; പിൻഗമനമുള്ളപ്പോൾ `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` ഉം `FILE_SKIP_SET_EVENT_ON_HANDLE` ഉം സെറ്റ് ചെയ്യുന്നു; സിംഗ്ക്രണസ്റ്റ് കംപ്ലിഷൻ റെക്കോർഡ് ലോഡ് ചെയ്യില്ല.
- മാനേജ്ഡ് റീസീവ്: `tcp_recv_managed` ആദ്യം zero-ബൈറ്റ് `WSARecv` ഉപയോഗിച്ച് റീഡബിൾ വരെ കാത്തിരിക്കുന്നു, ബഫർ ഉപയോഗിക്കുന്നില്ല; തുടർന്ന് `FIONREAD` വഴി റീഡബിൾ ബൈറ്റ് സംഖ്യ വാങ്ങി, ഹിന്റ് പ്രകാരം ഏറ്റവും അടുത്ത സൈസ് ക്ലാസ് ബോറോ ചെയ്യുന്നു, പിന്നെ ഒരൊറ്റ തവണ റീഡ് ചെയ്യുന്നു.
- UDP സെഗ്മെന്റേഷനും കോആലസ്സൻസും: `UDP_SEND_MSG_SIZE` സെൻ്റ്-സൈഡ് സെഗ്മെന്റേഷൻ (USO) നൽകുന്നു; ഒറ്റ തവണയിൽ കൃത്യമായി 512 സെഗ്മെന്റുകൾ, IPv4 പേയ്ലോഡ് പരിധി 65507 ബൈറ്റ്, IPv6 65487 ബൈറ്റ്; `UDP_RECV_MAX_COALESCED_SIZE` റീസീവ്-സൈഡ് കോആലസ്സൻസ് (URO) ആക്ടിവേറ്റ് ചെയ്യുന്നു; `UDP_COALESCED_INFO` ഉം ട്രാഫിക് ക്ലാസും `WSAMSG` കൺട്രോൾ ബഫറുകളിൽ നിന്ന് ബൗണ്ടറി വാലിഡേഷൻ പ്രകാരം ഡീകോഡ് ചെയ്യുന്നു. സോക്കറ്റുകളെ അഡോപ്റ്റ് ചെയ്യുമ്പോൾ `SIO_UDP_CONNRESET` ഉപയോഗിച്ച് ICMP പൊർട്ട് അണുവിലബോദ്ധാവിന് റിപ്പോർട്ട് ചെയ്യാൻ തടയുന്നു.
- Unix ഡൊമെയ്ൻ സോക്കറ്റുകൾ: Windows 10 മുതലുള്ള `AF_UNIX` സ്റ്റ്രീം സോക്കറ്റുകൾ; പാത്ത് UTF-8-ൽ എൻകോഡ് ചെയ്ത് NUL-ൽ അവസാനിപ്പിക്കുന്നു; ശൂന്യ പാത്ത്, അബ്സ്ട്രാക്റ്റ് നെയിം, അന്തരിക NUL, ഉൾപ്പെടെ അവസാന NUL കൂടി ഇടരാത്ത ദൈർഘ്യം എന്നിവ തള്ളിമാറ്റുന്നു; ക്ലയന്റ് കണക്റ്റ് ചെയ്യാൻ മുൻപ് മൂന്ന്-ബൈറ്റ് ശൂന്യ എഡ്രസ്സിലേക്ക് ബൈൻഡ് ചെയ്യുന്നു. `WSAEADDRINUSE` സന്ദർഭത്ത്, ഇപ്പോഴും റീ-അനലൈസിസ് പോയിന്റായിരിക്കുകയും പ്രോബ് കണക്ഷൻ `WSAECONNREFUSED` തിരികെ നൽകുകയും ചെയ്യുന്ന അടിയോഹാരിക സോക്കറ്റ് ഫയലുകൾ മാത്രം മായ്ക്കുന്നു.
- ഫയലും ഡയറക്ടറി പ്രിമിറ്റീവുകളും: Windows 11-ലെ `IoRing` പൊസിഷൻഡ് റീഡ്/വൈറ്റും ഫ്ലാഷും ഏൽക്കുന്നു; അപ്പൻഡ്-വൈറ്റ്, മെറ്റാഡാറ്റ ഓപ്പറേഷനുകളും പഴയ കേർണലുകളും Overlapped വഴി പോകുന്നു; തുറക്കൽ ടൈം-ഔട്ട് പാത്ത്, ലെങ്ത് റൈറ്റ്-ഓവർ, ഡയറക്ടറി എനുമറേഷൻ തുടങ്ങിയ ബ്ലോക്കിംഗ് കോളുകൾ ആദ്യം ഉപയോഗിക്കുമ്പോൾ സ്ടാർട്ട് ചെയ്യുന്ന സിംഗിൾ-ത്്രെഡ് `FsOffload`-ലേക്ക് വിട്ടുനൽകുന്നു. `TransmitFile` ഫയൽ റേഞ്ചുകളെ സോക്കറ്റിലേക്ക് അയക്കുന്നു; ഒറ്റ തവണയ്ക്ക് പരിധി 0x7FFF_FFFE ബൈറ്റ്.

## ഫീച്ചർ ഗേറ്റുകൾ

| ഫീച്ചർ പേര്     | ബന്ധപ്പെട്ട് ഓൺ | പുതിയ കഴിവ്                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| ശൂന്യ ഡിഫോൾട്ട് ഫീച്ചർ | ഇല്ല       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | ഇല്ല       | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` നടപ്പാക്കൽ                           |
| `tcp`      | `net`    | `TcpDriver` നടപ്പാക്കൽ, `AcceptEx`/`ConnectEx` കണക്ഷൻ, വെക്ടർ I/O, മാനേജ്ഡ് റീസീവ്                                   |
| `udp`      | `net`    | `UdpDriver` നടപ്പാക്കൽ, 64-പാക്കറ്റ് ബാച്ച് I/O, USO/URO, ECN                                                         |
| `uds`      | `net`    | `UdsDriver` നടപ്പാക്കൽ, `AF_UNIX` പാത്ത് എൻകോഡിംഗും അടിയോഹാരിക പാത്ത് റീക്കോലസണും                                                  |
| `fs`       | ഇല്ല       | `WinFile`, `IoRingSummary`, `FsDriver` നടപ്പാക്കൽ, `IoRing` പ്രോബും `FsOffload`                            |
| `signal`   | ഇല്ല       | `WinSignal`, `SignalDriver` നടപ്പാക്കൽ, `simulate_ctrl_event`                                             |

`fs` ഉം `tcp` ഉം ഒരൊത്ത് ഓൺ ചെയ്യുമ്പോൾ, `WinDriver` അധികമായി `SendFileDriver` നടപ്പാക്കുകയും `send_file_handle` ഉം `send_file_raw` ഉം നൽകുകയും ചെയ്യുന്നു; `TransmitFile` ഉപയോഗിച്ച് ഫയൽ-തോ-സോക്കറ്റ് ട്രാൻസ്ഫർ പൂർത്തീകിക്കുന്നു.

## ഫയൽ ലേഔട്ട്

- `src/lib.rs`: മൊഡൂൽ ഘടന, ഫീച്ചർ ഗേറ്റിംഗ്, ക്രേറ്റ് റൂറ്റ് പബ്ലിക് എക്സ്പോർട്ടുകൾ.
- `src/error.rs`: `WinError` ഉം `io::Error`-ലേക്ക് കൺവേർഷനും.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, സ്ലോട്ട് ടേബിൾ, പേജ്-എഡ്രസ്സ് കാഷും കംപ്ലിഷൻ പോർട്ട് ഹാർവസ്റ്റിംഗും.
- `src/topo.rs`: `WinTopo`, പ്രോസസർ ഗ്രൂപ്പും NUMA പ്രോബും, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: മൂന്ന്-സ്റ്റേറ്റ് വേക്ക്-അപ്പ് ഫ്ലാഗും `PostQueuedCompletionStatus` വേക്ക്-അപ്പും, `WinWake` നടപ്പാക്കൽ.
- `src/ioring.rs`: `IoRing` ഡൈനാമിക് ലോഡിംഗ്, `IoRingBridge`, `IoRingSummary` ഉം വെയ്റ്റ്-കംപ്ലിഷൻ-പാക്കറ്റ് അസോസിയേഷനും.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock എക്സ്റ്റൻഷൻ കാഷും എഡ്രസ്സ് എൻകോഡിംഗും.
- `src/tcp.rs`: `TcpDriver` നടപ്പാക്കൽ, `AcceptEx`/`ConnectEx`, വെക്ടർ I/O, മാനേജ്ഡ് റീസീവും `TransmitFile` ഉം.
- `src/udp.rs`: `UdpDriver` നടപ്പാക്കൽ, ബാച്ച് I/O, USO/URO കൺട്രോൾ മെസേജുകളും പാക്കറ്റ്-ബൈ-പാക്കറ്റ് ഫാൾബാക്കും.
- `src/uds.rs`: `UdsDriver` നടപ്പാക്കൽ, ലോക്കൽ എഡ്രസ്സ് എൻകോഡിംഗും അടിയോഹാരിക പാത്ത് റീക്കോലസണും.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` ഉം Overlapped ഫയൽ പ്രിമിറ്റീവുകളും.
- `src/signal.rs`: കൺസോൾ ഇവന്റ് സബ്സ്ക്രിപ്ഷനും `WinSignal` ഉം.
- `examples/wake_cancel.rs`: ക്രോസ്-ത്്രെഡ് വേക്ക്-അപ്പ്, ഔക്സിലി ഡ്രെയിൻ, ഫാസ്ട്രേജ് സബ്മിറ്റും ഐഡിൾ റീക്കോലസണും പ്രകടനം.

## ഉപയോഗവും ഇന്റർഫേസും

താഴെ പറയുന്ന പൂർണ്ണമായ റണ്ണബിൾ ഉദാഹരണം `examples/wake_cancel.rs`-ന് അനുരൂപമാണ്:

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

### ഫൗണ്ടേഷൻ ഡ്രൈവറും ക്രോസ്-ത്്രെഡ് വേക്ക്-അപ്പും

- `WinPlatform` `Platform` നടപ്പാക്കുന്നു; `probe_topo` `WinTopo` തിരികെ നൽകുന്നു; `new_driver` സർക്കൾ ത്രെഡുമായി ബൈൻഡ് ചെയ്ത `Rc<WinDriver>` ഉം ക്രോസ്-ത്്രെഡ് പാസ്-സാധ്യമായ `WinWake` ഉം സൃഷ്ടിക്കുന്നു; `WinDriver::new` സമാധാനപൂർവം ഉപയോഗിക്കാം.
- `WinDriver` `IoDriver` നടപ്പാക്കുന്നു: `flush_submit` ആദ്യം ഔക്സിലി സോഴ്സുകളും സിഗ്നൽ ഡിലിവറിയും ഡ്രെയിൻ ചെയ്യുന്നു, `fs` ഓൺ ആണെങ്കിൽ റിംഗ് ക്യൂ ഫ്ലഷ് ചെയ്യുന്നു; `submit_wait(None)` കംപ്ലിഷൻ, വേക്ക്-അപ്പ്, സിഗ്നൽ വരെ കാത്തിരിക്കുന്നു; `Some(d)` വെയ്റ്റ് നേമ് സാങ്കേപികപ്പെടുത്തുന്നു; zero നേമ് ഒരു അണുബ്ലോക്കിംഗ് ഹാർവസ്റ്റ് മാത്രം ചെയ്യുന്നു; `reclaim_idle` ഐഡിൾ സ്ലോട്ട് പേജുകൾ, ഓറഫൻ പേയ്ലോഡുകൾ, എക്സ്പയർഡ് വീക്ക് ഹൂക്കുകൾ റീക്കോം ചെയ്യുന്നു; അധികമായി `has_dirty_reclaim`, `raw_poll_handle`, `local_wake` എന്നിവ നൽകുന്നു.
- `WinDriver` സ്വയം `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop`, `nop_with_buf` എന്നിവ നൽകുന്നു; `net` ഓൺ ചെയ്താൽ `wsa_ext_query_cnt` അധികം ലഭ്യമാണ്.
- `AuxDrain::drain` ചിലവഴ്ച്ചയിൽ പ്രോസസ് ചെയ്ത എൻട്രികളുടെ എണ്ണം തിരികെ നൽകുന്നു. `submit_wait` കേർണലിലേക്ക് പ്രവേശിക്കുന്നതിന് മുൻപും തിരിച്ചു വരുമ്പോഴും റജിസ്റ്റർ ചെയ്ത സോഴ്സുകൾ ഓരോ തവണയും ഡ്രെയിൻ ചെയ്യുന്നു; അതിനാൽ കോർ ത്രെഡിൽ നിന്ന് പൂഷ് ചെയ്ത എൻട്രികൾക്ക് ടൈമർ കാത്തിരിക്കേണ്ടതില്ല; മറ്റ് ത്രെഡുകളിൽ നിന്ന് പൂഷ് ചെയ്ത എൻട്രികൾ വേക്ക്-അപ്പ് സമയത്ത് ഒരുമിച്ച് എത്തുന്നു.
- `WinWake` `RemoteWake` നടപ്പാക്കുന്നു; `wake` ഏതെങ്കിലും ത്രെഡിൽ വിളിക്കാം. ഹാൻഡിൾ റണ്ട് ചെയ്ത ശേഷം വിളിക്കുന്നത് no-op ആകുന്നു; ടാർഗെറ്റ് ലൂപ്പ് പ്രോഗ്രസ്സിലോ ഇതിനകം പെൻഡിംഗ് നോട്ടിഫിക്കേഷൻ ഉണ്ടോ എങ്കിൽ ഷെയർഡ് ഫ്ലാഗ് മാറ്റം മാത്രം ചെയ്യുന്നു; ടാർഗെറ്റ് ഐഡിൾ ആകുമ്പോൾ മാത്രം വേക്ക്-അപ്പ് റെക്കോർഡ് ലോഡ് ചെയ്യുന്നു. `post_cnt` കേർണലിലേക്ക് യഥാർത്ഥത്തിൽ ലോഡ് ചെയ്ത തവണകൾ എണ്ണുന്നു.

### ടോപ്പോളജി പ്രോബും ക്ലോക്കും

- `WinTopo` `Topology` നടപ്പാക്കുന്നു; പ്രോസസർ കോറുകൾ, NUMA റീഗിയണുകൾ, പ്രോസസർ ഗ്രൂപ്പുകൾ വായിക്കി, പ്രോസസ്-ലഭ്യ ഗ്രൂപ്പുകൾ പ്രകാരം ഫിൽട്ടർ ചെയ്ത്, റീഗിയൻ, ഫിസിക്കൽ കോർ, നമ്പറിംഗ് പ്രകാരം `allowed_cpu_li` ഓർഡർ ചെയ്യുന്നു. `pin_current` ഗ്രൂപ്പ് അഫിനിറ്റി ഉപയോഗിച്ച് സർക്കൾ ത്രെഡ് ബൈൻഡ് ചെയ്യുന്നു; `pin_verify` ഗ്രൂപ്പ് നമ്പറും മസ്ക്കും വായിച്ച് ഓർഡർ ചെയ്യുന്നു.
- `WinClock` `Clock` നടപ്പാക്കുന്നു; `now_ns` ഉം `mono_now_ns` ഉം ആൻഡ് പെർഫോമൻസ് കൗണ്ടർ വായിക്കുന്നു; ഫ്രീക്വൻസി ആദ്യത്തെ ക്വറി സമയത്ത് മാത്രം വായിച്ച് കാഷ് ചെയ്യുന്നു; 128-ബിറ്റ് ഇന്റർമീഡിയറ്റ് ഉപയോഗിച്ച് ഓവർഫ്ലോ പ്രതിരോധിക്കുന്നു.
- `platform` മൊഡ്യൂൾ Windows ബിൽഡിൽ മാത്രമേ ഉണ്ടാകൂ; `IS_NATIVE` എല്ലാസമയവും സത്യമാണ്.

### ജനറൽ സോക്കറ്റുകളും ബഫറുകളും

`net` ഫീച്ചർ ഓൺ ആകണം.

- `UnboundSock` ഒരു ലൂപ്പിന് ചേർക്കാത്ത ഡെസ്ക്രിപ്റ്റർ വരംപ്രവർത്തനം ചെയ്യുന്നു; `AsRawSocket` ഉം `AsSocket` ഉം നടപ്പാക്കുന്നു; `domain`, `sock_type` വഴി പ്രോട്ടോക്കോൾ ഫാമിലിയും ടൈപ്പും കാണാം; ക്രോസ്-ത്്രെഡ് ബൈ-വല്യു മൈഗ്രേഷൻ സാധ്യമാണ്.
- `WinSock` ഒരു ലൂപ്പ് അഡോപ്റ്റ് ചെയ്ത സോക്കറ്റ്; `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success`, `is_bound` എന്നിവ നൽകുന്നു; `AsRawSocket` നടപ്പാക്കുന്നു; `tcp` ഓൺ ചെയ്താൽ അധികമായി `AsKtlsFd` നടപ്പാക്കുന്നു. ഡിസ്ട്രക്ഷൻ സമയത്ത് ആ ഹാൻഡിളിന്റെ എല്ലാ in-flight ഓപ്പറേഷനുകളും റിച്ചം ചെയ്ത്, ശേഷം ഡെസ്ക്രിപ്റ്റർ റണ്ട് ചെയ്യുന്നു.
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt`, `mapped_byte_cnt` എന്നിവ നൽകുന്നു; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` എന്നിവ നൽകുകയും `Deref<[u8]>` ഉം `AsRef<[u8]>` ഉം നടപ്പാക്കുകയും ചെയ്യുന്നു.
- `WinDriver` `NetDriver` നടപ്പാക്കുന്നു; `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` എന്നിവ നൽകുന്നു. എല്ലാ സോക്കറ്റുകളും ഓവർലാപ്പിംഗ്, നോൺ-ഇൻഹെരിറ്റ് ഫാൾഗുകളോടെ തുറന്ന് നോൺ-ബ്ലോക്കിംഗ് ആക്കുന്നു; അഡോപ്റ്റ് സമയത്ത് സർക്കൾ ലൂപ്പ് പോർട്ടിലേക്ക് ബൈൻഡ് ചെയ്യുന്നു; `SockCfg` പ്രകാരം എഡ്രസ്സ് റീയൂസ്, `TCP_NODELAY`, I/O ബഫർ, `IPV6_V6ONLY` പ്രയോഗിക്കുന്നു.

### TCP ട്രാൻസ്മിഷൻ

- `tcp` ഫീച്ചർ ഓൺ ചെയ്താൽ, `WinDriver` `TcpDriver` നടപ്പാക്കുന്നു: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, `tcp_shutdown`.
- `tcp_accept_unbound` `AcceptEx` ഉപയോഗിച്ച് റീസീവ് ചെയ്യുന്നു; പുതിയ ഡെസ്ക്രിപ്റ്റർ പോർട്ടിന് പുറത്ത് തുറന്നതിനാൽ, മുൻപ് മറ്റൊരു കോറിലേക്ക് മൈഗ്രേറ്റ് ചെയ്ത് അഡോപ്റ്റ് ചെയ്യാം; `tcp_connect` ഉം `tcp_connect_with` ഉം `ConnectEx` ഉപയോഗിച്ച് കണക്റ്റ് ചെയ്യുന്നു; ആദ്യത്തെ അയക്കുന്നു.
- വെക്ടർ I/O 16 ഇൻലൈൻ `WSABUF` പരിധിയാണ്; അതിലധികം ഹീപ്പിലേക്ക് മാറ്റുന്നു; `tcp_send_zc` `tcp_send`-നോട് സമാനമാണ്; ഓവർലാപ്പിംഗ് സെൻഡ് സ്വയമേയെ കോളിംഗ് ബഫർ കോപ്പി ചെയ്യില്ല.
- `tcp_recv_managed` zero-ബൈറ്റ് `WSARecv` ഉപയോഗിച്ച് റീഡബിൾ വരെ കാത്തിരിക്കുന്നു; `FIONREAD` വായിച്ച് ഹിന്റ് പ്രകാരം ഏറ്റവും ചെറിയ സൈസ് ക്ലാസുള്ള പൂൾ ബ്ലോക്ക് ബോറോ ചെയ്യുന്നു; ഡാറ്റ മറ്റൊരു റീഡർ എടുത്താൽ പൂൾ ബ്ലോക്ക് തിരികെ നൽകി പുനഃ കാത്തിരിക്കുന്നു.
- `fs` ഉം `tcp` ഉം ഒരൊത്ത് ഓൺ ചെയ്താൽ, `WinDriver::send_file_handle` ഉം `SendFileDriver::send_file_raw` ഉം `TransmitFile` ഉപയോഗിച്ച് ചാങ്ക്-ബൈ-ചാങ്ക് ട്രാൻസ്ഫർ ചെയ്യുന്നു; ഒരു ചാങ്കിന് പരിധി 0x7FFF_FFFE ബൈറ്റ്; ഫയൽ മുൻകൂട്ടി അവസാനിച്ചാൽ അയച്ച ബൈറ്റുകളുടെ എണ്ണം തിരികെ നൽകുന്നു.

### UDP ബാച്ചിംഗും സെഗ്മെന്റേഷനും

`udp` ഫീച്ചർ ഓൺ ആകണം.

- `WinDriver` `UdpDriver` നടപ്പാക്കുന്നു; സിംഗ്ക്രണസ്റ്റ് കോൺഫിഗ് (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), അസിംഗ്ക്രണസ്റ്റ് സിംഗിൾ-പാക്കറ്റും ബാറ്റ്ഷ് I/O-ഉം (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), നോൺ-ബ്ലോക്കിംഗ് ഫാസ്റ്റ്-പാത്ത് (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- ഒരു ബാച്ചിന് പരിധി 64 ഡാറ്റഗ്രാമുകൾ; സെഗ്മെന്റഡ് സെൻഡിന് കൃത്യമായി 512 സെഗ്മെന്റുകൾ. `gso_max_seg` `UDP_SEND_MSG_SIZE` വായിച്ച് പ്രോവൈഡർ USO പിൻഗമനമുണ്ടോ എന്ന് പരിശോധിക്കുന്നു; പിൻഗമനമുണ്ടെങ്കിൽ പൂർണ്ണ പേയ്ലോഡ് ബഡ്ജ് തിരികെ നൽകുന്നു, ഇല്ലെങ്കിൽ 1; സെഗ്മെന്റേഷൻ പിൻഗമനമില്ലാത്തോ പരിധി കവിഞ്ഞോ എററുകൾ സ്വയമേയെ പാക്കറ്റ്-ബൈ-പാക്കറ്റ് സെൻഡിലേക്ക് മടങ്ങുന്നു.
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` ഉപയോഗിച്ച് റീസീവ്-സൈഡ് കോആലസ്സൻസ് ടോഗിൾ ചെയ്യുന്നു; പിൻഗമനമില്ലാത്ത പ്രോവൈഡർ ഈ സെറ്റിംഗ് അവഗണിക്കുന്നു. റീസീവ് മെസ്സേജിന്റെ കൺട്രോൾ ബഫറുകൾ ലെങ്ത്, ഓഫ്സെറ്റ് പ്രകാരം ഓരോ എൻട്രിയും വാലിഡേറ്റ് ചെയ്യുന്നു; ട്രങ്കേഷൻ അല്ലെങ്കിൽ കോറപ്ഷൻ ഉണ്ടെങ്കിൽ ഡീകോഡിംഗ് നിർത്തുന്നു.
- `set_tos_ecn` IPv4-ന് `IP_TOS` എഴുതുന്നു, IPv6-ന് `IPV6_TCLASS` എഴുതുന്നു; റീസീവർ `IP_RECVTOS` അല്ലെങ്കിൽ `IPV6_RECVTCLASS` മുതൽ കൈക്കലാക്കിയ ട്രാഫിക് ക്ലാസിന്റെ ഏറ്റവും താഴത്തെ രണ്ട് ബിറ്റുകൾ ECN കോഡ്പോയിന്റ് ആയി എടുക്കുന്നു.
- ഡാറ്റഗ്രാം സോക്കറ്റുകളെ അഡോപ്റ്റ് ചെയ്യുമ്പോൾ `SIO_UDP_CONNRESET = FALSE` സെറ്റ് ചെയ്ത് ICMP പൊർട്ട് അണുവിലബോദ്ധാവിന് ശേഷവർത്തിക റീസീവിൽ `WSAECONNRESET` ആയി പ്രകാശിപ്പിക്കാൻ തടയുന്നു; ഒരൊത്ത് `IP_RECVTOS` ഓൺ ചെയ്യുന്നു, IPv6-ന് `IPV6_RECVTCLASS` ഉം `IP_RECVTOS` ഉം അധികം ഓൺ ചെയ്യുന്നു.

### Unix ഡൊമെയ്ൻ സോക്കറ്റുകൾ

`uds` ഫീച്ചർ ഓൺ ആകണം.

- `WinDriver` `UdsDriver` നടപ്പാക്കുന്നു; `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, `uds_shutdown` എന്നിവ നൽകുന്നു.
- പാത്ത് UTF-8-ൽ എൻകോഡ് ചെയ്യാൻ കഴിയുന്ന ഫയൽ-സിസ്റ്റം പാത്ത് ആയിരിക്കണം; ശൂന്യ പാത്ത്, ആദ്യ ബൈറ്റ് NUL ആയ അബ്സ്ട്രാക്റ്റ് നെയിം, അന്തരിക NUL, അവസാന NUL കൂടി `sun_path`-ൽ ഇടരാത്ത ദൈർഘ്യം എന്നിവ തള്ളിമാറ്റുന്നു.
- Windows-ൽ `ConnectEx`-ന്റെ ടാർഗെറ്റ് സോക്കറ്റ് മുൻപിൽ ലോക്കൽ എഡ്രസ്സ് ആയിരിക്കണം; അതിനാൽ ക്ലയന്റ് മൂന്ന്-ബൈറ്റ് ശൂണ്യ എഡ്രസ്സിലേക്ക് ബൈൻഡ് ചെയ്യുന്നു; `AcceptEx` ഓരോ റീസീവിനും ഇരുവശങ്ങളിലുമുള്ള പൂർണ്ണ എഡ്രസ്സ് സ്റ്റോറേജും ഡോക്യുമെന്റേഷൻ ആവശ്യമായ ബഫറും റിസേർവ് ചെയ്യുന്നു.
- `uds_bind` `WSAEADDRINUSE` കാണുമ്പോൾ ആ എൻട്രി പരിശോധിക്കുന്നു: ഇപ്പോഴും റീ-അനലൈസിസ് പോയിന്റായിരിക്കുകയും പ്രോബ് കണക്ഷൻ `WSAECONNREFUSED` തിരികെ നൽകുകയും ചെയ്യുന്ന സോക്കറ്റ് ഫയലുകൾ മാത്രം മായ്ക്കി പുനഃ ട്രൈ ചെയ്യുന്നു; ഏക്ടീവ് ലിസ്റ്റനർ, സാധാരണ ഫയൽ, ഡയറക്ടറി, സിംബോളിക് ലിങ്ക് എന്നിവ അവഗണിക്കുന്നു.

### ഫയൽ ഓപ്പറേഷനുകളും 제Р-കോപ്പി സെൻഡും

`fs` ഫീച്ചർ ഓൺ ആകണം.

- `WinFile` `AsRawHandle` ഉം `Debug` ഉം നടപ്പാക്കുന്നു. ഹാൻഡിൾ `Rc<OwnedHandle>`-ൽ സൂക്ഷിക്കുന്നു; ഓരോ in-flight ഓപ്പറേഷനും സ്വന്തം ക്ലോൺ പിടിച്ചിരിക്കുന്നു; ഫ്യൂച്ചർ റിച്ചം ചെയ്ത് വാല്യു ഡിസ്കാർഡ് ചെയ്താലും അവസാന കർമ്മക്കാരൻ ഹാൻഡിൾ റണ്ട് ചെയ്യുന്നു.
- `WinDriver` `FsDriver` നടപ്പാക്കുന്നു: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, അതേപോലെ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` ഉം `file_write_at` ഉം ലഭ്യമെങ്കിൽ `IoRing`-ലേക്ക് സബ്മിറ്റ് ചെയ്യുന്നു; അപ്പൻഡ്-വൈറ്റും പിൻഗമനമില്ലാത്ത ഫയൽ ഹാൻഡിളുകളും Overlapped വഴി പോകുന്നു; `file_sync` ആദ്യം റിംഗ് ഫ്ലാഷ് ശ്രമിക്കുന്നു, ഫെയിൽ ആകുമ്പോൾ `FsOffload`-ലേക്ക് വിടുന്നു; `file_set_len` ഉം `file_alloc` ഉം `SetFileInformationByHandle`-ലെ `FileEndOfFileInfo` ഉം `FileAllocationInfo` ഉം ഉപയോഗിച്ച് പൂർത്തീകിക്കുന്നു; അവസാനതം റിസേർവ് മാത്രം വർധിപ്പിക്കുന്നു, ചുരുക്കില്ല; `file_advise` ഡാറ്റ മാറ്റുന്നില്ല, നേരിട്ട് സഫലത തിരികെ നൽകുന്നു.
- `overlapped_read_at` ഉം `overlapped_write_at` ഉം കംപ്ലിഷൻ പോർട്ട് പാത്ത് ബാൻഡ് ചെയ്യുന്നു; ഫാൾബാക്ക് ബ്രാഞ്ചുകൾ റിംഗ്-പിൻഗമനമുള്ള കേർണലിൽ മോചിപ്പിക്കാൻ. `fs_offload_pending_cnt` ഉം `fs_offload_orphan_cnt` ഉം പൂർത്തീകിക്കാത്തതും റിച്ചം ചെയ്തതും ശേഖരിക്കാത്തതും കാണാൻ.
- `FsOffload` ആദ്യത്തെ ബ്ലോക്കിംഗ് ഫയൽ കോൾ സമയത്ത് സ്ടാർട്ട് ചെയ്യുന്നു; സിംഗിൾ-ത്്രെഡ് ഓപ്പൺ, സിംഗ്ക്, ലെങ്ത്-ചേഞ്ച്, പ്രീ-അലോക്കേഷൻ, മെറ്റാഡാറ്റ, ഡയറക്ടറി ഓപ്പറേഷനുകൾ പ്രോസസ് ചെയ്യുന്നു; ടാസ്ക്കുകൾ ചാനലിലൂടെ എത്തുന്നു; കംപ്ലിഷൻ റിസൾട്ടും ഒരു വേക്ക്-അപ്പും ലൂപ്പിലേക്ക് തിരിച്ചു പോകുന്നു; ലൂപ്പ് റണ്ട് ചെയ്യുമ്പോൾ ആദ്യം ചാനൽ റണ്ട് ചെയ്ത് ശേഷം ത്രെഡ് അവസാനിക്കാൻ കാത്തിരിക്കുന്നു.
- `ioring_info` `Option<IoRingSummary>` തിരികെ നൽകുന്നു; അതിലെ `version`, `sq_size`, `cq_size` ഉം `can_read`, `can_write`, `can_flush`, `can_cancel` ഉം സർക്കൾ റിംഗ് വിവരിക്കുന്നു; `ioring_sentinel_cnt` ഉം `ioring_cqe_cnt` ഉം വേക്ക്-അപ്പ് റെക്കോർഡുകളും കംപ്ലിഷൻ എൻട്രികളും എണ്ണുന്നു. റിംഗ് ലഭ്യമല്ലെങ്കിൽ എല്ലാ ഓപ്പറേഷനുകളും Overlapped ഫാൾബാക്കിൽ നിർത്തി.

### കൺസോൾ സിഗ്നലുകൾ

`signal` ഫീച്ചർ ഓൺ ആകണം.

- `WinSignal` കൺസോൾ ഇവന്റ് സബ്സ്ക്രിപ്ഷൻ ഹാൻഡിളാണ്; `WinDriver` `SignalDriver` നടപ്പാക്കുന്നു: `signal_supported` `SignalSet::SHUTDOWN` തിരികെ നൽകുന്നു; ഇന്ററപ്റ്റ്, എക്സിറ്റ്, ക്ലോസ്, ലോഗോഫ്, ടെർമിനേഷൻ (`CTRL_CLOSE_EVENT` `SignalKind::Close`-ലേക്ക് മാപ്പ് ചെയ്യുന്നു; `SignalKind::Hangup` Unix-ൽ മാത്രമേ നൽകൂ, ഇവിടെ പിൻഗമനമില്ല എന്ന് തിരികെ നൽകുന്നു) എന്നിവ കവർ ചെയ്യുന്നു; `signal_open` അഭ്യർത്ഥിത സെറ്റ് ഫാൾക്കേറ്റ് ചെയ്യുന്നു; `signal_next` അടുത്ത ഡിലിവറിക്ക് കാത്തിരിക്കുന്നു. ഹാൻഡിൾ അഫിലിയേറ്റഡ് ലൂപ്പിനെ വീക്ക്-റിഫറൻസായി മാത്രം പിടിക്കുന്നു; ലൂപ്പ് റണ്ട് ചെയ്ത ശേഷം വിളിക്കുന്നത് എറർ തിരികെ നൽകുന്നു; മറ്റൊരു ലൂപ്പിന്റെ ഡ്രൈവർ വഴി ഈ ഹാൻഡിൾ ഉപയോഗിക്കാൻ നിഷേധിക്കപ്പെടുന്നു; `signal_close` ഐഡെമ്പോടെന്റ് സബ്സ്ക്രിപ്ഷൻ റിലീസ് ചെയ്യുന്നു. പുതിയ ഹാൻഡിൾ തുറക്കുന്നതിന് മുൻപ് പതിവ് ഡിലിവറികൾ ഹാർവസ്റ്റ് ചെയ്യുന്നു; ഇവന്റുകൾ അതിലേക്ക് റീപ്ലേ ചെയ്യില്ല.

### Windows അല്ലാത്ത ക്രോസ് ബിൽഡ്

Windows അല്ലാത്ത ടാർഗറ്റുകളിൽ ഡ്രൈവർ, നെറ്റ്വർക്കിംഗ്, ഫയൽ, സിഗ്നൽ മൊഡ്യൂലുകൾ കമ്പൈൽ ചെയ്യില്ല; `WinError` ഉം `From<WinError> for io::Error` ഉം മാത്രം എക്സ്പോർട്ട് ചെയ്യുന്നു; `platform` മൊഡ്യൂൾ ഉണ്ടാവില്ല. അതിനാൽ മേൽ-ലെവൽ വർക്കസ്പേസ് Linux, macOS തുടങ്ങിയ പരിസ്ഥിതികളിൽ ക്രോസ്-പ്ലാറ്റ്ഫോം കമ്പൈലേഷനും ചെക്കുകളും പൂർത്തീകിക്കാം.
