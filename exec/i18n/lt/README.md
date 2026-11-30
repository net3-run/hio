[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio vienbranduolio planavimo branduolys. Viena operacinės sistemos gija išskirtinai valdo vykdymo branduolį; užduotys, pasiruošusiųjų eilės, laiko ratas ir blokavimo telkinys priklauso tai gijai, o karštajame planavimo kelyje nėra nei užraktų, nei atominių instrukcijų.

Aukštesniajam sluoksniui jis teikia tris galimybes: kurti ir pažadinti užduotis, pažadinti užduotis pagal terminus ir perduoti blokuojančius iškvietimus už branduolio esančioms gijoms. Užbaigimo įvykius pateikia iškvietėjo tvarkyklė, todėl tas pats branduolys gali veikti tiek su realios platformos tvarkykle, tiek su deterministiniu testavimo posistemiu, veikiančiu tik atmintyje.

## Pagrindinės ypatybės

- Šališkas nuorodų skaičiavimas: 56 baitų užduoties antraštėje savininko gijoje naudojamas įprastas skaitliukas, o nuotolinis skaičiavimas taikomas tik tarp branduolių klonuotiems pažadintuvams; vietiniai pažadinimai, klonavimas ir atlaisvinimas atliekami įprastais skaitymais ir rašymais.
- Užduotys nelaiko nuorodų: iš branduolio konteksto sukurtos užduotys įrašo tik savininko giją ir konteksto numerį, todėl kuriant ir atlaisvinant atliekama po vieną nuorodos skaitliuko operaciją mažiau; gautųjų dėžutė pagal numerį surandama tik grįžus kvitams.
- Paskirstymų nereikalaujanti pasiruošusiųjų eilė: 2 KB fiksuotas žiedas nuolat lieka pirmojo lygio podėlyje, taip pat yra vienas paskutinio pažadinimo lizdas ir intruzinis perpildymo susietasis sąrašas, pakartotinai naudojantis užduoties antraštės laukus; apkrovos antplūdžiui nurimus eilė vėl užima fiksuotą vietą.
- Konstantinio laiko laikmačiai: keturių lygių, 64 lizdų bitų žemėlapių laiko ratas iš viso užima 4 KB; kitas terminas vienu veiksmu nustatomas pasukant bitų žemėlapį ir skaičiuojant galinius nulius, o visi tušti lizdai praleidžiami.
- Neveiklios atminties atgavimas: 1 Hz atgavimo kabliukas vykdomas kartu su ciklu, todėl lizdų lentelės, buferių telkiniai arba tvarkyklės gali grąžinti neveiklią fizinę atmintį be atskiros periodinės užduoties.
- Tik prireikus paleidžiamas blokavimo telkinys: darbo gija sukuriama tik pirmosiai blokuojančiai užduočiai, o pasibaigus neveiklumo terminui gija savaime baigia darbą; branduoliuose, nenaudojančiuose blokavimo galimybės, gijų nelieka.
- Kontroliuojamas išjungimas: vykdytojas pirmiausia uždaro šakninį pažadinimą, tada atšaukia aktyvias užduotis, išvalo laiko ratą, palaukia darbo gijų užbaigimo ir tik galiausiai atlaisvina tvarkyklę; pavėluoti pažadinimai pataiko tik į jau uždarytą signalą.

## Failų išdėstymas

| Failas                  | Turinys                                                                                                   |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Paketo apžvalga ir viešos sąsajos eksportai.                                                              |
| `src/task.rs`           | Užduoties antraštė, šališkas nuorodų skaičiavimas, būsenų automatas ir neapdorota užduoties rankenėlė.    |
| `src/waker.rs`          | Dviejų kelių pažadinimo lentelė, pasiskolintas pažadintuvas ir tarpbranduolinių kvitų gautųjų dėžutė.     |
| `src/queue.rs`          | Pasiruošusiųjų žiedas, perpildymo sąrašas, kooperatyvinis biudžetas ir branduolio kontekstas.             |
| `src/timer.rs`          | Laiko ratas, miego ir skirtojo laiko primityvai, periodinis laikmatis ir atgavimo kabliukas.              |
| `src/blocking.rs`       | Blokavimo gijų telkinys, kuriame gijos kuriamos pagal poreikį ir baigia darbą neveiklumui pasibaigus.     |
| `src/exec.rs`           | Vykdytojo ciklas, sistemos laikrodis ir išjungimo seka.                                                   |
| `src/join.rs`           | Užduoties sujungimo rankenėlė ir rezultato plėtiniai.                                                     |
| `src/error.rs`          | Užduoties nesėkmės priežastys.                                                                            |
| `examples/exec_loop.rs` | Išsami demonstracija: užduočių kūrimas, vykdymo perdavimas, laikmačiai, blokavimas ir valymas išjungiant. |

## Naudojimas ir sąsajos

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

Išsamią demonstraciją, vykdomą deterministiniame testavimo posistemyje, žr. `examples/exec_loop.rs`.

## Sąsajos

### Vykdytojas

`Executor<D, C = SystemClock>` susieja branduolio kontekstą su tvarkykle.

- `new`, `with_driver_clock`, `with_clock`: konstruoja atitinkamai su sistemos laikrodžiu, pačios tvarkyklės laikrodžiu arba bet kuriuo laikrodžiu.
- `driver`, `ctx`, `local_wake`, `enter`: atitinkamai grąžina tvarkyklę, branduolio kontekstą, ciklo pažadinimo rankenėlę arba įžengia į kontekstą.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: sukuria užduotį, pateikia blokuojantį uždarymą ir nustato telkinio konfigūraciją prieš jį sukuriant.
- `register_reclaim`, `unregister_reclaim`: prideda arba pašalina 1 Hz atgavimo kabliukus.
- `block_on`: valdo šakninį future. Kiekviename rate pirmiausiai išvalomi tarpbranduoliniai bilietai, judinami laiko ratas ir atgavimo taktas, vykdomas vienas kooperacinis biudžetas; vienbranduolio greito keliu, kai vietinėje eilutėje, laukiančiuose bilietuose ar šakniniame pabudime dar yra darbo, tiesiog pereinama į kitą ratą – laukiama tik kai visi trys šaltiniai tušti. Laikmačiui nebūnant ir variklio `has_dirty_reclaim()` būnant klaidinga, perduodamas `None` be galo blokavimui, kitaip – ribotas laukimas pagal artimiausią terminą. Vietinės tuščios eilutės patikra skaito tik ilgio skaitiklį, neskenuoja pasiruošimo žiedo. Kartotinis įkvietimas savaime varomo future viduje tiesiogiai sukelia klaidą.
- Įgyvendina `Clock` ir `LocalSpawn`; naikinimo metu fiksuota tvarka uždaromas signalas, atšaukiamos užduotys, laukiama darbo gijų užbaigimo ir atlaisvinama tvarkyklė.

`SystemClock` naudoja `Instant` kaip atskaitos tašką, rodo monotonišką laiką nanosekundėmis ir neįtraukia sistemos miego laiko.

### Branduolio kontekstas ir užduotys

`CoreContext` valdo pasiruošusiųjų eilę, aktyvių užduočių lentelę, laiko ratą, tarpbranduolinių kvitų gautųjų dėžutę ir blokavimo telkinį.

- `new`, `with_now_ns`: sukuria kontekstą su nuliniu arba nurodytu laiko rodmeniu.
- `enter`: įžengia į kontekstą ir lieka jame, kol sunaikinamas sargybinis objektas; `spawn` sukuria užduotį.
- `drive_budget`, `drive_until_idle`, `drain_remote`: vykdo vieną kooperatyvinio biudžeto ratą, dirba iki neveiklumo arba apdoroja tik nuotolinius kvitus.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: valdo laiko juostos poslinkį ir užklausas.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` yra paskirstymų nereikalaujanti pasiruošusiųjų eilė, teikianti `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` ir ilgio užklausą; `drive_budget` grąžina `DriveStat { polled, has_more }`. Fiksuotą struktūrą apibūdina konstantos `L1_RING_CAP`, `LIFO_STREAK_MAX` ir `COOP_BUDGET`.

`spawn_local` ir `try_spawn_local` kuria užduotis kontekste, į kurį šiuo metu įžengta, o `yield_now` vieną kartą perduoda vykdymą ir palieka pertvarkymą FIFO galui. `RawTask` ir `LocalWakeHandle` suteikia užduoties lygio planavimo, atšaukimo, pažadinimo ir sujungimo galimybes; `TaskSched` yra užduoties turima planuotojo sutartis, `TaskHdr` – fiksuota 56 baitų užduoties antraštė, o `current_owner_id` grąžina dabartinės gijos savininko numerį.

`JoinHandle<T>` įgyvendina `Future<Output = io::Result<T>>` ir teikia `is_finished`, `cancel`, `detach` bei `abort`. `JoinResultExt` rezultatui suteikia `exec_error`, `is_cancelled`, `is_panicked` ir `unwrap_or_cancel`, todėl atšaukimą ir paniką galima apdoroti atskirai.

### Laikmačiai

`TimerWheel` yra keturių lygių bitų žemėlapių laiko ratas; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` apima prijungimą, atjungimą, poslinkį ir užklausas; `TOTAL_SLOT`, `WHEEL_SPAN` ir `NS_PER_TICK` apibūdina jo fiksuotą skalę.

`sleep` ir `sleep_until` grąžina `Sleep` su integruotu `TimerNode` ir nepaskirsto atminties; `timeout` ir `timeout_at` grąžina `Timeout<F>`, o pasibaigus terminui praneša `Elapsed`; `interval` grąžina `Interval`, o `tick` pastumia pagal periodą ir praleidžia sukauptus taktus. `Deadline` priima `Instant` arba laiko rodmenį nanosekundėmis.

`register_reclaim`, `try_register_reclaim` ir `unregister_reclaim` valdo įžengto konteksto 1 Hz atgavimo kabliukus, kurių periodas yra `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` praneša per vieną poslinkį suveikusių mazgų ir įvykdytų kabliukų skaičių.

### Blokavimo telkinys

`BlockingPool` pirmąją darbo giją sukuria tik pirmojo `spawn` metu; gijos, neveiklios ilgiau nei `idle_timeout`, savaime baigia darbą.

- `new`, `with_wake`: sukuria telkinį atitinkamai be ciklo pažadinimo šaltinio arba su juo.
- `spawn`: pateikia uždarymą ir grąžina `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: leidžia stebėti skaitiklius arba išjungti telkinį.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: numatytasis limitas `DEFAULT_MAX_THREAD`, numatytoji neveiklumo trukmė `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` įgyvendina `Future<Output = io::Result<R>>`, teikia `is_finished`, `cancel` ir `abort`; sunaikinus rankenėlę užduotis atšaukiama.
- `spawn_blocking` ir `try_spawn_blocking`: pateikia uždarymą kontekste, į kurį šiuo metu įžengta.

### Tarpbranduoliniai pažadinimai ir klaidos

`WakeDrainQueue` yra savininko gijos pusės kvitų gautųjų dėžutė, o `set_remote_wake` įdiegia ciklo pažadinimo šaltinį; `WakeReturn` yra nuotolinei gijai perduodama gamintojo rankenėlė; `WakerRef` yra pasiskolintas pažadintuvas, nedidinantis skaitliuko.

Kiekvieno branduolio konteksto gautųjų dėžutė registruojama segmentuotame registre pagal savininko giją ir konteksto numerį, o gamintojo rankenėlė pagal numerį paimama tik tada, kai užduotis grąžina kvitą. Išregistruojama tik uždarius gautųjų dėžutę, o pavėluotus kvitus siuntėjas atlaisvina vietoje.

`ExecError` skiria užduoties atšaukimą, užduoties paniką, vykdytojo nebuvimą ir uždarytą vykdytoją; ją galima konvertuoti į `std::io::Error`.
