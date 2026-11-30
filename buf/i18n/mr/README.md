[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio चालनकालीन बफर पाया-सरणी, एक-कॉर इव्हेंट लूपला संरेखित संग्रह, संकुचित दृश्ये, अणु नसलेले स्थानिक मालिक, पृष्ठ-संरेखित पृष्ठ-ब्लॉक-पूल, तसेच बॉक्सिंगविनैध वाचन-लेखन संयोजक उपलब्ध करून देते.

पूर्णता-प्रकाराची वाचन-लेखन कॉल कर्नेलने बफर धरून असलेल्या काळात वापरकर्ता-पैमान्यावर एकरूप पॉइंटर बाकी राहू शकत नाहीत; परतल्यावर बफर मूळप्रमाणे परत द्यावा लागतो. `hio_buf` ही मर्यादांकडे प्रकारांमध्ये ठसवते: पत्ता जीवनकालात स्थिर राहतो, मालिक संपूर्णपणे बाहेर देऊन पुन्हा उभारण्यात येते, अपयश किंवा रद्दीत वितरण रिसाव होत नाही.

## मुख्य वैशिष्ट्ये

- हस्तांतरणात एलिअस राहत नाही: टोकन संपूर्ण ब्लॉक मालिक धारण करते, कर्नेल वापराच्या काळात लटकी संदर्भ नसतात.
- पत्ता स्थिरता: इनलाइन लोड कर्नेलकडे देण्यापूर्वी सामायीकृत ब्लॉकमध्ये वरच्या पातळीवर घेण्यात येतो, टोकन काढल्यावर पॉइंटर निरुपयोगी होत नाही.
- संकुचित दृश्ये: ऑफसेट `u32` मध्ये साठवले जातात, पुनरावृत्ती छंदात पुन्हा वितरण होत नाही.
- अणु-नासूची गणना: एक-कॉरमध्ये सामान्य पूर्णांकाने मालिक संख्या ठेवली जाते, अणु निर्देशन टाळले जातात.
- पूल-कार्यक्रमित शून्य-कॉपी: स्थिर करणे फक्त मालिक हस्तांतरण करते, ब्लॉक शेवटच्या दृश्यामुक्ता होताच परत दिला जातो.
- सुटकेची वसुल: सक्रिय उच्च पातळीनुसार नक्कल उतरवणं की स्थानिक निवासी पृष्ठ काढणं ठरवले जाते.
- अपयशात बफर निसटत नाही: संयोजक चूक आणि बफर दोघंही एकत्र परत देतो.
- पर्यायी `bytes`: `Bytes` आणि `BytesMut` च्या ढवाखुणा प्रदान करते.

## फाइल रचना

- `src/lib.rs`: मॉड्यूल निर्यात, सर्व सार्वजनिक प्रकार crate मूळापासून आयात.
- `src/error.rs`: `BufError` आणि `io::Error` कडेची रूपांतरणे.
- `src/sys.rs`: खाजगी सिस्टम-कॉल, मोठ्या पृष्ठ सूचना, पृष्ठ-ब्लॉक नक्कल व मुक्ती, निवासी पृष्ठ काढणे.
- `src/raw.rs`: `IoPair`, तसेच पर्यायी `bytes` अवलंबित्वखालील `ByteBuf` आणि `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` आणि `AlignedBuf`.
- `src/slice.rs`: `Slice` आणि वाचन-लेखन दोन्ही बाजूंच्या छंदाचा विस्तारित लक्षण `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` आणि टोकन `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` आणि `CLASS_CNT`.
- `src/comb.rs`: चार संयोजक लक्षणं, तसेच `copy_managed` आणि `copy_managed_pooled`.
- `examples/buf_basic.rs`: संपूर्ण चालवता येणारे प्रदर्शन.

## वापरा आणि संपर्क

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

संपूर्ण चालवता येणारे प्रदर्शन [examples/buf_basic.rs](../../examples/buf_basic.rs) पाहा.

## संपर्क

### संरेखित संग्रह

`AlignedBuf` चा सुरुवातीचा पत्ता `ALIGN_4K` (4096 बाइट) प्रमाणे संरेखित असतो, रचना 24 बाइट घेते, थेट वाचन-लेखनसाठी वापरले जाते; ती संपूर्ण ब्लॉक वितरण एकाकी धारण करते, थ्रेडमधून हलवता येते, पण लेखनयोग्य बाइट सामायीकृत करत नाही.

- `try_with_cap` / `with_cap`: `cap` बाइट वितरण, दृश्य लांबी शून्य; रचनेत व्यक्त करू शकत नसल्यास मागील `BufError::CapOverflow` परत देते, पुढचे थेट panic देते.
- `with_zeroed`: `cap` बाइट वितरण आणि शून्यीकरण, दृश्य लांबी क्षमतेइतकी.
- `from_slice`: `src` वितरण आणि कॉपी, दृश्य लांबी स्लिक्स लांबीइतकी.
- `cap` / `len` / `is_empty`: क्षमता, दृश्य लांबी आणि रिकामेपणे तपासणी.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: पहिला बाइट पत्ता आणि दृश्य पूर्व-भाग.
- `clear` / `truncate` / `set_len`: सर्व बाइट लपवणे, कपात, दृश्य लांबी समायोजन; `set_len` हे `unsafe` आहे, क्षमतेपलीकडे गेल्यास क्षमतेपर्यंत कपात होते.
- `hint_hugepage`: कर्नेलला मोठ्या पृष्ठने हे वितरण आधारित ठेवण्याची सूचना, `false` म्हणजे अशक्त, नाकारणं, किंवा सूचना देण्यास बाइट नाहीत.

रिकामी किंमत पत्ता `ALIGN_4K` असलेला लटकी पॉइंटर वापरीते, शून्य-लांबी स्लिक्स कायम वैध; `Deref`, `AsRef` आणि `AsMut` सर्व दृश्य पूर्व-भागाकडे निर्देशित. `IoBuf` टोकन हे पत्ता, क्षमता आणि लांबी आहे, `IoBufMut` हे संपूर्ण क्षमता कर्नेलकडे देते.

### संकुचित दृश्ये

`Slice<B>` मूळ बफरवर `start..end` साठवते, दोन ऑफसेट `u32` मध्ये दाबले जातात, `Slice<Vec<u8>>` अगदी 32 बाइट घेते, पुन्हा छंद केल्यास वितरण होत नाही.

- `Slice::new` / `new_mut`: अनुक्रमे प्रारंभित पूर्व-भाग आणि लेखनयोग्य क्षमतेप्रमाणे पडदा तपासतात; पडद्याबाहेर `BufError::SliceOutOfBound` परत, शेवटचा ऑफसेट `u32` मध्ये नव्हता तर `CapOverflow` परत.
- `into_inner` / `as_inner` / `as_inner_mut`: मालिक परत घ्या किंवा उधारी घ्या, मागील दोन दृश्यबाहेर जातात.
- `start` / `end` / `range`: दृश्य मूळ बफरमधील निरपेक्ष ऑफसेट.
- `sub_slice` / `sub_slice_mut` / `flatten`: पुढे छंद, किंवा दोन पातळींचे दृश्य एक पातळीवर विलीन.
- `IoBufExt::try_slice` / `slice`: प्रत्येक फक्त-वाचन बफरला दृश्य छंद, `slice` पडद्याबाहेर panic.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: प्रत्येक लेखनयोग्य बफरला लेखनयोग्य दृश्य छंद.

`Slice` हे `IoBuf`, `IoBufMut` आणि `SetLen` अमलबजावणी: वकिलीत मूळ पत्ता दृश्य सुरुवातीकडे सरकवले जाते, टोकन संपूर्ण वितरण धारण करते, पुनर्स्थापनेत टोकननुसारच तेच दृश्य उभारले जाते.

### द्वि-अंश सदिश

`IoPair<A, B>` हे दोन बफरंचे द्विक-ट्युपल, क्षेत्रं सार्वजनिक, एका कॉलमध्ये दोन अंश प्रविष्ट करता येतात.

- `new` / `into_inner`: दोन्ही मालिक आवरण आणि परत घेणे.
- `IoVecBuf`: `vec_len` नेहमी 2, `total_len` हे दोन प्रारंभित लांबींची बेरीज, `into_raw_vec` जास्तीत जास्त दोन घटक लिहितो.
- `IoVecBufMut`: `total_cap` हे दोन क्षमतांची बेरीज, `into_raw_mut_vec` जास्तीत जास्त दोन लेखनयोग्य घटक लिहितो, `set_vec_len` आधी पहिला अंश भरून दुसरा अंश वितरित.

पहिला बफर वकिली केल्यावर आधी रक्षक टोकन धारण करतो, दुसरा वकिली panic झाल्यास रक्षक पहिला पुनर्स्थापित करतो, न रिसाव होत नाही न पुनरावृत्ती मुक्ती.

### स्थानिक मालिक

`LocalBuf` आणि `LocalBufMut` फक्त एका कॉरचे, संदर्भ-गणना `Cell<u32>` मध्ये, प्रकार `Send` आणि `Sync` दोन्ही नाही असे चिन्हांकित.

`LocalBuf` मध्ये तीन स्टोरेज पद्धती आहेत: २३ बेट्सपेक्षा जास्त नसलेले (`INLINE_CAP`) लोड व्हॅल्यूमध्ये ठेवले जातात; स्टॅटिक लोड `&'static [u8]` उभार घेतो; मोठे लोड शेअर्ड ब्लॉकमध्ये ठेवले जातात. शेअर्ड ब्लॉकचे दोन हेडर प्रकार आहेत: सामान्य ब्लॉक १६-बेट `RcShared` आणि लोड एकाच अलोकेशनमध्ये ठेवतो, डिटेच्ड हेडर `DetachedShared` स्वतंत्रपणे अलोकेशन करून नेमक्या आकाराच्या नेकेड ब्लॉककडे संकेत देतो. फक्त `LocalBuf` `Clone` अंकार्जित करतो: इनलाइन लोड बेट-दर-बेट कॉपी होतो, स्टॅटिक लोड शेअर्ड राहतो, शेअर्ड ब्लॉकला +१ होतो.

- `new` / `from_static`: रिकामी किंमत वितरण करत नाही, स्थिर लोड कॉपी करत नाही.
- `copy_from_slice`: लोड इनलाइन व्हॅल्यू किंवा सामान्य शेअर्ड ब्लॉकमध्ये कॉपी करतो.
- `from_vec`: `INLINE_CAP` पर्यंतचे लोड इनलाइन कॉपी होतात; मोठे लोड `Vec` च्या हीप अलोकेशनचा थेट ताबा घेतात, कॉपीही करत नाहीत नवीन अलोकेशनही करत नाहीत; रिकामी वेक्टर सामान्य कॉपीप्रमाणे हाताळली जाते आणि स्वतः मुक्त होते.
- `len` / `is_empty` / `as_slice`: दृश्य बाइट.
- `slice`: इनलाइन लोड नवीन इनलाइन मूल्यात कॉपी; स्थिर आणि सामायीकृत ब्लॉक शून्य-कॉपी सामायीकरण, सामायीकृत ब्लॉक आधी एक वाढून मग पॉइंटर सरकवणे.
- `split_to` / `split_off`: दिलेल्या ठिकाणी दृश्य बाइट दोन भागांत विभागणी, सामायीकृत ब्लॉक फक्त संदर्भ वाढ आणि पॉइंटर हलवणे, इनलाइन लोड स्थानिक कॉपी.
- `try_into_mut`: फक्त लोड सामान्य शेअर्ड ब्लॉक किंवा डिटेच्ड-हेडर ब्लॉक असेल आणि `ref_cnt == 1` असेल तेव्हाच यशस्वी होते; इनलाइन, स्टॅटिक, इतर ओनर असलेले, आणि पूल्ड ब्लॉक तसेच परततात. डिटेच्ड-हेडर ब्लॉक हेडरही डिटेच करून मूळ बेस-अ‍ॅड्रेस आणि कॅपासिटीनुसार हेडर-लेस लिहिता येणारा बफरमध्ये परतवतो. यशस्वी झाल्यास `len > 0` असल्यास `ptr` ते ब्लॉकच्या शेवटपर्यंत लिहिता येते, `len == 0` असल्यास प्रिफिक्स थेट रीसार्कल होतो.

`LocalBuf` च्या `IoBuf::into_raw` ने रिकामे नसलेला इनलाइन लोड आधी सामायीकृत ब्लॉकमध्ये वरच्या पातळीवर घेतो, टोकन काढल्यावर कर्नेलकडे दिलेला पत्ता निरुपयोगी होत नाही; रिकामा इनलाइन लांबी शून्य असलेला लटकी पत्ता परत देतो. टोकन `LocalRaw` मूळ मूल्य संपूर्णपणे धारण करते, `from_raw` थेट परत घेतो.

`LocalBufMut` मध्ये इनलाइन पाथ नाही आणि `Clone` अंकार्जितही नाही: `with_cap` मध्ये `cap > 0` असल्यास नेमके `cap` बेट्सच्या हेडर-लेस नेकेड ब्लॉकचे थेट अलोकेशन करतो, कोणतेही हेडर जोडत नाही, त्यामुळे ४ KiB चे व्हॉइस अलोकेशनच्या ४ KiB साइज-क्लासमध्ये टक्कफ्ट होतो; `cap == 0` आणि `new` प्रमाणे अलोकेशन करत नाही. इक्स्क्लूसिव्ह डिस्ट्रक्ट नेकेड ब्लॉक थेट मुक्त करतो.

- `len` / `cap` / `is_empty` / `remaining_mut`: दृश्य लांबी, क्षमता, रिकामेपणे तपासणी आणि शिल्लक लेखनयोग्य.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: दृश्य बाइटचे वाचन-लेखन आणि लांबी समायोजन, `set_len` हे `unsafe`.
- `clear`: सर्व बेट्स लपवते आणि ते एकमेव ओनर असल्यास ब्लॉकच्या सुरुवातीला खाली राहिलेला प्रिफिक्स परत कॅपासिटीमध्ये मोजते; डिटेच्ड-हेडर ब्लॉक हेडरही डिटेच करून हेडर-लेस स्थितीत परतवतो.
- `reserve`: उरलेली कॅपासिटी पुरेशी असल्यास अलोकेशन करत नाही; एकमेव ओनर असून संपूर्ण ब्लॉक पुरेसा असल्यास प्रिफिक्स ब्लॉकच्या सुरुवातीकडे नेते आणि प्रिफिक्स रीसार्कल करतो; नाहीतर नवीन नेकेड ब्लॉकचे अलोकेशन करतो, कॅपासिटी `len + additional`, `GROW_MIN` (६४) आणि जुनी कॅपासिटीच्या दुप्पट या तीनपैकी सर्वात मोठी घेते, मग प्रिफिक्स कॉपी करते.
- `put_slice` / `put_u8`: आधी जागा सुनिश्चित करून जोडत.
- `split_to_frozen` / `freeze`: आधी `at` बेट्स किंवा संपूर्ण सेगमेंट रीड-ओनली `LocalBuf` मध्ये फ्रीझ करते, व्हेरिएबल व्हॅलूशी त्याच ब्लॉक शेअर करतो आणि रेंज ओवरलॅप होत नाहीत; हेडर-लेस ब्लॉक पहिल्यांदा शेअर होताना डिटेच्ड हेडर जोडला जातो, `freeze` मध्ये `INLINE_CAP` पर्यंतच्या लोडसाठी इनलाइन कॉपी करून नेकेड ब्लॉक मुक्त केला जातो.

`LocalMutRaw` हे कर्नेलकडे द्यावयाचे टोकन; `LocalBufMut` च्या `into_raw` ने दृश्य पूर्व-भाग देतो, `into_raw_mut` ने संपूर्ण क्षमता देतो.

### पृष्ठ-ब्लॉक पूल

`SizeClass` ही पाच पल्लांची ब्लॉक-आकार, `CLASS_CNT` 5 आहे.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` अनुक्रमे 1, 2, 4, 16 आणि 64 KB.
- `block_per_arena`: आधी तीन पल्लांमध्ये प्रति पृष्ठ-ब्लॉक-क्षेत्रा 64 ब्लॉक, `K16` साठी 32 ब्लॉक, `K64` साठी 16 ब्लॉक.
- `arena_byte_len`: ब्लॉक-आकारा गुण ब्लॉक-संख्या, नेहमी 4KB च्या पूर्णांक पटीत.
- `for_size`: त्या आकारासाठी किमान पल्ला, शून्य किंवा 64 KB पेक्षा जास्त असल्यास `None` परत.

`PoolCfg` ही वसुली धोरण वर्णन करते, `new` मुळभूतपणे पृष्ठ-ब्लॉक-क्षेत्रे टिकवत नाही, दोन सलग सुटकेच्या टिक्खानंतर वसुली होते.

- `with_min_keep_arena` / `min_keep_arena`: प्रत्येक पल्ल्यात सुटकेत किमान ठेवलेल्या पृष्ठ-ब्लॉक-क्षेत्रांची संख्या.
- `with_idle_tick_min` / `idle_tick_min`: किती सलग सुटकेच्या टिक्खानंतर वसुली परवानगी.

`BufPool` एका कोरमध्ये पाच टियर पज-ब्लॉक झोन ठेवतो, प्रत्येक पज-ब्लॉक झोन कर्नेलमधून थेट मॅप होते, ब्लॉक स्थिती `u64` बिटमॅपमध्ये दबवली जाते: आधीच्या ६४ पज-ब्लॉक झोन्सची उपलब्ध बेट्स बकेटमध्ये इनलाइन असतात, जास्त झोन्स पूरक बिटमॅपमध्ये ठेवले जातात. अलोकेशन आणि रिटर्न इनलाइन हॉट-पाथ आहेत; रिटर्न करता फक्त पज-ब्लॉक झोन संपूर्ण भरलेल्यातून खाली घटले तेव्हाच उपलब्ध बेट लिहितात, बाकी परिस्थितीत बिटमॅपला हात लावत नाहीत. बकेट स्थिती `UnsafeCell` मध्ये ठेवली जाते, प्रत्येक ऑपरेशनमध्ये फक्त त्याच कॉलमधील एकदा एक्स्क्लुसिव्ह बोरॉ घेतो आणि लगेस समाप्त करतो, बोरॉ-कॉन्फ्लिक्टही तयार होत नाही आणि `RefCell` चे रनटाइम-चेकही पडत नाही; `handle_cnt` स्ट्रक्चरच्या पहिल्या फील्डमध्ये ठेवला जातो, `Rc` काउंट आणि पहिल्या बकेटच्या हॉट फील्डसोबत पहिली कॅशलाइन शेअर करतो, रिटर्न पाथ आधी ते वाचते, मग फ्री-स्टेटला हात लावायचे तेव्हा ठरवतो.

- `new` / `with_cfg` / `cfg`: पूल तयार करून धोरण वाचन किंवा सेट.
- `alloc` / `alloc_for`: दिलेल्या पल्ल्याची किंवा किमान पुरेश्या आकाराची ब्लॉक उधारी, मागील शून्य आणि जास्त आकारासाठी `None` परत.
- `trim_idle_rss`: एकतरंजीक नॅनो-सेकंद रीडिंग स्वीकारते, पूर्णांक घातांकभारित गतिशील सरासरीने उच्च पातळीचे अंदाज घेते, सुटकेच्या पृष्ठ-ब्लॉक-क्षेत्रांची नक्कल उतरवते किंवा स्थानिक निवासी पृष्ठ काढते, वसुली संख्या परत देते.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: सक्रिय ब्लॉक, नक्कल पृष्ठ-ब्लॉक-क्षेत्रे आणि नक्कल बाइट-संख्या.
- क्लोन फक्त हँडल-गणना वाढवतो; शेवटचा हँडल मुक्ती झाल्यास, पूर्ण सुटकेची पृष्ठ-ब्लॉक-क्षेत्रे थेट नक्कल-उतरवले जाते, काम करणारी पृष्ठ-ब्लॉक-क्षेत्रे शेवटच्या ब्लॉक परतीत स्वतः मुक्ती.
- `ReclaimHook` अमलबजावणी, `on_reclaim` `trim_idle_rss` कडे पुनर्निर्देशित.

`PooledBuf` ही उधरलेली लेखनयोग्य ब्लॉक, विनाश, स्थिर करणे किंवा टोकन मुक्ती ती ब्लॉक पृष्ठ-ब्लॉक-क्षेत्रात परत देते.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: दृश्य लांबी, ब्लॉक-आकार, पल्ला आणि लांबी समायोजन.
- `as_slice` / `as_mut_slice` / `set_len`: दृश्य बाइट आणि `unsafe` लांबी समायोजन.
- `freeze`: दृश्य बाइट `LocalBuf` मध्ये स्थिर करते, शीर्षक कस्टम मुक्ती कॉलबॅक असलेल्या ब्लॉक-शीर्षकात बदलते; पूल हँडल सर्व मुक्ती झाल्या तरी, शेवटच्या दृश्याच्या विनाशात ब्लॉक योग्य पृष्ठ-ब्लॉक-क्षेत्रात परत दिला जातो, रिकामी किंमत थेट परत.
- `IoBuf`, `IoBufMut` आणि `SetLen` अमलबजावणी; टोकन `PooledRaw` संपूर्ण ब्लॉक धारण करते.

### संयोजक

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` आणि `WriteAtRentExt` सर्व संबंधित प्रवाहांसाठी आपोआप अमलबजावणी, मूळ `impl Future` परत देते, बॉक्सिंग नाही.

- `read_exact`: `0..buf_cap()` पूर्ण भरणे; पहिल्या फेरीत बफर थेट स्ट्रीमकडे देतो, `Slice` मध्ये वाभळ न करता, पूर्ण भरले की परततो, फक्त आंशिक रीड किंवा `Interrupted` झाल्यास रिट्राय लूपमध्ये जातो; कॅपासिटी शून्य असल्यास थेट यश, `u32::MAX` पेक्षा जास्त असल्यास देण्यापूर्वी टाळले जाते; सोर्स आधी संपल्यास `UnexpectedEof`, स्ट्रीमने बफर लहान केल्यास `InvalidData`.
- `write_all`: संपूर्ण इनिशियलाइझ्ड प्रिफिक्स लिहिणे; पहिली फेरी इतकेच बफर थेट देतो, एकाच फेरीत पूर्ण लिहिले की परततो; रिसीवरने एक बेटही स्वीकारले नाही तर `WriteZero`.
- `write_vec_all`: `total_len`नुसार संपूर्ण सदिश लिहिणे, भागीदार लेखनानंतर आतच्या कर्सरने स्वीकृत बाइट लपवले जातात, पुढील चक्र योग्य ठिकाणापासून सुरू.
- `read_exact_at`: `&self` ने `off` पासून सतत स्थानिक वाचन, ऑफसेट प्रगतीनुसार पुढे सरकतो; ऑफसेट बेरीज `u64` पलीकडे गेल्यास `BufError::OffsetOverflow`.
- `write_all_at`: `&mut self` ने एकरूप स्थानिक लेखन, त्याच हँडलवरील लेखन-मेलवण टाळण्यासाठी.

प्रत्येक पद्धतीत चूक झाल्यास बफर चुकीसोबत परत दिला जातो.

### प्रबद्ध कॉपी

`copy_managed` आणि `copy_managed_pooled` प्रबद्ध वाचक प्रत्येक उधरलेला विंडो लेखन-पथात लिहतात, विंडो आधी अंतरिम स्थानात कॉपी, मग `consume` निवृत्ती, आणि मग लेखन-पथकडे प्रविष्टी, त्यामुळे लेखन वाचकाला वृत्त-बफर धरत नाही.

- `copy_managed`: पहिल्या फेरीत ६४ KB चे फिक्स्ड हेडर-लेस `LocalBufMut` टॅंकरी अलोकेशन, त्यानंतर प्रत्येक फेरीत `clear` नंतर `put_slice`.
- `copy_managed_pooled`: पहिल्या फेरीत विंडो-आकारानुसार पूलमधून किमान पुरेशा ब्लॉक घेतो, विंडो वाढल्यास जास्तीत जास्त `K64` पर्यंत, सर्व पल्लांपलीकडे `InvalidInput`; अंतरिम ब्लॉक पूलमधून, अपयश किंवा रद्दीत थेट परत.
- दोन्ही लेखन-पथाने स्वीकारलेल्या एकूण बाइट-संख्या परत देतात, गणना `u64` पलीकडे गेल्यास `InvalidData`.

दोनंचे फरक फक्त अंतरिम स्रोत: मागील स्वतः ़िप-ब्लॉक उभारतो, पुढचे पूल-ब्लॉक पुनर्वापर करतो.

### पर्यायी बाइट हँडल

पर्यायी `bytes` अवलंबित्व चालू असल्यास, `ByteBuf` हे फक्त-चल `Bytes` चे आवरण, `ByteBufMut` हे `BytesMut` चे आवरण, दोन्ही `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, आणि `Bytes` शी दोन्ही दिशेने रूपांतरण; `IoBuf` अमलबजावणी, टोकन म्हणजे `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` आणि `SetLen` अमलबजावणी, लेखनयोग्य पत्ता संपूर्ण क्षमता व्यापतो.

### चूक

`BufError` मध्ये `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` आणि `OffsetOverflow { off, delta }` ही तीन पर्यायी, `io::Error` मध्ये रूपांतरित करता `InvalidInput` मध्ये एकत्रितपणे सापडवले.
