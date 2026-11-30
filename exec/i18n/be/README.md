[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Адна'ядравае ядро планавання hio. Адзін паток аперацыйнай сістэмы выключна валодае адным выканаўчым ядром; задачы, чарга гатовасці, таймернае кола і пул блакіравання належаць гэтаму патоку. Гарачы шлях планавання не выкарыстоўвае блакіровак і не выдае атамарных інструкцый.

Верхнім узроўням ён прадастаўляе тры магчымасці: ствараць і абуджаць задачы, абуджаць задачы па крайнім тэрміне і перадаваць блакуючыя выклікі патокам па-за ядром. Падзеі завяршэння падаюцца драйверам выклікаючага боку, таму адно і тое жа ядро можа працаваць як з рэальнымі платформавымі драйверамі, так і з дэтэрмініраваным тэставым бэкендам, які цалкам працуе ў памяці.

## Асноўныя асаблівасці

- Падлік спасылак з ухілам: 56-байтавы загаловак задачы выкарыстоўвае звычайны падлік у патоку-ўладальніку; толькі для будзільнікаў, кланіраваных паміж ядрамі, выкарыстоўваецца аддалены падлік, а лакальнае абуджэнне, кланіраванне і вызваленне — гэта звычайныя аперацыі чытання і запісу.
- Задачы не ўтрымліваюць спасылак: задачы, створаныя праз кантэкст ядра, захоўваюць толькі паток-ўладальнік і нумар кантэксту; пры стварэнні і вызваленні выконваецца на адну аперацыю падліку спасылак менш. Скрыня ўваходных квіткоў шукаецца па нумары толькі тады, калі квіток вяртаецца.
- Чарга гатовасці без дынамічнага вылічэння памяці: фіксаванае кальцо памерам 2 КБ пастаянна знаходзіцца ў кэшы першага ўзроўню; акрамя таго, ёсць слот апошняга абуджэння і інтрузіўны звязаны спіс перапаўнення, які паўторна выкарыстоўвае палі загалоўка задачы. Пасля спаду пікавага наплыву чарга вяртаецца да фіксаванага аб'ёму занятай памяці.
- Таймеры з пастаянным часам выканання: чатырохузроўневае таймернае кола з бітавымі картамі на 64 слоты займае ўсяго 4 КБ; наступны крайні тэрмін вылічаецца за адзін праход паваротам бітавай карты і падлікам канцавых нулёў, а пустыя слоты цалкам прапускаюцца.
- Вызваленне вольнай памяці: хук вызвалення памяці з частатой 1 Гц выконваецца па меры прасоўвання цыкла; табліца слотаў, пул буфераў або драйвер могуць з яго дапамогай вяртаць вольную фізічную памяць без адмысловай задачы таймера.
- Адкладзены запуск пула блакіравання: працоўныя патокі ствараюцца толькі пры першай блакуючай задачы; пасля тайм-аўту прастою патокі самастойна завяршаюцца; на ядрах, якія не выкарыстоўваюць магчымасць блакіравання, патокаў не застаецца.
- Упарадкаванае завяршэнне працы: выканаўца спачатку закрывае каранёвае абуджэнне, затым скасоўвае актыўныя задачы, ачышчае таймернае кола, чакае завяршэння працоўных патокаў і толькі потым вызваляе драйвер; познія абуджэнні трапляюць толькі на ўжо закрыты сігнал.

## Структура файлаў

| Файл                    | Зміст                                                                                                           |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Агляд пакета і экспарт публічных інтэрфейсаў.                                                                   |
| `src/task.rs`           | Загаловак задачы, падлік спасылак з ухілам, аўтамат станоў і неапрацаваны дэскрыптар задачы.                    |
| `src/waker.rs`          | Двухшляховая табліца абуджэнняў, запазычаны будзільнік і скрыня ўваходных між'ядравых квіткоў.                  |
| `src/queue.rs`          | Кальцо гатовасці, спіс перапаўнення, кааператыўны бюджэт і кантэкст ядра.                                       |
| `src/timer.rs`          | Таймернае кола, прымітывы сну і тайм-аўтаў, перыядычны таймер і хукі вызвалення памяці.                         |
| `src/blocking.rs`       | Пул блакуючых патокаў, які ствараецца па патрэбе і завяршае працу пры прастою.                                  |
| `src/exec.rs`           | Цыкл выканаўцы, сістэмны гадзіннік і парадак завяршэння працы.                                                  |
| `src/join.rs`           | Дэскрыптары далучэння да задач і пашырэнні вынікаў.                                                             |
| `src/error.rs`          | Прычыны збою задачы.                                                                                            |
| `examples/exec_loop.rs` | Поўная дэманстрацыя: стварэнне задач, саступка выканання, таймеры, блакіраванне і ачыстка пры завяршэнні працы. |

## Выкарыстанне і інтэрфейсы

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

Поўную дэманстрацыю гл. у `examples/exec_loop.rs`; яна выконваецца на дэтэрмініраваным тэставым бэкендзе.

## Інтэрфейс

### Выканаўца

`Executor<D, C = SystemClock>` звязвае кантэкст ядра з драйверам.

- `new`, `with_driver_clock`, `with_clock`: ствараюць выканаўцу адпаведна з сістэмным гадзіннікам, уласным гадзіннікам драйвера або адвольным гадзіннікам.
- `driver`, `ctx`, `local_wake`, `enter`: вяртаюць драйвер, кантэкст ядра або дэскрыптар абуджэння цыклу альбо ўваходзяць у кантэкст.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: ствараюць задачу, перадаюць блакуючае замыканне або задаюць канфігурацыю пула да яго стварэння.
- `register_reclaim`, `unregister_reclaim`: дадаюць і выдаляюць хук вызвалення памяці з частатой 1 Гц.
- `block_on`: Кіруе карэнным future. У кожным крузе спачатку ачышчаюцца між'ядзерныя цікеты, рухаюцца часовае кола і такт звольнення, выконваецца адзін кааперацыйны бюджэт; адна'ядзерны хуткі шлях пераходзіць непасрэдна ў наступны круз, калі ў лакальнай чарзе, неапрацаваных цікетах або карэнным прачненні яшчэ ёсць праца, — чакае толькі тады, калі ўсе тры пустыя. Пры адсутнасці таймераў і калі ў кіраўніка `has_dirty_reclaim()` вяртае `false`, перадаецца `None` для бясконцай блакавалкі, у праціўным выпадку — абмежаванае чаканне па найбліжэйшым дэдлайну. Праверка пустаты лакальнай чаргі чытае толькі лічыльнік даўжыні, не сканіруе кола гатоўнасці. Пераўхваленне ў ўласна кіруемым future выклікае непасроджую памылку.
- Реалізуе `Clock` і `LocalSpawn`; пры знішчэнні ў фіксаваным парадку закрывае сігнал, скасоўвае задачы, чакае завяршэння працоўных патокаў і вызваляе драйвер.

`SystemClock` выкарыстоўвае `Instant` як пункт адліку і вяртае манатонна нарастаючы час у нанасекундах, не ўлічваючы часу сну сістэмы.

### Кантэкст ядра і задачы

`CoreContext` утрымлівае чаргу гатовасці, табліцу актыўных задач, таймернае кола, скрыню ўваходных між'ядравых квіткоў і пул блакіравання.

- `new`, `with_now_ns`: ствараюць кантэкст з нулявым або зададзеным паказаннем.
- `enter`: уваходзіць у кантэкст да знішчэння ахоўнага аб'екта; `spawn` стварае задачу.
- `drive_budget`, `drive_until_idle`, `drain_remote`: выконваюць адзін раунд у межах кааператыўнага бюджэту, працуюць да пераходу ў стан прастою або апрацоўваюць толькі аддаленыя квіткі.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: прасоўваюць часавую шкалу або робяць запыты да яе.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` — гэта чарга гатовасці без дынамічнага вылічэння памяці; яна прадастаўляе `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` і запыт даўжыні; `drive_budget` вяртае `DriveStat { polled, has_more }`. Фіксаваная структура апісваецца канстантамі `L1_RING_CAP`, `LIFO_STREAK_MAX` і `COOP_BUDGET`.

`spawn_local` і `try_spawn_local` ствараюць задачы ў бягучым уведзеным кантэксце, `yield_now` адзін раз саступае выкананне і перадае пераўпарадкаванне на бок FIFO. `RawTask` і `LocalWakeHandle` забяспечваюць планаванне, скасаванне, абуджэнне і далучэнне на ўзроўні задачы; `TaskSched` — кантракт планіроўшчыка, які захоўваецца ў задачы, `TaskHdr` — фіксаваны загаловак задачы памерам 56 байтаў, `current_owner_id` вяртае ідэнтыфікатар уладальніка бягучага патока.

`JoinHandle<T>` рэалізуе `Future<Output = io::Result<T>>` і прадастаўляе `is_finished`, `cancel`, `detach` і `abort`. `JoinResultExt` дадае да вынікаў метады `exec_error`, `is_cancelled`, `is_panicked` і `unwrap_or_cancel`, што дазваляе па-рознаму апрацоўваць скасаванне і паніку.

### Таймеры

`TimerWheel` — чатырохузроўневае таймернае кола з бітавымі картамі; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` ахопліваюць усталяванне, адмену, прасоўванне і запытванне; `TOTAL_SLOT`, `WHEEL_SPAN` і `NS_PER_TICK` апісваюць яго фіксаваную часавую сетку.

`sleep` і `sleep_until` вяртаюць `Sleep` з убудаваным `TimerNode`, не вылічаючы памяць; `timeout` і `timeout_at` вяртаюць `Timeout<F>`, пры тайм-аўце паведамляецца `Elapsed`; `interval` вяртае `Interval`, `tick` прасоўваецца па перыядзе і прапускае назапашаныя такты. `Deadline` прымае `Instant` або паказанне ў нанасекундах.

`register_reclaim`, `try_register_reclaim` і `unregister_reclaim` кіруюць хукамі вызвалення памяці з частатой 1 Гц ва ўведзеным кантэксце; перыяд — `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` паведамляе колькасць вузлоў, якія спрацавалі, і колькасць выкананых хукоў за адно прасоўванне.

### Пул блакіравання

`BlockingPool` стварае першы працоўны паток толькі пры першым `spawn`; патокі, якія прастойваюць даўжэй за `idle_timeout`, самастойна завяршаюцца.

- `new`, `with_wake`: ствараюць пул без крыніцы абуджэння цыклу або з ёй.
- `spawn`: перадае замыканне і вяртае `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: дазваляюць назіраць за лічыльнікамі або завяршыць пул.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: прадвызначаны верхні ліміт — `DEFAULT_MAX_THREAD`, прадвызначаны тайм-аўт прастою — `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` рэалізуе `Future<Output = io::Result<R>>` і прадастаўляе `is_finished`, `cancel` і `abort`; пры адкіданні дэскрыптара задача скасоўваецца.
- `spawn_blocking` і `try_spawn_blocking`: перадаюць замыканне ў бягучы ўведзены кантэкст.

### Між'ядравае абуджэнне і памылкі

`WakeDrainQueue` — скрыня ўваходных квіткоў на баку патока-ўладальніка; `set_remote_wake` усталёўвае крыніцу абуджэння цыклу; `WakeReturn` — дэскрыптар вытворцы, які перадаецца аддаленаму патоку; `WakerRef` — запазычаны будзільнік, які не павялічвае лічыльнік.

Скрыня ўваходных квіткоў кожнага кантэксту ядра рэгіструецца ў сегментаваным рэгістры па ідэнтыфікатары патока-ўладальніка і нумары кантэксту; дэскрыптар вытворцы атрымліваецца па нумары толькі пры вяртанні квітка задачай. Скрыня выкрайваецца з рэгістра толькі пры закрыцці, а познія квіткі вызваляюцца адпраўнікам на месцы.

`ExecError` адрознівае скасаванне задачы, паніку задачы, адсутнасць выканаўцы і яго закрыццё, а таксама можа быць ператвораны ў `std::io::Error`.
