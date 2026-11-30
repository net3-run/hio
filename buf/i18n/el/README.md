[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Το βασικό επίπεδο buffer του runtime hio παρέχει, για έναν μονοπύρηνο βρόχο συμβάντων, ευθυγραμμισμένη αποθήκευση, συμπαγείς προβολές, μη ατομικούς τοπικούς κατόχους, μια δεξαμενή μπλοκ σελίδων με ευθυγράμμιση σελίδας, καθώς και συνδυαστές ανάγνωσης/εγγραφής χωρίς boxing.

Οι κλήσεις ανάγνωσης/εγγραφής τύπου ολοκλήρωσης δεν επιτρέπουν στο επίπεδο χρήστη να αφήσει αποκλειστικό δείκτη όσο ο πυρήνας κρατά το buffer· μετά την επιστροφή το buffer πρέπει να επιστραφεί όπως ήταν. Η `hio_buf` κωδικοποιεί αυτούς τους περιορισμούς σε τύπους: η διεύθυνση είναι σταθερή για όλη τη διάρκεια ζωής, η κυριότητα παραδίδεται ολόκληρη και ξαναχτίζεται, και σε αποτυχία ή ακύρωση δεν διαρρέει καμία δέσμευση.

## Βασικά χαρακτηριστικά

- Η παράδοση δεν αφήνει ψευδώνυμα: το token κρατά ολόκληρο τον ιδιοκτήτη του μπλοκ, και κατά τη χρήση από τον πυρήνα δεν υπάρχουν αιωρούμενες αναφορές.
- Σταθερή διεύθυνση: το inline φορτίο προάγεται σε κοινόχρηστο μπλοκ πριν παραδοθεί στον πυρήνα· η μετακίνηση του token δεν ακυρώνει τον δείκτη.
- Συμπαγής προβολή: οι μετατοπίσεις αποθηκεύονται ως `u32`, και οι επαναλαμβανόμενοι τεμαχισμοί δεν δεσμεύουν ξανά μνήμη.
- Μη ατομική καταμέτρηση: σε έναν μόνο πυρήνα CPU ο αριθμός ιδιοκτητών διατηρείται με συνηθισμένους ακέραιους, παρακάμπτοντας ατομικές εντολές.
- Μηδενική αντιγραφή με pooling: η κατάψυξη μεταβιβάζει μόνο κυριότητα· το μπλοκ επιστρέφεται όταν απελευθερωθεί η τελευταία προβολή.
- Ανάκτηση ελεύθερου χώρου: ανάλογα με το ενεργό υψηλό σημείο αποφασίζεται αν θα γίνει unmap ή αν θα απορριφθούν επί τόπου οι σελίδες που παραμένουν στη μνήμη.
- Σε αποτυχία το buffer δεν χάνεται: ο συνδυαστής επιστρέφει το σφάλμα μαζί με το buffer.
- Προαιρετικό `bytes`: παρέχει περιτυλίγματα για `Bytes` και `BytesMut`.

## Διάταξη αρχείων

- `src/lib.rs`: εξαγωγές μονάδων· όλοι οι δημόσιοι τύποι εισάγονται από τη ρίζα του crate.
- `src/error.rs`: το `BufError` και η μετατροπή σε `io::Error`.
- `src/sys.rs`: ιδιωτικές κλήσεις συστήματος, υπόδειξη μεγάλων σελίδων, χαρτογράφηση και απελευθέρωση μπλοκ σελίδων, απόρριψη σελίδων που παραμένουν στη μνήμη.
- `src/raw.rs`: `IoPair`, καθώς και `ByteBuf` και `ByteBufMut` κάτω από την προαιρετική εξάρτηση `bytes`.
- `src/aligned.rs`: `ALIGN_4K` και `AlignedBuf`.
- `src/slice.rs`: `Slice` και τα χαρακτηριστικά επέκτασης τεμαχισμού για τις δύο πλευρές ανάγνωσης/εγγραφής `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` και τα tokens `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` και `CLASS_CNT`.
- `src/comb.rs`: τέσσερα χαρακτηριστικά συνδυαστών, καθώς και `copy_managed` και `copy_managed_pooled`.
- `examples/buf_basic.rs`: πλήρες εκτελέσιμο παράδειγμα.

## Χρήση και διεπαφή

```rust
//! Walks the core of `hio_buf`: aligned storage and compact views, non-atomic
//! local owners, a page-aligned arena pool, and the rental stream combinators,
//! all driven by a tiny single-file executor over fragmented mock transports.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// Drives `fut` to completion on the current thread.
///
/// Every mock transport below finishes without waiting for a wake-up, so one
/// busy loop is enough.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmented source: one `read` hands out at most `frag` bytes.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    let head = buf.as_uninit().as_mut_ptr().cast::<u8>();
    // SAFETY: `take` readable bytes start at `pos` inside the payload, and the
    // destination holds `buf_cap()` writable bytes.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: the copy above initialized exactly the first `take` bytes.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// Fragmented sink: one `write` accepts at most `frag` bytes.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: the split wrote one live entry per owned buffer, and `take`
      // stays inside that readable span.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` is the one un-restored token of this call.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: `fill_buf` lends a window of at most `frag` bytes.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // Aligned storage and compact views. `slice_mut` opens a writable window,
  // `read_exact` fills it, `into_inner` returns the owner, and `slice` then
  // reads the initialized prefix without a second allocation.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Two owned buffers become one scatter/gather vector for a single call.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Local owners. A frozen prefix and the frozen tail share one allocation,
  // slicing costs no copy, and the block is recovered once it is the sole
  // owner.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // Arena pool. One block of the smallest fitting class is filled by a
  // fragmented read and frozen without copying; the block returns when the
  // frozen view drops, and the idle arena is unmapped on the next trim.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // Rental combinators. `read_exact` fills a fragmented source, `write_all`
  // drains a fragmented sink, and `copy_managed_pooled` moves a managed
  // reader's windows through one pooled block.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

Πλήρες εκτελέσιμο παράδειγμα βλ. [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Διεπαφή

### Ευθυγραμμισμένη αποθήκευση

Η αρχική διεύθυνση του `AlignedBuf` είναι ευθυγραμμισμένη με `ALIGN_4K` (4096 bytes), η δομή καταλαμβάνει 24 bytes και χρησιμοποιείται για άμεση ανάγνωση/εγγραφή· κατέχει αποκλειστικά ολόκληρη τη δέσμευση, μπορεί να μετακινηθεί μεταξύ νημάτων, αλλά δεν μοιράζεται εγγράψιμα bytes.

- `try_with_cap` / `with_cap`: δεσμεύει `cap` bytes, με ορατό μήκος μηδέν· όταν η διάταξη δεν μπορεί να αναπαρασταθεί, το πρώτο επιστρέφει `BufError::CapOverflow`, ενώ το δεύτερο πανικοβάλλεται απευθείας.
- `with_zeroed`: δεσμεύει `cap` bytes και τα αρχικοποιεί σε μηδέν· το ορατό μήκος ισούται με τη χωρητικότητα.
- `from_slice`: δεσμεύει και αντιγράφει το `src`· το ορατό μήκος ισούται με το μήκος του slice.
- `cap` / `len` / `is_empty`: χωρητικότητα, ορατό μήκος και έλεγχος κενού.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: διεύθυνση πρώτου byte και ορατό πρόθεμα.
- `clear` / `truncate` / `set_len`: απόκρυψη όλων των bytes, περικοπή, ρύθμιση ορατού μήκους· το `set_len` είναι `unsafe` και, όταν υπερβαίνει τη χωρητικότητα, κόβεται στη χωρητικότητα.
- `hint_hugepage`: ζητά από τον πυρήνα να υποστηρίξει τη δέσμευση με μεγάλες σελίδες· `false` σημαίνει ότι δεν υποστηρίζεται, απορρίφθηκε ή δεν υπάρχουν bytes για υπόδειξη.

Η κενή τιμή χρησιμοποιεί έναν αιωρούμενο δείκτη με διεύθυνση `ALIGN_4K`, και ένα slice μηδενικού μήκους παραμένει νόμιμο· τα `Deref`, `AsRef` και `AsMut` δείχνουν όλα στο ορατό πρόθεμα. Το token `IoBuf` είναι διεύθυνση, χωρητικότητα και μήκος· το `IoBufMut` παραδίδει επιπλέον ολόκληρη τη χωρητικότητα στον πυρήνα.

### Συμπαγής προβολή

Το `Slice<B>` διατηρεί `start..end` πάνω από το υποκείμενο buffer· οι δύο μετατοπίσεις συμπιέζονται σε `u32`, ώστε το `Slice<Vec<u8>>` να είναι ακριβώς 32 bytes και ο επαναλαμβανόμενος τεμαχισμός να μη δεσμεύει μνήμη.

- `Slice::new` / `new_mut`: ελέγχουν το εύρος αντίστοιχα ως προς το αρχικοποιημένο πρόθεμα και την εγγράψιμη χωρητικότητα· εκτός ορίων επιστρέφουν `BufError::SliceOutOfBound`, και αν η μετατόπιση τέλους δεν χωρά σε `u32` επιστρέφουν `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: ανακτούν ή δανείζονται τον ιδιοκτήτη· τα δύο τελευταία βγαίνουν από την προβολή.
- `start` / `end` / `range`: απόλυτες μετατοπίσεις της προβολής μέσα στο υποκείμενο buffer.
- `sub_slice` / `sub_slice_mut` / `flatten`: συνεχίζουν τον τεμαχισμό ή συγχωνεύουν δύο επίπεδα προβολής σε ένα.
- `IoBufExt::try_slice` / `slice`: κόβουν μια προβολή για κάθε buffer μόνο για ανάγνωση· το `slice` πανικοβάλλεται όταν βγαίνει εκτός ορίων.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: κόβουν μια εγγράψιμη προβολή για κάθε εγγράψιμο buffer.

Το `Slice` υλοποιεί `IoBuf`, `IoBufMut` και `SetLen`: κατά την αποδόμηση μετατοπίζει τη διεύθυνση του υποκείμενου buffer στην αρχή της προβολής, το token κρατά ολόκληρη τη δέσμευση, και κατά την επανασύνθεση ξαναχτίζει την ίδια προβολή από το token.

### Διάνυσμα δύο τμημάτων

Το `IoPair<A, B>` είναι μια δυάδα δύο buffers, με δημόσια πεδία· μία κλήση αρκεί για να υποβληθούν και τα δύο τμήματα.

- `new` / `into_inner`: τυλίγει και ανακτά τους δύο ιδιοκτήτες.
- `IoVecBuf`: το `vec_len` είναι πάντα 2, το `total_len` είναι το άθροισμα των δύο αρχικοποιημένων μηκών, και το `into_raw_vec` γράφει το πολύ δύο καταχωρήσεις.
- `IoVecBufMut`: το `total_cap` είναι το άθροισμα των δύο χωρητικοτήτων, το `into_raw_mut_vec` γράφει το πολύ δύο εγγράψιμες καταχωρήσεις, και το `set_vec_len` γεμίζει πρώτα το πρώτο τμήμα και μετά δεσμεύει το δεύτερο.

Αφού αποδομηθεί ο πρώτος buffer, ένας guard κρατά πρώτα το token· αν η αποδόμηση του δεύτερου πανικοβάλλει, ο guard επαναφέρει τον πρώτο, χωρίς διαρροή ούτε διπλή απελευθέρωση.

### Τοπικός ιδιοκτήτης

Τα `LocalBuf` και `LocalBufMut` ανήκουν μόνο σε έναν πυρήνα CPU· η μέτρηση αναφορών βρίσκεται σε `Cell<u32>` και ο τύπος σημειώνεται ως ούτε `Send` ούτε `Sync`.

`LocalBuf` έχει τρεις τρόπους αποθήκευσης: φορτίο που δεν υπερβαίνει τα 23 bytes (`INLINE_CAP`) αποθηκεύεται στην ίδια την τιμή· στατικό φορτίο δανείζεται μέσω `&'static [u8]`· μεγαλύτερο φορτίο τοποθετείται σε κοινό μπλοκ. Τα κοινά μπλοκ έχουν δύο τύπους κεφαλής: στα συνηθισμένα μπλοκ, τα 16 bytes `RcShared` και το φορτίο βρίσκονται στην ίδια 할όγηση, ενώ το αποκομμένο κεφάλι `DetachedShared` εκχωρείται ξεχωριστά και δείχνει σε γυμνό μπλοκ ακριβών διαστάσεων. Μόνο το `LocalBuf` υλοποιεί το `Clone`: τα ενσωματωμένα φορτία αντιγράφονται byte-by-byte, τα στατικά φορτία μοιράζονται, και ο αριθμός αναφοράς των κοινών μπλοκ αυξάνεται κατά ένα.

- `new` / `from_static`: κενές τιμές δεν δεσμεύουν· στατικά φορτία δεν αντιγράφονται.
- `copy_from_slice`: αντιγράφει το φορτίο σε ενσωματωμένη τιμή ή συνηθισμένο κοινό μπλοκ.
- `from_vec`: φορτίο που δεν υπερβαίνει το `INLINE_CAP` αντιγράφεται inline· μεγαλύτερο φορτίο αναλαμβάνει απευθείας την 할όγηση στη στοίβα του `Vec`, χωρίς αντιγραφή ούτε επανα할όγηση· το άδειο διάνυσμα επεξεργάζεται ως συνηθισμένη αντιγραφή και αυτοαπελευθερώνεται.
- `len` / `is_empty` / `as_slice`: ορατά bytes.
- `slice`: τα inline φορτία αντιγράφονται σε νέα inline τιμή· τα στατικά και τα κοινόχρηστα μπλοκ μοιράζονται με μηδενική αντιγραφή, και για κοινόχρηστο μπλοκ πρώτα αυξάνεται ο μετρητής κατά ένα και μετά προωθείται ο δείκτης.
- `split_to` / `split_off`: χωρίζουν τα ορατά bytes σε δύο στο καθορισμένο σημείο· για κοινόχρηστο μπλοκ απλώς αυξάνουν την αναφορά και μετακινούν τον δείκτη, ενώ τα inline φορτία αντιγράφονται επί τόπου.
- `try_into_mut`: επιτυχάνει μόνο όταν το φορτίο είναι συνηθισμένο κοινό μπλοκ ή μπλοκ αποκομμένου κεφαλιού με `ref_cnt == 1`· inline, στατικό, που έχει ακόμα άλλους ιδιοκτήτες, και μπλοκ από pool επιστρέφονται ως έχουν. Στα μπλοκ αποκομμένου κεφαλιού, το κεφάλι αποκόπτεται ταυτόχρονα, αποκαθιστώντας γυμνό γραφίμενο buffer με την αρχική βάση και χωρητικότητα. Με επιτυχία, για `len > 0` όλο το διάστημα από `ptr` μέχρι το τέλος του μπλοκ είναι γραφίμενο, για `len == 0` το αρχικό τμήμα αποδεσμεύεται απευθείας.

Το `IoBuf::into_raw` του `LocalBuf` προάγει πρώτα τα μη κενά inline φορτία σε κοινόχρηστο μπλοκ, ώστε η μετακίνηση του token να μην ακυρώνει τη διεύθυνση που παραδόθηκε στον πυρήνα· τα κενά inline επιστρέφουν αιωρούμενη διεύθυνση μηδενικού μήκους. Το token `LocalRaw` κρατά ολόκληρη την αρχική τιμή, και το `from_raw` την ανακτά απευθείας.

`LocalBufMut` δεν έχει inline path και δεν υλοποιεί `Clone`: το `with_cap` εκχωρεί απευθείας γυμνό μπλοκ ακριβώς `cap` bytes χωρίς κεφάλι όταν `cap > 0`, χωρίς κανένα κεφάλι, οπότε ένα αίτημα 4 KiB ταιριάζει ακριβώς στην κλάσα μεγέθους 4 KiB του allocators· το `cap == 0` δεν εκχωρεί, όπως και το `new`. Ο αποκλειστικός destructor απελευθερώνει το γυμνό μπλοκ απευθείας.

- `len` / `cap` / `is_empty` / `remaining_mut`: ορατό μήκος, χωρητικότητα, έλεγχος κενού και υπόλοιπο εγγράψιμου χώρου.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: ανάγνωση/εγγραφή των ορατών bytes και ρύθμιση μήκους· το `set_len` είναι `unsafe`.
- `clear`: κρύβει όλα τα bytes και, όταν είναι ο μόνος ιδιοκτήτης, επιστρέφει το ελεύθερο αρχικό τμήμα στο κεφάλι του μπλοκ στη χωρητικότητα· τα μπλοκ αποκομμένου κεφαλιού αποκομίζουν ταυτόχρονα το κεφάλι, αποκαθιστώντας κατάσταση χωρίς κεφάλι.
- `reserve`: δεν εκχωρεί όταν η υπολειπόμενη χωρητικότητα επαρκεί· όταν είναι ο μόνος ιδιοκτήτης και ολόκληρο το μπλοκ αρκεί, μετακινεί το αρχικό τμήμα πίσω στο κεφάλι του μπλοκ και αποδεσμεύει το αρχικό τμήμα· αλλιώς εκχωρεί νέο γυμνό μπλοκ, με χωρητικότητα ίση με το μέγιστο του `len + additional`, του `GROW_MIN` (64) και του διπλασίου της προηγούμενης χωρητικότητας, και στη συνέχεια αντιγράφει το αρχικό τμήμα.
- `put_slice` / `put_u8`: εξασφαλίζουν πρώτα χώρο και μετά προσθέτουν.
- `split_to_frozen` / `freeze`: παγώνει τα πρώτα `at` bytes ή ολόκληρο το τμήμα σε ανάγνωση-μόνο `LocalBuf`, μοιράζοντας το ίδιο μπλοκ με την μεταβλητή τιμή με μη-επικαλυπτόμενες εκτάσεις· τα γυμνά μπλοκ λαμβάνουν αποκομμένο κεφάλι κατά την πρώτη κοινή χρήση, το `freeze` για φορτίο που δεν υπερβαίνει το `INLINE_CAP` αλλάζει σε inline αντιγραφή και απελευθερώνει το γυμνό μπλοκ.

Το `LocalMutRaw` είναι το token που παραδίδεται στον πυρήνα· το `into_raw` του `LocalBufMut` παραδίδει το ορατό πρόθεμά του, ενώ το `into_raw_mut` παραδίδει ολόκληρη τη χωρητικότητα.

### Δεξαμενή μπλοκ σελίδων

Το `SizeClass` είναι πέντε κατηγορίες μεγέθους μπλοκ· το `CLASS_CNT` είναι 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: τα `block_size` είναι αντίστοιχα 1, 2, 4, 16 και 64 KB.
- `block_per_arena`: για τις τρεις πρώτες κατηγορίες, κάθε περιοχή μπλοκ σελίδων έχει 64 μπλοκ· το `K16` έχει 32 και το `K64` έχει 16.
- `arena_byte_len`: το μέγεθος μπλοκ επί τον αριθμό μπλοκ· είναι πάντα πολλαπλάσιο των 4KB.
- `for_size`: η μικρότερη κατηγορία που μπορεί να χωρέσει αυτό το μέγεθος· επιστρέφει `None` για μηδέν ή πάνω από 64 KB.

Το `PoolCfg` περιγράφει την πολιτική ανάκτησης· το `new` από προεπιλογή δεν διατηρεί περιοχές μπλοκ σελίδων, και ανακτά μόνο μετά από δύο συνεχόμενα idle ticks.

- `with_min_keep_arena` / `min_keep_arena`: ο ελάχιστος αριθμός περιοχών μπλοκ σελίδων που διατηρούνται ανά κατηγορία όταν είναι ελεύθερη.
- `with_idle_tick_min` / `idle_tick_min`: πόσα συνεχόμενα idle ticks πρέπει να περάσουν πριν επιτραπεί η ανάκτηση.

`BufPool` κατέχει πέντε επίπεδα περιοχών σελίδων-μπλοκ εντός ενός πυρήνα, κάθε περιοχή σελίδων-μπλοκ χαρτογραφείται απευθείας από τον πυρήνα, η κατάσταση των μπλοκ συμπιέζεται σε διάγραμμα bits `u64`: τα διαθέσιμα bits των πρώτων 64 περιοχών σελίδων-μπλοκ είναι ενσωματωμένα στον βάρεο, τα περισσότερα μπαίνουν σε συμπληρωματικό διάγραμμα bits. Η 할όγηση και η επιστροφή είναι inline θερμές διαδρομές· κατά την επιστροφή, μόνο όταν μια περιοχή σελίδων-μπλοκ αλλάζει από πλήρη σε με ελεύθερο μπλοκ γράφεται bit διαθεσιμότητας, στις υπόλοιπες περιπτώσεις το διάγραμμα bits δεν αγγίζεται. Η κατάσταση του βαρέου βρίσκεται σε `UnsafeCell`, κάθε λειτουργία λαμβάνει αποκλειστικό δανεισμό μόνο μία φορά εντός της ίδιας κλήσης και τερματίζει άμεσα, όύτε παράγει σύγκρουση δανεισμού όύτε δεν επιβαρύνεται με τους runtime ελέγχους του `RefCell`· το `handle_cnt` τοποθετείται ως πρώτο πεδίο της δομής, μοιράζοντας την πρώτη γραμμή cache με τον αριθμό `Rc` και το θερμό πεδίο του πρώτου βαρέου, η διαδρομή επιστροφής το διαβάζει πρώτο και μετά αποφασίζει αν θα αγγίξει τη κατάσταση διαθεσιμότητας.

- `new` / `with_cfg` / `cfg`: δημιουργούν τη δεξαμενή και διαβάζουν ή ορίζουν την πολιτική.
- `alloc` / `alloc_for`: δανείζουν μπλοκ της καθορισμένης κατηγορίας ή του ελάχιστου μεγέθους που το χωρά· το δεύτερο επιστρέφει `None` για μηδέν ή υπερβολικά μεγάλα μεγέθη.
- `trim_idle_rss`: δέχεται μονότονη μέτρηση σε νανοδευτερόλεπτα, εκτιμά το υψηλό σημείο με ακέραιο εκθετικά σταθμισμένο κινούμενο μέσο όρο, κάνει unmap στις ελεύθερες περιοχές μπλοκ σελίδων ή απορρίπτει επί τόπου τις σελίδες που παραμένουν στη μνήμη, και επιστρέφει την ποσότητα που ανακτήθηκε.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: ενεργά μπλοκ, χαρτογραφημένες περιοχές μπλοκ σελίδων και χαρτογραφημένα bytes.
- Το clone αυξάνει μόνο τον μετρητή χειριστών· όταν απελευθερωθεί ο τελευταίος χειριστής, μια εντελώς ελεύθερη περιοχή μπλοκ σελίδων κάνει αμέσως unmap, ενώ μια απασχολημένη περιοχή μπλοκ σελίδων απελευθερώνεται μόνη της όταν επιστραφεί το τελευταίο μπλοκ.
- Υλοποιεί το `ReclaimHook`· το `on_reclaim` προωθείται στο `trim_idle_rss`.

Το `PooledBuf` είναι ένα δανεισμένο εγγράψιμο μπλοκ· η καταστροφή, το πάγωμα ή η απελευθέρωση του token επιστρέφουν το μπλοκ στην περιοχή μπλοκ σελίδων.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: ορατό μήκος, μέγεθος μπλοκ, κατηγορία και ρύθμιση μήκους.
- `as_slice` / `as_mut_slice` / `set_len`: ορατά bytes και ρύθμιση μήκους `unsafe`.
- `freeze`: παγώνει τα ορατά bytes σε `LocalBuf` και αντικαθιστά την κεφαλίδα με κεφαλίδα μπλοκ που έχει προσαρμοσμένο callback απελευθέρωσης· ακόμη και αν απελευθερωθούν όλοι οι χειριστές της δεξαμενής, όταν καταστραφεί η τελευταία προβολή το μπλοκ επιστρέφεται στη σωστή περιοχή μπλοκ σελίδων· οι κενές τιμές επιστρέφονται απευθείας.
- Υλοποιεί `IoBuf`, `IoBufMut` και `SetLen`· το token `PooledRaw` κρατά ολόκληρο το μπλοκ.

### Συνδυαστές

Τα `ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` και `WriteAtRentExt` υλοποιούνται αυτόματα για όλα τα αντίστοιχα streams και επιστρέφουν γηγενή `impl Future`, χωρίς boxing.

- `read_exact`: γεμίζει το `0..buf_cap()`. Η πρώτη διαδρομή παραδίδει απευθείας το buffer στη ροή χωρίς περιβόλιμα `Slice`, επιστρέφει μόλις γεμίσει, μόνο μερική ανάγνωση ή `Interrupted` οδηγεί σε βρόχο συνέχισης· μηδενική χωρητικότητα επιτυγχάνει άμεσα, υπερβάν του `u32::MAX` απορρίπτεται πριν την παράδοση· πρόωρο τέλος πηγής αναφέρει `UnexpectedEof`, ροή που μικραίνει το buffer αναφέρει `InvalidData`.
- `write_all`: γράφει ολόκληρο το πρωτοκολλημένο αρχικό τμήμα. Η πρώτη διαδρομή παραδίδει επίσης απευθείας το buffer, επιστρέφει μόλις γραφεί όλο σε μία· αν ο δέκτης δεν δεχτεί κανένα byte, αναφέρει `WriteZero`.
- `write_vec_all`: γράφει ολόκληρο το διάνυσμα σύμφωνα με το `total_len`· μετά από μερική εγγραφή, ένας εσωτερικός δείκτης κρύβει τα bytes που έγιναν δεκτά, ώστε ο επόμενος γύρος να συνεχίσει από τη σωστή θέση.
- `read_exact_at`: διαβάζει διαδοχικά με τοποθέτηση από το `off` χρησιμοποιώντας `&self`, και η μετατόπιση προχωρά μαζί με την πρόοδο· αν το άθροισμα των μετατοπίσεων υπερβεί το `u64`, επιστρέφεται `BufError::OffsetOverflow`.
- `write_all_at`: γράφει με τοποθέτηση αποκλειστικά χρησιμοποιώντας `&mut self`, για να αποφεύγεται η αλληλοπλοκή εγγραφών στο ίδιο χειριστή.

Σε κάθε μέθοδο, όταν προκύπτει σφάλμα, το buffer επιστρέφεται μαζί με το σφάλμα.

### Διαχειριζόμενη αντιγραφή

Τα `copy_managed` και `copy_managed_pooled` γράφουν στην πλευρά εγγραφής το παράθυρο που δανείζει κάθε φορά ο διαχειριζόμενος αναγνώστης· το παράθυρο αντιγράφεται πρώτα στο staging, μετά αποσύρεται με `consume`, και μόνο τότε υποβάλλεται η εγγραφή, ώστε η εγγραφή να μη δανείζεται τον κυκλικό buffer του αναγνώστη.

- `copy_managed`: στο πρώτο πέρασμα εκχωρεί σταθερό 64 KB γυμνό `LocalBufMut` buffer, και στο κάθε επόμενο πέρασμα, μετά το `clear`, `put_slice`.
- `copy_managed_pooled`: στον πρώτο γύρο παίρνει από τη δεξαμενή το μικρότερο μπλοκ που χωρά το μέγεθος του παραθύρου· αν το παράθυρο μεγαλώσει, ανεβαίνει το πολύ μέχρι `K64`, και αν ξεπεράσει όλες τις κατηγορίες επιστρέφεται `InvalidInput`· το staging μπλοκ προέρχεται από τη δεξαμενή και επιστρέφεται απευθείας σε περίπτωση αποτυχίας ή ακύρωσης.
- Και τα δύο επιστρέφουν το συνολικό αριθμό bytes που δέχτηκε η πλευρά εγγραφής· αν ο μετρητής υπερβεί το `u64`, επιστρέφεται `InvalidData`.

Η μόνη διαφορά τους είναι η πηγή του staging: το πρώτο δημιουργεί δικό του μπλοκ heap, το δεύτερο επαναχρησιμοποιεί μπλοκ της δεξαμενής.

### Προαιρετικές λαβές bytes

Όταν είναι ενεργοποιημένη η προαιρετική εξάρτηση `bytes`, το `ByteBuf` τυλίγει το αμετάβλητο `Bytes` και το `ByteBufMut` τυλίγει το `BytesMut`· και τα δύο είναι `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, και αμφίδρομη μετατροπή με το `Bytes`· υλοποιεί `IoBuf`, και το token είναι το ίδιο το `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`· υλοποιεί `IoBuf`, `IoBufMut` και `SetLen`, και η εγγράψιμη διεύθυνση καλύπτει ολόκληρη τη χωρητικότητα.

### Σφάλματα

Το `BufError` έχει τρεις παραλλαγές: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` και `OffsetOverflow { off, delta }`· κατά τη μετατροπή σε `io::Error` αντιστοιχίζονται όλες στο `InvalidInput`.
