# hio_reactor

hio 就緒型後端共享的套接字引擎，由 Linux `epoll` 與 macOS `kqueue` 複用：單核就緒快取、世代就緒表、串流 / 資料包 / Unix 域的全部操作，以及託管緩衝池的歸還鉤子。

兩個後端的就緒等候、`EAGAIN` 重試、批次中繼資料解碼與緩衝租借邏輯完全相同，差異只在註冊呼叫與少數策略常數。引擎集中在一處後，後端只保留事件迴圈、公開句柄型別和平台系統呼叫。

## 核心特點

- 單核就緒快取：每個套接字自帶快取的就緒位與喚醒器，熱路徑直接讀取句柄，既不借用驅動也不查表；迴圈只保留弱槽位把核心事件還原成句柄。
- 分段世代就緒表：槽位依 `READY_PER_SEG` 分段分配，世代遞增並回繞，避免舊事件命中複用槽位；尾端閒置段在回收輪截斷，中部空段原地複用，活躍迴圈不會被回收計時器喚醒。
- 靜態單態化接入：`ReactorHost` 只描述註冊、寫就緒佈防、回收鉤子與平台策略，`Sock<H>`、`SockReadyTable` 等共享型別在編譯期為每個後端單態化，沒有動態分派。
- 統一協定實作：串流、資料包、Unix 域、擴充選項與 `SCM_RIGHTS` 描述符傳遞都只寫一份；後端只需參照 `uds_driver_impl!`、`tcp_driver_impl!`、`udp_driver_impl!`、`net_driver_impl!` 巨集，契約轉發在編譯期產生。
- 平台差異內聚：Linux 的按需寫就緒、`MSG_NOSIGNAL`、`MSG_CMSG_CLOEXEC`，與 Darwin 的常駐雙過濾器、`SO_NOSIGPIPE`、`recvmsg_x` / `sendmsg_x` / `writev` 都收斂為 `ReactorHost` 常數與 `UdpBatchHost` / `StreamVecHost` / `SendFileHost` 鉤子；`SendFileHost` 只宣告單次上限與一次核心呼叫。
- 託管緩衝留在所屬核：緩衝池只登記弱回收鉤子（`hio_slab::WeakHookList`），實際塊仍由池擁有並在建立它的核心回收，閒置連線不佔讀取緩衝。
- 已連線資料包：`udp_send_connected` / `try_send_connected` 省略目的位址，直接走 `send`，避免已連線套接字上的 `EISCONN`。
- 對端快取：收養與 `udp_connect` 記錄已連線資料包套接字的對端，傳送時用它驗證目的位址，不再每次呼叫 `getpeername`；連線失敗時重新讀取核心，快取只反映真實狀態。
- 資料包調校歸口：`SockReady` 保存 Linux `UdpAux` 的 GSO 探測狀態；`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl` 與 `dont_frag_ok` 轉給 `hio_posix::udp` 與 `hio_posix::net`，兩個後端對同一套接字得到一致結論。
- 投機讀取快路：託管收包在快取的核心讀就緒仍有效時先試讀再停駐，讀滿整窗留下的資料無需等下一次核心事件；遭拒絕的興趣變更仍先回報錯誤。

## 特性閘控

- 預設空：`ReactorInner`（不含網路部分時為空狀態）
- `net`（連帶開啟 `hio_posix/net`、`hio_buf`、`hio_slab`、`libc`）：`ReactorHost`、`Sock`、`UnboundSock`、就緒表、串流收發與擴充選項
- `tcp`（連帶開啟 `net`、`hio_posix/tcp`、`hio_posix/fs`）：TCP 繫結/監聽/連線、託管接收、散列收發、`StreamVecHost` 與傳送檔案骨架 `send_file_range`
- `udp`（連帶開啟 `net`、`hio_posix/udp`）：資料包收發、批次視窗、ECN、GSO（Linux；macOS 為等價空操作）、`UdpBatchHost`
- `uds`（連帶開啟 `net`、`hio_posix/uds`）：Unix 域繫結/連線/監聽與 `SCM_RIGHTS` 描述符傳遞

非 Unix 目標不編譯任何模組，crate 仍可正常建構，便於全工作區切片檢查。

## 檔案佈局

- `src/lib.rs`：模組組織與平台閘控。
- `src/host.rs`：`ReactorHost` 契約與 `ReactorInner` 共享狀態。
- `src/ready.rs`：`SockReady` 快取（含 Linux GSO 探測狀態與資料包對端快取）、`ReadyEvent` 解碼與 `SockReadyTable` 世代表。
- `src/net.rs`：`Sock`、`UnboundSock`、套接字開啟/收編/關閉、就緒等候與託管緩衝池、對端快取存取。
- `src/op.rs`：所有套接字操作共享的就緒重試迴圈（就緒位 → 系統呼叫 → `EINTR` 重試 / `EAGAIN` 停駐）。
- `src/send_file.rs`：`SendFileHost` 鉤子與 `send_file_range`，檔案區間的校驗、可寫位退避、短傳輸累加、檔案末尾判定與錯誤分類都收在這一處。
- `src/tcp.rs`：串流操作與 `StreamVecHost` 散列傳送鉤子。
- `src/udp.rs`：資料包批次表、ECN 解碼、GSO 視窗、已連線傳送與 `UdpBatchHost` 鉤子。
- `src/uds.rs`：Unix 域流操作。
- `src/net_ext.rs`：擴充套接字選項、非消費性窺探與散列資料包。
- `src/uds_pass.rs`：`SCM_RIGHTS` 描述符傳遞。
- `tests/unit/ready.rs`：就緒快取與世代槽表的單元測試；`tests/ready.rs`、`tests/udp.rs` 與 `tests/tcp_vec.rs` 涵蓋公開路徑。

## 使用與介面

以下範例需開啟 `net` 特性：

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // 開啟尚未歸屬於迴圈的套接字，可跨執行緒遷移到目標核心後再收養。
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### 套接字句柄

`UnboundSock` 表示尚未註冊的描述符，可跨執行緒移動；`sock_adopt` 在目標核心收養，`sock_from_std_tcp` 與 `sock_from_std_udp` 接管標準庫句柄。`Sock<H>` 只屬於一個核心，`ready` 傳回內建的就緒快取，`belongs_to` 驗證歸屬。

### 就緒表

`SockReadyTable` 使用分段槽位與代號保存句柄，`ReadyKey` 編碼核心事件鍵；`SockReady` 快取讀寫就緒、EOF 與錯誤位元，熱路徑直接讀取句柄，不借用驅動程式。

### 傳送檔案

需啟用 `tcp` 特性。`send_file_range` 將檔案區間傳送至流式套接字，每個區塊一次核心呼叫，有效載荷不經過使用者空間：

- 句柄歸屬與關閉檢查先於任何等待：若句柄不屬於本迴圈，或描述符已關閉，則直接回報錯誤。
- 只接受流式套接字，資料報句柄傳回 `InvalidInput`。
- 零長度在截取前傳回 `Ok(0)`：`sendfile` 會將零長度解讀為傳送至檔案結尾，不能交由核心處理，因此偏移量超出範圍但長度為零時同樣不回報錯誤。
- 長度依據核心有號偏移量仍可表示的區間進行截取，偏移量超出該範圍時回報錯誤，截取後長度為零時同樣傳回 `Ok(0)`。
- 每輪先檢查快取中的可寫位元，未就緒時才等待寫入就緒；虛假喚醒不會導致一次注定失敗的核心呼叫。
- 每個區塊從 `off + 已傳送` 起算，長度不超過 `SendFileHost::TRANSFER_MAX`；每輪等待後重新解析目標描述符，已關閉的句柄不會將舊描述符交給核心。
- 先累計本步驟的推進量，再判斷是否到達檔案結尾：若呼叫成功但未推進任何資料，則依已傳送量結束。
- `EINTR` 直接重試，`WouldBlock` 清除可寫位元後停駐至下一輪，其餘錯誤則向上拋送。
- 後端只提供 `SendFileHost::TRANSFER_MAX` 與 `send_file_step`：前者是單個區塊的上限，後者傳回核心呼叫的結果與它推進的位元組數；中斷訊號也原樣回報，分類統一由骨架程式完成。

### 後端接入

`ReactorHost` 只描述註冊、寫入就緒防護、回收鉤子與平台策略；`ReactorInner` 則保存共享狀態與弱回收鉤子。各後端實作 `ReactorHost` 後，流、資料報與 Unix 領域操作由本 crate 以單例化方式產生。

`tcp_driver_impl!`、`udp_driver_impl!`、`net_driver_impl!` 產生 `*Driver` 的轉發實作，後端只保留公開句柄、平台系統呼叫與少量鉤子；收養時的描述符調校由 `ReactorHost::tune_adopted` 負責，預設不做任何變更。Unix 領域與檔案系統的契約由 `uds_driver_impl!` 與 `hio_fsblock::fs_driver_impl!` 產生。
