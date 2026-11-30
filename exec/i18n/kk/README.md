[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio – бір ядролық диспетчерлеу ядросы. Бір ОС треді орындау ядросын толық жағады; тапсырмалар, дайын кезектер, таймер доңғалақтары және блоктау пулдары барлығы осы тредке таңбалған. Диспетчерлеудің қызу жолында кілттер қолданылмайды және атомдық нұсқаулар жіберілмейді.

Ол жоғарғы қабатқа үш қызмет ұсынады: тапсырманы жасап ояту, мерзім бойынша ояту, блоктау шақыруларын ядро сыртқы тредтерге тапсыру. Аяқталу оқиғалары шақырушының драйвері арқылы жіберіледі, сондықтан бір ядро нақты платформа драйверлерінде де, таза жадыдағы детерминистік тест бэкендінде де орындала алады.

## Негізгі ерекшеліктер

- Биасты сілтеме санау: 56 байттық тапсырма басы ие тредте қалыпты санағышты қолданады; ядроаралық клондалған оятқыштар ғана қашық санағышқа жүгіреді. Жергілікті ояту, клондау және босату – қалыпты оқу/жазу операциялары.
- Тапсырма сілтеме ұстамайды: ядро контексті арқылы тудырылған тапсырмалар тек ие тред пен контекст нөмірін жазып алады; тудыру мен босату әрқайсысы бір сілтеме санауды үнемдейді; кірім қорап чек кері ағынғанда нөмірі бойынша іздейді.
- Нөл тағайындау дайын кезегі: 2 КБ тұрақты сақтау L1 кэштіде тұрады; қосымша соңғы ояну орыны және тапсырма басы өрістерін қайта пайдаланатын интрузивті артық тізбек бар. Қысым бәсеңдегенде кезек тұрақты көлемге қайтады.
- Тұрақты уақыттағы таймерлеу: төрт деңгейлі 64 слоттық биттік карта таймер доңғалақтары қосып 4 КБ алады. Келесі мерзім биттік карта айналдыруы мен соңғы нөлдер санауы арқылы бір рет анықталады; бос слоттар барлығы өткізіп жіберіледі.
- Бос жадыны қайтару: 1 Гц қайтару hook-ы циклмен бірге жылжиды; слот кестесі, буфер пулы немесе драйвер бос физикалық жадыны осы арқылы қайтара алады, арнайы таймерлік тапсырма қажет емес.
- Кеңейтіп блоктау пулын: бірінші блоктау тапсырмасы ғана жұмыс тредін жасайды; бос мерзім өткен соң тřed өзі шығады; блоктау мүмкіндігін қолданбаған ядроларда тřed қалмайды.
- Ретті өшіру: орындаушы алдымен түпкі оятуды жабады, содан кейін белсенді тапсырмаларды болдырмайды, таймер доңғалағын тазалайды, жұмыс тредтерін қосады, соңында драйверді босатады; кешіккен ояту тек жабылған сигналға тиеді.

## Файлдар қойылымы

| Файл                    | Мазмұны                                                                                  |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Пакет деңгейіндегі түсініктеме мен ашық интерфейс экспорттары.                           |
| `src/task.rs`           | Тапсырма басы, биасты сілтеме санау, күй машинасы және қосша тапсырма саппасы.           |
| `src/waker.rs`          | Екі жолды ояту кестесі, қарыз алынған оятқыш және ядроаралық чек кірім қорабы.           |
| `src/queue.rs`          | Дайын сақтау, артық тізбек, ынтымақтастық бюджеті және ядро контексті.                   |
| `src/timer.rs`          | Таймер доңғалағы, ұйқы мен мерзім өту праймәтивтері, циклдік таймер және қайтару hook-ы. |
| `src/blocking.rs`       | Қажет болғанда жасалатын, бос болғанда шығатын блоктау тред пулы.                        |
| `src/exec.rs`           | Орындаушы циклі, жүйе сағаты және өшіру реті.                                            |
| `src/join.rs`           | Тапсырма қосылу саппасы мен нәтиже кеңейтіндісі.                                         |
| `src/error.rs`          | Тапсырма сәтсіздік себептері.                                                            |
| `examples/exec_loop.rs` | Толық демо: тапсырма тудыру, беріп қою, таймерлеу, блоктау және өшіру кезінде тазалау.   |

## Пайдалану және интерфейс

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

Толық демоны `examples/exec_loop.rs` файлынан көруге болады, детерминистік тест бэкендінде орындалады.

## Интерфейстер

### Орындаушы

`Executor<D, C = SystemClock>` ядро контекстін және драйверді бір жерге байлайды.

- `new`, `with_driver_clock`, `with_clock`: жүйе сағатымен, драйвердің өзінің сағатымен немесе кез келген сағатпен құрады.
- `driver`, `ctx`, `local_wake`, `enter`: драйверді, ядро контекстін, цикл ояту саппасын алу немесе контекстке кіру.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: тапсырма тудыру, блоктау жапуды жіберу, пул жасалмас бұрын оның конфигурациясын қойу.
- `register_reclaim`, `unregister_reclaim`: 1 Гц қайтару hook-ын қосу/жойу.
- `block_on`: түбір future-ды жүргізеді. Әр айналымда алдымен ядролар аралық билеттерді тазалап, уақыт доңғалағы мен қайтару ырғағын алға жылжытады да, бір ынтымақтастық бюджет айналымын орындайды; бір ядролы жылдам жол жергілікті кезекте, өңделуді күтіп тұрған билеттерде немесе түбір оятуында жұмыс қалса, дереу келесі айналымға өтеді және тек үшеуі де бос болғанда ғана күтеді. Таймер жоқ және драйвердегі `has_dirty_reclaim()` жалған мән қайтарса, `None` беріліп, шексіз бұғатталады, әйтпесе ең жақын аяқталу мерзіміне сәйкес шектелген уақыт күтеді. Жергілікті кезектің бос екенін анықтау тек ұзындық есептегішін оқиды, дайындық сақинасын сканерлемейді. Өзі жүргізіп отырған future ішінде қайта кірсе, бірден қате береді.
- `Clock` пен `LocalSpawn` іске асырады; деструктор сигналды жабу, тапсырманы болдырмау, жұмыс тредтерін қосу және драйверді босату ретімен іске асады.

`SystemClock` `Instant`-ты бастапқы нүкте ретінде алады, оқулары монотонды наносекунда, жүйе ұйқы уақытын есепке алмайды.

### Ядро контексті және тапсырмалар

`CoreContext` дайын кезекті, белсенді тапсырма кестесін, таймер доңғалағын, ядроаралық чек кірім қорабын және блоктау пулын ұстайды.

- `new`, `with_now_ns`: нөлінен немесе берілген оқудан құрады.
- `enter`: қорғаушы деструкцияланғанша контекстке кіреді; `spawn` тапсырма тудырады.
- `drive_budget`, `drive_until_idle`, `drain_remote`: бір ынтымақтастық бюджетін орындау, босағанша жүргізу немесе тек қашық чектерді өңдеу.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: уақыт сызығын жылжыту және сұрау.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` – нөл тағайындау дайын кезегі, `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` және ұзындығын сұрау қызметтерін ұсынады; `drive_budget` `DriveStat { polled, has_more }` қайтарады. Тұрақты пішін `L1_RING_CAP`, `LIFO_STREAK_MAX` және `COOP_BUDGET` тұрақтыларымен сипатталады.

`spawn_local` және `try_spawn_local` қазіргі ашылған контеккке тапсырма тудырады; `yield_now` бір рет беріп қойып қайта кезектеуді FIFO жағына тапсырады. `RawTask` және `LocalWakeHandle` тапсырма деңгейінде диспетчерлеу, болдырмау, ояту және қосылу қызметтерін ұсынады; `TaskSched` – тапсырманың көмектесетін диспетчерлеу шарты, `TaskHdr` – тұрақты 56 байт тапсырма басы, `current_owner_id` қазіргі тредтің ие нөмірін қайтарады.

`JoinHandle<T>` `Future<Output = io::Result<T>>` іске асырады, `is_finished`, `cancel`, `detach` және `abort` ұсынады. `JoinResultExt` нәтижеде `exec_error`, `is_cancelled`, `is_panicked` және `unwrap_or_cancel` ұсынады, болдырмау мен паникты айырып өңдеуге мүмкіндік береді.

### Таймерлеу

`TimerWheel` – төрт деңгейлі биттік карта таймер доңғалағы; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` ілу, алу, жылжыту және сұрауды қамтиды; `TOTAL_SLOT`, `WHEEL_SPAN` және `NS_PER_TICK` оның тұрақты шкаласын сипаттайды.

`sleep` және `sleep_until` ішкі `TimerNode` бар `Sleep` қайтарады, жады тағайындамайды; `timeout` және `timeout_at` `Timeout<F>` қайтарады, мерзім өткенде `Elapsed` есептейді; `interval` `Interval` қайтарады, `tick` кезең бойынша жылжып кетіп қалған тактілерді өткізіп жібереді. `Deadline` `Instant` немесе наносекунда оқуын қабылдайды.

`register_reclaim`, `try_register_reclaim` және `unregister_reclaim` контекстке кіретін 1 Гц қайтару hook-тарын басқарады, кезеңі `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` бір жылжу кезінде тиген түйіндер мен орындалған hook-тар санын есептейді.

### Блоктау пулы

`BlockingPool` бірінші `spawn` кезінде ғана бірінші жұмыс тредін жасайды; `idle_timeout`-тан асқан бос тřed өзі шығады.

- `new`, `with_wake`: цикл ояту көзісіз немесе онымен құрады.
- `spawn`: жапуды жіберіп `BlockingHandle<R>` қайтарады.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: санақтарды бақылау немесе пулды жабу.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: әдепкі шек `DEFAULT_MAX_THREAD`, әдепкі бос уақыт `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>` іске асырады, `is_finished`, `cancel` және `abort` ұсынады; саппаны тастау тапсырманы болдырмайды.
- `spawn_blocking` және `try_spawn_blocking`: қазіргі ашылған контеккке жапуды жібереді.

### Ядроаралық ояту және қателер

`WakeDrainQueue` – ие тред жағындағы чек кірім қорабы; `set_remote_wake` цикл ояту көзін орнатады; `WakeReturn` – қашық тредке тапсырылатын өндіруші саппа; `WakerRef` – қарыз алынған және санауды арттырмайтын оятқыш.

Әр ядро контекстінің кірім қорабы ие тред пен контекст нөмірі бойынша бөлінген тіркемеде тіркеледі; тапсырма чекін кері ағытқанда нөмірі бойынша өндіруші саппа алынады. Кірім қорап жабылғанда ғана тіркемесінен шығарылады; кешіккен чектер жіберуші жерінде босатылады.

`ExecError` тапсырма болдырмау, тапсырма панигі, орындаушының болмауы және орындаушы жабылғанын айырады; `std::io::Error`-ға түрлендіруге болады.
