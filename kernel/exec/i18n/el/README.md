# hio_exec

Ο μονοπυρικός πυρήνας προγραμματισμού του hio. Ένα νήμα λειτουργικού συστήματος κατέχει αποκλειστικά έναν πυρήνα εκτέλεσης· αποστολές, ουρές έτοιμων, τροχός χρόνου και blocking pool ανήκουν στο νήμα αυτό. Η θερμή διαδρομή προγραμματισμού δεν χρησιμοποιεί κλειδώματα ούτε εκλύει ατομικές εντολές.

Παρέχει στα επάνω επίπεδα τρεις λειτουργίες: δημιουργία και αφύπνιση εργασιών, αφύπνιση εργασιών κατά προθεσμία, και παραχώρηση κλήσεων αποκλεισμού σε νίματα εκτός πυρήνα. Τα γεγονότα ολοκλήρωσης παραδίδονται από τον οδηγό του κλητή, οπότε ο ίδιος πυρήνας τρέχει τόσο σε πραγματικούς οδηγούς πλατφόρμας όσο και σε καθοριστικό δοκιμαστικό backend καθαρά μνήμης.

## Αξιολόγηση Απόδοσης

${ ./bench.md }

## Βασικά χαρακτηριστικά

- Μεροληπτικός μετρητής αναφορών: Η κεφαλίδα εργασίας 56 bytes χρησιμοποιεί απλό μετρητή στο νίαμα ιδιοκτήτη· μόνο ο διαπεραστικός κλώνος αφυπνιστή χρησιμοποιεί τον απομακρυσμένο μετρητή. Τοπική αφύπνιση, κλωνοποίηση και απελευθέρωση είναι απλές ανάγνωση-εγγραφή.
- Πάγιντα task slots: πέντε κατηγορίες μεγέθους (128–2048 bytes) κομμένες από σελίδες 16 KiB με ευθυγράμμιση 16 bytes, cache ελεύθερων blocks ανά πυρήνα. Η θερμή διαδρομή spawn και completion δεν εκλύει ατομικές εντολές, η διεύθυνση δεν μεταβάλλεται στη διάρκεια ζωής της αποστολής. Όταν όλα τα blocks μιας σελίδας επιστραφούν, η σελίδα παραδίδεται απευθείας στον παγκόσμιο allocator. Κατηγορία μεγέθους χωρίς χρήση για συνεχή 1 Hz beat επιστρέφει επίσης τα cached blocks στη σελίδα, ώστε idle cores να μην κρατούν μνήμη μακροχρόνια. Future με απαίτηση ευθυγράμμισης άνω των 16 bytes υποχωρεί σε ανεξάρτητη heap allocation.
- Λευκοί ατομικοί ραγισμοί root: Ο waker της ραγισμένης future `block_on` αποθηκεύει το αριθμητή αναφορών και το bit ραγισμού σε απλές μονάδες του νήματος-κατόχου· τοπικός ραγισμός, κλώνος και αδέσμευση δεν εκδίδουν ατομικές εντολές. Μόνο ένας waker που κλωνοποιείται σε άλλο νήμα αναβαθμίζεται σε ισχυρή αναφορά και κοινοποιεί μέσω ατομικού πεδίου στον βρόχο. Οι δια-πυρήνους ραγισμοί εκδίδονται μέσω ενός lock-free θήκης hook· δεν αποκτάται κλείδωμα για κάθε ραγισμό. Κατά το σήμα κλεισίματος,.await πρώτα τα cross-core σήματα σε προgres να ολοκληρωθούν, στη συνέχεια οι υπάρχουσες τοπικές αναφορές μετατρέπονται σε αριθμητή ισχυρών αναφορών, και καθυστερημένοι waker ανακτούνται από το τελευταίο νήμα που τους αδειάζει.
- Μονή είσοδος στον loop: Ο executor κάνει μία μοναδική context entry ανά γύρο. Wake tickets, time advance και task driving share τη μία entry state. Γύροι χωρίς timer κάνουν lazy sampling reclaim του ρολογιού σε ρυθμό 64 γύρων. Idle ή καθαρά τοπικοί loops δεν καλούν πια ρολόι κάθε γύρο.
- Adaptive spin οδήγημα από remote wake: Το parking budget επαναφέρεται στο `SHORT_SPIN_CNT` μόνο όταν πραγματικά δια-πυρηνικά tickets επιστρέψαν ή όταν η ριζική future παρατηρήσει remote wake. Κάθε spin που δεν αναμονή work halved. Καθαρός single-core I/O loop έχει thus zero spin πριν kernel wait, ενώ σε remote producer bursts αρπαγής του next wake.
- Αποστολές χωρίς refs: Αποστολές spawned μέσω core context καταγράφουν μόνο context ID, inbox pointer και generation. Spawn και release αντιστοιχούν σε ciascuno μία fewer ref count. Δια-πυρηνικά tickets πέφτουν απευθείας στο inbox, χωρίς σάρωση global registry. Inbox ανακυκλώνεται per generation. Expired tickets επιστρέφουν στον sender, ώστε late wakers να μην γράψουν σε νέο context.
- Ουρά ετοιμότητας χωρίς 할location: Σταθερό δακτύλιο 2 KB μόνιμα στην κρυψέδα L1, συμπληρωμένο από ένα πλαίσιο πρόσφατης αφύπνισης και έναν επεμβατικό κατάλογο υπερχείλισης που επαναχρησιμοποιεί πεδία της κεφαλίδας εργασίας· μετά την υποχώρηση της αιχμής, η ουρά επιστρέφει στο σταθερό μέγεθος.
- Χρονικός προγραμματισμός σταθερού χρόνου: ο τετραβάθμιος χρονοτροχός bitmap 64 θέσεων καταλαμβάνει συνολικά 4 KB· το επόμενο χρονικό όριο υπολογίζεται μία φορά μέσω περιστροφής του bitmap και καταμέτρησης των μηδενικών στην ουρά, παραλείποντας όλες τις κενές θέσεις· παρέχονται επίσης ανεξάρτητα `TimerSlot` που μπορούν να επανεγκατασταθούν επί τόπου ή να ακυρωθούν. Το `with_tick_ns` επιτρέπει αλλαγή του χρονικού βήματος σε 250 µs ή 500 µs, διατηρώντας αμετάβλητη τη δοχή τεσσάρων επιπέδων και 64 θέσεων καθώς και την κατανομή 4 KB· η συνολική εκφράσιμη διάρκεια ανά πλήρη κύκλο μειώνεται ανάλογα με το βήμα. Τα χρονικά όρια υποκλίμακας ακολουθούν το ακριβές μονοπάτι νανοδευτερολέπτων· όσο δεν έχουν λήξει, η συνδεδεμένη λίστα παραμένει αμετάβλητη, ενώ κατά τη διασταθμική μετάβαση μεταξύ επιπέδων ολόκληρη η λίστα ληξιπρόθεσμων στοιχείων ανακατανέμεται μαζικά, διατηρώντας τη σειρά FIFO εντός της ίδιας θέσης. Η μαζική ακύρωση πραγματοποιεί έναν μόνο επαναϋπολογισμό αφαιρώντας την τρέχουσα ελάχιστη τιμή, αποφεύγοντας την επανασάρωση στοιχείου προς στοιχείο.
- Ρολόι αργίας και αγκίστριο μετά την αφύπνιση: τα `now_ns` / `now_ms` διαβάζουν το μονότονο ρολόι που αποθηκεύεται προσωρινά από τον εκτελεστή σε κάθε κύκλο, ενώ τα `wall_clock_us` / `wall_clock_ms` αποφεύγουν συχνές κλήσεις συστήματος `clock_gettime` μέσω καθυστέρησης της βαθμονόμησης· το `register_wake_hook` επιτρέπει σε δεξαμενές σύνδεσης ή μηχανές καταστάσεων να καταχωρίζουν ανά γενιά επαναλήψεις χαμηλού κόστους για την επιστροφή από την αφύπνιση στον πυρήνα.
- Ζυγισμένος προγραμματισμός ανά ομάδα: η βοηθητική ομάδα προγραμματισμού επιλέγει με βάση τον ελάχιστο κλιμακωμένο εικονικό χρόνο εκτέλεσης· ο υπολογισμός των μεριδίων αντικαθίσταται από προκατασκευασμένες αντιστροφές σταθερής υποδιαστολής, ώστε η χρέωση να απαιτεί μόνο έναν πολλαπλασιασμό-αθροίσμα και μία δεξιά μετατόπιση, χωρίς ακέραια διαίρεση. Κάθε διερεύνηση χρεώνει βάσει της διαφοράς του ρολογιού, με τη συνεργατική κοπή να αποτελεί το ανώτατο όριο μιας μεμονωμένης χρέωσης· ο χρόνος κατά τον οποίο το νήμα πυρήνα εκτοπίζεται από το λειτουργικό σύστημα δεν καταχωρίζεται στην εκτοπισμένη ομάδα. Ακόμη και η πραγματική αποκλειστική αναμονή εντός του poll καταχωρίζεται ως μία μόνο κοπή, επειδή έχει ήδη καταλάβει ολόκληρο τον πυρήνα και η αποκλεισμένη εργασία θα έπρεπε να ανατεθεί στη δεξαμενή αποκλεισμών· οι πυρήνες που δεν χρησιμοποιούν ποτέ βοηθητικές ομάδες παραλείπουν εντελώς την επαναφορά κατά την αδράνεια.
- Ανάκτηση απρόσμενής μνήμης: Ένα hook ανάκτησης 1 Hz προχωρά μαζί με τον βρόχο· πίνακες θηκών, pools προσαρμογής ή drivers μπορούν μέσω του να επιστρέψουν αναρμόστρα φυσική μνήμη, χωρίς ειδικό χρονιστικό έργο. Τα hooks αποθηκεύονται σε πυκνό πίνακα θηκών με γενιές· αποεγγραφή και έλεγχος ζωντάνιας είναι σταθερού χρόνου. Τα στιγμιότυπα ρυθμού επαναχρησιμοποιούν τον ίδιο buffer· σε κατάσταση σταθερής εκτέλεσης δεν γίνεται νέη διαγραφή. Το κενό μέγεθος κλάσης στον πίνακα θηκών εργασιών κρέμεται επίσης σε αυτόν τον ρυθμό, και η επόμενη ώρα ανάκτησης εντάσσεται στο άνω όριο στασιμότητας μόνο όταν υπάρχουν πραγματικά cache blocks.
- Καθυστερημένη εκκίνηση blocking pool: Νήματα worker δημιουργούνται μόνο όταν φτάσει το πρώτο blocking έργο· μετά από αναμονή κενής δραστηριότητας τα νήματα τερματίζονται μόνα τους, και πυρήνες που δεν χρησιμοποιούν blocking ικανότητα δεν αφήνουν υπολείμματα νημάτων. Τα αποτελέσματα επιστρέφονται μέσω lock-free μονοτιμής καναλιού· οι περιμένοντες polling χωρίς κλείδωμα, και τόσο η ακύρωση όσο και το κλείσιμο του pool μεταφράζονται σε σαφές σφάλμα.
- Τακτοποιημένο κλείσιμο: Ο εκτελεστής πρώτα κλείνει τη ριζική αφύπνιση, ακυρώνει τις ενεργές εργασίες, εκκαθαρίζει τον τροχό χρονισμού, συγχωνεύει τα νίαματα εργασίας και τελικά απελευθερώνει τον οδηγό· οι καθυστερημένες αφύπνισης θα προορίζονται μόνο για το ήδη κλειστό σήμα.
- Διπλό ρελέ `no_std` + `alloc`: Το προεπιλεγμένο feature `std` παρέχει ρολόι συστήματος, blocking pool νημάτων και μετατροπή σφαλμάτων της standard library. Με κλειστά τα προεπιλεγμένα features, το kernel διαχείρισης, το χρονικό τροχαλό και το συρτάρι tickets μεταφράζονται πλήρη· η τοπική κατάσταση φέρνεται πλέον από μία ενοποιημένη θήκη διασύνδεσης. Σε platforms bare-metal μπορεί να καταχωρηθεί μέσω `register_bare_tls_hook` callback «τηντρώμενο PID πυρήνα + δείκτης θήκης ανά πυρήνα»· αν δεν έχει καταχωρηθεί, επιστρέφει στην εγγενή στατική θήκη του πυρήνα 0.

## Δομή αρχείων

- `src/lib.rs`: επισκόπηση επιπέδου πακέτου και εξαγωγή δημόσιων διεπαφών.
- `src/task/`: κεφαλίδες εργασιών, αναφοράς με προκατάληψη, μηχανές καταστάσεων και πρωτότυπες χειρολαβές εργασιών.
- `src/slab.rs`: προσωρινές αποθήκες θέσεων εργασιών ανά κατηγορία μεγέθους και ανά πυρήνα, διαχωρισμός σε τμήματα 16 KiB ανά σελίδα και ανάκτηση σε επίπεδο σελίδας.
- `src/tls.rs`: ενιαίες θέσεις κατάστασης ανά πυρήνα, τοπικές καταστάσεις νημάτων του οικοδεσπότη και επαναλήψεις θέσεων σε επίπεδο μηχανής.
- `src/cold_mutex.rs`: αμοιβαίος αποκλεισμός για ψυχρές διαδρομές: `Mutex` του οικοδεσπότη ή αυτοπεριστροφικό κλείδωμα ενός byte σε επίπεδο μηχανής.
- `src/portable.rs`: συγκέντρωση κατά πανικό, τερματισμός λόγω υπερχείλισης καταμέτρησης αναφορών και υποχώρηση μέσω παραχώρησης.
- `src/waker.rs`: πίνακας αφύπνισης δύο διαδρομών, δανειζόμενοι αφυπνιστές και εισερχόμενα εισιτήρια μεταξύ πυρήνων.
- `src/queue/`: κυκλική ουρά ετοιμότητας, λίστα υπερχείλισης, συνεργατικός προϋπολογισμός και πλαίσιο πυρήνα.
- `src/timer/`: χρονοτροχοί, πρωτότυπα ύπνου και λήξης, περιοδικός χρονισμός και αγκίστρια ανάκτησης.
- `src/blocking.rs`: δεξαμενή νημάτων αποκλεισμών που δημιουργείται κατ' απαίτηση και κλείνει όταν παραμένει αδρανής (μόνο με `std`).
- `src/exec/`: κύκλος εκτελεστή, συστημικό ρολόι και σειρά κλεισίματος.
- `src/join.rs`: χειρολαβές σύνδεσης εργασιών και επέκταση αποτελεσμάτων.
- `src/comb.rs`: εκδόσεις `join`, `try_join`, `select` και `Either` χωρίς κατανομή μνήμης.
- `src/error.rs`: λόγοι αποτυχίας εργασιών.
- `examples/exec_loop.rs`: πλήρες παράδειγμα: παραγόμενες εργασίες, παραχώρηση, χρονισμός, αποκλεισμοί και εκκαθάριση κατά το κλείσιμο.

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
  /// Έξοδος του blocking closure που εκτελείται εκτός.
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
- `block_on`: Οδηγεί τη ρίζα future. Κάθε γύρος πρώτα καθαρίζει τα δια-πυρήνους tickets, προχωράει το χρονικό τροχό και τον ρυθμό ανάκτησης, και εκτελεί έναν γύρο συνεταιριστικού προϋπολογισμού. Η μονοπυρήνους γρήγορη διαδρομή εισέρχεται απευθείας στον επόμενο γύρο όταν η τοπική ουρά, τα εκκρεμή tickets ή το root wake έχουν ακόμα δουλειά· μόνο και μόνο αν και τα τρία είναι κενά, αναβάλλεται. Χωρίς timer και όταν το `has_dirty_reclaim()` του driver είναι ψευδές, παραδίδεται `None` για άπειρη αναμονή· διαφορετικά, η αναμονή είναι πεπερασμένη ως την πλησιέστερη λήξη. Ο έλεγχος κενής τοπικής ουράς διαβάζει μόνο τον αριθμητή μήκους, χωρίς σάρωση του ready ring. Σε γύρο όπου το χρονικό τροχό δεν έχει λήξη, δεν έχει hook ανάκτησης και ο driver δεν είναι βρώμικος, παραλείπεται το διάβασμα του ρολογιού· η ανάγνωση μένει στην τελευταία προχωρημένη θέση. Σχετικές λήξεις και περιοδικοί ρυθμοί που προσαρμόζονται αργότερα ανανεώνουν πρώτα αυτήν την ανάγνωση μέσω του ρολογιού, και στη συνέχεια μεταφράζονται σε απόλυτο χρόνο. Επανείσοδηση μέσα στο ίδιο future που οδηγεί την εκτέλεση εκδίδει σφάλμα άμεσα.
- Υλοποιεί `Clock` και `LocalSpawn`· η καταστροφή κλείνει τα σήματα, ακυρώνει τις εργασίες, συγχωνεύει τα νίαματα εργασίας και απελευθερώνει τον οδηγό σε σταθερή σειρά.

`SystemClock` με origin `Instant`, reading σε monotonic nanoseconds, αποκλείει system suspend time. Διαθέσιμο μόνο υπό `std`. Bare-metal: ο caller περνά το δικό του `Clock` μέσω `with_clock`.

### Σύνολο πυρήνα και εργασίες

Το `CoreContext` κατέχει την ουρά ετοιμότητας, τον πίνακα ενεργών εργασιών, τον τροχό χρονισμού, το διαπεραστικό θυρωρείο δελτίων και τον πομπό αποκλεισμού.

- `new`, `with_now_ns`: Δημιουργία από μηδέν ή από δεδομένη ανάγνωση.
- `enter`: Είσοδος στο σύνολο μέχρι την καταστροφή της φρουράς· `spawn`: παραγωγή εργασίας.
- `drive_budget`, `drive_until_idle`, `drain_remote`: Εκτέλεση ενός κύκλου συνεργατικού προϋπολογισμού, εκτέλεση μέχρι αδράνεια, ή επεξεργασία μόνο απομακρυσμένων δελτίων.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: advance και query της timeline. `next_deadline_ns` διαβάζει cache που refresh σε κάθε mount, unmount και advance. Η ίδια η query δεν borrows τον timer wheel.
- `next_slab_reclaim_ns`: επόμενο 1 Hz beat task slot idle reclaim, επιστρέφεται μόνο όταν υπάρχουν cached blocks.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`· τα `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` υπάρχουν μόνο με `std`.

Η ουρά ετοιμότητας καθορίζεται από το `CoreContext::drive_budget` και το `has_queued`· τα `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` και `clear` αποτελούν εσωτερικές λεπτομέρειες διάταξης του crate. Το `drive_budget` επιστρέφει το `DriveStat { polled, has_more }`. Το `COOP_BUDGET` είναι ο δημόσιος συνεργατικός προϋπολογισμός· η χωρητικότητα του κυκλικού αποθηκευτικού χώρου, το ανώτατο όριο διαδοχικών αφαιρέσεων LIFO και τα σταθερά σχήματα είναι εσωτερικές σταθερές διάταξης του crate και δεν εκτίθενται με ονομασίες στο εξωτερικό.

`spawn_local` και `try_spawn_local` δημιουργούν εργασίες στο τρέχον περίγευμα στο οποίο είμαστε· το `yield_now` παραδίδει τον έλεγχο μία φορά και επιδίδει την επαναπρογραμματιστική στο άκρο FIFO. Το `RawTask` παρέχει προγραμματισμό, ακύρωση, αφύπνιση και σύνδεση σε επίπεδο εργασίας· το `TaskSched` είναι η σύμβαση προγραμματιστή που φέρει η εργασία, το `TaskHdr` είναι κεφαλίδα εργασίας σταθερού μεγέθους 56 bytes, και το `current_owner_id` επιστρέφει τον αριθμό κατόχου του τρέχοντος νήματος.

Η εργασία join που περιμένει ένα `JoinHandle<T>` τοποθετείται στο άκρο FIFO μέσω της ειδοποίησης ολοκλήρωσης και όχι στο πιο πρόσφατο slot αφύπνισης: ο ομοεπίπεδος που μόλις ολοκλήρωθηκε συνήθως τερματίζει στον ίδιο γύρο, και αν ο join-παρατηρητής τρέξει πρώτος απλώς θα ξαναμπλώσει. Το `JoinHandle<T>` υλοποιεί `Future<Output = ExecResult<T>>`, κάτω από `std` το alias αυτό είναι `io::Result<T>`, σε bare-metal είναι το allocation-independent `hio_trait::IoResult<T>`· παρέχει `is_finished`, `cancel`, `detach` και `abort`. Το `JoinResultExt` παρέχει πάνω στο αποτέλεσμα `exec_error`, `is_cancelled`, `is_panicked` και `unwrap_or_cancel`, ώστε ακύρωση και panic να διαχωρίζονται.

### Χρονισμός

Το `TimerWheel` είναι τετραβάθμιος χρονοτροχός bitmap. Τα `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` και `next_deadline_ns` καλύπτουν την εγκατάσταση, την ακύρωση, την πρόοδο και την αναζήτηση· τα `SLOT_CNT` και `WHEEL_SPAN` είναι εσωτερικές σταθερές διάταξης του crate, ενώ το `NS_PER_TICK` είναι το δημόσιο προεπιλεγμένο χρονικό βήμα και το `NS_PER_TICK_NZ` είναι η μορφή του ως `NonZeroU64` για τον κατασκευαστή βημάτων. Τα `tick_ns` και `span_ns` αναφέρουν το χρονικό βήμα λειτουργίας και τη μεγαλύτερη εκφράσιμη διάρκεια. Το `WHEEL_SPAN` υπολογίζεται πάντοτε σε βήματα (2²⁴ ticks), επομένως `span_ns = WHEEL_SPAN × tick_ns`: με την προεπιλογή, 1 ms αντιστοιχεί περίπου σε 4,7 ώρες, 250 µs σε 70 λεπτά και 125 µs σε 35 λεπτά.

`sleep` και `sleep_until` επιστρέφουν `Sleep` με embedded `TimerNode`, χωρίς allocation. Το node initializes in-place στο πρώτο poll. `Timeout` που το inner future είναι ήδη ready και δεν poll ποτέ γράφει μόνο deadline description, δεν constructs node. `node` επιστρέφει `None` πριν το πρώτο poll. `timeout` και `timeout_at` επιστρέφουν `Timeout<F>`, timeout report `Elapsed`. `interval` επιστρέφει `Interval`, `tick` advance ανά period και skip backlog beats. `Deadline` αποδέχεται `Instant` (μόνο `std`) ή nanosecond reading.

Τα `register_reclaim`, `try_register_reclaim` και `unregister_reclaim` διαχειρίζονται το αγκίστριο ανάκτησης 1 Hz που εισάγεται στο πλαίσιο, με περίοδο `RECLAIM_INTERVAL_NS`· το `TimerStat { fired, reclaimed }` αναφέρει τον αριθμό των κόμβων που ενεργοποιήθηκαν και των αγκιστριών που εκτελέστηκαν κατά μία πρόοδο. Η καταχώριση πραγματοποιείται στο πλαίσιο στο οποίο εισήλθε η κλήση ή στο πλαίσιο που ονομάζεται από τον `Executor`/`CoreContext`· το επιστρεφόμενο `ReclaimId` καταγράφει τον ιδιοκτήτη πλαισίου και το κλειδί θέσης με τη γενιά του, ενώ είναι `!Send`. Η ακύρωση ελέγχει μόνο τον ιδιοκτήτη και δεν εξαρτάται από το πλαίσιο στο οποίο βρίσκεται αυτή τη στιγμή η κλήση· μετά την καταστροφή του ιδιοκτήτη επιστρέφεται `false`.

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

Τα εισιτήρια μεταξύ πυρήνων καταλήγουν απευθείας στον δείκτη εισερχομένων που αποθηκεύεται στην καταγραφή της εργασίας, χωρίς να περνούν από κανένα μητρώο ούτε να απαιτούν κλείδωμα. Οι εισερχόμενοι χώροι επαναχρησιμοποιούνται ανά γενιά· τα εισιτήρια με μη συμβατή γενιά επιστρέφονται αυτούσια στον αποστολέα, ώστε καθυστερημένοι αφυπνιστές να μην καταγράψουν σε νέο πλαίσιο. Όταν καταστρέφεται ένα πλαίσιο, οι εισερχόμενοι χώροι επιστρέφονται στη δεξαμενή επαναχρησιμοποίησης της διεργασίας, αντί να ακυρώνονται.

`ExecError` διαχωρίζει task cancellation, task panic, λείπον executor και closed executor. Υπό `std` μετατρέπεται σε `std::io::Error`. Bare-metal: `hio_trait::IoError`, με την αιτία κωδικοποιημένη στο raw system code field. `JoinResultExt` παραμένει ικανή να διαχωρίζει cancellation από panic. `TaskWakeRef` 8-byte zero-atomic handle. `TaskHdr` 56 bytes. Και τα δύο nailed μέσω compile-time `assert_size!`.

## Λεπτομέρειες Αξιολόγησης Απόδοσης

${ ./bench/detail.md }
