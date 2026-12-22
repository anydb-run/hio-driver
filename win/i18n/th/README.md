[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

backend Windows ของ hio runtime สำหรับ toolchain MSVC ใช้งาน completion port และ `IoRing` ของ Windows 11 โดยตรง ให้บริการ topology กลุ่มโปรเซสเซอร์ การปลุกข้ามเธรด TCP UDP Unix domain socket และ file primitive ต่อ execution loop แบบ single-core

completion port ของ Windows ไม่แยกประเภทเหตุการณ์ การ wait ครั้งเดียวสามารถ reap completion record ได้หลายรายการพร้อมกัน `hio_win` สร้าง private port ที่ concurrency เป็น 1 ให้แต่ละ loop และรวม submit reap และ wake เข้ากับเธรดเดียวกัน เมื่อ logical processor เกิน 64 ตัว affinity จะ encode ตาม processor group สำหรับ file layer บน Windows 11 จะส่ง completion event ของ `IoRing` ผ่าน `NtAssociateWaitCompletionPacket` เข้า port เดียวกัน kernel รุ่นเก่าและ operation ที่ไม่รองรับจะ fallback ไปใช้ Overlapped

## จุดเด่นหลัก

- กลุ่มโปรเซสเซอร์หลายตัว: `WinTopo` อ่าน core NUMA node และ group affinity ผ่าน `GetLogicalProcessorInformationEx` และกรอง processor ที่ process ใช้ไม่ได้ผ่าน `GetProcessGroupAffinity` ตัวระบุ CPU encode เป็น `group_no << 6 | bit_in_group` และเรียก `SetThreadGroupAffinity` ตอน placement
- completion slot แบบ zero-allocation: operation ที่ค้างแต่ละตัวใช้ slot ขนาด 64 ไบต์ cache-line aligned 32 ไบต์แรกตรงกับ `OVERLAPPED` 64-bit พอดี kernel ส่ง address กลับมาคือ address ของ slot โดยตรง page base address cache ขนาด 4KB จะ resolve address กลับเป็น slot address ที่แปลกปลอมหรือหมดอายุจะถูก discard โดยไม่ dereference `GetQueuedCompletionStatusEx` ครั้งเดียว reap ได้สูงสุด 256 รายการ
- wake แบบไม่มี syscall: `WinWake` ใช้ shared flag แบบ 3 state คือ running, notified, idle เพื่อประสาน sender กับ target loop เมื่อ target loop ยัง run อยู่หรือมี pending notification อยู่จะเปลี่ยนแค่ atomic flag เท่านั้น เมื่อ target เข้าสู่ idle จึงใช้ `PostQueuedCompletionStatus` ส่ง wake record
- lazy resolution ของ extended pointer: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` ทั้งหมด query ต่อ address family ครั้งเดียวในแต่ละ loop และ cache ผลลัพธ์ แม้แต่ตอน fail ตอน init ใช้ `XP1_IFS_HANDLES` probe แต่ละ address family ถ้ารองรับให้ตั้ง `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` กับ `FILE_SKIP_SET_EVENT_ON_HANDLE` การ sync complete จะไม่ส่ง record
- managed receive: `tcp_recv_managed` เริ่มจาก `WSARecv` ขนาด 0 ไบต์เพื่อรอ readable โดยไม่ใช้ buffer จากนั้นอ่านจำนวนไบต์ที่ readable ผ่าน `FIONREAD` borrow size class ที่ใกล้เคียงที่สุดตาม hint แล้วอ่านเข้าครั้งเดียว
- UDP segmentation และ coalescing: `UDP_SEND_MSG_SIZE` ให้ USO (UDP Segmentation Offload) ฝ่าย sender สูงสุด 512 segment ต่อครั้ง IPv4 payload upper limit 65507 ไบต์ IPv6 65487 ไบต์ `UDP_RECV_MAX_COALESCED_SIZE` เปิด URO (UDP Receive Offload) `UDP_COALESCED_INFO` และ traffic class decode จาก `WSAMSG` control buffer ด้วย boundary check ตอน adopt socket จะปิด ICMP port unreachable error reporting ด้วย `SIO_UDP_CONNRESET`
- Unix domain socket: streaming socket แบบ `AF_UNIX` ตั้งแต่ Windows 10 เป็นต้นมา path encode เป็น UTF-8 และลงท้ายด้วย NUL ปฏิเสธ path ว่าง abstract name NUL ในตัว และ path ที่ยาวเกินไป client จะ bind address ว่าง 3 ไบต์ก่อน connect เมื่อเจอ `WSAEADDRINUSE` จะลบเฉพาะ stale socket file ที่ยังเป็น reparse point และ probe connect คืนค่า `WSAECONNREFUSED`
- file และ directory primitive: `IoRing` บน Windows 11 รับผิดชอบ positioned read/write และ flush append write metadata operation และ kernel รุ่นเก่าใช้ Overlapped; การ block เช่น open timeout path, rewrite length, enumerate directory ส่งต่อให้ single-threaded `FsOffload` ที่ start ตอนใช้ครั้งแรก `TransmitFile` ส่ง file range เข้า socket ครั้งละไม่เกิน 0x7FFF_FFFE ไบต์

## Feature gate

| Feature | เปิดตาม | ความสามารถใหม่                                                                                          |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Feature ว่างโดย default | ไม่มี | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | ไม่มี | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, implementation ของ `NetDriver` |
| `tcp`      | `net` | `TcpDriver` implementation, `AcceptEx`/`ConnectEx` connect, vector I/O, managed receive |
| `udp`      | `net` | `UdpDriver` implementation, batch I/O 64 packet, USO/URO, ECN |
| `uds`      | `net` | `UdsDriver` implementation, `AF_UNIX` path encoding และ stale path reclaim |
| `fs`       | ไม่มี | `WinFile`, `IoRingSummary`, `FsDriver` implementation, `IoRing` probe และ `FsOffload` |
| `signal`   | ไม่มี | `WinSignal`, `SignalDriver` implementation, `simulate_ctrl_event` |

เมื่อเปิด `fs` และ `tcp` พร้อมกัน `WinDriver` จะ implement `SendFileDriver` เพิ่ม และให้ `send_file_handle` กับ `send_file_raw` ใช้ `TransmitFile` ส่งข้อมูลจาก file ไปยัง socket

## File layout

- `src/lib.rs`: module organization feature gate และ public export ที่ crate root
- `src/error.rs`: `WinError` และ conversion ไป `io::Error`
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, slot table, page address cache และ completion port reap
- `src/topo.rs`: `WinTopo`, processor group และ NUMA probe, `WinClock`, `mono_now_ns`
- `src/wake.rs`: 3-state awake flag และ `PostQueuedCompletionStatus` wake implement `WinWake`
- `src/ioring.rs`: `IoRing` dynamic loading, `IoRingBridge`, `IoRingSummary` และ wait completion packet association
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock extension cache และ address encoding
- `src/tcp.rs`: `TcpDriver` implementation, `AcceptEx`/`ConnectEx`, vector I/O, managed receive และ `TransmitFile`
- `src/udp.rs`: `UdpDriver` implementation, batch I/O, USO/URO control message และ per-packet fallback
- `src/uds.rs`: `UdsDriver` implementation, local address encoding และ stale path reclaim
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` และ Overlapped file primitive
- `src/signal.rs`: console event subscription และ `WinSignal`
- `examples/wake_cancel.rs`: ตัวอย่างข้ามเธรด wake, aux drain, staged submit และ idle reclaim

## Usage และ interface

ตัวอย่าง runnable เต็มรูปแบบต่อไปนี้ตรงกับ `examples/wake_cancel.rs`:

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

### Base driver และการปลุกข้ามเธรด

- `WinPlatform` implement `Platform`, `probe_topo` คืนค่า `WinTopo`, `new_driver` สร้าง `Rc<WinDriver>` ที่ bind กับเธรดปัจจุบัน และ `WinWake` ที่ส่งข้ามเธรดได้; `WinDriver::new` ใช้ได้เทียบเท่า
- `WinDriver` implement `IoDriver`: `flush_submit` จะ drain aux source และ signal delivery ก่อน เปิด `fs` แล้วจะ flush ring queue เพิ่ม; `submit_wait(None)` รอจนกว่าจะ complete, wake หรือ signal, `Some(d)` กำหนด timeout, zero duration ทำ non-blocking reap แค่ครั้งเดียว; `reclaim_idle` reclaim slot page, orphan payload และ stale weak hook ที่ idle; มี `has_dirty_reclaim`, `raw_poll_handle` และ `local_wake` เพิ่ม
- `WinDriver` มี `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` และ `nop_with_buf` ในตัว; เปิด `net` แล้วมี `wsa_ext_query_cnt` เพิ่ม
- `AuxDrain::drain` คืนค่าจำนวน item ที่จัดการในรอบนี้ `submit_wait` จะ drain source ที่ register ไว้หนึ่งครั้งก่อนเข้า kernel และอีกครั้งหลัง return ดังนั้น item ที่ core thread push ไม่จำเป็นต้องรอ timer แต่ item ที่เธรดอื่น push จะมาถึงพร้อม wake
- `WinWake` implement `RemoteWake`, `wake` เรียกจากเธรดใดก็ได้ หลัง handle ปิดแล้วเรียกจะเป็น no-op; เมื่อ target loop ยัง run อยู่หรือมี pending notification อยู่จะเปลี่ยนแค่ shared flag เท่านั้น เมื่อ target idle จึงส่ง wake record `post_cnt` นับจำนวนการส่งที่เข้า kernel จริง

### Topology probe และ clock

- `WinTopo` implement `Topology` อ่าน core, NUMA node และ processor group กรองตาม group ที่ process ใช้ได้ และ sort `allowed_cpu_li` ตาม node, physical core, เลขลำดับ `pin_current` bind เธรดปัจจุบันด้วย group affinity, `pin_verify` อ่าน group number และ mask กลับมาตรวจสอบ
- `WinClock` implement `Clock` ทั้ง `now_ns` และ `mono_now_ns` อ่าน performance counter; frequency อ่านและ cache แค่ครั้งแรกที่ query แปลงค่าใช้ 128-bit intermediate เพื่อหลีกเลี่ยง overflow
- module `platform` มีเฉพาะ build บน Windows เท่านั้น `IS_NATIVE` เป็น always true

### Generic socket และ buffer

ต้องเปิด feature `net`

- `UnboundSock` encapsulate descriptor ที่ยังไม่ได้ belong กับ loop ใด implement `AsRawSocket` และ `AsSocket` ดู protocol family และ type ได้ผ่าน `domain`, `sock_type` และส่งข้ามเธรดแบบ by-value ได้
- `WinSock` คือ socket ที่ loop adopt แล้ว มี `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` และ `is_bound` implement `AsRawSocket`; เปิด `tcp` แล้ว implement `AsKtlsFd` เพิ่ม ตอน drop จะ cancel operation ที่ค้างของ handle นี้ก่อน แล้วค่อย close descriptor
- `WinBufPool` ให้ `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` และ `mapped_byte_cnt`; `WinManagedBuf` ให้ `len`, `cap`, `is_empty`, `class`, `as_slice` และ implement `Deref<[u8]>` กับ `AsRef<[u8]>`
- `WinDriver` implement `NetDriver` ให้ `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` และ `sock_close` socket ทุกตัวจะ open แบบ overlapped non-inherit และตั้ง non-blocking; ตอน adopt จะ bind กับ port ของ loop ปัจจุบัน และ apply address reuse, `TCP_NODELAY`, send/receive buffer และ `IPV6_V6ONLY` ตาม `SockCfg`

### TCP transport

- เปิด feature `tcp` แล้ว `WinDriver` จะ implement `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` และ `tcp_shutdown`
- `tcp_accept_unbound` รับ connection ด้วย `AcceptEx` descriptor ใหม่จะ open อยู่นอก port สามารถ migrate ไป core อื่นก่อน adopt ได้; `tcp_connect` กับ `tcp_connect_with` connect ด้วย `ConnectEx` ตัวหลังจะส่ง packet แรกพร้อม handshake
- vector I/O ใช้ inline `WSABUF` 16 ตัวเป็น boundary เกินนั้นจะ move ไป heap; `tcp_send_zc` เหมือน `tcp_send` overlapped send เองไม่ copy buffer ของ caller
- `tcp_recv_managed` รอ readable ด้วย `WSARecv` ขนาด 0 ไบต์ อ่าน `FIONREAD` แล้ว borrow pool block ขนาดเล็กที่สุดตาม hint; เมื่อข้อมูลถูก reader อื่น拿走จะ return pool block และรอใหม่
- เปิด `fs` และ `tcp` พร้อมกัน `WinDriver::send_file_handle` กับ `SendFileDriver::send_file_raw` จะใช้ `TransmitFile` ส่งแบบ chunk ขนาดไม่เกิน 0x7FFF_FFFE ไบต์ต่อ chunk; ถ้า file จบก่อนจะ return จำนวนไบต์ที่ส่งแล้ว

### UDP batch และ segmentation

ต้องเปิด feature `udp`

- `WinDriver` implement `UdpDriver` ครอบคลุม sync config (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet และ batch I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) และ non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)
- batch หนึ่งสูงสุด 64 datagram, segmented send สูงสุด 512 segment `gso_max_seg` อ่าน `UDP_SEND_MSG_SIZE` เพื่อตรวจสอบว่า provider รองรับ USO หรือไม่ ถ้ารองรับจะคืนค่า payload budget ทั้งก้อน มิฉะนั้นคืนค่า 1; ถ้าไม่รองรับ segment หรือเกิน limit จะ fallback เป็น per-packet send
- `set_gro` เปิด/ปิด receive coalescing ด้วย `UDP_RECV_MAX_COALESCED_SIZE`; provider ที่ไม่รองรับจะเพิกเฉยต่อ setting นี้ control buffer ของ receive message จะ validate ทีละตัวตาม length และ offset ถ้าถูกตัดหรือเสียหายจะหยุด decode
- `set_tos_ecn` เขียน `IP_TOS` สำหรับ IPv4 และ `IPV6_TCLASS` สำหรับ IPv6; ฝั่ง receiver อ่าน traffic class ที่แนบมาผ่าน `IP_RECVTOS` หรือ `IPV6_RECVTCLASS` และเอา 2 bit ต่ำสุดเป็น ECN code point
- datagram socket ตอน adopt จะตั้ง `SIO_UDP_CONNRESET = FALSE` เพื่อป้องกัน ICMP port unreachable ปรากฏเป็น `WSAECONNRESET` ใน receive ถัดไป; เปิด `IP_RECVTOS` พร้อมกัน IPv6 เปิด `IPV6_RECVTCLASS` กับ `IP_RECVTOS` เพิ่ม

### Unix domain socket

ต้องเปิด feature `uds`

- `WinDriver` implement `UdsDriver` ให้ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` และ `uds_shutdown`
- path ต้อง encode เป็น UTF-8 filesystem path ได้; path ว่าง, abstract name ที่ byte แรกเป็น NUL, NUL ในตัว, และ length รวม NUL ท้ายที่ใส่ไม่ลงใน `sun_path` จะถูกปฏิเสธ
- Windows ต้องการให้ target socket ของ `ConnectEx` มี local address ก่อน ดังนั้น client จะ bind address ว่าง 3 ไบต์ก่อน; `AcceptEx` ทุกครั้งรับจะ reserve address storage ทั้งสองฝั่งเต็มและ margin ที่ doc ต้องการ
- `uds_bind` เจอ `WSAEADDRINUSE` จะตรวจสอบ entry นั้น: ลบเฉพาะ socket file ที่ยังเป็น reparse point และ probe connect คืนค่า `WSAECONNREFUSED` เท่านั้น; active listener, ธรรมดา file, directory และ symbolic link จะคงอยู่ตามเดิม

### File operation และ zero-copy send

ต้องเปิด feature `fs`

- `WinFile` implement `AsRawHandle` กับ `Debug` handle เก็บใน `Rc<OwnedHandle>` operation ที่ค้างแต่ละตัวถือ clone ของตัวเอง ยกเลิก future และ drop ค่าแล้วผู้ถือสุดท้ายยังจะปิด
- `WinDriver` implement `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, และ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`
- `file_read_at` กับ `file_write_at` จะ submit ไป `IoRing` ถ้าได้; append write และ file handle ที่ไม่รองรับจะเปลี่ยนไปใช้ Overlapped; `file_sync` ใช้ ring flush ก่อน ถ้า fail จะส่งให้ `FsOffload`; `file_set_len` กับ `file_alloc` ใช้ `SetFileInformationByHandle` พร้อม `FileEndOfFileInfo` และ `FileAllocationInfo` โดยตัวหลังขยาย reservation เท่านั้น ไม่ shrink; `file_advise` ไม่เปลี่ยนข้อมูล return success โดยตรง
- `overlapped_read_at` กับ `overlapped_write_at` บังคับใช้ completion port path เพื่อ pin fallback branch บน kernel ที่รองรับ ring ให้ตรวจสอบได้ `fs_offload_pending_cnt` กับ `fs_offload_orphan_cnt` observe task ที่ยังไม่เสร็จกับ task ที่ cancel แต่ยังไม่ reap
- `FsOffload` จะ start ตอน block file call ครั้งแรก single-thread ทำงาน open, sync, set length, preallocate, metadata และ directory operation; task ส่งผ่าน channel ผล completion พร้อม wake หนึ่งครั้งกลับเข้า loop loop terminate จะปิด channel ก่อนแล้วจึงรอ thread จบ
- `ioring_info` คืนค่า `Option<IoRingSummary>` ซึ่ง `version`, `sq_size`, `cq_size` และ `can_read`, `can_write`, `can_flush`, `can_cancel` อธิบาย ring ปัจจุบัน; `ioring_sentinel_cnt` กับ `ioring_cqe_cnt` นับ wake record กับ completion item ถ้า ring ไม่ใช้ได้ทุก operation จะคงใช้ Overlapped fallback

### Console signal

ต้องเปิด feature `signal`

- `WinSignal` คือ console event subscription handle `WinDriver` implement `SignalDriver`: `signal_supported` คืนค่า `SignalSet::SHUTDOWN` ครอบคลุม interrupt, exit, close, logoff และ terminate (`CTRL_CLOSE_EVENT` map เป็น `SignalKind::Close`, `SignalKind::Hangup` มีเฉพาะ Unix return unsupported ที่นี่); `signal_open` validate request set, `signal_next` รอ delivery ถัดไป handle อ้าง loop ของตัวเองแบบ weak เท่านั้น หลัง loop destroy แล้วเรียกจะ return error; ใช้ handle นี้ผ่าน driver ของ loop อื่นจะถูกลดสิทธิ์ `signal_close` release แบบ idempotent ก่อนเปิด handle ใหม่จะ reap historical delivery ก่อน event จะไม่ replay กลับ

### Non-Windows cross-build

target ที่ไม่ใช่ Windows จะไม่ compile module ของ driver, network, file และ signal export เฉพาะ `WinError` กับ `From<WinError> for io::Error` เท่านั้น module `platform` ก็ไม่มี workspace ฝั่งบนจึง compile และ check cross-platform บน Linux, macOS และ environment อื่นได้
