# hio_linux_sys

พื้นฐาน system primitive เฉพาะ Linux ของ hio runtime ซึ่ง backend แบบ completion ของ `io_uring` และ backend แบบ readiness ของ `epoll` ใช้ร่วมกัน: การตรวจจับ topology, นาฬิกา monotonic, kernel TLS, การสแกนไดเรกทอรีแบบ batch, การ spawn process, shared memory แบบ anonymous, signal engine และการ monitor file/process ที่อาศัย `inotify` กับ `pidfd`。

backend Linux ทั้งสองฝั่งมีกลไก completion ต่างกัน แต่ syscall ฐานเกือบจะเหมือนกัน การรวบรวม primitive เหล่านี้ไว้จุดเดียวทำให้ backend เหลือแค่ event loop กับการ bind contract ส่วนความแตกต่างระหว่าง kernel ให้ `cfg` และ feature gate เป็นผู้แสดง。

## ลักษณะหลัก

- อ่าน topology ครั้งเดียว: `probe_cpu_li` อ่านแค่ affinity mask กับ sysfs attribute ที่ kernel รายงาน ทำให้ข้อจำกัดของ container cpuset และ `taskset` มีผลโดยอัตโนมัติ; กลุ่ม big.LITTLE, NUMA node และ SMT sibling ถูก parse ครบ, `LinuxTopo` กับ `LinuxClock` implement `Topology` กับ `Clock` โดยตรง。
- การแยกการผูกคอร์ออกจากเวลา: `pin_current` ตั้งค่า mask การผูกและนโยบายหน่วยความจำ, `confine_current` จำกัดเธรดให้อยู่ในกลุ่ม CPU ที่กำหนดโดยยังคงความยืดหยุ่นในการจัดตารางเวลา, `pin_verify` ตรวจสอบว่าเธรดปัจจุบันผูกอยู่กับ CPU เป้าหมายเท่านั้นหรือไม่, `mono_now_ns` อ่านค่านาโนวินาทีจาก `CLOCK_MONOTONIC`
- การแมป Kernel TLS ให้ตรงกับ Kernel ABI แบบเดิม: `TlsCryptoInfo` และโครงสร้างคีย์ของเรคคอร์ดทั้งสามแบบจัดเรียงแบบไบต์ต่อไบต์ตาม `linux/tls.h` โดยขนาด การจัดเรียง และออฟเซ็ตจะถูกตรวจสอบด้วย assertion ในขั้นตอนคอมไพล์ ส่วนไบต์ของคีย์จะถูกล้างให้เป็นศูนย์ด้วย volatile write เมื่อถูกทำลาย `probe_kernel_tls` เก็บผลการตรวจจับไว้ในแคชของโปรเซสหนึ่งครั้ง; `install_ktls_stream` ปฏิเสธ handle ที่ไม่ใช่แบบสตรีมแล้วส่งต่อไปยัง `install_ktls_key` หากสำเร็จจะพยายามเปิดใช้งาน `TLS_TX_ZEROCOPY` (ของเคอร์เนลคือ `TLS_TX_ZEROCOPY_RO`, 5.19+) และ `TLS_RX_EXPECT_NO_PAD` (6.0+) หากเป็นเคอร์เนลเวอร์ชันเก่าที่ปฏิเสธก็ไม่ส่งผลกระทบต่อการติดตั้ง
- signal engine ระดับ process: handler ของ `sigaction` แค่เพิ่ม generation counter แบบ lock-free แล้วเขียนลง wake descriptor ที่ลงทะเบียนแล้ว; `LinuxSignalState` latch การส่งตาม generation ลง pending bits การติดตั้ง `0 -> 1` กับการ restore `1 -> 0` ใช้ process disposal ชุดเดียวกัน
- การสแกนไดเรกทอรีรอบเดียว: `read_dir_bulk` เรียก `getdents64` ซ้ำๆ บน directory descriptor เดียว และใช้ `statx` บน descriptor เดียวกันเพื่อเติม metadata ให้ครบถ้วนสำหรับแต่ละเอนทรี สำหรับเคอร์เนลเวอร์ชันเก่าจะย้อนกลับไปใช้ `fstatat`; บัฟเฟอร์แบบกลุ่มจะถูกนำกลับมาใช้ใหม่โดย thread-local และจะถูกจัดสรรและล้างข้อมูลเพียงครั้งแรกเท่านั้น `volume_info` ใช้ `statfs` และ `FS_IOC_GETFLAGS` เพื่อตรวจสอบพื้นที่ว่างและการแปลงตัวพิมพ์ใหญ่-เล็ก
- spawn process โดยไม่เกิด race: path search, env merge, arg encoding, inherited descriptor validation และการต่อ stdio ทำเสร็จก่อน `fork` ทั้งหมด; กระบวนการลูกใช้แค่ syscall ที่ async-signal-safe, ถ้า `execve` ล้มเหลวจะส่งกลับผ่าน error pipe แบบ close-on-exec แล้ว reap กระบวนการลูก
- shared memory แบบ anonymous ที่ seal: `shm_create` จัดสรรด้วย `memfd_create` แล้ว seal ด้วย `F_SEAL_SHRINK` เพื่อหลีกเลี่ยงชื่อซ้ำใน `/dev/shm` กับเศษเหลือหลัง crash; `shm_from_raw` ตรวจ validity ของ descriptor ก่อนรับ ownership
- การฟังด้วยดิสคริปเตอร์เดียว: `LinuxDirWatch` ถือดิสคริปเตอร์ `inotify` แบบไม่บล็อกเพียงตัวเดียวพร้อมตัวระบุการเฝ้าดูของเคอร์เนล ชื่อเหตุการณ์วิเคราะห์ตามไบต์ดิบ; `open_pidfd` และ `reap_pidfd` ใช้ `pidfd` รอคอยการสิ้นสุดของโปรเซสลูก เคอร์เนลรุ่นเก่าจะกลับไปใช้ `waitpid`。การรอหลายรายการบนแฮนเดิลเดียวกันจะถูกลงทะเบียนแยกกัน การยกเลิกจะยกเลิกเฉพาะการลงทะเบียนครั้งปัจจุบันเท่านั้น; หากการส่งมอบอำนาจการโพลล์ยังไม่เสร็จสิ้น จะส่งต่อไปยังผู้รอที่ยังทำงานอยู่รายถัดไปตามโทเค็นที่ลงทะเบียนไว้。

## Feature Gate

| ชื่อ feature | เปิดพร้อม         | ความสามารถใหม่                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| คุณสมบัติว่างตามปกติ | ไม่มี              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) และโมดูล `topo` (โทโพโลยี, การผูกคอร์, `parse_cpu_list`, นาฬิกาแบบ monotonic) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | ไม่มี               | โมดูล `ktls`: ค่าคงที่ `SOL_TLS`, `TCP_ULP`, `TLS_*`, โครงสร้างคีย์ของเรคคอร์ด, `probe_kernel_tls`, `install_ktls_stream` และ `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` และ `POSIX_SUPPORTED` ที่ส่งออกซ้ำ                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

สำหรับเป้าหมายที่ไม่ใช่ Linux จะไม่คอมไพล์โมดูลใดๆ แต่ crate ยังคงสามารถสร้างได้ตามปกติ เพื่อให้ง่ายต่อการตรวจสอบ slice ทั่วทั้ง workspace

## โครงสร้างไฟล์

- `src/lib.rs`: การจัด module และ feature gate
- `src/topo.rs`: mask การผูก, การวิเคราะห์ขนาดคอร์ sysfs และ NUMA, การผูกคอร์, `parse_cpu_list` ที่ไม่มีการจัดสรรหน่วยความจำในรอบเดียว, CPU ปัจจุบัน, `LinuxTopo`, `LinuxClock` และ `mono_now_ns`
- `src/eventfd.rs`: การสร้างและ drain wake counter ที่ backend Linux ทั้งสองใช้ร่วมกัน
- `src/volume.rs`: block geometry ของ volume และการ probe case-folding ใช้ร่วมกันระหว่าง batch directory scan กับ mount snapshot
- `src/ktls.rs`: ค่าคงที่ของ Kernel TLS, โครงสร้างคีย์ของเรคคอร์ด, `probe_kernel_tls`, `install_ktls_stream` และ `install_ktls_key` (คุณสมบัติ `ktls`)
- `src/signal.rs`: `sigaction` handler, wake descriptor slot, registry ระดับ process และ signal handle（feature `signal`）
- `src/fs_bulk.rs`: batch scan ด้วย `getdents64` และ metadata แบบ `statx`（feature `fs`）
- `src/proc.rs`: spawn `fork`/`execve` แบบ race-free, descriptor whitelist และ signal delivery（feature `proc`）
- `src/shm.rs`: การจัดสรร, import และ mapping shared memory แบบ `memfd` ที่ seal（feature `shm`）
- `src/watch.rs`: การเฝ้าดูไดเรกทอรีด้วย `inotify`, การรอให้โปรเซสสิ้นสุดด้วย `pidfd` และมาสก์การ poll ของ raw descriptor (ฟีเจอร์ `watch`); `drive_dir_watch`, `wait_proc_exit` และ `wait_raw_fd` รวบรวมความแตกต่างของโฟลว์การรอที่ยังเหลืออยู่เพียงอย่างเดียวระหว่างแบ็กเอนด์ Linux ทั้งสอง
- `src/mount.rs`: snapshot ของ `/proc/self/mountinfo`, การจัดเรียงและเปรียบเทียบส่วนต่าง และการเฝ้าฟังการ mount ด้วย `LinuxMountWatch` (คุณสมบัติ `watch`)

## การใช้งานและ interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // คืนค่าเฉพาะ logical core ที่ kernel affinity mask อนุญาต; container cpuset กับ taskset มีผลโดยธรรมชาติ
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Bind thread ปัจจุบัน แล้วอ่านกลับเพื่อ verify
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // นาฬิกา monotonic ระดับนาโนวินาที, origin เป็นค่าใดก็ได้, เปรียบเทียบได้เฉพาะกับอ่านจากนาฬิกาเดียวกัน
  let _now = mono_now_ns();
  Ok(())
}
```

### Topology และ Clock

`probe_cpu_li` คืนค่า logical core ที่อนุญาต; `LinuxTopo` กับ `LinuxClock` implement `Topology` กับ `Clock` ตามลำดับ。`pin_current` bind thread, `confine_current` จำกัด thread ไว้กับกลุ่ม core โดยยังรักษาความยืดหยุ่นในการ schedule, `pin_verify` อ่านกลับเพื่อ verify

### Kernel TLS

`TlsCryptoInfo` และคีย์ของเรคคอร์ดทั้งขาเข้าและขาออกจัดเรียงตาม `linux/tls.h` โดย `probe_kernel_tls` จะเก็บผลการตรวจจับไว้ในแคชหนึ่งครั้ง และ `install_ktls_stream` จะตรวจสอบ handle ว่าเป็นแบบสตรีมก่อน จากนั้นจึงส่งต่อให้ `install_ktls_key` ติดตั้งคีย์บน socket

### การ monitor ไดเรกทอรีและ process

`LinuxDirWatch::open` สร้างการฟัง `inotify` ส่วน `drain_event_li` วิเคราะห์เหตุการณ์ตามไบต์ดิบ; `open_pidfd` และ `reap_pidfd` รอคอยการสิ้นสุดของโปรเซสลูก เคอร์เนลรุ่นเก่าจะกลับไปใช้ `waitpid`。เมื่อแฮนเดิลที่กำลังโพลล์ดิสคริปเตอร์ที่ใช้ร่วมกันถูกปิด จะได้รับการปลุกและคืนสถานะปิด; การยกเลิกการลงทะเบียนการเฝ้าดูของเคอร์เนลจะเกิดขึ้นก่อน callback ปลุกใดๆ การเปิดการเฝ้าดูสำหรับพาธเดียวกันใหม่ภายใน callback จะยังคงมีผลอยู่。

### Shared Memory

`shm_create` จัดสรรด้วย `memfd_create` แล้ว seal ด้วย `F_SEAL_SHRINK`, `shm_from_raw` ตรวจ validity ของ descriptor ก่อนรับ
