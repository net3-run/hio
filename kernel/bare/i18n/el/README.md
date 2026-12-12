# hio_bare

Το backend γυμνού υλικού και unikernel του hio. Αντικαθιστά τις κλήσεις λειτουργικού συστήματος με `BarePlatHook` που παρέχεται από τον κώδικα πλατφόρμας: μονότονο ρολόι, σύντομη αναμονή μέσω `sevl`/`wfe`, μακρύ ύπνο μέσω `wfi` και διακοπές μεταξύ πυρήνων, καθώς και δύο δακτύλια ολοκλήρωσης για μονάδες μπλοκ και κάρτες δικτύου. Δυνατότητες τομέα όπως ο κατάλογος των τόμων, η παρακολούθηση προσάρτησης, η κοινή μνήμη, η απομόνωση εργασιών, η κονσόλα και τα σήματα ενσωματώνονται μέσω επεκτάσιμων hooks τομέα, χωρίς την ανάγκη εξαναγκασμού όλων των συσκευών σε ενιαία διεπαφή.

Οι driver εξαρτώνται μόνο από `core` και `alloc` και μεταγλωττίζονται άμεσα σε `target_os = "none"`. Η υποβολή παραμένει υπό τον κυκλικό thread: κατά την εκτέλεση, ο runtime παραλαμβάνει descritores από την ουρά υποβολής και προγραμματίζει τη συσκευή· μετά την ολοκλήρωση, το hook γράφει `BareDoneItem` στον δακτύλιο ολοκλήρωσης· το hook εκτελεί μόνο λειτουργίες διακοπής χωρίς allocação και χωρίς αποκλειστικούς lock. Οι domain hooks εκτελούνται συγχρονισμένα στον πυρήνα-κατόχο, μπορούν να κρατήσουν προσωρινά plate-level lock, αλλά δεν πρέπει να μπλοκάρουν ή να κοιμίζουν.

## Βασικά χαρακτηριστικά

- Δύο δακτύλιοι υποβολής και δύο δακτύλιοι ολοκλήρωσης: αιτήσεις μπλοκ και δικτύου ταράζονται ξεχωριστά· ο κώδικας πλατφόρμας παραλαμβάνει descritores ανά ουρά· η πλευρά διακοπής γράφει ολοκληρώματα ανά slot key.
- Ανά-αίτημα αύξηση πίνακα slot: κατά την εκκίνηση ο driver δεν δεσμεύει slot· η χωρητικότητα αυξάνεται ανά σελίδα με την πρώτη γραφή έως το όριο `sq_cap`· η διεύθυνση slot παραμένει σταθερή καθ' όλη τη διάρκεια κύκλου ζωής του descriptor.
- Αποφυγή επαναχρησιμοποίησης μέσω αριθμού γενιάς: κατά την απελευθέρωση θύρας ο αριθμός γενιάς αυξάνεται· καθυστερημένη ολοκλήρωση μετά την ακύρωση εργασίας λογίζεται ως παλιά λόγω μη σύμπτωσης αριθμού γενιάς και δεν αντιστοιχεί σε επαναχρησιμοποιημένη θύρα.
- Αφύπνιση χωρίς απώλειες: η γενιά αφύπνισης και το πλήθος ολοκληρώσεων συσκευάζονται σε ένα `AtomicU64`, με ένα μόνο CAS διεκδικείται η ειδοποίηση και προχωρά η γενιά· πριν από τον ύπνο επικυρώνεται στο ίδιο κρίσιμο τμήμα, οι σύντομες αναμονές χρησιμοποιούν `sevl`/`wfe`, οι μακρές `wfi` συν διακοπή μεταξύ πυρήνων.
- Ορθογώνια χαρακτηριστικά: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` είναι αυτόνομα· προεπιλεγμένα όλα απενεργημένα, μπορεί να συνδυαστούν ελεύθερα και να μεταγλωττιστούν σε `aarch64-unknown-none` και `x86_64-unknown-none`.
- Εκκλήσιμα domain hooks: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` προσαρμόζονται μέσω `BareDriver::set_*_hook`· όταν λείπει hook, η αντίστοιχη ικανότητα επιστρέφει `Unsupported` και το `cap()` απενεργοποιεί επίσης αυτή την ικανότητα.
- Επαλήθευση κατόχου handle: τα handles παρακολούθησης mounting και παρακολούθησης σήματος φέρουν ταυτότητα κατόχου· όταν δοθούν σε διαφορετικό driver επιστρέφουν `InvalidInput` και δεν επηρεάζουν άσχετα slots.
- Καμία εξάρτηση από το standard library: τα εσωτερικά σφάλματα του driver υλοποιούν χειροποίητο `Display` και μετατρέπονται σε `hio_trait::IoError`, διατηρώντας τα αρχικά κώδικα κατάστασης της συσκευής· τα hooks τομέα επιστρέφουν άμεσα `IoResult`, ενώ η δημόσια διεπαφή δεν αποκαλύπτει εσωτερικούς enum σφαλμάτων.

## Έλεγχος χαρακτηριστικών

| Όνομα χαρακτηριστικού | Ενεργοποιεί επίσης | Νέα δυνατότητα |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Προεπιλεγμένο κενό | Κανένα | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` και `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Κανένα | `ShmDriver`, `BareShmRegion`, `BareShmHook` και σταθερές στοίχισης |
| `proc` | Κανένα | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

Το `hio_slab` εισάγεται μόνο σε slices που χρειάζονται ανακυκλώσιμο πίνακα υποδοχών· τα `shm` και `proc` βασίζονται εξ ολοκλήρου σε hooks τομέα και δεν έλκουν αυτή την εξάρτηση.

## Δομή αρχείων

| Αρχείο                   | Περιεχόμενο                                                            |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Εξαγωγές modules και δημόσια διεπαφή.                                   |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` και η portable `BareNullHook`.          |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, ουρές περιγραφέων και πίνακας υποδοχών που αναπτύσσεται κατά απαίτηση. |
| `src/future.rs`          | Εργασία λειτουργίας σε αντεκδίηση ολοκλήρωσης: κατάσταση, σταθερού μεγέθους αποτέλεσμα, buffer ανάγνωσης και buffer εγγραφής. |
| `src/error.rs`           | Ταξινόμηση εσωτερικών σφαλμάτων και αποκωδικοποίηση κατάστασης ολοκλήρωσης. |
| `src/event_queue.rs`     | Κοινή ουρά συμβάντων για mounting, καταλόγους και κονσόλα.           |
| `src/op.rs`              | ΟPCODES descriptor, bits επιλογών και flags ολοκλήρωσης.              |
| `src/fs.rs`              | Υλοποίηση `FsDriver` και `BareFile`.                                   |
| `src/fs_bulk.rs`         | Υλοποίηση `FsBulkDirDriver`: batch καταλόγων και πληροφοριών όγκου.  |
| `src/net.rs`             | Υλοποίηση `NetDriver`, `BareSock`, `BareUnboundSock` και `BareBufPool`. |
| `src/watch.rs`           | Υλοποίηση `WatchDriver`, `BareDirWatch` και ουρά συμβάντων καταλόγου. |
| `src/mount.rs`           | Υλοποίηση `MountWatchDriver`, `BareMountWatch` και ουρά συμβάντων hot-plug. |
| `src/shm.rs`             | Υλοποίηση `ShmDriver` και `BareShmRegion`.                            |
| `src/proc.rs`            | Υλοποίηση `ProcSpawnDriver` και ερώτημα κατάστασης εξόδου.            |
| `src/tty.rs`             | Υλοποίηση `TtyDriver`, `BareRawGuard` και ουρά συμβάντων κονσόλας.   |
| `src/signal.rs`          | Υλοποίηση `SignalDriver`, `BareSignal` και παράδοση bitmap διακοπών. |
| `tests/bare_sim.rs`      | Deterministic simulation: έγχυση ολοκληρωμάτων, διακοπές μεταξύ πυρήνων, timeout και απόρριψη. |
| `tests/bare_ext_sim.rs`  | Simulation domain hooks: καταγραφή όγκων, mounting, κοινές σελίδες, διαδικασίες, κονσόλα και σήματα. |

## Χρήση και διεπαφή

Ο κώδικας πλατφόρμας υλοποιεί πρώτα το hook και στη συνέχεια παρέχει τον driver στον κυκλικό thread:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Σκελετός hooks πλατφόρμας: κάθε μέθοδος διαβάζει ή οδηγεί το αντίστοιχο hardware.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Διαβάζει τον ταχυσυχνορλόγο της πλατφόρμας
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Εκκινεί sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Επανα-επαληθεύει generation number αφύπνισης, στη συνέχεια wfi ή hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Εκκινεί διακοπή μεταξύ πυρήνων
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Μετακινεί τα pending ολοκληρώματα μπλοκ στο out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Μετακινεί τα pending ολοκληρώματα δικτύου στο out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Ο κυκλικός thread πρώτα εκφορτώνει τους staging descritores, τα προγραμματίζει στη συσκευή και στη συνέχεια περιμένει ολοκλήρωση ή cross-core wake.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Προγραμματίζει τη συσκευή μπλοκ με item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

Το `BareDriver::with_shared_hook` δέχεται `Arc<dyn BarePlatHook>`· ο κώδικας πλατφόρμας μπορεί να διατηρήσει handle στο ίδιο hook για έγχυση διακοπών, ενώ ο κυκλικός thread συνεχίζει να κατέχει `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: δημιουργεί driver και handle αφύπνισης ανά `DriverCfg`· ο λογικός επεξεργαστής προεπιλέγεται μηδέν.
- `with_shared_hook`: δημιουργεί driver με shared hook, επιτρέποντας στην πλευρά πλατφόρμας να διατηρήσει είσοδο διακοπής.
- `now_ns`: διαβάζει τον μονότονο ρολόι της πλατφόρμας, ικανοποιώντας ταυτόχρονα το `Clock`.
- `flush_submit`: μετακινεί τους staging descritores στην παραλαβή ουρά υποβολής· όταν `submit_all` είναι false, μετακινούνται το πολύ 32 ανά φορά.
- `drain_blk_submit_li` / `drain_net_submit_li`: εξάγει descritores ανά κατηγορία συσκευής, επιστρέφει τον αριθμό γράψεων.
- `submit_wait`: πρώτα υποβάλλεται, στη συνέχεια αδειάζονται οι δύο δακτύλιοι ολοκλήρωσης· ελλείψει ολοκλήρωσης, εισέρχεται σε σύντομη αναμονή ή `wfi` σύμφωνα με τον χρονισμό, ενώ αν ξυπνήσει από διακοπή μεταξύ πυρήνων επιστρέφει μηδέν.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: πλήθη υποδοχών σε εξέλιξη, παρωχημένων ολοκληρώσεων, ορφανών που απελευθερώνονται από ολοκλήρωση μετά από ακύρωση, προσωρινών περιγραφέων και περιγραφέων προς ανάκτηση.
- `local_wake`: επιστρέφει `BareWake` που δείχνει στον τρέχοντα κύκλο.
- Το `BareQueue` διακρίνει ουρές υποβολής μπλοκ συσκευών και δικτύου· το `slot_leak_cnt` αναφέρει υποδοχές που δεν επιστράφηκαν κατά την καταστροφή του driver, για έλεγχο διαρροών σε δοκιμές επιπέδου πλακέτας.

### Πλατφόρμα και τοπολογία

- `BarePlatform<H>` υλοποιεί το `Platform`: το `probe_topo` επιστρέφει μονοπυρήνα `BareTopo`, το `new_driver` κατασκευάζει hook με `H::default()`· πλατφόρμες που απαιτούν παράμετρους runtime χρησιμοποιούν άμεσα `BareDriver::new_on`.
- Τα `BareTopo::new` (και `Default`) κατασκευάζουν τοπολογία επιδόσεων ενός πυρήνα, ομοιογενή, το `with_cpu_li` δέχεται τον πίνακα επεξεργαστών που παρέχει η πλακέτα· το `pin_current` καταγράφει τον τρέχοντα πυρήνα, το `pin_verify` επαληθεύει την καταγραφή.
- `BareWake` υλοποιεί το `RemoteWake`: το `wake` αυξάνει τον generation number αφύπνισης και εκκινεί διακοπή μεταξύ πυρήνων, το `wake_from_core` όταν ο πυρήνας προέλευσης είναι ο πυρήνας-κατόχος χρησιμοποιεί `sev`.

### Σύστημα αρχείων

Με ενεργό `fs`, υλοποιείται `FsDriver`, τύπος handle `BareFile`, `Cap::direct_io` είναι true.

- Ανοιγμα, ανάγνωση, εγγραφή, συγχρονισμός, αλλαγή μεγέθους, προ-αποκοπή, προτάσεις πρόσβασης και κλείσιμο περνούν από την ουρά υποβολής μπλοκ· buffers και μονοπάτια κρατώνται από την εργασία πριν την ολοκλήρωση.
- `file_stat` και `fs_stat` αντιγράφουν το `FileStat` που γράφει η συσκευή από το buffer αποτελέσματος slot· το buffer αποτελέσματος είναι σταθερό 128 bytes.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` και `fs_sync_dir` γράφουν μόνο κατάσταση.
- `fs_read_dir` επιστρέφει `Unsupported`: οι εγγραφές καταλόγου φέρουν μεταβλητού μήκους ονόματα αρχείων, η ABI σταθερού μεγέθους descritores δεν μπορεί να τα εκφράσει, η πλατφόρμα χρειάζεται δική της μορφή εγγραφής。

### Δίκτυο

Με ενεργό `net`, υλοποιείται `NetDriver`.

- `sock_open` 할οποιεί αριθμό socket και υποβάλλει control descriptor στην ουρά υποβολής δικτύου, τα bits επιλογών βλέπουν το `op` module· το `sock_adopt` μετατρέπει unbound handle σε `BareSock` κατόχου του κύκλου.
- `buf_pool_new` επιστρέφει `BareBufPool`, καταγράφει αριθμό segment και bytes ανά segment· απορρίπτεται όταν ο αριθμός segment ή τα bytes ανά segment είναι μηδέν. Το `ManagedBuf` είναι `Vec<u8>`.
- `sock_close` περνά από τον δακτύλιο ολοκλήρωσης δικτύου, μετά την ολοκλήρωση επιστρέφει το handle.

### Παρακολούθηση

Με ενεργό `watch`, υλοποιείται `WatchDriver`.

- `dir_watch_open` αποθηκεύει μονοπάτι και bits φίλτρου, απορρίπτει κενό φίλτρο· η πλατφόρμα όταν λάβει αλλαγή καταλόγου στον κυκλικό thread καλεί `inject_dir_event`, ο driver latch-άρει το σύμβάντο και αφυπνίζει την αντίστοιχη εργασία.
- Κατά την αποσύνθεση handle παρακολούθησης, διαγράφονται τα δικά της συμπτώματα και αναμονές· ακόμη και χωρίς ρητό `dir_watch_close` δεν μένουν υπολείμματα.
- `dir_watch_next` εξάγει όλα τα συμπτώματα αυτής της παρακολούθησης σε μία κλήση· κατά την απόρριψη εργασίας διαγράφονται μόνο οι αναμονές, δεν μένουν συμπτώματα.
- `dir_watch_close` είναι idempotent· συμπτώματα μετά το κλείσιμο απορρίπτονται, επόμενες αναμονές επιστρέφουν `Closed`.
- Τα `proc_wait_exit` και `raw_fd_wait` περνούν από τον δακτύλιο ολοκληρώσεων δικτύου και αποκωδικοποιούν αντίστοιχα την κατάσταση εξόδου και τη σημαία ετοιμότητας· η λαβή παρακολούθησης ακατέργαστου περιγραφέα είναι `BareRawHandle`. Αν το `proc` είναι ενεργό και έχει τοποθετηθεί hook, το `proc_wait_exit` ρωτά πρώτα το `BareProcHook::wait_exit`· όταν το hook επιστρέψει `Unsupported`, γίνεται επιστροφή στον δακτύλιο ολοκληρώσεων.

### Domain Hooks

Τα hooks τομέα αποθηκεύονται μέσα στον driver ως `&'static dyn` και τοποθετούνται με `set_*_hook`. Τα μη τοποθετημένα hooks κάνουν την αντίστοιχη κλήση να επιστρέφει `Unsupported`, και το `IoDriver::cap()` καθαρίζει το αντίστοιχο bit· η σταθερά `CAP` εξακολουθεί να αντανακλά τα χαρακτηριστικά χρόνου μεταγλώττισης. Το `BareNullHook` είναι η πλήρως κενή υλοποίηση του hook πλατφόρμας, για δοκιμές και για εκκίνηση πλακέτας χωρίς συνδεδεμένο υλικό.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` και `volume_info` υποστηρίζουν το `FsBulkDirDriver`· `mount_list` παρέχει αρχικό snapshot για παρακολούθηση mounting. Οι εγγραφές καταλόγου παραγέγονται άμεσα από το read-only volume layer της πλατφόρμας, όχι μέσω block descritores.
- `MountWatchDriver` (`watch`): το `mount_watch_open` κατά το πρώτο άνοιγμα σπέρνει snapshot μέσω hook· η πλατφόρμα αναφέρει hot-plug με `inject_mount_event`, ο driver ενημερώνει το snapshot και αφυπνίζει αναμονές. Όταν ένα watch σंचεί πάνω από 8, πτυλώνεται σε ένα `Overflow`· ο caller πρέπει να επανα-διαβάσει `mount_list`. Το handle φέρει ταυτότητα κατόχου, παράδοση σε άλλον driver επιστρέφει `InvalidInput`.
- `BareShmHook` (`shm`): το `shm_alloc` επιστρέφει από τη δεξαμενή δεσμευμένων φυσικών σελίδων τη βάση άμεσης αντιστοίχισης και τη φυσική λαβή· ο driver επαληθεύει στοίχιση και μήκος, και το `BareShmRegion` κατά την καταστροφή επιστρέφει το μερίδιο μέσω `shm_free`. Προεπιλεγμένη στοίχιση 4 KiB (`BARE_SHM_ALIGN`), το `shm_create_aligned` υποστηρίζει έως 16 KiB (`BARE_SHM_ALIGN_MAX`)· το `shm_from_raw` αναλαμβάνει μέσω `shm_adopt` την περιοχή που έχει μεταβιβαστεί, με προεπιλογή να επιστρέφει `Unsupported`.
- `BareProcHook` (`proc`): το `spawn` επιστρέφει pid και handles pipelines standard streams, `signal` παραδίδει `ProcSignal`, `wait_exit` αναφέρει `ProcExitStatus`· `proc_wait_status` εκθέτει ερώτημα κατάστασης εξόδου.
- `BareConsoleHook` (`tty`): το `info` επιστρέφει `TtyInfo`, το `set_raw` επιστρέφει την αρχική κατάσταση πριν από την εναλλαγή· το `BareRawGuard` κατά την καταστροφή επαναφέρει ακριβώς αυτή την κατάσταση και μπορεί να εμφωλευτεί με ασφάλεια. Η πλακέτα χρησιμοποιεί το `inject_tty_event` για να αναφέρει πατήματα πλήκτρων, πλήκτρο διακοπής ή αλλαγή μεγέθους παραθύρου, και το `tty_next_event` ξυπνά τις εργασίες που περιμένουν· το ανώτατο όριο ενός συμβάντος είναι `BARE_TTY_EVENT_MAX`, και οι τύποι συμβάντων είναι `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): ο handler διακοπής θέτει μόνο bits σε atomic bitmap, το `take_pending` εκκενάζει στον πυρήνα του κύκλου· ο driver latch-άρει κάθε σήμα στο watch που το ζήτησε και αφυπνίζει την εργασία, επαναλαμβανόμενα σήματα συνενώνονται. `inject_signal`/`inject_signal_set` επιτρέπουν άμεση παράδοση από τον κυκλικό thread. Handles παρακολούθησης επίσης επαληθεύουν κάτοχο, εξωτερικό handle επιστρέφει `InvalidInput`.

## ABI Descritores

`BareSubmitItem` είναι descriptor 12 πεδίων `#[repr(C)]` (συμπεριλαμβανομένου του `_pad` explicit padding field), `slot_key` μηδέν σημαίνει μόνο control χωρίς ανάκτηση ολοκλήρωσης. Το `op` module ορίζει σταθερά opcodes:

- Επιδράσεις αρχείων 1 έως 16, επιδράσεις δικτύου 32 και 33, επιδράσεις παρακολούθησης 48 και 49.
- `flag` φέρει options άνοιγματος, επίπεδο συγχρονισμού, πρόταση πρόσβασης ή κατεύθυνση readiness· `handle` είναι handle αρχείου, socket, παρακολούθησης ή διαδικασίας· `off` με `arg0`, `arg1` φέρουν offset και addition scalars· `addr` και `len` περιγράφουν input, `out_addr` και `out_len` περιγράφουν σταθερού μεγέθους output.

`BareDoneItem` είναι record 16 bytes `#[repr(C)]`: `slot_key` δείχνει πίσω στο slot, `res` είναι αριθμός bytes, handle ή αρνητική κατάσταση, `flag` είναι readiness ή exit flag. Αρνητικές καταστάσεις χαρτογραφούνται σε `IoError`, ο αρχικός κώδικας διατηρείται.

