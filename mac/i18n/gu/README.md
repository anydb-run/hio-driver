# hio_mac

`hio` runtime ની macOS backend, સીધી `kqueue` ની `kevent64` interface પર આધારિત છે; single-core execution loop માટે topology અને service quality management, cross-thread wakeup, socket readiness cache, TCP, UDP, Unix domain sockets, અને on-demand file pool પ્રદાન કરે છે.

macOS માં `eventfd` નથી, અને sockets પર async submit શક્ય નથી. `hio_mac` એક `kqueue` descriptor થી loop દેખભાળ રાખે છે; submit, reap અને wakeup એક જ path પર સંકુચિત થાય છે; regular files ને `kqueue` દ્વારા drive કરી શકાતું નથી, તે on-demand file pool thread પર છોડવામાં આવે છે.

## મુખ્ય વિશેષતાઓ

- સિંગલ ડેસ્ક્રિપ્ટર ઇવેન્ટ લૂપ: સબમિશન, પાવરત અને વોક `kqueue` નો સંયુક્ત ઉપયોગ કરે છે; ફેરફારો 128 એન્ટ્રીના બેચમાં એન્ડકલ પાસે સોંપવામાં આવે છે અને `EV_ERROR` જવાબ વાંચવામાં આવે છે, ઇવેન્ટ બેચની ઉપર મર્યાદા પણ 128 જ છે.
- Edge-triggered readiness: પ્રથમ adopt દરમિયાન `EVFILT_READ` અને `EVFILT_WRITE` (`EV_CLEAR`) stage કરવામાં આવે છે, યમના `submit_wait` round સાથે batch register થાય છે; steady-state I/O માં કોઈ change submit નથી. Handle wrapper shared engine ની `hio_reactor::Sock` માં શેર કરે છે, `Rc<SockReady>` single-core cache સાથે સીધું connection છે, hot path lock-free છે. submit સફળ થયા પછી consumed prefix મુજબ સીધું `set_registered(true)` લખાય છે, `udata` decode કે table lookup નથી; paired filter ની tag overhead change length ની સાથે અસંબંધિત છે. Consumed prefix `change_head` cursor થી વધે છે, tail નું કોઈ move નથી. Prefix paired ની વચ્ચે truncate થાય તો તે pair pending રહે છે અને ફક્ત consumed count બાદ કરવામાં આવે છે; socket release માં ફક્ત તેની changes પર tombstone મૂકાય છે અને અનુરૂપ pending entry દૂર કરવામાં આવે છે, tail ની compression આગળના submit માં એક વાર થાય છે, દરેક socket માટે અન્ય indices નું કોઈ reorder નથી.
- Partitioned lazy release: descriptor borrow કરવામાં હોય તે loop બંધ થાય ત્યારે, release items loop ownership મુજબ queue થાય છે; દરેક round માં ફક્ત પોતાના loop ની group લેવામાં આવે છે, અન્ય loops ની pending release items scan માં સામેલ નથી, disappeared loop ની groups kernel completion પહેલાં આ thread દ્વારા release કરવામાં આવે છે.
- મૂળ પેજ અને એલાઇનમેન્ટ રુબાસ્ત્રતા: `getattrlistbulk` નું બેચ બફર `hio_buf::page_byte()` પ્રમાણે ઉપરની તરફ રાઉન્ડ કરવામાં આવે છે; `F_PREALLOCATE` અંતર `hio_buf::io_align()` (4 KiB થી ઓછું ન હોય તેવું મૂળ પેજ) પ્રમાણે બહારની તરફ રાઉન્ડ કરવામાં આવે છે, હવે 4 KiB ને Apple Silicon નો પેજ સાઈઝ તરીકે ગણવામાં આવતું નથી.
- ક્રોસ-થ્રેડ વોક: `MacWake` શેર થયેલ વોક ફ્લેગ અને રજિસ્ટ્રેશન થયેલ `EVFILT_USER` સાથે રહે છે; લક્ષ્ય લૂપ ચાલુ હોય ત્યારે માત્ર ફ્લેગ ફેરફાર કરવામાં આવે છે, લક્ષ્ય સુપ્નામાં હોય અથવા સુપ્નામાં જવાના હોય ત્યારે જ `NOTE_TRIGGER` દ્વારા કર્નલમાં પ્રવેશ કરવામાં આવે છે.
- Service quality placement: `MacTopo` `hw.perflevel*` માંથી performance cores અને efficiency cores parse કરે છે, placement દરમિયાન `pthread` service quality class સેટ કરે છે, અને Mach cache affinity hints ઉમેરે છે; event loop `QOS_CLASS_USER_INTERACTIVE` લે છે, blocking worker threads `background_worker_init` દ્વારા `QOS_CLASS_UTILITY` લેઈ શકે છે, kernel reject કરે ત્યારે ફક્ત inherited class રાખાય છે; disk pool ની worker class `hio_fsblock` દ્વારા detect કરવામાં આવે છે.
- Optional disk pool: `hio_fsblock::FsPool` પ્રથમ file operation પર start થાય છે, worker threads `QOS_CLASS_USER_INITIATED` માં performance cores પર resident રહે છે, synchronous burst માં cross-cluster wakeup latency ટાળવા માટે; core અને worker threads બે 128-byte aligned SPSC rings દ્વારા communicate કરે છે, ring slots single cache line પર મર્યાદિત છે (`FsOp` ≤ 48 byte, `SubJob` અને `DoneJob` ≤ 64 byte), idle `OpenPath` અને `IovSet` boxes pool માં reuse થાય છે.
- સિંક્રોનસ ડિસ્ટ્રક્શન: `MacFile` અને `MacSock` નું `Drop` ડિફૉલ્ટ `file_drop` / `sock_drop` દ્વારા કોલિંગ થ્રેડ પર સીધું ડિસ્ક્રિપ્ટર અને રેડીનિસ રજિસ્ટ્રેશન ફ્રી કરે છે, કોઈ ટાસ્ક એલોકેટ કરતું નથી, ને લૂપ ચાલે છે એના પર નિર્ભર પણ નથી.
- લંબચોરસ ફીચર સ્લાઈસ: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` દરેક સ્વતંત્રપણે ગેટ કરે છે, જરૂર મુજબ અનુરૂપ પ્રિમિટિવ્સનું સમાવેશ થાય છે.

## ફીચર ગેટિંગ

- મૂળભૂત ખાલી ફીચર: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (સાથે `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab` સક્રિય થાય છે): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` શેર કરેલ તૈયારી ટેબલ
- `tcp` (સાથે `net`, `hio_posix/tcp`, `hio_reactor/tcp` સક્રિય થાય છે): `TcpDriver` અમલ, `connectx` કન્નેક્શન બનાવવું, વેક્ટર આપ-લે, `kevent64_s::data` સૂચન મુજબ મેનેજ્ડ રિસીવ
- `idle` (સાથે `tcp`, `hio_posix/idle`, `hio_slab/idle` સક્રિય થાય છે): `IdlePoll`, ખાલી સમયે બેચ મોનિટરિંગ માટે વપરાતો ખાનગી એક-વારનો `kqueue` પોલર
- `udp` (સાથે `net`, `hio_posix/udp`, `hio_reactor/udp` સક્રિય થાય છે): `UdpDriver` અમલ, બેચ આપ-લે, ECN આપ-લે, કનેક્ટેડ સોકેટ ગંતવ્ય સામંચકી
- `uds` (સાથે `net`, `hio_posix/uds`, `hio_reactor/uds` સક્રિય થાય છે): `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` ઘણા હેન્ડલ્સનું એટોમિક વહન)
- `fs` (સાથે `hio_fsblock`, `hio_posix/fs` સક્રિય થાય છે): `MacFile`, `hio_fsblock` ના `FsOp`/`FsPool`, સંપૂર્ણ async ફાઇલ અને `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (સાથે `hio_posix/fs`, `hio_fsblock` અને `hio_slab` સક્રિય થાય છે): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/પાઇપ) અને `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); ડાયરેક્ટરી અને માઉન્ટ ટેબલ સ્કેનિંગ બંને ડિસ્ક પૂલ પર અમલ થાય છે
- `shm` (સાથે `hio_posix/shm` સક્રિય થાય છે): `ShmDriver` અને `MacShm` (`shm_open` + `mmap`)
- `proc` (સાથે `hio_posix/proc` ખોલે): `ProcSpawnDriver` (`posix_spawnp` વ્હાઇટલિસ્ટ વારસો, `Suspend`/`Resume`/`Kill`)
- `tty` (સાથે `hio_posix/tty` ખોલે): `TtyDriver` અને `MacRawGuard`
- `signal` (સાથે `hio_posix/signal`, `parking_lot`, `hio_slab` ખોલે): `SignalDriver` અને `MacSignal` (`EVFILT_SIGNAL`)

જ્યારે `fs` અને `tcp` એકસાથે ખૂલે છે, ત્યારે `MacDriver` વધુમાં `SendFileHost` અને `SendFileDriver` અમલમાં મૂકે છે, Darwin `sendfile` દ્વારા ફાઇલ શ્રેણીને સોકેટમાં મોકલે છે.

## ફાઇલ લેઆઉટ

- `src/lib.rs`: મોડ્યુલ આયોજન, ફીચર ગેટિંગ અને crate રૂટનું પબ્લિક એક્સપોર્ટ.
- `src/tune.rs`: platform-agnostic pure derivation: service quality class mapping, wait timeout tick rounding, `io_align` range rounding અને probe fallback, non-Darwin host પર unit test કરી શકાય.
- `src/topo.rs`: `MacTopo` topology parsing અને service quality placement, base page અને low power probing, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: શેર થયેલ વોક ફ્લેગ અને `EVFILT_USER` વોક ઇમ્પલેમેન્ટેશન `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` અને `kevent64` ઇવેન્ટ લૂપ, શેર્ડ રેડી સ્ટેટ `ReactorInner`; સ્ટેજિંગ લિસ્ટ `change_head` કર્સર અને ટોમ્બસ્ટોન માર્કરનો ઉપયોગ કરીને દરેક સોકેટના ખસેડવાને દૂર કરે છે, `compact_dead_change` આગલી વખત સબમિટ કરતી વખતે એક વખત કોમ્પેક્ટ કરે છે, રિલીઝ અને રાઇટ ઇન્ટરેસ્ટ ફેરફારો `hio_slab::DeferQueue` માં પ્રવેશે છે, સહાયક ડ્રેનેજ નોંધણી `hio_posix::aux` નો પુનઃઉપયોગ કરે છે.
- `src/watch.rs`: ડિરેક્ટરી, પ્રોસેસ એક્ઝિટ અને બેર ડિસ્ક્રિપ્ટર મોનિટરિંગ માટે `WatchDriver` અમલીકરણ; સ્લોટ ટેબલ `hio_slab::GenSlab` નો પુનઃઉપયોગ કરે છે, મોનિટરિંગ ટોકન ઉચ્ચ બિટમાં watch ચિહ્ન રાખે છે, બંધ હેન્ડલ `DeferQueue` વિલંબ કતારમાં પ્રવેશે છે.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` implementation, અને `NetDriver` / `NetStdDriver` shared engine તરફ forwarding.
- `src/tcp.rs`: `TcpDriver` ફોરવર્ડિંગ, `connectx` કનેક્શન સ્થાપન, `SendFileHost` અમલીકરણ (એક વખત `sendfile`, મર્યાદા `u64::MAX`) અને `StreamVecHost` નું `writev` સ્કેટર-ગેધર મોકલવું.
- `src/udp.rs`: `UdpDriver` forwarding અને `UdpBatchHost` ની `recvmsg_x`/`sendmsg_x` batching અને per-packet fallback.
- `src/uds.rs`: `UdsDriver` forwarding; Unix domain addresses, binding અને stale path recycling shared engine અને `hio_posix::uds` દ્વારા પ્રદાન થાય છે.
- `src/fs.rs`: opaque `MacFile` handle, `FsBlockHost` binding, `FsDriver` અને `SendFileDriver` forwarding; `file_alloc` disk pool કડવાઈ પહેલા range ને `io_align` પર round up કરે છે, disk pool અને generic file operations `hio_fsblock` માંથી, POSIX file utilities `hio_posix` માંથી.
- `src/fs_bulk.rs`: `FsBulkDirDriver` ની `getattrlistbulk` batch scan અને volume info reading; batch buffer base page પર round up થાય છે.
- `src/fs_ext.rs`: `FsExtDriver` નું સ્કેટર-ગેધર વાંચન-લેખન, રેન્જ લોક, લિંક અને ટાઇમસ્ટેમ્પ.
- `src/net_ext.rs`: `NetExtDriver` નું સોકેટ ટ્યુનિંગ, નોન-કન્ઝ્યુમિંગ પીક અને સ્કેટર-ગેધર ડેટાગ્રામ.
- `src/uds_pass.rs`: `SCM_RIGHTS` બહુ-હેન્ડલ ટ્રાન્સફર અને `MAX_PASS_FD`.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` માઉન્ટ ટેબલ સ્નેપશોટ અને ડિફરન્સ મર્જ (`hio_trait::diff_mount_li` નો પુનઃઉપયોગ, બાકી અને કુલ ક્ષમતાના ફેરફારોને રીમાઉન્ટ તરીકે ગણવામાં આવતા નથી); હેન્ડલ સ્લોટ `hio_slab::GenSlab` નો પુનઃઉપયોગ કરે છે, બ્લોક સાઇઝ, કુલ ક્ષમતા અને ઉપલબ્ધ ક્ષમતા સીધા `statfs` માંથી લેવામાં આવે છે; ફિલ્ટર પ્રથમ સ્નેપશોટ પહેલાં નોંધાય છે, સ્નેપશોટ અને `pathconf` બંને ડિસ્ક પૂલ પર ચલાવવામાં આવે છે.
- `tests/unit/`માં `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` અને `tcp.rs` ક્રમશઃ સ્ટેજ્ડ કમિટ, રેડી ટેબલ, પ્લેટફોર્મ ડિટેક્શન, સિગ્નલ અક્નોલેજમેન્ટ, વિલંબિત રિલીઝ અને ક્લોઝ હેન્ડલના ટાર્ગેટ રિઝોલ્યુશનને આવરી લે છે; `tests/net_ready.rs` જેવા ઇન્ટિગ્રેશન ટેસ્ટ `tests/` રૂટ ડિરેક્ટરીમાં આવેલા છે.
- `examples/wake_cancel.rs`: ક્રોસ-થ્રેડ વોક, ઑએક્સ ડ્રેન, સ્ટેજિંગ સબમિશન અને આઇડલ રીકોવરી ડેમો.

## ઉપયોગ અને ઇન્ટરફેસ

નીચેનું સંપૂર્ણ ચલાવી શકાય તેવું ઉદાહરણ [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs)ને અનુરૂપ છે:

```rust
//! Single macOS event loop પર cross-thread wakeup, auxiliary drain અને staged submit.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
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

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Demo માં sender ને run કરવાની મંજૂરી મૂકતો સમય.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Sender ની બે wakeups વચ્ચેનું અંતર.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Demo સમાપ્ત કરતું ટૂંકું wait upper bound.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Producer દરેક wakeup પર push કરતી entries ની સંખ્યા.
  const ITEM_CNT: usize = 3;

  /// Loop દરેક wait ની આગળ-પાછળ drain કરતું auxiliary source.
  struct DrainHook {
    /// Producer દ્વારા push થઈ ચૂકી પણ loop દ્વારા હજી release નથી થયેલી entries ની સંખ્યા.
    pending: Arc<AtomicUsize>,
    /// આ hook loop lifetime દરમિયાન release કરતી entries ની સંખ્યા.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Demo run કરો.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS thread id pin ન કરી શકે, placement માં ચોક્કસ core ની service quality class request કરવામાં આવે છે,
    // અને તેની પાસે Mach cache affinity hints ઉમેરવામાં આવે છે.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Loop ફક્ત weak reference રાખે છે, source પોતાનું lifecycle પોતે manage કરે છે.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Regular OS threads loop ને hold નથી કરતા, તેથી ફક્ત wakeup count વધારે છે,
    // અને auxiliary drain માં work push કરે છે.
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

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // Loop idle પર reset થાય એ પહેલાં આવતી wakeups, ફક્ત યમના round ને kernel event વિનાનું
    // non-blocking scan બનાવે છે, તેથી sender સતત wakeup કરે છે, જ્યાં સુધી real wakeup event reap ન થાય.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // Base build કોઈ kernel change stage નથી કરતું, તેથી flush કંઈ submit નથી કરતું.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Bounded wait પૂર્ણ ન થાય તો પણ timer expiry પર return થાય છે.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclaim drain થઈ ચૂકેલા burst માંથી ખાલી થયેલા buffers release કરે છે.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### બેઝિક ડ્રાઇવર અને ક્રોસ-થ્રેડ વોક

- `MacPlatform` `Platform` implement કરે છે, `probe_topo` `MacTopo` return કરે છે, `new_driver` current thread ની binding `Rc<MacDriver>` અને cross-thread passable `MacWake` create કરે છે, અને best-effort current thread ને `QOS_CLASS_USER_INTERACTIVE` સેટ કરે છે. `MacDriver::new` equivalent રૂપે ઉપયોગી છે; `new_with_tick` wait tick સીધો accept કરે છે.
- `MacDriver` `IoDriver` implement કરે છે, `flush_submit`, `submit_wait`, `reclaim_idle` અને `local_wake` પ્રદાન કરે છે. `submit_wait(None)` completion, wakeup કે signal સુધી wait કરે છે, `Some(d)` wait duration મર્યાદિત કરે છે; tick install થયા પછી non-zero wait તે tick પર round up થાય છે, tick install ન થયું હોય કે zero wait હોય તો original duration રહે છે, `i32::MAX` seconds થી વધુ timeout truncate થાય છે.
- `MacDriver` ની વધુ `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` અને `register_aux_drain` છે. `net` enable થયેલે `ready_live_cnt`, `ready_seg_cnt`; `fs` enable થયેલે `fs_pool_started` અને `fs_pool` પ્રદાન થાય છે.
- `AuxDrain::drain` આ સાઉથના પ્રોસેસ કરાયેલ એન્ટ્રીઓની સંખ્યા પાછી આપે છે. `submit_wait` સુપ્ના પહેલા અને પાછા ફર્યા પછી એક વાર રજિસ્ટ્રેશન થયેલ સ્થાનો ડ્રેન કરે છે, જેથી કોર થ્રેડ દ્વારા થયેલ એન્ટ્રીઓને ટાઇમરની જરૂર પડતી નથી, બીજા થ્રેડ દ્વારા થયેલ એન્ટ્રીઓ વોક સાથે આવે છે.
- `MacWake` `RemoteWake` ઇમ્પલેમેન્ટ કરે છે, `wake` કોઈપણ થ્રેડમાં કરી શકાય છે. હેન્ડલ બંધ થયા પછી કોલ શૂન્ય ઓપરેશનમાં ફેરવાય છે; લક્ષ્ય લૂપ ચાલુ હોય ત્યારે માત્ર શેર ફ્લેગ સેટ કરવામાં આવે છે, લક્ષ્ય આઇડલ હોય ત્યારે જ `EVFILT_USER` ટ્રિગર કરવામાં આવે છે.

### ટોપોલોજી પ્રોબિંગ અને ક્લોક

- `MacTopo` `Topology` ઇમ્પલેમેન્ટ કરે છે, `hw.nperflevels` અને `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` વાંચે છે, સ્તર ઝેરોને પરફોર્મન્સ કોર અને બાકીને ઇફિશેન્સી કોર તરીકે લેબલ કરે છે; આ ટ્રી અભાવ હોય ત્યારે `hw.logicalcpu`, `hw.ncpu` અને `hw.physicalcpu` તરફ પાછા ફરે છે.
- `pin_current` કોર પ્રકાર અનુસાર `QOS_CLASS_USER_INTERACTIVE` અથવા `QOS_CLASS_UTILITY` સેટ કરે છે, અને `thread_affinity_policy` દ્વારા કેશ એફિનિટી ટેગ લખે છે; `pin_verify` એફિનિટી પોલિસી પાછી વાંચે છે, કર્નલ ક્વેરી સપોર્ટ ન કરે ત્યારે વર્તમાન થ્રેડના સર્વિસ ક્વોલિટી ટિપ્સનો ઉપયોગ કરે છે.
- `probe_page_byte` પ્રથમ `hw.pagesize` read કરે છે, fail પર `hio_buf::page_byte()` પર fallback, પછી 4 KiB; `probe_low_power` ફક્ત `HIO_LOW_POWER` read કરે છે, missing કે `0` હોય તો `false`, probing failure પર busy polling ચાલુ નથી થાય.
- `profile_env` base page, low power અને preset ને `ProfileEnv` માં combine કરે છે; macOS માં NUMA અને cgroup નથી, બંને off રહે છે.
- `background_worker_init` સીધો `hio_exec::BlockingCfg::with_worker_init` માં pass થઈ શકે છે; `MacDriver` creation દરમિયાન same primitive થી current thread interactive class માં સેટ થાય છે. બંને `pthread_set_qos_class_np` થી current thread સેટ કરે છે, fail પર inherited class રાખવામાં આવે છે.
- `MacClock` `Clock` ઇમ્પલેમેન્ટ કરે છે, `now_ns` અને `mono_now_ns` બંને `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` વાંચે છે. આ ક્લોક commpage દ્વારા પ્રદાન થાય છે, સેમ્પલિંગ સિસ્ટમ કોલમાં જતું નથી, અને પ્રોસેસ લાઇફટાઇમ દરમિયાન મોનોટોનિક રહે છે.
- `platform` મોડ્યુલ માત્ર macOS બનાવ પર જ હાજર રહે છે, `IS_NATIVE` સતત સાચું રહે છે.

### હાર્ડવેર-અનુકૂલી સ્તરો

- Page size `hw.pagesize` પર આધારિત છે, `io_align` `max(4 KiB, page_byte)` લે છે; Apple Silicon ની 16 KiB page એ direct I/O buffers અને pre-allocation ranges બંને પર constraint મૂકે છે.
- Event loop default caller ની exact wait retain કરે છે; `new_with_tick` માં non-zero tick pass થાય ત્યારે bounded timeout તે tick પર round up થાય છે, zero timeout ફક્ત એક non-blocking scan કરે છે.
- P/E cores `hw.perflevel*` થી decide થાય છે, missing હોય ત્યારે બધા performance core તરીકે fallback થાય છે; event loop interactive class લે છે, blocking threads utility class install કરી શકે છે, setting runtime માં safe fail થઈ શકે છે, existing core binding ધરાવતા threads પોતાનો core class retain કરે છે.
- Low power starter દ્વારા `HIO_LOW_POWER` થી declare થાય છે (non-empty અને `0` નથી તો on); set થયા પછી runtime `Interrupt` enforce કરે છે અને NAPI off કરે છે, macOS backend પોતે battery status guess નથી કરતું.

### સામાન્ય સોકેટ અને બફર

`net` ફીચર શરૂ કરવું પડે.

- `UnboundSock` હજી કોઈ લૂપને સોંપવામાં ન આવેલ ડેસ્ક્રિપ્ટરને એન્કાસલેટ કરે છે, `AsRawFd` અને `AsFd` ઇમ્પલેમેન્ટ કરે છે, `domain`, `sock_type` વાપરીને પ્રોટોકોલ ફેમલી અને પ્રકાર જોઈ શકાય છે, અને કોર વચ્ચે વેલ્યુ દ્રષ્ટિએ માઇગ્રેશન કરી શકાય છે.
- `MacSock` એક લૂપ દ્વારા ગ્રહણ થયેલ સોકેટ છે, `raw_fd`, `domain`, `sock_type` અને `AsRawFd` પ્રદાન કરે છે. આ પ્રકાર થ્રેડ પાર નથી કરી શકાતો, ડીસ્ટ્રક્શન પર રેડી સ્લોટ પાછો આપવામાં આવે છે.
- `MacBufPool` અને `MacManagedBuf` ક્રમશઃ `hio_buf::ManagedBufPool` અને `ManagedBuf`ના ટાઇપ એલિયાસ છે અને અન્ય બેકએન્ડ સાથે સમાન અમલીકરણ શેર કરે છે. પૂલ `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` અને `mapped_byte_cnt` પૂરા પાડે છે; બફર `len`, `cap`, `is_empty`, `class`, `as_slice` પૂરા પાડે છે અને `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` તથા `SetLen` અમલીકૃત કરે છે.
- `MacDriver` `NetDriver`ને અમલીકૃત કરે છે અને `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` તથા ડિફૉલ્ટ `sock_drop` પૂરા પાડે છે. નવા ડિસ્ક્રિપ્ટરને એકરૂપ રીતે નોન-બ્લોકિંગ, `FD_CLOEXEC` અને `SO_NOSIGPIPE` તરીકે સેટ કરવામાં આવે છે અને `SockCfg` અનુસાર એડ્રેસ રીયુઝ, `TCP_NODELAY`, ટ્રાન્સમિટ/રિસીવ બફર તથા `IPV6_V6ONLY` લાગુ કરવામાં આવે છે. વધુમાં `suspend_sock` અને `resume_sock` પણ છે: નિષ્ક્રિય થઈને પાર્ક થાય ત્યારે મુખ્ય લૂપનો ફિલ્ટર જ દૂર કરવામાં આવે છે અને હેન્ડલ તથા રેડી સ્લોટ જાળવી રાખવામાં આવે છે; અનપાર્ક કરતી વખતે યથાસ્થાને ફરી જોડવામાં આવે છે, ફરી અડોપ્ટ થતું નથી અને રેડી સ્થિતિ ફાળવવામાં આવતી નથી.
- એડ્રેસ એન્કોડિંગ `sin_len` અથવા `sin6_len` માં લખે છે; ડિકોડિંગ દરમિયાન પ્રથમ એડ્રેસ ફેમલી અને સંબંધિત વેરિયેન્ટને કવર કરવા માટે લંબાઈ પૂરતી છે કે નહીં તે ચકાસે છે, પછી ફીલ્ડ વાંચે છે.

### TCP ટ્રાન્સપોર્ટ અને ફાઇલ સેન્ડિંગ

- `tcp` ફીચર શરૂ કર્યા પછી, `MacDriver` `TcpDriver` ઇમ્પલેમેન્ટ કરે છે: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` અને `tcp_shutdown`.
- `tcp_connect_with` `connectx`ને કૉલ કરીને પ્રથમ પેકેટ SYN સાથે મોકલે છે; કર્નેલ દ્વારા નકારવામાં આવે ત્યારે તે ત્રુટિ સીધી ઉપર ફેંકવામાં આવે છે, સામાન્ય `connect` રીટ્રાય દ્વારા મૂળ કારણને ઓવરરાઇટ કરવામાં આવતું નથી. એસિંક્રોનસ કનેક્શન સ્થાપિત થયા પછી `SO_ERROR` દ્વારા સફળતા અને નકારને અલગ પાડવામાં આવે છે.
- વેક્ટર રિસેવ/સેન્ડ `readv` અને `writev` વાપરે છે; 16 થી ઓછા `iovec` સ્ટેક પર રમાય છે, વધુ પડે ત્યારે હેપમાં લઈ જવામાં આવે છે અને `IOV_MAX` દ્વારા મર્યાદિત થાય છે. `tcp_send_zc` પાસે Darwin પર ઝેરો-કોપી પથ નથી, જે `tcp_send` જેવું જ છે.
- `tcp_recv_managed` રેડી ઇવેન્ટમાં સાથે આવેલ બાઇટ ટિપ્સ વાંચે છે, જરૂર પડે ત્યારે `FIONREAD` અને એક `MSG_PEEK` વાપરીને ફરીથી ચકાસે છે, પછી ટિપ્સ અનુસાર મિનિમમ સાઈઝનો પૂલ બ્લોક ઉપાડે છે; ટિપ્સ નકામી જઈને રહે ત્યારે પૂલ બ્લોક પાછો આપીને ફરીથી સુપ્નામાં જાય છે.
- `fs` અને `tcp` બંને સક્રિય હોય ત્યારે `MacDriver::send_file_fd` કાચી ડિસ્ક્રિપ્ટર એન્ટ્રીપોઇન્ટ જાળવી રાખે છે અને આંતરિક રીતે સામાન્ય `send_file_range` શેલેટન ફોરવર્ડ કરે છે; `SendFileDriver::send_file_raw` ફાઇલ હેન્ડલને ડિસ્ક્રિપ્ટરમાં રિઝોલ્વ કર્યા પછી સમાન એન્ટ્રીપોઇન્ટનો ઉપયોગ કરે છે. ચકાસણી, વ્રાઇટેબલ બિટનું પીછેહઠ અને ત્રુટિનું વર્ગીકરણ hio_reactorમાં થાય છે, આ ક્રેટ માત્ર એક વખત `sendfile` કરે છે: એક જ વખતે બાકી રહેલી રાશિ સોંપે છે (`SendFileHost::TRANSFER_MAX` એ `u64::MAX` છે), Darwin `EAGAIN` અથવા સિગ્નલ ઇન્ટરપ્શન સમયે પણ આગળ વધેલા બાઇટ્સની સંખ્યા પાછી લખે છે, અને તે સંખ્યાને આ પગલાના પ્રગતિ-મૂલ્ય તરીકે શેલેટનને સોંપવામાં આવે છે.
- શૂન્ય લંબાઇ ક્લિપ કરાવતા પહેલાં `Ok(0)` પાછું આપે છે: `sendfile` તેને ફાઇલના અંત સુધી મોકલવા તરીકે અર્થઘટન કરે છે. લંબાઇ શૂન્યથી વધુ હોય ત્યારે, ઓફસેટ `off_t` ની મર્યાદાથી વધુ હોય તો `InvalidInput` વાપસાય છે; ડોમેઇન `off_t::MAX` પર કટ કરવામાં આવે છે, ઋણ ઓફસેટ તરફ રેપઆરાઉંદ થતું નથી; દરેક રાહ પછી ટાર્ગેટ ડિસ્ક્રિપ્ટર ફરીથી પાર્સ કરવામાં આવે છે, બંધ કરેલું હેન્ડલ કર્નલ કોલ પહેલાં `EBADF` પાછું આપે છે.

### UDP બેચ પ્રોસેસિંગ અને ECN

`udp` ફીચર શરૂ કરવું પડે.

- `MacDriver` એ `UdpDriver` પ્રતિરૂપ કરે છે, જેમાં સિંક્રોનસ કન્ફિગરેશન (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), એસિંક સિંગલ-પેકેટ અને બેચ મોકલ/રિસીવ (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) અને નોન-બ્લોકિંગ ફાસ્ટ પેથ (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) સામેલ છે.
- બેચની નીચલ મર્યાદા બેચ ક્ષમતા દ્વારા નક્કી થાય છે. `recvmsg_x` અને `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` દ્વારા તેમના અંગભૂત લૂપ થ્રેડમાં પ્રથમ વપરાશ સમયે એકવાર પાર્સ કરાય છે અને થ્રેડ-લોકલ યુનિટમાં કેશ કરાય છે, એમ બેચ એન્ટ્રી પોઇન્ટે આટમિક વેલ્યુ વાંચતું નથી; સિમ્બોલ ગાયબ હોય અથવા `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` વાપસાય ત્યારે પેકેટ-બાય-પેકેટ ફોલબેક `recvmsg` અને `sendmsg` પર થાય છે. ડિબગ બિલ્ડમાં `HIO_MAC_UDP_NO_MSG_X` સેટ કરવાથી ફોલબેક પેથ ફોર્સ કરી શકાય છે, વેલ્યુ અને સિમ્બોલ એકસાથે લૂપ થ્રેડ દ્વારા એકવાર વાંચાય છે.
- `udp_send_connected` અને `try_send_connected` કનેક્ટેડ સોકેટ પર ડેસ્ટિનેશન એડ્રેસ છોડી દે છે, જેથી XNU એ `EISCONN` થી એક્સ્પ્લિસિટ એડ્રેસ રિજેક્ટ કરે તેનું સ્પષ્ટરૂપે ટાળે છે; `udp_recv_connected` અને `try_recv_connected` સોર્સ એડ્રેસ છોડી દે છે અને ફક્ત બાઇટ કાઉન્ટ પાછું આપે છે, કર્નલના કનેક્ટેડ સેમંટિક્સ સાથે સુસંગત.
- `MsghdrX` XNU ના `struct msghdr_x` અનુસાર ડેક્લેર કરવામાં આવે છે, કોમ્પાઇલ-ટાઇમ એસર્ટ પબ્લિક `msghdr` ના દરેક ફીલ્ડ આફ્સેટ અને સંપૂર્ણ સાઈઝ, એલાઇનમેન્ટને આ સ્ટ્રક્ચર પર નિર્ભેદ કરે છે.
- રિસેવિંગ સાઇડ `IP_RECVTOS` અથવા `IPV6_RECVTCLASS` દ્વારા દરેક પેકેટની ટ્રાફિક ક્લાસ વાંચે છે, બે નીચા બિટ ECN કોડપોઇન્ટ તરીકે લે છે; `set_tos_ecn` અલગઅલગ `IP_TOS` અને `IPV6_TCLASS` માં લખે છે.
- કનેક્ટેડ સોકેટના બેચ સેન્ડિંગમાં પ્રથમ `getpeername` દ્વારા પેર સાઇડ વાંચીને પેકેટ દ્રષ્ટિએ ચકાસણી કરે છે, મેળ ન ખાય ત્યારે `EISCONN` જાહેર કરે છે, `sendmsg_x` કનેક્શન ફાસ્ટ પથ પર લક્ષ્ય એડ્રેસને સતત અવગણી દે તે ટાળે છે.
- `set_gro` વિનંત સ્વીકારે છે પણ સંયુક્તિ કરતું નથી, `gso_max_seg` 1 પાછી આપે છે; `udp_send_gso` દરેક સેગમેન્ટને સ્વતંત્ર ડેટાગ્રામ તરીકે બેચ કોલ પાસે સોંપે છે.

### Unix ડોમેન સોકેટ

`uds` ફીચર શરૂ કરવું પડે.

- `MacDriver` `UdsDriver` ઇમ્પલેમેન્ટ કરે છે, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` અને `uds_shutdown` પ્રદાન કરે છે.
- પાથ ખાલી ન હોય તેવો ફાઇલ સિસ્ટમ પાથ હોવો જોઈએ: પ્રથમ બાઇટ NUL હોય તેવું એબ્સ્ટ્રાક્ટ નામ નકારવામાં આવે છે, આંતરિક NUL અને પાથ સાથે અંતિમ NUL `sun_path` માં ન અનુકૂળાય તેવી લંબાઈ પણ ભૂલ જાહેર કરે છે; એન્કોડિંગ દરમિયાન `sun_len` માં લખવામાં આવે છે, લંબાઈ એડ્રેસ ફેમલી, પાથ અને અંતિમ NUL ને કવર કરે છે.
- `uds_bind` `EADDRINUSE` આવે ત્યારે પ્રથમ ડેટાગ્રામ પ્રોબ દ્વારા આ પાથને જોડે છે: જે એણી સોકેટ ફાઇલ હોય અને `ECONNREFUSED` પાછો આપતી સ્ટેલ એન્ટ્રી જ દૂર કરીને ફરીથી કોસવામાં આવે છે, સક્રિય લિસનર, સામાન્ય ફાઇલ, ડિરેક્ટરી અને સાયમ્બોલિક લિંક પોતાના સ્વરૂપે રહે છે.

### હેન્ડલનું ડિફર્ડ રિલીઝ

- ડાયરેક્ટરી વૉચ અને માઉન્ટ વૉચના હેન્ડલ્સ લૂપ સ્ટેટ ઉધાર લેવાત્યો ત્યારે ડિસ્ટ્રક્ટ થાય છે, જે સ્લોટ અને ડિસ્ક્રિપ્ટર થ્રેડ-લોકલ `hio_slab::DeferQueue` ડિફર ક્યુને સોંપે છે, આગલા `submit_wait` રાઉન્ડમાં બંધ કરે છે; ડિસ્ક્રિપ્ટર `EV_DELETE` પૂર્ણ થાય તે સુધી ખુલ્લું રહે છે, જેથી એ જ ડિસ્ક્રિપ્ટર સિમ્બોલ રીયુઝ કરતું નવું વૉચ રિમૂવ થતું નથી.
- `MacSignal` લૂપ સ્ટેટ ઉધાર લેવાત્યો ત્યારે ડિસ્ટ્રક્ટ થાય છે, સ્લોટ અને જનરેશન માર્કર થ્રેડ-લોકલ ડિફર ક્યુમાં push કરે છે, આગલા `submit_wait` રાઉન્ડમાં સ્લોટ રિલીઝ, `EV_DELETE` અને પ્રોસેસ-લેવેલ arm કાઉન્ટ ડિક્રિમિન્ટ પૂર્ણ કરે છે; લૂપ બંધ થત્યો ત્યારે જ આ લૂપમાં બચેલા ક્યુ આઇટમ્સ નિકાલ કરવામાં આવે છે, કારણ કે શટડાઉન એ સમાયુક્ત રીતે રિલીઝ કરી ચૂક્યું છે.
- Socket release queue empty હોય ત્યારે weak reference downgrade અને owner comparison skip થાય છે, idle rounds માં આ overhead નથી.
- `MacDirWatch` માત્ર ડિરેક્ટરી-સ્તરની ડર્ટી ઘટનાઓ જ ઉત્પન્ન કરે છે (`name` ખાલી હોય છે, શૂન્ય હીપ એલોકેશન થાય છે); કોલર `FsBulkDirDriver` સાથે સહકાર આપીને ફરીથી સ્કેન કરે છે; XNUના `EVFILT_VNODE`માં સબફાઇલના નામ મળતા નથી, તેથી હેન્ડલ પાથ સંગ્રહિત કરતું નથી અને સ્નેપશોટની સ્થિતિ પણ સાથે લાવતું નથી. માત્ર `RENAME`ની સબ્સ્ક્રિપ્શન લેતી વખતે ડિરેક્ટરીની `NOTE_WRITE`ની પણ સબ્સ્ક્રિપ્શન લેવામાં આવે છે; પરિણામે ડિરેક્ટરીની અંદરની એન્ટ્રીનું નામ બદલાતાં ખાલી નામવાળી એક `RenameTo` ફરી-સ્કેન સૂચના ઉત્પન્ન થાય છે.
- માઉન્ટ ટેબલનો `getfsstat` અને દરેક માઉન્ટ પોઇન્ટનો `pathconf` બંને `MacDriver::fs_pool`ને સોંપાઈ જાય છે; નેટવર્ક માઉન્ટ અથવા સ્લીપ કરેલા બાહ્ય વોલ્યુમ પરના બ્લોકિંગ કૉલ્સ ઇવેન્ટ લૂપ થ્રેડને અટકાવતા નથી.
- માઉન્ટ લિસનિંગ `mount_watch_open`માં પહેલાં `EVFILT_FS` રજિસ્ટર કરે છે; પહેલી વારના `mount_watch_next`માં માત્ર બેઝલાઇન સ્થાપિત થાય છે; ત્યાર પછીના દરેક રાઉન્ડમાં પહેલાં `dirty` સાફ કરવામાં આવે છે, પછી નવું સ્નેપશોટ લઈને તફાવતનું સંયોજન કરવામાં આવે છે, અને કોઈ ફેરફાર ન હોય ત્યારે જ પેન્ડ કરવામાં આવે છે. સ્નેપશોટ દરમિયાન આવતી સૂચનાઓ આગામી રાઉન્ડને તરત જ જગાડે છે, તેમને દબાવી દેવામાં આવતી નથી. એક જ હેન્ડલ પરની સમકાલીન પ્રતીક્ષાઓ સબમિશનના ક્રમ મુજબ સ્નેપશોટ નંબર મેળવે છે; અપડેટ કરાયેલા સ્નેપશોટ પછી પુનઃસ્થાપિત થતા જૂના સ્નેપશોટ ફેંકી દેવામાં આવે છે અને બેઝલાઇન પાછી ઘટાડવામાં આવતી નથી.
- ડિરેક્ટરી પ્રતીક્ષાઓ પ્રતીક્ષા ટોકન અનુસાર wakerને રજિસ્ટર કરે છે: પહેલી પ્રતીક્ષા ઇનલાઇન રહે છે અને સ્પર્ધા ઊભી થાય ત્યારે જ નિષ્ક્રિય રીતે `GenSlab<Waker>`નો ઉપયોગ થાય છે; રદ કરતી વખતે માત્ર પોતાની રજિસ્ટ્રેશન દૂર કરવામાં આવે છે, જ્યારે ઘટના જગાવે ત્યારે બધી જીવિત પ્રતીક્ષાઓ જગાડાય છે અને `pending` હજી પણ માત્ર એક જ પ્રતીક્ષાકર્તા દ્વારા લેવામાં આવે છે; માઉન્ટ પ્રતીક્ષા સ્લોટો પ્રતીક્ષાકર્તા અનુસાર `WaitSet`માં રજિસ્ટર થાય છે, અને સમકાલીન પ્રતીક્ષા તથા રદકારણમાં માત્ર પોતાની રજિસ્ટ્રેશન જ દૂર કરવામાં આવે છે.
- `dir_watch_close` અને `mount_watch_close` હેન્ડલના માલિકની ચકાસણી કરે છે; `MacDriver`ને આરપારના કૉલ્સ `InvalidInput` પરત કરે છે; વપરાઈ ગયેલા હેન્ડલ હજી પણ તેના માલિકના લૂપ દ્વારા ડિસ્ટ્રક્ટરમાં મુક્ત કરવામાં આવે છે.

### ફાઇલ ઓપરેશન અને ડિસ્ક પૂલ

`fs` અથવા `watch` ફીચર સક્રિય કરવું જરૂરી છે; `watch`ના ડિરેક્ટરી અને માઉન્ટ ટેબલ સ્કેનિંગ એક જ ડિસ્ક પૂલનો પુનઃઉપયોગ કરે છે.

- `MacFile` `raw_fd`, `AsRawFd` અને `Debug` પ્રદાન કરે છે. ડેસ્ક્રિપ્ટર `Rc<OwnedFd>` સાથે સંગ્રહિત થાય છે, ઇન-ફ્લાઇટ ઓપરેશન પોતાનું ક્લોન રાખે છે, future ડ્રોપ અને હેન્ડલ છોડ્યા પછી પણ છેલ્લા હોલ્ડર દ્વારા બંધ કરવામાં આવે છે.
- `hio_fsblock::FsPool` `MacDriver::fs_pool` દ્વારા on-demand start થાય છે. `submit` `FsFuture` return કરે છે, `submit_batch` input order માં `Vec<FsFuture<R>>` return કરે છે, તેના outputs બંને `(FsOutcome, R)` છે; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` અને `worker_qos` observation માટે છે.
- `FsOp` `nop`, `callback` પ્રદાન કરે છે, અને કોલરને ડેસ્ક્રિપ્ટર અને બફર જીવિત રાખવાની ખાતરી કરવાની જરૂર પડતા અસેફ કોન્સ્ટ્રક્ટર `read_at`, `write_at` પણ આપે છે. future આગળથી છોડવામાં આવે ત્યારે રિંગ સ્લોટ કેન્સેલ ફ્લેગ દ્વારા શોર્ટસર્કિટ થાય છે, છોડવામાં આવેલ પેલો સ્લોટ પાસે રોકાય છે, જેને કોર થ્રેડ ડ્રેન પૂલ પર પૂર્ણ ઇવેન્ટ દરમિયાન મુક્ત કરે છે.
- કોર અને વર્કર થ્રેડ વચ્ચે બે 256-સ્લોટ સિંગલ-પ્રોડ્યુસર સિંગલ-કોન્સુમર રિંગ છે, બે ઇન્ડેક્સ પ્રત્યેક એક 128-બાયટ કેશ લાઇન ઓકે રાખે છે; વર્કર થ્રેડ સુપ્નામાં જતા પહેલા અને કોર થ્રેડ ડોરબેલ કોલ કરતા પહેલા બંને `SeqCst` બેરિયર અમલ કરે છે, ARM64 પર સ્ટોરેજ અને લોડના બદલાયેલા ક્રમમાં વોક ખોવાઈ જાય તે ટાળે છે. વર્કર થ્રેડ ઓપરેશન પેનિક પકડે છે અને ભૂલ સમાપ્તિ પ્રકાશિત કરે છે, રિંગ સ્લોટ સતત ખોવાઈ જાય તે ટાળે છે.
- `MacDriver` `FsDriver` implement કરે છે: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, અને `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin માં `O_DIRECT` નથી, `Cap::direct_io` true છે, open દરમિયાન `F_NOCACHE` થી તે descriptor નું unified buffer cache band કરવામાં આવે છે, એ hint reject કરવાથી open fail થાય; `no_cache` ફક્ત best-effort cache band કરે છે. Regular reads/writes અનુક્રમે `pread` અને `pwrite` થી worker thread પર જાય છે, single length `i32::MAX` થી વધુ નથી; `O_APPEND` ધરાવતી handles `write` વાપરે છે, કારણ કે XNU `pwrite` પર append semantics drop કરે છે.
- `file_sync` ના `SyncMode::Data` અને `SyncMode::Barrier` `F_BARRIERFSYNC` પર જાય છે, `SyncMode::Full` `F_FULLFSYNC` પર જાય છે; વોલ્યુમ સંબંધિત કમાન્ડ સપોર્ટ ન કરે ત્યારે `fsync` તરફ પાછું ફરે છે. `fs_sync_dir` `O_DIRECTORY` દ્વારા ડિરેક્ટરી ઑપન કર્યા પછી `F_FULLFSYNC` અમલ કરે છે.
- `file_alloc` પહેલા `[off, off + len)` ને `io_align` પર round out કરે છે, પછી `F_PREALLOCATE` અને `F_PEOFPOSMODE` થી target end સુધી reserve કરે છે, પ્રથમ contiguous require કરે છે, fail પછી contiguity દૂર કરી ફરી try કરે છે; rounding `i64::MAX` pass કરે તો original range range check ને સુપર કરવામાં આવે છે, originally out-of-bound request invalid input return કરે છે, wrap-around નથી થાય.
- `F_NOCACHE` થી open થયેલા descriptors unified cache માંથી નથી પસાર થતા, read/write buffers અને file ranges `io_align` boundaries પર હોવા જોઈએ; buffer side `hio_buf::AlignedBuf` દ્વારા guarantee થાય છે, `file_advise` `F_RDAHEAD` થી sequential pre-read toggle કરે છે, `Advise::DontNeed` direct return થાય છે.

### બિન-macOS ક્રોસ બનાવ

Non-macOS targets પર driver, network અને file modules compile ન થાય છે, `platform` module પણ અસ્તિત્વમાં નથી, crate ફક્ત empty root module retain કરે છે. Upper-level workspace એટલે Linux, Windows વગેરે environments માં cross-platform compilation અને checks પૂર્ણ કરી શકે છે.
