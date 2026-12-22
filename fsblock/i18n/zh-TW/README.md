# hio_fsblock

hio 就緒型後端共享的阻塞檔案引擎，由 Linux `epoll` 與 macOS `kqueue` 復用：延遲啟動的單工作線程磁碟池、跨線程取消安全的檔案句柄，以及 `FsDriver` 與 `FsExtDriver` 的通用實作。

就緒循環無法直接驅動普通檔案，因此所有可能阻塞的呼叫都交給磁碟池的工作線程。引擎集中於一處後，兩個後端只保留事件循環與就緒表，不再各存一份檔案系統程式碼。

## 核心特點

- 延遲啟動磁碟池：`FsPool` 僅在首次檔案操作時才建立唯一的工作執行緒，純網路迴圈不佔用磁碟執行緒與環形記憶體。
- 排空鉤子：`FsPool` 實作 `hio_trait::AuxDrain`（由 `hio_posix::aux` 重導出），就緒迴圈在入睡前排空完成項。
- 單快取列環槽：核心與工作線程透過兩條 128 B 對齊的單生產者/單消費者環交接任務，`FsOp`、`SubJob` 與 `DoneJob` 都限制在單一快取列內。
- 取消安全句柄：`BlockFile` 以 `Rc<OwnedFd>` 共用描述子，未來被丟棄時在途操作仍固定描述子，最後一個擁有者才真正關閉。
- 緩衝留在所屬核心：拆解的緩衝由 [hio_slab](https://docs.rs/hio_slab) 還原守衛在完成或取消時重建並釋放；被放棄的負載停靠在槽位旁，並始終在建立它時的核心析構。
- 統一檔案契約：`FsBlockHost` 抽象出後端循環與磁碟池，`op` 模組以泛型實作 open/read/write/sync/alloc/advise/stat、目錄操作、散列讀寫、位元組範圍鎖與連結操作。
- 附加寫入語義：附加句柄的散列寫走 `writev`，`O_APPEND` 不會因 `pwritev` 在 XNU 上被丟棄，偏移參數也不會覆蓋既有內容。
- 平台差異內聚：`sync`、`alloc`、`advise`、`O_DIRECT`/`F_NOCACHE` 等 Linux 與 Darwin 差異保留在 `hio_posix` 的 `cfg` 分支中，本包只負責排程與句柄生命週期。

## 特性門控

| 特性名     | 連帶啟用 | 新增能力                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| 預設空特性 | 無       | `FsPool`、`FsOp`、`FsFuture`、`FsOutcome`、`BlockFile`、`FsBlockHost`、`run_fd_blocking`、`detached_worker_cnt` |

非 Unix 目標不編譯任何模組，crate 仍可正常建置，便於全工作區切片檢查。

## 檔案佈局

- `src/lib.rs`：模組組織與平台門控。
- `src/pool.rs`：延遲啟動磁碟池、兩條 SPSC 環、提交、取消、回收與工作線程。
- `src/file.rs`：跨取消共用描述子的 `BlockFile` 句柄。
- `src/op/`：`FsBlockHost`、`file.rs` / `dir.rs` 的泛型 `FsDriver`/`FsExtDriver` 操作，以及 `macros.rs` 中的 `impl_fsblock_file!`、`fs_driver_impl!` 與 `fs_ext_driver_impl!`。

## 使用與介面

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// 最小喚醒句柄：磁碟池完成操作後用它喚醒所屬事件循環。
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // 建構即啟動工作線程；後續檔案操作統一提交到兩條 SPSC 環。
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### 磁碟池

`FsPool::start` 啟動唯一的工作執行緒；`submit` 與 `submit_batch` 回傳 `FsFuture`，棄置 future 即代表取消。`in_flight_cnt`、`live_slot_cnt`、`skipped_cancel_cnt` 與 `worker_qos` 公開運行狀態，`reclaim_idle` 回收閒置槽位。

### 檔案句柄

`BlockFile::from_owned_fd` 包裝描述子，`cloned_fd` 在途操作各持有一個 `Rc<OwnedFd>`，`detach_fd` 在關閉前摘下描述子；`belongs_to` 判斷句柄是否屬於目前驅動。

### 驅動操作

`FsBlockHost` 抽象出後端迴圈與磁碟池；`hio_fsblock::op` 的 `file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_stat`、`fs_read_dir` 等泛型函數把請求提交到池，並交回完整的 `FsDriver`/`FsExtDriver` 實作。`run_fd_blocking` 讓一次閉包在持有 `Rc<OwnedFd>` 的情況下進入工作執行緒，`file_target` 先校驗句柄歸屬再取描述子。

回傳 `()` 或 `bool` 的操作走 `run_blocking_unit_with` / `run_blocking_bool_with`（`run_fd_blocking_unit` / `run_fd_blocking_bool` 是它們的描述符版本）：結果隨完成項目回傳，不再單獨分配結果槽位。

雜湊讀寫會將緩衝直接拆解到已池化的段表中，段表佈局與核心 `iovec` 一致，超出行內容量的向量也不再建立中間切片表。
