# hio_linux_sys

hio 執行時的 Linux 專屬系統原語底座，由 `io_uring` 完成型後端與 `epoll` 就緒型後端共同複用：拓撲偵測、單調時鐘、核心 TLS、目錄批次掃描、程序派生、匿名共享記憶體、訊號引擎，以及基於 `inotify` 與 `pidfd` 的檔案與程序監聽。

兩個 Linux 後端的完成機制不同，但底下的系統呼叫幾乎一致。把這些原語集中到一處，後端只保留事件迴圈與契約綁定，核心差異由 `cfg` 與特性門控表達。

## 核心特點

- 拓撲一次讀完：`probe_cpu_li` 只讀取核心報送的親合掩碼與 sysfs 屬性，容器 cpuset 與 `taskset` 限制天然生效；大小核、NUMA 節點與 SMT 同核組一併解析，`LinuxTopo` 與 `LinuxClock` 直接實現 `Topology` 與 `Clock`。
- 綁核與時鐘分離：`pin_current` 設定親合掩碼與記憶體策略，`confine_current` 把執行緒限制在一組 CPU 上並保留調度彈性，`pin_verify` 覆核當前執行緒是否只綁定目標 CPU，`mono_now_ns` 讀取 `CLOCK_MONOTONIC` 納秒。
- 內核 TLS 原樣映射內核 ABI：`TlsCryptoInfo` 與三種記錄密鑰結構按 `linux/tls.h` 逐位元組配置，尺寸、對齊與偏移由編譯期斷言驗證，密鑰位元組在析構時以 volatile 寫入清零。`probe_kernel_tls` 在進程內快取一次偵測結果；`install_ktls_stream` 拒絕非流式句柄後轉交 `install_ktls_key`，成功後盡量開啟 `TLS_TX_ZEROCOPY`（內核 `TLS_TX_ZEROCOPY_RO`，5.19+）與 `TLS_RX_EXPECT_NO_PAD`（6.0+），舊內核拒絕不影響安裝。
- 程序級訊號引擎：`sigaction` 處理器只遞增無鎖世代計數並寫入已登錄的喚醒描述子；`LinuxSignalState` 按世代把遞送鎖存到待處理位，`0 -> 1` 安裝與 `1 -> 0` 還原共享一份程序處置。
- 單趟目錄掃描：`read_dir_bulk` 在單一目錄描述符上循環呼叫 `getdents64`，每個條目使用相同描述符上的 `statx` 補全原數據，舊內核則回退至 `fstatat`；批次緩衝由執行緒本機複用，僅在首次分配時進行清零。`volume_info` 由 `statfs` 與 `FS_IOC_GETFLAGS` 判斷空間與大小寫折疊。
- 無競態程序派生：路徑搜尋、環境合併、參數編碼、繼承描述子校驗與標準流接線都在 `fork` 前完成；子程序只走非同步訊號安全的系統呼叫，`execve` 失敗經 close-on-exec 錯誤管線回傳並回收子程序。
- 密封匿名共享記憶體：`shm_create` 用 `memfd_create` 分配並以 `F_SEAL_SHRINK` 密封，避免 `/dev/shm` 命名衝突與崩潰殘留；`shm_from_raw` 在接管所有權前先偵測描述子有效性。
- 單一描述符監聽：`LinuxDirWatch` 只持有一個非阻塞 `inotify` 描述符與一個核心 watch 標識，事件名稱依原始位元組解析；`open_pidfd` 與 `reap_pidfd` 以 `pidfd` 等待子程序結束，舊核心回退至 `waitpid`。同一句柄上的多個等待各自登記，取消時僅撤銷本次登記；輪詢領導權交接未完成時，依登記代幣轉交給下一個存活的等待者。

## 特性門控

| 特性名稱    | 連帶開啟         | 新增能力                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| 預設空特性 | 無              | `eventfd`（`new_event_fd` / `signal_event_fd` / `drain_event_fd`）與 `topo` 模組（拓撲、綁核、`parse_cpu_list`、單調時鐘） |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`、`volume_info`                                                                  |
| `ktls`    | 無               | `ktls` 模組：`SOL_TLS`、`TCP_ULP`、`TLS_*` 常量、記錄密鑰結構、`probe_kernel_tls`、`install_ktls_stream` 與 `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`、`shm_create`、`unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`、`hio_slab`、`parking_lot` | `LinuxSignal`、`LinuxSignalState` 與重新導出的 `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

非 Linux 目標不編譯任何模組，crate 仍可正常建置，便於整個工作區進行切片檢查。

## 檔案布局

- `src/lib.rs`：模組組織與特性門控。
- `src/topo.rs`：親和掩碼、sysfs 大小核與 NUMA 解析、綁核、單趟零分配的 `parse_cpu_list`、目前 CPU、`LinuxTopo`、`LinuxClock` 與 `mono_now_ns`。
- `src/eventfd.rs`：兩個 Linux 後端共用的喚醒計數器建立與排空。
- `src/volume.rs`：卷區塊幾何與大小寫摺疊偵測，供批次目錄掃描與掛載快照共用。
- `src/ktls.rs`：內核 TLS 常量、記錄密鑰結構體、`probe_kernel_tls`、`install_ktls_stream` 與 `install_ktls_key`（`ktls` 特性）。
- `src/signal.rs`：`sigaction` 處理器、喚醒描述子槽位、程序級登錄表與訊號句柄（`signal` 特性）。
- `src/fs_bulk.rs`：`getdents64` 批次掃描與 `statx` 中繼資料（`fs` 特性）。
- `src/proc.rs`：無競態 `fork`/`execve` 派生、描述子白名單與訊號遞送（`proc` 特性）。
- `src/shm.rs`：`memfd` 密封共享記憶體的分配、匯入與映射（`shm` 特性）。
- `src/watch.rs`：`inotify` 目錄監聽、`pidfd` 行程退出等待與原始描述符輪詢遮罩（`watch` 特性）；`drive_dir_watch`、`wait_proc_exit` 與 `wait_raw_fd` 收攏兩個 Linux 後端僅剩的等待流程差異。
- `src/mount.rs`：`/proc/self/mountinfo` 快照、排序差異與 `LinuxMountWatch` 掛載監聽（`watch` 特性）。

## 使用與介面

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // 只返回核心親合掩碼允許的邏輯核，容器 cpuset 與 taskset 天然生效。
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // 綁定當前執行緒，並回讀校驗。
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // 單調納秒時鐘，原點任意，只可與同一時鐘的讀數比較。
  let _now = mono_now_ns();
  Ok(())
}
```

### 拓撲與時鐘

`probe_cpu_li` 回傳允許的邏輯核；`LinuxTopo` 與 `LinuxClock` 分別實現 `Topology` 與 `Clock`。`pin_current` 綁定執行緒，`confine_current` 把執行緒限制在一組核上並保留調度彈性，`pin_verify` 回讀校驗。

### 核心 TLS

`TlsCryptoInfo` 與收發記錄密鑰按 `linux/tls.h` 配置，`probe_kernel_tls` 快取一次偵測結果，`install_ktls_stream` 先驗證流式句柄，再由 `install_ktls_key` 在套接字上安裝密鑰。

### 目錄與程序監聽

`LinuxDirWatch::open` 建立 `inotify` 監聽，`drain_event_li` 依原始位元組解析事件；`open_pidfd` 與 `reap_pidfd` 等待子程序結束，舊核心回退至 `waitpid`。正在輪詢共用描述符的句柄被關閉時會收到喚醒並傳回關閉狀態；註銷核心監聽先於任何喚醒回調，回調中重新開啟相同路徑的監聽仍維持有效。

### 共享記憶體

`shm_create` 用 `memfd_create` 分配並以 `F_SEAL_SHRINK` 密封，`shm_from_raw` 在接管描述子前先校驗有效性。
