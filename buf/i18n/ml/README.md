[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio runtime-ന്റെ ബഫർ അടിസ്ഥാന പാത; single-core ഇവന്റ് ലൂപ്പിന് aligned storage, compact views, non-atomic local owners, page-aligned page block pool, ബോക്സിംഗ് ഇല്ലാത്ത read-write combinators നൽകുന്നു.

Completion-style read/write calls-ൽ, kernel ബഫർ ന്റു കാലത്ത് user-space-ൽ exclusive pointer ഉണ്ടാകാൻ പാടില്ല; തിരികെ വന്ന ശേഷം ബഫർ അതേപടി മടക്കി കൈമാറണം. `hio_buf` ഈ constraints-കൾ type-ൽ ഉറപ്പിക്കുന്നു: lifetime കഴിയുന്ന വരെ address സ്ഥിരമാണ്, ownership മുഴുവൻ കൈമാറി അതിനു ശേഷം rebuild ചെയ്യുന്നു, failure അല്ലെങ്കിൽ cancellation-ലും allocation leak കൂടിയില്ല.

## പ്രധാന സവിശേഷതകൾ

- Handoff-ൽ alias ഉണ്ടാകില്ല: token മുഴുവൻ ownership ഉൾക്കൊള്ളുന്നു, kernel അത് ഉപയോഗിക്കുന്ന കാലത്ത് dangling reference ഉണ്ടില്ല.
- Address സ്ഥിരം: inline payload kernel-ലേക്ക് തിരിച്ചു കൊടുക്കുന്നതിനുമുമ്പ് shared block-ൽ promote ചെയ്യുന്നു; token നീക്കം ചെയ്താൽ പോലും pointer invalidate ആകില്ല.
- Compact views: offsets `u32`-ൽ സൂക്ഷിക്കുന്നു; പവ്വട്ടം split ചെയ്താലും allocation ഉണ്ടാകില്ല.
- Non-atomic counting: single-core-ൽ സാധാരണ integer ഉപയോഗിച്ച് owner count നിലനിർത്തുന്നു, atomic instructions ഒഴിവാക്കുന്നു.
- Pooled zero-copy: freeze ownership മാത്രം handover ചെയ്യുന്നു; അവസാന view release ചെയ്യുമ്പോൾ block pool-ലേക്ക് തിരികെ നൽകുന്നു.
- Idle reclamation: active high-watermark-ന്റെ അടിസ്ഥാനത്തിൽ unmapping ചെയ്യണോ resident pages in-place discard ചെയ്യണോ എന്നത് തീരുമാനിക്കുന്നു.
- Failure-ൽ ബഫർ നഷ്ടപ്പെടില്ല: combinator error-ഉടെ ബഫറും കൂടി തിരികെ നൽകുന്നു.
- Optional `bytes`: `Bytes` ഉം `BytesMut`-ഉം wrap ചെയ്ത wrapper നൽകുന്നു.

## ഫയൽ ഘടന

- `src/lib.rs`: module exports; എല്ലാ public types-ഉം crate root-ൽ നിന്ന് import ചെയ്യുന്നു.
- `src/error.rs`: `BufError` ഉം `io::Error`-ലേക്കുള്ള conversion.
- `src/sys.rs`: private system calls, hugepage hint, page block mapping & release, resident page discard.
- `src/raw.rs`: `IoPair`, optional `bytes` dependency-ൽ `ByteBuf` ഉം `ByteBufMut`-ഉം.
- `src/aligned.rs`: `ALIGN_4K` ഉം `AlignedBuf`-ഉം.
- `src/slice.rs`: `Slice` ഉം read/write ഇരുവശങ്ങളിലുമുള്ള slicing extension traits `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` ഉം tokens `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ഉം `CLASS_CNT`-ഉം.
- `src/comb.rs`: നാല് combinator traits, `copy_managed` ഉം `copy_managed_pooled`-ഉം.
- `examples/buf_basic.rs`: പൂർണ്ണമായ runtime-ൽ റൺ ചെയ്യാവുന്ന demo.

## ഉപയോഗവും interfaces-ഉം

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

പൂർണ്ണമായ runtime-ൽ റൺ ചെയ്യാവുന്ന demo [examples/buf_basic.rs](../../examples/buf_basic.rs)-ൽ കാണുക.

## Interfaces

### Aligned Storage

`AlignedBuf`-ന്റെ start address `ALIGN_4K` (4096 bytes) അനുസരിച്ച് align ചെയ്തതാണ്; struct 24 bytes; direct read/write-ന് ഉപയോഗിക്കാം; ഇത് മുഴുവൻ allocation-ന്റെ exclusive owner ആണ്, thread-ക്കു വേറെ move ചെയ്യാം, എന്നാൽ writable bytes share ചെയ്യില്ല.

- `try_with_cap` / `with_cap`: `cap` bytes allocate ചെയ്യുന്നു, visible length പൂജ്യം; layout represent ചെയ്യാൻ കഴിയാത്തപ്പോൾ ആദ്യത്തെത് `BufError::CapOverflow` return ചെയ്യുന്നു, രണ്ടാമത്തെത് panic ചെയ്യുന്നു.
- `with_zeroed`: `cap` bytes allocate ചെയ്ത് zero-initialize ചെയ്യുന്നു, visible length capacity-ന് തുല്യം.
- `from_slice`: `src` allocate ചെയ്ത് copy ചെയ്യുന്നു, visible length slice-ന്റെ length-ന് തുല്യം.
- `cap` / `len` / `is_empty`: capacity, visible length, empty check.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: ആദ്യ byte-ന്റെ address ഉം visible prefix-ഉം.
- `clear` / `truncate` / `set_len`: എല്ലാ bytes-ഉം hide, truncate, visible length adjust; `set_len` `unsafe` ആണ്, capacity-ക്കു മുകളിൽ പോയാൽ capacity-യിൽ truncate ചെയ്യുന്നു.
- `hint_hugepage`: hugepage-ൽ support ചെയ്യാൻ kernel-ൽ request ചെയ്യുന്നു; `false` എന്നാൽ support ഇല്ല, reject ചെയ്തു, അല്ലെങ്കിൽ hint ചെയ്യാൻ bytes ഇല്ല.

Empty value `ALIGN_4K` address-ലുള്ള dangling pointer ഉപയോഗിക്കുന്നു, zero-length slice legal തന്നെ; `Deref`, `AsRef`, `AsMut` എല്ലാം visible prefix-ൽ pointing ചെയ്യുന്നു. `IoBuf` token address, capacity, length ഉൾക്കൊള്ളുന്നു; `IoBufMut` മുഴുവൻ capacity-ഉം kernel-ലേക്ക് handover ചെയ്യുന്നു.

### Compact Views

`Slice<B>` underlying buffer-ന് മുകളിൽ `start..end` സൂക്ഷിക്കുന്നു; രണ്ട് offsets `u32`-ൽ compress ചെയ്തതാണ്; `Slice<Vec<u8>>` പരമാവധി 32 bytes; വീണ്ടും split ചെയ്താലും allocation ഉണ്ടാകില്ല.

- `Slice::new` / `new_mut`: respectively initialized prefix-ഉടെ writable capacity അനുസരിച്ച് range check ചെയ്യുന്നു; out-of-bounds `BufError::SliceOutOfBound` return ചെയ്യുന്നു, end offset `u32`-ൽ fit ചെയ്യാത്തപ്പോൾ `CapOverflow` return ചെയ്യുന്നു.
- `into_inner` / `as_inner` / `as_inner_mut`: owner take back അല്ലെങ്കിൽ borrow; അവസാന രണ്ട് view-ൽ നിന്ന് out ചെയ്യുന്നു.
- `start` / `end` / `range`: underlying buffer-ൽ view-ന്റെ absolute offsets.
- `sub_slice` / `sub_slice_mut` / `flatten`: split തുടരുക, അല്ലെങ്കിൽ രണ്ട് layers view ഒന്നാക്കി flatten ചെയ്യുക.
- `IoBufExt::try_slice` / `slice`: foreach read-only buffer-ന് view cut out; `slice` out-of-bounds ആയാൽ panic ചെയ്യുന്നു.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: foreach writable buffer-ന് writable view cut out.

`Slice` `IoBuf`, `IoBufMut`, `SetLen` implement ചെയ്യുന്നു: deconstruct ചെയ്യുമ്പോൾ underlying address visible start-ലേക്ക് advance ചെയ്യുന്നു; token മുഴുവൻ allocation hold ചെയ്യുന്നു; reconstruct ചെയ്യുമ്പോൾ token അനുസരിച്ച് അതേ view rebuild ചെയ്യുന്നു.

### Two-segment Vector

`IoPair<A, B>` രണ്ട് buffers-ന്റെ pair; fields public; ഒരു call-ൽ രണ്ട് segments submit ചെയ്യാം.

- `new` / `into_inner`: രണ്ട് owners-ഉം wrap & take back.
- `IoVecBuf`: `vec_len` always 2; `total_len` രണ്ട് initialized lengths-ന്റെ sum; `into_raw_vec` പരമാവധി രണ്ട് entries എഴുതുന്നു.
- `IoVecBufMut`: `total_cap` രണ്ട് capacities-ന്റെ sum; `into_raw_mut_vec` പരമാവധി രണ്ട് writable entries; `set_vec_len` ആദ്യത്തെ segment മുഴുവൻ fill ചെയ്ത് അതിനു ശേഷം രണ്ടാമത്തെത് allocate ചെയ്യുന്നു.

ആദ്യത്തെ buffer deconstruct ചെയ്ത ശേഷം guard token hold ചെയ്യുന്നു; രണ്ടാമത്തെത് deconstruct panic ചെയ്താൽ guard ആദ്യത്തെത് restore ചെയ്യുന്നു; leak ഇല്ല, double-free ഇല്ല.

### Local Owners

`LocalBuf` ഉം `LocalBufMut`-ഉം ഒരു core-ക്ക് മാത്രം; reference count `Cell<u32>`-ൽ; type-ൽ `Send`-ഉം `Sync`-ഉം marker ഇല്ല.

`LocalBuf`-ന് മൂന്ന് സംഭരണ രീതികളുണ്ട്: 23 ബൈറ്റുകൾ (`INLINE_CAP`) വരെയുള്ള പേലോഡ് മൂല്യത്തിനുള്ളിൽ സൂക്ഷിക്കുന്നു; സ്ഥിര പേലോഡ് `&'static [u8]` ബോർ ചെയ്യുന്നു; കൂടിയ പേലോഡ് പങ്കിട്ട ബ്ലോക്കിലേക്ക്. പങ്കിട്ട ബ്ലോക്കിന് ഹെഡർ തരം രണ്ടുണ്ട്: സാധാരണ ബ്ലോക്ക് 16 ബൈറ്റ് `RcShared`-ഉം പേലോഡും ഒരേ ഏലോക്കേഷനിൽ വെക്കുന്നു; ഡിറ്റാച്ച്ഡ് ഹെഡർ `DetachedShared` വെവ്വേറെ ഏലോക്കേഷൻ ചെയ്ത് കൃത്യ അളവിന്റെ ഒരു റോ ബ്ലോക്കിലേക്ക് ചൂണ്ടിക്കാണിക്കുന്നു. `LocalBuf`-ൽ മാത്രം `Clone` നടപ്പാക്കുന്നു: ഇൻലൈൻ പേലോഡ് ബൈറ്റ്-ബൈറ്റ് കോപ്പി, സ്ഥിര പേലോഡ് പങ്കിടൽ, പങ്കിട്ട ബ്ലോക്കിന്റെ റിഫറൻസ് കൗണ്ട് ഒന്ന് കൂട്ടുന്നു.

- `new` / `from_static`: empty value-ന് allocation ഇല്ല; static payload copy ചെയ്യില്ല.
- `copy_from_slice`: പേലോഡ് ഇൻലൈൻ മൂല്യത്തിലോ സാധാരണ പങ്കിട്ട ബ്ലോക്കിലോ കോപ്പി ചെയ്യുന്നു.
- `from_vec`: `INLINE_CAP` വരെയുള്ള പേലോഡ് ഇൻലൈൻ കോപ്പി; കൂടുതലുള്ള പേലോഡ് `Vec`-ന്റെ ഹീപ്പ് ഏലോക്കേഷൻ നേരിട്ട് ഏറ്റെടുക്കുന്നു, കോപ്പിയോ റീ-ഏലോക്കേഷനും ഇല്ല; ഖാലി വെക്ടർ സാധാരണ കോപ്പിയിൽ കൈലേക്കുന്നു, സ്വയം ഫ്രീ.
- `len` / `is_empty` / `as_slice`: visible bytes.
- `slice`: inline payload പുതിയ inline value-യിൽ copy; static & shared block zero-copy share; shared block-ൽ ആദ്യം +1 ചെയ്ത് pointer advance.
- `split_to` / `split_off`: നിർദ്ദിഷ്ട position-ൽ visible bytes രണ്ടാക്കി split; shared block reference +1 & pointer move; inline payload in-place copy.
- `try_into_mut`: പേലോഡ് സാധാരണ പങ്കിട്ട ബ്ലോക്കോ ഡിറ്റാച്ച്ഡ് ഹെഡർ ബ്ലോക്കോ ആയി `ref_cnt == 1` ആയിരിക്കുമ്പോഴേ സഫലമാകുന്നത്; ഇൻലൈൻ, സ്ഥിരം, മറ്റ് ഓണറർമാർ ഇപ്പോഴും ഉള്ളതും, പൂൾഡ് ബ്ലോക്കുകളും അതേപടി തിരികെ. ഡിറ്റാച്ച്ഡ് ഹെഡർ ബ്ലോക്ക് ഹെഡറും വിടുന്നു, പ്രദേശ ഫോർവ്വേഡ്-വും കപ്പാസിറ്റിയും ഉപയോഗിച്ച് ഹെഡർ-മുക്ത എഴുതാവുന്ന ബഫർ ആയി തിരികെ. സഫലതയിൽ `len > 0` ആണെങ്കിൽ `ptr` മുതൽ ബ്ലോക്കിന്റെ അന്ത്യം വരെ എഴുതാം, `len == 0` ആണെങ്കിൽ പ്രിവ് ഫോർവ് റൈറ്റ്-വേ നേരിട്ട് റീക്ലേം.

`LocalBuf`-ന്റെ `IoBuf::into_raw` non-empty inline payload-നെ shared block-ൽ promote ചെയ്യുന്നു; token നീക്കം ചെയ്താൽ kernel-ലേക്ക് handed over address invalidate ആകില്ല; empty inline-ന് zero-length dangling address return. Token `LocalRaw` original value-ന്റെ full hold; `from_raw` direct take back.

`LocalBufMut`-ന് ഇൻലൈൻ പാത്ത് ഇല്ല, `Clone` നടപ്പാക്കുന്നില്ല: `cap > 0` ആയിരിക്കുമ്പോൾ `with_cap` കൃത്യം `cap` ബൈറ്റുകളുടെ ഹെഡർ-മുക്ത റോ ബ്ലോക്ക് നേരിട്ട് ഏലോക്കേറ്, ഏതെങ്കിലും ഹെഡറും കൂട്ടിച്ചേർക്കാതെ, അതിനാൽ 4 KiB റിക്കോർഡ് അലോക്കേറ്ററുടെ 4 KiB സൈസ് ക്ലാസ്-ൽ കൃത്യമായി പതിയുന്നു; `cap == 0` `new`- പോലെ ഏലോക്കേഷൻ ഇല്ല. പ്രത്യേക ഡിസ്ട്രക്ടർ റോ ബ്ലോക്ക് നേരിട്ട് ഫ്രീ ചെയ്യുന്നു.

- `len` / `cap` / `is_empty` / `remaining_mut`: visible length, capacity, empty check, remaining writable.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: visible bytes read/write & length adjust; `set_len` `unsafe`.
- `clear`: എല്ലാ ബൈറ്റുകളും ഒളിക്കുന്നു, ഒരൊറ്റ ഓണറർ ആയിരിക്കുമ്പോൾ ബ്ലോക്കിന്റെ തുടക്കത്തിലെ സ്വതന്ത്ര പ്രിവ് ഫോർവ് റൈറ്റ്-വേ കപ്പാസിറ്റിയിലേക്ക് തിരികെ കണക്കാക്കുന്നു; ഡിറ്റാച്ച്ഡ് ഹെഡർ ബ്ലോക്ക് ഹെഡർ വിടുന്നു, ഹെഡർ-മുക്ത അവസ്ഥയിലേക്ക് തിരികെ.
- `reserve`: ബാക്കി കപ്പാസിറ്റി മതിയാണെങ്കിൽ ഏലോക്കേഷൻ ഇല്ല; ഒരൊറ്റ ഓണറർ ആയിരിക്കും എല്ലാ ബ്ലോക്കും മതിയാണെങ്കിൽ പ്രിവ് ഫോർവ് റൈറ്റ്-വേ ബ്ലോക്കിന്റെ തുടക്കത്തിലേക്ക് മാറ്റി റീക്ലേം ചെയ്യുന്നു; അല്ലെങ്കിൽ പുതിയ റോ ബ്ലോക്ക് ഏലോക്കേറ്, കപ്പാസിറ്റി `len + additional`, `GROW_MIN` (64), പഴയ കപ്പാസിറ്റിയിന്റെ രണ്ടിന്റെ മൂന്നും തമ്മിലെ ഏറ്റവും വലുതെടുക്കുന്നു, പിന്നെ പ്രിവ് ഫോർവ് റൈറ്റ്-വേ കോപ്പി ചെയ്യുന്നു.
- `put_slice` / `put_u8`: ആദ്യം space ensure ചെയ്ത് append.
- `split_to_frozen` / `freeze`: ആദ്യത്തെ `at` ബൈറ്റുകളോ മുഴുവൻ വേർ-വേറായോ റീഡ്-ഓൺലി `LocalBuf`- ആയി ഫ്രീസ് ചെയ്യുന്നു, മിറ്റബിൾ മൂല്യവുമായി ഒരേ ബ്ലോക്ക് പങ്കിടുന്നു സ്കോപ്പുകൾ ഒന്നിക്കുന്നില്ല; ഹെഡർ-മുക്ത ബ്ലോക്ക് ആദ്യമായുള്ള പങ്കിടൽ ഡിറ്റാച്ച്ഡ് ഹെഡർ കൂട്ടിച്ചേർക്കുന്നു, `freeze` `INLINE_CAP` വരെയുള്ള പേലോഡ് ഇൻലൈൻ കോപ്പിയിലേക്ക് മാറ്റി റോ ബ്ലോക്ക് ഫ്രീ ചെയ്യുന്നു.

`LocalMutRaw` kernel-ലേക്കുള്ള token; `LocalBufMut`-ന്റെ `into_raw` visible prefix handover; `into_raw_mut` മുഴുവൻ capacity handover.

### Page Block Pool

`SizeClass` पाञ्च block size tiers; `CLASS_CNT` = 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` respectively 1, 2, 4, 16, 64 KB.
- `block_per_arena`: ആദ്യ മൂന്ന് tiers-ന് per page block arena 64 blocks; `K16`-ന് 32; `K64`-ന് 16.
- `arena_byte_len`: block size × block count; always 4KB-ന്റെ integer multiple.
- `for_size`: ആ സൈസ് fit ചെയ്യാൻ ചെറിയത് tier; zero അല്ലെങ്കിൽ 64 KB-ക്കു മുകളിൽ `None` return.

`PoolCfg` reclamation policy detail; `new` default-ൽ page block arenas hold ചെയ്യില്ല; two consecutive idle ticks ശേഷം reclaim.

- `with_min_keep_arena` / `min_keep_arena`: foreach tier-ൽ idle-ൽ minimum page block arenas hold.
- `with_idle_tick_min` / `idle_tick_min`: consecutive idle ticks എത്ര കഴിഞ്ഞു ആയിക്കൊണ്ടിരിക്കണം reclaim permit.

`BufPool` ഒരു റിട്ടേഴ്-ലിൽ അഞ്ച് ഘട്ടം പേജ്-സ്ലബ് മേഖലകൾ പിടിച്ചുവെക്കുന്നു, ഓരോ പേജ്-സ്ലബ് മേഖലയും നേരിട്ട് ഹോസ്റ്റ്-ലേയർ-ൽ-മപ്പ് ചെയ്യുന്നു, ബ്ലോക്ക് സറ്റസ് `u64` ബിറ്റ്-മാപ്പിൽ പാക്ക് ചെയ്യുന്നു: ആദ്യ 64 പേജ്-സ്ലബ് മേഖലകളുടെ അധിവേൽപ്പിതാവിത ബിറ്റ് ബക്കറ്റിൽ ഇൻലൈൻ ചെയ്തിരിക്കുന്നു, കൂടുതലുള്ളവ സപ്ലിമെന്റി ബിറ്റ്-മാപ്പിൽ. അലോക്കേഷനും റിട്ടേണും ഇൻലൈൻ ഹോട്ട്-പാത്-മാണ്; റിട്ടേണിൽ പേജ്-സ്ലബ് മേഖല പൂർണ്ണമായി നിറഞ്ഞിരുന്നതൽ നിന്ന് അധിവേൽപ്പിതാവിത ബ്ലോക്ക് ഉണ്ടായി മാറുമ്പോൾ മാത്രം അധിവേൽപ്പിതാവിത ബിറ്റ് റൈറ്റ് ചെയ്യുന്നു, മറ്റുള്ള സാഹചരങ്ങളിൽ ബിറ്റ്-മാപ്പിനെ തൊടുന്നില്ല. ബക്കറ്റ് സറ്റസ് `UnsafeCell`-ൽ, ഓരോ ഓപ്പറേഷനും ഒരേ കോൾ-യ്ക്കുള്ളിൽ ഒരിക്കൽ മാത്രം എക്സ്ക്ലൂസീവ് ബോർ എടുത്ത് ഉടൻ അവസാനിപ്പിക്കുന്നു, ബോർ-കോൺഫ്ലിക്ടും ഉണ്ടാകുന്നില്ല, `RefCell`-ന്റെ റൺ-ടൈം ചെക്കും ഇല്ല; `handle_cnt` സ്ട്രക്ചറിന്റെ ആദ്യ ഫീൽഡിൽ വെക്കുന്നു, `Rc` കൗണ്ടും ആദ്യ ബക്കറ്റിന്റെ ഹോട്ട് ഫീൽഡും ആദ്യ കേച്ച്-ലൈൻ പങ്കിടുന്നു, റിട്ടേണ പാത് ആദ്യം അത് റിഡ് ചെയ്തതിനുശേഷം അധിവേൽപ്പിതാവിത സറ്റസ് തൊടണോ എന്ന് തീരുമാനിക്കുന്നു.

- `new` / `with_cfg` / `cfg`: pool create & policy read/set.
- `alloc` / `alloc_for`: നിർദ്ദിഷ്ട tier-ന്റെ അല്ലെങ്കിൽ minimum fit ചെയ്യാൻ സാധ്യതയുള്ള സൈസ്-ന്റെ block borrow; രണ്ടാമത്തെത് zero & oversized-ന് `None` return.
- `trim_idle_rss`: monotonically increasing nanosecond reading receive; integer EWMA-ൽ high watermark estimate; idle page block arenas unmap അല്ലെങ്കിൽ resident pages in-place discard; reclaimed count return.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: active blocks, mapped page block arenas, mapped bytes count.
- Clone handle count +1 മാത്രം; last handle release ചെയ്യുമ്പോൾ, fully idle arenas instant unmap; busy arenas last block return ചെയ്യുമ്പോൾ self release.
- `ReclaimHook` implement; `on_reclaim` `trim_idle_rss`-ലേക്ക് forward.

`PooledBuf` borrowed writable block; drop, freeze, അല്ലെങ്കിൽ token release - എല്ലാം block-നെ page block arena-യിൽ തിരികെ നൽകുന്നു.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: visible length, block size, tier, length adjust.
- `as_slice` / `as_mut_slice` / `set_len`: visible bytes & `unsafe` length adjust.
- `freeze`: visible bytes `LocalBuf`-യിൽ freeze; header-ൽ custom deallocate callback ഉള്ള block header-ലേക്ക് replace; pool handles എല്ലാം release ചെയ്താലും, last view drop ചെയ്യുമ്പോൾ block correct page block arena-യിൽ തിരികെ നൽകുന്നു; empty value direct return.
- `IoBuf`, `IoBufMut`, `SetLen` implement; token `PooledRaw` മുഴുവൻ block hold.

### Combinators

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt`, `WriteAtRentExt` corresponding streams-ന് auto implement; native `impl Future` return; boxing ഇല്ല.

- `read_exact`: `0..buf_cap()` നിറക്കുന്നവരെ വായിക്കുന്നു; ആദ്യ റൗഡിൽ ബഫർ നേരിട്ട് സ്ട്രീമിൽ നൽകുന്നു `Slice` റപ്പ് ഇല്ലാതെ, നിറഞ്ഞാൽ ഉടൻ തിരികെ, പാർഷ്യൽ റിഡ് അല്ലെങ്കിൽ `Interrupted` ആയിരിക്കുമ്പോൾ മാത്രം കണ്ടിനേഷൻ ലൂപ്പിൽ; കപ്പാസിറ്റി പൂജ്യമാണെങ്കിൽ നേരിട്ട് സഫലം, `u32::MAX` കവർന്നാൽ സമർപ്പണത്തിന് മുൻപ് നേരിട്ട് നിരസിക്കുന്നു; സോഴ്സ് മുൻപ് അവസാനിച്ചാൽ `UnexpectedEof`, സ്ട്രീം ബഫർ ചെറുതാക്കിയാൽ `InvalidData`.
- `write_all`: മുഴുവൻ ഇനീഷ്യലൈസ്ഡ് പ്രിവ് ഫോർവ് റൈറ്റ്-വേ എഴുതുന്നു; ആദ്യ റൗഡിൽ ഇതേപോലെ ബഫർ നേരിട്ട് സമർപ്പിക്കുന്നു, ഒറ്റ റൗണ്ടിൽ എഴുതാൻ കഴിഞ്ഞാൽ തിരികെ; റിസീവർ ഒരു ബൈറ്റ് പോലും ഏറ്റുവാങ്ങാതിങ്ങിയാൽ `WriteZero`.
- `write_vec_all`: `total_len` അനുസരിച്ച് മുഴുവൻ vector write; partial write ശേഷം internal cursor accepted bytes hide, അടുത്ത round-ൽ correct position-ൽ നിന്ന് തുടരുന്നു.
- `read_exact_at`: `&self` ഉപയോഗിച്ച് `off` മുതൽ sequential positioned read; offset progress അനുസരിച്ച് advance; offset sum `u64`-ക്ക് മുകളിൽ `BufError::OffsetOverflow`.
- `write_all_at`: `&mut self` ഉപയോഗിച്ച് exclusive positioned write; same handle-ൽ write interleaving ഒഴിവാക്കുന്നു.

foreach method-ൽ error വരുമ്പോൾ buffer error-മായി കൂടി return.

### Managed Copy

`copy_managed` ഉം `copy_managed_pooled`-ഉം managed reader-ന്റെ foreach borrowed window-നെ writer-ലേക്ക് write ചെയ്യുന്നു; window-നെ ആദ്യം staging-ലേക്ക് copy, ശേഷം `consume` retire, അതിനു ശേഷം write submit; അതുകൊണ്ട് writer reader-ന്റെ ring buffer borrow ചെയ്യില്ല.

- `copy_managed`: ആദ്യ റൗണ്ട് കൃത്യം 64 KiB ഹെഡർ-മുക്ത `LocalBufMut` ഷെഡ്ജിംഗ് ആയി ഏലോക്കേറ്, അതിനുശേഷം ഓരോ റൗണ്ടിലും `clear` നുപി `put_slice`.
- `copy_managed_pooled`: ആദ്യ round-ൽ window size അനുസരിച്ച് pool-ൽ minimum fit ചെയ്യാൻ സാധ്യതയുള്ള block; window grow ചെയ്താൽ maximum `K64` വരെ; എല്ലാ tiers-ഉം beyond `InvalidInput`; staging block pool-ൽ നിന്ന്; failure അല്ലെങ്കിൽ cancellation-ൽ direct return.
- രണ്ടും writer accept ചെയ്ത total bytes count return; count `u64`-ക്ക് മുകളിൽ `InvalidData`.

രണ്ടും-യിൽ വ്യത്സരം staging source-ൽ മാത്രം: ആദ്യത്തെത് own heap block; രണ്ടാമത്തെത് pool block reuse.

### Optional Byte Handles

Optional `bytes` dependency enable ചെയ്താൽ, `ByteBuf` immutable `Bytes` wrap; `ByteBufMut` `BytesMut` wrap; രണ്ടും `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`; `Bytes`-മായി bidirectional conversion; `IoBuf` implement; token `Bytes` തന്നെ.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut`, `SetLen` implement; writable address മുഴുവൻ capacity cover ചെയ്യുന്നു.

### Errors

`BufError`-ൽ `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }`, `OffsetOverflow { off, delta }` മൂന്ന് variants; `io::Error`-ലേക്ക് convert ചെയ്യുമ്പോൾ unified `InvalidInput`-ലേക്ക് map.
