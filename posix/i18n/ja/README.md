# hio_posix

hio ランタイムの POSIX 共通基盤。Linux と macOS バックエンドが共有する汎用 Unix 機能（システムコールの再試行、ソケットアドレスとオプション、Unix 域ソケット、ファイルシステム呼び出しとシグナルマッピング）を集約する。Linux 固有のトポロジー検出、シグナルエンジン、一括ディレクトリ走査、プロセス派生とファイルウォッチングは [hio_linux_sys](https://docs.rs/hio_linux_sys) が提供し、共有メモリマッピングとサブプロセス環境エンコードの可搬部分はここに留める。ブロッキングファイルプールと汎用ファイル契約は [hio_fsblock](https://docs.rs/hio_fsblock) が提供する。

2 つのシステムバックエンドのレディネスループは異なるが、基盤のシステムコールはほぼ一致している。これらのコードを 1 か所に集約し、バックエンドは各自の完了処理のみを保持し、カーネル適応の差異は `cfg` 分岐で集中的に表現する。

## コア特徴

- ソケットアドレスの 1 回エンコード：`SockAddrBuf` は Linux の固定長アドレスと Darwin の `sin_len` プレフィックスの両方をサポートし、bind、connect、accept および名称照会を共有する。
- 重複する Unix ドメインソケットの複製を排除：`SockAddrUn`、`bind_fd`、`reclaim_stale` がファイルパス、Linux の抽象名前空間、および残留ソケットの探知を統一的に処理。
- シグナルマッピングの統一：POSIX シグナル番号と `SignalKind` の変換は 1 箇所のみで維持する。Linux の `sigaction` ハンドラ、ウェイク記述子スロット、プロセスレベルレジストリは hio_linux_sys が担当し、macOS `kqueue` は独自のインストールと伝達機構を保持する。
- 可搬共有メモリ：`PosixShm` が `MAP_SHARED` マッピング、バックオブジェクト長検証、記述子の収編と解放を統一し、作成方法は各バックエンドが引き続き提供する。
- サブプロセス基盤：`encode_env_pair` / `build_envp` が fork または `posix_spawn` の前に環境エンコードを完了し、`proc_kill` が標準シグナルの送信を統一する。
- ウェークフックの登録：`AuxList` は [hio_slab](https://docs.rs/hio_slab) の `WeakHookList` でウェークフックを保持し、各ラウンドで生存フックを `Rc` に昇格して呼び出し元に渡す。コールバックは借用終了後に実行され、再入可能なループをサポート。破棄済みフックは同じ排空処理で同時に除去される。

## 機能ゲート

- デフォルトの空フィーチャー：`retry_eintr`、`retry_eintr_size`、`AuxDrain`、`AuxList`、`check_raw_fd`、`set_cloexec`、`MAX_IOV_CNT`
- `net`：`SockAddrBuf`、`sock_name`、整数ソケットオプション、`configure_fd`、`apply_sock_cfg`、`iov_dst`。`net_ext` による keepalive、linger、ブロードキャスト、TTL、マルチキャスト、`sock_fionread`、バッチ上限、および補助データヘルパー
- `tcp`（`net` も併せて有効化）：`connect_in_progress` / `take_sock_error`（`uds` と共用）
- `udp`（`net` も併せて有効化）：`enable_dgram_ecn`、`is_dont_frag`、`set_sock_tos` / `set_sock_ttl`。Linux ではさらに `UdpAux`、`set_gro`、および `GSO_OFF` / `GSO_STUCK` 状態を備える
- `uds`（`net` も併せて有効化）：`SockAddrUn`、`open_unix`、`bind_fd`、`reclaim_stale`、`connect_in_progress` / `take_sock_error`、`uds_pass` の `CmsgPassBuf`（`MAX_PASS_FD` の上限は `hio_trait` 契約で定義）、および `SCM_RIGHTS` 制御メッセージのエンコード/デコードと検証ヘルパー。`extract_pass_fd_into` は呼び出し元の記述子リストに直接追加され、一時 `Vec` は不要。
- `fs`：POSIX のオープン/同期/プリアロケーション/advise/範囲ロック/リンクヘルパー
- `signal`：`POSIX_SUPPORTED`、`kind_to_sig`、`sig_to_kind`
- `shm`：`PosixShm`、`check_shm_len`、`map_shared_fd`、`shm_from_raw_fd`
- `proc`：`encode_env_pair`、`build_envp`、`proc_kill`
- `tty`：`PosixRawGuard`、`tty_info`、`tty_set_raw`

非 Unix ターゲットではどのモジュールもコンパイルせず、crate は正常にビルド可能であり、ワークスペース全体のスライスチェックに便利である。

## ファイル構成

- `src/lib.rs`：モジュール構成と機能ゲート。
- `src/err.rs`：エラー捕捉、シグナル割り込み時の再試行、無効引数の構築。
- `src/aux.rs`：補助完了フックレジストリ `AuxList`（基盤は `hio_slab::WeakHookList`）とウェイクリストの回収。
- `src/guard.rs`：生記述子ユーティリティ `check_raw_fd` と `set_cloexec`。
- `src/net.rs`：ソケットアドレス、名称照会、整数オプション、設定適用、および送受信サイズの階層化。
- `src/net_ext.rs`：keepalive、linger、ブロードキャスト、TTL、マルチキャスト、`sock_fionread`、バッチ上限、および補助データデコード。
- `src/udp.rs`：Linux データグラムの GSO/GRO 探知状態 `UdpAux` と `set_gro`。
- `src/uds.rs`：Unix 域ソケットアドレス、オープン、バインド、残存ファイルの回収。
- `src/uds_pass.rs`：`SCM_RIGHTS` による記述子転送、`CmsgPassBuf` 制御バッファ、検証および制御メッセージのエンコード/デコードヘルパー。
- `src/fs.rs`：POSIX ファイルとディレクトリのシステムコールユーティリティ。
- `src/signal.rs`：POSIX シグナル番号とシグナル種のマッピング。各バックエンドと hio_linux_sys で共有。
- `src/shm.rs`：`MAP_SHARED` マッピングと共有メモリ記述子の収編。
- `src/proc.rs`：サブプロセスの環境エンコードとシグナル送信。
- `src/tty.rs`：端末情報照会と raw モードのガード。

## 使用とインターフェース

以下の例では `net` 機能を有効にする必要がある：

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4 と IPv6 アドレスを 1 回でエンコード。bind、connect、accept が同一バッファを共有。
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // システムコールがシグナルで割り込まれた場合は再試行し、その他のエラーはそのまま返す。
  assert_eq!(retry_eintr(|| 0)?, 0);

  // クローズ済み記述子を拒否し、-1 をカーネルに渡さない。
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### ソケットアドレス

`SockAddrBuf` は Linux の固定長アドレスと Darwin の `sin_len` プレフィックスを同時に収容し、`from_addr`、`as_ptr`、`addr_len`、`to_addr` が bind、connect、accept、名称照会をカバーする。アドレス格納は必要に応じて初期化：`from_addr` はアクティブなバリアントのみを書き込み、`to_addr` は長さに基づき既に書き込まれたプレフィックスのみを読む。送信パスではもはやストレージ末尾をクリアしない。

### ソケットチューニング

`net` モジュールはアドレスエンコードと整数オプションの基礎関数を提供。`net_ext` はその上で keepalive、linger、ブロードキャスト、TTL、IPv4 マルチキャスト、`sock_fionread`、`sock_peer` を実装する。`apply_sock_cfg` は `SockCfg` を記述子に適用し、`connect_in_progress` と `take_sock_error` が非同期接続を処理。`udp` を有効化すると `set_sock_tos` / `set_sock_ttl` が追加され、アドレスファミリーに応じて IPv4 または IPv6 フィールドに書き込む。

### データグラムオフロード

`UdpAux` は各 Linux データグラムソケットの `UDP_SEGMENT` 探知状態をキャッシュする：`GSO_OFF` はカーネルが拒否したか無効化されたことを示し、`GSO_STUCK` はニュートラルリセットに失敗し、以降カーネルが探知セグメント長で分割することを示す。どちらの状態も無効とみなされ、`gso_max_seg` はそれぞれ 1 と `GSO_PROBE_SEG` を返す。`set_gro` は受信側マージを切り替え、カーネルがこのオプションを実装していない場合は元の動作を維持する。

### システムコールの再試行

`retry_eintr` は `EINTR` が返ったときクロージャを再実行し、`retry_eintr_size` は `isize` を返すシステムコールに対応する。その他のエラーは即座に `IoError` で返され、`interrupted` と `would_block` は再試行とレディの区別に使われる。

### 記述子ユーティリティ

`check_raw_fd` はカーネルに渡す前にクローズ済み記述子を拒否し、`set_cloexec` は記述子にクローズ時解放フラグを付与する。

### 記述子転送

`uds_pass` モジュールは `SCM_RIGHTS` による記述子転送をカプセル化する：`CmsgPassBuf` はワードアライメントされた制御バッファを提供し、1 メッセージで最大 `MAX_PASS_FD`（契約で定義）個の記述子を転送できる。`validate_send_pass` と `validate_recv_pass` はシステムコールに入る前にペイロード長、ハンドルリスト、受信容量を検証。`fill_pass_cmsg` は `SCM_RIGHTS` メッセージを `CmsgPassBuf` に書き込み、二度目の境界チェックは行わない。`extract_pass_fd_li` は記述子を抽出し、Linux 以外のプラットフォームでは `FD_CLOEXEC` を設定。`MSG_CTRUNC` による切り詰めや非同期キャンセル（`close_pass_fd_li`）が発生した場合、O(1) の空間・ヒープ割り当てなしでインストール済みの記述子をクローズする。

### 弱フックレジストリ

`AuxList` は `Weak<dyn AuxDrain>` を用いて空にするフックを登録し、`register` で追加、`take_live` で生存中のフックを昇格、`give_back` で返却、`reclaim_idle` で容量に応じて死んだ項目を削除、`has_idle_capacity` でイベントループが空にする必要があるかを判断、`wake_li` で借用終了後にコールバックを実行します。
