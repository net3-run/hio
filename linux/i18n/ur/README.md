# hio_linux

hio رن ٹائم کا Linux بیک اینڈ، جو `io_uring` کمپلیشن ایونٹ لوپ اور `epoll` ریڈی ایونٹ لوپ دونوں فراہم کرتا ہے؛ سینگل کور ایگزیکشن لوپ کے لیے ٹوپولوجی پروجیکشن، کراس تھریڈ ویکنگ، فکسڈ فائل سلاٹس، TCP، کئرnel TLS، UDP بچ پروسیسنگ اور سیکمنٹ اگیگریٹن، Unix ڈومین سوکیٹس اور فائل اسیںکریوس پرائمیریز فراہم کرتا ہے۔

ایک پبلش شدہ آرٹیفیکٹ رن ٹائم ماحول کی بنیاد پر بیک اینڈ خودکار انتخاب کرتا ہے: نیا کئرnel `io_uring` استعمال کرتا ہے، پرانا کئرnel یا محدود کنٹینر `epoll` پر واپس آتے ہیں۔ دونوں لوپس ایک ہی سیٹ پبلک ٹائپس شیئر کرتے ہیں؛ `LinuxDriver` اور ہر ہینڈل کمپائل ٹائم بیک اینڈ اینیومز ہیں، پروٹوکول لیول کو عملی امپلیمنٹیشن کے بارے میں جاننے کی ضرورت نہیں۔

کمپلیشن ایونٹ کئرnel درخواستیں واپس آئے بغیر بافرز اور دیسکرپٹر اسٹیٹ کو مسلسل برقرار رکھتی ہیں، عام سسٹم تھریڈز کسی بھی رنگ سے منسلک نہیں ہوتے۔ `hio_linux` رنگ انسٹانسز، ان تھریڈ سلاٹس اور بافر پولز کو ایک ورکنگ کور پر فکس کرتا ہے، صرف کراس تھریڈ شیئر ویکنگ ہینڈل `LinuxWake` شیئر کیا جاتا ہے؛ ویکنگ ترجیحی طور پر شیئرڈ اٹمک ویک فلگ سے گزرتا ہے، اسی پروسیس کے ورکنگ کور سیدھا پیج لوپ کے ذریعے کمپلیشن ایونٹس بھیج سکتے ہیں۔

## بنیادی خصوصیات

- ڈوئل بیک اینڈ خودکار ڈپٹیشن: `LinuxBackend` اتوٹامیک، فورسڈ `io_uring` اور فورسڈ `epoll` کے درمیان تمایز کرتا ہے؛ اتوٹامیک موڈ پروجیکشن نتیجے کو پروسیس لیول تھری اسٹیٹ کیش میں محفوظ کرتا ہے (نامعلوم، دستیاب، غیر دستیاب)۔ نامعلوم ہو تو پہلے `io_uring_disabled` چیک کر کے پھر عملی رنگ بناتا ہے، کامیابی پر دستیاب، کیپبلٹی ریکٹرشن پر غیر دستیاب درج؛ دستیاب ہو تو براہِ راست رنگ بناتا ہے، رن ٹائم میں غیر فعال ہو تو غیر دستیاب درج کر دیتا ہے؛ غیر دستیاب ہو تو براہِ راست `epoll` استعمال کرتا ہے۔ عارضی ریسورس کیشمنٹی صرف واپسی کرتا ہے، کیش تبدیل نہیں کرتا۔
- ناکامی پر واپسی: `io_uring_setup` `ENOSYS`، `EPERM`، `EACCES` یا `EINVAL` واپس کرے تو مستقل غیر دستیاب درج ہو کر `epoll` پر سوئچ کیا جاتا ہے؛ `io_uring_disabled=2` والا سسٹم پروجیکشن نہیں کرتا۔ عارضی کیشمنٹی کے علاوہ باقی دیگر ارٹس براہِ راست اوپر چھوڑے جاتے ہیں اور کیش نہیں ہوتے۔
- ہینڈلز بیک اینڈ کراس برائے فوری ارر: `epoll` لوپ کا سوکیٹ یا فائل `io_uring` ڈرائیور کو دینے پر `InvalidInput` ملتا ہے، اسی لوپ سے تعلق نہ رکھنے والے دیسکرپٹرز کا کوئی تعامل نہیں ہوتا۔
- صفر انکیپسل کورنل انٹرفیس: سبمٹ کویو ائٹمز، کمپلیشن کویو ائٹمز اور شیئرڈ رِنگ ہیڈرز کو کورنل ABI کے مطابق بائٹ-ڈی-بائٹ میپ کیا جاتا ہے، کمپائل ٹائم سائز اور آفیسٹ ایسرنشنز سے تصدیق کی جاتی ہے، کوئی تھرڈ پارٹی انکیپسل لائبریری استعمال نہیں ہوتی۔
- تدریجی فیچر نیگوشیشن: رِنگ انیشلائزیشن کورنل ورژن کے سپورٹ لیول کے مطابق `EINVAL` فلیگز کو ریگرید کرتا ہے؛ آپریٹر کوڈ پروبنگ اور رِنگ ڈیسکرپٹر رجسٹریشن دونوں کے لیے ممکن حد تک اکتیویٹ کی کوشش کی جاتی ہے اور موجودگی نہ ہونے پر جنرل پاتھ پر فول بیک ہوتی ہے۔
- ہائبرڈ کراس کور ویک: `LinuxWake` میں آوارن اسٹیٹ فلیگ، `eventfd` اور ٹارگٹ رِنگ ڈیسکرپٹر ہوتے ہیں؛ جب ٹارگٹ کور سلپ میں نہ ہو تو کوئی سسٹم کل نہیں ہوتی، کراس ورکنگ کور پر ترجیح `IORING_OP_MSG_RING` زیرو ہینڈل ڈیلیوری کو دی جاتی ہے، اور عام تھریڈز `eventfd` پر فول بیک کرتے ہیں۔
- ایسینکرنس کنسل اور اورفان ریکوری: `OpFuture` جب ان-ٹرانزٹ اسٹیٹ میں چھوڑا جائے تو بافر آونرزپ کو سلاٹ کنٹیکسٹ میں منتقل کرتا ہے اور ایسینکرنس کنسل کو کویو میں رکھتا ہے؛ کورنل کی تاخیر سے واپسی کے بعد بافرز، بافر رِنگ کے قرض شدہ بلاکس یا نئے وصول شدہ ڈیسکرپٹرز آزاد کیے جاتے ہیں۔
- واحد جمع انتظار: بیدارکنی پولنگ اور مرحلہ وار جمع اسی `submit_and_wait(1, ...)` کے ذریعے کرنل میں داخل ہوتے ہیں، انتظار کا دور اب جمع کے لیے ایک اضافی سسٹم کال کی قیمت نہیں دیتا۔
- عارضی بفر کی از سرِ نو استعمال: مختصر راستے کھولنا اور چھوٹا اسکیٹر-گتھر ڈرائیو کے اندر `ScratchPool` کا اشتراک کرتے ہیں، راستے بفر اور `iovec` جدول دور کے ساتھ از سرِ نو استعمال ہوتے ہیں، سستی میں رِٹینشن حد کے مطابق ٹھوٹ بازیابی کی جاتی ہے۔
- واحد سلاٹ تلاش: مکمل واقعہ ایک `get_checked_mut` سے ایک ساتھ جنریشن کی تصدیق کرتا ہے اور سلاٹ حاصل کرتا ہے، خارج شدہ یا گزرے مکملیات کو براہِ راست پھینک دیا جاتا ہے، دوبارہ جدول نہیں دیکھا جاتا۔
- مزامنہ تحلیل: `LinuxFile` اور `LinuxSock` ایک کور `Rc<OwnedFd>` کا اشتراک کرتے ہیں، زیرِ عمل آپریشنز میں سے ہر ایک کلون رکھتا ہے؛ `Drop` ڈیفالٹ `file_drop` / `sock_drop` کے ذریعے کالنگ تھریڈ میں منسوخی کے محفوظ طریقے سے آزاد کرتا ہے، ٹاسک قطار نہیں لگاتا۔
- مشروط سستی بازیابی: `has_dirty_reclaim` صرف اس وقت سچ کیا جاتا ہے جب slab میں قابلِ بازیابی صفحے ہوں، بازیابی ہک رجسٹرڈ ہو، یا مرحلہ وار بفر رِٹینشن حد سے بڑھ جائے، اسی لیے سستی لوپ لامحدود وقت تک بلاک ہو سکتا ہے بغیر پھینے کے۔
- اورٹوگونل فیچر سلائیسز: `uring`، `poll` اور `net`، `tcp`، `udp`، `uds`، `fs`، `ktls`، `signal`، `shm`، `proc`، `tty`، `watch` ہر ایک آزادانہ گٹنگ کمپائل کرتا ہے؛ غیر Linux ٹارگیٹس خالی لائبریری میں کمپائل ہوتے ہیں، اوپر لیول ورک اسپیس کی کراس پلیٹ فارم چیکس مکمل ہو سکتی ہیں۔
- ہارڈویئر اور ماحول پروجیکشن: `tune` ماڈیول `topology/core_type` اور `cpu_capacity` پڑھ کر Perf/Eff کورز میں تمایز کرتا ہے (فائل موجود نہ ہو یا قیمت نامعلوم ہو تو سب Perf سمجھا جاتا ہے)، اسی پروسیس cgroup v2 کے `cpu.max` (یا v1 `cpu,cpuacct` ماؤنٹ کے تحت `cpu.cfs_quota_us`) اسینسٹر چین سے CPU کوٹا کی نشاندہی کرتا ہے، اور ACPI پلاٹ فارم گرڈ یا بیٹری اسٹیٹ سے لو پاور موڈ کی نشاندہی کرتا ہے؛ `profile_env` نتائج کو `ProfileEnv` میں اسیمبل کرتا ہے۔ `probe_eff_cpu_li` اسی پروجیکشن کے دوران ایف سسینسی کور لسٹ دیتا ہے، `confine_eff_cpu` بلاکنگ ورکرز کو اس سیٹ پر محدود کرتا ہے، `bind_local_numa` پہلے اجازت دیے گئے کور کے NUMA نوڈ کے لیے `MPOL_PREFERRED` سیٹ کرتا ہے، ٹوپولوجی ہولڈنگ کیلے `bind_local_numa_node` نوڈ براہِ راست سیٹ کر سکتا ہے؛ کئرnel سپورٹ نہ کرے، پریشنز مگر، یا نوڈ آؤٹ آف بونڈ ہو تو `false` واپس ہوتا ہے اور ناکام نہیں ہوتا۔
- شیئرڈ Linux پرائمیریز: ٹوپولوجی، کلکس، سیگنال انجن، بچ ڈائریکٹری اسکن، پروسیس سپان، شیئرڈ میموری، فائل واچنگ اور کئرnel TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) میں منظم طور پر عملی ہیں، یہ کرٹ صرف کنٹریکٹ بائنڈنگ اور ری ایکسپورٹ کرتا ہے۔

## فیچر گیت کنگ

| فیچر نام   | متعلقہ اینبل              | نئی کیپبلٹی                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| ڈیفالٹ فیچر | `uring`، `poll`       | ڈوئل بیک اینڈ انتخاب                                                                                   |
| `uring`  | کوئی نہیں                    | `io_uring` کمپلیشن لوپ، خام رنگ آپ کوڈ `op_code`                                                  |
| `poll`   | `hio_epoll`           | `epoll` ریڈی لوپ                                                                             |
| `net`    | کوئی نہیں                    | دونوں بیک اینڈز کا شیئرڈ `UnboundSock`، `LinuxSock`، `LinuxBufPool`، `LinuxManagedBuf`؛ `io_uring` فکسڈ فائل سلاٹ ٹیبل |
| `tcp`    | `net`                 | `TcpDriver`؛ `io_uring` بافر رنگ منیجڈ رسپشن (جس میں `ENOBUFS` ری فُل شامل) اور `SEND_ZC`، `epoll` ریڈی ڈرائیون سِنڈ/رِیو   |
| `ktls`   | کوئی نہیں                    | `SOL_TLS` / `TCP_ULP` کی لیں انسٹلیشن؛ `tcp` کے ساتھ اینبل ہونے پر `LinuxSock` `AsKtlsFd` امپلیمنٹ                      |
| `udp`    | `net`                 | `UdpDriver`، 64 پیکنگ بچ سِنڈ/رِیو اور نان بلاکنگ بارسٹ فاسٹ پاتھ؛ `io_uring` کے اضافے میں GSO/GRO سیکمنٹ اگیگریٹن                   |
| `uds`    | `net`                 | `UdsDriver` امپلیمنٹیشن، `AF_UNIX` پاتھ اور اُبسٹریکٹ سوکیٹ اسیںکریوس کنیکشن/سِنڈ/رِیو                                       |
| `fs`     | کوئی نہیں                    | `LinuxFile`، `FsDriver` فکسڈ پوائنٹ ریڈ/رائیٹ، `O_DIRECT`، `fsync`/`fdatasync`، پری الائکیشن اور ڈائریکٹری مینجمنٹ            |
| `signal` | کوئی نہیں                    | `SignalDriver`، `LinuxSignal`؛ دونوں بیک اینڈز `sigaction` پراسیسر اور ویکنگ ڈیسکرپٹر سلاٹس شیئر                   |
| `shm`    | کوئی نہیں                    | `ShmDriver` اور `LinuxShm`                                                                      |
| `proc`   | کوئی نہیں                    | `ProcSpawnDriver`، `proc_spawn` اور `proc_kill`                                                  |
| `tty`    | کوئی نہیں                    | `TtyDriver` اور `LinuxRawGuard`                                                                 |
| `watch`  | کوئی نہیں                    | `WatchDriver`، ڈائریکٹری واچنگ، پروسیس ایکسٹ ویٹنگ اور خام دیسکرپٹر ویٹنگ                                           |

کم از کم `uring` یا `poll` میں سے ایک ضروری ہے، ورنہ Linux ٹارگیٹ کمپائل ناکام۔ `fs` اور `tcp` دونوں اینبل ہوں تو `LinuxDriver` اضافی طور پر `SendFileDriver` امپلیمنٹ کرتا ہے: `io_uring` پائپ پول `splice` استعمال کرتا ہے، `epoll` `sendfile` استعمال کرتا ہے۔

## فائل لائوٹ

یہ کرٹ صرف بیک اینڈ سلیکشن اور پورٹیبل ہینڈل لیول برقرار رکھتا ہے، دونوں ایونٹ لوپس کی امپلیمنٹیشن اپنی اپنی بیک اینڈ کرٹس میں ہیں۔

- `src/lib.rs`: ماڈیول آرگنائزیشن، فیچر گیت کنگ اور crate روٹ پبلک ایکسپورٹس۔
- `src/tune.rs`: P/E کور ٹائپس اور ایف سسینسی کور لسٹ، cgroup CPU کوٹا، لو پاور اسٹیٹ اور NUMA لوکل بائنڈنگ پروجیکشن۔
- `src/select/mod.rs`: `LinuxBackend` سلیکشن، ون ٹائم پروجیکشن، `LinuxDriver` / `LinuxWake` / `LinuxPlatform` اور ہینڈل اینیومز کے کنٹریکٹ فارورڈنگ۔
- `src/select/net.rs`: دونوں بیک اینڈز کا شیئرڈ `UnboundSock`، `LinuxSock`، `LinuxBufPool`، `LinuxManagedBuf`، اور `LinuxSock` کی `AsKtlsFd` کی لیں انسٹلیشن۔
- `src/select/tcp.rs`، `udp.rs`، `uds.rs`، `fs.rs`، `ext.rs`، `mount.rs`: ہر ڈرائیور کنٹریکٹ کو موجودہ بیک اینڈ کے مطابق `io_uring` یا `epoll` پر فارورڈ کرتا ہے۔
- ٹوپولوجی، کلکس، سیگنال انجن، بچ ڈائریکٹری اسکن، پروسیس سپان، شیئرڈ میموری، فائل واچنگ اور کئرnel TLS hio_linux_sys میں عملی ہیں، کرٹ روٹ صرف `LinuxTopo`، `LinuxClock`، `mono_now_ns`، `LinuxSignal`، `LinuxShm`، `LinuxDirWatch` اور kTLS انٹرفیس ری ایکسپورٹ کرتا ہے۔
- `io_uring` کمپلیشن امپلیمنٹیشن (کئرnel ABI، رنگ، کیل، ویکنگ، سوکیٹس، بافر رنگ اور فائل پرائمیریز) [hio_uring](https://docs.rs/hio_uring) میں ہے۔
- `epoll` ریڈی امپلیمنٹیشن [hio_epoll](https://docs.rs/hio_epoll) میں ہے۔
- `examples/wake_cancel.rs`: کراس تھریڈ ویک، ایسینکرنس ناپ اور ٹائم آؤٹ بافر ریٹرن کا ڈیمو۔

## استعمال اور انٹرفیس

ذیل میں مکمل چلنے والا نمونہ `examples/wake_cancel.rs` کے مطابق ہے:

```rust
//! ایک Linux ایونٹ لوپ پر مکسڈ ویکنگ، اسیںکریوس ناپ اور ٹائماؤٹ بافر ریٹرن۔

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

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// ڈیمو چلائیں۔
  pub fn run() -> io::Result<()> {
    // خام ناپ اور ٹائماؤٹ سلاٹ صرف کمپلیشن بیک اینڈ میں موجود ہیں۔
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // عام سسٹم تھریڈز رنگ نہیں رکھتے، اس لیے صرف ایونٹ کاؤنٹ بڑھا سکتے ہیں۔
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // اسیںکریوس ناپ اسی لوپ سے مکمل ہوتا ہے۔
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // ٹائماؤٹ بافر کو برقرار رکھتا ہے، میٹر پر براہِ راست واپس کرتا ہے۔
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

### بیک اینڈ سلیکشن

- `LinuxBackend::Auto` ڈیفالٹ اتوٹامیک پروجیکشن: ایونیرن میوینٹ ویریئبل `HIO_LINUX_BACKEND` ترجیحی، پھر `/proc/sys/kernel/io_uring_disabled` پڑھتا ہے، آخر میں ایک حقیقی `io_uring_setup` سے تصدیق؛ کامیابی سے بنایا گیا رنگ براہِ راست استعمال ہوتا ہے، اضافی پروجیکشن رنگ نہیں بنایا جاتا۔
- `HIO_LINUX_BACKEND` `auto`، `uring`، `io_uring`، `epoll` اور `poll` قبول کرتا ہے، دیگر قدریں `InvalidInput` واپس کرتی ہیں۔
- `LinuxDriver::with_backend` بیک اینڈ کو صریح طور پر فورس کر سکتا ہے؛ کمپائل نہ کیے گئے بیک اینڈ کی درخواست `Unsupported` واپس کرتی ہے۔
- `LinuxDriver::backend` عملی استعمال شدہ `IoUring` یا `Epoll` واپس کرتا ہے۔
- `LinuxPlatform::new_driver` `LinuxDriver::new` کے مساوی ہے، اتوٹامیک موڈ استعمال کرتا ہے۔

### بنیادی ڈرائیور اور کراس کور ویک

- `LinuxPlatform` `Platform` نافذ کرتا ہے، `new_driver` کے ذریعے موجودہ تھریڈ سے بائنڈ شدہ `Rc<LinuxDriver>` اور کراس تھریڈ پاس ہونے والا `LinuxWake` تخلیق ہوتا ہے۔
- `LinuxDriver` `IoDriver` امپلیمنٹ کرتا ہے (`submit_wait`، `flush_submit`، `reclaim_idle`، `has_dirty_reclaim`، `local_wake`)، اور `nop`، `timeout_with_buf`، `submit_nop`، `submit_poll_in`، `take_slot_res` اور اسٹیٹ آبزیرویشن میتھڈس فراہم کرتا ہے (`setup_flag`، `feat_flag`، `supports_op`، `ring_registered`، `no_iowait`، `live_slot_cnt`، `live_page_cnt`، `msg_wake_cnt`، `event_wake_cnt`)۔ `epoll` بیک اینڈ کے خام رنگ سلاٹس نہیں ہیں، یہہم آبزیرویشن میتھڈس زیرو یا `false` واپس کرتے ہیں، سبمیشن میتھڈس `Unsupported` واپس کرتے ہیں۔
- `LinuxWake` `RemoteWake` امپلیمنٹ کرتا ہے، `wake` عام تھریڈز کے لیے ہے، `wake_from_core` جب کالنگ تھریڈ ڈرائیور ہولڈ کرے اور دونوں انت `io_uring` ہوں تو ترجیحی طور پر پیج لوپ ڈائریکٹ ڈیلیوری استعمال کرتا ہے، ورنہ `eventfd` پر واپس آتا ہے۔
- `op_code` اندرونی پروبنز میں استعمال ہونے والے `io_uring` آپریٹر کوڈ کانسٹنٹس کو ایکسپوز کرتا ہے۔

### ٹوپولوجی ڈٹیکشن اور کلاک

- `LinuxTopo` `Topology` نافذ کرتا ہے، سسٹم CPU، NUMA نوڈس، ہائپر تھریڈنگ گروپس اور cpuset/cgroup لمٹس پڑتا ہے اور کور ایفائنٹی بائنڈنگ فراہم کرتا ہے۔
- `LinuxClock` `Clock` نافذ کرتا ہے؛ `mono_now_ns` مونوٹونک نینو سیکنڈ ٹائم اسٹیمپ واپس کرتا ہے۔
- `platform::IS_NATIVE` ظاہر کرتا ہے کہ موجودہ بلڈ Linux پلیٹ فارم کے لیے ہے یا نہیں۔

### جنرل ساکٹس اور فکسڈ فائل ٹیبل

اس کے لیے `net` فیچر فعال ہونا ضروری ہے۔

- `UnboundSock` کسی مخصوص ایونٹ لوپ سے منسلک نہ ہونے والے اُندر سوکیٹ دیسکرپٹر کو وریپ کرتا ہے (امپلیمنٹ `AsRawFd` اور `AsFd`، `domain` / `sock_type` پروٹوکول فیملی اور ٹائپ دیکھتا ہے)، `sock_adopt` کے ذریعے ٹارگیٹ کور پر منتقل کیا جا سکتا ہے۔
- `LinuxSock` `io_uring` یا `epoll` ویریئنٹس سے مشتمل ہے، `raw_fd`، `domain`، `sock_type` اور `detach_fd` فراہم کرتا ہے؛ `io_uring` ویریئنٹ کے اضافے میں فکسڈ فائل سلاٹ انڈیکس `fixed_idx` ہے، اوینر شیپ اویومپریشن پر سلاٹ خودکار غیر رجسٹر اور دیسکرپٹر بند ہو جاتا ہے۔
- `LinuxBufPool` اور `LinuxManagedBuf` پیج آرینا مینجمنٹ کے ذریعے رسپشن بافرز فراہم کرتے ہیں، `buf_cap`، `buf_len`، `live_buf_cnt`، `live_arena_cnt`، `mapped_byte_cnt` آبزیرویشن؛ `io_uring` ویریئنٹ کے اضافے میں `pbuf_active`، `enobuf_cnt` اور براہِ راست `alloc`، `epoll` ویریئنٹ کئرnl بائٹ ہنٹس کے ذریعے ڈیمینڈ پر بیریائی کرتا ہے۔
- `LinuxDriver` کے دونوں بیک اینڈز `NetDriver` امپلیمنٹ کرتے ہیں (`sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new`، `sock_close`، ڈیفالٹ `sock_drop`)؛ فکسڈ فائل ٹیبل آبزیرویشن (`fixed_fd_cap`، `fixed_fd_live_cnt`، `fixed_fd_active`) `epoll` پر زیرو واپس کرتا ہے۔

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

- `fs` فیچر اینبل ہونے پر `LinuxFile` (`raw_fd` اور `AsRawFd`) ایکسپورٹ ہوتا ہے، `LinuxDriver` `FsDriver` امپلیمنٹ کرتا ہے، `Cap::direct_io` سچ، `file_open`، `file_read_at`، `file_write_at`، `file_sync` (`io_uring` پر `SyncMode::Data` اور `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` استعمال کرتے ہیں، `epoll` پر متعلقہ `fdatasync`، `SyncMode::Full` `fsync` استعمال کرتا ہے)، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، ڈیفالٹ `file_drop`، اور `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`۔
- `fs` اور `tcp` دونوں اینبل ہوں تو `LinuxDriver` `SendFileDriver::send_file_raw` امپلیمنٹ کرتا ہے: `io_uring` کور اندر پیئرڈ پائپس کیش کرتا ہے اور `splice` کے ذریعے فائل رینج کو اسٹرمنگ سوکیٹ پر اسیںکریوس ٹرانسفر کرتا ہے، `epoll` `sendfile(2)` سے اسی زیرو کاپی سِنڈ مکمل کرتا ہے۔
- `io_uring` فکسڈ بافرز سپورٹ کرتا ہے: `register_buf_li` `IoSliceRaw` لسٹ کے ذریعے `IORING_REGISTER_BUFFERS` رجسٹر کرتا ہے، `file_read_fixed_at` اور `file_write_fixed_at` سلاٹ انڈیکس کے ذریعے `READ_FIXED` / `WRITE_FIXED` استعمال کرتے ہیں، ہر ٹرانسفر پر پیج لوکنگ لاگت سے بچتا ہے؛ `unregister_buf_li` غیر رجسٹر کرتا ہے، ڈرائیور ڈیسٹرکشن پر بھی رنگ بند کرنے سے پہلے خودکار غیر رجسٹر ہوتی ہے۔
- `register_buf_li` `unsafe` میتھڈ ہے: رجسٹریشن دوران بافر ایڈریسز اور لینتھس درست برقرار رکھنی ہیں، فری یا ری الائک کیے نہیں جا سکتے۔ `epoll` بیک اینڈ کے فکسڈ بافر ٹیبل نہیں ہیں، رجسٹریشن `Unsupported` واپس کرتی ہے، غیر رجسٹریشن ایک ناپ ہے۔

### غیر Linux کراس بلڈ

غیر Linux ٹارگیٹ پر ڈرائیورس، نیٹ ورکنگ اور فائل ٹائپس ایکسپورٹ نہیں ہوتے، کرٹ باڈی خالی ہوتی ہے، اوپر لیول ورک اسپیس کو macOS، Windows وغیرہ ماحول میں کراس پلیٹ فارم کمپائلنگ اور چیکس مکمل کرنے کی اجازت ملتی ہے۔
