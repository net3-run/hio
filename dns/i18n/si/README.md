[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio හි DNS විග්‍රහණ ස්තරය. එය ඒක-මූල ඒසිංක්-කර්මය-කරුවා තුළ නාම පිහිටුම් විමසුම් සම්පූර්ණ කරයි; `getaddrinfo` වැනි මූලික-විරෝධී ආයාමය thread pool එකකට යැවීම නතරයි. සොකට් [hio_net](https://docs.rs/hio_net) වෙතින් ලැබේ; ලබා-ගැනීම/බලාපදිංචි ප්‍රේරණා ගිවිසුම [hio_trait](https://docs.rs/hio_trait) වෙතින් ලැබේ.

විමසුම් පණිවිඩ නිශ්චිත stack buffer එකකට ලියන අතර, ප්‍රතිචාර මුල් පණිවිඩ මත විග්‍රහණය කරයි; විග්‍රහණ ප්‍රතිඵල TTL අනුව මූලය තුළ තැන්පත් කරන අතර, එකම නාමය සඳහා සමකාලීය විමසුම්වලට ජාල පණිවිඩය එකක් පමණි යවයි. ද්වි-ස්ථර නාම RFC 8305 අනුව `A` සහ `AAAA` සමාන්තරව විග්‍රහණය කරන අතර, අදාළ-පිළිවෙල ලිපින ලැයිස්තුවක් හරහා ඉක්මන්තර ඒකාබද්ධය සිදු කරයි.

## මූලික විශේෂතා

- Heap නොසපිසන encode/decode: `encode_query` ඥාප්තියක් 512 බයිට stack array එකකට ලියයි, `decode_reply` ප්‍රතිචාරය in-place කියවයි. සම්පීඩන නිමේශක පමණක් දැඩි පසුපසට යනු ඇත; යන වාර ගණන, ඉලක්ක මායිම සහ නාම දිගට සීමා ඇත. දුෂ්කර්මනීය චක්‍රීය නිමේශකයකට `PointerLoop` හෝ `MalformedPkt` ලැබේ.
- සංචිත TTL cache: නිශ්චිත ඉහළ සීමාවක් සහිත ද්වි-දාම LRU; ස්ථාන free list එකකින් නැවත භාවිතා කරන අතර, cache සීමාවට ළඟා වූ පසු නොවැඩිවේ. සෑම ප්‍රවේශයකටම නිශ්චිත ඉවත්වීමේ කාලය තිබේ; 1 Hz ඉවත්වීමේ hook එක ඉවත්වූ ප්‍රවේශය ඉවත් කරයි.
- විමසුම්-මාර්ග සංයුක්තිය: එකම `(නාම, ආකාරය)` සඳහා සමකාලීය විමසුම් `Notify` එකක් බෙදාගනී, පළමු අභිමතා පමණි ජාලයට පිවිසෙන අතර, අන් අභිමතා අවදි වූ පසු එකම ප්‍රතිඵලය කියවයි. නායකයා අහෝසි වූ විට කාල-තෘප්තිය ප්‍රතිඵලය ද ප්‍රකාශනයේ; පසුව ආ අභිමතා සදහට සිරවෙයි නැත.
- ද්වි-ස්ථර ඉක්මන්තරය: මුලින්ම `AAAA` සහ `A` එකවර විමසයි, සාර්ථක පවුල අද්‍ය වශයෙන් භාවිතා වේ; `A` ප්‍රථමයෙන් සාර්ථක වූ විට අනෙක් පවුලට 50 මිලි-තත්පර ඉරක්මන් කාලය ලැබේ, එක් පවුලක් අසාර්ථක වුවහොත් හෝ හිස් වුවහොත් අනෙක් පවුල ඒගේ විමසුම් කාල-තෘප්තිය දක්වා බලාපොරොත්තු වේ; එක් පවුලක් අසාර්ථක වීම නිසා අද්‍ය සහිත ඉවත්වීමක් නොවේ. ඒකාබද්ධ කිරීමේදී IPv6, IPv4 අදාළ-පිළිවෙලින් සැකසේ, 250 මිලි-තත්පර පරතරයෙන් උත්සාහයන් අරඹයි; එකම විමසුම්-මාර්ග උත්සාහය අසාර්ථක වූ විට ඉදිරි ලිපිනය අද්‍ය අරඹයි, ප්‍රථම සාර්ථක ඒකාබද්ධය අනෙක් අසාර්ථක කාර්යයන් ඉවත් කර ඒවායේ සොකට් නැවත ලබා ගනී.
- UDP සහ TCP පෙරමුණු දෙක: සාමාන්‍ය ප්‍රතිචාර UDP හරහා යයි; `tcp` ගුණාංගය ඔව්වා වන අතර ප්‍රේරණය `TcpDriver` ක්‍රියාත්මක කරන විට, කපන ලක්ෂණය සහිත ප්‍රතිචාරය ස්වයංක්‍රීයව දෙ-බයිට දිග ඉදිරි-සහය TCP විමසුමක් වේ.
- පද්ධති වින්‍යාසය: `load_system_cfg` `/etc/resolv.conf` සහ `/etc/hosts` කියවයි. ගොනුව නොමැති විට `127.0.0.1:53` හා හිස් ආරක්ෂණය වෙත පසුබැසේ; සැන්ඩබොක්ස් සහ Miri වෙනම තත්ත්වයන්හි දැනුම එකම පවතී.

## මොඩියුල ව්‍යුහය

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` සහ සම්පීඩන නිමේශක ආරක්ෂාව.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` සහ `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU ශුන්‍ය-ස්ථාන පටුනාව සහ විමසුම්-මාර්ග සංයුක්තිය.
- `src/resolver.rs`: `Resolver`, ආරක්ෂණ, cache, UDP විමසුම් සහ TCP පසුබැසීම සඳහා ප්‍රායෝගිකයි.
- `src/eyeball.rs`: ලිපින අදාළ-පිළිවෙල, ද්වි-ස්ථර විග්‍රහණ ඉක්මන්තරය සහ ඒකාබද්ධ ඉක්මන්තරය.
- `examples/dns_resolve.rs`: විග්‍රහණය, ලිපින අදාළ-පිළිවෙල සහ ඉක්මන්තරය සඳහා සම්පූර්ණ උදාහරණය.

## භාවිතා උදාහරණ

පහත සම්පූර්ණ චලනය විය හැකි උදාහරණය `examples/dns_resolve.rs` අනුවයි:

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

## විග්‍රහණ අතුරු-පUIViewරුව

`Resolver::resolve` ආරක්ෂණ, TTL cache, විමසුම්-මාර්ග සංයුක්තිය, UDP විමසුම් අනුපිළිවෙලෙන් අගය ලබා ගනී, ඉල්ලූ ආකාරයේ ලිපින ලැයිස්තුව ආපසු ලබා දේ. නාමයන් ඒකාබද්ධයෙන් කුඩා අකුරුවලට හැරවී අවසන් තිත ඉවත් වේ; IP අකුරු-මාත්‍රයන් ඒවායේම ආපසු ලැබේ.

`Resolver::resolve_auto` `tcp` ගුණාංගය ඔව්වා විට භාවිතා කළ හැක. එය මුලින්ම එම UDP පෙරමුණ හරහා යන අතර, කපන ලක්ෂණය ලද පසු ස්වයංක්‍රීයව TCP විමසුමකට හැරේ, සම්පූර්ණ ප්‍රතිඵලය එම cache එකට ලියයි.

`connect_happy` ද `Resolver::resolve_auto` හරහා ද්වි-ස්ථර ලිපින විග්‍රහණය කරයි, එබැවින් කපන ලද UDP ප්‍රතිචාරය මුලින් TCP හරහා සම්පූර්ණ කර පසුව ඒකාබද්ධ ඉක්මන්තරයට පිවිසේ.

`Resolver::new` පද්ධති වේලාව සහ default cache භාවිතා කරයි; `Resolver::with_cache` custom cache එකක් පිළිගනී, testing හෝ පවතින ප්‍රතිඵල බෙදාගැනීම පහසු කරයි.

## encode/decode අතුරු-පUIViewරුව

`QType` `A` හෝ `AAAA` නිරූපණය කරයි. `encode_query` අභිමතාකරුවාගේ 512 බයිට array එකකට ඒකාබද්ධ ඥාප්තියක් ලියා දිග ආපසු ලබා දේ; `decode_reply` transaction number, response bit සහ සම්පීඩන නිමේශක පරීක්ෂා කර, truncation flag, අවම TTL සහ ලිපින අවන්‍යයන් ඉවත් කරයි.

## වින්‍යාස අතුරු-පUIViewරුව

`DnsCfg` නාම සේවක ලැයිස්තුව, ආරක්ෂණ, තනි කාල-තෘප්තිය සහ පුනරාවර්තන වාර ගණන ගබඩා කරයි. Default කාල-තෘප්තිය 250 මිලි-තත්පරයි, පුනරාවර්තන වාර දෙකයි.

`parse_resolv_conf` සහ `parse_host_file` ඛණ්ඩ text විශ්ලේෂණ ක්‍රියාකාරකයි, ගොනු පද්ධතියට පිවිසෙයි නැත. `load_system_cfg` platform ගොනු කියවා වින්‍යාසයට යෙදයි; ගොනුව නොමැති විට loopback සේවකය හා හිස් ආරක්ෂණය රැඳී සිටී.

## cache අතුරු-පUIViewරුව

`DnsCache` `QueryKey` යට ලිපින ලැයිස්තු ගබඩා කරයි. `insert` තත්පර-ස්ථායී TTL නිරූපණයෙන් ලියයි, `get` කියවා LRU පිළිපිළිවෙල අරුණා කරයි, `evict_expired` ඉවත්වූ ප්‍රවේශයන් අද්‍ය ඉවත් කරයි. cache නිර්මාණය වූ විට core context එකට ඇතුළත් වී ඇත්නම්, 1 Hz ඉවත්වීමේ hook එක ස්වයංක්‍රීයව ලියාපදිංචි වේ.

## ඉක්මන්තර අතුරු-පUIViewරුව

`interleave_addr_li` IPv6, IPv4 අදාළ-පිළිවෙලින් ඉලක්ක ලිපින ලැයිස්තුවක් උපයෝජනා කරයි.

`race_resolve` දෙ-පවුල ලිපින සමාන්තරව විග්‍රහණය කරයි, මුලින්ම ලැබෙන පවුල අද්‍ය වශයෙන් භාවිතා වන අතර, අනෙක් පවුලට 50 මිලි-තත්පර ඉරක්මන් කාලය ලැබේ.

`race_connect` දැක්වූ පරතරයෙන් එකක්-එකක් ඒකාබද්ධ උත්සාහයන් අරඹයි, ප්‍රථම සාර්ථක ප්‍රතිඵලය ආපසු පැවැත්වූ පසු අනෙක් කාර්යයන් ඉවත් කරයි.

`connect_happy` `tcp` ගුණාංගය ඔව්වා විට භාවිතා කළ හැක. විග්‍රහණය, ලිපින අදාළ-පිළිවෙල සහ ඒකාබද්ධ ඉක්මන්තරය එක ඇඟවීමක් ලෙස එකතු කර, ජයග්‍රහණය කරන stream එක හා විරුද්ධ-පාර්ශ්ව ලිපිනය ආපසු ලබා දේ.
