[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

A hio hálózati stack közös alappja. A transportszolgáltatás-megvalósítások által megosztott elemeket egyetlen rétegbe fogja össze: a cím-literalok helyben történő feldolgozása, magonként lazusan létrehozott puffertárhelyek, socket-opció-építő, valamint lineáris socket-kezelők, amelyeket egyetlen mag sem fogadott el még.

Az interfész egyetlen magra tervezett eseménykörforgás körül épül. A `NetCore<D>` egy meghajtót és egy puffertárhelyet tartalmaz, a `Unbound<D>` beállított, de még nem regisztrált socketet jelöl, a `ToSockAddr` csak numerikus címeket elemez, névmez-feloldást nem végez.

## Főbb jellemzők

- Nullaallokációs cím-feldolgozás: a `ToSockAddr` `to_sock_addr` és `first_sock_addr` metódusai a szöveget helyben alakítják `SocketAddr`-ré, névmez-feloldás nélkül. A `SingleAddrIter` az eredményt a veremen tárolt `Option<SocketAddr>` mezőben tartja, a `size_hint`, a `count` és az `ExactSizeIterator::len` mind ebből az egyetlen mezőből vezethető ki. Megvalósítva: `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` és `&T`; érvénytelen szöveg esetén `NetError::InvalidAddr`-t ad vissza, üres forrás esetén `NetError::EmptyAddr`-t.
- Lazy puffertárhely: a `NetBufPool<D>` két `OnceCell`-t használ, amelyből az egyik a meghajtó-kezelte puffertárhelyt, a másik a helyi aréna-puffertárhelyt tárolja. A `NetBufPool::new` és a `NetCore::new` csak üres helyfoglalást hoz létre, puffert nem allokál; a `driver_pool` első hívásakor kér a `NetDriver::buf_pool_new`-t, hiba esetén nem gyorsítótárazza, a következő hívásnál újra megpróbálja; a `local_pool` első hívásakor `BufPool::with_cfg`-vel hozza létre a tárhelyet. Az `alloc(size)` a `size`-t el tud fogadni legkisebb `SizeClass`-t választja, az `alloc_class(class)` a megadott méretosztályt veszi közvetlenül.
- 1 Hz-es visszatérítési hook: a helyi tárhely létrehozásakor, ha már `hio_exec::CoreContext`-ban vagyunk, a `hio_exec::try_register_reclaim`-on keresztül `ReclaimHook`-ként regisztrálódik, és a végrehajtó másodperenkénti visszatérítési tick-je aztán `on_reclaim`-t hív, amely az üres arénát felszabadítja. Az `is_reclaim_registered` a regisztráció eredményét adja vissza; ha nem vagyunk kontextusban, a tárhely nem regisztrált marad, így indítás előtt is létrehozható. A `trim_idle_rss(now_ns)` a már létező tárhely esetén kézi utasítással elindítja ugyanazt a visszatérítési folyamatot, a még nem létrehozott tárhelyet nem hozza létre; a `NetBufPool` dekonstruálásakor a hook lejegyzése eltávolításra kerül.
- Lineáris, nem kötött kezelők: az `Unbound<D>` egy `NetDriver::UnboundSock`-t csomagol, `Domain`-t és `SockType`-ot tárol, és értékben mozog a szálak között. Az `adopt` elfogyasztja a kezelőt, és a célmagon `NetDriver::sock_adopt`-ot hív, ezáltal az azonos deskriptor kétszer nem regisztrálható. A `SockOpt` egy másolható építő a `SockCfg`-hez, amely `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` és `with_v6_only` metódusokat biztosít. A `NetCore<D>` két `Rc`-t használ a meghajtó és a tárhely megosztásához, a `clone` csak a referencia-számlálót növeli.
- Alacsony csatolás és szál-szinkronizálás nélkül: a crate a `thiserror`-on kívül csak `hio_trait`, `hio_buf` és `hio_exec` függőséggel rendelkezik, nem függ a `hio_sync`, `hio_dns` vagy protokoll crate-ektől. A `NetBufPool` a `PhantomData<*mut ()>` segítségével `!Send + !Sync` marad, a `NetCore<D>` a benne lévő `Rc<NetBufPool<D>>`-n keresztül örökli ezt a korlátozást; szálak között csak az `Unbound<D>` tulajdonjoga mozog. A tárhely belső állapota `Rc`, `Cell` és `RefCell` alapján szerveződik, atomi utasítás és zárszó nélkül.

## Modulszerkezet

- `src/lib.rs`: moduldeklarációk, crate-szintű dokumentáció, globális lint-korlátozások és a crate gyökére re-export.
- `src/error.rs`: a `NetError` hiba-ágai, a `Result<T>` álnév és a `std::io::Error`-re való konverzió.
- `src/addr.rs`: a `ToSockAddr`, a `SingleAddrIter` és az összes cím-forrás megvalósítása.
- `src/pool.rs`: a `NetBufPool`, a `NetBufPoolCfg`, a `DEFAULT_DRIVER_BUF_CAP` és a `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: a `SockOpt`, az `Unbound<D>` és a `NetCore<D>`.
- `examples/net_base.rs`: teljes demo a cím-feldolgozásról, a lazy puffertárhelyről és a nem kötött socketekről.

## Használati példa

Az alábbi teljes, futtatható példa a `examples/net_base.rs` fájlhoz tartozik:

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

## Tervezési háttér

A standard könyvtár `ToSocketAddrs` a szöveget a névmez-feloldásnak adja át, amely allokációt okozhat, blokkolhat, és a numerikus feldolgozást egyetlen úton köti össze a névmez-feloldással. A `hio_net` csak a numerikus címeket kezeli: a szöveget helyben `SocketAddr::parse`-be adja, a névmez-szöveget pedig a felső rétegű `hio_dns`-nek hagyja. A `ToSockAddr` trait-je a szöveget, a `SocketAddr`-t, az cím-pár-t és a tömböket egységesíti, így a protokollkódnak nem kell különbséget tennie, mi a hívó oldaltól érkezik; a `SingleAddrIter` lehetővé teszi, hogy egyetlen eredmény is iterátor formában adódjon vissza, dobozolás vagy `Vec`-allokáció nélkül.

A puffertárhely választása attól függ, hogy a kapcsolat valóban használ-e meghajtó-kezelte fogadást. A szokásos socket-eken keresztül adatot küldő-vedő programok nem igénylik a meghajtó-tárhelyet, és a kevés protokoll-feldolgozást végző programok sem igényelnek nagy arénákat. A két `OnceCell` a létrehozást az első kölcsönzésre halasztja, a `NetBufPool::new` önmagában nem heap-allokációt végez, a `NetCore::new` csak egy `Rc`-t allokál a megosztott kezelőhöz; a `driver_pool` hiba-eredménye nem kerül a helyfoglalásba, így egyetlen átmeneti hiba sem teszi a tárhelyet véglegesen használhatatlanná. A meghajtó-tárhelyt a backend rögzített blokk-számban allokálja, a helyi tárhely méretosztályonként arénákra árulja, a kettő funkciója eltérő, így nem indítják egymást.

Az aréna forgalom-csúcsok esetén tágul, a csúcs után az üres blokkok továbbra is foglalt lapokat tartanak. Minden mag már rendelkezik a végrehajtó visszatérítési tick-jével, a tárhelynek csak `ReclaimHook`-ként regisztrálnia kell, nem kell saját időzítője vagy háttérszála; másodperc szintű granularitás elegendő az üres memória felszabadításához, anélkül, hogy a visszatérítés önmagában terhet jelentene. A visszatérítés a végrehajtóra, nem a tárhelyre kapcsolódik: az üresség-meghatározás egységes óraforrásból származik, a tárhelynek nem kell időzítőt tartania, és nem feltételezhetni, hogy egy futó ciklusban van.

A socket-deszkriptor csak egyszer regisztrálható, az `Unbound` fogyasztó típusú `adopt`-tal beépíti ezt a korlátozást a típusrendszerbe: a kezelőt értékben adják át, az átvevő után az eredeti érték már nem létezik. A tárhely-állapot egy maghoz tartozik, a `NetBufPool` `!Send + !Sync` jellege a szálak közötti megosztást fordítási hibavá teszi; magok között csak az `Unbound` mozog, amely a nyers kezelőt `Send`. Így atomi számláló vagy zárszó nélkül, a helyesség a tulajdonjogon, nem szinkronizáló primíveken alapul.
