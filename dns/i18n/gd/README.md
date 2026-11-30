[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Sgìre rèidhidh DNS aig hio. Tha iarrtasan ainm domhain air an crìochnachadh a-staigh nan-tìde asincronach aon-chern, chan eil gairmean bhlòcaich chuingealaich mar `getaddrinfo` air an cur a-steach do phool snàithlean tuilleadh. Tha na soicéid a' tighinn bho [hio_net](https://docs.rs/hio_net), agus tha contract nan dràibhear in-mhalairt/ach-mhalairt a' tighinn bho [hio_trait](https://docs.rs/hio_trait)。

Sgrìobhadh pacaidean iarrtasa gu buffar stacadh seasmhach, agus thèid freagairtean a rèiteachadh air a' phacad tùsail; tha toraidhean rèidhaidh air an cùrach anns a' chearn a rèir TTL, agus chan eil ach aon phacad eangail air a chur airson iarrtasan concurrent den ainm aon. Thèid domhainnean dà-shtacad a rèiteachadh gu parallel airson `A` is `AAAA` a rèir RFC 8305, agus an uair sin ceanglaichean a dhèanamh farpais le liosta seòlaidhean air an eadar-leabhadh.

## Feartan bunasach

- Codec gun phuingeadh stòca: sgrìobhaidh `encode_query` a' cheist a-steach do àrra stacadh 512 byte, agus leughaidh `decode_reply` am freagairt air a' phacad tùsail. Chan fhaod pointair còmhaireachaidh ach leum cùlaibh gu doirbh; tha cuingeal air an àireamh de leum, crìoch an t-amas is fad an ainm; gheibh pointair cearcallach meurra `PointerLoop` no `MalformedPkt`.
- Cùrach TTL tite: LRU dà-theicn le cuingead seasmhach, slatan air an ath-chleachdadh bho liosta saor, chan eil an cùrach a' fàs nas motha às deidh a bhuinn a ruigh. Tha gach ionntradh a' clàradh àm dol thar ùine absaluite; glanadh geada air a chleachdadh aig 1 Hz a' toirt air falbh iontradaichean dol thar ùine.
- Co-ghnàthachadh iarrtasan anns an t-sruth: iarrtasan concurrent den aon `(domhan, seòrsa)` a' roinneadh aon `Notify`, chan eil ach an neach-gairm an toisich a' faighinn cothrom air an eangail, bidh na neach-gairm eile a' leughadh an aon toradh às deidh an ath-bheothachaidh. Nuair a chuirear an ceàrdadair dheth, foillseachaidh e toradh àm-thuiris cuideachd; cha stad na neach-gairm nas fhaide air adhart gu bràth.
- Farpais dà-shtacad: iarr `AAAA` is `A` aig an aon àm an toiseach; cleachd an teaghlach soirbheachail sa bhad; nuair a bhuannaicheas `A` an toiseach, gheibh an teaghlach eile 50 ms de dhealas; nuair a thilleas teaghlach no nach eil e falamh, leanas an teaghlach eile a' feuchainn gu ruige àm-thuiris na h-iarrtasa fhèin, cha sguir e air sgàth fhaillig aon teaghlach ro làimh. Aig an ceangal, ordachadh seòlaidhean IPv6, IPv4 ann an ìre eadar-mhalairt, togail feum mus le 250 ms; nuair a thilleas an aon fheusain anns an t-sruth, thòisich an ath seòladh sa bhad; bidh an ceangal soirbheachail an toiseach a' cur dheth na gnìomhan a chaill gu lèir is a' faighinn nan soicéid a-rithist.
- Dà shlighe UDP is TCP: bidh freagairtean àbhaisteach a' dol thar UDP; nuair a bheir am feart `tcp` an dràibhear `TcpDriver` air a chleachdadh, bidh freagairtean le comharra ghearrtha air an atharrachadh gu iarrtas TCP le ro-rèir fad dà-bhite.
- Stèidh siostam: leugh `load_system_cfg` `/etc/resolv.conf` is `/etc/hosts`. Nuair nach eil faidhlichean ann, thill gu `127.0.0.1:53` is clàr-eisling falamh; tha an giùlan co-chòrdail ann an sàbains is àiteachan Miri.

## Structar mòid

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` is dìon air aghaidh comharran comharrachaidh.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` is `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, clàr slatan LRU is co-ghnàthachadh iarrtasan anns an t-sruth.
- `src/resolver.rs`: `Resolver`, urras a thaobh a' chlàir-eisling, a' chùrach, iarrtasan UDP is tilleadh TCP.
- `src/eyeball.rs`: eadar-mhalairt seòlaidhean, farpais rèidhidh dà-shtacad is farpais ceangail.
- `examples/dns_resolve.rs`: taisbeanadh slàn air rèidhe, eadar-mhalairt seòlaidhean is farpais.

## Eiseimpleabh cleachdaidh

Tha an eiseimpleabh slàn ruithleach gu h-ìosal a' freagairt ri `examples/dns_resolve.rs`:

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

## Eadar-aghaidh rèidhidh

Gheibh `Resolver::resolve` luachan ann an òrdugh a' chlàir-eisling, a' chùrach TTL, a' cho-ghnàthachaidh anns an t-sruth, is iarrtas UDP, agus thilleas e liosta seòlaidhean den t-seòrsa iarrta. Thèil ainmean domhain a thionndadh gu lùib is an puing dheireannach a dhìon; thilleas litreachan IP an fheadhainn fhèin gu dìreach.

Faodaidh `Resolver::resolve_auto` a chleachdadh nuair a bhios am feart `tcp` fosgla. Leanas e an aon shlìde UDP an toiseach, is às deidh comharra ghearrtha fhaighinn, atharraichidh e gu iarrtas TCP sa bheag, is sgrìobhaidh e an toradh slàn a-steach don aon chùrach.

Tha `connect_happy` cuideachd a' rèiteachadh seòlaidhean dà-shtacad tro `Resolver::resolve_auto`, mar sin bidh freagairtean UDP gearraichte a' leantainn TCP an toiseach, mus tèid a-steach do fharpais ceangail.

Bidh `Resolver::new` a' cleachdadh cloc an t-siostaim is cùrach àbhaisteach; ghabhaidh `Resolver::with_cache` cùrach sònraichte, goireach airson deuchainn no roinn toraidhean at-ta.

## Eadar-aghaidh codec

Tha `QType` a' ciallachadh `A` no `AAAA`. Sgrìobhaidh `encode_query` iarrtas ath-thionndaidh sa bharraidh 512 byte aig an callair is tilleas e an fhad; dearbhaichidh `decode_reply` àireamh transactain, bitichean freagairt is comharran comharrachaidh, agus thogaidh e comharra ghearrtha, TTL as lugha is clàran seòlaidh.

## Eadar-aghaidh stèidh

Glaoidh `DnsCfg` liosta searbhaichean ainm, clàr-eisling, àm-thar aon iarrtasa is àireamh cuairtean atharrach. Tha an àm-thar àbhaisteach 250 ms, dà chuart atharrach.

Tha `parse_resolv_conf` is `parse_host_file` nan gnìomhan rèidh teacsa glan, gan coisrigeadh gun urras faidhle-siostam. Leughaidh `load_system_cfg` faidhlichean a' phlataig is lìonaidh an stèidh; nuair nach eil faidhle ann, cùm an seirbheiseach lùib is clàr-eisling falamh.

## Eadar-aghaidh cùrach

Glaoidh `DnsCache` liostan seòlaidhean le `QueryKey` mar iuchair. Sgrìobhaidh `insert` aig ìre TTL-dìog, leughaidh `get` is ùrachaidh òrdugh LRU, is glanaidh `evict_expired` iontradaichean dol thar ùine sa bhad. Nuair a chruthaichear a' chùrach ann an co-theacsa ceann, clàraichidh e geada 1 Hz gu fèin-ghluasadach.

## Eadar-aghaidh farpais

Gineadh `interleave_addr_li` liosta seòlaidhean naidhidh ann an ìre IPv6, IPv4.

Rèidheadh `race_resolve` dà theaghlach seòlaidhean gu parallel; bidh a' chiad theaghlach a' ruighinn air a chleachdadh sa bhad, is gheibh an teaghlach eile 50 ms de dhealas.

Tòisichidh `race_connect` feum mus ceangail aon air aon aig an eadar-ama sònaichte; às deidh a' chiad toradh soirbheachail tilleadh, cuiridh e dheth na gnìomhan eile.

Faodaidh `connect_happy` a chleachdadh nuair a bhios am feart `tcp` fosgla; co-mheasgaich e rèidhe, eadar-mhalairt seòlaidhean is farpais ceangail ann an aon ghairm, agus thilleas e an sruth buannaich is seòladh an aghaidh.
