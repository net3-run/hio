# hio_buf

hio runtime ke buffer foundation layer, single-core event loop ke liye aligned storage, compact view, non-atomic local owner, page-aligned page block pool, matra box-free read/write combinator provide karata.

Completion-type read/write calls kernel buffer hold karibina, user-space exclusively pointer chhara rakhata nahi, return buffer as-is phir wapas dila jai. `hio_buf` in constraints ni types ma solidify karata: address lifecycle ke doura stable, ownership wholly hand-off re-rebuild, failure ba cancel ma allocation leak nahi hoi.

## ପ୍ରଦର୍ଶନ ମୂଲ୍ୟାଙ୍କନ

${ ./bench.md }

## ମୌଳିକ ବୈଶିଷ୍ଟ୍ୟ

- ହାତକୁ ହାତ୍ ଦେବାରେ ଟାଇଅଲେସ୍ ଅସ୍ତିତ୍ୱ ନାହିଁ: ଟୋକେନ୍ ସମ୍ପୂର୍ଣ୍ଣ ବ୍ଲକ୍ ମଳିକି ଦେଖିରଖେ, କର୍ଣେଲ୍ ବ୍ୟବହାର ସମୟରେ ଲଙ୍ଘନ ରେଫରେନ୍ସ ନାହିଁ।
- ପତ୍ରାବଲୀ ସ୍ଥିରତା: ଇନଲାଇନ୍ ଲୋଡ୍ କର୍ଣେଲକୁ ଦିଆଯିବା ପୂର୍ବରୁ ସେୟାର୍ଡ୍ ବ୍ଲକ୍କୁ ଉଠାଯାଏ, ଟୋକେନ୍ ଖସାଇଲେ ପଏଣ୍ଟର ଅକ୍ଷମ ହୁଏ ନାହିଁ।
- କମ୍ପାକ୍ଟ ଭ୍ୟୁ: ଅଫ୍ସେଟ୍ `u32` ରେ ସୂଚିତ, ପୁନଃ ଅବଗଣନା ଆଉ ଆଲୋକେସନ୍ କରେ ନାହିଁ।
- ନନ-ଆଟମିକ୍ ଗଣନା: ଡିନଗ୍ରୀ କୋର୍ ଭିତରେ ସାଧାରଣ ପୂର୍ଣ୍ଣସଂଖ୍ୟାରେ ମଳିକି ସଂଖ୍ୟା ରଖାଯାଏ, ଆଟମିକ୍ ଇନ୍ସଟ୍ରକ୍ସନ୍ ବାଦ୍ ଦିଆଯାଏ।
- Compact mutable owner: `LocalBufMut` tagged `Backing` le "raw allocation" aru "shared header" ni 32 bytes ma compress karata, frontier reclaim ekei separate base-address field ebi nahi.
- Single-allocation freeze: `LocalBufMut::with_shared_cap` directly header aru payload allocate karata, tarah `freeze` sirf existing header hand-off karata, second allocation bachata.
- Active block count: `BufPool::total_live_block_cnt` pañca size-class ke in-use block ni total karata.
- ପୁଲ୍-ଆଧାରିତ ଜିରୋ-କପି: ଫ୍ରିଜ୍ କେବଳ ମଳିକି ସ୍ଥାନାନ୍ତର କରେ, ବ୍ଲକ୍ ଶେଷ ଭ୍ୟୁ ମୁକ୍ତ ହେଲେ ଫେରାଇ ଦିଆଯାଏ।
- ନିଷ୍କ୍ରିୟ ପୁନଃପ୍ରାପ୍ତି: ସକ୍ରିୟ ଉଚ୍ଚ ଜଳସ୍ତର ଅନୁଯାୟୀ ମ୍ୟାପିଂ ହଟାଇବା କିମ୍ବା ସ୍ଥାନୀୟ ଦିଗରେ ପ୍ରେସିଡେଣ୍ଟ ପେଜ୍ ଝଡ଼ି ଦେବା ନିର୍ଣ୍ଣୟ କରାଯାଏ।
- Page size unified: `page_byte` process base page read karata, `io_align` base page aru `ALIGN_4K` ke bade wala ni leata, `page_round_up` / `page_round_down` page-block mapping aru reclaim span ke liye; Apple Silicon ke 16 KiB page ko 4 KiB ma samjha nahi jai.
- ବିଫଳତାରେ ବଫର ହରାଇ ହେବ ନାହିଁ: କମ୍ବିନର୍ ତ୍ରୁଟି ଏବଂ ବଫରକୁ ଏକାସାଙ୍ଗରେ ଫେରାଇ ଦିଏ।
- ବିକଳ୍ପ `bytes`: `Bytes` ଏବଂ `BytesMut` ର ଅବରାପ ପ୍ରଦାନ କରେ।
- Default `no_std` + `alloc`: no-OS target ma ehi compile hoi, `std` sirf stdlib error conversion add karata.

## ଫାଇଲ୍ ବ୍ୟବସ୍ଥା

- `src/lib.rs`: ମଡ୍ୟୁଲ୍ ଏକ୍ସପୋର୍ଟ, ସମସ୍ତ ସ୍ପଷ୍ଟ ପ୍ରକାର crate ମୂଳରୁ ଆମଦାନି କରାଯାଏ।
- `src/error.rs`: `BufError` ଏବଂ `io::Error` ପ୍ରତି ରୂପାନ୍ତର।
- `src/sys.rs`: private syscall aru page-size cache, huge-page hint, page-block mapping aru release, resident page discard.
- `src/raw.rs`: `IoPair`, ଏବଂ ବିକଳ୍ପ `bytes` ନିର୍ଭରତା ତଳେ `ByteBuf` ଏବଂ `ByteBufMut`।
- `src/aligned.rs`: `ALIGN_4K` ଏବଂ `AlignedBuf`।
- `src/slice.rs`: `Slice` ଏବଂ ରିଡ୍-ରାଇଟ୍ ଦୁଇ ପାର୍ଶ୍ୱର ଅବଗଣନା ପ୍ରସାରଣ ଚରିତ୍ର `IoBufExt`, `IoBufMutExt`।
- `src/local/`：`LocalBuf`, `LocalBufMut` ଏବଂ ଟୋକେନ୍ `LocalRaw`, `LocalMutRaw`।
- `src/pool/`：`BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ଏବଂ `CLASS_CNT`।
- `src/managed.rs`: `ManagedBufPool` aru `ManagedBuf`, network backend ke managed receive buffer reuse ke liye; `new` construction ma `buf_len` ni size-class ma resolve aru cache karata, `acquire` directly sei tier ma block borrow karata, max tier se par jaa eile unsupported report karata.
- `src/comb.rs`: ଚାରୋଟି କମ୍ବିନର୍ ଚରିତ୍ର, ଏବଂ `copy_managed` ଏବଂ `copy_managed_pooled`।
- `examples/buf_basic.rs`: ସମ୍ପୂର୍ଣ୍ଣ ଚାଲିଯିବାର ଦେମୋ।

## ବ୍ୟବହାର ଓ ଇଣ୍ଟରଫେସ୍

```rust
//! `hio_buf` ke core e walk-through: aligned storage aru compact view, non-atomic local owner,
//! page-aligned page-block pool, aru leasing-style stream combinator,
//! sab shah sharded simulated transport e simple single-file executor le drive.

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

/// Current thread ma `fut` ni complete e drive karata.
///
/// Niche ke ehi simulated transport wait wake-up ki nahi, ek busy-loop ehi kafi.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Shard source: ek `read` ma max `frag` bytes hand-off.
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
    // SAFETY: Payload e `pos` se `take` bytes readable,
    // target buffer `buf_cap()` bytes writable hold karata.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: Upper copy e exactly first `take` bytes initialize kari.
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

/// Shard destination: ek `write` ma max `frag` bytes receive.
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
      // SAFETY: Split ba ehi owned buffer e ek valid entry,
      // `take` ehi readable range e rahi.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` sei call e ehi unreleased token.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: `fill_buf` max `frag` bytes ke window lend karata.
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
  // Aligned storage aru compact view. `slice_mut` writable window kholata,
  // `read_exact` e fill karata, `into_inner` owner wapas dii, tarah `slice`
  // initialized prefix read karata, second allocation ebi.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Dui owned buffer e ek scatter-gather vector ma merge, single call ke liye.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, cnt, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(cnt, 12);
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Local owner. Frozen prefix aru frozen tail ehi same allocation share karanti,
  // slice e copy ebi, block e unique owner bani eile reclaim.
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

  // Page-block pool. Smallest suitable tier e ek block lea, shard read le fill karu copy-free freeze;
  // Frozen view drop eile block wapas, idle page-block region next trim ma unmap.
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

  // Leasing-style combinator. `read_exact` shard source fill karata, `write_all` shard destination drain karata,
  // `copy_managed_pooled` e managed reader ke window e same pooled block se flow karata.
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

Complete runnable demo e dekhie [examples/buf_basic.rs](https://atomgit.com/net3/hio/blob/main/buf/examples/buf_basic.rs).

## ଇଣ୍ଟରଫେସ୍

### ଅଲାଇନ୍ଡ୍ ସ୍ଟୋରେଜ୍

`AlignedBuf` ର ଆରମ୍ଭ ପତ୍ରାବଲୀ `ALIGN_4K` (4096 ବାଇଟ୍) ଅନୁଯାୟୀ ଅଲାଇନ୍ଡ୍, ଗଠନ 24 ବାଇଟ୍ ଅସ୍ତିତ୍ୱ ରଖେ, ସିଧାସଳଖ ରିଡ୍-ରାଇଟ୍ ପାଇଁ; ଏହା ସମ୍ପୂର୍ଣ୍ଣ ବ୍ଲକ୍ ଆଲୋକେସନ୍ ଏକାକୀ ଦେଖିରଖେ, ଦ୍ରୌତଠାକୁ ଘୁଞ୍ଚାଇ ହୁଏ, କିନ୍ତୁ ଲେଖାଯିବାଯୋଗ୍ୟ ବାଇଟ୍ ସେୟାର୍ କରେ ନାହିଁ।

- `try_with_cap` / `with_cap`: `cap` ବାଇଟ୍ ଆଲୋକେସନ୍ କରେ, ଦୃଷ୍ଟାତ୍ମକ ଦୈର୍ଘ୍ୟ ଶୂନ୍ୟ; ଲେଆଉଟ୍ ଅଭିବ୍ୟକ୍ତ କରିପାରିଲେ ନାହିଁ ବେଳେ ପ୍ରଥମଟି `BufError::CapOverflow` ଫେରାଏ, ଦ୍ୱିତୀୟଟି ସିଧା ପ୍ୟାଣିକ୍ କରେ।
- `with_zeroed`: `cap` ବାଇଟ୍ ଆଲୋକେସନ୍ କରି ଶୂନ୍ୟ ଆରମ୍ଭ କରେ, ଦୃଷ୍ଟାତ୍ମକ ଦୈର୍ଘ୍ୟ ଧାରଣ ସହ ସମାନ।
- `from_slice`: ଆଲୋକେସନ୍ କରି `src` କପି କରେ, ଦୃଷ୍ଟାତ୍ମକ ଦୈର୍ଘ୍ୟ ସ୍ଲାଇସ୍ ଦୈର୍ଘ୍ୟ ସହ ସମାନ।
- `cap` / `len` / `is_empty`: ଧାରଣ, ଦୃଷ୍ଟାତ୍ମକ ଦୈର୍ଘ୍ୟ ଓ ଶୂନ୍ୟ ପରୀକ୍ଷା।
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: ପ୍ରଥମ ବାଇଟ୍ ପତ୍ରାବଲୀ ଏବଂ ଦୃଷ୍ଟାତ୍ମକ ଆଗଭାଗ।
- `clear` / `truncate` / `set_len`: ସମସ୍ତ ବାଇଟ୍ ଲୁଚାଇବା, କାଟିବା, ଦୃଷ୍ଟାତ୍ମକ ଦୈର୍ଘ୍ୟ ସେଟ୍; `set_len` `unsafe` ଅଟେ, ଧାରଣ ଅତିକ୍ରମ କଲେ ଧାରଣ ପର୍ଯ୍ୟନ୍ତ କାଟି ହୁଏ।

ଖାଲି ମୂଲ୍ୟ `ALIGN_4K` ପତ୍ରାବଲୀ ବିଶିଷ୍ଟ ଲଙ୍ଘନ ପଏଣ୍ଟର ବ୍ୟବହାର କରେ, ଶୂନ୍ୟ ଦୈର୍ଘ୍ୟ ସ୍ଲାଇସ୍ ଆଉବୁ ବୈଧ; `Deref`, `AsRef` ଏବଂ `AsMut` ସମସ୍ତେ ଦୃଷ୍ଟାତ୍ମକ ଆଗଭାଗକୁ ଇତ୍ସେଷ୍ଟ କରନ୍ତି। `IoBuf` ଟୋକେନ୍ ହେଉଛି ପତ୍ରାବଲୀ, ଧାରଣ ଏବଂ ଦୈର୍ଘ୍ୟ, `IoBufMut` ଅତିରିକ୍ତ ଭାବେ ସମ୍ପୂର୍ଣ୍ଣ ଧାରଣ କର୍ଣେଲକୁ ଦିଏ।

### କମ୍ପାକ୍ଟ ଭ୍ୟୁ

`Slice<B>` underlying buffer ke upar `start..end` store karata, dui offset `u32` ma pack, `Slice<Vec<u8>>` 64-bit target e exactly 32 bytes, 32-bit target e 20 bytes, re-split ma allocation ebi.

- `Slice::new` / `new_mut`: ଯଥାକ୍ରମେ ଆରମ୍ଭିତ ଆଗଭାଗ ଓ ଲେଖାଯିବାଯୋଗ୍ୟ ଧାରଣ ଅନୁଯାୟୀ ପରିସର ପରୀକ୍ଷା କରେ; ସୀମା ଅତିକ୍ରମରେ `BufError::SliceOutOfBound` ଫେରାଏ, ଅନ୍ତିମ ଅଫ୍ସେଟ୍ `u32` ରେ ଫିଟ୍ ନ ହେଲେ `CapOverflow` ଫେରାଏ।
- `into_inner` / `as_inner` / `as_inner_mut`: ମଳିକି ଫେରାଇ ନେବା କିମ୍ବା ଉଦ୍ଧୃତ, ପଛ ଧରା ଦୁଇଟି ଭ୍ୟୁରୁ ବାହାରେ।
- `start` / `end` / `range`: ଭ୍ୟୁର ତଳସ୍ତର ବଫର ଭିତରେ ପରମ ଅଫ୍ସେଟ୍।
- `flatten`: do-layer view e ek layer ma merge karata, offset outermost buffer ke relative.
- `IoBufExt::try_slice` / `slice`: ପ୍ରତ୍ୟେକ ପଢ଼ିବାର ବଫର ପାଇଁ ଭ୍ୟୁ କାଟି ଦିଏ, `slice` ସୀମା ଅତିକ୍ରମରେ ପ୍ୟାଣିକ୍ କରେ।
- `IoBufMutExt::try_slice_mut` / `slice_mut`: ପ୍ରତ୍ୟେକ ଲେଖାଯିବାର ବଫର ପାଇଁ ଲେଖାଯିବାଯୋଗ୍ୟ ଭ୍ୟୁ କାଟି ଦିଏ।

`Slice` `IoBuf`, `IoBufMut` ଏବଂ `SetLen` ଚାଲାଇରେ: ବିଚ୍ଛିନ୍ନକରଣରେ ତଳସ୍ତର ପତ୍ରାବଲୀକୁ ଦୃଷ୍ଟାତ୍ମକ ଆରମ୍ଭକୁ ଅଗ୍ରସ୍ଥାନ ଦିଏ, ଟୋକେନ୍ ସମ୍ପୂର୍ଣ୍ଣ ବ୍ଲକ୍ ଆଲୋକେସନ୍ ଦେଖିରଖେ, ପୁନଃସ୍ଥାପନରେ ଟୋକେନ ଅନୁଯାୟୀ ସେହି ଭ୍ୟୁ ପୁନଃନିର୍ମିତ ହୁଏ।

### ଦ୍ୱି-ସେଗମେଣ୍ଟ ଭେକ୍ଟର

`IoPair<A, B>` ହେଉଛି ଦୁଇଟି ବଫରର ଦ୍ୱିତୀୟ ପ୍ରକାର, ଫିଲ୍ଡଗୁଡ଼ିକ ସ୍ପଷ୍ଟ, ଏକ ବାର କଲରେ ଦୁଇଟି ସେଗମେଣ୍ଟ ଦାଖଲ।

- `new` / `into_inner`: ଅବରାପ ଏବଂ ଦୁଇଟି ମଳିକି ଫେରାଇ ନେବା।
- `IoVecBuf`: `vec_len` ସର୍ବଦା 2, `total_len` ଦୁଇଟି ଆରମ୍ଭିତ ଦୈର୍ଘ୍ୟର ସମଷ୍ଟି, `into_raw_vec` ସର୍ବାଧିକ ଦୁଇଟି ଏଣ୍ଟ୍ରି ଲେଖେ।
- `IoVecBufMut`: `total_cap` ଦୁଇଟି ଧାରଣର ସମଷ୍ଟି, `into_raw_mut_vec` ସର୍ବାଧିକ ଦୁଇଟି ଲେଖାଯିବାଯୋଗ୍ୟ ଏଣ୍ଟ୍ରି ଲେଖେ, `set_vec_len` ପ୍ରଥମ ସେଗମେଣ୍ଟ ପୂର୍ଣ୍ଣ କରି ପରେ ଦ୍ୱିତୀୟ ସେଗମେଣ୍ଟ ଆଲୋକେସନ୍ କରେ।

ପ୍ରଥମ ବଫର ବିଚ୍ଛିନ୍ନକରଣ ପରେ ପ୍ରଥମେ ଗାର୍ଡ ଟୋକେନ୍ ଦେଖିରଖେ, ଦ୍ୱିତୀୟ ବିଚ୍ଛିନ୍ନକରଣରେ ପ୍ୟାଣିକ୍ ହେଲେ ଗାର୍ଡ ପ୍ରଥମକୁ ପୁନଃସ୍ଥାପନ କରେ, ନେତୁତା କିମ୍ବା ଦ୍ୱିତୀୟ ମୁକ୍ତି ନହୁଏ।

### ଲୋକାଲ୍ ମଳିକି

`LocalBuf` ଏବଂ `LocalBufMut` କେବଳ ଗୋଟିଏ କୋର୍ କୁ ଅବଶ୍ଛିପ୍ତ, ରେଫରେନ୍ସ ଗଣନା `Cell<u32>` ରେ, ପ୍ରକାରଟି ନିମନ୍ତେ ଚିହ୍ନଟ: ଏହା `Send` ମଧ୍ୟା ନାହିଁ, `Sync` ମଧ୍ୟା ନାହିଁ।

`LocalBuf` ର ତିନି ପ୍ରକାରର ସ୍ଟୋରେଜ୍ ଉପାୟ ଅଛି: `INLINE_CAP` (୨୩ ବାଇଟ୍) ଠାରୁ କମ୍ ପେଲୋଡ୍ ମୂଲ୍ୟ ଭିତରେ ରହେ; ଷ୍ଟାଟିକ୍ ପେଲୋଡ୍ `&'static [u8]` ଦ୍ୱାରା ବ୍ୟବହୃତ ହୁଏ; ଅଧିକ ବଡ଼ ପେଲୋଡ୍ ଶେୟାରଡ୍ ବ୍ଲକ୍‌ରେ ରହେ। ଶେୟାରଡ୍ ବ୍ଲକ୍ ଦୁଇ ପ୍ରକାରର ହେଡ୍ ଥାଏ: ସାଧାରଣ ବ୍ଲକ୍ ୧୬ ବାଇଟ୍ `RcShared` ଏବଂ ପେଲୋଡ୍‌କୁ ଗୋଟିଏ ଆଲୋକେସନ୍‌ରେ ରଖେ, ଅଲଗା ହେଡ୍ `DetachedShared` ଆଲଗା ଭାବେ ଆଲୋକେଟ୍ ହୁଏ ଏବଂ ସଂକ୍ରାନ୍ତ ଆକାରର ଏକ ରଘ୍ ବ୍ଲକ୍‌କୁ ସୂଚିତ କରେ। କେବଳ `LocalBuf` `Clone` ଅବଲମ୍ବନ କରେ: ଇନଲାଇନ୍ ପେଲୋଡ୍ ବାଇଟ୍-ଦ୍ୱାରା-ବାଇଟ୍ କପି ହୁଏ, ଷ୍ଟାଟିକ୍ ପେଲୋଡ୍ ଶେୟାର୍ ହୁଏ, ଶେୟାରଡ୍ ବ୍ଲକ୍‌ର ପ୍ରତିଲିପି ଗୋଟିଏ ବଢ଼େ।

`LocalBuf` `Deref<Target = [u8]>` ଏବଂ `AsRef<[u8]>` ଅବଲମ୍ବନ କରେ, `LocalBufMut` ଆହୁରି `DerefMut` ଏବଂ `AsMut<[u8]>` ଅବଲମ୍ବନ କରେ।

- `INLINE_CAP`: ଇନଲାଇନ୍ ପେଲୋଡ୍‌ର ସର୍ବାଧିକ ସୀମା, ଧ୍ରୁବ ୨୩।
- `new` / `from_static`: ଖାଲି ମୂଲ୍ୟ ଆଲୋକେସନ୍ ନାହିଁ, ସ୍ଥିର ଲୋଡ୍ କପି ନାହିଁ।
- `copy_from_slice`: ପେଲୋଡ୍‌କୁ ଇନଲାଇନ୍ ମୂଲ୍ୟ କିମ୍ବା ସାଧାରଣ ସାମୁହାଁ ବ୍ଲକ୍‌ରେ କପି କରେ।
- `from_vec`: `INLINE_CAP` ଆଗୁଆ ପେଲୋଡ୍ ଇନଲାଇନ୍ କପି ହୁଏ; ବୃହତ୍ତର ପେଲୋଡ୍ `Vec` ର ହିଆପ୍ ଅଲୋକେସନ୍‌କୁ ସିଧାସଳଖ ହସ୍ତାନ୍ତର କରେ, କପି କିମ୍ବା ପୁନଃ-ଅଲୋକେସନ୍ ନାହିଁ; ଖାଲି ଭେକ୍ଟର ସାଧାରଣ କପି ଭାବେ ଧରି ନିଜେ ମୁକ୍ତ ହୁଏ।
- `len` / `is_empty` / `as_slice`: ଦୃଷ୍ଟାତ୍ମକ ବାଇଟ୍।
- `slice`: ଇନଲାଇନ୍ ଲୋଡ୍ ନୂତନ ଇନଲାଇନ୍ ମୂଲ୍ୟରେ କପି ହୁଏ; ସ୍ଥିର ଓ ସେୟାର୍ଡ୍ ବ୍ଲକ୍ ଜିରୋ-କପି ସେୟାର୍ଡ୍, ସେୟାର୍ଡ୍ ବ୍ଲକ୍ ପ୍ରଥମେ ଏକ ବର୍ଦ୍ଧିତ ଫଳରେ ପଏଣ୍ଟର ଅଗ୍ରସ୍ଥାନ।
- `split_to` / `split_off`: ନିର୍ଦ୍ଧିଷ୍ଟ ସ୍ଥାନରେ ଦୃଷ୍ଟାତ୍ମକ ବାଇଟ୍ ଦୁଇରେ ବିଭକ୍ତ, ସେୟାର୍ଡ୍ ବ୍ଲକ୍ କେବଳ ରେଫରେନ୍ସ ବର୍ଦ୍ଧିତ ଓ ପଏଣ୍ଟର ସ୍ଥାନାନ୍ତର, ଇନଲାଇନ୍ ଲୋଡ୍ ସ୍ଥାନରେ କପି।
- `try_into_mut`: କେବଳ ପେଲୋଡ୍ ସାଧାରଣ ସାମୁହାଁ ବ୍ଲକ୍ କିମ୍ବା ବିଚ୍ଛିନ୍ନ ହେଡର୍ ବ୍ଲକ୍ ଏବଂ `ref_cnt == 1` ହେଲେ ସଫଳ ହୁଏ; ଇନଲାଇନ୍, ଇତରସ୍ଥାୟୀ, ଅନ୍ୟ ମାଲିକ ଅଛି, ଏବଂ ପୁଲ୍‌କୃତ ବ୍ଲକ୍ ସମସ୍ତେ ଯେମିତି ଅଛି ସେମିତି ଫେରାଯାଏ। ବିଚ୍ଛିନ୍ନ ହେଡର୍ ବ୍ଲକ୍ ଏକସାରେ ହେଡର୍‌ଠାରୁ ବିଚ୍ଛିନ୍ନ ହୁଏ, ମୂଳ ମୂଳଦିଆ ଓ କ୍ଷମତାରେ ହେଡର୍‌ହୀନ୍ ଲେଖନୀୟ ବଫର ଭାବେ ପୁନରୁଦ୍ଧାରିତ ହୁଏ। ସଫଳତା ସମୟରେ `len > 0` ହେଲେ `ptr` ରୁ ବ୍ଲକ୍ ମଧ୍ୟ ପର୍ଯ୍ୟନ୍ତ ଲେଖନୀୟ, `len == 0` ହେଲେ ପ୍ରୀଫିକ୍ସ ସିଧାସଳଖ ପୁନଃପ୍ରାପ୍ତ ହୁଏ।

`LocalBuf` ର `IoBuf::into_raw` ଖାଲି ନଥିବା ଇନଲାଇନ୍ ଲୋଡ୍ ପ୍ରଥମେ ସେୟାର୍ଡ୍ ବ୍ଲକ୍କୁ ଉଠାଏ, ଟୋକେନ୍ ଖସାଇଲେ କର୍ଣେଲକୁ ଦିଆଯାଇଥି

`LocalBufMut` ର କୌଣସି ଇନଲାଇନ୍ ପଥ ନାହିଁ, `Clone` ମଧ୍ୟ ଅବଲମ୍ବନ କରେ ନାହିଁ: `cap > 0` ହେଲେ `with_cap` ସିଧାସଳଖ ଏକକ `cap` ବାଇଟ୍ ହେଡର୍‌ହୀନ୍ କ୍ରୁଡ୍ ବ୍ଲକ୍ ଅଲୋକେଟ୍ କରେ, କୌଣସି ହେଡର୍ ନାହିଁ, ତେଣୁ 4 KiB ଅନୁରୋଧ ସଠିକ୍ ଭାବେ ଅଲୋକେଟରର 4 KiB ଆକାର ଶ୍ରେଣୀ ପଡ଼େ; `cap == 0` ହେଲେ `new` ଭଳି କିଛି ଅଲୋକେଟ୍ ନୁହେଁ। ଏକାଧିକୀକୃତ ବିନଷ୍ଟି କ୍ରୁଡ୍ ବ୍ଲକ୍‌କୁ ସିଧାସଳଖ ମୁକ୍ତ କରେ।

- `new` / `with_cap` / `with_shared_cap`: ଖାଲି ମୂଲ୍ୟ ସୃଷ୍ଟି, ଠିକ୍ `cap` ବାଇଟ୍‌ର ରଘ୍ ବ୍ଲକ୍ ଆଲୋକେଟ୍, କିମ୍ବା ଏକାଠିରେ ଶେୟାରଡ୍ ହେଡ୍ ଓ ପେଲୋଡ୍ ଆଲୋକେଟ୍ କରି ପରବର୍ତ୍ତୀ `freeze` କୁ ସିଧାସଳଖ ହସ୍ତାନ୍ତର କରିବା ପାଇଁ।
- `len` / `cap` / `is_empty` / `remaining_mut`: ଦୃଷ୍ଟାତ୍ମକ ଦୈର୍ଘ୍ୟ, ଧାରଣ, ଶୂନ୍ୟ ପରୀକ୍ଷା ଓ ବାକି ଲେଖାଯିବାଯୋଗ୍ୟ।
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: ଦୃଷ୍ଟାତ୍ମକ ବାଇଟ୍ ରିଡ୍-ରାଇଟ୍ ଓ ଦୈର୍ଘ୍ୟ ସେଟ୍, `set_len` `unsafe` ଅଟେ।
- `clear`: ସମସ୍ତ ବାଇଟ୍ ଲୁଚାଏ, ଏବଂ ଏହା ଏକମାତ୍ର ମାଲିକ ହେଲେ ବ୍ଲକ୍ ମୂଳରେ ଖାଲି ହୋଇ ଥିବା ପ୍ରୀଫିକ୍ସ କ୍ଷମତାରେ ଯୋଡ଼ିଦିଏ; ବିଚ୍ଛିନ୍ନ ହେଡର୍ ବ୍ଲକ୍ ଏକସାରେ ହେଡର୍‌ଠାରୁ ବିଚ୍ଛିନ୍ନ ହୁଏ, ହେଡର୍‌ହୀନ୍ ଅବସ୍ଥାକୁ ଫେରେ।
- `reserve`: ବାକି କ୍ଷମତା ପର୍ଯ୍ୟାପ୍ତ ହେଲେ ଅଲୋକେସନ୍ ନାହିଁ; ଏକମାତ୍ର ମାଲିକ ଏବଂ ପୂର୍ଣ୍ଣ ବ୍ଲକ୍ ପର୍ଯ୍ୟାପ୍ତ ହେଲେ ପ୍ରୀଫିକ୍ସକୁ ବ୍ଲକ୍ ମୂଳକୁ ଫେରାଇ ପ୍ରୀଫିକ୍ସ ପୁନଃପ୍ରାପ୍ତ କରେ; ନଚାହିଁ ନୂଆ କ୍ରୁଡ୍ ବ୍ଲକ୍ ଅଲୋକେଟ୍ କରେ, କ୍ଷମତା `len + additional`, `GROW_MIN` (64) ଏବଂ ପୁରୁଣା କ୍ଷମତାର ଦ୶ିଗୁଣ - ତିନି ମଧ୍ୟରୁ ସର୍ବୃହତ୍ ନିଏ, ତା'ପରେ ପ୍ରୀଫିକ୍ସ କପି କରେ।
- `put_slice` / `put_u8`: ପ୍ରଥମେ ସ୍ଥାନ ନିଶ୍ଚିତ କରି ପରେ ଯୋଡ଼ି।
- `split_to_frozen` / `freeze`: ପ୍ରଥମ `at` ବାଇଟ୍ କିମ୍ବା ସମ୍ପୂର୍ଣ୍ଣ ଅଂଶକୁ ପଢ଼ିବା-ମାତ୍ର `LocalBuf` ଭାବେ ଝାଳିଏ, ଲେଖନୀୟ ମୂଲ୍ୟ ସହ ସମାନ ବ୍ଲକ୍ ସେୟାର୍ କରେ ଓ ପରିସଂଖ୍ୟା ଅସମ୍ପାଦକ; ହେଡର୍‌ହୀନ୍ ବ୍ଲକ୍ ପ୍ରଥମ ସେୟାର୍ ସମୟରେ ବିଚ୍ଛିନ୍ନ ହେଡର୍ ଯୋଡ଼ାଯାଏ, `freeze` `INLINE_CAP` ଆଗୁଆ ପେଲୋଡ୍ ପାଇଁ ଇନଲାଇନ୍ କପିରେ ବଦଳାଇ କ୍ରୁଡ୍ ବ୍ଲକ୍ ମୁକ୍ତ କରେ।

`LocalMutRaw` କର୍ଣେଲକୁ ଦିଆଯାଉଥିବା ଟୋକେନ୍; `LocalBufMut` ର `into_raw` ଏହାର ଦୃଷ୍ଟାତ୍ମକ ଆଗଭାଗ ଦିଏ, `into_raw_mut` ସମ୍ପୂର୍ଣ୍ଣ ଧାରଣ ଦିଏ।

### Page size aru alignment

`ALIGN_4K` (4096) sirf direct I/O ke minimum alignment, kernel base page se barabar ebi: Apple Silicon ke base page 16 KiB, kuch arm64 Linux e 64 KiB. `PageArena` ke mapping length, `discard_range` ke reclaim span aru backend ke `F_NOCACHE`/direct-write offset sab base page ma calculate hote.

- `page_byte`: current process ke base page, Unix e `sysconf(_SC_PAGESIZE)` le resolve; `feature = "std"` ma `OnceLock` e sirf ek baar cache, `no_std + alloc` build e query prate, `OnceLock` nahi; Windows, Miri aru bare-metal e `ALIGN_4K` ma fallback.
- `io_align`: `ALIGN_4K.max(page_byte())`, direct I/O aru descriptor-level no-cache transfer ehi granularity unified use karati.
- `page_round_up` / `page_round_down`: length ni upar/niche whole base page ma round; round-up overflow ma `usize::MAX` ma saturate, allocation lag eile layout check se reject.
- `PageArena`: `try_new` capacity ni upar whole base page ma round karata, `len` hamesha base page ke integer multiple; `discard_range` sirf andar whole base page ma shrink karata, cross-page range e surviving sub-page data ni nuksan nahi.

### ପେଜ୍-ବ୍ଲକ୍ ପୁଲ୍

`SizeClass` ହେଉଛି ପାଞ୍ଚ ଡାଗର ବ୍ଲକ୍ ଆକାର, `CLASS_CNT` 5 ଅଟେ।

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` ଯଥାକ୍ରମେ 1, 2, 4, 16 ଓ 64 KB।
- `block_per_arena`: ପ୍ରଥମ ତିନି ଡାଗର ପ୍ରତି ପେଜ୍-ବ୍ଲକ୍ ଅରେନାରେ 64 ବ୍ଲକ୍, `K16` ରେ 32 ବ୍ଲକ୍, `K64` ରେ 16 ବ୍ଲକ୍।
- `arena_byte_len`: ବ୍ଲକ୍ ଆକାର ଗୁଣ ବ୍ଲକ୍ ସଂଖ୍ୟା, ସର୍ବଦା 4KB ର ପୂର୍ଣ୍ଣ ଗୁଣିତକ।
- `for_size`: ସେହି ଆକାରକୁ ଧରିପାରିବାରେ ସର୍ବନିମ୍ନ ଡାଗର, ଶୂନ୍ୟ କିମ୍ବା 64 KB ଅତିକ୍ରମରେ `None` ଫେରାଏ।

`PoolCfg` ପୁନଃପ୍ରାପ୍ତି ଷ୍ଟ୍ରାଟେଜି ବର୍ଣ୍ଣନା କରେ, `new` ମୂଳ ଅବସ୍ଥାରେ ପେଜ୍-ବ୍ଲକ୍ ଅରେନା ରଖେ ନାହିଁ, ଦୁଇଟି ଲାଗାତର ନିଷ୍କ୍ରିୟ ଟିକ୍ ପରେ ପୁନଃପ୍ରାପ୍ତ କରେ।

- `with_min_keep_arena` / `min_keep_arena`: ପ୍ରତି ଡାଗର ନିଷ୍କ୍ରିୟ ଅବସ୍ଥାରେ କମ୍‌ରେ ରଖାଯିବା ଉଚିତ୍ ଅରେନା ସଂଖ୍ୟା।
- `with_idle_tick_min` / `idle_tick_min`: ପୁନଃପ୍ରାପ୍ତି ଅନୁମୋଦିତ ହେବା ପୂର୍ବରୁ କତେ ଲାଗାତର ନିଷ୍କ୍ରିୟ ଟିକ୍।

`BufPool` ଏକକ କର୍ଣ୍ଣ ଭିତରେ ପାଞ୍ଚ ଶ୍ରେଣୀର ପେଜ୍ ବ୍ଲକ୍ ଅଞ୍ଚଳ ଧାରଣ କରେ, ପ୍ରତ୍ୟେକ ପେଜ୍ ବ୍ଲକ୍ ଅଞ୍ଚଳ କର୍ଣ୍ଣେଲ୍‌ରୁ ସିଧାସଳଖ ମ୍ୟାପ୍ ହୁଏ, ବ୍ଲକ୍ ଅବସ୍ଥା `u64` ବିଟମ୍ୟାପରେ ସଙ୍କୋଚିତ: ପ୍ରଥମ 64 ପେଜ୍ ବ୍ଲକ୍ ଅଞ୍ଚଳର ଉପଲବ୍ଧ ବିଟ୍ ବକେଟ୍ ଉପରେ ଇନଲାଇନ୍, ଅଧିକଗୁଡ଼ିକ ପୂରକ ବିଟମ୍ୟାପରେ। ଅଲୋକେସନ୍ ଓ ପ୍ରତ୍ୟାହାରଣ ଇନଲାଇନ୍ ଗରମ୍ ପଥ; ପ୍ରତ୍ୟାହାରଣ ସମୟରେ କେବଳ ପେଜ୍ ବ୍ଲକ୍ ଅଞ୍ଚଳ ସମ୍ପୂର୍ଣ୍ଣ ପୂର୍ଣ୍ଣରୁ ଖାଲି ବ୍ଲକ୍ ଥିବାକୁ ବଦଳିଲେ ଉପଲବ୍ଧ ବିଟ୍ ଲେଖାଯାଏ, ଅନ୍ୟ ସମସ୍ତ ସ୍ଥିତିରେ ବିଟମ୍ୟାପକୁ ଛୁଆଯାଏ ନାହିଁ। ବକେଟ୍ ଅବସ୍ଥା `UnsafeCell` ଭିତରେ, ପ୍ରତ୍ୟେକ ସଂକ୍ରମଣ କେବଳ ସମାନ ଆହ୍ୱାନ ଭିତରେ ଥରେ ଏକାଧିକୀକୃତ ଉଧାର ନେଇ ତୁରନ୍ତ ସମାପ୍ତ କରେ, ତେଣୁ କୌଣସି ଉଧାର ଟକ୍କର ହୁଏ ନାହିଁ, ମଧ୍ୟମ `RefCell` ର ନୈମିତିକ ଯାଞ୍ଚ ମଧ୍ୟ ନାହିଁ; `handle_cnt` ସ୍ଟ୍ରକ୍ଟରର ପ୍ରଥମ କ୍ଷେତ୍ର ଭାବେ ରଖାଯାଏ, `Rc` ଗଣନା ଓ ପ୍ରଥମ ବକେଟ୍‌ର ଗରମ୍ କ୍ଷେତ୍ରଗୁଡ଼ିକ ସହ ପ୍ରଥମ କ୍ୟାଶ୍ ଲାଇନ୍ ସେୟାର୍ କରେ, ପ୍ରତ୍ୟାହାରଣ ପଥ ପ୍ରଥମେ ଏହା ପଢ଼େ, ତା'ପରେ ନିଷ୍ପତ୍ତି କରେ ଖାଲି ଅବସ୍ଥାକୁ ଛୁଇଁବ କି ନାହିଁ।

- `new` / `with_cfg` / `cfg`: ପୁଲ୍ ସୃଷ୍ଟି କରି ଷ୍ଟ୍ରାଟେଜି ପଢ଼ିବା କିମ୍ବା ସେଟ୍।
- `alloc` / `alloc_for`: ନିର୍ଦ୍ଧିଷ୍ଟ ଡାଗର କିମ୍ବା ସର୍ବନିମ୍ନ ଯୋଗ୍ୟ ଆକାରର ବ୍ଲକ୍ ଦେବା, ପଛଟି ଶୂନ୍ୟ ଓ ଅଧିକ ଆକାର ପାଇଁ `None` ଫେରାଏ।
- `trim_idle_rss`: ଲାଗାତର ନାନୋସେକେଣ୍ଡ ପଢ଼ା ନିଏ, ପୂର୍ଣ୍ଣସଂଖ୍ୟା ଘାତ-ତୃତ୍ଵ ଆଧାରିତ ଗତିଶୀଳ ପାରଗ ହାରାହାରି ଦ୍ୱାରା ଉଚ୍ଚ ଜଳସ୍ତର ଅନୁମାନ କରେ, ନିଷ୍କ୍ରିୟ ଅରେନାର ମ୍ୟାପିଂ ହଟାଏ କିମ୍ବା ସ୍ଥାନୀୟ ଦିଗରେ ପ୍ରେସିଡେଣ୍ଟ ପେଜ୍ ଝଡ଼ି, ପୁନଃପ୍ରାପ୍ତ ସଂଖ୍ୟା ଫେରାଏ।
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: ଏକ ସ୍ତର କିମ୍ବା ସମସ୍ତ ସକ୍ରିୟ ବ୍ଲକ୍, ମ୍ୟାପଡ୍ ପେଜ୍ ଅଞ୍ଚଳ ଓ ମ୍ୟାପଡ୍ ବାଇଟ୍ ସଂଖ୍ୟା।
- କ୍ଲୋନ କେବଳ ହ୍ୟାଣ୍ଡଲ୍ ଗଣନା ବୃଦ୍ଧି କରେ; ଶେଷ ହ୍ୟାଣ୍ଡଲ୍ ମୁକ୍ତ ହେଲେ, ସମ୍ପୂର୍ଣ୍ଣ ନିଷ୍କ୍ରିୟ ଅରେନା ତୁରନ୍ତ ମ୍ୟାପିଂ ହଟାଏ, ବ୍ୟସ୍ତ ଅରେନା ଶେଷ ବ୍ଲକ୍ ଫେରିବାରେ ନିଜେ ମୁକ୍ତ।
- `PoolInner` e `ReclaimHook` implement karata, `BufPool` ke `on_reclaim` e `trim_idle_rss` ma forward karata.
- `reclaim_weak`: shared pool state ke saath bound `Weak<dyn ReclaimHook>` return karata. Hook e page-block region ke saath survive karata, driver reclaim hook register eile sirf `Weak` ke liye `Rc<BufPool>` keep karne ebi jaruri.

`PooledBuf` ହେଉଛି ଦିଆଯାଇଥିବା ଲେଖାଯିବାଯୋଗ୍ୟ ବ୍ଲକ୍, ବିଂଶିଷ୍ଟିକରଣ, ଫ୍ରିଜ୍ କିମ୍ବା ଟୋକେନ୍ ମୁକ୍ତି ସମସ୍ତେ ବ୍ଲକ୍କୁ ଅରେନାକୁ ଫେରାଏ।

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: ଦୃଷ୍ଟାତ୍ମକ ଦୈର୍ଘ୍ୟ, ବ୍ଲକ୍ ଆକାର, ଡାଗର ଓ ଦୈର୍ଘ୍ୟ ସେଟ୍।
- `as_slice` / `as_mut_slice` / `set_len`: ଦୃଷ୍ଟାତ୍ମକ ବାଇଟ୍ ଓ `unsafe` ଦୈର୍ଘ୍ୟ ସେଟ୍।
- `as_uninit_slice` / `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: full block ke uninitialized view aru first-byte address, `len` se truncate nahi; headroom/tailroom hold karata caller `len` zero ehi arbitrary offset ma direct address kar sakta, base-address ni khud cache karne ebi.
- `open_mut` : ଦୃଶ୍ୟମାନ ଦୈର୍ଘ୍ୟକୁ ଆବଶ୍ୟକତା ଅନୁସାରେ `offset + need` ପର୍ଯ୍ୟନ୍ତ ପ୍ରସାରଣ କରି ଏକ ଲେଖନୀୟ ସ୍ଲାଇସ୍ ପ୍ରତ୍ୟାହୃତ କରେ; ପୂର୍ଣ୍ଣ-ନ୍ୟାସିତ ବ୍ଲକ୍‌ଗୁଡ଼ିକରେ ପୁନରାବୃତ୍ତ ଶୂନ୍ୟୀକରଣକୁ ଅବହେଳା କରେ; କେବଳ ଅନ୍ୟନ୍ୟାସିତ ଦୃଷ୍ଟିକୋଣ ଦ୍ୱାରା ପୂର୍ବରୁ ପୂର୍ଣ୍ଣ-ବ୍ଲକ୍ ସମ୍ବିଧି କ୍ଷତିଗ୍ରସ୍ତ କରାଯାଇଥିଲେ, ଶେଷର ଲେଖାହେନଥିବା ଅଞ୍ଚଳକୁ ଆବଶ୍ୟକତା ଅନୁସାରେ ଶୂନ୍ୟ ପୂରଣ କରେ।
- `freeze`: ଦୃଷ୍ଟାତ୍ମକ ବାଇଟ୍ `LocalBuf` ରେ ଫ୍ରିଜ୍, ମୁଦ୍ଦା କଷ୍ଟମ୍ ମୁକ୍ତି କ୍ୟାଲବ୍ୟାକ୍ ବିଶିଷ୍ଟ ବ୍ଲକ୍ ମୁଦ୍ଦାରେ ପରିବର୍ତ୍ତିତ; ପୁଲ୍ ହ୍ୟାଣ୍ଡଲ୍ ସମସ୍ତ ମୁକ୍ତ ହେଲେ ମଧ୍ୟ, ଶେଷ ଭ୍ୟୁ ବିଂଶିଷ୍ଟିକରଣରେ ବ୍ଲକ୍ ସଠିକ୍ ଅରେନାକୁ ଫେରାଏ, ଖାଲି ମୂଲ୍ୟ ସିଧା ଫେରାଏ।
- `IoBuf`, `IoBufMut` ଏବଂ `SetLen` ଚାଲାଇରେ; ଟୋକେନ୍ `PooledRaw` ସମ୍ପୂର୍ଣ୍ଣ ବ୍ଲକ୍ ଦେଖିରଖେ।

### କମ୍ବିନର୍

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ଏବଂ `WriteAtRentExt` ସମସ୍ତ ସମ୍ବନ୍ଧିତ ଷ୍ଟ୍ରିମ୍ ପାଇଁ ସ୍ୱୟଂଚାଳିତ ଭାବେ ଚାଲାଇରେ, ମୂଳ `impl Future` ଫେରାଏ, ଭେଲ୍ଡ ନାହିଁ।

- `read_exact`: `0..buf_cap()` ପୂର୍ଣ୍ଣ କରେ; ପ୍ରଥମ ଚକ୍ର ବଫରକୁ ସିଧାସଳଖ ଷ୍ଟ୍ରିମ୍‌କୁ ଦିଏ, `Slice` ଦେଇ ଓଡ଼ାଏ ନାହିଁ, ପୂର୍ଣ୍ଣ ହେଲେ ଫେରେ, କେବଳ ଆଂଶିକ ପଢ଼ିବା କିମ୍ବା `Interrupted` ହେଲେ ଚାଲୁଥିବା ଚକ୍ରକୁ ଯାଏ; କ୍ଷମତା ଶୂନ୍ୟ ହେଲେ ସିଧାସଳଖ ସଫଳ, `u32::MAX` ଉପରେ ଚାଲିଯାଇଲେ ସମର୍ପଣ ପୂର୍ବେ ଅସ୍ୱୀକୃତ; ଉତ୍ସ ପୂର୍ବରୁ ସମାପ୍ତ ହେଲେ `UnexpectedEof`, ଷ୍ଟ୍ରିମ୍ ବଫରକୁ ଛୋଟ କଲେ `InvalidData`।
- `write_all`: ସମ୍ପୂର୍ଣ୍ଣ ପ୍ରାରମ୍ଭିକ ଅଂଶ ଲେଖେ; ପ୍ରଥମ ଚକ୍ର ମଧ୍ୟ ସିଧାସଳଖ ବଫର ଦିଏ, ଥରାଏକରେ ଲେଖାଯାଇଲେ ଫେରେ; ଗ୍ରହୀତା ଏକ ବାଇଟ୍ ମଧ୍ୟ ଗ୍ରହଣ ନକଲେ `WriteZero`।
- `write_vec_all`: `total_len` ke hisaab ma poora vector likhata, partial write ba internal cursor e accepted bytes ni hide karata, next round se sahi position e continue; return `(result, accepted-bytes, original-vector)`, failure ma ehi written prefix dii, caller sei judge karata ki poora chunk replay ehi hoi sakata.
- `read_exact_at`: `&self` ଦ୍ୱାରା `off` ରୁ ଲାଗାତର ପରିସ୍ଥିତ ରିଡ୍, ଅଫ୍ସେଟ୍ ପ୍ରଗତି ସହ ଅଗ୍ରସ୍ଥାନ; ଅଫ୍ସେଟ୍ ଯୋଗଫଳ `u64` ଅତିକ୍ରମରେ `BufError::OffsetOverflow`।
- `write_all_at`: `&self` ଦ୍ୱାରା ସମ୍ପୂର୍ଣ୍ଣ ପ୍ରାରମ୍ଭିକ ଅଂଶରେ ଲେଖାଯାଏ, ଏକକ ହ୍ୟୁଙ୍କଲ୍ ଉପରେ ଅସମ୍ପୃକ୍ତ ଅଂଶଗୁଡ଼ିକରେ ସମନ୍ୱୟ ଲେଖା ସମ୍ଭବ।

ତ୍ରୁଟିରେ ବଫର ତ୍ରୁଟି ସହ ଏକାସାଙ୍ଗରେ ଫେରାଏ।

### ପ୍ରଶାସିତ କପି

`copy_managed` ଏବଂ `copy_managed_pooled` ପ୍ରଶାସିତ ରିଡର୍ ପ୍ରତ୍ୟେକ ବାର ଦିଆଥିବା ୱିଣ୍ଡୋକୁ ରାଇଟରେ ଲେଖେ, ୱିଣ୍ଡୋ ପ୍ରଥମେ ଷ୍ଟେଜିଙ୍ଗରେ କପି, ପରେ `consume` ଦ୍ୱାରା ନିଷ୍କାରଣ, ତାପସ୍ଥା ରାଇଟକୁ ଦାଖଲ, ତେଣୁ ରାଇଟ ରିଡରର ରିଙ୍ଗ ବଫର ଉଦ୍ଧୃତ ନକରେ।

- Duni ehi same loop share karati: staging capacity current window se kam ehi phir acquire, warna reuse; window pehle raw-copy e staging ma lea aru `set_len`, tarah `consume` se retire.
- `copy_managed`: first round e fixed 64 KB ke headerless `LocalBufMut` staging allocate karata.
- `copy_managed_pooled`: ପ୍ରଥମ ଦୌରରେ ୱିଣ୍ଡୋ ଆକାର ଅନୁଯାୟୀ ପୁଲରୁ ସର୍ବନିମ୍ନ ଯୋଗ୍ୟ ବ୍ଲକ୍ ନେଇ, ୱିଣ୍ଡୋ ବଡ଼ ହେଲେ ସର୍ବାଧିକ `K64` ପର୍ଯ୍ୟନ୍ତ, ସମସ୍ତ ଡାଗର ଅତିକ୍ରମରେ `InvalidInput`; ଷ୍ଟେଜିଙ୍ଗ ବ୍ଲକ୍ ପୁଲରୁ, ବିଫଳତା କିମ୍ବା ରଦ୍ଦରେ ସିଧା ଫେରାଏ।
- ଦୁଇଟିରୁ ମିଶି ରାଇଟ୍ର ଗ୍ରହୀତ ବାଇଟ୍ ସମସ୍ତ ସଂଖ୍ୟା ଫେରାଏ, ଗଣନା `u64` ଅତିକ୍ରମରେ `InvalidData`।

ଦୁଇଟିର ମାତ୍ର ପାର୍ଥକ୍ୟ ଷ୍ଟେଜିଙ୍ଗ ଉତ୍ସ: ପ୍ରଥମଟି ନିଜ ହୀପ୍ ବ୍ଲକ୍ ଟାଣେ, ପଛଟି ପୁଲ ବ୍ଲକ୍ ପୁନଃବ୍ୟବହାର କରେ।

### ବିକଳ୍ପ ବାଇଟ୍ ହ୍ୟାଣ୍ଡଲ୍

ବିକଳ୍ପ `bytes` ନିର୍ଭରତା ସକ୍ରିୟ ଥିଲେ, `ByteBuf` ଅପରିବର୍ତ୍ତନୀୟ `Bytes` ଅବରାପ କରେ, `ByteBufMut` `BytesMut` ଅବରାପ କରେ, ଦୁଇଟି ମଧ୍ୟା `#[repr(transparent)]`।

- `ByteBuf`: `new`, `into_inner`, `as_inner`, ଏବଂ `Bytes` ସହ ଦ୍ୱିମୁଖୀ ରୂପାନ୍ତର; `IoBuf` ଚାଲାଇରେ, ଟୋକେନ୍ ହେଉଛି `Bytes`।
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` ଏବଂ `SetLen` ଚାଲାଇରେ, ଲେଖାଯିବାଯୋଗ୍ୟ ପତ୍ରାବଲୀ ସମ୍ପୂର୍ଣ୍ଣ ଧାରଣ ଅବମୁଖୀ।

### Features aru compile gates

Default e `std` enabled; off kaa e `#![no_std]` + `alloc` ma compile, `aarch64-unknown-none`, `x86_64-unknown-none` ehi no-OS target ma use hoi.

- `default = ["std"]`: host behavior ehi unchanged rahi.
- `std`: sirf `std::io::Error` ke conversion add karata, aru `hio_trait/std`, `thiserror/std` aru optional `bytes/std` pass-through.
- `bytes`: `ByteBuf` aru `ByteBufMut` enable karata; `bytes` e ni default features off, tai `no_std` ma ehi use hoi.
- Unix e `libc` dependency ke default features off, tai `--no-default-features` ke `#![no_std]` build use hoi.

`std` nahi eile, `BufError` ehi `hio_trait::IoError` ma convert hoi sakata, sirf `std::io::Error` ke conversion gated. Bare-metal target e page-block allocation e global allocator ke `alloc_zeroed` se, release `dealloc` se, `discard_chunk` `false` return karata.

### ତ୍ରୁଟି

`BufError` e `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` aru `OffsetOverflow { off, delta }` teju variant. `std` enabled eile `io::Error` ma conversion unified e `InvalidInput` ma map; ehi feature combination ma `hio_trait::IoError` ma convert hoi sakata.

## ପ୍ରଦର୍ଶନ ପରୀକ୍ଷା ବିସ୍ତୃତ ବିବରଣୀ

${ ./bench/detail.md }
