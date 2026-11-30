[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Jezgra jednonitnog planiranja u hio. Jedna OS nit isključivo posjeduje jedno izvršno jezgro; zadaci, red spremnosti, vremenska točka i bazen blokiranja pripadaju toj niti. Vrući put planiranja ne koristi zaključavanja ni atomske instrukcije.

Gornjim slojevima pruža tri stvari: stvaranje i buđenje zadataka, buđenje zadataka prema roku te delegiranje blokirajućih poziva niti izvan jezgre. Događaje završetka šalje upravljač pozivatelja, pa ista jezgra može raditi na stvarnim upravljačima platforme i na determinističkom testnom pozadinskom sloju u čistoj memoriji.

## Ključne značajke

- Pomaknuto brojanje referenci: 56-byte zaglavlje zadatka u vlasničkoj niti koristi obično brojanje; samo međuprocesorski klonirane budilice koriste udaljeni brojač. Lokalno buđenje, kloniranje i oslobađanje su obična čitanja i pisanja.
- Zadaci ne drže reference: Zadaci izvedeni kroz kontekst jezgre samo bilježe svoju nit i broj konteksta, pri stvaranju i oslobađanju štedi se po jedno brojanje referenci; kutija se traži po broju tek kad se kartica vrati.
- Red spremnosti bez alokacija: 2 KB fiksni prsten ostaje u L1 kešu, uz najnovije buđeno mjesto i invazijsku prelivajuću povezanu listu koja ponovno koristi polja zaglavlja zadatka. Kada se vršni val povuče, red se vraća na fiksnu zauzetost.
- Konstantno vremensko planiranje: Četiri razine vremenske točke s bitmapama od 64 mjesta ukupno zauzimaju 4 KB; sljedeći rok se odredi jednim potezom rotacijom bitmapa i brojanjem završnih nula, prazna mjesta se u potpunosti preskaču.
- Otprema neiskorištene memorije: Hook za otpremu na 1 Hz napreduje s petljom; tablice mjesta, bazeni bufera ili upravljači mogu njime vratiti neiskorištenu fizičku memoriju, bez posvećenog vremenskog zadatka.
- Odgađano pokretanje blokiranog bazena: Radne niti se stvaraju tek pri prvom blokiranom zadatku; nakon isteka neaktivnosti niti same izlaze; jezgre koje ne koriste blokiranu sposobnost ne ostavljaju preostale niti.
- Redovito gašenje: Izvršitelj prvo zatvara korenski signal buđenja, zatim poništava aktivne zadatke, isprazni vremensku točku, usklađuje radne niti i na kraju oslobađa upravljača. Kašnjeni signali buđenja pogodit će samo zatvoreni signal.

## Raspored datoteka

| Datoteka                | Sadržaj                                                                                           |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pregled paketa i izvoz javnih sučelja.                                                            |
| `src/task.rs`           | Zaglavlje zadatka, pomaknuto brojanje referenci, stroj stanja i sirovi upravljač zadatka.         |
| `src/waker.rs`          | Dvoputna tablica buđenja, posuđena budilica i međuprocesorska kutija kartica.                     |
| `src/queue.rs`          | Prsten spremnosti, prelivajuća lista, kooperativni budžet i kontekst jezgre.                      |
| `src/timer.rs`          | Vremenska točka, primitivi spavanja i prekoračenja roka, periodičko planiranje i hook za otpremu. |
| `src/blocking.rs`       | Bazen blokiranog niti s pokretanjem po potrebi i izlazanjem nakon neaktivnosti.                   |
| `src/exec.rs`           | Petlja izvršitelja, sustavski sat i redoslijed gašenja.                                           |
| `src/join.rs`           | Upravljač spajanja zadatka i proširenje rezultata.                                                |
| `src/error.rs`          | Razlozi neuspjeha zadatka.                                                                        |
| `examples/exec_loop.rs` | Potpuna demo: izvedeni zadaci, predaja, vremensko planiranje, blokiranje i čišćenje pri gašenju.  |

## Uporaba i sučelja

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

Za potpuni demo pogledajte `examples/exec_loop.rs`, pokreće se na determinističkom testnom pozadinskom sloju.

## Sučelja

### Izvršitelj

`Executor<D, C = SystemClock>` povezuje kontekst jezgre s jednim upravljačem.

- `new`, `with_driver_clock`, `with_clock`: konstituiranje s sustavskim satu, vlastitim satom upravljača ili proizvoljnim satom.
- `driver`, `ctx`, `local_wake`, `enter`: preuzmi upravljača, kontekst jezgre, ručku buđenja petlje, ili uđi u kontekst.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: izvedite zadatke, predajte blokirajući closure, postavite njegove postavke prije kreiranja bazena.
- `register_reclaim`, `unregister_reclaim`: dodavanje i uklanjanje hookova za otpremu na 1 Hz.
- `block_on`: pokreće korijenski future. Svaka runda započinje čišćenjem međuprocesorskih tiketa, napretkom vremenskog kotača i takta oslobađanja te izvršavanjem jedne runde kooperativnog budžeta. Na jednoprocesorskom brzom putu, dok lokalni red, neobrađeni tiketi ili korijensko buđenje još imaju posla, odmah se prelazi u sljedeću rundu; tek kada su sva tri prazna, pokrećeč čeka. Ako nema tajmera i pokrećeč ima `has_dirty_reclaim()` lažno, proslijeđuje se `None` za neograničeno blokiranje; u suprotnom čeka se ograničeno do najbližeg roka isteka. Provjera praznog lokalnog reda čita samo brojač dužine, bez skeniranja spremnog prstena. Ponovni ulazak unutar futaura kojeg sam pokrećeč pokreće odmah uzrokuje pogrešku.
- Implementira `Clock` i `LocalSpawn`; destruktor zatvara signale fiksne sekvence, poništava zadatke, usklađuje radne niti i oslobađa upravljača.

`SystemClock` koristi `Instant` kao početak, mjerenja su monotona u nanosekundama, isključuje vrijeme sustavnog mirovanja.

### Kontekst jezgre i zadaci

`CoreContext` drži red spremnosti, tablicu aktivnih zadataka, vremensku točku, međuprocesorsku kutiju kartica i bazen blokiranja.

- `new`, `with_now_ns`: kreiranje iz nule ili s danim mjeranjem.
- `enter`: ulazak u kontekst do destrukcije čuvara; `spawn` izvede zadatak.
- `drive_budget`, `drive_until_idle`, `drain_remote`: izvedite jedan krug kooperativnog budžeta, pokrenite do neaktivnosti, ili obradite samo udaljene kartice.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: napredovanje i upit vremenske linije.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` je red spremnosti bez alokacija, nudi `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` i upit duljine; `drive_budget` vraća `DriveStat { polled, has_more }`. Fiksni oblik opisuju konstante `L1_RING_CAP`, `LIFO_STREAK_MAX` i `COOP_BUDGET`.

`spawn_local` i `try_spawn_local` izvedu zadatak u trenutno ulazni kontekst, `yield_now` predaje jedan put i prepusti preustroj FIFO kraju. `RawTask` i `LocalWakeHandle` nude razinu zadatka za planiranje, poništavanje, buđenje i spajanje; `TaskSched` je ugovor planera koji nosi zadatak, `TaskHdr` je fiksno 56-byte zaglavlje zadatka, `current_owner_id` vraća vlasnički broj trenutne niti.

`JoinHandle<T>` implementira `Future<Output = io::Result<T>>`, nudi `is_finished`, `cancel`, `detach` i `abort`. `JoinResultExt` na rezultatu nudi `exec_error`, `is_cancelled`, `is_panicked` i `unwrap_or_cancel`, omogućujući razlikovanje poništavanja i panike.

### Vremensko planiranje

`TimerWheel` je četverostruka vremenska točka s bitmapama; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` pokrivaju montiranje, poništavanje, napredovanje i upit; `TOTAL_SLOT`, `WHEEL_SPAN` i `NS_PER_TICK` opisuju njezin fiksni razmak.

`sleep` i `sleep_until` vraćaju `Sleep` s ugrađenim `TimerNode`om, bez alokacije memorije; `timeout` i `timeout_at` vraćaju `Timeout<F>`, prekoračenje roka javlja `Elapsed`; `interval` vraća `Interval`, `tick` napreduje po ciklusu i preskače zakasnele otkucaje. `Deadline` prihvata `Instant` ili mjerenje u nanosekundama.

`register_reclaim`, `try_register_reclaim` i `unregister_reclaim` upravljaju hookovima za otpremu na 1 Hz u ulazni kontekst, razmak `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` javlja broj aktiviranih čvorova i izvršenih hookova u jednom napredovanju.

### Bazen blokiranja

`BlockingPool` stvara prvu radnu nit tek pri prvom `spawn`u; niti s neaktivnošću dužom od `idle_timeout` same izlaze.

- `new`, `with_wake`: kreiranje bez ili s izvorom kružnog buđenja.
- `spawn`: predaja closurea i povraćanje `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: praćenje brojača ili gašenje bazena.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: zadana gornja granica `DEFAULT_MAX_THREAD`, zadana neaktivnost `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implementira `Future<Output = io::Result<R>>`, nudi `is_finished`, `cancel` i `abort`; odbacivanje upravljača poništava zadatak.
- `spawn_blocking` i `try_spawn_blocking`: predaja closurea u trenutno ulazni kontekst.

### Međuprocesorsko buđenje i greške

`WakeDrainQueue` je kutija kartica na strani vlasničke niti, `set_remote_wake` postavlja izvor kružnog buđenja; `WakeReturn` je proizvođačka ručka predana udaljenoj niti; `WakerRef` je posuđena budilica bez povećavanja brojača.

Svaki kontekst jezgre registrira svoju kutiju kartica u registr po segmentima pomoću vlasničke niti i broja konteksta; upravljač proizvođača uzima se po broju tek pri povratku kartice. Kutija se deregistrira tek pri zatvaranju; kašnje kartice oslobađa pošiljatelj na mjestu.

`ExecError` razlikuje poništavanje zadatka, paniku zadatka, nedostatak izvršitelja i zatvorenog izvršitelja, te može se pretvoriti u `std::io::Error`.
