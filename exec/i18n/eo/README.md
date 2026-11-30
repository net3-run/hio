[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

La monokora skeda kerno de hio. Unu operaciuma filo ekskluzive okupas unu ekzekan keron; taskoj, preta vico, tempo-rado kaj bloka puto ĉiuj apartenas al tiu filo. La varma vojo de skedado estas senŝlosa kaj ne eldonas atomajn instrukciojn.

Ĝi al la supraj tavoloj ofertas tri aĵojn: krei kaj veki taskon, veki taskon laŭ finlimo, kaj doni blokegojn al filoj ekster la kerno. Finaĵojn transdonas la pilotilo de la vokanto, do la sama kerno povas functioni super realeca platforma pilotilo aŭ super nur-memora determinisma testa malantaŭaĵo.

## Ecaj trajtoj

- Devigita referenc-nombro: la 56-bajta taska kapo uzas normalan nombron en la posedanta filo; nur la transkernaj klonitaj vekiloj iras per la malproksima nombro, kaj lokaj vekoj, klonoj kaj elmetoj estas ordinaraj legoj kaj skriboj.
- Taskoj ne tenas referencojn: taskoj derivitaj tra la kerna konteksto nur registras la apartenon al filo kaj la konteksan numeron; kreado kaj elmeto ĉiu malpligas unu referencan nombron; la enirkestio estas trovata laŭ numero nur kiam biletoj revenas.
- Sen-alokiga preta vico: la 2 KB fiksa ringo loĝas en la L1-kunmemoro; plue ekzistas plej proksima vek-slokto kaj enmetema superflua ligita listo kiu reuzas taskajn kap-ambalaĵojn; post la pinto la vico revenas al fiksa okupado.
- Konstanta-tempskala horado: kvar-nivela 64-slokta bita-mapo tempo-rado okupas entute 4 KB; la sekva finlimo estas kalkulata unufoje per rotacio de la bito-mapo kaj nombro de finaj nuloj; ĉiuj malplenaj sloktoj estas saltitaj.
- Senuzata memoro rekviro: la 1 Hz rekvira hakilo avantas kun la ciklo; slokta tabelo, bufr-puto aŭ pilotilo povas per tio reiri senuzatan fizikan memoron, sen neceso de speciala horata tasko.
- Malfrua ekigo de la bloka puto: nur la unua blokego kreas labor-filon; post senuzato-temoperdo la filo mem foriras; kerno kiu ne uzas blokemon ne lasas restantan filon.
- Ordita fermaĵo: la ekzekanto unue fermas la radan vekon, poste nuligas aktivajn taskojn, malplenigas la tempo-radon, kunigas labor-filojn, kaj fine liberigas la pilotilon; malfrua veko trafos nur jam fermitan signalon.

## Dosieraj aranĝoj

| Dosiero                 | Enhavo                                                                            |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Paknivelaj priskribo kaj publikaj interfacoj eksportitaj.                         |
| `src/task.rs`           | Taska kapo, devigita referenc-nombro, stato maŝino kaj matura taska manipulo.     |
| `src/waker.rs`          | Du-voja vek-tabelo, prunta vekilo kaj transkerna bileta enirkestio.               |
| `src/queue.rs`          | Preta ringo, superflua ligita listo, kunlabora buĝeto kaj kerna konteksto.        |
| `src/timer.rs`          | Tempo-rado, dormo kaj temoperda primgatoj, perioda horado kaj rekvira hakilo.     |
| `src/blocking.rs`       | Bloka filo-puto: kreata laŭ bezono, eliranta post senuzato.                       |
| `src/exec.rs`           | Ekzeka cirklo, sistemo horloĝo kaj fermada ordo.                                  |
| `src/join.rs`           | Taska kuneiga manipulo kaj rezult-ekstendo.                                       |
| `src/error.rs`          | Taska fiasko-kaŭzo.                                                               |
| `examples/exec_loop.rs` | Plena demonstrado: derivitaj taskoj, cede, horado, blokado kaj purigo ĉe fermado. |

## Uzado kaj interfacoj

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

Plena demonstrado estas en `examples/exec_loop.rs`, egzekutata sur determinisma testa malantaŭaĵo.

## Interfacoj

### Ekzekanto

`Executor<D, C = SystemClock>` ligan unu kernan kontekston kun unu pilotilon.

- `new`, `with_driver_clock`, `with_clock`: konstruata per sistemo-horloĝo, propra pilotila horloĝo aŭ iu ajn horloĝo.
- `driver`, `ctx`, `local_wake`, `enter`: preni pilotilon, kernan kontekston, cirklan vek-manipulon, aŭ eniri kontekston.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: derivi taskon, submeti blokajn fermitajn funkciojn, kaj agordi la konfigon antaŭ la kreado de la puto.
- `register_reclaim`, `unregister_reclaim`: aldoni aŭ forigi 1 Hz-ajn rekvirajn hakilojn.
- `block_on`：kondukas la radikan future-n. Ĉiu rondo unue purigas la interkernajn biletojn, antaŭenigas la temparon kaj la rekontraktan taktan, kaj plenumas unu rondon de kooperativa buĝeto; la unukerna rapidega vojo iras rekte al la sekva rondo, kiam la lokaj vicoj, pendantaj biletoj aŭ la radikaj vekiĝoj ankoraŭ enhavas laboron, kaj atendas nur kiam ĉiuj tri estas malplenaj. Se ne ekzistas tempigo kaj la kondukanto `has_dirty_reclaim()` estas falsa, enigi `None` por senlima blokado; alie, limata atendo laŭ la plej proksima termino. La juĝo pri malplena loka vico legas nur la longon, ne skanadas la gvidan ringon. Re-eniro ene de sia propra kondukata future kaŭzas rektan eraron.
- Realigas `Clock` kaj `LocalSpawn`; la destrukturo laŭ fiksa ordo fermas signalojn, nuligas taskojn, kunigas labor-filojn kaj liberigas la pilotilon.

`SystemClock` uzas `Instant` kiel originon; la legado estas monotona nanosekundo, kiu ekskludas sisteman dormon.

### Kerna konteksto kaj taskoj

`CoreContext` enhavas preta vicon, aktivan taskan tabelon, tempo-radon, transkernan bileta enirkestion kaj blok-puton.

- `new`, `with_now_ns`: kreado de nulo aŭ de donita legado.
- `enter`: eniri la kontekston ĝis la garda destrukturo; `spawn` derivas taskon.
- `drive_budget`, `drive_until_idle`, `drain_remote`: egzekuti unu rondon de kunlabora buĝeto, egzekuti ĝis senuzato, aŭ nur trakti malproksimajn biletojn.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: avanci kaj enkuri la tempolinion.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` estas sen-alokiga preta vico, kiu ofertas `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` kaj longon enkuradon; `drive_budget` donas `DriveStat { polled, has_more }`. La fiksa formo estas priskribata per la konstantoj `L1_RING_CAP`, `LIFO_STREAK_MAX` kaj `COOP_BUDGET`.

`spawn_local` kaj `try_spawn_local` derivas taskojn al la nuna enirita konteksto; `yield_now` cedas unufoje kaj donas la re-aranĝon al la FIFO-parto. `RawTask` kaj `LocalWakeHandle` ofertas task-nivelan skedadon, nuligon, vekadon kaj kuneigon; `TaskSched` estas la skeda kontrakto portata de la tasko, `TaskHdr` estas la fiksa 56-bajta taska kapo, kaj `current_owner_id` donas la poseda numeron de la nuna filo.

`JoinHandle<T>` realigas `Future<Output = io::Result<T>>`, ofertante `is_finished`, `cancel`, `detach` kaj `abort`. `JoinResultExt` sur la rezulto ofertas `exec_error`, `is_cancelled`, `is_panicked` kaj `unwrap_or_cancel`, permetante distingi nuligon de paniko.

### Horado

`TimerWheel` estas kvar-nivela bita-mapo tempo-rado; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` kovras montadon, nuligon, avanco kaj enkuradon; `TOTAL_SLOT`, `WHEEL_SPAN` kaj `NS_PER_TICK` priskribas ĝian fiksan skalon.

`sleep` kaj `sleep_until` donas `Sleep` kun enkorpita `TimerNode`, sen alokigo de memoro; `timeout` kaj `timeout_at` donas `Timeout<F>`, kaj temoperdon raporto `Elapsed`; `interval` donas `Interval`, kaj `tick` avantas laŭ periodo kaj saltas amasaĵitajn taktojn. `Deadline` akceptas `Instant` aŭ nanosekundan ledon.

`register_reclaim`, `try_register_reclaim` kaj `unregister_reclaim` administras la 1 Hz-ajn rekvirajn hakilojn de la enirita konteksto, kun periodo `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` raportas la nombrojn de aktivigitaj nodoj kaj egzekutitaj hakiloj dum unu avanco.

### Bloka puto

`BlockingPool` kreas la unuan labor-filon nur ĉe la unua `spawn`; filoj kiuj idleas pli ol `idle_timeout` mem foriras.

- `new`, `with_wake`: kreado sen aŭ kun cirkla vekfonto.
- `spawn`: submeti fermitan funkcion kaj doni `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observi nombrilojn aŭ fermi la puton.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: defaŭta supro `DEFAULT_MAX_THREAD`, defaŭta senuzato `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` realigas `Future<Output = io::Result<R>>`, ofertante `is_finished`, `cancel` kaj `abort`; ĵeti la manipulon nuligas la taskon.
- `spawn_blocking` kaj `try_spawn_blocking`: submeti fermitajn funkciojn al la nuna enirita konteksto.

### Transkerna veko kaj eraroj

`WakeDrainQueue` estas la bileta enirkestio ĉe la poseda fil-flanko; `set_remote_wake` instalas cirklan vekfonton; `WakeReturn` estas la produktada manipulo donata al la malproksima filo; `WakerRef` estas prunta vekilo kiu ne pligravigas la nombron.

La enirkestio de ĉiu kerna konteksto estas registrita en la ŝarĝa registraro per la poseda filo kaj la konteksa numero; la produktada manipulo estas prenata laŭ numero nur kiam biletoj revenas. La enirkestio estas nulregistrita nur ĉe sia fermito; malfrua bileto estas liberigata de la sendanto surloke.

`ExecError` distingas taskan nuligon, taskan panikon, mankon de ekzekanto kaj jam-fermitan ekzektanton, kaj povas konvertiĝi al `std::io::Error`.
