[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

لایهٔ سیستم‌فایل غیرهمگام hio.

با یک باز شدن، یک جفت انتقال آفست‌محور و مجموعه‌ای عملیات آزاد، تمامی نیازهای موتور ذخیره‌سازی برای درایو را پوشش می‌دهد: خواندن/نوشتن بر اساس آفست، سه سطح پایداری، رزرو فضای، راهنمایی کش، ایجاد دایرکتوری، تغییر نام و فهرست‌نمایی.

در سراسر این رابط هیچ‌گونه پیش‌پردازش شرطی بر اساس سیستم‌عامل وجود ندارد، همین فراخوانی هم شبیه‌سازی حافظه را به‌کار می‌اندازد، و هم بک‌اند kqueue، io_uring و IOCP را.

گزینه‌های باز شدن به یک درایور گره زده می‌شود و مستقیماً `File` را برمی‌گرداند. `File` تریت‌های اجارهٔ آفست‌محور را پیاده‌سازی می‌کند، بنابراین دستیارهای عمومی نیازی به ذکر نوع درایور مشخص ندارند.

`DirectBufWriter` تکه‌های کوچک با طول دلخواه را به سکتور کامل می‌چسباند و در فایلی که به‌صورت بدون بافر باز شده نوشته می‌کند. `FileBufReader` و `FileBufWriter` هر بار فقط یک بلوک از استخر بافر می‌گیرند؛ وقتی یک handle در حالت انتظار است، دیگر از بافر نگه نمی‌دارد.

`send_file` فقط وقتی فایل و سوکت هردو متعلق به یک درایور باشند، انتقال در کرنل را آغاز می‌کند؛ `send_file_fallback` برای بک‌اندی که sendfile ندارد، انتقال استخری فراهم می‌کند.

تمام پارامترهای مسیر هرکدام چرخهٔ حیات مستقلی دارند. مسیرهای محلی کم‌عمر می‌توانند مستقیماً به هر عملی داده شوند، بدون آنکه قرض درایور را طولانی‌تر کنند.

## ویژگی‌های کلیدی

- درایور همان کانتکست است: `OpenOpt::new(driver)` درایور را به خاطر می‌سپارد و `open` مستقیماً `File` را برمی‌گرداند؛ `File` هم‌زمان `AsyncReadAtRent`، `AsyncWriteAtRent` و `AsDriverFile` را پیاده‌سازی می‌کند؛ خواندن بر اساس آفست نشانگر را جابه‌جا نمی‌کند و چندین خواننده می‌توانند از یک handle مشترک استفاده کنند.
- سه سطح همگام‌سازی: `sync_data` فقط داده را رها می‌کند، `sync_barrier` متادیتا را هم با داده روی دیسک می‌نویسد، `sync_all` تا پس از کش نوشتن دستگاه پیش می‌رود (در macOS همان `F_FULLFSYNC`).
- چسبندگی خودکار سکتورها: `DirectBufWriter` درونی یک بافر هم‌راستای سکتور دارد؛ به‌محال پر شدن یک سکتور کامل، داده بلافاصله روی دیسک نوشته می‌شود. در `flush` بلوک پایانی بر اساس `FlushMode` تکمیل می‌شود—یا با صفر-پر یا با خواندن سکتور اصلی و حفظ بایت‌های دم آن. در مسیر داغ هیچ تخصیص堆ی ندارد.
- خواندن/نوشتن جریان‌دار استخری: `FileBufReader` و `FileBufWriter` بلوک‌ها را بر اساس نیاز از [BufPool](https://docs.rs/hio_buf) می‌گیرند، پس از تخلیه بلافاصله برمی‌گردانند و handle در حالت بیکار حافظه اشغال نمی‌کند.
- کپی-صفر بدون وابستگی متقاطع: `send_file` فقط به `SendFileDriver`، `AsDriverFile` و `AsDriverSock` وابسته است؛ ابتدا تأیید می‌کند که فایل و سوکت از یک درایور هستند، سپس به بک‌اند واگذار می‌شود تا `sendfile`، `SPLICE` یا `TransmitFile` را اجرا کند؛ این بسته در نتیجه به هیچ بستهٔ پروتکل شبکه وابسته نیست.
- مالکیت خطی هندل: `close` هندل را مصرف کرده و برای بستن ناهمگام توسط درایور صبر می‌کند؛ مُهمِل‌ساز از طریق `file_drop` در رشتهٔ فراخوان، هندل را به‌صورت همگام آزاد می‌سازد؛ تخصیص صفر، و به اجراگر نیز وابسته نیست.

## ساختار ماژول‌ها

- `src/error.rs`: شاخه‌های `Io`، `Closed`، `InvalidSectorSize` و `DriverMismatch` در `FsError`، نام‌بر `Result` و تبدیل به `std::io::Error`.
- `src/opt.rs`: سازندهٔ زنجیری `OpenOpt`، پوشش‌دهندهٔ خواندن/نوشتن، ایجاد، ایجاد انحصاری، برش، افزودن، نوشتن مستقیم، بدون کش و بیت‌های دسترسی.
- `src/file.rs`: باز کردن، انتقال آفست‌محور، خواندن پرکننده و نوشتن تخلیه‌کننده، همگام‌سازی، برش، رزرو، راهنما، متادیتا و بستن در `File`.
- `src/op.rs`: توابع آزاد برای خواندن/نوشتن کل فایل و مدیریت دایرکتوری، دریافت‌کنندهٔ درایور و مسیر.
- `src/buf_io.rs`: `DirectBufWriter`، `FlushMode`، `FileBufReader` و `FileBufWriter`.
- `src/send_file.rs`: `send_file` و `send_file_fallback`.
- `examples/fs_direct.rs`: نمایش کامل نوشتن تکه‌های فرد در حالت بدون بافر و سپس خواندن دوباره برای اعتبارسنجی از طریق خوانندهٔ استخری.

## نمونهٔ استفاده

نمونهٔ کامل و قابل‌اجرای زیر معادل `examples/fs_direct.rs` است:

```rust
//! Writes odd-sized chunks to an unbuffered file through the sector-aligned
//! writer, then reads them back through a pooled reader.
//!
//! The mock backend keeps the whole example in memory, so it runs everywhere
//! without touching a real descriptor. Every future is driven by the tiny loop
//! below, which needs no executor crate.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Sizes of the chunks handed to the writer, none of them sector aligned.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Directory the example writes into.
const DIR: &str = "/demo";

/// Drives `fut` to completion by polling it between loop steps.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // The mock refuses unbuffered opens until the backend claims support.
  driver.set_direct_supported(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Chunks of any length, streamed into whole sectors.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Trims the zero padding of the last sector back to the logical length.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Reading back through one pooled block at a time returns exactly those bytes.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## رابط

### باز کردن

هر متد `OpenOpt` سازنده را مصرف و برمی‌گرداند؛ `open` سازنده را قرض می‌گیرد تا باز کردن را کامل کند. `direct(true)` از بک‌اند می‌خواهد انتقال بدون بافر را به‌صورت بومی فعال کند؛ اگر دستگاه نتواند تأمین کند، باز کردن مستقیماً ناموفق است نه اینکه بی‌صدا به کش صفحه برگردد، بنابراین شاخهٔ تدهیند caller همیشه در دسترس است.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` `hio_trait::OpenOpt` زیرین را استخراج می‌کند، `driver` درایور گره‌خورده را برمی‌گرداند.

### انتقال آفست‌محور و مدیریت ذخیره‌سازی

`File::read_at` و `write_at` هرکدام یک انتقال را آغاز می‌کنند و تعداد بایت واقعی را همراه با بافر برمی‌گردانند. `read_exact_at` و `write_all_at` درونی حلقه می‌خورند و هر بار فقط بخش پردازیده‌نشده را به دیدگاهی از همان بافر می‌دهند، بدون کپی بایت در سراسر فرایند.

`sync_data`، `sync_barrier`، `sync_all` متناظر با سه سطح پایاپسندی هستند؛ `set_len` فایل را حذف‌پایانی یا گسترش می‌دهد، `allocate` فضا را رزرو می‌کند بدون آنکه طول فایل را افزایش دهد، `advise` الگوی دسترسی را راهنمایی می‌کند، `stat` متادیتا را می‌خواند، `close` هندل را مصرف کرده و برای آزادسازی صبر می‌کند؛ مُهمِل‌ساز از طریق `file_drop` به‌صورت همگام آن را برمی‌گرداند و هیچ‌یک از این دو مسیر دیسیپتوری را نشتی نمی‌دهد.

`File::open` به‌صورت فقط‌خواندنی باز می‌کند، `File::create` می‌نویسد و برش می‌دهد، `File::from_raw` handle‌ای را که بک‌اند قبلاً باز کرده تحویل می‌گیرد.

### نوشتن سکتور

`DirectBufWriter::new` از سکتور 4KB استفاده می‌کند؛ `with_sector` هر توان دوی را که کوچک‌تر از 4KB نباشد می‌پذیرد؛ مقدار نامعتبر `FsError::InvalidSectorSize` برمی‌گرداند.

`write` برش‌های با طول دلخواه را می‌پذیرد، به‌محال پر شدن یک سکتور کامل، داده روی دیسک نوشته می‌شود؛ `flush` بلوک پایانی را تکمیل می‌کند، بعد هم می‌شود نوشتن را ادامه داد؛ `close` تکمیل، برش در صورت نیاز به طول نوشته‌شده و بستن را انجام می‌دهد. هنگام ناموفق شدن نوشتن، آن سکتور هنوز درونی ذخیره است، `write` یا `flush` بعدی ابتدا دوباره تلاش می‌کند، فراخواننده نیازی به ارسال مجدد ندارد.

`flush_mode` روش تکمیل را تعیین می‌کند: `FlushMode::ZeroPad` فقط صفر-پر می‌کند، `FlushMode::ReadModifyWrite` ابتدا سکتور اصلی را دوباره می‌خواند، بایت‌های ذخیره‌شده پس از انتهای منطقی را حفظ می‌کند. `sync_on_flush` هر ثبت‌نام روی دیسک را تا کش نوشتن دستگاه می‌رساند. `exact_len` طول فایل را برابر طول نوشتن منطقی می‌کند، فقط در حالت صفر-پر مؤثر است—خواندن-تغییر-نوشتن دقیقاً برای حفظ دم سکتور وجود دارد.

### خواندن/نوشتن جریان‌دار استخری

`FileBufReader::new` از بلوک‌های 64KB استفاده می‌کند؛ `with_class` `SizeClass` را مشخص می‌کند. `fill_buf` پنجرهٔ فعلی را قرض می‌گیرد، `consume` پیشوند مصرف‌شده را برمی‌گرداند، `read` و `read_exact` مستقیم در برش فراخواننده کپی می‌کنند. به‌محال خوانده‌شدن پنجره، بافر فوراً بازگردانده می‌شود؛ `release_idle` حتی پنجرهٔ هنوز پر را هم به استخر بافر برمی‌گرداند و آفست فایل را به بایت‌های نخوانده بازمی‌گرداند تا در خواندن بعدی دوباره جلب شوند.

`FileBufWriter::new` و `with_class` همان‌طور استفاده می‌شوند. `write_all` بایت‌ها را موقتاً در بلوک‌های استخری نگه می‌دارد و به‌محال پر شدن ثبت می‌کند؛ `flush` بایت‌های باقی‌مانده را ثبت و بافر را برمی‌گرداند. خواندن کوتاه از آفست توقف ادامه می‌یابد؛ `Interrupted` درونی دوباره تلاش می‌کند و بلوک بافر باز قرض گرفته نمی‌شود.

برای فایل‌های بدون بافر از `DirectBufWriter` استفاده کنید: نویسندهٔ استخری در `flush` ممکن است فقط طولی کمتر از یک سکتور را ثبت کند.

### انتقال فایل بدون کپی

`send_file` از `AsDriverFile` و `AsDriverSock` پذیرش می‌کند؛ پس از تأیید متعلق‌بودن هر دو به یک درایور، انتقال در کرنل را در حلقه آغاز می‌کند تا طول درخواستی منتقل شود یا انتهای فایل برسد و تعداد بایت واقعی انتقال‌داده‌شده را برمی‌گرداند.

`send_file_fallback` برای انتقال‌هایی که فقط `AsyncWriteRent` دارند: بلوک‌ها را 64KB از استخر بافر قرض می‌گیرد، همان‌طور که می‌خواند می‌نویسد و هر بلوک را پس از ثبت باز می‌گرداند. محدودهٔ قابل‌نوشتن هر خواندن به بازهٔ درخواستی تنگ می‌شود؛ درایور خارج از بازه نمی‌خواند.

### عملیات آزاد

`read` کل فایل را می‌خواند، `write` کل فایل را بازنویسی می‌کند، `metadata` متادیتای مسیر را می‌خواند؛ `create_dir`، `create_dir_all`، `remove_file`، `remove_dir`، `rename`، `sync_dir` و `read_dir` معادل عملیات هم‌نام دایرکتوری هستند؛ `list_file_li` فقط نام فایل‌های عادی زیر دایرکتوری را برمی‌گرداند.
