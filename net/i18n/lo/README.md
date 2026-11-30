[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

ພື້ນຜັງຮ່ວມຂອງ network stack ຂອງ hio. ມັນນຳສ່ວນທີ່ transport backend ແຕ່ລະຢ່າງໃຊ້ຮ່ວມກັນໄວ້ໃນຊັ້ງດຽວກັນ: ການແກ້ໄຂ address literal ທີ່ມີສະຫາຍ, buffer pool ທີ່ສ້າງແບບ lazy ຕາມແຕ່ລະ core, ເຄື່ອງກໍ່ສ້າງ socket options, ແລະ linear socket handle ທີ່ຍັງບໍ່ໄດ້ຖືກ adopt ໂດຍ core ໃດ.

ຕົວເລືອກ interface ຖືກອອກແບບອ້ອມຮອບ event loop ທີ່ມີ core ພຽງເອກະລັກ. `NetCore<D>` ມີ driver ໜຶ່ງ ແລະ buffer pool ໜຶ່ງ, `Unbound<D>` ໝາຍເຖິງ socket ທີ່ໄດ້ຄັດແກ້ໄຂແລ້ວແຕ່ຍັງບໍ່ໄດ້ register, `ToSockAddr` ແກ້ໄຂ numeric address ເທົ່ານັ້ນ, ບໍ່ເຮັດ domain lookup.

## ຄຸນສົມບັດຫຼັກ

- ການແກ້ໄຂ address ໂດຍບໍ່ໃຊ້ allocation: `to_sock_addr` ແລະ `first_sock_addr` ຂອງ `ToSockAddr` ແກ້ໄຂ text ໃນສະຫາຍໃຫ້ເປັນ `SocketAddr`, ບໍ່ເຮັດການແກ້ໄຂ domain name. `SingleAddrIter` ບັນທຶກຜົນໃນ `Option<SocketAddr>` ທີ່ຢູ່ເທິງ stack, `size_hint`, `count` ແລະ `ExactSizeIterator::len` ທັງໝົດອອກມາຈາກ field ເອກະລັກໜຶ່ງນີ້. ໄດ້ implement ສຳລັບ `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` ແລະ `&T`; ຖ້າ text ບໍ່ຖືກຕ້ອງ ກັ້ນ `NetError::InvalidAddr`, ຖ້າ source ເປັນເປົ່າ ກັ້ນ `NetError::EmptyAddr`.
- Lazy buffer pool: `NetBufPool<D>` ໃຊ້ `OnceCell` ລະຫັດ ເພື່ອບັນທຶກ driver-managed pool ແລະ local arena pool ແຍກກັນ. `NetBufPool::new` ແລະ `NetCore::new` ສ້າງແຕ່ slot ເປັນ null ເທົ່ານັ້ນ, ບໍ່ allocate buffer; `driver_pool` ສະຫາຍທີ່ເອີ້ນຄັ້ງທຳອິດຈຶ່ງ request ຈາກ `NetDriver::buf_pool_new`, ຖ້າ fail ບໍ່ cache, ຄັ້ງຖີ້ມຊຶ່ງ retry ໃໝ່; `local_pool` ສະຫາຍທີ່ເອີ້ນຄັ້ງທຳອິດຈຶ່ງໃຊ້ `BufPool::with_cfg` ສ້າງ pool. `alloc(size)` ເລືອກ `SizeClass` ນ້ອຍສຸດທີ່ຮອງ `size` ໄດ້, `alloc_class(class)` ເອົາ size class ທີ່ລະບຽບໄວ້ໂດຍກົງ.
- Reclaim hook ທີ່ 1 Hz: local pool ໃນເວລາສ້າງ ຖ້າໄດ້ເຂົ້າ `hio_exec::CoreContext` ແລ້ວ, ຈະ register ເປັນ `ReclaimHook` ຜ່ານ `hio_exec::try_register_reclaim`, reclaim tick ຕາມວິນາທີຂອງ executor ຈະເອີ້ນ `on_reclaim` ເພື່ອ free ຊ່ອງ arena ທີ່ພອດໆ. `is_reclaim_registered` ລາຍງານຜົນການ register; ຖ້າຍັງບໍ່ເຂົ້າ context, pool ຈະຍັງບໍ່ register, ສາມາດສ້າງ pool ໄດ້ກ່ອນເລີ່ມ loop. `trim_idle_rss(now_ns)` ເທີ້ນ reclaim ຂະບວນດຽວກັນແບບມື ໃນເວລາ pool ທີ່ມີຢູ່ແລ້ວ, pool ທີ່ຍັງບໍ່ໄດ້ສ້າງບໍ່ຈະຖືກສ້າງເມື່ອ; `NetBufPool` ໃນເວລາ drop ຈະ unregister hook.
- Linear unbound handle: `Unbound<D>` ນຳໃຊ້ `NetDriver::UnboundSock`, ບັນທຶກ `Domain` ແລະ `SockType`, move ຕ່າງ thread ດ້ວຍ value. `adopt` consume handle ແລະ ເອີ້ນ `NetDriver::sock_adopt` ທີ່ target core, ດັ່ງນັ້ນ descriptor ເດືອດຽວກັນບໍ່ສາມາດ register ດ້ວຍກັນໄດ້. `SockOpt` ເປັນ copyable builder ຂອງ `SockCfg`, ໃຫ້ `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` ແລະ `with_v6_only`. `NetCore<D>` ໃຊ້ `Rc` ລະຫັດ ເພື່ອ share driver ແລະ pool, `clone` ເພີ່ມ ref count ເທົ່ານັ້ນ.
- ຄວາມກ່ຽວຂ້າມຕ່ຳ ແລະ ບໍ່ມີ thread sync: crate ນີ້ນອກເນື່ອງຈາກ `thiserror` ແລ້ວ ໃຊ້ພຽງ `hio_trait`, `hio_buf` ແລະ `hio_exec`, ບໍ່ໃຊ້ `hio_sync`, `hio_dns` ຫຼື protocol crate. `NetBufPool` ໃຊ້ `PhantomData<*mut ()>` ເພື່ອຍຶດ `!Send + !Sync`, `NetCore<D>` ຮັບ constraint ດຽວກັນຜ່ານ `Rc<NetBufPool<D>>` ທີ່ມີຢູ່ໃນນັ້ນ; ການ share ຕ່າງ thread ການແມ່ນ move ຄວາມເປັນເຈົ້າຂອງ `Unbound<D>` ເທົ່ານັ້ນ. State ໃນ pool ຖືກຈັດຢູ່ດ້ວຍ `Rc`, `Cell` ແລະ `RefCell`, ບໍ່ມີ atomic instruction ຫຼື lock.

## ໂຄງສ້າງ module

- `src/lib.rs`: module declarations, crate-level documentation, global lint constraints ແລະ crate root re-exports.
- `src/error.rs`: ເສັ້ນ fail ຂອງ `NetError`, ຫົວຂໍ້ `Result<T>` ແລະ conversion ໄປ `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` ແລະ ການ implement ທັງໝົດຂອງ address sources.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` ແລະ `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` ແລະ `NetCore<D>`.
- `examples/net_base.rs`: ການ demo ທັງໝົດຂອງ address parsing, lazy buffer pool ແລະ unbound sockets.

## ຕົວຢ່າງການໃຊ້

ຕົວຢ່າງ full runnable ທີ່ຕອບພັນກັບ `examples/net_base.rs`:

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

## ສັ້ງເກີດການອອກແບບ

`ToSocketAddrs` ຂອງ std library ນຳ text ໄປໃຫ້ DNS resolution, ອາດ allocate, ອາດ block, ແລະ ວາງ numeric parsing ກັບ name resolution ໄວ້ໃນເສັ້ງຖະໜົ້ນດຽວກັນ. `hio_net` ເຮັດພຽງ numeric address ເທົ່ານັ້ນ: text ໄປຫາ `SocketAddr::parse` ທີ່ມີສະຫາຍ, ຊື່ domain ແປ່ຍໃຫ້ `hio_dns` ທີ່ຢູ່ຊັ້ງຂ້າງເທິງ. `ToSockAddr` ໃຊ້ trait ເພື່ອສະຫຼຸບ text, `SocketAddr`, address ແລະ port tuples ລວມກັບ arrays ເປັນ sources, protocol code ບໍ່ຈຳເປັນຕ້ອງແຍກວ່າ caller ໃຫ້ເປັນຊະນິດໃດ; `SingleAddrIter` ເຮັດໃຫ້ single result ສາມາດກັ້ນຄ້າຍ iterator ໄດ້ ໂດຍບໍ່ຕ້ອງ box ຫຼື allocate `Vec`.

ການເລືອກ buffer pool ຂຶ້ນກັບວ່າ connection ໃຊ້ managed receive ຈິງໆຫຼືບໍ່. ໂປຣແກຼມທີ່ສົ່ງ-ຮັບ socket ປົກກະຕິພຽງແຕ່ບໍ່ຕ້ອງການ driver pool, ອະປະກອນທີ່ເຮັດ protocol parsing ໜ້ອຍໆກໍ່ບໍ່ຕ້ອງການ arena ແບ່ງໃຫຍ່. `OnceCell` ລະຫັດ ນຳການສ້າງໄປປີ້ຍໃຫ້ຄັ້ງທີ່ borrow ຄັ້ງທຳອິດ, `NetBufPool::new` ເອງບໍ່ເກີດ heap allocation, `NetCore::new` ອາລ໌ໂຄດ `Rc` ພຽງແຕ່ໜຶ່ງສຳລັບ shared handle; ຜົນ fail ຂອງ `driver_pool` ບໍ່ໄປໃສ່ slot, ເພື່ອຫຼີກລ່ຽງ transient error ເອກະລັກໜຶ່ງເຮັດໃຫ້ pool ບໍ່ໃຊ້ໄດ້ຕະຫຼອດດຽວ. Driver pool ແບ່ງ allocation ເປັນ fixed blocks ໂດຍ backend, local pool ຕັ້ງ mapping arena ຕາມ size class, ທັງສອງມີ purpose ບໍ່ຄືກັນ ດັ່ງນັ້ນບໍ່ trigger ໃຫ້ກັນ.

Arena ເຕີບໃຫຍ່ເມື່ອ traffic burst, ຫຼັງ burst ສິ້ນສຸດ idle blocks ຍັງຄາດຢູ່ໃນ mapped pages. ແຕ່ລະ core ມີ reclaim tick ຂອງ executor ຢູ່ແລ້ວ, pool ເພີ່ມພຽງ register ເປັນ `ReclaimHook`, ບໍ່ຕ້ອງມີ timer ຫຼື background thread; ຄວາມລະອຽດເທື່ອວິນາທີພຽງພໍທີ່ຈະ reclaim ຄວາມໄວ້, ແລະ ບໍ່ໄດ້ເຮັດໃຫ້ reclaim ເອງເປັນໜັກໜ່ວງ. Reclaim ເຊື່ອມກັບ executor ບໍ່ແມ່ນ pool: idle detection ມີ clock source ເປັນເອກະລັກ, pool ເອງບໍ່ຕ້ອງເກັບ timer, ແລະ ບໍ່ຕ້ອງ assume ວ່າຕົນຢູ່ໃນ loop ທີ່ກຳລັງ run.

Socket descriptor ສາມາດ register ໄດ້ພຽງຄັ້ງດຽວ, `Unbound` ໃຊ້ consumption-style `adopt` ເພື່ອຂຽນ constraint ນີ້ເຂົ້າໄປໃນ type system: handle ຖືກ pass ດ້ວຍ value, ຫຼັງ adopt ໜ້າຕົ້ນບໍ່ມີອີກ. Pool state ເປັນຂອງ core ເອກະລັກ, `!Send + !Sync` ຂອງ `NetBufPool` ເຮັດໃຫ້ cross-thread sharing ເປັນ compile error; ຕ່າງ core move ເຊັ່ນ `Unbound` ເທົ່ານັ້ນ, raw handle ທີ່ມັນມີແມ່ນ `Send`. ດັ່ງນັ້ນບໍ່ຕ້ອງ atomic counter ຫຼື lock, ຄວາມຖືກຕ້ອງຖືກກຳກັບໂດຍ ownership ບໍ່ແມ່ນ synchronization primitives.
