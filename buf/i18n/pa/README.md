[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio ਰਨਟਾਈਮ ਦਾ ਬਫਰ ਫਾਊਂਡੇਸ਼ਨ ਲੇਅਰ, ਸਿੰਗਲ-ਕੋਰ ਈਵੈਂਟ ਲੂਪ ਲਈ ਅਲਾਈਨਡ ਸਟੋਰੇਜ, ਕੰਪੈਕਟ ਵਿਊ, ਗੈਰ-ਅਟੋਮਿਕ ਲੋਕਲ ਆਧਿਕਾਰ, ਪੇਜ-ਅਲਾਈਨਡ ਪੇਜ ਬਲਾਕ ਪੂਲ, ਅਤੇ ਬਾਕਸਿੰਗ-ਮੁਕਤ ਪੜ੍ਹਨ/ਲਿਖਣ ਕੰਬੀਨੇਟਰ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

ਕੰਪਲੀਸ਼ਨ-ਤਰ੍ਹਾਂ ਦੇ ਪੜ੍ਹਨ/ਲਿਖਣ ਕਾਲ ਕਰਨ ਵੇਲੇ, ਜਦੋਂ ਕਰਨਲ ਬਫਰ ਧਰੇ ਹੋਵੇ ਤਾਂ ਯੂਜ਼ਰ-ਸਪੇਸ ਵਿੱਚ ਐਕਸਕਲੂਸਿਵ ਪਾਇੰਟਰ ਨਹੀਂ ਛੱਡੇ ਜਾ ਸਕਦੇ; ਵਾਪਸੀ ਤੋਂ ਬਾਅਦ ਬਫਰ ਨੂੰ ਅਸਲੀ ਹੀ ਵਾਪਸ ਕਰਨਾ ਪੈਂਦਾ ਹੈ। `hio_buf` ਇਹਨਾਂ ਲਾਗੂ ਹਦੂਆਂ ਨੂੰ ਟਾਈਪਾਂ ਵਿੱਚ ਜਾਮ ਕਰ ਲੈਂਦਾ ਹੈ: ਐਡ੍ਰਸ ਆਪਣੇ ਲਾਈਫਸਾਈਕਲ ਦੌਰਾਨ ਸਥਿਰ ਰਹਿੰਦਾ ਹੈ, ਆਧਿਕਾਰ ਪੂਰਾ ਤੌਰ 'ਤੇ ਬਾਹਰ ਦੇਣ ਤੋਂ ਬਾਅਦ ਮੁੜ-ਸਿਰਜ਼ਿਆ ਜਾਂਦਾ ਹੈ, ਫੇਲ੍ਹ ਜਾਂ ਕੈਂਸਲ ਕਰਨ 'ਤੇ ਵੀ ਅਲਾਕੇਸ਼ਨ ਖੋਹ ਨਹੀਂ ਹੁੰਦੀ।

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਹੱਥ-ਬਦਲਾਅ 'ਤੇ ਕੋਈ ਬੀਲੀਅਸ ਨਹੀਂ ਰਹਿੰਦਾ: ਟੋਕਨ ਪੂਰੇ ਬਲਾਕ ਦਾ ਆਧਿਕਾਰ ਧਰਦਾ ਹੈ, ਕਰਨਲ ਵਰਤੋਂ ਦੌਰਾਨ ਕੋਈ ਖੁੱਲ੍ਹਾ ਰੈਫਰੈਂਸ ਨਹੀਂ ਰਹਿੰਦਾ।
- ਐਡ੍ਰਸ ਸਥਿਰ: ਇਨਲਾਈਨ ਪੇਅਲੋਡ ਨੂੰ ਕਰਨਲ ਨੂੰ ਸੌਪਣ ਤੋਂ ਪਹਿਲਾਂ ਸ਼ੇਅਰਡ ਬਲਾਕ ਵਿੱਚ ਉੱਚਾ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਟੋਕਨ ਫਿਲਾਂ ਕਰਨਾ ਪਾਇੰਟਰ ਨੂੰ ਅਸਥਿਰ ਨਹੀਂ ਕਰਦਾ।
- ਕੰਪੈਕਟ ਵਿਊ: ਓਫ਼ਸੈਟ `u32` ਵਿੱਚ ਸੰਭਾਲੇ ਜਾਂਦੇ ਹਨ, ਦੁਹਰੀ ਸਲਾਈਸਿੰਗ 'ਤੇ ਕੋਈ ਅਲਾਕੇਸ਼ਨ ਨਹੀਂ ਹੁੰਦੀ।
- ਗੈਰ-ਅਟੋਮਿਕ ਗਿਣਤੀ: ਸਿੰਗਲ-ਕੋਰ 'ਤੇ ਰਵਾਇਤੀ ਅੰਕਾਂ ਨਾਲ ਆਧਿਕਾਰ ਸੰਖਿਆ ਦੀ ਪਾਲਣਾ ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਅਟੋਮਿਕ ਇੰਸਟਰਕਸ਼ਨ ਬਚਦੀਆਂ ਹਨ।
- ਪੂਲ-ਜ਼ੀਰੋ-ਕਾਪੀ: ਫ੍ਰੀਜ਼ ਸਿਰਫ਼ ਆਧਿਕਾਰ ਹੱਥ-ਬਦਲਦਾ ਹੈ, ਬਲਾਕ ਅੰਤਿਮ ਵਿਊ ਛੱਡਣ 'ਤੇ ਪੂਲ ਵਿੱਚ ਵਾਪਸ ਜਾਂਦਾ ਹੈ।
- ਆਈਡਲ ਰਿਕਲੇਮੇਸ਼ਨ: ਐਕਟਿਵ ਹਾਈ-ਵਾਟਰਮਾਰਕ ਦੇ ਆਧਾਰ 'ਤੇ ਫ਼ੈਸਲਾ ਲਿਆ ਜਾਂਦਾ ਹੈ ਕਿ ਯੂਨਮੈਪ ਕਰਨਾ ਹੈ ਜਾਂ ਰਿਜ਼ਿਡੈਂਟ ਪੇਜਸ ਜਗ੍ਹਾ-ਵੱਲੋਂ ਫੇਕ ਦੇਣੇ ਹਨ।
- ਫੇਲ੍ਹ 'ਤੇ ਬਫਰ ਨਹੀਂ ਖੋਹੀ ਜਾਂਦੀ: ਕੰਬੀਨੇਟਰ ਏਰਰ ਅਤੇ ਬਫਰ ਦੋਵਾਂ ਨੂੰ ਮਿਲ ਕੇ ਵਾਪਸ ਕਰਦਾ ਹੈ।
- ਵਿਕਲਪਿਕ `bytes`: `Bytes` ਅਤੇ `BytesMut` ਦੀਆਂ ਵਰੈਪਰ ਪ੍ਰਦਾਨ ਕਰਦੀ ਹੈ।

## ਫਾਈਲ ਲੇਆਊਟ

- `src/lib.rs`: ਮੋਡਿਊਲ ਐਕਸਪੋਰਟ, ਸਾਰੇ ਪਬਲਿਕ ਟਾਈਪ ਕ੍ਰੇਟ ਰੁੱਟ ਤੋਂ ਇੰਪੋਰਟ।
- `src/error.rs`: `BufError` ਅਤੇ `io::Error` ਤੱਕ ਦੀ ਕਨਵਰਜ਼ਨ।
- `src/sys.rs`: ਨਿੱਜੀ ਸਿਸਟਮ ਕਾਲ, ਲੇਰਜ਼-ਪੇਜ ਹਿੰਟ, ਪੇਜ ਬਲਾਕ ਮੈਪਿੰਗ ਅਤੇ ਰਿਲੀਜ਼, ਰਿਜ਼ਿਡੈਂਟ ਪੇਜ ਡਿਸਕਾਰਡ।
- `src/raw.rs`: `IoPair`, ਅਤੇ ਵਿਕਲਪਿਕ `bytes` ਡਿਪੈਂਡੈਂਸੀ ਹੇਠਾਂ `ByteBuf` ਅਤੇ `ByteBufMut`।
- `src/aligned.rs`: `ALIGN_4K` ਅਤੇ `AlignedBuf`।
- `src/slice.rs`: `Slice` ਅਤੇ ਪੜ੍ਹਨ/ਲਿਖਣ ਦੋਵਾਂ ਪੱਖਾਂ ਲਈ ਸਲਾਈਸਿੰਗ ਐਕਸਟੈਂਸ਼ਨ ਟਰੈੱਟ `IoBufExt`, `IoBufMutExt`।
- `src/local.rs`: `LocalBuf`, `LocalBufMut` ਅਤੇ ਟੋਕਨ `LocalRaw`, `LocalMutRaw`।
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ਅਤੇ `CLASS_CNT`।
- `src/comb.rs`: ਚਾਰ ਕੰਬੀਨੇਟਰ ਟਰੈੱਟ, ਅਤੇ `copy_managed` ਅਤੇ `copy_managed_pooled`।
- `examples/buf_basic.rs`: ਪੂਰਾ ਚੱਲਣ-ਯੋਗ ਡੈਮੋ।

## ਵਰਤੋਂ ਅਤੇ ਇੰਟਰਫੇਸ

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

ਪੂਰਾ ਚੱਲਣ-ਯੋਗ ਡੈਮੋ ਇੱਥੇ ਦੇਖੋ: [examples/buf_basic.rs](../../examples/buf_basic.rs)।

## ਇੰਟਰਫੇਸ

### ਅਲਾਈਨਡ ਸਟੋਰੇਜ

`AlignedBuf` ਦਾ ਸ਼ੁਰੂਆਤੀ ਐਡ੍ਰਸ `ALIGN_4K` (4096 ਬਾਇਟ) 'ਤੇ ਅਲਾਈਨਡ ਹੁੰਦਾ ਹੈ, ਢਾਂਚਾ 24 ਬਾਇਟ ਆਕ੍ਰਮਿੰਦਾ ਹੈ, ਸਿੱਧਾ ਪੜ੍ਹਨ/ਲਿਖਣ ਲਈ; ਇਹ ਪੂਰੀ ਅਲਾਕੇਸ਼ਨ ਦੀ ਇਕਹਿਰੀ ਮਲਕੀਅਤ ਰੱਖਦਾ ਹੈ, ਥ੍ਰੈਡਾਂ ਦੇ ਵਿਚਕਾਰ ਫਿਲਾਂ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ, ਪਰ ਲਿਖਣ-ਯੋਗ ਬਾਇਟ ਨਹੀਂ ਸਾਂਝੇ ਕਰਦਾ।

- `try_with_cap` / `with_cap`: `cap` ਬਾਇਟ ਵੰਡਦਾ ਹੈ, ਦਿਖਾਈ ਦੇਣ ਵਾਲੀ ਲੰਬਾਈ ਜ਼ੀਰੋ; ਜਦੋਂ ਲੇਆਊਟ ਦਰਸਾਈ ਨਹੀਂ ਜਾ ਸਕਦੀ ਤਾਂ ਪਹਿਲਾ `BufError::CapOverflow` ਵਾਪਸ ਕਰਦਾ ਹੈ, ਦੂਜਾ ਸਿੱਧਾ ਪੈਨਿਕ ਕਰਦਾ ਹੈ।
- `with_zeroed`: `cap` ਬਾਇਟ ਵੰਡਦਾ ਅਤੇ ਜ਼ੀਰੋ-ਇਨੀਸ਼ੀਅਲਾਈਜ਼ ਕਰਦਾ ਹੈ, ਦਿਖਾਈ ਦੇਣ ਵਾਲੀ ਲੰਬਾਈ ਕੈਪੈਸਿਟੀ ਦੇ ਬਰਾਬਰ।
- `from_slice`: ਵੰਡਦਾ ਅਤੇ `src` ਕਾਪੀ ਕਰਦਾ ਹੈ, ਦਿਖਾਈ ਦੇਣ ਵਾਲੀ ਲੰਬਾਈ ਸਲਾਈਸ ਦੀ ਲੰਬਾਈ ਦੇ ਬਰਾਬਰ।
- `cap` / `len` / `is_empty`: ਕੈਪੈਸਿਟੀ, ਦਿਖਾਈ ਦੇਣ ਵਾਲੀ ਲੰਬਾਈ ਅਤੇ ਖਾਲੀ-ਨਹੀਂ ਦੀ ਜਾਂਚ।
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: ਪਹਿਲੇ ਬਾਇਟ ਦਾ ਐਡ੍ਰਸ ਅਤੇ ਦਿਖਾਈ ਦੇਣ ਵਾਲਾ ਪ੍ਰੀਫਿਕਸ।
- `clear` / `truncate` / `set_len`: ਸਾਰੇ ਬਾਇਟ ਲੁਕਾਓ, ਟਰੰਕੇਟ ਕਰੋ, ਦਿਖਾਈ ਦੇਣ ਵਾਲੀ ਲੰਬਾਈ ਤਜੋਰ ਕਰੋ; `set_len` `unsafe` ਹੈ, ਕੈਪੈਸਿਟੀ ਤੋਂ ਬਾਹਰ ਜਾਣ 'ਤੇ ਕੈਪੈਸਿਟੀ ਤੱਕ ਟਰੰਕੇਟ।
- `hint_hugepage`: ਕਰਨਲ ਨੂੰ ਇਸ ਅਲਾਕੇਸ਼ਨ ਲਈ ਲੇਰਜ਼ ਪੇਜਸ ਦੀ ਸਹਾਇਤਾ ਮੰਗਦਾ ਹੈ, `false` ਦਾ ਮਤਲਬ ਹੈ ਕਿ ਸਮਰਥਿਤ ਨਹੀਂ, ਅਸਵੀਕਾਰ ਕੀਤਾ ਗਿਆ, ਜਾਂ ਹਿੰਟ ਕਰਨ ਲਈ ਕੋਈ ਬਾਇਟ ਨਹੀਂ।

ਖਾਲੀ ਮੁੱਲ ਐਡ੍ਰਸ `ALIGN_4K` ਵਾਲਾ ਖੁੱਲ੍ਹਾ ਪਾਇੰਟਰ ਵਰਤਦਾ ਹੈ, ਜ਼ੀਰੋ-ਲੰਬਾਈ ਸਲਾਈਸ ਅਜੇ ਵੀ ਨਿਹੀਰ ਹੁੰਦੀ ਹੈ; `Deref`, `AsRef` ਅਤੇ `AsMut` ਸਾਰੇ ਦਿਖਾਈ ਦੇਣ ਵਾਲੇ ਪ੍ਰੀਫਿਕਸ ਵੱਲ ਇਸ਼ਾਰਾ ਕਰਦੇ ਹਨ। `IoBuf` ਟੋਕਨ ਐਡ੍ਰਸ, ਕੈਪੈਸਿਟੀ ਅਤੇ ਲੰਬਾਈ ਹੈ, `IoBufMut` ਕਰਨਲ ਨੂੰ ਪੂਰੀ ਕੈਪੈਸਿਟੀ ਦਾ ਹੱਥ ਬਦਲਦਾ ਹੈ।

### ਕੰਪੈਕਟ ਵਿਊ

`Slice<B>` ਹੇਠਲੇ ਬਫਰ 'ਤੇ `start..end` ਸੰਭਾਲਦਾ ਹੈ, ਦੋ ਓਫ਼ਸੈਟ `u32` ਵਿੱਚ ਫੁੱਲੇ ਹਨ, `Slice<Vec<u8>>` ਬਿਲਕੁਲ 32 ਬਾਇਟ ਹੈ, ਦੁਹਰੀ ਸਲਾਈਸਿੰਗ 'ਤੇ ਕੋਈ ਅਲਾਕੇਸ਼ਨ ਨਹੀਂ।

- `Slice::new` / `new_mut`: ਕ੍ਰਮਵਾਰ ਇਨੀਸ਼ੀਅਲਾਈਜ਼ਡ ਪ੍ਰੀਫਿਕਸ ਅਤੇ ਲਿਖਣ-ਯੋਗ ਕੈਪੈਸਿਟੀ ਨਾਲ ਰੇਂਜ ਦੀ ਜਾਂਚ; ਸੀਮਾ-ਬਾਹਰ `BufError::SliceOutOfBound` ਵਾਪਸ ਕਰਦਾ ਹੈ, ਅੰਤ ਓਫ਼ਸੈਟ `u32` ਵਿੱਚ ਨਹੀਂ ਫਿੱਟ ਹੁੰਦੀ ਤਾਂ `CapOverflow` ਵਾਪਸ ਕਰਦਾ ਹੈ।
- `into_inner` / `as_inner` / `as_inner_mut`: ਮਾਲਿਕ ਵਾਪਸ ਲੈਣ ਜਾਂ ਬੋਰੋ ਕਰਨ, ਅੰਤਿਮ ਦੋ ਵਿਊ ਤੋਂ ਬਾਹਰ ਨਿਕਲਦੇ ਹਨ।
- `start` / `end` / `range`: ਵਿਊ ਦਾ ਹੇਠਲੇ ਬਫਰ ਵਿੱਚ ਮੁੱਖ-ਤੌਰ 'ਤੇ ਓਫ਼ਸੈਟ।
- `sub_slice` / `sub_slice_mut` / `flatten`: ਅੱਗੇ ਵਧੋਂ ਸਲਾਈਸਿੰਗ, ਜਾਂ ਦੋ ਪਰਤਾਂ ਦੇ ਵਿਊ ਨੂੰ ਇੱਕ ਵਿੱਚ ਜੋੜਨਾ।
- `IoBufExt::try_slice` / `slice`: ਹਰ ਰਿਡ-ਓਨਲੀ ਬਫਰ ਲਈ ਵਿਊ ਕੱਟਣਾ, `slice` ਸੀਮਾ-ਬਾਹਰ 'ਤੇ ਪੈਨਿਕ ਕਰਦਾ ਹੈ।
- `IoBufMutExt::try_slice_mut` / `slice_mut`: ਹਰ ਲਿਖਣ-ਯੋਗ ਬਫਰ ਲਈ ਲਿਖਣ-ਯੋਗ ਵਿਊ ਕੱਟਣਾ।

`Slice` `IoBuf`, `IoBufMut` ਅਤੇ `SetLen` ਲਾਗੂ ਕਰਦੀ ਹੈ: ਡਿਕੰਪੋਜ਼ ਕਰਨ 'ਤੇ ਹੇਠਲਾ ਐਡ੍ਰਸ ਦਿਖਾਈ ਦੇਣ ਵਾਲੇ ਸ਼ੁਰੂਆਤੀ ਨਿੰਕ ਤੱਕ ਅੱਗੇ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਟੋਕਨ ਪੂਰੇ ਬਲਾਕ ਅਲਾਕੇਸ਼ਨ ਧਰਦਾ ਹੈ, ਵਾਪਸ ਕਰਨ 'ਤੇ ਟੋਕਨ ਨਾਲ ਹੀ ਉਹੀ ਵਿਊ ਮੁੜ-ਸਿਰਜ਼ੀ ਜਾਂਦੀ ਹੈ।

### ਦੋ-ਸੇਗਮੈਂਟ ਵੈਕਟਰ

`IoPair<A, B>` ਦੋ ਬਫਰਾਂ ਦਾ ਜੋੜਾ ਹੈ, ਫੀਲਡਾਂ ਪਬਲਿਕ ਹਨ, ਇੱਕ ਕਾਲ ਵਿੱਚ ਦੋ ਸੇਗਮੈਂਟ ਪੇਸ਼ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।

- `new` / `into_inner`: ਦੋਵਾਂ ਮਾਲਿਕਾਂ ਨੂੰ ਵਰੈਪ ਕਰਨਾ ਅਤੇ ਵਾਪਸ ਲੈਣਾ।
- `IoVecBuf`: `vec_len` ਹਮੇਸ਼ਾ 2 ਹੈ, `total_len` ਦੋਵਾਂ ਇਨੀਸ਼ੀਅਲਾਈਜ਼ਡ ਲੰਬਾਈਆਂ ਦਾ ਜੋੜ ਹੈ, `into_raw_vec` ਵੱਧ ਤੋਂ ਵੱਧ ਦੋ ਐਂਟਰੀ ਲਿਖਦਾ ਹੈ।
- `IoVecBufMut`: `total_cap` ਦੋਵਾਂ ਕੈਪੈਸਿਟੀ ਦਾ ਜੋੜ ਹੈ, `into_raw_mut_vec` ਵੱਧ ਤੋਂ ਵੱਧ ਦੋ ਲਿਖਣ-ਯੋਗ ਐਂਟਰੀ ਲਿਖਦਾ ਹੈ, `set_vec_len` ਪਹਿਲੇ ਸੇਗਮੈਂਟ ਨੂੰ ਭਰਨ ਤੋਂ ਬਾਅਦ ਦੂਜੇ ਲਈ ਵੰਡਦਾ ਹੈ।

ਪਹਿਲੇ ਬਫਰ ਡਿਕੰਪੋਜ਼ ਕਰਨ ਤੋਂ ਬਾਅਦ ਘਰੋੜਾ ਪਹਿਲਾਂ ਟੋਕਨ ਧਰਦਾ ਹੈ, ਦੂਜੇ ਦੇ ਡਿਕੰਪੋਜ਼ 'ਤੇ ਪੈਨਿਕ ਹੋਣ 'ਤੇ ਘਰੋੜਾ ਪਹਿਲੇ ਨੂੰ ਵਾਪਸ ਕਰਦਾ ਹੈ, ਨਾ ਖੋਹ ਨਾ ਡਬਲ-ਫ੍ਰੀ।

### ਲੋਕਲ ਆਧਿਕਾਰ

`LocalBuf` ਅਤੇ `LocalBufMut` ਸਿਰਫ਼ ਇੱਕ ਕੋਰ ਦੇ ਹੁੰਦੇ ਹਨ, ਰੈਫਰੈਂਸ ਕਾਊਂਟ `Cell<u32>` ਵਿੱਚ ਹੈ, ਟਾਈਪ ਨੇ ਨਾ `Send` ਨਾ `Sync` ਹੋਣ ਦਾ ਨਿਸ਼ਾਨ ਲਾਇਆ ਹੈ।

`LocalBuf` ਦੇ ਤਿੰਨ ਸਟੋਰੇਜ਼ ਤਰੀਕੇ ਹਨ: 23 ਬਾਈਟ (`INLINE_CAP`) ਤੋਂ ਜ਼ਿਆਦਾ ਨਹੀਂ ਹੋਣ ਵਾਲਾ ਲੋਡ ਮੁੱਲ ਦੇ ਅੰਦਰ ਰੱਖਿਆ ਜਾਂਦਾ ਹੈ; ਸਟੈਟਿਕ ਲੋਡ `&'static [u8]` ਭਾੜੇ 'ਤੇ ਲੈਂਦਾ ਹੈ; ਵੱਡੇ ਲੋਡ ਸਾਂਝੇ ਬਲੌਕ ਵਿੱਚ ਭਰੇ ਜਾਂਦੇ ਹਨ। ਸਾਂਝੇ ਬਲੌਕ ਦੇ ਦੋ ਹੈਡ ਹਨ: ਸਾਧਾਰਣ ਬਲੌਕ 16 ਬਾਈਟ `RcShared` ਨੂੰ ਲੋਡ ਨਾਲ ਇੱਕੇ ਅਲੋਕੇਸ਼ਨ ਵਿੱਚ ਰੱਖਦਾ ਹੈ, ਵੱਖਰਾ ਹੈਡ `DetachedShared` ਵੱਖਰੀ ਤਰ੍ਹਾਂ ਅਲੋਕੇਟ ਹੁੰਦਾ ਹੈ, ਇੱਕ ਸਹੀ ਆਕਾਰ ਦੇ ਨੇਕਿਟ ਬਲੌਕ ਵੱਲ ਇਸ਼ਾਰਾ ਕਰਦਾ ਹੈ। ਸਿਰਫ਼ `LocalBuf` ਹੀ `Clone` ਅਦਾ ਕਰਦਾ ਹੈ: ਇਨਲਾਈਨ ਲੋਡ ਬਾਈਟ-ਦਰ-ਬਾਈਟ ਕਾਪੀ ਹੁੰਦਾ ਹੈ, ਸਟੈਟਿਕ ਲੋਡ ਸਾਂਝਾ ਰਹਿੰਦਾ ਹੈ, ਸਾਂਝੇ ਬਲੌਕ ਦਾ ਰਿਫਰੈਂਸ ਕਾਊਂਟ ਇੱਕ ਵਧਦਾ ਹੈ।

- `new` / `from_static`: ਖਾਲੀ ਮੁੱਲ 'ਤੇ ਕੋਈ ਅਲਾਕੇਸ਼ਨ ਨਹੀਂ, ਸਟੈਟਿਕ ਪੇਅਲੋਡ ਦੀ ਕੋਈ ਕਾਪੀ ਨਹੀਂ।
- `copy_from_slice`: ਲੋਡ ਨੂੰ ਇਨਲਾਈਨ ਮੁੱਲ ਜਾਂ ਸਾਧਾਰਣ ਸਾਂਝੇ ਬਲੌਕ ਵਿੱਚ ਕਾਪੀ ਕਰਨਾ।
- `from_vec`: `INLINE_CAP` ਤੋਂ ਘੱਟ ਲੋਡ ਇਨਲਾਈਨ ਕਾਪੀ ਹੁੰਦਾ ਹੈ; ਵੱਡੇ ਲੋਡ ਸਿੱਧੇ `Vec` ਦੀ ਭੀਮ ਅਲੋਕੇਸ਼ਨ ਸੰਭਾਲ ਲੈਂਦੇ ਹਨ, ਨਾ ਕਾਪੀ ਨਾ ਰੀਅਲੋਕੇਸ਼ਨ; ਖਾਲੀ ਵੈਕਟਰ ਸਾਧਾਰਣ ਕਾਪੀ ਵਜੋਂ ਸੰਭਾਲਿਆ ਜਾਂਦਾ ਹੈ ਅਤੇ ਆਪ ਆਪਣਾ ਆਪ ਰਿਲੀਜ਼ ਕਰ ਦਿੰਦਾ ਹੈ।
- `len` / `is_empty` / `as_slice`: ਦਿਖਾਈ ਦੇਣ ਵਾਲੇ ਬਾਇਟ।
- `slice`: ਇਨਲਾਈਨ ਪੇਅਲੋਡ ਨੂੰ ਨਵੇਂ ਇਨਲਾਈਨ ਮੁੱਲ ਵਿੱਚ ਕਾਪੀ ਕਰਦਾ ਹੈ; ਸਟੈਟਿਕ ਅਤੇ ਸ਼ੇਅਰਡ ਬਲਾਕ ਜ਼ੀਰੋ-ਕਾਪੀ ਸਾਂਝੇ, ਸ਼ੇਅਰਡ ਬਲਾਕ ਪਹਿਲਾਂ ਡਿਲਾਈਟ ਕਰਦਾ ਹੈ ਅਤੇ ਫਿਰ ਪਾਇੰਟਰ ਅੱਗੇ ਕਰਦਾ ਹੈ।
- `split_to` / `split_off`: ਨਿਰਧਾਰਤ ਸਥਾਨ 'ਤੇ ਦਿਖਾਈ ਦੇਣ ਵਾਲੇ ਬਾਇਟ ਦੋ ਹਿੱਸਿਆਂ ਵਿੱਚ ਵੰਡਦਾ ਹੈ, ਸ਼ੇਅਰਡ ਬਲਾਕ ਸਿਰਫ਼ ਰੈਫਰੈਂਸ ਡਿਲਾਈਟ ਕਰਦਾ ਹੈ ਅਤੇ ਪਾਇੰਟਰ ਫਿਲਾਂ ਕਰਦਾ ਹੈ, ਇਨਲਾਈਨ ਪੇਅਲੋਡ ਜਗ੍ਹਾ 'ਤੇ ਕਾਪੀ ਹੁੰਦਾ ਹੈ।
- `try_into_mut`: ਸਿਰਫ਼ ਉਸ ਵੇਲੇ ਸਫਲ ਹੈ ਜਦੋਂ ਲੋਡ ਸਾਧਾਰਣ ਸਾਂਝੇ ਬਲੌਕ ਜਾਂ ਵੱਖਰਾ ਹੈਡ ਬਲੌਕ ਹੋਵੇ ਅਤੇ `ref_cnt == 1` ਹੋਵੇ; ਇਨਲਾਈਨ, ਸਟੈਟਿਕ, ਹੋਰ ਮਾਲਕ ਵਾਲੇ, ਅਤੇ ਚੁੰਨੇ ਵਾਲੇ ਬਲੌਕ ਸਾਰੇ ਜਿਵੇਂ ਦੇ ਟੇਵੇਂ ਮੁੜ ਪ੍ਰਤੀਦਿੱਤੇ ਜਾਂਦੇ ਹਨ। ਵੱਖਰਾ ਹੈਡ ਬਲੌਕ ਹੈਡ ਤੋਂ ਵੀ ਵੱਖ ਹੋ ਜਾਂਦਾ ਹੈ, ਅਸਲ ਬੇਸ ਪੁੰਜ ਅਤੇ ਕੈਪੈਸਿਟੀ ਨਾਲ ਹੈਡ-ਰਹਿਤ ਲਿਖਣਯੋਗ ਬਫਰ ਵਜੋਂ ਬਹਾਲ ਹੁੰਦਾ ਹੈ। ਸਫਲਤਾ ਉਪਰ `len > 0` ਹੋਣ 'ਤੇ `ptr` ਤੋਂ ਬਲੌਕ ਦੇ ਸਿਰੇ ਤੱਕ ਸਭ ਕੁਝ ਲਿਖਣਯੋਗ ਹੁੰਦਾ ਹੈ, `len == 0` ਉੱਤੇ ਸਿੱਧਾ ਪ੍ਰੈਫਿਕਸ ਰਿਕਲਿੰਮ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।

`LocalBuf` ਦਾ `IoBuf::into_raw` ਗੈਰ-ਖਾਲੀ ਇਨਲਾਈਨ ਪੇਅਲੋਡ ਨੂੰ ਪਹਿਲਾਂ ਸ਼ੇਅਰਡ ਬਲਾਕ ਵਿੱਚ ਉੱਚਾ ਕਰਦਾ ਹੈ, ਟੋਕਨ ਫਿਲਾਂ ਕਰਨਾ ਕਰਨਲ ਨੂੰ ਸੌਪਿਆ ਐਡ੍ਰਸ ਨੂੰ ਅਸਥਿਰ ਨਹੀਂ ਕਰਦਾ; ਖਾਲੀ ਇਨਲਾਈਨ ਜ਼ੀਰੋ-ਲੰਬਾਈ ਖੁੱਲ੍ਹਾ ਐਡ੍ਰਸ ਵਾਪਸ ਕਰਦਾ ਹੈ। ਟੋਕਨ `LocalRaw` ਮੂਲ ਮੁੱਲ ਪੂਰਾ ਧਰਦਾ ਹੈ, `from_raw` ਸਿੱਧਾ ਵਾਪਸ ਲੈਂਦਾ ਹੈ।

`LocalBufMut` ਵਿੱਚ ਇਨਲਾਈਨ ਰਾਹ ਨਹੀਂ ਹੈ, ਅਤੇ `Clone` ਵੀ ਅਦਾ ਨਹੀਂ ਕਰਦਾ: `with_cap` ਜਦੋਂ `cap > 0` ਹੋਵੇ ਤਾਂ ਬਿਲਕੁਲ `cap` ਬਾਈਟਾਂ ਦਾ ਹੈਡ-ਰਹਿਤ ਨੇਕਿਟ ਬਲੌਕ ਅਲੋਕੇਟ ਕਰਦਾ ਹੈ, ਕੋਈ ਹੈਡ ਨਹੀਂ ਜੋੜਦਾ, ਇਸ ਲਈ 4 KiB ਫ਼ਰਮੈਂਦ ਠੀਕ-ਠੀਕ ਅਲੋਕੇਟਰ ਦੀ 4 KiB ਆਕਾਰ ਸ਼੍ਰੇਣੀ 'ਤੇ ਮੇਲ ਖਾਂਦਾ ਹੈ; `cap == 0` ਨੂੰ `new` ਵਰਗਾ ਅਲੋਕੇਸ਼ਨ ਨਹੀਂ ਕਰਦਾ। ਸਿੰਗਲਤਾ ਦੇਸਟ੍ਰੈਕਟਰ ਨੇਕਿਟ ਬਲੌਕ ਸਿੱਧਾ ਛਡ ਦਿੰਦਾ ਹੈ।

- `len` / `cap` / `is_empty` / `remaining_mut`: ਦਿਖਾਈ ਦੇਣ ਵਾਲੀ ਲੰਬਾਈ, ਕੈਪੈਸਿਟੀ, ਖਾਲੀ-ਨਹੀਂ ਅਤੇ ਬਾਕੀ ਲਿਖਣ-ਯੋਗ।
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: ਦਿਖਾਈ ਦੇਣ ਵਾਲੇ ਬਾਇਟ ਦਾ ਪੜ੍ਹਨ/ਲਿਖਣ ਅਤੇ ਲੰਬਾਈ ਤਜੋਰ, `set_len` `unsafe` ਹੈ।
- `clear`: ਸਾਰੇ ਬਾਈਟ ਲੁਕਾਉਂਦਾ ਹੈ, ਅਤੇ ਜਦੋਂ ਇਹ ਏਕਾਦਮੀ ਮਾਲਕ ਹੋਵੇ ਤਾਂ ਬਲੌਕ ਦੇ ਸਿਰੇ 'ਤੇ ਖਾਲੀ ਹੋਇਆ ਪ੍ਰੈਫਿਕਸ ਕੈਪੈਸਿਟੀ ਵਿੱਚ ਵਾਪਸ ਗਿਣਦਾ ਹੈ; ਵੱਖਰਾ ਹੈਡ ਬਲੌਕ ਹੈਡ ਤੋਂ ਵੀ ਵੱਖ ਹੋ ਜਾਂਦਾ ਹੈ, ਹੈਡ-ਰਹਿਤ ਅਵਸਥਾ ਵਿੱਚ ਬਹਾਲ ਹੁੰਦਾ ਹੈ।
- `reserve`: ਬਾਕੀ ਕੈਪੈਸਿਟੀ ਕਾਫ਼ੀ ਹੋਣ 'ਤੇ ਅਲੋਕੇਸ਼ਨ ਨਹੀਂ ਕੀਤੀ ਜਾਂਦੀ; ਇਹ ਏਕਾਦਮੀ ਮਾਲਕ ਹੈ ਅਤੇ ਪੂਰਾ ਬਲੌਕ ਕਾਫ਼ੀ ਹੋਣ 'ਤੇ ਪ੍ਰੈਫਿਕਸ ਨੂੰ ਬਲੌਕ ਦੇ ਸਿਰੇ 'ਤੇ ਵਾਪਸ ਲਿਆਂਦਾ ਜਾਂਦਾ ਹੈ ਅਤੇ ਪ੍ਰੈਫਿਕਸ ਰਿਕਲਿੰਮ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਨਹੀਂ ਤਾਂ ਨਵਾਂ ਨੇਕਿਟ ਬਲੌਕ ਅਲੋਕੇਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਕੈਪੈਸਿਟੀ `len + additional`, `GROW_MIN` (64) ਅਤੇ ਪੁਰਾਣੀ ਕੈਪੈਸਿਟੀ ਦੇ ਦੁੱਗਣੇ ਤਿੰਨਾਂ ਵਿੱਚੋਂ ਸਭ ਤੋਂ ਵੱਡੀ ਹੁੰਦੀ ਹੈ, ਫਿਰ ਪ੍ਰੈਫਿਕਸ ਕਾਪੀ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- `put_slice` / `put_u8`: ਪਹਿਲਾਂ ਥਾਂ ਯਕੀਨੀ ਕਰਕੇ ਫਿਰ ਜੋੜਦਾ ਹੈ।
- `split_to_frozen` / `freeze`: ਪਹਿਲੇ `at` ਬਾਈਟਾਂ ਜਾਂ ਪੂਰਾ ਖੰਡ ਰਿਡ-ਆਨਲੀ `LocalBuf` ਵਿੱਚ ਜੰਗੀਤ ਕਰਦਾ ਹੈ, ਮੁੱਟਯੋਗ ਮੁੱਲ ਨਾਲ ਉਹੀ ਬਲੌਕ ਸਾਂਝਾ ਕਰਦਾ ਹੈ ਅਤੇ ਰੰਗ ਢਾਂਕ ਨਹੀਂ ਲੱਗਦੇ; ਹੈਡ-ਰਹਿਤ ਬਲੌਕ ਦੀ ਪਹਿਲੀ ਸਾਂਝ ਵਿੱਚ ਵੱਖਰਾ ਹੈਡ ਜੋੜਿਆ ਜਾਂਦਾ ਹੈ, `freeze` ਜਿਨ੍ਹਾਂ ਲੋਡ `INLINE_CAP` ਤੋਂ ਘੱਟ ਹਨ ਉਹਨਾਂ ਨੂੰ ਇਨਲਾਈਨ ਕਾਪੀ ਕਰਕੇ ਨੇਕਿਟ ਬਲੌਕ ਛਡ ਦਿੰਦਾ ਹੈ।

`LocalMutRaw` ਕਰਨਲ ਨੂੰ ਸੌਪਿਆ ਟੋਕਨ ਹੈ; `LocalBufMut` ਦਾ `into_raw` ਇਸਦਾ ਦਿਖਾਈ ਦੇਣ ਵਾਲਾ ਪ੍ਰੀਫਿਕਸ ਦਿੰਦਾ ਹੈ, `into_raw_mut` ਪੂਰੀ ਕੈਪੈਸਿਟੀ ਦਿੰਦਾ ਹੈ।

### ਪੇਜ ਬਲਾਕ ਪੂਲ

`SizeClass` ਪੰਜ ਟਿਐਰ ਬਲਾਕ-ਆਕਾਰ ਹਨ, `CLASS_CNT` 5 ਹੈ।

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` ਕ੍ਰਮਵਾਰ 1, 2, 4, 16 ਅਤੇ 64 KB।
- `block_per_arena`: ਪਹਿਲੇ ਤਿੰਨ ਟਿਐਰਾਂ 'ਤੇ ਪ੍ਰਤੀ ਪੇਜ ਬਲਾਕ ਆਰੇਨਾ 64 ਬਲਾਕ, `K16` ਲਈ 32 ਬਲਾਕ, `K64` ਲਈ 16 ਬਲਾਕ।
- `arena_byte_len`: ਬਲਾਕ-ਆਕਾਰ × ਬਲਾਕ-ਸੰਖਿਆ, ਹਮੇਸ਼ਾ 4KB ਦਾ ਪੂਰਾ ਗੁਣਜ।
- `for_size`: ਉਹ ਘੱਟੋ-ਘੱਟ ਟਿਐਰ ਜੋ ਉਸ ਆਕਾਰ ਨੂੰ ਸਮਾਵੇ, ਜ਼ੀਰੋ ਜਾਂ 64 KB ਤੋਂ ਵੱਧ ਲਈ `None` ਵਾਪਸ ਕਰਦਾ ਹੈ।

`PoolCfg` ਰਿਕਲੇਮੇਸ਼ਨ ਨੀਤੀ ਦਾ ਵੇਰਵਾ ਦਿੰਦਾ ਹੈ, `new` ਡਿਫੌਲਟ 'ਤੇ ਪੇਜ ਬਲਾਕ ਆਰੇਨਾ ਰਾਖ ਨਹੀਂ ਰੱਖਦਾ, ਦੋ ਲਗਾਤਾਰ ਆਈਡਲ ਟਿੱਕ ਤੋਂ ਬਾਅਦ ਰਿਕਲੇਮ ਕਰਦਾ ਹੈ।

- `with_min_keep_arena` / `min_keep_arena`: ਹਰ ਟਿਐਰ 'ਤੇ ਆਈਡਲ ਹੋਣ 'ਤੇ ਘੱਟੋ-ਘੱਟ ਰਾਖ ਪੇਜ ਬਲਾਕ ਆਰੇਨਾ ਸੰਖਿਆ।
- `with_idle_tick_min` / `idle_tick_min`: ਕਿੰਨੇ ਲਗਾਤਾਰ ਆਈਡਲ ਟਿੱਕ ਤੋਂ ਬਾਅਦ ਰਿਕਲੇਮ ਕਰਨ ਦੀ ਆਗਿਆ।

`BufPool` ਇੱਕ ਨਿਊਕਲੁਸ ਅੰਦਰ ਪੰਜ ਪੱਧਰਾਂ ਦੇ ਪੇਜ ਬਲੌਕ ਖੇਤਰ ਰੱਖਦਾ ਹੈ, ਹਰ ਪੇਜ ਬਲੌਕ ਖੇਤਰ ਸਿੱਧਾ ਕਿਨਲ ਤੋਂ ਮੈਪ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਬਲੌਕ ਅਵਸਥਾ `u64` ਬਿਟਮੈਪ ਵਿੱਚ ਦਬਾਈ ਜਾਂਦੀ ਹੈ: ਪਹਿਲੇ 64 ਪੇਜ ਬਲੌਕ ਖੇਤਰਾਂ ਦੇ ਉਪਲਬਧ ਬਿਟ ਬਕੇਟ 'ਤੇ ਇਨਲਾਈਨ ਹੁੰਦੇ ਹਨ, ਵੱਧ ਵਾਲੇ ਸਹਾਇਕ ਬਿਟਮੈਪ ਵਿੱਚ ਜਾਂਦੇ ਹਨ। ਅਲੋਕੇਸ਼ਨ ਅਤੇ ਮੁੜ-ਦੇਣ ਇਨਲਾਈਨ ਗਰਮ ਰਾਹ ਹਨ; ਮੁੜ-ਦਿੱਤੇ ਜਾਣ 'ਤੇ ਸਿਰਫ਼ ਉਦੋਂ ਹੀ ਉਪਲਬਧ ਬਿਟ ਲਿਖਿਆ ਜਾਂਦਾ ਹੈ ਜਦੋਂ ਪੇਜ ਬਲੌਕ ਖੇਤਰ ਭਰਪੂਰ ਤੋਂ ਖਾਲੀ ਬਲੌਕ ਵਾਲੀ ਸਥਿਤੀ ਵਿੱਚ ਬਦਲਦਾ ਹੈ, ਬਾਕੀ ਹਾਲਾਤਾਂ ਵਿੱਚ ਬਿਟਮੈਪ ਨਾਲ ਕੋਈ ਸੰਪਰਕ ਨਹੀਂ। ਬਕੇਟ ਅਵਸਥਾ `UnsafeCell` ਵਿੱਚ ਰੱਖੀ ਜਾਂਦੀ ਹੈ, ਹਰ ਓਪਰੇਸ਼ਨ ਸਿਰਫ਼ ਉਹੀ ਕਾਲ ਅੰਦਰ ਇੱਕ ਵਾਰੀ ਅਜ਼ਾਦ ਅਭਿਆਨ ਲੈਂਦੀ ਹੈ ਅਤੇ ਤੁਰੰਤ ਖਤਮ ਕਰ ਦਿੰਦੀ ਹੈ, ਨਾ ਅਭਿਆਨ ਟਕਰਾਅ ਹੁੰਦਾ ਹੈ, ਨਾ `RefCell` ਦੀ ਰਨ-ਟਾਈਮ ਜਾਂਚ ਦਿੱਤੀ ਜਾਂਦੀ ਹੈ; `handle_cnt` ਢਾਂਚੇ ਦੇ ਪਹਿਲੇ ਖੇਤਰ 'ਤੇ ਰੱਖਿਆ ਜਾਂਦਾ ਹੈ, `Rc` ਗਿਣਤੀ ਅਤੇ ਪਹਿਲੀ ਬਕੇਟ ਦੇ ਗਰਮ ਖੇਤਰ ਨਾਲ ਪਹਿਲੀ ਕੈਸ਼ ਪੰਕਤੀ ਸਾਂਝੀ ਕਰਦਾ ਹੈ, ਮੁੜ-ਦਿੱਤੇ ਜਾਣ ਦਾ ਰਾਹ ਸਭ ਤੋਂ ਪਹਿਲਾਂ ਇਹ ਪੜ੍ਹਦਾ ਹੈ, ਫਿਰ ਫੈਸਲਾ ਕਰਦਾ ਹੈ ਕਿ ਖਾਲੀ ਅਵਸਥਾ ਨਾਲ ਸੰਪਰਕ ਕਰਨਾ ਹੈ ਜਾਂ ਨਹੀਂ।

- `new` / `with_cfg` / `cfg`: ਪੂਲ ਬਣਾਉਣ ਅਤੇ ਨੀਤੀ ਪੜ੍ਹਨ ਜਾਂ ਸੈੱਟ ਕਰਨਾ।
- `alloc` / `alloc_for`: ਨਿਰਧਾਰਤ ਟਿਐਰ ਜਾਂ ਘੱਟੋ-ਘੱਟ ਸਮਾਵਣ ਆਕਾਰ ਦਾ ਬਲਾਕ ਬੋਰੋ ਕਰਨਾ, ਦੂਜਾ ਜ਼ੀਰੋ ਅਤੇ ਵੱਡੇ ਆਕਾਰ ਲਈ `None` ਵਾਪਸ ਕਰਦਾ ਹੈ।
- `trim_idle_rss`: ਮੋਨੋਟੋਨਿਕ ਨੈਨੋ-ਸੈਕੰਡ ਰਿਡਿੰਗ ਲੈਂਦਾ ਹੈ, ਪੂਰਨ ਅੰਕ ਏਕਸਪੋਨੈਂਸ਼ੀਅਲ ਵੇਟਡ ਮੂਵਿੰਗ ਔਵਰੇਜ ਨਾਲ ਹਾਈ-ਵਾਟਰਮਾਰਕ ਦਾ ਅੰਦਾਜ਼ਾ ਲਾਉਂਦਾ ਹੈ, ਆਈਡਲ ਪੇਜ ਬਲਾਕ ਆਰੇਨਾ ਯੂਨਮੈਪ ਕਰਦਾ ਜਾਂ ਰਿਜ਼ਿਡੈਂਟ ਪੇਜਸ ਜਗ੍ਹਾ-ਵੱਲੋਂ ਫੇਕ ਦਿੰਦਾ ਹੈ, ਰਿਕਲੇਮ ਕੀਤੀ ਸੰਖਿਆ ਵਾਪਸ ਕਰਦਾ ਹੈ।
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: ਐਕਟਿਵ ਬਲਾਕ, ਮੈਪਡ ਪੇਜ ਬਲਾਕ ਆਰੇਨਾ ਅਤੇ ਮੈਪਡ ਬਾਇਟ ਸੰਖਿਆ।
- ਕਲੋਨ ਸਿਰਫ਼ ਹੈਂਡਲ ਕਾਊਂਟ ਵਧਾਉਂਦਾ ਹੈ; ਅੰਤਿਮ ਹੈਂਡਲ ਛੱਡਣ 'ਤੇ, ਪੂਰੀ ਤਰ੍ਹਾਂ ਆਈਡਲ ਆਰੇਨਾ ਤੁਰੰਤ ਯੂਨਮੈਪ ਹੁੰਦੀਆਂ ਹਨ, ਜਵਾਨ ਆਰੇਨਾ ਅੰਤਿਮ ਬਲਾਕ ਵਾਪਸ ਹੋਣ 'ਤੇ ਆਪ-ਆਪਣੀ ਰਿਲੀਜ਼ ਹੁੰਦੀ ਹੈ।
- `ReclaimHook` ਲਾਗੂ ਕਰਦਾ ਹੈ, `on_reclaim` `trim_idle_rss` ਵੱਲ ਫਾਰਵਰਡ ਕਰਦਾ ਹੈ।

`PooledBuf` ਬੋਰੋ ਕੀਤਾ ਹੋਇਆ ਲਿਖਣ-ਯੋਗ ਬਲਾਕ ਹੈ, ਡ੍ਰੌਪ, ਫ੍ਰੀਜ਼ ਜਾਂ ਟੋਕਨ ਰਿਲੀਜ਼ ਸਾਰੇ ਬਲਾਕ ਨੂੰ ਪੇਜ ਬਲਾਕ ਆਰੇਨਾ ਵਿੱਚ ਵਾਪਸ ਕਰਦੇ ਹਨ।

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: ਦਿਖਾਈ ਦੇਣ ਵਾਲੀ ਲੰਬਾਈ, ਬਲਾਕ ਆਕਾਰ, ਟਿਐਰ ਅਤੇ ਲੰਬਾਈ ਤਜੋਰ।
- `as_slice` / `as_mut_slice` / `set_len`: ਦਿਖਾਈ ਦੇਣ ਵਾਲੇ ਬਾਇਟ ਅਤੇ `unsafe` ਲੰਬਾਈ ਤਜੋਰ।
- `freeze`: ਦਿਖਾਈ ਦੇਣ ਵਾਲੇ ਬਾਇਟ ਨੂੰ `LocalBuf` ਵਿੱਚ ਫ੍ਰੀਜ਼ ਕਰਦਾ ਹੈ, ਹੇਡਰ ਕਸਟਮ ਰਿਲੀਜ਼ ਕਾਲਬੈਕ ਵਾਲੇ ਬਲਾਕ-ਹੇਡਰ ਨਾਲ ਬਦਲਿਆ ਜਾਂਦਾ ਹੈ; ਯਾਤਰਾ ਪੂਲ ਹੈਂਡਲ ਛੱਡੇ ਜਾਣ 'ਤੇ ਵੀ, ਅੰਤਿਮ ਵਿਊ ਡ੍ਰੌਪ ਹੋਣ 'ਤੇ ਬਲਾਕ ਸਹੀ ਪੇਜ ਬਲਾਕ ਆਰੇਨਾ ਵਿੱਚ ਵਾਪਸ ਜਾਂਦਾ ਹੈ, ਖਾਲੀ ਮੁੱਲ ਸਿੱਧਾ ਵਾਪਸ ਜਾਂਦਾ ਹੈ।
- `IoBuf`, `IoBufMut` ਅਤੇ `SetLen` ਲਾਗੂ ਕਰਦੀ ਹੈ; ਟੋਕਨ `PooledRaw` ਪੂਰਾ ਬਲਾਕ ਧਰਦਾ ਹੈ।

### ਕੰਬੀਨੇਟਰ

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ਅਤੇ `WriteAtRentExt` ਸਾਰੇ ਅਨੁਕੂਲ ਸਟ੍ਰੀਮਾਂ ਲਈ ਆਪਣੇ-ਆਪ ਲਾਗੂ ਹੁੰਦੇ ਹਨ, ਨੇਟਿਵ `impl Future` ਵਾਪਸ ਕਰਦੇ ਹਨ, ਬਾਕਸਿੰਗ ਨਹੀਂ।

- `read_exact`: `0..buf_cap()` ਪੂਰਾ ਭਰਨਾ; ਪਹਿਲੇ ਗੇਰੇ 'ਚ ਬਫਰ ਸਿੱਧਾ ਧਾਰਾ ਨੂੰ ਦਿੱਤਾ ਜਾਂਦਾ ਹੈ, `Slice` ਨਹੀਂ ਢਾਂਡਿਆ ਜਾਂਦਾ, ਭਰਨ ਨਾਲੀਂ ਵਾਪਸੀ ਹੁੰਦੀ ਹੈ, ਸਿਰਫ਼ ਆੰਸ਼ਿਕ ਪੜ੍ਹੀ ਜਾਂ `Interrupted` ਹੋਣ 'ਤੇ ਜ਼ਰੀਆ ਚੱਕਰ ਵਿੱਚ ਜਾਂਦਾ ਹੈ; ਕੈਪੈਸਿਟੀ ਜ਼ੀਰੋ ਹੋਣ 'ਤੇ ਸਿੱਧਾ ਸਫਲ, `u32::MAX` ਤੋਂ ਵੱਧ ਧਰਨੇ ਤੋਂ ਪਹਿਲਾਂ ਖਾਰਾਜ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਸਰੋਤ ਈਊਰੀ ਖਤਮ ਹੋਣ 'ਤੇ `UnexpectedEof` ਰਿਪੋਰਟ, ਧਾਰਾ ਬਫਰ ਛੋਟਾ ਕਰ ਦੇਣ 'ਤੇ `InvalidData`।
- `write_all`: ਪੂਰਾ ਸ਼ੁਰੂ ਕੀਤਾ ਹੋਇਆ ਪ੍ਰੈਫਿਕਸ ਲਿਖਣਾ; ਪਹਿਲਾ ਗੇਰਾ ਵੀ ਬਫਰ ਸਿੱਧਾ ਧਰਦਾ ਹੈ, ਇੱਕ ਵਾਰ ਪੂਰਾ ਲਿਖਿਆ ਜਾਣ 'ਤੇ ਵਾਪਸੀ; ਲੈਣ ਵਾਲਾ ਇੱਕ ਬਾਈਟ ਵੀ ਨਾ ਲਵੇ ਤਾਂ `WriteZero`।
- `write_vec_all`: `total_len` ਅਨੁਸਾਰ ਪੂਰਾ ਵੈਕਟਰ ਲਿਖਦਾ ਹੈ, ਆੰਸ਼ਕ ਲਿਖਣ ਤੋਂ ਬਾਅਦ ਅੰਦਰੂਨੀ ਕਰਸਰ ਘੱਲੇ ਬਾਇਟ ਲੁਕਾਉਂਦਾ ਹੈ, ਅਗਲੀ ਗੇੜੀ ਸਹੀ ਸਥਾਨ ਤੋਂ ਜਾਰੀ ਰਹਿੰਦੀ ਹੈ।
- `read_exact_at`: `&self` ਨਾਲ `off` ਤੋਂ ਲਗਾਤਾਰ ਲੋਕੇਟਡ ਰਿਡ, ਓਫ਼ਸੈਟ ਪ੍ਰਗਤੀ ਨਾਲ ਅੱਗੇ ਛੁੱਟਦਾ ਹੈ; ਓਫ਼ਸੈਟ ਜੋੜ `u64` ਤੋਂ ਬਾਹਰ ਜਾਂਦਾ ਹੈ ਤਾਂ `BufError::OffsetOverflow`।
- `write_all_at`: `&mut self` ਨਾਲ ਇਕਹਿਰੀ ਲੋਕੇਟਡ ਰਾਈਟ, ਉਹੇ ਹੈਂਡਲ 'ਤੇ ਲਿਖਣ ਦੇ ਮਿਲਦੇ-ਜੁਲਦੇ ਹੋਣ ਤੋਂ ਬਚਾਉਂਦਾ ਹੈ।

ਹਰ ਮੈਥੋਡ ਏਰਰ ਹੋਣ 'ਤੇ ਬਫਰ ਨੂੰ ਏਰਰ ਨਾਲ ਮਿਲ ਕੇ ਵਾਪਸ ਕਰਦਾ ਹੈ।

### ਮੈਨੇਜਡ ਕਾਪੀ

`copy_managed` ਅਤੇ `copy_managed_pooled` ਮੈਨੇਜਡ ਰੀਡਰ ਦੀ ਹਰ ਬੋਰੋ ਕੀਤੀ ਵਿੰਡੋ ਨੂੰ ਸਿੰਕ ਵਿੱਚ ਲਿਖਦੇ ਹਨ, ਵਿੰਡੋ ਪਹਿਲਾਂ ਸਟੇਜਿੰਗ ਵਿੱਚ ਕਾਪੀ ਹੁੰਦੀ ਹੈ, ਫਿਰ `consume` ਰਿਟਾਇਰ ਕਰਦਾ ਹੈ, ਅਤੇ ਫਿਰ ਸਿੰਕ ਪੇਸ਼ ਹੁੰਦੀ ਹੈ, ਇਸ ਲਈ ਲਿਖਣ ਰੀਡਰ ਦੇ ਰਿੰਗ ਬਫਰ ਨੂੰ ਨਹੀਂ ਬੋਰੋ ਕਰਦੀ।

- `copy_managed`: ਪਹਿਲੇ ਗੇਰੇ 'ਚ 64 KB ਦਾ ਨਿਰਧਿਸ਼ਤ ਹੈਡ-ਰਹਿਤ `LocalBufMut` ਸੰਭਾਲ ਲਈ ਅਲੋਕੇਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਬਾਅਦ ਵਿੱਚ ਹਰ ਗੇਰੇ 'ਚ `clear` ਤੋਂ ਬਾਅਦ `put_slice`।
- `copy_managed_pooled`: ਪਹਿਲੀ ਗੇੜੀ ਵਿੰਡੋ ਆਕਾਰ ਅਨੁਸਾਰ ਪੂਲ ਤੋਂ ਘੱਟੋ-ਘੱਟ ਸਮਾਵਣ ਬਲਾਕ ਲੈਂਦੀ ਹੈ, ਵਿੰਡੋ ਵੱਡੀ ਹੋਣ 'ਤੇ ਵੱਧ ਤੋਂ ਵੱਧ `K64` ਤੱਕ ਵਧਦੀ ਹੈ, ਸਾਰੇ ਟਿਐਰਾਂ ਤੋਂ ਬਾਹਰ ਜਾਣ 'ਤੇ `InvalidInput`; ਸਟੇਜਿੰਗ ਬਲਾਕ ਪੂਲ ਤੋਂ ਹੈ, ਫੇਲ੍ਹ ਜਾਂ ਕੈਂਸਲ 'ਤੇ ਸਿੱਧਾ ਵਾਪਸ ਜਾਂਦਾ ਹੈ।
- ਦੋਵੇਂ ਸਿੰਕ ਦੁਆਰਾ ਘੱਲੇ ਕੁੱਲ ਬਾਇਟ ਵਾਪਸ ਕਰਦੇ ਹਨ, ਗਿਣਤੀ `u64` ਤੋਂ ਬਾਹਰ ਜਾਣ 'ਤੇ `InvalidData`।

ਦੋਵਾਂ ਵਿੱਚ ਫਰਕ ਸਿਰਫ਼ ਸਟੇਜਿੰਗ ਸਰੋਤ 'ਚ ਹੈ: ਪਹਿਲਾ ਆਪਣਾ ਹਿੱਪ ਬਲਾਕ ਬਣਾਉਂਦਾ ਹੈ, ਦੂਜਾ ਪੂਲ ਬਲਾਕ ਦੁਬਾਰਾ ਵਰਤਦਾ ਹੈ।

### ਵਿਕਲਪਿਕ ਬਾਈਟ ਹੈਂਡਲ

ਵਿਕਲਪਿਕ `bytes` ਡਿਪੈਂਡੈਂਸੀ ਚਾਲੂ ਹੋਣ 'ਤੇ, `ByteBuf` ਅਸਵਰਤਾ ਯੋਗ `Bytes` ਨੂੰ ਵਰੈਪ ਕਰਦਾ ਹੈ, `ByteBufMut` `BytesMut` ਨੂੰ ਵਰੈਪ ਕਰਦਾ ਹੈ, ਦੋਵੇਂ `#[repr(transparent)]` ਹਨ।

- `ByteBuf`: `new`, `into_inner`, `as_inner`, ਅਤੇ `Bytes` ਨਾਲ ਦੋ-ਤਰਫ਼ਾ ਕਨਵਰਜ਼ਨ; `IoBuf` ਲਾਗੂ ਕਰਦਾ ਹੈ, ਟੋਕਨ `Bytes` ਹੀ ਹੈ।
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` ਅਤੇ `SetLen` ਲਾਗੂ ਕਰਦਾ ਹੈ, ਲਿਖਣ-ਯੋਗ ਐਡ੍ਰਸ ਪੂਰੀ ਕੈਪੈਸਿਟੀ 'ਤੇ ਫੈਲਦਾ ਹੈ।

### ਏਰਰ

`BufError` ਦੇ ਤਿੰਨ ਵੇਰੀਐਂਟ ਹਨ: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ਅਤੇ `OffsetOverflow { off, delta }`, `io::Error` ਵਿੱਚ ਕਨਵਰਟ ਕਰਨ 'ਤੇ ਸਾਰੇ `InvalidInput` 'ਤੇ ਮੈਪ ਹੁੰਦੇ ਹਨ।
