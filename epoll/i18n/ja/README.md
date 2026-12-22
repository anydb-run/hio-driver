# hio_epoll

hio ランタイムの Linux 向けのレディ駆動型バックエンド。単一の `epoll` ファイルディスクリプタでシングルコアのイベントループを実行し、スレッド間ウェイクアップ、トポロジーとクロック、ソケットのレディ管理、TCP、UDP、Unix ドメインソケット、ファイル操作、シグナル監視、および `sendfile` 送信をサポートする。

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) はこの crate を直接使用することも、自動モードでカーネルが `io_uring` をサポートしていない場合（5.1 未満など）やコンテナの権限が制限されている場合にこの crate にフォールバックすることも可能です。両者は同一の公開型と [hio_trait](https://docs.rs/hio_trait) のドライバ契約を共有するため、上位プロトコルは実際のバックエンドを意識する必要がありません。

`epoll` は通常のファイルを駆動できないため、ディスク関連の呼び出しは必要に応じて起動される共有ディスクプールのスレッドに委譲し、完了イベントはウェイクアップに伴いイベントループに戻る。

## コア機能

- 単一ディスクリプタのイベントループ：`epoll_create1` でループを作成し、`epoll_pwait2` でナノ秒タイムアウトによりレディを収穫（旧カーネルではミリ秒に切り上げた `epoll_wait` にフォールバック）、1 ラウンド最大 128 イベント、アイドル回収後に 32 スロットを保持。
- エッジトリガー：ソケットがアタッチされた際に一度だけ `EPOLLIN | EPOLLET | EPOLLRDHUP` の読み取り関心を登録し、読み取り側のエッジでは実際の状態遷移のみが通知されます。`EPOLLET` はイベントビットではなく登録項目ごとに有効になるため、書き込み関心 `EPOLLOUT` もエッジトリガーとなります。書き込み側が初めて停止した際に同じ登録に統合されて永続化され、その後は `EAGAIN` に遭遇するたびにカーネルが新たな書き込み可能エッジを通知します。定常状態で書き込みが停止しても `EPOLL_CTL_MOD` は発生しません。各ソケットはカーネルに登録済みの関心モードを記録し、初回設定時のみ登録を変更します。変更が失敗した場合はキャッシュの準備完了ビットをクリアし、エラーを次の待機に引き継ぎ、決して準備完了とみなしません。
- 読み取り側のレディキャッシュによるゲート制御：1 回の読み取りがバッファ容量より短かった場合、ソケットが排空済みであることを示すため、直ちに `RD_READY` / `RD_ASSUMED` をクリアし、次の受信は `epoll_pwait2` で停止する。ウィンドウ全体を読み取り尽くした場合はキャッシュビットを保持し、端縁トリガーのカーネルは同一の読み取り可能状態について再報告しないため、キャッシュビットにより次の受信がカーネルに直接進み、永続的に滞留しない。ゼロバイトの結果（対側の半閉止）でもキャッシュビットを保持し、後続の読み取りは引き続き 0 を直接返す。モジュールのドキュメントにはこの「`EAGAIN` まで排空するか、フルウィンドウを保持する」という不変条件が明記されている。
- 準備完了キャッシュと世代検証：ハンドルラッパーはエンジン共有の [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` を保持し、直接 `Rc<SockReady>` を持っています。ホットパスではキャッシュビットを読み取り、ドライバを借用したりテーブルを照会したりしません。`SockReadyTable` は各スロットで `ReadyKey` の世代を検証するため、遅延したカーネルイベントが既に解放または再利用されたスロットにヒットすることはありません。
- 半閉止と期限切れエラーの隔離：`EPOLLRDHUP` は `RD_EOF` として記録され、対側が書き込み側を閉じたことを示すのみで、書き込みウェイトをウェイクアップしない。`WouldBlock` に遭遇した場合はキャッシュビットと期限切れの `RD_ERR` をクリアし、依然として存在するエラーは次の `EPOLLERR` で報告される。
- シグナル非発生：`send` パスは一貫して `MSG_NOSIGNAL` を付帯し、対側のリセットはエラーとして返され、`SIGPIPE` は発生しない。
- ソケットのバジープール：`DriverCfg.net_busy_poll_us` がゼロでない場合、アドプテーションされたソケット（`sock_from_std_tcp` / `sock_from_std_udp` を含む）に `SO_BUSY_POLL` を一度に設定し、呼び出しスレッドが現在所在するコアに対して `SO_INCOMING_CPU` を設定し、ネットワークスタックが当該ソケットの受信ソフト割り込みを同一コアに保持させる。カーネルがサポートしないかいずれかのオプションが拒否された場合は既定の割り込みパスを維持し、アドプテーションは依然として成功する。
- スレッド間ウェイクアップ：`EpollWake` は `eventfd` と共有 `AwakeFlag` で構成される。目標ループが実行中の場合はフラグを立てるのみで、目標がスリープ直前にのみカウンタに書き込む。ループ閉止後のウェイクアップは空操作となる。
- クリーンラウンドのゼロ借用：シグナルのアーム状態は `EpollDriver` にキャッシュされ、監視がない場合、ラウンド全体でシグナル状態の借用をスキップする。4 つのスレッドローカル遅延解放キューは先に空判定を行い、空ラウンドでは弱参照のダウングレードもキューの借用もしない。
- 世代スロットテーブルの再利用：ディレクトリ / プロセス / 生ディスクリプタの監視とマウント監視のスロットは [hio_slab](https://docs.rs/hio_slab) の `GenSlab` が管理し、インデックスと世代で O(1) で特定する。遅延したカーネルイベントは解放済みまたは再利用されたスロットにヒットしない。
- 共有リスンの永続登録：ドライバ独自のディレクトリ監視は一つの `inotify` 記述子を共有し、初回使用時に一度だけ登録します。その後は一次性の関心を再設定するのみで、待機終了後にカーネル登録を追加・削除することはありません。外部の `LinuxDirWatch` は待機するたびに独立したスロットで自身の記述子を登録し、クローズ時に記述子と共に解放されます。並列処理ごとにそれぞれの waker を持ちます。遅延解放キューは記述子の所有権を伴うため、遅延した解除が再利用された同一番号の新しい登録を誤って削除することはありません。
- 共有基盤の再利用：[hio_posix](https://docs.rs/hio_posix) がファイルスレッドプールとソケットヘルパーを提供し、[hio_linux_sys](https://docs.rs/hio_linux_sys) がトポロジー、クロック、シグナルエンジン、一括ディレクトリスキャン、プロセス派生、共有メモリ、ファイル監視、生ディスクリプタポーリングを提供する。両 Linux バックエンドは同一の実装を共有する。
- カーネル内ゼロコピー：`fs` と `tcp` を同時に有効にすると `SendFileHost` が実装され、`libc::sendfile` を介してファイルの範囲をストリームソケットに送信します。1 回の上限はこのフックの `TRANSFER_MAX`（1 MiB）で決まります。各ブロックの呼び出し前にはまずキャッシュの書き込み可能ビットを確認し、準備ができていない場合のみ停止します。送信バッファが満杯になった後は、次の書き込み準備完了サイクルで転送を続行します。
- 同期デストラクタ：`EpollSock` の `Drop` は呼び出しスレッドで安全に興味の登録を解除し、スロットを返還し、ディスクリプタを閉じ、滞留タスクをウェイクアップする。`EpollFile` は `Rc<OwnedFd>` でディスクリプタを共有し、インフライト操作中はそれぞれクローンを持ち、最後の保有者が閉じる。上位は既定の `sock_drop` / `file_drop` でハンドルを直接破棄し、解放はタスクをディスパッチしない。
- 直交特性スライス：`net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` はそれぞれゲート制御されており、必要に応じて対応するプリミティブを引入する；非 Linux ターゲットでもコンパイル可能。

## 特性ゲート

- デフォルトの空機能：`EpollPlatform`、`EpollDriver`、`EpollWake`
- `net`（`hio_posix/net`、`hio_reactor/net`、`hio_buf` の有効化を伴う）：`UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、ソケットの準備完了状態と `NetDriver` / `NetStdDriver`
- `tcp`（`net`、`hio_posix/tcp`、`hio_reactor/tcp` の有効化を伴う）：`TcpDriver` の実装、ベクトル送受信、適応サイズクラスに基づくブロック割当の管理型受信パケット
- `udp`（`net`、`hio_posix/udp`、`hio_reactor/udp` の有効化を伴う）：`UdpDriver` の実装、一括送受信、ECN 送受信と分割送信
- `uds`（`net`、`hio_posix/uds`、`hio_reactor/uds` の有効化を伴う）：`UdsDriver` の実装、パスおよび抽象名前空間ソケット
- `fs`（`hio_posix/fs`、`hio_linux_sys/fs`、`hio_fsblock` の有効化を伴う）：`EpollFile`、`FsDriver`、`FsExtDriver`、[hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) エンジンを共有
- `ktls`（`hio_linux_sys/ktls` の有効化を伴う）：`tcp` を同時に有効にすると `EpollSock` が `AsKtlsFd` を実装し、`ktls_supported` が検出結果を報告、`install_ktls` は `install_ktls_stream` を介して送受信キーをインストールします。
- `signal`（`hio_posix/signal`、`hio_linux_sys/signal` の有効化を伴う）：`SignalDriver`、シグナルハンドルは hio_linux_sys の `LinuxSignal`
- `shm`（`hio_linux_sys/shm` の有効化を伴う）：`ShmDriver` と `EpollShm`
- `proc`（`hio_linux_sys/proc` の有効化を伴う）：`ProcSpawnDriver`、`proc_spawn` と `proc_kill`
- `tty`（`hio_posix/tty` の有効化を伴う）：`TtyDriver` と `EpollRawGuard`
- `watch`（`hio_linux_sys/watch` の有効化を伴う）：`WatchDriver`、ディレクトリ監視、プロセス終了待機、生記述子待機とマウントテーブル監視 `EpollMountWatch`

`fs` と `tcp` を同時に有効にすると、`EpollDriver` は追加で `SendFileHost` と `SendFileDriver` を実装します。

## ファイル構成

- `src/lib.rs`：モジュール組織、特性ゲートと crate ルートの公開エクスポート。
- `src/epoll/`：`EpollPlatform`、`EpollDriver`、`epoll` イベントループ、共有レディ状態 `ReactorInner`、補助ドレインと `hio_slab::DeferQueue` 遅延キュー（書き込み関心の変更、ソケット/リスナー解放）。
- `src/wake.rs`：`eventfd` と `AwakeFlag` から成る `EpollWake`。
- `src/net.rs`：`UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、`ReactorHost` 実装、`NetDriver` / `NetStdDriver` による共有エンジンへのフォワード、および読み取り側レディキャッシュゲート制御（`note_stream_read`）。
- `src/tcp.rs`：`TcpDriver` フォワードと `StreamVecHost` の `MSG_NOSIGNAL` 付きスキャター送信。
- `src/udp.rs`：`UdpDriver` フォワードと `UdpBatchHost` のパケットごとのフォールバック。
- `src/uds.rs`：`UdsDriver` フォワード；パスと抽象名前空間は共有エンジンがエンコード。
- `src/fs.rs`：不透明 `EpollFile` ハンドル、`FsBlockHost` バインドと `FsDriver` フォワード；汎用操作は `hio_fsblock::op` が提供する。
- `src/fs_ext.rs`：`FsExtDriver`、分散集約読み書き、範囲ロック、シンボリックリンクとタイムスタンプ。
- `src/fs_bulk.rs`：hio_linux_sys の一括ディレクトリスキャンとボリューム情報照会をディスクプールで実行する。
- `src/signal.rs`：`SignalDriver`、hio_linux_sys のプロセスレベルシグナルレジストリを接続。
- `src/watch.rs`：`WatchDriver` と `GenSlab` ベースのトークンスロットテーブル；ディレクトリ、プロセス終了と生ディスクリプタの待機。
- `src/mount.rs`：マウントテーブルは `EpollMountWatch` と `GenSlab` ベースのマウントスロットテーブルを監視します；同一監視上の複数ウェイティングはそれぞれ `hio_slab::wait::WaitSet` を1つずつ登録しており、キャンセル時は自身のみを削除し、イベント到達時は存続中の全ウェイティングをウェイクします。
- `src/proc.rs`：`ProcSpawnDriver`、hio_linux_sys のプロセス派生実装をバインド。
- `src/shm.rs`：`ShmDriver` と `EpollShm`。
- `src/splice.rs`：`SendFileHost` の実装。1 回の上限は 1 MiB で、`libc::sendfile` を 1 回呼び出します。`SendFileDriver` は共有の骨格 `send_file_range` に転送し、再試行とバックオフは hio_reactor で処理します。
- `src/net_ext.rs`：`NetExtDriver` のソケットチューニングとネイティブハンドルエクスポート。
- `src/uds_pass.rs`：複数ディスクリプタのパススルー、`MAX_PASS_FD` と送受信ヘルパーは共有エンジンから。
- `src/tty.rs`：ターミナルの生モードとサイズ読み書き。
- `tests/unit/`：`net.rs`、`mount.rs`、`watch.rs` と `epoll.rs` がレディゲート制御、スロットテーブル、遅延キューをカバー；統合テストは `tests/` ルートディレクトリに配置。
- トポロジーとクロックは hio_linux_sys が提供し、本 crate は再エクスポートしない。

## 使用とインターフェース

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // 他のスレッドでは EpollWake をクローンして wake を呼び出せる。
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### 基本ドライバーとスレッド間ウェイクアップ

- `EpollPlatform` は `Platform` を実装：`probe_topo` は hio_linux_sys の `LinuxTopo` を返し、`new_driver` は現在のスレッドにバインドされた `Rc<EpollDriver>` とスレッド間でクローン可能な `EpollWake` を作成する。`EpollDriver::new` はプライベートであり、構築は常にこの入口経由。
- `EpollDriver` は `IoDriver` を実装：`flush_submit`（レディモデルには送信キューがないため、本ラウンドでロックされたシグナル送信数を返す）、`submit_wait`、`reclaim_idle`、`has_dirty_reclaim`、`raw_poll_handle`（`epoll` ディスクリプタを返す）、`local_wake`。
- `EpollDriver::cfg()` は有効な `DriverCfg` を返します；構築前にパラメータを検証し、`SqPoll`、`IoPoll`、`napi` を割り込み待機に正規化し、ソケットのビジーポーリング予算と `setup_tier` をそのまま保持します；`register_aux_drain` は弱参照の補助ドレインフックを登録します；`fs` を有効にすると、`fs_pool_started` と `fs_pool` がそれぞれ本ループのディスクプールを報告・起動します。
- `EpollWake` は `RemoteWake` を実装し、`wake` は任意のスレッドから呼び出せる。ハンドルは `new_driver` が生成し、クローンは同一の `eventfd` を共有する。ループ閉止後の呼び出しは空操作となる。
- `hio_posix::aux::AuxDrain::drain` は本ラウンドで処理したエントリ数を返す。`submit_wait` はスリープ前に 1 回、返却後に 1 回、登録済みソースを排空し、コアスレッドがプッシュしたエントリはタイマーを待たない。

### トポロジーとクロック

- hio_linux_sys の `LinuxTopo` は `Topology` を実装し、使用可能な論理 CPU を読み取り、`pin_current`、`pin_verify` によるコアピンニングを提供する。
- hio_linux_sys の `LinuxClock` は `Clock` を実装し、`now_ns` はモノトニッククロックを読み取り、`mono_now_ns` は同一クロックのナノ秒タイムスタンプを返す。
- `platform::IS_NATIVE` は現在のビルドが Linux プラットフォーム向けかどうかを示す。

### ソケットとバッファ

`net` 特性の有効化が必要。

- `UnboundSock` は特定のループに属さないディスクリプタをラップし、`AsRawFd` と `AsFd` を実装する。`domain`、`sock_type` でプロトコルファミリーとタイプを照査でき、値として目標コアへ移行可能。
- `EpollSock` はループにアドプテーションされたソケットであり、`raw_fd`、`domain`、`sock_type` と `AsRawFd` を提供する。この型はスレッド間移動不可。閉止後 `raw_fd` は `-1` を返す。
- `EpollBufPool` と `EpollManagedBuf` は [hio_buf](https://docs.rs/hio_buf) における `ManagedBufPool` と `ManagedBuf` の型別名であり、他のバックエンドと同一実装を共有する。
- `EpollDriver` は `NetDriver` を実装：`sock_open`、`sock_adopt`、`buf_pool_new`、`sock_close` と既定の `sock_drop`。加えて `NetStdDriver` を実装し、`sock_from_std_tcp` と `sock_from_std_udp` を提供する。
- 新規ディスクリプタは全て非ブロッキングと `FD_CLOEXEC` に設定し、`SockCfg` に基づきアドレス再利用、送受信バッファ、`IPV6_V6ONLY` などのオプションを適用する。

### TCP とファイル送信

`tcp` 特性の有効化が必要。

- `EpollDriver` は `TcpDriver` を実装：`tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec`、`tcp_shutdown`。
- `tcp_connect_with` は通常の接続確立後に最初のパケットを送信する。非同期接続は書き込み可能レディをシグナルとし、`SO_ERROR` で成功と拒否を区別する。
- `tcp_recv_managed` はカーネルが投入した読み取りレディのみを受け入れ、ソケットごとに 3 ビットの適応サイズクラス（K1/K2/K4/K16/K64、初期 K4）でプールブロックを租用する：ブロック容量を読み取り尽くすと 1 段階上げ、連続した短い読み取り後は 1 段階下げ、`EAGAIN` では段階を保持する。ホットパスでは `FIONREAD` を呼び出さず、`MSG_PEEK` による陳腐端縁の再確認も不要。`FIONREAD` は `NetExtDriver::sock_fionread` の公開能力照会インターフェースのみとして残す。
- ベクター受信は `readv`、ベクター送信は `MSG_NOSIGNAL` 付き `sendmsg` を使用し、16 個以下の `iovec` はスタックに配置、超過時はヒープへ移動し `UIO_MAXIOV` に制限される。`tcp_send_zc` は `epoll` 上にはゼロコピーパスがなく、`tcp_send` と同一である。
- `fs` と `tcp` を同時に有効にした場合、`SendFileDriver::send_file_raw` はファイル区間を共有スケルトン `send_file_range` に委ね、検証・可写ビットのバックオフ・エラー分類はすべて hio_reactor 側で行われ、本 crate は `sendfile` を1回だけ呼び出します。長さがゼロの場合はクリップ前に `Ok(0)` を返し、`sendfile` はこれをファイル末尾まで送信と解釈します。長さは `i64` で表現可能な範囲に切り詰められ、オフセットの範囲超過は長さ > 0 のときのみエラーとなります。
- `ktls` を有効にすると、`EpollSock` の `AsKtlsFd` 実装は `ktls_supported` 経由で `probe_kernel_tls` のキャッシュ結果を報告し、`install_ktls` は `install_ktls_stream` 経由で非ストリームハンドルを拒否した後、送受信キーをインストールします；`EpollDriver` の能力ビット `ktls` は `all(tcp, ktls)` に等しく、無効時は偽です。

### UDP 転送

`udp` 特性の有効化が必要。

- `EpollDriver` は `UdpDriver` を実装：同期設定 `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`；非同期送受信 `udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`；非ブロッキング高速パス `try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`。
- 1バッチの上限はバッチ容量によって決まります。バッチ送受信は、まず `recvmmsg` と `sendmmsg` を1回でバッチ全体を処理することを優先し、カーネルが未実装の場合はパケット単位で `recvmsg` と `sendmsg` にフォールバックします。
- `set_gro` は `UDP_GRO` を設定します。`gso_max_seg` は1回の試行設定で `UDP_SEGMENT` のサポートを検出し、アドレスファミリーに応じてペイロード上限（IPv4 65507、IPv6 65487）を返します。探査またはリセットが失敗した場合は 1 を返します。`udp_send_gso` はセグメントを `UDP_SEGMENT` を付けた1回の `sendmsg` に統合し、セグメント数はセグメント容量で制限されます。
- 接続済みソケットの宛先アドレスはアドプテーションと `udp_connect` がキャッシュした対側で検証し、バッチ送信ではバッチごとに `getpeername` を呼び出さない。宛先アドレスが一致しない場合は `EISCONN` で拒否する。

### Unix ドメインソケット

`uds` 特性の有効化が必要。

- `EpollDriver` は `UdsDriver` を実装：`uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send`、`uds_shutdown`。ファイルシステムパスと先頭バイトが NUL の抽象名をサポートする。
- `uds_bind` が `EADDRINUSE` に遭遇した場合はまずパスを探査する。依然としてソケットファイルであり、接続拒否された陈旧エントリのみを削除して再試行し、活動中のリスナーと通常ファイルはそのまま維持する。

### ファイル操作

`fs` 特性の有効化が必要。

- `EpollFile` は `raw_fd`、`AsRawFd` と `Debug` を提供する。閉止後 `raw_fd` は `-1` を返す。
- `EpollDriver` は `FsDriver` を実装：`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、既定の `file_drop`、および `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- `file_open` は `O_DIRECT` とキャッシュ無効のヒントをサポートする。位置付き読み書きは `pread` と `pwrite` を使用し、共有ファイルカーソルを移動しない。`file_sync` の `SyncMode::Data` と `Barrier` は `fdatasync`、`Full` は `fsync` を経る。
- `EpollDriver` は `FsExtDriver` を実装：`file_from_raw`、`file_readv_at`、`file_writev_at`、`file_try_lock_range`、`file_unlock_range`、`fs_read_link`、`fs_symlink`、`fs_hard_link`、`fs_set_time`。

### シグナル

`signal` 特性の有効化が必要。

- `EpollDriver` は `SignalDriver` を実装。`Cap::signal` は `POSIX_SUPPORTED`。`signal_open`、`signal_next`、`signal_close` を提供する。シグナルハンドルは `hio_linux_sys::signal::LinuxSignal` であり、`io_uring` バックエンドと同一のプロセスレベルシグナルレジストリとハンドラーを共有する。
- アーム状態はドライバーにキャッシュされ、`signal_open` で真に設定し、`signal_close` とループ閉止時に実際の状態で更新する。監視のないラウンドではシグナル状態を借用しない。

### クロスプラットフォームビルド

非 Linux ターゲットでは crate 本体が空であり、ドライバー、ネットワーク、ファイル、シグナルのいずれの型も存在しない。上位ワークスペースは macOS、Windows などの環境でクロスプラットフォームコンパイルとチェックを完了できる。
