[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio रनटाइम का बफ़र बेस लेयर, जो सिंगल-कोर इवेंट लूप को एलाइन्ड स्टोरेज, कॉम्पैक्ट व्यू, नॉन-एटमिक लोकल ऑनर, पेज-एलाइन्ड पेज ब्लॉक पूल, और बॉक्सिंग-फ्री रीड/राइट कम्बिनेटर प्रदान करता है।

कम्प्लीशन-टाइप रीड/राइट कॉल में, जब तक कर्नल बफ़र पकड़े रहता है, यूज़र-स्पेस में कोई एक्सक्लूसिव पॉइंटर नहीं छोड़ा जा सकता; रिटर्न के बाद बफ़र वैसे ही वापस सौंपना पड़ता है। `hio_buf` इन प्रतिबंधों को टाइप में कसाई देता है: एड्रेस पूरे लाइफ़साइकिल तक स्टेबल रहता है, ओनरशिप पूरी तरह बाहर जाती है फिर रीबिल्ड होती है, फेल या कैंसल — दोनों में एलोकेशन लीक नहीं होती।

## मुख्य विशेषताएँ

- हैंडओवर में कोई एलियस नहीं: टोकन पूरे ब्लॉक का ऑनर पकड़ता है, कर्नल इस्तेमाल के दौरान कोई डेंडिंग रेफ़रेंस नहीं रहता।
- एड्रेस स्टेबल: इनलाइन पेलोड को कर्नल को सौंपने से पहले शेर्ड ब्लॉक में प्रमोट किया जाता है; टोकन हटाने से पॉइंटर इनवालिड नहीं होता।
- कॉम्पैक्ट व्यू: ऑफ़सेट `u32` में सेव होते हैं, पुनः कटिंग पर कोई एलोकेशन नहीं।
- नॉन-एटमिक काउंट: सिंगल कोर में साधारण इंट से ऑनर काउंट चलाया जाता है, एटमिक इंस्ट्रक्शन बचती हैं।
- पूल्ड ज़ीरो-कॉपी: फ़्रीज़ सिर्फ़ ओनरशिप ट्रांसफ़र करता है, ब्लॉक सबसे आख़िरी व्यू रिलीज़ होने पर वापस पूल में जाता है।
- आइडल रिक्लेमेशन: एक्टिव हाई-वॉटरमार्क के आधार पर निर्णय होता है कि मैपिंग हटाएँ या रेज़िडेंट पेज इन-प्लेस ड्रॉप करें।
- फेल पर बफ़र नहीं खोता: कम्बिनेटर एरर और बफ़र दोनों वापस सौंपता है।
- ऑप्शनल `bytes`: `Bytes` और `BytesMut` की रैपिंग प्रदान करता है।

## फ़ाइल लेआउट

- `src/lib.rs`: मॉड्यूल एक्सपोर्ट, सारे पब्लिक टाइप क्रेट रूट से इम्पोर्ट।
- `src/error.rs`: `BufError` और `io::Error` में कन्वर्ज़न।
- `src/sys.rs`: प्राइवेट सिस्टम कॉल, हाज-पेज हिंट, पेज ब्लॉक मैप/रीलीज़, रेज़िडेंट पेज ड्रॉप।
- `src/raw.rs`: `IoPair`, और ऑप्शनल `bytes` डिपेंडेंसी के तहत `ByteBuf` और `ByteBufMut`।
- `src/aligned.rs`: `ALIGN_4K` और `AlignedBuf`।
- `src/slice.rs`: `Slice` और रीड/राइट दोनों पक्ष की कटिंग एक्सटेंशन ट्रेट `IoBufExt`, `IoBufMutExt`।
- `src/local.rs`: `LocalBuf`, `LocalBufMut` और टोकन `LocalRaw`, `LocalMutRaw`।
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` और `CLASS_CNT`।
- `src/comb.rs`: चार कम्बिनेटर ट्रेट, और `copy_managed` तथा `copy_managed_pooled`।
- `examples/buf_basic.rs`: पूर्ण रननेबल डेमो।

## उपयोग और इंटरफ़ेस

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

पूर्ण रननेबल डेमो [examples/buf_basic.rs](../../examples/buf_basic.rs) देखें।

## इंटरफ़ेस

### एलाइन्ड स्टोरेज

`AlignedBuf` का स्टार्ट एड्रेस `ALIGN_4K` (4096 बाइट) के अनुसार एलाइन्ड होता है, स्ट्रक्चर 24 बाइट का है, सीधी रीड/राइट के लिए; ये पूरा एलोकेशन एक्सक्लूसिवल्ये पकड़ता है, थ्रेड-क्रॉस मूव हो सकता है, लेकिन राइटेबल बाइट शेयर नहीं करता।

- `try_with_cap` / `with_cap`: `cap` बाइट एलोकेट, विज़िबल लेंथ ज़ीरो; लेआउट रिप्रिज़ेंट न हो सके तो पहले वाला `BufError::CapOverflow` रिटर्न करता है, दूसरा सीधे पैनिक करता है।
- `with_zeroed`: `cap` बाइट एलोकेट कर ज़ीरो-इनिशियलाइज़, विज़िबल लेंथ कैपेसिटी के बराबर।
- `from_slice`: एलोकेट कर `src` कॉपी, विज़िबल लेंथ स्लाइस लेंथ के बराबर।
- `cap` / `len` / `is_empty`: कैपेसिटी, विज़िबल लेंथ, एम्प्टी चेक।
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: फ़र्स्ट बाइट एड्रेस और विज़िबल प्रिफ़िक्स।
- `clear` / `truncate` / `set_len`: सारे बाइट हिड, ट्रंकेट, विज़िबल लेंथ एडजस्ट; `set_len` `unsafe` है, कैपेसिटी से ऊपर तो कैपेसिटी तक ट्रंकेट।
- `hint_hugepage`: कर्नल से हाज-पेज से इस एलोकेशन को सपोर्ट करने का रिक्वेस्ट; `false` का मतलब असपोर्टेड नहीं, रिजेक्टेड, या कोई बाइट हिंट करने के लिए नहीं है।

एम्प्टी वैल्यू `ALIGN_4K` एड्रेस वाला डेंडिंग पॉइंटर होता है, ज़ीरो-लेंथ स्लाइस फिर भी वैलिड; `Deref`, `AsRef`, `AsMut` तीनों विज़िबल प्रिफ़िक्स की तरफ़ इंग करती हैं। `IoBuf` टोकन एड्रेस, कैपेसिटी, लेंथ है; `IoBufMut` पूरी कैपेसिटी कर्नल को सौंपता है।

### कॉम्पैक्ट व्यू

`Slice<B>` बेस बफ़र पर `start..end` सेव करता है, दोनों ऑफ़सेट `u32` में पैक, `Slice<Vec<u8>>` ठीक 32 बाइट, पुनः कटिंग पर कोई एलोकेशन नहीं।

- `Slice::new` / `new_mut`: रीस्पेक्टिवली इनिशियलाइज़ेड प्रिफ़िक्स और राइटेबल कैपेसिटी के हिसाब से रेंज चेक; आउट-ऑफ़-बाउंड पर `BufError::SliceOutOfBound`, एंड ऑफ़सेट `u32` में फ़िट न हो तो `CapOverflow`。
- `into_inner` / `as_inner` / `as_inner_mut`: ऑनर वापस ले या बरो; आख़िरी दोनों व्यू से बाहर निकालते हैं।
- `start` / `end` / `range`: व्यू का बेस बफ़र में एब्सोल्यूट ऑफ़सेट।
- `sub_slice` / `sub_slice_mut` / `flatten`: आगे कटिंग, या दो लेवल व्यू को एक में मर्ज।
- `IoBufExt::try_slice` / `slice`: हर रीड-ओनली बफ़र के लिए व्यू कटाओ, `slice` आउट-ऑफ-बाउंड पर पैनिक।
- `IoBufMutExt::try_slice_mut` / `slice_mut`: हर राइटेबल बफ़र के लिए राइटेबल व्यू कटाओ।

`Slice` में `IoBuf`, `IoBufMut`, `SetLen` इम्प्लीमेंटेड; डिस्मॉंटाइल में बेस एड्रेस को विज़िबल स्टार्ट तक आगे बढ़ाया जाता है, टोकन पूरा एलोकेशन पकड़ता है, रीबिल्ड में टोकन से वही व्यू रीस्टोर।

### डुअल-सेगमेंट वेक्टर

`IoPair<A, B>` दो बफ़र का पेर है, फ़ील्ड पब्लिक, एक कॉल में दोनों सेगमेंट सबमिट।

- `new` / `into_inner`: दो ऑनर रैप और वापस लेना।
- `IoVecBuf`: `vec_len` हमेशा 2, `total_len` दोनों इनिशियलाइज़ेड लेंथ का टोटल, `into_raw_vec` ज़्यादातन दो एंट्री लिखता है।
- `IoVecBufMut`: `total_cap` दोनों कैपेसिटी का टोटल, `into_raw_mut_vec` ज़्यादातन दो राइटेबल एंट्री, `set_vec_len` पहले सेगमेंट भरकर दूसरे को एलोकेट।

पहला बफ़र डिस्मॉंटाइल के बाद गार्ड टोकन पकड़ता है, दूसरा डिस्मॉंटाइल पैनिक होने पर गार्ड पहले को रीस्टोर करता है — न लीक, न डुबल-फ़्री।

### लोकल ऑनर

`LocalBuf` और `LocalBufMut` सिर्फ़ एक कोर के; रेफ़रेंस काउंट `Cell<u32>` में, टाइप न `Send` न `Sync`।

`LocalBuf` के तीन संग्रहण तरीके हैं: 23 बाइट (`INLINE_CAP`) से अधिक न होने वाले पेलोड मान में रखे जाते हैं; स्थिर पेलोड `&'static [u8]` उधार लेता है; बड़े पेलोड साझा ब्लॉक में रखे जाते हैं। साझा ब्लॉक के दो प्रकार के हेड होते हैं: सामान्य ब्लॉक 16 बाइट `RcShared` और पेलोड को एक ही आवंटन में रखता है, अलग हेड `DetachedShared` अलग से आवंटित होता है, जो सटीक आकार के बेयर ब्लॉक की ओर इशारा करता है। केवल `LocalBuf` `Clone` कारित करता है: इनलाइन पेलोड बाइट-दर-बाइट कॉपी होता है, स्थिर पेलोड साझा रहता है, साझा ब्लॉक का रेफ़रेंस काउंट एक बढ़ाया जाता है।

- `new` / `from_static`: एम्प्टी वैल्यू कोई एलोकेशन नहीं, स्टैटिक पेलोड कॉपी नहीं।
- `copy_from_slice`: पेलोड को इनलाइन मान या सामान्य साझा ब्लॉक में कॉपी करता है।
- `from_vec`: `INLINE_CAP` से अधिक न होने वाले पेलोड इनलाइन कॉपी किए जाते हैं; बड़े पेलोड `Vec` का हीप आवंटन सीधे सौंप लेते हैं, न कॉपी होता है न पुनः आवंटन; खाली वेक्टर सामान्य कॉपी की तरह संभाला जाता है और स्वयं मुक्त कर दिया जाता है।
- `len` / `is_empty` / `as_slice`: विज़िबल बाइट।
- `slice`: इनलाइन पेलोड नए इनलाइन वैल्यू में कॉपी; स्टैटिक और शेर्ड ब्लॉक ज़ीरो-कॉपी शेयर, शेर्ड ब्लॉक में पहले काउंट बढ़ा फिर पॉइंटर आगे।
- `split_to` / `split_off`: दिए पोज़िशन पर विज़िबल बाइट दो भागों में; शेर्ड ब्लॉक में सिर्फ़ रेफ़रेंस बढ़ा और पॉइंटर मूव, इनलाइन पेलोड इन-प्लेस कॉपी।
- `try_into_mut`: तभी सफल होता है जब पेलोड सामान्य साझा ब्लॉक या अलग-हेड ब्लॉक हो और `ref_cnt == 1` हो; इनलाइन, स्थिर, अन्य मालिकों वाले, तथा पूल्ड ब्लॉक वैसा ही लौटते हैं। अलग-हेड ब्लॉक साथ में हेड से भी अलग हो जाता है, मूल बेस पॉइंट और क्षमता से हेड-रहित लिखने-योग्य बफर में बहाल होता है। सफलता पर `len > 0` में `ptr` से ब्लॉक के अंत तक लिखने-योग्य होता है, `len == 0` में प्रीफ़िक्स सीधे पुनर्प्राप्त होता है।

`LocalBuf` का `IoBuf::into_raw` नॉन-इम्प्टी इनलाइन पेलोड को पहले शेर्ड ब्लॉक में प्रमोट करता है, टोकन हटाने से कर्नल को दिया एड्रेस इनवालिड नहीं होता; इम्प्टी इनलाइन ज़ीरो-लेंथ डेंडिंग एड्रेस देता है। टोकन `LocalRaw` मूल वैल्यू को पूरा पकड़ता है, `from_raw` सीधे वापस लेता है।

`LocalBufMut` में इनलाइन पथ नहीं होता, और यह `Clone` भी नहीं कारित करता: `with_cap` में `cap > 0` पर बिल्कुल `cap` बाइटों का हेड-रहित बेयर ब्लॉक आवंटित होता है, कोई हेड नहीं जोड़ा जाता, इसलिये 4 KiB अनुरोध ठीक से आवंटक के 4 KiB आकार-वर्ग में पड़ता है; `cap == 0` में `new` की तरह कुछ आवंटित नहीं होता। एकल मालिक विनाशक बेयर ब्लॉक को सीधे मुक्त करता है।

- `len` / `cap` / `is_empty` / `remaining_mut`: विज़िबल लेंथ, कैपेसिटी, एम्प्टी चेक, रेमैनिंग राइटेबल।
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: विज़िबल बाइट की रीड/राइट और लेंथ एडजस्ट, `set_len` `unsafe`।
- `clear`: सभी बाइट छुपाए, और यदि यह एकल मालिक हो तो ब्लॉक के प्रारंभ पर खाली हुए प्रीफ़िक्स को क्षमता में वापस गिना; अलग-हेड ब्लॉक साथ में हेड से अलग होकर हेड-रहित अवस्था में बहाल होता है।
- `reserve`: शेष क्षमता पर्याप्त होने पर आवंटन नहीं होता; एकल मालिक हो और पूरा ब्लॉक पर्याप्त हो तो प्रीफ़िक्स को ब्लॉक के प्रारंभ पर वापस ले जाया जाता है और प्रीफ़िक्स पुनर्प्राप्त होता है; अन्यथा नया बेयर ब्लॉक आवंटित होता है, क्षमता `len + additional`, `GROW_MIN` (64) और पुरानी क्षमता का दोगुना — तीनों में से अधिकतम — ली जाती है, फिर प्रीफ़िक्स कॉपी किया जाता है।
- `put_slice` / `put_u8`: पहले स्पेस ensure फिर एपेंड।
- `split_to_frozen` / `freeze`: पहले `at` बाइट या पूरा सेगमेंट पठन-मत्र `LocalBuf` में जमा देता है, चरम मान के साथ एक ही ब्लॉक साझा होता है और दायरा असमापक होता है; हेड-रहित ब्लॉक पहली बार साझा होने पर अलग हेड जोड़ा जाता है, `freeze` में `INLINE_CAP` से अधिक न होने वाले पेलोड के लिए इनलाइन कॉपी किया जाता है और बेयर ब्लॉक मुक्त कर दिया जाता है।

`LocalMutRaw` कर्नल को दिया टोकन है; `LocalBufMut` का `into_raw` विज़िबल प्रिफ़िक्स सौंपता है, `into_raw_mut` पूरी कैपेसिटी।

### पेज ब्लॉक पूल

`SizeClass` पांच ब्लॉक-साइज़ क्लास है, `CLASS_CNT` = 5।

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` क्रमशः 1, 2, 4, 16, 64 KB।
- `block_per_arena`: पहले तीन क्लास में 64 ब्लॉक/पेज ब्लॉक एरीना, `K16` में 32, `K64` में 16।
- `arena_byte_len`: ब्लॉक-साइज़ × ब्लॉक-काउंट, हमेशा 4KB का मल्टिपल।
- `for_size`: वो सबसे छोटी क्लास जो उस साइज़ को फ़िट करे; ज़ीरो या 64 KB से ऊपर पर `None`।

`PoolCfg` रिक्लेमेशन स्ट्रेटेजी बताता है, `new` में डिफ़ॉल्ट एरीना रीटेंशन नहीं, दो कोंस्यूटिव आइडल टिक के बाद रिक्लेमेशन।

- `with_min_keep_arena` / `min_keep_arena`: हर क्लास में आइडल पर न्यूनतम रीटें एरीना काउंट।
- `with_idle_tick_min` / `idle_tick_min`: कितने कोंस्यूटिव आइडल टिक के बाद रिक्लेमेशन की अनुमति।

`BufPool` एकल कोर में पाँच श्रेणी के पेज-ब्लॉक क्षेत्र धारण करता है, प्रत्येक पेज-ब्लॉक क्षेत्र सीधे कर्नेल से मैप होता है, ब्लॉक स्थिति `u64` बिटमैप में दबाई जाती है: पहले 64 पेज-ब्लॉक क्षेत्रों के उपलब्ध बिट बाल्टी में इनलाइन रहते हैं, अधिक को पूरक बिटमैप में रखा जाता है। आवंटन और वापसी इनलाइन गरम पथ हैं; वापसी पर केवल तभी उपलब्ध बिट लिखा जाता है जब पेज-ब्लॉक क्षेत्र पूर्ण से खाली-ब्लॉक-युक्त अवस्था में आए, बाकी स्थितियों में बिटमैप को छुआ नहीं जाता। बाल्टी स्थिति `UnsafeCell` में रखी जाती है, प्रत्येक ऑपरेशन केवल उसी कॉल के भीतर एक बार एक्सक्लूसिव बोररो लेता है और तुरंत समाप्त कर देता है, न बोररो टकराव होता है न `RefCell` का चालू-समय निरीक्षण; `handle_cnt` संरचना के प्रथम फ़ील्ड में रखा जाता है, `Rc` गणना और प्रथम बाल्टी के गरम फ़ील्ड के साथ प्रथम कैश लाइन साझा करता है, वापसी पथ इसे पहले पढ़ता है, फिर निर्णय लेता है कि खाली स्थिति को छुएगा या नहीं।

- `new` / `with_cfg` / `cfg`: पूल बनाएँ और स्ट्रेटेजी पढ़ें/सेट करें।
- `alloc` / `alloc_for`: दी गई क्लास या न्यूनतम फ़िट-साइज़ का ब्लॉक लें; बड़ा साइज़/ज़ीरो पर `None`।
- `trim_idle_rss`: मोंोटोनिक नैनोसेकंड रीडिंग लेता है, इंटीजर एक्सपोनेंशियल वेटेड मूविंग एवरेज से हाई-वॉटरमार्क एस्टिमेट, आइडल एरीना की मैपिंग हटाए या रेज़िडेंट पेज इन-प्लेस ड्रॉप करे, रिक्लेम्ड काउंट रिटर्न।
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: एक्टिव ब्लॉक, मैप्ड एरीना, मैप्ड बाइट काउंट।
- क्लोन सिर्फ़ हैंडल काउंट बढ़ाता है; आख़िरी हैंडल रिलीज़ पर, पूरी तरह आइडल एरीना तुरंत अनमैप, बिज़ी एरीना आख़िरी ब्लॉक रिटर्न पर खुद फ़्री।
- `ReclaimHook` इम्प्लीमेंटेड, `on_reclaim` `trim_idle_rss` पर फ़ॉरवर्ड।

`PooledBuf` उधार लिया गया राइटेबल ब्लॉक है; डिस्ट्रक्ट, फ़्रीज़, या टोकन रिलीज़ — सब ब्लॉक वापस एरीना में भेजते हैं।

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: विज़िबल लेंथ, ब्लॉक-साइज़, क्लास, लेंथ एडजस्ट।
- `as_slice` / `as_mut_slice` / `set_len`: विज़िबल बाइट और `unsafe` लेंथ एडजस्ट।
- `freeze`: विज़िबल बाइट को `LocalBuf` में फ़्रीज़ करे, हेड को कस्टम ड्रॉप कॉलबैक वाले ब्लॉक-हेड में बदले; पूल हैंडल रिलीज़ होने के बाद भी आख़िरी व्यू डिस्ट्रक्ट पर ब्लॉक सही एरीना में वापस, इम्प्टी वैल्यू सीधे रिटर्न।
- `IoBuf`, `IoBufMut`, `SetLen` इम्प्लीमेंटेड; टोकन `PooledRaw` पूरा ब्लॉक पकड़ता है।

### कम्बिनेटर

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt`, `WriteAtRentExt` — सभी correspondिंग स्ट्रीम के लिए ऑटो-इम्प्लीमेंटेड, नेटिव `impl Future` रिटर्न, बॉक्सिंग नहीं।

- `read_exact`: `0..buf_cap()` तक भर देता है; पहला दौर बफर को सीधे स्ट्रीम को सौंपता है, `Slice` नहीं लिपटा जाता, भरते ही लौट जाता है, केवल आंशिक पठन या `Interrupted` पर जारी-प्रवाह लूप में जाता है; क्षमता शून्य होने पर सीधे सफल, `u32::MAX` से अधिक होने पर सौंपने से पहले अस्वीकृत; स्रोत की शीघ्र समाप्ति पर `UnexpectedEof`, स्ट्रीम द्वारा बफर छोटा कर देने पर `InvalidData`।
- `write_all`: पूरा इनिशियलाइज़्ड प्रीफ़िक्स लिखता है; पहला दौर भी बफर को सीधे सौंपता है, एक बार पूरा लिख लेते ही लौट जाता है; प्राप्तकर्ता एक भी बाइट स्वीकार न करे तो `WriteZero`।
- `write_vec_all`: `total_len` के हिसाब से पूरा वेक्टर लिखना; आंशिक राइट से इंटरनल कर्सर एक्सेप्टेड बाइट हिड करता है, अगली राउंड सही पोज़िशन से।
- `read_exact_at`: `&self` से `off` से कोंटीन्यूअस लॉकेशनल रीड, ऑफ़सेट प्रोग्रेस के साथ आगे बढ़ता है; `u64` ओवरफ़्लो पर `BufError::OffsetOverflow`।
- `write_all_at`: `&mut self` से एक्सक्लूसिव लॉकेशनल राइट, उसी हैंडल पर राइट इंटरलीवींग से बचाव।

हर मेथड एरर पर बफ़र एरर के साथ लौटता है।

### मैनेज्ड कॉपी

`copy_managed` और `copy_managed_pooled` मैनेज्ड रीडर का हर बार उधार लिया विंडो राइट-साइड में लिखते हैं; विंडो पहले स्टैज में कॉपी, फिर `consume` कर रिटायर, तब राइट सबमिट — इसलिए राइट रीडर का रिंग-बफ़र शेयर नहीं करता।

- `copy_managed`: प्रथम श्रृंखल में 64 KB का निश्चित हेड-रहित `LocalBufMut` स्टेजिंग के लिए आवंटित किया जाता है, तदोपरान्त प्रत्येक श्रृंखल में `clear` के पश्चात `put_slice`।
- `copy_managed_pooled`: पहली राउंड में विंडो-साइज़ के हिसाब से पूल से न्यूनतम फ़िट ब्लॉक लें, विंडो बढ़ने पर ज़्यादातन `K64` तक; सारी क्लास से ऊपर `InvalidInput`; स्टैज ब्लॉक पूल से, फेल/कैंसल पर सीधे रिटर्न।
- दोनों राइट-साइड द्वारा एक्सेप्टेड टोटल बाइट रिटर्न, काउंट `u64` ओवरफ़्लो पर `InvalidData`।

दोनों का फ़र्क़ सिर्फ़ स्टैज स्रोत में: पहले वाला हिप ब्लॉक बनाता है, दूसरा पूल ब्लॉक रीयूज़ करता है।

### ऑप्शनल बाइट हैंडल

ऑप्शनल `bytes` डिपेंडेंसी ऑन होने पर, `ByteBuf` इमुटेबल `Bytes` रैप करता है, `ByteBufMut` `BytesMut` रैप करता है, दोनों `#[repr(transparent)]`।

- `ByteBuf`: `new`, `into_inner`, `as_inner`, `Bytes` से द्वि-दिशीय कन्वर्ज़न; `IoBuf` इम्प्लीमेंटेड, टोकन ही `Bytes` है।
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut`, `SetLen` इम्प्लीमेंटेड, राइटेबल एड्रेस पूरी कैपेसिटी कवर करता है।

### एरर

`BufError` में `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }`, `OffsetOverflow { off, delta }` तीन वैरिएंट, `io::Error` कन्वर्ज़न में सारे `InvalidInput` पर मैप।
