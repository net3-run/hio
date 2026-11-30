[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Η στρώση ανάλυσης DNS του hio. Εκτελεί αναζητήσεις ονομάτων τομέα σε αсинχρονο μονοπυρικό χρόνο εκτέλεσης, χωρίς να ρίπει πλέον συγχρονισμένες αποκλειστικές κλήσεις όπως το `getaddrinfo` σε νηματοκοινότητες. Τα socket προέρχονται από το [hio_net](https://docs.rs/hio_net), ενώ η σύμβαση οδηγών αποστολής-λήψης από το [hio_trait](https://docs.rs/hio_trait).

Το μήνημα ερωτήματος γράφεται σε σταθερό buffer στοίβα και η απάντηση αντισκοπιάζεται πάνω στο ίδιο το μήνημα· τα αποτελέσματα ανάλυσης αποκρυμίζονται εντός πυρήνα με βάση το TTL και παράλληλα ερωτήματα με το ίδιο όνομα στέλνουν μόνο ένα μήνημα δικτύου. Τα διπλού stack ονόματα τομέα αναλύονται παράλληλα για `A` και `AAAA` σύμφωνα με το RFC 8305 και στη συνέχεια ανταγωνίζονται για δημιουργία σύνδεσης με διασταυρωμένη λίστα διευθύνσεων.

## Βασικά χαρακτηριστικά

- Κωδικοποίηση-αποκωδικοποίηση χωρίς συναρμολόγηση σωρού: το `encode_query` γράφει το ερώτημα σε σταθερό στοιχείο στοίβα 512 bytes και το `decode_reply` διαβάζει την απάντηση στη θέση. Οι δείκτες συμπίεσης ονόματος επιτρέπουν μόνο αυστηρά προς τα πίσω μεταφορές, με όρια στον αριθμό μεταφορών, τα όρια προορισμού και το μήκος ονόματος. Ψευδοκύκλιοι μεταφορών δείκτη επιστρέφουν `PointerLoop` ή `MalformedPkt`.
- Στενός προσωρινός απορρήτιμος TTL: LRU διπλής λίστας με σταθερό όριο, τα slots επαναχρησιμοποιούνται από τη λίστα άδειων θέσεων και ο προσωρινός απορρήτιμος σταματά να μεγαλώνει όταν φτάσει το όριο. Κάθε είσοδος καταγράφει την απόλυτη στιγμή λήξης και ο-hook ανακύκλωσης 1 Hz καθαρίζει ληγμένες εισόδους.
- Συγχώνευση ερωτημάτων σε εξέλιξη: παράλληλα ερωτήματα με το ίδιο `(όνομα τομέα, τύπος)` μοιράζονται ένα `Notify`, μόνο ο πρώτος καλών προσπελάζει το δίκτυο και οι υπόλοιποι καλούντες διαβάζουν το ίδιο αποτέλεσμα μετά την ξύπνηση. Όταν ο ηγέτης ακυρωθεί, δημοσιεύεται επίσης αποτέλεσμα timeout ώστε οι μεταγενέστεροι να μην κρεμάσουν οριστικά.
- Διπλού stack αγώνας: πρώτα αναζητούνται ταυτόχρονα `AAAA` και `A`, η οικογένεια που πετυχαίνει χρησιμοποιείται αμέσως· όταν το `A` πετύχει πρώτο, η άλλη οικογένεια αποκτά 50 ms χρόνο ανακούφισης και όταν μια οικογένεια αποτύχει ή είναι άδεια, η άλλη συνεχίζει να περιμένει μέχρι το timeout της δικής της αναζήτησης, χωρίς πρόωρη εγκατάλειψη λόγω αποτυχίας μόνο μιας οικογένειας. Κατά τη δημιουργία σύνδεσης, τα IPv6 και IPv4 διατάσσονται εναλλάξ, με διακοπή 250 ms για κάθε προσκόμιση· όταν η μόνη εξέλιξη αποτύχει, ξεκινά αμέσως η επόμενη διεύθυνση και η πρώτη επιτυχής σύνδεση ακυρώνει όλα τα χθαμαμένα tasks και ανακτά τα socket τους.
- Διαδρομές UDP και TCP: οι συνηθισμένες απαντήσεις περνούν από UDP· όταν το χαρακτηριστικό `tcp` είναι ενεργοποιημένο και ο οδηγός υλοποιεί `TcpDriver`, οι απαντήσεις με σημαία περικοπής μεταφράζονται αυτόματα σε TCP ερωτήματα με πρόθεση μήκους δύο bytes.
- Διαμόρφωση συστήματος: το `load_system_cfg` διαβάζει τα `/etc/resolv.conf` και `/etc/hosts`. Όταν τα αρχεία απουσιάζουν, γίνεται επιστροφή σε `127.0.0.1:53` και άδειο πίνακα ονομάτων, με συνεπή συμπεριφορά σε sandbox και περιβάλλον Miri.

## Δομή μονάδας

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` και προστασία δείκτες συμπίεσης.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` και `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, πίνακας slots LRU και συγχώνευση ερωτημάτων σε εξέλιξη.
- `src/resolver.rs`: `Resolver`, υπεύθυνος για πίνακα ονομάτων, προσωρινό απορρήτιμο, ερωτήματα UDP και επιστροφή TCP.
- `src/eyeball.rs`: διασταύρωση διευθύνσεων, αγώνας ανάλυσης διπλού stack και αγώνας δημιουργίας σύνδεσης.
- `examples/dns_resolve.rs`: πλήρης επίδειξη ανάλυσης, διασταύρωσης διευθύνσεων και αγώνα.

## Παράδειγμα χρήσης

Το ακόλουθο πλήρες εκτελέσιμο παράδειγμα αντιστοιχεί στο `examples/dns_resolve.rs`:

```rust
//! Resolves one dual-stack name and races the resulting addresses.
//!
//! The program runs on the deterministic in-memory backend: a task plays the
//! name server, the resolver sends real datagrams through the mock fabric and
//! the executor advances the simulated clock. The printed address order is
//! therefore identical on every platform.
//!
//! With `--features tcp` the example also resolves and connects through
//! [`hio_dns::connect_happy`], which retries a truncated UDP reply over TCP and
//! then applies the same connection race.

use std::{
  error::Error,
  io,
  net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut};
#[cfg(feature = "tcp")]
use hio_dns::connect_happy;
use hio_dns::{DnsCfg, MAX_PKT_LEN, QType, Resolver, interleave_addr_li, race_connect, reply_flag};
use hio_exec::Executor;
use hio_mock::{MockDriver, MockSock};
use hio_net::{NetCore, SockOpt};
use hio_trait::{Domain, DriverCfg, SockType, TcpDriver, UdpDriver};

/// Port the example connects to.
const PORT: u16 = 8080;
/// TTL of every answer the example server returns.
const TTL: u32 = 60;

/// Opens and adopts one unbound stream socket.
fn open_stream(core: &NetCore<MockDriver>) -> io::Result<MockSock> {
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &SockOpt::new())?;
  unbound.adopt(core.driver())
}

/// Binds one datagram socket on an ephemeral loopback port.
fn bind_udp(core: &NetCore<MockDriver>) -> io::Result<(MockSock, SocketAddr)> {
  let unbound = core.open_unbound(Domain::V4, SockType::Dgram, &SockOpt::new())?;
  let sock = unbound.adopt(core.driver())?;
  core
    .driver()
    .udp_bind(&sock, SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
  let local = core.driver().udp_local_addr(&sock)?;
  Ok((sock, local))
}

/// Echoes the question of `query` with one loopback answer.
fn reply_pkt(query: &[u8], ip: IpAddr) -> Vec<u8> {
  let mut out = query.to_vec();
  out[2..4].copy_from_slice(&reply_flag(false, 0).to_be_bytes());
  out[6..8].copy_from_slice(&1u16.to_be_bytes());
  out[8..12].fill(0);
  let qtype_off = query.len() - 4;
  let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
  out.extend_from_slice(&[0xC0, 0x0C]);
  out.extend_from_slice(&qtype.to_be_bytes());
  out.extend_from_slice(&1u16.to_be_bytes());
  out.extend_from_slice(&TTL.to_be_bytes());
  match ip {
    IpAddr::V4(v4) => {
      out.extend_from_slice(&4u16.to_be_bytes());
      out.extend_from_slice(&v4.octets());
    }
    IpAddr::V6(v6) => {
      out.extend_from_slice(&16u16.to_be_bytes());
      out.extend_from_slice(&v6.octets());
    }
  }
  out
}

/// Answers `A` with `127.0.0.1` and `AAAA` with `::1` until the loop is dropped.
async fn serve(driver: Rc<MockDriver>, sock: MockSock) {
  loop {
    let (res, buf) = driver
      .udp_recv_from(&sock, LocalBufMut::with_cap(MAX_PKT_LEN))
      .await;
    let Ok((n, src)) = res else {
      continue;
    };
    let query = &buf.as_slice()[..n];
    let qtype_off = query.len() - 4;
    let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
    let ip = if qtype == QType::Aaaa.code() {
      IpAddr::V6(Ipv6Addr::LOCALHOST)
    } else {
      IpAddr::V4(Ipv4Addr::LOCALHOST)
    };
    let pkt = reply_pkt(query, ip);
    let _ = driver
      .udp_send_to(&sock, LocalBuf::copy_from_slice(&pkt), src)
      .await;
  }
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (server, nameserver) = bind_udp(&core)?;
  let _server_task = exec.spawn(serve(Rc::clone(&driver), server));

  let cfg = DnsCfg::new()
    .with_nameserver_li(vec![nameserver])
    .with_timeout(Duration::from_secs(5))
    .with_attempt_cnt(1);
  let resolver = Resolver::new(core.clone(), cfg);

  let listener = open_stream(&core)?;
  core
    .driver()
    .tcp_bind(&listener, SocketAddr::from((Ipv4Addr::LOCALHOST, PORT)))?;
  core.driver().tcp_listen(&listener, 16)?;

  exec.block_on(async {
    let v4_li = resolver.resolve("example.com", QType::A).await?;
    let v6_li = resolver.resolve("example.com", QType::Aaaa).await?;
    println!("A    {v4_li:?}");
    println!("AAAA {v6_li:?}");

    let addr_li = interleave_addr_li(&v6_li, &v4_li, PORT);
    println!("race {addr_li:?}");
    let dial_core = core.clone();
    let sock = race_connect(addr_li, Duration::from_millis(250), move |addr| {
      let core = dial_core.clone();
      async move {
        let unbound =
          core.open_unbound(Domain::from_addr(addr), SockType::Stream, &SockOpt::new())?;
        let sock = unbound.adopt(core.driver())?;
        core.driver().tcp_connect(&sock, addr).await?;
        Ok(sock)
      }
    })
    .await?;
    println!("connected {:?}", core.driver().tcp_peer_addr(&sock)?);
    drop(sock);

    #[cfg(feature = "tcp")]
    {
      let (sock, peer) = connect_happy(&resolver, "example.com", PORT).await?;
      println!("happy {peer:?}");
      drop(sock);
    }
    Ok::<(), Box<dyn Error>>(())
  })?;
  Ok(())
}
```

## Διεπαφή ανάλυσης

Το `Resolver::resolve` αναζητά με σειρά πίνακα ονομάτων, προσωρινό απορρήτιμο TTL, συγχώνευση σε εξέλιξη και ερώτημα UDP, επιστρέφοντας λίστα διευθύνσεων του ζητούμενου τύπου. Τα ονόματα τομέα μετατρέπονται σε μικρά και αφαιρείται το τελικό σημείο· τα IP literals επιστρέφουν τον εαυτό τους.

Το `Resolver::resolve_auto` είναι διαθέσιμο όταν το χαρακτηριστικό `tcp` είναι ενεργοποιημένο. Εκτελεί πρώτα την ίδια διαδρομή UDP και μετά από σημαία περικοπής μεταβαίνει αυτόματα σε ερώτημα TCP, εγγράφοντας το πλήρες αποτέλεσμα στο ίδιο το προσωρινό απορρήτιμο.

Το `connect_happy` αναλύει επίσης διπλού stack διευθύνσεις μέσω του `Resolver::resolve_auto`, οπότε οι περικομμένες απαντήσεις UDP συμπληρώνονται πρώτα μέσω TCP πριν εισέλθουν στο αγώνα δημιουργίας σύνδεσης.

Το `Resolver::new` χρησιμοποιεί το ρολόι συστήματος και το προεπιλεγμένο προσωρινό απορρήτιμο· το `Resolver::with_cache` αποδέχεται προσαρμοσμένο προσωρινό απορρήτιμο, χρήσιμο για δοκιμές ή κοινή χρήση υπαρχουσών αποτελεσμάτων.

## Διεπαφή κωδικοποίησης-αποκωδικοποίησης

Το `QType` αναπαριστά `A` ή `AAAA`. Το `encode_query` γράφει ένα αναδρομικό ερώτημα στο στοιχείο στοίβα 512 bytes του καλούντος και επιστρέφει το μήκος· το `decode_reply` επαληθεύει τον αριθμό συναλλαγής, τα bits απάντησης και τους δείκτες συμπίεσης, εξάγοντας τη σημαία περικοπής, το ελάχιστο TTL και τα εγγραφές διευθύνσεων.

## Διεπαφή διαμόρφωσης

Το `DnsCfg` αποθηκεύει τη λίστα servers ονομάτων, τον πίνακα ονομάτων, το timeout ανά πρόσβαση και τον αριθμό γυρών επανάληψης. Προεπιλεγμένο timeout 250 ms και δύο γύροι επανάληψης.

Τα `parse_resolv_conf` και `parse_host_file` είναι καθαρές συναρτήσεις ανάλυσης κειμένου που δεν προσεγγίζουν το σύστημα αρχείων. Το `load_system_cfg` διαβάζει τα αρχεία πλατφόρμας και γεμίζει τη διαμόρφωση· όταν τα αρχεία δεν υπάρχουν, διατηρείται ο server loopback και άδειος πίνακας ονομάτων.

## Διεπαφή προσωρινού απορρήτου

Το `DnsCache` αποθηκεύει λίστες διευθύνσεων με κλειδί `QueryKey`. Το `insert` γράφει με δευτερολεπτικό TTL, το `get` διαβάζει και ανανεώνει τη σειρά LRU και το `evict_expired` καθαρίζει άμεσα ληγμένες εισόδους. Κατά τη δημιουργία του προσωρινού απορρήτου, αν το περιβάλλον έχει ήδη εισέλθει σε πυρήνα, καταγράφεται αυτόματα hook ανακύκλωσης 1 Hz.

## Διεπαφή αγώνα

Το `interleave_addr_li` παράγει εναλλακτική λίστα διευθύνσεων στόχου κατά IPv6 και IPv4.

Το `race_resolve` επεξεργάζεται ταυτόχρονα τις δύο οικογένειες διευθύνσεων, η οικογένεια που φτάνει πρώτη χρησιμοποιείται αμέσως και η άλλη αποκτά 50 ms χρόνο ανακούφισης.

Το `race_connect` ξεκινά διαδοχικά προσπάθειες σύνδεσης με τη δεδομένη διακοπή και ακυρώνει τα υπόλοιπα tasks μετά την επιστροφή του πρώτου επιτυχούς αποτελέσματος.

Το `connect_happy` είναι διαθέσιμο όταν το χαρακτηριστικό `tcp` είναι ενεργοποιημένο, συνδυάζοντας ανάλυση, διασταύρωση διευθύνσεων και αγώνα δημιουργίας σύνδεσης σε μία κλήση, επιστρέφοντας τη νικητή ροή και τη διεύθυνση αντίπαλου μέλους.
