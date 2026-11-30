# hio

Runtime async ข้ามแพลตฟอร์มแบบ thread เดี่ยวต่อคอร์ ใช้ memory ต่ำ ออกแบบมาโดยเฉพาะสำหรับ storage engine และการส่งข้อมูลเครือข่ายแบบ multi-path

แต่ละ execution core มี event loop ส่วนตัวและ memory pool ส่วนตัวแยกอิสระ hot path ปราศจาก atomic operations และ lock contention และเมื่อ peak ของ concurrency สูงลดระดับลงแล้วจะคืน physical memory ที่ว่างกลับให้ OS อัตโนมัติ

## จุดเด่นหลัก

- การวางแผนงานแบบแกนเดียว: หัวงานแบบนับออฟเซ็ตขนาด 56 ไบต์, วงพร้อมใช้งานแบบคงที่ 2 KB ประกอบกับ intrusive overflow linked list, ล้อเวลาแบบ hierarchical bitmap ขนาด 4 KB, หน่วยความจำถาวรต่อแกนเดียวต่ำกว่า 64 KB และ hot path ไม่มีคำสั่ง atomic เลย
- Physical page reclamation แบบยืดหยุ่น: micro-page ขนาด 4 KB มี bitmap slot table สองชั้น ร่วมกับ monotonic generation lower bound เพื่อป้องกัน false hit, page-aligned buffer pool 5 ระดับคืน physical memory ตาม sliding watermark อัตโนมัติ, memory ใน user-space สำหรับ idle connections 100,000 รายการต่ำกว่า 13 MB
- ไดรเวอร์เนทีฟสำหรับทุกแพลตฟอร์ม: Linux บนเคอร์เนลสมัยใหม่ (5.1+) ใช้ `io_uring` เป็นค่าเริ่มต้นและยังคงรองรับการออฟโหลดไปยังเคอร์เนล โดยจะสลับกลับไปใช้ `epoll` โดยอัตโนมัติบนเคอร์เนลรุ่นเก่าหรือคอนเทนเนอร์ที่ถูกจำกัดสิทธิ์ สามารถระบุผ่าน `RuntimeBuilder::backend` / `Backend` หรือ `HIO_LINUX_BACKEND` และตรวจสอบแบ็กเอนด์ที่ใช้งานจริงผ่าน `Runtime::backend()`; macOS ปรับให้เข้ากับระดับคุณภาพบริการ (QoS) ของคอร์ประสิทธิภาพและคอร์ประหยัดพลังงาน รวมถึงคำใบ้จำนวนไบต์ของเหตุการณ์; Windows ผสานการตรวจสอบการตอบสนองแบบศูนย์ไบต์กับวงแหวนอินพุต/เอาต์พุตแบบไม่ใช้เธรด แต่ละแพลตฟอร์มแยกแพ็กเกจและคอมไพล์แบบแยกส่วน.
- การปรับจูนแบบปรับตัวตามแพลตฟอร์ม: ตรวจจับสถานะใช้พลังงานต่ำ โควตา CPU ของ cgroup และโหนดโลคัลของ NUMA ขณะสร้าง จากนั้นสลับไปใช้การรออินเทอร์รัพต์โดยอัตโนมัติ หลีกเลี่ยงเธรดที่ทำการโพลในเคอร์เนล และจัดสรรคิวแบบวงแหวนบนโหนดโลคัล; เธรดที่บล็อกจะถูกลดระดับตามแต่ละแพลตฟอร์ม (ระดับ QoS เบื้องหลังบน macOS, EcoQoS บน Windows และจำกัดให้อยู่ในชุดคอร์ประหยัดพลังงานบน Linux) โดยสามารถเขียนทับด้วย `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Capability slices แบบ orthogonal: network foundation, streaming transport, datagram, local domain socket, file I/O, DNS resolution, encrypted transport และ HTTP request แยกอิสระจากกัน เปิด feature ตามที่จำเป็น module ที่ไม่ได้ใช้งานไม่มี compile overhead เลย
- Ownership rental ล้วน: full stack ใช้ ownership rental และ managed window zero-copy model, encrypted stream ใช้ in-place encryption/decryption โดยไม่ต้องมี dual buffer และรองรับ kernel offloading, request engine ใช้ inline site keys และ word-width vector scanning

## การทดสอบประสิทธิภาพ

เปรียบเทียบกับ `tokio`, `smol`, `compio`, `monoio` และไลบรารี channel, queue, byte buffer ต่าง ๆ บนเครื่องจริง 11 เครื่อง (ทดสอบบนเครื่องเดียวกัน) ครอบคลุม Linux (x86_64, aarch64), macOS และ Windows ทั้งหมด 100 สถานการณ์ที่เทียบได้

อัตราเร่งเรขาคณิตเฉลี่ยเมื่อเทียบกับคู่แข่งที่ดีที่สุด (ค่ามากกว่า 1 หมายความว่า hio เร็วกว่า):

| แพลตฟอร์ม | จำนวนเครื่อง | อัตราเร่ง |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

synchronization primitive, การ resolve ชื่อโดเมน, signal, ตัวจับเวลา และ task spawning นำอย่างชัดเจน; echo แพ็กเก็ตขนาดเล็กทางเครือข่ายและตาราง slot ยังตามหลังอยู่ ช่องว่างและรายการปรับปรุงบันทึกไว้ใน [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) สรุปแยกหมวดหมู่ การเปรียบเทียบรายสถานการณ์ และรายละเอียดรายเครื่อง ดูที่ [รายงานทดสอบ](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md)

## โครงสร้าง package แบบแบ่งชั้น

โปรเจกต์นี้มีสมาชิกเวิร์กสเปซ 31 รายการ: หกชั้นรวมกับชั้นพื้นฐาน POSIX มี crate หลัก 30 รายการ และยังมีชุดประเมินข้ามรันไทม์ `hio_bench` อีกหนึ่งรายการ.

1. ชั้นสัญญา: `hio_trait` (โปรโตคอลการแยกส่วนบัฟเฟอร์ โทโพโลยีฮาร์ดแวร์ การปลุกข้ามคอร์ และทรейтไดรเวอร์ที่แยกอิสระกัน).
2. ชั้นรากฐาน: `hio_slab` (ลิงก์ลิสต์แบบอินทรูซีฟและตารางสล็อตไมโครเพจ), `hio_buf` (การแยกส่วนด้วยพอยน์เตอร์ดิบ บัฟเฟอร์แบบสไลซ์ที่ไม่ใช้อะตอมมิก พูลหน่วยความจำห้าระดับ และคอมบิเนเตอร์สตรีมเอนกประสงค์), `hio_queue` (วงแหวนหน่วยความจำใช้ร่วมกันแบบล็อกฟรีข้ามโปรเซส ตารางสล็อตแบบซีเควนซ์ล็อก และการซิงโครไนซ์แบบรอที่อยู่).
3. ชั้นพื้นฐาน POSIX: `hio_posix` (ตัวห่อหุ้ม POSIX ที่แบ็กเอนด์ของ Linux และ macOS ใช้ร่วมกัน), `hio_linux_sys` (พริมิทีฟระบบที่ลูปเหตุการณ์ของ Linux ทั้งสองใช้ร่วมกัน), `hio_fsblock` (เอนจินไฟล์แบบบล็อก), `hio_reactor` (เอนจินความพร้อมที่ลูปเหตุการณ์ POSIX ทั้งสองใช้ร่วมกัน).
4. ชั้นแบ็กเอนด์: `hio_uring` (เชื่อมต่อวงแหวน `io_uring` โดยตรงโดยไม่มีชั้นห่อหุ้ม), `hio_linux` (ปรับใช้ `io_uring` กับ `epoll` โดยอัตโนมัติ), `hio_epoll`, `hio_mac`, `hio_win`, แบ็กเอนด์ `hio_mock` สำหรับการทดสอบแบบเคอสที่กำหนดผลลัพธ์ได้แน่นอนและทำงานในหน่วยความจำล้วน และแบ็กเอนด์เบร์เมทัล `hio_bare`.
5. ชั้นการจัดกำหนดการ: `hio_exec` (ลูปเหตุการณ์แบบคอร์เดียวและพูลสำหรับงานแบบบล็อกที่เริ่มทำงานเมื่อจำเป็น), `hio_sync` (พริมิทีฟซิงโครไนซ์แบบอินไลน์ในสแตกที่ไม่มีการจัดสรรฮีป), `hio_mesh` (ตาข่ายช่องทางข้ามคอร์ที่จัดสรรเมื่อจำเป็นเท่านั้น), `hio_chan` (ช่องทางแบบล็อกฟรีสำหรับการบล็อกและการทำงานแบบอะซิงโครนัส).
6. ชั้นโดเมน: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` และ `hio_req`.
7. ชั้นฟาซาด: `hio_macro` (มาโครเชิงกระบวนการที่ใช้ไลบรารีมาตรฐานล้วนและไม่มีดีเพนเดนซี) และ `hio` ซึ่งเป็นฟาซาดสำหรับการประกอบแบบสแตติกระดับบนสุด.
8. ชุดประเมิน: `hio_bench` (การประเมินเบนช์มาร์กข้ามรันไทม์).

## การใช้งานและ interface

การแบ่งงานและการวิวัฒนาการของสถาปัตยกรรม โปรดดูที่ [issue](https://atomgit.com/net3/hio/tree/main/issue) ชื่อแพ็กเกจของแพ็กเกจ facade คือ `hio` และชื่อไลบรารีคือ `hio`

facade ค่าเริ่มต้นเปิดใช้เฉพาะ `macro`; ตัวอย่าง single-core ด้านล่างต้องเปิด `req` feature (ซึ่ง implicit include `tcp`, `dns`, `tls`, `fs`) และตัวอย่าง multi-core ต้องเปิด `tcp`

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

ตัวอย่าง symmetric listening แบบ multi-core (zero cross-core queue overhead):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // bind และ reuse listen address
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // รับแบบ managed window แล้ว zero-copy write-back
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
