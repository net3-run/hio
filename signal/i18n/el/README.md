[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Βιβλιοθήκη ακρόασης σημάτων διεργασιών, θερμής επαναφόρτωσης και ομαλής λήξης πολλαπλών πλατφορμών στο hio.

Τα διαφορετικά λειτουργικά συστήματα προσφέρουν μέσω του `hio_trait::SignalDriver` ενιαίο συμβόλαιο σημάτων. Επί αυτού, το `hio_signal` αποκρύπτει τις διαφορές πλατφόρμας και παρέχει μόνιμες ροές πολλαπλών σημάτων, εφάπαξη ασύγχρονη αναμονή, ενιαία ροή ελέγχου υπηρεσίας `Control`, δείκτες επαναφόρτωσης και λήξης χωρίς κλειδώματα σε πολλαπλά νήματα, καθώς και συγχρονισμένα οπλισμένες ακροάσεις callback.

Η επαναφόρτωση και η λήξη στο επίπεδο συμβολαίου αποτελούν δύο αμοιβαία αποκλειόμενα σύνολα σημάτων: το Unix χρησιμοποιεί `SIGHUP` για επαναφόρτωση, το Windows συμβάν κλεισίματος κονσόλας για λήξη. Έτσι, ένας δαίμονας δεν θα ερμηνεύσει λάθος το κλείσιμο παραθύρου ως θερμή επαναφόρτωση ούτε την αποσύνδεση ως λήξη.

Η κλήση του `watch_with`, `ShutdownFlag::watch` ή `ReloadFlag::watch` ολοκληρώνει συγχρονισμένα την εγγραφή του χειριστή σημάτων του ΛΣ πριν από την επιστροφή. Αν ένα σήμα φτάσει αμέσως μετά την επιστροφή, το backend το τοποθετεί στην ουρά του handle και δεν χάνεται στο διάστημα πριν από την πρώτη προγραμματιστική του ασύγχροτου καθήκοντος.

## Σχεδιαστικές επιλογές

- Καμία συνθήσιμη μεταγλωττιστική ανά πλατφόρμα: το πακέτο δεν περιέχει `#[cfg]` και κωδικοποιείται ενιαία ως προς `SignalDriver` και `SignalSet`.
- Συνεχής αναμονή χωρίς απώλεια σημάτων: το `Signal` καταγράφει συνεχώς τα συνδρομητικά σήματα καθ' όλη τη διάρκεια ζωής του. Τα συμβάντα που φτάνουν μεταξύ δύο `recv` επιστρέφουν άμεσα στην επόμενη αναμονή.
- Ενιαία ροή ελέγχου: το `Control` δεχόταν ταυτόχρονα σήματα επαναφόρτωσης και λήξης με ένα `recv`, ερμηνεύοντάς τα ως `ControlEvent` ανά κατηγορία σήματος. Όταν το ίδιο σήμα ανήκει ταυτόχρονα και στα δύο σύνολα, μεταχειρίζεται ως επαναφόρτωση.
- Πολυνημεδιακή παραπομπή χωρίς κλειδώματα: το `ShutdownFlag` χρησιμοποιεί μονο-βαθμίδιο ατομική κατάσταση για να καταγράφει αν υπάρχει λήξη και ποιο συγκεκριμένο `SignalKind`, ενώ το `ReloadFlag` χρησιμοποιεί μονότονα αύξουσα γενιά ώστε πολλαπλά νήματα να διατηρούν κάθε ένα cursor για έλεγχο επαναφόρτωσης.
- Συγχρονισμένη οπλισμός για αποφυγή race condition: η εκκίνηση της ακρόασης backend προηγείται της παράστασης καθήκοντος. Αν το τρέχον νήμα δεν εκτελεί τον εκτελεστή `hio_exec`, το handle απελευθερώνεται αμέσως και επιστρέφει `SignalError::NoRuntime`.

## Δομή αρχείων

| Αρχείο              | Περιεχόμενο                                                                        |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Σύνοψη επιπέδου πακέτου και εξαγωγή δημόσιων συμβόλων.                              |
| `src/error.rs`      | Ορισμός σφάλματος `SignalError` και μετατροπή σε `io::Error`.                       |
| `src/signal.rs`     | Μόνιμη ροή σημάτων `Signal`, εφάπαξη ασύγχρονη αναμονή και ενιαία ροή ελέγχου `Control`. |
| `src/flag.rs`       | Δείκτης λήξης `ShutdownFlag`, γενιά επαναφόρτωσης `ReloadFlag`, φύλακας καθήκοντος `SignalWatch` και ακρόαση callback. |
| `examples/watch.rs` | Επίδειξη ενιαίας ροής ελέγχου, παραπομπής γενιάς επαναφόρτωσης και δείκτη λήξης σε προσομοιωμένο backend. |

## Χρήση και διεπαφή

```rust
//! Εκτέλεση ενιαίας ροής ελέγχου υπηρεσίας σε προσομοιωμένο backend με καθορισμένη συμπεριφορά: διανομή συμβάντων επαναφόρτωσης και λήξης μέσω ενός handle [`Control`],
//! παρακολούθηση γενιάς επαναφόρτωσης δια-συλήρων με [`ReloadFlag`] και καταγραφή σήματος λήξης με [`ShutdownFlag`].

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// Άνω όριο χρόνου αναμονής του νήματος παραπομπής για σήμα επαναφόρτωσης.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Και οι δύο δείκτες είναι κοινή ατομική κατάσταση. Τα εργατικά νήματα μπορούν να παραπέφουν τη γενιά επαναφόρτωσης με ανεξάρτητα cursors, ενώ ο εκτελεστής συνεχίζει να κατέχει
  // το handle ακρόασης. Πριν την εκκίνηση νήματος, διαβάστε την αρχική γενιά για να αποφευχθεί η απώλεια της πρώτης επαναφόρτωσης αν το νήμα εκκινήσει αργά.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // Ένα handle ελέγχου διαχειρίζεται ταυτόχρονα δύο κατηγορίες σημάτων: στην επαναφόρτωση συνεχίζει την εκτέλεση, στη λήξη τερματίζει.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Η εγγραφή σημάτων ολοκληρώνεται συγχρονισμένα πριν από το πρώτο await. Σήματα που φτάνουν αμέσως μετά την επιστροφή τράβονται από το backend και δεν χάνονται.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // Είσαγε σήματα ένα-ένα και όσε τον εκτελεστή μεταξύ δύο εισαγωγών, ώστε κάθε παράδοση να παρατηρείται ξεχωριστά.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

Η επίδειξη εκτελείται σε προσομοιωμένο backend με καθορισμένη συμπεριφορά, με έξοδο της μορφής `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. Το `polled` είναι η γενιά που παρατήρησε το νήμα παραπομπής. Αν περιμένει περισσότερο, θα δει τη δεύτερη επαναφόρτωση, οπότε μπορεί να είναι `Some(1)` ή `Some(2)`.

## Διεπαφή

### Μόνιμη ροή σημάτων

Το `Signal<D>` παρέχει `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` και `close`.

- Το `open` επιβεβαιώνει αυστηρά ότι το σύνολο δεν είναι κενό και ότι όλα τα σήματα υποστηρίζονται από το τρέχον backend, διαφορετικά επιστρέφει `SignalError::EmptySet` ή `SignalError::Unsupported` αντίστοιχα.
- Το `open_supported` υπολογίζει την τομή του αιτούμενου συνόλου με τις ικανότητες του backend. Αν η τομή είναι κενή, επιστρέφει `SignalError::Unsupported`. Το `shutdown` αντιστοιχεί στο `SignalSet::TERM`, το `shutdown_all` στο `SignalSet::SHUTDOWN` και το `reload` στο `SignalSet::RELOAD`.

### Εφάπαξη ασύγχρονη αναμονή

Τα `ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` και `reload` οπλίζουν το handle κατά τη διάρκεια ενός `await` και το απελευθερώνουν κατά την επιστροφή ή ακύρωση. Το `wait_any` επιβεβαιώνει αυστηρά το εισαγόμενο σύνολο, ενώ οι υπόλοιπες βοηθητικές συναρτήσεις φιλτράρουν αυτόματα στο υποσύνολο που υποστηρίζεται από την τρέχουσα πλατφόρμα.

### Ενιαία ροή ελέγχου υπηρεσίας

Το `Control<D>` ενοποιεί ένα σύνολο επαναφόρτωσης και ένα σύνολο λήξης στο ίδιο handle ακρόασης.

- Το `open` χρησιμοποιεί τους προεπιλεγμένους συνδυασμούς: `SignalSet::SHUTDOWN` για λήξη, `SignalSet::RELOAD` για επαναφόρτωση.
- Το `with_set` αποδέχεται δύο προσαρμοσμένα σύνολα. Αν η ένωση είναι κενή επιστρέφει `SignalError::EmptySet`, και αν το backend δεν υποστηρίζει κανένα επιστρέφει `SignalError::Unsupported`.
- Το `set` επιστρέφει το σύνολο σημάτων που οπλίστηκε πραγματικά.
- Το `recv` αναμένει το επόμενο συμβάν και επιστρέφει `ControlEvent::Reload` ή `ControlEvent::Shutdown(SignalKind)`. Όταν τα σύνολα έχουν τομή, το σήμα μεταχειρίζεται ως `Reload`. Για τον λόγο αυτό, τα προσαρμοσμένα σύνολα πρέπει να παραμένουν ξένα, διαφορετικά σήματα λήξης θα υποβαθμίζονται σε επαναφόρτωση.
- Στο ίδιο handle πρέπει να υπάρχει ταυτόχρονα μόνο ένα ενεργό `recv`. Το συμβόλαιο οδήγησης εγγράφει έναν μόνο waker ανά handle.
- Το `close` απελευθερώνει το handle ακρόασης.

### Πολυνημεδίοι δείκτες λήξης και επαναφόρτωσης

Το `ShutdownFlag` παρέχει `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, καθώς και `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` που δεσμεύονται στον τρέχοντα εκτελεστή.

Το `ReloadFlag` είναι μονότονος μετρητής γενιάς και παρέχει `new`, `epoch`, `trigger`, `changed`, `watch` και `watch_set`. Το `changed(&mut seen)` ενημερώνει τον cursor και επιστρέφει `true` όταν η γενιά προχωρά. Πολλαπλά νήματα που διατηρούν κάθε ένα cursor παρατηρούν ανεξάρτητα την ίδια επαναφόρτωση. Πολλές επαναφόρτωσεις που φτάνουν μεταξύ δύο παραπομπών συγχωνεύονται σε μία παρατήρηση, αλλά η τιμή της γενιάς δεν χάνεται.

Τα `watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` και `watch_control_with` επιστρέφουν `SignalWatch`. Το `watch_control_with` καλεί callback ανά `ControlEvent`, ισοδύναμο με συγχρονισμένη εκκίνηση `Control` και διαδοχική προώθηση συμβάντων. Κατά την αποδόμηση το `SignalWatch` αποσπά το καθήκον διατηρώντας την ακρόαση ενεργή. Μπορεί επίσης να κληθούν `cancel`, `abort` ή `is_finished` για ενεργό άρση οπλισμού και ερωτηματική κατάστασης.

### Σφάλματα

Το `SignalError` διακρίνει τέσσερις καταστάσεις: `Io` για διαφανή προώθηση σφαλμάτων συστήματος, `EmptySet` για κενό σύνολο σημάτων, `Unsupported` για σήματα που το backend δεν υποστηρίζει, και `NoRuntime` όταν το τρέχον νήμα δεν βρίσκεται σε περιβάλλον εκτέλεσης `hio_exec`. Εφαρμόζει `From<SignalError> for io::Error`.
