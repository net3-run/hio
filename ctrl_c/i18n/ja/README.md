# hio_ctrl_c

ターミナルUI、ゲームループ、レンダリングプログラムは通常、フレームの中間で `.await` できない。プロセスが `Ctrl+C` を受信すると出力途中で直接 kill され、ターミナル状態の回復が間に合わない。

`hio_ctrl_c` は [hio](https://crates.io/crates/hio) ランタイムに一度きりのシグナル監視をインストールし、`Ctrl+C`（および Unix の `SIGTERM`）をコア間共有可能なロックフリーのラッチに記録する。ビジネスコードは各フレーム終了後に能動的にポーリングするだけでよい。

シグナルのインターセプトは終了タイミングを遅らせるだけで、終了リクエストを飲み込まない。シグナルを検出したら、呼び出し側がターミナル復元、進捗保存、または直接終了を決定する。

## 使い方

デモコードは [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs) を参照。

実行コマンド：`cargo run -p hio_ctrl_c --example watch`

```rust
//! Ctrl+C を待機して結果を報告
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` は hio ランタイム内で実行する必要があり、`false` が返された場合は現在のランタイムが不存在であることを示す。この場合、OS のデフォルト動作は変更されない。

### フレームループでのポーリング

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // 1フレームを描画し、その後割り込みを受信したか確認する
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` は acquire 読み取りを1回のみ行い、割り当てもロックもせず、ホットパスで毎フレーム呼び出せる。

### コア間通知

`flag()` は下層の `hio::signal::ShutdownFlag` を返す。クローンコストは参照カウント1回であり、他の実行コアやブロッキングスレッドに渡してポーリングさせることができる。

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // flag を終了を検知する必要がある他のコアに渡す
  while !flag.hit() {
    // ...
  }
}
```

### 終了前のクリーンアップ実行

`watch_with` は初めてシグナルを受信した時にクロージャを呼び出す。ターミナル復元、ディスクへのフラッシュ、統計の出力に適している。重複シグナルでは再トリガーされない。

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // ターミナルを復元し、進捗を保存
  }));
  // メインループ
}
```

Unix の `SIGTERM` も同時に監視する場合は `watch_shutdown` または `watch_shutdown_with` を使用すること。

## インターフェース

### CtrlC

クローン可能なラッチと監視エントリポイント。

- `CtrlC::new()`：アイドル状態のラッチを作成し、シグナルハンドラをインストールしない。
- `watch()`：現在の hio ランタイムに `Ctrl+C` 監視をインストールし、インストール成功 여부를返す。
- `watch_shutdown()`：追加で Unix の `SIGTERM` も監視する。Windows では `Ctrl+C` のみを監視する。
- `hit()`：ラッチがシグナルまたは手動リクエストによってセットされたかどうか。
- `set()`：手動でセットする。テスト、カスタムキー、または他の終了ソースの転送に使用できる。
- `flag()`：下層の `ShutdownFlag` をクローンし、他のコアでポーリングするためのもの。

`watch` / `watch_shutdown` の各呼び出しで独立した監視タスクがインストールされる。タスクは現在のランタイムに属し、ランタイムのライフタイム内に保持される。

### watch_with と watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

現在のランタイムに監視をインストールし、初めてシグナルを受信した時に `on_signal` を1回実行する。クロージャはシグナルタスク内で実行されるため、ブロックしてはならない。非同期クリーンアップが必要な場合はチャネル経由でビジネスタスクを起こすこと。

`false` が返された場合は、現在の hio ランタイムが不存在であり、監視がインストールされていないことを示す。

## hio::signal との関係

ラッチは `hio::signal::ShutdownFlag` を直接再利用しており、第2のチャネルやロックは存在しない：

- `CtrlC` は `ShutdownFlag` の薄いラッパーであり、`watch` 時に現在のランタイムのドライバを見つける役割を担う。
- シグナルのバックエンド、重複排除、コア間ウェイクアップは `hio::signal` によって提供される。本 crate はグローバル状態を一切登録しない。
- Unix と Windows をサポート。その他のターゲットではコンパイル時にエラーとなる。
