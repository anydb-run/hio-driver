# hio_epoll

Linux backend แบบ readiness ของ hio runtime ใช้ descriptor เดียวของ `epoll` รองรับ event loop แบบ single-core ให้บริการ cross-thread wakeup, topology กับ clock, socket readiness management, TCP, UDP, Unix domain sockets, file operations, signal monitoring และ `sendfile`

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) ใช้ crate นี้ได้โดยตรง หรือในโหมดอัตโนมัติเมื่อเคอร์เนลไม่รองรับ `io_uring` (เช่น เวอร์ชันต่ำกว่า 5.1) หรือสิทธิ์ในคอนเทนเนอร์มีข้อจำกัด ก็สามารถกลับมาใช้ crate นี้ได้ ทั้งสองใช้ประเภทสาธารณะชุดเดียวกันกับสัญญาไดรเวอร์ของ [hio_trait](https://docs.rs/hio_trait) โปรโตคอลชั้นบนจึงไม่จำเป็นต้องรู้ตัวว่าเบื้องหลังใช้จริง

`epoll` ไม่สามารถขับเคลื่อนไฟล์ธรรมดาได้ การเรียกที่เกี่ยวข้องกับ disk จะส่งต่อให้ shared disk pool threads ที่ start แบบ on-demand และ completion events จะกลับเข้า event loop เมื่อ wake

## ฟีเจอร์หลัก

- Event loop แบบ single-descriptor: สร้าง loop ด้วย `epoll_create1`, เก็บ readiness ด้วย `epoll_pwait2` แบบ nanosecond timeout (kernel เก่าจะ fallback ไป `epoll_wait` แบบ roundup เป็น millisecond), ทุกรอบสูงสุด 128 events, หลัง reclaim ว่างจะคง slot ไว้ 32
- การกระตุ้นแบบขอบ: เมื่อรับโซกเก็ตจะลงทะเบียนความสนใจการอ่าน `EPOLLIN | EPOLLET | EPOLLRDHUP` เพียงครั้งเดียว ฝั่งอ่านแบบขอบจะรายงานเฉพาะการเปลี่ยนสถานะจริงเท่านั้น `EPOLLET` มีผลตามรายการที่ลงทะเบียน ไม่ตามบิตเหตุการณ์ ดังนั้นความสนใจการเขียน `EPOLLOUT` ก็เป็นการกระตุ้นแบบขอบเช่นกัน: เมื่อผู้เขียนหยุดครั้งแรกจะถูกรวมเข้ากับรายการลงทะเบียนเดียวกันและคงอยู่ถาวร หลังจากนั้นทุกครั้งที่เขียนแล้วเจอ `EAGAIN` เคอร์เนลจะรายงานขอบที่เขียนได้ใหม่ การหยุดเขียนในสภาวะคงจะไม่สร้าง `EPOLL_CTL_MOD` อีก แต่ละโซกเก็ตบันทึกแพทเทิร์นความสนใจที่เคอร์เนลลงทะเบียนไว้ และแก้ไขการลงทะเบียนเฉพาะเมื่อติดตั้งครั้งแรกเท่านั้น หากการแก้ไขล้มเหลวจะล้างบิตพร้อมใช้ในแคชและส่งข้อผิดพลาดไปให้การรอครั้งถัดไป จะไม่นับว่าเป็นพร้อมใช้เด็ดขาด
- Read-side readiness cache gating: เมื่อ read ครั้งหนึ่งสั้นกว่า buffer capacity จะพิสูจน์ว่า socket ถูก drain แล้ว ล้าง `RD_READY` / `RD_ASSUMED` ทันที รอบ receive ถัดไปจะ stall ที่ `epoll_pwait2`; เมื่ออ่านเต็ม window จะคง cache bits ไว้ kernel แบบ edge-triggered จะไม่รายงาน readable state เดิมซ้ำ cache bits ทำให้รอบ receive ถัดไปเข้า kernel โดยตรงและไม่ stall ถาวร. ผล 0 byte (peer half-close) ก็คง cache bits ไว้ read ถัดไปจะ return 0 ต่อ. โมดูล doc ระบุ invariant นี้ไว้ว่า "drain ถึง `EAGAIN` หรือคงเต็ม window"
- แคชพร้อมใช้และการตรวจสอบรุ่น: ตัวหุ้มแฮนเดิลใช้ [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` ของเอนจินร่วมกัน ถือ `Rc<SockReady>` โดยตรง ช่องทางร้อนอ่านบิตจากแคช ไม่ยืมไดรเวอร์หรือไม่ค้นตาราง `SockReadyTable` ตรวจสอบรุ่น `ReadyKey` สำหรับแต่ละช่อง เหตุการณ์เคอร์เนลที่มาช้าจะไม่กระทบช่องที่ถูกปล่อยหรือนำกลับมาใช้ใหม่แล้ว
- Half-close และ stale error isolation: `EPOLLRDHUP` จดเป็น `RD_EOF` บอกเฉพาะว่า peer ปิด write-side ไม่ wake writer ที่รออยู่; เมื่อพบ `WouldBlock` จะล้าง cache bits กับ `RD_ERR` ที่ stale error ที่ยังอยู่จะถูก report โดย `EPOLLERR` รอบถัดไป
- Signal-free send: ทุก `send` path ใช้ `MSG_NOSIGNAL` โดยรวม peer reset จะ return เป็น error ไม่เกิด `SIGPIPE`
- Socket busy-polling: เมื่อ `DriverCfg.net_busy_poll_us` ไม่เป็นศูนย์ socket ที่ถูก adopt (รวม `sock_from_std_tcp` / `sock_from_std_udp`) จะ set `SO_BUSY_POLL` หนึ่งครั้ง และ set `SO_INCOMING_CPU` ตาม core ที่ calling thread อยู่ ให้ network stack คง soft interrupt ของการรับ packet ของ socket นี้ไว้ที่ core เดียวกัน. ถ้า kernel ไม่รองรับหรือปฏิเสธ option ใด จะคง default interrupt path ไว้ adoption ยังสำเร็จ
- Cross-thread wakeup: `EpollWake` ประกอบด้วย `eventfd` และ shared `AwakeFlag`. เมื่อ target loop ทำงานอยู่จะ set flag เท่านั้น เขียน counter เฉพาะเมื่อ target กำลังจะ sleep; wake หลัง loop ปิดจะเป็น no-op
- Clean round zero-borrow: signal arming state ถูก cache ใน `EpollDriver` เมื่อไม่มี listener ทั้งรอบจะ skip การ borrow signal state; thread-local deferred release queues สี่ตัวจะ check ว่างก่อน รอบว่างไม่ทำ weak-ref downgrade และไม่ borrow queue
- การ reuse ตารางสล็อตตามรุ่น: สล็อตสำหรับ directory / process / raw descriptor listener และ mount listener ถูกดูแลโดย `GenSlab` ของ [hio_slab](https://docs.rs/hio_slab) กำหนดตำแหน่ง O(1) ด้วย index และรุ่น เหตุการณ์จาก kernel ที่มาถึงล่าช้าจะไม่ตรงกับสล็อตที่ถูกปล่อยหรือใช้ซ้ำแล้ว
- การลงทะเบียนเฝ้าที่คงอยู่และแชร์: การเฝ้าไดเรกทอรีของไดรเวอร์ใช้ดิสคริปเตอร์ `inotify` ตัวเดียวร่วมกัน ลงทะเบียนครั้งแรกที่ใช้งาน จากนั้นติดตั้งความสนใจแบบหนึ่งครั้งซ้ำเท่านั้น เมื่อรอเสร็จสิ้นไม่เพิ่มหรือลดการลงทะเบียนในเคอร์เนล `LinuxDirWatch` ภายนอกลงทะเบียนดิสคริปเตอร์ของตัวเองในช่องแยกต่างหากทุกครั้งที่รอ เมื่อปิดจะปล่อยพร้อมดิสคริปเตอร์ แต่ละทางที่ทำงานพร้อมกันมี waker ของตัวเอง คิวปล่อยล่าช้าถือกรรมสิทธิ์ดิสคริปเตอร์ การถอนลงทะเบียนที่มาช้าจะไม่ลบการลงทะเบียนใหม่ที่ใช้นัมเบอร์เดียวกันโดยไม่ได้ตั้งใจ
- Reuse shared foundation: [hio_posix](https://docs.rs/hio_posix) ให้ file thread pool และ socket helper, [hio_linux_sys](https://docs.rs/hio_linux_sys) ให้ topology, clock, signal engine, batch directory scan, process spawn, shared memory, file watch และ raw descriptor polling Linux backend ทั้งสองใช้ implementation ชุดเดียวกัน
- คัดลอกศูนย์ในเคอร์เนล: เมื่อเปิดทั้ง `fs` และ `tcp` จะใช้งาน `SendFileHost` ส่งช่วงไฟล์ไปยังโซกเก็ตแบบสตรีมผ่าน `libc::sendfile` ขีดจำกัดสูงสุดต่อครั้งมาจาก `TRANSFER_MAX` ของฮุกนี้ (1 MiB) ก่อนเรียกแต่ละบล็อกจะตรวจบิตเขียนได้ในแคช หากยังไม่พร้อมจะหยุดรอ เมื่อบัฟเฟอร์ส่งเต็ม รอบการพร้อมเขียนถัดไปจะส่งต่อ
- Synchronous drop: `Drop` ของ `EpollSock` ทำ cancel-safe บน calling thread — unregister interest, คืน slot, ปิด descriptor และ wake stalled tasks; `EpollFile` แชร์ descriptor ด้วย `Rc<OwnedFd>`, in-flight operations แต่ละตัวถือ clone ผู้ถือคนสุดท้ายปิด. ระดับบน discard handle โดยตรงผ่าน default `sock_drop` / `file_drop`, drop ไม่ dispatch task
- สไลซ์คุณลักษณะเชิงตั้งฉาก: `net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` แต่ละตัวมีเกตควบคุมแยกกัน นำพาหิฐานที่สอดคล้องเข้ามาตามความจำเป็น; เป้าหมายที่ไม่ใช่ Linux ยังคงคอมไพลล์ได้

## Feature gates

- คุณสมบัติว่างเปล่าโดยค่าเริ่มต้น: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (พร้อมเปิด `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, สถานะพร้อมใช้ของโซกเก็ต และ `NetDriver` / `NetStdDriver`
- `tcp` (พร้อมเปิด `net`, `hio_posix/tcp`, `hio_reactor/tcp`): การใช้งาน `TcpDriver`, ส่ง/รับแบบเวกเตอร์, การรับแบบจัดการที่เช่าบล็อกตามคลาสขนาดแบบปรับตัว
- `udp` (พร้อมเปิด `net`, `hio_posix/udp`, `hio_reactor/udp`): การใช้งาน `UdpDriver`, ส่ง/รับแบบกลุ่ม, ส่ง/รับ ECN และการส่งแบบแบ่งส่วน
- `uds` (พร้อมเปิด `net`, `hio_posix/uds`, `hio_reactor/uds`): การใช้งาน `UdsDriver`, โซกเก็ตแบบพาธและชื่อในพื้นที่นามธรรม
- `fs` (พร้อมเปิด `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver` ใช้งานเอนจิน [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) ร่วมกัน
- `ktls` (พร้อมเปิด `hio_linux_sys/ktls`): เมื่อเปิด `tcp` ด้วย `EpollSock` จะใช้งาน `AsKtlsFd` โดย `ktls_supported` รายงานผลการตรวจจับ และ `install_ktls` ติดตั้งคีย์ส่ง/รับผ่าน `install_ktls_stream`
- `signal` (พร้อมเปิด `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver` แฮนเดิลสัญญาณเป็น `LinuxSignal` ของ hio_linux_sys
- `shm` (พร้อมเปิด `hio_linux_sys/shm`): `ShmDriver` และ `EpollShm`
- `proc` (พร้อมเปิด `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` และ `proc_kill`
- `tty` (พร้อมเปิด `hio_posix/tty`): `TtyDriver` และ `EpollRawGuard`
- `watch` (พร้อมเปิด `hio_linux_sys/watch`): `WatchDriver`, การเฝ้าไดเรกทอรี, การรอกระบวนการสิ้นสุด, การรอดิสคริปเตอร์ดิบ และการเฝ้าตารางเมานต์ `EpollMountWatch`

เมื่อเปิดทั้ง `fs` และ `tcp` `EpollDriver` จะใช้งาน `SendFileHost` และ `SendFileDriver` เพิ่มเติม

## File layout

- `src/lib.rs`: module organization, feature gates และ public exports ที่ root ของ crate
- `src/epoll/`: `EpollPlatform`、`EpollDriver`、ลูปเหตุการณ์ `epoll`、สถานะพร้อมร่วมกัน `ReactorInner`、การระบายช่วยและคิว defer `hio_slab::DeferQueue` (การเปลี่ยนความสนใจการเขียน、การปลดปล่อยซ็อกเก็ต/listener)
- `src/wake.rs`: `EpollWake` ประกอบด้วย `eventfd` และ `AwakeFlag`
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` implementation, forwarding `NetDriver` / `NetStdDriver` ไปยัง shared engine และ read-side readiness cache gating (`note_stream_read`)
- `src/tcp.rs`: forwarding `TcpDriver` และ `MSG_NOSIGNAL` scatter send ของ `StreamVecHost`
- `src/udp.rs`: forwarding `UdpDriver` และ per-packet fallback ของ `UdpBatchHost`
- `src/uds.rs`: forwarding `UdsDriver`; path และ abstract namespace ถูก encode โดย shared engine
- `src/fs.rs`: opaque `EpollFile` handle, `FsBlockHost` binding และ forwarding `FsDriver`; general operations ให้โดย `hio_fsblock::op`
- `src/fs_ext.rs`: `FsExtDriver`, scatter-gather I/O, range lock, link และ timestamp
- `src/fs_bulk.rs`: ส่ง batch directory scan และ volume info query ของ hio_linux_sys ให้ disk pool ทำงาน
- `src/signal.rs`: `SignalDriver`, เชื่อมกับ process-level signal registry ของ hio_linux_sys
- `src/watch.rs`: `WatchDriver` และ token slot table แบบ `GenSlab`; directory, process exit และ raw descriptor wait
- `src/mount.rs`: ตัวฟังตารางเมานต์ `EpollMountWatch` และตารางช่องเมานต์แบบ `GenSlab`; การรอหลายช่องทางบนตัวฟังเดียวกันจะลงทะเบียน `hio_slab::wait::WaitSet` คนละหนึ่งรายการ การยกเลิกจะลบเฉพาะรายการของตนเอง เมื่อมีเหตุการณ์มาถึงจะปลุกการรอทั้งหมดที่ยังมีชีวิตอยู่
- `src/proc.rs`: `ProcSpawnDriver`, bind กับ process spawn implementation ของ hio_linux_sys
- `src/shm.rs`: `ShmDriver` และ `EpollShm`
- `src/splice.rs`: การใช้งาน `SendFileHost` ขีดจำกัดสูงสุด 1 MiB ต่อครั้งและ `libc::sendfile` ครั้งเดียว; `SendFileDriver` ส่งต่อโครงร่างที่ใช้ร่วมกันคือ `send_file_range` การลองใหม่และถอยกลับอยู่ใน hio_reactor
- `src/net_ext.rs`: socket tuning และ native handle export ของ `NetExtDriver`
- `src/uds_pass.rs`: multi-descriptor passing, `MAX_PASS_FD` และ I/O helper มาจาก shared engine
- `src/tty.rs`: terminal raw mode และ read/write terminal size
- `tests/unit/`: `net.rs`、`mount.rs`、`watch.rs` และ `epoll.rs` ครอบคลุมเกตควบคุมสถานะพร้อม、ตารางสล็อตและคิว defer; การทดสอบแบบบูรณาการอยู่ทีรากลของ `tests/`
- Topology และ clock ให้โดย hio_linux_sys crate นี้ไม่ export ซ้ำ

## Usage และ Interface

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // thread อื่นสามารถ clone `EpollWake` แล้วเรียก `wake` ได้
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Base driver และ cross-thread wakeup

- `EpollPlatform` implement `Platform`: `probe_topo` return `LinuxTopo` ของ hio_linux_sys, `new_driver` สร้าง `Rc<EpollDriver>` ที่ bind กับ thread ปัจจุบัน และ `EpollWake` ที่ clone คร่อม thread ได้. `EpollDriver::new` เป็น private การสร้างต้องผ่าน entry point นี้เท่านั้น
- `EpollDriver` implement `IoDriver`: `flush_submit` (readiness model ไม่มี submission queue return จำนวน signal deliveries ที่ถูก latch ในรอบนี้), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (return `epoll` descriptor) และ `local_wake`
- `EpollDriver::cfg()` คืนค่า `DriverCfg` ที่มีผลบังคับใช้: ก่อนสร้างจะตรวจสอบพารามิเตอร์ก่อน `SqPoll`, `IoPoll` และ `napi` จะถูกปรับมาตรฐานเป็นการรอแบบอินเทอร์รัปต์ ส่วนงบประมาณการโพลลิ่งแบบ busy ของซ็อกเก็ตและ `setup_tier` จะคงเดิม; `register_aux_drain` ลงทะเบียนฮุกช่วยเหลือการล้างข้อมูลแบบ weak reference; เมื่อเปิดใช้ `fs` แล้ว `fs_pool_started` และ `fs_pool` จะรายงานและเริ่มทำงานพูลดิสก์ของลูปนี้ตามลำดับ
- `EpollWake` implement `RemoteWake`, `wake` เรียกได้ใน thread ใดก็ได้. Handle สร้างโดย `new_driver` clone แชร์ `eventfd` ตัวเดียวกัน เรียกหลัง loop ปิดจะเป็น no-op
- `hio_posix::aux::AuxDrain::drain` return จำนวน items ที่ถูกประมวลผลในรอบนี้. `submit_wait` drain แหล่งที่ลงทะเบียนก่อน sleep และหลัง return, items ที่ core thread push เข้ามาไม่ต้องรอ timer

### Topology และ Clock

- `LinuxTopo` ของ hio_linux_sys implement `Topology` อ่าน logical CPUs ที่ได้รับอนุญาตและให้ `pin_current`, `pin_verify` สำหรับ core pinning
- `LinuxClock` ของ hio_linux_sys implement `Clock`, `now_ns` อ่าน monotonic clock; `mono_now_ns` return nanosecond timestamp จาก clock เดียวกัน
- `platform::IS_NATIVE` ระบุว่า build ปัจจุบันเป็น Linux platform หรือไม่

### Sockets และ Buffers

ต้องเปิด feature `net`

- `UnboundSock` encapsulate descriptor ที่ยังไม่ถูก assign ให้ loop ใด, implement `AsRawFd` และ `AsFd`, ตรวจสอบ protocol family และ type ด้วย `domain`, `sock_type` และ move ไป target core โดย value
- `EpollSock` คือ socket ที่ถูก loop adopt แล้ว, ให้ `raw_fd`, `domain`, `sock_type` และ `AsRawFd`. ประเภทนี้ไม่ข้าม thread หลังปิด `raw_fd` return `-1`
- `EpollBufPool` และ `EpollManagedBuf` คือ type alias ของ `ManagedBufPool` และ `ManagedBuf` ใน [hio_buf](https://docs.rs/hio_buf) ตามลำดับ ใช้ implementation เดียวกับ backend อื่น
- `EpollDriver` implement `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` และ default `sock_drop`; implement `NetStdDriver` เพิ่ม ให้ `sock_from_std_tcp` และ `sock_from_std_udp`
- Descriptor ใหม่ทั้งหมดถูก set เป็น non-blocking และ `FD_CLOEXEC` และ apply options ตาม `SockCfg` เช่น address reuse, I/O buffers และ `IPV6_V6ONLY`

### TCP และ Sendfile

ต้องเปิด feature `tcp`

- `EpollDriver` implement `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` และ `tcp_shutdown`
- `tcp_connect_with` สร้าง connection มาตรฐานก่อนแล้วจึงส่ง packet แรก; async connection ใช้ writable readiness เป็น signal และใช้ `SO_ERROR` แยก success จาก reject
- `tcp_recv_managed` รับเฉพาะ read readiness ที่ kernel ส่งมาเท่านั้น จ้างบล็อกจากพูลตามคลาสขนาดปรับได้ 3 บิตต่อ socket (K1/K2/K4/K16/K64, เริ่มต้น K4): เมื่ออ่านเต็มความจุบล็อกให้เลื่อนขึ้นคลาสหนึ่ง เมื่ออ่านสั้นติดต่อกันให้เลื่อนลงคลาสหนึ่ง `EAGAIN` ให้คงคลาสเดิม; hot path ไม่เรียก `FIONREAD` อีก และไม่จำเป็นต้องตรวจสอบ stale edge ด้วย `MSG_PEEK` แล้ว; `FIONREAD` คงเหลือเฉพาะเป็น public API ของ `NetExtDriver::sock_fionread` สำหรับสอบถามความสามารถ
- Vector receive ใช้ `readv`, vector send ใช้ `sendmsg` พร้อม `MSG_NOSIGNAL`, `iovec` ไม่เกิน 16 ตัววางบน stack, เกินนั้นย้ายไป heap และถูกจำกัดด้วย `UIO_MAXIOV`. `tcp_send_zc` ใน `epoll` ไม่มี zero-copy path เหมือน `tcp_send`
- เมื่อเปิดใช้งานทั้ง `fs` และ `tcp` พร้อมกัน `SendFileDriver::send_file_raw` จะส่งช่วงไฟล์ไปให้โครงสร้างกลาง `send_file_range` ส่วนการตรวจสอบ การถอยหลังของบิตเขียนได้ และการจำแนกประเภทข้อผิดพลาดทั้งหมดอยู่ใน hio_reactor โดย crate นี้เรียกใช้ `sendfile` เพียงครั้งเดียว ความยาวศูนย์จะถูกคืนเป็น `Ok(0)` ก่อนการตัดทอน ซึ่ง `sendfile` จะตีความว่าส่งไปจนหมดไฟล์ ความยาวจะถูกตัดทอนให้อยู่ในขอบเขตที่ `i64` แสดงได้ ส่วนออฟเซ็ตเกินขอบเขตจะรายงานข้อผิดพลาดเฉพาะเมื่อความยาวมากกว่าศูนย์เท่านั้น
- เมื่อเปิดใช้ `ktls` แล้ว การนำไปใช้ `AsKtlsFd` ของ `EpollSock` จะใช้ `ktls_supported` รายงานผลแคชของ `probe_kernel_tls` ส่วน `install_ktls` จะผ่าน `install_ktls_stream` เพื่อปฏิเสธแฮนเดิลที่ไม่ใช่แบบสตรีมแล้วติดตั้งคีย์รับส่ง; บิตความสามารถ `ktls` ของ `EpollDriver` มีค่าเท่ากับ `all(tcp, ktls)` และจะเป็น false หากยังไม่ได้เปิดใช้

### UDP Transport

ต้องเปิด feature `udp`

- `EpollDriver` implement `UdpDriver`: การตั้งค่าแบบซิงโครนัส `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`；การรับ-ส่งแบบอสังคronic `udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`；พาทแบบไม่บล็อก (fast path) `try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`
- ขีดจำกัดสูงสุดต่อหนึ่งชุดถูกกำหนดโดยความจุของชุดข้อมูล การรับ-ส่งแบบชุดจะพยายามใช้ `recvmmsg` และ `sendmmsg` ครั้งเดียวให้เสร็จทั้งชุด หากเคอร์เนลยังไม่ได้รองรับจะเปลี่ยนมาใช้ `recvmsg` และ `sendmsg` ทีละแพ็กเก็ตแทน
- `set_gro` ตั้งค่า `UDP_GRO` ส่วน `gso_max_seg` จะลองตั้งค่าหนึ่งครั้งเพื่อตรวจสอบการรองรับ `UDP_SEGMENT` และคืนค่าขีดจำกัดสูงสุดของข้อมูลตามตระกูลที่อยู่ (IPv4 65507, IPv6 65487) หากการทดสอบล้มเหลวหรือการรีเซ็ตล้มเหลวจะคืนค่า 1 ส่วน `udp_send_gso` จะรวมชิ้นส่วนทั้งหมดเข้า `sendmsg` ครั้งเดียวพร้อม `UDP_SEGMENT` โดยจำนวนชิ้นส่วนจะถูกจำกัดด้วยความจุของชิ้นส่วน
- Destination address ของ connected sockets ถูก verify จาก peer ที่ถูก cache ตอน adopt และ `udp_connect`, batch send ไม่เรียก `getpeername` ทุก batch; destination address ไม่ match จะถูก reject ด้วย `EISCONN`

### Unix Domain Sockets

ต้องเปิด feature `uds`

- `EpollDriver` implement `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` และ `uds_shutdown` รองรับ filesystem path และ abstract name ที่ byte แรกเป็น NUL
- `uds_bind` เมื่อพบ `EADDRINUSE` จะ probe path ก่อน; เฉพาะ stale entries ที่ยังเป็น socket file และ reject การเชื่อมต่อจะถูกลบแล้ว retry, active listeners และ regular files คงเดิม

### File Operations

ต้องเปิด feature `fs`

- `EpollFile` ให้ `raw_fd`, `AsRawFd` และ `Debug`. หลังปิด `raw_fd` return `-1`
- `EpollDriver` implement `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop` และ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`
- `file_open` รองรับ `O_DIRECT` และ hint ปิด cache; positioned I/O ใช้ `pread` และ `pwrite` ไม่เลื่อน shared file cursor; `SyncMode::Data` และ `Barrier` ของ `file_sync` ใช้ `fdatasync`, `Full` ใช้ `fsync`
- `EpollDriver` implement `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` และ `fs_set_time`

### Signals

ต้องเปิด feature `signal`

- `EpollDriver` implement `SignalDriver`, `Cap::signal` เป็น `POSIX_SUPPORTED`, ให้ `signal_open`, `signal_next` และ `signal_close`; signal handle คือ `hio_linux_sys::signal::LinuxSignal` แบ่งปัน process-level signal registration และ handler เดียวกับ `io_uring` backend
- Arming state ถูก cache ใน driver, `signal_open` set true, `signal_close` และตอนปิด loop refresh ตาม state จริง; รอบที่ไม่มี listener ไม่ borrow signal state

### การ build ข้ามแพลตฟอร์ม

บน non-Linux targets ร่างหลักของ crate ว่าง types ของ driver, network, file และ signal ไม่มีอยู่ workspace ระดับบนจึง compile และ check คร่อม platform ได้ใน macOS, Windows ฯลฯ
