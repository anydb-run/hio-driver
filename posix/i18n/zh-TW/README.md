# hio_posix

hio 執行時的 POSIX 公共底座，收納 Linux 與 macOS 後端共享的普通 Unix 能力：系統呼叫重試、套接字地址與選項、Unix 域套接字、檔案系統呼叫與訊號映射。Linux 專屬的拓撲偵測、訊號引擎、批次目錄掃描、程序衍生與檔案監聽由 [hio_linux_sys](https://docs.rs/hio_linux_sys) 提供，共享記憶體映射與子程序環境編碼的可移植部分留在這裡；阻塞檔案池與通用檔案契約由 [hio_fsblock](https://docs.rs/hio_fsblock) 提供。

兩個系統後端的就緒迴圈不同，但底層系統呼叫幾乎一致。把這些程式碼放在一處，後端只保留各自的完成機制，核心適配的差異由 `cfg` 分支集中表達。

## 核心特點

- 一次編碼套接字地址：`SockAddrBuf` 同時支援 Linux 的定長地址與 Darwin 的 `sin_len` 前綴，bind、connect、accept 與名稱查詢共用。
- 消除重複的 Unix 領域套接字副本：`SockAddrUn`、`bind_fd`、`reclaim_stale` 統一處理檔案路徑、Linux 抽象命名空間與殘留套接字偵測。
- 統一訊號映射：POSIX 訊號編號與 `SignalKind` 的轉換只維護一份。Linux 的 `sigaction` 處理器、喚醒描述符槽位與程序級註冊表由 hio_linux_sys 承載；macOS `kqueue` 保留自己的安裝與傳遞機制。
- 可移植共享記憶體：`PosixShm` 統一 `MAP_SHARED` 映射、備份物件長度校驗、描述符收編與釋放，建立方式仍由各後端提供。
- 子程序底座：`encode_env_pair` / `build_envp` 在 fork 或 `posix_spawn` 前完成環境編碼，`proc_kill` 統一投遞標準訊號。
- 弱鉤子註冊表：`AuxList` 使用 [hio_slab](https://docs.rs/hio_slab) 的 `WeakHookList` 存放弱鉤子，每輪將存活的鉤子升級為 `Rc` 交還給呼叫方；回調在借用結束後執行、可重入迴圈，已失效的鉤子隨同一次排空一併移除。

## 特性門控

- 預設空特性：`retry_eintr`、`retry_eintr_size`、`AuxDrain`、`AuxList`、`check_raw_fd`、`set_cloexec`、`MAX_IOV_CNT`
- `net`：`SockAddrBuf`、`sock_name`、整數套接字選項、`configure_fd`、`apply_sock_cfg`、`iov_dst`；`net_ext` 的保活、linger、廣播、TTL、組播、`sock_fionread`、批次上限與輔助資料處理
- `tcp`（同時啟用 `net`）：`connect_in_progress` / `take_sock_error`（與 `uds` 共用）
- `udp`（同時啟用 `net`）：`enable_dgram_ecn`、`is_dont_frag`、`set_sock_tos` / `set_sock_ttl`；Linux 另提供 `UdpAux`、`set_gro` 與 `GSO_OFF` / `GSO_STUCK` 狀態
- `uds`（同時啟用 `net`）：`SockAddrUn`、`open_unix`、`bind_fd`、`reclaim_stale`、`connect_in_progress` / `take_sock_error`、`uds_pass` 的 `CmsgPassBuf`（`MAX_PASS_FD` 上限定義於 `hio_trait` 契約中）與 `SCM_RIGHTS` 控制訊息編解碼及校驗輔助；`extract_pass_fd_into` 直接將描述符追加到呼叫方的描述符清單，無需暫時的 `Vec`
- `fs`：POSIX 開啟/同步/預分配/建議/範圍鎖定/連結輔助
- `signal`：`POSIX_SUPPORTED`、`kind_to_sig`、`sig_to_kind`
- `shm`：`PosixShm`、`check_shm_len`、`map_shared_fd`、`shm_from_raw_fd`
- `proc`：`encode_env_pair`、`build_envp`、`proc_kill`
- `tty`：`PosixRawGuard`、`tty_info`、`tty_set_raw`

非 Unix 目標不編譯任何模組，crate 仍可正常建置，便於全工作區切片檢查。

## 檔案佈局

- `src/lib.rs`：模組組織與特性門控。
- `src/err.rs`：錯誤捕獲、訊號中斷重試與無效參數構造。
- `src/aux.rs`：輔助完成鉤子註冊表 `AuxList`（底層為 `hio_slab::WeakHookList`）與喚醒清單回收。
- `src/guard.rs`：原始描述符輔助 `check_raw_fd` 與 `set_cloexec`。
- `src/net.rs`：套接字地址、名稱查詢、整數選項、設定套用與收發尺寸分級。
- `src/net_ext.rs`：保活、linger、廣播、TTL、組播、`sock_fionread`、批次上限與輔助資料解碼。
- `src/udp.rs`：Linux 數據報的 GSO/GRO 偵測狀態 `UdpAux` 與 `set_gro`。
- `src/uds.rs`：Unix 域套接字地址、開啟、綁定與殘留檔案回收。
- `src/uds_pass.rs`：`SCM_RIGHTS` 描述符傳遞、`CmsgPassBuf` 控制緩衝、校驗與控制訊息編解碼輔助。
- `src/fs.rs`：POSIX 檔案與目錄系統呼叫輔助。
- `src/signal.rs`：POSIX 訊號編號與訊號種類映射，供各後端與 hio_linux_sys 共用。
- `src/shm.rs`：`MAP_SHARED` 映射與共享記憶體描述符收編。
- `src/proc.rs`：子程序環境編碼與訊號投遞。
- `src/tty.rs`：終端機資訊查詢與原始模式保護。

## 使用與介面

以下範例需開啟 `net` 特性：

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // 一次編碼 IPv4 與 IPv6 地址，bind、connect、accept 共用同一緩衝。
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // 系統呼叫被訊號中斷時重試，其他錯誤原樣返回。
  assert_eq!(retry_eintr(|| 0)?, 0);

  // 拒絕已關閉的描述符，避免把 -1 交給核心。
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### 套接字地址

`SockAddrBuf` 同時容納 Linux 的定長地址與 Darwin 的 `sin_len` 前綴，`from_addr`、`as_ptr`、`addr_len` 與 `to_addr` 涵蓋 bind、connect、accept 與名稱查詢。地址儲存按需初始化：`from_addr` 只寫入活躍變體，`to_addr` 依長度只讀取已寫入的前綴，發送路徑不再清空儲存尾端。

### 套接字調優

`net` 模組提供地址編碼與整數選項的基礎函式；`net_ext` 在其上實現保活、linger、廣播、TTL、IPv4 組播、`sock_fionread` 與 `sock_peer`。`apply_sock_cfg` 將 `SockCfg` 套用到描述符，`connect_in_progress` 與 `take_sock_error` 處理非同步連線建立；啟用 `udp` 後另提供 `set_sock_tos` / `set_sock_ttl`，依地址族寫入 IPv4 或 IPv6 欄位。

### 數據報卸載

`UdpAux` 快取每個 Linux 數據報套接字的 `UDP_SEGMENT` 偵測狀態：`GSO_OFF` 表示核心拒絕或已關閉，`GSO_STUCK` 表示中性重設失敗、核心從此按偵測段長切分；兩種狀態都視為停用，`gso_max_seg` 分別回傳 1 與 `GSO_PROBE_SEG`。`set_gro` 開關接收側合併，核心未實作該選項時維持原有行為。

### 系統呼叫重試

`retry_eintr` 在返回 `EINTR` 時重跑閉包，`retry_eintr_size` 處理返回 `isize` 的系統呼叫；其他錯誤立即以 `IoError` 返回，`interrupted` 與 `would_block` 用於區分重試與就緒。

### 描述符輔助

`check_raw_fd` 在交給核心前拒絕已關閉的描述符，`set_cloexec` 把描述符標記為關閉即釋放。

### 描述符傳遞

`uds_pass` 模組封裝 `SCM_RIGHTS` 描述符傳遞：`CmsgPassBuf` 提供詞對齊的控制緩衝，單則訊息最多可攜帶契約中定義的 `MAX_PASS_FD` 個描述符。`validate_send_pass` 與 `validate_recv_pass` 在進入系統呼叫前校驗有效載荷長度、句柄清單與接收容量；`fill_pass_cmsg` 將 `SCM_RIGHTS` 訊息寫入 `CmsgPassBuf`，不再做第二次邊界檢查；`extract_pass_fd_li` 提取描述符並在非 Linux 平台標記 `FD_CLOEXEC`，遇到 `MSG_CTRUNC` 截斷或非同步取消（`close_pass_fd_li`）時，以 O(1) 空間、零堆配置關閉已安裝的描述符。

### 弱鉤子註冊表

`AuxList` 使用 `Weak<dyn AuxDrain>` 註冊排空鉤子，`register` 負責加入，`take_live` 升級存活鉤子，`give_back` 負責歸還，`reclaim_idle` 依照容量剪除已失效的項目，`has_idle_capacity` 供事件迴圈判斷是否需要排空，`wake_li` 則在借用結束後執行回調。
