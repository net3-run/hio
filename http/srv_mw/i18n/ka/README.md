[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ინგლისური](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![მარტივი ჩინური](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv)-ის საყოველთაო HTTP-შუამავალი: სანდო კლიენტის IP, CORS, მოთხოვნის სხეულის ზომის შეზღუდვა და მოთხოვნის შესრულების დროის ჟურნალირება.

შუამავალი მხოლოდ კითხულობს მოთხოვნის თავსართებს, კავშირის საპირისპირო მხარესა და მოთხოვნის ატრიბუტებს; ის არ იცნობს RPC-ის ჩარჩოების დანაწილებას, მოწყობილობის Cookie-ებსა და დადასტურების კოდებს, ამიტომ ჩვეულებრივმა სერვერულმა აპლიკაციებმა და RPC-ის ბირთვმა შეიძლება ერთი და იგივე ფენების ნაკრები გამოიყენონ.

## მახასიათებლები

- `RealIp` თანმიმდევრობით ანალიზებს კლიენტის მისამართს `CF-Connecting-IP`, `X-Real-IP` და `X-Forwarded-For` თავსართებიდან, მათ შორის ბოლო ელემენტიდან; მხარს უჭერს `ip:port` და `[ipv6]:port` ფორმატებს. პროქსის თავსართები კითხულობს მხოლოდ სანდოობის აშკარა ჩართვის შემთხვევაში; ერთმნიშვნელოვანი თავსართი უნდა გვხვდებოდეს ზუსტად ერთხელ და მთლიანად უნდა გაანალიზდეს — განმეორება ან მძიმეების არსებობა მის უარყოფას იწვევს. ზემოთ ჩამოთვლილი თანმიმდევრობით პირველი არსებული თავსართი მთლიანად ირჩევა ანალიზისთვის; თუ შესაბამისი თავსართი არ არსებობს ან მისი ანალიზი შეუძლებელია, საცავად იყენებს კავშირის საპირისპირო მხარეს. თავსართის ცალკე ანალიზისთვის გამოიყენეთ `RealIp::parse_head`.
- `set_real_ip` ანალიზებულ `IpAddr`-ს წერს მოთხოვნის ატრიბუტებში, ხოლო `real_ip_of` / `real_ip_of_attr` მას კითხულობს და საჭიროების შემთხვევაში კავშირის საპირისპირო მხარეს მიმართავს. `Ip` მისამართს მოთხოვნის მნიშვნელობად აფუძნებს.
- `Cors` `204` პასუხით პასუხობს წინასწარი `OPTIONS` მოთხოვნებს, რომლებიც შეიცავს `Access-Control-Request-Method`-ს, და აცხადებს დასაშვებ მეთოდებსა და მოთხოვნის თავსართებს; ჩვეულებრივი `OPTIONS` მოთხოვნები როგორც ჩვეულებრივ, მარშრუტიზატორში გადადის. `Cors::new` თავდაპირველად ნებისმიერ წყაროს უშვებს და სერტიფიკატებს არ იყენებს, ამიტომ პასუხი შეიცავს `*`-ს და სერტიფიკატთან დაკავშირებულ ველებს არ აქვს; სერტიფიკატები აშკარად ჩართავს `with_credential(true)`; ამის შემდეგ უნივერსალური პოლიტიკა `*`-ის ნაცვლად მოთხოვნის წყაროს დააბრუნებს. წყაროზე დაფუძნებული პოლიტიკა ყოველთვის აგზავნის `Vary: Origin`-ს, მაშინაც კი, თუ მოთხოვნას წყარო არ აქვს. განმეორებადი `Origin` უარყოფილ იქნება: ის არც წინასწარ შემოწმებაში მონაწილეობს და არც დაბრუნდება. `CorsOrigin` მხარს უჭერს ნებისმიერ წყაროს, წყაროს დაბრუნებასა და ფიქსირებულ სიას. მოთხოვნის თავსართებიდან თავდაპირველად მხოლოდ `content-type` არის ნებადართული; დანარჩენი თავსართები აშკარად ემატება `allow_header`-ით.
- `BodyLimit` `413` პასუხით უარყოფს მოთხოვნას, თუ მისი განცხადებული სიგრძე ან უკვე მიღებული სხეული შეზღუდვას აღემატება.
- `TraceLog` `log`-ის მეშვეობით ჟურნალში `hio_srv_mw::trace` მიზანზე აწერს მეთოდს, გზას, მდგომარეობას, საპირისპირო მხარესა და შესრულების დროს. თუ მიზანზე `Info` არ არის ჩართული, არაფერს ზომავს.

## გამოყენება

```rust
use hio::rt::current_net_core;
use hio_srv::{Router, Server};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

fn main() -> hio::IoResult<()> {
  let rt = hio::Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .get("/", || async { "hello" })
      .layer(RealIp::new().trusted())
      // სერტიფიკატებიანი წყაროები და დადასტურების კოდის თავსართები აშკარად უნდა იყოს ნებადართული
      .layer(
        Cors::new()
          .with_origin(CorsOrigin::Echo)
          .with_credential(true)
          .allow_header("c"),
      )
      .layer(BodyLimit::new(1024 * 1024))
      .layer(TraceLog::new());
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .serve(app)
      .await
  })
}
```

ეს ფენები ასევე შეიძლება პირდაპირ დაემატოს `hio_srv`-ის მარშრუტიზატორს.

`Ip` RPC-ის ბირთვში ინტეგრირდება ექსტრაქტორის მეშვეობით:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## ინტერფეისები

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; ასევე ახორციელებს `Layer`-ს.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: ტიპიზებული ჩაწერისა და წაკითხვის ფუნქციები; ატრიბუტის გასაღები შიდა მუდმივაა და მასში მხოლოდ `IpAddr` შეიძლება შეინახოს.
- `Ip`: `get` და მისამართის საჯარო ველები; ასევე ახორციელებს `hio_api_core::Extract`-ს, ხოლო ბიზნეს-ფუნქციები მას `Ext<Ip>`-ით იღებენ.
- `Cors` და `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
