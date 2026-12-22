# hio_linux_sys

Nền tảng nguyên thủ hệ thống riêng Linux của runtime hio, được dùng chung bởi backend hoàn thành `io_uring` và backend sẵn sàng `epoll`: phát hiện topology, đồng hồ đơn điệu, TLS nhân, quét thư mục hàng loạt, phái sinh tiến trình, bộ nhớ chia sẻ ẩn danh, động cơ tín hiệu, cũng như giám sát tệp và tiến trình dựa trên `inotify` và `pidfd`.

Hai backend Linux có cơ chế hoàn thành khác nhau, nhưng các lệnh gọi hệ thống bên dưới gần như giống hệt. Tập trung các nguyên thủ này vào một chỗ, backend chỉ giữ lại vòng lặp sự kiện và ràng buộc hợp đồng, sự khác biệt giữa các nhân được biểu diễn bằng `cfg` và cổng kiểm soát tính năng.

## Đặc điểm cốt lõi

- Đọc topology một lần duy nhất: `probe_cpu_li` chỉ đọc mask độ ưu tiên mà nhân báo cáo và thuộc tính sysfs, giới hạn cpuset của container và `taskset` tự động có hiệu lực; phân tích đồng thời nhân lớn/nhỏ, nút NUMA và nhóm SMT cùng nhân, `LinuxTopo` và `LinuxClock` trực tiếp triển khai `Topology` và `Clock`.
- Tách biệt gắn nhân và đồng hồ: `pin_current` đặt mask độ ưu tiên và chính sách bộ nhớ, `confine_current` giới hạn thread trên một nhóm CPU và giữ linh hoạt lập lịch, `pin_verify` kiểm tra lại thread hiện tại có chỉ gắn với CPU đích không, `mono_now_ns` đọc nanô-giây của `CLOCK_MONOTONIC`.
- Ánh xạ nguyên vẹn TLS của nhân tới ABI của nhân: `TlsCryptoInfo` và ba cấu trúc khóa bản ghi được bố trí từng byte theo `linux/tls.h`; kích thước, căn lề và độ lệch được kiểm tra bằng các khẳng định tại thời điểm biên dịch, các byte khóa được xóa bằng ghi volatile khi hủy cấu trúc. `probe_kernel_tls` lưu kết quả thăm dò một lần trong tiến trình; `install_ktls_stream` từ chối handle không phải dạng luồng rồi chuyển giao cho `install_ktls_key`, sau khi thành công cố gắng bật `TLS_TX_ZEROCOPY` (nhân `TLS_TX_ZEROCOPY_RO`, 5.19+) và `TLS_RX_EXPECT_NO_PAD` (6.0+); việc nhân cũ từ chối không ảnh hưởng đến quá trình cài đặt.
- Động cơ tín hiệu cấp tiến trình: trình xử lý `sigaction` chỉ tăng bộ đếm thế hệ không khóa và viết vào mô tả đánh thức đã đăng ký; `LinuxSignalState` chốt giao hàng theo thế hệ vào bit chờ xử lý, cài đặt `0 -> 1` và khôi phục `1 -> 0` chia sẻ một thao tác xử lý tiến trình.
- Quét thư mục một lượt: `read_dir_bulk` lặp `getdents64` trên một descriptor thư mục, mỗi mục được bổ sung siêu dữ liệu bằng `statx` trên cùng descriptor; nhân cũ chuyển về dùng `fstatat`; bộ đệm theo lô được tái sử dụng cục bộ theo luồng, chỉ cấp phát và xóa về không ở lần đầu. `volume_info` xác định dung lượng và việc gộp chữ hoa/thường bằng `statfs` và `FS_IOC_GETFLAGS`.
- Phái sinh tiến trình không xung đột: tìm kiếm đường dẫn, hợp nhất môi trường, mã hóa tham số, kiểm tra mô tả kế thừa và đấu nối luồng chuẩn đều hoàn tất trước `fork`; tiến trình con chỉ dùng lệnh gọi hệ thống an toàn tín hiệu bất đồng bộ, thất bại `execve` được trả về qua ống dẫn lỗi close-on-exec và thu hồi tiến trình con.
- Bộ nhớ chia sẻ ẩn danh được niêm phong: `shm_create` cấp phát bằng `memfd_create` và niêm phong bằng `F_SEAL_SHRINK`, tránh xung đột đặt tên `/dev/shm` và rác để lại khi sập; `shm_from_raw` kiểm tra tính hợp lệ của mô tả trước khi tiếp quản quyền sở hữu.
- Nghe đơn descriptor: `LinuxDirWatch` chỉ giữ một descriptor `inotify` không chặn và một ID watch của kernel, tên sự kiện được phân tích theo byte gốc; `open_pidfd` và `reap_pidfd` dùng `pidfd` để chờ tiến trình con thoát, kernel cũ sẽ fallback về `waitpid`. Nhiều lần chờ trên cùng một handle đều được đăng ký riêng biệt, hủy chỉ xóa đăng ký lần này; khi việc chuyển giao quyền bỏ phiếu thăm dò chưa hoàn tất, token đăng ký sẽ được chuyển cho người chờ sống sót tiếp theo.

## Cổng kiểm soát tính năng

| Tên tính năng | Kích hoạt kèm theo | Năng lực mới                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Đặc tính trống mặc định | Không có              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) và mô-đun `topo` (cấu trúc liên kết, ràng buộc lõi, `parse_cpu_list`, đồng hồ đơn điệu) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Không có               | Mô-đun `ktls`: `SOL_TLS`, `TCP_ULP`, các hằng số `TLS_*`, cấu trúc khóa bản ghi, `probe_kernel_tls`, `install_ktls_stream` và `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` và `POSIX_SUPPORTED` được tái xuất khẩu                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Mục tiêu không phải Linux không biên dịch bất kỳ mô-đun nào, crate vẫn có thể xây dựng bình thường, thuận tiện cho việc kiểm tra cắt lát toàn bộ workspace.

## Bố cục tệp

- `src/lib.rs`: Tổ chức module và cổng kiểm soát tính năng.
- `src/topo.rs`: mặt nạ ái lực, phân tích nhân lớn/nhỏ và NUMA từ sysfs, ràng buộc lõi, `parse_cpu_list` không cấp phát trong một lượt, CPU hiện tại, `LinuxTopo`, `LinuxClock` và `mono_now_ns`.
- `src/eventfd.rs`: Tạo và xả bộ đếm đánh thức dùng chung giữa hai backend Linux.
- `src/volume.rs`: Hình học khối volume và phát hiện gập hoa văn, dùng chung cho quét thư mục hàng loạt và ảnh chụp lắp đặt.
- `src/ktls.rs`: các hằng số TLS của nhân, cấu trúc khóa bản ghi, `probe_kernel_tls`, `install_ktls_stream` và `install_ktls_key` (đặc tính `ktls`).
- `src/signal.rs`: Trình xử lý `sigaction`, slot mô tả đánh thức, sổ đăng ký cấp tiến trình và tay nắm tín hiệu (tính năng `signal`).
- `src/fs_bulk.rs`: Quét hàng loạt `getdents64` và siêu dữ liệu `statx` (tính năng `fs`).
- `src/proc.rs`: Phái sinh `fork`/`execve` không xung đột, danh sách trắng mô tả và giao tín hiệu (tính năng `proc`).
- `src/shm.rs`: Cấp phát, nhập và ánh xạ bộ nhớ chia sẻ niêm phong `memfd` (tính năng `shm`).
- `src/watch.rs`: giám sát thư mục bằng `inotify`, chờ tiến trình thoát bằng `pidfd` và mặt nạ thăm dò bộ mô tả thô (tính năng `watch`); `drive_dir_watch`, `wait_proc_exit` và `wait_raw_fd` thu gom những khác biệt còn sót lại trong quy trình chờ giữa hai backend Linux。
- `src/mount.rs`: ảnh chụp `/proc/self/mountinfo`, so sánh chênh lệch đã sắp xếp và lắng nghe gắn kết bằng `LinuxMountWatch` (đặc tính `watch`).

## Sử dụng và giao diện

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Chỉ trả về nhân logic mà mask độ ưu tiên nhân cho phép, cpuset container và taskset tự động có hiệu lực.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Gắn thread hiện tại và đọc lại để kiểm tra.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Đồng hồ nanô-giây đơn điệu, điểm gốc tùy ý, chỉ so được với đọc của cùng đồng hồ.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topology và đồng hồ

`probe_cpu_li` trả về các nhân logic được phép; `LinuxTopo` và `LinuxClock` lần lượt triển khai `Topology` và `Clock`. `pin_current` gắn thread, `confine_current` giới hạn thread trên một nhóm nhân và giữ linh hoạt lập lịch, `pin_verify` đọc lại kiểm tra.

### TLS nhân

`TlsCryptoInfo` và các khóa bản ghi gửi/nhận được bố trí theo `linux/tls.h`, `probe_kernel_tls` lưu kết quả thăm dò một lần, `install_ktls_stream` trước tiên kiểm tra handle dạng luồng, sau đó `install_ktls_key` cài đặt khóa trên socket.

### Giám sát thư mục và tiến trình

`LinuxDirWatch::open` tạo listener `inotify`, `drain_event_li` phân tích sự kiện theo byte gốc; `open_pidfd` và `reap_pidfd` chờ tiến trình con thoát, kernel cũ sẽ fallback về `waitpid`. Khi handle đang thăm dò descriptor chung bị đóng, nó sẽ nhận được tín hiệu đánh thức và trả về trạng thái đã đóng; việc hủy đăng ký listener của kernel diễn ra trước bất kỳ callback đánh thức nào, việc mở lại listener cho cùng một đường dẫn trong callback vẫn giữ nguyên hiệu lực.

### Bộ nhớ chia sẻ

`shm_create` cấp phát bằng `memfd_create` và niêm phong bằng `F_SEAL_SHRINK`, `shm_from_raw` kiểm tra tính hợp lệ trước khi tiếp quản mô tả.
