# hio_mesh

Στρώμα διαπύκληνης επικοινωνίας του χρόνου εκτέλεσης hio, σχεδιασμένο για πολυπύκρους αρχιτεκτονικές με κοινή μνήμη και χρόνους εκτέλεσης δεσμευμένους σε νήματα. Διατηρεί ένα κατευθυνόμενο μονοπαραγωγού-μονοκαταναλωτή κανάλι για κάθε ζεύγος πυρήνων, ένα συρτάρι λήψεων ανά πυρήνα στο οποίο εξωτερικοί παραγωγοί μπορούν να γράφουν παράλληλα, και συντονίζει διαπύκληνες ξυπνήσεις μέσω άκρων ύπνου.

Πάνω από τα κανάλια και τα συρτάρια λήψεων προσφέρει τρία υποσυστήματα: το `SockDispatcher` κατανέμει τα μη δεσμευμένα socket που λαμβάνονται στη πλευρά ακρόασης στους πυρήνες με βάση το φόρτωμα· το `SpawnHub` δημιουργεί συρτάρια ανά πυρήνα και τα χωρίζει σε worker και client, το `SpawnClient::spawn_on` παραδίδει ένα future `!Send` στον καθορισμένο πυρήνα για εκτέλεση· το `Sharded<T>` διατηρεί παρουσία `!Send` υπηρεσίας σε εξειδικευμένο νήμα ανά πυρήνα και παρέχει είσοδο διαπύκληνης κλήσης. Σε όλους τους δρόμους αυτούς μεταφέρεται μόνο η ιδιοκτησία, χωρίς διαμοιρασμό κατάστασης εργασιών.

## Βασικά χαρακτηριστικά

- Καθυσταρημένη aloγή κατευθυνόμενου πλέγματος SPSC: το `MeshSpscMatrix::new(core_cnt, ring_cap)` aloγεί μόνο `core_cnt²` κεφαλές `CachePad<LazySpscRing<T>>`, τα πίνακες θέσεων aloγούνται κατά την πρώτη εγγραφή. Ζεύγη που δεν επικοινωνούν και μη χρησιμοποιούμενες διαγώνιοι δεν καταλαμβάνουν μνήμη θέσεων. Το `CachePad` είναι ευθυγραμμισμένο σε 128 bytes στους x86_64 και aarch64, ώστε γειτονικά κατευθυνόμενα ζεύγη να μην ανταγωνίζονται σε γραμμές μνήμης. Το πλέγμα είναι `!Sync`, το `split` απομονώνει μοναδικό `CoreEndpoint` ανά πυρήνα, το άκρο είναι `Send` αλλά `!Sync`, εξασφαλίζοντας ένα νήμα παραγωγού και ένα νήμα καταναλωτή ανά δακτύλιο.
- Διαμερισμένο μη-κουτιοποιημένο MPSC συρτάρι: το `MpscInbox<T>` αποθηκεύει αξίες άμεσα μέσω `hio_queue::MpscSeg<T>`, χωρίς ανάθεση πριν την πρώτη εισαγωγή στην ουρά· σταθερή ροή επαναχρησιμοποιεί μπλοκ 64 θέσεων και διατηρεί δύο επιπλέον μπλοκ, χωρίς πλέον κουτιοποίηση κάθε μηνύματος. Η εισαγωγή στην ουρά εκτελεί πρώτα `pending_cnt.fetch_add(1, Release)` και στη συνέχεια γράφει την αξία· η επανεξετάση στο άκρο ύπνου δεν χάνει στοιχεία που βρίσκονται σε έκδοση· το `try_pop` εκτελεί `fetch_sub(1, AcqRel)` μετά την αφαίρεση, υποχωρεί αντί να εκτελεί σπινάρισμα όταν συναντά μη-εκδοθέν στέλεχος, και το `trim_spare` επιστρέφει τα επιπλέον μπλοκ. Οι παραγωγοί γράφουν μέσω `MpscPush<'_, T>`, το συρτάρι παραμένει `!Sync` από μόνο του, και ο περιορισμός μονού καταναλωτή ισχύει.
- Ξύπνηση μέσω άκρου ύπνου: το `CoreWakeGate<R>` συντονίζει και τις δύο πλευρές με τέσσερις καταστάσεις — `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`· ο μηχανάς καταστάσεων επαναχρησιμοποιεί το `hio_queue::SleepGate`, κλείνοντας την ίδια άκρη Dekker με τον εκτελεστή και τα υπόλοιπα συστατικά hio. Ο παραγωγός εκδίδει πρώτα το μήνυμα, εκτελεί `light_barrier` και στη συνέχεια διαβάζει την κατάσταση· μόνο η στενή άκρη `CORE_SLEEPING → CORE_PENDING` καλεί το `RemoteWake` προς το kernel, και το backend τοποθετεί το `CORE_NOTIFIED` μόνο μετά την αποδοχή. Παραγωγός που συναντά `CORE_PENDING` αναμένει την οριστικοποίηση αυτού του δικαιώματος, χωρίς να αντιμετωπίζει μη-παρεχόμενο δικαίωμα ως ήδη ενημερωμένο· σε αποτυχία ξύπνησης η άκρη επιστρέφει στο `CORE_SLEEPING`, και ο επόμενος παραγωγός (ή επαναφορά από τον κλητή) εκκινεί ξανά τη ξύπνηση. Ο καταναλωτής στο `prepare_sleep` εισέρχεται πρώτα στην κατάσταση ύπνου (η λειτουργία αυτή περιλαμβάνει από μόνο της πλήρη εκκαθάριση γραπτού μπουφρέ σε επίπεδο διεργασίας), στη συνέχεια επανεξετάζει την ουρά, και επιτρέπει αναστολή μόνο αν πράγματι δεν υπάρχει έργο· μετά την επιστροφή από την αναστολή καλεί `finish_sleep`. Το `WakeMatrix<R>` διατηρεί ένα ξεχωριστό, ευθυγραμμισμένο σε γραμμή κρυφής μνήμης gate ανά πυρήνα· μπορεί να δημιουργηθεί αυτόνομα με `new` ή να κοινοποιηθεί το `CoreState` του εκτελεστή με `new_with_state`.
- Απομακρυσμένη εκτέλεση future `!Send`: Οι περιορισμοί του `SpawnClient::spawn_on` είναι `F: AsyncFnOnce() -> T + Send + 'static` και `T: Send + 'static`· το περιβάλλον του closure και η εξόδος πρέπει να διασχίζουν νήματα, ενώ το future που κατασκευάζεται εντός του σκόπευου πυρήνα μπορεί να είναι `!Send`, να κατέχει `Rc`, `Cell`, `RefCell`. Ο σκόπευος πυρήνας εκτελεί το closure σε νήμα μετά την είσοδο στο `CoreContext` και προγραμματίζει το future μέσω `try_spawn_local`· το panic προσχέεται και μετατρέπεται σε `MeshError::TaskPanicked`. Το αποτέλεσμα επιστρέφει μέσω `RemoteJoinHandle<T>`, ο οποίος βασίζεται στο `hio_queue::Oneshot` — μονοτιμής κανάλι χωρίς κλειδαριές· ο σκόπευος πυρήνας εκδίδει το αποτέλεσμα χωρίς κλειδαριά, και η αναμονή μπορεί να γίνει στον αρχικό πυρήνα, σε τρίτο πυρήνα ή σε εξωτερικό εκτελεστή· η ριπή του χειριστή απελευθερώνει μόνο την αναμονή, χωρίς να ακυρώσει την εργασία.
- Συμμετρικό διαμερισμένο δοχείο: Το `Sharded<T>` κατασκευάζει παρουσία `!Send` υπηρεσίας σε εξειδικευμένο νήμα ανά πυρήνα· `invoke_on` / `invoke_on_all` / `map_reduce` εκτελούν διαπύκληνες κλήσεις και συγκεντρώνουν τα αποτελέσματα, το `stop` πρώτα αδειάζει τις εργασίες και στη συνέχεια ανακτά τις παρουσίες μία-μία. Το `invoke_on` στέλνει μόνο μία ξύπνηση: μετά την εισαγωγή στην ουρά, ο ρίζα-ξύπνητης του ίδιου διαμερίσματος σημαίνει τον σκόπευο Future και ξυπνάει τον κύκλο ταυτόχρονα· ο κύκλος του διαμερίσματος και το σήμα σταματήματος μοιράζονται το ίδιο slot ξύπνησης χωρίς κλειδαριές· κατά την αντικατάσταση του παλαιού ξυπνητή, μόνο το παλαιό κουτί προσδεύεται στη λίστα συνταξιοδότησης, και απελευθερώνεται μόλις απορριφθεί το slot. Το `start_with_arg` δέχεται παράμετρο ανά πυρήνα, το `start_with_enter` εγκαθιστά έναν φρουρό εισόδου μετά τον καθορισμό του κινήτη που διαρκεί μαζί με το worker νήμα μέχρι την έξοδο, καλύπτοντας το `init` και όλες τις κλήσεις· το `start_with_enter_tick` επιτρέπει στον εκτελεστή του διαμερίσματος να ακολουθεί το τικ του προγραμματιστή του κλητή.
- Διασπορά socket: Το `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` καθορίζει τον αριθμό πυρήνων, την χωρητικότητα δακτυλίου, το matrix ξύπνησης και την πολιτική επιλογής· το `split` παρέχει σε κάθε πυρήνα έναν `SockCorePort`, έναν κοινό `Arc<CoreLoadTable>` και `Arc<WakeMatrix<R>>`. Το `CoreLoadTable` έχει ένα `AtomicU32` ευθυγραμμισμένο σε γραμμή κρυφής μνήμης ανά πυρήνα· το `SelectPolicy::PowerOfTwo` εκτελεί μόνο δύο χαλαρές διαβαστικές και επιλέγει το στόχο σε σταθερό χρόνο, το `RoundRobin` χρησιμοποιεί ιδιωτικό δείκτη θύρας, το `LeastLoaded` κάνει γραμμική σάρωση· η πηγή τυχαίων είναι `fastrand::Rng`, με σπόρο από τον κλητή. Κάθε διασπορά πρώτα κατακτά το slot φορτώματος του στόχου μέσω `OwnedConnGuard::acquire`· σε πλήρωση δακτυλίου, ακύρωση ή κλείσιμο, η ακύρωση γίνεται αυτόματα με την απορρίψη του φακέλου. Ο σκόπευος πυρήνας απολαμβάνει `AdoptedSock<S>` μέσω `try_recv_from` ή `drain_inbox`· κατά τη διάρκεια της ζωής του socket ο μετρητής φορτώματος παραμένει σταθερός, και μετά την απελευθέρωση του φρούρου ο μετρητής του πυρήνα μειώνεται κατά ένα· μηδενίζεται όταν δεν υπάρχουν άλλες συνδέσεις.

## Δομή αρχείων

- `src/lib.rs`: δηλώσεις μονάδων, re-exports ρίζας crate, τεκμηρίωση επίπεδου crate και παγκόσμιοι lint περιορισμοί.
- `src/error.rs`: κλάδοι αποτυχίας του `MeshError` και alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` και το άκρο `CoreEndpoint` ανά πυρήνα.
- `src/mpsc.rs`: `MpscInbox` και το handle παραγωγού `MpscPush`.
- `src/wake.rs`: άκρη τεσσάρων καταστάσεων του `CoreWakeGate` και `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` και `RemoteJoinHandle` βασισμένο σε `hio_queue::Oneshot`.
- `src/sharded.rs`: συμμετρικό διαμερισμένο δοχείο `Sharded<T>`, έναυσμα δύο σταδίων και κύκλος ζωής φρούρου εισόδου.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` και `SelectPolicy`.
- `examples/spawn_dispatch.rs`: πλήρες demo απομακρυσμένης εκτέλεσης `!Send` future και κατανομής sockets ανά πυρήνα.

## Χρήση και διεπαφές

Το ακόλουθο πλήρες εκτελεστό παράδειγμα αντιστοιχεί στο `examples/spawn_dispatch.rs`:

```rust
//! Εκτέλεση future `!Send` σε πυρήνα εργασίας και διασπορά socket στους πυρήνες του mesh.

use std::{
  cell::Cell,
  error::Error,
  future::Future,
  io,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::RemoteWake;

/// Λήψη απομακρυσμένα δημιουργημένου πυρήνα εργασίας.
const SPAWN_CORE: usize = 0;

/// Αριθμός socket που παραδίδονται στο διαπορητή.
const CONN_CNT: usize = 16;

/// Αριθμός πυρήνων που καλύπτει ο διαπορητής.
const CORE_CNT: usize = 3;

/// Χωρητικότητα δακτυλίου: κάθε διασπασμένο socket χωράει, χωρίς ακύρωση λόγω πλήρους ουράς.
const RING_CAP: usize = CONN_CNT;

/// Πρόγραμμα-στόχος job και task ανά γύρο worker νήματος.
const BUDGET: usize = 32;

/// Προσομοίωση γραμμικού socket: μη-`Copy`, επομένως μετακινείται κατά τη διασπορά όπως πραγματικός περιγραφέας.
struct MockUnboundSock {
  /// Μοναδικός αναγνωριστής αντί για περιγραφέα αρχείου.
  fd_id: usize,
}

/// Οριστική διεύθυνση πελάτη (peer) παραγόμενη από τον αναγνωριστικό socket.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Χειριστής ξύπνησης στηριγμένος σε άπειρη ουρά.
///
/// Ξυπνήσεις εκπεμφθείσες μεταξύ επανεξέτασης ύπνου και αναστολής παραμένουν στην ουρά, οπότε
/// το worker νήμα δεν αποκλείεται σε ήδη τεθείσες ειδοποιήσεις.
#[derive(Clone)]
struct ParkWake {
  /// Ξύπνηση αναστελεμένου worker νήματος.
  tx: Sender<()>,
}

impl ParkWake {
  /// Δημιουργία της πλευράς λήψης που κατέχει το worker νήμα και του αντίστοιχου χειριστή.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Δημιουργία χειριστή για πυρήνα που ποτέ δεν αναστέλλεται.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> io::Result<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Τοπικός ξυπνητής εργασιών για απελευθέρωση αναστελεμένων νημάτων αναμονής.
struct ThreadWake {
  /// Νήμα αποκλεισμένο σε `block_on`.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Οδήγηση του `fut` στο νήμα κλήσης μέχρι ολοκλήρωση.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Αδειασμός απομακρυσμένα δημιουργημένων job και τοπικών task σε έναν πυρήνα, μέχρι να τοποθετηθεί `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // Το `run_step` εκτελεί πρώτα τα παρατημένα job, στη συνέχεια επανεξετάζει το συρτάρι λήψεων και την τοπική ουρά κάτω από πλήρες φράγμα του gate ύπνου,
    // και μόνο τότε επιτρέπει αναστολή.
    let may_park = worker
      .run_step(BUDGET, || !ctx.ready().borrow().is_empty())
      .expect("run step");
    ctx.drive_budget(BUDGET);
    if may_park {
      if ctx.ready().borrow().is_empty() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep().expect("finish sleep");
    }
  }
}

/// Εκτέλεση future `!Send` στον `SPAWN_CORE` και αναμονή αποτελέσματος.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  let handle: RemoteJoinHandle<u32> = client.spawn_on(SPAWN_CORE, async move || {
    // Δύο τοπικές μεταβλητές `Rc<Cell>` καθιστούν αυτό το future `!Send`· και οι δύο
    // δημιουργούνται και χρησιμοποιούνται μόνο στον πυρήνα εργασίας, ποτέ στο νήμα κλήσης.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Απελευθέρωση του αναστελεμένου worker νήματος, ώστε ο κύκλος του να παρατηρήσει τη σημαία διακοπής.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Διασπορά προσομοιωμένου socket με διπλή τυχαία επιλογή, και έλεγχο απελευθέρωσης φορτώματος.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Ο πυρήνας 0 λειτουργεί ως δεκτής: κάθε socket επιλέγεται με πολιτική
  // διπλής τυχαίας επιλογής και μετακινείται μέσω του κατευθυνόμενου δακτυλίου του πυρήνα-στόχου.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Κάθε θύρα αδειάζει τα socket προορισμένα στον ίδιο πυρήνα.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Ριπή των αποδεχθέντων socket απελευθερώνει όλους τους φρούρους και μηδενίζει τον πίνακα φορτώματος.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Σχεδιαστικό πλαίσιο

Η διαπύκληνη επικοινωνία έχει δύο κοινές προσεγγίσεις: κοινή παγκόσμια ουρά ή ανεξάρτητα κανάλια για κάθε ζεύγος πυρήνων. Η κοινή ουρά απαιτεί παγκόσμιο συγχρονισμό, και όσοι περισσότεροι πυρήνες, τόσο βαρύς ο ανταγωνισμός· τα ανεξάρτητα κανάλια περιορίζουν τον ανταγωνισμό σε ένα ζεύγος πυρήνων, αλλά η μνήμη θέσεων των `core_cnt²` δακτυλίων μπορεί να υπερβαίνει κατά πολύ την πραγματική ροή επικοινωνίας. Το `hio_mesh` διατηρεί την ιδιότητα χωρίς κλειδαριές των ανεξάρτητων καναλιών, ενώ αναβάλλει την ανάθεση θέσεων ως την πρώτη εγγραφή: το σταθερό κόστος περιλαμβάνει μόνο `core_cnt²` κεφαλές δακτυλίων και `core_cnt` gate ξύπνησης, ενώ το πραγματικό κόστος αυξάνεται με τα ενεργά κατευθυνόμενα ζεύγη. Τα ανενεργά ζεύγη πυρήνων ούτε αποδίδουν θέσεις ούτε δημιουργούν ανταγωνισμό γραμμών κρυφής μνήμης.

Ο σχεδιασμός του άκρου ύπνου λαμβάνει υπόψη την ασυμμετρία κόστους μεταξύ των δύο πλευρών. Ο παραγωγός εκτελεί μόνο ένα `light_barrier` και μία ανάγνωση κατάστασης ανά μήνυμα· στόχος σε `CORE_RUNNING` ή `CORE_NOTIFIED` δεν προκαλεί system call· ο καταναλωτής εκτελεί μόνο ένα `heavy_barrier` ανά αναστολή και σφραγίζει το παράθυρο χαμένου ξυπνήματος με επανεξέταση της ουράς μετά την είσοδο στην κατάσταση ύπνου. Μόνο ο παραγωγός που παραλαμβάνει από `CORE_SLEEPING` προς `CORE_PENDING` καλεί τη ξύπνηση του backend, και το `CORE_NOTIFIED` εκδίδεται μόνο μετά την αποδοχή· σε αποτυχία, επιστροφή στο `CORE_SLEEPING`, και η ειδοποίηση επόμενου παραγωγού εκκινεί ξανά τη ξύπνηση. Παραγωγός που συναντά σε εξέλιξη `CORE_PENDING` αναμένει την οριστικοποίηση πριν αποφασίσει, οπότε δεν υπάρχει άκρη όπου «παραλήφθηκε αλλά ποτέ δεν παρέδιδε» να θεωρείται ήδη ειδοποιημένη. Τα gate γίνονται ανεξάρτητα ανά πυρήνα με πλήρωση σε γραμμή κρυφής μνήμης· η ειδοποίηση ενός παραγωγού δεν ακυρώνει την κατάσταση ύπνου γειτονικού πυρήνα.

Η τοποθέτηση sockets χρησιμοποιεί δειγματική επιλογή δύο: κάθε φορά διαβάζονται μόνο τα relaxed counts δύο πυρήνων και επιλέγεται ο ελαφρύτερος, δεν απαιτείται παγκόσμιο lock ούτε ατομικό snapshot όλων των πυρήνων. Οι μετρητές του `CoreLoadTable` είναι ανεξάρτητοι, το αποτέλεσμα επιλογής είναι μόνο υποδείξις τοποθέτησης και όχι σημείο συγχρονισμού, η πραγματική ορθότητα εγγυάται από το `OwnedConnGuard`, γεμάτος δακτύλιος, ακύρωση ή κλείσιμο αναιρούνται ακριβώς κατά την αποδόμηση του φακέλου. Η κατάσταση του selector παραμένει στον πυρήνα του port, `PowerOfTwo` και `RoundRobin` σε σταθερό χρόνο, `LeastLoaded` σε γραμμικό scan.
