# hio_linux_sys

Η υποδομή προτύπων συστήματος εξειδικευμένη για Linux του ρυθμικού hio, κοινή χρήση από το περιβόλμα `io_uring` τύπου ολοκλήρωσης και το περιβόλμα `epoll` τύπου ετοιμασίας: αναγνώριση τοπολογίας, μονότονο ρολόι, TLS πυρήνα, ομαδική σάρωση καταλόγων, δημιουργία διεργασιών, ανώνυμη κοινή μνήμη, μηχανή σημάτων, καθώς και παρακολούθηση αρχείων και διεργασιών μέσω `inotify` και `pidfd`.

Τα δύο περιβλήματα Linux διαθέτουν διαφορετικούς μηχανισμούς ολοκλήρωσης, αλλά τα υποκείμενα system call είναι σχεδόν πανομοιότυπα. Η κεντρικοποίηση αυτών των προτύπων σε ένα σημείο επιτρέπει στα περιβλήματα να διατηρούν μόνο τον κύκλο γεγονότων και τη δέσμευση συμβολαίου, ενώ οι διαφορές πυρήνα εκφράζονται μέσω `cfg` και feature gates.

## Βασικά χαρακτηριστικά

- Η τοπολογία διαβάζεται ολοκληρωμένα σε μία ενέργεια: το `probe_cpu_li` διαβάζει μόνο τις μάσκες συγγένειας που αναφέρει ο πυρήνας και τα χαρακτηριστικά sysfs, οι περιορισμοί cpuset του container και `taskset` ισχύουν αυθόρμητα· τα μεγάλα/μικρά κέρη, οι κόμβοι NUMA και οι SMT sibling groups ερμηνεύονται ενιαία, και το `LinuxTopo` και το `LinuxClock` υλοποιούν απευθείας τα traits `Topology` και `Clock`.
- Διαχωρισμός δέσμευσης CPU και ρολογιού: το `pin_current` ορίζει τη μάσκα συγγένειας και τη στρατηγική μνήμης, το `confine_current` περιορίζει το νήμα σε μια ομάδα CPU διατηρώντας ευελιξία προγραμματισμού, το `pin_verify` επιβεβαιώνει ότι το τρέχον νήμα είναι δεσμευμένο αποκλειστικά στους στόχους CPU, και το `mono_now_ns` διαβάζει το `CLOCK_MONOTONIC` σε νανοδευτερόλεπτα.
- Το TLS πυρήνα αντικατοπτρίζει ακριβώς το ABI πυρήνα: η `TlsCryptoInfo` και οι τρεις δομές κλειδιών εγγραφής ακολουθούν το byte-by-byte layout του `linux/tls.h`, το μέγεθος, η ευθυγράμμιση και οι μετατοπίσεις επαληθεύονται με asserts σε χρόνο μεταγραφής, και τα byte κλειδιών μηδενίζονται με volatile writes κατά την καταστροφή. Το `probe_kernel_tls` αποθηκεύει στο cache το αποτέλεσμα διαπίστωσης μία φορά μέσα στη διεργασία· μετά την επιτυχή εγκατάσταση κλειδιού, προσπαθεί να ενεργοποιήσει το `TLS_TX_ZEROCOPY_RO` (5.19+) και το `TLS_RX_EXPECT_NO_PAD` (6.0+), ενώ η απόρριψη από παλαιότερο πυρήνα δεν επηρεάζει την εγκατάσταση.
- Μηχανή σημάτων επιπέδου διεργασίας: ο χειριστής `sigaction` απλώς αυξάνει έναν lock-free μετρητή γενιάς και γράφει στο ήδη καταχωρημένο wake-up file descriptor· το `LinuxSignalState` αποθηκεύει την παράδοση στη θέση pending ανά γενιά, η εγκατάσταση `0 -> 1` και η αποκατάσταση `1 -> 0` μοιράζονται ένα κοινό handler διεργασίας.
- Μονής διαδρομής σάρωση καταλόγου: το `read_dir_bulk` εκτελεί loop στο `getdents64` πάνω σε έναν directory file descriptor, κάθε εγγραφή συμπληρώνει metadata με `statx` στον ίδιο file descriptor, παλαιότεροι πυρήνες fallback στο `fstatat`· το `volume_info` προσδιορίζει χώρο και case-folding μέσω `statfs` και `FS_IOC_GETFLAGS`.
- Δημιουργία διεργασίας χωρίς race condition: αναζήτηση διαδρομής, ενοποίηση περιβάλλοντος, κωδικοποίηση ορισμάτων, έλεγχος κληρονομένων file descriptor και σύνδεση standard streams ολοκληρώνονται πριν από το `fork`· το child process χρησιμοποιεί μόνο async-signal-safe system call, αποτυχία `execve` επιστρέφει μέσω close-on-exec error pipe και το child process reapάρτετε.
- Σφραγισμένη ανώνυμη κοινή μνήμη: το `shm_create` Allokar με `memfd_create` και σφραγίζει με `F_SEAL_SHRINK`, αποφεύγοντας naming conflict στο `/dev/shm` και remnants από crash· το `shm_from_raw` επιθεωρεί την ισχύ του file descriptor πριν λάβει possession.
- Παρακολούθηση με ένα file descriptor: το `LinuxDirWatch` κρατά μόνο έναν non-blocking `inotify` file descriptor και έναν kernel watch id, τα ονόματα γεγονότων ερμηνεύονται ως raw bytes· το `open_pidfd` και το `reap_pidfd` await child process termination μέσω `pidfd`, παλαιότεροι πυρήνες fallback στο `waitpid`.

## Feature gates

| Όνομα特性的    | Feature που ανοίγει         | Νέα δυνατότητα                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Προεπιλεγμένο άδειο特性 | Καμία              | `LinuxSysError`, module `topo` (τοπολογία, δέσμευση CPU, μονότονο ρολόι)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Καμία               | Άδειο特性· `SOL_TLS`, `TCP_ULP`, `TLS_*` constants, δομές κλειδιών εγγραφής και `install_ktls_key` compile always σε Linux |
| `proc`    | Καμία               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Καμία               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` και re-export του `POSIX_SUPPORTED`                                |
| `watch`   | Καμία               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Non-Linux targets compile μόνο το module σφαλμάτων και το `LinuxSysError`, τα υπόλοιπα modules αποκλείονται όλα μέσω `cfg`, το crate buildάρει κανονικά, ευκολεύοντας slice checks σε ολόκληρο workspace.

## Δομή αρχείων

- `src/lib.rs`: οργάνωση module και feature gates.
- `src/error.rs`: `LinuxSysError` και μετατροπή σε `IoError`.
- `src/topo.rs`: μάσκα συγγένειας, ανάλυση sysfs big/little core και NUMA, δέσμευση CPU, `parse_cpu_list`, τρέχουσα CPU, `LinuxTopo`, `LinuxClock` και `mono_now_ns`.
- `src/eventfd.rs`: Δημιουργία και εκκένωση κοινού wake-up counter για τα δύο περιβλήματα Linux.
- `src/volume.rs`: γεωμετρία blocks τόμου και detection case-folding, κοινή χρήση για bulk directory scanning και mount snapshot.
- `src/ktls.rs`: constants TLS πυρήνα, δομές κλειδιών εγγραφής, `probe_kernel_tls` και `install_ktls_key` (compile always σε Linux, το特性 `ktls` παραμένει άδειο για διατήρηση orthogonality του dependency graph).
- `src/signal.rs`: χειριστής `sigaction`, slot wake-up file descriptor, registry επιπέδου διεργασίας και signal handles (特性 `signal`).
- `src/fs_bulk.rs`: bulk scanning με `getdents64` και metadata `statx` (特性 `fs`).
- `src/proc.rs`: race-free `fork`/`execve` spawning, whitelist file descriptor και signal delivery (特性 `proc`).
- `src/shm.rs`: allocaция, import και mapping σφραγισμένης shared memory μέσω `memfd` (特性 `shm`).
- `src/watch.rs`: παρακολούθηση καταλόγου με `inotify`, αναμονή τερματισμού διεργασίας με `pidfd` και μάσκα polling ακατέργαστων περιγραφέων (χαρακτηριστικό `watch`)· τα `drive_dir_watch`, `wait_proc_exit` και `wait_raw_fd` συγκεντρώνουν τις μόνες εναπομένουσες διαφορές στη ροή αναμονής μεταξύ των δύο Linux backends.
- `src/mount.rs`: snapshot `/proc/self/mountinfo`, sorted diff και mount watching (特性 `watch`).

## Χρήση και interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Επιστρέφει μόνο τα λογικά κέρη που επιτρέπει η μάσκα συγγένειας πυρήνα· cpuset container και taskset ισχύουν αυθόρμητα.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Δέσμευση του τρέχοντος νήματος με read-back verification.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Μονότονο νανοδευτερόλεπτο ρολόι· origine οποιονδήποτε· συγκρίσιμο μόνο με αναγνώσεις του ίδιου ρολογιού.
  let _now = mono_now_ns();
  Ok(())
}
```

### Τοπολογία και ρολόι

Το `probe_cpu_li` επιστρέφει τα επιτρεπόμενα λογικά κέρη· το `LinuxTopo` και το `LinuxClock` υλοποιούν αντίστοιχα το `Topology` και το `Clock`. Το `pin_current` δεσμεύει το νήμα, το `confine_current` περιορίζει το νήμα σε μια ομάδα CPU διατηρώντας ευελιξία προγραμματισμού, το `pin_verify` read-back verification.

### TLS πυρήνα

Η `TlsCryptoInfo` και τα κλειδιά εγγραφής send/receive ακολουθούν το layout του `linux/tls.h`, το `probe_kernel_tls` cacheάρει το αποτέλεσμα διαπίστωσης μία φορά, το `install_ktls_key` εγκαθιστά κλειδί σε socket.

### Παρακολούθηση καταλόγων και διεργασιών

Το `LinuxDirWatch::open` δημιουργεί `inotify` watch, το `drain_event_li` ερμηνεύει γεγονότα ως raw bytes· το `open_pidfd` και το `reap_pidfd` await child process termination, παλαιότεροι πυρήνες fallback στο `waitpid`.

### Κοινή μνήμη

Το `shm_create` Allokar με `memfd_create` και σφραγίζει με `F_SEAL_SHRINK`, το `shm_from_raw` επαληθεύει ισχύ file descriptor πριν λάβει possession.
