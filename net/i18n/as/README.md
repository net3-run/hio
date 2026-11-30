[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio নেটৱক ষ্টেকৰ সাধাৰণ ভিত্তি। ই প্ৰতিটো ট্ৰেন্সফাৰ ব্যাকএণ্ডেৰে সমানভাৱে ব্যৱহাৰ কৰা অংশ একেই তলত ৰাখে: ঽাড্ৰেছ লিটাৰেলৰ ইন-প্লেচ পাৰ্চিং, কেৰ্নেল-অনুসৰী লেজী বাফাৰ পুুল, সকেট অপচ্যন বিল্ডাৰ, আৰু যিকোনো কেৰ্নেলেই গ্ৰহণ নকৰা লিনিয়াৰ সকেট হেণ্ডল।

ইণ্টাৰফেছবোৰ সিংকেল-কেৰ্নেল ইভেণ্ট লুপৰ চাৰিওদুৱেৰে ডিজাইন কৰা হৈছে। `NetCore<D>`-এ এটা ড্ৰাইভাৰ আৰু এটা বাফাৰ পুুল ৰাখে, `Unbound<D>`-এ কনফিগাৰ কৰা কিন্তু ৰেজিছ্টাৰ নকৰা সকেট বুজায়, `ToSockAddr`-এ কেৱল সংখ্যাগত ঽাড্ৰেছ পাৰ্চ কৰে, ডমেইন নামৰ জৰীপ নকৰে।

## মূল বৈশিষ্ট্য

- শূন্য-অলাকেচন ঽাড্ৰেছ পাৰ্চিং: `ToSockAddr`-ৰ `to_sock_addr` আৰু `first_sock_addr` টেক্স্টক ইন-প্লেচ `SocketAddr` হিচাপে পাৰ্চ কৰে, ডমেইন ৰিজেল'উচন নকৰে। `SingleAddrIter`-এ ফলাফলটো ষ্টেক-ৰত `Option<SocketAddr>`-ত ৰাখে, `size_hint`, `count` আৰু `ExactSizeIterator::len` তিনিওটা একেই ক্ষেত্ৰৰ পৰা নিৰ্ণিত হয়। ইতিমধ্যে `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` আৰু `&T` বাস্তৱীকৰণ কৰা হৈছে; অবৈধ টেক্স্টৰ বাবে `NetError::InvalidAddr` আৰু শূন্য উৎসৰ বাবে `NetError::EmptyAddr` পুনৰ্গত কৰা হয়।
- লেজী বাফাৰ পুুল: `NetBufPool<D>`-এ দুটা `OnceCell` ব্যৱহাৰ কৰি ড্ৰাইভাৰ-মেনেজড পুুল আৰু ল'কেল এৰিনা পুুল পৃথকে ৰাখে। `NetBufPool::new` আৰু `NetCore::new` কেৱল খালী ছ্লট সৃষ্টি কৰে, বাফাৰ অলাকেচন নকৰে; `driver_pool` প্ৰথম কলতহে `NetDriver::buf_pool_new`-ৰ পৰা পোৱা পৰিষ্পৰ্শ কৰে, বিফল হ'লে কেশ নকৰে, পৰৱৰ্তী কলত পুনৰ প্ৰচেষ্টা কৰে; `local_pool` প্ৰথম কলতহে `BufPool::with_cfg`-ৰে পুুল সৃষ্টি কৰে। `alloc(size)`-এ `size` ধৰিব পৰা সৰ্বনিম্ন `SizeClass` বাছি লয়, `alloc_class(class)`-এ প্ৰত্যক্ষকৈ নিৰ্দিষ্ট সাইজ-ক্লাছ লয়।
- 1 Hz ৰিকলেইম হুক: ল'কেল পুুল সৃষ্টিৰ সময়ত যদি `hio_exec::CoreContext`-ত প্ৰৱেশ কৰা হৈ থাকে, তেন্তে `hio_exec::try_register_reclaim`-ৰ মাধ্যমেৰে `ReclaimHook` হিচাপে ৰেজিছ্টাৰ কৰা হয়, এক্সিক'উটেৰৰ প্ৰতি-ছেকেণ্ড ৰিকলেইম টিক-এ পিছত `on_reclaim` কল কৰি স্বচ্ছ এৰিনা মুক্ত কৰে। `is_reclaim_registered`-এ ৰেজিছ্ট্ৰেশ্যনৰ ফলাফল প্ৰকাশ কৰে; কনটেক্সটত প্ৰৱেশ নকৰা হ'লে পুুল আন-ৰেজিছ্টাৰড আৰু আৰম্ভণিৰ লুপৰ আগতে পুুল সৃষ্টি কৰা যাব পাৰি। `trim_idle_rss(now_ns)`-এ পুুল থাকিলে একে ৰিকলেইম প্ৰক্ৰিয়া হাতৰে ট্ৰিগাৰ কৰে, সৃষ্টি নকৰা পুুল এইয়াৰ বাবে সৃষ্টি নহয়; `NetBufPool` ডিষ্ট্ৰাক্টৰত হুক আন-ৰেজিছ্টাৰ কৰা হয়।
- লিনিয়াৰ আনবাউণ্ড হেণ্ডল: `Unbound<D>`-এ `NetDriver::UnboundSock` ৱ্ৰাপ কৰে, `Domain` আৰু `SockType` ৰাখে, ভেলু-বাই-ভেলুৰে থ্ৰেড-পাৰী মুৱানি যায়। `adopt`-এ হেণ্ডল কনচিউম কৰে আৰু লক্ষ্য কেৰ্নেলত `NetDriver::sock_adopt` কল কৰে, একেই ডেস্ক্ৰিপ্টৰে দুবাৰ ৰেজিছ্টাৰ কৰিব নোৱাৰাক চাব পাৰি। `SockOpt` হ'ল `SockCfg`-ৰ কোপিয়েবল বিল্ডাৰ, যি `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` আৰু `with_v6_only` প্ৰদান কৰে। `NetCore<D>`-এ দুটা `Rc`-ৰে ড্ৰাইভাৰ আৰু পুুল শেয়াৰ কৰে, `clone`-এ কেৱল ৰিফাৰেন্স কাউণ্ট বাঢ়ায়।
- কম কাপলিং আৰু থ্ৰেড-সিংক্ৰোনাইজেশন নাই: ক্ৰেটটো `thiserror`-ৰ পিছত কেৱল `hio_trait`, `hio_buf` আৰু `hio_exec`-ত নিৰ্ভৰশীল, `hio_sync`, `hio_dns` বা প্ৰ'ট'ক'ল ক্ৰেটত নহয়। `NetBufPool`-এ `PhantomData<*mut ()>` ব্যৱহাৰ কৰি `!Send + !Sync` ৰাখে, `NetCore<D>`-এ ভিতৰৰ `Rc<NetBufPool<D>>`-ৰে একে সীমাবদ্ধতা উওৰে; থ্ৰেড-পাৰী কেৱল `Unbound<D>`-ৰ অধিকাৰ সৰুৱানি যায়। পুুলৰ ভিতৰৰ অৱস্থা `Rc`, `Cell` আৰু `RefCell`-ৰে গঠিত, এটাও এটমিক ইণষ্ট্ৰিউচন বা লক নাই।

## মডিউল সংগঠন

- `src/lib.rs`: মডিউল ঘোষণা, ক্ৰেট-স্তৰৰ ড'কেমেণ্টেশ্যন, গ্ল'বেল লিণ্ট সীমাবদ্ধতা আৰু ক্ৰেট ৰুট ৰি-এক্সপ'ৰ্ট।
- `src/error.rs`: `NetError`-ৰ বিফল শাখা, `Result<T>` অলিয়াছ আৰু `std::io::Error`-লৈ ৰূপান্তৰ।
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` আৰু সকলো ঽাড্ৰেছ উৎসৰ বাস্তৱীকৰণ।
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` আৰু `DEFAULT_DRIVER_BUF_LEN`।
- `src/sock.rs`: `SockOpt`, `Unbound<D>` আৰু `NetCore<D>`।
- `examples/net_base.rs`: ঽাড্ৰেছ পাৰ্চিং, লেজী বাফাৰ পুুল আৰু আনবাউণ্ড সকেটৰ সম্পূৰ্ণ প্ৰদৰ্শন।

## ব্যৱহাৰৰ উদাহৰণ

তলত দিয়া সম্পূৰ্ণ চলনযোগ্য উদাহৰণটো `examples/net_base.rs`-ৰ সৈতে মিলে:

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

## ডিজাইনৰ পটভূমি

স্টাণ্ডাৰ্ড লাইব্ৰেৰীৰ `ToSocketAddrs`-এ টেক্স্ট ডমেইন ৰিজেল'উচনলৈ সুঁৰে, অলাকেচন হ'ব পাৰে, ব্লক হ'ব পাৰে, আৰু সংখ্যাগত পাৰ্চিং আৰু নাম ৰিজেল'উচন একেই পাথত বাধাৱদ্ধ কৰে। `hio_net`-এ কেৱল সংখ্যাগত ঽাড্ৰেছ দায়িত্ব লয়: টেক্স্ট ইন-প্লেচ `SocketAddr::parse`-লৈ পঠিয়াওঁতে ডমেইন নামৰ স্ট্ৰিং উজোৱা স্তৰৰ `hio_dns`-লৈ বাৰি ৰাখে। `ToSockAddr`-এ ট্ৰেইটৰে টেক্স্ট, `SocketAddr`, ঽাড্ৰেছ-আৰু-প'ৰ্ট টিউপল আৰু এৰে আদী উৎস একীকৃত কৰে, প্ৰ'ট'ক'ল কোডে কলকাৰে কি দিছে সেয়া পাৰ্থক্য নকৰাক চাব পাৰি; `SingleAddrIter`-এ এটা ফলাফলো ইটেৰেটাৰৰূপে পুনৰ্গত কৰিব পাৰে, বক্সিং বা `Vec` অলাকেচন নকৰাক চাই।

বাফাৰ পুুলৰ বাছনি সংযোগে সঁচাকৈয়ে ড্ৰাইভাৰ-মেনেজড ৰিচেপশ্যন ব্যৱহাৰ কৰে নে নাই তাৰ ওপৰত নিৰ্ভৰশীল। সাধাৰণ সকেটহে প্ৰেৰণ-প্ৰাপ্ত কৰা প্ৰগ্ৰামে ড্ৰাইভাৰ পুুলৰ প্ৰয়োজন নাই, কেৱল অলপ প্ৰ'ট'ক'ল পাৰ্চিং কৰা প্ৰগ্ৰামেও ডাঙৰ এৰিনাৰ প্ৰয়োজন নাই। দুটা `OnceCell`-এ সৃষ্টিৰ সময় প্ৰথম ব'ৰ'উলৈ লণ্ভায়, `NetBufPool::new`-ই নিজে হীপ অলাকেচন নকৰে, `NetCore::new`-ই কেৱল শেযাৰেড হেণ্ডলৰ বাবে এটা `Rc` অলাকেচ কৰে; `driver_pool`-ৰ বিফল ফলাফল ছ্লটত লিখা নহয়, এটা স্পণ্টিউনেচাৰ ত্ৰুটে পুুলক স্থায়ীকৈ অস্বাভাৱিক কৰিব নদে। ড্ৰাইভাৰ পুুলে ব্যাকএণ্ডে নিৰ্দিষ্ট ব্লক সংখ্যাৰে অলাকেচ কৰে, ল'কেল পুুলে সাইজ-ক্লাছৰে এৰিনা মেপ কৰে, দুয়োৰে উপযোগ বেলেগ, সেয়েসে দুটা একে অৰ্থত নাট্ৰিগাৰে।

এৰিনা ট্ৰাফিক বৰ্স্টৰ সময়ত প্ৰসাৰিত হয়, বৰ্স্ট শেষ হ'লেও স্বচ্ছ ব্লকে মেপিং পেজ দখল কৰি থাকে। প্ৰতিটো কেৰ্নেলৰ ইতিমধ্যে এক্সিক'উটেৰৰ ৰিকলেইম টিক আছে, পুুলক কেৱল `ReclaimHook` হিচাপে ৰেজিছ্টাৰ কৰিব লাগে, নিজে টাইমাৰ বা ব্যাকগ্ৰাউণ্ড থ্ৰেড ধাৰণ কৰিব নালাগে; এ ছেকেণ্ডৰ গ্ৰেনুলেৰিটী স্বচ্ছ মেমৰী পুনৰুদ্ধাৰৰ বাবে যথেষ্ট, আৰু ৰিকলেইম নিজেই ভাৰ নাযোৱাক চায়। ৰিকলেইম এক্সিক'উটেৰত বাৰি ৰখা হয় পুুলত নহয়: স্বচ্ছ নিৰ্ণয়ৰ বাবে একীকৃত ক্ল'ক উৎস আছে, পুুল নিজে টাইমাৰ ধাৰণ কৰা নালাগে, তেওঁ এটা চলি থকা লুপত আছে বুলি ধৰিবোঁ নহয়।

সকেট ডেস্ক্ৰিপ্টৰে কেৱল এবাৰ ৰেজিছ্টাৰ হ'ব পাৰে, `Unbound`-এ কনচিউমিং `adopt`-ৰে এই সীমাবদ্ধতাক টাইপ চিষ্টেমত লিখি ধাৰে: হেণ্ডল ভেলু-বাই-ভেলুৰে পৰিৱাহিত হয়, গ্ৰহণৰ পিছত মূল মান আরো নাথাকে। পুুলৰ অৱস্থা সিংকেল-কেৰ্নেলৰ, `NetBufPool`-ৰ `!Send + !Sync`-ই থ্ৰেড-পাৰী শেযাৰিংক কম্পাইলাৰ-এৰাৰ কৰি থৈ দিয়ে; কেৰ্নেল-পাৰী কেৱল `Unbound` সৰুৱানি যায়, ইয়ে ধাৰণ কৰা মূল হেণ্ডল `Send`। এইদৰে এটমিক কাউণ্ট বা লকৰ প্ৰয়োজন নাই, শুদ্ধতা অধিকাৰৰে নিশ্চিত কৰা হয় সিংক্ৰোনাইজেশন প্ৰিমিটিভেৰে নহয়।
