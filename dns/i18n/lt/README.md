[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio DNS sprendimo sluoksnis. Jis vieno branduolio asinchroniniame vykdykle atlieka domeno pavadinimo užklausas, nebeatmeta tokių sinkroninių blokuojamų kvietimų kaip `getaddrinfo` į gijų poolą. Lizdus teikia [hio_net](https://docs.rs/hio_net), siuntimo ir gavimo variklio sąrąša – iš [hio_trait](https://docs.rs/hio_trait).

Užklausų paketai rašomi į fiksuotą stack'e esantį buferį, atsakymas skaičiuojamas tame pačiame pakete; sprendimo rezultatai pagal TTL talpinami branduolio viduje, to paties pavadinimo lygiagretūs užklausos tinklo paketą siunčia tik vieną kartą. Dvigubo stiklo domenas pagal RFC 8305 išsprendžiamas `A` ir `AAAA` lygiagrečiai, toliau persipynusiu adresų sąrašo vykdomas varžybinis ryšio įkūrimas.

## Pagrindinės savybės

- Kodavimo ir dekodingo be dinaminės atminties prijungimo: `encode_query` klausimą įrašo į 512 baitų stack'e esantį masyvą, `decode_reply` atsakymą skaito vietoje. Suspaustas nuorodos leidžiamos tik griežtai atgal; šuolių skaičius, tikslas ir pavadinimo ilgis turi apribojimus, piktybiškos cikliškos nuorodos grąžina `PointerLoop` arba `MalformedPkt`.
- Kompaktiška TTL talpykla: fiksuoto viršutinio apribojimo dvigubos grandinės LRU, pozicijos perima iš laisvų elementų grandinės, pasiekus talpyklos ribą ji nebedidėja. Kiekvienas įrašas fiksuoja absoliutų pasibaigimo laiką, 1 Hz atkūrimo kabliukas išvalo pasenusius įrašus.
- Lėtesnių užklausų konsolidavimas: to paties `(domenas, tipas)` lygiagretūs užklausos dalijasi vienu `Notify`, tik pirmasis kvietimo atlikėjas kreipiasi į tinklą, kiti, išbudinti, perskaito tą patį rezultatą. Kai lyderis atšaukiamas, taip pat paskelbiamas baigto laiko rezultatas, vėlesnieji nebus amžinai pakabinti.
- Dvigubo stiklo varžyba: pirmiausia vienu metu užklaustomi `AAAA` ir `A`, sėkminga šeima naudojama iškart; jei `A` sėkminga anksčiau, kita šeima gauna 50 milisekundžių persekiojimo laiką, vienos šeimos nepaklūdimumas ar tuštumas leidžia kitai laukti iki savo užklausos laiko baigimo – vienos šeimos nepaklūdimumas neatmeta anksčiau. Ryšio įkūrimo metu adresai išdėstomi persipynusiu IPv6, IPv4 tvarkymu, bandymai paleidžiami 250 milisekundžių intervalais; vienintelis lėtas bandymas nepaklūdimas, iškart paleidžiamas kitas adresas, pirmas sėkmingas ryšys atšaukia visus pralaimėjimus ir atkovoja jų lizdus.
- Dvi kelios – UDP ir TCP: paprasti atsakai eina UDP; įjungus `tcp` savybę ir varikliui įgyvendinant `TcpDriver`, nukirpimo ženklo turintys atsakai automatiškai perjungiami į TCP užklausą su dviejų baitų ilgio prefiksu.
- Sistemos konfigūracija: `load_system_cfg` skaityja `/etc/resolv.conf` ir `/etc/hosts`. Failo nebuvimo atveju grįžtama į `127.0.0.1:53` ir tuščią namų lentelę; sandboxe ir Miri aplinkose elgsena išlieka nuosekli.

## Modulių struktūra

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` ir suspaustų nuorodų apsauga.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` ir `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU pozicijų lentelė ir lėtesnių užklausų konsolidavimas.
- `src/resolver.rs`: `Resolver`, atsakingas už namų lentelę, talpyklą, UDP užklausas ir TCP atsargos kelią.
- `src/eyeball.rs`: adresų persipynimas, dvigubo stiklo sprendimo varžyba ir ryšio varžyba.
- `examples/dns_resolve.rs`: pilnas demonstracinis sprendimo, adresų persipynimo ir varžybos pavyzdys.

## Naudojimo pavyzdžiai

Toliau pateikiamas pilnas paleidžiamas pavyzdys atitinka `examples/dns_resolve.rs`:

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

## Sprendimo sąsaja

`Resolver::resolve` pagal namų lentelę, TTL talpyklą, lėtesnių konsolidavimą ir UDP užklausą seką vertes, grąžina prašomo tipo adresų sąrašą. Domeno pavadinimas suvienodinamas žemutiniu regištu ir atimama paskutinė taška; IP literalas grąžinamas pats.

`Resolver::resolve_auto` naudojamas, kai įjungta `tcp` savybė. Ji pirmiausia eina tuo pačiu UDP keliu, gavusi nukirpimo ženklą automatiškai pereina prie TCP užklausos ir pilną rezultatą įrašo į tą pačią talpyklą.

`connect_happy` taip pat per `Resolver::resolve_auto` išsprendžia dvigubo stiklo adresus, todėl nukirpimas UDP atsakymas pirmiausia papildomas TCP keliu, tada pereina prie ryšio varžybos.

`Resolver::new` naudoja sistemos laikrodį ir numatytąją talpyklą; `Resolver::with_cache` priima pritaikytą talpyklą, palengvina testavimą ar dalijamąsi jau turimais rezultatais.

## Kodavimo ir dekodingo sąsaja

`QType` reiškia `A` arba `AAAA`. `encode_query` kvietėjo 512 baitų masyve užrašo rekursyvų užklausą ir grąžina ilgį; `decode_reply` patikrina transakcijos numerį, atsakymo bitą ir suspaustas nuorodas, išgauna nukirpimo ženklą, minimalų TTL ir adresų įrašus.

## Konfigūracijos sąsaja

`DnsCfg` saugo DNS serverių sąrašą, namų lentelę, vienkartinį laiko limitą ir pakartojimų ratų skaičių. Numatytasis laiko limitas 250 milisekundžių, du pakartojimo ratų.

`parse_resolv_conf` ir `parse_host_file` yra gryni teksto skaičiavimo funkcijos, nenaudoja failų sistemos. `load_system_cfg` skaityja platformos failus ir užpildo konfigūraciją; failo nebuvimo atveju išlaikomas ciklinis serveris ir tuščia namų lentelė.

## Talpyklos sąsaja

`DnsCache` su `QueryKey` raktu saugo adresų sąrašus. `insert` rašo pagal sekundžių TTL, `get` skaityja ir atnaujina LRU tvarką, `evict_expired` iškart valo pasenusius įrašus. Talpyklos sukūrimo metu, jei jau esamame branduolio kontekste, automatiškai registruojamas 1 Hz atkūrimo kabliukas.

## Varžybos sąsaja

`interleave_addr_li` pagal IPv6, IPv4 persipynusiu būdu generuoja tikslų adresų sąrašą.

`race_resolve` išsprendžia dvių šeimų adresus lygiagrečiai, ankstesnė šeima naudojama iškart, kita gauna 50 milisekundžių persekiojimo laiką.

`race_connect` pagal duotą intervalą vienas po kito paleidžia ryšio bandymus, pirmam sėkmingam rezultatui grąžintam atšaukiami kiti uždaviniai.

`connect_happy` naudojamas įjungus `tcp` savybę, jungia sprendimą, adresų persipynimą ir ryšio varžybą į vieną kvietimą, grąžina laimėtojo srautą ir priešingos pusės adresą.
