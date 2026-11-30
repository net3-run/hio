[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Једнојезгро распоређивајуће језгро hio-а. Једна нит оперативног система има искључив приступ једном извођачком језгру; задаци, спремни редови, временски прстен и блокирајући базен припадају тој нити. Топла стза распоређивања не користи закључавања ни атомске инструкције.

Горњем слоју нуди три ствари: стварање и будиње задатака, будиње по граничном року и предавање блокирајућих позива нитима ван језгра. Догађаје завршетка шаље возач позива, па исто језгро може да ради и на стварним платформним возачима и на чисто меморијском детерминистичком тестном позадинском слоју.

## Кључне особине

- Померајно референтно бројење: 56-бајтно заглавље задатка на нити власника кореди обичан бројач; само прејезгре клонирани будитељ кореди даљински бројач. Локално буђење, клонирање и ослобађање су обично читање и писање.
- Задаци не држе референце: Задаци изведени кроз контекст језгра само бележе припадну нит и број контекста, што смањује за једно референтно бројење и код стварања и код ослобађања; сандак се по броју налази тек када се тикет врати.
- Спремни ред без алокације: Фиксан прстен од 2 KB трајно стоји у L1 кешу; ту је још један најсвежији слот за буђење и инвазивни лисни лист прелива који поновно користи поља заглавља задатка. Након што пик оптерећења мине, ред се враћа на фиксну величину.
- Тајмера констатног времена: Четири нивоа од по 64 слота у битмапи временског прстена заузимају укупно 4 KB; следећи гранични рок се једним кораком утврђује ротацијом битмапе и бројањем репних нула, а сви празни слотови се прескачу.
- Покупљање слободног меморијалног простора: Хук покупања од 1 Hz напредује уз циклус; табела слотова, буфер-базен или возач могу тиме да врате слободну физичку меморију, без посвећеног тајмерског задатка.
- Лењо покретање блокирајућег базена: Први блокирајући задатак тек ствара радну нит; након истрока слободног времена, нит се сама повуче. Језгра која не користе блокирајуће способности не остављају нити.
- Уредно гашење: Извођач прво затвара корено будиње, затим поништава активне задатке, испузује временски прстен, споји радне нити и тек на крају ослобађа возач. Касно стигле будињеће наилазе само на већ затворени сигнал.

## Распоред фајлова

| Фајл                    | Садржај                                                                                  |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Пакетни преглед и извоз јавних интерфејса.                                               |
| `src/task.rs`           | Заглавље задатка, померајно референтно бројење, машина стања и сирови ручак задатка.     |
| `src/waker.rs`          | Двојути буђење-табла, позајмљиви будитељ и прејезгре тикет-сандак.                       |
| `src/queue.rs`          | Спремни прстен, лисни лист прелива, кооперативни буџет и контекст језгра.                |
| `src/timer.rs`          | Временски прстен, прајење и пороци истрока, периодични тајмер и хук покупања.            |
| `src/blocking.rs`       | Блокирајући базен нити које се стварају по потреби и повлаче након истрока.              |
| `src/exec.rs`           | Циклус извођача, систематски сат и редослед гашења.                                      |
| `src/join.rs`           | Ручак за повезивање задатака и проширење резултата.                                      |
| `src/error.rs`          | Разлози неуспеха задатка.                                                                |
| `examples/exec_loop.rs` | Комплетан приказ: извођење задатака, приношење, тајмера, блокирање и чишћење при гашењу. |

## Употреба и интерфејс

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

Комплетан приказ видите у `examples/exec_loop.rs`, изведен на детерминистичком тестном позадинском слоју.

## Интерфејс

### Извођач

`Executor<D, C = SystemClock>` повезује један контекст језгра са једним возачем.

- `new`, `with_driver_clock`, `with_clock`: конструкција респективно са систематским сатом, сопственим сатом возача или произвољним сатом.
- `driver`, `ctx`, `local_wake`, `enter`: дозивање возача, контекста језгра, ручка циклусног будиња, или улазак у контекст.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: извођење задатка, подношење блокирајућег затвореног процеса, постављање конфигурације пре стварања базена.
- `register_reclaim`, `unregister_reclaim`: додавање и уклањање хука покупања од 1 Hz.
- `block_on`: Pogon korenskog future-a. Svaka runda prvo čisti međujedrne tiketove, pomera točak vremena i ritam oporavka, izvlani jednu rundu kooperativnog budžeta; brzi put za jedno jezgro ulazi direktno u sledeću rundu kada lokalni red, neobrađeni tiketovi ili korenski prekid još imaju posla — tek kada su sva tri prazna, čeka se. Kada nema tajmera i `has_dirty_reclaim()` vrati lažnu vrednost, prenese se `None` za neograničeno blokiranje, inače ograničeno čekanje po najbližem roku. Provera praznog lokalnog reda čita samo brojač dužine, ne skenira prsten spremnih. Ponovni ulaz unutar future-a koji sam sebe pokreće direktno izaziva grešku.
- Имплементира `Clock` и `LocalSpawn`; деструкција затвара сигнал, поништава задатке, споји радне нити и ослобађа возач по фиксном редоследу.

`SystemClock` користи `Instant` као референтну тачку; читање је монотона наносекундна вредност, искључујући време системског дубоког спавања.

### Контекст језгра и задаци

`CoreContext` држи спремни ред, табелу активних задатака, временски прстен, прејезгре тикет-сандак и блокирајући базен.

- `new`, `with_now_ns`: стварање од нуле или од датог читања.
- `enter`: улазак у контекст док гард не буде деструисан; `spawn` изводи задатак.
- `drive_budget`, `drive_until_idle`, `drain_remote`: извођење једног кооперативног буџета, рад до мировања, или обрада само даљинских тикета.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: напројање и итежање временске линије.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` је спремни ред без алокације; пружа `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` и итежање дужине; `drive_budget` враћа `DriveStat { polled, has_more }`. Фиксан облик описују константе `L1_RING_CAP`, `LIFO_STREAK_MAX` и `COOP_BUDGET`.

`spawn_local` и `try_spawn_local` изводе задатак у тренутно уђени контекст; `yield_now` приносе једном кораку и предају преуредбавање FIFO страни. `RawTask` и `LocalWakeHandle` пружају распоређивање на нивоу задатка, поништавање, будиње и повезивање; `TaskSched` је уговор распоређивача који задатак носи, а `TaskHdr` је фиксно 56-бајтно заглавље задатка; `current_owner_id` враћа број власника тренутне нити.

`JoinHandle<T>` имплементира `Future<Output = io::Result<T>>` и пружа `is_finished`, `cancel`, `detach` и `abort`. `JoinResultExt` на резултату пружа `exec_error`, `is_cancelled`, `is_panicked` и `unwrap_or_cancel`, дозвољавајући да се поништавање и паника различито обрађују.

### Тајмера

`TimerWheel` је четворостепена битмапа временског прстена; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` покривају монтирање, опозивање, напројање и итежање; `TOTAL_SLOT`, `WHEEL_SPAN` и `NS_PER_TICK` описују његове фиксне мере.

`sleep` и `sleep_until` враћају `Sleep` са уграђеним `TimerNode`, без алокације меморије; `timeout` и `timeout_at` враћају `Timeout<F>`, истек подноси `Elapsed`; `interval` враћа `Interval`, `tick` напредује по периоду и прескаче заостале тактове. `Deadline` прихвата `Instant` или наносекундно читање.

`register_reclaim`, `try_register_reclaim` и `unregister_reclaim` управљају хуком покупања од 1 Hz у уђени контекст, са периодом `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` извештава о брогу огласених чворова и брогу изведених хукова у једном напројању.

### Блокирајући базен

`BlockingPool` ствара прву радну нит тек при првом `spawn`; нити чије слободно време прелази `idle_timeout` повлаче се саме.

- `new`, `with_wake`: стварање без или са извором циклусног будиња.
- `spawn`: подношење затвореног процеса и враћање `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: посматрање бројача или гашење базена.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: подразумевана горња граница `DEFAULT_MAX_THREAD`, подразумевано слободно време `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` имплементира `Future<Output = io::Result<R>>` и пружа `is_finished`, `cancel` и `abort`; бациње ручка поништава задатак.
- `spawn_blocking` и `try_spawn_blocking`: подношење затвореног процеса у тренутно уђени контекст.

### Прејезгре будиње и грешке

`WakeDrainQueue` је тикет-сандак на страни нити власника; `set_remote_wake` монтира извор циклусног будиња; `WakeReturn` је производачки ручак за даљинску нит; `WakerRef` је позајмљиви будитељ који не повећава бројач.

Сандак сваког контекста језгра региструје се у шареном регистру по нити власника и броју контекста; производачки ручак се по брогу узима тек када се тикет задатка врати. Сандак се одјављује само при затварању; заспљене тикете слалац ослобађа на месту.

`ExecError` разликује поништавање задатка, панику задатка, одсуство извођача и затвореног извођача, и може се претворити у `std::io::Error`.
