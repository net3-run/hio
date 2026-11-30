[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio রানটাইমের লিনাক্স ব্যাকএন্ড, `io_uring`-এর মৌলিক কিউার্নেল ইন্টারফেসের ওপর সরাসরি নির্ভর করে; সিঙ্গেল-কোর এক্সিকিউশন লুপের জন্য টপোলজি সনাক্ত, হাইব্রিড ওয়েকআপ, ফিক্সড ফাইল স্লট, TCP, কিউার্নেল TLS, UDP ব্যাচ প্রসেসিং ও সেগমেন্ট অ্যাগ্রিগেশন, Unix ডোমেইন সকেট এবং ফাইল অ্যাসিঙ্ক প্রিমিটিভ প্রদান করে।

কমপ্লিশন-টাইপ কিউার্নেল রিকোয়েস্ট রিটার্নের আগে পর্যন্ত বুফার ও ডেসক্রিপ্টর স্টেট ধরে রাখে, আর সাধারণ সিস্টেম থ্রেড কোনো রিং-এর অধীন নয়। `hio_linux` রিং ইন্সট্যান্স, ইন-ফ্লাইট স্লট ও বুফার পুলকে একটি সিঙ্গেল ওয়ার্ক কোরে বন্ধ রাখে, শুধুমাত্র থ্রেড-ক্রসিং ওয়েকআপ হ্যান্ডেল `LinuxWake` শেয়ার করে; ওয়েকআপ প্রাথমিকভাবে শেয়ার্ড অ্যাটমিক ওয়াইট ফ্ল্যাগের মাধ্যমে চলে, একই প্রসেসের ওয়ার্ক কোর সরাসরি মেসেজ রিং-এর মাধ্যমে কমপ্লিশন ইভেন্ট দিতে পারে।

## মূল বৈশিষ্ট্য

- জিরো-এনক্যাপস্যুলেশন কিউার্নেল ইন্টারফেস: সাবমিশন কিউ আইটেম, কমপ্লিশন কিউ আইটেম ও শেয়ার্ড রিং হেড কিউার্নেল ABI অনুযায়ী বাইট-বাইট ম্যাপ করা, কম্পাইল-টাইম সাইজ ও অফসেট অ্যাসারশন দিয়ে যাচাই করা হয়, কোনো তৃতীয় পক্ষের এনক্যাপস্যুলেশন লাইব্রেরি ব্যবহার হয় না।
- প্রগতিশীল ফিচার নেগোসিয়েশন: রিং ইনিশিয়ালাইজেশন কিউার্নেল ভার্সনের সাপোর্ট মজবুতি অনুযায়ী `EINVAL` ফ্ল্যাগে ফলব্যাক করে; অপারেশন কোড প্রোব ও রিং ডেসক্রিপ্টর রেজিস্ট্রেশন সর্বোচ্চ পরিমাণে চালু থাকে এবং অনুপস্থিতিতে জেনেরিক প্যাথে ফিরে যায়।
- হাইব্রিড ক্রস-কোর ওয়েকআপ: `LinuxWake` ওয়াইট ফ্ল্যাগ, `eventfd` ও টার্গেট রিং ডেসক্রিপ্টর ধারণ করে; টার্গেট কোর স্লিপ না থাকলে সিস্টেম কল না ঘটা হয়, ক্রস ওয়ার্ক কোরে প্রাধান্যে `IORING_OP_MSG_RING` জিরো-হ্যান্ডেল ডেলিভারি, সাধারণ থ্রেডে `eventfd` ফলব্যাক।
- অ্যাসিঙ্ক ক্যানসেল ও অরফান রিক্ল্যাম: `OpFuture` ইন-ফ্লাইট স্টেটে ডিসকার্ড হলে বুফার অ্যাডমিনিস্ট্রেশন স্লট কনটেক্সটে হস্তান্তর করে অ্যাসিঙ্ক ক্যানসেল কিউ করে, কিউার্নেল ডিলেড রিটার্নের পর বুফার, বুফার-রিং লোন ব্লক বা নতুন রিসিভ ডেসক্রিপ্টর মুক্ত করে।
- একক সাবমিশন ওয়েইট: ওয়েক পোলিং এবং স্টেজড সাবমিশন একই `submit_and_wait(1, ...)` কল দিয়ে কার্নেলে প্রবেশ করে, ফলে ওয়েইট রাউন্ড সাবমিশনের জন্য আরেকটি সিস্টেম কল পরিশোধ করে না।
- অস্থায়ী বুফার পুনঃব্যবহার: শর্ট-পথ ওপেন এবং ছোট স্ক্যাটার-গ্যাথার ড্রাইভারের ভেতরের `ScratchPool` স্পলট করে; পথ বুফার ও `iovec` টেবিল রাউন্ডে রাউন্ডে পুনঃব্যবহার হয়, আইডল অবস্থায় রিটেনশন ক্যাপ অনুযায়ী থ্রোল করা রিক্লেমেশন সংঘটিত হয়।
- একক স্লট লুকআপ: কমপ্লিশন ইভেন্ট একবারই `get_checked_mut` ব্যবহার করে জেনারেশন ভ্যালিডেশন ও স্লট অর্জনের কাজ একসাথে সম্পন্ন করে; মুক্ত বা মেয়াদোত্তীর্ণ কমপ্লিশন সরাসরি ফেল করা হয়, টেবিলে পুনরায় খোঁজা হয় না।
- সিঙ্ক্রোনাস ডিস্ট্রাকশন: `LinuxFile` এবং `LinuxSock` একটি শেয়ার্ড `Rc<OwnedFd>` ব্যবহার করে; ইন-ফ্লাইট অপারেশন প্রত্যেকে একটি ক্লোন ধরে রাখে; `Drop` ডিফল্ট `file_drop` / `sock_drop` মধ্যমে কলিং থ্রেডে ক্যানসেল-সেফলি রিলিজ করে, টাস্ক কোয়িউ করা হয় না।
- শর্তসাপেক্ষ আইডল রিক্লেমেশন: `has_dirty_reclaim` কেবল slab-এ রিক্ল্যামেবল পেজ উপস্থিত হলে, রিক্লেম হুক নিবন্ধিত হলে, অথবা স্টেজড বুফার রিটেনশন ক্যাপ ছাড়িয়ে গেলেই সত্যকৃত হয়; ফলে স্পিন লুপ সীমাহীনভাবে ব্লক করতে পারে এবং স্পিন করে না।
- পরস্পর-লম্ব ফিচার স্লাইস: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` প্রতিটি স্বাধীনভাবে গেটড কম্পাইল; নন-লিনাক্স টার্গেটও স্বাভাবিক কম্পাইল হয়, শুধুমাত্র `LinuxError` এক্সপোর্ট হয়।

## ফিচার গেটিং

| ফিচার নাম         | সংশ্লিষ্ট চালু           | নতুন সক্ষমতা                                                                                                               |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| ডিফল্ট খালি ফিচার | নেই                      | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                       |
| `net`             | নেই                      | স্পার্স ফিক্সড ফাইল স্লট টেবিল, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                              |
| `tcp`             | `net`                    | `TcpDriver` ইমপ্লিমেন্টেশন, বুফার-রিং-ম্যানেজড রিসিভ (সহ `ENOBUFS` রিপ্লেনিশ) ও `SEND_ZC` জিরো-কপি রাইট ফলব্যাক            |
| `ktls`            | নেই (সহ `tcp` চালু লাগে) | `SOL_TLS` / `TCP_ULP` কী ইনস্টল ও `AsKtlsFd`                                                                               |
| `udp`             | `net`                    | `UdpDriver` ইমপ্লিমেন্টেশন, 64 প্যাক ব্যাচ সেন্ড/রিসিভ, GSO/GRO সেগমেন্ট অ্যাগ্রিগেশন ও নন-ব্লকিং বাস্ত ফাস্টপ্যাথ         |
| `uds`             | `net`                    | `UdsDriver` ইমপ্লিমেন্টেশন, `AF_UNIX` প্যাথ ও অ্যাবস্ট্র্যাক্ট সকেট অ্যাসিঙ্ক কানেকশন ও ডেটা এক্সচেঞ্জ                     |
| `fs`              | নেই                      | `LinuxFile`, `FsDriver` ফিক্সড-পয়েন্ট রিড/রাইট, `O_DIRECT`, `fsync`/`fdatasync`, প্রি-অ্যালোকেশন ও ডিরেক্টরি ম্যানেজমেন্ট |

`fs` ও `tcp` একসাথে চালু থাকলে, `LinuxDriver` অতিরিক্তভাবে `SendFileDriver` ইমপ্লিমেন্ট করে, পাইপ পুলের মাধ্যমে `splice` ব্যবহার করে ফাইল থেকে সকেটে জিরো-কপি ট্রান্সফার সম্পন্ন করে।

## ফাইল লেআউট

- `src/lib.rs`: মডিউল সংগঠন, ফিচার গেটিং ও ক্রেট রুট পাবলিক এক্সপোর্ট।
- `src/error.rs`: `LinuxError` ও `io::Error`-এ কনভার্সন।
- `src/topo.rs`: `LinuxTopo` টপোলজি পার্সিং (cgroup/cpuset কোটা মেনে) ও `LinuxClock`।
- `src/uring/abi.rs`: `io_uring` কিউার্নেল স্ট্রাকচার, কনস্ট্যান্ট, `op_code` ও সিস্টেম কল র‍্যাপার।
- `src/uring/ring.rs`: রিং মেমরি ম্যাপিং, সাবমিশন ও কমপ্লিশন কসার অ্যাডভান্স।
- `src/uring/mod.rs`: `LinuxPlatform` ও `LinuxDriver` ইভেন্ট লুপ ইমপ্লিমেন্টেশন।
- `src/wake.rs`: অ্যাটমিক ওয়াইট ফ্ল্যাগ, `eventfd` ও মেসেজ রিং ওয়েকআপ ইমপ্লিমেন্টেশন `LinuxWake`।
- `src/cancel.rs`: `UringOp`, `OpFuture` ক্যানসেল রিক্ল্যাম স্টেট মেশিন ও টাইমআউট প্রিমিটিভ।
- `src/net.rs`: স্পার্স ফিক্সড ফাইল স্লট, `LinuxSock`, `UnboundSock`, `LinuxBufPool` ও `NetDriver`।
- `src/bufring.rs`: কিউার্নেল-রেজিস্টার্ড বুফার রিং `PbufRing` ও স্লট রিক্ল্যাম।
- `src/tcp.rs`: `TcpDriver`, ভেক্টরাল সেন্ড/রিসিভ ও `MSG_FASTOPEN` কানেকশন।
- `src/tcp_zc.rs`: ম্যানেজড রিসিভ, বুফার রিং `ENOBUFS` সেলফ-হিলিং ও `SEND_ZC` জিরো-কপি সেন্ড।
- `src/ktls.rs`: `SOL_TLS` কী স্ট্রাকচার ও `install_ktls_key`।
- `src/udp.rs`: `UdpDriver`, GSO/GRO কন্ট্রোল মেসেজ ইনকোড-ডিকোড ও সাপোর্ট-বিহীন কিউার্নেল অটো-ফলব্যাক।
- `src/uds.rs`: `UdsDriver` ও অরফান কানেকশন রিসিভ ডেসক্রিপ্টর রিক্ল্যাম।
- `src/fs.rs`: `LinuxFile` ও `FsDriver`-এর সম্পূর্ণ অ্যাসিঙ্ক ফাইল, ডিরেক্টরি ও সিংক প্রিমিটিভ।
- `src/splice.rs`: পাইপ পুল ম্যানেজমেন্ট ও `SendFileDriver`।
- `examples/wake_cancel.rs`: ক্রস-থ্রেড ওয়েকআপ, অ্যাসিঙ্ক নপ ও টাইমআউট বুফার রিটার্ন ডেমো।

## ব্যবহার ও ইন্টারফেস

নিম্নে সম্পূর্ণ রান-যোগ্য উদাহরণটি `examples/wake_cancel.rs`-এর সমতুল্য:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### বেস ড্রাইভার ও ক্রস-কোর ওয়েকআপ

- `LinuxPlatform` `Platform` ইমপ্লিমেন্ট করে, `new_driver` দিয়ে বর্তমান থ্রেডে বাইন্ড করা `Rc<LinuxDriver>` ও থ্রেড-ক্রসিং-যোগ্য `LinuxWake` তৈরি করে।
- `LinuxDriver` `IoDriver` ইমপ্লিমেন্ট করে (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), এবং `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ও স্টেট পর্যবেক্ষণ পদ্ধতি (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) প্রদান করে।
- `LinuxWake` `RemoteWake` ইমপ্লিমেন্ট করে; `wake` সাধারণ থ্রেডের জন্য, `wake_from_core` কলিং থ্রেডে ড্রাইভার ধারণ থাকলে প্রাধান্যে মেসেজ রিং ডিরেক্ট ডেলিভারি করে।
- `op_code` ইন্টারনাল প্রোব-ব্যবহৃত `io_uring` অপারেশন কোড কনস্ট্যান্ট এক্সপোজ করে।

### টপোলজি সনাক্ত ও ক্লক

- `LinuxTopo` `Topology` ইমপ্লিমেন্ট করে, সিস্টেম CPU, NUMA নোড, হাইপার-থ্রেডিং গ্রুপ ও cpuset/cgroup সীমা পড়ে কোর অ্যাফিনিটি বাইন্ডিং প্রদান করে।
- `LinuxClock` `Clock` ইমপ্লিমেন্ট করে; `mono_now_ns` মনোটনিক ন্যানোসেকেন্ড টাইমস্ট্যাম্প রিটার্ন করে।
- `platform::IS_NATIVE` বর্তমান বিল্ডটি লিনাক্স প্ল্যাটফর্মের জন্য কি তা চিহ্নিত করে।

### জেনেরিক সকেট ও ফিক্সড ফাইল টেবিল

`net` ফিচার চালু হতে হবে।

- `UnboundSock` নির্দিষ্ট `io_uring` রিং-এ বন্ড না হওয়া বেস সকেট ডেসক্রিপ্টর এনক্যাপস্যুলেট করে (`AsRawFd` ও `AsFd` ইমপ্লিমেন্ট করে; `domain` / `sock_type` দিয়ে প্রোটোকল ফ্যামিলি ও টাইপ দেখা যায়), `sock_adopt` দিয়ে টার্গেট কোরে হস্তান্তরযোগ্য।
- `LinuxSock`-এ ঐচ্ছিক ফিক্সড ফাইল স্লট ইনডেক্স (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) সংযুক্ত থাকে; অ্যাডমিনিস্ট্রেশন বিলুপ্তির সাথে স্বয়ংক্রিয়ভাবে স্লট ডিনরেজিস্টার ও ডেসক্রিপ্টর বন্ধ হয়।
- `LinuxBufPool` ও `LinuxManagedBuf` পেজ-আরেনা-ভিত্তিক রিসিভ বুফার ম্যানেজমেন্ট প্রদান করে; কিউার্নেল বুফার রিং রেজিস্ট্রেশন সাপোর্ট (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`)।
- `LinuxDriver` `NetDriver` ইমপ্লিমেন্ট করে (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ডিফল্ট `sock_drop`), এবং ফিক্সড ফাইল টেবিল পর্যবেক্ষণ ও পোলিং ইন্টারফেস (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) প্রদান করে।

### TCP ট্রান্সফার ও কিউার্নেল এনক্রিপশন

- `tcp` ফিচার চালু করলে, `LinuxDriver` `TcpDriver` ইমপ্লিমেন্ট করে, যাতে রয়েছে `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO কানেকশন সাপোর্ট), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ও `tcp_shutdown`।
- `tcp` ও `ktls` একসাথে চালু থাকলে, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` কনস্ট্যান্ট ও `TlsCryptoInfo` সিরিজ স্ট্রাকচার এক্সপোর্ট হয়; `LinuxSock` `AsKtlsFd` ইমপ্লিমেন্ট করে কিউার্নেলে সেন্ড/রিসিভ কী ইনজেক্ট করার সুবিধা দেয়।

### UDP ব্যাচ প্রসেসিং ও সেগমেন্ট অ্যাগ্রিগেশন

`udp` ফিচার চালু হতে হবে।

- `LinuxDriver` `UdpDriver` ইমপ্লিমেন্ট করে, যার মধ্যে রয়েছে সিঙ্ক্রোনাস কনফিগারেশন (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), অ্যাসিঙ্ক সিঙ্গেল-প্যাক ও ব্যাচ সেন্ড/রিসিভ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ও নন-ব্লকিং ফাস্টপ্যাথ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)।
- সিঙ্গেল ব্যাচের সর্বোচ্চ সীমা 64 ডেটাগ্রাম; GSO সিঙ্গেল-প্যাক পেইলোড সর্বোচ্চ প্রোটোকল ফ্যামিলি অনুযায়ী IPv4-এ 65507 বাইট / নেটিভ IPv6-এ 65487 বাইটে সংকুচিত হয় (`gso_max_seg` প্রোব ব্যর্থ বা ডিগ্রেড হলে 1 রিটার্ন করে); কিউার্নেল `UDP_SEGMENT` সাপোর্ট না করলে বা সীমা-অতিক্রম এরর হলে অটো-স্প্লিট বা `sendmmsg` প্যাথ দিয়ে সেন্ড করা হয়।

### Unix ডোমেইন সকেট

`uds` ফিচার চালু হতে হবে।

- `LinuxDriver` `UdsDriver` ইমপ্লিমেন্ট করে, যাতে `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ও `uds_shutdown` রয়েছে; প্যাথ ও অ্যাবস্ট্র্যাক্ট নেমস্পেস সকেট সাপোর্ট।

### ফাইল অপারেশন ও জিরো-কপি সেন্ড

- `fs` ফিচার চালু করলে `LinuxFile` (`raw_fd` ও `AsRawFd`) এক্সপোর্ট হয়; `LinuxDriver` `FsDriver` ইমপ্লিমেন্ট করে, যেখানে `direct_supported` প্রুইবিং, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` ও `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` দিয়ে যায়), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ডিফল্ট `file_drop`, এবং `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` প্রদান করা হয়।
- `fs` ও `tcp` একসাথে চালু থাকলে, `LinuxDriver` `SendFileDriver::send_file_raw` ইমপ্লিমেন্ট করে; কোর-লোকাল পেয়ার্ড পাইপ ক্যাশ করে `splice` দিয়ে ফাইল রেঞ্জ থেকে স্ট্রিমিং সকেটে অ্যাসিঙ্ক ট্রান্সফার সম্পন্ন করে।

### নন-লিনাক্স ক্রস-বিল্ড

নন-লিনাক্স টার্গেটে ড্রাইভার, নেটওয়ার্ক ও ফাইল টাইপ এক্সপোর্ট হয় না; শুধুমাত্র `LinuxError` ও `From<LinuxError> for io::Error` বজায় থাকে, যাতে উপরের ওয়ার্কস্পেস macOS, Windows ইত্যাদি পরিবেশে ক্রস-প্ল্যাটফর্ম কম্পাইল ও চেক সম্পন্ন করতে পারে।
