# hio_mac

Backend macOS của runtime hio, triển khai trực tiếp dựa trên giao diện `kevent64` của `kqueue`, cung cấp cho vòng lặp thực thi đơn nhân: quản lý topology và chất lượng dịch vụ, đánh thức liên luồng, cache sẵn sàng socket, TCP, UDP, socket Unix domain và pool tệp khởi động theo yêu cầu.

macOS không có `eventfd`, cũng không thể gửi yêu cầu bất đồng bộ lên socket. `hio_mac` dùng một descriptor `kqueue` để mang vòng lặp; gửi, thu hoạch và đánh thức đều hội tụ về cùng một đường dẫn; tệp thường không thể do `kqueue` vận hành, giao cho thread của pool tệp khởi động theo yêu cầu.

## Đặc điểm cốt lõi

- Vòng lặp sự kiện đơn mô tả: gửi, thu hoạch và đánh thức dùng chung một `kqueue`; thay đổi được chia lô 128 để giao cho kernel và đọc phản hồi `EV_ERROR`, giới hạn lô sự kiện cũng là 128.
- Sẵn sàng theo mép: lần đầu thu nhận, tạm lưu `EVFILT_READ` và `EVFILT_WRITE` (`EV_CLEAR`), theo vòng `submit_wait` kế tiếp gửi đăng ký hàng loạt, trạng thái ổn định gửi/nhận không còn đăng ký thay đổi; handle bao bọc chia sẻ `hio_reactor::Sock` của engine, kết trực tiếp cache đơn nhân `Rc<SockReady>`, đường nóng không khóa. Gửi thành công thì ghi trực tiếp `set_registered(true)` theo tiền tố đã tiêu thụ, không còn giải mã `udata` hay tra bảng, chi phí đánh dấu bộ lọc ghép cặp không phụ thuộc độ dài thay đổi; tiền tố đã tiêu thụ do con trỏ `change_head` tiến, không còn di chuyển đuôi. Tiền tố bị cắt giữa ghép cặp thì cặp đó giữ ở trạng thái treo và chỉ trừ số đã tiêu thụ; giải phóng socket chỉ đánh tombstone thay đổi của nó và xóa mục treo tương ứng, đuôi nén một lần khi vòng gửi kế tiếp, không còn sắp xếp lại các chỉ mục còn lại cho từng socket.
- Giải phóng trễ theo vùng: khi vòng lặp đang giữ descriptor mượn bị đóng, mục giải phóng được nhóm theo vòng lặp sở hữu và xếp hàng; mỗi vòng chỉ lấy nhóm của chính vòng lặp, mục giải phóng treo của vòng khác không tham gia quét, nhóm của vòng lặp đã biến mất do thread hiện tại giải phóng thống nhất trước khi kernel hoàn tất.
- Trang cơ sở và tự thích ứng căn chỉnh: bộ đệm khối lượng của `getattrlistbulk` được làm tròn lên theo `hio_buf::page_byte()`; khoảng `F_PREALLOCATE` được làm tròn ra ngoài theo `hio_buf::io_align()` (trang cơ sở không nhỏ hơn 4 KiB), không còn coi 4 KiB là kích thước trang của Apple Silicon.
- Đánh thức xuyên luồng: `MacWake` giữ cờ tỉnh thức chia sẻ và `EVFILT_USER` đã đăng ký; khi vòng lặp đích đang chạy chỉ đặt cờ, chỉ khi đích đang ngủ hoặc sắp ngủ mới dùng `NOTE_TRIGGER` để vào kernel.
- Đặt chất lượng dịch vụ: `MacTopo` phân tích nhân hiệu năng và nhân hiệu quả từ `hw.perflevel*`, khi đặt thì thiết lập lớp chất lượng dịch vụ `pthread` và gắn thêm gợi ý gắn kết cache Mach; vòng lặp sự kiện lấy `QOS_CLASS_USER_INTERACTIVE`, thread worker chặn có thể lấy `QOS_CLASS_UTILITY` qua `background_worker_init`, khi kernel từ chối thì chỉ giữ lớp kế thừa; lớp worker của pool đĩa do `hio_fsblock` tự dò.
- Pool đĩa tùy chọn: `hio_fsblock::FsPool` khởi động khi thao tác tệp đầu tiên, thread worker ở `QOS_CLASS_USER_INITIATED` trên nhân hiệu năng, tránh chi phí trễ đánh thức liên cluster do burst đồng bộ; core và thread worker liên lạc qua hai vòng SPSC canh 128 byte, ô vòng giới hạn trong một dòng cache (`FsOp` ≤ 48 byte, `SubJob` và `DoneJob` ≤ 64 byte), hộp `OpenPath` và `IovSet` nhàn rỗi trả về pool tái sử dụng.
- Phá hủy đồng bộ: `Drop` của `MacFile` và `MacSock` trực tiếp thông qua `file_drop` / `sock_drop` mặc định để giải phóng descriptor và đăng ký sẵn sàng trên thread gọi, không phân bổ tác vụ, cũng không phụ thuộc vòng lặp đang chạy.
- Phân lát đặc tính trực giao: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` đều có cổng riêng, tùy nhu cầu đưa vào các nguyên ngữ tương ứng.

## Cổng tính năng

- Đặc tính rỗng mặc định: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (kèm theo bật `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, bảng sẵn sàng dùng chung của `hio_reactor`
- `tcp` (kèm theo bật `net`, `hio_posix/tcp`, `hio_reactor/tcp`): triển khai `TcpDriver`, thiết lập kết nối bằng `connectx`, gửi nhận theo vector, nhận gói tin được quản lý dựa trên gợi ý từ `kevent64_s::data`
- `idle` (kèm theo bật `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, trình thăm dò `kqueue` dùng một lần riêng cho việc giám sát khối lượng khi rảnh
- `udp` (kèm theo bật `net`, `hio_posix/udp`, `hio_reactor/udp`): triển khai `UdpDriver`, gửi nhận khối lượng lớn, gửi nhận ECN, xác minh đích của socket kết nối
- `uds` (kèm theo bật `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (truyền nhiều handle nguyên tử qua `SCM_RIGHTS`)
- `fs` (kèm theo bật `hio_fsblock`, `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` của `hio_fsblock`, toàn bộ tệp bất đồng bộ và `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (kèm theo bật `hio_posix/fs`, `hio_fsblock` và `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/đường ống) và `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); việc quét thư mục và bảng gắn kết đều thực hiện trên vùng đệm đĩa
- `shm` (kèm theo bật `hio_posix/shm`): `ShmDriver` và `MacShm` (`shm_open` + `mmap`)
- `proc` (kèm theo bật `hio_posix/proc`): `ProcSpawnDriver` (kế thừa danh sách trắng `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (kèm theo bật `hio_posix/tty`): `TtyDriver` và `MacRawGuard`
- `signal` (kèm theo bật `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` và `MacSignal` (`EVFILT_SIGNAL`)

Khi bật đồng thời `fs` và `tcp`, `MacDriver` triển khai thêm `SendFileHost` và `SendFileDriver`, dùng `sendfile` của Darwin để gửi khoảng tệp vào socket.

## Bố cục file

- `src/lib.rs`: tổ chức module, cổng tính năng và xuất công khai từ gốc crate.
- `src/tune.rs`: suy luận thuần không phụ thuộc nền tảng: ánh xạ lớp chất lượng dịch vụ, làm tròn thời gian chờ theo tick, làm tròn khoảng `io_align` và lùi dò, có thể test đơn trên host không phải Darwin.
- `src/topo.rs`: phân tích topology và đặt chất lượng dịch vụ của `MacTopo`, dò trang cơ và tiết kiệm pin, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: cờ tỉnh thức chia sẻ và triển khai đánh thức `EVFILT_USER` `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` và vòng lặp sự kiện `kevent64`, trạng thái sẵn sàng dùng chung `ReactorInner`; danh sách tạm giữ dùng con trỏ `change_head` và đánh dấu mộ để loại bỏ việc di chuyển từng socket, `compact_dead_change` nén một lần khi gửi tiếp theo, việc giải phóng và thay đổi quyền quan tâm được đưa vào `hio_slab::DeferQueue`, hỗ trợ làm trống đăng ký bằng cách tái sử dụng `hio_posix::aux`.
- `src/watch.rs`: triển khai `WatchDriver` để giám sát thư mục, quá trình thoát và các descriptor trần; bảng khe dùng lại `hio_slab::GenSlab`, token giám sát giữ lại bit cao của đánh dấu watch, handle đóng được đưa vào hàng đợi trì hoãn `DeferQueue`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, thực hiện `ReactorHost`, cùng chuyển tiếp từ `NetDriver` / `NetStdDriver` đến engine chia sẻ.
- `src/tcp.rs`: chuyển tiếp của `TcpDriver`, thiết lập kết nối bằng `connectx`, triển khai `SendFileHost` (một lần `sendfile`, giới hạn là `u64::MAX`) và gửi phân tán bằng `writev` của `StreamVecHost`.
- `src/udp.rs`: chuyển tiếp `UdpDriver` và xử lý hàng loạt `recvmsg_x`/`sendmsg_x` của `UdpBatchHost` cùng lùi từng gói.
- `src/uds.rs`: chuyển tiếp `UdsDriver`; địa chỉ Unix domain, bind và thu hồi đường dẫn cũ do engine chia sẻ và `hio_posix::uds` cung cấp.
- `src/fs.rs`: handle `MacFile` không trong suốt, bind `FsBlockHost`, chuyển tiếp `FsDriver` và `SendFileDriver`; `file_alloc` làm tròn khoảng theo `io_align` trước khi giao cho pool đĩa, pool đĩa và thao tác tệp chung đến từ `hio_fsblock`, phụ trợ tệp POSIX đến từ `hio_posix`.
- `src/fs_bulk.rs`: quét hàng loạt `getattrlistbulk` và đọc thông tin volume của `FsBulkDirDriver`; buffer hàng loạt làm tròn lên theo trang cơ.
- `src/fs_ext.rs`: đọc ghi phân tán, khóa phạm vi, liên kết và dấu thời gian của `FsExtDriver`.
- `src/net_ext.rs`: tinh chỉnh socket, thăm dò không tiêu thụ và datagram phân tán của `NetExtDriver`.
- `src/uds_pass.rs`: truyền nhiều handle qua `SCM_RIGHTS` và `MAX_PASS_FD`.
- `src/mount.rs`: chụp ảnh bảng gắn kết bằng `EVFILT_FS` + `getfsstat` và hợp nhất chênh lệch (tái sử dụng `hio_trait::diff_mount_li`, thay đổi dung lượng còn lại và tổng dung lượng đều không được tính là gắn kết lại); khe handle tái sử dụng `hio_slab::GenSlab`, kích thước khối, tổng dung lượng và dung lượng khả dụng được lấy trực tiếp từ `statfs`; bộ lọc được đăng ký trước ảnh chụp đầu tiên, ảnh chụp và `pathconf` đều thực hiện trên vùng đệm đĩa.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` và `tcp.rs` bao phủ phân tích mục tiêu cho commit tạm, bảng sẵn sàng, phát hiện nền tảng, xác nhận tín hiệu và giải phóng trì hoãn, đóng handle; các bài kiểm tra tích hợp như `tests/net_ready.rs` nằm ở thư mục gốc `tests/`.
- `examples/wake_cancel.rs`: minh họa đánh thức xuyên luồng, xả phụ, gửi tạm thời và thu hồi nhàn rỗi.

## Sử dụng và giao diện

Ví dụ đầy đủ có thể chạy sau đây tương ứng với [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Đánh thức liên luồng, xả phụ trợ và gửi tạm lưu trên một vòng lặp sự kiện macOS đơn.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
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

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Thời gian demo cho phép bên gửi chạy.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Khoảng giữa hai lần đánh thức của bên gửi.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Giới hạn chờ ngắn để kết thúc demo.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Số mục producer đẩy vào mỗi lần đánh thức.
  const ITEM_CNT: usize = 3;

  /// Nguồn phụ trợ được vòng lặp xả trống trước và sau mỗi lần chờ.
  struct DrainHook {
    /// Số mục producer đã đẩy vào nhưng vòng lặp chưa giải phóng.
    pending: Arc<AtomicUsize>,
    /// Số mục hook này giải phóng trong vòng đời của vòng lặp.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Chạy demo.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS không thể cố định thread id, khi đặt thì đổi thành yêu cầu lớp chất lượng dịch vụ của core được chọn,
    // và gắn kèm gợi ý gắn kết cache Mach bên cạnh.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Vòng lặp chỉ giữ tham chiếu yếu, nguồn tự quản vòng đời của mình.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Thread hệ điều hành thường không giữ vòng lặp, do đó chỉ tăng đếm đánh thức,
    // và đẩy công việc vào xả phụ trợ.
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

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // Đánh thức đến trước khi vòng lặp đặt lại về nhàn rỗi sẽ chỉ làm vòng sau thành
    // quét không chặn không có sự kiện kernel, do đó bên gửi liên tục đánh thức cho đến khi thực sự thu được một sự kiện đánh thức.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // Build cơ bản không tạm lưu thay đổi kernel nào, do đó flush không giao gì.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Chờ có giới hạn dù chưa hoàn tất cũng sẽ trả về khi timer hết.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Thu hồi nhàn rỗi giải phóng buffer để lại từ đợt burst đã xả.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Trình điều khiển cơ bản và đánh thức xuyên luồng

- `MacPlatform` thực hiện `Platform`, `probe_topo` trả về `MacTopo`, `new_driver` tạo `Rc<MacDriver>` bind thread hiện tại và `MacWake` có thể truyền liên thread, và cố đặt thread hiện tại thành `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` tương đương có thể dùng; `new_with_tick` nhận trực tiếp tick chờ.
- `MacDriver` thực hiện `IoDriver`, cung cấp `flush_submit`, `submit_wait`, `reclaim_idle` và `local_wake`. `submit_wait(None)` chờ đến khi hoàn tất, đánh thức hoặc tín hiệu, `Some(d)` giới hạn thời gian chờ; sau khi cài tick, chờ khác không làm tròn lên theo tick đó, chưa cài tick hoặc chờ bằng giữ nguyên thời gian, timeout vượt `i32::MAX` giây sẽ bị cắt.
- `MacDriver` còn có `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` và `register_aux_drain`. Bật `net` thì cung cấp `ready_live_cnt`, `ready_seg_cnt`; bật `fs` thì cung cấp `fs_pool_started` và `fs_pool`.
- `AuxDrain::drain` trả về số mục đã xử lý trong vòng này. `submit_wait` xả một lần nguồn đã đăng ký trước khi ngủ và sau khi trả về, nên mục do luồng lõi đẩy không cần đợi bộ định thời, mục do luồng khác đẩy sẽ đến cùng với đánh thức.
- `MacWake` triển khai `RemoteWake`, `wake` gọi được ở bất kỳ luồng nào. Sau khi đóng handle, gọi trở thành thao tác rỗng; khi vòng lặp đích đang chạy chỉ đặt cờ chia sẻ, chỉ khi đích ở chế độ nhàn rỗi mới kích hoạt `EVFILT_USER`.

### Phát hiện topo và đồng hồ

- `MacTopo` triển khai `Topology`, đọc `hw.nperflevels` cùng `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, đánh dấu mức không là lõi hiệu năng, các mức còn lại là lõi hiệu suất; thiếu cây này thì lùi về `hw.logicalcpu`, `hw.ncpu` và `hw.physicalcpu`.
- `pin_current` đặt `QOS_CLASS_USER_INTERACTIVE` hoặc `QOS_CLASS_UTILITY` theo loại lõi, và viết nhãn affinity cache bằng `thread_affinity_policy`; `pin_verify` đọc lại chính sách affinity, khi kernel không hỗ trợ truy vấn thì dùng gợi ý QoS của luồng hiện tại.
- `probe_page_byte` ưu tiên đọc `hw.pagesize`, thất bại lùi về `hio_buf::page_byte()`, tiếp lùi 4 KiB; `probe_low_power` chỉ đọc `HIO_LOW_POWER`, thiếu hoặc là `0` thì `false`, không do dò thất bại mà nhầm bật busy-polling.
- `profile_env` gộp trang cơ, tiết kiệm pin và preset thành `ProfileEnv`; macOS không có NUMA và cgroup, hai mục giữ tắt.
- `background_worker_init` có thể truyền trực tiếp cho `hio_exec::BlockingCfg::with_worker_init`; khi tạo `MacDriver` dùng cùng nguyên thủy đặt thread hiện tại thành lớp tương tác. Cả hai đều dùng `pthread_set_qos_class_np` đặt thread hiện tại, thất bại chỉ giữ lớp kế thừa.
- `MacClock` triển khai `Clock`, cả `now_ns` và `mono_now_ns` đều đọc `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Đồng hồ này do commpage cung cấp, lấy mẫu không đi vào hệ thống gọi, và giữ đơn điệu trong vòng đời tiến trình.
- Module `platform` chỉ tồn tại trong bản build macOS, `IS_NATIVE` luôn đúng.

### Hạng tự thích ứng phần cứng

- Kích thước trang lấy theo `hw.pagesize`, `io_align` lấy `max(4 KiB, page_byte)`; trang 16 KiB của Apple Silicon do đó đồng thời ràng buộc buffer I/O trực tiếp và khoảng pre-alloc.
- Vòng lặp sự kiện mặc định giữ thời gian chờ chính xác của bên gọi; khi `new_with_tick` truyền tick khác không, timeout có giới hạn làm tròn lên theo tick đó, timeout bằng vẫn chỉ quét không chặn một lần.
- Core P/E do `hw.perflevel*` xác định, thiếu thì tất cả lùi về core hiệu năng; vòng lặp sự kiện lấy lớp tương tác, thread chặn có thể cài lớp tiện ích, thiết lập có thể thất bại an toàn khi chạy, thread đã bind core giữ lại lớp của nó.
- Pin thấp do bên khởi động tuyên bố qua `HIO_LOW_POWER` (khác rỗng và không phải `0` thì bật); khi đặt, runtime bắt buộc `Interrupt` và tắt NAPI, backend macOS không tự đoán trạng thái pin.

### Socket và bộ đệm chung

Cần bật tính năng `net`.

- `UnboundSock` bao bọc mô tả chưa thuộc về vòng lặp nào, triển khai `AsRawFd` và `AsFd`, có thể dùng `domain`, `sock_type` để xem họ giao thức và kiểu, và di chuyển theo giá trị giữa các lõi.
- `MacSock` là socket đã được vòng lặp nhận, cung cấp `raw_fd`, `domain`, `sock_type` và `AsRawFd`. Kiểu này không thể xuyên luồng, khi hủy thì trả lại ô sẵn sàng.
- `MacBufPool` và `MacManagedBuf` lần lượt là bí danh kiểu của `hio_buf::ManagedBufPool` và `ManagedBuf`, dùng chung cùng một triển khai với các backend khác. Pool cung cấp `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` và `mapped_byte_cnt`; buffer cung cấp `len`, `cap`, `is_empty`, `class`, `as_slice`, và triển khai `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` cùng `SetLen`.
- `MacDriver` triển khai `NetDriver`, cung cấp `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` và `sock_drop` mặc định. Các descriptor mới tạo đều được đặt thành chế độ không chặn, `FD_CLOEXEC` và `SO_NOSIGPIPE`, đồng thời áp dụng tái sử dụng địa chỉ, `TCP_NODELAY`, bộ đệm nhận-gửi và `IPV6_V6ONLY` theo `SockCfg`. Ngoài ra còn có `suspend_sock` và `resume_sock`: khi dừng ở trạng thái rảnh chỉ gỡ bộ lọc khỏi vòng lặp chính mà vẫn giữ handle và slot sẵn sàng; khi khởi động lại thì gắn tại chỗ, không nhận lại socket hay cấp phát trạng thái sẵn sàng.
- Mã hóa địa chỉ viết vào `sin_len` hoặc `sin6_len`; giải mã trước tiên kiểm tra độ dài đủ bao phủ họ địa chỉ và biến thể tương ứng, rồi mới đọc trường.

### Truyền TCP và gửi file

- Sau khi bật tính năng `tcp`, `MacDriver` triển khai `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` và `tcp_shutdown`.
- `tcp_connect_with` gọi `connectx` để gửi gói đầu tiên cùng SYN; khi kernel từ chối, lỗi được đẩy thẳng lên mà không thử lại qua `connect` thường để tránh ghi đè nguyên nhân gốc. Sau khi kết nối bất đồng bộ hoàn tất, `SO_ERROR` được dùng để phân biệt thành công và bị từ chối.
- Nhận/gửi vector dùng `readv` và `writev`; tối đa 16 `iovec` đặt trên stack, vượt quá thì chuyển lên heap và bị giới hạn bởi `IOV_MAX`. `tcp_send_zc` trên Darwin không có đường sao chép không, giống `tcp_send`.
- `tcp_recv_managed` đọc gợi ý byte đi kèm sự kiện sẵn sàng, khi cần dùng `FIONREAD` và một lần `MSG_PEEK` để xác nhận lại, rồi mượn khối pool kích thước tối thiểu theo gợi ý; khi gợi ý lệch thì trả lại khối pool và ngủ lại.
- Khi bật cả `fs` và `tcp`, `MacDriver::send_file_fd` giữ nguyên điểm vào descriptor trần, nội bộ chuyển tiếp đến khung chung `send_file_range`; `SendFileDriver::send_file_raw` phân giải handle tệp thành descriptor rồi đi qua cùng điểm vào đó. Kiểm tra, lùi bit khả ghi và phân loại lỗi nằm trong hio_reactor, crate này chỉ gọi `sendfile` một lần: truyền toàn bộ phần còn lại trong một thao tác (`SendFileHost::TRANSFER_MAX` là `u64::MAX`); Darwin khi gặp `EAGAIN` hoặc bị ngắt bởi tín hiệu cũng ghi lại số byte đã truyền, số này được dùng làm lượng tiến triển bước hiện tại đưa vào khung chung.
- Độ dài bằng không trả `Ok(0)` trước khi kẹp: `sendfile` sẽ giải thích đây là yêu cầu gửi đến cuối tệp. Khi độ dài lớn hơn không, offset vượt giới hạn `off_t` sẽ báo `InvalidInput`, phạm vi bị cắt ở `off_t::MAX` mà không cuộn về offset âm; sau mỗi lần chờ, descriptor đích được phân giải lại, handle đã đóng sẽ trả `EBADF` trước khi gọi kernel.

### Xử lý lô UDP và ECN

Cần bật tính năng `udp`.

- `MacDriver` triển khai `UdpDriver`, bao gồm cấu hình đồng bộ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), nhận-gửi đơn gói và theo lô bất đồng bộ (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) và đường nhanh không chặn (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Giới hạn mỗi lô do dung lượng lô quyết định. `recvmsg_x` và `sendmsg_x` được phân giải một lần qua `dlsym(RTLD_DEFAULT, ...)` khi lần đầu sử dụng trong luồng vòng lặp tương ứng, sau đó lưu trong đơn vị cục bộ luồng; do đó điểm vào theo lô không đọc biến nguyên tử. Khi ký hiệu không tồn tại hoặc trả `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` thì lùi lại xử lý từng gói bằng `recvmsg` và `sendmsg`. Trong cấu hình gỡ lỗi, đặt `HIO_MAC_UDP_NO_MSG_X` có thể buộc đi đường lùi; biến và ký hiệu được đọc một lần theo luồng vòng lặp.
- `udp_send_connected` và `try_send_connected` bỏ qua địa chỉ đích trên socket đã kết nối để tránh XNU từ chối bằng `EISCONN` khi chỉ định địa chỉ rõ; `udp_recv_connected` và `try_recv_connected` bỏ qua địa chỉ nguồn và chỉ trả số byte, nhất quán với ngữ nghĩa đã kết nối của kernel.
- `MsghdrX` khai báo theo `struct msghdr_x` của XNU, assertion thời điểm biên dịch ghim mỗi offset trường của `msghdr` công khai cùng kích thước và căn chỉnh tổng thể lên cấu trúc đó.
- Phía nhận đọc loại lưu lượng từng gói qua `IP_RECVTOS` hoặc `IPV6_RECVTCLASS`, lấy hai bit thấp làm mã ECN; `set_tos_ecn` ghi lần lượt vào `IP_TOS` và `IPV6_TCLASS`.
- Gửi lô trên socket đã kết nối trước tiên dùng `getpeername` đọc ra đối phương và so từng gói, không khớp thì báo `EISCONN`, tránh `sendmsg_x` lặng lẽ bỏ qua địa chỉ đích trên đường nhanh kết nối.
- `set_gro` chấp nhận yêu cầu nhưng không thực hiện gộp, `gso_max_seg` trả về 1; `udp_send_gso` gửi mỗi đoạn như datagram độc lập vào gọi lô.

### Socket miền Unix

Cần bật tính năng `uds`.

- `MacDriver` triển khai `UdsDriver`, cung cấp `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` và `uds_shutdown`.
- Đường dẫn phải là đường dẫn hệ thống file không rỗng: tên trừu tượng byte đầu là NUL bị từ chối, NUL nội bộ và đường dẫn kèm NUL cuối không vừa độ dài `sun_path` cũng báo lỗi; khi mã hóa ghi vào `sun_len`, độ dài bao phủ họ địa chỉ, đường dẫn và NUL cuối.
- `uds_bind` gặp `EADDRINUSE` trước tiên dùng gói thăm datagram để kết nối đường dẫn đó: chỉ các mục cũ vẫn là file socket và trả về `ECONNREFUSED` sẽ bị xóa rồi thử lại, người listen hoạt động, file thường, thư mục và liên kết biểu tượng giữ nguyên.

### Giải phóng trì hoãn handle

- Handle của trình theo dõi thư mục và trình theo dõi gắn kết được giải cấu trúc khi trạng thái vòng lặp bị mượn, slot và descriptor được chuyển vào hàng trì hoãn `hio_slab::DeferQueue` cục bộ luồng, đóng ở vòng `submit_wait` tiếp theo; descriptor giữ mở cho đến khi `EV_DELETE` hoàn tất, tránh việc xóa rồi tái sử dụng cùng ký hiệu descriptor cho trình theo dõi mới.
- `MacSignal` được giải cấu trúc khi trạng thái vòng lặp bị mượn, slot và đánh dấu thế hệ được đẩy vào hàng trì hoãn cục bộ luồng, vòng `submit_wait` tiếp theo hoàn tất giải phóng slot, `EV_DELETE` và giảm đếm arm cấp tiến trình; khi vòng lặp đóng, các mục còn sót trong hàng của vòng lặp này bị loại trực tiếp vì quá trình tắt máy đã giải phóng thống nhất.
- Khi hàng giải phóng socket rỗng, bỏ qua hạ cấp tham chiếu yếu và so khớp chủ sở hữu, vòng nhàn rỗi không còn chịu chi phí phần này.
- `MacDirWatch` chỉ tạo sự kiện dirty cấp thư mục (`name` rỗng, không phân bổ heap), bên gọi phối hợp với `FsBulkDirDriver` để quét lại; `EVFILT_VNODE` của XNU không cung cấp tên tệp con, do đó handle không lưu trữ đường dẫn và cũng không mang theo trạng thái snapshot. Khi chỉ đăng ký `RENAME` thì đồng thời đăng ký `NOTE_WRITE` của thư mục, việc đổi tên mục trong thư mục từ đó tạo ra một lần gợi ý quét lại `RenameTo` với tên rỗng.
- `getfsstat` của bảng gắn kết và `pathconf` của mỗi điểm gắn kết đều được giao cho `MacDriver::fs_pool`, các lệnh gọi chặn trên gắn kết mạng hay volume ngoài đang ngủ sẽ không làm kẹt luồng vòng lặp sự kiện.
- Giám sát gắn kết trong `mount_watch_open` trước tiên đăng ký `EVFILT_FS`, lần `mount_watch_next` đầu chỉ thiết lập baseline; mỗi vòng sau đó trước tiên xóa `dirty`, rồi lấy snapshot mới để hợp nhất chênh lệch, chỉ khi không có thay đổi mới tạm dừng; thông báo đến trong khoảng snapshot sẽ khiến vòng tiếp theo thức dậy ngay thay vì bị bỏ qua. Các lượt chờ đồng thời trên cùng handle được đánh số snapshot theo thứ tự gửi, snapshot cũ khôi phục muộn hơn snapshot mới sẽ bị loại, không làm lùi baseline.
- Chờ thư mục đăng ký waker theo token chờ: lượt chờ đầu thực hiện nội tuyến, chỉ khi có tranh chấp mới dùng lười `GenSlab<Waker>`, hủy chỉ xóa đăng ký của chính mình, sự kiện thức dậy đánh thức toàn bộ lượt chờ còn sống, `pending` vẫn chỉ do một người chờ lấy; khe chờ gắn kết đăng ký `WaitSet` theo người chờ, chờ đồng thời và hủy chỉ xóa đăng ký của chính mình.
- `dir_watch_close` và `mount_watch_close` xác minh chủ sở hữu handle, gọi chéo giữa các `MacDriver` sẽ trả về `InvalidInput`; handle đã bị tiêu thụ vẫn do vòng lặp chủ sở hữu giải phóng khi hủy.

### Thao tác file và hồ đĩa

Cần bật tính năng `fs` hoặc `watch`; việc quét thư mục và bảng gắn kết của `watch` tái sử dụng cùng một pool đĩa.

- `MacFile` cung cấp `raw_fd`, `AsRawFd` và `Debug`. Mô tả được giữ bằng `Rc<OwnedFd>`, thao tác đang chạy giữ bản clone riêng, sau khi hủy future và bỏ handle thì người giữ cuối cùng đóng.
- `hio_fsblock::FsPool` được `MacDriver::fs_pool` khởi động theo yêu cầu. `submit` trả về `FsFuture`, `submit_batch` trả về `Vec<FsFuture<R>>` sắp theo thứ tự đầu vào, đầu ra đều là `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` và `worker_qos` dùng để quan sát.
- `FsOp` cung cấp `nop`, `callback`, cùng bộ dựng không an toàn `read_at`, `write_at` yêu cầu người gọi đảm bảo mô tả và bộ đệm vẫn sống. Khi future bị bỏ sớm thì ngắt theo cờ hủy của ô vòng lặp, tải bị bỏ neo cạnh ô, do luồng lõi giải phóng khi xả sự kiện hoàn tất.
- Giữa lõi và luồng làm việc là hai vòng lặp 256 ô một nhà sản xuất một người tiêu dùng, hai chỉ số mỗi cái chiếm một dòng cache 128 byte; trước khi luồng làm việc vào ngủ và trước khi lõi gõ chuông đều thực hiện hàng rào `SeqCst`, tránh trên ARM64 việc sắp xếp lại lưu và nạp làm mất đánh thức. Luồng làm việc bắt panic của thao tác và phát hành hoàn tất lỗi, tránh ô vòng lặp bị mất vĩnh viễn.
- `MacDriver` thực hiện `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` mặc định, cùng `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin không có `O_DIRECT`, `Cap::direct_io` đúng, khi mở thì dùng `F_NOCACHE` tắt cache bộ đệm thống nhất của descriptor đó, từ chối hint này sẽ làm mở thất bại; `no_cache` chỉ cố tắt cache. Đọc/viết thường giao cho thread worker qua `pread` và `pwrite`, độ dài đơn không vượt `i32::MAX`; handle có `O_APPEND` chuyển dùng `write`, vì XNU sẽ bỏ ngữ nghĩa append trên `pwrite`.
- `file_sync` với `SyncMode::Data` và `SyncMode::Barrier` đi `F_BARRIERFSYNC`, `SyncMode::Full` đi `F_FULLFSYNC`; khi volume không hỗ trợ lệnh tương ứng thì lùi về `fsync`. `fs_sync_dir` mở thư mục bằng `O_DIRECTORY` rồi thực thi `F_FULLFSYNC`.
- `file_alloc` trước tiên làm tròn ra ngoài `[off, off + len)` theo `io_align`, rồi dùng `F_PREALLOCATE` và `F_PEOFPOSMODE` dự trữ đến cuối đích, trước yêu cầu liên tục, thất bại thì bỏ liên tục thử lại; làm tròn vượt `i64::MAX` thì giữ khoảng gốc giao cho kiểm tra phạm vi phán quyết, yêu cầu vốn vượt giới hạn trả về input không hợp lệ, không wrap-around.
- Descriptor mở qua `F_NOCACHE` không qua cache thống nhất, buffer đọc/viết và khoảng tệp nên nằm trên ranh giới `io_align`; phía buffer do `hio_buf::AlignedBuf` đảm bảo, `file_advise` thì dùng `F_RDAHEAD` bật/tắt pre-read tuần tự, `Advise::DontNeed` trả về trực tiếp.

### Build chéo không macOS

Trên target không phải macOS, không biên dịch module driver, mạng và tệp, module `platform` cũng không tồn tại, crate chỉ giữ module gốc rỗng. Workspace phía trên do đó có thể hoàn tất biên dịch và kiểm tra đa nền tảng trên Linux, Windows và môi trường khác.
