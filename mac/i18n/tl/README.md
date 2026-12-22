# hio_mac

Ang macOS backend ng hio runtime, na direktong inimplementa batay sa `kevent64` interface ng `kqueue`, na nag-aalok ng topology at quality-of-service management, cross-thread na pagbangon, cache ng socket readiness, TCP, UDP, Unix domain sockets, at file pool na inilalaro nang on-demand sa single-core na execution loop.

Walang `eventfd` ang macOS, at hindi rin maaaring magpatupad ng asynchronous submit sa mga socket. Ginagamit ng `hio_mac` isang `kqueue` descriptor bilang carrier ng loop; ang submit, harvest, at wake lahat ay naka-converge sa iisang path; ang ordinaryong files ay hindi madribyo ng `kqueue`, kaya inihahandog ito sa file pool thread na inilalaro nang on-demand.

## Pangunahing katangian

- Single-descriptor event loop: isang `kqueue` ang ginagamit para sa submission, reaping, at wakeup; ang mga pagbabago ay ipinapadala sa kernel nang batch na 128 bawat isa at binabasa ang `EV_ERROR` na tugon, at ang pinakamataas na event batch ay 128 din.
- Edge-triggered readiness: sa unang pag-adopt, inii-stash ang `EVFILT_READ` at `EVFILT_WRITE` (`EV_CLEAR`), kasama ang susunod na `submit_wait` na batch-submitted ang registration, at sa steady-state na send/receive ay hindi na ipinapadala ang mga pagbabago; ang handle wrapper ay kinakalingan ng shared engine na `hio_reactor::Sock`, direkta sa `Rc<SockReady>` single-core cache, lock-free ang hot path. Matagumpay ang submit, direktang isinusulat ang `set_registered(true)` batay sa consumed prefix, hindi na ide-decode ang `udata` ni i-lookup ang table, at ang marking overhead ng paired filter ay independent sa haba ng pagbabago; ang consumed prefix ay inaadvance ng `change_head` cursor, hindi na inaayos ang tail. Kapag tinutukoy ang prefix sa gitna ng pair, nananatiling pending ang pair at iniiwanan lamang ang consumed count; ang pag-release ng socket ay nagpapatag ng tombstone sa kanyang mga pagbabago lamang at inaaalala ang kausap na pending items, at ang tail ay isang beses na i-compress sa susunod na submit, hindi na na-a-reorder ang ibang indices bawat socket.
- Partitioned na delayed release: kapag inasara ang loop na kinukuhang descriptor, ang mga release items ay ginagroup at inilalagay sa queue ayon sa kanyang loop; bawat round ay tinatanggap lamang ang group ng sarili nitong loop, hindi kasali ang mga pending release items ng ibang loop sa pag-scan, at ang mga group ng nawala nang loop ay isang beses na ire-release ng kasalukuyang thread bago ang kernel completion.
- Base page at alignment na nakaka-adapt: Ang bulk buffer ng `getattrlistbulk` ay ibinubuo pataas ayon sa `hio_buf::page_byte()`; ang saklaw ng `F_PREALLOCATE` ay ibinubuo palabas ayon sa `hio_buf::io_align()` (base page na hindi bababa sa 4 KiB), at hindi na itinuturing na 4 KiB ang page size ng Apple Silicon.
- Cross-thread wakeup: hawak ng `MacWake` ang shared awake flag at ang nakarehistrong `EVFILT_USER`; habang tumatakbo ang target loop, binabago lamang ang flag, at kapag natutulog o malapit nang matulog ang target, doon lamang pumapasok sa kernel gamit ang `NOTE_TRIGGER`.
- QoS placement: pinapalitan ng `MacTopo` ang perf at efficiency cores mula sa `hw.perflevel*`, sa pag-place ay inu-set ang `pthread` QoS class, at idinadagdag ang Mach cache affinity hint; ang event loop ay kumuha ng `QOS_CLASS_USER_INTERACTIVE`, ang blocking worker threads ay maaaring kumuha ng `QOS_CLASS_UTILITY` sa pamamagitan ng `background_worker_init`, at kapag tinanggihan ng kernel ay inaangkin lamang ang inherited class; ang worker class ng disk pool ay sariling tinutukoy ng `hio_fsblock`.
- Optional disk pool: ang `hio_fsblock::FsPool` ay nagsisimula sa unang file operation, ang worker threads ay nakatira sa performance cores na may `QOS_CLASS_USER_INITIATED`, upang maiwasan ang synchronous burst na magbayad ng cross-cluster na wake latency; ang core at worker threads ay nakikipag-ugnayan sa dalawang 128-byte aligned na single-producer single-consumer rings, ang ring slots ay limitado sa isang cache line (`FsOp` ≤ 48 bytes, `SubJob` at `DoneJob` ≤ 64 bytes), at ang mga idle na `OpenPath` at `IovSet` boxes ay ibinabalik sa pool para sa pag-reuse.
- Synchronous deconstruction: Ang `Drop` ng `MacFile` at `MacSock` ay direktang naglalagay ng descriptor at readiness registration sa calling thread gamit ang default `file_drop` / `sock_drop`, walang task allocation, at hindi nakadepende sa pag-operate ng loop.
- Orogonal na paghihiwa ng feature: Bawat isa sa `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` ay may sariling gate, at inilalaan ang kaugnay na mga primitive ayon sa pangangailangan.

## Feature gating

- Default na walang feature: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (kasama ang pagpapatuloy ng `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, shared na ready table ng `hio_reactor`
- `tcp` (kasama ang pagpapatuloy ng `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementasyon ng `TcpDriver`, pagkonekta gamit ang `connectx`, vector I/O, managed na pag-accept ng data ayon sa hint ng `kevent64_s::data`
- `idle` (kasama ang pagpapatuloy ng `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, isang pribadong one-shot na `kqueue` poller para sa idle na batch listening
- `udp` (kasama ang pagpapatuloy ng `net`, `hio_posix/udp`, `hio_reactor/udp`): implementasyon ng `UdpDriver`, batch I/O, ECN I/O, pag-validar ng destination ng connected socket
- `uds` (kasabay na nag-e-enable ang `net`, `hio_posix/uds`, at `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (atomikong pagpasa ng maraming handle gamit ang `SCM_RIGHTS`)
- `fs` (kasabay na nag-e-enable ang `hio_fsblock` at `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` ng `hio_fsblock`, buong set ng asynchronous file at `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (kasabay na nag-e-enable ang `hio_posix/fs`, `hio_fsblock`, at `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipe) at `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); ang pag-scan sa directory at mount table ay parehong isinasagawa sa disk pool
- `shm` (kasabay na nag-e-enable ang `hio_posix/shm`): `ShmDriver` at `MacShm` (`shm_open` + `mmap`)
- `proc` (kasabay na nag-e-enable ang `hio_posix/proc`): `ProcSpawnDriver` (whitelist inheritance ng `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (kasabay na nag-e-enable ang `hio_posix/tty`): `TtyDriver` at `MacRawGuard`
- `signal` (kasabay na nag-e-enable ang `hio_posix/signal`, `parking_lot`, at `hio_slab`): `SignalDriver` at `MacSignal` (`EVFILT_SIGNAL`)

Kapag sabay na naka-enable ang `fs` at `tcp`, karagdagang ipinapatupad ng `MacDriver` ang `SendFileHost` at `SendFileDriver`, na nagpapadala ng file range sa socket gamit ang `sendfile` ng Darwin.

## Layout ng file

- `src/lib.rs`: organisasyon ng module, feature gating, at mga public export sa crate root.
- `src/tune.rs`: platform-agnostic na pure derivation: QoS class mapping, wait timeout rounding base sa tick, `io_align` interval rounding at probe fallback, maaaring i-unit-test sa non-Darwin host.
- `src/topo.rs`: `MacTopo` topology parsing at QoS placement, base page at low-power probing, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: shared awake flag at implementasyon ng wakeup gamit ang `EVFILT_USER` na `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, at ang `kevent64` event loop; shared ready-state na `ReactorInner`; ginagamit ng staging list ang `change_head` cursor at tombstone marker para alisin ang per-socket moving; isang beses na pag-compress ng `compact_dead_change` sa susunod na commit; ang release at write interest change ay pumapasok sa `hio_slab::DeferQueue`, habang ang auxiliary drain registration ay gumagamit muli ng `hio_posix::aux`.
- `src/watch.rs`: implementasyon ng `WatchDriver` para sa pag-monitor ng directory, process exit, at raw descriptor; ginagamit muli ng slot table ang `hio_slab::GenSlab`, tinatago ng watch token ang high-bit watch marker, at ang closed handle ay pumapasok sa `DeferQueue` delayed queue.
- `src/net.rs`: implementasyon ng `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, at forwarding ng `NetDriver` / `NetStdDriver` papuntang shared engine.
- `src/tcp.rs`: forwarding ng `TcpDriver`, pagbuo ng koneksyon gamit ang `connectx`, implementasyon ng `SendFileHost` (isang `sendfile`, limit na `u64::MAX`) at scatter send gamit ang `writev` ng `StreamVecHost`.
- `src/udp.rs`: `UdpDriver` forwarding at `recvmsg_x`/`sendmsg_x` batch processing ng `UdpBatchHost` kasama ang per-packet fallback.
- `src/uds.rs`: `UdsDriver` forwarding; ang Unix domain addresses, binding at stale path reclamation ay nagbibigay ang shared engine at `hio_posix::uds`.
- `src/fs.rs`: opaque na `MacFile` handle, `FsBlockHost` binding, `FsDriver` at `SendFileDriver` forwarding; ang `file_alloc` ay ina-align ang interval base sa `io_align` bago ipasa sa disk pool, ang disk pool at generic file operations ay galing sa `hio_fsblock`, ang POSIX file utilities ay galing sa `hio_posix`.
- `src/fs_bulk.rs`: `getattrlistbulk` batch scan at volume info read ng `FsBulkDirDriver`; ang batch buffer ay rounded up base sa base page.
- `src/fs_ext.rs`: scatter read/write, range lock, link, at timestamp ng `FsExtDriver`.
- `src/net_ext.rs`: socket tuning, non-consuming peek, at scatter datagram ng `NetExtDriver`.
- `src/uds_pass.rs`: pagpasa ng maraming handle gamit ang `SCM_RIGHTS` at `MAX_PASS_FD`.
- `src/mount.rs`: snapshot at diff-merge ng mount table gamit ang `EVFILT_FS` + `getfsstat` (ginagamit muli ang `hio_trait::diff_mount_li`, at hindi itinuturing na re-mount ang pagbabago sa free space at total capacity); ginagamit muli ng handle slot ang `hio_slab::GenSlab`, at direktang kinukuha mula sa `statfs` ang block size, total capacity, at available capacity; nare-register ang filter bago ang unang snapshot, at ang snapshot at `pathconf` ay parehong isinasagawa sa disk pool.
- Ang `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` at `tcp.rs` sa `tests/unit/` ay sakop ang target resolution para sa staged commit, ready table, platform detection, signal acknowledgment, delayed release, at pag-close ng handle; ang mga integration test tulad ng `tests/net_ready.rs` ay matatagpuan sa root directory ng `tests/`.
- `examples/wake_cancel.rs`: demo ng cross-thread wakeup, auxiliary drain, staged submission, at idle reclamation.

## Paggamit at interface

Ang sumusunod na kumpleto at mapapatakbong halimbawa ay tumutugma sa [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Cross-thread na pagbangon, auxiliary drain, at staged submission sa iisang macOS event loop.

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

  /// Oras na pinapayagan ang sender na gumana.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Interval sa pagitan ng dalawang wake ng sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Maikling wait ceiling upang tapusin ang demo.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Bili ng mga entry na i-push ng producer bawat wake.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source na ini-drain ng loop bago at pagkatapos ng bawat wait.
  struct DrainHook {
    /// Bili ng mga entry na inilabas na ng producer pero hindi pa pinagkaloob ng loop.
    pending: Arc<AtomicUsize>,
    /// Bili ng mga entry na pinagkaloob ng hook na ito sa loob ng lifetime ng loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Pagtakbo ng demo.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Hindi ma-pin ng macOS ang thread id, kaya sa placement ay inaangkin lamang ang QoS class ng napiling core,
    // at idinadagdag ang Mach cache affinity hint sa tabi nito.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Kinukuha lamang ng loop ang weak reference, ang source ang sariling tagapangasiwa ng sariling lifecycle.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Ang ordinaryong OS thread ay hindi humahawak ng loop, kaya tinataas lamang ang wake count,
    // at inipush ang gawain para sa auxiliary drain.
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
    // Ang mga wake na dumating bago ang loop ay muling naka-reset sa idle, ay magpapa-trigger lamang ng susunod na round na walang kernel events,
    // isang non-blocking scan, kaya ang sender ay patuloy na nag-wake hangga't tunay na na-harvest ang isang wake event.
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

    // Ang base build ay walang inii-stash na kernel changes, kaya ang flush ay walang ipinasa.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Ang bounded wait ay babalik pa rin pagkatapos mag-expire ang timer kahit hindi pa nakompleto.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Ang idle reclamation ay nagpapalaya ng mga buffer na natira mula sa naka-drain na burst.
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

### Base driver at cross-thread wakeup

- Ginagawa ng `MacPlatform` ang `Platform`, ang `probe_topo` ay nagaalik ng `MacTopo`, ang `new_driver` ay lumilikha ng `Rc<MacDriver>` na nakabound sa kasalukuyang thread at cross-thread na `MacWake`, at pinagbabasag na ito ang kasalukuyang thread bilang `QOS_CLASS_USER_INTERACTIVE`. Ang `MacDriver::new` ay ekwibalenteng gamit; ang `new_with_tick` ay tumatanggap direktang wait tick.
- Ginagawa ng `MacDriver` ang `IoDriver`, nag-aalok ng `flush_submit`, `submit_wait`, `reclaim_idle`, at `local_wake`. Ang `submit_wait(None)` ay naghihintay ng completion, wake, o signal; ang `Some(d)` ay nag-limit ng duration ng wait; pagkatapos mag-install ng tick, ang non-zero wait ay rounded up sa tick na iyan, ang walang tick o zero wait ay nananatili sa orihinal na duration, at ang timeouts na lumampas sa `i32::MAX` seconds ay ma-truncate.
- May `cfg` pa rin ang `MacDriver`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt`, at `register_aux_drain`. Kapag na-enable ang `net`, nag-aalok ng `ready_live_cnt` at `ready_seg_cnt`; kapag na-enable ang `fs`, nag-aalok ng `fs_pool_started` at `fs_pool`.
- Ang `AuxDrain::drain` ay nagbabalik ng bilang ng entry na naproseso sa round na ito. Ang `submit_wait` ay nagda-drain ng mga rehistradong source nang isang beses bago matulog at muli pagkatapos bumalik, kaya ang mga entry na itinulak ng core thread ay hindi kailangang maghintay ng timer, at ang mga entry na itinulak ng ibang thread ay dumarating kasama ng wakeup.
- Ipinapatupad ng `MacWake` ang `RemoteWake`; maaaring tawagin ang `wake` sa anumang thread. Kapag sarado na ang handle, nagiging no-op ang pagtawag; habang tumatakbo ang target loop, itinatakda lamang ang shared flag, at kapag idle ang target, doon lamang ito nagti-trigger ng `EVFILT_USER`.

### Topology probing at clock

- Ipinapatupad ng `MacTopo` ang `Topology`; binabasa nito ang `hw.nperflevels` at `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; minamarkahan ang level zero bilang performance cores at ang iba pa bilang efficiency cores; kapag wala ang tree na ito, bumabalik ito sa `hw.logicalcpu`, `hw.ncpu`, at `hw.physicalcpu`.
- Ang `pin_current` ay nagtatakda ng `QOS_CLASS_USER_INTERACTIVE` o `QOS_CLASS_UTILITY` ayon sa uri ng core, at nagsusulat ng cache affinity tag gamit ang `thread_affinity_policy`; ang `pin_verify` ay binabasa pabalik ang affinity policy, at kapag hindi sinusuportahan ng kernel ang query, ginagamit na lang ang quality-of-service hint ng thread na ito.
- Ang `probe_page_byte` ay unahing mabasa ang `hw.pagesize`, kung nabigo ay bumabalik sa `hio_buf::page_byte()`, tapos sa 4 KiB; ang `probe_low_power` ay binabasa lamang ang `HIO_LOW_POWER`, kapag wala o `0` ay `false`, at hindi na-accidentally ma-enable ang busy-polling dahil sa probe failure.
- Pinagsasama ng `profile_env` ang base page, low-power, at preset bilang `ProfileEnv`; walang NUMA at cgroup ang macOS, ang dalawa ay naka-off.
- Ang `background_worker_init` ay maaaring direktang ipasa sa `hio_exec::BlockingCfg::with_worker_init`; sa paglikha ng `MacDriver`, ang iisang primitive na ito ay ginagamit upang i-set ang kasalukuyang thread sa interactive class. Pagsama ay gumagamit ng `pthread_set_qos_class_np` upang i-set ang kasalukuyang thread, kapag nabigo ay inaangkin lamang ang inherited class.
- Ipinapatupad ng `MacClock` ang `Clock`; parehong binabasa ng `now_ns` at `mono_now_ns` ang `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Ang clock na ito ay ibinibigay ng commpage, hindi pumapasok sa system call ang sampling, at nananatiling monotonic sa buong lifecycle ng process.
- Ang `platform` module ay umiiral lamang sa macOS build, at laging true ang `IS_NATIVE`.

### Mga hardware-adaptive na tier

- Ang page size ay batay sa `hw.pagesize`, ang `io_align` ay `max(4 KiB, page_byte)`; ang 16 KiB pages ng Apple Silicon ay nanghihiganti nang sabay sa direct I/O buffers at preallocation intervals.
- Ang event loop ay default na panatilihin ang exact wait ng caller; kapag may non-zero tick na inipapasang `new_with_tick`, ang bounded timeout ay rounded up sa tick na iyan, ang zero timeout ay isang beses lamang na non-blocking scan.
- Ang P/E cores ay tinutukoy ng `hw.perflevel*`, kapag wala ay lahat ay bumabalik sa performance cores; ang event loop ay kumuha ng interactive class, ang blocking threads ay maaaring i-install ang utility class, ang setting ay maaaring mag-fail nang ligtas sa runtime, at ang mga thread na may existing na core binding ay panatilihin ang kanilang core class.
- Ang low-power ay inideklara ng launcher sa pamamagitan ng `HIO_LOW_POWER` (non-empty at hindi `0` ay na-enable); pagkatapos i-set, ang runtime ay pinipilit ang `Interrupt` at pinapatay ang NAPI, hindi nag-gu-guess ang macOS backend ng battery state.

### Pangkalahatang socket at buffer

Kailangang buksan ang `net` feature.

- Ang `UnboundSock` ay nagbabalot ng descriptor na hindi pa kabilang sa isang loop, nagpapatupad ng `AsRawFd` at `AsFd`, maaaring tingnan ang protocol family at type gamit ang `domain` at `sock_type`, at naililipat ito nang by value sa pagitan ng mga core.
- Ang `MacSock` ay socket na inampon na ng loop, at nagbibigay ng `raw_fd`, `domain`, `sock_type`, at `AsRawFd`. Hindi maaaring ipasa sa ibang thread ang type na ito, at ibinabalik ang readiness slot kapag na-drop ito.
- Ang `MacBufPool` at `MacManagedBuf` ay mga type alias para sa `hio_buf::ManagedBufPool` at `ManagedBuf`, at bahagi ng iisang implementasyon na ginagamit din ng ibang backend. Nagbibigay ang pool ng `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` at `mapped_byte_cnt`; ang buffer naman ay nagbibigay ng `len`, `cap`, `is_empty`, `class`, `as_slice`, at nagpapatupad ng `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` at `SetLen`.
- Ang `MacDriver` ay nagpapatupad ng `NetDriver` at naglalaman ng `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` at ang default na `sock_drop`. Ang bawat bagong descriptor ay itinakdang non-blocking na may `FD_CLOEXEC` at `SO_NOSIGPIPE`, at inilalapat ang address reuse, `TCP_NODELAY`, send/recv buffer at `IPV6_V6ONLY` ayon sa `SockCfg`. Mayroon ding `suspend_sock` at `resume_sock`: kapag nakapark sa idle, inaalis lang ang filter mula sa main loop habang pinapanatili ang handle at ready slot; kapag binibigay ang unpark, inakbit ito sa mismong lugar nang hindi muling ina-adopt o naglalaan ng bagong ready state.
- Ang address encoding ay nagsusulat sa `sin_len` o `sin6_len`; kapag nagde-decode, sinusuri muna kung sapat ang haba upang masakop ang address family at ang katumbas na variant, bago basahin ang mga field.

### TCP transport at send-file

- Kapag binuksan ang `tcp` feature, ipinapatupad ng `MacDriver` ang `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, at `tcp_shutdown`.
- Ang `tcp_connect_with` ay tumatawag sa `connectx` para ipadala ang unang packet kasama ang SYN; kapag tinanggihan ng kernel, direktang itinataas ang error at hindi na dumadaan sa karaniwang pagsubok muli ng `connect` na maaaring magtakip sa orihinal na dahilan. Pagkatapos makumpleto ang asynchronous na pagkakonekta, ginagamit ang `SO_ERROR` para ipag-iba ang tagumpay at pagtanggi.
- Gumagamit ang vectored send/recv ng `readv` at `writev`; hanggang 16 na `iovec` ang inilalagay sa stack, at kapag lumampas ay inililipat sa heap at nililimitahan ng `IOV_MAX`. Walang zero-copy path ang `tcp_send_zc` sa Darwin, kaya kapareho ito ng `tcp_send`.
- Binabasa ng `tcp_recv_managed` ang byte hint na dala ng readiness event, at kung kailangan ay nagbe-verify gamit ang `FIONREAD` at isang `MSG_PEEK`, pagkatapos ay nanghihiram ng pinakamaliit na pool block ayon sa hint; kapag hindi natuloy ang hint, ibinabalik ang pool block at natutulog muli.
- Kapag sabay na naka-enable ang `fs` at `tcp`, pinapanatili ng `MacDriver::send_file_fd` ang raw descriptor entry at sa loob ay ipinapasa ito sa shared skeleton na `send_file_range`; binabasa naman ng `SendFileDriver::send_file_raw` ang file handle bilang descriptor bago dumaan sa parehong entry. Ang validation, pag-iwas sa writable bit at pag-uuri ng error ay nasa hio_reactor; isang beses lang gumagawa ng `sendfile` ang crate na ito: isang beses na ipinapasa ang natitirang dami (ang `SendFileHost::TRANSFER_MAX` ay `u64::MAX`). Sa Darwin, kahit sa `EAGAIN` o pagka-interrupt dahil sa signal, ibinabalik pa rin ang bilang ng mga byte na nailipat na, at ang bilang na ito ang ginagamit bilang progreso ng hakbang na ito at ipinapasa sa skeleton.
- Kapag zero ang haba, nagbabalik ng `Ok(0)` bago ang pag-clamp: bibigyang-kahulugan ng `sendfile` na papadalhin ito hanggang sa dulo ng file. Kapag mas malaki sa zero ang haba, kung lumampas ang offset sa hangganan ng `off_t`, mag-uulat ng `InvalidInput`; kung nasa `off_t::MAX` ang range, puputulin ito at hindi iikot pabalik bilang negatibong offset. Pagkatapos ng bawat paghihintay, muling binabasa ang target descriptor; kung sarado na ang handle, magbabalik ng `EBADF` bago pa man tumawag sa kernel.

### UDP batch processing at ECN

Kailangang buksan ang `udp` feature.

- Ang `MacDriver` ay nagpapatupad ng `UdpDriver`, na kinabibilangan ng synchronous configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynchronous na single-packet at batch send/recv (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) at non-blocking na fast paths (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ang limitasyon sa isang batch ay tinutukoy ng kapasidad ng batch. Ang `recvmsg_x` at `sendmsg_x` ay binabasa nang isang beses gamit ang `dlsym(RTLD_DEFAULT, ...)` sa unang paggamit sa kinauukulang loop thread, at iniimbak sa thread-local unit; kaya hindi binabasa ng batch entry ang atomic value. Kung wala ang symbol o nagbalik ng `ENOSYS`, `ENOTSUP` o `EOPNOTSUPP`, babalik sa `recvmsg` at `sendmsg` nang paisa-isang packet. Sa debug build, itakda ang `HIO_MAC_UDP_NO_MSG_X` para piliting dumaan sa fallback path; babasahin nang isang beses ang variable at symbol kasama ng bawat loop thread.
- Ang `udp_send_connected` at `try_send_connected` ay hindi nagsasama ng destination address sa konektadong socket para maiwasan na tanggihan ng XNU ang tahasang address gamit ang `EISCONN`; ang `udp_recv_connected` at `try_recv_connected` naman ay hindi nagsasama ng source address at nagbabalik lang ng bilang ng byte, na naaayon sa connected semantics ng kernel.
- Ang `MsghdrX` ay idineklara ayon sa `struct msghdr_x` ng XNU; ang compile-time assertions ay nagpi-pin sa offset ng bawat field, size, at alignment ng public `msghdr` sa structure na iyon.
- Binabasa ng receive side ang traffic class ng bawat packet sa pamamagitan ng `IP_RECVTOS` o `IPV6_RECVTCLASS`, at kinukuha ang mababang dalawang bit bilang ECN codepoint; isinusulat ng `set_tos_ecn` ang `IP_TOS` at `IPV6_TCLASS` nang hiwalay.
- Para sa batch na pag-send sa connected socket, binabasa muna ang peer gamit ang `getpeername` at inihahambing bawat packet; kapag hindi tumugma, iniuulat ang `EISCONN`, upang maiwasang tahimik na balewalain ng `sendmsg_x` ang destinasyon sa connected fast path.
- Tinatanggap ng `set_gro` ang request ngunit hindi nagsasagawa ng coalescing; nagbabalik ng 1 ang `gso_max_seg`; ipinapasa ng `udp_send_gso` ang bawat segment bilang hiwalay na datagram sa batch call.

### Unix domain socket

Kailangang buksan ang `uds` feature.

- Ipinapatupad ng `MacDriver` ang `UdsDriver`, at nagbibigay ng `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, at `uds_shutdown`.
- Ang path ay dapat non-empty na filesystem path: tinatanggihan ang abstract name na ang unang byte ay NUL; nagkakamali rin kapag may internal NUL, o kapag ang path kasama ang trailing NUL ay hindi kasya sa haba ng `sun_path`; kapag nag-encode, isinusulat ang `sun_len`, at ang haba ay sumasaklaw sa address family, path, at trailing NUL.
- Kapag nakatagpo ng `EADDRINUSE` ang `uds_bind`, muna itong kumokonekta sa path gamit ang datagram probe: tanging stale na entry na socket file pa rin at nagbabalik ng `ECONNREFUSED` ang tatanggalin at susubukang muli; ang aktibong listener, ordinaryong file, directory, at symlink ay mananatiling gayon.

### Delayed release ng mga handle

- Kapag hiniram ang loop state, idinedestruktura ang mga handle para sa directory at mount watch; ipinapasa nito ang slot at descriptor sa thread-local `hio_slab::DeferQueue` para sa delayed na pag-close sa susunod na `submit_wait`. Pinapanatiling bukas ang descriptor hanggang makumpleto ang `EV_DELETE` para maiwasan na mahuli ng bagong watch na gumagamit ng parehong descriptor ang ginagawang delete.
- Kapag hiniram ang loop state, idinedestruktura ang `MacSignal`; itinutulak nito ang slot at generation mark sa thread-local na delayed queue, at sa susunod na `submit_wait` makakumpleto ang pag-release ng slot, `EV_DELETE`, at pagbaba ng process-level arm count. Kapag isinara ang loop, direktang itinatapon ang mga natitirang item sa queue para sa loop na ito, dahil pinakawalan na ang lahat sa unified release ng shutdown.
- Kapag walang laman ang socket release queue, tinatawas ang weak-reference demote at owner comparison, at hindi na nagbabayad ang idle rounds ng overhead na ito.
- Ang `MacDirWatch` ay naglalabas lamang ng directory-level dirty event (ang `name` ay walang laman, zero heap allocation); ang tumatawag na bahagi ay nakikipagtulungan sa `FsBulkDirDriver` para muling mag-scan; ang `EVFILT_VNODE` ng XNU ay hindi nagbibigay ng pangalan ng subfile, kaya ang handle ay hindi nag-iimbak ng path, at walang kasamang snapshot state. Kapag `RENAME` lang ang isinusubscribe, kasabay na isinusubscribe rin ang `NOTE_WRITE` ng directory; ang pagpapalit ng pangalan ng isang entry sa loob ng directory ay magdudulot ng isang `RenameTo` prompt para sa muling pag-scan na may walang laman na pangalan.
- Ang `getfsstat` ng mount table at ang `pathconf` ng bawat mount point ay ipinapasa lahat sa `MacDriver::fs_pool`; ang mga blocking call sa network mount o sa mga external volume habang naka-sleep ay hindi magpapatigil sa event loop thread.
- Ang mount listener ay unang nirerehistro ng `EVFILT_FS` sa `mount_watch_open`; ang unang `mount_watch_next` ay nagtatayo lamang ng baseline; sa bawat kasunod na round, unang nililinis ang `dirty`, pagkatapos ay kumukuha ng bagong snapshot para sa diff merge, at ipinapahinto lamang kung walang pagbabago; ang anumang notification na darating habang nasa snapshot ay agad na gigising sa susunod na round sa halip na mawala. Ang magkakasabay na paghihintay sa iisang handle ay binibigyan ng snapshot number ayon sa pagkakasunod-sunod ng pagpasa; ang lumang snapshot na naibalik matapos ang isang na-update na snapshot ay itatapon, at hindi ibabalik ang baseline.
- Para sa directory waiting, ang mga waker ay nirerehistro ayon sa waiting token: ang unang paghihintay ay inline, at kapag nagkaroon na ng labanan, saka pa lang ginagamit nang lazy ang `GenSlab<Waker>`; ang pagkansela ay nag-aalis lamang ng sariling rehistro; ang event ay nag-aalala ng lahat ng buhay na waiting, ngunit ang `pending` ay kinukuha pa rin ng iisang waiting lang; para sa mount waiting slot, ang `WaitSet` ay nirerehistro ayon sa waiting; sa magkakasabay na paghihintay at pagkansela, ang sariling rehistro lamang ang inaalis.
- Tinitiyak ng `dir_watch_close` at `mount_watch_close` na ang handle ay pag-aari ng tamang may-ari; ang cross-`MacDriver` na tawag ay nagbabalik ng `InvalidInput`; ang mga na-consumo nang handle ay pinapakawalan pa rin ng loop ng may-ari nito sa oras ng pagkasira.

### File operations at disk pool

Kailangang i-enable ang `fs` o `watch` feature; ang pag-scan ng directory at mount table para sa `watch` ay muling gumagamit ng iisang disk pool.

- Ang `MacFile` ay nagbibigay ng `raw_fd`, `AsRawFd`, at `Debug`. Ang descriptor ay iniimbak bilang `Rc<OwnedFd>`; ang mga in-flight operation ay may sariling clone, at kapag kinansela ang future at itinapon ang handle, ang huling may hawak pa rin ang magsasara nito.
- Ang `hio_fsblock::FsPool` ay inilalaro nang on-demand ng `MacDriver::fs_pool`. Ang `submit` ay nagaalik ng `FsFuture`, ang `submit_batch` ay nagaalik ng `Vec<FsFuture<R>>` na ayon sa input order, at ang outputs nito ay lahat ay `(FsOutcome, R)`; ang `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt`, at `worker_qos` ay para sa observation.
- Ang `FsOp` ay nagbibigay ng `nop`, `callback`, at ng mga unsafe constructor na `read_at` at `write_at` na nangangailangan sa caller na panatilihing buhay ang descriptor at buffer. Kapag maagang itinapon ang future, short-circuit ito gamit ang cancel flag ng ring slot; ang inabandunang payload ay pumaparada sa tabi ng slot at pinapalaya ng core thread kapag dinara-drain ang completion events.
- Dalawang 256-slot na single-producer single-consumer ring ang nasa pagitan ng core at worker thread; ang dalawang index ay nakaupo sa tig-isang 128-byte cache line; parehong nagsasagawa ng `SeqCst` fence ang worker thread bago matulog at ang core thread bago kumatok sa bell, upang maiwasang mawala ang wakeup dahil sa pagre-reorder ng store at load sa ARM64. Sinasalo ng worker thread ang panic mula sa operation at naglalathala ng error completion, upang maiwasang permanenteng mawala ang ring slot.
- Ginagawa ng `MacDriver` ang `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default na `file_drop`, at `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Walang `O_DIRECT` ang Darwin, ang `Cap::direct_io` ay to, sa pagbuka ay ginagamit ang `F_NOCACHE` upang patayin ang unified buffer cache ng descriptor na iyan, kapag tinanggihan ang hint ay gagaguha ang open; ang `no_cache` ay best-effort lamang na patayin ang cache. Ang ordinaryong reads at writes ay ginagamit ang `pread` at `pwrite` na ipinagkatiwala sa worker threads, ang single length ay hindi lumalampas sa `i32::MAX`; ang mga handle na may `O_APPEND` ay lumalipat sa `write`, dahil tinatapon ng XNU ang append semantics sa `pwrite`.
- Ang `SyncMode::Data` at `SyncMode::Barrier` ng `file_sync` ay dumadaan sa `F_BARRIERFSYNC`; ang `SyncMode::Full` ay sa `F_FULLFSYNC`; kapag hindi sinusuportahan ng volume ang kaukulang command, bumabalik ito sa `fsync`. Binubuksan ng `fs_sync_dir` ang directory gamit ang `O_DIRECTORY` at pagkatapos ay nagsasagawa ng `F_FULLFSYNC`.
- Ang `file_alloc` ay unahing rounded up ang `[off, off + len)` base sa `io_align`, tapos ginagamit ang `F_PREALLOCATE` at `F_PEOFPOSMODE` upang i-reserve hanggang sa dulo ng target, una ay nangangailangan ng contiguity, pagkabigo ay tinatanggal ang contiguity at inulit; kapag lumalampas ang rounding sa `i64::MAX` ay panatilihin ang orihinal na interval para sa range check na hatahanin, ang requests na orihing out-of-bounds ay nagaalik ng invalid input, walang wraparound.
- Ang mga descriptors na binuksan gamit ang `F_NOCACHE` ay hindi lumalawak sa unified cache, ang read/write buffers at file intervals ay dapat nasa `io_align` boundaries; ang buffer side ay ginagawa ng `hio_buf::AlignedBuf`, ang `file_advise` ay gumagamit ng `F_RDAHEAD` upang i-toggle ang sequential pre-read, ang `Advise::DontNeed` ay diret na nagaalik.

### Non-macOS cross build

Sa non-macOS targets, hindi na-iincompile ang driver, network, at file modules, at walang `platform` module, ang crate ay panatilihin lamang ang empty root module. Ang upper workspace ay maaaring mag-completo ng cross-platform compilation at checking sa mga environment na Linux, Windows, atbp.
