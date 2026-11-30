[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

គ្រឹះរួមនៃ network stack របស់ hio។ វាដាក់ផ្នែកដែល transport backends ទាំងអស់ប្រើរួមគ្នានៅកម្រិតតែមួយ៖ ការបកស្រាយ address literals ត្រង់កន្លែង, buffer pool ដែលបង្កើតដោយ lazy ក្នុងមួយ core, builder ជម្រើង socket options, និង handle socket ប្រភេទ linear ដែលមិនទាន់ត្រូវបាន adopt ដោយ core ណាមួយទេ។

Interface ត្រូវបានរៀបចំជុំវិញ single-core event loop។ `NetCore<D>` រក្សា driver មួយ និង buffer pool មួយ, `Unbound<D>` តំណាងឱ្យ socket ដែលបាន configure រួចហើយតែមិនទាន់ register, `ToSockAddr` បកស្រាយតែ numeric addresses ប៉ុណ្ណោះ មិនធ្វើ domain lookup ទេ។

## មុខពិសេសសំខាន់

- ការបកស្រាយ address ដោយ zero-allocation៖ `to_sock_addr` និង `first_sock_addr` នៃ `ToSockAddr` បកស្រាយ text ជា `SocketAddr` ត្រង់កន្លែង មិនធ្វើ domain resolution ទេ។ `SingleAddrIter` រក្សាទុកលទ្ធផលនៅក្នុង `Option<SocketAddr>` លើ stack, `size_hint`, `count` និង `ExactSizeIterator::len` ទាំងអស់បាន derive ពី field នេះតែមួយ។ បាន implement សម្រាប់ `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` និង `&T`។ បើ text មិនត្រឹមត្រូវ ត្រឡប់ `NetError::InvalidAddr`, បើ source ទទេ ត្រឡប់ `NetError::EmptyAddr`។
- Buffer pool ប្រភេទ lazy៖ `NetBufPool<D>` ប្រើ `OnceCell` ពីរ ដើម្បីរក្សាទុក driver-managed pool និង local arena pool រៀងគ្នា។ `NetBufPool::new` និង `NetCore::new` បង្កើតតែ empty slot ប៉ុណ្ណោះ មិន allocate buffer ទេ៖ `driver_pool` ទើបទៅសុំពី `NetDriver::buf_pool_new` នៅពេល first call, បើ fail មិន cache ទេ next call នឹង try ម្តងទៀត៖ `local_pool` ទើបប្រើ `BufPool::with_cfg` ដើម្បី build pool នៅពេល first call។ `alloc(size)` ជ្រើស `SizeClass` តូចបំផុតដែលអាច accommodate `size` បាន, `alloc_class(class)` យក size class ដែលបានបញ្ជាក់ផ្ទាល់។
- Reclaim hook ប្រេងកម្រិត 1 Hz៖ បើ local pool ត្រូវបាន build ចូលក្នុង `hio_exec::CoreContext` រួចហើយ នោះវានឹង register ជា `ReclaimHook` តាមរយៈ `hio_exec::try_register_reclaim`, reclaim tick រៀងរាល់វិនាទីរបស់ executor នឹង invoke `on_reclaim` ដើម្បី release idle arena។ `is_reclaim_registered` រាយការណ៍លទ្ធផល registration។ បើមិនក្នុង context នោះ pool នៅសុទ្ធតែ unregistered, អាច build pool មុន start loop បាន។ `trim_idle_rss(now_ns)` manually trigger វដ្ត reclaim ដំបូង ក្នុងករណី pool បាន build រួចហើយ, pool ដែលមិនទាន់ build មិនត្រូវបាន build ដោយសារតែនេះទេ៖ `NetBufPool` នឹង unregister hook នៅពេល drop។
- Handle ប្រភេទ linear មិន bound៖ `Unbound<D>` wrap `NetDriver::UnboundSock`, រក្សាទុក `Domain` និង `SockType`, move តាម value រវាង threads។ `adopt` consume handle និង invoke `NetDriver::sock_adopt` នៅ target core, ដូច្នេះ same descriptor មិនអាច register រលឹងពីរដងទេ។ `SockOpt` ជា builder ប្រភេទ copyable សម្រាប់ `SockCfg`, ផ្តល់ `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` និង `with_v6_only`។ `NetCore<D>` ប្រើ `Rc` ពីរ ដើម្បី share driver និង pool, `clone` គ្រាន់តែ increment reference count។
- Loose coupling និង no thread synchronization៖ crate នេះ ក្រៅពី `thiserror` មាន dependency តែ `hio_trait`, `hio_buf` និង `hio_exec` ប៉ុណ្ណោះ, មិន depend លើ `hio_sync`, `hio_dns` ឬ protocol crate ទេ។ `NetBufPool` ប្រើ `PhantomData<*mut ()>` ដើម្បីរក្សា `!Send + !Sync`, `NetCore<D>` មាន constraint ដូចគ្នាតាមរយៈ `Rc<NetBufPool<D>>` ក្នុងនោះ។ រវាង threads គ្រាន់តែ move ownership នៃ `Unbound<D>`។ Internal state នៃ pool ត្រូវបាន organize ដោយ `Rc`, `Cell` និង `RefCell`, មិនមាន atomic instructions ឬ locks ទេ។

## រចនាសម្ព័ន្ធ module

- `src/lib.rs`៖ module declarations, crate-level documentation, global lint constraints និង re-exports នៅ crate root។
- `src/error.rs`៖ failure variants នៃ `NetError`, `Result<T>` alias និង conversion ទៅ `std::io::Error`។
- `src/addr.rs`៖ `ToSockAddr`, `SingleAddrIter` និង implementations ទាំងអស់នៃ address sources។
- `src/pool.rs`៖ `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` និង `DEFAULT_DRIVER_BUF_LEN`។
- `src/sock.rs`៖ `SockOpt`, `Unbound<D>` និង `NetCore<D>`។
- `examples/net_base.rs`៖ demo ពេញលេញអំពី address parsing, lazy buffer pool និង unbound sockets។

## ឧទាហរណ៍ការប្រើ

ឧទាហរណ៍ complete runnable ខាងក្រោមឆ្លើយតបនឹង `examples/net_base.rs`៖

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

## ផ្ទៃខាងក្រោមនៃការរចនា

`ToSocketAddrs` នៃ standard library ប្តូរ text ទៅ domain resolution ដែលអាច allocate បាន អាច block បាន ហើយ tie numeric parsing ជាមួយ name parsing នៅក្នុង same path។ `hio_net` ទទួលខុសត្រូវតែ numeric addresses ប៉ុណ្ណោះ៖ text ត្រូវបានផ្តល់ទៅ `SocketAddr::parse` ត្រង់កន្លែង, domain name strings ទុកឱ្យ `hio_dns` នៅកម្រិតខាងលើ។ `ToSockAddr` ប្រើ trait ដើម្បី unify text, `SocketAddr`, (address, port) tuples និង arrays និង sources ផ្សេងៗ, protocol code មិនចាំបាច់ differentiate ថា caller ផ្តល់ប្រភេទណាទេ។ `SingleAddrIter` អនុញ្ញាតឱ្យ single result ត្រូវបាន return ក្នុងរាទ្គ iterator ដោយមិនចាំបាច់ boxing ឬ allocate `Vec`។

ការជ្រើសរើស buffer pool អាស្រ័យលើថា connection ពិតជាប្រើ managed receiving ដែរឬទេ។ កម្មវិធីដែលគ្រាន់តែ send/receive តាមរយៈ regular sockets មិនចាំបាច់មាន driver pool, កម្មវិធីដែលធ្វើតែ protocol parsing តិចតួច ក៏មិនចាំបាច់មាន arena ធំៗទេ។ `OnceCell` ពីរ defer ពេលវេលា creation ទៅ first borrow, `NetBufPool::new` ខ្លួនវាមិន produce heap allocation ទេ, `NetCore::new` allocate `Rc` មួយ ដើម្បី shared handle ប៉ុណ្ណោះ។ Failure results នៃ `driver_pool` មិនត្រូវបាន write ចូល slot ទេ ដើម្បីជៀសវាង transient error មួយធ្វើឱ្យ pool មិនអាចប្រើបានពេលអស់។ Driver pool ត្រូវបាន allocate ដោយ backend តាម fixed number of blocks, local pool ត្រូវបាន map arena តាម size classes, ពីរយ៉ាងមាន purpose ខុសគ្នា ដូច្នេះមិន trigger គ្នាទេ។

Arena ធ្វើការ expand នៅពេល traffic burst, បន្ទាប់ពី burst បញ្ចប់ idle blocks នៅតែ occupy mapped pages។ រាល់ core មាន executor reclaim tick រួចហើយ, pool គ្រាន់តែ register ជា `ReclaimHook`, មិនចាំបាច់មាន timer ផ្ទាល់ ឬ background thread។ កម្រិតវិនាទីមួយ គ្រប់គ្រាន់សម្រាប់ reclaim idle memory ហើយមិនធ្វើឱ្យ reclaim ខ្លួនវាក្លាយជា burden ទេ។ Reclaim ត្រូវបាន attach នៅ executor មិនមែននៅ pool៖ idle detection មាន unified clock source, pool ខ្លួនវាមិនចាំបាច់ hold timer ទេ ក៏មិនចាំបាច់ assume ថាខ្លួននៅក្នុង running loop ណាមួយទេ។

Socket descriptor អាច register បានតែម្តង, `Unbound` ប្រើ consuming-style `adopt` ដើម្បី encode constraint នេះចូលក្នុង type system៖ handle ត្រូវបាន pass តាម value, បន្ទាប់ពី adopt មិនមាន original value ទេ។ Pool state គឺ exclusive ទៅ single core, `!Send + !Sync` នៃ `NetBufPool` ធ្វើឱ្យ cross-thread sharing ក្លាយជា compile-time error។ រវាង cores គ្រាន់តែ move `Unbound`, raw handle ដែលវា hold គឺ `Send`។ ដូច្នេះមិនចាំបាច់មាន atomic counters ឬ locks, correctness ត្រូវបាន guarantee ដោយ ownership មិនមែនដោយ synchronization primitives។
