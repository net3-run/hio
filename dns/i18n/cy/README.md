[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Haen dad-ddeallu DNS hio. Mae'n gwblhau holi enwau meysydd o fewn gweithredydd amhrisynnol un-deg, ac felly nad yw'n tynnu caledi blocio cydnol fel `getaddrinfo` i bwl llinellau. Mae'r sgetsi yn dod o [hio_net](https://docs.rs/hio_net), ac mae'r cyfod drwydd anfon a darllen o [hio_trait](https://docs.rs/hio_trait).

Mae gwybodaeth holi yn cael ei ysgrifennu i ffiniau stac sefydlog, ac mae'r ateb yn cael ei ddeall ar y gwybodaeth wreiddiol; mae canlyniadau dad-ddeallu yn cael eu cachio yn ôl TTL o fewn y craidd, ac mae holi paralel yr un enw ond yn anfon un gwybodaeth rhwydwaith. Mae enwau meysydd ddwy stac yn cael eu dad-ddeallu'n gyfoethraidd yn ôl RFC 8305 ar gyfer `A` a `AAAA`, ac yna'n defnyddio rhestr cyfeiriadau gwrthgwrth mewn ras sefydlu cysylltiad.

## Nodweddau Craidd

- Arlosgi/adran rhain heb goshynnu: `encode_query` yn ysgrifennu'r gwestiwn i arwyneb stac 512 beit, `decode_reply` yn darllen yr ateb ar y lle. Nid yw pwyntyddiau gwasgiad ond yn caniatáu neidio'n gynyddol yn ôl, mae terfannau ar nifer neidio, ffiniau targed ac hyd enw, bydd pwyntydd cylchol gwaeth yn cael `PointerLoop` neu `MalformedPkt`.
- Cach TTL tynnu: LRU dilyniannol ddwyoch gyda therfyn sefydlog, mae sleitau yn cael eu haildefnyddio o'r rhestr rydd, ac ar ôl cyrraedd y terfyn nid yw'n dyddio. Mae pob eitem yn cofnodi amser cau hynodol, ac mae hwc adferol 1 Hz yn glirio eitemau hynodol.
- Cyfuno holi ar y llwybr: mae holi paralel yr un `(enw meysydd, math)` yn rhannu un `Notify`, ond mae'r gyntaf galwgyrch yn myned at y rhwydwaith, mae'r eraill yn darllen yr un canlyniad ar ôl eu hadfywio. Pan ganslir y arweinydd, caiff canlyniad amser cau gael ei gyhoeddau hefyd, ac ni fydd y rhai sy'n cael eu dilyn yn cael eu rhuddio'n barhaeddi.
- Rasio ddwy stac: yn gyntaf, holi `AAAA` a `A` ar yr un pryd, mae'r teulu llwyddiannus yn cael ei ddefnyddio ar unwaith; pan llwyddir `A` yn gyntaf, mae'r teulu arall yn cael 50 milieiliad o amser cloffio, pan fo un teulu yn methu neu'n wag mae'r arall yn aros tan amser cau ei holi ei hun, ni chynigir cyn i un teulu fethu. Ar ddechrau cysylltu, mae'n trefnu'n gwrthgwrth rhwng IPv6 a IPv4, yn dechrau ceisiadau ar bellter o 250 milieiliad; pan fo ceisiad ar y llwybr yn methu, caiff y cyfeiriant nesaf ei ddechrau ar unwaith, a bydd y cysylltiad llwyddiannus cyntaf yn canslio pob gwaith goll ac yn adfer ei sgetsi.
- Ddau lwybr, UDP a TCP: mae atebion arferol yn defnyddio UDP; pan fo nodwedd `tcp` yn agored ac mae'r drwydd yn gweithredu `TcpDriver`, caiff atebion gyda baner dorri eu newid yn awtomatig i holi TCP gyda blwch hyd dau beit.
- Gosodiad system: `load_system_cfg` yn darllen `/etc/resolv.conf` a `/etc/hosts`. Pan fo ffeil yn absennol, addef i `127.0.0.1:53` a thabl prif gyfeiriadau gwag, mae'ch gweithredu yn unffurf mewn amgylcheddau sbos a Miri.

## Strwythur Modiwlau

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` a phrotegu pwyntyddiau gwasgiad.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` a `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, tabl sleitau LRU a chyfuno holi ar y llwybr.
- `src/resolver.rs`: `Resolver`, yn gyfrifol am y tabl prif gyfeiriadau, y cach, holi UDP ac addef TCP.
- `src/eyeball.rs`: gwrthgwrth cyfeiriadau, rasio dad-ddeallu ddwy stac a rasio cysylltu.
- `examples/dns_resolve.rs`: dangos llawn o ddiffoddau, gwrthgwrth cyfeiriadau a rasio.

## Enghraifft Defnydd

Mae'r enghraifft llawn gweithredu a ganlynol yn cyfateb i `examples/dns_resolve.rs`:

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

## Ryngwynebau Dad-ddeallu

`Resolver::resolve` yn cymryd gwerth yn ôl trefn y tabl prif gyfeiriadau, y cach TTL, cyfuno ar y llwybr, a holi UDP, gan ddychwelyd rhestr cyfeiriadau o'r math a geisiodd. Bydd yr enw meysydd yn cael ei newid i lythyrau bach a chael y pwynt terfynol ei dynnu; bydd literydd IP yn cael ei dychwelyd ei hun ar y cyfan.

`Resolver::resolve_auto` ar gael pan fo nodwedd `tcp` yn agored. Mae'n mynd trwy'r lwybr UDP unigol cyntaf, ar gael baner torri yn newid i holi TCP yn awtomatig, ac yn ysgrifennu'r canlyniad llawn i'r un cach.

`connect_happy` yn deilwng drwy `Resolver::resolve_auto` hefyd yn dad-deallu cyfeiriadau ddwy stac, felly bydd atebion UDP torri'n mynd trwy TCP yn gyntaf, ac yna'n mynd i mewn i rasio cysylltu.

`Resolver::new` yn defnyddio cloc y system a chach rhagosodiad; `Resolver::with_cache` yn derbyn cach addasiadol, yn hawdd ar arholi neu rannu canlyniadau presennol.

## Ryngwynebau Arlosgi/Adran Rhain

`QType` yn cynrychioli `A` neu `AAAA`. `encode_query` yn ysgrifennu holi adfannol yn un arwyneb 512 beit y galwgyrch a chael ei hyd yn ôl; `decode_reply` yn dilysu rhif trawsactor, bit ateb a phwyntydd gwasgiad, ac yn tynnu baner torri, TTL lleiaf a recordi cyfeiriad.

## Ryngwynebau Gosodiad

`DnsCfg` yn cadw rhestr gweinyddion enwau, tabl prif gyfeiriadau, amser cau unwaith a nifer oil ailgeisio. Amser cau rhagosodiad 250 milieiliad, ailgeisio ddwy gil.

`parse_resolv_conf` a `parse_host_file` yw ffwythiannau dad-ddeallu testun pur, dim mynediad at y ffiniau ffeil. `load_system_cfg` yn darllen ffeiliau'r platform ac yn llenwi'r gosodiad; pan na fydd ffeil yn bodoli, cadw'r gweinydd cydlo a'r tabl prif gyfeiriadau gwag.

## Ryngwynebau Cech

`DnsCache` yn cadw rhestr cyfeiriadau gyda `QueryKey` fel allwedd. `insert` yn ysgrifennu yn ôl TTL eiliadol, `get` yn darllen ac yn adfer trefn LRU, `evict_expired` yn glirio eitemau hynodol ar unwaith. Ar greu'r cach, os yw eisoes mewn cyd-destun craidd, bydd hwc adferol 1 Hz yn cael ei gofrestru'n awtomatig.

## Ryngwynebau Rasio

`interleave_addr_li` yn cynhyrchu rhestr cyfeiriadau targed yn gwrthgwrth rhwng IPv6 a IPv4.

`race_resolve` yn dad-deallu dwy llynedd o gyfeiriadau'n gyfoethraidd, mae'r llynedd sy'n cyrraedd yn gyntaf yn cael ei ddefnyddio ar unwaith, ac mae'r arall yn cael 50 milieiliad o amser cloffio.

`race_connect` yn dechrau ceisiadau cysylltu un wrth un ar y pellter a roddir, pan ddychwela'r canlyniad llwyddiannus cyntaf, canslio'r gweithiau eraill.

`connect_happy` ar gael pan fo nodwedd `tcp` yn agored, yn cyfuno dad-ddeallu, gwrthgwrth cyfeiriadau a rasio cysylltu mewn un galwad, gan ddychwelyd y llif gwnaedol a chyfeiriant yr arall.
