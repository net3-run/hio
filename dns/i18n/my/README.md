[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio ၏ DNS ချေစားရေးလွှာ။ ၎င်းသည် single-core async runtime အတွင်း domain name query များကို ပြီးစေပြီး၊ `getaddrinfo` ကဲ့သို့သော synchronous blocking call များကို thread pool သို့ ပစ်လွှတ်ခြင်း မပြုတော့ပါ။ Sockets များသည် [hio_net](https://docs.rs/hio_net) မှ ရယူပြီး၊ send/receive driver contract များသည် [hio_trait](https://docs.rs/hio_trait) မှ ရယူသည်။

Query message များကို fixed stack buffer တွင် ရေးသားပြီး response များကို မူလ message ပေါ်တွင် ဖတ်ရှုသည်။ ဖြေရှင်းရလဒ်များကို TTL အရ core အတွင်း cache ပြုလုပ်ပြီး၊ အမည်တူ concurrent query များသည် network message ကို တစ်ကြိမ်သာ ပေးပို့သည်။ Dual-stack domain များကို RFC 8305 အရ `A` နှင့် `AAAA` ကို ပြိုင်ဆိုင်ဖြေရှင်းပြီး၊ interleaved address list ဖြင့် racing connection တွင် ဦးတည်သည်။

## အဓိက လက္ခဏာများ

- Heap-free encoding/decoding: `encode_query` သည် question ကို 512 byte stack array တွင် ရေးသားပြီး၊ `decode_reply` သည် response ကို in-place ဖတ်ရှုသည်။ Compressed pointer များသည် strict backward jump ပါပင်ခွင့်ပြုပြီး၊ jump အရေအတွက်၊ target boundary နှင့် name length တို့အတွက် အမြင့်ဆုံး ကန့်သတ်ချက်များ ရှိပါသည်။ Malicious circular pointer များအတွက် `PointerLoop` သို့မဟုတ် `MalformedPkt` ကို ရရှိမည်။
- Compact TTL cache: fixed capacity doubly-linked LRU၊ slot များကို free list မှ reutilization ပြုလုပ်ပြီး၊ cache limit သို့ ရောက်လျှင် မတိုးတက်တော့။ Entry တစ်ခုချင်းစီသည် absolute expiration time ကို မှတ်တမ်းတင်ပြီး၊ 1 Hz reclamation hook သည် expired entry များကို ဖယ်ရှားပေးသည်။
- In-flight query coalescing: `(domain, type)` တူသော concurrent query များသည် `Notify` တစ်ခုကို share ပြီး၊ ပထမ caller သာ network ကို access ပြုလုပ်ကာ ကျန် caller များသည် wakeup ဖြစ်ပြီးနောက် တူညီသော result ကို ဖတ်ရှုသည်။ Leader ကို cancel ပြုလုပ်လျှင် timeout result ကို သတင်းပို့ပြီး၊ ပြီးမှလာသူများ မတစ်စေ့မပျက် suspend ဖြစ်သွားမည်မဟုတ်ပါ။
- Dual-stack racing: `AAAA` နှင့် `A` ကို ပထမဆုံး ပြိုင်ဆိုင် query ပြုလုပ်ပြီး၊ အောင်မြင်သော family ကို ချက်ချင်း အသုံးပြုသည်။ `A` ပထမအောင်မြင်ပါက အခြား family သည် 50 ms catch-up time ရရှိပြီး၊ family တစ်ခုစီးကျသို့မဟုတ် အလွတ်ဖြစ်ပါက အခြား family သည် ကိုယ့် query timeout မှီသည်အထိ စောင့်ဆိုင်းပြီး၊ family တစ်ခုစီးကျမှုကြောင့် အစောပို ပျက်စေမည်မဟုတ်။ Connection တည်ဆောက်ရာတွင် IPv6၊ IPv4 ဖြင့် အစီအစဉ်ပြုပြီး၊ 250 ms interval ဖြင့် attempt များ စတင်သည်။ In-flight attempt တစ်ခုတည်း စီးကျပါက နောက် address သို့ ချက်ချင်း စတင်ပြီး၊ ပထမအောင်မြင်သော connection သည် အကျခံ tasks အားလုံးကို cancel ပြုလုပ်ကာ ၎င်း sockets များကို reclaim ပြုလုပ်သည်။
- UDP နှင့် TCP လမ်းကြောင်းနှစ်ခု: usual response များသည် UDP ဖြင့် သွားပြီး၊ `tcp` feature ကို ဖွင့်ထားပြီး driver မှ `TcpDriver` ကို implement လျှင် truncation flag ပါသော response များကို ချက်ချင်း two-byte length-prefixed TCP query သို့ ပြောင်းလဲပေးသည်။
- System configuration: `load_system_cfg` သည် `/etc/resolv.conf` နှင့် `/etc/hosts` ကို ဖတ်ရှုသည်။ File မရှိပါက `127.0.0.1:53` နှင့် empty host table သို့ fallback ပြုလုပ်ပြီး၊ sandbox နှင့် Miri environment တွင် အပြန်အလှန်မှုတူညီမှုကို ထိန်းသိမ်းသည်။

## Module ဖွဲ့စည်းပုံ

- `src/codec.rs`: `QType`၊ `encode_query`၊ `decode_reply`၊ `DnsReply` နှင့် compressed pointer protection။
- `src/conf.rs`: `DnsCfg`၊ `parse_resolv_conf`၊ `parse_host_file` နှင့် `load_system_cfg`။
- `src/cache.rs`: `DnsCache`၊ `QueryKey`၊ LRU slot table နှင့် in-flight query coalescing။
- `src/resolver.rs`: `Resolver`၊ host table၊ cache၊ UDP query နှင့် TCP fallback တာဝန်များ။
- `src/eyeball.rs`: address interleaving၊ dual-stack resolution racing နှင့် connection racing။
- `examples/dns_resolve.rs`: complete demo – resolution၊ address interleaving နှင့် racing။

## အသုံးပြုမှု နမူနာ

အောက်ပါ complete runnable example သည် `examples/dns_resolve.rs` ကို လိုက်လျောညီထွေစွာ ကိုယ်စားပြုသည်:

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

## Resolution interface

`Resolver::resolve` သည် host table၊ TTL cache၊ in-flight coalescing၊ UDP query အစီအစဉ်အရ ငှေစာယူပြီး၊ request type အရ address list ကို ပြန်သွင်းသည်။ Domain name များကို lowercase သို့ ပြောင်းပြီး နောက်ဆုံး dot ကို ဖယ်ရှားသည်။ IP literal များသည် ကိုယ့်ကိုယ်ကိုယ် ပြန်သွင်းသည်။

`Resolver::resolve_auto` သည် `tcp` feature ကို ဖွင့်ထားသောအခါ သုံးနိုင်သည်။ ပထမ UDP path တူညီသော လမ်းကြောင်းကို သွားပြီး၊ truncation flag ကို မခံရရှိပါက TCP query သို့ အလိုအလျောက် ပြောင်းလဲကာ complete result ကို တူညီသော cache တွင် ရေးသားပေးသည်။

`connect_happy` သည်လည်း `Resolver::resolve_auto` မှသော dual-stack address resolution ကို ကျော်ဖြတ်သဖြင့်၊ truncated UDP response များသည် TCP ကို ချက်ချင်း ဖြည့်ဆည်းသွားပြီး connection racing သို့ ဝင်သည်။

`Resolver::new` သည် system clock နှင့် default cache ကို အသုံးပြုပြီး၊ `Resolver::with_cache` သည် custom cache ကို လက်ခံကာ test သို့မဟုတ် existing result sharing အတွက် ဝေသနပေးသည်။

## Encoding/Decoding interface

`QType` သည် `A` သို့မဟုတ် `AAAA` ကို ပြသသည်။ `encode_query` သည် caller ၏ 512 byte array တွင် recursive query တစ်ခုကို ရေးသားကာ length ကို ပြန်သွင်းပြီး၊ `decode_reply` သည် transaction ID၊ response bit နှင့် compressed pointer များကို validate လုပ်ကာ truncation flag၊ minimum TTL နှင့် address record များကို extract ပြုလုပ်သည်။

## Configuration interface

`DnsCfg` သည် nameserver list၊ host table၊ single timeout နှင့် retry rounds ကို သိမ်းဆည်းသည်။ Default timeout 250 ms၊ retry နှစ်ပတ်။

`parse_resolv_conf` နှင့် `parse_host_file` များသည် pure text parsing function များဖြစ်ပြီး၊ file system ကို access မပြုလုပ်ပါ။ `load_system_cfg` သည် platform file များကို ဖတ်ရှုကာ configuration တွင် ဖည့်သွင်းပေးသည်။ File မရှိပါက loopback server နှင့် empty host table ကို ထိန်းသိမ်းသည်။

## Cache interface

`DnsCache` သည် `QueryKey` ကို key အဖြစ် သုံးပြီး address list များကို သိမ်းဆည်းသည်။ `insert` သည် second-level TTL ဖြင့် ရေးသားပြီး၊ `get` သည် ဖတ်ရှုကာ LRU order ကို refresh လုပ်သည်၊ `evict_expired` သည် expired entry များကို ချက်ချင်း ရှင်းလင်းပေးသည်။ Cache ကို create လုပ်သောအခါ core context အတွင်း ရောက်ပါက 1 Hz reclamation hook ကို auto-register ပြုလုပ်သည်။

## Racing interface

`interleave_addr_li` သည် IPv6၊ IPv4 ဖြင့် target address list ကို generate ပြုလုပ်သည်။

`race_resolve` သည် family နှစ်ခု၏ address များကို parallel resolve ပြုလုပ်ပြီး၊ ပထမရောက်သော family ကို ချက်ချင်း အသုံးပြုကာ၊ အခြား family သည် 50 ms catch-up time ရရှိသည်။

`race_connect` သည် ပေးထားသော interval ဖြင့် connection attempt များကို တစ်ခုချင်းစီ စတင်ပြီး၊ ပထမအောင်မြင်သော result ပြန်လာမှ ကျန် tasks များကို cancel ပြုလုပ်သည်။

`connect_happy` သည် `tcp` feature ကို ဖွင့်ထားသောအခါ သုံးနိုင်ပြီး၊ resolution၊ address interleaving နှင့် connection racing ကို call တစ်ကြိမ်တွင် ပေါင်းစပ်ကာ winner flow နှင့် peer address ကို ပြန်သွင်းသည်။
