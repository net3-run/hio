[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

دانەی بنەڕەتی بۆفەر بۆ ڕەنتاینی hio، کە بۆ لووپی ڕووداوەکانی تاکە-کۆڕ ژووری هاوسەنگ، ڕووکاری تەسک، خاوەندی ناوکی نە-ئەتۆمی، پوولی بلۆکی پەڕەی هاوسەنگ، و ڕێکخەری خوێندنەوە/نووسینەوەی بەبێ boxing دابین دەکات.

لە دڵنیاکردنەوەی خوێندنەوە/نووسینەوەدا، لەکاتێک ناوکی بۆفەری هەڵگرتووە، هێڵی بەکارهێنەر ناتوانێت ئاماژەیەکی تایبەتی بەجێبهێڵێت، و دوای گەڕانەوە بۆفەر دەبێت وەک خۆی بگەڕێتەوە. `hio_buf` ئەم سنوورانە بۆ جۆر دابەست دەکات: ناونیشان لە تەواوی ژیاندا لەسەر دەمێنێت، خاوەنداری بە تەواوی دەدرێتەوە و دووبارە دروست دەکرێت، و شکست یان هەڵوەشاندنەوە نەشتیارییەکان هەڵنەدەستێنێن.

## تایبەتمەندییە سەرەکییەکان

- گەڕانەوە بەبێ پێناسەی تر: توکن خاوەندی بلۆکی تەواو هەڵدەگرێت، و لە کاتی بەکارهێنانی ناوکی ئاماژەی ناسێنراوی نییە.
- ناونیشان لەسەر: باری ناوخۆیی پێش گەیاندن بۆ ناوکی بۆ بلۆکی هاوبەش هەڵدەگیرێت، و لێوەردانی توکن ئاماژەکە نادەخاتە سەرهەڵدانەوە.
- ڕووکاری تەسک: جێگیرییەکان بە `u32` پاشەکەوت دەکرێن، و ڕوڵکردنی دووبارە بارنامە ناکات.
- هژمارکردنی نە-ئەتۆمی: لەناو تاکە-کۆڕدا ژمارەی خاوەندان بە ژمارەیەکی ئاسایی هەڵدەگیرێت، و فەرمانە ئەتۆمییەکان ڕادەبرێن.
- پوڵدکردنی بەبێ کۆپی: ڕاگرتن تەنها خاوەنداری دەبەخșێت، و بلۆک لە کاتی ئازادی دوایین ڕووكار دەگەڕێتەوە.
- ڕادەربڕینی بەتاڵ: بەپێی ئاستی بەرزەکی چالاک بڕیار دەدرێت ناساندن ڕابکێتەوە یان پەڕە دایمییەکان لە شوێنی خۆیان هەڵبێنرێنەوە.
- شکست نەشتیاری بۆفەر ناکات: ڕێکخەر هەڵە و بۆفەری پێکەوە دەگەڕێنێتەوە.
- `bytes` بەیە: پیچەری `Bytes` و `BytesMut` دابین دەکات.

## ڕوونکردنەوەی فایلەکان

- `src/lib.rs`: هەڵگرتنەوەی مۆدیوڵەکان، هەموو جۆرە باوەکەکان لە ڕیشی crate دەهێنرێنەژوور.
- `src/error.rs`: `BufError` و گۆڕینەوە بۆ `io::Error`.
- `src/sys.rs`: فەرمانە سیستەمی تایبەتەکان، ئاگادارکردنەوەی پەڕە گەورەکان، ناساندن و ئازادی بلۆکی پەڕە، و هەڵوەشاندنەوەی پەڕە دایمییەکان.
- `src/raw.rs`: `IoPair`، و لەژێر پێویستی `bytes` بەیەدا `ByteBuf` و `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` و `AlignedBuf`.
- `src/slice.rs`: `Slice` و تایبەتمەندییە ڕوڵکەرانەکانی خوێندنەوە/نووسینەوەی `IoBufExt` و `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`، `LocalBufMut` و توکنەکان `LocalRaw`، `LocalMutRaw`.
- `src/pool.rs`: `BufPool`، `PoolCfg`، `PooledBuf`، `PooledRaw`، `SizeClass` و `CLASS_CNT`.
- `src/comb.rs`: چووری ڕێکخەری تایبەت، و `copy_managed` و `copy_managed_pooled`.
- `examples/buf_basic.rs`: نموونەی تەواو جێبەجێکراو.

## بەکارهێنان و ڕووکار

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

نموونەی تەواو جێبەجێکراو لە [examples/buf_basic.rs](../../examples/buf_basic.rs) دەبینرێت.

## ڕووکار

### ژووری هاوسەنگ

ناونیشانی سەرەتای `AlignedBuf` بەپێی `ALIGN_4K` (4096 بایت) هاوسەنگە، پێکهاتەکە 24 بایت وەرگرتووە، بۆ خوێندنەوە/نووسینەوەی ڕاستەوخۆ بەکاردێت؛ بلۆکی تەواوی بارنامە بۆ خۆی هەڵدەگرێت، دەتوانێت بەسەر ڤۆڵەکان بگەڕێتەوە، بەڵام بایتە نووسێنراوەکان هاوبەش ناکات.

- `try_with_cap` / `with_cap`: `cap` بایت بارنامە دەکات، بەرزییە دەرکەوتووەکە سفرە؛ کاتێک ڕوونکردنەوە نایە بەر، یەکەم `BufError::CapOverflow` دەگەڕێنێتەوە، دووەم ڕاستەوخۆ پەلە دادەمەزرێنێت.
- `with_zeroed`: `cap` بایت بارنامە دەکات و سفر ڕوون دەکاتەوە، بەرزییە دەرکەوتووەکە وەک قەبارە یەکسانە.
- `from_slice`: بارنامە دەکات و `src` کۆپی دەکات، بەرزییە دەرکەوتووەکە وەک درێژی ڕوڵە یەکسانە.
- `cap` / `len` / `is_empty`: قەبارە، بەرزییە دەرکەوتوو، و هەڵسەنگاندنی بەتاڵی.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: ناونیشانی یەکەم بایت و پێشکەوتی دەرکەوتوو.
- `clear` / `truncate` / `set_len`: شاردنەوەی هەموو بایتەکان، کورتکردنەوە، و گۆڕینی بەرزییە دەرکەوتوو؛ `set_len` `unsafe` یە، کاتی زۆربوون لە قەبارە کورت دەکرێت بۆ قەبارە.
- `hint_hugepage`: داواکردن لە هێڵی ناوکی بۆ پشتگیریکردنی ئەم بارنامەیە بە پەڕە گەورە، `false` واتە پشتگیریکردن نییە، ئاگادارکراو یان بایتنی بۆ ئاگادارکردنەوە نییە.

بەهای بەتاڵ ئاماژەیەکی ناسێنراو بە ناونیشانی `ALIGN_4K` بەکاردێنرێت، ڕوڵی سفر درێژی هێشتا ڕێکخراوە؛ `Deref`، `AsRef` و `AsMut` هەموو ئاماژەی پێشکەوتی دەرکەوتوو دەکەن. توکنی `IoBuf` ناونیشان، قەبارە و درێژی یە، `IoBufMut` قەبارەی تەواوی بەش دەبەخشێت بۆ ناوکی.

### ڕووکاری تەسک

`Slice<B>` لەسەر بۆفەری خوارەوە `start..end` پاشەکەوت دەکات، دوو جێگیری پڕکراو بۆ `u32`، `Slice<Vec<u8>>` بەتەواوی 32 بایتە، و ڕوڵکردنی دووبارە بارنامە ناکات.

- `Slice::new` / `new_mut`: بەپێی پێشکەوتی ڕوونکراوە و قەبارەی نووسێنراو جێگیری هەڵدەسەنگێنێن؛ زۆربوون لە سنوور `BufError::SliceOutOfBound` دەگەڕێنێتەوە، کاتێک جێگیری کۆتایی لە `u32` ناگونجێت `CapOverflow` دەگەڕێنێتەوە.
- `into_inner` / `as_inner` / `as_inner_mut`: گەڕاندنەوە یان بەردەستکردنەوەی خاوەندار، دوو دووەم لە ڕووكارەکە دەکرێنەدەر.
- `start` / `end` / `range`: جێگیری ڕاستەوخۆی ڕووكار لە بۆفەری خوارەوە.
- `sub_slice` / `sub_slice_mut` / `flatten`: بەردەوامبوونی ڕوڵکردن، یان یەکخستنی دوو ڕووكار بۆ یەک.
- `IoBufExt::try_slice` / `slice`: بۆ هەر بۆفەرێکی خوێندنەوە-تەنها ڕووكار دروست دەکات، `slice` کاتی زۆربوون لە سنوور پەلە دادەمەزرێنێت.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: بۆ هەر بۆفەرێکی نووسێنراو ڕووكاری نووسێنراو دروست دەکات.

`Slice` `IoBuf`، `IoBufMut` و `SetLen` جێبەجێ دەکات: لە جیابوونەوەدا ناونیشانی خوارەوە بۆ سەرەتای دەرکەوتوو گواستەوە دەکات، توکن بلۆکی تەواوی بارنامە هەڵدەگرێت، و لە گەڕانەوەدا بەپێی توکن هەمان ڕووكار دووبارە دروست دەکرێت.

### ڤێکتۆری دوو بەشی

`IoPair<A, B>` جۆفتەی دوو بۆفەرە، خانەکان باوەن، لە یەک فەرماندا دوو بەش دەخرێنەژوور.

- `new` / `into_inner`: پیچەرەوە و گەڕاندنەوەی دوو خاوەندار.
- `IoVecBuf`: `vec_len` هەمیشە 2 یە، `total_len` کۆی دوو درێژی ڕوونکراوە یە، `into_raw_vec` زۆرترین دوو نرخی نووسێنێت.
- `IoVecBufMut`: `total_cap` کۆی دوو قەبارە یە، `into_raw_mut_vec` زۆرترین دوو نرخی نووسێنراو نووسێنێت، `set_vec_len` سەرەتا یەکەم بەش پڕ دەکاتەوە و دووەم بارنامە دەکات.

دوای جیابوونەوەی یەکەم بۆفەر، سەنگەر سەرەتا توکن هەڵدەگرێت، کاتێک جیابوونەوەی دووەم پەلە دادەمەزرێت سەنگەر یەکەم دەگەڕێنێتەوە، نە هەڵدەستێنێت نە دووبارە ئازاد دەکات.

### خاوەندی ناوکی

`LocalBuf` و `LocalBufMut` تەنها بۆ یەک کۆڕن، هژمارکردنی ئاماژە لە `Cell<u32>` دایە، و جۆرەکە نە `Send` و نە `Sync` ناسێنراوە.

`LocalBuf` سێ شێوەی هەڵگرتن هەیە: بارەی نەپەڕی 23 بایت (`INLINE_CAP`) ناوکی خاوەردا هەڵدەگرێت؛ بارەی ستاتیکی بڕوانای `&'static [u8]` هەڵدەگرێت؛ بارەی گەورەتر بۆ بلۆکی هاوبەش دەکرێت. بلۆکی هاوبەش دوو جۆری سەر هەیە: بلۆکی ئاسایی 16 بایتی `RcShared` لەگەڵ بارە لە یەک دابەشکراوەدان دەخەنەوە، سەری جیابووتەوە `DetachedShared` بەجدا دابەشکراو دەکات و ئامانجی بۆ بلۆکی خاوی بە قەبارەی ڕاستەوخۆیە. تەنها `LocalBuf` `Clone` دەیەکات: بارەی ناوکی بایت بە بایت کۆپی دەکرێت، بارەی ستاتیکی هاوبەشە، بلۆکی هاوبەش ژمارەی هاوبەشی یەک زیاد دەکات.

- `new` / `from_static`: بەهای بەتاڵ بارنامە ناکات، باری ستاتیک کۆپی ناکات.
- `copy_from_slice`: بارەکە ناو خاوەردی ناوکی یان بلۆکی هاوبەشی ئاسایی کۆپی دەکاتەوە.
- `from_vec`: بارەی نەپەڕی `INLINE_CAP` ناوکی کۆپی دەکرێت؛ بارەی گەورەتر ڕاستەوخۆ دابەشکراوی ڕووینی `Vec` دەگرێت، ناکۆپی دەکات و ڕەدیف دابەشکردن ناکات؛ ڕووینی بەتاڵ وەک کۆپی ئاسایی دەمێنرێتەوە و خۆی ڕەش دەکرێتەوە.
- `len` / `is_empty` / `as_slice`: بایتە دەرکەوتووەکان.
- `slice`: باری ناوخۆیی بۆ بەهای ناوخۆیی نوێ کۆپی دەکرێت؛ بارە ستاتیک و بلۆکی هاوبەش بەبێ کۆپی هاوبەشن، بلۆکی هاوبەش سەرەتا یەک زیاد دەکات و دواتر ئاماژە پێش دەبەخșێت.
- `split_to` / `split_off`: لە شوێنە دیارکراودا بایتە دەرکەوتووەکان بۆ دوو بەش دابەش دەکرێن، بلۆکی هاوبەش تەنها ئاماژە زیاد دەکات و ئاماژە دەگوازێنێتەوە، باری ناوخۆیی لە شوێنی خۆی کۆپی دەکرێت.
- `try_into_mut`: تەنها کاتێک بارە بلۆکی هاوبەشی ئاسایی یان بلۆکی سەری جیابووتەوەیە و `ref_cnt == 1` بێ سەرکەوتووە؛ ناوکی، ستاتیکی، هەتا خاوەنێکی تر هەیە، و بلۆکی پۆڵکراو ڕاستەوخۆ دەگەڕێنەوە. بلۆکی سەری جیابووتەوە هەمان کات لە سەردا جیابووەوە، بە بنکەی ڕەسەن و توانا بۆ بفری گۆڕاوی بەبێ سەر ڕەگەز دەکرێتەوە. لە سەرکەوتندا `len > 0` لە `ptr` هەتا کۆتای بلۆک هەموو نووسینکراوە، `len == 0` ڕاستەوخۆ پێش‌سەر ڕەش دەکرێتەوە.

`IoBuf::into_raw` ی `LocalBuf` باری ناوخۆیی نەبەتاڵ سەرەتا بۆ بلۆکی هاوبەش هەڵدەگرێت، لێوەردانی توکن ناونیشانی گەیەنراو بۆ ناوکی نادەبێت؛ ناوخۆیی بەتاڵ ناونیشانی ناسێنراوی سفر درێژی دەگەڕێنێتەوە. توکنی `LocalRaw` بەهای ڕەسەنی تەواو هەڵدەگرێت، `from_raw` ڕاستەوخۆ دەگەڕێنێتەوە.

`LocalBufMut` ڕێڕەی ناوکی نییە، و `Clone` نایەکات: `with_cap` کاتێک `cap > 0` بلۆکی خاوی بە قەبارەی `cap` بایت بەبێ هیچ سەرێک دابەشکراو دەکات، هیچ سەرێکی بەس نییە، بۆیە داوای 4 KiB ڕاستەوخۆ دەکەوتە قەبارەی 4 KiBی دابەشکەرەکە؛ `cap == 0` وەک `new` دابەشکردن ناکات. تازەکردنەوەی تایبەت ڕاستەوخۆ بلۆکی خاوی ڕەش دەکاتەوە.

- `len` / `cap` / `is_empty` / `remaining_mut`: درێژی دەرکەوتوو، قەبارە، هەڵسەنگاندنی بەتاڵی و ماوەی نووسێنراو.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: خوێندنەوە/نووسینەوەی بایتە دەرکەوتووەکان و گۆڕینی درێژی، `set_len` `unsafe` یە.
- `clear`: هەموو بایتەکان شاردنەوە، و کاتێک خاوەنی یەکەمە پێش‌سەری بەتاڵبوونەوە لە سەر بلۆکەوە بۆ توانای دەگەڕێتەوە؛ بلۆکی سەری جیابووتەوە هەمان کات لە سەردا جیابووەوە، بۆ بارۆری بەبێ سەر ڕەگەز دەکرێتەوە.
- `reserve`: کاتێک توانای ماوە بەسە دابەشکردن ناکات؛ کاتێک خاوەنی یەکەمە و بلۆکی تەواو بەسە پێش‌سەر بۆ سەر بلۆکەوە دەبەستێت و پێش‌سەر ڕەش دەکرێتەوە؛ ئەگەر نەبێت بلۆکی خاوی نوێ دابەشکراو دەکات، توانا گرتە لە نەخشەی `len + additional`، `GROW_MIN` (64) و دوو هەڵەی توانای پێشوو، پاشان پێش‌سەر کۆپی دەکات.
- `put_slice` / `put_u8`: سەرەتا شوێنی دڵنیادەکات و دواتر زیاد دەکات.
- `split_to_frozen` / `freeze`: یەکەم `at` بایت یان هەموو بارە بۆ `LocalBuf` تەنها خوێنراو سەوژدراو دەکات، لەگەڵ بەڕێوەبەری گۆڕاو لە یەک بلۆکدا بە بەشەکانی سەرانسەرنەکەوتووە؛ بلۆکی بەبێ سەر لە یەکەم هاوبەشیکردندا سەری جیابووتەوە پێی زیاد دەکرێت، `freeze` بۆ بارەی نەپەڕی `INLINE_CAP` بۆ کۆپی ناوکی دەگۆڕێت و بلۆکی خاوی ڕەش دەکاتەوە.

`LocalMutRaw` توکنە بۆ ناوکی؛ `into_raw` ی `LocalBufMut` پێشکەوتی دەرکەوتووی دەبەخشێت، `into_raw_mut` قەبارەی تەواوی بەش دەبەخشێت.

### پوولی بلۆکی پەڕە

`SizeClass` پێنج قەبارەی بلۆکە، `CLASS_CNT` 5 یە.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` بەپێی 1، 2، 4، 16 و 64 KB.
- `block_per_arena`: سێ قەبارەی یەکەم بۆ هەر بەشی پەڕەی بلۆک 64 بلۆکن، `K16` 32 بلۆکە، `K64` 16 بلۆکە.
- `arena_byte_len`: قەبارەی بلۆک زۆربوون لە ژمارەی بلۆک، هەمیشە ڕێژەیەکی تەواوی 4KB یە.
- `for_size`: بچووکترین قەبارە کە ئەم قەبارەیە دەگرێت، سفر یان زۆرتر لە 64 KB `None` دەگەڕێنێتەوە.

`PoolCfg` ڕێکخستنی ڕادەربڕین تشریح دەکات، `new` بەدوای خۆی بەشی پەڕەی بلۆک ڕادەبڕێت، دوای دوو تیکی بەتاڵی پەیوەندیدار ڕادەبڕێت.

- `with_min_keep_arena` / `min_keep_arena`: ژمارەی لانی کەمی بەشی پەڕەی بلۆک کە کاتی بەتاڵی هەر قەبارەیەک دەیگرێتەخۆ.
- `with_idle_tick_min` / `idle_tick_min`: چەند تیکی بەتاڵی پەیوەندیدار پێویستە پێش ڕادەربڕین.

`BufPool` لەناو کەلۆکی تاکدا پێنج پلەی ناوچەی بلۆکی پەیژە هەڵدەگرێت، هەر ناوچەی بلۆکی پەیژە ڕاستەوخۆ لە کەرکیلێنەوەی ڕادەست دەکات، بارۆری بلۆکەکان لە نەخشەی بیتی `u64`دا پڕە کراوە: بۆیتەکانی بەتاڵی 64 ناوچەی بلۆکی پەیژەی یەکەم ناوکی ڕاکەوتن هەڵدەگرێت، زیاتریان لە نەخشەی بیتی تەواوکەرەوەدان. دابەشکردن و گەڕاندنەوە ڕێڕەی گەرمی ناوکییە؛ لە گەڕاندنەوەدا تەنها کاتێک ناوچەی بلۆکی پەیژە لە ڕەق تەواو بۆ هەیە بەتاڵ دەگۆڕێت کە باڵی بەتاڵ نووسین دەکات، لە بارۆری تر نەخشەی بیتی تەماشا ناکات. بارۆری ڕاکەوتن لە `UnsafeCell`دان، هەر کارەکردنەکە تەنها لەناو هەمان داواکارییەکدا یەکێکی گرتنی تایبەت دەگرێت و ڕاستەوخۆ تەواو دەبێت، هیچ کۆنفلێکتی گرتن ڕەشە، و پشکنینی ڕەوتی `RefCell` نەدرێژێنرێتەوە؛ `handle_cnt` لە یەکەم خانەی ستروکتووردان، لەگەڵ ژمارەی `Rc` و خانەی گەرمی یەکەم ڕاکەوتن هەمان هێڵی کشی بەش دەکات، ڕێڕەی گەڕاندنەوە یەکەم ئێستایان دەخوێنێتەوە، پاشان بڕیار دەدات ئایا بارۆری بەتاڵ تەماشا دەکات یان ناکات.

- `new` / `with_cfg` / `cfg`: دروستکردنی پوول و خوێندنەوە یان دیاریکردنی ڕێکخستن.
- `alloc` / `alloc_for`: بلۆکی قەبارەی دیارکراو یان بچووکترین قەبارەی گونجاو لێدەدات، دووەم بۆ سفر و قەبارەی زۆر گەورە `None` دەگەڕێنێتەوە.
- `trim_idle_rss`: ژمێری نانی ڕووشانەوەی نوێ دەگرێت، بەپێی تێکڕای جوڵاوەی ڕێژەیی گەورە-ژمێری ئاستی بەرز هەڵدەسەنگێنێت، ناساندنی بەشی پەڕەی بلۆکی بەتاڵ ڕادەبڕێت یان پەڕە دایمییەکان لە شوێن هەڵدەستێنێت، ژمارەی ڕادەبڕین دەگەڕێنێتەوە.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: بلۆکە چالاکەکان، بەشەکانی پەڕەی بلۆکی ناسێنراو و ژمارەی بایتە ناسێنراوەکان.
- کۆپیکردن تەنها ژمارەی دەستڕاوە زیاد دەکات؛ کاتێک دوایین دەستراو ئازاد بێت، بەشەکانی پەڕەی بلۆکی تەواو بەتاڵ ڕاستەوخۆ ڕادەبرێن، بەشە چاڵاکەکان لە کاتی گەڕانەوەی دوایین بلۆک خۆ ئازاد دەبن.
- `ReclaimHook` جێبەجێ دەکات، `on_reclaim` بۆ `trim_idle_rss` دەنێرێتەوە.

`PooledBuf` بلۆکی نووسێنراوی لێدانەیە، لەناوبردن، ڕاگرتن یان ئازادی توکن هەموو بلۆک دەگەڕێننەوە بۆ بەشی پەڕەی بلۆک.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: درێژی دەرکەوتوو، قەبارەی بلۆک، قەبارە و گۆڕینی درێژی.
- `as_slice` / `as_mut_slice` / `set_len`: بایتە دەرکەوتووەکان و گۆڕینی درێژی `unsafe`.
- `freeze`: بایتە دەرکەوتووەکان بۆ `LocalBuf` ڕادەگرێت، سەرەوە گۆڕدەکرێت بۆ سەرەوەی بلۆک لەگەڵ گەڕانەوەی ئازادکردنی تایبەت؛ تەنانەت کاتێک هەموو دەستڕاوەکانی پوول ئازاد بێن، لەناوبردنی دوایین ڕووكار بلۆک دەگەڕێنێتەوە بۆ بەشی پەڕەی بلۆکی ڕاست، بەهای بەتاڵ ڕاستەوخۆ دەگەڕێتەوە.
- `IoBuf`، `IoBufMut` و `SetLen` جێبەجێ دەکات؛ توکنی `PooledRaw` بلۆکی تەواو هەڵدەگرێت.

### ڕێکخەرەکان

`ReadRentExt`، `WriteRentExt`، `ReadAtRentExt` و `WriteAtRentExt` بۆ هەموو ڕووبەرە دەستخراوەکان جێبەجێ دەکرێن، ڕاستەوخۆ `impl Future` دەگەڕێننەوە، بەبێ boxing.

- `read_exact`: هەموو `0..buf_cap()` پڕ دەکاتەوە؛ یەکەم چرخ ڕاستەوخۆ بفر بۆ ڕەهێر دەدات، `Slice` پێی نابەسێنێت، پڕبوونی لێیەوە دەگەڕێت، تەنها کاتی خوێندنی بەش یان `Interrupted` بە ناو ڕۆڵی بەردەوامی دەچێت؛ توانای سفر ڕاستەوخۆ سەرکەوتنە، زۆرتر لە `u32::MAX` پێش ڕادەستکردن ڕەت دەکرێتەوە؛ کۆتایی زووی ڕەهێر ڕاپۆرتی `UnexpectedEof`، ڕەهێر بفر کەمتر کرد ڕاپۆرتی `InvalidData`.
- `write_all`: هەموو پێش‌سەری ئامادەکراو دەنووسێتەوە؛ یەکەم چرخ هەمان ڕاستەوخۆ بفر ڕادەست دەکات، یەک جار نووسینی تەواو لێیەوە دەگەڕێت؛ گرتنەوەکە تەنها یەک بایت نەگرت ڕاپۆرتی `WriteZero`.
- `write_vec_all`: بەپێی `total_len` هەموو ڤێکتۆر نووسین دەکات، دوای نووسینی بەشەوار، ئاماژەی ناوەوەیی بایتە وەرگیراوەکان دەشارێتەوە، خولی داهاتوو لە شوێنی ڕاست بەردەوام دەبێت.
- `read_exact_at`: بە `&self` لە `off` ڕاستەوخۆ خوێندنەوەی شوێنپێوە دەکات، جێگیری بەپێی پێشکەوت پێش دەبەخșێت؛ کاتێک جێگیرییەکان زۆربوون لە `u64` `BufError::OffsetOverflow` دەردەبڕێت.
- `write_all_at`: بە `&mut self` نووسینی شوێنپێوەی تایبەت دەکات، هێنانی نووسینە ڕەوانەکان لەسەر هەمان دەستراو ڕادەبڕێت.

لە هەر ئەرکێکدا کاتی هەڵە، بۆفەر لەگەڵ هەڵەکە دەگەڕێتەوە.

### کۆپی بەڕێوەچوو

`copy_managed` و `copy_managed_pooled` هەر جووتە لەسەری خێنەری بەڕێوەچوو بۆ کۆتایی نووسین دەنووسن، جووتە سەرەتا بۆ شوێنی پارە کۆپی دەکرێت، پاشان `consume` دەیەخاتەژوورەوە، و دواتر بۆ نووسین دەنێردرێت، بۆیە نووسین لە بۆفەری ڕینگای خێنەر نەهێندراو نییە.

- `copy_managed`: یەکەم چرخ `LocalBufMut` خاوی بە 64 KB جێگیر دابەشکراو دەکات، پاشان هەر چرخەکە دوای `clear` پێی `put_slice` دەکات.
- `copy_managed_pooled`: یەکەم جار بەپێی قەبارەی جووتە بچووکترین بلۆکی گونجاو لە پوول وەرδέگرێت، کاتێک جووتە گەورەتر دەبێت زۆرترین دەگات بۆ `K64`، زۆرتر لە هەموو قەبارەکان `InvalidInput` دەردەبڕێت؛ بلۆکی پارە لە پوولەوەیە، شکست یان هەڵوەشاندنەوە ڕاستەوخۆ دەگەڕێنێتەوە.
- هەردووکیان ژمارەی گشتی بایتە وەرگیراوەکان لە کۆتایی نووسین دەگەڕێننەوە، زۆربوونی ژمارە لە `u64` `InvalidData` دەردەبڕێت.

جیاوازییەکی هەردووکیان تەنها لە سەرچاوەی شوێنی پارەیە: یەکەم خۆی بلۆکی بیرامەگەلە دروست دەکات، دووەم بلۆکی پوول دووبارە بەکاردەهێنێت.

### دەستڕاوی بایتی بەیە

کاتێک پێویستی `bytes` بەیە چالاک بکرێت، `ByteBuf` `Bytes` ی ڕۆونە پیچ دەکاتەوە، `ByteBufMut` `BytesMut` پیچ دەکاتەوە، هەردووکیان `#[repr(transparent)]` ن.

- `ByteBuf`: `new`، `into_inner`، `as_inner`، و گۆڕینەوەی دووئاستی لەگەڵ `Bytes`؛ `IoBuf` جێبەجێ دەکات، توکن ڕاستەوخۆ `Bytes` یە.
- `ByteBufMut`: `new`، `with_cap`، `into_inner`، `as_inner`، `as_inner_mut`، `freeze`؛ `IoBuf`، `IoBufMut` و `SetLen` جێبەجێ دەکات، ناونیشانی نووسین قەبارەی تەواو لەبەر گرتووە.

### هەڵەکان

`BufError` سێ شێوەی `CapOverflow { cap }`، `SliceOutOfBound { start, end, limit }` و `OffsetOverflow { off, delta }` هەیە، لە کاتی گۆڕین بۆ `io::Error` هەموو دەنێردرێن بۆ `InvalidInput`.
