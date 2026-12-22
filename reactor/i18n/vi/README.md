# hio_reactor

Động cơ socket dùng chung cho các backend dạng sẵn sàng của hio, tái sử dụng `epoll` của Linux và `kqueue` của macOS: bộ đệm sẵn sàng đơn nhân, bảng sẵn sàng theo thế hệ, toàn bộ thao tác cho stream / datagram / Unix domain, cùng hook trả về cho pool bộ đệm được quản lý.

Cơ chế chờ sẵn sàng, thử lại `EAGAIN`, giải mã metadata theo lô và logic thuê bộ đệm của hai backend hoàn toàn giống nhau, khác biệt chỉ ở lời gọi đăng ký và một vài hằng số chiến lược. Sau khi tập trung động cơ vào một nơi, backend chỉ giữ lại vòng lặp sự kiện, kiểu handle công khai và các hệ thống gọi của nền tảng.

## Đặc điểm cốt lõi

- Bộ đệm sẵn sàng đơn nhân: mỗi socket tích hợp sẵn bit sẵn sàng và bộ đánh thức trong bộ đệm, đường nóng đọc trực tiếp handle mà không mượn driver cũng không tra bảng; vòng lặp chỉ giữ slot yếu để khôi phục sự kiện từ kernel thành handle.
- Bảng sẵn sàng theo thế hệ phân đoạn: slot được phân bổ theo từng đoạn `READY_PER_SEG`, thế hệ tăng dần và wrap, tránh sự kiện cũ va trúng slot đã tái sử dụng; đoạn trống ở cuối bị cắt ngắn trong chu kỳ thu hồi, đoạn trống ở giữa được tái sử dụng tại chỗ, vòng lặp đang hoạt động sẽ không bị bộ hẹn giờ thu hồi đánh thức.
- Tiếp cận đơn thể hóa tĩnh: `ReactorHost` chỉ mô tả đăng ký, cài đặt sẵn bit sẵn sàng khi ghi, hook thu hồi và chiến lược nền tảng; các kiểu dùng chung như `Sock<H>`, `SockReadyTable` được đơn thể hóa tại thời điểm biên dịch cho từng backend, không có phân phát động.
- Triển khai giao thức thống nhất: stream, datagram, Unix domain, tùy chọn mở rộng và truyền descriptor `SCM_RIGHTS` đều chỉ viết một lần; backend chỉ cần tham chiếu các macro `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, chuyển tiếp hợp đồng được tạo ra tại thời điểm biên dịch.
- Tập trung khác biệt nền tảng: ghi sẵn sàng theo yêu cầu, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC` của Linux, cùng bộ lọc kép thường trú, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` của Darwin đều được quy về hằng số `ReactorHost` và hook `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` chỉ khai báo giới hạn mỗi lần và một lời gọi kernel duy nhất.
- Bộ đệm được quản lý ở lại trên nhân tương ứng: pool bộ đệm chỉ đăng ký hook thu hồi yếu (`hio_slab::WeakHookList`), khối thực tế vẫn do pool sở hữu và được thu hồi trên nhân đã tạo ra nó, kết nối rảnh không chiếm bộ đệm đọc.
- Datagram đã kết nối: `udp_send_connected` / `try_send_connected` bỏ qua địa chỉ đích, đi thẳng qua `send`, tránh `EISCONN` trên socket đã kết nối.
- Bộ đệm phía đối tác: khi nhận nuôi và `udp_connect` ghi lại đối tác của socket datagram đã kết nối, khi gửi dùng nó để xác minh địa chỉ đích, không cần gọi `getpeername` mỗi lần; khi kết nối thất bại, đọc lại từ kernel, bộ đệm chỉ phản ánh trạng thái thực.
- Trung tâm điều chỉnh datagram: `SockReady` lưu trạng thái dò GSO của `UdpAux` trên Linux; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` và `dont_frag_ok` được chuyển tới `hio_posix::udp` và `hio_posix::net`, hai backend nhận kết luận nhất quán cho cùng một socket.
- Đường nhanh đọc phỏng đoán: khi việc đọc gói được quản lý mà bit đọc sẵn sàng trong kernel vẫn còn hiệu lực, thử đọc trước rồi mới dừng; dữ liệu còn lại sau khi đọc đầy cửa sổ không cần chờ sự kiện kernel tiếp theo; thay đổi quan tâm bị từ chối vẫn báo lỗi trước.

## Kiểm soát tính năng

- Mặc định rỗng: `ReactorInner` (trạng thái rỗng khi không bao gồm phần mạng)
- `net` (kèm bật `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, bảng sẵn sàng, nhận gửi dạng stream và tùy chọn mở rộng
- `tcp` (kèm bật `net`, `hio_posix/tcp`, `hio_posix/fs`): bind/listen/connect TCP, nhận được quản lý, gửi băm, `StreamVecHost` và khung xương gửi tệp `send_file_range`
- `udp` (kèm bật `net`, `hio_posix/udp`): nhận gửi datagram, cửa sổ theo lô, ECN, GSO (Linux; macOS là thao tác rỗng tương đương), `UdpBatchHost`
- `uds` (kèm bật `net`, `hio_posix/uds`): bind/connect/listen Unix domain và truyền descriptor `SCM_RIGHTS`

Các mục tiêu không phải Unix không biên dịch module nào, crate vẫn build bình thường, thuận tiện cho kiểm tra cắt lát toàn bộ workspace.

## Bố cục tệp

- `src/lib.rs`: tổ chức module và kiểm soát nền tảng.
- `src/host.rs`: hợp đồng `ReactorHost` và trạng thái dùng chung của `ReactorInner`.
- `src/ready.rs`: bộ đệm `SockReady` (bao gồm trạng thái dò GSO trên Linux và bộ đệm đối tác datagram), giải mã `ReadyEvent` và bảng thế hệ `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, mở/đăng nhận/đóng socket, chờ sẵn sàng và pool bộ đệm được quản lý, truy cập bộ đệm đối tác.
- `src/op.rs`: vòng lặp thử lại sẵn sàng dùng chung cho mọi thao tác socket (bit sẵn sàng → hệ thống gọi → thử lại `EINTR` / dừng `EAGAIN`).
- `src/send_file.rs`: hook `SendFileHost` và `send_file_range`, xác minh khoảng tệp, lùi bit có thể ghi, tích lũy truyền ngắn, xác định cuối tệp và phân loại lỗi đều được gom ở đây.
- `src/tcp.rs`: thao tác stream và hook gửi băm `StreamVecHost`.
- `src/udp.rs`: bảng lô datagram, giải mã ECN, cửa sổ GSO, gửi đã kết nối và hook `UdpBatchHost`.
- `src/uds.rs`: thao tác stream Unix domain.
- `src/net_ext.rs`: tùy chọn socket mở rộng, thăm dò không tiêu thụ và datagram băm.
- `src/uds_pass.rs`: truyền descriptor `SCM_RIGHTS`.
- `tests/unit/ready.rs`: kiểm thử đơn vị cho bộ đệm sẵn sàng và bảng slot thế hệ; `tests/ready.rs`, `tests/udp.rs` và `tests/tcp_vec.rs` bao phủ các đường đi công khai.

## Sử dụng và giao diện

Các ví dụ dưới đây cần bật tính năng `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Mở socket chưa được gán vào vòng lặp, có thể di chuyển xuyên luồng sang nhân đích rồi nhận nuôi.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Tay nắm socket

`UnboundSock` biểu diễn bộ mô tả chưa đăng ký, có thể di chuyển xuyên luồng; `sock_adopt` nhận nuôi trên nhân đích, `sock_from_std_tcp` và `sock_from_std_udp` tiếp quản tay nắm thư viện chuẩn. `Sock<H>` chỉ thuộc về một nhân, `ready` trả về bộ nhớ đệm sẵn sàng đi kèm, `belongs_to` xác minh quyền sở hữu.

### Bảng sẵn sàng

`SockReadyTable` dùng ô phân đoạn và mã đại diện để lưu tay nắm, `ReadyKey` mã hóa phím sự kiện nhân; `SockReady` bộ nhớ đệm bit sẵn sàng đọc/ghi, EOF và bit lỗi, đường nóng đọc trực tiếp tay nắm, không mượn trình điều khiển.

### Gửi tệp

Cần bật tính năng `tcp`. `send_file_range` đưa đoạn tệp vào socket luồng, mỗi khối một lần gọi nhân, tải không đi qua không gian người dùng:

- Xác minh quyền sở hữu tay nắm và kiểm tra đóng đến trước mọi chờ đợi: khi tay nắm không thuộc vòng lặp hiện tại hoặc bộ mô tả đã bị đóng thì báo lỗi trực tiếp.
- Chỉ chấp nhận socket luồng, tay nắm datagram trả về `InvalidInput`.
- Độ dài bằng không trả về `Ok(0)` trước khi kẹp giá trị: `sendfile` diễn giải độ dài bằng không thành gửi đến hết tệp, không thể giao cho nhân, do đó khi dịch chuyển vượt phạm vi nhưng độ dài bằng không cũng không báo lỗi.
- Độ dài được kẹp theo khoảng biểu diễn được còn lại của dịch chuyển có dấu nhân, báo lỗi khi dịch chuyển vượt phạm vi đó, sau khi kẹp giá trị bằng không cũng trả về `Ok(0)`.
- Mỗi vòng kiểm tra trước bit có thể ghi trong bộ nhớ đệm, chỉ chờ khi chưa sẵn sàng ghi, đánh thức giả không đổi lấy một lần gọi nhân tất yếu thất bại.
- Mỗi khối tính từ `off + đã gửi`, độ dài không vượt quá `SendFileHost::TRANSFER_MAX`; mỗi vòng sau khi chờ sẽ phân tích lại bộ mô tả đích, tay nắm đã đóng sẽ không giao bộ mô tả cũ cho nhân.
- Trước tiên cộng dồn lượng tiến bộ của bước hiện tại rồi mới xác định hết tệp: khi gọi thành công nhưng không tiến bộ thì kết thúc theo lượng đã gửi.
- `EINTR` trực tiếp thử lại, `WouldBlock` xóa bit có thể ghi rồi dừng lại đến vòng sau, các lỗi khác truyền lên.
- Đầu cuối chỉ cung cấp `SendFileHost::TRANSFER_MAX` và `send_file_step`: trước là giới hạn đơn khối, sau trả về kết quả gọi nhân và số byte nó đã tiến, ngắt tín hiệu cũng báo nguyên vẹn, phân loại thống nhất do khung hoàn thành.

### Kết nối đầu cuối

`ReactorHost` chỉ mô tả đăng ký, phòng bị sẵn sàng ghi, móc thu hồi và chiến lược nền tảng; `ReactorInner` lưu trữ trạng thái chia sẻ và móc thu hồi yếu. Các đầu cuối thực thi `ReactorHost` xong, thao tác luồng, datagram và miền Unix do crate này tạo sinh đơn thái.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` tạo sinh thực thi chuyển tiếp của `*Driver`, đầu cuối chỉ giữ tay nắm công khai, lệnh hệ thống nền tảng và một số móc; tối ưu bộ mô tả khi nhận nuôi do `ReactorHost::tune_adopted` đảm nhận, mặc định không thay đổi gì. Hợp đồng miền Unix và hệ tệp do `uds_driver_impl!` và `hio_fsblock::fs_driver_impl!` tạo sinh.
