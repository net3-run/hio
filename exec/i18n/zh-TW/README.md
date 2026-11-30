[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio 的單核調度內核。一個作業系統執行緒獨佔一個執行核心，任務、就緒佇列、時間輪與阻塞池都歸該執行緒所有，調度熱路徑不加鎖，也不發原子指令。

它向上層提供三件事：建立並喚醒任務、依截止時間喚醒任務、把阻塞呼叫交給核外執行緒。完成事件由呼叫方的驅動送入，因此同一內核既能跑在真實平台驅動上，也能跑在純記憶體的確定性測試後端上。

## 核心特點

- 偏置引用計數：56 位元組任務頭在屬主執行緒使用普通計數，只有跨核心克隆的喚醒器才走遠端計數，本地喚醒、克隆與釋放都是普通讀寫。
- 任務不持引用：經核心上下文衍生的任務只記錄所屬執行緒與上下文編號，建立與釋放各少一次引用計數；收件箱要等到票據回流時才依編號查到。
- 零分配就緒佇列：2 KB 固定環常駐一級快取，另有一個最近喚醒槽和一條複用任務頭欄位的侵入式溢位鏈表，洪峰退去後佇列回到固定佔用。
- 常數時間排程：四級 64 槽位圖時間輪共佔 4 KB，下一個截止時間由位圖旋轉與尾零計數一次求出，空槽全部略過。
- 閒置記憶體回收：1 Hz 回收鉤子隨循環推進，槽表、緩衝池或驅動可藉此歸還閒置實體記憶體，無需專用排程任務。
- 懶啟動阻塞池：首個阻塞任務才建立工作執行緒，閒置逾時後執行緒自行退出，未使用阻塞能力的核心不殘留執行緒。
- 有序關閉：執行器先關閉根喚醒，再取消活動任務、清空時間輪、匯合工作執行緒，最後才釋放驅動，遲到的喚醒只會命中已關閉的訊號。

## 檔案配置

| 檔案                    | 內容                                               |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | 套件層概述與公開介面匯出。                         |
| `src/task.rs`           | 任務頭、偏置引用計數、狀態機與原始任務句柄。       |
| `src/waker.rs`          | 雙路徑喚醒表、借用喚醒器與跨核心票據收件箱。       |
| `src/queue.rs`          | 就緒環、溢位鏈表、協作預算與核心上下文。           |
| `src/timer.rs`          | 時間輪、睡眠與逾時原始語、週期排程與回收鉤子。     |
| `src/blocking.rs`       | 按需建立、閒置退出的阻塞執行緒池。                 |
| `src/exec.rs`           | 執行器循環、系統時鐘與關閉順序。                   |
| `src/join.rs`           | 任務串接句柄與結果擴充。                           |
| `src/error.rs`          | 任務失敗原因。                                     |
| `examples/exec_loop.rs` | 完整示範：衍生任務、讓出、排程、阻塞與關閉時清理。 |

## 使用與介面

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

完整示範見 `examples/exec_loop.rs`，在確定性測試後端上執行。

## 介面

### 執行器

`Executor<D, C = SystemClock>` 將一個核心上下文與一個驅動綁定在一起。

- `new`、`with_driver_clock`、`with_clock`：分別以系統時鐘、驅動自身時鐘或任意時鐘建構。
- `driver`、`ctx`、`local_wake`、`enter`：取回驅動、核心上下文、循環喚醒句柄，或進入上下文。
- `spawn`、`spawn_blocking`、`set_blocking_cfg`：衍生任務、提交阻塞閉包、在池建立前設定其配置。
- `register_reclaim`、`unregister_reclaim`：新增與移除 1 Hz 回收鉤子。
- `block_on`：驅動根 future。每輪先清空跨核票據，推進時間輪與回收節拍，執行一輪協作預算；單核快速路徑在本地佇列、待處理票據或根喚醒仍有工作時直接進入下一輪，只有三者皆空才等待。無定時且驅動 `has_dirty_reclaim()` 為假時傳入 `None` 無限阻塞，否則按最近截止時間有界等待。本地空佇列判斷只讀長度計數，不掃描就緒環。在自身驅動的 future 內重入會直接報錯。
- 實作 `Clock` 與 `LocalSpawn`；解構依固定順序關閉訊號、取消任務、匯合工作執行緒並釋放驅動。

`SystemClock` 以 `Instant` 為原點，讀數為單調奈秒，排除了系統休眠時間。

### 核心上下文與任務

`CoreContext` 持有就緒佇列、活動任務表、時間輪、跨核心票據收件箱與阻塞池。

- `new`、`with_now_ns`：從零或給定讀數建立。
- `enter`：進入上下文直到衛護解構；`spawn` 衍生任務。
- `drive_budget`、`drive_until_idle`、`drain_remote`：執行一輪協作預算、跑到閒置，或只處理遠端票據。
- `advance_time`、`now_ns`、`next_deadline_ns`、`next_wakeup_ns`、`set_clock_anchor`：推進與查詢時間軸。
- `register_reclaim`、`unregister_reclaim`、`set_remote_wake`、`set_blocking_cfg`、`spawn_blocking`、`blocking_worker_cnt`、`has_blocking_pool`、`has_active`、`ready`、`wake_sink`、`shutdown_active`。

`ReadyQueue` 是零分配就緒佇列，提供 `push_fifo`、`push_lifo`、`pop_fifo`、`pop`、`clear` 與長度查詢；`drive_budget` 返回 `DriveStat { polled, has_more }`。固定形狀由常數 `L1_RING_CAP`、`LIFO_STREAK_MAX` 與 `COOP_BUDGET` 描述。

`spawn_local` 與 `try_spawn_local` 向當前進入的上下文衍生任務，`yield_now` 讓出一次並把重排交給 FIFO 端。`RawTask` 與 `LocalWakeHandle` 提供任務層級調度、取消、喚醒與串接；`TaskSched` 是任務攜帶的排程器合約，`TaskHdr` 是固定 56 位元組的任務頭，`current_owner_id` 返回目前執行緒的屬主編號。

`JoinHandle<T>` 實作 `Future<Output = io::Result<T>>`，提供 `is_finished`、`cancel`、`detach` 與 `abort`。`JoinResultExt` 在結果上提供 `exec_error`、`is_cancelled`、`is_panicked` 與 `unwrap_or_cancel`，讓取消與恐慌可區分處理。

### 排程

`TimerWheel` 是四級位圖時間輪，`new`、`arm`、`disarm`、`advance_into`、`clear`、`next_expiration`、`next_deadline_ns` 涵蓋掛載、撤銷、推進與查詢；`TOTAL_SLOT`、`WHEEL_SPAN` 與 `NS_PER_TICK` 描述其固定刻度。

`sleep` 與 `sleep_until` 返回內嵌 `TimerNode` 的 `Sleep`，不分配記憶體；`timeout` 與 `timeout_at` 返回 `Timeout<F>`，逾時回報 `Elapsed`；`interval` 返回 `Interval`，`tick` 依週期推進並跳過積壓的節拍。`Deadline` 接受 `Instant` 或奈秒讀數。

`register_reclaim`、`try_register_reclaim` 與 `unregister_reclaim` 管理進入上下文的 1 Hz 回收鉤子，週期為 `RECLAIM_INTERVAL_NS`；`TimerStat { fired, reclaimed }` 回報一次推進中觸發的節點數與執行的鉤子數。

### 阻塞池

`BlockingPool` 在首次 `spawn` 時才建立第一個工作執行緒，閒置超過 `idle_timeout` 的執行緒自行退出。

- `new`、`with_wake`：不帶或附帶循環喚醒源建立。
- `spawn`：提交閉包並返回 `BlockingHandle<R>`。
- `worker_cnt`、`idle_cnt`、`pending_cnt`、`shutdown`：觀察計數或關閉池。
- `BlockingCfg { max_thread, idle_timeout, stack_size }`：預設上限 `DEFAULT_MAX_THREAD`，預設閒置 `DEFAULT_IDLE_TIMEOUT`。
- `BlockingHandle` 實作 `Future<Output = io::Result<R>>`，提供 `is_finished`、`cancel` 與 `abort`，丟棄句柄即取消任務。
- `spawn_blocking` 與 `try_spawn_blocking`：向當前進入的上下文提交閉包。

### 跨核心喚醒與錯誤

`WakeDrainQueue` 是屬主執行緒側的票據收件箱，`set_remote_wake` 安裝循環喚醒源；`WakeReturn` 是交給遠端執行緒的生產者句柄；`WakerRef` 是借用且不增加計數的喚醒器。

每個核心上下文的收件箱以屬主執行緒與上下文編號登記在分片註冊表裡，任務回流票據時才依編號取生產者句柄。收件箱關閉時才註銷，遲到的票據由發送方就地釋放。

`ExecError` 區分任務取消、任務恐慌、缺少執行器與執行器已關閉，並可轉換為 `std::io::Error`。
