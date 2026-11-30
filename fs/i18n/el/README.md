[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

Το ασύγχρονο επίπεδο συστήματος αρχείων του hio.

Με ένα άνοιγμα, ένα ζεύγος μεταφορών σταθερής θέσης και ένα σετ ελεύθερων ενεργειών, καλύπτει όλες τις απαιτήσεις του μηχανισμού αποθήκευσης προς τον δίσκο: ανάγνωση/εγγραφή με μετατόπιση, τριεπίπεδη διατήρηση, επιφύλαξη χώρου, οδηγίες κρυφής μνήμης, δημιουργία καταλόγου, μετονομασία και εγγραφή.

Σε όλη τη διεπαφή δεν υπάρχει καμία συνθετική επεξεργασία ανά ΛΕ· η ίδια κλήση οδηγεί τόσο τον προσομοιωτή μνήμης όσο και τα backend kqueue, io_uring και IOCP.

Οι επιλογές ανοίγματος συνδέονται σε έναν οδηγό και επιστρέφουν άμεσα `File`. Το `File` υλοποιεί τα χαρακτηριστικά ενοικίασης σταθερής θέσης, ώστε γενικοί βοηθοί να μην χρειάζεται να αναφέρουν συγκεκριμένο τύπο οδηγού.

Το `DirectBufWriter` συναρμολογεί κομμάτια任意 μήκους σε πλήρη sector και γράφει σε αρχεία ανοιγμένα σε μη bufferized τρόπο. Τα `FileBufReader` και `FileBufWriter` δανείζονται μόνο έναν κώδικα από το pool ανά φορά· όταν ένα handle ξεμυρίζει, δεν κατέχει πλέον buffer.

Το `send_file` εκκινεί μεταφορά kernel μόνο όταν το αρχείο και το socket ανήκουν στον ίδιο οδηγό· το `send_file_fallback` παρέχει ενδιάμεση μεταφορά μέσω pool για backend χωρίς sendfile.

Όλα τα ορίσματα διαδρομής έχουν ανεξάρτητο κύκλο ζωής. Τοπικές διαδρομές βραχυπρόθεσμου κύκλου ζωής μπορούν να περάσουν απευθείας σε οποιαδήποτε ενέργεια, χωρίς να επιμηκύνεται το δανεισμένο του οδηγού.

## Βασικά χαρακτηριστικά

- Οδηγός ως πλαίσιο: το `OpenOpt::new(driver)` θυμάται τον οδηγό και το `open` επιστρέφει άμεσα `File`. Το `File` υλοποιεί ταυτόχρονα `AsyncReadAtRent`, `AsyncWriteAtRent` και `AsDriverFile`· η ανάγνωση με μετατόπιση δεν προωθεί τον δείκτη και πολλοί αναγνώστες μπορούν να μοιραστούν το ίδιο handle.
- Τριεπίπεδη συγχρονισμός: το `sync_data` εξάγει μόνο δεδομένα, το `sync_barrier` εξάγει δεδομένα και μετα-δεδομένα στο δίσκο, το `sync_all` φτάνει πέρα από το write cache της συσκευής (στο macOS είναι `F_FULLFSYNC`).
- Αυτόματη συναρμολόγηση sector: το `DirectBufWriter` κρατά εσωτερικά ένα sector-aligned buffer· όταν γεμίζει πλήρης sector, τον εξάγει άμεσα στο δίσκο. Στο `flush`, το τελευταίο μερικό κομμάτι συμπληρώνεται ανάλογα με το `FlushMode` — είτε zero-fill, είτε ανάγνωση του αρχικού sector για διατήρηση των bytes της ουράς του. Στη θερμή διαδρομή δεν υπάρχει heap allocation.
- Ροή ανάγνωσης/εγγραφής με pool: τα `FileBufReader` και `FileBufWriter` δανείζονται κομμάτια από το [BufPool](https://docs.rs/hio_buf) κατά τη ζήτηση· άδειο κομμάτι επιστρέφει άμεσα και idle handle δεν καταλαμβάνει μνήμη.
- Zero-copy χωρίς σταυρωτές εξαρτήσεις: το `send_file` απαιτεί μόνο `SendFileDriver`, `AsDriverFile` και `AsDriverSock`· πρώτα επαληθεύει ότι αρχείο και socket προέρχονται από τον ίδιο οδηγό, στη συνέχεια παραπέμπει στο backend για τριγύρισμα `sendfile`, `SPLICE` ή `TransmitFile`. Η παρούσα πακέτο δεν εξαρτάται από κανένα πακέτο δικτυακού πρωτοκόλλου.
- Γραμμική ιδιοκτησία λαβής: το `close` καταναλώνει τη λαβή και περιμένει το ασύγχρονο κλείσιμο του οδηγού· ο καταστροφέας, μέσω `file_drop`, απελευθερώνει τη λαβή συγχρονικά στη νήμα κλήσης, με μηδενική αλλοκατιον και χωρίς εξάρτηση από εκτελεστή.

## Δομή μονάδων

- `src/error.rs`: τα variants `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` του `FsError`, το alias `Result` και η μετατροπή σε `std::io::Error`.
- `src/opt.rs`: ο catenated builder του `OpenOpt`, καλύπτωντας ανάγνωση/εγγραφή, δημιουργία, αποκλειστική δημιουργία, truncation, προσθήκη, direct write, χωρίς cache και bits δικαιωμάτων.
- `src/file.rs`: άνοιγμα του `File`, μεταφορές σταθερής θέσης, ανάγνωση γέμισης και εγγραφή εκκένωσης, συγχρονισμός, truncation, επιφύλαξη, οδηγίες, μετα-δεδομένα και κλείσιμο.
- `src/op.rs`: ελεύθερες συναρτήσεις για ανάγνωση/εγγραφή ολόκληρου αρχείου και διαχείριση καταλόγου, λαμβάνοντας οδηγό και διαδρομή.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` και `FileBufWriter`.
- `src/send_file.rs`: `send_file` και `send_file_fallback`.
- `examples/fs_direct.rs`: πλήρης επίδειξη εγγραφής ακριθών μη-ακεραίων κομματιών σε μη bufferized τρόπο, με επαναανάγνωση μέσω pooled αναγνώστη για επαλήθευση.

## Παράδειγμα χρήσης

Το παρακάτω πλήρες εκτελεστό παράδειγμα αντιστοιχεί στο `examples/fs_direct.rs`:

```rust
//! Writes odd-sized chunks to an unbuffered file through the sector-aligned
//! writer, then reads them back through a pooled reader.
//!
//! The mock backend keeps the whole example in memory, so it runs everywhere
//! without touching a real descriptor. Every future is driven by the tiny loop
//! below, which needs no executor crate.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Sizes of the chunks handed to the writer, none of them sector aligned.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Directory the example writes into.
const DIR: &str = "/demo";

/// Drives `fut` to completion by polling it between loop steps.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // The mock refuses unbuffered opens until the backend claims support.
  driver.set_direct_supported(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Chunks of any length, streamed into whole sectors.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Trims the zero padding of the last sector back to the logical length.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Reading back through one pooled block at a time returns exactly those bytes.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Σyntax

### Άνοιγμα

Κάθε μέθοδος του `OpenOpt` καταναλώνει και επιστρέφει τον builder· το `open` δανείζεται τον builder για να ολοκληρώσει το άνοιγμα. Το `direct(true)` απαιτεί από το backend να ενεργοποιήσει nativly μη-bufferized μεταφορά· αν η συσκευή δεν μπορεί να την ικανοποιήσει, το άνοιγμα αποτυγχάνει άμεσα αντί να υποχωρεί σιωπηλά στο page cache — το κλαύσμα υποβιβασμού του caller είναι λοιπόν πάντα προσβάσιμο.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

Το `raw_opt` εξάγει το υποκείμενο `hio_trait::OpenOpt`, το `driver` εξάγει τον δεσμευμένο οδηγό.

### Μεταφορές σταθερής θέσης και διαχείριση αποθήκευσης

Τα `File::read_at` και `write_at` εκκινούν από μία μεταφορά η καθένα, επιστρέφοντας το πραγματικό πλήθος bytes και το buffer. Τα `read_exact_at` και `write_all_at` επαναλαμβάνουν εσωτερικά, παραδίνοντας κάθε φορά μόνο το μη-επεξεργασμένο κομμάτι σε view του ίδιου buffer — καμία αντιγραφή bytes σε όλη τη διάρκεια.

Τα `sync_data`, `sync_barrier`, `sync_all` αντιστοιχούν σε τρεις βαθμίδες μόνιμης αποθήκευσης· το `set_len` αποκοπτει ή επεκτείνει, το `allocate` διακρατεί χώρο χωρίς να επεκτείνει το αρχείο, το `advise` υποδεικνύει το πρότυπο πρόσβασης, το `stat` διαβάζει τα μεταδεδομένα, το `close` καταναλώνει τη λαβή και περιμένει την απελευθέρωση· ο καταστροφέας, μέσω `file_drop`, αποδίδει συγχρονικά, και κανένα από τα δύο μονοπάτια δεν προκαλεί διέρρευση αποδεικτικών.

Το `File::open` ανοίγει σε read-only, το `File::create` γράφει και truncate, το `File::from_raw` παίρνει πάνω από ένα ήδη ανοιχτό handle του backend.

### Εγγραφή sector

Το `DirectBufWriter::new` χρησιμοποιεί sector 4 KB· το `with_sector` αποδέχεται οποιαδήποτε δύναμη του 2 ≥ 4 KB. Αννόμ τιμή επιστρέφει `FsError::InvalidSectorSize`.

Το `write` αποδέχεται slices任意 μήκους· πλήρης sector εξάγεται άμεσα. Το `flush` συμπληρώνει το τελευταίο μερικό κομμάτι, μετά可从 επανεκκινήσει εγγραφή. Το `close` συμπληρώνει, truncate στην εγγεγραμμένη έκταση αν χρειαστεί, και κλείνει. Σε αποτυχία εγγραφής, ο sector παραμένει προσωρινά εσωτερικά· το επόμενο `write` ή `flush` το προσπαθεί πρώτα — ο caller δεν χρειάζεται να υποβάλει ξανά.

Το `flush_mode` επιλέγει τον τρόπο συμπλήρωσης: `FlushMode::ZeroPad` κάνει μόνο zero-fill, `FlushMode::ReadModifyWrite` διαβάζει πρώτα το αρχικό sector και διατηρεί τα bytes που έχουν αποθηκευτεί πέρα από το λογικό τέλος. Το `sync_on_flush` κάνει κάθε εξάγηση να περάσει από το write cache της συσκευής. Το `exact_len` κάνει το μήκος αρχείου να ισούται με τη λογική εγγεγραμμένη έκταση, ισχύει μόνο με zero-fill — το read-modify-write υπάρχει ακριβώς για να διατηρηθεί η ουρά του sector.

### Ροή ανάγνωσης/εγγραφής με pool

Το `FileBufReader::new` χρησιμοποιεί blocks 64 KB· το `with_class` ορίζει `SizeClass`. Το `fill_buf` δανείζεται το τρέχον παράθυρο, το `consume` επιστρέφει το πρόθεμα, τα `read` και `read_exact` αντιγράφουν απευθείας στο slice του caller. Όταν ένα παράθυρο εξαντλείται, το buffer επιστρέφει άμεσα· το `release_idle` επιστρέφει και τα μη-εξαντλημένα παράθυρα στο buffer pool και επιστρέφει την μετατόπιση αρχείου στα μη-διαβασμένα bytes, ώστε το επόμενο διάβασμα να τα ξαναπάει.

Το `FileBufWriter::new` και το `with_class` χρησιμοποιούνται ίδιο τρόπο. Το `write_all` προσωποποιεί bytes σε pool blocks, πλήρες block υποβάλλεται άμεσα. Το `flush` υποβάλλει τα απομένοντα bytes και επιστρέφει το buffer. Ανεπαρκές διάβασμα συνεχίζει από την διακοπική μετατόπιση· το `Interrupted` δοκιμάζεται εσωτερικά χωρίς επαναναζήτηση pool block.

Για μη-ακεραία αρχεία να συνδυαστεί με `DirectBufWriter`: pooled writer στο `flush` μπορεί να υποβάλει μήκος μικρότερο από έναν sector.

### Μεταφορά αρχείου zero-copy

Το `send_file` λαμβάνει `AsDriverFile` και `AsDriverSock`· μετά επαλήθευση ότι και τα δύο ανήκουν στον ίδιο οδηγό, επαναλαμβάνει μεταφορές kernel μέχρι να παραδοθεί το ζητούμενο μήκος ή να φτάσει το τέλος αρχείου, επιστρέφοντας τα πραγματικά μεταφερθέντα bytes.

Το `send_file_fallback` απευθύνεται σε μεταφορές με μόνο `AsyncWriteRent`: δανείζεται blocks 64 KB από το buffer pool, γράφει όσο διαβάζεται, και επιστρέφει κάθε block μετά από υποβολή. Το writable range κάθε διαβάσματος περιορίζεται στο ζητούμενο διάστημα· ο οδηγός δεν διαβάζει πέρα από αυτό.

### Ελεύθερες ενέργειες

Το `read` διαβάζει ολόκληρο αρχείο, το `write` αντικαθιστά ολόκληρο αρχείο, το `metadata` διαβάζει μετα-δεδομένα διαδρομής, τα `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` και `read_dir` αντιστοιχούν ομώνυμες ενέργειες καταλόγου, το `list_file_li` επιστρέφει μόνο τα ονόματα κανονικών αρχείων υπό τον κατάλογο.
