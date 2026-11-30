[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio નું સિંગલ-કોર સ્કેડ્યુલિંગ કાર્નલ. એક ઓપરેટિંગ સિસ્ટમ થ્રેડ એક ઇક્ઝિક્યુશન કોરનું એક્સક્લુસિવ સંચાલન કરે છે; ટાસ્કો, રીડી ક્યૂ, ટાઈમ વ્હીલ અને બ્લોકિંગ પૂલ – બધા આ થ્રેડની મલિકીમાં છે. સ્કેડ્યુલિંગ હોટ પાસ પર કોઈ લોકિંગ નથી, કોઈ એટોમિક ઇન્સ્ટ્રક્શન પણ issue થતી નથી.

તે ઉપરના સ્તરને ત્રણ કાર્યો પૂરા પાડે છે: ટાસ્ક સર્જિત કરીને ઊગાડવું, ડીડલાઈન પ્રમાણે ટાસ્ક ઊગાડવું, અને બ્લોકિંગ કોલને કોર-બહાર થ્રેડે સોંપવું. પૂર્ણકારી ઘટનાઓ કોલરના ડ્રાઈવર દ્વારા મોકલવામાં આવે છે, તેથી એ જ કાર્નલ વાસ્તવિક પ્લેટફોર્મ ડ્રાઈવર પર ચાલે છે, અને પ્યુર મેમરી ડિટર્મિનિસ્ટિક ટેસ્ટ બેકએન્ડ પર પણ.

## મુખ્ય લક્ષણો

- બાયસેડ રિફરન્સ કાઉન્ટિંગ: 56 બાઈટ ટાસ્ક હેડ એક્સક્લુસિવ થ્રેડમાં નોર્મલ કાઉન્ટ વાપરે છે, ફક્ત ક્રોસ-કોર ક્લોન કરેલા વેકર જ રિમોટ કાઉન્ટ વાપરે છે; લોકલ વેક, ક્લોન અને રિલીઝ – બધા નોર્મલ રીડ-રાઈટ છે.
- ટાસ્કો રિફરન્સ નથી ધરાવતા: કોર કંટેક્સ્ટ દ્વારા derive થયેલા ટાસ્ક ફક્ત સંબંધિત થ્રેડ અને કંટેક્સ્ટ નંબર નોંધે છે; ઉત્પાદન અને રિલીઝ દરેકમાં એક રિફરન્સ કાઉન્ટિંગ બચે છે. ઇનબોક્સ નંબર પ્રમાણે ફક્ત ટિકિટ ફીટબેક મળ્યા પછી જ શોધે છે.
- ઝેર-એલોકેશન રીડી ક્યૂ: 2 KB ફિક્સેડ રિંગ L1 કેશમાં સતત રહે છે; વધુમાં એક રીસેન્ટ-વેક સ્લોટ અને એક ઇન્ટ્રુસિવ ઓવરફ્લો લિંકેડ લિસ્ટ છે જે ટાસ્ક હેડ ફીલ્ડો પુનઃવપરે છે. ધોધમ પછી ક્યૂ ફિક્સેડ ઓક્યુપેન્સી પર પાછું આવે છે.
- કન્સ્ટન્ટ-ટાઈમ ટાઈમિંગ: ચાર-સ્તર 64-સ્લોટ બિટમાપ ટાઈમ વ્હીલ કુલ 4 KB વાપરે છે; નીચલો ડીડલાઈન બિટમાપ રોટેશન અને ટ્રેઈલિંગ-ઝીરો કાઉન્ટથી એક જવામાં નક્કી થાય છે, ખાલી સ્લોટ સંપૂર્ણ skip થાય છે.
- આઈડલ મેમરી રિક્લેમ: 1 Hz રિક્લેમ હૂક લૂપ સાથે પ્રગતિ કરે છે; સ્લોટ ટેબલ, બફર પૂલ અથવા ડ્રાઈવર આ દ્વારા આઈડલ ફિઝિકલ મેમરી પાછી ફાટાવી શકે છે, કોઈ સેકરેડિયેટ ટાઈમર ટાસ્કની જરૂર નથી.
- લેઝી-સ્ટાર્ટ બ્લોકિંગ પૂલ: પ્રથમ બ્લોકિંગ ટાસ્ક વખતે જ વર્કર થ્રેડ સર્જિત થાય છે; આઈડલ ટાઈમઆઉટ પછી થ્રેડ પોતે બહાર નીકળે છે, બ્લોકિંગ ક્ષમતા વપરાતો ન હોય તો કોર પર કોઈ થ્રેડ વધતો નથી.
- ક્રમવાર શટડાઉન: એક્ઝિક્યુટર પ્રથમ રૂટ વેક બંધ કરે છે, પછી સક્રિય ટાસ્કો રદ કરે છે, ટાઈમ વ્હીલ ખાલી કરે છે, વર્કર થ્રેડો જોડે છે, છેલ્લે ડ્રાઈવર રિલીઝ કરે છે; વિલત વેક ફક્ત પહેલેથી બંધ સિગ્નલ પર જ પડે છે.

## ફાઈલ લેઆઉટ

| ફાઈલ                    | સામગ્રી                                                                       |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | પેક ઉપસંહાર અને પબ્લિક ઇન્ટરફેસ એક્સપોર્ટ.                                    |
| `src/task.rs`           | ટાસ્ક હેડ, બાયસેડ રિફરન્સ કાઉન્ટિંગ, સ્ટેટ મશીન અને રો ટાસ્ક હેન્ડલ.          |
| `src/waker.rs`          | ડ્યુઅલ-પાથ વેક ટેબલ, બોરોડ વેકર અને ક્રોસ-કોર ટિકિટ ઇનબોક્સ.                  |
| `src/queue.rs`          | રીડી રિંગ, ઓવરફ્લો લિસ્ટ, કોઓપરેટિવ બજેટ અને કોર કંટેક્સ્ટ.                   |
| `src/timer.rs`          | ટાઈમ વ્હીલ, સ્લીપ અને ટાઈમઆઉટ પ્રિમિટિવ, પિરિયોડિક ટાઈમિંગ અને રિક્લેમ હૂક.   |
| `src/blocking.rs`       | ઓન-ડિમન્ડ સર્જિત, આઈડલ-એક્ઝિટ બ્લોકિંગ થ્રેડ પૂલ.                             |
| `src/exec.rs`           | એક્ઝિક્યુટર લૂપ, સિસ્ટમ ક્લોક અને શટડાઉન ક્રમ.                                |
| `src/join.rs`           | ટાસ્ક જોઈન હેન્ડલ અને પરિણામ એક્સ્ટેન્શન.                                     |
| `src/error.rs`          | ટાસ્ક નિષ્ફળતાના કારણો.                                                       |
| `examples/exec_loop.rs` | સંપૂર્ણ ડેમો: ટાસ્ક derive, યીલ્ડ, ટાઈમિંગ, બ્લોકિંગ અને શટડાઉન સમયે ક્લીનઅપ. |

## વપરાશ અને ઇન્ટરફેસ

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

સંપૂર્ણ ડેમો `examples/exec_loop.rs` માં છે, ડિટર્મિનિસ્ટિક ટેસ્ટ બેકએન્ડ પર ચલાવવામાં આવે છે.

## ઇન્ટરફેસ

### એક્ઝિક્યુટર

`Executor<D, C = SystemClock>` એક કોર કંટેક્સ્ટ અને એક ડ્રાઈવરને સાથે જોડે છે.

- `new`, `with_driver_clock`, `with_clock`: અનુક્રમે સિસ્ટમ ક્લોક, ડ્રાઈવરનો સ્વયં ક્લોક, અથવા કોઈપણ ક્લોકથી ઘટક બનાવે છે.
- `driver`, `ctx`, `local_wake`, `enter`: ડ્રાઈવર, કોર કંટેક્સ્ટ, લૂપ વેક હેન્ડલ મેળવો, અથવા કંટેક્સ્ટમાં પ્રવેશ કરો.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: ટાસ્ક derive કરો, બ્લોકિંગ કલોઝર સબમિટ કરો, પૂલ સર્જિત થવા પહેલાં તેનું કન્ફિગ સેટ કરો.
- `register_reclaim`, `unregister_reclaim`: 1 Hz રિક્લેમ હૂક ઉમેરો/હટાવો.
- `block_on`: રૂટ future ને ડ્રાઇવ કરે છે. દરેક રાઉન્ડની શરૂઆતમાં ક્રોસ-કોર ટિકિટો ખાલી કરે છે, ટાઇમિંગ વ્હીલ અને રિક્લેમ ટિક આગળ વધારે છે, અને કોઓપરેટિવ બજેટનો એક રાઉન્ડ ચલાવે છે; સિંગલ-કોર ફાસ્ટ પાથ સ્થાનિક ક્યૂ, બાકી ટિકિટો અથવા રૂટ વેકમાં હજુ કામ બાકી હોય તો સીધો આગલા રાઉન્ડમાં જાય છે, અને ત્રણેય ખાલી હોય ત્યારે જ રાહ જુએ છે. કોઈ ટાઇમર ન હોય અને ડ્રાઇવરનું `has_dirty_reclaim()` ખોટું હોય ત્યારે `None` પાસ કરીને અનંત સમય માટે બ્લોક થાય છે, અન્યથા સૌથી નજીકની ડેડલાઇન મુજબ મર્યાદિત રાહ જુએ છે. સ્થાનિક ક્યૂ ખાલી છે કે નહીં તે નક્કી કરવા માટે ફક્ત લંબાઈનો કાઉન્ટર વાંચવામાં આવે છે, રેડી રિંગ સ્કેન કરવામાં આવતી નથી. પોતે ડ્રાઇવ કરતા future ની અંદર ફરીથી પ્રવેશ કરવો એ સીધી ભૂલ આપે છે.
- `Clock` અને `LocalSpawn` અમલ કરે છે; ડેસ્ટ્રક્ટર નિશ્ચિત ક્રમે સિગ્નલો બંધ કરે, ટાસ્કો રદ કરે, વર્કર થ્રેડો જોડે અને ડ્રાઈવર રિલીઝ કરે.

`SystemClock` `Instant` ને મૂળ તરીકે લે છે, રીડિંગ મોનોટોનિક નાનોસેકન્ડ છે, સિસ્ટમ સ્લીપ ટાઈમ બાદ કરેલ છે.

### કોર કંટેક્સ્ટ અને ટાસ્ક

`CoreContext` રીડી ક્યૂ, સક્રિય ટાસ્ક ટેબલ, ટાઈમ વ્હીલ, ક્રોસ-કોર ટિકિટ ઇનબોક્સ અને બ્લોકિંગ પૂલ ધરાવે છે.

- `new`, `with_now_ns`: શૂન્ય અથવા આપેલ રીડિંગથી સર્જિત કરો.
- `enter`: કંટેક્સ્ટમાં પ્રવેશ કરો ગાર્ડ ડેસ્ટ્રક્ટ થાય ત્યાં સુધી; `spawn` ટાસ્ક derive કરે.
- `drive_budget`, `drive_until_idle`, `drain_remote`: એક કોઓપરેટિવ બજેટ પાસ ચલાવો, આઈડલ સુધી ચલાવો, અથવા ફક્ત રિમોટ ટિકિટો પ્રોસ કરો.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: ટાઈમલાઇન પ્રગતિ અને પૂછપરંઘ.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` ઝેર-એલોકેશન રીડી ક્યૂ છે, `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` અને લેન્થ ક્વેરી પ્રદાન કરે છે; `drive_budget` `DriveStat { polled, has_more }` પરત કરે છે. ફિક્સેડ શેપ `L1_RING_CAP`, `LIFO_STREAK_MAX` અને `COOP_BUDGET` કન્સ્ટન્ટ્સ વર્ણવે છે.

`spawn_local` અને `try_spawn_local` વર્તમાન એન્ટર કરેલા કંટેક્સ્ટમાં ટાસ્ક derive કરે; `yield_now` એક વાર યીલ્ડ કરે અને રીસ્કેડ્યુલિંગ FIFO ઝડ પર સોંપે. `RawTask` અને `LocalWakeHandle` ટાસ્ક-લેવલ સ્કેડ્યુલિંગ, કેન્સલ, વેક અને જોઈન પ્રદાન કરે; `TaskSched` ટાસ્ક દ્વારા ધરાવવામાં આવતો સ્કેડ્યુલર કોન્ટ્રાક્ટ છે, `TaskHdr` ફિક્સેડ 56 બાઈટ ટાસ્ક હેડ છે, `current_owner_id` વર્તમાન થ્રેડનો એક્સક્લુસિવ નંબર પરત કરે.

`JoinHandle<T>` `Future<Output = io::Result<T>>` અમલ કરે છે, `is_finished`, `cancel`, `detach` અને `abort` પ્રદાન કરે છે. `JoinResultExt` પરિણામ પર `exec_error`, `is_cancelled`, `is_panicked` અને `unwrap_or_cancel` પ્રદાન કરે છે, જેથી કેન્સલેશન અને પેનિકનું વેરિયન્ટ પ્રક્રિયા કરી શકાય.

### ટાઈમિંગ

`TimerWheel` ચાર-સ્તર બિટમાપ ટાઈમ વ્હીલ છે; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` મોન્ટેશન, નિષ્ક્રિય, પ્રગતિ અને પૂછપરંઘને ઢાળે છે; `TOTAL_SLOT`, `WHEEL_SPAN` અને `NS_PER_TICK` તેનું ફિક્સેડ સ્કેલ વર્ણવે છે.

`sleep` અને `sleep_until` નેસ્ટેડ `TimerNode` ધરાવતું `Sleep` પરત કરે છે, કોઈ મેમરી એલોકેટ થતી નથી; `timeout` અને `timeout_at` `Timeout<F>` પરત કરે છે, ટાઈમઆઉટ `Elapsed` રિપોર્ટ કરે છે; `interval` `Interval` પરત કરે છે, `tick` પિરિયોડ પ્રમાણે પ્રગતિ કરે અને બેકલોગ્ડ બીટ skip કરે છે. `Deadline` `Instant` અથવા નાનોસેકન્ડ રીડિંગ સ્વીકારે છે.

`register_reclaim`, `try_register_reclaim` અને `unregister_reclaim` એન્ટર કરેલા કંટેક્સ્ટના 1 Hz રિક્લેમ હૂકો વહીવટ કરે છે, પિરિયોડ `RECLAIM_INTERVAL_NS` છે; `TimerStat { fired, reclaimed }` એક એડવન્સમાં ફાયર થયેલા નોડોની સંખ્યા અને ચલાવેલા હૂકોની સંખ્યા રિપોર્ટ કરે છે.

### બ્લોકિંગ પૂલ

`BlockingPool` પ્રથમ `spawn` પર જ પ્રથમ વર્કર થ્રેડ સર્જિત કરે છે; `idle_timeout` જેવું આઈડલ થયેલા થ્રેડ પોતે બહાર નીકળે છે.

- `new`, `with_wake`: વેક સોર્સ વગર અથવા સાથે સર્જિત કરો.
- `spawn`: કલોઝર સબમિટ કરો અને `BlockingHandle<R>` પરત કરો.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: કાઉન્ટો નિરીક્ષણ કરો અથવા પૂલ બંધ કરો.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: ડિફોલ્ટ ઉપરી મર્યાદા `DEFAULT_MAX_THREAD`, ડિફોલ્ટ આઈડલ `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>` અમલ કરે છે, `is_finished`, `cancel` અને `abort` પ્રદાન કરે છે; હેન્ડલ કાઢી નાખવાથી ટાસ્ક રદ થાય છે.
- `spawn_blocking` અને `try_spawn_blocking`: વર્તમાન એન્ટર કરેલા કંટેક્સ્ટમાં કલોઝર સબમિટ કરો.

### ક્રોસ-કોર વેક અને એરર

`WakeDrainQueue` એક્સક્લુસિવ થ્રેડ પાસે ટિકિટ ઇનબોક્સ છે; `set_remote_wake` લૂપ વેક સોર્સ સ્થાપિત કરે છે; `WakeReturn` રિમોટ થ્રેડને આપવામાં આવતું પ્રોડ્યુસર હેન્ડલ છે; `WakerRef` બોરોડ અને કાઉન્ટ વધારતું નથી વેકર છે.

દરેક કોર કંટેક્સ્ટનું ઇનબોક્સ એક્સક્લુસિવ થ્રેડ અને કંટેક્સ્ટ નંબર પ્રમાણે શેર્ડ રજિસ્ટ્રીમાં નોંધાયેલું છે; ટાસ્ક ટિકિટ ફીટબેક પર જ નંબર પ્રમાણે પ્રોડ્યુસર હેન્ડલ મેળવે છે. ઇનબોક્સ બંધ થાય ત્યારે જ રજિસ્ટ્રીમાંથી દૂર થાય છે; વિલત ટિકિટો સેન્ડર દ્વારા ઓન-સ્પોટ રિલીઝ થાય છે.

`ExecError` ટાસ્ક કેન્સલ, ટાસ્ક પેનિક, એક્ઝિક્યુટર અભાવ અને એક્ઝિક્યુટર બંધ હોવાને તફાવત કરે છે, અને `std::io::Error` માં રૂપાંતરિત થઈ શકે છે.
