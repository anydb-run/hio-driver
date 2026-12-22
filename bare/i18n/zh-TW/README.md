# hio_bare

hio 的裸機與 unikernel 後端。它用一塊由板級代碼提供的 `BarePlatHook` 取代作業系統呼叫：單調時鐘、`wfi` 長睡眠與核間中斷，以及兩條區塊裝置與網卡的完成環。卷枚舉、掛載監聽、共享記憶體、任務隔離、控制台與訊號這些領域能力則透過可插拔的領域鉤子接入，無需把所有裝置塞進同一個介面。

驅動僅依賴 `core` 與 `alloc`，在 `target_os = "none"` 上可直接編譯。提交仍由循環執行緒掌握：執行時從提交佇列取走描述符並編程設備，設備完成後向鉤子的完成環回填 `BareDoneItem`，鉤子只做無分配、無阻塞鎖的中斷側操作。領域鉤子在屬主核上同步執行，可短暫持有板級鎖，但不得阻塞或休眠。

## 核心特點

- 兩條提交環與兩條完成環：塊設備與網路請求分別排隊，板級程式碼按佇列取描述符，中斷側按槽鍵回填完成。
- 按需增長槽表：驅動啟動時不預留槽，容量隨首次寫入按頁增長至 `sq_cap` 上限，槽位址在整個描述符生命週期內保持穩定。
- 代號防重用：槽釋放時遞增代號，任務取消後遲到的完成因代號不符被計為陳舊完成，不會命中重用槽。
- 零遺失喚醒：喚醒代號與完成計數壓入一個 `AtomicU64`，以單次 CAS 領認通知並推進代際；睡眠前在同一臨界區校驗，長等待用 `wfi` 加核間中斷。
- 正交特性：`fs`、`net`、`watch`、`shm`、`proc`、`tty`、`signal` 各自獨立；預設全部關閉，可任意組合編譯到 `aarch64-unknown-none` 與 `x86_64-unknown-none`。
- 可插拔領域鉤子：`BareBlkVolumeHook`、`BareShmHook`、`BareProcHook`、`BareConsoleHook`、`BareSignalHook` 透過 `BareDriver::set_*_hook` 掛載；缺鉤子時對應能力回傳 `Unsupported`，`cap()` 也會隨之關閉該能力。
- 句柄歸屬校驗：掛載監聽與信號監聽句柄攜帶屬主標識，交給另一驅動使用時回傳 `InvalidInput`，不會誤操作無關槽位。
- 無標準函式庫依賴：驅動內部錯誤實作手寫 `Display` 並轉為 `hio_trait::IoError`，保留裝置原始狀態碼；領域鉤子直接回傳 `IoResult`，公開介面不暴露內部錯誤列舉。

## 特性門控

| 特性名   | 連帶開啟     | 新增能力                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| 預設空   | 無           | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`、`BareFile`、`FsBulkDirDriver` 與 `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm`    | 無           | `ShmDriver`、`BareShmRegion`、`BareShmHook` 與對齊常量                    |
| `proc`   | 無           | `ProcSpawnDriver`、`BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`、`BareRawGuard`、`BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`、`BareSignal`、`BareSignalHook`                            |

`hio_slab` 只在需要可回收槽表的切片中引入；`shm` 與 `proc` 完全由領域鉤子承擔，不拉入該依賴。

## 檔案佈局

| 檔案                     | 內容                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | 模組匯出與公開介面。                                                 |
| `src/hook.rs`            | `BarePlatHook`、`BareDoneItem` 與可移植的 `BareNullHook`。           |
| `src/driver/`            | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`、描述符佇列與按需增長的槽表。 |
| `src/future.rs`          | 等待完成的作業任務：狀態、定長結果、讀緩衝與寫緩衝。                 |
| `src/error.rs`           | 內部錯誤分類與完成狀態解碼。                                         |
| `src/event_queue.rs`     | 掛載、目錄與控制台共用的事件佇列。                                   |
| `src/op.rs`              | 描述符操作碼、選項位與完成旗標位。                                   |
| `src/fs.rs`              | `FsDriver` 實作與 `BareFile`。                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` 實作：批次目錄與卷資訊。                           |
| `src/net.rs`             | `NetDriver` 實作、`BareSock`、`BareUnboundSock` 與 `BareBufPool`。    |
| `src/watch.rs`           | `WatchDriver` 實作、`BareDirWatch` 與目錄事件佇列。                  |
| `src/mount.rs`           | `MountWatchDriver` 實作、`BareMountWatch` 與熱插拔事件佇列。         |
| `src/shm.rs`             | `ShmDriver` 實作與 `BareShmRegion`。                                 |
| `src/proc.rs`            | `ProcSpawnDriver` 實作與退出狀態查詢。                               |
| `src/tty.rs`             | `TtyDriver` 實作、`BareRawGuard` 與控制台事件佇列。                  |
| `src/signal.rs`          | `SignalDriver` 實作、`BareSignal` 與中斷位圖投遞。                   |
| `tests/bare_sim.rs`      | 確定性模擬：完成注入、核間中斷、逾時與取消。                         |
| `tests/bare_ext_sim.rs`  | 領域鉤子模擬：卷列舉、掛載、共享頁、任務、控制台與信號。             |

## 使用與介面

板級程式碼先實作鉤子，再把驅動交給循環執行緒：

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// 板級鉤子骨架：每個方法讀取或驅動對應的硬體。
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // 讀取板級計時器
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // 重新校驗喚醒代號，然後 wfi 或 hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // 觸發核間中斷
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // 把待處理的塊完成搬到 out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // 把待處理的網路完成搬到 out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // 循環執行緒先刷出暫存描述符，用它們編程設備，然後等待完成或跨核喚醒。
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // 用 item_li[..n] 編程塊設備。
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` 接受 `Arc<dyn BarePlatHook>`，板級程式碼可保留同一鉤子的句柄用於中斷注入，而循環執行緒繼續持有 `Rc<BareDriver>`。

### 驅動

- `new` / `new_on`：依 `DriverCfg` 建立驅動與喚醒句柄，邏輯處理器預設為零。
- `with_shared_hook`：用共享鉤子建立驅動，便於板級側保留中斷入口。
- `now_ns`：讀取板級單調時鐘，同時滿足 `Clock`。
- `flush_submit`：把暫存描述符搬到可取的提交佇列；`submit_all` 為假時每次最多搬 32 條。
- `drain_blk_submit_li` / `drain_net_submit_li`：依設備類別取出描述符，回傳寫入條數。
- `submit_wait`：先提交，再排空兩條完成環；無完成時按超時進入 `wfi`，被核間中斷喚醒則傳回零。
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`：在途槽、陳舊完成、取消後由完成釋放的孤兒、暫存描述符與待取描述符的計數。
- `local_wake`：回傳指向本循環的 `BareWake`。
- `BareQueue` 區分區塊裝置與網路提交佇列；`slot_leak_cnt` 報告驅動解構時仍未歸還的槽位，供板級測試核查洩漏。

### 平台與拓撲

- `BarePlatform<H>` 實作 `Platform`：`probe_topo` 回傳單核 `BareTopo`，`new_driver` 以 `H::default()` 建構鉤子；需要執行期參數的板子直接用 `BareDriver::new_on`。
- `BareTopo::new`（及 `Default`）構造單核同構效能拓撲，`with_cpu_li` 接受板子自帶的處理器表；`pin_current` 記錄當前核，`pin_verify` 核對記錄。
- `BareWake` 實作 `RemoteWake`：`wake` 遞增喚醒代號並觸發核間中斷；`wake_from_core` 在來源核就是屬主核時只置待處理旗標，不觸發中斷。

### 檔案系統

啟用 `fs` 後實作 `FsDriver`，句柄類型為 `BareFile`，`Cap::direct_io` 為真。

- 開啟、讀、寫、同步、調整長度、預分配、存取建議與關閉都走塊提交佇列，緩衝區與路徑在完成前由任務持有。
- `file_stat` 與 `fs_stat` 把設備寫回的 `FileStat` 從槽結果緩衝複製出來；結果緩衝固定 128 位元組。
- `fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename` 與 `fs_sync_dir` 只回填狀態。
- `fs_read_dir` 回傳 `Unsupported`：目錄記錄帶變長檔名，定長描述符 ABI 無法表達，板子需要自己的記錄格式。

### 網路

啟用 `net` 後實作 `NetDriver`。

- `sock_open` 分配套接字編號並向網路提交佇列投遞控制描述符，選項位見 `op` 模組；`sock_adopt` 把未綁定句柄轉成循環擁有的 `BareSock`。
- `buf_pool_new` 回傳 `BareBufPool`，記錄分塊數量與每塊位元組數；分塊數量或每塊位元組數為零時拒絕。`ManagedBuf` 為 `Vec<u8>`。
- `sock_close` 走網路完成環，完成後交回句柄。

### 監聽

啟用 `watch` 後實作 `WatchDriver`。

- `dir_watch_open` 儲存路徑與過濾位，拒絕空過濾；板子在循環執行緒上取到目錄變化後呼叫 `inject_dir_event`，驅動閂存事件並喚醒對應任務。
- 監聽句柄解構時清除自己的事件與等待者，未顯式 `dir_watch_close` 也不會殘留。
- `dir_watch_next` 單次取走該監聽的全部事件；同一監聽可被多個任務同時等待，每個等待獨立登記，取消只移除自身且不殘留事件。
- `dir_watch_close` 冪等，關閉後的事件被捨棄，後續等待回傳 `Closed`。
- `proc_wait_exit` 與 `raw_fd_wait` 走網路完成環，分別解碼退出狀態與就緒旗標；原始描述子監聽句柄為 `BareRawHandle`。子程序退出時由板子向網路環遞交 `PROC_WAIT` 完成，沒有同步查詢分支。

### 領域鉤子

領域鉤子均以 `&'static dyn` 形式保存在驅動內，用 `set_*_hook` 掛載。未掛載的鉤子讓對應呼叫返回 `Unsupported`，`IoDriver::cap()` 會清掉對應位；`CAP` 常數仍反映編譯期特性。`BareNullHook` 是平台鉤子的全空實作，供測試與尚未接硬體的板級啟動使用。

- `BareBlkVolumeHook`（`fs`/`watch`）：`read_dir_bulk` 與 `volume_info` 支撐 `FsBulkDirDriver`；`mount_list` 為掛載監聽提供初始快照。目錄記錄由板級唯讀卷層直接產出，不走塊描述符。
- `MountWatchDriver`（`watch`）：`mount_watch_open` 首次開啟時用掛鉤播種快照；板子用 `inject_mount_event` 上報熱插拔，驅動更新快照並喚醒全部等待任務，同一監聽支援多個並發等待。單一監聽積壓超過 8 條時摺疊為一條 `Overflow`，調用端應重新讀取 `mount_list`。句柄攜帶屬主標識，交給其他驅動返回 `InvalidInput`。
- `BareShmHook`（`shm`）：`shm_alloc` 從保留實體頁池返回直接映射基址與實體句柄；驅動校驗對齊與長度，`BareShmRegion` 解構時經 `shm_free` 歸還配額。預設對齊 4 KiB（`BARE_SHM_ALIGN`），`shm_create_aligned` 支援到 16 KiB（`BARE_SHM_ALIGN_MAX`）；`shm_from_raw` 經 `shm_adopt` 接管已轉移的區域，預設返回 `Unsupported`。
- `BareProcHook`（`proc`）：`spawn` 傳回 pid 與標準流管線句柄，`signal` 遞交 `ProcSignal`；子程序退出時板子在網路環遞交 `PROC_WAIT` 完成，由 `proc_wait_exit` 解碼 `ProcExitStatus`。
- `BareConsoleHook`（`tty`）：`info` 返回 `TtyInfo`，`set_raw` 返回切換前的原始態；`BareRawGuard` 析構時精確恢復該狀態，可安全巢狀。板子用 `inject_tty_event` 上報按鍵、中止鍵或視窗尺寸變化，`tty_next_event` 喚醒全部等待任務，同一控制台支援多個並發等待；單次事件上限為 `BARE_TTY_EVENT_MAX`，事件類型為 `BareTtyEvent` / `BareTtyEventKind`。
- `BareSignalHook`（`signal`）：中斷處理程序只置位原子位圖，`take_pending` 在循環核上排空；驅動把每種訊號鎖存到請求了它的監聽上並喚醒任務，重複訊號會合併。`inject_signal` 供循環執行緒直接遞交。監聽句柄同樣校驗屬主，外部句柄傳回 `InvalidInput`。

## 描述符 ABI

`BareSubmitItem` 是 `#[repr(C)]` 的 12 欄位描述符（含 `_pad` 顯式填充欄位），`slot_key` 為零表示只做控制、不回收完成。`op` 模組給出穩定操作碼：

- 檔案操作 1 到 16，網路操作 32 與 33，監聽操作 48 與 49。
- `flag` 承載開啟選項、同步級別、存取建議或就緒方向；`handle` 是檔案、套接字、監聽或程序句柄；`off` 與 `arg0`、`arg1` 承載偏移量與附加標量；`addr` 與 `len` 描述輸入，`out_addr` 與 `out_len` 描述定長輸出。

`BareDoneItem` 是 `#[repr(C)]` 的 16 位元組記錄：`slot_key` 回指槽，`res` 為位元組數、句柄或負狀態，`flag` 為就緒或退出旗標。負狀態映射到 `IoError`，原始碼保留。
