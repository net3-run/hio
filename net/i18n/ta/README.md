[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio நெட்வொர்க் ஸ்டேக்கின் பொது அடித்தளம். இது பரவர்தாவு பின்நிலைகளில் (transport backends) பரபொருளாக பயன்படுத்தப்படும் பகுதிகளை ஒரே அடுக்குளில் வைக்கிறது: முகவரி எழுத்துருக்களின் இடத்திலேய் விவரலி, அணுக்கூறு-வாரியாக தாமதமாக உருவாக்கப்படும் பூப்பர் தொகுப்புகள், சாக்கெட் விருப்ப உருவாக்கிகள், மற்றும் எந்த அணுக்கூறாலும் இன்னும் ஏற்கப்படாத நேரியல் சாக்கெட் கைப்பிடிகள்.

இடையூறு (interface) ஒற்றை அணுக்கூறு நிகழ்வு வளையத்தின் (single-core event loop) சூழலில் வடிவமைக்கப்பட்டுள்ளது. `NetCore<D>` ஒரு இயக்கியையும் (driver) ஒரு பூப்பர் தொகுப்பையும் கொண்டுள்ளது; `Unbound<D>` உள்ளமைக்கப்பட்ட ஆனால் பதிவறியற்ற சாக்கெட்டை குறிக்கிறது; `ToSockAddr` எண் முகவரிகளை மட்டுமே விவரலி செய்கிறது, பெயரஞ்சி தேடலை (domain lookup) செய்யదు.

## முக்கிய அம்சங்கள்

- நீர்ப்பிரித முகவரி விவரலி: `ToSockAddr`-ன் `to_sock_addr` மற்றும் `first_sock_addr` உரையை இடத்திலேயே `SocketAddr` ஆக மாற்றுகின்றன; பெயரஞ்சி விவரலி செய்யப்படுவதில்லை. `SingleAddrIter` முடிவை ஸ்டேக்கில் உள்ள `Option<SocketAddr>`-இல் சேமிக்கிறது; `size_hint`, `count` மற்றும் `ExactSizeIterator::len` ஆகியவை இந்த ஒரே புலத்திலிருந்து (field) பெறப்படுகின்றன. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` மற்றும் `&T` ஆகியவற்றுக்கு உருவாக்கப்பட்டுள்ளது; தவறான உரைக்கு `NetError::InvalidAddr` திருப்பப்படும்; மூலம் காலியானால் `NetError::EmptyAddr` திருப்பப்படும்.
- தாமத பூப்பர் தொகுப்பு: `NetBufPool<D>` இரண்டு `OnceCell` மூலம் இயக்கி-மேலாண்மை தொகுப்பையும் (driver-managed pool) உள்ளூர் அரீனா தொகுப்பையும் (local arena pool) தனித்தனியாக சேமிக்கிறது. `NetBufPool::new` மற்றும் `NetCore::new` காலி ஸ்ளாட்‌களை (slots) மட்டுமே உருவாக்குகின்றன; பூப்பர் ஒதுக்கப்படுவதில்லை. `driver_pool` முதல் அழைப்பில் `NetDriver::buf_pool_new`-இல் இருந்து வேண்டுகொள்கிறது; தோல்வி சேமிக்கப்படுவதில்லை, அடுத்த அழைப்பில் மீண்டும் முயற்சிக்கிறது. `local_pool` முதல் அழைப்பில் `BufPool::with_cfg` மூலம் தொகுப்பை உருவாக்குகிறது. `alloc(size)` `size`-ஐ அடையாளம் காணக்கூடிய மிகச்சிறிய `SizeClass`-ஐ தேர்ந்தெடுக்கிறது; `alloc_class(class)` நேரடியாக குறிப்பிட்ட அளவு வகுப்பை எடுக்கிறது.
- 1 Hz மீட்பு ஹூக்: உள்ளூர் தொகுப்பு உருவாக்கப்படுகையில் ஏற்கனவே `hio_exec::CoreContext`-இல் உள்ளால், `hio_exec::try_register_reclaim` மூலம் `ReclaimHook` ஆக பதிவு செய்யப்படும்; இயக்கியின் (executor) ஒவ்வொரு வினாடி மீட்பு டிக் (tick) பின்னர் `on_reclaim`-ஐ அழைத்து காலி அரீனாக்களை (free arenas) எடுக்கும். `is_reclaim_registered` பதிவு முடிவை அறிவிக்கிறது; கரண்டேக்சில் (context) இல்லாதபோது தொகுப்பு பதிவறியாமல் இருக்கும்; பணி வளையத்தை (event loop) தொடங்குவதற்கு முன் தொகுப்பை உருவாக்கலாம். `trim_idle_rss(now_ns)` தொகுப்பு ஏற்கனவே இருந்தால் அந்தே மீட்பு முறையை கைமுறையாக அச்செரிக்கும் (triggers); உருவாக்கப்படாத தொகுப்பு இதனால் உருவாக்கப்படாது; `NetBufPool` அழிவதில் (drop) ஹூக் நீக்கப்படும்.
- நேரியல் பதிவறியாத்த கைப்பிடி: `Unbound<D>` `NetDriver::UnboundSock`-ஐ பொருத்துகிறது (wraps), `Domain` மற்றும் `SockType`-ஐ சேமிக்கிறது, மதிப்பளில் (by value) ஸ்ரெட்-கடந்த நகர்வுக்கு உட்படுகிறது. `adopt` கைப்படியை உபயோகித்து (consumes) இலக்கு அணுக்கூறில் `NetDriver::sock_adopt`-ஐ அழைக்கிறது; அதனால் ஒரே விளக்கியை (descriptor) இரண்டு முறை பதிவு செய்ய முடியாது. `SockOpt` என்பது `SockCfg`-ன் நகர்த்தக்கூடிய (copyable) உருவாக்கி (builder); `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` மற்றும் `with_v6_only` ஆகியவற்றை வழங்குகிறது. `NetCore<D>` இரண்டு `Rc` மூலம் இயக்கியையும் தொகுப்பையும் பரபொருளாக (shared) வைக்கிறது; `clone` குறிப்பு எண்ணிக்கையை (reference count) மட்டுமே அதிகரிக்கிறது.
- குறைந்த இணைவு மற்றும் ஸ்ரெட் ஒத்திசைவு இல்லை: crate `thiserror`-ஐ தவிர `hio_trait`, `hio_buf` மற்றும் `hio_exec`-ஐ மட்டுமே சார்பாகக் கொண்டுள்ளது; `hio_sync`, `hio_dns` அல்லது நெறிமுறை crate-களுக்கு சார்பில்லை. `NetBufPool` `PhantomData<*mut ()>` மூலம் `!Send + !Sync` நிலையை பராமரிக்கிறது; `NetCore<D>` அதன் உள்ள `Rc<NetBufPool<D>>` வழியாக அதே கட்டுப்பாட்டை நேற்கிறது; ஸ்ரெட்-கடந்த நகர்வில் `Unbound<D>`-ன் உரிமையை மட்டுமே நகர்த்தப்படுகிறது. தொகுப்பு உள் நிலை `Rc`, `Cell` மற்றும் `RefCell` மூலம் அமைக்கப்படுகிறது; அணு அறிவுறைகளும் பூண்டுகளும் இல்லை.

## தொகுப்பு கட்டமைப்பு

- `src/lib.rs`: தொகுப்பு விடுதல் (module declarations), crate-நிலை ஆவணப்படுத்தல், பரபொருள் lint கட்டுப்பாடுகள் மற்றும் crate அடி மீ-வழங்கல் (re-exports).
- `src/error.rs`: `NetError` தோல்வி கிளைகள் (branches), `Result<T>` பெயர் அலிஸ் (alias) மற்றும் `std::io::Error`-க்கான மாற்றம்.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` மற்றும் அனைத்து முகவரி மூல உருவாக்குதல்களும் (implementations).
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` மற்றும் `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` மற்றும் `NetCore<D>`.
- `examples/net_base.rs`: முகவரி விவரலி, தாமத பூப்பர் தொகுப்பு மற்றும் பதிவறியாத்த சாக்கெட் முழுமையான விளக்கமும் (demonstration).

## பயன்பாட்டு எடுத்துகாட்டுகள்

மீதமுள்ள முழுமையான ஓடக்கூடிய எடுத்துகாட்டு `examples/net_base.rs`-க்கு இணைகிறது:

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

## வடிவமைப்பு பின்னணி

மேனிலை நூலகத்தின் (standard library) `ToSocketAddrs` உரையை பெயரஞ்சி விவரலிக்கு (domain resolution) கொண்டு যায়, ஒதுக்கல் (allocation) நடக்கலாம், தடுங்க (blocking) நடக்கலாம், மற்றும் எண் விவரலியை பெயர் விவரலியுடன் ஒரே பாதையில் இணைக்கிறது. `hio_net` எண் முகவரிகளை மட்டுமே ஏற்கிறது: உரை நேரடியாக `SocketAddr::parse`-க்கு கொடுக்கப்படுகிறது, பெயரஞ்சி சரம் மேல் அடுக்கில் உள்ள `hio_dns`-க்கு விடுபடுகிறது. `ToSockAddr` trait மூலம் உரை, `SocketAddr`, முகவரி-தொலைப்பு (port) குறுக்கு (tuples) மற்றும் அமைப்புகள் (arrays) போன்ற அனைத்து மூலங்களையும் ஒருங்கிணைக்கிறது; நெறிமுறை குறியீடு (protocol code) அழைப்பாளர் எந்த வகை தந்தார் என்பதை வேறுபடுத்த வேண்டியது இல்லை; `SingleAddrIter` ஒற்றை முடிவும் ஒரு வலசு (iterator) வடிவில் திருப்பப்படுவதை அனுமதிக்கிறது, box அல்லது `Vec` ஒதுக்கல் இல்லாமல்.

பூப்பர் தொகுப்பு தேர்வு இணைப்பு (connection) உண்மையில் மேலாண்மையான பெறுதலை (managed receiving) பயன்படுத்துகிறதா என்பதை மூலம் சார்ந்தது. சாதாரண சாக்கெட்டுகளை மட்டுமே அனுப்பு/பெறுகிற நிரல் இயக்கிக் தொகுப்பை (driver pool) தேவையில்லை; சிறந்த நெறிமுறை விவரலி மட்டுமே செய்வது பெரிய அரீனாக்களையும் (large arenas) தேவையில்லை. இரண்டு `OnceCell` உருவாக்க நேரத்தை முதல் கடன் (borrow) வரை தாமதிக்கிறது; `NetBufPool::new` தன் மீது ஹீப் ஒதுக்கல் (heap allocation) உருவாக்காது; `NetCore::new` பரபொருள் கைப்படியுக்கு (shared handle) ஒரு `Rc` மட்டுமே ஒதுக்குகிறது; `driver_pool`-ன் தோல்வி முடிவு ஸ்ளாட்-இல் எழுதப்படுவதில்லை, ஒரு க்ஷணிக தோல்வி தொகுப்பை நிரந்தரமாக பயன்படுத்த இயலாமல் ஆக்கும் தடுக்கிறது. இயக்கி தொகுப்பு பின்நிலை (backend) நிலையான அடைவு எண்ணிக்கையால் (fixed chunk count) ஒதுக்குகிறது; உள்ளூர் தொகுப்பு அளவு வகுப்புகளுக்கு (size classes) அரீனாக்களை (arenas) இணைக்கிறது; இரண்டின் பயன்பாடு வேறுபட்டிருப்பதால் ஒன்றுமே மற்றொன்றை அச்செரிக்காது (triggers).

அரீனா போக்கு (traffic) வெடிப்பு (burst) போது விரிவடைகிறது; வெடிப்பு முடிந்த பிறகும் காலி கட்டிகள் (free chunks) வரைவு (mapped) பக்கங்களை (pages) இன்னும் எடுத்து வைக்கின்றன. ஒவ்வொரு அணுக்கூறும் ஏற்கனவே இயக்கியின் மீட்பு டிக் (reclaim tick) கொண்டது; தொகுப்பு `ReclaimHook` ஆக பதிவு செய்யப்பட வேண்டியது மட்டுமே, தனக்கு கால அளவி (timer) அல்லது பின்நிலை ஸ்ரெட் (background thread) தேவையில்லை; ஒரு வினாடி அளவுரு (granularity) காலி நினைவாற்றலை (idle memory) மீட்க போதுமானது, மீட்பு தன் முன்பற்றாக (overhead) மாறாமல் இருக்கும். மீட்பு இயக்கியில் தொகுப்பில் இல்லை அமையும்: காலி அறிவீல் (idle detection) ஒரே மணி (clock source) கொண்டது, தொகுப்பு தன் மீது கால அளவி கொள்ள வேண்டியது இல்லை, அது எந்த செயலில் உள்ள வளையத்தில் (running loop) உள்ளது என்று உணரும் (assumes) தேவையும் இல்லை.

சாக்கெட் விளக்கியை (descriptor) ஒரு முறை மட்டுமே பதிவு செய்யலாம்; `Unbound` உபயோகிக்கும் (consuming) `adopt` மூலம் இந்த கட்டுப்பாட்டை வகை அமைப்பில் (type system) எழுதுகிறது: கைப்பிடி மதிப்பளில் (by value) அனுப்பப்படுகிறது, ஏற்றுதல் (adoption) பிறகும் முந்தைய மதிப்பு மேலும் இல்லை. தொகுப்பு நிலை ஒற்றை அணுக்கூறுக்கு (single-core) சொந்தமானது; `NetBufPool`-ன் `!Send + !Sync` ஸ்ரெட்-கடந்த பரபொருள் (sharing) கட்டமைப்பு பிழையாக (compile error) மாற்றுகிறது; அணுக்கூறுகளுக்கு இடையே `Unbound` மட்டுமே நகர்த்தப்படுகிறது, அதன் கொண்டுள்ள உரை (raw) கைப்பிடி `Send`-இல். இதனால் அணு எண்கள் (atomic counters) அல்லது பூண்டுகள் (locks) தேவையில்லை; சரியானது (correctness) உரிமை (ownership) மூலமே, ஒத்திசைவு (synchronization) அமைப்புகள் மூலமல்ல, உத்தியோகம் (guaranteed).
