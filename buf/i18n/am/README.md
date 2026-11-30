[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

የhio መስመረ ጊዜ ባፈር መሠረታዊ ደረጃ፣ ለአንድ-ኒውክሊየስ ኤቨንት ለውጥ ሳይክል የማመጣጠን ክምችት፣ ትክክል ቅርጽ፣ ያልሆነ አቶሚክ የቦቅ ባለቀበላ፣ ገጽ-ማመጣጠን ገጽ-ቁጥብ ፖል፣ እና ያለ-ጥቅል የማንበብ/የጽሕ ስብሰባ ይሰጣል።

የተፈጸመ-አይነት የማንበብ/የጽሕ ይዞ በኪኔል ባፈርን የያዘበት ጊዜ፣ የተጠቃሚ ደረጃ የፍላጅ ጠቋሚ ላይ አይቆይም፤ ይዞ ሲመለስ ባፈሩ በትክክሉ ተመላሽ ይሰጣል። `hio_buf` እነዚህን ሁኔታዎች ወደ አይነት ይጣበቃል፤ አድራሻ በጊዜኛ ውስጥ ዋጋ፣ ባለቀበላ ሙሉ በሙሉ ሲወጣ እንደገና ይገነባል፣ መከላከል ወይም መለገስ ምንም ክፍያ አይፈጥርም።

## ዋና ለሳሪያዎች

- ማስተዋወቅ ምንም አገናዝብ (alias) አይጠቀስም፤ ቶከን ሙሉ ቁጥብ ባለቀበላ ይይዛል፣ ኪኔል እያጠቀመበት ጊዜ ማንኛውም የተዘጋ ጠቋሚ ላይ አይቆይም።
- አድራሻ ዋጋ፤ የተካፈለ ክምችት ለኪኔል ከመስጠት በፊት ወደ የጋራ ቁጥብ ይቀጥላል፣ ቶከን ሲያቀየር ጠቋሚው ወደ ማንኛውም አይገባም።
- ትክክል ቅርጽ፤ ውጥ-ጊዜ በ `u32` ይቀመጣል፣ ድጋፍ ያለው ክፍጣት እንደገና አይከፍልም።
- ያልሆነ አቶሚክ ሲጋጭ፤ በአንድ ኒውክሊየስ ውስጥ ቀላል ቁጥር ይጠቀማል፣ አቶሚክ መመሪያዎችን ይቆጥባል።
- ፖል ያለ-ግዕዝ ዝውውር፤ መገለል ባለቀበላን ብቻ ይያዛል፣ ቁጥቡ በመጨረሻው ቅርጽ ሲፈታ ይመለሳል።
- ነፃ ጭማሪ፤ በንቁ ከፍተኛ ሙጫ መገጃጅ ያለው ገጽ-ገጻጅ ቅረጽ ወይም ደረት ገጽ ጭማሪ ይወስናል።
- በመከላከል ባፈር አይጠፋም፤ ስብሰባው ስህተቱንና ባፈሩን በሉጉ ይመልሳል።
- አማራይ `bytes`፤ `Bytes` እና `BytesMut` መከታተኛ ይሰጣል።

## ፋይል አወሳሰድ

- `src/lib.rs`፤ ሞዱል መዋጥ፣ ሁሉም ብሄር አይነቶች ከክሬት ሥር ይገባሉ።
- `src/error.rs`፤ `BufError` እና ወደ `io::Error` ሽግግር።
- `src/sys.rs`፤ ፊጋር (private) ሲስተም ጠቋሚ፣ ትልቅ-ገጽ ምክረ-ጊዜ፣ ገጽ-ቁጥብ ገጻጅና ጭማሪ፣ ደረት-ገጽ ጭማሪ።
- `src/raw.rs`፤ `IoPair`፣ እና አማራይ `bytes` ንክሕ ክርክር ስር `ByteBuf` እና `ByteBufMut`።
- `src/aligned.rs`፤ `ALIGN_4K` እና `AlignedBuf`።
- `src/slice.rs`፤ `Slice` እና የማንበብ/የጽሕ ሁለት-ወገን ክፍጣት ስፋት መረጃ `IoBufExt`፣ `IoBufMutExt`።
- `src/local.rs`፤ `LocalBuf`፣ `LocalBufMut` እና ቶከን `LocalRaw`፣ `LocalMutRaw`።
- `src/pool.rs`፤ `BufPool`፣ `PoolCfg`፣ `PooledBuf`፣ `PooledRaw`፣ `SizeClass` እና `CLASS_CNT`።
- `src/comb.rs`፤ አራት ስብሰባ መረጃ፣ እና `copy_managed` እና `copy_managed_pooled`።
- `examples/buf_basic.rs`፤ ሙሉ የሚሠራ መጋለጫ።

## ጥቅም እና መገጣጠም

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

ሙሉ የሚሠራ መጋለጫ [examples/buf_basic.rs](../../examples/buf_basic.rs) ይመልከቱ።

## መገጣጠም

### የማመጣጠን ክምችት

`AlignedBuf` መጀመሪያ አድራሻ በ `ALIGN_4K` (4096 ባይት) ይመጣጠናል፣ መዋቅሩ 24 ባይት ይይዛል፣ ለቀጥተኛ ማንበብ/ጽሕ ይጠቅማል፤ ሙሉ ቁጥብን በፍላጅ ይይዛል፣ በተጣሪ መካከል ሊቀየር ይችላል፣ ይልግ፡ ጽሕ-አስችላ የጋራ ባይት አያካፍልም።

- `try_with_cap` / `with_cap`፤ `cap` ባይቶችን ይያዛል፣ ታይቶ-ረዝም ዜሮ ነው፤ አወሳሰዱ ሊገልጽ የማይችልበት ጊዜ የመጀመሪያው `BufError::CapOverflow` ይመልሳል፣ ሁለተኛው በቀጥታ ይጋጭል።
- `with_zeroed`፤ `cap` ባይቶችን ያስይዛል እና ዜሮ ይጀምራል፣ ታይቶ-ረዝም ከአቅም ጋር ማድላዋል።
- `from_slice`፤ `src` ይያዛል እና ይቅጠፋል፣ ታይቶ-ረዝም ከፍታው ረዝም ጋር ማድላዋል።
- `cap` / `len` / `is_empty`፤ አቅም፣ ታይቶ-ረዝም እና ክፉ-ምጥ።
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`፤ የመጀመሪያ ባይት አድራሻ እና ታይቶ-ቅድመ-ፍታ።
- `clear` / `truncate` / `set_len`፤ ሁሉንም ባይቶች ማደብቅ፣ ማጭመዝ፣ ታይቶ-ረዝምን ማስተካከል፤ `set_len` `unsafe` ነው፣ ከአቅም በላይ ሲሆን ወደ አቅም ይቀጠባል።
- `hint_hugepage`፤ ኪኔል ይህን ክፍያ በትልቅ-ገጽ ለማድገ ይጠይቃል፣ `false` ያመጣጫ አልባት፣ የተፈጸመ፣ ወይም ለምክረ-ጊዜ ባይት አልባት ይገልጻል።

ክፉ ዋጋ በአድራሻው `ALIGN_4K` ሆኖ የተዘጋ ጠቋሚ ይጠቀማል፣ ዜሮ-ረዝም ፍታ ተቀባይነት ይኖረዋል፤ `Deref`፣ `AsRef` እና `AsMut` ሁሉም ወደ ታይቶ-ቅድመ-ፍታ ይመልሳሉ። `IoBuf` ቶከን አድራሻ፣ አቅም እና ረዝም ነው፣ `IoBufMut` ሙሉውን አቅም ለኪኔል ይሰጣል።

### ትክክል ቅርጽ

`Slice<B>` በታችኛው ባፈር ላይ `start..end` ይቆጥባል፣ ሁለቱን ውጥ-ጊዜዎች ወደ `u32` ይጭማራል፣ `Slice<Vec<u8>>` በትክክል 32 ባይት ነው፣ ድጋፍ ያለው ክፍጣት አይከፍልም።

- `Slice::new` / `new_mut`፤ በመጀመሪያ ታይቶ-ቅድመ-ፍታና ጽሕ-አስችላ አቅም ጋር ክልል ይጠይቃል፤ ከክልል ውጭ `BufError::SliceOutOfBound` ይመልሳል፣ መጨረሻ ውጥ-ጊዜ በ `u32` ለማስገባት ከሚችልበት ጊዜ `CapOverflow` ይመልሳል።
- `into_inner` / `as_inner` / `as_inner_mut`፤ ባለቀበላን መውሰን ወይም መጠቀም፣ በመጨረሻ ሁለቱ ከቅርጹ ውጭ ይወጣሉ።
- `start` / `end` / `range`፤ ቅርጹ በታችኛው ባፈር ውስጥ ያለው አስተጓጎሊ ውጥ-ጊዜ።
- `sub_slice` / `sub_slice_mut` / `flatten`፤ ክፍጣትን ቀጣይ ማድረግ፣ ወይም ሁለት-ደረጃ ቅርጾችን ወደ አንድ-ደረጃ መዋጣት።
- `IoBufExt::try_slice` / `slice`፤ ሁሉንም ተጠቃሚ-ማንበብ ባፈር ቅርጽ መቀንጠር፣ `slice` ከክልል ውጭ ሲሆን ይጋጭል።
- `IoBufMutExt::try_slice_mut` / `slice_mut`፤ ሁሉንም ጽሕ-አስችላ ባፈር ጽሕ-አስችላ ቅርጽ መቀንጠር።

`Slice` `IoBuf`፣ `IoBufMut` እና `SetLen` ያዳርጋል፤ ሲቀዘፍ በታችኛውን አድራሻ ወደ ታይቶ-መጀመሪያ ያቀድሳል፣ ቶከን ሙሉውን ክፍያ ይይዛል፣ ሲመለስ በቶከን ከዚያ ቅርጽ ይገነባል።

### ሁለት-ገንብ መተላለፊያ

`IoPair<A, B>` ሁለት ባፈሮችን ጋር-ጋር (pair) ነው፣ መስኮች ብሄር ናቸው፣ በአንድ ይዞ ሁለቱን ገንቦች መላክ ይቻላል።

- `new` / `into_inner`፤ ሁለቱንም ባለቀበላዎች መስጠጥ እና መውሰን።
- `IoVecBuf`፤ `vec_len` ሁልጊዜ 2 ነው፣ `total_len` ሁለቱ ታይቶ-ረዝሞች ድምር ነው፣ `into_raw_vec` ከፍተኛ በኩል ሁለት ርዕስ-መስኮች ይጽራል።
- `IoVecBufMut`፤ `total_cap` ሁለቱ አቅሞች ድምር ነው፣ `into_raw_mut_vec` ከፍተኛ በኩል ሁለት ጽሕ-አስችላ ርዕስ-መስኮች ይጽራል፣ `set_vec_len` በመጀመሪያ የመጀመሪያ ገንብን ሙሉ በሙሉ ይሞላል ከዚያ ሁለተኛውን ይከፍላል።

የመጀመሪያውን ባፈር ሲቀዘፍ ቶከን በጥበቃ ይይዛል፣ ሁለተኛው ሲቀዘፍ ሲጋጭ ጥበቃው የመጀመሪያውን ይመልሳል፣ ምንም ክፍያ የለም እና ሁለት-ጊዜ ጭማሪም የለም።

### የቦቅ ባለቀበላ

`LocalBuf` እና `LocalBufMut` ለአንድ ኒውክሊየስ ብቻ ናቸው፣ የፍጉር-ግጥሞት ሲጋጭ በ `Cell<u32>` ውስጥ ይቆጥባል፣ ዓይነቱ እንደ `Send` እንደ `Sync` አይደለም።

`LocalBuf` ሶስት የማከማቻ ዘዴዎች አሉት፡ ከ23 ፓይት በታች ያሉ (ከ`INLINE_CAP` ያልበሰቱ) ጭነቶች በግባሽ ውስጥ ይቆያሉ፤ ስታቲክ ጭነቶች `&'static [u8]` ይገባሉ፤ ከዚያ በላይ ያሉ ጭነቶች ወደ የሚካፈል ቁጥር ይገባሉ። የሚካፈል ቁጥር ሁለት ራሶች አሉት፡ ተራ ቁጥር 16 ፓይት `RcShared` እና ጭነቱን በአንድ አከማቻ ውስጥ ያቀርባል፣ ገለልተኛ ራስ `DetachedShared` በተናጠል ይከፋፈላል፣ ለትክክለኛ መጠን ያለው ያለራስ ቁጥር ያመለክታል። `LocalBuf` ብቻ `Clone` ያከናውናል፡ ግባሽ ጭነት በፓይት በፓይት ይቻላል፣ ስታቲክ ጭነት ይካፈላል፣ የሚካፈል ቁጥር በአንድ ይጨምራል።

- `new` / `from_static`፤ ክፉ ዋጋ አይከፍልም፣ ለጊዜ-ጠጠር ክፋይ አይቅጠፍም።
- `copy_from_slice`፡ ጭነቱን ወደ ግባሽ ዋጋ ወይም ተራ የሚካፈል ቁጥር ይቻላል።
- `from_vec`፡ ከ`INLINE_CAP` ያልበሰተ ጭነት በግባሽ ይቻላል፤ ከዚያ በላይ ያሉ ጭነቶች የ`Vec` ሄፕ አከማቻን በቀጥታ ይቀበላሉ፣ በማቅረብም በመዳመጥም አይታከድም፤ ነፍስ ወከፍ ቬክተር በተራ ማቅረብ ይታከዳል እና በራሱ ይከፈሳል።
- `len` / `is_empty` / `as_slice`፤ ታይቶ ባይቶች።
- `slice`፤ ባይገባ ክፋይ ወደ አዲስ ባይገባ እረፍጥ ይቅጠፋል፤ ለጊዜ-ጠጠርና ጋራ ቁጥብ ያለ-ግዕዝ ዝውውር ጋራ ይሆናል፣ ጋራ ቁጥብ ለመጀመሪያ ይጨምራል ከዚያ ጠቋሚው ይቀድሳል።
- `split_to` / `split_off`፤ በተሰጠ ቦታ ታይቶ ባይቶችን ወደ ሁለት ይካፈላል፣ ጋራ ቁጥብ ፍጉር-ግጥሞትን ብቻ ይጨምራል እና ጠቋሚውን ይንቀሳቀሳል፣ ባይገባ ክፋይ በቦታው ይቅጠፋል።
- `try_into_mut`፡ ጭነቱ ተራ የሚካፈል ቁጥር ወይም ገለልተኛ ራስ ቁጥር ሲሆን እና `ref_cnt == 1` ሲሆን ብቻ ይሳካል፤ ግባሽ፣ ስታቲክ፣ እስከሚሆን ድረስ ሌላ ባለቤት ያላቸው፣ እንዲሁም የፕሉ ቁጥሮች ሁሉ እንደሆኑ ይመለሳሉ። ገለልተኛ ራስ ቁጥር በአንድ ጊዜ ራሱን ያስታል፣ በመጀመሪያው መሰረት እና አቅም ወደ ያለራስ ተለግፎ ቁጥር ይመለሳል። ሲሳካ `len > 0` ከ`ptr` እስከ ቁጥር መጨረሻ ድረስ ተለግፎ ሊጻፍ ይችላል፣ `len == 0` ከዚያም ቀዳሚው ቀጣይ ይበዛል።

`LocalBuf` `IoBuf::into_raw` ክፉ-ሳይሆን ባይገባ ክፋይ ወደ ጋራ ቁጥብ ይቀጥላል፣ ቶከን ሲያቀየር ለኪኔል የተሰጠው አድራሻ ወደ ማንኛውም አይገባም፤ ክፉ ባይገባ ዜሮ-ረዝም የተዘጋ አድራሻ ይመልሳል። ቶከን `LocalRaw` የመጀመሪያውን እረፍጥ በሙሉ ይይዛል፣ `from_raw` በቀጥታ ይመልሳል።

`LocalBufMut` ግባሽ መንገድ የላሉት፣ `Clone`ም አይሥሩም፡ `with_cap` `cap > 0` ሲሆን ትክክሎም `cap` ፓይት ያለራስ ቁጥር ይገባል፣ ምንም ራስ አይጨምርም፣ ስለዚህ 4 KiB ጥያቄ በጥበብ አከፋፋሪዎ 4 KiB መጠን ክፍል ላይ ያደርሳል፤ `cap == 0` ከ`new` ሲሆን አይገባም። ዘርፊ ቅጣት በቀጥታ ያለራስ ቁጥር ይከፈሳል።

- `len` / `cap` / `is_empty` / `remaining_mut`፤ ታይቶ-ረዝም፣ አቅም፣ ክፉ-ምጥ እና ቀሪ ጽሕ-አስችላ።
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`፤ ታይቶ ባይቶች ማንበብ/ጽሕ እና ረዝም ማስተካከል፣ `set_len` `unsafe` ነው።
- `clear`፡ ሁሉንም ፓይቶች ያስደባል፣ እና አንድኛው ባለቤት ሲሆን ቁጥር መጀመሪያ ላይ ያለው ቀዳሚ ቀጣይን ወደ አቅም ይቆጣጠራል፤ ገለልተኛ ራስ ቁጥር በአንድ ጊዜ ራሱን ያስታል፣ ወደ ያለራስ ሁኔታ ይመለሳል።
- `reserve`፡ የቀሪ አቅም በቂ ሲሆን አይገባም፤ አንድኛው ባለቤት ሲሆን እና ሙሉ ቁጥር በቂ ሲሆን ቀዳሚውን ወደ ቁጥር መጀመሪያ ያንቀሳቀሳል እና ቀዳሚውን ይበዛል፤ በሌላ ጊዜ አዲስ ያለራስ ቁጥር ይገባል፣ አቅም `len + additional`፣ `GROW_MIN` (64) እና ጥቁር አቅም ሁለት እጥፊት የሶስቱ ዋናነት ይይዛል፣ ከዚያም ቀዳሚው ይቻላል።
- `put_slice` / `put_u8`፤ ቦታ ያዘጋጃል ከዚያ ይጨምራል።
- `split_to_frozen` / `freeze`፡ ቀዳሚው `at` ፓይቶችን ወይም ሙሉ ግሎብን ወደ ታቀጥቶ `LocalBuf` ያስቆማል፣ ከተለግፎ ዋጋ ጋር ተመሳሳይ ቁጥር ይካፈላል እና ክልሎቹ አይገፋፉም፤ ያለራስ ቁጥር በመጀመሪያ ጊዜ ሲካፈል ገለልተኛ ራስ ይጨምራል፣ `freeze` ከ`INLINE_CAP` ያልበሰተ ጭነት ወደ ግባሽ ማቅረብ ይቀይራል እና ያለራስ ቁጥር ይከፈሳል።

`LocalMutRaw` ለኪኔል የሚሰጠው ቶከን ነው፤ `LocalBufMut` `into_raw` ታይቶ ቅድመ-ፍታውን ይሰጣል፣ `into_raw_mut` ሙሉውን አቅም ይሰጣል።

### ገጽ-ቁጥብ ፖል

`SizeClass` አምስት-ደረጃ ቁጥብ መጠን ነው፣ `CLASS_CNT` 5 ነው።

- `K1` / `K2` / `K4` / `K16` / `K64`፤ `block_size` በቅደም ተከተል 1፣ 2፣ 4፣ 16 እና 64 KB ናቸው።
- `block_per_arena`፤ ጠቅላይ ሶስት ደረጃዎች በአንድ ገጽ-ቁጥብ ክልል 64 ቁጥቦች፣ `K16` 32 ቁጥቦች፣ `K64` 16 ቁጥቦች።
- `arena_byte_len`፤ ቁጥብ መጠን በቁጥር ቁጥር ይባዛል፣ ሁልጊዜ 4KB ሙሉ ብዜት ነው።
- `for_size`፤ ይህንን መጠን የሚያጠቃቅም አነስተኛ ደረጃ፣ ዜሮ ወይም ከ64 KB በላይ `None` ይመልሳል።

`PoolCfg` የጭማሪ ስትራቴጂን ይገልጻል፣ `new` በቅድመ-ግምት ገጽ-ቁጥብ ክልሎችን አያስቀምጥም፣ ሁለት ቀጣይ ነፃ-አጋማሽዎች ከከፈቱ ከሆነ ጭማሪ ይደረጋል።

- `with_min_keep_arena` / `min_keep_arena`፤ በእያንዳንዱ ደረጃ ነፃ ሲሆን ለመጀመሪያ ይቀረበታል የሚቻለው ገጽ-ቁጥብ ክልሎች ቁጥር።
- `with_idle_tick_min` / `idle_tick_min`፤ ለጭማሪ ምንጭ እንደሚፈቃድ ያለው ቀጣይ ነፃ-አጋማሽ ጊዜ።

`BufPool` በአንድ ማእከል ውስጥ አምስት ደረጃ የገጽ-ቁጥር ዞኖች ይይዛል፣ ሁሉም ዘፈን-ቁጥር ዞኖች ከማስተላለፊያ በቀጥታ ይመጣሉ፣ የቁጥር ሁኔታ በ`u64` ቢት ማፍለቂያ ውስጥ ይጫዋታል፡ ከ64 ያነሰ ዘፈን-ቁጥር ዞኖች የመጠቀም ቦታ በታራ ውስጥ ይገባል፣ ከዚያ በላይ ያሉ ወደ ተጨማሪ ቢት ማፍለቂያ ይገባሉ። ማከፋፈል እና መመለስ የፍጥነት መንገድ ናቸው፤ ሲመለስ ዘፈን-ቁጥር ዞኑ ሙሉ ሆኖ ከጥቁር ወደ ባዶ ሲቀየር ብቻ የመጠቀም ቦታ ይጻፋል፣ ሌሎች ጊዜዎች ቢት ማፍለቂያ አይነካም። የታራ ሁኔታ በ`UnsafeCell` ውስጥ ይቆያል፣ ሁሉም ስራ በአንድ መጠየቅ ውስጥ አንድ ጊዜ ብቻ ዘርፊ ጥያቄ ይወስዳል እና በድግቢ ያበቃል፣ የጥያቄ ግጭት አይፈጥርም እና `RefCell` የጊዜ-ቅይጣት ምርጫ ውዴታ አይከፍልም፤ `handle_cnt` በመዋቅር መጀመሪያ መስክ ላይ ይቆያል፣ ከ`Rc` ሒሳብ እና ከመጀመሪያ ታራ የፍጥነት መስኮች ጋር መጀመሪያ ኬሽ ሥፋት ይካፈላል፣ የመመለሻ መንገድ በመጀመሪያ ይነበባል፣ ከዚያም ወደ ባዶ ሁኔታ መነካት ወይም አለመነካት ይወስናል።

- `new` / `with_cfg` / `cfg`፤ ፖል መገንባት እና ስትራቴጂን መነበብ/ማስተካከል።
- `alloc` / `alloc_for`፤ ተወሰነ ደረጃ ወይም ያንን መጠን የሚያጠቃቅም ያነሰ ቁጥብን ማስገባት፣ የሁለተኛው ወደ ዜሮ እና ትልቅ-ጊዜ መጠኖች `None` ይመልሳል።
- `trim_idle_rss`፤ ቀጣይ-ናኖ-ሰከንድ ማጣት ይቀበላል፣ በሙሉ-ኤክስፖነንሻል ክፈፍተኛ ህጋ-ማዕበል አማካይ ከፍተኛ ሙጫን ይገምግማል፣ ነፃ ገጽ-ቁጥብ ክልሎች ገጻጅን ይሰብራል ወይም ደረት-ገጾችን በቦታው ይቀለጣል፣ የገጸው ቁጥር ይመልሳል።
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`፤ ተጠቃምታ ቁጥቦች፣ ገጣጠመ ገጽ-ቁጥብ ክልሎች እና ገጣጠሙ ባይቶች ቁጥር።
- መቀጠፍ ሳጥን-ቁጥርን ብቻ ይጨምራል፤ የመጨረሻ ሳጥን ሲፈታ፣ ሙሉ በሙሉ ነፃ ገጽ-ቁጥብ ክልሎች በድንገት ይፈታሉ፣ ሲሞሉት ገጽ-ቁጥብ ክልሎች በመጨረሻ ቁጥቡ ሲመለስ በእራሱ ይፈታል።
- `ReclaimHook` ያዳርጋል፣ `on_reclaim` ወደ `trim_idle_rss` ይጓጓዛል።

`PooledBuf` የተጠቀመ ጽሕ-አስችላ ቁጥብ ነው፣ መስራት፣ መገለል ወይም ቶከን መፍታት ቁጥቡን ወደ ገጽ-ቁጥብ ክልል ይመልሳል።

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`፤ ታይቶ-ረዝም፣ ቁጥብ መጠን፣ ደረጃ እና ረዝም ማስተካከል።
- `as_slice` / `as_mut_slice` / `set_len`፤ ታይቶ ባይቶች እና `unsafe` ረዝም ማስተካከል።
- `freeze`፤ ታይቶ ባይቶችን ወደ `LocalBuf` ይቀይራል፣ ርዕሱ ወደ ሌሎች ርግሳ ያለው ቁጥብ-ርዕስ ይቀየራል፤ ፖል ሳጥኖች ሁሉ ሲፈቱም፣ የመጨረሻው ቅርጽ ሲፈታ ቁጥቡ ወደ ትክክለኛው ገጽ-ቁጥብ ክልል ይመለሳል፣ ክፉ ዋጋ በቀጥታ ይመለሳል።
- `IoBuf`፣ `IoBufMut` እና `SetLen` ያዳርጋል፤ ቶከን `PooledRaw` ሙሉ ቁጥብ ይይዛል።

### ስብሰባ

`ReadRentExt`፣ `WriteRentExt`፣ `ReadAtRentExt` እና `WriteAtRentExt` ለሁሉም ተመጣጣኝ ማፍረጎች በራሳቸው ይሰራሉ፣ ተፈጥሯዊ `impl Future` ይመልሳሉ፣ በጥቅል አይገቡም።

- `read_exact`፡ `0..buf_cap()` የሚለውን ያሟላል፤ የመጀመሪያ ጊዜ ተመጣጣኝን በቀጥታ ለፍሰት ይሰጣል፣ `Slice` አይለበስም፣ ሲሟላ ይመለሳል፣ ማዕከላዊ ክፍል ወይም `Interrupted` ብቻ ወደ ቀጣይ ሳርክል ይገባል፤ አቅም ዜሮ ቢሆን በቀጥታ ይሳካል፣ ከ`u32::MAX` በላይ ቢሆን ከመግባት በፊት ይጠራጋላል፤ ምንጭ በፊት ቢያቪ ሲቀርፍ `UnexpectedEof`፣ ፍሰት ተመጣጣኝን ሲቀንስ `InvalidData` ይረዳል።
- `write_all`፡ ሙሉውን የተነሳ ቀዳሚ ጭነት ይጻፋል፤ የመጀመሪያ ጊዜ በተመሳሳይ ሁኔታ ተመጣጣኝን በቀጥታ ያስረካል፣ በአንድ ጊዜ ሲጻፍ ይመለሳል፤ ተቀባዩ አንድ ፓይት እስኪወስድም `WriteZero` ይረዳል።
- `write_vec_all`፤ በ `total_len` ሙሉውን መተላለፊያ ይጽራል፣ ገባ-ጊዜ ሲሆን በውስጣዊ ኩርሰር የተቀበሉ ባይቶች ይደብቃሉ፣ ቀጣይ ዙር ከትክክለኛው ቦታ ይቀጥላል።
- `read_exact_at`፤ በ `&self` ከ `off` ጀምሮ ቀጣይ-ማሰብ ማንበብ፣ ውጥ-ጊዜው ከግጭጥሞ ጋር ይቀድሳል፤ ውጥ-ጊዜዎች ድምር ከ `u64` ሲሳፋፍ `BufError::OffsetOverflow` ይሰጣል።
- `write_all_at`፤ በ `&mut self` ቁጥ-ጠብቃ ማሰብ-ጽሕ፣ ተመሳሳይ ሳጥን ላይ ጽሕዎችን በላቀ እንቅፋት ያስቀርታል።

በእያንዳንዱ መተላለፊያ ስህተት ሲሆን ባፈሩ ከስህተቱ ጋር ይመለሳል።

### ጋራ ግዕዝ

`copy_managed` እና `copy_managed_pooled` ጋራ ተነባቢውን በእያንዳንዱ ክፍጣት ወጥፊ ይጽራሉ፤ ሥፋቱ ቅድመ-ማግባብሺ ይቅጠፋል፣ ከዚያ `consume` ሊዝ ይወስዳል፣ ከዚያ ጽሕ ይመላል፣ ስለዚህ ጽሕ ተነባቢውን የሞገድ-መካከል አይጠቀምም።

- `copy_managed`፡ የመጀመሪያ ጊዜ ቋሚ 64 KB ያለራስ `LocalBufMut` ለቅጠት ይገባል፣ ከዚያ በኋላ ሁሉም ጊዜ `clear` በኋላ `put_slice` ይገባል።
- `copy_managed_pooled`፤ የመጀመሪያ ዙር በሥፋት መጠን ከፖል ያነሰ መጠን ይሰጣል፣ ሥፋቱ ሲጨምስ ከፍተኛ በኩል ወደ `K64` ይወጣል፣ ከሁሉም ደረጃዎች በላይ ሲሆን `InvalidInput` ይሰጣል፤ ቅድመ-ማግባብሺው ከፖል ነው፣ ስህተት ወይም ማቆም ሲሆን በቀጥታ ይመለሳል።
- ሁለቱም ለጽሕ ወዳኛው የተቀበሉትን ባይቶች ጠቅላላ ቁጥር ይመልሳሉ፣ ሲጋጭ ከ `u64` ሲሳፋፍ `InvalidData` ይሰጣል።

ሁለቱ ይለያያሉ በቅድመ-ማግባብሺውን ምንጭ ብ

### አማራዊ ባይት ሳጥኖች

አማራዊ `bytes` ንክሕ ክርክር ሲቀላጥፍ፣ `ByteBuf` የማይቀየር `Bytes`ን ይሸፍናል፣ `ByteBufMut` `BytesMut`ን ይሸፍናል፣ ሁለቱም `#[repr(transparent)]` ናቸው።

- `ByteBuf`፤ `new`፣ `into_inner`፣ `as_inner`፣ እና ከ `Bytes` ሁለት-አቅጣጫ ሽግግር፤ `IoBuf` ያዳርጋል፣ ቶከኑ `Bytes` ብቻ ነው።
- `ByteBufMut`፤ `new`፣ `with_cap`፣ `into_inner`፣ `as_inner`፣ `as_inner_mut`፣ `freeze`፤ `IoBuf`፣ `IoBufMut` እና `SetLen` ያዳርጋል፣ ጽሕ-አስችላ አድራሻ ሙሉውን አቅም ይሸፍናል።

### ስህተቶች

`BufError` ሦስት ቅጽ-ለውጦች አሉት፤ `CapOverflow { cap }`፣ `SliceOutOfBound { start, end, limit }` እና `OffsetOverflow { off, delta }`፤ ወደ `io::Error` ሲቀየር ሁሉም ወደ `InvalidInput` ይመጣጠናሉ።
