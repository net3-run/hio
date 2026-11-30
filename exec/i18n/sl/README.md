[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Razvrstevalno jedro za eno izvedbeno jedro. Ena nit operacijskega sistema izključno zasede eno izvedbeno jedro; naloge, pripravljalne vrste, časovna kolesa in bazi za blokiranje so last te niti; vroča pot razvrščanja ne uporablja zaklen in ne izdaja atomskih ukazov.

Zgornji plasti ponuja tri stvari: ustvarjanje in budenje nalog, budenje nalog po roku in posredovanje blokirajočih klicev nitim zunaj jedra. Dogodki dokončanja vstopijo iz gonila kličočega, zato isto jedro teče tako na gonilih pravih platform kot na backendih za deterministična testiranja v spominu.

## Glavne lastnosti

- Pristransko referenčno štetje: glava naloge velikosti 56 B na lastniški niti uporablja navaden števec; le razmnoženi buditelji, ki prečkajo jedra, uporabljajo oddaljeni števec; lokalno budenje, razmnoževanje in sproščanje so navadni branji in pisanji.
- Naloge ne nosijo referenc: naloge, izpeljane prek jedrskega konteksta, zabeležijo samo lastniško nit in številko konteksta; pri ustvarjanju in sproščanju se vsakokrat izpusti en referenčni korak; prejemni predal po številki najde šele, ko se listek vrne.
- Pripravljalna vrsta brez dodeljevanja: 2 KB fiksni prstan stalno prebiva v L1 predpomnilniku; poleg njega pa en zasedek za nedavno zbudene in invazivna veriga za preliv, ki ponovno uporablja polja glave naloge; ko vrh nazaduje, vrsta povrne svojo fiksno zasedbo.
- Razvrščanje v konstantnem času: štiriravnsko časovno kolo s 64 celicami in bitnimi mapami skupaj zasede 4 KB; naslednji rok se v enem koraku izračunava s vrtenjem bitne mape in štetjem končnih ničel; prazne celice se v celoti preskočijo.
- Ponovna uporaba praznega spomina: kljuka za ponovno uporabo frekvence 1 Hz napreduje s klicno zanko; tabele celic, bazeni za blažirke ali gonila s tem vrnejo prazne fizikalne strani spomina, brez posvetenega časovno-mernega naloge.
- Pozno zagon baze za blokiranje: prvi blokirajoči nalog ustvari delavske niti; po prekoračitvi časa pripravnosti niti same končajo; jedra, ki ne uporabljajo zmožnosti za blokiranje, ne puščajo ostalih niti.
- Uraden zaklep: izvajalek najprej zapre korenito budenje, nato prekliče aktivne naloge, počisti časovna kolesa, združi delavske niti in na koncu sprosti gonilo; zamudna bujenja zadenejo le že zaprt signal.

## Postavitev datotek

| Datoteka                | Vsebina                                                                                                          |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pregled nivoja paketa in izvoz javnih vmesnikov.                                                                 |
| `src/task.rs`           | Glava naloge, pristransko referenčno štetje, stanjski avtomat in surov ročaj naloge.                             |
| `src/waker.rs`          | Dvostranski mizi budenja, posojeni buditelj in prekjedrski listkovni prejemni predal.                            |
| `src/queue.rs`          | Pripravljalni prstan, prelivna veriga, sodelovalni proračun in jedrski kontekst.                                 |
| `src/timer.rs`          | Časovno kolo, primitive za spanje in časovno omejitev, periodično časovno merjenje in kljuka za ponovno uporabo. |
| `src/blocking.rs`       | Bazen za blokiranje s samodejnim zaganjem in izhodom ob pripravljenosti.                                         |
| `src/exec.rs`           | Klicna zanka izvajalca, sistemski časovnik in vrstni red zapiranja.                                              |
| `src/join.rs`           | Ročaj za združevanje nalog in razširitve rezultata.                                                              |
| `src/error.rs`          | Razlogi za neuspeh nalog.                                                                                        |
| `examples/exec_loop.rs` | Celoten prikaz: izpeljava nalogov, prepuščanje, časovno merjenje, blokiranje in čiščenje ob zapiranju.           |

## Uporaba in vmesnik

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

Celoten prikaz je v `examples/exec_loop.rs`, zaženen na backendu za deterministična testiranja.

## Vmesnik

### Izvajalek

`Executor<D, C = SystemClock>` poveže jedrski kontekst z gonilom.

- `new`, `with_driver_clock`, `with_clock`: sestavijo s sistemskim časovnikom, lastnim časovnikom gonila ali poljubnim časovnikom.
- `driver`, `ctx`, `local_wake`, `enter`: izpostavijo gonilo, jedrski kontekst, klicni ročaj za budenje ali vstopijo v kontekst.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: izpeljejo nalog, oddajo blokirajočo zaprto funkcijo ali nastavijo konfiguracijo pred ustvarjanjem baze.
- `register_reclaim`, `unregister_reclaim`: dodajo ali odstranijo kljuke za ponovno uporabo frekvence 1 Hz.
- `block_on`: poganja korenski future. Vsaka zanka najprej počisti medjedrne bonbonice, napreduje časovno kolo in takt ponovnega pridobivanja ter izvede en krog sodelavskega proračuna; enojedrna hitra pot neposredno nadaljuje v naslednjo zanko, če lokalna vrsta, čakane bonbonice ali korenska prebuda še vsebujejo delo, šele ko so vse trije prazni, čaka. Brez časovnika in kadar `has_dirty_reclaim()` vrne `false`, se preda `None` za neskončno blokado, sicer omejeno čakanje do najbližjega roka. Preverjanje praznosti lokalne vrste prebere le števec dolžine, ne skenira prstana pripravljenosti. Ponovni vstop znotraj future, ki ga poganja, neposredno sproži napako.
- Ureali `Clock` in `LocalSpawn`; razgraditelj po fiksni vrstni redu zapre signale, prekliče naloge, združi delavske niti in sprosti gonilo.

`SystemClock` je na osnovi `Instant`, z monotonimi branji v nanosekundah, ki izključijo časovno spanje sistema.

### Jedrski kontekst in naloge

`CoreContext` nosi pripravljalno vrsto, tabelo aktivnih nalog, časovno kolo, prekjedrski listkovni prejemni predal in bazo za blokiranje.

- `new`, `with_now_ns`: ustvari od nič ali z dano meritvijo.
- `enter`: vstopi v kontekst, dokler se varovalka ne razgradi; `spawn` izpelje nalog.
- `drive_budget`, `drive_until_idle`, `drain_remote`: izvede en krog sodelovalnega proračuna, teče do pripravljenosti ali obdela samo oddaljene listke.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: napreduje in povprašuje časovno mejo.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` je pripravljalna vrsta brez dodeljevanja, ki ponuja `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` in poizvedbo dolžine; `drive_budget` vrne `DriveStat { polled, has_more }`. Fiksne oblike določajo konstante `L1_RING_CAP`, `LIFO_STREAK_MAX` in `COOP_BUDGET`.

`spawn_local` in `try_spawn_local` izpeljeta nalog v trenutno vstopljeni kontekst; `yield_now` enkrat preda in prepuči znova razvrščanje koncu FIFO. `RawTask` in `LocalWakeHandle` omogočata nivojsko razvrščanje nalogov, preklic, budenje in združevanje; `TaskSched` je pogodba razvrševalnika, ki jo nalog nosi, `TaskHdr` je fiksna glava naloge velikosti 56 B, `current_owner_id` vrne številko lastnika trenutne niti.

`JoinHandle<T>` ureali `Future<Output = io::Result<T>>`, ponuja `is_finished`, `cancel`, `detach` in `abort`. `JoinResultExt` na rezultatu ponuja `exec_error`, `is_cancelled`, `is_panicked` in `unwrap_or_cancel`, s čimer se preklic in panika ločita za obravnavo.

### Časovno merjenje

`TimerWheel` je štiriravnsko časovno kolo s bitnimi mapami; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` pokrivajo nastavitev, razveljavitev, napredovanje in poizvedbo; `TOTAL_SLOT`, `WHEEL_SPAN` in `NS_PER_TICK` opisujejo njegovo fiksno razrešljivost.

`sleep` in `sleep_until` vrneta `Sleep` z vgrajeno `TimerNode`, brez dodeljevanja spomina; `timeout` in `timeout_at` vrneta `Timeout<F>`, ob prekoračitvi poročata `Elapsed`; `interval` vrne `Interval`, `tick` napreduje po obdobju in preskoči zamudne tike. `Deadline` sprejme `Instant` ali meritev v nanosekundah.

`register_reclaim`, `try_register_reclaim` in `unregister_reclaim` upravlja kljuke za ponovno uporabo frekvence 1 Hz v vstopljenem kontekstu, s ciklom `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` poroča o številu sproženih vozelov in izvedenih kljuk v enem napredovanju.

### Bazen za blokiranje

`BlockingPool` prvo delavsko nit ustvari šele ob prvem `spawn`; niti, ki čaka več kot `idle_timeout`, same končajo.

- `new`, `with_wake`: ustvari brez ali z ročajem za klicno budenje.
- `spawn`: odda zaprto funkcijo in vrne `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: opazuje števec ali zapre bazen.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: privzeto največje `DEFAULT_MAX_THREAD`, privzeto pripravljenost `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` ureali `Future<Output = io::Result<R>>`, ponuja `is_finished`, `cancel` in `abort`; odvržen ročaj prekliče nalog.
- `spawn_blocking` in `try_spawn_blocking`: oddata zaprto funkcijo v trenutno vstopljeni kontekst.

### Prekjedrsko budenje in napake

`WakeDrainQueue` je listkovni prejemni predal na strani lastniške niti; `set_remote_wake` namesti klicni vir za budenje; `WakeReturn` je proizvajalski ročaj, predan oddaljeni niti; `WakerRef` je posojeni buditelj, ki ne poveča števca.

Prejemni predal vsakega jedrskega konteksta se v registerku fragmentov prijavi po lastniški niti in številki konteksta; nalog po številki najde proizvajalski ročaj šele, ko se listek vrne. Prejemni predal se odjavi šele ob zapiranju; zamudni listki pošiljatelj sprosti na mestu.

`ExecError` loči preklic naloge, paniko naloge, manjkajočega izvajalca in že zaprtega izvajalca, se pa lahko pretvori v `std::io::Error`.
