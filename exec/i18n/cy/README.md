[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Meichell seilwaith craidd sengl hio. Mae un thread system weithredol yn berchen ar graidd gweithredu ar ben ei ben; mae tasgau, ciau barod, olwyni amser a phoeil blocio i gyd yn perthyn i'r thread hwnnw, nid oes cloddiau ar y llwybr poeth seilwaith ac nid yw'n allyu gorchymynnau atomig.

Mae'n darparu tri pheth i'r haen uwch: creu a gwywo tasgau, gwywo tasgau yn ôl dyddiad cau, a throsglwyddo galwadau blocio i fyny i fyny hreadiau all-graidd. Mae digwyddiadau cwblhau yn cael eu mwyto gan gyrchwr y galwodd, felly gall y meichell unaf redeg ar gyrchwr platfform go iawn neu ar gefndir prawf penderfynol mewn cof ar ben ei ben.

## Nodweddion craidd

- Cyfrif nifer cyfeirio gwrthrychu: mae pen tasg 56 o bytiau yn defnyddio cyfrif arferol ar y thread perchen; dim ond gwyboddion a glofonir gwasg craidd sy'n mynd trwy gyfrif gwyfannol, ac mae gwywo lleol, clofonio a rhyddhau i gyd yn darlleniadau a chlyweidiau arferol.
- Nid yw tasgau'n dal cyfeirion: tasgau a ddeillir trwy gyd-destun craidd yn cofnodi dim ond y thread perchen a rhif y cyd-destun, gan spario cyfrif nifer cyfeirio unwaith ar grifo a rhyddhau; nid yw'r blwch mewn yn cael ei ganfod trwy rhif ond pan fydd tocynnau'n llifo'n ôl.
- Cwdd barod ddim-cydrannu: cylch sefydlog 2 KB sy'n aros mewn cyledd L1, yn ogystal â sloc gwywo diweddaraf a rhestr gorymddel mewntrwsiadol a ddefnyddia maes pen tasg; ar ôl i'r lledbwynt faddau, mae'r cwdd yn dychwelyd at ei lwyth sefydlog.
- Amseru amser cyson: olwyn amser bitmapiad 64 sloc pedr lefel sy'n meddu 4 KB yn gyfan; canfu'r dyddiad cau nesaf mewn un pas trwy droi'r bitmapiad a chyrif sero ol, ac yn sgroli pob sloc gwag.
- Adfer cof gwag: croch adfer 1 Hz sy'n symud gyda'r cylch; gall tabl slociau, pael bfffuriau neu gyrchwr ddefnyddio hynny i dychwelyd cof ffisigol gwag, heb orfod gweithred amseru benodol.
- Pael blocio deilliad hwad: dim ond y tasg blocio cyntaf sy'n creu thread gweithredu; ar ôl i amser terfyn gwag orwedd, mae'r thread yn gadael ar ei ben ei hun; nid yw craiddiau nad ydynt yn defnyddio gallu blocio yn gadael thread gwad.
- Cau trefnus: mae'r gweithredwr yn cau'r gwybodd gwreiddiol yn gyntaf, yna yn canslo tasgau gweithredol, yn clario'r olwyn amser, yn cyfuno threadiau gweithredu, ac yn olaf yn rhyddhau'r gyrchwr; gwybodd hwad yn cwympo ar arwydd wedi cau yn unig.

## Trefediad ffeiliau

| Ffeil                   | Cynnwys                                                                           |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Crynodeb lefel pecyn a allgofnodiad rhyngwynebau cyhoeddus.                       |
| `src/task.rs`           | Pen tasg, cyfrif nifer cyfeirio gwrthrychu, peiriant cyflwr a llawes tasg craidd. |
| `src/waker.rs`          | Tabl gwybo dau lôn, gwybodd cyfran a blwch mewn tocynnau gwasg craidd.            |
| `src/queue.rs`          | Cylch barod, rhestr gorymddel, budled cydweithredol a chyd-destun craidd.         |
| `src/timer.rs`          | Olwyn amser, gwelydd a phrimegau terfyn amser, amseru cyfnodol a chroch adfer.    |
| `src/blocking.rs`       | Pael threadiau blocio a greir ar ddiswydd, sy'n gadael ar wahod.                  |
| `src/exec.rs`           | Cylch gweithredwr, cloc system a drefn cau.                                       |
| `src/join.rs`           | Llawes ymun tasg a chlusteiriad canlyniad.                                        |
| `src/error.rs`          | Rhesymau methiant tasg.                                                           |
| `examples/exec_loop.rs` | Dangosad lawn: deilliad tasgau, gadael, amseru, blocio ac egluro wrth gau.        |

## Defnydd a rhyngwyneb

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

Gweler dangosad lawn yn `examples/exec_loop.rs`, wedi'i redeg ar gefndir prawf penderfynol.

## Rhyngwyneb

### Gweithredwr

Mae `Executor<D, C = SystemClock>` yn cysylltu cyd-destun craidd a gyrchwr at ei gilydd.

- `new`, `with_driver_clock`, `with_clock`: yn adeiladu â chloc system, cloc yr gyrchwr ei hun neu gloc rhydd yn wahanol.
- `driver`, `ctx`, `local_wake`, `enter`: adennlu'r gyrchwr, y cyd-destun craidd, llawes gwybo cylchol, neu symud i mewn i'r cyd-destun.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: deilliad tasg, cyflwyno cudw blocio, gosod ei gyfansoddiad cyn creu'r pael.
- `register_reclaim`, `unregister_reclaim`: ychwanegu neu dynnu croch adfer 1 Hz.
- `block_on`: Gyrru ffwythiant gwreiddiol i'w gyflawni. Yn bob tro, clirir y tocynnau rhyng-nywcleus gyntaf, symudir y olwyn amser a'r tiwt adfer ymlaen, ac gweithredir cyfnod budged gweithweddol; mae'r llwybr cyflym un-nywcleus yn symud yn union at y tro nesaf os oes gwaith parhau yn y tawellfa leol, y tocynnau ar gwrando, neu gogwyddiad gwreiddiol; dim ond pan fo'r tri yn wag y caiff aros. Os oes dim taith amser a bod `has_dirty_reclaim()` yn ffals, pasirir `None` i atal am byth; os na, aros rhwymo hyd at yr amser terfyn agosaf. Mae'r prawf tawellfa wag leol yn darllen cyfrif hyd yn unig, heb swipio'r cylch parod. Bydd ail-enghraifft mewn ffwythiant sydd wedi'i gyrru gan ei hun yn codi gwall yn uniongyrchol.
- Mae'n gweithredu `Clock` a `LocalSpawn`; mae'r dadluniwr yn cau arwyddion, canslo tasgau, cyfuno threadiau gweithredu a rhyddhau'r gyrchwr mewn trefn sefydlog.

Mae `SystemClock` yn defnyddio `Instant` fel tairbwynt, gyda darlleniad mewn nanoeiliadau monotonig, gan hepgor amser gwelydd system.

### Cyd-destun craidd a thasgau

Mae `CoreContext` yn dal cwdd barod, tabl tasgau gweithredol, olwyn amser, blwch mewn tocynnau gwasg craidd a phael blocio.

- `new`, `with_now_ns`: creu o sero neu o ddarlleniad penodedig.
- `enter`: symud i mewn i'r cyd-destun tan i'r gwyliwr ddadlunio; `spawn` yn deillio tasg.
- `drive_budget`, `drive_until_idle`, `drain_remote`: gweithredu cylch o fuddled cydweithredol, gweithredu tan bod yn wag, neu weithredu tocynnau gweddol ond.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: symud ymlaen a chyfeiria ar y llinell amser.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

Mae `ReadyQueue` yn gwd barod ddim-cydrannu, yn darparu `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` a chyfeiria hyd; mae `drive_budget` yn dychwelyd `DriveStat { polled, has_more }`. Mae siâp sefydlog wedi'i ddisgrifio gan `L1_RING_CAP`, `LIFO_STREAK_MAX` a `COOP_BUDGET`.

Mae `spawn_local` a `try_spawn_local` yn deillio tasg i'r cyd-destun presennol a fewngofrodd, mae `yield_now` yn gadael unwaith ac yn rhoi ail-ddrefnu i ben FIFO. Mae `RawTask` a `LocalWakeHandle` yn darparu seilwaith, canslo, gwybo a chyd-ystyriad tasg-lewel; mae `TaskSched` yn gytundeb seilwydd y mae tasg yn ei gario, mae `TaskHdr` yn ben tasg 56 byt sefydlog, mae `current_owner_id` yn dychwelyd rhif perchenwr y thread presennol.

Mae `JoinHandle<T>` yn gweithredu `Future<Output = io::Result<T>>`, yn darparu `is_finished`, `cancel`, `detach` ac `abort`. Mae `JoinResultExt` yn darparu `exec_error`, `is_cancelled`, `is_panicked` ac `unwrap_or_cancel` ar y canlyniad, gan gadw canslo a phanig yn gwahanadwy.

### Amseru

Mae `TimerWheel` yn olwyn amser bitmapiad pedr lefel; mae `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` yn cwmpasu gwthio, diddymu, symud a chyfeiria; mae `TOTAL_SLOT`, `WHEEL_SPAN` a `NS_PER_TICK` yn disgrifio ei gread sefydlog.

Mae `sleep` a `sleep_until` yn dychwelyd `Sleep` sy'n cynnwys `TimerNode`, heb gydrannu; mae `timeout` a `timeout_at` yn dychwelyd `Timeout<F>`, mae terfyn amser yn adrodd `Elapsed`; mae `interval` yn dychwelyd `Interval`, mae `tick` yn symud ymlaen yn ôl y cyfnod ac yn sgroli noderion ar aros. Mae `Deadline` yn derbyn `Instant` neu ddarlleniad nanoeiliad.

Mae `register_reclaim`, `try_register_reclaim` a `unregister_reclaim` yn rheoli croch adfer 1 Hz i mewn i'r cyd-destun, gyda chyfnod o `RECLAIM_INTERVAL_NS`; mae `TimerStat { fired, reclaimed }` yn adrodd nifer nodiadau a ddaeth yn fyw a nifer croch sy'n cael eu gweithredu mewn symudiad un.

### Pael blocio

Mae `BlockingPool` yn creu'r ddedd gweithredu cyntaf wrth gyntaf `spawn`; threadiau sydd yn wag dros `idle_timeout` yn gadael ar eu pen eu hunain.

- `new`, `with_wake`: creu heb neu â ffynhonnell gwybo cylchol.
- `spawn`: cyflwyno cudw ac yn dychwelyd `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: gwylio cyfrifon neu cau'r pael.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: uchafswm diofyn `DEFAULT_MAX_THREAD`, gwag diofyn `DEFAULT_IDLE_TIMEOUT`.
- Mae `BlockingHandle` yn gweithredu `Future<Output = io::Result<R>>`, yn darparu `is_finished`, `cancel` ac `abort`; tynnu'r llawes yn canslo'r tasg.
- `spawn_blocking` a `try_spawn_blocking`: cyflwyno cudw i'r cyd-destun presennol a fewngofrodd.

### Gwybo gwasg craidd a gwallau

Mae `WakeDrainQueue` yn blwch mewn tocynnau ar ochr y thread perchen, mae `set_remote_wake` yn gosod ffynhonnell gwybo cylchol; mae `WakeReturn` yn llawes cynhyrchwr a roddir i fyny i fyny hread pell; mae `WakerRef` yn gwybodd cyfran nad yw'n ychwanegu cyfrif.

Mae blwch mewn pob cyd-destun craidd wedi'i gofnodi mewn cofrestrys llunau gyda rhif y thread perchen a chyf-destun; nid yw tocynnau tasg yn cael eu hanner ond trwy rhif. Mae'r blwch mewn yn cael ei ddaianfod dim ond wrth gau; tocynnau hwad yn cael eu rhyddhau ar y lle gan y gyrru.

Mae `ExecError` yn gwahaniaethu canslo tasg, panig tasg, gweithredwr coll a gweithredwr wedi cau, ac yn gallu cael ei newid i `std::io::Error`.
