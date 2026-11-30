[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Одноядерне ядро планування hio. Один потік операційної системи має виключне право на одне виконавче ядро ЦП; завдання, черга готовності, колесо часу та басейн блокування належать саме цьому потоку. Гарячий шлях планування не використовує блокувань і не видає атомарних інструкцій.

Воно надає верхнім шарам три речі: створення та будження завдань, будження за дедлайном і передачу блокуючих викликів позадерновим потокам. Події завершення подає драйвер на боці викликаючого, тому одне й те саме ядро працює і на реальному платформному драйвері, і на детермінованому тестовому бекенді, що живе виключно в пам'яті.

## Основні особливості

- Зсунутий лічильник посилань: 56-байтовий заголовок завдання у власному потоку користується звичайним лічильником; лише клонеровані між ядрами буджачі проходять віддалений лічильник, а локальне будження, клонування та звільнення — звичайні читання й записи.
- Завдання не утримують посилань: завдання, поведені через ядерний контекст, фіксують лише належний потік і номер контексту, що скорочує лічильник посилань при створенні та звільненні на один крок; інбокс звертається за номером лише тоді, коли талон повертається.
- Черга готовності без алікацій: 2 КБ фіксоване кільце постійно тримається в кеші першого рівня; окремо є слот останнього будження та інвазивний ланцюжок переповнення, що пере використовує поля заголовка завдання. Після спадання піку черга повертається до фіксованого зайняття.
- Планування за постійним часом: чотирирівневе колесо часу з 64-слотовою бітовою маскою займає загалом 4 КБ; наступний дедлайн визначається за один крок обертання маски та підрахунку хвостових нулів, порожні слоти пропущені повністю.
- Збирання вільної пам'яті: гачок збору з частотою 1 Гц просувається разом із циклом; таблиця слотів, буферний басейн або драйвер можуть скористатися цим для повернення вільної фізичної пам'яті, без потреби у спеціальному періодичному завданні.
- Лене стартування басейну блокувань: робочий потік створюється лише при першому блокуючому завданні; після виходу за термін простоювання потік завершується самостійно; на ядрах, де не використовувалося блокування, не залишаються потоки.
- Порядне закриття: виконавець спочатку закриває кореневий буджачий сигнал, потім скасовує активні завдання, очищує колесо часу, об'єднує робочі потоки і лише тоді звільняє драйвер; запізнілі будження просто влучають у вже закритий сигнал.

## Структура файлів

| Файл                    | Зміст                                                                                               |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Загальний опис пакету та експорт публічного інтерфейсу.                                             |
| `src/task.rs`           | Заголовок завдання, зсунутий лічильник посилань, кінцевий автомат та сирі дескриптори завдань.      |
| `src/waker.rs`          | Два шляхи будження, борановий буджачий та міжядерний інбокс талонів.                                |
| `src/queue.rs`          | Кільце готовності, ланцюжок переповнення, кооперативний бюджет та ядерний контекст.                 |
| `src/timer.rs`          | Колесо часу, примітиви сну та тайм-ауту, періодичне планування та гачки збору.                      |
| `src/blocking.rs`       | Басейн блокуючих потоків із створенням за потреби та виходом при простоюванні.                      |
| `src/exec.rs`           | Цикл виконавця, системний годинник та порядок закриття.                                             |
| `src/join.rs`           | Дескриптори очікування завдань та розширення результатів.                                           |
| `src/error.rs`          | Причини негараздів із завданнями.                                                                   |
| `examples/exec_loop.rs` | Повна демонстрація: поведення завдань, поступка, планування, блокування та прибирання при закритті. |

## Використання та інтерфейс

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

Повну демонстрацію див. у `examples/exec_loop.rs`; виконується на детермінованому тестовому бекенді.

## Інтерфейс

### Виконавець

`Executor<D, C = SystemClock>` поєднує один ядерний контекст і один драйвер.

- `new`, `with_driver_clock`, `with_clock`: конструювання за системним годинником, власним годинником драйвера або довільним годинником.
- `driver`, `ctx`, `local_wake`, `enter`: отримати драйвер, ядерний контекст, дескриптор циклічного будження або увійти в контекст.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: поведене завдання, відправка блокуючого closure та налаштування конфігурації басейну до його створення.
- `register_reclaim`, `unregister_reclaim`: додавання та видалення гачків збору з частотою 1 Гц.
- `block_on`: керує кореневим future. Кожне коло спочатку очищує міжядерні квитки, просуває колесо часу та такт звільнення, виконує один пропуск кооперативного бюджету; одноядерний швидкий шлях безпосередньо переходить до наступного кола, доки в локальній черзі, очікуваних квитках або розбудженнях кореня залишається робота, — блокування відбувається лише тоді, коли всі три порожні. Якщо таймерів немає й у драйвера `has_dirty_reclaim()` повертає `false`, передається `None` для необмеженого блокування; інакш — обмежене очікування до найближчого дедлайну. Перевірка порожньої локальної черги читає лише лічильник довжини, не скануючи кільце готовності. Повторний вхід усередині future, яким керує цей самий драйвер, спричиняє миттєву помилку.
- Реалізує `Clock` і `LocalSpawn`; руйнівник закриває сигнал, скасовує завдання, об'єднує робочі потоки та звільняє драйвер у фіксованому порядку.

`SystemClock` бере `Instant` за початок відліку; показники — монотонні наносекунди, виключаючи час сну системи.

### Ядерний контекст та завдання

`CoreContext` утримує чергу готовності, таблицю активних завдань, колесо часу, інбокс міжядерних талонів та басейн блокувань.

- `new`, `with_now_ns`: створення з нуля або за заданим показником.
- `enter`: увійти в контекст, доки охоронець не знищено; `spawn` — поведене завдання.
- `drive_budget`, `drive_until_idle`, `drain_remote`: виконати один кооперативний бюджет, рухатися до вільного стану або обробляти лише віддалені талони.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: просування та запит часової шкали.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` — черга готовності без алікацій; надає `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` та запит довжини; `drive_budget` повертає `DriveStat { polled, has_more }`. Фіксовану форму описують константи `L1_RING_CAP`, `LIFO_STREAK_MAX` та `COOP_BUDGET`.

`spawn_local` та `try_spawn_local` ведуть завдання в поточний увідений контекст; `yield_now` поступає один раз і передає повторне планування на FIFO-кінець. `RawTask` та `LocalWakeHandle` забезпечують планування, скасування, будження та очікування на рівні завдання; `TaskSched` — контракт планувальника, що несе завдання, `TaskHdr` — заголовок завдання фіксованого розміру 56 байт, `current_owner_id` повертає номер власника для поточного потоку.

`JoinHandle<T>` реалізує `Future<Output = io::Result<T>>` і надає `is_finished`, `cancel`, `detach` та `abort`. `JoinResultExt` додає до результату `exec_error`, `is_cancelled`, `is_panicked` та `unwrap_or_cancel`, щоб скасування та паніку можна було обробляти окремо.

### Планування часу

`TimerWheel` — чотирирівневе колесо часу з бітовою маскою; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` покривають встановлення, зняття, просування та запит; `TOTAL_SLOT`, `WHEEL_SPAN` та `NS_PER_TICK` описують фіксовану шкалу.

`sleep` та `sleep_until` повертають `Sleep` із вбудованим `TimerNode`, без алікації пам'яті; `timeout` та `timeout_at` повертають `Timeout<F>`, за виходом за час повідомляють `Elapsed`; `interval` повертає `Interval`, `tick` просуває за періодом і пропускає накопичені такти. `Deadline` приймає `Instant` або показник у наносекундах.

`register_reclaim`, `try_register_reclaim` та `unregister_reclaim` керують гачками збору з частотою 1 Гц в увіденому контексті, період — `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` звітує про кількість спрущених вузлів та виконаних гачків за один крок просування.

### Басейн блокувань

`BlockingPool` створює перший робочий потік лише при першому `spawn`; потік, що простояв понад `idle_timeout`, завершується самостійно.

- `new`, `with_wake`: створення без джерела циклічного будження або з ним.
- `spawn`: відправка closure та повернення `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: перегляд лічильників або закриття басейну.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: типове обмеження — `DEFAULT_MAX_THREAD`, типовий термін простоювання — `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` реалізує `Future<Output = io::Result<R>>` і надає `is_finished`, `cancel` та `abort`; знищення дескриптора скасовує завдання.
- `spawn_blocking` та `try_spawn_blocking`: відправка closure в поточний увідений контекст.

### Міжядерне будження та помилки

`WakeDrainQueue` — інбокс талонів на боці власного потоку; `set_remote_wake` встановлює джерело циклічного будження; `WakeReturn` — дескриптор виробника, що передається віддаленому потоку; `WakerRef` — борановий буджачий без інкремента лічильника.

Інбокс кожного ядерного контексту реєструється в шматкованому реєстрі за власним потоком і номером контексту; дескриптор виробника за номером дістається лише при поверненні талона завдання. Зняття з реєстру відбувається за закриття інбоксу; запізнілі талони відправник звільняє на місці.

`ExecError` розрізняє скасування завдання, паніку завдання, відсутність виконавця та вже закритий виконавець і може бути перетворений у `std::io::Error`.
