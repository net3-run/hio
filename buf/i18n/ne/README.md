[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio रनटाइमको बफर आधार तह, जसले सिंगल-कोर इभेन्ट लुपका लागि एलाइन स्टोरेज, कम्प्याक्ट व्यू, गैर-एटमिक लोकल ओनर, पेज-एलाइन पेज ब्लक पूल, र बक्स-मुक्त रिड/राइट कम्बाइनर प्रदान गर्छ।

कम्प्लिट रिड/राइट कलमा इनरनले बफर राखिरहेको बेला यוזर-स्पेष्टले एक्स्क्लुसिभ पोइन्टर छोड्न मिल्दैन, फर्केपछि बफरलाई तस्मै फिर्ता दिनुपर्छ। `hio_buf` ले यी प्रतिबन्धहरूलाई टाइपमा जड गर्छ: एड्रेस जीवनचक्रभरि स्थिर रहन्छ, ओनरशिप पूरा तरिकाले हस्तान्तरण गरेर पुनर्निर्माण हुन्छ, असफलता वा क्यानसलमा एलोकसन लीक हुँदैन।

## मुख्य विशेषताहरू

- हस्तान्तरणमा एल्ययास नछाड्ने: टोकनले सम्पूर्ण ब्लक ओनरसुधे राख्छ, इनरन प्रयोग कालावधिमा ड्याङ्गल रेफरेन्स हुँदैन।
- एड्रेस स्थिरता: इनलाइन पेइलोडलाई इनरनमा दिनुअगावै शेयर्ड ब्लकमा प्लस गरिन्छ, टोकन सारिए पनि पोइन्टर ब्याड हुँदैन।
- कम्प्याक्ट व्यू: अफसेट `u32` मा राखिन्छ, दोहोरो खण्डनमा पुनः एलोकसन हुँदैन।
- गैर-एटमिक काउन्ट: सिंगल कोरभित्र साधारण इन्टिजर्सले ओनर संख्या राख्छ, एटमिक इन्स्ट्रक्सन चाहिँदैन।
- पूल-बेस्ड ज़ेरो-कोपी: फ्रोजले ओनरशिप मात्र हस्तान्तरण गर्छ, ब्लक अन्तिम व्यू बहिष्कृत हुँदा फिर्ता हुन्छ।
- आइडल रिकभर: सक्रिय हाई-वाटरमार्कले अनम्याप गर्न वा रेसिडन्ट पेज इन-प्लेसमा खाली गर्न निर्णय गर्छ।
- असफलतामा बफर नगुमाउने: कम्बाइनरले त्रुटि र बफर दुवै फिर्ता गर्छ।
- वैकल्पिक `bytes`: `Bytes` र `BytesMut` को र्याप प्रदान गर्छ।

## फाइल लेआउट

- `src/lib.rs`: मोड्युल एक्सपोर्ट, सबै सब्लिक टाइपहरू crate root बाट इम्पोर्ट गरिन्छ।
- `src/error.rs`: `BufError` र `io::Error` मा कन्भर्सन।
- `src/sys.rs`: प्रिभेट सिस्टम कल, हेज पेज हिन्ट, पेज ब्लक म्याप र रिजन, रेसिडन्ट पेज खाली गर्ने।
- `src/raw.rs`: `IoPair`, र वैकल्पिक `bytes` डिपेन्डेन्सी अन्तर्गत `ByteBuf` र `ByteBufMut`।
- `src/aligned.rs`: `ALIGN_4K` र `AlignedBuf`।
- `src/slice.rs`: `Slice` र रिड/राइट दुवै तर्फको खण्डन एक्सटension ट्रेट `IoBufExt`, `IoBufMutExt`।
- `src/local.rs`: `LocalBuf`, `LocalBufMut` र टोकन `LocalRaw`, `LocalMutRaw`।
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` र `CLASS_CNT`।
- `src/comb.rs`: चार कम्बाइनर ट्रेट, र `copy_managed` र `copy_managed_pooled`।
- `examples/buf_basic.rs`: पूरा चलाउन सकिने देमो।

## प्रयोग र इन्टरफेस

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

पूरा चलाउन सकिने देमो [examples/buf_basic.rs](../../examples/buf_basic.rs) मा हेर्नुहोस्।

## इन्टरफेस

### एलाइन स्टोरेज

`AlignedBuf` को सुरुवाती एड्रेस `ALIGN_4K` (4096 बाइट) मा एलाइन हुन्छ, स्ट्रकचर 24 बाइट घुन्छ, सिधा रिड/राइटका लागि उपयुक्त; यसले सम्पूर्ण एलोकसन एक्स्क्लुसिभ राख्छ, थ्रेड-क्रस मोभ गर्न सकिन्छ, तर रेडेबल बाइट शेयर हुँदैन।

- `try_with_cap` / `with_cap`: `cap` बाइट एलोक, देखिने लम्बाई शून्य; लेआउट रिप्रेजेन्ट गर्न नसक्दा पहिलो `BufError::CapOverflow` फर्काउँछ, दोस्रो सिधै प्यानिक गर्छ।
- `with_zeroed`: `cap` बाइट एलोक र ज़ेरो-इनिशियलाइज, देखिने लम्बाई क्षमता बराबर।
- `from_slice`: एलोक र `src` कपी, देखिने लम्बाई स्लाइस लम्बाई बराबर।
- `cap` / `len` / `is_empty`: क्षमता, देखिने लम्बाई र खाली परीक्षण।
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: पहिलो बाइट एड्रेस र देखिने प्रिफिक्स।
- `clear` / `truncate` / `set_len`: सबै बाइट छुपाउने, ट्रंकेट गर्ने, देखिने लम्बाई समायोजन; `set_len` `unsafe` छ, क्षमता भन्दा बढीमा क्षमतासम्म ट्रंक हुन्छ।
- `hint_hugepage`: इनरनले यो एलोकसन हेज पेजले सपार्ट गर्न सोझाउँछ, `false`ले सपोर्ट नभएको, अस्वीकृत वा हिन्ट गर्न कुनै बाइट नभएको जनाउँछ।

खाली मानले `ALIGN_4K` एड्रेस भएको ड्याङ्गल पोइन्टर प्रयोग गर्छ, ज़ेरो-लम्बाई स्लाइस ब्युलीक हुन्छ; `Deref`, `AsRef` र `AsMut` सबै देखिने प्रिफिक्सतिर संकेत गर्छन्। `IoBuf` टोकन एड्रेस, क्षमता र लम्बाई हो, `IoBufMut`ले पूरा क्षमता इनरनमा दिन्छ।

### कम्प्याक्ट व्यू

`Slice<B>`ले आधार बफर माथि `start..end` राख्छ, दुईवटा अफसेट `u32` मा सिकियो, `Slice<Vec<u8>>` ठीक 32 बाइट हुन्छ, पुनः खण्डनमा एलोकन हुँदैन।

- `Slice::new` / `new_mut`: क्रमशः इनिसियलाइज प्रिफिक्स र रेडेबल क्षमता अनुसार रेन्ज जाँच; बाहिर `BufError::SliceOutOfBound` फर्काउँछ, अन्तिम अफसेट `u32` मा फिट नभए `CapOverflow`।
- `into_inner` / `as_inner` / `as_inner_mut`: ओनर लिने वा बोर गर्ने, पछिका दुईले व्यू बाहिर फर्काउँछन्।
- `start` / `end` / `range`: व्यूको आधार बफरमा भन्येकल्युट अफसेट।
- `sub_slice` / `sub_slice_mut` / `flatten`: पुनः खण्डन, वा दुई तहको व्यूलाई एउटामा मिलाउने।
- `IoBufExt::try_slice` / `slice`: हरेक रिड-ओनली बफरबाट व्यू काट्ने, `slice` बाहिर जाँदा प्यानिक गर्छ।
- `IoBufMutExt::try_slice_mut` / `slice_mut`: हरेक रेडेबल बफरबाट रेडेबल व्यू काट्ने।

`Slice`ले `IoBuf`, `IoBufMut` र `SetLen` सम्पादन गर्छ: डिस्ट्रक्ट गर्दा आधार एड्रेसलाई देखिने सुरुभिर फार्वार्ड गर्छ, टोकनले सम्पूर्ण एलोकसन राख्छ, रिकभर गर्दा टोकनबाट समान व्यू पुनर्निर्माण हुन्छ।

### डुअल-सेगमेन्ट भेक्टर

`IoPair<A, B>` दुई बफरको टुपल हो, फिल्ड सब्लिक, एउटो कलले दुई सेगमेन्ट कम्मिट गर्न सकिन्छ।

- `new` / `into_inner`: दुई ओनर र्याप र फिर्ता लिने।
- `IoVecBuf`: `vec_len` सधैं 2, `total_len` दुई इनिसियलाइज लम्बाईको योग, `into_raw_vec` बढीमा दुई एन्ट्री लेख्छ।
- `IoVecBufMut`: `total_cap` दुई क्षमताको योग, `into_raw_mut_vec` बढीमा दुई रेडेबल एन्ट्री लेख्छ, `set_vec_len` पहिलो सेगमेन्ट भरएर दोस्रोमा एलोक गर्छ।

पहिलो बफर डिस्ट्रक्ट गर्दा पहिले गार्डले टोकन राख्छ, दोस्रो डिस्ट्रक्ट प्यानिक गर्दा गार्डले पहिलो रिस्टोर गर्छ, लीक र डुपलिकेट फ्री दुवै हुँदैन।

### लोकल ओनर

`LocalBuf` र `LocalBufMut` एउटा कोरकै हुन्छन्, रेफरेन्स काउन्ट `Cell<u32>` मा राखिन्छ, टाइप `Send` र `Sync` दुवै होइन।

`LocalBuf` मा तीन भण्डारण विधियाँ छन्ः २३ बाइट（`INLINE_CAP`）सम्मको पेभार्ड मान भित्र राखिन्छ; स्थिर पेभार्ड `&'static [u8]` उधारिन्छ; ठूला पेभार्ड साझा ब्लकमा राखिन्छन्। साझा ब्लकका दुई प्रकारका हेड छन्ः सामान्य ब्लकले १६ बाइट `RcShared` र पेभार्ड एउटै एलोकेशनमा राख्छ, छुट्याइएको हेड `DetachedShared` ले अलग एलोकेशन गरी ठीक साइजको बेयर ब्लकमा संकेत दिन्छ। केवल `LocalBuf` ले `Clone` कार्यान्वयन गर्छः इनलाइन पेभार्ड बेट-बा-बेट प्रतिलिपि गरिन्छ, स्थिर पेभार्ड साझा रहन्छ, साझा ब्लकमा एउटा थप्प हुन्छ।

- `new` / `from_static`: खाली मानले एलोक गर्दैन, स्टेटिक पेइलोड कपी गर्दैन।
- `copy_from_slice`：पेभार्ड इनलाइन मानमा वा सामान्य साझा ब्लकमा प्रतिलिपि गर्छ।
- `from_vec`：`INLINE_CAP` सम्मको पेभार्ड इनलाइन प्रतिलिपि गरिन्छ; ठूला पेभार्डले `Vec` को हियड एलोकेशन सिधै लिन्छ, न प्रतिलिपि हुन्छ न पुनर्-एलोकेशन; खाली भेक्टर सामान्य प्रतिलिपि जस्तै व्यवहार गरी आफैँ रिजिज गर्छ।
- `len` / `is_empty` / `as_slice`: देखिने बाइटहरू।
- `slice`: इनलाइन पेइलोड नयाँ इनलाइन भालुमा कपी; स्टेटिक र शेयर्ड ब्लक ज़ेरो-कोपी शेयर, शेयर्ड ब्लक पहिले बढाएर पोइन्टर फार्वार्ड गर्छ।
- `split_to` / `split_off`: निर्धारित स्थानमा देखिने बाइट दुईमा विभाजन, शेयर्ड ब्लकमा रेफरेन्स बढाएर पोइन्टर सार्छ, इनलाइन पेइलोड इन-प्लेस कपी गर्छ।
- `try_into_mut`：केवल तब सफल हुन्छ जब पेभार्ड सामान्य साझा ब्लक वा छुट्याइएको हेड ब्लक हो र `ref_cnt == 1` हो; इनलाइन, स्थिर, अरू स्वामिकारी भएका, र पूल्ड ब्लक सबै जस्तैै फर्केर आउँछन्। छुट्याइएको हेड ब्लकले हेडलाई पनि छुट्याउँछ र मूल बेस र क्यापिसिटी अनुसार हेडलेस लेखनयोग्य बफरमा परिवर्तन गर्छ। सफल भएमा `len > 0` मा `ptr` बाट ब्लक-अन्त्यसम्म लेखनयोग्य हुन्छ, `len == 0` मा प्रिफिक्स सिधै रिजिज गरिन्छ।

`LocalBuf` को `IoBuf::into_raw` गैर-खाली इनलाइन पेइलोडलाई पहिले शेयर्ड ब्लकमा प्लस गर्छ, टोकन सारिए पनि इनरनमा दिइएको एड्रेस ब्याड हुँदैन; खाली इनलाइनले लम्बाई शून्यको ड्याङ्गल एड्रेस फर्काउँछ। टोकन `LocalRaw`ले मूल भालु पूरा राख्छ, `from_raw` सिधै फिर्ता लिन्छ।

`LocalBufMut` मा इनलाइन पथ छैन, र `Clone` पनि कार्यान्वयन गर्दैनः `with_cap` मा `cap > 0` हुँदा ठ्याक्कै `cap` बाइटको हेडलेस बेयर ब्लक सिधै एलोकेट गर्छ, कुनै हेड थप्दैन, त्यसैले ४ KiB अनुरोधले एलोकेटरको ४ KiB साइज-क्लास ठ्याक्कै हिट गर्छ; `cap == 0` मा `new` जस्तै केही एलोकेट गर्दैन। एक्स्कलुसिभ डिस्ट्रक्टरले बेयर ब्लक सिधै रिजिज गर्छ।

- `len` / `cap` / `is_empty` / `remaining_mut`: देखिने लम्बाई, क्षमता, खाली परीक्षण र बाँकी रेडेबल।
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: देखिने बाइटको रिड/राइट र लम्बाई समायोजन, `set_len` `unsafe` हो।
- `clear`：सबै बाइट छुपाउँछ, र यो एकमात्र स्वामी भएमा ब्लकको सुरुमा खाली भएको प्रिफिक्स क्षमतामा जोडिन्छ; छुट्याइएको हेड ब्लकले हेड पनि छुट्याउँछ, हेडलेस अवस्थामा फर्काउँछ।
- `reserve`：बाँकी क्षमता पर्याप्त भए एलोकेशन हुँदैन; एकमात्र स्वामी हो र पूरा ब्लक पुग्छ भने प्रिफिक्स ब्लकको सुरुमा सार्छ र प्रिफिक्स रिजिज गर्छ; अन्यथा नयाँ बेयर ब्लक एलोकेट गर्छ, क्षमता `len + additional`, `GROW_MIN`（६४）र पुरानो क्षमताको दुई गुण्य — यी तीनमध्ये अधिकतम लिन्छ, र प्रिफिक्स प्रतिलिपि गरिन्छ।
- `put_slice` / `put_u8`: पहिले ठाउँ सुनिश्चित गरेर थप्छ।
- `split_to_frozen` / `freeze`：पहिलो `at` बाइट वा पूरा सेगमेट रो-रिड `LocalBuf` मा फ्रिज गरिन्छ, म्युटेबल मानसँग एउटै ब्लक साझा गर्छ र रञ्ज ओभरल्याप हुँदैन; हेडलेस ब्लक पहिलो साझा गर्दा छुट्याइएको हेड थप्प हुन्छ, `freeze` ले `INLINE_CAP` भन्दा कम पेभार्डलाई इनलाइन प्रतिलिपिमार्फत बेयर ब्लक रिजिज गर्छ।

`LocalMutRaw` इनरनमा दिइने टोकन हो; `LocalBufMut` को `into_raw` ले देखिने प्रिफिक्स दिन्छ, `into_raw_mut` ले सम्पूर्ण क्षमता दिन्छ।

### पेज ब्लक पूल

`SizeClass` पाँच ब्लक साइज टियर हो, `CLASS_CNT` 5 हुन्छ।

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` क्रमशः 1, 2, 4, 16 र 64 KB।
- `block_per_arena`: पहिलो तीन टियरमा हरेक पेज ब्लक एरिनामा 64 ब्लक, `K16` मा 32 ब्लक, `K64` मा 16 ब्लक।
- `arena_byte_len`: ब्लक साइज × ब्लक संख्या, सधैं 4KB को पूर्णांक गुणक।
- `for_size`: त्यो साइज राख्न सक्ने न्यूनतम टियर, शून्य वा 64 KB भन्दा माथि `None` फर्काउँछ।

`PoolCfg` रिकभरि स्ट्रटेजी वर्णन गर्छ, `new` ले डिफोल्ट रूपमा पेज ब्लक एरिना राख्दैन, दुई सन्तत् आइडल टिक पछि मात्र रिकभर गर्छ।

- `with_min_keep_arena` / `min_keep_arena`: हरेक टियर आइडल हुँदा कम्तीमा कति पेज ब्लक एरिना राख्ने।
- `with_idle_tick_min` / `idle_tick_min`: कति सन्तत् आइडल टिक पछि रिकभर अनुमति दिने।

`BufPool` एकल कोरमा पाँच-स्तरीको पेज-ब्लक क्षेत्र राख्छ, प्रत्येक पेज-ब्लक क्षेत्र सिधै केर्नेलबाट मैप गरिन्छ, ब्लक अवस्था `u64` बिटम्यापमा सिकिन्छः पहिलका ६४ पेज-ब्लक क्षेत्रको उपलब्ध बिट बकेटमा इनलाइन हुन्छ, थप बिटम्यापमा राखिन्छ। एलोकेशन र रिजर्न इनलाइन हट-पथ हुन्; रिजर्नमा केवल पेज-ब्लक क्षेत्र पूरा-भरेकोबाट खाली ब्लक भएमा मात्र उपलब्ध बिट लेखिन्छ, अन्य अवस्थामा बिटम्याप छुएँदैन। बकेट अवस्था `UnsafeCell` मा राखिन्छ, प्रत्येक अपरेस्यनमा एउटै कल भित्र मात्र एक पटक एक्स्कलुसिभ बोर्रो लिन्छ र तुरुन्तै समाप्त हुन्छ, त्यसैले बोर्रो-कन्फ्लिक्ट हुँदैन, न `RefCell` को रनटाइम जाँचको खर्च हुन्छ; `handle_cnt` संरचनाको पहिलो फिल्डमा राखिन्छ, `Rc` गणना र पहिलो बकेटको हट फिल्डसँग पहिलो क्यास-लाइन साझा गर्छ, रिजर्न पथले पहिले यो पढ्छ, अनि खाली अवस्था छुनुपर्ने निर्णय गर्छ।

- `new` / `with_cfg` / `cfg`: पूल बनाउने र स्ट्रटेजी पढ्ने/सेट गर्ने।
- `alloc` / `alloc_for`: निर्धारित टियर वा न्यूनतम फिट साइजको ब्लक जोड्ने, दोस्रोले शून्य र अति-ठूलो साइजका लागि `None` फर्काउँछ।
- `trim_idle_rss`: मोनोटोनिक नानोसेकेन्ड रीडिङ्ग लिन्छ, इन्टिजर एक्सपोनेन्सियल मूभिङ एभरेजले हाई-वाटरमार्क अनुमान गर्छ, आइडल एरिना अनम्याप गर्छ वा रेसिडन्ट पेज इन-प्लेस खाली गर्छ, रिकभर संख्या फर्काउँछ।
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: सक्रिय ब्लक, म्याप एरिना र म्याप बाइट संख्या।
- क्लोनले सिधे काउन्ट मात्र बढाउँछ; अन्तिम सिधे बहिष्कृत हुँदा, पूरा आइडल एरिना तत्काल अनम्याप हुन्छ, बिज्यासि एरिना अन्तिम ब्लक फिर्ता हुँदा आफै फ्री हुन्छ।
- `ReclaimHook` सम्पादन गर्छ, `on_reclaim` ले `trim_idle_rss` मा फर्वाड गर्छ।

`PooledBuf` जोडिएको रेडेबल ब्लक हो, डिस्ट्रक्ट, फ्रोज वा टोकन बहिष्करणले ब्लक एरिनामा फिर्ता गर्छ।

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: देखिने लम्बाई, ब्लक साइज, टियर र लम्बाई समायोजन।
- `as_slice` / `as_mut_slice` / `set_len`: देखिने बाइट र `unsafe` लम्बाई समायोजन।
- `freeze`: देखिने बाइटलाई `LocalBuf` मा फ्रोज गर्छ, हेड कस्टम डी-अलोक कलब्याक भएको ब्लक-हेडमा बदलिन्छ; पूल सिधे सबै बहिष्कृत भए पनि अन्तिम व्यू डिस्ट्रक्ट गर्दा ब्लक सही एरिनामा फिर्ता हुन्छ, खाली मान सिधै फिर्ता हुन्छ।
- `IoBuf`, `IoBufMut` र `SetLen` सम्पादन गर्छ; टोकन `PooledRaw`ले सम्पूर्ण ब्लक राख्छ।

### कम्बाइनर

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` र `WriteAtRentExt` सबै सम्बन्धित स्ट्रिमका लागि आटो-सम्पादन गर्छन्, नेटिभ `impl Future` फर्काउँछन्, बक्स गर्दैनन्।

- `read_exact`：`0..buf_cap()` पुरानोसम्म भर्छ; पहिलो पाला बफर सिधै स्ट्रिममा दिन्छ, `Slice` म्याप गर्दैन, भर्नमा सफल भए फर्छ, केवल आंशिक पढाइ वा `Interrupted` भएमा रिज्यूम लूपमा जान्छ; क्षमता शून्य भए सिधै सफल, `u32::MAX` भन्दा बढी भने दिनुअघि अस्वीकार; स्रोत अघि सकिनेमा `UnexpectedEof`, स्ट्रिमले बफर सानो बनाउनेमा `InvalidData`।
- `write_all`：सुरुभएको पूरा प्रिफिक्स लेख्छ; पहिलो पाला पनि बफर सिधै दिन्छ, एकपटकमा लेखिनेमा फर्छ; ग्राही एउटा बाइट पनि नलिँदा `WriteZero`।
- `write_vec_all`: `total_len` अनुसार सम्पूर्ण भेक्टर लेख्छ, आंशिक लेखन पछि इनरन कर्सरले स्वीकृत बाइट छुपाउँछ, अर्को राउंड सही स्थानबाट जारी राख्छ।
- `read_exact_at`: `&self` ले `off` बाट कन्टिन्यूअस लोकेटेड रिड गर्छ, अफसेट प्रगति अनुसार फार्वार्ड हुन्छ; अफसेट योग `u64` भन्दा बढीमा `BufError::OffsetOverflow`।
- `write_all_at`: `&mut self` ले एक्लुसिभ लोकेटेड राइट गर्छ, समान ह्यान्डलमा राइट इन्टरल्याक नहुने गरी।

हरेक मेथोड त्रुटिमा बफर त्रुटिसँगै फिर्ता हुन्छ।

### म्यानेज्ड कपी

`copy_managed` र `copy_managed_pooled` ले म्यानेज्ड रिडरले हरेक पटक जोड्ने विन्डोलाई राइट एन्डमा लेख्छन्, विन्डो पहिले टेम्पोररीमा कपी, त्यसपछि `consume` रिटाइर, अनन्तर राइट सटर्न, त्यसैले राइटले रिडरको रिंग बफर बोर गर्दैन।

- `copy_managed`：पहिलो पाला ६४ KB फिक्स्ड हेडलेस `LocalBufMut` स्टेज राख्छ, त्यसपछि प्रत्येक पाला `clear` गरेर `put_slice` गर्छ।
- `copy_managed_pooled`: पहिलो राउंडमा विन्डो साइज अनुसार पूलबाट न्यूनतम फिट ब्लक लिन्छ, विन्डो ठूलो भए बढीमा `K64` मा सक्किन्छ, सबै टियर भन्दा ठूलो `InvalidInput`; टेम्प ब्लक पूलबाट आउँछ, असफलता वा क्यानसलमा सिधै फिर्ता हुन्छ।
- दुवैले राइट एन्डले स्वीकृत कुल बाइट संख्या फर्काउँछन्, काउन्ट `u64` भन्दा बढीमा `InvalidData`।

दुवैको फरक केवल टेम्प स्रोतमा छ: पहिलोले आफ्नै हप ब्लक बनाउँछ, दोस्रोले पूल ब्लक पुनःप्रयोग गर्छ।

### वैकल्पिक बाइट ह्यान्डल

वैकल्पिक `bytes` डिपेन्डेन्सी सक्रिय गर्दा, `ByteBuf`ले इनभेरिएबल `Bytes` र्याप गर्छ, `ByteBufMut`ले `BytesMut` र्याप गर्छ, दुवै `#[repr(transparent)]` हुन्।

- `ByteBuf`: `new`, `into_inner`, `as_inner`, र `Bytes` सँग द्वि-दिशामा कन्भर्सन; `IoBuf` सम्पादन गर्छ, टोकन `Bytes` नै हो।
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` र `SetLen` सम्पादन गर्छ, रेडेबल एड्रेस सम्पूर्ण क्षमता समेट्छ।

### त्रुटि

`BufError` मा `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` र `OffsetOverflow { off, delta }` तीन भेरिएन्ट छन्, `io::Error` मा कन्भर्ट गर्दा सबै `InvalidInput` मा म्याप हुन्छन्।
