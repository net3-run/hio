[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio-s enkjernekjerner for oppgaveplanlegging. Én OS-tråd eier eksklusivt en utføringskjerne; oppgaver, klar-kø, timerhjul og blockerende pool tilhører alle tråden. Planleggingens hypevei er låsefri og utfører ingen atomare instruksjoner.

Den tilbyr tre ting til det øvre laget: å opprette og vekke oppgaver, vekke oppgaver ved frist, og overlevere blockerende kall til tråder utenfor kjernen. Fullføringshendelser sendes inn av kallerens driver, slik at samme kjerner kan kjøre både på en ekte plattformdriver og på en deterministisk i-minne testbackend.

## Kjerneegenskaper

- Biasert referanseopptelling: 56-byte oppgavehode bruker vanlig telling i eiertråden; kun klonede vekkere over kjernebårn bruker fjern telling. Lokal vekking, kloning og frigjøring er vanlige lesekall/skrivekall.
- Oppgaver holder ingen referanser: Oppgaver avledet via kjernekonteksten registrerer kun tilhørende tråd og kontekst-ID; oppretting og frigjøring krever hver én færre referanseopptelling. Inngangen slår opp produksjonshåndtak først når billettene returnerer.
- Null-allokerings klar-kø: 2 KB fast ring bor i L1-cache, i tillegg en nylig vekket slot og en invasiv overflyt-lenke som gjenbruker oppgavehodetfelt. Når flommen recederer, returnerer køen til fast fotavtrykk.
- Konstant tidstimering: Fire-nivåer 64-slot bitmap timerhjul bruker totalt 4 KB. Neste frist beregnes i ett steg ved bitmaprotasjon og null-telling; tomme slots hoppes over.
- Inaktiv minneresirkulering: 1 Hz-resirkuleringskroken fremdrives med sykkelen; slot-tabell, bufferpool eller driver kan returnere inaktivt fysisk minne uten å kreve en dedikert tidsbestemt oppgave.
- Treig oppstart blockerende pool: Den første blockerende oppgaven oppretter arbeidstråden; etter inaktiv timeout trekkes tråden ut av seg selv. Kjerne uten bruk av blockerende kapasitet har ingen gjenstående tråder.
- Ordenlig nedstengning: Eksekveringen lukker først rotvekkingen, deretter kansellerer aktive oppgaver, tømmer timerhjulet, synkroniserer arbeidstrådene, og til slutt frigjør driveren. Senkommende vekkinger treffer kun lukkede signaler.

## Filstuktur

| Fil                     | Innhold                                                                                  |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pakkeoversikt og eksport av offentlig grensesnitt.                                       |
| `src/task.rs`           | Oppgavehode, biasert referanseopptelling, tilstandsmaskin og rå oppgavehåndtak.          |
| `src/waker.rs`          | Dobbelsporings vekketabell, lånt vekker og kjerne-overskridende billettinngang.          |
| `src/queue.rs`          | Klar-ring, overflyt-lenke, sammarbeidsbudsjett og kjernekontekst.                        |
| `src/timer.rs`          | Timerhjul, søvn og timeout-primiter, periodisk timing og resirkuleringskroken.           |
| `src/blocking.rs`       | Blockerende trådpool med opprette-ved-behov og inaktiv utgang.                           |
| `src/exec.rs`           | Ekseveringssykkel, systemur og nedstengningsrekkfølge.                                   |
| `src/join.rs`           | Oppgavekoplingshåndtak og resultatutvidelse.                                             |
| `src/error.rs`          | Årsaker til oppgavesvikt.                                                                |
| `examples/exec_loop.rs` | Fullstendig demo: avledet oppgave, avstå, timing, blokering og rydding ved nedstengning. |

## Bruk og grensesnitt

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

Fullstendig demo finnes i `examples/exec_loop.rs`, kjørt på deterministisk testbackend.

## Grensesnitt

### Eksevering

`Executor<D, C = SystemClock>` binder sammen en kjernekontekst og en driver.

- `new`, `with_driver_clock`, `with_clock`: konstruerer henholdsvis med systemur, driverens eget ur eller vilkårlig ur.
- `driver`, `ctx`, `local_wake`, `enter`: henter tilbake driver, kjernekontekst, syklisk vekkehåndtak, eller går inn i konteksten.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: avleder oppgave, leverer blockerende lukket funksjon, setter konfigurasjon før pool opprettes.
- `register_reclaim`, `unregister_reclaim`: legger til/fjerner 1 Hz-resirkuleringskroken.
- `block_on`: Kjører rot-futuren. Hver runde tømmes først billettene på tvers av kjernene, tidshjulet og gjenvinningstakten skyves frem, og en runde med det kooperative budsjettet kjøres; hurtigstien for én kjerne går rett til neste runde når den lokale køen, ventende billetter eller rotvekkingen fortsatt har arbeid, og venter bare når alle tre er tomme. Når det ikke finnes timere og driverens `has_dirty_reclaim()` er usann, sendes `None` inn for uendelig blokkering; ellers er ventingen begrenset av nærmeste tidsfrist. Sjekken av om den lokale køen er tom, leser bare lengdetelleren og skanner ikke klarringen. Reentrering inne i en future som drives av den selv, feiler umiddelbart.
- Implementerer `Clock` og `LocalSpawn`; ødeleggelse lukker signaler i fast rekkfølge, kansellerer oppgaver, synkroniserer arbeidstråder og frigjør driver.

`SystemClock` bruker `Instant` som opphavspunkt; lesninger er monotone nanosekunder, med utelukkelse av systemslumretid.

### Kjernekontekst og oppgaver

`CoreContext` holder klar-kø, aktiv oppgavetabell, timerhjul, kjerne-overskridende billettinngang og blockerende pool.

- `new`, `with_now_ns`: oppretter fra null eller gitt lesning.
- `enter`: går inn i konteksten inntil vakter ødelegges; `spawn` avleder oppgave.
- `drive_budget`, `drive_until_idle`, `drain_remote`: utfører ett sammarbeidsbudsjett, kjører inntil inaktiv, eller behandler kun fjerne billetter.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: fremdrives og avleser tidslinje.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` er null-allokerings klar-kø som tilbyr `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` og lengdeforespørsel; `drive_budget` returnerer `DriveStat { polled, has_more }`. Fast form beskrevet av konstantene `L1_RING_CAP`, `LIFO_STREAK_MAX` og `COOP_BUDGET`.

`spawn_local` og `try_spawn_local` avleder oppgave i innegressert kontekst; `yield_now` avstår én gang og overlater omplanlegging til FIFO-enden. `RawTask` og `LocalWakeHandle` tilbyr oppgavenivå planlegging, avbrytelse, vekking og kopling; `TaskSched` er oppgavens planleggerkontrakt, `TaskHdr` er fast 56-byte oppgavehode, `current_owner_id` returner gjeldende tråds eier-ID.

`JoinHandle<T>` implementerer `Future<Output = io::Result<T>>`, tilbyr `is_finished`, `cancel`, `detach` og `abort`. `JoinResultExt` tilbyr på resultatet `exec_error`, `is_cancelled`, `is_panicked` og `unwrap_or_cancel`, slik at avbrytelse og panikk kan behandles skille.

### Timer

`TimerWheel` er fire-nivåer bitmap timerhjul; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` dekker montering, avregistrering, fremdriving og avlesing; `TOTAL_SLOT`, `WHEEL_SPAN` og `NS_PER_TICK` beskriver dens faste stegbredde.

`sleep` og `sleep_until` returnerer `Sleep` med innebygd `TimerNode`, allokerer ikke minne; `timeout` og `timeout_at` returnerer `Timeout<F>`, timeout rapporterer `Elapsed`; `interval` returnerer `Interval`, `tick` fremdrives per periode og hopper over oppsamlede takter. `Deadline` aksepterer `Instant` eller nanosekundlesning.

`register_reclaim`, `try_register_reclaim` og `unregister_reclaim` forvalter 1 Hz-resirkuleringskrogen for innledet kontekst, periode er `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` rapporterer antall utløste noder og kjørte krokkall ved en fremdriving.

### Blockerende pool

`BlockingPool` oppretter sin første arbeidstråd først ved `spawn`; tråder som er inaktive over `idle_timeout` trekkes ut av seg selv.

- `new`, `with_wake`: oppretter med eller uten syklisk vekkekilde.
- `spawn`: leverer lukket funksjon og returnerer `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observerer tellere eller lukker pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: forvaltet opp `DEFAULT_MAX_THREAD`, forvaltet inaktiv `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementerer `Future<Output = io::Result<R>>`, tilbyr `is_finished`, `cancel` og `abort`; forkastelse av håndtak kansellerer oppgaven.
- `spawn_blocking` og `try_spawn_blocking`: leverer lukket funksjon til innegressert kontekst.

### Kjerne-overskridende vekking og feil

`WakeDrainQueue` er eiertrådens billettinngang; `set_remote_wake` installerer syklisk vekkekilde; `WakeReturn` er produksjonshåndtak gitt til fjerntråd; `WakerRef` er lånt vekker uten tellingsøkning.

Hver kjernekonteksts inngang er registrert i et skåringsregister med eiertråd og kontekst-ID; oppgavebilletter slår opp produksjonshåndtak kun ved tilbakestrømning. Inngangen avregistreres først når den lukkes; senkommende billetter frigjøres lokalt av senderen.

`ExecError` skiller oppgaveavbrytelse, oppgavepanikk, mangel på eksekvering og eksekvering lukket, og kan konverteres til `std::io::Error`.
