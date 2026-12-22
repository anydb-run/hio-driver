# hio_posix

Nền tảng POSIX chung của hio runtime, chứa các khả năng Unix thông thường dùng chung giữa backend Linux và macOS: thử lại lệnh hệ thống, địa chỉ và tùy chọn socket, socket miền Unix, gọi tệp và ánh xạ tín hiệu. Dò tìm topology riêng Linux, bộ máy tín hiệu, quét thư mục hàng loạt, tạo tiến trình và giám sát tệp do [hio_linux_sys](https://docs.rs/hio_linux_sys) cung cấp, phần có thể di chuyển của ánh xạ bộ nhớ chia sẻ và mã hóa môi trường tiến trình con nằm ở đây; pool tệp chặn và hợp đồng tệp tổng quát do [hio_fsblock](https://docs.rs/hio_fsblock) cung cấp.

Hai backend hệ thống có vòng lặp sẵn sàng khác nhau, nhưng các lệnh hệ thống ở tầng dưới hầu như đồng nhất. Đặt mã này ở một nơi, backend chỉ giữ cơ chế hoàn thành riêng, khác biệt thích ứng kernel được thể hiện tập trung qua nhánh `cfg`.

## Đặc điểm cốt lõi

- Mã hóa địa chỉ socket một lần: `SockAddrBuf` hỗ trợ cả địa chỉ định dạng cố định của Linux lẫn tiền tố `sin_len` của Darwin, dùng chung cho bind, connect, accept và tra cứu tên.
- Loại bỏ các bản sao Unix domain socket trùng lặp: `SockAddrUn`, `bind_fd`, `reclaim_stale` thống nhất xử lý đường dẫn tệp, không gian tên trừu tượng Linux và phát hiện socket tồn dư.
- Ánh xạ tín hiệu thống nhất: Chuyển đổi giữa mã tín hiệu POSIX và `SignalKind` chỉ duy trì một bản. Trình xử lý `sigaction` của Linux, slot mô tả đánh thức và sổ đăng ký cấp tiến trình do hio_linux_sys đảm nhận; `kqueue` của macOS giữ cơ chế cài đặt và truyền đạt riêng.
- Bộ nhớ chia sẻ có thể di chuyển: `PosixShm` thống nhất ánh xạ `MAP_SHARED`, xác thực độ dài đối tượng hậu thuẫn, nhận và giải phóng mô tả; cách tạo vẫn do từng backend cung cấp.
- Nền tảng tiến trình con: `encode_env_pair` / `build_envp` hoàn tất mã hóa môi trường trước fork hoặc `posix_spawn`, `proc_kill` phân phối thống nhất các tín hiệu chuẩn.
- Bảng đăng ký hook yếu: `AuxList` dùng `WeakHookList` của [hio_slab](https://docs.rs/hio_slab) để lưu trữ hook yếu; mỗi vòng nâng cấp hook còn sống thành `Rc` rồi giao cho bên gọi; callback chạy sau khi kết thúc mượn, vòng lặp có thể tái nhập, hook đã chết được cắt bỏ cùng một lần làm rỗng.

## Cổng tính năng

- Các tính năng mặc định rỗng: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, tùy chọn socket dạng số nguyên, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` hỗ trợ keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, giới hạn batch và dữ liệu phụ trợ.
- `tcp` (kèm bật `net`): `connect_in_progress` / `take_sock_error` (dùng chung với `uds`)
- `udp` (kèm bật `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux còn có `UdpAux`, `set_gro` và các trạng thái `GSO_OFF` / `GSO_STUCK`
- `uds` (kèm bật `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` của `uds_pass` (giới hạn `MAX_PASS_FD` được định nghĩa trong hợp đồng `hio_trait`) và các hỗ trợ mã hóa/giải mã cũng như xác minh thông điệp điều khiển `SCM_RIGHTS`; `extract_pass_fd_into` trực tiếp thêm vào danh sách descriptor của bên gọi, không cần `Vec` tạm.
- `fs`: các hỗ trợ POSIX cho mở/đồng bộ/trước cấp phát/đề xuất/khoảng khóa/liên kết
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Các target không Unix không biên dịch module nào, crate vẫn xây dựng bình thường, thuận tiện cho kiểm tra lát cắt trên toàn workspace.

## Bố cục tệp

- `src/lib.rs`: Tổ chức module và cổng tính năng.
- `src/err.rs`: Bắt lỗi, thử lại khi tín hiệu ngắt và xây dựng tham số không hợp lệ.
- `src/aux.rs`: Sổ đăng ký hook hoàn thành phụ `AuxList` (nền là `hio_slab::WeakHookList`) và thu hồi danh sách đánh thức.
- `src/guard.rs`: Trình phụ trợ mô tả thô `check_raw_fd` và `set_cloexec`.
- `src/net.rs`: địa chỉ socket, tra cứu tên, tùy chọn số nguyên, áp dụng cấu hình và phân cấp kích thước gửi-nhận.
- `src/net_ext.rs`: keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, giới hạn batch và giải mã dữ liệu phụ trợ.
- `src/udp.rs`: trạng thái phát hiện GSO/GRO của datagram Linux `UdpAux` và `set_gro`.
- `src/uds.rs`: Địa chỉ socket miền Unix, mở, liên kết và thu hồi tệp còn sót.
- `src/uds_pass.rs`: truyền descriptor `SCM_RIGHTS`, bộ đệm điều khiển `CmsgPassBuf`, hỗ trợ xác minh và mã hóa/giải mã thông điệp điều khiển.
- `src/fs.rs`: Trình phụ trợ lệnh hệ thống tệp và thư mục POSIX.
- `src/signal.rs`: Ánh xạ mã tín hiệu POSIX và loại tín hiệu, dùng chung bởi các backend và hio_linux_sys.
- `src/shm.rs`: Ánh xạ `MAP_SHARED` và nhận mô tả bộ nhớ chia sẻ.
- `src/proc.rs`: Mã hóa môi trường tiến trình con và phân phối tín hiệu.
- `src/tty.rs`: tra cứu thông tin terminal và bảo vệ chế độ raw.

## Sử dụng và giao diện

Các ví dụ sau yêu cầu bật tính năng `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Mã hóa địa chỉ IPv4 và IPv6 một lần, bind、connect、accept dùng chung cùng một đệm.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Thử lại khi lệnh hệ thống bị tín hiệu ngắt, lỗi khác trả về nguyên trạng.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Từ chối mô tả đã đóng, tránh đưa -1 vào kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Địa chỉ socket

`SockAddrBuf` đồng thời chứa địa chỉ độ dài cố định của Linux và tiền tố `sin_len` của Darwin; `from_addr`, `as_ptr`, `addr_len` và `to_addr` bao phủ bind, connect, accept và tra cứu tên. Bộ lưu trữ địa chỉ được khởi tạo theo nhu cầu: `from_addr` chỉ ghi biến thể đang hoạt động, `to_addr` chỉ đọc tiền tố đã ghi theo độ dài; đường dẫn gửi không còn xóa phần đuôi bộ lưu trữ.

### Tinh chỉnh socket

Mô-đun `net` cung cấp các hàm cơ bản để mã hóa địa chỉ và tùy chọn số nguyên; `net_ext` triển khai keepalive, linger, broadcast, TTL, multicast IPv4, `sock_fionread` và `sock_peer` dựa trên đó. `apply_sock_cfg` áp dụng `SockCfg` vào descriptor, `connect_in_progress` và `take_sock_error` xử lý kết nối bất đồng bộ; sau khi bật `udp` còn có `set_sock_tos` / `set_sock_ttl`, ghi vào trường IPv4 hoặc IPv6 tùy theo họ địa chỉ.

### Tách rời datagram

`UdpAux` lưu trữ tạm trạng thái phát hiện `UDP_SEGMENT` của mỗi socket datagram Linux: `GSO_OFF` cho biết kernel từ chối hoặc đã tắt, `GSO_STUCK` cho biết reset trung tính thất bại, kernel từ đó phân đoạn theo độ dài đã phát hiện; cả hai trạng thái đều được coi là vô hiệu hóa, `gso_max_seg` lần lượt trả về 1 và `GSO_PROBE_SEG`. `set_gro` bật/tắt hợp nhất phía nhận, khi kernel không triển khai tùy chọn này thì giữ nguyên hành vi cũ.

### Thử lại lệnh hệ thống

`retry_eintr` chạy lại closure khi trả về `EINTR`, `retry_eintr_size` xử lý lệnh hệ thống trả về `isize`; lỗi khác trả về ngay dạng `IoError`, `interrupted` và `would_block` dùng để phân biệt thử lại và sẵn sàng.

### Phụ trợ mô tả

`check_raw_fd` từ chối mô tả đã đóng trước khi đưa vào kernel, `set_cloexec` đánh dấu mô tả là đóng khi thực thi.

### Truyền descriptor

Mô-đun `uds_pass` đóng gói việc truyền descriptor `SCM_RIGHTS`: `CmsgPassBuf` cung cấp bộ đệm điều khiển căn chỉnh từ, một thông điệp duy nhất mang tối đa `MAX_PASS_FD` descriptor theo hợp đồng. `validate_send_pass` và `validate_recv_pass` xác minh độ dài payload, danh sách handle và dung lượng nhận trước khi vào hệ thống gọi; `fill_pass_cmsg` ghi thông điệp `SCM_RIGHTS` vào `CmsgPassBuf` mà không kiểm tra biên giới lần nữa, `extract_pass_fd_li` trích xuất descriptor và đánh dấu `FD_CLOEXEC` trên nền tảng không phải Linux; khi gặp cắt ngắn `MSG_CTRUNC` hoặc hủy bất đồng bộ (`close_pass_fd_li`), đóng các descriptor đã cài đặt với không gian O(1), không cấp phát heap.

### Sổ đăng ký hook yếu

`AuxList` dùng `Weak<dyn AuxDrain>` để đăng ký hook giải phóng, `register` thêm vào, `take_live` nâng cấp hook còn sống, `give_back` trả lại, `reclaim_idle` cắt bỏ các mục đã chết theo dung lượng, `has_idle_capacity` để vòng lặp sự kiện xác định có cần giải phóng hay không, `wake_li` chạy callback sau khi mượn kết thúc.
