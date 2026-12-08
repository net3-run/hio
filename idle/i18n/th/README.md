# hio_idle

ชั้นรับฟัง connection TCP ว่างแบบ batch ความหนาแน่นสูงของ hio ซึ่งรวมการรอว่างของ connection ระยะยาวจำนวนมากจาก "หนึ่ง async task ต่อ connection" ให้เหลือตาราง paging ชุดเดียวกับการ multiplex แบบ batch ของ OS

Hot path ของ `TcpStream` สำหรับ connection ที่ไม่ว่างปกติไม่ได้เพิ่ม feature gating หรือ byte พิเศษใด ๆ เลย; เมื่อโยน connection เงียบเข้า `IdleTcpSet<D, T>` แล้วเท่านั้น จึงจัดเก็บ socket native และ metadata `T` แบบ inline (ถ้ามี) เป็นชุดตามหน้า และรองรับ fast path แบบ frame สั้นของ `try_recv` / `try_send` / `rearm` โดยไม่ unpark และไม่ต้องจัดสรร task ใหม่

## การวัดใช้ความจำเปรียบเทียบจริง

ใช้ชุดทดสอบแยกโปรเซส [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (มี `CountingAlloc` สถิติ heap ทั่วโลกและการสุ่มค่า OS RSS โดย runtime ทุกตัวตรวจสอบ XOR digest แบบ echo สองทางให้เหมือนกัน):

Linux x86_64 (`sea` Ubuntu, connection ว่าง 20,000 เส้น, listening port 8 พอร์ต):

| runtime model | heap เพิ่มตอนว่าง (KiB) | heap เพิ่มสูงสุด (KiB) | heap ต่อ connection (B) | RSS เพิ่มตอนว่าง (KiB) | heap กู้คืนเมื่อปิดหมด |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (task ต่อ connection + buffer 4 KiB) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (bufferless `readable` ต่อ connection) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (task bufferless ต่อ connection) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, ไม่มี task ต่อ connection)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (เครื่อง local, connection ว่าง 2,000 เส้น, listening port 8 พอร์ต):

| runtime model | heap เพิ่มตอนว่าง (KiB) | heap เพิ่มสูงสุด (KiB) | heap ต่อ connection (B) | RSS เพิ่มตอนว่าง (KiB) | heap กู้คืนเมื่อปิดหมด |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

ในสเกล 20,000 connection, heap ว่างฝั่ง user-space ของ `hio-idle` เหลือเพียง 1/305 ของ `tokio-buf` และ 1/48 ของ `tokio-readable` โดยช่วง peak burst กู้คืน transient heap memory ได้มากกว่า 98% หลังกลับสู่สภาพ idle คงที่

## การออกแบบหลัก

- การจัดเก็บ slot แบบกะทัดรัด: `ParkedUnix<()>` คงที่ 8 bytes, `ParkedWin<()>` ไม่เกิน 40 bytes; อาศัย `PagedGenSlab<T>` แบบไม่มีย่อยประเภท `[MaybeUninit<T>; 64]` และ `hole_li` reuse hole แบบ $O(1)$, หลัง park connection เป็นชุดแล้วไม่คง task frame หรือ receive buffer ไว้
- Linux (`epoll_ctl_mod`): ใช้ descriptor `epoll` แบบฝังร่วม `EPOLLONESHOT`, `clear_read_ready` กระตุ้น drain รอบสองเฉพาะเมื่อลบ bit ready ที่ cache ไว้จริง; เส้นทางหลักของ `io_uring` และ `epoll` สำหรับ connection ปกติไม่มีการเปลี่ยนแปลงหรือตรวจสอบใด ๆ เลย
- macOS (piggyback rearm ด้วย `EV_ONESHOT`): `kqueue` แบบฝัง register เป็น one-shot เมื่อ event ปล่อยแล้ว kernel จะลบออกอัตโนมัติ, การเปลี่ยน `rearm` จัดเป็น batch แล้วส่งแบบ piggyback ในรอบ `kevent64` ถัดไป, `close` ปิด fd ตรง ๆ ไม่ต้องเรียก syscall `EV_DELETE`
- Windows (`WakePage` 512-byte aligned + zero-byte probe): ใช้ IOCP zero-byte `WSARecv` โดยไม่มี buffer (`ZeroRecvArm` / `ZeroRecvOwner`), ไม่ล็อก non-paged memory pool; ทุก 64 slot แชร์ `WakePage` 512-byte aligned ชุดเดียว, `RawWaker` ใช้ pointer provenance แบบเข้มงวด mask 9 bit ต่ำสุดเพื่อเข้าถึง page base และตรวจ generation กัน `Waker` dangling และ ABA
- Fast path แบบ inline: `try_recv`, `try_send`, `rearm` ทำ I/O แบบไม่ block และ rearm ในที่บน slot ที่ park อยู่โดยตรง, คำตอบสั้น ๆ ไม่กระตุ้น unpark, resample หรือ register ใหม่
- กู้คืนระดับ page: เมื่อ `close` หรือ `unpark` ทำให้ page ว่างเปล่าแล้ว เรียก `reclaim_idle()` เพื่อปล่อย `Slab` page ที่ว่างทั้งหมดและ `WakePageHandle` บน Windows กลับให้ allocator อย่างพร้อมหน้า

## Feature gating

- build ค่าเริ่มต้น: compile เฉพาะแพลตฟอร์ม host ปัจจุบันและส่วนรองรับ `PagedGenSlab` เท่านั้น
- `mock`: เปิด backend ความจำแบบ deterministic `MockIdleSet` สำหรับทดสอบข้ามแพลตฟอร์มที่ไม่ต้อง kernel และตัวอย่าง

## โครงสร้างไฟล์

- `src/lib.rs`: contract ของ `IdleKey`, `IdleEvent`, `IdlePollDriver` และ entry point รวม `IdleTcpSet<D, T>`
- `src/unix.rs`: `ParkedUnix<T>` 8 bytes ที่ Linux และ macOS แชร์, state bits และ main loop ของ `UnixPoller`
- `src/linux.rs`: `LinuxIdleSet<T>` บน nested `epoll`
- `src/macos.rs`: `MacIdleSet<T>` บน `EV_ONESHOT` และ batch piggyback queue
- `src/windows.rs`: `WakePage` 512B aligned, `ZeroRecvOwner` cancel guard และ `WinIdleSet<T>`
- `src/mock.rs`: `MockIdleSet<T>` ใต้ feature `mock`
- `examples/basic.rs`: ตัวอย่างรันได้ครบวงจรของการ park, รอพร้อม, unpark เพื่ออ่าน และกู้คืน page

## การใช้งานและ interface

ตัวอย่างรันได้ครบถ้วนต่อไปนี้ตรงกับ `examples/basic.rs`:

```rust
//! ตัวอย่างขั้นต่ำของการ park connection TCP ว่างเข้า `IdleTcpSet`

use std::{net::SocketAddr, rc::Rc};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_idle::{IdleEvent, IdleKey, idle_set};
use hio_mock::MockDriver;
use hio_net::{NetCore, Unbound};
use hio_tcp::TcpStream;
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, NetDriver, SockCfg, SockType, TcpDriver,
};

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(driver);

  exec.block_on(async move {
    let listener = {
      let unbound = core
        .driver()
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open listener");
      let sock = core.driver().sock_adopt(unbound).expect("adopt listener");
      let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback");
      core.driver().tcp_bind(&sock, addr).expect("bind");
      core.driver().tcp_listen(&sock, 16).expect("listen");
      sock
    };
    let addr = core.driver().tcp_local_addr(&listener).expect("local addr");

    let mut client = TcpStream::connect(core.clone(), addr)
      .await
      .expect("connect");
    let (raw, _) = core
      .driver()
      .tcp_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = TcpStream::from_unbound(core.clone(), Unbound::from_raw(raw)).expect("adopt");

    let mut set = idle_set(core).expect("idle set");
    let key = set.park(server).map_err(|(_, err)| err).expect("park");

    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        key: IdleKey::from_u64(0),
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait_ready");
      assert_eq!(cnt, 1);
      assert_eq!(out[0].key, key);
      let mut sock = set.unpark(out[0].key).expect("unpark");
      let (res, buf) = sock.read(vec![0u8; 4]).await;
      let n = res.expect("read");
      assert_eq!(&buf[..n], b"hi");
      set.reclaim_idle();
    });

    yield_now().await;
    let (res, _) = client.write(b"hi".to_vec()).await;
    res.expect("write");
    waiter.await.expect("join");
  });
}
```
