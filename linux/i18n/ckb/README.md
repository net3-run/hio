[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

پاشکۆی Linux بۆ ڕانتایمی hio، ڕاستەوخۆ لەسەر ڕووکاری ڕەسەنی ناوەکی `io_uring` جێبەجێ کراوە، بە خولێکی جێبەجێکردنی تاکناوەکی پێشکەش دەکات: پشکنینی تۆپۆلۆژی، بەئاگابهێنانەوەی تێکەڵ، سلۆتی فایلی جێگیر، TCP، TLSی ناوەکی، پێوەکردنی UDP بە کۆمەڵ و کۆکردنەوەی پارچە، سۆکێتی دۆمەینی Unix و پریمیتیڤە ئاسینکرۆنییەکانی فایل.

داواکارییەکانی ناوەکی لە جۆری تەواوبوو پێش گەڕانەوە بەردەوام بافر و دۆخی وەسف دەگرن، لەکاتێکدا تێمە ئاساییەکانی سیستەم سەر بە هیچ بازنەیەک نین. `hio_linux` نموونەی بازنە، سلۆتی ڕۆیشتوو و حەوزی بافر لەسەر یەک ناوکی کار جێگیر دەکات، تەنها دەستکێشی بەئاگابهێنانەوەی `LinuxWake` بەسەر تێمەکاندا هاوبەش دەکات؛ بەئاگابهێنانەوە سەرەتا بە ئاڵای ئەتۆمی هۆشیاری هاوبەش ئەنجام دەدرێت، ناوکی کار لە هەمان پرۆسێس دەتوانێت ڕاستەوخۆ ڕووداوەکانی تەواوبوون لە ڕێگەی بازنەی پەیامەوە بنێرێت.

## تایبەتمەندییە سەرەکییەکان

- ڕووکاری ناوەکی بە سفر پێچانەوە: ئایتمی ڕیزێکی پێشکەشکردن، ئایتمی ڕیزێکی تەواوبوون و سەری بازنەی هاوبەش بەپێی ABIی ناوەکی بایت بە بایت ماپ دەکرێن، لە ڕێگەی دڵنیاییەکانی قەبارە و لادانی کاتی کۆمپایلەوە پشکنین دەکرێن، بەبێ تێپەڕبوون لە کتێبخانەی پێچانەوەی لایەنی سێیەم.
- گفتوگۆی تایبەتمەندیی بەرەبەرە: دەستپێکردنی بازنە بەپێی ئاستی پشتگیری وەشانی ناوەکی ئاڵای `EINVAL`ەکە دەگەڕێنێتەوە، دۆزینەوەی کۆدی کارەکتەر (opcode) و تۆمارکردنی وەسفکەری بازنە هەموو هەوڵ دەدەن چالاک بکرێن و لە کاتی نەبوونیان بەرەو ڕێگای گشتی دەگەڕێنەوە.
- بەئاگابهێنانەوەی تێکەڵی بەسەرناوەکی: `LinuxWake` ئاڵای هۆشیاری، `eventfd` و وەسفکەری بازنەی ئامانج هەڵدەگرێت؛ کاتێک ناوکی ئامانج نەخەوتووە بانگەشەی سیستەم ناکات، بەسەر ناوکی کارەکاندا سەرەتا `IORING_OP_MSG_RING` بە بێ دەستکێش دەنێرێت، تێمە ئاساییەکان بەرەو `eventfd` دەگەڕێنەوە.
- هەڵوەشاندنەوەی ئاسینکرۆنی و کۆکردنەوەی هەتیوان: کاتێک `OpFuture` لە دۆخی لە ڕێگادا فڕێ دەدرێت، خاوەندارێتی بافر دەگوازێتەوە بۆ کۆنتێکستی سلۆت و هەڵوەشاندنەوەی ئاسینکرۆنی ڕیز دەکات، دوای گەڕانەوەی دواکەوتووی ناوەکی ئەوا بافر، بلۆکی وەرگیراو لە بافرینگی بازنە یان وەسفکەری نوێ وەرگیراو ئازاد دەکات.
- چاوەڕوانی پێشکەشکردنی تاک: پۆلێنی بیدارکردن و پێشکەشکردنی کۆکراوە لەگەڵ هەمان `submit_and_wait(1, ...)`-ەوە ناو کێرنەڵ دەچن، نۆرەی چاوەڕوانی کۆڵی سیستێمێکی زیاد بۆ پێشکەشکردن نادرێتەوە.
- بەکارهێنانەوەی بۆفەری کاتی: کردنەوەی ڕێڕەوەی کورت و ڕازاندنەوە و کۆکردنەوەی بچووک لە `ScratchPool`-ی ناو دراڤر هاوبەشت دەکەن، بۆفەری ڕێڕەوە و خشتەی `iovec` لە نۆرەکاندا دووبارە بەکارهێنان دەکرێن، و لە کاتی بەتاڵیدا بە چۆڵکردن بەپێی سنووری پارێزراو ڕاکێشانەوە دەکرێن.
- گەڕانی خانەی تاک: ڕووداوی تەواوبوون لەگەڵ یەک `get_checked_mut`-دا هەمان کات تەرخانکردنی نەوە و بەدەستهێنانی خانە دەکات، تەواوبوونەکانی ڕاکراو یان گەیشتووی کۆتایی بەدوای خستە جێ دەکرێن، و دووبارە گەڕان لە خشتە ناکات.
- هەڵوەشاندنەوەی هاوکاتی: `LinuxFile` و `LinuxSock` بە `Rc<OwnedFd>`-ی تاک هاوبەشت دەکەن، کردارەکانی لەڕێگا هەر یەک کۆپی هەیە؛ `Drop` بە ڕێگای `file_drop` / `sock_drop`-ی بنەڕەتی لە هێڵی پێکار بە شێوەی ئەمن هەڵوەشاندنەوە دەکات، و ڕۆتینی ئامراز نیدەنێت.
- ڕاکێشانەوەی بەتاڵی بە مەرجی: `has_dirty_reclaim` تەنیا کاتێک لاپەڕەی ڕاکێشانەوەیی لە slab دەردەکەوێت، گۆکی ڕاکێشانەوە تۆمارکراوە، یان بۆفەری کۆکراوە سنووری پارێزراو تێپەڕاندبێت، ڕاست دەکرێتەوە؛ لوولی بەتاڵی بۆیە دەتوانێت بێسنوور ڕابگرێت بەبێ سپینکردن.
- پارچەی تایبەتمەندیی ئۆرتۆگۆناڵ: `net`、`tcp`、`udp`、`uds`、`fs`、`ktls` هەر یەکە بە سەربەخۆی بە گەیتەوە کۆمپایل دەکرێن؛ ئامانجەکانی نا-Linux هێشتا بە ئاسایی کۆمپایل دەکرێن، تەنها `LinuxError` هەناردە دەکەن.

## گەیتکردنی تایبەتمەندییەکان

| ناوی تایبەتمەندی          | کردنەوەی هاوپەیوەند                | توانای زیادکراو                                                                                                                       |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| تایبەتمەندی بەتاڵی بنەڕەت | هیچ                                | `LinuxPlatform`、`LinuxDriver`、`LinuxWake`、`LinuxTopo`、`LinuxClock`、`LinuxError`                                                  |
| `net`                     | هیچ                                | خشتەی سلۆتی فایلی جێگیر و تەنک、`UnboundSock`、`LinuxSock`、`LinuxBufPool`、`LinuxManagedBuf`                                         |
| `tcp`                     | `net`                              | جێبەجێکردنی `TcpDriver`、وەرگرتنی پاکەت بە بەڕێوەبردنی بازنەی بافر (لەگەڵ پڕکردنەوەی `ENOBUFS`) و پاشەکشەی نووسینی زیرۆکۆپی `SEND_ZC` |
| `ktls`                    | هیچ (پێویستە `tcp` لەگەڵ بکرێتەوە) | دامەزراندنی کلیلەکانی `SOL_TLS` / `TCP_ULP` و `AsKtlsFd`                                                                              |
| `udp`                     | `net`                              | جێبەجێکردنی `UdpDriver`、ناردن و وەرگرتنی کۆمەڵی 64 پاکەت、کۆکردنەوەی پارچەی GSO/GRO و ڕێگای خێرای تەقینی بێبلۆک                      |
| `uds`                     | `net`                              | جێبەجێکردنی `UdsDriver`、ڕێگای `AF_UNIX` و دروستکردنی پەیوەندی و ناردن-وەرگرتنی ئاسینکرۆنی سۆکێتی ئەبستراکت                           |
| `fs`                      | هیچ                                | `LinuxFile`、خوێندنەوە و نووسینی شوێن دیاریکراو لە `FsDriver`、`O_DIRECT`、`fsync`/`fdatasync`、پێشدیاریکردن و بەڕێوەبردنی ئێلچەر     |

کاتێک `fs` و `tcp` پێکەوە چالاک دەکرێن، `LinuxDriver` زیادەڕەو `SendFileDriver` جێبەجێ دەکات، بە یارمەتی حەوزی بۆری لە ڕێگەی `splice` گواستنەوەی زیرۆکۆپی لە فایل بۆ سۆکێت تەواو دەکات.

## ڕێکخستنی فایلەکان

- `src/lib.rs`: ڕێکخستنی مۆدیول، گەیتکردنی تایبەتمەندی و هەناردەکانی گشتیی ڕەگی crate.
- `src/error.rs`: `LinuxError` و گۆڕین بۆ `io::Error`.
- `src/topo.rs`: شیکاری تۆپۆلۆژیی `LinuxTopo` (پابەند بە quotaی cgroup/cpuset) و `LinuxClock`.
- `src/uring/abi.rs`: پێکهاتەکانی ناوەکیی `io_uring`، نەگۆڕەکان، `op_code` و پێچانەوەی بانگەشەی سیستەم.
- `src/uring/ring.rs`: ماپکردنی بیرەوەریی بازنە، پێشخستنی کرۆسۆری پێشکەشکردن و تەواوبوون.
- `src/uring/mod.rs`: جێبەجێکردنی خولی ڕووداوی `LinuxPlatform` و `LinuxDriver`.
- `src/wake.rs`: جێبەجێکردنی `LinuxWake` لە ڕێگەی ئاڵای ئەتۆمی هۆشیاری، `eventfd` و بەئاگابهێنانەوەی بازنەی پەیام.
- `src/cancel.rs`: `UringOp`، `OpFuture`، ماشینی دۆخی هەڵوەشاندنەوە و کۆکردنەوە و پریمیتیڤەکانی کاتەبەسەرچوو.
- `src/net.rs`: سلۆتی فایلی جێگیر و تەنک، `LinuxSock`، `UnboundSock`، `LinuxBufPool` و `NetDriver`.
- `src/bufring.rs`: بازنەی بافری تۆمارکراوی ناوەکی `PbufRing` و کۆکردنەوەی سلۆتەکان.
- `src/tcp.rs`: `TcpDriver`، ناردن و وەرگرتنی ڤێکتۆری و دروستکردنی پەیوەندی بە `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: وەرگرتنی پاکەتی بەڕێوەبردراو، خۆچاککردنی بازنەی بافر لە `ENOBUFS` و ناردنی زیرۆکۆپی `SEND_ZC`.
- `src/ktls.rs`: پێکهاتەی کلیلی `SOL_TLS` و `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`، کۆدکردن و کۆدکردنەوەی پەیامی کۆنترۆڵی GSO/GRO و پاشەکشەی خۆکار لە ناوەکییە نەدەستکەوتووەکان.
- `src/uds.rs`: `UdsDriver` و کۆکردنەوەی وەسفکەری وەرگرتنی پەیوەندیی هەتیوان.
- `src/fs.rs`: `LinuxFile` و کۆمەڵەی تەواوی پریمیتیڤە ئاسینکرۆنییەکانی فایل، ئێلچەر و هاوکاتکردن لە `FsDriver`.
- `src/splice.rs`: بەڕێوەبردنی حەوزی بۆری و `SendFileDriver`.
- `examples/wake_cancel.rs`: نمایشی بەئاگابهێنانەوەی بەسەر تێمەکان، کرداری بەتاڵی ئاسینکرۆنی و گەڕاندنەوەی بافری کاتەبەسەرچوو.

## بەکارهێنان و ڕووکارەکان

نموونەی تەواو و کارپێکراوی خوارەوە هاوتای `examples/wake_cancel.rs`ە:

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

### درایڤی بنەڕەتی و بەئاگابهێنانەوەی بەسەرناوەکی

- `LinuxPlatform` `Platform` جێبەجێ دەکات، لە ڕێگەی `new_driver`ەوە `Rc<LinuxDriver>`ی بەستراو بە تێمی ئێستا و `LinuxWake`ی گواستراو بەسەر تێمەکان دروست دەکات.
- `LinuxDriver` `IoDriver`-ی جێبەجێ دەکات (`submit_wait`، `flush_submit`، `reclaim_idle`، `has_dirty_reclaim`، `local_wake`)، و `nop`، `timeout_with_buf`، `submit_nop`، `submit_poll_in`، `take_slot_res` و ڕێگایەکانی چاودێری بارۆکە پەیدا دەکات (`setup_flag`، `feat_flag`، `supports_op`، `ring_registered`، `no_iowait`، `live_slot_cnt`، `live_page_cnt`، `msg_wake_cnt`، `event_wake_cnt`).
- `LinuxWake` `RemoteWake` جێبەجێ دەکات، `wake` بۆ تێمە ئاساییەکان بەکاردێت، `wake_from_core` کاتێک تێمی بانگکەر درایڤ هەڵدەگرێت سەرەتا ڕاستەوخۆ بە بازنەی پەیام دەنێرێت.
- `op_code` نەگۆڕەکانی کۆدی کرداری `io_uring` کە لە پشکنینی ناوخۆیی بەکاردێن ئاشکرا دەکات.

### پشکنینی تۆپۆلۆژی و کاتژمێر

- `LinuxTopo` `Topology` جێبەجێ دەکات، CPUی سیستەم، گرهەکانی NUMA، گرووپەکانی hyper-threading و سنوورەکانی cpuset/cgroup دەخوێنێتەوە و بەستنەوەی ناوکی بەردەست دەکات.
- `LinuxClock` `Clock` جێبەجێ دەکات، `mono_now_ns` مۆری کاتی مۆنۆتۆنی نانۆثانیەت دەگەڕێنێتەوە.
- `platform::IS_NATIVE` ئەوە دەنیشان دەدات کە بنیاتنانی ئێستا ئاراستەی پلاتفۆرمی Linuxە یان نا.

### سۆکێتی گشتی و خشتەی فایلی جێگیر

پێویستە تایبەتمەندی `net` چالاک بکرێت.

- `UnboundSock` وەسفکەری سۆکێتی بنەڕەتی کە بەستراو نییە بە بازنەیەکی دیاریکراوی `io_uring`ەوە دەپێچێتەوە (`AsRawFd` و `AsFd` جێبەجێ دەکات، `domain` / `sock_type` بنەماڵەی پرۆتۆکۆل و جۆر دەبینن)، دەتوانرێت بە `sock_adopt` بگوازرێتەوە بۆ ناوکی ئامانج.
- `LinuxSock` ئیندێکسی سلۆتی فایلی جێگیری ئارەزوومەندانە هەڵواساوە (`fixed_idx`、`raw_fd`、`detach_fd`、`domain`、`sock_type`)، لەگەڵ لەناوبردنی خاوەندارێتی بە خۆکاری سلۆتەکە دەسڕێتەوە و وەسفکەرەکە دەدەخوات.
- `LinuxBufPool` و `LinuxManagedBuf` بافری وەرگرتن بە بەڕێوەبردنی ئارێنای بنکە لەسەر لاپەڕە پێشکەش دەکەن؛ تۆمارکردنی بازنەی بافری ناوەکی پشتگیری دەکەن (`pbuf_active`、`enobuf_cnt`、`alloc`、`live_buf_cnt`、`live_arena_cnt`、`mapped_byte_cnt`、`buf_cap`、`buf_len`).
- `LinuxDriver` `NetDriver`-ی جێبەجێ دەکات (`sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new`، `sock_close`، `sock_drop`-ی بنەڕەتی)، و ڕووکاری چاودێری خشتەی فایلی جێگیر و پۆلێنگ پەیدا دەکات (`fixed_fd_cap`، `fixed_fd_live_cnt`، `fixed_fd_active`، `submit_poll_sock`).

### گواستنەوەی TCP و شێفرکردنی ناوەکی

- دوای چالاککردنی تایبەتمەندی `tcp`، `LinuxDriver` `TcpDriver` جێبەجێ دەکات، کە دەگرێتەوە `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with` (پشتگیری لە دروستکردنی پەیوەندی بە TFO دەکات)、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` و `tcp_shutdown`.
- کاتێک `tcp` و `ktls` پێکەوە چالاک دەکرێن، `install_ktls_key`、`SOL_TLS`、`TCP_ULP`、`TLS_TX`/`TLS_RX`、`TLS_1_2_VERSION`/`TLS_1_3_VERSION`、نەگۆڕەکانی `TLS_CIPHER_*` و زنجیرە پێکهاتەکانی `TlsCryptoInfo` هەناردە دەکرێن، `LinuxSock` جێبەجێکردنی بەردەست `AsKtlsFd` دابین دەکات بۆ ئەوەی کلیلەکانی ناردن و وەرگرتن بە ناوەکی بدرێت.

### پێوەکردنی کۆمەڵی UDP و کۆکردنەوەی پارچە

پێویستە تایبەتمەندی `udp` چالاک بکرێت.

- `LinuxDriver` `UdpDriver` جێبەجێ دەکات، کە ڕێکخستنی هاوکات (`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`)، ناردن و وەرگرتنی ئاسینکرۆنی تاکپاکەت و کۆمەڵ (`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`) و ڕێگای خێرای بێبلۆک (`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`) دەگرێتەوە.
- سنووری زۆرترین لە یەک کۆمەڵدا 64 داتاگرامە، سنووری بەرزترین بارسەی تاکپاکەتی GSO بەپێی بنەماڵەی پرۆتۆکۆل بۆ IPv4 65507 بایت / IPv6ی ڕەسەن 65487 بایت سنووردار دەکرێت (ئەگەر پشکنینی `gso_max_seg` شکست بێنێت یان دابەزێت 1 دەگەڕێنێتەوە)؛ کاتێک ناوەکی پشتگیری `UDP_SEGMENT` ناکات یان هەڵەی تێپەڕاندنی سنوور دەدات، خۆکارانە دابەش دەکرێت یان دەگۆڕدرێت بۆ ڕێگای ناردنی `sendmmsg`.

### سۆکێتی دۆمەینی Unix

پێویستە تایبەتمەندی `uds` چالاک بکرێت.

- `LinuxDriver` `UdsDriver` جێبەجێ دەکات، `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` و `uds_shutdown` پێشکەش دەکات، پشتگیری سۆکێتی ڕێگا و بۆشایی ناوی ئەبستراکت دەکات.

### کارکردن لەگەڵ فایل و ناردنی زیرۆکۆپی

- دوای چالاککردنی تایبەتمەندی `fs`، `LinuxFile` (`raw_fd` و `AsRawFd`) دەر دەکرێت، `LinuxDriver` `FsDriver`-ی جێبەجێ دەکات و `direct_supported`-ی شەناکتنەوە، `file_open`، `file_read_at`، `file_write_at`، `file_sync` (`SyncMode::Data` و `SyncMode::Barrier` دەڕۆن بۆ `IORING_FSYNC_DATASYNC`)، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، `file_drop`-ی بنەڕەتی، و هەروەها `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir` پەیدا دەکات.
- کاتێک `fs` و `tcp` پێکەوە چالاک دەکرێن، `LinuxDriver` `SendFileDriver::send_file_raw` جێبەجێ دەکات، جووتە بۆرییەکانی ناو ناوکی کار پاشەکەوت دەکات و لە ڕێگەی `splice`ەوە بە شێوەی ئاسینکرۆنی بەشی فایل دەگوازێتەوە بۆ سۆکێتی تەوژم.

### بنیاتنانی خاچی بۆ نا-Linux

لە ئامانجەکانی نا-Linux هیچ درایڤ، تۆڕ و جۆری فایل هەناردە ناکرێن، تەنها `LinuxError` و `From<LinuxError> for io::Error` دەهێڵرێنەوە، بۆ دڵنیابوون لەوەی کارگەی بەرەوژوور دەتوانێت لە ژینگەکانی وەک macOS، Windows و هتد کۆمپایلکردن و پشکنینی بەسەرپلاتفۆرم تەواو بکات.
