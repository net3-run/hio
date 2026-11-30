[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio ئىجرا ۋاقتىنىڭ بۇffer ئاساس قاتلامى؛ بىر ھەستلىك ۋاقىئە ھالقى ئۈچۈن تەڭلەشكەن ساقلاش، يېرىك كۆرۈنمە، ئاتوم ئەمەس يەرلىك ئىگىلىك، بەت تەڭلەشكەن بەت بۆلەكلىك يىغنى ھەم قۇتۇلۇشماس ئوقۇش-يازىش بىرىكمىلىرىنى تەمىنلەيدۇ.

تاماملىنىش تۈرىدىكى ئوقۇش-يازىش چاقىرىق كېرنېل بۇfferنى تۇتقان ۋاقىتتا، ئىشلەتكۈچى ھالىتىدە بىرلا ئىگى كۆرسەتمە قالدۇرماسلىق كېرەك؛ قايتىپ كەلگەندىن كېيىن بۇffer ئەسلىدەك تاپشۇرۇپ قايتۇرۇلىدۇ. `hio_buf` بۇ چەكلىمىلەرنى تىپ ئۆلچىمى قىلىپ بېكىتىدۇ: ئادرېس ھاياتلىق مۇددىتى ئىچىدە مۇقىم بولىدۇ، ئىگىلىك پۈتۈنلۈك تاپشۇرۇپ بېرىلگەندىن كېيىن قايتا قۇرۇلىدۇ، مەغلۇبىيەت ياكى بىكار قىلىشتا ھېچقا تەقسىمات يوقىلمايدۇ.

## ۋاھىلىك ئالاھىدىلىكلەر

- تاپشۇرۇشتا باشقا كۆرسەتمە قالدۇرمايدۇ: توكن پۈتۈن بۆلەكنىڭ ئىگىلىكىنى تۇتىدۇ، كېرنېل ئىشلىتىش جەريانىدا يۆلەس كۆرسەتمە بولمايدۇ.
- ئادرېس مۇقىم: ئىچكى يۈك تاپشۇرۇشتىن بۇرۇن ئورتاق بۆلەككە كۆتۈرۈلىدۇ، توكن يۆتكەلگەندە كۆرسەتمە يۇققلمايدۇ.
- يېرىك كۆرۈنمە: سېرىلما `u32` بىلەن ساقلانىدۇ، تەكرار كېسىشتە يەنە تەقسىمات ئېلىنمايدۇ.
- ئاتوم ئەمەس سانلىق: بىر ھەست ئىچىدە ئاددىي پۈتۈن سان بىلەن ئىگىلىك سانى ساقلىنىدۇ، ئاتوم بۇيرۇقلارغا كېرەكسىز.
- يىغنىلاشتۇرۇلغان نۆل كۆچۈرۈش: مۇزلاش پەقەت ئىگىلىكنى تاپشۇرىدۇ، بۆلەك ئاخىرقى كۆرۈنمە بوشاتقاندا قايتۇرۇلىدۇ.
- بوش يىغىش: ئاكتىپ يۇقىرى سەۋىيە بويىچە ماسلىشىشنى ئاجرىتىش ياكى يەسلىك بەتلەرنى ئورۇندا تاشلاش بېكىتىلىدۇ.
- مەغلۇبىيەتتە بۇffer يوقىلمايدۇ: بىرىكمە خاتالىق ۋە بۇfferنى بىللە قايتۇرىدۇ.
- ئىختىيارىي `bytes`: `Bytes` ۋە `BytesMut` نىڭ ئورالماسىنى تەمىنلەيدۇ.

## ھۆججەت لايىھىسى

- `src/lib.rs`: مودۇل ئېلان قىلىش، بارلىق ئامما تىپلار crate يىلتىزىدىن ئېلىنىدۇ.
- `src/error.rs`: `BufError` ۋە `io::Error` غا ئايلاندۇرۇش.
- `src/sys.rs`: ياشىرما سىستېما چاقىرىقلار، چوڭ بەت ئەسكەرتىش، بەت بۆلەكلىك ماسلاش ۋە بوشاتىش، يەسلىك بەت تاشلاش.
- `src/raw.rs`: `IoPair`، ھەم ئىختىيارىي `bytes` باغلانما ئاستىدىكى `ByteBuf` ۋە `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` ۋە `AlignedBuf`.
- `src/slice.rs`: `Slice` ۋە ئوقۇش-يازىش تەرەپتىكى كېسىش كېڭەيتىش ئالاھىدىلىكلىرى `IoBufExt`، `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`، `LocalBufMut` ۋە توكنلار `LocalRaw`، `LocalMutRaw`.
- `src/pool.rs`: `BufPool`، `PoolCfg`، `PooledBuf`، `PooledRaw`، `SizeClass` ۋە `CLASS_CNT`.
- `src/comb.rs`: تۆت خىل بىرىكمە ئالاھىدىلىكلىرى، ھەم `copy_managed` ۋە `copy_managed_pooled`.
- `examples/buf_basic.rs`: تولۇق ئىجرا قىلىنىدىغان نامۇنى.

## ئىشلىتىش ۋە ئارايۈز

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

تولۇق ئىجرا قىلىنىدىغان نامۇنىنى [examples/buf_basic.rs](../../examples/buf_basic.rs) دىن كۆرۈڭ.

## ئارايۈز

### تەڭلەشكەن ساقلاش

`AlignedBuf` نىڭ باشلىنىش ئادرېسى `ALIGN_4K` (4096 بايت) بويىچە تەڭلەنگەن، تۈزۈم جەسىمى 24 بايت ئىگىلەيدۇ، بىۋاسىتە ئوقۇش-يازىش ئۈچۈن خىزمەت قىلىدۇ؛ ئۇ پۈتۈن تەقسىماتنى بىرلا ئىگىلىدۇ، خىل ئارقىسىدا يۆتكىلىدۇ، لېكىن يېزىلىدىغان بايتلارنى ئورتاقلىق قىلمايدۇ.

- `try_with_cap` / `with_cap`: `cap` بايت تەقسىمات قىلىدۇ، كۆرۈنۈيدىغان ئۇزۇنلۇق نۆل؛ لايىھە ئىپادە قىلالماسلىنىدا ئالدىنقى `BufError::CapOverflow` قايتۇرىدۇ، كېيىنكى بىۋاسىتە پانىك قىلىدۇ.
- `with_zeroed`: `cap` بايت تەقسىمات قىلىپ نۆل بىلەن باشلىيدۇ، كۆرۈنۈيدىغان ئۇزۇنلۇق سىغىمغا تەڭ.
- `from_slice`: تەقسىمات قىلىپ `src` نى كۆچۈرىدۇ، كۆرۈنۈيدىغان ئۇزۇنلۇق كېسىك ئۇزۇنلۇقىغا تەڭ.
- `cap` / `len` / `is_empty`: سىغىم، كۆرۈنۈيدىغان ئۇزۇنلۇق ۋە بوشلۇق تەكشۈرۈش.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: بىرىنچى بايت ئادرېسى ۋە كۆرۈنۈيدىغان ئالدى قىسىم.
- `clear` / `truncate` / `set_len`: بارلىق بايتلارنى يوشۇرۇش، كېسىش، كۆرۈنۈيدىغان ئۇزۇنلۇقنى تەڭشەش؛ `set_len` `unsafe` بولۇپ، سىغىمدىن ئاشقاندا سىغىمغا كېسىدۇ.
- `hint_hugepage`: كېرنېلدىن بۇ تەقسىماتنى چوڭ بەتلەر بىلەن قوللاشنى ئىلتىماس قىلىدۇ، `false` بولسا قوللىمايدىغانلىق، رەت قىلىنغانلىق ياكى ئەسكەرتىلىدىغان بايت يوقلۇقنى كۆرسىتىدۇ.

بوش قىممەت ئادرېسى `ALIGN_4K` بولغان يۆلەس كۆرسەتمىنى ئىشلىتىدۇ، نۆل ئۇزۇنلۇقلۇق كېسىك ئىنچانە قانۇنىي؛ `Deref`، `AsRef` ۋە `AsMut` ھەممىسى كۆرۈنۈيدىغان ئالدى قىسىمغا كۆرسىتىدۇ. `IoBuf` توكنى ئادرېس، سىغىم ۋە ئۇزۇنلۇق، `IoBufMut` بولسا پۈتۈن سىغىمنىمۇ كېرنېلغا تاپشۇرىدۇ.

### يېرىك كۆرۈنمە

`Slice<B>` تۆۋەن قاتلامدىكى بۇffer ئۈستىدە `start..end` نى ساقلايدۇ، ئىككى سېرىلما `u32` غا قىسىلىدۇ، `Slice<Vec<u8>>` دەل 32 بايت، يەنە كېسىشتە تەقسىمات ئېلىنمايدۇ.

- `Slice::new` / `new_mut`: ماساۋۇرۇلغان ئالدى قىسىم ۋە يېزىلىدىغان سىغىم بويىچە دائىرىنى تەكشۈرىدۇ؛ چەككە ئاشقاندا `BufError::SliceOutOfBound` قايتۇرىدۇ، ئاخىرقى سېرىلما `u32` غا سىغمايدىغاندا `CapOverflow` قايتۇرىدۇ.
- `into_inner` / `as_inner` / `as_inner_mut`: ئىگىنى ئېلىۋېلىش ياكى قاراز قىلىش، كېيىنكى ئىككىسى كۆرۈنمىدىن چىقىپ كېتىدۇ.
- `start` / `end` / `range`: كۆرۈنمىنىڭ تۆۋەن قاتلامدىكى بۇffer ئىچىدىكى مۇتلەق سېرىلما.
- `sub_slice` / `sub_slice_mut` / `flatten`: داۋاملىق كېسىش، ياكى ئىككى قاتلاملىق كۆرۈنمىنى بىر قاتلامغا بىرلەشتۈرۈش.
- `IoBufExt::try_slice` / `slice`: ھەر بىر پەقەت ئوقۇلىدىغان بۇffer ئۈچۈن كۆرۈنمە كېسىدۇ، `slice` چەككە ئاشقاندا پانىك قىلىدۇ.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: ھەر بىر يېزىلىدىغان بۇffer ئۈچۈن يېزىلىدىغان كۆرۈنمە كېسىدۇ.

`Slice` `IoBuf`، `IoBufMut` ۋە `SetLen` نى ئىجرا قىلىدۇ: يېشىلغاندا تۆۋەن قاتلام ئادرېسى كۆرۈنۈيدىغان باشلىنىش نۇقتىسىغا ئالغا سىيرىلىدۇ، توكن پۈتۈن تەقسىماتنى تۇتىدۇ، تەكشۈرۈلگەندە توكن بويىچە ئوخشاش كۆرۈنمە قايتا قۇرۇلىدۇ.

### ئىككى قىسىملىق ۋېكتور

`IoPair<A, B>` ئىككى بۇffer دىن تۈزۈلگەن جۈپ، ئىيالار ئامما، بىر قېتىم چاقىرىش بىلەن ئىككى قىسىمنى تاپشۇرغىلى بولىدۇ.

- `new` / `into_inner`: ئىككى ئىگىنى ئوراپ ۋە قايتا ئېلىش.
- `IoVecBuf`: `vec_len` ھەمىشە 2، `total_len` ئىككى ماساۋۇرۇلغان ئۇزۇنلۇقنىڭ يىلغىسى، `into_raw_vec` ئەڭ كۆپ ئىككى ئەنڭگە يېزىدۇ.
- `IoVecBufMut`: `total_cap` ئىككى سىغىمنىڭ يىلغىسى، `into_raw_mut_vec` ئەڭ كۆپ ئىككى يېزىلىدىغان ئەنڭگە يېزىدۇ، `set_vec_len` بىرىنچى قىسىمنى تولدۇرۇپ ئاندىن ئىككىنچى قىسىمغا تەقسىمات قىلىدۇ.

بىرىنچى بۇffer يېشىلغاندىن كېيىن ئالدى بىلەن ساقچى توكننى تۇتىدۇ، ئىككىنچى يېشىلشتە پانىك قىلغاندا ساقچى بىرىنچىنى ئەسلىگە قايتۇرىدۇ، ھېچقا يوقىلمايدۇ، ھېچقا ئىككى قېتىم بوشاتىلمايدۇ.

### يەرلىك ئىگىلىك

`LocalBuf` ۋە `LocalBufMut` پەقەت بىر ھەستقا تەۋە، رېفېرېنس سانلىق `Cell<u32>` دا ساقلىنىدۇ، تىپ ھەرقايسى `Send` ۋە `Sync` ئەمەس دەپ بەلگىلەنگەن.

`LocalBuf` نىڭ ئۈچ خىل ساقلاش ئۇسۇلى بار: 23 بىت (`INLINE_CAP`) دىن ئېشىپ كەتمىگەن يۈك قىممەتنىڭ ئىچىدە ساقلىنىدۇ؛ ستاتىك يۈك `&'static [u8]` دىن بۆرۈكلىنىدۇ؛ چوڭراق يۈكلەر ھەمبەھىرە بۆلۈككە قويۇلىدۇ. ھەمبەھىرە بۆلۈكنىڭ ئىككى خىل باشلىقى بار: ئادەتتىكى بۆلۈكتە 16 بىت `RcShared` بىلەن يۈك بىرلىكتە بۆلۈنگەن جايغا سىغىلىدۇ، بۆلۈنمەش باش `DetachedShared` ئايرىم بۆلۈنىدۇ، ئۇ دەلىك چوڭلۇقتا بېشىز بۆلۈككە كۆرسىتىدۇ. پەقەت `LocalBuf` `Clone` نى ئىجرا قىلىدۇ: سىزىقلىق يۈك بىت بىت سۈرۈلىدۇ، ستاتىك يۈك ھەمبەھىرە قىلىنىدۇ، ھەمبەھىرە بۆلۈكنىڭ سەننىشى بىر ئېشىدۇ.

- `new` / `from_static`: بوش قىممەت تەقسىمات قىلمايدۇ، ستاتىك يۈك كۆچۈرۈلمەيدۇ.
- `copy_from_slice`: يۈكنى سىزىقلىق قىممەتكە ياكى ئادەتتىكى ھەمبەھىرە بۆلۈككە سۈرىدۇ.
- `from_vec`: `INLINE_CAP` دىن ئېشىپ كەتمىگەن يۈك سىزىقلىق سۈرۈلىدۇ؛ چوڭراق يۈك بىۋاسىتە `Vec` نىڭ يىغاق بۆلۈمىنى ئۆزىگە ئالىدۇ، سۈرۈشمۇ، قايتا بۆلۈشمۇ قىلىنمايدۇ؛ بوش ۋېكتور ئادەتتىكى سۈرۈش بويىچە بېھىش قىلىنىپ ئۆزى بوشىتىلىدۇ.
- `len` / `is_empty` / `as_slice`: كۆرۈنۈيدىغان بايتلار.
- `slice`: ئىچكى يۈك يېڭى ئىچكى قىممەتكە كۆچۈرۈلىدۇ؛ ستاتىك ۋە ئورتاق بۆلەك نۆل كۆچۈرۈش ئارقىلىق ئورتاقلىشىلىدۇ، ئورتاق بۆلەك ئالدى بىلەن بىر قوشۇلۇپ ئاندىن كۆرسەتمە ئالغا سىيرىلىدۇ.
- `split_to` / `split_off`: بەلگىلەنگەن ئورۇندا كۆرۈنۈيدىغان بايتلارنى ئىككەگە بۆلىدۇ، ئورتاق بۆلەك پەقەت رېفېرېنسىنى قوشۇپ كۆرسەتمىنى يۆتكەيدۇ، ئىچكى يۈك ئورۇنىدا كۆچۈرۈلىدۇ.
- `try_into_mut`: پەقەت يۈك ئادەتتىكى ھەمبەھىرە بۆلۈك ياكى بۆلۈنمەش باش بۆلۈك بولۇپ `ref_cnt == 1` بولغاندا مۇۋەپپەقىيەتلىك بولىدۇ؛ سىزىقلىق، ستاتىك، باشقا ئىگىلەر مەۋجۇت بولغان ھەمدە يىغاقلاشقان بۆلۈكلەر ئاسلىق ھالەتتە قايتۇرۇلىدۇ. بۆلۈنمەش باش بۆلۈك بولسا باشلىقمۇ بىللە بۆلۈنۈپ، ئەسلى ئاساس ئادرېسى ۋە سىغىمى بويىچە بېشىز يېزىشقا بولىدىغان بۇففېرگە قايتىرىلىدۇ. مۇۋەپپەقىيەتلىك بولغاندا `len > 0` بولسا `ptr` دىن بۆلۈكنىڭ ئاخىرىغىچە يېزىشقا بولىدۇ، `len == 0` بولسا ئالدى قىسىم بىۋاسىتە قايتۇرۇلىدۇ.

`LocalBuf` نىڭ `IoBuf::into_raw` نۆل ئەمەس ئىچكى يۈكنى ئالدى بىلەن ئورتاق بۆلەككە كۆتۈرىدۇ، توكن يۆتكەلگەندە كېرنېلغا تاپشۇرۇلغان ئادرېس يۇققلمايدۇ؛ بوش ئىچكى ئۇزۇنلۇقى نۆل بولغان يۆلەس ئادرېس قايتۇرىدۇ. توكن `LocalRaw` ئەسلى قىممەتنى پۈتۈنلۈك تۇتىدۇ، `from_raw` بىۋاسىتە قايتا ئېلىۋالىدۇ.

`LocalBufMut` نىڭ سىزىقلىق يولى يوق، `Clone` مۇ ئىجرا قىلمايدۇ: `with_cap` دا `cap > 0` بولغاندا دەل `cap` بىتلىك بېشىز يالغۇز بۆلۈك بېلىنىدۇ، ھېچقانداق باشلىق قوشۇلمايدۇ، شۇڭا 4 KiB تەلەپ دەل ئاللوكاتورنىڭ 4 KiB ئۆلچەملىك تۈرىگە تەڭ كېلىدۇ؛ `cap == 0` بولسا `new` قىلىشىداي بۆلۈنمەيدۇ. يالغۇز ئىگە بولغاندا يوقىتىش بىۋاسىتە يالغۇز بۆلۈكنى بوشىتىدۇ.

- `len` / `cap` / `is_empty` / `remaining_mut`: كۆرۈنۈيدىغان ئۇزۇنلۇق، سىغىم، بوشلۇق تەكشۈرۈش ۋە قېلىپ تۇرغان يېزىلىدىغان بۆلەك.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: كۆرۈنۈيدىغان بايتلارنىڭ ئوقۇش-يازىشى ۋە ئۇزۇنلۇق تەڭشەش، `set_len` `unsafe`.
- `clear`: بارلىق بىتلارنى يوشۇرىدۇ، ۋە ئۇ يالغىز ئىگە بولغاندا بۆلۈكنىڭ باشىدا بوشاق بولغان ئالدى قىسىمنى سىغىمغا قايتۇرىدۇ؛ بۆلۈنمەش باش بۆلۈك بولسا باشلىقمۇ بىللە بۆلۈنۈپ بېشىز ھالەتكە قايتىرىلىدۇ.
- `reserve`: قالغان سىغىم يېتەرلىك بولسا بۆلۈنمەيدۇ؛ يالغىز ئىگە بولۇپ پۈتۈن بۆلۈك يېتىش سۈپىتىدە ئالدى قىسىم بۆلۈكنىڭ باشىغا يۆتكەلىپ قايتۇرۇلىدۇ؛ ئەگەر بولمىسا يېڭى يالغۇز بۆلۈك بېلىنىدۇ، سىغىم `len + additional`، `GROW_MIN` (64) ۋە ئېسكى سىغىمنىڭ ئىككى ھەسسىسىنىڭ ئەڭ چوڭى ئاللىنىدۇ، ئاندىن ئالدى قىسىم سۈرۈلىدۇ.
- `put_slice` / `put_u8`: ئالدى بىلەن بوشلۇقنى تەمىنلەپ ئاندىن قوشىدۇ.
- `split_to_frozen` / `freeze`: ئالدى `at` بىت ياكى پۈتۈن تۈركۈم روخسىتسىز `LocalBuf` قىلىپ مۇزلىتىلىدۇ، ئۆزگىرىشكە قىلىشقان قىممەت بىلەن بىر بۆلۈكنى ھەمبەھىرە قىلىدۇ ۋە دائىرە ئۈستىملىنمەيدۇ؛ بېشىز بۆلۈك بىرىنچى قېتىم ھەمبەھىرە قىلىنگاندا بۆلۈنمەش باش قوشۇلىدۇ، `freeze` `INLINE_CAP` دىن ئېشىپ كەتمىگەن يۈكنى سىزىقلىق سۈرۈپ يالغۇز بۆلۈكنى بوشىتىدۇ.

`LocalMutRaw` كېرنېلغا تاپشۇرۇلىدىغان توكن؛ `LocalBufMut` نىڭ `into_raw` كۆرۈنۈيدىغان ئالدى قىسىمىنى تاپشۇرىدۇ، `into_raw_mut` بولسا پۈتۈن سىغىمنى تاپشۇرىدۇ.

### بەت بۆلەكلىك يىغنى

`SizeClass` بەش پەسلىق بۆلەك چوڭلۇقى، `CLASS_CNT` 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` ماساۋۇرۇپ 1، 2، 4، 16 ۋە 64 KB.
- `block_per_arena`: ئالدىدىكى ئۈچ پەسلەردە ھەر بەت بۆلەكلىك رايونىغا 64 بۆلەك، `K16` 32 بۆلەك، `K64` 16 بۆلەك.
- `arena_byte_len`: بۆلەك چوڭلۇقىغا بۆلەك سانىنى كۆپەيتىش، ھەمىشە 4KB نىڭ پۈتۈن ھەسسىسى.
- `for_size`: بۇ چوڭلۇقنى ئىگىلەيدىغان ئەڭ كىچىك پەسل، نۆل ياكى 64 KB دىن ئاشقاندا `None` قايتۇرىدۇ.

`PoolCfg` يىغىش سىياسىتىنى تەسۋىرلەيدۇ، `new` بويىچە كۆزنەكتە بەت بۆلەكلىك رايونلارنى ساقلاپ قالمايدۇ، تۈزۈك ئىككى بوش رىتىم ئۆتۈندىن كېيىنلا يىغىلىدۇ.

- `with_min_keep_arena` / `min_keep_arena`: ھەر پەسل بوش ۋاقىتتا ئەڭ ئاز ساقلىپ قالدۇرۇلىدىغان بەت بۆلەكلىك رايون سانى.
- `with_idle_tick_min` / `idle_tick_min`: بېك كەسىم بوش رىتىمدىن كېيىنلا يىغىشقا رۇخسەت قىلىنىدۇ.

`BufPool` بىر يادرو ئىچىدە بەش پەسلىك بەت بۆلۈك رايونىنى ساقلايدۇ، ھەر بىر بەت بۆلۈك رايونى بىۋاسىتە كېرنېلدىن خەرىتلەندۈرۈلىدۇ، بۆلۈك ھالەتلىرى `u64` بىتلۇق رەسىمگە بېسىلىدۇ: ئالدىنقى 64 بەت بۆلۈك رايونىنىڭ ئىشلىتىشكە تەييار بىتلەرى سىڭىش ئۈستىدە سىزىقلىق ساقلىنىدۇ، قالدۇقلىرى تولدۇرۇش بىتلۇق رەسىمگە قويۇلىدۇ. بۆلۈش ۋە قايتۇرۇش سىزىقلىق ئىسسىق يول؛ قايتۇرۇشتا پەقەت بەت بۆلۈك رايونى پۈتۈنلۈك تويۇقتىن بوش بۆلۈك بارغا ئۆزگەنگەندە لا ئىشلىتىشكە تەييار بىتى يېزىلىدۇ، باشقا ئەھۋالدا بىتلۇق رەسىمگە يېتىلمايدۇ. سىڭىش ھالەتلىرى `UnsafeCell` دا ساقلىنىدۇ، ھەر قېتىملىق ئوپېراتسىيە پەقەت بىر ئۇلاش ئىچىدە بىر قېتىملا يالغۇز قارىماق ئېلىنىپ ۋاقىتلىق تاماملىنىدۇ، ھېچقانداق قارىماقتىن بۇرۇش زىدىقى كۆرۈلمەيدۇ، `RefCell` نىڭ ۋاقىتلىق تەكشۈرۈش باھاسىمۇ تۆلىنمەيدۇ؛ `handle_cnt` قۇرۇلمىنىڭ بىرىنچى مەيدانىغا قويۇلغان، `Rc` سەننىشى بىلەن بىرىنچى سىڭىشنىڭ ئىسسىق مەيدانلىرى بىلەن بىرىنچى ۋاقتىنى ساقلاش سىزىقىنى ھەمبەھىرە قىلىدۇ، قايتۇرۇش يولى ئاۋال ئۇنى ئوقۇيدۇ، ئاندىن بوش ھالەتكە يېتىش-يېتىشمىگەنلىكىنى بېكىتىدۇ.

- `new` / `with_cfg` / `cfg`: يىغنى ھاسىل قىلىپ سىياسەت ئوقۇش ياكى بەلگىلەش.
- `alloc` / `alloc_for`: بەلگىلەنگەن پەسل ياكى ئەڭ كىچىك سىغىدىغان چوڭلۇقتىكى بۆلەكنى قاراز قىلىدۇ، كېيىنكى نۆل ۋە ھەدىسىز چوڭ چوڭلۇقلارغا `None` قايتۇرىدۇ.
- `trim_idle_rss`: بىر يۆنىلىشلىك نانو سېكۇنت ئوقۇلۇشلىرىنى قوبۇل قىلىدۇ، پۈتۈن سان ئاساسلىق ھەجملەنمە يولۇۋاتقان ئوتتۇرىمچە بويىچە يۇقىرى سەۋىيەنى ھېسابلايدۇ، بوش بەت بۆلەكلىك رايونلارنىڭ ماسلىشىشىنى ئاجرىتىدۇ ياكى يەسلىك بەتلەرنى ئورۇندا تاشلايدۇ، يىغىلغان ساننى قايتۇرىدۇ.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: ئاكتىپ بۆلەكلەر، ماسلىشغان بەت بۆلەكلىك رايونلار ۋە ماسلىشغان بايت سانى.
- كۆچۈرمە پەقەت قولتۇق سانىنى ئاشۇرىدۇ؛ ئاخىرقى قولتۇق بوشاتقاندا، تۈپتىن بوش بەت بۆلەكلىك رايونلار بىۋاسىتە ماسلىشىشى ئاجرىتىلىدۇ، ئىشلەۋاتقان رايونلار ئاخىرقى بۆلەك قايتۇرۇلغاندا ئۆزلۈكى بوشىتىلىدۇ.
- `ReclaimHook` نى ئىجرا قىلىدۇ، `on_reclaim` `trim_idle_rss` غا يۆلىنىدۇ.

`PooledBuf` قاراز قىلىنغان يېزىلىدىغان بۆلەك، يېرىلىش، مۇزلاش ياكى توكن بوشاتىلىش ھەممىسى بۆلەكنى بەت بۆلەكلىك رايونغا قايتۇرىدۇ.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: كۆرۈنۈيدىغان ئۇزۇنلۇق، بۆلەك چوڭلۇقى، پەسل ۋە ئۇزۇنلۇق تەڭشەش.
- `as_slice` / `as_mut_slice` / `set_len`: كۆرۈنۈيدىغان بايتلار ۋە `unsafe` ئۇزۇنلۇق تەڭشەش.
- `freeze`: كۆرۈنۈيدىغان بايتلارنى `LocalBuf` قىلىپ مۇزلايدۇ، باشلىق ئۆزلۈك بوشاتىش قايتۇرما كۆرسىتىلگەن بۆلەك باشلىقىغا ئالماشتۇرۇلىدۇ؛ يىغنى قولتۇقلىرىنىڭ ھەممىسى بوشاتىلغان بولسىمۇ، ئاخىرقى كۆرۈنمە يېرىلگەندە بۆلەك توغرا بەت بۆلەكلىك رايونغا قايتۇرۇلىدۇ، بوش قىممەت بىۋاسىتە قايتۇرۇلىدۇ.
- `IoBuf`، `IoBufMut` ۋە `SetLen` نى ئىجرا قىلىدۇ؛ توكن `PooledRaw` پۈتۈن بۆلەكنى تۇتىدۇ.

### بىرىكمىلەر

`ReadRentExt`، `WriteRentExt`، `ReadAtRentExt` ۋە `WriteAtRentExt` ھەممە ماس رىۋەرلەر ئۈچۈن ئاپتوماتىك ئىجرا قىلىنىدۇ، ئەسلى `impl Future` قايتۇرىدۇ، قۇتۇلۇشماس.

- `read_exact`: `0..buf_cap()` تولقۇنىدۇ؛ بىرىنچى راۋاندا بۇففېرنى بىۋاسىتە ئىستامغا سۇنۇپ `Slice` بويسىتىلمايدۇ، تولقۇنسا قايتۇرىدۇ، پەقەت قىسمەن ئوقۇلۇش ياكى `Interrupted` بولغاندا داۋاملاشتۇرۇش دەۋرىگە كىرىدۇ؛ سىغىم نۆل بولسا بىۋاسىتە مۇۋەپپەقىيەتلىك بولىدۇ، `u32::MAX` دىن ئېشىپ كەتسە تەسلىمە قىلىشتىن بۇرۇن رەت قىلىنىدۇ؛ مەنبە ئالدىن تاقىلىپ `UnexpectedEof` بېرىلىدۇ، ئىستام بۇففېرنى كىچىكتەپ `InvalidData` بېرىلىدۇ.
- `write_all`: پۈتۈن تەييارلاشقان ئالدى قىسىم يېزىلىدۇ؛ بىرىنچى راۋاندا بىۋاسىتە بۇففېر تەسلىمە قىلىنىدۇ، بىر قېتىمدا تولقۇنسا قايتۇرىدۇ؛ قوبۇل قىلغۇچ ھېچ بىت قوبۇل قىلمىغاندا `WriteZero` بېرىلىدۇ.
- `write_vec_all`: `total_len` بويىچە پۈتۈن ۋېكتورنى يازىدۇ، قىسمەن يېزىلغاندىن كېيىن ئىچكى كۇرسور قوبۇل قىلغان بايتلارنى يوشۇرىدۇ، كېيىنكى بۇلۇڭ توغرا ئورۇندىن داۋاملاشتۇرىدۇ.
- `read_exact_at`: `&self` بىلەن `off` تىن باشلاپ ئۈزلۈكسىز ئورۇن ئوقۇش، سېرىلما ئىلگىرىلەش بويىچە ئالغا سىيرىلىدۇ؛ سېرىلما قوشۇلۇپ `u64` دىن ئاشقاندا `BufError::OffsetOverflow` بولىدۇ.
- `write_all_at`: `&mut self` بىلەن بىرلا ئىگىلىكتە ئورۇن يازىشى، ئوخشاش قولتۇقتىكى يازىشلارنىڭ ئارلىشىشىنىڭ ئالدىنى ئالىدۇ.

ھەر بىر ئۇسۇل خاتالىق چىققاندا بۇffer خاتالىق بىلەن بىللە قايتۇرۇلىدۇ.

### مۇلازىمەتلىك كۆچۈرۈش

`copy_managed` ۋە `copy_managed_pooled` مۇلازىمەتلىك ئوقۇغۇچى ھەر قېتىم قاراز قىلغان تېرىزىنى يازىش تەرەپكە يازىدۇ؛ تېرىزە ئالدى بىلەن ۋاقىتلىق ساقلاشقا كۆچۈرۈلىدۇ، ئاندىن `consume` بىلەن تارتىپ ئېلىنىدۇ، ئاندىن يازىشقا تاپشۇرۇلىدۇ؛ شۇڭا يازىش ئوقۇغۇچىنىڭ ھالقا بۇfferىنى قاراز قىلمايدۇ.

- `copy_managed`: بىرىنچى راۋاندا 64 KB لىك بېشىز `LocalBufMut` ئۈستى مەزگىللىك بۆلۈك بېلىنىدۇ، ئاندىن ھەر راۋاندا `clear` قىلىنغاندىن كېيىن `put_slice` قىلىنىدۇ.
- `copy_managed_pooled`: بىرىنچى بۇلۇڭ تېرىزە چوڭلۇقىغا قاراپ يىگنىدىن ئەڭ كىچىك سىغىدىغان بۆلەك ئېلىنىدۇ، تېرىزە چوڭلىغاندا ئەڭ كۆپ `K64` غا چىقىدۇ، بارلىق پەسللەردىن ئاشقاندا `InvalidInput`؛ ۋاقىتلىق ساقلاش بۆلەك يىگنىدىن، مەغلۇبىيەت ياكى بىكار قىلىشتا بىۋاسىتە قايتۇرۇلىدۇ.
- ئىككىسىمۇ يازىش تەرىپى قوبۇل قىلغان جەملىگەن بايت سانىنى قايتۇرىدۇ، سان `u64` دىن ئاشقاندا `InvalidData` بولىدۇ.

ئىككىسىنىڭ پەرقى پەقەت ۋاقىتلىق ساقلاش مەنبەسىدە: ئالدىنقى ئۆزى ھەم يىغنا بۆلەك قۇرىدۇ، كېيىنكى يىغنا بۆلەكنى قايتا ئىشلىتىدۇ.

### ئىختىيارىي بايت قولتۇق

ئىختىيارىي `bytes` باغلانما قوزغاتىلغاندا، `ByteBuf` ئۆزگەرمەيدىغان `Bytes` نى ئوراپ بېرىدۇ، `ByteBufMut` `BytesMut` نى ئوراپ بېرىدۇ، ئىككىسىمۇ `#[repr(transparent)]`.

- `ByteBuf`: `new`، `into_inner`، `as_inner`، ھەم `Bytes` بىلەن ئىككى تەرەپلىك ئايلاندۇرۇش؛ `IoBuf` نى ئىجرا قىلىدۇ، توكن ئۆزى `Bytes`.
- `ByteBufMut`: `new`، `with_cap`، `into_inner`، `as_inner`، `as_inner_mut`، `freeze`؛ `IoBuf`، `IoBufMut` ۋە `SetLen` نى ئىجرا قىلىدۇ، يېزىلىدىغان ئادرېس پۈتۈن سىغىمنى قاپلايدۇ.

### خاتالىق

`BufError` نىڭ `CapOverflow { cap }`، `SliceOutOfBound { start, end, limit }` ۋە `OffsetOverflow { off, delta }` ئۈچ خىل تەنلىكى بار، `io::Error` غا ئايلاندىغاندا ھەممىسى بىرلىكتە `InvalidInput` غا كۆچۈرۈلىدۇ.
