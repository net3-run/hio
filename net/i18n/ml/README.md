[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio നെറ്റ്‌വർക്ക് സ്റ്റാക്കിന്റെ പൊതുവായ അടിത്തറ. ഓരോ ട്രാൻസ്പോർട്ട് ബാക്കെൻഡും പങ്കിടുന്ന ഭാഗങ്ങൾ ഒരേ ലെയറിൽ ഇത് ക്രമീകരിക്കുന്നു: വിലാസ ലിറ്ററലുകളുടെ ഇൻ-പ്ലേസ് പാർസിംഗ്, കോറിനനുസരിച്ച് ലേസി ആയി സൃഷ്ടിക്കുന്ന ബഫർ പൂളുകൾ, സോക്കറ്റ് ഓപ്ഷൻ ബിൽഡർ, ഏതെങ്കിലും കോർ ഇതുവരെ ഏറ്റെടുക്കാത്ത ലീനിയർ സോക്കറ്റ് ഹാൻഡിലുകൾ എന്നിവ.

ഇന്റർഫേസ് ഒറ്റ കോർ ഇവന്റ് ലൂപ്പിനെ ചുറ്റിപ്പറ്റിയാണ് രൂപകൽപ്പന ചെയ്തിരിക്കുന്നത്. `NetCore<D>` ഒരു ഡ്രൈവറും ഒരു ബഫർ പൂളും സൂക്ഷിക്കുന്നു, `Unbound<D>` ക്രമീകരിച്ചെങ്കിലും രജിസ്റ്റർ ചെയ്യാത്ത സോക്കറ്റിനെ പ്രതിനിധീകരിക്കുന്നു, `ToSockAddr` ഡൊമെയ്ൻ അന്വേഷണമില്ലാതെ അക്കമുള്ള വിലാസങ്ങൾ മാത്രം പാർസ് ചെയ്യുന്നു.

## പ്രധാന സവിശേഷതകൾ

- അലോക്കേഷൻ രഹിത വിലാസ പാർസിംഗ്: `ToSockAddr`-ലെ `to_sock_addr`, `first_sock_addr` എന്നിവ ഡൊമെയ്ൻ നാമ പരിഹാരമില്ലാതെ വാചകത്തെ ഇൻ-പ്ലേസ് ആയി `SocketAddr`- ആയി പാർസ് ചെയ്യുന്നു. `SingleAddrIter` ഫലം സ്റ്റാക്കിലെ `Option<SocketAddr>`-ൽ സൂക്ഷിക്കുന്നു, `size_hint`, `count`, `ExactSizeIterator::len` എന്നിവയെല്ലാം ഈ ഒരേ ഫീൽഡിൽ നിന്നാണ് കണക്കാക്കുന്നത്. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]`, `&T` എന്നിവയ്ക്കായി നടപ്പിലാക്കിയിട്ടുണ്ട്; വാചകം അസാധുവാണെങ്കിൽ `NetError::InvalidAddr` തിരികെ നൽകുന്നു, ഉറവിടം ശൂന്യമാണെങ്കിൽ `NetError::EmptyAddr` തിരികെ നൽകുന്നു.
- ലേസി ബഫർ പൂൾ: `NetBufPool<D>` ഡ്രൈവർ മാനേജ്ഡ് പൂളും ലോക്കൽ അറീന പൂളും സൂക്ഷിക്കാൻ രണ്ട് `OnceCell` ഉപയോഗിക്കുന്നു. `NetBufPool::new`, `NetCore::new` എന്നിവ ശൂന്യമായ സ്ലോട്ടുകൾ മാത്രം സൃഷ്ടിക്കുന്നു, ബഫറുകളൊന്നും അലോക്കേറ്റ് ചെയ്യുന്നില്ല; `driver_pool` ആദ്യമായി വിളിക്കുമ്പോൾ മാത്രം `NetDriver::buf_pool_new`-യോട് അഭ്യർത്ഥിക്കുന്നു, പരാജയം കാഷ് ചെയ്യുന്നില്ല, അടുത്ത വിളിയിൽ വീണ്ടും ശ്രമിക്കുന്നു; `local_pool` ആദ്യമായി വിളിക്കുമ്പോൾ മാത്രം `BufPool::with_cfg` ഉപയോഗിച്ച് പൂൾ സൃഷ്ടിക്കുന്നു. `alloc(size)` `size` ഉൾക്കൊള്ളാൻ കഴിയുന്ന ഏറ്റവും ചെറിയ `SizeClass` തിരഞ്ഞെടുക്കുന്നു, `alloc_class(class)` നിർദ്ദിഷ്ട സൈസ് ക്ലാസ് നേരിട്ട് എടുക്കുന്നു.
- 1 Hz റീക്ലെയിം ഹുക്ക്: ലോക്കൽ പൂൾ സൃഷ്ടിക്കുന്ന സമയത്ത് `hio_exec::CoreContext`-ലേക്ക് പ്രവേശിച്ചിട്ടുണ്ടെങ്കിൽ, `hio_exec::try_register_reclaim` വഴി അതിനെ `ReclaimHook` ആയി രജിസ്റ്റർ ചെയ്യുന്നു, തുടർന്ന് എക്സിക്യൂട്ടറുടെ ഓരോ സെക്കൻഡിലുമുള്ള റീക്ലെയിം ടിക്ക് `on_reclaim` വിളിച്ച് അറിയാത്ത അറീനകൾ സ്വതന്ത്രമാക്കുന്നു. `is_reclaim_registered` രജിസ്ട്രേഷൻ ഫലം അറിയിക്കുന്നു; കോൺടെക്സ്റ്റിലേക്ക് പ്രവേശിച്ചിട്ടില്ലെങ്കിൽ പൂൾ രജിസ്റ്റർ ചെയ്യാതെ തുടരുന്നു, ലൂപ്പ് ആരംഭിക്കുന്നതിന് മുമ്പ് പൂൾ സൃഷ്ടിക്കാം. പൂൾ നിലവിലുണ്ടെങ്കിൽ `trim_idle_rss(now_ns)` അതേ റീക്ലെയിം പ്രക്രിയ സ്വയം കൈകൊണ്ട് പ്രവർത്തിപ്പിക്കുന്നു, സൃഷ്ടിക്കാത്ത പൂൾ ഇതിനാൽ സൃഷ്ടിക്കപ്പെടുന്നില്ല; `NetBufPool` നശിക്കുമ്പോൾ ഹുക്ക് അൺറജിസ്റ്റർ ചെയ്യുന്നു.
- ലീനിയർ അൺബൗണ്ട് ഹാൻഡിൽ: `Unbound<D>` `NetDriver::UnboundSock`-നെ പൊതിയുന്നു, `Domain`, `SockType` എന്നിവ സൂക്ഷിക്കുന്നു, ത്രെഡുകൾക്കിടയിൽ മൂല്യമായി മാറ്റാം. `adopt` ഹാൻഡിൽ ഉപഭോഗം ചെയ്ത് ടാർഗറ്റ് കോറിൽ `NetDriver::sock_adopt` വിളിക്കുന്നു, അതിനാൽ ഒരേ ഡിസ്ക്രിപ്റ്റർ രണ്ടുതവണ രജിസ്റ്റർ ചെയ്യാൻ കഴിയില്ല. `SockOpt` `SockCfg`-യുടെ പകർപ്പാവുന്ന ബിൽഡറാണ്, `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size`, `with_v6_only` എന്നിവ നൽകുന്നു. `NetCore<D>` ഡ്രൈവറും പൂളും പങ്കിടാൻ രണ്ട് `Rc` ഉപയോഗിക്കുന്നു, `clone` റഫറൻസ് എണ്ണം മാത്രം വർധിപ്പിക്കുന്നു.
- കുറഞ്ഞ കപ്പ്‌ളിംഗും ത്രെഡ് സിൻക്രണൈസേഷനില്ലാത്തതും: `thiserror` ഒഴികെ ഈ ക്രേയ്റ്റ് `hio_trait`, `hio_buf`, `hio_exec` എന്നിവയെ മാത്രം ആശ്രയിക്കുന്നു, `hio_sync`, `hio_dns` അല്ലെങ്കിൽ പ്രോട്ടോകോൾ ക്രേയ്റ്റുകളെ ആശ്രയിക്കുന്നില്ല. `NetBufPool` `PhantomData<*mut ()>` ഉപയോഗിച്ച് `!Send + !Sync` നിലനിർത്തുന്നു, `NetCore<D>` അതിലെ `Rc<NetBufPool<D>>` വഴി അതേ നിയന്ത്രണം പിന്തുടരുന്നു; ത്രെഡുകൾക്കിടയിൽ `Unbound<D>`-യുടെ ഉടമസ്ഥത മാത്രം മാറ്റുന്നു. പൂളിലെ സ്റ്റേറ്റ് `Rc`, `Cell`, `RefCell` എന്നിവ ഉപയോഗിച്ച് ക്രമീകരിച്ചിരിക്കുന്നു, ആറ്റോമിക് ഇൻസ്ട്രക്ഷനുകളോ ലോക്കുകളോ ഇല്ല.

## മൊഡ്യൂൾ ഘടന

- `src/lib.rs`: മൊഡ്യൂൾ പ്രഖ്യാപനങ്ങൾ, ക്രേയ്റ്റ് ലെവൽ ഡോക്യുമെന്റേഷൻ, ആഗോള lint നിയന്ത്രണങ്ങൾ, ക്രേയ്റ്റ് റൂട്ട് റീഎക്സ്പോർട്ടുകൾ.
- `src/error.rs`: `NetError`-യുടെ പരാജയ വകഭേദങ്ങൾ, `Result<T>` അപരനാമം, `std::io::Error`-ലേക്കുള്ള പരിവർത്തനം.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter`, എല്ലാ വിലാസ ഉറവിട നടപ്പിലാക്കലുകളും.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP`, `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>`, `NetCore<D>`.
- `examples/net_base.rs`: വിലാസ പാർസിംഗ്, ലേസി ബഫർ പൂൾ, അൺബൗണ്ട് സോക്കറ്റ് എന്നിവയുടെ സമ്പൂർണ്ണ പ്രദർശനം.

## ഉപയോഗ ഉദാഹരണം

താഴെയുള്ള പൂർണ്ണമായും പ്രവർത്തിപ്പിക്കാവുന്ന ഉദാഹരണം `examples/net_base.rs`-ന് അനുഗുണമായുള്ളതാണ്:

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

## രൂപകൽപ്പനാ പശ്ചാത്തലം

സ്റ്റാൻഡേർഡ് ലൈബ്രറിയിലെ `ToSocketAddrs` വാചകം ഡൊമെയ്ൻ നാമ പരിഹാരത്തിന് കൈമാറുന്നു, അലോക്കേറ്റ് ചെയ്യാനും ബ്ലോക്ക് ചെയ്യാനും സാധ്യതയുണ്ട്, കൂടാതെ സംഖ്യാത്മക പാർസിംഗും നാമ പരിഹാരവും ഒരേ പാതയിൽ ബന്ധിപ്പിക്കുന്നു. `hio_net` സംഖ്യാത്മക വിലാസങ്ങൾ മാത്രം കൈകാര്യം ചെയ്യുന്നു: വാചകം നേരിട്ട് `SocketAddr::parse`-ന് കൈമാറുന്നു, ഡൊമെയ്ൻ സ്ട്രിംഗുകൾ മുകളിലുള്ള `hio_dns`-ന് വിട്ടുനൽകുന്നു. `ToSockAddr` ഒരു trait ഉപയോഗിച്ച് വാചകം, `SocketAddr`, വിലാസ-പോർട്ട് ടപ്പിളുകൾ, അറേകൾ തുടങ്ങിയ ഉറവിടങ്ങളെ ഏകീകരിക്കുന്നു, കോളർ നൽകുന്നത് ഏതുതരമാണെന്ന് പ്രോട്ടോകോൾ കോഡ് വേർതിരിക്കേണ്ടതില്ല; `SingleAddrIter` ബോക്സിംഗോ `Vec` അലോക്കേറ്റ് ചെയ്യുകയോ ചെയ്യാതെ ഒറ്റ ഫലത്തെ ഇറ്ററേറ്റർ രൂപത്തിൽ തിരികെ നൽകാൻ സഹായിക്കുന്നു.

ബഫർ പൂളിന്റെ തിരഞ്ഞെടുപ്പ്, കണക്ഷൻ യഥാർത്ഥത്തിൽ മാനേജ്ഡ് റിസീവ് ഉപയോഗിക്കുന്നോ എന്നതിനെ ആശ്രയിക്കുന്നു. സാധാരണ സോക്കറ്റുകൾ മാത്രം അയയ്ക്കുകയും സ്വീകരിക്കുകയും ചെയ്യുന്ന പ്രോഗ്രാമുകൾക്ക് ഡ്രൈവർ പൂൾ ആവശ്യമില്ല, ചെറിയ അളവിൽ പ്രോട്ടോകോൾ പാർസിംഗ് മാത്രം ചെയ്യുന്ന പ്രോഗ്രാമുകൾക്ക് വലിയ അറീന ബ്ലോക്കുകളും ആവശ്യമില്ല. രണ്ട് `OnceCell`-ുകളും സൃഷ്ടിക്കുന്ന സമയം ആദ്യത്തെ ബോറോ വരെ നീട്ടിവയ്ക്കുന്നു, `NetBufPool::new` തന്നെ ഹീപ്പ് അലോക്കേഷൻ ഉണ്ടാക്കുന്നില്ല, `NetCore::new` പങ്കിട്ട ഹാൻഡിലിനായി ഒരു `Rc` മാത്രം അലോക്കേറ്റ് ചെയ്യുന്നു; `driver_pool`-യുടെ പരാജയഫലം സ്ലോട്ടിൽ എഴുതുന്നില്ല, അതിനാൽ ഒരു താത്കാലിക പിശക് പൂളിനെ ശാശ്വതമായി ലഭ്യമല്ലാതാക്കുന്നില്ല. ഡ്രൈവർ പൂൾ ബാക്കെൻഡ് നിശ്ചിത എണ്ണം ബ്ലോക്കുകളായി അലോക്കേറ്റ് ചെയ്യുന്നു, ലോക്കൽ പൂൾ സൈസ് ക്ലാസുകൾ അനുസരിച്ച് അറീനകളെ മാപ്പ് ചെയ്യുന്നു, രണ്ടിന്റെയും ഉപയോഗം വ്യത്യസ്തമാണ്, അതിനാൽ ഒന്ന് മറ്റൊന്നിനെ പ്രവർത്തനക്ഷമമാക്കുന്നില്ല.

ട്രാഫിക് പെട്ടെന്ന് കൂടുമ്പോൾ അറീന വികസിക്കും, ആ വർധന അവസാനിച്ച ശേഷവും അറിയാത്ത ബ്ലോക്കുകൾ മാപ്പ് ചെയ്ത പേജുകൾ തുടർന്നും കൈവശം വയ്ക്കും. ഓരോ കോറിലും എക്സിക്യൂട്ടറുടെ റീക്ലെയിം ടിക്ക് നിലവിലുണ്ട്, പൂൾ `ReclaimHook` ആയി രജിസ്റ്റർ ചെയ്താൽ മതി, സ്വന്തം ടൈമറോ പശ്ചാത്തല ത്രെഡോ ആവശ്യമില്ല; ഒരു സെക്കൻഡിന്റെ ഗ്രാനുലാരിറ്റി അറിയാത്ത മെമ്മറി വീണ്ടെടുക്കാൻ മതിയാകും, റീക്ലെയിം തന്നെ ഭാരമാകുന്നതും ഒഴിവാക്കും. റീക്ലെയിം ഘടിപ്പിച്ചിരിക്കുന്നത് എക്സിക്യൂട്ടറിലാണ്, പൂളിലല്ല: അറിയാത്ത നില നിർണ്ണയിക്കുന്നതിന് ഏകീകൃത ക്ലോക്ക് ഉറവിടം ലഭിക്കുന്നു, പൂൾ സ്വന്തമായി ടൈമർ സൂക്ഷിക്കേണ്ടതില്ല, താൻ പ്രവർത്തിക്കുന്ന ഒരു ലൂപ്പിലാണെന്ന് അനുമാനിക്കേണ്ടതുമില്ല.

ഒരു സോക്കറ്റ് ഡിസ്ക്രിപ്റ്റർ ഒരുതവണ മാത്രമേ രജിസ്റ്റർ ചെയ്യാൻ കഴിയൂ, `Unbound` ഉപഭോഗം ചെയ്യുന്ന `adopt` ഉപയോഗിച്ച് ഈ നിയന്ത്രണം ടൈപ്പ് സിസ്റ്റത്തിൽ ഉൾപ്പെടുത്തുന്നു: ഹാൻഡിൽ മൂല്യമായി കൈമാറുന്നു, ഏറ്റെടുത്ത ശേഷം പഴയ മൂല്യം നിലവിലില്ല. പൂൾ സ്റ്റേറ്റ് ഒരു കോറിന് മാത്രം സ്വന്തമാണ്, `NetBufPool`-ന്റെ `!Send + !Sync` ത്രെഡുകൾക്കിടയിലെ പങ്കിടലിനെ കompൈൽ പിശകാക്കി മാറ്റുന്നു; കോറുകൾക്കിടയിൽ `Unbound` മാത്രം മാറ്റുന്നു, അതിൽ ഉള്ള റോ ഹാൻഡിൽ `Send` ആണ്. ഇതിനാൽ ആറ്റോമിക് കൗണ്ടറുകളോ ലോക്കുകളോ ആവശ്യമില്ല, ശരിതനം ഉടമസ്ഥതയാൽ ഉറപ്പാക്കുന്നു, സിൻക്രണൈസേഷൻ പ്രിമിറ്റീവുകളാലല്ല.
