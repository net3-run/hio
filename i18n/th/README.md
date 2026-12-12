# hio

Runtime async ข้ามแพลตฟอร์มแบบ thread เดี่ยวต่อคอร์ ใช้ memory ต่ำ ออกแบบมาโดยเฉพาะสำหรับ storage engine และการส่งข้อมูลเครือข่ายแบบ multi-path

แต่ละ execution core มี event loop ส่วนตัวและ memory pool ส่วนตัวแยกอิสระ hot path ปราศจาก atomic operations และ lock contention และเมื่อ peak ของ concurrency สูงลดระดับลงแล้วจะคืน physical memory ที่ว่างกลับให้ OS อัตโนมัติ

## การทดสอบประสิทธิภาพ

ทดสอบบนเครื่องจริง 11 เครื่อง แบบ native เปรียบเทียบกับ `tokio`, `smol`, `compio`, `monoio` และไลบรารี channel, queue, byte buffer ต่าง ๆ บนเครื่องเดียวกัน ครอบคลุม Linux (x86_64, aarch64), macOS และ Windows รวม 103 สถานการณ์ที่เปรียบเทียบได้ อัตราส่วนความเร็วเฉลี่ยแบบเรขาคณิตของทุกสถานการณ์คือ ×1.4 (ค่ามากกว่า 1 หมายความว่า hio เร็วกว่า):

| แพลตฟอร์ม | จำนวนเครื่อง | อัตราเร่งเรขาคณิต |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

ปฐมภูมิต่อการซิงโครไนซ์ (×6.6) การวิเคราะห์ชื่อโดเมน (×4.4) ตัวจับเวลา (×3.8) สัญญาณ (×3) และการสร้างงาน (×2.6) อยู่ข้างหน้า ส่วนช่องสัญญาณ เครือข่าย และไคลเอ็นต์คำขอตามค่ามาตรฐานแล้ว (×1) เหลือเพียงตารางสล็อต (×0.7) ยังตามหลัง รายการปรับปรุงบันทึกไว้ใน [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) การสรุปจำแนกตามหมวดหมู่ การเปรียบเทียบทีละฉากและรายละเอียดรายเครื่องดูที่ [รายงานการวัดผล](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md)

## จุดเด่นหลัก

- การวางแผนงานแบบแกนเดียว: หัวงานแบบนับออฟเซ็ตขนาด 56 ไบต์, วงพร้อมใช้งานแบบคงที่ 2 KB ประกอบกับ intrusive overflow linked list, ล้อเวลาแบบ hierarchical bitmap ขนาด 4 KB, หน่วยความจำถาวรต่อแกนเดียวต่ำกว่า 64 KB และ hot path ไม่มีคำสั่ง atomic เลย
- การเรียกคืนหน้าหน่วยความจำกายภาพแบบยืดหยุ่น: ตารางสล็อตบิตเมปสองชั้นสำหรับไมโครเพจ 4 KB และ `PagedGenSlab` แบบไร้ discriminant ประสานกับขอบล่างชั่วอายุแบบโมโนโทนิกเพื่อป้องกันการชนแบบผิดพลาด บุฟเฟอร์พูลจัดแนวหน้า 5 ระดับคืนหน่วยความจำกายภาพอัตโนมัติตาม watermark แบบเลื่อนไปข้างหน้า ประสานกับโมดูล `idle` ของ `hio_tcp` บน Linux การเชื่อมต่อ TCP ว่าง 20,000 รายการใช้พื้นที่ฮีพต่อคำต่อเพียง 15 ไบต์ (ฮีพรวม 311.2 KiB ดูรายละเอียดที่ [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) และ [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem))
- ไดรเวอร์เนทีฟสำหรับทุกแพลตฟอร์ม: Linux บนเคอร์เนลสมัยใหม่ (5.1+) ใช้ `io_uring` เป็นค่าเริ่มต้นและยังคงรองรับการออฟโหลดไปยังเคอร์เนล โดยจะสลับกลับไปใช้ `epoll` โดยอัตโนมัติบนเคอร์เนลรุ่นเก่าหรือคอนเทนเนอร์ที่ถูกจำกัดสิทธิ์ สามารถระบุผ่าน `RuntimeBuilder::backend` / `Backend` หรือ `HIO_LINUX_BACKEND` และตรวจสอบแบ็กเอนด์ที่ใช้งานจริงผ่าน `Runtime::backend()`; macOS ปรับให้เข้ากับระดับคุณภาพบริการ (QoS) ของคอร์ประสิทธิภาพและคอร์ประหยัดพลังงาน รวมถึงคำใบ้จำนวนไบต์ของเหตุการณ์; Windows ผสานการตรวจสอบการตอบสนองแบบศูนย์ไบต์กับวงแหวนอินพุต/เอาต์พุตแบบไม่ใช้เธรด แต่ละแพลตฟอร์มแยกแพ็กเกจและคอมไพล์แบบแยกส่วน.
- การปรับจูนแบบปรับตัวตามแพลตฟอร์ม: ตรวจจับสถานะใช้พลังงานต่ำ โควตา CPU ของ cgroup และโหนดโลคัลของ NUMA ขณะสร้าง จากนั้นสลับไปใช้การรออินเทอร์รัพต์โดยอัตโนมัติ หลีกเลี่ยงเธรดที่ทำการโพลในเคอร์เนล และจัดสรรคิวแบบวงแหวนบนโหนดโลคัล; เธรดที่บล็อกจะถูกลดระดับตามแต่ละแพลตฟอร์ม (ระดับ QoS เบื้องหลังบน macOS, EcoQoS บน Windows และจำกัดให้อยู่ในชุดคอร์ประหยัดพลังงานบน Linux) โดยสามารถเขียนทับด้วย `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Capability slices แบบ orthogonal: network foundation, streaming transport, datagram, local domain socket, file I/O, DNS resolution, encrypted transport และ HTTP request แยกอิสระจากกัน เปิด feature ตามที่จำเป็น module ที่ไม่ได้ใช้งานไม่มี compile overhead เลย
- Ownership rental ล้วน: full stack ใช้ ownership rental และ managed window zero-copy model, encrypted stream ใช้ in-place encryption/decryption โดยไม่ต้องมี dual buffer และรองรับ kernel offloading, request engine ใช้ inline site keys และ word-width vector scanning

## โครงสร้าง package แบบแบ่งชั้น

เวิร์กสเปซแบ่งชั้นตามทิศทางการขึ้นต่อกัน: สัญญา ฐาน POSIX เบื้องต้น เบื้องหลัง การจัดสรร โดเมนและโปรโตคอล แอปพลิเคชัน หน้างาน และชุดวัดผลข้ามรันไทม์ แต่ละชั้นขึ้นกับเฉพาะชั้นล่าง สมาชิกสามารถเผยแพร่แยกกันได้

1. ชั้นสัญญา: `hio_trait` (โปรโตคอลการแยกส่วนบัฟเฟอร์ โทโพโลยีฮาร์ดแวร์ การปลุกข้ามคอร์ และทรейтไดรเวอร์ที่แยกอิสระกัน).
2. ชั้นรากฐาน: `hio_slab` (ลิงก์ลิสต์แบบอินทรูซีฟและตารางสล็อตไมโครเพจ), `hio_buf` (การแยกส่วนด้วยพอยน์เตอร์ดิบ บัฟเฟอร์แบบสไลซ์ที่ไม่ใช้อะตอมมิก พูลหน่วยความจำห้าระดับ และคอมบิเนเตอร์สตรีมเอนกประสงค์), `hio_queue` (วงแหวนหน่วยความจำใช้ร่วมกันแบบล็อกฟรีข้ามโปรเซส ตารางสล็อตแบบซีเควนซ์ล็อก และการซิงโครไนซ์แบบรอที่อยู่).
3. ระดับพื้นฐาน POSIX: `hio_posix` (POSIX wrapper ที่ backend Linux และ macOS ใช้ร่วมกัน), `hio_linux_sys` (system primitive ที่ event loop Linux สองตัวใช้ร่วมกัน), `hio_fsblock` (เอ็นจิ้นไฟล์แบบ blocking ใช้ `fs_driver_impl!` สร้าง file driver forwarding), `hio_reactor` (readiness engine ที่ event loop POSIX สองตัวใช้ร่วมกัน ใช้ `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` และ `uds_driver_impl!` สร้าง socket driver forwarding)
4. ระดับ backend: `hio_uring` (เชื่อมต่อตรงไปยัง `io_uring` ring โดยไม่มี wrapper, multishot awaiter ใช้ state machine `multishot` ร่วมกัน), `hio_linux` (auto-adapt ระหว่าง `io_uring` กับ `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend ทดสอบ chaos แบบ deterministic ในหน่วยความจำล้วน `hio_mock` และ backend bare-metal `hio_bare` socket และ file driver ของ `hio_epoll` และ `hio_mac` สร้างโดย macro ระดับพื้นฐาน คงเหลือเฉพาะ event loop, public handle และ platform system call เท่านั้น
5. ชั้นการจัดกำหนดการ: `hio_exec` (ลูปเหตุการณ์แบบคอร์เดียวและพูลสำหรับงานแบบบล็อกที่เริ่มทำงานเมื่อจำเป็น), `hio_sync` (พริมิทีฟซิงโครไนซ์แบบอินไลน์ในสแตกที่ไม่มีการจัดสรรฮีป), `hio_mesh` (ตาข่ายช่องทางข้ามคอร์ที่จัดสรรเมื่อจำเป็นเท่านั้น), `hio_chan` (ช่องทางแบบล็อกฟรีสำหรับการบล็อกและการทำงานแบบอะซิงโครนัส).
6. โดเมนและชั้นโพรโทคอล: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` และ `hio_req` รวมถึง `hio_http_base` ที่ใช้ร่วมกันระหว่างไคลเอนต์และเซิร์ฟเวอร์ (ไวยากรณ์ฟิลด์, Huffman และจำนวนเต็มแบบปีฟิกซ์ที่ใช้ร่วมกันใน HTTP/1.1, HTTP/2 และ HTTP/3), `hio_h2` (HPACK, การเข้ารหัส/ถอดรหัสเฟรม RFC 9113 และเกตแพร่กระจายรุ่นแบบคอร์เดียว) และ `hio_http1` (การสแกนไบต์ควบคุมแบบ SIMD, ตารางโทเคน RFC 9110, การแบ่งแถวฟิลด์, วินโดว์อ่านล่วงหน้า และการถอดรหัสแบบ chunked)
7. ชั้นแอปพลิเคชัน: `hio_srv` (เซิร์ฟเวอร์ HTTP/1.1, HTTP/2 และ HTTP/3), `hio_srv_mw` (HTTP มิเดิลแวร์ที่ใช้ได้ทั่วไป: IP ไคลเอ็นต์ที่เชื่อถือได้, CORS, ข้อจำกัดขนาดบอดี้คำขอ และระยะเวลาคำขอ), `hio_restart` (การส่งต่อการฟังแบบไม่หยุดชะงักและการแยกเส้นทางด้วย eBPF), `hio_quic` (การถ่ายโอน QUIC), `hio_quic_dcid` (การจัดวาง QUIC DCID สำหรับแชร์ระหว่างส택ฝั่งผู้ใช้กับการกำหนดเส้นทางใหม่ด้วย eBPF), `hio_h3` (HTTP/3 และ QPACK), `hio_api_core` (เคอร์เนล icode RPC เดี่ยวคอร์), `hio_api_cookie` (มิเดิลแวร์และตัวดึงค่า Cookie ของอุปกรณ์), `hio_api_captcha` (ตัวดึงค่าข้อมูลรับรอง retry ของรหัสยืนยัน), `hio_api_gen` (การสแกน API แบบไม่ใช้ macro และการสร้างโค้ด), `hio_cert` (แคชเซอร์ติฟิเคตไดนามิกเดี่ยวคอร์) และ `hio_cert_trait` (สัญญาการโหลดเซอร์ติฟิเคต)
8. ชั้นหน้างาน: `hio_macro` (โปรเซสซอร์แมโครแบบไลบรารีมาตรฐานล้วนไร้การขึ้นกับ) และหน้างานประกอบแบบสถิตระดับท็อป `hio` (ชื่อแพ็กเกจและชื่อไลบรารีคือ `hio` ทั้งคู่ ซิมโบลการปรับแต่งภายในและสายเชื่อมถูกเก็บไว้ด้วย `#[doc(hidden)]`)
9. ชุดประเมิน: `hio_bench` (เบนช์มาร์กประสิทธิภาพข้ามรันไทม์) และ `hio_bench_mem` (การพิสูจน์การใช้หน่วยความจำของการเชื่อมต่อว่างในกระบวนการที่แยกอิสระ)

## การใช้งานและ interface

การแบ่งงานและการวิวัฒนาการของสถาปัตยกรรม โปรดดูที่ [issue](https://atomgit.com/net3/hio/tree/main/issue) ชื่อแพ็กเกจของแพ็กเกจ facade คือ `hio` และชื่อไลบรารีคือ `hio`

หน้างานเปิดใช้ `macro`, `epoll`, `uring` เป็นค่าเริ่มต้น ตัวอย่างเดี่ยวคอร์ด้านล่างต้องเปิดฟีเจอร์ `req` (ซึ่งดึง `tcp`, `dns`, `tls`, `fs` เข้ามาโดยนัย) ตัวอย่างหลายคอร์ต้องเปิด `tcp`

ยังเปิดเผยแฟซาด `hio::slab` ตารางสล็อตรวม, `hio::http` ไวยากรณ์รูปแบบสายและการเข้ารหัส/ถอดรหัส, `hio::mock` บัคเอนด์ทดสอบแบบกำหนดผลลัพธ์ได้; การนำไปใช้งานและทดสอบโพรโทคอลสามารถนำกลับมาใช้ซ้ำได้โดยตรง โดยไม่จำเป็นต้องเชื่อมต่อโดยตรงกับแพ็กเกจระดับล่าง

ตัวอย่าง runtime แบบ minimal single-core:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // สร้าง client แล้วส่ง HTTPS request อ่าน response body ทั้งหมด
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### อินเทอร์เฟซที่ใช้สะดวก

facade `hio::tcp` เพิ่มฟังก์ชันความสะดวกที่อิงจาก core ปัจจุบัน ลดขั้นตอนสร้าง `NetCore` โดยมือ:

```rust
#[hio::main]
async fn main() -> std::io::Result<()> {
    let listener = hio::tcp::listen("127.0.0.1:8080")?;
    let stream = hio::tcp::connect_host("example.com", 443).await?;
    // ...
    drop((listener, stream));
    Ok(())
}
```

- `listen` / `listen_reused`: bind ที่อยู่ฟัง (listening address) บน runtime core ปัจจุบัน ตัวหลังเปิดใช้การนำที่อยู่กลับมาใช้ซ้ำ
- `connect`: เชื่อมต่อที่อยู่แบบเชิงตัวเลข
- `connect_host` (ต้องการฟีเจอร์ `dns`): IP ลิเทอรัลเชื่อมต่อโดยตรง ชื่อโดเมนวิเคราะห์แบบสลับ A/AAAA และจัดการการแข่งขันแบบเหลื่อมเวลาสำหรับแต่ละที่อยู่ ไล่นับหรือที่อยู่ตายเสียเพียงเศษส่วนของ RTT เดียว
- `hio::current_resolver` / `hio::try_current_resolver`: ดึงตัววิเคราะห์ภายในเธรดของคอร์ปัจจุบัน

อินเทอร์เฟซที่ใช้สะดวกด้านบุฟเฟอร์และไฟล์:

- `hio::buf::ReadRentExt::append(buf)`: อ่านเข้าความจุที่เหลือของ `Vec` โดยตรงแล้วขยายความยาว หากความจุเหลือเป็นศูนย์จะคืนค่า `Ok(0)` โดยไม่มีการจัดสรรกลาง
- `AsyncWriteAtRent::write_at(&self, buf, off)`: การเขียนแบบระบุตำแหน่งเปลี่ยนเป็น shared receiver ฝั่งหลังส่งตาม offset ที่ระบุชัด การเขียนจากช่วงที่ไม่ทับกันหลายช่วงสามารถดำเนินการพร้อมกันได้

ตัวอย่าง symmetric listening แบบ multi-core (zero cross-core queue overhead):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // bind และ reuse listen address
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // รับด้วยหน้าต่างแบบจัดการ แล้วเขียนกลับตามที่รับ (`write` จะทำ zero-copy แบบ adapt ตามขนาด payload)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
