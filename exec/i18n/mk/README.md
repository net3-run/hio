[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Еднојадрен распоредувачки јадро на hio. Една операциона нишка исклучиво го зазема еден извршување чип; задачи, редни за спрестеност, временски крци и пулови за блокирање се припаѓаат на таа нишка. Топлиот пат на распоредување е без заклучување и не издава атомски наредби.

На горниот слој ги дава следниве три работи: креирање и разбуди на задачи, разбуди на задачи според крајниот рок, и делегирање на блокачки повици на нишки надвор од јадрото. Настаните за завршување се внесуваат од водачот на повикувачот, па истото јадро може да работи и на вистински платформа водач и на чист мемориски детерминистички тестен бекенд.

## Особини на јадрото

- Приклонета референтна бројка: заглавието од 56 бајта на задачата коред обичен брояч во сопствената нишка; само крението разбудувачи што се копираат меѓу јадра одат преку далечниот брояч. Локалното разбуди, копирањето и ослободувањето се обични читања и записувања.
- Задаците не држат референци: задаците изведени преку контекстот на јадрото само ги бележат сопствената нишка и бројот на контекст, со што се заштедува по една референтна бројка при креирање и при ослободување; прифатната кутија го бараето по број само кога билетот се повратува.
- Ред за спрестеност со нула алокација: фиксен прстен од 2 KB стојит постојано во првиот ниво на кеш, плус една последна разбудена слота и интрузивен преливен ланец што ги реутилизира полињата од заглавието на задачата. Кога пикот опадне, редот се враќа на фиксна зафаќеност.
- Константно време за временување: четиринаивен битмап временски крч од 64 слота зафаќа вкупно 4 KB; следниот краен рок се пресметува наеднаш со ротација на битмапот и бројач на завршни нули, празните слоти се прескокнуваат сите.
- Повраќање на слободна меморија: врато за повраќање од 1 Hz напредува со циклусот; табелата на слотови, пулот на бафери или водачот може преку тоа да ја вратат слободната физичка меморија, без посветен временски задаток.
- Лени старт на пул за блокирање: работните нишки се креираат само при првата блокачка задача; по истекот на лаженоста, нишките сами излегуваат. Јадрата што не користат блокирање немаат преостанати нишки.
- Подредено затворање: извршувачот прво го затвора кореното разбуди, потоа ги поништува активните задачи, го чисти временскиот крч, ги спојува работните нишки, и на крајот го ослободува водачот. Каснетите разбуди само ќе погодат веќе затворен сигнал.

## Распоред на фајлови

| Фајл                    | Содржина                                                                                           |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Преглед на ниво пакет и експорти на јавен интерфејс.                                               |
| `src/task.rs`           | Заглавие на задача, приклонета референтна бројка, машина на состојби и сурова рачка на задача.     |
| `src/waker.rs`          | Табела за разбуди со два патека, позајмен разбудувач и меѓујадрена прифатна кутија за билети.      |
| `src/queue.rs`          | Ред за спрестеност, преливен ланец, кооперативен буџет и контекст на јадро.                        |
| `src/timer.rs`          | Временски крч, преливки и надвременски притиски, периодично временување и врато за повраќање.      |
| `src/blocking.rs`       | Пул за блокачки нишки со креирање по барање и излегување по лаженост.                              |
| `src/exec.rs`           | Циклус на извршувач, системски часовник и редослед на затворање.                                   |
| `src/join.rs`           | Рачка за спојување на задача и проширувања на резултат.                                            |
| `src/error.rs`          | Причини за неуспех на задача.                                                                      |
| `examples/exec_loop.rs` | Целосен приказ: изведување на задачи, отстапување, временување, блокирање и чистење при затворање. |

## Користење и интерфејс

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

Целосен приказ во `examples/exec_loop.rs`, извршуван на детерминистички тестен бекенд.

## Интерфејс

### Извршувач

`Executor<D, C = SystemClock>` го врзува еден контекст на јадро со еден водач.

- `new`, `with_driver_clock`, `with_clock`: се конструираат со системски часовник, сопствениот часовник на водачот или произволен часовник.
- `driver`, `ctx`, `local_wake`, `enter`: го вратуваат водачот, контекстот на јадро, рачката за циклична разбуда, или влегуваат во контекстот.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: изведување на задачи, подавање блокачки затворени функции, поставување на конфигурацијата пред креирање на пулот.
- `register_reclaim`, `unregister_reclaim`: додавање и отстранување на врати за повраќање од 1 Hz.
- `block_on`: го придвижува кореното future. Секоја рунда прво ги чисти прекујадерните билети, го придвижува времjenото колце и тактот на ослободување, извршува една рунда кооперативен буџет; еднојадрениот брз пат оди директно кон следната рунда кога локалната редица, очекуваните билети или кореното будеење сè уште имаат работа, чека само кога трите се празни. Кога нема тајмери и драјверот `has_dirty_reclaim()` е лажен, се поминува `None` за бесконечно блокирање, во спротивно ограничено чекање според најблискиот краен рок. Проверката за празна локална редица чита само бројач на должина, не скенира готови прстен. Реентерабилност во future што самиот го придвижува директно резултира со грешка.
- Ги спроведува `Clock` и `LocalSpawn`; деструкторот ги затвора сигналите, ги поништува задачите, ги спојува работните нишки и го ослободува водачот во фиксен редослед.

`SystemClock` коред `Instant` за почеток, читањата се монотони наносекунди, исклучувајќи ги времената на системски сон.

### Контекст на јадро и задачи

`CoreContext` го држи редот за спрестеност, табелата на активни задачи, временскиот крч, меѓујадрената прифатна кутија за билети и пулот за блокирање.

- `new`, `with_now_ns`: се креира од нула или од дадено читање.
- `enter`: влегување во контекстот сè до деструкција на чуварот; `spawn` изведува задача.
- `drive_budget`, `drive_until_idle`, `drain_remote`: извршување на еден кооперативен буџет, работи до слобода, или само обработува далечни билети.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: напредување и претрага на временската линија.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` е ред за спрестеност со нула алокација, нуди `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` и претрага на должина; `drive_budget` вратува `DriveStat { polled, has_more }`. Фиксната форма е опишана со константите `L1_RING_CAP`, `LIFO_STREAK_MAX` и `COOP_BUDGET`.

`spawn_local` и `try_spawn_local` изведуваат задачи во текувиот влезен контекст, `yield_now` отстапува еднаш и го предава преуредувањето на FIFO крајот. `RawTask` и `LocalWakeHandle` нудат распоредување, поништување, разбуди и спојување на ниво задача; `TaskSched` е споразум за распоредувач што го носи задачата, `TaskHdr` е фиксно заглавие од 56 бајта, `current_owner_id` го вратува бројот на сопственикот на текувата нишка.

`JoinHandle<T>` го спроведува `Future<Output = io::Result<T>>`, нуди `is_finished`, `cancel`, `detach` и `abort`. `JoinResultExt` на резултатот нуди `exec_error`, `is_cancelled`, `is_panicked` и `unwrap_or_cancel`, овозможувајќи раздвојка меѓу поништување и паника.

### Временување

`TimerWheel` е четиринаивен битмап временски крч; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` го покриваат монтирањето, повлекувањето, напредувањето и претрагата; `TOTAL_SLOT`, `WHEEL_SPAN` и `NS_PER_TICK` го опишуваат неговото фиксно отмерување.

`sleep` и `sleep_until` вратуваат `Sleep` со вграден `TimerNode`, без мемориска алокација; `timeout` и `timeout_at` вратуваат `Timeout<F>`, надвременувањето известува `Elapsed`; `interval` вратува `Interval`, `tick` напредува по период и ги прескокнува натрупаните тактови. `Deadline` прифаќа `Instant` или наносекундно читање.

`register_reclaim`, `try_register_reclaim` и `unregister_reclaim` го управуваат вратото за повраќање од 1 Hz за влезниот контекст, периодот е `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` известува за бројот на тргнати јазли и извршени врати во еден чекор.

### Пул за блокирање

`BlockingPool` го креира првиот работен нишка само при првото `spawn`; нишки со лаженост подолга од `idle_timeout` сами излегуваат.

- `new`, `with_wake`: се креираат со или без цикличен извор за разбуди.
- `spawn`: подава затворена функција и вратува `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: набљудување на броеви или затворање на пулот.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: подразбиран врв `DEFAULT_MAX_THREAD`, подразбирана лаженост `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` го спроведува `Future<Output = io::Result<R>>`, нуди `is_finished`, `cancel` и `abort`; фрлање на рачката ја поништува задачата.
- `spawn_blocking` и `try_spawn_blocking`: подаваат затворена функција во текувиот влезен контекст.

### Меѓујадрени разбуди и грешки

`WakeDrainQueue` е прифатна кутија за билети на страна на сопствената нишка; `set_remote_wake` монтира цикличен извор за разбуди; `WakeReturn` е производителна рачка што се предава на далечната нишка; `WakerRef` е позајмен разбудувач што не ја зголемува бројката.

Прифатната кутија на секој контекст на јадро е регистрирана во шаревиот регистар со нишка на сопственик и број на контекст; кога билетот на задачата се повратува, по број се зема производителната рачка. Кутијата се дерегистрира само при затворање; каснетите билети се ослободуваат на местото од страна на испраќачот.

`ExecError` ги разликува поништување на задача, паника на задача, непостоење на извршувач и веќе затворен извршувач, и може да се конвертира во `std::io::Error`.
