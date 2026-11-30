# hio_linux

Το backend Linux του runtime hio, παρέχει ταυτόχρονα ολοκληρωτικό event loop τύπου `io_uring` και readiness-based event loop τύπου `epoll`, προσφέροντας στον μονοπύρηνο execution loop ανίχνευση topologíaς, ξύπνημα δια-συνήθη, σταθερές θέσεις αρχείων, TCP, εσωτερικό TLS του kernel, batch UDP και τμηματική συνένωση, Unix domain sockets και ασύγχρονες αρχικές πράξεις αρχείων.

Ένα release artifact επιλέγει αυτόματα το backend βάσει του περιβάλλοντος εκτέλεσης: νέα kernel χρησιμοποιούν `io_uring`, παλιά kernel ή περιορισμένα containers επιστρέφουν σε `epoll`. Και τα δύο loops μοιράζονται το ίδιο σύνολο δημόσιων τύπων· το `LinuxDriver` και όλα τα handles είναι enum του backend σε επίπεδο μεταγλώττισης, ώστε το επίπεδο πρωτοκόλλου να μην χρειάζεται να γνωρίζει την πραγματική υλοποίηση.

Οι ολοκληρωτικές kernel requests κρατούν τα buffers και την περιγραφική κατάσταση μέχρι την επιστροφή, ενώ τα συνηθισμένα συνήθη του συστήματος δεν ανήκουν σε κανένα ring. Το `hio_linux` σταθεροποιεί το ring instance, τα in-flight slots και το buffer pool σε έναν worker core, μοιράζοντας δια-συνήθη μόνο το wake handle `LinuxWake`· το ξύπνημα προτιμά το κοινό atomic flag ξύπνησης, και worker cores της ίδιας διεργασίας μπορούν να διαβρουν completion events άμεσα μέσω message ring.

## Βασικά χαρακτηριστικά

- Αυτόματη προσαρμογή dual-backend: το `LinuxBackend` διακρίνει auto, enforced `io_uring` και enforced `epoll`· η auto λειτουργία αποθηκεύει το αποτέλεσμα ανίχνευσης σε process-level tri-state cache (άγνωστο, διαθέσιμο, μη διαθέσιμο). Όταν άγνωστο, ελέγχει πρώτα `io_uring_disabled` και μετά δημιουργεί πραγματικό ring· επιτυχία σημειώνεται ως διαθέσιμο, rejection λόγω capabilities σημειώνεται ως μη διαθέσιμο· όταν διαθέσιμο, δημιουργεί ring απευθείας, και αν runtime disable σημειώνεται ως μη διαθέσιμο· όταν μη διαθέσιμο, χρησιμοποιεί απευθείας `epoll`. Παροδική έλλειψη πόρων κάνει μόνο fallback χωρίς αλλαγή του cache.
- Fallback σε αποτυχία: όταν `io_uring_setup` επιστρέψει `ENOSYS`, `EPERM`, `EACCES` ή `EINVAL`, σημειώνεται ως οριστικά μη διαθέσιμο και γίνεται switch σε `epoll`· συστήματα με `io_uring_disabled=2` δεν ανιχνεύουν. Λοιπά σφάλματα εκτός παροδικής έλλειψης πόρων περνούν ανεπεξέργαστα χωρίς caching.
- Cross-backend handle validation: παράδοση socket ή αρχείου από `epoll` loop σε `io_uring` driver επιστρέφει `InvalidInput`, χωρίς να αγγίξει descriptors που δεν ανήκουν στο συγκεκριμένο loop.
- Διεπαφή πυρήνα χωρίς ενθυλάκωση: οι εγγραφές ουράς υποβολής, οι εγγραφές ουράς ολοκλήρωσης και οι κεφαλίδες κοινόχρηστων δακτυλίων αντιστοιχίζονται byte προς byte στο ABI του πυρήνα, επαληθεύονται με ισχυρισμούς μεγέθους και μετατόπισης στον χρόνο μεταγλώττισης και δεν διέρχονται από βιβλιοθήκη ενθυλάκωσης τρίτου.
- Σταδιακή διαπραγμάτευση δυνατοτήτων: η αρχικοποίηση του δακτυλίου υποχωρεί από σημαίες που επιστρέφουν `EINVAL` ανάλογα με την υποστήριξη της έκδοσης πυρήνα, ενώ η ανίχνευση κωδικών λειτουργίας και η καταχώριση περιγραφητών δακτυλίου ενεργοποιούνται κατά το δυνατόν, με επιστροφή στη γενική διαδρομή όταν δεν υποστηρίζονται.
- Υβριδική αφύπνιση μεταξύ πυρήνων: το `LinuxWake` διαθέτει σημαία εγρήγορσης, `eventfd` και περιγραφητή δακτυλίου προορισμού· όταν ο πυρήνας προορισμού δεν κοιμάται, δεν πραγματοποιείται κλήση συστήματος· η αφύπνιση μεταξύ πυρήνων εργασίας προτιμά την παράδοση χωρίς λαβή μέσω `IORING_OP_MSG_RING`, ενώ τα συνήθη νήματα υποχωρούν στο `eventfd`.
- Ασύγχρονη ακύρωση και ανάκτηση ορφανών πόρων: όταν το `OpFuture` απορριφθεί ενώ η λειτουργία βρίσκεται σε εξέλιξη, μεταβιβάζει την κυριότητα του ενταμιευτή στο πλαίσιο της θέσης και τοποθετεί στην ουρά μια ασύγχρονη ακύρωση· μόνο μετά την καθυστερημένη επιστροφή του πυρήνα απελευθερώνονται ο ενταμιευτής, το δανεισμένο τμήμα του δακτυλίου ενταμιευτών ή ο περιγραφητής που μόλις ελήφθη.
- Μονή υποβολή-αναμονή: το ξύπνημα-έλεγχος (wake-polling) και η σταδιακή υποβολή εισέρχονται στον πυρήνα μαζί μέσω `submit_and_wait(1, ...)`, και οι γύροι αναμονής δεν έχουν πλέον επιπλέον συστηματική κλήση για την υποβολή.
- Επαναχρησιμοποίηση προσωρινού προχείρου: το σύντομο μονοπάτι άνοιξης και η μικρή διάχυση-συσυρροή (scatter-gather) μοιράζονται το `ScratchPool` εντός του οδηγού· τα πρόχειρα μονοπατιού και οι πίνακες `iovec` επαναχρησιμοποιούνται ανά γύρο, ενώ κατά την αδράνεια η ανακτηση γίνεται περιοριστικά βάσει του ανώτατου ορίου διατήρησης.
- Μονή αναζήτηση θύρας: τα συμβάντα ολοκλήρωσης χρησιμοποιούν ένα `get_checked_mut` για να επαληθεύσουν ταυτόχρονα τη γενιά και να αποκτήσουν τη θύρα· τα απελευθερωμένα ή ληγμένα αποτελέσματα απορρίπτονται άμεσα, χωρίς επαναληπτική αναζήτηση στον πίνακα.
- Συγχρονισμός καταστροφής: τα `LinuxFile` και `LinuxSock` μοιράζονται κοινό μονοπύρη `Rc<OwnedFd>`, και κάθε εκκρεμής πράξη κατέχει δικό της αντίγραφο· η `Drop` μέσω της προεπιλεγμένης `file_drop` / `sock_drop` απελευθερώνει ασφαλώς ως προς ακύρωση στη νήμα κλήσης, χωρίς κατάταξη εργασίας σε ουρά.
- Συνθηματική ανακτηση σε αδράνεια: το `has_dirty_reclaim` γίνεται αλήθεια μόνο όταν το slab περιέχει ανακτήσιμες σελίδες, έχει εγγραφεί hook ανακτησης ή το σταδιακό πρόχειρο υπερβαίνει το ανώτατο όριο διατήρησης, ώστε ο κύκλος αδράνειας να μπορεί να μπλοκάρει απεριόριστα χωρίς κενή εκτέλεση.
- Ορθογώνια feature slices: `uring`, `poll` και `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` μεταγλωττίζονται ανεξάρτητα μέσω feature gates· μη-Linux targets μεταγλωττίζονται σε άδειο crate, εξασφαλίζοντας ότι το upstream workspace μπορεί να ολοκληρώσει cross-platform checks.
- Hardware & environment probing: το module `tune` διαβάζει `topology/core_type` και `cpu_capacity` για διάκριση Perf/Eff cores (απουσία αρχείου ή άγνωστη τιμή θεωρείται όλα Perf), ακολουθεί τον ancestor chain του cgroup v2 `cpu.max` (ή v1 `cpu,cpuacct` mount path `cpu.cfs_quota_us`) για CPU quota, και από ACPI platform state ή battery state καθορίζει low-power mode· το `profile_env` συναρμολογεί τα αποτελέσματα σε `ProfileEnv`. Το `probe_eff_cpu_li` παρέχει τη λίστα efficiency cores στην ίδια ανίχνευση, το `confine_eff_cpu` περιορίζει blocking workers σε αυτό το σύνολο, το `bind_local_numa` ρυθμίζει `MPOL_PREFERRED` για το NUMA node του πρώτου επιτρεπόμενου core, και caller με ήδη κληρονομημένη topologia χρησιμοποιεί `bind_local_numa_node` για άμεση specification του node· όταν το kernel δεν υποστηρίζει, δικαιώματα ανεπαρκή ή node out-of-range, επιστρέφει `false` χωρίς failure.
- Κοινές Linux primitives: topologia, ρολόι, signal engine, batch directory scan, process spawn, shared memory, file watching και kernel TLS υλοποιούνται κεντρικά από το [hio_linux_sys](https://docs.rs/hio_linux_sys), αυτό το crate κάνει μόνο contract binding και re-export.

## Υπό όρους ενεργοποίηση δυνατοτήτων

| Όνομα feature   | Συνεπαγόμενα              | Νέα ικανότητες                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Default feature | `uring`, `poll`       | Διπλό backend επιλέγιο                                                                                   |
| `uring`  | —                    | `io_uring` ολοκληρωτικό loop, raw ring opcode `op_code`                                                  |
| `poll`   | `hio_epoll`           | `epoll` readiness loop                                                                             |
| `net`    | —                    | Κοινά και των δύο backends `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`· `io_uring` fixed file slot table |
| `tcp`    | `net`                 | `TcpDriver`· `io_uring` buffer-ring managed receive (με `ENOBUFS` refill) και `SEND_ZC`, `epoll` readiness-driven I/O   |
| `ktls`   | —                    | `SOL_TLS` / `TCP_ULP` key installation· με `tcp` ενεργοποιημένο, `LinuxSock` υλοποιεί `AsKtlsFd`                      |
| `udp`    | `net`                 | `UdpDriver`, 64-packet batch I/O και non-blocking burst fast path· `io_uring` επιπλέον GSO/GRO segment aggregation                   |
| `uds`    | `net`                 | Υλοποίηση `UdsDriver`, `AF_UNIX` path και abstract socket async connect & I/O                                       |
| `fs`     | —                    | `LinuxFile`, `FsDriver` positional I/O, `O_DIRECT`, `fsync`/`fdatasync`, pre-allocation και directory management            |
| `signal` | —                    | `SignalDriver`, `LinuxSignal`· και τα δύο backends μοιράζονται `sigaction` handler και wake descriptor slot                   |
| `shm`    | —                    | `ShmDriver` και `LinuxShm`                                                                      |
| `proc`   | —                    | `ProcSpawnDriver`, `proc_spawn` και `proc_kill`                                                  |
| `tty`    | —                    | `TtyDriver` και `LinuxRawGuard`                                                                 |
| `watch`  | —                    | `WatchDriver`, directory watching, process exit wait και raw descriptor wait                                           |

Απαιτείται τουλάχιστον `uring` ή `poll`, αλλιώς Linux target compilation αποτυγχάνει. Με ταυτόχρονο `fs` και `tcp`, το `LinuxDriver` υλοποιεί επιπλέον `SendFileDriver`: `io_uring` χρησιμοποιεί pipe-pool `splice`, `epoll` χρησιμοποιεί `sendfile`.

## Διάταξη αρχείων

Αυτό το crate διατηρεί μόνο backend selection και portable handle layer, οι υλοποιήσεις των δύο event loops βρίσκονται στα αντίστοιχα backend crates.

- `src/lib.rs`: οργάνωση μονάδων, υπό όρους ενεργοποίηση δυνατοτήτων και δημόσιες εξαγωγές από τη ρίζα του crate.
- `src/tune.rs`: P/E core type και efficiency core list, cgroup CPU quota, low-power state και NUMA local binding probing.
- `src/select/mod.rs`: `LinuxBackend` selection, one-shot probing, contract forwarding για `LinuxDriver` / `LinuxWake` / `LinuxPlatform` και όλα τα handle enums.
- `src/select/net.rs`: Κοινά και των δύο backends `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, και `LinuxSock` `AsKtlsFd` key installation.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Forwarding των driver contracts στο τρέχον backend `io_uring` ή `epoll`.
- Topologia, ρολόι, signal engine, batch directory scan, process spawn, shared memory, file watching και kernel TLS υλοποιούνται από hio_linux_sys, η crate root κάνει μόνο re-export `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` και kTLS interfaces.
- Η ολοκληρωτική υλοποίηση `io_uring` (kernel ABI, ring, cancellation, wake, sockets, buffer ring και file primitives) βρίσκεται στο [hio_uring](https://docs.rs/hio_uring).
- Η readiness-based υλοποίηση `epoll` βρίσκεται στο [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: επίδειξη αφύπνισης μεταξύ νημάτων, ασύγχρονης κενής λειτουργίας και επιστροφής ενταμιευτή μετά από χρονικό όριο.

## Χρήση και διεπαφές

Το παρακάτω πλήρες, εκτελέσιμο παράδειγμα αντιστοιχεί στο `examples/wake_cancel.rs`:

```rust
//! Μεικτό ξύπνημα, ασύγχρονες nop και επιστροφή buffer με timeout σε έναν Linux event loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Εκτέλεση demo.
  pub fn run() -> io::Result<()> {
    // Οι raw nop και timeout slots υπάρχουν μόνο στο completion backend.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Τα συνηθισμένα συνήθη του συστήματος δεν κατέχουν ring, οπότε μπορούν μόνο να αυξήσουν τον event counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Οι ασύγχρονες nop ολοκληρώνονται μέσω του ίδιου loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Το timeout διατηρεί το buffer ενεργό και το επιστρέφει αμετάβλητο στην λήξη.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Επιλογή backend

- Το `LinuxBackend::Auto` είναι default auto probing: η environment variable `HIO_LINUX_BACKEND` έχει προτεραιότητα, κατόπιν διαβάζεται το `/proc/sys/kernel/io_uring_disabled`, και τέλος γίνεται μία πραγματική `io_uring_setup` validation· το επιτυχώς δημιουργημένο ring χρησιμοποιείται απευθείας χωρίς επιπλέον probing ring.
- Το `HIO_LINUX_BACKEND` δέχεται `auto`, `uring`, `io_uring`, `epoll` και `poll`, άλλες τιμές επιστρέφουν `InvalidInput`.
- Το `LinuxDriver::with_backend` επιτρέπει explicit backend enforcement· request για backend που δεν συμπεριλαμβάνεται στη compilation επιστρέφει `Unsupported`.
- Το `LinuxDriver::backend` επιστρέφει το πραγματικά χρησιμοποιούμενο `IoUring` ή `Epoll`.
- Το `LinuxPlatform::new_driver` ισοδύναμο με `LinuxDriver::new`, χρησιμοποιεί auto mode.

### Βασική μονάδα οδήγησης και αφύπνιση μεταξύ πυρήνων

- Το `LinuxPlatform` υλοποιεί το `Platform` και, μέσω του `new_driver`, δημιουργεί ένα `Rc<LinuxDriver>` δεσμευμένο στο τρέχον νήμα και ένα `LinuxWake` που μπορεί να μεταφερθεί μεταξύ νημάτων.
- Το `LinuxDriver` υλοποιεί `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) και παρέχει `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` και status observation methods (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). Το `epoll` backend δεν έχει raw ring slots, αυτά τα observation methods επιστρέφουν zero ή `false`, και submit methods επιστρέφουν `Unsupported`.
- Το `LinuxWake` υλοποιεί `RemoteWake`, `wake` για συνηθισμένα threads, `wake_from_core` όταν το caller thread κατέχει driver και και τα δύο ends είναι `io_uring` προτιμά message ring direct dispatch, αλλιώς fallback `eventfd`.
- Το `op_code` παρέχει πρόσβαση στις σταθερές κωδικών λειτουργίας `io_uring` που χρησιμοποιούν οι εσωτερικοί ανιχνευτές.

### Ανίχνευση τοπολογίας και ρολόι

- Το `LinuxTopo` υλοποιεί το `Topology`, διαβάζει τους επεξεργαστές του συστήματος, τους κόμβους NUMA, τις ομάδες υπερνημάτων και τους περιορισμούς cpuset/cgroup και υποστηρίζει δέσμευση σε πυρήνες βάσει συγγένειας.
- Το `LinuxClock` υλοποιεί το `Clock` και το `mono_now_ns` επιστρέφει μονότονη χρονοσφραγίδα σε νανοδευτερόλεπτα.
- Το `platform::IS_NATIVE` υποδηλώνει αν η τρέχουσα μεταγλώττιση στοχεύει στην πλατφόρμα Linux.

### Γενικές υποδοχές και πίνακας σταθερών αρχείων

Απαιτείται η ενεργοποίηση της δυνατότητας `net`.

- Το `UnboundSock` encapsulates raw socket descriptor που δεν έχει ακόμα bind σε συγκεκριμένο event loop (υλοποιεί `AsRawFd` και `AsFd`, `domain` / `sock_type` για protocol family και type), μπορεί να migrate στο target core μέσω `sock_adopt`.
- Το `LinuxSock` αποτελείται από `io_uring` ή `epoll` variant, παρέχει `raw_fd`, `domain`, `sock_type` και `detach_fd`· το `io_uring` variant έχει επίσης fixed file slot index `fixed_idx`, που auto-unregister και close descriptor στην ownership drop.
- Τα `LinuxBufPool` και `LinuxManagedBuf` παρέχουν page-arena managed receive buffers, με observation `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`· το `io_uring` variant έχει επίσης `pbuf_active`, `enobuf_cnt` και direct `alloc`, το `epoll` variant κάνει on-demand rental μέσω kernel byte hints.
- Και τα δύο backends του `LinuxDriver` υλοποιούν `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`)· fixed file table observation (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) επιστρέφει zero στο `epoll`.

### Μεταφορά TCP και κρυπτογράφηση πυρήνα

- Με την ενεργοποίηση της δυνατότητας `tcp`, το `LinuxDriver` υλοποιεί το `TcpDriver`, το οποίο περιλαμβάνει τα `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (με υποστήριξη εγκατάστασης σύνδεσης TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` και `tcp_shutdown`.
- Με την ταυτόχρονη ενεργοποίηση των `tcp` και `ktls`, εξάγονται τα `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, οι σταθερές `TLS_CIPHER_*` και η οικογένεια δομών `TlsCryptoInfo`, ενώ το `LinuxSock` παρέχει λειτουργική υλοποίηση `AsKtlsFd` για την έγχυση κλειδιών αποστολής και λήψης στον πυρήνα.

### Ομαδική επεξεργασία UDP και συνάθροιση τμημάτων

Απαιτείται η ενεργοποίηση της δυνατότητας `udp`.

- Το `LinuxDriver` υλοποιεί το `UdpDriver`, το οποίο περιλαμβάνει σύγχρονη διαμόρφωση (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ασύγχρονη αποστολή/λήψη μεμονωμένων πακέτων και παρτίδων (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) και γρήγορες διαδρομές χωρίς αποκλεισμό (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Κάθε παρτίδα περιορίζεται σε 64 αυτοδύναμα πακέτα, ενώ το ανώτατο φορτίο μεμονωμένου πακέτου GSO προσαρμόζεται ανά οικογένεια πρωτοκόλλου σε 65507 byte για IPv4 / 65487 byte για εγγενές IPv6 (σε περίπτωση αποτυχίας ή υποβάθμισης του ανιχνευτή `gso_max_seg` επιστρέφεται 1)· όταν ο πυρήνας δεν υποστηρίζει `UDP_SEGMENT` ή επιστρέφει σφάλμα λόγω υπέρβασης του ορίου, η αποστολή διαιρείται αυτόματα ή μεταβαίνει στη διαδρομή `sendmmsg`.

### Υποδοχές τομέα Unix

Απαιτείται η ενεργοποίηση της δυνατότητας `uds`.

- Το `LinuxDriver` υλοποιεί το `UdsDriver`, παρέχοντας τα `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` και `uds_shutdown`, με υποστήριξη υποδοχών διαδρομής και αφηρημένου χώρου ονομάτων.

### Λειτουργίες αρχείων και αποστολή μηδενικής αντιγραφής

- Με το `fs` feature enabled, export `LinuxFile` (`raw_fd` και `AsRawFd`), `LinuxDriver` υλοποιεί `FsDriver`, `Cap::direct_io` truthy, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (στο `io_uring`, `SyncMode::Data` και `SyncMode::Barrier` χρησιμοποιούν `IORING_FSYNC_DATASYNC`, στο `epoll` αντίστοιχα `fdatasync`, `SyncMode::Full` χρησιμοποιεί `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, και `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Με ταυτόχρονο `fs` και `tcp`, `LinuxDriver` υλοποιεί `SendFileDriver::send_file_raw`: `io_uring` cache-άρει per-core pipe pairs και asynchronously μεταφέρει file regions μέσω `splice` σε streaming socket, `epoll` χρησιμοποιεί `sendfile(2)` για την ίδια zero-copy transmission.
- `io_uring` supports fixed buffers: `register_buf_li` registers `IORING_REGISTER_BUFFERS` μέσω `IoSliceRaw` list, `file_read_fixed_at` και `file_write_fixed_at` χρησιμοποιούν slot index για `READ_FIXED` / `WRITE_FIXED`, εξοικονομώντας per-transfer page lock overhead· `unregister_buf_li` deregisters, και στην driver destruction γίνεται auto-deregistration πριν από το ring close.
- `register_buf_li` είναι `unsafe` method: κατά τη διάρκεια registration, buffer addresses και lengths πρέπει να παραμένουν valid, δεν μπορούν να free ή reallocate. Το `epoll` backend δεν έχει fixed buffer table, registration επιστρέφει `Unsupported`, deregistration είναι no-op.

### Διασταυρούμενη μεταγλώττιση εκτός Linux

Σε non-Linux targets, δεν export driver, network και file types, το body του crate είναι άδειο, εξασφαλίζοντας ότι το upstream workspace μπορεί να complete cross-platform compilation και checks σε macOS, Windows κ.ά.
