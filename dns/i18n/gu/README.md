[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio નું DNS રિઝોલ્યુશન લેયર. તે સિંગલ-કોર એસિન્ક્રોનસ રનટાઇમમાં ડોમેન નેમ લૂકઅપ પૂર્ણ કરે છે, `getaddrinfo` જેવા સિંક્રોનસ બ્લોકિંગ કૉલને થ્રેડ પૂલમાં મૂકવાનું છોડી દે છે. સોકેટ [hio_net](https://docs.rs/hio_net) થી આવે છે, સેન્ડ/રિસીવ ડ્રાઇવર કોન્ટ્રાક્ટ [hio_trait](https://docs.rs/hio_trait) થી.

ઝૂરી પેકેટ્સને ફિક્સ્ડ સ્ટેક બફરમાં લખવામાં આવે છે, અને રિસ્પોન્સ તે જ મૂળ પેકેટ પર પાર્સ થાય છે; પાર્સિંગ નિપજનું TTL મુજબ કોરમાં કેશ કરવામાં આવે છે, અને સમાન નામની સામાંતર ઝૂરીઓ માટે ફક્ત એક નેટવર્ક પેકેટ મોકલાય છે. ડ્યુઅલ-સ્ટેક ડોમેનનમ માટે RFC 8305 પ્રમાણે `A` અને `AAAA` નું સામાંતર પિઠાકરણ કરવામાં આવે છે, ત્યારે રેસિંગ કનેક્શન માટે ક્રોસ-એલ્ટર્નેટિંગ એડ્રેસ લિસ્ટ વાપરવામાં આવે છે.

## મુખ્ય ટેવ

- હીપ-લેસ કોડિંગ-ડીકોડિંગ: `encode_query` પ્રશ્નને 512 બાઇટના સ્ટેક એરેમાં લખે છે, અને `decode_reply` રિસ્પોન્સની સ્થાનિક રીતે વાંચે છે. કમ્પ્રેશન પોઇન્ટર માત્ર સખત બેકવર્ડ જંપની મંજૂરી આપે છે, જંપની સંખ્યા, ટાર્ગેટ બાઉન્ડરી અને નામની લંબાઈ પર સીમાઓ છે, અને જુઠ્ઠા લૂપ પોઇન્ટર `PointerLoop` અથવા `MalformedPkt` ઉત્પન્ન કરે છે.
- કંપેક્ટ TTL કેશ: ફિક્સ્ડ મહત્તમ સાથેનું ડ્યુઅલ-લિન્ક્ડ LRU, સ્લોટ ફ્રી લિસ્ટમાંથી પુનઃવરતીય છે, કેશ સીમા પર પહોંચ્યા પછી વધતું નથી. દરેક એન્ટ્રી નિરપેક્ષ એક્સપાયરલ સમય રેકોર્ડ કરે છે, 1 Hz રિકવરી હૂક એક્સપાઇર્ડ એન્ટ્રીઓ સાફ કરે છે.
- ઇન-ફ્લાઇટ ઝૂરી સંયોજન: સમાન `(ડોમેન, પ્રકાર)` ની સામાંતર ઝૂરીઓ એક `Notify` શેર કરે છે, ફક્ત પ્રથમ કૉલર નેટવર્ક ઍક્સેસ કરે છે, અન્ય કૉલર વેક-અપ પછી તે જ નિપજ વાંચે છે. લીડર રદ થાય ત્યારે પણ ટાઈમઆઉટ નિપજ પ્રકાશિત થાય છે, મોડી આવનારા કૉલર કાયમ માટે pending થતાં નથી.
- ડ્યુઅલ-સ્ટેક રેસિંગ: પહેલાં સામાંતરપણે `AAAA` અને `A` ઝૂરી કરવામાં આવે છે, સફળ કુલંભ ત્વરિતપણે વાપરવામાં આવે છે; `A` પહેલું સફળ થાય ત્યારે બીજું કુલંભ 50 મિલિસેકન્ડનું પીછો સમય મેળવે છે, એક કુલંભ નિષ્ફળ અથવા ખાલી હોય ત્યારે બીજું કુલંભ પોતાની ઝૂરીના ટાઈમઆઉટ સુધી રહે છે, એક-પક્ષીય નિષ્ફળતાથી વહેલું ત્યાગ નથી. કનેક્શન સ્થાપિત કરતી વખતે IPv6, IPv4 ક્રોસ-એલ્ટર્નેટિંગ ક્રમે ગોઠવવામાં આવે છે, 250 મિલિસેકન્ડના અંતરે પ્રયાસ શરૂ કરવામાં આવે છે; એકમાત્ર ઇન-ફ્લાઇટ પ્રયાસ નિષ્ફળ થાય ત્યારે ત્વરિતપણે બીજું એડ્રેસ શરૂ કરવામાં આવે છે, પ્રથમ સફળ કનેક્શન બધા હારી ગયેલાં ટાસ્ક રદ કરે છે અને તેમના સોકેટ રિક્લેમ કરે છે.
- UDP અને TCP બે રસ્તા: સામાન્ય રિસ્પોન્સ UDP દ્વારા જાય છે; `tcp` ફીચર ચાલુ હોય અને ડ્રાઇવર `TcpDriver` અનુસ્થાપિત કરે ત્યારે, ટ્રન્કેશન ફ્લેગવાળો રિસ્પોન્સ આપમેળે 2-બાઇટ લેન્થ પ્રેફિક્સવાળા TCP ઝૂરીમાં બદલાય છે.
- સિસ્ટમ કન્ફિગરેશન: `load_system_cfg` `/etc/resolv.conf` અને `/etc/hosts` વાંચે છે. ફાઈલ ગેબાં હોય ત્યારે `127.0.0.1:53` અને ખાલી હોસ્ટ ટેબલ પર પડે છે, સેન્ડબોક્સ અને Miri પર્યાવરણમાં વર્તન સમાન રહે છે.

## મોડ્યુલ સ્ટ્રક્ચર

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` અને કમ્પ્રેશન પોઇન્ટર સુરક્ષા.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` અને `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU સ્લોટ ટેબલ અને ઇન-ફ્લાઇટ ઝૂરી સંયોજન.
- `src/resolver.rs`: `Resolver`, હોસ્ટ ટેબલ, કેશ, UDP ઝૂરી અને TCP ફોલબેક માટે જવાબદાર.
- `src/eyeball.rs`: એડ્રેસ ક્રોસ-એલ્ટર્નેશન, ડ્યુઅલ-સ્ટેક રિઝોલ્યુશન રેસિંગ અને કનેક્શન રેસિંગ.
- `examples/dns_resolve.rs`: પૂર્ણ ડેમો – રિઝોલ્યુશન, એડ્રેસ ક્રોસ-એલ્ટર્નિંગ અને રેસિંગ.

## ઉપયોગનું ઉદાહરણ

નીચેનું પૂર્ણ ચાલતું ઉદાહરણ `examples/dns_resolve.rs` સાથે સુસંગત છે:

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

## રિઝોલ્યુશન ઇન્ટરફેસ

`Resolver::resolve` હોસ્ટ ટેબલ, TTL કેશ, ઇન-ફ્લાઇટ સંયોજન, UDP ઝૂરીના ક્રમે મૂલ્ય મેળવે છે, અને રિક્વેસ્ટ કરેલ પ્રકારનું એડ્રેસ લિસ્ટ પરત કરે છે. ડોમેનનમને એકીકૃત રીતે લોઅરકેસમાં ફેરફાર કરવામાં આવે છે અને છેલ્લું ડોટ કાઢવામાં આવે છે; IP લિટરલ પોતાને જ પરત કરે છે.

`Resolver::resolve_auto` `tcp` ફીચર ચાલુ હોય ત્યારે ઉપલબ્ધ છે. તે પહેલાં સમાન જ UDP રસ્તો વાપરે છે, ટ્રન્કેશન ફ્લેગ મળ્યા પછી આપમેળે TCP ઝૂરીમાં બદલાય છે, અને પૂર્ણ નિપજને તે જ કેશમાં લખે છે.

`connect_happy` પણ `Resolver::resolve_auto` દ્વારા ડ્યુઅલ-સ્ટેક એડ્રેસ રિઝોલ્વ કરે છે, તેથી ટ્રન્કેટેડ UDP રિસ્પોન્સ પહેલાં TCP દ્વારા પૂર્ણ થાય છે, ત્યારે કનેક્શન રેસિંગમાં પ્રવેશે છે.

`Resolver::new` સિસ્ટમ ક્લોક અને ડિફૉલ્ટ કેશ વાપરે છે; `Resolver::with_cache` કસ્ટમ કેશ સ્વીકારે છે, ટેસ્ટિંગ અથવા અસ્તિત્વમાં હાલની નિપજો શેર કરવા માટે સુવિધાજનક.

## કોડિંગ-ડીકોડિંગ ઇન્ટરફેસ

`QType` `A` અથવા `AAAA` દર્શાવે છે. `encode_query` કૉલરના 512 બાઇટના એરેમાં રિકર્સિવ ઝૂરી લખે છે અને લંબાઈ પરત કરે છે; `decode_reply` ટ્રાન્ઝેક્શન નંબર, રિસ્પોન્સ બિટ અને કમ્પ્રેશન પોઇન્ટર ચકાસે છે, ટ્રન્કેશન ફ્લેગ, ન્યૂનતમ TTL અને એડ્રેસ રેકોર્ડ કાઢે છે.

## કન્ફિગરેશન ઇન્ટરફેસ

`DnsCfg` નેમ સર્વર લિસ્ટ, હોસ્ટ ટેબલ, એક-વાર ટાઈમઆઉટ અને રિટ્રાય રાઉન્ડ સાચવે છે. ડિફૉલ્ટ ટાઈમઆઉટ 250 મિલિસેકન્ડ, બે રાઉન્ડ રિટ્રાય.

`parse_resolv_conf` અને `parse_host_file` શુદ્ધ ટેક્સ્ટ પાર્સિંગ ફંક્શન છે, ફાઈલસિસ્ટમને ઍક્સેસ કરતા નથી. `load_system_cfg` પ્લેટફોર્મ ફાઈલ વાંચે છે અને કન્ફિગરેશન ભરે છે; ફાઈલ ગેબાં હોય ત્યારે લૂપબેક સર્વર અને ખાલી હોસ્ટ ટેબલ જળવાય છે.

## કેશ ઇન્ટરફેસ

`DnsCache` `QueryKey` ને કી તરીકે એડ્રેસ લિસ્ટ સાચવે છે. `insert` સેકન્ડ-લેવલ TTL વડે લખે છે, `get` વાંચે છે અને LRU ક્રમ નવી બનાવે છે, `evict_expired` ત્વરિતપણે એક્સપાઇર્ડ એન્ટ્રીઓ સાફ કરે છે. કેશ સંઘતિત થતી વખતે જો પહેલેથી કોર કન્ટેક્સ્ટમાં હોય, તો આપમેળે 1 Hz રિકવરી હૂક રજિસ્ટર થાય છે.

## રેસિંગ ઇન્ટરફેસ

`interleave_addr_li` IPv6, IPv4 ક્રોસ-એલ્ટર્નેટિંગ ક્રમે ટાર્ગેટ એડ્રેસ લિસ્ટ ઉત્પન્ન કરે છે.

`race_resolve` બે કુલંભના એડ્રેસ સામાંતરપણે રિઝોલ્વ કરે છે, પહેલું પહોંચેલ કુલંભ ત્વરિતપણે વાપરવામાં આવે છે, બીજું કુલંભ 50 મિલિસેકન્ડનું પીછો સમય મેળવે છે.

`race_connect` આપેલ અંતર પ્રમાણે ક્રમશઃ કનેક્શન પ્રયાસ શરૂ કરે છે, પ્રથમ સફળ નિપજ પરત થઈ ત્યારે બાકીનાં ટાસ્ક રદ કરે છે.

`connect_happy` `tcp` ફીચર ચાલુ હોય ત્યારે ઉપલબ્ધ છે, રિઝોલ્યુશન, એડ્રેસ ક્રોસ-એલ્ટર્નિંગ અને કનેક્શન રેસિંગને એક કૉલમાં જોડે છે, જીતનાર ટેસ્ટ્રિમ અને પીર એડ્રેસ પરત કરે છે.
