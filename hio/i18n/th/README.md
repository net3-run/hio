# hio

ส่วนหน้า (facade) ของรันไทม์แบบอะซิงโครนัสที่ใช้หนึ่งเธรดต่อหนึ่งคอร์. แอปพลิเคชันพึ่งพาเพียง crate นี้ตัวเดียว, แบ็กเอนด์ของแพลตฟอร์มถูกเลือกแบบสแตติก ณ เวลาคอมไพล์: Linux ใช้ io_uring หรือ epoll, macOS ใช้ kqueue, Windows ใช้ IOCP, และ bare-metal ใช้ completion ring ที่บอร์ดจัดหาให้.

ชื่อแพ็กเกจและชื่อไลบรารีเป็น `hio` ทั้งคู่. สัญลักษณ์การเชื่อมต่อ เช่น กลุ่มการจัดกำหนดการ, ป้ายกำกับชนิดช่องทาง และการแปลง kTLS ถูกทำเครื่องหมายเป็น `#[doc(hidden)]`; สัญญาแบ็กเอนด์ เช่น `DriverCfg`, `PollMode` ถูกเปิดเผยผ่าน `hio::r#trait` แทน, โดยพื้นผิวสาธารณะยึดตามโมดูลด้านล่างนี้.

เปิดใช้แต่ละ layer ตามความต้องการ: เน트워크 (TCP/UDP/UDS), ไฟล์, DNS, TLS, HTTP client, สัญญาณ, ตัวจับเวลา, การจัดตารางข้าม core และ channel ไม่มี global work stealing และไม่มี shared state ข้าม core แต่ละ core มี driver, buffer pool และ task queue เป็นของตัวเอง การทำงานข้าม core ทำได้แค่ผ่าน message และ wake เท่านั้น

## คุณสมบัติหลัก

- ตัวเดียวเท่านั้น: แอปเขียนแค่ `use hio::...` ส่วนแบ็กเอนด์และแพ็กเกจโดเมนถูกประกอบแบบสถิตผ่าน features การเลือกแพลตฟอร์มจะไม่ตกถึงทุกการเรียก
- เอกสารต่อ core: `Runtime` หนึ่งตัวขับเคลื่อน core หนึ่งตัว task ไม่ต้อง implement `Send` driver, buffer pool และ queue ไม่ข้าม thread
- ชื่อแทนแพลตฟอร์มแบบสแตติก: `PlatPlatform`, `PlatDriver` และ `PlatTopo` ถูกผูกกับระบบเป้าหมาย ณ เวลาคอมไพล์, โค้ดธุรกิจจะทำ monomorphization ตามค่าเหล่านี้; `PlatWake` คือแฮนเดิลการปลุกที่ส่งคืนจาก `local_wake`.
- ระดับฮาร์ดแวร์: `RuntimeBuilder` ตีความความลึกของวงแหวน วิธีการรอ และขีดจำกัดพูลบล็อคโดยอิงจากค่ากำหนดล่วงหน้าและการสำรวจฮาร์ดแวร์ ส่วน `Runtime::profile` รายงานค่าที่ใช้งานจริง
- จุดเข้าสองโหมด: `Runtime::block_on` ขับด้วยตนเอง, `#[hio::main]` และ `#[hio::test]` จะประกอบจุดเข้าแบบคอร์เดียวหรือ SMP ที่ขั้นตอนคอมไพล์
- feature แบบ orthogonal: เน트워크, ไฟล์, DNS, TLS, HTTP, สัญญาณ, channel, cross-core mesh ถูก gate แยกกัน layer ที่ไม่ได้เปิดจะไม่เข้า dependency graph
- façade แบบ bare-metal: ภายใต้ `target_os = "none"` compile ด้วย `#![no_std]` + `alloc` เก็บประเภท domain ไว้ แต่ตัด `Runtime` ที่ใช้เฉพาะ host ออก

## การใช้งานและ interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // สร้าง single-core runtime, event loop ถูก bind กับ thread ปัจจุบัน
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // task ไม่ต้อง Send สามารถ capture single-thread state เช่น Rc กับ RefCell ได้
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### รันไทม์คอร์เดียว

`Runtime::new` สร้างด้วยค่า default; หากต้องการระบุ เบ็กเอนด์, ขั้น หรือ pin core ให้ใช้ `RuntimeBuilder`

- `RuntimeBuilder::new`: default เป็น `Backend::Auto`, `ProfilePreset::Balanced`, ไม่ pin core
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` และ `Iocp`; ระบุ event loop ที่แพลตฟอร์มปัจจุบันไม่รองรับ `build` จะคืน `Unsupported`
- `preset` / `profile`: เลือกขั้น หรือติดตั้ง `HardwareProfile` ที่คำนวณไว้แล้วโดยตรง
- `pin_cpu` / `pin_li` / `numa_local`: bind กับ logical core ตัวเดียว, กลุ่ม core หรือ NUMA node ใกล้เคียง
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: granularity ของ timer wheel และเรขาคณิตของ ring
- `build`: สร้าง `Runtime`; poll หรือ registration ที่ kernel ปฏิเสธจะ fallback และ `profile` จะรายงานตามจริง

`Runtime` ให้:

- `block_on`: ขับ future หนึ่งตัวบน thread ปัจจุบัน ระหว่างเข้าจะติดตั้ง active driver context
- `spawn` / `spawn_in`: จัดงาน `!Send` เข้ากลุ่มการจัดกำหนดการของคอร์นี้ และคืนค่า `JoinHandle` ที่สามารถ await ได้; กลุ่มการจัดกำหนดการและตัวปรับแต่งส่วนแบ่งสามารถใช้งานได้จาก `hio::rt::tuning`.
- `spawn_blocking`: ส่ง closure แบบ blocking ให้ worker thread pool ที่ lazy-start บน core นี้
- `set_group_share` / `group_share`: ปรับ fair share ของ scheduling group
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: อ่าน driver, capability, ขั้น และ wake handle ของ core นี้
- `current_driver` / `try_current_driver`: ดึง driver ของ core ปัจจุบันจากภายใน runtime

### บัฟเฟอร์แบบคงที่

`hio::fs` เปิดเผยการอ่าน/เขียนบัฟเฟอร์ที่ลงทะเบียนซึ่งแบ็กเอนด์ใช้งานได้แล้ว โดยผู้เรียกไม่จำเป็นต้องระบุชื่อชนิด `io_uring`:

- `fixed_buf`: ระบุว่าไดรเวอร์ปัจจุบันมีบัฟเฟอร์ที่ลงทะเบียนแบบคงที่หรือไม่; `epoll`, `kqueue` และ IOCP คืนค่า `false`, bare-metal ไม่มี facade ชุดนี้.
- `register_buf_li` / `unregister_buf_li`: ลงทะเบียนหน่วยความจำที่ต่อเนื่องกันช่วงหนึ่งเป็นบัฟเฟอร์แบบคงที่, หน่วยความจำช่วงนี้ต้องไม่ถูกปล่อยหรือจัดสรรใหม่ในระหว่างการลงทะเบียน.

หลังการลงทะเบียน การเรียก `read_at` / `write_at` แบบปกติจะสลับไปใช้ `READ_FIXED` / `WRITE_FIXED` โดยอัตโนมัติเมื่อบัฟเฟอร์ทั้งก้อนอยู่ในสล็อตที่ลงทะเบียนไว้สล็อตใดสล็อตหนึ่ง, บัฟเฟอร์ที่อยู่นอกสล็อตดังกล่าวจะยังใช้เส้นทางปกติต่อไป. การถ่ายโอนแบบคงที่ยังคงถือความเป็นเจ้าของบัฟเฟอร์ เมื่อ future ถูกยกเลิก ไดรเวอร์จะคงบัฟเฟอร์ไว้จนกว่าจะเสร็จสิ้น ดังนั้นจึงไม่จำเป็นต้องมีอินเทอร์เฟซพอยน์เตอร์ดิบเพิ่มเติม. สาเหตุทั่วไปที่การลงทะเบียนล้มเหลวคือขีดจำกัด locked-memory ของเคอร์เนล ในกรณีนี้ `fixed_buf` ยังคงเป็น `true` ผู้เรียกควรตัดสินใจว่าจะลงทะเบียนต่อหรือไม่ตามค่าที่ส่งคืนจาก `register_buf_li`. `unregister_buf_li` เป็น `unsafe`: ต้องรอให้การถ่ายโอนแบบคงที่ทั้งหมดเสร็จสิ้นก่อนจึงจะยกเลิกการลงทะเบียนได้.

### Multi-core และ macro entry

`run_each` สร้าง `Runtime` ที่ bind กับแต่ละ core รัน closure ตัวเดียวกันแบบ symmetric แล้วเก็บผลตามลำดับ core

```rust
use hio_trait::Placement;

// 4 core แต่ละตัวคืน index ของตัวเอง
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` และ `#[hio::test]` ถูก re-export โดย [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) ภายใต้ feature `macro` ค่าเริ่มต้นคือ `mode = "master"`; เมื่อ `mode = "each"` แต่ละคอร์จะรัน 1 instance คืนค่าจากคอร์หมายเลข 0

```rust
use std::io;

// ประกอบ single-core entry แบบ static ตอน compile
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### ขั้นฮาร์ดแวร์

`ProfilePreset` มี `Balanced`, `Latency`, `Throughput` และ `LowMemory` `Runtime::profile` คืน ring depth, `poll_mode`, `napi`, `page_byte` ที่ driver รับจริง; คำขอที่ kernel ปฏิเสธจะแสดงเป็นค่า fallback ไม่เขียนค่าที่ขอไปว่าเป็นข้อเท็จจริง

### Re-export ของ module

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` และ `hio::tty` เปิดเผยประเภทของ crate ที่สอดคล้องตามฟีเจอร์ที่กำหนด `hio::rt` จัดให้ `Runtime`, `CoreCtx`, `run_each` และ alias แพลตฟอร์มแบบ static โดยตัวโมดูลย่อย `tuning` เปิดเผยการปรับแต่งกลุ่มตารางเวลา การพรีเอ็มป์ท และสถานะคอร์ ส่วน `hio::r#trait` จัดให้สัญญาแบ็กเอนด์เช่น `DriverCfg`, `PollMode` และ `SetupTier` `hio::time` จัดให้ `sleep`, `timeout` และ `interval` ส่วน `hio::topo` จัดให้การสำรวจโทโพโลยี รายการคอร์ที่พร้อมใช้งาน และการล็อกคอร์ `hio::tcp` จัดให้เพิ่มเติม `listen`, `listen_reused`, `connect` และ `connect_host` ส่วน `hio::idle` ภายใต้ฟีเจอร์ `idle-poll` จัดให้ `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` และ `idle_set_on` ส่วน `hio::dns` ภายใต้ฟีเจอร์ `tcp` รีส่งออก `connect_happy` และ `connect_happy_with` ส่วน `hio::tls` รีส่งออก `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` และ `ktls_compiled`

## Feature gate

| feature    | เปิดติดด้วย                     | ฟีเจอร์ที่เพิ่ม                                   |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| default     | `macro`                         | `Runtime`, alias แพลตฟอร์ม และ macro entry            |
| `macro`    | ไม่มี                          | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | ไม่มี                          | primitive ซิงค์คอร์เดียวของ `hio::sync`               |
| `mesh`     | ไม่มี                          | scheduling ข้ามคอร์ของ `hio::mesh`                   |
| `chan`     | `hio_chan/rt`                   | channel บล็อกและ async ของ `hio::chan`               |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | แบ็กเอนด์ `net`                | base ของ socket ใน `hio::net`                        |
| `tcp`      | `net`                           | TCP stream และ listener ของ `hio::tcp`               |
| `idle-poll`| `tcp`, `hio_idle`               | การฟัง TCP ออกจากกันแบบบัตช์ความหนาแน่นสูงใน `hio::idle` (ไม่มีโอเวอร์เฮดบนเส้นทางร้อนปกติ) |
| `udp`      | `net`                           | datagram และการส่ง/รับเป็น batch ของ `hio::udp`     |
| `uds`      | `net`                           | Unix domain socket ของ `hio::uds`                    |
| `dns`      | `net`, `udp`, `sync`           | resolver ของ `hio::dns`                              |
| `fs`       | แบ็กเอนด์ `fs`                 | async file ของ `hio::fs`                             |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | สตรีม TLS ใน `hio::tls`                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | HTTP client ของ `hio::req`                           |
| `req-json`  | `req`                           | JSON request body                                     |
| `signal`   | `hio_signal`, เบ็กเอนด์ `signal`     | สตรีมสัญญาณใน `hio::signal`                                 |
| `shm`      | `chan`                          | shared memory ของ `hio::shm`                         |
| `watch`    | แบ็กเอนด์ `watch`              | การ watch directory และ mount ของ `hio::watch`       |
| `proc`     | แบ็กเอนด์ `proc`               | subprocess ของ `hio::proc`                            |
| `tty`      | แบ็กเอนด์ `tty`                | terminal info ของ `hio::tty`                          |
| `ext`       | extension ของ `fs`, `net`       | file และ socket options ขยาย                          |
| `pass`     | `uds`                           | การส่งผ่านดีสคริปเตอร์ Unix Domain                                    |
| `bare`     | `hio_bare`                      | แบ็กเอนด์ bare-metal                                  |
| `full`      | ทั้งหมด                          | ประกอบเต็มรูปแบบ                                     |

`target_os = "none"` อนุญาตเฉพาะ slice `bare`, `net`, `fs` และ `watch`: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` และ `mock` ซึ่งใช้เฉพาะ host จะไม่ทำงานบน bare-metal หากเปิดจะออก `compile_error!` พร้อม diagnostic ที่ชัดเจน
