# hio_fs

hio の非同期ファイルシステムレイヤー。

1回のオープン、1対の定点転送、一連の自由関数で、ストレージエンジンがディスクに対して持つ要求をすべてカバーする：オフセット指定読み書き、3段階の永続化、空間リザーブ、キャッシュヒント、ディレクトリ作成、リネームと列挙。

インターフェース全体にオペレーティングシステム向けの条件分岐を一切持たず、同一の呼び出しがインメモリシミュレーションでも kqueue、io_uring、IOCP バックエンドでも駆動できる。

オープンオプションは特定のドライバにバインドされ、`File` を直接返す。`File` は定点リース特性を実装しており、汎用ヘルパーは具体的なドライバタイプを名乗る必要がない。

`DirectBufWriter` は任意長の小さなスライスをセクタにまとめ、バッファリングなしでオープンしたファイルに書き出す。`FileBufReader` と `FileBufWriter` はバッファプールから毎回1ブロックのみ借り、ハンドルが使用を停止するとバッファを保持しない。

`send_file` はファイルとソケットが同じドライバに属する場合のみカーネル転送を発行し、`send_file_fallback` は sendfile を持たないバックエンド向けにプーリング経由の転送を提供する。

全パス引数はそれぞれ独立したライフタイムを持つ。短いライフタイムのローカルパスをどの操作にでも直接渡すことができ、ドライバの借用を延長する必要はない。

デフォルトで `std` が有効化され、`Path`/`OsString` の簡便なインターフェースと `std::io::Error` への相互変換が提供されます。無効化すると `no_std + alloc` でビルドされ、パスは `PathArg` 経由で渡されます。`ext` を有効にすると拡張メタデータ、範囲ロック、分散集約 I/O およびリンク操作が利用可能になり、`watch` を有効にすると `FileWatch` が利用可能になります。どちらも `std` を要求します。

## 性能評価

${ ./bench.md }

## 主な特徴

- ドライバがコンテキスト：`OpenOpt::new(driver)` がドライバを記憶し、`open` が直接 `File` を返す。`File` は `AsyncReadAtRent`、`AsyncWriteAtRent`、`AsDriverFile` を同時に実装し、オフセット指定読み取りはカーソルを進行させず、複数のリーダーが同じハンドルを共有できる。
- 3段階の同期：`sync_data` はデータのみフラッシュ、`sync_barrier` はメタデータも含めてディスクへ書き出す、`sync_all` はデバイスライトキャッシュの先まで実行する（macOS では `F_FULLFSYNC` 相当）。
- セクタ自動結合：`DirectBufWriter` は内部にセクタアライメント済みバッファを1つ保持し、セクタが満杯になると即座にディスクへ書き出す。`flush` 時に `FlushMode` に従い最後のブロックを補完する——ゼロパディング、または元のセクタを読み戻して末尾バイトを保持。ホットパスにはヒープアロケーションなし。
- プールのストリーミング読込/書込：`FileBufReader` と `FileBufWriter` は [BufPool](https://docs.rs/hio_buf) から必要に応じてブロックを借り、空になった時点で即座に返却する。アイドル状態のハンドルはメモリを占有しない。
- 相互依存のないゼロコピー：`send_file` は `SendFileDriver`、`AsDriverFile`、`AsDriverSock` のみを制約し、まずファイルとソケットが同一ドライバかを検証してからバックエンドに `sendfile`、`SPLICE`、`TransmitFile` を委譲する。本パッケージはネットワークプロトコルパッケージに一切依存しない。
- ハンドルの線形所有権：`close` はハンドルを消費し、ドライバーによる非同期クローズを待機する；デストラクタは `file_drop` 経由で呼び出しスレッド上でハンドルを同期解放し、割り当てゼロ、エグゼキュータにも依存しない。

## ファイル構成

- `src/error.rs`：`FsError` の `Io`、`InvalidSectorSize`、`DriverMismatch` 各バリアント、`Result` 型エイリアスおよび `std::io::Error` への変換。
- `src/opt.rs`：`OpenOpt` チェーンビルダー。読み書き、作成、排他作成、truncate、追加、直接書き込み、キャッシュバイパス、権限ビットをカバー。
- `src/file.rs`：`File` のオープン、定点転送、埋め込み読み取りと空け書き込み、同期、truncate、リザーブ、ヒント、メタデータ、クローズ。
- `src/op.rs`：ファイル全体の読み書きとディレクトリ管理の自由関数。ドライバとパスを受取る。
- `src/sched.rs`：`IoSched`、`IoPermit`、`IoPermitFut` および `DEFAULT_MAX_INFLIGHT_COST` を定義し、I/O カテゴリごとにインフライトのバイト数を制限します。
- `src/buf_io/`：`DirectBufWriter`、`FlushMode`、`FileBufReader` および `FileBufWriter`、共有の中断時リトライとステージングループ。
- `src/ext.rs`：`ext` フィーチャー下の拡張操作。タイムスタンプ、inode、範囲ロックおよびハードリンク、シンボリックリンクを含みます。
- `src/watch.rs`：`watch` フィーチャー下の `FileWatch`。ディレクトリ監視を単一のファイル名に絞り込みます。
- `src/send_file.rs`：`send_file` と `send_file_fallback`。
- `examples/fs_direct.rs`：バッファリングなしで奇数長のフラグメントを書き込み、プーリングリーダーで読み戻して検証する完全デモ。

## 使用とインターフェース

以下の完全な実行可能サンプルは `examples/fs_direct.rs` に該当する：

```rust
//! 扇区アラインライトワで偶数でない長さのフラグメントをバッファリングなしファイルに書き込み、プール付きリードワで読み戻す。
//!
//! シミュレートされたバックエンドはこのサンプル全体をメモリ内に保持するため、実際の記述子を触らずに任意の環境で動作する。各 future は
//! 下の小さなループで駆動され、エグゼキュータ crate は不要。

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// ライトワに渡すフラグメントのサイズ。すべて扇区アラインではない。
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// サンプルで書き込むディレクトリ。
const DIR: &str = "/demo";

/// ループの各ステップ間で `fut` をポーリングし、完了するまで駆動する。
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // バックエンドが対応を宣言するまで、シミュレートされたバックエンドはバッファリングなしのオープンを受け付けない。
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // 任意長のフラグメントがストリーミングで連結され、完全な扇区に整形される。
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // 最後の扇区のゼロパディングを論理長まで切り詰める。
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // プールのブロック一つで一度に読み戻し、ちょうどそのバイト列が得られる。
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## インターフェース

### オープン

`OpenOpt` の各メソッドはビルダーを消費してビルダーを返し、`open` がビルダーを借用してオープン完了する。`direct(true)` はバックエンドにネイティブでバッファリングなし転送を要求する。デバイスが満たせなければオープンは即失敗し、ページキャッシュへ静かにフォールバックしないため、呼び出し側のフォールバック分岐は常に到達可能である。

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` は基盤の `hio_trait::OpenOpt` を取得し、`driver` はバインドされたドライバーを取得する。

### 定点転送とストレージガバナンス

`File::read_at` と `write_at` はそれぞれ 1 回の転送を発行し、実際のバイト数とバッファを返します。`read_exact_at` と `write_all_at` は内部でループし、各イテレーションで未処理のセグメントのみを同一バッファのビューとして渡し、全過程でバイトをコピーしません。`readv_at` と `writev_at` はドライバが `FsExtDriver` を実装することを要求し、分散集約バッファを受け取って `&self` で呼び出します。`read_to_end(off, prealloc_max)` は指定オフセットからファイル末尾まで読み取ります。

`sync_data`、`sync_barrier`、`sync_all` は 3 段階の永続化に対応する；`set_len` は切り詰めまたは拡張、`allocate` はファイルを延伸せずに空間を確保、`advise` はアクセスパターンを通知、`stat` はメタデータを読み取り、`close` はハンドルを消費し解放を待機する；デストラクタは `file_drop` 経由で同期返却し、どちらの経路でもディスクリプタをリークしない。

`File::open` は読み出し専用でオープン、`File::create` は書き込みと truncate、`File::from_raw` はバックエンドが既にオープン済みのハンドルを引き継ぐ。

### I/O スケジューリング

`IoSched` は `IoClass` と `IoOpKind` ごとにインフライトのバイト数を制限し、予算を超えるリクエストはまず保留され、完了した I/O が割り当てを返還してから解放されます。

- `new(max_inflight_cost)` と `with_default` でスケジューラーを作成します。`DEFAULT_MAX_INFLIGHT_COST` は 4 MiB です。
- `acquire` は `IoPermitFut` を返します。`IoPermit` が得られた時点で操作を開始できます。
- `read_at`、`write_at`、`readv_at`、`writev_at` は、許可範囲内で対応するオフセット転送を実行します。4つはいずれも `&File<D>` のみを受理し、同一ハンドル上で異なるオフセットの読み書きを並行して実行できます。`readv_at` と `writev_at` はさらに `FsExtDriver` を必要とします。
- `set_share`、`share`、`set_class_cfg` で各 I/O カテゴリのシェアとコストパラメータを調整します。

### 拡張操作

`ext` を有効化すると、`hio_fs::ext` が `birthtime_ns`、`ino`、`try_lock_range`、`unlock_range`、`read_link`、`symlink`、`hard_link`、`set_time` および `unsafe fn from_raw` を提供します。範囲ロックとリンク操作は `FsExtDriver` を要求します。

`watch` を有効化すると、`FileWatch::open` がドライバ、パス、`WatchFilter` を受け取り、`next` がディレクトリエventsを呼び出し側が提供した `Vec<DirEvent>` に書き込み、`close` が監視を解放します。

### セクタ書き込み

`DirectBufWriter::new` は 4KB セクタを使用し、`with_sector` は 4KB 以上かつ 2 の幂（べきつ）の値を受け取り、不正値は `FsError::InvalidSectorSize` を返す。

`write` は任意長スライスを受理し、セクタが満杯になると即ディスクへ書き出す。`flush` で最後のブロックを補完し、その後でも書き込みを継続可能。`close` で補完、必要に応じて書き込み長まで truncate してクローズ。書き込み失敗時はそのセクタが内部に一時保持され、次の `write` または `flush` でまずリトライされる。呼び出し側は再提出の必要はない。

`flush_mode` で補完方式を選択：`FlushMode::ZeroPad` はゼロパディングのみ、`FlushMode::ReadModifyWrite` は元のセクタを読み戻し、論理末尾以降の既存バイトを保持する。`sync_on_flush` で各書き出しまでデバイスライトキャッシュを通過させる。`exact_len` でファイル長を論理書き込み長に一致させ、ゼロパディング時のみ有効——読み-書き戻しはセクタ末尾保持が本来の目的である。

### プーリングストリームI/O

`FileBufReader::new` は 64KB ブロックを使用し、`with_class` で `SizeClass` を指定する。`fill_buf` で現在のウィンドウを借り、`consume` でプレフィックスを返却、`read` と `read_exact` は呼び出し側のスライ스에直接コピーする。ウィンドウが空になれば即バッファ返却。`release_idle` で未読完了のウィンドウもバッファプールに返し、ファイルオフセットを未読バイトの位置に巻き戻す。次回の読み取りでそれらを取得し直す。

`FileBufWriter::new` と `with_class` は同様の使い方。`write_all` でバイトをプールのブロックに一時保持し、満杯でコミット。`flush` で残りバイトをコミットしバッファを返却。部分読み取りは停止オフセットから継続読み取り、`Interrupted` は内部でリトライし、バッファブロックを再借用しない。

バッファリングなしのファイルには `DirectBufWriter` との組み合わせを推奨：プーリングライタは `flush` 時にセクタ1つ未満の長しかコミットできない場合がある。

### ゼロコピーファイル転送

`send_file` は `AsDriverFile` と `AsDriverSock` を受け取り、両者が同一ドライバに属することを確認後にカーネル転送をループ発行し、要求長が送られ尽くすかファイル末尾に達するまで繰り返し、実際の転送バイト数を返す。

`send_file_fallback` は `AsyncWriteRent` のみを持つ転送向け：64KB 単位でバッファプールからブロックを借り、読み出したら即書き出し、ブロックは各コミット後に返却する。各読み取り時の書込可能範囲は要求区間に絞り込まれ、ドライバは区間外に読み込まない。

### 自由関数

`read` でファイル全体を読み込み、`write` でファイル全体を書き換え、`metadata` でパスのメタデータを読み取る。`create_dir`、`create_dir_all`、`remove_file`、`remove_dir`、`rename`、`sync_dir`、`read_dir` が同名のディレクトリ操作に対応し、`list_file_li` はディレクトリ配下の通常ファイル名のみを返す。

## 性能評価明細

${ ./bench/detail.md }
