# hio_exec

Kernel ng uniprosesor na pag-ayos para sa hio. Isang OS thread ay eksklusibo sa isang exec core; ang lahat ng task, ready queue, time wheel, at blocking pool ay nakapangalan sa thread na iyon; ang hot path ng pag-ayos ay walang lock at walang atomiko na utos.

Tatlong bagay ang ibinibigay nito sa upper layer: paglikha at pagpapagising ng task, pagpapagising ng task ayon sa deadline, at pagbibigay ng blocking call sa off-core thread. Ang completion event ay ipinagbibigay ng driver ng caller, kaya ang iisang kernel ay maaaring tumakbo sa real platform driver at sa pure-memory na deterministic test backend.

## Pagsusuri sa Pagganap

${ ./bench.md }

## Pangunahing Katangian

- Biased reference counting: Ang 56-byte na task header ay gumagamit ng ordinaryong count sa owner thread; ang cross-core na cloned waker lamang ang gumagamit ng remote count; ang local wake, clone, at release ay lahat ay ordinaryong read/write.
- Nakapaghaing task slot: ang limang kategorya ng sukat mula 128 hanggang 2048 bayt ay inihahati mula 16 KiB na page ayon sa 16-bayt na pag-align; bawat core ay may cache ng mga libang bloke; ang hot path ng paglikha at pagtapos ay walang atomiko na utos; ang address ay hindi nagbabago habang nabubuhay ang task; kapag ang lahat ng buong page na bloke ay ibinalik, ang page ay direkta na ibinabalik sa global allocator; ang sukat na kategorya na walang gumagamit na loob ng isang 1 Hz na beat ay ipinuputol din ang cache na bloke pabalik sa page, kaya ang idle na core ay hindi matagal na humawak ng memory. Ang future na may hihinging alignment na higit sa 16 bayt ay bumabalik sa indibidwal na heap allocation.
- Zero-atomic na root wake: ang wake ng root future ng `block_on` ay ipinapakita ang refcount at wake flag sa normal na unit ng owning thread; ang local wake, clone, at release ay walang atomiko na utos; lamang ang nakaklon sa ibang thread na wake ang umuaging sa strong ref at lumalagay sa loop gamit ang atomic field. Ang cross-core wake ay nailalabas sa isang lockless na hook slot, na hindi na naglilipat ng lock sa bawat wake; sa close signal, pinaghihintay muna ang mga in-transit na cross-core signal na lumabas, pagkatapos ang naging local ref ay inilipat sa strong ref count, at ang naglaan na wake ay kinolektahin ng huling thread na nag-release nito.
- Ilang beses na pagsakli: bawat loop ng executor ay isang beses lamang ang context entry; ang wake ticket, time advance, at task drive ay gumagamit ng parehong entry state; ang walang timer na loop ay lazy sampling ng clock reclaim ayon sa 64-loop na beat; ang idle o pure local na loop ay hindi na tumatawag sa clock bawat loop.
- Remote wake-driven na adaptive spin: lamang kapag may totoong cross-core na ticket na bumalik, o ang root future ay nakita ang remote wake, ay ire-reset ang dwell budget na `SHORT_SPIN_CNT`; bawat spin na walang nakatanggap na trabaho ay nababawasan nang kalahati. Kaya ang pure single-core na I/O loop ay zero spin bago ang kernel wait, at kaya ring makakuha ng susunod na wake pag may remote producer burst.
- Hindi humihawak ng ref ang task: ang task na inilagay sa core context ay nakakatawag lamang ng context id, inbox pointer, at generation; bawat paglikha at pag-release ay isang beses na kulang sa ref count; ang cross-core ticket ay diretso sa inbox na iyon, hindi na nagscan ng global registry. Ang inbox ay ginagamit ulit ayon sa generation, at ang naging lapas na ticket ay ibinabalik sa sender, kaya ang naglaan na wake ay hindi nagwawrite sa bagong context.
- Zero-allocation ready queue: Ang 2 KB na fixed ring ay permanenteng nasa L1 cache, may isang recently-woken slot at isang intrusive overflow linked list na nagmumula sa mga field ng task header; pagkatapos ng peak, bumabalik ang queue sa fixed footprint.
- Constant-time na timing: ang four-level 64-slot bitmap na time wheel ay 4 KB lamang; ang susunod na deadline ay isang beses na hihiling gamit ang bitmap rotation at trailing zero count, at lahat ng blangkong slot ay naliligtasan. Ang `with_tick_ns` ay maaaring palitan ang tick sa 250 µs o 500 µs; ang four-level 64-slot na layout at 4 KB na space ay hindi nagbabago, ngunit ang representable span ng buong wheel ay lumiliit kasama ang tick; ang sub-tick deadline ay pumapasa sa precise nanosecond fast path, at kapag hindi pa dumating ay hindi ginagalaw ang linked list; kapag nag-cascade, ang buong due linked list ay naa-ambag sa isang batch na redistribute, at ang FIFO sa loob ng isang slot ay nauunlad. Ang batch cancel ay isang beses lamang na recompute pagkatapos alisin ang kasalukuyang minimum, upang maiwasan ang isa-isang rescans.
- Weighted group scheduling: ang auxiliary scheduling group ay pinili ayon sa minimum scaled virtual runtime; ang share conversion ay ginamit na ang precomputed fixed-point reciprocal, isang multiply-add at isang right shift na sapat na para sa billing, walang na integer division; bawat 8 task ay isang beses na sample ng monotonic clock, at ang batch average ay ibinubutang sa bawat task, na nagsisilbing share feedback at nababawasan ang clock calls; ang core na hindi gamitin ang auxiliary group ay ganap na naliligtas sa idle reset.
- Idle memory reclaim: ang 1 Hz na reclaim hook ay umuunlad kasama ang loop; ang slot table, buffer pool, o driver ay maaaring ibalik ang libreng physical memory nito, walang kailangan ng dedicated na timer task; ang hooks ay nakalatag sa isang dense slot table na may generation; ang deregister at liveness check ay constant-time; ang beat snapshot ay gumagamit ng parehong buffer; sa stable na runtime ay walang na allocation; ang idle na sukat na kategorya ng task slot table ay nakakabit din sa beat na ito, at lamang kapag may cache na bloke ay isinasama ang susunod na reclaim time sa dwell ceiling.
- Lazy-start na blocking pool: ang unang blocking task lamang ang lumilikha ng unang worker thread; pagkatapos ng idle timeout, ang thread ay bumababa; ang core na hindi gumagamit ng blocking capability ay walang natitirang thread; ang resulta ay ipinapasa sa lockless na single-value channel; ang waiting side ay walang lock habang naga-poll; ang cancel at pool shutdown ay naitutranslata sa malinaw na error.
- Ordered shutdown: Ang executor ay muna sa sarado ang root wake, susundan ang pag-cancel ng active tasks, pagpapatay ng timer wheel, pag-join ng worker threads, at sa huli ang pag-release ng driver; ang mga late wake ay tutalumpak lamang sa closed signal.
- Dobleng landas ng `no_std` + `alloc`: ang default na `std` feature ay nag-aalok ng system clock, blocking thread pool, at std lib error conversion; kapag pinatagos ang default feature, ang scheduling kernel, time wheel, at ticket inbox ay ganap na na-compile; ang local state ay ginagamit na ng isang unified slot interface; sa bare-metal na platform ay maaaring gamitin ang `register_bare_tls_hook` para sa "current core id + per-core slot pointer" callback; kapag walang nakarehistro, bumabagsak sa built-in na static slot ng core 0.

## Estruktura ng mga File

| File                    | Nilalaman                                                                          |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Package-level na overview at pag-export ng public interface.                       |
| `src/task/`             | Task header, biased reference counting, state machine, at raw task handle. |
| `src/slab.rs`           | Per-core na sukat na kategorya ng task slot cache, 16 KiB na page slicing at page-level reclaim.  |
| `src/tls.rs`            | Unified na slot ng per-core local state, host thread-local at bare-metal slot callback.   |
| `src/cold_mutex.rs`     | Cold-path na exclusivity: host `Mutex` o bare-metal single-byte na spinlock.      |
| `src/portable.rs`       | Panik convergence, refcount overflow termination at yield fallback.             |
| `src/waker.rs`          | Dual-path wake table, borrowed waker, at cross-core ticket inbox.                  |
| `src/queue/`            | Ready ring, overflow linked list, cooperative budget, at core context. |
| `src/timer/`            | Time wheel, mga sleep at timeout primitive, periodic timing, at reclamation hooks. |
| `src/blocking.rs`       | On-demand na blocking thread pool na may idle exit (sa `std` lamang).       |
| `src/exec/`             | Executor loop, system clock, at shutdown order. |
| `src/join.rs`           | Task join handle at result extension.                                              |
| `src/comb.rs`           | Zero-allocation na `join`, `try_join`, `select`, at `Either`. |
| `src/error.rs`          | Mga sanhi ng task failure.                                                         |
| `examples/exec_loop.rs` | Buong demo: task spawning, yielding, timing, blocking, at cleanup sa pag-shutdown. |

## Paggamit at Interface

```rust
//! Pagpapatakbo ng isang `Executor` sa deterministic na mock backend: paglikha ng task,
//! collaborative yield, paghihintay sa sleep, interval, at timeout, paglalagay ng isang
//! blocking closure, pag-a-attach ng 1 Hz na reclaim hook, at pagpapakita ng
//! pag-cancel ng background task kapag na-destruct ang executor.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Binibilang ang bilang ng tinanggap na reclaim beat.
struct TickHook {
  /// Bilang ng tinanggap na beat.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Ipinapalagong isang flag kapag inabot ng hawak nito na future.
struct DropProbe {
  /// Flag na hihintay kasama ang main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demo ng kolektadong halaga.
struct Summary {
  /// Output ng inilagay na task, nababasa gamit ang `JoinResultExt`.
  joined: u32,
  /// Output ng task na inilagay sa pamamagitan ng free entry.
  nested: u32,
  /// Output ng na-offload na blocking closure.
  offloaded: u32,
  /// Bilang ng tinanggap na reclaim beat habang natutulog ang root future.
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
    // Nagre-yield ang task na inilagay tatlong beses bago ang produksyon ng halaga.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Ang free entry ay tumuturo sa context na pinasok ng kasalukuyang thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Ang blocking closure ay nagpapaanlabad ng core, at naituturo ang resulta sa loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Isang beat bawat period, na hango sa iisang 4 KB na time wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Ang inner sleep ay lumampas sa deadline, kaya ang race ay unang nawalan ng deadline.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Ang na-cancel na task ay nag-uulat ng cancel imbes na return value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Pag lumampas ng mock clock sa isang interval, umu-trigger ang 1 Hz hook.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Nagdadaan ang background task dito; kapag inabot ang executor, ma-canceleto ito.
    // Ang probe ay nakuha ng future, kaya ang hindi pa naga-poll na task ay naitatagos pa rin.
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

Ang buong demo ay nasa `examples/exec_loop.rs`, na tumatakbo sa deterministic test backend.

## Interface

### Executor

Ang `Executor<D, C = SystemClock>` ay alias ng `ExecutorWithClock<D, C>` sa `std`, na nakakabit ng isang core context sa isang driver; ang bare-metal ay walang system clock, kaya ang `Executor<D, C>` ay kailangang ipakita ang clock type. Isang generic struct ang naglalaman ng magkasinggawang dalawang build; ang loop at close order ay isang beses lamang na sinulat.

- `new`, `with_driver_clock`, `with_clock`: bumubuo gamit ang system clock, driver's own clock, o anumang clock; ang `new` ay available sa `std` lamang.
- `driver`, `ctx`, `local_wake`, `enter`: pagkuha ng driver, core context, loop wake handle, o pagpasok sa context.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: paglikha ng task, pagpapasa ng blocking closure, pag-set ng config bago ang creation ng pool; ang huli dalawa ay nasa `std` lamang.
- `set_poll_budget`, `poll_budget`: pag-install o pagbasa ng poll budget; ang `PollBudget` ay hinahati sa cooperative task budget at user-mode busy poll budget; ang `from_mode` ay nag-mapping ng `PollMode::BusyPoll` sa isang spin window na hindi lalampasin ng 50 µs, at ang ibang waiting strategy ay nananatili sa interrupt budget.
- `register_reclaim`, `unregister_reclaim`: pagdagdag o pag-alis ng 1 Hz reclaim hook.
- `block_on`: nagpapatakbo ng root future. Bawat loop, unang linisin ang cross-core ticket, ilipat ang time wheel at reclaim beat, at gawin ang isang cooperative budget na loop; ang single-core fast path ay direktang pumapasok sa susunod na loop kapag may trabaho pa sa local queue, pending ticket, o root wake; lamang kapag walang laman ang tatlo ay naghihintay. Walang timer at ang driver `has_dirty_reclaim()` ay false, ipinasa ang `None` para sa walang hanggan na block; kung hindi, bounded wait ayon sa pinakamalapit na deadline. Ang local empty queue check ay nagbabasa lamang ng length count, hindi nagscan ng ready ring. Kapag walang deadline ang time wheel, walang reclaim hook, at ang driver ay hindi dirty, ang loop ay nalalampasan ang pagbasa ng clock; ang reading ay nakaupo sa huling advance na posisyon; ang nakatagong relative deadline at periodic beat ay unang ginawa ng clock ang refresh ng reading, pagkatapos ay na-resolve sa absolute time. Ang reentrancy sa sariling driven future ay direct error.
- Kinakatawan ang `Clock` at `LocalSpawn`; ang destructor ay sumusunod sa fixed order ng pag-sara ng signal, pag-cancel ng tasks, pag-join ng worker threads, at pag-release ng driver.

Ang `SystemClock` ay may origin na `Instant`, ang reading ay monotonic nanoseconds na hindi kasama ang system sleep time, available sa `std` lamang. Sa bare-metal, ang caller ang nagpapakita ng sariling `Clock` gamit ang `with_clock`.

### Core Context at Task

`CoreContext` ang nagbabantay ng ready queue, active task table, timer wheel, cross-core ticket inbox, at blocking pool.

- `new`, `with_now_ns`: galing sa zero o sa given na reading.
- `enter`: pumasok sa context hanggang sa ang guard ay mawala; `spawn` ang lumilikha ng task.
- `drive_budget`, `drive_until_idle`, `drain_remote`: i-execute ang isang cooperative budget, tumakbo hanggang idle, o i-process lamang ang remote tickets.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: pag-advance at pag-query ng timeline; ang `next_deadline_ns` ay nagbabasa ng cache na na-refresh sa bawat arm, disarm, at advance; ang query mismo ay hindi nagbibili ng time wheel.
- `next_slab_reclaim_ns`: susunod na 1 Hz na beat ng task slot idle reclaim, ibinalik lamang kapag may cache na bloke.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; ang `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` ay nasa `std` lamang.

Ang `ReadyQueue` ay zero-allocation na ready queue, na-access gamit ang `CoreContext::ready`; ang internal ay binubuo ng `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear`, at length query; ang `drive_budget` ay binibigay ang `DriveStat { polled, has_more }`. Ang fixed shape ay inilarawan ng mga konstante `L1_RING_CAP`, `LIFO_STREAK_MAX`, at `COOP_BUDGET`.

Ang `spawn_local` at `try_spawn_local` ay naglilipat ng task sa kasalukuyang active na context; ang `yield_now` ay nagre-yield isang beses at ipinapasa ang reorder sa FIFO end. Ang `RawTask` ay nag-aalok ng task-level na scheduling, cancel, wake, at join; ang `TaskSched` ay ang scheduler contract na dala ng task; ang `TaskHdr` ay fixed na 56-bayt na task header; ang `current_owner_id` ay bumabalik ng owner id ng kasalukuyang thread.

Ang join task na naghihintay sa `JoinHandle<T>` ay pinapag-una sa FIFO end imbes na sa recent wake slot: ang mga kaklase task na kumawala ay karaniwang matatapos sa iisang loop; ang pagpaunang pagpatakbo ng join side ay magpapatuloy lang sa block. Ang `JoinHandle<T>` ay naka-implement ng `Future<Output = ExecResult<T>>`; sa `std` ang alias ay `io::Result<T>`, sa bare-metal ay allocation-agnostic na `hio_trait::IoResult<T>`; may `is_finished`, `cancel`, `detach`, at `abort`. Ang `JoinResultExt` ay nag-aalok ng `exec_error`, `is_cancelled`, `is_panicked`, at `unwrap_or_cancel` sa result, na nagbibigay-daan sa paghihiwalay ng cancel at panic.

### Timing

Ang `TimerWheel` ay four-level na bitmap time wheel; ang `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` ay saklaw ng arm, disarm, advance, at query; ang `SLOT_CNT`, `WHEEL_SPAN`, at `NS_PER_TICK` ay inilarawan ang fixed slot at default tick; ang `tick_ns` at `span_ns` ay nire-report ang current tick at naibibilang na max span. Ang `WHEEL_SPAN` ay laging binibilang sa tick (2²⁴ na beat), kaya `span_ns = WHEEL_SPAN × tick_ns`: default na 1 ms ay ~4.7 oras, 250 µs ay ~70 minuto, 125 µs ay ~35 minuto.

Ang `sleep` at `sleep_until` ay bumabalik ng `Sleep` na may embedded na `TimerNode`, walang allocation; ang node ay in-place init sa unang poll, kaya ang inner na future na ready at hindi pa naga-poll na `Timeout` ay nakikillang deadline description lamang, walang na-build na node; ang `node` ay bumabalik ng `None` bago ang unang poll. Ang `timeout` at `timeout_at` ay bumabalik ng `Timeout<F>`, ang timeout ay nire-report ng `Elapsed`; ang `interval` ay bumabalik ng `Interval`, ang `tick` ay naga-advance ayon sa period at nalalampasan ang mga nag-accumulate na beat. Ang `Deadline` ay tumatanggap ng `Instant` (`std` lamang) o nanosecond reading.

`register_reclaim`, `try_register_reclaim`, at `unregister_reclaim` ay nagmamadala ng 1 Hz na reclaim hook na pumasok sa context; ang periyodo ay `RECLAIM_INTERVAL_NS`, at ang pagrehistro ay nagbabalik ng `ReclaimId` na may generasyon; ang `TimerStat { fired, reclaimed }` ay nag-uulat ng bilang ng mga node na naitrigger at mga hook na isinagawa sa isang advance.

`WeakReclaim<T>` ay nagbababa ng `Rc<T>` sa weak reference bago irehistro; ang reclaim beat ay hindi papalawak ng buhay ng owner: bawat beat ay isang pagsubok lamang ng upgrade, kapag ang owner ay libre na, nagiging no-op ito, at ang `is_alive` at `has_reclaim` ay parehong nagbabalik ng `false`; ang idle loop naman ay humihinto nang walang hanggan batay dito. `new` ay nagpapalibot ng owner, `is_alive` ay direktang tumitingin sa liveness.

### Blocking Pool

Ang buong blocking pool ay nasa `std` feature. Ang `BlockingPool` ay lumilikha ng unang worker thread sa unang `spawn` lamang; ang thread na lumampas sa `idle_timeout` ay nagsasariling lumabas.

- `new(cfg)`, `with_wake(cfg, wake)`: ayon sa configuration ay lumilikha ng pool; ang pangalawa ay may kasamang loop wake source.
- `spawn`: nag-submit ng closure at nagbabalik ng `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observation ng mga counts o pag-shutdown ng pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: default na limit ay `DEFAULT_MAX_THREAD`, default na idle ay `DEFAULT_IDLE_TIMEOUT`; ang `worker_init` ay isang hook na isang beses lamang na ginagawa ng bawat worker thread bago ang unang task; default ay no-op; maaari gamitin ng platform para sa energy-efficient core binding o background QoS.
- `BlockingHandle` ay nagtatapos ng `Future<Output = io::Result<R>>` na may `is_finished`, `cancel`, at `abort`; ang pag-ihihan ng handle ay pag-cancel ng task.
- `spawn_blocking` at `try_spawn_blocking`: nag-submit ng closure sa kasalukuyang entered context.

### Cross-core Wake at Error

`WakeDrainQueue` ay inbox ng ticket sa owner thread side; ang `set_remote_wake` ay nag-i-install ng loop wake source; ang `WakeReturn` ay producer handle na ipinapasa sa remote thread.

Bawat core context na inbox ay narehistro sa sharded registry gamit ang owner thread at context ID; ang tasks ay tumutuklas ng producer handle lamang kapag bumabalik ang ticket. Ang inbox ay unregistered lamang sa pag-sara; ang mga late tickets ay inirerelase ng sender sa lugar.

Ang `ExecError` ay nagsasaayos ng task cancel, task panic, walang executor, at closed executor; sa `std` ay naibububod sa `std::io::Error`, sa bare-metal ay naibububod sa `hio_trait::IoError`, at ang specific na sanhi ay naka-encode sa raw system code field; kaya ang `JoinResultExt` ay nakakapaghihiwalay pa rin ng cancel at panic. Ang `TaskWakeRef` ay 8-bayt na zero-atomic na handle, ang `TaskHdr` ay 56-bayt; parehong nakapirmi sa compile-time `assert_size!`.

## Detalye ng Pagsusuri sa Pagganap

${ ./bench/detail.md }
