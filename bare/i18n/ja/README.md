# hio_bare

hio のベアメタルおよびユニカーネル・バックエンド。ボードレベルのコードが提供する `BarePlatHook` によって OS システムコールを置き換える。対象は、単調クロック、`wfi` による長時間スリープ、コア間割り込み、およびブロックデバイスとネットワークカードの 2 つの完了リングである。ボリューム列挙、マウント監視、共有メモリ、タスク分離、コンソール、シグナルといったドメイン機能は、プラグイン可能なドメインフックを介して接続されるため、すべてのデバイスを 1 つのインターフェースに押し込む必要はない。

ドライバは `core` と `alloc` のみ依存し、`target_os = "none"` で直接コンパイル可能。コミットは引き続きループスレッドが管理する：ランタイムがコミットキューからディスクリプタを取得してデバイスをプログラムし、デバイス完了後にフックの完了リングへ `BareDoneItem` を書き戻す。フックはアロケーションなし・非ブロッキングロックの割り込み側操作のみ行う。ドメインフックはオーナーコア上で同期的に実行され、板レベルロックの短期保持は可能だが、ブロッキングやスリープは禁止。

## 主な特徴

- 2 本のサブミットリングと 2 本の完了リング：ブロックデバイスとネットワークリクエストをそれぞれキューイングし、板レベルコードがキューからディスクリプタを取得、割り込み側がスロットキーで完了を書き戻す。
- 必要に応じたスロットテーブル拡張：ドライバ起動時にスロットを予留せず、容量は最初の書き込みでページ単位成長し `sq_cap` 上限まで拡大、スロットアドレスはディスクリプタのライフタイム全体で安定を保つ。
- 世代番号による再利用防止：スロット解放時に世代番号をインクリメントし、タスクキャンセル後の遅延完了は世代番号不一致により旧完了として計上され、再利用スロットにヒットしない。
- ゼロロスウェイクアップ：ウェイクアップ世代番号と完了カウントを 1 つの `AtomicU64` に格納し、1 回の CAS で通知を確保して世代を進める。スリープ前には同一のクリティカルセクションで検証を行い、長時間の待機には `wfi` とコア間割り込みを組み合わせる。
- 直交的特性：`fs`、`net`、`watch`、`shm`、`proc`、`tty`、`signal` はそれぞれ独立；デフォルトで全オフ、`aarch64-unknown-none` と `x86_64-unknown-none` で任意に組み合わせてコンパイル可能。
- プラガブルなドメインフック：`BareBlkVolumeHook`、`BareShmHook`、`BareProcHook`、`BareConsoleHook`、`BareSignalHook` は `BareDriver::set_*_hook` を介してマウントされる；フックがない場合、対応する機能は `Unsupported` を返し、`cap()` もそれに伴って該当機能を無効化する。
- ハンドルの所有権検証：マウント監視とシグナル監視のハンドルはオーナー識別子を持ち、別ドライバに渡すと `InvalidInput` を返し、関係ないスロットを誤操作しない。
- 標準ライブラリ非依存：ドライバ内部のエラーは手書きの `Display` 実装を持ち `hio_trait::IoError` に変換し、デバイスの元のステータスコードを保持；ドメインフックは `IoResult` を直接返し、公開インターフェースは内部エラー列挙型を露出しない。

## フィーチャーゲート

| フィーチャー名 | 連動有効化 | 追加される機能 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| デフォルト空 | なし | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`、`BareFile`、`FsBulkDirDriver` と `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm` | なし | `ShmDriver`、`BareShmRegion`、`BareShmHook` とアラインメント定数 |
| `proc` | なし | `ProcSpawnDriver`、`BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`、`BareRawGuard`、`BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`、`BareSignal`、`BareSignalHook` |

`hio_slab` は回収可能なスロットテーブルを必要とするスライスでのみ導入される；`shm` と `proc` は完全にドメインフックが担い、この依存関係を引き込まない。

## ファイル構成

| ファイル                     | 内容                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | モジュールエクスポートと公開インターフェース。                                                 |
| `src/hook.rs`            | `BarePlatHook`、`BareDoneItem` と移植可能な `BareNullHook`。           |
| `src/driver/` | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`、記述子キューとオンデマンドで成長するスロットテーブル。 |
| `src/future.rs`          | 完了を待つ操作タスク：状態、固定長結果、読み込みバッファと書き込みバッファ。                 |
| `src/error.rs`           | 内部エラー分類と完了状態のデコード。                                         |
| `src/event_queue.rs`     | マウント、ディレクトリ、コンソールで共用するイベントキュー。                                   |
| `src/op.rs`              | ディスクリプタ操作コード、オプションビットと完了フラグビット。                                   |
| `src/fs.rs`              | `FsDriver` 実装と `BareFile`。                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` 実装：バディレクトリとボリューム情報。                           |
| `src/net.rs`             | `NetDriver` 実装、`BareSock`、`BareUnboundSock` と `BareBufPool`。    |
| `src/watch.rs`           | `WatchDriver` 実装、`BareDirWatch` とディレクトリイベントキュー。                  |
| `src/mount.rs`           | `MountWatchDriver` 実装、`BareMountWatch` とホットスワップイベントキュー。         |
| `src/shm.rs`             | `ShmDriver` 実装と `BareShmRegion`。                                 |
| `src/proc.rs`            | `ProcSpawnDriver` 実装と終了状態照会。                               |
| `src/tty.rs`             | `TtyDriver` 実装、`BareRawGuard` とコンソールイベントキュー。                  |
| `src/signal.rs`          | `SignalDriver` 実装、`BareSignal` と割り込みビットマップ配信。                   |
| `tests/bare_sim.rs`      | 決定論的シミュレーション：完了注入、コア間割り込み、タイムアウトとキャンセル。                         |
| `tests/bare_ext_sim.rs`  | ドメインフックシミュレーション：ボリューム列挙、マウント、共有ページ、タスク、コンソールとシグナル。             |

## 使用方法とインターフェース

板レベルコードが先にフックを実装し、ドライバをループスレッドに渡す：

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// 板レベルフックの骨格：各メソッドが対応するハードウェアを読み取ったり操作したりする。
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // 板レベルタイマーを読み取る
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // ウェイクアップ世代番号を再検証してから wfi または hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // コア間割り込みをトリガ
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // 処理待ちのブロック完了を out_li へ移動
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // 処理待ちのネットワーク完了を out_li へ移動
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // ループスレッドはまず一時ディスクリプタをフラッシュし、それらでデバイスをプログラムしてから完了またはコア間ウェイクアップを待つ。
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // item_li[..n] でブロックデバイスをプログラム。
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` は `Arc<dyn BarePlatHook>` を受け取り、板レベルコードは同一フックのハンドルを割り込み注入用に保持でき、ループスレッドは `Rc<BareDriver>` を引き続き保持する。

### ドライバ

- `new` / `new_on`：`DriverCfg` に従ってドライバとウェイクアップハンドルを作成、論理プロセッサはデフォルトでゼロ。
- `with_shared_hook`：共有フックでドライバを作成、板レベル側が割り込み入口を保持しやすくする。
- `now_ns`：板レベルモノトニッククロックを読み取り、同時に `Clock` を満たす。
- `flush_submit`：一時ディスクリプタを取得可能なコミットキューへ移動；`submit_all` が false の場合 1 回最大 32 件まで。
- `drain_blk_submit_li` / `drain_net_submit_li`：デバイスカテゴリ別にディスクリプタを取得、書き込み件数を返す。
- `submit_wait`：まずリクエストを送出し、次に 2 つの完了リングを空にする。完了がなければタイムアウトまで `wfi` で待機し、コア間割り込みでウェイクアップされた場合は 0 を返す。
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`：処理中スロット、陳腐化した完了、キャンセル後に完了によって解放される孤児、ステージングされた記述子、取得待ち記述子のカウント。
- `local_wake`：このループを指す `BareWake` を返す。
- `BareQueue` はブロックデバイスとネットワークのサブミッションキューを区別する；`slot_leak_cnt` はドライバ破棄時にまだ返却されていないスロットを報告し、ボードレベルテストがリークを検査できるようにする。

### プラットフォームとトポロジー

- `BarePlatform<H>` は `Platform` を実装：`probe_topo` がシングルコア `BareTopo` を返し、`new_driver` が `H::default()` でフックを構築；ランタイム引数が必要な板は直接 `BareDriver::new_on` を使用。
- `BareTopo::new`（および `Default`）は単一コア同種性能トポロジを構築し、`with_cpu_li` はボード固有のプロセッサテーブルを受け付ける；`pin_current` は現在のコアを記録し、`pin_verify` は記録を照合する。
- `BareWake` は `RemoteWake` を実装する：`wake` はウェイクアップ世代番号をインクリメントし、コア間割り込みをトリガーする。`wake_from_core` は送信元コアが所有コアと同一の場合、処理待ちフラグのみを立てて割り込みはトリガーしない。

### ファイルシステム

`fs` を有効化すると `FsDriver` を実装、ハンドル型は `BareFile`、`Cap::direct_io` が true。

- 開く、読み込み、書き込み、同期、長さ調整、事前割り当て、アクセスヒントとクローズはすべてブロックコミットキューを経由し、バッファとパスは完了までタスクが保持。
- `file_stat` と `fs_stat` はデバイスが書き戻す `FileStat` をスロット結果バッファからコピー；結果バッファは固定 128 バイト。
- `fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename` と `fs_sync_dir` は状態のみ書き戻す。
- `fs_read_dir` は `Unsupported` を返す：ディレクトリエントリは可変長ファイル名を持ち、固定長ディスクリプタ ABI では表現不能、板が独自のレコード形式を必要とする。

### ネットワーク

`net` を有効化すると `NetDriver` を実装。

- `sock_open` がソケット番号を割り当ててネットワークコミットキューに制御ディスクリプタを投递、オプションビットは `op` モジュール参照；`sock_adopt` が未バインドハンドルをループ所有の `BareSock` に変換。
- `buf_pool_new` が `BareBufPool` を返し、チャンク数とチャンクサイズを記録；チャンク数またはチャンクサイズがゼロの場合は拒否。`ManagedBuf` は `Vec<u8>`。
- `sock_close` はネットワーク完了リングを経由し、完了後にハンドルを返却。

### 監視

`watch` を有効化すると `WatchDriver` を実装。

- `dir_watch_open` がパスとフィルタビットを保存、空フィルタを拒否；板がループスレッドでディレクトリ変更を取得後に `inject_dir_event` を呼び、ドライバがイベントをラッチして対応タスクをウェイクアップ。
- 監視ハンドルのデストラクタで自身のイベントと待機者をクリアし、明示的な `dir_watch_close` なしでも残留しない。
- `dir_watch_next` は一度にそのリスナーの全イベントを取得する；同一リスナーは複数のタスクが同時に待機可能であり、各待機は独立に登録され、キャンセル時は自身のみが削除されてイベントは残留しない。
- `dir_watch_close` は幂等、クローズ後のイベントは破棄、以降の待機は `Closed` を返す。
- `proc_wait_exit` と `raw_fd_wait` はネットワーク完了リングを介して動作し、それぞれ終了ステータスとレディフラグをデコードする。生ディスクリプタの監視ハンドルは `BareRawHandle` である。子プロセスの終了時、ボードがネットワークリングに `PROC_WAIT` の完了を投入する。同期クエリの分岐は存在しない。

### ドメインフック

ドメインフックはすべて `&'static dyn` 形式でドライバ内に保存され、`set_*_hook` で設定される。未設定のフックは対応する呼び出しに `Unsupported` を返させ、`IoDriver::cap()` は対応するビットをクリアする；`CAP` 定数は依然としてコンパイル時フィーチャーを反映する。`BareNullHook` はプラットフォームフックのすべて空の実装であり、テストおよびまだハードウェアに接続していないボードレベルの起動に使用される。

- `BareBlkVolumeHook`（`fs`/`watch`）：`read_dir_bulk` と `volume_info` が `FsBulkDirDriver` を支え；`mount_list` がマウント監視の初期スナップショットを提供。ディレクトリエントリは板レベルリードオンリ・ボリューム層が直接生成し、ブロックディスクリプタを介さない。
- `MountWatchDriver`（`watch`）：`mount_watch_open` は初回オープン時にフックでスナップショットを初期化する；ボード側は `inject_mount_event` でホットプラグを報告し、ドライバーはスナップショットを更新して全待機タスクをウェイクアップする。同一リスナーは複数同時待機に対応する。1リスナーのバックログが 8 件を超えると 1 つの `Overflow` に折り畳まれ、呼び出し側は `mount_list` を再読み込みすべきである。ハンドルは所有者識別子を保持し、他のドライバーに渡されると `InvalidInput` が返される。
- `BareShmHook`（`shm`）：`shm_alloc` は予約済み物理ページプールから直接マップのベースアドレスと物理ハンドルを返す；ドライバはアラインメントと長さを検証し、`BareShmRegion` の破棄時に `shm_free` を介してクォータを返却する。デフォルトのアラインメントは 4 KiB（`BARE_SHM_ALIGN`）、`shm_create_aligned` は 16 KiB（`BARE_SHM_ALIGN_MAX`）までサポートする；`shm_from_raw` は `shm_adopt` を介して移転済みの領域を引き継ぎ、デフォルトでは `Unsupported` を返す。
- `BareProcHook`（`proc`）：`spawn` は pid と標準ストリームのパイプハンドルを返し、`signal` は `ProcSignal` を投入する。子プロセスの終了時、ボードがネットワークリングに `PROC_WAIT` の完了を投入し、`proc_wait_exit` が `ProcExitStatus` をデコードする。
- `BareConsoleHook`（`tty`）：`info` は `TtyInfo` を返し、`set_raw` は切替前の元の状態を返す；`BareRawGuard` は破棄時にその状態を正確に復元し、安全にネスト可能である。ボード側は `inject_tty_event` でキー入力、中止キー、またはウィンドウサイズ変更を報告し、`tty_next_event` は全待機タスクをウェイクアップする。同一コンソールは複数同時待機に対応する；1回あたりのイベント上限は `BARE_TTY_EVENT_MAX`、イベント型は `BareTtyEvent` / `BareTtyEventKind` である。
- `BareSignalHook`（`signal`）：割り込みハンドラはアトミックなビットマップにビットを立てるだけで、`take_pending` がループコア上でそれを空にする。ドライバは各シグナルをそれ要求したリスナーにラッチしタスクをウェイクアップする。重複シグナルはマージされる。`inject_signal` はループスレッドが直接シグナルを投入するためのものだ。リスナーハンドルも同様に所有者を検証し、外部ハンドルには `InvalidInput` を返す。

## ディスクリプタ ABI

`BareSubmitItem` は `#[repr(C)]` の 12 フィールドディスクリプタ（`_pad` 明示パディングフィールド含む）、`slot_key` がゼロの場合は制御のみで完了回収しない。`op` モジュールが安定操作コードを提供：

- ファイル操作 1〜16、ネットワーク操作 32 と 33、監視操作 48 と 49。
- `flag` がオープンオプション、同期レベル、アクセスヒントまたはレディ方向を保持；`handle` がファイル、ソケット、監視またはプロセスハンドル；`off` と `arg0`、`arg1` がオフセットと追加スカラーを保持；`addr` と `len` が入力を記述、`out_addr` と `out_len` が固定長出力を記述。

`BareDoneItem` は `#[repr(C)]` の 16 バイトレコード：`slot_key` がスロットを参照、`res` がバイト数・ハンドル・負の状態、`flag` がレディまたは終了フラグ。負の状態は `IoError` にマップし、生コードを保持。
