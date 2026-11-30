[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio の単核スケジューリングカーネル。1 つの OS スレッドが 1 つの実行コアを専有し、タスク・レディキュー・タイムホイール・ブロッキングプールはすべてそのスレッドに帰属する。スケジューリングのホットパスではロックもアトミック命令も使用しない。

上層に三つの機能を j 提供する：タスクの生成とウェイク、締切時刻でのタスクウェイク、ブロッキング呼び出しのカーネル外スレッドへの委譲。完了イベントは呼び出し側のドライバが投入するため、同一カーネルは実プラットフォームのドライバ上でも、純メモリベースのデターミニスティックなテストバックエンド上でも動作する。

## 主な特徴

- バイアス付き参照カウント：56 バイトのタスクヘッダは属主スレッドでは通常のカウントを使用し、クロスカーネルクローンしたウェーカーのみがリモートカウントを経由する。ローカルウェイク・クローン・解放はいずれも通常の読み書きである。
- タスクは参照を保持しない：カーネルコンテキスト経由で派生したタスクは属するスレッドとコンテキスト番号のみを記録し、生成と解放でそれぞれ参照カウントが 1 回減る。インボックスはチケットが還流した際に初めて番号で引き当てられる。
- ゼロアロケーションのレディキュー：2 KB の固定リングは L1 キャッシュに常駐し、加えて最近ウェイクスロット 1 本と、タスクヘッダのフィールドを再利用する侵入型オーバーフロウリストを持つ。トラフィックのピークが過ぎるとキューは固定占用に戻る。
- 定時間タイマー：4 レベル 64 スロットビットマップのタイムホイールは合計 4 KB を占め、次の締切はビットマップのシフトとトリリングゼロカウントで一度に算出され、空スロットはすべてスキップされる。
- 空きメモリ回収：1 Hz のリクルームフックはループの進捗に伴い発動し、スロットテーブル・バッファプール・ドライバはこれを機に空き物理メモリを返却できる。専用のタイマータスクは不要である。
- レイジー起動のブロッキングプール：最初のブロッキングタスクの時にのみワーカースレッドを作成し、アイドルタイムアウト後にスレッドは自ら終了する。ブロッキング機能を使用していないカーネルにはスレッドが残らない。
- 順序付きシャットダウン：エグゼキュータはまずルートウェイクを閉じ、次にアクティブタスクをキャンセルし、タイムホイールをクリアし、ワーカースレッドをジョインし、最後にドライバを解放する。遅れて到着したウェイクは既に閉じたシグナルにのみヒットする。

## ファイル構成

| ファイル                | 内容                                                                                           |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | パッケージレベルの概要と公開インターフェースのエクスポート。                                   |
| `src/task.rs`           | タスクヘッダ、バイアス付き参照カウント、状態機械、および生タスクハンドル。                     |
| `src/waker.rs`          | デュアルパスウェイクテーブル、借用ウェーカー、およびクロスカーネルチケットインボックス。       |
| `src/queue.rs`          | レディリング、オーバーフロウリスト、協調バジェット、およびカーネルコンテキスト。               |
| `src/timer.rs`          | タイムホイール、スリープ・タイムアウトのプリミティブ、周期タイマー、およびリクルームフック。   |
| `src/blocking.rs`       | 必要時に作成し、アイドルで終了するブロッキングスレッドプール。                                 |
| `src/exec.rs`           | エグゼキュータループ、システムクロック、およびシャットダウン順序。                             |
| `src/join.rs`           | タスクジョインハンドルと結果の拡張。                                                           |
| `src/error.rs`          | タスク失敗の原因。                                                                             |
| `examples/exec_loop.rs` | 完全なデモ：タスク派生、譲出、タイマー、ブロッキング、およびシャットダウン時のクリーンアップ。 |

## 使用とインターフェース

```rust
//! Drives one `Executor` on the deterministic mock backend: spawns tasks,
//! yields cooperatively, waits on a sleep, an interval and a timeout, offloads
//! a blocking closure, arms the 1 Hz reclaim hook and shows that a background
//! task is cancelled when the executor drops.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Counts the reclaim ticks it receives.
struct TickHook {
  /// Number of offered ticks.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sets a flag when the future holding it is dropped.
struct DropProbe {
  /// Flag shared with the main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Values collected by the demonstration.
struct Summary {
  /// Output of a spawned task, read through `JoinResultExt`.
  joined: u32,
  /// Output of a task spawned through the free entry point.
  nested: u32,
  /// Output of the offloaded blocking closure.
  offloaded: u32,
  /// Reclaim ticks received while the root future slept.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // A spawned task yields three times before it produces a value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // The free entry point targets the context entered on this thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // A blocking closure runs off core and reports back through the loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // One tick per period, served by the same 4 KB wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // The inner sleep outlives the deadline, so the race expires first.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A cancelled task reports the cancellation instead of a value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // The 1 Hz hook fires once the simulated clock passes one interval.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A background task stays parked here; dropping the executor cancels it.
    // The probe is captured by the future, so an unpolled task still drops it.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

完全なデモは `examples/exec_loop.rs` を参照。デターミニスティックなテストバックエンド上で実行される。

## インターフェース

### エグゼキュータ

`Executor<D, C = SystemClock>` は 1 つのカーネルコンテキストと 1 つのドライバをバインドする。

- `new`、`with_driver_clock`、`with_clock`：それぞれシステムクロック、ドライバ自身のクロック、または任意のクロックで構築。
- `driver`、`ctx`、`local_wake`、`enter`：ドライバ・カーネルコンテキスト・ループウェイクハンドルを取得するか、コンテキストに入る。
- `spawn`、`spawn_blocking`、`set_blocking_cfg`：タスクを派生、ブロッキングクロージャを提出、プール作成前にその設定を行う。
- `register_reclaim`、`unregister_reclaim`：1 Hz リクルームフックの追加・削除。
- `block_on`：根本の future を駆動する。各ラウンドではまずコア間チケットをクリアし、タイムホイールと回収ビートを推進した上で、協調スケジューリングのバジェットを 1 回実行する。シングルコアのファストパスでは、ローカルキュー、処理待ちチケット、根本ウェイクアップのいずれかに未処理ワークが残っていれば次ラウンドへ直接移行し、三者すべてが空の場合のみウェイトする。タイマーが存在せず、かつ駆動側の `has_dirty_reclaim()` が偽の場合には `None` を渡して無期限にブロックし、それ以外は最も近い締切に基づいて有界ウェイトを行う。ローカルキューの空判定は長さカウンタのみを読み取り、レディリングをスキャンしない。自身で駆動中の future 内で再入した場合、即座にエラーが発生する。
- `Clock` と `LocalSpawn` を実装。デストロイは固定順序でシグナルを閉じ、タスクをキャンセルし、ワーカースレッドをジョインし、ドライバを解放する。

`SystemClock` は `Instant` を原点とし、読み取り値は単調ナノ秒で、システムスリープ時間は除外される。

### カーネルコンテキストとタスク

`CoreContext` はレディキュー、アクティブタスクテーブル、タイムホイール、クロスカーネルチケットインボックス、およびブロッキングプールを保持する。

- `new`、`with_now_ns`：ゼロまたは与えられた読み取り値から作成。
- `enter`：ガードのデストロイまでコンテキストにいる；`spawn` でタスクを派生。
- `drive_budget`、`drive_until_idle`、`drain_remote`：協調バジェットを 1 回実行、アイドルまで実行、またはリモートチケットのみ処理。
- `advance_time`、`now_ns`、`next_deadline_ns`、`next_wakeup_ns`、`set_clock_anchor`：タイムラインの進捗とクエリ。
- `register_reclaim`、`unregister_reclaim`、`set_remote_wake`、`set_blocking_cfg`、`spawn_blocking`、`blocking_worker_cnt`、`has_blocking_pool`、`has_active`、`ready`、`wake_sink`、`shutdown_active`。

`ReadyQueue` はゼロアロケーションのレディキューで、`push_fifo`、`push_lifo`、`pop_fifo`、`pop`、`clear` と長さクエリを提供する；`drive_budget` は `DriveStat { polled, has_more }` を返す。固定形状は定数 `L1_RING_CAP`、`LIFO_STREAK_MAX`、`COOP_BUDGET` で記述される。

`spawn_local` と `try_spawn_local` は現在エンターしているコンテキストにタスクを派生し、`yield_now` は 1 回譲出して再スケジューリングを FIFO 側に委譲する。`RawTask` と `LocalWakeHandle` はタスクレベルのスケジューリング・キャンセル・ウェイク・ジョインを提供する；`TaskSched` はタスクが保持するスケジューラ契約、`TaskHdr` は固定 56 バイトのタスクヘッダ、`current_owner_id` は現在のスレッドの属主 ID を返す。

`JoinHandle<T>` は `Future<Output = io::Result<T>>` を実装し、`is_finished`、`cancel`、`detach`、`abort` を提供する。`JoinResultExt` は結果に対して `exec_error`、`is_cancelled`、`is_panicked`、`unwrap_or_cancel` を提供し、キャンセルとパニックを区別して処理できる。

### タイマー

`TimerWheel` は 4 レベルビットマップタイムホイールで、`new`、`arm`、`disarm`、`advance_into`、`clear`、`next_expiration`、`next_deadline_ns` がマウント・解除・進捗・クエリをカバーする；`TOTAL_SLOT`、`WHEEL_SPAN`、`NS_PER_TICK` がその固定スケールを記述する。

`sleep` と `sleep_until` は `TimerNode` を埋め込んだ `Sleep` を返し、メモリをアロケーションしない；`timeout` と `timeout_at` は `Timeout<F>` を返し、タイムアウト時は `Elapsed` を報告する；`interval` は `Interval` を返し、`tick` は周期に進み、蓄積したビートをスキップする。`Deadline` は `Instant` またはナノ秒読み取り値を受け取る。

`register_reclaim`、`try_register_reclaim`、`unregister_reclaim` はコンテキストに入れた 1 Hz リクルームフックを管理し、周期は `RECLAIM_INTERVAL_NS`；`TimerStat { fired, reclaimed }` は 1 回のアドバンスで発火したノード数と実行されたフック数を報告する。

### ブロッキングプール

`BlockingPool` は初めて `spawn` が呼ばれた際に初めてワーカースレッドを作成し、`idle_timeout` を超えたアイドルのスレッドは自ら終了する。

- `new`、`with_wake`：ループウェイクソースなしまたは付きで作成。
- `spawn`：クロージャを提出し `BlockingHandle<R>` を返す。
- `worker_cnt`、`idle_cnt`、`pending_cnt`、`shutdown`：カウントの観察またはプールの閉鎖。
- `BlockingCfg { max_thread, idle_timeout, stack_size }`：デフォルト上限 `DEFAULT_MAX_THREAD`、デフォルトアイドル `DEFAULT_IDLE_TIMEOUT`。
- `BlockingHandle` は `Future<Output = io::Result<R>>` を実装し、`is_finished`、`cancel`、`abort` を提供。ハンドルを破棄するとタスクがキャンセルされる。
- `spawn_blocking` と `try_spawn_blocking`：現在エンターしているコンテキストにクロージャを提出。

### クロスカーネルウェイクとエラー

`WakeDrainQueue` は属主スレッド側のチケットインボックスで、`set_remote_wake` がループウェイクソースをインストールする；`WakeReturn` はリモートスレッドに渡すプロデューサーハンドル；`WakerRef` は借用でありカウントを増加しないウェーカー。

各カーネルコンテキストのインボックスは属主スレッドとコンテキスト番号でシャードレジストリに登録され、タスクがチケットを還流させた際に番号でプロデューサーハンドルを取得する。インボックスが閉じた際にのみ登録解除され、遅れて届いたチケットは送信側でその場で解放される。

`ExecError` はタスクキャンセル・タスクパニック・エグゼキュータ不在・エグゼキュータ閉鎖を区別し、`std::io::Error` への変換が可能。
