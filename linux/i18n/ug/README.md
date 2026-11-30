[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio ۋاقىتلىق ھېسابلاش مۇھىتىنىڭ Linux ئارقا يۈزى، بىۋاسىتە `io_uring` ئەسلى يادرۇ كۆندىرۈمىگە ئاساسەن ئىشلىتىلگەن، بىر يادرۇ ئىجرا ھالقىغا توپولوگىيە بايقىش، ئارىلاش خەتەرلەش، مۇقىملانغان ھۆججەت سلىمى، TCP، يادرۇ TLS، UDP پارتىيەلىك ئۇچۇر ۋە بۆلەك بىرلەشتۈرۈش، Unix دۆمەت ۋاسىتىسى ۋە ھۆججەت ئاسىنخرون ئاساسلىق ئېلېمېنتلارنى تەمىنلەيدۇ。

تاماملىنغان يادرۇ سورۇنلىرى قايتۇرۇلۇشقىچە بۇفېر ۋە تەسۋىر ھالىتىنى ساقلاپ تۇرىدۇ، ئادەتلىك سىستېما خىتلىرى ھېچقانداق ھالقاغا تەۋە بولمايدۇ。`hio_linux` ھالقا نۇسخىسى، يولدا بولغان سلىملار ۋە بۇفېر مۇھىتىنى بىر خىزمەت يادرۇسىغا مۇقىملاشتۇرىدۇ، پەقەت كېسىشمە خەتەرلەش قولپاسى `LinuxWake` نى كېسىشمە ھالدا ئورتاقلىشىدۇ؛ خەتەرلەش ئالدىنقى ئورتاق ئاتوملۇق ئويغانغان بەلگىسىدىن ئۆتۈپ، ئوخشاش پروگرامما خىزمەت يادرۇسى تۇيۇق ھالقىدىن تاماملىنىش ۋاقىيەسىنى بىۋاسىتە يەتكىزەلەيدۇ。

## ئاساسلىق ئالاھىدىلىكلەر

- نۆل قاتلاملىق يادرۇ كۆندىرۈمى: يوللىنىش نۆۋەتتىكى تۈركۈم، تاماملىنىش نۆۋەتتىكى تۈركۈم ۋە ئورتاق ھالقا باشلىقى يادرۇ ABI گە ئاساسەن بىر بىتلەردە تەڭشەلگەن، تىزىلما ۋاقىتتىكى چوڭلۇق ۋە ئۆرلەش دەلىلىرى بىلەن تەكشۈرۈلگەن، ئۈچىنچى تەرەپ قاتلاملىق كۈتۈپخانىسىدىن ئۆتمەيدۇ。
- قەدەم-قەدەم ئالاھىدىلىك ماسلىشىشى: ھالقا ئاكتىپلىتىش يادرۇ نۇسخىسى قوللاش دەرىجىسىگە قاراپ `EINVAL` بەلگىسىگە قايتىدۇ، ئوپېراتور كود بايقىشى ۋە ھالقا تەسۋىرى تىزىلىشى بېسىپ ئاكتىپلىنىدۇ، يوق بولسا ئومۇمىي يولغا قايتىدۇ。
- ئارىلاش يادرۇ ئارا خەتەرلەش: `LinuxWake` ئويغانغان بەلگىسى، `eventfd` ۋە نىشان ھالقا تەسۋىرىنى ساقلايدۇ؛ نىشان يادرۇ ئۇخلاۋاتقاندا سىستېما قىلىمى ئالدىنقى ئېنىقلانمايدۇ، خىزمەت يادرۇسى ئارا بۈلگۈنى `IORING_OP_MSG_RING` نۆل قولپا يەتكىزىشىنى ئىشلىتىدۇ، ئادەتلىك خىت `eventfd` غا قايتىدۇ。
- ئاسىنخرون كەچۈرۈش ۋە يەتەرسىز كۆرۈش: `OpFuture` يولدا بولغان ھالەتتە تاشلانغاندا بۇفېر مائىللىقىنى سلىم مۇھىتىغا تەۋبە قىلىپ ئاسىنخرون كەچۈرۈش نۆۋەتلىكىگە قوشىدۇ، يادرۇ كىچىك قايتۇرۇشتىن كېيىن بۇفېر رايونى، بۇفېر ھالقىدىن قارشى يول ياكى يېڭى قوبۇل قىلىش تەسۋىرىنى ئازات قىلىدۇ。
- يەككە يولۇش-كۈتۈش: ئوياتما مۇنتازا تەكشۈرۈش بىلەن ۋاقىتلىق يولۇشلار بىر يالغۇز `submit_and_wait(1, ...)` ئارقىلىق يادروغا كىرىدۇ؛ كۈتۈش ئايلىمى يولۇش ئۈچۈن قوشۇمچە بىر سىستېما چاقىرىمى سەرپ قىلمايدۇ.
- ۋاقىتلىق بۇفېرنى قايتا ئىشلىتىش: قىسىق يول ئېچىش بىلەن كىچىك پارتاقلانغان-توپلۇش مېخانىزم ئىچىدىكى `ScratchPool` نى ئورتاق ئىشلىتىدۇ؛ يول بۇفېرى بىلەن `iovec` جەدۋىلى ئايلىم بويىچە قايتا ئىشلىتىلىدۇ، بوش ۋاقىتتا ساقلاش چەكلىمىسى بويىچە تەڭشەپ قايتا يىغىلىدۇ.
- يەككە سىلوت ئىزدەش: تاماملىنىش ۋەقەلىرى بىر قېتىم `get_checked_mut` ئارقىلىق گېنېراتسىيەنى تەكشۈرۈپ سىلوتنى ئىگىلەيدۇ؛ ئەڭگە چىقىرىلغان ياكى ۋاقتى ئۆتۈپ كەتكەن تاماملىنىشلار بىۋاسىتە تاشلىنىدۇ، قايتا جەدۋەل بولمايدۇ.
- ئوخشاش ۋەقتە يېيىلىش: `LinuxFile` بىلەن `LinuxSock` بىر يادرو `Rc<OwnedFd>` نى ئورتاق ئىشلىتىدۇ، قېلىپقالغان ۋەزىپىلەر ھەر بىرى كۆچۈرمىنى تۇتىدۇ؛ `Drop` ئالدىنلىق `file_drop` / `sock_drop` ئارقىلىق چاقىرىغۇچى تېزىمدە ۋازكاچۇرۇش بىخەتەرلىكى بىلەن بوشىتىلىدۇ، تەرتىپكە ۋەزىپە قويمايدۇ.
- شەرتكە باغلىغان بوش ۋاقىت يىغىشتۇرۇش: `has_dirty_reclaim` پەقەت slab ئىچىدە قايتا يىغىلىدىغان بەت كۆرۈلگەندە، يىغىشتۇرۇش ھېكلىكى دىتالىپ قويۇلغاندا ياكى ۋاقىتلىق بۇفېر ساقلاش چەكلىمىسىدىن ئېشىپ كەتكەندەلا ھەق دەلىنىدۇ؛ شۇڭا بوش ئايلانما چەكىسىز توسۇلۇپ بولىدۇ، بوش تەۋرەش يۈز بەرمەيدۇ.
- تېزىك ئالاھىدىلىك كەسىلگۈچىلىرى: `net`، `tcp`، `udp`، `uds`، `fs`، `ktls` ھەرمۇن مۇستەقىل قاتلاملىق تىزىلما؛ Linux بولمىغان نىشانلار تېخى ئادەتلىك تىزىلما بولىدۇ، پەقەت `LinuxError` نى چىقىرىدۇ。

## ئالاھىدىلىك قاتلاملىرى

| ئالاھىدىلىك ئاتى           | بىرلىك ئاچىلىش                         | يېڭى ئىمكەنلىك                                                                                                                          |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| بۆلەك بولمىغان ئالاھىدىلىك | يوق                                    | `LinuxPlatform`، `LinuxDriver`، `LinuxWake`، `LinuxTopo`، `LinuxClock`، `LinuxError`                                                    |
| `net`                      | يوق                                    | تارقالغان مۇقىم ھۆججەت سلىم جەدۋىلى، `UnboundSock`، `LinuxSock`، `LinuxBufPool`، `LinuxManagedBuf`                                      |
| `tcp`                      | `net`                                  | `TcpDriver` ئىشلىتىلگەن، بۇفېر ھالقى باشقۇرۇلغان قوبۇل قىلىش (بۇنداق `ENOBUFS` قايتا تولۇدۇرۇش) ۋە `SEND_ZC` نۆل كۆچۈرۈش يېزىشقا قايتىش |
| `ktls`                     | يوق (`tcp` بىلەن بىرگە ئېچىلىشى كېرەك) | `SOL_TLS` / `TCP_ULP` شىفر ئورنىتىش ۋە `AsKtlsFd`                                                                                       |
| `udp`                      | `net`                                  | `UdpDriver` ئىشلىتىلگەن، 64 پاكېتلىق پارتىيەلىك ئالماشتۇرۇش، GSO/GRO بۆلەك بىرلەشتۈرۈش ۋە تۇتۇلماي تۇرۇشلۇق پۈتۈن تېز يول               |
| `uds`                      | `net`                                  | `UdsDriver` ئىشلىتىلگەن، `AF_UNIX` يول ۋە ئابستراكت ۋاسىتا ئاسىنخرون باغلىنىش ۋە قوبۇل قىلىش                                            |
| `fs`                       | يوق                                    | `LinuxFile`، `FsDriver` بېكىتىلگەن ئوقۇش-يېزىش، `O_DIRECT`، `fsync`/`fdatasync`، ئالدىن تەدىپ قىلىش ۋە مۇندىرىج باشقۇرۇش                |

`fs` بىلەن `tcp` ئىككىسىنى بىر ۋاقىتتا ئاچقاندا، `LinuxDriver` قوشۇمچە `SendFileDriver` نى ئىشلىتىدۇ، بۇرۇل مۇھىتى ئارقىلىق `splice` بىلەن ھۆججەتتىن ۋاسىتىغىچە نۆل كۆچۈرۈش يۆتكىلىشىنى تاماملايدۇ。

## ھۆججەت تەرتىپى

- `src/lib.rs`：مодۇل تەرتىپى، ئالاھىدىلىك قاتلاملىرى ۋە crate يۈزى ئومۇمىي چىقىرىش。
- `src/error.rs`：`LinuxError` ۋە `io::Error` غا ئالماشتۇرۇش。
- `src/topo.rs`：`LinuxTopo` توپولوگىيە ئانالىزى (cgroup/cpuset پۈتۈن مۇناسىۋەتلىك) ۋە `LinuxClock`。
- `src/uring/abi.rs`：`io_uring` يادرۇ قۇرۇلمىلىرى، تۇراقلىق قىممەتلەر، `op_code` ۋە سىستېما قىلىمى قاتلاملىرى。
- `src/uring/ring.rs`：ھالقا يادرو خاتىرىسى، يوللىنىش ۋە تاماملىنىش ئۇچۇر بېكىتلىرى。
- `src/uring/mod.rs`：`LinuxPlatform` ۋە `LinuxDriver` ۋاقىيە ھالقى ئىشلىتىلىشى。
- `src/wake.rs`：ئاتوملۇق ئويغانغان بەلگە، `eventfd` ۋە خەۋەر ھالقى خەتەرلەش ئىشلىتىلىشى `LinuxWake`。
- `src/cancel.rs`：`UringOp`，`OpFuture` كەچۈرۈش قايتۇرۇش ھالەت مەشىنى ۋە ۋاقىت چىقىش ئاساسلىق ئېلېمېنتلىرى。
- `src/net.rs`：تارقالغان مۇقىم ھۆججەت سلىمى، `LinuxSock`، `UnboundSock`، `LinuxBufPool` ۋە `NetDriver`。
- `src/bufring.rs`：يادرۇ تىزىلگەن بۇفېر ھالقى `PbufRing` ۋە سلىم قايتۇرۇش。
- `src/tcp.rs`：`TcpDriver`، ۋېكتورلۇق ئالماشتۇرۇش ۋە `MSG_FASTOPEN` باغلىنىش。
- `src/tcp_zc.rs`：باشقۇرۇلغان قوبۇل قىلىش، بۇفېر ھالقى `ENOBUFS` ئۆزلۈكىدىن تىزىلىشى ۋە `SEND_ZC` نۆل كۆچۈرۈش يوللىنىشى。
- `src/ktls.rs`：`SOL_TLS` شىفر قۇرۇلمىسى ۋە `install_ktls_key`。
- `src/udp.rs`：`UdpDriver`، GSO/GRO كونترول ئۇچۇر كودلاش-دېكودلاش ۋە قوللىمىدىن يادرۇ ئۆزلۈكىدىن قايتىشى。
- `src/uds.rs`：`UdsDriver` ۋە يەتەرسىز باغلىنىش قوبۇل قىلىش تەسۋىرى قايتۇرۇش。
- `src/fs.rs`：`LinuxFile` ۋە `FsDriver` تولۇق ئاسىنخرون ھۆججەت، مۇندىرىج ۋە ماسلاشتۇرۇش ئاساسلىق ئېلېمېنتلىرى。
- `src/splice.rs`：بۇرۇل مۇھىتى باشقۇرۇش ۋە `SendFileDriver`。
- `examples/wake_cancel.rs`：كېسىشمە خەتەرلەش، ئاسىنخرون بوش قىلىم ۋە ۋاقىت چىقىش بۇفېر قايتۇرۇش كۆرسىتىلىشى。

## ئىشلىتىش ۋە كۆندىرۈم

تۆۋەندىكى تولۇق ئىجرا قىلىنالايدىغان مىسال `examples/wake_cancel.rs` غا ماسلىشىدۇ:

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

### ئاساسلىق ھەرىكەتچى ۋە يادرۇ ئارا خەتەرلەش

- `LinuxPlatform` `Platform` نى ئىشلىتىدۇ، `new_driver` ئارقىلىق جىمى خىتقا باغلانغان `Rc<LinuxDriver>` ۋە كېسىشمە يوللىنىشقا بولىدىغان `LinuxWake` ھاسىل قىلىدۇ。
- `LinuxDriver` `IoDriver` نى ئەمەلىيەتلەيدۇ (`submit_wait`، `flush_submit`، `reclaim_idle`، `has_dirty_reclaim`، `local_wake`)، شۇنداقلا `nop`، `timeout_with_buf`، `submit_nop`، `submit_poll_in`، `take_slot_res` ۋە ھالەت كۆزىتىش ئۇسۇللىرىنى (`setup_flag`، `feat_flag`، `supports_op`، `ring_registered`، `no_iowait`، `live_slot_cnt`، `live_page_cnt`، `msg_wake_cnt`، `event_wake_cnt`) تەمىنلايدۇ.
- `LinuxWake` `RemoteWake` نى ئىشلىتىدۇ، `wake` ئادەتلىك خىتلار ئۈچۈن، `wake_from_core` چاقىرىۋالغان خىت ھەرىكەتچىنى ئېگە تۇرغاندا ئالدىنقى خەۋەر ھالقى بىۋاسىتە يەتكىزىشىنى قوللىنىدۇ。
- `op_code` ئىچكى سىناشلاردا ئىشلىتىلگەن `io_uring` ئوپېراتور كود تۇراقلىق قىممەتلىرىنى كۆرسىتىدۇ。

### توپولوگىيە بايقىش ۋە ۋاقىت

- `LinuxTopo` `Topology` نى ئىشلىتىدۇ، سىستېما CPU، NUMA تۈگۈنلىرى، ھېپېر-خىت گۇرۇپپىلىرى ۋە cpuset/cgroup چەكلىمىلىرىنى ئوقۇپ يادرۇ ماسلىشىش باغلىنىشىنى تەمىنلەيدۇ。
- `LinuxClock` `Clock` نى ئىشلىتىدۇ، `mono_now_ns` مونوتون نانوسېكۇنت ۋاقىت بەلگىسىنى قايتۇرىدۇ。
- `platform::IS_NATIVE` ھازىرقى تىزىلما Linux پلاتفورمىسىغا قاراپ يۆنىلگەن يوقنى كۆرسىتىدۇ。

### ئومۇمىي ۋاسىتا ۋە مۇقىم ھۆججەت جەدۋىلى

`net` ئالاھىدىلىكىنى ئېچىش كېرەك。

- `UnboundSock` بەلگىلەنگەن `io_uring` ھالقىغا باغلانمىغان تۆۋەن ۋاسىتا تەسۋىرىنى ئوراپ قويدۇ (`AsRawFd` ۋە `AsFd` نى ئىشلىتىدۇ، `domain` / `sock_type` پروتوكول ئائىلىسى ۋە تۈرىنى كۆرسىتىدۇ)، `sock_adopt` ئارقىلىق نىشان يادرۇغا يۆتكىلىدۇ。
- `LinuxSock` تاللاشقا بولىدىغان مۇقىم ھۆججەت سلىمى ئىندېكىسىنى تاقلىغان (`fixed_idx`،`raw_fd`،`detach_fd`،`domain`،`sock_type`)، مائىللىق يوقىلىشتا ئۆزلۈكىدىن سلىم تىزىلىشىنى بىكار قىلىپ تەسۋىرنى تاقايدۇ。
- `LinuxBufPool` بىلەن `LinuxManagedBuf` بەت مۇھىتى باشقۇرۇلغان قوبۇل بۇفېرىنى تەمىنلەيدۇ؛ يادرۇ بۇفېر ھالقى تىزىلىشىنى قوللايدۇ (`pbuf_active`،`enobuf_cnt`，`alloc`，`live_buf_cnt`،`live_arena_cnt`，`mapped_byte_cnt`，`buf_cap`，`buf_len`)。
- `LinuxDriver` `NetDriver` نى ئەمەلىيەتلەيدۇ (`sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new`، `sock_close`، ئالدىنلىق `sock_drop`)، شۇنداقلا مۇقىم ھۆججەت جەدۋىلى كۆزىتىش بىلەن مۇنتازا تەكشۈرۈش ئارايۈزلىرىنى (`fixed_fd_cap`، `fixed_fd_live_cnt`، `fixed_fd_active`، `submit_poll_sock`) تەمىنلايدۇ.

### TCP يۆتكىلىش ۋە يادرۇ شىفرلاش

- `tcp` ئالاھىدىلىكى ئېچىلغاندا، `LinuxDriver` `TcpDriver` نى ئىشلىتىدۇ، بۇنداق `tcp_bind`，`tcp_listen`，`tcp_local_addr`，`tcp_peer_addr`،`tcp_set_nodelay`，`tcp_accept_unbound`，`tcp_connect`，`tcp_connect_with` (TFO باغلىنىشنى قوللايدۇ)،`tcp_recv`،`tcp_recv_managed`，`tcp_recv_vec`，`tcp_send`，`tcp_send_zc`，`tcp_send_vec` ۋە `tcp_shutdown` كىرىدۇ。
- `tcp` بىلەن `ktls` ئىككىسى بىر ۋاقىتتا ئېچىلغاندا، `install_ktls_key`، `SOL_TLS`، `TCP_ULP`، `TLS_TX`/`TLS_RX`، `TLS_1_2_VERSION`/`TLS_1_3_VERSION`، `TLS_CIPHER_*` تۇراقلىق قىممەتلىرى ۋە `TlsCryptoInfo` قاتارلىق قۇرۇلمىلار چىقىرىلىدۇ، `LinuxSock` قوللىنىشقا بولىدىغان `AsKtlsFd` ئىشلىتىش ئارقىلىق يادرۇغا يوللاش-قوبۇل شىفرىنى كىرگۈزەلەيدۇ。

### UDP پارتىيەلىك ئۇچۇر ۋە بۆلەك بىرلەشتۈرۈش

`udp` ئالاھىدىلىكىنى ئېچىش كېرەك。

- `LinuxDriver` `UdpDriver` نى ئىشلىتىدۇ، بۇنداق سىنخرون تەڭشەش (`udp_bind`،`udp_connect`，`udp_local_addr`，`set_gro`،`gso_max_seg`，`set_tos_ecn`)، ئاسىنخرون يالغۇز پاكېت ۋە پارتىيەلىك ئالماشتۇرۇش (`udp_recv_from`，`udp_send_to`，`udp_recv_batch`，`udp_send_batch`，`udp_send_gso`) ۋە تۇتۇلماي تۇرۇشلۇق تېز يول (`try_recv_from`،`try_send_to`，`try_recv_batch`،`try_send_batch`，`try_send_gso`) كىرىدۇ。
- بىر پارتىيە يۇقىرى چەك 64 ئادىس، GSO يالغۇز پاكېت يۈك يۇقىرى چەكى پروتوكول ئائىلىسىگە قاراپ IPv4 65507 بىت / ۋاتتان IPv6 65487 بىت گە يىغىلىدۇ (`gso_max_seg` سىناق مەغلۇپ بولسا ياكى تۆۋەنلىتىلگەندىن كېيىن 1 قايتۇرىدۇ)؛ يادرۇ `UDP_SEGMENT` نى قوللانمىسا ياكى چەككە ئاشقاندا ئۆزلۈكىدىن بۆلۈپ ياكى `sendmmsg` يولىدىن يوللىنىدۇ。

### Unix دۆمەت ۋاسىتىسى

`uds` ئالاھىدىلىكىنى ئېچىش كېرەك。

- `LinuxDriver` `UdsDriver` نى ئىشلىتىدۇ، `uds_bind`،`uds_listen`，`uds_accept_unbound`،`uds_connect`，`uds_recv`，`uds_send` ۋە `uds_shutdown` نى تەمىنلەيدۇ، يول ۋە ئابستراكت ناملاش مەيدانى ۋاسىتىلىرىنى قوللايدۇ。

### ھۆججەت ئوپېراتسىيىسى ۋە نۆل كۆچۈرۈش يوللاش

- `fs` ئالاھىدىلىكى ئېچىلغاندىن كېيىن `LinuxFile` (`raw_fd` ۋە `AsRawFd`) چىقىرىلىدۇ؛ `LinuxDriver` `FsDriver` نى ئەمەلىيەتلەيدۇ، `direct_supported` تەكشۈرۈش، `file_open`، `file_read_at`، `file_write_at`، `file_sync` (`SyncMode::Data` ۋە `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` دىن ئۆتىدۇ)، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، ئالدىنلىق `file_drop`، شۇنداقلا `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir` نى تەمىنلايدۇ.
- `fs` بىلەن `tcp` ئىككىسى بىر ۋاقىتتا ئېچىلغاندا، `LinuxDriver` `SendFileDriver::send_file_raw` نى ئىشلىتىدۇ، يادرۇ ئىچىدە جۈپ بۇرۇللارنى ۋاقىت ھەۋپىدە ساقلاپ، `splice` ئارقىلىق ھۆججەت دائىرىسىنى ئاقىم ۋاسىتىسىگە ئاسىنخرون يۆتكەيدۇ。

### Linux بولمىغان كېسىشمە تىزىلما

Linux بولمىغان نىشانلاردا ھەرىكەتچى، تور ۋە ھۆججەت تۈرلىرى چىقىرىلمايدۇ، پەقەت `LinuxError` ۋە `From<LinuxError> for io::Error` ساقلىنىدۇ، يۇقىرى قاتلام ئىش رايونى macOS، Windows قاتارلىق مۇھىتلاردا كېسىشمە تىزىلما ۋە تەكشۈرۈشنى تاماملىي ئالايدۇ。
