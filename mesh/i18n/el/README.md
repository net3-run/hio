[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Το επίπεδο επικοργαλικής επικοινωνίας του runtime hio, σχεδιασμένο για multi-core runtime με κοινόχρηστη μνήμη και δέσμευση νημάτων. Διατηρεί ένα κατευθυνόμενο κανάλι μονού παραγωγού-μονού καταναλωτή (SPSC) για κάθε ζεύγος πυρήνων, ένα σύρταρι εισερχομένων ανά πυρήνα στο οποίο εξωτερικοί παραγωγοί γράφουν ταυτόχρονα, και συντονίζει το επικοργαλικό ξύπνημα μέσω τριαπόσημου άκρου ύπνου.

Πάνω από τα κανάλια και τα συρτάρια εισερχομένων παρέχει δύο υποϋστήματα: το `SockDispatcher` κατανέμει τα ασύχνα (unbound) sockets που λαμβάνονται στην πλευρά ακρόασης στα πυρήνες βάσει φόρτου, το `SpawnHub` δημιουργεί συρτάρια εισερχομένων ανά πυρήνα και τα χωρίζει σε worker και client, ενώ το `SpawnClient::spawn_on` αποστέλλει `!Send` future σε καθορισμένο πυρήνα για εκτέλεση. Και οι δύο διαδρομές μεταβιβάζουν μόνο ιδιότητα (ownership) χωρίς να μοιράζονται κατάσταση εργασιών.

## Βασικά χαρακτηριστικά

- Καθυσταρημένη aloγή κατευθυνόμενου πλέγματος SPSC: το `MeshSpscMatrix::new(core_cnt, ring_cap)` aloγεί μόνο `core_cnt²` κεφαλές `CachePad<LazySpscRing<T>>`, τα πίνακες θέσεων aloγούνται κατά την πρώτη εγγραφή. Ζεύγη που δεν επικοινωνούν και μη χρησιμοποιούμενες διαγώνιοι δεν καταλαμβάνουν μνήμη θέσεων. Το `CachePad` είναι ευθυγραμμισμένο σε 128 bytes στους x86_64 και aarch64, ώστε γειτονικά κατευθυνόμενα ζεύγη να μην ανταγωνίζονται σε γραμμές μνήμης. Το πλέγμα είναι `!Sync`, το `split` απομονώνει μοναδικό `CoreEndpoint` ανά πυρήνα, το άκρο είναι `Send` αλλά `!Sync`, εξασφαλίζοντας ένα νήμα παραγωγού και ένα νήμα καταναλωτή ανά δακτύλιο.
- Επεμβατικό (intrusive) MPSC σύρταρι εισερχομένων: το `MpscInbox<T>` aloγεί ένα `#[repr(C)]` φάκελο ανά τιμή, ο κόμβος σύνδεσης βρίσκεται στο πεδίο μηδέν, άρα μια ενδομήνυση συνεπάγεται μία aloγή boxing και ένα lock-free `swap`. Η ενδομήνυση πρώτα αύξάνει τον μετρητή αναμονής και μετά δημοσιοποιεί τη σύνδεση, ώστε ο επαναέλεγχος του άκρου ύπνου να μην παραλείπει στοιχείο υπό σύνδεση, το `try_pop` στην πλευρά καταναλωτή, όταν συναντήσει `PopRes::Busy`, εφαρμόζει backoff χωρίς κενό κύκλωμα. Οι παραγωγοί γράφουν μέσω `MpscPush<'_, T>`, το σύρταρι παραμένει `!Sync`, επιβεβαιώνοντας τον περιορισμό μονού καταναλωτή.
- Ξύπνημα τριαπόσημου άκρου ύπνου: το `CoreWakeGate<R>` συντονίζει και τις δύο πλευρές με τρεις καταστάσεις: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Ο παραγωγός πρώτα δημοσιοποιεί το μήνυμα, εκτελεί `light_barrier` και διαβάζει την κατάσταση, μόνο το στενό άκρο `CORE_SLEEPING -> CORE_NOTIFIED` καλεί `RemoteWake` προς τον kernel. Ο καταναλωτής μέσω `prepare_sleep` εισέρχεται πρώτα σε ύπνο, εκτελεί `heavy_barrier`, επαναελέγχει την ουρά και επιτρέπει αναστολή μόνο αν δεν υπάρχει πραγματικά εργασία, μετά την επιστροφή από την αναστολή καλεί `finish_sleep`. Το `WakeMatrix<R>` διατηρεί ένα ανεξάρτητο cache-line-aligned gate ανά πυρήνα, μπορεί να δημιουργηθεί ανεξάρτητα με `new` ή να μοιράσει το `CoreState` του εκτελεστή μέσω `new_with_state`.
- Απομακρυσμένη εκτέλεση `!Send` future: οι περιορισμοί του `SpawnClient::spawn_on` είναι `F: AsyncFnOnce() -> T + Send + 'static` και `T: Send + 'static`, το περιβάλλον του closure και η έξοδος πρέπει να διασχίζουν νήματα, αλλά το future που κατασκευάζεται εντός του στόχου πυρήνα μπορεί να είναι `!Send`, να κατέχει `Rc`, `Cell`, `RefCell`. Ο πυρήνας στόχου εκτελεί το closure μετά την είσοδο του νήματος σε `CoreContext` και προγραμματίζει το future μέσω `try_spawn_local`. Το panic καταπίνεται και μετατράπεται σε `MeshError::TaskPanicked`. Το αποτέλεσμα επιστρέφει μέσω `RemoteJoinHandle<T>`, ο handle αυτός βασίζεται σε ατομικό slot μονής τιμής και μπορεί να περιμένει στον αρχικό πυρήνα, τρίτο πυρήνα ή εξωτερικό executor, η απόρριψη του handle απελευθερώνει μόνο την αναμονή χωρίς να ακυρώνει την εργασία.
- Κατανομή sockets: το `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ορίζει αριθμό πυρήνων, χωρητικότητα δακτυλίου, matrix ξυπνήματος και strategy επιλογής, το `split` παρέχει ένα `SockCorePort` ανά πυρήνα, κοινό `Arc<CoreLoadTable>` και `Arc<WakeMatrix<R>>`. Το `CoreLoadTable` διατηρεί ένα cache-line-aligned `AtomicU32` ανά πυρήνα, το `SelectPolicy::PowerOfTwo` εκτελεί μόνο δύο relaxed reads και επιλέγει στόχο σε σταθερό χρόνο, το `RoundRobin` χρησιμοποιεί ιδιωτικό cursor του port, το `LeastLoaded` σαρώνει γραμμικά. Κάθε κατανομή πρώτα κλείει μέσω `OwnedConnGuard::acquire` το slot φόρτου του στόχου, όταν ο δακτύλιος γεμίσει, ακυρωθεί ή κλείσει, η αναίρεση γίνεται αυτόματα κατά την αποδόμηση του φακέλου. Ο πυρήνας στόχος λαμβάνει `AdoptedSock<S>` μέσω `try_recv_from` ή `drain_inbox`, ο μετρητής φόρτου παραμένει κατά τη διάρκεια ζωής του socket, κατά την απελευθέρωση του guard ο μετρητής του πυρήνα μειώνεται κατά ένα και μηδενίζεται όταν δεν υπάρχουν άλλες συνδέσεις.

## Δομή μονάδων

- `src/lib.rs`: δηλώσεις μονάδων, re-exports ρίζας crate, τεκμηρίωση επίπεδου crate και παγκόσμιοι lint περιορισμοί.
- `src/error.rs`: κλάδοι αποτυχίας του `MeshError` και alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` και το άκρο `CoreEndpoint` ανά πυρήνα.
- `src/mpsc.rs`: `MpscInbox` και το handle παραγωγού `MpscPush`.
- `src/wake.rs`: τριαπόσημο άκρο του `CoreWakeGate` και `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` και slot επιστροφής μονής τιμής.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` και `SelectPolicy`.
- `examples/spawn_dispatch.rs`: πλήρες demo απομακρυσμένης εκτέλεσης `!Send` future και κατανομής sockets ανά πυρήνα.

## Παράδειγμα χρήσης

Το ακόλουθο πλήρες εκτελεστό παράδειγμα αντιστοιχεί στο `examples/spawn_dispatch.rs`:

```rust
//! Run a `!Send` future on a worker core and dispatch sockets across mesh cores.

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

/// Worker core that receives the remote spawn.
const SPAWN_CORE: usize = 0;

/// Sockets handed to the dispatcher.
const CONN_CNT: usize = 16;

/// Cores covered by the dispatcher.
const CORE_CNT: usize = 3;

/// Ring capacity: every dispatched socket fits without a queue-full rollback.
const RING_CAP: usize = CONN_CNT;

/// Jobs and tasks drained per worker turn.
const BUDGET: usize = 32;

/// Mock linear socket: not `Copy`, so dispatch moves it like a real descriptor.
struct MockUnboundSock {
  /// Unique identifier standing in for a file descriptor.
  fd_id: usize,
}

/// Deterministic peer address derived from the socket identifier.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wake handle backed by an unbounded channel.
///
/// A wake sent between the sleep recheck and the park stays queued, so the
/// worker never blocks on a notification that already happened.
#[derive(Clone)]
struct ParkWake {
  /// Signals the parked worker.
  tx: Sender<()>,
}

impl ParkWake {
  /// Creates a handle together with the receiver owned by the worker.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Creates a handle for a core that never parks.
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

/// Local task waker that unparks the awaiting thread.
struct ThreadWake {
  /// Thread blocked in `block_on`.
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

/// Drives `fut` on the calling thread until it completes.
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

/// Drains spawn jobs and local tasks for one core until `stop` is set.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` runs queued jobs, then rechecks the inbox and local queue
    // under the sleep gate's full barrier before arming the park.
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

/// Runs a `!Send` future on `SPAWN_CORE` and awaits its result.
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
    // The two `Rc<Cell>` locals make the future `!Send`; both are created and
    // used on the worker core, never on the calling thread.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Releasing the parked worker lets its loop observe the stop flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispatches mock sockets with power-of-two choices and checks load release.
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

  // Core 0 plays the acceptor: every socket is placed by the power-of-two
  // policy and moved through the directed ring of its target core.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Every port drains the sockets addressed to its own core.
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

  // Dropping the adopted sockets releases every guard and zeroes the table.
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

Υπάρχουν δύο συνηθισμένες προσεγγίσεις για την επικοργαλική επικοινωνία: κοινή παγκόσμια ουρά ή ανεξάρτητα κανάλια για κάθε ζεύγος πυρήνων. Η κοινή ουρά απαιτεί παγκόσμιο συγχρονισμό, όσο περισσότεροι πυρήνες τόσο βαρύτερος ο ανταγωνισμός, τα ανεξάρτητα κανάλια περιορίζουν τον ανταγωνισμό μεταξύ ενός ζεύγους πυρήνων αλλά η μνήμη θέσεων των `core_cnt²` δακτυλίων μπορεί να ξεπερνά κατά πολύ το πραγματικό όγκο επικοινωνίας. Το `hio_mesh` διατηρεί τον lock-free χαρακτήρα των ανεξάρτητων καναλιών ενώ καθυστερεί την aloγή θέσεων μέχρι την πρώτη εγγραφή: το σταθερό κόστος είναι `core_cnt²` κεφαλές δακτυλίων και `core_cnt` gates ξυπνήματος, το πραγματικό κόστος αυξάνεται με τα ενεργά κατευθυνόμενα ζεύγη. Ανέξοδα ζεύγη πυρήνων ούτε aloγούν θέσεις ούτε δημιουργούν ανταγωνισμό γραμμών μνήμης.

Ο σχεδιασμός του άκρου ύπνου αντιμετωπίζει την ασυμμετρία κόστους στις δύο πλευρές. Ο παραγωγός εκτελεί μία φορά `light_barrier` και μία ανάγνωση κατάστασης ανά μήνυμα, στόχος σε λειτουργία ή ήδη ενημερωμένο δεν ενεργοποιεί system call, ο καταναλωτής εκτελεί μία φορά `heavy_barrier` ανά αναστολή και ο επαναέλεγχος της ουράς μετά την είσοδο σε ύπνο κλείνει το παράθυρο απώλειας ξυπνήματος. Μόνο μήνυμα που διασχίζει πραγματικά το `CORE_SLEEPING -> CORE_NOTIFIED` καλεί το backend ξύπνημα, άρα η διαδρομή υψηλής ροής παραμένει σε user space και μόνο η διαδρομή ανεργίας πληρώνει το kernel cost. Τα gates γεμίζουν ανεξάρτητες γραμμές μνήμης ανά πυρήνα, η ενημέρωση από παραγωγό δεν απορροφά την κατάσταση ύπνου γειτονικών πυρήνων.

Η τοποθέτηση sockets χρησιμοποιεί δειγματική επιλογή δύο: κάθε φορά διαβάζονται μόνο τα relaxed counts δύο πυρήνων και επιλέγεται ο ελαφρύτερος, δεν απαιτείται παγκόσμιο lock ούτε ατομικό snapshot όλων των πυρήνων. Οι μετρητές του `CoreLoadTable` είναι ανεξάρτητοι, το αποτέλεσμα επιλογής είναι μόνο υποδείξις τοποθέτησης και όχι σημείο συγχρονισμού, η πραγματική ορθότητα εγγυάται από το `OwnedConnGuard`, γεμάτος δακτύλιος, ακύρωση ή κλείσιμο αναιρούνται ακριβώς κατά την αποδόμηση του φακέλου. Η κατάσταση του selector παραμένει στον πυρήνα του port, `PowerOfTwo` και `RoundRobin` σε σταθερό χρόνο, `LeastLoaded` σε γραμμικό scan.
