[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Узровень развязвання DNS для hio. Ён выконвае даменныя запыты ў аднадзёрным асінхронным асяроддзі выканання і больш не перадае сінхронныя блакуючыя выклікі накшталт `getaddrinfo` ў пул патокаў. Сакеты пастаўляе [hio_net](https://docs.rs/hio_net), а кантракты драйвераў прыёму і перадачы — [hio_trait](https://docs.rs/hio_trait).

Паведамленні запытаў запісваюцца ў фіксаваны стэкавы буфер, а адказ разбіраецца непасрэдна ў зыходным паведамленні. Вынікі развязвання кэшуюцца ў межах ядра з улікам TTL, а для аднайменных паралельных запытаў у сетку адпраўляецца толькі адно паведамленне. Для двухстэкавых даменаў запыты `A` і `AAAA` развязваюцца паралельна паводле RFC 8305, пасля чаго ўсталёўваюцца злучэнні ў рэжыме гонкі з выкарыстаннем спісу чаргуемых адрасоў.

## Асноўныя магчымасці

- Кадаванне і дэкадаванне без канкатэнацыі ў кучы: `encode_query` запісвае пытанне ў стэкавы масіў памерам 512 байтаў, а `decode_reply` чытае адказ на месцы. Сціснутыя паказальнікі могуць накіроўваць толькі строга назад; колькасць пераходаў, межы мэтавых пазіцый і даўжыня імёнаў абмежаваныя. Зламысныя цыклічныя паказальнікі прыводзяць да `PointerLoop` або `MalformedPkt`.
- Кампактны кэш TTL: двухзвязаны LRU з фіксаваным верхнім лімітам; слоты паўторна выкарыстоўваюцца са спісу вольных, а пасля дасягнення ліміту кэш не расце. Кожны запіс захоўвае абсалютны момант заканчэння тэрміну дзеяння, а хук ачысткі з частатой 1 Гц выдаляе пратэрмінаваныя запісы.
- Аб’яднанне актыўных запытаў: паралельныя запыты з аднолькавай парай `(дамен, тып)` выкарыстоўваюць адзін `Notify`. Толькі першы выклікальнік звяртаецца да сеткі, астатнія пасля абуджэння чытаюць той самы вынік. Калі лідар скасаваны, вынік па тайм-аўце ўсё роўна публікуецца, таму наступныя выклікальнікі не застануцца заблакіраванымі назаўжды.
- Двухстэкавая гонка: спачатку адначасова запытваюцца `AAAA` і `A`; сямейства, якое завершыцца паспяхова, выкарыстоўваецца адразу. Калі першым паспяхова завяршаецца `A`, іншаму сямейству даецца 50 мс, каб яго дагнаць. Калі адно сямейства завяршаецца памылкай або пустым вынікам, другое працягвае чакаць да ўласнага тайм-аўту запыту, таму адна памылка не прыводзіць да зачаснай адмовы. Пры ўсталяванні злучэнняў адрасы чаргуюцца ў парадку IPv6, IPv4, а спробы запускаюцца з інтэрвалам 250 мс. Калі адзіная актыўная спроба завяршаецца няўдала, наступны адрас запускаецца неадкладна. Першае паспяховае злучэнне скасоўвае ўсе задачы, якія прайгралі, і вяртае іх сакеты для паўторнага выкарыстання.
- Два шляхі — UDP і TCP: звычайныя адказы перадаюцца праз UDP. Пры ўключанай магчымасці `tcp` і рэалізацыі драйверам `TcpDriver` адказ з сцягом абразання аўтаматычна замяняецца TCP-запытам з двухбайтавым прэфіксам даўжыні.
- Сістэмная канфігурацыя: `load_system_cfg` чытае `/etc/resolv.conf` і `/etc/hosts`. Пры адсутнасці файлаў выкарыстоўваюцца `127.0.0.1:53` і пустая табліца хастоў; паводзіны ў пясочніцы і пад Miri застаюцца аднолькавымі.

## Структура модуля

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` і механізмы абароны пры апрацоўцы сціснутых паказальнікаў.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` і `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, табліца слотаў LRU і аб’яднанне актыўных запытаў.
- `src/resolver.rs`: `Resolver`, які адказвае за табліцу хастоў, кэш, UDP-запыты і пераход на TCP.
- `src/eyeball.rs`: чаргаванне адрасоў, гонка двухстэкавага развязвання і гонка ўсталявання злучэнняў.
- `examples/dns_resolve.rs`: поўная дэманстрацыя развязвання, чаргавання адрасоў і гонкі.

## Прыклад выкарыстання

Наступны поўны прыклад, які можна запусціць, адпавядае `examples/dns_resolve.rs`:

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

## Інтэрфейс развязвання

`Resolver::resolve` звяртаецца па чарзе да табліцы хастоў, кэша TTL, аб’яднання актыўных запытаў і UDP-запыту, пасля чаго вяртае спіс адрасоў запатрабаванага тыпу. Даменныя імёны нармалізуюцца: пераводзяцца ў ніжні рэгістр, а канечная кропка выдаляецца. Літаральныя IP-адрасы вяртаюцца без змен.

`Resolver::resolve_auto` даступны пры ўключанай магчымасці `tcp`. Ён спачатку праходзіць той самы шлях UDP, а пасля атрымання сцяга абразання аўтаматычна пераходзіць да TCP-запыту і запісвае поўны вынік у той самы кэш.

`connect_happy` таксама развязвае двухстэкавыя адрасы праз `Resolver::resolve_auto`, таму абразаны адказ UDP спачатку дапаўняецца запытам па TCP, а затым пачынаецца гонка ўсталявання злучэнняў.

`Resolver::new` выкарыстоўвае сістэмны гадзіннік і кэш па змаўчанні; `Resolver::with_cache` прымае ўласны кэш, што зручна для тэсціравання або сумеснага выкарыстання ўжо атрыманых вынікаў.

## Інтэрфейс кадавання і дэкадавання

`QType` прадстаўляе `A` або `AAAA`. `encode_query` стварае рэкурсіўны запыт у масіве выклікальніка памерам 512 байтаў і вяртае яго даўжыню; `decode_reply` правярае ідэнтыфікатар транзакцыі, біт адказу і сціснутыя паказальнікі, а затым здабывае сцяг абразання, мінімальны TTL і запісы адрасоў.

## Інтэрфейс канфігурацыі

`DnsCfg` захоўвае спіс сервераў імёнаў, табліцу хастоў, тайм-аўт адной спробы і колькасць раўндаў паўтору. Па змаўчанні тайм-аўт складае 250 мс, а паўторы выконваюцца ў два раўнды.

`parse_resolv_conf` і `parse_host_file` — чыстыя функцыі разбору тэксту, якія не звяртаюцца да файлавай сістэмы. `load_system_cfg` чытае файлы платформы і запаўняе канфігурацыю; пры адсутнасці файлаў захоўваюцца сервер на адрасе зваротнай петлі і пустая табліца хастоў.

## Інтэрфейс кэша

`DnsCache` захоўвае спісы адрасоў з выкарыстаннем `QueryKey` у якасці ключа. `insert` запісвае даныя з TTL у секундах, `get` счытвае іх і абнаўляе парадак LRU, а `evict_expired` неадкладна выдаляе пратэрмінаваныя запісы. Калі пры стварэнні кэша кантэкст ядра ўжо ўсталяваны, аўтаматычна рэгіструецца хук ачысткі з частатой 1 Гц.

## Інтэрфейс гонкі

`interleave_addr_li` стварае спіс мэтавых адрасоў, чаргуючы IPv6 і IPv4.

`race_resolve` паралельна развязвае адрасы двух сямействаў. Сямейства, якое адкажа першым, выкарыстоўваецца адразу, а другое атрымлівае 50 мс, каб яго дагнаць.

`race_connect` запускае спробы злучэння па адной праз зададзены інтэрвал; пасля вяртання першага паспяховага выніку астатнія задачы скасоўваюцца.

`connect_happy` даступны пры ўключанай магчымасці `tcp`. Ён аб’ядноўвае развязвання, чаргаванне адрасоў і гонку ўсталявання злучэнняў у адным выкліку і вяртае паток, які перамог, разам з адрасам супрацьлеглага боку.
