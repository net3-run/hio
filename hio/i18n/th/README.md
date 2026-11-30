# hio

façade ของ runtime แบบ asynchronize ต่อ core แต่ละตัว แอปขึ้นกับ crate ตัวเดียวนี้เท่านั้น เบ็กเอนด์แพลตฟอร์มถูกเลือกแบบ static ตอน compile: Linux ใช้ io_uring หรือ epoll, macOS ใช้ kqueue, Windows ใช้ IOCP, bare-metal ใช้ completion ring ที่ board ให้มา

เปิดใช้แต่ละ layer ตามความต้องการ: เน트워크 (TCP/UDP/UDS), ไฟล์, DNS, TLS, HTTP client, สัญญาณ, ตัวจับเวลา, การจัดตารางข้าม core และ channel ไม่มี global work stealing และไม่มี shared state ข้าม core แต่ละ core มี driver, buffer pool และ task queue เป็นของตัวเอง การทำงานข้าม core ทำได้แค่ผ่าน message และ wake เท่านั้น

## คุณสมบัติหลัก

- ขึ้นซ้อนเดียว: แอปเขียนแค่ `use hio::...` เบ็กเอนด์และแพ็กเกจ domain ถูกประกอบแบบ static ผ่าน feature การเลือกแพลตฟอร์มไม่ถูกตัดสินตอนเรียกทุกครั้ง
- เอกสารต่อ core: `Runtime` หนึ่งตัวขับเคลื่อน core หนึ่งตัว task ไม่ต้อง implement `Send` driver, buffer pool และ queue ไม่ข้าม thread
- alias แพลตฟอร์มแบบ static: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` ถูก bind กับระบบเป้าหมายตอน compile โค้ดธุรกิจจึงถูก monomorphize ตามนั้น
- ขั้นฮาร์ดแวร์: `RuntimeBuilder` คำนวณ ring depth, รูปแบบการรอ และ ceiling ของ blocking pool จาก preset และ hardware probe `Runtime::profile` รายงานค่าที่生效จริง
- ป้ายทางเข้าสองแบบ: `Runtime::block_on` ขับเคลื่อนด้วยมือ, `#[hio::main]` และ `#[hio::test]` ประกอบ entry แบบ single-core หรือ SMP แบบ symmetric ตอน compile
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

### Single-core runtime

`Runtime::new` สร้างด้วยค่า default; หากต้องการระบุ เบ็กเอนด์, ขั้น หรือ pin core ให้ใช้ `RuntimeBuilder`

- `RuntimeBuilder::new`: default เป็น `Backend::Auto`, `ProfilePreset::Balanced`, ไม่ pin core
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` และ `Iocp`; ระบุ event loop ที่แพลตฟอร์มปัจจุบันไม่รองรับ `build` จะคืน `Unsupported`
- `preset` / `profile`: เลือกขั้น หรือติดตั้ง `HardwareProfile` ที่คำนวณไว้แล้วโดยตรง
- `pin_cpu` / `pin_li` / `numa_local`: bind กับ logical core ตัวเดียว, กลุ่ม core หรือ NUMA node ใกล้เคียง
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: granularity ของ timer wheel และเรขาคณิตของ ring
- `build`: สร้าง `Runtime`; poll หรือ registration ที่ kernel ปฏิเสธจะ fallback และ `profile` จะรายงานตามจริง

`Runtime` ให้:

- `block_on`: ขับ future หนึ่งตัวบน thread ปัจจุบัน ระหว่างเข้าจะติดตั้ง active driver context
- `spawn` / `spawn_in`: ใส่ task แบบ `!Send` เข้า scheduling group ของ core นี้ คืน `JoinHandle` ที่ await ได้
- `spawn_blocking`: ส่ง closure แบบ blocking ให้ worker thread pool ที่ lazy-start บน core นี้
- `set_group_share` / `group_share`: ปรับ fair share ของ scheduling group
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: อ่าน driver, capability, ขั้น และ wake handle ของ core นี้
- `current_driver` / `try_current_driver`: ดึง driver ของ core ปัจจุบันจากภายใน runtime

### Multi-core และ macro entry

`run_each` สร้าง `Runtime` ที่ bind กับแต่ละ core รัน closure ตัวเดียวกันแบบ symmetric แล้วเก็บผลตามลำดับ core

```rust
use hio_trait::Placement;

// 4 core แต่ละตัวคืน index ของตัวเอง
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` และ `#[hio::test]` ถูก re-export โดย [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) ภายใต้ feature `macro` default คือ `mode = "master"`; เมื่อ `mode = "each"` แต่ละ core รัน instance หนึ่ง ตัว คืนค่าจาก core 0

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` และ `hio::tty` เปิดประเภทจาก crate ที่対応ผ่าน feature `hio::time` ให้ `sleep`, `timeout` และ `interval`; `hio::topo` ให้ topology probe, รายการ core ที่ใช้ และ pin core

## Feature gate

| feature    | เปิดติดด้วย                     | ฟีเจอร์ที่เพิ่ม                                   |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| default     | `macro`                         | `Runtime`, alias แพลตฟอร์ม และ macro entry            |
| `macro`     | ไม่มี                            | `#[hio::main]`, `#[hio::test]`                       |
| `mock`      | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`      | ไม่มี                            | sync primitive แบบ single-core ใน `hio::sync`       |
| `mesh`      | ไม่มี                            | cross-core scheduling ใน `hio::mesh`                 |
| `chan`      | `hio_chan/rt`                   | blocking และ async channel ใน `hio::chan`            |
| `bytes`     | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`       | เบ็กเอนด์ `net`                 | พื้นฐาน socket ใน `hio::net`                          |
| `tcp`       | `net`                           | TCP stream และ listener ใน `hio::tcp`                  |
| `udp`       | `net`                           | datagram และ batch send/recv ใน `hio::udp`           |
| `uds`       | `net`                           | Unix domain socket ใน `hio::uds`                      |
| `dns`       | `net`, `udp`, `sync`            | resolver ใน `hio::dns`                                |
| `fs`        | เบ็กเอนด์ `fs`                   | async file ใน `hio::fs`                               |
| `tls`       | `hio_tls/ktls`                  | TLS stream ใน `hio::tls`                              |
| `req`       | `tcp`, `dns`, `tls`, `fs`       | HTTP client ใน `hio::req`                             |
| `req-json`  | `req`                           | JSON request body                                     |
| `signal`    | `hio_signal`                    | signal stream ใน `hio::signal`                        |
| `shm`       | `chan`                          | shared memory ใน `hio::shm`                           |
| `watch`     | เบ็กเอนด์ `watch`               | directory และ mount watch ใน `hio::watch`            |
| `proc`      | เบ็กเอนด์ `proc`                | subprocess ใน `hio::proc`                             |
| `tty`       | เบ็กเอนด์ `tty`                 | terminal info ใน `hio::tty`                           |
| `ext`       | extension ของ `fs`, `net`       | file และ socket options ขยาย                          |
| `pass`      | `uds`                           | Unix domain file descriptor passing                   |
| `bare`      | `hio_bare`                      | เบ็กเอนด์แบบ bare-metal                              |
| `full`      | ทั้งหมด                          | ประกอบเต็มรูปแบบ                                     |

`target_os = "none"` อนุญาตเฉพาะ slice `bare`, `net`, `fs` และ `watch`: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` และ `mock` ซึ่งใช้เฉพาะ host จะไม่ทำงานบน bare-metal หากเปิดจะออก `compile_error!` พร้อม diagnostic ที่ชัดเจน
