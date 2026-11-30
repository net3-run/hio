[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio இயங்குநேரத்தின் பிஃபர் அடிப்படை அடுக்கு; ஒற்றை-கர்னல் நிகழ்வு வளையத்திற்கு அமைப்பு-சீரான சேமிப்பு, குருட்புள்ளக் காட்சிகள், அணுமையற்ற உள்ளூர் சொத்தேர், பக்க-சீரான பக்க-அங்கப் பெட்டி, மற்றும் பெட்டிப்படுத்தப்படாத வாசி/எழுத்து இணைப்பிகள்.

முடிவு-வகை வாசி/எழுத்து அழைப்புகள் கர்னல் பிஃபரைப் பிடித்துள்ள நேரத்தில் பயனர்-நிலையில் தனிச்சொந்த முகவரியை விடக்கூடாது; திரும்பிய பின் பிஃபர் அசையாத நிலையில் திருப்பப்பட வேண்டும். `hio_buf` இந்தக் கட்டுப்பாடுகளை வகையாக உறுதிப்படுத்துகிறது: முகவரி வாழ்க்கைக்காலத்தில் நிலையானது, சொத்தின் முழுமை வழங்கப்பட்டு மீண்டும் கட்டமைக்கப்படுகிறது, தோல்வியோ ரத்துசெய்தாலும் ஒதுக்கீடு கசிவதில்லை.

## முக்கிய அம்சங்கள்

- பரிமாற்றத்தில் பெயர்-குறிப்பு இல்லை: டோக்கன் முழு அங்கத்தின் சொத்தைப் பிடிக்கிறது, கர்னல் பயன்படுத்தும் நேரத்தில் தொலைந்த குறிப்புகள் இல்லை.
- முகவரி நிலைமை: இணை-உள்ளடக்கம் கர்னலுக்கு அளிக்கும் முன் பகிர்வு அங்கத்தில் உயர்த்தப்படுகிறது, டோக்கனை நகர்த்தினாலும் முகவரி செயலிழக்காது.
- குருட்புள்ளக் காட்சி: இடப்பெயர்ச்சிகள் `u32`-ல் சேமிக்கப்படுகின்றன, மீள்வெட்டு ஒதுக்கீட்டில்லை.
- அணுமையற்ற எண்ணுரைப்பு: ஒற்றை-கர்னலில் சாதாரண முழுெண் மூலம் சொத்தேற்ப எண்ணிக்கை காக்கப்படுகிறது, அணுக் கட்டளைகள் தவிர்க்கப்படுகின்றன.
- பெட்டி-சார்ந்த சுழிய-நகல்: முடக்குதல் சொத்தை மட்டுமே மாற்றுகிறது, அங்கம் கடைசி காட்சி விடுதலையாகும்போது திருப்பப்படுகிறது.
- காலி மீட்பு: செயலில் உள்ள உயர்நிலை அடிப்படையில் அமைப்பை நீக்குவதோ நிரந்தரப் பக்கங்களை இடப்படியே தூக்கிப்போடுவதோ என்பதைத் தீர்மானிக்கிறது.
- தோல்வியில் பிஃபர் இழக்காது: இணைப்பி தவற்றைப் பிஃபருடன் சேர்த்துத் திருப்பி அளிக்கிறது.
- விருப்பத்திற்குரிய `bytes`: `Bytes` மற்றும் `BytesMut` ஆக்ரமிகளை வழங்குகிறது.

## கோப்பு அமைப்பு

- `src/lib.rs`: மடூல வெளியீடு, அனைத்து பொதுவான வகைகளும் க்ரேட் மூலத்திலிருந்து உள்மொழியப்படுகின்றன.
- `src/error.rs`: `BufError` மற்றும் `io::Error`-க்கு மாற்றம்.
- `src/sys.rs`: தனியார் அமைப்பு அழைப்புகள், பெரி-பக்க குறிப்பு, பக்க-அங்க அமைப்பு மற்றும் விடுதல், நிரந்தரப் பக்கங்களைத் தூக்கிப்போடுதல்.
- `src/raw.rs`: `IoPair`, மற்றும் விருப்பத்திற்குரிய `bytes` சார்பின் கீழ் `ByteBuf` மற்றும் `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` மற்றும் `AlignedBuf`.
- `src/slice.rs`: `Slice` மற்றும் வாசி/எழுத்து இரு பக்கங்களுக்கும் வெட்டு விரிவு அம்சங்கள் `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` மற்றும் டோக்கன்கள் `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` மற்றும் `CLASS_CNT`.
- `src/comb.rs`: நான்கு இணைப்பி அம்சங்கள், மற்றும் `copy_managed` மற்றும் `copy_managed_pooled`.
- `examples/buf_basic.rs`: முழுமையான இயக்க-சாத்தியமான சான்று.

## பயன்பாடு மற்றும் இடைமுகம்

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

முழுமையான இயக்க-சாத்தியமான சான்று [examples/buf_basic.rs](../../examples/buf_basic.rs)-இல் காணலாம்.

## இடைமுகம்

### அமைப்பு-சீரான சேமிப்பு

`AlignedBuf`-இன் தொடக்க முகவரி `ALIGN_4K` (4096 பைட்கள்) அமைப்பில் சீரானது, கட்டமைப்பு 24 பைட்களைப் பிடிக்கிறது, நேரடி வாசி/எழுத்திற்குப் பயன்படுகிறது; இது முழு ஒதுக்கீட்டையே தனியாக வைக்கிறது, தூரிகளிற்கிடையே நகர்த்தலாம், ஆனால் எழுதக்கூடிய பைட்களைப் பகிர்ந்து கொள்ளாது.

- `try_with_cap` / `with_cap`: `cap` பைட்கள் ஒதுக்கப்படுகின்றன, காணும் நீளம் சுழியம்; அமைப்பைப் பிரதிநிதிப்படுத்த முடியாதபோது முதலில் `BufError::CapOverflow` திருப்பி அளிக்கிறது, இரண்டாவது நேரடியாகப் புகரிக்கும்.
- `with_zeroed`: `cap` பைட்கள் ஒதுக்கப்பட்டு சுழிய-திருத்தப்படுகின்றன, காணும் நீளம் திறனிற்குச் சமம்.
- `from_slice`: ஒதுக்கப்பட்டு `src` நகலெடுக்கப்படுகிறது, காணும் நீளம் பகுதி நீளத்திற்குச் சமம்.
- `cap` / `len` / `is_empty`: திறன், காணும் நீளம் மற்றும் காலி-சோதனை.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: முதல் பைட் முகவரி மற்றும் காணும் முன்சர்படி.
- `clear` / `truncate` / `set_len`: அனைத்து பைட்களையும் மறை, வெட்டு, காணும் நீளத்தைத் திருத்த; `set_len` `unsafe`, திறனைத் தாண்டும்போது திறனுக்கு வெட்டு.
- `hint_hugepage`: கர்னலுக்கு இந்த ஒதுக்கீட்டைப் பெரி-பக்கங்களால் ஆதரிக்க வேண்டுமென்று கேட்கிறது, `false` ஆதரவு இல்லை, நிராகரிக்கப்பட்டது அல்லது குறிப்பிடக்கூடிய பைட்கள் இல்லை என்று காட்டുന്നു.

காலி மதிப்பு `ALIGN_4K` முகவரியுள்ள தொலைந்த குறிப்பைப் பயன்படுத்துகிறது, சுழிய-நீள பகுதி இன்னும் சரியானது; `Deref`, `AsRef` மற்றும் `AsMut` அனைத்தும் காணும் முன்சர்படியைச் சேர்க்கின்றன. `IoBuf` டோக்கன் முகவரி, திறன் மற்றும் நீளம், `IoBufMut` மேலும் முழு திறனையும் கர்னலுக்கு அளிக்கிறது.

### குருட்புள்ளக் காட்சி

`Slice<B>` அடிப்படை பிஃபரின் மேல் `start..end`-ஐ சேமிக்கிறது, இரண்டு இடப்பெயர்ச்சிகள் `u32`-ஆக அழுத்தப்படுகின்றன, `Slice<Vec<u8>>` சரியாக 32 பைட்கள், மீள்வெட்டு ஒதுக்கீட்டில்லை.

- `Slice::new` / `new_mut`: முறையே திருத்த-முன் முன்சர்படி மற்றும் எழுதக்கூடிய திறன் அடிப்படையில் வரம்பைச் சோதிக்கிறது; எல்லை-தாண்டல் `BufError::SliceOutOfBound` திருப்பி அளிக்கிறது, இறுதி இடப்பெயர்ச்சி `u32`-இல் பொருந்தாதபோது `CapOverflow` திருப்பி அளிக்கிறது.
- `into_inner` / `as_inner` / `as_inner_mut`: சொத்தைப் பெற அல்லது பதிய, பின்னரு இரண்டும் காட்சியை விட்டு வெளியேறுகின்றன.
- `start` / `end` / `range`: காட்சியின் அடிப்படை பிஃபரில் தனி-இடப்பெயர்ச்சிகள்.
- `sub_slice` / `sub_slice_mut` / `flatten`: தொடர்ந்து வெட்டு, அல்லது இரு அடுக்குக் காட்சிகளை ஒரு அடுக்காக இணை.
- `IoBufExt::try_slice` / `slice`: ஒவ்வொரு வாசி-மட்ட பிஃபருக்கும் காட்சியை வெட்டு, `slice` எல்லை-தாண்டலில் புகரிக்கும்.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: ஒவ்வொரு எழுதக்கூடிய பிஃபருக்கும் எழுதக்கூடிய காட்சியை வெட்டு.

`Slice` `IoBuf`, `IoBufMut` மற்றும் `SetLen`-ஐச் செயல்படுத்துகிறது: பிரிக்கும்போது அடிப்படை முகவரியை காணும் தொடக்கத்திற்கு முன்னேற்றுகிறது, டோக்கன் முழு ஒதுக்கீட்டை வைக்கிறது, மீட்டமைக்கும்போது டோக்கன் அடிப்படையில் அதே காட்சியை மீண்டும் கட்டமைக்கிறது.

### இரு-பகுதி வெக்டர்

`IoPair<A, B>` இரு பிஃபர்களின் ஜோடி, புலங்கள் பொதுவானவை, ஒரு அழைப்பில் இரு பகுதிகளையும் சமர்ப்பிக்கலாம்.

- `new` / `into_inner`: இரு சொத்தேர்ப்பாளர்களைப் பொதிக்கவும் பெறவும்.
- `IoVecBuf`: `vec_len` எப்போதும் 2, `total_len` இரு திருத்த-முன் நீளங்களின் கூட்டுத்தொகை, `into_raw_vec` அதிகபட்சம் இரு அட்டவணை உருப்படிகளை எழுதுகிறது.
- `IoVecBufMut`: `total_cap` இரு திறன்களின் கூட்டுத்தொகை, `into_raw_mut_vec` அதிகபட்சம் இரு எழுதக்கூடிய அட்டவணை உருப்படிகளை எழுதுகிறது, `set_vec_len` முதல் பகுதியை நிரப்பிவிட்டு இரண்டாவது பகுதியை ஒதுக்குகிறது.

முதல் பிஃபரைப் பிரித்த பின் காவலர் முதலில் டோக்கனைப் பிடிக்கிறார், இரண்டாவது பிரிப்பு புகரிக்கும்போது காவலர் முதல் பகுதியை மீட்டமைக்கிறார், கசிவும் இருமுறை விடுதலையும் இல்லை.

### உள்ளூர் சொத்தேர்

`LocalBuf` மற்றும் `LocalBufMut` ஒரு கர்னலுக்கு மட்டுமே சேர்ந்தவை, குறிப்பு எண்ணு `Cell<u32>`-இல் வைக்கப்படுகிறது, வகைகள் இரண்டும் `Send` அல்லாமலும் `Sync` அல்லாமலும் அடையாளப்படுத்தப்பட்டுள்ளன.

`LocalBuf`-க்கு மூன்று சேமிப்பு முறைகள் உள்ளன: 23 பெய்க்களுக்குள் (`INLINE_CAP`) இருக்கும் சுமை மதிப்பிலேயே வைக்கப்படும்; நிலையான சுமை `&'static [u8]`-ஐ வடிகட்டுகிறது; பெரிய சுமைகள் பகிர்வுப் பகுதியில் வைக்கப்படுகின்றன. பகிர்வுப் பகுதிக்கு இரண்டு தலைப்பு வகைகள்: சாதாரண பகுதி 16 பெய்க்கள் `RcShared`-ஐ சுமையுடன் ஒரே ஒதுக்கலில் வைக்கிறது; பிரித்த தலைப்பு `DetachedShared` தனியாக ஒதுக்கப்பட்டு, துல்லியமான அளவின் உறைப் பகுதியைச் சுட்டுகிறது. `LocalBuf` மட்டுமே `Clone`-ஐ செயல்படுத்துகிறது: இணை சுமை பெய்-பெய்யாக நகலெடுக்கப்படும், நிலையான சுமை பகிர்ந்து கொள்ளப்படும், பகிர்வுப் பகுதியின் எண்ணிக்கை ஒன்று கூடும்.

- `new` / `from_static`: காலி மதிப்பு ஒதுக்கீடில்லை, நிலையான உள்ளடக்கம் நகலெடுக்கப்படாது.
- `copy_from_slice`: சுமையை இணை மதிப்பிலோ அல்லது சாதாரண பகிர்வுப் பகுதியிலோ நகலெடுக்கிறது.
- `from_vec`: `INLINE_CAP`-க்குள் இருக்கும் சுமை இணையாக நகலெடுக்கப்படும்; பெரிய சுமை `Vec`-இன் ஸ்டீக் ஒதுக்கலை நேரடியாகக் கையேற்கிறது — நகலெடுப்பதில்லை, மறு-ஒதுக்கல் இல்லை; காலி வெக்டர் சாதாரண நகலெடுப்பாகக் கையாளப்பட்டு தானாக விடுவிக்கப்படும்.
- `len` / `is_empty` / `as_slice`: காணும் பைட்கள்.
- `slice`: இணை-உள்ளடக்கம் புதிய இணை-மதிப்பாக நகலெடுக்கப்படுகிறது; நிலையான மற்றும் பகிர்வு அங்கம் சுழிய-நகல் பகிர்வு, பகிர்வு அங்கம் முதலில் ஒன்று சேர்த்து பின் முகவரி முன்னேற்றம்.
- `split_to` / `split_off`: குறிப்பிட்ட இடத்தில் காணும் பைட்களை இரண்டாகப் பிரிக்கிறது, பகிர்வு அங்கம் குறிப்பு மட்டுமே சேர்த்து முகவரியை நகர்த்துகிறது, இணை-உள்ளடக்கம் இடப்படியே நகலெடுக்கப்படுகிறது.
- `try_into_mut`: சுமை சாதாரண பகிர்வுப் பகுதியாகவோ அல்லது பிரித்த தலைப்புப் பகுதியாகவோ இருந்து `ref_cnt == 1` ஆக இருந்தால் மட்டுமே வெற்றி; இணை, நிலையான, மற்ற உரிமையாளர்கள் இருப்பது, மற்றும் குழுவாக்கப்பட்ட பகுதிகள் அப்படியே திருப்பப்படும். பிரித்த தலைப்புப் பகுதி தலைப்பையும் ஒரே நேரத்தில் பிரித்து, அடாவடி முகவரியும் ஏற்பு திறனும் மூலம் தலைப்பிலான எழுதக்கூடிய பஸ்ஃபரா மீட்டமைக்கப்படுகிறது. வெற்றியில் `len > 0` எனில் `ptr`-இலிருந்து பகுதி முனை வரை எழுதக்கூடியது; `len == 0` எனில் முன்னோட்டம் நேரடியாக மீட்கப்படுகிறது.

`LocalBuf`-இன் `IoBuf::into_raw` காலி-அல்லாத இணை-உள்ளடக்கத்தை முதலில் பகிர்வு அங்கத்தில் உயர்த்துகிறது, டோக்கனை நகர்த்தினாலும் கர்னலுக்கு அளித்த முகவரி செயலிழக்காது; காலி இணை-உள்ளடக்கம் நீளம்-சுழிய தொலைந்த முகவரியைத் திருப்பி அளிக்கிறது. டோக்கன் `LocalRaw` மூல மதிப்பை முழுமையாகப் பிடிக்கிறது, `from_raw` நேரடியாகப் பெறுகிறது.

`LocalBufMut`-இல் இணை பாதை இல்லை, `Clone`-ஐ செயல்படுத்துவதும் இல்லை: `with_cap`-இல் `cap > 0` எனில் துல்லியமாக `cap` பெய்க்களின் தலைப்பிலான உறைப் பகுதியை நேரடியாக ஒதுக்குகிறது, எந்தத் தலைப்பும் இல்லாமல் — எனவே 4 KiB கோரிக்கை ஆளப்பெருக்கியின் 4 KiB அளவு வகுப்பில் துல்லியமாக விழுகிறது; `cap == 0` எனில் `new`-போல் ஒதுக்கல் இல்லை. தனி அழிப்பான் உறைப் பகுதியை நேரடியாக விடுவிக்கிறது.

- `len` / `cap` / `is_empty` / `remaining_mut`: காணும் நீளம், திறன், காலி-சோதனை மற்றும் மீதமுள்ள எழுதக்கூடியது.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: காணும் பைட்களின் வாசி/எழுத்து மற்றும் நீளம் திருத்தம், `set_len` `unsafe`.
- `clear`: அனைத்து பெய்க்களையும் மறைக்கிறது; இது தனி உரிமையாளராக இருந்தால் பகுதி தலைப்பில் காலியான முன்னோட்டத்தை ஏற்பு திறனுக்கு மீண்டும் சேர்த்து எண்ணுகிறது; பிரித்த தலைப்புப் பகுதி தலைப்பையும் ஒரே நேரத்தில் பிரித்து, தலைப்பிலான நிலைக்கு மீட்டமைக்கிறது.
- `reserve`: எஞ்சிய ஏற்பு திறன் போதுமானால் ஒதுக்கல் இல்லை; தனி உரிமையாளராகவும் முழு பகுதியும் போதுமானதாகவும் இருந்தால் முன்னோட்டத்தை பகுதி தலைக்கு நகர்த்தி முன்னோட்டத்தை மீட்கிறது; அல்லது புதிய உறைப் பகுதியை ஒதுக்குகிறது — ஏற்பு திறன் `len + additional`, `GROW_MIN` (64) மற்றும் பழைய ஏற்பு திறனின் இருமடங்கு — இவற்றில் அதிகபட்சமாக எடுக்கப்படுகிறது, பின்னர் முன்னோட்டம் நகலெடுக்கப்படுகிறது.
- `put_slice` / `put_u8`: முதலில் இடம் உறுதிசெய்து பின் சேர்க்கிறது.
- `split_to_frozen` / `freeze`: முதல் `at` பெய்க்களையோ அல்லது முழுத்தொகுதியையோ படிப்பு-மட்டும் `LocalBuf`-ஆக உறைமார்க்கிறது; மாறக்கூடிய மதிப்போடு ஒரே பகுதியைப் பகிர்ந்து கொண்டு வரம்புகள் ஒன்றுக்கொன்று மோதவில்லை; தலைப்பிலான பகுதி முதல் முறை பகிர்வதில் பிரித்த தலைப்பு சேர்க்கப்படுகிறது; `freeze` `INLINE_CAP`-க்குள் இருக்கும் சுமையை இணையாக நகலெடுத்து உறைப் பகுதியை விடுவிக்கிறது.

`LocalMutRaw` கர்னலுக்கு அளிக்கப்படும் டோக்கன்; `LocalBufMut`-இன் `into_raw` அதன் காணும் முன்சர்படியை அளிக்கிறது, `into_raw_mut` முழு திறனை அளிக்கிறது.

### பக்க-அங்கப் பெட்டி

`SizeClass` ஐந்து தரவு அங்க-அளவுகள், `CLASS_CNT` 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` முறையே 1, 2, 4, 16 மற்றும் 64 KB.
- `block_per_arena`: முதல் மூன்று தரவுகள் ஒவ்வொரு பக்க-அங்கப் புனலுக்கும் 64 அங்கங்கள், `K16` 32 அங்கங்கள், `K64` 16 அங்கங்கள்.
- `arena_byte_len`: அங்க-அளவு × அங்க-எண்ணம், எப்போதும் 4KB-இன் முழு மடங்கு.
- `for_size`: அந்த அளவைத் தாங்கக்கூடிய குறைந்தபட்ச தரவு, சுழியம் அல்லது 64 KB-ஐ விட அதிகம் எனில் `None` திருப்பி அளிக்கிறது.

`PoolCfg` மீட்பு நெறிமுறையை விவரிக்கிறது, `new` இடைவிடாமல் பக்க-அங்கப் புனல்களை வைக்காது, தொடர்ச்சியான இரண்டு காலி-நேரங்களில் மட்டுமே மீட்கிறது.

- `with_min_keep_arena` / `min_keep_arena`: ஒவ்வொரு தரவும் காலியாக இருக்கும்போது குறைந்தபட்சம் வைத்திருக்க வேண்டிய பக்க-அங்கப் புனல் எண்ணிக்கை.
- `with_idle_tick_min` / `idle_tick_min`: தொடர்ச்சியாக எத்தனை காலி-நேரங்களில் மீட்பு அனுமதிக்கப்படுகிறது.

`BufPool` ஒற்றைக் கருவில் ஐந்து தரமான பக்கப் பகுதிகளை வைத்திருக்கிறது; ஒவ்வொரு பக்கப் பகுதியும் நேரடியாக கர்னலில் இருந்து இணைக்கப்படுகிறது; பகுதி நிலை `u64` பிட்மேப்பில் அழுத்தப்படுகிறது: முதல் 64 பக்கப் பகுதிகளின் கிடைக்கூடிய biti-கள் பிண்டத்திலே இணைக்கப்பட்டுள்ளன, கூடுதலானவை சேர்க்கு பிட்மேப்பில் வைக்கப்படுகின்றன. ஒதுக்கல் மற்றும் திருப்பல் இணை சுடரூட்டல் பாதைகள்; திருப்பும்போது பக்கப் பகுதி முழுமையிலிருந்து காலிப் பகுதிகள் இருப்பதாக மாறும்போது மட்டுமே கிடைக்கூடிய biti எழுதுகிறது, மற்ற சூழல்களில் பிட்மேப்பை தொடுவதில்லை. பிண்ட நிலை `UnsafeCell`-இல் வைக்கப்படுகிறது; ஒவ்வொரு செயலும் ஒரே அழைப்பில் ஒரு முறை தனி மகிழ்ச்சிப் பயன்பாட்டை எடுத்து உடனடியாக முடிக்கிறது — மகிழ்ச்சி மோதலும் ஏற்படாது, `RefCell`-இன் இயக்கநேரச் சோதனையும் செலவு இல்லை; `handle_cnt` கட்டமைப்பின் முதல் புலத்தில் வைக்கப்படுகிறது, `Rc` எண்ணியாளமும் முதல் பிண்டத்தின் சுடரூட்டல் புலமும் முதல் கேஷ் வரிசையைப் பகிர்ந்து கொள்கின்றன; திருப்பல் பாதை முதலில் அதை அடிகிறது, பின்னர் காலி நிலையைத் தொடுவதா என்பதை முடிவு செய்கிறது.

- `new` / `with_cfg` / `cfg`: பெட்டியை உருவாக்கி நெறிமுறையைப் படிக்க அல்லது அமைக்க.
- `alloc` / `alloc_for`: குறிப்பிட்ட தரவின் அல்லது குறைந்தபட்ச தாங்கும் அளவின் அங்கத்தைப் பதிவு; பின்னது சுழியம் மற்றும் மிகப்பெரிய அளவுகளுக்கு `None` திருப்பி அளிக்கிறது.
- `trim_idle_rss`: ஒருசார்பு நானோ-வினாடி அளவை ஏற்கிறது, முழு-எண் சூழ்-மூல எடைசெய்ந்த நகர்ந்து சராசரியில் உயர்நிலையை மதிப்பிடுகிறது, காலி பக்க-அங்கப் புனல்களின் அமைப்பை நீக்குவதோ நிரந்தரப் பக்கங்களை இடப்படியே தூக்கிப்போடுவதோ, மீட்கப்பட்ட எண்ணிக்கையைத் திருப்பி அளிக்கிறது.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: செயலில் உள்ள அங்கங்கள், அமைக்கப்பட்ட பக்க-அங்கப் புனல்கள் மற்றும் அமைக்கப்பட்ட பைட் எண்ணிக்கை.
- நகல் மட்டுமே கையாளர் எண்ணிக்கையைச் சேர்க்கிறது; கடைசி கையாளர் விடுவிக்கப்படும்போது, முழுமையான காலி பக்க-அங்கப் புனல்கள் நேரடியாக அமைப்பை இழக்கின்றன, உருக்குப்புகையான பக்க-அங்கப் புனல்கள் கடைசி அங்கம் திருப்பப்படும்போது தன்னிறைவுடன் விடுவிக்கப்படுகின்றன.
- `ReclaimHook`-ஐச் செயல்படுத்துகிறது, `on_reclaim` `trim_idle_rss`-க்கு அனுப்புகிறது.

`PooledBuf` பதிவு செய்யப்பட்ட எழுதக்கூடிய அங்கம், அகற்றல், முடக்குதல் அல்லது டோக்கன் விடுதல் ஆகியவை அனைத்தும் அங்கத்தைப் பக்க-அங்கப் புனலுக்குத் திருப்புகின்றன.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: காணும் நீளம், அங்க-அளவு, தரவு மற்றும் நீளம் திருத்தம்.
- `as_slice` / `as_mut_slice` / `set_len`: காணும் பைட்கள் மற்றும் `unsafe` நீளம் திருத்தம்.
- `freeze`: காணும் பைட்களை `LocalBuf` ஆக முடக்குகிறது, தலைப்பு தனி-விடுதல்-மீளழைப்புள்ள அங்க-தலைப்பாக மாறுகிறது; பெட்டி கையாளர்கள் அனைத்தும் விடுவிக்கப்பட்டாலும், கடைசி காட்சி அகற்றப்படும்போது அங்கம் சரியான பக்க-அங்கப் புனலுக்குத் திருப்பப்படுகிறது, காலி மதிப்பு நேரடியாகத் திருப்பப்படுகிறது.
- `IoBuf`, `IoBufMut` மற்றும் `SetLen`-ஐச் செயல்படுத்துகிறது; டோக்கன் `PooledRaw` முழு அங்கத்தைப் பிடிக்கிறது.

### இணைப்பிகள்

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` மற்றும் `WriteAtRentExt` அனைத்து பொருத்தமான ஓட்டங்களுக்கும் தானாகச் செயல்படுத்தப்படுகின்றன, நிகர `impl Future` திருப்பி அளிக்கின்றன, பெட்டிப்படுத்தாது.

- `read_exact`: `0..buf_cap()` முழுமையாக நிரப்புகிறது; முதல் சுற்றில் பஸ்ஃபரை நேரடியாக ஸ்ட்ரимуக்குக் கொடுக்கிறது, `Slice`-ஆல் சுற்றாமை; நிரம்பினால் உடனடியாக திருப்புகிறது; பகுதி வாசிப்போ அல்லது `Interrupted` வரையிலே தொடர்ச்சி வளையத்தில் பிரவிசிக்கிறது; திறன் பூஜ்ஜியமாக இருந்தால் நேரடியாக வெற்றி; `u32::MAX`-ஐ மீறினால் கொடுப்பதற்கு முன் நிராகரிக்கப்படும்; மூலம் முன்பு முடிந்தால் `UnexpectedEof` அறிவிக்கப்படும்; ஸ்ட்ரம் பஸ்ஃபரைக் குறைத்தால் `InvalidData` அறிவிக்கப்படும்.
- `write_all`: முழு ஆரம்பிக்கப்பட்ட முன்னோட்டத்தை எழுதுகிறது; முதல் சுற்றிலும் பஸ்ஃபரை நேரடியாகக் கொடுக்கிறது, ஒரு முழு எழுத்தில் திருப்புகிறது; பெறுநர் ஒரு பெய்க்கூட ஏற்கவில்லை எனில் `WriteZero` அறிவிக்கப்படும்.
- `write_vec_all`: `total_len` அடிப்படையில் முழு வெக்டரை எழுதுகிறது, பகுதி எழுத்தின்பின் உள்-குறிப்பான் ஏற்கப்பட்ட பைட்களை மறைக்கிறது, அடுத்த சுற்று சரியான இடத்திலிருந்து தொடர்கிறது.
- `read_exact_at`: `&self` மூலம் `off`-இலிருந்து தொடர்ச்சியான இட-வாசிப்பு, இடப்பெயர்ச்சி முன்னேற்றத்துடன் நகர்கிறது; இடப்பெயர்ச்சிகள் கூட்டாக `u64`-ஐ தாண்டினால் `BufError::OffsetOverflow`.
- `write_all_at`: `&mut self` மூலம் தனி-இட-எழுத்து, அதே கையாளரில் எழுத்து இடைபடலைத் தவிர்க்கிறது.

ஒவ்வொரு முறைப்பும் தவறு ஏற்படும்போது பிஃபர் தவற்றுடன் சேர்ந்து திருப்பி அளிக்கப்படுகிறது.

### மேலாண்மை நகல்

`copy_managed` மற்றும் `copy_managed_pooled` மேலாண்மை வாசிப்பான் ஒவ்வொரு முறையும் பதிவு செய்யும் ஜன்னலை எழுத்து முனையில் எழுதுகிறது, ஜன்னல் முதலில் இடைநிலையில் நகலெடுக்கப்பட்டு, பின் `consume` மூலம் நீக்கப்பட்டு, பின்னரே எழுத்து சமர்ப்பிக்கப்படுகிறது, எனவே எழுத்தல் வாசிப்பானின் வளைய-பிஃபரைப் பயன்படுத்தாது.

- `copy_managed`: முதல் சுற்றில் துல்லியமாக 64 KB தலைப்பிலான `LocalBufMut` தற்காலிகப் பஸ்ஃபரை ஒதுக்குகிறது; அதன் பின் ஒவ்வொரு சுற்றிலும் `clear`-க்குப் பின் `put_slice`.
- `copy_managed_pooled`: முதல் சுற்றில் ஜன்னல் அளவு அடிப்படையில் பெட்டியிலிருந்து குறைந்தபட்ச தாங்கும் அங்கம் எடுக்கப்படுகிறது, ஜன்னல் பெரிதாகும்போது அதிகபட்சம் `K64` வரை, அனைத்து தரவுகளையும் தாண்டினால் `InvalidInput`; இடைநிலை அங்கம் பெட்டியிலிருந்து, தோல்வி அல்லது ரத்துசெய்தல் எனில் நேரடியாகத் திருப்பப்படுகிறது.
- இரண்டும் எழுத்து முனை ஏற்கும் மொத்த பைட் எண்ணிக்கையைத் திருப்பி அளிக்கின்றன, எண்ணிக்கை `u64`-ஐ தாண்டினால் `InvalidData`.

இரண்டின் வேறுபாடு இடைநிலை மூலத்தில் மட்டுமே: முன்பது தன்-ஹீப் அங்கம், பின்னது பெட்டி அங்கத்தை மீள்பயன்படுத்துகிறது.

### விருப்ப பைட் கையாளிகள்

விருப்ப `bytes` சார்பு செயல்படுத்தப்படும்போது, `ByteBuf` மாறாத `Bytes`-ஐ ஆக்ரமிக்கிறது, `ByteBufMut` `BytesMut`-ஐ ஆக்ரமிக்கிறது, இரண்டும் `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, மற்றும் `Bytes`-உடன் இரு-திசை மாற்றம்; `IoBuf`-ஐச் செயல்படுத்துகிறது, டோக்கன் `Bytes` தான்.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` மற்றும் `SetLen`-ஐச் செயல்படுத்துகிறது, எழுதக்கூடிய முகவரி முழு திறனை உள்ளடக்கியது.

### தவறுகள்

`BufError`-க்கு `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` மற்றும் `OffsetOverflow { off, delta }` என மூன்று வடிவங்கள் உள்ளன, `io::Error`-க்கு மாற்றும்போது அனைத்தும் `InvalidInput`-க்கு ஒரேபோல் இணைக்கப்படுகின்றன.
