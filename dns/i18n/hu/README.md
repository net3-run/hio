[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio DNS-feldolgozó rétege. Egy magos aszinkron futtatási környezetben hajtja végre a névlekérdezéseket, így a szinkron, blokkoló `getaddrinfo` hívást már nem kell szálforgóba delegálni. A szokétokat a [hio_net](https://docs.rs/hio_net) szolgáltítja, a küldés–fogadás vezérlői szerződését a [hio_trait](https://docs.rs/hio_trait) határozza meg.

A lekérdezési csomagokat rögzített méretű pile-pufferekbe írjuk, a válaszokat az eredeti csomagon bontjuk le; az eredményeket TTL-alapú gyorsítótárban tároljuk a magon belül, így az azonos nevű párhuzamos lekérdezéseknél csak egyetlen hálózati csomag kerül kibocsátásra. Dual-stack nevek esetén az RFC 8305 szerint párhuzamosan keressük az `A` és `AAAA` címet, majd váltakozó cím-listával versenyző módon állítjuk fel a kapcsolatot.

## Főbb tulajdonságok

- Halommentes kódolás és bontás: az `encode_query` a kérdést 512 bájtás pile-tömbbe írja, a `decode_reply` az eredeti helyen olvassa le a választ. A tömörítő mutatók csak szigorúan hátrafelé ugorhatnak; az ugrások száma, a célszél és a névhossz mind felső korlát alá esik – egy ellenőrzött ciklikus mutatóra `PointerLoop` vagy `MalformedPkt` hibakódot kapunk.
- Kompakt TTL-gyorsítótár: rögzített felső korlátú, kétszeresen láncolt LRU. A szegmenseket az üres lista újrahasznosítja; a korlát elérése után a gyorsítótár nem növekszik tovább. Minden bejegyzés abszolút lejárati időpontot tárol; egy 1 Hz-es takarítóhook törli az elavult bejegyzéseket.
- Folyamatban lévő lekérdezések egyesítése: az azonos `(név, típus)` párhuzamos lekérdezések egy közös `Notify`-t osztanak meg, csak az első hívó lép hálózatra, a többi hívó felébresztés után ugyanazzal az eredménnyel folytatódik. Ha a vezetőt megsemmisítik, egy időtúllépés-eredményt publikál, így a későbbiek sosem függesztődnek meg véglegesen.
- Dual-stack verseny: először párhuzamosan keressük az `AAAA` és az `A` címet, az első sikeres család azonnal felhasználható; ha az `A` nyer előbb, a másik család 50 ms-es utószedést kap. Ha egy család hiba vagy üres, a másik továbbvárja a saját lekérdezési időtúllépését – egyetlen család hibája miatt nem adja fel korán. A kapcsolatfelvételkor IPv6 és IPv4 váltakozó sorrendjében, 250 ms-es lépésekben indítunk próbákat; ha az egyetlen folyamatban lévő próba hibával ér véget, azonnal elindítjuk a következő címet. Az első sikeres kapcsolat megsemmisíti az összes vesztes feladatot és visszajuttatja a szokétákat.
- UDP- és TCP-útvonal: a szokásos válaszok UDP-n keresztül érkeznek; ha a `tcp` funkció engedélyezett és a vezérlő implementálja a `TcpDriver`-t, a vágási jelzővel ellátott válaszok automatikusan két bájtos hossz-előtaggal ellátott TCP-keresetté alakulnak.
- Rendszerbeállítás: a `load_system_cfg` az `/etc/resolv.conf` és az `/etc/hosts` fájlokat olvassa. Hiányzó fájl esetén a `127.0.0.1:53` loopback-szerver és egy üres hostlista az alapérték; szandboxban és Miri-környezetben is konzisztens viselkedést tapasztalunk.

## Modulszerkezet

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` és a tömörítő mutatók ellenőrzése.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` és `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU-szegmenses táblázat és folyamatban lévő lekérdezések egyesítése.
- `src/resolver.rs`: `Resolver` – felelős a hostlista, a gyorsítótár, az UDP-keresés és a TCP-visszahúzódás kezeléséért.
- `src/eyeball.rs`: címek váltakozó sorrendbe rendezése, dual-stack bontási verseny és kapcsolattestilítási verseny.
- `examples/dns_resolve.rs`: teljes demó a bontás, a cím-váltakoztatás és a verseny bemutatására.

## Használati példa

Az alábbi teljes, futtatható példa a `examples/dns_resolve.rs`-hez tartozik:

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

## Bontási interfész

A `Resolver::resolve` a hostlista, a TTL-gyorsítótár, a folyamatban lévő egyesítés, majd az UDP-keresés sorrendjében keres, és a kért típusú cím-listát adja vissza. A tartománynéveket egységesen kisbetűssé alakítják, és eltávolítják a végső pontot; egy IP-literál önmagát adja vissza.

A `Resolver::resolve_auto` a `tcp` funkció engedélyezése esetén elérhető. Először ugyanazt az UDP-útvonalat követi; a vágási jelző fogadásakor automatikusan TCP-keresésre vált, és a teljes eredményt ugyanabba a gyorsítótárba írja.

A `connect_happy` szintén a `Resolver::resolve_auto`-n keresztül bontja a dual-stack címeket, így a vágott UDP-válasz először TCP-n keresztül teljesedik ki, majd belép a kapcsolatfelvételi versenybe.

A `Resolver::new` a rendszerszámlót és az alapértelmezett gyorsítótárat használja; a `Resolver::with_cache` egyéni gyorsítótárat fogad el, kényelmes a teszteléshez vagy meglévő eredmények megosztásához.

## Kódoló-bontó interfész

A `QType` az `A` vagy `AAAA` típust jelenti. Az `encode_query` a hívó 512 bájtás tömbjébe ír egy rekurzív lekérdezést, és a hosszt adja vissza; a `decode_reply` ellenőrzi a tranzakciószámot, a válaszbitet és a tömörítő mutatókat, kinyeri a vágási jelzőt, a minimális TTL-t és a címbejegyzéseket.

## Konfigurációs interfész

A `DnsCfg` a névszerver-listát, a hostlistát, az egyetlen időtúllépést és a próbák számát tárolja. Alapértelmezett időtúllépés 250 ms, két próbakör.

A `parse_resolv_conf` és a `parse_host_file` tisztán szöveges elemző függvények, nem férnek hozzá a fájlrendszerhez. A `load_system_cfg` a platform fájloit olvassa be és feltölti a konfigurációt; hiányzó fájlok esetén a loopback-szerver és üres hostlista marad.

## Gyorsítótáras interfész

A `DnsCache` a `QueryKey` kulccsal tárolja a cím-listákat. Az `insert` másodpercbeli TTL-lal ír, a `get` olvassa és frissíti az LRU sorrendet, az `evict_expired` azonnal eltávolítja az elavult bejegyzéseket. Ha a gyorsítótár létrehozása már a magkontextuson belül történik, automatikusan regisztrál egy 1 Hz-es takarítóhook-ot.

## Verseny interfész

Az `interleave_addr_li` IPv6 és IPv4 váltakozó sorrendben generálja a célcím-listát.

A `race_resolve` párhuzamosan bontja a két címcsaládot; az első érkezett család azonnal felhasználható, a másik 50 ms utószedést kap.

A `race_connect` megadott időközönként indít kapcsolatpróbákat; az első sikeres eredmény visszatérésekor megsemmisíti a többi feladatot.

A `connect_happy` a `tcp` funkció engedélyezése esetén elérhető: egyetlen hívásba összefoglalja a bontást, a cím-váltakoztatást és a kapcsolatversenyt, és a nyerő streamet valamint a távoli címet adja vissza.
