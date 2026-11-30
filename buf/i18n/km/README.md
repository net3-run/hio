[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

ជាន់មូលដ្ឋានប៊្លងក្នុងរបស់ hio runtime ផ្តល់ជូនការរក្សាទុករៀបចំតាមរន ទិដ្ឋភាពក្រឡង់ ម្ចាស់ភាពក្នុងក្រុមមិនអាតូម អាងក្រុមប្លែកទំព័ររៀបចំតាមទំព័រ និងកូមបីណេអ័រអាន/សរសេរមិនបិទកញ្ចប់ សម្រាប់វដ្តព្រឹត្តិការណ៍មួយកូរ។

ការអាន/សរសេរទម្រង់ពេញចេញ ខណៈខនកាន់កាប់ប៊្លងក្នុង ស្ថានភាពអ្នកប្រើមិនអាចទុកផ្ទាំងឯកទែនទេ ពេលត្រឡប់មកវិញក៏ត្រូវប្រទេសប៊្លងក្នុងមកវិញដូចដើម។ `hio_buf` ក្រុះក្រាំអំព្យាករណ៍ទាំងនេះទៅជាកម្មវិធី៖ អាសយដ្ឋានថេរក្នុងជីវិតក្រម ម្ចាស់ភាពប្រទេសទាំងមូលមុនពេលកសាងឡើងវិញ ការបរាជ័យឬការបោះបង់មិនធ្វើឱ្យបំណែងរំលាយទេ។

## មុខសម្បត្តិស្នូល

- ប្រទេសមិនទុកសំណព្យាយាម៖ ទូកែនកាន់កាប់ម្ចាស់ភាពក្រុមទាំងមូល ខណៈខនប្រើប្រាស់គ្មានសំណព្យាយាមរលោងទេ។
- អាសយដ្ឋានថេរ៖ ទិន្នន័យឯកសេរីត្រូវបានលើកឡើងទៅជាក្រុមចែករំលែកមុនពេលប្រទេសទៅខន ការផ្ទេរទូកែនមិនធ្វើឱ្យផ្ទាំងអសក្រិយាទេ។
- ទិដ្ឋភាពក្រឡង់៖ ការបម្រាស់រក្សាជា `u32` ការកាត់ចម្លងម្តងម្ដងមិនបំណែងរាល់ម្ដងទៀតទេ។
- ការរាប់មិនអាតូម៖ ក្នុងមួយកូរប្រើចំនួនគ្របគង់រក្សាចំនួនម្ចាស់ ខ្វះបញ្ជាអាតូម។
- អាងក្រុមដោយមិនចម្លងសូន្យ៖ ការកកិតគ្រាន់តែប្រទេសម្ចាស់ភាព ក្រុមត្រូវបានប្រទេសវិញនៅពេលទិដ្ឋភាពចុងក្រោយត្រូវបានបំភ្លេញ។
- ការទាញមកវិញពេលស្ងាត់៖ តាមទឹកខ្ពស់បំផុតដំណើរការ ចែងតើដោះសោយដំណាក់កាលឬបោះបង់ទំព័រនៅស្ថិតក្នុងកន្លែង។
- បរាជ័យមិនបាត់បង់ប៊្លងក្នុង៖ កូមបីណេអ័រប្រទេសកំហុសជាមួយប៊្លងក្នុងជាមួយគ្នា។
- ជ្រើសរើស `bytes`៖ ផ្តល់ការក្រុះក្រាំ `Bytes` និង `BytesMut`។

## រចនាសម្ព័ន្ធគ្រងឯកសារ

- `src/lib.rs`៖ ការចម្អែកម៉ូឌុល កម្មវិធីចំហទាំងអស់ត្រូវបាននាំចូលពីឫស crate។
- `src/error.rs`៖ `BufError` និងការបំប្លែងទៅ `io::Error`។
- `src/sys.rs`៖ ការប្រើប្រាស់ប្រព័ន្ធឯកជន ការប្រកាសទំព័រធំ ការដាក់និងការបំភ្លេញក្រុមទំព័រ និងការបោះបង់ទំព័រនៅស្ថិត។
- `src/raw.rs`៖ `IoPair` និង `ByteBuf` ជាមួយ `ByteBufMut` ក្រោមគម្រាម `bytes` ជ្រើសរើស។
- `src/aligned.rs`៖ `ALIGN_4K` និង `AlignedBuf`។
- `src/slice.rs`៖ `Slice` និងលក្ខណៈពង្រីកការកាត់ចម្លងសម្រាប់អាន/សរសេរ `IoBufExt` ជាមួយ `IoBufMutExt`។
- `src/local.rs`៖ `LocalBuf` ជាមួយ `LocalBufMut` និងទូកែន `LocalRaw` ជាមួយ `LocalMutRaw`។
- `src/pool.rs`៖ `BufPool` ជាមួយ `PoolCfg` ជាមួយ `PooledBuf` ជាមួយ `PooledRaw` ជាមួយ `SizeClass` និង `CLASS_CNT`។
- `src/comb.rs`៖ លក្ខណៈកូមបីណេអ័រ 4 ជាមួយ `copy_managed` និង `copy_managed_pooled`។
- `examples/buf_basic.rs`៖ ការបង្ហាញពេញលេញដែលអាចដំណើរការបាន។

## ការប្រើប្រាស់ និង ប្រអប់ស្ក្រី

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

ការបង្ហាញពេញលេញដែលអាចដំណើរការបាន ឃើញនៅ [examples/buf_basic.rs](../../examples/buf_basic.rs)។

## ប្រអប់ស្ក្រី

### ការរក្សាទុករៀបចំតាមរន

អាសយដ្ឋានដើម `AlignedBuf` បានរៀបចំតាមរន `ALIGN_4K` (4096 បៃ) ស្ថាប័នកាន់ 24 បៃ សម្រាប់អាន/សរសេរដោយផ្ទាល់ វាកាន់កាប់ការបំណែងទាំងមូលដោយឯករាជ្យ អាចផ្ទេរឆ្លងកាត់ធូរ ប៉ុន្តែមិនចែករំលែកបៃដែលអាចសរសេរបានទេ។

- `try_with_cap` / `with_cap`៖ បំណែង `cap` បៃ ប្រវែងដែលមើលឃើញស្មើសូន្យ នៅពេលលក្ខណៈមិនអាចបំប្រើបាន អ្នកមុនត្រឡប់ `BufError::CapOverflow` អ្នកក្រោយភ្លាមៗខក។
- `with_zeroed`៖ បំណែង `cap` បៃ និងបំលែងសូន្យ ប្រវែងដែលមើលឃើញស្មើសមត្ថភាព។
- `from_slice`៖ បំណែងនិងចម្លង `src` ប្រវែងដែលមើលឃើញស្មើប្រវែងកិរ៉ាក់។
- `cap` / `len` / `is_empty`៖ សមត្ថភាព ប្រវែងដែលមើលឃើញ និងការពិនិត្យទទេ។
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`៖ អាសយដ្ឋានបៃដើម និងមុខដែលមើលឃើញ។
- `clear` / `truncate` / `set_len`៖ លាក់បៃទាំងអស់ កាត់ និងកែប្រែប្រវែងដែលមើលឃើញ `set_len` គឺ `unsafe` ពេលលើសសមត្ថភាពកាត់ត្រឹមសមត្ថភាព។
- `hint_hugepage`៖ សុំខនឱ្យគាំទ្រការបំណែងនេះដោយទំព័រធំ `false` មានន័យថាមិនគាំទ្រ ត្រូវបានបដិសេធ ឬគ្មានបៃសម្រាប់ប្រកាស។

តម្លៃទទេប្រើផ្ទាំងរលោងមានអាសយដ្ឋាន `ALIGN_4K` កិរ៉ាក់ប្រវែងសូន្យនៅតែត្រឹមត្រូវ `Deref` `AsRef` និង `AsMut` ទាំងអស់ទាក់ទងទៅមុខដែលមើលឃើញ។ ទូកែន `IoBuf` គឺជាអាសយដ្ឋាន សមត្ថភាព និងប្រវែង `IoBufMut` បន្ថែមប្រទេសសមត្ថភាពទាំងមូលទៅខន។

### ទិដ្ឋភាពក្រឡង់

`Slice<B>` រក្សាទុក `start..end` លើប៊្លងក្នុងក្រោម ការបម្រាស់ទាំងពីរសង់ចូល `u32` `Slice<Vec<u8>>` ប្រហុយរវាស 32 បៃ ការកាត់ចម្លងម្តងទៀតមិនបំណែងទេ។

- `Slice::new` / `new_mut`៖ ពិនិត្យជួរដាច់ដោយមុខដែលបានបំលែង និងសមត្ថភាពសរសេរដាច់ដោយឡែក ក្រៅជួរត្រឡប់ `BufError::SliceOutOfBound` ការបម្រាស់ចុងដែលរត់ចូល `u32` មិនបានត្រឡប់ `CapOverflow`។
- `into_inner` / `as_inner` / `as_inner_mut`៖ ទាញមកវិញ ឬខ្ចីម្ចាស់ភាព អ្នកក្រោយប្រឡងចេញពីទិដ្ឋភាព។
- `start` / `end` / `range`៖ ការបម្រាស់ដាច់ដោយមិនអាស្រ័យលើប៊្លងក្នុងក្រោម។
- `sub_slice` / `sub_slice_mut` / `flatten`៖ បន្តកាត់ចម្លង ឬរួមបញ្ចូលជាន់ទិដ្ឋភាពពីរជារួមគ្នា។
- `IoBufExt::try_slice` / `slice`៖ កាត់ចម្លងទិដ្ឋភាពសម្រាប់ប៊្លងក្នុងអានដាច់ដោយឡែក `slice` ខកពេលក្រៅជួរ។
- `IoBufMutExt::try_slice_mut` / `slice_mut`៖ កាត់ចម្លងទិដ្ឋភាពសរសេរបានសម្រាប់ប៊្លងក្នុងសរសេរបានដាច់ដោយឡែក។

`Slice` បំពាក់ `IoBuf` `IoBufMut` និង `SetLen`៖ នៅពេលបំបែក ផ្ទេរអាសយដ្ឋានក្រោមទៅមុខដែលមើលឃើញ ទូកែនកាន់កាប់ការបំណែងទាំងមូល ពេលស្របមកវិញកសាងទិដ្ឋភាពដូចគ្នាតាមទូកែន។

### វ៉ិចត័រពីរផ្នែក

`IoPair<A, B>` គឺជាជុំពីរប៊្លងក្នុង វាលប្រាសាទ កិច្ចសន្យាមួយដងអាចប្រកាសផ្នែកពីរ។

- `new` / `into_inner`៖ ក្រុះក្រាំ និងទាញមកវិញម្ចាស់ភាពទាំងពីរ។
- `IoVecBuf`៖ `vec_len` តែង 2 `total_len` ជាផលបូកប្រវែងបំលែងទាំងពីរ `into_raw_vec` សរសេរច្រើនបំផុត 2 តារាង។
- `IoVecBufMut`៖ `total_cap` ជាផលបូកសមត្ថភាពទាំងពីរ `into_raw_mut_vec` សរសេរច្រើនបំផុត 2 តារាងសរសេរបាន `set_vec_len` បំពេញផ្នែកទីមុនជាមុនសិន បន្ទាប់មកបំណែងផ្នែកទីពីរ។

បន្ទាប់ពីបំបែកប៊្លងក្នុងទីមួយ ការពារកាន់កាប់ទូកែនជាមុនសិន ពេលបំបែកទីពីរខក ការពារស្របទីមួយមកវិញ មិនរំលាយក៏មិនបំភ្លេញពីរដងទេ។

### ម្ចាស់ភាពក្នុងក្រុម

`LocalBuf` និង `LocalBufMut` ជាម្ចាស់ភាពមួយកូរតែមួយ ចំនួនសំណព្យាយាមរក្សាទុកក្នុង `Cell<u32>` កម្មវិធីសម្គាល់ថាមិន `Send` ក៏មិន `Sync` ដែរ។

`LocalBuf` មានវិធីស្តុកទាំងបី៖ បរិមាណទិន្នន័យដែលមិនលើសពី 23 ប៊ាយ (`INLINE_CAP`) ដាក់ក្នុងតម្លៃ inline ផ្ទាល់ បរិមាណទិន្នន័យស្តាទិចខ្ចី `&'static [u8]` បរិមាណទិន្នន័យធំជាងនេះដាក់ក្នុងប្លុករួម។ ប្លុករួមមានក្បាលពីរប្រភេទ៖ ប្លុកធម្មតាដាក់ 16 ប៊ាយ `RcShared` ជាមួយបរិមាណទិន្នន័យក្នុងការចែកចាយតែមួយ ក្បាលដាច់ `DetachedShared` ចែកចាយដាច់ដោយឡែក បង្ហាញទៅប្លុក raw ដែលមានទំហំត្រឹមត្រូវ។ មានតែ `LocalBuf` បម្រើ `Clone`៖ បរិមាណទិន្នន័យ inline ចម្លង byte ដោយ byte បរិមាណទិន្នន័យស្តាទិចរួម ប្លុករួមបង្កើន ref count។

- `new` / `from_static`៖ តម្លៃទទេមិនបំណែងទេ ទិន្នន័យស្តាទិកមិនចម្លងទេ។
- `copy_from_slice`៖ ចម្លងបរិមាណទិន្នន័យចូលក្នុងតម្លៃ inline ឬប្លុករួមធម្មតា។
- `from_vec`៖ បរិមាណទិន្នន័យមិនលើស `INLINE_CAP` ចម្លង inline បរិមាណទិន្នន័យធំជាងនេះទទួលជំនួសការចែកចាយ heap របស់ `Vec` ដោយផ្ទាល់ មិនចម្លង មិនចែកចាយឡើងវិញ vector ទទេមាត់ត្រូវប្រើដូចការចម្លងធម្មតា ហើយ free ដោយខ្លួនឯង។
- `len` / `is_empty` / `as_slice`៖ បៃដែលមើលឃើញ។
- `slice`៖ ទិន្នន័យឯកសេរីចម្លងទៅជាតម្លៃឯកសេរីថ្មី ទិន្នន័យស្តាទិក និងក្រុមចែករំលែកចែករំលែកដោយមិនចម្លង ក្រុមចែករំលែកបូកមុនពេលផ្ទេរផ្ទាំង។
- `split_to` / `split_off`៖ បំបែកបៃដែលមើលឃើញជាពីរនៅទីតាំងកំណត់ ក្រុមចែករំលែកកាន់តែបូកសំណព្យាយាម និងផ្ទេរផ្ទាំង ទិន្នន័យឯកសេរីចម្លងក្នុងកន្លែង។
- `try_into_mut`៖ ជោគជ័យគ្រាន់តែពេលបរិមាណទិន្នន័យជាប្លុករួមធម្មតា ឬក្បាលដាច់ ហើយ `ref_cnt == 1` បរិមាណទិន្នន័យ inline ស្តាទិច នៅមានម្ចាស់ផ្សេងទៀត ព្រមទាំងប្លុក pooled ទាំងអស់ត្រឡប់ដូចដើម។ ក្បាលដាច់ដាច់ក្បាលដោយខ្លួនឯង ត្រឡប់ទៅជា buffer raw ដែលអាចសរសេរបានដោយ base address និង capacity ដើម។ ពេលជោគជ័យ `len > 0` ពី `ptr` ដល់ទីបញ្ចប់ប្លុកអាចសរសេរបាន `len == 0` ទទួលយក prefix ដោយផ្ទាល់។

`IoBuf::into_raw` របស់ `LocalBuf` លើកទិន្នន័យឯកសេរីមិនទទេទៅក្រុមចែករំលែកជាមុនសិន ការផ្ទេរទូកែនមិនធ្វើឱ្យអាសយដ្ឋានដែលប្រទេសទៅខនអសក្រិយាទេ ទិន្នន័យឯកសេរីទទេត្រឡ

`LocalBufMut` គ្មានផ្លូវ inline ហើយមិនបម្រើ `Clone`៖ `with_cap` ពេល `cap > 0` ចែកចាយប្លុក raw ដាច់ដោយឡែកដែលមាន `cap` ប៊ាយផ្ទាល់ មិនបន្ថែម header ទេ ដូច្នេះការស្នើសុំ 4 KiB ជ្រួញទៅ size class 4 KiB របស់ allocator ឱ្យត្រឹមត្រូវ `cap == 0` ដូច `new` មិនចែកចាយ។ Drop ដោយឯកទេស free ប្លុក raw ដោយផ្ទាល់។

- `len` / `cap` / `is_empty` / `remaining_mut`៖ ប្រវែងដែលមើលឃើញ សមត្ថភាព ពិនិត្យទទេ និងកម្រិតសរសេរបាននៅសល់។
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`៖ អាន/សរសេរបៃដែលមើលឃើញ និងកែប្រែប្រវែង `set_len` គឺ `unsafe`។
- `clear`៖ លាក់ byte ទាំងអស់ ហើយពេលជាម្ចាស់តែមួយ គណនា prefix ទទេនៅដើមប្លុកត្រឡប់ទៅ capacity ក្បាលដាច់ដាច់ក្បាលដោយខ្លួនឯង ត្រឡប់ទៅស្ថានភាពគ្មានក្បាល។
- `reserve`៖ ពេល capacity ដែលនៅសល់គ្រប់គ្រាន់ មិនចែកចាយ ពេលជាម្ចាស់តែមួយ ហើយប្លុកទាំងមូលគ្រប់គ្រាន់ ផ្ទេរ prefix ត្រឡប់ទៅដើមប្លុក ហើយទទួលយក prefix មិនដូច្នេះចែកចាយប្លុក raw ថ្មី capacity យកតម្លៃធំបំផុតជាអនុភាព `len + additional` `GROW_MIN` (64) ជាមួយ capacity ចាស់ដងពីរ រួចចម្លង prefix។
- `put_slice` / `put_u8`៖ ធានាទីបំផែតជាមុនសិន បន្ទាប់មកបន្ថែម។
- `split_to_frozen` / `freeze`៖ កកសម្រេច byte ទាំង `at` ទាំងមុខ ឬទាំងអស់ទៅជា `LocalBuf` ដែលអានបានតែ រួមប្លុកតែមួយជាមួយតម្លៃ mutable ហើយ interval មិនតាន់គ៓ា ប្លុកគ្មានក្បាលពេលរួមដំបូង បន្ថែមក្បាលដាច់ `freeze` បរិមាណទិន្នន័យមិនលើស `INLINE_CAP` ផ្លាស់ទៅចម្លង inline ហើយ free ប្លុក raw។

`LocalMutRaw` ជាទូកែនប្រគមទៅខន `into_raw` របស់ `LocalBufMut` ប្រគមមុខដែលមើលឃើញ `into_raw_mut` ប្រគមសមត្ថភាពទាំងមូល។

### អាងក្រុមទំព័រ

`SizeClass` ជាកម្រិតទំហំក្រុម 5 កម្រិត `CLASS_CNT` គឺ 5។

- `K1` / `K2` / `K4` / `K16` / `K64`៖ `block_size` គឺ 1 2 4 16 និង 64 KB ដាច់ដោយឡែក។
- `block_per_arena`៖ កម្រិត 3 ក្រោមជាងនេះ តំបន់ក្រុមទំព័រមួយមាន 64 ក្រុម `K16` មាន 32 ក្រុម `K64` មាន 16 ក្រុម។
- `arena_byte_len`៖ ទំហំក្រុមគុណចំនួនក្រុម តែងជាដង់ចំនួនគត់នៃ 4KB។
- `for_size`៖ កម្រិតតូចបំផុតដែលអាចទទួលទំហំនេះបាន ទម្ងន់សូន្យ ឬលើស 64 KB ត្រឡប់ `None`។

`PoolCfg` ពិពណ៌នាគោលការណ៍ទាញមកវិញ `new` ដោយលំនាំដើមមិនរក្សាតំបន់ក្រុមទំព័រទេ ទាញមកវិញត្រឹមតែពេលមានជំហានស្ងាត់ជាប់គ្នា 2 ដង។

- `with_min_keep_arena` / `min_keep_arena`៖ ចំនួនតំបន់ក្រុមទំព័រដែលរក្សាទុកយ៉ាងតិចនៅពេលស្ងាត់ក្នុងកម្រិតនីមួយៗ។
- `with_idle_tick_min` / `idle_tick_min`៖ ចំនួនជំហានស្ងាត់ជាប់គ្នាបង់អោយទាញមកវិញ។

`BufPool` រក្សាតំណាងប្លុក page 5 ថ្នាក់ក្នុង core តែមួយ តំណាងប្លុក page រាល់ថ្នាក់ map ពី kernel ដោយផ្ទាល់ ស្ថានភាពប្លុកសង់ក្នុង `u64` bitmap៖ bits អាចប្រើរបស់តំណាងប្លុក page 64 ដំបូង inline នៅក្នុង bucket លើសពីនេះដាក់ក្នុង bitmap បន្ថែម។ ការចែកចាយ និងទទួលវិញជាផ្លូវ hot inline ពេលទទួលវិញគ្រាន់តែតំណាងប្លុក page ប្តូរពីពេញទាំងអស់ទៅមានប្លុកទទេទេ ទើបសរសេរ bits អាចប្រើ ករណីផ្សេងមិនប៉ះ bitmap ទេ។ ស្ថានភាព bucket ដាក់ក្នុង `UnsafeCell` រាល់ព្រឹត្តិការណ៍យក exclusive borrow តែម្តងក្នុងការហៅតែមួយហើយបញ្ចប់ភ្លាម មិនមាន borrow conflict ក៏មិនបង់ runtime check របស់ `RefCell` ដែរ `handle_cnt` ដាក់នៅ field ដំបូងនៃ struct រួម cache line ដំបូងជាមួយ count របស់ `Rc` ហើយ field ដំបូងរបស់ bucket ដំបូង ផ្លូវទទួលវិញអានវាមុន រួចសម្រេចថាត្រូវប៉ះស្ថានភាពទទេទេ។

- `new` / `with_cfg` / `cfg`៖ បង្កើតអាង និងអាន ឬកំណត់គោលការណ៍។
- `alloc` / `alloc_for`៖ ខ្ចីក្រុមកម្រិតកំណត់ ឬកម្រិតតូចបំផុតដែលទទួលទំហំបាន អ្នកក្រោយត្រឡប់ `None` សម្រាប់ទម្ងន់សូន្យ និងទំហំធំពេក。
- `trim_idle_rss`៖ ទទួលតម្លៃអានន៉ាណូវិនាទីតាមលំដាប់ ប៉ាន់ស្មានទឹកខ្ពស់បំផុតដោយមធ្យមប្តូរខ្លួនមានទម្ងន់ក្រិចចំនួនគត់ ដោះដាក់តំបន់ក្រុមទំព័រស្ងាត់ ឬបោះបង់ទំព័រនៅស្ថិតក្នុងកន្លែង ត្រឡប់ចំនួនទាញមកវិញ។
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`៖ ក្រុមដំណើរការ តំបន់ក្រុមទំព័រដែលបានដាក់ និងចំនួនបៃដែលបានដាក់។
- ការចម្លងក្រុះក្រាំតែប្រែចំនួនស្ករ ពេលស្ករចុងក្រោយត្រូវបានបំភ្លេញ តំបន់ក្រុមទំព័រស្ងាត់ទាំងស្រុងដោះដាក់ភ្លាម តំបន់ក្រុមទំព័ររវាងបំភ្លេញខ្លួនឯងនៅពេលក្រុមចុងក្រោយត្រូវបានប្រទេសវិញ។
- បំពាក់ `ReclaimHook` `on_reclaim` បញ្ជូនទៅ `trim_idle_rss`។

`PooledBuf` ជាក្រុមសរសេរបានដែលខ្ចីមក ការបំផ្លាញ ការកកិត ឬការបំភ្លេញទូកែន ទាំងអស់នាំក្រុមត្រឡប់ទៅតំបន់ក្រុមទំព័រវិញ។

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`៖ ប្រវែងដែលមើលឃើញ ទំហំក្រុម កម្រិត និងការកែប្រែប្រវែង។
- `as_slice` / `as_mut_slice` / `set_len`៖ បៃដែលមើលឃើញ និងការកែប្រែប្រវែង `unsafe`។
- `freeze`៖ កកិតបៃដែលមើលឃើញទៅជា `LocalBuf` ប្តូរក្បាលទៅជាក្បាលក្រុមដែលមាន callback បំភ្លេញឯកជន ទោះបីជាស្ករអាងទាំងអស់ត្រូវបានបំភ្លេញ ពេលទិដ្ឋភាពចុងក្រោយបំផ្លាញនៅតែនាំក្រុមត្រឡប់ទៅតំបន់ក្រុមទំព័រត្រឹមត្រូវ តម្លៃទទេប្រទេសផ្ទាល់។
- បំពាក់ `IoBuf` `IoBufMut` និង `SetLen` ទូកែន `PooledRaw` កាន់កាប់ក្រុមទាំងមូល។

### កូមបីណេអ័រ

`ReadRentExt` `WriteRentExt` `ReadAtRentExt` និង `WriteAtRentExt` បំពាក់ដោយស្វ័យប្រវត្តិសម្រាប់ស្តម្លាក់គ្រប់ប្រភេទ ត្រឡប់ `impl Future` ដើម មិនបិទកញ្ចប់ទេ។

- `read_exact`៖ ព្យាក `0..buf_cap()` ពេញ មុនក្រោយដំបូង hand buffer ទៅ stream ដោយផ្ទាល់ មិន wrap `Slice` ពេញហើយត្រឡប់ គ្រាន់តែ partial read ឬ `Interrupted` ទើបចូល loop បន្ត ពេល capacity ជូរចាន់ត្រឡប់ជោគជ័យ លើស `u32::MAX` បដិសេធដែលមុនពេល hand ទៅ source បញ្ចប់មុនពេល ឆ្លើយ `UnexpectedEof` stream បង្រួម buffer ឆ្លើយ `InvalidData`។
- `write_all`៖ សរសេរ prefix ដែល initialize រួចរាល់ទាំងអស់ មុនក្រោយដំបូងក៏ hand buffer ដោយផ្ទាល់ ដូចគ្នា សរសេរពេញម្តងទើបត្រឡប់ អ្នកទទួលមិន take byte មួយទេ ឆ្លើយ `WriteZero`។
- `write_vec_all`៖ សរសេរវ៉ិចត័រទាំងមូលតាម `total_len` បន្ទាប់ពីសរសេរផ្នែកមួយ ចង្ក្អង់ក្នុងលាក់បៃដែលបានទទួល វដ្តក្រោយបន្តពីទីតាំងត្រឹមត្រូវ។
- `read_exact_at`៖ ដោយ `&self` អានកំណត់ទីតាំងជាប់គ្នាចាប់ពី `off` ការបម្រាស់ផ្ទុកតាមចំណាប់ក្តី ការបូកការបម្រាស់លើស `u64` ឱ្យដឹង `BufError::OffsetOverflow`។
- `write_all_at`៖ ដោយ `&mut self` សរសេរកំណត់ទីតាំងឯករាជ្យ ជៀសវាងការសរសេរខ្ទាត់នៅលើស្ករតែមួយ។

វិធីសាស្ត្រនីមួយៗពេលមានកំហុស ប៊្លងក្នុងត្រឡប់មកវិញជាមួយកំហុស។

### ការចម្លងគ្រប់គ្រង

`copy_managed` និង `copy_managed_pooled` សរសេរបង្អួចដែលអ្នកអានគ្រប់គ្រងខ្ចីមករាល់ដងទៅម៉ាស៊ីនសរសេរ បង្អួចចម្លងចូលទំព័រទំនាក់ទំនងជាមុនសិន បន្ទាប់មក `consume` បិទ រួចទើបប្រគមសរសេរ ដូច្នេះការសរសេរមិនខ្ចីប៊្លងក្នុងរង្វង់របស់អ្នកអានទេ។

- `copy_managed`៖ វិលដំបូងចែកចាយ `LocalBufMut` ដាច់ដោយឡែក 64 KB ថេរជា staging ពីនោះរាល់វិល `clear` រួច `put_slice`។
- `copy_managed_pooled`៖ វដ្តដំបូងយកក្រុមតូចបំផុតដែលទទួលទំហំបង្អួចបានពីអាង ពេលបង្អួចធំឡើងត្រូវបានលើកច្រើនបំផុតដល់ `K64` លើសកម្រិតទាំងអស់ឱ្យដឹង `InvalidInput` ក្រុមទំព័រទំនាក់ទំនងមកពីអាង ពេលបរាជ័យ ឬបោះបង់ប្រទេសផ្ទាល់។
- ទាំងពីរត្រឡប់ចំនួនបៃសរុបដែលម៉ាស៊ីនសរសេរទទួល ចំនួនលើស `u64` ឱ្យដឹង `InvalidData`។

ភាពខុសគ្នារវាងទាំងពីរគឺតែប្រភពទំព័រទំនាក់ទំនង អ្នកមុនកសាងក្រុមធុំខ្លួនឯង អ្នកក្រោយប្រើវិញក្រុមអាង។

### ស្ករបៃជ្រើសរើស

ពេលបើកគម្រាម `bytes` ជ្រើសរើស `ByteBuf` ក្រុះក្រាំ `Bytes` មិនប្តូរ `ByteBufMut` ក្រុះក្រាំ `BytesMut` ទាំងពីរគឺ `#[repr(transparent)]`។

- `ByteBuf`៖ `new` `into_inner` `as_inner` ហើយបំប្លែងទៅមកទាំងពីរជាមួយ `Bytes` បំពាក់ `IoBuf` ទូកែនគឺ `Bytes`។
- `ByteBufMut`៖ `new` `with_cap` `into_inner` `as_inner` `as_inner_mut` `freeze` បំពាក់ `IoBuf` `IoBufMut` និង `SetLen` អាសយដ្ឋានសរសេរបានគៀបសមត្ថភាពទាំងមូល។

### កំហុស

`BufError` មានក្រែម 3 គឺ `CapOverflow { cap }` `SliceOutOfBound { start, end, limit }` និង `OffsetOverflow { off, delta }` ពេលបំប្លែងទៅ `io::Error` គេរទៅ `InvalidInput` រួមគ្នា។
