# hio_signal

hio 的跨平台進程訊號監聽、熱重新載入與優雅關機套件。

底層不同作業系統透過 `hio_trait::SignalDriver` 對外提供統一的訊號契約。在此基礎之上，`hio_signal` 屏蔽平台差異，提供持久多訊號流、一次性非同步等待、統一的服務控制流 `Control`、跨執行緒無鎖的重載與關機標誌，以及同步武裝的回呼監聽。

重載與停止在契約層就是兩個互斥的信号集合：Unix 用 `SIGHUP` 重載，Windows 用主控台關閉事件停止。守護行程因此不會把關閉視窗誤判為熱重載，也不會把掛斷誤判為停止。

呼叫 `watch_with`、`ShutdownFlag::watch` 或 `ReloadFlag::watch` 會在返回前同步完成作業系統信号處理器註冊。信号一旦在返回後立刻到達，也會由後端排入句柄佇列，不會在非同步任務首次排程前的窗口期遺失。

## 效能評測

${ ./bench.md }

## 核心特點

- 無平台條件編譯：統一以 `SignalDriver` 與 `SignalSet` 為目標編寫，僅 `chan` 功能（預設關閉）控制 `hio_chan` 通道橋接。
- 連續等待不丟信号：`Signal` 在生命週期內持續鎖存已訂閱信号，兩次 `recv` 間隙到達的事件會在下一次等待立即返回。
- 統一控制流：`Control` 用一次 `recv` 同時接收重載與停止信号，按信号類別解析為 `ControlEvent`；同一信号同時落在兩個集合時按重載處理。
- 跨線程無鎖輪詢：`ShutdownFlag` 用單位元組原子狀態記錄是否停止及具體 `SignalKind`，`ReloadFlag` 用單調遞增世代讓多個線程各自維護游標檢查重載。
- 同步武裝防競爭狀態：開啟後端監聽早於任務派生；若目前執行緒未執行 `hio_exec` 執行器，會立即釋放句柄並回傳 `SignalError::NoRuntime`。

## 檔案佈局

| 檔案                | 內容                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | 套件層級概述與公開符號匯出。                                                            |
| `src/error.rs`      | `SignalError` 錯誤定義與 `io::Error` 轉換。                                         |
| `src/signal.rs`     | 持久信号流 `Signal`、一次性非同步等待與統一控制流 `Control`。                         |
| `src/flag.rs`       | 停止標誌 `ShutdownFlag`、重載世代 `ReloadFlag`、任務護衛 `SignalWatch` 與回調監聽。 |
| `src/chan.rs`       | `chan` 功能下的通道橋接，將訊號遞送為 `hio_chan` 流。                              |
| `examples/watch.rs` | 在模擬後端上執行統一控制流、重載世代輪詢與停止標誌的示範。                          |

## 使用與介面

```rust
//! 在確定性模擬後端上執行統一服務控制流：用單一 [`Control`] 句柄分發重載與停止事件，
//! 用 [`ReloadFlag`] 跨線程追蹤重載世代，用 [`ShutdownFlag`] 記錄停止信号。

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// 輪詢線程等待重載信号的逾時上限。
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // 兩個標誌均為共享原子狀態，工作線程可用獨立游標輪詢重載世代，執行器繼續持有
  // 監聽句柄；啟動線程前先讀取初始世代，避免線程延遲啟動時錯過首次重載。
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // 單一控制句柄同時處理兩類信号：收到重載繼續執行，收到停止則退出。
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // 信号註冊在首次 await 前同步完成，返回後立即到達的信号會由後端排隊而不會遺失。
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // 逐一注入信号並在兩次注入間驅動執行器，確保每次投遞都被單獨觀測。
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

示範在確定性模擬後端上執行，輸出形如 `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`。`polled` 是輪詢線程觀測到的世代，等待更久才會看到第二次重載，因此可能是 `Some(1)` 或 `Some(2)`。

## 介面

### 持久信号流

`Signal<D>` 提供 `open`、`open_supported`、`ctrl_c`、`shutdown`、`shutdown_all`、`reload`、`set`、`recv` 與 `close`。

- `open` 嚴格驗證集合非空且全部信号受當前後端支援，否則分別返回 `SignalError::EmptySet` 或 `SignalError::Unsupported`。
- `open_supported` 將請求集合與後端能力求交集，交集為空時返回 `SignalError::Unsupported`；`shutdown` 對應 `SignalSet::TERM`，`shutdown_all` 對應 `SignalSet::SHUTDOWN`，`reload` 對應 `SignalSet::RELOAD`。

### 一次性非同步等待

`ctrl_c`、`wait`、`wait_any`、`shutdown`、`shutdown_all` 與 `reload` 在單次 `await` 期間武裝句柄並在返回或取消時釋放。`wait_any` 嚴格驗證輸入集合，其餘便捷函數自動過濾為當前平台受支援的子集。

### 統一服務控制流

`Control<D>` 把一個重載集合與一個停止集合合併到同一個監聽句柄。

- `open` 使用預設組合：`SignalSet::SHUTDOWN` 停止，`SignalSet::RELOAD` 重載。
- `with_set` 接受自訂的兩個集合；並集為空返回 `SignalError::EmptySet`，後端一個都不支援返回 `SignalError::Unsupported`。
- `set` 返回實際武裝的信号集合。
- `recv` 等待下一個事件，返回 `ControlEvent::Reload` 或 `ControlEvent::Shutdown(SignalKind)`。集合有交集時該信号按 `Reload` 處理，因此自訂集合應保持不相交，否則停止信号會被降級為重載。
- `recv` 取得 `&mut self`，同一個句柄無法同時發起兩個 await；驅動只登記一個喚醒器的契約由型別系統保證。
- `close` 釋放監聽句柄。

### 跨線程停止與重載標誌

`ShutdownFlag` 提供 `new`、`hit`、`kind`、`set`、`set_kind`、`reset`，以及綁定目前執行器的 `watch`、`watch_shutdown`、`watch_shutdown_all`。

`ReloadFlag` 是單調世代計數器，提供 `new`、`epoch`、`trigger`、`changed`、`watch` 與 `watch_set`。`changed(&mut seen)` 在世代前進時更新游標並返回 `true`；多個線程各自持有游標即可獨立觀測同一次重載，兩次輪詢之間到達的多次重載會合併成一次觀測，但世代值不會遺失。

`watch_with`、`watch_shutdown_with`、`watch_shutdown_all_with`、`watch_reload_with` 與 `watch_control_with` 回傳 `SignalWatch`。`watch_control_with` 依照 `ControlEvent` 回呼，等價於同步開啟 `Control` 後逐個事件轉發。`SignalWatch` 析構時分離任務並保持監聽有效，也可呼叫 `cancel`、`abort` 或 `is_finished` 主動撤防與查詢狀態。

### 通道橋接

啟用 `chan` 功能後，訊號可轉發為 `hio_chan` 非同步流。

- `watch_to_chan` 開啟訊號集合併將每個 `SignalKind` 寫入呼叫方提供的 `MAsyncTx`。
- `watch_chan` 回傳 `SignalKindChan`，即 `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`。
- `watch_control_chan` 回傳 `ControlChan`，即 `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`。
- `watch_shutdown_close`、`watch_shutdown_all_close` 同時回傳監聽句柄與通道關閉句柄，用於在關機時通知下游；首次遞送、後端錯誤或取消/中斷監聽都會廣播關閉。

接收端全部釋放或呼叫 `SignalWatch::cancel`/`abort` 後，轉發任務在下次遞送時結束。

### 錯誤

`SignalError` 區分四類狀態：`Io` 透明轉發底層系統錯誤，`EmptySet` 表示空訊號集合，`Unsupported` 表示後端不支援請求訊號，`NoRuntime` 表示目前執行緒未進入 `hio_exec` 執行上下文，並實作 `From<SignalError> for io::Error`。

## 效能評測明細

${ ./bench/detail.md }
