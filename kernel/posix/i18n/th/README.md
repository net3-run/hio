# hio_posix

ฐาน POSIX ทั่วไปของ hio runtime รวบรวมความสามารถ Unix ธรรมดาที่ backend ของ Linux และ macOS ใช้ร่วมกัน: การ retry syscall, ที่อยู่และตัวเลือกของ socket, Unix domain socket, การเรียกใช้ filesystem และการแมปสัญญาณ การตรวจจับ topologie เฉพาะ Linux, signal engine, การสแกน directory แบบ batch, การ spawn process และการ monitor ไฟล์ จัดโดย [hio_linux_sys](https://docs.rs/hio_linux_sys); ส่วน mapping shared memory และการ encode environment ของ subprocess ที่ portable ยังไว้ที่นี่ ส่วน blocking file pool และ contract ของไฟล์ทั่วไป จัดโดย [hio_fsblock](https://docs.rs/hio_fsblock)

readiness loop ของ backend ทั้งสองระบบต่างกัน แต่ syscall พื้นฐานแทบจะเหมือนกัน จึงวางโค้ดส่วนนี้ไว้รวมที่เดียว backend แต่ละตัวเก็บเฉพาะ completion mechanism ของตัวเอง ความแตกต่างของการ adapt กับ kernel แสดงรวมใน `cfg` branch

## คุณสมบัติหลัก

- encode ที่อยู่ socket ครั้งเดียว: `SockAddrBuf` รองรับทั้งที่อยู่ความยาวคงที่ของ Linux และพรีฟิックス `sin_len` ของ Darwin, bind, connect, accept และการ query ชื่อใช้ร่วมกัน
- ลดโค้ด Unix domain socket ซ้ำจาก 3 ฉบับเหลือ 1: `SockAddrUn`, `bind_fd`, `reclaim_stale` จัดการเส้นทางไฟล์, abstract namespace ของ Linux และการตรวจจับ socket ที่ค้างร่วมกัน
- การแมปสัญญาณแบบรวม: การแปลงระหว่างหมายเลขสัญญาณ POSIX กับ `SignalKind` มีเพียงฉบับเดียว `sigaction` handler, slot ของ wakeup descriptor และ registry ระดับ process ของ Linux อยู่ใน hio_linux_sys; macOS `kqueue` เก็บกลไกการติดตั้งและส่งต่อของตัวเองไว้
- shared memory แบบ portable: `PosixShm` จัดการ mapping `MAP_SHARED`, การตรวจสอบความยาวของ backing object, การรับและปล่อย descriptor ไว้ในที่เดียว ส่วนวิธีสร้างยังให้ backend แต่ละตัวจัดการ
- ฐาน subprocess: `encode_env_pair` / `build_envp` เสร็จสิ้นการ encode environment ก่อน fork หรือ `posix_spawn`, `proc_kill` ส่งสัญญาณมาตรฐานแบบรวม
- registry ของ weak hook: `AuxList` ใช้ `WeakHookList` จาก [hio_slab](https://docs.rs/hio_slab) สำหรับเก็บ drain hook, ทุก round จะ upgrade hook ที่ยังมีชีวิตอยู่เป็น `Rc` แล้วส่งให้ caller; callback รันหลัง borrow สิ้นสุด, วนซ้ำเข้าได้, hook ที่ตายแล้วถูกตัดทิ้งพร้อมการ drain รอบเดียวกัน

## Feature gate

| ชื่อ feature | เปิดด้วย | ความสามารถใหม่ |
| ------------ | -------- | -------------------------------------------------------------------------- |
| feature ว่างตามค่าเริ่มต้น | ไม่มี | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | ไม่มี | `SockAddrBuf`, `sock_name`, ตัวเลือก integer ของ socket, การตั้งค่า non-blocking, หน้าที่ช่วย listen และ `sock_fionread` แบบ explicit |
| `tcp` | `net` | `iov_dst` และ `class_for_hint` |
| `udp` | `net` | ตัวเลือกรับ traffic class ของ datagram |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | ไม่มี | หน้าที่ช่วย POSIX open/sync/allocate/advise/range lock/link |
| `signal` | ไม่มี | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | ไม่มี | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | ไม่มี | `encode_env_pair`, `build_envp`, `proc_kill` |

เป้าหมายที่ไม่ใช่ Unix จะไม่ compile module ใด ๆ, crate ยังคง build ได้ตามปกติ, ง่ายต่อการ check แบบ slice ทั่วทั้ง workspace

## การจัดวางไฟล์

- `src/lib.rs`: การจัดระเบียบ module และ feature gate
- `src/err.rs`: การจับ error, การ retry เมื่อถูก interrupt ด้วยสัญญาณ และการสร้าง invalid argument
- `src/aux.rs`: registry ของ auxiliary completion hook คือ `AuxList` (โครงสร้างพื้นฐานเป็น `hio_slab::WeakHookList`) และการ reclaim รายการ wakeup
- `src/guard.rs`: หน้าที่ช่วย raw descriptor คือ `check_raw_fd` และ `set_cloexec`
- `src/net.rs`: ที่อยู่ socket, การ query ชื่อ, ตัวเลือก integer และการจัดระดับขนาด send/receive
- `src/uds.rs`: ที่อยู่, การเปิด, การ bind และการ reclaim ไฟล์ค้างของ Unix domain socket
- `src/fs.rs`: หน้าที่ช่วย syscall ของไฟล์และ directory แบบ POSIX
- `src/signal.rs`: การแมปหมายเลขสัญญาณ POSIX กับชนิดสัญญาณ ให้ backend ต่าง ๆ และ hio_linux_sys ใช้ร่วมกัน
- `src/shm.rs`: mapping แบบ `MAP_SHARED` และการรับ shared memory descriptor
- `src/proc.rs`: การ encode environment ของ subprocess และการส่งสัญญาณ

## การใช้งานและ interface

ตัวอย่างด้านล่างต้องการเปิด feature `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // encode ที่อยู่ IPv4 และ IPv6 ครั้งเดียว, bind/connect/accept ใช้ buffer เดียว
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // retry เมื่อ syscall ถูก interrupt ด้วยสัญญาณ, error อื่นส่งกลับตามเดิม
  assert_eq!(retry_eintr(|| 0)?, 0);

  // ปฏิเสธ descriptor ที่ปิดแล้ว, ป้องกันการส่ง -1 ไปให้ kernel
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### ที่อยู่ socket

`SockAddrBuf` รองรับทั้งที่อยู่ความยาวคงที่ของ Linux และพรีฟิックス `sin_len` ของ Darwin, `from_addr`, `as_ptr`, `addr_len` และ `to_addr` ครอบคลุม bind, connect, accept และการ query ชื่อ

### การ retry syscall

`retry_eintr` รัน closure ซ้ำเมื่อได้รับ `EINTR`, `retry_eintr_size` สำหรับ syscall ที่คืนค่า `isize`; error อื่นคืนเป็น `IoError` ทันที, `interrupted` และ `would_block` ใช้แยกแยะระหว่าง retry กับ ready

### หน้าที่ช่วย descriptor

`check_raw_fd` ปฏิเสธ descriptor ที่ปิดแล้วก่อนส่งไปให้ kernel, `set_cloexec` ติดป้ายให้ descriptor ว่าเป็น close-on-exec

### Registry ของ weak hook

`AuxList` ใช้ `Weak<dyn AuxDrain>` ในการลงทะเบียน drain hook, `register` เพิ่มเข้า, `reclaim_idle` ตัดรายการที่ตายแล้วตาม capacity, `has_idle_capacity` ให้ event loop ใช้ตัดสินใจว่าต้อง drain หรือไม่
