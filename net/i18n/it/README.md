[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Fondamento comune dello stack di rete hio. Raggruppa allo stesso livello le parti condivise tra i backend di trasporto: analisi in loco dei letterali di indirizzo, pool di buffer creati in modo pigro per core, builder per le opzioni dei socket e handle di socket lineari non ancora adottati da alcun core.

L'interfaccia è progettata attorno a un event loop a singolo core. `NetCore<D>` detiene un driver e un pool di buffer, `Unbound<D>` rappresenta un socket configurato ma non ancora registrato, e `ToSockAddr` analizza solo indirizzi numerici, senza ricerche di nomi di dominio.

## Caratteristiche principali

- Analisi di indirizzi a zero allocazioni: `to_sock_addr` e `first_sock_addr` di `ToSockAddr` analizzano il testo in loco come `SocketAddr`, senza risoluzione dei nomi di dominio. `SingleAddrIter` conserva il risultato in un `Option<SocketAddr>` sulla pila; `size_hint`, `count` e `ExactSizeIterator::len` sono tutti derivati da questo unico campo. Sono implementati per `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` e `&T`; testo non valido restituisce `NetError::InvalidAddr`, origine vuota restituisce `NetError::EmptyAddr`.
- Pool di buffer pigri: `NetBufPool<D>` usa due `OnceCell` per conservare rispettivamente il pool gestito dal driver e il pool arena locale. `NetBufPool::new` e `NetCore::new` creano solo slot vuoti, senza allocare buffer; `driver_pool` alla prima chiamata chiede a `NetDriver::buf_pool_new`, e in caso di fallimento non fa caching: alla chiamata successiva riprova. `local_pool` alla prima chiamata crea il pool con `BufPool::with_cfg`. `alloc(size)` seleziona la `SizeClass` più piccola in grado di contenere `size`; `alloc_class(class)` prende direttamente la classe di dimensioni specificata.
- Hook di reclaim a 1 Hz: se al momento della creazione il pool locale si trova già all'interno di un `hio_exec::CoreContext`, viene registrato come `ReclaimHook` tramite `hio_exec::try_register_reclaim`; il tick di reclaim per secondo dell'esecutore chiama quindi `on_reclaim` per rilasciare le arena libere. `is_reclaim_registered` restituisce l'esito della registrazione; se non ci si trova nel contesto, il pool resta non registrato ed è possibile crearlo prima dell'avvio del loop. `trim_idle_rss(now_ns)` innesca manualmente lo stesso flusso di reclaim quando il pool esiste già; un pool non ancora creato non viene creato a causa di questa chiamata. Alla distruzione di `NetBufPool` l'hook viene deregistrato.
- Handle lineari non vincolati: `Unbound<D>` avvolge `NetDriver::UnboundSock`, conserva `Domain` e `SockType`, e viene spostato per valore tra thread. `adopt` consuma l'handle e chiama `NetDriver::sock_adopt` sul core di destinazione; lo stesso descrittore non può quindi essere registrato due volte. `SockOpt` è un builder clonabile di `SockCfg` che offre `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` e `with_v6_only`. `NetCore<D>` condivide driver e pool tramite due `Rc`; `clone` incrementa solo il conteggio di riferimento.
- Bassa accoppiatura e assenza di sincronizzazione tra thread: la crate dipende, oltre a `thiserror`, solo da `hio_trait`, `hio_buf` e `hio_exec`, senza dipendere da `hio_sync`, `hio_dns` o crate di protocollo. `NetBufPool` mantiene `!Send + !Sync` tramite `PhantomData<*mut ()>`; `NetCore<D>` eredita lo stesso vincolo attraverso il proprio `Rc<NetBufPool<D>>`. Tra thread si sposta solo la proprietà di `Unbound<D>`. Lo stato interno al pool è organizzato con `Rc`, `Cell` e `RefCell`, senza istruzioni atomiche né lock.

## Struttura dei moduli

- `src/lib.rs`: dichiarazioni dei moduli, documentazione a livello di crate, vincoli lint globali e re-export dalla radice della crate.
- `src/error.rs`: rami di errore di `NetError`, alias `Result<T>` e conversione in `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` e tutte le implementazioni di origine degli indirizzi.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` e `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` e `NetCore<D>`.
- `examples/net_base.rs`: dimostrazione completa di analisi di indirizzi, pool di buffer pigri e socket non vincolati.

## Esempi di utilizzo

Il seguente esempio completo ed eseguibile corrisponde a `examples/net_base.rs`:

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

## Contesto progettuale

Il `ToSocketAddrs` della libreria standard passa il testo alla risoluzione dei nomi di dominio, con possibili allocazioni e blocchi, e lega analisi numerica e risoluzione dei nomi sullo stesso percorso. `hio_net` si occupa solo di indirizzi numerici: il testo viene passato in loco a `SocketAddr::parse`, mentre le stringhe di dominio sono delegate a `hio_dns` a livello superiore. `ToSockAddr` usa un trait per unificare origini quali testo, `SocketAddr`, tuple di indirizzo e porta e array; il codice del protocollo non deve distinguere quale tipo l'utente ha fornito. `SingleAddrIter` permette di restituire un singolo risultato in forma di iteratore, senza boxing né allocazione di `Vec`.

La scelta del pool di buffer dipende da se le connessioni utilizzano realmente la ricezione gestita. Un programma che invia e riceve solo tramite socket ordinarie non ha bisogno del pool del driver; un programma che esegue solo poche analisi di protocollo non ha bisogno di grandi arena. I due `OnceCell` rinviano il momento di creazione al primo utilizzo; `NetBufPool::new` di per sé non genera allocazioni in heap, e `NetCore::new` alloca un `Rc` solo per l'handle condiviso. Il risultato di fallimento di `driver_pool` non viene scritto nello slot, per evitare che un errore transitorio renda il pool permanentemente inaccessibile. Il pool del driver è allocato dal backend con un numero fisso di blocchi, il pool locale mappa arena per classe di dimensioni; avendo scopi diversi, non si attivano a vicenda.

Le arena si espandono durante i picchi di traffico e, dopo la fine del picco, i blocchi liberi continuano a occupare pagine mappate. Ogni core ha già il tick di reclaim dell'esecutore; il pool deve solo registrarsi come `ReclaimHook`, senza portare un timer o un thread di background. Una granularità di un secondo è sufficiente a reclamare memoria libera senza che il reclaim stesso diventi un carico. Il reclaim è agganciato all'esecutore, non al pool: la valutazione della libertà ha una fonte orologio unica, il pool non deve detenerne uno proprio né assumere di trovarsi in un loop in esecuzione.

Un descrittore di socket può essere registrato solo una volta; `Unbound` usa `adopt` consumativo per codificare questo vincolo nel sistema di tipi: l'handle viene passato per valore e, dopo la presa in carico, il valore originale non esiste più. Lo stato del pool appartiene a un singolo core; `!Send + !Sync` di `NetBufPool` trasforma la condivisione tra thread in un errore di compilazione. Tra core si sposta solo `Unbound`, il cui handle grezzo è `Send`. In questo modo non servono contatori atomici né lock: la correttezza è garantita dalla proprietà e non da primitive di sincronizzazione.
