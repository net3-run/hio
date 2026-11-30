[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio vienkodola plānošanas kodols. Viena darbības sistēmas pavediens ekskluzīvi apņem vienu izpildes kodolu; uzdevumi, gatavības rindas, laika ripas un bloķējošo uzdevumu bākas visiem pieder šim pavedienam. Plānošanas karajā ceļā nav bloku, un netiek izdotas atomāras komandas.

Augšslāņiem tas sniedz trīs lietas: izveidot un pamodīt uzdevumu, pamodīt uzdevumu atbilstoši galvenajam laikam un pārsniegt bloķējošos izsaukumus pavedieniem ārpus kodola. Pabeigšanas notikumi tiek piegādāti no izsauceša vadītāja, tāpēc tas pats kodols strādā gan reālos platformas vadītājos, gan tīri atmiņā balstītos deterministiskos testu backendos.

## Galvenās īpašības

- Nobīdīta atsauces skaitīšana: 56 baitu uzdevuma galva īpašnieka pavedienā izmanto parasto skaitītāju; tikai starpkodolu klonētie pamodinātāji izmanto attālās skaitīšanas ceļu; lokālā pamodināšana, klonēšana un atbrīvošana ir parastas lasīšanas-rakstīšanas operācijas.
- Uzdevumi nesatur atsauces: uzdevumi, kas izveidoti caur kodola kontekstu, reģistrē tikai piederības pavedieni un konteksta numuru; ģenerēšanā un atbrīvošanā katra atkrīt viena atsauces skaitīšana; ienākošā pasta kaste atrod objektu pēc numura tikai tad, kad biļetes plūst atpakaļ.
- Nulles allokācijas gatavības rinda: 2 KB fiksēts gredzens pastāvīgi atrodas L1 kešatmiņā; papildus viena pēdējā pamodināta slotu un ieplūstošs pārpilnības saistītais saraksts, kas atkārtoti izmanto uzdevuma galvas laukus; pēc krītes rinda atgriežas pie fiksēta aizņemtuma.
- Konstantā laika sinhronizācija: četrlīmeņu 64 slotu bitmapas laika ripa aizņem kopā 4 KB; nākamais galvenais laiks tiek noteikts ar vienu bitmapas rotāciju un kailo nullu skaitīšanu, tukšie sloti tiek pilnībā izlaisti.
- Bezdarbības atmiņas atgriešana: 1 Hz atgriešanas āķis virzās līdzi cilpai; slotu tabulas, buferu bākas vai vadītāji var izmantot šo, lai atgrieztu bezdarbīgo fizisko atmiņu, nevajagoties veltītam periodiskam uzdevumam.
- Lāza sākuma bloķējošā bāka: darba pavediens tiek izveidots tikai pie pirmā bloķējošā uzdevuma; bezdarbības laika beigās pavediens pats beidzas; kodoli, kas neizmanto bloķējošās iespējas, nesatur paliekamos pavedienus.
- Kārtīga slēgšana: izpildītājs vispirms aizver saknes pamodināšanu, tad atceļ aktīvos uzdevumus, notīra laika ripu, apvieno darba pavedienus un visbeidzot atbrīvo vadītāju; aizkavēta pamodināšana trāpa tikai jau aizvērtajam signālam.

## Failu izkārtojums

| Fails                   | Saturs                                                                                                |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pakas līmeņa apkopojums un publisko saskarņu eksports.                                                |
| `src/task.rs`           | Uzdevuma galva, nobīdītā atsauces skaitīšana, stāvokļu mašīna un izejas uzdevuma roka.                |
| `src/waker.rs`          | Dubultceļa pamodināšanas tabula, aizgūtais pamodinātājs un starpkodolu biļešu ienākošā pasta kaste.   |
| `src/queue.rs`          | Gatavības gredzens, pārpilnības saistītais saraksts, sadarbības budžets un kodola konteksts.          |
| `src/timer.rs`          | Laika ripa, gulēšanas un laika beigu primitīvi, periodiskā sinhronizācija un atgriešanas āķi.         |
| `src/blocking.rs`       | Bloķējošo pavedienu bāka, kas izveidota pēc pieprasījuma un kuras bezdarbības beigās pavedieni iziet. |
| `src/exec.rs`           | Izpildītāja cilpa, sistēmas pulkstenis un slēgšanas secība.                                           |
| `src/join.rs`           | Uzdevuma savienojuma roka un rezultāta paplašinājumi.                                                 |
| `src/error.rs`          | Uzdevuma kļūdu iemesli.                                                                               |
| `examples/exec_loop.rs` | Pilns paraugs: uzdevumu izveide, atlīdzīšana, sinhronizācija, bloķēšana un tīrīšana slēgšanas laikā.  |

## Lietošana un saskarnes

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

Pilnu paraugu skatīt `examples/exec_loop.rs`; tas darbojas deterministiskā testu backendā.

## Saskarnes

### Izpildītājs

`Executor<D, C = SystemClock>` sasaista kodola kontekstu ar vadītāju.

- `new`, `with_driver_clock`, `with_clock`: izveido attiecīgi ar sistēmas pulksteni, vadītāja paša pulksteni vai jebkuru pulksteni.
- `driver`, `ctx`, `local_wake`, `enter`: iegūt vadītāju, kodola kontekstu, cilpas pamodināšanas roka vai ienākt kontekstā.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: izveidot uzdevumu, iesniegt bloķējošu slēdzeni, iestatīt tā konfigurāciju pirms bākas izveides.
- `register_reclaim`, `unregister_reclaim`: pievienot vai noņemt 1 Hz atgriešanas āķi.
- `block_on`：dzīkina saknes future. Katrā aplī vispirms iztīra starpdodzes pavadījumus, attīsta laika riņķa mehānismu un atgūšanas taktu, izpilda vienu sadarbības budžeta apli; vienpusdodzes ātrā ceļa gadījumā, ja lokālajā rindā, gaidāmajos pavadījumos vai saknes modinājumā joprojām ir darbs, tieši pāriet uz nākamo apli — gaida tikai tad, ja visi trīs ir tukši. Ja nav plānotāju un dzinējam `has_dirty_reclaim()` ir nepaties, pāriet `None`, lai bezgalīgi bloķētu; pretējā gadījumā ierobežoti gaida saskaņā ar tuvāko termiņu. Lokālās tukšās rindas pārbaude tikai lasa garuma skaitītāju, neskane gatavības gredzenu. Atkārtota iesaiste paša dzīvinātā future iekšā tieši izraisīs kļūdu.
- Implementē `Clock` un `LocalSpawn`; destruktors fiksētā secībā aizver signālu, atceļ uzdevumus, apvieno darba pavedienus un atbrīvo vadītāju.

`SystemClock` izmanto `Instant` kā izskatpunktu; nolasījumi ir monotoni nanosekundes, izslēdzot sistēmas miega laiku.

### Kodola konteksts un uzdevumi

`CoreContext` satur gatavības rindu, aktīvo uzdevumu tabulu, laika ripu, starpkodolu biļešu ienākošo pasta kastīti un bloķējošo bāku.

- `new`, `with_now_ns`: izveido no nulles vai no dotā nolasījuma.
- `enter`: ienāk kontekstā, līdz sargs tiek destruēts; `spawn` izveido uzdevumu.
- `drive_budget`, `drive_until_idle`, `drain_remote`: izpilda viena sadarbības budžeta kārta, darbojas līdz bezdarbībai vai apstrādā tikai attālās biļetes.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: laika līnijas pārvietošana un vaicāšana.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` ir nulles allokācijas gatavības rinda, kas nodrošina `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` un garuma nolasīšanu; `drive_budget` atgriež `DriveStat { polled, has_more }`. Fiksēto formu apraksta konstantes `L1_RING_CAP`, `LIFO_STREAK_MAX` un `COOP_BUDGET`.

`spawn_local` un `try_spawn_local` izveido uzdevumus pašreizēajā ienāktajā kontekstā; `yield_now` atlīdz vienu reizi un nodod pārkārtošanu FIFO galā. `RawTask` un `LocalWakeHandle` sniedz uzdevuma līmeņa plānošanu, atcelšanu, pamodināšanu un savienojumu; `TaskSched` ir uzdevuma nesamais plānotāja līgums, `TaskHdr` ir fiksēta 56 baitu uzdevuma galva, `current_owner_id` atgriež pašreizējā pavediena īpašnieka numuru.

`JoinHandle<T>` implementē `Future<Output = io::Result<T>>`, nodrošojot `is_finished`, `cancel`, `detach` un `abort`. `JoinResultExt` rezultātā nodrošina `exec_error`, `is_cancelled`, `is_panicked` un `unwrap_or_cancel`, ļaujot atcelšanu un paniku apstrādāt atsevišķi.

### Sinhronizācija

`TimerWheel` ir četrlīmeņu bitmapas laika ripa; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` seg piekārtošanu, atsaukšanu, pārvietošanu un nolasīšanu; `TOTAL_SLOT`, `WHEEL_SPAN` un `NS_PER_TICK` apraksta tās fiksēto mērogā.

`sleep` un `sleep_until` atgriež `Sleep` ar iekļautu `TimerNode`, nealokējot atmiņu; `timeout` un `timeout_at` atgriež `Timeout<F>`, laika beigu gadījumā ziņo `Elapsed`; `interval` atgriež `Interval`, `tick` virza cikliski un izlaiž uzkrātos ritmus. `Deadline` pieņem `Instant` vai nanosekунdu nolasījumu.

`register_reclaim`, `try_register_reclaim` un `unregister_reclaim` pārvalda 1 Hz atgriešanas āķus, kas ienāk kontekstā; periods ir `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` ziņo par viena pārvietošanās kārta izpildīto mezglu un āķu skaitu.

### Bloķējošā bāka

`BlockingPool` izveido pirmo darba pavedieni tikai pirmajā `spawn`; pavedieni, kuru bezdarbība pārsniedz `idle_timeout`, paši iziet.

- `new`, `with_wake`: izveido bez vai ar cilpas pamodināšanas avotu.
- `spawn`: iesniedz slēdzeni un atgriež `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: novērot skaitītājus vai aizvērt bāku.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: noklusējuma augšējā robeža `DEFAULT_MAX_THREAD`, noklusējuma bezdarbība `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementē `Future<Output = io::Result<R>>`, nodrošojot `is_finished`, `cancel` un `abort`; rokas pamešana atceļ uzdevumu.
- `spawn_blocking` un `try_spawn_blocking`: iesniedz slēdzeni pašreizēajā ienāktajā kontekstā.

### Starpkodolu pamodināšana un kļūdas

`WakeDrainQueue` ir īpašnieka pavediena puses biļešu ienākošā pasta kaste; `set_remote_wake` uzstāto cilpas pamodināšanas avotu; `WakeReturn` ir ražotāja roka, ko nodod attālajam pavedienam; `WakerRef` ir aizgūts pamodinātājs, kas nepalielina skaitītāju.

Katras kodola konteksta ienākošā pasta kaste ir reģistrēta šķērto reģistrā pēc īpašnieka pavediena un konteksta numura; ražotāja roka tiek ņemta pēc numura tikai tad, kad biļetes plūst atpakaļ. Ienākošā pasta kaste tiek dzēsta tikai slēgšanas laikā; aizkavētas biļetes nosūtītājs atbrīvo uz vietas.

`ExecError` atšķir uzdevuma atcelšanu, uzdevuma paniku, trūkstošu izpildītāju un aizvērtu izpildītāju, un to var pārvērst par `std::io::Error`.
