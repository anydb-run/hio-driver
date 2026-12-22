# hio_mac

ເບັກແອນ macOS ຂອງ hio runtime, ສ້າງຈາກ `kevent64` interface ຂອງ `kqueue` ໂດຍກົງ, ສະເໜີໃຫ້ loop ປະຕິບັດງານ single-core ດ້ວຍ: ການຈັດການ topology ແລະ QoS, ກະຕຸ້ນຂ້າມ thread, cache ອາການ ready ຂອງ socket, TCP, UDP, Unix domain socket ແລະ file pool ທີ່ເປີດຕາມຄວາມຕ້ອງການ.

macOS ບໍ່ມີ `eventfd`, ແລະບໍ່ສາມາດສົ່ງ async submission ໃຫ້ socket ໄດ້. `hio_mac` ໃຊ້ `kqueue` descriptor ເຕົ້າດຽວຮັບຮອງ loop, ການ submit, ການ reap ແລະ ກະຕຸ້ນທັງໝົດເຂົ້າສູ່ code path ເຕົ້າດຽວກັນ; ໄຟລ໌ປົບປະພົນບໍ່ສາມາດໃຊ້ `kqueue` ດູງດຶງໄດ້, ສະນັ້ນແມ່ນໃຫ້ file pool thread ທີ່ເປີດຕາມຄວາມຕ້ອງການ.

## ຂໍ້ສະເພາະຫຼັກ

- loop ວຽກເຈລະຈັກດ້ວຍ descriptor ດຽວ: ການ submit, ການ reclaim ແລະ ການ wake ໃຊ້ `kqueue` ໜຶ່ງຮ່ວມກັນ; ການປ່ຽນແປງແບ່ງ 128 ລາຍການສົ່ງໃຫ້ kernel ແລະ ຕື່ມຄຳຕອບ `EV_ERROR` ກັບຄືນ, ຈຳນວນສູງສຸດຂອງ batch ວຽກເຈລະຈັກກໍ່ເປັນ 128 ເຊັ່ນກັນ.
- ການ ready ໂຍດຕົ້ນ: ເມື່ອຍຶດຕັ້ງຄັ້ງທຳອິດ, ຫ້າວໄວ້ `EVFILT_READ` ແລະ `EVFILT_WRITE` (`EV_CLEAR`), ສະແຈກຊື່ນລາຍບົດໃນຮອບ `submit_wait` ຕໍ່ໄປ; ໃນສະຖານະ I/O ຕໍ່ເນື່ອງບໍ່ສະເໜີການປ່ຽນແປງອີກ; ຮອງກັບ `hio_reactor::Sock` ຂອງ engine ທີ່ໃຊ້ຮ່ວມ, ເຊື່ອມຕໍ່ໂດຍກົງກັບ `Rc<SockReady>` cache single-core, hot path ບໍ່ມີ lock. ຫຼັງຈາກ submit ສຳເລັດ, ຂຽນ `set_registered(true)` ໂດຍກົງຕາມ prefix ທີ່ໃຊ້ແລ້ວ, ບໍ່ decode `udata` ຫຼື ອ່ານ table ອີກ; marking overhead ຂອງ paired filter ບໍ່ກ່ຽວຂ້ອງກັບຄວາມຍາວການປ່ຽນ; prefix ທີ່ໃຊ້ແລ້ວຖືກນຳໂດຍ `change_head` cursor, ບໍ່ຍ້າຍ tail ອີກ. ເມື່ອ prefix ຖືກຕັດໃນກາງ pair, pair ດັ່ງກ່າວຄ້າງໄວ້ ແລະ ຈອກພຽງຈຳນວນທີ່ໃຊ້ແລ້ວ; ການປ່ອຍ socket ຈະຕັດ tombstone ຕາມການປ່ຽນຂອງມັນ ແລະ ຕັດ pending items ທີ່ກ່ຽວຂ້ອງ, tail ຖືກ compact ວ່າງດຽວໃນ submission ຄັ້ງຕໍ່ໄປ, ບໍ່ຈັດ index ອື່ນໃໝ່ສຳລັບແຕ່ລະ socket ອີກ.
- ການປ່ອຍຕົກເຫຼືອແບບພັກປະເພດ: ເມື່ອ loop ທີ່ໄດ້ຮັບ borrow descriptor ຂອງມັນຖືກປິດ, release items ຖືກຈັດ queue ຕາມ loop ເຈົ້າຂອງ; ແຕ່ລະຮອບເອົາພຽງ group ຂອງ loop ດຽວນີ້, pending release items ຂອງ loop ອື່ນບໍ່ຖືກ scan, group ຂອງ loop ທີ່ຫາຍໄປຖືກປ່ອຍໂດຍ thread ດຽວນີ້ກ່ອນ kernel ສຳເລັດ.
- ໜ້າຫຼັກ ແລະ ການປັບແຖວຕາມສະພາບ: buffer ແບບກຸ່ມຂອງ `getattrlistbulk` ເອົາຂຶ້ນເປັນຈຳນວນພຽງຕາມ `hio_buf::page_byte()`; ຊ່ວງຂອງ `F_PREALLOCATE` ເອົາຂະຫຍາຍອອກເປັນຈຳນວນພຽງຕາມ `hio_buf::io_align()` (ບໍ່ນ້ອຍກວ່າ 4 KiB ເປັນໜ້າຫຼັກ), ບໍ່ໄດ້ນຳ 4 KiB ເປັນຂະໜາດໜ້າຂອງ Apple Silicon ອີກ.
- ການ wake ຂ້າມ thread: `MacWake` ຮັກສາ flag ຄວາມຕື່ນຮ່ວມ ແລະ `EVFILT_USER` ທີ່ລົງທະບຽນແລ້ວ; ເມື່ອ loop ປະເພດກຳລັງ run ຈະປ່ຽນແຕ່ flag, ເພື່ອຈະ trigger ເຂົ້າ kernel ດ້ວຍ `NOTE_TRIGGER` ຕ້ອງລໍຈົນກະທັ່ງປະເພດນັ່ງຢູ່ ຫຼື ຈະນັ່ງ.
- ການ position QoS: `MacTopo` ແຍກ performance core ແລະ efficiency core ຈາກ `hw.perflevel*`, ເມື່ອ position ຕັ້ງ `pthread` QoS class, ແລະ ໃສ່ Mach cache affinity hint; event loop ໃຊ້ `QOS_CLASS_USER_INTERACTIVE`, blocking worker thread ສາມາດໃຊ້ `QOS_CLASS_UTILITY` ຜ່ານ `background_worker_init`, ເມື່ອ kernel ຍືດຫວ່າງ ຈະຮັບສະເໜີ inherited class ເທົ່ານັ້ນ; worker class ຂອງ disk pool ຖືກ `hio_fsblock` ຖ່າຍເງົາເອງ.
- Disk pool ຕາມເລືອກ: `hio_fsblock::FsPool` ເປີດໃນ file operation ຄັ້ງທຳອິດ, worker thread ເກາະຢູ່ performance core ເປັນ `QOS_CLASS_USER_INITIATED`, ຫຼຸດ cross-cluster wakeup latency ຈາກ synchronous burst; core ແລະ worker thread ຖ່າຍເງົາຜ່ານ SPSC ring ລາຄ່າງທີ່ align 128 bytes, ring slot ຍຶດຈຳກັດໃນ cache line ເຕົ້າດຽວ (`FsOp` ≤ 48 bytes, `SubJob` ແລະ `DoneJob` ≤ 64 bytes), `OpenPath` ແລະ `IovSet` box ທີ່ຫວ່າງຖືກກັບຄືນໄປ pool ເພື່ອໃຊ້ຄືນ.
- ການ dissolve ໂດຍ sync: `Drop` ຂອງ `MacFile` ແລະ `MacSock` ແກ້ໄຂຜ່ານ `file_drop` / `sock_drop` ໂດຍກົງໃນ thread ທີ່ເອີ້ນ, ບໍ່ສ້າງ work item, ແລະ ບໍ່ຄ້າຍໃນ loop ທຳເກີດງານ.
- ຊ້ອນເອກະລັກແບບຕັ້ງໄປຕັ້ງມາ: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` ແຕ່ລະຊ້ອນມີການປິດ/ເປີດແຍກກັນ, ນຳ primitive ທີ່ກ່ຽວຂ້ອງເຂົ້າມາຕາມຄວາມຕ້ອງການ.

## Feature gates

- ເອກະລັກເປີດດ້ວຍຄວາມເປັນປາກົດ: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (ເປີດແຍກນຳ `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` ຕັ້ງແຖບ ready state ກ່ຽງກັນ
- `tcp` (ເປີດແຍກນຳ `net`, `hio_posix/tcp`, `hio_reactor/tcp`): `TcpDriver` ປະຕິບັດ, `connectx` ເຮັດການເຊື່ອມຕໍ່, ເລື່ອນ/ຮັບແບບ vector, ຮັບ package ທີ່ມີການບໍລິຫານຕາມ hint ຂອງ `kevent64_s::data`
- `idle` (ເປີດແຍກນຳ `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, `kqueue` poller ທີ່ບໍ່ສາທາລະນະ ແລະ ໃຊ້ໄດ້ຄັ້ງດຽວ, ສຳລັບ idle batch monitoring
- `udp` (ເປີດແຍກນຳ `net`, `hio_posix/udp`, `hio_reactor/udp`): `UdpDriver` ປະຕິບັດ, ເລື່ອນ/ຮັບແບບກຸ່ມ, ECN ເລື່ອນ/ຮັບ, ກວດສອບ destination ຂອງ connected socket
- `uds` (ເປີດແຍກນຳ `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` ສົ່ງ handle ແບບ multiple atomic)
- `fs` (ເປີດແຍກນຳ `hio_fsblock`, `hio_posix/fs`): `MacFile`, `hio_fsblock` ຂອງ `FsOp`/`FsPool`, ແຜນປະຕິບັດ file ແບບ async ທັງໝົດ ແລະ `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (ເປີດແຍກນຳ `hio_posix/fs`, `hio_fsblock` ແລະ `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipe) ແລະ `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); ການ scan directory ແລະ mount table ທັງສອງປະຕິບັດເທິ disk pool
- `shm` (ເປີດແຍກນຳ `hio_posix/shm`): `ShmDriver` ແລະ `MacShm` (`shm_open` + `mmap`)
- `proc` (ເປີດແຍກນຳ `hio_posix/proc`): `ProcSpawnDriver` (`posix_spawnp` whitelist inheritance, `Suspend`/`Resume`/`Kill`)
- `tty` (ເປີດແຍກນຳ `hio_posix/tty`): `TtyDriver` ແລະ `MacRawGuard`
- `signal` (ເປີດແຍກນຳ `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` ແລະ `MacSignal` (`EVFILT_SIGNAL`)

ເມື່ອເປີດ `fs` ແລະ `tcp` ພ້ອມກັນ, `MacDriver` ຍັງປະຕິບັດ `SendFileHost` ແລະ `SendFileDriver` ບວກສູນ, ຜ່ານ Darwin `sendfile` ສົ່ງ file range ເຂົ້າ socket.

## ແຖບໄຟລ໌

- `src/lib.rs`: ການຈັດຕັ້ງ module, feature gates ແລະ ການ export ສາທິດຂອງ crate root.
- `src/tune.rs`: ການສະຫຼຸບດູນບໍ່ກ່ຽວຂ້ອງກັບ platform: QoS class mapping, wait timeout round ຕາມ tick, `io_align` range round ແລະ probe fallback, ສາມາດ unit test ໄດ້ໃນ non-Darwin host.
- `src/topo.rs`: `MacTopo` topology ແຍກ ແລະ QoS placement, base page ແລະ low power probe, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: ແນວຄິດຄວາມຕື່ນຮ່ວມ ແລະ ການສ້າງ `EVFILT_USER` ຕື່ນ wake ໃນ `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` ແລະ `kevent64` event loop, ສະຖານະ ready state ກ່ຽງກັນ `ReactorInner`; pending list ໃຊ້ `change_head` cursor ແລະ tombstone marker ເພື່ອເຮັດໃຫ້ບໍ່ຕ້ອງ move ເຫດ socket, `compact_dead_change` ກອບ compression ເທື່ອດຽວຕາມ submit ຕໍ່ໄປ, release ແລະ write interest change ເຂົ້າ `hio_slab::DeferQueue`, aux drain registration ກິມຂຶ້ນໃຊ້ `hio_posix::aux`.
- `src/watch.rs`: `WatchDriver` ປະຕິບັດສຳລັບ directory, process exit ແລະ bare descriptor monitoring; slot table ກິມຂຶ້ນໃຊ້ `hio_slab::GenSlab`, monitoring token ຄັ້ງໄວ້ high bits ເປັນ watch marker, close handle ເຂົ້າ `DeferQueue` delayed queue.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` implementation, ແລະ `NetDriver` / `NetStdDriver` ຖ່າຍເງົາໄປ shared engine.
- `src/tcp.rs`: `TcpDriver` forward, `connectx` ເຮັດການເຊື່ອມຕໍ່, `SendFileHost` ປະຕິບັດ (ເພີ່ມ `sendfile` ເທື່ອດຽວ, ເທັດ upper limit ເປັນ `u64::MAX`) ແລະ `StreamVecHost` ຂອງ `writev` scattered send.
- `src/udp.rs`: `UdpDriver` ຖ່າຍເງົາ ແລະ `UdpBatchHost` ຂອງ `recvmsg_x`/`sendmsg_x` batch ແລະ per-packet fallback.
- `src/uds.rs`: `UdsDriver` ຖ່າຍເງົາ; Unix domain address, bind ແລະ stale path reclaim ທາງ shared engine ແລະ `hio_posix::uds`.
- `src/fs.rs`: opaque `MacFile` handle, `FsBlockHost` binding, `FsDriver` ແລະ `SendFileDriver` ຖ່າຍເງົາ; `file_alloc` round interval ໂດຍ `io_align` ກ່ອນເສີຍກັບ disk pool, disk pool ແລະ general file operations ຕາມ `hio_fsblock`, POSIX file auxiliary ຕາມ `hio_posix`.
- `src/fs_bulk.rs`: `getattrlistbulk` batch scan ແລະ volume info read ຂອງ `FsBulkDirDriver`; batch buffer ຖືກ round up ຕາມ base page.
- `src/fs_ext.rs`: `FsExtDriver` ຂອງ scattered read/write, range lock, link ແລະ timestamp.
- `src/net_ext.rs`: `NetExtDriver` ຂອງ socket tuning, non-consumed peek ແລະ scattered datagram.
- `src/uds_pass.rs`: `SCM_RIGHTS` ສົ່ງ handle ແບບ multiple ແລະ `MAX_PASS_FD`.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` mount table snapshot ແລະ diff merge (ກິມຂຶ້ນໃຊ້ `hio_trait::diff_mount_li`, ການປ່ຽນ free ແລະ total capacity ບໍ່ໄດ້ນັບເປັນ remount); handle slot ກິມຂຶ້ນໃຊ້ `hio_slab::GenSlab`, block size, total capacity ແລະ available capacity ເອົາໂດຍກົງຈາກ `statfs`; filter ດາວ່າ snapshot ທີ່ດຽວທຳອິດ, snapshot ແລະ `pathconf` ທັງສອງປະຕິບັດເທິ disk pool.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` ແລະ `tcp.rs` ກວມເອົາການວິເຄາະເປົ້າໝາຍສຳລັບການສົ່ງຄອມມິດແບບຊົ່ວຄາວ, ແຖວຄົງຄັງ, ການກວດຈັບແພລດຟອມ, ການຢືນຢັນສັນຍານ, ການປ່ອຍແລະປິດ handle ແບບຊັກຊ້າ; ການທົດສອບແບບລວມກັນເຊັ່ນ `tests/net_ready.rs` ຢູ່ໃນໄດເຣັກໂຕຣີຮາກ `tests/`.
- `examples/wake_cancel.rs`: ວິທີການ wake ຂ້າມ thread, aux drain, ການ submit ວາງຢູ່ (staged submit) ແລະ ການ reclaim idle.

## ວິທີໃຊ້ ແລະ ເຄື່ອງຈັກ (API)

ຕົວຢ່າງທີ່ເຮັດວຽກໄດ້ສົມບູນຕໍ່ໄປນີ້ສອດຄ່ອງກັບ [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! ກະຕຸ້ນຂ້າມ thread, auxiliary drain ແລະ pending submission ໃນ macOS event loop ເຕົ້າດຽວ.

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

  /// ເວລາທີ່ໃຫ້ sender ຕັ້ງຂຶ້ນ.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// ເລື່ອງຫ່າງລະຫວ່າງ wakeup ຂອງ sender ການກ່ອນ.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// ເວລາລໍຖ້າສັ້ນສູງສຸດສຳລັບສຳເລັດ demo.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// ຈຳນວນ entries ທີ່ producer ໃສ່ເມື່ອແຕ່ລະ wakeup.
  const ITEM_CNT: usize = 3;

  /// ແຫຼ່ງ auxiliary ທີ່ loop ຫຼຸດກ່ອນ-ຫຼັງແຕ່ລະ wait.
  struct DrainHook {
    /// ຈຳນວນ entries ທີ່ producer ໃສ້ແລ້ວແຕ່ loop ຍັງບໍ່ປ່ອຍ.
    pending: Arc<AtomicUsize>,
    /// ຈຳນວນ entries ທີ່ hook ນີ້ປ່ອຍໃນ loop lifecycle.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// ຕັ້ງຂຶ້ນ demo.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ບໍ່ສາມາດ fix thread id, ເມື່ອ position ຈະ request QoS class ຂອງ core ທີ່ເລືອກແທນ,
    // ແລະ ໃສ່ Mach cache affinity hint ຕາມ.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Loop ຮັບ weak reference ເທົ່ານັ້ນ, source ຈັດການ lifecycle ຂອງຕົນເອງ.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // OS thread ປົບປະພົນບໍ່ຮັບ loop, ດັ່ງນັ້ນພຽງເພີ່ມ wakeup count,
    // ແລະ ໃສ້ work ສຳລັບ auxiliary drain.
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
    // Wakeup ທີ່ມາກ່ອນ loop reset ສູ່ idle, ຈະເຮັດໃຫ້ຮອບຕໍ່ໄປກາຍເປັນ non-blocking scan ທີ່ບໍ່ມີ kernel events
    // ດັ່ງນັ້ນ sender ຈະ wakeup ຕໍ່ເນື່ອງ ຈົນເຈັດກະພາບເຮັບ wakeup event ເຈັດຕອບ.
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

    // ຕົ້ນສະບັບພື້ນຖານບໍ່ stash kernel changes ເພື່ອໃດ, ດັ່ງນັ້ນ flush ບໍ່ submit ເພື່ອໃດ.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Bounded wait ຈະກັບຄືນເມື່ອ timer ເຈັດສຸດ ວ່າງຕົ້ນມັນຍັງບໍ່ສຳເລັດ.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclaim ປ່ອຍ buffer ທີ່ burst ທີ່ drain ແລ້ວເຊື່ອມໄວ້.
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

### ຄອຍຮຽກພື້ນຖານ ແລະ ການ wake ຂ້າມ thread

- `MacPlatform` ເຮັດ `Platform`, `probe_topo` ກັບຄືນ `MacTopo`, `new_driver` ສ້າງ `Rc<MacDriver>` ທີ່ bind ກັບ thread ປັດຈຸບັນ ແລະ `MacWake` ທີ່ສາມາດຖ່າຍຂ້າມ thread, ແລະ ປະຕິບັດພ້ອມທີ່ຈະ set thread ປັດຈຸບັນເປັນ `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` ໃຊ້ໄດ້ເທົ່າກັນ; `new_with_tick` ຮັບ wait tick ໂດຍກົງ.
- `MacDriver` ເຮັດ `IoDriver`, ສະເໜີ `flush_submit`, `submit_wait`, `reclaim_idle` ແລະ `local_wake`. `submit_wait(None)` ລໍຖ້າເຖິງ completion, wakeup ຫຼື signal, `Some(d)` ຍຶດຈຳກັດເວລາ wait; ຫຼັງຈາກ install tick, non-zero wait ຖືກ round up ເຖິງ tick, ບໍ່ມີ tick ຫຼື zero wait ຮັບເວລາດຽວເດີມ, timeout ທີ່ເກີນ `i32::MAX` ວິນາທີຈະຖືກ truncate.
- `MacDriver` ມີພ້ອມໄປດ້ວຍ `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ແລະ `register_aux_drain`. ເມື່ອ enable `net` ຈະສະເໜີ `ready_live_cnt`, `ready_seg_cnt`; ເມື່ອ enable `fs` ຈະສະເໜີ `fs_pool_started` ແລະ `fs_pool`.
- `AuxDrain::drain` ຫຼັງຈຳນວນ entries ທີ່ process ໃນ turn ນີ້. `submit_wait` ເຮັດ drain ສູດທັງທີ່ register ໄວ້ທັງກ່ອນ sleep ແລະ ຫຼັງ return, ດັ່ງນັ້ນ entries ທີ່ core thread push ເຂົ້າບໍ່ຈຳເປັນລໍ timer, entries ທີ່ thread ອື່ນ push ເຂົ້າຈະມາຮອດຮ່ວມກັບ wake.
- `MacWake` ສ້າງ `RemoteWake`, `wake` ສາມາດ call ໃນ thread ໃດກໍ່ໄດ້. ຫຼັງຈາກ handle ເປິດ, ການ call ກາຍເປັນ no-op; ເມື່ອ loop ປະເພດກຳລັງ run ຈະ set flag ຮ່ວມເທົ່ານັ້ນ, ເມື່ອປະເພດ idle ຈຶ່ງ trigger `EVFILT_USER`.

### ການຖອກຫາ topology ແລະ ໂມງ

- `MacTopo` ສ້າງ `Topology`, ຕື່ມ `hw.nperflevels` ແລະ `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, ຕັ້ງ level 0 ເປັນ performance core, ອື່ນໆເປັນ efficiency core; ເມື່ອບໍ່ມີ tree ນີ້ ຈະ fallback ໄປ `hw.logicalcpu`, `hw.ncpu` ແລະ `hw.physicalcpu`.
- `pin_current` ຕັ້ງ `QOS_CLASS_USER_INTERACTIVE` ຫຼື `QOS_CLASS_UTILITY` ຕາມປະເພດ core, ແລະ ເຂົ້າ cache affinity tag ໂດຍ `thread_affinity_policy`; `pin_verify` ຕື່ມ affinity policy ກັບຄືນ, ເມື່ອ kernel ບໍ່ support ການ query ຈຶ່ງໃຊ້ QoS hint ຂອງ thread ນີ້ທົດແທນ.
- `probe_page_byte` ອ່ານ `hw.pagesize` ກ່ອນ, ຖ້າ fail ຈະກັບໄປ `hio_buf::page_byte()`, ຄັ້ງສູນກັບ 4 KiB; `probe_low_power` ອ່ານ `HIO_LOW_POWER` ເທົ່ານັ້ນ, ຖṳກຫາຍ ຫຼື ເປັນ `0` ຄື `false`, ຈະບໍ່ກະຕຸ້ນ busy polling ເຖິງມີ probe ທີ່ fail.
- `profile_env` ກວມ base page, low power ແລະ preset ເປັນ `ProfileEnv`; macOS ບໍ່ມີ NUMA ແລະ cgroup, ພະລິດຕຳນອງສອງຕົ້ນນີ້ຄ້າງ close.
- `background_worker_init` ສາມາດໃສ່ໄປໃຫ້ `hio_exec::BlockingCfg::with_worker_init` ໂດຍກົງ; ເມື່ອ `MacDriver` ຖືກສ້າງ ໃຊ້ primitive ດຽວກັນເພື່ອ set thread ປັດຈຸບັນເປັນ interactive class. ທັງສອງໃຊ້ `pthread_set_qos_class_np` ເພື່ອ set thread ປັດຈຸບັນ, ຖ້າ fail ຈະຮັບສະເໜີ inherited class ເທົ່ານັ້ນ.
- `MacClock` ສ້າງ `Clock`, `now_ns` ແລະ `mono_now_ns` ຕື່ມ `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. ໂມງນີ້ supply ດ້ວຍ commpage, ການ sample ບໍ່ເຂົ້າ syscall, ແລະ ຮັກສາ monotonic ໃນ process lifetime.
- module `platform` ມີພຽງໃນ macOS build, `IS_NATIVE` ເປັນ true ສະເໝີ.

### ແຖບ hardware adaptive

- Page size ແກ້ວໂຮງ `hw.pagesize`, `io_align` ໃຊ້ `max(4 KiB, page_byte)`; 16 KiB page ຂອງ Apple Silicon ດັ່ງນັ້ນຈຶ່ງກຳກັດ direct I/O buffer ແລະ preallocation range ພ້ອມກັນ.
- Event loop ໂດຍປົບປະພົນຮັບ precise wait ຂອງ caller; ເມື່ອ `new_with_tick` ໃສ່ non-zero tick, bounded timeout ຖືກ round up ເຖິງ tick, zero timeout ຍັງເຮັດພຽງ non-blocking scan ເຕົ້າດຽວ.
- P/E cores ຖືກກຳນົດໂດຍ `hw.perflevel*`, ເມື່ອຫາຍ ທັງໝົດກັບໄປ performance core; event loop ໃຊ້ interactive class, blocking threads ສາມາດ install utility class, ການ set ສາມາດ fail ໄດ້ແນວໃນ runtime, threads ທີ່ມີ core binding ແລ້ວຈະຮັບສະເໜີ core class ຂອງມັນ.
- Low power ຖືກຖາວອນໂດຍ starter ຜ່ານ `HIO_LOW_POWER` (ບໍ່ຫວ່າງ ແລະ ບໍ່ແມ່ນ `0` ຄື enable); ຫຼັງຈາກ set ລະດັບ, runtime ຈະ force `Interrupt` ແລະ ປິດ NAPI, macOS backend ຈະບໍ່ຊອກເຫວີ້ battery state ເອງ.

### Socket ງົງໄປ ແລະ buffer

ຕ້ອງເປີດ feature `net`.

- `UnboundSock` ຫມັງ descriptor ທີ່ຍັງບໍ່ຖືກ loop ໃດຮັບເອົາ, ສ້າງ `AsRawFd` ແລະ `AsFd`, ສາມາດເບິ່ງ protocol family ແລະ type ໂດຍ `domain`, `sock_type`, ແລະ move ຕາມຄ່າລ່າງ core ໄດ້.
- `MacSock` ແມ່ນ socket ທີ່ loop ຮັບເອົາແລ້ວ, ໃຫ້ `raw_fd`, `domain`, `sock_type` ແລະ `AsRawFd`. ຕຶກນີ້ບໍ່ສາມາດ move ຂ້າມ thread, ເມື່ອ drop ຈະສູບ slot ຄວາມພ້ອມກັບຄືນ.
- `MacBufPool` ແລະ `MacManagedBuf` ແມ່ນຊື່ເອກະສັນຂອງ `hio_buf::ManagedBufPool` ແລະ `ManagedBuf` ຕາມລຳດັບ, ໂດຍໃຊ້ການຈັດການດຽວກັນກັບ backend ອື່ນໆ. ກຸ່ມບັບເຟີສະໜອງ `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` ແລະ `mapped_byte_cnt`; ບັບເຟີສະໜອງ `len`, `cap`, `is_empty`, `class`, `as_slice` ແລະຈັດການ `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ແລະ `SetLen`.
- `MacDriver` ຈັດການ `NetDriver`, ສະໜອງ `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ແລະ `sock_drop` ແບບປົກກະຕິ. ເມື່ອສ້າງ descriptor ໃໝ່ ຈະຕັ້ງເປັນ non-blocking, `FD_CLOEXEC` ແລະ `SO_NOSIGPIPE` ຢ່າງເປັນເອກະພາບ, ແລະນຳໃຊ້ address reuse, `TCP_NODELAY`, ບັບເຟີຮັບສົ່ງ ແລະ `IPV6_V6ONLY` ຕາມ `SockCfg`. ຍັງມີ `suspend_sock` ແລະ `resume_sock`: ເມື່ອຢ
- ການ encode ບຸລັດຈະຂຽນໄປ `sin_len` ຫຼື `sin6_len`; ເວລາ decode ຈະກວດສອບຄວາມຍາວພໍກົງກັບ address family ແລະ variant ທີ່ກົງກັນກ່ອນ, ຈຶ່ງຕື່ມ field.

### ການສົ່ງ TCP ແລະ sendfile

- ເມື່ອເປີດ feature `tcp`, `MacDriver` ຈະສ້າງ `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ແລະ `tcp_shutdown`.
- `tcp_connect_with` ເອີ້ນ `connectx` ເພື່ອສົ່ງ packet ທຳອິດໄປພ້ອມກັບ SYN; ເມື່ອ kernel ປະຕິເສດຈະຖ່າຍຄວາມຜິດນັ້ນຂຶ້ນໂດຍກົງ, ບໍ່ລອງໃໝ່ຜ່ານ `connect` ທົ່ວໄປ ເພື່ອບໍ່ໃຫ້ທັບເຊັນເຫດຜົນເດີມ. ຫຼັງຈາກການສ້າງການເຊື່ອມຕໍ່ແບブ asynchronous ສຳເລັດແລ້ວ ຈະໃຊ້ `SO_ERROR` ແຍກຄວາມສຳເລັດອອກຈາກການຖືກປະຕິເສດ.
- ການ read/write ເປັນ vector ໃຊ້ `readv` ແລະ `writev`; `iovec` ບໍ່ເກີນ 16 ຈະວາງໃນ stack, ເກີນໄປ ຈະ move ໄປ heap ແລະ ຖືກຈຳກັດໂດຍ `IOV_MAX`. `tcp_send_zc` ໃນ Darwin ບໍ່ມີ zero-copy path, ເຮັດດຽວກັບ `tcp_send`.
- `tcp_recv_managed` ຕື່ມ byte hint ທີ່ມາຮ່ວມກັບ readiness event, ເມື່ອຈຳເປັນ ຈະໃຊ້ `FIONREAD` ແລະ `MSG_PEEK` ເທື່ອດຽວເພື່ອກວດຢູ່ອີກຄັ້ງ, ຈຶ່ງ borrow ບັບທີ່ນ້ອຍສຸດຈາກ pool; ເມື່ອ hint ບໍ່ຖືກ ຈະສູບບັບກັບ pool ແລ້ວ sleep ໃໝ່.
- ເມື່ອເປີດໃຊ້ທັງ `fs` ແລະ `tcp` ພ້ອມກັນ, `MacDriver::send_file_fd` ຈະເກັບຈຸດເຂົ້າຂອງ raw descriptor ໄວ້, ດ້ານໃນຈະສົ່ງຕໍ່ໄປຍັງ shared skeleton `send_file_range`; `SendFileDriver::send_file_raw` ຈະວິເຄາະ file handle ໃຫ້ເປັນ descriptor ແລ້ວໃຊ້ຈຸດເຂົ້າດຽວກັນ. ການກວດສອບ, ການຫຼີກລ່ຽງ write bit ແລະການຈັດປະເພດຄວາມຜິດເກີດຂຶ້ນໃນ hio_reactor; crate ນີ້ຈະເຮັດ `sendfile` ພຽງຄັ້ງດຽວ: ສົ່ງປະລິມານທີ່ເຫຼືອໃນຄັ້ງດຽວ (`SendFileHost::TRANSFER_MAX` ແມ່ນ `u64::MAX`). Darwin ຈະຂຽນກັບ byte count ທີ່ສົ່ງໄປແລ້ວເມື່ອເກີດ `EAGAIN` ຫຼືຖືກຂັດຈັງຫວະດ້ວຍສັນຍານ, ຄ່ານີ້ຈະຖືກສົ່ງໃຫ້ skeleton ເປັນປະລິມານທີ່ຄືບໜ້າໃນຂັ້ນຕອນນີ້.
- ຄວາມຍາວເປັນສູນຈະສົ່ງຄືນ `Ok(0)` ກ່ອນການດຶງຂໍ້ມູນ: `sendfile` ຈະຕີຄວາມວ່າເປັນການສົ່ງໄປຈົນຮອດທ້າຍໄຟລ໌. ເມື່ອຄວາມຍາວຫຼາຍກວ່າສູນ, offset ທີ່ເກີນຂອບເຂດສູງສຸດຂອງ `off_t` ຈະລາຍງານ `InvalidInput`; ໄລຍະດັ່ງກ່າວຈະຖືກຕັດຢູ່ `off_t::MAX` ແລະຈະບໍ່ໝູນກັບເປັນ offset ຕິດລົບ. ຫຼັງຈາກການລໍຖ້າແຕ່ລະຄັ້ງຈະວິເຄາະ target descriptor ໃໝ່; handle ທີ່ຖືກປິດແລ້ວຈະສົ່ງຄືນ `EBADF` ກ່ອນເອີ້ນ kernel.

### ການ batch UDP ແລະ ECN

ຕ້ອງເປີດ feature `udp`.

- `MacDriver` ຈັດການ `UdpDriver`, ລວມມີການຕັ້ງຄ່າແບບ synchronous (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), ການຮັບສົ່ງ packet ດຽວ ແລະ batch ແບບ asynchronous (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ແລະເສັ້ນທາງໄວແບບ non-blocking (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- ຂອບເຂດສູງສຸດຂອງ batch ໜຶ່ງຂຶ້ນກັບຄວາມຈຸຂອງ batch. `recvmsg_x` ແລະ `sendmsg_x` ຈະແກ້ໄຂສັນຍານເທື່ອທຳອິດໃນເວລາໃຊ້ຜ່ານ `dlsym(RTLD_DEFAULT, ...)` ໃນ thread ທີ່ loop ເຮັດວຽກ ແລະເກັບໄວ້ໃນ thread-local unit; ດັ່ງນັ້ນຈຸດເຂົ້າຂອງ batch ຈຶ່ງບໍ່ອ່ານ atomic. ເມື່ອສັນຍານບໍ່ມີ ຫຼືສົ່ງຄືນ `ENOSYS`, `ENOTSUP` ຫຼື `EOPNOTSUPP` ຈະຫຼຸດລົງໃຊ້ `recvmsg` ແລະ `sendmsg` ແບບ packet ຕໍ່ packet. ການສ້າງແບບ debug ສາມາດຕັ້ງ `HIO_MAC_UDP_NO_MSG_X` ເພື່ອບັງຄັບໃຫ້ໃຊ້ເສັ້ນທາງ fallback; ຕົວຜັນ ແລະສັນຍານຈະຖືກອ່ານເທື່ອໜຶ່ງຕາມ thread ຂອງ loop.
- `udp_send_connected` ແລະ `try_send_connected` ຈະຂ້າມທີ່ຢູ່ຈຸດໝາຍເມື່ອໃຊ້ກັບ socket ທີ່ເຊື່ອມຕໍ່ແລ້ວ ເພື່ອຫຼີກລ່ຽງບໍ່ໃຫ້ XNU ປະຕິເສດດ້ວຍ `EISCONN` ເມື່ອມີການລະບຸທີ່ຢູ່ຢ່າງຊັດເຈນ; `udp_recv_connected` ແລະ `try_recv_connected` ຈະຂ້າມທີ່ຢູ່ຈຸດເລີ່
- `MsghdrX` ຖືກ declare ຕາມ `struct msghdr_x` ຂອງ XNU, compile-time assertion ຈະ fix offset ຂອງແຕ່ລະ field ຂອງ `msghdr` ທີ່ public ແລະ overall size, alignment ໃສ່ກັບ structure ນີ້.
- ຕຶ່ງ recv ຈະໃຊ້ `IP_RECVTOS` ຫຼື `IPV6_RECVTCLASS` ເພື່ອຕື່ມ traffic class ຂອງແຕ່ລະດອກ, ເອົາ 2 bit ຕ່ຳເປັນ ECN codepoint; `set_tos_ecn` ຈະຂຽນໄປ `IP_TOS` ແລະ `IPV6_TCLASS` ແຍກກັນ.
- ການ batch send ຂອງ connected socket ຈະໃຊ້ `getpeername` ຕື່ມ peer ກ່ອນ ແລ້ວ compare ຕາມແຕ່ລະດອກ, ເມື່ອບໍ່ match ຈະ report `EISCONN`, ເພື່ອກ້າມຕ້ານ `sendmsg_x` ນັ່ງແນ່ ignore destination address ໃນ connected fast path.
- `set_gro` ຈະຮັບ request ແຕ່ບໍ່ເຮັດ coalesce, `gso_max_seg` ຫຼັງກັບ 1; `udp_send_gso` ຈະນຳແຕ່ລະ segment ຂອງກັນເປັນ datagram ແຍກກັນໄປໃຫ້ batch call.

### Socket ດ້ານ Unix

ຕ້ອງເປີດ feature `uds`.

- `MacDriver` ສ້າງ `UdsDriver`, ໃຫ້ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ແລະ `uds_shutdown`.
- Path ຕ້ອງເປັນ filesystem path ທີ່ບໍ່ຫວ່າງ: abstract name ທີ່ byte ທຳອິດເປັນ NUL ຈະຖືກປະຕິເສດ, internal NUL ແລະ path ທີ່ຍາວຜ່ານ `sun_path` ພ້ອມ NUL ຕັ້ງທ້າຍກໍ່ error ດຽວກັນ; ເວລາ encode ຈະຂຽນ `sun_len`, ຄວາມຍາວເກີບ address family, path ແລະ NUL ຕັ້ງທ້າຍ.
- `uds_bind` ເມື່ອຮອດ `EADDRINUSE` ຈະໃຊ້ datagram probe ເຊື່ອມຕໍ່ path ນັ້ນກ່ອນ: ພຽງ stale entry ທີ່ຍັງເປັນ socket file ແລະ ຫຼັງກັບ `ECONNREFUSED` ເທົ່ານັ້ນ ຈະຖືກລ້າງອອກ ແລ້ວ retry, active listener, ໄຟລ໌ປົກກະຕິ, ດອກເຕີ ແລະ symbolic link ຈະເຫມືອງຢູ່ເດີມ.

### ການປ່ອຍເຊັນເດວທີ່ອອກເຮື່ອນ

- handle ຂອງ directory watch ແລະ mount watch ເມື່ອຖືກທຳລາຍໃນຂະນະທີ່ loop state ກຳລັງຖືກຍືມ, ຈະສົ່ງ slot ແລະ descriptor ໄປໃຫ້ deferred queue ຂອງ thread ທີ່ເປັນ thread-local `hio_slab::DeferQueue`, ເພື່ອປິດໃນ `submit_wait` ຮອບຕໍ່ໄປ; descriptor ຈະຄ້າງເປີດໄວ້ຈົນກວ່າ `EV_DELETE` ຈະສຳເລັດ, ເພື່ອຫຼີກລ່ຽງ directory watch ໃໝ່ທີ່ໃຊ້ symbol ຂອງ descriptor ໂຕດຽວກັນຫຼັງຈາກລຶບ.
- `MacSignal` ເມື່ອຖືກທຳລາຍໃນຂະນະທີ່ loop state ກຳລັງຖືກຍືມ, ຈະດັນ slot ແລະ generation mark ເຂົ້າໃສ່ deferred queue ຂອງ thread, ແລ້ວໃຫ້ `submit_wait` ຮອບຕໍ່ໄປເປັນຜູ້ດຳເນີນການປ່ອຍ slot, `EV_DELETE` ແລະ ຫຼຸດ arm count ໃນລະດັບ process; ເມື່ອປິດ loop, ຈະຖອຍ queue item ທີ່ຍັງຄ້າງຢູ່ໃນ loop ນີ້ໂດຍກົງ, ເພາະວ່າ shutdown ໄດ້ປ່ອຍຊັບພະຍາກອນທັງໝົດແລ້ວ.
- ເມື່ອ socket release queue ຫວ່າງ, ຈະ skip weak reference downgrade ແລະ ownership comparison, idle round ບໍ່ຈ່າຍ overhead ສ່ວນນີ້ອີກ.
- `MacDirWatch` ສ້າງແຕ່ເຫດການ dirt ໃນລະດັບໄດເຣັກທໍຣີເທົ່ານັ້ນ (`name` ເປັນຄ່າຫວ່າງ, ບໍ່ມີການຈັດສັນ heap), ຝ່າຍທີ່ເອີ້ນໃຊ້ຈະຮ່ວມມືກັບ `FsBulkDirDriver` ເພື່ອສະແກນຄືນໃໝ່; `EVFILT_VNODE` ຂອງ XNU ບໍ່ໃຫ້ຊື່ໄຟລ໌ຍ່ອຍ, ດັ່ງນັ້ນ handle ຈຶ່ງບໍ່ບັນທຶກເສັ້ນທາງ ແລະ ກໍບໍ່ມີສະຖານະ snapshot. ເມື່ອສັບສະໝັກແຕ່ `RENAME`, ກໍຈະສັບສະໝັກ `NOTE_WRITE` ຂອງໄດເຣັກທໍຣີໄປພ້ອມກັນ, ເຮັດໃຫ້ການປ່ຽນຊື່ຂອງເອກະສານໃນໄດເຣັກທໍຣີສ້າງຄຳແນະນຳໃຫ້ສະແກນຄືນໃໝ່ `RenameTo` ທີ່ມີຊື່ຫວ່າງໜຶ່ງຄັ້ງ.
- ການສະແກນ `getfsstat` ຂອງຕາຕະລາງ mount ແລະ `pathconf` ຂອງແຕ່ລະຈຸດ mount ລ້ວນແຕ່ໄວ້ໃຫ້ `MacDriver::fs_pool` ຈັດການ; ການເອີ້ນທີ່ blocking ໃນ network mount ຫຼື external volume ທີ່ຢູ່ໃນສະຖານະ suspend ຈະບໍ່ເຮັດໃຫ້ thread ຂອງ event loop ຄັງ.
- ການຕິດຕາມການ mount ໃນ `mount_watch_open` ຈະສະບັບ `EVFILT_FS` ກ່ອນ, ເທື່ອທຳອິດຂອງ `mount_watch_next` ສ້າງ baseline ເທົ່ານັ້ນ; ຫຼັງຈາກນັ້ນແຕ່ລະຮອບຈະລ້າງ `dirty` ກ່ອນ ແລ້ວຖອດ snapshot ໃໝ່ມາປະສົມປະສານຄວາມແຕກຕ່າງ, ຖ້າບໍ່ມີການປ່ຽນແປງຈຶ່ງ suspend; ແຈ້ງເຕືອນທີ່ມາຮອດລະຫວ່າງ snapshot ຈະເຮັດໃຫ້ຮອບຕໍ່ໄປຕື່ນຂຶ້ນທັນທີ ບໍ່ແມ່ນຖືກກັ່ນຕອງ. ການລໍຖ້າຂະໜານກັນໃນ handle ດຽວກັນ ຈະແທ່ງເລກ snapshot ຕາມລຳດັບການສະເດັດ, snapshot ເກົ່າທີ່ຟື້ນຕົວຫຼັງ snapshot ຟື້ນສົ່ງ ຈະຖືກປ່ອຍ ແລະ ບໍ່ຍ້ອມກັບ baseline.
- ການລໍຖ້າໂຕໂອຣ ຈະສະບັບ waker ຕາມ wait token: ການລໍຖ້າຄັ້ງທຳອິດໃຊ້ inline, ເມື່ອມີການແຂ່ງຂັນຈຶ່ງໃຊ້ `GenSlab<Waker>` ເປັນຄັ້ງ; ການຍົກເລີກລ້າງພຽງພັນທະຂອງຕົນເອງ, ເຫດການຈະຕື່ນການລໍຖ້າທັງໝົດທີ່ຍັງຄົງຢູ່, `pending` ຍັງຄົງແມ່ນຕົວລໍຖ້າພຽງໜຶ່ງທີ່ນຳໄປ; ເຂດການລໍຖ້າການ mount ຈະສະບັບ `WaitSet` ຕາມຕົວລໍຖ້າ, ການລໍຖ້າຂະໜານກັນ ແລະ ການຍົກເລີກ ລ້າງພຽງພັນທະຂອງຕົນເອງ.
- `dir_watch_close` ແລະ `mount_watch_close` ຈະກວດສອບ owner ຂອງ handle, ການເອີ້ນຂ້າມ `MacDriver` ຈະຄືນຄ່າ `InvalidInput`; handle ທີ່ຖືກ consume ແລ້ວຍັງຄົງຖືກ release ໂດຍ loop ຂອງ owner ໃນຂັ້ນຕອນ destruct.

### ການດຳເນີນໄຟລ໌ ແລະ ໂປງດິນ

ຕ້ອງເປີດ feature `fs` ຫຼື `watch`; ການສະແກນ directory ແລະ ຕາຕະລາງ mount ຂອງ `watch` ງື່າຍໃຊ້ disk pool ໜ່ວຍດຽວກັນ.

- `MacFile` ໃຫ້ `raw_fd`, `AsRawFd` ແລະ `Debug`. Descriptor ຖືກເກັບໄວ້ເປັນ `Rc<OwnedFd>`, ການດຳເນີນທີ່ຍັງຢູ່ໃນ process ຈະຮັກສາ clone ຂອງຕົນເອງ, ຫຼັງຈາກ cancel future ແລະ drop handle ກໍ່ຍັງປິດໂດຍ owner ທີ່ສຸດທ້າຍ.
- `hio_fsblock::FsPool` ຖືກເປີດໂດຍ `MacDriver::fs_pool` ຕາມຄວາມຕ້ອງການ. `submit` ກັບຄືນ `FsFuture`, `submit_batch` ກັບຄືນ `Vec<FsFuture<R>>` ທີ່ຈັດຕາມ input order, output ທັງໝົດເປັນ `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ແລະ `worker_qos` ໃຊ້ສຳລັບ observation.
- `FsOp` ໃຫ້ `nop`, `callback`, ແລະ unsafe constructor `read_at`, `write_at` ທີ່ຕ້ອງການໃຫ້ caller ຮັບປະກັນວ່າ descriptor ແລະ buffer ຍັງຢູ່. ເມື່ອ future ຖືກ drop ກ່ອນກວ່າ, ຈະ short-circuit ດ້ວຍ cancel flag ຂອງ ring slot, payload ທີ່ຖືກລ່າງຈະ park ຢູ່ຂ້າງ slot, ແລ້ວ core thread ຈະ release ເມື່ອ drain completion events.
- ລະຫວ່າງ core ແລະ worker thread ແມ່ນ SPSC ring 2 ແຖບ ມີ 256 slots, index 2 ຕົວ ຕົວແຕ່ລະເອົາ cache line 128 ບາຍໜຶ່ງ; worker thread ກ່ອນ sleep ແລະ core thread ກ່ອນ knock bell ຈະເຮັດ `SeqCst` fence ທັງສອງ, ເພື່ອກ້າມ reordering ຂອງ store ແລະ load ໃນ ARM64 ທີ່ເຮັດໃຫ້ຫາຍ wake. Worker thread ຈະ catch panic ຂອງ operation ແລະ publish error completion, ເພື່ອກ້າມ ring slot ຖືກຫາຍໄປໂດຍຕະຫຼອດການ.
- `MacDriver` ເຮັດ `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ປົບປະພົນ `file_drop`, ລວມທັງ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin ບໍ່ມີ `O_DIRECT`, `Cap::direct_io` ເປັນ true, ເມື່ອ open ຈະໃຊ້ `F_NOCACHE` ປິດ unified buffer cache ຂອງ descriptor ນັ້ນ, ຍືດຫວ່າງ hint ນີ້ຈະເຮັດໃຫ້ open fail; `no_cache` ຈະພະຍາມປິດ cache ເທົ່ານັ້ນ. Read/write ປົບປະພົນໃຊ້ `pread` ແລະ `pwrite` ໃສ່ worker thread, single length ບໍ່ເກີນ `i32::MAX`; handle ທີ່ມີ `O_APPEND` ໃຊ້ `write` ແທນ, ເພາະ XNU ຈະ drop append semantics ໃນ `pwrite`.
- `SyncMode::Data` ແລະ `SyncMode::Barrier` ຂອງ `file_sync` ຈະໃຊ້ `F_BARRIERFSYNC`, `SyncMode::Full` ຈະໃຊ້ `F_FULLFSYNC`; ເມື່ອ volume ບໍ່ support ແປກສັ່ງທີ່ກົງກັນ ຈະ fallback ໄປ `fsync`. `fs_sync_dir` ຈະ open ດອກເຕີດ້ວຍ `O_DIRECTORY` ແລ້ວ run `F_FULLFSYNC`.
- `file_alloc` ຈະ round `[off, off + len)` ໂດຍ `io_align` ກ່ອນ, ກາຍນັ້ນໃຊ້ `F_PREALLOCATE` ແລະ `F_PEOFPOSMODE` reserve ເຖິງ target end, ກ່ອນທັງໝົດຕ້ອງ continuous, ຖ້າ fail ຈະລະ continuous ແລ້ວລອງຄືນ; ເມື່ອ round ຈະເຂົ້າໃນ `i64::MAX` ຈະຮັບ interval ດຽວເດີມໃຫ້ range check ກຳນົດ, ຂໍ້ຄວາມທີ່ເລີ່ມຕົ້ນແລ້ວ out-of-bounds ຈະກັບຄືນ invalid input, ບໍ່ wrap around.
- Descriptor ທີ່ open ໂດຍ `F_NOCACHE` ບໍ່ຜ່ານ unified cache, read/write buffer ແລະ file range ຄວນຢູ່ `io_align` boundary; buffer ທາງ ແກ້ວໂຮງ `hio_buf::AlignedBuf`, `file_advise` ໃຊ້ `F_RDAHEAD` ເປີດ sequential pre-read, `Advise::DontNeed` ຈະກັບຄືນໂດຍກົງ.

### ການ build ຄ້າງກັນ non-macOS

ໃນ non-macOS target, ຈະບໍ່ compile driver, network ແລະ file modules, `platform` module ກໍບໍ່ມີ, crate ຮັບສະເໜີພຽງ root module ຫວ່າງ. Upper-level workspace ດັ່ງນັ້ນສາມາດ cross-platform compile ແລະ check ໄດ້ໃນ Linux, Windows ແລະ ອື່ນ.
