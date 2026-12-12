# hio

Πολυπλατφορμικό ασύγχρονο εκτελεστικό συστήματος με ένα μόνο νήμα ανά ταμείο και χαμηλή κατανάλωση ήρεμης μνήμης, σχεδιασμένο ειδικά για αποθηκευτικούς εγκέδρους και πολυδιαδρομική δικτυακή μεταφορά.

Κάθε εκτελεστικός πυρήνας εκτελεί αυτόνομα ιδιωτικό κύκλο γεγονότων και πορτοφολία μνήμης, η ζεστή διαδρομή απαλλάσσεται από ατομικές ενέργειες και ανταγωνισμό κλειδαριών, και μετά την υποχώρηση της πλημμύρας υψηλής παραλλαγματικότητας, επιστρέφει αυτόματα την άδεια φυσική μνήμη στο λειτουργικό σύστημα.

## Αξιολόγηση απόδοσης

Ναϊτίβ μίγξη σε 11 πραγματικά μηχανικά, σε σύγκριση στο ίδιο μηχάνημα με τα `tokio`, `smol`, `compio`, `monoio` και διάφορες βιβλιοθήκες καναλιών, ουρών και byte-buffer, καλύπτοντας Linux (x86_64, aarch64), macOS και Windows, με 103 συγκρίσιμα σενάρια συνολικά. Ο γεωμετρικός μέσος λόγος επιτάχυνσης σε όλα τα σενάρια είναι ×1.4 (τιμές > 1 σημαίνουν ότι το hio είναι γρηγορότερο):

| Περιβάλλον | # Μηχανών | Γεωμετρικός μέσος επιτάχυνσης |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Οι πρωτοκλίνες ταυτοχρονισμού (×6.6), η ανάλυση τοποθεσιών ονομάτων (×4.4), οι μετρητές χρόνου (×3.8), τα σήματα (×3) και η δημιουργία εργασιών (×2.6) προηγούνται· τα κανάλια, τα δικτυακά και ο πελάτης αιτημάτων έχουν ισοφαρίσει τη βασική αναφορά (×1)· μόνο ο πίνακας κελιών (×0.7) παραμένει πίσω· τα στοιχεία βελτίωσης καταγράφονται στο [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Κατεβαρή ανασκόπηση, σύγκριση σενάριου προς σενάριο και λεπτομέρειες ανά μηχανή: [αναφορά αξιολόγησης](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Βασικά χαρακτηριστικά

- Μονοπύρηνος προγραμματισμός: κεφαλή εργασίας 56 βατών με μετρητή μετατόπισης, σταθερός δακτύλος ετοιμότητας 2 KB με εμβόλιμη συνδεδεμένη λίστα υπερχώρου, ιεραρχικός τροχός χρόνου με διπλοτράβουλο 4 KB, μνήμη διαμονής μονοπύκρου κάτω από 64 KB, μηδενικές ατομικές εντολές στα καυτά μονοπάτια.
- Ελαστική ανάκτηση φυσικών σελίδων: πίνακας κελιών δίπλου χάρτη λιβαντών για μικροσελίδες 4 KB, σε συνδυασμό με `PagedGenSlab` χωρίς διακρίσιμο και μονότονο κάτω όριο γενιάς για αποφυγή ψευδών συμπτώσεων· δεξαμενή μπουφέδων ευθυγράμμησης σελίδας σε πέντε επίπεδα επιστρέφει αυτόματα φυσική μνήμη βάσει κινητού ορίου· σε συνδυασμό με το μέσο `idle` του `hio_tcp`, σε Linux 20.000 ανενεργές συνδέσεις TCP καταναλώνουν μόλις 15 bytes στήκης ανά σύνδεση (συνολική στήκη 311.2 KiB, βλ. [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) και [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Ενεργή ολιστική πλατφόρμα: Στο Linux, τα σύγχρονα kernels (5.1+) χρησιμοποιούν κατά προεπιλογή το `io_uring` διατηρώντας αποφόρτιση στον πυρήνα· σε παλιότερα kernels ή περιορισμένα containers γίνεται αυτόματο fallback στο `epoll`. Ο backend καθορίζεται μέσω `RuntimeBuilder::backend` / `Backend` ή `HIO_LINUX_BACKEND` και ελέγχεται μέσω `Runtime::backend()` για τον πραγματικό backend· το macOS προσαρμόζεται στα επίπεδα εξυπηρέσης πυρήλων μεγάλου/μικρού μεγέθους και στις ενδείξεις bytes γεγονότων· το Windows ενσωματώνει zero-byte keepalive και αλυσίδες I/O χωρίς threads. Κάθε πλατφόρμα διαθέτει ανεξάρτητη συσκευασία με απομονωμένη μεταγλώττιση.
- Προσαρμοστική βελτιστοποίηση ανά πλατφόρμα: Κατά τη συγγραφή, ανιχνεύεται χαμηλή κατανάλωση ενέργειας, cgroup CPU quota και τοπικός κόμβος NUMA· η μηχανή μετακινείται αυτόματα σε αναμονή διακοπών, αποφεύγονται threads ελέγχου πυρήνα και οι ring queues εκχωρούνται στον τοπικό κόμβο· οι blocking threads υποβαθμίζονται ανά πλατφόρμα (επίπεδο εξυπηρέσης παρασκηνίου macOS, EcoQoS Windows, περιορισμός στο σύνολο πυρήνων ενεργειακής απόδοσης Linux), με δυνατότητα υπέρβασης μέσω `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ορθογώνια τομή δυνατοτήτων: δικτυακή βάση, μεταφορά ροής, δειγματική παράδοση, τοπικοί τομείς δομών, ανάγνωση και γραφή εγγράμματων, επεξεργασία ονομασικών δομών, κρυπτογραφική μεταφορά και υπερκειμενικές αιτήσεις λειτουργούν αμοιβαία αποσυνδεδεμένα, με ενεργοποίηση δυνατοτήτων κατά ανάγκη και μηδενική έξοδο εκπόλωσης για αδρανείς τμήματα.
- Καθαρή κυριαρχία-εκμίσθωση: η συνολική στοίβα βασίζεται σε ένα μοντέλο κυριαρχίας-εκμισθώσεως και διαχειριζόμενων παραθύρων μηδενικής εκτύπωσης, οι κρυπτογραφικές ροές χρησιμοποιούν κρυπτογράφηση/αντικρυπτογράφηση στη θέση χωρίς διπλή προστασία και υποστηρίζουν εκφόρτωση στον πυρήνα, και το κινητήριο αιτήσεων χρησιμοποιεί εσωτερικά κλειδιά τοποθεσίας και έλεγχο vector ευρούς λέξεων.

## Διαστρωματική δομή πακέτων

Ο workspace οργανώνεται σε επίπεδα κατά κατεύθυνση εξαρτήσεων: σύμβατες, θεμέλια, θεμέλιο POSIX, backend, προγραμματισμός, τομέας και πρωτόκολλα, εφαρμογές, facade, και σετ αξιολόγησης δια-εκτελεστών. Κάθε επίπεδο εξαρτάται μόνο από το κάτω, τα μέλη μπορούν να δημοσιευτούν ανεξάρτητα.

1. Στρώση συμβολαίου: `hio_trait` (πρότυπο αποσύνθεσης buffers, τοπολογία υλικού, ξύπνημα cross-core και χαρακτηριστικά ορθογωνίων drivers).
2. Στρώση βάσης: `hio_slab` (επεμβατική διπλή λίστα και πίνακας θέσεων μικροσελίδων), `hio_buf` (αποσύνθεση raw pointer, μη ατομικά slice buffers, πέντε επιπέδα memory pool και γενικοί συνδυαστές ροής), `hio_queue` (cross-process ring shared memory χωρίς locks, πίνακας θέσεων sequence-lock και συγχρονισμός αναμονής διεύθυνσης).
3. Βασικό στρώμα POSIX: `hio_posix` (συμενένη POSIX κοινή για τα backend Linux και macOS), `hio_linux_sys` (συστημικά primitives κοινά για τους δύο event loops Linux), `hio_fsblock` (blocking file engine, δημιουργία file driver forwarding μέσω `fs_driver_impl!`), `hio_reactor` (ready engine κοινός για τους δύο POSIX event loops, δημιουργία socket driver forwarding μέσω `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` και `uds_driver_impl!`).
4. Στρώμα backend: `hio_uring` (απευθείας σύνδεση στο `io_uring` χωρίς wrapper, οι multishot waiters μοιράζονται κοινή `multishot` state machine), `hio_linux` (αυτόματη προσαρμογή `io_uring` και `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, in-memory deterministic chaos test backend `hio_mock` και bare-metal backend `hio_bare`. Τα socket και file drivers του `hio_epoll` και του `hio_mac` δημιουργούνται από μακρο του βασικού στρώματος, διατηρούνται μόνο event loop, δημόσιοι handles και syscalls πλατφόρμας.
5. Στρώση προγραμματισμού: `hio_exec` (monocore event loop και lazy-start blocking pool), `hio_sync` (stack-inline zero-heap allocation primitives συγχρονισμού), `hio_mesh` (on-demand lazy allocation cross-core channel mesh), `hio_chan` (blocking και async lock-free channels).
6. Τομέας και πρωτόκολλα: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` και `hio_req`, καθώς και το κοινό πελάτη και server `hio_http_base` (γραμματική πεδίων HTTP/1.1, HTTP/2 και HTTP/3, Huffman και πρόθεμα ακεραίων), `hio_h2` (HPACK, RFC 9113 κωδικοποίηση/αποκωδικοποίηση πλαισίων και μονόπυρηνος γενιακό broadcast gate) και `hio_http1` (SWAR σάρωση control bytes, πίνακας tokens RFC 9110, διαίρεση γραμμών πεδίων, παράθυρο προανάγνωσης και αποκωδικοποίηση chunked).
7. Εφαρμογές: `hio_srv` (server HTTP/1.1, HTTP/2 και HTTP/3), `hio_srv_mw` (γενικό HTTP middleware: IP αξιόπιστου πελάτη, CORS, όριο μεγέθους σώματος αιτήματος και διάρκεια αιτήματος), `hio_restart` (αδιακοπτή παράδοση ακρόασης και eBPF traffic routing), `hio_quic` (QUIC μεταφορά), `hio_quic_dcid` (QUIC target connection ID layout, κοινό μεταξύ userspace stack και eBPF restart routing), `hio_h3` (HTTP/3 και QPACK), `hio_api_core` (μονόπυρηνος icode RPC kernel), `hio_api_cookie` (device cookie middleware και extractor), `hio_api_captcha` (captcha retry credential extractor), `hio_api_gen` (zero-macro API scanning και code generation), `hio_cert` (μονόπυρηνος δυναμική certificate cache) και `hio_cert_trait` (certificate loading σύμβαση).
8. Facade: `hio_macro` (καθαρό standard library, zero-dependency process macro) και top-level static assembly facade `hio` (όνομα πακέτου και βιβλιοθήκης είναι και τα δύο `hio`, εσωτερικά σύμβολα tuning & wiring κλείνονται με `#[doc(hidden)]`).
9. Suite αξιολόγησης: `hio_bench` (πρότυπα απόδοσης δια-ρουθινών) και `hio_bench_mem` (απόδειξη μνήμης αδρανών συνδέσεων σε απομονωμένη διεργασία).

## Εξάχρηση και διαμόρφωση συμβολομείων

Η διαμερίση εργασιών και η εξέλιξη της αρχιτεκτονικής βλέπε [issue](https://atomgit.com/net3/hio/tree/main/issue). Το όνομα του πακέτου πυλής είναι `hio`, και το όνομα της βιβλιοθήκης είναι `hio`.

Το facade ενεργοποιεί από προεπιλογή `macro`, `epoll`, `uring`· το παρακάτω μονόπυρηνος παράδειγμα απαιτεί το χαρακτηριστικό `req` (εφικτά: `tcp`, `dns`, `tls`, `fs`)· το πολυπυρηνος παράδειγμα απαιτεί `tcp`.

Παράδειγμα εξαγωγής με εξαιρετική απλότητα σε έναν πυρήνα:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Δημιουργία πελάτη και εκτέλεση αίτησης HTTPS, ανάγνωση πλήρους σώματος απάντησης
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Ευχρήστες διεπαφές

Το façade `hio::tcp` προσθέτει νέες συναρτήσεις-ευκολία βασισμένες στο τρέχον core, αποφεύγοντας τη χειροκίνητη δημιουργία `NetCore`:

```rust
#[hio::main]
async fn main() -> std::io::Result<()> {
    let listener = hio::tcp::listen("127.0.0.1:8080")?;
    let stream = hio::tcp::connect_host("example.com", 443).await?;
    // ...
    drop((listener, stream));
    Ok(())
}
```

- `listen` / `listen_reused`: Δεσμεύει διεύθυνση ακρόασης στο τρέχον runtime core· το τελευταίο ενεργοποιεί επαναχρησιμοποίηση διεύθυνσης.
- `connect`: Σύνδεση με αριθμητική διεύθυνση.
- `connect_host` (απαιτεί το χαρακτηριστικό `dns`): απευθείας σύνδεση μέσω IP literal· οι τοποθεσίες ονομάτων αναλύονται εναλλασσόμενα A/AAAA και κάθε διεύθυνση ανταγωνίζεται σε διαφορετική χρονική στιγμή· άκυρη οικογένεια ή νεκρή διεύθυνση χάνει μόνο ένα κλάσμα RTT.
- `hio::current_resolver` / `hio::try_current_resolver`: λήψη του εσωτερικού-νήματος αναλυτή του τρέχοντος πυρήνα.

Ευχρήστες διεπαφές για μπουφέδες και αρχεία:

- `hio::buf::ReadRentExt::append(buf)`: Διαβάσεις απευθείας στο εναπομείναν capacity του `Vec` και επέκταση του μήκους· αν το ελεύθερο capacity είναι μηδέν, επιστρέφει `Ok(0)`, χωρίς ενδιάμεση αλλοκάτωση.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: Η γραφή σε συγκεκριμένη θέση γίνεται shared receiver· τα backends υποβάλλουν με ρητή μετατόπιση· πολλαπλές γραφές σε μη εστιαζόμενα τμήματα μπορούν να βρίσκονται ταυτόχρονα in-flight.

Παράδειγμα συμμετρικής παρακολούθησης πολλαπλών πυρήνων (μηδενική έξοδο διαπύρηνου κάδου):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Δέσι και επαναχρησιμοποίηση διεύθυνσης ακρόασης
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Λήψη διαχειριζόμενου παραθύρου, επιστροφή ως έχει (το `write` προσαρμόζει μηδενική αντιγραφή ανάλογα με το μέγεθος φορτίου)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
