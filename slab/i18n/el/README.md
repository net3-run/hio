[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Το βασικό επίπεδο χαμηλής μνήμης του runtime του hio παρέχει στον μονοπύρηνο βρόχο συμβάντων τρεις δομές: μια εισδυτική αλυσίδα αναμονής, σελιδοποιημένες θυρίδες σε πτήση και έναν πίνακα που αποθηκεύει στην cache την κατάσταση ετοιμότητας των περιγραφέων.

Οι κλήσεις συστήματος που ολοκληρώνονται κρατούν το buffer και τις δομές της πλατφόρμας μέχρι την επιστροφή, αλλά η εργασία μπορεί να ακυρωθεί πρώτα· ο scheduler πρέπει επίσης να αδειάσει τους wakers με σειρά FIFO και να αφήσει στην πλευρά του χρήστη τα edge events που ο πυρήνας αναφέρει μόνο μία φορά. Και οι τρεις δομές ανήκουν σε έναν μόνο επεξεργαστικό πυρήνα και δεν μοιράζονται μεταξύ νημάτων.

## Βασικά χαρακτηριστικά

- Εισδυτική αλυσίδα αναμονής: το `LinkNode` καταλαμβάνει 16 bytes και εντοπίζεται από δείκτες εμπρός/πίσω και σταθερή μετατόπιση· η λίστα δεν κατέχει στοιχεία, το `DrainGuard` χρησιμοποιεί φρουρό (sentinel) για ασφαλή ως προς επανείσοδο FIFO εκκένωση, και οι callbacks μπορούν να συνεχίσουν να εισάγουν μετά τον φρουρό.
- Θυρίδα σε πτήση: το `InFlightSlot` είναι ακριβώς 64 bytes, το `SlotCtx` βρίσκεται στη μετατόπιση 0, και η δομή επικάλυψης της πλατφόρμας μπορεί να δώσει απευθείας τη διεύθυνση της θυρίδας στον πυρήνα.
- Ορφανό ωφέλιμο φορτίο: κατά την ακύρωση, ωφέλιμα φορτία μεγέθους έως 24 bytes και ευθυγράμμισης έως 8 bytes αποθηκεύονται ενσωματωμένα, τα υπόλοιπα σε κουτί· και τα δύο απελευθερώνονται μόνο όταν φτάσει η ολοκλήρωση, ενώ η καταστροφή παραμένει στον πυρήνα ιδιοκτήτη.
- Σελιδοποιημένος πίνακας: κάθε σελίδα 4KB, χωράει 64 θυρίδες, και δύο επίπεδα bitmap `u64` χρησιμοποιούν από μία `trailing_zeros` για να βρουν κενή σελίδα και κενή θυρίδα.
- Προσαρμοστική ανάκτηση: το `PagedSlab::reclaim_idle` χρησιμοποιεί ακέραιο EWMA για εκτίμηση του αριθμού ενεργών θυρίδων και ελευθερώνει μόνο σελίδες με πλήρη μάσκα.
- Πρόληψη ABA: η μέγιστη γενεά των σελίδων που ανακτώνται ανεβάζει μονοτονικά το `gen_floor`, οι νέες σελίδες ξεκινούν από υψηλότερη γενεά και μια καθυστερημένη ολοκλήρωση δεν θα βρει επαναχρησιμοποιημένη θυρίδα.
- Cache ετοιμότητας: το `ReadySlot` δεν υπερβαίνει τα 48 bytes, αποθηκεύει `ReadyMask`, τον αριθμό αναγνώσιμων bytes και τους wakers των πλευρών ανάγνωσης και εγγραφής· και η ανάκτηση τμήματος απαιτεί όλες οι θυρίδες να είναι κενές.
- Έλεγχος ζωτικότητας με μία σύγκριση: η θυρίδα τοποθετεί τη γενεά αυτούσια στα χαμηλά 32 bit μιας λέξης 64 bit, αφήνοντας το υψηλότερο bit ως σημαία ελεύθερης θέσης· κλειδιά που υπερβαίνουν το `GEN_MAX` απορρίπτονται εκ των προτέρων, μία σύγκριση αρκεί για να κριθεί η ζωτικότητα, κενές θυρίδες, αποσυρμένες θυρίδες και κενές καταχωρήσεις καταλόγου δεν ταιριάζουν με κανένα κλειδί, και ούτε καθυστερημένα συμβάντα ούτε πλαστά κλειδιά μπορούν να εισέλθουν.
- Cache πρόσφατης θυρίδας: η πιο πρόσφατα παραδομένη ή ελευθερωμένη θυρίδα, μαζί με τη διεύθυνση και το κλειδί, μένει στον πίνακα· η εγγραφή και η ακύρωσή της δεν διαβάζουν κατάλογο ούτε αγγίζουν bitmap· κατά το κλείσιμο μιας σύνδεσης χτυπιέται ακριβώς η γραμμή cache που προθερμάνθηκε όταν η σύνδεση έγινε δεκτή.
- Χωρίς εξωτερικές εξαρτήσεις: χρησιμοποιούνται μόνο η τυπική βιβλιοθήκη και οι δηλώσεις διάταξης του `hio_trait`, χωρίς εισαγωγή κλειδώματος, ατομικών (atomics) ή τύπων κοινής χρήσης μεταξύ πυρήνων.
- Διάταξη κατά τη μεταγλώττιση: οι κρίσιμες δομές σταθεροποιούν μέγεθος σε bytes και ευθυγράμμιση μέσω `assert_size!` και `assert_align!`.

## Διάταξη αρχείων

- `src/lib.rs`: εξαγωγές modules, όλοι οι δημόσιοι τύποι εισάγονται από τη ρίζα του crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` και `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64 bytes, κλειδιά γενεάς και πλαίσιο ορφανού ωφέλιμου φορτίου.
- `src/paged.rs`: σελίδες 4KB, δύο επίπεδα bitmap και ανάκτηση σε επίπεδο σελίδας.
- `src/ready.rs`: θυρίδες ετοιμότητας έως 48 bytes, κατάλογος τμημάτων και cache ετοιμότητας.
- `examples/slab_basic.rs`: πλήρες εκτελέσιμο παράδειγμα.

## Χρήση και διεπαφές

```rust
//! Exercises the three building blocks of `hio_slab`: an intrusive waiter
//! chain, a paged in-flight slab and an edge-triggered readiness table.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  READY_PER_SEG, ReadyMask, ReadyTable, SLOT_PER_PAGE, SlotState,
};

/// Payload larger than the 24-byte inline orphan cap and `!Send` through `Rc`.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// One waiter embedding a link node at a fixed offset.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// SAFETY: `node` keeps this byte offset for the whole life of a `Waiter`, and
// every linked waiter is held in a pinned `Box`, so it never moves.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Intrusive chain: pinned waiters push at the tail, the guard drains them in
  // FIFO order, and its drop unlinks the sentinel.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: the boxed waiter stays pinned for the whole drain and is linked
    // into this chain only once.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: the sentinel is pinned for the guard lifetime, starts unlinked, and
  // the list is never borrowed while the guard drops.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: the popped waiter is still owned by `waiter_li`, which outlives the
    // loop and keeps it pinned.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight slot: the standalone slot shows `arm`; the paged slab hands out a
  // generation-guarded key and reclaims a fully free page.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // A dropped future hands over a payload larger than the inline buffer. The
  // slot boxes it and releases it only when the kernel completion arrives.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    assert!(!slot.abandon(orphan));
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.alloc_byte_cnt(), 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );

  // Readiness table: an edge-triggered backend reports readiness once, so the
  // slot caches the mask and the readable byte hint until the caller clears it.
  let mut ready = ReadyTable::new();
  let key = ready.register();
  let mut cx = Context::from_waker(waker);
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  let (rd_waker, wr_waker) = ready.mark_ready(key, ReadyMask::READ, Some(256));
  assert!(rd_waker.is_some());
  assert!(wr_waker.is_none());
  assert_eq!(ready.take_rd_hint(key), Some(256));
  assert_eq!(ready.peek_rd_hint(key), Some(0));
  assert!(matches!(
    ready.poll_read(key, &mut cx),
    Poll::Ready(Some(mask)) if mask.has(ReadyMask::READ)
  ));
  assert!(ready.clear_ready(key, ReadyMask::READ));
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  assert!(ready.unregister(key));
  assert_eq!(ready.take_rd_hint(key), None);
  println!("readiness key retired cleanly");

  let mut key_li = Vec::new();
  for _ in 0..=READY_PER_SEG {
    key_li.push(ready.register());
  }
  assert_eq!(ready.live_seg_cnt(), 2);
  for key in key_li {
    assert!(ready.unregister(key));
  }
  assert_eq!(ready.reclaim_idle(), 1);
  assert_eq!(ready.live_seg_cnt(), 1);
  println!("ready segments live: {}", ready.live_seg_cnt());
}
```

Πλήρες παράδειγμα βλ. [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Διεπαφές

### Εισδυτική συνδεδεμένη λίστα

Το `LinkTarget` δηλώνει τη μετατόπιση σε bytes `NODE_OFFSET` του ενσωματωμένου `LinkNode`· μόλις μια τιμή μπει στην αλυσίδα πρέπει να διατηρεί σταθερή διεύθυνση, κάτι που το παράδειγμα πετυχαίνει με `Box` και pin.

Το `IntrusiveList<T>` δεν κατέχει στοιχεία, αλλά γράφει μόνο τους δείκτες κόμβων.

- `new` / `is_empty`: δημιουργία κενής αλυσίδας και έλεγχος κενού.
- `push_back` / `push_front`: εισαγωγή στην ουρά ή στην κεφαλή· ο καλών εγγυάται ότι ο στόχος είναι σταθερός και δεν έχει εισαχθεί σε άλλη αλυσίδα.
- `peek_front` / `peek_back`: ανάγνωση του πρώτου ή τελευταίου στόχου χωρίς αποσύνδεση.
- `pop_front` / `pop_back`: αποσύνδεση και επιστροφή του στόχου.
- `remove`: αφαίρεση συγκεκριμένου στόχου σε σταθερό χρόνο, επιστρέφει `false` όταν δεν είναι συνδεδεμένος.
- `detach_all`: αφαίρεση ολόκληρης της αλυσίδας σε σταθερό χρόνο, η αρχική αλυσίδα αδειάζει.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: ο φρουρός σηματοδοτεί στο τέλος της αλυσίδας το όριο εκκένωσης του τρέχοντος γύρου και εξάγονται μόνο στοιχεία πριν από αυτόν.

Το `DrainGuard::new` κρεμάει έναν φρουρό στο τέλος της αλυσίδας, το `pop_next` επιστρέφει διαδοχικά τα στοιχεία πριν από τον φρουρό· κατά την καταστροφή του guard αφαιρείται ο φρουρός. Κατά την εκκένωση, τα callbacks μπορούν μόνο να κάνουν `push_back` ή `remove`, τα νέα στοιχεία πέφτουν μετά τον φρουρό και δεν παρατείνουν τον τρέχοντα γύρο.

### Θυρίδες σε πτήση

Το `SlotState` είναι `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` και `OrphanNotif`.

Το `InFlightSlot` έχει σταθερό μέγεθος 64 bytes· κατάσταση και σημαία ορφανού συμπιέζονται στο ίδιο byte.

- `new`: δημιουργεί κενή θυρίδα με τη δεδομένη γενεά.
- `arm`: η θυρίδα περνά από ελεύθερη σε `Submitted` και καταγράφει τύπο λειτουργίας και βοηθητικές σημαίες.
- `register_waker` / `complete` / `complete_notif`: καταχώριση waker και εφαρμογή ολοκλήρωσης· η διφασική λειτουργία περνά πρώτα σε `PendingNotif` και ξυπνά μόνο όταν ολοκληρωθεί η δεύτερη φάση.
- `take_result`: μετά την ολοκλήρωση παίρνει τον κωδικό αποτελέσματος και τη σημαία ολοκλήρωσης.
- `abandon`: όταν η εργασία απορρίπτεται, παραδίδει το ωφέλιμο φορτίο· φορτία μεγέθους έως 24 bytes και ευθυγράμμισης έως 8 bytes αποθηκεύονται ενσωματωμένα, τα υπόλοιπα σε κουτί, και καταστρέφονται μόνο όταν φτάσει η ολοκλήρωση· επιστροφή `true` σημαίνει ότι η θυρίδα μπορεί να ελευθερωθεί αμέσως.
- `abandon_keep_ctx`: όταν ο πυρήνας κατέχει ακόμη τη δομή επικάλυψης του context, αλλάζει μόνο την κατάσταση και δεν γράφει το ωφέλιμο φορτίο.
- `reset_free`: καθαρίζει τη θυρίδα και προχωρά τη γενεά· όταν η γενεά εξαντληθεί, αναφέρει ότι δεν είναι επαναχρησιμοποιήσιμη.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: ανάγνωση κατάστασης, σημαιών και γενεάς.
- `ctx_raw_ptr` / `raw_ctx_ptr`: λήψη της ακατέργαστης διεύθυνσης του context· τα `gen_raw` / `is_free_raw` διαβάζουν γενεά και κατάσταση ελεύθερης θέσης χωρίς να δημιουργούν αναφορά.

Το `SlotCtx` είναι ένωση 32 bytes, με μετατόπιση 0 να συμπίπτει με τη διεύθυνση της θυρίδας.

- `empty` / `is_inline`: δημιουργία κενού context και έλεγχος αν το ωφέλιμο φορτίο μπορεί να αποθηκευτεί ενσωματωμένα.
- `raw_ptr`: η ακατέργαστη προβολή 32 bytes που δίνεται στην πλατφόρμα.
- `store_orphan` / `drop_orphan`: εγγραφή ορφανού ωφέλιμου φορτίου και εγκατάσταση καταστροφέα, ή απελευθέρωσή του στον πυρήνα ιδιοκτήτη.

Το `SlotKey` αποτελείται από `idx` και `r#gen`, ενώ τα `encode` / `decode` μετατρέπουν μεταξύ λέξης 64 bit και κλειδιού. Το `CompleteAction` είναι `None`, `Wake` και `ReleaseSlot`.

### Σελιδοποιημένος πίνακας

Το `PagedSlab` διαχειρίζεται 64 θυρίδες σε πτήση με σελίδες 4KB· το `SLOT_PER_PAGE` είναι ο αριθμός θυρίδων ανά σελίδα, το `Page` είναι ο τύπος διάταξης σελίδας και ελέγχεται κατά τη μεταγλώττιση ότι είναι 4096 bytes και ευθυγραμμισμένο στα 4096.

- `new` / `with_min_keep_page`: δημιουργία πίνακα και ορισμός του ελάχιστου αριθμού σελίδων προς διατήρηση.
- `alloc` / `free`: δέσμευση φορτωμένης θυρίδας και επιστροφή κλειδιού, ή απελευθέρωση με κλειδί· θυρίδες με εξαντλημένη γενεά αποσύρονται και δεν επιστρέφουν πλέον στο bitmap ελεύθερων.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: λήψη ακατέργαστου δείκτη, κοινής προβολής ή αποκλειστικής προβολής με κλειδί· παρωχημένο κλειδί επιστρέφει `None`.
- `reclaim_idle`: δέχεται μονότονο ρολόι νανοδευτερολέπτων, απελευθερώνει πλήρως κενές σελίδες με βάση τον στόχο EWMA και επιστρέφει τον αριθμό σελίδων.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: αριθμός ενεργών θυρίδων, ενεργών σελίδων, δεσμευμένων bytes και αφετηρία γενεάς νέας σελίδας.

### Πίνακας ετοιμότητας

Το `ReadyTable` αποθηκεύει καταστάσεις περιγραφέων σε τμήματα 64 θυρίδων· το `READY_PER_SEG` είναι ο αριθμός θυρίδων ανά τμήμα.

- `new` / `with_min_keep_seg`: δημιουργία πίνακα και ορισμός του ελάχιστου αριθμού τμημάτων προς διατήρηση.
- `register` / `unregister`: καταχώριση περιγραφέα και επιστροφή `ReadyKey`, ή ακύρωση με κλειδί και προώθηση της γενεάς· οι πιο πρόσφατα ελευθερωμένες θυρίδες παραδίδονται πρώτες, ενώ οι υπόλοιπες παίρνουν τη χαμηλότερη ελεύθερη θυρίδα.
- `mark_ready`: συνδυάζει bits ετοιμότητας και υπόδειξη αναγνώσιμων bytes, επιστρέφοντας τους wakers που ξυπνήθηκαν στις πλευρές ανάγνωσης και εγγραφής.
- `take_rd_hint` / `peek_rd_hint`: αφαίρεση ή ανάγνωση της υπόδειξης αναγνώσιμων bytes· παρωχημένο κλειδί επιστρέφει `None`.
- `poll_read` / `poll_write`: αν είναι έτοιμο, επιστρέφει τη μάσκα από την cache, αλλιώς καταχωρεί τον τρέχοντα waker και επιστρέφει `Pending`· παρωχημένο κλειδί επιστρέφει `Ready(None)`.
- `clear_ready`: αφαιρεί συγκεκριμένα bits ετοιμότητας· όταν καθαρίζει το bit αναγνωσιμότητας, απορρίπτει ταυτόχρονα την υπόδειξη bytes.
- `reclaim_idle`: απελευθερώνει πλήρως κενά τμήματα και επιστρέφει τον αριθμό τους· τμήματα που περιέχουν αποσυρμένες θυρίδες διατηρούνται.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: ακατέργαστος δείκτης και στατιστικά ενεργών στοιχείων.

Το `ReadyMask` είναι κλειστό σύνολο 4 bits (αποθηκεύεται ως `u8`), με σταθερά bits `EMPTY`, `READ`, `WRITE`, `EOF` και `ERR`· το `from_raw` απορρίπτει άγνωστα bits, ενώ τα `raw`, `is_empty`, `has`, `has_any`, `union` και `without` παρέχουν πράξεις bit και υλοποιούν επιπλέον τα `BitOr`, `BitOrAssign` και `BitAnd`.

Το `ReadyKey` αποτελείται από `idx` και `r#gen`, ενώ τα `encode` / `decode` μετατρέπουν μεταξύ λέξης 64 bit και κλειδιού. Η γενεά δεν υπερβαίνει το `GEN_MAX` (2³¹ − 1)· θυρίδες που φτάνουν στο όριο αποσύρονται και δεν παραδίδονται πλέον. Το `ReadySlot` παρέχει `new`, `r#gen`, `rd_hint` και `ready_mask`.
