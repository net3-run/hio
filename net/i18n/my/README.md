[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio network stack ၏ နှိုင်းယှဉ် အခြေခံ။ ၎င်းသည် transport backend များ ပုံပေါင်းသုံးစွဲနေသော အပိုင်းများကို တစ်ကြိမ်တည်းတွင်ထားရှိသည် - address literal များ၏ in-place parsing၊ core အလိုက် lazy ဖွင့်တင်သော buffer pool များ၊ socket option builder များနှင့် core များအနည်တစ်ခုမှ မadopt သေးသော linear socket handle များ။

API သည် core တစ်ခုတည်းသော event loop ပတ်၍ သွင်္ကျိထားသည်။ `NetCore<D>` သည် driver တစ်ခုနှင့် buffer pool တစ်ခုကို ချိတ်ဆက်ထားပြီး၊ `Unbound<D>` သည် မိတ်ဆက်ပြီးသော် registration မပြုလုပ်သေးသော socket ကို ကိုယ်စားပြုကာ၊ `ToSockAddr` သည် numeric address များကိုသာ parsing လုပ်ပြီး domain မှာရန် မလုပ်ပါ။

## အဓိက အရည်အချင်း

- သုတ်မကန် address parsing - `ToSockAddr` ၏ `to_sock_addr` နှင့် `first_sock_addr` သည် text ကို in-place ဖြင့် `SocketAddr` အဖြစ် parse လုပ်ပြီး domain မှာရန် မလုပ်ပါ။ `SingleAddrIter` သည် ရလဒ်ကို stack ပေါ်ရှိ `Option<SocketAddr>` တွင် သိမ်းဆည်းထားပြီး၊ `size_hint`၊ `count` နှင့် `ExactSizeIterator::len` များသည် ဤ field တစ်ခုတည်းမှ ဆက်ဆံသည်။ `str`၊ `String`၊ `SocketAddr`၊ `SocketAddrV4`၊ `SocketAddrV6`၊ `(IpAddr, u16)`၊ `(Ipv4Addr, u16)`၊ `(Ipv6Addr, u16)`၊ `([u8; 4], u16)`၊ `([u8; 16], u16)`၊ `(&str, u16)`၊ `(String, u16)`၊ `[SocketAddr; N]` နှင့် `&T` တွင် implement ပြီးပါသည်။ text မှားယွင်းပါက `NetError::InvalidAddr` ပြန်အမ်းပြီး၊ မစ်ဆင်း မရှိပါက `NetError::EmptyAddr` ပြန်အမ်းသည်။
- Lazy buffer pool - `NetBufPool<D>` သည် `OnceCell` နှစ်ခုဖြင့် driver managed pool နှင့် local arena pool ကို အသီးသီး သိမ်းဆည်းထားသည်။ `NetBufPool::new` နှင့် `NetCore::new` သည် အခန်းလေးကွာသာ ဖွင့်တင်ပြီး buffer မှ allocation မလုပ်ပါ။ `driver_pool` သည် ပထမဆုံး invocation တွင်သာ `NetDriver::buf_pool_new` မှ ချိတ်ဆက်ပြီး၊ မအောင်မြင်ပါက cache မသိမ်းဘဲ ถောက် invocation တွင် ထောက်ကြိုးရှာသည်။ `local_pool` သည် ပထမဆုံး invocation တွင်သာ `BufPool::with_cfg` ဖြင့် pool ကို ဖွင့်တင်သည်။ `alloc(size)` သည် `size` ကို ဖြစ်နိုင်အောင် အသေးဆုံး `SizeClass` ကို မြှောက်ပြီး၊ `alloc_class(class)` သည် ချိတ်ဆက်ထားသော size class ကို တိုက်ရိုက်ယူသည်။
- 1 Hz reclaim hook - local pool ကို ဖွင့်တင်သည့်အခါ `hio_exec::CoreContext` တွင် ရောက်ရှိနေပါက `hio_exec::try_register_reclaim` ဖြင့် `ReclaimHook` အဖြစ် မိတ်ဆက်ပြီး၊ executor ၏ ကြိမ်နှုန်း reclaim tick သည် ထိုနောက် `on_reclaim` ကို invoke လုပ်၍ idle arena ကို လွတ်ပေးသည်။ `is_reclaim_registered` သည် registration ရလဒ်ကို အမာတိုင်ပါ။ context တွင် မရောက်သေးပါက pool သည် မိတ်ဆက်ထားခြင်း မရှိဘဲ ကျန်နေပြီး၊ launch loop မတိုင်မီ ပထမ pool ကို ဖွင့်တင်နိုင်သည်။ `trim_idle_rss(now_ns)` သည် pool ရှိနေချိန်တွင် reclaim process ကို တိုက်ရိုက် ချိတ်ဆက်ပြီး၊ မဖွင့်တင်သေးသော pool မည်သည့်အခါမှ မဖွင့်တင်ပါ။ `NetBufPool` ကို drop သောအခါ hook ကို unregister လုပ်သည်။
- Linear unbound handle - `Unbound<D>` သည် `NetDriver::UnboundSock` ကို wrap လုပ်ထားပြီး `Domain` နှင့် `SockType` ကို သိမ်းဆည်းကာ thread ကျော် value အဖြစ် move လုပ်သည်။ `adopt` သည် handle ကို consume လုပ်ပြီး target core တွင် `NetDriver::sock_adopt` ကို invoke လုပ်ကာ၊ အဲဒီ descriptor ကို registration နှစ်ကြိမ် မလုပ်နိုင်ပါ။ `SockOpt` သည် `SockCfg` ၏ copyable builder ဖြစ်ပြီး `with_reuse_addr`、`with_reuse_port`、`with_reuse_addr_port`、`with_nodelay`、`with_snd_buf`、`with_rcv_buf`、`with_buf_size` နင့် `with_v6_only` များကို ပေးသည်။ `NetCore<D>` သည် `Rc` နှစ်ခုဖြင့် driver နှင့် pool ကို မျှဝေပြီး၊ `clone` သည် reference count တိုးသက်တိုးသာသည်။
- Low coupling နှင့် thread synchronization မရှိခြင်း - crate သည် `thiserror` အပိုမရှိ `hio_trait`၊ `hio_buf` နှင့် `hio_exec` ကိုသာ မှီခိုပြီး၊ `hio_sync`၊ `hio_dns` သို့မဟုတ် protocol crate များ မှီခိုခြင်းမရှိ။ `NetBufPool` သည် `PhantomData<*mut ()>` ဖြင့် `!Send + !Sync` ကို ထောက်ပံ့ကာ၊ `NetCore<D>` သည် အတွင်းရှိ `Rc<NetBufPool<D>>` ကြားမှ ထို constraint ကို ဆက်ခံသည်။ Thread ကျော်တွင် `Unbound<D>` ၏ ownership ကိုသာ move လုပ်သည်။ Pool အတွင်း state များကို `Rc`၊ `Cell` နှင့် `RefCell` ဖြင့် စီမံထားပြီး၊ atomic ညွှန်ပြမှုများနှင့် lock မရှိပါ။

## Module တည်ဆောက်ပုံ

- `src/lib.rs` - module ကြေငြာချက်များ၊ crate ဖြန့်သော documentation၊ global lint constraint များနှင့် crate root မှ ပြန်ဖြန့်သွင်းမှု။
- `src/error.rs` - `NetError` ၏ မအောင်မြင် branches၊ `Result<T>` alias နှင့် `std::io::Error` သို့ conversion။
- `src/addr.rs` - `ToSockAddr`၊ `SingleAddrIter` နှင့် address မစ်ဆင်း များအားလုံး၏ implementation များ။
- `src/pool.rs` - `NetBufPool`၊ `NetBufPoolCfg`၊ `DEFAULT_DRIVER_BUF_CAP` နှင့် `DEFAULT_DRIVER_BUF_LEN`။
- `src/sock.rs` - `SockOpt`၊ `Unbound<D>` နှင့် `NetCore<D>`။
- `examples/net_base.rs` - address parsing၊ lazy buffer pool နှင့် unbound socket ၏ တစ်ပြည့်အစွာ demo။

## သုံးစွဲမှု ဥပမာ

အောက်ပါ တစ်ပြည့်အစွာ execute လုပ်နိုင်သော ဥပမာသည် `examples/net_base.rs` နှင့် ကိုက်ညီသည် -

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

## Design အခြေခံ

Standard library ၏ `ToSocketAddrs` သည် text ကို domain မှာရန် သို့ လွှဲပြောင်းပြီး၊ allocation ဖြစ်နိုင်၊ block ဖြစ်နိုင်၊ numeric parsing နှင့် name parsing ကို တစ်ကြောင်းတည်းတွင် ချိတ်ဆက်ထားသည်။ `hio_net` သည် numeric address များကိုသာ တာဝန်ယူသည် - text ကို in-place ဖြင့် `SocketAddr::parse` သို့ လွှဲပြီး၊ domain string များကို အပေါ် layer ၏ `hio_dns` သို့ ကျန်ရစ်သည်။ `ToSockAddr` သည် trait ဖြင့် text၊ `SocketAddr`၊ address နှင့် port tuple များနှင့် array များစသည် မစ်ဆင်းများကို တစ်သက်တည်းပြုပြီး၊ protocol code သည် caller က ဘယ်မျိုးပေးသည်ကို ခွဲခြားစရာမလိုတော့ပါ။ `SingleAddrIter` သည် ရလဒ်တစ်ခုတည်းကို iterator ပုံစံဖြင့် ပြန်အမ်းနိုင်စေပြီး၊ boxing သို့မဟုတ် `Vec` allocation မလုပ်ရ။

Buffer pool ရွေးချယ်မှုသည် connection သည် managed receive ကို တကယ်သုံးမလား မသုံးဘဲ ပေါ်မူတည်သည်။ သာမန် socket များသာ send/receive လုပ်သော program များအတွက် driver pool မလိုအပ်ဘဲ၊ protocol အနည်းငယ်သာ parse လုပ်သော program များအတွက် ထက်မံသော arena လည်း မလိုအပ်ပါ။ `OnceCell` နှစ်ခုသည် ဖွင့်တင်ချိန်ကို ပထမဆုံး borrow သို့ မြှောက်ထားပြီး၊ `NetBufPool::new` ကိုယ်တိုင်တွင် heap allocation မဖြစ်ဘဲ၊ `NetCore::new` သည် shared handle အတွက် `Rc` တစ်ခုတည်းသာ allocation လုပ်သည်။ `driver_pool` ၏ မအောင်မြင်ရလဒ်ကို slot တွင် မသိမ်းဘဲ၊ transient error တစ်ကြိမ်ကြောင့် pool ကို စွဲခံနေရခြင်း မဖြစ်အောင် သဘောတရားထားသည်။ Driver pool သည် backend မှ fixed block count အလိုက် allocation လုပ်ပြီး၊ local pool သည် size class အလိုက် arena ကို mapping လုပ်ကာ၊ ၎င်းတို့၏ ရည်ရွယ်ချက် မတူညီသဖြင့် တစ်ခုကို ဘယ်တစ်ခုမှ မတဆုပ်ပါ။

Arena သည် traffic burst အခါတွင် ပြန့်ထွက်ပြီး၊ burst ပြီးနောက် idle block များသည် mapping page များကို နောက်ထပ်ပိတ်ဆို့ထားသည်။ Core တစ်ခုတိုင်းတွင် executor ၏ reclaim tick များ ရှိပြီး၊ pool သည် `ReclaimHook` အဖြစ် မိတ်ဆက်ရုံသာ လိုအပ်ဘဲ၊ ကိုယ်ပိုင် timer သို့မဟုတ် background thread မလိုအပ်။ စက္ကန့်တစ်ခု၏ granularity သည် idle memory ကို reclaim လုပ်ရန် အပေါ်လွတ်ပြီး၊ reclaim ကိုယ်တိုင်ကို ဖိအားကြီးမားစေခြင်း မဖြစ်ပါ။ Reclaim သည် pool မဟုတ်ဘဲ executor တွင် ချိတ်ဆက်ထားသည် - idle သတ်မှတ်မှုတွင် unified clock source ရှိပြီး၊ pool ကိုယ်တိုင်တွင် timer မသိမ်းဘဲ၊ ထင်ရှားသော loop တစ်ခုထဲတွင် ရှိနေသည်ဟု ယူဆရန် မလိုပါ။

Socket descriptor သည် registration တစ်ကြိမ်တည်းသာ လုပ်နိုင်ပြီး၊ `Unbound` သည် consumption-based `adopt` ဖြင့် ဤ constraint ကို type system တွင် ထည့်သွင်းထားသည် - handle ကို value အဖြင့် move လုပ်ပြီး၊ adopt ပြီးနောက် မူရင်း value သည် ပျောက်ကွယ်သည်။ Pool state သည် core တစ်ခုတည်းအတွက် ရှိပြီး၊ `NetBufPool` ၏ `!Send + !Sync` သည် thread ကျော် sharing ကို compile error အဖြစ် ပြောင်းလဲပေးသည်။ Cross-core တွင် `Unbound` ကိုသာ move လုပ်ပြီး၊ ၎င်းတွင် သိမ်းဆည်းထားသော raw handle သည် `Send` ဖြစ်သည်။ ထို့ကြောင့် atomic counter သို့မဟုတ် lock မလိုအပ်ဘဲ၊ တိတိကျကျဖြစ်မှုကို ownership ဖြင့် ချိန်ညှိသည်၊ synchronization primitive မဟုတ်ပါ။
