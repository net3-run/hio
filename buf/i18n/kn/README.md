[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio ರನ್‌ಟೈಮ್‌ನ ಬಫರ್ ಫೌಂಡೇಷನ್ ಲೇರ್, ಸಿಂಗಲ್-ಕೋರ್ ಈವೆಂಟ್ ಲೂಪ್‌ಗೆ ಸಮನ್ವಯತೆಯ ಸಂಗ್ರಹ, ಪ್ಯಾಕ್ಟ್ ದೃಷ್ಟಿಕೋನ, ಅಣು-ವಿರಹಿತ ಸ್ಥಳೀಯ ಪ್ರಾಪ್ರತ್ಯ, ಪೇಜ್-ಸಮನ್ವಿತ ಪೇಜ್ ಬ್ಲಾಕ್ ಪೂಲ್, ಮತ್ತು ಬಾಕ್ಸ್‌ನಿರಹಿತ ಓದು-ಬರಹ ಕಾಂಬಿನೇಟರ್‌ಗಳನ್ನು ಒದಗಿಸುತ್ತದೆ.

ಸಂಪೂರ್ಣಗೊಳಿಸುವ ಓದು-ಬರಹ ಕರೆಗಳು ಕರ್ನಲ್ ಬಫರ್ ಹಿಡಿದಿರುವ ಸಮಯದಲ್ಲಿ ಯೂಸರ್ ಮೋಡ್‌ನಲ್ಲಿ ಏಕ್ಯ ಪಾಯಿಂಟರ್ ಬಿಡಿರದಂತಿರಬೇಕು; ಮರಳಿದ ನಂತರ ಬಫರ್ ಅನ್ನು ಇರುವಂತೆ ಮರಳಿಸಬೇಕಾಗುತ್ತದೆ. `hio_buf` ಈ ನಿಬಂಧನೆಗಳನ್ನು ಟೈಪ್‌ಗಳಾಗಿ ಘಟಿಕರೂಪಗೊಳಿಸಿದೆ: ಲೈಫ್‌ಸಿಕ್ಲ್‌ನಲ್ಲಿ ಸಂಪರ್ಕ ಸ್ಥಿರವಾಗಿರುತ್ತದೆ, ಪ್ರಾಪ್ರತ್ಯವನ್ನು ಪೂರ್ಣವಾಗಿ ಹೊರಗಿಟ್ಟು ಮರು ರಚಿಸಲಾಗುತ್ತದೆ, ಪಿಕ್ಕಲ್ ಅಥವಾ ರದ್ದತಿ ಸಂದರ್ಭದಲ್ಲಿಯೂ ವಿಂಗಡನೆ ಲೀಕ್ ಆಗುವುದಿಲ್ಲ.

## ಪ್ರಮುಖ ಲಕ್ಷಣಗಳು

- ಹಸ್ತಾಂತರದಲ್ಲಿ ಅಲಿಯಾಸ್ ಉಳಿಯುವುದಿಲ್ಲ: ಟೋಕನ್ ಪೂರ್ಣ ಬ್ಲಾಕ್ ಪ್ರಾಪ್ರತ್ಯ ಹಿಡಿದಿರುತ್ತದೆ, ಕರ್ನಲ್ ಬಳಕೆಯ ಸಮಯದಲ್ಲಿ ಧಾರೂಣ್ಯ ಸಂಪರ್ಕಗಳಿಲ್ಲ.
- ಸಂಪರ್ಕ ಸ್ಥಿರತೆ: ಇನ್‌ಲೈನ್ ಲೋಡ್ ಅನ್ನು ಕರ್ನಲ್‌ಗೆ ವಹಿಸುವ ಮೊದಲು ಷೇರ್ಡ್ ಬ್ಲಾಕ್‌ಗೆ ಏರಿಸಲಾಗುತ್ತದೆ; ಟೋಕನ್ ಹೊರಸರಿಸಿದರೂ ಪಾಯಿಂಟರ್ ಅಮಾನ್ಯಗೊಳ್ಳುವುದಿಲ್ಲ.
- ಪ್ಯಾಕ್ಟ್ ದೃಷ್ಟಿಕೋನ: ಆಫ್‌ಸೆಟ್‌ಗಳನ್ನು `u32` ನಲ್ಲಿ ಸಂಗ್ರಹಿಸಲಾಗುತ್ತದೆ; ಪುನರ್ಃ ಕಡಿತದೊಳಿಸಿದರೂ ಹೊಸ ವಿಂಗಡನೆ ನಡೆಯುವುದಿಲ್ಲ.
- ಅಣು-ವಿರಹಿತ ಎಣಿಕೆ: ಏಕ ಕೋರ್‌ನಲ್ಲಿ ಸಾಮಾನ್ಯ ಪೂರ್ಣಾಂಕಗಳಿಂದ ಪ್ರಾಪ್ರತ್ಯ ಸಂಖ್ಯೆಯನ್ನು ನಿರ್ವಹಿಸಲಾಗುತ್ತದೆ, ಅಣು ಸಂಕೇತಗಳ ಅಗತ್ಯತೆ ಅಳಿವಾಗುತ್ತದೆ.
- ಪೂಲ್-ಆಧಾರಿತ ಶೂನ್ಯ-ಕಾಪಿ: ಮುನೆಯುವುದು ಪ್ರಾಪ್ರತ್ಯವನ್ನು ಮಾತ್ರ ವಹಿಸುತ್ತದೆ; ಅಂತಿಮ ದೃಷ್ಟಿಕೋನ ಮುಕ್ತವಾದಾಗ ಬ್ಲಾಕ್ ಮರಳಿಸಲಾಗುತ್ತದೆ.
- ನಿಷ್ಕ್ರಿಯ ಮರುಪಡೆತ: ಸಕ್ರಿಯ ಉನ್ನತ ಮಟ್ಟದ ಆಧಾರದ ಮೇಲೆ ಮ್ಯಾಪ್‌ನ ತೆರೆಯುವಿಕೆ ಅಥವಾ ಸ್ಥಿರ ಪೇಜ್‌ಗಳನ್ನು ಸ್ಥಳದಲ್ಲಿ ತೊರೆಯುವಿಕೆ ನಿರ್ಧರಿಸಲಾಗುತ್ತದೆ.
- ಪಿಕ್ಕಲ್‌ನಲ್ಲಿ ಬಫರ್ ಕಳೆಯದಿರುವುದು: ಕಾಂಬಿನೇಟರ್ ತಪ್ಪು ಮತ್ತು ಬಫರ್‌ಗಳನ್ನು ಒಟ್ಟಿಗೆ ಮರಳಿಸುತ್ತದೆ.
- ಐಚ್ಛಿಕ `bytes`: `Bytes` ಮತ್ತು `BytesMut`‌ಗಳ ಪ್ಯಾಕೇಜ್ ಒದಗಿಸುತ್ತದೆ.

## ಫೈಲ್ ವಿನ್ಯಾಸ

- `src/lib.rs`: ಮಾಡ್ಯೂಲ್ ರಫ್ತ, ಎಲ್ಲಾ ಸಾರ್ವಜನಿಕ ಟೈಪ್‌ಗಳು crate ಮೂಲದಿಂದ ಆಮದಿಸಲ್ಪಡುತ್ತವೆ.
- `src/error.rs`: `BufError` ಮತ್ತು `io::Error` ಗೆ ಪರಿವರ್ತನೆ.
- `src/sys.rs`: ಖುದ್ಕ ಸಿಸ್ಟಮ್ ಕರೆಗಳು, ಹೆಜ್ಜ-ಪೇಜ್ ಸೂಚನೆ, ಪೇಜ್-ಬ್ಲಾಕ್ ಮ್ಯಾಪ್ ಮತ್ತು ಮುಕ್ತೀಕರಣ, ಸ್ಥಿರ ಪೇಜ್ ತೊರೆಯುವಿಕೆ.
- `src/raw.rs`: `IoPair`, ಮತ್ತು ಐಚ್ಛಿಕ `bytes` ಅವಲಂಬನೆಯ ಅಡಿಯಲ್ಲಿ `ByteBuf` ಮತ್ತು `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` ಮತ್ತು `AlignedBuf`.
- `src/slice.rs`: `Slice` ಮತ್ತು ಓದು-ಬರಹ ಎರಡೂ ಪಥಗಳ ಕಡಿತದೊಳಿಸುವಿಕೆ ವಿಸ್ತರಣೆ ಲಕ್ಷಣಗಳು `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` ಮತ್ತು ಟೋಕನ್‌ಗಳು `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ಮತ್ತು `CLASS_CNT`.
- `src/comb.rs`: ನಾಲ್ಕು ಕಾಂಬಿನೇಟರ್ ಲಕ್ಷಣಗಳು, ಮತ್ತು `copy_managed` ಹಾಗೂ `copy_managed_pooled`.
- `examples/buf_basic.rs`: ಪೂರ್ಣ ಚಾಲನಾತ್ಮಕ ಡೆಮೋ.

## ಬಳಕೆ ಮತ್ತು ಇಂಟರ್ಫೇಸ್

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

ಪೂರ್ಣ ಚಾಲನಾತ್ಮಕ ಡೆಮೋ [examples/buf_basic.rs](../../examples/buf_basic.rs) ನೋಡಿ.

## ಇಂಟರ್ಫೇಸ್

### ಸಮನ್ವಯತೆ ಸಂಗ್ರಹ

`AlignedBuf`‌ನ ಆರಂಭ ಸಂಪರ್ಕ `ALIGN_4K` (4096 ಬೈಟ್) ಅನುರೂಪಗೊಳಿಸಲಾಗಿರುತ್ತದೆ, ಸ್ಟ್ರಕ್ಚರ್ 24 ಬೈಟ್‌ಗಳನ್ನು ವಹಿಸುತ್ತದೆ, ನೇರ ಓದು-ಬರಹಕ್ಕೆ ಬಳಕೆ; ಇದು ಪೂರ್ಣ ಬ್ಲಾಕ್ ವಿಂಗಡನೆಯನ್ನು ಏಕ್ಯವಾಗಿ ಹೊಂದಿರುತ್ತದೆ, ಧ್ಯೂದ್ ಪರಿಸರದಲ್ಲಿ ಹರಡಬಹುದು, ಆದರೆ ಬರಹ-ಸಾಮರ್ಥ್ಯದ ಬೈಟ್‌ಗಳನ್ನು ಷೇರ್ ಮಾಡುವುದಿಲ್ಲ.

- `try_with_cap` / `with_cap`: `cap` ಬೈಟ್‌ಗಳನ್ನು ವಿಂಗಡಿಸುತ್ತದೆ, ಕಾಣಬಹುದಾದ ಉದ್ದ ಶೂನ್ಯ; ವಿನ್ಯಾಸವು ನಿರೂಪಿಸಲು ಸಾಧ್ಯವಿಲ್ಲದಾಗ ಮೊದಲದು `BufError::CapOverflow` ಮರಳಿಸುತ್ತದೆ, ಇcondದು ನೇರವಾಗಿ ಪ್ಯಾನಿಕ್ ಆಗುತ್ತದೆ.
- `with_zeroed`: `cap` ಬೈಟ್‌ಗಳನ್ನು ವಿಂಗಡಿಸಿ ಶೂನ್ಯ ಆರಂಭಿಕೀಕರಣ ಮಾಡುತ್ತದೆ, ಕಾಣಬಹುದಾದ ಉದ್ದ ಸಾಮರ್ಥ್ಯಕ್ಕೆ ಸಮಾನ.
- `from_slice`: ವಿಂಗಡಿಸಿ `src` ಅನ್ನು ನಕಲಿಸುತ್ತದೆ, ಕಾಣಬಹುದಾದ ಉದ್ದ ಸ್ಲೈಸ್ ಉದ್ದಕ್ಕೆ ಸಮಾನ.
- `cap` / `len` / `is_empty`: ಸಾಮರ್ಥ್ಯ, ಕಾಣಬಹುದಾದ ಉದ್ದ ಮತ್ತು ಖಾಲಿ ಪರಿಶೀಲನೆ.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: ಮೊದಲ ಬೈಟ್ ಸಂಪರ್ಕ ಮತ್ತು ಕಾಣಬಹುದಾದ ಮುಂಭಾಗ.
- `clear` / `truncate` / `set_len`: ಎಲ್ಲಾ ಬೈಟ್‌ಗಳನ್ನು ಮುಚ್ಚಿ, ಕಡಿತಗೊಳಿಸಿ, ಕಾಣಬಹುದಾದ ಉದ್ದವನ್ನು ಮಾರ್ಪಡಿಸಿ; `set_len` `unsafe`, ಸಾಮರ್ಥ್ಯವನ್ನು ದಾಟಿದಾಗ ಸಾಮರ್ಥ್ಯಕ್ಕೆ ಕಡಿತಗೊಳಿಸಲಾಗುತ್ತದೆ.
- `hint_hugepage`: ಕರ್ನಲ್‌ಗೆ ಹೆಜ್ಜ-ಪೇಜ್‌ನಿಂದ ಈ ವಿಂಗಡನೆಯನ್ನು ಬೆಂಬಲಿಸಲು ಕೋರು; `false` ಎಂದರೆ ಬೆಂಬಲವಿಲ್ಲ, ತಿರಸ್ಕರಿಸಲಾಗಿದೆ ಅಥವಾ ಸೂಚಿಸುವ ಬೈಟ್ ಇಲ್ಲ.

ಖಾಲಿ ಮೌಲ್ಯವು `ALIGN_4K` ಸಂಪರ್ಕವನ್ನು ಹೊಂದಿರುವ ಧಾರೂಣ್ಯ ಪಾಯಿಂಟರ್ ಬಳಸುತ್ತದೆ, ಶೂನ್ಯ ಉದ್ದದ ಸ್ಲೈಸ್ ಇನ್ನೂ ಸ್ವಚ್ಛಂದವಾಗಿದೆ; `Deref`, `AsRef` ಮತ್ತು `AsMut` ಎಲ್ಲವೂ ಕಾಣಬಹುದಾದ ಮುಂಭಾಗಕ್ಕೆ ಸೂಚಿಸುತ್ತವೆ. `IoBuf` ಟೋಕನ್ ಸಂಪರ್ಕ, ಸಾಮರ್ಥ್ಯ ಮತ್ತು ಉದ್ದ, `IoBufMut` ಪೂರ್ಣ ಸಾಮರ್ಥ್ಯವನ್ನು ಕರ್ನಲ್‌ಗೆ ಅನುಚ್ಚರಿಸುತ್ತದೆ.

### ಪ್ಯಾಕ್ಟ್ ದೃಷ್ಟಿಕೋನ

`Slice<B>` ಕೆಳಮಟ್ಟದ ಬಫರ್‌ನ ಮೇಲೆ `start..end` ಸಂಗ್ರಹಿಸುತ್ತದೆ, ಎರಡು ಆಫ್‌ಸೆಟ್‌ಗಳನ್ನು `u32` ನಲ್ಲಿ ಸಂಚುಗೊಳಿಸಲಾಗುತ್ತದೆ, `Slice<Vec<u8>>` ನಿಖರವಾಗಿ 32 ಬೈಟ್, ಮತ್ತೆ ಕಡಿತದೊಳಿಸಿದರೂ ವಿಂಗಡನೆ ಇರುವುದಿಲ್ಲ.

- `Slice::new` / `new_mut`: ಪ್ರತ್ಯೇಕವಾಗಿ ಆರಂಭಿಕೀಕರಿಸಿದ ಮುಂಭಾಗ ಮತ್ತು ಬರಹ-ಸಾಮರ್ಥ್ಯದ ಆಧಾರದ ಮೇಲೆ ವ್ಯಾಪ್ತಿ ಪರಿಶೀಲಿಸುತ್ತದೆ; ಮಿತಿ ದಾಟಿದರೆ `BufError::SliceOutOfBound` ಮರಳಿಸುತ್ತದೆ, ಅಂತ್ಯ ಆಫ್‌ಸೆಟ್ `u32`‌ನಲ್ಲಿ ಹೊತ್ತೊಯ್ಯದಿದ್ದರೆ `CapOverflow` ಮರಳಿಸುತ್ತದೆ.
- `into_inner` / `as_inner` / `as_inner_mut`: ಪ್ರಾಪ್ರತ್ಯವನ್ನು ಹಿಂತೆಗೆದುಕೊಳ್ಳಿ ಅಥವಾ ಧಣಿ ಮಾಡಿ, ಮೂರನೆಯವೆರಡು ದೃಷ್ಟಿಕೋನದಿಂದ ಹೊರಬೀಳುತ್ತವೆ.
- `start` / `end` / `range`: ದೃಷ್ಟಿಕೋನವು ಕೆಳಮಟ್ಟದ ಬಫರ್‌ನಲ್ಲಿರುವ ಪಾರಸ್ಪರ ಆಫ್‌ಸೆಟ್‌ಗಳು.
- `sub_slice` / `sub_slice_mut` / `flatten`: ಮುಂದುವರೆದು ಕಡಿತದೊಳಿಸಿ, ಅಥವಾ ಎರಡು ಹಂತದ ದೃಷ್ಟಿಕೋನಗಳನ್ನು ಒಂದೇ ಹಂತಕ್ಕೆ ಏಕೀಕರಿಸಿ.
- `IoBufExt::try_slice` / `slice`: ಪ್ರತಿ ಓದು-ಮಾತ್ರ ಬಫರ್‌ಗೆ ದೃಷ್ಟಿಕೋನ ಕಡಿತದೊಳಿಸುತ್ತದೆ, `slice` ಮಿತಿ ದಾಟಿದರೆ ಪ್ಯಾನಿಕ್.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: ಪ್ರತಿ ಬರಹ-ಸಾಮರ್ಥ್ಯದ ಬಫರ್‌ಗೆ ಬರಹ-ಸಾಮರ್ಥ್ಯದ ದೃಷ್ಟಿಕೋನ ಕಡಿತದೊಳಿಸುತ್ತದೆ.

`Slice` ಒಂದು `IoBuf`, `IoBufMut` ಮತ್ತು `SetLen` ಅನುಸರಿಸುತ್ತದೆ: ವಿಭಜನೆಯ ಕಾಲದಲ್ಲಿ ಕೆಳಮಟ್ಟದ ಸಂಪರ್ಕವನ್ನು ಕಾಣಬಹುದಾದ ಆರಂಭಕ್ಕೆ ಮುಂದ ಸರಿಸಲಾಗುತ್ತದೆ, ಟೋಕನ್ ಪೂರ್ಣ ಬ್ಲಾಕ್ ವಿಂಗಡನೆ ಹಿಡಿದಿರುತ್ತದೆ, ಮರು ರಚನೆಯ ಕಾಲದಲ್ಲಿ ಟೋಕನ್ ಆಧಾರದ ಮೇಲೆ ಅದೇ ದೃಷ್ಟಿಕೋನವನ್ನು ಮರು ರಚಿಸಲಾಗುತ್ತದೆ.

### ದ್ವಿ-ಅವಿಭಾಜ್ಯ ವೆಕ್ಟರ್

`IoPair<A, B>` ಎರಡು ಬಫರ್‌ಗಳ ದ್ವಿಪದ, ಕ್ಷೇತ್ರಗಳು ಸಾರ್ವಜನಿಕ, ಒಂದು ಕರೆಯಿಂದ ಎರಡು ವಿಭಾಗಗಳನ್ನು ಸಲ್ಲಿಸಬಹುದು.

- `new` / `into_inner`: ಎರಡು ಪ್ರಾಪ್ರತ್ಯಗಳ ಪ್ಯಾಕೇಜ್ ಮತ್ತು ಹಿಂತೆಗೆದುಕೊಳ್ಳುವಿಕೆ.
- `IoVecBuf`: `vec_len` ಯಾವಾಗಲೂ 2, `total_len` ಎರಡು ಆರಂಭಿಕೀಕರಿಸಿದ ಉದ್ದಗಳ ಮೊತ್ತ, `into_raw_vec` ಗರಿಷ್ಠ ಎರಡು ಪದಗಳನ್ನು ಬರೆಯುತ್ತದೆ.
- `IoVecBufMut`: `total_cap` ಎರಡು ಸಾಮರ್ಥ್ಯಗಳ ಮೊತ್ತ, `into_raw_mut_vec` ಗರಿಷ್ಠ ಎರಡು ಬರಹ-ಸಾಮರ್ಥ್ಯದ ಪದಗಳನ್ನು ಬರೆಯುತ್ತದೆ, `set_vec_len` ಮೊದಲ ಭಾಗವನ್ನು ಪೂರ್ಣಗೊಳಿಸಿ ನಂತರ ಎರಡನೇ ಭಾಗವನ್ನು ವಿಂಗಡಿಸುತ್ತದೆ.

ಮೊದಲ ಬಫರ್ ವಿಭಜಿಸಿದ ನಂತರ ಗಾರ್ಡ್ ಮೊದಲು ಟೋಕನ್ ಹಿಡಿದಿರುತ್ತದೆ, ಎರಡನೇ ವಿಭಜನೆ ಪ್ಯಾನಿಕ್ ಆದಾಗ ಗಾರ್ಡ್ ಮೊದಲವನ್ನು ಮರು ರಚಿಸುತ್ತದೆ, ಲೀಕ್ ಆಗುವುದೂ ಇಲ್ಲ, ಪುನರ್ಃ ಮುಕ್ತೀಕರಣವೂ ಇಲ್ಲ.

### ಸ್ಥಳೀಯ ಪ್ರಾಪ್ರತ್ಯ

`LocalBuf` ಮತ್ತು `LocalBufMut` ಏಕ ಕೋರ್‌ಗೆ ಮಾತ್ರ ಸೇರಿದ್ದವಾಗಿವೆ, ಟೋಕನ್ ಎಣಿಕೆ `Cell<u32>` ನಲ್ಲಿ ಇದೆ, ಟೈಪ್ `Send` ಕೂಡಾ `Sync` ಕೂಡಾ ಅಲ್ಲ ಎಂದು ಗುರುತಿಸಲಾಗಿದೆ.

`LocalBuf` ಗೆ ಮೂರು ಸಂಗ್ರಹ ವಿಧಗಳಿವೆ: 23 ಬೈಟ್‌ಗಳಿಗಿಂತ ಹೆಚ್ಚಲ್ಲ (`INLINE_CAP`) ಇರುವ ಲೋಡ್ ಅನ್ನು ಮೌಲ್ಯದ ಒಳಗೆ ಇರಿಸಲಾಗುತ್ತದೆ; ಸ್ಥಿರ ಲೋಡ್‌ಗಳು `&'static [u8]` ಅನ್ನು ಉಲ್ಲೇಖಿಸುತ್ತವೆ; ದೊಡ್ಡ ಲೋಡ್‌ಗಳನ್ನು ಸಾಮೂಹಿಕ ಬ್ಲಾಕ್‌ಗಳಲ್ಲಿ ಇರಿಸಲಾಗುತ್ತದೆ. ಸಾಮೂಹಿಕ ಬ್ಲಾಕ್‌ಗಳಿಗೆ ಎರಡು ಶಿರ್ಷೆ ವಿಧಗಳಿವೆ: ಸಾಮಾನ್ಯ ಬ್ಲಾಕ್ 16 ಬೈಟ್ `RcShared` ಮತ್ತು ಲೋಡ್ ಅನ್ನು ಒಂದೇ ಅಲೋಕೇಷನ್‌ನಲ್ಲಿ ಇರಿಸುತ್ತದೆ; ವಿಭಜಿತ ಶಿರ್ಷೆ `DetachedShared` ಪ್ರತ್ಯೇಕವಾಗಿ ಅಲೋಕೇಟ್‌ಗೊಂಡು, ನಿಖರ ಗಾತ್ರದ ಕಚ್ಚಾ ಬ್ಲಾಕ್‌ಗೆ ಸೂಚಿಸುತ್ತದೆ. ಕೇವಲ `LocalBuf` ಮಾತ್ರ `Clone` ಅನ್ನು ಅನುಷ್ಠಾನಗೊಳಿಸುತ್ತದೆ: ಇನ್‌ಲೈನ್ ಲೋಡ್ ಬೈಟ್‌ಬೈಟ್ ನಕಲಾಗುತ್ತದೆ, ಸ್ಥಿರ ಲೋಡ್ ಹಂಚಿಕೊಳ್ಳಲ್ಪಡುತ್ತದೆ, ಸಾಮೂಹಿಕ ಬ್ಲಾಕ್‌ನ ಉಲ್ಲೇಖ ಎಣಿಕೆ ಒಂದು ಏರುತ್ತದೆ.

- `new` / `from_static`: ಖಾಲಿ ಮೌಲ್ಯ ವಿಂಗಡಿಸುವುದಿಲ್ಲ, ಸ್ಥಿರ ಲೋಡ್ ನಕಲಿಸುವುದಿಲ್ಲ.
- `copy_from_slice`: ಲೋಡ್‌ಅನ್ನು ಇನ್‌ಲೈನ್ ಮೌಲ್ಯಕ್ಕೆ ಅಥವಾ ಸಾಮಾನ್ಯ ಸಾಮೂಹಿಕ ಬ್ಲಾಕ್‌ಗೆ ನಕಲಿಸುತ್ತದೆ.
- `from_vec`: `INLINE_CAP` ಗೆ ಒಳಗೆ ಇರುವ ಲೋಡ್ ಅನ್ನು ಇನ್‌ಲೈನ್ ನಕಲಿಸಲಾಗುತ್ತದೆ; ದೊಡ್ಡ ಲೋಡ್‌ಗಳು `Vec` ನ ಹೀಪ್ ಅಲೋಕೇಷನ್‌ಅನ್ನು ನೇರವಾಗಿ ಕದಿಯುತ್ತವೆ, ನಕಲು ಅಥವಾ ಪುನಃ ಅಲೋಕೇಷನ್ ಇಲ್ಲ; ಖಾಲಿ ವೆಕ್ಟರ್‌ಗಳನ್ನು ಸಾಮಾನ್ಯ ನಕಲಾಗಿ ಚಿಗರಿಸಿ, ಸ್ವಯಂ ವಿಸರ್ಜಿಸಲಾಗುತ್ತದೆ.
- `len` / `is_empty` / `as_slice`: ಕಾಣಬಹುದಾದ ಬೈಟ್‌ಗಳು.
- `slice`: ಇcondಲೈನ್ ಲೋಡ್ ಹೊಸ ಇcondಲೈನ್ ಮೌಲ್ಯಕ್ಕೆ ನಕಲಿಸಲಾಗುತ್ತದೆ; ಸ್ಥಿರ ಮತ್ತು ಷೇರ್ಡ್ ಬ್ಲಾಕ್ ಶೂನ್ಯ-ಕಾಪಿ ಷೇರ್, ಷೇರ್ಡ್ ಬ್ಲಾಕ್ ಮೊದಲು ಒಂದು ಸೇರಿಸಿ ನಂತರ ಪಾಯಿಂಟರ್ ಅನ್ನು ಮುಂದ ಸರಿಸಲಾಗುತ್ತದೆ.
- `split_to` / `split_off`: ನಿರ್ದಿಷ್ಟ ಸ್ಥಾನದಲ್ಲಿ ಕಾಣಬಹುದಾದ ಬೈಟ್‌ಗಳನ್ನು ಎರಡಾಗಿ ವಿಭಜಿಸುತ್ತದೆ, ಷೇರ್ಡ್ ಬ್ಲಾಕ್ ಕೇವಲ ಟೋಕನ್ ಸೇರಿಸಿ ಪಾಯಿಂಟರ್ ಸರಿಸುತ್ತದೆ, ಇcondಲೈನ್ ಲೋಡ್ ಸ್ಥಳದಲ್ಲಿ ನಕಲಿಸಲಾಗುತ್ತದೆ.
- `try_into_mut`: ಲೋಡ್ ಸಾಮಾನ್ಯ ಸಾಮೂಹಿಕ ಬ್ಲಾಕ್ ಅಥವಾ ವಿಭಜಿತ ಶಿರ್ಷೆ ಬ್ಲಾಕ್ ಆಗಿದ್ದು `ref_cnt == 1` ಆಗಿದ್ದರೆ ಮಾತ್ರ ಯಶಸ್ವಿಯಾಗುತ್ತದೆ; ಇನ್‌ಲೈನ್, ಸ್ಥಿರ, ಇನ್ನೂ ಇತರ ಮಾಲೀಕರು ಇರುವ, ಮತ್ತು ಪೂಲ್‌ ಮಾಡಿದ ಬ್ಲಾಕ್‌ಗಳನ್ನು ಮೂಲಂತೆ ಮರಳಿಸಲಾಗುತ್ತದೆ. ವಿಭಜಿತ ಶಿರ್ಷೆ ಬ್ಲಾಕ್ ಶಿರ್ಷೆಯನ್ನೂ ಅಪ್ಪಳಿಸಿ, ಮೂಲ ಆಧಾರ ಸಂಪರ್ಕ ಮತ್ತು ಸಾಮರ್ಥ್ಯದೊಂದಿಗೆ ಶಿರ್ಷೆ ಇಲ್ಲದ ಬರೆಯಬಹುದಾದ ಬಫರ್‌ಗೆ ಪುನಃಸ್ಥಾಪಿಸಲಾಗುತ್ತದೆ. ಯಶಸ್ಸಿನಲ್ಲಿ `len > 0` ಆದಾಗ `ptr` ನಿಂದ ಬ್ಲಾಕ್ ಅಂತ್ಯದವರೆಗೆ ಬರೆಯಬಹುದು, `len == 0` ಆದಾಗ ಪ್ರೀಫಿಕ್ಸ್ ಅನ್ನು ನೇರವಾಗಿ ಮರುಹೊಂದಿಸಲಾಗುತ್ತದೆ.

`LocalBuf`‌ನ `IoBuf::into_raw` ಖಾಲಿ-ಬಿಟ್ಟ ಇcondಲೈನ್ ಲೋಡ್ ಅನ್ನು ಮೊದಲು ಷೇರ್ಡ್ ಬ್ಲಾಕ್‌ಗೆ ಏರಿಸುತ್ತದೆ, ಟೋಕನ್ ಹೊರಸರಿಸಿದರೂ ಕರ್ನಲ್‌ಗೆ ಕೊಟ್ಟ ಸಂಪರ್ಕ ಅಮಾನ್ಯಗೊಳ್ಳುವುದಿಲ್ಲ; ಖಾಲಿ ಇcondಲೈನ್ ಶೂನ್ಯ ಉದ್ದದ ಧಾರೂಣ್ಯ ಸಂಪರ್ಕ ಮರಳಿಸುತ್ತದೆ. ಟೋಕನ್ `LocalRaw` ಮೂಲ ಮೌಲ್ಯವನ್ನು ಪೂರ್ಣವಾಗಿ ಹಿಡಿದಿರುತ್ತದೆ, `from_raw` ನೇರವಾಗಿ ಹಿಂತೆಗೆದುಕೊಳ್ಳುತ್ತದೆ.

`LocalBufMut` ಗೆ ಇನ್‌ಲೈನ್ ಪಥವಿಲ್ಲ, `Clone` ಅನ್ನೂ ಅನುಷ್ಠಾನಗೊಳಿಸುವುದಿಲ್ಲ: `with_cap` ನಲ್ಲಿ `cap > 0` ಆದಾಗ ನಿಖರವಾಗಿ `cap` ಬೈಟ್‌ಗಳ ಶಿರ್ಷೆ ಇಲ್ಲದ ಕಚ್ಚಾ ಬ್ಲಾಕ್ ಅನ್ನು ಅಲೋಕೇಟ್ ಮಾಡುತ್ತದೆ, ಯಾವುದೇ ಶಿರ್ಷೆ ಸೇರಿಸುವುದಿಲ್ಲ, ಆದ್ದರಿಂದ 4 KiB ಅನುಮೋದನೆಯು ಅಲೋಕೇಟರ್‌ನ 4 KiB ಗಾತ್ರ ವರ್ಗಕ್ಕೆ ನಿಖರವಾಗಿ ಹೊಂದಿಕೆಯಾಗುತ್ತದೆ; `cap == 0` ಆದಾಗ `new` ಹಾಗೆ ಅಲೋಕೇಷನ್ ಮಾಡುವುದಿಲ್ಲ. ಏಕಾಧಿಪತ್ಯ ವಿರೋಧಿ ಕಾರ್ಯ ನೇರವಾಗಿ ಕಚ್ಚಾ ಬ್ಲಾಕ್ ಅನ್ನು ವಿಸರ್ಜಿಸುತ್ತದೆ.

- `len` / `cap` / `is_empty` / `remaining_mut`: ಕಾಣಬಹುದಾದ ಉದ್ದ, ಸಾಮರ್ಥ್ಯ, ಖಾಲಿ ಪರಿಶೀಲನೆ ಮತ್ತು ಉಳಿದ ಬರಹ-ಸಾಮರ್ಥ್ಯ.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: ಕಾಣಬಹುದಾದ ಬೈಟ್‌ಗಳ ಓದು-ಬರಹ ಮತ್ತು ಉದ್ದ ಮಾರ್ಪಾಡು, `set_len` `unsafe`.
- `clear`: ಎಲ್ಲಾ ಬೈಟ್‌ಗಳನ್ನು ಮರೆಮಾಡುತ್ತದೆ, ಮತ್ತು ಅದು ಏಕೈಕ ಮಾಲೀಕವಾಗಿದ್ದಾಗ ಬ್ಲಾಕ್ ಪ್ರಾರಂಭದಲ್ಲಿ ಖಾಲಿಹೋದ ಪ್ರೀಫಿಕ್ಸ್ ಅನ್ನು ಸಾಮರ್ಥ್ಯಕ್ಕೆ ಮರಳಿಸುತ್ತದೆ; ವಿಭಜಿತ ಶಿರ್ಷೆ ಬ್ಲಾಕ್ ಶಿರ್ಷೆಯನ್ನೂ ಅಪ್ಪಳಿಸಿ, ಶಿರ್ಷೆ ಇಲ್ಲದ ಸ್ಥಿತಿಗೆ ಪುನಃಸ್ಥಾಪಿಸಲಾಗುತ್ತದೆ.
- `reserve`: ಉಳಿದ ಸಾಮರ್ಥ್ಯ ಸಹಿತ್ರವಿದ್ದಾಗ ಅಲೋಕೇಷನ್ ಇಲ್ಲ; ಏಕೈಕ ಮಾಲೀಕವಾಗಿದ್ದು ಪೂರ್ತಿ ಬ್ಲಾಕ್ ಸಾಕಾಗಿದ್ದಾಗ ಪ್ರೀಫಿಕ್ಸ್ ಅನ್ನು ಬ್ಲಾಕ್ ಪ್ರಾರಂಭಕ್ಕೆ ಸ್ಥಾಂತರಿಸಿ ಪ್ರೀಫಿಕ್ಸ್ ಅನ್ನು ಮರುಹೊಂದಿಸಲಾಗುತ್ತದೆ; ಇಲ್ಲದಿದ್ದರೆ ಹೊಸ ಕಚ್ಚಾ ಬ್ಲಾಕ್ ಅನ್ನು ಅಲೋಕೇಟ್ ಮಾಡಲಾಗುತ್ತದೆ, ಸಾಮರ್ಥ್ಯ `len + additional`, `GROW_MIN` (64) ಮತ್ತು ಪುರಾತನ ಸಾಮರ್ಥ್ಯದ ಇದ್ವಿಗುಣ ಎರಡರ ಗರಿಷ್ಠ, ನಂತರ ಪ್ರೀಫಿಕ್ಸ್ ಅನ್ನು ನಕಲಿಸಲಾಗುತ್ತದೆ.
- `put_slice` / `put_u8`: ಮೊದಲು ಸ್ಥಾನ ಖಚಿತಪಡಿಸಿಕೊಂಡು ನಂತರ ಸೇರಿಸಲಾಗುತ್ತದೆ.
- `split_to_frozen` / `freeze`: ಮೊದಲ `at` ಬೈಟ್ ಅಥವಾ ಪೂರ್ತಿ ಭಾಗವನ್ನು ಮೀರಿ-ಪಠನ `LocalBuf` ಆಗಿ ಜಮ್ ಸ್ಥಿರಗೊಳಿಸುತ್ತದೆ, ಬದಲಿಸಬಹುದಾದ ಮೌಲ್ಯದೊಂದಿಗೆ ಒಂದೇ ಬ್ಲಾಕ್ ಅನ್ನು ಹಂಚಿಕೊಂಡು ವ್ಯಾಪ್ತಿಗಳು ಅಸ್ವರೂಪವಾಗಿರುತ್ತವೆ; ಶಿರ್ಷೆ ಇಲ್ಲದ ಬ್ಲಾಕ್‌ಗಳು ಮೊದಲ ಹಂಚಿಕೆಯಲ್ಲಿ ವಿಭಜಿತ ಶಿರ್ಷೆ ಸೇರಿಸಲಾಗುತ್ತದೆ, `freeze` ಗೆ `INLINE_CAP` ಗೆ ಒಳಗೆ ಇರುವ ಲೋಡ್ ಬದಲಾಗಿ ಇನ್‌ಲೈನ್ ನಕಲಿಸಿ ಕಚ್ಚಾ ಬ್ಲಾಕ್ ಅನ್ನು ವಿಸರ್ಜಿಸಲಾಗುತ್ತದೆ.

`LocalMutRaw` ಕರ್ನಲ್‌ಗೆ ಕೊಡುವ ಟೋಕನ್; `LocalBufMut`‌ನ `into_raw` ಕಾಣಬಹುದಾದ ಮುಂಭಾಗವನ್ನು ಹೊರಗಿಡುತ್ತದೆ, `into_raw_mut` ಪೂರ್ಣ ಸಾಮರ್ಥ್ಯವನ್ನು ಹೊರಗಿಡುತ್ತದೆ.

### ಪೇಜ್ ಬ್ಲಾಕ್ ಪೂಲ್

`SizeClass` ಐದು ಡಿಗ್ರಿ ಬ್ಲಾಕ್ ಗಾತ್ರಗಳು, `CLASS_CNT` 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` ಆಯಾಯ 1, 2, 4, 16 ಮತ್ತು 64 KB.
- `block_per_arena`: ಮೊದಲ ಮೂರು ಡಿಗ್ರಿಗಳ ಪ್ರತಿ ಪೇಜ್ ಬ್ಲಾಕ್ ಆರೆನಾದಲ್ಲಿ 64 ಬ್ಲಾಕ್‌ಗಳು, `K16` ಗೆ 32 ಬ್ಲಾಕ್‌ಗಳು, `K64` ಗೆ 16 ಬ್ಲಾಕ್‌ಗಳು.
- `arena_byte_len`: ಬ್ಲಾಕ್ ಗಾತ್ರ × ಬ್ಲಾಕ್ ಸಂಖ್ಯೆ, ಯಾವಾಗಲೂ 4KB‌ನ ಪೂರ್ಣಾಂಕ ಗುಣಾಂಕ.
- `for_size`: ಆ ಗಾತ್ರವನ್ನು ಹೊತ್ತೊಯ್ಯಬಲ್ಲ ಕನಿಷ್ಠ ಡಿಗ್ರಿ, ಶೂನ್ಯ ಅಥವಾ 64 KB ಮೀರಿದ್ದರೆ `None` ಮರಳಿಸುತ್ತದೆ.

`PoolCfg` ಮರುಪಡೆತ ನೀತಿಯನ್ನು ವಿವರಿಸುತ್ತದೆ, `new` ಮೌಲ್ಯವಾಗಿ ಪೇಜ್ ಬ್ಲಾಕ್ ಆರೆನಾ ನಿರ್ವಹಿಸಿಡುವುದಿಲ್ಲ, ನಿರಂತರ ಎರಡು ನಿಷ್ಕ್ರಿಯ ಟಿಕ್‌ಗಳ ನಂತರ ಮಾತ್ರ ಮರುಪಡೆಯಲಾಗುತ್ತದೆ.

- `with_min_keep_arena` / `min_keep_arena`: ಪ್ರತಿ ಡಿಗ್ರಿ ನಿಷ್ಕ್ರಿಯವಾಗಿದ್ದಾಗ ಕನಿಷ್ಠ ನಿರ್ವಹಿಸಿಡುವ ಪೇಜ್ ಬ್ಲಾಕ್ ಆರೆನಾ ಸಂಖ್ಯೆ.
- `with_idle_tick_min` / `idle_tick_min`: ಎಷ್ಟು ನಿರಂತರ ನಿಷ್ಕ್ರಿಯ ಟಿಕ್‌ಗಳ ನಂತರ ಮರುಪಡೆತಕ್ಕೆ ಅನುಮತಿ ಸಿಗುತ್ತದೆ.

`BufPool` ಏಕ-ಕರ್ನಲ್ಲಿ ಐದು ಶ್ರೇಣಿಯ ಪೇಜ್ ಬ್ಲಾಕ್ ಪೂಲ್‌ಗಳನ್ನು ಹೊಂದಿರುತ್ತದೆ, ಪ್ರತಿ ಪೇಜ್ ಬ್ಲಾಕ್ ಪೂಲ್ ಕರ್ನಿಂದ ನೇರವಾಗಿ ನಕ್ಷೆಗೊಳಿಸಲ್ಪಟ್ಟಿದೆ, ಬ್ಲಾಕ್ ಸ್ಥಿತಿ `u64` ಬಿಟ್‌ಮ್ಯಾಪ್‌ಗಳಲ್ಲಿ ಒತ್ತಿಸಲ್ಪಟ್ಟಿದೆ: ಮೊದಲ 64 ಪೇಜ್ ಬ್ಲಾಕ್ ಪೂಲ್‌ಗಳ ಲಭ್ಯ ಬಿಟ್‌ಗಳನ್ನು ಬಕೆಟ್‌ನಲ್ಲಿ ಇನ್‌ಲೈನ್ ಇರಿಸಲಾಗಿದೆ, ಹೆಚ್ಚಿನವು ಪೂರಕ ಬಿಟ್‌ಮ್ಯಾಪ್‌ಗಳಲ್ಲಿ ಇರಿಸಲಾಗಿದೆ. ಅಲೋಕೇಷನ್ ಮತ್ತು ಮರಳಿಸುವಿಕೆ ಇನ್‌ಲೈನ್ ಉಷ್ಣ ಮಾರ್ಗಗಳು; ಮರಳಿಸುವಾಗ ಪೇಜ್ ಬ್ಲಾಕ್ ಪೂಲ್ ಪೂರ್ಣದಿಂದ ಖಾಲಿ ಬ್ಲಾಕ್ ಇರುವ ಸ್ಥಿತಿಗೆ ಬದಲಾದಾಗ ಮಾತ್ರ ಲಭ್ಯ ಬಿಟ್ ಬರೆಯಲಾಗುತ್ತದೆ, ಇತರ ಸ್ಥಿತಿಯಲ್ಲಿ ಬಿಟ್‌ಮ್ಯಾಪ್‌ಗೆ ಸ್ಪರ್ಶಿಸುವುದಿಲ್ಲ. ಬಕೆಟ್ ಸ್ಥಿತಿ `UnsafeCell` ನಲ್ಲಿ ಇರುತ್ತದೆ, ಪ್ರತಿ ಕಾರ್ಯದ ಕೇವಲ ಒಂದೇ ಕರೆಯಲ್ಲಿ ಏಕಾಧಿಪತ್ಯ ಉಲ್ಲೇಖ ತೆಗೆದುಕೊಂಡು ತಕ್ಷಣ ಮುಗಿಸುತ್ತದೆ, ಉಲ್ಲೇಖ ವಿರೋಧ ಉಂಟಾಗುವುದಿಲ್ಲ, `RefCell` ನ ರನ್ನಟೈಮ್ ಪರಿಶೋಧನೆಯ ಶೂನ್ಯವೂ ಇಲ್ಲ; `handle_cnt` ರಚನೆಯ ಮೊದಲ ಕ್ಷೇತ್ರದಲ್ಲಿ ಇರಿಸಲಾಗಿದೆ, `Rc` ಎಣಿಕೆ ಮತ್ತು ಮೊದಲ ಬಕೆಟ್‌ನ ಉಷ್ಣ ಕ್ಷೇತ್ರದೊಂದಿಗೆ ಮೊದಲ ಕ್ಯಾಶ್ ಲೈನ್ ಅನ್ನು ಹಂಚಿಕೊಳ್ಳುತ್ತದೆ, ಮರಳಿಸುವಿಕೆ ಮಾರ್ಗ ಮೊದಲು ಅದನ್ನು ಓದುತ್ತದೆ, ನಂತರ ಖಾಲಿ ಸ್ಥಿತಿಯನ್ನು ಸ್ಪರ್ಶಿಸಬೇಕೆಂದು ನಿರ್ಧರಿಸುತ್ತದೆ.

- `new` / `with_cfg` / `cfg`: ಪೂಲ್ ಸೃಷ್ಟಿಸಿ ಮತ್ತು ನೀತಿಯನ್ನು ಓದಿ ಅಥವಾ ಸೆಟ್ ಮಾಡಿ.
- `alloc` / `alloc_for`: ನಿರ್ದಿಷ್ಟ ಡಿಗ್ರಿಯ ಅಥವಾ ಕನಿಷ್ಠ ಹೊತ್ತೊಯ್ಯಬಲ್ಲ ಗಾತ್ರದ ಬ್ಲಾಕ್ ಧಣಿ ಮಾಡುತ್ತದೆ, ಎರಡನೇದು ಶೂನ್ಯ ಮತ್ತು ಅತಿದೊಡ್ಡ ಗಾತ್ರಕ್ಕೆ `None` ಮರಳಿಸುತ್ತದೆ.
- `trim_idle_rss`: ಏಕವ್ಯವಕಾರ ನಾನೋಸೆಕೆಂಡ್ ಓದನ್ನು ಪಡೆಯುತ್ತದೆ, ಪೂರ್ಣಾಂಕ ಘಾತ ಅನುಕೂಲ ಸರಾಸರಿ ಘಟಕದಿಂದ ಉನ್ನತ ಮಟ್ಟವನ್ನು ಅಂದಾಜು ಮಾಡುತ್ತದೆ, ನಿಷ್ಕ್ರಿಯ ಪೇಜ್ ಬ್ಲಾಕ್ ಆರೆನಾ ಮ್ಯಾಪ್ ತೆರೆಯುತ್ತದೆ ಅಥವಾ ಸ್ಥಳದಲ್ಲಿ ಸ್ಥಿರ ಪೇಜ್‌ಗಳನ್ನು ತೊಡೆಯುತ್ತದೆ, ಮರುಪಡೆತ ಸಂಖ್ಯೆಯನ್ನು ಮರಳಿಸುತ್ತದೆ.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: ಸಕ್ರಿಯ ಬ್ಲಾಕ್, ಮ್ಯಾಪ್ ಮಾಡಿದ ಪೇಜ್ ಬ್ಲಾಕ್ ಆರೆನಾ ಮತ್ತು ಮ್ಯಾಪ್ ಮಾಡಿದ ಬೈಟ್ ಸಂಖ್ಯೆ.
- `Clone` ಕೇವಲ ಹ್ಯಾಂಡಲ್ ಎಣಿಕೆ ಹೆಚ್ಚಿಸುತ್ತದೆ; ಅಂತಿಮ ಹ್ಯಾಂಡಲ್ ಮುಕ್ತವಾದಾಗ, ಪೂರ್ತಿ ನಿಷ್ಕ್ರಿಯ ಪೇಜ್ ಬ್ಲಾಕ್ ಆರೆನಾ ತಕ್ಷಣ ಮ್ಯಾಪ್ ತೆರೆಯಲಾಗುತ್ತದೆ, ಗದ್ದದ ಆರೆನಾ ಅಂತಿಮ ಬ್ಲಾಕ್ ಮರಳಿದಾಗ ಸ್ವಯಂ ಮುಕ್ತವಾಗುತ್ತದೆ.
- `ReclaimHook` ಅನುಸರಿಸುತ್ತದೆ, `on_reclaim` `trim_idle_rss` ಗೆ ಮುಂದುವರಿಸುತ್ತದೆ.

`PooledBuf` ಧಣಿ ಮಾಡಿದ ಬರಹ-ಸಾಮರ್ಥ್ಯದ ಬ್ಲಾಕ್, ವಿನಾಶ, ಮುನುವಿಕೆ ಅಥವಾ ಟೋಕನ್ ಮುಕ್ತೀಕರಣ ಎಲ್ಲವೂ ಬ್ಲಾಕ್ ಅನ್ನು ಪೇಜ್ ಬ್ಲಾಕ್ ಆರೆನಾಕ್ಕೆ ಮರಳಿಸುತ್ತವೆ.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: ಕಾಣಬಹುದಾದ ಉದ್ದ, ಬ್ಲಾಕ್ ಗಾತ್ರ, ಡಿಗ್ರಿ ಮತ್ತು ಉದ್ದ ಮಾರ್ಪಾಡು.
- `as_slice` / `as_mut_slice` / `set_len`: ಕಾಣಬಹುದಾದ ಬೈಟ್‌ಗಳು ಮತ್ತು `unsafe` ಉದ್ದ ಮಾರ್ಪಾಡು.
- `freeze`: ಕಾಣಬಹುದಾದ ಬೈಟ್‌ಗಳನ್ನು `LocalBuf` ಆಗಿ ಮುನಿ, ಮುಂದೆಯನ್ನು ಹೊಂದಾಣಿಕೆಯ ಮುಕ್ತೀಕರಣ ಕಾಲ್‌ಬ್ಯಾಕ್‌ನ ಜೊತೆ ಬ್ಲಾಕ್ ಮುಂದೆಗೆ ಬದಲಾಯಿಸಲಾಗುತ್ತದೆ; ಪೂಲ್ ಹ್ಯಾಂಡಲ್‌ಗಳೆಲ್ಲಾ ಮುಕ್ತವಾದರೂ, ಅಂತಿಮ ದೃಷ್ಟಿಕೋನ ವಿನಾಶವಾದಾಗ ಬ್ಲಾಕ್ ಅನ್ನು ಸರಿಯಾದ ಪೇಜ್ ಬ್ಲಾಕ್ ಆರೆನಾಕ್ಕೆ ಮರಳಿಸಲಾಗುತ್ತದೆ, ಖಾಲಿ ಮೌಲ್ಯ ನೇರವಾಗಿ ಮರಳಿಸಲಾಗುತ್ತದೆ.
- `IoBuf`, `IoBufMut` ಮತ್ತು `SetLen` ಅನುಸರಿಸುತ್ತದೆ; ಟೋಕನ್ `PooledRaw` ಪೂರ್ಣ ಬ್ಲಾಕ್ ಹಿಡಿದಿರುತ್ತದೆ.

### ಕಾಂಬಿನೇಟರ್

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ಮತ್ತು `WriteAtRentExt` ಎಲ್ಲಾ ಸಂಬಂಧಿತ ಹರಿವುಗಳಿಗೆ ಸ್ವಯಂ ಅನುಸರಿಸಲ್ಪಡುತ್ತವೆ, ಮೂಲಾಂಶ `impl Future` ಮರಳಿಸುತ್ತವೆ, ಬಾಕ್ಸಿಂಗ್ ಇಲ್ಲ.

- `read_exact`: `0..buf_cap()` ತುಂಬಿಸುತ್ತದೆ; ಮೊದಲ ಪ್ರಯತ್ನದಲ್ಲಿ ಬಫರ್ ಅನ್ನು ನೇರವಾಗಿ ಸ್ಟ್ರೀಂಗೆ ಒಪ್ಪಿಸಿ, `Slice` ನಲ್ಲಿ ಅರಳುವುದಿಲ್ಲ, ತುಂಬಿದಾಗ ಮರಳುತ್ತದೆ, ಕೇವಲ ಭಾಗಶಃ ಓದ ಅಥವಾ `Interrupted` ಆದಾಗ ಮುಂದುವರಿಕೆ ಲೂಪ್‌ನಲ್ಲಿ ಪ್ರವೇಶಿಸುತ್ತದೆ; ಸಾಮರ್ಥ್ಯ ಶೂನ್ಯವಾಗಿದ್ದರೆ ನೇರವಾಗಿ ಯಶಸ್ಸು, `u32::MAX` ಮೀರಿದರೆ ಒಪ್ಪಿಸುವಿಕೆಗೆ ಮುನ್ನ ಅಪ್ಪಳಿಸಲಾಗುತ್ತದೆ; ಮೂಲ ಮೊದಲೇ ಮುಗಿದರೆ `UnexpectedEof` ವರದಿ, ಸ್ಟ್ರೀಂ ಬಫರ್ ಅನ್ನು ಕುಚ್ಛಮಾಡಿದರೆ `InvalidData` ವರದಿ.
- `write_all`: ಪೂರ್ತಿ ಆರಂಭಿಕ ಭಾಗವನ್ನು ಬರೆಯುತ್ತದೆ; ಮೊದಲ ಪ್ರಯತ್ನದಲ್ಲಿ ಅದೇ ರೀತಿ ಬಫರ್ ಅನ್ನು ನೇರವಾಗಿ ಒಪ್ಪಿಸಿ, ಒಮ್ಮೆಗೆ ಬರೆಯಲಾದಾಗ ಮರಳುತ್ತದೆ; ಸ್ವೀಕರಾ ಬೈಟ್‌ಗೂ ಒಪ್ಪಿಕೊಳ್ಳದಿದ್ದರೆ `WriteZero` ವರದಿ.
- `write_vec_all`: `total_len` ಪ್ರಮಾಣದಲ್ಲಿ ಪೂರ್ಣ ವೆಕ್ಟರ್ ಬರೆಯುತ್ತದೆ, ಭಾಗಶಃ ಬರವಣಿಗೆನಂತರ ಒಳಗಿನ ಕರ್ಸರ್ ಸ್ವೀಕರಿಸಿದ ಬೈಟ್‌ಗಳನ್ನು ಮುಚ್ಚುತ್ತದೆ, ಮುಂದಿನ ಸುತ್ತು ಸರಿಯಾದ ಸ್ಥಾನದಿಂದ ಮುಂದುವರಸುತ್ತದೆ.
- `read_exact_at`: `&self` ಮೂಲಕ `off` ಯಿಂದ ನಿರಂತರ ಸ್ಥಾನ-ಆಧಾರಿತ ಓದು, ಆಫ್‌ಸೆಟ್ ಪ್ರಗತಿಯೊಂದಿಗೆ ಮುಂದ ಸರಿಯುತ್ತದೆ; ಆಫ್‌ಸೆಟ್ ಸಂಕಲನ `u64` ದಾಟಿದರೆ `BufError::OffsetOverflow` ಸೂಚಿಸುತ್ತದೆ.
- `write_all_at`: `&mut self` ಮೂಲಕ ಏಕ್ಯ ಸ್ಥಾನ-ಆಧಾರಿತ ಬರವಣಿಗೆ, ಅದೇ ಹ್ಯಾಂಡಲ್‌ನ ಮೇಲಿನ ಬರವಣಿಗೆ ಪರಸ್ಪರ ಏಕೀಕರಣ ತಪ್ಪಿಸುತ್ತದೆ.

ಪ್ರತಿ ಪದ್ಧತಿಯಲ್ಲಿ ತಪ್ಪಾದಾಗ ಬಫರ್ ತಪ್ಪಿನೊಂದಿಗೆ ಮರಳುತ್ತದೆ.

### ನಿರ್ವಹಿತ ನಕಲಿಕೆ

`copy_managed` ಮತ್ತು `copy_managed_pooled` ನಿರ್ವಹಿತ ಓದುಗ ಪ್ರತಿ ಧಣಿಯದ ವಿಂಡೋವನ್ನು ಬರವಣಿಗೆ ತುದಿಗೆ ಬರೆಯುತ್ತವೆ, ವಿಂಡೋವನ್ನು ಮೊದಲು ಪ್ರಸಂಗೀಕರಣಕ್ಕೆ ನಕಲಿಸಿ, ನಂತರ `consume` ರದ್ದುಗೊಳಿಸಿ, ಆಗ ಮಾತ್ರ ಬರವಣಿಗೆ ಸಲ್ಲಿಸಲಾಗುತ್ತದೆ, ಆದ್ದರಿಂದ ಬರವಣಿಗೆ ಓದುಗನ ರಿಂಗ್ ಬಫರ್ ಅನ್ನು ಧಣಿಸುವುದಿಲ್ಲ.

- `copy_managed`: ಮೊದಲ ಸುತ್ತು ನಿರ್ದಿಷ್ಟ 64 KiB ಶಿರ್ಷೆ ಇಲ್ಲದ `LocalBufMut` ಪೂರಕ ಅಲೋಕೇಷನ್, ಇದರ ನಂತರ ಪ್ರತಿ ಸುತ್ತು `clear` ನಂತರ `put_slice`.
- `copy_managed_pooled`: ಮೊದಲ ಸುತ್ತು ವಿಂಡೋ ಗಾತ್ರದ ಆಧಾರದ ಮೇಲೆ ಪೂಲ್‌ನಿಂದ ಕನಿಷ್ಠ ಹೊತ್ತೊಯ್ಯಬಲ್ಲ ಬ್ಲಾಕ್ ತೆಗೆದುಕೊಳ್ಳುತ್ತದೆ, ವಿಂಡೋ ದೊಡ್ಡದಾದಾಗ ಗರಿಷ್ಠ `K64` ವರೆಗೆ ಏರಿಸಬಹುದು, ಎಲ್ಲಾ ಡಿಗ್ರಿಗಳನ್ನು ದಾಟಿದರೆ `InvalidInput` ಸೂಚಿಸುತ್ತದೆ; ಪ್ರಸಂಗೀಕರಣ ಬ್ಲಾಕ್ ಪೂಲ್‌ನಿಂದ ಬರುತ್ತದೆ, ಪಿಕ್ಕಲ್ ಅಥವಾ ರದ್ದತಿಯಾಗಿದ್ದರೆ ನೇರವಾಗಿ ಮರಳಿಸಲಾಗುತ್ತದೆ.
- ಎರಡೂ ಬರವಣಿಗೆ ತುದಿ ಸ್ವೀಕರಿಸಿದ ಬೈಟ್ ಒಟ್ಟು ಮೊತ್ತವನ್ನು ಮರಳಿಸುತ್ತವೆ, ಎಣಿಕೆ `u64` ದಾಟಿದರೆ `InvalidData` ಸೂಚಿಸುತ್ತದೆ.

ಎರಡರ ವ್ಯತ್ಯಾಸವು ಕೇವಲ ಪ್ರಸಂಗೀಕರಣ ಮೂಲದಲ್ಲಿ ಮಾತ್ರ: ಮೊದಲದು ಸ್ವಯಂ ಹೀಪ್ ಬ್ಲಾಕ್ ರಚಿಸುತ್ತದೆ, ಎರಡನೆಯದು ಪೂಲ್ ಬ್ಲಾಕ್ ಪುನರ್ಬಳಕೆ ಮಾಡುತ್ತದೆ.

### ಐಚ್ಛಿಕ ಬೈಟ್ ಹ್ಯಾಂಡಲ್

ಐಚ್ಛಿಕ `bytes` ಅವಲಂಬನೆ ಸಕ್ರಿಯಗೊಳಿಸಿದಾಗ, `ByteBuf` ಅಪರಿವರ್ತನೆ `Bytes` ಪ್ಯಾಕೇಜ್ ಮಾಡುತ್ತದೆ, `ByteBufMut` `BytesMut` ಪ್ಯಾಕೇಜ್ ಮಾಡುತ್ತದೆ, ಎರಡೂ `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, ಮತ್ತು `Bytes` ಜೊತೆ ದ್ವಿದಿಗ್ತ ಪರಿವರ್ತನೆ; `IoBuf` ಅನುಸರಿಸುತ್ತದೆ, ಟೋಕನ್ ಆದೇ `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` ಮತ್ತು `SetLen` ಅನುಸರಿಸುತ್ತದೆ, ಬರಹ-ಸಾಮರ್ಥ್ಯದ ಸಂಪರ್ಕ ಪೂರ್ಣ ಸಾಮರ್ಥ್ಯವನ್ನು ಮುಚ್ಚುತ್ತದೆ.

### ತಪ್ಪುಗಳು

`BufError` ಗೆ `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ಮತ್ತು `OffsetOverflow { off, delta }` ಮೂರು ವೇರಿಯೆಂಟ್‌ಗಳಿವೆ, `io::Error` ಗೆ ಪರಿವರ್ತನೆ ಮಾಡುವಾಗ ಎಲ್ಲವೂ `InvalidInput` ಗೆ ಅನುಚ್ಛರಿಸಲ್ಪಡುತ್ತವೆ.
