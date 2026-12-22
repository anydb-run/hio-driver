[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio ランタイムの Windows バックエンド。MSVC ツールチェーンを対象とし、I/O 完了ポートと Windows 11 の `IoRing` を直接基盤として実装され、シングルコア実行ループにプロセッサグループトポロジ、スレッド間ウェイクアップ、TCP、UDP、Unix ドメインソケット、ファイルプリミティブを提供する。

Windows の I/O 完了ポートはイベント種別を区別せず、1 回の待機で複数の完了レコードを同時に回収できる。`hio_win` はループごとにコンカレンシー 1 の専用ポートを作成し、投入、回収、ウェイクアップを同一スレッドに集約する。論理プロセッサが 64 を超える場合、アフィニティはプロセッサグループ単位でエンコードされる。ファイル層では、Windows 11 上で `IoRing` の完了イベントを `NtAssociateWaitCompletionPacket` 経由で同一ポートに集約し、旧カーネルと未対応の操作は Overlapped にフォールバックする。

## 主な特徴

- マルチプロセッサグループ：`WinTopo` は `GetLogicalProcessorInformationEx` でプロセッサコア、NUMA ノード、グループアフィニティを読み取り、`GetProcessGroupAffinity` でプロセスから利用できないプロセッサを除外する。CPU 識別子は `グループ番号 << 6 | グループ内ビット` としてエンコードされ、配置時には `SetThreadGroupAffinity` を呼び出す。
- 割り当てゼロの完了スロット：各インフライト操作は、64 バイトでキャッシュラインにアラインされたスロットを 1 つ占有する。先頭 32 バイトは 64 ビット `OVERLAPPED` をちょうど覆い、カーネルが返すアドレスはそのままスロットアドレスとなる。4KB ページベースアドレスキャッシュがアドレスをスロットへ逆引きし、外部由来または期限切れのアドレスは逆参照せずに破棄する。1 回の `GetQueuedCompletionStatusEx` で最大 256 件のレコードを回収する。
- システムコール不要のウェイクアップ：`WinWake` は、実行中、通知済み、アイドルの 3 状態を取る共有フラグで送信側と対象ループを調整する。対象ループが実行中、または保留中の通知がすでにある場合はアトミックフラグを変更するだけで、対象がアイドルに入った場合にのみ `PostQueuedCompletionStatus` でウェイクアップレコードを投入する。
- 拡張ポインタの遅延解決：`AcceptEx`、`GetAcceptExSockaddrs`、`ConnectEx`、`TransmitFile`、`WSARecvMsg`、`WSASendMsg` はいずれも、アドレスファミリごとに各ループ内で一度だけ問い合わせて結果をキャッシュし、失敗もキャッシュする。初期化時には `XP1_IFS_HANDLES` で各アドレスファミリをプローブし、対応している場合は `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` と `FILE_SKIP_SET_EVENT_ON_HANDLE` を設定して、同期完了ではレコードを投入しなくする。
- 管理付き受信：`tcp_recv_managed` はまず 0 バイトの `WSARecv` で受信可能になるのを待ち、バッファを消費しない。続いて `FIONREAD` で読み取り可能なバイト数を取得し、そのヒントに基づいて最も近いサイズクラスを借り、一度で読み込む。
- UDP セグメンテーションと結合：`UDP_SEND_MSG_SIZE` は送信側セグメンテーション（USO）を提供し、1 回で最大 512 セグメント、IPv4 のペイロード上限は 65507 バイト、IPv6 は 65487 バイトである。`UDP_RECV_MAX_COALESCED_SIZE` は受信側結合（URO）を有効にし、`UDP_COALESCED_INFO` とトラフィッククラスは `WSAMSG` コントロールバッファから境界を検証しながらデコードされる。ソケットの引き取り時には `SIO_UDP_CONNRESET` で ICMP ポート到達不能エラーの報告を無効化する。
- Unix ドメインソケット：Windows 10 以降の `AF_UNIX` ストリームソケットで、パスは UTF-8 でエンコードして NUL 終端とし、空パス、抽象名、内部 NUL、長すぎるパスを拒否する。クライアントは接続前に 3 バイトの空アドレスへバインドする。`WSAEADDRINUSE` の場合は、依然リパースポイントであり、かつ接続プローブが `WSAECONNREFUSED` を返す stale ソケットファイルだけを削除する。
- ファイル・ディレクトリプリミティブ：Windows 11 の `IoRing` が位置指定読み書きとフラッシュを担当し、追加書き込み、メタデータ操作、旧カーネルは Overlapped 経由となる。オープン時のタイムアウト経路、長さの書き換え、ディレクトリ列挙などのブロッキング呼び出しは、初回使用時に起動するシングルスレッドの `FsOffload` に委譲する。`TransmitFile` はファイル区間をソケットへ送信し、1 回の上限は 0x7FFF_FFFE バイトである。

## フィーチャーゲート

| フィーチャー名 | 連動して有効化 | 追加される機能 |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| デフォルトは空のフィーチャー | なし | `WinPlatform`、`WinDriver`、`WinWake`、`WinTopo`、`WinClock`、`mono_now_ns`、`AuxDrain`、`WinError` |
| `net` | なし | `UnboundSock`、`WinSock`、`WinBufPool`、`WinManagedBuf`、`NetDriver` の実装 |
| `tcp` | `net` | `TcpDriver` の実装、`AcceptEx`/`ConnectEx` による接続確立、ベクター送受信、管理付き受信 |
| `udp` | `net` | `UdpDriver` の実装、64 パケットのバッチ送受信、USO/URO、ECN |
| `uds` | `net` | `UdsDriver` の実装、`AF_UNIX` パスのエンコードと stale パスの回収 |
| `fs` | なし | `WinFile`、`IoRingSummary`、`FsDriver` の実装、`IoRing` プローブと `FsOffload` |
| `signal` | なし | `WinSignal`、`SignalDriver` の実装、`simulate_ctrl_event` |

`fs` と `tcp` を同時に有効にすると、`WinDriver` は `SendFileDriver` を追加で実装し、`send_file_handle` と `send_file_raw` を提供して、`TransmitFile` でファイルからソケットへの転送を行う。

## ファイル構成

- `src/lib.rs`：モジュール構成、フィーチャーゲート、crate ルートの公開エクスポート。
- `src/error.rs`：`WinError` と `io::Error` への変換。
- `src/iocp.rs`：`WinPlatform`、`WinDriver`、`AuxDrain`、スロットテーブル、ページアドレスキャッシュ、I/O 完了ポートの回収。
- `src/topo.rs`：`WinTopo`、プロセッサグループと NUMA の検出、`WinClock`、`mono_now_ns`。
- `src/wake.rs`：3 状態の覚醒フラグと `PostQueuedCompletionStatus` によるウェイクアップを実装し、`WinWake` を提供する。
- `src/ioring.rs`：`IoRing` の動的ロード、`IoRingBridge`、`IoRingSummary`、待機完了パケットの関連付け。
- `src/net.rs`：`UnboundSock`、`WinSock`、`WinBufPool`、`WinManagedBuf`、Winsock 拡張キャッシュ、アドレスエンコーディング。
- `src/tcp.rs`：`TcpDriver` の実装、`AcceptEx`/`ConnectEx`、ベクター送受信、管理付き受信、`TransmitFile`。
- `src/udp.rs`：`UdpDriver` の実装、バッチ送受信、USO/URO 制御メッセージ、パケット単位へのフォールバック。
- `src/uds.rs`：`UdsDriver` の実装、ローカルアドレスのエンコード、stale パスの回収。
- `src/fs.rs`：`WinFile`、`FsDriver`、`SendFileDriver`、`FsOffload`、Overlapped ファイルプリミティブ。
- `src/signal.rs`：コンソールイベントの購読と `WinSignal`。
- `examples/wake_cancel.rs`：スレッド間ウェイクアップ、補助ドレイン、一時保留された投入、アイドル回収のデモ。

## 使用方法とインターフェース

以下の完全な実行可能例は `examples/wake_cancel.rs` に対応する：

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

### 基本ドライバとスレッド間ウェイクアップ

- `WinPlatform` は `Platform` を実装し、`probe_topo` は `WinTopo` を返す。`new_driver` は現在のスレッドにバインドされた `Rc<WinDriver>` と、スレッド間で受け渡し可能な `WinWake` を作成する。`WinDriver::new` も同等に使用できる。
- `WinDriver` は `IoDriver` を実装する。`flush_submit` はまず補助ソースとシグナル投入をドレインし、`fs` が有効な場合はリングキューもフラッシュする。`submit_wait(None)` は完了、ウェイクアップ、シグナルのいずれかまで待機し、`Some(d)` は待機時間を制限する。ゼロ長の場合はノンブロッキング回収を 1 回だけ行う。`reclaim_idle` はアイドルスロットページ、孤立ペイロード、期限切れの弱フックを回収する。このほか、`has_dirty_reclaim`、`raw_poll_handle`、`local_wake` も提供する。
- `WinDriver` には `cfg`、`iocp_raw`、`register_reclaim`、`wake_event_cnt`、`live_slot_cnt`、`live_page_cnt`、`orphan_cnt`、`register_aux_drain`、`nop`、`nop_with_buf` が備わり、`net` を有効にすると `wsa_ext_query_cnt` も提供される。
- `AuxDrain::drain` は今回処理したエントリ数を返す。`submit_wait` はカーネルに入る前と戻った後に、登録済みソースをそれぞれ 1 回ドレインするため、コアスレッドが push したエントリはタイマーを待つ必要がなく、ほかのスレッドが push したエントリはウェイクアップとともに到着する。
- `WinWake` は `RemoteWake` を実装し、`wake` は任意のスレッドから呼び出せる。ハンドルのクローズ後、呼び出しは no-op となる。対象ループが実行中、または保留中の通知がすでにある場合は共有フラグを変更するだけで、対象がアイドルの場合にのみウェイクアップレコードを投入する。`post_cnt` は実際にカーネルへ入った投入回数を集計する。

### トポロジ検出とクロック

- `WinTopo` は `Topology` を実装し、プロセッサコア、NUMA ノード、プロセッサグループを読み取り、プロセスで利用可能なグループでフィルタして、ノード、物理コア、番号の順に `allowed_cpu_li` をソートする。`pin_current` はグループアフィニティで現在のスレッドをバインドし、`pin_verify` はグループ番号とマスクを読み戻して検証する。
- `WinClock` は `Clock` を実装し、`now_ns` と `mono_now_ns` はいずれもパフォーマンスカウンタを読み取る。周波数は初回クエリ時にだけ読み取ってキャッシュし、換算には 128 ビットの中間値を使ってオーバーフローを回避する。
- `platform` モジュールは Windows ビルドにのみ存在し、`IS_NATIVE` は常に真である。

### 汎用ソケットとバッファ

`net` フィーチャーが必要。

- `UnboundSock` は、まだいずれのループにも属していないディスクリプタをカプセル化し、`AsRawSocket` と `AsSocket` を実装する。`domain` と `sock_type` でプロトコルファミリと種別を確認でき、スレッド間で値として移動できる。
- `WinSock` はループに引き取られたソケットで、`raw_socket`、`raw_handle`、`domain`、`sock_type`、`skip_iocp_on_success`、`is_bound` を提供し、`AsRawSocket` を実装する。`tcp` を有効にすると `AsKtlsFd` も実装する。デストラクト時には、まずそのハンドルのすべてのインフライト操作をキャンセルしてからディスクリプタをクローズする。
- `WinBufPool` は `buf_cap`、`buf_len`、`live_block_cnt`、`total_arena_cnt`、`mapped_byte_cnt` を提供する。`WinManagedBuf` は `len`、`cap`、`is_empty`、`class`、`as_slice` を提供し、`Deref<[u8]>` と `AsRef<[u8]>` を実装する。
- `WinDriver` は `NetDriver` を実装し、`sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close` を提供する。すべてのソケットはオーバーラップ・非継承でオープンし、ノンブロッキングに設定される。引き取り時にはこのループのポートへバインドし、`SockCfg` に従ってアドレス再利用、`TCP_NODELAY`、送受信バッファ、`IPV6_V6ONLY` を適用する。

### TCP 転送

- `tcp` フィーチャーを有効にすると、`WinDriver` は `TcpDriver` を実装する：`tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec`、`tcp_shutdown`。
- `tcp_accept_unbound` は `AcceptEx` で受け入れ、新規ディスクリプタはポート外でオープンするため、先に別のコアへ移してから引き取ることができる。`tcp_connect` と `tcp_connect_with` は `ConnectEx` で接続を確立し、後者は最初のパケットをハンドシェイクとともに送出する。
- ベクター送受信は 16 個のインライン `WSABUF` を上限とし、超えるとヒープへ移動する。`tcp_send_zc` は `tcp_send` と同じで、オーバーラップ送信自体は呼び出し側バッファを再コピーしない。
- `tcp_recv_managed` は 0 バイトの `WSARecv` で受信可能になるのを待ち、`FIONREAD` を読み取った後、そのヒントに基づいて最小サイズのプールブロックを借りる。データが別の reader に取られた場合は、プールブロックを返却して再度待機する。
- `fs` と `tcp` を同時に有効にすると、`WinDriver::send_file_handle` と `SendFileDriver::send_file_raw` は `TransmitFile` でチャンク転送を行い、1 チャンクの上限は 0x7FFF_FFFE バイトとなる。ファイルが早く終わった場合は、送信済みバイト数を返す。

### UDP バッチ処理とセグメンテーション

`udp` フィーチャーが必要。

- `WinDriver` は `UdpDriver` を実装し、同期設定（`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`）、非同期の単一パケットおよびバッチ送受信（`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`）、ノンブロッキングの fast path（`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`）を含む。
- 1 バッチの上限は 64 データグラムで、セグメンテーション送信は最大 512 セグメントである。`gso_max_seg` は `UDP_SEND_MSG_SIZE` を読み取ってプロバイダが USO に対応しているかを判定し、対応時はペイロード予算全体を、非対応時は 1 を返す。セグメンテーション未対応または上限超過のエラーでは、自動的にパケット単位の送信へフォールバックする。
- `set_gro` は `UDP_RECV_MAX_COALESCED_SIZE` で受信結合を切り替える。未対応のプロバイダはこの設定を無視する。受信メッセージのコントロールバッファは長さとオフセットで 1 件ずつ検証され、切り詰めまたは破損があるとデコードを停止する。
- `set_tos_ecn` は IPv4 では `IP_TOS`、IPv6 では `IPV6_TCLASS` に書き込む。受信側は、`IP_RECVTOS` または `IPV6_RECVTCLASS` で付随するトラフィッククラスの下位 2 ビットを ECN コードポイントとして取得する。
- データグラムソケットは引き取り時に `SIO_UDP_CONNRESET = FALSE` とし、後続の受信で ICMP ポート到達不能が `WSAECONNRESET` として現れるのを防ぐ。同時に `IP_RECVTOS` を有効にし、IPv6 ではさらに `IPV6_RECVTCLASS` と `IP_RECVTOS` も有効にする。

### Unix ドメインソケット

`uds` フィーチャーが必要。

- `WinDriver` は `UdsDriver` を実装し、`uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send`、`uds_shutdown` を提供する。
- パスは UTF-8 としてエンコード可能なファイルシステムパスでなければならない。空パス、先頭バイトが NUL の抽象名、内部 NUL、終端 NUL を含めて `sun_path` に収まらない長さは、いずれも拒否される。
- Windows では `ConnectEx` の対象ソケットに先にローカルアドレスが必要なため、クライアントは最初に 3 バイトの空アドレスへバインドする。`AcceptEx` は受け入れごとに、両側の完全なアドレスストレージとドキュメントで要求される余裕を確保する。
- `uds_bind` は `WSAEADDRINUSE` に遭遇するとそのエントリを検査し、依然リパースポイントであり、かつ接続プローブが `WSAECONNREFUSED` を返すソケットファイルだけを削除して再試行する。アクティブなリスナ、通常ファイル、ディレクトリ、シンボリックリンクはそのまま維持される。

### ファイル操作とゼロコピー送信

`fs` フィーチャーが必要。

- `WinFile` は `AsRawHandle` と `Debug` を実装する。ハンドルは `Rc<OwnedHandle>` として保持され、各インフライト操作が独自のクローンを持つため、future をキャンセルして値を破棄した後も、最後の保持者がクローズする。
- `WinDriver` は `FsDriver` を実装する：`direct_supported`、`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、および `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- `file_read_at` と `file_write_at` は利用可能な場合に `IoRing` へ投入し、追加書き込みと未対応のファイルハンドルは Overlapped 経由となる。`file_sync` はリングによるフラッシュを優先し、失敗後は `FsOffload` に委譲する。`file_set_len` と `file_alloc` は `SetFileInformationByHandle` の `FileEndOfFileInfo` と `FileAllocationInfo` で実行され、後者は予約を拡大するのみで縮小しない。`file_advise` はデータを変更せず、そのまま成功を返す。
- `overlapped_read_at` と `overlapped_write_at` は I/O 完了ポート経路を強制し、フォールバック分岐をリング対応カーネル上に固定して検証しやすくする。`fs_offload_pending_cnt` と `fs_offload_orphan_cnt` は、未完了タスクと、キャンセル済みだが未回収のタスクを観測する。
- `FsOffload` は最初のブロッキングファイル呼び出し時に起動し、オープン、同期、長さ変更、事前割り当て、メタデータ操作、ディレクトリ操作をシングルスレッドで実行する。タスクはチャネル経由で届けられ、完了結果と 1 回のウェイクアップでループへ戻る。ループ終了時には、先にチャネルをクローズしてからスレッドの終了を待つ。
- `ioring_info` は `Option<IoRingSummary>` を返し、その `version`、`sq_size`、`cq_size`、`can_read`、`can_write`、`can_flush`、`can_cancel` が現在のリングを表す。`ioring_sentinel_cnt` と `ioring_cqe_cnt` はウェイクアップレコードと完了エントリを集計する。リングが利用できない場合、すべての操作は Overlapped へのフォールバックを維持する。

### コンソールシグナル

`signal` フィーチャーが必要。

- `WinSignal` はコンソールイベントの購読ハンドルで、`WinDriver` は `SignalDriver` を実装する。`signal_supported` は `SignalSet::SHUTDOWN` を返し、割り込み、終了、クローズ、ログオフ、シャットダウンをカバーする（`CTRL_CLOSE_EVENT` は `SignalKind::Close` にマッピングされ、`SignalKind::Hangup` は Unix のみが提供するため、ここでは未対応を返す）。`signal_open` は要求された集合を検証し、`signal_next` は次の投入を待機する。ハンドルは所属ループを弱参照するだけで、ループの破棄後の呼び出しはエラーを返す。別ループのドライバ経由でこのハンドルを使用することは拒否され、`signal_close` は購読を冪等に解放する。新しいハンドルを開く前に過去の投入を回収するため、イベントがそのハンドルへ再生されることはない。

### 非 Windows クロスビルド

非 Windows ターゲットでは、ドライバ、ネットワーク、ファイル、シグナルの各モジュールをコンパイルせず、`WinError` と `From<WinError> for io::Error` のみをエクスポートし、`platform` モジュールも存在しない。これにより、上位ワークスペースは Linux、macOS などの環境でクロスプラットフォームのコンパイルとチェックを実行できる。
