# hio_linux_sys

hio ランタイムにおける Linux 固有のシステム原語基盤。`io_uring` 完了型バックエンドと `epoll` レディ型バックエンドで共通利用される：トポロジー探索、単調クロック、カーネル TLS、ディレクトリ一括スキャン、プロセス派生、匿名共有メモリ、シグナルエンジン、および `inotify` と `pidfd` に基づくファイル・プロセス監視。

両 Linux バックエンドの完了メカニズムは異なるが、その下のシステムコールはほぼ同一。これらの原語を一箇所に集約し、バックエンドはイベントループと契約のバインディングのみを保持、カーネル間の差異は `cfg` とフィーチャゲートで表現する。

## コア特徴

- トポロジーを一度に読み取り：`probe_cpu_li` はカーネルが報告するアフィニティマスクと sysfs 属性のみを読み、コンテナの cpuset と `taskset` 制限は自然に有効。大小コア、NUMA ノード、SMT 同一コアグループも一括解析し、`LinuxTopo` と `LinuxClock` はそれぞれ `Topology` と `Clock` を直接実装。
- コアバインドとクロックの分離：`pin_current` はアフィニティマスクとメモリポリシーを設定、`confine_current` はスレッドを指定 CPU グループに限定しつつスケジューリング柔軟性を保持、`pin_verify` は現在のスレッドが対象 CPU のみにバインドされているかを検証、`mono_now_ns` は `CLOCK_MONOTONIC` のナノ秒を読む。
- カーネル TLS はカーネル ABI をそのままマッピング：`TlsCryptoInfo` と 3 種のレコード鍵構造は `linux/tls.h` に従いバイト単位のレイアウト、サイズ・アライメント・オフセットはコンパイル時アサーションで検証、鍵バイトはデストラクタで volatile 書き込みによりゼロクリア。`probe_kernel_tls` はプロセス内で探索結果を一度キャッシュ；鍵インストール成功後は `TLS_TX_ZEROCOPY_RO`（5.19+）と `TLS_RX_EXPECT_NO_PAD`（6.0+）を可能な限り有効化、旧カーネルの拒否はインストールに影響しない。
- プロセスレベルのシグナルエンジン：`sigaction` ハンドラは無ロック世代カウンタをインクリメントし、登録済みウェイク記述子に書き込むのみ；`LinuxSignalState` は世代ごとにデリバリを保留ビットにラッチ、`0 -> 1` のインストールと `1 -> 0` の還元はプロセスディスポジションを共有。
- 単一パスディレクトリスキャン：`read_dir_bulk` は一つのディレクトリ記述子で `getdents64` をループ、各エントリに同一記述子の `statx` でメタデータを補完、旧カーネルは `fstatat` にフォールバック；`volume_info` は `statfs` と `FS_IOC_GETFLAGS` で空き容量と大文字小文字フォールディングを判定。
- レースフリーのプロセス派生：パス検索、環境変数のマージ、引数エンコード、継承記述子の検証、標準ストリーム配線はすべて `fork` 前に完了；子プロセスは非同期シグナル安全なシステムコールのみを使用、`execve` 失敗は close-on-exec エラーパイプで伝播され子プロセスをリサイクル。
- シール済み匿名共有メモリ：`shm_create` は `memfd_create` で確保し `F_SEAL_SHRINK` でシール、`/dev/shm` の名前衝突とクラッシュ残留を回避；`shm_from_raw` は所有権引き継ぎ前に記述子の有効性を探索。
- 単一記述子監視：`LinuxDirWatch` は非ブロッキング `inotify` 記述子 1 つとカーネルウォッチ ID 1 つのみ保持、イベント名は生バイトで解析；`open_pidfd` と `reap_pidfd` は `pidfd` で子プロセス終了を待ち、旧カーネルは `waitpid` にフォールバック。

## フィーチャゲート

| フィーチャ名    | 連動有効         | 新規能力                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| デフォルト空フィーチャ | なし              | `LinuxSysError`、`topo` モジュール（トポロジー、コアバインド、単調クロック）                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`、`volume_info`                                                                  |
| `ktls`    | なし               | 空フィーチャ；`SOL_TLS`、`TCP_ULP`、`TLS_*` 定数、レコード鍵構造体と `install_ktls_key` は Linux では常にコンパイル |
| `proc`    | なし               | `proc_spawn`、`proc_kill`                                                                       |
| `shm`     | なし               | `LinuxShm`、`shm_create`、`unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`、`LinuxSignalState` と再エクスポートの `POSIX_SUPPORTED`                                |
| `watch`   | なし               | `LinuxDirWatch`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready` |

非 Linux ターゲットではエラーモジュールと `LinuxSysError` のみコンパイル、その他モジュールはすべて `cfg` で除外、crate は正常にビルド可能、全ワークスペースのスライス検査に便利。

## ファイル構成

- `src/lib.rs`：モジュール構成とフィーチャゲート。
- `src/error.rs`：`LinuxSysError` と `IoError` へのコンバージョン。
- `src/topo.rs`：アフィニティマスク、sysfs 大小コアと NUMA 解析、コアバインド、`parse_cpu_list`、現在の CPU、`LinuxTopo`、`LinuxClock` と `mono_now_ns`。
- `src/eventfd.rs`：両 Linux バックエンドで共有するウェイクカウンタの生成と排出。
- `src/volume.rs`：ボリュームのブロックジオメトリと大文字小文字フォールディング探索、一括ディレクトリスキャンとマウントスナップショットで共用。
- `src/ktls.rs`：カーネル TLS 定数、レコード鍵構造体、`probe_kernel_tls` と `install_ktls_key`（Linux では常にコンパイル、`ktls` フィーチャは依存グラフの直交性を維持するため空のまま）。
- `src/signal.rs`：`sigaction` ハンドラ、ウェイク記述子スロット、プロセスレベルレジストリとシグナルハンドル（`signal` フィーチャ）。
- `src/fs_bulk.rs`：`getdents64` 一括スキャンと `statx` メタデータ（`fs` フィーチャ）。
- `src/proc.rs`：レースフリーな `fork`/`execve` 派生、記述子ホワイトリストとシグナルデリバリ（`proc` フィーチャ）。
- `src/shm.rs`：`memfd` シール済み共有メモリの確保、インポートとマッピング（`shm` フィーチャ）。
- `src/watch.rs`：`inotify` によるディレクトリ監視、`pidfd` によるプロセス終了待ち、および生のディスクリプタのポーリングマスク（`watch` フィーチャー）；`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` は、2つの Linux バックエンドに残る待機フローの差異を吸収する。
- `src/mount.rs`：`/proc/self/mountinfo` スナップショット、ソート差分とマウント監視（`watch` フィーチャ）。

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

`TlsCryptoInfo` と送受信レコード鍵は `linux/tls.h` に従うレイアウト、`probe_kernel_tls` は探索結果を一度キャッシュ、`install_ktls_key` はソケットに鍵をインストール。

### ディレクトリとプロセス監視

`LinuxDirWatch::open` が `inotify` 監視を生成、`drain_event_li` は生バイトでイベントを解析；`open_pidfd` と `reap_pidfd` は子プロセス終了を待ち、旧カーネルは `waitpid` にフォールバック。

### 共有メモリ

`shm_create` は `memfd_create` で確保し `F_SEAL_SHRINK` でシール、`shm_from_raw` は記述子引き継ぎ前に有効性を検証。
