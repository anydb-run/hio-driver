# hio_linux

เบ็คเอนด์ Linux ของรันไทม์ hio ให้วงจรเหตุการณ์แบบ completion ของ `io_uring` และวงจรเหตุการณ์แบบ readiness ของ `epoll` พร้อมกัน โดยป้อนการตรวจจับโทโพโลยี การปลุกข้ามเธรด สล็อตไฟล์แบบตรึง TCP kernel TLS UDP แบบ batch และ aggregation ของ segmentation socket โดเมน Unix และ primitive แบบ async ของไฟล์ เข้าสู่วงจร execution แบบ core เดียว

ชุด release หนึ่งจะเลือก backend อัตโนมัติตามสภาพแวดล้อม runtime: kernel ใหม่ใช้ `io_uring` kernel เก่าหรือ container ที่ถูกจำกัดจะ fallback ไป `epoll` ลูปทั้งสองใช้ชุด public types เดียวกัน `LinuxDriver` และ handle แต่ละชนิดเป็น enum ของ backend ในระดับ compile-time ชั้น protocol ไม่จำเป็นต้องรู้ implementation จริง

คำสั่ง kernel แบบ completion-based ถือครอง buffer และ state ของ descriptor อยู่จนถึงคืนค่า ทว่า thread ระบบทั่วไปไม่สังกัด ring ใด `hio_linux` ตรึง ring instance, in-flight slots และ buffer pool ไว้ที่ worker core เดียว แชร์เฉพาะ wakeup handle `LinuxWake` ข้าม thread เท่านั้น; wakeup จะผ่าน shared atomic awake flag ก่อน core worker ใน process เดียวสามารถส่ง completion event ได้โดยตรงผ่าน message ring

## จุดเด่นหลัก

- การปรับตัวอัตโนมัติสอง backend: `LinuxBackend` แยก auto บังคับ `io_uring` และบังคับ `epoll`; โหมด auto จะเก็บผลการตรวจจับลง cache สามสถานะระดับ process (ไม่ทราบ ใช้ได้ ใช้ไม่ได้) เมื่อไม่ทราบ จะตรวจ `io_uring_disabled` ก่อนแล้วจึงสร้าง ring จริง สำเร็จลงว่าใช้ได้ ถูกปฏิเสธ capability ลงว่าใช้ไม่ได้; เมื่อใช้ได้อยู่แล้วสร้าง ring ทันที หากถูก disable ใน runtime ให้ลงว่าใช้ไม่ได้ใหม่; เมื่อใช้ไม่ได้เดิน `epoll` ทันที ความขาดแคลนทรัพยากรแบบ transient เพียง fallback เท่านั้น ไม่แก้ cache
- ล้มเหลวคือ fallback: เมื่อ `io_uring_setup` คืนค่า `ENOSYS` `EPERM` `EACCES` หรือ `EINVAL` จะลงว่าใช้ไม่ได้ถาวรแล้วสลับเป็น `epoll`; ระบบที่มี `io_uring_disabled=2` ไม่ probe ข้อผิดพลาดอื่นนอกเหนือจากความขาดแคลน transient จะส่งต่อตามที่เป็นและไม่ cache
- handle ข้าม backend จะรายงาน error ทันที: ส่ง socket หรือไฟล์ของวงจร `epoll` ไปให้ driver `io_uring` จะได้ `InvalidInput` ไม่แตะ descriptor ที่ไม่ใช่ของวงจรนั้น
- อินเทอร์เฟซเคอร์เนลแบบ zero-wrapper: SQE, CQE และ shared ring header ถูก map แบบ byte-by-byte ตาม kernel ABI ตรวจสอบด้วย compile-time size และ offset assertion โดยไม่ผ่าน wrapper library ของบุคคลที่สาม
- การเจรจาฟีเจอร์แบบขั้นบันได: ring initialization จะ fallback flag `EINVAL` ตามระดับการสนับสนุนของเวอร์ชันเคอร์เนล opcode probing และ ring descriptor registration พยายามเปิดใช้เท่าที่จะทำได้ และถอยไปใช้ general path เมื่อไม่รองรับ
- hybrid cross-core wakeup: `LinuxWake` ถือ awake flag, `eventfd` และ target ring descriptor; เมื่อ target core ไม่ได้นอนจะไม่ trigger system call การข้าม worker core ใช้ `IORING_OP_MSG_RING` zero-handle delivery เป็นหลัก ส่วน thread ทั่วไปจะ fallback ไปใช้ `eventfd`
- async cancel และ orphan reclaim: `OpFuture` เมื่อถูก discard ในสถานะ in-flight จะโอน ownership ของ buffer ไปยัง slot context และ queue async cancel, หลังจาก kernel delayed return จึงจะ release buffer, buf-ring borrowed chunk หรือ new receive descriptor
- การรอการส่งครั้งเดียว: การปลุก polling และการส่งที่ค้างจะเข้าสู่ kernel ผ่าน `submit_and_wait(1, ...)` เดียวกัน ทำให้รอบการรอไม่ต้องเสีย syscalls เพิ่มสำหรับการส่งอีก
- การนำ buffer ชั่วคราวมาใช้อีก: การเปิดไฟล์แบบ path สั้นและการกระจาย-รวมข้อมูลขนาดเล็กใช้ `ScratchPool` ใน driver ร่วมกัน buffer path และตาราง `iovec` จะถูกนำกลับมาใช้ซ้ำตามรอบ และเมื่อว่างจะเก็บคืนแบบ throttled ตามขีดจำกัดการเก็บ
- การค้นหา slot ครั้งเดียว: เหตุการณ์ completion ใช้ `get_checked_mut` ครั้งเดียวทั้งตรวจสอบ generation และรับ slot พร้อมกัน completion ที่ถูกปล่อยหรือหมดอายุจะถูกทิ้งทันทีโดยไม่ต้องค้นหาตารางซ้ำ
- การทำลายแบบซิงโครน: `LinuxFile` และ `LinuxSock` แชร์ `Rc<OwnedFd>` แกนเดียว การทำงานค้างแต่ละรายการถือ clone ของมัน; `Drop` ผ่าน `file_drop` / `sock_drop` เริ่มต้น ปล่อยอย่างปลอดภัยต่อการยกเลิกใน thread ที่เรียกโดยไม่จัดคิวงาน
- การเก็บคืนแบบมีเงื่อนไข: `has_dirty_reclaim` จะเป็น true ก็ต่อเมื่อ slab มี pages ที่เก็บคืนได้ มีการลงทะเบียน hook เก็บคืน หรือ buffer ที่ค้างเกินขีดจำกัดการเก็บเท่านั้น ทำให้ลูป idle สามารถ block ได้ไม่จำกัดโดยไม่ spin เปล่า
- feature แบบ ortho: `uring` `poll` และ `net` `tcp` `udp` `uds` `fs` `ktls` `signal` `shm` `proc` `tty` `watch` แต่ละตัวถูก gate compile แยกกัน; target ที่ไม่ใช่ Linux จะ compile เป็น library ว่าง เพื่อให้ workspace ระดับบนสามารถตรวจ cross-platform ได้
- การตรวจจับฮาร์ดแวร์และสภาพแวดล้อม: การตรวจจับโทโพโลยีแบบแชร์จะอ่านค่า `cpu_capacity` ของ CPU แต่ละตัวที่ได้รับอนุญาตในการวนซ้ำเพียงครั้งเดียว snapshot จะให้การจำแนกประเภท Perf/Eff สุดท้ายโดยตรง (จากรายการใน `/sys/devices/cpu_atom/cpus` และค่าสุดขีดของ `cpu_capacity` หากไม่มีข้อมูลทั้งสองจะถือว่าเป็น Perf); โมดูล `tune` จะตรวจสอบโควต้า CPU โดยไล่ตาม ancestor chain ของ `cpu.max` ใน cgroup v2 ของกระบวนการปัจจุบัน (หรือ `cpu.cfs_quota_us` ภายใต้การ mount `cpu,cpuacct` ของ v1) และระบุโหมดใช้พลังงานต่ำจากระดับแพลตฟอร์ม ACPI หรือสถานะแบตเตอรี่; `ProfileEnv` ถูกประกอบขึ้นโดยตัวสร้าง runtime ของ `hio` โดยมีเพียงขนาดหน้าพื้นฐานและค่าเริ่มต้นเท่านั้น ส่วนโควต้า การใช้พลังงานต่ำ และ snapshot โทโพโลยีจะถูกแปลงค่าเมื่อสร้าง `HardwareProfile` ฟังก์ชัน `probe_eff_cpu_li` จะให้รายการคอร์ที่มีประสิทธิภาพในการตรวจจับครั้งเดียวกัน `confine_eff_cpu` จะจำกัด worker ที่ถูกบล็อกให้อยู่ในเซตนั้น `bind_local_numa` จะตั้งค่า `MPOL_PREFERRED` สำหรับโหนด NUMA ของคอร์แรกที่ได้รับอนุญาต ส่วนผู้เรียกใช้ที่มีโทโพโลยีอยู่แล้วจะใช้ `bind_local_numa_node` เพื่อระบุโหนดโดยตรง; หาก kernel ไม่รองรับ สิทธิ์ไม่เพียงพอ หรือโหนดอยู่นอกขอบเขต จะคืนค่า `false` แทนที่จะล้มเหลว
- Linux primitive ที่ใช้ร่วมกัน: โทโพโลยี นาฬิกา signal engine directory scan แบบ batch process spawn shared memory file watch และ kernel TLS ถูก implement รวมใน [hio_linux_sys](https://docs.rs/hio_linux_sys) crate นี้ทำหน้าที่ bind contract กับ re-export เท่านั้น

## Feature Gate

- features เริ่มต้น (`uring`, `poll`): เลือก backend ได้สองแบบ
- `uring` (เปิด `hio_uring` ด้วย): ลูปแบบ completion-based ของ `io_uring` และ opcode constants แบบ raw ของ `hio_uring`
- `poll` (เปิด `hio_epoll` ด้วย): ลูปแบบ readiness-based ของ `epoll`
- `net` (เปิด `hio_posix/net` และ `net` ของสอง backend ด้วย): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` ที่สอง backend แชร์กัน; fixed file slot table ของ `io_uring`
- `tcp` (เปิด `net`, `hio_posix/tcp` และ `tcp` ของสอง backend ด้วย): `TcpDriver`; buffered ring ของ `io_uring` จัดการ receive (รวม `ENOBUFS` re-alloc) และ `SEND_ZC`, `epoll` readiness-driven send/receive
- `ktls` (เปิด `hio_linux_sys/ktls` ด้วย): key installation ของ `SOL_TLS` / `TCP_ULP`; เมื่อเปิด `tcp` ด้วย `LinuxSock` จะ implement `AsKtlsFd` หลังเปิด feature นี้ `ktls_supported` รายงานผลการตรวจจับ `install_ktls` ติดตั้ง key สำหรับ send/receive ผ่าน `install_ktls_stream`
- `udp` (เปิด `net`, `hio_posix/udp` และ `udp` ของสอง backend ด้วย): `UdpDriver`, bulk send/receive, `set_ttl` / `dont_frag_ok` และ non-blocking burst fast path; `io_uring` มี GSO/GRO segmentation aggregation เพิ่ม
- `uds` (เปิด `net`, `hio_posix/uds` และ `uds` ของสอง backend ด้วย): implementation ของ `UdsDriver`, `AF_UNIX` path และ abstract socket async connect/send/receive
- `fs` (เปิด `hio_posix/fs`, `hio_linux_sys/fs` และ `fs` ของสอง backend ด้วย): `LinuxFile`, `FsDriver` fixed-point read/write, `O_DIRECT`, `fsync`/`fdatasync`, preallocation และ directory management
- `signal` (เปิด `hio_posix/signal`, `hio_linux_sys/signal` และ `signal` ของสอง backend ด้วย): `SignalDriver`, `LinuxSignal`; สอง backend แชร์ `sigaction` handler และ wakeup descriptor slot
- `shm` (เปิด `hio_linux_sys/shm` และ `shm` ของสอง backend ด้วย): `ShmDriver` และ `LinuxShm`
- `proc` (เปิด `hio_linux_sys/proc` และ `proc` ของสอง backend ด้วย): `ProcSpawnDriver`, `proc_spawn` และ `proc_kill`
- `tty` (เปิด `hio_posix/tty` และ `tty` ของสอง backend ด้วย): `TtyDriver` และ `PosixRawGuard`
- `watch` (เปิด `hio_linux_sys/watch` และ `watch` ของสอง backend ด้วย): `WatchDriver`, directory watch, process exit wait, raw descriptor wait และ `LinuxMountWatch` / `LinuxMountWatchHandle`

ต้องมี `uring` หรือ `poll` อย่างน้อยหนึ่งอย่าง มิฉะนั้น target Linux จะ compile ไม่ผ่าน เมื่อเปิดทั้ง `fs` กับ `tcp` พร้อมกัน `LinuxDriver` จะ implement `SendFileDriver` เพิ่ม: `io_uring` เดิน pipe pool `splice` ส่วน `epoll` เดิน `sendfile`

## โครงสร้างไฟล์

crate นี้เก็บเพียง layer เลือก backend กับ handle แบบพกพา การ implement วงจรเหตุการณ์ทั้งสองอยู่ที่ backend crate ของพวกมันตามลำดับ

- `src/lib.rs`: การจัดโครงสร้าง module, feature gate และ public export ที่ root ของ crate
- `src/tune.rs`: ประเภท core P/E กับรายชื่อ core ประหยัดพลังงาน CPU quota จาก cgroup สถานะประหยัดพลังงาน กับ probe การ bind NUMA แบบ local
- `src/select/mod.rs`: การเลือก `LinuxBackend`, one-shot detection, contract forwarding ของ `LinuxDriver` / `LinuxWake` / `LinuxPlatform` และ enum ของ handle แต่ละชนิด; declarative macros เช่น `forward!`, `forward_pair!`, `forward_async_triple!` สร้าง forwarding implementation ตาม variant
- `src/select/cache.rs`: process-level `io_uring` availability cache แบบสามสถานะ (unknown, available, unavailable) worker core แต่ละตัว share ผลการตรวจจับครั้งเดียว
- `src/select/fut.rs`: ส่ง future ไปยัง backend โดยตรง ไม่ห่ออีกชั้นเป็น coroutine ลด polling เพิ่มและ state machine ซ้ำ
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` ที่ใช้ร่วมกันระหว่าง backend ทั้งสอง รวมถึงการติดตั้งคีย์ผ่าน `AsKtlsFd` ของ `LinuxSock`
- `src/select/tcp.rs` `udp.rs` `uds.rs` `fs.rs` `ext.rs` `mount.rs`: forward contract ของ driver แต่ละตัวไปยัง `io_uring` หรือ `epoll` ตาม backend ปัจจุบัน
- โทโพโลยี, นาฬิกา, เอนจินสัญญาณ, การสแกนไดเรกทอรีแบบ batch, การ spawn process, shared memory, การเฝ้าติดตามไฟล์ และ in-kernel TLS ถูก implement โดย hio_linux_sys ส่วนรากของ crate เพียงแค่ re-export `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` และอินเทอร์เฟซ kTLS เท่านั้น
- การ implement แบบ completion ของ `io_uring` (kernel ABI ring cancellation wake-up socket buffer ring และ file primitive) อยู่ใน [hio_uring](https://docs.rs/hio_uring)
- การ implement แบบ readiness ของ `epoll` อยู่ใน [hio_epoll](https://docs.rs/hio_epoll)
- `examples/wake_cancel.rs`: ตัวอย่าง cross-thread wake, async nop และ timeout buffer return

## การใช้งานและอินเทอร์เฟซ

ตัวอย่าง runnable ครบถ้วนด้านล่างตรงกับ `examples/wake_cancel.rs`:

```rust
//! การปลุกแบบผสม async no-op และการคืน buffer ตอนหมดเวลา บนวงจรเหตุการณ์ Linux ตัวเดียว

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// วงรอบของ io_uring
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// รัน demo
  pub fn run() -> io::Result<()> {
    // raw no-op กับสล็อตหมดเวลามีเฉพาะ backend แบบ completion
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // เธรดระบบทั่วไปไม่ถือ ring จึงทำได้เพียงเพิ่ม event count
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // async no-op เสร็จผ่านวงจรเดียวกัน
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // หมดเวลาจะรักษา buffer ไว้ คืนกลับตามเดิมเมื่อครบกำหนด
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### การเลือก backend

- `LinuxBackend::Auto` ค่าเริ่มต้นจะ auto-detect: ตัวแปรสภาพแวดล้อม `HIO_LINUX_BACKEND` มีลำดับก่อน แล้วอ่าน `/proc/sys/kernel/io_uring_disabled` สุดท้ายยืนยันด้วย `io_uring_setup` จริงหนึ่งครั้ง; ring ที่สร้างสำเร็จจะใช้ทันที ไม่สร้าง ring สำหรับ probe เพิ่ม
- `HIO_LINUX_BACKEND` รับค่า `auto` `uring` `io_uring` `epoll` กับ `poll` ค่าอื่นคืน `InvalidInput`
- `LinuxDriver::with_backend` บังคับ backend ได้ชัด; ขอ backend ที่ไม่ได้ compile ไว้จะคืน `Unsupported`
- `LinuxDriver::backend` คืนค่า `IoUring` หรือ `Epoll` ที่ใช้จริง
- `LinuxPlatform::new_driver` เท่ากับ `LinuxDriver::new` ใช้โหมด auto

### Driver พื้นฐานและการข้าม core

- `LinuxPlatform` implement `Platform` โดย `new_driver` สร้าง `Rc<LinuxDriver>` ที่ bind กับ thread ปัจจุบัน และ `LinuxWake` ที่ส่งข้าม thread ได้
- `LinuxDriver` implement `IoDriver` (ประกอบด้วย `submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) และยังมี `cfg`, `live_slot_cnt`, `as_uring` กับ `as_epoll` ด้วย เมธอดแบบ completion และเมธอดสังเกต ring (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) จะขึ้นอยู่กับวงรอบที่ใช้งานจริง โดยต้องดึง `UringDriver` ผ่าน `as_uring()` ก่อนแล้วจึงเรียกใช้
- `LinuxWake` implement `RemoteWake` `wake` สำหรับเธรดทั่วไป ส่วน `wake_from_core` เมื่อเธรดที่เรียกถือ driver อยู่และสองฝั่งเป็น `io_uring` จะส่งผ่าน message ring โดยตรงก่อน มิเช่นนั้นจะ fallback เป็น `eventfd`

### Topology Detection และ Clock

- `LinuxTopo` implement `Topology` อ่าน CPU ของระบบ, NUMA node, hyperthread group และ cpuset/cgroup restriction พร้อมให้ core affinity binding
- `LinuxClock` implement `Clock` โดย `mono_now_ns` คืนค่า monotonic nanosecond timestamp
- `platform::IS_NATIVE` ระบุว่า build ปัจจุบัน targeted ไปที่ Linux platform หรือไม่

### Socket ทั่วไปและ Fixed File Table

ต้องเปิด feature `net`

- `UnboundSock` ครอบ raw socket descriptor ที่ยังไม่ได้ bind กับวงจรเหตุการณ์ใด (implement `AsRawFd` กับ `AsFd` ดู protocol family และ type จาก `domain` / `sock_type`) ย้ายไป target core ได้ผ่าน `sock_adopt`
- `LinuxSock` ประกอบด้วย variant `io_uring` หรือ `epoll` ให้ `raw_fd` `domain` `sock_type` กับ `detach_fd`; variant `io_uring` มี index สล็อตไฟล์ตรึง `fixed_idx` เพิ่ม เมื่อ ownership destruct จะ deregister สล็อตกับปิด descriptor อัตโนมัติ
- `LinuxBufPool`, `LinuxManagedBuf` และ `LinuxManagedBufRaw` จัดเตรียมบัฟเฟอร์รับที่จัดการแบบ arena ระดับเพจ ให้สังเกตค่า `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` และสามารถ `alloc` เพื่อเช่าบัฟเฟอร์หนึ่งบล็อกได้โดยตรง (คืนค่าเป็น `IoResult`); เมื่อเปิด `tcp` พร้อมกัน ตัวแปรของ `io_uring` จะมี `pbuf_active`, `pbuf_inc` และ `enobuf_cnt` เพิ่มเติม โดยค่าสังเกตทั้งสามจะคืน `None` บน pool ของ `epoll` (backend แบบ ready ไม่มี provided buffer ring) ส่วน pool แบบ completion จะคืนค่าที่แท้จริงเสมอ; ตัวแปรของ `epoll` จะเช่าบัฟเฟอร์ตามความต้องการโดยอาศัย byte hint จากเคอร์เนล
- backend ทั้งสองของ `LinuxDriver` implement `NetDriver` (`sock_open` `sock_adopt` `sock_from_std_tcp` `sock_from_std_udp` `buf_pool_new` `sock_close` `sock_drop` ค่าเริ่มต้น); การสังเกตตารางไฟล์ตรึง (`fixed_fd_cap` `fixed_fd_live_cnt` `fixed_fd_active`) คืนศูนย์ภายใต้ `epoll`

### TCP Transport และ Kernel Encryption

- เมื่อเปิด feature `tcp` แล้ว `LinuxDriver` จะ implement `TcpDriver` ครอบคลุม `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (รองรับ TFO connect), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` และ `tcp_shutdown`
- เมื่อเปิดใช้ทั้ง `tcp` และ `ktls` พร้อมกัน จะ export ค่าคงที่ `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` และโครงสร้างตระกูล `TlsCryptoInfo` การ implement `AsKtlsFd` ของ `LinuxSock` จะรายงานผล cache ของ `probe_kernel_tls` ผ่าน `ktls_supported` ส่วน `install_ktls` จะปฏิเสธ handle ที่ไม่ใช่แบบ stream ผ่าน `install_ktls_stream` ก่อน แล้วจึงฉีดคีย์รับส่ง

### UDP Batch Processing และ Segment Aggregation

ต้องเปิด feature `udp`

- `LinuxDriver` implement `UdpDriver` ซึ่งประกอบด้วยส่วนกำหนดค่าแบบ sync (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), การรับส่งแพ็กเก็ตเดี่ยวและแบบ batch แบบ async (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) รวมถึง fast path แบบ non-blocking (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)
- ขีดจำกัดสูงสุดของ batch เดียวถูกกำหนดโดยความจุของ batch ส่วนขีดจำกัด payload ของแพ็กเก็ตเดี่ยวสำหรับ GSO จะถูกลดลงมาตาม protocol family ไปที่ 65507 ไบต์สำหรับ IPv4 / 65487 ไบต์สำหรับ native IPv6 (หากการ probe `gso_max_seg` ล้มเหลวหรือถูกลดระดับ จะคืนค่า 1); เมื่อเคอร์เนลไม่รองรับ `UDP_SEGMENT` หรือเกิด error เนื่องจากเกินขีดจำกัด ระบบจะแบ่งแพ็กเก็ตโดยอัตโนมัติหรือสลับไปใช้ path `sendmmsg` เพื่อส่ง

### Unix Domain Socket

ต้องเปิด feature `uds`

- `LinuxDriver` implement `UdsDriver` ให้ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` และ `uds_shutdown` รองรับ path และ abstract namespace socket

### File Operations และ Zero-Copy Send

- เมื่อเปิด feature `fs` จะ export `LinuxFile` (`raw_fd` กับ `AsRawFd`) `LinuxDriver` implement `FsDriver` โดยมี `Cap::direct_io` เป็นจริง `file_open` `file_read_at` `file_write_at` `file_sync` (ภายใต้ `io_uring` `SyncMode::Data` กับ `SyncMode::Barrier` เดิน `IORING_FSYNC_DATASYNC` ภายใต้ `epoll` ตรงกับ `fdatasync` `SyncMode::Full` เดิน `fsync`) `file_set_len` `file_alloc` `file_advise` `file_stat` `file_close` `file_drop` ค่าเริ่มต้น รวมถึง `fs_stat` `fs_mkdir` `fs_mkdir_all` `fs_unlink` `fs_rmdir` `fs_rename` `fs_sync_dir` `fs_read_dir`
- เมื่อเปิดทั้ง `fs` กับ `tcp` `LinuxDriver` จะ implement `SendFileDriver::send_file_raw`: `io_uring` cache pipe คู่ภายใน core แล้ว async ส่งช่วงไฟล์ไป streaming socket ผ่าน `splice` ส่วน `epoll` เปลี่ยนใช้ `sendfile(2)` ทำ zero-copy send แบบเดียวกัน
- `io_uring` รองรับ buffer ตรึง: `register_buf_li` ลงทะเบียน `IORING_REGISTER_BUFFERS` ด้วย list ของ `IoSliceRaw` `file_read_fixed_at` กับ `file_write_fixed_at` เดิน `READ_FIXED` / `WRITE_FIXED` ตาม index สล็อต ลด overhead lock page ต่อ transfer; `unregister_buf_li` deregister และเมื่อ driver destruct จะ deregister อัตโนมัติก่อนปิด ring
- `register_buf_li` เป็นวิธี `unsafe`: ระหว่างลงทะเบียน address กับความยาวของ buffer ต้องคง valid อยู่เสมอ ห้าม free หรือ realloc; backend `epoll` ไม่มีตาราง buffer ตรึง การลงทะเบียนคืน `Unsupported` ส่วน deregister เป็น no-op

### Cross-build นอก Linux

ภายใต้ target ที่ไม่ใช่ Linux จะไม่ export driver network และ file types เนื้อหา crate ว่างเปล่า ทำให้ workspace ระดับบนสามารถ compile และตรวจ cross-platform บน macOS Windows ฯลฯ ได้
