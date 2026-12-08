# hio_idle

hio-এর উচ্চ ঘনত্বের নিষ্ক্রিয় TCP সংযোগ ব্যাচ লিসেনিং স্তর, যা বিশাল সংখ্যক দীর্ঘ-মেয়াদি সংযোগের নিষ্ক্রিয় অপেক্ষা "প্রতি সংযোগে একটি অ্যাসিঙ্ক্রোনাস টাস্ক" থেকে একক পেজড টেবিল সেট ও OS ব্যাচ মাল্টিপ্লেক্সিংয়ে মিলিত করে।

স্বাভাবিক ব্যস্ত সংযোগের `TcpStream` হটপাথে কোনো ফিচার গেটিং বা বাড়তি বাইট সম্পূর্ণভাবে যোগ হয় না; শুধুমাত্র নীরব সংযোগকে `IdleTcpSet<D, T>`-এ স্থানান্তরিত হলেই পেজ অনুযায়ী ন্যাটিভ সকেট ও অপশনাল ইনলাইন মেটাডাটা `T` প্যাক-সংরক্ষণ করা হয়, এবং আনপার্কিং-বিহীন, শূন্য-টাস্ক-অ্যালোকেশনের `try_recv` / `try_send` / `rearm` শর্ট-ফ্রেম ফাস্টপাথ সমর্থিত।

## মেমোরি পরিমাপ তুলনা

স্বাধীন পৃথক প্রসেস স্যুট [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) ব্যবহার করা হয়েছে (যাতে `CountingAlloc` গ্লোবাল হিপ পরিসংখ্যান ও OS RSS স্যাম্পলিং রয়েছে; সম্পূর্ণ রানটাইমে অভিন্ন দ্বিমুখী ইকো এক্সর ডাইজেস্ট যাচাই করা হয়েছে):

Linux x86_64 (`sea` Ubuntu, 20,000 নিষ্ক্রিয় সংযোগ, 8 লিসেন পোর্ট):

| রানটাইম মডেল | নিষ্ক্রিয় হিপ বৃদ্ধি (KiB) | শীর্ষ হিপ বৃদ্ধি (KiB) | প্রতি সংযোগে হিপ ব্যবহার (B) | নিষ্ক্রিয় RSS বৃদ্ধি (KiB) | সম্পূর্ণ বন্ধে হিপ রিক্ল্যাম |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (প্রতি সংযোগে টাস্ক + 4 KiB বফার) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (প্রতি সংযোগে বফারবিহীন `readable`) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (প্রতি সংযোগে বফারবিহীন টাস্ক) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, প্রতি সংযোগে টাস্কবিহীন)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (লোকাল মেশিন, 2,000 নিষ্ক্রিয় সংযোগ, 8 লিসেন পোর্ট):

| রানটাইম মডেল | নিষ্ক্রিয় হিপ বৃদ্ধি (KiB) | শীর্ষ হিপ বৃদ্ধি (KiB) | প্রতি সংযোগে হিপ ব্যবহার (B) | নিষ্ক্রিয় RSS বৃদ্ধি (KiB) | সম্পূর্ণ বন্ধে হিপ রিক্ল্যাম |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

20,000 সংযোগের মাত্রায় `hio-idle`-এর ইউজার-স্পেস নিষ্ক্রিয় হিপ মাত্র `tokio-buf`-এর 1/305 ও `tokio-readable`-এর 1/48; শীর্ষ স্পাইক স্থির নিষ্ক্রিয় অবস্থায় ফেরার পর 98%-এরও বেশি তৎক্ষণাৎ হিপ মেমোরি মুক্ত হয়েছে।

## মূল ডিজাইন

- কমপ্যাক্ট স্লট সংরক্ষণ: `ParkedUnix<()>` স্থির 8 বাইট, `ParkedWin<()>` সর্বোচ্চ 40 বাইট; `PagedGenSlab<T>`-এর ডিসক্রিমিনেন্ট-বিহীন `[MaybeUninit<T>; 64]` ও `hole_li` $O(1)$ হোল পুনরায় ব্যবহারের ওপর নির্ভর করে, সংযোগ ব্যাচ-পার্কিংয়ের পর কোনো টাস্ক ফ্রেম বা রিসিভ বফার সংরক্ষণ করা হয় না।
- Linux (`epoll_ctl_mod`): এমবেডেড `epoll` ডেস্ক্রিপ্টর ও `EPOLLONESHOT` ব্যবহার করে, `clear_read_ready` শুধুমাত্র ক্যাশেড রেডি বিট সত্যিই পরিষ্কার হলে দ্বিতীয় ড্রেন ট্রিগার করে; স্বাভাবিক সংযোগে `io_uring` ও `epoll` মূল পাথে শূন্য পরিবর্তন, শূন্য চেক।
- macOS (`EV_ONESHOT` পিগিবেক রিআর্ম): এমবেডেড `kqueue` একবার-ট্রিগার হিসেবে নিবন্ধিত, ইভেন্ট ট্রিগার হলেই নিউক্লীয় স্বয়ংক্রিয়ভাবে অপসারিত হয়; `rearm` পরিবর্তন ব্যাচে সাজানো থাকে এবং পরবর্তী `kevent64` ফেটে একবারে পিগিবেক সাবমিশন করা হয়, `close`-এ সরাসরি fd বন্ধ করে `EV_DELETE` সিস্টেম কল সংরক্ষণ করা হয়।
- Windows (512-বাইট অ্যালাইনড `WakePage` + শূন্য-বাইট প্রোবিং): IOCP-এর বফারবিহীন শূন্য-বাইট `WSARecv` (`ZeroRecvArm` / `ZeroRecvOwner`) ব্যবহার করে, নন-পেজড মেমোরি পুল লক করা হয় না; প্রতি 64টি স্লট 512-বাইট অ্যালাইনড একটি `WakePage` ভাগ করে, `RawWaker` কঠোর পয়েন্টার ট্রেসিংয়ে নিচের 9টি বিট মাস্ক করে পেজ ব্যাসে পৌঁছায় এবং জেনারেশন যাচাই করে, `Waker` ড্যান্ডলিং ও ABA নির্মূল করে।
- ইনলাইন ফাস্টপাথ: `try_recv`, `try_send`, `rearm` সরাসরি পার্ক করা স্লটে নন-ব্লোকিং সেন্ড/রিসিভ ও ইন-প্লেস রিআর্ম করে, শর্ট রিকোয়েস্ট রেসপন্স আনপার্কিং, রি-স্যাম্পলিং ও পুনঃনিবন্ধন ট্রিগার করে না।
- পেজ-লেভেল রিক্লেমেশন: `close` বা `unpark` সম্পূর্ণ পেজ খালি করার পর `reclaim_idle()` কল করে সম্পূর্ণ খালি `Slab` পেজ ও Windows `WakePageHandle` অ্যালাকেটরে সিঙ্ক্রোনাসভাবে মুক্ত করা হয়।

## ফিচার গেটিং

- ডিফল্ট বিল্ড: শুধুমাত্র বর্তমান হোস্ট প্ল্যাটফর্ম ও `PagedGenSlab` সাপোর্ট কম্পাইল করা হয়।
- `mock`: নির্ধারিত মেমোরি ব্যাকএন্ড `MockIdleSet` চালু করে, ক্রস-প্ল্যাটফর্ম নিউক্লস-বিহীন টেস্ট ও উদাহরণের জন্য ব্যবহৃত হয়।

## ফাইল লেআউট

- `src/lib.rs`: `IdleKey`, `IdleEvent`, `IdlePollDriver` চুক্তি ও একক এন্ট্রিপয়েন্ট `IdleTcpSet<D, T>`।
- `src/unix.rs`: Linux ও macOS-এর সাধারণ 8-বাইট `ParkedUnix<T>`, স্টেট বিট ও `UnixPoller` মূল লুপ।
- `src/linux.rs`: নেস্টেড `epoll`-ভিত্তিক `LinuxIdleSet<T>`।
- `src/macos.rs`: `EV_ONESHOT` ও ব্যাচ পিগিবেক কিউয়ের ভিত্তিতে `MacIdleSet<T>`।
- `src/windows.rs`: 512B অ্যালাইনড `WakePage`, `ZeroRecvOwner` ক্যানসেল গার্ড ও `WinIdleSet<T>`।
- `src/mock.rs`: `mock` ফিচারের অধীনে `MockIdleSet<T>`।
- `examples/basic.rs`: পার্কিং, রেডি-অপেক্ষা, আনপার্কিং রিড ও পেজ রিক্ল্যামের সম্পূর্ণ চলনসই উদাহরণ।

## ব্যবহার ও ইন্টারফেস

নিম্নলিখিত সম্পূর্ণ চলনসই উদাহরণটি `examples/basic.rs`-এর সঙ্গে মিলে যায়:

```rust
//! নিষ্ক্রিয় TCP সংযোগকে `IdleTcpSet`-এ পার্ক করার মিনিমাল উদাহরণ।

use std::{net::SocketAddr, rc::Rc};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_idle::{IdleEvent, IdleKey, idle_set};
use hio_mock::MockDriver;
use hio_net::{NetCore, Unbound};
use hio_tcp::TcpStream;
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, NetDriver, SockCfg, SockType, TcpDriver,
};

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(driver);

  exec.block_on(async move {
    let listener = {
      let unbound = core
        .driver()
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open listener");
      let sock = core.driver().sock_adopt(unbound).expect("adopt listener");
      let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback");
      core.driver().tcp_bind(&sock, addr).expect("bind");
      core.driver().tcp_listen(&sock, 16).expect("listen");
      sock
    };
    let addr = core.driver().tcp_local_addr(&listener).expect("local addr");

    let mut client = TcpStream::connect(core.clone(), addr)
      .await
      .expect("connect");
    let (raw, _) = core
      .driver()
      .tcp_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = TcpStream::from_unbound(core.clone(), Unbound::from_raw(raw)).expect("adopt");

    let mut set = idle_set(core).expect("idle set");
    let key = set.park(server).map_err(|(_, err)| err).expect("park");

    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        key: IdleKey::from_u64(0),
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait_ready");
      assert_eq!(cnt, 1);
      assert_eq!(out[0].key, key);
      let mut sock = set.unpark(out[0].key).expect("unpark");
      let (res, buf) = sock.read(vec![0u8; 4]).await;
      let n = res.expect("read");
      assert_eq!(&buf[..n], b"hi");
      set.reclaim_idle();
    });

    yield_now().await;
    let (res, _) = client.write(b"hi".to_vec()).await;
    res.expect("write");
    waiter.await.expect("join");
  });
}
```
