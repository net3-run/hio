# hio

Ασύγχρονο front-end runtime ανά thread, ανά πυρήνα. Οι εφαρμογές εξαρτώνται μόνο από αυτό το ένα crate· το backend πλατφόρμας επιλέγεται στατικά στο χρόνο μεταγραφής: Linux με io_uring ή epoll, macOS με kqueue, Windows με IOCP, bare-metal με τον δακτύλιο ολοκλήρωσης που παρέχει η πλατφόρμα.

Κάθε στρώση ενεργοποιείται κατ' απαίτηση: δικτύωση (TCP/UDP/UDS), αρχεία, DNS, TLS, HTTP client, σήματα, χρονοδιακόπτες, διασκόπιση μεταξύ πυρήνων και κανάλια. Δεν υπάρχει καθολική ληστεία εργασίας ούτε κοινή κατάσταση μεταξύ πυρήνων· κάθε πυρήνας κατέχει δικό του οδηγό, pool buffer και ουρά εργασιών, και η συνεργασία μεταξύ πυρήνων γίνεται μόνο μέσω μηνυμάτων και αφυπνήσεων.

## Βασικά χαρακτηριστικά

- Μονή εξάρτηση: η εφαρμογή γράφει μόνο `use hio::...`· τα backend και τα domain packages συναρμολογούνται στατικά μέσω features, οπότε η επιλογή πλατφόρμας δεν επιλύεται σε κάθε κλήση.
- Αποκλεισμός ανά πυρήνα: ένας `Runtime` οδηγεί έναν πυρήνα· οι εργασίες δεν απαιτούν `Send`, και ο οδηγός, το pool buffer και η ουρά δεν διασχίζουν threads.
- Στατικοί ψευδώνυμοι πλατφόρμας: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` δεσμεύονται στο σύστημα-στόχο κατά τη μεταγραφή, και ο επιχειρησιακός κώδικας μονομορφώνεται ανάλογα.
- Προφίλ υλικού: το `RuntimeBuilder` παραθέτει βάθος δακτυλίου, τρόπο αναμονής και όριο pool αποκλεισμού βάσει preset και ανίχνευσης υλικού· το `Runtime::profile` αναφέρει τις τιμές που ισχύουν πράγματι.
- Διπλό σημείο εισόδου: `Runtime::block_on` για χειροκίνητη οδήγηση· `#[hio::main]` και `#[hio::test]` συναρμολογούν μονοπύρηνo ή συμμετρικό πολυπύρηνo σημείο εισόδου στο χρόνο μεταγραφής.
- Ορθογώνια features: δικτύωση, αρχεία, DNS, TLS, HTTP, σήματα, κανάλια και cross-core mesh γίνονται gate ανά ανεξάρτητα· οι στρώσεις που δεν είναι ενεργές δεν εισέρχονται στο γραφήμα εξαρτήσεων.
- Bare-metal front-end: υπό `target_os = "none"` μεταγράφεται με `#![no_std]` + `alloc`, διατηρεί τους domain τύπους και αφαιρεί το `Runtime` που είναι αποκλειστικό host.

## Χρήση και διεπαφή

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Δημιουργία μονοπύρηνου runtime, με το event loop δεσμευμένο στο τρέχον thread.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Οι εργασίες δεν απαιτούν Send· μπορούν να capture μονοthread καταστάσεις όπως Rc και RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Μονοπύρηνo runtime

`Runtime::new` κατασκευάζει με προεπιλεγμένη ρύθμιση· όταν χρειάζεται συγκεκριμένο backend, προφίλ ή δέσμευση πυρήνα, χρησιμοποιήστε `RuntimeBuilder`.

- `RuntimeBuilder::new`: προεπιλογή `Backend::Auto`, `ProfilePreset::Balanced`, χωρίς δέσμευση πυρήνα.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` και `Iocp`· αν οριστεί loop που δεν υποστηρίζεται στην τρέχουσα πλατφόρμα, το `build` επιστρέφει `Unsupported`.
- `preset` / `profile`: επιλογή προφίλ ή άμεση τοποθέτηση προαποκεκριμένου `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: δέσμευση σε έναν λογικό πυρήνα, ομάδα πυρήνων ή το πλησιέστερο NUMA node.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: κλίμακα χρονικού τροχού και γεωμετρία δακτυλίων.
- `build`: δημιουργεί `Runtime`· pollings ή καταχωρήσεις που απορρίπτονται από τον πυρήνα υποβαθμίζονται και αναφέρονται πιστά από το `profile`.

Το `Runtime` παρέχει:

- `block_on`: οδηγεί ένα future στο τρέχον thread, εγκαθιστώντας ενεργό πλαίσιο οδηγού κατά τη διάρκεια εισόδου.
- `spawn` / `spawn_in`: τοποθετεί `!Send` εργασίες στην ομάδα διασκόπισης του πυρήνα, επιστρέφοντας αναμενόμενο `JoinHandle`.
- `spawn_blocking`: παραδίδει αποκλειστικό closure σε καθυστερημένα-ξεκινούμενο pool worker threads του πυρήνα.
- `set_group_share` / `group_share`: ρύθμιση της δίκαιης μερίδας της ομάδας διασκόπισης.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: ανάγνωση του οδηγού, των ικανοτήτων, του προφίλ και της λαβής αφύπνισης του πυρήνα.
- `current_driver` / `try_current_driver`: ανάκτηση του οδηγού του τρέχοντος πυρήνα από το εσωτερικό του runtime.

### Πολυπύρηνες λειτουργίες και σημεία εισόδου μέσω macros

`run_each`: δημιουργεί δεσμευμένο `Runtime` για κάθε πυρήνα, εκτελεί συμμετρικά το ίδιο closure και συγκεντρώνει αποτελέσματα κατά σειρά πυρήνα.

```rust
use hio_trait::Placement;

// 4 πυρήνες επιστρέφουν τον ίδιο δείκτη τους.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` και `#[hio::test]` επανεξαγέρνονται από [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) μέσω της λειτουργίας `macro`. Προεπιλογή `mode = "master"`· στο `mode = "each"` κάθε πυρήνας εκτελεί ένα αντίγραφο και επιστρέφεται η τιμή του πυρήνα 0.

```rust
use std::io;

// Συναρμολόγηση μονοπύρηνου σημείου εισόδου στο χρόνο μεταγραφής.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Προφίλ υλικού

Το `ProfilePreset` περιλαμβάνει `Balanced`, `Latency`, `Throughput` και `LowMemory`. Το `Runtime::profile` επιστρέφει το βάθος δακτυλίου, `poll_mode`, `napi`, `page_byte` κ.λπ. που δεχτεί ο οδηγός· αιτήματα που απορρίπτονται από τον πυρήνα εμφανίζονται με τιμές υποβύθισης, χωρίς τα ζητούμενα να παρουσιάζονται ως πραγματικά.

### Επανεξαγωγή μονάδων

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` και `hio::tty` εκθέτουν τα αντίστοιχα τύπα των αντίστοιχων crate μέσω features. Το `hio::time` παρέχει `sleep`, `timeout` και `interval`· το `hio::topo` παρέχει ανίχνευση τοπολογίας, κατάλογο διαθεσίμων πυρήνων και δέσμευση πυρήνα.

## Πύλωση features

| Λειτουργία   | Συν-ενεργοποίηση                | Νέα ικανότητα                                          |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Προεπιλογή   | `macro`                         | `Runtime`, πλατφορμικοί ψευδώνυμοι και macro entry    |
| `macro`    | Καμία                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Καμία                           | Πρωτότυπα συγχρονισμού μονού πυρήνα μέσω `hio::sync` |
| `mesh`     | Καμία                           | Διασκόπιση μεταξύ πυρήνων μέσω `hio::mesh`            |
| `chan`     | `hio_chan/rt`                   | Αποκλειστικά και ασύγχρονα κανάλια μέσω `hio::chan`  |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Backend `net`                   | Βασικό σετ socket μέσω `hio::net`                     |
| `tcp`      | `net`                           | TCP ροές και ακρόαση μέσω `hio::tcp`                  |
| `udp`      | `net`                           | Δατόγραμμα και μαζική αποστολή/λήψη μέσω `hio::udp`   |
| `uds`      | `net`                           | Unix domain socket μέσω `hio::uds`                    |
| `dns`      | `net`, `udp`, `sync`           | Αποκωδικοποιητής μέσω `hio::dns`                      |
| `fs`       | Backend `fs`                    | Ασύγχρονα αρχεία μέσω `hio::fs`                       |
| `tls`      | `hio_tls/ktls`                  | TLS ροές μέσω `hio::tls`                              |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | HTTP client μέσω `hio::req`                           |
| `req-json` | `req`                           | Σώμα αίτηματος JSON                                   |
| `signal`   | `hio_signal`                    | Ροές σημάτων μέσω `hio::signal`                       |
| `shm`      | `chan`                          | Κοινοχρησιμοποιούμενη μνήμη μέσω `hio::shm`          |
| `watch`    | Backend `watch`                 | Παρακολούθηση καταλόγων και τοποθετήσεων μέσω `hio::watch` |
| `proc`     | Backend `proc`                  | Υποδιαδικασίες μέσω `hio::proc`                      |
| `tty`      | Backend `tty`                   | Πληροφορίες τερματικού μέσω `hio::tty`                |
| `ext`      | Επεκτάσεις `fs`, `net`         | Επεκτεταμένες επιλογές αρχείων και socket            |
| `pass`     | `uds`                           | Μεταφορά descritors Unix domain                      |
| `bare`     | `hio_bare`                      | Bare-metal backend                                  |
| `full`     | Όλα                             | Πλήρης συναρμολόγηση                                 |

`target_os = "none"` επιτρέπει μόνο τις τομές `bare`, `net`, `fs` και `watch`: τα `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` και `mock` που είναι αποκλειστικά host δεν είναι διαθέσιμα σε bare-metal· η ενεργοποίηση τους παράγει σαφή διάγνωση μέσω `compile_error!`.
