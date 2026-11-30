[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Το backend macOS του hio runtime, υλοποιημένο άμεσα μέσω της διεπαφής `kevent64` του `kqueue`, παρέχει στον μονοπύρηνο κύκλο εκτέλεσης διαχείριση τοπολογίας και ποιότητας εξυπηρέτησης, ξύπνημα δια νημάτων, ταμείο ετοιμότητας socket, TCP, UDP, socket τομέα Unix και pool αρχείων με εκκίνηση κατά τη ζήτηση.

Το macOS δεν διαθέτει `eventfd`, ούτε υποστηρίζει ασύγχρονη υποβολή για socket. Το `hio_mac` βασίζει τον κύκλο σε έναν file descriptor `kqueue`· η υποβολή, η συγκομιδή και το ξύπνημα συγκλίνουν σε ενιαία διαδρομή· τα συμβατικά αρχεία δεν μπορούν να οδηγηθούν από `kqueue` και ανατίθενται σε thread pool αρχείων με εκκίνηση κατά τη ζήτηση.

## Βασικά χαρακτηριστικά

- Βρόχος συμβάντων ενός περιγραφέα: η υποβολή, η συλλογή και η αφύπνιση μοιράζονται ένα `kqueue`· οι αλλαγές παραδίδονται στον πυρήνα σε παρτίδες των 128 και διαβάζεται η απόκριση `EV_ERROR`, ενώ το ανώτατο όριο παρτίδας συμβάντων είναι επίσης 128.
- Edge-triggered ετοιμότητα: κατά την πρώτη υιοθεσία, τα `EVFILT_READ` και `EVFILT_WRITE` (`EV_CLEAR`) προκαταρκτικά καταχωρούνται, με μαζική υποβολή εγγραφής στην επόμενη `submit_wait`· η σταθερή κατάσταση I/O δεν υποβάλλει περαιτέρω αλλαγές· κάθε socket συνδέεται απευθείας σε μονοπύρηνο ταμείο `Rc<SockReady>`, χωρίς κλειδαριές στο hot path.
- Αφύπνιση μεταξύ νημάτων: Το `MacWake` κρατά κοινή σημαία εγρήγορσης και καταχωρημένο `EVFILT_USER`· όταν ο βρόχος-στόχος εκτελείται, αλλάζει μόνο η σημαία, και μόνο όταν ο στόχος κοιμάται ή πρόκειται να κοιμηθεί εισέρχεται στον πυρήνα με `NOTE_TRIGGER`.
- Τοποθέτηση ποιότητας υπηρεσίας: Το `MacTopo` αναλύει πυρήνες επιδόσεων και αποδοτικότητας από το `hw.perflevel*`, κατά την τοποθέτηση ορίζει κλάση ποιότητας υπηρεσίας `pthread` και επισυνάπτει υπόδειξη affinity cache του Mach.
- Προαιρετικό pool δίσκου: το `FsPool` εκκινεί κατά την πρώτη file operation· τα worker threads διαμένουν σε πυρήνες απόδοσης με `QOS_CLASS_USER_INITIATED`, αποφεύγοντας το κόστος καθυστέρησης ξυπνήματος δια-συστήματος για συγχρονισμένες bursts· ο κύριος πυρήνας και τα worker threads επικοινωνούν μέσω δύο SPSC δακτυλίων ευθυγραμμισμένων σε 128 bytes, με slots περιορισμένα σε μία cache line (`FsOp` ≤ 48 bytes, `SubJob` και `DoneJob` ≤ 64 bytes)· τα κενά `OpenPath` και `IovSet` επιστρέφουν στο pool για επαναχρησιμοποίηση.
- Συγχρονισμένη καταστροφή: το `Drop` των `MacFile` και `MacSock` απελευθερώνει απευθείας μέσω των προεπιλεγμένων `file_drop` / `sock_drop` τους file descriptor και τις εγγραφές ετοιμότητας στο thread κλήσης, χωρίς αποστολή εργασιών και χωρίς εξάρτηση από την εκτέλεση του κύκλου.
- Ορθογώνια τμήματα χαρακτηριστικών: τα `net`, `tcp`, `udp`, `uds`, `fs` ελέγχονται το καθένα χωριστά από πύλη και εισάγουν τις αντίστοιχες πρωτογενείς λειτουργίες κατά απαίτηση.

## Πύλες χαρακτηριστικών

| Όνομα χαρακτηριστικού | Συν-ενεργοποίηση | Νέα ικανότητα |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Προεπιλεγμένο κενό χαρακτηριστικό | Καμία | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Καμία | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, πίνακας ετοιμότητας σόκετ |
| `tcp` | `net` | Υλοποίηση `TcpDriver`, δημιουργία σύνδεσης `connectx`, διανυσματική διασκέδαση, διαχειριζόμενη λήψη πακέτων βάσει `kevent64_s::data` |
| `udp` | `net` | Υλοποίηση `UdpDriver`, σμηναδική διασκέδαση 64 πακέτων, διασκέδαση ECN, επικύρωση προορισμού συνδεδεμένου σόκετ |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (ατομική μεταφορά πολλαπλών επιμεριδίων `SCM_RIGHTS`) |
| `fs` | Καμία | `MacFile`, `FsOp`, `FsPool`, πλήρης ασύγχρονη σειρά αρχείων με `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Καμία | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/σωλήνας) και `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Καμία | `ShmDriver` και `MacShm` (`shm_open` + `mmap`) |
| `proc` | Καμία | `ProcSpawnDriver` (κληρονομιά λίστας άδειας `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Καμία | `TtyDriver` και `MacRawGuard` |
| `signal` | Καμία | `SignalDriver` και `MacSignal` (`EVFILT_SIGNAL`) |

Όταν ενεργοποιούνται ταυτόχρονα τα `fs` και `tcp`, το `MacDriver` υλοποιεί επιπλέον το `SendFileDriver`, στέλνοντας περιοχές αρχείων σε υποδοχές μέσω του Darwin `sendfile`.

## Διάταξη αρχείων

- `src/lib.rs`: οργάνωση μονάδων, πύλες χαρακτηριστικών και δημόσιες εξαγωγές της ρίζας του crate.
- `src/error.rs`: `MacError` και μετατροπή σε `io::Error`.
- `src/topo.rs`: ανάλυση τοπολογίας και τοποθέτηση QoS του `MacTopo`, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: κοινή σημαία εγρήγορσης και υλοποίηση αφύπνισης `EVFILT_USER` του `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` και βρόχος συμβάντων `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, κωδικοποίηση διευθύνσεων υποδοχών και αναμονή ετοιμότητας.
- `src/tcp.rs`: `TcpDriver`, σύνδεση με `connectx`, διανυσματική αποστολή/λήψη, διαχειριζόμενη λήψη πακέτων και `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, μαζική επεξεργασία `recvmsg_x`/`sendmsg_x` και εφεδρική επιστροφή ανά πακέτο.
- `src/uds.rs`: `UdsDriver`, κωδικοποίηση διευθύνσεων Unix domain και ανάκτηση παρωχημένων διαδρομών.
- `src/fs_pool.rs`: `FsPool`, δακτύλιοι ενός παραγωγού-ενός καταναλωτή, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` και `SendFileDriver`.
- `examples/wake_cancel.rs`: επίδειξη αφύπνισης μεταξύ νημάτων, βοηθητικής αποστράγγισης, προσωρινής υποβολής και ανάκτησης σε αδράνεια.

## Χρήση και διεπαφές

Το ακόλουθο πλήρες εκτελέσιμο παράδειγμα αντιστοιχεί στο `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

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

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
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
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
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

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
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

- Το `MacPlatform` υλοποιεί το `Platform`, το `probe_topo` επιστρέφει `MacTopo`, και το `new_driver` δημιουργεί ένα `Rc<MacDriver>` δεσμευμένο στο τρέχον νήμα και ένα `MacWake` που μπορεί να μεταφερθεί μεταξύ νημάτων. Το `MacDriver::new` μπορεί να χρησιμοποιηθεί ισοδύναμα.
- Το `MacDriver` υλοποιεί το `IoDriver`, παρέχοντας `flush_submit`, `submit_wait`, `reclaim_idle` και `local_wake`. Το `submit_wait(None)` περιμένει ολοκλήρωση, αφύπνιση ή σήμα· το `Some(d)` περιορίζει τη διάρκεια αναμονής· χρονικά όρια μεγαλύτερα από `i32::MAX` δευτερόλεπτα περικόπτονται.
- Το `MacDriver` διαθέτει επιπλέον `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` και `register_aux_drain`. Με ενεργοποιημένο το `net` παρέχει `ready_live_cnt`, `ready_seg_cnt`· με ενεργοποιημένο το `fs` παρέχει `fs_pool_started` και `fs_pool`.
- Το `AuxDrain::drain` επιστρέφει τον αριθμό των στοιχείων που επεξεργάστηκε σε αυτόν τον γύρο. Το `submit_wait` αποστραγγίζει μία φορά τις καταχωρημένες πηγές πριν τον ύπνο και μία φορά μετά την επιστροφή, επομένως τα στοιχεία που εισάγει το νήμα πυρήνα δεν χρειάζονται αναμονή χρονομέτρου, ενώ τα στοιχεία που εισάγουν άλλα νήματα φτάνουν μαζί με την αφύπνιση.
- Το `MacWake` υλοποιεί το `RemoteWake` και το `wake` μπορεί να κληθεί από οποιοδήποτε νήμα. Μετά το κλείσιμο της λαβής, οι κλήσεις γίνονται κενές λειτουργίες· όταν ο βρόχος-στόχος εκτελείται, τίθεται μόνο η κοινή σημαία, και μόνο όταν ο στόχος είναι σε αδράνεια ενεργοποιείται το `EVFILT_USER`.

### Ανίχνευση τοπολογίας και ρολόι

- Το `MacTopo` υλοποιεί το `Topology`, διαβάζοντας `hw.nperflevels` καθώς και `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, χαρακτηρίζει το επίπεδο μηδέν ως πυρήνες επιδόσεων και τα υπόλοιπα ως πυρήνες αποδοτικότητας· όταν λείπει αυτό το δέντρο, υποχωρεί στα `hw.logicalcpu`, `hw.ncpu` και `hw.physicalcpu`.
- Το `pin_current` ορίζει `QOS_CLASS_USER_INTERACTIVE` ή `QOS_CLASS_UTILITY` ανάλογα με τον τύπο πυρήνα και γράφει την ετικέτα affinity cache μέσω `thread_affinity_policy`· το `pin_verify` διαβάζει ξανά την πολιτική affinity· όταν ο πυρήνας δεν υποστηρίζει ερώτημα, χρησιμοποιεί την ένδειξη ποιότητας υπηρεσίας του τρέχοντος νήματος.
- Το `MacClock` υλοποιεί το `Clock`· τα `now_ns` και `mono_now_ns` διαβάζουν και τα δύο `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Αυτό το ρολόι παρέχεται από το commpage, η δειγματοληψία του δεν εισέρχεται σε κλήση συστήματος και παραμένει μονότονο καθ' όλη τη διάρκεια ζωής της διεργασίας.
- Η μονάδα `platform` υπάρχει μόνο σε κατασκευές macOS και το `IS_NATIVE` είναι πάντα αληθές.

### Γενικές υποδοχές και buffers

Απαιτείται η ενεργοποίηση του χαρακτηριστικού `net`.

- Το `UnboundSock` τυλίγει έναν περιγραφέα που δεν ανήκει ακόμη σε κάποιον βρόχο, υλοποιεί τα `AsRawFd` και `AsFd`, επιτρέπει την προβολή της οικογένειας πρωτοκόλλου και του τύπου μέσω `domain`, `sock_type`, και μεταφέρεται μεταξύ πυρήνων κατά τιμή.
- Το `MacSock` είναι μια υποδοχή που έχει υιοθετηθεί από τον βρόχο, παρέχοντας `raw_fd`, `domain`, `sock_type` και `AsRawFd`. Ο τύπος δεν μπορεί να μεταφερθεί μεταξύ νημάτων· κατά την καταστροφή επιστρέφει τη θυρίδα ετοιμότητας.
- Το `MacBufPool` παρέχει `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` και `mapped_byte_cnt`· το `MacManagedBuf` παρέχει `len`, `cap`, `is_empty`, `class`, `as_slice` και υλοποιεί `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` και `SetLen`.
- Το `MacDriver` υλοποιεί το `NetDriver`, παρέχοντας `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` και το προεπιλεγμένο `sock_drop`. Οι νέοι file descriptor ρυθμίζονται ομοιόμορφα σε non-blocking, `FD_CLOEXEC` και `SO_NOSIGPIPE`, και σύμφωνα με το `SockCfg` εφαρμόζονται επαναχρησιμοποίηση διεύθυνσης, `TCP_NODELAY`, buffers αποστολής/λήψης και `IPV6_V6ONLY`.
- Η κωδικοποίηση διεύθυνσης γράφει στο `sin_len` ή στο `sin6_len`· κατά την αποκωδικοποίηση ελέγχεται πρώτα ότι το μήκος επαρκεί για την οικογένεια διευθύνσεων και την αντίστοιχη παραλλαγή, και μετά διαβάζονται τα πεδία.

### Μεταφορά TCP και αποστολή αρχείων

- Με ενεργοποιημένο το χαρακτηριστικό `tcp`, το `MacDriver` υλοποιεί το `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` και `tcp_shutdown`.
- Το `tcp_connect_with` καλεί κατά προτεραιότητα `connectx` και στέλνει το πρώτο πακέτο μαζί με το SYN· όταν ο πυρήνας απορρίψει την κλήση, υποχωρεί σε κανονικό `connect` και αποστολή. Μετά την ολοκλήρωση ασύγχρονης σύνδεσης, το `SO_ERROR` διαχωρίζει επιτυχία και απόρριψη.
- Η διανυσματική αποστολή/λήψη χρησιμοποιεί `readv` και `writev`· έως 16 `iovec` τοποθετούνται στη στοίβα, ενώ πάνω από αυτό μετακινούνται στον σωρό και περιορίζονται από το `IOV_MAX`. Το `tcp_send_zc` δεν έχει διαδρομή μηδενικής αντιγραφής στο Darwin και είναι ίδιο με το `tcp_send`.
- Το `tcp_recv_managed` διαβάζει την ένδειξη byte που συνοδεύει το συμβάν ετοιμότητας, όταν χρειάζεται την επαληθεύει με `FIONREAD` και ένα `MSG_PEEK`, και μετά δανείζεται το μικρότερο δυνατό μπλοκ από τη δεξαμενή σύμφωνα με την ένδειξη· αν η ένδειξη δεν επαληθευτεί, επιστρέφει το μπλοκ στη δεξαμενή και κοιμάται ξανά.
- Όταν ενεργοποιούνται ταυτόχρονα τα `fs` και `tcp`, τα `MacDriver::send_file_fd` και `SendFileDriver::send_file_raw` χρησιμοποιούν το `sendfile` για να μεταφέρουν περιοχές αρχείων. Ο πυρήνας γράφει επίσης τον αριθμό byte που έχουν προχωρήσει σε περίπτωση `EAGAIN` ή διακοπής από σήμα, και ο βρόχος προχωρά το offset ανάλογα· αιτήματα μηδενικού μήκους επιστρέφουν απευθείας πριν από την κλήση.

### Μαζική επεξεργασία UDP και ECN

Απαιτείται η ενεργοποίηση του χαρακτηριστικού `udp`.

- Το `MacDriver` υλοποιεί το `UdpDriver`, περιλαμβάνοντας σύγχρονη διαμόρφωση (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ασύγχρονη αποστολή/λήψη μεμονωμένων πακέτων και παρτίδων (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) και μη μπλοκαριστικές γρήγορες διαδρομές (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Το ανώτατο όριο ανά παρτίδα είναι 64 datagrams. Τα `recvmsg_x` και `sendmsg_x` επιλύονται μέσω `dlsym(RTLD_DEFAULT, ...)` κατά την πρώτη χρήση και αποθηκεύονται προσωρινά ανά διεργασία· όταν το σύμβολο λείπει ή επιστρέφει `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, γίνεται εφεδρική μετάβαση ανά πακέτο σε `recvmsg` και `sendmsg`. Σε build εντοπισμού σφαλμάτων, ο ορισμός `HIO_MAC_UDP_NO_MSG_X` εξαναγκάζει τη χρήση της εφεδρικής διαδρομής.
- Το `MsghdrX` δηλώνεται σύμφωνα με το `struct msghdr_x` του XNU· στατικοί ισχυρισμοί κατά τη μεταγλώττιση καρφώνουν τη μετατόπιση κάθε πεδίου, το συνολικό μέγεθος και τη στοίχιση του δημόσιου `msghdr` πάνω σε αυτή τη δομή.
- Η πλευρά λήψης διαβάζει την κλάση κίνησης κάθε πακέτου μέσω `IP_RECVTOS` ή `IPV6_RECVTCLASS` και παίρνει τα δύο χαμηλότερα bit ως κωδικό σημείο ECN· το `set_tos_ecn` γράφει αντίστοιχα στα `IP_TOS` και `IPV6_TCLASS`.
- Η μαζική αποστολή σε συνδεδεμένη υποδοχή διαβάζει πρώτα τον απομακρυσμένο κόμβο με `getpeername` και τον συγκρίνει ανά πακέτο· σε αναντιστοιχία αναφέρει `EISCONN`, ώστε να μην αγνοεί σιωπηλά το `sendmsg_x` τη διεύθυνση προορισμού στη γρήγορη διαδρομή σύνδεσης.
- Το `set_gro` δέχεται το αίτημα αλλά δεν εκτελεί συνένωση, το `gso_max_seg` επιστρέφει 1· το `udp_send_gso` παραδίδει κάθε τμήμα ως ανεξάρτητο datagram στη μαζική κλήση.

### Υποδοχές Unix domain

Απαιτείται η ενεργοποίηση του χαρακτηριστικού `uds`.

- Το `MacDriver` υλοποιεί το `UdsDriver`, παρέχοντας `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` και `uds_shutdown`.
- Η διαδρομή πρέπει να είναι μη κενή διαδρομή συστήματος αρχείων: τα αφηρημένα ονόματα με πρώτο byte NUL απορρίπτονται, NUL στο εσωτερικό ή μήκος που δεν χωράει τη διαδρομή μαζί με το τελικό NUL στο `sun_path` επίσης προκαλεί σφάλμα· κατά την κωδικοποίηση γράφεται το `sun_len`, με μήκος που καλύπτει την οικογένεια διευθύνσεων, τη διαδρομή και το τελικό NUL.
- Όταν το `uds_bind` συναντήσει `EADDRINUSE`, συνδέεται πρώτα στη διαδρομή με δοκιμαστικό datagram: μόνο οι παρωχημένες καταχωρήσεις που εξακολουθούν να είναι αρχεία υποδοχής και επιστρέφουν `ECONNREFUSED` διαγράφονται και η προσπάθεια επαναλαμβάνεται, ενώ ενεργοί ακροατές, κανονικά αρχεία, κατάλογοι και συμβολικοί σύνδεσμοι παραμένουν ως έχουν.

### Λειτουργίες αρχείων και δεξαμενή δίσκου

Απαιτείται η ενεργοποίηση του χαρακτηριστικού `fs`.

- Το `MacFile` παρέχει `raw_fd`, `AsRawFd` και `Debug`. Ο περιγραφέας αποθηκεύεται ως `Rc<OwnedFd>`· οι εκτελούμενες λειτουργίες κρατούν το δικό τους κλώνο, και αν ακυρωθεί το future και απορριφθεί η λαβή, ο περιγραφέας κλείνει από τον τελευταίο κάτοχο.
- Το `FsPool` ξεκινά κατά απαίτηση από το `MacDriver::fs_pool`. Το `submit` επιστρέφει `FsFuture`, το `submit_batch` επιστρέφει `Vec<FsFuture<R>>` ταξινομημένο με τη σειρά εισόδου, με έξοδο `(FsOutcome, R)` για όλα· τα `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` και `worker_qos` χρησιμεύουν στην παρατήρηση.
- Το `FsOp` παρέχει `nop`, `callback`, καθώς και τους μη ασφαλείς κατασκευαστές `read_at`, `write_at`, που απαιτούν από τον καλούντα να εγγυηθεί την επιβίωση του περιγραφέα και του buffer. Όταν ένα future απορρίπτεται πρόωρα, γίνεται βραχυκύκλωση με τη σημαία ακύρωσης της θυρίδας του δακτυλίου· το εγκαταλελειμμένο φορτίο σταθμεύει δίπλα στη θυρίδα και απελευθερώνεται από το νήμα πυρήνα όταν αποστραγγιστούν τα συμβάντα ολοκλήρωσης.
- Μεταξύ του νήματος πυρήνα και των νημάτων εργασίας υπάρχουν δύο δακτύλιοι 256 θέσεων ενός παραγωγού-ενός καταναλωτή, με τα δύο ευρετήρια να καταλαμβάνουν από μία γραμμή cache 128 byte· πριν το νήμα εργασίας κοιμηθεί και πριν το νήμα πυρήνα χτυπήσει το κουδούνι, εκτελείται φράγμα `SeqCst` για να μη χαθεί αφύπνιση από αναδιάταξη αποθήκευσης/φόρτωσης σε ARM64. Τα νήματα εργασίας συλλαμβάνουν panics λειτουργιών και δημοσιεύουν ολοκλήρωση σφάλματος, ώστε να αποτραπεί η μόνιμη απώλεια θέσεων του δακτυλίου.
- Το `MacDriver` υλοποιεί το `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, το προεπιλεγμένο `file_drop`, καθώς και `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Το Darwin δεν διαθέτει `O_DIRECT`· το `direct_supported` επιστρέφει αληθές, και κατά το άνοιγμα απενεργοποιεί την ενοποιημένη buffer cache αυτού του περιγραφέα με `F_NOCACHE`· η απόρριψη αυτής της ένδειξης κάνει το άνοιγμα να αποτύχει· το `no_cache` απλώς προσπαθεί όσο είναι δυνατό να κλείσει την cache. Οι κανονικές αναγνώσεις και εγγραφές ανατίθενται στα νήματα εργασίας με `pread` και `pwrite` αντίστοιχα, με μήκος ανά κλήση που δεν υπερβαίνει το `i32::MAX`· οι λαβές με `O_APPEND` χρησιμοποιούν `write`, επειδή το XNU απορρίπτει τη σημασιολογία προσάρτησης στο `pwrite`.
- Τα `SyncMode::Data` και `SyncMode::Barrier` του `file_sync` χρησιμοποιούν `F_BARRIERFSYNC`, το `SyncMode::Full` χρησιμοποιεί `F_FULLFSYNC`· όταν το volume δεν υποστηρίζει την αντίστοιχη εντολή, γίνεται επιστροφή σε `fsync`. Το `fs_sync_dir` ανοίγει τον κατάλογο με `O_DIRECTORY` και μετά εκτελεί `F_FULLFSYNC`.
- Το `file_alloc` χρησιμοποιεί `F_PREALLOCATE` και `F_PEOFPOSMODE` για εκ των προτέρων δέσμευση έως το τέλος του στόχου, ζητά πρώτα συνεχόμενη κατανομή και μετά από αποτυχία δοκιμάζει ξανά χωρίς συνέχεια· το `file_advise` ενεργοποιεί/απενεργοποιεί τη διαδοχική προανάγνωση με `F_RDAHEAD`, ενώ το `Advise::DontNeed` επιστρέφει απευθείας.

### Διασταυρούμενη μεταγλώττιση για στόχους εκτός macOS

Σε στόχους εκτός macOS δεν μεταγλωττίζονται οι μονάδες οδηγού, δικτύου και αρχείων· εξάγονται μόνο το `MacError` και το `From<MacError> for io::Error`, και η μονάδα `platform` δεν υπάρχει. Έτσι το ανώτερο workspace μπορεί να ολοκληρώνει διασταυρούμενη μεταγλώττιση και ελέγχους σε περιβάλλοντα όπως Linux και Windows.
