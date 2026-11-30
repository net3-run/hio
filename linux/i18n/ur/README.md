[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio رن ٹائم کا Linux بیک اینڈ، جو براہِ راست `io_uring` ابتدائی کورنل انٹرفیس پر مبنی ہے؛ اس میں سنگل کور ایگزیکشن لوپ کے لیے ٹوپولوجی ڈٹیکشن، ہائبرڈ ویک، فکسڈ فائل سلاٹ، TCP، کورنل TLS، UDP بیچ پروسیسنگ اور سیکمنٹ اگریگیشن، Unix ڈومین ساکٹس اور فائل ایسینکرنس پرائمیری شامل ہیں۔

کمپلیشن ٹائپ کورنل ریکویسٹس واپسی سے پہلے بافرز اور ڈیسکرپٹر اسٹیٹ کو مسلسل دھماتے رہتے ہیں، جبکہ عام سسٹم تھریڈز کوئی بھی رِنگ سے منسوب نہیں ہوتے۔ `hio_linux` رِنگ انسیلز، ان-ٹرانزٹ سلاٹس اور بافر پول کو ایک واحد ورکنگ کور پر فکس کرتا ہے، اور صرف کراس تھریڈ شیریڈ ویک ہینڈل `LinuxWake` کو شیئر کرتا ہے؛ ویک پروسیسنگ میں مشترکہ ایٹومک آوارن اسٹیٹ فلیگ کو ترجیح دی جاتی ہے، اور اسی پروسیس کے ورکنگ کورز براہِ راست میسج رِنگ کے ذریعے کمپلیشن ایونٹس ڈیلیور کر سکتے ہیں۔

## بنیادی خصوصیات

- صفر انکیپسل کورنل انٹرفیس: سبمٹ کویو ائٹمز، کمپلیشن کویو ائٹمز اور شیئرڈ رِنگ ہیڈرز کو کورنل ABI کے مطابق بائٹ-ڈی-بائٹ میپ کیا جاتا ہے، کمپائل ٹائم سائز اور آفیسٹ ایسرنشنز سے تصدیق کی جاتی ہے، کوئی تھرڈ پارٹی انکیپسل لائبریری استعمال نہیں ہوتی۔
- تدریجی فیچر نیگوشیشن: رِنگ انیشلائزیشن کورنل ورژن کے سپورٹ لیول کے مطابق `EINVAL` فلیگز کو ریگرید کرتا ہے؛ آپریٹر کوڈ پروبنگ اور رِنگ ڈیسکرپٹر رجسٹریشن دونوں کے لیے ممکن حد تک اکتیویٹ کی کوشش کی جاتی ہے اور موجودگی نہ ہونے پر جنرل پاتھ پر فول بیک ہوتی ہے۔
- ہائبرڈ کراس کور ویک: `LinuxWake` میں آوارن اسٹیٹ فلیگ، `eventfd` اور ٹارگٹ رِنگ ڈیسکرپٹر ہوتے ہیں؛ جب ٹارگٹ کور سلپ میں نہ ہو تو کوئی سسٹم کل نہیں ہوتی، کراس ورکنگ کور پر ترجیح `IORING_OP_MSG_RING` زیرو ہینڈل ڈیلیوری کو دی جاتی ہے، اور عام تھریڈز `eventfd` پر فول بیک کرتے ہیں۔
- ایسینکرنس کنسل اور اورفان ریکوری: `OpFuture` جب ان-ٹرانزٹ اسٹیٹ میں چھوڑا جائے تو بافر آونرزپ کو سلاٹ کنٹیکسٹ میں منتقل کرتا ہے اور ایسینکرنس کنسل کو کویو میں رکھتا ہے؛ کورنل کی تاخیر سے واپسی کے بعد بافرز، بافر رِنگ کے قرض شدہ بلاکس یا نئے وصول شدہ ڈیسکرپٹرز آزاد کیے جاتے ہیں۔
- واحد جمع انتظار: بیدارکنی پولنگ اور مرحلہ وار جمع اسی `submit_and_wait(1, ...)` کے ذریعے کرنل میں داخل ہوتے ہیں، انتظار کا دور اب جمع کے لیے ایک اضافی سسٹم کال کی قیمت نہیں دیتا۔
- عارضی بفر کی از سرِ نو استعمال: مختصر راستے کھولنا اور چھوٹا اسکیٹر-گتھر ڈرائیو کے اندر `ScratchPool` کا اشتراک کرتے ہیں، راستے بفر اور `iovec` جدول دور کے ساتھ از سرِ نو استعمال ہوتے ہیں، سستی میں رِٹینشن حد کے مطابق ٹھوٹ بازیابی کی جاتی ہے۔
- واحد سلاٹ تلاش: مکمل واقعہ ایک `get_checked_mut` سے ایک ساتھ جنریشن کی تصدیق کرتا ہے اور سلاٹ حاصل کرتا ہے، خارج شدہ یا گزرے مکملیات کو براہِ راست پھینک دیا جاتا ہے، دوبارہ جدول نہیں دیکھا جاتا۔
- مزامنہ تحلیل: `LinuxFile` اور `LinuxSock` ایک کور `Rc<OwnedFd>` کا اشتراک کرتے ہیں، زیرِ عمل آپریشنز میں سے ہر ایک کلون رکھتا ہے؛ `Drop` ڈیفالٹ `file_drop` / `sock_drop` کے ذریعے کالنگ تھریڈ میں منسوخی کے محفوظ طریقے سے آزاد کرتا ہے، ٹاسک قطار نہیں لگاتا۔
- مشروط سستی بازیابی: `has_dirty_reclaim` صرف اس وقت سچ کیا جاتا ہے جب slab میں قابلِ بازیابی صفحے ہوں، بازیابی ہک رجسٹرڈ ہو، یا مرحلہ وار بفر رِٹینشن حد سے بڑھ جائے، اسی لیے سستی لوپ لامحدود وقت تک بلاک ہو سکتا ہے بغیر پھینے کے۔
- اوریٹھوگنل فیچر سلٹسز: `net`، `tcp`، `udp`، `uds`، `fs`، `ktls` ہر ایک اپنی الگ گیت کنگ کمپائلیشن کرتا ہے؛ غیر Linux ٹارگٹس پر بھی نارمل کمپائلیشن ممکن ہے، صرف `LinuxError` ایکسپورٹ کیا جاتا ہے۔

## فیچر گیت کنگ

| فیچر نام         | ساتھ فعال ہونے والا                        | نئی صلاحیتیں                                                                                                     |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| ڈیفالٹ خالی فیچر | کوئی نہیں                                  | `LinuxPlatform`، `LinuxDriver`، `LinuxWake`، `LinuxTopo`، `LinuxClock`، `LinuxError`                             |
| `net`            | کوئی نہیں                                  | سکیور فکسڈ فائل سلاٹ ٹیبل، `UnboundSock`، `LinuxSock`، `LinuxBufPool`، `LinuxManagedBuf`                         |
| `tcp`            | `net`                                      | `TcpDriver` نفاذ، بافر رِنگ مانٹیڈ ریسیپٹ (شامل `ENOBUFS` ری پلیسمنٹ) اور `SEND_ZC` زیرو کاپی رائیٹ فول بیک      |
| `ktls`           | کوئی نہیں (`tcp` بھی ساتھ فعال ہونا ضروری) | `SOL_TLS` / `TCP_ULP` کیز انسٹالیشن اور `AsKtlsFd`                                                               |
| `udp`            | `net`                                      | `UdpDriver` نفاذ، 64 پیکیٹ بیچ سنڈ/ریسیو، GSO/GRO سیکمنٹ اگریگیشن اور نان-بلاکنگ برسٹ فاسٹ پاتھ                  |
| `uds`            | `net`                                      | `UdsDriver` نفاذ، `AF_UNIX` پاتھ اور ایبسٹریکٹ ساکٹس کے ایسینکرنس کنیکٹ/ریسیو/سنڈ                                |
| `fs`             | کوئی نہیں                                  | `LinuxFile`، `FsDriver` پوائنٹ رائیڈ/رائیٹ، `O_DIRECT`، `fsync`/`fdatasync`، پری-الائیکشن اور ڈائریکٹوری مینجمنٹ |

جب `fs` اور `tcp` دونوں ایک ساتھ فعال ہوں، تو `LinuxDriver` اضافی طور پر `SendFileDriver` نافذ کرتا ہے، جو پائپ پول کے ذریعے `splice` کے استعمال سے فائل سے ساکٹ تک زیرو کاپی ٹرانسفر مکمل کرتا ہے۔

## فائل لائوٹ

- `src/lib.rs`: ماڈیول آرگنائزیشن، فیچر گیت کنگ اور crate روٹ پبلک ایکسپورٹس۔
- `src/error.rs`: `LinuxError` اور `io::Error` تک کی کنورژن۔
- `src/topo.rs`: `LinuxTopo` ٹوپولوجی پارسنگ (cgroup/cpuset کوٹے کے مطابق) اور `LinuxClock`۔
- `src/uring/abi.rs`: `io_uring` کورنل سٹرکچرز، کانسٹنٹس، `op_code` اور سسٹم کل انکیپسیولنٹیشن۔
- `src/uring/ring.rs`: رِنگ میموری میپنگ، سبمٹ اور کمپلیشن کیورسر پروگیشن۔
- `src/uring/mod.rs`: `LinuxPlatform` اور `LinuxDriver` ایونٹ لوپ امپلیمنٹیشن۔
- `src/wake.rs`: ایٹومک آوارن اسٹیٹ فلیگ، `eventfd` اور میسج رِنگ ویک امپلیمنٹیشن `LinuxWake`۔
- `src/cancel.rs`: `UringOp`، `OpFuture` کنسل/ریکوری اسٹیٹ مشین اور ٹائم آؤٹ پرائمیری۔
- `src/net.rs`: سکیور فکسڈ فائل سلاٹس، `LinuxSock`، `UnboundSock`، `LinuxBufPool` اور `NetDriver`۔
- `src/bufring.rs`: کورنل رجسٹرڈ بافر رِنگ `PbufRing` اور سلاٹ ریکوری۔
- `src/tcp.rs`: `TcpDriver`، ویکٹرل سینڈ/ریسیو اور `MSG_FASTOPEN` کنیکٹ۔
- `src/tcp_zc.rs`: مانٹیڈ ریسیپٹ، بافر رِنگ `ENOBUFS` سیل-ہیلنگ اور `SEND_ZC` زیرو کاپی سینڈ۔
- `src/ktls.rs`: `SOL_TLS` کیز سٹرکچرز اور `install_ktls_key`۔
- `src/udp.rs`: `UdpDriver`، GSO/GRO کنٹرول میسجز کوڈ/انکوڈ اور ان-ایبل کورنل کے لیے اٹو ٹک فول بیک۔
- `src/uds.rs`: `UdsDriver` اور اورفان کنکشن ریسیپٹ ڈیسکرپٹر ریکوری۔
- `src/fs.rs`: `LinuxFile` اور `FsDriver` مکمل ایسینکرنس فائل، ڈائریکٹوری اور سنکرونائزیشن پرائمیری۔
- `src/splice.rs`: پائپ پول مینجمنٹ اور `SendFileDriver`۔
- `examples/wake_cancel.rs`: کراس تھریڈ ویک، ایسینکرنس ناپ اور ٹائم آؤٹ بافر ریٹرن کا ڈیمو۔

## استعمال اور انٹرفیس

ذیل میں مکمل چلنے والا نمونہ `examples/wake_cancel.rs` کے مطابق ہے:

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

### بنیادی ڈرائیور اور کراس کور ویک

- `LinuxPlatform` `Platform` نافذ کرتا ہے، `new_driver` کے ذریعے موجودہ تھریڈ سے بائنڈ شدہ `Rc<LinuxDriver>` اور کراس تھریڈ پاس ہونے والا `LinuxWake` تخلیق ہوتا ہے۔
- `LinuxDriver` `IoDriver` (`submit_wait`، `flush_submit`، `reclaim_idle`، `has_dirty_reclaim`، `local_wake`) پر عمل کرتا ہے، اور `nop`، `timeout_with_buf`، `submit_nop`، `submit_poll_in`، `take_slot_res` اور حالت مشاہدہ طریقے (`setup_flag`، `feat_flag`، `supports_op`، `ring_registered`، `no_iowait`، `live_slot_cnt`، `live_page_cnt`، `msg_wake_cnt`، `event_wake_cnt`) فراہم کرتا ہے۔
- `LinuxWake` `RemoteWake` نافذ کرتا ہے؛ `wake` عام تھریڈز کے لیے ہے، اور `wake_from_core` وہ وقت جب کالنگ تھریڈ ڈرائیور دھماتا ہو، تو ترجیح میسج رِنگ ڈائریکٹ ڈیلیوری کو دی جاتی ہے۔
- `op_code` اندرونی پروبنز میں استعمال ہونے والے `io_uring` آپریٹر کوڈ کانسٹنٹس کو ایکسپوز کرتا ہے۔

### ٹوپولوجی ڈٹیکشن اور کلاک

- `LinuxTopo` `Topology` نافذ کرتا ہے، سسٹم CPU، NUMA نوڈس، ہائپر تھریڈنگ گروپس اور cpuset/cgroup لمٹس پڑتا ہے اور کور ایفائنٹی بائنڈنگ فراہم کرتا ہے۔
- `LinuxClock` `Clock` نافذ کرتا ہے؛ `mono_now_ns` مونوٹونک نینو سیکنڈ ٹائم اسٹیمپ واپس کرتا ہے۔
- `platform::IS_NATIVE` ظاہر کرتا ہے کہ موجودہ بلڈ Linux پلیٹ فارم کے لیے ہے یا نہیں۔

### جنرل ساکٹس اور فکسڈ فائل ٹیبل

اس کے لیے `net` فیچر فعال ہونا ضروری ہے۔

- `UnboundSock` اس بنیادی ساکٹ ڈیسکرپٹر کو انویپسُل کرتا ہے جو کسی مخصوص `io_uring` رِنگ سے بائنڈ نہیں (`AsRawFd` اور `AsFd` نافذ کرتا ہے، `domain` / `sock_type` سے پروٹوکول فیملی اور ٹائپ دیکھا جا سکتا ہے)؛ `sock_adopt` کے ذریعے ٹارگٹ کور پر منتقل کیا جا سکتا ہے۔
- `LinuxSock` کو اختیاری فکسڈ فائل سلاٹ انڈیکس ملا ہوتا ہے (`fixed_idx`、`raw_fd`、`detach_fd`、`domain`、`sock_type`)؛ آونرزپ ڈسٹرکشن پر سلاٹ خودکار طور پر ڈی رجسٹرڈ ہوتا ہے اور ڈیسکرپٹر بند ہو جاتا ہے۔
- `LinuxBufPool` اور `LinuxManagedBuf` پیج ایرینا مینجمنٹ کے ذریعے ریسیپٹ بافرز فراہم کرتے ہیں؛ کورنل بافر رِنگ رجسٹریشن سپورٹ ہے (`pbuf_active`、`enobuf_cnt`、`alloc`、`live_buf_cnt`、`live_arena_cnt`、`mapped_byte_cnt`、`buf_cap`、`buf_len`)۔
- `LinuxDriver` `NetDriver` (`sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new`، `sock_close`، ڈیفالٹ `sock_drop`) پر عمل کرتا ہے، اور مقررہ فائل جدول مشاہدہ اور پولنگ انٹرفیس (`fixed_fd_cap`، `fixed_fd_live_cnt`، `fixed_fd_active`، `submit_poll_sock`) فراہم کرتا ہے۔

### TCP ٹرانسفر اور کورنل انکرپشن

- `tcp` فیچر فعال ہونے کے بعد، `LinuxDriver` `TcpDriver` نافذ کرتا ہے، جس میں `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with` (TFO کنیکٹ سپورٹ کے ساتھ)、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` اور `tcp_shutdown` شامل ہیں۔
- جب `tcp` اور `ktls` دونوں ساتھ فعال ہوں، تو `install_ktls_key`、`SOL_TLS`、`TCP_ULP`、`TLS_TX`/`TLS_RX`、`TLS_1_2_VERSION`/`TLS_1_3_VERSION`、`TLS_CIPHER_*` کانسٹنٹس اور `TlsCryptoInfo` سیریز سٹرکچرز ایکسپورٹ کیے جاتے ہیں؛ `LinuxSock` `AsKtlsFd` امپلیمنٹیشن کے ذریعے کورنل میں سینڈ/ریسیو کیز انجیکٹ کرنے کی سہولت فراہم کرتا ہے۔

### UDP بیچ پروسیسنگ اور سیکمنٹ اگریگیشن

اس کے لیے `udp` فیچر فعال ہونا ضروری ہے۔

- `LinuxDriver` `UdpDriver` نافذ کرتا ہے، جس میں سنکرونس کنفیگوریشن (`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`)، ایسینکرنس سنگل پیکیٹ اور بیچ سینڈ/ریسیو (`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`) اور نان-بلاکنگ فاسٹ پاتھ (`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`) شامل ہیں۔
- ایک بیچ کی زیادہ سے زیادہ حد 64 ڈیٹا گرامز ہے؛ GSO سنگل پیکیٹ لوڈ لمٹ پروٹوکول فیملی کے مطابق IPv4 کے لیے 65507 بائٹ / نیٹیو IPv6 کے لیے 65487 بائٹ تک محدود ہے (`gso_max_seg` پروبن فیل یا ڈیگریڈ ہونے پر 1 واپس آتا ہے)؛ اگر کورنل `UDP_SEGMENT` سپورٹ نہ کرے یا اوور لیمٹ ایرر آئے تو خودکار طور پر سیگمنٹیشن یا `sendmmsg` پاتھ پر سوئچ ہو کر سینڈ کیا جاتا ہے۔

### Unix ڈومین ساکٹس

اس کے لیے `uds` فیچر فعال ہونا ضروری ہے۔

- `LinuxDriver` `UdsDriver` نافذ کرتا ہے، جس میں `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` اور `uds_shutdown` شامل ہیں؛ پاتھ اور ایبسٹریکٹ نیمنگ اسپیس ساکٹس دونوں سپورٹڈ ہیں۔

### فائل آپریشنز اور زیرو کاپی سینڈ

- `fs` فیچر آن کرنے پر `LinuxFile` (`raw_fd` اور `AsRawFd`) ایکسپورٹ ہوتا ہے، `LinuxDriver` `FsDriver` پر عمل کرتا ہے، `direct_supported` پروب، `file_open`، `file_read_at`، `file_write_at`، `file_sync` (`SyncMode::Data` اور `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` کے ذریعے جاتے ہیں)، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، ڈیفالٹ `file_drop`، اور `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir` فراہم کرتا ہے۔
- جب `fs` اور `tcp` دونوں ساتھ فعال ہوں، تو `LinuxDriver` `SendFileDriver::send_file_raw` نافذ کرتا ہے؛ کور میں چوٹی کے پائپس کی کیشنگ کر کے `splice` کے ذریعے فائل رینج کو ایسینکرنس طور پر اسٹریمنگ ساکٹ تک منتقل کیا جاتا ہے۔

### غیر Linux کراس بلڈ

غیر Linux ٹارگٹس پر ڈرائیور، نیٹ ورکنگ اور فائل ٹائپس ایکسپورٹ نہیں کیے جاتے؛ صرف `LinuxError` اور `From<LinuxError> for io::Error` برقرار رکھے جاتے ہیں، تاکہ اوپر والی ورک اسپیس macOS، Windows وغیرہ ماحول میں کراس پلیٹ فارم کمپائلیشن اور چیک مکمل کر سکے۔
