[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio নেটওয়ার্ক স্ট্যাকের সাধারণ ভিত্তি। এটি প্রতিটি ট্রান্সপোর্ট ব্যাকএন্ডের সাধারণ অংশ একই স্তরে রাখে: ঠিকানা লিটারালের ইন-প্লেস পার্সিং, কোর-প্রতি লেজিভাবে তৈরি বাফার পুল, সকেট অপশন বিল্ডার, এবং এখনও কোনো কোর গ্রহণ করা হয়নি এমন রৈখিক সকেট হ্যান্ডেল।

ইন্টারফেসগুলো একটি সিঙ্গেল-কোর ইভেন্ট লুপের চারপাশে ডিজাইন করা। `NetCore<D>` একটি ড্রাইভার এবং একটি বাফার পুল ধারণ করে, `Unbound<D>` কনফিগার করা কিন্তু নিবন্ধন-বিহীন সকেট বোঝায়, `ToSockAddr` শুধুমাত্র সংখ্যাগত ঠিকানা পার্স করে, ডোমেইন নাম অনুসন্ধান করে না।

## মূল বৈশিষ্ট্য

- শূন্য বরাদ্দ ঠিকানা পার্সিং: `ToSockAddr`-এর `to_sock_addr` ও `first_sock_addr` টেক্সটকে ইন-প্লেসে `SocketAddr`-এ পার্স করে, ডোমেইন নাম রেজোলিউশন করে না। `SingleAddrIter` ফলাফলটি স্ট্যাকে `Option<SocketAddr>`-এ সংরক্ষণ করে, `size_hint`, `count` ও `ExactSizeIterator::len`—এ তিনটিই এই একক ফিল্ড থেকে উৎপন্ন। `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` ও `&T`-এর জন্য ইমপ্লিমেন্টেশন রয়েছে; অবৈধ টেক্সটে `NetError::InvalidAddr` ফেরত দেয়, খালি উৎসে `NetError::EmptyAddr` ফেরত দেয়।
- লেজি বাফার পুল: `NetBufPool<D>` দুটি `OnceCell` দিয়ে আলাদাভাবে ড্রাইভার-হোস্টেড পুল ও লোকাল আরেনা পুল সংরক্ষণ করে। `NetBufPool::new` ও `NetCore::new` শুধুমাত্র খালি স্লট তৈরি করে, কোনো বাফার বরাদ্দ করে না; `driver_pool` প্রথমবার কলে `NetDriver::buf_pool_new`-এর কাছে আবেদন করে, ব্যর্থ হলে ক্যাশে করা হয় না, পরবর্তী কলে আবার চেষ্টা করে; `local_pool` প্রথমবার কলে `BufPool::with_cfg` দিয়ে পুল তৈরি করে। `alloc(size)` `size` ধারণ করতে পারে এমন ক্ষুদ্রতম `SizeClass` নির্বাচন করে, `alloc_class(class)` নির্দিষ্ট সাইজ ক্লাস সরাসরি নেয়।
- 1 Hz রিক্লেইম হুক: লোকাল পুল তৈরির সময় যদি ইতিমধ্যে `hio_exec::CoreContext`-এ প্রবেশ করা থাকে, তবে `hio_exec::try_register_reclaim` দিয়ে `ReclaimHook` হিসেবে নিবন্ধন করা হয়; এক্সিকিউটরের প্রতি-সেকেন্ড রিক্লেইম টিক এরপর `on_reclaim` কল করে খালি আরেনা মুক্ত করে। `is_reclaim_registered` নিবন্ধনের ফলাফল রিপোর্ট করে; কনটেক্সটে প্রবেশ করা না হলে পুল নিবন্ধন-বিহীন অবস্থায় থাকে, স্টার্টআপ লুপের আগেই পুল তৈরি করা যায়। `trim_idle_rss(now_ns)` পুল ইতিমধ্যে বিদ্যমান হলে একই রিক্লেইম প্রক্রিয়া ম্যানুয়ালি ট্রিগার করে; তৈরি হয়নি এমন পুল এতে তৈরি হয় না; `NetBufPool` ডিস্ট্রাক্ট হলে হুক ডিলিস্ট করা হয়।
- রৈখিক আনবাউন্ডেড হ্যান্ডেল: `Unbound<D>` `NetDriver::UnboundSock` ওর্যাপস করায়, `Domain` ও `SockType` সংরক্ষণ করে, এবং ভ্যালু-বাই-ভ্যালু ক্রস-থ্রেড মুভ করা হয়। `adopt` হ্যান্ডেল কনজুম করে এবং টার্গেট কোরে `NetDriver::sock_adopt` কল করে, একই ডেসক্রিপ্টর তাই দুইবার নিবন্ধন করা যায় না। `SockOpt` হলো `SockCfg`-এর কপি-যোগ্য বিল্ডার, যা `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` ও `with_v6_only` প্রদান করে। `NetCore<D>` দুটি `Rc` দিয়ে ড্রাইভার ও পুল শেয়ার করে, `clone` শুধুমাত্র রেফারেন্স কাউন্ট বাড়ায়।
- কম কাপলিং ও থ্রেড সিঙ্ক্রোনাইজেশন-বিহীন: ক্রেটটি `thiserror` ছাড়া শুধুমাত্র `hio_trait`, `hio_buf` ও `hio_exec`-এর উপর নির্ভরশীল, `hio_sync`, `hio_dns` বা প্রোটোকল ক্রেটে নির্ভরশীল নয়। `NetBufPool` `PhantomData<*mut ()>` ব্যবহার করে `!Send + !Sync` বজায় রাখে, `NetCore<D>` এর মধ্যে থাকা `Rc<NetBufPool<D>>`-এর মাধ্যমে একই সীমাবদ্ধতা উত্তরাধিকারসূত্রে পায়; ক্রস-থ্রেডে শুধুমাত্র `Unbound<D>`-এর মালিকানা মুভ করা হয়। পুলের অভ্যন্তরীণ অবস্থা `Rc`, `Cell` ও `RefCell` দিয়ে সংগঠিত, কোনো অ্যাটমিক ইনস্ট্রাকশন বা লক নেই।

## মডিউল কাঠামো

- `src/lib.rs`: মডিউল ঘোষণা, ক্রেট-স্তরের ডকুমেন্টেশন, গ্লোবাল লিন্ট সীমাবদ্ধতা ও ক্রেট রুট রি-এক্সপোর্ট।
- `src/error.rs`: `NetError`-এর ব্যর্থতা শাখা, `Result<T>` আলিয়াস ও `std::io::Error`-এ রূপান্তর।
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` ও সমস্ত ঠিকানা উৎসের ইমপ্লিমেন্টেশন।
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` ও `DEFAULT_DRIVER_BUF_LEN`।
- `src/sock.rs`: `SockOpt`, `Unbound<D>` ও `NetCore<D>`।
- `examples/net_base.rs`: ঠিকানা পার্সিং, লেজি বাফার পুল ও আনবাউন্ডেড সকেটের সম্পূর্ণ প্রদর্শন।

## ব্যবহারের উদাহরণ

নিচের সম্পূর্ণ চালনাযোগ্য উদাহরণটি `examples/net_base.rs`-এর সঙ্গে মিলে যায়:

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

## নকশার পটভূমি

স্ট্যান্ডার্ড লাইব্রেরির `ToSocketAddrs` টেক্সটকে ডোমেইন নাম রেজোলিউশনে হস্তান্তর করে, যা বরাদ্দও করতে পারে ব্লকও করতে পারে, এবং সংখ্যাগত পার্সিং ও নাম রেজোলিউশন একই পথে বাঁধা রাখে। `hio_net` শুধুমাত্র সংখ্যাগত ঠিকানার দায়িত্ব নেয়: টেক্সটকে ইন-প্লেসে `SocketAddr::parse`-এ হস্তান্তর করা হয়, ডোমেইন নাম স্ট্রিং উন্নত স্তরের `hio_dns`-এ ছেড়ে দেওয়া হয়। `ToSockAddr` ট্রেট দিয়ে টেক্সট, `SocketAddr`, ঠিকানা ও পোর্ট টুপল এবং এরেয়ের মতো উৎসকে একীভূত করে, প্রোটোকল কোডকে কলকার কোন ধরনের দেওয়া তা চিহ্নিত করতে হয় না; `SingleAddrIter` একটি একক ফলাফলকেও ইটারেটর আকারে ফেরত দিতে দেয়, বক্সিং বা `Vec` বরাদ্দ ছাড়াই।

বাফার পুলের নির্বাচন নির্ভর করে কানেকশন সত্যিই হোস্টেড রিসিভিং ব্যবহার করে কিনা। শুধুমাত্র সাধারণ সকেটের সেন্ড-রিসিভ করে এমন প্রোগ্রামের ড্রাইভার পুলের প্রয়োজন নেই, সামান্য প্রোটোকল পার্সিং করে এমন প্রোগ্রামেরও বড় আরেনার প্রয়োজন নেই। দুটি `OnceCell` তৈরির সময়কালকে প্রথম বরো-এ পিছিয়ে রাখে, `NetBufPool::new` নিজে হি বরাদ্দ সৃষ্টি করে না, `NetCore::new` শুধুমাত্র শেয়ার্ড হ্যান্ডেলের জন্য একটি `Rc` বরাদ্দ করে; `driver_pool`-এর ব্যর্থ ফলাফল স্লটে লেখা হয় না, যাতে একটি তুখার্ড ত্রুটি পুলকে স্থায়ীভাবে অকার্যকর করে না। ড্রাইভার পুল ব্যাকএন্ড নির্ধারিত ব্লক সংখ্যা অনুযায়ী বরাদ্দ করে, লোকাল পুল সাইজ ক্লাস অনুযায়ী আরেনা ম্যাপ করে, দুটির উদ্দেশ্য ভিন্ন, তাই পরস্পর ট্রিগার করে না।

আরেনা ট্রাফিক বাম্পের সময় প্রসারিত হয়, বাম্প শেষ হলে খালি ব্লক ম্যাপড পেজ দখল করে রাখে। প্রতিটি কোরে ইতিমধ্যে এক্সিকিউটরের রিক্লেইম টিক আছে, পুলকে শুধু `ReclaimHook` হিসেবে নিবন্ধন করতে হবে, নিজস্ব টাইমার বা ব্যাকগ্রাউন্ড থ্রেডের প্রয়োজন নেই; এক সেকেন্ডের গ্রেইনুলারিটি খালি মেমোরি রিক্লেইম করার যথেষ্ট, আবার রিক্লেইম নিজেই বোঝা হয়ে ওঠে না। রিক্লেইম এক্সিকিউটরে যুক্ত করা, পুলে নয়: খালি-নির্ধারণে একক ক্লক উৎস থাকে, পুলকে নিজস্ব টাইমার ধরতে হয় না, এবং নিজে কোনো চলমান লুপে আছে কিনা ধরে নিতেও হয় না।

সকেট ডেসক্রিপ্টর শুধুমাত্র একবার নিবন্ধন করা যায়, `Unbound` কনজিউম-স্টাইল `adopt` দিয়ে এই সীমাবদ্ধতা টাইপ সিস্টেমে লেখে: হ্যান্ডেল ভ্যালু-বাই-ভ্যালু পাস করা হয়, গ্রহণের পর মূল মান আর বিদ্যমান থাকে না। পুলের অবস্থা একটি কোরের, `NetBufPool`-এর `!Send + !Sync` ক্রস-থ্রেড শেয়ারিংকে কম্পাইল-টাইম এরর করে দেয়; ক্রস-কোরে শুধু `Unbound` মুভ করা হয়, যার ধারণ করা মূল হ্যান্ডেল `Send`। এর ফলে অ্যাটমিক কাউন্টার বা লকের প্রয়োজন নেই, সঠিকতা মালিকানা দ্বারা নিশ্চিত, সিঙ্ক্রোনাইজেশন প্রিমিটিভ দ্বারা নয়।
