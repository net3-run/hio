# hio_api

เฟรมเวิร์ก HTTP แบบรวม (HTTP/1.1, HTTP/2, HTTP/3) ที่ใช้รันไทม์อะซิงโครนัสเฉพาะเธรดของ hio ร่วมกับการเข้ารหัส/ถอดรหัสไบนารีแบบคอลัมน์ของ [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) รองรับแคชใบรับรองแบบไดนามิกและการประมวลผลแบบสตรีมเป็นชุด

คำขอ RPC ทั้งหมดใช้เมธอด PUT โดยอินพุต เอาต์พุต และข้อผิดพลาดทางธุรกิจใช้การเข้ารหัส icode ทั้งหมด คำขอเดียวรองรับการเรียกใช้แบบขนานหลายช่องทางและการส่งสตรีมจากเซิร์ฟเวอร์ พร้อมทั้งสแกนโดยอาศัยข้อตกลงล้วนๆ โดยไม่ใช้แมโครใดๆ เพื่อสร้าง enum แบบเพิ่มส่วนและโมดูลการเรียกใช้ฝั่งเบราว์เซอร์โดยอัตโนมัติ

## เป้าหมายการออกแบบ

- รวมเซิร์ฟเวอร์หลายโปรโตคอลเป็นหนึ่งเดียว: โดยค่าเริ่มต้นจะให้บริการ HTTP/1.1 และสามารถเปิดใช้งาน TLS, HTTP/2 และ QUIC/HTTP/3 ที่พัฒนาขึ้นเองทั้งหมดได้ตามความต้องการผ่านฟีเจอร์ต่างๆ พร้อมเปิดเผย abstraction ของการกำหนดเส้นทางและการตอบสนองแบบสตรีมที่สอดคล้องกัน
- สถาปัตยกรรมแบบไม่ใช้ล็อกเฉพาะเธรด: ยังคงใช้โมเดล event loop ที่แต่ละคอร์ถือครองแบบเอกสิทธิ์ของ hio โดยไม่มีการใช้ล็อกระหว่างคอร์, การดำเนินการแบบอะตอมมิก หรือการจัดกล่องแบบไดนามิกใน hot path และทำให้ middleware chain เป็นแบบ monomorphized ในขั้นตอนคอมไพล์
- การประมวลผลเป็นชุดและสตรีมหลายช่องทาง: รองรับการติดตั้ง middleware แยกต่างหากบนแต่ละเส้นทาง การเรียกใช้แบบขนานบนเส้นทางเดียวกันจะถูกจัดกลุ่มเป็นคำขอ PUT เพียงครั้งเดียว เซิร์ฟเวอร์จะประมวลผลแบบขนานและส่งกลับเป็นสตรีมตามลำดับการเสร็จสิ้นโดยใช้การแบ่งเฟรมอย่างชัดเจน ขณะเดียวกันก็รองรับการส่งข้อมูลอย่างต่อเนื่องจากเซิร์ฟเวอร์สำหรับการเรียกใช้เดียว
- กลไก Write-Head Barrier: ตัวสร้างโค้ดจะสแกนลายเซ็นของอินเทอร์เฟซในขั้นตอนคอมไพล์ว่ามี SetCookie หรือ SetHeader หรือไม่ และสร้าง RpcHandler::writes_head ขึ้นมา เซิร์ฟเวอร์จะชะลอการส่ง response header ออกไปจนกว่าการเรียกใช้ที่เขียน header ทั้งหมดจะเสร็จสิ้น เมื่อทุกอย่างพร้อมแล้วจึงจะรวม header และส่งต่อเป็นสตรีม
- การแคชใบรับรองแบบไดนามิกที่ไม่ใช้ล็อกในคอร์เดียว: โหลดและรวมคำขอที่มาพร้อมกันตาม SNI โดยใช้เมื่อจำเป็น รองรับการแชร์ wildcard และการเรียกกลับเมื่อหมดอายุ อินสแตนซ์แคชเดียวกันจะส่งค่ากำหนดเซิร์ฟเวอร์ TCP และ QUIC แยกกันตาม ALPN
- การสร้างโค้ดโดยอาศัยข้อตกลงล้วนๆ โดยไม่ใช้แมโคร: ใช้การวิเคราะห์ไวยากรณ์ของ Rust เพื่อสแกนไดเรกทอรีตามข้อตกลงและฟังก์ชัน asynchronous ที่เปิดเผย ดูแลรักษา enum ของฟังก์ชันและตัวกระจายที่ไม่ซ้ำหมายเลขเดิมแบบเพิ่มส่วน และสร้างโมดูล JS ที่ตัดโค้ดส่วนที่ไม่จำเป็นออกตามความต้องการพร้อมประกาศประเภทที่สมบูรณ์ตามมาตรฐาน [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js)
- การรวมชุดอัตโนมัติแบบไม่รบกวนและการลองใหม่ด้วย CAPTCHA: รันไทม์ของเบราว์เซอร์จะจัดกลุ่มคำขอโดยอัตโนมัติผ่าน micro-task ตามเส้นทาง การเรียกใช้แบบสตรีมของเซิร์ฟเวอร์จะถูกส่งแยกต่างหากและรองรับการยกเลิก เมื่อพบรหัสสถานะ CAPTCHA จะไม่รวมหน้าต่างป๊อปอัป แต่จะลองส่งใหม่ทีละการเรียกใช้โดยส่งข้อมูลรับรองกลับผ่าน request header
- การรีสตาร์ทแบบไม่ขัดจังหวะและการหยุดทำงานอย่างสง่างาม: รวม ShutdownFlag เพื่อจัดการการหยุดทำงานและรอให้คิวว่าง สำหรับ Linux มีกระบวนการรีสตาร์ทแบบ hot-restart ที่ไม่ทำให้แพ็กเก็ตสูญหายโดยทำงานร่วมกับ systemd ซึ่งครอบคลุมทั้งการย้ายสถานะ TCP และการกำหนดเส้นทางในเคอร์เนลของ QUIC ที่ใช้การเข้ารหัส DCID

## การแบ่งส่วนโมดูล

ไดเรกทอรี api จะเก็บเฉพาะชุดเครื่องมือ RPC ชั้นบนเท่านั้น:

- api/core (hio_api_core): เคอร์เนลการประมวลผลแบบสตรีมเป็นชุดที่ใช้ icode กำหนดการแบ่งเฟรมการตอบสนองอย่างชัดเจน, รหัสสถานะ State, บริบทคำขอ Ctx และการอ่านแอตทริบิวต์, แคชตัวดึงข้อมูลในชุดเดียวกัน, Write-Head Barrier ของ RpcHandler::writes_head และ StreamTx
- api/cookie (hio_api_cookie): middleware สำหรับ Cookie ของอุปกรณ์และตัวดึงข้อมูล DeviceId โดย i Cookie หนึ่งตัวจะบรรจุตัวระบุความยาวคงที่และวันที่ออกให้
- api/captcha (hio_api_captcha): ตัวดึงข้อมูลรับรองสำหรับการลองใหม่ด้วย CAPTCHA ทำการถอดรหัส base64url ที่ไม่มีการเติมข้อมูลจาก header c
- api/gen (hio_api_gen / hio-api-gen): เครื่องมือบรรทัดคำสั่งสำหรับการสแกนไวยากรณ์ Rust และการสร้างโค้ด วิเคราะห์พารามิเตอร์ด้วย clap_args ส่งผลลัพธ์เป็น enum Func ที่เสถียรและเพิ่มส่วนได้, ตัวกระจายฝั่งเซิร์ฟเวอร์, โมดูลเข้ารหัส/ถอดรหัสฝั่ง front-end และประกาศประเภท
- api/js: รันไทม์ฝั่งเบราว์เซอร์ในรูปแบบ _.js มีคิวจัดกลุ่มอัตโนมัติด้วย micro-task, การวิเคราะห์การแบ่งเฟรมแบบสตรีม, การลองใหม่แบบแยกส่วนสำหรับ CAPTCHA และฮุคสำหรับรหัสสถานะ

## หลักสรีรศาสตร์ของฝั่ง back-end

### การกำหนดอินเทอร์เฟซโดยอาศัยข้อตกลงล้วนๆ และไม่ใช้แมโคร

อ้างอิงข้อตกลงของไดเรกทอรีจาก [hpc](https://github.com/i18n-site/hpc) โดยสแกนโมดูลย่อยที่เปิดเผยในไดเรกทอรีรากเพื่อใช้เป็นกลุ่มเส้นทางที่สอดคล้องกัน ฟังก์ชัน asynchronous ที่เปิดเผยภายในโมดูลย่อยจะถูกเปิดเผยเป็นอินเทอร์เฟซโดยตรง โดยไม่จำเป็นต้องใส่แมโครสำหรับกระบวนการบนฟังก์ชันทางธุรกิจ

ตัวอย่างการจับคู่ไดเรกทอรี:

- pub mod pub_api ใน api/mod.rs จะถูกเปิดเผยเป็นโมดูลเส้นทาง gen::pub_api
- pub async fn signin ใน api/auth.rs จะถูกเปิดเผยเป็นอินเทอร์เฟซภายใต้กลุ่มนั้น

พารามิเตอร์จะถูกจำแนกโดยอัตโนมัติตามประเภทในขั้นตอนวิเคราะห์ไวยากรณ์:

- พื้นฐานของเฟรมเวิร์กและตัวจัดการ ซึ่งรวมถึง &Ctx, SetCookie, SetHeader และ StreamTx จะไม่ถูกรวมอยู่ในรายการพารามิเตอร์ของ front-end
- ตัวดึงข้อมูลจะประกาศผ่าน Ext ทั้งหมด เช่น Ext(user): Ext<AuthUser> สำหรับประเภททางธุรกิจให้ระบุเส้นทางเต็ม เช่น Ext<hio_srv_mw::Ip>, Ext<hio_api_cookie::DeviceId> ซึ่งจะถูกดึงโดยอัตโนมัติจากบริบทของเซิร์ฟเวอร์
- พารามิเตอร์ที่เหลือทั้งหมดจะถูกจับคู่เป็นอินพุตของการเรียกใช้ฝั่ง front-end ตามลำดับที่ประกาศ และส่งทั้งหมดในรูปแบบการเข้ารหัส icode

ตัวอย่างการเขียนฟังก์ชันทางธุรกิจ:

```rust
use hio_api_core::{Ext, Result, SetCookie, State, StreamTx};
use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct User {
  pub id: u64,
  pub name: String,
}

#[derive(Encode, Decode)]
pub enum SigninErr {
  BadPassword,
  Locked,
}

// การเรียกใช้แบบตัวแปรเดียว: สามารถละเว้นพารามิเตอร์ generic ตัวที่สองได้เมื่อไม่จำเป็นต้องกำหนดประเภทข้อผิดพลาดเอง
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// ตัวดึงข้อมูลที่กำหนดเองและข้อผิดพลาดทางธุรกิจแบบ strong-typed
pub async fn profile(
  user: Ext<AuthUser>,
  ip: Ext<hio_srv_mw::Ip>,
) -> Result<User, SigninErr> {
  let _ = ip;
  Ok(User {
    id: user.id,
    name: user.name,
  })
}

// อินเทอร์เฟซสำหรับเขียน response header: หากลายเซ็นมี SetCookie หรือ SetHeader จะถูกทำเครื่องหมายเป็น true ใน writes_head ของโค้ดที่สร้างขึ้น
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // คืนค่ารหัสสถานะ CAPTCHA พร้อม payload challenge ที่เป็นทางเลือก
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // ข้อผิดพลาดทางธุรกิจจะถูกแปลงเป็นเฟรมข้อผิดพลาดแบบ strong-typed โดยอัตโนมัติผ่าน ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// การส่งสตรีมจากเซิร์ฟเวอร์: ส่งรายการต่างๆ อย่างต่อเนื่องผ่าน StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // เมื่อฝั่ง client ตัดการเชื่อมต่อ send จะคืนค่าข้อผิดพลาด ให้หยุดทำงานทันทีและปล่อย task ที่อยู่ upstream
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### ตัวดึงข้อมูลและแคชในชุดเดียวกัน

การเรียกใช้แบบขนานในชุดเดียวกันจะแชร์บริบทคำขอ Ctx ร่วมกัน หลังจากที่ตัวดึงข้อมูลที่กำหนดเอง implement Extract แล้ว ข้อมูลจะถูกแคชไว้ในบริบทเฉพาะเธรดโดยใช้ TypeId ภายในชุดเดียวกัน เพื่อหลีกเลี่ยงการตรวจสอบสถานะการล็อกอินหรือฐานข้อมูลซ้ำๆ ในการเรียกใช้ย่อยแบบขนานหลายครั้ง

```rust
use hio_api_core::{Ctx, Extract, Result, State};

pub struct AuthUser {
  pub id: u64,
  pub name: String,
}

impl Extract for AuthUser {
  async fn from_ctx(ctx: &Ctx) -> Result<Self> {
    let device = ctx.extract::<hio_api_cookie::DeviceId>().await?;
    let Some(user) = load_session(device.bin()).await? else {
      // ยุติการเรียกใช้ย่อยปัจจุบันทันทีด้วยรหัสสถานะของเฟรมเวิร์ก
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Write-Head Barrier และการประมวลผลแบบขนาน

response header ของ HTTP จะต้องถูกส่งออกก่อนที่จะมีการส่ง response body chunk แรก มิฉะนั้นเซิร์ฟเวอร์จะไม่สามารถส่ง Set-Cookie เพิ่มเติมได้

ตัวสร้างโค้ดจะสร้าง RpcHandler::writes_head(&self, func_id: u32) -> bool ตามลายเซ็นของฟังก์ชันทางธุรกิจ เซิร์ฟเวอร์จะสลับโหมดการส่งออกตามว่าในชุดนั้นมีการเรียกใช้ที่เขียน header หรือไม่:

- สำหรับชุดปกติที่ไม่มีอินเทอร์เฟซเขียน header middleware ชั้นนอกจะส่ง response header ของ HTTP ออกทันทีหลังจากเขียน header เสร็จสิ้น ส่วนการเรียกใช้ย่อยจะประมวลผลแบบขนานและส่งกลับเป็นเฟรมตามลำดับที่เสร็จสิ้น
- เมื่อบาทช์มีอินเทอร์เฟซเขียนหัวอยู่ การเรียกย่อยทั้งหมดจะยังคงเริ่มทำงานพร้อมกันแบบ concurrent แต่จะระงับการ flush HTTP response header ไว้จนกว่าอินเทอร์เฟซเขียนหัวทั้งหมดจะสิ้นสุดลง เฟรมการเรียกแบบปกติที่เสร็จก่อนจะถูกเก็บไว้ใน memory buffer เมื่ออินเทอร์เฟซเขียนหัวตัวสุดท้ายเสร็จหรือออกก่อนกำหนด จะรวม response header แล้วส่งหัวทันที จากนั้นล้าง buffer และกลับไปใช้การส่งแบบ stream โดยตรง

### การกำหนดเส้นทาง มิดเดิลแวร์ และการเริ่มต้น

การกำหนดเส้นทางใช้การประกอบแบบ generic เชื่อมเป็นโซ่ รองรับทั้ง HTTP route แบบปกติและ batch route แบบกลุ่มที่ทำงานร่วมกันได้ route และมิดเดิลแวร์ทั้งหมดถูกประกอบเป็น singleton ในตอน compile ไม่มี overhead จากการกระจายงานแบบไดนามิก เลเยอร์จะห่อหุ้มจากในสู่นอกตามลำดับการลงทะเบียน โดยเลเยอร์ที่ลงทะเบียนทีหลังจะอยู่ด้านนอกสุดและได้รับ request ก่อน

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // กลุ่มสาธารณะ: ติดตั้งมิดเดิลแวร์อุปกรณ์ identifier Cookie
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // กลุ่มตรวจสอบสิทธิ์: สามารถติดตั้งมิดเดิลแวร์แยกต่างหากตามความจำเป็นก่อนแล้วจึงรวมเข้ากับเส้นทางหลัก
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // HTTP route แบบปกติ
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // มิดเดิลแวร์ชั้นนอกส่วนกลาง
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // อุปกรณ์ Cookie ข้ามโดเมนต้องเปิดใช้ credentials อย่างชัดเจน
        .with_credential(true)
        // header สำหรับลองใหม่ด้วย CAPTCHA ต้องได้รับอนุญาตอย่างชัดเจน
        .allow_header(CAPTCHA_HEADER),
    )
    .layer(BodyLimit::new(1024 * 1024))
    .layer(TraceLog::new());

  Server::bind("0.0.0.0:443")?
    .with_tls(tls_cfg)
    .with_ctrl_c()
    .serve(app)
    .await
}
```

ระดับล่าง hio_srv::Server มีจุดเข้าใช้งานที่ชัดเจนสำหรับไดรเวอร์คือ Server::on(core, addr) และ Server::with_listener(listener) เมื่อเปิดใช้งาน feature h3 สามารถใช้ with_alt_svc และ serve_h3(app, h3_cfg) เพื่อให้บริการ HTTP/1.1, HTTP/2 และ HTTP/3 พร้อมกันบนพอร์ตเดียวกัน โดยใช้ route, มิดเดิลแวร์ และสัญญาณการหยุดทำงานชุดเดียวกัน

### มิดเดิลแวร์และเครื่องมือสำหรับ request

อ้างอิงจาก [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) และ [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) สรุปเป็นมิดเดิลแวร์และตัวสกัดแบบ thread-local อุปกรณ์ Cookie จัดให้โดย `hio_api_cookie` มิดเดิลแวร์ HTTP ทั่วไปจัดให้โดย `hio_srv_mw` ส่วนข้อมูลรับรอง CAPTCHA จัดให้โดย `hio_api_captcha`:

- CookieI: ใช้เพียง i Cookie ตัวเดียว โดยมีค่าเป็นอุปกรณ์ identifier ขนาด 16 ไบต์บวกวันที่ออกที่มีความยาวคงที่ 4 ตัวอักษร หากไม่มีหรือไม่ถูกต้อง จะสร้างไบต์สุ่มแล้วเข้ารหัสเป็น base64url เพื่อส่งออกไป พร้อมคุณสมบัติ HttpOnly, Secure, Path=/, Partitioned และกำหนดอายุสูงสุด 400 วัน
- การต่ออายุอัตโนมัติ: หากวันที่ออกเกินช่วงเวลาต่ออายุประมาณ 12 วันโดยค่าเริ่มต้น หรืออยู่ในอนาคต จะส่ง i เดิมอีกครั้งพร้อมอัปเดตวันที่ออก request ที่อยู่ภายในช่วงเวลาดังกล่าวจะไม่เขียน response header พร็อกซีที่ขอบจะใช้ 22 ตัวอักษรแรกเป็นคีย์ route ที่เสถียร
- นโยบายโดเมน: โดยค่าเริ่มต้นใช้ CookieDomain::AUTO_TLD เพื่อสกัดแท็กโดเมนหลักจาก Host ของ request (สามารถปรับจำนวนแท็กได้ด้วย with_tld_level) นอกจากนี้ยังรองรับ CookieDomain::fixed สำหรับระบุโดเมนคงที่ หรือ CookieDomain::HOST_ONLY ซึ่งมีผลเฉพาะกับ Host ปัจจุบันเท่านั้น
- RealIp: โดยค่าเริ่มต้นจะไม่เชื่อถือ header ของ request ที่มาจากพร็อกซี เมื่อเรียกใช้ .trusted() จะวิเคราะห์ที่อยู่จริงของไคลเอนต์ตามลำดับความสำคัญ CF-Connecting-IP, X-Real-IP, X-Forwarded-For หากไม่พบหรือไม่ได้เปิดใช้งานการเชื่อถือ จะกลับไปใช้ที่อยู่ของปลายทางที่เชื่อมต่อ
- CaptchaToken: อ่านข้อมูลรับรอง CAPTCHA ที่เข้ารหัส base64url จาก header c ของ request ที่ลองใหม่ แล้วฉีดเข้าไปใน context เพื่อให้อินเทอร์เฟซตรวจสอบ
- Cors: รองรับ CorsOrigin::Any, CorsOrigin::Echo และ CorsOrigin::Fixed โดยจะดักจับ OPTIONS preflight อัตโนมัติและส่งคืน 204; โดยค่าเริ่มต้นจะอนุญาตเฉพาะ content-type ส่วน header ของ CAPTCHA จะถูกเพิ่มผ่าน allow_header(hio_api_captcha::CAPTCHA_HEADER)
- BodyLimit: ตรวจสอบขีดจำกัดขนาดไบต์ของ request body ในขั้นตอนมิดเดิลแวร์ หากเกินจะส่งคืน 413 Payload Too Large
- TraceLog: เมื่อเปิดใช้งาน Info log target ที่เกี่ยวข้อง จะบันทึก method, path, status code, ที่อยู่ปลายทาง และเวลาที่ใช้ในหน่วยไมโครวินาทีของแต่ละ request

## โปรโตคอลระดับล่างและรหัสสถานะ

### การแบ่งเฟรมของ request และ response

method ของ request จะคงที่เป็น PUT และ request body จะเป็น CallLi ที่เข้ารหัส icode เพียงหนึ่งเดียว:

- id_li: รายการหมายเลขลำดับการเรียก ซึ่งภายในบาทช์เดียวกันจะไม่มีหมายเลขซ้ำ
- func_li: รายการหมายเลข enum ของฟังก์ชัน
- arg_li: รายการไบต์ที่เข้ารหัส icode ของพารามิเตอร์ขาเข้าที่สอดคล้องกัน

response จะส่งคืน HTTP 200 และใช้การแบ่งเฟรมด้วยความยาวที่ชัดเจนภายใน DATA stream ของ HTTP/1.1 Transfer-Encoding: chunked หรือ HTTP/2, HTTP/3 ซึ่งการวิเคราะห์จะแยกออกจากขอบเขตการแบ่งแพ็กเก็ตของระดับการส่งข้อมูล:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

ภายในบาทช์เดียวกัน call_id ที่แตกต่างกันจะถูกเขียนกลับตามลำดับที่เสร็จจริง ส่วนอินเทอร์เฟซแบบ stream ของฝั่งเซิร์ฟเวอร์จะส่ง StreamItem หลายเฟรมต่อเนื่องสำหรับ call_id เดียวกัน และส่ง StreamEnd หรือเฟรมข้อผิดพลาดเป็นลำดับสุดท้าย เมื่อ call_id เป็น 0 หมายถึงข้อผิดพลาดระดับเฟรมเวิร์กของทั้งบาทช์ เช่น การถอดรหัสล้มเหลวทั้งหมด หรือจำนวนหรือขนาดเกินขีดจำกัด

### นิยามรหัสสถานะ

ระดับล่างใช้ u8 แทนสถานะของการเรียกแต่ละครั้ง โดยเฟรมเวิร์กสงวนความหมายดังต่อไปนี้:

- Ok: การเรียกแบบ unary สำเร็จ payload เป็นไบต์ icode ของค่าที่ส่งคืน
- StreamItem: การส่งข้อมูลแบบ stream หนึ่งรายการ payload เป็นไบต์ icode ของประเภทรายการ
- StreamEnd: การส่งแบบ stream สิ้นสุดลงอย่างปกติ payload ว่างเปล่า
- Err: ชั้นธุรกิจส่งคืนข้อผิดพลาด payload เป็นไบต์ icode ของประเภทข้อผิดพลาดของอินเทอร์เฟซ
- Captcha: ต้องการการยืนยันว่าเป็นมนุษย์ payload เป็นข้อมูลความท้าทาย CAPTCHA ที่เป็นทางเลือก
- NeedSignin: ยังไม่ได้ล็อกอินหรือสถานะการล็อกอินหมดอายุ
- NoPermission: สิทธิ์ไม่เพียงพอ
- RateLimit: ถูกจำกัดอัตราการเรียก
- MissFunc: หมายเลขฟังก์ชันไม่มีอยู่จริงหรือถูกยกเลิกการใช้งานแล้ว
- ArgsInvalid: การถอดรหัส request body, พารามิเตอร์ขาเข้า หรือ header ของ CAPTCHA ล้มเหลว
- BatchLimit: จำนวนการเรียกหรือขนาด payload ของบาทช์เดียวเกินขีดจำกัดสูงสุด
- Internal: ข้อผิดพลาดภายในที่เซิร์ฟเวอร์ไม่ได้คาดการณ์ไว้
- MiddlewareErr: มิดเดิลแวร์ปฏิเสธหรือทำงานล้มเหลว

### กลไกการลองใหม่ด้วย CAPTCHA

เมื่อการเรียกย่อยแบบ concurrent หลายรายการกระตุ้น Captcha พร้อมกัน ฝั่ง front-end จะไม่รวมหน้าต่าง CAPTCHA เข้าด้วยกัน แต่จะเรียกใช้ฟังก์ชัน CAPTCHA แบบ asynchronous ที่ผู้ใช้ลงทะเบียนไว้สำหรับแต่ละ call_id แยกกัน หลังจากได้รับข้อมูลรับรองแล้ว จะส่ง request PUT ใหม่อีกครั้งโดยส่งข้อมูลรับรองที่เข้ารหัส base64url ผ่าน HTTP request header c ไปยังเซิร์ฟเวอร์โดยตรง

## การสร้างโค้ดและการพัฒนาแบบเพิ่มส่วน

### การสแกนและพารามิเตอร์คำสั่ง

เครื่องมือ command-line ใช้ clap_args ในการวิเคราะห์พารามิเตอร์ และสแกนโมดูลและฟังก์ชันที่เปิดเผยภายในไดเรกทอรีซอร์สโค้ดที่ระบุ:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- พารามิเตอร์ตำแหน่ง: ไดรเรกทอรีซอร์สโค้ด Rust API (ต้องมี mod.rs หรือ lib.rs)
- --rs: ไดเรกทอรีปลายทางสำหรับส่งออก enum, การผูก route และตัวกระจายที่สร้างขึ้นใน Rust
- --js: โฟลเดอร์ผลลัพธ์สำหรับ encode/decode, ฟังก์ชันอินเทอร์เฟส และการประกาศชนิดข้อมูลของ front-end
- --runtime: เส้นทางนำเข้า front-end runtime ในโค้ดที่สร้าง ค่าเริ่มต้นคือ ./_.js
- --icode-pkg: ชื่อแพ็กเกจ runtime พื้นฐาน icode ที่นำเข้าในโค้ดที่สร้าง ค่าเริ่มต้นคือ @i18n.site/icode
- --bigint-type: แมป alias ชนิดข้อมูลที่ระบุให้ใช้การ encode/decode แบบ BigInt (u64n หรือ i64n) รองรับคั่นด้วยจุลภาคหรือส่งซ้ำ

### การสร้างลำดับเลขที่เสถียรแบบอินครีเมนต์และโครงสร้างพารามิเตอร์อินพุต

ทุกครั้งที่สแกนจะอ่านไฟล์ที่สร้างไว้เดิมก่อน แล้วจัดแนวเลขลำดับตามชื่อฟังก์ชันเต็ม; ฟังก์ชันใหม่ได้รับเลขลำดับต่อ, ฟังก์ชันที่ถูกลบจะคงเลขลำดับเป็นช่องว่างในคอมเมนต์และไม่มีการนำกลับมาใช้ใหม่, หากนำฟังก์ชันชื่อเดิมกลับมาในภายหลังจะยังใช้เลขลำดับเดิม เพื่อรับรองความเข้ากันได้ของโปรโตคอลระหว่างเวอร์ชันในช่วงการ배포แบบค่อยเป็นค่อยไปและการรีสตาร์ทแบบร้อน:

```rust
// DON'T EDIT , GEN BY hio_api_gen

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Func {
  PubInfo = 1,
  // PubLegacy = 2,
  AuthSignin = 3,
  AuthComplete = 4,
}
```

สำหรับพารามิเตอร์อินพุตของฟังก์ชันธุรกิจนอกเหนือจากพารามิเตอร์เฟรมเวิร์ก จัดการอัตโนมัติตามกฎต่อไปนี้:

- เมื่อไม่มีพารามิเตอร์ธุรกิจเลย จะส่ง payload ว่างโดยตรงโดยไม่สร้าง struct เพิ่มเติม
- เมื่อพารามิเตอร์ธุรกิจเพียงตัวเดียวเป็น struct แบบกำหนดเองอยู่แล้ว ให้ใช้ struct นั้นโดยตรง
- พารามิเตอร์อินพุตแบบสเกลาร์ คอนเทนเนอร์ หรือ enum ตัวเดียว รวมถึงฟังก์ชันพารามิเตอร์หลายตัว จะถูกสร้าง struct อินพุตแบบซ่อนอัตโนมัติในไฟล์ที่สร้าง เพื่อรองรับ icode metadata trailing annotation ซึ่งทำให้สามารถเพิ่มพารามิเตอร์แบบไม่บังคับในตำแหน่งท้ายได้โดยไม่ทำลายความเข้ากันได้กับไคลเอนต์เวอร์ชันเดิม
- หากฟังก์ชันธุรกิจรับพารามิเตอร์เป็น &str หรือ &[u8] struct อินพุตที่สร้างจะรองรับ lifetime parameter และยืม decode จาก buffer คำขอแบบ zero-copy; พารามิเตอร์ Option ต่อเนื่องในตำแหน่งท้ายจะได้รับการติดเครื่องหมายค่าเริ่มต้น icode อัตโนมัติ

### การติดตามและตรวจสอบความเข้าถึงได้ของชนิดข้อมูล

ตัวสแกนเริ่มต้นจากชนิดข้อมูลรากของอินเทอร์เฟสที่แต่ละ route เผยออก แล้วติดตามตามพารามิเตอร์อินพุต ค่าส่งคืน รายการ StreamTx และข้อผิดพลาดธุรกิจลงไปยัง struct, enum และ alias ชนิดข้อมูลที่อ้างอิงข้ามโมดูลและ workspace:

- สร้างเฉพาะชนิดข้อมูลที่อินเทอร์เฟสเข้าถึงได้จริง โครงสร้างข้อมูลภายในแบบ private ไม่ถูกเปิดเผยไปยัง front-end
- Generic struct จะถูกขยายแบบ monomorphize ตามค่าพารามิเตอร์จริงของอินเทอร์เฟส; alias ชนิดข้อมูลถูกทะลุแมปอัตโนมัติ
- ซิงค์คุณสมบัติ skip และ default ค่าคงที่บนฟิลด์; หากค่าเริ่มต้นมีนิพจน์ซับซ้อนที่ไม่สามารถประเมินค่าได้ ณ ฝั่งสแตติก จะรายงานข้อผิดพลาดในขั้นตอนการสแกน
- สำหรับชนิดข้อมูลจำนวนเต็มที่ต้องการความแม่นยำเต็ม 64 บิต รองรับการใช้งาน --bigint-type ในการแมป alias ที่ระบุให้ใช้การ encode/decode แบบ BigInt เพื่อหลีกเลี่ยงการสูญเสียความแม่นยำของ floating-point double ในเบราว์เซอร์
- หากชนิดข้อมูลที่กำหนดเองที่เข้าถึงได้ขาด derive Encode หรือ Decode ของ icode จะระบุตำแหน่งเส้นทางไฟล์และรายงานข้อผิดพลาดโดยตรงในขั้นตอนการสแกน

### โครงสร้างผลลัพธ์ JS และการส่งต่อคอมเมนต์

อ้างอิงสไตล์การคอมไพล์สแตติกของ [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) สร้างโค้ด front-end ด้วย Rust ล้วน ไม่ต้องพึ่ง runtime ของ Node หรือ Bun บน host:

- Struct และ tuple ใช้การแทนด้วย position array แบบกระชับ ในขั้นตอนคอมไพล์จะแยก combinator พื้นฐานที่ถูกใช้ซ้ำไปยัง _e.js และ _d.js ที่แชร์ร่วมกัน ชนิดข้อมูลที่มี signature เดียวกันจะถูก re-export ซ้ำอัตโนมัติ ทำงานร่วมกับ bundler แบบ tree-shaking ตามความจำเป็น
- สร้าง object ค่าคงที่ดัชนีฟิลด์ของ struct แบบซิงค์ รองรับทั้งการ destructuring แบบ array และการเข้าถึงฟิลด์ตามชื่อผ่านดัชนีค่าคงที่ โดยไม่เพิ่ม overhead ของ wrapper object
- Enum แบบไม่มี payload สร้าง object ค่าคงที่จำนวนเต็มแบบมีชื่อ; enum แบบมี payload สร้าง discriminated tuple union; enum และ struct ของข้อผิดพลาดธุรกิจจะถูกจับคู่กับ error decoder ของการเรียกใช้ที่ตรงกันอัตโนมัติ
- แต่ละไฟล์อินเทอร์เฟสนำเข้า call primitive พื้นฐานจาก ./_.js จับคู่เลขลำดับฟังก์ชัน, encoder พารามิเตอร์อินพุต, decoder พารามิเตอร์เอาท์พุต และ error decoder อัตโนมัติ
- สร้างไฟล์ declaration .d.ts แบบสมบูรณ์พร้อมกัน ใช้ named tuple ของ TypeScript เพื่อคงชื่อฟิลด์ทั้งหมด, ชนิดข้อมูลของค่าคงที่ดัชนีฟิลด์ และนิยาม variant ของ enum
- ดึงคำชี้แจงเอกสารจาก source code Rust ส่งต่ออัตโนมัติไปยังฟังก์ชัน, พารามิเตอร์, struct, ฟิลด์ และ variant ของ enum ในไฟล์ .js และ .d.ts ที่สร้าง

## Ergonomics ของ Front-end

### การตั้งค่า Runtime

Front-end runtime ./_.js ส่งออก State, StatusError และ hook การตั้งค่า environment ที่ระบุ:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// กำหนด base address ของอินเทอร์เฟสหรือ route prefix
setBase('/api')

// เชิงตัวเลือก: ปรับขีดจำกัดการรวม batch (ค่าเริ่มต้นสูงสุด 64 รายการ, 256 KiB ต่อ 1 batch)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// ลงทะเบียน logic พังโวล captcha แบบ async แต่ละครั้งที่ถูกกระตุ้นจะเรียกใช้แยกกัน ไม่มีการรวมเข้าด้วยกัน
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// ลงทะเบียน global status code hook ค่าส่งคืนใช้สำหรับเลิก subscribe ได้
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### การเรียกใช้ธุรกิจและการรวม batch อัตโนมัติ

ฟังก์ชัน front-end ที่สร้างทำงานเหมือน async function ทั่วไป ใน runtime จะรักษา queue ที่รอส่งตาม route และรองรับการส่ง signal และ headers ผ่านพารามิเตอร์แบบไม่บังคับในตำแหน่งสุดท้าย:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// การเรียกใช้ที่ส่งไปยัง route เดิมภายใน event loop เดียวกันจะถูกรวมผ่าน microtask เป็น PUT ครั้งเดียวอัตโนมัติ
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// สามารถเข้าถึงฟิลด์ได้ผ่าน destructuring หรือ struct index constant โดยไม่มี wrapper object เพิ่มเติม
const [uid, name] = user
console.log(uid, name, user[User.name])

// ข้อผิดพลาดธุรกิจแบบ strong type ถูกริบรหัสและ throw ออกอัตโนมัติ
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('รหัสผ่านไม่ถูกต้อง')
  }
}

// การส่งข้อมูลแบบสตรีมจากเซิร์ฟเวอร์ส่งคืน AsyncIterable รองรับการทำให้งดส่งผ่าน AbortSignal
const ac = new AbortController()
for await (const chunk of complete('สวัสดี', { signal: ac.signal })) {
  processChunk(chunk)
}
```

กฎการรวม batch และส่งตรง:

- การเรียกใช้แบบพารามิเตอร์เดียวของ route เดียวกันจะถูกป้อนเข้า queue และเมื่อมีรายการแรกเข้าจะ schedule microtask เพื่อ flush รวม; เมื่อจำนวนรายการใน queue หรือจำนวนไบต์ที่เข้ารหัสถึงขีดจำกัด จะส่งออกทันที
- การ retry ที่นำ request header c (captcha) ติดมา, payload ขนาดใหญ่ที่เกิน threshold ไบตต่อ batch และ streaming call ของเซิร์ฟเวอร์จะข้าม batch queue โดยอัตโนมัติ ส่ง PUT request แยกอิสระ เพื่อป้องกันไม่ให้การยกเลิก streaming request จาก front-end ทำให้ call ขนาดเล็กใน batch เดียวกันถูกตัดไปด้วย

## แคชเซอร์ทิเฟตแบบไดนามิก

สำหรับ scenario TLS และ QUIC หลายโดเมน ให้ certificate loading contract และ lock-free cache แบบ single-core:

- การแยก storage adapter: hio_cert_trait::CertLoader ไม่ต้องการข้อจำกัด Send ชั้นล่างสามารถถือ thread-local connection pool ได้โดยตรง; load รับ SNI แบบไม่บังคับ (ไม่มี SNI สามารถคืนค่า CertScope::Default ได้) และรองรับขอบเขต Exact กับ Wildcard
- การรวมและคัดออกแบบ concurrency: hio_cert::CertStore แชร์ผ่าน single-core Rc, cold load ของโดเมนเดียวกันที่เข้ามาพร้อมกันจะถูกรวมเป็น fetch จาก origin ครั้งเดียวและอยู่ภายใต้ timeout control; รองรับ eviction policy แบบ S3-FIFO และ LRU, negative cache สำหรับผลลัพธ์ว่างและข้อผิดพลาด และ background scheduled cleanup
- การลบอย่างปลอดภัยเมื่อกำหนด: เมื่อตรวจพบ certificate หมดอายุ จะส่ง ExpiredCert ที่ประกอบด้วย SHA-256 fingerprint ของ leaf certificate ไปยัง CertLoader::remove เพื่อหลีกเลี่ยงการลบ certificate ใหม่โดยพลั้งพลาดในสถานการณ์การต่ออายุแบบ concurrency
- การใช้ซ้ำข้ามโปรโตคอล: CertStore เดียวกัน ใช้ resolve_tcp และ resolve_quic สร้างและแคช server configuration ของ TCP และ QUIC ตาม ALPN list ที่ตั้งค่าไว้แยกกัน และ implement SniResolve interface เพื่อต่อตรง TLS handshake

## Graceful Shutdown และการ Restart แบบไม่หยุดชะงัก

### สัญญาณหยุดระบบและการระบาย connection

เซิร์ฟเวอร์จะรับฟังสัญญาณการขัดจังหวะและการสิ้นสุดผ่าน hio_signal::ShutdownFlag (Server::with_shutdown_flag หรือ facade Server::with_ctrl_c):

- เมื่อได้รับสัญญาณจะหยุดรับการเชื่อมต่อใหม่ทันที ปลุกการเชื่อมต่อแบบ persistent ที่ว่างอยู่แล้วปิด พร้อมส่งเฟรม GOAWAY ไปยังการเชื่อมต่อ HTTP/2 และ HTTP/3 ที่กำลังใช้งานอยู่เพื่อแจ้งให้ไคลเอนต์ย้าย。
- รอให้คำขอใน-flight และสตรีมที่ใช้งานอยู่เสร็จสิ้นตามปกติภายในช่วงเวลา drain_timeout หากเกินกำหนดเวลา จะคืนทรัพยากรการเชื่อมต่อที่เหลืออย่างเป็นระเบียบแล้วออกจากกระบวนการ。

### การรีสตาร์ทแบบร้อนบน Linux และการทำงานร่วมกับ systemd

สำหรับสถาปัตยกรรม event loop แยกคอร์อิสระบน Linux โดย hio_restart และ hio_quic_dcid ทำงานร่วมกันเพื่อให้เกิดการรีสตาร์ทแบบร้อนโดยไม่มีแพ็กเก็ตสูญหาย:

- การแยกโหลดระดับเคอร์เนลและการย้าย TCP: คอร์ทำงานแต่ละคอร์รับฟังพอร์ตผ่าน SO_REUSEPORT บน Linux โดย KernelRouter สร้างตารางแมปที่ใช้ร่วมกันและติดตั้ง BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); เมื่ออินสแตนซ์ใหม่พร้อมใช้งานแล้ว จะสลับรุ่น active_gen เพื่อให้การเชื่อมต่อใหม่เข้าสู่กระบวนการใหม่ ร่วมกับการใช้ net.ipv4.tcp_migrate_req เพื่อย้ายการเชื่อมต่อ handshake ที่ยังไม่ได้ถูก accept。
- การกำหนดเส้นทาง QUIC โดย DCID: เซิร์ฟเวอร์ QUIC จะเข้ารหัส magic number, รุ่น, และหมายเลขคอร์ทำงานลงในตัวระบุการเชื่อมต่อปลายทาง DcidRoute; ในช่วงเวลาอัปเกรด โปรแกรม eBPF จะส่งแพ็กเก็ต handshake แบบ long header ไปยังรุ่นใหม และส่งแพ็กเก็ตข้อมูลแบบ short header ที่มรุ่นเก่ากลับไปยังคอร์ที่สอดคล้องกันในกระบวนการเก่า โดยกระบวนการเก่าจะส่ง HTTP/3 GOAWAY เพื่อชี้นำให้ไคลเอนต์ย้าย。
- ขั้นตอนการทำงานร่วมกับ systemd: ยูนิตบริการใช้โหมด Type=notify โดย SdNotify จะรายงานสถานะ Ready, Reloading และ Stopping ไปยัง systemd และส่งต่อ file descriptor ของตารางแมป BPF ผ่าน Unix domain socket ก่อนแจ้งให้อินสแตนซ์เก่าระบายการเชื่อมต่อ。
- การ fallback บนเครื่องพัฒนาและสภาพแวดล้อมที่มีข้อจำกัด: บน macOS หรือในสภาพแวดล้อมที่ไม่มีสิทธิ์ CAP_BPF / CAP_NET_ADMIN ระบบจะลดระดับไปใช้วิธีส่งต่อ file descriptor ของ listener ผ่าน SCM_RIGHTS (handoff_listener) ใน Unix domain socket และระบายการเชื่อมต่อโดยใช้ GOAWAY。
