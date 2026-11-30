[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio-வின் DNS தீர்மான அடுக்கு. இது ஒற்றை_கர்ம ஒப்பீட்டு நிகழ்நேர இயக்கத்தில் இலக்கப் பெயர் வினவலை முழுமையாக நிறைவேற்றுகிறது; `getaddrinfo` போன்ற ஒத்திசைப்பு தடை அழைப்புகளை முனைத் தொகுப்பில் விடுவது இனி இல்லை. ஸாக்கெட்டுகள் [hio_net](https://docs.rs/hio_net)-லிருந்து, அனுப்பு/வாங்க இயக்கி ஒப்பந்தம் [hio_trait](https://docs.rs/hio_trait)-லிருந்து வந்தமைகிறது.

வினவல் தொலைவுகள் சரிசெய்யப்பட்ட ஸ்டாக் குவியலில் எழுதப்படுகின்றன; பதில்கள் அந்தத் தொலைவின் மீதே தீர்க்கப்படுகின்றன. தீர்மான விளைவுகள் TTL அடிப்படையில் உள்ளக சேமிப்பில் வைக்கப்படுகின்றன, ஒரே பெயருக்கான இணை வினவல்கள் ஒரே நிகரத் தொலைவை மட்டுமே அனுப்புகின்றன. இரட்டை_ஸ்டேக் இலக்கப் பெயர்கள் RFC 8305-இன் படி `A` மற்றும் `AAAA`-ஐ இணையாகத் தீர்க்கப்பட்டு, தொடர்மட்ட முகவரிப் பட்டியலால் இணைப்பு ஓட்டம் நிறைவேற்றப்படுகிறது.

## மைய வசதிகள்

- heap இணைப்பு இல்லா encode/decode: `encode_query` வினவலை 512 ஃபைட் ஸ்டாக் தொகுப்பில் எழுதுகிறது, `decode_reply` பதிலை அதே இடத்தில் வாசிக்கிறது. சுருக்குக் கீற்றுகள் கண்டிப்பாக பின்செலுத்துதல் மட்டுமே அனுமதிக்கப்படுகின்றன; செலுத்துதல் எண்ணிக்கை, இலக்கு எல்லை, பெயர் நீளம் ஆகியவற்றிற்கு மேல்வரம்புகள் உள்ளன. தீவிர சுற்றுக் கீற்று `PointerLoop` அல்லது `MalformedPkt`-ஐத் தரும்.
- கட்டப்பட்ட TTL சேமிப்பு: நிலையான மேல்வரம்பு கொண்ட இரு_இணை LRU, இடங்கள் காலித் தொடரிலிருந்து மீண்டும் பயன்படுத்தப்படுகின்றன, சேமிப்பு எல்லையை அடைந்த பிறகு வளையாது. ஒவ்வொரு குறிப்பிலும் தன்மை முடிவு நேரம் பதிவு செய்யப்படுகிறது; 1 Hz மீட்பு ஹூக் காலாவதியான குறிப்புகளை நீக்கும்.
- நிகர வினவல் இணைப்பு: ஒரே `(இலக்கப் பெயர், வகை)`-க்கான இணை வினவல்கள் ஒரே `Notify`-ஐப் பகிர்ந்து கொள்கின்றன, முதல் அழைப்பாளர் மட்டுமே நிகரத்தை அணுகுகிறார், மற்ற அழைப்பாளர்கள் விழித்தெழியல் பிறகு ஒரே விளைவை வாசிக்கிறார்கள். தலைவர் ரத்து செய்யப்பட்டால் சமயப்பிழை விளையும், பின்வரும் அழைப்பாளர்கள் என்றென்றும் தொங்கியிருக்காது.
- இரட்டை_ஸ்டேக் ஓட்டம்: முதலில் `AAAA` மற்றும் `A`-ஐ ஒரே நேரத்தில் வினவுகிறது, வெற்றி பெற்ற குடும்பம் உடனடியாகப் பயன்படுத்தப்படுகிறது; `A` முதலில் வெற்றி பெற்றால் மற்ற குடும்பத்திற்கு 50 மில்லிவினாடி இடைநீங்கல் நேரம் கிடைக்கிறது. ஒரு குடும்பம் தோல்வியடைந்தால் அல்லது காலியாக இருந்தால் மற்ற குடümபம் தனது வினவல் சமயப்பிழை வரை காத்திருக்கிறது, ஒற்றை குடும்பத் தோல்விக்காக முன்கூட்டியே துறக்காது. இணைப்பின் போது IPv6, IPv4 தொடர்மட்டமாக நிரப்பப்படுகிறது, 250 மில்லிவினாடி இடைவெளியில் முயற்சிகள் தொடங்கப்படுகின்றன. ஒரே நிகர முயற்சி தோல்வியடைந்தால் அடுத்த முகவரி உடனடியாகத் தொடங்கப்படுகிறது; முதல் வெற்றி இணைப்பு அனைத்து தோல்வி வேலைகளையும் ரத்து செய்து அவற்றின் ஸாக்கெட்டுகளை மீட்கிறது.
- UDP மற்றும் TCP இரண்டு பாதைகள்: சாதாரண பதில்கள் UDP வழியில் செல்கின்றன; `tcp` சக்தி இயக்கப்பட்டு இயக்கி `TcpDriver`-ஐக் குறித்திருந்தால், வெட்டுக் கொடையுடன் கூடிய பதில்கள் தானாக இரு_பைட் நீளமுன்இயக்கத்துடன் கூடிய TCP வினவலாக மாற்றப்படுகின்றன.
- கட்டமைப்பு அமைப்புகள்: `load_system_cfg` `/etc/resolv.conf` மற்றும் `/etc/hosts`-ஐப் படிக்கிறது. கோப்புகள் இல்லாதபோது `127.0.0.1:53` மற்றும் காலி இலக்கப் பெயர் அட்டவணைக்கு மீளப்படுகிறது; செப்பில் மற்றும் Miri சூழல்களில் நடத்தை ஒரே மாதிரியாக இருக்கும்.

## மோட்யூல் அமைப்பு

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` மற்றும் சுருக்குக் கீற்று பாதுகாப்பு.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` மற்றும் `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU இடத்தட்டம் மற்றும் நிகர வினவல் இணைப்பு.
- `src/resolver.rs`: `Resolver` — இலக்கப் பெயர் அட்டவணை, சேமிப்பு, UDP வினவல் மற்றும் TCP மீளாமை.
- `src/eyeball.rs`: முகவரி தொடர்மட்டம், இரட்டை_ஸ்டேக் தீர்மான ஓட்டம் மற்றும் இணைப்பு ஓட்டம்.
- `examples/dns_resolve.rs`: முழுமையான விளக்கமான தீர்மானம், முகவரி தொடர்மட்டம் மற்றும் ஓட்டம்.

## பயன்பாட்டு எடுத்துக்காட்டு

பின்வரும் முழுமையான இயக்கக்கூடிய எடுத்துக்காட்டு `examples/dns_resolve.rs`-க்கு சம்பந்தப்படுகிறது:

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

## தீர்மான இடைமுகம்

`Resolver::resolve` இலக்கப் பெயர் அட்டவணை, TTL சேமிப்பு, நிகர இணைப்பு, UDP வினவல் என்ற வரிசையில் மதிப்புகளைப் பெறுகிறது, கோரிய வகையின் முகவரிப் பட்டியலைத் திருப்பித் தரும். இலக்கப் பெயர்கள் சீராக சிறி எழுத்துக்களாக மாற்றப்பட்டு இறுதி புள்ளி நீக்கப்படுகிறது; IP எண்மதிப்புகள் நேரடியாகவே தங்களைத் திரும்பப்பெறும்.

`Resolver::resolve_auto` `tcp` சக்தி இயக்கப்பட்டிருந்தால் இயக்கத்தக்கது. இது முதலில் ஒரே UDP பாதைக்குச் செல்கிறது, வெட்டுக் கொடை ஏற்ற பிறகு தானாக TCP வினவலை மாற்றுகிறது, முழு விளைவையும் ஒரே சேமிப்பில் எழுதுகிறது.

`connect_happy` துல்லியமாக `Resolver::resolve_auto` வழியாக இரட்டை_ஸ்டேக் முகவர்களைத் தீர்க்கிறது, எனவே வெட்டப்பட்ட UDP பதில்கள் முதலில் TCP-யில் நிறைவு செய்யப்பட்டு பின்னர் இணைப்பு ஓட்டத்திற்குள் நுழைகின்றன.

`Resolver::new` கட்டமைப்பு கடிகாரம் மற்றும் தாமத சேமிப்பைப் பயன்படுத்துகிறது; `Resolver::with_cache` தனித்துவமான சேமிப்பை ஏற்கிறது, சோதனை அல்லது முன்பெச்சு விளைவுகளைப் பகிர்வதற்கு எளிமையானது.

## encode/decode இடைமுகம்

`QType` `A` அல்லது `AAAA`-வைக் குறிக்கிறது. `encode_query` அழைப்பாளரின் 512 ஃபைட் தொகுப்பில் ஒரு மறுபெறல் வினவலை எழுதி நீளத்தைத் திரும்பப்பெறும்; `decode_reply` வர்த்தக எண்ணை, பதில் கட்டையையும், சுருக்குக் கீற்றுகளையும் சரிசெய்து, வெட்டுக் கொடை, குறைந்தது TTL மற்றும் முகவரி பதிவுகளைப் பிரித்து எடுக்கும்.

## அமைப்பு இடைமுகம்

`DnsCfg` பெயர் சேவையகப் பட்டியலை, இலக்கப் பெயர் அட்டவணையை, ஒற்றை சமயப்பிழை மற்றும் மீள் இயக்க எண்ணை வைக்கிறது. தாமத சமயப்பிழை 250 மில்லிவினாடி, இரண்டு மீள் இயக்கங்கள்.

`parse_resolv_conf` மற்றும் `parse_host_file` தூய எழுத்துரு விவரகரணி அசைவிகள், கோப்புத் தொகுப்பை அணுகாது. `load_system_cfg` தளக் கோப்புகளைப் படித்து அமைப்பில் நிரப்புகிறது; கோப்புகள் இல்லாவிட்டால் loopback சேவையகம் மற்றும் காலி இலக்கப் பெயர் அட்டவணை காப்பிக்கப்படுகிறது.

## சேமிப்பு இடைமுகம்

`DnsCache` `QueryKey`-ஐ விளிம்பு ஆகி முகவரிப் பட்டியல்களை வைக்கிறது. `insert` வினாடி அளவு TTL-யில் எழுதுகிறது, `get` வாசித்து LRU வரிசையை புதுப்பிக்கிறது, `evict_expired` காலாவதியான குறிப்புகளை உடனடியாக நீக்குகிறது. சேமிப்பு உள்ளக இயக்கச் சூழலில் உருவாக்கப்பட்டால், 1 Hz மீட்பு ஹூக் தானாகப் பதிவு செய்யப்படும்.

## ஓட்டம் இடைமுகம்

`interleave_addr_li` IPv6, IPv4 தொடர்மட்டமாக இலக்கு முகவரிப் பட்டியலை உருவாக்குகிறது.

`race_resolve` இரண்டு குடும்ப முகவரிகளை இணையாகத் தீர்க்கிறது, முதலில் வந்த குடümபம் உடனடியாகப் பயன்படுத்தப்படுகிறது, மற்றது 50 மில்லிவினாடி இடைநீங்கல் நேரத்தைப் பெறும்.

`race_connect` தரப்பட்ட இடைவெளியில் ஒவ்வொரு இணைப்பு முயற்சியையும் தொடங்குகிறது, முதல் வெற்றி விளைய திரும்பிய பிறகு மீதமுள்ள வேலைகள் ரத்து செய்யப்படுகின்றன.

`connect_happy` `tcp` சக்தி இயக்கப்பட்டிருந்தால் இயக்கத்தக்கது; தீர்மானம், முகவரி தொடர்மட்டம் மற்றும் இணைப்பு ஓட்டத்தை ஒரே அழைப்பில் இணைத்து, வெற்றி பெற்ற ஓட்டத்தையும் நேர் முகவரியையும் திரும்பப்பெறும்.
