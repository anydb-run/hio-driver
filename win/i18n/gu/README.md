[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio રનટાઇમનો Windows બેકએન્ડ, MSVC ટૂલચેઇન માટે, કમ્પ્લીશન પોર્ટ અને Windows 11 `IoRing` પર સીધી રીતે ઘડાયેલો, એકલ-કોર એક્ઝિક્યુશન લૂપને પ્રોસેસર ગ્રુપ ટોપોલોજી, ક્રોસ-થ્રેડ વેકઅપ, TCP, UDP, Unix ડોમેઇન સોકેટ અને ફાઇલ પ્રિમિટિવ્સ પૂર પાડે છે.

Windows ના કમ્પ્લીશન પોર્ટ ઈવેન્ટ ટાઇપ વચ્ચે તફાવત રાખતા નથી; એક વૈટમાં એકસાથે ઘણી કમ્પ્લીશન રેકોર્ડ વાંચી શકાય છે. `hio_win` દરેક લૂપ માટે કન્કરન્સી 1 ધરાવતો પ્રાઇવેટ પોર્ટ બનાવે છે, સબમિટ, હારવેસ્ટ અને વેકઅપ એક જ થ્રેડ પર કેન્દ્રિત કરે છે; લોજિકલ પ્રોસેસર 64 થી વધુ હોય ત્યારે, એફિનિટી પ્રોસેસર ગ્રુપ પ્રમાણે એન્કોડ થાય છે. ફાઇલ લેયર Windows 11 પર `IoRing` ના કમ્પ્લીશન ઇવેન્ટને `NtAssociateWaitCompletionPacket` દ્વારા એક જ પોર્ટમાં ભેગા કરે છે; જૂની કર્નલ અને અસપોર્ટેડ ઓપરેશન Overlapped પર રીફોલ્ટ થાય છે.

## મૂળભૂત લક્ષણો

- મલ્ટી-પ્રોસેસર ગ્રુપ: `WinTopo` `GetLogicalProcessorInformationEx` દ્વારા પ્રોસેસર કોર, NUMA નોડ અને ગ્રુપ એફિનિટી વાંચે છે, અને `GetProcessGroupAffinity` વડે પ્રોસેસ માટે ઉપલબ્ધ ન હોતા પ્રોસેસર ફિલ્ટર કરે છે; CPU ઓળખ `ગ્રુપનંબર << 6 | ગ્રુપઅંદરનાબિટ` તરીકે એન્કોડ થાય છે, પ્લેસમેન્ટ વખતે `SetThreadGroupAffinity` કૉલ થાય છે.
- ઝેર-એલોકેશન કમ્પ્લીશન સ્લોટ: દરેક ઓનગોઇંગ ઓપરેશન એક 64-બાઇટ, કૅશ-લાઇન એલાઇન્ટ સ્લોટ કબજે કરે છે; પ્રથમ 32 બાઇટ 64-બિટ `OVERLAPPED` ને ચોક્કસ કવર કરે છે, કર્નલ દ્વારા પાછો મોકલવામાં આવતો એડ્રેસ એ સ્લોટ એડ્રેસ છે; 4KB પેજ-બેઝ એડ્રેસ કૅશ એડ્રેસને સ્લોટમાં વાપસી કરે છે, બાહ્ય અથવા એક્સપાયર્ડ એડ્રેસ સીધા પાડી નાખવામાં આવે છે, ડીરેફરન્સ વગર. એક `GetQueuedCompletionStatusEx` કૉલમાં વધુમાં વધુ 256 રેકોર્ડ હારવેસ્ટ થાય છે.
- સિસ્ટમ-કૉલ વિનાનું વેકઅપ: `WinWake` રનિંગ, નોટિફાઇડ, આઇડલ – ત્રણ સ્ટેટના શેર કરેલા ફ્લેગથી સેન્ડર અને ટાર્ગેટ લૂપ વચ્ચે નિર્દેશ કરે છે; ટાર્ગેટ લૂપ ચાલુ હોય કે પેન્ડિંગ નોટિફિકેશન હોય ત્યારે ફક્ત એટોમિક ફ્લેગ વધારાય છે, ફક્ત ત્યારે જ જ્યારે ટાર્ગેટ આઇડલ થાય એટલે `PostQueuedCompletionStatus` વડે વેકઅપ રેકોર્ડ પોસ્ટ થાય છે.
- એક્સ્ટેન્ડેડ પોઇન્ટર લેઇઝિ રિસોલ્યુશન: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` – દરેક એડ્રેસ ફેમિલી પ્રમાણે દરેક લૂપમાં એક વાર ક્વેરી કરીને પરિણામ કૅશ થાય છે, નિષ્ફળતા પણ કૅશ થાય છે. ઇનિશિયાલાઇઝેશન વખતે `XP1_IFS_HANDLES` વડે દરેક એડ્રેસ ફેમિલીની પ્રોબ કરવામાં આવે છે; સપોર્ટ હોય ત્યારે `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` અને `FILE_SKIP_SET_EVENT_ON_HANDLE` સેટ થાય છે, સિન્ક્રનસ કમ્પ્લીશન વધુ રેકોર્ડ પોસ્ટ કરતું નથી.
- મેનેજ્ડ રિસિવ: `tcp_recv_managed` પહેલાં ઝેર-બાઇટ `WSARecv` વડે રિડેબલ રાહ જુએ છે, બફર ઉપયોગ નથી; પછી `FIONREAD` વડે રિડેબલ બાઇટસની સંખ્યા વાંચે છે, ડિગ્રેશન પ્રમાણે સૌથી નજીકના સાઇઝ ક્લાસનું બલો કરે છે, અને એક વારે વાંચી લે છે.
- UDP સેગમેન્ટેશન અને કોએલેસિંગ: `UDP_SEND_MSG_SIZE` સેન્ડ-સાઇડ સેગમેન્ટેશન (USO) પૂર પાડે છે, એકવારમાં વધુમાં વધુ 512 સેગમેન્ટ, IPv4 પેલોડ ઊપર-મર્યાદા 65507 બાઇટ, IPv6 માટે 65487 બાઇટ; `UDP_RECV_MAX_COALESCED_SIZE` રિસિવ-સાઇડ કોએલેસિંગ (URO) ચાલુ કરે છે, `UDP_COALESCED_INFO` અને ટ્રાફિક ક્લાસ `WSAMSG` કંટ્રોલ બફરમાંથી બાઉન્ડરી ચેક કરીને ડિકોડ થાય છે. સોકેટ એડોપ્શન વખતે `SIO_UDP_CONNRESET` વડે ICMP પોર્ટ-અનરિચેબલ એરર રિપોર્ટિંગ બંધ કરવામાં આવે છે.
- Unix ડોમેઇન સોકેટ: Windows 10થી `AF_UNIX` સ્ટ્રીમિંગ સોકેટ, પાથ UTF-8 માં એન્કોડ અને NUL-અંતિત; ખાલી પાથ, એબ્સ્ટ્રેક્ટ નેમ, ઇન્ટરિયર NUL અને અતિલંબ પાથ અસ્વીકૃત; ક્લાયન્ટ કનેક્ટ પહેલાં ત્રણ-બાઇટ ખાલી એડ્રેસ બાંધે છે. `WSAEADDRINUSE` વખતે ફક્ત એવો સ્ટાલ સોકેટ ફાઇલ મટાડાય છે જે હજી રિ-રિસોલ્યુશન પોઇન્ટ હોય અને પ્રોબ કનેક્શન `WSAECONNREFUSED` પાછું કરે.
- ફાઇલ અને ડિરેક્ટરી પ્રિમિટિવ્સ: Windows 11 નું `IoRing` પોઝિશનલ રીડ/રાઇટ અને ફ્લશ માટે જવાબદાર છે; એપેન્ડ રાઇટ, મેટાડેટા ઓપરેશન અને જૂની કર્નલ Overlapped પર જાય છે; ઓપન-ટાઇમઆઉટ પાથ, લેન્થ રી-લાઇટ, ડિરેક્ટરી ઇન્યુમેરેશન જેવી બ્લોકિંગ કૉલ ફર્સ્ટ-યુઝ પર શરૂ થતો સિંગલ-થ્રેડ `FsOffload` પર મોકલાય છે. `TransmitFile` ફાઇલ રેંજને સોકેટમાં મોકલે છે, એકવારમાં વધુમાં વધુ 0x7FFF_FFFE બાઇટ.

## ફિચર ગેટિંગ

| ફિચર નામ | સાથે ચાલુ | નવી ક્ષમતા |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| ડિફૉલ્ટ ખાલી ફિચર | નથી | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | નથી | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` અમલ |
| `tcp` | `net` | `TcpDriver` અમલ, `AcceptEx`/`ConnectEx` કનેક્શન, વેક્ટર સેન્ડ/રિસિવ, મેનેજ્ડ રિસિવ |
| `udp` | `net` | `UdpDriver` અમલ, 64-પેકેટ બેચ સેન્ડ/રિસિવ, USO/URO, ECN |
| `uds` | `net` | `UdsDriver` અમલ, `AF_UNIX` પાથ એન્કોડિંગ અને સ્ટાલ પાથ રિક્લેમ |
| `fs` | નથી | `WinFile`, `IoRingSummary`, `FsDriver` અમલ, `IoRing` પ્રોબ અને `FsOffload` |
| `signal` | નથી | `WinSignal`, `SignalDriver` અમલ, `simulate_ctrl_event` |

`fs` અને `tcp` એકસાથે ચાલુ હોય ત્યારે, `WinDriver` વધુમાં `SendFileDriver` અમલ કરે છે, અને `send_file_handle` તથા `send_file_raw` પૂર પાડે છે, જે `TransmitFile` વડે ફાઇલ-થી-સોકેટ ટ્રાન્સફર પૂર્ણ કરે છે.

## ફાઇલ લેઆઉટ

- `src/lib.rs`: મોડ્યૂલ સંગઠન, ફિચર ગેટિંગ અને crate રૂટ પબ્લિક એક્સપોર્ટ.
- `src/error.rs`: `WinError` અને `io::Error` તરફનું રૂપાંતરણ.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, સ્લોટ ટેબલ, પેજ-એડ્રેસ કૅશ અને કમ્પ્લીશન પોર્ટ હારવેસ્ટ.
- `src/topo.rs`: `WinTopo`, પ્રોસેસર ગ્રુપ અને NUMA પ્રોબિંગ, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: ત્રી-સ્ટેટ વેક ફ્લેગ અને `PostQueuedCompletionStatus` વેકઅપ, `WinWake` અમલ.
- `src/ioring.rs`: `IoRing` ડાયનેમિક લોડિંગ, `IoRingBridge`, `IoRingSummary` અને વેઇટ-કમ્પ્લીશન-પેકેટ એસોસિએશન.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock એક્સ્ટેન્ડેડ કૅશ અને એડ્રેસ એન્કોડિંગ.
- `src/tcp.rs`: `TcpDriver` અમલ, `AcceptEx`/`ConnectEx`, વેક્ટર સેન્ડ/રિસિવ, મેનેજ્ડ રિસિવ અને `TransmitFile`.
- `src/udp.rs`: `UdpDriver` અમલ, બેચ સેન્ડ/રિસિવ, USO/URO કંટ્રોલ મેસેજ અને પેકેટ-બાય-પેકેટ ફોલબેક.
- `src/uds.rs`: `UdsDriver` અમલ, લોકલ એડ્રેસ એન્કોડિંગ અને સ્ટાલ પાથ રિક્લેમ.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` અને Overlapped ફાઇલ પ્રિમિટિવ્સ.
- `src/signal.rs`: કન્સોલ ઇવેન્ટ સબ્સ્ક્રિપ્શન અને `WinSignal`.
- `examples/wake_cancel.rs`: ક્રોસ-થ્રેડ વેકઅપ, ઓગ્સિલિયરી ડ્રેઇન, સ્ટેજ સબમિટ અને આઇડલ રિક્લેમ ડેમો.

## ઉપયોગ અને ઇન્ટરફેસ

નીચેનું સંપૂર્ણ ચલાવવામાં આવેલું ઉદાહરણ `examples/wake_cancel.rs` ને અનુરૂપ છે:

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

### બેસિક ડ્રાઇવર અને ક્રોસ-થ્રેડ વેકઅપ

- `WinPlatform` `Platform` અમલ કરે છે, `probe_topo` `WinTopo` પાછું કરે છે, `new_driver` કારન્ટ થ્રેડ સાથે બાંધાયેલો `Rc<WinDriver>` અને ક્રોસ-થ્રેડ પસાર કરી શકાતો `WinWake` બનાવે છે; `WinDriver::new` સમતૂલ્ય રીતે ઉપયોગી છે.
- `WinDriver` `IoDriver` અમલ કરે છે: `flush_submit` પહેલાં ઓગ્સિલિયરી સોર્સ અને સિગ્નલ ડિલિવરી ડ્રેઇન કરે છે, `fs` ચાલુ હોય ત્યારે રિંગ ક્યુ ફ્લશ કરે છે; `submit_wait(None)` કમ્પ્લીશન, વેકઅપ કે સિગ્નલની રાહ જુએ છે, `Some(d)` વૈટ ડ્યુરેશન મર્યાદિત કરે છે, ઝેર ડ્યુરેશન ફક્ત એકવાર નોન-બ્લોકિંગ હારવેસ્ટ કરે છે; `reclaim_idle` આઇડલ સ્લોટ પેજ, ઓરફન પેલોડ અને એક્સપાયર્ડ વીક હૂક રિક્લેમ કરે છે; વધુમાં `has_dirty_reclaim`, `raw_poll_handle` અને `local_wake` પૂર પાડે છે.
- `WinDriver` પોતે `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` અને `nop_with_buf` ધરાવે છે; `net` ચાલુ કર્યા પછી `wsa_ext_query_cnt` ઉપલબ્ધ થાય છે.
- `AuxDrain::drain` વર્તમાન રાઉન્ડમાં પ્રોસેસ થયેલા ઇન્ટ્રીઓની સંખ્યા પાછી કરે છે. `submit_wait` કર્નલમાં પ્રવેશ પહેલાં અને પાછી વળ્યા પછી દરેક વારે રજિસ્ટર કરેલ સોર્સ ડ્રેઇન કરે છે, એટલે કોર થ્રેડ દ્વારા પુશ કરાયેલ ઇન્ટ્રીને ટાઇમરની રાહ જોવાની જરૂર નથી, અન્ય થ્રેડ દ્વારા પુશ કરાયેલ ઇન્ટ્રી વેકઅપ સાથે એકસાથે પહોંચે છે.
- `WinWake` `RemoteWake` અમલ કરે છે, `wake` કોઈ પણ થ્રેડમાંથી કૉલ કરી શકાય. હેન્ડલ બંધ થયા પછી કૉલ નો-ઓપ થાય છે; ટાર્ગેટ લૂપ ચાલુ હોય કે પેન્ડિંગ નોટિફિકેશન હોય ત્યારે ફક્ત શેર્ડ ફ્લેગ વધારાય છે, ટાર્ગેટ આઇડલ હોય ત્યારે જ વેકઅપ રેકોર્ડ પોસ્ટ થાય છે. `post_cnt` વાસ્તવિક કર્નલ-પ્રવેશ કરેલા પોસ્ટની ગણતરી કરે છે.

### ટોપોલોજી પ્રોબિંગ અને ક્લોક

- `WinTopo` `Topology` અમલ કરે છે, પ્રોસેસર કોર, NUMA નોડ અને પ્રોસેસર ગ્રુપ વાંચે છે, પ્રોસેસ-ઉપલબ્ધ ગ્રુપ પ્રમાણે ફિલ્ટર કરે છે, અને નોડ, ફિઝિકલ કોર, નંબરિંગ પ્રમાણે `allowed_cpu_li` સોર્ટ કરે છે. `pin_current` ગ્રુપ એફિનિટી વડે કારન્ટ થ્રેડ બાંધે છે, `pin_verify` ગ્રુપ નંબર અને માસ્ક પાછું વાંચીને વેરિફાય કરે છે.
- `WinClock` `Clock` અમલ કરે છે, `now_ns` અને `mono_now_ns` બંને પરફોર્મન્સ કાઉન્ટર વાંચે છે; ફ્રીક્વન્સી ફક્ત પ્રથમ ક્વેરી વખતે વાંચીને કૅશ થાય છે, કન્વર્ઝન 128-બિટ મધ્યમ મૂલ્ય વાપરે છે જેથી ઓવરફ્લો ટાળાય.
- `platform` મોડ્યૂલ ફક્ત Windows બિલ્ડમાં અસ્તિત્વમાં છે, `IS_NATIVE` સતત સાચું છે.

### જનરલ સોકેટ અને બફર

`net` ફિચર ચાલુ કરવું જરૂરી છે.

- `UnboundSock` કોઈ લૂપને હજી એટ્રિબ્યુટ ન થયેલો ડેસ્ક્રિપ્ટર એન્કેપ્સ્યુલેટ કરે છે, `AsRawSocket` અને `AsSocket` અમલ કરે છે, `domain`, `sock_type` વડે પ્રોટોકોલ ફેમિલી અને ટાઇપ જોઈ શકાય છે, અને ક્રોસ-થ્રેડ વેલ્યૂ-બાય-મૂવિંગ થઈ શકે છે.
- `WinSock` એવો સોકેટ છે જે લૂપ દ્વારા એડોપ્ટ થઈ ગયો છે, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` અને `is_bound` પૂર પાડે છે, `AsRawSocket` અમલ કરે છે; `tcp` ચાલુ કર્યા પછી વધુમાં `AsKtlsFd` અમલ થાય છે. ડિસ્ટ્રક્શન વખતે પહેલાં હેન્ડલના બધા ઓનગોઇંગ ઓપરેશન કેન્સલ થાય છે, પછી ડેસ્ક્રિપ્ટર બંધ થાય છે.
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` અને `mapped_byte_cnt` પૂર પાડે છે; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` પૂર પાડે છે, અને `Deref<[u8]>` તથા `AsRef<[u8]>` અમલ કરે છે.
- `WinDriver` `NetDriver` અમલ કરે છે, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` અને `sock_close` પૂર પાડે છે. બધા સોકેટ ઓવરલેપિંગ, નોન-ઇનહેરિટિંગ રીતે ખોલવામાં આવે છે અને નોન-બ્લોકિંગ સેટ થાય છે; એડોપ્શન વખતે વર્તમાન લૂપ પોર્ટ સાથે બાંધાય છે, અને `SockCfg` પ્રમાણે એડ્રેસ રીયુઝ, `TCP_NODELAY`, સેન્ડ/રિસિવ બફર અને `IPV6_V6ONLY` લાગૂ પડે છે.

### TCP ટ્રાન્સફર

- `tcp` ફિચર ચાલુ કર્યા પછી, `WinDriver` `TcpDriver` અમલ કરે છે: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` અને `tcp_shutdown`.
- `tcp_accept_unbound` `AcceptEx` વડે એક્સિપ્ટ કરે છે, નવો ડેસ્ક્રિપ્ટર પોર્ટ બહાર ખોલવામાં આવે છે, અન્ય કોર પર સ્થાનાંતરિત કરીને પછી એડોપ્ટ કરી શકાય; `tcp_connect` અને `tcp_connect_with` `ConnectEx` વડે કનેક્શન બનાવે છે, પછીનું પ્રથમ પેકેટ હેન્ડશેક સાથે મોકલે છે.
- વેક્ટર સેન્ડ/રિસિવ 16 ઇનલાઇન `WSABUF` સીમા સુધી છે, તેથી વધારે હોય તો હીપ પર ખસેડાય છે; `tcp_send_zc` અને `tcp_send` સમાન છે, ઓવરલેપિંગ સેન્ડ પોતે કોલરની બફર કોપિ કરતું નથી.
- `tcp_recv_managed` ઝેર-બાઇટ `WSARecv` વડે રિડેબલ રાહ જુએ છે, `FIONREAD` વાંચ્યા પછી ડિગ્રેશન પ્રમાણે સૌથી નાના સાઇઝનું પૂલ બ્લોક બુક કરે છે; ડેટા અન્ય રીડર દ્વારા લઈ જાય ત્યારે પૂલ બ્લોક પરત કરીને ફરી રાહ જુએ છે.
- `fs` અને `tcp` એકસાથે ચાલુ હોય ત્યારે, `WinDriver::send_file_handle` અને `SendFileDriver::send_file_raw` `TransmitFile` વડે ચંક્ડ ટ્રાન્સફર કરે છે, એક ચંકમાં વધુમાં વધુ 0x7FFF_FFFE બાઇટ; ફાઇલ વહેલે સમાપ્ત થાય ત્યારે મોકલેલ બાઇટસની સંખ્યા પાછી કરે છે.

### UDP બેચ પ્રોસેસિંગ અને સેગમેન્ટેશન

`udp` ફિચર ચાલુ કરવું જરૂરી છે.

- `WinDriver` `UdpDriver` અમલ કરે છે, સિન્ક્રનસ કન્ફિગરેશન (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), એસિન્ક્રનસ સિંગલ-પેકેટ અને બેચ સેન્ડ/રિસિવ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) અને નોન-બ્લોકિંગ ફાસ્ટ-પાથ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) સામેલ છે.
- એક બેચમાં વધુમાં વધુ 64 ડેટાગ્રામ, સેગમેન્ટેડ સેન્ડમાં વધુમાં વધુ 512 સેગમેન્ટ. `gso_max_seg` `UDP_SEND_MSG_SIZE` વાંચીને પ્રોવાઇડર USO સપોર્ટ કરે છે કે નહીં તે નક્કી કરે છે; સપોર્ટ હોય ત્યારે આખો પેલોડ બજેટ પાછો કરે છે, નહીં તો 1 પાછો કરે છે; સેગમેન્ટેશન અસપોર્ટેડ હોય કે મર્યાદા પારનો એરર પોતાંથી પેકેટ-બાય-પેકેટ સેન્ડ પર રીફોલ્ટ થાય છે.
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` વડે રિસિવ કોએલેસિંગ ચાલુ કરે છે; અસ્પષ્ટ પ્રોવાઇડર આ સેટિંગ નિષ્ફળ ધ્યાનમાં લે છે. રિસિવ મેસેજના કંટ્રોલ બફર લેન્થ અને ઓફસેટ પ્રમાણે ઇન્ટ્રી-બાય-ઇન્ટ્રી વેરિફાઈ થાય છે, ટ્રન્કેશન કે ડેમેજ હોય ત્યારે ડિકોડિંગ બંધ થાય છે.
- `set_tos_ecn` IPv4 માટે `IP_TOS` લખે છે, IPv6 માટે `IPV6_TCLASS` લખે છે; રિસિવર `IP_RECVTOS` કે `IPV6_RECVTCLASS` માંથી જોડાયેલો ટ્રાફિક ક્લાસનો નીચેનો બે બિટ ECN કોડપોઇન્ટ તરીકે લે છે.
- ડેટાગ્રામ સોકેટ એડોપ્શન વખતે `SIO_UDP_CONNRESET = FALSE` વડે ICMP પોર્ટ-અનરિચેબલને પછીના રિસિવમાં `WSAECONNRESET` તરીકે દેખાતા અટકાવે છે; એકસાથે `IP_RECVTOS` ચાલુ કરાય છે, IPv6 માટે વધુમાં `IPV6_RECVTCLASS` અને `IP_RECVTOS` ચાલુ કરાય છે.

### Unix ડોમેઇન સોકેટ

`uds` ફિચર ચાલુ કરવું જરૂરી છે.

- `WinDriver` `UdsDriver` અમલ કરે છે, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` અને `uds_shutdown` પૂર પાડે છે.
- પાથ UTF-8 માં એન્કોડ કરી શકાય તેવો ફાઇલસિસ્ટમ પાથ હોવો જોઈએ; ખાલી પાથ, પ્રથમ બાઇટ NUL એબ્સ્ટ્રેક્ટ નેમ, ઇન્ટરિયર NUL, અને છેલ્લો NUL સહિત `sun_path` માં ન વહેવાય તેવી લંબાઈ – બધું અસ્વીકૃત થાય છે.
- Windows માટે `ConnectEx` નું ટાર્ગેટ સોકેટ પહેલાં લોકલ એડ્રેસ ધરાવતું હોવું જોઈએ, એટલે ક્લાયન્ટ પહેલાં ત્રણ-બાઇટ ખાલી એડ્રેસ બાંધે છે; `AcceptEx` દરેક એક્સિપ્ટમાં બંને પાસાંની સંપૂર્ણ એડ્રેસ સ્ટોરેજ અને દસ્તાવેજમાં માંગેલું બફર સેટ કરે છે.
- `uds_bind` `WSAEADDRINUSE` મુકત્યે એન્ટ્રી ચેક કરે છે: ફક્ત એવો સોકેટ ફાઇલ મટાડવામાં આવે છે જે હજી રિ-રિસોલ્યુશન પોઇન્ટ હોય અને પ્રોબ કનેક્શન `WSAECONNREFUSED` પાછું કરે; પછી ફરી પ્રયત્ન કરાય છે; એક્ટિવ લિસનર, સાદી ફાઇલ, ડિરેક્ટરી અને સિમ્બોલિક લિંક જેવું છે તેમ રહે છે.

### ફાઇલ ઓપરેશન અને ઝેર-કોપી સેન્ડ

`fs` ફિચર ચાલુ કરવું જરૂરી છે.

- `WinFile` `AsRawHandle` અને `Debug` અમલ કરે છે. હેન્ડલ `Rc<OwnedHandle>` માં રખાય છે, દરેક ઓનગોઇંગ ઓપરેશન પોતાનું ક્લોન ધરાવે છે, ફ્યુચર કેન્સલ અને વેલ્યૂ ડિસ્પોસ કર્યા પછી પણ અંતિમ હોલ્ડર દ્વારા બંધ થાય છે.
- `WinDriver` `FsDriver` અમલ કરે છે: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, તથા `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` અને `file_write_at` ઉપલબ્ધ હોય ત્યારે `IoRing` પર સબમિટ થાય છે, એપેન્ડ રાઇટ અને અસપોર્ટેડ ફાઇલ હેન્ડલ Overlapped પર જાય છે; `file_sync` પ્રથમ રિંગ ફ્લશ વાપરે છે, નિષ્ફળતા પછી `FsOffload` પર મોકલે છે; `file_set_len` અને `file_alloc` `SetFileInformationByHandle` ના `FileEndOfFileInfo` અને `FileAllocationInfo` વડે પૂર્ણ થાય છે, પછીનું ફક્ત રિઝર્વિંગ વધારે છે, ઘટાડતું નથી; `file_advise` ડેટા બદલતું નથી, સીધું સફળતા પાછું કરે છે.
- `overlapped_read_at` અને `overlapped_write_at` ફોર્સીબલી કમ્પ્લીશન પોર્ટ પાથ વાપરે છે, જેથી ફોલબેક બ્રાંચને રિંગ-સપોર્ટિંગ કર્નલ પર પિન કરીને વેરિફાઈ કરી શકાય. `fs_offload_pending_cnt` અને `fs_offload_orphan_cnt` અપૂર્ણ અને કેન્સલ-પણ-હારવેસ્ટ-ના-થયેલા ટાસ્કની નિરીક્ષણ કરે છે.
- `FsOffload` પ્રથમ બ્લોકિંગ ફાઇલ કૉલ વખતે શરૂ થાય છે, સિંગલ-થ્રેડ ઓપન, સિંક, લેન્થ-ચેન્જ, પ્રી-એલોકેશન, મેટાડેટા અને ડિરેક્ટરી ઓપરેશન ચલાવે છે; ટાસ્ક ચેનલ દ્વારા પહોંચે છે, કમ્પ્લીશન રિઝલ્ટ અને એક વેકઅપ લૂપમાં પાછું આવે છે, લૂપ સમાપ્ત થવા વખતે પહેલાં ચેનલ બંધ કરવામાં આવે છે પછી થ્રેડ-એન્ડની રાહ જુઓ છે.
- `ioring_info` `Option<IoRingSummary>` પાછું કરે છે, જેમાં `version`, `sq_size`, `cq_size` અને `can_read`, `can_write`, `can_flush`, `can_cancel` વર્તમાન રિંગનું વર્ણન કરે છે; `ioring_sentinel_cnt` અને `ioring_cqe_cnt` વેકઅપ રેકોર્ડ અને કમ્પ્લીશન આઇટમની ગણતરી કરે છે. રિંગ ઉપલબ્ધ ન હોય ત્યારે બધા ઓપરેશન Overlapped ફોલબેક જ રહે છે.

### કન્સોલ સિગ્નલ

`signal` ફિચર ચાલુ કરવું જરૂરી છે.

- `WinSignal` એ કન્સોલ ઇવેન્ટ સબ્સ્ક્રિપ્શન હેન્ડલ છે, `WinDriver` `SignalDriver` અમલ કરે છે: `signal_supported` `SignalSet::SHUTDOWN` પાછું કરે છે, ઇન્ટરરપ્ટ, ઇક્સિટ, ક્લોઝ, લોગઆઉટ અને ટર્મિનેટિંગ કવર કરે છે (`CTRL_CLOSE_EVENT` `SignalKind::Close` પર મેપ થાય છે, `SignalKind::Hangup` ફક્ત Unix વડે પ્રોવાઇડ થાય છે, અહીં અસપોર્ટેડ પાછું કરાય છે); `signal_open` રિક્વેસ્ટેડ સેટ ચેક કરે છે, `signal_next` આગલા ડિલિવરીની રાહ જુએ છે. હેન્ડલ ફક્ત વીક-રિફરેન્સ દ્વારા અનુસંધિત લૂપને ધરાવે છે, લૂપ નષ્ટ થયા પછી કૉલ એરર પાછું કરે છે; અન્ય લૂપના ડ્રાઇવર દ્વારા આ હેન્ડલનો ઉપયોગ અસ્વીકૃત થાય છે, `signal_close` ઐડેમ્પોટન્ટલી સબ્સ્ક્રિપ્શન મુક્ત કરે છે. નવો હેન્ડલ ખોલવા પહેલાં પુર્વ ડિલિવરી હારવેસ્ટ કરાય છે, ઇવેન્ટ તેના પર રિ-પ્લે થતા નથી.

### નોન-Windows ક્રોસ બિલ્ડ

નોન-Windows ટાર્ગેટ પર ડ્રાઇવર, નેટવર્ક, ફાઇલ અને સિગ્નલ મોડ્યૂલ કંપાઇલ થતા નથી, ફક્ત `WinError` અને `From<WinError> for io::Error` એક્સપોર્ટ થાય છે, `platform` મોડ્યૂલ પણ અસ્તિત્વમાં નથી. ઉપરના વર્કસ્પેસ ઓછામાં Linux, macOS જેવા એન્વિરોનમેન્ટમાં ક્રોસ-પ્લેટફોર્મ કંપિલેશન અને ચેક પૂર્ણ કરી શકે છે.
