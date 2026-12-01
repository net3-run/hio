[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

عميل HTTP محلي للخيط في hio.

يجمع بين عنوان URL وحقن الاتصالات ورسائل HTTP/1.1 وإعادة استخدام HTTP/2 وHPACK وDNS وTLS وJSON في طبقة واحدة، لكن كل مكوّن مستقل عن غيره: كل اتصال ينتمي إلى نواة واحدة فقط، وتُدار الحالة عبر `Rc` و`RefCell` و`Cell`، دون أي أقفال أو عمليات ذرّية في المسار الساخن.

يمكن للطبقات العليا كتابة `get` و`post` و`.await` كما في العملاء الشائعين، بينما يستمر المستوى السفلي بإعادة استخدام حقن الاتصالات أحادي النواة والاتصالات المتعددة المسارات؛ تُركَّب وسائط الخلفية باستخدام `AsyncFn` من Rust 2024، والسلسلة كاملة أحادية النوع وقت الترجمة دون توليد `Box<dyn ...>`.

## المميزات الأساسية

- نواة واحدة دون أقفال: نمذجة حقن الاتصالات وجدول التدفقات ونوافذ التدفق حسب ملكية الخيط، دون مشاركَة بين النوى.
- إعادة استخدام الاتصالات: تُسترجع اتصالات HTTP/1.1 الخاملة حسب الموقع، وبعد استنزاف استجابة `keep-alive` تُعاد إلى الحقن تلقائياً؛ اتصالات HTTP/2 تبقى مقيمة على مستوى الموقع وتُعاد استخدامها.
- تفاوض البروتوكول تلقائياً: يوفر TLS عبر `AlpnPolicy` كل من `h2` و`http/1.1`، وبعد المصافحة يُختار بين إعادة الاستخدام متعدد المسارات واتصال الرسالة عبر `alpn_protocol`؛ النص الصريح يدعم معرفة HTTP/2 مسبقة.
- رفع دون نسخ: يستخدم `.body_file(file, offset, len)` مسار `send_file` على اتصال صريح أو تفريغ نووي؛ على TLS في حالة المستخدم يعود تلقائياً للقراءة والتشفير، ولا يتجاوز حماية السجل أبداً.
- استقبال دون نسخ: يعيد `chunk_managed` في HTTP/2 كتل الإطارات المؤشرة مباشرةً؛ HTTP/1.1 ينسخ نسخة من نافذة القراءة في الاتصال ثم يعيد النافذة فوراً.
- وسائط أحادية النوع: `AsyncFn` و`Next` و`pipe` و`Middleware` تشكّل أنبوباً دون تغليف، وإعادة المحاولة والحد الأقصى وقت الانتظار ورأس المصادقة مضمّنة وقت الترجمة.
- حماية صارمة للرسائل: تُرفض مخاطر انتحال الطلب مثل تضارب `Content-Length` ووجود `Transfer-Encoding` و`Content-Length` معاً وobs-fold.
- JSON اختياري: يُستورد `sonic-rs` فقط عند تفعيل خاصية `json`، ولا توجد اعتمادية JSON في البناء الافتراضي.

## البدء السريع

المثال التالي يقابُل `examples/req_basic.rs`، يُشغّل خادم keep-alive على محاكي حتمي، ويوضّح على التوالي وسيط إعادة المحاولة ووسيط رأس المصادقة و`get`/`post` المحلي للخيط و`into_buf`.

```rust
//! عرض HTTP/1.1 يعمل على محاكي حتمي.
//!
//! يبدأ البرنامج بتشغيل خادم keep-alive داخل العملية، ويقصّ الاستجابة الأولى عمداً ليجد وسيط إعادة المحاولة عملاً،
//! ثم يرسل طلبات عبر العميل المُميَّز والدوال المريحة المحلية للخيط.
//! لا تُلمس أي محابس حقيقية، لذا يُنفَّذ فوراً على أي منصة.

use std::{
  cell::Cell,
  io::{Error as IoError, ErrorKind, Result as IoResult},
  net::Ipv4Addr,
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_req::{
  ClientBuilder, RetryCfg, bearer_auth_mid, get, header_mid, install_default_client, post,
  retry_mid,
};
use hio_tcp::TcpListener;
use hio_trait::{AsyncReadRent, AsyncWriteRent, Clock, DriverCfg};

/// الحد الأقصى للبايتات التي يقرأها خادم العرض في القراءة الواحدة.
const READ_CHUNK: usize = 4096;

/// جسم الاستجابة الذي يعيده الخادم بعد اكتمال الاتصال.
const BODY: &[u8] = b"hello from hio_req";

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("listener address");
    let first = Rc::new(Cell::new(true));
    let _server = spawn_local(async move {
      loop {
        let Ok((stream, _peer)) = listener.accept().await else {
          return;
        };
        let flag = Rc::clone(&first);
        drop(spawn_local(serve(stream, flag)));
      }
    });

    let clock: Rc<dyn Clock> = Rc::clone(&driver) as Rc<dyn Clock>;
    let client = ClientBuilder::new(Rc::clone(&driver))
      .with_clock(clock)
      .build()
      .expect("client");
    let url = format!("http://127.0.0.1:{}/demo", addr.port());

    // يواجه الطلب الأول استجابة مقطوعة، ويفتح وسيط إعادة المحاولة اتصالاً آخر فينجح.
    let resp = client
      .get(url.clone())
      .send_with(retry_mid(
        RetryCfg::new().with_delay(Duration::from_millis(1)),
      ))
      .await
      .expect("retried request");
    println!("retry status: {}", resp.status());
    let body = resp.into_buf().await.expect("retry body");
    println!("retry body: {}", String::from_utf8_lossy(body.as_slice()));

    // يضمن وسيط الرؤوس حقلًا في الطلبات العادية.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // يستخدم المسار المريح العميل الافتراضي المحلي للخيط.
    install_default_client(client);
    let body = get(url.clone())
      .header("x-demo", "convenience")
      .send()
      .await
      .expect("default get")
      .into_buf()
      .expect("default body");
    println!("default get: {}", String::from_utf8_lossy(body.as_slice()));

    let body = post(url)
      .body_buf(b"payload".as_slice())
      .send()
      .await
      .expect("default post")
      .into_buf()
      .expect("default post body");
    println!("default post: {}", String::from_utf8_lossy(body.as_slice()));

    // منشئ الوسيط مجرد قيمة عادية؛ هذا السطر يوضّح فقط بناء قيمة مساعدة للرؤوس دون احتفاظ بالعميل.
    let _mid = header_mid("x-example", "value");
  });
}

/// استمر في قراءة المزيد من البايتات إلى `buf`، وأرجع `false` عند نهاية الإدخال.
async fn fill<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> bool {
  let chunk = LocalBufMut::with_cap(READ_CHUNK);
  let (res, chunk) = stream.read(chunk).await;
  match res {
    Ok(0) => false,
    Ok(cnt) => {
      buf.extend_from_slice(&chunk.as_slice()[..cnt]);
      true
    }
    Err(_) => false,
  }
}

/// اقرأ رأس طلب وأرجع طوله.
async fn read_head<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> IoResult<usize> {
  loop {
    if let Some(pos) = buf.windows(4).position(|win| win == b"\r\n\r\n") {
      return Ok(pos + 4);
    }
    if !fill(stream, buf).await {
      return Err(IoError::from(ErrorKind::UnexpectedEof));
    }
  }
}

/// قدّم طلبات keep-alive؛ الاستجابة الأولى مقطوعة عمداً.
async fn serve<S: AsyncReadRent + AsyncWriteRent>(mut stream: S, first: Rc<Cell<bool>>) {
  let mut buf = Vec::new();
  loop {
    let Ok(head_end) = read_head(&mut stream, &mut buf).await else {
      return;
    };
    buf.drain(..head_end);
    if first.replace(false) {
      let _ = stream
        .write_all(LocalBuf::from_static(b"HTTP/1.1 200 OK\r\nContent-Len"))
        .await;
      return;
    }
    let mut out = format!(
      "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nX-Demo: yes\r\n\r\n",
      BODY.len()
    )
    .into_bytes();
    out.extend_from_slice(BODY);
    if stream
      .write_all(LocalBuf::copy_from_slice(&out))
      .await
      .0
      .is_err()
    {
      return;
    }
    let _ = stream.flush().await;
  }
}
```

## أعلام الميزات

لا تُفعَّل أي اعتمادية اختيارية افتراضياً.

- `json`: يُفعّل ترميز وفك ترميز `sonic-rs`، ويضيف `.json_body()` و`Response::json()` و`DefaultResponse::json()`.
- `tls`: يُفعّل `hio_tls` و`rustls`، ويضيف HTTPS وتفاوض ALPN و`ClientBuilder::with_tls_cfg`.
- `ktls`: فوق `tls`، يفرّغ طبقة سجل TLS إلى نواة Linux؛ بعد المصافحة لا يشغل الاتصال حالة TLS في حالة المستخدم؛ إذا لم تحمل النواة وحدة `tls` يُرجع تلقائياً لحالة المستخدم.

فعّلها عند الحاجة في اعتماديات `Cargo.toml`، مثلاً تفعيل JSON وTLS معاً: `features = ["json", "tls"]`.

## العميل

`ClientBuilder::new(driver)` يستقبل محفِّزاً ويُنتج `Client` قابل للنسخ؛ النسخ يزيد عدّاد المراجع مرة واحدة فقط، وجميع المقابض تشارك حقن الاتصالات والمدقّ وإعدادات TLS.

إعدادات شائعة:

- `with_timeout(Duration)`: المهلة الافتراضية للطلب كاملاً، يمكن تجاوزها لكل طلب عبر `.timeout()`.
- `with_pool_cfg(PoolCfg)`: حدود اتصالات الخامل لكل موقع وعالمياً، والعمر الخامل.
- `with_alpn(AlpnPolicy)`: `Http1Only` أو `Auto` أو `H2PriorKnowledge`.
- `with_default_header(name, value)`: يُضمن الحقل عند غياب الطلب له.
- `with_max_redirect(u32)`: الافتراضي 5؛ اجعله 0 لعدم متابعة التحويلات.
- `with_resolver(Resolver)`: يعوّض محلّل DNS الافتراضي.
- `with_clock(Rc<dyn Clock>)`: يعوّض الساعة المستخدمة لطوابع الخمول؛ مرّر المحفِّز المحاكي في الاختبارات الحتمية.
- `with_tls_cfg(ClientConfig)`: يستخدم إعداد rustls الذي بناه المستدعي؛ تبقى الترجمة متجاوزةً لـ`alpn_protocols` ومفعّلة لاستخراج مفاتيح التدفق.
- `with_root_cert(der)`: يضيف مرساة ثقة DER إلى الإعداد الافتراضي.

مجموعة شهادات الجذر في إعداد TLS الافتراضي فارغة؛ يجب على HTTPS تقديم مرساة ثقة أو إعداد كامل صراحةً، وإلا فشلت المصافحة لعدم القدرة على التحقق من شهادة الخادم.

```rust
// يقرأ system_root_li() مخزن شهادات المنصة ويعيد قائمة CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// يمكن أيضاً استدعاء .with_root_cert(der) فقط لإضافة مرساة ثقة واحدة.
let client = hio_req::ClientBuilder::new(driver.clone())
  .with_timeout(std::time::Duration::from_secs(30))
  .with_tls_cfg(tls_cfg)
  .build()?;

let resp = client
  .post("https://example.com/api")
  .header("accept", "application/json")
  .body_buf(b"payload".as_slice())
  .send()
  .await?;
```

يوفّر `Client` كل من `get` و`post` و`put` و`delete` و`head` و`request(method, url)`. جميع دوال `RequestBuilder` قابلة للسلسلة:

- `header(name, value)`: يضيف حقلًا، الاسم يُوحَّد إلى أحرف صغيرة.
- `body_buf(impl IoBuf)`: ينسخ البادئة المرئية كجسم في الذاكرة.
- `body_local(LocalBuf)`: ينقل الجسم ذاكرياً مباشرة دون نسخ.
- `body_file(file, offset, len)`: يستخدم مدى الملف كجسم الطلب.
- `timeout(Duration)`: يتجاوز مهلة هذا الطلب.
- `json_body(&T)`: يسلسل إلى جسم JSON ويضبط نوع المحتوى.
- `send()`: يُرسل عبر خط الأنابيب الافتراضي.
- `send_with(mid)`: يغلّف طبقة وسيط إضافية خارج `Client::execute`.
- `into_request()`: يحلّل URL فقط ويعيد `Request`، مريح لتكوين خدمات مخصصة.

يعرض `Response`:

- `status()`: `StatusCode` مع `is_success()` و`is_redirection()` و`is_client_error()` و`is_server_error()` و`is_informational()`.
- `header(name)`: يجد أول حقل بالاسم، دون حساسية لحالة الأحرف.
- `header_li()`: يعيد جميع عيّنات الحقول حسب ترتيب السلك.
- `chunk_managed()`: يعيد شريحة `LocalBuf` التالية، ويعيد `None` عند الانتهاء.
- `into_buf()`: يجمع جسم الاستجابة المتبقي في `LocalBuf` واحد.
- `json::<T>()`: يفكّ تشفير جسم الاستجابة المتبقي إلى JSON.

أنواع جسم الطلب ورمز الحالة هي `Body` و`Method` و`StatusCode` و`HeaderPair` على التوالي؛ `Method::custom` يتحقق من الطرق المخصصة حسب بنية token في RFC 9110.

## الوسائط

الوسائط مبنية على `AsyncFn`: الخدمة هي أي `AsyncFn(Request) -> Result<Response>`، والوسيط هو `AsyncFn(Request, Next<&S>) -> Result<Response>`. تجمّع `pipe` الاثنتين، و`Middleware` يغلّف النتيجة المجمعة، والسلسلة كاملة بلا توزيع ديناميكي.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

الوسيط الذي يحتاج لحفظ إعداد يستخدم `Mid`: دالة `run` تستقبل الخدمة الداخلية كمعامل عام، لذا لا تحتاج دوال المساعدة لتسمية أنواع خدمات محددة، وتبقى مكمّلة بشكل كامل.

- `retry_mid(RetryCfg)`: يعيد محاولة الطرق المقوّمة فقط؛ الافتراضي إعادة محاولة مرتين. يدعم `RetryCfg` كل من `with_max_retry` و`with_delay` و`with_backoff` و`with_retry_if`، والتحقق المدمج يغطي `UnexpectedEof` وإعادة تعيين الاتصال وأنبوب مكسور والحد الأقصى. الطلبات ذات أجسام غير قابلة لإعادة العرض (كالملفات المفتوحة) لا تُعاد محاولتها.
- `timeout_mid(Duration)`: مهلة المحاولة الواحدة، عند انتهاء المهلة يعيد `ReqError::Timeout`.
- `header_mid(name, value)`: يضمن الحقل عند غيابه.
- `bearer_auth_mid(token)`: يضمن `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` يستقبل وسيط `AsyncFn` خام، و`Middleware::with_mid` يستقبل منشئ `Mid`، ويمكن تبادلهما في سلسلة.

## العميل الافتراضي المحلي للخيط

`install_default_client(client)` يثبت عميلاً محدداً على الخيط الحالي، و`clear_default_client()` يمسح. بعد ذلك يمكن استدعاء الدوال الحرة مباشرة دون احتفاظ صريح بالعميل:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

تشمل الدوال الحرة `get` و`post` و`put` و`delete` و`head` و`request(method, url)`، وتعيد `DefaultRequestBuilder`، والإرسال يعطي `DefaultResponse`. تُحفَظ الخانة الافتراضية عبر `thread_local! { LazyCell<RefCell<Option<...>>> }`، ولا تُخصص عند عدم الاستخدام.

يحتاج هذا المسار المريح لمحو أنواع المحفِّزات المحددة، لذا كل استدعاء يغلّف future محلياً؛ العميل المُميَّز `Client` وخط أنابيب الوسائط كاملاً يبقيا دون تغليف. الإرسال دون عميل مثبّت يعيد `ReqError::NoDefaultClient`.

## إعادة استخدام الاتصالات وتفاوض البروتوكول

تُوضع اتصالات HTTP/1.1 في `ConnPool` حسب الموقع. عندما يُستنزف جسم الاستجابة بالكامل و`keep-alive` صالح، تُرجع الإيجار عبر `mark_reusable` إلى الحقن؛ الاتصالات المُتخلَّاة عنها مبكراً أو بخطأ البروتوكول أو انتهاء المهلة تُغلق مباشرة. خطاف الاسترداد بمعدل 1 هرتز على المنفِّذ ينظّف اتصالات الخمول منتهية الصلاحية؛ يمكن ملاحظة حالة الحقن عبر `Client::idle_conn_cnt()` و`idle_site_cnt()`.

تُخزَّن اتصالات HTTP/2 حسب الموقع في خريطة أحادية النواة؛ الطلبات المتعددة على نفس الاتصال كلٌّ منها يحتفظ بـ`H2Stream` مستقل. بعد استلام الاتصال `GOAWAY` أو فشل النقل أو الإغلاق، ستزيل المرة التالية من البحثه ويُنشئ واحداً عند الحاجة؛ للخريطة حد للمواقع، وعند التجاوز تُستبعد الاتصالات غير المتاحة أولاً.

عند اختيار البروتوكول:

- صريح مع `H2PriorKnowledge`: قسّم `TcpStream` مباشرةً وأرسل معرفة HTTP/2 مسبقة.
- صريح مع سياسات أخرى: استخدم HTTP/1.1.
- TLS: بعد المصافحة اقرأ ALPN؛ إذا اتفق على `h2` قسّم تدفق TLS إلى HTTP/2، وإلا استخدم HTTP/1.1.

إذا كان مضيف URL قيمة IPv4 أو IPv6 حرفية، اتصل مباشرة دون استعلام DNS؛ سائر المضيفات تُتعامل حسب RFC 8305 Happy Eyeballs v2: استعلامات AAAA وA متوازية، متداخلة حسب العائلة، اتصال جديد كل 250 ملي ثانية، أول نجاح يفوز ويلغي باقي المحاولات. فشل أو فراغ استعلام في عائلة لا يعيق الأخرى.

التحويلات افتراضياً بحد أقصى 5 قفزات، مع دعم 301 و302 و303 و307 و308. الطلبات غير المقوّمة في 303 و301/302 تتحول إلى `GET` ويُتخلّى عن الجسم، مع إزالة الحقول المصفّة لذلك الجسم؛ 307/308 تحافظ على الطريقة والجسم القابل لإعادة العرض، وغير القابل يعيد الاستجابة كما هي. `Location` النسبي يدمج حسب RFC 3986، مراجع `#fragment` فقط تحافظ على المسار وسلسلة الاستعلام الحاليين، التحويلات عبر النطاق تزيل `authorization` و`cookie` و`proxy-authorization` وقديم `host`. عند استنفاد القفزات يعيد `ReqError::TooManyRedirect`؛ ضبط `with_max_redirect` على 0 يعني عدم المتابعة وإرجاع استجابة `3xx` مباشرة.

## هيكل الوحدات

- `src/client.rs`: العميل والبنّاء والطلب والاستجابة والعميل الافتراضي وتوجيه البروتوكول.
- `src/mid.rs`: وسائط `AsyncFn` و`Next` و`pipe` و`Middleware` وإعادة المحاولة والحد الأقصى وزامن الحقول.
- `src/auth.rs`: تحليل URL وسلطة مضمّنة من 24 بايت.
- `src/pool.rs`: حقن اتصالات الخامل مُتحكَّم بها حسب الموقع والإجمالي وخطاف الاسترداد。
- `src/h1.rs`: مسح رسائل HTTP/1.1 وتحليل الرؤوس وفك ترميز الشرائح وترميز الطلبات.
- `src/hpack.rs`: جدول RFC 7541 الثابت، ترميز وفك ترميز Huffman القياسي، وجدول ديناميكي من 4 ك.ب.
- `src/h2.rs`: ترميز وفك ترميز إطارات RFC 9113، والتحكم في التدفق ثنائي الاتجاه، وآلة حالة التدفق وواجهة الاتصال.
- `src/error.rs`: `ReqError` موحّد مع تمرير شفاف لأخطاء الاعتماديات.
- `tests/client.rs`: حالات اختبار من طرف لآخر لـHTTP/1.1 وHTTP/2 ورفع الملفات والتحويل وJSON والوسائط والعميل الافتراضي وTLS.
- `tests/h2.rs`: حالات اختبار رجعية لترميز وفك ترميز HPACK وآلة حالة الإطارات والتحكم في التدفق والإلغاء والاستيقاظ.
- `tests/miri_mem.rs`: الإلغاء وإعادة محاولة الحزمة الناقصة وإلغاء مئة تدفق واسترداد إلى صفر وتدقيق كثافة ألف اتصال.

## الاختبارات

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

جزء المحاكاة في `tests/miri_mem.rs` يعمل تحت Tree Borrows وفحص المصدر الصارم في Miri؛ الجزء الحقيقي بالحلقة العائدة ينشئ ألف اتصال keep-alive على Linux وmacOS، ويظهر `ktls_cnt` و`user_tls_size` و`rss_delta_kb` و`kb_per_conn`، ويتحقق من عودة عدد المُصفِّفات إلى نقطة البداية. على Linux مع تفعيل `ktls` وتحميل النواة لـ`tls`، يجب أن يكون `ktls_cnt` بقيمة 1000 و`user_tls_size` بقيمة 0؛ وإلا يُرجع لتشفير TLS في حالة المستخدم، بحجم كل اتصال أقل من 2 ك.ب.
