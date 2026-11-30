[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Κοινή βάση του δικτυακού σωλήνα hio. Τοποθετεί τα κοινά στοιχεία των backend μεταφοράς σε ένα ενιαίο στρώμα: in-place parsing address literals, δεξαμενές buffer που δημιουργούνται lazy ανά πυρήνα, κατασκευαστές socket options και γραμμικά handles socket που δεν έχουν ακόμη υιοθετηθεί από κανέναν πυρήνα.

Η interface σχεδιάστηκε γύρω από μονοπυρηνικό event loop. Το `NetCore<D>` κρατά έναν driver και μία δεξαμενή buffer, το `Unbound<D>` υποδηλώνει socket που έχει ρυθμιστεί αλλά δεν έχει καταχωρηθεί, το `ToSockAddr` επεξεργάζεται μόνο αριθμητικές διευθύνσεις, χωρίς DNS lookup.

## Βασικά χαρακτηριστικά

- Pareúsi διεύθυνσης χωρίς allocation: Τα `to_sock_addr` και `first_sock_addr` του `ToSockAddr` επεξεργάζονται το κείμενο in-place σε `SocketAddr`, χωρίς DNS resolution. Το `SingleAddrIter` αποθηκεύει το αποτέλεσμα σε `Option<SocketAddr>` στο stack· τα `size_hint`, `count` και `ExactSizeIterator::len` προκύπτουν όλα από αυτό το ένα πεδίο. Υλοποιημένα για `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` και `&T`· άκυρο κείμενο επιστρέφει `NetError::InvalidAddr`, άδεια πηγή επιστρέφει `NetError::EmptyAddr`.
- Λazy δεξαμενή buffer: Το `NetBufPool<D>` χρησιμοποιεί δύο `OnceCell` για να κρατήσει ξεχωριστά το driver-hosted pool και το τοπικό arena pool. Τα `NetBufPool::new` και `NetCore::new` δημιουργούν μόνο άδειες θέσεις, χωρίς allocation buffer· το `driver_pool` ζητά από `NetDriver::buf_pool_new` μόνο στη πρώτη κλήση, η αποτυχία δεν cache, η επόμενη κλήση ξαναπροσπαθεί· το `local_pool` δημιουργεί pool με `BufPool::with_cfg` μόνο στη πρώτη κλήση. Το `alloc(size)` επιλέγει το ελάχιστο `SizeClass` που χωράει το `size`, το `alloc_class(class)` παίρνει άμεσα το συγκεκριμένο size class.
- Reclaim hook 1 Hz: Αν το τοπικό pool δημιουργηθεί ήδη εντός `hio_exec::CoreContext`, καταχωρείται ως `ReclaimHook` μέσω `hio_exec::try_register_reclaim`· ο reclaim tick κάθε δευτερολέπτου του executor καλεί το `on_reclaim` για να απελευθερώσει το idle arena. Το `is_reclaim_registered` αναφέρει το αποτέλεσμα καταχώρησης· όταν δεν είμαστε εντός context, το μένει χωρίς καταχώρηση και επιτρέπεται δημιουργία pool πριν τον κύκλο εκκίνησης. Το `trim_idle_rss(now_ns)` εκτελεί χειροκίνητα την ίδια reclaim διαδικασία όταν το pool υπάρχει ήδη· pool που δεν έχει δημιουργηθεί δεν δημιουργείται εξ' αυτής της· το `NetBufPool` αποрегистриει το hook στο destructor.
- Γραμμικά unbound handles: Το `Unbound<D>` encapsulates το `NetDriver::UnboundSock`, αποθηκεύει `Domain` και `SockType`, μετακινείται by value between threads. Το `adopt` καταναλώνει το handle και καλεί `NetDriver::sock_adopt` στον πυρήνα προορισμού, οπότε ο ίδιος descriptor δεν μπορεί να καταχωρηθεί δύο φορές. Το `SockOpt` είναι copyable builder για `SockCfg`, με `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` και `with_v6_only`. Το `NetCore<D>` μοιράζει driver και pool μέσω δύο `Rc`, το `clone` αυξάνει απλώς το reference count.
- Χαμηλή coupling και χωρίς thread synchronization: Η crate εξαρτάται μόνο από `hio_trait`, `hio_buf` και `hio_exec` (εκτός από `thiserror`), όχι από `hio_sync`, `hio_dns` ή protocol crates. Το `NetBufPool` χρησιμοποιεί `PhantomData<*mut ()>` για να διατηρεί `!Send + !Sync`, το `NetCore<D>` κληρονομεί τον ίδιο περιορισμό μέσω του `Rc<NetBufPool<D>>`· between threads μετακινείται μόνο η ownership του `Unbound<D>`. Η κατάσταση του pool οργανώνεται με `Rc`, `Cell` και `RefCell`, χωρίς atomic instructions και locks.

## Δομή modules

- `src/lib.rs`: Δηλώσεις modules, crate-level documentation, global lint constraints και re-exports στο root της crate.
- `src/error.rs`: Τα failure branches του `NetError`, το type alias `Result<T>` και η conversion σε `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` και όλες οι implementations address sources.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` και `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` και `NetCore<D>`.
- `examples/net_base.rs`: Πλήρης demonstration parsing διεύθηνσεων, lazy buffer pools και unbound sockets.

## Παραδείγματα χρήσης

Το εξής πλήρες runnable example αντιστοιχεί στο `examples/net_base.rs`:

```rust
//! Parse socket addresses in place, borrow lazily created pool buffers and
//! adopt a linear unbound socket on one core.

use std::{
  error::Error,
  net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use hio_buf::SizeClass;
use hio_exec::CoreContext;
use hio_mock::MockDriver;
use hio_net::{DEFAULT_DRIVER_BUF_CAP, DEFAULT_DRIVER_BUF_LEN, NetCore, SockOpt, ToSockAddr};
use hio_trait::{Domain, DriverCfg, SockType};

/// Parses text and value sources without touching the heap.
fn parse_demo() -> Result<(), Box<dyn Error>> {
  // A text literal is parsed in place: no DNS lookup and no intermediate
  // string. IPv4 and IPv6 literals share the same entry point.
  let v4 = "127.0.0.1:8080".first_sock_addr()?;
  let v6 = "[::1]:443".first_sock_addr()?;
  assert_eq!(v4.to_string(), "127.0.0.1:8080");
  assert_eq!(v6.to_string(), "[::1]:443");

  // An address value plus a port is already in memory, so the tuple source
  // only wraps it into a `SocketAddr`.
  let pair4 = (IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 9000).first_sock_addr()?;
  let pair6 = (IpAddr::V6(Ipv6Addr::LOCALHOST), 9001).first_sock_addr()?;
  assert_eq!(pair4.to_string(), "10.0.0.1:9000");
  assert_eq!(pair6.to_string(), "[::1]:9001");

  println!("v4={v4} v6={v6} pair4={pair4} pair6={pair6}");
  Ok(())
}

/// Creates both pools on first use and adopts one unbound socket.
fn core_demo() -> Result<(), Box<dyn Error>> {
  let cfg = DriverCfg::new();
  let (driver, _wake) = MockDriver::new(&cfg)?;
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  let core = NetCore::new(driver);

  // `NetCore::new` wraps an uninitialised pool: neither backing pool exists
  // yet, so constructing the core allocates no buffer storage.
  assert!(!core.pool().is_driver_init());
  assert!(!core.pool().is_local_init());
  assert!(!core.pool().is_reclaim_registered());

  // The first local borrow creates the arena pool. Because this runs inside an
  // entered core context, the pool also registers its 1 Hz reclaim hook.
  let block = core.pool().alloc_class(SizeClass::K1);
  assert_eq!(block.class(), SizeClass::K1);
  assert_eq!(block.cap(), SizeClass::K1.block_size());
  assert_eq!(block.len(), 0);
  assert!(core.pool().is_local_init());
  assert!(core.pool().is_reclaim_registered());

  // `alloc` picks the smallest class that holds the requested size.
  let sized = core.pool().alloc(3000).expect("3000 fits a size class");
  assert_eq!(sized.class(), SizeClass::K4);
  assert_eq!(sized.cap(), SizeClass::K4.block_size());

  // The driver-owned receive pool is created by the backend on its first
  // borrow and cached afterwards; a failed creation would not be cached.
  let pool = core.pool().driver_pool(core.driver())?;
  assert_eq!(pool.total_cap(), usize::from(DEFAULT_DRIVER_BUF_CAP));
  assert_eq!(pool.buf_len(), DEFAULT_DRIVER_BUF_LEN as usize);
  assert!(core.pool().is_driver_init());

  // Options are a copyable builder over the contract's `SockCfg`.
  let opt = SockOpt::new()
    .with_reuse_addr_port()
    .with_nodelay(true)
    .with_buf_size(64 * 1024, 32 * 1024);
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &opt)?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);

  // `Unbound` is a linear handle: adoption consumes it and registers it on
  // this core, so the same descriptor cannot be adopted twice.
  let sock = unbound.adopt(core.driver())?;
  println!("adopted socket: {sock:?}");
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  parse_demo()?;
  core_demo()?;
  Ok(())
}
```

## Πλαίσιο σχεδιασμού

Η `ToSocketAddrs` του standard library περνάει το κείμενο σε DNS resolution· μπορεί να allocate, μπορεί να block, και δεσμεύει numeric parsing και name resolution στον ίδιο pathway. Το `hio_net` αναλαμβάνει μόνο numeric addresses: το κείμενο περνάει in-place στο `SocketAddr::parse`, τα domain strings αφήνονται στο ανώτερο `hio_dns`. Το `ToSockAddr` unifies μέσω trait κείμενο, `SocketAddr`, tuples διεύθυνσης-ports και arrays· η protocol code δεν χρειάζεται να διακρίνει ποια πηγή δίνει ο caller· το `SingleAddrIter` επιτρέπει και το μοναδικό αποτέλεσμα να επιστραφεί ως iterator, χωρίς boxing ή allocation `Vec`.

Η επιλογή της δεξαμενής buffer εξαρτάται από το αν οι συνδέσεις χρησιμοποιούν πραγματικά managed receive. Προγράμματα που στέλνουν/δέχονται μόνο plain sockets δεν χρειάζονται driver pool, και προγράμματα με λίγο protocol parsing δεν χρειάζονται μεγάλα arena. Τα δύο `OnceCell` καθυστερούν τη δημιουργία στη πρώτη borrowing· το `NetBufPool::new` δεν παράγει heap allocation, το `NetCore::new` allocate μόνο ένα `Rc` για το shared handle· τα failure results του `driver_pool` δεν γράφονται στη θέση, αποτρέποντας transient error να κάνει το pool μόνιμα μη διαθέσιμο. Το driver pool alloκατάται από το backend με σταθερό αριθμό blocks, το τοπικό pool maps arena ανά size class· διαφορετική χρήση, άρα δεν trigger ο ένας τον άλλο.

Το arena επεκτείνεται σε burst traffic· μετά το burst, τα idle blocks συνεχίζουν να κρατούν mapped pages. Κάθε πυρήνας έχει ήδη reclaim tick του executor· το pool απλώς καταχωρείται ως `ReclaimHook`, χωρίς να χρειάζεται δικό του timer ή background thread· granularity ενός δευτερολέπτου αρκεί να ανακτήσει idle memory, χωρίς να γίνει ο reclaim ο ίδιος overhead. Ο reclaim είναι στον executor και όχι στο pool: η idle detection έχει ενιαία πηγή ρολογιού, το pool δεν χρειάζεται να κρατά timer, ούτε να υποθέτει ότι βρίσκεται σε κάποιο running loop.

Ο socket descriptor μπορεί να καταχωρηθεί μόνο μία φορά· το `Unbound` γράφει αυτόν τον περιορισμό στο type system μέσω consumable `adopt`: το handle μεταδίδεται by value, μετά την υιοθέτηση η αρχική τιμή δεν υπάρχει πια. Η κατάσταση του pool ανήκει σε έναν πυρήνα· το `!Send + !Sync` του `NetBufPool` κάνει την between-thread sharing compile error· between cores μετακινείται μόνο το `Unbound`, το raw handle που κρατά είναι `Send`. Έτσι δεν χρειάζεται atomic counter ή locks· η correctness εγγυάται από ownership και όχι από synchronization primitives.
