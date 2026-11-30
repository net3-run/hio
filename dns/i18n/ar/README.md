[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

طبقة تحليل DNS في hio. تُنفّذ استعلامات أسماء النطاقات داخل مُشغِّل غير متزامن أحادي النواة، بدلًا من رمي نداءات متزامنة مُتَحكِّمة مثل `getaddrinfo` في حاضنة الخيوط. تأتي المقابس من [hio_net](https://docs.rs/hio_net)، وتعود اتفاقية سائق الإرسال والاستقبال إلى [hio_trait](https://docs.rs/hio_trait).

تُكتب رسائل الاستعلام في مُخزن مكدَس ثابت، وتُحلَّل الاستجابات على الرسالة الأصلية؛ تُخزَّن نتائج التحليل مؤقتًا داخل النواة حسب TTL، ولا يُرسَل أي حزمة شبكة إلا مرةً واحدةً للاستعلامات المتزامنة ذات الاسم نفسه. تُحلَّل النطاقات ثنائية المكدَس `A` و`AAAA` بالتوازي وفقًا لـ RFC 8305، ثم يُشغَّل سباق إنشاء اتصال بقائمة عناوين متبادلة.

## الميزات الأساسية

- ترميز وفكّ ترميز بدون تجميع على الكومة: يكتب `encode_query` السؤال في مصفوفة مكدَس بحجم 512 بايت، وتقرأ `decode_reply` الاستجابة في مكانها. يُسمح للمؤشرات المضغوطة فقط بالقفز للخلف بصرامة، وتوجد حدود على عدد القفزات وحدود الهدف وطول الاسم؛ المؤشرات الدائرية الخبيثة تُنتج `PointerLoop` أو `MalformedPkt`.
- ذاكرة مؤقتة TTL مضغوطة: LRU ذو سلسلتين بحد أقصى ثابت، تُعاد استخدام الفتحات من قائمة الفراغ، ولا تنمو بعد بلوغ الحد. يسجّل كل عنصر لحظة انتهاء الصلاحية المطلقة، وينظّف خطاف الاستعادة بتردد 1 Hz العناصر المنتهية.
- دمج الاستعلامات الجارية: الاستعلامات المتزامنة لنفس `(اسم النطاق, النوع)` تتشارك `Notify` واحدًا، والناقل الأول فقط هو الذي يصل إلى الشبكة، بينما تقرأ بقية الناقلين نفس النتيجة بعد الإيقاظ. عند إلغاء القائد يُنشر أيضًا نتيجة تجاوز الوقت، فلا يتعلّق المتأخرون بشكل دائم.
- سباق المكدَسين: تُستَفتَح استعلامات `AAAA` و`A` بالتوازي، وتُستخدم العائلة الناجحة فورًا؛ عند نجاح `A` أولًا تحصل العائلة الأخرى على مهلة 50 مللي ثانية للاستدراك، وعند فشل إحدى العائلتين أو فراغها تنتظر العائلة الأخرى حتى انتهاء وقت استعلامها، ولا تُنهى العملية مبكرًا بسبب فشل عائلة واحدة. عند إنشاء الاتصال تُرتَّب العناوين بالتناوب بين IPv6 وIPv4، وتبدأ المحاولات بفواصل 250 مللي ثانية؛ عند فشل المحاولة الجارية الوحيدة يُباشَر العنوان التالي فورًا، فيُلغي أول اتصال ناجح جميع المهزومات ويستعيد مقابسها.
- مساران: UDP وTCP: الاستجابات العادية تمر عبر UDP؛ عند تفعيل خاصية `tcp` وتنفيذ السائق لـ `TcpDriver`، تتحوّل تلقائيًا الاستجابات التي تحمل علامة القطع إلى استعلام TCP بمقدمة طول من بايتين.
- إعداد النظام: تقرأ `load_system_cfg` الملفَّين `/etc/resolv.conf` و`/etc/hosts`. عند غياب الملفات تُعاد إلى `127.0.0.1:53` وجداول أصحاب فارغة، مع الحفاظ على سلوك موحّد في بيئات العزل وMiri.

## بنية الوحدات

- `src/codec.rs`: `QType`، `encode_query`، `decode_reply`، `DnsReply`، وحماية المؤشرات المضغوطة.
- `src/conf.rs`: `DnsCfg`، `parse_resolv_conf`، `parse_host_file`، و`load_system_cfg`.
- `src/cache.rs`: `DnsCache`، `QueryKey`، جدول فتحات LRU، ودمج الاستعلامات الجارية.
- `src/resolver.rs`: `Resolver`، المسؤول عن جداول أصحاب والذاكرة المؤقتة واستعلامات UDP والانتقال إلى TCP.
- `src/eyeball.rs`: تبديل العناوين، سباق تحليل المكدَسين، وسباق إنشاء الاتصال.
- `examples/dns_resolve.rs`: عرض كامل للتحليل وتبديل العناوين والسباق.

## أمثلة الاستخدام

المثال التالي قابل للتشغيل بالكامل ويقابِل `examples/dns_resolve.rs`:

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

## واجهة التحليل

تُرجِع `Resolver::resolve` القيمَ بترتيب جداول أصحاب ثم الذاكرة المؤقتة TTL ثم دمج الجارية ثم استعلام UDP، وتعيد قائمة عناوين من النوع المطلوب. تُحوَّل أسماء النطاقات إلى أحرف صغيرة وتُستَبعَد نقطة النهاية؛ تُعاد قيم IP الحرفية كما هي.

تُستخدَم `Resolver::resolve_auto` عند تفعيل خاصية `tcp`. تسلك أولًا نفس مسار UDP، وعند استلام علامة القطع تتحوّل تلقائيًا إلى استعلام TCP، وتُكتب النتيجة الكاملة في نفس الذاكرة المؤقتة.

تمرّ `connect_happy` أيضًا عبر `Resolver::resolve_auto` لتحليل عناوين المكدَسين، لذا تُستدرك الاستجابات المقطوعة من UDP عبر TCP أولًا، ثم تدخل سباق إنشاء الاتصال.

تستخدم `Resolver::new` ساعة النظام والذاكرة المؤقتة الافتراضية؛ تقبل `Resolver::with_cache` ذاكرة مؤقتة مخصّصة لتسهيل الاختبار أو مشاركة النتائج الموجودة.

## واجهة الترميز وفك الترميز

يمثّل `QType` نوع `A` أو `AAAA`. تكتب `encode_query` استعلامًا متكررًا في مصفوفة الناقل المكوّنة من 512 بايت وتعيد الطول؛ تتحقق `decode_reply` من رقم المعاملة وبت الاستجابة والمؤشرات المضغوطة، وتستخرج علامة القطع وأدنى TTL وسجلات العناوين.

## واجهة الإعداد

تخزّن `DnsCfg` قائمة خوادم أسماء النطاقات وجداول أصحاب ومدة تجاوز الوقت لكل استعلام وعدد جولات الإعادة. الافتراضي: 250 مللي ثانية وتكرّاران.

`parse_resolv_conf` و`parse_host_file` دالتا تحليل نصوص صافيتان لا تلمسان نظام الملفات. تقرأ `load_system_cfg` ملفات المنصة وتعبّئ الإعداد؛ عند غياب الملفات تُبقي خادم الحلقة وجداول أصحاب فارغة.

## واجهة الذاكرة المؤقتة

تُخزّن `DnsCache` قوائم العناوين بمفتاح `QueryKey`. تكتب `insert` بـ TTL بالسكّاندي، تقرأ `get` وتحدّث ترتيب LRU، وتنظّف `evict_expired` فورًا العناصر المنتهية. عند إنشاء الذاكرة المؤقتة داخل سياق النواة، يُسجَّل خطاف استعادة بتردد 1 Hz تلقائيًا.

## واجهة السباق

تولّد `interleave_addr_li` قائمة عناوين الهدف بالتناوب بين IPv6 وIPv4.

تحلّل `race_resolve` عائلتَي العناوين بالتوازي، وتُستخدم العائلة الأسبق فورًا، وتحصل الثانية على مهلة 50 مللي ثانية للاستدراك.

تُشغّل `race_connect` محاولات الاتصال واحدة تلو الأخرى بفواصل محددة، وعند عودة أول نتيجة ناجحة تُلغى المهام المتبقية.

تُستخدَم `connect_happy` عند تفعيل خاصية `tcp`، فتمزج التحليل وتبديل العناوين وسباق إنشاء الاتصال في استدعاء واحد، وتعيد التدفق الفائز وعنوان الطرف المقابل.
