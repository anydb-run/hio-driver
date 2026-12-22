# hio_mac

hio ランタイムの macOS バックエンド。`kqueue` の `kevent64` インターフェースを直接使用して実装し、シングルコア実行ループへトポロジーおよび QoS 管理、スレッド間ウェイクアップ、ソケットレディネスキャッシュ、TCP、UDP、Unix ドメインソケット、およびオンデマンド起動ファイルプールの提供を行う。

macOS には `eventfd` がなく、ソケットへの非同期サブミットもできない。`hio_mac` は一つの `kqueue` ディスクリプタでループを担い、サブミット・ハーベスト・ウェイクアップを同一パスに集約する。通常ファイルは `kqueue` で駆動できないため、オンデマンド起動のファイルプールのスレッドに任せる。

## 核心的特徴

- 単一記述子イベントループ：サブミット・ハーベスト・ウェイクアップは `kqueue` を一つ共用する。変更は 128 件単位でバッチ送られ、`EV_ERROR` の受領を確認する。イベントバッチ上限も同様に 128。
- エッジトリガ式レディネス：初回アドプト時に `EVFILT_READ` と `EVFILT_WRITE`（`EV_CLEAR`）を一時退避し、次の `submit_wait` で一括登録サブミットする。定常時の送受は変更をサブミットしない。ハンドルラッパーは共有エンジンの `hio_reactor::Sock` を使い、`Rc<SockReady>` のシングルコアキャッシュに直接接続し、ホットパスはロックフリー。サブミット成功後は消費済みプレフィックスに基づき `set_registered(true)` を直接書き込み、`udata` のデコードやテーブル参照を行わない。ペアリングフィルタのマーキングコストは変更長に影響されない。消費済みプレフィックスは `change_head` カーソルで進められ、尾部の移動は不要。プレフィックスがペアリング途中で切り詰められた場合、該当ペアは保留状態を保ち、消費済み分のみを減算する。ソケット解放時はその変更のみを tombstone 化し対応する保留項目を削除し、尾部は次のサブミット時に一括圧縮する。ソケットごとに他のインデックスを並べ替えない。
- パーティション単位遅延解放：ディスクリプタを借用中のループがクローズされた場合、解放項目は所属ループごとにグループ化してキューイングされる。各ラウンドでは自ループのグループのみを取得し、他ループの解放待ち項目はスキャン対象外である。消失済みループのグループはカーネル完了前に本スレッドが一括解放する。
- 基本ページとアライメントの自動調整：`getattrlistbulk` のバッチバッファは `hio_buf::page_byte()` に従って切り上げ。`F_PREALLOCATE` の範囲は `hio_buf::io_align()`（4 KiB 以上の基本ページ）に従って外側に切り上げられ、4 KiB を Apple Silicon のページサイズとして扱わなくなった。
- スレッド間ウェイクアップ：`MacWake` は共有ウェイクフラグと登録済みの `EVFILT_USER` を保持する。対象ループが実行中の場合はフラグのみを変更し、対象がスリープ中またはスリープ直前の場合のみ `NOTE_TRIGGER` でカーネルに入る。
- QoS 配置：`MacTopo` が `hw.perflevel*` から P コアと E コアを解析し、配置時に `pthread` の QoS クラスを設定して Mach キャッシュアフィニティのヒントを付与する。イベントループは `QOS_CLASS_USER_INTERACTIVE` を取り、ブロッキングワーカースレッドは `background_worker_init` 経由で `QOS_CLASS_UTILITY` を取得できる。カーネルが拒否した場合は継承したクラスのみを残す。ディスクプールのワーカークラスは `hio_fsblock` が自ら検出する。
- オプションのディスクプール：`hio_fsblock::FsPool` は初回ファイル操作時に起動し、ワーカースレッドが `QOS_CLASS_USER_INITIATED` で P コアに residency を保つことで、同期バースト時のクロスクラスタウェイクアップ遅延を回避する。コアとワーカースレッド間は 128 バイトアライメントの SPS C リング 2 本で通信し、リングスロットは単一キャッシュライン以内に制限（`FsOp` ≤ 48 バイト、`SubJob` と `DoneJob` ≤ 64 バイト）。遊休の `OpenPath` と `IovSet` ボックスはプールに戻して再利用する。
- 同期デストラクション：`MacFile` と `MacSock` の `Drop` は、デフォルトの `file_drop` / `sock_drop` を経由して呼び出しスレッド上でディスクリプタとレディ登録を直接解放する。タスクの割り当てを行わず、ループの稼働にも依存しない。
- 直交機能のスライシング：`net`、`tcp`、`udp`、`uds`、`fs`、`watch`、`shm`、`proc`、`tty`、`signal` がそれぞれゲート制御され、必要に応じて対応するプリミティブを導入する。

## 特徴ゲートコントロール

- デフォルトの空フィーチャ：`MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`
- `net`（連動して `hio_posix/net`、`hio_reactor/net`、`ihash`、`hio_slab` を有効化）：`UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、`hio_reactor` の共有レディテーブル
- `tcp`（連動して `net`、`hio_posix/tcp`、`hio_reactor/tcp` を有効化）：`TcpDriver` 実装、`connectx` による接続確立、ベクトル送受信、`kevent64_s::data` のヒントに基づくマネージド受信
- `idle`（連動して `tcp`、`hio_posix/idle`、`hio_slab/idle` を有効化）：`IdlePoll`、アイドル時の一括リッスン用に使用されるプライベートな一回限りの `kqueue` ポーラー
- `udp`（連動して `net`、`hio_posix/udp`、`hio_reactor/udp` を有効化）：`UdpDriver` 実装、一括送受信、ECN 送受信、接続ソケットの宛先検証
- `uds`（連動して `net`、`hio_posix/uds`、`hio_reactor/uds` を有効化）：`UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` による複数ハンドル原子渡し）
- `fs`（連動して `hio_fsblock`、`hio_posix/fs` を有効化）：`MacFile`、`hio_fsblock` の `FsOp`/`FsPool`、非同期ファイル一式と `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）
- `watch`（`hio_posix/fs`、`hio_fsblock` と `hio_slab` を連動して有効化）：`WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/パイプ）と `MountWatchDriver`（`EVFILT_FS` + `getfsstat`）；ディレクトリとマウントテーブルのスキャンはすべてディスクプール上で実行
- `shm`（`hio_posix/shm` を連動して有効化）：`ShmDriver` と `MacShm`（`shm_open` + `mmap`）
- `proc`（`hio_posix/proc` を連動して有効化）：`ProcSpawnDriver`（`posix_spawnp` のホワイトリスト継承、`Suspend`/`Resume`/`Kill`）
- `tty`（`hio_posix/tty` を連動して有効化）：`TtyDriver` と `MacRawGuard`
- `signal`（`hio_posix/signal`、`parking_lot`、`hio_slab` を連動して有効化）：`SignalDriver` と `MacSignal`（`EVFILT_SIGNAL`）

`fs` と `tcp` を同時に有効化した場合、`MacDriver` は追加で `SendFileHost` と `SendFileDriver` を実装し、Darwin の `sendfile` によりファイル区間をソケットに送信する。

## ファイル構成

- `src/lib.rs`：モジュール構成、特徴ゲートコントロール、および crate ルートでの公開エクスポート。
- `src/tune.rs`：プラットフォーム非依存の純粋導出：QoS クラスマッピング、待機タイムアウトのティック単位丸め、`io_align` 区間の丸めと検出フォールバック。非 Darwin ホストでも単体テスト可能。
- `src/topo.rs`：`MacTopo` のトポロジー解析と QoS 配置、ベーシスページと省電力モード検出、`MacClock`、`mono_now_ns`。
- `src/wake.rs`：共有ウェイクフラグと `EVFILT_USER` によるウェイクアップ実装 `MacWake`。
- `src/kqueue.rs`：`MacPlatform`、`MacDriver` と `kevent64` イベントループ、共有のレディ状態 `ReactorInner`；一時保存リストは `change_head` カーソルと墓碑マークによりソケットごとの搬移を排除し、`compact_dead_change` は次のコミット時に一括で圧縮、解放と書き込み関心変更は `hio_slab::DeferQueue` に投入、補助排空の登録は `hio_posix::aux` を再利用。
- `src/watch.rs`：ディレクトリ、プロセス終了、生記述子監視の `WatchDriver` 実装；スロットテーブルは `hio_slab::GenSlab` を再利用し、監視トークンは上位ビットに watch マークを保持、クローズされたハンドルは `DeferQueue` の遅延キューに入る。
- `src/net.rs`：`UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、`ReactorHost` 実装、および `NetDriver` / `NetStdDriver` からの共有エンジンへのフォワード。
- `src/tcp.rs`：`TcpDriver` 転送、`connectx` 接続、`SendFileHost` 実装（1回の `sendfile`、上限 `u64::MAX`）と `StreamVecHost` の `writev` 分散送信。
- `src/udp.rs`：`UdpDriver` フォワードと `UdpBatchHost` の `recvmsg_x`/`sendmsg_x` バッチ処理およびパケット単位のフォールバック。
- `src/uds.rs`：`UdsDriver` フォワード。Unix ドメインアドレス、バインド、陳腐化パスの回収は共有エンジンと `hio_posix::uds` が提供。
- `src/fs.rs`：不透明な `MacFile` ハンドル、`FsBlockHost` バインド、`FsDriver` と `SendFileDriver` フォワード。`file_alloc` はディスクプールに渡す前に区間を `io_align` で丸め、ディスクプールと汎用ファイル操作は `hio_fsblock` から、POSIX ファイルヘルパーは `hio_posix` から。
- `src/fs_bulk.rs`：`FsBulkDirDriver` の `getattrlistbulk` バッチスキャンとボリューム情報読み取り。バッチバッファはベーシスページで上丸め。
- `src/fs_ext.rs`：`FsExtDriver` の分散読み書き、範囲ロック、リンクとタイムスタンプ。
- `src/net_ext.rs`：`NetExtDriver` のソケットチューニング、非消費ピーキング、分散データグラム。
- `src/uds_pass.rs`：`SCM_RIGHTS` による複数ハンドル転送と `MAX_PASS_FD`。
- `src/mount.rs`：`EVFILT_FS` + `getfsstat` によるマウントテーブルスナップショットと差分マージ（`hio_trait::diff_mount_li` を再利用、残容量と総容量の変化は再マウントとみなさない）；ハンドルスロットは `hio_slab::GenSlab` を再利用し、ブロックサイズ、総容量、空き容量は `statfs` から直接取得；フィルターは初回スナップショットの前に登録され、スナップショットと `pathconf` はともにディスクプール上で実行。
- `tests/unit/`：`kqueue.rs`、`net.rs`、`mount.rs`、`watch.rs`、`topo.rs`、`tune.rs`、`signal.rs` および `tcp.rs` がステージングコミット、レディテーブル、プラットフォーム検出、シグナル応答、遅延解放およびクローズ句柄のターゲット解析をカバーしている；`tests/net_ready.rs` などの統合テストは `tests/` ルートディレクトリに配置されている。
- `examples/wake_cancel.rs`：スレッド間ウェイクアップ、Aux ドレイン、一時保持サブミット、アイドルリクレームのデモ。

## 使用法とインターフェース

以下は完全な実行可能な例で、[examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs) に対応する：

```rust
//! 単一の macOS イベントループにおけるスレッド間ウェイクアップ、補助ドレイン、一時退避サブミット。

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

  /// デモで送信側を実行に許容する時間。
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// 送信側の 2 回のウェイクアップ間隔。
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// デモ終了の短時間待機上限。
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// 生産者が 1 回のウェイクアップごとにプッシュするエントリ数。
  const ITEM_CNT: usize = 3;

  /// ループが各待機の前後でドレインする補助ソース。
  struct DrainHook {
    /// 生産者がプッシュ済みだがループがまだ解放していないエントリ数。
    pending: Arc<AtomicUsize>,
    /// このフックがループのライフサイクル内で解放したエントリ数。
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// デモを実行。
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ではスレッド id を固定できないため、配置時に選択コアの QoS クラスを要求し、
    // 隣接に Mach キャッシュアフィニティのヒントを付与する。
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // ループは参照のみ弱参照保持し、ソース自身はライフサイクルを自己管理する。
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // 通常の OS スレッドはループを保持しないため、ウェイクアップカウントを増やすのみで、
    // 補助ドレインに作業をプッシュする。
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
    // ループがアイドルにリセットする前に到達したウェイクアップは、次ラウンドがカーネルイベントなしの
    // 非ブロッキングスキャンになるだけなので、送信側は実際にウェイクアップイベントを 1 つハーベストするまで持続的にウェイクアップする。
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

    // ベーシックビルドではカーネル変更を一時退避しないため、フラッシュは何も提出しない。
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // 有界待機は完了しなくても、タイマー期限切れ後に帰ってくる。
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // アイドル回収はドレイン済みバーストが残したバッファを解放する。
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

### ベースドライバーとスレッド間ウェイクアップ

- `MacPlatform` は `Platform` を実装し、`probe_topo` は `MacTopo` を返す。`new_driver` は現在のスレッドにバインドした `Rc<MacDriver>` とスレッド間渡しが可能な `MacWake` を作成し、現在のスレッドを `QOS_CLASS_USER_INTERACTIVE` に設定する（ベストエフォート）。`MacDriver::new` は同等に使用可能。`new_with_tick` は待機ティックを直接受け取る。
- `MacDriver` は `IoDriver` を実装し、`flush_submit`、`submit_wait`、`reclaim_idle`、`local_wake` を提供する。`submit_wait(None)` は完了・ウェイクアップ・シグナルのいずれかを待機し、`Some(d)` は待機時間を制限する。ティックをインストールした後は非ゼロの待機をそのティックに上丸めする。ティック未インストールまたはゼロ待機は元の時間を保持し、`i32::MAX` 秒を超えるタイムアウトは切り捨てられる。
- `MacDriver` はまた `cfg`、`timer_tick_ns`、`kq_fd`、`wake_event_cnt`、`pending_change_cnt`、`register_aux_drain` を持つ。`net` を有効化すると `ready_live_cnt`、`ready_seg_cnt` が利用可能、`fs` を有効化すると `fs_pool_started` と `fs_pool` が利用可能。
- `AuxDrain::drain` は今ラウンドで処理したエントリ数を返す。`submit_wait` はスリープ前と復帰後のそれぞれで登録済みソースを一度ずつドレインするため、コアスレッドがプッシュしたエントリはタイマーを待つ必要がなく、他スレッドがプッシュしたエントリはウェイクアップとともに届く。
- `MacWake` は `RemoteWake` を実装し、`wake` は任意のスレッドから呼び出せる。ハンドルがクローズされた後の呼び出しは空操作になる。対象ループが実行中は共有フラグのみを設定し、対象がアイドル状態のときのみ `EVFILT_USER` をトリガーする。

### トポロジー検出とクロック

- `MacTopo` は `Topology` を実装し、`hw.nperflevels` および `hw.perflevel{level}.logicalcpu`、`hw.perflevel{level}.physicalcpu` を読み取る。レベル 0 をパフォーマンスコア、その他をエフィシェンシーコアとして分類する。該当ツリーが欠けると `hw.logicalcpu`、`hw.ncpu`、`hw.physicalcpu` にフォールバックする。
- `pin_current` はコア種別に応じて `QOS_CLASS_USER_INTERACTIVE` または `QOS_CLASS_UTILITY` を設定し、`thread_affinity_policy` でキャッシュアフィニティラベルを書き込む。`pin_verify` はアフィニティポリシーを読み戻し、カーネルがクエリ非サポートの場合はスレッドの QoS ヒントに切り替える。
- `probe_page_byte` はまず `hw.pagesize` を読み、失敗時は `hio_buf::page_byte()` にフォールバック、さらに失敗時は 4 KiB。`probe_low_power` は `HIO_LOW_POWER` のみを読み、欠如または `0` であれば `false`。検出失敗でバーストポーリングを誤って有効にしない。
- `profile_env` はベーシスページ、省電力モード、プリセットを `ProfileEnv` に統合する。macOS には NUMA と cgroup がなく、両者は無効のまま。
- `background_worker_init` は `hio_exec::BlockingCfg::with_worker_init` に直接渡せる。`MacDriver` 作成時に同一プリミティブで現在のスレッドをインタラクティブクラスに設定する。いずれも `pthread_set_qos_class_np` で現在のスレッドを設定し、失敗時は継承したクラスのみを保持。
- `MacClock` は `Clock` を実装し、`now_ns` と `mono_now_ns` はともに `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` を読み取る。このクロックは commpage によって提供され、サンプリングはシステムコールに入らず、プロセスライフタイムにわたり単調性を保つ。
- `platform` モジュールは macOS ビルドでのみ存在し、`IS_NATIVE` は常に真。

### ハードウェア適応モード

- ページサイズは `hw.pagesize` が基準、`io_align` は `max(4 KiB, page_byte)`。Apple Silicon の 16 KiB ページは直接 I/O バッファと事前割り当て区間を同時に制約する。
- イベントループはデフォルトで呼び出し側の正確な待機を保持する。`new_with_tick` で非ゼロのティックを渡した場合は有界タイムアウトをそのティックに上丸めし、ゼロタイムアウトは依然 1 回の非ブロッキングスキャンのみ。
- P/E コアは `hw.perflevel*` で判定し、欠如時はすべて P コアにフォールバック。イベントループはインタラクティブクラス、ブロッキングスレッドはユーティリティクラスをインストール可能。設定は実行中に安全に失敗でき、既にコアバインド済みのスレッドはそのコアクラスを保持。
- 省電力モードは起動側が `HIO_LOW_POWER` で宣言（空でないかつ `0` でなければ有効）。セット後ランタイムは `Interrupt` を強制し NAPI を無効化。macOS バックエンドは電池状態を自身で推測しない。

### 汎用ソケットとバッファ

`net` 特徴の有効化が必要。

- `UnboundSock` は特定のループに未割当ての記述子をラップし、`AsRawFd` と `AsFd` を実装する。`domain`、`sock_type` でプロトコルファミリーとタイプを確認でき、コア間で値渡しで移行できる。
- `MacSock` はループに引き取られたソケットで、`raw_fd`、`domain`、`sock_type`、`AsRawFd` を提供する。スレッド間渡し不可。デストラクタ実行時にレディスロットを返却する。
- `MacBufPool` と `MacManagedBuf` はそれぞれ `hio_buf::ManagedBufPool` と `ManagedBuf` の型エイリアスであり、他のバックエンドと同一の実装を共有する。プールは `buf_cap`、`buf_len`、`live_buf_cnt`、`total_arena_cnt`、`mapped_byte_cnt` を提供する；バッファは `len`、`cap`、`is_empty`、`class`、`as_slice` を提供し、`Deref<[u8]>`、`AsRef<[u8]>`、`IoBuf`、`IoBufMut`、`SetLen` を実装する。
- `MacDriver` は `NetDriver` を実装し、`sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close` および既定の `sock_drop` を提供する。新規ディスクリプタは一律ノンブロッキング、`FD_CLOEXEC`、`SO_NOSIGPIPE` に設定し、`SockCfg` に従ってアドレス再利用、`TCP_NODELAY`、送受信バッファ、`IPV6_V6ONLY` を適用する。また `suspend_sock` と `resume_sock` を備える：アイドル時に停泊するとメインループのフィルタのみを削除し、句柄とレディ槽を保持する；停泊解除時はその場で再挂载し、再養子化もレディ状態の割り当ても行わない。
- アドレスエンコードでは `sin_len` または `sin6_len` に書き込む。デコード時はまずアドレスファミリーと対応バリアントを覆うのに十分な長さであることを検証し、その上でフィールドを読み取る。

### TCP 転送とファイル転送

- `tcp` 特徴を有効にすると、`MacDriver` は `TcpDriver` を実装する：`tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec`、`tcp_shutdown`。
- `tcp_connect_with` は `connectx` を呼び出して最初のパケットを SYN に添えて送信する；カーネルが拒否した場合は当該エラーをそのまま上位へ伝播し、通常の `connect` 経由のリトライで原因を上書きしない。非同期接続が完了した後、`SO_ERROR` で成功と拒否を区別する。
- ベクター送受信は `readv` と `writev` を使用する。`iovec` が 16 個以内はスタックに置き、超過分はヒープに移し `IOV_MAX` に制限される。`tcp_send_zc` は Darwin にゼロコピーパスがなく、`tcp_send` と同一である。
- `tcp_recv_managed` はレディイベントが付帯するバイト数ヒントを読み、必要に応じて `FIONREAD` と `MSG_PEEK` 一回で裏付け取り、そのヒントに基づき最小サイズのプールブロックを借用する。ヒントが的外れの場合はプールブロックを返却して再スリープする。
- `fs` と `tcp` を同時に有効にすると、`MacDriver::send_file_fd` は生ディスクリプタのエントリポイントを保ち、内部で共有スケルトン `send_file_range` に転送する；`SendFileDriver::send_file_raw` はファイル句柄をディスクリプタに解析してから同一エントリポイントを通過する。バリデーション、書き込み可能ビットのバックオフ、エラー分類は hio_reactor にあり、本 crate は `sendfile` を一度だけ実行する：残量を一括で渡す（`SendFileHost::TRANSFER_MAX` は `u64::MAX`）、Darwin では `EAGAIN` またはシグナル割り込み時もすでに進捗したバイト数を書き戻し、その値を本ステップの進捗量としてスケルトンに渡す。
- 長さがゼロの場合はクランプ以前に `Ok(0)` を返す：`sendfile` はそれをファイル末尾まで送信と解釈する。長さがゼロを超えると、オフセットが `off_t` の上限を超えていれば `InvalidInput` を報告し、区間は `off_t::MAX` で切り詰められ、負オフセットへのラップアラウンドは起こらない；各ウェイトの後、ターゲットディスクリプタを再解析し、クローズ済みの句柄はカーネル呼び出しの前に `EBADF` を返す。

### UDP バッチ処理と ECN

`udp` 特徴の有効化が必要。

- `MacDriver` は `UdpDriver` を実装し、同期設定（`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`）、非同期の単パケット・バッチ送受信（`udp_recv_from`、`udp_recv_connected`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`）、ノンブロッキング高速パス（`try_recv_from`、`try_recv_connected`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`）を含む。
- バッチ上限はバッチ容量で決まる。`recvmsg_x` と `sendmsg_x` は `dlsym(RTLD_DEFAULT, ...)` を介して所属ループスレッドで初回使用時に一度のみ解決し、スレッドローカルユニットにキャッシュする。したがってバッチエントリポイントは原子量を読み取らない；シンボルが欠如しているか `ENOSYS`、`ENOTSUP`、`EOPNOTSUPP` を返した場合はパケット単位で `recvmsg` と `sendmsg` にフォールバックする。デバッグビルドで `HIO_MAC_UDP_NO_MSG_X` を設定するとフォールバックパスを強制でき、変数とシンボルはループスレッドごとに一度のみ読み取られる。
- `udp_send_connected` と `try_send_connected` は接続済みソケット上で宛先アドレスを省略し、XNU が `EISCONN` で明示的なアドレスを拒否するのを防ぐ；`udp_recv_connected` と `try_recv_connected` は送信元アドレスを省略しバイト数のみ返す、カーネルの接続済みセマンティクスと一致する。
- `MsghdrX` は XNU の `struct msghdr_x` に基づき宣言され、コンパイル期アサーションで公開 `msghdr` の各フィールドオフセットおよび全体のサイズ・アラインメントをその構造に固定する。
- 受信側は `IP_RECVTOS` または `IPV6_RECVTCLASS` でパケットごとのトラフィッククラスを読み、下位 2 ビットを ECN コードポイントとして取得する。`set_tos_ecn` はそれぞれ `IP_TOS` と `IPV6_TCLASS` に書き込む。
- コネクテッドソケットのバッチ送信では、まず `getpeername` で対側を読み出しパケットごとに照合する。一致しない場合は `EISCONN` を報告し、`sendmsg_x` がコネクテッド_fastパスで宛先アドレスを黙って無視するのを防ぐ。
- `set_gro` はリクエストを受け付けるが結合は実行せず、`gso_max_seg` は 1 を返す。`udp_send_gso` は各セグメントを独立したデータグラムとしてバッチ呼び出しに渡す。

### Unix ドメインソケット

`uds` 特徴の有効化が必要。

- `MacDriver` は `UdsDriver` を実装し、`uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send`、`uds_shutdown` を提供する。
- パスは空でないファイルシステムパスでなければならない。先頭バイトが NUL の抽象名は拒否され、内部 NUL や末尾 NUL 込みで `sun_path` に収まらない長さもエラーとする。エンコード時に `sun_len` を書き込み、アドレスファミリー・パス・末尾 NUL を覆う長さとする。
- `uds_bind` が `EADDRINUSE` に遭遇した場合は、まずデータグラムのプローブで該パスに接続を試みる。ソケットファイルのまま `ECONNREFUSED` を返す陳腐化エントリのみ削除して再試行し、アクティブなリスナー・通常ファイル・ディレクトリ・シンボリックリンクはそのまま残す。

### 句柄の遅延解放

- ディレクトリ監視とマウント監視の句柄はループ状態が借用されている間に破棄されると、スロットとディスクリプタをスレッドローカル `hio_slab::DeferQueue` 遅延キューに委譲し、次の `submit_wait` でクローズする；ディスクリプタは `EV_DELETE` が完了するまで開いたまま保持され、同一ディスクリプタ記号を再利用する新規監視の削除を避ける。
- `MacSignal` はループ状態が借用されている間に破棄されると、スロットと世代マーカーをスレッドローカル遅延キューにプッシュし、次の `submit_wait` がスロット解放、`EV_DELETE`、プロセスレベルの arm カウンタのデクリメンテーションを完了する；ループクローズ時は本ループに残ったキュー項目をそのまま破棄する、シャットダウンで統一的に解放済みであるため。
- ソケット解放キューが空の場合は弱参照のダウングレードと属主比較をスキップし、アイドルラウンドでこの処理コストが発生しない。
- `MacDirWatch` はディレクトリレベルのダーティイベントのみを生成します（`name` は空、ヒープ割り当てゼロ）。呼び出し側は `FsBulkDirDriver` と連携して再スキャンを実行します。XNU の `EVFILT_VNODE` は子ファイル名を提供しないため、ハンドルはパスを保存せず、スナップショット状態も保持しません。`RENAME` のみを購読する場合、ディレクトリの `NOTE_WRITE` も同時に購読します。これにより、ディレクトリ内のエントリがリネームされると、空の名前を持つ `RenameTo` による再スキャン通知が一度発生します。
- マウントテーブルの `getfsstat` と各マウントポイントの `pathconf` はすべて `MacDriver::fs_pool` に委譲されます。ネットワークマウントやスリープ中の外付けボリュームに対するブロッキング呼び出しはイベントループスレッドをブロックしません。
- マウント監視は `mount_watch_open` でまず `EVFILT_FS` を登録し、最初の `mount_watch_next` ではベースラインを構築するのみです。以降の各ラウンドでは、まず `dirty` をクリアし、新しいスナップショットを取得して差分マージを行い、変更がなければスリープします。スナップショット取得中に通知が到着した場合、次のラウンドで即座にウェイクアップされ、通知が飲み込まれることはありません。同一ハンドル上の並行待機は、提交された順序でスナップショットに番号を付け、更新されたスナップショットの復旧より古いスナップショットは破棄され、ベースラインが後退することはありません。
- ディレクトリ待機は、待機トークンに基づいて waker を登録します。最初の待機はインラインで処理され、競合が発生した場合にのみ `GenSlab<Waker>` を遅延使用します。キャンセル時には自身の登録のみが削除され、イベントによるウェイクアップは生存しているすべての待機を呼び出しますが、`pending` は依然として単一の待機者によって取り除かれます。マウント待機スロットは、待機者ごとに `WaitSet` を登録し、並行待機とキャンセル時には自身の登録のみが削除されます。
- `dir_watch_close` と `mount_watch_close` はハンドルの所有者を検証し、`MacDriver` を跨ぐ呼び出しでは `InvalidInput` を返します。消費されたハンドルは、依然としてその所有者ループによってデストラクション時に解放されます。

### ファイル操作とディスクプール

`fs` または `watch` フィーチャーの有効化が必要です。`watch` のディレクトリとマウントテーブルのスキャンは、同じディスクプー ルを再利用します。

- `MacFile` は `raw_fd`、`AsRawFd`、`Debug` を提供する。記述子は `Rc<OwnedFd>` で保持され、実行中操作は自身のクローンを持つ。future をキャンセルしハンドルを破棄した後でも、最後の保持者がクローズする。
- `hio_fsblock::FsPool` は `MacDriver::fs_pool` がオンデマンド起動。`submit` は `FsFuture` を返し、`submit_batch` は入順で並べた `Vec<FsFuture<R>>` を返し、出力はいずれも `(FsOutcome, R)`。`live_slot_cnt`、`in_flight_cnt`、`skipped_cancel_cnt`、`worker_qos` は観測用。
- `FsOp` は `nop`、`callback`、および呼び出し側が記述子とバッファの生存を保証する非安全コンストラクタ `read_at`、`write_at` を提供する。future が早期に破棄された場合はリングスロットのキャンセルフラグでショートカットし、破棄されたペイロードはスロット脇に停車させ、コアスレッドが完了イベントをドレインする際に解放する。
- コアスレッドとワーカースレッド間は 256 スロットの単一プロデューサ・単一コンシューマリング 2 本で、2 つのインデックスはそれぞれ 128 バイトキャッシュライン 1 本を占有する。ワーカースレッドのスリープ前とコアスレッドのノックベル前は `SeqCst` バリアを実行し、ARM64 でストアとロードの並べ替えによりウェイクアップが失われるのを防ぐ。ワーカースレッドは操作の panic を捕捉してエラー完了を publish し、リングスロットの恒久的な喪失を防ぐ。
- `MacDriver` は `FsDriver` を実装：`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、デフォルトの `file_drop`、および `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- Darwin には `O_DIRECT` がなく、`Cap::direct_io` が真の場合、オープン時に `F_NOCACHE` でそのディスクリプタのユニファイドバッファキャッシュを無効化し、このヒントを拒否するとオープンが失敗する。`no_cache` はベストエフォートでキャッシュを無効化するのみ。通常リード・ライトはそれぞれ `pread` と `pwrite` でワーカースレッドに委ね、1 回あたりの長さは `i32::MAX` 以下。`O_APPEND` 付きハンドルは `write` に切り替える。XNU は `pwrite` で追記セマンティクスを破棄するため。
- `file_sync` の `SyncMode::Data` と `SyncMode::Barrier` は `F_BARRIERFSYNC`、`SyncMode::Full` は `F_FULLFSYNC` を通す。ボリュームが対応コマンド非サポートの場合は `fsync` にフォールバックする。`fs_sync_dir` は `O_DIRECTORY` でディレクトリを開いてから `F_FULLFSYNC` を実行する。
- `file_alloc` はまず `[off, off + len)` を `io_align` で外丸め、次に `F_PREALLOCATE` と `F_PEOFPOSMODE` でターゲット末尾まで事前割り当てする。まず連続性を要求し、失敗したら連続性を外して再試行。丸めが `i64::MAX` を超過する場合は元の区間を保持して範囲チェックに委ね、そもそも範囲外のリクエストは無効入力として返し、ラップアラウンドしない。
- `F_NOCACHE` でオープンしたディスクリプタはユニファイドキャッシュを経ないため、リード・ライトバッファとファイル区間は `io_align` 境界にアライメントする必要がある。バッファ側は `hio_buf::AlignedBuf` が保証し、`file_advise` は `F_RDAHEAD` でシーケンシャルプリロードを切り替え、`Advise::DontNeed` は即座に返す。

### macOS 以外へのクロスビルド

macOS 以外のターゲットではドライバ、ネットワーク、ファイルモジュールをコンパイルせず、`platform` モジュールも存在しない。crate は空のルートモジュールのみを保持する。上位ワークスペースは Linux、Windows などの環境でクロスプラットフォームコンパイルとチェックを完了できる。
