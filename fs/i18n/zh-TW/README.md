# hio_fs

hio 的非同步檔案系統層。

它以一次開啟、一對定点傳輸與一組自由操作，覆蓋儲存引擎對磁碟的全部要求：按偏移讀寫、三檔持久化、空間預留、快取提示、目錄建立、改名與列舉。

整套介面裡沒有任何作業系統條件編譯，同一份呼叫既能驅動記憶體模擬，也能驅動 kqueue、io_uring 與 IOCP 後端。

開啟選項綁定到某個驅動，並直接回傳 `File`。`File` 實現了定点租賃特徵，通用助手不必指名具體的驅動類型。

`DirectBufWriter` 把任意長度的小切片拼成整扇區，寫入以非緩衝方式開啟的檔案。`FileBufReader` 與 `FileBufWriter` 每次只向緩衝池借一塊，句柄暫停使用時不再佔住緩衝。

`send_file` 只在檔案與通訊端同屬一個驅動時才發起核心傳輸，`send_file_fallback` 為沒有 sendfile 的後端提供池化中轉。

所有路徑參數各自擁有獨立生命週期。短生命週期的局部路徑可以直接交給任一操作，不必延長驅動的借用。

預設啟用 `std`，提供 `Path`/`OsString` 便捷介面與 `std::io::Error` 互轉；關閉後以 `no_std + alloc` 建置，路徑經 `PathArg` 傳入。`ext` 開啟中繼數據、區間鎖、分散聚集 I/O 與連結操作，`watch` 開啟 `FileWatch`，兩者皆要求 `std`。

## 效能評測

${ ./bench.md }

## 核心特點

- 驅動即上下文：`OpenOpt::new(driver)` 記住驅動，`open` 直接回傳 `File`；`File` 同時實現 `AsyncReadAtRent`、`AsyncWriteAtRent` 與 `AsDriverFile`，按偏移讀不推進游標，多個讀取者可以共用同一句柄。
- 三檔同步：`sync_data` 只刷資料，`sync_barrier` 連中繼資料一起落盤，`sync_all` 走到裝置寫快取之後（macOS 上即 `F_FULLFSYNC`）。
- 扇區自動拼接：`DirectBufWriter` 內部持有一塊扇區對齊緩衝，寫滿整扇區立即落盤，`flush` 時依 `FlushMode` 補齊最後一塊——零填充，或讀回原扇區保留其尾部位元組。熱路徑上沒有堆配置。
- 池化串流讀寫：`FileBufReader` 與 `FileBufWriter` 從 [BufPool](https://docs.rs/hio_buf) 按需借塊，排空即歸還，閒置句柄不佔記憶體。
- 無交叉相依的零複製：`send_file` 只約束 `SendFileDriver`、`AsDriverFile` 與 `AsDriverSock`，先校驗檔案與通訊端來自同一驅動，再交給後端觸發 `sendfile`、`SPLICE` 或 `TransmitFile`；本包因此不相依於任何網路協定包。
- 句柄線性所有權：`close` 消費句柄並等待驅動非同步關閉；析構則經 `file_drop` 在呼叫執行緒同步釋放句柄，零分配，也不依賴執行器。

## 檔案布局

- `src/error.rs`：`FsError` 的 `Io`、`InvalidSectorSize`、`DriverMismatch` 分支，`Result` 別名與到 `std::io::Error` 的轉換。
- `src/opt.rs`：`OpenOpt` 鏈式構建器，覆蓋讀寫、建立、排他建立、截斷、附加、直寫、免快取與權限位。
- `src/file.rs`：`File` 的開啟、定点傳輸、填充讀與排空寫、同步、截斷、預留、提示、中繼資料與關閉。
- `src/op.rs`：整檔案讀寫與目錄管理自由函數，接收驅動與路徑。
- `src/sched.rs`：`IoSched`、`IoPermit`、`IoPermitFut` 與 `DEFAULT_MAX_INFLIGHT_COST`，依 I/O 類別限制在途位元組。
- `src/buf_io/`：`DirectBufWriter`、`FlushMode`、`FileBufReader` 與 `FileBufWriter`，共享的中斷重試與暫存循環。
- `src/ext.rs`：`ext` 特性下的擴展操作，包含時間戳、inode、區間鎖與硬連結、符號連結。
- `src/watch.rs`：`watch` 特性下的 `FileWatch`，將目錄監視收窄至單一檔名。
- `src/send_file.rs`：`send_file` 與 `send_file_fallback`。
- `examples/fs_direct.rs`：非緩衝寫入奇數碎塊、再經池化讀取者讀回校驗的完整示範。

## 使用與介面

以下完整可執行範例對應 `examples/fs_direct.rs`：

```rust
//! 透過扇區對齊寫入器把奇數長度的碎塊寫入非緩衝檔案，再經池化讀取器讀回。
//!
//! 模擬後端把整個範例保存在記憶體中，因此無需觸碰真實描述子即可在任何環境運行。每個 future 都由
//! 下面的小循環驅動，不需要執行器 crate。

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

/// 交給寫入器的碎塊大小，均非扇區對齊。
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// 範例寫入的目錄。
const DIR: &str = "/demo";

/// 在循環步驟之間輪詢 `fut`，驅動其直至完成。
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
  // 在後端聲明支援之前，模擬後端會拒絕非緩衝開啟。
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // 任意長度的碎塊，被串流拼接成整扇區。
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
  // 把最後一個扇區的零填充裁回到邏輯長度。
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // 一次經一個池塊讀回，正好得到那些位元組。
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

## 介面

### 開啟

`OpenOpt` 的每個方法消費並回傳構建器，`open` 借用構建器完成開啟。`direct(true)` 要求後端原生開啟非緩衝傳輸；裝置無法滿足時開啟直接失敗，而不是悄悄退回頁面快取，呼叫端的降級分支因此總是可達。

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

`raw_opt` 取出底層的 `hio_trait::OpenOpt`，`driver` 取出綁定的驅動。

### 定点傳輸與儲存治理

`File::read_at` 與 `write_at` 各發起一次傳輸，回傳實際位元組數與緩衝。`read_exact_at` 與 `write_all_at` 在內部迴圈，每次僅將尚未處理的一段交給同一緩衝的檢視，全程不複製位元組。`readv_at` 與 `writev_at` 要求驅動實作 `FsExtDriver`，接受分散聚集緩衝且以 `&self` 呼叫；`read_to_end(off, prealloc_max)` 從指定偏移讀取至檔案末端。

`sync_data`、`sync_barrier`、`sync_all` 對應三檔持久化；`set_len` 截斷或擴展，`allocate` 預留空間而不延長檔案，`advise` 提示存取模式，`stat` 讀取中繼資料，`close` 消費句柄並等待釋放；析構則經 `file_drop` 同步歸還，兩條軌道都不洩漏描述符。

`File::open` 以唯讀方式開啟，`File::create` 寫入並截斷，`File::from_raw` 接管後端已經開啟的句柄。

### I/O 排程

`IoSched` 依 `IoClass` 與 `IoOpKind` 限制在途位元組，超出預算的請求先擱置，待已完成的 I/O 歸還額度後再放行。

- `new(max_inflight_cost)` 與 `with_default` 建立排程器，`DEFAULT_MAX_INFLIGHT_COST` 為 4 MiB。
- `acquire` 回傳 `IoPermitFut`，等待取得 `IoPermit` 後即可發起操作。
- `read_at`、`write_at`、`readv_at`、`writev_at` 會在許可範圍內執行對應的定點傳輸，這四者都只接受 `&File<D>`，同一個句柄上不同偏移的讀寫可以並發進行；`readv_at`、`writev_at` 還需要 `FsExtDriver`。
- `set_share`、`share`、`set_class_cfg` 調整各 I/O 類別的份額與成本參數。

### 擴展操作

啟用 `ext` 後，`hio_fs::ext` 提供 `birthtime_ns`、`ino`、`try_lock_range`、`unlock_range`、`read_link`、`symlink`、`hard_link`、`set_time` 與 `unsafe fn from_raw`。區間鎖與連結操作要求 `FsExtDriver`。

啟用 `watch` 後，`FileWatch::open` 接受驅動、路徑與 `WatchFilter`，`next` 將目錄事件寫入呼叫方提供的 `Vec<DirEvent>`，`close` 釋放監視。

### 扇區寫入

`DirectBufWriter::new` 使用 4KB 扇區，`with_sector` 接受任何不小於 4KB 的 2 的冪，非法值回傳 `FsError::InvalidSectorSize`。

`write` 接受任意長度切片，寫滿整扇區即落盤；`flush` 補齊最後一塊，之後仍可繼續寫入；`close` 補齊、按需截斷到寫入長度並關閉。寫入失敗時該扇區仍暫存在內部，下一次 `write` 或 `flush` 會先重試，呼叫端不必重新提交。

`flush_mode` 選擇補齊方式：`FlushMode::ZeroPad` 只做零填充，`FlushMode::ReadModifyWrite` 先讀回原扇區，保住邏輯末尾之後的已存位元組。`sync_on_flush` 讓每次落盤都走到裝置寫快取。`exact_len` 讓檔案長度等於邏輯寫入長度，只在零填充下生效——讀-改-寫本就是为了保留扇區尾部。

### 池化串流讀寫

`FileBufReader::new` 使用 64KB 塊，`with_class` 指定 `SizeClass`。`fill_buf` 借出當前視窗，`consume` 歸還前綴，`read` 與 `read_exact` 直接複製進呼叫端切片。視窗讀空即刻歸還緩衝；`release_idle` 把尚未讀空的視窗也還給緩衝池，並把檔案偏移回退到未讀位元組，下次讀取會重新取到它們。

`FileBufWriter::new` 與 `with_class` 用法相同。`write_all` 把位元組暫存進池塊，寫滿即提交；`flush` 提交剩餘位元組並歸還緩衝。短讀從停下的偏移續讀，`Interrupted` 在內部重試，緩衝塊不會因此重新借取。

非緩衝檔案請配 `DirectBufWriter`：池化寫入者在 `flush` 時可能只提交不足一個扇區的長度。

### 零複製傳檔案

`send_file` 接受 `AsDriverFile` 與 `AsDriverSock`，校驗兩者同屬一個驅動後循環發起核心傳輸，直到請求長度送達或遇到檔案末尾，回傳實際傳輸位元組數。

`send_file_fallback` 面向只有 `AsyncWriteRent` 的傳輸：按 64KB 從緩衝池借塊，讀出即寫出，塊在每次提交後歸還。每次讀取的可寫範圍會收窄到請求區間，驅動不會讀進區間之外。

### 自由操作

`read` 讀入整個檔案，`write` 覆蓋整個檔案，`metadata` 讀路徑中繼資料，`create_dir`、`create_dir_all`、`remove_file`、`remove_dir`、`rename`、`sync_dir` 與 `read_dir` 對應同名目錄操作，`list_file_li` 只回傳目錄下常規檔案的名稱。

## 效能評測明細

${ ./bench/detail.md }
