[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio-verkkopinon julkinen peruskerros. Se sijoittaa eri siirto-backendjaka varten yhteiset osat samaan kerrokseen: osoitelitraalien paikallinen tulkinta, ydikohtaisesti viivehdytetysti luotavat buferipoolit, sokettiasetusten rakentimet sekä ydille ei-omistettavat lineaariset sokettikäsitteet.

Rajapinta on suunniteltu yksiydiken tapahtulosulun ympärille. `NetCore<D>` sisältää yhden ohjaimen ja yhden buferipoolin, `Unbound<D>` edustaa konfiguroitua mutta rekisteröimätöntä sokettia, ja `ToSockAddr` tulkitsee vain numeeriset osoitteet, ei tee domainin hakuja.

## Ydinominaisuudet

- Zero-allocation-osoitetulkinta: `ToSockAddr`n `to_sock_addr` ja `first_sock_addr` tulkitsevat tekstin paikallisesti `SocketAddr`:iksi ilman domainin ratkaisemista. `SingleAddrIter` säilyttää tuloksen stackilla `Option<SocketAddr>`-muuttujana, ja `size_hint`, `count` sekä `ExactSizeIterator::len` johdetaan samasta kentästä. Toteutettu tyypeille `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` ja `&T`; virheellinen teksti palauttaa `NetError::InvalidAddr`, tyhjä lähde palauttaa `NetError::EmptyAddr`.
- Viivehdytetty buferipooli: `NetBufPool<D>` käyttää kahta `OnceCell`:ia, joihin tallennetaan ohjaimen hallitsema pooli ja paikallinen areena. `NetBufPool::new` ja `NetCore::new` luovat vain tyhjät paikat ilman buferien varausta; `driver_pool` pyytää `NetDriver::buf_pool_new`:ltä vasta ensimmäisellä kutsulla, ja virhettä ei tallenneta – seuraava kutsu yrittää uudelleen; `local_pool` rakentaa poolin `BufPool::with_cfg`:llä vasta ensimmäisellä kutsulla. `alloc(size)` valitsee pienimmän `SizeClass`:n, joka mahtaa `size`:n, ja `alloc_class(class)` noutaa suoraan määrätyn kokoluokan.
- 1 Hz:n palautuskoukku: Paikallinen pooli rekisteröidään `hio_exec::CoreContext`:iin `ReclaimHook`:ina `hio_exec::try_register_reclaim`-kutsun kautta, jos konteksti on jo voimassa luontiajankohtana. Suorittimen sekunnittainen palautustick kutsuu sitten `on_reclaim`:ia vapauttaakseen vapaat areenat. `is_reclaim_registered` raportoi rekisteröinnin tuloksen; kontekstin ulkopuolella pooli jää rekisteröimättömäksi, ja sen voi luoda ennen suorituskierron käynnistystä. `trim_idle_rss(now_ns)` käynnistää saman palautusprosessin manuaalisesti, jos pooli on jo luotu; luotamatonta poolia ei luoda tästä syystä; `NetBufPool`n pudotus poistaa rekisteröinnin.
- Lineaarinen sitoutumaton käsite: `Unbound<D>` kääsee `NetDriver::UnboundSock`:in, säilyttää `Domain`:n ja `SockType`:n, ja siirretään arvoittain lankojen välillä. `adopt` kuluttaa käsitteen ja kutsuu `NetDriver::sock_adopt`:ta kohteeytimessä, jolloin samaa deskriptoria ei voi rekisteröidä kahdesti. `SockOpt` on `SockCfg`:n kopioitava rakentaja, joka tarjoaa `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` ja `with_v6_only`. `NetCore<D>` jakaa ohjaimen ja poolin kahden `Rc`:n kautta, ja `clone` kasvattaa vain viitenumerot.
- Matala kytkeytyminen ja ilman lankasykronointia: crate riippuu `thiserror`:n lisäksi vain `hio_trait`:sta, `hio_buf`:sta ja `hio_exec`:sta; se ei riipu `hio_sync`:sta, `hio_dns`:stä tai protokollacrateista. `NetBufPool` säilyttää `!Send + !Sync`-ominaisuuden `PhantomData<*mut ()>`:n avulla, ja `NetCore<D>` perii saman rajoituksen sisällemänsä `Rc<NetBufPool<D>>`:n kautta; lankojen välillä siirretään vain `Unbound<D>`n omistus. Poolin sisäinen tila rakennetaan `Rc`:n, `Cell`:n ja `RefCell`:n avulla, ilman atomiopeeraatioita tai lukkoja.

## Moduulin rakenne

- `src/lib.rs`: modulien julistukset, crate-tason dokumentaatio, globaalit lint-rajoitukset ja crate-juurien uudelleenviennit.
- `src/error.rs`: `NetError`:n virhehaarat, `Result<T>`-alias ja muunnos `std::io::Error`:iin.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` ja kaikki osoitelähteiden toteutukset.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` ja `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` ja `NetCore<D>`.
- `examples/net_base.rs`: osoitetulkinta, viivehdytetty buferipooli ja sitoutumattomat soketit – täydellinen demo.

## Käyttöesimerkit

Seuraava täydellinen ajettava esimerkki vastaa tiedostoa `examples/net_base.rs`:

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

## Suunnittelutausta

Standardkirjaston `ToSocketAddrs` antaa tekstin domainin ratkaisulle, mikä voi varata muistia ja estyä, ja sitoo numeerisen tulkinnan ja nimen ratkaisun samaan polkuun. `hio_net` hoitaa vain numeeriset osoitteet: teksti annetaan paikallisesti `SocketAddr::parse`:lle, ja domain-merkkijonot jätetään ylemmän tason `hio_dns`:lle. `ToSockAddr` yhdistää trait:n avulla tekstin, `SocketAddr`:n, osoitteen ja portin tuplet sekä arrayt – protokollakoodi ei tarvitse erottaa, missä muodossa kutsuja on antanut; `SingleAddrIter` mahdollistaa yhden tuloksen palautuksen iteraattorina ilman laatikointia tai `Vec`:in varausta.

Buferipoolin valinta riippuu siitä, käyttääkö yhteys todellisesti ohjaimen hallitsematonta vastaanottoa. Ohjelmat, jotka lähettävät ja vastaanottavat vain tavallisilla soketeilla, eivät tarvitse ohjaimen poolia, eikä ohjelmat, jotka tekevät vain vähän protokollianalyysiä, tarvitse suuria areenoja. Kaksi `OnceCell`:ia viiväyttää luonteen ensimmäiseen lainaan asti; `NetBufPool::new` ei itsessään varaa heap-muistia, ja `NetCore::new` varaa vain yhden `Rc`:n jaetulle käsitteelle; `driver_pool`:n virhettä ei kirjoiteta paikkaan, jotta yksittäinen tilapäinen virhe ei tekisi poolia pysyvästi käytettämättömäksi. Ohjaimen pooli jaetaan backendin kiinteiden paloien avulla, ja paikallinen pooli karttaa areenoita kokoluokan mukaan – niiden käyttötarkoitus poikkeavat, joten eivät ne toisiansa käynnistä.

Areena kasvaa liikennehuipussa, ja huipun jälkeen vapaat palat vievät edelleen karttaussivuja. Jokaisella ydinki on suorittimen palautustick, ja poolin tarvitsee vain rekisteröityä `ReclaimHook`:ina – omaa ajastinta taikka taustalankaa ei tarvita; sekunnin resoluutio riittää vapauttamaan vapaata muistia ilman, että palautus itsessään muuttuisi rasittavaksi. Palautus on kiinnitetty suorittimeen, ei pooliin: vapaaksi määrittämisessä on yhtenäinen kello, ja pooli ei tarvitse pitää ajastinta eikään olettaa olevansa jossain toimivassa silmukassa.

Soketin deskriptori voi rekisteröidä vain kerran, ja `Unbound` kirjoittaa tämän rajoituksen tyypijärjestelmään kuluttavalla `adopt`:illa: käsite siirretään arvoittain, ja omistuksen jälkeen alkuperäinen arvo ei enää ole olemassa. Poolin tila kuuluu yhdelle ydinki, ja `NetBufPool`:n `!Send + !Sync` tekee lankojen välisestä jakamisesta käännösvirheen; ydinten välillä siirretään vain `Unbound`, jonka alkuperäinen käsite on `Send`. Näin atomilaskureita tai lukkoja ei tarvita – oikeellisuus taataan omistuksella, ei synkronointialgoritmeilla.
