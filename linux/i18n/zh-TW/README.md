# hio_linux

hio 執行時的 Linux 後端，同時提供 `io_uring` 完成型事件循環與 `epoll` 就緒型事件循環，向單核執行循環提供拓撲探測、跨執行緒喚醒、固定檔案槽位、TCP、核心 TLS、UDP 批處理與分段聚合、Unix 域插槽及檔案非同步原語。

一份發布物按執行環境自動選擇後端：新核心走 `io_uring`，舊核心或受限容器回落 `epoll`。兩種循環共用同一套公開型別，`LinuxDriver` 與各句柄都是編譯期後端的列舉，協定層無需感知實際實作。

完成型核心請求在回傳前一直持有緩衝區與描述狀態，普通系統執行緒又不隸屬任何環。`hio_linux` 將環執行個體、在途槽與緩衝池固定於單一工作核心，僅跨執行緒共享喚醒句柄 `LinuxWake`；喚醒優先走共享原子清醒旗標，同程序工作核心可直接透過訊息環投遞完成事件。

## 核心特點

- 雙後端自動適配：`LinuxBackend` 區分自動、強制 `io_uring` 與強制 `epoll`；自動模式將探測結論存入程序層級三態快取（未知、可用、不可用）。未知時先查 `io_uring_disabled` 再實際建環，成功記為可用、能力拒絕記為不可用；可用時直接建環，執行期間被停用則改記為不可用；不可用時直接走 `epoll`。瞬時資源短缺僅回落，不修改快取。
- 失敗即回落：`io_uring_setup` 回傳 `ENOSYS`、`EPERM`、`EACCES` 或 `EINVAL` 時記為永久不可用並切換至 `epoll`；`io_uring_disabled=2` 的系統不探測。瞬時短缺以外的其餘錯誤原樣上拋且不在快取。
- 句柄跨後端即時報錯：將 `epoll` 循環的插槽或檔案交給 `io_uring` 驅動會得到 `InvalidInput`，不會觸碰不屬於該循環的描述符。
- 零包裝核心介面：提交佇列項、完成佇列項與共享環頭依核心 ABI 逐位元組映射，由編譯期尺寸與偏移斷言校驗，不經第三方包裝函式庫。
- 漸進特性協商：環初始化依核心版本支援程度回退 `EINVAL` 標誌，操作碼探測與環描述符註冊均盡力啟用並在缺失時退回通用路徑。
- 混合跨核心喚醒：`LinuxWake` 持有清醒標誌、`eventfd` 與目標環描述符；目標核心未休眠時不觸發系統呼叫，跨工作核心優先走 `IORING_OP_MSG_RING` 零句柄投递，普通執行緒回退 `eventfd`。
- 非同步取消與孤兒回收：`OpFuture` 在在途狀態被丟棄時移交緩衝所有權至槽上下文並排隊非同步取消，核心延遲回傳後再釋放緩衝區、緩衝環借塊或新接收描述符。
- 單次提交等待：喚醒輪詢與暫存提交隨同一個 `submit_and_wait(1, ...)` 進入核心，等待輪次不再為提交多付一次系統呼叫。
- 重用臨時緩衝：短路徑開啟與小型分散聚集共用驅動內的 `ScratchPool`，路徑緩衝與 `iovec` 表隨輪次重用，閒置時按保留上限節流回收。
- 單次槽位查找：完成事件用一次 `get_checked_mut` 同時驗證世代並取得槽位，已釋放或過期的完成直接丟棄，不重複查表。
- 同步析構：`LinuxFile` 與 `LinuxSock` 共用單核 `Rc<OwnedFd>`，在途操作各持克隆；`Drop` 經預設 `file_drop` / `sock_drop` 於呼叫執行緒取消安全地釋放，不排隊任務。
- 條件化閒置回收：`has_dirty_reclaim` 只在 slab 出現可回收頁、註冊了回收掛鉤或暫存緩衝超出保留上限時置真，空轉循環因此可以無限阻塞而不空轉。
- 正交特性切片：`uring`、`poll` 與 `net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` 各自獨立門控編譯；非 Linux 目標編譯為空函式庫，確保上層工作區可完成跨平台檢查。
- 硬體與環境偵測：拓撲共享偵測會在單次遍歷中讀取每個允許 CPU 的 `cpu_capacity`，快照會直接提供最終的 Perf/Eff 分類（`/sys/devices/cpu_atom/cpus` 清單與 `cpu_capacity` 極值；若兩者皆無資訊，則視為 Perf）；`tune` 模組會沿著本進程 cgroup v2 的 `cpu.max`（或 v1 `cpu,cpuacct` 掛載下的 `cpu.cfs_quota_us`）祖先鏈判斷 CPU 配額，並從 ACPI 平台檔位或電池狀態判斷低功耗模式；`ProfileEnv` 由 `hio` 的執行組建器組裝，只攜帶基礎頁大小與預設值，而配額、低功耗與拓撲快照則在推導 `HardwareProfile` 時折算。`probe_eff_cpu_li` 會在單次偵測內提供能效核心清單，`confine_eff_cpu` 會將阻塞 worker 限制在該集合上，`bind_local_numa` 則為第一個允許核心的 NUMA 節點設定 `MPOL_PREFERRED`；已持有拓撲的呼叫方應改用 `bind_local_numa_node` 直接指定節點；若內核不支援、權限不足或節點超出範圍，則回傳 `false` 而不會失敗。
- 共用 Linux 原語：拓撲、時鐘、訊號引擎、批次目錄掃描、程序衍生、共用記憶體、檔案監聽與核心 TLS 由 [hio_linux_sys](https://docs.rs/hio_linux_sys) 集中實作，本 crate 僅做契約綁定與重新匯出。

## 特性門控

- 預設功能（`uring`、`poll`）：雙後端可選擇
- `uring`（同時開啟 `hio_uring`）：`io_uring` 完成型迴圈與 `hio_uring` 的原始環操作碼常數
- `poll`（同時開啟 `hio_epoll`）：`epoll` 就緒型迴圈
- `net`（同時開啟 `hio_posix/net`、雙後端 `net`）：雙後端共用的 `UnboundSock`、`LinuxSock`、`LinuxBufPool`、`LinuxManagedBuf`、`LinuxManagedBufRaw`；`io_uring` 固定檔案槽位表
- `tcp`（同時開啟 `net`、`hio_posix/tcp`、雙後端 `tcp`）：`TcpDriver`；`io_uring` 緩衝環托管收包（含 `ENOBUFS` 補充）與 `SEND_ZC`，`epoll` 就緒驅動收發
- `ktls`（同時開啟 `hio_linux_sys/ktls`）：`SOL_TLS` / `TCP_ULP` 金鑰安裝；同時開啟 `tcp` 時，`LinuxSock` 會實作 `AsKtlsFd`，開啟本功能後 `ktls_supported` 會回報偵測結果，`install_ktls` 會透過 `install_ktls_stream` 安裝收發金鑰
- `udp`（同時開啟 `net`、`hio_posix/udp`、雙後端 `udp`）：`UdpDriver`、批次收發、`set_ttl` / `dont_frag_ok` 與非阻塞突發快路徑；`io_uring` 另支援 GSO/GRO 分段聚合
- `uds`（同時開啟 `net`、`hio_posix/uds`、雙後端 `uds`）：`UdsDriver` 實作、`AF_UNIX` 路徑與抽象套接字非同步建立連線及收發
- `fs`（同時開啟 `hio_posix/fs`、`hio_linux_sys/fs`、雙後端 `fs`）：`LinuxFile`、`FsDriver` 定點讀寫、`O_DIRECT`、`fsync`/`fdatasync`、預分配與目錄管理
- `signal`（同時開啟 `hio_posix/signal`、`hio_linux_sys/signal`、雙後端 `signal`）：`SignalDriver`、`LinuxSignal`；雙後端共用 `sigaction` 處理器與喚醒描述字槽位
- `shm`（同時開啟 `hio_linux_sys/shm`、雙後端 `shm`）：`ShmDriver` 與 `LinuxShm`
- `proc`（同時開啟 `hio_linux_sys/proc`、雙後端 `proc`）：`ProcSpawnDriver`、`proc_spawn` 與 `proc_kill`
- `tty`（同時開啟 `hio_posix/tty`、雙後端 `tty`）：`TtyDriver` 與 `PosixRawGuard`
- `watch`（同時開啟 `hio_linux_sys/watch`、雙後端 `watch`）：`WatchDriver`、目錄監聽、進程結束等待、原始描述字等待與 `LinuxMountWatch` / `LinuxMountWatchHandle`

至少需要 `uring` 或 `poll` 之一，否則 Linux 目標編譯失敗。同時開啟 `fs` 與 `tcp` 時，`LinuxDriver` 額外實作 `SendFileDriver`：`io_uring` 走管線池 `splice`，`epoll` 走 `sendfile`。

## 檔案佈局

本 crate 僅保留後端選擇與便攜句柄層，兩種事件循環的實作位於各自的後端 crate。

- `src/lib.rs`：模組組織、特性門控與 crate 根公開匯出。
- `src/tune.rs`：P/E 核心型別與能效核心列表、cgroup CPU 配額、低耗電狀態與 NUMA 本機綁定探測。
- `src/select/mod.rs`：`LinuxBackend` 選擇、單次偵測、`LinuxDriver` / `LinuxWake` / `LinuxPlatform` 與各句柄列舉的契約轉發；`forward!`、`forward_pair!`、`forward_async_triple!` 等聲明式宏會依變體生成轉發實作。
- `src/select/cache.rs`：進程級 `io_uring` 可用性三態快取（未知、可用、不可用），各工作核心共用同一次偵測結論。
- `src/select/fut.rs`：依後端直接投遞 future，不包覆一層協程，省去多一輪輪詢與重複的狀態機。
- `src/select/net.rs`：雙後端共用的 `UnboundSock`、`LinuxSock`、`LinuxBufPool`、`LinuxManagedBuf` / `LinuxManagedBufRaw`，以及 `LinuxSock` 的 `AsKtlsFd` 依金鑰安裝。
- `src/select/tcp.rs`、`udp.rs`、`uds.rs`、`fs.rs`、`ext.rs`、`mount.rs`：將各驅動契約依目前後端轉發至 `io_uring` 或 `epoll`。
- 拓撲、時鐘、訊號引擎、批次目錄掃描、程序派生、共用記憶體、檔案監聽與核心 TLS 由 hio_linux_sys 實作，crate 根僅重新匯出 `LinuxTopo`、`LinuxClock`、`mono_now_ns`、`LinuxSignal`、`LinuxShm`、`LinuxDirWatch`、`LinuxMountWatch`、`LinuxMountWatchHandle` 與 kTLS 介面。
- `io_uring` 完成型實作（核心 ABI、環、取消、喚醒、插槽、緩衝環與檔案原語）位於 [hio_uring](https://docs.rs/hio_uring)。
- `epoll` 就緒型實作位於 [hio_epoll](https://docs.rs/hio_epoll)。
- `examples/wake_cancel.rs`：跨執行緒喚醒、非同步空操作與逾時緩衝歸還演示。

## 使用與介面

以下完整可執行範例對應 `examples/wake_cancel.rs`：

```rust
//! 單一 Linux 事件循環上的混合喚醒、非同步空操作與逾時緩衝歸還。

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// io_uring 迴圈。
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// 執行示範。
  pub fn run() -> io::Result<()> {
    // 原始空操作與逾時槽位僅存在於完成型後端。
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // 普通系統執行緒不持有環，因此只能調高事件計數。
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // 非同步空操作經同一個循環完成。
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // 逾時保持緩衝存活，到期後原樣歸還。
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### 後端選擇

- `LinuxBackend::Auto` 預設自動探測：環境變數 `HIO_LINUX_BACKEND` 優先，其次讀取 `/proc/sys/kernel/io_uring_disabled`，最後用一次真實的 `io_uring_setup` 驗證；成功建立的環直接投入運用，不額外建立探測環。
- `HIO_LINUX_BACKEND` 接受 `auto`、`uring`、`io_uring`、`epoll` 與 `poll`，其他取值回傳 `InvalidInput`。
- `LinuxDriver::with_backend` 可顯式強制後端；請求未編譯進來的後端回傳 `Unsupported`。
- `LinuxDriver::backend` 回傳實際使用的 `IoUring` 或 `Epoll`。
- `LinuxPlatform::new_driver` 等價於 `LinuxDriver::new`，使用自動模式。

### 基礎驅動與跨核心喚醒

- `LinuxPlatform` 實現 `Platform`，透過 `new_driver` 建立綁定目前執行緒的 `Rc<LinuxDriver>` 與可跨執行緒傳遞的 `LinuxWake`。
- `LinuxDriver` 實作 `IoDriver`（`submit_wait`、`flush_submit`、`reclaim_idle`、`has_dirty_reclaim`、`local_wake`），並提供 `cfg`、`live_slot_cnt`、`as_uring` 與 `as_epoll`。完成型方法與環觀測方法（`nop`、`timeout_with_buf`、`submit_nop`、`submit_poll_in`、`take_slot_res`、`setup_flag`、`feat_flag`、`supports_op`、`ring_registered`、`no_iowait`、`live_page_cnt`、`msg_wake_cnt`、`event_wake_cnt`）屬於具體迴圈，透過 `as_uring()` 取得 `UringDriver` 後再呼叫。
- `LinuxWake` 實作 `RemoteWake`，`wake` 供普通執行緒使用，`wake_from_core` 在呼叫執行緒持有驅動且兩端都是 `io_uring` 時優先走訊息環直投，否則回退 `eventfd`。

### 拓撲探測與時鐘

- `LinuxTopo` 實現 `Topology`，讀取系統 CPU、NUMA 節點、超執行緒組與 cpuset/cgroup 限制並提供核心親和性綁定。
- `LinuxClock` 實現 `Clock`，`mono_now_ns` 回傳單調奈秒時間戳。
- `platform::IS_NATIVE` 標明目前建置是否面向 Linux 平台。

### 通用套接字與固定檔案表

需開啟 `net` 特性。

- `UnboundSock` 封裝尚未綁定到具體事件循環的底層插槽描述符（實作 `AsRawFd` 與 `AsFd`，`domain` / `sock_type` 檢視協定族與型別），可透過 `sock_adopt` 遷移至目標核心。
- `LinuxSock` 由 `io_uring` 或 `epoll` 變體組成，提供 `raw_fd`、`domain`、`sock_type` 與 `detach_fd`；`io_uring` 變體另有固定檔案槽位索引 `fixed_idx`，隨所有權析構自動註銷槽位並關閉描述符。
- `LinuxBufPool`、`LinuxManagedBuf` 與 `LinuxManagedBufRaw` 提供依頁面競技場管理的接收緩衝區，可觀測 `buf_cap`、`buf_len`、`live_buf_cnt`、`live_arena_cnt`、`mapped_byte_cnt`，並可直接 `alloc` 租用一塊（傳回 `IoResult`）；同時啟用 `tcp` 時 `io_uring` 變體另有 `pbuf_active`、`pbuf_inc` 與 `enobuf_cnt`，三個觀測值在 `epoll` 的池子上傳回 `None`（就緒型後端沒有 provided buffer ring），完成型池子始終傳回具體值；`epoll` 變體則經核心位元組提示按需租用。
- `LinuxDriver` 的兩種後端都實作 `NetDriver`（`sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close`、預設的 `sock_drop`）；固定檔案表觀測（`fixed_fd_cap`、`fixed_fd_live_cnt`、`fixed_fd_active`）在 `epoll` 下回傳零。

### TCP 傳輸與核心加密

- 開啟 `tcp` 特性後，`LinuxDriver` 實現 `TcpDriver`，涵蓋 `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`（支援 TFO 建連）、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` 與 `tcp_shutdown`。
- 同時啟用 `tcp` 與 `ktls` 時，匯出 `install_ktls_key`、`SOL_TLS`、`TCP_ULP`、`TLS_TX`/`TLS_RX`、`TLS_1_2_VERSION`/`TLS_1_3_VERSION`、`TLS_CIPHER_*` 常數與 `TlsCryptoInfo` 系列結構。`LinuxSock` 的 `AsKtlsFd` 實作以 `ktls_supported` 回報 `probe_kernel_tls` 的快取結果，`install_ktls` 經 `install_ktls_stream` 拒絕非串流式把手後注入收發金鑰。

### UDP 批次處理與分段聚合

需開啟 `udp` 特性。

- `LinuxDriver` 實作 `UdpDriver`，包含同步設定（`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`）、非同步單封包與批次收發（`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`）及非封鎖快速路徑（`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`）。
- 單批次上限由批次容量決定，GSO 單封包負載上限依協定族收斂至 IPv4 65507 位元組／原生 IPv6 65487 位元組（`gso_max_seg` 偵測失敗或降級後傳回 1）；核心不支援 `UDP_SEGMENT` 或超限傳回錯誤時，自動切分或切換 `sendmmsg` 路徑傳送。

### Unix 域套接字

需開啟 `uds` 特性。

- `LinuxDriver` 實現 `UdsDriver`，提供 `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` 與 `uds_shutdown`，支援路徑與抽象命名空間套接字。

### 檔案操作與零複製發送

- 開啟 `fs` 特性後匯出 `LinuxFile`（`raw_fd` 與 `AsRawFd`），`LinuxDriver` 實作 `FsDriver`，`Cap::direct_io` 為真、`file_open`、`file_read_at`、`file_write_at`、`file_sync`（`io_uring` 下 `SyncMode::Data` 與 `SyncMode::Barrier` 走 `IORING_FSYNC_DATASYNC`，`epoll` 下對應 `fdatasync`，`SyncMode::Full` 走 `fsync`）、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、預設的 `file_drop`，以及 `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- 同時開啟 `fs` 與 `tcp` 時，`LinuxDriver` 實作 `SendFileDriver::send_file_raw`：`io_uring` 快取核心內成對管線並透過 `splice` 非同步搬運檔案區間至串流式插槽，`epoll` 改用 `sendfile(2)` 完成同樣的零複製傳送。
- `io_uring` 支援固定緩衝：`register_buf_li` 以 `IoSliceRaw` 列表註冊 `IORING_REGISTER_BUFFERS`，`file_read_fixed_at` 與 `file_write_fixed_at` 依槽位索引走 `READ_FIXED` / `WRITE_FIXED`，省去每次傳輸的鎖頁開銷；`unregister_buf_li` 註銷，驅動析構時也會在關閉環之前自動註銷。
- `register_buf_li` 是 `unsafe` 方法：註冊期間緩衝區位址與長度必須保持有效，不能被釋放或重新分配。`epoll` 後端沒有固定緩衝表，註冊回傳 `Unsupported`，註銷為空操作。

### 非 Linux 交叉組建

非 Linux 目標下不匯出驅動、網路與檔案型別，crate 主體為空，確保上層工作區可在 macOS、Windows 等環境完成跨平台編譯與檢查。
