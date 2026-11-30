[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Sliotán réitigh DNS ag hio. Críothaíonn sé ceistí ainmneacha laistigh den rithchlár as-sioncronach aon-choirnéach, gan ghlaoigh sioncronacha blocála ar nós `getaddrinfo` a chur isteach i bpol snáithíní a thuilleadh. Tagann na soicéid ó [hio_net](https://docs.rs/hio_net), agus tagann conradh tiománaí I/O ó [hio_trait](https://docs.rs/hio_trait).

Scríobhtar pacáid an cheiste isteach i mbufair sheasta ar an mbuilleog, agus parsáiltear an freagra ar an bpacáid bhunaidh; glactar toradh an pharsála de réir TTL laistigh den chró, agus ní sheoltar ach aon phacáid aonair ar an líonra do cheistí comhthreomhara ar an ainm céanna. Réitítear ainmneacha dhá-staca go comhthreomhar de réir RFC 8305 do `A` agus `AAAA`, agus ansin déantar faráil nasc trí liosta seoltaí eataraghlactha.

## Príomhghnéithe

- Eanchóideáil/lechóideáil gan ceangal ar an ngrua: scríobhann `encode_query` an cheist i mbunán steic 512 beart, agus léann `decode_reply` an freagra in áit. Ní cheadaítear do chomhphriocóirí comhbhrúite ach léamha ginearalta siar, agus tá teorainneacha ábhartha ar líon na léamh, ar theorainneacha an spriocphointe agus ar fhad an ainm; gheobhaidh comhphriocóirí lúibe mhíchruinne `PointerLoop` nó `MalformedPkt`.
- Cacht TTL compaict: LRU dhá-chlasach le teorainn sheasta, déantar slocanna a athúsáid ón gcluach saor, agus ní fhásann an cacht a thuilleadh nuair a shroichtear an teorainn. Taifeadaíonn gach iontráil an t-am iomlán díbhaithe, agus glanann croide athnua ag 1 Hz na hiontrálacha caillte.
- Comhcheangal ceistí in aer: roinneann ceistí comhthreomhara ar an `(ainm, cineál)` céanna aon `Notify` amháin; ní thagann ach an chéad ghlaoptóir ar an líonra, agus léann na glaoptóirí eile an toradh céanna tar éir an tógtha. Nuair a chuirtear an ceannaire ar ceal, scaoileann sé toradh tímeime chomh maith, agus ní mhaileoidh na nglaoigh ina dhiaidh go buan.
- Faráil nasc dhá-staca: ceistítear `AAAA` agus `A` ag an am céanna ar dtús; úsáidtear an teaghlach rathúil láithreach; nuair a bhíonn `A` rathúil ar dtús, faigheann an teaghlach eile 50 millirisic ama chun titim ar a gcéile; nuair a theipeann ar theaghlach amháin nó má tá sé folamh, leanann an teaghlach eile ag fanacht go dtí go sroicheann a cheist féin an tímeam, gan tarrthú go luath de bharr teip aon theaghlaigh. Ag an nasc, ordúitear seoltaí ar bhonn eataraghlactha IPv6, IPv4, agus tosaítear iarrachtaí ag eatramh 250 millirisic; nuair a theipeann ar an iarraidh uathach atá in aer, tosaítear an chéad seoladh eile láithreach; cuirfidh an chéad nasc rathúil gach tasc teipthe ar ceal agus ghabhaidh a soicéid ar ais.
- Dá phas: UDP agus TCP: téann freagraí gnáthaigh trí UDP; nuair a bhíonn an gné `tcp` ar an gcoss agus go mbíonn an tiománaí ag cur `TcpDriver` chun criche, athraítear freagraí a bhfuil comhartha giorraithe acu go huathoimhneach go ceistí TCP le réamh-eilimh dhá bheart faid.
- Cumraíocht chórais: léann `load_system_cfg` `/etc/resolv.conf` agus `/etc/hosts`. Nuair a bhíonn comhaid in easnamh, titeann sé ar `127.0.0.1:53` agus ar chlár taca folamh, agus fanann an gniomh chéanna i mbosca sábháilte agus i Miri.

## Struchtúr módúl

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` agus cosaint comhphriocóirí comhbhrúite.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` agus `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, tábla sloc LRU agus comhcheangal ceistí in aer.
- `src/resolver.rs`: `Resolver`, freagrach as an gclár taca, an cacht, ceistí UDP agus aisghabháil TCP.
- `src/eyeball.rs`: eataraghlacth seoltaí, faráil réitigh dhá-staca agus faráil nasc.
- `examples/dns_resolve.rs`: taispeántas iomlán ar réiteach, eataraghlacth seoltaí agus faráil.

## Samplaí úsáide

Is é an t-eisimpléir iomlán oibriúil seo a leanas a bhaineann le `examples/dns_resolve.rs`:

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

## Comhéadain réitigh

Gheobhaidh `Resolver::resolve` luachanna de réir an ord: clár taca, cacht TTL, comhcheangal in aer, ceist UDP, agus faighfidh sé liosta seoltaí den chineál a iarraidh. Athraítear ainmneacha áitiúla go heilít go hiomlán agus baintear an pointe deireanach; faighfar seoltaí IP ina n-éag.

Tá `Resolver::resolve_auto` ar fáil nuair a bhíonn an gné `tcp` ar an gcoss. Téann sé trí an pas céanna UDP ar dtús, agus nuair a fhaigheann sé comhartha giorraithe, athraíonn sé go uathoimhneach go ceistí TCP, agus scríobhann sé an toradh iomlán isteach sa chacht chéanna.

Déanann `connect_happy` seoltaí dhá-staca a réiteach trí `Resolver::resolve_auto` freisin, mar sin déanann freagraí UDP giorraithe an t-aisghabháil TCP ar dtús sular téann siad isteach sa fharáil nasc.

Úsáideann `Resolver::new` an uaireadóir córais agus an cacht réamhshocraithe; ghlacann `Resolver::with_cache` cacht shainiúil, ábhartha d'eas nó chun toradh atá ann cheana a roinnt.

## Comhéadain enchóideála/lechóideála

Ina ionad `QType` `A` nó `AAAA`. Scríobhann `encode_query` ceist dhathúsach isteach i mbunán 512 beart an ghlaoigh agus faightear an fad; déanann `decode_reply` bailíochtú ar an uimhir ghnóthach, na bití freagartha agus na comhphriocóirí comhbhrúite, agus scaoileann sé an comhartha giorraithe, an TTL is lú agus taifid seoltaí.

## Comhéadain chumraíochta

Stóráiltear liosta seirbhéiseacha ainmneacha, an clár taca, am tímeime aonair agus líon na ngairid le `DnsCfg`. Is é 250 millirisic an tímeam réamhshocraithe, agus dhá shraith gairid.

Is feidhmeanna parsála téacs ghlan iad `parse_resolv_conf` agus `parse_host_file`, gan teagmháil leis an gclist chomhaid. Léann `load_system_cfg` comhaid na platfóir agus líonn sé an chumraíocht; nuair a bhíonn comhaid in easnamh, coinnítear an seirbhéas lúibchúrsa agus an clár taca folamh.

## Comhéadain chachta

Stóráiltear liostaí seoltaí le `DnsCache` de réir `QueryKey`. Scríobhann `insert` de réir TTL slóin, léann `get` agus nuashonraíonn sé ord LRU, agus glanann `evict_expired` iontrálacha caillte láithreach. Nuair a chruthaítear an cacht laistigh d'ábhar an choirne, clárófar croide athnua ag 1 Hz go huathoimhneach.

## Comhéadain fharáil

Gineann `interleave_addr_li` liosta seoltaí sprioc ar bhonn eataraghlactha IPv6, IPv4.

Réitíonn `race_resolve` seoltaí an dá theaghlach go comhthreomhar; úsáidtear an teaghlach a fhreagraíonn ar dtús láithreach, agus faigheann an teaghlach eile 50 millirisic ama chun titim ar a gcéile.

Tosaíonn `race_connect` iarrachtaí nasc amháin in am ag an eatramh a thugtar; tar éis don toradh rathúil ar dtús teacht ar ais, cuirtear na tascanna eile ar ceal.

Tá `connect_happy` ar fáil nuair a bhíonn an gné `tcp` ar an gcoss; comhcheanglaíonn sé réiteach, eataraghlacth seoltaí agus faráil nasc i nglaos amháin, agus faightear an sreabhadh buaiteach agus seoladh an taic.
