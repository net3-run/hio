[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Fundația comună a stack-ului de rețea hio. Pune în același strat componentele partajate de toate back-end-urile de transport: parsarea în loc a literalurilor de adresă, piscina de bufferuri creată la cerere pe nucleu, constructorul de opțiuni de socket și mânerurile liniare de socket încă neadoptate de niciun nucleu.

Interfața este proiectată în jurul unei bucle de evenimente pe un singur nucleu. `NetCore<D>` deține un driver și o piscină de bufferuri, `Unbound<D>` reprezintă un socket configurat, dar neînregistrat, iar `ToSockAddr` parsează doar adrese numerice, fără a efectua căutări de nume de domeniu.

## Caracteristici principale

- Parsare de adrese fără alocare: `to_sock_addr` și `first_sock_addr` din `ToSockAddr` parsează textul în loc direct într-un `SocketAddr`, fără a efectua rezolvare de nume de domeniu. `SingleAddrIter` păstrează rezultatul într-o `Option<SocketAddr>` pe stivă, iar `size_hint`, `count` și `ExactSizeIterator::len` derivă din acest singur câmp. Sunt implementate pentru `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` și `&T`; textul nevalid returnează `NetError::InvalidAddr`, iar sursa goală returnează `NetError::EmptyAddr`.
- Piscină de bufferuri la cerere: `NetBufPool<D>` folosește două `OnceCell` pentru a stoca, respectiv, piscina gestionată de driver și piscina locală de tip arena. `NetBufPool::new` și `NetCore::new` creează doar sloturi goale, fără a aloca bufferuri; `driver_pool` solicită la prima apelare prin `NetDriver::buf_pool_new`, în caz de eșec rezultatul nu se cachează, iar următoarea apelare reîncearcă; `local_pool` creează piscina la prima apelare prin `BufPool::with_cfg`. `alloc(size)` alege cel mai mic `SizeClass` care poate găzdui `size`, iar `alloc_class(class)` ia direct clasa de mărime specificată.
- Cârlig de reclaimer la 1 Hz: la creare, dacă piscina locală se află deja într-un `hio_exec::CoreContext`, este înregistrată ca `ReclaimHook` prin `hio_exec::try_register_reclaim`; tick-ul de reclaimer al executorului, la fiecare secundă, apelează apoi `on_reclaim` pentru a elibera arena aflate la liber. `is_reclaim_registered` raportează rezultatul înregistrării; în absența contextului, piscina rămâne neînregistrată, permițând crearea ei înainte de pornirea buclei. `trim_idle_rss(now_ns)` declanșează manual același flux de reclaimer dacă piscina există deja; o piscină necreată nu va fi creată prin acest apel; la distrugerea lui `NetBufPool`, cârligul este dezînregistrat.
- Mânere nelegate liniare: `Unbound<D>` înfășoară `NetDriver::UnboundSock`, păstrând `Domain` și `SockType`, mutat între fire prin valoare. `adopt` consumă mânerul și apelează `NetDriver::sock_adopt` pe nucleul țintă, astfel încât același descriptor nu poate fi înregistrat de două ori. `SockOpt` este un constructor replicabil pentru `SockCfg`, oferind `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` și `with_v6_only`. `NetCore<D>` partajează driverul și piscina prin două `Rc`; `clone` doar crește numărătoarea de referințe.
- Cuplaj redus și fără sincronizare între fire: crate-ul depinde, în afară de `thiserror`, doar de `hio_trait`, `hio_buf` și `hio_exec`, fără dependențe de `hio_sync`, `hio_dns` sau crate-uri de protocol. `NetBufPool` folosește `PhantomData<*mut ()>` pentru a păstra `!Send + !Sync`; `NetCore<D>` moștenește aceeași constrângere prin `Rc<NetBufPool<D>>` din interior; între fire se mută doar proprietatea asupra lui `Unbound<D>`. Starea din piscină este organizată prin `Rc`, `Cell` și `RefCell`, fără instrucțiuni atomice sau lock-uri.

## Structura modulelor

- `src/lib.rs`: declarații de module, documentație la nivel de crate, constrângeri de lint globale și reexportări de la rădăcina crate-ului.
- `src/error.rs`: ramurile de eșec ale lui `NetError`, aliasul `Result<T>` și conversia către `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` și implementări pentru toate sursele de adrese.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` și `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` și `NetCore<D>`.
- `examples/net_base.rs`: demonstrație completă a parsării de adrese, a piscinei de bufferuri la cerere și a socket-urilor nelegate.

## Exemplu de utilizare

Următorul exemplu complet și executabil corespunde cu `examples/net_base.rs`:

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

## Contextul de proiectare

`ToSocketAddrs` din biblioteca standard trimite textul către rezolvarea de nume de domeniu, ceea ce poate implica alocări și poate bloca, iar parsarea numerică și rezolvarea de nume sunt legate pe aceeași cale. `hio_net` se ocupă doar de adresele numerice: textul este pasat în loc către `SocketAddr::parse`, iar șirurile de nume de domeniu rămân la nivelul superior, în `hio_dns`. `ToSockAddr` unifică prin trait sursele de tip text, `SocketAddr`, tuple-uri de adresă și port precum și șiruri, astfel încât codul de protocol nu trebuie să distingă ce tip a furnizat apelantul; `SingleAddrIter` permite ca un rezultat unic să fie returnat sub formă de iterator, fără a fi necesară o alocare pe heap sau un `Vec`.

Alegerea piscinei de bufferuri depinde de faptul că conexiunea folosește sau nu efectiv primirea gestionată de driver. Programele care doar transmit și primesc prin socket-uri obișnuite nu au nevoie de piscina de driver, iar cele care efectuează doar o cantitate redusă de parsare de protocol nu au nevoie de o arena de mari dimensiuni. Cele două `OnceCell` amână momentul creării până la prima utilizare; `NetBufPool::new` nu produce în sine alocări pe heap, iar `NetCore::new` alocă doar un `Rc` pentru mânerul partajat; rezultatul de eșec al lui `driver_pool` nu se scrie în slot, evitând ca o eroare tranzitorie să facă piscina permanent indisponibilă. Piscina de driver este alocată de back-end în blocuri fixe, iar piscina locală mapează arena după clase de mărime; cele două au destinații diferite și, prin urmare, nu se declanșează reciproc.

Arena se extinde în timpul vârfurilor de trafic, iar după finalizarea acestora, blocurile libere continuă să ocupe pagini mapate. Fiecare nucleu are deja tick-ul de reclaimer al executorului; piscina doar se înregistrează ca `ReclaimHook`, fără a necesita propriile sale cronometre sau fire de fundal; o granularitate de o secundă este suficientă pentru a elibera memoria liberă, fără a face ca reclaim-ul în sine să devină o povară. Reclaim-ul este atașat la executor, nu la piscină: identificarea memoriei libere are o sursă de ceas unitară, iar piscina nu trebuie să dețină un cronometru și nu trebuie să presupună că se află într-o buclă în execuție.

Descriptorul de socket poate fi înregistrat o singură dată; `Unbound` codifică această constrângere în sistemul de tipuri prin `adopt` de tip consumativ: mânerul se transmite prin valoare, iar după preluare, valoarea originală nu mai există. Starea piscinei aparține unui singur nucleu; `!Send + !Sync` al lui `NetBufPool` transformă partajarea între fire într-o eroare de compilare; între nuclee se mută doar `Unbound`, a cărui mâner original este `Send`. Astfel, nu sunt necesare numărători atomice sau lock-uri; corectitudinea este garantată de proprietate, nu de primitive de sincronizare.
