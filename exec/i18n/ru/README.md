[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Одноядерное ядро планирования hio. Один поток ОС эксклюзивно владеет ядром выполнения: задачи, очередь готовности, колесо времени и блокирующий пул принадлежат этому потоку; жаркий путь планирования свободен от блокировок и атомарных инструкций.

Оно предоставляет верхним слоям три возможности: создание и пробуждение задач, пробуждение задач по дедлайну, передача блокирующих вызовов в потоки вне ядра. События завершения поступают от драйвера вызывающей стороны, поэтому одно и то же ядро может работать как на реальном платформенном драйвере, так и на детерминированном тестовом бэкенде в чистой памяти.

## Основные особенности

- Смещённый счётчик ссылок: 56-байтовый заголовок задачи в потоке-владельце использует обычный счётчик; только межъядерный клон пробудителя использует удалённый счётчик. Локальное пробуждение, клонирование и освобождение выполняются обычными чтениями и записями.
- Задачи не удерживают ссылки: задача, порождённая через контекст ядра, фиксирует только поток-владельца и номер контекста — на создание и освобождение тратится на один шаг счёта ссылок меньше; почтовый ящик находит задачу по номеру лишь при возврате билета.
- Очередь готовности без аллокаций: фиксированное кольцо 2 КБ постоянно resides в L1-кэше; также есть слот последнего пробуждения и инвазивный переполняющий список, переиспользующий поля заголовка задачи. После спака нагрузки очередь возвращается к фиксированному объёму.
- Постойное время таймера: четырёхуровневое колесо времени из 64-слотовых битовых масок занимает в сумме 4 КБ; следующий дедлайн вычисляется за один проход — вращением битовой маски и подсчётом хвостовых нулей, пустые слоты пропускаются целиком.
- Освобождение свободной памяти: хук освобождения с частотой 1 Гц продвигается вместе с циклом; таблица слотов, пул буферов или драйвер могут использовать его для возврата свободной физической памяти — без отдельного периодического задания.
- Ленивый запуск блокирующего пула: первый рабочий поток создаётся лишь при появлении первой блокирующей задачи; по истечении таймаута простоя поток завершается сам; ядра, не использующие блокирующие возможности, не оставляют потоков.
- Упорядоченное завершение: исполнитель сначала закрывает корневой пробуждающий сигнал, затем отменяет активные задачи, очищает колесо времени, соединяет рабочие потоки и только потом освобождает драйвер; опоздавшие пробуждения попадают лишь на уже закрытый сигнал.

## Структура файлов

| Файл                    | Содержание                                                                                    |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Пакетный обзор и экспорт публичного API.                                                      |
| `src/task.rs`           | Заголовок задачи, смещённый счётчик ссылок, автомат состояний и сырой дескриптор задачи.      |
| `src/waker.rs`          | Таблица пробуждений с двумя путями, заимствованный пробудитель и межъядерный почтовый ящик.   |
| `src/queue.rs`          | Кольцо готовности, переполняющий список, бюджет кооперации и контекст ядра.                   |
| `src/timer.rs`          | Колесо времени, примитивы сна и таймаута, периодическое планирование и хук освобождения.      |
| `src/blocking.rs`       | Пул блокирующих потоков: создание по требованию, выход при простое.                           |
| `src/exec.rs`           | Цикл исполнителя, системные часы и порядок завершения.                                        |
| `src/join.rs`           | Дескриптор подключения задачи и расширения результата.                                        |
| `src/error.rs`          | Причины отказа задачи.                                                                        |
| `examples/exec_loop.rs` | Полная демонстрация: порождение задач, уступка, таймеры, блокировка и очистка при завершении. |

## Использование и интерфейс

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

Полная демонстрация — в `examples/exec_loop.rs`, работающем на детерминированном тестовом бэкенде.

## Интерфейс

### Исполнитель

`Executor<D, C = SystemClock>` связывает контекст ядра с драйвером.

- `new`, `with_driver_clock`, `with_clock`: построение с системными часами, часами самого драйвера или произвольными часами.
- `driver`, `ctx`, `local_wake`, `enter`: возврат драйвера, контекста ядра, дескриптора пробуждения цикла или вход в контекст.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: порождение задачи, передача блокирующего замыкания, установка конфигурации до создания пула.
- `register_reclaim`, `unregister_reclaim`: добавление и удаление хука освобождения с частотой 1 Гц.
- `block_on`: управляет корневой future. Каждый цикл начинается с очистки межъядерных билетов, затем продвигаются колесо времени и такт освобождения памяти, выполняется один такт кооперативного бюджета; однопоточный быстрый путь сразу переходит к следующему циклу, если в локальной очереди, ожидающих билетах или пробуждении корня оста
- Реализует `Clock` и `LocalSpawn`; деструктор в фиксированном порядке закрывает сигналы, отменяет задачи, соединяет рабочие потоки и освобождает драйвер.

`SystemClock` использует `Instant` как отправную точку; показания — монотонные наносекунды, не учитывающие время системной гибернации.

### Контекст ядра и задачи

`CoreContext` содержит очередь готовности, таблицу активных задач, колесо времени, межъядерный почтовый ящик и блокирующий пул.

- `new`, `with_now_ns`: создание с нуля или с заданным показанием.
- `enter`: вход в контекст до деструкции сторожа; `spawn` — порождение задачи.
- `drive_budget`, `drive_until_idle`, `drain_remote`: выполнение такта кооперативного бюджета, выполнение до простоя или обработка только удалённых билетов.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: продвижение и запрос временной шкалы.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` — очередь готовности без аллокаций, предоставляющая `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` и запрос длины; `drive_budget` возвращает `DriveStat { polled, has_more }`. Фиксированная форма описывается константами `L1_RING_CAP`, `LIFO_STREAK_MAX` и `COOP_BUDGET`.

`spawn_local` и `try_spawn_local` порождают задачи в текущий активный контекст; `yield_now` уступает один раз и передаёт перестановку в FIFO-конец. `RawTask` и `LocalWakeHandle` обеспечивают планирование, отмену, пробуждение и подключение на уровне задач; `TaskSched` — контракт планировщика, переносимый задачей; `TaskHdr` — фиксированный 56-байтовый заголовок задачи; `current_owner_id` возвращает идентификатор владельца текущего потока.

`JoinHandle<T>` реализует `Future<Output = io::Result<T>>`, предоставляя `is_finished`, `cancel`, `detach` и `abort`. `JoinResultExt` для результата предоставляет `exec_error`, `is_cancelled`, `is_panicked` и `unwrap_or_cancel`, позволяя различать отмену и панику.

### Таймеры

`TimerWheel` — четырёхуровневое колесо времени на битовых масках; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` покрывают установку, снятие, продвижение и запрос; `TOTAL_SLOT`, `WHEEL_SPAN` и `NS_PER_TICK` описывают его фиксированную шкалу.

`sleep` и `sleep_until` возвращают `Sleep` со встроенным `TimerNode`, без выделения памяти; `timeout` и `timeout_at` возвращают `Timeout<F>`, по истечении сообщают `Elapsed`; `interval` возвращает `Interval`, `tick` продвигается по циклу, пропуская накопившиеся такты. `Deadline` принимает `Instant` или показания в наносекундах.

`register_reclaim`, `try_register_reclaim` и `unregister_reclaim` управляют хуком освобождения с частотой 1 Гц в контексте; период — `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` сообщает число сработавших узлов и выполненных хуков за одно продвижение.

### Блокирующий пул

`BlockingPool` создаёт первый рабочий поток лишь при первом `spawn`; поток, простаивающий дольше `idle_timeout`, завершается сам.

- `new`, `with_wake`: создание без или с источником пробуждения цикла.
- `spawn`: передача замыкания, возврат `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: наблюдение счётчиков или закрытие пула.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: значение по умолчанию для лимита — `DEFAULT_MAX_THREAD`, для простоя — `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` реализует `Future<Output = io::Result<R>>`, предоставляет `is_finished`, `cancel` и `abort`; отказ от дескриптора отменяет задачу.
- `spawn_blocking` и `try_spawn_blocking`: передача замыкания в текущий активный контекст.

### Межъядерное пробуждение и ошибки

`WakeDrainQueue` — почтовый ящик билетов на стороне потока-владельца; `set_remote_wake` устанавливает источник пробуждения цикла; `WakeReturn` — дескриптор производителя, передаваемый удалённому потоку; `WakerRef` — заимствованный пробудитель без увеличения счётчика.

Почтовый ящик каждого контекста ядра регистрируется в шлессированном реестре по потоку-владельцу и номеру контекста; дескриптор производителя извлекается по номеру лишь при возврате билета задачей. Отмена регистрации происходит только при закрытии ящика; опоздавшие билеты освобождаются отправителем на месте.

`ExecError` различает отмену задачи, панику задачи, отсутствие исполнителя и закрытый исполнитель; конвертируется в `std::io::Error`.
