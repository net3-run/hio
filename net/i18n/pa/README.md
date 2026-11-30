[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio ਨੈੱਟਵਰਕ ਸਟੈਕ ਦਾ ਸਾਂਝਾ ਆਧਾਰ। ਇਹ ਹਰ ਟ੍ਰਾਂਸਪੋਰਟ ਬੈਕਐਂਡ ਦਾ ਸਾਂਝਾ ਹਿੱਸਾ ਇੱਕੋ ਲੇਅਰ 'ਚ ਰੱਖਦਾ ਹੈ: ਐਡਰੈਸ ਲਿਟਰਲਾਂ ਦਾ in-place ਪਾਰਸਿੰਗ, ਕੋਰ-ਦਰ lazy ਬਣੇ ਬਫ਼ਰ ਪੂਲ, ਸੌਕਟ ਓਪਸ਼ਨ ਬਿਲਡਰ, ਤੇ ਅਜੇ ਕੋਈ ਕੋਰ ਨੇ adopt ਕੀਤੇ ਨਾ ਹੋਏ ਲੀਨੀਅਰ ਸੌਕਟ ਹੈਂਡਲ।

ਇੰਟਰਫ਼ੇਸ ਸਿੰਗਲ-ਕੋਰ ਈਵੈਂਟ ਲੂਪ ਦੇ ਆਲੋਚਿਤ ਹੈ। `NetCore<D>` ਇੱਕ ਡ੍ਰਾਈਵਰ ਤੇ ਇੱਕ ਬਫ਼ਰ ਪੂਲ ਰੱਖਦਾ ਹੈ, `Unbound<D>` ਇੱਕ ਕਾਨਫ਼ਿਗਿਅਰ ਹੋ ਈ ਪਰ ਅਜੇ ਰਜਿਸਟਰ ਨਾ ਹੋਏ ਸੌਕਟ ਦਾ ਨਿਰੂਪਣ ਕਰਦਾ ਹੈ, `ToSockAddr` ਸਿਰਫ਼ ਨੰਬਰਿਕ ਐਡਰੈਸ ਪਾਰਸ ਕਰਦਾ ਹੈ, ਡੋਮੇਨ ਨਾਂ ਦੀ ਖੋਜ ਨਹੀਂ ਕਰਦਾ।

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਜ਼ੀਰੋ-ਏਲਾਕੇਸ਼ਨ ਐਡਰੈਸ ਪਾਰਸਿੰਗ: `ToSockAddr` ਦਾ `to_sock_addr` ਤੇ `first_sock_addr` ਟੈਕਸਟ ਨੂੰ in-place `SocketAddr` 'ਚ ਪਾਰਸ ਕਰਦੇ ਹਨ, ਡੋਮੇਨ ਪਾਰਸਿੰਗ ਨਹੀਂ ਕਰਦੇ। `SingleAddrIter` ਨਤੀਜੇ ਨੂੰ ਸਟੈਕ 'ਤੇ `Option<SocketAddr>` 'ਚ ਸੰਭਾਲਦਾ ਹੈ, `size_hint`, `count` ਤੇ `ExactSizeIterator::len` ਸਭ ਇਸੇ ਇੱਕ ਫ਼ੀਲਡ ਤੋਂ ਔਖਦੇ ਹਨ। `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` ਤੇ `&T` ਲਈ ਮੁਲਾਅਦੇ ਹਨ; ਜੇ ਟੈਕਸਟ ਅਨਿਯਮਿਤ ਹੈ ਤਾਂ `NetError::InvalidAddr` ਮੌਜੂਦਾ ਹੈ, ਸਰੋਤ ਖ਼ਾਲੀ ਹੋਣ 'ਤੇ `NetError::EmptyAddr` ਮੌਜੂਦਾ ਹੈ।
- Lazy ਬਫ਼ਰ ਪੂਲ: `NetBufPool<D>` ਦੋ `OnceCell` ਵੱਲੋਂ ਕ੍ਰਮਵਾਰ ਡ੍ਰਾਈਵਰ-ਮੈਨੇਜਡ ਪੂਲ ਤੇ ਲੋਕਲ ਏਰੀਨਾ ਪੂਲ ਸੰਭਾਲਦਾ ਹੈ। `NetBufPool::new` ਤੇ `NetCore::new` ਸਿਰਫ਼ ਖ਼ਾਲੀ ਸਲੌਟ ਬਣਾਉਂਦੇ ਹਨ, ਕੋਈ ਬਫ਼ਰ ਏਲਾਕੇਟ ਨਹੀਂ ਕੀਤਾ ਜਾਂਦਾ; `driver_pool` ਪਹਿਲੀ ਕਾਲ 'ਤੇ ਹੀ `NetDriver::buf_pool_new` ਤੋਂ ਮੰਗਦਾ ਹੈ, ਵਿਫ਼ਲ ਹੋਣ 'ਤੇ ਕੈਸ਼ ਨਹੀਂ ਕੀਤਾ ਜਾਂਦਾ, ਅਗਲੀ ਕਾਲ 'ਤੇ ਫਿਰ ਕੋਸ਼ਿਸ਼ ਕੀਤੀ ਜਾਂਦੀ ਹੈ; `local_pool` ਪਹਿਲੀ ਕਾਲ 'ਤੇ ਹੀ `BufPool::with_cfg` ਨਾਲ ਪੂਲ ਬਣਾਉਂਦਾ ਹੈ। `alloc(size)` ਜੋ ਵੱਡਾ `SizeClass` ਚੁਣਦਾ ਹੈ ਜੋ `size` ਨੂੰ ਸਮੇਟ ਸਕੇ, `alloc_class(class)` ਸਿੱਧਾ ਮੰਜ਼ੂਰ ਸਾਈਜ਼ ਕਲਾਸ ਲੈਂਦਾ ਹੈ।
- 1 Hz ਰੀਕਲੈਮ ਹੁੱਕ: ਲੋਕਲ ਪੂਲ ਦੇ ਬਣਨ ਸਮੇਂ ਜੇ ਪਹਿਲਾਂ ਹੀ `hio_exec::CoreContext` 'ਚ ਹੋਣਾ ਹੋਵੇ, ਤਾਂ `hio_exec::try_register_reclaim` ਰਾਹੀਂ `ReclaimHook` ਵਜੋਂ ਰਜਿਸਟਰ ਹੁੰਦਾ ਹੈ, ਈਗਜ਼ੈਕਿਊਟਰ ਦਾ ਪ੍ਰਤੀ-ਸੈਕੰਡ ਰੀਕਲੈਮ tick ਫਿਰ `on_reclaim` ਕਾਲ ਕਰਕੇ ਖ਼ਾਲੀ ਏਰੀਨਾ ਛੁਡਾਉਂਦਾ ਹੈ। `is_reclaim_registered` ਰਜਿਸਟਰੇਸ਼ਨ ਨਤੀਜਾ ਦੱਸਦਾ ਹੈ; ਕਾਨਟੈਕਸਟ 'ਚ ਨਾ ਹੋਣ ਦੀ ਸਥਿਤੀ 'ਚ ਪੂਲ ਅਜੇ ਵੀ ਅਨਰਜਿਸਟਰਡ ਰਹਿੰਦਾ ਹੈ, ਟੁਰ-ਲੂਪ ਚਲਾਉਣ ਤੋਂ ਪਹਿਲਾਂ ਪੂਲ ਬਣਾਇਆ ਜਾ ਸਕਦਾ ਹੈ। `trim_idle_rss(now_ns)` ਪੂਲ ਪਹਿਲਾਂ ਤੋਂ ਮੌਜੂਦ ਹੋਵੇ ਤੱਕ ਸਮਾਨ ਰੀਕਲੈਮ ਫਲੋ ਹੱਥ ਨਾਲ ਚਲਾਉਂਦਾ ਹੈ, ਬਣਿਆ ਨਾ ਹੋਇਆ ਪੂਲ ਇਸ ਕਰਕੇ ਬਣਦਾ ਨਹੀਂ; `NetBufPool` ਦੇ ਖ਼ਤਮ ਹੋਣ 'ਤੇ ਹੁੱਕ ਅਨਰਜਿਸਟਰ ਹੁੰਦਾ ਹੈ।
- ਰੇਜ਼ੀਨੀਅਲ ਅਨਬਾਈਂਡ ਹੈਂਡਲ: `Unbound<D>` `NetDriver::UnboundSock` ਨੂੰ ਰੈਪ ਕਰਦਾ ਹੈ, `Domain` ਤੇ `SockType` ਸੰਭਾਲਦਾ ਹੈ, value-ਧਾਰਿਤ ਕ੍ਰੋ-ਥ੍ਰੇਡ ਮੂਵ ਕਰਦਾ ਹੈ। `adopt` ਹੈਂਡਲ ਨੂੰ ਖਪਤ ਕਰਦਾ ਹੈ ਤੇ ਟਾਰਗੇਟ ਕੋਰ 'ਤੇ `NetDriver::sock_adopt` ਕਾਲ ਕਰਦਾ ਹੈ, ਇਸ ਕਰਕੇ ਇੱਕੋ ਡਿਸਕ੍ਰਿਪਟਰ ਦੋ ਵਾਰੀ ਰਜਿਸਟਰ ਨਹੀਂ ਹੋ ਸਕਦਾ। `SockOpt` `SockCfg` ਦਾ ਕਾਪੀਏਬਲ ਬਿਲਡਰ ਹੈ, ਜੋ `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` ਤੇ `with_v6_only` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। `NetCore<D>` ਦੋ `Rc` ਨਾਲ ਡ੍ਰਾਈਵਰ ਤੇ ਪੂਲ ਸਾਂਝੇ ਕਰਦਾ ਹੈ, `clone` ਸਿਰਫ਼ ਰਿਫ਼ਰੈਂਸ ਕਾਊਂਟ ਵਧਾਉਂਦਾ ਹੈ।
- ਕਮ ਕੱਪਲਿੰਗ ਤੇ ਥ੍ਰੇਡ ਸਿੰਕਰੋਨਾਈਜ਼ੇਸ਼ਨ ਤੋਂ ਮੁਕਤ: crate `thiserror` ਤੋਂ ਇਲਾਵਾ ਸਿਰਫ਼ `hio_trait`, `hio_buf` ਤੇ `hio_exec` 'ਤੇ ਨਿਰਭਰ ਹੈ, `hio_sync`, `hio_dns` ਜਾਂ ਕੋਈ ਵੀ ਪ੍ਰੋਟੋਕੋਲ crate 'ਤੇ ਨਹੀਂ। `NetBufPool` `PhantomData<*mut ()>` ਵਰਤ ਕੇ `!Send + !Sync` ਬਰਕਰਾਰ ਰੱਖਦਾ ਹੈ, `NetCore<D>` ਅੰਦਰਲੇ `Rc<NetBufPool<D>>` ਰਾਹੀਂ ਉਸੇ ਸੰਦਰਭ ਲੈਂਦਾ ਹੈ; ਕ੍ਰੋ-ਥ੍ਰੇਡ 'ਤੇ ਸਿਰਫ਼ `Unbound<D>` ਦਾ ਮਲਕੀਅਤ ਮੂਵ ਹੁੰਦੀ ਹੈ। ਪੂਲ-ਅੰਦਰਲਾ ਸਟੇਟ `Rc`, `Cell` ਤੇ `RefCell` ਨਾਲ ਜੋੜਿਆ ਹੋਇਆ ਹੈ, ਕੋਈ ਐਟਮਿਕ ਇੰਸਟ੍ਰੈਕਸ਼ਨ ਜਾਂ ਲਾਕ ਨਹੀਂ।

## ਮੋਡਿਊਲ ਢਾਂਚਾ

- `src/lib.rs`: ਮੋਡਿਊਲ ਦਿੱਗੜ, crate-ਧਾਰੀ ਡੌਕੂਮੈਂਟੇਸ਼ਨ, ਗਲੋਬਲ ਲਿੰਟ ਸੰਦਰਭ ਤੇ crate-ਰੂਟ ਰੀ-ਐਕਸਪੋਰਟ।
- `src/error.rs`: `NetError` ਦੀਆਂ ਫੇਲ੍ਹ ਬ੍ਰਾਂਚਾਂ, `Result<T>` ਏਲੀਅਸ ਤੇ `std::io::Error` ਵੱਲ ਕਨਵਰਜ਼ਨ।
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` ਤੇ ਸਾਰੀਆਂ ਐਡਰੈਸ ਸਰੋਤ ਮੁਲਾਕਾਤਾਂ।
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` ਤੇ `DEFAULT_DRIVER_BUF_LEN`।
- `src/sock.rs`: `SockOpt`, `Unbound<D>` ਤੇ `NetCore<D>`।
- `examples/net_base.rs`: ਐਡਰੈਸ ਪਾਰਸਿੰਗ, lazy ਬਫ਼ਰ ਪੂਲ ਤੇ ਅਨਬਾਈਂਡ ਸੌਕਟ ਦਾ ਪੂਰਾ ਡਿਮੋ।

## ਵਰਤੋਂ ਉਦਾਹਰਣ

ਹੇਠਾਂ ਦਿੱਤੀ ਪੂਰੀ ਚੱਲਦੀ ਉਦਾਹਰਣ `examples/net_base.rs` ਨਾਲ ਸਾਂਝੀ ਹੈ:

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

## ਡਿਜ਼ਾਈਨ ਪਿਛੋਕੜ

ਸਟੈਂਡਰਡ ਲਾਈਬ੍ਰੇਰੀ ਦਾ `ToSocketAddrs` ਟੈਕਸਟ ਨੂੰ ਡੋਮੇਨ ਨਾਂ ਪਾਰਸਿੰਗ 'ਚ ਛੱਡ ਦਿੰਦਾ ਹੈ, ਜੋ ਏਲਾਕੇਟ ਵੀ ਕਰ ਸਕਦਾ ਹੈ ਤੇ ਬਲਾਕ ਵੀ, ਤੇ ਨੰਬਰਿਕ ਪਾਰਸਿੰਗ ਨੂੰ ਨਾਂ ਪਾਰਸਿੰਗ ਨਾਲ ਇੱਕੋ ਰਸਤੇ 'ਤੇ ਜੋੜਦਾ ਹੈ। `hio_net` ਸਿਰਫ਼ ਨੰਬਰਿਕ ਐਡਰੈਸ ਹੀ ਸੰਭਾਲਦਾ ਹੈ: ਟੈਕਸਟ in-place `SocketAddr::parse` 'ਚ ਜਾਂਦਾ ਹੈ, ਡੋਮੇਨ ਨਾਂ ਸਤਰ ਉੱਪਰਲੇ `hio_dns` ਲਈ ਛੱਡੇ ਜਾਂਦੇ ਹਨ। `ToSockAddr` trait ਰਾਹੀਂ ਟੈਕਸਟ, `SocketAddr`, ਐਡਰੈਸ-ਤੇ-ਪੋਰਟ ਟਿਊਪਲ ਤੇ ਅਰੇ ਸਮੇਤ ਸਾਰੇ ਸਰੋਤਾਂ ਨੂੰ ਇੱਕੋ ਬਣਾਉਂਦਾ ਹੈ, ਪ੍ਰੋਟੋਕੋਲ ਕੋਡ ਨੂੰ ਇਹ ਵੱਖ ਕਰਨ ਦੀ ਲੋੜ ਨਹੀਂ ਕਿ ਕਾਲਰ ਨੇ ਕਿਹੋ ਚੀਜ਼ ਦਿੱਤੀ ਹੈ; `SingleAddrIter` ਇੱਕੋ ਨਤੀਜੇ ਨੂੰ ਵੀ ਇਟਰੇਟਰ ਰੂਪ 'ਚ ਮੌਜੂਦਾ ਕਰਦਾ ਹੈ, ਬਿਨਾਂ ਕਿਸੇ ਬਾਕਸ ਜਾਂ `Vec` ਏਲਾਕੇਸ਼ਨ ਦੇ।

ਬਫ਼ਰ ਪੂਲ ਦੀ ਚੋਣ ਇਸ 'ਤੇ ਨਿਰਭਰ ਕਰਦੀ ਹੈ ਕਿ ਕਨੈਕਸ਼ਨ ਅਸਲ 'ਚ ਮੈਨੇਜਡ ਰਿਸੀਵ ਵਰਤਦਾ ਹੈ ਜਾਂ ਨਹੀਂ। ਸਿਰਫ਼ ਆਮ ਸੌਕਟ ਰਾਜ਼ ਕਰਨ ਵਾਲਾ ਪ੍ਰੋਗਰਾਮ ਡ੍ਰਾਈਵਰ ਪੂਲ ਦੀ ਲੋੜ ਨਹੀਂ ਰੱਖਦਾ, ਅਤੇ ਥੋੜ੍ਹਾ ਪ੍ਰੋਟੋਕੋਲ ਪਾਰਸਿੰਗ ਕਰਨ ਵਾਲਾ ਪ੍ਰੋਗਰਾਮ ਵੱਡੇ ਏਰੀਨਾ ਦੀ ਲੋੜ ਨਹੀਂ ਰੱਖਦਾ। ਦੋ `OnceCell` ਨਿਰਮਾਣ ਸਮਾਂ ਪਹਿਲੀ ਬੋਰੋ ਤੱਕ ਟਾਲਦੇ ਹਨ, `NetBufPool::new` ਆਪਣੇ ਆਪ ਯੂਕ ਏਲਾਕੇਸ਼ਨ ਨਹੀਂ ਪੈਦਾ ਕਰਦਾ, `NetCore::new` ਸਿਰਫ਼ ਸਾਂਝੇ ਹੈਂਡਲ ਲਈ ਇੱਕ `Rc` ਏਲਾਕੇਟ ਕਰਦਾ ਹੈ; `driver_pool` ਦਾ ਫੇਲ੍ਹ ਨਤੀਜਾ ਸਲੌਟ 'ਚ ਲਿਖਿਆ ਨਹੀਂ ਜਾਂਦਾ, ਤਾਂ ਕਿ ਇੱਕ ਅਸਥਾਈ ਖ਼ਾਤਾ ਪੂਲ ਨੂੰ ਹਮੇਸ਼ਾ ਆਨਉਪਲਬਧ ਨਾ ਬਣਾ ਦੇਵੇ। ਡ੍ਰਾਈਵਰ ਪੂਲ ਬੈਕਐਂਡ ਵੱਲੋਂ ਨਿਰਧਿਸ਼ਟ ਬਲਾਕ ਗਿਣਤੀ ਅਨੁਸਾਰ ਏਲਾਕੇਟ ਹੁੰਦਾ ਹੈ, ਲੋਕਲ ਪੂਲ ਸਾਈਜ਼-ਕਲਾਸ ਅਨੁਸਾਰ ਏਰੀਨਾ ਮੈਪ ਕਰਦਾ ਹੈ, ਦੋਵੇਂ ਵਿਅਤਕਪਰਹੀ ਹਨ, ਇਸ ਲਈ ਇੱਕ ਦੂਜੇ ਨੂੰ ਟ੍ਰਿਗਰ ਨਹੀਂ ਕਰਦੇ।

ਏਰੀਨਾ ਟ੍ਰੈਫਿਕ ਬਰਸਤ ਦੇ ਦੌਰਾਨ ਵਧਦਾ ਹੈ, ਬਰਸਤ ਖ਼ਤਮ ਹੋਣ ਤੋਂ ਬਾਅਦ ਖ਼ਾਲੀ ਬਲਾਕ ਅਜੇ ਵੀ ਮੈਪ ਹੋਏ ਪੇਜ ਜ਼ੇਰੋਂ ਰੱਖਦੇ ਹਨ। ਹਰ ਕੋਰ 'ਚ ਪਹਿਲਾਂ ਤੋਂ ਈਗਜ਼ੈਕਿਊਟਰ ਦਾ ਰੀਕਲੈਮ tick ਹੈ, ਪੂਲ ਨੂੰ ਸਿਰਫ਼ `ReclaimHook` ਵਜੋਂ ਰਜਿਸਟਰ ਹੋਣਾ ਚਾਹੀਦਾ ਹੈ, ਆਪਣਾ ਆਪਣਾ ਟਾਈਮਰ ਜਾਂ ਬੈਕਗ੍ਰਾਊਂਡ ਥ੍ਰੇਡ ਦੀ ਲੋੜ ਨਹੀਂ; ਇੱਕ ਸੈਕੰਡ ਦਾ ਘੁਰਨਾ ਖ਼ਾਲੀ ਮੈਮੋਰੀ ਰੀਕਲੈਮ ਕਰਨ ਲਈ ਯਾਤਾ ਹੈ, ਤੇ ਰੀਕਲੈਮ ਆਪਣਾ ਆਪ ਬੋਧ ਨਹੀਂ ਬਣਦਾ। ਰੀਕਲੈਮ ਈਗਜ਼ੈਕਿਊਟਰ 'ਤੇ ਲੱਗਦਾ ਹੈ, ਪੂਲ 'ਤੇ ਨਹੀਂ: ਖ਼ਾਲੀ-ਮੈਦਾਨੀ ਨਿਰਣ ਲਈ ਇੱਕੋ ਕਲਾਕ ਸਰੋਤ ਹੈ, ਪੂਲ ਆਪਣੇ ਆਪ ਟਾਈਮਰ ਨਹੀਂ ਰੱਖਦਾ, ਤੇ ਆਪਣੇ ਆਪ ਕੋਈ ਚੱਲਦਾ ਲੂਪ 'ਚ ਹੋਣ ਦਾ ਫ਼ਰਜ਼ ਵੀ ਨਹੀਂ ਰੱਖਦਾ।

ਸੌਕਟ ਡਿਸਕ੍ਰਿਪਟਰ ਸਿਰਫ਼ ਇੱਕ ਵਾਰ ਰਜਿਸਟਰ ਹੋ ਸਕਦਾ ਹੈ, `Unbound` ਖਪਤ-ਧਾਰਿਤ `adopt` ਰਾਹੀਂ ਇਹ ਸੰਦਰਭ ਟਾਈਪ ਸਿਸਟਮ 'ਚ ਲਿਖਦਾ ਹੈ: ਹੈਂਡਲ value-ਧਾਰਿਤ ਹੋਕੇ ਟਰਾਂਸਫ਼ਰ ਹੁੰਦਾ ਹੈ, ਏਡਾਪਟ ਤੋਂ ਬਾਅਦ ਮੂਲ ਮੁੱਲ ਮੌਜੂਦ ਨਹੀਂ ਰਹਿੰਦਾ। ਪੂਲ ਸਟੇਟ ਸਿੰਗਲ-ਕੋਰ ਦਾ ਹੈ, `NetBufPool` ਦਾ `!Send + !Sync` ਕ੍ਰੋ-ਥ੍ਰੇਡ ਸ਼ੇਰਿੰਗ ਨੂੰ ਕੰਪਾਈਲ ਏਰਰ ਬਣਾ ਦਿੰਦਾ ਹੈ; ਕ੍ਰੋ-ਕੋਰ 'ਤੇ ਸਿਰਫ਼ `Unbound` ਮੂਵ ਹੁੰਦਾ ਹੈ, ਜਿਸਦਾ ਮੂਲ ਹੈਂਡਲ `Send` ਹੈ। ਇਸ ਤਰ੍ਹਾਂ ਕੋਈ ਐਟਮਿਕ ਕਾਊਂਟ ਜਾਂ ਲਾਕ ਦੀ ਲੋੜ ਨਹੀਂ, ਸਹੀ ਨਿਯਮ ਮਲਕੀਅਤ ਵੱਲੋਂ ਗਰੰਟੀਦਾ ਹੈ, ਸਿੰਕਰੋਨਾਈਜ਼ੇਸ਼ਨ ਪ੍ਰਿਮਿਟਿਵਾਂ ਵੱਲੋਂ ਨਹੀਂ।
