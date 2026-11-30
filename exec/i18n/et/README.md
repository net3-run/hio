[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio ühetuumne skedelemistuum. Üks operatsüsteemi lõik hõivab erandita ühte teostussõlme; ülesanded, valmisolekujärjekord, ajakeres ja blokeerimispaak kuuluvad kõik sellele lõigile. Skedelemise soojal teel ei kasutata lukke ega atomikaalseid juhiseid.

Ülemistele kihtidele pakub kolme asja: ülesande loomine ja äratus, ülesande äratus tähtajaga ja blokeeritud kõude edastamine tuumavälisele lõigile. Lõpustused saadab kutsumise draiver, seega sama tuum töötab nii tõelise platvormi draiveriga kui ka puhtalt mälu põhise deterministliku testimise tagaküliga.

## Tuumajõud

- Ebasümmeetriline viidete lugur: 56-baайtes ülesandepäi kasutab omaniku lõik tavapärast lugurit; ainult tuumadevahelise klooniga ärataja käib kaugluguri kaudu, kohalik äratus, kloonimine ja vabastamine on tavalised lugemiskirjutamised.
- Ülesanded ei hoi viidete: tuumakontekstis tuletatud ülesanded registreerivad ainult omaniku lõigu ja kontekstikoode; loomine ja vabastamine vajavad viidete lugurist kord vähem; postkast leiab märgi numbre järgi alles siis, kui märk tagasi jõuab.
- Nullalocatsiooniga valmisolekujärjekord: 2 KB fikseeritud rõngas püsib esimese taseme mälus; lisaks on üks viimase äratuse kott ja intrusiivne ülevoolulaulkett, mis taaskasutab ülesandepäi väljasid. Tipulaadngu taandudes naaseb järjekord fikseeritud mahu juurde.
- Konstantse ajaga ajastus: neljatase 64-koti bittimustriga ajakeres hõivab kokku 4 KB; järgmine tähtaeg leiab bittimustriga pööramisega ja lõpuploki lugemisega ühe operatsiooniga, tühjad kotid jäetakse kõrvale.
- Vabade mälude taastamine: 1 Hz taastamishaak liigub tsükli edenedes; kottitabel, puferpaak või draiver saab sellega vaba füüsilist mälu tagasi anda, spetsiaalse ajastatud ülesandeta.
- Aeglase käivitusega blokeerimispaak: esimene blokeeriv ülesanne loob töötraadi; vabaoleku ajaväljajäämisel lõik väljub ise; tuumad, mis ei kasuta blokeerimist, ei jäta lõike alles.
- Järjestatud sulgemine: teostaja sulgeb algusärataja, seejärel tühistab aktiivsed ülesanded, tühjendab ajakeresi, koondab töötraadi ja alles siis vabastab draiveri; hilinenud äratus tabab ainult juba suletud signaali.

## Failide paigutus

| Fail                    | Sisaldus                                                                                                  |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Paka üldine kirjeldus ja avaliku liidese väljaviimine.                                                    |
| `src/task.rs`           | Ülesandepäi, ebasümmeetriline viidete lugur, olekumasin ja toore ülesande käsi.                           |
| `src/waker.rs`          | Kahe teega äratustabel, laenatud ärataja ja tuumadevaheliste märkide postkast.                            |
| `src/queue.rs`          | Valmisolekurõngas, ülevoolulaulkett, koostöö eelarve ja tuumakontekst.                                    |
| `src/timer.rs`          | Ajakeres, uni ja ajaväljajäämuse primitiivid, tsükliline ajastus ja taastamishaak.                        |
| `src/blocking.rs`       | Vajadusel loodav, vabaolekus väljuv blokeerimispaak.                                                      |
| `src/exec.rs`           | Teostaja tsükkel, süsteemikell ja sulgemise järjekord.                                                    |
| `src/join.rs`           | Ülesande ühendamise käsi ja tulemuse laiendus.                                                            |
| `src/error.rs`          | Ülesande edu käitluse põhjused.                                                                           |
| `examples/exec_loop.rs` | Täielik demonstreerimine: ülesande tuletamine, loovutus, ajastus, blokeerimine ja sulgemisel koristamine. |

## Kasutamine ja liidesed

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

Täieliku demonstreerimise leiate `examples/exec_loop.rs`-st; see töötab deterministliku testimise tagaküliga.

## Liidesed

### Teostaja

`Executor<D, C = SystemClock>` sidub ühe tuumakonteksti ja ühe draiveri kokku.

- `new`, `with_driver_clock`, `with_clock`: konstrueerib vastavalt süsteemikella, draiveri enda kella või suvalise kella põhjal.
- `driver`, `ctx`, `local_wake`, `enter`: taustab draiveri, tuumakonteksti, tsükli ärataja käsi või astub kontekstisse.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: tuletava ülesande, esitab blokeeriva sulgefunktsiooni, seadistab paagi konfiguratsiooni enne selle loomist.
- `register_reclaim`, `unregister_reclaim`: lisab või eemaldab 1 Hz taastamishaake.
- `block_on`：juhib juur-future'd. Iga vooru alguses tühjendatakse tuumadevahelised piletid, edasi liigutatakse ajaarattat ja vabastamistakti ning käsitatakse üks koostööeelarve voor; ühetuumalise kiirtee puhul siseneb järgmisse vooru otse, kui kohalikus jadas, ootlikes piletes või juure ärates on endiselt tööd, ning alles siis, kui kõik kolm on tühjad, oodatakse. Kui ajastuseta on ja juhi `has_dirty_reclaim()` on vale, edastatakse `None` lõpmatuks blokeerumiseks; muidu oodatakse piiratud aega vastavalt lähimale tähtaega. Kohaliku tühja jada kontroll loeb ainult pikkusloendurit, ei skannita valmisringi. Taassisestumine iseenda juhitavas futures põhjustab otse viga.
- Rakendab `Clock`i ja `LocalSpawn`i; lõpetamine sulgeb signaali, tühistab ülesanded, koondab töötraadi ja vabastab draiveri fikseeritud järjekorras.

`SystemClock` kasutab alguspunktina `Instant`i; lugemine on monotoonselt nanosekundites, süsteemikatse aeg on välistatud.

### Tuumakontekst ja ülesanded

`CoreContext` hoiab valmisolekujärjekorda, aktiivsete ülesannete tabelit, ajakeresi, tuumadevaheliste märkide postkasti ja blokeerimispaaki.

- `new`, `with_now_ns`: loob nullist või antud lugemist kasutades.
- `enter`: astub kontekstisse kuni kaitsja lõpetamiseni; `spawn` tuletava ülesande.
- `drive_budget`, `drive_until_idle`, `drain_remote`: täidab ühe koostöö eelarve vooru, töötab kuni vabaolekuni või käsitleb ainult kaugusmärke.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: liigutab ja pärib ajajoonet.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` on nullalocatsiooniga valmisolekujärjekord, mis pakub `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` ja pikkuse pärimist; `drive_budget` tagastab `DriveStat { polled, has_more }`. Fikseeritud kuju kirjeldavad konstandid `L1_RING_CAP`, `LIFO_STREAK_MAX` ja `COOP_BUDGET`.

`spawn_local` ja `try_spawn_local` tuletavad ülesandi kehtiva kontekstisse; `yield_now` loovutab ühe korda ja annab ümberjärjestuse edasi FIFO otsale. `RawTask` ja `LocalWakeHandle` pakuvad ülesandetaseme skedelemist, tühistamist, äratust ja ühendumist; `TaskSched` on ülesandega kaasnev skedelemistegelik, `TaskHdr` on fikseeritud 56-baitne ülesandepäi, `current_owner_id` tagastab kehtiva lõigu omanikukoodi.

`JoinHandle<T>` rakendab `Future<Output = io::Result<T>>` ja pakub `is_finished`, `cancel`, `detach` ning `abort`. `JoinResultExt` pakub tulemuse peale `exec_error`, `is_cancelled`, `is_panicked` ning `unwrap_or_cancel`, võimaldades tühistamist ja panikat eraldi käsitleda.

### Ajastus

`TimerWheel` on neljatase bittimustriga ajakeres; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` hõlmavad käitlemist, tühistamist, edasi liikumist ja pärimist; `TOTAL_SLOT`, `WHEEL_SPAN` ja `NS_PER_TICK` kirjeldavad selle fikseeritud skaalat.

`sleep` ja `sleep_until` tagastavad sissepõimitatud `TimerNode`ga `Sleep`i, ilma mäluluhtta; `timeout` ja `timeout_at` tagastavad `Timeout<F>`i, ajaväljajäämus annab teada `Elapsed`; `interval` tagastab `Interval`i, `tick` liigutab tsükli kaupa ja jätab vahele kuhjunud löögid. `Deadline` aktsepteerib `Instant`i või nanosekundites lugemist.

`register_reclaim`, `try_register_reclaim` ja `unregister_reclaim` haldavad kontekstisse sisenemise 1 Hz taastamishaake, perioodiga `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` teavitab ühe edasiliikumise käigus käivitatud sõlmede arvu ja täidetud haakude arvu.

### Blokeerimispaak

`BlockingPool` loob esimese töötraadi alles esimese `spawn`il; lõiged, mis on vabaolekus üle `idle_timeout`i, väljuvad ise.

- `new`, `with_wake`: loob tsükli ärataja allika kaasa või ilma.
- `spawn`: esitab sulgefunktsiooni ja tagastab `BlockingHandle<R>`i.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: vaatleb lugujaid või sulgeb paagi.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: vaikimisi ülemmärk `DEFAULT_MAX_THREAD`, vaikimisi vabaolek `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` rakendab `Future<Output = io::Result<R>>` ja pakub `is_finished`, `cancel` ning `abort`; käsi maha jätmine tühistab ülesande.
- `spawn_blocking` ja `try_spawn_blocking`: esitavad sulgefunktsiooni kehtiva kontekstisse.

### Tuumadevaheline äratus ja vead

`WakeDrainQueue` on omaniku lõigu kulu märkide postkast; `set_remote_wake` paigaldab tsükli ärataja allika; `WakeReturn` on kauglõigule antav toodja käsi; `WakerRef` on laenatud ärataja, mis ei tõsta lugurit.

Iga tuumakonteksti postkast on registreeritud jagatud registris omaniku lõigu ja kontekstikoode alusel; ülesanded võtavad märkide toodja käsi numbre järgi alles tagasijõudmisel. Postkast tühistatakse alles sulgemisel; hilinenud märgid vabastab saatja kohapeal.

`ExecError` eristab ülesande tühistamist, ülesande panikat, teostaja puudumist ja teostaja suletud olekut ning on konverteeritav `std::io::Error`iks.
