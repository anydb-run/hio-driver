# hio_epoll

hio 執行時的 Linux 就緒型後端。它以單個 `epoll` 描述元承載單核事件迴圈，提供跨執行緒喚醒、拓撲與時鐘、套接字就緒管理、TCP、UDP、Unix 域套接字、檔案操作、訊號監聽與 `sendfile` 發送。

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) 可以直接使用本 crate，也可以在自動模式下，當核心不支援 `io_uring`（例如低於 5.1）或容器權限受限時，回退至本 crate。兩者共用同一套公開類型與 [hio_trait](https://docs.rs/hio_trait) 驅動契約，上層協定無需感知實際後端。

`epoll` 不能驅動常規檔案，涉及磁碟的呼叫交給按需啟動的共用磁碟池執行緒，完成事件隨喚醒回到事件迴圈。

## 核心特點

- 單描述元事件迴圈：`epoll_create1` 建立迴圈，`epoll_pwait2` 以奈秒逾時收割就緒（舊核心回退到向上取整毫秒的 `epoll_wait`），單輪最多 128 個事件，閒回收後保留 32 個槽位。
- 邊緣觸發：套接字收養時註冊一次 `EPOLLIN | EPOLLET | EPOLLRDHUP` 讀興趣，讀側邊緣只回報真正的狀態跳變。`EPOLLET` 按註冊項生效而非按事件位生效，因此寫興趣 `EPOLLOUT` 也是邊緣觸發：它在寫者第一次停駐時併入同一個註冊並常駐，此後每次寫入遇到 `EAGAIN` 由核心回報新的可寫邊緣，穩態寫入停止等待不再產生 `EPOLL_CTL_MOD`。每個套接字記錄核心已登記的興趣模式，只在首次配備時改動註冊；修改失敗會清除快取的就緒位並將錯誤交給下一次等待，絕不當作就緒。
- 讀側就緒快取門控：一次讀取短於緩衝容量時證明套接字已排空，立刻清除 `RD_READY` / `RD_ASSUMED`，下一次接收停在 `epoll_pwait2`；讀滿整窗時保留快取位，邊沿觸發的核心不會再為同一可讀狀態重複上報，快取位讓下一次接收直接進入核心而不會永久停駐。零位元組結果（對端半關閉）也保留快取位，後續讀取繼續直接回傳 0。模組文件寫明了這條「排空到 `EAGAIN` 或保留滿窗」的不變式。
- 就緒快取與代際校驗：句柄包裝共享引擎的 [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock`，直接持有 `Rc<SockReady>`，熱路徑讀取快取位，不借用驅動也不查表；`SockReadyTable` 為每個槽位校驗 `ReadyKey` 代際，遲到的內核事件不會命中已釋放或複用的槽位。
- 半關閉與過期錯誤隔離：`EPOLLRDHUP` 記為 `RD_EOF`，只表示對端關閉寫側，不喚醒寫等待；遇到 `WouldBlock` 時清除快取位與過期的 `RD_ERR`，仍然存在的錯誤由下一次 `EPOLLERR` 上報。
- 無訊號發送：`send` 路徑統一帶 `MSG_NOSIGNAL`，對端重置以錯誤回傳，不產生 `SIGPIPE`。
- 套接字忙碌輪詢：`DriverCfg.net_busy_poll_us` 非零時，收養套接字（含 `sock_from_std_tcp` / `sock_from_std_udp`）一次性設定 `SO_BUSY_POLL`，並按呼叫執行緒當前所在核心設定 `SO_INCOMING_CPU`，讓網路堆疊把該套接字的收包軟中斷留在同一核心。核心不支援或拒絕任一選項時僅保持預設中断路徑，收養仍然成功。
- 跨執行緒喚醒：`EpollWake` 由 `eventfd` 與共用 `AwakeFlag` 組成。目標迴圈執行中只置旗標，目標即將休眠時才寫計數器；迴圈關閉後的喚醒為空操作。
- 乾淨輪零借用：訊號布防狀態快取在 `EpollDriver` 上，沒有監聽時整輪跳過訊號狀態借用；四條執行緒本機延遲釋放佇列先判空，空輪不做弱參考降級也不取佇列借用。
- 世代槽表複用：目錄 / 程序 / 原始描述元監聽與掛載監聽的槽位由 [hio_slab](https://docs.rs/hio_slab) 的 `GenSlab` 維護，按索引與世代 O(1) 定位，遲到的核心事件不會命中已釋放或複用的槽位。
- 共享監聽常駐註冊：驅動自有的目錄監聽共享一個 `inotify` 描述符，首次使用時註冊一次，之後只重武裝一次性興趣，等待結束不再增刪內核註冊；外部 `LinuxDirWatch` 每次等待以獨立槽位註冊自己的描述符，關閉即隨描述符釋放，多路並發各有 waker；延遲釋放隊列攜帶描述符所有權，遲到的註銷不會誤刪複用同號的新註冊。
- 重用共用底座：[hio_posix](https://docs.rs/hio_posix) 提供檔案執行緒池與套接字輔助，[hio_linux_sys](https://docs.rs/hio_linux_sys) 提供拓撲、時鐘、訊號引擎、批次目錄掃描、程序派生、共用記憶體、檔案監聽與原始描述元輪詢，兩個 Linux 後端共用同一份實作。
- 內核內零拷贝：同時開啟 `fs` 與 `tcp` 時實現 `SendFileHost`，經 `libc::sendfile` 把檔案區間送入流式套接字，單次上限由該鉤子的 `TRANSFER_MAX` 給出（1 MiB）；每塊調用前先查快取可寫位，未就緒才停駐，發送緩衝滿後由下一輪寫就緒續傳。
- 同步析構：`EpollSock` 的 `Drop` 在呼叫執行緒取消安全地註銷興趣、歸還槽位、關閉描述元並喚醒停駐任務；`EpollFile` 以 `Rc<OwnedFd>` 共用描述元，在途操作各持複製，最後一個持有者關閉。上層經預設的 `sock_drop` / `file_drop` 直接丟棄句柄，釋放不派發任務。
- 正交特性切片：`net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` 各自門控，按需引入對應原語；非 Linux 目標仍可編譯。

## 特性門控

- 預設空特性：`EpollPlatform`、`EpollDriver`、`EpollWake`
- `net`（連帶開啟 `hio_posix/net`、`hio_reactor/net`、`hio_buf`）：`UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、套接字就緒狀態與 `NetDriver` / `NetStdDriver`
- `tcp`（連帶開啟 `net`、`hio_posix/tcp`、`hio_reactor/tcp`）：`TcpDriver` 實現、向量收發、按自適應尺寸類租塊的託管收包
- `udp`（同時啟用 `net`、`hio_posix/udp`、`hio_reactor/udp`）：`UdpDriver` 實作、批次收發、ECN 收發與分段傳送
- `uds`（同時啟用 `net`、`hio_posix/uds`、`hio_reactor/uds`）：`UdsDriver` 實作、路徑與抽象命名空間套接字
- `fs`（同時啟用 `hio_posix/fs`、`hio_linux_sys/fs`、`hio_fsblock`）：`EpollFile`、`FsDriver`、`FsExtDriver`，共用 [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) 引擎
- `ktls`（同時啟用 `hio_linux_sys/ktls`）：與啟用 `tcp` 時 `EpollSock` 實作 `AsKtlsFd`，`ktls_supported` 回報偵測結果，`install_ktls` 經 `install_ktls_stream` 安裝收發金鑰
- `signal`（同時啟用 `hio_posix/signal`、`hio_linux_sys/signal`）：`SignalDriver`，訊號句柄為 hio_linux_sys 的 `LinuxSignal`
- `shm`（同時啟用 `hio_linux_sys/shm`）：`ShmDriver` 與 `EpollShm`
- `proc`（同時啟用 `hio_linux_sys/proc`）：`ProcSpawnDriver`、`proc_spawn` 與 `proc_kill`
- `tty`（同時啟用 `hio_posix/tty`）：`TtyDriver` 與 `EpollRawGuard`
- `watch`（同時啟用 `hio_linux_sys/watch`）：`WatchDriver`、目錄監聽、程序結束等待、原始描述子等待與掛載表監聽 `EpollMountWatch`

同時開啟 `fs` 與 `tcp` 時，`EpollDriver` 額外實作 `SendFileHost` 與 `SendFileDriver`。

## 檔案佈局

- `src/lib.rs`：模組組織、特性門控與 crate 根公開匯出。
- `src/epoll/`：`EpollPlatform`、`EpollDriver`、`epoll` 事件迴路、共享就緒狀態 `ReactorInner`、輔助排空與 `hio_slab::DeferQueue` 延遲佇列（寫入興趣變更、套接字/監聽釋放）。
- `src/wake.rs`：`eventfd` 與 `AwakeFlag` 組成的 `EpollWake`。
- `src/net.rs`：`UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、`ReactorHost` 實作、`NetDriver` / `NetStdDriver` 到共用引擎的轉發，以及讀側就緒快取門控（`note_stream_read`）。
- `src/tcp.rs`：`TcpDriver` 轉發與 `StreamVecHost` 的 `MSG_NOSIGNAL` 散列發送。
- `src/udp.rs`：`UdpDriver` 轉發與 `UdpBatchHost` 的逐包回退。
- `src/uds.rs`：`UdsDriver` 轉發；路徑與抽象命名空間由共用引擎編碼。
- `src/fs.rs`：不透明 `EpollFile` 句柄、`FsBlockHost` 綁定與 `FsDriver` 轉發；通用操作由 `hio_fsblock::op` 提供。
- `src/fs_ext.rs`：`FsExtDriver`、分散聚集讀寫、區間鎖、連結與時間戳。
- `src/fs_bulk.rs`：把 hio_linux_sys 的批次目錄掃描與卷資訊查詢交給磁碟池執行。
- `src/signal.rs`：`SignalDriver`，連接 hio_linux_sys 的程序級訊號註冊表。
- `src/watch.rs`：`WatchDriver` 與基於 `GenSlab` 的令牌槽表；目錄、程序結束與原始描述元等待。
- `src/mount.rs`：掛載表監聽 `EpollMountWatch` 與基於 `GenSlab` 的掛載槽表；同一監聽上的多路等待各有一條 `hio_slab::wait::WaitSet` 登記，取消時只移除自身，事件到達時喚醒全部存活等待。
- `src/proc.rs`：`ProcSpawnDriver`，綁定 hio_linux_sys 的程序派生實作。
- `src/shm.rs`：`ShmDriver` 與 `EpollShm`。
- `src/splice.rs`：`SendFileHost` 實作，單次上限 1 MiB 與一次 `libc::sendfile`；`SendFileDriver` 轉發至共享骨架 `send_file_range`，重試與退避在 hio_reactor。
- `src/net_ext.rs`：`NetExtDriver` 的套接字調優與原生句柄匯出。
- `src/uds_pass.rs`：多描述元傳遞，`MAX_PASS_FD` 與收發輔助來自共用引擎。
- `src/tty.rs`：終端原始模式與尺寸讀寫。
- `tests/unit/`：`net.rs`、`mount.rs`、`watch.rs` 與 `epoll.rs` 覆蓋就緒門控、槽表與延遲佇列；整合測試位於 `tests/` 根目錄。
- 拓撲與時鐘由 hio_linux_sys 提供，本 crate 不重複匯出。

## 使用與介面

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // 其他執行緒可複製 EpollWake 後呼叫 wake。
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### 基礎驅動與跨執行緒喚醒

- `EpollPlatform` 實作 `Platform`：`probe_topo` 回傳 hio_linux_sys 的 `LinuxTopo`，`new_driver` 建立綁定當前執行緒的 `Rc<EpollDriver>` 與可跨執行緒複製的 `EpollWake`。`EpollDriver::new` 為私有，建構統一走該入口。
- `EpollDriver` 實作 `IoDriver`：`flush_submit`（就緒模型沒有提交佇列，回傳本輪已鎖存的訊號投遞數）、`submit_wait`、`reclaim_idle`、`has_dirty_reclaim`、`raw_poll_handle`（回傳 `epoll` 描述元）與 `local_wake`。
- `EpollDriver::cfg()` 傳回生效的 `DriverCfg`：建構前先校驗參數，`SqPoll`、`IoPoll` 與 `napi` 歸一化為中斷等待，套接字忙輪詢預算與 `setup_tier` 原樣保留；`register_aux_drain` 註冊弱引用輔助排空鉤子；開啟 `fs` 後，`fs_pool_started` 與 `fs_pool` 分別報告並啟動本循環的磁碟池。
- `EpollWake` 實作 `RemoteWake`，`wake` 可在任意執行緒呼叫。句柄由 `new_driver` 產生，複製共用同一 `eventfd`；迴圈關閉後呼叫變為空操作。
- `hio_posix::aux::AuxDrain::drain` 回傳本輪處理的項目數。`submit_wait` 在休眠前與回傳後各排空一次已註冊來源，核心執行緒推入的項目無需等待定時器。

### 拓撲與時鐘

- hio_linux_sys 的 `LinuxTopo` 實作 `Topology`，讀取允許使用的邏輯 CPU 並提供 `pin_current`、`pin_verify` 綁核。
- hio_linux_sys 的 `LinuxClock` 實作 `Clock`，`now_ns` 讀取單調時鐘；`mono_now_ns` 回傳同一時鐘的奈秒時間戳。
- `platform::IS_NATIVE` 標明當前建置是否針對 Linux 平台。

### 套接字與緩衝區

需開啟 `net` 特性。

- `UnboundSock` 封裝尚未歸屬某個迴圈的描述元，實作 `AsRawFd` 與 `AsFd`，可用 `domain`、`sock_type` 查看協定族與型別，並按值遷移到目標核心。
- `EpollSock` 是已被迴圈收養的套接字，提供 `raw_fd`、`domain`、`sock_type` 與 `AsRawFd`。該型別不可跨執行緒；關閉後 `raw_fd` 回傳 `-1`。
- `EpollBufPool` 與 `EpollManagedBuf` 分別是 [hio_buf](https://docs.rs/hio_buf) 中 `ManagedBufPool` 與 `ManagedBuf` 的型別別名，與其它後端共用同一實作。
- `EpollDriver` 實作 `NetDriver`：`sock_open`、`sock_adopt`、`buf_pool_new`、`sock_close` 與預設的 `sock_drop`；另實作 `NetStdDriver`，提供 `sock_from_std_tcp` 與 `sock_from_std_udp`。
- 新建描述元統一設為非封鎖與 `FD_CLOEXEC`，並按 `SockCfg` 套用位址重用、收發緩衝與 `IPV6_V6ONLY` 等選項。

### TCP 與發送檔案

需開啟 `tcp` 特性。

- `EpollDriver` 實作 `TcpDriver`：`tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` 與 `tcp_shutdown`。
- `tcp_connect_with` 先完成普通建連再發送首包；非同步建連以可寫就緒為訊號，並用 `SO_ERROR` 區分成功與拒絕。
- `tcp_recv_managed` 只接受核心投遞的讀就緒，按每套接字 3 位自適應尺寸類（K1/K2/K4/K16/K64，初始 K4）租用池塊：讀滿塊容量時升一檔，連續短讀後降一檔，`EAGAIN` 保持檔位。熱路徑不再呼叫 `FIONREAD`，也不再需要 `MSG_PEEK` 覆核陳舊邊沿；`FIONREAD` 僅保留為 `NetExtDriver::sock_fionread` 公開能力查詢介面。
- 向量接收使用 `readv`、向量發送使用帶 `MSG_NOSIGNAL` 的 `sendmsg`，16 個以內 `iovec` 放在棧上，超出後移到堆並受 `UIO_MAXIOV` 限制。`tcp_send_zc` 在 `epoll` 上沒有零拷貝路徑，與 `tcp_send` 相同。
- 同時開啟 `fs` 與 `tcp` 時，`SendFileDriver::send_file_raw` 會把檔案區間交給共用骨架 `send_file_range`，校驗、可寫位階避與錯誤分類都在 hio_reactor，本 crate 只做一次 `sendfile`。零長度會在截取前回傳 `Ok(0)`，`sendfile` 會把它解釋成傳送到檔案結尾；長度依 `i64` 可表示區間截斷，偏移越界只在長度大於零時回報錯誤。
- 開啟 `ktls` 後，`EpollSock` 的 `AsKtlsFd` 實作以 `ktls_supported` 報告 `probe_kernel_tls` 的快取結果，`install_ktls` 經 `install_ktls_stream` 拒絕非串流式句柄後安裝收發金鑰；`EpollDriver` 的能力位 `ktls` 等於 `all(tcp, ktls)`，未開啟時為假。

### UDP 傳輸

需開啟 `udp` 特性。

- `EpollDriver` 實作 `UdpDriver`：同步設定 `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`；非同步收發 `udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`；非阻塞快路徑 `try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`。
- 單批上限由批次容量決定。批次收發優先用一次 `recvmmsg`、`sendmmsg` 完成整批，核心未實作時回退為逐包 `recvmsg`、`sendmsg`。
- `set_gro` 設定 `UDP_GRO`；`gso_max_seg` 以一次試探設定偵測 `UDP_SEGMENT` 支援，依地址族回傳負載上限（IPv4 65507、IPv6 65487），偵測失敗或重設失敗時回傳 1；`udp_send_gso` 將分段合併進一次帶 `UDP_SEGMENT` 的 `sendmsg`，段數受分段容量約束。
- 已連接套接字的目的位址由收養與 `udp_connect` 快取的對端校驗，批次發送不逐批呼叫 `getpeername`；目的位址不匹配時仍按 `EISCONN` 拒絕。

### Unix 域套接字

需開啟 `uds` 特性。

- `EpollDriver` 實作 `UdsDriver`：`uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` 與 `uds_shutdown`，支援檔案系統路徑與首位元組為 NUL 的抽象名稱。
- `uds_bind` 遇到 `EADDRINUSE` 時先探測路徑；只有仍為套接字檔案且拒絕連接的陳舊項目會被刪除後重試，活動監聽者與普通檔案保持原樣。

### 檔案操作

需開啟 `fs` 特性。

- `EpollFile` 提供 `raw_fd`、`AsRawFd` 與 `Debug`。關閉後 `raw_fd` 回傳 `-1`。
- `EpollDriver` 實作 `FsDriver`：`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、預設的 `file_drop`，以及 `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- `file_open` 支援 `O_DIRECT` 與關閉快取的提示；定位讀寫使用 `pread` 與 `pwrite`，不移動共用檔案游標；`file_sync` 的 `SyncMode::Data` 與 `Barrier` 走 `fdatasync`，`Full` 走 `fsync`。
- `EpollDriver` 實作 `FsExtDriver`：`file_from_raw`、`file_readv_at`、`file_writev_at`、`file_try_lock_range`、`file_unlock_range`、`fs_read_link`、`fs_symlink`、`fs_hard_link` 與 `fs_set_time`。

### 訊號

需開啟 `signal` 特性。

- `EpollDriver` 實作 `SignalDriver`，`Cap::signal` 為 `POSIX_SUPPORTED`，並提供 `signal_open`、`signal_next` 與 `signal_close`；訊號句柄就是 `hio_linux_sys::signal::LinuxSignal`，與 `io_uring` 後端共用同一份程序級訊號註冊與處理器。
- 布防狀態快取在驅動上，`signal_open` 置真、`signal_close` 與關閉迴圈時按真實狀態刷新；沒有監聽的輪次不借用訊號狀態。

### 跨平台建置

非 Linux 目標下 crate 主體為空，驅動、網路、檔案與訊號型別都不存在。上層工作區因此可以在 macOS、Windows 等環境完成跨平台編譯與檢查。
