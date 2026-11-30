[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio యొక్క DNS రీజోల్యూషన్ లేయర్. ఇది సింగిల్-కార్డ్ అసింక్రనస్ రన్‌టైమ్‌లో డొమైన్ నేమ్ లుక్‌అప్‌లు పూర్తి చేస్తుంది; `getaddrinfo` లాంటి సింక్‌క్రనస్ బ్లాకింగ్ కాల్స్‌ను త్రెడ్ పూల్‌లోకి పంపడం లేదు. సాకెట్‌లు [hio_net](https://docs.rs/hio_net) నుండి, సెండ్/రిసీవ్ డ్రైవర్ ఒప్పందం [hio_trait](https://docs.rs/hio_trait) నుండి వస్తాయి.

క్వరీ ప్యాకెట్‌లను స్థిరమైన స్టాక్ బఫర్‌లో రాస్తారు; రిస్‌పాన్స్‌ను అదే ప్యాకెట్‌పై పార్స్ చేస్తారు. పార్స్ ఫలితాలను TTL ఆధారంగా కోర్-లో కేషింగ్ చేస్తారు, అదే పేరుతో పరిమాణపరమైన క్వరీలు ఒకే నెట్‌వర్క్ ప్యాకెట్‌ను పంపుతాయి. డ్యూయల్-స్టాక్ డొమైన్‌లు RFC 8305 ప్రకారం `A` మరియు `AAAA` లను పారల్లంగా రీజోల్వ్ చేయించి, ఇంటర్‌లివ్డ్ అడ్రెస్ లిస్ట్‌తో రేస్-కనెక్షన్ ఏర్పరుస్తాయి.

## ప్రధాన లక్షణాలు

- హీప్ వాడకుండా ఎన్‌కోడ్/డికోడ్: `encode_query` ప్రశ్నను 512 బైట్ స్టాక్ అరేలో రాయగా, `decode_reply` రిస్‌పాన్స్‌ను అదే స్థానంలో చదువుతుంది. కంప్రెస్డ్ పాయింటర్లు కచ్చితంగా వెనుకకు మాత్రమే జంప్ చేయగలవు; జంప్ల సంఖ్య, టార్గెట్ సీమలు మరియు నేమ్ పొడవులకు పరిమితులు ఉన్నాయి, దుర్వ్యవస్థిత లూప్ పాయింటర్‌లకు `PointerLoop` లేదా `MalformedPkt` వస్తుంది.
- సాంద్రతాపరమైన TTL కేష్: స్థిరమైన పరిమితితో కూడిన డబుల్-లింక్డ్ LRU, స్లాట్‌లను ఫ్రీ లిస్ట్ నుండి రీయూస్ చేస్తారు, కేష్ పరిమితి చేరితే పెరగదు. ప్రతి ఎంట్రీ అబ్సోల్యూట్ ఎక్స్‌పైరీ సమయాన్ని నమోదు చేస్తుంది, 1 Hz రికలమేషన్ హూక్ ఎక్స్‌పైర్డ్ ఎంట్రీలను తీసెల్తుంది.
- ఇన్-ఫ్లైట్ క్వరీ మేజ్జింగ్: అదే `(డొమైన్, టైప్)` కు పరిమాణపరమైన క్వరీలు ఒకే `Notify` ను షేర్ చేస్తాయి, మొదటి కాల్‌యర్ మాత్రమే నెట్‌వర్క్‌ను యాక్సెస్ చేస్తుంది, మిగతా కాల్‌యర్లు రేల్ అయిన తర్వాత అదే ఫలితాన్ని చదువుతాయి. లీడర్ క్యాన్సిల్ అయినా టైమ్‌అవుట్ ఫలితాన్ని ప్రచురిస్తుంది, తర్వాతీ వాళ్లు స్తబ్ధంగా ఉండరు.
- డ్యూయల్-స్టాక్ రేసింగ్: ముందుగా `AAAA` మరియు `A` లను ఒకేసారి క్వరీ చేస్తారు; విజయవంతమైన ఫ్యామిలీని వెంటనే వాడతారు. `A` ముందుగా విజయవంతమైనప్పుడు మరొక ఫ్యామిలీకి 50 మిల్లీసెకన్లు క్యాచ్-అప్ సమయం ఇస్తారు; ఒక ఫ్యామిలీ ఫెయిల్ అయినా లేదా ఖాళీ అయినా మరొక ఫ్యామిలీ తన క్వరీ టైమ్‌అవుట్ వరకు నిరాకరిస్తుంది, ఏకకాలీన ఫ్యామిలీ ఫెయిలర్‌వల్ల ముందుగా వదులవ్వదు. కనెక్షన్ ఏర్పాటు సమయంలో IPv6, IPv4 క్రమంలో అడ్రెస్‌లను అమర్చి 250 మిల్లీసెకన్ల అంతరంలో ప్రయత్నాలను ప్రారంభిస్తారు; ఏకైక ఇన్-ఫ్లైట్ ప్రయత్నం ఫెయిల్ అయినప్పుడు వెంటనే తర్వాత అడ్రెస్‌ను ప్రారంభిస్తారు, మొదటి విజయవంతమైన కనెక్షన్ మిగతా ఓటమి టాస్కులన్నీ రద్దు చేసి వాటి సాకెట్‌లను రీకలమ్ చేస్తుంది.
- UDP మరియు TCP రెండు మార్గాలు: సాధారణ రిస్‌పాన్స్‌లు UDP ద్వారా వెళ్తాయి; `tcp` ఫీచర్ ఎనబుల్ చేసి డ్రైవర్ `TcpDriver` ని అమలు చేసినప్పుడు, ట్రంకేషన్ ఫ్లాగ్ ఉన్న రిస్‌పాన్స్‌లు ఆటోమేటిక్‌గా టు-బైట్ లెంగ్త్ ప్రీఫిక్స్‌తో కూడిన TCP క్వరీలుగా మారుతాయి.
- సిస్టమ్ కాన్ఫిగరేషన్: `load_system_cfg` `/etc/resolv.conf` మరియు `/etc/hosts` లను చదువుతుంది. ఫైల్స్ లేనప్పుడు `127.0.0.1:53` మరియు ఖాళీ హోస్ట్ టేబుల్‌కు ఫాల్‌బ్యాక్ అవుతుంది; సాండ్‌బాక్స్ మరియు Miri వాతావరణాలలో ప్రవర్తన సమానంగా ఉంటుంది.

## మోడ్యూల్ నిర్మాణం

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` మరియు కంప్రెస్డ్ పాయింటర్ రక్షణ.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` మరియు `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU స్లాట్ టేబుల్ మరియు ఇన్-ఫ్లైట్ క్వరీ మేజ్జింగ్.
- `src/resolver.rs`: `Resolver` — హోస్ట్ టేబుల్, కేష్, UDP క్వరీలు మరియు TCP ఫాల్‌బ్యాక్‌లకు బాధ్యత.
- `src/eyeball.rs`: అడ్రెస్ ఇంటర్‌లివింగ్, డ్యూయల్-స్టాక్ రీజోల్యూషన్ రేసింగ్ మరియు కనెక్షన్ రేసింగ్.
- `examples/dns_resolve.rs`: రీజోల్యూషన్, అడ్రెస్ ఇంటర్‌లివింగ్ మరియు రేసింగ్ యొక్క పూర్తి డెమో.

## ఉపయోగ ఉదాహరణలు

క్రింది పూర్తిగా ఎగ్జిక్యూట్ చేయగల ఉదాహరణ `examples/dns_resolve.rs` కి సంబంధించినది:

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

## రీజోల్యూషన్ ఇంటర్‌ఫేస్

`Resolver::resolve` హోస్ట్ టేబుల్ → TTL కేష్ → ఇన్-ఫ్లైట్ మేజ్జింగ్ → UDP క్వరీ అనే క్రమంలో విలువలను పొంది, అడిగిన టైప్‌కు అనుగుణమైన అడ్రెస్ లిస్ట్‌ను రిటర్న్ చేస్తుంది. డొమైన్‌లను ఏకరూపంగా లోయర్‌కేస్‌కు మార్చి చివరి పాయింట్‌ను తీసెయ్యడం; IP లిటరల్స్ తమను తాము రిటర్న్ చేస్తాయి.

`Resolver::resolve_auto` `tcp` ఫీచర్ ఎనబుల్ చేసినప్పుడు అందుబాటులో ఉంటుంది. ఇది ముందుగా అదే UDP మార్గం వెంట వెళ్లి, ట్రంకేషన్ ఫ్లాగ్ వచ్చిన తర్వాత ఆటోమేటిక్‌గా TCP క్వరీకి మారుతుంది, పూర్తి ఫలితాన్ని అదే కేష్‌లో రాయడం.

`connect_happy` కూడా `Resolver::resolve_auto` ద్వారా డ్యూయల్-స్టాక్ అడ్రెస్‌లను రీజోల్వ్ చేస్తుంది, కాబట్టి ట్రంకేటెడ్ UDP రిస్‌పాన్స్‌లు ముందుగా TCP ద్వారా పూర్తి చేయించుకుని, ఆపై కనెక్షన్ రేసింగ్‌లోకి ప్రవేశిస్తాయి.

`Resolver::new` సిస్టమ్ క్లాక్ మరియు డిఫాల్ట్ కేష్‌ను వాడుతుంది; `Resolver::with_cache` కస్టమ్ కేష్‌ను ఆన్యక్షన్‌గా తీసుకుంటుంది, టెస్టింగ్ లేదా ఉపయోగించిన ఫలితాలను షేర్ చేయడానికి సులభం.

## ఎన్‌కోడింగ్/డికోడింగ్ ఇంటర్‌ఫేస్

`QType` `A` లేదా `AAAA` ని సూచిస్తుంది. `encode_query` కాల్‌యర్‌의 512 బైట్ అరేలో రీక్యూర్సివ్ క్వరీని రాయించి లెంగ్త్‌ను రిటర్న్ చేస్తుంది; `decode_reply` ట్రాన్సాక్షన్ నంబర్, రిస్‌పాన్స్ బిట్లు మరియు కంప్రెస్డ్ పాయింటర్లను వెరిఫై చేసి, ట్రంకేషన్ ఫ్లాగ్, మినిమమ్ TTL మరియు అడ్రెస్ రికార్డులను వెలువెదవస్తుంది.

## కాన్ఫిగరేషన్ ఇంటర్‌ఫేస్

`DnsCfg` నేమ్‌సర్వర్ లిస్ట్, హోస్ట్ టేబుల్, సింగిల్ టైమ్‌అవుట్ మరియు రీట్రై రౌండ్‌లను నిలుపుతుంది. డిఫాల్ట్ టైమ్‌అవుట్ 250 మిల్లీసెకన్లు, రెండు రీట్రై రౌండ్లు.

`parse_resolv_conf` మరియు `parse_host_file` ప్యూర్ టెక్స్ట్ పార్సింగ్ ఫంక్షన్లు, ఫైల్‌సిస్టమ్‌ను యాక్సెస్ చేయవు. `load_system_cfg` ప్లాట్‌ఫారం ఫైల్స్‌ను చదివి కాన్ఫిగరేషన్‌ను నింపుతుంది; ఫైల్స్ లేనప్పుడు లూప్‌బ్యాక్ సర్వర్ మరియు ఖాళీ హోస్ట్ టేబుల్‌ను నిలుపుతుంది.

## కేష్ ఇంటర్‌ఫేస్

`DnsCache` `QueryKey` ని కీగా అడ్రెస్ లిస్ట్‌లను నిల్వ చేస్తుంది. `insert` సెకన్-లెవల్ TTL తో రాయగా, `get` చదివి LRU ఓర్డర్‌ను రిఫ్రెష్ చేస్తుంది, `evict_expired` ఎక్స్‌పైర్డ్ ఎంట్రీలను వెంటనే తీసెలుస్తుంది. కేష్ కోర్ కంటెక్స్ట్‌లో సృష్టించినప్పుడు, 1 Hz రికలమేషన్ హూక్ ఆటోమేటిక్‌గా రిజిస్టర్ అవుతుంది.

## రేసింగ్ ఇంటర్‌ఫేస్

`interleave_addr_li` IPv6, IPv4 అనే క్రమంలో లక్ష్య అడ్రెస్ లిస్ట్‌ను జనరేట్ చేస్తుంది.

`race_resolve` రెండు అడ్రెస్ ఫ్యామిలీలను పారల్లంగా రీజోల్వ్ చేస్తుంది; ముందుగా వచ్చిన ఫ్యామిలీని వెంటనే వాడుతుంది, మరొక ఫ్యామిలీకి 50 మిల్లీసెకన్ల క్యాచ్-అప్ సమయం ఇస్తుంది.

`race_connect` ఇచ్చిన అంతరంలో ఒక్కొక్కటిగా కనెక్షన్ ప్రయత్నాలను ప్రారంభిస్తుంది, మొదటి విజయవంతమైన ఫలితం రిటర్న్ అయిన తర్వాత మిగతా టాస్కులను రద్దు చేస్తుంది.

`connect_happy` `tcp` ఫీచర్ ఎనబుల్ చేసినప్పుడు అందుబాటులో ఉంటుంది; రీజోల్యూషన్, అడ్రెస్ ఇంటర్‌లివింగ్ మరియు కనెక్షన్ రేసింగ్‌ను ఒకే కాల్‌లో సహాకరించి, విజేత స్ట్రీమ్ మరియు పీర్ అడ్రెస్‌ను రిటర్న్ చేస్తుంది.
