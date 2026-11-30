[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio യുടെ DNS വിശ്ലേഷണ പാളി. ഏക-കോർ ആസിങ്ക്രണസ് റൺടൈമിൽ ഡൊമെയ്ൻ റിക്കവാസ്റ്റുകൾ പൂർത്തിയായേടത്തിൽ, `getaddrinfo` പോലുള്ള സിൻക്രണസ് ബ്ലോക്കിംഗ് കോളുകൾ ഇനി ത്രെഡ് പൂളിലേക്ക് കൈമാറുന്നില്ല. സോക്കറ്റുകൾ [hio_net](https://docs.rs/hio_net) നിന്ന്; അയയ്ക്കൽ-പിറക്കൽ ഡ്രൈവർ കരാർ [hio_trait](https://docs.rs/hio_trait) നിന്ന്.

ക്വറി പാക്കറ്റുകൾ നിശ്ചിത സ്റ്റാക്ക് ബഫറിൽ എഴുതി; മറുപടി ആ പാക്കറ്റിൽ തന്നെ പാർസുചെയ്യുന്നു. ഫലങ്ങൾ TTL അടിസ്ഥാനത്തിൽ കോർ-കെഷിൽ സേവിക്കുന്നു; ഒരേ ഡൊമെയ്ൻ പേരിന്റെ സമാന്തര റിക്കവാസ്റ്റുകൾക്ക് ഒരു നെറ്റ്വർക്ക് പാക്കറ്റ് മാത്രം അയക്കുന്നു. ഡുവൽ-സ്റ്റാക്ക് ഡൊമെയ്നുകൾ RFC 8305 പ്രകാരം `A` യും `AAAA` യും സമാന്തരമായി പരിഹരിച്ച്, ഇന്റർലീവ് ചെയ്ത അഡ്രസ്സ് ലിസ്റ്റ് ഉപയോഗിച്ച് കോൺഷൻ റേസിംഗ് നടത്തുന്നു.

## പ്രധാന സ്വഭാവങ്ങൾ

- ഹെപ്-അലകെടാക്കുന്ന കോഡിംഗ്/ഡികോഡിംഗ്: `encode_query` റിക്കവാസ്റ്റ് 512 ബൈറ്റ് സ്റ്റാക്ക് അറേയിൽ എഴുതി; `decode_reply` മറുപടി ഇതേ സ്ഥാനത്ത് വായിക്കുന്നു. കോംപ്രസ്ഡ് പോയ്ന്ററുകൾക്ക് കർശമായി പിന്നോട്ടുള്ള ജംപ്‌കൾ മാത്രമേ അനുവദിക്കൂ; ജംപ് എണ്ണം, ലക്ഷ്യ സീമ, പേര് നീളം എന്നിവയ്ക്ക് മേലക്കൊള്ളമുണ്ട്; മോശാ ലൂപ്പ് പോയ്ന്ററുകൾ `PointerLoop` അല്ലെങ്കിൽ `MalformedPkt` നൽകും.
- കംപാക്ട് TTL കെഷ്: നിശ്ചിത മേലക്കൊള്ളമുള്ള ഡുവൽ-ലിങ്ക് LRU; സ്ലോട്ടുകൾ ഫ്രീ ലിസ്റ്റ് നിന്ന് പുനരുപയോഗിക്കുന്നു; കെഷ് പരിധി കടന്നാൽ വളരുന്നില്ല. ഓരോ എൻട്രിയും നിർദ്ദിഷ്ട എക്സ്പയർ മേഖല രേഖപ്പെടുത്തുന്നു; 1 Hz റികലിംഗ് ഹൂക്ക് എക്സ്പയർഡ് എൻട്രികൾ ഉൾക്കൊള്ളും.
- ഇൻ-ഫ്ലൈറ്റ് ക്വറി മർജിംഗ്: ഒരേ `(ഡൊമെയ്ൻ, ടൈപ്പ്)` യുടെ സമാന്തര റിക്കവാസ്റ്റുകൾ ഒരു `Notify` പങ്കിടുന്നു; ആദ്യത്തെ വിളിക്കുന്നവർ മാത്രമേ നെറ്റ്വർക്കിലേക്ക് പോകൂ, ബാക്കികൾ വെക്കണുപിന്നെ സമാന ഫലം വായിക്കുന്നു. ലീഡർ റദ്ദാക്കിയാൽ ടൈംഔട്ട് ഫലം പ്രസിദ്ധീകരിക്കും; വൈകി എത്തുന്നവർ എന്നും തടഞ്ഞുനിൽക്കില്ല.
- ഡുവൽ-സ്റ്റാക്ക് റേസിംഗ്: ആദ്യം `AAAA` യും `A` യും ഒരേസമയം ചോദിക്കുന്നു; വിജയിച്ച ഗ്രൂപ്പ് ഉടനെ ഉപയോഗിക്കുന്നു. `A` ആദ്യം വിജയിച്ചാൽ മറ്റേ ഗ്രൂപ്പിന് 50 മില്ലിസെക്കൻഡ് കടത്തിവിടൽ സമയം; ഒരു ഗ്രൂപ്പ് പരാജയപ്പെട്ടാലോ ശൂന്യമാണോ എന്നാൽ മറ്റേ ഗ്രൂപ്പ് സ്വന്തം ടൈംഔട്ട് വരെ തുടർന്നുപോകും, ഒരു ഗ്രൂപ്പിന്റെ പരാജയം കാരണം മുൻകൂട്ടി തുടങ്ങില്ല. കോൺഷൻ സമയത്ത് IPv6, IPv4 മാറ്റിമറിച്ചു ക്രമപ്പെടുത്തി, 250 മില്ലിസെക്കൻഡ് ഇടവിടത്തിൽ ശ്രമങ്ങൾ ആരംഭിക്കുന്നു; ഏക ഇൻ-ഫ്ലൈറ്റ് ശ്രമം പരാജയപ്പെട്ടാൽ ഉടൻ അടുത്ത അഡ്രസ്സ് ആരംഭിക്കുന്നു; ആദ്യത്തെ വിജയകരമായ കണക്ഷൻ മറ്റുള്ള ശേഷിക്കുന്ന ടാസ്കുകൾ റദ്ദാക്കി അവയുടെ സോക്കറ്റുകൾ പിടിച്ചെടുക്കും.
- UDP, TCP എന്നിരുവഴികൾ: സാധാരണ മറുപടികൾ UDP വഴി; `tcp` ഫീച്ചർ ഓൺ ആയി ഡ്രൈവർ `TcpDriver` ഇപ്പ്ലിമെന്റ് ചെയ്താൽ, ട്രഞ്ചേറ്റ് ഫ്ലാഗ് ഉള്ള മറുപടികൾ സ്വയം 2-ബൈറ്റ് ലെങ്ത് പ്രിഫിക്സുള്ള TCP ക്വറിയായി മാറുന്നു.
- സിസ്റ്റം കോൺഫിഗ്: `load_system_cfg` `/etc/resolv.conf` ഉം `/etc/hosts` ഉം വായിക്കുന്നു. ഫയൽ ഇല്ലെങ്കിൽ `127.0.0.1:53` ഉം ഖാലി ഹോസ്റ്റ് ടെബിളും ഉപയോഗിക്കുന്നു; സാൻഡ്ബോക്സും Miri ഏന്വയുമോടെ പെരുമാറ്റം ഒരേപോലെ ആയിരിക്കും.

## മോഡുൾ ഘടന

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` എന്നിവയും കോംപ്രസ്ഡ് പോയ്ന്റർ പ്രതിരോധവും.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` എന്നിവയും `load_system_cfg` ഉം.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU സ്ലോട്ട് ടെബിളും ഇൻ-ഫ്ലൈറ്റ് ക്വറി മർജിംഗും.
- `src/resolver.rs`: `Resolver` — ഹോസ്റ്റ് ടെബിൾ, കെഷ്, UDP ക്വറികൾ, TCP ഫാൾബാക്ക് എന്നിവയുടെ ചുമതല.
- `src/eyeball.rs`: അഡ്രസ്സ് ഇന്റർലീവിംഗ്, ഡുവൽ-സ്റ്റാക്ക് റിസോളുഷൻ റേസിംഗ്, കോൺഷൻ റേസിംഗ്.
- `examples/dns_resolve.rs`: റിസോളുഷൻ, അഡ്രസ്സ് ഇന്റർലീവിംഗ്, റേസിംഗ് എന്നിവയുടെ പൂർണ്ണ പ്രാക്ടിക്കൽ.

## ഉപയോഗ ഉദാഹരണങ്ങൾ

താഴെ പറയുന്ന പൂർണ്ണമായി പ്രവർത്തിക്കുന്ന ഉദാഹരണം `examples/dns_resolve.rs` ന്റെ സമാനമാണ്:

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

## റിസോളുഷൻ ഇന്റർഫേസ്

`Resolver::resolve` ഹോസ്റ്റ് ടെബിൾ, TTL കെഷ്, ഇൻ-ഫ്ലൈറ്റ് മർജിംഗ്, UDP ക്വറി എന്ന ക്രമത്തിൽ മൂല്യം നൽകുന്നു; ചോദിച്ച ടൈപ്പിന്റെ അഡ്രസ്സ് ലിസ്റ്റ് തിരികെ നൽകുന്നു. ഡൊമെയ്ൻ പേരുകൾ എല്ലാം ലോ-കേസിലേക്ക് മാറ്റി അവസാന പോയിന്റ് നീക്കം ചെയ്യുന്നു; IP ലിറ്ററൽ തന്നെ തിരികെ നൽകുന്നു.

`Resolver::resolve_auto` `tcp` ഫീച്ചർ ഓൺ ആയിരിക്കുമ്പോൾ ലഭ്യമാണ്. ആദ്യം അതേ UDP പാത തുടങ്ങി, ട്രഞ്ചേറ്റ് ഫ്ലാഗ് കിട്ടിയ ശേഷം സ്വയം TCP ക്വറിയായി മാറുന്നു; പൂർണ്ണ ഫലം അതേ കെഷിൽ എഴുതുന്നു.

`connect_happy` കൂടി `Resolver::resolve_auto` വഴി ഡുവൽ-സ്റ്റാക്ക് അഡ്രസസ് പരിഹരിക്കുന്നു; അതിനാൽ ട്രഞ്ചേറ്റ് UDP മറുപടി ആദ്യം TCP വഴി പൂർത്തിയായി ശേഷം കോൺഷൻ റേസിംഗിലേക്ക് പ്രവേശിക്കുന്നു.

`Resolver::new` സിസ്റ്റം ക്ലോക്കും ഡീഫോൾട്ട് കെഷും ഉപയോഗിക്കുന്നു; `Resolver::with_cache` കസ്റ്റം കെഷ് കൈമാറാൻ അനുവദിക്കുന്നു — ടെസ്റ്റിംഗ് അല്ലെങ്കിൽ നിലവിലെ ഫലങ്ങൾ പങ്കിടാൻ.

## കോഡിംഗ്/ഡികോഡിംഗ് ഇന്റർഫേസ്

`QType` `A` അല്ലെങ്കിൽ `AAAA` സൂചിപ്പിക്കുന്നു. `encode_query` വിളിക്കുന്നവരുടെ 512 ബൈറ്റ് അറേയിൽ റിക്കർസീവ് ക്വറി എഴുതി ലെങ്ത് തിരികെ നൽകുന്നു; `decode_reply` ട്രാൻസാക്ഷൻ ഐഡി, റെസ്പോൺസ് ബിറ്റ്, കോംപ്രസ്ഡ് പോയ്ന്ററുകൾ പരിശോധിച്ച്, ട്രഞ്ചേറ്റ് ഫ്ലാഗ്, മിനിമൽ TTL, അഡ്രസ്സ് റിക്കോർഡുകൾ വലിച്ചെടുക്കുന്നു.

## കോൺഫിഗ് ഇന്റർഫേസ്

`DnsCfg` നെയിം സെർവർ ലിസ്റ്റ്, ഹോസ്റ്റ് ടെബിൾ, സിംഗിൾ ടൈംഔട്ട്, റീട്രൈ വളണ്ടുകൾ എന്നിവ സേവിക്കുന്നു. ഡീഫോൾട്ട് ടൈംഔട്ട് 250 മില്ലിസെക്കൻഡ്; രണ്ട് റീട്രൈ വളണ്ട്.

`parse_resolv_conf` ഉം `parse_host_file` ഉം പ്യൂർ ടെക്സ്റ്റ് പാർസിംഗ് ഫംഗ്ഷനുകളാണ് — ഫയൽ സിസ്റ്റം ആക്സസ് ചെയ്്യുന്നില്ല. `load_system_cfg` പ്ലാറ്റ്ഫോം ഫയലുകൾ വായിച്ച് കോൺഫിഗ് നിറയ്ക്കുന്നു; ഫയൽ ഇല്ലെങ്കിൽ ലൂപ്പ്ബാക്ക് സെർവറും ഖാലി ഹോസ്റ്റ് ടെബിളും നിലനിർത്തുന്നു.

## കെഷ് ഇന്റർഫേസ്

`DnsCache` `QueryKey` കീ ആയി അഡ്രസ്സ് ലിസ്റ്റുകൾ സേവിക്കുന്നു. `insert` സെക്കൻഡ്-ലെവൽ TTL ഉപയോഗിച്ച് എഴുതുന്നു; `get` വായിച്ച് LRU ക്രമം അപ്ഡേറ്റ് ചെയ്യുന്നു; `evict_expired` ഉടൻ എക്സ്പയർഡ് എൻട്രികൾ ഇല്ലാതാക്കുന്നു. കെഷ് സൃഷ്ടിക്കുമ്പോൾ കോർ കോൺടക്സ്ടിൽ തിരികെയാണെങ്കിൽ, 1 Hz റികലിംഗ് ഹൂക്ക് സ്വയം റിജിസ്റ്റർ ചെയ്യപ്പെടും.

## റേസിംഗ് ഇന്റർഫേസ്

`interleave_addr_li` IPv6, IPv4 മാറ്റിമറിച്ചിച്ച് ലക്ഷ്യ അഡ്രസ്സ് ലിസ്റ്റ് ഉണ്ടാക്കുന്നു.

`race_resolve` രണ്ട് അഡ്രസ്സ് ഗ്രൂപ്പുകളും സമാന്തരമായി പരിഹരിക്കുന്നു; ആദ്യം എത്തിയ ഗ്രൂപ്പ് ഉടനെ ഉപയോഗിക്കുന്നു; മറ്റേ ഗ്രൂപ്പിന് 50 മില്ലിസെക്കൻഡ് കടത്തിവിടൽ സമയം.

`race_connect` നിശ്ചിത ഇടവിടത്തിൽ കോൺഷൻ ശ്രമങ്ങൾ ഒട്ടും തുടങ്ങുന്നു; ആദ്യത്തെ വിജയകരമായ ഫലം തിരികെ വന്ന ശേഷം മറ്റ് ടാസ്കുകൾ റദ്ദാക്കുന്നു.

`connect_happy` `tcp` ഫീച്ചർ ഓൺ ആയിരിക്കുമ്പോൾ ലഭ്യമാണ്; റിസോളുഷൻ, അഡ്രസ്സ് ഇന്റർലീവിംഗ്, കോൺഷൻ റേസിംഗ് എന്നിവ ഒരേ വിളിയിൽ തുടങ്ങി, വിജയിച്ച സ്റ്റ്രീം കൂടി പ്രതികരണ അഡ്രസ്സ് തിരികെ നൽകുന്നു.
