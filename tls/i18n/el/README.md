[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Το επίπεδο TLS του hio. Οδηγεί άμεσα το μη-επενδεδυμένο (χωρίς buffer) μηχάνημα καταστάσεων του [rustls](https://docs.rs/rustls), λειτουργεί πάνω σε οποιαδήποτε ροή `AsyncReadRent + AsyncWriteRent` και δεν διατηρεί πλέον μόνιμα αποθεματικά I/O 16 KB ανά σύνδεση.

Μόλις το κρυπτογράφημα διαβαστεί σε ένα blok του pool buffer, παραδίδεται ως έχει στο rustls για επεξεργασία· το αποκρυπτογραφημένο καθαρό κείμενο γράφεται απευθείας στο buffer του καλούντος. Μόλις ένα blok εξαντληθεί, επιστρέφει αμέσως στο pool. Συνδέσεις keepalive σε αδράνεια δεν καταλαμβάνουν κανένα blok. Το μηχάνημα καταστάσεων στο επίπεδο χρήστη είναι περίπου 1,2 KB.

Με το χαρακτηριστικό `ktls` ενεργοποιημένο στο Linux, μόλις ολοκληρωθεί η χειραψία, τα κλειδιά I/O παραδίδονται στον πυρήνα: η προστασία εγγραφών μεταφέρεται στο socket, η μνήμη TLS στο επίπεδο χρήστη πέφτει στο 0 και αποστολείς μηδενικής αντιγραφής (zero-copy) όπως το `send_file` μπορούν να λειτουργούν απευθείας σε ήδη κρυπτογραφημένες συνδέσεις.

## Βασικά χαρακτηριστικά

- Μη-επενδεδυμένο μηχάνημα καταστάσεων (χωρίς buffer): η σύνδεση διατηρεί μόνο την κατάσταση και τον πίνακα κλειδιών του rustls, χωρίς διπλό buffer εγγραφών με δυνατότητα επέκτασης.
- Μηδενική κατανάλωση σε αδράνεια: το παράθυρο κρυπτογράφηματος (`rx_buf`) και το προσωρινό buffer καθαρού κειμένου (`PlainBuf`) είναι δύο ανεξάρτητα bloks που απαιτούνται κατά τη χρήση (on-demand). Όταν ciascuno εξαντληθεί ή βρεθεί σε αδράνεια, επιστρέφει αμέσως στο `BufPool` και το `live_block_cnt` επιστρέφει στο 0. Το παράθυρο κρυπτογράφηματος αρχίζει από 4 KB και μεγεθύνεται κατά τη χρήση.
- Διακίνηση σε επίπεδο εγγραφής: κάθε ανάγνωση/εγγραφή επεξεργάζεται μία εγγραφή. Τα μεγάλα buffers διαιρούνται αυτόματα, ενώ τα υπολείμματα καθαρού κειμένου από μικρά buffers αποθηκεύονται προσωρινά μέχρι την επόμενη ανάγνωση.
- Καθαρός μερικός κλείσιμο (half-close): το `shutdown` στο επίπεδο χρήστη στέλνει πρώτα `close_notify` και στη συνέχεια κλείνει την κατεύθυνση εγγραφής στο κάτω επίπεδο. Μετά το κλείσιμο από την απέναντι πλευρά, η ανάγνωση επιστρέφει 0· σε τριμμένο δεδομένο αναφέρεται `UnexpectedEof`.
- Μεταφόρτωση στον πυρήνα: με το χαρακτηριστικό `ktls`, γίνεται αυτόματη ανίχνευση του модуль `tls` του πυρήνα. Όταν ολοκληρωθεί η χειραψία και δεν υπάρχουν υπολείμματα δεδομένων, η λειτουργία μεταβιβάζεται στον πυρήνα. Αν ο πυρήνας δεν το υποστηρίζει, παραμένει αμετάπτωτα στο επίπεδο χρήστη.
- Διαφάνεια οδηγού (pass-through): το `TlsStream` διαδίδει το `AsDriverSock` και το `hio_fs::send_file` μπορεί να γράψει απευθείας σε ροή TLS.
- Διαπραγμάτευση ALPN: το `alpn_protocol` επιστρέφει το επιλεγμένο πρωτόκολλο εφαρμογής από τη χειραψία. Τα `h2` και `http/1.1` αποθηκεύονται σε σημάνσεις ενός byte και παραμένουν αναγνώσιμες και μετά τη μεταφόρτωση στον πυρήνα.
- Διπλής κατεύθυνσης (full-duplex) διαίρεση: το `into_split_with` χωρίζει τη σύνδεση σε μισά ανάγνωσης και εγγραφής βάσει κλεισίματος (closure) που παρέχει ο καλών. Και τα δύο μισά μοιράζονται την ίδια κατάσταση TLS, με έναν μονοπύρηνου φράκτη (lock) ανά κατεύθυνση, ώστε ανάγνωση και εγγραφή να προοδεύουν ταυτόχρονα.

## Σημασιολογία μετά τη μεταφόρτωση στον πυρήνα

Μετά τη μεταβίβαση της προστασίας εγγραφών στον πυρήνα, το επίπεδο χρήστη δεν εξετάζει πλέον καμία εγγραφή TLS, με αποτέλεσμα τρεις διαφορές:

- Αν η μεταφορά (transport) δεν υποστηρίζει ελεγκτικά μηνύματα (cmsg) `TLS_GET_RECORD_TYPE` μέσω `recvmsg`, ελεγκτικές εγγραφές μετά τη χειραψία (όπως `NewSessionTicket` στο TLS 1.3, `close_notify`) θα προκαλέσουν αποτυχία `EIO` στην ανάγνωση του πυρήνα αντί να επιστρέψουν ως καθαρό κείμενο. Σε διακομιστή που έχει μεταφορτωθεί στον πυρήνα, αν η απέναντι πλευρά διαβάζει με κανονικά `recv`/`read`, πρέπει να οριστεί `send_tls13_tickets = 0`.
- Ο πυρήνας δεν μπορεί να στείλει ενεργά `close_notify`. Το `shutdown` μετά τη μεταφόρτωση εκτελεί μόνο μερικό κλείσιμο TCP (TCP half-close).
- Το KeyUpdate και η προσωρινή αποθήκη (cache) session tickets απελευθερώνονται μαζί με το μηχάνημα καταστάσεων στο επίπεδο χρήστη και δεν συντηρούνται πλέον μετά τη μεταφόρτωση.

## Δομή μονάδων

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` και το μηχάνημα καταστάσεων.
- `src/ktls.rs`: καθαρή μετατροπή σε Rust από τα κλειδιά κυκλοφορίας σε `KtlsKey`, καθώς και ανίχνευση του πρωτοκόλλου υψηλού επιπέδου `tls` στον πυρήνα Linux.
- `src/error.rs`: `TlsError` και η αντιστοίχιση (mapping) προς `io::Error`.
- `examples/tls_echo.rs`: πλήρης παρουσίαση χειραψίας, echo και κλεισίματος.

## Χρήση

Ο client χρησιμοποιεί `TlsConnector::connect`, ο server `TlsAcceptor::accept`. Και οι δύο αποδέχονται οποιαδήποτε ροή που υλοποιεί `TlsIo` και μπορούν να μοιράζονται το ίδιο `BufPool`.

Για να ενεργοποιηθεί η μεταφόρτωση στον πυρήνα, πρώτα ενεργοποιήστε την εξαγωγή κλειδιών (secret extraction) και στη συνέχεια ενεργοποιήστε το χαρακτηριστικό `ktls` στη δομή Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Μετά τη ρύθμιση `alpn_protocols` στις ρυθμίσεις rustls, μόλις ολοκληρωθεί η χειραψία μπορείτε να ερευνήστε το αποτέλεσμα διαπραγμάτευσης:

```rust
let proto = tls.alpn_protocol();
```

## Διαίρεση ανάγνωσης/εγγραφής

Μετά την ολοκλήρωση της χειραψίας, το `TlsStream` μπορεί να διασπαστεί σε δύο μισά, ώστε ανάγνωση και εγγραφή να προοδεύουν ανεξάρτητα:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

Το `into_split_with` αποδέχεται μόνο ένα `FnOnce(S) -> (R, W)`, οπότε το επίπεδο TLS δεν εξαρτάται από συγκεκριμένο τύπο socket. Οποιοδήποτε κλείσιμο (closure) που μπορεί να διαχωρίσει τη μεταφορά είναι αποδεκτό.

Τα δύο μισά μοιράζονται την κατάσταση TLS και μονοπύρηνους φράκτες και στις δύο κατευθύνσεις: η ανάγνωση κρυπτογράφηματος καταλαμβάνει μόνο τον φράκτη ανάγνωσης, η αποστολή εγγραφών μόνο τον φράκτη εγγραφής, και ενώ το ένα μισό περιμένει το δίκτυο, το άλλο μπορεί ακόμα να στείλει. Κάθε μισό παρέχει `is_ktls_offloaded`, `user_tls_size` και `alpn_protocol`. Μετά τη διάσπαση, το ALPN απαντάται από προσωρινή αποθήκη ενός byte. Πρωτόκολλα εκτός `h2` και `http/1.1` αναφέρονται μόνο από το `TlsStream` πριν τη διάσπαση.

Το παρακάτω πλήρες και εκτελέσιμο παράδειγμα αντιστοιχεί στο `examples/tls_echo.rs`:

```rust
//! Echoes one payload through a TLS listener and a TLS client.
//!
//! The program runs on the deterministic in-memory backend: the certificate is
//! generated in-process, both handshakes are polled by the single-core
//! executor, and the printed payload length is identical on every platform.

#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{error::Error, io, net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, DriverCfg};
use rcgen::{CertifiedKey, generate_simple_self_signed};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};

/// Server name the self-signed certificate carries.
const SERVER_NAME: &str = "localhost";

/// Bytes the client sends and expects back.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Builds the client and server configurations of one self-signed certificate.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let CertifiedKey { cert, signing_key } =
    generate_simple_self_signed(vec![SERVER_NAME.to_string()]).expect("self-signed certificate");
  let cert_der: CertificateDer<'static> = cert.der().clone();
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(signing_key.serialize_der()));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder()
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder()
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let connector = TlsConnector::new(client_cfg);
  let acceptor = TlsAcceptor::new(server_cfg);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // The server accepts one connection, reads one payload and echoes it back.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // The client closes first; the echo stays readable until then.
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, io::Error>(PAYLOAD_LEN)
    });

    let bound = TcpSock::new_v4(core).set_nodelay(true);
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // The close notification of the client ends the server read, and the
    // server answers with its own before the transport is closed.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), io::Error>(())
  })?;
  Ok(())
}
```
