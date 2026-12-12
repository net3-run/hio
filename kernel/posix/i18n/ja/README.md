# hio_posix

hio ランタイムの POSIX 共通基盤。Linux と macOS バックエンドが共有する汎用 Unix 機能（システムコールの再試行、ソケットアドレスとオプション、Unix 域ソケット、ファイルシステム呼び出しとシグナルマッピング）を集約する。Linux 固有のトポロジー検出、シグナルエンジン、一括ディレクトリ走査、プロセス派生とファイルウォッチングは [hio_linux_sys](https://docs.rs/hio_linux_sys) が提供し、共有メモリマッピングとサブプロセス環境エンコードの可搬部分はここに留める。ブロッキングファイルプールと汎用ファイル契約は [hio_fsblock](https://docs.rs/hio_fsblock) が提供する。

2 つのシステムバックエンドのレディネスループは異なるが、基盤のシステムコールはほぼ一致している。これらのコードを 1 か所に集約し、バックエンドは各自の完了処理のみを保持し、カーネル適応の差異は `cfg` 分岐で集中的に表現する。

## コア特徴

- ソケットアドレスの 1 回エンコード：`SockAddrBuf` は Linux の固定長アドレスと Darwin の `sin_len` プレフィックスの両方をサポートし、bind、connect、accept および名称照会を共有する。
- Unix 域ソケットの 3 コピーを解消：`SockAddrUn`、`bind_fd`、`reclaim_stale` でファイルパス、Linux アブストラクト命名空間、残存ソケット検出を統一的に処理する。
- シグナルマッピングの統一：POSIX シグナル番号と `SignalKind` の変換は 1 箇所のみで維持する。Linux の `sigaction` ハンドラ、ウェイク記述子スロット、プロセスレベルレジストリは hio_linux_sys が担当し、macOS `kqueue` は独自のインストールと伝達機構を保持する。
- 可搬共有メモリ：`PosixShm` が `MAP_SHARED` マッピング、バックオブジェクト長検証、記述子の収編と解放を統一し、作成方法は各バックエンドが引き続き提供する。
- サブプロセス基盤：`encode_env_pair` / `build_envp` が fork または `posix_spawn` の前に環境エンコードを完了し、`proc_kill` が標準シグナルの送信を統一する。
- 弱フックレジストリ：`AuxList` は [hio_slab](https://docs.rs/hio_slab) の `WeakHookList` に排水フックを格納し、各ラウンドで生存フックを `Rc` に昇格して呼び出し側に渡す。コールバックは借用終了後に実行され再入ループが可能で、死亡フックは同回の排水で剪定される。

## 機能ゲート

| 機能名       | 連動有効化 | 追加能力                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| デフォルト空機能   | なし       | `retry_eintr`、`AuxDrain`、`AuxList`、`check_raw_fd`、`set_cloexec`        |
| `net`        | なし       | `SockAddrBuf`、`sock_name`、整数ソケットオプション、非同期設定、リステン補助と明示的 `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` と `class_for_hint`                                              |
| `udp`        | `net`    | データグラムトラフィッククラスの受信オプション                                                     |
| `uds`        | `net`    | `SockAddrUn`、`open_unix`、`bind_fd`、`reclaim_stale`                      |
| `fs`         | なし       | POSIX 開き/同期/事前割当て/推奨/範囲ロック/リンク補助                                |
| `signal`     | なし       | `POSIX_SUPPORTED`、`kind_to_sig`、`sig_to_kind`                            |
| `shm`        | なし       | `PosixShm`、`check_shm_len`、`map_shared_fd`、`shm_from_raw_fd`             |
| `proc`       | なし       | `encode_env_pair`、`build_envp`、`proc_kill`                               |

非 Unix ターゲットではどのモジュールもコンパイルせず、crate は正常にビルド可能であり、ワークスペース全体のスライスチェックに便利である。

## ファイル構成

- `src/lib.rs`：モジュール構成と機能ゲート。
- `src/err.rs`：エラー捕捉、シグナル割り込み時の再試行、無効引数の構築。
- `src/aux.rs`：補助完了フックレジストリ `AuxList`（基盤は `hio_slab::WeakHookList`）とウェイクリストの回収。
- `src/guard.rs`：生記述子ユーティリティ `check_raw_fd` と `set_cloexec`。
- `src/net.rs`：ソケットアドレス、名称照会、整数オプション、送受信サイズ段階分類。
- `src/uds.rs`：Unix 域ソケットアドレス、オープン、バインド、残存ファイルの回収。
- `src/fs.rs`：POSIX ファイルとディレクトリのシステムコールユーティリティ。
- `src/signal.rs`：POSIX シグナル番号とシグナル種のマッピング。各バックエンドと hio_linux_sys で共有。
- `src/shm.rs`：`MAP_SHARED` マッピングと共有メモリ記述子の収編。
- `src/proc.rs`：サブプロセスの環境エンコードとシグナル送信。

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

`SockAddrBuf` は Linux の固定長アドレスと Darwin の `sin_len` プレフィックスの両方を収容し、`from_addr`、`as_ptr`、`addr_len`、`to_addr` が bind、connect、accept および名称照会をカバーする。

### システムコールの再試行

`retry_eintr` は `EINTR` が返ったときクロージャを再実行し、`retry_eintr_size` は `isize` を返すシステムコールに対応する。その他のエラーは即座に `IoError` で返され、`interrupted` と `would_block` は再試行とレディの区別に使われる。

### 記述子ユーティリティ

`check_raw_fd` はカーネルに渡す前にクローズ済み記述子を拒否し、`set_cloexec` は記述子にクローズ時解放フラグを付与する。

### 弱フックレジストリ

`AuxList` は `Weak<dyn AuxDrain>` で排水フックを登録し、`register` で追加、`reclaim_idle` で容量に基づき死亡項目を剪定、`has_idle_capacity` でイベントループが排空の要否を判定する。
