# hio_linux

Backend Linux của hio runtime, đồng thời cung cấp vòng lặp sự kiện kiểu hoàn thành `io_uring` và vòng lặp sự kiện kiểu sẵn sàng `epoll`, cung cấp cho vòng lặp thực thi đơn nhân: phát hiện topo, đánh thức xuyên luồng, slot tệp cố định, TCP, TLS hạt nhân, xử lý lô và tổng hợp phân đoạn UDP, socket miền Unix cùng các nguyên ngữ bất đồng bộ của tệp.

Một bản phát hành tự động chọn backend theo môi trường thực thi: nhân mới dùng `io_uring`, nhân cũ hoặc container bị hạn chế chuyển về `epoll`. Hai vòng lặp dùng chung cùng một bộ loại công khai, `LinuxDriver` và các handle đều là enum của backend thời biên dịch, tầng giao thức không cần nhận biết triển khai thực tế.

Yêu cầu hoàn thành từ hạt nhân luôn giữ bộ đệm và trạng thái mô tả cho đến khi trả về, trong khi luồng hệ thống thường không thuộc bất kỳ vòng nào. `hio_linux` gắn cố định thực thể vòng, slot đang thực hiện và pool bộ đệm vào một lõi worker duy nhất, chỉ chia sẻ xuyên luồng handle đánh thức `LinuxWake`; đánh thức ưu tiên qua cờ đánh thức nguyên tử chia sẻ, lõi worker cùng tiến trình có thể trực tiếp gửi sự kiện hoàn thành qua vòng tin nhắn.

## Đặc điểm cốt lõi

- Tự động thích ứng hai backend: `LinuxBackend` phân biệt tự động, ép `io_uring` và ép `epoll`; chế độ tự động lưu kết quả dò vào cache ba trạng thái cấp tiến trình (chưa biết, khả dụng, không khả dụng). Khi chưa biết, trước tiên kiểm tra `io_uring_disabled` rồi thực sự tạo vòng, thành công ghi khả dụng, bị từ chối năng lực ghi không khả dụng; khi khả dụng thì tạo vòng trực tiếp, nếu bị vô hiệu hóa trong lúc chạy thì sửa ghi không khả dụng; khi không khả dụng thì dùng thẳng `epoll`. Thiếu hụt tài nguyên tức thời chỉ chuyển về, không sửa cache.
- Thất bại là chuyển về: khi `io_uring_setup` trả về `ENOSYS`, `EPERM`, `EACCES` hoặc `EINVAL` thì ghi vĩnh viễn không khả dụng và chuyển sang `epoll`; hệ thống có `io_uring_disabled=2` không dò. Lỗi khác ngoài thiếu hụt tức thời được ném nguyên và không cache.
- Handle xuyên backend báo lỗi ngay: đưa socket hoặc tệp của vòng `epoll` cho driver `io_uring` sẽ nhận được `InvalidInput`, không chạm descriptor không thuộc vòng đó.
- Giao diện kernel không encapsulation: các mục hàng đợi submit, mục hàng đợi hoàn thành và header vòng chia sẻ được ánh xạ theo từng byte theo ABI kernel, được xác nhận bằng assertion kích thước và offset tại thời điểm biên dịch, không đi qua thư viện encapsulation bên thứ ba.
- Thương lượng tính năng tiến trình: khởi tạo vòng sẽ fallback cờ `EINVAL` theo mức độ hỗ trợ của phiên bản kernel; dò tìm op-code và đăng ký bộ mô tả vòng đều cố gắng kích hoạt tối đa và quay lại đường dẫn phổ quát khi thiếu.
- Đánh thức liên nhân hỗn hợp: `LinuxWake` giữ cờ tỉnh thức, `eventfd` và bộ mô tả vòng đích; khi nhân đích không ngủ thì không kích hoạt system call, giữa các nhân làm việc ưu tiên dùng `IORING_OP_MSG_RING` để gửi zero-handle, luồng thông thường fallback `eventfd`.
- Hủy bất đồng bộ và thu hồi mồ côi: khi `OpFuture` ở trạng thái đang thực hiện bị từ bỏ, quyền sở hữu vùng đệm được chuyển sang ngữ cảnh slot và xếp hàng hủy bất đồng bộ, sau khi kernel trả về muộn thì giải phóng vùng đệm, khối vay của vòng vùng đệm hoặc bộ mô tả nhận mới.
- Chờ gửi đơn: poll thức tỉnh và gửi dự phòng cùng đi vào nhân qua một `submit_and_wait(1, ...)`, vòng chờ không phải trả thêm một lần gọi hệ thống cho việc gửi.
- Tái dùng bộ đệm tạm: mở đường ngắn và phân tán–tập hợp nhỏ dùng chung `ScratchPool` trong driver, bộ đệm đường dẫn và bảng `iovec` được tái dùng theo vòng, khi nhàn rỗi thu hồi có tiết lưu theo ngưỡng giữ.
- Tra slot đơn lần: sự kiện hoàn thành dùng một lần gọi `get_checked_mut` vừa xác nhận thế hệ vừa lấy slot, sự kiện hoàn thành đã giải phóng hoặc hết hạn bị loại trực tiếp, không tra bảng lại.
- Phá hủy đồng bộ: `LinuxFile` và `LinuxSock` dùng chung lõi `Rc<OwnedFd>` đơn, thao tác đang chạy mỗi bên giữ bản sao; `Drop` qua `file_drop` / `sock_drop` mặc định giải phóng an toàn trên luồng gọi, không đặt hàng.
- Thu hồi nhàn rỗi có điều kiện: `has_dirty_reclaim` chỉ đặt đúng khi slab có trang thu hồi được, đã đăng hook thu hồi hoặc bộ đệm dự phòng vượt ngưỡng giữ, vòng lặp nhàn rỗi do đó chặn được vô hạn mà không quay.
- Các lát cắt tính năng trực giao: `uring`, `poll` cùng `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` đều được kiểm soát biên dịch độc lập; mục tiêu không phải Linux biên dịch thành thư viện rỗng, đảm bảo workspace cấp trên có thể hoàn tất kiểm tra đa nền tảng.
- Khám phá phần cứng và môi trường: Khám phá topologie chia sẻ đọc `cpu_capacity` của mỗi CPU được cho phép trong cùng một lần duyệt, bản chụp trực tiếp đưa ra phân loại Perf/Eff cuối cùng (danh sách `/sys/devices/cpu_atom/cpus` và giá trị cực trị của `cpu_capacity`; nếu cả hai đều không có thông tin thì coi là Perf); mô-đun `tune` duyệt theo chuỗi tổ tiên của `cpu.max` trong cgroup v2 của tiến trình hiện tại (hoặc `cpu.cfs_quota_us` dưới điểm gắn `cpu,cpuacct` của v1) để xác định hạn mức CPU, đồng thời dựa vào mức nền tảng ACPI hoặc trạng thái pin để xác định chế độ tiết kiệm điện; `ProfileEnv` được lắp ráp bởi trình xây dựng chạy của `hio`, chỉ mang theo kích thước trang cơ bản và các cài đặt trước, còn hạn mức, chế độ tiết kiệm điện và bản chụp topologie được quy đổi khi suy ra `HardwareProfile`. `probe_eff_cpu_li` cung cấp danh sách các lõi hiệu năng năng lượng trong cùng một lần khám phá, `confine_eff_cpu` giới hạn các worker bị chặn trong tập hợp này, `bind_local_numa` thiết lập `MPOL_PREFERRED` cho nút NUMA của lõi được cho phép đầu tiên; các bên gọi đã có sẵn topologie sẽ chuyển sang dùng `bind_local_numa_node` để chỉ định trực tiếp nút; khi nhân không hỗ trợ, thiếu quyền hoặc nút vượt giới hạn thì trả về `false` mà không gây lỗi.
- Nguyên ngữ Linux dùng chung: topo, đồng hồ, engine tín hiệu, quét thư mục theo lô, bắt sinh tiến trình, bộ nhớ dùng chung, giám sát tệp và TLS hạt nhân được [hio_linux_sys](https://docs.rs/hio_linux_sys) triển khai tập trung, crate này chỉ ràng buộc hợp đồng và xuất lại.

## Kiểm soát tính năng

- Các tính năng mặc định (`uring`, `poll`): có thể chọn một trong hai backend
- `uring` (kèm bật `hio_uring`): vòng lặp kiểu hoàn tất của `io_uring` và các hằng số mã thao tác vòng thô của `hio_uring`
- `poll` (kèm bật `hio_epoll`): vòng lặp kiểu sẵn sàng của `epoll`
- `net` (kèm bật `hio_posix/net`, hai backend `net`): các loại `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` dùng chung giữa hai backend; bảng vị trí tệp cố định của `io_uring`
- `tcp` (kèm bật `net`, `hio_posix/tcp`, hai backend `tcp`): `TcpDriver`; `io_uring` quản lý vòng đệm nhận gói (bao gồm bổ sung lại khi gặp `ENOBUFS`) và `SEND_ZC`, `epoll` điều khiển gửi nhận khi sẵn sàng
- `ktls` (kèm bật `hio_linux_sys/ktls`): cài đặt khóa `SOL_TLS` / `TCP_ULP`; khi bật đồng thời `tcp`, `LinuxSock` triển khai `AsKtlsFd`, sau khi bật tính năng này, `ktls_supported` báo cáo kết quả khám phá, `install_ktls` cài đặt khóa gửi nhận thông qua `install_ktls_stream`
- `udp` (kèm bật `net`, `hio_posix/udp`, hai backend `udp`): `UdpDriver`, gửi nhận theo lô, `set_ttl` / `dont_frag_ok` và đường nhanh không chặn cho đợt dữ liệu đột biến; `io_uring` thêm phân đoạn và tổng hợp GSO/GRO
- `uds` (kèm bật `net`, `hio_posix/uds`, hai backend `uds`): triển khai `UdsDriver`, kết nối, gửi nhận bất đồng bộ cho đường dẫn `AF_UNIX` và socket trừu tượng
- `fs` (kèm bật `hio_posix/fs`, `hio_linux_sys/fs`, hai backend `fs`): `LinuxFile`, đọc ghi tại vị trí cố định của `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, cấp phát trước và quản lý thư mục
- `signal` (kèm bật `hio_posix/signal`, `hio_linux_sys/signal`, hai backend `signal`): `SignalDriver`, `LinuxSignal`; hai backend dùng chung trình xử lý `sigaction` và vị trí mô tả đánh thức
- `shm` (kèm bật `hio_linux_sys/shm`, hai backend `shm`): `ShmDriver` và `LinuxShm`
- `proc` (kèm bật `hio_linux_sys/proc`, hai backend `proc`): `ProcSpawnDriver`, `proc_spawn` và `proc_kill`
- `tty` (kèm bật `hio_posix/tty`, hai backend `tty`): `TtyDriver` và `PosixRawGuard`
- `watch` (kèm bật `hio_linux_sys/watch`, hai backend `watch`): `WatchDriver`, giám sát thư mục, chờ tiến trình thoát, chờ mô tả thô và `LinuxMountWatch` / `LinuxMountWatchHandle`

Cần ít nhất một trong `uring` hoặc `poll`, nếu không mục tiêu Linux sẽ lỗi biên dịch. Khi bật đồng thời `fs` và `tcp`, `LinuxDriver` thêm triển khai `SendFileDriver`: `io_uring` dùng pool ống `splice`, `epoll` dùng `sendfile`.

## Bố cục tệp

Crate này chỉ giữ tầng chọn backend và handle di động, triển khai hai vòng lặp sự kiện nằm trong crate backend tương ứng.

- `src/lib.rs`: tổ chức module, kiểm soát tính năng và xuất công khai ở gốc crate.
- `src/tune.rs`: loại lõi P/E và danh sách lõi tiết kiệm điện, hạn mức CPU cgroup, trạng thái tiết kiệm điện và dò ràng buộc NUMA cục bộ.
- `src/select/mod.rs`: lựa chọn `LinuxBackend`, khám phá một lần, chuyển tiếp hợp đồng giữa `LinuxDriver` / `LinuxWake` / `LinuxPlatform` và các enum handle; các macro khai báo như `forward!`, `forward_pair!`, `forward_async_triple!` tạo triển khai chuyển tiếp theo biến thể.
- `src/select/cache.rs`: bộ đệm ba trạng thái khả dụng của `io_uring` ở cấp tiến trình (chưa biết, khả dụng, không khả dụng), các worker core dùng chung kết luận khám phá của cùng một lần.
- `src/select/fut.rs`: gửi trực tiếp future theo backend, không bọc thêm một lớp coroutine, loại bỏ một lần thăm dò và máy trạng thái lặp lại.
- `src/select/net.rs`: các loại `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` dùng chung giữa hai backend, cùng với việc cài đặt nút `AsKtlsFd` của `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: chuyển tiếp hợp đồng các driver theo backend hiện tại tới `io_uring` hoặc `epoll`.
- Tách đồ thị, đồng hồ, engine tín hiệu, quét thư mục hàng loạt, tạo tiến trình con, bộ nhớ chia sẻ, giám sát tệp và TLS trong nhân được triển khai bởi hio_linux_sys; gốc crate chỉ tái xuất `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` và giao diện kTLS.
- Triển khai hoàn thành `io_uring` (ABI hạt nhân, vòng, hủy, đánh thức, socket, vòng buffer và nguyên ngữ tệp) nằm ở [hio_uring](https://docs.rs/hio_uring).
- Triển khai sẵn sàng `epoll` nằm ở [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: minh họa đánh thức liên luồng, thao tác không bất đồng bộ và hoàn trả vùng đệm khi hết thời gian.

## Sử dụng và giao diện

Ví dụ đầy đủ có thể thực thi bên dưới tương ứng với `examples/wake_cancel.rs`:

```rust
//! Đánh thức hỗn hợp, nop bất đồng bộ và trả lại buffer quá hạn trên một vòng lặp sự kiện Linux duy nhất.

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

  /// Vòng lặp io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Chạy demo.
  pub fn run() -> io::Result<()> {
    // Nop thô và slot quá hạn chỉ tồn tại ở backend hoàn thành.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Luồng hệ thống thường không giữ vòng, do đó chỉ có thể tăng bộ đếm sự kiện.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Nop bất đồng bộ được hoàn thành qua cùng một vòng.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Quá hạn giữ buffer sống, khi đến hạn trả lại nguyên trạng.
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

### Lựa chọn backend

- `LinuxBackend::Auto` mặc định tự dò: biến môi trường `HIO_LINUX_BACKEND` ưu tiên, sau đó đọc `/proc/sys/kernel/io_uring_disabled`, cuối cùng dùng một lần `io_uring_setup` thật để xác minh; vòng tạo thành công dùng ngay, không tạo thêm vòng dò.
- `HIO_LINUX_BACKEND` chấp nhận `auto`, `uring`, `io_uring`, `epoll` và `poll`, giá trị khác trả về `InvalidInput`.
- `LinuxDriver::with_backend` có thể ép backend rõ; yêu cầu backend chưa được biên dịch sẽ trả về `Unsupported`.
- `LinuxDriver::backend` trả về `IoUring` hoặc `Epoll` thực sự được dùng.
- `LinuxPlatform::new_driver` tương đương `LinuxDriver::new`, dùng chế độ tự động.

### Driver cơ bản và đánh thức liên nhân

- `LinuxPlatform` triển khai `Platform`, tạo `Rc<LinuxDriver>` gắn với luồng hiện tại và `LinuxWake` có thể truyền giữa các luồng thông qua `new_driver`.
- `LinuxDriver` triển khai `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) và cung cấp `cfg`, `live_slot_cnt`, `as_uring` cùng `as_epoll`. Các phương thức dạng hoàn tất và phương thức quan sát vòng lặp (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) thuộc về vòng lặp cụ thể, được gọi sau khi lấy `UringDriver` qua `as_uring()`.
- `LinuxWake` triển khai `RemoteWake`, `wake` cho luồng thường, `wake_from_core` ưu tiên gửi trực tiếp qua vòng tin nhắn khi luồng gọi giữ driver và cả hai đầu đều là `io_uring`, nếu không thì hạ về `eventfd`.

### Phát hiện topology và đồng hồ

- `LinuxTopo` triển khai `Topology`, đọc CPU hệ thống, node NUMA, nhóm siêu phân đoạn và giới hạn cpuset/cgroup, đồng thời cung cấp ràng buộc ái lực nhân.
- `LinuxClock` triển khai `Clock`, `mono_now_ns` trả về mốc thời gian nano-giây đơn điệu.
- `platform::IS_NATIVE` chỉ ra bản dựng hiện tại có nhắm đến nền tảng Linux hay không.

### Socket phổ dụng và bảng tệp cố định

Cần bật tính năng `net`.

- `UnboundSock` đóng gói descriptor socket nền chưa gắn vào vòng lặp sự kiện cụ thể (triển khai `AsRawFd` và `AsFd`, `domain` / `sock_type` xem họ giao thức và kiểu), có thể chuyển tới lõi đích qua `sock_adopt`.
- `LinuxSock` gồm biến thể `io_uring` hoặc `epoll`, cung cấp `raw_fd`, `domain`, `sock_type` và `detach_fd`; biến thể `io_uring` còn có chỉ mục slot tệp cố định `fixed_idx`, khi sở hữu hủy sẽ tự động hủy đăng slot và đóng descriptor.
- `LinuxBufPool`, `LinuxManagedBuf` và `LinuxManagedBufRaw` cung cấp bộ đệm nhận được quản lý theo đấu trường trang, quan sát `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, và có thể trực tiếp `alloc` thuê một khối (trả về `IoResult`); khi bật đồng thời `tcp`, biến thể `io_uring` thêm `pbuf_active`, `pbuf_inc` và `enobuf_cnt`, ba quan sát này trả về `None` trên đấu trường của `epoll` (backend dạng sẵn sàng không có provided buffer ring), còn đấu trường dạng hoàn tất luôn trả về giá trị cụ thể; biến thể `epoll` thuê theo nhu cầu dựa trên gợi ý byte từ nhân.
- Cả hai backend của `LinuxDriver` đều triển khai `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` mặc định); quan sát bảng tệp cố định (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) dưới `epoll` trả về không.

### Truyền TCP và mã hóa kernel

- Sau khi bật tính năng `tcp`, `LinuxDriver` triển khai `TcpDriver`, bao gồm `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (hỗ trợ kết nối TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` và `tcp_shutdown`.
- Khi bật đồng thời `tcp` và `ktls`, xuất các hằng số `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` cùng chuỗi cấu trúc `TlsCryptoInfo`. `AsKtlsFd` của `LinuxSock` báo kết quả bộ nhớ đệm của `probe_kernel_tls` qua `ktls_supported`; `install_ktls` sau khi từ chối handle không phải dạng luồng qua `install_ktls_stream` sẽ chèn khóa gửi và nhận.

### Xử lý UDP theo lô và tổng hợp phân đoạn

Cần bật tính năng `udp`.

- `LinuxDriver` triển khai `UdpDriver`, bao gồm cấu hình đồng bộ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), nhận gửi đơn gói và hàng loạt bất đồng bộ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), cùng đường dẫn nhanh không chặn (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Giới hạn trên mỗi lô được quyết định bởi dung lượng lô; giới hạn trên tải trọng đơn gói GSO hội tụ về 65507 byte cho IPv4 / 65487 byte cho IPv6 gốc theo họ giao thức (sau khi thăm dò `gso_max_seg` thất bại hoặc bị hạ cấp thì trả về 1); khi nhân không hỗ trợ `UDP_SEGMENT` hoặc báo lỗi vượt giới hạn, tự động phân mảnh hoặc chuyển sang đường dẫn `sendmmsg` để gửi.

### Socket domain Unix

Cần bật tính năng `uds`.

- `LinuxDriver` triển khai `UdsDriver`, cung cấp `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` và `uds_shutdown`, hỗ trợ socket đường dẫn và namespace trừu tượng.

### Thao tác tệp và gửi zero-copy

- Bật tính năng `fs` thì xuất `LinuxFile` (`raw_fd` và `AsRawFd`), `LinuxDriver` triển khai `FsDriver`, `Cap::direct_io` đúng, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (dưới `io_uring`, `SyncMode::Data` và `SyncMode::Barrier` đi qua `IORING_FSYNC_DATASYNC`, dưới `epoll` tương ứng `fdatasync`, `SyncMode::Full` đi qua `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` mặc định, cùng `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Khi bật đồng thời `fs` và `tcp`, `LinuxDriver` triển khai `SendFileDriver::send_file_raw`: `io_uring` cache cặp ống trong lõi và dùng `splice` vận chuyển bất đồng bộ vùng tệp sang socket luồng, `epoll` dùng `sendfile(2)` để hoàn thành gửi zero-copy tương tự.
- `io_uring` hỗ trợ buffer cố định: `register_buf_li` đăng ký `IORING_REGISTER_BUFFERS` bằng danh sách `IoSliceRaw`, `file_read_fixed_at` và `file_write_fixed_at` đi qua `READ_FIXED` / `WRITE_FIXED` theo chỉ mục slot, bỏ qua chi phí khóa trang mỗi lần truyền; `unregister_buf_li` hủy đăng ký, khi driver hủy cũng tự động hủy đăng ký trước khi đóng vòng.
- `register_buf_li` là phương thức `unsafe`: trong thời gian đăng ký, địa chỉ và chiều dài buffer phải giữ hiệu lực, không được giải phóng hay phân bổ lại. Backend `epoll` không có bảng buffer cố định, đăng ký trả về `Unsupported`, hủy đăng ký là thao tác rỗng.

### Biên dịch chéo phi Linux

Mục tiêu không phải Linux không xuất driver, loại mạng và tệp, thân crate trống, đảm bảo workspace cấp trên có thể hoàn tất biên dịch và kiểm tra đa nền tảng trên macOS, Windows.
