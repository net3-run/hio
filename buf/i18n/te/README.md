[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio రన్‌టైమ్‌కు బఫర్ పునాది స్థరం, ఏక-కేంద్ర ఈవెంట్ లూప్‌కు సరిపెట్టిన నిల్వ, సాంద్ర దృష్ట్యం, అణు-అపై స్థానిక యజమాన్యం, పేజ్-సరిపెట్టిన పేజ్-బ్లాక్ పూల్, మరియు బాక్సింగ్‌హీన రీడ్/రైట్ కంపోజర్లు.

పూర్తి రీడ్/రైట్ కాల్‌లు కర్నెల్ బఫర్‌ను పట్టుకుంటున్న సమయంలో, యూజర్ స్థితిలో వివక్షాత్మక పాయింటర్‌ను మిగిల్చి ఉండకూడదు, తిరిగి వచ్చిన తర్వాత బఫర్‌ను అదే తీరున 되రప్పించాలి. `hio_buf` ఈ పరిమితులను రకాలగా నిర్ధారిస్తుంది: చిరునామా జీవితకాలంతో క్రింది స్థిరంగా ఉంటుంది, యజమాన్యం మొత్తంగా అందించి తిరిగి నిర్మించబడుతుంది, విఫలం లేదా రద్దు అయితే కూడా అలొకేషన్ లీక్ అవ్వదు.

## ప్రధాన లక్షణాలు

- అందించే సమయంలో అలియాస్ మిగలదు: టోకెన్ మొత్తం బ్లాక్ యజమాన్యాన్ని పట్టుకుంటుంది, కర్నెల్ ఉపయోగించే సమయంలో ఎవెరింగ్ రిఫరెన్స్ ఉండదు.
- చిరునామా స్థిరత్వం: ఇన్‌లైన్ లోడ్‌ను కర్నెల్‌కు అందించే ముందు షేర్డ్ బ్లాక్‌లోకి పెంచబడుతుంది, టోకెన్‌ను తొలగించినా పాయింటర్ చెల్లనిదిగా మారదు.
- సాంద్ర దృష్ట్యం: ఓఫ్‌సెట్‌లు `u32` లో సేవ్ అవుతాయి, పునరావృత కత్తిరింపులకు కొత్త అలొకేషన్ అవసరం లేదు.
- అణు-అపై గణన: ఏక-కేంద్రంలో సాధారణ పూరణిలుతో యజమాని సంఖ్యను నిర్వహిస్తారు, అణు ఆదేశాలు ఆదా అవుతాయి.
- పూల్డ్ జీరో-కాపీ: ఫ్రీజ్ చేయడం యజమాన్యం మాత్రమే రెండు చేతుల్లోకి ఇస్తుంది, బ్లాక్ చివరి దృష్ట్యం విడుదలైనప్పుడు తిరిగి పూల్‌కు అప్పగించబడుతుంది.
- ఖాళీ రికవరీ: యాక్టివ్ హై-వాటర్‌మార్క్ ఆధారంగా మ్యాపింగ్‌ను తీసేయడం లేదా నిర్వహిత పేజ్‌లను అక్కడే విసరణం చేయడం నిర్ణయించబడుతుంది.
- విఫలంలో బఫర్ కోల్వబడదు: కంపోజర్ తప్పును బఫర్‌తో సహా తిరిగి అందిస్తుంది.
- ఎంపికలో ఉన్న `bytes`: `Bytes` మరియు `BytesMut` కు వ్రాప్‌లు అందిస్తుంది.

## ఫైల్ విస్తరణ

- `src/lib.rs`: మోడ్యూల్ ఎగుమతులు, అన్ని పబ్లిక్ రకాలు crate మూలం నుండి import అవుతాయి.
- `src/error.rs`: `BufError` మరియు `io::Error` కు మార్పిడి.
- `src/sys.rs`: ప్రైవేట్ సిస్టమ్ కాల్‌లు, హగ్‌పేజ్ హింట్, పేజ్-బ్లాక్ మ్యాపింగ్ మరియు విడుదల, నిర్వహిత పేజ్ విసరణం.
- `src/raw.rs`: `IoPair`, అలాగే ఎంపికలో ఉన్న `bytes` నియంత్రణ కింద `ByteBuf` మరియు `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` మరియు `AlignedBuf`.
- `src/slice.rs`: `Slice` మరియు రీడ్/రైట్ రెండు వైపుల సబ్-స్లైస్ విస్తరణ లక్షణాలు `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` మరియు టోకెన్‌లు `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` మరియు `CLASS_CNT`.
- `src/comb.rs`: నాలుగు కంపోజర్ లక్షణాలు, అలాగే `copy_managed` మరియు `copy_managed_pooled`.
- `examples/buf_basic.rs`: పూర్తిగా రన్‌ చేయగల డెమో.

## వినియోగం మరియు ఇంటర్‌ఫేస్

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

పూర్తిగా రన్‌ చేయగల డెమో [examples/buf_basic.rs](../../examples/buf_basic.rs) లో ఉంది.

## ఇంటర్‌ఫేస్

### సరిపెట్టిన నిల్వ

`AlignedBuf` మొదటి చిరునామా `ALIGN_4K` (4096 బైట్‌లు) ప్రకారం సరిపెట్టబడింది, స్ట్రక్చర్ 24 బైట్లు ఆక్రమిస్తుంది, ప్రత్యక్ష రీడ్/రైట్‌కు ఉపయోగిస్తారు; ఇది మొత్తం అలొకేషన్‌ను వివక్షగా పట్టుకుంటుంది, అతివెంట్రేడులు దాటించవచ్చు, కానీ రైటాబుల్ బైట్‌లు షేర్ అవ్వవు.

- `try_with_cap` / `with_cap`: `cap` బైట్లు అలొకేట్ చేస్తుంది, కనిపించే పొడవు సున్నా; లేఅౌట్ పట్టించలేనిప్పుడు ముందుది `BufError::CapOverflow` తిరిగిస్తుంది, తర్వాతది నేరుగా పానిక్ అవుతుంది.
- `with_zeroed`: `cap` బైట్లు అలొకేట్ చేసి జీరో ఇనిషియలైజ్ చేస్తుంది, కనిపించే పొడవు కెపాసిటీకి సమానం.
- `from_slice`: అలొకేట్ చేసి `src` ను కాపీ చేస్తుంది, కనిపించే పొడవు స్లైస్ పొడవుకు సమానం.
- `cap` / `len` / `is_empty`: కెపాసిటీ, కనిపించే పొడవు మరియు ఖాళీ తనిఖీ.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: మొదటి బైట్ చిరునామా మరియు కనిపించే ముందు భాగం.
- `clear` / `truncate` / `set_len`: అన్ని బైట్లను దాచడం, ట్రంకేట్, కనిపించే పొడవు సరిపెట్టడం; `set_len` `unsafe`, కెపాసిటీ దాటినప్పుడు కెపాసిటీ వరకు ట్రంకేట్ అవుతుంది.
- `hint_hugepage`: కర్నెల్‌కు ఈ అలొకేషన్‌ను హగ్‌పేజ్‌లతో సపోర్ట్ చేయమని అడుగుతుంది, `false` అంటే సపోర్ట్ లేదు, నిరాకరించబడింది లేదా హింట్ ఇవ్వడానికి బైట్‌లు లేవు.

ఖాళీ విలువ చిరునామా `ALIGN_4K` గల ఎవెరింగ్ పాయింటర్‌ను ఉపయోగిస్తుంది, సున్నా పొడవైన స్లైస్ ఇంకా చెల్లుబాటు అవుతుంది; `Deref`, `AsRef` మరియు `AsMut` అన్నీ కనిపించే ముందు భాగాన్ని పేర్కొంటాయి. `IoBuf` టోకెన్ చిరునామా, కెపాసిటీ మరియు పొడవు, `IoBufMut` అదనంగా మొత్తం కెపాసిటీని కర్నెల్‌కు అందిస్తుంది.

### సాంద్ర దృష్ట్యం

`Slice<B>` అడుగంటి బఫర్ మీద `start..end` ను సేవ్ చేస్తుంది, రెండు ఓఫ్‌సెట్‌లు `u32` గా పీల్చబడతాయి, `Slice<Vec<u8>>` సరిగ్గా 32 బైట్లు, మళ్లీ కత్తిరించినా అలొకేషన్ ఉండదు.

- `Slice::new` / `new_mut`: వరుసగా ఇనిషియలైజ్ చేసిన ముందు భాగం మరియు రైటాబుల్ కెపాసిటీ ప్రకారం శ్రేణిని తనిఖీ చేస్తుంది; బౌండ్స్ బయట ఉంటే `BufError::SliceOutOfBound` తిరిగిస్తుంది, చివరి ఓఫ్‌సెట్ `u32` లో పడకపోతే `CapOverflow` తిరిగిస్తుంది.
- `into_inner` / `as_inner` / `as_inner_mut`: యజమానిని తిరిగి తీసుకోవడం లేదా బాకే చేయడం, తర్వాతి రెండు దృష్ట్యం నుండి బయటపడతాయి.
- `start` / `end` / `range`: దృష్ట్యం అడుగంటి బఫర్‌లోని అభావ ఓఫ్‌సెట్‌లు.
- `sub_slice` / `sub_slice_mut` / `flatten`: కొనసాగుతూ కత్తిరించడం, లేదా రెండు స్థరాల దృష్ట్యాలను ఒక స్థరంలో కలపడం.
- `IoBufExt::try_slice` / `slice`: ప్రతి రీడ్-ఆన్లీ బఫర్‌కు దృష్ట్యం కత్తిరిస్తుంది, `slice` బౌండ్స్ బయట పానిక్ అవుతుంది.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: ప్రతి రైటాబుల్ బఫర్‌కు రైటాబుల్ దృష్ట్యం కత్తిరిస్తుంది.

`Slice` `IoBuf`, `IoBufMut` మరియు `SetLen` ని అమలు చేస్తుంది: డీకంపోజ్ చేసినప్పుడు అడుగంటి చిరునామాను కనిపించే మొదటి చోటకు తొలుస్తుంది, టోకెన్ మొత్తం అలొకేషన్‌ను పట్టుకుంటుంది, రీస్టోర్ చేసినప్పుడు టోకెన్ ప్రకారం అదే దృష్ట్యాన్ని తిరిగి నిర్మిస్తుంది.

### ద్వై-సెగ్మెంట్ వెక్టర్

`IoPair<A, B>` రెండు బఫర్‌ల టూపుల్, ఫీల్డ్‌లు పబ్లిక్, ఒక కాల్‌తో రెండు సెగ్మెంట్లను సమర్పించవచ్చు.

- `new` / `into_inner`: రెండు యజమానులను వ్రాప్ చేయడం మరియు తిరిగి తీసుకోవడం.
- `IoVecBuf`: `vec_len` ఎల్లప్పుడూ 2, `total_len` రెండు ఇనిషియలైజ్డ్ పొడవుల మొత్తం, `into_raw_vec` గరిష్టంగా రెండు ఎంట్రీలు రాయగలదు.
- `IoVecBufMut`: `total_cap` రెండు కెపాసిటీల మొత్తం, `into_raw_mut_vec` గరిష్టంగా రెండు రైటాబుల్ ఎంట్రీలు, `set_vec_len` మొదటి సెగ్మెంట్‌ను నింపిన తర్వాత రెండవదికి అలొకేట్ చేస్తుంది.

మొదటి బఫర్‌ను డీకంపోజ్ చేసిన తర్వాత గార్డ్ ముందుగా టోకెన్‌ను పట్టుకుంటుంది, రెండవ డీకంపోజిషన్ పానిక్ అయితే గార్డ్ మొదటిని రీస్టోర్ చేస్తుంది, లీక్ మరియు డూప్లికేట్ ఫ్రీ యావ్వీ ఉండదు.

### స్థానిక యజమాన్యం

`LocalBuf` మరియు `LocalBufMut` ఒకే కేంద్రానికి చెందినవి, రిఫరెన్స్ కౌంట్ `Cell<u32>` లో ఉంటుంది, రకం `Send` గానీ `Sync` గానీ లేదు.

`LocalBuf` కు మూడు నిల్వ విధానాలు ఉన్నాయి: 23 బైట్లు (`INLINE_CAP`) దాటని లోడ్ విలువలోనే ఉంచబడుతుంది; స్థిర లోడ్ `&'static [u8]` ద్వారా రుణంగా ఉంటుంది; పెద్ద లోడ్లు పంచుకోబడిన బ్లాక్‌లో ఉంచబడతాయి. పంచుకోబడిన బ్లాక్‌కు రెండు హెడ్ రకాలు ఉన్నాయి: సాధారణ బ్లాక్ 16 బైట్ల `RcShared` ని లోడ్‌తో కలిపి ఒకే యాలోకేషన్‌లో ఉంచుతుంది, వేరుచేసిన హెడ్ `DetachedShared` వేరైన యాలోకేషన్‌లో ఉండి, సరి ఓపరిమాణ బేర్ బ్లాక్‌ను సూచిస్తుంది. కేవలం `LocalBuf` మాత్రమే `Clone` అమలు చేస్తుంది: ఇన్లైన్ లోడ్ బైట్-బైట్ కాపీ అవుతుంది, స్థిర లోడ్ పంచుకోబడుతుంది, పంచుకోబడిన బ్లాక్‌కు రెఫ్రెన్స్ కౌంట్ ఒకటి పెరుగుతుంది.

- `new` / `from_static`: ఖాళీ విలువకు అలొకేషన్ లేదు, స్థిర లోడ్ కాపీ అవ్వదు.
- `copy_from_slice`: లోడ్‌ను ఇన్లైన్ విలువ లేదా సాధారణ పంచుకోబడిన బ్లాక్‌లో కాపీ చేస్తుంది.
- `from_vec`: `INLINE_CAP` దాటని లోడ్ ఇన్లైన్‌గా కాపీ అవుతుంది; పెద్ద లోడ్ `Vec` యొక్క హీప్ యాలోకేషన్‌ను నేరుగా స్వీకరిస్తుంది, కాపీ చేయకుండా, పునరియంపించకుండా; ఖాళీ వెక్టర్ సాధారణ కాపీగా ప్రాసెస్ అవ్వడమే కాకుండా తానే విడుదలవుతుంది.
- `len` / `is_empty` / `as_slice`: కనిపించే బైట్‌లు.
- `slice`: ఇన్‌లైన్ లోడ్ కొత్త ఇన్‌లైన్ విలువగా కాపీ అవుతుంది; స్థిర మరియు షేర్డ్ బ్లాక్ జీరో-కాపీ షేర్, షేర్డ్ బ్లాక్ ముందుగా +1 చేసి తర్వాత పాయింటర్‌ను ముందుకు తెస్తుంది.
- `split_to` / `split_off`: నిర్దిష్త స్థానంలో కనిపించే బైట్‌లను రెండుగా విభజిస్తుంది, షేర్డ్ బ్లాక్ రిఫరెన్స్‌ను మాత్రమే పెంచి పాయింటర్‌ను మారుస్తుంది, ఇన్‌లైన్ లోడ్ అదే చోట కాపీ అవుతుంది.
- `try_into_mut`: లోడ్ సాధారణ పంచుకోబడిన బ్లాక్ లేదా వేరుచేసిన హెడ్ బ్లాక్ మరియు `ref_cnt == 1` అయినప్పుడు మాత్రమే విజయం; ఇన్లైన్, స్థిర, ఇంకా ఇతర యజమానులు ఉన్నవారు, మరియు పూల్డ్ బ్లాక్‌లు అన్నీ అదేలా తిరిగి వస్తాయి. వేరుచేసిన హెడ్ బ్లాక్ ఒకేసరి హెడ్‌నుండి వేరుపడి, మూల బేస్ అడ్రస్ మరియు కెపాసిటీ ప్రకారం హెడ్-లేని రాయదగిన బఫర్‌గా తిరిగి మారుతుంది. విజయం వచ్చినప్పుడు `len > 0` అయితే `ptr` నుండి బ్లాక్ చివరవరకు రాబవచ్చు, `len == 0` అయితే పరిమాణాన్ని నేరుగా పునర్లబ్ధి చేస్తుంది.

`LocalBuf` యొక్క `IoBuf::into_raw` ఖాళీ కాని ఇన్‌లైన్ లోడ్‌ను ముందుగా షేర్డ్ బ్లాక్‌లోకి పెంచుతుంది, టోకెన్‌ను తొలగించినా కర్నెల్‌కు అందించిన చిరునామా చెల్లనిదిగా మారదు; ఖాళీ ఇన్‌లైన్ పొడవు సున్నా గల ఎవెరింగ్ చిరునామాను తిరిగిస్తుంది. టోకెన్ `LocalRaw` మూల విలువను పూర్తిగా పట్టుకుంటుంది, `from_raw` నేరుగా తిరిగి తీసుకుంటుంది.

`LocalBufMut` కు ఇన్లైన్ మార్గం లేదు, `Clone` కూడా అమలు చేయదు: `with_cap` అనేది `cap > 0` అయినప్పుడు ఖచ్చితంగా `cap` బైట్ల హెడ్-లేని బేర్ బ్లాక్‌ను యాలోకేట్ చేస్తుంది, ఏ హెడ్ కూడా చేర్చదు, కాబట్టి 4 KiB అడిగితే యాలోకేటర్ యొక్క 4 KiB సైజ్ క్లాస్‌ను ఖచ్చితంగా అందుకుంటుంది; `cap == 0` అయితే `new` లాగా యాలోకేషన్ లేదు. ఏకాగ్రమైన దీక్షనాబద్ధం బేర్ బ్లాక్‌ను నేరుగా విడుదల చేస్తుంది.

- `len` / `cap` / `is_empty` / `remaining_mut`: కనిపించే పొడవు, కెపాసిటీ, ఖాళీ తనిఖీ మరియు మిగిలిన రైటాబుల్.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: కనిపించే బైట్‌ల రీడ్/రైట్ మరియు పొడవు సరిపెట్టడం, `set_len` `unsafe`.
- `clear`: అన్ని బైట్లను దాచివేస్తుంది, మరియు అది ఏకైక యజమాని అయినప్పుడు బ్లాక్ మొదలకు తొలిగిపోయిన ప్రీఫక్స్‌ను కెపాసిటీలోకి తిరిగి కలుపుతుంది; వేరుచేసిన హెడ్ బ్లాక్ ఒకేసరి హెడ్‌నుండి వేరుపడి, హెడ్-లేని స్థితికి తిరిగి వస్తుంది.
- `reserve`: మిగిలి ఉన్న కెపాసిటీ సరిపోతున్నప్పుడు యాలోకేషన్ చేయదు; ఏకైక యజమాని మరియు పూర్తి బ్లాక్ సరిపోతున్నప్పుడు ప్రీఫక్స్‌ను బ్లాక్ మొదలకు తిరిగి చేరుస్తుంది మరియు ప్రీఫక్స్‌ను పునర్లబ్ధి చేస్తుంది; లేకపోతే కొత్త బేర్ బ్లాక్‌ను యాలోకేట్ చేస్తుంది, కెపాసిటీ `len + additional`, `GROW_MIN` (64), మరియు పాత కెపాసిటీ రెట్టింపు – మూడింటీ అధికం తీసుకుని, తరువాత ప్రీఫక్స్‌ను కాపీ చేస్తుంది.
- `put_slice` / `put_u8`: ముందుగా స్థలాన్ని హామీ ఇచ్చి తర్వాత అప్‌ఎండ్ చేస్తుంది.
- `split_to_frozen` / `freeze`: మొదటి `at` బైట్లు లేదా పూర్తి భాగాన్ని రీడ్-ఓన్లీ `LocalBuf` గా జింకబెట్టి, ముడతగని విలువతో ఒకే బ్లాక్‌ను పంచుకోవడం, శ్రేణులు అతిచేయవు; హెడ్-లేని బ్లాక్ మొదటిసారి పంచుకునేటప్పుడు వేరుచేసిన హెడ్ చేరుస్తోంది, `freeze` అనేది `INLINE_CAP` దాటని లోడ్‌లను ఇన్లైన్ కాపీగా మార్చి బేర్ బ్లాక్‌ను విడుదల చేస్తుంది.

`LocalMutRaw` కర్నెల్‌కు అందించే టోకెన్; `LocalBufMut` యొక్క `into_raw` దాని కనిపించే ముందు భాగాన్ని అందిస్తుంది, `into_raw_mut` మొత్తం కెపాసిటీని అందిస్తుంది.

### పేజ్-బ్లాక్ పూల్

`SizeClass` ఐదు స్థాయిల బ్లాక్ పరిమాణాలు, `CLASS_CNT` 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` వరుసగా 1, 2, 4, 16 మరియు 64 KB.
- `block_per_arena`: మొదటి మూడు స్థాయిల ప్రతి పేజ్-బ్లాక్ అరీనాకు 64 బ్లాక్‌లు, `K16` కు 32 బ్లాక్‌లు, `K64` కు 16 బ్లాక్‌లు.
- `arena_byte_len`: బ్లాక్ పరిమాణం × బ్లాక్ సంఖ్య, ఎల్లప్పుడూ 4KB యొక్క పూర్ణగుణం.
- `for_size`: ఆ పరిమాణానికి సరిపోయే కనిష్ట స్థాయి, సున్నా లేదా 64 KB దాటితే `None` తిరిగిస్తుంది.

`PoolCfg` రికవరీ పద్ధతిని వివరిస్తుంది, `new` డీఫాల్ట్‌గా పేజ్-బ్లాక్ అరీనాలు క్షేమంగా ఉంచదు, రెండు సంకలన ఖాళీ బీట్ల తర్వాత మాత్రమే రికవర్ చేస్తుంది.

- `with_min_keep_arena` / `min_keep_arena`: ప్రతి స్థాయి ఖాళీగా ఉన్నప్పుడు కనిష్టంగా ఉంచాల్సిన పేజ్-బ్లాక్ అరీనాల సంఖ్య.
- `with_idle_tick_min` / `idle_tick_min`: ఎంత సంకలన ఖాళీ బీట్ల తర్వాత రికవరీ అనుమతించబడుతుంది.

`BufPool` ఒకే కోర్ లోపై ప్రయోగపరంగా ఐదు టియర్ల పేజ్-బ్లాక్ ప్రాంతాలను పట్టుకుంటుంది, ప్రతి పేజ్-బ్లాక్ ప్రాంతం కేర్నల్ నుండి నేరుగా మ్యాప్ అవుతుంది, బ్లాక్ స్థితిని `u64` బిట్‌మ్యాప్‌లో కుదించబడుతుంది: మొదటి 64 పేజ్-బ్లాక్ ప్రాంతాల అందుబాటులో ఉన్న బిట్లు బకెట్ పై ఇన్లైన్‌గా ఉంటాయి, మరికొన్ని సప్లిమెంటరీ బిట్‌మ్యాప్‌లో ఉంచబడతాయి. యాలోకేషన్ మరియు రిటర్న్ ఇన్లైన్ హాట్ పాథ్‌లు; రిటర్న్ సమయంలో కేవలం పేజ్-బ్లాక్ ప్రాంతం పూర్తిగా నిండిన స్థితి నుండి ఖాళీ బ్లాక్‌లు ఉన్న స్థితికి మారినప్పుడు మాత్రమే అందుబాటు బిట్‌ను రస్తుంది, ఇతర సందర్భాల్లో బిట్‌మ్యాప్‌ను స్పృశించదు. బకెట్ స్థితి `UnsafeCell` లో ఉంచబడుతుంది, ప్రతి ఆపరేషన్ ఒకే కాల్ లోపై ఒకసారి మాత్రమే ఎక్స్‌క్లసివ్ బోరో తీసుకుని వెంటనే ముగుస్తుంది, బోరో విరుద్ధాలు ఏర్పడవు, `RefCell` రన్‌టైమ్ చెక్‌ల కూడా చెల్లించదు; `handle_cnt` ని గ్రిప్‌లో మొదటి ఫీల్డ్‌గా ఉంచారు, `Rc` కౌంట్ మరియు మొదటి బకెట్ హాట్ ఫీల్డ్‌లతో మొదటి కేష్ లైన్‌ను పంచుకుంటుంది, రిటర్న్ మార్గం ముందు దాన్ని చదివి, తరువాత ఖాళీ స్థితిని స్పృశించాలో అని నిర్ణయించుతుంది.

- `new` / `with_cfg` / `cfg`: పూల్‌ను సృష్టించడం మరియు పద్ధతిని చదవడం లేదా సెట్ చేయడం.
- `alloc` / `alloc_for`: నిర్దిష్ట స్థాయిని లేదా కనిష్ట సామర్థ్య పరిమాణ బ్లాక్‌ను అప్పు ఇస్తుంది, తర్వాతది సున్నా మరియు అతిపెద్ద పరిమాణాలకు `None` తిరిగిస్తుంది.
- `trim_idle_rss`: ఏకాంశ ననోసెకన్ రీడింగ్‌ను అందుకుంటుంది, పూర్ణాంక డ్గ్‌నెంట్డ్ వెయిటెడ్ మూవింగ్ అవరేజ్ ద్వారా హై-వాటర్‌మార్క్‌ను అంచనా వేసి, ఖాళీ పేజ్-బ్లాక్ అరీనాల మ్యాపింగ్‌ను తీసివేయడం లేదా నిర్వహిత పేజ్‌లను అక్కడే విసరణం చేయడం, రికవర్ చేసిన సంఖ్యను తిరిగిస్తుంది.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: యాక్టివ్ బ్లాక్‌లు, మ్యాప్డ్ పేజ్-బ్లాక్ అరీనాలు మరియు మ్యాప్డ్ బైట్ల సంఖ్య.
- క్లోన్ హ్యాండుల్ కౌంట్‌ను మాత్రమే పెంచుతుంది; చివరి హ్యాండుల్ విడుదలయినప్పుడు, పూర్తిగా ఖాళీ అరీనాలు నేరుగా అన్‌మ్యాప్ అవుతాయి, బజీ అరీనాలు చివరి బ్లాక్ తిరిగి వచ్చినప్పుడు తాము విడుదల అవుతాయి.
- `ReclaimHook` ని అమలు చేస్తుంది, `on_reclaim` `trim_idle_rss` కు ఫార్వర్డ్ అవుతుంది.

`PooledBuf` అప్పు తీసుకున్న రైటాబుల్ బ్లాక్, డీస్ట్రకట్, ఫ్రీజ్ లేదా టోకెన్ విడుదల అయినప్పుడు బ్లాక్ అరీనాకు తిరిగి అందించబడుతుంది.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: కనిపించే పొడవు, బ్లాక్ పరిమాణం, స్థాయి మరియు పొడవు సరిపెట్టడం.
- `as_slice` / `as_mut_slice` / `set_len`: కనిపించే బైట్‌లు మరియు `unsafe` పొడవు సరిపెట్టడం.
- `freeze`: కనిపించే బైట్లను `LocalBuf` గా ఫ్రీజ్ చేస్తుంది, హెడర్‌ను కస్టమ్ ఫ్రీ కాల్‌బ్యాక్ గల బ్లాక్ హెడర్‌గా మార్చుతుంది; పూల్ హ్యాండుల్‌లు అన్నీ విడుదల అయినా, చివరి దృష్ట్యం డీస్ట్రక్ట్ అయినప్పుడు బ్లాక్ సరైన అరీనాకు తిరిగి అందించబడుతుంది, ఖాళీ విలువ నేరుగా తిరిగి అందించబడుతుంది.
- `IoBuf`, `IoBufMut` మరియు `SetLen` ని అమలు చేస్తుంది; టోకెన్ `PooledRaw` మొత్తం బ్లాక్‌ను పట్టుకుంటుంది.

### కంపోజర్లు

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` మరియు `WriteAtRentExt` అన్ని సరిపోలిన స్ట్రీమ్‌లకు ఆటోమేటిక్‌గా అమలు అవుతాయి, నేటివ్ `impl Future` తిరిగిస్తాయి, బాక్సింగ్ ఉండదు.

- `read_exact`: `0..buf_cap()` ని నింపుతుంది; మొదటి మార్గంలో బఫర్‌ను ప్రవాహానికి నేరుగా అందిస్తుంది, `Slice` తో కప్పదు, నిండితే వెంటనే తిరుగుతుంది, పాక్షిక రీడింగ్ లేదా `Interrupted` వచ్చినప్పుడు మాత్రమే రీజ్యూమ్ లూప్‌లోకి వస్తుంది; కెపాసిటీ సున్నం అయితే నేరుగా విజయం, `u32::MAX` దాటితే అందించ기 ముందే తోసివేతిస్తుంది; 소ర్స్ ముందుగా ముగిస్తే `UnexpectedEof` ని తెలియజేస్తుంది, ప్రవాహం బఫర్‌ను తగ్గించితే `InvalidData` ని తెలియజేస్తుంది.
- `write_all`: అంతా ఇనిషియलाइజ్ చేయబడిన ప్రీఫక్స్‌ను రాస్తుంది; మొదటి మార్గంలో ఒకేలా బఫర్‌ను నేరుగా అందిస్తుంది, ఒకసారి రాయగానే తిరుగుతుంది; రసీవర్ ఒక బైట్ కూడా ఆగినా `WriteZero` ని తెలియజేస్తుంది.
- `write_vec_all`: `total_len` ప్రకారం మొత్తం వెక్టర్‌ను రాయడం, పార్షియల్ రైట్ తర్వాత అంతర్గత కర్సర్ అనుమతించిన బైట్లను దాచుతుంది, తర్వాత రౌండ్ సరైన స్థానం నుండి కొనసాగుతుంది.
- `read_exact_at`: `&self` తో `off` నుండి కంటిన్యూయస్ లోక్‌డ్ రీడ్, ఓఫ్‌సెట్ ప్రగతిని అనుసరించి ముందుకు వెళ్తుంది; ఓఫ్‌సెట్ మొత్తం `u64` దాటితే `BufError::OffsetOverflow`.
- `write_all_at`: `&mut self` తో వివక్షాత్మక లోక్‌డ్ రైట్, అదే హ్యాండుల్ పై రైట్లు కలవరపడకుండా ఉంటుంది.

ప్రతి మెథడ్ తప్పు వచ్చినప్పుడు బఫర్ తప్పితో సహా తిరిగిస్తుంది.

### మేనేజ్డ్ కాపీ

`copy_managed` మరియు `copy_managed_pooled` మేనేజ్డ్ రీడర్ ప్రతిసారి అప్పు తీసుకున్న విండోను రైట్-అండ్‌కు రాయడం, విండో ముందుగా స్టేజ్‌లోకి కాపీ అయి, తర్వాత `consume` ద్వారా రిటైర్ అయి, అప్పుడు రైట్ సమర్పించబడుతుంది, అందుకే రైట్ రీడర్ యొక్క రింగ్ బఫర్‌ను బాకే చేయదు.

- `copy_managed`: మొదటి రౌండ్‌లో ఖచ్చితంగా 64 KB హెడ్-లేని `LocalBufMut` ట్రాన్సియంట్ ని యాలోకేట్ చేస్తుంది, తరువాత ప్రతి రౌండ్‌లో `clear` తర్వాత `put_slice` చేస్తుంది.
- `copy_managed_pooled`: మొదటి రౌండ్‌లో విండో పరిమాణం ప్రకారం పూల్ నుండి కనిష్ట సామర్థ్య బ్లాక్‌ను తీసుకుంటుంది, విండో పెరిగితే గరిష్టంగా `K64` వరకు పెంచుతుంది, అన్ని స్థాయిలను దాటితే `InvalidInput`; స్టేజ్ బ్లాక్ పూల్ నుండి, విఫలం లేదా రద్దు అయితే నేరుగా తిరిగి అందించబడుతుంది.
- రెండూ రైట్-అండ్ అనుమతించిన మొత్తం బైట్ల సంఖ్యను తిరిగిస్తాయి, కౌంట్ `u64` దాటితే `InvalidData`.

రెండూలో తేడా స్టేజ్ మూలం మాత్రమే: ముందుది తానే హీప్ బ్లాక్ నిర్మిస్తుంది, తర్వాతది పూల్ బ్లాక్‌ను మళ్లీ ఉపయోగిస్తుంది.

### ఎంపికలో ఉన్న బైట్ హ్యాండుల్‌లు

ఎంపికలో ఉన్న `bytes` నియంత్రణను ప్రారంభించినప్పుడు, `ByteBuf` మ్యుటేబుల్-అప్ `Bytes` ను వ్రాప్ చేస్తుంది, `ByteBufMut` `BytesMut` ను వ్రాప్ చేస్తుంది, రెండూ `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, మరియు `Bytes` తో ద్విదిశ మార్పిడి; `IoBuf` ని అమలు చేస్తుంది, టోకెన్ అదే `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` మరియు `SetLen` ని అమలు చేస్తుంది, రైటాబుల్ చిరునామా మొత్తం కెపాసిటీని కవర్ చేస్తుంది.

### తప్పులు

`BufError` కు `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` మరియు `OffsetOverflow { off, delta }` మూడు వేరియంట్‌లు ఉన్నాయి, `io::Error` కు మార్చినప్పుడు అన్నీ `InvalidInput` కు మ్యాప్ అవుతాయి.
