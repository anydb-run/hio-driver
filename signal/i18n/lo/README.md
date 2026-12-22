# hio_signal

ສາຣ໌ hio ສຳຫຼວດສັນຍານຂອງລະບົບເຮັດວຽກທີ່ເຮັດວຽກໃນຫຼາຍແພັດຟອມ, ເຊື້ອໃໝ່ແບບຮ້ອນ ແລະ ຕັດການເຮັດວຽກຢ່າງສະບາຍ.

ຢູ່ຊັ້ນລຳດັບຕ່ຳ, ລະບົບປະຕິບັດການແຕກຕ່າງກັນແຕ່ລະຜູ້ໃຊ້ `hio_trait::SignalDriver` ເພື່ອໃຫ້ສັນຍານທີ່ເປັນໜຶ່ງເອກະພາບຕໍ່ຕ່າງປາຍ. ທີ່ທາງເທິນີ້, `hio_signal` ສູບເຍັດຄວາມແຕກຕ່າງລະຫວ່າງແພັດຟອມ, ໃຫ້ແຖບສັນຍານຫຼາຍຊະນັດທີ່ມີຊີວິດຕະຫຼອດ, ຢູ້ລໍຖ້າແບບບໍ່ຊຳແໜ່ຄັ້ງດຽວ, ຮູບແບບຄວບຄຸມການເຮັດວຽກໜຶ່ງເອກະພາບ `Control`, ແກນໝາຍເຊື້ອໃໝ່ ແລະ ຕັດການເຮັດວຽກລະຫວ່າງຊ່ອງໂດຍບໍ່ມີ lock, ແລະ ການສຳຫຼວດຕອບສະໜອງແບບຊຳແໜ່ທີ່ກຽມພ້ອມ.

ການໂຫຼດໃໝ່ ແລະ ການຢຸດແບບປະເພດ ເປັນຄະແນນສັນຍານຂ້າມກັນທັງສອງໃນລະດັບເງື່ອນໄຂ: Unix ໃຊ້ `SIGHUP` ເພື່ອໂຫຼດໃໝ່, Windows ໃຊ້ເຫດການປິດກອນຄວບຄຸມ ເພື່ອຢຸດ. ດັ່ງນັ້ນ ການເຮັດວຽກຖືກຕ້ອງ ຈະບໍ່ເຂົ້າໃຈຜິດການປິດເປື່ອນເປັນການໂຫຼດໃໝ່, ແລະ ບໍ່ເຂົ້າໃຈຜິດການປິດເອກະສານເປັນການຢຸດ.

ການຕະກັດ `watch_with`, `ShutdownFlag::watch` ຫຼື `ReloadFlag::watch` ຈະຮຽກຮ້ອງການຈັດຕັ້ງການຮັບສັນຍານກາງໃນລະດັບແອບເກີດສຳຮອດ ເຖິງແທ້ກ່ອນກັບຄືນ. ຖ້າສັນຍານມາຮອດທັນທີຫຼັງຈາກກັບຄືນ, ມັນຈະຖືກຈັດຊັດຕອບໃນລຳດັບການຈັດ, ບໍ່ມີການຊົ່ມເຫຼວໃນໄລຍະທີ່ການເຮັດວຽກທີ່ບໍ່ເປັນປະຈຸບັນຍັງບໍ່ເລີ່ມ.

## ການວັດແທກປະສິດທິພາບ

${ ./bench.md }

## ລັກສະນະຫຼັກ

- ບໍ່ມີການພິມຕາມເງື່ອນໄຂແພັດຟອມ: ຕຸກທຸ່ງການພິມໄວ້ມືດຕໍ່ `SignalDriver` ແລະ `SignalSet`, ມີແຕ່ລັກສະນະ `chan` (ປິດເປັນຕົ້ນຕໍ) ທີ່ຄວບຄຸມການເຊື່ອມຕໍ່ແຖບ `hio_chan`.
- ຕໍາເລກຕໍ່ເນື່ອງບໍ່ມີການຊົ່ມເຫຼວສັນຍານ: `Signal` ຄົງຕັ້ງການຮັບຮອງສັນຍານທີ່ໃສ່ຊື່ ໃນໄລຍະຊີວິດ, ເຫດການທີ່ມາຮອດລະຫວ່າງ `recv` ທັງສອງ ຈະກັບຄືນທັນທີໃນການຕໍາເລກຄັ້ງຕໍ່ໄປ.
- ແຖບການຄວບຄຸມແບບດຽວກັນ: `Control` ໃຊ້ `recv` ເທື່ອດຽວ ຕໍາເລກການໂຫຼດໃໝ່ ແລະ ການຢຸດ ພ້ອມກັນ, ແກ່ຕົກຕາມປະເພດສັນຍານເປັນ `ControlEvent`; ຖ້າສັນຍານດຽວກັນຢູ່ໃນຄະແນນທັງສອງ, ຈະເຮັດວຽກເປັນການໂຫຼດໃໝ່.
- ກວດຈັງຫວະແບບບໍ່ເປັນປະຈຸບັນທີ່ຜ່ານຫຼາຍຫວຽດ: `ShutdownFlag` ໃຊ້ສະຖານະອະຕອມິກໜຶ່ງຊ້ອນ ສະແດງວ່າຢຸດຫຼືບໍ່ ແລະ `SignalKind` ທີ່ກຳນົດ, `ReloadFlag` ໃຊ້ຄັ້ງທີ່ຂະຫຼາຍຂຶ້ນເພື່ອໃຫ້ຫຼາຍຫວຽດແຕ່ລະແຫ່ງມີສະເໜ່ບເພື່ອກວດຈັງຫວະການໂຫຼດໃໝ່.
- ກຽມພ້ອມແບບຊຳແໜ່ປ້ອງກັນເງື່ອນໄຂແຂ່ງຂັນ: ຕັບສຳຫຼວດຫຼັງໜ້າກ່ອນການສ້າງວຽກເຮັດ; ຖ້າຊ່ອງປັດຈຸບັນບໍ່ໄດ້ດຳເນີນເຄື່ອງດັນ `hio_exec`, ຈະປ່ອຍຊຸມຊົງທັນທີ ແລະ ຄື້ນຄືນ `SignalError::NoRuntime`.

## ຕັ້ງໂຕໄຟລ໌

| ໄຟລ໌                | ພາຍໃນ                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | ສະແດງຜົນສະເໜີລະດັບນອກ ແລະ ຕົວເລກສາທິດລະກິດ.                                                            |
| `src/error.rs`      | ຕົກຕົ້ນຂອງ `SignalError` ແລະ ການປ່ຽນເປັນ `io::Error`.                                         |
| `src/signal.rs`     | ສະຕຣີມສັນຍານຄົງຕັ້ງ `Signal`, ຕໍາເລກເທື່ອດຽວທີ່ບໍ່ເປັນປະຈຸບັນ ແລະ ແຖບການຄວບຄຸມແບບດຽວກັນ `Control`.                         |
| `src/flag.rs`       | ສັນຍານຢຸດ `ShutdownFlag`, ຄັ້ງຂອງການໂຫຼດໃໝ່ `ReloadFlag`, ການຄວາມສະຫຼາດ `SignalWatch` ແລະ ກວດຈັງຫວະຕອບສະໜອງ. |
| `src/chan.rs`       | ການເຊື່ອມຕໍ່ແຖບພາຍໃຕ້ລັກສະນະ `chan`, ຫັກສັນຍານເຂົ້າເປັນແຖບ `hio_chan`.                              |
| `examples/watch.rs` | ສະແດງການເຮັດວຽກແຖບການຄວບຄຸມແບບດຽວກັນ, ກວດຈັງຫວະຄັ້ງໂຫຼດໃໝ່ ແລະ ສັນຍານຢຸດ ຕໍ່ຢູ່ໃນລະບົບຢ່າງປະຈຸບັນ.                          |

## ການໃຊ້ ແລະ ເງື່ອນໄຂ

```rust
//! ສະແດງການເຮັດວຽກແຖບການຄວບຄຸມການເຮັດວຽກແບບດຽວກັນ: ໃຊ້ການຈັດ [`Control`] ໜຶ່ງ ເພື່ອແຈກຈ່າຍເຫດການໂຫຼດໃໝ່ ແລະ ຂໍ້ມູນຢຸດ,
//! ໃຊ້ [`ReloadFlag`] ເພື່ອກວດຈັງຫວະຄັ້ງໂຫຼດໃໝ່ ທີ່ຜ່ານຫຼາຍຫວຽດ, ໃຊ້ [`ShutdownFlag`] ເພື່ອຈັດການຢຸດສັນຍານ.

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// ໄລຍະຕໍາເລກສູງສຸດຂອງຫວຽດກວດຈັງຫວະ ສຳລັບການຕໍາເລກສັນຍານໂຫຼດໃໝ່.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // ສັນຍານທັງສອງເປັນສະຖານະອະຕອມິກທີ່ແບ່ງປັນ, ແຫ່ງທີ່ເຮັດວຽກ ສາມາດໃຊ້ສະເໜ່ບແຍກກ່ຽວ ລາຍການຄັ້ງໂຫຼດໃໝ່, ເກື່ອໄຮ ລັງຄຸ້ມການຈັດ
  // ກວດຈັງຫວະ; ກ່ອນເລີ່ມຫວຽດ ກ່ອນຂຶ້ນໃບຄັ້ງ, ເພື່ອປ້ອງກັນຫວຽດທີ່ເລີ່ມຂ້າງຫຼັງ ຈະຜິດພາດຄັ້ງໂຫຼດໃໝ່ຄັ້ງທຳອິດ.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // ການຈັດຄວບຄຸມໜຶ່ງ ພ້ອມກັນ ບໍລິຫານສັນຍານສອງປະເພດ: ຮັບໂຫຼດໃໝ່ ດຳເນີນຕໍ່, ຮັບຢຸດ ຈາກໄປ.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // ການຈັດຕັ້ງສັນຍານ ເຮັດໃນໄລຍະດຽວກັນກ່ອນການ await ທຳອິດ, ສັນຍານທີ່ມາຮອດທັນທີຫຼັງກັບຄືນ ຈະຖືກຈັດຊັດຕອບ ໂດຍບໍ່ຊົ່ມເຫຼວ.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // ສ້າງສັນຍານເຂົ້າລຳດັບ ແລະ ສູບການເຮັດວຽກລະຫວ່າງການສ້າງ, ເພື່ອໃຫ້ແຕ່ລະການສ້າງ ຖືກກວດເຫັນແຍກກ່ຽວ.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

ການສະແດງ ເຮັດວຽກໃນລະບົບຢ່າງປະຈຸບັນ, ຜົນສະເໜີແບບ `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` ເປັນຄັ້ງທີ່ຫວຽດກວດຈັງຫວະ ກວດເຫັນ, ຕໍາເລກດົນກວ່າ ຈະເຫັນໂຫຼດໃໝ່ຄັ້ງສອງ, ດັ່ງນັ້ນ ອາດເປັນ `Some(1)` ຫຼື `Some(2)`.

## ເງື່ອນໄຂ

### ສະຕຣີມສັນຍານຄົງຕັ້ງ

`Signal<D>` ໃຫ້ `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ແລະ `close`.

- `open` ກວດສອບແບບແນ່ນອນວ່າຄະແນນບໍ່ເປັນສູນ ແລະ ສັນຍານທັງໝົດຖືກຮອງຮັບໂດຍລະບົບປັດຈຸບັນ, ຫຼືບໍ່ ກັບຄືນ `SignalError::EmptySet` ຫຼື `SignalError::Unsupported`.
- `open_supported` ໃຊ້ການຕັດຄະແນນຂໍ້ມູນ ແລະ ສະໜາມກາງ, ຖ້າມາລົງເປັນສູນ ກັບຄືນ `SignalError::Unsupported`; `shutdown` ແທນ `SignalSet::TERM`, `shutdown_all` ແທນ `SignalSet::SHUTDOWN`, `reload` ແທນ `SignalSet::RELOAD`.

### ຕໍາເລກເທື່ອດຽວ ທີ່ບໍ່ເປັນປະຈຸບັນ

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ແລະ `reload` ຮຽກຮ້ອງການຈັດ ໃນການ await ເທື່ອດຽວ ແລະ ປ່ອຍໃນການກັບຄືນ ຫຼື ປິດ. `wait_any` ກວດສອບແບບແນ່ນອນ, ໜ່ວຍສະດວກອື່ນ ອັດຕະໂນມັດຕັດໄປເປັນລະບົບພື້ນທີ່ປັດຈຸບັນ.

### ແຖບການຄວບຄຸມການເຮັດວຽກແບບດຽວກັນ

`Control<D>` ຫມົດຄະແນນໂຫຼດໃໝ່ ແລະ ຄະແນນຢຸດ ເຂົ້າການຈັດດຽວກັນ.

- `open` ໃຊ້ການຫມົດຄ້າງ: `SignalSet::SHUTDOWN` ສຳລັບຢຸດ, `SignalSet::RELOAD` ສຳລັບໂຫຼດໃໝ່.
- `with_set` ຮັບຄະແນນສອງຄະແນນ; ຖ້າມາລົງເປັນສູນ ກັບຄືນ `SignalError::EmptySet`, ຖ້າລະບົບບໍ່ຮອງຮັບ ກັບຄືນ `SignalError::Unsupported`.
- `set` ກັບຄືນຄະແນນສັນຍານທີ່ຖືກຮຽກຮ້ອງ.
- `recv` ຕໍາເລກເຫດການຕໍ່ໄປ, ກັບຄືນ `ControlEvent::Reload` ຫຼື `ControlEvent::Shutdown(SignalKind)`. ຖ້າຄະແນນມີການຫມົດກັນ, ສັນຍານນັ້ນຈະຖືກເຮັດວຽກເປັນ `Reload`, ດັ່ງນັ້ນ ຄະແນນແຕກຕ່າງຄວນຮັກສາບໍ່ຫມົດກັນ, ຖ້າບໍ່ ສັນຍານຢຸດ ຈະຖືກປ່ຽນເປັນໂຫຼດໃໝ່.
- `recv` ຕັບ `&mut self`, ຊຸມຊົງດຽວບໍ່ສາມາດສົ່ງ request ດ້ວຍກັນໄດ້ສອງເທົາ, ສັນຍາທີ່ driver ບັນທັດຕົວເຕືອນດຽວໜຶ່ງຖືກບັນຮັບໂດຍລະບົບເຖິງ.
- `close` ປ່ອຍການຈັດກວດຈັງຫວະ.

### ສັນຍານຢຸດ ແລະ ໂຫຼດໃໝ່ ທີ່ຜ່ານຫຼາຍຫວຽດ

`ShutdownFlag` ໃຫ້ `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, ແລະ ການຢູ້ລໍຖ້າທີ່ຈັບຄູ່ເຄື່ອງດັນປັດຈຸບັນ `watch`, `watch_shutdown`, `watch_shutdown_all`.

`ReloadFlag` ເປັນມີເຕີຄັ້ງທີ່ຂະຫຼາຍຂຶ້ນ, ໃຫ້ `new`, `epoch`, `trigger`, `changed`, `watch` ແລະ `watch_set`. `changed(&mut seen)` ໃນຂະນະຄັ້ງຂະຫຼາຍ ຈະປັບສະເໜ່ບ ແລະ ກັບຄືນ `true`; ຫຼາຍຫວຽດ ແຕ່ລະແຫ່ງ ມີສະເໜ່ບແຍກກ່ຽວ ສາມາດກວດເຫັນຄັ້ງໂຫຼດໃໝ່ດຽວກັນໄດ້, ການໂຫຼດໃໝ່ຫຼາຍຄັ້ງລະຫວ່າງການກວດສອງຄັ້ງ ຈະຫມົດເປັນການກວດຄັ້ງດຽວ, ແຕ່ຄ່າຄັ້ງ ບໍ່ຖືກຈ້າງ.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ແລະ `watch_control_with` ຄື້ນຄືນ `SignalWatch`. `watch_control_with` ຕອບສະໜອງຕາມ `ControlEvent`, ຖືກເທົ່າກັບການຕັບ `Control` ແບບຊຳແໜ່ແລ້ວຫັກຂໍ້ຫາກທຸ່ງລະເບີດ. `SignalWatch` ຕອກສະເໜີ ສະຫຼັກວຽກ ແລະ ຢູ້ລໍຖ້າຍັງມີປະສິດທິພາບ, ກໍ່ສາມາດໃຊ້ `cancel`, `abort` ຫຼື `is_finished` ເພື່ອຢຶດລະບຽບ ແລະ ວາດພາວະ.

### ການເຊື່ອມຕໍ່ແຖບ

ເມື່ອເປີດລັກສະນະ `chan`, ສັນຍານສາມາດຖືກຫັກເປັນແຖບບໍ່ຊຳແໜ່ຂອງ `hio_chan`.

- `watch_to_chan` ຕັບຊຸດສັນຍານ ແລະ ຫັກ `SignalKind` ທຸ່ງຊະນັດເຂົ້າ `MAsyncTx` ທີ່ຜູ້ໃຊ້ໃຫ້.
- `watch_chan` ຄື້ນຄືນ `SignalKindChan`, ຄື `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` ຄື້ນຄືນ `ControlChan`, ຄື `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close`, `watch_shutdown_all_close` ຄື້ນຄືນທັງຊຸມຊົງສຳຫຼວດ ແລະ ຊຸມຊົງປິດແຖບ, ໃຊ້ສຳຫຼວດຂ້າງຫຼັງເມື່ອຕັດການເຮັດວຽກ; ການຫັກຄັ້ງທຳອິດ, ອາກິດຫຼັງໜ້າ ຫຼື ປົດລ້າງ/ຖູກຢຶດ ສຳຫຼວດ ຈະຫາກຜ່ານການປິດ.

ເມື່ອຜູ້ຮັບທຸ່ງຊະນັດປ່ອຍ ຫຼື ໃຊ້ `SignalWatch::cancel`/`abort`, ວຽກເຮັດຫັກຜ່ານຈະສິ້ນສຸດໃນການຫັກຜ່ານຄັ້ງຕໍ່ໄປ.

### ເຄື່ອງມື

`SignalError` ສະແດງແຕກຕ່າງ 4 ແບບ: `Io` ຫັກຜ່ານອາກິດລະບົບລຳດັບຕ່ຳແບບຖ່າຍໄປໄດ້, `EmptySet` ໝາຍຄວາມຮຽກຊຸດສັນຍານຫວ່າງ, `Unsupported` ໝາຍຄວາມຮຽກຫຼັງໜ້າບໍ່ຮັບຮູ້ສັນຍານທີ່ຮ້ອງຂໍ, `NoRuntime` ໝາຍຄວາມຮຽກຊ່ອງປັດຈຸບັນບໍ່ພ້ອມໃນບໍລິບົດເຄື່ອງດັນ `hio_exec`, ແລະ ບັນຮັບ `From<SignalError> for io::Error`.

## ລາຍລະອຽດການວັດແທກປະສິດທິພາບ

${ ./bench/detail.md }
