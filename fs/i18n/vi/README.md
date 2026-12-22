# hio_fs

Lớp hệ thống tập tin bất đồng bộ của hio.

Với một lần mở, một cặp truyền định điểm và một nhóm thao tác tự do, nó bao phủ toàn bộ yêu cầu của engine lưu trữ đối với đĩa: đọc/ghi theo offset, ba mức persistence, dự phòng không gian, gợi ý bộ đệm, tạo thư mục, đổi tên và liệt kê.

Toàn bộ giao diện không có bất kỳ biên dịch điều kiện hệ điều hành nào; cùng một lời gọi có thể dẫn động mô phỏng trong bộ nhớ, cũng có thể dẫn động các backend kqueue, io_uring và IOCP.

Tuỳ chọn mở được ràng buộc với một driver cụ thể và trực tiếp trả về `File`. `File` thực hiện các trait cho thuê mượn định điểm, các hàm tiện ích chung không cần chỉ định cụ thể loại driver.

`DirectBufWriter` ghép các lát có độ dài bất kỳ thành sector hoàn chỉnh, ghi vào tệp mở theo cách không bộ đệm. `FileBufReader` và `FileBufWriter` mỗi lần chỉ mượn một khối từ pool bộ đệm; khi handle tạm dừng sử dụng sẽ không còn chiếm bộ đệm.

`send_file` chỉ khởi phát truyền dẫn kernel khi tệp và socket cùng thuộc một driver; `send_file_fallback` cung cấp chuyển tiếp dạng pool cho các backend không có sendfile.

Mọi tham số đường dẫn đều có vòng đời độc lập. Đường dẫn cục bộ vòng đời ngắn có thể truyền thẳng vào bất kỳ thao tác nào, không cần kéo dài thời gian mượn driver.

Mặc định bật `std`, cung cấp giao diện tiện ích `Path`/`OsString` và chuyển đổi hai chiều với `std::io::Error`; khi tắt, biên dịch với `no_std + alloc`, đường dẫn truyền qua `PathArg`. `ext` bật metadata mở rộng, khóa dải, I/O phân tán/tập trung và thao tác liên kết; `watch` bật `FileWatch`, cả hai đều yêu cầu `std`.

## Đánh giá hiệu năng

${ ./bench.md }

## Đặc điểm cốt lõi

- Driver chính là ngữ cảnh: `OpenOpt::new(driver)` ghi nhớ driver, `open` trực tiếp trả về `File`; `File` đồng thời thực hiện `AsyncReadAtRent`, `AsyncWriteAtRent` và `AsDriverFile`; đọc theo offset không đẩy con trỏ, nhiều reader có thể dùng chung một handle.
- Ba mức đồng bộ: `sync_data` chỉ flush dữ liệu, `sync_barrier` đưa cả metadata xuống đĩa, `sync_all` đến sau bộ đệm ghi của thiết bị (trên macOS tương đương `F_FULLFSYNC`).
- Tự động ghép sector: `DirectBufWriter` nội bộ giữ một buffer căn chỉnh sector, khi viết đầy một sector thì ngay lập tức ghi xuống đĩa; khi `flush` sẽ bổ sung khối cuối theo `FlushMode` — điền zero, hoặc đọc lại sector gốc để giữ các byte phía sau. Đường nóng không có phân bổ heap.
- Đọc/ghi theo dòng dùng pool: `FileBufReader` và `FileBufWriter` mượn khối từ [BufPool](https://docs.rs/hio_buf) theo nhu cầu, trả ngay khi xả xong, cụ nhàn rỗi không chiếm bộ nhớ.
- Zero-copy không phụ thuộc chéo: `send_file` chỉ ràng buộc `SendFileDriver`, `AsDriverFile` và `AsDriverSock`; trước tiên xác minh tệp và socket cùng một driver, rồi giao cho backend kích hoạt `sendfile`, `SPLICE` hoặc `TransmitFile`; gói này do đó không phụ thuộc bất kỳ gói giao thức mạng nào.
- Quyền sở hữu tuyến tính của handle: `close` tiêu thụ handle và chờ driver đóng bất đồng bộ; phân hủy thì qua `file_drop` giải phóng handle đồng bộ trên thread gọi, không phân bổ, cũng không phụ thuộc trình thực thi.

## Bố cục tập tin

- `src/error.rs`: các nhánh `Io`, `InvalidSectorSize`, `DriverMismatch` của `FsError`, alias `Result` và chuyển đổi sang `std::io::Error`.
- `src/opt.rs`: builder chuỗi `OpenOpt`, bao phủ đọc/ghi, tạo, tạo độc quyền, cắt ngắn, thêm, ghi trực tiếp, không bộ đệm và bit quyền.
- `src/file.rs`: mở `File`, truyền định điểm, đọc bổ sung và ghi xả, đồng bộ, cắt ngắn, dự phòng, gợi ý, metadata và đóng.
- `src/op.rs`: các hàm tự do cho đọc/ghi toàn tệp và quản lý thư mục, nhận driver và đường dẫn.
- `src/sched.rs`：`IoSched`, `IoPermit`, `IoPermitFut` và `DEFAULT_MAX_INFLIGHT_COST`, giới hạn byte đang truyền theo loại I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` và `FileBufWriter`, vòng lặp thử lại khi bị gián đoạn và lưu đệm chung.
- `src/ext.rs`：các thao tác mở rộng dưới tính năng `ext`, bao gồm thời gian tạo, inode, khóa dải và liên kết cứng, liên kết mềm.
- `src/watch.rs`：`FileWatch` dưới tính năng `watch`, thu hẹp giám sát thư mục xuống một tên tệp duy nhất.
- `src/send_file.rs`: `send_file` và `send_file_fallback`.
- `examples/fs_direct.rs`: minh hoạ đầy đủ: ghi các mảnh lẻ bằng cách không bộ đệm, rồi đọc lại qua reader dạng pool để đối chiếu.

## Sử dụng và giao diện

Ví dụ hoàn chỉnh có thể chạy dưới đây tương ứng với `examples/fs_direct.rs`:

```rust
//! Ghi các mảnh có độ dài lẻ vào tệp không đệm thông qua bộ ghi căn chỉnh sector, sau đó đọc lại bằng bộ đọc pool.
//!
//! Bối sau giả lập lưu toàn bộ ví dụ trong bộ nhớ, nên có thể chạy ở bất kỳ môi trường nào mà không cần chạm tới bộ mô tả thực. Mỗi future đều được
//! điều khiển bởi vòng lặp nhỏ bên dưới, không cần crate thực thi.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Kích thước mảnh đưa vào bộ ghi, đều không căn chỉnh sector.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Thư mục mà ví dụ ghi vào.
const DIR: &str = "/demo";

/// Dò `fut` giữa các bước vòng lặp, điều khiển nó cho đến khi hoàn tất.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // Trước khi bối sau khai báo hỗ trợ, bối sau giả lập sẽ từ chối mở không đệm.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Mảnh độ dài bất kỳ, được nối dòng thành sector đầy.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Cắt phần đệm zero của sector cuối về độ dài logic.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Đọc lại một lần qua một khối pool, đúng nhận được các byte đó.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Giao diện

### Mở

Mỗi phương thức của `OpenOpt` tiêu thụ và trả về builder; `open` mượn builder để hoàn tất việc mở. `direct(true)` yêu cầu backend bật truyền không bộ đệm ở mức native; khi thiết bị không đáp ứng được thì mở sẽ thất bại trực tiếp, chứ không lặng lẽ quay về page cache, do đó nhánh hạ cấp phía caller luôn đạt được.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` lấy ra `hio_trait::OpenOpt` bên dưới, `driver` lấy ra driver được liên kết.

### Truyền định điểm và quản trị lưu trữ

`File::read_at` và `write_at` mỗi cái khởi tạo một lần truyền, trả về số byte thực tế và vùng đệm. `read_exact_at` và `write_all_at` lặp trong nội bộ, mỗi lần chỉ chuyển một đoạn chưa xử lý cho góc nhìn của cùng một vùng đệm, không sao chép byte suốt quá trình. `readv_at` và `writev_at` yêu cầu driver triển khai `FsExtDriver`, nhận vùng đệm phân tán/tập trung và gọi bằng `&self`; `read_to_end(off, prealloc_max)` đọc từ vị trí dịch chuyển chỉ định đến cuối tệp.

`sync_data`, `sync_barrier`, `sync_all` tương ứng với ba mức độ kiên định; `set_len` cắt bớt hoặc mở rộng, `allocate` dự phòng không gian mà không kéo dài tệp, `advise` đề xuất mẫu truy cập, `stat` đọc metadata, `close` tiêu thụ handle và chờ giải phóng; phân hủy thì qua `file_drop` trả về đồng bộ, cả hai tuyến đều không rò rỉ descriptor.

`File::open` mở theo chế độ chỉ đọc, `File::create` ghi và cắt ngắn, `File::from_raw` tiếp quản handle mà backend đã mở sẵn.

### Lập lịch I/O

`IoSched` giới hạn byte đang truyền theo `IoClass` và `IoOpKind`, yêu cầu vượt ngân sách sẽ bị treo tạm thời, chờ I/O hoàn thành trả lại hạn mức rồi mới cho tiếp tục.

- `new(max_inflight_cost)` và `with_default` tạo bộ lập lịch, `DEFAULT_MAX_INFLIGHT_COST` là 4 MiB.
- `acquire` trả về `IoPermitFut`, khi chờ nhận được `IoPermit` thì có thể khởi động thao tác.
- `read_at`, `write_at`, `readv_at`, `writev_at` thực hiện các truyền dữ liệu tại vị trí tương ứng trong phạm vi cho phép, cả bốn đều chỉ nhận `&File<D>`, các thao tác đọc/ghi ở các độ lệch khác nhau trên cùng một handle có thể diễn ra đồng thời; `readv_at` và `writev_at` còn yêu cầu `FsExtDriver`.
- `set_share`, `share`, `set_class_cfg` điều chỉnh phần chia và tham số chi phí cho từng loại I/O.

### Thao tác mở rộng

Sau khi bật `ext`, `hio_fs::ext` cung cấp `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` và `unsafe fn from_raw`. Khóa dải và thao tác liên kết yêu cầu `FsExtDriver`.

Sau khi bật `watch`, `FileWatch::open` nhận driver, đường dẫn và `WatchFilter`, `next` ghi sự kiện thư mục vào `Vec<DirEvent>` do bên gọi cung cấp, `close` giải phóng bộ giám sát.

### Ghi sector

`DirectBufWriter::new` dùng sector 4KB, `with_sector` chấp nhận bất kỳ lũy thừa của 2 nào không nhỏ hơn 4KB, giá trị không hợp lệ trả về `FsError::InvalidSectorSize`.

`write` chấp nhận lát có độ dài bất kỳ, khi viết đầy một sector thì ghi xuống đĩa; `flush` bổ sung khối cuối, sau đó vẫn có thể tiếp tục ghi; `close` bổ sung, cắt ngắn theo độ dài ghi (nếu cần) và đóng. Khi ghi thất bại, sector đó vẫn tạm lưu bên trong, lần `write` hoặc `flush` kế tiếp sẽ thử lại trước, caller không cần gửi lại.

`flush_mode` chọn cách bổ sung: `FlushMode::ZeroPad` chỉ điền zero, `FlushMode::ReadModifyWrite` đọc lại sector gốc trước, giữ nguyên các byte đã lưu phía sau điểm kết thúc logic. `sync_on_flush` khiến mỗi lần ghi xuống đều đến bộ đệm ghi của thiết bị. `exact_len` làm cho độ dài tệp bằng độ dài ghi logic, chỉ hiệu lực khi điền zero — đọc-sửa-ghi vốn để giữ phần đuôi sector.

### Đọc/ghi dạng pool

`FileBufReader::new` dùng khối 64KB, `with_class` chỉ định `SizeClass`. `fill_buf` mượn cửa sổ hiện tại, `consume` trả lại phần tiền tố, `read` và `read_exact` sao chép thẳng vào lát của caller. Khi cửa sổ đọc hết thì trả buffer ngay lập tức; `release_idle` trả cả cửa sổ chưa đọc hết về pool buffer, đồng thời tua offset tệp về các byte chưa đọc, lần đọc tiếp theo sẽ đọc lại chúng.

`FileBufWriter::new` và `with_class` dùng tương tự. `write_all` tạm lưu byte vào khối pool, khi đầy thì commit; `flush` commit các byte còn lại và trả buffer. Đọc ngắn sẽ đọc tiếp từ offset bị dừng, `Interrupted` thử lại trong nội bộ, khối buffer sẽ không bị mượn lại vì thế.

Tệp không bộ đệm nên dùng kèm `DirectBufWriter`: writer dạng pool khi `flush` có thể chỉ commit độ dài chưa đủ một sector.

### Truyền tệp zero-copy

`send_file` nhận `AsDriverFile` và `AsDriverSock`, sau khi xác minh cả hai cùng thuộc một driver thì lặp khởi phát truyền kernel cho đến khi đủ độ dài yêu cầu hoặc gặp hết tệp, trả về số byte thực tế đã truyền.

`send_file_fallback` dành cho truyền dẫn chỉ có `AsyncWriteRent`: mượn khối 64KB từ pool buffer, đọc xong là ghi ngay, khối được trả lại sau mỗi lần gửi. Phạm vi ghi được của mỗi lần đọc sẽ bị thu hẹp vào khoảng yêu cầu, driver không đọc vượt ra ngoài khoảng đó.

### Thao tác tự do

`read` đọc toàn bộ tệp, `write` ghi đè toàn bộ tệp, `metadata` đọc metadata của đường dẫn, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` và `read_dir` tương ứng các thao tác thư mục cùng tên, `list_file_li` chỉ trả về tên các tệp thường trong thư mục.

## Chi tiết đánh giá hiệu năng

${ ./bench/detail.md }
