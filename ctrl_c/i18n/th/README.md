# hio_ctrl_c

หน้าจอ TUI, game loop หรือโปรแกรมเรนเดอร์โดยทั่วไปไม่สามารถ `.await` กลางเฟรมได้ เมื่อกระบวนการได้รับ `Ctrl+C` มันจะถูก terminate กลางทางในระหว่างกำลัง output ทำให้ไม่ทันกู้คืนสถานะเทอร์มินัล

`hio_ctrl_c` ติดตั้ง signal listener แบบครั้งเดียวสำหรับ runtime ของ [hio](https://crates.io/crates/hio) บันทึก `Ctrl+C` (รวมถึง `SIGTERM` บน Unix) ลงใน latch ที่แชร์ข้าม core โดยไม่มี lock แล้วโค้ดฝั่งธุรกิจสามารถ active poll ได้หลังจบแต่ละเฟรม

การ intercept signal เพียงชะลอเวลา terminate ไม่กลืนคำขอ exit: เมื่อตรวจจับ signal แล้ว ฝั่ง caller เป็นผู้ตัดสินใจว่าจะกู้คืนเทอร์มินัล บันทึกความคืบหน้า หรือ exit ตรง ๆ

## การใช้งาน

ดูโค้ดตัวอย่างได้ที่ [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs)

คำสั่งรัน: `cargo run -p hio_ctrl_c --example watch`

```rust
//! รอ Ctrl+C แล้วรายงานผล
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` ต้องรันอยู่ใน hio runtime การคืนค่า `false` หมายความว่าไม่มี runtime ปัจจุบัน พฤติกรรมดีฟอลต์ของ OS จะไม่เปลี่ยนแปลง

### Poll ในลูปเฟรม

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // วาดหนึ่งเฟรม แล้วตรวจสอบว่าได้รับ interrupt หรือไม่
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` อ่านแบบ acquire ครั้งเดียวเท่านั้น ไม่ allocate ไม่ใช้ lock สามารถเรียกทุกเฟรมบน hot path ได้

### แจ้งการข้าม core

`flag()` คืนค่า `hio::signal::ShutdownFlag` ระดับล่าง ค่าใช้จ่ายในการ clone คือการนับ reference count หนึ่งครั้ง สามารถส่งต่อให้ core การประมวลผลอื่นหรือ blocking thread เพื่อ poll ได้

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // ส่ง flag ให้ core อื่นที่ต้องการรับรู้การ terminate
  while !flag.hit() {
    // ...
  }
}
```

### รัน cleanup ครั้งเดียวก่อน exit

`watch_with` เรียก closure เมื่อรับ signal ครั้งแรก เหมาะกับกู้คืนเทอร์มินัล flush ข้อมูลลงดิสก์ หรือพิมพ์สถิติ; signal ซ้ำจะไม่ trigger อีก

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // กู้คืนเทอร์มินัล บันทึกความคืบหน้า
  }));
  // ลูปหลัก
}
```

หากต้องการรับฟัง Unix `SIGTERM` พร้อมกัน ให้ใช้ `watch_shutdown` หรือ `watch_shutdown_with` แทน

## Interface

### CtrlC

Latch ที่ clone ได้พร้อมจุดเข้า listener

- `CtrlC::new()`: สร้าง latch ในสถานะ idle ไม่ติดตั้ง signal handler
- `watch()`: ติดตั้ง listener สำหรับ `Ctrl+C` ใน hio runtime ปัจจุบัน คืนค่าว่าติดตั้งสำเร็จหรือไม่
- `watch_shutdown()`: รับฟัง Unix `SIGTERM` เพิ่มเติม บน Windows รับฟังแต่ `Ctrl+C`
- `hit()`: Latch ถูก set โดย signal หรือคำขอ manual แล้วหรือไม่
- `set()`: Set manual ใช้ได้กับ test, ปุ่ม custom หรือ forward แหล่ง exit อื่น
- `flag()`: Clone `ShutdownFlag` ระดับล่าง ให้ core อื่น poll

แต่ละครั้งที่เรียก `watch` / `watch_shutdown` จะติดตั้ง listener task แยกกัน task อยู่กับ runtime ปัจจุบัน และคงอยู่ตลอด lifecycle ของ runtime

### watch_with และ watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

ติดตั้ง listener ใน runtime ปัจจุบัน และรัน `on_signal` ครั้งเดียวเมื่อรับ signal ครั้งแรก closure รันใน signal task ไม่สามารถ block ได้; หากต้องการ async cleanup ควร wake task ฝั่งธุรกิจผ่าน channel

คืนค่า `false` หมายความว่าไม่มี hio runtime ปัจจุบัน listener ไม่ได้ถูกติดตั้ง

## ความสัมพันธ์กับ hio::signal

Latch reuse `hio::signal::ShutdownFlag` โดยตรง ไม่มี channel หรือ lock ชุดที่สอง:

- `CtrlC` คือ wrapper บางรอบ `ShutdownFlag` มีหน้าที่หา runtime driver ปัจจุบันตอน `watch`
- Signal backend, dedup และข้าม core wake เป็นหน้าที่ของ `hio::signal`; crate นี้ไม่ register global state ใด ๆ
- รองรับ Unix และ Windows; target อื่นจะ error ตอน compile
