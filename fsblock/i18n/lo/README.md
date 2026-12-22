# hio_fsblock

hio ເຄື່ອງໂຍງໄຟລ໌ແບບບລັອກຄົງທີ່ທີ່ບັອກແອນແບບກ້ອນໃຊ້ງານ (ready-style) ໃຊ້ຮ່ວມ, ເຊື່ອມຕໍ່ລະຫວ່າງ Linux `epoll` ແລະ macOS `kqueue`: ຮຸ້ນ disk pool ແບບດາວ (lazy-start) ເປັນແປກ worker ເດີຍ, ແຮງດຶງດູງໄຟລ໌ທີ່ປ້ອງກັນການຍົກເລີກໄດ້ (cancel-safe) ຕະໜາມແປກ, ແລະ ການປັບແບບທົ່ວໄປຂອງ `FsDriver` ແລະ `FsExtDriver`.

ເລບຣູກ້ອນໃຊ້ງານບໍ່ສາມາດບັງຄັບໄຟລ໌ທົ່ວໄປໄດ້ໂດຍກົງ, ດັ່ງນັ້ນການສ່ອງທີ່ອາດຈະບລັອກໄດ້ທັງໝົດຈຶ່ງມອບໃຫ້ແປກ worker ຂອງຮຸ້ນ disk pool. ເມື່ອເຄື່ອງໂຍງຮ່ວມກັນໄວ້ແລ້ວ, ບັອກແອນທັງສອງຍັງເຫຼືອແຕ່ເລບຣູກິ່ງການ ແລະ ໂທລະຟູກ້ອນໃຊ້ງານ, ບໍ່ໃຫ້ແຕ່ລະຄົນເກັບໂຄດຟາມສີສະເປສຸດຊຶ່ງກັນ.

## ຄຸນສົມບັດຫຼັກ

- ການເລີ່ມຕົ້ນຊຸດດິສກແບບຊັກຊ້າ: `FsPool` ຈະສ້າງເທຣດເຮັດວຽກພຽງໜຶ່ງດຽວເມື່ອມີການດຳເນີນການກັບໄຟລ໌ເທື່ອທຳອິດເທົ່ານັ້ນ, ດັ່ງນັ້ນວົງຮອບເຄືອຂ່າຍຢ່າງດຽວຈຶ່ງບໍ່ໃຊ້ເທຣດດິສກ ແລະ ຄວາມຈຳຮູບວົງ.
- ໂຮກທະລຸດ: `FsPool` ລະບຶ `hio_trait::AuxDrain` (ແຈ້ງຂຶ້ນໃໝ່ໂດຍ `hio_posix::aux`), ລູບກະແສການພ້ອມຈະທະລຸດລາຍການທີ່ສຳເລັດແລ້ວກ່ອນຈະນອນ.
- ຮຸ້ງ slot ແບບ cache line ດຽວ: ເນື້ອຫາ ແລະ ແປກ worker ແລກລ່ຽງໜ້າທີ່ຜ່ານ ring SPSC ທີ່ 128 B ເປັນແຟັກໄດ໌ ສອງແນວ, `FsOp`, `SubJob` ແລະ `DoneJob` ທັງໝົດຈຳກັດຢູ່ໃນ cache line ດຽວ.
- ແຮງດຶງດູງປ້ອງກັນການຍົກເລີກ: `BlockFile` ອາໄສ `Rc<OwnedFd>` ຮ່ວມຄ້ອນ (descriptor), ເມື່ອຖືກຕິດອອກໃນອະນາຄົດ ເຮັດວຽກທີ່ອາດບໍ່ສົມບູນຍັງຢຶດຄ້ອນໄວ້, ແມ່ນສ້າງສິດສະເປສຸດ (last owner) ທີ່ຈັດການປິດ.
- ຫອດຕົ້ນຢູ່ໃນແປກທີ່ເປັນຂອງມັນ: ການແຍກຫອດຕົ້ນ ໂດຍ [hio_slab](https://docs.rs/hio_slab) ຈຳລັງສ້າງ ແລະ ແຈ່ງຢູ່ໃນເວລາສົມບູນ ຫຼື ຍົກເລີກ; ເຮັດວຽກທີ່ຖືກປ່ອຍ ຢູ່ຢູ່ໃນ slot ແມ່ນຢູ່ໃນແປກທີ່ສ້າງມັນ.
- ເກນໄຟລ໌ອ້າງໄພ: `FsBlockHost` ແຍກລະຫວ່າງເລບຣູບັອກແອນ ແລະ ຮຸ້ນ disk pool, ໂມດູວ `op` ປັບແບບ open/read/write/sync/alloc/advise/stat, ການປະຕິບັດກັບດີແຣັກຕໍຣີ, ການອ່ານຂຽນ hash, ຄອງ byte range ແລະ ການປະຕິບັດກັບ link ດ້ວຍ generic.
- ເກນຕົວເມື່ອເພີ່ມຂຽນ: ການຂຽນ hash ຂອງແຮງດຶງດູງຕີ່ຕໍ່ (append handle) ໃຊ້ `writev`, `O_APPEND` ຈະບໍ່ຖືກປ່ອຍເມື່ອໃຊ້ `pwritev` ເທື່ອ XNU, ແປດ offset ກໍ່ບໍ່ທັບທາງເນື້ອຫາທີ່ມີຢູ່ແລ້ວ.
- ແຕກຕ່າງລະຫວ່າງ platform ເປັນບ່ອນດຽວ: ແຕກຕ່າງລະຫວ່າງ Linux ແລະ Darwin ທາງ `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` ເກັບຢູ່ໃນ `cfg` ເກນຂອງ `hio_posix`, ໂປແກມນີ້ຮັບຜິດຊອບການຈັດການ ແລະ ຊີວະກຳຂອງແຮງດຶງດູງເທົ່ານັ້ນ.

## ເກນຂອງຄຸນສົມບັດ

| ຊື່ຄຸນສົມບັດ | ສ້າງຂຶ້ນຮ່ວມ | ຄຸນສົມບັດໃໝ່ |
| ---------- | -------- | -------------------------------------------------------------- |
| ລັກສະນະຫວ່າງເດີ່ມ | ບໍ່ມີ       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

ຕົ້ນທາງ non-Unix ບໍ່ compile ໂມດູວໃດໆ, crate ຍັງ build ໄດ້ປົກກະຕິ, ເຊື່ອມຕໍ່ກັບການກວດສອບ slice ທັງໝົດໃນ workspace.

## ໂຄງສ້າງໄຟລ໌

- `src/lib.rs`: ການຈັດໂມດູວ ແລະ ເກນ platform.
- `src/pool.rs`: ຮຸ້ນ disk pool ແບບດາວ, ring SPSC ສອງແນວ, ການສ່ອງ, ການຍົກເລີກ, ການແຈ່ງ ແລະ ແປກ worker.
- `src/file.rs`: ແຮງດຶງດູງ `BlockFile` ທີ່ແບ່ງປັນຄ້ອນທີ່ປ້ອງກັນການຍົກເລີກ.
- `src/op/`: `FsBlockHost`, ການປະຕິບັດຂອງ `FsDriver`/`FsExtDriver` ເຊິ່ງສາມາດປ່ຽນແປງໄດ້ໃນ `file.rs` / `dir.rs`, ແລະ `impl_fsblock_file!`, `fs_driver_impl!` ແລະ `fs_ext_driver_impl!` ໃນ `macros.rs`.

## ການໃຊ້ ແລະ ເກນ

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// ແຮງດຶງດູງ wake ທີ່ນ້ອຍທີ່ສຸດ: ເມື່ອຮຸ້ນ disk pool ສົມບູນການປະຕິບັດ ຈະໃຊ້ມັນຕື່ນເລບຣູບັອກແອນ.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // ສ້າງແລ້ວກໍ່ເລີ່ມແປກ worker; ການປະຕິບັດໄຟລ໌ທັງໝົດໃນຕໍ່ໄປ ສ່ອງລົງ ring SPSC ສອງແນວ.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### ຮຸ້ນ disk pool

`FsPool::start` ເລີ່ມເທຣດເຮັດວຽກພຽງໜຶ່ງດຽວ; `submit` ແລະ `submit_batch` ສົ່ງຄືນ `FsFuture`, ການຖິ້ມ future ແມ່ນການຍົກເລີກ. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` ແລະ `worker_qos` ສະແດງສະຖານະການເຮັດວຽກ, ສ່ວນ `reclaim_idle` ເກັບກູ້ຊ່ອງວ່າງທີ່ບໍ່ໄດ້ໃຊ້.

### ແຮງດຶງດູງໄຟລ໌

`BlockFile::from_owned_fd` ລ້ອມຄ້ອນ, `cloned_fd` ເຮັດວຽກທີ່ອາດບໍ່ສົມບູນ ກໍລະນີເກັບ `Rc<OwnedFd>` ໜຶ່ງ, `detach_fd` ຕາດຄ້ອນກ່ອນປິດ; `belongs_to` ກວດສອບວ່າແຮງດຶງດູງເປັນຂອງ driver ທີ່ໃຊ້ຢູ່ຫຼືບໍ່.

### ການປະຕິບັດຂອງ driver

`FsBlockHost` ກຳຈັດລັກສະນະຂອງລູບກະແສຫຼັງຫຼັງແລະກຳປັ່ນເລື່ອນ; ຟັງຊັນທີ່ສາມາດປ່ຽນແປງໄດ້ ເຊັ່ນ `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` ໃນ `hio_fsblock::op` ຈະສົ່ງຄຳຮ້ອງຂໍໄປຍັງກຳປັ່ນ, ແລະສົ່ງກັບການລະບຶ `FsDriver`/`FsExtDriver` ທັງໝົດ. `run_fd_blocking` ເຮັດໃຫ້ closure ຜ່ານເຂົ້າໃສ່ worker thread ໃນຂະນະທີ່ກຳລັງເກັບຢູ່ `Rc<OwnedFd>`, `file_target` ຈະກວດສອບຄວາມເປັນເຈົ້າຂອງຂອງ handle ກ່ອນຈະເອົາ descriptor.

ການດຳເນີນການທີ່ສົ່ງຄືນ `()` ຫຼື `bool` ຈະໃຊ້ `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` ແມ່ນຮູບແບບ descriptor ຂອງມັນ): ຜົນລັບຖືກສົ່ງຄືນພ້ອມກັບໂຕທີ່ສຳເລັດ, ບໍ່ຈັດສັນຊ່ອງຜົນລັບແຍກອອກໃຫ້ແຍກອີກ.

ອ່ານ-ຂຽນແບບກະຈາຍຈະແຍກບັບເຟີໂດຍກົງເຂົ້າຕາຕະລາງສ່ວນແບບຊຸດ, ການຈັດລຽງຂອງຕາຕະລາງສ່ວນຄືກັນກັບ `iovec` ຂອງເຄີເນລ, ແລະ ເວັກເຕີທີ່ເກີນຂະໜາດເນື້ອຫາໃນເພດກໍບໍ່ຕ້ອງສ້າງຕາຕະລາງຊິບສື່ກາງອີກ.
