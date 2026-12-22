# hio_fsblock

hio のレディ状態バックエンドで共用するブロッキングファイルエンジン。Linux の `epoll` と macOS の `kqueue` で再利用可能：遅延起動の単一ワーカースレッドによるディスクプール、スレッド間でキャンセルセーフなファイルハンドル、および `FsDriver` と `FsExtDriver` の共通実装。

レディループは通常のファイルを直接駆動できないため、ブロックする可能性のあるすべての呼び出しをディスクプールのワーカースレッドに委譲する。エンジンを一箇所に集約したことで、2 つのバックエンドはイベントループとレディテーブルのみを残し、それぞれにファイルシステムコードを保持する必要がなくなった。

## 主な特徴

- ディスクプールの遅延起動：`FsPool` は最初のファイル操作時にのみ一意のワーカースレッドを作成し、ネットワークループのみの場合はディスクスレッドとリングメモリを消費しません。
- 排空フック：`FsPool` は `hio_trait::AuxDrain`（`hio_posix::aux` によって再エクスポート）を実装し、レディーループはスリープ前に完了アイテムを排空する。
- シングルキャッシュラインリングスロット：コアとワーカースレッドは 128 B 整列の単一プロデューサー/単一コンシューマーリング 2 本でタスクをやり取りし、`FsOp`、`SubJob`、`DoneJob` はすべて 1 つのキャッシュライン内に収まる。
- キャンセルセーフハンドル：`BlockFile` は `Rc<OwnedFd>` でディスクリプタを共有し、将来破棄されても進行中操作がディスクリプタを固定したまま保持され、最後の所有者が初めて実際にクローズする。
- バッファは所属コアに留まる：解体されたバッファは [hio_slab](https://docs.rs/hio_slab) のリカバレッジードにより、完了またはキャンセル時に再構築・解放される。放棄されたペイロードはスロットの隣に停泊し、常に作成したコア上でデストラクトされる。
- 統一ファイルコントラクト：`FsBlockHost` がバックエンドループとディスクプートを抽象化し、`op` モジュールでジェネリックにより open/read/write/sync/alloc/advise/stat、ディレクトリ操作、スキャタ/ガザ読み書き、バイト範囲ロック、シンボリックリンク操作を実装する。
- アペンド書き込みセマンティクス：アペンドハンドルのスキャタ/ガザ書き込みは `writev` を経由し、`O_APPEND` が XNU 上で `pwritev` によりドロップされず、オフセット引数も既存内容をオーバーライドしない。
- プラットフォーム差異の凝集：`sync`、`alloc`、`advise`、`O_DIRECT`/`F_NOCACHE` などの Linux と Darwin の差異は `hio_posix` の `cfg` 分岐に保持され、本パッケージはスケジューリングとハンドルライフサイクルのみを担当する。

## フィーチャゲート

| フィーチャ名 | 連動して有効化 | 追加される機能 |
| ---------- | -------- | -------------------------------------------------------------- |
| デフォルトの空トレイト | なし       | `FsPool`、`FsOp`、`FsFuture`、`FsOutcome`、`BlockFile`、`FsBlockHost`、`run_fd_blocking`、`detached_worker_cnt` |

非 Unix ターゲットではモジュールを一切コンパイルせず、crate は通常どおりビルド可能で、ワークスペース全体のスライスチェックが容易になる。

## ファイル構成

- `src/lib.rs`：モジュール構成とプラットフォームゲート。
- `src/pool.rs`：レイジー起動ディスクプール、SPSC リング 2 本、コミット、キャンセル、リサイクル、ワーカースレッド。
- `src/file.rs`：キャンセルをまたいでディスクリプタを共有する `BlockFile` ハンドル。
- `src/op/`：`FsBlockHost`、`file.rs` / `dir.rs` のジェネリックな `FsDriver`/`FsExtDriver` 操作、および `macros.rs` 内の `impl_fsblock_file!`、`fs_driver_impl!`、`fs_ext_driver_impl!`。

## 使用法とインターフェース

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// 最小ウェイクアップハンドル：ディスクプールの操作完了後、所属イベントループをウェイクアップするために使用する。
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // 構築時にワーカースレッドが即起動。以降のファイル操作はすべて 2 本の SPSC リングに統一してコミットする。
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### ディスクプール

`FsPool::start` で一意のワーカースレッドを起動します。`submit` と `submit_batch` は `FsFuture` を返し、この future を破棄するとキャンセルされます。`in_flight_cnt`、`live_slot_cnt`、`skipped_cancel_cnt`、`worker_qos` は実行状態を公開し、`reclaim_idle` はアイドルスロットを回収します。

### ファイルハンドル

`BlockFile::from_owned_fd` がディスクリプタをラップし、`cloned_fd` は各進行中操作が 1 つの `Rc<OwnedFd>` を保持する。`detach_fd` はクローズ前にディスクリプタを切り離す。`belongs_to` はハンドルが現在のドライバーに属するかを判定する。

### ドライバー操作

`FsBlockHost` はバックエンドループとディスクプールの抽象化を提供する。`hio_fsblock::op` の `file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_stat`、`fs_read_dir` 等のジェネリック関数はリクエストをプールに提出し、完全な `FsDriver`/`FsExtDriver` 実装を返す。`run_fd_blocking` は `Rc<OwnedFd>` を保持した状態でクロージャをワーカースレッドに渡す。`file_target` はハンドルの帰属を検証してからディスクリプタを取得する。

`()` または `bool` を返す操作は `run_blocking_unit_with` / `run_blocking_bool_with`（`run_fd_blocking_unit` / `run_fd_blocking_bool` はその記述子版）経由で実行されます。結果は完了した項目と共に返され、結果スロットが別途割り当てられることはありません。

ハッシュ化された読み書きでは、バッファがプーリングされたセグメントテーブルに直接分割されます。セグメントテーブルのレイアウトはカーネルの `iovec` と一致し、行内容量を超えるベクトルでも中間のスライステーブルは構築されません。
