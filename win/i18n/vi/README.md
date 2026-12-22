[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Back-end Windows của thời gian chạy hio, hướng đến chuỗi công cụ MSVC, được triển khai trực tiếp dựa trên cổng hoàn tất và `IoRing` của Windows 11, cung cấp cho vòng luồng thực thi đơn lõi các nguyên thủy về cấu trúc nhóm bộ xử lý, đánh thức đa luồng, TCP, UDP, socket miền Unix và tệp.

Cổng hoàn tất của Windows không phân biệt loại sự kiện, một lần chờ có thể thu nhận đồng thời nhiều bản ghi hoàn tất. `hio_win` tạo một cổng riêng với độ song song bằng 1 cho mỗi vòng luồng, thu gọn việc gửi, thu nhận và đánh thức vào cùng một luồng; khi số bộ xử lý logic vượt quá 64, affinity được mã hóa theo nhóm bộ xử lý. Giao thức tệp trên Windows 11 tập hợp các sự kiện hoàn tất của `IoRing` vào cùng một cổng thông qua `NtAssociateWaitCompletionPacket`, các lõi cũ và hoạt động không được hỗ trợ hoàn về Overlapped.

## Đặc điểm cốt lõi

- Nhóm đa bộ xử lý: `WinTopo` đọc lõi bộ xử lý, nút NUMA và affinity nhóm thông qua `GetLogicalProcessorInformationEx`, đồng thời dùng `GetProcessGroupAffinity` để lọc các bộ xử lý không khả dụng cho tiến trình; mã định danh CPU được mã hóa thành `số nhóm << 6 | bit trong nhóm`, khi đặt thì gọi `SetThreadGroupAffinity`.
- Khe hoàn tất không phân bổ: mỗi hoạt động đang xử lý chiếm một khe 64 byte được căn chỉnh theo dòng bộ nhớ đệm, 32 byte đầu đúng bằng `OVERLAPPED` 64 bit, địa chỉ do lõi trả về chính là địa chỉ khe; bộ nhớ đệm địa chỉ cơ sở trang 4KB phân giải địa chỉ về khe, địa chỉ ngoại lai hoặc đã quá hạn bị loại bỏ trực tiếp mà không giải tham chiếu. Một lần `GetQueuedCompletionStatusEx` thu nhận tối đa 256 bản ghi.
- Đánh thức không gọi hệ: `WinWake` dùng cờ chia sẻ ba trạng thái chạy, đã thông báo, rảnh để phối hợp giữa bên gửi và vòng luồng đích; khi vòng luồng đích đang chạy hoặc đã có thông báo chờ xử lý thì chỉ thay đổi cờ nguyên tử, chỉ khi đích đã vào trạng thái rảnh mới dùng `PostQueuedCompletionStatus` để gửi bản ghi đánh thức.
- Phân giải mở rộng theo kiểu chậm: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` đều tra cứu một lần theo nhóm địa chỉ trong mỗi vòng luồng và lưu kết quả vào bộ nhớ đệm, ngay cả khi thất bại cũng lưu. Khi khởi tạo, dùng `XP1_IFS_HANDLES` để thăm dò từng nhóm địa chỉ, khi được hỗ trợ thì đặt `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` và `FILE_SKIP_SET_EVENT_ON_HANDLE`, hoàn tất đồng bộ không còn gửi bản ghi.
- Nhận được quản lý: `tcp_recv_managed` trước tiên dùng `WSARecv` với số byte bằng 0 để chờ trạng thái có thể đọc, không chiếm bộ đệm; sau đó dùng `FIONREAD` để đọc số byte có thể đọc, dựa theo gợi ý mượn lớp kích thước gần nhất, rồi đọc vào một lần.
- Tách đoạn và gộp UDP: `UDP_SEND_MSG_SIZE` cung cấp tách đoạn ở phía gửi (USO), tối đa 512 đoạn trong một lần, giới hạn tải IPv4 là 65507 byte, IPv6 là 65487 byte; `UDP_RECV_MAX_COALESCED_SIZE` bật gộp ở phía nhận (URO), `UDP_COALESCED_INFO` và lớp lưu lượng được giải mã từ bộ đệm điều khiển `WSAMSG` theo kiểm tra biên giới. Khi nhận nuôi socket, dùng `SIO_UDP_CONNRESET` để tắt báo lỗi ICMP về cổng không thể đến được.
- Socket miền Unix: socket luồng `AF_UNIX` từ Windows 10 trở đi, đường dẫn được mã hóa theo UTF-8 và kết thúc bằng NUL, từ chối đường dẫn rỗng, tên trừu tượng, NUL bên trong và đường dẫn quá dài; client trước khi kết nối trước hết gắn địa chỉ rỗng ba byte. Khi gặp `WSAEADDRINUSE`, chỉ xóa tệp socket cũ nào vẫn là điểm phân giải lại và kết nối thăm dò trả về `WSAECONNREFUSED`.
- Nguyên thủy tệp và thư mục: `IoRing` của Windows 11 đảm nhận đọc/ghi định vị và làm mới, ghi thêm, thao tác siêu dữ liệu và lõi cũ đi theo Overlapped; các gọi bị chặn như mở vượt thời hạn, chỉnh độ dài, liệt kê thư mục được giao cho `FsOffload` đơn luồng khởi động ở lần sử dụng đầu tiên. `TransmitFile` đưa đoạn tệp vào socket, giới hạn một lần là 0x7FFF_FFFE byte.

## Kiểm soát tính năng

| Tên tính năng | Bật kèm | Khả năng mới |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Tính năng rỗng mặc định | Không | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Không | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, triển khai `NetDriver` |
| `tcp` | `net` | Triển khai `TcpDriver`, lập kết nối bằng `AcceptEx`/`ConnectEx`, thu phát vector, nhận gói được quản lý |
| `udp` | `net` | Triển khai `UdpDriver`, thu phát theo lô 64 gói, USO/URO, ECN |
| `uds` | `net` | Triển khai `UdsDriver`, mã hóa đường dẫn `AF_UNIX` và thu hồi đường dẫn cũ |
| `fs` | Không | `WinFile`, `IoRingSummary`, triển khai `FsDriver`, thăm dò `IoRing` và `FsOffload` |
| `signal` | Không | `WinSignal`, triển khai `SignalDriver`, `simulate_ctrl_event` |

Khi bật đồng thời `fs` và `tcp`, `WinDriver` triển khai thêm `SendFileDriver`, và cung cấp `send_file_handle` cùng `send_file_raw`, dùng `TransmitFile` để hoàn thành việc truyền tệp vào socket.

## Cấu trúc tệp

- `src/lib.rs`: tổ chức mô-đun, kiểm soát tính năng và xuất khẩu công khai tại gốc crate.
- `src/error.rs`: `WinError` và phép chuyển đổi sang `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, bảng khe, bộ nhớ đệm địa chỉ trang và thu nhận cổng hoàn tất.
- `src/topo.rs`: `WinTopo`, thăm dò nhóm bộ xử lý và NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: cờ tỉnh ba trạng thái và đánh thức bằng `PostQueuedCompletionStatus`, triển khai `WinWake`.
- `src/ioring.rs`: tải động `IoRing`, `IoRingBridge`, `IoRingSummary` và liên kết với gói hoàn tất chờ.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, bộ nhớ đệm mở rộng Winsock và mã hóa địa chỉ.
- `src/tcp.rs`: triển khai `TcpDriver`, `AcceptEx`/`ConnectEx`, thu phát vector, nhận gói được quản lý và `TransmitFile`.
- `src/udp.rs`: triển khai `UdpDriver`, thu phát theo lô, tin nhắn điều khiển USO/URO và hoàn về theo từng gói.
- `src/uds.rs`: triển khai `UdsDriver`, mã hóa địa chỉ cục bộ và thu hồi đường dẫn cũ.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` và nguyên thủy tệp Overlapped.
- `src/signal.rs`: đăng ký sự kiện bảng điều khiển và `WinSignal`.
- `examples/wake_cancel.rs`: minh họa đánh thức đa luồng, xả phụ trợ, gửi tạm trữ và thu hồi khi rảnh.

## Sử dụng và giao diện

Ví dụ hoàn chỉnh có thể chạy sau đây tương ứng với `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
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

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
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

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### Trình điều khiển cơ sở và đánh thức đa luồng

- `WinPlatform` triển khai `Platform`, `probe_topo` trả về `WinTopo`, `new_driver` tạo `Rc<WinDriver>` được gắn với luồng hiện tại và `WinWake` có thể truyền qua các luồng; `WinDriver::new` tương đương có thể dùng.
- `WinDriver` triển khai `IoDriver`: `flush_submit` trước tiên xả các nguồn phụ trợ và gửi tín hiệu, khi bật `fs` thì tiếp tục làm mới hàng đợi vòng; `submit_wait(None)` chờ đến khi hoàn tất, đánh thức hoặc có tín hiệu, `Some(d)` giới hạn thời lượng chờ, thời lượng bằng 0 chỉ thực hiện một lần thu nhận không chặn; `reclaim_idle` thu hồi các trang khe rảnh, tải mồ côi và móc yếu đã quá hạn; ngoài ra còn cung cấp `has_dirty_reclaim`, `raw_poll_handle` và `local_wake`.
- `WinDriver` đi kèm sẵn `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` và `nop_with_buf`; sau khi bật `net` cung cấp `wsa_ext_query_cnt`.
- `AuxDrain::drain` trả về số mục đã xử lý trong vòng này. `submit_wait` xả một lần các nguồn đã đăng ký trước khi vào lõi và sau khi trả về, vì vậy các mục do luồng lõi đẩy vào không cần chờ bộ định thời, các mục do luồng khác đẩy vào đến cùng với đánh thức.
- `WinWake` triển khai `RemoteWake`, `wake` có thể được gọi từ bất kỳ luồng nào. Sau khi tắt handle, gọi trở thành thao tác trống; khi vòng luồng đích đang chạy hoặc đã có thông báo chờ xử lý thì chỉ thay đổi cờ chia sẻ, chỉ khi đích rảnh mới gửi bản ghi đánh thức. `post_cnt` thống kê số lần gửi thực sự vào lõi.

### Thăm dò cấu trúc mạng và đồng hồ

- `WinTopo` triển khai `Topology`, đọc lõi bộ xử lý, nút NUMA và nhóm bộ xử lý, lọc theo nhóm khả dụng của tiến trình, và sắp xếp `allowed_cpu_li` theo nút, lõi vật lý, số thứ tự. `pin_current` dùng affinity nhóm để gắn luồng hiện tại, `pin_verify` đọc lại số nhóm và kiểm tra mặt nạ.
- `WinClock` triển khai `Clock`, `now_ns` và `mono_now_ns` đều đọc bộ đếm hiệu năng; tần số chỉ được đọc và lưu vào bộ nhớ đệm ở lần tra cứu đầu tiên, phép quy đổi dùng giá trị trung gian 128 bit để tránh tràn.
- Mô-đun `platform` chỉ tồn tại trong các bản xây dựng Windows, `IS_NATIVE` luôn đúng.

### Socket và bộ đệm chung

Cần bật tính năng `net`.

- `UnboundSock` đóng gói trình mô tả chưa thuộc về vòng luồng nào, triển khai `AsRawSocket` và `AsSocket`, có thể dùng `domain`, `sock_type` để xem nhóm giao thức và kiểu, đồng thời có thể di chuyển qua các luồng theo giá trị.
- `WinSock` là socket đã được vòng luồng nhận nuôi, cung cấp `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` và `is_bound`, triển khai `AsRawSocket`; sau khi bật `tcp` còn triển khai thêm `AsKtlsFd`. Khi hủy đối tượng, trước tiên hủy toàn bộ hoạt động đang xử lý của handle này, rồi mới đóng trình mô tả.
- `WinBufPool` cung cấp `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` và `mapped_byte_cnt`; `WinManagedBuf` cung cấp `len`, `cap`, `is_empty`, `class`, `as_slice`, và triển khai `Deref<[u8]>` và `AsRef<[u8]>`.
- `WinDriver` triển khai `NetDriver`, cung cấp `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` và `sock_close`. Tất cả socket được mở theo kiểu chồng lấp, không kế thừa và đặt thành không chặn; khi nhận nuôi thì gắn vào cổng của vòng luồng này, và theo `SockCfg` áp dụng việc tái sử dụng địa chỉ, `TCP_NODELAY`, bộ đệm thu phát và `IPV6_V6ONLY`.

### Truyền TCP

- Sau khi bật tính năng `tcp`, `WinDriver` triển khai `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` và `tcp_shutdown`.
- `tcp_accept_unbound` dùng `AcceptEx` để nhận, trình mô tả mới được mở ở ngoài cổng, có thể chuyển đến lõi khác trước rồi mới nhận nuôi; `tcp_connect` và `tcp_connect_with` dùng `ConnectEx` để lập kết nối, cái sau gửi gói đầu cùng với cú bắt tay.
- Thu phát vector giới hạn trong 16 `WSABUF` nội tuyến, vượt quá thì chuyển sang nhớ đệm heap; `tcp_send_zc` giống như `tcp_send`, việc gửi chồng lấp bản thân không còn sao chép bộ đệm của bên gọi.
- `tcp_recv_managed` dùng `WSARecv` với số byte bằng 0 để chờ trạng thái có thể đọc, sau khi đọc `FIONREAD` thì mượn khối trong bộ theo gợi ý với kích thước nhỏ nhất; khi dữ liệu bị người đọc khác lấy đi thì hoàn trả khối và chờ lại.
- Khi bật đồng thời `fs` và `tcp`, `WinDriver::send_file_handle` và `SendFileDriver::send_file_raw` dùng `TransmitFile` để vận chuyển theo khối, giới hạn một khối là 0x7FFF_FFFE byte; khi tệp kết thúc sớm thì trả về số byte đã gửi.

### Xử lý theo lô và tách đoạn UDP

Cần bật tính năng `udp`.

- `WinDriver` triển khai `UdpDriver`, bao gồm cấu hình đồng bộ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), thu phát một gói và theo lô không đồng bộ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) và đường nhanh không chặn (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Giới hạn một lô là 64 datagram, gửi tách đoạn tối đa 512 đoạn. `gso_max_seg` đọc `UDP_SEND_MSG_SIZE` để xác định nhà cung cấp có hỗ trợ USO hay không, khi hỗ trợ thì trả về toàn bộ ngân sách tải, nếu không thì trả về 1; lỗi không hỗ trợ tách đoạn hoặc vượt giới hạn tự động hoàn về gửi theo từng gói.
- `set_gro` dùng `UDP_RECV_MAX_COALESCED_SIZE` để bật/tắt việc gộp ở phía nhận; nhà cung cấp không khả dụng bỏ qua cấu hình này. Bộ đệm điều khiển của tin nhắn nhận được kiểm tra từng mục theo độ dài và độ lệch, khi bị cắt ngắn hoặc hư hỏng thì dừng giải mã.
- `set_tos_ecn` ghi `IP_TOS` cho IPv4, ghi `IPV6_TCLASS` cho IPv6; phía nhận lấy hai bit thấp từ lớp lưu lượng do `IP_RECVTOS` hoặc `IPV6_RECVTCLASS` gắn kèm làm điểm mã ECN.
- Socket datagram khi nhận nuôi dùng `SIO_UDP_CONNRESET = FALSE` để ngăn lỗi ICMP về cổng không thể đến được biểu hiện thành `WSAECONNRESET` trong các lần nhận sau; đồng thời bật `IP_RECVTOS`, với IPv6 còn bật thêm `IPV6_RECVTCLASS` và `IP_RECVTOS`.

### Socket miền Unix

Cần bật tính năng `uds`.

- `WinDriver` triển khai `UdsDriver`, cung cấp `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` và `uds_shutdown`.
- Đường dẫn phải là đường dẫn hệ tệp có thể mã hóa thành UTF-8; đường dẫn rỗng, tên trừu tượng có byte đầu là NUL, NUL bên trong, cũng như độ dài không lọt vào `sun_path` kể cả NUL kết thúc đều bị từ chối.
- Windows yêu cầu socket đích của `ConnectEx` trước hết phải có địa chỉ cục bộ, vì vậy client trước tiên gắn địa chỉ rỗng ba byte; `AcceptEx` mỗi lần nhận dự trữ đầy đủ bộ nhớ chứa địa chỉ hai phía và phần dư theo yêu cầu của tài liệu.
- Khi `uds_bind` gặp `WSAEADDRINUSE`, sẽ kiểm tra mục đó: chỉ tệp socket nào vẫn là điểm phân giải lại và kết nối thăm dò trả về `WSAECONNREFUSED` mới bị xóa rồi thử lại; người lắng nghe đang hoạt động, tệp thông thường, thư mục và liên kết tượng trưng giữ nguyên.

### Thao tác tệp và gửi không sao chép

Cần bật tính năng `fs`.

- `WinFile` triển khai `AsRawHandle` và `Debug`. Handle được lưu dưới dạng `Rc<OwnedHandle>`, mỗi hoạt động đang xử lý giữ bản sao riêng của mình, sau khi hủy future và bỏ giá trị vẫn do người giữ cuối cùng đóng.
- `WinDriver` triển khai `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, cũng như `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` và `file_write_at` khi có sẵn thì gửi vào `IoRing`, việc ghi thêm và handle tệp không được hỗ trợ chuyển sang Overlapped; `file_sync` ưu tiên dùng làm mới vòng, thất bại thì giao cho `FsOffload`; `file_set_len` và `file_alloc` hoàn thành bằng `FileEndOfFileInfo` và `FileAllocationInfo` của `SetFileInformationByHandle`, cái sau chỉ mở rộng phần dự trữ chứ không thu nhỏ; `file_advise` không thay đổi dữ liệu, trực tiếp trả về thành công.
- `overlapped_read_at` và `overlapped_write_at` bắt buộc đi theo đường cổng hoàn tất, thuận tiện để ghim nhánh hoàn về vào lõi hỗ trợ vòng để kiểm chứng. `fs_offload_pending_cnt` và `fs_offload_orphan_cnt` quan sát các tác vụ chưa hoàn tất và đã hủy nhưng chưa thu nhận.
- `FsOffload` khởi động ở lần gọi tệp bị chặn đầu tiên, đơn luồng thực hiện mở, đồng bộ, chỉnh độ dài, phân bổ trước, thao tác siêu dữ liệu và thư mục; tác vụ được gửi qua kênh, kết quả hoàn tất cùng một lần đánh thức trả về vòng luồng, khi vòng luồng thoát thì trước hết đóng kênh rồi mới chờ luồng kết thúc.
- `ioring_info` trả về `Option<IoRingSummary>`, trong đó `version`, `sq_size`, `cq_size` cũng như `can_read`, `can_write`, `can_flush`, `can_cancel` mô tả vòng hiện tại; `ioring_sentinel_cnt` và `ioring_cqe_cnt` thống kê bản ghi đánh thức và các mục hoàn tất. Khi vòng không khả dụng, tất cả hoạt động giữ nguyên hoàn về Overlapped.

### Tín hiệu bảng điều khiển

Cần bật tính năng `signal`.

- `WinSignal` là handle đăng ký sự kiện bảng điều khiển, `WinDriver` triển khai `SignalDriver`: `signal_supported` trả về `SignalSet::SHUTDOWN`, bao phủ ngắt, thoát, đóng, hủy đăng ký và kết thúc (`CTRL_CLOSE_EVENT` được ánh xạ thành `SignalKind::Close`, `SignalKind::Hangup` chỉ do Unix cung cấp, tại đây trả về không hỗ trợ); `signal_open` kiểm tra tập yêu cầu, `signal_next` chờ lần gửi tiếp theo. Handle chỉ tham chiếu yếu đến vòng luồng sở hữu, sau khi vòng luồng bị hủy thì gọi trả về lỗi; việc dùng handle này qua trình điều khiển của vòng luồng khác sẽ bị từ chối, `signal_close` giải phóng đăng ký theo kiểu idempotent. Trước khi mở handle mới, trước hết thu nhận các bản ghi lịch sử, sự kiện không được tái phát lên nó.

### Xây dựng đa nền tảng phi Windows

Với mục tiêu phi Windows, không biên dịch các mô-đun trình điều khiển, mạng, tệp và tín hiệu, chỉ xuất khẩu `WinError` và `From<WinError> for io::Error`, mô-đun `platform` cũng không tồn tại. Không gian làm việc cấp trên vì thế có thể hoàn thành việc biên dịch và kiểm tra đa nền tảng trong các môi trường như Linux, macOS.
