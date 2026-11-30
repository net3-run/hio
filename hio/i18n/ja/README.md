# hio

スレッド・コア毎の非同期ランタイムファサード。アプリケーションはこれ単一の crate だけを依存とし、プラットフォーム別バックエンドはコンパイル時に静的に選択される：Linux は io_uring または epoll、macOS は kqueue、Windows は IOCP、bare-metal はボードが提供する完了リングを使用。

各レイヤーは必要に応じて有効化される：ネットワーク（TCP/UDP/UDS）、ファイル、DNS、TLS、HTTP クライアント、シグナル、タイマー、コア間スケジューリング、チャネル。グローバルなワークスチーリングもコア間共有状態も存在せず、各コアは自身のドライバー、バッファプール、タスクキューを所有し、コア間ではメッセージとウェイクアップのみで協調する。

## 主な特徴

- 単一依存：アプリ側では `use hio::...` と書くのみで、バックエンドとドメインパッケージはフィーチャーによって静的に組み立てられ、プラットフォームの選択が毎回の呼び出しに反映されることはない。
- コア毎専有：`Runtime` が 1 つコア 1 個を駆動し、タスクに `Send` は要求されない。ドライバー、バッファプール、キューはいずれもスレッドを越えない。
- 静的プラットフォーム別名：`PlatPlatform`、`PlatDriver`、`PlatTopo`、`PlatWake` はコンパイル時にターゲット OS にバインドされ、ビジネスコードはこれに基づき単態化される。
- ハードウェアプロファイル：`RuntimeBuilder` はプリセットとハードウェア検出に基づいてリング深度、待ち方式、ブロッキングプールの上限を導出し、`Runtime::profile` が実際に適用された値を報告する。
- デュアルモードエントリ：`Runtime::block_on` は手動で駆動し、`#[hio::main]` と `#[hio::test]` はコンパイル時にシングルコアまたはSMPエントリを組み立てる。
- 直交フィーチャ：ネットワーク、ファイル、DNS、TLS、HTTP、シグナル、チャネル、コア間メッシュがそれぞれ独立にゲートされ、有効化されていないレイヤーは依存グラフに含まれない。
- bare-metal ファサード：`target_os = "none"` では `#![no_std]` + `alloc` でコンパイルし、ドメイン型は保持しつつ、ホスト専用の `Runtime` を削除する。

## 使用とインターフェース

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // シングルコアランタイムを構築し、イベントループを現在のスレッドにバインド。
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // タスクに Send は不要。Rc や RefCell などのスレッド単体状態をキャプチャ可能。
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### シングルコアランタイム

`Runtime::new` はデフォルト設定で構築する。バックエンド、プロファイル、CPU バインドの指定が必要な場合は `RuntimeBuilder` を使用する。

- `RuntimeBuilder::new`：デフォルトは `Backend::Auto`、`ProfilePreset::Balanced`、CPU バインドなし。
- `backend`：`Auto`、`IoUring`、`Epoll`、`Kqueue`、`Iocp`。現在のプラットフォームでサポートされないイベントループを指定した場合、`build` は `Unsupported` を返す。
- `preset` / `profile`：プロファイルプリセットを選択するか、導出済みの `HardwareProfile` を直接適用する。
- `pin_cpu` / `pin_li` / `numa_local`：単一の論理コア、一組のコア、または近い NUMA ノードにバインドする。
- `tick_ns`、`sq_cap`、`cq_mult`、`fixed_fd_cap`、`submit_all`：タイマーホイールの刻みとリングの幾何学（ジオメトリ）を指定。
- `build`：`Runtime` を作成。カーネルが拒否したポーリングや登録はフォールバックされ、`profile` が実際に適用された値を正確に報告する。

`Runtime` が提供するもの：

- `block_on`：現在のスレッドで future を駆動し、実行中はアクティブなドライバーコンテキストをインストールする。
- `spawn` / `spawn_in`：`!Send` タスクをコア内スケジューリンググループに投入し、待機可能な `JoinHandle` を返す。
- `spawn_blocking`：ブロッキングクロージャをコア内の遅延起動ワーカースレッドプールに渡す。
- `set_group_share` / `group_share`：スケジューリンググループの公平な割り当て比率を調整する。
- `driver`、`cap`、`profile`、`backend`、`pinned_cpu`、`local_wake`、`core_state`：コアのドライバー、能力、プロファイル、ウェイクアップハンドルを読み取る。
- `current_driver` / `try_current_driver`：ランタイム内部で現在のコアのドライバーを取得する。

### マルチコアとマクロエントリ

`run_each`：各コアにバインドされた `Runtime` を作成し、同一クロージャを対称的に実行し、最後にコア順で結果を収集する。

```rust
use hio_trait::Placement;

// 4 つのコアがそれぞれ自分のインデックスを返す。
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` と `#[hio::test]` は [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) によって `macro` フィーチャー下で再エクスポートされる。デフォルトは `mode = "master"`；`mode = "each"` の場合は各コアで1コピーずつ実行し、コア0の値を返す。

```rust
use std::io;

// コンパイル時にシングルコアエントリを組み立てる。
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### ハードウェアプロファイル

`ProfilePreset` には `Balanced`、`Latency`、`Throughput`、`LowMemory` がある。`Runtime::profile` はドライバーが実際に受理したリング深度、`poll_mode`、`napi`、`page_byte` 等を返す。カーネルに拒否されたリクエストはフォールバック値として現れ、要求値を事実として書き込まない。

### モジュールの再エクスポート

`hio::buf`、`hio::slab`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::req`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` と `hio::tty` はフィーチャーごとに対応するクレートの型を公開する。`hio::time` は `sleep`、`timeout`、`interval` を提供；`hio::topo` はトポロジー検出、使用可能なコア一覧、コアバインドを提供する。

## フィーチャゲート

| フィーチャ | 連帯有効化                      | 追加機能                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| デフォルト | `macro`                         | `Runtime`、プラットフォーム別名とマクロエントリ       |
| `macro`    | なし                            | `#[hio::main]`、`#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`、`MockRuntimeBuilder`、`run_each_mock` |
| `sync`     | なし                            | `hio::sync` シングルコア同期プリミティブ               |
| `mesh`     | なし                            | `hio::mesh` コア間スケジューリング                     |
| `chan`     | `hio_chan/rt`                   | `hio::chan` ブロッキング・非同期チャネル               |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`、`ByteBufMut`                              |
| `net`      | バックエンド `net`              | `hio::net` ソケット基盤                               |
| `tcp`      | `net`                           | `hio::tcp` TCP ストリームとリステニング                 |
| `udp`      | `net`                           | `hio::udp` データグラムとバッチ送受信                   |
| `uds`      | `net`                           | `hio::uds` Unix ドメインソケット                       |
| `dns`      | `net`、`udp`、`sync`            | `hio::dns` レゾルバ                                    |
| `fs`       | バックエンド `fs`               | `hio::fs` 非同期ファイル                               |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS ストリーム                              |
| `req`      | `tcp`、`dns`、`tls`、`fs`       | `hio::req` HTTP クライアント                           |
| `req-json` | `req`                           | JSON リクエストボディ                                  |
| `signal`   | `hio_signal`                    | `hio::signal` シグナルストリーム                        |
| `shm`      | `chan`                          | `hio::shm` 共有メモリ                                  |
| `watch`    | バックエンド `watch`            | `hio::watch` ディレクトリとマウント監視                 |
| `proc`     | バックエンド `proc`             | `hio::proc` サブプロセス                               |
| `tty`      | バックエンド `tty`              | `hio::tty` ターミナル情報                              |
| `ext`      | `fs`、`net` 拡張                | 拡張ファイルとソケットオプション                        |
| `pass`     | `uds`                           | Unix ドメイン記述子の引き継ぎ                         |
| `bare`     | `hio_bare`                      | バーンメタルバックエンド                               |
| `full`     | すべて                          | 完全組み込み                                          |

`target_os = "none"` では `bare`、`net`、`fs`、`watch` スライスのみ許可される：ホスト専用の `Runtime`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` は bare-metal では利用不可であり、有効化すると `compile_error!` により明確な診断メッセージが出力される。
