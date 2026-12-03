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

ไพรม์ริทีฟซิงก์ (×6.6), การ resolve ชื่อโดเมน (×4.4), ไทม์เมอร์ (×3.8), สัญญาณ (×3) และการแยกงาน (×2.6) นำหน้า, ช่องทาง เครือข่าย และ client request ตามทัน baseline (×1), เหลือเพียงตารางสล็อต (×0.7) ที่ยังตามหลัง, รายการปรับปรุงบันทึกไว้ใน [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). การสรุปจำแนก, การเทียบราย scenario และรายละเอียดรายเครื่อง ดูได้ที่ [รายงานการทดสอบ](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## จุดเด่นหลัก

- การวางแผนงานแบบแกนเดียว: หัวงานแบบนับออฟเซ็ตขนาด 56 ไบต์, วงพร้อมใช้งานแบบคงที่ 2 KB ประกอบกับ intrusive overflow linked list, ล้อเวลาแบบ hierarchical bitmap ขนาด 4 KB, หน่วยความจำถาวรต่อแกนเดียวต่ำกว่า 64 KB และ hot path ไม่มีคำสั่ง atomic เลย
- การคืนเพจฟิสิคัลแบบยืดหยุ่น: ตารางสล็อตบิตแมปสองชั้นสำหรับไมโครเพจขนาด 4 KB ทำงานร่วมกับ `PagedGenSlab` ที่ไม่มีดิสคริมิแนนต์ และใช้ขอบเขตล่างของเจเนอเรชันที่เพิ่มขึ้นแบบโมโนโทนิกเพื่อป้องกันการฮิตผิดพลาด พูลบัฟเฟอร์แบบจัดแนวเพจห้าระดับจะคืนหน่วยความจำฟิสิคัลโดยอัตโนมัติตามวอเตอร์มาร์กแบบเลื่อน เมื่อใช้ร่วมกับ crate อิสระ `hio_idle` บน Linux การเชื่อมต่อ TCP ว่าง 20,000 รายการใช้หน่วยความจำฮีปต่อการเชื่อมต่อเพียง 15 ไบต์ (หน่วยความจำฮีปรวม 311.2 KiB ดูรายละเอียดที่ [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) และ [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem))
- ไดรเวอร์เนทีฟสำหรับทุกแพลตฟอร์ม: Linux บนเคอร์เนลสมัยใหม่ (5.1+) ใช้ `io_uring` เป็นค่าเริ่มต้นและยังคงรองรับการออฟโหลดไปยังเคอร์เนล โดยจะสลับกลับไปใช้ `epoll` โดยอัตโนมัติบนเคอร์เนลรุ่นเก่าหรือคอนเทนเนอร์ที่ถูกจำกัดสิทธิ์ สามารถระบุผ่าน `RuntimeBuilder::backend` / `Backend` หรือ `HIO_LINUX_BACKEND` และตรวจสอบแบ็กเอนด์ที่ใช้งานจริงผ่าน `Runtime::backend()`; macOS ปรับให้เข้ากับระดับคุณภาพบริการ (QoS) ของคอร์ประสิทธิภาพและคอร์ประหยัดพลังงาน รวมถึงคำใบ้จำนวนไบต์ของเหตุการณ์; Windows ผสานการตรวจสอบการตอบสนองแบบศูนย์ไบต์กับวงแหวนอินพุต/เอาต์พุตแบบไม่ใช้เธรด แต่ละแพลตฟอร์มแยกแพ็กเกจและคอมไพล์แบบแยกส่วน.
- การปรับจูนแบบปรับตัวตามแพลตฟอร์ม: ตรวจจับสถานะใช้พลังงานต่ำ โควตา CPU ของ cgroup และโหนดโลคัลของ NUMA ขณะสร้าง จากนั้นสลับไปใช้การรออินเทอร์รัพต์โดยอัตโนมัติ หลีกเลี่ยงเธรดที่ทำการโพลในเคอร์เนล และจัดสรรคิวแบบวงแหวนบนโหนดโลคัล; เธรดที่บล็อกจะถูกลดระดับตามแต่ละแพลตฟอร์ม (ระดับ QoS เบื้องหลังบน macOS, EcoQoS บน Windows และจำกัดให้อยู่ในชุดคอร์ประหยัดพลังงานบน Linux) โดยสามารถเขียนทับด้วย `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Capability slices แบบ orthogonal: network foundation, streaming transport, datagram, local domain socket, file I/O, DNS resolution, encrypted transport และ HTTP request แยกอิสระจากกัน เปิด feature ตามที่จำเป็น module ที่ไม่ได้ใช้งานไม่มี compile overhead เลย
- Ownership rental ล้วน: full stack ใช้ ownership rental และ managed window zero-copy model, encrypted stream ใช้ in-place encryption/decryption โดยไม่ต้องมี dual buffer และรองรับ kernel offloading, request engine ใช้ inline site keys และ word-width vector scanning

## โครงสร้าง package แบบแบ่งชั้น

โปรเจกต์ประกอบด้วยสมาชิกเวิร์กสเปซ 33 รายการ: crate หลัก 30 รายการแบ่งออกเป็นเจ็ดกลุ่ม ได้แก่ คอนแทรกต์ แกนฐาน พื้นฐาน POSIX แบ็กเอนด์ การจัดตารางงาน โดเมน และฟาซาด นอกจากนี้ยังมีชุดประเมินข้ามรันไทม์ `hio_bench` เบนช์มาร์กเปรียบเทียบหน่วยความจำขณะว่างแบบอิสระ `hio_bench_mem` และแพ็กเกจอะแดปเตอร์ Ctrl+C `hio_ctrl_c`

1. ชั้นสัญญา: `hio_trait` (โปรโตคอลการแยกส่วนบัฟเฟอร์ โทโพโลยีฮาร์ดแวร์ การปลุกข้ามคอร์ และทรейтไดรเวอร์ที่แยกอิสระกัน).
2. ชั้นรากฐาน: `hio_slab` (ลิงก์ลิสต์แบบอินทรูซีฟและตารางสล็อตไมโครเพจ), `hio_buf` (การแยกส่วนด้วยพอยน์เตอร์ดิบ บัฟเฟอร์แบบสไลซ์ที่ไม่ใช้อะตอมมิก พูลหน่วยความจำห้าระดับ และคอมบิเนเตอร์สตรีมเอนกประสงค์), `hio_queue` (วงแหวนหน่วยความจำใช้ร่วมกันแบบล็อกฟรีข้ามโปรเซส ตารางสล็อตแบบซีเควนซ์ล็อก และการซิงโครไนซ์แบบรอที่อยู่).
3. ระดับพื้นฐาน POSIX: `hio_posix` (POSIX wrapper ที่ backend Linux และ macOS ใช้ร่วมกัน), `hio_linux_sys` (system primitive ที่ event loop Linux สองตัวใช้ร่วมกัน), `hio_fsblock` (เอ็นจิ้นไฟล์แบบ blocking ใช้ `fs_driver_impl!` สร้าง file driver forwarding), `hio_reactor` (readiness engine ที่ event loop POSIX สองตัวใช้ร่วมกัน ใช้ `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` และ `uds_driver_impl!` สร้าง socket driver forwarding)
4. ระดับ backend: `hio_uring` (เชื่อมต่อตรงไปยัง `io_uring` ring โดยไม่มี wrapper, multishot awaiter ใช้ state machine `multishot` ร่วมกัน), `hio_linux` (auto-adapt ระหว่าง `io_uring` กับ `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend ทดสอบ chaos แบบ deterministic ในหน่วยความจำล้วน `hio_mock` และ backend bare-metal `hio_bare` socket และ file driver ของ `hio_epoll` และ `hio_mac` สร้างโดย macro ระดับพื้นฐาน คงเหลือเฉพาะ event loop, public handle และ platform system call เท่านั้น
5. ชั้นการจัดกำหนดการ: `hio_exec` (ลูปเหตุการณ์แบบคอร์เดียวและพูลสำหรับงานแบบบล็อกที่เริ่มทำงานเมื่อจำเป็น), `hio_sync` (พริมิทีฟซิงโครไนซ์แบบอินไลน์ในสแตกที่ไม่มีการจัดสรรฮีป), `hio_mesh` (ตาข่ายช่องทางข้ามคอร์ที่จัดสรรเมื่อจำเป็นเท่านั้น), `hio_chan` (ช่องทางแบบล็อกฟรีสำหรับการบล็อกและการทำงานแบบอะซิงโครนัส).
6. ชั้นโดเมน: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` และ `hio_req`
7. ชั้นฟาซาด: `hio_macro` (โพรซีเดอร์แมโครที่ใช้ไลบรารีมาตรฐานล้วนและไม่มีดีเพนเดนซี) และฟาซาดสำหรับการประกอบแบบสแตติกระดับบนสุด `hio` (ทั้งชื่อแพ็กเกจและชื่อไลบรารีเป็น `hio` สัญลักษณ์สำหรับการปรับจูนภายในและการเชื่อมประกอบถูกปิดซ่อนไว้ด้วย `#[doc(hidden)]` ส่วนฟีเจอร์ `idle-poll` คงไว้เฉพาะในชั้นฟาซาดนี้)
8. ชั้นอะแดปเตอร์: `hio_ctrl_c` (แลตช์โพล `Ctrl+C` ที่อยู่เหนือฟาซาด ต้องอาศัยฟีเจอร์ `signal` ของ `hio`)
9. ชุดประเมิน: `hio_bench` (เบนช์มาร์กประสิทธิภาพข้ามรันไทม์) และ `hio_bench_mem` (การพิสูจน์การใช้หน่วยความจำของการเชื่อมต่อว่างในกระบวนการที่แยกอิสระ)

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

### เพิ่มอินเทอร์เฟซใหม่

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
- `connect_host`: IP literal เชื่อมต่อตรง; โดเมนเนมจะแก้ไขแบบ A/AAAA สลับกันและแข่งขันแบบ time-stagger สำหรับแต่ละที่อยู่ หาก family พังหรือที่ตายจะเสียเวลาเพียงเศษหนึ่ง RTT
- `hio::dns::current_resolver` / `try_current_resolver`: ดึงตัวแก้ไขชื่อ (resolver) ในเธรดของ core ปัจจุบัน

ฝ่ายบัฟเฟอร์และไฟล์เพิ่มอินเทอร์เฟซใหม่อีกสองรายการ:

- `hio::buf::ReadRentExt::append(buf)`: อ่านเข้าความจุที่เหลือของ `Vec` โดยตรงแล้วขยายความยาว หากความจุเหลือเป็นศูนย์จะคืนค่า `Ok(0)` โดยไม่มีการจัดสรรกลาง
- `AsyncWriteAtRent::write_at(&self, buf, off)`: การเขียนแบบระบุตำแหน่งเปลี่ยนเป็น shared receiver ฝั่งหลังส่งตาม offset ที่ระบุชัด การเขียนจากช่วงที่ไม่ทับกันหลายช่วงสามารถดำเนินการพร้อมกันได้

การ poll `Ctrl+C` / `SIGTERM` ดูที่ crate แยก [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c)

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
