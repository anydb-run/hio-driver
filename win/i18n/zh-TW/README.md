[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio 執行時的 Windows 後端，面向 MSVC 工具鏈，直接基於完成埠與 Windows 11 `IoRing` 實現，向單核執行循環提供處理器組拓撲、跨執行緒喚醒、TCP、UDP、Unix 域套接字與檔案原語。

Windows 的完成埠不區分事件類型，一次等待可以同時收割多條完成記錄。`hio_win` 為每個循環建立並發度為 1 的私有埠，把提交、收割與喚醒收斂到同一執行緒；邏輯處理器超過 64 個時，親和性按處理器組編碼。檔案層在 Windows 11 上把 `IoRing` 的完成事件經 `NtAssociateWaitCompletionPacket` 匯入同一埠，舊核心與不支援的操作回退到 Overlapped。

## 核心特點

- 多處理器組：`WinTopo` 透過 `GetLogicalProcessorInformationEx` 讀取處理器核心、NUMA 節點與組親和性，並用 `GetProcessGroupAffinity` 過濾程序不可用的處理器；CPU 標識編碼為 `組號 << 6 | 組內位`，放置時呼叫 `SetThreadGroupAffinity`。
- 零分配完成槽位：每個在途操作佔用一個 64 位元組、快取行對齊的槽位，前 32 位元組正好覆蓋 64 位 `OVERLAPPED`，核心回傳的位址就是槽位位址；4KB 頁基底快取把位址解析回槽位，外來或過期位址被直接丟棄而不解引用。一次 `GetQueuedCompletionStatusEx` 最多收割 256 條記錄。
- 無系統呼叫喚醒：`WinWake` 以運行、已通知、閒置三態共享旗標協調發送方與目標循環；目標循環運行或已有待處理通知時只改原子旗標，僅當目標已進入閒置才用 `PostQueuedCompletionStatus` 投遞喚醒記錄。
- 擴充指標延遲解析：`AcceptEx`、`GetAcceptExSockaddrs`、`ConnectEx`、`TransmitFile`、`WSARecvMsg`、`WSASendMsg` 均按位址族在每個循環內查詢一次並快取結果，失敗也快取。初始化時以 `XP1_IFS_HANDLES` 探測各位址族，支援時設定 `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` 與 `FILE_SKIP_SET_EVENT_ON_HANDLE`，同步完成不再投遞記錄。
- 託管接收：`tcp_recv_managed` 先以零位元組 `WSARecv` 等待可讀，不佔用緩衝；隨後用 `FIONREAD` 讀取可讀位元組數，按提示借用最接近的尺寸類，再一次性讀入。
- UDP 分段與合併：`UDP_SEND_MSG_SIZE` 提供發送端分段（USO），單次最多 512 段，IPv4 載荷上限 65507 位元組、IPv6 為 65487 位元組；`UDP_RECV_MAX_COALESCED_SIZE` 開啟接收端合併（URO），`UDP_COALESCED_INFO` 與流量類別從 `WSAMSG` 控制緩衝區按邊界驗證解碼。套接字收養時以 `SIO_UDP_CONNRESET` 關閉 ICMP 埠不可達錯誤上報。
- Unix 域套接字：Windows 10 起的 `AF_UNIX` 串流套接字，路徑以 UTF-8 編碼並以 NUL 結尾，拒絕空路徑、抽象名稱、內部 NUL 與超長路徑；用戶端連線前先綁定三位元組空位址。`WSAEADDRINUSE` 時只刪除仍為重解析點且探測連線回傳 `WSAECONNREFUSED` 的陳舊套接字檔案。
- 檔案與目錄原語：Windows 11 的 `IoRing` 承擔定位讀寫與刷新，附加寫入、中繼資料操作與舊核心走 Overlapped；開啟逾時路徑、改寫長度、列舉目錄等阻塞呼叫交給首次使用時啟動的單執行緒 `FsOffload`。`TransmitFile` 把檔案區間送入套接字，單次上限 0x7FFF_FFFE 位元組。

## 特性門控

| 特性名稱     | 連帶開啟 | 新增能力                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| 預設空特性 | 無       | `WinPlatform`、`WinDriver`、`WinWake`、`WinTopo`、`WinClock`、`mono_now_ns`、`AuxDrain`、`WinError` |
| `net`      | 無       | `UnboundSock`、`WinSock`、`WinBufPool`、`WinManagedBuf`、`NetDriver` 實作                           |
| `tcp`      | `net`    | `TcpDriver` 實作、`AcceptEx`/`ConnectEx` 建連、向量收發、託管收包                                   |
| `udp`      | `net`    | `UdpDriver` 實作、64 包批次收發、USO/URO、ECN                                                         |
| `uds`      | `net`    | `UdsDriver` 實作、`AF_UNIX` 路徑編碼與陳舊路徑回收                                                  |
| `fs`       | 無       | `WinFile`、`IoRingSummary`、`FsDriver` 實作、`IoRing` 探測與 `FsOffload`                            |
| `signal`   | 無       | `WinSignal`、`SignalDriver` 實作、`simulate_ctrl_event`                                             |

同時開啟 `fs` 與 `tcp` 時，`WinDriver` 額外實作 `SendFileDriver`，並提供 `send_file_handle` 與 `send_file_raw`，用 `TransmitFile` 完成檔案到套接字的傳輸。

## 檔案佈局

- `src/lib.rs`：模組組織、特性門控與 crate 根公開匯出。
- `src/error.rs`：`WinError` 與到 `io::Error` 的轉換。
- `src/iocp.rs`：`WinPlatform`、`WinDriver`、`AuxDrain`、槽位表、頁位址快取與完成埠收割。
- `src/topo.rs`：`WinTopo`、處理器組與 NUMA 探測、`WinClock`、`mono_now_ns`。
- `src/wake.rs`：三態清醒旗標與 `PostQueuedCompletionStatus` 喚醒，實作 `WinWake`。
- `src/ioring.rs`：`IoRing` 動態載入、`IoRingBridge`、`IoRingSummary` 與等待完成包關聯。
- `src/net.rs`：`UnboundSock`、`WinSock`、`WinBufPool`、`WinManagedBuf`、Winsock 擴充快取與位址編碼。
- `src/tcp.rs`：`TcpDriver` 實作、`AcceptEx`/`ConnectEx`、向量收發、託管收包與 `TransmitFile`。
- `src/udp.rs`：`UdpDriver` 實作、批次收發、USO/URO 控制訊息與逐包回退。
- `src/uds.rs`：`UdsDriver` 實作、本地位址編碼與陳舊路徑回收。
- `src/fs.rs`：`WinFile`、`FsDriver`、`SendFileDriver`、`FsOffload` 與 Overlapped 檔案原語。
- `src/signal.rs`：主控台事件訂閱與 `WinSignal`。
- `examples/wake_cancel.rs`：跨執行緒喚醒、輔助排空、暫存提交與閒置回收演示。

## 使用與介面

以下完整可執行示例對應 `examples/wake_cancel.rs`：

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

### 基礎驅動與跨執行緒喚醒

- `WinPlatform` 實作 `Platform`，`probe_topo` 回傳 `WinTopo`，`new_driver` 建立綁定目前執行緒的 `Rc<WinDriver>` 與可跨執行緒傳遞的 `WinWake`；`WinDriver::new` 等價可用。
- `WinDriver` 實作 `IoDriver`：`flush_submit` 先排空輔助來源與信號投遞，開啟 `fs` 時再沖刷環形佇列；`submit_wait(None)` 等到完成、喚醒或信號，`Some(d)` 限定等待時長，零時長只做一次非阻塞收割；`reclaim_idle` 回收閒置槽位頁、孤兒載荷與過期弱掛鉤；另提供 `has_dirty_reclaim`、`raw_poll_handle` 與 `local_wake`。
- `WinDriver` 自帶 `cfg`、`iocp_raw`、`register_reclaim`、`wake_event_cnt`、`live_slot_cnt`、`live_page_cnt`、`orphan_cnt`、`register_aux_drain`、`nop` 與 `nop_with_buf`；開啟 `net` 後提供 `wsa_ext_query_cnt`。
- `AuxDrain::drain` 回傳本輪處理的條目數。`submit_wait` 在進入核心前與回傳後各排空一次已註冊來源，所以核心執行緒推入的條目無需等待計時器，其他執行緒推入的條目隨喚醒一起到達。
- `WinWake` 實作 `RemoteWake`，`wake` 可在任意執行緒呼叫。句柄關閉後呼叫變為空操作；目標循環運行或已有待處理通知時只改共享旗標，目標閒置時才投遞喚醒記錄。`post_cnt` 統計真正進入核心的投遞次數。

### 拓撲探測與時鐘

- `WinTopo` 實作 `Topology`，讀取處理器核心、NUMA 節點與處理器組，按程序可用組過濾，並以節點、物理核心、編號排序 `allowed_cpu_li`。`pin_current` 用組親和性綁定目前執行緒，`pin_verify` 讀回組號與遮罩驗證。
- `WinClock` 實作 `Clock`，`now_ns` 與 `mono_now_ns` 都讀取效能計數器；頻率只在首次查詢時讀取並快取，換算用 128 位中間值避免溢出。
- `platform` 模組僅在 Windows 建置中存在，`IS_NATIVE` 恆為真。

### 通用套接字與緩衝區

需開啟 `net` 特性。

- `UnboundSock` 封裝尚未歸屬某循環的描述子，實作 `AsRawSocket` 與 `AsSocket`，可用 `domain`、`sock_type` 查看協定族與類型，並可跨執行緒按值遷移。
- `WinSock` 是已被循環收養的套接字，提供 `raw_socket`、`raw_handle`、`domain`、`sock_type`、`skip_iocp_on_success` 與 `is_bound`，實作 `AsRawSocket`；開啟 `tcp` 後另實作 `AsKtlsFd`。析構時先取消該句柄的全部在途操作，再關閉描述子。
- `WinBufPool` 提供 `buf_cap`、`buf_len`、`live_block_cnt`、`total_arena_cnt` 與 `mapped_byte_cnt`；`WinManagedBuf` 提供 `len`、`cap`、`is_empty`、`class`、`as_slice`，並實作 `Deref<[u8]>` 與 `AsRef<[u8]>`。
- `WinDriver` 實作 `NetDriver`，提供 `sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new` 與 `sock_close`。所有套接字以重疊、非繼承方式開啟並設為非阻塞；收養時綁定到本循環埠，並按 `SockCfg` 套用位址重用、`TCP_NODELAY`、收發緩衝與 `IPV6_V6ONLY`。

### TCP 傳輸

- 開啟 `tcp` 特性後，`WinDriver` 實作 `TcpDriver`：`tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` 與 `tcp_shutdown`。
- `tcp_accept_unbound` 用 `AcceptEx` 接收，新描述子在埠外開啟，可先遷移到其他核心再收養；`tcp_connect` 與 `tcp_connect_with` 用 `ConnectEx` 建連，後者把首包隨握手送出。
- 向量收發以 16 個內嵌 `WSABUF` 為界，超出後移到堆；`tcp_send_zc` 與 `tcp_send` 相同，重疊發送本身不再複製呼叫方緩衝。
- `tcp_recv_managed` 以零位元組 `WSARecv` 等待可讀，讀取 `FIONREAD` 後按提示借用最小尺寸的池塊；資料被其他讀者取走時歸還池塊並重新等待。
- 同時開啟 `fs` 與 `tcp` 時，`WinDriver::send_file_handle` 與 `SendFileDriver::send_file_raw` 用 `TransmitFile` 分塊搬運，單塊上限 0x7FFF_FFFE 位元組；檔案提前結束時回傳已發送位元組數。

### UDP 批次處理與分段

需開啟 `udp` 特性。

- `WinDriver` 實作 `UdpDriver`，包含同步設定（`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`）、非同步單包與批次收發（`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`）及非阻塞快路徑（`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`）。
- 單批次上限為 64 個資料包，分段發送最多 512 段。`gso_max_seg` 讀取 `UDP_SEND_MSG_SIZE` 判斷提供端是否支援 USO，支援時回傳整個載荷預算，否則回傳 1；不支援分段或超限的錯誤自動退回逐包發送。
- `set_gro` 以 `UDP_RECV_MAX_COALESCED_SIZE` 開關接收合併；不可用的提供端忽略該設定。接收訊息的控制緩衝區按長度與偏移逐條驗證，截斷或損毀時停止解碼。
- `set_tos_ecn` 對 IPv4 寫入 `IP_TOS`，對 IPv6 寫入 `IPV6_TCLASS`；接收端從 `IP_RECVTOS` 或 `IPV6_RECVTCLASS` 附加的流量類別中取低兩位作為 ECN 碼點。
- 資料包套接字在收養時以 `SIO_UDP_CONNRESET = FALSE` 阻止 ICMP 埠不可達在後續接收中表現為 `WSAECONNRESET`；同時開啟 `IP_RECVTOS`，IPv6 另開 `IPV6_RECVTCLASS` 與 `IP_RECVTOS`。

### Unix 域套接字

需開啟 `uds` 特性。

- `WinDriver` 實作 `UdsDriver`，提供 `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` 與 `uds_shutdown`。
- 路徑必須是可編碼為 UTF-8 的檔案系統路徑；空路徑、首位元組為 NUL 的抽象名稱、內部 NUL、以及連同結尾 NUL 放不進 `sun_path` 的長度都會被拒絕。
- Windows 要求 `ConnectEx` 的目標套接字先有本地位址，因此用戶端先綁定三位元組空位址；`AcceptEx` 每次接收預留兩側完整位址儲存及文件要求的餘量。
- `uds_bind` 遇到 `WSAEADDRINUSE` 時檢查該條目：只有仍為重解析點且探測連線回傳 `WSAECONNREFUSED` 的套接字檔案會被刪除後重試；活動傾聽者、普通檔案、目錄與符號連結保持原樣。

### 檔案操作與零複製發送

需開啟 `fs` 特性。

- `WinFile` 實作 `AsRawHandle` 與 `Debug`。句柄以 `Rc<OwnedHandle>` 保存，每個在途操作持有自己的克隆，取消 future 並丟棄值後仍由最後一個持有者關閉。
- `WinDriver` 實作 `FsDriver`：`direct_supported`、`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`，以及 `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- `file_read_at` 與 `file_write_at` 在可用時提交到 `IoRing`，附加寫入與不支援的檔案句柄改走 Overlapped；`file_sync` 優先用環形刷新，失敗後交給 `FsOffload`；`file_set_len` 與 `file_alloc` 用 `SetFileInformationByHandle` 的 `FileEndOfFileInfo` 與 `FileAllocationInfo` 完成，後者只擴大預留而不縮小；`file_advise` 不改變資料，直接回傳成功。
- `overlapped_read_at` 與 `overlapped_write_at` 強制走完成埠路徑，便於把回退分支釘在支援環的核心上驗證。`fs_offload_pending_cnt` 與 `fs_offload_orphan_cnt` 觀測未完成與已取消但未收割的任務。
- `FsOffload` 在首次阻塞檔案呼叫時啟動，單執行緒執行開啟、同步、改長、預分配、中繼資料與目錄操作；任務經通道送達，完成結果與一次喚醒回傳循環，循環退出時先關閉通道再等待執行緒結束。
- `ioring_info` 回傳 `Option<IoRingSummary>`，其中 `version`、`sq_size`、`cq_size` 以及 `can_read`、`can_write`、`can_flush`、`can_cancel` 描述目前環；`ioring_sentinel_cnt` 與 `ioring_cqe_cnt` 統計喚醒記錄與完成項。環不可用時所有操作保持 Overlapped 回退。

### 主控台信號

需開啟 `signal` 特性。

- `WinSignal` 是主控台事件訂閱句柄，`WinDriver` 實作 `SignalDriver`：`signal_supported` 回傳 `SignalSet::SHUTDOWN`，覆蓋中斷、退出、關閉、登出與終止（`CTRL_CLOSE_EVENT` 映射為 `SignalKind::Close`，`SignalKind::Hangup` 僅由 Unix 提供，在此回傳不支援）；`signal_open` 驗證請求集合，`signal_next` 等待下一次投遞。句柄只弱引用所屬循環，循環銷毀後呼叫回傳錯誤；經其他循環的驅動使用該句柄會被拒絕，`signal_close` 冪等釋放訂閱。開啟新句柄前先收割歷史投遞，事件不會重放到它上面。

### 非 Windows 交叉建置

非 Windows 目標下不編譯驅動、網路、檔案與信號模組，僅匯出 `WinError` 及 `From<WinError> for io::Error`，`platform` 模組也不存在。上層工作區因此可以在 Linux、macOS 等環境完成跨平台編譯與檢查。
