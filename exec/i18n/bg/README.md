[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Едноядрено ядро за планиране на hio. Един низ на операционната система заема изключително едно изпълнително ядро; задачи, готови опашки, часовници и блокови пулове принадлежат на този низ. Горещият път на планиране използва нито брави, нито атомни инструкции.

Осигурява три неща на по-високите нива: създаване и будене на задачи, будене по дедлайн и делегиране на блокиращи обаждания на междусъдови низове. Събитията за завършване се подават от драйвера на повикващия, така че същото ядро може да се изпълнява както на реални платформи, така и на чисто паметен детерминистичен тестов backend.

## Основни характеристики

- Подбрано референтно броене: 56-байтовата заглавка на задачата използва обикновено броене в собствения низ; само междусъдово клонирани събуждатели използват отдалечено броене. Местно будене, клониране и освобождаване са обикновено четене и записване.
- Задачите не държат референции: задачите, създадени през ядрения контекст, записват само съответния низ и номера на контекста, пестейки по едно референтно броене при създаване и освобождаване; пощенската кутия се разпознава по номер едва при връщане на билет.
- Нулево-алokasiонна готова опашка: 2 KB фиксиран пръстен, резидентен в L1 кеш, плюс най-скоро буден слот и интрузивна верига за преливане, която възползва полетата на заглавката; след отшумяване опашката се връща към фиксираното си заема.
- Определящ се за константно време таймер: четиринивен битов картинов часовник с 64 слота заема общо 4 KB; следващият дедлайн се изчислява на едно стъпало чрез ротация на битовата карта и брояне на опашни нули, като празните слотове се пропускаят изцяло.
- Събиране на свободна памет: 1 Hz хук за събиране напредва с цикъла; таблица със слотове, пул с буфери или драйвер могат чрез него да върнат свободна физическа памет, без да е нужен посочен таймер.
- Лениво стартиране на блокиращ пул: първата блокираща задача създава работния низ; след изтичане на idle timeout низът приключва сам; ядра, които никога не използват блокираща способност, не оставят остатъчни низове.
- Поредосложно затваряне: изпълнителят първо затваря коренното будене, после отменя активните задачи, изчиства часовника, обединява работните низове и най-накрая освобождава драйвера; късни будения попадат само върху вече затворен сигнал.

## Файлова структура

| Файл                    | Съдържание                                                                                       |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Преглед на ниво пакет и експорт на публичния интерфейс.                                          |
| `src/task.rs`           | Заглавка на задача, подбрано референтно броене, автомат за състояния и суров дръжка.             |
| `src/waker.rs`          | Дву-пътна таблица за будене, заемни събуждатели и междусъдова пощенска кутия.                    |
| `src/queue.rs`          | Готов пръстен, интрузивна верига, кооперативно бюджет и ядрен контекст.                          |
| `src/timer.rs`          | Часовник, примитиви за сън и таймаут, периодично планиране и хук за събиране.                    |
| `src/blocking.rs`       | Пул от блокиращи низове с нужда-базирано създаване и приключване при простот.                    |
| `src/exec.rs`           | Цикъл на изпълнителя, системно часове и поред на затваряне.                                      |
| `src/join.rs`           | Дръжка за обединяване на задача и разширение за резултат.                                        |
| `src/error.rs`          | Причини за неуспех на задача.                                                                    |
| `examples/exec_loop.rs` | Пълна демонстрация: създаване на задачи, отдаване, таймирање, блокиране и чистене при затваряне. |

## Използване и интерфейс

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

Пълната демонстрация е в `examples/exec_loop.rs` и се изпълнява на детерминистичен тестов backend.

## Интерфейс

### Изпълнител

`Executor<D, C = SystemClock>` свързва ядрен контекст с драйвер.

- `new`, `with_driver_clock`, `with_clock`: конструират съответно със системно часове, часове на собствения драйвер или произволен часовник.
- `driver`, `ctx`, `local_wake`, `enter`: връщат драйвер, ядрен контекст, дръжка за циклично будене или влизат в контекста.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: създават задача, подават блокираща затворена функция и задават конфигурация преди създаване на пула.
- `register_reclaim`, `unregister_reclaim`: добавят или премахват 1 Hz хук за събиране.
- `block_on`: управлява коренното future. Върху всеки цикъл първо се изчистват межрояковите билети, напредва времето колело и тактът на освобождаване, извършва се един кооперативен бюджет; бързият път за едноядрено влиза директно в следващия цикъл, докато в локалната опашка, очакващите билети или буденията на корена все още има работа; само когато и трите са празни, се чака. При липса на таймер и когато `has_dirty_reclaim()` на водещия е фалшиво, се предава `None` за безкраен блок, в противен случай се очаква с ограничение според най-близкия краен срок. Проверката за празна локална опашка чете само брояч на дължина, без да сканира готовия пръстен. Реентрантност вътре в собственото управлявано future води директно до грешка.
- Имплентира `Clock` и `LocalSpawn`; деструкторът затваря сигнала, отменя задачите, обединява работните низове и освобождава драйвера по фиксирана поредност.

`SystemClock` използва `Instant` за епоха, четенето е монотонно в наносекунди и изключва системния сън.

### Ядрен контекст и задачи

`CoreContext` държи готова опашка, таблица с активни задачи, часовник, междусъдова пощенска кутия и блокиращ пул.

- `new`, `with_now_ns`: създаване от нула или дадено четене.
- `enter`: влиза в контекста до деструкция на пазача; `spawn` създава задача.
- `drive_budget`, `drive_until_idle`, `drain_remote`: изпълняват кооперативно бюджет, работят до простота или обработват само отдалечени билети.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: напредване и запитване на времевиата линия.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` е нулево-алokasiонна готова опашка, предлага `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` и запитване на дължина; `drive_budget` връща `DriveStat { polled, has_more }`. Фиксираната форма се описва от константите `L1_RING_CAP`, `LIFO_STREAK_MAX` и `COOP_BUDGET`.

`spawn_local` и `try_spawn_local` създават задачи в текущо въведения контекст, `yield_now` отдава изпълнението веднъж и поверява повторното планиране на FIFO края. `RawTask` и `LocalWakeHandle` предоставят планиране, отмяна, будене и обединяване на ниво задача; `TaskSched` е договорът на планировача, носен от задачата, `TaskHdr` е фиксираната 56-байтова заглавка, а `current_owner_id` връща номера на собственика на текущия низ.

`JoinHandle<T>` имплентира `Future<Output = io::Result<T>>` и предоставя `is_finished`, `cancel`, `detach` и `abort`. `JoinResultExt` добавя върху резултата `exec_error`, `is_cancelled`, `is_panicked` и `unwrap_or_cancel`, позволявайки различаване на отмяна и паника.

### Таймирање

`TimerWheel` е четиринивен битов картинов часовник; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` покриват инсталиране, отмяна, напредване и запитване; `TOTAL_SLOT`, `WHEEL_SPAN` и `NS_PER_TICK` описват неговата фиксирана епоха.

`sleep` и `sleep_until` връщат `Sleep` с вградено `TimerNode`, без аллокация на памет; `timeout` и `timeout_at` връщат `Timeout<F>`, при таймаут се докладва `Elapsed`; `interval` връща `Interval`, а `tick` напредва по период и пропуска натрупаните тактове. `Deadline` приема `Instant` или четене в наносекунди.

`register_reclaim`, `try_register_reclaim` и `unregister_reclaim` управляват 1 Hz хук за събиране, въведен в контекста, с период `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` докладва броя на активираните възли и извършените хукове при едно напредване.

### Блокиращ пул

`BlockingPool` създава първия работен низ едва при първо `spawn`; низ, простой над `idle_timeout`, приключва сам.

- `new`, `with_wake`: създаване без или със източник на циклично будене.
- `spawn`: подава затворена функция и връща `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: наблюдение на броя или затваряне на пула.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: подразбиран максимален брой `DEFAULT_MAX_THREAD`, подразбиран простот `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` имплентира `Future<Output = io::Result<R>>` и предоставя `is_finished`, `cancel` и `abort`; хвърляне на дръжката отменя задачата.
- `spawn_blocking` и `try_spawn_blocking`: подават затворена функция в текущо въведения контекст.

### Междусъдово будене и грешки

`WakeDrainQueue` е пощенска кутия за билети на страната на собствения низ; `set_remote_wake` инсталира източник на циклично будене; `WakeReturn` е дръжка за продуцент, предадена на отдалечения низ; `WakerRef` е заемно будене без увеличаване на броенето.

Пощенската кутия на всеки ядрен контекст се регистрира в фрагментиран регистър по собственик на низ и номер на контекст; дръжката за продуцент се взема по номер едва при връщане на билет. Кутията се дерегистраира само при затваряне; късни билети се освобождават на място от изпращащия.

`ExecError` разграничава отмяна на задача, паника, липсващ изпълнител и затворен изпълнител и може да се конвертира в `std::io::Error`.
