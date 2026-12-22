# hio_linux_sys

hio ランタイムにおける Linux 固有のシステム原語基盤。`io_uring` 完了型バックエンドと `epoll` レディ型バックエンドで共通利用される：トポロジー探索、単調クロック、カーネル TLS、ディレクトリ一括スキャン、プロセス派生、匿名共有メモリ、シグナルエンジン、および `inotify` と `pidfd` に基づくファイル・プロセス監視。

両 Linux バックエンドの完了メカニズムは異なるが、その下のシステムコールはほぼ同一。これらの原語を一箇所に集約し、バックエンドはイベントループと契約のバインディングのみを保持、カーネル間の差異は `cfg` とフィーチャゲートで表現する。

## コア特徴

- トポロジーを一度に読み取り：`probe_cpu_li` はカーネルが報告するアフィニティマスクと sysfs 属性のみを読み、コンテナの cpuset と `taskset` 制限は自然に有効。大小コア、NUMA ノード、SMT 同一コアグループも一括解析し、`LinuxTopo` と `LinuxClock` はそれぞれ `Topology` と `Clock` を直接実装。
- コアバインドとクロックの分離：`pin_current` はアフィニティマスクとメモリポリシーを設定、`confine_current` はスレッドを指定 CPU グループに限定しつつスケジューリング柔軟性を保持、`pin_verify` は現在のスレッドが対象 CPU のみにバインドされているかを検証、`mono_now_ns` は `CLOCK_MONOTONIC` のナノ秒を読む。
- カーネルTLSをカーネルABIにそのままマッピング：`TlsCryptoInfo`と3種類のレコード鍵構造は`linux/tls.h`に従いバイト単位でレイアウトされ、サイズ・アライメント・オフセットはコンパイル時アサーションで検証される。鍵バイトはデストラクション時にvolatile書き込みでゼロ化される。`probe_kernel_tls`はプロセス内で探査結果を一度キャッシュする。`install_ktls_stream`はストリーム以外のハンドルを拒否した後`install_ktls_key`に委譲し、成功後は`TLS_TX_ZEROCOPY`（カーネル`TLS_TX_ZEROCOPY_RO`、5.19以降）と`TLS_RX_EXPECT_NO_PAD`（6.0以降）を可能な限り有効にする。古いカーネルで拒否されてもインストールには影響しない。
- プロセスレベルのシグナルエンジン：`sigaction` ハンドラは無ロック世代カウンタをインクリメントし、登録済みウェイク記述子に書き込むのみ；`LinuxSignalState` は世代ごとにデリバリを保留ビットにラッチ、`0 -> 1` のインストールと `1 -> 0` の還元はプロセスディスポジションを共有。
- 一度きりのディレクトリスキャン：`read_dir_bulk`は1つのディレクトリ記述子で`getdents64`を繰り返し呼び出し、各エントリは同じ記述子上の`statx`でメタデータを補完する。古いカーネルでは`fstatat`にフォールバックする。バッチバッファはスレッドローカルで再利用され、初回割り当て時にのみゼロクリアされる。`volume_info`は`statfs`と`FS_IOC_GETFLAGS`により空き容量と大文字小文字フォールディングを判定する。
- レースフリーのプロセス派生：パス検索、環境変数のマージ、引数エンコード、継承記述子の検証、標準ストリーム配線はすべて `fork` 前に完了；子プロセスは非同期シグナル安全なシステムコールのみを使用、`execve` 失敗は close-on-exec エラーパイプで伝播され子プロセスをリサイクル。
- シール済み匿名共有メモリ：`shm_create` は `memfd_create` で確保し `F_SEAL_SHRINK` でシール、`/dev/shm` の名前衝突とクラッシュ残留を回避；`shm_from_raw` は所有権引き継ぎ前に記述子の有効性を探索。
- 単一記述子リスニング：`LinuxDirWatch` は、非ブロッキングの `inotify` 記述子1つとカーネルの watch 識別子1つのみを保持し、イベント名は生のバイト形式で解析される。`open_pidfd` と `reap_pidfd` は `pidfd` を用いて子プロセスの終了を待ち、古いカーネルでは `waitpid` にフォールバックする。同一ハンドル上の複数の待機はそれぞれ個別に登録され、キャンセル時は今回の登録のみが取り消される。ポーリングの主導権引き継ぎが完了していない間は、登録トークンに基づいて次の生存中の待機者に引き継ぐ。

## フィーチャゲート

| フィーチャ名    | 連動有効         | 新規能力                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| デフォルト空の機能 | なし              | `eventfd`（`new_event_fd` / `signal_event_fd` / `drain_event_fd`）と`topo`モジュール（トポロジー、CPUバインド、`parse_cpu_list`、単調クロック） |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`、`volume_info`                                                                  |
| `ktls`    | なし               | `ktls`モジュール：`SOL_TLS`、`TCP_ULP`、`TLS_*`定数、レコード鍵構造、`probe_kernel_tls`、`install_ktls_stream`、`install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`、`shm_create`、`unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`、`hio_slab`、`parking_lot` | `LinuxSignal`、`LinuxSignalState`と再エクスポートされた`POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Linux以外のターゲットではモジュールを一切コンパイルせず、crateは正常にビルド可能であり、全ワークスペースのスライスチェックが容易になる。

## ファイル構成

- `src/lib.rs`：モジュール構成とフィーチャゲート。
- `src/topo.rs`：アフィニティマスク、sysfsの大小コアとNUMAの解析、CPUバインド、一度きりのゼロアロケーション`parse_cpu_list`、現在CPU、`LinuxTopo`、`LinuxClock`、`mono_now_ns`。
- `src/eventfd.rs`：両 Linux バックエンドで共有するウェイクカウンタの生成と排出。
- `src/volume.rs`：ボリュームのブロックジオメトリと大文字小文字フォールディング探索、一括ディレクトリスキャンとマウントスナップショットで共用。
- `src/ktls.rs`：カーネルTLS定数、レコード鍵構造体、`probe_kernel_tls`、`install_ktls_stream`、`install_ktls_key`（`ktls`機能）。
- `src/signal.rs`：`sigaction` ハンドラ、ウェイク記述子スロット、プロセスレベルレジストリとシグナルハンドル（`signal` フィーチャ）。
- `src/fs_bulk.rs`：`getdents64` 一括スキャンと `statx` メタデータ（`fs` フィーチャ）。
- `src/proc.rs`：レースフリーな `fork`/`execve` 派生、記述子ホワイトリストとシグナルデリバリ（`proc` フィーチャ）。
- `src/shm.rs`：`memfd` シール済み共有メモリの確保、インポートとマッピング（`shm` フィーチャ）。
- `src/watch.rs`：`inotify` によるディレクトリ監視、`pidfd` によるプロセス終了待ち、および生のディスクリプタのポーリングマスク（`watch` フィーチャー）；`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` は、2つの Linux バックエンドに残る待機フローの差異を吸収する。
- `src/mount.rs`：`/proc/self/mountinfo`スナップショット、ソート差分、`LinuxMountWatch`によるマウント監視（`watch`機能）。

## 使用とインターフェース

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // カーネルアフィニティマスクが許可する論理コアのみ返す、コンテナ cpuset と taskset は自然に有効。
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // 現在のスレッドをバインドし、読み戻して検証。
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // 単調ナノ秒クロック、原点は任意、同一クロックの読み値との比較のみ可能。
  let _now = mono_now_ns();
  Ok(())
}
```

### トポロジーとクロック

`probe_cpu_li` は許可された論理コアを返す；`LinuxTopo` と `LinuxClock` はそれぞれ `Topology` と `Clock` を実装。`pin_current` はスレッドをバインド、`confine_current` はスレッドを指定コアグループに限定しつつスケジューリング柔軟性を保持、`pin_verify` は読み戻し検証。

### カーネル TLS

`TlsCryptoInfo`と送受信レコード鍵は`linux/tls.h`のレイアウトに従い、`probe_kernel_tls`が一度の探査結果をキャッシュし、`install_ktls_stream`がまずストリームハンドルを検証した後、`install_ktls_key`によってソケット上に鍵をインストールします。

### ディレクトリとプロセス監視

`LinuxDirWatch::open` は `inotify` リスナーを作成し、`drain_event_li` はイベントを生のバイト形式で解析する。`open_pidfd` と `reap_pidfd` は子プロセスの終了を待ち、古いカーネルでは `waitpid` にフォールバックする。共有記述子をポーリング中のハンドルが閉じられた場合はウェイクアップ通知を受け取り、クローズ状態を返す。カーネルリスナーの登録解除は、いかなるウェイクアップコールバックよりも先行して行われ、コールバック内で同一パスのリスナーを再開しても有効性が維持される。

### 共有メモリ

`shm_create` は `memfd_create` で確保し `F_SEAL_SHRINK` でシール、`shm_from_raw` は記述子引き継ぎ前に有効性を検証。
