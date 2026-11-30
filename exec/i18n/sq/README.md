[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Bërthela e fazërit me the të vetëm e hio. Një gjen i sistemit operativ zotëron ekskluzivisht një bërthelë ekzekutimi; detyrat, fshedha e gatishmërisë, rrua e kohës dhe pus i bllokimit i përket të gjitha atij gjeni. Shtegu i nxehtë i fazërit merr as blloka as urdhra atomike.

Ajo ofron lartë tre gjëra: krijim dhe zgjim detyrash, zgjim detyrash sipas afatit të fundit, dhe dorëzim thirrjesh bllokuese tek genët jashtë bërthelës. Ngjarjet e përfundimit hyjnë përmes drejtuesit të thirrësit, prandaj e njëjta bërthelë mund të punojë mbi një drejtues të vërtetë platforme ose mbi një backend testi deterministik me vetëm kujtesë.

## Karakteristika kryesore

- Numërim i referencave anas: koka 56-bajtëshe e detyrës përdor numërim të thjeshtë tek gjeni mësues, vetëm zgjuaritët e klonuar ndërmjet bërthelave shkojnë në numërim të larguar; zgjimi lokal, klonimi dhe çlibërimi janë lexime-shkrime të thjeshta.
- Detyrat nuk mbanin referenca: detyrat e derivuar përmes kontekstit të bërthelës regjistrojnë vetëm gjenin pronar dhe numrin e kontekstit; gjenerimi dhe çlibërimi çdo i paksojnë një numërim referencash; kutia e mirëprimit i gjen sipas numrit vetë kur kuponet kthehen.
- Fshedhe gatishmërie pa alokim: unazë fikse 2 KB rezidente në keshin L1, shtesë një vend i zgjimit të fundit dhe një varg liste derdhjese hyrëse që përdor fushat e kokës së detyrës; pas kalimit të kulmit, fshedha kthehet në zënie fikse.
- Kujtim me kohë konstante: rrua e kohës me katër nivele me harta 64 vendesh bitesh zë 4 KB gjithsej; afati i rradhës llogaritet një herë me rrotullim hartë bitesh dhe numërim zero në fund, vendet bosh injorohen të gjitha.
- Rikuperim kujtese e lirë: koka rimëkimi 1 Hz lëviz me çdo rrotullim cikli; tabela e vendeve, pus i buferit ose drejtuesi mund të rikthejnë kujtesë fizike të lirë përmes kësaj, pa nevojë për detyra të veçme kohe.
- Start i veshur i pusit të bllokuar: geni i punës krijohet vetëm me detyrën e parë bllokuese; pas skadimit të inaktivitetit geni mbyllet vetë; bërthelat që nuk përdorin aftësi bllokimi s'lirojnë as gjen të vonuar.
- Mbyllje e renditur: ekzekutori mbyll fillimisht zgjimin e rrënjës, pastaj anulon detyrat aktive, zbraz rruen e kohës, bashkon genët e punës, dhe për fundi çlibëron drejtuesin; zgjimet e vonuara godasin vetëm sinjalin e mbyllur.

## Rregullimi i skedave

| Skedë                   | Përmbajtje                                                                                    |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Përmbledhje e paketës dhe eksport i interfaseve publike.                                      |
| `src/task.rs`           | Koka e detyrës, numërim referencash anas, makinë gjendjesh dhe dorëzues i detyrave të pastra. |
| `src/waker.rs`          | Tabela e dyfishtë e zgjimit, zgjuaritë i huaj dhe kutia e kuponave ndërbërthelës.             |
| `src/queue.rs`          | Unaza e gatishmërisë, vargu derdhjës, buxhet bashkëpunimi dhe konteksti i bërthelës.          |
| `src/timer.rs`          | Rrua e kohës, primitive për gjumë dhe skadim, kohëzgjatje periodike dhe koka rimëkimi.        |
| `src/blocking.rs`       | Pus i genëve bllokues, i krijuar në mënyrë të veshur dhe mbyllet pas inaktiviteti.            |
| `src/exec.rs`           | Cikli i ekzekutuesit, orari i sistemit dhe rendi i mbylljes.                                  |
| `src/join.rs`           | Dorëzues lidhjeje të detyrës dhe zgjerim rezultati.                                           |
| `src/error.rs`          | Shkaqet e dështimit të detyrave.                                                              |
| `examples/exec_loop.rs` | Demonstrim i plotë: derivim detyrash, dorëzim, kujtim, bllokim dhe pastrim te mbyllja.        |

## Përdorim dhe interfaqe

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

Demonstrim i plotë në `examples/exec_loop.rs`, i ekzekutuar mbi backend-in e testit deterministik.

## Interfaqe

### Ekzekutori

`Executor<D, C = SystemClock>` lidh një kontekst bërthelë me një drejtues.

- `new`, `with_driver_clock`, `with_clock`: ndërtim me orar sistemi, orarin e drejtuesit vetë ose orar arbitrar.
- `driver`, `ctx`, `local_wake`, `enter`: marrje e drejtuesit, kontekstit të bërthelës, dorëzuesit të zgjimit cikor, ose hyrje në kontekst.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: derivim detyre, dorëzim i mbyllur bllokues, përcaktim konfigurimi para krijimit të pusit.
- `register_reclaim`, `unregister_reclaim`: shtim-heqje kokash rimëkimi 1 Hz.
- `block_on`: Shtyn future-in e rrënjës. Çdo raund fillon me pastrimin e biletave ndër-bërës, shtyn rrotën e kohës dhe ritmin e rikuperimit, dhe ekzekuton një raund buxheti kooperative; rruga e shpejtë me bërës të vetëm kalon drejtpërdrejt në raundin tjetër kur fisha lokale, biletat në pritje ose zgjimi i rrënjës kanë ende punë, dhe vetëm kur të tre janë bosh pret. Në mungesë të orarizimit dhe kur stërkurimi `has_dirty_reclaim()` kthehet i rremë, dërgohet `None` për bllokim të pafund; përndryshe, pritja është e kufizuar sipas afatit më të afërt. Kontrolli i boshësisë së fishës lokale lexon vetëm numërin e gjatësisë, pa skanuar unazën e gatshme. Rifutimi brenda future-it që vetë e stërkuron raporton gabim menjëherë.
- Zbaton `Clock` dhe `LocalSpawn`; deshtrimi mbyll sinjalet në rend fiks, anulon detyrat, bashkon genët e punës dhe çlibëron drejtuesin.

`SystemClock` me `Instant` si origjinë, lexime nanosekondash monotone, përjashton kohën e gjumit të sistemit.

### Konteksti i bërthelës dhe detyrat

`CoreContext` mban fshedhën e gatishmërisë, tabelën e detyrave aktive, rruen e kohës, kutinë e kuponave ndërbërthelës dhe pusin e bllokuar.

- `new`, `with_now_ns`: krijim nga zero ose nga lexim i dhënë.
- `enter`: hyrje në kontekst derisa gjuarsi deshtrimohet; `spawn` derivon detyrë.
- `drive_budget`, `drive_until_idle`, `drain_remote`: ekzekutim një raundi buxheti bashkëpunimi, deri te inaktiviteti, ose vetëm përpunim kuponash të larguara.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: lëvizje dhe pyetje mbi linjën kohore.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` është fshedhe gatishmërie pa alokim, ofron `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` dhe pyetje gjatësie; `drive_budget` kthen `DriveStat { polled, has_more }`. Forma fikse përshkruhet me konstantet `L1_RING_CAP`, `LIFO_STREAK_MAX` dhe `COOP_BUDGET`.

`spawn_local` dhe `try_spawn_local` derivojnë detyra tek konteksti aktual i hyrjes, `yield_now` dorëzon një herë dhe ia lë ribrendësisë fundit FIFO. `RawTask` dhe `LocalWakeHandle` ofrojnë fazërim, anulim, zgjim dhe lidhje në nivel detyre; `TaskSched` është kontrata e fazërit që mbart detyra, `TaskHdr` është koka fikse 56-bajtëshe e detyrës, `current_owner_id` kthen numrin e pronarit të gjenit aktual.

`JoinHandle<T>` zbaton `Future<Output = io::Result<T>>`, ofron `is_finished`, `cancel`, `detach` dhe `abort`. `JoinResultExt` ofron mbi rezultatin `exec_error`, `is_cancelled`, `is_panicked` dhe `unwrap_or_cancel`, duke lejuar trajtim të dallueshëm të anulimit dhe panikut.

### Kohëzgjatje

`TimerWheel` është rrua kohe me katër nivele hartash bitesh; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` mbulojnë montim, shkëputje, lëvizje dhe pyetje; `TOTAL_SLOT`, `WHEEL_SPAN` dhe `NS_PER_TICK` përshkruajnë shkallën fikse.

`sleep` dhe `sleep_until` kthejnë `Sleep` me `TimerNode` të përfaqësuar, pa alokim kujtese; `timeout` dhe `timeout_at` kthejnë `Timeout<F>`, skadimi raportohet si `Elapsed`; `interval` kthen `Interval`, `tick` lëviz sipas ciklit dhe ekipon ritmet e vonuara. `Deadline` pranohet si `Instant` ose lexim nanosekondash.

`register_reclaim`, `try_register_reclaim` dhe `unregister_reclaim` menaxhojnë kokat rimëkimi 1 Hz të hyrjes në kontekst, cikli `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` raporton numrin e node të ndezur dhe numrin e kokave të ekzekutuara në një lëvizje.

### Pus i bllokuar

`BlockingPool` krijon genin e parë të punës vetëm me `spawn` të parë; genët që kalojnë `idle_timeout` pa punë mbyllen vetë.

- `new`, `with_wake`: krijim pa ose me burim zgjimi cikor.
- `spawn`: dorëzim i mbyllur dhe kthim `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: vëzhgim numrash ose mbyllje pusi.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: kufi default `DEFAULT_MAX_THREAD`, inaktivitet default `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` zbaton `Future<Output = io::Result<R>>`, ofron `is_finished`, `cancel` dhe `abort`; hedhja e dorëzuesit anulon detyrën.
- `spawn_blocking` dhe `try_spawn_blocking`: dorëzim i mbyllur tek konteksti aktual i hyrjes.

### Zgjim ndërbërthelës dhe gabime

`WakeDrainQueue` është kutia e kuponave te gjeni mësues, `set_remote_wake` monton burimin e zgjimit cikor; `WakeReturn` është dorëzuesi prodhues i cili i dërgohet gjenit të larguar; `WakerRef` është zgjuaritë i huaj që s'tënjë numërimin.

Kutia e mirëprimit i çdo kontekst bërthelë regjistrohet në regjistrin e shqituar sipas gjenit mësues dhe numrit të kontekstit; kuponet kthejnë dorëzuesin prodhues vetëm kur kthehen sipas numrit. Kutia shlyhet vetëm kur mbyllet; kuponet e vonuara çlibërohen nga ana e dërguesit aty ku gjenden.

`ExecError` dallon anulim detyre, panik detyre, mungesë ekzekutuesi dhe ekzekutues i mbyllur, dhe mund të konvertohet në `std::io::Error`.
