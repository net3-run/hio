[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio ৰাণ্টাইমৰ Linux বেকএণ্ড, যি পোনপটীয়াকৈ `io_uring` প্ৰকৃত কোৰ ইণ্টাফেছৰ ওপৰত নিৰ্মিত, একক কোৰ নিৰ্বাহ চক্ৰলৈ ট'প'ল'জী চিৰাজন, মিশ্ৰিত জাগ্ৰত্ব, নিৰ্ধিত ফাইল স্ল'ট, TCP, কোৰ TLS, UDP এটাই'ংগ তথা খণ্ড সমষ্টি, Unix ডমেইন চকিট আৰু ফাইল এচিংক্ৰোনছ প্ৰতিমুখ্য প্ৰদান কৰে।

সম্পূৰ্ণ-প্ৰকাৰৰ কোৰ অনুৰোধসমূহ পুনৰ্বৰ্তনৰ আগতে পোনপ্ৰথমতে বফাৰ আৰু বিৱৰক অৱস্থা ধাৰণ কৰি থাকে, সাধাৰণ ছিষ্টেম থ্ৰেড কোনো বেলৰ অন্তৰ্ভুক্ত নহয়। `hio_linux` বেল ইনষ্টাংছ, ভয়ামান স্ল'ট আৰু বফাৰ প'লক একক কাম-ক'ৰলৈ স্থিৰ কৰি ৰাখে, কেৱল থ্ৰেড-আন্‌ৰ ভাগ কৰা জাগ্ৰত্ব হ'ণ্ডল `LinuxWake`; জাগ্ৰত্ব প্ৰাধান্যেৰে শ্বেৰড অ'টমিক স্ফুৰিত চিহ্নেৰে যায়, একেই প্ৰ'চেছৰ কাম-ক'ৰে পোনপটীয়াকৈ বেলৰেজ বেলৰে সম্পূৰ্ণ-অ'হতনা পঠিয়াব পাৰে।

## মূল বৈশিষ্ট্য

- শূন্য-এন'ক্যাপচুলেশ্বন কোৰ ইণ্টাফেছ: ছ'বমিট কোৱিউ আইটেম, কমপ্লিচন কোৱিউ আইটেম আৰু শ্বেৰড বেল হেড কোৰ ABI-ৰ প্ৰতি-বাইট মানচিত্ৰিত, কাম্পাইল-টাইম সাইজ আৰু অফচাৰ্ট চেষ্টৰে পৰীক্ষিত, তৃতীয়-পক্ষৰ এন'ক্যাপচুলেশ্বন লাইব্ৰেৰীৰ মাজেৰে নাযায়।
- ধাপে-ধাপে বৈশিষ্ট্য চুক্তি: বেল ইনিচিয়ালাইজেচনে কোৰ সংস্কৰণৰ সমৰ্থন মানসম্পৰ্কে `EINVAL` ফ'লাগত ফেৰ'ব'ক কৰে, অপাৰেচন কোড চিৰাজন আৰু বেল ডেছক্ৰিপ্টাৰ ৰেজিস্ট্ৰেশ্বন দুয়োটাই চেষ্টা কৰি সকলো সকলো সাধাৰণ পথলৈ ফেৰ'ব'ক হয়।
- মিশ্ৰিত ক্ৰছ-ক'ৰ জাগ্ৰত্ব: `LinuxWake`-ত স্ফুৰিত চিহ্ন, `eventfd` আৰু লক্ষ্য বেল ডেছক্ৰিপ্টাৰ থাকে; লক্ষ্য ক'ৰ নিদ্ৰিত নহ'লে ছিষ্টেম কল নালাগে, ক্ৰছ-কাম-ক'ৰৰ বাবে `IORING_OP_MSG_RING` শূন্য-হ'ণ্ডল পঠিয়াই প্ৰাধান্যেৰে যায়, সাধাৰণ থ্ৰেডে `eventfd`-ত ফেৰ'ব'ক কৰে।
- এচিংক্ৰোনছ বাতিল আৰু অপিত পুনৰুদ্ধাৰ: `OpFuture` ভয়ামান অৱস্থাত বৰাক কৰিলে বফাৰ মালিকানা স্ল'ট ক'ণটেক্সটলৈ হস্তান্তৰ কৰি এচিংক্ৰোনছ বাতিল পাত্ৰা কৰে, কোৰ বিলম্বিত পুনৰ্বৰ্তনৰ পিছত বফাৰ, বফাৰ বেলৰ পৰিৱৰ্তিত খণ্ড বা নতুন প্ৰাপ্ত ডেছক্ৰিপ্টাৰ মুকলি কৰে।
- একক submit-and-wait: wake polling আৰু staged submission একেটা `submit_and_wait(1, ...)` ৰে kernel-লৈ সোমায়, wait round-ই submit-ৰ বাৰু বোৰা system call দিব নালাগে
- ৰিবুজ temp buffer: short-path open আৰু সৰু scatter-gather ৰ driver-ৰ ভিতৰৰ `ScratchPool` ৰ share কৰে, path buffer আৰু `iovec` table round-ৰ সৈতে পুনৰব্যৱহাৰ হয়, idle অৱস্থাত retain cap অনুসৰি reclaim কৰা হয়
- একক slot lookup: completion event-এ একেটা `get_checked_mut` ৰে generation validate কৰি slot লয়, free হোৱা বা expired completion-সমূহ direct-কৈ discard কৰা হয়, table-ত পুনৰ search কৰা নহয়
- Synchronous destruct: `LinuxFile` আৰু `LinuxSock` ৰ মাজত একেটা `Rc<OwnedFd>` share কৰা হয়, in-flight operation-সমূহত প্ৰতিটোৰে clone থাকে; `Drop`-এ default `file_drop` / `sock_drop` ৰে calling thread-ত cancellation-safe ৰহৈ release কৰে, task-ত queue নকৰে
- Conditional idle reclaim: `has_dirty_reclaim` সলনি হ'ব slab-ত reclaimable page পোৱা, reclaim hook register হোৱা, বা staged buffer-ই retain cap অতিক্ৰম কৰিলেহ'তহে; idle loop-এ infinite-লৈ block হ'ব পাৰে spin নকৰি
- স্বাধীন বৈশিষ্ট্য ছিকলন: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` প্ৰতিটো স্বাধীনতে গেটকম্পাইল কৰা হয়; Linux-বিহীন লক্ষ্যসমূহেও শুদ্ধকৈ কম্পাইল কৰিব পাৰে, কেৱল `LinuxError` প্ৰকাশ কৰা হয়।

## বৈশিষ্ট্য গেটিং

| বৈশিষ্ট্যৰ নাম           | সংযোগেৰে চালু                   | নতুন সক্ষমতা                                                                                                 |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| স্বাভাৱিক খালী বৈশিষ্ট্য | নাথাক                           | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                         |
| `net`                    | নাথাক                           | স্পাৰ্চ নিৰ্ধিত ফাইল স্ল'ট টেবিল, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`              |
| `tcp`                    | `net`                           | `TcpDriver` অৱয়ৱ, বফাৰ বেল প্ৰাৱল প্ৰাপ্ত (`ENOBUFS` পুনৰ পূৰণ সহ) আৰু `SEND_ZC` শূন্য-কপাই প্ৰেৰণ ফেৰ'ব'ক  |
| `ktls`                   | নাথাক (`tcp` একেলগে চলাব লাগিব) | `SOL_TLS` / `TCP_ULP` কি-ইনষ্টলেশ্বন আৰু `AsKtlsFd`                                                          |
| `udp`                    | `net`                           | `UdpDriver` অৱয়ৱ, 64 পেকেট এটাই'ংগ প্ৰাপ্ত/প্ৰেৰক, GSO/GRO খণ্ড সমষ্টি আৰু নন-ব্ল'কিং বৰ্স্ট ফাস্ট-পথ       |
| `uds`                    | `net`                           | `UdsDriver` অৱয়ৱ, `AF_UNIX` পথ আৰু অ'বষ্ট্ৰেক্ট চকিট এচিংক্ৰোনছ সংযোগ প্ৰাপ্ত/প্ৰেৰক                        |
| `fs`                     | নাথাক                           | `LinuxFile`, `FsDriver` নিৰ্ধিত পঢ়া/লিখা, `O_DIRECT`, `fsync`/`fdatasync`, পূৰ-বিতৰণ আৰু ডাইৰেট'ৰি প্ৰাচলনা |

`fs` আৰু `tcp` একেলগে চলালে, `LinuxDriver`-এ প্ৰত্যাক `SendFileDriver` অৱয়ৱ কৰে, পাইপ প'লেৰ জৰিয়তে `splice`-ৰে ফাইলৰ পৰা চকিটলৈ শূন্য-কপাই স্থানান্তৰ সম্পূৰ্ণ কৰে।

## ফাইল সজাওৱা

- `src/lib.rs`: ম'ডুলাৰ সংগঠন, বৈশিষ্ট্য গেটিং আৰু ক্ৰেট মূল প্ৰকাশ প্ৰকাশ।
- `src/error.rs`: `LinuxError` আৰু `io::Error`-লৈ ৰূপান্তৰ।
- `src/topo.rs`: `LinuxTopo` ট'প'ল'জী ব্যাখ্যা (cgroup/cpuset কোটা মানি চলি) আৰু `LinuxClock`।
- `src/uring/abi.rs`: `io_uring` কোৰ স্টাৰক্টাৰ, ক'ষ্টেণ্ট, `op_code` আৰু ছিষ্টেম কল এন'ক্যাপচুলেশ্বন।
- `src/uring/ring.rs`: বেল মেম'ৰি মানচিত্ৰণ, ছ'বমিট আৰু কমপ্লিচন কাৰ্সাৰ অগ্ৰসৰণ।
- `src/uring/mod.rs`: `LinuxPlatform` আৰু `LinuxDriver` ইভেণ্ট ল'প অৱয়ৱ।
- `src/wake.rs`: অ'টমিক স্ফুৰিত চিহ্ন, `eventfd` আৰু বেলৰেজ বেলৰে জাগ্ৰত্ব অৱয়ৱ `LinuxWake`।
- `src/cancel.rs`: `UringOp`, `OpFuture` বাতিল পুনৰুদ্ধাৰ অৱস্থা যন্ত্ৰ আৰু টাইম-আউট প্ৰতিমুখ্য।
- `src/net.rs`: স্পাৰ্চ নিৰ্ধিত ফাইল স্ল'ট, `LinuxSock`, `UnboundSock`, `LinuxBufPool` আৰু `NetDriver`।
- `src/bufring.rs`: কোৰ-ৰেজিস্টাৰ্ড বফাৰ বেল `PbufRing` আৰু স্ল'ট পুনৰুদ্ধাৰ।
- `src/tcp.rs`: `TcpDriver`, ভেক্টৰ প্ৰাপ্ত/প্ৰেৰক আৰু `MSG_FASTOPEN` সংযোগ।
- `src/tcp_zc.rs`: প্ৰাৱল প্ৰাপ্ত, বফাৰ বেল `ENOBUFS` স্ব-উপকৰণ আৰু `SEND_ZC` শূন্য-কপাই প্ৰেৰণ।
- `src/ktls.rs`: `SOL_TLS` কি স্টাৰক্টাৰ আৰু `install_ktls_key`।
- `src/udp.rs`: `UdpDriver`, GSO/GRO নিয়ন্ত্ৰণ বাৰ্তা এনক'ড/ডিক'ড আৰু উপলব্ধ-অপ্ৰাকৃত কোৰ স্বয়ংক্ৰিয় ফেৰ'ব'ক।
- `src/uds.rs`: `UdsDriver` আৰু অপিত সংযোগ প্ৰাপ্ত ডেছক্ৰিপ্টাৰ পুনৰুদ্ধাৰ।
- `src/fs.rs`: `LinuxFile` আৰু `FsDriver` সম্পূৰ্ণ এচিংক্ৰোনছ ফাইল, ডাইৰেট'ৰি আৰু সংকলন প্ৰতিমুখ্য।
- `src/splice.rs`: পাইপ প'ল নিয়ন্ত্ৰণ আৰু `SendFileDriver`।
- `examples/wake_cancel.rs`: ক্ৰছ-থ্ৰেড জাগ্ৰত্ব, এচিংক্ৰোনছ খালী কৰণ আৰু টাইম-আউট বফাৰ পুনৰুদ্ধাৰ প্ৰদৰ্শন।

## ব্যৱহাৰ আৰু ইণ্টাফেছ

তলত প্ৰদত্ত সম্পূৰ্ণ চলাব পৰা উদাহৰণ `examples/wake_cancel.rs`-ৰ সৈতে মিলে:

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

### প্ৰাথমিক ড্ৰাইভাৰ আৰু ক্ৰছ-ক'ৰ জাগ্ৰত্ব

- `LinuxPlatform`-এ `Platform` অৱয়ৱ কৰে, `new_driver`-ৰে বৰ্তমান থ্ৰেডলৈ বন্ধ `Rc<LinuxDriver>` আৰু থ্ৰেড-আন্‌ৰ স্থানান্তৰযোগ্য `LinuxWake` সৃষ্টি কৰে।
- `LinuxDriver`-এ `IoDriver` implement কৰে (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), আৰু `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` আৰু state observation method-sমূহ প্ৰদান কৰে (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`)
- `LinuxWake`-এ `RemoteWake` অৱয়ৱ কৰে, `wake` সাধাৰণ থ্ৰেডৰ বাবে, `wake_from_core` পাকৰা থ্ৰেডে ড্ৰাইভাৰ ধাৰণ কৰিলে প্ৰাধান্যেৰে বেলৰেজ বেলৰে পোনপটীয়াকৈ পঠিয়ায়।
- `op_code`-এ অভ্যন্তৰীণ প্ৰ'বৰ `io_uring` অপাৰেচন কোড ক'ষ্টেণ্ট প্ৰকাশ কৰে।

### ট'প'ল'জী চিৰাজন আৰু ঘড়ী

- `LinuxTopo`-এ `Topology` অৱয়ৱ কৰে, ছিষ্টেম CPU, NUMA ন'ড, হাইপাৰ-থ্ৰেডিং গ্ৰুপ আৰু cpuset/cgroup সীমা পঢ়ি ক'ৰ ঐকীয়তা বন্ধ কৰে।
- `LinuxClock`-এ `Clock` অৱয়ৱ কৰে, `mono_now_ns` এককালীন নান'ছেকেণ্ড টাইমষ্টাম ঘূৰাই দিয়ে।
- `platform::IS_NATIVE`-ে বৰ্তমান বিল্ড Linux প্লেটফ'ৰ্মৰ বাবে নে নহয় তা সূচায়।

### সাধাৰণ চকিট আৰু নিৰ্ধিত ফাইল টেবিল

`net` বৈশিষ্ট্য চলাব লাগিব।

- `UnboundSock`-এ নিৰ্ধিত `io_uring` বেললৈ বন্ধ নকৰা মূল চকিট ডেছক্ৰিপ্টাৰ এন'ক্যাপচুলেট কৰে (`AsRawFd` আৰু `AsFd` অৱয়ৱ, `domain` / `sock_type` প্ৰ'ট'ক'ল পৰিয়াল আৰু প্ৰকাৰ চাবলৈ), `sock_adopt`-ৰে লক্ষ্য ক'ৰলৈ স্থানান্তৰ কৰিব পাৰি।
- `LinuxSock`-ত বিকল্প নিৰ্ধিত ফাইল স্ল'ট ইনডেক্স থাকে (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), মালিকানা বিযোজনৰ সৈতে স্বয়ংক্ৰিয়ভাৱে স্ল'ট দণ্ডন কৰি ডেছক্ৰিপ্টাৰ বন্ধ কৰে।
- `LinuxBufPool` আৰু `LinuxManagedBuf` পৃষ্ঠা এৰিনা প্ৰাচলনা-সংযুক্ত প্ৰাপ্ত বফাৰ প্ৰদান কৰে; কোৰ বফাৰ বেল ৰেজিস্ট্ৰেশ্বন সমৰ্থন (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`)।
- `LinuxDriver`-এ `NetDriver` implement কৰে (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`), আৰু fixed file table observation আৰু polling interface প্ৰদান কৰে (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`)

### TCP পৰিবহণ আৰু কোৰ এনক্ৰিপশ্বন

- `tcp` বৈশিষ্ট্য চলালে, `LinuxDriver`-এ `TcpDriver` অৱয়ৱ কৰে, য'ত `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO সংযোগ সমৰ্থন), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` আৰু `tcp_shutdown` অন্তৰ্ভুক্ত।
- `tcp` আৰু `ktls` একেলগে চলালে, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` ক'ষ্টেণ্ট আৰু `TlsCryptoInfo` স্টাৰক্টাৰ সমষ্টি প্ৰকাশ কৰা হয়, `LinuxSock`-এ প্ৰাৱল `AsKtlsFd` অৱয়ৱে কোৰলৈ প্ৰাপ্ত/প্ৰেৰক কি ইন'জেক্ট কৰিব পাৰে।

### UDP এটাই'ংগ আৰু খণ্ড সমষ্টি

`udp` বৈশিষ্ট্য চলাব লাগিব।

- `LinuxDriver`-এ `UdpDriver` অৱয়ৱ কৰে, য'ত ছিংক্ৰোনছ পৰিৱৰ্তন (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), এচিংক্ৰোনছ এক-পেকেট আৰু এটাই'ংগ প্ৰাপ্ত/প্ৰেৰক (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) তথা নন-ব্ল'কিং ফাস্ট-পথ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) অন্তৰ্ভুক্ত।
- এক-এটাই'ংগ সৰ্বাধিক 64 ডাটাগ্ৰাম, GSO এক-পেকেট পলডত সৰ্বাধিক প্ৰ'ট'ক'ল পৰিয়াল অনুসৰি IPv4 65507 বাইট / মূল IPv6 65487 বাইটলৈ সমাৱেশিত (`gso_max_seg` প্ৰ'ব বিফল হ'লে বা নিম্নমান হ'লে 1 ঘূৰাই দিয়ে); কোৰে `UDP_SEGMENT` সমৰ্থন নকৰিলে বা সীমা অতিক্ৰম ভুল হ'লে স্বয়ংক্ৰিয়ভাৱে বিভাজন কৰি বা `sendmmsg` পথলৈ সলনি কৰি প্ৰেৰণ কৰে।

### Unix ডমেইন চকিট

`uds` বৈশিষ্ট্য চলাব লাগিব।

- `LinuxDriver`-এ `UdsDriver` অৱয়ৱ কৰে, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` আৰু `uds_shutdown` প্ৰদান কৰে, পথ আৰু অ'বষ্ট্ৰেক্ট নেমছ্পেস চকিট সমৰ্থন কৰে।

### ফাইল অপাৰেচন আৰু শূন্য-কপাই প্ৰেৰণ

- `fs` feature on কৰিলে `LinuxFile` export কৰা হয় (`raw_fd` আৰু `AsRawFd`), `LinuxDriver`-এ `FsDriver` implement কৰে, `direct_supported` probe, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` আৰু `SyncMode::Barrier` ৰে `IORING_FSYNC_DATASYNC` যায়), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, আৰু `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` প্ৰদান কৰে
- `fs` আৰু `tcp` একেলগে চলালে, `LinuxDriver`-এ `SendFileDriver::send_file_raw` অৱয়ৱ কৰে, ক'ৰ-ভিতৰৰ যোৰা পাইপ ক'চ কৰি `splice`-ৰে ফাইল অংশৰ পৰা ষ্ট্ৰিমিং চকিটলৈ এচিংক্ৰোনছভাৱে স্থানান্তৰ কৰে।

### Linux-বিহীন ক্ৰছ-বিল্ড

Linux-বিহীন লক্ষ্যত ড্ৰাইভাৰ, নেটৱৰ্ক আৰু ফাইল প্ৰকাৰ প্ৰকাশ নকৰা হয়, কেৱল `LinuxError` আৰু `From<LinuxError> for io::Error` ৰক্ষা কৰা হয়, যাতে ওপৰৰ ৱ'ৰ্কস্পেছ macOS, Windows ইত্যাদি পৰিৱেশত ক্ৰছ-প্লেটফ'ৰ্ম কম্পাইল আৰু পৰীক্ষা সম্পূৰ্ণ কৰিব পাৰে।
