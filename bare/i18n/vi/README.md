# hio_bare

Backend bare-metal và unikernel của hio. Nó thay thế các cuộc gọi hệ điều hành bằng một `BarePlatHook` do mã cấp bo mạch cung cấp: đồng hồ đơn điệu, ngủ dài `wfi` và ngắt giữa các nhân, cùng hai vòng hoàn tất cho thiết bị khối và card mạng. Các khả năng miền như liệt kê volume, lắng nghe gắn kết, bộ nhớ chia sẻ, cô lập tác vụ, bảng điều khiển và tín hiệu được kết nối qua các hook miền có thể cắm vào, không cần nhét tất cả thiết bị vào cùng một giao diện.

Driver chỉ phụ thuộc `core` và `alloc`, có thể biên dịch trực tiếp trên `target_os = "none"`. Việc submit vẫn do thread vòng lặp kiểm soát: runtime lấy trình mô tả từ hàng đợi submit và lập trình thiết bị, sau khi thiết bị hoàn tác thì vòng hoàn tác của móc được điền `BareDoneItem`, móc chỉ thực hiện các thao tác phía ngắt không cấp phát, không khóa chặn. Móc miền thực thi đồng bộ trên lõi sở hữu, có thể giữ khóa cấp board trong thời gian ngắn, nhưng không được chặn hay ngủ.

## Đặc điểm cốt lõi

- Hai vòng submit và hai vòng hoàn tác: yêu cầu thiết bị khối và mạng được xếp hàng riêng, mã cấp board lấy trình mô tả theo hàng, phía ngắt điền hoàn tác theo khóa slot.
- Tăng bảng slot theo nhu cầu: driver không dự trữ slot khi khởi động, dung lượng tăng theo trang từ lần ghi đầu đến giới hạn `sq_cap`, địa chỉ slot ổn định suốt vòng đời của trình mô tả.
- Epoch chống tái sử dụng: khi giải phóng slot, epoch được tăng; sau khi tác vụ bị hủy, hoàn tác đến muộn do epoch không khớp sẽ được tính là hoàn tác cũ, không chạm vào slot đã tái sử dụng.
- Đánh thức không mất mát: mã đánh thức và bộ đếm hoàn tất được nén vào một `AtomicU64`, dùng một lần CAS để nhận thông báo và đẩy thế hệ lên; trước khi ngủ, kiểm tra trong cùng một vùng tới hạn, chờ đợi lâu thì dùng `wfi` cộng với ngắt giữa các nhân.
- Tính năng chính giao: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` đều độc lập; mặc định tắt tất cả, có thể kết hợp tự do để biên dịch cho `aarch64-unknown-none` và `x86_64-unknown-none`.
- Hook lĩnh vực có thể tháo lắp: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` được gắn qua `BareDriver::set_*_hook`; khi thiếu hook, khả năng tương ứng sẽ trả về `Unsupported`, `cap()` cũng sẽ tắt khả năng đó theo.
- Kiểm tra quyền sở hữu handle: handle giám sát mount và giám sát tín hiệu mang định danh sở hữu, khi chuyển cho driver khác sẽ trả về `InvalidInput`, không thao tác nhầm slot không liên quan.
- Không phụ thuộc thư viện chuẩn: lỗi nội bộ driver thực hiện `Display` viết tay và chuyển đổi sang `hio_trait::IoError`, giữ nguyên mã trạng thái gốc của thiết bị; hook miền trả về trực tiếp `IoResult`, giao diện công khai không lộ enum lỗi nội bộ.

## Cổng tính năng

| Tên tính năng   | Mở kèm     | Khả năng bổ sung                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Mặc định rỗng   | Không           | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` và `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Không           | `ShmDriver`, `BareShmRegion`, `BareShmHook` và hằng số căn chỉnh                    |
| `proc`   | Không           | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

`hio_slab` chỉ được đưa vào trong các lát cắt cần bảng slot có thể thu hồi; `shm` và `proc` hoàn toàn do các hook miền đảm nhận, không kéo theo phụ thuộc này.

## Bố cục tệp

| Tệp                     | Nội dung                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Xuất module và giao diện công khai.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` và `BareNullHook` có thể chuyển platform.           |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, hàng đợi descriptor và bảng slot tăng theo nhu cầu. |
| `src/future.rs`          | Task thao tác chờ hoàn tác: trạng thái, kết quả định dài, buffer đọc và buffer ghi.                 |
| `src/error.rs`           | Phân loại lỗi nội bộ và giải mã trạng thái hoàn tác.                                         |
| `src/event_queue.rs`     | Hàng đợi sự kiện dùng chung cho mount, thư mục và console.                                   |
| `src/op.rs`              | Mã thao tác, bit tùy chọn và bit cờ hoàn tác của trình mô tả.                                   |
| `src/fs.rs`              | Thực hiện `FsDriver` và `BareFile`.                                       |
| `src/fs_bulk.rs`         | Thực hiện `FsBulkDirDriver`: thư mục hàng loạt và thông tin volume.                           |
| `src/net.rs`             | Thực hiện `NetDriver`, `BareSock`, `BareUnboundSock` và `BareBufPool`.    |
| `src/watch.rs`           | Thực hiện `WatchDriver`, `BareDirWatch` và hàng đợi sự kiện thư mục.                  |
| `src/mount.rs`           | Thực hiện `MountWatchDriver`, `BareMountWatch` và hàng đợi sự kiện nóng tháo cắm.         |
| `src/shm.rs`             | Thực hiện `ShmDriver` và `BareShmRegion`.                                 |
| `src/proc.rs`            | Thực hiện `ProcSpawnDriver` và truy vấn trạng thái thoát.                               |
| `src/tty.rs`             | Thực hiện `TtyDriver`, `BareRawGuard` và hàng đợi sự kiện console.                  |
| `src/signal.rs`          | Thực hiện `SignalDriver`, `BareSignal` và gửi bitmap ngắt.                   |
| `tests/bare_sim.rs`      | Mô phỏng xác định: tiêm hoàn tác, ngắt liên lõi, timeout và hủy.                         |
| `tests/bare_ext_sim.rs`  | Mô phỏng móc miền: liệt kê volume, mount, trang chia sẻ, tác vụ, console và tín hiệu.             |

## Sử dụng và giao diện

Mã cấp board thực hiện móc trước, rồi giao driver cho thread vòng lặp:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Khung móc cấp board: mỗi phương pháp đọc hoặc điều khiển phần cứng tương ứng.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Đọc bộ định thời cấp board
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Kiểm tra lại epoch đánh thức, rồi wfi hoặc hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Kích ngắt liên lõi
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Di chuyển hoàn tác khối đang chờ vào out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Di chuyển hoàn tác mạng đang chờ vào out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Thread vòng lặp trước tiên đẩy trình mô tả lưu tạm, dùng chúng để lập trình thiết bị, rồi chờ hoàn tác hoặc đánh thức liên lõi.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Lập trình thiết bị khối với item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` nhận `Arc<dyn BarePlatHook>`, mã cấp board có thể giữ handle của cùng một móc để tiêm ngắt, trong khi thread vòng tiếp tục giữ `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: tạo driver và handle đánh thức theo `DriverCfg`, bộ xử lý logic mặc định là zero.
- `with_shared_hook`: tạo driver với móc chia sẻ, tiện cho phía board giữ lối vào ngắt.
- `now_ns`: đọc đồng hồ đơn điệu cấp board, đồng thời thỏa mãn `Clock`.
- `flush_submit`: di chuyển trình mô tả lưu tạm sang hàng đợi submit có thể lấy; `submit_all` là false thì mỗi lần tối đa 32.
- `drain_blk_submit_li` / `drain_net_submit_li`: lấy trình mô tả theo loại thiết bị, trả về số mục đã ghi.
- `submit_wait`: trước tiên gửi yêu cầu, sau đó làm trống hai vòng hoàn tất; nếu không có hoàn tất nào thì vào `wfi` theo thời gian chờ, khi được ngắt giữa các nhân đánh thức thì trả về không.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: bộ đếm slot đang xử lý, hoàn thành cũ, orphan được hoàn thành giải phóng sau khi hủy, descriptor tạm lưu và descriptor chờ lấy.
- `local_wake`: trả về `BareWake` trỏ đến vòng lặp hiện tại.
- `BareQueue` phân biệt hàng đợi gửi của thiết bị khối và mạng; `slot_leak_cnt` báo cáo các slot chưa được trả lại khi driver bị hủy, để kiểm thử cấp bo mạch kiểm tra rò rỉ.

### Platform và topology

- `BarePlatform<H>` thực hiện `Platform`: `probe_topo` trả về `BareTopo` đơn lõi, `new_driver` dùng `H::default()` để xây móc; board cần tham số runtime dùng trực tiếp `BareDriver::new_on`.
- `BareTopo::new` (và `Default`) xây dựng topology hiệu năng đồng nhất đơn nhân, `with_cpu_li` nhận bảng bộ xử lý sẵn có của bo mạch; `pin_current` ghi lại nhân hiện tại, `pin_verify` đối chiếu bản ghi.
- `BareWake` triển khai `RemoteWake`: `wake` tăng mã đánh thức và kích hoạt ngắt giữa các nhân; `wake_from_core` chỉ đặt cờ cần xử lý khi nhân nguồn chính là nhân chủ sở hữu, không kích hoạt ngắt.

### Hệ thống tệp

Bật `fs` thì thực hiện `FsDriver`, loại handle là `BareFile`, `Cap::direct_io` là true.

- Mở, đọc, ghi, đồng bộ, điều chỉnh chiều dài, dự phân bổ, gợi ý truy cập và đóng đều đi qua hàng submit khối, buffer và đường dẫn do task giữ trước khi hoàn tác.
- `file_stat` và `fs_stat` sao chép `FileStat` thiết bị viết về từ buffer kết quả slot; buffer kết quả cố định 128 byte.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` và `fs_sync_dir` chỉ điền trạng thái.
- `fs_read_dir` trả về `Unsupported`: bản ghi thư mục mang tên tệp dài biến đổi, ABI trình mô tả định dài không thể biểu diễn, board cần định dạng bản ghi riêng.

### Mạng

Bật `net` thì thực hiện `NetDriver`.

- `sock_open` gán số socket và đưa trình mô tả điều khiển vào hàng submit mạng, bit tùy chọn xem module `op`; `sock_adopt` chuyển handle chưa bind thành `BareSock` do vòng lặp sở hữu.
- `buf_pool_new` trả về `BareBufPool`, ghi nhận số khối và số byte mỗi khối; từ chối khi số khối hoặc byte mỗi khối bằng zero. `ManagedBuf` là `Vec<u8>`.
- `sock_close` đi qua vòng hoàn tác mạng, hoàn tác xong trả lại handle.

### Giám sát

Bật `watch` thì thực hiện `WatchDriver`.

- `dir_watch_open` lưu đường dẫn và bit lọc, từ chối lọc rỗng; board trên thread vòng lặp sau khi nhận thay đổi thư mục gọi `inject_dir_event`, driver ghim sự kiện và đánh thức task tương ứng.
- Handle giám sát khi hủy sẽ xóa sự kiện và người chờ của nó, không `dir_watch_close` cũng không để sót.
- `dir_watch_next` lấy toàn bộ sự kiện của watcher đó trong một lần gọi; cùng một watcher có thể được nhiều task chờ đồng thời, mỗi lượt chờ được đăng ký độc lập, hủy chỉ xóa phần của chính nó mà không để sót sự kiện.
- `dir_watch_close` idempotent, sự kiện sau khi đóng bị vứt, chờ tiếp trả về `Closed`.
- `proc_wait_exit` và `raw_fd_wait` sử dụng vòng hoàn tất mạng, lần lượt giải mã trạng thái thoát và cờ sẵn sàng; trình xử lý lắng nghe cho descriptor thô là `BareRawHandle`. Khi tiến trình con thoát, bo mạch gửi hoàn tất `PROC_WAIT` vào vòng mạng, không có nhánh truy vấn đồng bộ.

### Móc miền

Các hook miền đều được lưu trong driver dưới dạng `&'static dyn`, gắn bằng `set_*_hook`. Hook chưa gắn khiến lời gọi tương ứng trả về `Unsupported`, `IoDriver::cap()` sẽ xóa bit tương ứng; hằng `CAP` vẫn phản ánh tính năng thời điểm biên dịch. `BareNullHook` là hiện thực rỗng hoàn toàn của hook nền tảng, dùng cho kiểm thử và khởi động cấp bo mạch chưa nối phần cứng.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` và `volume_info` hỗ trợ `FsBulkDirDriver`; `mount_list` cung cấp snapshot ban đầu cho giám sát mount. Bản ghi thư mục do tầng volume chỉ đọc cấp board sản xuất trực tiếp, không qua trình mô tả khối.
- `MountWatchDriver` (`watch`): `mount_watch_open` dùng hook để gieo hạt snapshot khi mở lần đầu; board dùng `inject_mount_event` để báo hotplug, driver cập nhật snapshot và đánh thức toàn bộ task đang chờ, cùng một watcher hỗ trợ nhiều lượt chờ đồng thời. Khi một watcher có quá 8 sự kiện tồn đọng, chúng được gộp thành một `Overflow`, phía gọi nên đọc lại `mount_list`. Handle mang định danh chủ sở hữu, nếu truyền cho driver khác sẽ trả về `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` trả về địa chỉ gốc ánh xạ trực tiếp và handle vật lý từ pool trang vật lý được giữ lại; driver kiểm tra căn chỉnh và độ dài, khi `BareShmRegion` bị hủy thì trả lại hạn mức qua `shm_free`. Căn chỉnh mặc định 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` hỗ trợ tới 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` tiếp nhận vùng đã chuyển giao qua `shm_adopt`, mặc định trả về `Unsupported`.
- `BareProcHook` (`proc`): `spawn` trả về pid và trình xử lý đường ống luồng tiêu chuẩn, `signal` gửi `ProcSignal`; khi tiến trình con thoát, bo mạch gửi hoàn tất `PROC_WAIT` vào vòng mạng, để `proc_wait_exit` giải mã `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` trả về `TtyInfo`, `set_raw` trả về trạng thái raw trước khi chuyển; `BareRawGuard` khôi phục chính xác trạng thái đó khi hủy, có thể lồng an toàn. Board dùng `inject_tty_event` để báo phím bấm, phím hủy hoặc thay đổi kích thước cửa sổ, `tty_next_event` đánh thức toàn bộ task đang chờ, cùng một console hỗ trợ nhiều lượt chờ đồng thời; giới hạn sự kiện mỗi lần là `BARE_TTY_EVENT_MAX`, kiểu sự kiện là `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): trình xử lý ngắt chỉ đặt vị trí trong bitmap nguyên tử, `take_pending` làm trống trên các nhân lặp lại; driver khóa mỗi loại tín hiệu vào trình lắng nghe đã yêu cầu và đánh thức tác vụ, các tín hiệu lặp lại sẽ được gộp lại. `inject_signal` cho phép luồng lặp gửi trực tiếp. Trình xử lý lắng nghe cũng kiểm tra chủ sở hữu, trình xử lý bên ngoài trả về `InvalidInput`.

## ABI trình mô tả

`BareSubmitItem` là trình mô tả 12 trường `#[repr(C)]` (gồm trường `_pad` điền hiển thị), `slot_key` bằng zero nghĩa là chỉ điều khiển, không thu hoàn tác. Module `op` cho mã thao tác ổn định:

- Thao tác tệp 1 đến 16, thao tác mạng 32 và 33, thao tác giám sát 48 và 49.
- `flag` mang tùy chọn mở, mức đồng bộ, gợi ý truy cập hoặc hướng sẵn sàng; `handle` là handle tệp, socket, giám sát hay tiến trình; `off` cùng `arg0`, `arg1` mang độ lệch và vô hướng thêm; `addr` và `len` mô tả đầu vào, `out_addr` và `out_len` mô tả đầu ra định dài.

`BareDoneItem` là bản ghi 16 byte `#[repr(C)]`: `slot_key` trỏ về slot, `res` là số byte, handle hay trạng thái âm, `flag` là cờ sẵn sàng hay cờ thoát. Trạng thái âm ánh xạ sang `IoError`, mã gốc được giữ.
