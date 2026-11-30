[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio ನೆಟ್‌ವರ್ಕ್ ಸ್ಟ್ಯಾಕ್‌ನ ಸಾಮಾನ್ಯ ಮೂಲದರ್ಜೆ. ಇದು ಪ್ರತಿ ಸಂವಹನ ಬ್ಯಾಕೆಂಡ್‌ಗಳಿಗೆ ಸಾಮಾನ್ಯವಾಗಿ ಬಳಕೆಯಾಗುವ ಭಾಗಗಳನ್ನು ಒಂದೇ ಲೋಯಲ್ಲಿ ಒರಸಿರಿಸುತ್ತದೆ: ಅದ್ರೆಸ್ಸಿ ಲಿಟರಲ್‌ಗಳ ಸ್ಥಾನದಲ್ಲಿ ಪರಿವರ್ತನೆ, ಕೋರ್ ಆಧಾರಿತ ಸುಸ್ಥಿರವಾಗಿ ರಚಿಸುವ ಬಫರ್ ಪೂಲ್, ಸಾಕೆಟ್ ಆಯ್ಕೆ ರಚಕ, ಮತ್ತು ಯಾವುದೇ ಕೋರ್‌ನಿಂದ ಇನ್ನೂ ಅಳವಡಿಸಿಕೊಳ್ಳದ ಲೀನಿಯರ್ ಸಾಕೆಟ್ ಹ್ಯಾಂಡಲ್‌ಗಳು.

ಇಂಟರ್ಫೇಸ್ ಒಂಟಿ-ಕೋರ್ ಇವೆಂಟ್ ಲೂಪ್‌ನ ಸುತ್ತಲೂ ವಿನ್ಯಾಸಗೊಳಿಸಲಾಗಿದೆ. `NetCore<D>` ಒಂದು ಡ್ರೈವರ್ ಮತ್ತು ಒಂದು ಬಫರ್ ಪೂಲ್ ಹೊಂದಿದೆ, `Unbound<D>` ವಿನ್ಯಾಸಗೊಳಿಸಿದ ಆದರೆ ಪೂಜಿಸದ ಸಾಕೆಟ್‌ನನ್ನು ಸೂಚಿಸುತ್ತದೆ, `ToSockAddr` ಡಿಜಿಟಲ್ ಅದ್ರೆಸ್ಸುಗಳನ್ನು ಮಾತ್ರ ಪರಿವರ್ತಿಸುತ್ತದೆ, ಡೊಮೇನ್ ಹೆಸರು ಹುಡುಕಾಟ ಮಾಡುವುದಿಲ್ಲ.

## ಮುಖ್ಯ ಲಕ್ಷಣಗಳು

- ಶೂನ್ಯ ಹಂಚಿಕೆ ಅದ್ರೆಸ್ಸಿ ಪರಿವರ್ತನೆ: `ToSockAddr` ನ `to_sock_addr` ಮತ್ತು `first_sock_addr` ಪಠ್ಯವನ್ನು ಸ್ಥಾನದಲ್ಲಿ `SocketAddr` ಆಗಿ ಪರಿವರ್ತಿಸುತ್ತವೆ, ಡೊಮೇನ್ ಪರಿವರ್ತನೆ ಮಾಡುವುದಿಲ್ಲ. `SingleAddrIter` ಫಲಿತಾಂಶವನ್ನು ಸ್ಟ್ಯಾಕ್ ಮೇಲಿನ `Option<SocketAddr>` ನಲ್ಲಿ ಸಂಗ್ರಹಿಸುತ್ತದೆ, `size_hint`, `count` ಮತ್ತು `ExactSizeIterator::len` ಎಲ್ಲವೂ ಈ ಒಂದೇ ಫೀಲ್ಡ್‌ನಿಂದ ಪಡೆಯಲಾಗುತ್ತದೆ. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` ಮತ್ತು `&T` ಗಾಗಿ ಅನ್ವಯಿಸಲಾಗಿದೆ; ಪಠ್ಯ ಅಮಾನ್ಯವಾಗಿದ್ದರೆ `NetError::InvalidAddr` ಹಿಂತಿರುಗಿಸುತ್ತದೆ, ಮೂಲ ಖಾಲಿಯಿದ್ದರೆ `NetError::EmptyAddr` ಹಿಂತಿರುಗಿಸುತ್ತದೆ.
- ಸುಸ್ಥಿರ ಬಫರ್ ಪೂಲ್: `NetBufPool<D>` ಎರಡು `OnceCell` ಗಳನ್ನು ಬಳಸಿ ಡ್ರೈವರ್ ನಿರ್ವಹಿತ ಪೂಲ್ ಮತ್ತು ಸ್ಥಳೀಯ ಅರೇನಾ ಪೂಲ್ ಅನ್ನು ಪ್ರತ್ಯೇಕವಾಗಿ ಸಂಗ್ರಹಿಸುತ್ತದೆ. `NetBufPool::new` ಮತ್ತು `NetCore::new` ಖಾಲಿ ಸ್ಲಾಟ್‌ಗಳನ್ನು ಮಾತ್ರ ಸ್ಥಾಪಿಸುತ್ತವೆ, ಬಫರ್‌ಗಳನ್ನು ಹಂಚಿಸುವುದಿಲ್ಲ; `driver_pool` ಮೊದಲಿರೂಪದ ಕರನವಾಗಿದ್ದರೆ `NetDriver::buf_pool_new` ಗೆ ಅರ್ಜಿ ಸಲ್ಲಿಸುತ್ತದೆ, ನಿರಾಕರಣೆಯಾದರೆ ಕ್ಯಾಶ್ ಮಾಡುವುದಿಲ್ಲ, ಮುಂದಿನ ಕರನದಲ್ಲಿ ಮರುಪ್ರಯತ್ನಿಸುತ್ತದೆ; `local_pool` ಮೊದಲಿರೂಪದ ಕರನವಾಗಿದ್ದರೆ `BufPool::with_cfg` ಬಳಸಿ ಪೂಲ್ ರಚಿಸುತ್ತದೆ. `alloc(size)` `size` ಅನ್ನು ಹೊಂದಿಸಬಲ್ಲ ಕನಿಷ್ಠ `SizeClass` ಆಯ್ಕೆ ಮಾಡುತ್ತದೆ, `alloc_class(class)` ನೇರವಾಗಿ ನಿರ್ದಿಷ್ಟ ಗಾತ್ರ ವರ್ಗವನ್ನು ತೆಗೆದುಕೊಳ್ಳುತ್ತದೆ.
- 1 Hz ವಸರೋಕ್ತಿ ಲೂಕ್‌ಸಿ: ಸ್ಥಳೀಯ ಪೂಲ್ ರಚನಾ ಕಾಲದಲ್ಲಿ `hio_exec::CoreContext` ಗೆ ಒಳಗೆ ಹೋದರೆ, `hio_exec::try_register_reclaim` ಮೂಲಕ `ReclaimHook` ಆಗಿ ಪೂಜಿಸಲ್ಪಡುತ್ತದೆ, ರನ್‌ನ ಪ್ರತಿ ಸೆಕೆಂಡ್‌ನ ವಸರೋಕ್ತಿ ಟಿಕ್ ಅನಂತರ `on_reclaim` ಕರೆಯಿತು ಮುಕ್ತ ಅರೇನಾ ಸುರಿಯುತ್ತದೆ. `is_reclaim_registered` ಪೂಜಿಕೆ ಫಲಿತಾಂಶವನ್ನು ವರದಿ ಮಾಡುತ್ತದೆ; ಕನ್‌ಟೆಕ್ಸ್ಟ್‌ನಲ್ಲಿ ಇಲ್ಲದಿದ್ದರೆ ಪೂಲ್ ಅಪೂಜಿತವಾಗಿರುತ್ತದೆ, ಸ್ಟಾರ್ಟ್ ಲೂಪ್‌ಗಿಂತ ಮೊದಲು ಪೂಲ್ ರಚಿಸಬಹುದು. `trim_idle_rss(now_ns)` ಪೂಲ್ ಇದೆ ಲಭ್ಯವಿದ್ದರೆ ಒಂದೇ ವಸರೋಕ್ತಿ ಪ್ರಕ್ರಿಯೆಯನ್ನು ಹಸ್ತಚಾಲಿತವಾಗಿ ಪ್ರೇರೇಪಿಸುತ್ತದೆ, ರಚಿಸದ ಪೂಲ್ ಈ ಕಾರಣದಿಂದ ರಚಿಸಲ್ಪಡುವುದಿಲ್ಲ; `NetBufPool` ವೈನ್‌ಲಾಗುವಾಗ ಲೂಕ್‌ಸಿ ದಾಖಲೆ ಅಳಿಸಲಾಗುತ್ತದೆ.
- ಲೀನಿಯರ್ ಅಪೂಜಿತ ಹ್ಯಾಂಡಲ್: `Unbound<D>` ಡ್ರೈವರ್‌ನ `UnboundSock` ಅನ್ನು ಪ್ಯಾಕ್ ಮಾಡುತ್ತದೆ, `Domain` ಮತ್ತು `SockType` ಅನ್ನು ಸಂಗ್ರಹಿಸುತ್ತದೆ, ಮೌಲ್ಯದ ಮೂಲಕ ತ್ರೆಡ್ಗಳ ನಡುವೆ ಸರಿಸಲಾಗುತ್ತದೆ. `adopt` ಹ್ಯಾಂಡಲ್‌ನ್ನು ಬಳಸಿಕೊಂಡು ಗುರಿ ಕೋರ್‌ನಲ್ಲಿ `NetDriver::sock_adopt` ಅನ್ನು ಕರೆಯುತ್ತದೆ, ಅದೇ ವರ್ಣ್ಯವನ್ನು ಎರಡು ಬಾರಿ ಪೂಜಿಸಲು ಸಾಧ್ಯವಿಲ್ಲ. `SockOpt` `SockCfg` ನ ಕಾಪಿ-ನಿರ್ವಹಿಸಬಹುದಾದ ರಚಕ, `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` ಮತ್ತು `with_v6_only` ಅನ್ನು ಒದಗಿಸುತ್ತದೆ. `NetCore<D>` ಎರಡು `Rc` ಗಳಲ್ಲಿ ಡ್ರೈವರ್ ಮತ್ತು ಪೂಲ್ ಅನ್ನು ಹಂಚಿಕೊಳ್ಳುತ್ತದೆ, `clone` ರೆಫರೆನ್ಸ್ ಗಣಕವನ್ನು ಮಾತ್ರ ಹೆಚ್ಚಿಸುತ್ತದೆ.
- ಕಡಿಮೆ ಜೋಡಣೆ ಮತ್ತು ತ್ರೆಡ್ ಸಂಚಲನರಹಿತ: ಕ್ರೇಟ್ `thiserror` ನಂತರ `hio_trait`, `hio_buf` ಮತ್ತು `hio_exec` ಮಾತ್ರ ಅವಲಂಬಿಸುತ್ತದೆ, `hio_sync`, `hio_dns` ಅಥವಾ ಪ್ರೋಟೋಕೋಲ್ ಕ್ರೇಟ್‌ಗಳಿಗೆ ಅವಲಂಬಿಸುವುದಿಲ್ಲ. `NetBufPool` `PhantomData<*mut ()>` ಬಳಸಿ `!Send + !Sync` ಆಗಿ ಉಳಿಸುತ್ತದೆ, `NetCore<D>` ಅದರ ಒಳಗಿನ `Rc<NetBufPool<D>>` ಮೂಲಕ ಅದೇ ನಿರ್ಬಂಧವನ್ನು ಪಡೆಯುತ್ತದೆ; ತ್ರೆಡ್ಗಳ ನಡುವೆ `Unbound<D>` ಒಡತಿತ್ವವನ್ನು ಮಾತ್ರ ಸರಿಸಲಾಗುತ್ತದೆ. ಪೂಲ್ ಒಳಗಿನ ಸ್ಥಿತಿಯನ್ನು `Rc`, `Cell` ಮತ್ತು `RefCell` ಗಳಿಂದ ಒಪ್ಪಿಸಲಾಗಿದೆ, ಆಟೋಮಿಕ್ ನಿರ್ದೇಶನಗಳು ಅಥವಾ ಲಾಕ್‌ಗಳಿಲ್ಲ.

## ಮಾಡ್ಯೂಲ್ ರಚನೆ

- `src/lib.rs`: ಮಾಡ್ಯೂಲ್ ಘೋಷಣೆಗಳು, ಕ್ರೇಟ್ ಮಟ್ಟದ ದಾಖಲೆ, ಸಮಗ್ರ ಲಿಂಟ್ ನಿರ್ಬಂಧಗಳು ಮತ್ತು ಕ್ರೇಟ್ ಮೂಲ ಮರು-ಮಾರಾಟಗಳು.
- `src/error.rs`: `NetError` ನಿರಾಕರಣೆ ಶಾಖೆಗಳು, `Result<T>` ಅಲಿಯಾಸ್ ಮತ್ತು `std::io::Error` ಗೆ ಪರಿವರ್ತನೆ.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` ಮತ್ತು ಎಲ್ಲಾ ಅದ್ರೆಸ್ಸಿ ಮೂಲ ಅನುಷ್ಠಾನಗಳು.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` ಮತ್ತು `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` ಮತ್ತು `NetCore<D>`.
- `examples/net_base.rs`: ಅದ್ರೆಸ್ಸಿ ಪರಿವರ್ತನೆ, ಸುಸ್ಥಿರ ಬಫರ್ ಪೂಲ್ ಮತ್ತು ಅಪೂಜಿತ ಸಾಕೆಟ್‌ಗಳ ಸಮಗ್ರ ಪ್ರದರ್ಶನ.

## ಬಳಕೆ ಉದಾಹರಣೆಗಳು

ಕೆಳಗಿನ ಪೂರ್ಣ ಚಾಲಿಸಬಹುದಾದ ಉದಾಹರಣೆ `examples/net_base.rs` ಗೆ ಸಹಿತವಾಗಿದೆ:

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

## ವಿನ್ಯಾಸ ಹಿನ್ನೆಲೆ

ಸ್ಟ್ಯಾಂಡರ್ಡ್ ಲೈಬ್ರರಿಯ `ToSocketAddrs` ಪಠ್ಯವನ್ನು ಡೊಮೇನ್ ಪರಿವರ್ತನೆಗೆ ಕಳುಹಿಸುತ್ತದೆ, ಹಂಚಿಕೆ ಮಾಡಬಹುದು, ಬ್ಲಾಕ್ ಆಗಬಹುದು, ಮತ್ತು ಸಂಖ್ಯಾತ್ಮಕ ಪರಿವರ್ತನೆ ಹೆಸರು ಪರಿವರ್ತನೆಯನ್ನು ಒಂದೇ ಮಾರ್ಗದಲ್ಲಿ ಬಂಧಿಸುತ್ತದೆ. `hio_net` ಸಂಖ್ಯಾತ್ಮಕ ಅದ್ರೆಸ್ಸುಗಳನ್ನು ಮಾತ್ರ ಹೊರಕೊಳ್ಳುತ್ತದೆ: ಪಠ್ಯವನ್ನು ಸ್ಥಾನದಲ್ಲಿ `SocketAddr::parse` ಗೆ ಕೊಡಲಾಗುತ್ತದೆ, ಡೊಮೇನ್ ಹೆಸರು ಪಠ್ಯವನ್ನು ಮೇಲಿನ ಪದರದ `hio_dns` ಗೆ ಒಪ್ಪಿಸಲಾಗುತ್ತದೆ. `ToSockAddr` ಟ್ರೇಟ್ ಮೂಲಕ ಪಠ್ಯ, `SocketAddr`, ಅದ್ರೆಸ್ಸಿ ಮತ್ತು ಪೋರ್ಟ್ ಜೋಡಿಗಳು ಮತ್ತು ಕ್ರೆಡಿಟ್‌ಗಳಂತಹ ಮೂಲಗಳನ್ನು ಒಂದೇ ಆಗಿ ಮಾಡುತ್ತದೆ, ಪ್ರೋಟೋಕೋಲ್ ಕೋಡ್ ಕರನವಾಯಿಗಿರುವುದು ಯಾವ ರೀತಿಯ ಮೂಲ ಎಂದು ಗುರುತಿಸಬೇಕಾದ ಅಗತ್ಯವಿಲ್ಲ; `SingleAddrIter` ಒಂದೇ ಫಲಿತಾಂಶವನ್ನೂ ಪಛೆತಕ ರೂಪದಲ್ಲಿ ಹಿಂತಿರುಗಿಸಲು ಸಾಧ್ಯ ಮಾಡುತ್ತದೆ, ಪೆಕ್ಸಿಂಗ್ ಅಥವಾ `Vec` ಹಂಚಿಕೆ ಇಲ್ಲದೆ.

ಬಫರ್ ಪೂಲ್ ಆಯ್ಕೆ ಸಂಪರ್ಕ ನಿಜವಾಗಿಯೂ ನಿರ್ವಹಿತ ಸ್ವೀಕರಣ ಬಳಸುತ್ತಿದೆಯೆ ಎಂಬುದರ ಮೇಲೆ ಅವಲಂಬಿಸಿದೆ. ಸಾಮಾನ್ಯ ಸಾಕೆಟ್‌ಗಳನ್ನು ಮಾತ್ರ ಕಳುಹಿಸು-ಸ್ವೀಕರಿಸುವ ಕಾರ್ಯಕ್ರಮಕ್ಕೆ ಡ್ರೈವರ್ ಪೂಲ್ ಬೇಕಿಲ್ಲ, ಕಡಿಮೆ ಪ್ರೋಟೋಕೋಲ್ ವಿಶ್ಲೇಷಣೆ ಮಾಡುವ ಕಾರ್ಯಕ್ರಮಕ್ಕೆ ಕೂಡ ದೊಡ್ಡ ಅರೇನಾ ಬೇಕಿಲ್ಲ. ಎರಡು `OnceCell` ಗಳು ರಚನೆ ಅವಕಾಶವನ್ನು ಮೊದಲಿರೂಪದ ಆಸೆಯವರೆಗೆ ಕಡೆಯಿಸುತ್ತವೆ, `NetBufPool::new` ಸ್ವತಂಧವಾಗಿ ಹೆಪ್ ಹಂಚಿಕೆ ಉತ್ಪಾದಿಸುವುದಿಲ್ಲ, `NetCore::new` ಹಂಚಿದ ಹ್ಯಾಂಡಲ್ ಗೆ ಒಂದು `Rc` ಮಾತ್ರ ಹಂಚಿಸುತ್ತದೆ; `driver_pool` ನಿರಾಕರಣೆ ಫಲಿತಾಂಶವನ್ನು ಸ್ಲಾಟ್‌ನಲ್ಲಿ ಬರೆಯುವುದಿಲ್ಲ, ಒಂದು ಕ್ಷಣಿಕ ದೋಷ ಪೂಲ್ ಅನ್ನು ಶಾಶ್ವತವಾಗಿ ಅಸಾಧ್ಯಗೊಳಿಸದಂತೆ ಮಾಡುತ್ತದೆ. ಡ್ರೈವರ್ ಪೂಲ್ ಬ್ಯಾಕೆಂಡ್ ಒಂದು ಸ್ಥಿರ ಚೌಕವ್ಯಾಹ ಚೀಟಿಯಿಂದ ಹಂಚಿಸುತ್ತದೆ, ಸ್ಥಳೀಯ ಪೂಲ್ ಗಾತ್ರ ವರ್ಗದಿಂದ ಅರೇನಾ ಗೆ ಮ್ಯಾಪ್ ಮಾಡುತ್ತದೆ, ಎರಡೂ ಬಳಕೆ ವಿಭಿನ್ನವಾಗಿರುವುದರಿಂದ ಪರಸ್ಪರ ಪ್ರೇರೇಪಿಸುವುದಿಲ್ಲ.

ಅರೇನಾ ಟ್ರಾಫಿಕ್ ಭರ್ಜರಿ ಸಂದರ್ಭದಲ್ಲಿ ಬೆಳೆಯುತ್ತದೆ, ಭರ್ಜರಿ ಮುಗಿಸಿದಂತೆ ಮುಕ್ತ ಚೀಟಿಗಳು ಇನ್ನೂ ಮ್ಯಾಪ್‌ವೊರೆ ಪುಟಗಳನ್ನು ಹಿಡಿದುಕೊಳ್ಳುತ್ತವೆ. ಪ್ರತಿ ಕೋರ್‌ಗೆ ಆಗಲೇ ರನ್‌ನ ವಸರೋಕ್ತಿ ಟಿಕ್ ಇದೆ, ಪೂಲ್ ಕೇವಲ `ReclaimHook` ಆಗಿ ಪೂಜಿಸಿಕೊಳ್ಳಬೇಕು, ಸ್ವಯಂ ಕಾಲಮಾಪಕ ಅಥವಾ ಪೀಠಿಕಾಗತ ತ್ರೆಡ್ ಬೇಕಿಲ್ಲ; ಒಂದು ಸೆಕೆಂಡಿನ ವಿವರವಾದ ಅಳತೆ ಮುಕ್ತ ಸ್ಮಾರಕವನ್ನು ವಸರಿಸಲು ಸಾಲಾಗಿರುತ್ತದೆ, ಮತ್ತು ವಸರೋಕ್ತಿ ಸ್ವಯಂ ಭಾರವಾಗುವುದಿಲ್ಲ. ವಸರೋಕ್ತಿ ರನ್‌ನ ಮೇಲೆ ಸೇರಿಸಿದೆ ಪೂಲ್‌ನ ಮೇಲೆ ಅಲ್ಲ: ಮುಕ್ತ ನಿರ್ಣಯಕ್ಕೆ ಒಂದೇ ಗಡಿಯಾರ ಮೂಲವಿದೆ, ಪೂಲ್ ಸ್ವಯಂ ಕಾಲಮಾಪಕ ಹೊಂದಿರಬೇಕೆ ಅಗತ್ಯವಿಲ್ಲ, ಮತ್ತು ಅದು ಯಾವುದೋ ಕೆಲಸದಲ್ಲಿರುವ ಲೂಪ್‌ನಲ್ಲಿ ಇದೆ ಎಂದು ಊಹಿಸಬೇಕೆ ಅಗತ್ಯವಿಲ್ಲ.

ಸಾಕೆಟ್ ವರ್ಣ್ಯವನ್ನು ಒಂದೇ ಬಾರಿ ಪೂಜಿಸಬಹುದು, `Unbound` ಬಳಕೆ-ಆಧಾರಿತ `adopt` ಈ ನಿರ್ಬಂಧವನ್ನು ಪಠ್ಯ ಪದ್ಧತಿಯಲ್ಲಿ ಬರೆಯುತ್ತದೆ: ಹ್ಯಾಂಡಲ್ ಮೌಲ್ಯದ ಮೂಲಕ ಹಂಚಲಾಗುತ್ತದೆ, ಅಳವಡಿಕೆ ನಂತರ ಮೂಲ ಮೌಲ್ಯ ಇಲ್ಲದಿರುತ್ತದೆ. ಪೂಲ್ ಸ್ಥಿತಿ ಒಂಟಿ-ಕೋರ್‌ಗೆ ಸೇರುತ್ತದೆ, `NetBufPool` ನ `!Send + !Sync` ತ್ರೆಡ್ಗಳ ನಡುವೆ ಹಂಚಿಕೆ ಅನ್ನು ಕಂಪೈಲ್ ದೋಷವಾಗಿ ಮಾಡುತ್ತದೆ; ದೂರದ ಕೋರ್‌ಗೆ `Unbound` ಮಾತ್ರ ಸರಿಸಲಾಗುತ್ತದೆ, ಅದು ಹೊಂದಿರುವ ಮೂಲ ಹ್ಯಾಂಡಲ್ `Send` ಆಗಿದೆ. ಹೀಗೆ ಆಟೋಮಿಕ್ ಗಣಕ ಅಥವಾ ಲಾಕ್ ಬೇಕಿಲ್ಲ, ಸರಿಯಾಗಿತ್ವವನ್ನು ಸಂಚಲನರಹಿತ ಮೂಲಭೂತ ಅಂಶಗಳಿಂದ ಬದಲು ಒಡತಿತ್ವದಿಂದ ಖಚಿತಪಡಿಸಲಾಗಿದೆ.
