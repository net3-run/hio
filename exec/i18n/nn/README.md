[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio sin enkjerne-skeduleringskjern. Éin operativsystemtråd har ekskludert eitt eksekveringskjerne; oppgåver, klare-kø, tidsrom og blokkeringspool høyrer alle til denne tråden. Den varme skeduleringsvegen lås ikkje og sender ingen atomære instruksjonar.

Det gjev øvringa tre ting: opprette og vekje oppgåver, vekje oppgåver ved utsetjingstid, og overlate blokkeringskall til trådar utanfor kjernen. Fullføringshendingar sendast frå drivaren til kalleren, slik at den same kjernen kan køyre både på ekte platformdrivarar og på ein deterministisk test-backend i rein minne.

## Hovudpremiar

- Biasert referanseteljing: 56-bytes oppgåvehovud brukar vanleg teljing i eigartråden; berre tverrkjernen klonde vekjarar går via fjernteljing. Lokal vekking, kloning og frigjering er alle vanlege les- og skriveoperasjonar.
- Oppgåver held ingen referansar: Oppgåver skapte via kjernekonteksten noterer berre eigartråd og kontekstnummer; oppretting og frigjering spar éin referanseteljing kvar. Mottaksboksa vert berre slått opp på nummer når lappen kome tilbake.
- Null-tildelings klare-kø: Ein 2 KB fast ring bor i L1-cache, pluss ein nyleg vekka slot og ein invaderande overskotkjede som gjenbrukar oppgåvehovudfelt. Etter at høgdepunktet har lagt seg, kjem køa tilbake til fast fotavtrykk.
- Konstant tidssett: Fire nivå med 64-slot-bitteikn-tidsrom brukar i alt 4 KB. Neste utsetjingstid vert rekna ut i eitt steg ved bitteiknrotasjon og ende-nullteljing; alle tomme slot vert hoppa over.
- Inaktiv minneregulering: 1 Hz-tilbakehallingshakke framadvart med syklusen; slottabellar, bufferpoolar eller drivarar kan dermed gi tilbake inaktive fysiske minne utan å trengje ein dedikert tidssett oppgåve.
- Late-start blokkeringspool: Første blokkerande oppgåve oppretter arbeidstrådar; trådar som blir inaktive etter tidsutgang sluttar av seg sjølv. Kjernar utan blokkeringsbruk har ingen gjenværande trådar.
- Ordna avslutting: Eksekveraren stengjer først rotvekkinga, deretter kansellerer aktive oppgåver, ryddar tidsromet, samanleggjer arbeidstrådar, og sluttar først då drivaren. Seint kommande vekkingar treffer berre allereie stengte signal.

## Fyllag

| Fil                     | Innhald                                                                                |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pakkeoversikt og eksport av offentleg grenseflate.                                     |
| `src/task.rs`           | Oppgåvehovud, biasert referanseteljing, statmaskin og rå oppgåvehande.                 |
| `src/waker.rs`          | Doppelvegs vekjartabell, lånte vekjarar og tverrkjernelappmottaksbokser.               |
| `src/queue.rs`          | Klare-ring, overskotkjede, samvisningsbudsjett og kjernekontekst.                      |
| `src/timer.rs`          | Tidsrom, søvn- og tidsutgangs-prisar, periodisk tidssett og tilbakehallingshakke.      |
| `src/blocking.rs`       | Blokkeringstrådspool med opprette-omtrengt og inaktiv-avslutting.                      |
| `src/exec.rs`           | Eksekverarsyklus, systemklokke og avsluttingsrekkjefølgje.                             |
| `src/join.rs`           | Oppgåvekoplingshande og resultatutvidingar.                                            |
| `src/error.rs`          | Oppgåvesvikårsaker.                                                                    |
| `examples/exec_loop.rs` | Full demonstrasjon: skape oppgåver, avstå, tidssett, blokkere og rydde ved avslutting. |

## Bruk og grenseflate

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

Full demonstrasjon i `examples/exec_loop.rs`, køyrer på deterministisk test-backend.

## Grenseflate

### Eksekverar

`Executor<D, C = SystemClock>` bind ein kjernekontekst saman med ein drivar.

- `new`, `with_driver_clock`, `with_clock`: opprette med systemklokke, drivaren sin eiga klokke eller valfritt klokke.
- `driver`, `ctx`, `local_wake`, `enter`: henta drivar, kjernekontekst, syklusvekjhande, eller gå inn i konteksten.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: skape oppgåver, innsende blokkeringslukk, setje konfig før pool oppretting.
- `register_reclaim`, `unregister_reclaim`: legg til/fjern 1 Hz-tilbakehallingshakke.
- `block_on`: drivar rot-futureen. Kvar runde fjernar han først mellomkjerne-tikettane, framskriv tidshjulet og gjenviningsrytmen, og utfører ein runde med samarbeidsbudsjet. Einkjernesenareikn går rett til neste runde så lenge lokal kø, ventande tikettar eller rotvekking har arbeid att; berre når alle tre er tomme, ventar han. Når det ikkje er nokon tidssetjarar og drivaren sin `has_dirty_reclaim()` er falsk, vert `None` overført for uendeleg blokkering; elles ventar han avgrensa til nærmaste frist. Lokal tom-kø-sjekk les berre lengdeteljar og skannar ikkje beredskapsringen. Å gå inn att i ein future som drivaren sjølv drivar, gir umiddelbar feil.
- Implementerer `Clock` og `LocalSpawn`; øydelagging stengjer i fast rekkjefølgje signal, kansellerer oppgåver, samanleggjer arbeidstrådar og frigjer drivaren.

`SystemClock` har `Instant` som opphav, avlesing er monotone nanosekund, med systemsovetid uttekne.

### Kjernekontekst og oppgåver

`CoreContext` inneheld klare-kø, aktive oppgåvetabell, tidsrom, tverrkjernelappmottaksboks og blokkeringspool.

- `new`, `with_now_ns`: opprette frå null eller gitt avlesing.
- `enter`: gå inn i konteksten til vaktmannen blir øydd; `spawn` skaper oppgåver.
- `drive_budget`, `drive_until_idle`, `drain_remote`: eksekver ein samvisningsrune, køyre til inaktivt, eller berre handtere fjernte lappar.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: framadvart og spur tidslinja.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` er null-tildelings klare-kø og gjev `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` og lengdsspur; `drive_budget` gjev `DriveStat { polled, has_more }`. Fast form er skildra ved konstantane `L1_RING_CAP`, `LIFO_STREAK_MAX` og `COOP_BUDGET`.

`spawn_local` og `try_spawn_local` skaper oppgåver i den noverande konteksten; `yield_now` avstår ein gong og gjev omordninga til FIFO-sida. `RawTask` og `LocalWakeHandle` gjev oppgåvnivå-skedulering, kansellerering, vekking og kopling; `TaskSched` er skeduleringsavtala oppgåva bær, `TaskHdr` er fast 56-bytes oppgåvehovud, og `current_owner_id` gjev eigar-ID til noverande tråd.

`JoinHandle<T>` implementerer `Future<Output = io::Result<T>>` og gjev `is_finished`, `cancel`, `detach` og `abort`. `JoinResultExt` gjev `exec_error`, `is_cancelled`, `is_panicked` og `unwrap_or_cancel` på resultatet, slik at kansellering og panikk kan skiljast i hanteringa.

### Tidssett

`TimerWheel` er fire-nivå bitteikn-tidsrom; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` dekkjer montering, fratakking, framadvard og spurring. `TOTAL_SLOT`, `WHEEL_SPAN` og `NS_PER_TICK` skildrar den faste skalaen.

`sleep` og `sleep_until` gjev `Sleep` med innbygd `TimerNode`, utan minnetildeling; `timeout` og `timeout_at` gjev `Timeout<F>`, tidsutgang rapporterer `Elapsed`; `interval` gjev `Interval`, `tick` framadvart periodisk og hoppa over opphopna taktar. `Deadline` accepterer `Instant` eller nanosekundavlesing.

`register_reclaim`, `try_register_reclaim` og `unregister_reclaim` handterer 1 Hz-tilbakehallingshakkar i konteksten, periode er `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` rapporterer talet på utløyste noder og utfyrde hakk i éin framadvard.

### Blokkeringspool

`BlockingPool` oppretter den første arbeidstråden først ved `spawn`; trådar som er inaktive lengre enn `idle_timeout` sluttar av seg sjølv.

- `new`, `with_wake`: opprette med eller utan syklusvekjingskjelde.
- `spawn`: innsende lukk og gje `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observere teljingar eller stenge poolen.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: forvald maks er `DEFAULT_MAX_THREAD`, forvald inaktiv er `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementerer `Future<Output = io::Result<R>>` og gjev `is_finished`, `cancel` og `abort`; å kaste handlet kansellerer oppgåva.
- `spawn_blocking` og `try_spawn_blocking`: innsende lukk til den noverande konteksten.

### Tverrkjernevekking og feil

`WakeDrainQueue` er lappmottaksboks på eigartrådsida; `set_remote_wake` monterer syklusvekjingskjelde. `WakeReturn` er produsenthandlet til fjerntrådar; `WakerRef` er lånt vekjar utan teljeauke.

Kvar kjernekontekst si mottaksboks vert registrert i skive-registry med eigartråd og kontekstnummer; oppgåver henta produsenthandlet på nummer først når lappen kome tilbake. Mottaksboks avregistrerer berre ved stenging; seint kommande lappar vert frigjatte av senderen på staden.

`ExecError` skil oppgåvekansellerering, oppgåvepanikk, manglande eksekverar og stengd eksekverar, og kan konverterast til `std::io::Error`.
