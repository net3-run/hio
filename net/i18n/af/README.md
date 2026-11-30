[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Die publieke basis van die hio-netwerkstel. Dit plaas die gedeeltes wat deur al die oordrag-agterliggame gedeel word op dieselfde laag: in-plaas ontsyfering van adresliterale, per-kern lui geskep bufferpoele, 'n sokkietopsie-bouwer, en lineêre sokkiet-handvatsels wat nog nie deur enige kern oorgevang is nie.

Die interfac is ontwerp rondom 'n enkelkern-gebeurtenissiklus. `NetCore<D>` hou 'n drywer en 'n bufferpoel, `Unbound<D>` stel 'n opgestelde maar ongeneamde sokkiet voor, en `ToSockAddr` ontsyfer slegs numeriese adresse sonder domeinnaam-navrawe.

## Kernkenmerke

- Nul-toewysing adres-ontsyfering: `to_sock_addr` en `first_sock_addr` van `ToSockAddr` ontsyfer teks in-plaas na `SocketAddr`, sonder domeinnaam-ontsyfering. `SingleAddrIter` stoor die resultaat in 'n `Option<SocketAddr>` op die stak; `size_hint`, `count` en `ExactSizeIterator::len` word almal uit hierdie een veld afgelei. Geïmplementeer vir `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` en `&T`; ongeldige teks gee `NetError::InvalidAddr` terug, 'n leë bron gee `NetError::EmptyAddr` terug.
- Lui bufferpoel: `NetBufPool<D>` gebruik twee `OnceCell`s om die drywer-gebestuurde poel en die plaaslike arena-poel te stoor. `NetBufPool::new` en `NetCore::new` skep slegs leë skakels sonder buffer-toewysing; `driver_pool` vra slegs by die eerste aanroep aan `NetDriver::buf_pool_new` – mislukkinge word nie geredenietou, die volgende aanroep probeer weer; `local_pool` skep die poel by die eerste aanroep met `BufPool::with_cfg`. `alloc(size)` kies die kleinste `SizeClass` wat `size` kan huisves, en `alloc_class(class)` haal die spesifieke grootteklas direk.
- 1 Hz-herwinhaak: As die plaaslike poel by skepping reeds in 'n `hio_exec::CoreContext` is, word dit via `hio_exec::try_register_reclaim` as 'n `ReclaimHook` geregistreer, en die uitvoerder se sekonderlikse herwin-tik roep dan `on_reclaim` aan om vrye arenas te vrygaf. `is_reclaim_registered` rapporteer die registrasieresultaat; as nie binne 'n konteks is nie, bly die poel ongeneam en kan voor die startloop geskep word. `trim_idle_rss(now_ns)` aktiveer dieselfde herwinproses handmatig indien die poel reeds bestaan; 'n nog nie geskep poel word nie daardeur geskep nie; `NetBufPool` onregistreer die haak by ontbinding.
- Lineêre ongebond handvatsels: `Unbound<D>` pak `NetDriver::UnboundSock` in, bewaar `Domain` en `SockType`, en word per waarde tussen drade oorgeplaas. `adopt` verbruik die handvat en roep `NetDriver::sock_adopt` op die teiken-kern aan; dieselfde deskriptor kan dus nie twee keer geregistreer word nie. `SockOpt` is 'n kopieerbare bouwer vir `SockCfg`, met `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` en `with_v6_only`. `NetCore<D>` deel die drywer en die poel via twee `Rc`s; `clone` verhoog slegs die verwysingsteller.
- Lae koppel en geen draadgisting nie: Die crate hang af van `hio_trait`, `hio_buf` en `hio_exec`, behalwe `thiserror`, maar nie van `hio_sync`, `hio_dns` of protokol-crates nie. `NetBufPool` gebruik `PhantomData<*mut ()>` om `!Send + !Sync` te handhaaf; `NetCore<D>` erf dieselfde beperking via sy `Rc<NetBufPool<D>>`. Tussen drade word slegs eieskap van `Unbound<D>` oorgeplaas. Die poel-interne toestand word georganiseer deur `Rc`, `Cell` en `RefCell`, sonder atomiese instruksies of sperslae.

## Moduulstruktuur

- `src/lib.rs`: Moduulverklarings, crate-vlak dokumentasie, globale lint-beperkings en crate-woortel herbegs.
- `src/error.rs`: Mislukkingstakke van `NetError`, die `Result<T>`-alias en omsetting na `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` en alle adresbronne-implementasies.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` en `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` en `NetCore<D>`.
- `examples/net_base.rs`: Volledige demotranskripsie van adres-ontsyfering, lui bufferpoele en ongebondde sokkiet.

## Gebruiksvoorbeeld

Die volgende volledig uitvoerbare voorbeeld stem ooreen met `examples/net_base.rs`:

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

## Ontwerpagtergrond

Die standaardbibliotek se `ToSocketAddrs` oorhandig teks aan domeinnaam-opsporing, kan toewys, kan blokkeer, en koppel numeriese ontsyfering met naamopsporing op dieselfde pad. `hio_net` neem slegs numeriese adresse op: teks word in-plaas aan `SocketAddr::parse` oorhandig, en domeinnaam-strings word aan die hoërvlak-`hio_dns` oorlaat. `ToSockAddr` eenduid die bronne – teks, `SocketAddr`, adres-en-poorttuples en arrays – via 'n trait, sodat protokokolkode nie hoef te onderske watter tipe die aanroeper verskaf het nie; `SingleAddrIter` laat 'n enkele resultaat ook as 'n iterator terugkeer, sonder boksing of `Vec`-toewysing.

Die keuse van bufferpoel hang af of verbindings werklik bestuurde ontvang gebruik. Programme wat gewone sokkiet verstuur en ontvang, benodig nie 'n drywerpoel nie; programme wat net 'n bietjie protokolonboarding doen, benodig ook geen groot arenas nie. Die twee `OnceCell`s skuif die skepingstyd tot die eerste leen; `NetBufPool::new` produseer self nie stak-toewysing nie, en `NetCore::new` toewys slegs 'n `Rc` vir die gedeelde handvat; die mislukking van `driver_pool` word nie in die skakel geskryf nie, om te voorkom dat 'n tydelike fout die poel permanent onbruikbaar maak. Die drywerpoel word deur die agterliggaam per vaste blokgetal toegewys; die plaaslike poel koppel arenas per grootteklas – hul doeleindes verskil, dus aktiveer hulle mekaar nie.

Arenas vergroot tydens verkeersbuities, maar nadat die buite verby is, beslaan vrye blokke steeds gekoppelde bladsye. Elke kern het reeds 'n herwin-tik in die uitvoerder; die poel hoef slegs as 'n `ReclaimHook` te registreer, geen eie timer of agtergronddraad nodig nie; 'n sekonde se korrelgrootte is voldoende om vrye geheue te herwin sonder dat die herwin self 'n las word. Herwin hang aan die uitvoerder, nie die poel nie: vryheid-bepaling het 'n eenvormige klokbron, en die poel hoef nie 'n timer te hou of aan te neem dat dit in 'n lopende siklus is nie.

Sokkiet-deskriptore kan slegs een keer geregistreer word; `Unbound` skryf hierdie beperking in die tipesisteem via 'n verbruikstipe `adopt`: die handvat word per waarde oorgegee, en na oorgang bestaan die oorspronklike waarde nie meer nie. Pooltoestand behort aan 'n enkele kern; die `!Send + !Sync` van `NetBufPool` maak draad-oor-deling 'n kompilleerfout; tussen kerne word slegs `Unbound` se eieskap oorgeplaas – die grondleggende handvat wat dit hou, is `Send`. Op hierdie wyse is geen atomiese tellers of sperslae nodig nie; korrekheid word deur eieskap en nie deur sinchronisasie-primitives nie waarborg.
