# hio_reactor

hio เอนจินซ็อกเก็ตที่ใช้ร่วมกันสำหรับแบ็กเอนด์แบบ ready-state ซึ่งนำ `epoll` ของ Linux และ `kqueue` ของ macOS กลับมาใช้ใหม่: แคช ready ของคอร์เดียว, ตาราง ready แบบรุ่นย่อย, การดำเนินการทั้งหมดสำหรับสตรีม / ดาต้าแกรม / Unix domain socket รวมถึงฮุกคืนค่าบัฟเฟอร์ที่จัดการโดยพูล

ตรรกะการรอสถานะ ready ของทั้งสองแบ็กเอนด์, การลองใหม่เมื่อเจอ `EAGAIN`, การถอดรหัสเมทาดาต้าแบบกลุ่ม และการเช่าบัฟเฟอร์นั้นเหมือนกันทุกประการ ความแตกต่างมีเพียงแค่การเรียกใช้เพื่อลงทะเบียนและค่าคงที่เชิงนโยบายเล็กน้อยเท่านั้น เมื่อรวมเอนจินไว้ที่จุดเดียว แบ็กเอนด์จะเหลือเพียงลูปเหตุการณ์, ประเภทแฮนเดิลที่เปิดเผย และการเรียกใช้ระบบของแพลตฟอร์ม

## คุณสมบัติหลัก

- แคช ready ของคอร์เดียว: ซ็อกเก็ตแต่ละตัวมีบิต ready และตัวปลุกที่เก็บไว้ในแคชของตัวเอง ช่องทางหลักอ่านแฮนเดิลโดยตรงโดยไม่ยืมไดรเวอร์และไม่ต้องค้นตาราง ลูปเก็บเฉพาะสล็อตแบบอ่อนเพื่อแปลงเหตุการณ์ของเคอร์เนลกลับเป็นแฮนเดิล
- ตาราง ready แบบรุ่นย่อยที่แบ่งส่วน: สล็อตจะถูกจัดสรรเป็นช่วงตาม `READY_PER_SEG` โดยเพิ่มค่ารุ่นย่อยไปเรื่อยๆ และวนกลับเมื่อเต็ม เพื่อป้องกันไม่ให้เหตุการณ์เก่าไปชนกับสล็อตที่ถูกนำกลับมาใช้ใหม่ ช่วงว่างที่ส่วนท้ายจะถูกตัดทอนเมื่อถึงรอบเก็บกวาด ส่วนช่วงว่างตรงกลางจะถูกนำกลับมาใช้ใหม่ในตำแหน่งเดิม และลูปที่ยังทำงานอยู่จะไม่ถูกปลุกโดยตัวจับเวลาเก็บกวาด
- การเชื่อมต่อแบบ monomorphize เชิงสถิต: `ReactorHost` ทำหน้าที่เพียงอธิบายการลงทะเบียน, การตั้งค่าการป้องกันเมื่อพร้อมเขียน, ฮุกเก็บกวาด และนโยบายของแพลตฟอร์ม ส่วนประเภทที่ใช้ร่วมกันอย่าง `Sock<H>`, `SockReadyTable` จะถูก monomorphize สำหรับแต่ละแบ็กเอนด์ในขั้นตอนคอมไพล์ โดยไม่มีการกระจายแบบไดนามิก
- การ implement โปรโตคอลแบบรวมศูนย์: ทั้งสตรีม, ดาต้าแกรม, Unix domain socket, ตัวเลือกส่วนขยาย และการส่งผ่านดิสคริปเตอร์ `SCM_RIGHTS` จะเขียนเพียงชุดเดียวเท่านั้น แบ็กเอนด์เพียงแค่อ้างอิงมาโคร `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` และการส่งต่อตามสัญญาจะถูกสร้างขึ้นในขั้นตอนคอมไพล์
- การรวบรวมความแตกต่างของแพลตฟอร์ม: การเขียน ready ตามความต้องการของ Linux, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC` รวมถึงฟิลเตอร์คู่ที่ทำงานตลอดเวลาของ Darwin, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` จะถูกรวมให้เป็นค่าคงที่ของ `ReactorHost` และฮุกของ `UdpBatchHost` / `StreamVecHost` / `SendFileHost` ส่วน `SendFileHost` จะประกาศเพียงขีดจำกัดต่อครั้งและการเรียกเคอร์เนลหนึ่งครั้งเท่านั้น
- บัฟเฟอร์ที่จัดการจะยังคงอยู่ในคอร์เดิม: พูลบัฟเฟอร์จะลงทะเบียนเพียงฮุกเก็บกวาดแบบอ่อน (`hio_slab::WeakHookList`) เท่านั้น ส่วนบล็อกจริงยังคงเป็นของพูลและจะถูกเก็บกวาดในคอร์ที่สร้างมันขึ้นมา การเชื่อมต่อที่ว่างอยู่จะไม่ใช้บัฟเฟอร์อ่าน
- ดาต้าแกรมที่เชื่อมต่อแล้ว: `udp_send_connected` / `try_send_connected` จะข้ามการระบุที่อยู่ปลายทางและเรียกใช้ `send` โดยตรง เพื่อหลีกเลี่ยง `EISCONN` บนซ็อกเก็ตที่เชื่อมต่อแล้ว
- แคชปลายทาง: การรับเข้า (adoption) และการเรียก `udp_connect` จะบันทึกปลายทางของดาต้าแกรมซ็อกเก็ตที่เชื่อมต่อแล้วไว้ เมื่อส่งข้อมูลจะใช้ข้อมูลนี้ตรวจสอบที่อยู่ปลายทาง ทำให้ไม่ต้องเรียก `getpeername` ทุกครั้ง หากการเชื่อมต่อล้มเหลว จะอ่านข้อมูลจากเคอร์เนลใหม่อีกครั้ง เพื่อให้แคชสะท้อนสถานะจริงเสมอ
- การปรับแต่งดาต้าแกรมที่รวมศูนย์: `SockReady` จะเก็บสถานะการตรวจจับ GSO ของ `UdpAux` ใน Linux ส่วน `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` และ `dont_frag_ok` จะถูกส่งต่อไปยัง `hio_posix::udp` และ `hio_posix::net` ทำให้แบ็กเอนด์ทั้งสองได้ข้อสรุปที่สอดคล้องกันสำหรับซ็อกเก็ตเดียวกัน
- ช่องทางอ่านล่วงหน้าแบบคาดการณ์: เมื่อการอ่านจากเคอร์เนลที่เก็บไว้ในแคชของแพ็กเก็ตที่รับมาแบบจัดการยังคงใช้ได้ จะลองอ่านก่อนแล้วจึงหยุดรอ ข้อมูลที่เหลืออยู่หลังจากอ่านจนเต็มหน้าต่างจะไม่ต้องรอเหตุการณ์ของเคอร์เนลครั้งถัดไป แม้การเปลี่ยนแปลงความสนใจที่ถูกปฏิเสธก็ยังคงรายงานข้อผิดพลาดก่อน

## การเปิด/ปิดใช้งานคุณสมบัติ

- ค่าเริ่มต้นว่างเปล่า: `ReactorInner` (จะเป็นสถานะว่างเมื่อไม่รวมส่วนของเครือข่าย)
- `net` (พร้อมเปิดใช้งาน `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, ตาราง ready, การรับส่งข้อมูลแบบสตรีม และตัวเลือกส่วนขยาย
- `tcp` (พร้อมเปิดใช้งาน `net`, `hio_posix/tcp`, `hio_posix/fs`): การ bind/listen/connect ของ TCP, การรับข้อมูลแบบจัดการ, การส่ง-รับแบบ scatter-gather, `StreamVecHost` และโครงร่างการส่งไฟล์ `send_file_range`
- `udp` (พร้อมเปิดใช้งาน `net`, `hio_posix/udp`): การรับส่งดาต้าแกรม, หน้าต่างแบบกลุ่ม, ECN, GSO (สำหรับ Linux; สำหรับ macOS เป็นการดำเนินการว่างที่เทียบเท่า), `UdpBatchHost`
- `uds` (พร้อมเปิดใช้งาน `net`, `hio_posix/uds`): การ bind/connect/listen ของ Unix domain socket และการส่งผ่านดิสคริปเตอร์ `SCM_RIGHTS`

หากเป้าหมายไม่ใช่ Unix จะไม่มีการคอมไพล์โมดูลใดๆ แต่ crate ยังคงสามารถสร้างได้ตามปกติ เพื่อให้ง่ายต่อการตรวจสอบแบบ slice ทั่วทั้ง workspace

## โครงสร้างไฟล์

- `src/lib.rs`: การจัดระเบียบโมดูลและการเปิด/ปิดใช้งานตามแพลตฟอร์ม
- `src/host.rs`: สัญญาของ `ReactorHost` และสถานะที่ใช้ร่วมกันของ `ReactorInner`
- `src/ready.rs`: แคช `SockReady` (รวมสถานะการตรวจจับ GSO ของ Linux และแคชปลายทางของดาต้าแกรม), การถอดรหัส `ReadyEvent` และตารางรุ่นย่อย `SockReadyTable`
- `src/net.rs`: `Sock`, `UnboundSock`, การเปิด/การรับ/การปิดซ็อกเก็ต, การรอสถานะ ready, พูลบัฟเฟอร์ที่จัดการ และการเข้าถึงแคชปลายทาง
- `src/op.rs`: ลูปการลองใหม่เมื่อ ready ที่ใช้ร่วมกันสำหรับการดำเนินการซ็อกเก็ตทั้งหมด (บิต ready → การเรียกใช้ระบบ → การลองใหม่เมื่อเจอ `EINTR` / การหยุดรอเมื่อเจอ `EAGAIN`)
- `src/send_file.rs`: ฮุก `SendFileHost` และ `send_file_range` การตรวจสอบช่วงไฟล์, การถอยกลับเมื่อ bit เขียนไม่ได้, การสะสมขนาดการส่งที่สั้น, การระบุส่วนท้ายของไฟล์ และการจำแนกประเภทข้อผิดพลาดทั้งหมดจะถูกรวบรวมไว้ที่นี่
- `src/tcp.rs`: การดำเนินการสตรีมและฮุกการส่งแบบ scatter-gather ของ `StreamVecHost`
- `src/udp.rs`: ตารางกลุ่มดาต้าแกรม, การถอดรหัส ECN, หน้าต่าง GSO, การส่งข้อมูลสำหรับซ็อกเก็ตที่เชื่อมต่อแล้ว และฮุก `UdpBatchHost`
- `src/uds.rs`: การดำเนินการสตรีมของ Unix domain socket
- `src/net_ext.rs`: ตัวเลือกซ็อกเก็ตส่วนขยาย, การดูข้อมูลแบบไม่บริโภค และดาต้าแกรมแบบ scatter-gather
- `src/uds_pass.rs`: การส่งผ่านดิสคริปเตอร์ `SCM_RIGHTS`
- `tests/unit/ready.rs`: การทดสอบยูนิตสำหรับแคช ready และตารางสล็อตรุ่นย่อย; `tests/ready.rs`, `tests/udp.rs` และ `tests/tcp_vec.rs` ครอบคลุมช่องทางที่เปิดเผย

## การใช้งานและอินเทอร์เฟซ

ตัวอย่างต่อไปนี้ต้องเปิดใช้งานคุณสมบัติ `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // เปิด socket ที่ยังไม่ได้ผูกกับ loop ใด ๆ สามารถย้ายข้าม thread ไปยัง target core แล้ว adopt ได้
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### handle ของ socket

`UnboundSock` แทน descriptor ที่ยังไม่ได้ลงทะเบียน สามารถย้ายข้าม thread ได้; `sock_adopt` รับเลี้ยงบน target core, `sock_from_std_tcp` และ `sock_from_std_udp` รับช่วง handle จาก std library。`Sock<H>` เป็นของ core เดียว `ready` คืนค่า readiness cache ในตัว `belongs_to` ตรวจสอบความเป็นเจ้าของ

### ตารางความพร้อม

`SockReadyTable` ใช้ segmented slots และ alias จัดเก็บ handle, `ReadyKey` encode event key ของ kernel; `SockReady` cache สถานะพร้อมอ่าน/เขียน, EOF และ error bits, hot path อ่าน handle โดยตรง ไม่ borrow driver

### ส่งไฟล์

ต้องเปิด feature `tcp`。`send_file_range` ส่งช่วงของไฟล์เข้า stream socket ครั้ตักต่อเรียก syscall ครั้งเดียว payload ไม่ผ่าน user space:

- การตรวจสอบความเป็นเจ้าของ handle และสถานะปิดทำก่อนการรอทุกครั้ง: เมื่อ handle ไม่เป็นของ loop นี้ หรือ descriptor ปิดแล้ว จะ report error ทันที
- รับเฉพาะ stream socket เท่านั้น datagram handle คืนค่า `InvalidInput`
- ความยาวเป็นศูนย์คืน `Ok(0)` ก่อนการ clamp: `sendfile` ทีความความยาวศูนย์ว่าส่งถึงท้ายไฟล์ ไม่สามารถส่งต่อให้ kernel ได้ ดังนั้นเมื่อ offset ล้ำขอบเขตแต่ความยาวเป็นศูนย์ก็ไม่ report error
- ความยาวถูก clamp ตามช่วงที่ kernel signed offset ยังสามารถแสดงได้ เมื่อ offset เกินช่วงนั้นจะ report error หลัง clamp แล้วเป็นศูนย์ก็คืน `Ok(0)` เช่นกัน
- แต่ละรอบตรวจสอบ writable bit ใน cache ก่อน รอ write-ready เมื่อไม่พร้อมเท่านั้น การ wake-up โดยไม่ตั้งใจจะไม่ทำให้เกิด kernel syscall ที่ล้มเหลวแน่นอน
- แต่ละทักเริ่มต้นจาก `off + ส่งแล้ว` ความยาวไม่เกิน `SendFileHost::TRANSFER_MAX`; หลังรอครบรอบ resolve target descriptor ใหม่ handle ที่ปิดแล้วจะไม่ส่ง descriptor เก่าให้ kernel
- สะสมปริมาณที่คืบหน้าในรอบนี้ก่อนถึงท้ายไฟล์: เมื่อเรียกสำเร็จแต่ไม่คืบหน้า ให้จบตามปริมาณที่ส่งแล้ว
- `EINTR` retry ทันที `WouldBlock` ล้าง writable bit แล้วพักจนรอบถัดไป error อื่น ๆ propagate ขึ้น
- backend ให้เฉพาะ `SendFileHost::TRANSFER_MAX` และ `send_file_step`: ตัวแรกคือเพดานต่อทัก ตัวหลังคืนผลลัพธ์ kernel syscall กับจำนวนไบต์ที่คืบหน้า signal interrupt ก็ report ตามเดิม การจำแนก error ทำโดย skeleton อย่างเดียว

### การเชื่อมต่อ backend

`ReactorHost` ระบุเฉพาะการลงทะเบียน write-ready setup, reclaim hook และ platform policy; `ReactorInner` เก็บ shared state และ weak reclaim hook เมื่อ backend แต่ละตัว implement `ReactorHost` แล้ว การทำงานของ stream, datagram และ Unix domain จะถูก monomorphize โดย crate นี้

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` สร้าง forward impl ของ `*Driver` backend เหลือเฉพาะ public handle, platform syscall และ hook บางตัว; การปรับ descriptor ตอน adopt เป็นหน้าที่ของ `ReactorHost::tune_adopted` โดยค่าเริ่มต้นไม่ปรับเปลี่ยนอะไร contract ของ Unix domain และ filesystem สร้างโดย `uds_driver_impl!` และ `hio_fsblock::fs_driver_impl!`
