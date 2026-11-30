[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio-ren DNS ireser-geruza. Nukleo bakarreko asinkrono exekuzio-unean burutzen ditu izen-domeinuen kontsultak, eta ez du `getaddrinfo` bezalako deialdi sinkrono blokeatzaileak hileta-piletara pasatzen. Socketak [hio_net](https://docs.rs/hio_net)-tik datoz, eta bidatu-jaso gidariaren hitzarmena [hio_trait](https://docs.rs/hio_trait)-tik.

Kontsulta-mesuak stack-eko atzizki finkoan idazten dira, eta erantzuna mesu berean aztertzen da; azterketa-emaitzak TTLren arabera nukleo barruan kaxean gordetzen dira, eta izen bereko kontsulta paraleloek sare-mezu bakarra bidaltzen dute. Bi-stack domeinuak RFC 8305 arren arabera `A` eta `AAAA` paraleloki aztertzen dira, eta gero, txertakailu helbide-zerrendarekin lasterketan konektatzen da.

## Ezaugarri nagusiak

- Pilarekin loturik gabeko kodeketa-deskodeketa: `encode_query`-k galderea 512 byte-ko stack-matrizean idazten du, eta `decode_reply`-k erantzuna in-situ irakurten du. Pointer ukituak aurrerako salto zorrotzak soilik baimentzen ditu; salto kopurua, helburu-mugak eta izen-luzera guztiak goi-muga batekin datoz, eta pointer ziklo maltzurak `PointerLoop` edo `MalformedPkt` sortzen du.
- TTL kaxe trinkoa: goi-muga finkoko LRU bikoitz-katekoa, slotak kate librean berretzen dira, eta kaxea mugan iristean ez da handitzen. Erregistro bakoitzak azken-data absolutua erregistratzen du, eta 1 Hz berreskuramendu hook-ek kadututa dauden erregistroak garbikitzen ditu.
- Bidean dauden kontsulten batzea: `(domeinua, mota)` bereko kontsulta paraleloek `Notify` bat partekatzen dute; lehen deitzaileak soilik sarbidea du sarea, eta gainerako deitzaileek, piztuta, emaitza bera irakurten dute. Lidera bertan behera utzita bada, ordu-muga emaitza ere argitaratzen da, eta gertukoek ez dute betiko geldirik egongo.
- Bi-stack lasterketa: lehenik `AAAA` eta `A` aldi berean kontsultatzen dira, eta arrakastatsua den helbide-familia berehala erabiltzen da; `A` lehen gaineratzen badu, besteari 50 milisegundoko harreratze-aldia eman zaio. Familia bat huts egiten badu edo hutsa bada, bestea bere kontsultaren ordu-muga arte itxaroten jarraitzen du; ez da familia bakar bateko porrotarengatik lehenasunez utziko. Konektatzean, IPv6 eta IPv4 txertailuz ordenatzen dira, eta 250 milisegundoko tartean saiakera abiarazten dira. Bidean dagoen saiakera bakarrak huts egiten badu, hurrengo helbidea berehala abiarazten da; lehen konektu arrakastatsuek porrotxoak den akil guztiak bertan behera utziko ditu eta haien socketak berreskuratuko ditu.
- UDP eta TCP bideak bi: erantzun arruntek UDP bidea erabiltzen dute; `tcp` ezaugarria gaituta eta gidariak `TcpDriver` inplementatzen badu, trunkeatze sinalea duten erantzunek automatikoki bi byte-ko luze-ohikoarekin TCP kontsultara bihurtzen dira.
- Sistemaren konfigurazioa: `load_system_cfg`-k `/etc/resolv.conf` eta `/etc/hosts` irakurten ditu. Fitxategiak ez badiraude, `127.0.0.1:53` eta huts ostalari-taulan oinarrituko da; sandbox eta Miri inguruneetan portaera berdina izango da.

## Moduluen egitura

- `src/codec.rs`:`QType`, `encode_query`, `decode_reply`, `DnsReply` eta pointer ukituen babesa.
- `src/conf.rs`:`DnsCfg`, `parse_resolv_conf`, `parse_host_file` eta `load_system_cfg`.
- `src/cache.rs`:`DnsCache`, `QueryKey`, LRU slot-taula eta bidean dauden kontsulten batzea.
- `src/resolver.rs`:`Resolver`; ostalari-taula, kaxea, UDP kontsulta eta TCP ordezkoa kudeatzen dituena.
- `src/eyeball.rs`:helbideen txertaketa, bi-stack ireser lasterketa eta konektu lasterketa.
- `examples/dns_resolve.rs`:iresera, helbideen txertaketa eta lasterketa erakustaldi osoa.

## Erabilera adibidea

Hurrengo adibide exekutzain osoa `examples/dns_resolve.rs`-i dagokio:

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

## Ireser interfazea

`Resolver::resolve`-k ostalari-taula, TTL kaxea, bidean dauden kontsulten batzea eta UDP kontsultaren ordenan balioa eskuratzen du, eta eskatutako motako helbide-zerrenda itzultzen du. Domeinuak letra txikietara bihurtzen dira eta azken puntua kentzen da; IP literalak bere buru berdin itzultzen du.

`Resolver::resolve_auto`-k `tcp` ezaugarria gaituta erabilgarri dago. Lehen, UDP bide berean doan, trunkeatze sinalea jasotzean automatikoki TCP kontsultara aldatzen du, eta emaitza osotsua kaxe berean gordetzen du.

`connect_happy`-k berdin `Resolver::resolve_auto` bidez bi-stack helbideak aztertzen ditu; beraz, trunkeatutako UDP erantzunek lehen TCP bidea osatzen dute, eta gero konektu lasterketan sartzen dira.

`Resolver::new`-k sistemaren ordu-erlojua eta kaxe lehenetsia erabiltzen ditu; `Resolver::with_cache`-k kaxe pertsonalizatuak onartzen ditu, testak egiteko edo emaitza daudenak partekatzeko erraz.

## Kodeketa-deskodeketa interfazea

`QType`-k `A` edo `AAAA` adierazten du. `encode_query`-k deitzailearen 512 byte-ko matrizean kontsulta erradikoa bat idazten du eta luzera itzultzen du; `decode_reply`-k transakzio-zenbakia, erantzun bitak eta pointer ukituak egiaztatzen ditu, trunkeatze sinalea, TTL minimoa eta helbide-erregistroak ateratzen ditu.

## Konfigurazio interfazea

`DnsCfg`-k izen-zerbitzarien zerrenda, ostalari-taula, ordu-muga bakana eta saiakera-itzulera kopurua gordetzen ditu. Lehenetsitako ordu-muga 250 milisegundokoa da, bi saiakera-itzulerarekin.

`parse_resolv_conf` eta `parse_host_file` testu zurrun azterketa funtzioak dira, ez dute fitxategi-sistema kutsatzen. `load_system_cfg`-k plataforma-fitxategiak irakurtzen ditu eta konfigurazioan betetzen; fitxategiak ez badiraude, buikle zerbitzaria eta ostalari-taula hutsa gordetzen dira.

## Kaxe interfazea

`DnsCache`-k `QueryKey` giltzarrek helbide-zerrendak gordetzen ditu. `insert`-ek segundoko TTLren arabera idazten du, `get`-k irakurten eta LRU ordena berriztaten du, eta `evict_expired`-k kadututa dauden erregistroak berehala garbitzen ditu. Kaxea sortzean nukleo testuingurua sartuta badago, 1 Hz berreskuramendu hook-a automatikoki erregistratuko da.

## Lasterketa interfazea

`interleave_addr_li`-k IPv6, IPv4 txertailuz helbide-zerrenda sortzen du.

`race_resolve`-k bi helbide-familia paraleloki aztertzen ditu; lehen iristen dena berehala erabiltzen da, eta bestea 50 milisegundoko harreratze-aldia jasotzen du.

`race_connect`-k emandako tartean, bat-bat konektu saioak abiarazten ditu; lehen emaitza arrakastatsua itzultzean, gainerako lanak bertan behera uzten ditu.

`connect_happy`-k `tcp` ezaugarria gaituta erabilgarri dago; iresera, helbideen txertaketa eta konektu lasterketa deialdi bakarrean konbinatzen ditu, eta irabazlearen fluxua eta aurkako helbidea itzultzen ditu.
