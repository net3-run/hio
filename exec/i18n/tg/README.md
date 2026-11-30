[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Ядрои тақсимоти ядрои ягонаи hio. Як хати кории системаи оперативӣ як ядрои иҷроиро ба таври истилоҳӣ касб мекунад; вазифаҳо, навбатҳои тайёбӣ, чархҳои вақт ва ҳавзҳои блокир ҳамаи онҳо ба ҳамон хат тааллуқ доранд. Роҳи гарми тақсимот бе қулф аст ва фармонҳои атомӣ намезанад.

Ба қабати болоӣ се чиз пешниҳод мекунад: эҷод ва бодор кардани вазифа, бодор кардани вазифа бо муҳлати анҷом, супурдани чақири блокир ба хати берун аз ядро. Рӯйдодҳои анҷомшуда тавассути драйвери паёмрас расонида мешаванд, бинобар ин ҳамин ядро ҳам дар драйверҳои воқеии платформа ва ҳам дар бекенди тестии муайяни хотираи тоза кор мекунад.

## Хусусиятҳои асосӣ

- Шумориши ишораи тағйирёбанда: сардоди вазифаи 56-байтӣ дар хати соҳиб шумориши оддиро истифода мебарад; танҳо бодоркунаки копияи байъядроӣ ба шумориши дур мегузарад; бодор кардани маҳаллӣ, копиякунии ва озодкунӣ ҳамаи онҳо хонданиву навиштани оддӣ мебошанд.
- Вазифа ишора надорад: вазифае, ки тавассути контексти ядро оварда шудааст, танҳо хати соҳиб ва рақами контекстро ба қайд мегирад; дар эҷод ва озодкунӣ шумориши ишора як маротиба камтар аст; пачаи қабул танҳо вақти бозгашти барат бо рақам меёбад.
- Навбати тайёбии бе тақсимот: ҳалқаи муқаррарии 2 KB дар кэши дараҷаи ягона доимӣ аст; илова як ҷойи бодоркунии охирин ва як занҷири пуршавии иловагӣ, ки қисматҳои сардоди вазифаро такрор истифода мебарад; пас аз хомӯш шудани мӯҳлати баланд, навбат ба истифодаи муқаррарӣ бармегардад.
- Мӯҳлати доимӣ: чархи вақти чордараҷа бо 64 қисми битӣ ҷамъан 4 KB-ро ишғол мекунад; мӯҳлати оянда бо гардиши битӣ ва шумориши сифрҳои охирин як маротиба ҳисоб карда мешавад, қисмҳои холӣ ҳамаашон гузошта мешаванд.
- Бозгашти хотираи ривоятӣ: хукки бозгашти 1 Hz бо ҳалқа пеш меравад; ҷадвали қисмҳо, ҳавзи буфер ё драйвер метавонанд тавассути ин хотираи физикии ривоятиро баргардонанд, бидуни вазифаи махсуси муваққатӣ.
- Ағоҳии деркунандаи ҳавзи блокир: хати кори нав танҳо бо аввалин вазифаи блокир эҷод мешавад; пас аз мӯҳлати ривоятӣ хат худаш хомӯш мешавад; ядроеро, ки аз қобилияти блокир истифода набардааст, хати корӣ намеқарорад.
- Пӯшиши тартибӣ: иҷрокунанда аввал сигнали бодоркунии решагӣро мебандад, сипас вазифаҳои фаъолро бекор мекунад, чархи вақтро холӣ мекунад, хатҳои кориро ҷамъ мекунанд ва охирин драйверро озод мекунад; бодоркунии деромада танҳо ба сигнали басташударо мезанад.

## Тарҳи файлҳо

| Файл                    | Мундариҷа                                                                            |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Шарҳи умумии бастакӣ ва содироти интерфейси ҷамъиятӣ.                                |
| `src/task.rs`           | Сардоди вазифа, шумориши ишораи тағйирёбанда, машинаи ҳолат ва мӯҳри асбобии вазифа. |
| `src/waker.rs`          | Ҷадвали бодоркунӣ бо ду роҳ, бодоркунаки қарзӣ ва пачаи қабули баратҳои байъядроӣ.   |
| `src/queue.rs`          | Ҳалқаи тайёбӣ, занҷири пуршавии иловагӣ, буҷети ҳамкорӣ ва контексти ядро.           |
| `src/timer.rs`          | Чархи вақт, прымитивҳои хоб ва мӯҳлат, муҳлати даврӣ ва хукки бозгашт.               |
| `src/blocking.rs`       | Ҳавзи хатҳои кории блокир бо эҷоди лозимдорӣ ва хомӯшшавии ривоятӣ.                  |
| `src/exec.rs`           | Ҳалқаи иҷрокунанда, соати система ва тартиби пӯшиш.                                  |
| `src/join.rs`           | Мӯҳри пайвастии вазифа ва фарқкунати натиҷа.                                         |
| `src/error.rs`          | Сабабҳои нокомии вазифа.                                                             |
| `examples/exec_loop.rs` | Намоиши комил: овардани вазифа, даст додан, муҳлат, блокир ва тозакунии пӯшиш.       |

## Истифода ва интерфейс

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

Намоиши комилро дар `examples/exec_loop.rs` дидан мумкин аст, ки дар бекенди тестии муайянӣ кор мекунад.

## Интерфейс

### Иҷрокунанда

`Executor<D, C = SystemClock>` як контексти ядро ва як драйверро ба ҳам пайваст мекунад.

- `new`, `with_driver_clock`, `with_clock`: мусоиди соати система, соати худи драйвер ё соати дилхоҳ.
- `driver`, `ctx`, `local_wake`, `enter`: гирифтани драйвер, контексти ядро, мӯҳри бодоркунии ҳалқавӣ, ё ворид шудан ба контекст.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: овардани вазифа, супурдани пӯши блокир, танзими муқаррарот пеш аз эҷоди ҳавз.
- `register_reclaim`, `unregister_reclaim`: илова ва нест кардани хукки бозгашти 1 Hz.
- `block_on`: Идоракунии футури асосӣ. Дар ҳар давра аввал тикетҳои байнӯҳраро тоза мекунад, чархи вақт ва ритми баргардониро пеш мебарорад, як давр бюҷаи ҳамкориро иҷро мекунад; дар масири суръатнок барои ядрои ягона, агар дар навсери маҳаллӣ, тикетҳои дар интизорӣ ё будонидани асосӣ ҳанӯз кор боқӣ бошад, бевосита ба давраи нав меравад, танҳо ҳангоми холӣ будани ҳарсе интизор мемонад. Агар таймер набошад ва драйвер `has_dirty_reclaim()` сохи «баргардонии ғарбатил» надошта бошад, `None`-ро мегузаронад ва беохир блок мекунад; агар не, бо интизори маҳдуд мувофиқи наздиктарин муддати анҷом интизор мемонад. Санҷиши холигии навсер дар маҳал танҳо шумораи дарозиро мехонад, ҳалқайи омодагиро скан намекунад. Вухури бозӣ дар футури худро идоракунанда мустақиман хатогӣ медиҳад.
- `Clock` ва `LocalSpawn`-ро иҷро мекунад; хундан бо тартиби муқаррарӣ сигналиро мебандад, вазифаро бекор мекунад, хатҳои кориро ҷамъ мекунанд ва драйверро озод мекунад.

`SystemClock` бо `Instant` ҳамчун оғоз, қарорҳои наносекунди яксамта, ки вақти хоби системаро истисно мекунад.

### Контексти ядро ва вазифаҳо

`CoreContext` навбати тайёбӣ, ҷадвали вазифаҳои фаъол, чархи вақт, пачаи қабули баратҳои байъядроӣ ва ҳавзи блокирро дар бар мегирад.

- `new`, `with_now_ns`: аз сифр ё қарори додашуда эҷод мекунад.
- `enter`: ворид шудан ба контекст то хундани мурӯҳӣ; `spawn` овардани вазифа.
- `drive_budget`, `drive_until_idle`, `drain_remote`: иҷрои як давраи буҷети ҳамкорӣ, иҷро то ривоятӣ, ё танҳо кор бо баратҳои дур.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: пеш бардани ва пурсиши хати вақт.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` навбати тайёбии бе тақсимот аст, ки `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` ва пурсиши дарозиро пешниҳод мекунад; `drive_budget` `DriveStat { polled, has_more }`-ро бармегардонад. Шакли муқаррарӣ бо доимҳои `L1_RING_CAP`, `LIFO_STREAK_MAX` ва `COOP_BUDGET` ифода мешавад.

`spawn_local` ва `try_spawn_local` вазифаро ба контексти воридшудаи ҷорӣ меоваранд; `yield_now` як маротиба даст медиҳад ва такрорро ба тарафи FIFO супурдааст. `RawTask` ва `LocalWakeHandle` тақсимот, бекоркунӣ, бодоркунӣ ва пайвасткунии сатҳи вазифаро пешниҳод мекунанд; `TaskSched` шартномаи тақсимоти дорудаҳи вазифа аст, `TaskHdr` сардоди вазифаи 56-байтии муқаррарӣ аст, `current_owner_id` рақами соҳиби хати ҷориро бармегардонад.

`JoinHandle<T>` `Future<Output = io::Result<T>>`-ро иҷро мекунад, ки `is_finished`, `cancel`, `detach` ва `abort`-ро пешниҳод мекунад. `JoinResultExt` дар натиҷа `exec_error`, `is_cancelled`, `is_panicked` ва `unwrap_or_cancel`-ро пешниҳод мекунад, ки бекоркунӣ ва паникро метавон ҷудо коркард кард.

### Муҳлат

`TimerWheel` чархи вақти чордараҷаи битӣ аст; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` пайвасткунӣ, бекоркунӣ, пеш бурдан ва пурсишро дар бар мегиранд; `TOTAL_SLOT`, `WHEEL_SPAN` ва `NS_PER_TICK` андозаи муқаррарии онро тавсиф мекунанд.

`sleep` ва `sleep_until` `Sleep` бо `TimerNode`-и дохилшударо бармегардонанд, хотираи тақсимонанда нест; `timeout` ва `timeout_at` `Timeout<F>`-ро бармегардонанд, мӯҳлати гузаштаро бо `Elapsed` иллом мекунад; `interval` `Interval`-ро бармегардонад, `tick` бо давр пеш меравад ва риҳмҳои омадаро мегузорад. `Deadline` `Instant` ё қарори наносекундиро қабул мекунад.

`register_reclaim`, `try_register_reclaim` ва `unregister_reclaim` хукки бозгашти 1 Hz-ро, ки ба контекст ворид мешавад, идора мекунанд, давраи `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` шумори нӯҳӯдаи фаъолшуда ва шумори хукки иҷрошударо дар як қадам иллом мекунад.

### Ҳавзи блокир

`BlockingPool` хати кори аввалро танҳо дар аввалин `spawn` эҷод мекунад; хате, ки ривоятӣ аз `idle_timeout` зиёд аст, худаш хомӯш мешавад.

- `new`, `with_wake`: эҷоди бе ё бо сарчашмаи бодоркунии ҳалқавӣ.
- `spawn`: супурдани пӯши ва баргашти `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: наздики шуморҳо ё пӯши ҳавз.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: ҳадди муқарраротии `DEFAULT_MAX_THREAD`, ривоятии муқарраротии `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>`-ро иҷро мекунад, ки `is_finished`, `cancel` ва `abort`-ро пешниҳод мекунад; партофтани мӯҳр вазифаро бекор мекунад.
- `spawn_blocking` ва `try_spawn_blocking`: супурдани пӯши ба контексти воридшудаи ҷорӣ.

### Бодоркунии байъядроӣ ва хатоҳо

`WakeDrainQueue` пачаи қабули барат дар тарафи хати соҳиб аст; `set_remote_wake` сарчашмаи бодоркунии ҳалқавиро мунтазир мекунад; `WakeReturn` мӯҳри истеҳсолкунанда, ки ба хати дур супурда мешавад, аст; `WakerRef` бодоркунаки қарзӣ аст, ки шуморишро зиёд намекунад.

Пачаи қабули ҳар як контексти ядро бо хати соҳиб ва рақами контекст дар сарлавҳаи тақсимшуда ба қайд гирифта мешавад; вазифа танҳо вақти бозгашти барат мӯҳри истеҳсолкунандаро бо рақам мегирад. Пачаи қабул танҳо вақти пӯшиш ғайриқайд мешавад; баратҳои деромада аз тарафи фирикунанда дар ҷой озод карда мешаванд.

`ExecError` бекоркунии вазифа, паники вазифа, набудани иҷрокунанда ва пӯшидани иҷрокунандаро фарқ мекунад ва ба `std::io::Error` табдил дода мешавад.
