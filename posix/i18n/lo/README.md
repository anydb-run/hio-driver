# hio_posix

ພື້ນຖານ POSIX ຮ່ວມຂອງ hio runtime, ຫ້ອມຊຸດອະໄພສາມາດ Unix ນິຍົມທີ່ backend ຂອງ Linux ແລະ macOS ສ່ວນປະດິດກັນ: ການ retry system call, socket address ແລະ options, Unix domain socket, ການກ້າວ file system ແລະ signal mapping. ການກວດຫາ topology, signal engine, ການສວນ directory ເປັນ batch, ການສ້າງ process ແລະ ການລະງັບ file ສະໜອງໂດຍ [hio_linux_sys](https://docs.rs/hio_linux_sys), ສ່ວນ portable ຂອງ shared memory mapping ແລະ subprocess environment encoding ວາງຢູ່ທີ່ນີ້; blocking file pool ແລະ file contract ສາມາດທົ່ວໄປສະໜອງໂດຍ [hio_fsblock](https://docs.rs/hio_fsblock).

readiness loop ຂອງ backend ສອງຕົວຂອງ system ແຕກຕ່າງກັນ, ແຕ່ system call ລະດັບລຸ່ມຕ່ຳກ່ຽວກັນເກືອບເທົ່າກັນ. ໃສ່ code ເຫຼົ່ານີ້ຢູ່ບ່ອນດຽວ, backend ຮັກສາໄວ້ແຕ່ completion mechanism ຂອງຕົນເອງເທົ່ານັ້ນ, ຄວາມແຕກຕ່າງດ້ານ kernel adaptation ຖືກສະແດງຮ່ວມກັນດ້ວຍ `cfg` branch.

## ຂໍ້ສະເພາະໃຫຍ່

- encode socket address ເທື່ອດຽວ: `SockAddrBuf` ຮອງຮັບທັງ fixed-length address ຂອງ Linux ແລະ `sin_len` prefix ຂອງ Darwin, bind, connect, accept ແລະ name lookup ໃຊ້ຮ່ວມກັນ.
- ກຳຈັດສຳເນັດ Unix domain socket ທີ່ຊ້ຳກັນ: `SockAddrUn`, `bind_fd`, `reclaim_stale` ຈັດການເສັ້ນທາງໄຟລ໌, Linux abstract namespace ແລະ ການກວດຫາ socket ທີ່ຍັງຄົງຄ້າງຢ່າງເອກະພາບ.
- ລໍາບາດກັບ signal mapping ຮ່ວມກັນ: ການແປ POSIX signal number ກັບ `SignalKind` ຮັກສາໄວ້ແຕ່ຊິ້ນດຽວ. `sigaction` handler ຂອງ Linux, wakeup descriptor slot ແລະ process-level registry ຖືກສະໜາມໂດຍ hio_linux_sys; macOS `kqueue` ຮັກສາ installation ແລະ delivery mechanism ຂອງຕົນເອງໄວ້.
- shared memory ທີ່ portable: `PosixShm` ລໍາບາດກັບ `MAP_SHARED` mapping, ການກວດສອບບໍລິມາດ backing object, ການກໍາລັງແຍກ descriptor ແລະ ການປ່ອຍ, ວິທີການສ້າງຍັງສະໜອງໂດຍ backend ແຕ່ລະຕົວ.
- ພື້ນຖານ subprocess: `encode_env_pair` / `build_envp` ວິທີການ encode environment ຫ່າມໃນ fork ຫື່ນ `posix_spawn`, `proc_kill` ລໍາບາດກັບ ແລະ ເຕີມ standard signal ຮ່ວມກັນ.
- ບັນຊີລາຍ weak hook: `AuxList` ໃຊ້ `WeakHookList` ຈາກ [hio_slab](https://docs.rs/hio_slab) ເພື່ອເກັບ weak hook; ແຕ່ລະຮອບຈະຍົກລະດັບ hook ທີ່ຍັງສູງເປັນ `Rc` ແລ້ວສົ່ງໃຫ້ຝ່າຍເອີ້ນໃຊ້; callback ຈະດຳເນີນຫຼັງຈາກການຢືມໃຊ້ສິ້ນສຸດ, ສາມາດເຂົ້າຮອບຊ້ຳໄດ້, hook ທີ່ຕາຍແລ້ວຈະຖືກຕັດອອກພ້ອມກັບການລ້າງໃນຄັ້ງດຽວ.

## Feature gate

- ຄຸນສົມບັດເປົ່າໂດຍຄ່າເລີ່ມຕົ້ນ: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, ຕົວເລືອກ socket ແບບເລກ, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` ມີ keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, ຂີດຈຳກັດການສົ່ງເປັນກຸ່ມ ແລະ ການຊ່ວຍເຫຼືອຂໍ້ມູນສຳຮອງ
- `tcp` (ພ້ອມທັງເປີດ `net`): `connect_in_progress` / `take_sock_error` (ໃຊ້ຮ່ວມກັບ `uds`)
- `udp` (ພ້ອມທັງເປີດ `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux ຍັງມີ `UdpAux`, `set_gro` ແລະ ສະຖານະ `GSO_OFF` / `GSO_STUCK`
- `uds` (ພ້ອມທັງເປີດ `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` ຂອງ `uds_pass` (ຂີດຈຳກັດ `MAX_PASS_FD` ກຳນົດໄວ້ໃນສັນຍາ `hio_trait`) ແລະ ການເຂົ້າລະຫັດ/ຖອດລະຫັດ ພ້ອມທັງການກວດສອບຂໍ້ຄວາມຄວບຄຸມ `SCM_RIGHTS`; `extract_pass_fd_into` ເພີ່ມໄປຍັງລາຍການ descriptor ຂອງຝ່າຍເອີ້ນໃຊ້ໂດຍກົງ ໂດຍບໍ່ຈຳເປັນຕ້ອງໃຊ້ `Vec` ຊົ່ວຄາວ.
- `fs`: ການຊ່ວຍເຫຼືອ POSIX open/sync/allocate/advise/range lock/link
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

ເປົ້າໝາຍທີ່ບໍ່ແມ່ນ Unix ບໍ່ compile ເອກະລານໂມດູນໃດ, crate ຍັງສາມາດ build ໄດ້ປົກກະຕິ, ເຮັດໃຫ້ການກວດສອບ slice ຂອງ workspace ທັງໝົດງ່າຍຂຶ້ນ.

## ລາຍການ file layout

- `src/lib.rs`: ການຈັດໂມດູນ ແລະ feature gate.
- `src/err.rs`: ການກັບຄືນ error, ການ retry signal interruption ແລະ ການສ້າງ invalid parameter.
- `src/aux.rs`: ເປັນ registry ຂອງ auxiliary completion hook `AuxList` (ລະດັບລຸ່ມຕ່ຳແມ່ນ `hio_slab::WeakHookList`) ແລະ ການກູ້ຄືນ wakeup list.
- `src/guard.rs`: ວິທີການ raw descriptor helper `check_raw_fd` ແລະ `set_cloexec`.
- `src/net.rs`: ທີ່ຢູ່ socket, ການສັງເກດຊື່, ຕົວເລືອກແບບເລກ, ການນຳໃຊ້ການກຳນົດຄ່າ ແລະ ການແບ່ງຂະໜາດການສົ່ງ-ຮັບ.
- `src/net_ext.rs`: keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, ຂີດຈຳກັດການສົ່ງເປັນກຸ່ມ ແລະ ການຖອດລະຫັດຂໍ້ມູນສຳຮອງ.
- `src/udp.rs`: ສະຖານະການກວດກາ GSO/GRO ຂອງ datagram ໃນ Linux, `UdpAux` ແລະ `set_gro`.
- `src/uds.rs`: Unix domain socket address, ວິທີການ open, ວິທີການ bind ແລະ ການກູ້ຄືນ file ທີ່ຍັງເຫຼືອ.
- `src/uds_pass.rs`: ການສົ່ງຜ່ານ descriptor `SCM_RIGHTS`, ບັບເຟີຄວບຄຸມ `CmsgPassBuf`, ການກວດສອບ ແລະ ການເຂົ້າລະຫັດ/ຖອດລະຫັດຂໍ້ຄວາມຄວບຄຸມ.
- `src/fs.rs`: ວິທີການ POSIX file ແລະ directory system call.
- `src/signal.rs`: ການແປ POSIX signal number ແລະ signal kind, ໃຫ້ backend ແຕ່ລະຕົວ ແລະ hio_linux_sys ໃຊ້ຮ່ວມກັນ.
- `src/shm.rs`: `MAP_SHARED` mapping ແລະ ການກໍາລັງແຍກ shared memory descriptor.
- `src/proc.rs`: subprocess environment encoding ແລະ signal delivery.
- `src/tty.rs`: ການສັງເກດຂໍ້ມູນ terminal ແລະ ການປ້ອງກັນໂໝດ raw.

## ວິທີໃຊ້ ແລະ interface

ຕົວຢ່າງຕໍ່ໄປຕ້ອງ enable `net` feature:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // encode IPv4 ແລະ IPv6 address ເທື່ອດຽວ, bind, connect, accept ໃຊ້ buffer ດຽວກັນ.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // ເມື່ອ system call ຖືກ signal interrupt, ຈະ retry, ອຸດຕະຮຸນອື່ນກັບຄືນແບບປົກກະຕິ.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // ຕັກຖາດ closed descriptor, ກະຈ່ອນບໍ່ໃຫ້ -1 ເຂົ້າກັບ kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### ທີ່ຢູ່ socket

`SockAddrBuf` ສາມາດເກັບໄດ້ທັງທີ່ຢູ່ແບບຄວາມຍາວຄົງທີ່ຂອງ Linux ແລະ ຂໍ້ຕໍ່ `sin_len` ຂອງ Darwin; `from_addr`, `as_ptr`, `addr_len` ແລະ `to_addr` ກວມຄອບ bind, connect, accept ແລະ ການສັງເກດຊື່. ການຈັດເກັບທີ່ຢູ່ຈະເລີ່ມຕົ້ນຕາມຄວາມຈຳເປັນ: `from_addr` ຂຽນແຕ່ຮູບແບບທີ່ໃຊ້ງານຢູ່, `to_addr` ອ່ານແຕ່ຂໍ້ຕໍ່ທີ່ໄດ້ຂຽນໄວ້ຕາມຄວາມຍາວ; ເສັ້ນທາງການສົ່ງຈະບໍ່ລ້າງສ່ວນທ້າຍຂອງບ່ອນເກັບຂໍ້ມູນອີກຕໍ່ໄປ.

### ການປັບຄ່າ socket

ໂມດູນ `net` ສະໜອງໂຟງຊັນພື້ນຖານສຳລັບການເຂົ້າລະຫັດທີ່ຢູ່ ແລະ ຕົວເລືອກແບບເລກ; `net_ext` ດຳເນີນການ keepalive, linger, broadcast, TTL, IPv4 multicast, `sock_fionread` ແລະ `sock_peer` ເທິງພື້ນຖານນັ້ນ. `apply_sock_cfg` ຈະນຳ `SockCfg` ໄປໃຊ້ກັບ descriptor, `connect_in_progress` ແລະ `take_sock_error` ຈັດການການສ້າງການເຊື່ອມຕໍ່ແບບ asynchronous; ຫຼັງຈາກເປີດ `udp` ຍັງມີ `set_sock_tos` / `set_sock_ttl` ທີ່ຂຽນລົງໃນຟີລດ໌ IPv4 ຫຼື IPv6 ຕາມ address family.

### ການຖ່າຍໂອນ datagram

`UdpAux` ເກັບສະຖານະການກວດກາ `UDP_SEGMENT` ຂອງ socket ແບບ datagram ໃນ Linux ແຕ່ລະໂຕ: `GSO_OFF` ໝາຍຄວາມວ່າ kernel ປະຕິເສດ ຫຼື ປິດໄປແລ້ວ, `GSO_STUCK` ໝາຍຄວາມວ່າການ reset ແບບເປັນກາງລົ້ມເຫຼວ ແລະ kernel ຈະແບ່ງຂໍ້ມູນຕາມຂະໜາດ segment ທີ່ກວດກາຕັ້ງແຕ່ນັ້ນເປັນຕົ້ນໄປ; ທັງສອງສະຖານະຖືວ່າຖືກປິດໃຊ້, `gso_max_seg` ຈະສົ່ງຄືນ 1 ແລະ `GSO_PROBE_SEG` ຕາມລຳດັບ. `set_gro` ເປີດ/ປິດການລວມຂໍ້ມູນຢູ່ຝ່າຍຮັບ, ແລະ ຖ້າ kernel ບໍ່ສະໜັບສະໜູນຕົວເລືອກນີ້ກໍຈະຮັກສາພຶດຕິກຳເດີມໄວ້.

### ການລອງເຮັດ system call ໃໝ່

`retry_eintr` ຈະ run closure ຕີ່ໄປເມື່ອກັບຄືນ `EINTR`, `retry_eintr_size` ຕັ້ງແລ້ບ system call ທີ່ກັບຄືນ `isize`; ອຸດຕະຮຸນອື່ນກັບຄືນເປັນ `IoError` ແນບ, `interrupted` ແລະ `would_block` ໃຊ້ແຍກ retry ແລະ readiness.

### ການຊ່ວຍເຫຼືອ descriptor

`check_raw_fd` ຕັກຖາດ closed ເລື່ອນກ່ອນຈະຂາຍໃຫ້ kernel, `set_cloexec` ຕັ້ງ flag ໃຫ້ descriptor ການ close ຈະ release ຕາມ.

### ການສົ່ງຜ່ານ descriptor

ໂມດູນ `uds_pass` ຫໍ່ການສົ່ງຜ່ານ descriptor `SCM_RIGHTS`: `CmsgPassBuf` ສະໜອງບັບເຟີຄວບຄຸມທີ່ຈັດຂະໜາດຕາມ word, ແລະ ໜຶ່ງຂໍ້ຄວາມສາມາດພາ descriptor ໄດ້ສູງສຸດ `MAX_PASS_FD` ຕາມສັນຍາ. `validate_send_pass` ແລະ `validate_recv_pass` ກວດສອບຄວາມຍາວຂອງ payload, ລາຍການ handle ແລະ ຄວາມຈຸຂອງຝ່າຍຮັບກ່ອນເຂົ້າ system call; `fill_pass_cmsg` ຂຽນຂໍ້ຄວາມ `SCM_RIGHTS` ລົງໃນ `CmsgPassBuf` ໂດຍບໍ່ກວດກາຂອບເຂດອີກຄັ້ງ, `extract_pass_fd_li` ດຶງ descriptor ອອກມາ ແລະ ກຳນົດ `FD_CLOEXEC` ໃນເວັ້ນທີ່ບໍ່ແມ່ນ Linux; ເມື່ອເກີດການຕັດຂາດ `MSG_CTRUNC` ຫຼື ການຍົກເລີກແບບ asynchronous (`close_pass_fd_li`), ມັນຈະປິດ descriptor ທີ່ຕິດຕັ້ງໄວ້ໂດຍໃຊ້ພື້ນທີ່ O(1) ແລະ ບໍ່ມີການຈັດສັນ heap.

### ບັນຊີລາຍ weak hook

`AuxList` ໃຊ້ `Weak<dyn AuxDrain>` ດັງບັນທຶກ hook ເກັ່ນນ້ຳ, `register` ເພີ່ມເຂົ້າ, `take_live` ປັບຂຶ້ນ hook ຊີວິດ, `give_back` ຕ້ອນກັບ, `reclaim_idle` ຄັດຕອດຂໍ້ທີ່ຕາຍແລ້ວຕາມຈຳນວນ, `has_idle_capacity` ໃຫ້ວົງຈອນຈຸດເກີດການກວດສອບວ່າຕ້ອງການເກັ່ນນ້ຳຫຼືບໍ່, `wake_li` ເດີນການ callback ຫຼັງຈາກສິ້ນສຸດການຍືມ.
