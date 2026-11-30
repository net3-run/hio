[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio egyszálú ütemezési magja. Egy operációs rendszerszál kizárólagosan birtokol egy végrehajtómagot; a feladatok, a készenléti sorok, az időkerék és a blokkolási medence mind ehhez a szálhoz tartoznak. Az ütemezési kritikus útvonalon nincs zárolás, és atomi utasításokat sem ad ki.

Felé három dolgot nyújt: feladat létrehozása és ébresztése, határidő szerinti feladat-ébredés, valamint a blokkolási hívások magon kívüli szálakra való delegálása. A befejeítési eseményeket a hívó drivere adja, így ugyanaz a mag fut valós platform-drivereken és tisztán memórialapú determinisztikus teszt backendeken is.

## Főbb jellemzők

- Eltolott referenciaszámlálás: a 56 bájtosságú feladatfejl a tulajdonos szálban szokványos számlálót használ; csak a magok közti klónozott ébresztők távoli számlálót használnak. A helyi ébresztés, a klónozás és a felszabadítás mind megszokott olvasási-írási műveletek.
- A feladatok nem tartanak referenciát: a magkontextusból levezetett feladatok csak a tulajdonos szál és a kontextusazonosító számát rögzítik, így a létrehozásból és a felszabadításból egyaránt kimarad egy referenciaszámlálás; a postafiók csak a jegy visszakerülésekor azonosítja azt alapján.
- Allokációmentes készenléti sor: a 2 KB-os fix gyűrű első szintű cache-ben tartóskodik; emellett van egy legutóbbi ébresztési slot és egy a feladatfejl mezőit áthasadó behatoló túlfolyó sorozat. A terhelési csúcs elmúltával a sor a fix méretére csökken.
- Konstansidő-ütemezés: a négy szintű, 64 slotos bitmapa-alapú időkerék 4 KB-ot foglal el összesen; a következő határidőt a bitmapa-rotáció és a végzérus-számlálás egy lépésben határozza meg, az üres slotokat mind átugorja.
- Szabad memória visszakeresése: a 1 Hz-es visszakeresési hook a ciklussal halad előre; a slot-tábla, a pufferpool vagy a driver ezzel szabadon engedheti az üres fizikai memóriát, dedikált ütemezett feladat nélkül.
- Hátralátogatós blokkolási medence indítása: csak az első blokkolási feladat hoz létre munkaszálat; üresjáratos időtúllépés után a szál önként kilép. Azok a magok, amelyek nem használják a blokkolási képességet, nem tartanak hátramaradt szálat.
- Rendszerű bezárás: a futtató először a gyökér-ébredést lezárja, majd megszakítja az aktív feladatokat, üríti az időkereket, összehozza a munkaszalakat, és csak ezután szabadítja fel a drivert. A késő ébresztések már csak lezárt jeleket érnének el.

## Fájlszerkezet

| Fájl                    | Tartalom                                                                                         |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Csomagszintű áttekintés és publikus interfész-export.                                            |
| `src/task.rs`           | Feladatfejl, eltolott referenciaszámlálás, állapote-gép és nyers feladatkéznyél.                 |
| `src/waker.rs`          | Kettős útvonalú ébresztési tábla, kölcsönözött ébresztő és magok közti jegy-postafiók.           |
| `src/queue.rs`          | Készenléti gyűrű, túlfolyó sorozat, kooperatív keret és magkontextus.                            |
| `src/timer.rs`          | Időkerék, alvó- és időtúllépési primitívek, ciklikus ütemezés és visszakeresési hook.            |
| `src/blocking.rs`       | Szükségleti alapon létrahozott, üresjáratban kilépő blokkolási szálpool.                         |
| `src/exec.rs`           | Futtató ciklus, rendszerszinkronizált óra és lezárási sorrend.                                   |
| `src/join.rs`           | Feladat-összekapcsolási keznyél és eredménybővítmény.                                            |
| `src/error.rs`          | Feladat-elbukási okok.                                                                           |
| `examples/exec_loop.rs` | Teljes bemutatkozás: levezetett feladatok, átadás, ütemezés, blokkolás és lezáráskori takarítás. |

## Használat és interfész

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

A teljes bemutatkozás a `examples/exec_loop.rs`-ban található, determinisztikus teszt backenden futtatva.

## Interfész

### Futtató

Az `Executor<D, C = SystemClock>` egy magkontextust egy driverhez köt össze.

- `new`, `with_driver_clock`, `with_clock`: rendszerszállal, a driver saját órájával vagy tetszőleges órával való konstruálás.
- `driver`, `ctx`, `local_wake`, `enter`: driver, magkontextus, ciklus-ébredési keznyél lekérése, illetve kontextusba lépés.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: feladat levezetése, blokkolási zárt kifejezés benyújtása, valamint a medence konfigurálásának beállítása a létrehozása előtt.
- `register_reclaim`, `unregister_reclaim`: 1 Hz-es visszakeresési hook hozzáadása és eltávolítása.
- A `block_on` a gyökér-future-t hajtja. Minden kör elején kiüríti a magok közötti ticketeket, lépteti az időzítőkereket és a visszanyerés ütemét, majd végrehajt egy kooperatív keretkört; az egymagos gyorsútvonal közvetlenül a következő körre lép, ha a helyi sor, a függő ticketek vagy a gyökér-future ébresztései alapján még van munka, és csak akkor várakozik, ha mindháromban elfogyott a munka. Ha nincs időzítő, és a meghajtó `has_dirty_reclaim()` értéke hamis, `None` értéket ad át, és korlátlan ideig blokkol; egyébként a legközelebbi határidő alapján korlátozott ideig várakozik. A helyi sor ürességének ellenőrzése csak a hosszszámlálót olvassa, és nem vizsgálja végig a készenléti gyűrűt. A saját maga által hajtott future-ön belüli újrabelépés azonnal hibát ad.
- Megvalósítja a `Clock` és a `LocalSpawn` interfészt; a lebomlás rögzített sorrendben lezárja a jeleket, megszakítja a feladatokat, összehozza a munkaszalakat és felszabadítja a drivert.

A `SystemClock` az `Instant`-ot veszi alapul; az olvasati érték monoton nanoszekundumban van, és kizárja a rendszer alvóidejét.

### Magkontextus és feladatok

A `CoreContext` tartalmazza a készenléti sort, az aktív feladatok tábláját, az időkereket, a magok közti jegy-postafiókot és a blokkolási medencét.

- `new`, `with_now_ns`: nullából vagy megadott olvasatból való létrehozás.
- `enter`: kontextusba lépés a őr lebomlásáig; `spawn`: feladat levezetése.
- `drive_budget`, `drive_until_idle`, `drain_remote`: egy kooperatív keret végrehajtása, futás inaktivitásig, illetve csak a távoli jegyek feldolgozása.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: idővonal előrehajtása és lekérdezése.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

A `ReadyQueue` allokációmentes készenléti sor, amely `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` és hossz-lekérdezést kínál; a `drive_budget` `DriveStat { polled, has_more }` értéket ad vissza. A fix alakot az `L1_RING_CAP`, `LIFO_STREAK_MAX` és `COOP_BUDGET` konstansok írják le.

A `spawn_local` és a `try_spawn_local` a jelenleg betöltött kontextusba vezeti le a feladatot; a `yield_now` egyszer átadja a futást és az újrarendezést a FIFO-véghez delegálja. A `RawTask` és a `LocalWakeHandle` feladatszintű ütemezést, megszakítást, ébresztést és összekapcsolást biztosít; a `TaskSched` a feladat által hordozott ütemező szerződés, a `TaskHdr` a fix 56 bájtos feladatfejl, a `current_owner_id` pedig a jelenlegi szál tulajdonosazonosítóját adja vissza.

A `JoinHandle<T>` a `Future<Output = io::Result<T>>` interfészt valósítja meg, és `is_finished`, `cancel`, `detach` valamint `abort` funkciót kínál. A `JoinResultExt` az eredményre ad `exec_error`, `is_cancelled`, `is_panicked` és `unwrap_or_cancel` műveleteket, így a megszakítás és a panika külön-külön kezelhető.

### Ütemezés

A `TimerWheel` négy szintű bitmapa-alapú időkerék; a `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` funkciók a csatolást, visszavonást, előrehajtást és lekérdezést fedik le; a `TOTAL_SLOT`, `WHEEL_SPAN` és `NS_PER_TICK` konstansok a fix osztását írják le.

A `sleep` és a `sleep_until` beágyazott `TimerNode`-t tartalmazó `Sleep`-et ad vissza, memóriát nem foglal; a `timeout` és a `timeout_at` `Timeout<F>`-ot ad vissza, időtúllépésnél `Elapsed`-t jelent; az `interval` `Interval`-t ad vissza, a `tick` pedig ciklikus lépésekben halad előre és kihagyja a felhalmozott ütemeket. A `Deadline` `Instant`-ot vagy nanoszekundumos olvasatot fogad el.

A `register_reclaim`, `try_register_reclaim` és `unregister_reclaim` a kontextusba lépő 1 Hz-es visszakeresési hookokat kezeli, periódusa `RECLAIM_INTERVAL_NS`; a `TimerStat { fired, reclaimed }` egy előrehajtás során a kiváltott nodeok számát és a lefuttatott hookok számát jelenti.

### Blokkolási medence

A `BlockingPool` csak az első `spawn`-nál hozza létre az első munkaszálat; az `idle_timeout`-ot meghaladó üresjáratban lévő szál önként kilép.

- `new`, `with_wake`: ciklus-ébredési forrás nélkül vagy annak kíséretével való létrehozás.
- `spawn`: zárt kifejezés benyújtása és `BlockingHandle<R>` visszaadása.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: számlálók megfigyelése vagy a medence lezárása.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: alapértelmezett felső limit `DEFAULT_MAX_THREAD`, alapértelmezett üresjárat `DEFAULT_IDLE_TIMEOUT`.
- A `BlockingHandle` a `Future<Output = io::Result<R>>` interfészt valósítja meg, és `is_finished`, `cancel` valamint `abort` funkciót kínál; a keznyél eldobása a feladat megszakítását jelenti.
- `spawn_blocking` és `try_spawn_blocking`: a jelenleg betöltött kontextusba zárt kifejezés benyújtása.

### Magok közti ébresztés és hibák

A `WakeDrainQueue` a tulajdonos szál oldalán lévő jegy-postafiók; a `set_remote_wake` a ciklus-ébredési forrást telepíti; a `WakeReturn` a távoli szálhoz átadott producer-keznél; a `WakerRef` egy kölcsönözött, nem növelő ébresztő.

Minden magkontextus postafiókját a tulajdonos szál és a kontextusazonosító szerint rögzíti a tördelt vevőkönyv; a feladat csak a jegy visszakerülésekor, azonosítás alapján veszi át a producer-keznél. A postafiók lezárásakor törlődik; a késő jegyeket a küldő helyben szabadítja fel.

Az `ExecError` megkülönbözteti a feladatmegszakítást, a feladati panikát, a hiányzó futtatót és a lezárt futtatót, és átváltoztatható `std::io::Error`-rá.
