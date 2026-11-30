[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio کی DNS حل کرنے کی پرت۔ یہ ایک کوری غیرِمنظم رن ٹائم میں ڈومین پوچھ گچھ مکمل کرتا ہے، اب `getaddrinfo` جیسے ہم آہنگ روک کالز کو تھریڈ پول میں نہیں پھینکتا۔ سوکیٹس [hio_net](https://docs.rs/hio_net) سے آتے ہیں، اور آمد و رفت کے ڈرائیور معاہدے [hio_trait](https://docs.rs/hio_trait) سے۔

پوچھ گچھ پیغام کو ایک مقررہ اسٹیک بفر میں لکھا جاتا ہے، جواب اصل پیغام پر ہی تحلیل ہوتا ہے؛ تحلیل شدہ نتائج کو TTL کے مطابق کور کے اندر کیش کیا جاتا ہے، ایک ہی نام کی متوازی پوچھ گچھ صرف ایک نیٹ ورک پیغام بھیجتی ہے۔ ڈوئل اسٹیک ڈومینز RFC 8305 کے مطابق `A` اور `AAAA` کی متوازی تحلیل کرتے ہیں، پھر ملٹی سل شدہ ایڈریس فہرست سے مقابلے میں کنکشن بناتے ہیں۔

## مرکزی خصوصیات

- ہِپ سے خالی انکوڈنگ/ڈیکوڈنگ: `encode_query` سوالات کو 512 بائٹ اسٹیک ایری میں لکھتا ہے، `decode_reply` جواب کو اسی جگہ سے پڑھتا ہے۔ کمپرڈ پوائنٹرز صرف سختی سے پیچھے کی طرف 점پ کی اجازت دیتے ہیں، 점پ کی تعداد، مقصد کی حد اور نام کی لمبائی سب کی حدیں مقرر ہیں، خرابی سے پھنسی پوائنٹرز کو `PointerLoop` یا `MalformedPkt`۔
- مختصر TTL کیش: مقررہ حد کی ڈبل لنکڈ LRU، خانے فری لنک لیست سے دوبارہ استعمال ہوتے ہیں، کیش حد تک پہنچنے کے بعد مزید نہیں بڑھتا۔ ہر اندازے میں مطلق ختم ہونے کا وقت درج ہوتا ہے، 1 Hz واپسی ہُک ختم شدہ اندازے صاف کر دیتی ہے۔
- زیرِ عمل پوچھ گچھ کے ملاپ: ایک ہی `(ڈومین، قسم)` کی متوازی پوچھ گچھ ایک `Notify` شیئر کرتی ہیں، صرف پہلا کالر نیٹ ورک تک رسائی حاصل کرتا ہے، باقی کالرز بیدار ہونے کے بعد اسی نتیجے کو پڑھتے ہیں۔ لیڈر منسوخ ہو تو ٹائم آؤٹ نتیجہ بھی شائع ہوتا ہے، بعد والے کالرز ہمیشہ کے لیے پھنسے نہیں رہتے۔
- ڈوئل اسٹیک مقابلہ: پہلے `AAAA` اور `A` دونوں کی ایک ساتھ پوچھ گچھ، کامیاب خاندان فوراً استعمال ہوتا ہے؛ `A` پہلے کامیاب ہو تو دوسرے خاندان کو 50 ملی سیکنڈ پِچھڑنے کا وقت ملتا ہے، ایک خاندان ناکام یا خالی ہو تو دوسرا اپنی پوچھ گچھ کے ٹائم آؤٹ تک جاری رہتا ہے، ایک خاندان کی ناکامی پر آگے سے نہیں چھوڑتا۔ کنکشن بناتے وقت IPv6، IPv4 کی متبادل ترتیب میں، 250 ملی سیکنڈ کے وقفے سے کوشش شروع کی جاتی ہے؛ واحد زیرِ عمل کوشش ناکام ہو تو اگلا ایڈریس فوراً شروع کیا جاتا ہے، پہلا کامیاب کنکشن تمام ہارنے والے ٹیمز کو منسوخ کر دیتا ہے اور ان کے سوکیٹس واپس لے لیتا ہے۔
- UDP اور TCP دو راستے: عام جوابات UDP سے جاتے ہیں؛ `tcp` فیچر آن ہو اور ڈرائیور `TcpDriver` نافذ کرے تو، truncation فلگ والا جواب خودکار طور پر دو بائٹ لمبائی پیشِآگے والی TCP پوچھ گچھ میں بدل جاتا ہے۔
- سسٹم کنفیگریشن: `load_system_cfg` فائل `/etc/resolv.conf` اور `/etc/hosts` پڑھتا ہے۔ فائل نہ ہو تو `127.0.0.1:53` اور خالی ہوسٹ ٹیبل پر واپسی، سینڈ باکس اور Miri ماحول میں رویہ یکساں رہتا ہے۔

## ماڈول ڈھانچہ

- `src/codec.rs`: `QType`، `encode_query`، `decode_reply`، `DnsReply` اور کمپرڈ پوائنٹر تحفظ۔
- `src/conf.rs`: `DnsCfg`، `parse_resolv_conf`، `parse_host_file` اور `load_system_cfg`۔
- `src/cache.rs`: `DnsCache`، `QueryKey`، LRU خانہ فہرست اور زیرِ عمل پوچھ گچھ کے ملاپ۔
- `src/resolver.rs`: `Resolver`، ہوسٹ ٹیبل، کیش، UDP پوچھ گچھ اور TCP واپسی کی ذمہ داری۔
- `src/eyeball.rs`: ایڈریس ملٹی سل، ڈوئل اسٹیک تحلیل مقابلہ اور کنکشن مقابلہ۔
- `examples/dns_resolve.rs`: تحلیل، ایڈریس ملٹی سل اور مقابلے کا مکمل نمونہ۔

## استعمال کا نمونہ

درج ذیل مکمل قابلِ عمل نمونہ `examples/dns_resolve.rs` سے مطابقت رکھتا ہے:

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

## تحلیل انٹرفیس

`Resolver::resolve` ہوسٹ ٹیبل، TTL کیش، زیرِ عمل ملاپ، UDP پوچھ گچھ کی ترتیب میں قدریں لاتا ہے، مطلوبہ قسم کی ایڈریس فہرست واپس کرتا ہے۔ ڈومین نامز کو یکساں طور پر چھوٹے حروف میں تبدیل کیا جاتا ہے اور آخری پوائنٹ ہٹایا جاتا ہے؛ IP literals خود کو براہِ راست واپس کرتے ہیں۔

`Resolver::resolve_auto` `tcp` فیچر آن ہونے پر دستیاب ہے۔ یہ پہلے اسی UDP راستے سے جاتا ہے، truncation فلگ ملنے پر خودکار طور پر TCP پوچھ گچھ استعمال کرتا ہے، اور مکمل نتیجے کو اسی کیش میں لکھ دیتا ہے۔

`connect_happy` بھی `Resolver::resolve_auto` کے ذریعے ڈوئل اسٹیک ایڈریسز حل کرتا ہے، اس لیے truncation شدہ UDP جوابات پہلے TCP سے مکمل ہوتے ہیں، پھر کنکشن مقابلے میں داخل ہوتے ہیں۔

`Resolver::new` سسٹم گھڑی اور ڈیفالٹ کیش استعمال کرتا ہے؛ `Resolver::with_cache` خود ساختہ کیش قبول کرتا ہے، جانچ یا موجودہ نتائج کی مشترا کے لیے مفید۔

## انکوڈنگ/ڈیکوڈنگ انٹرفیس

`QType` کا مطلب `A` یا `AAAA` ہوتا ہے۔ `encode_query` کالر کی 512 بائٹ ایری میں ایک recursive query لکھتا ہے اور لمبائی واپس کرتا ہے؛ `decode_reply` ٹرانزیکشن نمبر، جواب بیت اور کمپرڈ پوائنٹرز کی تصدیق کرتا ہے، truncation فلگ، کم از کم TTL اور ایڈریس ریکارڈ نکالتا ہے۔

## کنفیگریشن انٹرفیس

`DnsCfg` نام سرور فہرست، ہوسٹ ٹیبل، واحد ٹائم آؤٹ اور ری ٹرائی راؤنڈس ذخیرہ کرتا ہے۔ ڈیفالٹ ٹائم آؤٹ 250 ملی سیکنڈ، دو ری ٹرائی راؤنڈز۔

`parse_resolv_conf` اور `parse_host_file` خالص ٹیکسٹ پارسنگ فنکشن ہیں، فائل سسٹم تک رسائی نہیں کرتے۔ `load_system_cfg` پلیٹ فارم فائلیں پڑھتا ہے اور کنفیگریشن بھرتا ہے؛ فائلیں نہ ہوں تو لوپ بیک سرور اور خالی ہوسٹ ٹیبل برقرار رہتا ہے۔

## کیش انٹرفیس

`DnsCache` `QueryKey` کو کلید بنا کر ایڈریس فہرستیں محفوظ رکھتا ہے۔ `insert` سیکنڈ درجہ TTL کے ساتھ لکھتا ہے، `get` پڑھتا ہے اور LRU ترتیب تازہ کرتا ہے، `evict_expired` فوری طور پر ختم شدہ اندازے صاف کرتا ہے۔ کیش بننے پر اگر پہلے سے کور سیاق و سباق میں ہو تو 1 Hz واپسی ہُک خودکار طور پر رجسٹرڈ ہوتی ہے۔

## مقابلہ انٹرفیس

`interleave_addr_li` IPv6، IPv4 کی متبادل ترتیب سے مقصد ایڈریس فہرست پیدا کرتا ہے۔

`race_resolve` دو خاندانوں کے ایڈریسز متوازی طور پر حل کرتا ہے، پہلے پہنچنے والا خاندان فوراً استعمال ہوتا ہے، دوسرے کو 50 ملی سیکنڈ پِچھڑنے کا وقت ملتا ہے۔

`race_connect` دیا گیا وقفہ ہر کوشش کو الگ الگ شروع کرتا ہے، پہلا کامیاب نتیجہ واپس آنے پر باقی ٹیمز منسوخ ہو جاتے ہیں۔

`connect_happy` `tcp` فیچر آن ہونے پر دستیاب ہے، تحلیل، ایڈریس ملٹی سل اور کنکشن مقابلے کو ایک کال میں ملا دیتا ہے، فاتح سٹریم اور ہم آہنگ ایڈریس واپس کرتا ہے۔
