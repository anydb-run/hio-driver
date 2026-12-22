# hio_bare

ໜ້າທ້າຍແບບ bare-metal ແລະ unikernel ຂອງ hio. ມັນໃຊ້ `BarePlatHook` ອັນໜຶ່ງທີ່ໄດ້ຮັບຈາກໂຄດລະດັບແຜງ ເພື່ອແທນການເອີ້ນລະບົບປະຕິບັດການ: ໂໜ່ງເວລາແບບ monotonic, ການນອນຍາວດ້ວຍ `wfi` ແລະ ການຂັດຈັງຫວະລະຫວ່າງຄອ, ພ້ອມທັງວົງແຫວນຄົບຖ້ວນສອງເສັ້ສຳລັບອຸປະກອນແບລັອກ ແລະ ແຄຣດ໌ເຄືອຂ່າຍ. ຄວາມສາມາດໃນດ້ານຕ່າງໆ ເຊັ່ນ ການລະບຸຊື່ໄວ, ການຕິດຕາມການແມັງ, ໜ່ວຍຄວາມຈຳແບ່ງປັນ, ການແຍກງານ, ຄອນໂຊລ ແລະ ສັນຍານ ຈະຖືກເຊື່ອມຕໍ່ຜ່ານດອກໄຮ້ດ້ານເຂດທີ່ສາມາດແຊກແຊງໄດ້, ບໍ່ຈຳເປັນຕ້ອງຍູ້ອຸປະກອນທັງໝົດເຂົ້າໄປໃນອິນເຕີເຟດດຽວກັນ.

Driver ຂຶ້ນກັບ `core` ແລະ `alloc` ເທົ່ານັ້ນ, ສາມາດ compile ໄດ້ໂດຍກົງເທິງ `target_os = "none"`. Submission ຍັງຄົງເປັນຂອງ loop thread: runtime ເອີ້ນ descriptor ຈາກ submission queue ແລ້ວ program device, ຫຼັງຈາກ device ສຳເລັດ ກັບຄຶ້ນ `BareDoneItem` ໄປ completion ring ຂອງ hook, hook ເຮັດພຽງ interrupt-side ops ທີ່ບໍ່ allocate ແລະ ບໍ່ lock. Domain hooks ຖືກ execute ຢ່າງ sync ເທິງ owner core, ສາມາດ hold board-level lock ໄດ້ໜ້ວໜາ, ແຕ່ບໍ່ໄດ້ block ຫຼື sleep.

## ລັກສະນະຫຼັກ

- Submission ring ທັງສອງ ແລະ completion ring ທັງສອງ: ແຖບ request ຂອງ block device ແລະ network ຕັ້ງຮູ້ບໍລິສັດໃຫ້, board-level code ເອີ້ນ descriptor ຕາມ queue, ເບື້ອງ interrupt ເອີ້ນ completion ຕາມ slot key.
- Slot table ຂະຫຍາຍຕາມຄວາມຕ້ອງການ: ເວລາ driver ເລີ່ມຕົ້ນບໍ່ reserve slot, capacity ຂະຫຍາຍຕາມ page ເວລາ write ຄັ້ງທຳອິດ ຈົນເຖິງ `sq_cap` ຂີດເທິງ, slot address ຄົງທີ່ທົ່ວຊ່ວງຊີວິດຂອງ descriptor.
- Generation ປ້ອງກັນ reuse: ເວລາ release slot ເພີ່ມ generation, ຫຼັງຈາກ cancel task ທີ່ completion ເດີອັດ ຖືກຈັດເປັນ stale completion ເພາະ generation ບໍ່ກົງ, ບໍ່ມີທາງ hit slot ທີ່ຖືກ reuse.
- ການປຸກທີ່ບໍ່ເສຍຂໍ້ມູນ: ລະຫັດການປຸກ ແລະ ຈຳນວນຄົບຖ້ວນຈະຖືກກົດເຂົ້າໄປໃນ `AtomicU64` ໜຶ່ງ, ເພື່ອຮັບເອົາການແຈ້ງແລະເລື່ອນຍຸກສະໄໝດ້ວຍ CAS ເທື່ອດຽວ; ກ່ອນຈະນອນຈະມີການກວດສອບໃນຂອບເຂດວິກິດດຽວກັນ, ສ່ວນການລໍຖ້າດົນຈະໃຊ້ `wfi` ບວກກັບການຂັດຈັງຫວະລະຫວ່າງຄອ.
- Orthogonal features: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` ຕ່າງເປັນຂອງຕົນເອງ; ໂດຍ default ທຸກວ່າປິດ, ສາມາດ combine ໄດ້ກັບ `aarch64-unknown-none` ແລະ `x86_64-unknown-none`.
- ຮອຍຂົງເຂດທີ່ສາມາດເຊື່ອມຕໍ່ໄດ້: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` ແມ່ນຕິດຕັ້ງຜ່ານ `BareDriver::set_*_hook`; ເມື່ອຂາດຮອຍ, ອຸດສາຫະພາບທີ່ກ່ຽວຂ້ອງຈະກັ້ນຄືນ `Unsupported`, ແລະ `cap()` ກໍຈະປິດອຸດສາຫະພາບນັ້ນຕາມມາ.
- Handle ownership validation: mount watch ແລະ signal watch handle ມີ owner id, ຖ້າໃຫ້ driver ອື່ນໃຊ້ ກັບຄຶ້ນ `InvalidInput`, ບໍ່ມີທາງ operate slot ທີ່ບໍ່ກ່ຶກັບ.
- ບໍ່ມີການຕາມລັບມາດຕະຖານ: ການຜິດພາດພາຍໃນຂອງ driver ຄ່ງ `Display` ໂດຍມື ແລະ ປ່ຽນເປັນ `hio_trait::IoError`, ຮັກສາເລກສະຖານະຕັ້ງເດີມຂອງເຄື່ອງ; hook ຕາມດ້ານກັບຄືນ `IoResult` ຕັ້ງໜ້າ, ໂຄງສະໜາດບໍ່ສະແດງ enum ການຜິດພາດພາຍໃນ.

## ການຄວບຄຸມຄຸນສົມບັດ

| ຊື່ຄຸນສົມບັດ   | ເປີດພ້ອມກັນ     | ຄວາມສາມາດທີ່ເພີ່ມຂຶ້ນ                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| ຄ່າເລີ່ມຕົ້ນຫວ່າງ   | ບໍ່ມີ           | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`、`BareFile`、`FsBulkDirDriver` ແລະ `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm`    | ບໍ່ມີ           | `ShmDriver`、`BareShmRegion`、`BareShmHook` ແລະ ຄ່າຄົງທີ່ການຈັດລຽງ                    |
| `proc`   | ບໍ່ມີ           | `ProcSpawnDriver`、`BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`、`BareRawGuard`、`BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`、`BareSignal`、`BareSignalHook`                            |

`hio_slab` ຖືກນຳເຂົ້າພຽງແຕ່ໃນສ່ວນທີ່ຕ້ອງການຕາຕະລາງສະລັອດທີ່ສາມາດນຳມາໃຊ້ຄືນໄດ້；`shm` ແລະ `proc` ຮັບຜິດຊອບທັງໝົດໂດຍ hook ຂອງໂດເມນ, ບໍ່ດຶງ dependency ນີ້ເຂົ້າມາ。

## ໂຄງສ້າງໄຟລ໌

| ໄຟລ໌ | ນາມ |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs` | Module export ແລະ public interface. |
| `src/hook.rs` | `BarePlatHook`, `BareDoneItem` ແລະ `BareNullHook` ທີ່ portable. |
| `src/driver/`            | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`、ຄິວ descriptor ແລະ ຕາຕະລາງສະລັອດທີ່ຂະຫຍາຍຕົວຕາມຄວາມຕ້ອງການ。 |
| `src/future.rs` | Operation task ທີ່ຖ້າ completion: state, fixed-size result, read buffer ແລະ write buffer. |
| `src/error.rs` | Internal error classification ແລະ completion status decoding. |
| `src/event_queue.rs` | Event queue ທີ່ mount, directory ແລະ console ສ່ວນກັນໃຊ້. |
| `src/op.rs` | Descriptor opcodes, option bits ແລະ completion flags. |
| `src/fs.rs` | `FsDriver` implementation ແລະ `BareFile`. |
| `src/fs_bulk.rs` | `FsBulkDirDriver` implementation: bulk directory ແລະ volume info. |
| `src/net.rs` | `NetDriver` implementation, `BareSock`, `BareUnboundSock` ແລະ `BareBufPool`. |
| `src/watch.rs` | `WatchDriver` implementation, `BareDirWatch` ແລະ directory event queue. |
| `src/mount.rs` | `MountWatchDriver` implementation, `BareMountWatch` ແລະ hot-plug event queue. |
| `src/shm.rs` | `ShmDriver` implementation ແລະ `BareShmRegion`. |
| `src/proc.rs` | `ProcSpawnDriver` implementation ແລະ exit status query. |
| `src/tty.rs` | `TtyDriver` implementation, `BareRawGuard` ແລະ console event queue. |
| `src/signal.rs` | `SignalDriver` implementation, `BareSignal` ແລະ interrupt bitmap delivery. |
| `tests/bare_sim.rs` | Deterministic simulation: completion injection, inter-core interrupt, timeout ແລະ cancellation. |
| `tests/bare_ext_sim.rs` | Domain hooks simulation: volume enumeration, mount, shared page, task, console ແລະ signal. |

## ການໃຊ້ ແລະ interface

Board-level code ຕັດຕິ້ງ hooks ກ່ອນ, ຈາກນັ້ນກ້າວ driver ໃຫ້ loop thread:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// ສະແດງ board-level hooks: ຕົວກະທັດຖາມທຸກໆອ່ານ ຫຼື ດຳເນີນ hardware ທີ່ກ່ືກັບມັນ.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // ອ່ານ board-level timer
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // ກວດໄຂ wake generation ໃໝ່, ຫຼັງຈາກນັ້ນ wfi ຫຼື hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // ຕັກເລີຍ inter-core interrupt
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ປ່ຽງ block completion ທີ່ຍັງຕົກຄຶ້ນໄປ out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ປ່ຽງ network completion ທີ່ຍັງຕົກຄຶ້ນໄປ out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Loop thread ການ flush staged descriptor ກ່ອນ, ໃຊ້ມັນ program device, ການຖ້າ completion ຫຼື cross-core wake.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // ໃຊ້ item_li[..n] program block device.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` ຮັບ `Arc<dyn BarePlatHook>`, board-level code ສາມາດ hold handle ຂອງ hook ແດ່ດຽວສຳລັບ interrupt injection, ແຕ່ loop thread ຍັງຄົງ hold `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: ຕັ້ງ driver ແລະ wake handle ຕາມ `DriverCfg`, logical processor ໂດຍ default ເປັນ 0.
- `with_shared_hook`: ຕັ້ງ driver ໂດຍໃຊ້ shared hook, ເພື່ອໃຫ້ board-level ຮັບຮູ້ interrupt entry.
- `now_ns`: ອ່ານ board-level monotonic clock, ຕອບສະໜອງ `Clock` ດ້ວຍ.
- `flush_submit`: ປ່ຽງ staged descriptor ໄປ submission queue ທີ່ສາມາດເອີ້ນໄດ້; ເວລາ `submit_all` ເປັນ false ກຳຈັດ move ຕາມ 32 ຕົວ.
- `drain_blk_submit_li` / `drain_net_submit_li`: ເອີ້ນ descriptor ຕາມ device class, ກັບຄຶ້ນຈຳນວນທີ່ຖືກຂຽນ.
- `submit_wait`: ສົ່ງຄຳສັ່ງກ່ອນ, ແລ້ວຈຶ່ງລ້າງວົງແຫວນຄົບຖ້ວນທັງສອງ; ຖ້າບໍ່ມີການຄົບຖ້ວນຈະເຂົ້າສູ່ `wfi` ຕາມເວລາໝົດ, ຖ້າຖືກປຸກດ້ວຍການຂັດຈັງຫວະລະຫວ່າງຄອກໍຈະສົ່ງຄ່າສູນກັບຄືນ.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`：ຕົວນັບຂອງ slot ທີ່ກຳລັງດຳເນີນການ、completion ທີ່ລ້າສະໄໝ、orphan ທີ່ຖືກປ່ອຍໂດຍ completion ຫຼັງຈາກຍົກເລີກ、descriptor ທີ່ເກັບຊົ່ວຄາວ ແລະ descriptor ທີ່ລໍຖ້າການເອົາໄປໃຊ້。
- `local_wake`: ກັບຄຶ້ນ `BareWake` ທີ່ຊີ້ໃຫ້ loop ນີ້.
- `BareQueue` ແຍກຄິວສົ່ງງານຂອງອຸປະກອນບລັອກ ແລະ ເຄືອຂ່າຍ；`slot_leak_cnt` ລາຍງານ slot ທີ່ຍັງບໍ່ໄດ້ສົ່ງຄືນເມື່ອ driver ຖືກທຳລາຍ, ສຳລັບການທົດສອບລະດັບບອດເພື່ອກວດສອບການຮົ່ວໄຫຼ。

### Platform ແລະ Topology

- `BarePlatform<H>` ຕັ້ງ `Platform`: `probe_topo` ກັບຄຶ້ນ single-core `BareTopo`, `new_driver` ໃຊ້ `H::default()` ຕັ້ງ hook; board ທີ່ຕ້ອງ runtime parameters ໃຊ້ `BareDriver::new_on` ໂດຍກົງ.
- `BareTopo::new`（ແລະ `Default`）ສ້າງ topology ປະສິດທິພາບແບບ homogeneous ແກນດຽວ, `with_cpu_li` ຮັບຕາຕະລາງ processor ທີ່ມາພ້ອມກັບບອດ；`pin_current` ບັນທຶກແກນປັດຈຸບັນ, `pin_verify` ກວດສອບການບັນທຶກ。
- `BareWake` ປະຕິບັດ `RemoteWake`: `wake` ເພີ່ມລະຫັດການປຸກ ແລະ ກະຕຸ້ນການຂັດຈັງຫວະລະຫວ່າງຄອ; `wake_from_core` ຈະຕັ້ງແຕ່ເຄື່ອງໝາຍວ່າມີງານລໍຖ້າຢູ່ ເມື່ອຄອແຫ່ງຕົ້ນສະບັບເປັນຄອເຈົ້າຂອງ, ໂດຍບໍ່ກະຕຸ້ນການຂັດຈັງຫວະ.

### ລະບົບໄຟລ໌

ເມື່ອ enable `fs` ຕັ້ງ `FsDriver`, handle type ເປັນ `BareFile`, `Cap::direct_io` ເປັນ true.

- open, read, write, sync, adjust length, prealloc, access hint ແລະ close ທັງໝົດຜ່ານ block submission queue, buffer ແລະ path ຖືກ hold ໂດຍ task ກ່ອນ completion.
- `file_stat` ແລະ `fs_stat` ສ່ວນ `FileStat` ທີ່ device ຂຽນກັບ ຈາກ slot result buffer; result buffer ຄົງທີ່ 128 bytes.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` ແລະ `fs_sync_dir` ສ່ວນ status ເທົ່ານັ້ນ.
- `fs_read_dir` ກັບຄຶ້ນ `Unsupported`: directory record ໃຊ້ filename ທີ່ variable-length, fixed-size descriptor ABI ບໍ່ສາມາດ express ໄດ້, board ຕ້ອງມີ record format ຂອງຕົນເອງ.

### ໄລ້ແຜ່ນເຕັບ

ເມື່ອ enable `net` ຕັ້ງ `NetDriver`.

- `sock_open` ແບ່ງ socket pair id ແລະ ນຳ control descriptor ໄປ network submission queue, option bits ເບິ່ງໃນ `op` module; `sock_adopt` ປ່ຽນ unbound handle ເປັນ `BareSock` ທີ່ loop ມີ.
- `buf_pool_new` ກັບຄຶ້ນ `BareBufPool`, ຕັກໄວ້ chunk count ແລະ bytes per chunk; ຖ້າ chunk count ຫຼື bytes per chunk ເປັນ 0 ຄືນຈຳ. `ManagedBuf` ເປັນ `Vec<u8>`.
- `sock_close` ຜ່ານ network completion ring, ຫຼັງຈາກສຳເລັດ ກັບຄຶ້ນ handle.

### ການລະວັງ

ເມື່ອ enable `watch` ຕັ້ງ `WatchDriver`.

- `dir_watch_open` ຕັກໄວ້ path ແລະ filter bits, ຄືນຈຳ filter ເປັນແປະ; board ເມື່ອ loop thread ເອີ້ນ directory change ແລ້ວ ໃຊ້ `inject_dir_event`, driver latch event ແລ້ວ wake task ທີ່ກ່ືກັບ.
- ເວລາ watch handle drop ລ້າງ events ແລະ waiters ຂອງຕົນເອງ, ເຖິງບໍ່ໄດ້ `dir_watch_close` ຢ່າງ display ກໍບໍ່ມີ residue.
- `dir_watch_next` ດຶງເຫດການທັງໝົດຂອງການເຝົ້າຕິດຕາມນັ້ນອອກໃນການເອີ້ນຄັ້ງດຽວ；ການເຝົ້າຕິດຕາມດຽວກັນສາມາດຖືກລໍຖ້າພ້ອມກັນໂດຍຫຼາຍໜ້າວຽກ，ແຕ່ລະການລໍຖ້າຈະຖືກລົງທະບຽນແຍກກັນ，ການຍົກເລີກຈະເອົາອອກສະເພາະຂອງຕົນເອງ ແລະ ບໍ່ມີເຫດການຕົກຄ້າງ。
- `dir_watch_close` ເປັນ idempotent, events ຫຼັງຈາກ close ຖືກ discard, wait ຕໍ່ໄປກັບຄຶ້ນ `Closed`.
- `proc_wait_exit` ແລະ `raw_fd_wait` ໃຊ້ວົງແຫວນຄົບຖ້ວນຜ່ານເຄືອຂ່າຍ, ໂດຍແຍກລະຫັດສະຖານະການອອກ ແລະ ເຄື່ອງໝາຍຄວາມພ້ອມຕາມລຳດັບ; ດັດຊະນີທີ່ຕິດຕາມໄດສະຄຣິບເຕີດັ້ງເດີມແມ່ນ `BareRawHandle`. ເມື່ອໂປຣເຊສລູກອອກ, ແຜງຈະສົ່ງການຄົບຖ້ວນ `PROC_WAIT` ເຂົ້າໄປໃນວົງແຫວນເຄືອຂ່າຍ, ໂດຍບໍ່ມີການສອດແນມຊອກຫາແບບສົມພາກ.

### Domain hooks

hook ຂອງໂດເມນທັງໝົດຖືກເກັບໄວ້ໃນ driver ໃນຮູບແບບ `&'static dyn`, ແລະ ຕິດຕັ້ງດ້ວຍ `set_*_hook`。hook ທີ່ຍັງບໍ່ໄດ້ຕິດຕັ້ງເຮັດໃຫ້ການເອີ້ນທີ່ກ່ຽວຂ້ອງສົ່ງຄືນ `Unsupported`, `IoDriver::cap()` ຈະລຶບ bit ທີ່ກ່ຽວຂ້ອງ；ຄ່າຄົງທີ່ `CAP` ຍັງສະທ້ອນຄຸນສົມບັດຕອນ compile-time。`BareNullHook` ແມ່ນ implementation ຫວ່າງເປົ່າທັງໝົດຂອງ platform hook, ສຳລັບການທົດສອບ ແລະ ການເລີ່ມຕົ້ນລະດັບບອດທີ່ຍັງບໍ່ໄດ້ເຊື່ອມຕໍ່ຮາດແວ。

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` ແລະ `volume_info` ສະໜັບສະໜູນ `FsBulkDirDriver`; `mount_list` ໃຫ້ initial snapshot ສຳລັບ mount watching. Directory records ຜ່ານ board-level read-only volume layer ເປັນ direct, ບໍ່ຜ່ານ block descriptor.
- `MountWatchDriver`（`watch`）: ເມື່ອ `mount_watch_open` ເປີດໃຊ້ງານເທື່ອທຳອິດ ຈະໃຊ້ hook ເພື່ອສ້າງ snapshot ໃນຕອນເລີ່ມຕົ້ນ; ເມື່ອແຜງເຊື່ອມຕໍ່ແບບ hot-plug ຈະໃຊ້ `inject_mount_event` ເພື່ອລາຍງານ, ໄດຣເວີຈະອັບເດດ snapshot ແລະ ເຮັດໃຫ້ task ທີ່ຖ້າຢູ່ທັງໝົດເຕືອນຂຶ້ນ, ການຕິດຕາມດຽວກັນສາມາດຮອງຮັບການຖ້າພ້ອມກັນໄດ້ຫຼາຍຄັ້ງ. ເມື່ອການຕິດຕາມດຽວມີ task ຄ້າງເກີນ 8 ອັນ ຈະຖືກຫຍໍ້ເປັນ `Overflow` ດຽວ, ຝ່າຍທີ່ເອີ້ນໃຊ້ຄວນອ່ານ `mount_list` ໃໝ່. handle ຈະພາກັນລະບຸເຈົ້າຂອງ, ຖ້າສົ່ງໃຫ້ໄດຣເວີອື່ນຈະສົ່ງຄືນ `InvalidInput`.
- `BareShmHook`（`shm`）：`shm_alloc` ສົ່ງຄືນທີ່ຢູ່ຖານ direct mapping ແລະ handle ທາງກາຍະພາບຈາກ pool ໜ້າທາງກາຍະພາບທີ່ສະຫງວນໄວ້；driver ກວດສອບການຈັດລຽງ ແລະ ຄວາມຍາວ, ເມື່ອ `BareShmRegion` ຖືກທຳລາຍຈະສົ່ງຄືນໂຄຕາຜ່ານ `shm_free`。ການຈັດລຽງເລີ່ມຕົ້ນ 4 KiB（`BARE_SHM_ALIGN`）, `shm_create_aligned` ຮອງຮັບຮອດ 16 KiB（`BARE_SHM_ALIGN_MAX`）；`shm_from_raw` ຮັບເອົາພື້ນທີ່ທີ່ໂອນແລ້ວຜ່ານ `shm_adopt`, ຄ່າເລີ່ມຕົ້ນສົ່ງຄືນ `Unsupported`。
- `BareProcHook` (`proc`): `spawn` ສົ່ງຄືນ pid ແລະ ດັດຊະນີທໍ່ສາຍໄຟຂອງສະໄຕຣມແມ່ນບັນທັດ, `signal` ສົ່ງ `ProcSignal` ເຂົ້າໄປ; ເມື່ອໂປຣເຊສລູກອອກ, ແຜງຈະສົ່ງການຄົບຖ້ວນ `PROC_WAIT` ເຂົ້າໄປໃນວົງແຫວນເຄືອຂ່າຍ, ແລະ `proc_wait_exit` ຈະແຍກລະຫັດ `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` ສົ່ງຄືນ `TtyInfo`, `set_raw` ສົ່ງຄືນສະຖານະດິບກ່ອນການປ່ຽນ; ເມື່ອ `BareRawGuard` ຖືກທຳລາຍ ຈະຟື້ນຟູສະຖານະນັ້ນຢ່າງຊັດເຈນ, ສາມາດຊ້ອນກັນໄດ້ຢ່າງປອດໄພ. ບອດໃຊ້ `inject_tty_event` ເພື່ອລາຍງານການກົດປຸ່ມ, ປຸ່ມຢຸດ ຫຼື ການປ່ຽນແປງຂະໜາດວິນໂດ, `tty_next_event` ປຸກເອີ້ນໜ້າວຽກທີ່ລໍຖ້າທັງໝົດ, ຄອນໂຊນດຽວກັນຮອງຮັບການລໍຖ້າຫຼາຍອັນພ້ອມກັນ; ຂີດຈຳກັດສູງສຸດຕໍ່ເຫດການໜຶ່ງຄັ້ງແມ່ນ `BARE_TTY_EVENT_MAX`, ປະເພດເຫດການແມ່ນ `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): ໂປຣແກຣມຈັດການການຂັດຈັງຫວະພຽງແຕ່ຕັ້ງບິດໄມ້ແບບອະຕອມມິກ, `take_pending` ຈະລ້າງຂໍ້ມູນໃນຄອທີ່ເຮັດວຽກເປັນວົງຈອນ; ໄດຣເວີຈະກັກສັນຍານແຕ່ລະປະເພດໄວ້ໃນດັດຊະນີທີ່ຂໍຮັບມັນ ແລະ ປຸກໂຕວາງ, ສັນຍານທີ່ເຊື່ອມຕໍ່ກັນຈະຖືກລວມເຂົ້າກັນ. `inject_signal` ສຳລັບໃຫ້ໂຕວາງວົງຈອນສົ່ງໂດຍກົງ. ດັດຊະນີການຕິດຕາມກໍຈະກວດສອບເຈົ້າຂອງຄືກັນ, ສ່ວນດັດຊະນີຈາກພາຍນອກຈະສົ່ງຄ່າ `InvalidInput` ກັບຄືນ.

## Descriptor ABI

`BareSubmitItem` ເປັນ `#[repr(C)]` 12-field descriptor (ມີ `_pad` ເປັນ explicit padding field), `slot_key` ເປັນ 0 ຄວາມໝາຍ control ເທົ່ານັ້ນ, ບໍ່ reclaim completion. `op` module ໃຫ້ stable opcodes:

- File operations 1 ຫາ 16, network operations 32 ແລະ 33, watch operations 48 ແລະ 49.
- `flag` ສຶງ open options, sync level, access hint ຫຼື readiness direction; `handle` ເປັນ file, socket, watch ຫຼື process handle; `off` ແລະ `arg0`, `arg1` ສຶງ offset ແລະ additional scalars; `addr` ແລະ `len` ທຳເນີ່ input, `out_addr` ແລະ `out_len` ທຳເນີ່ fixed-size output.

`BareDoneItem` ເປັນ `#[repr(C)]` 16-byte record: `slot_key` ກັບຄຶ້ນ slot, `res` ເປັນ byte count, handle ຫຼື negative status, `flag` ເປັນ readiness ຫຼື exit flag. Negative status ກັບຄຶ້ນເປັນ `IoError`, original code ຍັງຢູ່.
