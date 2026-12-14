# hio

コアごとにシングルスレッドの非同期ランタイムファサード。アプリケーションはこの crate だけに依存し、プラットフォームバックエンドはコンパイル時に静的に選択される：Linux では io_uring または epoll、macOS では kqueue、Windows では IOCP、ベアメタルではボードが提供するコンプリーションリングを使用する。

パッケージ名とライブラリ名はともに `hio`。スケジューリンググループ、チャネル種別タグ、kTLS 変換などの配線用シンボルは `#[doc(hidden)]` とマークする；`DriverCfg`、`PollMode` などのバックエンド契約は `hio::r#trait` から公開するように変更し、公開面は以下に示すモジュールを基準とする。

各レイヤーは必要に応じて有効化される：ネットワーク（TCP/UDP/UDS）、ファイル、DNS、TLS、HTTP クライアント、シグナル、タイマー、コア間スケジューリング、チャネル。グローバルなワークスチーリングもコア間共有状態も存在せず、各コアは自身のドライバー、バッファプール、タスクキューを所有し、コア間ではメッセージとウェイクアップのみで協調する。

## 主な特徴

- 単一依存：アプリ側では `use hio::...` と書くのみで、バックエンドとドメインパッケージはフィーチャーによって静的に組み立てられ、プラットフォームの選択が毎回の呼び出しに反映されることはない。
- コア毎専有：`Runtime` が 1 つコア 1 個を駆動し、タスクに `Send` は要求されない。ドライバー、バッファプール、キューはいずれもスレッドを越えない。
- 静的プラットフォームエイリアス：`PlatPlatform`、`PlatDriver`、`PlatTopo` はコンパイル時にターゲットシステムへバインドされ、業務コードはこれに基づいて単相化される；`PlatWake` は `local_wake` が返すウェイクハンドルである。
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
- `spawn` / `spawn_in`：`!Send` タスクをカレントコアのスケジューリンググループに投入し、await 可能な `JoinHandle` を返す；スケジューリンググループとシェア調整項目は `hio::rt::tuning` から取得する。
- `spawn_blocking`：ブロッキングクロージャをコア内の遅延起動ワーカースレッドプールに渡す。
- `set_group_share` / `group_share`：スケジューリンググループの公平な割り当て比率を調整する。
- `driver`、`cap`、`profile`、`backend`、`pinned_cpu`、`local_wake`、`core_state`：コアのドライバー、能力、プロファイル、ウェイクアップハンドルを読み取る。
- `current_driver` / `try_current_driver`：ランタイム内部で現在のコアのドライバーを取得する。

### シグナルと Ctrl+C

`hio::signal` はシグナルストリーム、一回限りの待機、オーバーロードとクローズラッチ、および現在のランタイムに暗黙的にバインドされる Ctrl+C エントリを公開します。`ShutdownFlag` は Ctrl+C（`watch_ctrl_c_shutdown` はさらに Unix の `SIGTERM` も含む）をコア間で共有可能なラッチに記録し、待機できないフレームループは各フレーム間で `hit` をポーリングするだけで済みます。

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // ランタイム外部からの呼び出しはエラーを返し、もはや false に折り畳まれなくなりました。
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // 端末を復元し、サマリーを出力した後、終了します。
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`：ラッチの作成、ポーリング、シグナル種類の読み取り、手動での設定とリセット。
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`：現在のランタイム上でそれぞれ Ctrl+C とシャットダウンシグナルをリッスンし、配信を既存のラッチに記録してバックエンドの `SignalWatch` を返します。ランタイム外部からの呼び出しはエラーを返します。
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`：最初の配信時に一度だけコールバックを実行し、タスクは引き続き現在のランタイムに属します。

`SignalWatch` が破棄される際、ハンドルのみが解除され、リッスンタスクはランタイムと共に存続します。キャンセルが必要な場合は、その `abort` を呼び出します。

### 固定バッファ

`hio::fs` はバックエンドで実装済みの登録バッファの読み書きを公開し、呼び出し側は `io_uring` 型を名指しする必要はない：

- `fixed_buf`：現在のドライバが固定登録バッファを使用するかどうか；`epoll`、`kqueue`、IOCP は `false` を返し、ベアメタルではこのファサード群を提供しない。
- `register_buf_li` / `unregister_buf_li`：連続したメモリ領域を固定バッファとして登録する。登録期間中、このメモリ領域を解放または再割り当てしてはならない。

登録後、通常の `read_at` / `write_at` は、バッファ全体が登録スロットのいずれかに収まる場合に自動で `READ_FIXED` / `WRITE_FIXED` に切り替わり、登録スロットに収まらないバッファは通常のパスを引き続き通る。固定転送は引き続きバッファの所有権を伴い、future がキャンセルされた場合はドライバが完了までバッファを保持するため、追加の生ポインタインターフェースは不要である。登録失敗のよくある原因はカーネルの locked-memory 制限であり、この場合でも `fixed_buf` は `true` のままである。呼び出し側は `register_buf_li` の戻り値に従って登録を続けるかどうかを決めるべきである。`unregister_buf_li` は `unsafe`：すべての固定転送が完了した後でなければ登録解除してはならない。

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

### HTTP サーバー

`srv` 機能を有効にすると、`hio::srv` は `hio_srv` を現在のプラットフォームドライバに固定し、現在のランタイムを暗黙的に取得する `Server::bind` と `with_ctrl_c` を提供します。

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // リッスンアドレスはランタイムコアにバインドされ、Ctrl+C ラッチもそれに伴ってインストールされます。
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`：現在のランタイムコア、明示的なネットワークコア、または既にリッスン中のソケットにバインドします。
- `with_ctrl_c`：`serve` によって一度だけ有効化される Ctrl+C / `SIGTERM` リッスンをインストールします。`ShutdownFlag::new()` を渡すのと同じ効果があります。
- `as_inner` / `into_inner`：ドライバパラメータが明示的な `hio_srv::Server` を取得します。
- `with_tls` と `serve_h3` はそれぞれ `srv-tls`、`srv-h3` 機能によって導入されます。

### ハードウェアプロファイル

`ProfilePreset` には `Balanced`、`Latency`、`Throughput`、`LowMemory` がある。`Runtime::profile` はドライバーが実際に受理したリング深度、`poll_mode`、`napi`、`page_byte` 等を返す。カーネルに拒否されたリクエストはフォールバック値として現れ、要求値を事実として書き込まない。

### モジュールの再エクスポート

`hio::buf`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::cert`、`hio::req`、`hio::srv`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` および `hio::tty` は、特徴ごとに該当する crate の型を公開します。`hio::rt` は `Runtime`、`CoreCtx`、`run_each` および静的プラットフォームエイリアス（`PlatWake` を含む）を提供し、その `tuning` サブモジュールではスケジューリンググループ、プリエンプション、およびコアステータスのチューニングを公開します。`hio::r#trait` は `DriverCfg`、`PollMode`、`SetupTier` などのバックエンド契約を提供します。`hio::time` は `sleep`、`timeout`、`interval`、`TimerSlot` およびウォールクロック読み出しを提供します。`hio::slab` は侵入型リンクリスト、`WakerSlot`、`WeakHookList` および遅延キューの再エクスポートを補足します。`hio::buf` は `ManagedBuf` およびプール化コピープリミティブの再エクスポートを補足します。`hio::sync` は `watch` ブロードキャストチャネルを含みます。`hio::topo` はトポロジー検出、利用可能なコアリスト、およびコアバインドを提供します。`hio::tcp` はまた `listen`、`listen_reused`、`connect`、`connect_host` を提供します。`hio::idle` は `idle` 特徴下で `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with`、`idle_set_on` を提供します。`hio::dns` は `tcp` 特徴下で `connect_happy` および `connect_happy_with` を再エクスポートします。`hio::tls` は `TlsSplit`、`TlsReadHalf`、`TlsReadIo`、`TlsWriteHalf`、`ktls_compiled` を再エクスポートします。`hio::cert` は `cert` 特徴下で `hio_cert` および `hio_cert_trait` を集約して再エクスポートします。`hio::signal` はまた `ShutdownFlag`、`ReloadFlag`、`PlatSignal`、`PlatControl`、`open_signal`、`open_control`、`watch_reload`、`watch_ctrl_c*` を提供します。スレッドコンテキストアクセサーとウェイク後フックは、crate ルートから統一して取得します：`current_driver`、`current_net_core`、`current_resolver`（およびその `try_` 形式）と `register_wake_hook` / `unregister_wake_hook`。

## フィーチャゲート

| フィーチャ | 連帯有効化                      | 追加機能                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| デフォルト       | `macro`、`epoll`、`uring`       | `Runtime`、プラットフォームエイリアス、マクロエントリとデフォルトのイベントループ            |
| `macro`    | なし                            | `#[hio::main]`、`#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`、`MockRuntimeBuilder`、`run_each_mock` |
| `sync`     | なし                            | `hio::sync` シングルコア同期プリミティブ               |
| `mesh`     | なし                            | `hio::mesh` コア間スケジューリング                     |
| `chan`     | `hio_chan/rt`                   | `hio::chan` ブロッキング・非同期チャネル               |
| `net`      | バックエンド `net`              | `hio::net` ソケット基盤                               |
| `tcp`      | `net`                           | `hio::tcp` TCP ストリームとリステニング                 |
| `idle`    | `tcp`、`hio_tcp/idle`           | `hio::idle` 高密度アイドル TCP バッチリッスン（通常のホットパスオーバーヘッドなし） |
| `udp`      | `net`                           | `hio::udp` データグラムとバッチ送受信                   |
| `uds`      | `net`                           | `hio::uds` Unix ドメインソケット                       |
| `dns`      | `net`、`udp`、`sync`            | `hio::dns` レゾルバ                                    |
| `fs`       | バックエンド `fs`               | `hio::fs` 非同期ファイル                               |
| `tls`      | `hio_tls`、`hio_req?/tls`       | `hio::tls` ユーザ空間 TLS ストリーム                             |
| `cert`     | `tls`、`hio_cert`、`hio_cert_trait` | `hio::cert` 単一コア動的証明書キャッシュおよびロード契約               |
| `ktls`     | `tls`、`hio_tls/ktls`、`hio_linux/ktls` | ハンドシェイク後にオプションで利用可能なカーネル TLS オフロード                            |
| `req`      | `tcp`、`dns`、`tls`、`fs`       | `hio::req` HTTP クライアント                           |
| `req-json` | `req`                           | JSON リクエストボディ                                  |
| `srv`      | `hio_srv`、`tcp`、`signal` | `hio::srv` HTTP サーバー                              |
| `srv-mw`   | `srv`                          | `hio::srv` 汎用 HTTP ミドルウェア                          |
| `srv-tls`  | `srv`、`tls`                   | サーバー側TLSハンドシェイク                                      |
| `srv-h2`   | `srv`                           | HTTP/2サーバー                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3サーバー                                        |
| `srv-cert` | `srv-tls`、`cert`              | SNI に基づいて証明書を動的に解決する TLS サーバーサイド                      |
| `signal`   | `hio_signal`、バックエンド `signal` | `hio::signal` シグナルストリーム                     |
| `shm`      | `hio_queue`                     | `hio::shm` 共有メモリ                                  |
| `watch`    | バックエンド `watch`            | `hio::watch` ディレクトリとマウント監視                 |
| `proc`     | バックエンド `proc`             | `hio::proc` サブプロセス                               |
| `tty`      | バックエンド `tty`              | `hio::tty` ターミナル情報                              |
| `ext`      | `hio_fs`                       | `hio_fs::ext` ファイルシステム拡張の便利関数                    |
| `bare`     | `hio_bare`                      | バーンメタルバックエンド                               |
| `full`     | `macro`、`sync`、`mesh`、`chan`、`idle`、`tcp`、`udp`、`uds`、`shm`、`watch`、`ext`、`proc`、`tty`、`signal`、`dns`、`fs`、`tls`、`cert`、`req-json`、`srv-mw`、`srv-h2`、`srv-h3`、`srv-cert` | `srv-h2`/`srv-h3`/`srv-cert` を含むが、`mock` と `bare` は含まない |

`target_os = "none"` では `bare`、`net`、`fs`、`watch`、`proc`、`tty`、`shm` のスライスをコンパイル可能。ホスト固有の `Runtime` および `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` などのホスト層は利用不可で、有効化するとコンパイル不能（`unresolved import` または `std` の欠如）。
