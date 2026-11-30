[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Skupna osnova mrežnega steka hio. Postavi skupne dele posameznih transpcijskih backendov v isti sloj: lokalno razčlanjanje adresnih doslovnih izrazov, lenobo na jedro ustvarjena skupina medpomnilnika, graditelji možnosti soketov ter linearni ročej soketov, ki ga še ni prevzel nobeno jedro.

Vzorci so oblikovani okoli zanke dogodkov za eno jedro. `NetCore<D>` nosi en pogonski program in eno skupino medpomnilnika, `Unbound<D>` predstavlja konfiguriran, a še neregistriran soket, `ToSockAddr` razčlani samo številčne naslove, brez iskanja imen domen.

## Ključne lastnosti

- Razčlanjanje naslovov brez dodelitve: `to_sock_addr` in `first_sock_addr` v `ToSockAddr` lokalno razčlanita besedilo v `SocketAddr`, brez razreševanja imen domen. `SingleAddrIter` shranji rezultat v `Option<SocketAddr>` na steblu; `size_hint`, `count` in `ExactSizeIterator::len` so vsi izpeljani iz tega enega polja. Implementirano za `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` in `&T`; neveljavno besedilo vrne `NetError::InvalidAddr`, prazen vir vrne `NetError::EmptyAddr`.
- Lenoba skupina medpomnilnika: `NetBufPool<D>` z dvema `OnceCell`-oma ločeno hrani pogonsko upravljan skupino in lokalno arena skupino. `NetBufPool::new` in `NetCore::new` ustvarita samo prazna mesta, brez dodelitve medpomnilnika; `driver_pool` ob prvem klicu zahteva od `NetDriver::buf_pool_new`, napake ne shrani, ob naslednjem klicu poskusi znova; `local_pool` ob prvem klicu ustvari skupino z `BufPool::with_cfg`. `alloc(size)` izbere najmanjši `SizeClass`, ki prilega `size`, `alloc_class(class)` pa neposredno vzame določeni velikostni razred.
- Kljuka za povrnitev na 1 Hz: če je lokalna skupina ob ustvarjanju že v `hio_exec::CoreContext`, se prek `hio_exec::try_register_reclaim` registrira kot `ReclaimHook`, nato pa povratni tick izvajalca na sekundo kliče `on_reclaim` in sprosti prost arena. `is_reclaim_registered` poroča o rezultatu registracije; če konteksta ni, skupina ostane neregistrirana, zato jo lahko ustvarimo pred zagonom zanke. `trim_idle_rss(now_ns)` ročno sproži isti postopek povrnitve, ko skupina že obstaja; skupina, ki še ni ustvarjena, se s tem ne ustvari. Ob uničenju `NetBufPool` se kljuka odjavi.
- Linearni nevezani ročej: `Unbound<D>` ovije `NetDriver::UnboundSock`, shrani `Domain` in `SockType`, se po vrednosti premika prek niti. `adopt` porabi ročej in na ciljnem jedru kliče `NetDriver::sock_adopt`, isti opisujoči element se zato ne more registrirati dvakrat. `SockOpt` je klonirati graditelj za `SockCfg`, ponuja `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` in `with_v6_only`. `NetCore<D>` z dvema `Rc`-oma skupno uporablja pogonski program in skupino medpomnilnika, `clone` samo poveča število referenc.
- Nizka povezljivost in brez sinhronizacije niti: crate poleg `thiserror` odvisen samo od `hio_trait`, `hio_buf` in `hio_exec`, ne od `hio_sync`, `hio_dns` ali protokolnih crate-ov. `NetBufPool` z `PhantomData<*mut ()>` ohranja `!Send + !Sync`, `NetCore<D>` prek vsebovanega `Rc<NetBufPool<D>>` prevzame enake omejitve; prek niti se premika samo lastništvo `Unbound<D>`. Stanje v skupini medpomnilnika je organizirano z `Rc`, `Cell` in `RefCell`, brez atomskih ukazov in ključavnic.

## Struktura modulov

- `src/lib.rs`: izjave modulov, dokumentacija na ravni crate, globalne omejitve lint in ponovni izvoz na korenu crate.
- `src/error.rs`: veji napak `NetError`, sinonim `Result<T>` in pretvorba v `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` in vse implementacije virov naslovov.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` in `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` in `NetCore<D>`.
- `examples/net_base.rs`: celoten prikaz razčlanjanja naslovov, lenobe skupine medpomnilnika in nevezanih soketov.

## Primeri uporabe

Naslednji popoln in lahko zagnljiv primer ustreza `examples/net_base.rs`:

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

## Ozadje oblikovanja

Vgrajena knjižnica `ToSocketAddrs` besedilo preda razreševanju imen domen, kar lahko pomeni dodelitev ali blokiranje in številčno razčlanjanje veže na isto pot kot razreševanje imen. `hio_net` prevzame samo številčne naslove: besedilo se lokalno preda `SocketAddr::parse`, nizovi imen domen pa prepuščajo višji ravni `hio_dns`. `ToSockAddr` s traitom poenoti viro – besedilo, `SocketAddr`, tuple naslova in vrstice ter nizi – tako da protokolna koda ne mora ločevati, kaj je klicatelj preдал; `SingleAddrIter` omogoča, da se posamičen vrni kot iterator, brez zabojanja ali dodelitve `Vec`.

Izbira skupine medpomnilnika je odvisna od tega, ali povezava res uporablja upravljan sprejem. Programi, ki samo pošiljajo in prejmejo prek navadnih soketov, ne potrebujejo pogonske skupine; programi, ki izvajajo le malo razreševanja protokola, ne potrebujejo velikih arene. Dva `OnceCell`-a zamakneta čas ustvarjanja do prvega izposojenja; `NetBufPool::new` samo po sebi ne povzroči dodelitve v kopici, `NetCore::new` pa za skupni ročej dodeli samo en `Rc`; neuspeh `driver_pool` se ne zapiše v mesto, da ena sama prehodna napaka ne bi trajno onemogočila skupino. Pogonsko skupino backend dodeljuje s fiksnim številom blokov, lokalno pa po velikostnih razredih preslika arena – namena sta različna, zato se ne sprožita drug drugega.

Arena se razširi ob preoblikih prometa, po preobliki pa prosti bloki še zamejujejo preslikane strani. Vsako jedro že ima povratni tick izvajalca; skupina medpomnilnika se samo registrira kot `ReclaimHook`, brez lastnega časovnika ali ozadnje niti. Granularnost ene sekunde je dovolj za povrnitev prostega pomnilnika, ne da bi sama povrnitev postala breme. Povrnitev je priključena na izvajalec, ne na skupino: ocena prostosti ima enoviren vir ur, skupina sama ne nosi časovnika in ne predpostavlja, da se nahaja v katerikoli aktivni zanki.

Opisujoči element soketa se lahko registrira samo enkrat; `Unbound` z konsumiranjem prek `adopt` to omejitev vgradi v tipni sistem: ročej se preda po vrednosti, po prevzemu prvotna vrednost ne obstaja več. Stanje skupine medpomnilnika pripada enemu jedru; `!Send + !Sync` pri `NetBufPool` skupno uporabo prek niti naredi napako ob prevajanju. Prek jedra se premika le `Unbound`, njegov osnovni ročej pa je `Send`. S tem ni potrebe po atomskih števcih ali ključavnicah; pravilnost zagotavlja lastništvo, ne sinhronizacijske primitive.
