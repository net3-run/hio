[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Kiini cha utawanyaji cha kiini kimoja cha hio. Thread moja ya mfumo wa uendeshaji hushikilia pekee kiini kimoja cha utekelezaji; majukumu, wila ya kuthibiti, gurudumu la muda na pwani ya ukandamizaji vyote vina uulnaje wake; njia ya haraka ya utawanyaji haiwezi kufunga wala kupeleka agizo la atomi.

Inatoa vichungu vitatu kwa ngazi za juu: kutengeneza na kusema jukumu, kusema jukumu kwa kufuata muda wa mwisho, na kumpa thread za nje ya kiini vitendo vya ukandamizaji. Matukio ya kumaliza yanatuma na drivua ya kuita; hivyo kiini kimoja hiki kinaweza kuendesha juu ya drivua halisi ya jukumu pamoja na kizuizi cha ukarimu cha kumbukumbu.

## Sifa Kuu

- Mchakato wa marejeo wenye upendeleo: kichwa cha jukumu cha baibaiti 56 kinatumia mchakato wa kawaida katika thread ya mwenendo; wale tu wanakopwa wakii wa kusema wanaendelea na kuingia na kufuata; kusema ndani, kukopwa na kutoa ni maandishi ya kawaida.
- Majukumu hayashiki marejeo: majukumu yanayotokana na muktadha wa kiini hurekodi thread iliyo na mwenendo na namba ya muktadha tu; kutengeneza na kutoa kila moja inapunguza mchakato wa marejeo mara moja; sanduku ya kuleta haina uwezo wa kufuata namba mpaka tikiti zija.
- Wila ya kuthibiti isiyo na utumwaji: mzunguko thabiti wa KB 2 unashikilia kumbukumbu ya L1; kuna nafasi moja ya kusema wa karibuni na mnyororo wa kuongezeka unaoingiliza sehemu za kichwa cha jukumu. Baada ya mawimbi makubwa kugauza, wila hupunguka hadi kiasi thabiti.
- Muda thabiti: gurudumu la muda la ramani ya bitu la ngazi nne lenye nafasi 64 linatumia KB 4; muda wa kufuata wa mwisho hupatwa kwa mzunguko wa ramani ya bitu na kuzungusha baibaiti za mwisho; nafasi tupu zote hazitumiwi.
- Urejeleshi wa kumbukumbu isiyo tumika: nguzi ya urejeleshi ya Hz 1 inasonga pamoja na mzunguko; kundi la nafasi, pwani ya kumbukumbu au drivua wanaweza kurejea kumbukumbu halisi isiyo tumika kwa njia hii, bila jukumu la maalum la muda.
- Mwito wa pwani ya ukandamizaji uliochoka: jukumu la kwanza la ukandamizaji ndilo linalotengeneza thread ya kazi; baada ya muda wa kushindwa wa ukungu, thread inatoka yenyewe; viini visivyo na uwezo wa ukandamizaji havitoi thread zisizopunguzwa.
- Kupunguzwa kwa mpangilio: kitekelezaji hufunga kwanza kusema mizizi, kisha hutenga majukumu yanayotumika, haifai gurudumu la muda, huunganisha thread za kazi, na hupunguzia drivua kwa mwisho; kisio cha kufuata hushika tu ishara zilizo punguzwa.

## Mpangilio wa faili

| Faili                   | Maandishi                                                                                                   |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Mfano wa jumla ya kumbukumbu na usafirishaji wa vifungo vya umma.                                           |
| `src/task.rs`           | Kichwa cha jukumu, mchakato wa marejeo wenye upendeleo, mashine ya hali na mfungo wa asili wa jukumu.       |
| `src/waker.rs`          | Kundi la kusema la njia mbili, kitawezao cha kuletwa na sanduku ya kuleta ya tikiti za kiini nyingine.      |
| `src/queue.rs`          | Mzunguko wa kuthibiti, mnyororo wa kuongezeka, bajeti ya ushirikiano na muktadha wa kiini.                  |
| `src/timer.rs`          | Gurudumu la muda, vichujio vya kupumzika na kufikia muda wa mwisho, muda wa kurudia na nguzi za urejeleshi. |
| `src/blocking.rs`       | Pwani ya thread za ukandamizaji inayotengenezwa kulingana na hitaji na inayotoka wakati wa ukungu.          |
| `src/exec.rs`           | Mzunguko wa kitekelezaji, saa ya mfumo na mpangilio wa kupungua.                                            |
| `src/join.rs`           | Mfungo wa kuunganisha jukumu na kuongeza matokeo.                                                           |
| `src/error.rs`          | Sababu za kushindwa kwa jukumu.                                                                             |
| `examples/exec_loop.rs` | Mfano kamili: kutengeneza jukumu, kupa nafasi, muda, ukandamizaji na safisho wakati wa kupungua.            |

## Matumizi na Vifungo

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

Mfano kamili umeriacho kwenye `examples/exec_loop.rs`, unafanya kazi juu ya kizuizi cha ukarimu cha kumbukumbu.

## Vifungo

### Kitekelezaji

`Executor<D, C = SystemClock>` hushikisha muktadha wa kiini na drivua pamoja.

- `new`, `with_driver_clock`, `with_clock`: kutengeneza kwa saa ya mfumo, saa ya hivyo mwenyewe ya drivua au saa yoyote.
- `driver`, `ctx`, `local_wake`, `enter`: kupata drivua, muktadha wa kiini, mfungo wa kusema mzunguko, au kuingia muktadhani.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: kutengeneza jukumu, kuwasilisha kifungo cha ukandamizaji, na kurekebisha muundo wa pwani kabla ya kuzitengeneza.
- `register_reclaim`, `unregister_reclaim`: kuongeza au kuondoa nguzi ya urejeleshi ya Hz 1.
- `block_on`: Inaendesha future ya msingi. Kila mzunguko huanza kwa kufuta tikiti za kati za kiini, kuendeleza duara la muda na mzuzi wa kurejesha, kutekeleza mzunguko mmoja wa bajeti ya ushirikiano; njia ya haraka ya kiini kimoja ikiwa msururu wa ndani, tikiti zisizokamilika au kusemwa kwa msingi bado kuna kazi, huingia moja kwa moja mzunguko unaofuata, na inasubiri tu pale zote tatu ziko tupu. Ikiwa hakuna kupanga na `has_dirty_reclaim()` ya mwendesha inakuwata, ingiza `None` ili kukamata bila mwisho; labda subiri kwa kiwango kwa muda wa mwisho unaokaribiana. Uthibitisho wa msururu tupu wa ndani hutazama hesabu ya urefu pekee, haiangalie mzunguko wa wadai. Kuingia tena ndani ya future iliyosaiwa na yenyewe hutoa hitilafu mara moja.
- Inatekeleza `Clock` 与 `LocalSpawn`；kupunguza kwa mpangilio thabiti hufisha ishara、hufuta majukumu、huunganisha thread za kazi na kutoa drivua。

`SystemClock` hutumia `Instant` kama chanzo, masomo ni nanosekendi zinazoendelea, na zimeondoa muda wa kupumzika wa mfumo.

### Muktadha wa Kiini na Majukumu

`CoreContext` hushika wila ya kuthibiti, kundi la majukumu yanayotumika, gurudumu la muda, sanduku ya kuleta ya tikiti za kiini nyingine na pwani ya ukandamizaji.

- `new`, `with_now_ns`: kutengeneza kutoka sifuri au chaguo iliyopewa.
- `enter`: kuingia muktadhani hadi kizuizi kipungue; `spawn` hutengeneza jukumu.
- `drive_budget`, `drive_until_idle`, `drain_remote`: kufanya mzunguko wa bajeti ya ushirikiano, kumwaga hadi ukungu, au kutumia tikiti za nje tu.
- `advance_time`、`now_ns`、`next_deadline_ns`、`next_wakeup_ns`、`set_clock_anchor`：kusonga na kuuliza mstari wa muda。
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` ni wila ya kuthibiti isiyo na utumwaji, inatoa `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` na kupima urefu; `drive_budget` hurudi `DriveStat { polled, has_more }`. Umbo thabiti linaeleweka kwa `L1_RING_CAP`, `LIFO_STREAK_MAX` na `COOP_BUDGET`.

`spawn_local` na `try_spawn_local` hutengeneza majukumu kwa muktadha ulioingiliwa sasa; `yield_now` hupa nafasi mara moja na hupeleka upanga kwenye upande wa FIFO. `RawTask` na `LocalWakeHandle` hutoa utawanyaji wa ngazi ya jukumu, kufuta, kusema na kuunganisha; `TaskSched` ni ahadi ya utawanyaji inayoshikwa na jukumu, `TaskHdr` ni kichwa cha jukumu cha baibaiti 56, `current_owner_id` hurudi namba ya mwenendo ya thread ya sasa.

`JoinHandle<T>` inatekeleza `Future<Output = io::Result<T>>`, inatoa `is_finished`, `cancel`, `detach` na `abort`. `JoinResultExt` inatoa `exec_error`, `is_cancelled`, `is_panicked` na `unwrap_or_cancel` kwenye matokeo, kuruhusu tofauti kati ya kufuta na kushindwa.

### Muda

`TimerWheel` ni gurudumu la muda la ramani ya bitu la ngazi nne; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` hufichua kutuma, kutoroa, kusonga na kuuliza; `TOTAL_SLOT`, `WHEEL_SPAN` na `NS_PER_TICK` haelezea vipimo vyake thabiti.

`sleep` na `sleep_until` hurudi `Sleep` yenye `TimerNode` ndani, haitumi kumbukumbu; `timeout` na `timeout_at` hurudi `Timeout<F>`, kufikia muda huripoti `Elapsed`; `interval` hurudi `Interval`, `tick` husonga kwa mzunguko na hupita vichujio vilivyonakiliwa. `Deadline` hukubali `Instant` au masomo ya nanosekendi.

`register_reclaim`, `try_register_reclaim` na `unregister_reclaim` hudhibiti nguzi za urejeleshi za Hz 1 zinazoingia muktadhani, kipindi ni `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` hutoa ripoti ya idadi ya nodi zilizokatazwa na nguzi zilizofanyika katika kusonga moja.

### Pwani ya Ukandamizaji

`BlockingPool` inatengeneza thread ya kazi ya kwanza wakati wa `spawn` ya kwanza; thread zilizokita `idle_timeout` zinatoa yenyewe.

- `new`, `with_wake`: kutengeneza bila au na chanzo cha kusema mzunguko.
- `spawn`: kuwasilisha kifungo na kurudi `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: kutazama hesabu au kufunga pwani.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: kipimo cha juu cha awali ni `DEFAULT_MAX_THREAD`, ukungu wa awali ni `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` inatekeleza `Future<Output = io::Result<R>>`, inatoa `is_finished`, `cancel` na `abort`; kupoteza mfungo ni kufuta jukumu.
- `spawn_blocking` na `try_spawn_blocking`: kuwasilisha kifungo kwa muktadha ulioingiliwa sasa.

### Kusema Kati ya Viini na Makosa

`WakeDrainQueue` ni sanduku ya kuleta ya tikiti upande wa thread ya mwenendo; `set_remote_wake` huweka chanzo cha kusema mzunguko; `WakeReturn` ni mfungo wa mhasiri unaopelekwa kwa thread ya nje; `WakerRef` ni kitawezao cha kuletwa ambacho haziengesi mchakato wa marejeo.

Sanduku ya kuleta ya kila muktadha wa kiini hurajisajili kwenye kumbukumbu ya vifungu kwa thread ya mwenendo na namba ya muktadha，jika jukumu linaporudi tikiti ndipo mfungo wa mhasiri unachukuliwa kwa namba。Sanduku hufutwa tu inapofungwa，tikiti zilizofika msingino zinatolewa na mpelekezi mahali pamoja。

`ExecError` inatofautisha kufuta jukumu, kushindwa kwa jukumu, kutokuwepo kwa kitekelezaji na kitekelezaji kilichofungwa, na inaweza kubadilishwa kwenda `std::io::Error`.
