[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio ନେଟୱର୍କ ଷ୍ଟାକର ସାଧାରଣ ମୂଳ ଭିତ୍ତି। ଏହା ପ୍ରତ୍ୟେକ ଟ୍ରାନ୍ସପୋର୍ଟ ବ୍ୟାକ୍‌ଏଣ୍ଡରେ ସାଧାରଣ ଅଂଶଗୁଡ଼ିକୁ ଏକ ସ୍ତରରେ ସ୍ଥାପନ କରେ: ଆଡ୍ରେସ୍ ଲିଟରାଲର ସ୍ଥାନିକ ପାର୍ସିଂ, କୋର-ପ୍ରତି ଦୃସ୍ତ ଭାବରେ ସୃଷ୍ଟି ହେଉଥିବା ବଫର ପୁଲ, ସୋକେଟ୍ ବିକଳ୍ପ ଗଠକ, ଏବଂ ଆଉ କୌଣସି କୋର ଦ୍ୱାରା ଗ୍ରହଣ ନହୋଇଥିବା ରେଲିୟର ସୋକେଟ୍ ହାଣ୍ଡଲ୍।

ଅନ୍ତରଘଟକ ଏକ-କୋର ଏଭେଣ୍ଟ ଲୁପ୍ ଚାରିପାଖରେ ଡିଜାଇନ୍ କରାଯାଇଛି। `NetCore<D>` ଏକ ଡ୍ରାଇଭର ଏବଂ ଏକ ବଫର ପୁଲ ପାଳନ କରେ, `Unbound<D>` ବିନିୟୋଜିତ କିନ୍ତୁ ଅପଞ୍ଜୀକୃତ ସୋକେଟ୍‌କୁ ସୂଚାଏ, `ToSockAddr` କେବଳ ସାଂଖ୍ୟିକ ଆଡ୍ରେସ୍ ପାର୍ସ କରେ, ଡୋମେନ୍ ନାମ ଅନୁସନ୍ଧାନ କରେ ନାହିଁ।

## ମୂଳ ଲକ୍ଷଣ

- ଶୂନ-ଏଲୋକେସନ୍ ଆଡ୍ରେସ୍ ପାର୍ସିଂ: `ToSockAddr` ର `to_sock_addr` ଏବଂ `first_sock_addr` ଟେକ୍ଷ୍ଟକୁ ସ୍ଥାନିକ ଭାବରେ `SocketAddr` ରେ ପାର୍ସ କରେ, ଡୋମେନ୍ ନାମ ପ୍ରତିଦୃଷ୍ଟି କରେ ନାହିଁ। `SingleAddrIter` ଫଳାଫଳକୁ ଷ୍ଟାକ୍‌ରେ ଥିବା `Option<SocketAddr>` ରେ ସଂରକ୍ଷଣ କରେ, `size_hint`, `count` ଏବଂ `ExactSizeIterator::len` ଏହି ଏକ ଫିଲ୍ଡରୁ ନିଷ୍କରିତ ହୁଏ। `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` ଏବଂ `&T` ପାଇଁ ଅବସ୍ଥିତ; ଅବ୍ଯବସ୍ଥା ଟେକ୍ଷ୍ଟ ପାଇଁ `NetError::InvalidAddr` ଫିରୟାଏ, ଉତ୍ସ ଖାଲି ହେଲେ `NetError::EmptyAddr` ଫିରୟାଏ।
- ଦୃସ୍ତ ବଫର ପୁଲ: `NetBufPool<D>` ଦୁଇଟି `OnceCell` ବ୍ୟବହାର କରି ଡ୍ରାଇଭର-ସମ୍ପାଦିତ ପୁଲ ଏବଂ ସ୍ଥାନୀୟ àreana ପୁଲକୁ ପୃଥକ ଭାବରେ ସଂରକ୍ଷଣ କରେ। `NetBufPool::new` ଏବଂ `NetCore::new` କେବଳ ଖାଲି ସ୍ଳୋଟ୍ ସୃଷ୍ଟି କରେ, କୌଣସି ବଫର ଏଲୋକେସନ୍ କରେ ନାହିଁ; `driver_pool` ପ୍ରଥମ କଲ୍‌ରେ ହିଁ `NetDriver::buf_pool_new` କୁ ଆବେଦନ କରେ, ବିଫଳ ହେଲେ କେଶ୍‌ କରେ ନାହିଁ, ପରବର୍ତ୍ତୀ କଲ୍‌ରେ ପୁଣି ପ୍ରୟାସ କରେ; `local_pool` ପ୍ରଥମ କଲ୍‌ରେ ହିଁ `BufPool::with_cfg` ଦ୍ୱାରା ପୁଲ ସୃଷ୍ଟି କରେ। `alloc(size)` `size`କୁ ଧାରଣ କରିପାରୁଥିବା ସାନତମ `SizeClass` ଚୟନ କରେ, `alloc_class(class)` ସିଧାସଳଖ ନିର୍ଦ୍ଦିଷ୍ଟ ସାଇଜ୍ କ୍ଲାସ୍ ନିଏ।
- 1 Hz ପୁନର୍ଗ୍ରହଣ ହୁକ୍: ସ୍ଥାନୀୟ ପୁଲ ସୃଷ୍ଟି ସମୟରେ ଯଦି ପୂର୍ବରୁ `hio_exec::CoreContext` ଭିତରକୁ ପ୍ରବେଶ କରିଥାଏ, ତେବେ `hio_exec::try_register_reclaim` ଦ୍ୱାରା `ReclaimHook` ଭାବରେ ପଞ୍ଜୀକରଣ ହୁଏ, ଏକ୍ଜେକ୍ୟୁଟରର ପ୍ରତି-ସେକେଣ୍ଡ ପୁନର୍ଗ୍ରହଣ tick ପରେ `on_reclaim` କୁ କଲ୍‌ କରି ଖାଲି àreana ମୁକ୍ତ କରେ। `is_reclaim_registered` ପଞ୍ଜୀକରଣ ଫଳାଫଳ ଦର୍ଶାଏ; କଣ୍ଟେକ୍ସଟ୍ ଭିତରକୁ ନ ଗଲେ ପୁଲ ଅପଞ୍ଜୀକୃତ ରହେ, ଶୁଭ୍ ଲୁପ୍ ପୂର୍ବରୁ ପୁଲ ସୃଷ୍ଟି କରାଯାଇପାରେ। `trim_idle_rss(now_ns)` ପୁଲ ଆଲ୍ରେଡି ଥିଲେ ହାତରେ ସମାନ ପୁନର୍ଗ୍ରହଣ ପ୍ରବାହ ପ୍ରରୋଧ କରେ, ସୃଷ୍ଟି ହୋଇନଥିବା ପୁଲ ଏହି କାରଣରୁ ସୃଷ୍ଟି ହୁଏ ନାହିଁ; `NetBufPool` ବିନଶ୍ଟି ସମୟରେ ହୁକ୍ ଅପପଞ୍ଜୀକୃତ ହୁଏ।
- ରେଲିୟର ଅବିନ୍ଧନ ହାଣ୍ଡଲ୍: `Unbound<D>` `NetDriver::UnboundSock` କୁ ରାପ୍ କରେ, `Domain` ଏବଂ `SockType` ସଂରକ୍ଷଣ କରେ, ମାନ-ଅନୁସାରେ ଥ୍ରେଡ୍ ମଧ୍ୟରେ ସ୍ଥାନାନ୍ତର କରେ। `adopt` ହାଣ୍ଡଲ୍‌କୁ ସେବନ କରି ଟାର୍ଗେଟ୍ କୋରେ `NetDriver::sock_adopt` କୁ କଲ୍‌ କରେ, ତେଣୁ ସମାନ ଡିସ୍କ୍ରିପ୍ଟର ଦୁଇଥର ପଞ୍ଜୀକୃତ ହୋଇପାରିବ ନାହିଁ। `SockOpt` ହେଉଛି `SockCfg` ର ପ୍ରତିନିୱାସ ଗଠକ, `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` ଏବଂ `with_v6_only` ପ୍ରଦାନ କରେ। `NetCore<D>` ଦୁଇଟି `Rc` ଦ୍ୱାରା ଡ୍ରାଇଭର ଏବଂ ପୁଲ ସାଧାରଣ କରେ, `clone` କେବଳ ରେଫରେନ୍ସ ଗଣନା ବୃଦ୍ଧି କରେ।
- କମ୍-କପ୍ଲିଂ ଏବଂ ଥ୍ରେଡ୍-ସମନ୍ୱୟହୀନ: କ୍ରେଟ୍ `thiserror` ବ୍ୟତୀତ କେବଳ `hio_trait`, `hio_buf` ଏବଂ `hio_exec` ଉପରେ ନିର୍ଭର କରେ, `hio_sync`, `hio_dns` କିମ୍ବା ପ୍ରୋଟୋକୋଲ୍ କ୍ରେଟ୍ ଉପରେ ନିର୍ଭର କରେ ନାହିଁ। `NetBufPool` `PhantomData<*mut ()>` ଦ୍ୱାରା `!Send + !Sync` ରଖେ, `NetCore<D>` ମଧ୍ୟସ୍ଥରେ ଥିବା `Rc<NetBufPool<D>>` ମାଧ୍ୟମରେ ସମାନ ସୀମା ଉନ୍ନତି କରେ; ଥ୍ରେଡ୍ ମଧ୍ୟରେ କେବଳ `Unbound<D>` ର ଅଧିକାର ସ୍ଥାନାନ୍ତର କରାଯାଏ। ପୁଲ ଭିତରେ ଅବସ୍ଥା `Rc`, `Cell` ଏବଂ `RefCell` ଦ୍ୱାରା ସଂଗଠିତ, କୌଣସି ଆଟମିକ୍ ଇନ୍ଷ୍ଟ୍ରକ୍ସନ୍ କିମ୍ବା ଲକ୍ ନାହିଁ।

## ମଡ୍ୟୁଲ୍ ସଂରଚନା

- `src/lib.rs`: ମଡ୍ୟୁଲ୍ ଘୋଷଣା, କ୍ରେଟ୍-ସ୍ତର ଦସ୍ତାବେଜ, ସାମଗ୍ରୀକ୍ ଲିଣ୍ଟ ସୀମା ଏବଂ କ୍ରେଟ୍ ମୂଳ ପୁନର୍-ଏକ୍ସପୋର୍ଟ।
- `src/error.rs`: `NetError` ର ବିଫଳ ଶାଖା, `Result<T>` ଅଲିଆସ୍ ଏବଂ `std::io::Error` କୁ ପରିବର୍ତ୍ତନ।
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` ଏବଂ ସମସ୍ତ ଆଡ୍ରେସ୍ ଉତ୍ସ ଅବସ୍ଥିତି।
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` ଏବଂ `DEFAULT_DRIVER_BUF_LEN`।
- `src/sock.rs`: `SockOpt`, `Unbound<D>` ଏବଂ `NetCore<D>`।
- `examples/net_base.rs`: ଆଡ୍ରେସ୍ ପାର୍ସିଂ, ଦୃସ୍ତ ବଫର ପୁଲ ଏବଂ ଅବିନ୍ଧନ ସୋକେଟ୍‌ର ସମ୍ପୂର୍ଣ୍ଣ ପ୍ରଦର୍ଶନ।

## ବ୍ୟବହାର ଉଦାହରଣ

ନିମ୍ନଲିଖିତ ସମ୍ପୂର୍ଣ୍ଣ ଚାଲୁଥିବା ଉଦାହରଣଟି `examples/net_base.rs` ସହ ଅନୁରୂପ:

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

## ଡିଜାଇନ୍ ପୃଷ୍ଠଭୂମି

ପ୍ରମାଣିକ ଲାଇବ୍ରେରୀର `ToSocketAddrs` ଟେକ୍ଷ୍ଟକୁ ଡୋମେନ୍ ନାମ ପ୍ରତିଦୃଷ୍ଟିରେ ଦେଏ, ଯାହା ଏଲୋକେସନ୍ କରୁପାରେ, ବ୍ଲକ୍ ହୋଇପାରେ, ଏବଂ ସାଂଖ୍ୟିକ ପାର୍ସିଂକୁ ନାମ ପ୍ରତିଦୃଷ୍ଟି ସହିତ ଏକ ପଥରେ ବାନ୍ଧି ରଖେ। `hio_net` କେବଳ ସାଂଖ୍ୟିକ ଆଡ୍ରେସ୍ ସମ୍ଭାଳିବ: ଟେକ୍ଷ୍ଟକୁ ସ୍ଥାନିକ ଭାବରେ `SocketAddr::parse` କୁ ଦିଆଯାଏ, ଡୋମେନ୍ ନାମ ଟେକ୍ଷ୍ଟକୁ ଉର୍ଧ୍ୱସ୍ତରର `hio_dns` କୁ ଛାଡ଼ି ଦିଆଯାଏ। `ToSockAddr` trait ଦ୍ୱାରା ଟେକ୍ଷ୍ଟ, `SocketAddr`, ଆଡ୍ରେସ୍-ପୋର୍ଟ ଟ୍ୟୁପଲ୍ ଏବଂ ଅ୍ୟାରେୟ୍ ପରି ଉତ୍ସଗୁଡ଼ିକୁ ଏକତ୍ର କରେ, ପ୍ରୋଟୋକୋଲ୍ କୋଡ୍‌କୁ ଆବେଦନକାରୀ କେଉଁ ଧରଣର ଦେଇଥିବେ ତାହା ପୃଥକ କରିବାକୁ ହେବ ନାହିଁ; `SingleAddrIter` ଏକମାତ୍ର ଫଳାଫଳକୁ ଇଟରେଟର ରୂପରେ ଫିରୟାଉଥିବା ସମ୍ଭବ କରାଏ, ଇଅବକ୍ସ କିମ୍ବା `Vec` ଏଲୋକେସନ୍ ଆବଶ୍ୟକ ନ ହୋଇ।

ବଫର ପୁଲ ଚୟନ ସଂଯୋଗୀ ସବୁ ବସ୍ତବରେ ହସ୍ତକୃତ ଅଭିଲମ୍ବନ ବ୍ୟବହାର କରୁଛି କି ନାହିଁ ସହ ନିର୍ଭର କରେ। କେବଳ ସାଧାରଣ ସୋକେଟ୍ ଦ୍ୱାରା ଅଭିଲମ୍ବନ-ପ୍ରସ୍ତାର କରୁଥିବା ପ୍ରୋଗ୍ରାମ୍‌କୁ ଡ୍ରାଇଭର ପୁଲ ଆବଶ୍ୟକ ନାହିଁ, କିଛି ପ୍ରୋଟୋକୋଲ୍ ପାର୍ସିଂ କରୁଥିବା ପ୍ରୋଗ୍ରାମ୍‌କୁ ମଧ୍ୟ ବଡ଼ àreana ଆବଶ୍ୟକ ନାହିଁ। ଦୁଇଟି `OnceCell` ସୃଷ୍ଟି ସମୟକୁ ପ୍ରଥମ ବୋଓର୍ଯୁ ପର୍ଯ୍ୟନ୍ତ ପଛକୁ ଠେଲାଏ, `NetBufPool::new` ନିଜେ କୌଣସି ହିପ୍ ଏଲୋକେସନ୍ କରେ ନାହିଁ, `NetCore::new` କେବଳ ସାଧାରଣ ହାଣ୍ଡଲ୍ ପାଇଁ ଏକ `Rc` ଏଲୋକେସନ୍ କରେ; `driver_pool` ର ବିଫଳ ଫଳାଫଳ ସ୍ଳୋଟ୍‌ରେ ଲେଖାଯାଏ ନାହିଁ, ଯେପର୍ଯ୍ୟନ୍ତ ଏକଥରୀୟ ତ୍ରୁଟି ପୁଲକୁ ସ୍ଥାୟୀ ଭାବରେ ଅସମ୍ଭବ କରିବ ନାହିଁ। ଡ୍ରାଇଭର ପୁଲ ବ୍ୟାକ୍‌ଏଣ୍ଡ୍ ଦ୍ୱାରା ନିର୍ଦ୍ଦିଷ୍ଟ ବ୍ଲକ୍ ସଂଖ୍ୟା ଅନୁସାରେ ଏଲୋକେସ୍ ହୁଏ, ସ୍ଥାନୀୟ ପୁଲ ସାଇଜ୍ କ୍ଲାସ୍ ଅନୁସାରେ àreana ମ୍ୟାପ୍ କରେ, ଦୁହିଁର ବ୍ୟବହାର ଭିନ୍ନ, ତେଣୁ ପରସ୍ପରକୁ ପ୍ରରୋଧ କରେ ନାହିଁ।

àreana ଟ୍ରାଫିକ୍ ବ୍ରାକ୍ସ ଅବସ୍ଥାରେ ବୃଦ୍ଧି ପାଏ, ବ୍ରାକ୍ସ ଶେଷ ହେଲେ ଖାଲି ବ୍ଲକ୍ ମ୍ୟାପ୍ଡ ପେଜ୍ ଅଧିକାର କରି ରହେ। ପ୍ରତି କୋରେ ଏକ୍ଜେକ୍ୟୁଟରର ପୁନର୍ଗ୍ରହଣ tick ଥାଏ, ପୁଲକୁ କେବଳ `ReclaimHook` ଭାବରେ ପଞ୍ଜୀକରଣ କରିବା ଯଥେଷ୍ଟ, ନିଜେ ଟାଇମର କିମ୍ବା ବ୍ୟାକ୍‌ଗ୍ରାଉଣ୍ଡ ଥ୍ରେଡ୍ ଆବଶ୍ୟକ ନାହିଁ; ଏକ ସେକେଣ୍ଡର ସୂକ୍ଷ୍ମତା ଖାଲି ମେମୋରୀ ପୁନର୍ଗ୍ରହଣ ପାଇଁ ଯଥେଷ୍ଟ, ପୁନର୍ଗ୍ରହଣ ନିଜେ ବୋଧ୍ୟ ଭାର ହୁଏ ନାହିଁ। ପୁନର୍ଗ୍ରହଣ ଏକ୍ଜେକ୍ୟୁଟରରେ ଲାଗିଛି ପୁଲରେ ନୁହେଁ: ଖାଲି ନିର୍ଣ୍ଣୟ ପାଇଁ ଏକମାତ୍ର କ୍ଲକ୍ ଉତ୍ସ ଅଛି, ପୁଲ ନିଜେ ଟାଇମର ଅଧିକାର କରେ ନାହିଁ, ନିଜକୁ କୌଣସି ଚାଲୁଥିବା ଲୁପ୍ ଭିତରେ ଥିବା ଅନୁମାନ ମଧ୍ୟ କରେ ନାହିଁ।

ସୋକେଟ୍ ଡିସ୍କ୍ରିପ୍ଟର କେବଳ ଥିସର ପଞ୍ଜୀକୃତ ହୋଇପାରେ, `Unbound` ଦ୍ୱାରା ସେବନ-ଆଧାରିତ `adopt` ଏହି ସୀମାକୁ ଟାଇପ୍ ସିଷ୍ଟମ୍‌ରେ ଲେଖିଥାଏ: ହାଣ୍ଡଲ୍ ମାନ-ଅନୁସାରେ ପରିବହନ ହୁଏ, ଅଭିଲମ୍ବନ ପରେ ମୂଳ ମାନ ଅଧିକ ଅବସ୍ଥାରେ ନାହିଁ। ପୁଲ ଅବସ୍ଥା ଏକ-କୋରର, `NetBufPool` ର `!Send + !Sync` ଥ୍ରେଡ୍-ମଧ୍ୟରେ ସାଧାରଣକୁ କମ୍ପାଇଲ୍-ଟାଇମ୍ ତ୍ରୁଟିରେ ପରିଣତ କରେ; କୋର-ମଧ୍ୟରେ କେବଳ `Unbound` ସ୍ଥାନାନ୍ତର କରାଯାଏ, ଏହା ଅଧିକାର କରୁଥିବା ମୂଳ ହାଣ୍ଡଲ୍ `Send`। ଏହିପରି ଆଟମିକ୍ କାଉଣ୍ଟ କିମ୍ବା ଲକ୍ ଆବଶ୍ୟକ ନାହିଁ, ସଠିକତା ଅଧିକାର ଦ୍ୱାରା ନୁହେଁ ସମନ୍ୱୟ-ମୂଳକ ଦ୍ୱାରା ଗାରଣ୍ଟି ଦିଆଯାଏ।
