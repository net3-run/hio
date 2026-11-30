[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio ৰাণ্টাইমৰ বফাৰ ভিত্তি স্তৰ, এ-কৰা ইভেণ্ট লুপৰ বাবে সমৰাজিত সংৰক্ষণ, সংক্ষিপ্ত দৃশ্য, অ-পৰমাণু স্থানীয় মালিকত্ব, পৃষ্ঠ-সমৰাজিত পৃষ্ঠ-ব্লক গৰাহ, আৰু বক্স-বিহীন পঠন-লিখন কম্বাইনাৰ প্ৰদান কৰে।

সম্পূৰ্ণকৰ্মী পঠন-লিখন কল-বোৰত কেৰনেলে বফাৰ ধৰি ৰখাৰ সময়ত ইউজাৰ-স্থিতিয়ে একক পইণ্টাৰ নাৰাখে; ঘূৰি আহোঁতে বফাৰ পূৰ্বৰ দৰেই ফিৰাই দিয়া হয়। `hio_buf`-ই এই সীমাবোৰ প্ৰকাৰৰ ভিতৰত স্ফটিকৃত কৰে: িপছদ্ৰাজত ঠিকনা স্থিৰ, মালিকত্ব গোটেইটাই হস্তান্তৰ কৰি পুনৰ গঠন কৰা হয়, ব্যর্থতা বা বাতিলকৰণত কোনো বণ্টন লিক নহয়।

## মূল বৈশিষ্ট্য

- হস্তান্তৰত কোনো এলিয়েছ নাথাকে: ট'কেনে গোটেই ব্লকৰ মালিকত্ব ধৰি ৰাখে, কেৰনেল ব্যৱহাৰৰ সময়ত কোনো ভ্ৰাম্যমান সূচক নাথাকে।
- ঠিকনা স্থিৰ: ইনলাইন পেলোড কেৰনেললৈ দিয়াৰ আগতে সংয়ুক ব্লকলৈ উন্নীত কৰা হয়, ট'কেন সৰ্গনিয়ালে পইণ্টাৰ অকাৰ্যকৰী নহয়।
- সংক্ষিপ্ত দৃশ্য: অফছেট `u32`-ত সংৰক্ষণ কৰা হয়, পুনৰ স্লাইচিং-ত আৰু বণ্টন লাগে নহয়।
- অ-পৰমাণু গণনা: একক কৰাত সাধাৰণ সংখ্যাই মালিক সংখ্যা ৰাখে, পৰমাণু নিৰ্দেশনা পৰিহাৰ কৰা হয়।
- গৰাহ-জিৰো-কপি: ফ্ৰিজ কৰলে মাত্ৰ মালিকত্ব হস্তান্তৰ হয়, ব্লক শেষ দৃশ্যমুক্ত কৰাত ঘূৰি ফিৰি দিয়া হয়।
- শূন্য-কালীন পুনৰুদ্ধাৰ: সক্ৰিয় উচ্চ-পানীৰ পাতনি অনুসৰি মাপিং খোৱাবলৈ নাইবা স্থানত নিৰৱচ্ছিয় পৃষ্ঠ হেঁচোৱাটো স্থিৰ কৰা হয়।
- ব্যর্থতাত বফাৰ নাওঁপা যায়: কম্বাইনাৰে ভুল-সহ বফাৰ একত্ৰিত ফিৰাই দিয়ে।
- বাছনিৰ `bytes`: `Bytes` আৰু `BytesMut` ৰ মেলুৱাক প্ৰদান কৰে।

## ফাইল পৰিৱিৱৰ্তন

- `src/lib.rs`: ম'ডুল নিৰ্গমন, সকলো পাব্লিক প্ৰকাৰ crate-ৰ মূলৰ পৰা প্ৰৱেশ কৰা হয়।
- `src/error.rs`: `BufError` আৰু `io::Error`-লৈ ৰূপান্তৰ।
- `src/sys.rs`: প্ৰাইভেট চিষ্টেম কল, বৃহৎ পৃষ্ঠ সূচনা, পৃষ্ঠ-ব্লক মাপিং আৰু মুক্তি, নিৰৱচ্ছিয় পৃষ্ঠ বৰ্জন।
- `src/raw.rs`: `IoPair`, আৰু বাছনিৰ `bytes` নিৰ্ভৰতাৰ তলত `ByteBuf` আৰু `ByteBufMut`।
- `src/aligned.rs`: `ALIGN_4K` আৰু `AlignedBuf`।
- `src/slice.rs`: `Slice` আৰু পঠন-লিখন দুফালৰ স্লাইচিং প্ৰসাৰণ ট্ৰাইট `IoBufExt`, `IoBufMutExt`।
- `src/local.rs`: `LocalBuf`, `LocalBufMut` আৰু ট'কেন `LocalRaw`, `LocalMutRaw`।
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` আৰু `CLASS_CNT`।
- `src/comb.rs`: চাৰিটা কম্বাইনাৰ ট্ৰাইট, আৰু `copy_managed` আৰু `copy_managed_pooled`।
- `examples/buf_basic.rs`: সম্পূৰ্ণ চলাদৰ্শন।

## ব্যৱহাৰ আৰু ইণ্টাফেচ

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

সম্পূৰ্ণ চলাদৰ্শন [examples/buf_basic.rs](../../examples/buf_basic.rs)-ত দিয়া আছে।

## ইণ্টাফেচ

### সমৰাজিত সংৰক্ষণ

`AlignedBuf`-ৰ আৰম্ভ ঠিকনা `ALIGN_4K` (4096 বাইট)-ৰ অনুসৰি সমৰাজিত, স্ট্ৰাক্টাৰটো 24 বাইট লয়, প্ৰত্যক্ষ পঠন-লিখনৰ বাবে; ই গোটেই ব্লক বণ্টন এককভাৱে ধৰে, থ্ৰেড-পাৰ সৰ্গনিয়িব পাৰে, কিন্তু লিখনযোগ্য বাইট সংয়ুক নকৰে।

- `try_with_cap` / `with_cap`: `cap` বাইট বণ্টন কৰে, দৃশ্যমান দৈৰ্ঘ্য শূন্য; লে-আউট প্ৰকাশ কৰিব নোৱাৰা ক্ষেত্ৰত আগটো `BufError::CapOverflow` ঘূৰাই দিয়ে, পিছটো পোনপটীয়াকৈ পানিক হ'য়।
- `with_zeroed`: `cap` বাইট বণ্টন কৰি শূন্য প্ৰাৰম্ভণ কৰে, দৃশ্যমান দৈৰ্ঘ্য ধৰণশক্তিৰ সমান।
- `from_slice`: বণ্টন কৰি `src` কপি কৰে, দৃশ্যমান দৈৰ্ঘ্য ছ্লিচৰ দৈৰ্ঘ্যৰ সমান।
- `cap` / `len` / `is_empty`: ধৰণশক্তি, দৃশ্যমান দৈৰ্ঘ্য আৰু খালী পৰীক্ষা।
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: প্ৰথম বাইটৰ ঠিকনা আৰু দৃশ্যমান পূৰ্ভাগ।
- `clear` / `truncate` / `set_len`: সকলো বাইট লুকোৱা, কাটি পেলাওৱা, দৃশ্যমান দৈৰ্ঘ্য সজোৱা; `set_len` `unsafe`, ধৰণশক্তিৰ ওপৰত গ'লে ধৰণশক্তিৰ তললৈ কাটি পেলায়।
- `hint_hugepage`: কেৰনেলক বৃহৎ পৃষ্ঠে এই বণ্টন সাপ'ৰ্ট কৰিবলৈ অনুৰোধ কৰে, `false` মানে অসমৰ্থ, অস্বীকৃত বা সূচনা কৰিবলগীয়া বাইট নাই।

খালী মানত ঠিকনা `ALIGN_4K` থকা ভ্ৰাম্যমান পইণ্টাৰ ব্যৱহাৰ কৰে, শূন্য-দৈৰ্ঘ্য ছ্লিচ তথাপি আইনত; `Deref`, `AsRef` আৰু `AsMut` সকলো দৃশ্যমান পূৰ্ভাগলৈ সূচি কৰে। `IoBuf` ট'কেন হ'ল ঠিকনা, ধৰণশক্তি আৰু দৈৰ্ঘ্য, `IoBufMut`-এ ইয়াৰ বাৰ্ত গোটেই ধৰণশক্তি কেৰনেললৈ হস্তান্তৰ কৰে।

### সংক্ষিপ্ত দৃশ্য

`Slice<B>`-এ তলৰ বফাৰৰ ওপৰত `start..end` ৰাখে, দুটা অফছেট `u32`-ত চূৰ্বকৰণ কৰা হয়, `Slice<Vec<u8>>` ঠিক 32 বাইট, পুনৰ স্লাইচ কৰাত বণ্টন নহয়।

- `Slice::new` / `new_mut`: ক্ৰমে প্ৰাৰম্ভিত পূৰ্ভাগ আৰু লিখনযোগ্য ধৰণশক্তি অনুসৰি পৰিসৰ পৰীক্ষা কৰে; সীমাৰ বাহিৰত `BufError::SliceOutOfBound` ঘূৰাই দিয়ে, শেষ অফছেট `u32`-ত নাফুটালে `CapOverflow` ঘূৰাই দিয়ে।
- `into_inner` / `as_inner` / `as_inner_mut`: মালিক উঠাই ল'বা বা কৰি ল'বা, পিছৰ দুটা দৃশ্যৰ পৰা ওল'নি যায়।
- `start` / `end` / `range`: দৃশ্যটো তলৰ বফাৰত প্ৰকৃত অফছেট।
- `sub_slice` / `sub_slice_mut` / `flatten`: আৰু স্লাইচ কৰা, বা দুটা দৃশ্যৰ স্তৰ এটা কৰি একীভূত কৰা।
- `IoBufExt::try_slice` / `slice`: প্ৰতিটো পঠন-মাত্ৰ বফাৰৰ বাবে দৃশ্য নিষ্কাষণ কৰা, `slice`-এ সীমাৰ বাহিৰত পানিক হ'য়।
- `IoBufMutExt::try_slice_mut` / `slice_mut`: প্ৰতিটো লিখনযোগ্য বফাৰৰ বাবে লিখনযোগ্য দৃশ্য নিষ্কাষণ কৰা।

`Slice`-এ `IoBuf`, `IoBufMut` আৰু `SetLen` বাস্তবায়ন কৰে: ভাঙোঁতে তলৰ ঠিকনাক দৃশ্যমান আৰম্ভলৈ সৰ্গনিয়ান কৰা হয়, ট'কেনে গোটেই ব্লক বণ্টন ধৰে, পুনৰ্নিৰ্মাণ কৰাত ট'কেনৰ ওপৰত একে দৃশ্য গঠন কৰা হয়।

### দ্বৈ-শৃংখল ভেক্টৰ

`IoPair<A, B>` দুটা বফাৰৰ দ্বয়ক, ঘূৰ্ণি সকলোখালেই, এটা কলত দুটা শৃংখল দাখিল কৰিব পাৰি।

- `new` / `into_inner`: দুটা মালিকৰ মেলুৱাক আৰু উঠাই ল'ব।
- `IoVecBuf`: `vec_len` সৰ্বদা 2, `total_len` দুটা প্ৰাৰম্ভিত দৈৰ্ঘ্যৰ যোগফল, `into_raw_vec` সৰ্বাধিক দুটা তালিকা লিখে।
- `IoVecBufMut`: `total_cap` দুটা ধৰণশক্তিৰ যোগফল, `into_raw_mut_vec` সৰ্বাধিক দুটা লিখনযোগ্য তালিকা লিখে, `set_vec_len` আগতে প্ৰথম শৃংখল পূৰি, পিছত দ্বিতীয় শৃংখল বণ্টন কৰে।

প্ৰথম বফাৰ ভাঙোঁতে প্ৰথমে ৰক্ষকই ট'কেন ধৰে, দ্বিতীয় ভাঙোঁতে পানিক হ'লে ৰক্ষকে প্ৰথমটো পুনৰুদ্ধাৰ কৰে, ন লিক, ন পুনৰায় মুক্তি।

### স্থানীয় মালিকত্ব

`LocalBuf` আৰু `LocalBufMut` মাত্ৰ এটা কৰালৈকে, ৰেফাৰেঞ্চ গণনা `Cell<u32>`-ত ৰখা হয়, প্ৰকাৰটো `Send` নহয় `Sync`ও নহয়।

`LocalBuf`-ত তিনি প্ৰকাৰৰ সংৰক্ষণ ধৰ্ম আছে: ২৩ বাইট (`INLINE_CAP`) তকৈ বেছি নহয় পেলডক ভেলুৰ ভিতৰত ৰখা হয়; ষ্টেটিক পেলড `&'static [u8]` ব'ৰ কৰে; অধিক ডাঙৰ পেলডক শেয়াৰেড ব্লকত ৰখা হয়। শেয়াৰেড ব্লকৰ দুই প্ৰকাৰৰ হেডাৰ আছে: সাধাৰণ ব্লকে ১৬ বাইট `RcShared` আৰু পেলড একেটা এল'কেছনত ৰাখে; আলাদা হেডাৰ `DetachedShared` পৃথকেই এল'কেট কৰা হয়, যিয়ে এটা নিৰ্দিষ্ট সাইজৰ ৰাও ব্লকলৈ সূচি কৰে। কেৱল `LocalBuf`-এহে `Clone` ইমপ্লিমেন্ট কৰে: ইনলাইন পেলড বাইট-বাইট কপি হয়, ষ্টেটিক পেলড শেয়াৰ কৰা হয়, শেয়াৰেড ব্লকৰ ৰিফাৰেন্স কাউণ্ট এককৈ বাঢ়ে।

- `new` / `from_static`: খালী মানত বণ্টন নহয়, স্থিৰ পেলোড কপি নহয়।
- `copy_from_slice`: পেলডক ইনলাইন ভেলু অথবা সাধাৰণ শেয়াৰেড ব্লকত কপি কৰে।
- `from_vec`: `INLINE_CAP` তকৈ বেছি নহয় পেলডক ইনলাইন কপি কৰা হয়; অধিক ডাঙৰ পেলডে `Vec`-ৰ হীপ এল'কেছন পৰাই হেঁচলৈ লৈ কৰে, নকপি নকৰে, নপুনৰায় এল'কেট নকৰে; খালী ভেক্টৰ সাধাৰণ কপি বুলি চামেন কৰা হয় আৰু নিজে মুক্ত কৰে।
- `len` / `is_empty` / `as_slice`: দৃশ্যমান বাইট।
- `slice`: ইনলাইন পেলোড নতুন ইনলাইন মানত কপি কৰে; স্থিৰ আৰু সংয়ুক ব্লক জিৰো-কপিত সংয়ুক, সংয়ুক ব্লক আগতে +1 কৰি পিছত পইণ্টাৰ সৰ্গনিয়ান কৰে।
- `split_to` / `split_off`: নিৰ্দিষ্ট ঠাইত দৃশ্যমান বাইট দুতকৈ ভাগ কৰা হয়, সংয়ুক ব্লকত মাত্ৰ ৰেফাৰেঞ্চ +1 আৰু পইণ্টাৰ সৰ্গনিয়ান, ইনলাইন পেলোড স্থানত কপি।
- `try_into_mut`: কেৱল পেলড সাধাৰণ শেয়াৰেড ব্লক বা আলাদা হেডাৰ ব্লক হ'লে আৰু `ref_cnt == 1` হ'লেহে সফল হয়; ইনলাইন, ষ্টেটিক, আনু অন্যান্য মালিক থকা, আৰু পুুলেড ব্লক সকলো পূৰ্বৰ দৰেই পূৰি দিয়ে। আলাদা হেডাৰ ব্লকে একে সময়তে হেডাৰৰ পৰা বিচ্ছিন্ন হয়, প্ৰাৰম্ভিক ব্য়েছ ঔড্ডেশ আৰু ক্ষমতাৰ অনুসৰি হেডাৰবিহীন লেখা-যোগ্য বাফাৰ হিচাপে পুনৰুদ্ধাৰ হয়। সফল হ'লে `len > 0` হ'লে `ptr` ৰ পৰা ব্লকৰ শেষলৈকে লেখা যোগ্য, `len == 0` হ'লে সমূহ পুৰী মুক্ত কৰা হয়।

`LocalBuf`-ৰ `IoBuf::into_raw`-এ ন-খালী ইনলাইন পেলোড আগতে সংয়ুক ব্লকলৈ উন্নীত কৰে, ট'কেন সৰ্গনিয়ালে কেৰনেললৈ দিয়া ঠিকনা অকাৰ্যকৰী নহয়; খালী ইনলাইন দৈৰ্ঘ্য শূন্য ভ্ৰাম্যমান ঠিকনা ঘূৰাই দিয়ে। ট'কেন `LocalRaw`-এ মূল মান সম্পূৰ্ণকৈ ধৰে, `from_raw` পোনপটীয়াকৈ উঠাই লয়।

`LocalBufMut`-ত ইনলাইন পথ নাই, আৰু `Clone` ইমপ্লিমেন্ট নকৰে: `with_cap`-ত `cap > 0` হ'লে পোনপটীয়াকৈ নিৰ্দিষ্ট `cap` বাইটৰ হেডাৰবিহীন ৰাও ব্লক এল'কেট কৰা হয়, কোনো হেডাৰ যোগ নকৰা হয়, গতিকে 4 KiB চাহিদা পোনপটীয়াকৈ এল'কেটেৰৰ 4 KiB সাইজ ক্লাছত পতিত হয়; `cap == 0`-ত `new`-ৰ দৰে এল'কেছন নহয়। একান্ত মুক্তিকাৰকই ৰাও ব্লক পোনপটীয়াকৈ মুক্ত কৰে।

- `len` / `cap` / `is_empty` / `remaining_mut`: দৃশ্যমান দৈৰ্ঘ্য, ধৰণশক্তি, খালী পৰীক্ষা আৰু বাকী লিখনযোগ্য।
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: দৃশ্যমান বাইটৰ পঠন-লিখন আৰু দৈৰ্ঘ্য সজনিয়াৰ, `set_len` `unsafe`।
- `clear`: সকলো বাইট লুকাই দিয়ে, আৰু যি তা একমাত্ৰ মালিক হ'ল ব্লকৰ সূৰূততো খালী হৈ থকা সমূহক ক্ষমতাত পুনৰ গণনা কৰা হয়; আলাদা হেডাৰ ব্লকে একে সময়তে হেডাৰৰ পৰা বিচ্ছিন্ন হয়, হেডাৰবিহীন অৱস্থাত পুনৰুদ্ধাৰ হয়।
- `reserve`: বাকী ক্ষমতা যথেষ্ট হ'লে এল'কেছন নহয়; একমাত্ৰ মালিক আৰু পুৰা ব্লকৰ ক্ষমতা যথেষ্ট হ'লে সমূহক ব্লকৰ সূৰূতলৈ পুনৰ স্থানান্তৰ কৰি মুক্ত কৰা হয়; নহ'লে নতুন ৰাও ব্লক এল'কেট কৰা হয়, ক্ষমতা `len + additional`, `GROW_MIN` (64) আৰু পুৰণি ক্ষমতাৰ দ্বিগুণ—ইহঁতৰ সৰ্বোচ্চ ল'লে, তাৰ পিছত সমূহ কপি কৰা হয়।
- `put_slice` / `put_u8`: আগতে ঠাই নিশ্চিত কৰি পিছত যোগ কৰা হয়।
- `split_to_frozen` / `freeze`: প্ৰথম `at` বাইট বা পুৰা খণ্ডক পঢ়িবলৈহে `LocalBuf` হিচাপে নিষ্প্ৰাণ কৰা হয়, পৰিৱৰ্তনযোগ্য ৰাশিৰ সৈতে একে ব্লক শেয়াৰ কৰে আৰু পৰিসৰত অৱগত নহয়; হেডাৰবিহীন ব্লক প্ৰথম কৰণত শেয়াৰ কৰিলে আলাদা হেডাৰ যোগ কৰা হয়, `freeze`-ত `INLINE_CAP` তকৈ বেছি নহয় পেলডৰ বাবে ইনলাইন কপি কৰি ৰাও ব্লক মুক্ত কৰা হয়।

`LocalMutRaw` হ'ল কেৰনেললৈ দিয়া ট'কেন; `LocalBufMut`-ৰ `into_raw`-ই ইয়াৰ দৃশ্যমান পূৰ্ভাগ হস্তান্তৰ কৰে, `into_raw_mut`-ই গোটেই ধৰণশক্তি হস্তান্তৰ কৰে।

### পৃষ্ঠ-ব্লক গৰাহ

`SizeClass` হ'ল পাঁচটা ব্লক-আকাৰৰ শ্ৰেণী, `CLASS_CNT` হ'ল 5।

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` ক্ৰমে 1, 2, 4, 16 আৰু 64 KB।
- `block_per_arena`: আগৰ তিনিটা শ্ৰেণীত প্ৰতি পৃষ্ঠ-ব্লক অ'ৰেনত 64 ব্লক, `K16`-ত 32 ব্লক, `K64`-ত 16 ব্লক।
- `arena_byte_len`: ব্লক-আকাৰ × ব্লক-সংখ্যা, সদায় 4KB-ৰ পূৰ্ণ গুণিতক।
- `for_size`: সেই আকাৰ ধৰিব পৰা আটাইতকৈ সৰু শ্ৰেণী, শূন্য বা 64 KB-তকৈ ডাঙৰ হ'লে `None` ঘূৰাই দিয়ে।

`PoolCfg`-ই পুনৰুদ্ধাৰ নীতি বৰ্ণনা কৰে, `new`-ৰ মূলত পৃষ্ঠ-ব্লক অ'ৰেন ৰখা নহয়, দুটা ক্ৰমিক শূন্য কলক পিছত পুনৰুদ্ধাৰ হয়।

- `with_min_keep_arena` / `min_keep_arena`: প্ৰতি শ্ৰেণীৰ শূন্য-কালীনত কমতকৈ ৰখা পৃষ্ঠ-ব্লক অ'ৰেনৰ সংখ্যা।
- `with_idle_tick_min` / `idle_tick_min`: কত ক্ৰমিক শূন্য কলক পিছত পুনৰুদ্ধাৰ অনুমতি পায়।

`BufPool`-এ একক কোৰৰ ভিতৰত পাঁচ পৰ্যায়েণৰ পেজ ব্লক অঞ্চল ৰাখি দিয়ে, প্ৰতিটো পেজ ব্লক অঞ্চল পোনপটীয়াকৈ কেৰনেলৰ পৰা মেপ কৰা হয়, ব্লক অৱস্থা `u64` বিটম্যাপত চাপি ৰখা হয়: প্ৰথম ৬৪ টা পেজ ব্লক অঞ্চলৰ উপলব্ধ বিট টকীত ইনলাইন কৰা হয়, অধিকখিনি পূৰকৰি বিটম্যাপত ৰখা হয়। এল'কেছন আৰু প্ৰত্যাবৰ্তন ইনলাইন গাৰ্ম পথ; প্ৰত্যাবৰ্তনৰ সময়ত কেৱল পেজ ব্লক অঞ্চল পূৰণীয়স্তুৰ পৰা খালী ব্লক থকা অৱস্থালৈ সলনি হ'লেহে উপলব্ধ বিট লেখা হয়, বাকী অৱস্থাত বিটম্যাপ স্পৰ্শ নকৰা হয়। টকীৰ অৱস্থা `UnsafeCell`-ত ৰখা হয়, প্ৰতিটা কাৰ্যত একেটা কলৰ ভিতৰত এককৰূপে একক ব'ৰ' কৰি পোনপটীয়াকৈ শেষ কৰা হয়, কোনো ব'ৰ' দ্বন্দ্ব নহয়, `RefCell` ৰ ৰাণ্টাইম পৰীক্ষাৰ খৰচো নুখায়; `handle_cnt` স্টৰকচাৰৰ প্ৰথম ফীল্ডত ৰখা হয়, `Rc` গণনা আৰু প্ৰথম টকীৰ গাৰ্ম ফীল্ডৰ সৈতে প্ৰথম কেছ লাইন শেয়াৰ কৰে, প্ৰত্যাবৰ্তন পথে পোনপটীয়াকৈ ইয়াৰ পঢ়ে, তাৰ পিছত খালী অৱস্থা স্পৰ্শ কৰাৰ সিদ্ধান্ত লয়।

- `new` / `with_cfg` / `cfg`: গৰাহ সৃষ্টি কৰি নীতি পঢ়া বা নিৰ্ধাৰণ কৰা।
- `alloc` / `alloc_for`: নিৰ্দিষ্ট শ্ৰেণীৰ বা সৰ্বনিম্ন ধৰিব পৰা আকাৰৰ ব্লক কৰি দিয়া, পিছটোৱে শূন্য আৰু অতি-ডাঙৰ আকাৰত `None` ঘূৰাই দিয়ে।
- `trim_idle_rss`: একমূৰ্ত নান'চেকেণ্ড পঢ়া গ্ৰহণ কৰে, পূৰ্ণ-সংখ্যা-চিৰক পৰিভাৰিত ভ্ৰাম্যমান গড়ত উচ্চ-পানীৰ পাতনি আংকণ কৰে, শূন্য পৃষ্ঠ-ব্লক অ'ৰেনৰ মাপিং খোলাই নাইবা স্থানত নিৰৱচ্ছিয় পৃষ্ঠ বৰ্জন কৰে, পুনৰুদ্ধাৰ সংখ্যা ঘূৰাই দিয়ে।
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: সক্ৰিয় ব্লক, মাপিং পৃষ্ঠ-ব্লক অ'ৰেন আৰু মাপিং বাইট-সংখ্যা।
- ক্ল'ণিঙে মাত্ৰ হেণ্ডল গণনা বাঢ়ে; শেষ হেণ্ডল মুক্তি লেওঁতে সম্পূৰ্ণ শূন্য পৃষ্ঠ-ব্লক অ'ৰেন পোনপটীয়াকৈ আন-মাপিং কৰা হয়, ব্যস্ত অ'ৰেন শেষ ব্লক ঘূৰি আহিলে নিজেই মুক্তি লয়।
- `ReclaimHook` বাস্তবায়ন কৰে, `on_reclaim`-ই `trim_idle_rss`-লৈ প্ৰেৰণ কৰে।

`PooledBuf` হ'ল কৰি লোৱা লিখনযোগ্য ব্লক, ভাঙন, ফ্ৰিজ বা ট'কেন মুক্তি—কেইটোৱেই ব্লকক পৃষ্ঠ-ব্লক অ'ৰেনলৈ ঘূৰাই দিয়ে।

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: দৃশ্যমান দৈৰ্ঘ্য, ব্লক-আকাৰ, শ্ৰেণী আৰু দৈৰ্ঘ্য সজনিয়াৰ।
- `as_slice` / `as_mut_slice` / `set_len`: দৃশ্যমান বাইট আৰু `unsafe` দৈৰ্ঘ্য সজনিয়াৰ।
- `freeze`: দৃশ্যমান বাইটক `LocalBuf` হিচাপে ফ্ৰিজ কৰে, মূৰ কাস্টম মুক্তি কলবেক থকা ব্লক-মূৰে সলনি কৰা হয়; গৰাহৰ হেণ্ডল সকলো মুক্তি ল'লেও, শেষ দৃশ্যৰ ভাঙনত ব্লক শুদ্ধ পৃষ্ঠ-ব্লক অ'ৰেনলৈ ঘূৰাই দিয়া হয়, খালী মান পোনপটীয়াকৈ ঘূৰাই দিয়া হয়।
- `IoBuf`, `IoBufMut` আৰু `SetLen` বাস্তবায়ন কৰে; ট'কেন `PooledRaw`-ই গোটেই ব্লক ধৰে।

### কম্বাইনাৰ

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` আৰু `WriteAtRentExt` সকলো সংলগ্ন স্ট্ৰিমৰ বাবে স্বতঃস্ফূৰ্তে বাস্তবায়ন কৰে, প্ৰকৃত `impl Future` ঘূৰাই দিয়ে, বক্সিং নকৰে।

- `read_exact`: `0..buf_cap()` পূৰণ কৰে; প্ৰথম পথত বাফাৰ পোনপটীয়াকৈ স্ট্ৰিমলৈ দি `Slice` মেলা নকৰা হয়, পূৰণ হ'লে পুনৰ প্ৰতিষ্পত্তি কৰা হয়, কেৱল আংশিক পঢ়া বা `Interrupted` হ'লেহে পুনৰ আৰম্ভ চক্ৰত প্ৰৱেশ কৰা হয়; ক্ষমতা শূন্য হ'লে পোনপটীয়াকৈ সফল, `u32::MAX` তকৈ বেছি হ'লে প্ৰদানৰ আগতে বিতৰ্ক কৰা হয়; উৎস আগতেই শেষ হ'লে `UnexpectedEof` প্ৰতিশিপ্ত কৰা হয়, স্ট্ৰিমই বাফাৰ সৰু কৰিলে `InvalidData` প্ৰতিশিপ্ত কৰা হয়।
- `write_all`: পুৰা প্ৰাৰম্ভিক প্ৰিফিক্স লিখি দিয়ে; প্ৰথম পথত একেদৰে পোনপটীয়াকৈ বাফাৰ প্ৰদান কৰা হয়, এবাৰতে লিখি শেষ হ'লে পুনৰ প্ৰতিষ্পত্তি কৰা হয়; গ্ৰহীতাই এটা বাইটো গ্ৰহণ নকৰিলে `WriteZero` প্ৰতিশিপ্ত কৰা হয়।
- `write_vec_all`: `total_len` অনুসৰি গোটেই ভেক্টৰ লিখে, অংশ লিখনৰ পিছত ভিতৰৰ কাৰ্ছৰে গ্ৰহণ কৰা বাইট লুকায়, পৰৱৰ্তী পাকত শুদ্ধ ঠাইৰ পৰা আগবঢ়ায়।
- `read_exact_at`: `&self`-ৰে `off`-ৰ পৰা ক্ৰমিক পৰিচলিত পঠন, অফছেট অগ্ৰগতৰে আগুৱায়; অফছেট যোগফল `u64`-ৰ ওপৰত গ'লে `BufError::OffsetOverflow`।
- `write_all_at`: `&mut self`-ৰে একক পৰিচলিত লিখন, একে হেণ্ডলত লিখন পাৰ্শ্ব-মিশ্ৰণ পৰিহাৰ কৰে।

প্ৰতিটো পদ্ধতিৰ ভুল হ'লে বফাৰ ভুল-সহ ঘূৰাই দিয়া হয়।

### পৰিচালিত কপি

`copy_managed` আৰু `copy_managed_pooled`-ই পৰিচালিত ৰিডাৰেৰ প্ৰতি কৰিত উইণ্ড'ক উলিখি অ'ন্ধলত লিখে, উইণ্ড' আগতে তামত কপি কৰি, পিছত `consume`-ৰে পোহাৰ, তাৰ পিছত উলিখি অ'ন্ধললৈ দাখিল কৰে, সেয়ে উলিখি অ'ন্ধলে ৰিডাৰৰ ছক-বফাৰ কৰি নলয়।

- `copy_managed`: প্ৰথম পিৰেদত নিৰ্দিষ্ট 64 KB ৰ হেডাৰবিহীন `LocalBufMut` অস্থায়ী ৰাখি এল'কেট কৰা হয়, তাৰ পিছত প্ৰতি পিৰেদত `clear`-ৰ পিছত `put_slice` কৰা হয়।
- `copy_managed_pooled`: প্ৰথম পাকত উইণ্ড'ৰ আকাৰ অনুসৰি গৰাহৰ পৰা সৰ্বনিম্ন ধৰিব পৰা ব্লক লয়, উইণ্ড' ডাঙৰ হ'লে সৰ্বাধিক `K64`লৈ ওপৰে, সকলো শ্ৰেণীৰ ওপৰত গ'লে `InvalidInput`; তাম ব্লক গৰাহৰ পৰা আহে, ব্যর্থতা বা বাতিলকৰণত পোনপটীয়াকৈ ঘূৰাই দিয়া হয়।
- দুয়োটা-ই উলিখি অ'ন্ধলে গ্ৰহণ কৰা মুঠ বাইট ঘূৰাই দিয়ে, গণনা `u64`-ৰ ওপৰত গ'লে `InvalidData`।

দুটাৰ পাৰ্থক্য মাত্ৰ তামৰ উৎসত: আগটোৱে নিজৰ ৰাই ব্লক গঢ়ে, পিছটোৱে গৰাহ-ব্লক পুনঃব্যৱহাৰ কৰে।

### বাছনিৰ বাইট হেণ্ডল

বাছনিৰ `bytes` নিৰ্ভৰতা সক্ৰিয় কৰিলে, `ByteBuf`-ই অপৰিবৰ্তনীয় `Bytes` মেলে, `ByteBufMut`-ই `BytesMut` মেলে, দুয়ো `#[repr(transparent)]`।

- `ByteBuf`: `new`, `into_inner`, `as_inner`, আৰু `Bytes`-ৰ সৈতে দ্বি-মুখী ৰূপান্তৰ; `IoBuf` বাস্তবায়ন কৰে, ট'কেন মাত্ৰ `Bytes`।
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` আৰু `SetLen` বাস্তবায়ন কৰে, লিখনযোগ্য ঠিকনাই গোটেই ধৰণশক্তিৰ পৰিৱৰ্তন কৰে।

### ত্ৰুটি

`BufError`-ত `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` আৰু `OffsetOverflow { off, delta }` তিনিটা ভেৰিয়েণ্ট আছে, `io::Error`-লৈ ৰূপান্তৰ কৰাত সকলোৱে `InvalidInput`-লৈ ম্যাপ কৰা হয়।
