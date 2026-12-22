# hio_mac

hio 執行時的 macOS 後端，直接基於 `kqueue` 的 `kevent64` 介面實作，向單核執行循環提供拓撲與服務品質管理、跨執行緒喚醒、套接字就緒快取、TCP、UDP、Unix 域套接字及按需啟動的檔案池。

macOS 沒有 `eventfd`，也不能對套接字發起非同步提交。`hio_mac` 以一個 `kqueue` 描述子承載循環，提交、收割與喚醒都收斂到同一條路徑；常規檔案無法由 `kqueue` 驅動，交給按需啟動的檔案池執行緒。

## 核心特點

- 單描述元事件循環：提交、收割與喚醒共用一個 `kqueue`；變更按 128 條分批交給核心並讀取 `EV_ERROR` 回執，事件批次上限同為 128。
- 邊沿觸發就緒：首次收養時暫存 `EVFILT_READ` 與 `EVFILT_WRITE`（`EV_CLEAR`），隨下一輪 `submit_wait` 批次提交註冊，穩態收發不再提交變更；句柄包裝共享引擎的 `hio_reactor::Sock`，直連 `Rc<SockReady>` 單核快取，熱路徑無鎖。提交成功後按已消費前綴直接寫 `set_registered(true)`，不再解碼 `udata` 或查表，配對過濾器的標記開銷與變更長度無關；已消費前綴由 `change_head` 游標推進，不再搬移尾部。前綴在配對中間截斷時該配對保持待定並只減去已消費數；釋放套接字只給它的變更打墓碑並移除對應待定項，尾部在下一次提交時一次壓縮，不再為每個套接字重排其餘索引。
- 分區延遲釋放：描述子被借用中的循環關閉時，釋放項按所屬循環分組排隊；每輪只取走本循環的分組，其他循環的待釋放項不參與掃描，已消失循環的分組在核心完成前由本執行緒統一釋放。
- 基礎頁與對齊自適應：`getattrlistbulk` 的批次緩衝按 `hio_buf::page_byte()` 向上取整；`F_PREALLOCATE` 區間按 `hio_buf::io_align()`（不小於 4 KiB 的基礎頁）向外取整，不再把 4 KiB 當成 Apple Silicon 的頁面大小。
- 跨執行緒喚醒：`MacWake` 持有共享清醒標誌和已註冊的 `EVFILT_USER`；目標循環執行時只改標誌，目標休眠或即將休眠時才以 `NOTE_TRIGGER` 進入核心。
- 服務品質放置：`MacTopo` 從 `hw.perflevel*` 解析效能核心與效率核心，放置時設定 `pthread` 服務品質類別，並附加 Mach 快取親和提示；事件循環取 `QOS_CLASS_USER_INTERACTIVE`，阻塞工作執行緒可經 `background_worker_init` 取 `QOS_CLASS_UTILITY`，核心拒絕時只保留繼承的類別；磁碟池的 worker 類別由 `hio_fsblock` 自行探測。
- 可選磁碟池：`hio_fsblock::FsPool` 在首次檔案操作時啟動，工作執行緒以 `QOS_CLASS_USER_INITIATED` 駐留效能核心，避免同步突發支付跨叢喚醒延遲；核心與工作執行緒透過兩條 128 位元組對齊的單生產者單消費者環通信，環槽限制在單快取行（`FsOp` ≤ 48 位元組、`SubJob` 與 `DoneJob` ≤ 64 位元組），閒置的 `OpenPath` 與 `IovSet` 盒回池重用。
- 同步析構：`MacFile` 與 `MacSock` 的 `Drop` 直接經預設 `file_drop` / `sock_drop` 在呼叫執行緒釋放描述字與就緒登記，不分配任務，也不依賴循環執行。
- 正交特性切片：`net`、`tcp`、`udp`、`uds`、`fs`、`watch`、`shm`、`proc`、`tty`、`signal` 各自門控，按需引入對應原語。

## 特性門控

- 預設空特性：`MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`
- `net`（連帶開啟 `hio_posix/net`、`hio_reactor/net`、`ihash`、`hio_slab`）：`UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、`hio_reactor` 共享就緒表
- `tcp`（連帶開啟 `net`、`hio_posix/tcp`、`hio_reactor/tcp`）：`TcpDriver` 實現、`connectx` 建連、向量收發、按 `kevent64_s::data` 提示的託管收包
- `idle`（連帶開啟 `tcp`、`hio_posix/idle`、`hio_slab/idle`）：`IdlePoll`，供空閒批次監聽使用的私有一次性 `kqueue` 輪詢器
- `udp`（連帶開啟 `net`、`hio_posix/udp`、`hio_reactor/udp`）：`UdpDriver` 實現、批次收發、ECN 收發、連接套接字目的地校驗
- `uds`（連帶開啟 `net`、`hio_posix/uds`、`hio_reactor/uds`）：`UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` 多句柄原子傳遞）
- `fs`（連帶開啟 `hio_fsblock`、`hio_posix/fs`）：`MacFile`、`hio_fsblock` 的 `FsOp`/`FsPool`、全套非同步檔案與 `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）
- `watch`（連帶開啟 `hio_posix/fs`、`hio_fsblock` 與 `hio_slab`）：`WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/管道）與 `MountWatchDriver`（`EVFILT_FS` + `getfsstat`）；目錄與掛載表掃描都在磁碟池上執行
- `shm`（連帶開啟 `hio_posix/shm`）：`ShmDriver` 與 `MacShm`（`shm_open` + `mmap`）
- `proc`（連帶開啟 `hio_posix/proc`）：`ProcSpawnDriver`（`posix_spawnp` 白名單繼承、`Suspend`/`Resume`/`Kill`）
- `tty`（連帶開啟 `hio_posix/tty`）：`TtyDriver` 與 `MacRawGuard`
- `signal`（連帶開啟 `hio_posix/signal`、`parking_lot`、`hio_slab`）：`SignalDriver` 與 `MacSignal`（`EVFILT_SIGNAL`）

同時開啟 `fs` 與 `tcp` 時，`MacDriver` 額外實現 `SendFileHost` 與 `SendFileDriver`，透過 Darwin `sendfile` 把檔案區間送入套接字。

## 檔案佈局

- `src/lib.rs`：模組組織、特性門控與 crate 根公開匯出。
- `src/tune.rs`：平台無關的純推導：服務品質類別映射、等待逾時按刻度取整、`io_align` 區間取整與探測回退，可在非 Darwin 主機單元測試。
- `src/topo.rs`：`MacTopo` 拓撲解析與服務品質放置、基礎頁與低電量探測、`MacClock`、`mono_now_ns`。
- `src/wake.rs`：共享清醒標誌與 `EVFILT_USER` 喚醒實現 `MacWake`。
- `src/kqueue.rs`：`MacPlatform`、`MacDriver` 與 `kevent64` 事件循環、共享就緒狀態 `ReactorInner`；暫存列表用 `change_head` 游標與墓碑標記消除逐個套接字的搬移，`compact_dead_change` 在下一次提交時一次壓縮，釋放與寫興趣變更進入 `hio_slab::DeferQueue`，輔助排空註冊複用 `hio_posix::aux`。
- `src/watch.rs`：目錄、行程退出與裸描述元監聽的 `WatchDriver` 實現；槽位表複用 `hio_slab::GenSlab`，監聽令牌保留高位的 watch 標記，關閉句柄進入 `DeferQueue` 延遲佇列。
- `src/net.rs`：`UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、`ReactorHost` 實作，以及 `NetDriver` / `NetStdDriver` 到共享引擎的轉發。
- `src/tcp.rs`：`TcpDriver` 轉發、`connectx` 建連、`SendFileHost` 實現（一次 `sendfile`，上限為 `u64::MAX`）與 `StreamVecHost` 的 `writev` 散列發送。
- `src/udp.rs`：`UdpDriver` 轉發與 `UdpBatchHost` 的 `recvmsg_x`/`sendmsg_x` 批次處理及逐包回退。
- `src/uds.rs`：`UdsDriver` 轉發；Unix 域位址、綁定與陳舊路徑回收由共享引擎與 `hio_posix::uds` 提供。
- `src/fs.rs`：不透明 `MacFile` 句柄、`FsBlockHost` 綁定、`FsDriver` 與 `SendFileDriver` 轉發；`file_alloc` 在交給磁碟池前把區間按 `io_align` 取整，磁碟池與通用檔案操作來自 `hio_fsblock`，POSIX 檔案輔助來自 `hio_posix`。
- `src/fs_bulk.rs`：`FsBulkDirDriver` 的 `getattrlistbulk` 批次掃描與卷資訊讀取；批次緩衝按基礎頁向上取整。
- `src/fs_ext.rs`：`FsExtDriver` 的散列讀寫、範圍鎖、連結與時間戳。
- `src/net_ext.rs`：`NetExtDriver` 的套接字調優、非消費窺探與散列資料報。
- `src/uds_pass.rs`：`SCM_RIGHTS` 多句柄傳遞與 `MAX_PASS_FD`。
- `src/mount.rs`：`EVFILT_FS` + `getfsstat` 掛載表快照與差異合併（複用 `hio_trait::diff_mount_li`，剩餘與總容量變化均不計為重掛載）；句柄槽位複用 `hio_slab::GenSlab`，塊大小、總容量與可用容量直接取自 `statfs`；過濾器先於首次快照註冊，快照與 `pathconf` 都在磁碟池上執行。
- `tests/unit/`：`kqueue.rs`、`net.rs`、`mount.rs`、`watch.rs`、`topo.rs`、`tune.rs`、`signal.rs` 與 `tcp.rs` 涵蓋暫存提交、就緒表、平台探測、訊號回執、延遲釋放，以及已關閉控制代碼的目標解析；`tests/net_ready.rs` 等整合測試位於 `tests/` 根目錄。
- `examples/wake_cancel.rs`：跨執行緒喚醒、輔助排空、暫存提交與閒置回收演示。

## 使用與介面

以下完整可執行範例對應 [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs)：

```rust
//! 單一 macOS 事件循環上的跨執行緒喚醒、輔助排空與暫存提交。

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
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

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// 示範允許發送方運行的時間。
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// 發送方兩次喚醒之間的間隔。
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// 結束示範的短等待上限。
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// 生產者每次喚醒推入的條目數。
  const ITEM_CNT: usize = 3;

  /// 循環在每次等待前後排空的輔助來源。
  struct DrainHook {
    /// 生產者已推入但循環尚未釋放的條目數。
    pending: Arc<AtomicUsize>,
    /// 本鉤子在循環生命週期內釋放的條目數。
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// 運行示範。
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS 無法固定執行緒 id，放置時改為請求所選核心的服務品質類別，
    // 並在其旁附加 Mach 快取親和提示。
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // 循環只持有弱引用，來源自行掌管自身生命週期。
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // 一般作業系統執行緒不持有循環，因此只抬高喚醒計數，
    // 並為輔助排空推入工作。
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

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // 循環復位到閒置之前到達的喚醒，只會讓下一輪變成沒有核心事件的
    // 非阻塞掃描，因此發送方持續喚醒，直到真正收割到一個喚醒事件。
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // 基礎構建不暫存任何核心變更，因此沖刷不遞交任何內容。
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // 有界等待即使沒有完成，也會在計時器到期後回傳。
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // 閒置回收釋放已排空突發留下的緩衝。
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### 基礎驅動與跨執行緒喚醒

- `MacPlatform` 實作 `Platform`，`probe_topo` 回傳 `MacTopo`，`new_driver` 建立綁定目前執行緒的 `Rc<MacDriver>` 與可跨執行緒傳遞的 `MacWake`，並盡力把目前執行緒設為 `QOS_CLASS_USER_INTERACTIVE`。`MacDriver::new` 等價可用；`new_with_tick` 直接接收等待刻度。
- `MacDriver` 實作 `IoDriver`，提供 `flush_submit`、`submit_wait`、`reclaim_idle` 與 `local_wake`。`submit_wait(None)` 等到完成、喚醒或訊號，`Some(d)` 限定等待時長；安裝刻度後非零等待向上取整到該刻度，未安裝刻度或零等待保持原時長，超過 `i32::MAX` 秒的逾時會被截斷。
- `MacDriver` 另有 `cfg`、`timer_tick_ns`、`kq_fd`、`wake_event_cnt`、`pending_change_cnt` 與 `register_aux_drain`。開啟 `net` 後提供 `ready_live_cnt`、`ready_seg_cnt`；開啟 `fs` 後提供 `fs_pool_started` 與 `fs_pool`。
- `AuxDrain::drain` 回傳本輪處理的條目數。`submit_wait` 在休眠前與回傳後各排空一次已註冊來源，所以核心執行緒推入的條目無需等待計時器，其他執行緒推入的條目隨喚醒一起到達。
- `MacWake` 實現 `RemoteWake`，`wake` 可在任意執行緒呼叫。句柄關閉後呼叫變成空操作；目標循環正在執行時只設定共享標誌，目標處於閒置時才觸發 `EVFILT_USER`。

### 拓撲探測與時鐘

- `MacTopo` 實現 `Topology`，讀取 `hw.nperflevels` 以及 `hw.perflevel{level}.logicalcpu`、`hw.perflevel{level}.physicalcpu`，把等級零標為效能核、其餘標為效率核；缺少該樹時回退到 `hw.logicalcpu`、`hw.ncpu` 與 `hw.physicalcpu`。
- `pin_current` 按核心類型設定 `QOS_CLASS_USER_INTERACTIVE` 或 `QOS_CLASS_UTILITY`，並以 `thread_affinity_policy` 寫入快取親和標籤；`pin_verify` 讀回親和策略，核心不支援查詢時改用本執行緒的服務品質提示。
- `probe_page_byte` 優先讀取 `hw.pagesize`，失敗回退 `hio_buf::page_byte()`，再回退 4 KiB；`probe_low_power` 只讀取 `HIO_LOW_POWER`，缺失或為 `0` 即 `false`，不會因探測失敗而誤開忙輪詢。
- `profile_env` 把基礎頁、低電量與預設組合為 `ProfileEnv`；macOS 沒有 NUMA 與 cgroup，兩項保持關閉。
- `background_worker_init` 可直接傳給 `hio_exec::BlockingCfg::with_worker_init`；`MacDriver` 建立時以同一原語把目前執行緒設為交互類。兩者都用 `pthread_set_qos_class_np` 設定目前執行緒，失敗只保留繼承類別。
- `MacClock` 實現 `Clock`，`now_ns` 與 `mono_now_ns` 都讀取 `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`。該時鐘由 commpage 提供，取樣不進入系統呼叫，並在程序生命週期內保持單調。
- `platform` 模組僅在 macOS 建置中存在，`IS_NATIVE` 恆為真。

### 硬體自適應檔位

- 頁大小以 `hw.pagesize` 為準，`io_align` 取 `max(4 KiB, page_byte)`；Apple Silicon 的 16 KiB 頁因此同時約束直接 I/O 緩衝與預分配區間。
- 事件循環預設保留呼叫方的精確等待；由 `new_with_tick` 傳入非零刻度時，有界逾時向上取整到該刻度，零逾時仍只做一次非阻塞掃描。
- P/E 核心由 `hw.perflevel*` 判定，缺失時全部回退為效能核心；事件循環取交互類，阻塞執行緒可安裝工具類，設定可在運行中安全失敗，已有綁定的執行緒保留其核心類別。
- 低電量由啟動方透過 `HIO_LOW_POWER` 宣告（非空且不為 `0` 即開啟）；置位後執行時強制 `Interrupt` 並關閉 NAPI，macOS 後端不自行猜測電池狀態。

### 通用套件埠與緩衝區

需開啟 `net` 特性。

- `UnboundSock` 封裝尚未歸屬某個循環的描述元，實現 `AsRawFd` 與 `AsFd`，可用 `domain`、`sock_type` 查看協定族與類型，並在核心間按值遷移。
- `MacSock` 是已被循環收養的套件埠，提供 `raw_fd`、`domain`、`sock_type` 與 `AsRawFd`。該類型不可跨執行緒，解構時歸還就緒槽位。
- `MacBufPool` 與 `MacManagedBuf` 分別是 `hio_buf::ManagedBufPool` 與 `ManagedBuf` 的型別別名，與其他後端共用同一實作。集區提供 `buf_cap`、`buf_len`、`live_buf_cnt`、`total_arena_cnt` 與 `mapped_byte_cnt`；緩衝區提供 `len`、`cap`、`is_empty`、`class`、`as_slice`，並實作 `Deref<[u8]>`、`AsRef<[u8]>`、`IoBuf`、`IoBufMut` 與 `SetLen`。
- `MacDriver` 實作 `NetDriver`，提供 `sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close` 與預設的 `sock_drop`。新建描述元統一設為非阻塞、`FD_CLOEXEC` 與 `SO_NOSIGPIPE`，並依 `SockCfg` 套用位址重複使用、`TCP_NODELAY`、收發緩衝區與 `IPV6_V6ONLY`。另有 `suspend_sock` 與 `resume_sock`：閒置停泊時只移除主迴圈的過濾器，並保留控制代碼與就緒槽；解泊時原地重新掛載，不重新收養，也不分配就緒狀態。
- 位址編碼寫入 `sin_len` 或 `sin6_len`；解碼時先校驗長度足以涵蓋協定族與對應變體，再讀取欄位。

### TCP 傳輸與發送檔案

- 開啟 `tcp` 特性後，`MacDriver` 實現 `TcpDriver`：`tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` 與 `tcp_shutdown`。
- `tcp_connect_with` 呼叫 `connectx`，將首個封包隨 SYN 送出；核心拒絕時直接向上拋出該錯誤，不再透過一般 `connect` 重試而覆蓋原始原因。非同步建立連線完成後，以 `SO_ERROR` 區分成功與拒絕。
- 向量收發使用 `readv` 與 `writev`；16 個以內 `iovec` 放在堆疊上，超出後移到堆並受 `IOV_MAX` 限制。`tcp_send_zc` 在 Darwin 上沒有零複製路徑，與 `tcp_send` 相同。
- `tcp_recv_managed` 讀取就緒事件攜帶的位元組提示，必要時用 `FIONREAD` 與一次 `MSG_PEEK` 覆核，再按提示借用最小尺寸的池塊；提示落空時歸還池塊並重新休眠。
- 同時啟用 `fs` 與 `tcp` 時，`MacDriver::send_file_fd` 保留原始描述元入口，內部轉送至共用骨架 `send_file_range`；`SendFileDriver::send_file_raw` 將檔案控制代碼解析為描述元後，使用同一入口。驗證、可寫位元退避與錯誤分類均由 hio_reactor 處理，本 crate 只執行一次 `sendfile`：單次傳入剩餘量（`SendFileHost::TRANSFER_MAX` 為 `u64::MAX`），Darwin 在 `EAGAIN` 或訊號中斷時也會寫回已推進的位元組數，並將該數值作為本步推進量交給骨架。
- 長度為零時，在夾取之前回傳 `Ok(0)`：`sendfile` 會將其解讀為傳送至檔案結尾。長度大於零時，位移超過 `off_t` 上限則回報 `InvalidInput`，區間在 `off_t::MAX` 處截斷，不會回繞成負位移；每次等待後重新解析目標描述元，已關閉的控制代碼會在呼叫核心前回傳 `EBADF`。

### UDP 批處理與 ECN

需開啟 `udp` 特性。

- `MacDriver` 實作 `UdpDriver`，包含同步設定（`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`）、非同步單封包與批次收發（`udp_recv_from`、`udp_recv_connected`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`），以及非阻塞快速路徑（`try_recv_from`、`try_recv_connected`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`）。
- 單一批次的上限由批次容量決定。`recvmsg_x` 與 `sendmsg_x` 透過 `dlsym(RTLD_DEFAULT, ...)` 在所屬迴圈執行緒首次使用時解析一次，並快取於執行緒區域儲存單元中，因此批次入口不會讀取原子量；符號缺失或回傳 `ENOSYS`、`ENOTSUP`、`EOPNOTSUPP` 時，逐封包回退至 `recvmsg` 與 `sendmsg`。在偵錯建置中設定 `HIO_MAC_UDP_NO_MSG_X` 可強制使用回退路徑，變數與符號會一起依迴圈執行緒讀取一次。
- `udp_send_connected` 與 `try_send_connected` 在已連線通訊端上省略目的位址，避免 XNU 以 `EISCONN` 拒絕明確指定位址；`udp_recv_connected` 與 `try_recv_connected` 省略來源位址並僅回傳位元組數，與核心的已連線語意一致。
- `MsghdrX` 按 XNU 的 `struct msghdr_x` 聲明，編譯期斷言把公開 `msghdr` 的每個欄位偏移與整體的尺寸、對齊釘到該結構上。
- 接收端透過 `IP_RECVTOS` 或 `IPV6_RECVTCLASS` 讀取每包流量類別，取低兩位作為 ECN 碼點；`set_tos_ecn` 分別寫入 `IP_TOS` 與 `IPV6_TCLASS`。
- 已連接套件埠的批量發送先以 `getpeername` 讀出對端並逐包比對，不匹配時報告 `EISCONN`，避免 `sendmsg_x` 在連接快路徑上靜默忽略目的地位址。
- `set_gro` 接受請求但不執行合併，`gso_max_seg` 回傳 1；`udp_send_gso` 把每段作為獨立資料報交給批量呼叫。

### Unix 域套件埠

需開啟 `uds` 特性。

- `MacDriver` 實現 `UdsDriver`，提供 `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` 與 `uds_shutdown`。
- 路徑必須為非空的檔案系統路徑：首位元組為 NUL 的抽象名稱被拒絕，內部 NUL 與路徑連同結尾 NUL 放不進 `sun_path` 的長度同樣報錯；編碼時寫入 `sun_len`，長度涵蓋協定族、路徑與結尾 NUL。
- `uds_bind` 遇到 `EADDRINUSE` 時先用資料報探針連接該路徑：只有仍為套件埠檔案且回傳 `ECONNREFUSED` 的陳舊項目會被刪除後重試，活動監聽者、普通檔案、目錄與符號連結保持原樣。

### 控制代碼的延遲釋放

- 目錄監聽與掛載監聽的控制代碼在迴圈狀態被借用時解構，會將槽位與描述元交給執行緒區域 `hio_slab::DeferQueue` 延遲佇列，由下一輪 `submit_wait` 關閉；描述元會保持開啟，直到 `EV_DELETE` 完成，避免刪除重複使用同一描述元編號的新監聽。
- `MacSignal` 在迴圈狀態被借用時解構，會將槽位與世代標記推入執行緒區域延遲佇列，由下一輪 `submit_wait` 完成槽位釋放、`EV_DELETE` 與處理程序層級 arm 計數遞減；迴圈關閉時直接捨棄本迴圈殘留的佇列項目，因為關機時已統一釋放。
- 套接字釋放佇列為空時跳過弱引用降級與屬主比對，閒置輪次不再付出這部分開銷。
- `MacDirWatch` 只產生目錄級髒事件（`name` 為空，零堆配置），呼叫方配合 `FsBulkDirDriver` 重新掃描；XNU 的 `EVFILT_VNODE` 不提供子檔案名稱，句柄因此不儲存路徑，也不攜帶快照狀態。只訂閱 `RENAME` 時同時訂閱目錄的 `NOTE_WRITE`，目錄內項目改名由此產生一次空名稱的 `RenameTo` 重新掃描提示。
- 掛載表的 `getfsstat` 與每個掛載點的 `pathconf` 全部交給 `MacDriver::fs_pool`，網路掛載或休眠外接磁碟區上的阻塞呼叫不會卡住事件迴圈執行緒。
- 掛載監聽在 `mount_watch_open` 中先註冊 `EVFILT_FS`，首次 `mount_watch_next` 只建立基準線；之後每輪先清除 `dirty`、再取得新快照做差異合併、無變化才掛起，快照期間到達的通知會讓下一輪立即喚醒而不是被吞掉。同一句柄上的併發等待按提交順序為快照編號，晚於更新快照恢復的舊快照會被丟棄，不會倒退基準線。
- 目錄等待按等待令牌登記 waker：首個等待內聯、出現競爭才惰性使用 `GenSlab<Waker>`，取消只移除自己的登記，事件喚醒全部存活等待，`pending` 仍只由一個等待者取走；掛載等待槽按等待者登記 `WaitSet`，併發等待與取消只移除自己的登記。
- `dir_watch_close` 與 `mount_watch_close` 校驗句柄屬主，跨 `MacDriver` 呼叫回傳 `InvalidInput`；被消費的句柄仍由其屬主迴圈在析構時釋放。

### 檔案操作與磁碟池

需開啟 `fs` 或 `watch` 特性；`watch` 的目錄與掛載表掃描共用同一個磁碟池。

- `MacFile` 提供 `raw_fd`、`AsRawFd` 與 `Debug`。描述元以 `Rc<OwnedFd>` 保存，在途操作持有自己的克隆，取消 future 並丟棄句柄後仍由最後一個持有者關閉。
- `hio_fsblock::FsPool` 由 `MacDriver::fs_pool` 按需啟動。`submit` 回傳 `FsFuture`，`submit_batch` 回傳按輸入順序排列的 `Vec<FsFuture<R>>`，其輸出均為 `(FsOutcome, R)`；`live_slot_cnt`、`in_flight_cnt`、`skipped_cancel_cnt` 與 `worker_qos` 用於觀測。
- `FsOp` 提供 `nop`、`callback`，以及要求呼叫方保證描述元與緩衝區存活的不安全建構器 `read_at`、`write_at`。future 被提前丟棄時按環槽取消標誌短路，被放棄的載負停靠槽位旁，由核心執行緒在排空完成事件時釋放。
- 核心與工作執行緒之間是兩條 256 槽單一生產者單一消費者環，兩個索引各佔一條 128 位元組快取行；工作執行緒進入休眠前與核心執行緒敲門鈴前都執行 `SeqCst` 柵欄，避免 ARM64 上儲存與載入的重排遺失喚醒。工作執行緒捕獲操作 panic 並發布錯誤完成，避免環槽永久遺失。
- `MacDriver` 實作 `FsDriver`：`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、預設的 `file_drop`，以及 `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- Darwin 沒有 `O_DIRECT`，`Cap::direct_io` 為真，開啟時以 `F_NOCACHE` 關掉該描述子的統一緩衝快取，拒絕該提示會讓開啟失敗；`no_cache` 只盡力關閉快取。普通讀寫分別以 `pread` 與 `pwrite` 交給工作執行緒，單次長度不超過 `i32::MAX`；帶 `O_APPEND` 的句柄改用 `write`，因為 XNU 會在 `pwrite` 上丟棄附加語義。
- `file_sync` 的 `SyncMode::Data` 與 `SyncMode::Barrier` 走 `F_BARRIERFSYNC`，`SyncMode::Full` 走 `F_FULLFSYNC`；捲不支援對應命令時回退到 `fsync`。`fs_sync_dir` 以 `O_DIRECTORY` 開啟目錄後執行 `F_FULLFSYNC`。
- `file_alloc` 先把 `[off, off + len)` 按 `io_align` 向外取整，再用 `F_PREALLOCATE` 與 `F_PEOFPOSMODE` 預留到目標末尾，先要求連續，失敗後去掉連續性再試；取整會越過 `i64::MAX` 時保留原區間交範圍檢查裁決，原本就越界的請求回傳無效輸入，不會回繞。
- 經 `F_NOCACHE` 開啟的描述子不經過統一快取，讀寫緩衝與檔案區間應落在 `io_align` 邊界；緩衝一側由 `hio_buf::AlignedBuf` 保證，`file_advise` 則用 `F_RDAHEAD` 開關順序預讀，`Advise::DontNeed` 直接回傳。

### 非 macOS 交叉建置

非 macOS 目標下不編譯驅動、網路與檔案模組，`platform` 模組也不存在，crate 只保留空的根模組。上層工作區因此可以在 Linux、Windows 等環境完成跨平台編譯與檢查。
