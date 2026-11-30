[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio-ren nukleo soineko ordu-eremua. Sistema eragiketako hodei batek exekuzio nukleo bat hartzatzen du; zereginak, prestutasun ilarak, denbora-errotak eta blokeo-poolak hodei horiarenak dira. Ordu-bide beroak ez du gogorik, ezta agindu atomikorik bidaltzen ere.

Gailur-geruzari hiru gauza ematen dizkio: zereginak sortu eta piztea, muga-denborarekin zereginak piztea, eta blokeo deiak nukleo kanpoko hodeiari ematea. Betete-ekitaldiak deilearen gidariak bidaltzen ditu; beraz, nukleo berbera plataformaren gidari errealetan zein memorian soilik oinarritutako test-kate deterministikoetan funtziona dezake.

## Ezaugarri nagusiak

- Kontagarri biesatua: 56 byteko zeregin-goiburua hodei jabeak kontagarri normala erabiltzen du; nukleo arteko kloka pizgarriak baino ez du kanpoko kontagarria erabiltzen; toki-pizteak, klokeak eta askatzeak irakurpen-idazketa normalak dira.
- Zereginak ez du erreferentziarik: nukleo-mendekotasunaren bidez eratorritako zeregineak hodeia eta mendekotasun-zenbakia baino ez du erregistratzen; sortzeak eta askatzeak kontagarri bat gutxiago egiten du bakoitzak; sartzailua tiki itzulera arte ez da bilatzen, eta orduan zenbakiaren bidez ekoizle manipulua harratzen da.
- Banatze gabeko prestutasun ilara: 2 KB finkoko erloka lehen mailako cachean iraungarria da; gainera, azken pizte-leankea bat eta zeregin-goiburuko eremuen berrerabileran oinarritutako gainditutako esteka erasokorra daude; gorakada egin ondoren ilara finko erabilerara itzultzen da.
- Denbora finkoko orduak: lau mailako 64 lanez osatutako bit-map denbora-errotak 4 KB hartzen ditu guztira; hurrengo muga-denbora bit-map errotazioak eta azken zeroen zenbaketa batez kalkulatzen da; huts laneak guztiak saltokatuta daude.
- Memoria librearen berreskuratzea: 1 Hz berreskuratu-hazka zikloa jarraitzen du; lane-taulak, bufer-poolak edo gidariek memoria fisikoa libre berreskura dezakete hori baliatuz, taska denbora-zehatz bereziak gabe.
- Blokeo-poola pixkanaka abiaraztea: lehenengo zeregin blokeatua sortzean hodei lanari lehenengoa sortzen da; atzealdero-egonkortasuna gainditu ondoren hodeiek bere buruak irauskitzen dute; blokeo-ahalmena erabiliz ez duten nukleoetan ez dute hodei geratzen.
- Itxiera ordenukatua: exekuziorak lehen goi-pizlea itxiten du, gero zeregin aktiboak utzita, denbora-errotak garbituta, hodei laneak biltzen, eta azkenik gidaria askatzen; beraz heldutako pizteak itxita dauden seinaleak baino ez du hartzen.

## Fitxategi-kokapena

| Fitxategia              | Edukia                                                                                       |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pakete-mailako gainbegirada eta interfeze publikoak esportatzea.                             |
| `src/task.rs`           | Zeregin-goiburua, kontagarri biesatua, estatuma-makina eta zeregin manipulu jatorra.         |
| `src/waker.rs`          | Bikoiz bideko pizte-taula, mailegatu pizgarria eta nukleo arteko sartzailuko tikiak.         |
| `src/queue.rs`          | Prestutasun erloa, gainditutako esteka katea, elkarlan aurrekontua eta nukleo mendekotasuna. |
| `src/timer.rs`          | Denbora-errotua, lo eta gehiegibidea jatorrizkoak, ziklo orduak eta berreskuratu-hazkiak.    |
| `src/blocking.rs`       | Beharrenean sortu eta atzealdero irauskitako blokeo hodei-poola.                             |
| `src/exec.rs`           | Exekuzio zikloa, sistema erloia eta itxiera ordena.                                          |
| `src/join.rs`           | Zeregin elkarreragintza manipuluak eta emaitza hedapenak.                                    |
| `src/error.rs`          | Zeregin hutsa-arrastak.                                                                      |
| `examples/exec_loop.rs` | Erakustaldia osoa: zeregina eratorri, utzi, orduak, blokeak eta itxierako garbiketa.         |

## Erabilera eta interfezeak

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

Erakustaldia osoa `examples/exec_loop.rs`-ean aurkitzen da, test-kate deterministikoan funtzionatzen duena.

## Interfezeak

### Exekuziorak

`Executor<D, C = SystemClock>` nukleo mendekotasun bat gidari batekin lotzen du.

- `new`, `with_driver_clock`, `with_clock`: sisteman oinarritutako erloia, gidariaren erloia edo erloia zehatz-maiz sortu.
- `driver`, `ctx`, `local_wake`, `enter`: gidaria, nukleo mendekotasuna, ziklo-pizte manipulua hartu, edo mendekotasunaren barruan sartu.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: zeregina eratorri, blokeo itxiera bidali, eta poola sortu aurretik konfigurazioa ezarri.
- `register_reclaim`, `unregister_reclaim`: 1 Hz berreskuratu-hazkiak gehitu eta kendu.
- `block_on`: erroko future-a exekutatzen du. Txanda bakoitzaren hasieran nukleoarteko tiketak husten ditu, denbora-gurpila eta berreskuratze-erritmoa aurreratzen ditu, eta aurrekontu kooperatiboaren txanda bat exekutatzen du; nukleo bakarreko bide azkarrak zuzenean hurrengo txandara pasatzen da ilara lokalean, zain dauden tiketetan edo erro-esnatzean lanik badago, eta hiru horietan lanik ez dagoenean bakarrik itxaroten du. Tenporizadurerik ez dagoenean eta gidariaren `has_dirty_reclaim()` faltsua denean, `None` pasatzen du mugagabe blokeatzeko; bestela, hurbileneko epe-mugaren arabera itxaronpen mugatua egiten du. Ilara lokala hutsik dagoen egiaztatzeak luzera-kontagailua bakarrik irakurtzen du, ez du prest dagoen eraztuna eskaneatzen. Bereak gidatutako future baten barruan berriz sartzen bada, zuzenean errorea ematen du.
- `Clock` eta `LocalSpawn` inplementatzen ditu; deskonstruktorea ordena finkoan seinaleak itxi, zereginak utzi, hodei laneak bildu eta gidaria askatu.

`SystemClock` `Instant` jatorritik, irakurketak monotono nanosegundoak dira, sistema-lo denbora baztertuta.

### Nukleo mendekotasuna eta zereginak

`CoreContext` prestutasun ilara, zeregin aktibo taula, denbora-errotua, nukleo arteko sartzailuko tikiak eta blokeo-poola gordetzen ditu.

- `new`, `with_now_ns`: zerotik edo irakurketa emandutik sortu.
- `enter`: mendekotasunaren barruan sartu zaindariak deskonstruitu arte; `spawn` zereginak eratorri.
- `drive_budget`, `drive_until_idle`, `drain_remote`: elkarlan aurrekontu bat exekutatu, atzealderoraino aurreratu, edo kanpoko tikiak baino ez prozesatu.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: denbora-lerroa aurreratu eta kontsultatu.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` banatze gabeko prestutasun ilara da, `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` eta luzeak kontsultatzeko metodoak ematen dituena; `drive_budget` `DriveStat { polled, has_more }` bueltatzen du. Forma finkoa `L1_RING_CAP`, `LIFO_STREAK_MAX` eta `COOP_BUDGET` konstanteek deskribatzen dute.

`spawn_local` eta `try_spawn_local` uneko mendekotasun barruko zereginak eratorri, `yield_now` behin utzi eta berriztatzea FIFO aldeari eman. `RawTask` eta `LocalWakeHandle` zeregin mailako orduak, utzitzea, piztea eta elkarlotzea ematen dituzte; `TaskSched` zeregina eraman duen ordu kontrua da, `TaskHdr` 56 byte finkoko zeregin-goiburua, `current_owner_id` uneko hodeiaren jabe-zenbakia bueltatzen du.

`JoinHandle<T>` `Future<Output = io::Result<T>>` inplementatzen du, `is_finished`, `cancel`, `detach` eta `abort` ematen dituena. `JoinResultExt` emaitzan `exec_error`, `is_cancelled`, `is_panicked` eta `unwrap_or_cancel` ematen ditu, utzitzea eta panikoa bereizita trata daitezen.

### Denboreztatzea

`TimerWheel` lau mailako bit-map denbora-errotua da; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` montaketa, deseginatzea, aurreraketa eta kontsulta estaltzen dituzte; `TOTAL_SLOT`, `WHEEL_SPAN` eta `NS_PER_TICK` bere marka finkoak deskribatzen dituzte.

`sleep` eta `sleep_until` barne `TimerNode` duen `Sleep` bueltatzen dute, memoria banatu gabe; `timeout` eta `timeout_at` `Timeout<F>` bueltatzen dute, gehiegibidea `Elapsed` gisa iragartzen; `interval` `Interval` bueltatzen du, `tick` zikloan aurreratu eta pilatutako urratzak saltokatu. `Deadline` `Instant` edo nanosegundo irakurketa onartzen du.

`register_reclaim`, `try_register_reclaim` eta `unregister_reclaim` mendekotasun barruko 1 Hz berreskuratu-hazkiak kudeatzen dituzte, `RECLAIM_INTERVAL_NS` zikloarekin; `TimerStat { fired, reclaimed }` aurreraketa batean piztu ziren nodo kopurua eta exekutatutako hazki kopurua iragartzen du.

### Blokeo-poola

`BlockingPool` lehen `spawn`-ean hodei lanari lehenengoa sortzen du; `idle_timeout` gainditzen duten hodeiek beren buruak irauskitzen dute.

- `new`, `with_wake`: ziklo-pizte iturriarekin gabe zein ziklo-pizte iturriarekin sortu.
- `spawn`: itxiera bidali eta `BlockingHandle<R>` bueltatu.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: zenbakiak behatu edo poola itxi.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: muga lehia `DEFAULT_MAX_THREAD`, atzealdero lehia `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>` inplementatzen du, `is_finished`, `cancel` eta `abort` ematen dituena; manipulua baztertzeak zeregin utzitzen du.
- `spawn_blocking` eta `try_spawn_blocking`: uneko mendekotasun barruko itxierak bidali.

### Nukleo arteko piztea eta akatsak

`WakeDrainQueue` hodei jabe aldeko sartzailuko tikiak dira, `set_remote_wake` ziklo-pizte iturria instalatzen du; `WakeReturn` kanpoko hodeiari ematen zaigun ekoizle manipulua da; `WakerRef` mailegatu pizgarria da, kontagarria ez duen.

Nukleo mendekotasun bakoitzeko sartzailua hodei jabe eta mendekotasun-zenbakiarekin zati erregistroan erregistratuta dago; zeregina tiki itzulera bidean zenbakiaren bidez ekoizle manipulua hartzen du. Sartzailua itxita dagoenean baino ez da ez-erregistroa egiten; beraz heldutako tikiak bidaltzaileak bertan askatzen ditu.

`ExecError` zeregin utzitzea, zeregin panikoa, exekuziora falta eta exekuziora itxita bereizten ditu, eta `std::io::Error` bihur daiteke.
