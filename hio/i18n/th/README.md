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

### สัญญาณและ Ctrl+C

`hio::signal` เปิดเผยสตรีมสัญญาณ การรอแบบครั้งเดียว การโอเวอร์โหลดและล็อคปิดการทำงาน ตลอดจนจุดเข้าของ Ctrl+C ที่ผูกกับรันไทม์ปัจจุบันโดยนัย `ShutdownFlag` จะบันทึก Ctrl+C (`watch_ctrl_c_shutdown` ยังรวมถึง `SIGTERM` ของ Unix ด้วย) ไว้ในล็อคที่สามารถแชร์ข้ามคอร์ได้ สำหรับลูปเฟรมที่ไม่สามารถรอได้ เพียงแค่ตรวจสอบ `hit` ระหว่างแต่ละเฟรม

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // การเรียกใช้นอกช่วงรันไทม์จะคืนค่าข้อผิดพลาด ไม่ได้ถูกย่อเป็น false อีกต่อไป
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // กู้คืนเทอร์มินัล พิมพ์สรุป แล้วออกจากระบบ
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: สร้างล็อค ตรวจสอบ อ่านชนิดของสัญญาณ ตั้งค่าและรีเซ็ตด้วยตนเอง
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: ฟังสัญญาณ Ctrl+C และสัญญาณปิดตามลำดับบนรันไทม์ปัจจุบัน บันทึกการส่งสัญญาณลงในล็อคที่มีอยู่และคืนค่า `SignalWatch` ด้านหลัง การเรียกใช้นอกช่วงรันไทม์จะคืนค่าข้อผิดพลาด
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: เรียกใช้ฟังก์ชันคอลแบ็กหนึ่งครั้งเมื่อมีการส่งสัญญาณครั้งแรก โดยงานยังคงเป็นของรันไทม์ปัจจุบัน

เมื่อ `SignalWatch` ถูกทิ้ง จะยกเลิกเพียงฮันเดิลเท่านั้น งานที่ฟังอยู่ยังคงอยู่กับรันไทม์ หากต้องการยกเลิก ให้เรียกใช้ `abort` ของมัน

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

### เซิร์ฟเวอร์ HTTP

เมื่อเปิดใช้งานฟีเจอร์ `srv` แล้ว `hio::srv` จะผูก `hio_srv` เข้ากับไดรเวอร์ของแพลตฟอร์มปัจจุบัน และมี `Server::bind` กับ `with_ctrl_c` ที่ดึงรันไทม์ปัจจุบันมาใช้โดยนัย:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // ที่อยู่ที่ใช้ฟังจะถูกผูกเข้ากับคอร์ของรันไทม์ และล็อค Ctrl+C ก็จะถูกติดตั้งตามไปด้วย
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: ผูกกับคอร์ของรันไทม์ปัจจุบัน คอร์เครือข่ายที่ระบุ หรือซ็อกเก็ตที่กำลังฟังอยู่
- `with_ctrl_c`: ติดตั้งการตรวจสอบ Ctrl+C / `SIGTERM` ซึ่ง `serve` จะเปิดใช้งานเพียงครั้งเดียว เทียบเท่ากับการส่ง `ShutdownFlag::new()` เข้าไป
- `as_inner` / `into_inner`: ดึง `hio_srv::Server` ที่มีพารามิเตอร์ไดรเวอร์แบบชัดเจนกลับมา
- `with_tls` และ `serve_h3` ถูกเพิ่มเข้ามาโดยฟีเจอร์ `srv-tls` และ `srv-h3` ตามลำดับ

### ขั้นฮาร์ดแวร์

`ProfilePreset` มี `Balanced`, `Latency`, `Throughput` และ `LowMemory` `Runtime::profile` คืน ring depth, `poll_mode`, `napi`, `page_byte` ที่ driver รับจริง; คำขอที่ kernel ปฏิเสธจะแสดงเป็นค่า fallback ไม่เขียนค่าที่ขอไปว่าเป็นข้อเท็จจริง

### Re-export ของ module

`hio::buf`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::cert`、`hio::req`、`hio::srv`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` และ `hio::tty` จะเปิดเผยประเภทของ crate ที่สอดคล้องกันตาม feature ที่เกี่ยวข้อง `hio::rt` มี `Runtime`、`CoreCtx`、`run_each` และ alias แพลตฟอร์มแบบ static (รวมถึง `PlatWake`) โดยโมดูลย่อย `tuning` เผยการปรับแต่งกลุ่ม scheduling、preemption และสถานะคอร์; `hio::r#trait` มี contract สำหรับ backend อย่าง `DriverCfg`、`PollMode` และ `SetupTier` `hio::time` มี `sleep`、`timeout`、`interval`、`TimerSlot` และการอ่าน wall-clock; `hio::slab` เพิ่ม re-export linked list แบบ intrusive、`WakerSlot`、`WeakHookList` และคิวแบบ defer; `hio::buf` เพิ่ม re-export `ManagedBuf` และ primitive การคัดลอกแบบ pooling; `hio::sync` มี broadcast channel `watch`; `hio::topo` มีการตรวจจับโทโพโลยี、รายการคอร์ที่ว่าง และการ bind คอร์ `hio::tcp` ยังมี `listen`、`listen_reused`、`connect` และ `connect_host`; `hio::idle` ภายใต้ feature `idle` มี `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with` และ `idle_set_on`; `hio::dns` ภายใต้ feature `tcp` re-export `connect_happy` และ `connect_happy_with`; `hio::tls` re-export `TlsSplit`、`TlsReadHalf`、`TlsReadIo`、`TlsWriteHalf` และ `ktls_compiled`; `hio::cert` ภายใต้ feature `cert` รวมและ re-export `hio_cert` และ `hio_cert_trait`; `hio::signal` ยังมี `ShutdownFlag`、`ReloadFlag`、`PlatSignal`、`PlatControl`、`open_signal`、`open_control`、`watch_reload` และ `watch_ctrl_c*` ตัวเข้าถึงบริบทเธรดและ hook หลังการปลุกถูกดึงใช้จาก root ของ crate ทั้งหมด: `current_driver`、`current_net_core`、`current_resolver` (รวมถึงรูปแบบ `try_`) และ `register_wake_hook` / `unregister_wake_hook`

## Feature gate

| feature    | เปิดติดด้วย                     | ฟีเจอร์ที่เพิ่ม                                   |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| ค่าเริ่มต้น       | `macro`, `epoll`, `uring`       | `Runtime`, ชื่อเล่นของแพลตฟอร์ม, จุดเข้าของมาโคร และลูปเหตุการณ์เริ่มต้น            |
| `macro`    | ไม่มี                          | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | ไม่มี                          | primitive ซิงค์คอร์เดียวของ `hio::sync`               |
| `mesh`     | ไม่มี                          | scheduling ข้ามคอร์ของ `hio::mesh`                   |
| `chan`     | `hio_chan/rt`                   | channel บล็อกและ async ของ `hio::chan`               |
| `net`      | แบ็กเอนด์ `net`                | base ของ socket ใน `hio::net`                        |
| `tcp`      | `net`                           | TCP stream และ listener ของ `hio::tcp`               |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` การฟัง TCP ที่ว่างงานจำนวนมากแบบหนาแน่น (ไม่มีค่าใช้จ่ายในเส้นทางปกติ) |
| `udp`      | `net`                           | datagram และการส่ง/รับเป็น batch ของ `hio::udp`     |
| `uds`      | `net`                           | Unix domain socket ของ `hio::uds`                    |
| `dns`      | `net`, `udp`, `sync`           | resolver ของ `hio::dns`                              |
| `fs`       | แบ็กเอนด์ `fs`                 | async file ของ `hio::fs`                             |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` สตรีม TLS ในระดับผู้ใช้                             |
| `cert`     | `tls`、`hio_cert`、`hio_cert_trait` | สัญญาการแคชและโหลดใบรับรองแบบไดนามิกบนคอร์เดียวใน `hio::cert`               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | การปลดภาระ TLS ในเคอร์เนลแบบเลือกได้หลังจากการเจรจาต่อรอง                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | HTTP client ของ `hio::req`                           |
| `req-json`  | `req`                           | JSON request body                                     |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` เซิร์ฟเวอร์ HTTP                              |
| `srv-mw`   | `srv`                          | `hio::srv` มิดเดิลแวร์ HTTP แบบทั่วไป                          |
| `srv-tls`  | `srv`、`tls`                   | การจับมือ TLS ของฝั่งเซิร์ฟเวอร์                                      |
| `srv-h2`   | `srv`                           | เซิร์ฟเวอร์ HTTP/2                                        |
| `srv-h3`   | `srv-tls`、`udp`                | เซิร์ฟเวอร์ HTTP/3                                        |
| `srv-cert` | `srv-tls`、`cert`              | เซิร์ฟเวอร์ TLS ที่ resolve ใบรับรองแบบไดนามิกตาม SNI                      |
| `signal`   | `hio_signal`, เบ็กเอนด์ `signal`     | สตรีมสัญญาณใน `hio::signal`                                 |
| `shm`      | `hio_queue`                     | `hio::shm` หน่วยความจำที่ใช้ร่วมกัน                                  |
| `watch`    | แบ็กเอนด์ `watch`              | การ watch directory และ mount ของ `hio::watch`       |
| `proc`     | แบ็กเอนด์ `proc`               | subprocess ของ `hio::proc`                            |
| `tty`      | แบ็กเอนด์ `tty`                | terminal info ของ `hio::tty`                          |
| `ext`      | `hio_fs`                       | ฟังก์ชันอำนวยความสะดวกสำหรับส่วนขยายระบบไฟล์ `hio_fs::ext`                    |
| `bare`     | `hio_bare`                      | แบ็กเอนด์ bare-metal                                  |
| `full`     | `macro`、`sync`、`mesh`、`chan`、`idle`、`tcp`、`udp`、`uds`、`shm`、`watch`、`ext`、`proc`、`tty`、`signal`、`dns`、`fs`、`tls`、`cert`、`req-json`、`srv-mw`、`srv-h2`、`srv-h3`、`srv-cert` | รวม `srv-h2`/`srv-h3`/`srv-cert` ไม่รวม `mock` และ `bare` |

บน `target_os = "none"` สามารถคอมไพล์สไลซ์ `bare`、`net`、`fs`、`watch`、`proc`、`tty` และ `shm` ได้；`Runtime` ที่เฉพาะสำหรับโฮสต์ รวมถึง `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` และระดับโฮสต์อื่นๆ ไม่พร้อมใช้งาน เมื่อเปิดใช้งานแล้วจะไม่สามารถคอมไพล์ได้ (`unresolved import` หรือขาด `std`)。
