[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

لایه پایه بافر در زمان اجرای `hio`، برای حلقه رویداد تک‌هسته‌ای حافظه هم‌تراز، نمای فشرده، مالک محلی غیراتمی، استخر بلوک صفحه‌ای هم‌تراز با صفحه، و ترکیب‌کننده‌های خواندن/نوشتن بدون جعبه‌بندی (boxing) فراهم می‌کند.

فراخوانی‌های خواندن/نوشتن مبتنی بر تکمیل، تا زمانی که هسته بافر را در اختیار دارد، نباید در فضای کاربر اشاره‌گر انحصاری باقی بگذارند، و پس از بازگشت بافر باید دقیقاً به همان شکل بازگردانده شود. `hio_buf` این محدودیت‌ها را به‌صورت نوع تثبیت می‌کند: آدرس در طول عمر پایدار است، مالکیت به‌طور کامل واگذار و سپس بازسازی می‌شود، و شکست یا لغو هیچ تخصیصی را نشت نمی‌دهد.

## ویژگی‌های اصلی

- تحویل بدون باقی‌گذاشتن نام مستعار: توکن مالکیت کل بلوک را نگه می‌دارد و در طول استفاده هسته هیچ ارجاع آویزانی وجود ندارد.
- آدرس پایدار است: بار درون‌خطی پیش از تحویل به هسته به بلوک مشترک ارتقا می‌یابد و جابه‌جا کردن توکن اشاره‌گر را نامعتبر نمی‌کند.
- نمای فشرده: افست‌ها با `u32` ذخیره می‌شوند و تقسیم‌های مکرر دیگر تخصیص نمی‌دهند.
- شمارش غیراتمی: در یک هسته، تعداد مالک با عدد صحیح معمولی نگه‌داری می‌شود و دستورالعمل‌های اتمی حذف می‌شوند.
- استخری‌سازی بدون کپی: انجماد فقط مالکیت را منتقل می‌کند و بلوک هنگام آزادسازی آخرین نما بازگردانده می‌شود.
- بازیابی بیکاری: بر اساس اوج فعالیت تصمیم می‌گیرد که نگاشت برداشته شود یا صفحات مقیم در جا دور ریخته شوند.
- شکست بدون از دست دادن بافر: ترکیب‌کننده خطا را همراه با بافر بازمی‌گرداند.
- ویژگی اختیاری `bytes`: بسته‌بندی‌هایی برای `Bytes` و `BytesMut` فراهم می‌کند.

## چیدمان فایل‌ها

- `src/lib.rs`: صادرات ماژول؛ همه انواع عمومی از ریشه crate وارد می‌شوند.
- `src/error.rs`: `BufError` و تبدیل آن به `io::Error`.
- `src/sys.rs`: فراخوانی‌های سیستمی خصوصی، راهنمایی صفحه بزرگ، نگاشت و آزادسازی بلوک صفحه، و دور ریختن صفحات مقیم.
- `src/raw.rs`: `IoPair`، و در صورت وابستگی اختیاری `bytes`، `ByteBuf` و `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` و `AlignedBuf`.
- `src/slice.rs`: `Slice` و ویژگی‌های افزونه تقسیم برای هر دو سمت خواندن و نوشتن `IoBufExt`، `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`، `LocalBufMut` و توکن‌های `LocalRaw`، `LocalMutRaw`.
- `src/pool.rs`: `BufPool`، `PoolCfg`، `PooledBuf`، `PooledRaw`، `SizeClass` و `CLASS_CNT`.
- `src/comb.rs`: چهار ویژگی ترکیب‌کننده، و همچنین `copy_managed` و `copy_managed_pooled`.
- `examples/buf_basic.rs`: نمایش کامل قابل اجرا.

## استفاده و رابط‌ها

```rust
//! Walks the core of `hio_buf`: aligned storage and compact views, non-atomic
//! local owners, a page-aligned arena pool, and the rental stream combinators,
//! all driven by a tiny single-file executor over fragmented mock transports.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// Drives `fut` to completion on the current thread.
///
/// Every mock transport below finishes without waiting for a wake-up, so one
/// busy loop is enough.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmented source: one `read` hands out at most `frag` bytes.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    let head = buf.as_uninit().as_mut_ptr().cast::<u8>();
    // SAFETY: `take` readable bytes start at `pos` inside the payload, and the
    // destination holds `buf_cap()` writable bytes.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: the copy above initialized exactly the first `take` bytes.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// Fragmented sink: one `write` accepts at most `frag` bytes.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: the split wrote one live entry per owned buffer, and `take`
      // stays inside that readable span.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` is the one un-restored token of this call.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: `fill_buf` lends a window of at most `frag` bytes.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // Aligned storage and compact views. `slice_mut` opens a writable window,
  // `read_exact` fills it, `into_inner` returns the owner, and `slice` then
  // reads the initialized prefix without a second allocation.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Two owned buffers become one scatter/gather vector for a single call.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Local owners. A frozen prefix and the frozen tail share one allocation,
  // slicing costs no copy, and the block is recovered once it is the sole
  // owner.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // Arena pool. One block of the smallest fitting class is filled by a
  // fragmented read and frozen without copying; the block returns when the
  // frozen view drops, and the idle arena is unmapped on the next trim.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // Rental combinators. `read_exact` fills a fragmented source, `write_all`
  // drains a fragmented sink, and `copy_managed_pooled` moves a managed
  // reader's windows through one pooled block.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

نمایش کامل قابل اجرا را در [examples/buf_basic.rs](../../examples/buf_basic.rs) ببینید.

## رابط‌ها

### حافظه هم‌تراز

آدرس شروع `AlignedBuf` بر اساس `ALIGN_4K` (4096 بایت) هم‌تراز است، ساختار 24 بایت اشغال می‌کند و برای خواندن/نوشتن مستقیم استفاده می‌شود؛ کل یک تخصیص را به‌انحصار دارد، می‌تواند بین ریسه‌ها منتقل شود، اما بایت‌های قابل نوشتن را به اشتراک نمی‌گذارد.

- `try_with_cap` / `with_cap`: تخصیص `cap` بایت می‌دهند و طول قابل مشاهده صفر است؛ وقتی چیدمان قابل نمایش نباشد، اولی `BufError::CapOverflow` برمی‌گرداند و دومی مستقیماً پنیک می‌کند.
- `with_zeroed`: تخصیص `cap` بایت و مقداردهی اولیه با صفر؛ طول قابل مشاهده برابر ظرفیت است.
- `from_slice`: تخصیص و کپی `src`؛ طول قابل مشاهده برابر طول برش است.
- `cap` / `len` / `is_empty`: ظرفیت، طول قابل مشاهده و بررسی خالی بودن.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: آدرس نخستین بایت و پیشوند قابل مشاهده.
- `clear` / `truncate` / `set_len`: پنهان کردن همه بایت‌ها، بریدن، و تنظیم طول قابل مشاهده؛ `set_len` از نوع `unsafe` است و در صورت فراتر رفتن از ظرفیت، به ظرفیت بریده می‌شود.
- `hint_hugepage`: از هسته می‌خواهد این تخصیص را با صفحات بزرگ پشتیبانی کند؛ `false` یعنی پشتیبانی نمی‌شود، رد شده، یا بایتی برای راهنمایی وجود ندارد.

مقدار خالی از یک اشاره‌گر آویزان با آدرس `ALIGN_4K` استفاده می‌کند، و برش با طول صفر همچنان معتبر است؛ `Deref`، `AsRef` و `AsMut` همگی به پیشوند قابل مشاهده اشاره می‌کنند. توکن `IoBuf` آدرس، ظرفیت و طول است، و `IoBufMut` علاوه بر آن کل ظرفیت را به هسته می‌سپارد.

### نمای فشرده

`Slice<B>` روی بافر زیرین `start..end` را نگه می‌دارد، دو افست را در `u32` فشرده می‌کند، `Slice<Vec<u8>>` دقیقاً 32 بایت است، و تقسیم دوباره تخصیص نمی‌دهد.

- `Slice::new` / `new_mut`: محدوده را به‌ترتیب بر اساس پیشوند مقداردهی‌شده و ظرفیت قابل نوشتن بررسی می‌کنند؛ در صورت بیرون‌زدگی از محدوده `BufError::SliceOutOfBound` برمی‌گردانند، و وقتی افست انتهایی در `u32` جا نشود `CapOverflow` برمی‌گردانند.
- `into_inner` / `as_inner` / `as_inner_mut`: مالک را بازیابی یا قرض می‌گیرند؛ دو مورد آخر از نما خارج می‌شوند.
- `start` / `end` / `range`: افست مطلق نما در بافر زیرین.
- `sub_slice` / `sub_slice_mut` / `flatten`: ادامه تقسیم، یا ادغام نمای دو لایه در یک لایه.
- `IoBufExt::try_slice` / `slice`: برای هر بافر فقط‌خواندنی یک نما می‌برند؛ `slice` در صورت بیرون‌زدگی از محدوده پنیک می‌کند.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: برای هر بافر قابل نوشتن یک نمای قابل نوشتن می‌برند.

`Slice` رابط‌های `IoBuf`، `IoBufMut` و `SetLen` را پیاده‌سازی می‌کند: هنگام تجزیه، آدرس زیرین را به نقطه شروع قابل مشاهده جلو می‌برد، توکن کل تخصیص را نگه می‌دارد، و هنگام بازسازی همان نما را از روی توکن بازمی‌سازد.

### بردار دوبخشی

`IoPair<A, B>` یک جفت دوتایی از دو بافر است، فیلدهای آن عمومی هستند، و با یک فراخوانی می‌توان هر دو بخش را ارسال کرد.

- `new` / `into_inner`: دو مالک را بسته‌بندی و بازیابی می‌کنند.
- `IoVecBuf`: `vec_len` همیشه 2 است، `total_len` مجموع دو طول مقداردهی‌شده است، و `into_raw_vec` حداکثر دو آیتم می‌نویسد.
- `IoVecBufMut`: `total_cap` مجموع دو ظرفیت است، `into_raw_mut_vec` حداکثر دو آیتم قابل نوشتن می‌نویسد، و `set_vec_len` ابتدا بخش اول را پر می‌کند سپس بخش دوم را تخصیص می‌دهد.

پس از تجزیه بافر اول، نگهبان ابتدا توکن را نگه می‌دارد؛ اگر تجزیه بافر دوم پنیک کند، نگهبان اولی را بازمی‌گرداند، نه نشت می‌کند و نه دوباره آزادسازی.

### مالک محلی

`LocalBuf` و `LocalBufMut` فقط به یک هسته تعلق دارند، شمارش ارجاع در `Cell<u32>` قرار می‌گیرد، و نوع به‌گونه‌ای علامت‌گذاری می‌شود که نه `Send` باشد و نه `Sync`.

`LocalBuf` سه شیوهٔ ذخیره‌سازی دارد: بارهایی که از ۲۳ بایت (`INLINE_CAP`) تجاوز نمی‌کنند در خودِ مقدار قرار می‌گیرند؛ بارهای استاتیک از مرجع `&'static [u8]` استفاده قرضی می‌کنند؛ بارهای بزرگ‌تر در بلوک مشترک قرار می‌گیرند. بلوک مشترک دو نوع سر دارد: بلوک معمولی `RcShared` شانزده‌بایتی را همراه بار در همان تخصیص قرار می‌دهد، سر جداشدهٔ `DetachedShared` به‌طور مستقل تخصیص می‌یابد و به بلوک خامی با اندازهٔ دقیق اشاره می‌کند. فقط `LocalBuf` از `Clone` پیاده‌سازی می‌کند: بار درون‌خطی بایت‌به‌بایت کپی می‌شود، بار استاتیک به‌اشتراک گذاشته می‌شود، و شمارشگر بلوک مشترک یک واحد افزایش می‌یابد.

- `new` / `from_static`: مقدار خالی تخصیص نمی‌دهد، بار ایستا کپی نمی‌شود.
- `copy_from_slice`: بار را در مقدار درون‌خطی یا بلوک مشترک معمولی کپی می‌کند.
- `from_vec`: بارهایی که از `INLINE_CAP` تجاوز نمی‌کنند درون‌خطی کپی می‌شوند؛ بارهای بزرگ‌تر مستقیماً تخصیص هیپی `Vec` را تصاحب می‌کنند، نه کپی و نه تخصیص مجدد؛ بردار خالی مانند کپی معمولی پردازش می‌شود و خودش آزاد می‌گردد.
- `len` / `is_empty` / `as_slice`: بایت‌های قابل مشاهده.
- `slice`: بار درون‌خطی به یک مقدار درون‌خطی جدید کپی می‌شود؛ بار ایستا و بلوک مشترک بدون کپی به اشتراک گذاشته می‌شوند، و بلوک مشترک ابتدا یک واحد افزایش و سپس اشاره‌گر جلو برده می‌شود.
- `split_to` / `split_off`: بایت‌های قابل مشاهده را در موقعیت مشخص به دو نیم می‌کنند؛ در بلوک مشترک فقط ارجاع افزایش و اشاره‌گر جابه‌جا می‌شود، و بار درون‌خطی در جا کپی می‌شود.
- `try_into_mut`: فقط در صورتی که بار بلوک مشترک معمولی یا بلوک سر جداشده با `ref_cnt == 1` باشد موفق می‌شود؛ بارهای درون‌خطی، استاتیک، دارای مالک دیگر، و بلوک‌های استخری دست‌نخورده بازگردانده می‌شوند. بلوک سر جداشده هم‌زمان سر را جدا می‌کند و با آدرس پایه و ظرفیت اصلی به بافر قابل‌نوشت بدون سر بازمی‌گردد. در موفقیت، اگر `len > 0` باشد از `ptr` تا انتهای بلوک قابل نوشتن است، و اگر `len == 0` باشد پیشوند مستقیماً بازیابی می‌شود.

`IoBuf::into_raw` در `LocalBuf` ابتدا بار درون‌خطی غیرخالی را به بلوک مشترک ارتقا می‌دهد؛ جابه‌جا کردن توکن باعث نامعتبر شدن آدرسی که به هسته تحویل داده شده نمی‌شود. بار درون‌خطی خالی یک آدرس آویزان با طول صفر برمی‌گرداند. توکن `LocalRaw` مقدار اصلی را کامل نگه می‌دارد و `from_raw` آن را مستقیماً بازیابی می‌کند.

`LocalBufMut` مسیر درون‌خطی ندارد و از `Clone` پیاده‌سازی نمی‌کند: `with_cap` وقتی `cap > 0` باشد، بلافاصله بلوک خام بدون سر به میزان دقیقاً `cap` بایت تخصیص می‌دهد و سری اضافه نمی‌کند، بنابراین درخواست ۴ KiB دقیقاً به کلاس اندازهٔ ۴ KiB تخصیص‌دهنده می‌رسد؛ `cap == 0` مانند `new` بدون تخصیص است. تخریب انحصاری مستقیماً بلوک خام را آزاد می‌کند.

- `len` / `cap` / `is_empty` / `remaining_mut`: طول قابل مشاهده، ظرفیت، بررسی خالی بودن و باقی‌مانده قابل نوشتن.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: خواندن/نوشتن بایت‌های قابل مشاهده و تنظیم طول؛ `set_len` از نوع `unsafe` است.
- `clear`: تمام بایت‌ها را پنهان می‌کند و در صورتِ مالکیت انحصاری، پیشوند خالی‌شده در ابتدای بلوک را به ظرفیت برمی‌گرداند؛ بلوک سر جداشده هم‌زمان سر را جدا می‌کند و به حالت بدون سر بازمی‌گردد.
- `reserve`: اگر ظرفیت باقی‌مانده کافی باشد تخصیصی انجام نمی‌شود؛ اگر مالک انحصاری باشد و بلوک کامل کفایت کند، پیشوند به ابتدای بلوک جابه‌جا و پیشوند بازیابی می‌شود؛ وگرنه بلوک خام جدیدی تخصیص می‌یابد، ظرفیت برابر بیشینهٔ سه مقدار `len + additional`، `GROW_MIN` (۶۴) و دو برابر ظرفیت قبلی است، سپس پیشوند کپی می‌شود.
- `put_slice` / `put_u8`: ابتدا فضا را تضمین می‌کنند سپس داده را می‌افزایند.
- `split_to_frozen` / `freeze`: `at` بایت اول یا کلِ بازه را به‌صورت فقط‌خواندهٔ `LocalBuf` یخ می‌زند، با مقدار قابل‌تغییر همان بلوک را به اشتراک می‌گذارد و بازه‌ها برهم نمی‌نشینند؛ بلوک بدون سر در نخستین اشتراک‌گذاری سر جداشده به آن افزوده می‌شود، `freeze` برای بارهایی که از `INLINE_CAP` تجاوز نمی‌کنند به کپی درون‌خطی تغییر می‌کند و بلوک خام را آزاد می‌سازد.

`LocalMutRaw` توکنی است که به هسته تحویل می‌شود؛ `into_raw` در `LocalBufMut` پیشوند قابل مشاهده‌اش را تحویل می‌دهد و `into_raw_mut` کل ظرفیت را.

### استخر بلوک صفحه

`SizeClass` پنج رده اندازه بلوک است و `CLASS_CNT` برابر 5 است.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` آن‌ها به‌ترتیب 1، 2، 4، 16 و 64 KB است.
- `block_per_arena`: در سه رده اول هر ناحیه بلوک صفحه 64 بلوک دارد، `K16` برابر 32 بلوک و `K64` برابر 16 بلوک است.
- `arena_byte_len`: اندازه بلوک ضرب در تعداد بلوک‌ها، که همیشه مضرب صحیح 4KB است.
- `for_size`: کوچک‌ترین رده‌ای که آن اندازه را در خود جای می‌دهد؛ برای صفر یا بیش از 64 KB مقدار `None` برمی‌گرداند.

`PoolCfg` راهبرد بازیابی را توصیف می‌کند؛ `new` به‌طور پیش‌فرض هیچ ناحیه بلوک صفحه را حفظ نمی‌کند و تنها پس از دو تیک بیکاری متوالی بازیابی می‌کند.

- `with_min_keep_arena` / `min_keep_arena`: حداقل تعداد نواحی بلوک صفحه که در حالت بیکاری برای هر رده نگه داشته می‌شود.
- `with_idle_tick_min` / `idle_tick_min`: تعداد تیک‌های بیکاری متوالی که پس از آن بازیابی مجاز است.

`BufPool` در یک هسته، پنج ناحیهٔ بلوک صفحه نگهداری می‌کند، هر ناحیه مستقیماً از هستهٔ عامل نقشه‌برداری می‌شود و وضعیت بلوک‌ها در بیتی‌مپ `u64` فشرده‌سازی شده است: بیت‌های در دسترس ۶۴ ناحیهٔ اول درونِ سطل درون‌خطی‌اند، ناحیه‌های بیشتر در بیتی‌مپ تکمیلی قرار می‌گیرند. تخصیص و بازگشت مسیر داغ درون‌خطی است؛ هنگام بازگشت فقط وقتی ناحیه از «کاملاً پر» به «دارای بلوک خالی» تغییر کند بیت در دسترس نوشته می‌شود، در سایر موارد بیتی‌مپ دست‌نخورده می‌ماند. وضعیت سطل در `UnsafeCell` قرار دارد، هر عملیات فقط یک بار قرض انحصاری در همان فراخوانی می‌گیرد و فوری پایان می‌دهد، نه تعارض قرضی ایجاد می‌شود و نه هزینهٔ بررسی زمان‌اجرای `RefCell` پرداخت می‌شود؛ `handle_cnt` در نخستین فیلد ساختار قرار دارد و با شمارندهٔ `Rc` و فیلد داغ نخستین سطل نخستین خط کش را به اشتراک می‌گذارد، مسیر بازگشت ابتدا آن را می‌خواند و سپس تصمیم می‌گیرد که آیا وضعیت بیکار را لمس کند.

- `new` / `with_cfg` / `cfg`: ایجاد استخر و خواندن یا تنظیم راهبرد.
- `alloc` / `alloc_for`: بلوکی از رده مشخص یا کوچک‌ترین اندازه قابل جای‌گیری را قرض می‌دهند؛ دومی برای صفر و اندازه‌های بسیار بزرگ `None` برمی‌گرداند.
- `trim_idle_rss`: یک خوانش نانوثانیه‌ای یکنوا می‌گیرد، بالاترین سطح مصرف را با میانگین متحرک نمایی وزنی صحیح تخمین می‌زند، نگاشت نواحی بلوک صفحه بیکار را برمی‌دارد یا صفحات مقیم را در جا دور می‌ریزد، و تعداد بازیابی‌شده را برمی‌گرداند.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: تعداد بلوک‌های فعال، نواحی بلوک صفحه نگاشت‌شده و تعداد بایت‌های نگاشت‌شده.
- کلون‌سازی فقط شمارش دسته را افزایش می‌دهد؛ وقتی آخرین دسته آزاد شود، نواحی بلوک صفحه کاملاً بیکار فوراً از نگاشت خارج می‌شوند، و نواحی مشغول هنگام بازگرداندن آخرین بلوک خودشان آزاد می‌شوند.
- `ReclaimHook` را پیاده‌سازی می‌کند؛ `on_reclaim` به `trim_idle_rss` واگذار می‌شود.

`PooledBuf` یک بلوک قابل نوشتن قرض‌داده‌شده است؛ نابودی، انجماد یا آزادسازی توکن آن، بلوک را به ناحیه بلوک صفحه بازمی‌گرداند.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: طول قابل مشاهده، اندازه بلوک، رده، و تنظیم طول.
- `as_slice` / `as_mut_slice` / `set_len`: بایت‌های قابل مشاهده و تنظیم طول از نوع `unsafe`.
- `freeze`: بایت‌های قابل مشاهده را به `LocalBuf` منجمد می‌کند و سرآیند را با سرآیند بلوکی دارای تابع آزادسازی سفارشی عوض می‌کند؛ حتی اگر همه دسته‌های استخر آزاد شوند، وقتی آخرین نما تخریب می‌شود بلوک همچنان به ناحیه بلوک صفحه درست بازگردانده می‌شود، و مقدار خالی مستقیماً بازگردانده می‌شود.
- `IoBuf`، `IoBufMut` و `SetLen` را پیاده‌سازی می‌کند؛ توکن `PooledRaw` کل بلوک را در اختیار دارد.

### ترکیب‌کننده‌ها

`ReadRentExt`، `WriteRentExt`، `ReadAtRentExt` و `WriteAtRentExt` برای همه جریان‌های متناظر به‌طور خودکار پیاده‌سازی می‌شوند، `impl Future` بومی را برمی‌گردانند و جعبه‌بندی نمی‌شوند.

- `read_exact`: بازهٔ `0..buf_cap()` را پر می‌کند؛ در دورِ اول بافر مستقیماً به جریان تحویل داده می‌شود بدون پوشش با `Slice`، پر شدن یعنی بازگشت، فقط خواندن ناقص یا `Interrupted` وارد حلقهٔ ادامه‌دهی می‌شود؛ ظرفیت صفر مستقیماً موفق است، مقدار بیش از `u32::MAX` پیش از تحویل رد می‌شود؛ پایان زودهنگام منبع `UnexpectedEof` گزارش می‌کند، کوچک شدن بافر توسط جریان `InvalidData` گزارش می‌کند.
- `write_all`: کل پیشوند اولیه‌سازی‌شده را می‌نویسد؛ در دورِ اول نیز بافر مستقیماً تحویل داده می‌شود، نوشتن یک‌باره یعنی بازگشت؛ عدم پذیرش حتی یک بایت توسط گیرنده `WriteZero` گزارش می‌کند.
- `write_vec_all`: کل بردار را مطابق `total_len` می‌نویسد؛ پس از نوشتن جزئی، یک نشانگر داخلی بایت‌های پذیرفته‌شده را پنهان می‌کند و دور بعدی از موقعیت درست ادامه می‌دهد.
- `read_exact_at`: با `&self` از `off` به‌صورت متوالی و موقعیت‌دار می‌خواند و افست با پیشرفت جلو می‌رود؛ اگر جمع افست‌ها از `u64` فراتر رود `BufError::OffsetOverflow` گزارش می‌شود.
- `write_all_at`: با `&mut self` به‌صورت انحصاری و موقعیت‌دار می‌نویسد تا نوشتن‌های روی یک هندل با هم درنیامیزند.

در صورت خطا، هر متد بافر را همراه با خطا بازمی‌گرداند.

### کپی مدیریت‌شده

`copy_managed` و `copy_managed_pooled` پنجره‌ای را که خواننده مدیریت‌شده در هر بار قرض می‌دهد به سمت نوشتن می‌نویسند؛ پنجره ابتدا در یک بافر موقت کپی می‌شود، سپس با `consume` بازنشسته می‌شود، و بعد از آن برای نوشتن تحویل داده می‌شود، بنابراین نوشتن بافر حلقوی خواننده را قرض نمی‌گیرد.

- `copy_managed`: در دورِ نخست یک `LocalBufMut` بدون سر با ۶۴ KiB ثابت به‌عنوان بافر موقت تخصیص می‌دهد، در هر دور پس از `clear`، `put_slice` فراخوانی می‌شود.
- `copy_managed_pooled`: در دور اول بر اساس اندازه پنجره کوچک‌ترین بلوک قابل جای‌گیری را از استخر می‌گیرد؛ اگر پنجره بزرگ‌تر شود حداکثر تا `K64` ارتقا می‌یابد، و فراتر از همه رده‌ها `InvalidInput` گزارش می‌کند. بلوک بافر موقت از استخر می‌آید و در صورت شکست یا لغو مستقیماً بازگردانده می‌شود.
- هر دو تعداد کل بایت‌های پذیرفته‌شده توسط سمت نوشتن را برمی‌گردانند؛ اگر شمارش از `u64` فراتر رود `InvalidData` گزارش می‌شود.

تفاوت این دو فقط در منبع بافر موقت است: اولی بلوک هیپ خود را می‌سازد و دومی از بلوک استخر دوباره استفاده می‌کند.

### هندل اختیاری بایت

وقتی وابستگی اختیاری `bytes` فعال شود، `ByteBuf` یک `Bytes` تغییرناپذیر را بسته‌بندی می‌کند و `ByteBufMut` یک `BytesMut` را؛ هر دو `#[repr(transparent)]` هستند.

- `ByteBuf`: `new`، `into_inner`، `as_inner`، و تبدیل دوطرفه با `Bytes`؛ `IoBuf` را پیاده‌سازی می‌کند و توکن همان `Bytes` است.
- `ByteBufMut`: `new`، `with_cap`، `into_inner`، `as_inner`، `as_inner_mut`، `freeze`؛ `IoBuf`، `IoBufMut` و `SetLen` را پیاده‌سازی می‌کند، و آدرس قابل نوشتن کل ظرفیت را پوشش می‌دهد.

### خطاها

`BufError` سه گونه دارد: `CapOverflow { cap }`، `SliceOutOfBound { start, end, limit }` و `OffsetOverflow { off, delta }`؛ هنگام تبدیل به `io::Error` همگی به‌طور یکسان به `InvalidInput` نگاشت می‌شوند.
