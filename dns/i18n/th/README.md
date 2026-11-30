[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

ชั้นวิเคราะห์ DNS ของ hio ดำเนินการสอบถามชื่อโดเมนภายในรันไทม์อะซิงครอนคอร์เดี่ยว โดยไม่ส่งคำเรียกซิงค์บล็อกอย่าง `getaddrinfo` ลงพูลเธรดอีกต่อไป ซ็อกเก็ตมาจาก [hio_net](https://docs.rs/hio_net) และสัญญาไดรเวอร์รับ-ส่งมาจาก [hio_trait](https://docs.rs/hio_trait)

แพ็กเก็ตการสอบถามเขียนลงบัฟเฟอร์สแต็กแบบคงที่ คำตอบถูกวิเคราะห์บนแพ็กเก็ตเดิม ผลวิเคราะห์ถูกแคชภายในคอร์ตาม TTL การสอบถามแบบคอนเคอร์เรนต์ชื่อเดียวกันจะส่งแพ็กเก็ตเครือข่ายเพียงครั้งเดียว โดเมนแบบสองสแต็กถูกวิเคราะห์ `A` และ `AAAA` พร้อมกันตาม RFC 8305 จากนั้นใช้รายการที่อยู่แบบสลับเพื่อแข่งขันสร้างการเชื่อมต่อ

## จุดเด่นหลัก

- การเข้ารหัส-ถอดรหัสโดยไม่ต้องจัดบนฮีป: `encode_query` เขียนคำถามลงอาร์เรย์สแต็ก 512 ไบต์ `decode_reply` อ่านคำตอบ ณ ตำแหน่งเดิม ตัวชี้圧축 (compression pointer) อนุญาตเฉพาะการกระโดดไปข้างหน้าอย่างเคร่งครัด จำนวนครั้งของการกระโดด ขอบเขตเป้าหมาย และความยาวชื่อล้วนมีเพดาน ตัวชี้แบบลูปที่เป็นมัลวิซจะส่งผลให้ `PointerLoop` หรือ `MalformedPkt`
- แคช TTL แบบกะทัดรัด: LRU ดับเบิลลิงก์ที่มีเพดานคงที่ สล็อตถูกรีไซเคิลจากลิสต์ว่าง เมื่อแคชถึงเพดานจะไม่ขยายตัวอีก แต่ละเอนทรีบันทึกเวลาหมดอายุแบบสัมบูรณ์ ฮุ้ครีไซเคิล 1 Hz จะล้างเอนทรีที่หมดอายุแล้ว
- การรวมคำสอบถามที่ค้างอยู่: คำสอบถามแบบคอนเคอร์เรนต์ที่มี `(ชื่อโดเมน, ประเภท)` เดียวกันใช้ `Notify` ตัวเดียวกัน ตัวเรียกใช้คนแรกเท่านั้นที่เข้าถึงเครือข่าย ตัวเรียกใช้อื่นจะอ่านผลลัพธ์เดียวกันหลังจากถูกปลุกให้ตื่น หากผู้นำถูกยกเลิก จะเผยแพร่ผลลัพธ์แบบหมดเวลาด้วย คนมาทีหลังจะไม่ค้างอยู่ตลอดไป
- การแข่งขันแบบสองสแต็ก: เริ่มสอบถาม `AAAA` และ `A` พร้อมกัน ฝั่งที่สำเร็จจะใช้งานทันที หาก `A` สำเร็จก่อน ฝั่งที่เหลือได้รับเวลาไล่ตาม 50 มิลลิวินาที หากฝั่งหนึ่งล้มเหลวหรือว่าง ฝั่งที่เหลือจะรอจนคำสอบถามของตนหมดเวลา จะไม่ยกเลิกก่อนเพียงเพราะฝั่งเดียวล้มเหลว เมื่อสร้างการเชื่อมต่อจะจัดเรียงแบบสลับ IPv6, IPv4 และเริ่มทดลองเป็นระยะห่าง 250 มิลลิวินาที หากการทดลองค้างอยู่ตัวเดียวล้มเหลว จะเริ่มที่ถัดไปทันที การเชื่อมต่อที่สำเร็จตัวแรกจะยกเลิกงานที่แพ้ทั้งหมดและเรียกคืนซ็อกเก็ต
- สองเส้นทาง UDP และ TCP: คำตอบปกติใช้ UDP เมื่อเปิดฟีเจอร์ `tcp` และไดรเวอร์ implement `TcpDriver` คำตอบที่มีธงตัดตอนจะเปลี่ยนเป็นคำสอบถาม TCP ที่มีตัวหน้าความยาวสองไบต์โดยอัตโนมัติ
- การตั้งค่าระบบ: `load_system_cfg` อ่าน `/etc/resolv.conf` และ `/etc/hosts` เมื่อไฟล์หายไปจะถอยกลับเป็น `127.0.0.1:53` และตารางโฮสต์ว่าง พฤติกรรมในสภาพแวดล้อมแซนด์บ็อกซ์และ Miri จะ保持一致

## โครงสร้างโมดูล

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` และกลไกป้องกันตัวชี้圧축
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` และ `load_system_cfg`
- `src/cache.rs`: `DnsCache`, `QueryKey`, ตารางสล็อต LRU และการรวมคำสอบถามที่ค้างอยู่
- `src/resolver.rs`: `Resolver` รับผิดชอบตารางโฮสต์ แคช คำสอบถาม UDP และการถอยกลับ TCP
- `src/eyeball.rs`: การสลับที่อยู่ การแข่งขันวิเคราะห์แบบสองสแต็ก และการแข่งขันสร้างการเชื่อมต่อ
- `examples/dns_resolve.rs`: แสดงตัวอย่างครบวงจรเกี่ยวกับการวิเคราะห์ การสลับที่อยู่ และการแข่งขัน

## ตัวอย่างการใช้งาน

ตัวอย่างรันได้ครบถ้วนด้านล่างสอดคล้องกับ `examples/dns_resolve.rs`:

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

## อินเทอร์เฟซการวิเคราะห์

`Resolver::resolve` ดึงค่าตามลำดับ: ตารางโฮสต์, แคช TTL, การรวมคำสอบถามที่ค้าง, คำสอบถาม UDP และกลับรายการที่อยู่ของประเภทที่ขอ ชื่อโดเมนจะถูกแปลงเป็นตัวพิมพ์เล็กทั้งหมดและตัดจุดท้าย; ค่า IP ไลท์รัลจะกลับค่าตนเอง

`Resolver::resolve_auto` ใช้ได้เมื่อเปิดฟีเจอร์ `tcp` จะใช้เส้นทาง UDP เดิมก่อน เมื่อรับธงตัดตอนจะเปลี่ยนเป็นคำสอบถาม TCP โดยอัตโนมัติ และเขียนผลลัพธ์เต็มลงแคชเดียวกัน

`connect_happy` วิเคราะห์ที่อยู่แบบสองสแต็กผ่าน `Resolver::resolve_auto` เช่นกัน ดังนั้นคำตอบ UDP ที่ถูกตัดตอนจะเติมด้วย TCP ก่อนเข้าสู่การแข่งขันสร้างการเชื่อมต่อ

`Resolver::new` ใช้ระบบนาฬิกาและแคชเริ่มต้น; `Resolver::with_cache` รับแคชแบบกำหนดเอง ง่ายต่อการทดสอบหรือแชร์ผลลัพธ์ที่มีอยู่

## อินเทอร์เฟซการเข้ารหัส-ถอดรหัส

`QType` หมายถึง `A` หรือ `AAAA` `encode_query` เขียนคำสอบถามแบบรีเคอร์ซีฟหนึ่งตัวลงอาร์เรย์ 512 ไบต์ของผู้เรียกใช้และกลับความยาว; `decode_reply` ตรวจสอบหมายเลขธุรกรรม บิตคำตอบ และตัวชี้圧축 แยกธงตัดตอน TTL ขั้นต่ำ และบันทึกที่อยู่

## อินเทอร์เฟซการตั้งค่า

`DnsCfg` บันทึกรายการเซิร์ฟเวอร์ชื่อ ตารางโฮสต์ เวลาหมดอายุต่อครั้ง และจำนวนรอบรีไทร์ ค่าเริ่มต้นคือหมดอายุ 250 มิลลิวินาที รีไทร์สองรอบ

`parse_resolv_conf` และ `parse_host_file` เป็นฟังก์ชันวิเคราะห์ข้อความล้วน ไม่เข้าถึงระบบไฟล์ `load_system_cfg` อ่านไฟล์ของแพลตฟอร์มและกรอกค่า; เมื่อไฟล์ไม่มี จะเก็บเซิร์ฟเวอร์ลูปแบ็กและตารางโฮสต์ว่าง

## อินเทอร์เฟซแคช

`DnsCache` ใช้ `QueryKey` เป็นคีย์ในการบันทึกข้อมูลรายการที่อยู่ `insert` เขียนด้วย TTL ระดับวินาที `get` อ่านและรีเฟรชลำดับ LRU `evict_expired` ล้างเอนทรีที่หมดอายุทันที เมื่อสร้างแคช หากอยู่ในบริบทคอร์แล้ว จะลงทะเบียนฮุ้ครีไซเคิล 1 Hz โดยอัตโนมัติ

## อินเทอร์เฟซการแข่งขัน

`interleave_addr_li` สร้างรายการที่อยู่เป้าหมายแบบสลับ IPv6, IPv4

`race_resolve` วิเคราะห์ที่อยู่สองกลุ่มพร้อมกัน กลุ่มที่มาก่อนจะใช้งานทันที กลุ่มที่เหลือได้รับเวลาไล่ตาม 50 มิลลิวินาที

`race_connect` เริ่มการทดลองเชื่อมต่อทีละตัวตามระยะที่กำหนด เมื่อผลลัพธ์สำเร็จตัวแรกกลับมา จะยกเลิกงานที่เหลือ

`connect_happy` ใช้ได้เมื่อเปิดฟีเจอร์ `tcp` รวบการวิเคราะห์ การสลับที่อยู่ และการแข่งขันสร้างการเชื่อมต่อเข้าด้วยกันในคำเรียกใช้ครั้งเดียว กลับสตรีมผู้ชนะและที่อยู่ฝั่งตรงข้าม
