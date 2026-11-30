[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio DNS izpētes kārta. Tajā domēnu izpēte tiek veikta vienkodola asinhronajā izpildes vidē, vairs nenosūdot sinhronu bloķējošu izsaukumu `getaddrinfo` šķautņu pulkā. Sadales nāk no [hio_net](https://docs.rs/hio_net), sūtīšanas–saņemšanas vadītāja līgums no [hio_trait](https://docs.rs/hio_trait).

Izpētes ziņojums tiek rakstīts fiksētajā stosu buferī, atbildi izšifrē uz tā paša ziņojuma; izšifrēšanas rezultāti pēc TTL tiek kešoti kodolā, vienāda nosaukuma paralēlās izpētes nosūta tikai vienu tīkla ziņojumu. Dubultās kārtas domēni pēc RFC 8305 paralēli izpēta `A` un `AAAA`, pēc tam ar savītu adresu sarakstu sacenšas savienojuma izveidē.

## Galvenās īpašības

- Kodēšana un dekodēšana bez krājnes savienojuma: `encode_query` raksta jautājumu 512 baitu stosu masīvā, `decode_reply` lasa atbildi uz vietas. Saspiestie rādotāji ļauj tikai stingri atpakaļ uzlekt, uzlēcienu skaits, mērķa robeža un nosaukuma garums ir ierobežoti; ļaundabīgs cikliskais rādotājs dos `PointerLoop` vai `MalformedPkt`.
- Kompakts TTL kešs: fiksēta robeža dubultā virknes LRU, vietnes tiek atkārtoti izmantotas no brīvo saraksta, kešs pie robežas vairs neaug. Katrs ieraksts fiksē absolūto derīguma beigu brīdi, 1 Hz atgūšanas āķis notīra nokalpušus ierakstus.
- Paralēlās izpētes apvienošana: viena un tā paša `(domēns, tips)` paralēlās izpētes koplieto vienu `Notify`, tikai pirmais izsaukējs apstrādā tīklu, pārējie izsaukēji pēc modināšanas lasa to pašu rezultātu. Ja līderis tiek atcelts, tiek publicēts laika limita rezultāts, vēlākie izsaukēji netiek pastāvīgi piekauti.
- Dubultās kārtas sacensība: vispirms vienlaicīgi izpētīt `AAAA` un `A`, veiksmīgā ģimene nekavējoties tiek izmantota; ja `A` veiksmīga pirmais, otrai ģimenei ir 50 milisekunžu pieaugšanas laiks, viena ģimene kļūstot neizdevusies vai tukša, otra ģimene turpina gaidīt līdz sava izpētes laika limitam, neatsakoties agri pēc vienas ģimenes neizdošanās. Savienojuma izveidē adreses sakārtotas pēc IPv6, IPv4 mijīguma, mēģinājumi sāk ar 250 milisekunžu intervālu; vienīgā paralēlā mēģinājuma neizdošanās nekavējoties sākam nākamo adresi, pirmais veiksmīgais savienojums atceļ visus zaudējus un atgriež to sadales.
- UDP un TCP divi ceļi: parastās atbildes iet caur UDP; iekļaujot `tcp` funkciju un vadītājam ieviešot `TcpDriver`, atbildes ar apgriešanas karogu automātiski tiek pārvērstas divu baitu garuma prefiksa TCP izpētē.
- Sistēmas konfigurācija: `load_system_cfg` lasa `/etc/resolv.conf` un `/etc/hosts`. Fails trūkot, izmanto `127.0.0.1:53` un tukšu saimnieku tabulu, smiltkastē un Miri vidē uzvedība paliek identiska.

## Moduļu struktūra

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` un saspiesto rādotāju aizsardzība.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` un `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU vietņu tabula un paralēlās izpētes apvienošana.
- `src/resolver.rs`: `Resolver`, atbildīgs par saimnieku tabulu, kešu, UDP izpētēm un TCP rezerves ceļu.
- `src/eyeball.rs`: adreses savijšana, dubultās kārtas izpētes sacensība un savienojuma izveides sacensība.
- `examples/dns_resolve.rs`: pilns demonstrācijas paraugs izpētei, adreses savijšanai un sacensībai.

## Izmantošanas piemēri

Šeit ir pilns izpildāms piemērs, kas atbilst `examples/dns_resolve.rs`:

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

## Izpētes interfeiss

`Resolver::resolve` pa saimnieku tabulas, TTL keša, paralēlās apvienošanas, UDP izpētes secību ņem vērtības, atgriež pieprasītā tipa adresu sarakstu. Domēni tiek vienoti pārvērsti mazākos burtos un noņemts pēdējais punkts; IP literāli atgriež pašus.

`Resolver::resolve_auto` ir pieejams, iekļaujot `tcp` funkciju. Tas vispirms iet pa to pašu UDP ceļu, saņemot apgriešanas karogu automātiski pārslēdzas uz TCP izpēti un raksta pilnu rezultātu tajā pašā kešā.

`connect_happy` arī caur `Resolver::resolve_auto` izpēta dubultās kārtas adreses, tāpēc apgrieztās UDP atbildes vispirms papildina ar TCP, pēc tam ienāk savienojuma izveides sacensībā.

`Resolver::new` izmanto sistēmas pulksteni un noklusējuma kešu; `Resolver::with_cache` pieņem pielāgotu kešu, ērtai testēšanai vai esošo rezultātu koplietošanai.

## Kodēšanas un dekodēšanas interfeiss

`QType` apzīmē `A` vai `AAAA`. `encode_query` raksta rekurso izpēti izsaukēja 512 baitu masīvā un atgriež garumu; `decode_reply` pārbauda darījuma numuru, atbilžu bitus un saspiestos rādotājus, izvelk apgriešanas karogu, minimālo TTL un adrešu ierakstus.

## Konfigurācijas interfeiss

`DnsCfg` saglabā vārdu serveru sarakstu, saimnieku tabulu, viena mēģinājuma laika limitu un atkārtošanos kārta. Noklusējuma laika limits 250 milisekundes, divas atkārtošanos kārta.

`parse_resolv_conf` un `parse_host_file` ir tīri teksta analizēšanas funkcijas, kas nenokļūst failu sistēmā. `load_system_cfg` lasa platformas failus un aizpilda konfigurāciju; faili neesot, saglabājas atgriezeniskā serveris un tukša saimnieku tabula.

## Keša interfeiss

`DnsCache` ar `QueryKey` kā atslēgu saglabā adresu sarakstus. `insert` raksta ar sekundēm mērītu TTL, `get` lasa un atjauno LRU secību, `evict_expired` nekavējoties notīra nokalpušus ierakstus. Kešu izveidojot, ja jau ir ienākt kodola kontekstā, automātiski tiek reģistrēts 1 Hz atgūšanas āķis.

## Sacensību interfeiss

`interleave_addr_li` pēc IPv6, IPv4 mijīguma ģenerē mērķa adresu sarakstu.

`race_resolve` paralēli izpēta divu ģimeņu adreses, pirmo nonākušā ģimene nekavējoties tiek izmantota, otrā ģimene saņem 50 milisekunžu pieaugšanas laiku.

`race_connect` ar dotu intervālu secīgi sāk savienojuma mēģinājumus, pēc pirmā veiksmīgā rezultāta atgriešanas atceļ pārējos uzdevumus.

`connect_happy` ir pieejams, iekļaujot `tcp` funkciju, apvieno izpēti, adreses savijšanu un savienojuma izveides sacensību vienā izsaukumā, atgriež uzvarētās plūsmas un pretīnīga galam adreses.
