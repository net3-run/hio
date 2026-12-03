# hio_exec

Ο μονοπυρικός πυρήνας προγραμματισμού του hio. Ένα νήμα λειτουργικού συστήματος κατέχει αποκλειστικά έναν πυρήνα εκτέλεσης· αποστολές, ουρές έτοιμων, τροχός χρόνου και blocking pool ανήκουν στο νήμα αυτό. Η θερμή διαδρομή προγραμματισμού δεν χρησιμοποιεί κλειδώματα ούτε εκλύει ατομικές εντολές.

Παρέχει στα επάνω επίπεδα τρεις λειτουργίες: δημιουργία και αφύπνιση εργασιών, αφύπνιση εργασιών κατά προθεσμία, και παραχώρηση κλήσεων αποκλεισμού σε νίματα εκτός πυρήνα. Τα γεγονότα ολοκλήρωσης παραδίδονται από τον οδηγό του κλητή, οπότε ο ίδιος πυρήνας τρέχει τόσο σε πραγματικούς οδηγούς πλατφόρμας όσο και σε καθοριστικό δοκιμαστικό backend καθαρά μνήμης.

## Αξιολόγηση Απόδοσης

${ ./bench.md }

## Βασικά χαρακτηριστικά

- Μεροληπτικός μετρητής αναφορών: Η κεφαλίδα εργασίας 56 bytes χρησιμοποιεί απλό μετρητή στο νίαμα ιδιοκτήτη· μόνο ο διαπεραστικός κλώνος αφυπνιστή χρησιμοποιεί τον απομακρυσμένο μετρητή. Τοπική αφύπνιση, κλωνοποίηση και απελευθέρωση είναι απλές ανάγνωση-εγγραφή.
- Πάγιντα task slots: πέντε κατηγορίες μεγέθους (128–2048 bytes) κομμένες από σελίδες 16 KiB με ευθυγράμμιση 16 bytes, cache ελεύθερων blocks ανά πυρήνα. Η θερμή διαδρομή spawn και completion δεν εκλύει ατομικές εντολές, η διεύθυνση δεν μεταβάλλεται στη διάρκεια ζωής της αποστολής. Όταν όλα τα blocks μιας σελίδας επιστραφούν, η σελίδα παραδίδεται απευθείας στον παγκόσμιο allocator. Κατηγορία μεγέθους χωρίς χρήση για συνεχή 1 Hz beat επιστρέφει επίσης τα cached blocks στη σελίδα, ώστε idle cores να μην κρατούν μνήμη μακροχρόνια. Future με απαίτηση ευθυγράμμισης άνω των 16 bytes υποχωρεί σε ανεξάρτητη heap allocation.
- Μηδενός-ατομική ριζική εγείρωση: Ο waker της ριζικής future στο `block_on` τοποθετεί τον αριθμητή αναφορών και το wake bit σε κανονικά (non-atomic) cells του owner thread. Τοπική εγείρωση, clone και release δεν εκλύουν ατομικές εντολές. Μόνο wakers που κλωνοποιήθηκαν σε άλλο thread αναβαθμίζονται σε strong ref και ειδοτούν μέσω ατομικού πεδίου σε loop. Δια-πυρηνική εγείρωση εκλύεται μέσω ενός lock-free hook slot, χωρίς κλείδωμα ανά wake. Στα shutdown signals: πρώτα περιμένει exit in-flight δια-πυρηνικών signals, μετά μετατρέπει surviving local refs σε strong ref count. Late wakers回収ονται από το τελευταίο thread που τους απελευθερώνει.
- Μονή είσοδος στον loop: Ο executor κάνει μία μοναδική context entry ανά γύρο. Wake tickets, time advance και task driving share τη μία entry state. Γύροι χωρίς timer κάνουν lazy sampling reclaim του ρολογιού σε ρυθμό 64 γύρων. Idle ή καθαρά τοπικοί loops δεν καλούν πια ρολόι κάθε γύρο.
- Adaptive spin οδήγημα από remote wake: Το parking budget επαναφέρεται στο `SHORT_SPIN_CNT` μόνο όταν πραγματικά δια-πυρηνικά tickets επιστρέψαν ή όταν η ριζική future παρατηρήσει remote wake. Κάθε spin που δεν αναμονή work halved. Καθαρός single-core I/O loop έχει thus zero spin πριν kernel wait, ενώ σε remote producer bursts αρπαγής του next wake.
- Αποστολές χωρίς refs: Αποστολές spawned μέσω core context καταγράφουν μόνο context ID, inbox pointer και generation. Spawn και release αντιστοιχούν σε ciascuno μία fewer ref count. Δια-πυρηνικά tickets πέφτουν απευθείας στο inbox, χωρίς σάρωση global registry. Inbox ανακυκλώνεται per generation. Expired tickets επιστρέφουν στον sender, ώστε late wakers να μην γράψουν σε νέο context.
- Ουρά ετοιμότητας χωρίς 할location: Σταθερό δακτύλιο 2 KB μόνιμα στην κρυψέδα L1, συμπληρωμένο από ένα πλαίσιο πρόσφατης αφύπνισης και έναν επεμβατικό κατάλογο υπερχείλισης που επαναχρησιμοποιεί πεδία της κεφαλίδας εργασίας· μετά την υποχώρηση της αιχμής, η ουρά επιστρέφει στο σταθερό μέγεθος.
- Constant-time timing: 4-level 64-slot bitmap timer wheel, 4 KB total. Next deadline υπολογίζεται σε μία move με bitmap rotation και trailing-zero count. All empty slots skipped. Το `with_tick_ns` επιτρέπει αλλαγή tick σε 250 µs ή 500 µs. 4-level 64-slot layout και 4 KB footprint αμετάβλητα, full-wheel representable span μειώνεται per tick. Sub-tick deadlines walk precision-nanosecond fast path, pending list untouched until due. Cross-cascade re-distributes entire due list in batch, FIFO preserved within same slot. Batch cancel re-computes once after removing current minimum, avoiding per-item re-scan.
- Weighted-group scheduling: Αγωνιστικά scheduling groups select via minimum scaled virtual runtime. Share conversion uses precomputed fixed-point reciprocal: one multiply-add + one right-shift suffices for billing, no integer division. Billing samples monotonic clock every 8 tasks, books per-task at batch mean, preserving share feedback while reducing clock calls. Cores that never used a helper group skip idle reset entirely.
- Idle memory reclaim: 1 Hz reclaim hook advances with the loop. Slot tables, buffer pools, or drivers can return idle physical memory without a dedicated timer task. Hooks stored in a generation-tagged dense slot table. Deregistration and liveness check are O(1). Beat snapshot reuses the same buffer, no allocation at steady state. Task slot table's idle size class also hooks this beat, and only includes next reclaim time in spin cap when cached blocks actually exist.
- Lazy-init blocking pool: First blocking task creates the worker thread. Idle-timeout threads exit on their own. Cores without blocking capability leave no residual threads. Result returned via lock-free single-value channel. Polling side no-locks. Cancel and pool close both resolve to definite errors.
- Τακτοποιημένο κλείσιμο: Ο εκτελεστής πρώτα κλείνει τη ριζική αφύπνιση, ακυρώνει τις ενεργές εργασίες, εκκαθαρίζει τον τροχό χρονισμού, συγχωνεύει τα νίαματα εργασίας και τελικά απελευθερώνει τον οδηγό· οι καθυστερημένες αφύπνισης θα προορίζονται μόνο για το ήδη κλειστό σήμα.
- `no_std` + `alloc` dual-track: Default `std` feature provides system clock, blocking thread pool, and std error conversion. With default off, scheduling kernel, timer wheel, and ticket inbox compile fully. Local state carried by a unified slot interface. Bare-metal can register a "current core ID + per-core slot pointer" callback via `register_bare_tls_hook`. Unregistered falls back to core 0's built-in static slot.

## Δομή αρχείων

| Αρχείο                  | Περιεχόμενο                                                                                               |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Σύνοψη επιπέδου package και εξαγωγή δημόσιας διεπαφής.                                                    |
| `src/task/`             | Κεφάλι εργασίας, μερολημμένος αριθμός αναφοράς, αυτομάτης κατάστασης και αρχική λαβή εργασίας.       |
| `src/slab.rs`           | Cache task slots ανά πυρήνα per size class, 16 KiB paging slabs και page-level reclaim.  |
| `src/tls.rs`            | Ενιαίο core-local state slot, host thread-local και bare-metal slot callback.   |
| `src/cold_mutex.rs`     | Cold-path mutex: host `Mutex` ή bare-metal single-byte spinlock.      |
| `src/portable.rs`       | Panic consolidation, ref-count overflow termination και yield fallback.             |
| `src/waker.rs`          | Διπλό διαδρομής πίνακας αφύπνισης, δανεισμένος αφυπνιστής και διαπεραστικό θυρωρείο δελτίων.              |
| `src/queue/`            | Δακτύλιος ετοιμότητας, λίστα υπερχύματος, προϋπολογισμός συνεργασίας και πλαίσιο πυρήνα.             |
| `src/timer/`            | Ροδέλα χρόνου, πρωτότυπα ύπνου και λήξης χρόνου, περιοδικός χρονισμός και hook ανακλήσεως.       |
| `src/blocking.rs`       | On-demand blocking thread pool με idle exit (μόνο `std`).       |
| `src/exec/`             | Κύκλος εκτελεστή, ρολόι συστήματος και σειρά κλεισίματος.                   |
| `src/join.rs`           | Handle σύνδεσης εργασίας και επέκταση αποτελέσματος.                                                      |
| `src/comb.rs`           | Zero-allocation `join`, `try_join`, `select` και `Either`. |
| `src/error.rs`          | Αιτίες αποτυχίας εργασιών.                                                                                |
| `examples/exec_loop.rs` | Πλήρης παρουσίαση: παραγωγή εργασιών, παραχώρηση, χρονισμός, αποκλεισμός και καθαρισμός κατά το κλείσιμο. |

## Χρήση και διεπαφή

```rust
//! Οδήγηση ενός `Executor` σε deterministic mock backend: spawn αποστολών,
//! cooperative yield, αναμονή sleep, interval και timeout, offload ενός
//! blocking closure, mounting 1 Hz reclaim hook, και επίδειξη κατάστροσης
//! background tasks κατά την αποσύνθεση του executor.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Μετράει τα beats reclaim που δέχτηκε.
struct TickHook {
  /// Αριθμός beats που δέχτηκε.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sets flag όταν το future που το κατέχει απορριφθεί.
struct DropProbe {
  /// Flag κοινό με το main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Επίδειξη συλλεχθέντος value.
struct Summary {
  /// Output spawned task, διαβασμένο μέσω `JoinResultExt`.
  joined: u32,
  /// Output task spawned μέσω free entry.
  nested: u32,
  /// Output offloaded blocking closure.
  offloaded: u32,
  /// Beats reclaim δέχτηκαν κατά τη sleep της ριζικής future.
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
    // Spawned task yielding τρεις φορές πριν παράγει value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Free entry δείχνει στο context που έβαλε αυτό το thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blocking closure τρέχει off-core και επιστρέφει αποτέλεσμα μέσω loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Ένα beat ανά period, παρ' από τον ίδιο 4 KB timer wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Inner sleep υπερβαίνει deadline, άρα race times out πρώτα.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Cancelled task αναφέρει cancellation αντί return value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Μετά τη διασχίσεως mock clock ένα interval, 1 Hz hook fires.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Background task park здесь. Dropping τον executor το cancel.
    // Probe caught από future, άρα unpolled task το απορρίπτει και πάλι.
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

Η πλήρης παρουσίαση βρίσκεται στο `examples/exec_loop.rs`, εκτελούμενο σε καθοριστικό δοκιμαστικό backend.

## Διεπαφή

### Εκτελεστής

`Executor<D, C = SystemClock>` είναι alias του `ExecutorWithClock<D, C>` υπό `std`, δεσμεύοντας ένα core context με ένα driver. Bare-metal δεν έχει system clock, άρα `Executor<D, C>` απαιτεί explicit clock type. Ένα μόνο generic struct φέρει και τα δύο builds, loop και close sequence γραμμένο μία φορά.

- `new`, `with_driver_clock`, `with_clock`: construction με system clock, driver's own clock ή οποιονδήποτε clock, αντίστοιχα. `new` διαθέσιμο μόνο υπό `std`.
- `driver`, `ctx`, `local_wake`, `enter`: Αποκτά τον οδηγό, το σύνολο πυρήνα, το handle κυκλικής αφύπνισης, ή εισέρχεται στο σύνολο.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: spawn task, submit blocking closure, configuration του pool πριν creation. Τα δύο τελευταία υπάρχουν μόνο υπό `std`.
- `set_poll_budget`, `poll_budget`: install ή read poll budget. `PollBudget` διαχωρίζει cooperative task budget και user-mode busy-poll budget. `from_mode` χαρτογραφεί `PollMode::BusyPoll` σε spin window ≤ 50 µs, οι υπόλοιπες wait strategies διατηρούν interrupt budget.
- `register_reclaim`, `unregister_reclaim`: Πρόσθεση ή αφαίρεση σμυρίδας ανάκτησης 1 Hz.
- `block_on`: drives τη ριζική future. Κάθε γύρος: πρώτα καθαρισμός δια-πυρηνικών tickets, προώθηση timer wheel και reclaim beat, execution ενός cooperative budget. Single-core fast path: αν local queue, pending tickets ή root wake έχουν ακόμα work,直行 στο επόμενο γύρο. Απ' ο,τι και τα τρία κενά, αναμονή. Χωρίς timer και `has_dirty_reclaim()` false, περνά `None` για unlimited block. Αλλιώς bounded wait στο πιο近期的 deadline. Local empty-queue check διαβάζει μόνο length counter, δεν σαράνει το ready ring. Γύρος χωρίς deadline, χωρίς reclaim hook και dirty driver skip ροή ρολογιού, reading μένει στην τελευταία advance. Relative deadlines και periodic beats που mount μετά πρώτα refresh το reading με ρολόι, μετά resolve σε absolute time. Re-entry σε self-driven future αποδίδει error άμεσα.
- Υλοποιεί `Clock` και `LocalSpawn`· η καταστροφή κλείνει τα σήματα, ακυρώνει τις εργασίες, συγχωνεύει τα νίαματα εργασίας και απελευθερώνει τον οδηγό σε σταθερή σειρά.

`SystemClock` με origin `Instant`, reading σε monotonic nanoseconds, αποκλείει system suspend time. Διαθέσιμο μόνο υπό `std`. Bare-metal: ο caller περνά το δικό του `Clock` μέσω `with_clock`.

### Σύνολο πυρήνα και εργασίες

Το `CoreContext` κατέχει την ουρά ετοιμότητας, τον πίνακα ενεργών εργασιών, τον τροχό χρονισμού, το διαπεραστικό θυρωρείο δελτίων και τον πομπό αποκλεισμού.

- `new`, `with_now_ns`: Δημιουργία από μηδέν ή από δεδομένη ανάγνωση.
- `enter`: Είσοδος στο σύνολο μέχρι την καταστροφή της φρουράς· `spawn`: παραγωγή εργασίας.
- `drive_budget`, `drive_until_idle`, `drain_remote`: Εκτέλεση ενός κύκλου συνεργατικού προϋπολογισμού, εκτέλεση μέχρι αδράνεια, ή επεξεργασία μόνο απομακρυσμένων δελτίων.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: advance και query της timeline. `next_deadline_ns` διαβάζει cache που refresh σε κάθε mount, unmount και advance. Η ίδια η query δεν borrows τον timer wheel.
- `next_slab_reclaim_ns`: επόμενο 1 Hz beat task slot idle reclaim, επιστρέφεται μόνο όταν υπάρχουν cached blocks.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`. `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` υπάρχουν μόνο υπό `std`.

`ReadyQueue` zero-allocation ready queue, προσβάσιμο μέσω `CoreContext::ready`. Εσωτερικά: `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` και length query. `drive_budget` επιστρέφει `DriveStat { polled, has_more }`. Fixed shape περιγράφεται από `L1_RING_CAP`, `LIFO_STREAK_MAX` και `COOP_BUDGET`.

`spawn_local` και `try_spawn_local` spawn task στο τρέχον entered context. `yield_now` yield一次的 και παραδίδει rescheduling στο FIFO end. `RawTask` παρέχει task-level scheduling, cancel, wake και join. `TaskSched` scheduler contract που φέρει το task. `TaskHdr` fixed 56-byte task header. `current_owner_id` επιστρέφει owner ID του τρέχοντος thread.

Join task που περιμένει `JoinHandle<T>`排队 στο FIFO end μέσω completion notification αντί για most-recent wake slot: same-level tasks που ολοκλήρωσαν μόλις συνήθως τελειώνουν στον ίδιο γύρο. Έκτελεση του joiner πρώτα απ' ότι απλώς το re-blocks. `JoinHandle<T>` υλοποιεί `Future<Output = ExecResult<T>>`. Υπό `std` το alias είναι `io::Result<T>`. Bare-metal: allocation-agnostic `hio_trait::IoResult<T>`. Παρέχει `is_finished`, `cancel`, `detach` και `abort`. `JoinResultExt` παρέχει στο result: `exec_error`, `is_cancelled`, `is_panicked` και `unwrap_or_cancel`, ώστε cancellation και panic να διαχωρίζονται.

### Χρονισμός

`TimerWheel` 4-level bitmap timer wheel. `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` καλύπτουν mount, unmount, advance και query. `SLOT_CNT`, `WHEEL_SPAN` και `NS_PER_TICK` περιγράφουν fixed slots και default tick. `tick_ns` και `span_ns` report runtime tick και maximum representable span. `WHEEL_SPAN` μέτρησε πάντα σε ticks (2²⁴ beats). Άρα `span_ns = WHEEL_SPAN × tick_ns`: default 1 ms ≈ 4.7 ώρες, 250 µs ≈ 70 λεπτά, 125 µs ≈ 35 λεπτά.

`sleep` και `sleep_until` επιστρέφουν `Sleep` με embedded `TimerNode`, χωρίς allocation. Το node initializes in-place στο πρώτο poll. `Timeout` που το inner future είναι ήδη ready και δεν poll ποτέ γράφει μόνο deadline description, δεν constructs node. `node` επιστρέφει `None` πριν το πρώτο poll. `timeout` και `timeout_at` επιστρέφουν `Timeout<F>`, timeout report `Elapsed`. `interval` επιστρέφει `Interval`, `tick` advance ανά period και skip backlog beats. `Deadline` αποδέχεται `Instant` (μόνο `std`) ή nanosecond reading.

Το `register_reclaim`, το `try_register_reclaim` και το `unregister_reclaim` διαχειρίζονται το hook ανάκτησης 1 Hz που εισέρχεται στο πλαίσιο, η περίοδος είναι `RECLAIM_INTERVAL_NS`, η εγγραφή επιστρέφει `ReclaimId` με γενιά; Το `TimerStat { fired, reclaimed }` αναφέρει τον αριθμό των κόμβων που πυροδοτήθηκαν και των hooks που εκτελέστηκαν σε μία προώθηση.

Το `WeakReclaim<T>` υποβαθμίζει το `Rc<T>` σε αδύναμη αναφορά πριν την εγγραφή· ο ρυθμός ανάκτησης δεν επεκτείνει τη διάρκεια ζωής του ιδιοκτήτη: κάθε παλμός προσπαθεί ανάβαση μόνο μία φορά, όταν ο ιδιοκτήτης έχει απελευθερωθεί γίνεται no-op, τόσο το `is_alive` όσο και το `has_reclaim` επιστρέφουν `false`, ο κύκλος αναμονής αναστέλλεται ατελείωτα βάσει αυτού. Το `new` τυλίγει τον ιδιοκτήτη, το `is_alive` ελέγχει άμεσα τη ζωή.

### Πομπός αποκλεισμού

Blocking pool ολόκληρο κάτω από `std` feature. `BlockingPool` δημιουργεί το πρώτο worker thread στο πρώτο `spawn`. Threads που υπερβούν `idle_timeout` εξέρχονται μόνοι τους.

- Το `new(cfg)`, το `with_wake(cfg, wake)`: δημιουργεί δεξαμενή σύμφωνα με τη διαμόρφωση, το δεύτερο συνδέει πηγή αφύπνισης του κύκλου.
- `spawn`: Υποβάλλει κλείστμα και επιστρέφει `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: Παρατήρηση μετρητών ή κλείσιμο πομπός.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: default upper limit `DEFAULT_MAX_THREAD`, default idle `DEFAULT_IDLE_TIMEOUT`. `worker_init` hook που κάθε worker thread εκτελεί μία φορά πριν το πρώτο task, default no-op. Η platform μπορεί να το χρησιμοποιήσει για energy-efficiency core binding ή background QoS.
- Το `BlockingHandle` υλοποιεί `Future<Output = io::Result<R>>` και παρέχει `is_finished`, `cancel` και `abort`· η απόρριψη του handle ακυρώνει την εργασία.
- `spawn_blocking` και `try_spawn_blocking`: Υποβολή κλειστού στο τρέχον εισερχόμενο σύνολο.

### Διαπεραστική αφύπνιση και σφάλματα

Το `WakeDrainQueue` είναι το ταχυδρομείο εισιτηρίων στην πλευρά του νήματος ιδιοκτήτη, το `set_remote_wake` εγκαθιστά πηγή αφύπνισης του κύκλου; Το `WakeReturn` είναι η λαβή παραγωγού που παραδίδεται στο μακρινό νῦμα.

Το θυρωρείο κάθε συνόλου πυρήνα καταγράφεται σε καταχωρητικό τμημάτων με το νίαμα ιδιοκτήτη και τον αριθμό συνόλου· η εργασία ανακτά το handle παραγωγέα κατά αριθμό μόνο όταν το δελτίο επιστρέφει. Η αφαίρεση γίνεται μόνο κατά το κλείσιμο του θυρωρείου· καθυστερημένα δελτία απελευθερώνονται από τον αποστολέα στο σημείο.

`ExecError` διαχωρίζει task cancellation, task panic, λείπον executor και closed executor. Υπό `std` μετατρέπεται σε `std::io::Error`. Bare-metal: `hio_trait::IoError`, με την αιτία κωδικοποιημένη στο raw system code field. `JoinResultExt` παραμένει ικανή να διαχωρίζει cancellation από panic. `TaskWakeRef` 8-byte zero-atomic handle. `TaskHdr` 56 bytes. Και τα δύο nailed μέσω compile-time `assert_size!`.

## Λεπτομέρειες Αξιολόγησης Απόδοσης

${ ./bench/detail.md }
