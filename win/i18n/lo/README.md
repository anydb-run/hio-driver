[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

ບັກແອນອັດຕາ Windows ຂອງ hio runtime, ເອົາເປັນເປົ້າໝາຍ MSVC toolchain, ລວມທັງອີງເບືອນ I/O Completion Ports ແລະ Windows 11 `IoRing`, ໃຫ້ topology ຂອງ processor group, ຄັ້ງແລ້ງຂ້າມ thread, TCP, UDP, Unix domain socket ແລະ file primitive ຕໍ່ loop ຂອງ single-core execution.

I/O Completion Ports ຂອງ Windows ບໍ່ແຍກແຍະແບບເລືອດ, ຕໍາຫລາຍ 1 ກໍລັກສະນະລໍ່ລະ໊າຍ ສາມາດຕັດຕອບຄືນ completion ຫລາຍໜຸ່ງພ້ອມກັນໄດ້. `hio_win` ສ້າງ private port ຄວາມແຮງຂະໜານ 1 ຕໍ່ loop ຕໍ່ໜຸ່ງ, ລວມ submit, ຕັດຕອບຄືນ ແລະ ຄັ້ງແລ້ງລົງເທົ່າ thread ງົດດຽວ; ເມື່ອ logical processor ຫລາຍກວ່າ 64 ໜຸ່ງ, affinity ຖືກ encode ແບບ processor group. ແຖບ file ໃນ Windows 11 ບັນທຶກ completion event ຂອງ `IoRing` ເຂົ້າ port ງົດດຽວຜ່ານ `NtAssociateWaitCompletionPacket`, kernel ເດີມ ແລະ operation ທີ່ບໍ່ໄດ້ຮັບການຮອງຮັບ ຈະໄປຮອບກັບ Overlapped.

## ຄຸນສົມບັດຫຼັກ

- ຫຼາຍ processor group: `WinTopo` ອ່ານ processor core, NUMA node ແລະ group affinity ຜ່ານ `GetLogicalProcessorInformationEx`, ແລະໃຊ້ `GetProcessGroupAffinity` ເພື່ອກັ່ນຕອງ processor ທີ່ process ບໍ່ສາມາດໃຊ້ໄດ້; CPU identifier ຖືກ encode ເປັນ `group_no << 6 | bit_in_group`, ເວລາ place ຈະເອີ້ນ `SetThreadGroupAffinity`.
- Slot ສຳຫຼຸດທີ່ບໍ່ຕ້ອງ allocation: operation ທຸກໜຸ່ງທີ່ກຳລັງໄປໃຊ້ slot ໜຸ່ງ 64 ໄບຕ, ຕັ້ງໃສ່ cache line; 32 ໄບຕ ທຳອິດກວມ 64-bit `OVERLAPPED` ຈັງໃສ່, ສະຖານທີ່ທີ່ kernel ອອກແຈ້ງກັບຄືນມາ ຄືສະຖານທີ່ຂອງ slot ເອງ; page base address cache 4KB ຈະ resolve ສະຖານທີ່ກັບຄືນເປັນ slot, ສະຖານທີ່ທີ່ບໍ່ແມ່ນຂອງຕົນ ຫຼື ຕາມເວລາ ຈະຖືກ ຍ້ອຍ ໂດຍບໍ່ dereference. ເທື່ອໜຸ່ງ `GetQueuedCompletionStatusEx` ສາມາດກ່ອນໄດ້ຫຼາຍສຸດ 256 ໜຸ່ງ.
- Wake ທີ່ບໍ່ຕ້ອງ sys call: `WinWake` ໃຊ້ shared flag ສາມສະຖານະ running, notified, ແລະ idle ເພື່ອປະສານສູນ sender ແລະ target loop; ເມື່ອ target loop ກຳລັງ run ຫຼື ມີ pending notification ຢູ່ແລ້ວ ຈະປັບແຕ່ atomic flag ເທົ່ານັ້ນ, ສະເພາະເມື່ອ target ເຂົ້າສູ່ idle ເປັນກາງ ຈຶ່ງໃຊ້ `PostQueuedCompletionStatus` ເພື່ອ post wake record.
- Extended pointer lazy resolution: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` ທັງໝົດ query ເທື່ອໜຸ່ງໃນແຕ່ລະ loop ຕາມ address family ແລະ cache ຜົນ, ຖ້າ fail ກໍ cache ດ້ວຍ. ເວລາ init ຈະ probe ແຕ່ລະ address family ດ້ວຍ `XP1_IFS_HANDLES`, ຖ້າຮອງຮັບ ຈະຕັ້ງ `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` ແລະ `FILE_SKIP_SET_EVENT_ON_HANDLE`, synchronous completion ຈະບໍ່ post record ອີກ.
- Managed receive: `tcp_recv_managed` ໃຊ້ zero-byte `WSARecv` ລໍ່ readable ກ່ອນ, ບໍ່ໃຊ້ buffer; ຫລັງຈາກນັ້ນໃຊ້ `FIONREAD` ອ່ານຈຳນວນໄບຕ readable, ຕາມ hint ຈະຊື້ນ size class ທີ່ໃກ້ສຸດ, ຈຶ່ງອ່ານເຂົ້າທັງໜຸ່ງໃນເທື່ອດຽວ.
- UDP segmentation ແລະ coalescing: `UDP_SEND_MSG_SIZE` ໃຫ້ send-side segmentation (USO), ເທື່ອໜຸ່ງຫຼາຍສຸດ 512 segment, IPv4 payload cap 65507 ໄບຕ, IPv6 ເປັນ 65487 ໄບຕ; `UDP_RECV_MAX_COALESCED_SIZE` ເປີດ receive-side coalescing (URO), `UDP_COALESCED_INFO` ແລະ traffic class ຖືກ decode ຈາກ `WSAMSG` control buffer ດ້ວຍ boundary validation. ເວລາ adopt socket ຈະໃຊ້ `SIO_UDP_CONNRESET` ຕັດ ICMP port unreachable error reporting ໃຫ້ສິ້ນ.
- Unix domain socket: ຕັ້ງແຕ່ Windows 10 ມາ `AF_UNIX` stream socket, path ຖືກ encode ເປັນ UTF-8 ແລ້ວ end ດ້ວຍ NUL, ຍ້ອຍ empty path, abstract name, internal NUL ແລະ path ທີ່ຍາວເກີນໄປ; client ຕ້ອງ bind three-byte empty address ກ່ອນ connect. ເມື່ອພົບ `WSAEADDRINUSE` ຈະ delete ສະເພາະ stale socket file ທີ່ຍັງເປັນ reparse point ແລະ probe connection ກັບຄືນມາເປັນ `WSAECONNREFUSED` ເທົ່ານັ້ນ.
- File ແລະ directory primitive: `IoRing` ຂອງ Windows 11 ບຳລຸງ position read/write ແລະ flush, append write, metadata operation ແລະ kernel ເດີມ ຈະໄປ Overlapped; blocking call ເຊັ່ນ open timeout path, ປັບແຕ້ງ length, enumerate directory ຈະໃຫ້ thread ງົດດຽວຂອງ `FsOffload` ທີ່ start ເມື່ອໃຊ້ຄັ້ງທຳອິດ. `TransmitFile` ສົ່ງ file range ເຂົ້າ socket, ເທື່ອໜຸ່ງຫຼາຍສຸດ 0x7FFF_FFFE ໄບຕ.

## ການຄວບຄຸມ feature

| ຊື່ feature     | ເປີດຕາມ | ຄວາມສາມາດທີ່ເພີ່ມຂຶ້ນ                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| feature ເກົ່າ default | ບໍ່ມີ | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | ບໍ່ມີ       | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, ລັກສະນະຂອງ `NetDriver`                           |
| `tcp`      | `net`    | ລັກສະນະຂອງ `TcpDriver`, ສ້າງ connection ດ້ວຍ `AcceptEx`/`ConnectEx`, vector I/O, managed receive                                   |
| `udp`      | `net`    | ລັກສະນະຂອງ `UdpDriver`, batch I/O 64 ບົດ, USO/URO, ECN                                                         |
| `uds`      | `net`    | ລັກສະນະຂອງ `UdsDriver`, `AF_UNIX` path encoding ແລະ reclaim stale path                                                  |
| `fs`       | ບໍ່ມີ       | `WinFile`, `IoRingSummary`, ລັກສະນະຂອງ `FsDriver`, probe `IoRing` ແລະ `FsOffload`                            |
| `signal`   | ບໍ່ມີ       | `WinSignal`, ລັກສະນະຂອງ `SignalDriver`, `simulate_ctrl_event`                                             |

ເມື່ອເປີດ `fs` ແລະ `tcp` ພ້ອມກັນ, `WinDriver` ຈະສ້າງ `SendFileDriver` ທີ່ເພີ່ມ, ແລະໃຫ້ `send_file_handle` ແລະ `send_file_raw`, ໃຊ້ `TransmitFile` ເພື່ອສົ່ງ file ໄປ socket.

## ໂຄງສ້າງໄຟລ໌

- `src/lib.rs`: ການຈັດ module, feature gate ແລະ public export ຂອງ crate root.
- `src/error.rs`: `WinError` ແລະ conversion ໄປ `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, slot table, page address cache ແລະ completion port harvest.
- `src/topo.rs`: `WinTopo`, processor group ແລະ NUMA probe, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: three-state wake flag ແລະ `PostQueuedCompletionStatus` wake, ສ້າງ `WinWake`.
- `src/ioring.rs`: `IoRing` dynamic load, `IoRingBridge`, `IoRingSummary` ແລະ wait completion packet association.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock extension cache ແລະ address encoding.
- `src/tcp.rs`: ລັກສະນະຂອງ `TcpDriver`, `AcceptEx`/`ConnectEx`, vector I/O, managed receive ແລະ `TransmitFile`.
- `src/udp.rs`: ລັກສະນະຂອງ `UdpDriver`, batch I/O, USO/URO control message ແລະ per-packet fallback.
- `src/uds.rs`: ລັກສະນະຂອງ `UdsDriver`, local address encoding ແລະ reclaim stale path.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` ແລະ Overlapped file primitive.
- `src/signal.rs`: console event subscription ແລະ `WinSignal`.
- `examples/wake_cancel.rs`: cross-thread wake, auxiliary drain, staged submit ແລະ idle reclaim demo.

## ການນຳໃຊ້ ແລະ interface

ຕົວຢ່າງເຕັມທີ່ສາມາດ run ໄດ້ຕໍ່ໄປ ແກ້ໄຂໃຫ້ກັບ `examples/wake_cancel.rs`:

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

### ດຽວນພື້ນຖານ ແລະ ການຕື່ນຂ້າມ thread

- `WinPlatform` ສ້າງ `Platform`, `probe_topo` ກັບຄືນມາເປັນ `WinTopo`, `new_driver` ສ້າງ `Rc<WinDriver>` ທີ່ bind ກັບ thread ທີ່ກຳລັງ run ແລະ `WinWake` ທີ່ສາມາດ move ຂ້າມ thread; `WinDriver::new` ສາມາດໃຊ້ພ້ອມກັນໄດ້.
- `WinDriver` ສ້າງ `IoDriver`: `flush_submit` ຄືນ drain auxiliary source ແລະ signal delivery, ເມື່ອເປີດ `fs` ຈະ flush ring queue ອີກ; `submit_wait(None)` ລໍ່ໄດ້ຈົນກວ່າ completion, wake ຫຼື signal, `Some(d)` ກຳນົດເວລາລໍ່, zero-time ຈະເຮັດ non-blocking harvest ເທື່ອດຽວ; `reclaim_idle` ຍ້ອຍ idle slot page, orphan payload ແລະ stale weak hook; ອີກທັງໃຫ້ `has_dirty_reclaim`, `raw_poll_handle` ແລະ `local_wake`.
- `WinDriver` ມີ `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` ແລະ `nop_with_buf`; ເມື່ອເປີດ `net` ຈະໃຫ້ `wsa_ext_query_cnt`.
- `AuxDrain::drain` ກັບຄືນມາເປັນຈຳນວນ entry ທີ່ດຳເນີນໄປໃນຮອບນີ້. `submit_wait` ຄືນ drain registered source ເທື່ອໜຸ່ງກ່ອນເຂົ້າ kernel ແລະ ເທື່ອໜຸ່ງຫລັງກັບຄືນ, ດັ່ງນັ້ນ entry ທີ່ core thread ຕື່ນເຂົ້າ ບໍ່ຕ້ອງລໍ່ timer, entry ທີ່ thread ອື່ນຕື່ນເຂົ້າ ຈະມາຮອດພ້ອມ wake.
- `WinWake` ສ້າງ `RemoteWake`, `wake` ສາມາດເອີ້ນໄດ້ໃນ thread ເປັນແນວໃດກໍໄດ້. ຫລັງຈາກ handle ຖືກປິດ ການເອີ້ນຈະກາຍເປັນ no-op; ເມື່ອ target loop ກຳລັງ run ຫຼື ມີ pending notification ຢູ່ແລ້ວ ຈະປັບແຕ່ shared flag, ສະເພາະ target idle ເປັນກາງ ຈຶ່ງ post wake record. `post_cnt` ຈັດງົບ post ທີ່ເຂົ້າ kernel ຈິງ.

### ການສອດເບິ່ງ topology ແລະ ໂມງ

- `WinTopo` ສ້າງ `Topology`, ອ່ານ processor core, NUMA node ແລະ processor group, ກັ່ນຕອງຕາມ process available group, ແລະ sort `allowed_cpu_li` ດ້ວຍ node, physical core, ແລະ number. `pin_current` ໃຊ້ group affinity ມູງ thread ທີ່ກຳລັງ run, `pin_verify` ອ່ານກັບ group number ແລະ mask ທົບທວນ.
- `WinClock` ສ້າງ `Clock`, `now_ns` ແລະ `mono_now_ns` ທັງສອງອ່ານ performance counter; frequency ຖືກອ່ານເມື່ອ query ຄັ້ງທຳອິດ ແລະ cache, ການແປງໃຊ້ 128-bit intermediate value ເພື່ອຫຼີກລ່ຽງ overflow.
- `platform` module ມີພຽງເວລາ build ໃນ Windows ເທົ່ານັ້ນ, `IS_NATIVE` ເປັນ true ມື່ນໆ.

### ຊອັກເຊັດ ແລະ buffer ທົ່ວໄປ

ຕ້ອງເປີດ feature `net`.

- `UnboundSock` ປົກຄຸມ descriptor ທີ່ຍັງບໍ່ໄດ້ຖືກ loop ເອົາໄປ, ສ້າງ `AsRawSocket` ແລະ `AsSocket`, ສາມາດເບິ່ງ protocol family ແລະ type ດ້ວຍ `domain`, `sock_type`, ແລະ ສາມາດ move ຂ້າມ thread ໂດຍ value.
- `WinSock` ເປັນ socket ທີ່ loop ໄດ້ adopt ໄປແລ້ວ, ໃຫ້ `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` ແລະ `is_bound`, ສ້າງ `AsRawSocket`; ເມື່ອເປີດ `tcp` ຈະສ້າງ `AsKtlsFd` ອື່ນ. ເວລາ drop ຄືນ cancel operation ທັງໝົດຂອງ handle ແລ້ວປິດ descriptor.
- `WinBufPool` ໃຫ້ `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ແລະ `mapped_byte_cnt`; `WinManagedBuf` ໃຫ້ `len`, `cap`, `is_empty`, `class`, `as_slice`, ແລະ ສ້າງ `Deref<[u8]>` ແລະ `AsRef<[u8]>`.
- `WinDriver` ສ້າງ `NetDriver`, ໃຫ້ `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ແລະ `sock_close`. socket ທັງໝົດ ເປີດແບບ overlapped, non-inheritable ແລະ ຕັ້ງເປັນ non-blocking; ເວລາ adopt ຈະ bind ກັບ loop port ແລະ apply address reuse, `TCP_NODELAY`, send/receive buffer ແລະ `IPV6_V6ONLY` ຕາມ `SockCfg`.

### ການສົ່ງໄຂ່ວນ TCP

- ເມື່ອເປີດ feature `tcp`, `WinDriver` ສ້າງ `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ແລະ `tcp_shutdown`.
- `tcp_accept_unbound` ໃຊ້ `AcceptEx` ຮັບ, descriptor ໃໝ່ ເປີດຢູ່ນອກ port, ສາມາດ move ໄປ core ອື່ນກ່ອນ adopt; `tcp_connect` ແລະ `tcp_connect_with` ໃຊ້ `ConnectEx` ສ້າງ connection, ທ້ອງຖານສຸດ ສົ່ງ packet ທຳອິດພ້ອມ handshake.
- Vector I/O ຈຳກັດດ້ວຍ 16 inline `WSABUF`, ວ່າງໄປແລ້ວ ລື່ນໄປໃສ່ heap; `tcp_send_zc` ຄືກັບ `tcp_send`, overlapping send ເອງບໍ່ copy caller buffer ອີກແລ້ວ.
- `tcp_recv_managed` ລໍ່ readable ດ້ວຍ zero-byte `WSARecv`, ອ່ານ `FIONREAD` ແລ້ວຕາມ hint ຈະຊື້ນ pool block ຂະໜາດນ້ອຍສຸດ; ຖ້າຂໍ້ມູນຖືກ reader ອື່ນນຳໄປແລ້ວ ຈະກັບ pool block ຕາມ ແລ້ວລໍ່ອີກ.
- ເມື່ອເປີດ `fs` ແລະ `tcp` ພ້ອມກັນ, `WinDriver::send_file_handle` ແລະ `SendFileDriver::send_file_raw` ໃຊ້ `TransmitFile` ສົ່ງແບບ chunk, ເທື່ອໜຸ່ງຫຼາຍສຸດ 0x7FFF_FFFE ໄບຕ; ຖ້າ file ສິ້ນກ່ອນ ຈະກັບຄືນຈຳນວນໄບຕທີ່ສົ່ງແລ້ວ.

### ການປະມວນຜົນລະບົບ ແລະ ການແບ່ງໄຂ່ວນ UDP

ຕ້ອງເປີດ feature `udp`.

- `WinDriver` ສ້າງ `UdpDriver`, ລວມ sync config (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet ແລະ batch I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ແລະ non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Batch ໜຸ່ງຫຼາຍສຸດ 64 datagram, segmentation send ຫຼາຍສຸດ 512 segment. `gso_max_seg` ອ່ານ `UDP_SEND_MSG_SIZE` ທົບທວນວ່າ provider ຮອງຮັບ USO ຫຼືບໍ່, ຖ້າຮອງຮັບ ກັບຄືນ payload budget ທັງໝົດ, ບໍ່ຮອງຮັບ ກັບຄືນ 1; error ທີ່ບໍ່ຮອງຮັບ segmentation ຫຼື ວ່າງ cap ຈະ auto fallback ເປັນ per-packet send.
- `set_gro` ໃຊ້ `UDP_RECV_MAX_COALESCED_SIZE` ເປີດ receive coalescing; provider ທີ່ບໍ່ມີແນວ ຈະ ignore setting ນີ້. Receive message control buffer ຖືກ validate ຕາມ length ແລະ offset ຕາມລຳດັບ, ຖ້າ truncated ຫຼື corrupt ຈະຢຸດ decode.
- `set_tos_ecn` ສຳລັບ IPv4 ຕັ້ງ `IP_TOS`, ສຳລັບ IPv6 ຕັ້ງ `IPV6_TCLASS`; ຕາມ receive ທາງ ຈະໂຍກ traffic class ຈາກ `IP_RECVTOS` ຫຼື `IPV6_RECVTCLASS` ແລ້ວເອົາ 2 bit ລຸ່ມສຸດເປັນ ECN code point.
- Datagram socket ເວລາ adopt ຕັ້ງ `SIO_UDP_CONNRESET = FALSE` ເພື່ອຕ້ານ ICMP port unreachable ຮາງ `WSAECONNRESET` ໃນ receive ທາງຫລັງ; ສະຫງວນ `IP_RECVTOS` ພ້ອມກັນ, IPv6 ເຊີ່ມ `IPV6_RECVTCLASS` ແລະ `IP_RECVTOS`.

### ຊອັກເຊັດ ຊ່ອງ Unix

ຕ້ອງເປີດ feature `uds`.

- `WinDriver` ສ້າງ `UdsDriver`, ໃຫ້ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ແລະ `uds_shutdown`.
- Path ຕ້ອງ encode ໄດ້ເປັນ UTF-8 filesystem path; empty path, abstract name ທີ່ byte ທຳອິດເປັນ NUL, internal NUL, ແລະ length ທີ່ຮວມ trailing NUL ວ່າງ `sun_path` ທັງໝົດຖືກຍ້ອຍ.
- Windows ຕ້ອງການວ່າ target socket ຂອງ `ConnectEx` ຕ້ອງມີ local address ກ່ອນ, ດັ່ງນັ້ນ client ຈະ bind three-byte empty address ກ່ອນ; `AcceptEx` ເທື່ອໜຸ່ງ reserve address storage ທັງສອງຂ້າງ ແລະ margin ທີ່ documentation ຕ້ອງການ.
- `uds_bind` ເມື່ອພົບ `WSAEADDRINUSE` ຈະກວດ entry: ສະເພາະ socket file ທີ່ຍັງເປັນ reparse point ແລະ probe connection ກັບຄືນມາເປັນ `WSAECONNREFUSED` ຈຶ່ງຖືກ delete ກ່ອນ retry; active listener, regular file, directory ແລະ symlink ທັງໝົດຮັບປະກັນໄວ້ດັ່ງເດີມ.

### ການປະຕິບັດງານ file ແລະ zero-copy send

ຕ້ອງເປີດ feature `fs`.

- `WinFile` ສ້າງ `AsRawHandle` ແລະ `Debug`. Handle ຖືກເກັບເປັນ `Rc<OwnedHandle>`, operation ທຸກໜຸ່ງທີ່ກຳລັງໄປ ຫລຸກ clone ເອງ, ຄືນ cancel future ແລະ drop ລາຄາ ຫລັງຈາກນັ້ນ ຍັງມີ owner ທ້ອງຖານສຸດປິດ.
- `WinDriver` ສ້າງ `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ແລະ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` ແລະ `file_write_at` ຈະ submit ໄປ `IoRing` ເມື່ອມີແນວ, append write ແລະ file handle ທີ່ບໍ່ຮອງຮັບ ຈະໄປ Overlapped; `file_sync` ໃຊ້ ring flush ກ່ອນ, fail ແລ້ວ ໄປຫາ `FsOffload`; `file_set_len` ແລະ `file_alloc` ໃຊ້ `SetFileInformationByHandle` ດ້ວຍ `FileEndOfFileInfo` ແລະ `FileAllocationInfo`, ທ້ອງຖານສຸດ ມີແຕ່ expand reservation ບໍ່ shrink; `file_advise` ບ
- `overlapped_read_at` ແລະ `overlapped_write_at` ບັງຄັບໃຊ້ completion port path, ເພື່ອໃຫ້ fallback branch ຖືກ pin ໃນ kernel ທີ່ຮອງຮັບ ring ເພື່ອທົບທວນ. `fs_offload_pending_cnt` ແລະ `fs_offload_orphan_cnt` ຄວບຄຸມ task ທີ່ຍັງບໍ່ສຳເລັດ ແລະ task ທີ່ຖືກ cancel ແລ້ວ ແຕ່ຍັງບໍ່ຖືກ harvest.
- `FsOffload` ເປີດເມື່ອ blocking file call ຄັ້ງທຳອິດ, thread ງົດດຽວດຳເນີນ open, sync, ປັບແຕ້ງ length, pre-alloc, metadata ແລະ directory operation; task ຖືກສົ່ງຜ່ານ channel, ຜົນການສຳເລັດ ແລະ wake ເທື່ອໜຸ່ງກັບຄືນ loop, ເມື່ອ loop ຕົກລົງ ຄືນປິດ channel ກ່ອນ await thread ຕົກ.
- `ioring_info` ກັບຄືນມາເປັນ `Option<IoRingSummary>`, ໃນນັ້ນ `version`, `sq_size`, `cq_size` ແລະ `can_read`, `can_write`, `can_flush`, `can_cancel` ໃຫ້ຂໍ້ມູນ ring ຕາມປັດຈຸບັນ; `ioring_sentinel_cnt` ແລະ `ioring_cqe_cnt` ຈັດງົບ wake record ແລະ completion item. ເມື່ອ ring ບໍ່ມີແນວ ການດຳເນີນການທັງໝົດ ກັບຄືນໄປ Overlapped fallback.

### ສັນຍານ console

ຕ້ອງເປີດ feature `signal`.

- `WinSignal` ເປັນ console event subscription handle, `WinDriver` ສ້າງ `SignalDriver`: `signal_supported` ກັບຄືນມາເປັນ `SignalSet::SHUTDOWN`, ກວມ interrupt, exit, close, logoff ແລະ terminate (`CTRL_CLOSE_EVENT` ຖືກ map ເປັນ `SignalKind::Close`, `SignalKind::Hangup` ມີພຽງ Unix ເທົ່ານັ້ນ, ທີ່ນີ້ກັບຄືນມາເປັນບໍ່ຮອງຮັບ); `signal_open` ທົບທວນ request set, `signal_next` ລໍ່ລະ໊າຍ delivery ຄັ້ງຕໍ່ໄປ. Handle ຫລຸກ weak ref loop ທີ່ສະຫງວນ, ເມື່ອ loop ຖືກ destroy ການເອີ້ນ ກັບຄືນມາເປັນ error; ໃຊ້ handle ນີ້ຜ່ານ driver ຂອງ loop ອື່ນ ຈະຖືກຍ້ອຍ, `signal_close` ຮັບປະກັນ idempotent ເປີດ subscription. ກ່ອນເປີດ handle ໃໝ່ ຄືນ harvest historical delivery ກ່ອນ, event ຈະບໍ່ replay ໄປຫາ handle ໃໝ່ນັ້ນ.

### ການ cross-build ທີ່ບໍ່ແມ່ນ Windows

ເມື່ອ target ບໍ່ແມ່ນ Windows ຈະບໍ່ compile driver, network, file ແລະ signal module, ສະຫງວນແຕ່ export `WinError` ແລະ `From<WinError> for io::Error`, `platform` module ກໍບໍ່ມີ. ດັ່ງນັ້ນ upper workspace ສາມາດ complete cross-platform compile ແລະ check ໃນ environment ເຊັ່ນ Linux, macOS ໄດ້.
