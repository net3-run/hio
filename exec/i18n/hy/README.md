[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio-ի միամիջուկ պլանավորման միջուկը։ Օպերացիոն համակարգի մեկ հոսքը զբաղեցնում է կատարման մեկ միջուկ. առաջադրանքները, պատրաստության հերթը, ժամանակի անիվը և արգելափակման լողավազանը պատկանում են այդ հոսքին, պլանավորման տաք ուղին առանց կողպեքների է և չի ուղարկում ատոմային հրահանգներ։

Այն վերին շերտին տրամադրում է երեք բան՝ ստեղծել և արթնացնել առաջադրանքներ, արթնացնել առաջադրանքներ ըստ վերջնաժամկետի, արգելափակող կանչերը հանձնել միջուկից դուրս հոսքերին։ Ավարտման իրադարձությունները ներմուծվում են կանչողի դրայվերի կողմից, ուստի նույն միջուկը կարող է աշխատել ինչպես իրական պլատֆորմի դրայվերի վրա, այնպես էլ մաքուր հիշողության մեջ գտնվող դետերմինիստական թեստային բեքենդի վրա։

## Հիմնական առանձնահատկություններ

- Կողմնակալ հղումների հաշվարկ. 56 բայթ առաջադրանքի գլխիկը սեփականատեր հոսքում օգտագործում է սովորական հաշվարկ, միայն միջուկերի միջև կլոնավորված արթնացուցիչներն են անցնում հեռավոր հաշվարկի, տեղական արթնացումը, կլոնավորումը և ազատումը սովորական ընթերցում/գրառում են։
- Առաջադրանքները հղումներ չեն պահում. միջուկի կոնտեքստի միջոցով ստեղծված առաջադրանքը գրանցում է միայն պատկանող հոսքը և կոնտեքստի համարը, ստեղծման և ազատման ժամանակ յուրաքանչյուրում մեկ հղման հաշվարկ քիչ է. մուտքարկղը համարով փնտրվում է միայն այն ժամանակ, երբ տոմսը վերադառնում է։
- Զրո բաշխումով պատրաստության հերթ. 2 KB ֆիքսված օղակը մշտապես գտնվում է L1 քեշում, կա նաև վերջին արթնացման մեկ բնիկ և առաջադրանքի գլխիկի դաշտերը վերաօգտագործող ներխուժող գերհոսքի կապակցված ցանկ, բարձրացված հոսքը նվազելուց հետո հերթը վերադառնում է ֆիքսված զբաղվածության։
- Հաստատուն ժամանակով ժամանակացույց. չորս մակարդակի 64 բնիկով բիթքարտեզ ժամանակի անիվը զբաղեցնում է ընդհանուր 4 KB, հաջորդ վերջնաժամկետը բիթքարտեզի պտույտով և վերջին զրոների հաշվարկով հաշվարկվում է մեկ անգամ, դատարկ բնիկները բոլորը բաց են թողնվում։
- Ազատ հիշողության վերականգնում. 1 Hz վերականգնման կեռը առաջանում է ցիկլի հետ, բնիկների աղյուսակը, բուֆերային լողավազանը կամ դրայվերը կարող են դրա միջոցով վերադարձնել ազատ ֆիզիկական հիշողությունը՝ առանց հատուկ ժամանակաչափի առաջադրանքի։
- Ծույլ մեկնարկվող արգելափակման լողավազան. աշխատող հոսքը ստեղծվում է միայն առաջին արգելափակող առաջադրանքի ժամանակ, անգործության ժամկետը լրանալուց հետո հոսքն ինքնուրույն դուրս է գալիս, արգելափակման հնարավորությունը չօգտագործող միջուկներում մնացորդային հոսքեր չեն մնում։
- Կարգավորված փակում. կատարողը նախ փակում է արմատային արթնացուցիչը, ապա չեղարկում ակտիվ առաջադրանքները, մաքրում ժամանակի անիվը, միացնում աշխատող հոսքերը, և միայն վերջում է ազատում դրայվերը. ուշ արթնացումները կհանդիպեն միայն արդեն փակված ազդանշանին։

## Ֆայլերի դասավորվածություն

| Ֆայլ                    | Բովանդակություն                                                                                                    |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Փաթեթի մակարդակի ակնարկ և հանրային ինտերֆեյսի արտահանումներ։                                                       |
| `src/task.rs`           | Առաջադրանքի գլխիկ, կողմնակալ հղումների հաշվարկ, վիճակի մեքենա և հում առաջադրանքի բռնակ։                            |
| `src/waker.rs`          | Երկուղի արթնացուցիչների աղյուսակ, փոխառված արթնացուցիչ և միջուկերի միջև տոմսերի մուտքարկղ։                         |
| `src/queue.rs`          | Պատրաստության օղակ, գերհոսքի կապակցված ցանկ, համագործակցային բյուջե և միջուկի կոնտեքստ։                            |
| `src/timer.rs`          | Ժամանակի անիվ, քնի և ժամկետանցության պրիմիտիվներ, պարբերական ժամանակացույց և վերականգնման կեռ։                     |
| `src/blocking.rs`       | Ըստ պահանջի ստեղծվող, անգործության ժամանակ դուրս եկող արգելափակման հոսքերի լողավազան։                              |
| `src/exec.rs`           | Կատարողի ցիկլ, համակարգային ժամացույց և փակման հաջորդականություն։                                                  |
| `src/join.rs`           | Առաջադրանքի միացման բռնակ և արդյունքի ընդլայնում։                                                                  |
| `src/error.rs`          | Առաջադրանքի ձախողման պատճառներ։                                                                                    |
| `examples/exec_loop.rs` | Ամբողջական ցուցադրություն՝ առաջադրանքների ստեղծում, զիջում, ժամանակավորում, արգելափակում և փակման ժամանակ մաքրում։ |

## Օգտագործում և ինտերֆեյս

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

Ամբողջական ցուցադրությունը տե՛ս `examples/exec_loop.rs`, որն աշխատում է դետերմինիստական թեստային բեքենդի վրա։

## Ինտերֆեյս

### Կատարող

`Executor<D, C = SystemClock>`-ը կապում է միջուկի կոնտեքստը և դրայվերը միմյանց հետ։

- `new`, `with_driver_clock`, `with_clock`՝ կառուցում են համապատասխանաբար համակարգային ժամացույցով, դրայվերի սեփական ժամացույցով կամ կամայական ժամացույցով։
- `driver`, `ctx`, `local_wake`, `enter`՝ վերադարձնում են դրայվերը, միջուկի կոնտեքստը, ցիկլի արթնացման բռնակը կամ մտնում են կոնտեքստ։
- `spawn`, `spawn_blocking`, `set_blocking_cfg`՝ ստեղծում են առաջադրանք, ներկայացնում են արգելափակող փակագիծ, սահմանում են դրա կոնֆիգուրացիան մինչ լողավազանի ստեղծումը։
- `register_reclaim`, `unregister_reclaim`՝ ավելացնում/հեռացնում են 1 Hz վերականգնման կեռը։
- `block_on`-ը վարում է արմատային future-ը։ Յուրաքանչյուր շրջանի սկզբում մաքրվում են միջմիջուլային տոմսերը, առաջ է տարվում ժամանակային անիվն ու հետվերցման տակտը, և կատարվում է համագործակցային բյուջեի մեկ շրջան. մեկ միջուլով արագ ուղին անմիջապես անցնում է հաջորդ շրջանին, եթե տեղական հերթը, մշակմանը սպասող տոմսերը կամ արմատային արթնացումը դեռ աշխատանք ունեն, և սպասում է միայն այն դեպքում, երբ երեքն էլ դատարկ են։ Երբ ժամանակաչափ չկա և դրայվերի `has_dirty_reclaim()`-ը կեղծ է, փոխանցվում է `None`՝ անսահմանափակ արգելափակվելու համար, հակառակ դեպքում սպասումը սահմանափակվում է ամենամոտ վերջնաժամկետով։ Տեղական հերթի դատարկ լինելու ստուգումը միայն կարդում է երկարության հաշվիչը և չի սկանավորում պատրաստության օղակը։ Իր իսկ վարած future-ի ներսում վերամուտքը ուղղակի սխալ է տալիս։
- Իրականացնում է `Clock` և `LocalSpawn`; կործանիչը ֆիքսված հաջորդականությամբ փակում է ազդանշանները, չեղարկում առաջադրանքները, միացնում աշխատող հոսքերը և ազատում դրայվերը։

`SystemClock`-ը որպես սկզբնակետ օգտագործում է `Instant`-ը, ցուցմունքները միատոն նանովայրկյաններ են՝ բացառելով համակարգի քնի ժամանակը։

### Միջուկի կոնտեքստ և առաջադրանքներ

`CoreContext`-ը պահում է պատրաստության հերթը, ակտիվ առաջադրանքների աղյուսակը, ժամանակի անիվը, միջուկերի միջև տոմսերի մուտքարկղը և արգելափակման լողավազանը։

- `new`, `with_now_ns`՝ ստեղծում են զրոյից կամ տրված ցուցմունքից։
- `enter`՝ մտնում է կոնտեքստ մինչև պահապանի կործանումը; `spawn`-ը ստեղծում է առաջադրանք։
- `drive_budget`, `drive_until_idle`, `drain_remote`՝ կատարում են համագործակցային բյուջեի մեկ փուլ, աշխատում են մինչև անգործություն կամ մշակում են միայն հեռավոր տոմսերը։
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`՝ առաջ են մղում և հարցում ժամանակային գիծը։
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`։

`ReadyQueue`-ը զրո բաշխումով պատրաստության հերթ է, տրամադրում է `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` և երկարության հարցում. `drive_budget`-ը վերադարձնում է `DriveStat { polled, has_more }`։ Ֆիքսված ձևը նկարագրվում է `L1_RING_CAP`, `LIFO_STREAK_MAX` և `COOP_BUDGET` հաստատուններով։

`spawn_local` և `try_spawn_local`-ը առաջադրանքներ են ստեղծում ընթացիկ մուտքային կոնտեքստում, `yield_now`-ը զիջում է մեկ անգամ և վերադասավորումը փոխանցում FIFO-ի ծայրին։ `RawTask` և `LocalWakeHandle`-ը տրամադրում են առաջադրանքների մակարդակով պլանավորում, չեղարկում, արթնացում և միացում. `TaskSched`-ը առաջադրանքի կրած պլանավորիչի պայմանագիրն է, `TaskHdr`-ը 56 բայթանոց ֆիքսված առաջադրանքի գլխիկն է, `current_owner_id`-ը վերադարձնում է ընթացիկ հոսքի սեփականատիրոջ համարը։

`JoinHandle<T>`-ը իրականացնում է `Future<Output = io::Result<T>>`, տրամադրում է `is_finished`, `cancel`, `detach` և `abort`։ `JoinResultExt`-ը արդյունքի վրա տրամադրում է `exec_error`, `is_cancelled`, `is_panicked` և `unwrap_or_cancel`՝ թույլ տալով չեղարկումը և պանիկան տարբերել ու մշակել առանձին։

### Ժամանակավորում

`TimerWheel`-ը չորս մակարդակի բիթքարտեզ ժամանակի անիվ է, `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns`-ը ընդգրկում են ամրացում, վերացում, առաջխաղացում և հարցում. `TOTAL_SLOT`, `WHEEL_SPAN` և `NS_PER_TICK`-ը նկարագրում են դրա ֆիքսված տակտերը։

`sleep` և `sleep_until`-ը վերադարձնում են `TimerNode`-ը ներկարարված `Sleep`՝ առանց հիշողության բաշխման. `timeout` և `timeout_at`-ը վերադարձնում են `Timeout<F>`, ժամկետանցությունը հաղորդում է `Elapsed`. `interval`-ը վերադարձնում է `Interval`, `tick`-ը առաջ է մղվում պարբերությամբ և բաց է թողնում կուտակված տակտերը։ `Deadline`-ը ընդունում է `Instant` կամ նանովայրկյանանոց ցուցմունք։

`register_reclaim`, `try_register_reclaim` և `unregister_reclaim`-ը կառավարում են կոնտեքստում մուտք գործած 1 Hz վերականգնման կեռը՝ `RECLAIM_INTERVAL_NS` պարբերությամբ. `TimerStat { fired, reclaimed }`-ը հաղորդում են մեկ առաջխաղացման ընթացքում գործարկված հանգույցների քանակը և կատարված կեռների քանակը։

### Արգելափակման լողավազան

`BlockingPool`-ը ստեղծում է առաջին աշխատող հոսքը միայն առաջին `spawn`-ի ժամանակ, `idle_timeout`-ից ավելի անգործության մեջ գտնվող հոսքերը դուրս են գալիս ինքնուրույն։

- `new`, `with_wake`՝ ստեղծում են առանց կամ ցիկլի արթնացման աղբյուրի հետ։
- `spawn`՝ ներկայացնում է փակագիծը և վերադարձնում `BlockingHandle<R>`։
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`՝ դիտում են հաշվիչները կամ փակում են լողավազանը։
- `BlockingCfg { max_thread, idle_timeout, stack_size }`՝ լռելյայն առավելագույնը `DEFAULT_MAX_THREAD`, լռելյայն անգործությունը `DEFAULT_IDLE_TIMEOUT`։
- `BlockingHandle`-ը իրականացնում է `Future<Output = io::Result<R>>`, տրամադրում է `is_finished`, `cancel` և `abort`, բռնակը գցելը համարժեք է առաջադրանքի չեղարկմանը։
- `spawn_blocking` և `try_spawn_blocking`՝ փակագիծը ներկայացնում են ընթացիկ մուտքային կոնտեքստին։

### Միջուկերի միջև արթնացում և սխալներ

`WakeDrainQueue`-ը սեփականատեր հոսքի կողմի տոմսերի մուտքարկղն է, `set_remote_wake`-ը տեղադրում է ցիկլի արթնացման աղբյուրը. `WakeReturn`-ը հեռավոր հոսքերին տրվող արտադրողի բռնակն է. `WakerRef`-ը փոխառված արթնացուցիչ է, որը չի ավելացնում հաշվարկը։

Յուրաքանչյուր միջուկի կոնտեքստի մուտքարկղ գրանցվում է բեկորային ռեգիստրում սեփականատեր հոսքով և կոնտեքստի համարով, և միայն այն ժամանակ, երբ առաջադրանքը վերադարձնում է տոմսը, համարով վերցվում է արտադրողի բռնակը։ Գրանցումից հանվում է միայն մուտքարկղը փակվելիս, ուշ տոմսերն ուղարկողի կողմից ազատվում են տեղում։

`ExecError`-ը տարբերում է առաջադրանքի չեղարկումը, առաջադրանքի պանիկան, կատարողի բացակայությունը և կատարողի փակված լինելը, և կարող է փոխարկվել `std::io::Error`-ի։
