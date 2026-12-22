# hio_posix

ฐาน POSIX ทั่วไปของ hio runtime รวบรวมความสามารถ Unix ธรรมดาที่ backend ของ Linux และ macOS ใช้ร่วมกัน: การ retry syscall, ที่อยู่และตัวเลือกของ socket, Unix domain socket, การเรียกใช้ filesystem และการแมปสัญญาณ การตรวจจับ topologie เฉพาะ Linux, signal engine, การสแกน directory แบบ batch, การ spawn process และการ monitor ไฟล์ จัดโดย [hio_linux_sys](https://docs.rs/hio_linux_sys); ส่วน mapping shared memory และการ encode environment ของ subprocess ที่ portable ยังไว้ที่นี่ ส่วน blocking file pool และ contract ของไฟล์ทั่วไป จัดโดย [hio_fsblock](https://docs.rs/hio_fsblock)

readiness loop ของ backend ทั้งสองระบบต่างกัน แต่ syscall พื้นฐานแทบจะเหมือนกัน จึงวางโค้ดส่วนนี้ไว้รวมที่เดียว backend แต่ละตัวเก็บเฉพาะ completion mechanism ของตัวเอง ความแตกต่างของการ adapt กับ kernel แสดงรวมใน `cfg` branch

## คุณสมบัติหลัก

- encode ที่อยู่ socket ครั้งเดียว: `SockAddrBuf` รองรับทั้งที่อยู่ความยาวคงที่ของ Linux และพรีฟิックス `sin_len` ของ Darwin, bind, connect, accept และการ query ชื่อใช้ร่วมกัน
- กำจัดซ็อกเก็ตโดเมน Unix ที่ซ้ำซ้อน: `SockAddrUn`, `bind_fd` และ `reclaim_stale` จัดการเส้นทางไฟล์, นามศํสตรนามธรรมของ Linux และการตรวจจับซ็อกเก็ตค้างรวมศูนย์
- การแมปสัญญาณแบบรวม: การแปลงระหว่างหมายเลขสัญญาณ POSIX กับ `SignalKind` มีเพียงฉบับเดียว `sigaction` handler, slot ของ wakeup descriptor และ registry ระดับ process ของ Linux อยู่ใน hio_linux_sys; macOS `kqueue` เก็บกลไกการติดตั้งและส่งต่อของตัวเองไว้
- shared memory แบบ portable: `PosixShm` จัดการ mapping `MAP_SHARED`, การตรวจสอบความยาวของ backing object, การรับและปล่อย descriptor ไว้ในที่เดียว ส่วนวิธีสร้างยังให้ backend แต่ละตัวจัดการ
- ฐาน subprocess: `encode_env_pair` / `build_envp` เสร็จสิ้นการ encode environment ก่อน fork หรือ `posix_spawn`, `proc_kill` ส่งสัญญาณมาตรฐานแบบรวม
- ระเบียบบันทึกลิงก์อ่อน: `AuxList` ใช้ `WeakHookList` ของ [hio_slab](https://docs.rs/hio_slab) เก็บลิงก์อ่อน แต่ละรอบจะอัปเกรดลิงก์ที่ยังทำงานอยู่เป็น `Rc` ส่งให้ฝั่งผู้เรียกใช้; ฟังก์ชันย้อนกลับจะทำงานหลังสิ้นสุดการยืมและรองรับลูปเรียกซ้ำ ลิงก์ที่ตายแล้วจะถูกลบพร้อมกันในการล้างข้อมูลรอบเดียว

## Feature gate

- คุณสมบัติว่างเริ่มต้น: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, ตัวเลือกซ็อกเก็ตแบบจำนวนเต็ม, `configure_fd`, `apply_sock_cfg`, `iov_dst`; ส่วนของ `net_ext` ครอบคลุมการ keepalive, linger, การแพร่กระจาย, TTL, มัลติคาสต์, `sock_fionread`, ขีดจำกัดการส่งแบบกลุ่ม และความช่วยเหลือด้านข้อมูลเสริม
- `tcp` (เปิด `net` ตามมาด้วย): `connect_in_progress` / `take_sock_error` (ใช้ร่วมกับ `uds`)
- `udp` (เปิด `net` ตามมาด้วย): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; สำหรับ Linux ยังมี `UdpAux`, `set_gro` และสถานะ `GSO_OFF` / `GSO_STUCK`
- `uds` (เปิด `net` ตามมาด้วย): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` ของ `uds_pass` (ขีดจำกัด `MAX_PASS_FD` กำหนดไว้ในสัญญาของ `hio_trait`) และตัวช่วยเข้ารหัส-ถอดรหัสและการตรวจสอบแพ็กเก็ตควบคุม `SCM_RIGHTS`; `extract_pass_fd_into` จะเพิ่มไฟล์ดิสคริปเตอร์เข้าไปในรายการของฝั่งผู้เรียกใช้โดยตรงโดยไม่ต้องใช้ `Vec` ชั่วคราว
- `fs`: ความช่วยเหลือด้านการเปิด/ซิงโครไนซ์/จองพื้นที่ล่วงหน้า/การแนะนำ/การล็อกแบบช่วง/การเชื่อมโยงตาม POSIX
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

เป้าหมายที่ไม่ใช่ Unix จะไม่ compile module ใด ๆ, crate ยังคง build ได้ตามปกติ, ง่ายต่อการ check แบบ slice ทั่วทั้ง workspace

## การจัดวางไฟล์

- `src/lib.rs`: การจัดระเบียบ module และ feature gate
- `src/err.rs`: การจับ error, การ retry เมื่อถูก interrupt ด้วยสัญญาณ และการสร้าง invalid argument
- `src/aux.rs`: registry ของ auxiliary completion hook คือ `AuxList` (โครงสร้างพื้นฐานเป็น `hio_slab::WeakHookList`) และการ reclaim รายการ wakeup
- `src/guard.rs`: หน้าที่ช่วย raw descriptor คือ `check_raw_fd` และ `set_cloexec`
- `src/net.rs`: ที่อยู่ซ็อกเก็ต, การค้นหาชื่อ, ตัวเลือกแบบจำนวนเต็ม, การปรับใช้การกำหนดค่า และการแบ่งระดับขนาดการ
- `src/net_ext.rs`：keepalive, linger, broadcast, TTL, มัลติคาสต์, `sock_fionread`, ขีดจำกัดการส่งแบบกลุ่ม และการถอดรหัสข้อมูลเสริม。
- `src/udp.rs`：สถานะการตรวจจับ GSO/GRO สำหรับดาต้าแกรม Linux ใน `UdpAux` และ `set_gro`。
- `src/uds.rs`: ที่อยู่, การเปิด, การ bind และการ reclaim ไฟล์ค้างของ Unix domain socket
- `src/uds_pass.rs`：การส่งต่อตัวระบุ (descriptor) ของ `SCM_RIGHTS`, บัฟเฟอร์ควบคุม `CmsgPassBuf`, และฟังก์ชันช่วยตรวจสอบและการเข้ารหัส/ถอดรหัสข้อความควบคุม。
- `src/fs.rs`: หน้าที่ช่วย syscall ของไฟล์และ directory แบบ POSIX
- `src/signal.rs`: การแมปหมายเลขสัญญาณ POSIX กับชนิดสัญญาณ ให้ backend ต่าง ๆ และ hio_linux_sys ใช้ร่วมกัน
- `src/shm.rs`: mapping แบบ `MAP_SHARED` และการรับ shared memory descriptor
- `src/proc.rs`: การ encode environment ของ subprocess และการส่งสัญญาณ
- `src/tty.rs`：การสอบถามข้อมูลเทอร์มินัลและการป้องกันโหมดดิบ (raw mode)。

## การใช้งานและ interface

ตัวอย่างด้านล่างต้องการเปิด feature `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // encode ที่อยู่ IPv4 และ IPv6 ครั้งเดียว, bind/connect/accept ใช้ buffer เดียว
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // retry เมื่อ syscall ถูก interrupt ด้วยสัญญาณ, error อื่นส่งกลับตามเดิม
  assert_eq!(retry_eintr(|| 0)?, 0);

  // ปฏิเสธ descriptor ที่ปิดแล้ว, ป้องกันการส่ง -1 ไปให้ kernel
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### ที่อยู่ socket

`SockAddrBuf` รองรับทั้งที่อยู่ขนาดคงที่ของ Linux และคำนำหน้า `sin_len` ของ Darwin ในโครงสร้างเดียวกัน โดย `from_addr`, `as_ptr`, `addr_len` และ `to_addr` ครอบคลุม bind, connect, accept และการค้นหาชื่อ การจัดเก็บที่อยู่จะเริ่มต้นตามความจำเป็น: `from_addr` เขียนเฉพาะตัวแปรที่กำลังใช้งาน ส่วน `to_addr` จะอ่านเฉพาะคำนำหน้าที่เขียนแล้วตามความยาว และเส้นทางการส่งจะไม่ล้างข้อมูลส่วนท้ายของบัฟเฟอร์อีกต่อไป。

### การปรับแต่งซ็อกเก็ต

โมดูล `net` ให้ฟังก์ชันพื้นฐานสำหรับการเข้ารหัสที่อยู่และตัวเลือกค่าจำนวนเต็ม ส่วน `net_ext` สร้างฟังก์ชันเพิ่มเติมบนพื้นฐานนี้เพื่อรองรับ keepalive, linger, broadcast, TTL, มัลติคาสต์ IPv4, `sock_fionread` และ `sock_peer` โดย `apply_sock_cfg` จะนำ `SockCfg` ไปปรับใช้กับตัวระบุ (descriptor), ส่วน `connect_in_progress` และ `take_sock_error` จะจัดการการสร้างการเชื่อมต่อแบบอะซิงโครนัส และเมื่อเปิดใช้งาน `udp` จะมี `set_sock_tos` / `set_sock_ttl` เพิ่ม ซึ่งเขียนค่าลงในฟิลด์ IPv4 หรือ IPv6 ตามตระกูลที่อยู่。

### การปลดภาระงานของดาต้าแกรม

`UdpAux` จะแคชสถานะการตรวจจับ `UDP_SEGMENT` ของแต่ละซ็อกเก็ตดาต้าแกรม Linux: `GSO_OFF` หมายถึงเคอร์เนลปฏิเสธหรือปิดใช้งานแล้ว ส่วน `GSO_STUCK` หมายถึงการรีเซ็ตแบบเป็นกลางล้มเหลว และเคอร์เนลจะแบ่งข้อมูลตามขนาดส่วนที่ตรวจจับได้ตั้งแต่นั้นเป็นต้นไป ทั้งสองสถานะจะถือว่าปิดใช้งาน โดย `gso_max_seg` จะคืนค่า 1 และ `GSO_PROBE_SEG` ตามลำดับ `set_gro` ใช้เปิด/ปิดการรวมข้อมูลฝั่งรับ และหากเคอร์เนลไม่รองรับตัวเลือกนี้ ก็จะยังคงพฤติกรรมเดิมไว้。

### การ retry syscall

`retry_eintr` รัน closure ซ้ำเมื่อได้รับ `EINTR`, `retry_eintr_size` สำหรับ syscall ที่คืนค่า `isize`; error อื่นคืนเป็น `IoError` ทันที, `interrupted` และ `would_block` ใช้แยกแยะระหว่าง retry กับ ready

### หน้าที่ช่วย descriptor

`check_raw_fd` ปฏิเสธ descriptor ที่ปิดแล้วก่อนส่งไปให้ kernel, `set_cloexec` ติดป้ายให้ descriptor ว่าเป็น close-on-exec

### การส่งต่อตัวระบุ

โมดูล `uds_pass` ห่อหุ้มการส่งต่อตัวระบุ (descriptor) ของ `SCM_RIGHTS`: `CmsgPassBuf` ให้บัฟเฟอร์ควบคุมที่จัดเรียงตามขนาดคำ โดยหนึ่งข้อความสามารถบรรจุดีสคริปเตอร์ได้ไม่เกิน `MAX_PASS_FD` ตามข้อตกลง `validate_send_pass` และ `validate_recv_pass` จะตรวจสอบความยาวข้อมูล รายการแฮนเดิล และความจุในการรับก่อนเรียกใช้ระบบคอลล์ `fill_pass_cmsg` จะเขียนข้อความ `SCM_RIGHTS` ลงใน `CmsgPassBuf` โดยไม่มีการตรวจสอบขอบเขตอีกครั้ง ส่วน `extract_pass_fd_li` จะดึงดีสคริปเตอร์ออกมาและติดแท็ก `FD_CLOEXEC` บนแพลตฟอร์มที่ไม่ใช่ Linux หากเกิดการตัดข้อมูลจาก `MSG_CTRUNC` หรือการยกเลิกแบบอะซิงโครนัส (`close_pass_fd_li`) จะทำการปิดดีสคริปเตอร์ที่ติดตั้งไว้โดยใช้พื้นที่ O(1) และไม่มีการจัดสรรหน่วยความจำแบบ heap。

### Registry ของ weak hook

`AuxList` ใช้ `Weak<dyn AuxDrain>` สำหรับลงทะเบียน hook ระบาย, `register` เพิ่ม, `take_live` ขนส่ง hook รอด, `give_back` ส่งคืน, `reclaim_idle` ตัดรายการที่ตายออกตามความจุ, `has_idle_capacity` ให้ event loop ตัดสินใจว่าต้องระบายหรือไม่, `wake_li` เรียก callback หลังการยืมสิ้นสุด
