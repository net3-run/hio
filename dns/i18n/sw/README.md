[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Tabaka la uchambuzi wa DNS la hio. Inakamilisha utafutaji wa majina ya domeni ndani ya runtime asynkroni ya kiini kimoja, isipoteze tena wito uliozuia wa sync kama `getaddrinfo` kwenye puuli ya miguu. Soketi zinapatikana kwa [hio_net](https://docs.rs/hio_net), na mkataba wa driver wa kutuma na kupokea unapatikana kwa [hio_trait](https://docs.rs/hio_trait).

Arifa ya utafutaji huiandikwa kwenye buffer imara ya stack, na jibu linalitafsiriwa kwenye arifa asilia; matokeo ya uchambuzi huhifadhiwa kwa TTL ndani ya kiini, na utafutaji unaendelea kwa jina kilekile hutumia arifa moja tu ya mitandao. Majina ya domeni ya stack mbili huchambuliwa kwa pamoja kulingana na RFC 8305 `A` na `AAAA`, kisha orodha ya maelezo yaliyochanganyikiwa hutumiwa kwa shindani la kuunda muungano.

## Sifa muhimu

- Upakishi na utafakuzi bila heap: `encode_query` huliandika swali kwenye array ya stack ya baiti 512, na `decode_reply` hulisoma jibu mahali pale. Kielelezo cha mng'ao huendeshwa tu kwa kurudi nyuma kwa usahihi, idadi ya kurudi, mipaka ya lengo na urefu wa jina zote zina kiwango cha juu; kielelezo cha mzunguko ambacho haliko thabiti kitatoa `PointerLoop` au `MalformedPkt`.
- Hifadhi ya TTL iliyoangaziwa: LRU ya kamba mbili na kiwango cha juu imara, nafuзи zinazorudiwa kutoka kwenye orodha ya bure, na hifadhi haiendelei kukua baada ya kufikia mpaka. Kila sehemu huandika wakati halisi wa kumalizika, na hifadhi ya 1 Hz huondoa sehemu zilizokadha.
- Muunganiko wa utafutaji unaendelea: utafutaji unaendelea kwa jina kilekile `(jina la domeni, aina)` hutumia `Notify` moja, kiongozi wa kwanza tu anaingia mitandaoni, wachungu wengine hufikia jibu ile ile baada ya kuaonyeshwa. Akipigwa kengeu, matokeo ya kupinga wakati huyatilika pia, wakati wote haiwezi kusimama milele.
- Shindani la stack mbili: kwanza utafutaji wa `AAAA` na `A` hufanyika kwa pamoja, kundi linalofanikiwa hutumia mara moja; ukilekile `A` kwanza linafanikiwa, kundi lingine hupata nyakati 50 ya milisekunde ya kufuata, na kundi linaloshindwa au tupu huliendelea kusubiri mpaka utafutaji wake uweze kupinga wakati, haiachi kwa kushindwa kwa kundi moja tu. Wakati wa muunganiko, maelezo hupangwa kwa mpangilio wa IPv6, IPv4, jaribio halianza kwa nafasi ya milisekunde 250; jaribio moja tu linalokuwepo linashindwa, jaribio jengwa linaanza mara moja kwa maelezo ifuatayo, muunganiko wa kwanza unafanikiwa hufuta ajira zote zilizoshindwa na kurudisha soketi zake.
- Njia mbili za UDP na TCP: majibu ya kawaida hutumia UDP; sifa `tcp` ikiwa imewashwa na driver imeteunwa `TcpDriver`, majoibu yenye alama ya ukatomwaji huchukua kiambani cha kufanikiwa kwa TCP yenye kamba mbili za urefu.
- Mwongozo wa mzunguko: `load_system_cfg` husoma `/etc/resolv.conf` na `/etc/hosts`. Ikiwa faili hazipo, hutumia `127.0.0.1:53` na orodha tupu ya vifaa, na mazingira ya sanda na Miri yana tabia ile ile.

## Muundo wa moduli

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` na ulinzi dhidi ya kielelezo cha mng'ao.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` na `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, jedwali la nafuзи za LRU na muunganiko wa utafutaji unaendelea.
- `src/resolver.rs`: `Resolver`, inayojibu orodha ya vifaa, hifadhi, utafutaji wa UDP na urejesho wa TCP.
- `src/eyeball.rs`: kuchanganya maelezo, shindani la uchambuzi wa stack mbili na shindani la muunganiko.
- `examples/dns_resolve.rs`: onyesho kamili la uchambuzi, kuchanganya maelezo na shindani.

## Mfano wa matumizi

Mfano kamili unaendeshwa hapa chini unalingana na `examples/dns_resolve.rs`:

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

## Kifaa cha uchambuzi

`Resolver::resolve` hufuata mpangilio wa orodha ya vifaa, hifadhi ya TTL, muunganiko wa utafutaji unaendelea, na utafutaji wa UDP, na huleta orodha ya maelezo ya aina iliyombwa. Jina la domeni hutafsiriwa kuwa herufi na nukta ya mwisho hutoa; maelezo ya IP hurudiwa wenyewe.

`Resolver::resolve_auto` hupatikana sifa `tcp` ikiwa imewashwa. Inaanza kwa njia ile ile ya UDP, ikikiri alama ya ukatomwaji hutuma utafutaji wa TCP, na hutoa matokeo kamili kwenye hifadhi ile ile.

`connect_happy` pia huchambua maelezo ya stack mbili kupitia `Resolver::resolve_auto`, hivyo majoibu ya UDP yaliyotomwa huchukua TCP kwanza, kisha kuingia shindani la muunganiko.

`Resolver::new` hutumia saa ya mzunguko na hifadhi chache; `Resolver::with_cache` huchukua hifadhi maalum, rahisi kwa majaribio au kushiriki matokeo yaliyopo.

## Kifaa cha upakishi/utafakuzi

`QType` inawakilisha `A` au `AAAA`. `encode_query` huliandika utafutaji wa rekurisi kwenye array ya baiti 512 ya kiume na huleta urefu; `decode_reply` huhakiki namba ya biashara, sehemu za jibu na kielelezo cha mng'ao, hutoka alama ya ukatomwaji, TTL ndogo zaidi na rekodi za maelezo.

## Kifaa cha mwongozo

`DnsCfg` huhifadhi orodha ya seva za majina, orodha ya vifaa, wakati wa kupinga kwa mara moja na idadi ya mizunguko ya urupono. Wakati wa kupinga wa chache ni milisekunde 250, na mizunguko miwili ya urupono.

`parse_resolv_conf` na `parse_host_file` ni vifungo vya uchambuzi wa maandishi ya kawaida, havishiki faili. `load_system_cfg` husoma faili za mfumo na hujaza mwongozo; ikiwa faili hazipo, seva ya kung'anishwa na orodha tupu ya vifaa huondolewa.

## Kifaa cha hifadhi

`DnsCache` huhifadhi orodha ya maelezo kwa uwekefu wa `QueryKey`. `insert` huliandika kwa TTL ya sekunde, `get` husoma na kushusha mpangilio wa LRU, `evict_expired` huondoa mara moja sehemu zilizokadha. Ikiwa hifadhi inatengenezwa na tayari imeingia kwenye muktado wa kiini, hifadhi ya 1 Hz huandikishwa kisheria.

## Kifaa cha shindani

`interleave_addr_li` huleta orodha ya maelezo lengo kwa mpangilio wa IPv6, IPv4.

`race_resolve` huchambua maelezo ya makundi mawili kwa pamoja, kundi linalofika mara moja hutumiwa, kundi lingine hupata nyakati 50 ya milisekunde ya kufuata.

`race_connect` huanzisha jaribio la muunganiko kimoja kimoja kwa nafasi yaliyotolewa, na kwanza matokeo yanayofanikiwa, ajira zingine zote zinaisha.

`connect_happy` hupatikana sifa `tcp` ikiwa imewashwa, huliunganisha uchambuzi, kuchanganya maelezo na shindani la muunganiko kwenye wito mmoja, na huleta mtiririko mshindi na maelezo ya mpenzi.
