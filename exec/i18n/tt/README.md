[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio бер төп керәтләү ядросы. Операция системасының бер потогы бер үтәү төбен бөтенләй үзенә бәйли: бурычлар, әзерлек тизмәсе, вакыт тәгәрмәче һәм туктау өлеше — барысы да шул потога гына бәйле. Керәтләүнең җылы юлында зәңгәр куелмый, атомрик амаллар да җибәрелми.

Ул югары катламга өч нәрсә бирә: бурыч ясап уяту, соңгы вакыт буенча бурыч уяту, туктау чакыруларын төптән тышкы потокларга тапшыру. Тамамланган вакыйгалар чакыручының драйверы аша китерелә, шуңа күрә бер үк ядро җанлы платформа драйверларында да, чиста хәтерле детерминизм тикшерү аңлатмасында да эшли ала.

## Төп үзенчәлекләр

- Бейсленгән шайлау санаучысы: 56 бай бурыч башы иялек иткән потоқта гади санак белән эшли, бары тик төп аша копияләнгән уятычы гына ерак санакка күчә; җирле уяту, копияләү һәм бүлү — барысы да гади укый-язу.
- Бурычлар шайлау тотмый: төп контексты аша тулган бурычлар иялек иткән потоң һәм контекст номеры гына языла, ясау һәм бүлүдә бер шайлау санаудан котыла; килгәнләр сандыгы билет кире агынганда гына номер буенча табала.
- Бүлмәсәк әзерлек тизмә: 2 KB тикәрлек әйләнә беренче дәрәҗә кэштә тотылып тора, шулай ук соңгы уятылган урын һәм бурыч башы кырларын кабат кулланучы артыкка чыгу зинҗиры бар; чык киткәннән соң тизмә баштагы тикәрлек зурлыгына кайта.
- Төркәч вакыт таймеры: дүрт дәрәҗәле 64 урынлы битмаклы вакыт тәгәрмәче 4 KB алып тора; киләсе соңгы вакыт битмак әйләндерү һәм ахырындагы нульләрне санау аша бер тапкырда исәпләнә, буш урыннар тулысынча сикертелә.
- Буш хәтерне кире алу: 1 Hz кире алу хәке циклга бергә хәрәкәт итә, урыннар таблицасы, буфер өлеше яки драйвер бу аша буш физик хәтерне кире кайтара ала, аерым таймер бурычы кирәкми.
- Хамак ишәтү туктау өлеше: беренче туктау бурычы гына эшчән потоң ясап чыгара, буш вакыт чиге үткәннән соң потоклар үзләре чыга, туктау мөмкинлеге кулланмаган төпләрдә потоклар калмый.
- Тәртипле ябу: башкаручы башта тамыр уятуны япа, аннары актив бурычларны кире ала, вакыт тәгәрмәчнәрен тазала, эшчән потокларны туплый, ахырда гына драйверне бүлә; соң килгән уятулар ябылган сигналга гына җитә.

## Файллар урнашуы

| Файл                    | Эчтәлеге                                                                               |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Пакет дәрәҗәсендәге гомуми тасвирлама һәм ачык интерфейс чыгару.                       |
| `src/task.rs`           | Бурыч башы, бейсленгән шайлау санаучысы, хәл җайланмасы һәм чыгу бурыч колланылмасы.   |
| `src/waker.rs`          | Ике юллы уяту таблицасы, әйтелгән уятычы һәм төп аша билет килгәнләр сандыгы.          |
| `src/queue.rs`          | Әзерлек әйләнә, артыкка чыгу зинҗиры, җәмәгать бюджеты һәм төп контексты.              |
| `src/timer.rs`          | Вакыт тәгәрмәче, уйку һәм чикләүчәнлек асыллары, периодик таймер һәм кире алу хәкләре. |
| `src/blocking.rs`       | Кирәк булганда ясау, буш вакытта чыгу туктау поток өлеше.                              |
| `src/exec.rs`           | Башкару циклы, системаның сәгате һәм ябу тәртибе.                                      |
| `src/join.rs`           | Бурыч бәйләнеш колланылмасы һәм нәтиҗә киңәюе.                                         |
| `src/error.rs`          | Бурыч бәхетсезлек сәбәпләре.                                                           |
| `examples/exec_loop.rs` | Тулы күрсәтү: бурыч тулу, бирү, вакыт, туктау һәм ябуда тазау.                         |

## Куллану һәм интерфейс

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

Тулы күрсәтү `examples/exec_loop.rs` файлында; детерминизм тикшерү аңлатмасында эшли.

## Интерфейс

### Башкаручы

`Executor<D, C = SystemClock>` бер төп контекстын һәм бер драйверне бергә бәйли.

- `new`, `with_driver_clock`, `with_clock`: тирәк системаның сәгате, драйвернең үз сәгате яки ирекле сәгать белән ясау.
- `driver`, `ctx`, `local_wake`, `enter`: драйверне, төп контекстын, цикл уяту колланылмасын алу яки контекстка керү.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: бурыч тулу, туктау аңламасын тапшыру, өлеш ясалганчы аңың төзәтмәсен кую.
- `register_reclaim`, `unregister_reclaim`: 1 Hz кире алу хәкләрен өстәү/алып ташлау.
- `block_on`: тикәз future җитештерү. Һәр әйләнмәдә башта ядролар аша биләтләрне бетерергә, вакыт тәгәрмәчен һәм юк итү тупын алга сөрергә, бер әйләнәм кооперация бюджеты башкарырга; бер ядролы тиз юл — җирле тәртиптә, көтелгән биләтләрдә яки тикәз уятылуда эш калса, туктаусыз икенче әйләнмәгә күчә, өчәсе дә буш булгач кына көтә. Вакыт куймаган һәм җитештерүче `has_dirty_reclaim()` ялган булганда `None` биреп чиксез тоткарлау, юк икән иң якын чыгыш вакыты буенча чикле көтү. Җирле буш тәртип тикшерүе озаклык санагыны гына укый, әзер тәгәрмәчне сканерламый. Үз җитештергән future эчендә кире керү турыдан-туры хата бирә.
- `Clock` һәм `LocalSpawn` кабуллый; җимерү төп тәртип белән сигналны япа, бурычларны кире ала, эшчән потокларны туплый һәм драйверне бүлә.

`SystemClock` `Instant` ноктасыннан башлый, укылу тәүләтәш нано-секунд, системаның уйку вакытыннан башкара.

### Төп контекст һәм бурычлар

`CoreContext` әзерлек тизмәсен, актив бурычлар таблицасын, вакыт тәгәрмәчнәрен, төп аша билет килгәнләр сандыгын һәм туктау өлешен тотып тора.

- `new`, `with_now_ns`: нульдән яки бирелгән укырудан ясау.
- `enter`: контекстка саклаучы җимерелгәнче керү; `spawn` бурыч тулу.
- `drive_budget`, `drive_until_idle`, `drain_remote`: бер җәмәгать бюджетын үтәү, бушланчыга кадәр эшләү, яки бары тик ерак билетларны эшкәртү.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: вакыт сызыгын алдыга этәрү һәм тикшерү.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` — бүлмәсәк әзерлек тизмә, `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` һәм озынлык соравы бирә; `drive_budget` `DriveStat { polled, has_more }` кире кайтара. Тикәрлек форманы `L1_RING_CAP`, `LIFO_STREAK_MAX` һәм `COOP_BUDGET` константлары тасвирлый.

`spawn_local` һәм `try_spawn_local` хәзерге керелгән контекстка бурыч тултый, `yield_now` бер тапкыр бирә һәм яңадан тәртип куюны FIFO очынга тапшыра. `RawTask` һәм `LocalWakeHandle` бурыч дәрәҗәсендә керәтләү, кире алу, уяту һәм бәйләнеш бирә; `TaskSched` — бурыч тоткан керәтләүче шарты, `TaskHdr` — тикәрлек 56 бай бурыч башы, `current_owner_id` хәзерге потоң иялек номерын кире кайтара.

`JoinHandle<T>` `Future<Output = io::Result<T>>` кабуллый, `is_finished`, `cancel`, `detach` һәм `abort` бирә. `JoinResultExt` нәтиҗә өстендә `exec_error`, `is_cancelled`, `is_panicked` һәм `unwrap_or_cancel` бирә, кире алу һәм паникне аерма белән эшкәртү өчен.

### Вакыт

`TimerWheel` — дүрт дәрәҗәле битмаклы вакыт тәгәрмәче, `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` яшәтү, кире алу, алдыга этәрү һәм тикшерүне каплый; `TOTAL_SLOT`, `WHEEL_SPAN` һәм `NS_PER_TICK` аның тикәрлек үлчәмен тасвирлый.

`sleep` һәм `sleep_until` эчтә `TimerNode` бар `Sleep` кире кайтара, хәтер бүленми; `timeout` һәм `timeout_at` `Timeout<F>` кире кайтара, чик үткәндә `Elapsed` хәбәр итә; `interval` `Interval` кире кайтара, `tick` период буенча этәрә һәм тупланган темпларны сикерә. `Deadline` `Instant` яки нано-секунд укылу кабуллый.

`register_reclaim`, `try_register_reclaim` һәм `unregister_reclaim` контекстка кергән 1 Hz кире алу хәкләрен идарә итә, период `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` бер этәрүдә янган төеннәр саны һәм үтәлгән хәкләр санын хәбәр итә.

### Туктау өлеше

`BlockingPool` беренче `spawn` чакта гына беренче эшчән потоң ясап чыгара, `idle_timeout` ашкан буш вакыттан соң потоклар үзләре чыга.

- `new`, `with_wake`: цикл уяту чыганагы белән яки юк итеп ясау.
- `spawn`: аңламаны тапшыра һәм `BlockingHandle<R>` кире кайтара.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: саннарыны күзәтү яки өлешне ябу.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: тәүлек чиге `DEFAULT_MAX_THREAD`, тәүлек бушлык `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>` кабуллый, `is_finished`, `cancel` һәм `abort` бирә, колланылманы ташлау бурычны кире ала.
- `spawn_blocking` һәм `try_spawn_blocking`: хәзерге керелгән контексткә аңламаны тапшыру.

### Төп аша уяту һәм хаталар

`WakeDrainQueue` иялек иткән потоң ягындагы билет килгәнләр сандыгы, `set_remote_wake` цикл уяту чыганагын куя; `WakeReturn` ерак потоңга тапшырылган җитештерүче колланылмасы; `WakerRef` — әйтелгән, санау өстәмәгән уятычы.

Һәр төп контекстының килгәнләр сандыгы иялек иткән потоң һәм контекст номеры белән бүленгән теркәлмә таблицага теркәлә, бурыч билетлары кире агынганда гына номер буенча җитештерүче колланылмасы алына. Килгәнләр сандыгы ябылганда гына теркәлмәдән алына, соң килгән билетлар җибәрүче урынында бүленә.

`ExecError` бурыч кире алу, бурыч паники, башкаручы тапмау һәм башкаручы ябылу аерла, һәм `std::io::Error`гә әйләнергә мөмкин.
