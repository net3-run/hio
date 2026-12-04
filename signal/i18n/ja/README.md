[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio のクロスプラットフォームなプロセスシグナル監視、ホットリロード、およびグレースフルシャットダウンライブラリ。

下層の各 OS は `hio_trait::SignalDriver` を通じて統一シグナル契約を提供する。その上位で、`hio_signal` はプラットフォーム差を隠蔽し、持続的マルチシグナルストリーム、単発非同期待機、統一サービスクontrolフロー `Control`、スレッド間ロックフリーのリロードとシャットダウンフラグ、および同期アーム式コールバック監視を提供する。

リロードとシャットダウンは契約レベルでは2つの互いに排他的なシグナルセットである：Unix は `SIGHUP` をリロードに、Windows はコンソールクローズイベントをシャットダウンに使用する。デーモンは、ウィンドウクローズをホットリロードと誤認したり、HUP をシャットダウンと誤認したりしない。

`watch_with`、`ShutdownFlag::watch`、または `ReloadFlag::watch` の呼び出しは、リターン前に OS シグナルハンドラーの登録を同期で完了する。リターン直後にシグナルが到着しても、バックエンドがハンドルキューに投入するため、非同期タスの最初のスケジューリング前のウィンドウ期間で失われることはない。

## 設計ポイント

- プラットフォーム条件コンパイルゼロ：パッケージ内に `#[cfg]` を含まず、`SignalDriver` と `SignalSet` 向けに統一して記述する。
- 連続待機でシグナルを失わない：`Signal` はライフタイム中に購読済みシグナルを継続的にラッチし、2回の `recv` の間のギャップで到着したイベントは次の待機ですぐに返される。
- 統一制御フロー：`Control` は 1 回の `recv` でリロードとシャットダウンシグナルを同時に受信し、シグナル種別に応じて `ControlEvent` に解析する。同一シグナルが2つのセットの双方に含まれる場合はリロードとして扱う。
- スレッド間ロックフリーポーリング：`ShutdownFlag` は 1 バイトの原子状態によるシャットダウンの有無と具体的な `SignalKind` を記録し、`ReloadFlag` は単調増加ジェネレーションにより複数スレッドがそれぞれカーソルを維持してリロードを確認する。
- 同期アームによる競合防止：バックエンド監視の開始はタスク派生より前にある。現在のスレッドが `hio_exec` 実行器を运行していない場合、ハンドルを即座に解放し `SignalError::NoRuntime` を返す。

## ファイル構成

| ファイル                | 内容                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | パッケージ概要と公開シンボルエクスポート。                                                            |
| `src/error.rs`      | `SignalError` のエラー定義と `io::Error` への変換。                                         |
| `src/signal.rs`     | 持続的シグナルストリーム `Signal`、単発非同期待機、統一制御フロー `Control`。                         |
| `src/flag.rs`       | シャットダウンフラグ `ShutdownFlag`、リロードジェネレーション `ReloadFlag`、タスクガード `SignalWatch` とコールバック監視。 |
| `examples/watch.rs` | 模擬バックエンド上で統一制御フロー、リロードジェネレーションポーリング、シャットダウンフラグのデモを実行。                          |

## 使用とインターフェース

```rust
//! 確定的シミュレーションバックエンド上で統一サービスクontrolフローを実行：単一の [`Control`] ハンドルでリロードとシャットダウンイベントをディスパッチし、
//! [`ReloadFlag`] でスレッド間でリロードジェネレーションを追跡し、[`ShutdownFlag`] でシャットダウンシグナルを記録する。

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// ポーリングスレッドがリロードシグナルを待機するタイムアウト上限。
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // 2つのフラグはいずれも共有原子状態であり、ワークスレッドは独立カーソルでリロードジェネレーションをポーリングでき、実行器は引き続き
  // 監視ハンドルを保持する；スレッド起動前に初期ジェネレーションを読み取り、スレッドの遅い起動で初回リロードを見逃すことを防ぐ。
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // 単一の制御ハンドルで2種のシグナルを同時に処理：リロード受信時は実行継続、シャットダウン受信時は終了。
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // シグナル登録は最初の await 前に同期で完了し、リターン直後に到着したシグナルはバックエンドがキューに入れるため失われない。
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // シグナルを1つずつ注入し、2回の注入の間に実行器を駆動し、各配信が個別に観測されることを保証する。
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

デモは確定的シミュレーションバックエンド上で実行され、出力は `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` の形式となる。`polled` はポーリングスレッドが観測したジェネレーションであり、より長く待機してはじめて2回目のリロードが見えるため、`Some(1)` または `Some(2)` の可能性がある。

## インターフェース

### 持続的シグナルストリーム

`Signal<D>` は `open`、`open_supported`、`ctrl_c`、`shutdown`、`shutdown_all`、`reload`、`set`、`recv`、`close` を提供する。

- `open` はセットが空でなく、全シグナルが現在のバックエンドでサポートされることを厳密に検証し、違反時はそれぞれ `SignalError::EmptySet` または `SignalError::Unsupported` を返す。
- `open_supported` は要求セットとバックエンド能力の共通集合を求め、共通集合が空の場合は `SignalError::Unsupported` を返す；`shutdown` は `SignalSet::TERM`、`shutdown_all` は `SignalSet::SHUTDOWN`、`reload` は `SignalSet::RELOAD` に対応する。

### 単発非同期待機

`ctrl_c`、`wait`、`wait_any`、`shutdown`、`shutdown_all`、`reload` は単一の `await` 期間中ハンドルをアームし、リターンまたはキャンセル時に解放する。`wait_any` は入力セットを厳密に検証し、その他のユーティリティ関数は現在プラットフォームでサポートされる部分集合に自動フィルタリングする。

### 統一サービスクontrolフロー

`Control<D>` は1つのリロードセットと1つのシャットダウンセットを同一の監視ハンドルに統合する。

- `open` はデフォルトの組み合わせを使用：`SignalSet::SHUTDOWN` でシャットダウン、`SignalSet::RELOAD` でリロード。
- `with_set` はカスタム2セットを受け取る；和集合が空の場合は `SignalError::EmptySet` を返し、バックエンドがどちらもサポートしない場合は `SignalError::Unsupported` を返す。
- `set` は実際にアームされたシグナルセットを返す。
- `recv` は次のイベントを待機し、`ControlEvent::Reload` または `ControlEvent::Shutdown(SignalKind)` を返す。セットに交差がある場合、そのシグナルは `Reload` として処理されるため、カスタムセットは互いに交差しないよう保ち、さもないとシャットダウンシグナルがリロードに降格される。
- 同一ハンドルには同時に1つの `recv` のみ実行中であるべきであり、ドライバ契約では各ハンドルに1つのワーカーのみを登録する。
- `close` は監視ハンドルを解放する。

### スレッド間シャットダウンとリロードフラグ

`ShutdownFlag` は `new`、`hit`、`kind`、`set`、`set_kind`、`reset`、および現在の実行器にバインドする `watch`、`watch_ctrl_c`、`watch_shutdown`、`watch_shutdown_all` を提供する。

`ReloadFlag` は単調ジェネレーションカウンターであり、`new`、`epoch`、`trigger`、`changed`、`watch`、`watch_set` を提供する。`changed(&mut seen)` はジェネレーションが前進したときにカーソルを更新し `true` を返す；複数スレッドがそれぞれカーソルを保持すれば独立に同一のリロードを観測でき、2回のポーリングの間に到着した複数回のリロードは1回の観測に統合されるが、ジェネレーション値は失われない。

`watch_with`、`watch_ctrl_c_with`、`watch_shutdown_with`、`watch_shutdown_all_with`、`watch_reload_with`、`watch_control_with` は `SignalWatch` を返す。`watch_control_with` は `ControlEvent` ごとにコールバックし、`Control` を同期的に開いてからイベントごとに転送することと等価である。`SignalWatch` のデストラクション時にタスクを分離し監視を有効なまま保つことができ、`cancel`、`abort`、`is_finished` を呼び出して能動的に解除・状態照会もできる。

### エラー

`SignalError` は4種の状態を区別する：`Io` は下層システムエラーを透明に転送、`EmptySet` は空シグナルセット、`Unsupported` はバックエンドが要求シグナルをサポートしない、`NoRuntime` は現在のスレッドが `hio_exec` 実行コンテキストに入ってないことを示し、`From<SignalError> for io::Error` を実装する。
