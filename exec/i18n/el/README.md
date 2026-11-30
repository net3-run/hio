[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Ο μονοπυρικός πυρήνας προγραμματισμού του hio. Ένα νίαμα του λειτουργικού συστήματος κατέχει αποκλειστικά έναν πυρήνα εκτέλεσης· εργασίες, ουρά ετοιμότητας, τροχός χρονισμού και πομπός αποκλεισμού ανήκουν όλα σε αυτό το νίαμα. Η καυτή διαδρομή προγραμματισμού δεν αποκτά κλείδωματα ούτε εκδίδει ατομικές εντολές.

Παρέχει στα επάνω επίπεδα τρεις λειτουργίες: δημιουργία και αφύπνιση εργασιών, αφύπνιση εργασιών κατά προθεσμία, και παραχώρηση κλήσεων αποκλεισμού σε νίματα εκτός πυρήνα. Τα γεγονότα ολοκλήρωσης παραδίδονται από τον οδηγό του κλητή, οπότε ο ίδιος πυρήνας τρέχει τόσο σε πραγματικούς οδηγούς πλατφόρμας όσο και σε καθοριστικό δοκιμαστικό backend καθαρά μνήμης.

## Βασικά χαρακτηριστικά

- Μεροληπτικός μετρητής αναφορών: Η κεφαλίδα εργασίας 56 bytes χρησιμοποιεί απλό μετρητή στο νίαμα ιδιοκτήτη· μόνο ο διαπεραστικός κλώνος αφυπνιστή χρησιμοποιεί τον απομακρυσμένο μετρητή. Τοπική αφύπνιση, κλωνοποίηση και απελευθέρωση είναι απλές ανάγνωση-εγγραφή.
- Οι εργασίες δεν κατέχουν αναφορές: Οι εργασίες που παράγονται μέσω του συνόλου πυρήνα καταγράφουν μόνο το νίαμα ιδιοκτήτη και τον αριθμό συνόλου, εξοικονομώντας έναν μετρητή αναφοράς σε δημιουργία και απελευθέρωση αντίστοιχα· το θυρωρείο ανακτά τον αριθμό μόνο όταν το δελτίο επιστρέφει.
- Ουρά ετοιμότητας χωρίς 할location: Σταθερό δακτύλιο 2 KB μόνιμα στην κρυψέδα L1, συμπληρωμένο από ένα πλαίσιο πρόσφατης αφύπνισης και έναν επεμβατικό κατάλογο υπερχείλισης που επαναχρησιμοποιεί πεδία της κεφαλίδας εργασίας· μετά την υποχώρηση της αιχμής, η ουρά επιστρέφει στο σταθερό μέγεθος.
- Σταθερός χρόνος χρονισμού: Τροχός χρονισμού τέσσάρων επιπέδων, 64 πλαίσιμα bitmap, συνολικά 4 KB· η επόμενη προθεσμία υπολογίζεται σε έναν κύκλο μέσω περιστροφής bitmap και καταμέτρησης τελικών μηδενών· όλα τα κενά πλαίσια παραλείπονται.
- Ανάκτηση αδρανούς μνήμης: Η σμυρίδα ανάκτησης 1 Hz προχωρά με τον κύκλο· οι πίνακες πλατφόρμα, οι πομποί buffer ή οι οδηγοί μπορούν μέσω αυτής να επιστρέψουν αδρανές φυσική μνήμη, χωρίς καθορισμένο χρονοπρόγραμμα εργασίας.
- Πομπός αποκλεισμού καθυστερημένης εκκίνησης: Μόνο το πρώτο καθυστερημένο task δημιουργεί νίαμα εργασίας· μετά από λήξη αδράνειας τα νίαματα αποσύρονται αυτόματα. Οι πυρήνες που δεν χρησιμοποιούν αποκλεισμό δεν αφήνουν πίσω τους νίαματα.
- Τακτοποιημένο κλείσιμο: Ο εκτελεστής πρώτα κλείνει τη ριζική αφύπνιση, ακυρώνει τις ενεργές εργασίες, εκκαθαρίζει τον τροχό χρονισμού, συγχωνεύει τα νίαματα εργασίας και τελικά απελευθερώνει τον οδηγό· οι καθυστερημένες αφύπνισης θα προορίζονται μόνο για το ήδη κλειστό σήμα.

## Δομή αρχείων

| Αρχείο                  | Περιεχόμενο                                                                                               |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Σύνοψη επιπέδου package και εξαγωγή δημόσιας διεπαφής.                                                    |
| `src/task.rs`           | Κεφαλίδα εργασίας, μεροληπτικός μετρητής αναφορών, μηχανή κατάστασης και ακέραιο handle εργασίας.         |
| `src/waker.rs`          | Διπλό διαδρομής πίνακας αφύπνισης, δανεισμένος αφυπνιστής και διαπεραστικό θυρωρείο δελτίων.              |
| `src/queue.rs`          | Δακτύλιος ετοιμότητας, κατάλογος υπερχείλισης, συνεργατικός προϋπολογισμός και σύνολο πυρήνα.             |
| `src/timer.rs`          | Τροχός χρονισμού, πρωτόκολλα ύπνου και λήξης, περιοδικός χρονισμός και σμυρίδα ανάκτησης.                 |
| `src/blocking.rs`       | Πομπός νιμάτων αποκλεισμού, δημιουργία κατά ανάγκη και αποχώρηση κατά αδράνεια.                           |
| `src/exec.rs`           | Κύκλος εκτελεστή, ρολόι συστήματος και σειρά κλεισίματος.                                                 |
| `src/join.rs`           | Handle σύνδεσης εργασίας και επέκταση αποτελέσματος.                                                      |
| `src/error.rs`          | Αιτίες αποτυχίας εργασιών.                                                                                |
| `examples/exec_loop.rs` | Πλήρης παρουσίαση: παραγωγή εργασιών, παραχώρηση, χρονισμός, αποκλεισμός και καθαρισμός κατά το κλείσιμο. |

## Χρήση και διεπαφή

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

Η πλήρης παρουσίαση βρίσκεται στο `examples/exec_loop.rs`, εκτελούμενο σε καθοριστικό δοκιμαστικό backend.

## Διεπαφή

### Εκτελεστής

Το `Executor<D, C = SystemClock>` συνδέει ένα σύνολο πυρήνα με έναν οδηγό.

- `new`, `with_driver_clock`, `with_clock`: Σύνθεση με ρολόι συστήματος, ρολόι του οδηγού ή οποιονδήποτε ρολόι, αντίστοιχα.
- `driver`, `ctx`, `local_wake`, `enter`: Αποκτά τον οδηγό, το σύνολο πυρήνα, το handle κυκλικής αφύπνισης, ή εισέρχεται στο σύνολο.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: Παράγει εργασία, υποβάλλει κλείστμα αποκλεισμού, ή ρυθμίζει τη δομή πριν τη δημιουργία του πομπός.
- `register_reclaim`, `unregister_reclaim`: Πρόσθεση ή αφαίρεση σμυρίδας ανάκτησης 1 Hz.
- `block_on`: Οδηγεί το ριζικό future. Κάθε γύρος ξεκινά με τον καθαρισμό των δια-επεξεργαστικών πιστοποιητικών, την προώθηση του χρονικού τροχού και του ρυθμού ανάκτησης και την εκτέλεση ενός συντονιστικού προϋπολογισμού· η μονοεπεξεργαστική γρήγορη διαδρομή μεταβαίνει απευθείας στον επόμενο γύρο όταν υπάρχει εργασία στην τοπική ουρά, στα εκκρεμή πιστοποιητικά ή στο ριζικό ξύπνημα, και αναμένει μόνο όταν και τα τρία είναι κενά. Όταν δεν υπάρχουν χρονοδιαγράμματα και το `has_dirty_reclaim()` του οδηγού επιστρέφει ψευδές, περνά `None` για ατελή μπλοκάρισμα· αλλιώς, η αναμονή περιορίζεται στο πλησιέστερο όριο αποσβολής. Η δοκιμή κενής τοπικής ουράς διαβάζει μόνο τον μετρητή μήκους, χωρίς να σαρώσει τον δακτύλιο έτοιμης. Η επανεισχώρηση μέσα στο ίδιο το future που οδηγεί επιφέρει άμεσο σφάλμα.
- Υλοποιεί `Clock` και `LocalSpawn`· η καταστροφή κλείνει τα σήματα, ακυρώνει τις εργασίες, συγχωνεύει τα νίαματα εργασίας και απελευθερώνει τον οδηγό σε σταθερή σειρά.

Το `SystemClock` έχει ως σημείο αναφοράς το `Instant`· οι αναγνώσεις είναι μονότονα νανοδευτερόλεπτα, με εξαίρεση τον χρόνο ύπνου του συστήματος.

### Σύνολο πυρήνα και εργασίες

Το `CoreContext` κατέχει την ουρά ετοιμότητας, τον πίνακα ενεργών εργασιών, τον τροχό χρονισμού, το διαπεραστικό θυρωρείο δελτίων και τον πομπό αποκλεισμού.

- `new`, `with_now_ns`: Δημιουργία από μηδέν ή από δεδομένη ανάγνωση.
- `enter`: Είσοδος στο σύνολο μέχρι την καταστροφή της φρουράς· `spawn`: παραγωγή εργασίας.
- `drive_budget`, `drive_until_idle`, `drain_remote`: Εκτέλεση ενός κύκλου συνεργατικού προϋπολογισμού, εκτέλεση μέχρι αδράνεια, ή επεξεργασία μόνο απομακρυσμένων δελτίων.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: Προώθηση και ερώτηση χρονικού άξονα.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

Η `ReadyQueue` είναι ουρά ετοιμότητας χωρίς 할location, παρέχοντας `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` και ερώτηση μήκους· το `drive_budget` επιστρέφει `DriveStat { polled, has_more }`. Ο σταθερός σχήμα περιγράφεται από τους σταθερούς `L1_RING_CAP`, `LIFO_STREAK_MAX` και `COOP_BUDGET`.

Το `spawn_local` και το `try_spawn_local` παράγουν εργασίες στο τρέχον εισερχόμενο σύνολο· το `yield_now` παραχωρεί έναν κύκλο και παραδίδει τον επαναπρογραμματισμό στο άκρο FIFO. Η `RawTask` και η `LocalWakeHandle` παρέχουν προγραμματισμό, ακύρωση, αφύπνιση και σύνδεση επιπέδου εργασίας· το `TaskSched` είναι η συμφωνία προγραμματιστή που συνοδεύει την εργασία, η `TaskHdr` είναι κεφαλίδα εργασίας σταθερού μεγέθους 56 bytes, και το `current_owner_id` επιστρέφει τον αριθμό ιδιοκτήτη του τρέχοντος νίματος.

Το `JoinHandle<T>` υλοποιεί `Future<Output = io::Result<T>>` και παρέχει `is_finished`, `cancel`, `detach` και `abort`. Το `JoinResultExt` παρέχει `exec_error`, `is_cancelled`, `is_panicked` και `unwrap_or_cancel` στο αποτέλεσμα, επιτρέποντας διακριτική επεξεργασία ακύρωσης και πανικού.

### Χρονισμός

Η `TimerWheel` είναι τροχός χρονισμού bitmap τέσσάρων επιπέδων· `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` καλύπτουν στήριξη, αποσύριση, προώθηση και ερώτηση· `TOTAL_SLOT`, `WHEEL_SPAN` και `NS_PER_TICK` περιγράφουν τη σταθερή κλίμακα.

Τα `sleep` και `sleep_until` επιστρέφουν `Sleep` με ενσωματωμένο `TimerNode` χωρίς 할location· τα `timeout` και `timeout_at` επιστρέφουν `Timeout<F>` με λήξη να αναφέρει `Elapsed`· το `interval` επιστρέφει `Interval` και το `tick` προωθεί κατά περιόδους παραλείποντας συσσωρευμένους παλμούς. Το `Deadline` δέχεται `Instant` ή ανάγνωση σε νανοδευτερόλεπτα.

Τα `register_reclaim`, `try_register_reclaim` και `unregister_reclaim` διαχειρίζονται σμυρίδες ανάκτησης 1 Hz στο εισερχόμενο σύνολο, με περίοδο `RECLAIM_INTERVAL_NS`· το `TimerStat { fired, reclaimed }` αναφέρει τον αριθμό ενεργοποιημένων πλατφόρμα και εκτελεσμένων σμυρίδων σε μία προώθηση.

### Πομπός αποκλεισμού

Ο `BlockingPool` δημιουργεί το πρώτο νίαμα εργασίας μόνο κατά την πρώτη `spawn`· νίαματα που υπερβαίνουν το `idle_timeout` σε αδράνεια αποχωρούν αυτόματα.

- `new`, `with_wake`: Δημιουργία χωρίς ή με πηγή κυκλικής αφύπνισης.
- `spawn`: Υποβάλλει κλείστμα και επιστρέφει `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: Παρατήρηση μετρητών ή κλείσιμο πομπός.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: Προκαταρκτικό όριο `DEFAULT_MAX_THREAD`, προεπιλεγμένη αδράνεια `DEFAULT_IDLE_TIMEOUT`.
- Το `BlockingHandle` υλοποιεί `Future<Output = io::Result<R>>` και παρέχει `is_finished`, `cancel` και `abort`· η απόρριψη του handle ακυρώνει την εργασία.
- `spawn_blocking` και `try_spawn_blocking`: Υποβολή κλειστού στο τρέχον εισερχόμενο σύνολο.

### Διαπεραστική αφύπνιση και σφάλματα

Η `WakeDrainQueue` είναι το θυρωρείο δελτίων στη πλευρά του νίματος ιδιοκτήτη· `set_remote_wake`: εγκατάσταση πηγής κυκλικής αφύπνισης· `WakeReturn`: handle παραγωγέα που παραδίδεται σε απομακρυσμένο νίαμα· `WakerRef`: δανεισμένος αφυπνιστής χωρίς αύξηση μετρητή.

Το θυρωρείο κάθε συνόλου πυρήνα καταγράφεται σε καταχωρητικό τμημάτων με το νίαμα ιδιοκτήτη και τον αριθμό συνόλου· η εργασία ανακτά το handle παραγωγέα κατά αριθμό μόνο όταν το δελτίο επιστρέφει. Η αφαίρεση γίνεται μόνο κατά το κλείσιμο του θυρωρείου· καθυστερημένα δελτία απελευθερώνονται από τον αποστολέα στο σημείο.

Το `ExecError` διακρίνει ακύρωση εργασίας, πανικό εργασίας, έλλειψη εκτελεστή και κλειστό εκτελεστή· μετατρεπόμενο σε `std::io::Error`.
