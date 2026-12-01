[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

ฐานส่วนรวมของสแต็กเครือข่าย hio จัดส่วนที่ backend ส่งข้อมูลแต่ละตัวใช้ร่วมกันให้อยู่ในชั้นเดียว: การ parse ค่าตัวหนังสือแห่งที่อยู่แบบ in-place, พูลบัฟเฟอร์ที่สร้างแบบ lazy ต่อคอร์, ตัวสร้างตัวเลือกซ็อกเก็ต และมือจับซ็อกเก็ตแบบ linear ที่ยังไม่มีคอร์ใดรับไป

อินเทอร์เฟซออกแบบรอบ event loop แบบ single-core `NetCore<D>` ถือ driver หนึ่งตัวและพูลบัฟเฟอร์หนึ่งตัว `Unbound<D>` หมายถึงซ็อกเก็ตที่ตั้งค่าแล้วแต่ยังไม่ได้ลงทะเบียน `ToSockAddr` parse เฉพาะที่อยู่ตัวเลข ไม่ทำ DNS lookup

## จุดเด่นหลัก

- การ parse ที่อยู่แบบ zero-allocation: `to_sock_addr` และ `first_sock_addr` ของ `ToSockAddr` parse ข้อความเป็น `SocketAddr` แบบ in-place ไม่ทำ DNS resolution `SingleAddrIter` เก็บผลลัพธ์ใน `Option<SocketAddr>` บนสแต็ก `size_hint`, `count` และ `ExactSizeIterator::len` ล้วนคำนวณจาก field เดียวนี้ Implement แล้วสำหรับ `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` และ `&T`; ข้อความไม่ถูกต้องคืน `NetError::InvalidAddr`, แหล่งข้อมูลว่างคืน `NetError::EmptyAddr`
- พูลบัฟเฟอร์แบบ lazy: `NetBufPool<D>` ใช้ `OnceCell` สองตัวเก็บพูลที่ driver ดูแลและพูล arena โลคอลแยกกัน `NetBufPool::new` และ `NetCore::new` สร้างเฉพาะสล็อตว่าง ไม่ allocate บัฟเฟอร์; `driver_pool` เรียกครั้งแรกจึงขอจาก `NetDriver::buf_pool_new`, ถ้า fail ไม่ cache, เรียกครั้งถัดไปลองใหม่; `local_pool` เรียกครั้งแรกจึงสร้างพูลด้วย `BufPool::with_cfg` `alloc(size)` เลือก `SizeClass` เล็กสุดที่วาง `size` ได้, `alloc_class(class)` หยิบขนาดที่กำหนดตรงๆ
- hook ฟื้นคืน 1 Hz: พูลโลคอลเมื่อสร้าง ถ้าอยู่ใน `hio_exec::CoreContext` แล้ว จะลงทะเบียนเป็น `ReclaimHook` ผ่าน `hio_exec::try_register_reclaim`, tick ฟื้นคืนทุกวินาทีของ executor จะเรียก `on_reclaim` ปล่อย arena ว่าง `is_reclaim_registered` รายงานผลลงทะเบียน; ถ้ายังไม่อยู่ใน context พูลจะยังไม่ได้ลงทะเบียน สามารถสร้างพูลก่อนเริ่ม event loop ได้ `trim_idle_rss(now_ns)` กระตุ้นกระบวนการฟื้นคืนเดียวกันด้วยมือเมื่อพูลมีอยู่แล้ว พูลที่ยังไม่สร้างจะไม่ถูกสร้างเพราะสิ่งนี้; `NetBufPool` ถอนการลงทะเบียน hook เมื่อ destruct
- มือจับซ็อกเก็ตแบบ linear ไม่ bind: `Unbound<D>` ห่อ `NetDriver::UnboundSock`, เก็บ `Domain` และ `SockType`, ย้ายข้ามเธรดแบบ move โดยค่า `adopt` ใช้งานมือจับและเรียก `NetDriver::sock_adopt` บนคอร์ปลายทาง ดังนั้น descriptor เดียวกันจึงไม่สามารถลงทะเบียนได้สองครั้ง `SockOpt` เป็น builder แบบ Copy ของ `SockCfg`, ให้ `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` และ `with_v6_only` `NetCore<D>` ใช้ `Rc` สองตัวแชร์ driver และพูล, `clone` เพิ่มแค่ reference count
- coupling ต่ำและไร้ thread synchronization: crate ขึ้นกับ `thiserror` นอกเหนือจาก `hio_trait`, `hio_buf` และ `hio_exec`, ไม่ขึ้นกับ `hio_sync`, `hio_dns` หรือ protocol crate `NetBufPool` ใช้ `PhantomData<*mut ()>` รักษา `!Send + !Sync`, `NetCore<D>` รับ constraint เดียวกันผ่าน `Rc<NetBufPool<D>>` ที่อยู่ในนั้น; ข้ามเธรด move เฉพาะ ownership ของ `Unbound<D>` สถานะในพูลจัดด้วย `Rc`, `Cell` และ `RefCell`, ไม่มี atomic instruction หรือ lock

## โครงสร้างโมดูล

- `src/lib.rs`: การประกาศโมดูล, เอกสารระดับ crate, constraint lint ระดับ global และ re-export ที่ราก crate
- `src/error.rs`: แขน fail ของ `NetError`, alias `Result<T>` และการแปลงเป็น `std::io::Error`
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` และการ implement แหล่งที่อยู่ทั้งหมด
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` และ `DEFAULT_DRIVER_BUF_LEN`
- `src/sock.rs`: `SockOpt`, `Unbound<D>` และ `NetCore<D>`
- `examples/net_base.rs`: demo สมบูรณ์ของการ parse ที่อยู่, พูลบัฟเฟอร์แบบ lazy และซ็อกเก็ตไม่ bind

## ตัวอย่างการใช้งาน

ตัวอย่างที่ runnable สมบูรณ์ด้านล่างตรงกับ `examples/net_base.rs`:

```rust
//! Parse socket addresses in place, borrow lazily created pool buffers and
//! adopt a linear unbound socket on one core.

use std::{
  error::Error,
  net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use hio_buf::SizeClass;
use hio_exec::CoreContext;
use hio_mock::MockDriver;
use hio_net::{DEFAULT_DRIVER_BUF_CAP, DEFAULT_DRIVER_BUF_LEN, NetCore, SockOpt, ToSockAddr};
use hio_trait::{Domain, DriverCfg, SockType};

/// Parses text and value sources without touching the heap.
fn parse_demo() -> Result<(), Box<dyn Error>> {
  // A text literal is parsed in place: no DNS lookup and no intermediate
  // string. IPv4 and IPv6 literals share the same entry point.
  let v4 = "127.0.0.1:8080".first_sock_addr()?;
  let v6 = "[::1]:443".first_sock_addr()?;
  assert_eq!(v4.to_string(), "127.0.0.1:8080");
  assert_eq!(v6.to_string(), "[::1]:443");

  // An address value plus a port is already in memory, so the tuple source
  // only wraps it into a `SocketAddr`.
  let pair4 = (IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 9000).first_sock_addr()?;
  let pair6 = (IpAddr::V6(Ipv6Addr::LOCALHOST), 9001).first_sock_addr()?;
  assert_eq!(pair4.to_string(), "10.0.0.1:9000");
  assert_eq!(pair6.to_string(), "[::1]:9001");

  println!("v4={v4} v6={v6} pair4={pair4} pair6={pair6}");
  Ok(())
}

/// Creates both pools on first use and adopts one unbound socket.
fn core_demo() -> Result<(), Box<dyn Error>> {
  let cfg = DriverCfg::new();
  let (driver, _wake) = MockDriver::new(&cfg)?;
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  let core = NetCore::new(driver);

  // `NetCore::new` wraps an uninitialised pool: neither backing pool exists
  // yet, so constructing the core allocates no buffer storage.
  assert!(!core.pool().is_driver_init());
  assert!(!core.pool().is_local_init());
  assert!(!core.pool().is_reclaim_registered());

  // The first local borrow creates the arena pool. Because this runs inside an
  // entered core context, the pool also registers its 1 Hz reclaim hook.
  let block = core.pool().alloc_class(SizeClass::K1);
  assert_eq!(block.class(), SizeClass::K1);
  assert_eq!(block.cap(), SizeClass::K1.block_size());
  assert_eq!(block.len(), 0);
  assert!(core.pool().is_local_init());
  assert!(core.pool().is_reclaim_registered());

  // `alloc` picks the smallest class that holds the requested size.
  let sized = core.pool().alloc(3000).expect("3000 fits a size class");
  assert_eq!(sized.class(), SizeClass::K4);
  assert_eq!(sized.cap(), SizeClass::K4.block_size());

  // The driver-owned receive pool is created by the backend on its first
  // borrow and cached afterwards; a failed creation would not be cached.
  let pool = core.pool().driver_pool(core.driver())?;
  assert_eq!(pool.total_cap(), usize::from(DEFAULT_DRIVER_BUF_CAP));
  assert_eq!(pool.buf_len(), DEFAULT_DRIVER_BUF_LEN as usize);
  assert!(core.pool().is_driver_init());

  // Options are a copyable builder over the contract's `SockCfg`.
  let opt = SockOpt::new()
    .with_reuse_addr_port()
    .with_nodelay(true)
    .with_buf_size(64 * 1024, 32 * 1024);
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &opt)?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);

  // `Unbound` is a linear handle: adoption consumes it and registers it on
  // this core, so the same descriptor cannot be adopted twice.
  let sock = unbound.adopt(core.driver())?;
  println!("adopted socket: {sock:?}");
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  parse_demo()?;
  core_demo()?;
  Ok(())
}
```

## บริบทการออกแบบ

`ToSocketAddrs` ของ std library ส่งข้อความไปให้ DNS resolution, อาจ allocate, อาจ block, และผูกการ parse ตัวเลขกับการ parse ชื่อใน path เดียวกัน `hio_net` รับเฉพาะที่อยู่ตัวเลข: ส่งข้อความให้ `SocketAddr::parse` แบบ in-place, ทิ้งตัวอักษร domain ให้ `hio_dns` ในชั้นบน `ToSockAddr` ใช้ trait รวมแหล่งข้อมูลทั้งข้อความ, `SocketAddr`, tuple ของที่อยู่กับ port และ array, โค้ด protocol ไม่ต้องแยกว่าผู้เรียกส่งอะไรมา; `SingleAddrIter` ทำให้ผลลัพธ์เดี่ยวกลับได้ในรูป iterator โดยไม่ต้อง boxing หรือ allocate `Vec`

การเลือกพูลบัฟเฟอร์ขึ้นอยู่กับว่า connection ใช้ managed receive จริงหรือไม่ โปรแกรมที่ส่ง-รับเฉพาะซ็อกเก็ตธรรมดาไม่ต้องใช้พูล driver, โปรแกรมที่ parse protocol น้อยๆ ก็ไม่ต้องใช้ arena ใหญ่ `OnceCell` สองตัวชะลอการสร้างไปจนถึง borrow ครั้งแรก, `NetBufPool::new` เองไม่สร้าง heap allocation, `NetCore::new` allocate `Rc` แค่ตัวเดียวสำหรับ shared handle; ผล fail ของ `driver_pool` ไม่เขียนลงสล็อต หลีกเลี่ยง transient error หนึ่งครั้งทำให้พูลใช้ไม่ได้ตลอด พูล driver allocate โดย backend ตามจำนวนบล็อกคงที่, พูลโลคอล map arena ตามขนาด, ทั้งสองมีหน้าที่ต่างกัน จึงไม่ trigger กัน

arena ขยายเมื่อ traffic พุ่ง, หลังพุ่งจบ บล็อกว่างยังครอบครอง mapped pages แต่ละคอร์มี reclaim tick ของ executor แล้ว, พูลแค่ลงทะเบียนเป็น `ReclaimHook` ไม่ต้องมี timer หรือ background เธรดเอง; granularity หนึ่งวินาทีเพียงพอสำหรับ reclaim หน่วยความจำว่าง โดยที่ reclaim เองไม่เป็นภาระ Reclaim พ่วงกับ executor ไม่พ่วงกับพูล: การตัดสินว่าว่างมีแหล่งนาฬิกาเดียว, พูลไม่ต้องถือ timer เอง และไม่ต้องสมมติว่าตัวเองอยู่ใน loop ที่รันอยู่

ซ็อกเก็ต descriptor ลงทะเบียนได้ครั้งเดียว, `Unbound` ใช้ `adopt` แบบ consume เขียน constraint นี้เข้า type system: มือจับส่งแบบ move, หลัง adopt ค่าเดิมไม่มีอีกแล้ว พูลสถานะเป็นของ single-core, `!Send + !Sync` ของ `NetBufPool` ทำให้การ share ข้ามเธรดเป็น compile error; ข้ามคอร์ move เฉพาะ `Unbound`, มือจับดิบที่ถือไว้เป็น `Send` ดังนั้นไม่ต้องการ atomic counter หรือ lock, ความถูกต้องถูก guarantee ด้วย ownership ไม่ใช่ synchronization primitive
