[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Komasuna bazo de la hio retsaldeno. Ĝi metas la partojn komunan de ĉiuj transportaj malantaŭoj sur unu nivelon: surlokan analizon de adresaj literaloj, po-kernaj pigre kreataj buferpingoj, soketopciajn konstruilojn, kaj lineajn soketajn manĝojn neankore prenitajn de iu kerno.

La interfacoj estas desegnitaj ĉirkaŭ unukerna evento-ciklo. `NetCore<D>` tenas unu ŝofilon kaj unu buferpingon; `Unbound<D>` esprimas konfiguritan sed ne registritan soketon; `ToSockAddr` analizas nur numerajn adresojn, sen domajna enketado.

## Esencaj trajtoj

- Nula-alcia adresa analizo: `to_sock_addr` kaj `first_sock_addr` de `ToSockAddr` transformas tekston surloke al `SocketAddr`, sen domajna analizo. `SingleAddrIter` konservas la rezulton en `Option<SocketAddr>` sur la stako; `size_hint`, `count` kaj `ExactSizeIterator::len` ĉiuj derivas el tiu unu kampo. Plenigitaj por `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` kaj `&T`; nevalida teksto donas `NetError::InvalidAddr`, malplena fonto donas `NetError::EmptyAddr`.
- Pigra buferpingo: `NetBufPool<D>` uzas du `OnceCell`-ojn por respektive konservi ŝofilan prizorgitan pingon kaj lokecan arenon. `NetBufPool::new` kaj `NetCore::new` kreas nur malplenajn lokojn, sen bufera alokio; `driver_pool` petas de `NetDriver::buf_pool_new` nur ĉe la unua voko — fiaskoj ne kaŝmemorumiĝas, kaj la sekva voko denove provas; `local_pool` kreas la pingon per `BufPool::with_cfg` nur ĉe la unua voko. `alloc(size)` elektas la plej malgrandan `SizeClass` kapablan enhavi `size`; `alloc_class(class)` rekte prenas la specitan grandeklason.
- 1 Hz rekviga krako: Se la lokeca pingo ĉe kretempo jam estas ene de `hio_exec::CoreContext`, ĝi registras sin kiel `ReclaimHook` tra `hio_exec::try_register_reclaim`; la sekunda rekviga takto de la ekzektilo poste vokas `on_reclaim` por liberigi la laŭzon arenon. `is_reclaim_registered` raporton la registran rezulton; se la kunteksto ne estas enirita, la pingo restas neregistrata, do eblas krei ĝin antaŭ la lanĉciklo. `trim_idle_rss(now_ns)` mane trigas la saman rekvigan fluon se la pingo jam ekzistas; nekreita pingo ne kreos pro tio; ĉe detruiĝo de `NetBufPool` la krako malregistras sin.
- Linea nebindita manĝo: `Unbound<D>` envolvus `NetDriver::UnboundSock`, konservas `Domain` kaj `SockType`, kaj transiras fadenon per valoro. `adopt` konsumas la manĝon kaj vokas `NetDriver::sock_adopt` sur la celkerno, do la sama priskribilo ne registriĝeblu dufoje. `SockOpt` estas kopiebla konstruilo por `SockCfg`, ofertas `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` kaj `with_v6_only`. `NetCore<D>` uzas du `Rc`-ojn por kompartii ŝofilon kaj pingon; `clone` nur pligrandas la referencnombron.
- Malforta koplekso kaj sen fada sinkronigo: La paketo dependas, krom `thiserror`, nur de `hio_trait`, `hio_buf` kaj `hio_exec`; ĝi ne dependas de `hio_sync`, `hio_dns` aŭ protokolaj paketoj. `NetBufPool` tenas `!Send + !Sync` per `PhantomData<*mut ()>`; `NetCore<D>` heredas la saman limon tra sia `Rc<NetBufPool<D>>`; transfadene moveblas nur la posedaĵo de `Unbound<D>`. La interna stato de la pingo estas organizita per `Rc`, `Cell` kaj `RefCell`, sen atomaj ordenoj kaj sen ŝlosiloj.

## Modula strukturo

- `src/lib.rs`: modulaj deklaroj, paketa nivela dokumentado, globalaj lint-limoj kaj retadoj de la paketa radiko.
- `src/error.rs`: malsukcesaj branĉoj de `NetError`, `Result<T>`-aliaĵo kaj konverso al `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` kaj ĉiuj adresa fonta plenigoj.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` kaj `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` kaj `NetCore<D>`.
- `examples/net_base.rs`: kompleta demonstrado de adresa analizo, pigra buferpingo kaj nebinditaj soketoj.

## Uzaj ekzemploj

Jena kompleta, enebla ekzemplo korespondas al `examples/net_base.rs`:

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

## Dezajna fono

`ToSocketAddrs` de la standarda biblioteko transdonas tekston al domajna analizo, kiu eble alocas kaj eble blokas, kaj ligas numeran analizon kun nom-analizon samvoje. `hio_net` prizorgas nur numerajn adresojn: tekston oni loke transdonas al `SocketAddr::parse`, domajnajn vortojn oni lasas al la superstrato `hio_dns`. `ToSockAddr` unuigas per trajto fontojn kiuj estas teksto, `SocketAddr`, adresaj kaj portaj tuploj kaj vektoroj; la protokola kodo ne bezonas distingi kion la vokanto donis; `SingleAddrIter` eblas, ke ununura rezulto revenu en iterala formo, sen devado kargumi aŭ aloci `Vec`.

La elekto de buferpingo dependas de ĉu la konekto vere uzas prizorgitan ricevadon. Programoj kiuj nur sendas kaj ricevas per normalaj soketoj ne bezonas ŝofilan pingon; programoj kiuj faras nur malmulte da protokola analizo ne bezonas grandan arenon. Du `OnceCell`-oj postenigas la kreon ĝis la unua preno; `NetBufPool::new` mem ne generas stakan alocion; `NetCore::new` alokas nur unu `Rc` por la komparta manĝo; malsukceso de `driver_pool` ne skribiĝas al la loko, evitinte ke unu paŭda eraro lasu la pingon por ĉiam nedispona. La ŝofila pingo estas allokita de la malantaŭo laŭ fiksita blokquantumo; la lokeca pingo mapas arenon laŭ grandeklasoj; iliaj uzoj malsamas, do ili ne reciproke trigas.

La areno vastiĝas dum trafika piko; post la piko la laŭzaj blokoj plu okupas mapitajn paĝojn. Ĉiu kerno jam havas ekzektilan rekvigan takton; la pingo nur registras sin kiel `ReclaimHook`, sen propra horloĝilo aŭ fona fadeno; unu-sekunda granuleco sufiĉas por rekovi laŭzon memoron kaj ne faras la rekvivan mem ŝarĝon. La rekvigo pendetas ĉe la ekzektilo, ne ĉe la pingo: la laŭzo-juĝo havas unuecan horloĝfonton; la pingo mem ne devas teni horloĝilon, ne devas supozi sin ene de iu rulumanta ciklo.

Soketa priskribilo registriĝu nur unufoje; `Unbound` metas tiun limon en la tiposistemon per konsumo-baza `adopt`: la manĝo transiras per valoro, kaj post preno la originalo ne plu ekzistas. La stato de la pingo apartenas al unu kerno; `!Send + !Sync` de `NetBufPool` faras transfadenan kompartadon kompildan eraron; interkernene moveblas nur `Unbound`, kies tenata originala manĝo estas `Send`. Tiele ne bezonas atoma nombro aŭ ŝlosilo; ĝusteco garantatas per posedaĵo, ne per sinkronigaj bazprimitivoj.
