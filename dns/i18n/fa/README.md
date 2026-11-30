[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

لایهٔ حلِ نام‌های DNS در hio. این مؤدیپل درخواست‌های دامنه‌ای را در زمان‌بندی‌کنندهٔ ناهمگامِ تک‌هسته‌ای انجام می‌دهد و دیگر فراخوانی‌های همگامِ مسدودکننده مانند `getaddrinfo` را به استخرِ نخ‌ها نمی‌سپارد. سوکت‌ها از [hio_net](https://docs.rs/hio_net) تأمین می‌شوند و قرارداد رانندهٔ تبادلِ داده از [hio_trait](https://docs.rs/hio_trait).

بسته‌های درخواست در بافرِ پشتهٔ ثابت نوشته می‌شوند و پاسخ‌ها روی همان بستهٔ اصلی تفسیر می‌گردند؛ نتایج تفسیر بر اساس TTL در هستهٔ داخلی کش می‌شوند و درخواست‌های همزمانِ هم‌نام تنها یک بستهٔ شبکه ارسال می‌کنند. دامنه‌های دوشاخه‌ای بر اساس RFC 8305 به‌صورت موازی برای `A` و `AAAA` حل می‌شوند، سپس با فهرستِ نشانی‌های جابه‌جا برای رقابت در برقراری ارتباط استفاده می‌شود.

## ویژگی‌های کلیدی

- کدگذاری و رمزگشایی بدون تخصیص از پشته: `encode_query` سؤال را در آرایهٔ پشته‌ای 512 بایتی می‌نویسد و `decode_reply` پاسخ را درجا می‌خواند. نشانگرهای فشرده تنها پرشِ سختِ به‌سمت عقب را اجازه می‌دهند؛ تعدادِ پرش‌ها، مرزِ هدف و طولِ نام همگی سقف دارند. نشانگرهای حلقه‌ایِ بدخواه به `PointerLoop` یا `MalformedPkt` می‌انجامند.
- کشِ TTL فشرده: LRU دوشکفت‌زنجیره‌ای با سقف ثابت، مکان‌ها از لیستِ آزاد بازچرخانی می‌شوند و کش پس از رسیدن به سقف دیگر رشد نمی‌کند. هر ورودی لحظهٔ انقضای مطلق را ثبت می‌کند و هُکِ بازیابیِ 1 Hz، ورودی‌های منقضی را پاک می‌کند.
- ادغام درخواست‌های در حالِ انجام: درخواست‌های همزمانِ یک `(دامنه، نوع)` یک `Notify` مشترک دارند، تنها اولین فراخواننده به شبکه دسترسی دارد و فراخواننده‌های دیگر پس از بیدار شدن همان نتیجه را می‌خوانند. هنگام لغوِ رهبر، نتیجهٔ مهلت‌گذرانی نیز منتشر می‌شود و فراخواننده‌های متأخر تا ابد آویخته نمی‌مانند.
- رقابت دوشاخه‌ای: ابتدا `AAAA` و `A` همزمان حل می‌شوند، خانوادهٔ موفق بلافاصله استفاده می‌شود؛ اگر `A` زودتر موفق شود، خانوادهٔ دیگر 50 میلی‌ثانیهٔ زمانِ جبران می‌گیرد. اگر یک خانواده شکست بخورد یا خالی باشد، خانوادهٔ دیگر تا مهلتِ درخواستِ خود منتظر می‌ماند و به‌دلیل شکستِ تک‌خانواده‌ای زودتر تسلیم نمی‌شود. هنگام برقراری ارتباط، نشانی‌ها به‌نوبت IPv6 و IPv4 مرتب می‌شوند و تلاش‌ها با فاصلهٔ 250 میلی‌ثانیه آغاز می‌شوند؛ هنگام شکستِ تنها تلاشِ در حالِ انجام، نشانیِ بعدی بلافاصله آغاز می‌شود، اولین اتصالِ موفق تمامی وظایفِ بازنده را لغو و سوکت‌هایشان را بازیابی می‌کند.
- دو مسیر UDP و TCP: پاسخ‌های عادی از طریق UDP می‌روند؛ هنگام فعال بودن ویژگی `tcp` و پیاده‌سازی `TcpDriver` توسط راننده، پاسخ‌هایی با پرچمِ قطع به‌طور خودکار به درخواست TCP با پیشوندِ طولِ دو بایتی تبدیل می‌شوند.
- پیکربندیِ سیستم: `load_system_cfg` فایل‌های `/etc/resolv.conf` و `/etc/hosts` را می‌خواند. در غیابِ فایل، به `127.0.0.1:53` و جدولِ میزبانِ خالی برمی‌گردد؛ رفتار در محیط‌های ساندباکس و Miri یکسان است.

## ساختارِ مؤدیپل‌ها

- `src/codec.rs`: `QType`، `encode_query`، `decode_reply`، `DnsReply` و محافظت از نشانگرهای فشرده.
- `src/conf.rs`: `DnsCfg`، `parse_resolv_conf`، `parse_host_file` و `load_system_cfg`.
- `src/cache.rs`: `DnsCache`، `QueryKey`، جدولِ مکان‌های LRU و ادغامِ درخواست‌های در حالِ انجام.
- `src/resolver.rs`: `Resolver`، مسئولِ جدولِ میزبان‌ها، کش، درخواست‌های UDP و بازگشت به TCP.
- `src/eyeball.rs`: جابه‌جاییِ نشانی‌ها، رقابتِ حلِ دوشاخه‌ای و رقابتِ برقراریِ ارتباط.
- `examples/dns_resolve.rs`: نمایشِ کاملِ حل، جابه‌جاییِ نشانی و رقابت.

## نمونه‌های استفاده

نمونهٔ کاملِ قابلِ اجرا زیر معادلِ `examples/dns_resolve.rs` است:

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

## رابط‌های حل

`Resolver::resolve` به ترتیب جدولِ میزبان، کشِ TTL، ادغامِ در حالِ انجام و درخواستِ UDP مقدار می‌گیرد و فهرستِ نشانی‌های نوعِ درخواستی را برمی‌گرداند. نامِ دامنه به‌طور یکپارچه به حروفِ کوچک تبدیل و نقطهٔ پایانی حذف می‌شود؛ نشانی‌های IPِ متغیرِ متنی مستقیمِ خود را برمی‌گردانند.

`Resolver::resolve_auto` هنگام فعال بودن ویژگی `tcp` در دسترس است. ابتدا همان مسیرِ UDP را طی می‌کند، پس از دریافتِ پرچمِ قطع به‌طور خودکار به درخواستِ TCP تغییر مسیر می‌دهد و نتیجهٔ کامل را در همان کش می‌نویسد.

`connect_happy` نیز از طریق `Resolver::resolve_auto` نشانی‌های دوشاخه‌ای را حل می‌کند، بنابراین پاسخ‌های UDPِ قطع‌شده ابتدا مسیرِ TCP را طی کرده و سپس وارد رقابتِ برقراریِ ارتباط می‌شوند.

`Resolver::new` از ساعتِ سیستم و کشِ پیش‌فرض استفاده می‌کند؛ `Resolver::with_cache` کشِ سفارشی را می‌پذیرد تا برای آزمایش یا اشتراک‌گذاریِ نتایجِ موجود به‌کار رود.

## رابط‌های کدگذاری و رمزگشایی

`QType` نشانِدهٔ `A` یا `AAAA` است. `encode_query` یک درخواستِ بازگشتی را در آرایهٔ 512 بایتیِ فراخواننده می‌نویسد و طول را برمی‌گرداند؛ `decode_reply` شمارهٔ تراکنش، بیتیِ پاسخ و نشانگرهای فشرده را کنترل می‌کند، پرچمِ قطع، حداقلِ TTL و رکوردهای نشانی را استخراج می‌نماید.

## رابط‌های پیکربندی

`DnsCfg` فهرستِ سرورهای نام‌گذاری، جدولِ میزبان، مهلتِ تک‌درخواست و تعدادِ دورِ تلاشِ مجدد را نگهداری می‌کند. مهلتِ پیش‌فرض 250 میلی‌ثانیه و دو دورِ تلاشِ مجدد.

`parse_resolv_conf` و `parse_host_file` توابعِ تفسیرِ متنیِ خالص هستند و به سیستمِ فایل دسترسی ندارند. `load_system_cfg` فایل‌های پلتفرم را می‌خواند و پیکربندی را پر می‌کند؛ در غیابِ فایل، سرورِ حلقه و جدولِ میزبانِ خالی حفظ می‌شود.

## رابط‌های کش

`DnsCache` با کلید `QueryKey` فهرستِ نشانی‌ها را ذخیره می‌کند. `insert` با TTLِ ثانیه‌ای می‌نویسد، `get` می‌خواند و ترتیبِ LRU را تازه می‌کند، `evict_expired` بلافاصله ورودی‌های منقضی را پاک می‌کند. هنگام ایجادِ کش، اگر در بافتِ هسته قرار گرفته باشد، هُکِ بازیابیِ 1 Hz به‌طور خودکار ثبت می‌شود.

## رابط‌های رقابت

`interleave_addr_li` فهرستِ نشانی‌های هدف را به‌نوبت IPv6 و IPv4 تولید می‌کند.

`race_resolve` دو خانوادهٔ نشانی را به‌صورت موازی حل می‌کند، خانوادهٔ برساندهٔ زودتر بلافاصله استفاده می‌شود و خانوادهٔ دیگر 50 میلی‌ثانیهٔ زمانِ جبران می‌گیرد.

`race_connect` با فاصلهٔ داده‌شده، تلاش‌های اتصال را یکی‌یکی آغاز می‌کند و پس از بازگشتِ اولین نتیجهٔ موفق، وظایفِ باقی‌مانده را لغو می‌نماید.

`connect_happy` هنگام فعال بودن ویژگی `tcp` در دسترس است؛ حل، جابه‌جاییِ نشانی و رقابتِ برقراریِ ارتباط را در یک فراخوانی ترکیب می‌کند و جریانِ برنده و نشانیِ مقابل را برمی‌گرداند.
