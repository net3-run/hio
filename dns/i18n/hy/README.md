[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio-ի ԴՆՍ բաժնման շերտը։ Դոմենների հարցումները կատարվում են մեկնուկլյար ասինխրոն ձրգանում, այլ չեն նետվում `getaddrinfo`-ի նման նույնական արգելատված կանչերը թրեդերի ավազան։ Հարկատները՝ [hio_net](https://docs.rs/hio_net) հատույթից, իսկ հաղորդման մղիչի պայմանագիրը՝ [hio_trait](https://docs.rs/hio_trait) հատույթից։

Հարցման հաղորդագրությունները գրվում են ֆիքսված ստեկային զանգվածաթել, պատասխանը բաժնվում է բնօրինակ հաղորդագրության վրա, իսկ բաժնման արդյունքը TTL-ով կաշ է դնվում արգելակումում, նույնանուն զուգահեռ հարցումները ցանցային հաղորդագրություն փնդում են միայն մեկ անգամ։ Կրկնակի ստվեր դոմենները RFC 8305-ով զուգահեռ բաժնվում են `A` և `AAAA` տիպերով, ապա փոխգործնակի հասցեների ցուցակով մրցավազքային միացում է հաստատվում։

## Կենտրոնական առանձնահատկություններ

- Բեղից զատ քոդավորում. `encode_query`-ը հարցը գրում է 512 բայթանոց ստեկային մատակարարիչ, `decode_reply`-ը՝ պատասխանը կարդում է նույն տեղում։ Սեղմված ցուցիչները թույլատրվում են միայն խիստ հետ թռիչք, թռիչքների քանակն, թիրախի սահմաններն ու անվան երկարությունն ունեն վերին սահմաններ. չարազուգ ցանցային ցուցիչները ստանում են `PointerLoop` կամ `MalformedPkt`։
- Փաթեթաձև TTL կաշ. Ֆիքսված վերին սահմանով կրկնակի շղթայով LRU, բջիջները վերօգտագործվում են ազատ շղթայից, կաշը սահմանին հասնելուց հետո չի մեծանում։ Յուրաքանչյուր մուտք գրանցում է բացարձակ ամրագրման պահ, իսկ 1 Hz վերադարձման փականը մաքրում է ամրագրված մուտքերը։
- Ուղևորվող հարցումների միավորում. նույն `(դոմեն, տիպ)`-ի զուգահեռ հարցումները բաժանում են մեկ `Notify` կառույց, միայն առաջին կանչողը ցանց է դիմում, իսկ մյուսները արթնումից հետո կարդում են նույն արդյունքը։ Ձեկավարի ընդհատման դեպքում անհապաղ արդյունք է հրապարակվում, և հետագա կանչողները չեն կարող հավերժ ընկել։
- Կրկնակի ստվեր մրցավազք. նախ զուգահեռ հարցվում են `AAAA` և `A`, հաջողված ընտանիքն անհապաղ օգտագործվում է. եթե `A`-ն առաջինը հաջողվում է, մյուսը ստանում է 50 միլիվայրկյան հետագա քայլ. եթե մեկը անհաջող է կամ դատարկ, մյուսը սպասում է իր իսկ ժամկետի ավարտին, չի կտրվում մեկի անհաջողությունից։ Միացման ժամանակ IPv6-ը և IPv4-ը փոխգործնակի էինքանում են, փորձերը սկսվում են 250 միլիվայրկյան միջակայքով. միակ ուղևորվող փորձի անհաջողության դեպքում անհապաղ սկսվում է հաջորդ հասցեն, իսկ առաջին հաջող միացումը զրկում է բոլոր պարտված անոցներն ու վերադարձնում նրանց հարկատները։
- UDP և TCP երկու ուղի. սովորական պատասխանները փնդվում են UDP-ով. երբ `tcp` հատկությունը խթված է և մղիչը ֆասում է `TcpDriver`, կրճատման նշան ունեցող պատասխանները ավտոմատ անցնում են երկուբայթանոց երկարությամբ նախաբանով TCP հարցման։
- Համակարգի կարգավորում. `load_system_cfg`-ը կարդում է `/etc/resolv.conf` և `/etc/hosts`։ Ֆայլի բացակայության դեպքում վերադարձ է `127.0.0.1:53` և դատարկ համակարգիչների աղյուսակ, արանձանց և Miri շրջակայքերում տվածալիքները նույնն են։

## Մոդուլների կառուցվածք

- `src/codec.rs`. `QType`, `encode_query`, `decode_reply`, `DnsReply` և սեղմված ցուցիչների պաշտպանություն։
- `src/conf.rs`. `DnsCfg`, `parse_resolv_conf`, `parse_host_file` և `load_system_cfg`։
- `src/cache.rs`. `DnsCache`, `QueryKey`, LRU բջիջների աղյուսակ և ուղևորվող հարցումների միավորում։
- `src/resolver.rs`. `Resolver`, պատասխանատու է համակարգիչների աղյուսակի, կաշի, UDP հարցումների և TCP փոխարինման համար։
- `src/eyeball.rs`. Հասցեների փոխգործնակություն, կրկնակի ստվեր բաժնման մրցավազք և միացման մրցավազք։
- `examples/dns_resolve.rs`. Արդյունավոր ցուցադրում բաժնման, հասցեների փոխգործնակության և մրցավազքի։

## Օգտագործման օրինակներ

Ցանկալիս արդյունավոր գործարկվող օրինակը համապատասխանում է `examples/dns_resolve.rs`-ին.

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

## Բաժնման հատված

`Resolver::resolve`-ը արժեքները վերցնում է համակարգիչների աղյուսակից, TTL կաշուց, ուղևորվող միավորումից, UDP հարցման հերթականությամբ և հետադարձում է պահանջված տիպի հասցեների ցուցակը։ Դոմեն անունը խոնավանում է և վերջին կետը հանում. IP խոնավանոցը ուղղակիորեն հետադարձնում է ինքն իր։

`Resolver::resolve_auto`-ը կիրառելի է `tcp` հատկությունը խթված դեպքում։ Առաջ անցնում է նույն UDP ուղիով, կրճատման նշանի ստանալուց հետո ավտոմատ անցնում է TCP հարցման և ամբողջական արդյունքը գրում է նույն կաշ։

`connect_happy`-ը նույնպես փոխադարձ բաժնում է կրկնակի ստվեր հասցեներ `Resolver::resolve_auto`-ով, ուստի կրճատված UDP պատասխանները նախ ավարտվում են TCP-ով, ապա անցնում միացման մրցավազք։

`Resolver::new`-ը օգտագործում է համակարգի ժամացույց և լռության կաշ. `Resolver::with_cache`-ը ընդունում է սեփական կաշ՝ հնարավորություն տալով փորձարկումների կամ առկա արդյունքների բաժանման համար։

## Կոդավորման/հակաքոդավորման հատված

`QType`-ը ներկայացնում է `A` կամ `AAAA`։ `encode_query`-ը կանչողի 512 բայթանոց մատակարարիչում գրում է մեկ ռեկուրսիվ հարցում և հետադարձում է երկարությունը. `decode_reply`-ը ստուգում է գործարկման համարը, պատասխանի բիթերը և սեղմված ցուցիչները, պտուղում է կրճատման նշանը, զրկանական TTL-ը և հասցեային գրառումները։

## Կարգավորման հատված

`DnsCfg`-ը պահում է անվան ցանցային մուտքերի ցուցակը, համակարգիչների աղյուսակը, մեկ հարցման ժամկետը և վերափորձերի քանակը։ Լռության ժամկետը՝ 250 միլիվայրկյան, վերափորձեր՝ երկու անգամ։

`parse_resolv_conf` և `parse_host_file` զուտ տեքստային բաժնման ֆունկցիաներ են, որոնք չեն դիմում ֆայլային համակարգի։ `load_system_cfg`-ը կարդում է պլատֆորմի ֆայլերը և լցնում կարգավորումներ. ֆայլերի բացակայության դեպքում պահում է պետական սերվերն ու դատարկ համակարգիչների աղյուսակը։

## Կաշի հատված

`DnsCache`-ը պահում է հասցեների ցուցակներ `QueryKey` բանալիով։ `insert`-ը գրում է վայրկյանային TTL-ով, `get`-ը կարդում և թարմացնում LRU հերթականությունը, `evict_expired`-ը անհապաղ մաքրում է ամրագրված մուտքերը։ Եթե կաշը ստեղծվել է արգելակի համատեքստում, ավտոմատ գրանցվում է 1 Hz վերադարձման փական։

## Մրցավազքի հատված

`interleave_addr_li`-ը փոխադարձաբար IPv6, IPv4 հերթականությամբ մշակում է թիրախային հասցեների ցուցակը։

`race_resolve`-ը զուգահեռ բաժնում է երկու ընտանիքի հասցեներ. առաջինը հապաղի բաժանումը անհապաղ օգտագործվում է, մյուսը ստանում է 50 միլիվայրկյան հետագա քայլ։

`race_connect`-ը տրված միջակայքով առանձին-առանձին սկսում է միացման փորձեր, առաջին հաջող արդյունքի հետադարձումից հետո զրկում է մնացած անոցները։

`connect_happy`-ը կիրառելի է `tcp` հատկությունը խթված դեպքում. միավորում է բաժնումը, հասցեների փոխգործնակությունը և միացման մրցավազքը մեկ կանչում, հետադարձնելով հաղթող հոսքն ու հակաձայնի հասցեն։
