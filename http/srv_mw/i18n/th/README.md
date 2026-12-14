[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![ภาษาจีนตัวย่อ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

มิดเดิลแวร์ HTTP ทั่วไปของ [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): IP ไคลเอนต์ที่เชื่อถือได้, CORS, การจำกัดขนาดบอดี้รีเควส และล็อกเวลาที่ใช้ในรีเควส

มิดเดิลแวร์อ่านเฉพาะเฮดเดอร์รีเควส ปลายฝั่งตรงข้ามของการเชื่อมต่อ และแอตทริบิวต์รีเควสเท่านั้น ไม่รับรู้การแบ่งเฟรม RPC คุกกี้ของอุปกรณ์ หรือรหัสยืนยัน ดังนั้นแอปพลิเคชันเซิร์ฟเวอร์ทั่วไปและเคอร์เนล RPC จึงใช้เลเยอร์ชุดเดียวกันได้

## ฟีเจอร์

- `RealIp` วิเคราะห์ที่อยู่ไคลเอนต์ตามลำดับจาก `CF-Connecting-IP`, `X-Real-IP` และค่าสุดท้ายของ `X-Forwarded-For` รองรับรูปแบบ `ip:port` และ `[ipv6]:port` จะอ่านเฮดเดอร์พร็อกซีก็ต่อเมื่อเปิดการเชื่อถืออย่างชัดเจนเท่านั้น เฮดเดอร์ค่าเดียวต้องปรากฏเพียงครั้งเดียวและวิเคราะห์เป็นค่าเต็มได้ หากมีค่าซ้ำหรือมีจุลภาคจะถูกระบุว่าไม่ถูกต้อง เฮดเดอร์ตัวแรกที่มีอยู่ตามลำดับข้างต้นจะถูกใช้วิเคราะห์แบบเอกสิทธิ์ หากไม่มีเฮดเดอร์ที่สอดคล้องหรือวิเคราะห์ไม่ได้ จะใช้ปลายฝั่งตรงข้ามของการเชื่อมต่อแทน หากต้องการวิเคราะห์เฮดเดอร์แยกต่างหากให้เรียกใช้ `RealIp::parse_head`
- `set_real_ip` เขียน `IpAddr` ที่วิเคราะห์แล้วลงในแอตทริบิวต์รีเควส ส่วน `real_ip_of` / `real_ip_of_attr` อ่านค่าและกลับไปใช้ปลายฝั่งตรงข้ามหากไม่พบ `Ip` ห่อหุ้มที่อยู่ให้เป็นค่ารีเควส
- `Cors` ตอบกลับ `204` สำหรับ `OPTIONS` preflight ที่มามี `Access-Control-Request-Method` พร้อมประกาศเมธอดและเฮดเดอร์ที่อนุญาต ส่วน `OPTIONS` ทั่วไปจะเข้าสู่ routing ตามปกติ `Cors::new` อนุญาตทุกแหล่งที่มาโดยค่าเริ่มต้นและไม่มาพร้อม credential ดังนั้น response จึงมีค่า `*` และไม่มีฟิลด์ credential credential จะเปิดใช้งานด้วย `with_credential(true)` อย่างชัดเจน หลังจากนั้น policy แบบ wildcard จะ echo แหล่งที่มาของ request กลับไปแทน `*` policy ที่ขึ้นกับแหล่งที่มาของ request จะส่ง `Vary: Origin` เสมอแม้ request จะไม่มีแหล่งที่มาก็ตาม `Origin` ที่ซ้ำกันจะถูกปฏิเสธ: ไม่เข้าร่วม preflight และไม่ echo กลับ `CorsOrigin` รองรับทุกแหล่งที่มา echo แหล่งที่มา และรายการตายตัว เฮดเดอร์ request โดยค่าเริ่มต้นอนุญาตเฉพาะ `content-type` เท่านั้น เฮดเดอร์อื่นต้องเพิ่มด้วย `allow_header` อย่างชัดเจน
- `BodyLimit` ปฏิเสธด้วย `413` เมื่อความยาวที่ระบุไว้หรือบอดี้รีเควสที่รับมาเกินขีดจำกัด
- `TraceLog` บันทึกเมธอด พาธ สถานะ ฝั่งตรงข้าม และเวลาที่ใช้ ผ่าน `log` บนเป้าหมาย `hio_srv_mw::trace` หากเป้าหมายไม่ได้เปิด `Info` จะไม่มีการวัดค่าใดๆ

## การใช้งาน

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
      // แหล่งที่มาที่ต้องใช้ข้อมูลประจำตัวและเฮดเดอร์รหัสยืนยันต้องได้รับอนุญาตอย่างชัดเจน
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

เลเยอร์เหล่านี้สามารถต่อเข้ากับรูทเตอร์ของ `hio_srv` โดยตรงได้เช่นกัน

`Ip` เชื่อมต่อเข้ากับเคอร์เนล RPC ผ่านตัวดึงค่า (extractor):

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## อินเทอร์เฟซ

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`, implement `Layer`
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: ฟังก์ชันเขียนและอ่านแบบมีประเภท; คีย์แอตทริบิวต์เป็นค่าคงที่ภายใน เก็บได้เฉพาะ `IpAddr` เท่านั้น
- `Ip`: `get` และฟิลด์ที่อยู่สาธารณะ; implement `hio_api_core::Extract` ฟังก์ชันธุรกิจรับค่าผ่าน `Ext<Ip>`
- `Cors` และ `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`。
- `BodyLimit`: `new`。
- `TraceLog`: `new`。
