# hio_epoll

hio رن ٹائم کا Linux رِیڈی ٹائپ بیک اینڈ۔ یہ ایک واحد `epoll` ڈسکرپٹر کے ذریعے سِنگل کور ایونٹ لوپ برقرار رکھتا ہے، اور کراس تھریڈ وزک، ٹوپولوجی اور کلاک، سوکٹ رِیڈی مینجمنٹ، TCP، UDP، Unix ڈومین سوکٹس، فائل آپریشنز، سگنل مشاہدہ اور `sendfile` ارسال فراہم کرتا ہے۔

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) کو براہِ راست اس crate کا استعمال کیا جا سکتا ہے، یا اتوموٹک موڈ میں کورنل کی `io_uring` سپورٹ نہ ہو (جیسے 5.1 سے کم) یا کنٹینر اجازتیں محدود ہوں تو اس crate پر واپس آ سکتا ہے۔ دونوں ایک ہی سیٹ عوامی ٹائپس اور [hio_trait](https://docs.rs/hio_trait) ڈرائیور کنٹریکٹ شیئر کرتے ہیں، اوپر لیئر پروٹوکولز کو حقیقی بیک اینڈ کا احساس نہیں ہوتا۔

`epoll` عام فائلوں کو چلا نہیں سکتا؛ ڈسک سے متعلق کالز ان ڈیمانڈ شروع ہونے والی شیئرڈ ڈسک پول تھریڈ کو دی جاتی ہیں، مکمل ہونے پر ایونٹ وزک کے ساتھ ایونٹ لوپ میں واپس آتے ہیں۔

## مرکزی خصوصیات

- سِنگل ڈسکرپٹر ایونٹ لوپ: `epoll_create1` لوپ بناتا ہے، `epoll_pwait2` نانو سیکنڈ ٹائم آؤٹ کے ساتھ رِیڈی ایونٹس جمع کرتا ہے (پرانے کورنلز میں میل سیکنڈ کی `epoll_wait` پر واپسی)، ہر راؤنڈ میں زیادہ سے زیادہ 128 ایونٹس، ادھیڑے ری کلیم کے بعد 32 سلاٹ محفوظ رہتے ہیں۔
- ایج ٹرگر: سوکٹ اڈاپٹ ہوتے وقت ایک بار `EPOLLIN | EPOLLET | EPOLLRDHUP` ریڈ دلچسپی رجسٹر کی جاتی ہے، ریڈ سائیڈ ایج صرف حقیقی اسٹیٹ ٹرانزیشنز رپورٹ کرتا ہے؛ `HIO_EPOLL_ET=0` لوپ بناتے وقت لیول ٹرگر پر واپسی کر سکتا ہے۔ `EPOLLOUT` لیول ٹرگر پر برقرار رہتا ہے اور صرف لکھنے والے رُکی ہوئی حالت میں ایڈپٹ کیا جاتا ہے، تاکہ تقریباً ہمیشہ سچا رائیٹ ایبل اسٹیٹ لوپ کو سلیپ سے نہ روکے۔ ہر سوکٹ کے لیے کورنل میں رجسٹر شدہ دلچسپی موڈ ریکارڈ کیا جاتا ہے، اور صرف موڈ بدلتے وقت `EPOLL_CTL_MOD` بھیجا جاتا ہے؛ تبدیلی ناکام ہونے پر کیش شدہ رِیڈی بیٹس صاف کر دی جاتی ہیں اور ایرر اگلے ویٹ کو دیا جاتا ہے، کبھی رِیڈی سمجھا نہیں جاتا۔
- ریڈ سائیڈ رِیڈی کیش گیٹنگ: اگر ایک ریڈ بفر کیمپیسٹی سے مختصر ہو تو یہ ثابت کرتا ہے کہ سوکٹ خالی ہو چکا ہے، فوراً `RD_READY` / `RD_ASSUMED` صاف کی جاتی ہیں، اگلا ریسیپ `epoll_pwait2` پر رُکتا ہے؛ پوری ونڈو پڑھی جاوے تو کیش بیٹس برقرار رکھی جاتی ہیں، ایج ٹرگرڈ کورنل ایک ہی ریڈی ایبل اسٹیٹ کی دہری رپورٹ نہیں کرے گا، کیش بیٹس اگلے ریسیپ کو براہِ راست کورنل میں داخل ہونے دیتی ہیں اور ہمیشہ کے لیے نہیں روکتیں۔ زیرو بائٹ رزلٹ (پرید مِہِند کلائزڈ) میں بھی کیش بیٹس برقرار رہتی ہیں، بعد کے ریڈز براہِ راست 0 واپس کرتے ہیں۔ ماڈول ڈاکومنٹیشن میں یہ انوائیرینس لکھی ہے: "خالی کرنا `EAGAIN` تک یا پوری ونڈو برقرار رکھنا"۔
- رِیڈی کیش اور جینیشن ویلیڈیشن: ہینڈل شیئرڈ انجن کا [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` وراپ کرتا ہے، براہِ راست `Rc<SockReady>` رکھتا ہے، ہاٹ پاتھ کیش بیٹس پڑھتا ہے، ڈرائیور قرض نہیں لیتا اور ٹیبل نہیں چیک کرتا؛ `SockReadyTable` ہر سلاٹ کے لیے `ReadyKey` جینیشن کی تصدیق کرتا ہے، تاخیر سے پہنچنے والے کورنل ایونٹس چوٹڈ یا ری یوزڈ سلاٹس پر نہیں ہٹے گا۔
- مِہِند کلائز اور پرانے ایررز کا الگ تھالا: `EPOLLRDHUP` کو `RD_EOF` کے طور پر نوٹ کیا جاتا ہے، جو صرف پرید کی رائیٹ سائیڈ بند ہونے کی علامت ہے، رائیٹ ویٹ کو نہیں جگاتا؛ `WouldBlock` ملنے پر کیش بیٹس اور پرانے `RD_ERR` کو صاف کر دیا جاتا ہے، ابھی بھی موجود ایرر اگلے `EPOLLERR` میں رپورٹ ہوتا ہے۔
- بغیر سگنل سیگنڈ: `send` پاتھ میں ہمیشہ `MSG_NOSIGNAL` شامل ہوتا ہے، پرید ریسٹ ایور ایرر کے طور پر واپس آتا ہے، `SIGPIPE` پیدا نہیں ہوتا۔
- سوکٹ بسِ پولنگ: `DriverCfg.net_busy_poll_us` صفر نہ ہو تو، اڈاپٹ سوکٹس (شامل `sock_from_std_tcp` / `sock_from_std_udp`) پر ایک بار `SO_BUSY_POLL` سیٹ کیا جاتا ہے، اور کالنگ تھریڈ کے موجودہ کور کے مطابق `SO_INCOMING_CPU` سیٹ کیا جاتا ہے، تاکہ نیٹ ورک اسٹیک اس سوکٹ کے ریسیپنگ پیکٹس کے سافٹ انٹرپٹس کو اسی کور پر برقرار رکھے۔ کورنل کسی بھی آپشن کی سپورٹ نہ کرے یا مسترد کرے تو صرف ڈیفالٹ انٹرپٹ پاتھ برقرار رہتا ہے، اڈاپٹیشن پھر بھی کامیاب ہوتی ہے۔
- کراس تھریڈ وزک: `EpollWake` `eventfd` اور شیئرڈ `AwakeFlag` سے مل کر بنتا ہے۔ ٹارگٹ لوپ چل رہا ہو تو صرف فلگ سیٹ کی جاتی ہے، صرف تب جب ٹارگٹ سلیپ کرنے والا ہو کانٹر لکھا جاتا ہے؛ لوپ بند ہونے کے بعد وزک ایک ناپ ہوتا ہے۔
- صاف راؤنڈ صفر قرض: سگنل ڈیفنس اسٹیٹ `EpollDriver` پر کیش ہوتی ہے، کوئی لیسنر نہ ہو تو پورا راؤنڈ سگنل اسٹیٹ قرض چھوڑ دیتا ہے؛ چار تھریڈ لوکل ڈیلیڈ فری کواے پہلے ایمپٹی چیک کرتے ہیں، خالی راؤنڈ میں ناکث رفرنس ڈیگریڈیشن نہیں ہوتی اور کواے قرض نہیں لیا جاتا۔
- جینیشن سلاٹ ٹیبل ری یوز: ڈائریکٹری / پروسیس / ریو ڈسکرپٹر لیسنر اور ماؤنٹ لیسنر کے سلاٹس [hio_slab](https://docs.rs/hio_slab) کے `GenSlab` کے ذریعے متصرّف کیے جاتے ہیں، انڈیکس اور جینیشن سے O(1) لوکیشن، تاخیر سے پہنچنے والے کورنل ایونٹس چوٹڈ یا ری یوزڈ سلاٹس پر نہیں ہٹے گا۔
- شیئرڈ بیس ری یوز: [hio_posix](https://docs.rs/hio_posix) فائل تھریڈ پول اور سوکٹ اسیسٹنس فراہم کرتا ہے، [hio_linux_sys](https://docs.rs/hio_linux_sys) ٹوپولوجی، کلاک، سگنل انجن، بلک ڈائریکٹری اسکین، پروسیس اسپاؤن، شیئرڈ میموری، فائل واچنگ اور ریو ڈسکرپٹر پولنگ فراہم کرتا ہے، دونوں Linux بیک اینڈس ایک ہی امپلیمنٹیشن شیئر کرتے ہیں۔
- کورنل اندر زیرو کاپی: `fs` اور `tcp` دونوں آن ہوں تو `SendFileDriver` متعارف کیا جاتا ہے، `libc::sendfile` کے ذریعے فائل رینج کو سٹریمنگ سوکٹ میں بھیجا جاتا ہے، ایک بار میں زیادہ سے زیادہ 1 MiB، سِینڈ بفر بھر جائے تو رائیٹ ایبل رِیڈی پر رُک کر جاری رکھا جاتا ہے۔
- سنکرونڈیسٹرکشن: `EpollSock` کا `Drop` کالنگ تھریڈ میں کنسلیشن سیف انداز میں دلچسپی رجسٹریشن ہٹاتا ہے، سلاٹ واپس دیتا ہے، ڈسکرپٹر بند کرتا ہے اور رُکی ہوئی ٹاسکیں جگاتا ہے؛ `EpollFile` `Rc<OwnedFd>` کے ذریعے ڈسکرپٹر شیئر کرتا ہے، ان فلآپس میں سے ہر ایک کلون رکھتا ہے، آخری ہولڈر بند کرتا ہے۔ اوپر لیئر ڈیفالٹ `sock_drop` / `file_drop` کے ذریعے ہینڈل مسترد کر دیتا ہے، فری میں کوئی ٹاسک ڈسپچ نہیں ہوتا۔
- متبادل خصوصیت کے ٹکڑے: `net`، `tcp`، `udp`، `uds`، `fs`، `ktls`، `signal`، `shm`، `proc`، `tty`، `watch` — ہر ایک اپنی گٹے سے کنٹرول ہوتا ہے، متعلقہ ابتدائی عناصر من طلب شامل کی جاتی ہیں؛ غیر Linux ٹارگٹس پر بھی کمپائل ممکن ہے۔

## فیچر گیٹنگ

| فیچر نام     | ساتھ آن ہوتا ہے | نئی صلاحیتیں                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| ڈیفالٹ کھلی فیچر | کوئی نہیں       | `EpollPlatform`، `EpollDriver`، `EpollWake`                                                   |
| `net`      | `hio_posix/net`، `hio_reactor/net`، `hio_buf` | `UnboundSock`، `EpollSock`، `EpollBufPool`، `EpollManagedBuf`، سوکٹ تیار حالت اور `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`، `hio_posix/tcp`، `hio_reactor/tcp` | `TcpDriver` کی امپلیمنٹیشن، ویکٹر موصول و ارسال، خودمختار سائز درجے کے مطابق کرایے کے بلاک والے منیجڈ ریسیپشن |
| `udp`      | `net`، `hio_posix/udp`، `hio_reactor/udp` | `UdpDriver` کی امپلیمنٹیشن، 64 پیکٹ بیچ موصول و ارسال، ECN موصول/ارسال اور سیگمنٹڈ ارسال |
| `uds`      | `net`، `hio_posix/uds`، `hio_reactor/uds` | `UdsDriver` کی امپلیمنٹیشن، پاتھ اور ایکسٹرائکٹ نامسپیس سوکٹ |
| `fs`       | `hio_posix/fs`، `hio_linux_sys/fs`، `hio_fsblock` | `EpollFile`، `FsDriver`، `FsExtDriver`، مشترک [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) انجن |
| `ktls`     | `hio_linux_sys/ktls` | `tcp` کے ہمراہ فعال ہونے پر `EpollSock` میں `AsKtlsFd` کی امپلیمنٹیشن: `ktls_supported` پروب نتائج رپورٹ کرتا ہے، `install_ktls` `install_ktls_stream` کے ذریعے موصول/ارسال کلیدی نصب کرتا ہے |
| `signal`   | `hio_posix/signal`، `hio_linux_sys/signal` | `SignalDriver`، سیگنل ہینڈل hio_linux_sys کا `LinuxSignal` ہے |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` اور `EpollShm` |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`، `proc_spawn` اور `proc_kill` |
| `tty`      | `hio_posix/tty` | `TtyDriver` اور `EpollRawGuard` |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`، ڈائریکٹوری نگرانی، عمل خروجی کا انتظار، خام ڈیسکرپٹر انتظار اور ماؤنٹ ٹیبل نگرانی `EpollMountWatch` |

`fs` اور `tcp` دونوں آن ہوں تو، `EpollDriver` اضافی طور پر `SendFileDriver` متعارف کرتا ہے۔

## فائل لے آؤٹ

- `src/lib.rs`: ماڈول آرگنائزیشن، فیچر گیٹنگ اور crate روٹ عوامی ایکسپورٹس۔
- `src/epoll/`: `EpollPlatform`، `EpollDriver`، `epoll` ایونٹ لوپ، مشترک تیار حالت `ReactorInner`، معاون ڈریں اور `hio_slab::DeferQueue` تاخیری صف (لکھنے کی دلچسپی تبدیلی، سوکٹ/لسنر آزاد کرنا)۔
- `src/wake.rs`: `eventfd` اور `AwakeFlag` سے بنا `EpollWake`۔
- `src/net.rs`: `UnboundSock`، `EpollSock`، `EpollBufPool`، `EpollManagedBuf`، `ReactorHost` امپلیمنٹیشن، `NetDriver` / `NetStdDriver` کا شیئرڈ انجن تک فروارڈنگ، اور ریڈ سائیڈ رِیڈی کیش گیٹنگ (`note_stream_read`)۔
- `src/tcp.rs`: `TcpDriver` فروارڈنگ اور `StreamVecHost` کی `MSG_NOSIGNAL` اسکٹر سیگنڈ۔
- `src/udp.rs`: `UdpDriver` فروارڈنگ اور `UdpBatchHost` کی پیکٹ بر پیکٹ فال بیک۔
- `src/uds.rs`: `UdsDriver` فروارڈنگ؛ پاتھ اور اُبسترِکٹ نیم اسپیس شیئرڈ انجن کے ذریعے انکوڈ کی جاتی ہیں۔
- `src/fs.rs`: غیر شفاف `EpollFile` ہینڈل، `FsBlockHost` بائنڈنگ اور `FsDriver` فروارڈنگ؛ جنرل آپریشنز `hio_fsblock::op` فراہم کرتا ہے۔
- `src/fs_ext.rs`: `FsExtDriver`، اسکٹر/گتھر ریڈ/لائک، رینج لاک، لنکس اور ٹائمسٹیمپس۔
- `src/fs_bulk.rs`: hio_linux_sys کی بلک ڈائریکٹری اسکین اور وِلوم انفارمیشن کیوریے ڈسک پول کو دے کر چلائی جاتی ہیں۔
- `src/signal.rs`: `SignalDriver`، hio_linux_sys کے پروسیس لیول سگنل رجسٹری سے منسلک۔
- `src/watch.rs`: `WatchDriver` اور `GenSlab` پر مبنی ٹوکن سلاٹ ٹیبل؛ ڈائریکٹری، پروسیس ایگزٹ اور ریو ڈسکرپٹر ویٹس۔
- `src/mount.rs`: ماؤنٹ ٹیبل واچ `EpollMountWatch` اور `GenSlab` پر مبنی ویٹ سلاٹ ٹیبل۔
- `src/proc.rs`: `ProcSpawnDriver`، hio_linux_sys کی پروسیس اسپاؤن امپلیمنٹیشن سے بائنڈ۔
- `src/shm.rs`: `ShmDriver` اور `EpollShm`۔
- `src/splice.rs`: `SendFileDriver`، `libc::sendfile` کے ذریعے فائل رینج منتقلی۔
- `src/net_ext.rs`: `NetExtDriver` کی سوکٹ ٹیوننگ اور نیٹو ہینڈل ایکسپورٹ۔
- `src/uds_pass.rs`: ملٹی ڈسکرپٹر پاسنگ، `MAX_PASS_FD` اور سیگنڈ/رِسیو اسیسٹنس شیئرڈ انجن سے آتی ہیں۔
- `src/tty.rs`: ٹرمیوئل راو موڈ اور سائز ریڈ/لائک۔
- `tests/unit/`: `net.rs`، `mount.rs`، `watch.rs` اور `epoll.rs` تیار گٹے، سلٹ ٹیبل اور تاخیری صف کو احاطہ کرتے ہیں؛ انٹیگریشن ٹیسٹس `tests/` جڑ ڈائریکٹوری میں موجود ہیں۔
- ٹوپولوجی اور کلاک hio_linux_sys فراہم کرتا ہے، اس crate میں دوبارہ ایکسپورٹ نہیں ہوتیں۔

## استعمال اور انٹرفیس

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // دیگر تھریڈ EpollWake کلون کر کے wake کال کر سکتے ہیں۔
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### بنیادی ڈرائیور اور کراس تھریڈ وزک

- `EpollPlatform` `Platform` متعارف کرتا ہے: `probe_topo` hio_linux_sys کا `LinuxTopo` واپس کرتا ہے، `new_driver` موجودہ تھریڈ سے بائنڈڈ `Rc<EpollDriver>` اور کراس تھریڈ کلون ایبل `EpollWake` بناتا ہے۔ `EpollDriver::new` پرائیویٹ ہے، کنسٹرکشن یونی فیلی دروازہ سے ہوتا ہے۔
- `EpollDriver` `IoDriver` متعارف کرتا ہے: `flush_submit` (رِیڈی ماڈل میں سبمٹ کواے نہیں، اس راؤنڈ میں لوک شدہ سگنل ڈیلیوری رنڈ واپس کرتا ہے)، `submit_wait`، `reclaim_idle`، `has_dirty_reclaim`، `raw_poll_handle` (`epoll` ڈسکرپٹر واپس کرتا ہے) اور `local_wake`۔
- `EpollDriver::cfg()` کنسٹرکشن کے وقت کی `DriverCfg` واپس کرتا ہے؛ `register_aux_drain` ویک رفرنس اسیسٹنٹ ڈریئر ہک رجسٹر کرتا ہے؛ `fs` آن کرنے پر، `fs_pool_started` اور `fs_pool` بالترتیب اس لوپ کے ڈسک پول کی رپورٹ اور اسٹارٹ کرتے ہیں۔
- `EpollWake` `RemoteWake` متعارف کرتا ہے، `wake` کسی بھی تھریڈ میں کال کیا جا سکتا ہے۔ ہینڈل `new_driver` پروڈیو کرتا ہے، کلونس ایک ہی `eventfd` شیئر کرتے ہیں؛ لوپ بند ہونے کے بعد کال ایک ناپ بن جاتی ہے۔
- `hio_posix::aux::AuxDrain::drain` اس راؤنڈ میں پروسیس کی گئی انٹریوں کی تعداد واپس کرتا ہے۔ `submit_wait` سلیپ سے پہلے اور واپسی کے بعد رجسٹرڈ سارسیز کو ایک بار ڈریئیر کرتا ہے، کور تھریڈ کے ذریعے تھسٹ کی گئی انٹریوں کو ٹائمر کی انتظار نہیں کرنا پڑتا۔

### ٹوپولوجی اور کلاک

- hio_linux_sys کا `LinuxTopo` `Topology` متعارف کرتا ہے، اجازت یافتہ لوژک CPU پڑھتا ہے اور `pin_current`، `pin_verify` پیونگ فراہم کرتا ہے۔
- hio_linux_sys کا `LinuxClock` `Clock` متعارف کرتا ہے، `now_ns` مونوٹونک کلاک پڑھتا ہے؛ `mono_now_ns` اسی کلاک کے نانو سیکنڈ ٹائمسٹیم واپس کرتا ہے۔
- `platform::IS_NATIVE` ظاہر کرتا ہے کہ موجودہ بلڈ Linux پلیٹ فارم کے لیے ہے یا نہیں۔

### سوکٹس اور بفرز

`net` فیچر آن ہونے کی ضرورت ہے۔

- `UnboundSock` کسی لوپ سے منسلک نہ ہونے والے ڈسکرپٹر کو وراپ کرتا ہے، `AsRawFd` اور `AsFd` متعارف کرتا ہے، `domain`، `sock_type` سے پروٹوکول فیملی اور ٹائپ دیکھا جا سکتا ہے، اور ویلوش ٹارگٹ کور پر منتقل کیا جا سکتا ہے۔
- `EpollSock` وہ سوکٹ ہے جو لوپ نے اڈاپٹ کیا ہے، `raw_fd`، `domain`، `sock_type` اور `AsRawFd` فراہم کرتا ہے۔ یہ ٹائپ کراس تھریڈ نہیں ہو سکتا؛ بند ہونے کے بعد `raw_fd` `-1` واپس کرتا ہے۔
- `EpollBufPool` اور `EpollManagedBuf` بالترتیب [hio_buf](https://docs.rs/hio_buf) میں `ManagedBufPool` اور `ManagedBuf` کے ٹائپ ایلیس ہیں، دیگر بیک اینڈس کے ساتھ ایک ہی امپلیمنٹیشن شیئر کرتے ہیں۔
- `EpollDriver` `NetDriver` متعارف کرتا ہے: `sock_open`، `sock_adopt`، `buf_pool_new`، `sock_close` اور ڈیفالٹ `sock_drop`؛ علاوہ `NetStdDriver` متعارف کرتا ہے، `sock_from_std_tcp` اور `sock_from_std_udp` فراہم کرتا ہے۔
- نئے ڈسکرپٹرز کو یونی فیلی نان بلاکنگ اور `FD_CLOEXEC` پر سیٹ کیا جاتا ہے، اور `SockCfg` کے مطابق ایڈریس ری یوز، سیگنڈ/رِسیو بفر اور `IPV6_V6ONLY` جیسے آپشنز لاگو کیے جاتے ہیں۔

### TCP اور فائل سیگنڈ

`tcp` فیچر آن ہونے کی ضرورت ہے۔

- `EpollDriver` `TcpDriver` متعارف کرتا ہے: `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` اور `tcp_shutdown`۔
- `tcp_connect_with` پہلے عام کنکشن مکمل کرتا ہے پھر پہلا پیکٹ بھیجتا ہے؛ اسنکروئنس کنکشن رائیٹ ایبل رِیڈی کو سیگنل سمجھتا ہے، اور `SO_ERROR` سے کامیابی اور مستردی میں تمیز کرتا ہے۔
- `tcp_recv_managed` صرف کورنل کے ذریعے جمع شدہ ریڈ رِیڈی قبول کرتا ہے، ہر سوکٹ کے 3 بیٹ اڈاپٹو سائز کلاس (K1/K2/K4/K16/K64، ابتدائی K4) کے مطابق پول بلاک کِلک کرتا ہے: بلاک کیمپیسٹی پوری پڑھی جاوے تو ایک گیارہ اوپر، مسلسل مختصر ریڈز کے بعد ایک گیارہ نیچے، `EAGAIN` پر گیارہ برقرار رہتا ہے۔ ہاٹ پاتھ اب `FIONREAD` کال نہیں کرتا، اور `MSG_PEEK` سے پرانے ایج کی ری چیک کی ضرورت بھی نہیں؛ `FIONREAD` صرف `NetExtDriver::sock_fionread` عوامی صلاحیت کیری انٹرفیس کے طور پر برقرار ہے۔
- ویکٹر ریسیپ `readv` استعمال کرتا ہے، ویکٹر سیگنڈ `MSG_NOSIGNAL` کے ساتھ `sendmsg` استعمال کرتا ہے، 16 یا کم `iovec` اسٹیک پر رکھے جاتے ہیں، اس سے تجاوز پر ہیپ پر منتقل کر دیے جاتے ہیں اور `UIO_MAXIOV` کی حد میں ہوتے ہیں۔ `tcp_send_zc` `epoll` پر زیرو کاپی پاتھ نہیں رکھتا، `tcp_send` سے مماثل ہے۔
- `fs` اور `tcp` دونوں آن ہوں تو، `SendFileDriver::send_file_raw` `sendfile` کے ذریعے فائل رینج منتقل کرتا ہے؛ آفسیٹ `i64` کی رپریزینٹ ایبل رینج سے تجاوز کرے تو ایرر ملتا ہے، لمبائی باقی رپریزینٹ ایبل رینج کے مطابق ٹرکنٹ کی جاتی ہے، زیرو لمبائی ریقوسٹ براہِ راست واپس آتا ہے۔
- `ktls` فعال کرنے کے بعد، `EpollSock` کی `AsKtlsFd` امپلیمنٹیشن `ktls_supported` کے ذریعے `probe_kernel_tls` کے کیشڈ نتائج رپورٹ کرتی ہے، `install_ktls` `install_ktls_stream` کے ذریعے غیر اسٹریم ہینڈلز کی نفی کرنے کے بعد موصول/ارسال کلیدی نصب کرتا ہے؛ جب یہ خصوصیت غیر فعال ہو تو `AsKtlsFd` خالی امپلیمنٹیشن ہوتی ہے اور قابلیت بیٹ جھوٹا ہوتا ہے۔

### UDP ٹرانسفر

`udp` فیچر آن ہونے کی ضرورت ہے۔

- `EpollDriver` `UdpDriver` کی امپلیمنٹیشن کرتا ہے: ہم آہنگ ترتیب `udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`، `set_ttl`، `dont_frag_ok`؛ غیر ہم آہنگ موصول/ارسال `udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`؛ غیر بلاکنگ تیز راستہ `try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`۔
- ایک بلک کی زیادہ سے زیادہ حد 64 ڈیٹاگرام ہے۔ بلک سیگنڈ/رِسیو پہلے ایک `recvmmsg`، `sendmmsg` سے پوری بلک مکمل کرتا ہے، کورنل میں امپلیمنٹڈ نہ ہو تو پیکٹ بر پیکٹ `recvmsg`، `sendmsg` پر واپس آتا ہے۔
- `set_gro` `UDP_GRO` سیٹ کرتا ہے؛ `gso_max_seg` ایک ٹرائل سیٹ کے ذریعے `UDP_SEGMENT` سپورٹ کا پتال لگاتا ہے، ایڈریس فیملی کے مطابق پیلوڈ حد واپس کرتا ہے (IPv4 65507، IPv6 65487)، پتال ناکام یا ری سیٹ ناکام پر 1 واپس کرتا ہے؛ `udp_send_gso` زیادہ سے زیادہ 64 سگمینٹس کو ایک `UDP_SEGMENT` کے ساتھ `sendmsg` میں ملا دیتا ہے۔
- کنکٹڈ سوکٹ کا ڈیسٹِنیشن ایڈریس اڈاپٹیشن اور `udp_connect` کیش شدہ پیئر سے ویلیڈیٹ ہوتا ہے، بلک سیگنڈ میں ہر بلک کے لیے `getpeername` کال نہیں کی جاتی؛ ڈیسٹِنیشن ایڈریس میل کے پر `EISCONN` کے طور پر مسترد کیا جاتا ہے۔

### Unix ڈومین سوکٹس

`uds` فیچر آن ہونے کی ضرورت ہے۔

- `EpollDriver` `UdsDriver` متعارف کرتا ہے: `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` اور `uds_shutdown`، فائل سسٹم پاتھ اور پہلا بائٹ NUL ہونے والے اُبسترِکٹ نیمز سپورٹڈ ہیں۔
- `uds_bind` `EADDRINUSE` ملنے پر پہلے پاتھ کا پتال لگاتا ہے؛ صرف سوکٹ فائل ہونے والی اور کنکشن مسترد کرنے والی پرانی انٹریاں مسترد کر کے ری ٹرائی کی جاتی ہیں، ایکٹیو لیسنرز اور عام فائلس برقرار رہتی ہیں۔

### فائل آپریشنز

`fs` فیچر آن ہونے کی ضرورت ہے۔

- `EpollFile` `raw_fd`، `AsRawFd` اور `Debug` فراہم کرتا ہے۔ بند ہونے کے بعد `raw_fd` `-1` واپس کرتا ہے۔
- `EpollDriver` `FsDriver` متعارف کرتا ہے: `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، ڈیفالٹ `file_drop`، اور `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`۔
- `file_open` `O_DIRECT` اور کیش بند کرنے کی ہدایت سپورٹ کرتا ہے؛ پوزیشنڈ ریڈ/لائک `pread` اور `pwrite` استعمال کرتا ہے، شیئرڈ فائل کریسر کو نہیں ہلاتا؛ `file_sync` میں `SyncMode::Data` اور `Barrier` `fdatasync` سے جاتے ہیں، `Full` `fsync` سے۔
- `EpollDriver` `FsExtDriver` متعارف کرتا ہے: `file_from_raw`، `file_readv_at`، `file_writev_at`، `file_try_lock_range`، `file_unlock_range`، `fs_read_link`، `fs_symlink`، `fs_hard_link` اور `fs_set_time`۔

### سگنلز

`signal` فیچر آن ہونے کی ضرورت ہے۔

- `EpollDriver` `SignalDriver` متعارف کرتا ہے، `Cap::signal` `POSIX_SUPPORTED` ہے، اور `signal_open`، `signal_next` اور `signal_close` فراہم کرتا ہے؛ سگنل ہینڈل `hio_linux_sys::signal::LinuxSignal` ہے، `io_uring` بیک اینڈ کے ساتھ ایک ہی پروسیس لیول سگنل رجسٹریشن اور ہینڈلر شیئر کرتا ہے۔
- ڈیفنس اسٹیٹ ڈرائیور پر کیش ہوتی ہے، `signal_open` ٹر

### کراس پلیٹ فارم بلڈنگ

نان Linux ٹارگٹس میں crate کا بڈی خالی ہوتا ہے؛ ڈرائیور، نیٹ ورک، فائل اور سگنل ٹائپس موجود نہیں ہوتیں۔ اوپر لیئر ورک اسپیس اس وجہ سے macOS، Windows جیسے ماحول میں کراس پلیٹ فارم کمپلیشن اور چیکس مکمل کر سکتا ہے۔
