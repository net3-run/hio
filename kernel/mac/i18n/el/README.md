# hio_mac

Το backend macOS του hio runtime υλοποιείται απευθείας μέσω της διεπαφής `kevent64` του `kqueue`, παρέχοντας στον μονοπυρήνο κύκλο εκτέλεσης διαχείριση τοπολογίας και κλάσης ποιότητας, δια-νηματικό ξύπνημα, προσωρινή αποθήκη έτοιμης κατάστασης soket, TCP, UDP, sokets τομέα Unix και επί-ζητούμενη απόθεση αρχείων.

Το macOS δεν διαθέτει `eventfd` ούτε επιτρέπει ασύγχρονη υποβολή σε sokets. Το `hio_mac` βασίζεται σε έναν deskriptor `kqueue` για τον κύκλο, και η υποβολή, η συγκομιδή και το ξύπνημα συγκλίνουν σε μία κοινή διαδρομή· τα συνήθη αρχεία δεν μπορούν να οδηγηθούν από `kqueue` και αποδίδονται σε νήματα απόθεσης αρχείων κατά τη ζήτηση.

## Βασικά χαρακτηριστικά

- Βρόχος συμβάντων ενός περιγραφέα: η υποβολή, η συλλογή και η αφύπνιση μοιράζονται ένα `kqueue`· οι αλλαγές παραδίδονται στον πυρήνα σε παρτίδες των 128 και διαβάζεται η απόκριση `EV_ERROR`, ενώ το ανώτατο όριο παρτίδας συμβάντων είναι επίσης 128.
- Έτοιμη κατάσταση με πυρήνα-εγχειρημένη: κατά την πρώτη υιοθεσία αποθηκεύονται προσωρινά `EVFILT_READ` και `EVFILT_WRITE` (`EV_CLEAR`), τα οποία υποβάλλονται μαζικά στην επόμενη `submit_wait`· σε καθεστώς σταθερής κατάστασης δεν υποβάλλονται περαιτέρω αλλαγές. Το handle περιβάλλεται μέσω του κοινού `hio_reactor::Sock` του κοινού μηχανισμού, συνδέεται άμεσα σε μονοπυρήνο cache `Rc<SockReady>`, χωρίς κλειδώματα στην θερμή διαδρομή. Μετά από επιτυχή υποβολή, γράφεται απευθείας `set_registered(true)` βάσει του καταναλωμένου προθέματος, χωρίς αποκωδικοποίηση `udata` ή αναζήτηση σε πίνακα· το κόστος σήμανσης του ζευγαρωμένου φίλτρου δεν εξαρτάται από το μήκος της αλλαγής. Το καταναλωμένο πρόθεμα προωθείται από τον δείκτη `change_head`, χωρίς μετακίνηση του τελευταίου τμήματος. Όταν το πρόθεμα διακοπεί εντός ζεύγους, το ζεύγος παραμένει εκκρεμές και αφαιρείται μόνο ο καταναλωμένος αριθμός· η απελευθέρωση ενός soket τίθεται απλώς ως μάρτυρας στον όγκο αλλαγών του και αφαιρείται το αντίστοιχο εκκρεμές στοιχείο, ενώ το τελευταίο τμήμα συμπιέζεται μια φορά στην επόμενη υποβολή, χωρίς επανασύσταξη των υπόλοιπων δείκτες για κάθε soket.
- Καθ΄ εμαυτά καθυστερημένη απελευθέρωση: όταν ένας deskriptor που δανείζεται κλείνει σε ένα δανειζόμενο κύκλο, τα στοιχεία απελευθέρωσης ταξινομούνται σε ομάδες ανά κύκλο· σε κάθε γύρο απολαμβάνεται μόνο η ομάδα του τρέχοντος κύκλου, τα εκκρεμή στοιχεία άλλων κύκλων δεν συμμετέχουν στην αναζήτηση, και οι ομάδες εξοντωμένων κύκλων απελευθερώνονται ενιαία από το νήμα πριν ολοκληρωθεί ο πυρήνας.
- Προσαρμογή βασικής σελίδας και ευθυγράμμισης: το μαζικό buffer του `getattrlistbulk` στρογγυλοποιείται προς τα πάνω σύμφωνα με `hio_buf::page_byte()`, ενώ οι πληροφορίες τόμου επιστρέφουν στη βασική σελίδα όταν το `statfs` δεν αναφέρει μέγεθος μπλοκ. Το διάστημα `F_PREALLOCATE` στρογγυλοποιείται προς τα έξω σύμφωνα με `hio_buf::io_align()` (βασική σελίδα ≥ 4 KiB), χωρίς πλέον να θεωρείται 4 KiB ως μέγεθος σελίδας του Apple Silicon.
- Αφύπνιση μεταξύ νημάτων: Το `MacWake` κρατά κοινή σημαία εγρήγορσης και καταχωρημένο `EVFILT_USER`· όταν ο βρόχος-στόχος εκτελείται, αλλάζει μόνο η σημαία, και μόνο όταν ο στόχος κοιμάται ή πρόκειται να κοιμηθεί εισέρχεται στον πυρήνα με `NOTE_TRIGGER`.
- Στοίχιση κλάσης ποιότητας: το `MacTopo` ανασύρει πυρήνες απόδοσης και πυρήνες αποδοτικότητας από `hw.perflevel*`, θέτει την κλάση ποιότητας `pthread` κατά τη στοίχιση και προσθέτει υποδήλωση Affinity cache Mach· ο κύκλος εκκαθάρισης γεγονότων λαμβάνει `QOS_CLASS_USER_INTERACTIVE`, οι αποκλειστικοί νήματα εργασίας μπορούν μέσω `background_worker_init` να λάβουν `QOS_CLASS_UTILITY`, και σε απόρριψη από τον πυρήνα διατηρείται μόνο η κληρονομημένη κλάση· η κλάση των workers του απόθεσης δίσκου ανιχνεύεται από το `hio_fsblock` εαυτό.
- Επιλογικό απόθεση δίσκου: το `hio_fsblock::FsPool` εκκινείται κατά την πρώτη αρχειακή ενέργεια, τα workers διατηρούνται σε πυρήνες απόδοσης με `QOS_CLASS_USER_INITIATED`, αποφεύγοντας την πληρωμή καθυστερήσεων δια-κλαδιστικού ξυπνήματος· ο πυρήνας και τα workers επικοινωνούν μέσω δύο μονοπαραγωγέα-μονοκαταναλωτή δακτυλίων ευθυγραμμισμένων σε 128 bytes, οι θέσεις δακτυλίου περιορίζονται σε ένα cache line (`FsOp` ≤ 48 bytes, `SubJob` και `DoneJob` ≤ 64 bytes), και τα κενά `OpenPath` και `IovSet` box επαναχρησιμοποιούνται μέσω απόθεσης.
- Συγχρονισμένη καταστροφή: το `Drop` των `MacFile` και `MacSock` απελευθερώνει απευθείας μέσω των προεπιλεγμένων `file_drop` / `sock_drop` τους file descriptor και τις εγγραφές ετοιμότητας στο thread κλήσης, χωρίς αποστολή εργασιών και χωρίς εξάρτηση από την εκτέλεση του κύκλου.
- Ορθογώνια τμήματα χαρακτηριστικών: τα `net`, `tcp`, `udp`, `uds`, `fs` ελέγχονται το καθένα χωριστά από πύλη και εισάγουν τις αντίστοιχες πρωτογενείς λειτουργίες κατά απαίτηση.

## Πύλες χαρακτηριστικών

| Όνομα χαρακτηριστικού | Συν-ενεργοποίηση | Νέα ικανότητα |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Κενό default | none | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | none | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, κοινή ταμπέλα έτοιμης κατάστασης `hio_reactor`                    |
| `tcp` | `net` | Υλοποίηση `TcpDriver`, δημιουργία σύνδεσης `connectx`, διανυσματική διασκέδαση, διαχειριζόμενη λήψη πακέτων βάσει `kevent64_s::data` |
| `udp` | `net` | Υλοποίηση `UdpDriver`, σμηναδική διασκέδαση 64 πακέτων, διασκέδαση ECN, επικύρωση προορισμού συνδεδεμένου σόκετ |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (ατομική μεταφορά πολλαπλών επιμεριδίων `SCM_RIGHTS`) |
| `fs`       | none | `MacFile`, `FsOp`/`FsPool` του `hio_fsblock`, πλήρης ασύγχρονα αρχεία και `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Καμία | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/σωλήνας) και `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Καμία | `ShmDriver` και `MacShm` (`shm_open` + `mmap`) |
| `proc` | Καμία | `ProcSpawnDriver` (κληρονομιά λίστας άδειας `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Καμία | `TtyDriver` και `MacRawGuard` |
| `signal` | Καμία | `SignalDriver` και `MacSignal` (`EVFILT_SIGNAL`) |

Όταν ενεργοποιούνται ταυτόχρονα τα `fs` και `tcp`, το `MacDriver` υλοποιεί επιπλέον το `SendFileDriver`, στέλνοντας περιοχές αρχείων σε υποδοχές μέσω του Darwin `sendfile`.

## Διάταξη αρχείων

- `src/lib.rs`: οργάνωση μονάδων, πύλες χαρακτηριστικών και δημόσιες εξαγωγές της ρίζας του crate.
- `src/tune.rs`: Πλατφορμακά ανεξάρτητα καθαρά συνάφει: χαρτογράφηση κλάσεων ποιότητας, στρογγυλοποίηση timeout αναμονής κατά tick, στρογγυλοποίηση διαστημάτων `io_align` και αναζήτηση αναφοράς, διαθέσιμα σε μη-Darwin host μονάδες δοκιμής.
- `src/topo.rs`: Ανάλυση τοπολογίας και στοίχιση κλάσης ποιότητας `MacTopo`, αναζήτηση βασικής σελίδας και χαμηλής ενέργειας, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: κοινή σημαία εγρήγορσης και υλοποίηση αφύπνισης `EVFILT_USER` του `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` και κύκλος `kevent64` γεγονότων, κοινή κατάσταση έτοιμης `ReactorInner`. Οι προσωρινές λίστες χρησιμοποιούν τον δείκτη `change_head` και μάρτυρα για να εξοικονομούν τη μετακίνηση ανά soket, η βοηθητική εκκενοποίηση εγγραφής επαναχρησιμοποιεί `hio_posix::aux`.
- `src/watch.rs`: Υλοποίηση `WatchDriver` για παρακολούθηση καταλόγων, εξόδου διαδικασίας και ακατέργαστων deskriptors. Οι θέσεις ταμπέλας επαναχρησιμοποιούν `hio_slab::GenSlab`, τα watch tokens διατηρούν ψηφιακό bit watch.
- `src/net.rs`: Υλοποίηση `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, καθώς και διακλάδιση `NetDriver` / `NetStdDriver` στον κοινό μηχανισμό.
- `src/tcp.rs`: Διακλάδιση `TcpDriver`, σύνδεση `connectx`, `sendfile` και `writev` scatter-send του `StreamVecHost`.
- `src/udp.rs`: Διακλάδιση `UdpDriver` και batch `recvmsg_x`/`sendmsg_x` του `UdpBatchHost` με per-packet fallback.
- `src/uds.rs`: Διακλάδιση `UdsDriver`. Οι διευθύνσεις τομέα Unix, δέσμευση και αποκατάσταση ξεπερασμένων διαδρομών παρέχονται από τον κοινό μηχανισμό και `hio_posix::uds`.
- `src/fs.rs`: Αδιαφανές handle `MacFile`, δέσμευση `FsBlockHost`, διακλάδιση `FsDriver` και `SendFileDriver`. Το `file_alloc` στρογγυλοποιεί το διάστημα κατά `io_align` πριν παραδοθεί στην απόθεση δίσκου, η απόθεση δίσκου και οι γενικές αρχειακές ενέργειες προέρχονται από `hio_fsblock`, οι POSIX βοηθητικές αρχεία από `hio_posix`.
- `src/fs_bulk.rs`: Μαζική σάρωση `getattrlistbulk` του `FsBulkDirDriver` και ανάγνωση πληροφοριών τόμου. Το μαζικό buffer στρογγυλοποιείται προς τα πάνω σε βασική σελίδα.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` snapshot πίνακα τοποθετήσεων και συνένωση διαφορών (επαναχρησιμοποιεί `hio_trait::diff_mount_li`, οι αλλαγές υπολοίπου και συνολικής χωρητικότητας δεν μετρήθηκαν ως επανατοποθέτηση). Οι θέσεις handle επαναχρησιμοποιούν `hio_slab::GenSlab`, όταν λείπει το μέγεθος μπλοκ τόμου επιστρέφει σε `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: επίδειξη αφύπνισης μεταξύ νημάτων, βοηθητικής αποστράγγισης, προσωρινής υποβολής και ανάκτησης σε αδράνεια.

## Χρήση και διεπαφές

Το ακόλουθο πλήρες εκτελέσιμο παράδειγμα αντιστοιχεί στο `examples/wake_cancel.rs`:

```rust
//! Δι-νηματικό ξύπνημα, βοηθητική εκκενοποίηση και προσωρινή υποβολή σε ένα macOS event loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Χρόνος που επιτρέπει στον sender να λειτουργήσει κατά το demo.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Μεσοδιάσταση μεταξύ δύο wakeups του sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Μήκος αναμονής λήξης για το demo.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Αριθμός στοιχείων που ο producer εισάγει σε κάθε wakeup.
  const ITEM_CNT: usize = 3;

  /// Οι βοηθητικές πηγές που ο κύκλος εκκενώνει πριν/μετά από κάθε αναμονή.
  struct DrainHook {
    /// Αριθμός στοιχείων που ο producer έχει εισάγει αλλά ο κύκλος δεν έχει απελευθερώσει.
    pending: Arc<AtomicUsize>,
    /// Αριθμός στοιχείων που αυτός ο hook απελευθερώνει στη διάρκεια ζωής του κύκλου.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Εκτέλεση demo.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Το macOS δεν επιτρέπει την πρόσδεση thread id, κατά τη στοίχιση ζητείται η κλάση ποιότητας του επιλεγμένου πυρήνα
    // και προστίθεται υποδήλωση Affinity cache Mach δίπλα.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Ο κύκλος διατηρεί μόνο weak reference, η πηγή διαχειρίζεται τον κύκλο ζωής της.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Το συνηθισμένο OS thread δεν διατηρεί τον κύκλο, οπότε μόνο αυξάνει τον αριθμό ξυπνήσεων
    // και εισάγει έργο για βοηθητική εκκενοποίηση.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // Τα wakeups που φθάνουν πριν ο κύκλος επαναφερθεί σε idle, οδηγούν απλώς σε μη-αποκλειστική αναζήτηση
    // χωρίς kernel event στον επόμενο γύρο, οπότε ο sender συνεχίζει ξυπνήματα μέχρι να συγκομιστεί πραγματικό wakeup event.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // Η βασική build δεν αποθηκεύει kernel αλλαγές, οπότε η flushing δεν υποβάλλει τίποτα.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Ο περιορισμένος αναμονή επιστρέφει όταν ο timer λήξει, ακόμα και χωρίς ολοκλήρωση.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Η κενή αποκατάσταση απελευθερώνει buffers που άφησε η burst.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Βασικός οδηγός και αφύπνιση μεταξύ νημάτων

- Το `MacPlatform` υλοποιεί `Platform`, το `probe_topo` επιστρέφει `MacTopo`, το `new_driver` δημιουργεί `Rc<MacDriver>` δεσμευμένο στο τρέχον thread και `MacWake` μεταδίδσιμο δια-νηματικά, και προσπαθεί να θέσει το τρέχον thread σε `QOS_CLASS_USER_INTERACTIVE`. Το `MacDriver::new` είναι ισοδύναμα διαθέσιμο. Το `new_with_tick` δέχεται απευθείας waiting tick.
- Το `MacDriver` υλοποιεί `IoDriver`, παρέχοντας `flush_submit`, `submit_wait`, `reclaim_idle` και `local_wake`. Το `submit_wait(None)` περιμένει ολοκλήρωση, ξύπνημα ή señal, το `Some(d)` περιορίζει τη διάρκεια αναμονής. Με εγκατεστημένο tick, μη-μηδενική αναμονή στρογγυλοποιείται προς τα πάνω σε αυτόν τον tick, μηδενική αναμονή ή χωρίς tick διατηρεί την αρχική διάρκεια, και timeout πάνω από `i32::MAX` δευτερόλεπτα αποκομίζεται.
- Το `MacDriver` διαθέτει επίσης `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` και `register_aux_drain`. Με `net` ενεργοποιημένο παρέχει `ready_live_cnt`, `ready_seg_cnt`. Με `fs` ενεργοποιημένο παρέχει `fs_pool_started` και `fs_pool`.
- Το `AuxDrain::drain` επιστρέφει τον αριθμό των στοιχείων που επεξεργάστηκε σε αυτόν τον γύρο. Το `submit_wait` αποστραγγίζει μία φορά τις καταχωρημένες πηγές πριν τον ύπνο και μία φορά μετά την επιστροφή, επομένως τα στοιχεία που εισάγει το νήμα πυρήνα δεν χρειάζονται αναμονή χρονομέτρου, ενώ τα στοιχεία που εισάγουν άλλα νήματα φτάνουν μαζί με την αφύπνιση.
- Το `MacWake` υλοποιεί το `RemoteWake` και το `wake` μπορεί να κληθεί από οποιοδήποτε νήμα. Μετά το κλείσιμο της λαβής, οι κλήσεις γίνονται κενές λειτουργίες· όταν ο βρόχος-στόχος εκτελείται, τίθεται μόνο η κοινή σημαία, και μόνο όταν ο στόχος είναι σε αδράνεια ενεργοποιείται το `EVFILT_USER`.

### Ανίχνευση τοπολογίας και ρολόι

- Το `MacTopo` υλοποιεί το `Topology`, διαβάζοντας `hw.nperflevels` καθώς και `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, χαρακτηρίζει το επίπεδο μηδέν ως πυρήνες επιδόσεων και τα υπόλοιπα ως πυρήνες αποδοτικότητας· όταν λείπει αυτό το δέντρο, υποχωρεί στα `hw.logicalcpu`, `hw.ncpu` και `hw.physicalcpu`.
- Το `pin_current` ορίζει `QOS_CLASS_USER_INTERACTIVE` ή `QOS_CLASS_UTILITY` ανάλογα με τον τύπο πυρήνα και γράφει την ετικέτα affinity cache μέσω `thread_affinity_policy`· το `pin_verify` διαβάζει ξανά την πολιτική affinity· όταν ο πυρήνας δεν υποστηρίζει ερώτημα, χρησιμοποιεί την ένδειξη ποιότητας υπηρεσίας του τρέχοντος νήματος.
- Το `probe_page_byte` διαβάζει προτεραιότητα `hw.pagesize`, σε αποτυχία επιστρέφει `hio_buf::page_byte()`, και τότε 4 KiB. Το `probe_low_power` διαβάζει μόνο `HIO_LOW_POWER`, απόν ή `0` σημαίνει `false`, δεν εσφαλμένα ενεργοποιεί busy polling λόγω αποτυχίας ανίχνευσης.
- Το `profile_env` συνδυάζει βασική σελίδα, χαμηλή ενέργεια και preset σε `ProfileEnv`. Το macOS δεν διαθέτει NUMA ούτε cgroup, και οι δύο παραμένουν απενεργοποιημένες.
- Το `background_worker_init` μπορεί να δοθεί απευθείας στο `hio_exec::BlockingCfg::with_worker_init`. Το `MacDriver` κατά τη δημιουργία θέτει το τρέχον thread σε interactive class με το ίδιο primitive. Και τα δύο χρησιμοποιούν `pthread_set_qos_class_np` για το τρέχον thread, σε αποτυχία διατηρείται μόνο η κληρονομημένη κλάση.
- Το `MacClock` υλοποιεί το `Clock`· τα `now_ns` και `mono_now_ns` διαβάζουν και τα δύο `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Αυτό το ρολόι παρέχεται από το commpage, η δειγματοληψία του δεν εισέρχεται σε κλήση συστήματος και παραμένει μονότονο καθ' όλη τη διάρκεια ζωής της διεργασίας.
- Η μονάδα `platform` υπάρχει μόνο σε κατασκευές macOS και το `IS_NATIVE` είναι πάντα αληθές.

### Προσαρμοστικά τμήματα υλικού

- Το μέγεθος σελίδας βασίζεται στο `hw.pagesize`, `io_align` λαμβάνει `max(4 KiB, page_byte)`. Οι 16 KiB σελίδες του Apple Silicon περιορίζουν ταυτόχρονα τα direct I/O buffers και τα προ-αποκλεισμένα διαστήματα.
- Ο event loop διατηρεί την ακριβή αναμονή του caller κατά προεπιλογή. Με μη-μηδενικό tick από `new_with_tick`, οι περιορισμένοι timeout στρογγυλοποιούνται προς τα πάνω σε αυτόν τον tick, zero timeout κάνει μόνο μια non-blocking σάρωση.
- Οι P/E πυρήνες καθορίζονται από `hw.perflevel*`, σε απουσία επιστρέφουν όλοι σε πυρήνες απόδοσης. Ο event loop λαμβάνει interactive class, οι αποκλειστικοί threads μπορούν να εγκαταστήσουν utility class, οι ρυθμίσεις μπορούν να αποτύχουν με ασφάλεια κατά τη διάρκεια λειτουργίας, threads με υπάρχουσα affinity διατηρούν την πυρήνα κλάση.
- Η χαμηλή ενέργεια δηλώνεται από τον εκκινών μέσω `HIO_LOW_POWER` (μη-κενό και όχι `0` σημαίνει ενεργοποίηση). Κατά τη ρύθμιση, ο runtime εφάρμοζει `Interrupt` και κλείνει NAPI, το macOS backend δεν εγχειρείται να ερμηνεύσει battery state.

### Γενικές υποδοχές και buffers

Απαιτείται η ενεργοποίηση του χαρακτηριστικού `net`.

- Το `UnboundSock` τυλίγει έναν περιγραφέα που δεν ανήκει ακόμη σε κάποιον βρόχο, υλοποιεί τα `AsRawFd` και `AsFd`, επιτρέπει την προβολή της οικογένειας πρωτοκόλλου και του τύπου μέσω `domain`, `sock_type`, και μεταφέρεται μεταξύ πυρήνων κατά τιμή.
- Το `MacSock` είναι μια υποδοχή που έχει υιοθετηθεί από τον βρόχο, παρέχοντας `raw_fd`, `domain`, `sock_type` και `AsRawFd`. Ο τύπος δεν μπορεί να μεταφερθεί μεταξύ νημάτων· κατά την καταστροφή επιστρέφει τη θυρίδα ετοιμότητας.
- Το `MacBufPool` και `MacManagedBuf` είναι type alias του `hio_buf::ManagedBufPool` και `ManagedBuf`, κοινής υλοποίησης με άλλα backends. Η απόθεση παρέχει `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` και `mapped_byte_cnt`. Τα buffers παρέχουν `len`, `cap`, `is_empty`, `class`, `as_slice` και υλοποιούν `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` και `SetLen`.
- Το `MacDriver` υλοποιεί το `NetDriver`, παρέχοντας `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` και το προεπιλεγμένο `sock_drop`. Οι νέοι file descriptor ρυθμίζονται ομοιόμορφα σε non-blocking, `FD_CLOEXEC` και `SO_NOSIGPIPE`, και σύμφωνα με το `SockCfg` εφαρμόζονται επαναχρησιμοποίηση διεύθυνσης, `TCP_NODELAY`, buffers αποστολής/λήψης και `IPV6_V6ONLY`.
- Η κωδικοποίηση διεύθυνσης γράφει στο `sin_len` ή στο `sin6_len`· κατά την αποκωδικοποίηση ελέγχεται πρώτα ότι το μήκος επαρκεί για την οικογένεια διευθύνσεων και την αντίστοιχη παραλλαγή, και μετά διαβάζονται τα πεδία.

### Μεταφορά TCP και αποστολή αρχείων

- Με ενεργοποιημένο το χαρακτηριστικό `tcp`, το `MacDriver` υλοποιεί το `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` και `tcp_shutdown`.
- Το `tcp_connect_with` καλεί κατά προτεραιότητα `connectx` και στέλνει το πρώτο πακέτο μαζί με το SYN· όταν ο πυρήνας απορρίψει την κλήση, υποχωρεί σε κανονικό `connect` και αποστολή. Μετά την ολοκλήρωση ασύγχρονης σύνδεσης, το `SO_ERROR` διαχωρίζει επιτυχία και απόρριψη.
- Η διανυσματική αποστολή/λήψη χρησιμοποιεί `readv` και `writev`· έως 16 `iovec` τοποθετούνται στη στοίβα, ενώ πάνω από αυτό μετακινούνται στον σωρό και περιορίζονται από το `IOV_MAX`. Το `tcp_send_zc` δεν έχει διαδρομή μηδενικής αντιγραφής στο Darwin και είναι ίδιο με το `tcp_send`.
- Το `tcp_recv_managed` διαβάζει την ένδειξη byte που συνοδεύει το συμβάν ετοιμότητας, όταν χρειάζεται την επαληθεύει με `FIONREAD` και ένα `MSG_PEEK`, και μετά δανείζεται το μικρότερο δυνατό μπλοκ από τη δεξαμενή σύμφωνα με την ένδειξη· αν η ένδειξη δεν επαληθευτεί, επιστρέφει το μπλοκ στη δεξαμενή και κοιμάται ξανά.
- Με `fs` και `tcp` ταυτόχρονα ενεργοποιημένα, το `MacDriver::send_file_fd` και `SendFileDriver::send_file_raw` χρησιμοποιούν `sendfile` για μετακίνηση διαστημάτων αρχείου. Ο πυρήνας σε `EAGAIN` ή signal interruption γράφει επίσης τα ήδη προχωρημένα bytes, ο κύκλος προωθεί την offset με βάση αυτόν τον αριθμό. Μη-μηδενικό request επιστρέφει απευθείας πριν από την κλήση, non-συνεχής soket επιστρέφει `InvalidInput`.

### Μαζική επεξεργασία UDP και ECN

Απαιτείται η ενεργοποίηση του χαρακτηριστικού `udp`.

- Το `MacDriver` υλοποιεί το `UdpDriver`, περιλαμβάνοντας σύγχρονη διαμόρφωση (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ασύγχρονη αποστολή/λήψη μεμονωμένων πακέτων και παρτίδων (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) και μη μπλοκαριστικές γρήγορες διαδρομές (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Το batch ceiling είναι 64 datagrams. Τα `recvmsg_x` και `sendmsg_x` επιλύονται μέσω `dlsym(RTLD_DEFAULT, ...)` κατά την πρώτη χρήση και αποθηκεύονται ανά διεργασία. Σε απουσία συμβόλου ή `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, fallback per-packet σε `recvmsg` και `sendmsg`. Σε debug build, το `HIO_MAC_UDP_NO_MSG_X` επιβάλλει την fallback διαδρομή, η μεταβληθε διαβάζεται μία φορά ανά διεργασία.
- Τα `udp_send_connected` και `try_send_connected` παραλείπουν την destination address σε connected soket, αποφεύγοντας `EISCONN` από XNU.
- Το `MsghdrX` δηλώνεται σύμφωνα με το `struct msghdr_x` του XNU· στατικοί ισχυρισμοί κατά τη μεταγλώττιση καρφώνουν τη μετατόπιση κάθε πεδίου, το συνολικό μέγεθος και τη στοίχιση του δημόσιου `msghdr` πάνω σε αυτή τη δομή.
- Η πλευρά λήψης διαβάζει την κλάση κίνησης κάθε πακέτου μέσω `IP_RECVTOS` ή `IPV6_RECVTCLASS` και παίρνει τα δύο χαμηλότερα bit ως κωδικό σημείο ECN· το `set_tos_ecn` γράφει αντίστοιχα στα `IP_TOS` και `IPV6_TCLASS`.
- Η μαζική αποστολή σε συνδεδεμένη υποδοχή διαβάζει πρώτα τον απομακρυσμένο κόμβο με `getpeername` και τον συγκρίνει ανά πακέτο· σε αναντιστοιχία αναφέρει `EISCONN`, ώστε να μην αγνοεί σιωπηλά το `sendmsg_x` τη διεύθυνση προορισμού στη γρήγορη διαδρομή σύνδεσης.
- Το `set_gro` δέχεται το αίτημα αλλά δεν εκτελεί συνένωση, το `gso_max_seg` επιστρέφει 1· το `udp_send_gso` παραδίδει κάθε τμήμα ως ανεξάρτητο datagram στη μαζική κλήση.

### Υποδοχές Unix domain

Απαιτείται η ενεργοποίηση του χαρακτηριστικού `uds`.

- Το `MacDriver` υλοποιεί το `UdsDriver`, παρέχοντας `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` και `uds_shutdown`.
- Η διαδρομή πρέπει να είναι μη κενή διαδρομή συστήματος αρχείων: τα αφηρημένα ονόματα με πρώτο byte NUL απορρίπτονται, NUL στο εσωτερικό ή μήκος που δεν χωράει τη διαδρομή μαζί με το τελικό NUL στο `sun_path` επίσης προκαλεί σφάλμα· κατά την κωδικοποίηση γράφεται το `sun_len`, με μήκος που καλύπτει την οικογένεια διευθύνσεων, τη διαδρομή και το τελικό NUL.
- Όταν το `uds_bind` συναντήσει `EADDRINUSE`, συνδέεται πρώτα στη διαδρομή με δοκιμαστικό datagram: μόνο οι παρωχημένες καταχωρήσεις που εξακολουθούν να είναι αρχεία υποδοχής και επιστρέφουν `ECONNREFUSED` διαγράφονται και η προσπάθεια επαναλαμβάνεται, ενώ ενεργοί ακροατές, κανονικά αρχεία, κατάλογοι και συμβολικοί σύνδεσμοι παραμένουν ως έχουν.

### Καθ΄ εμαυτά καθυστερημένη απελευθέρωση listening handles

- Τα handles για directory watching και mount watching, όταν destructed κατά τη δανεισμό της κύκλου, αποδίδουν τη θέση και τον deskriptor σε thread-local καθυστερημένη ουρά, η επόμενη `submit_wait` τους κλείνει. Ο deskriptor παραμένει ανοιχτός μέχρι `EV_DELETE` ολοκληρωθεί, αποφεύγοντας η αφαίρεση να επαναχρησιμοποιήσει τον ίδιο deskriptor symbol για νέο listener.
- Όταν η ουρά απελευθέρωσης soket είναι κενή, παραλείπεται η downgrading weak reference και η owner σύγκριση, τα idle rounds δεν πληρώνουν το κόστος.

### Λειτουργίες αρχείων και δεξαμενή δίσκου

Απαιτείται η ενεργοποίηση του χαρακτηριστικού `fs`.

- Το `MacFile` παρέχει `raw_fd`, `AsRawFd` και `Debug`. Ο περιγραφέας αποθηκεύεται ως `Rc<OwnedFd>`· οι εκτελούμενες λειτουργίες κρατούν το δικό τους κλώνο, και αν ακυρωθεί το future και απορριφθεί η λαβή, ο περιγραφέας κλείνει από τον τελευταίο κάτοχο.
- Το `hio_fsblock::FsPool` εκκινείται μέσω `MacDriver::fs_pool` κατά τη ζήτηση. Το `submit` επιστρέφει `FsFuture`, το `submit_batch` επιστρέφει `Vec<FsFuture<R>>` ταξινομημένο κατά την είσοδο, οι outputs είναι `(FsOutcome, R)`. Τα `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` και `worker_qos` χρησιμοποιούνται για παρατήρηση.
- Το `FsOp` παρέχει `nop`, `callback`, καθώς και τους μη ασφαλείς κατασκευαστές `read_at`, `write_at`, που απαιτούν από τον καλούντα να εγγυηθεί την επιβίωση του περιγραφέα και του buffer. Όταν ένα future απορρίπτεται πρόωρα, γίνεται βραχυκύκλωση με τη σημαία ακύρωσης της θυρίδας του δακτυλίου· το εγκαταλελειμμένο φορτίο σταθμεύει δίπλα στη θυρίδα και απελευθερώνεται από το νήμα πυρήνα όταν αποστραγγιστούν τα συμβάντα ολοκλήρωσης.
- Μεταξύ του νήματος πυρήνα και των νημάτων εργασίας υπάρχουν δύο δακτύλιοι 256 θέσεων ενός παραγωγού-ενός καταναλωτή, με τα δύο ευρετήρια να καταλαμβάνουν από μία γραμμή cache 128 byte· πριν το νήμα εργασίας κοιμηθεί και πριν το νήμα πυρήνα χτυπήσει το κουδούνι, εκτελείται φράγμα `SeqCst` για να μη χαθεί αφύπνιση από αναδιάταξη αποθήκευσης/φόρτωσης σε ARM64. Τα νήματα εργασίας συλλαμβάνουν panics λειτουργιών και δημοσιεύουν ολοκλήρωση σφάλματος, ώστε να αποτραπεί η μόνιμη απώλεια θέσεων του δακτυλίου.
- Το `MacDriver` υλοποιεί `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, το default `file_drop`, και `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Το Darwin δεν διαθέτει `O_DIRECT`, το `Cap::direct_io` είναι true, κατά το άνοιγμα κλείνεται το unified buffer cache του deskriptor μέσω `F_NOCACHE`. Η απόρριψη αυτής της υποδείξεως κάνει το άνοιγμα να αποτύχει. Το `no_cache` προσπαθεί απλώς να κλείσει το cache. Οι συνήθη αναγνώσεις/γραφές αποδίδονται σε worker threads μέσω `pread` και `pwrite` αντίστοιχα, με μήκος ≤ `i32::MAX` ανά κλήση. Τα handles με `O_APPEND` χρησιμοποιούν `write` αντί για `pwrite`, καθώς το XNU ρίχνει το semantics append στο `pwrite`.
- Τα `SyncMode::Data` και `SyncMode::Barrier` του `file_sync` χρησιμοποιούν `F_BARRIERFSYNC`, το `SyncMode::Full` χρησιμοποιεί `F_FULLFSYNC`· όταν το volume δεν υποστηρίζει την αντίστοιχη εντολή, γίνεται επιστροφή σε `fsync`. Το `fs_sync_dir` ανοίγει τον κατάλογο με `O_DIRECTORY` και μετά εκτελεί `F_FULLFSYNC`.
- Το `file_alloc` στρογγυλοποιεί πρώτα το `[off, off + len)` κατά `io_align` προς τα έξω, και μετά προ-αποκλείει μέχρι το τέλος του στόχου με `F_PREALLOCATE` και `F_PEOFPOSMODE`. Αρχικά απαιτείται συνέχεια, σε αποτυχία αφαιρείται η συνέχεια και ξαναπροσπαθεί. Όταν η στρογγυλοποίηση ξεπερνά `i64::MAX`, διατηρείται το αρχικό διάστημα για range check arbitration. Requests που ήδη ξεπερνούν επιστρέφουν invalid input, δεν wrap-around.
- Deskriptors ανοιγμένοι μέσω `F_NOCACHE` δεν περνούν από το unified cache, τα I/O buffers και τα διαστήματα αρχείου πρέπει να είναι ευθυγραμμισμένα κατά `io_align`. Το buffer πλευρά εγγυάται από `hio_buf::AlignedBuf`, το `file_advise` χρησιμοποιεί `F_RDAHEAD` για on/off sequential pre-reading, `Advise::DontNeed` επιστρέφει απευθείας.

### Διασταυρούμενη μεταγλώττιση για στόχους εκτός macOS

Σε μη-macOS targets, τα driver, network και file modules δεν μεταγράφονται, το `platform` module δεν υπάρχει, το crate διατηρεί μόνο ένα κενό root module. Το upstream workspace μπορεί έτσι να ολοκληρώσει cross-platform compilation και checking σε Linux, Windows κ.ά. περιβάλλοντα.
