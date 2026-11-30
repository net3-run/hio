[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Ang pampublikong pundasyon ng network stack ng hio. Ipinatatag nito sa iisang antas ang mga bahaging ginagamit ng bawat transport backend: in-place na pag-parse ng address literal, lazily na likhang buffer pool bawat core, socket option builder, at linear socket handle na hindi pa kinukuhang anumang core.

Ang interface ay dinisenyo para sa single-core event loop. Ang `NetCore<D>` ay may driver at isang buffer pool, ang `Unbound<D>` ay isang configured ngunit hindi pa naka-register na socket, at ang `ToSockAddr` ay nag-parse lamang ng numeric address, walang domain name lookup.

## Mga Pangunahing Katangian

- Zero-allocation address parsing: Ang `to_sock_addr` at `first_sock_addr` ng `ToSockAddr` ay nag-parse ng text sa in-place upang maging `SocketAddr`, walang domain resolution. Ang `SingleAddrIter` ay nag-i-store ng resulta sa stack sa isang `Option<SocketAddr>`, at ang `size_hint`, `count`, at `ExactSizeIterator::len` ay lahat nagmumula sa isang field na ito. Na-implement ang `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]`, at `&T`; kung invalid ang text ay `NetError::InvalidAddr`, kung walang source ay `NetError::EmptyAddr`.
- Lazy buffer pool: Ang `NetBufPool<D>` ay gumagamit ng dalawang `OnceCell` upang i-save ang driver-managed pool at local arena pool. Ang `NetBufPool::new` at `NetCore::new` ay nagtatag lamang ng empty slots, walang allocation ng buffer; ang `driver_pool` ay una sa unang tawag ay hihingi mula sa `NetDriver::buf_pool_new`, kung mag-fail ay hindi ma-cache, susubukang muli sa susunod na tawag; ang `local_pool` ay una sa unang tawag ay gagawa ng pool gamit ang `BufPool::with_cfg`. Ang `alloc(size)` ay pumipili ng pinakamaliit na `SizeClass` na kayang lumubog sa `size`, ang `alloc_class(class)` ay direkta nang kumuha ng tinukoy na size class.
- 1 Hz reclaim hook: Kung ang local pool ay nasa loob na ng `hio_exec::CoreContext` noong paglikha, ito ay maarehistro bilang `ReclaimHook` gamit ang `hio_exec::try_register_reclaim`, at ang per-second reclaim tick ng executor ay tatawag ang `on_reclaim` upang i-release ang idle na arena. Ang `is_reclaim_registered` ay nag-uulat ng resulta ng pagrehistro; kapag hindi nasa context, ang pool ay mananatiling unregistered, kaya maaaring lumikha ng pool bago ang start loop. Ang `trim_idle_rss(now_ns)` ay manual trigger ng iisang reclaim process kapag may uming pool; ang hindi pa na-likhang pool ay hindi ma-create dahil rito; ang `NetBufPool` ay nag-u-unregister ng hook sa destructor.
- Linear unbound handle: Ang `Unbound<D>` ay nagsasagawa ng `NetDriver::UnboundSock`, nag-i-save ng `Domain` at `SockType`, at i-move nang by-value sa ibang thread. Ang `adopt` ay nag-consume ng handle at tatawag sa target core ang `NetDriver::sock_adopt`, kaya hindi magagamit ang iisang descriptor dalawang beses. Ang `SockOpt` ay isang copyable builder ng `SockCfg`, nagbibigay ng `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size`, at `with_v6_only`. Ang `NetCore<D>` ay gumagamit ng dalawang `Rc` upang i-share ang driver at pool, ang `clone` ay nag-aadd lamang ng reference count.
- Low coupling at walang thread synchronization: Ang crate ay bukod sa `thiserror`, depende lamang sa `hio_trait`, `hio_buf`, at `hio_exec`, hindi depende sa `hio_sync`, `hio_dns`, o protocol crate. Ang `NetBufPool` ay gumagamit ng `PhantomData<*mut ()>` upang panatiling `!Send + !Sync`, ang `NetCore<D>` ay nagsasalo ng parehong constraint sa pamamagitan ng `Rc<NetBufPool<D>>` sa loob; ang cross-thread ay i-move lamang ng ownership ng `Unbound<D>`. Ang pool state ay na-organize gamit ang `Rc`, `Cell`, at `RefCell`, walang atomic instructions o locks.

## Mga Module

- `src/lib.rs`: Mga module declaration, crate-level docs, global lint constraints, at crate root re-exports.
- `src/error.rs`: Mga failure branch ng `NetError`, `Result<T>` type alias, at conversion pau `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter`, at lahat ng address source implementations.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP`, at `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>`, at `NetCore<D>`.
- `examples/net_base.rs`: Buong demo ng address parsing, lazy buffer pool, at unbound socket.

## Sample Usage

Ang sumusunod na full runnable example ay tumutugma sa `examples/net_base.rs`:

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

## Design Background

Ang `ToSocketAddrs` ng standard library ay pumapasalin ang text sa domain resolution, posibleng mag-allocate, posibleng mag-block, at naka-bind ang numeric parsing at name resolution sa iisang path. Ang `hio_net` ay nangangasiwa lamang ng numeric address: ang text ay ipinapasa sa `SocketAddr::parse` sa in-place, ang domain string ay ibinabalik sa upper-layer `hio_dns`. Ang `ToSockAddr` ay gumagamit ng trait upang i-unify ang text, `SocketAddr`, address-port tuples, at arrays atbp.; ang protocol code ay hindi kailangang ipagkakilala kung ano ang ibinigay ng caller; ang `SingleAddrIter` ay nagpapahintulot na ang single result ay ma-return bilang iterator, walang boxing o `Vec` allocation.

Ang pagpili ng buffer pool ay nakadepende sa kung ang connection ay talagang gumagamit ng managed receive. Ang mga program na nag-aalloc lamang ng ordinaryong socket ay hindi kailangan ng driver pool, at ang mga program na nagpapa-lilimit lamang ng protocol parsing ay hindi kailangan ng malaking arena. Ang dalawang `OnceCell` ay humihila ng creation hanggang sa unang borrow, ang `NetBufPool::new` ay hindi nagpapaturot ng heap allocation, ang `NetCore::new` ay nag-aalloc lamang ng isang `Rc` para sa shared handle; ang failure result ng `driver_pool` ay hindi naka-sulat sa slot, upang hindi mag-permanent na unavailable ang pool dahil sa isang transient error. Ang driver pool ay na-alloc ng backend sa fixed block count, ang local pool ay nag-mamap ng size class sa arena, magkaiba ang layunin nila, kaya hindi sila mag-trigger sa bawat isa.

Ang arena ay lumalaki sa traffic burst, pagkatapos ng burst ang idle blocks ay nagsasalo pa rin ng mapped pages. Bawat core ay may reclaim tick ng executor, ang pool ay kailangan lamang magrehistro bilang `ReclaimHook`, hindi kailangan ng sariling timer o background thread; ang one-second granularity ay sapat na para reclaim ng idle memory, at hindi mabubulong ang reclaim na sarili. Ang reclaim ay nakakabit sa executor hindi sa pool: ang idle detection ay may unified clock source, ang pool ay hindi kailangang mag-imbak ng timer, at hindi kailangang mag-assume na nasa loob ng isang running loop.

Ang socket descriptor ay maaaring i-register lamang isang beses, ang `Unbound` ay gumagamit ng consuming `adopt` upang i-encode ang constraint na ito sa type system: ang handle ay napapasa by-value, pagkatapos ng adoption ay hindi na umiiral ang orihinal na value. Ang pool state ay nakauwi sa single core, ang `!Send + !Sync` ng `NetBufPool` ay nagpapatago sa compile-time ng cross-thread sharing; ang cross-core ay i-move lamang ng `Unbound`, ang raw handle na naging-posses nito ay `Send`. Kaya walang atomic counter o locks, ang correctness ay natataguyangan ng ownership hindi ng synchronization primitives.
