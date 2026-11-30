[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Qata çareserkirina DNS ya hio. Ew lêpirsînên navdomanê di runtimeya async ya yek-navaqî de biqedîne û bangên sync ên astengker ên wek `getaddrinfo` êdî naxavête havîra mijaran. Soket ji [hio_net](https://docs.rs/hio_net) tên, peymana ajokerê ya şandin û wergirtinê jî ji [hio_trait](https://docs.rs/hio_trait) tê。

Peyama lêpirsînê di tampona stack a fixed de tê nivîsîn, bersiv li ser heman peyamê tê şîrovekirin; encamên şîrovekirinê li gorî TTL di navaqê de têne cachekirin û ji bo lêpirsînên hevpar ên heman navê tenê yek peyama torê tê şandin. Ji bo navdomanên dual-stack, `A` û `AAAA` li gorî RFC 8305 bi awayekî paralel têne çareserkirin û paşê bi lîsteya navnîşanên têkilhevkî re pêşbaziya avakirina girêdanê tê kirin。

## Taybetmendiyên bingehîn

- Kodkirin û dekodkirin bê girêdana heap: `encode_query` pirsekê di arraya stack a 512 baytî de dinivîse, `decode_reply` jî bersivê li cihê xwe dixwîne. Pointerên kompresyonê tenê dikarin bi hişkî paşve birevin; hejmara revînê, sînorên hedef û dirêjahiya nav hemî sînorên jorîn digirin, pointerên xerab ên çerxok jî `PointerLoop` an `MalformedPkt` didin。
- Cacheya TTL ya kompakt: LRUyeke zincîra du-alî bi sînorekî fixed, slot ji zincîra valahiyê dîsa têne bikaranîn û piştî ku cache digihêje sînorê xwe êdî mezin nabe. Her tomar dema qedandina mutleq tomar dike û çenga vegerandinê ya 1 Hz tomarên qediyayî paqij dike。
- Yekkirina lêpirsînên di rê de: lêpirsînên hevpar ên heman `(navdoman, cure)` `Notify`yekê parve dikin, tenê bangera yekem diçe ser torê û bangerên din piştî hişyarbûnê heman encamê dixwînin. Dema ku rêber jî were betalkirin, encama timeout tê weşandin, da ku yên paşê hatî bêdawî neyên rawestandin。
- Pêşbaziya dual-stack: pêşî `AAAA` û `A` di heman demê de têne lêpirsîn û malbata serketî tavilê tê bikaranîn; heke `A` pêşî serkeve, malbata din 50 milîçirke dem digire ku bigihêje. Heke malbatek têk biçe an vala be, malbata din heta timeouta lêpirsîna xwe bendewar dimîne û ji ber têkçûna malbateke tenê zû dev nade. Dema avakirina girêdanê, navnîşan bi awayekî IPv6, IPv4 yek bi yek têne rêzkirin û hewil bi navbera 250 milîçirkeyan têne destpêkirin; heke hewila tenê ya di rê de têk biçe, navnîşana paşê tavilê tê destpêkirin. Girêdana yekem a serketî hemû peywirên windabûyî betal dike û soketên wan vedigire。
- Du rêyên UDP û TCP: bersivên asayî bi UDP diçin; dema ku taybetmendiya `tcp` vekirî be û ajoker `TcpDriver` pêk bîne, bersivên bi alaya qutbûnê bi xweber dibin lêpirsînên TCP bi pêşgira dirêjahiya du-baytî。
- Vebijarkên pergalê: `load_system_cfg` `/etc/resolv.conf` û `/etc/hosts` dixwîne. Dema ku pelên heyî tunebin, vedigere `127.0.0.1:53` û tabloya host a vala û tevger di hawîrdorên sandbox û Miri de heman dimîne。

## Avahiya modulê

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` û parastina pointerên kompresyonê。
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` û `load_system_cfg`。
- `src/cache.rs`: `DnsCache`, `QueryKey`, tabloya slotên LRU û yekkirina lêpirsînên di rê de。
- `src/resolver.rs`: `Resolver`, ku berpirsiyariya tabloya host, cacheyê, lêpirsînên UDP û vegera TCP digire ser xwe。
- `src/eyeball.rs`: têkilhevkirina navnîşanan, pêşbaziya çareserkirina dual-stack û pêşbaziya avakirina girêdanê。
- `examples/dns_resolve.rs`: nîşandana temam a çareserkirinê, têkilhevkirina navnîşanan û pêşbaziyê。

## Mînaka bikaranînê

Mînaka temam a jêrîn a ku dikare bê xebitandin li hev `examples/dns_resolve.rs` ye:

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

## APIya çareserkirinê

`Resolver::resolve` bi rêza tabloya host, cacheya TTL, yekkirina di rê de û lêpirsîna UDP nirxan werdigire û lîsteya navnîşanên cureya xwestî vedigere. Navdoman bi yekrengî têne guherandin bo tîpên biçûk û xala dawî ya wan tê rakirin; literala IP rasterast xwe vedigere。

`Resolver::resolve_auto` dema ku taybetmendiya `tcp` vekirî be peyda ye. Ew pêşî heman rêya UDP digere, piştî wergirtina alaya qutbûnê bi xweber diguhere bo lêpirsîna TCP û encama temam dinivîse nav heman cacheyê。

`connect_happy` her wiha navnîşanên dual-stack bi rêya `Resolver::resolve_auto` çareser dike, ji ber vê yekê bersivên UDP yên qutbûyî pêşî bi TCP têne temamkirin û paşê dikevin pêşbaziya avakirina girêdanê。

`Resolver::new` demjimêra pergalê û cacheya default bikar tîne; `Resolver::with_cache` cacheyeke taybet qebul dike, da ku test an parvekirina encamên heyî hêsantir be。

## APIya kodkirin û dekodkirinê

`QType` `A` an `AAAA` temsîl dike. `encode_query` lêpirsîneke recursive di arraya 512 baytî ya bangerê de dinivîse û dirêjahiyê vedigere; `decode_reply` hejmara danûstandinê, bitên bersivê û pointerên kompresyonê verast dike û alaya qutbûnê, TTLya herî kêm û tomarên navnîşanê derdixe。

## APIya veavakirinê

`DnsCfg` lîsteya serverên nav, tabloya host, timeouta yekcar û hejmara doranên dîsa hewildanê diparêze. Timeouta default 250 milîçirke ye û du dor dîsa têne hewldan。

`parse_resolv_conf` û `parse_host_file` fonksiyonên şîrovekirina nivîsa paqij in û ser pergala pelan naçin. `load_system_cfg` pelên platformê dixwîne û veavakirinê dagire; dema ku pel tunebin, servera loopback û tabloya host a vala têne parastin。

## APIya cacheyê

`DnsCache` lîsteyên navnîşanan bi `QueryKey` wek kilît diparêze. `insert` bi TTLya asta çirkeyan dinivîse, `get` dixwîne û rêza LRU nû dike, `evict_expired` jî tomarên qediyayî tavilê paqij dike. Heke dema avakirina cacheyê contexta navaqê hatibe ketin, çenga vegerandinê ya 1 Hz bi xweber tê qeydkirin。

## APIya pêşbaziyê

`interleave_addr_li` bi awayekî IPv6, IPv4 yek bi yek lîsteya navnîşanên hedef çêdike。

`race_resolve` her du malbatên navnîşanê bi awayekî paralel çareser dike, malbata ku pêşî digihêje tavilê tê bikaranîn û malbata din 50 milîçirke dem digire ku bigihêje。

`race_connect` hewilên girêdanê bi navbera dayî yek bi yek dest pê dike û piştî vegere encama yekem a serketî, peywirên mayî betal dike。

`connect_happy` dema ku taybetmendiya `tcp` vekirî be peyda ye; çareserkirinê, têkilhevkirina navnîşanan û pêşbaziya avakirina girêdanê di yek bangê de digihîne hev û herika serketî û navnîşana hevkar vedigere。
