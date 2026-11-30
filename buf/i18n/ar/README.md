[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

طبقة الأساس للذاكرة المخزّنة في وقت تشغيل hio، تزود حلقة أحداث النواة الأحادية بتخزين محاذاة، وعرض مضغوط، وملكِية محلية غير ذرّية، وحوض كتل صفحات محاذاة، ومُجمِّعات قراءة وكتابة دون تَصَفُّير.

في نداءات القراءة والكتابة المُكمَلة، لا يُمكن للمستخدم أن يُبقي على مؤشّر حصري أثناء احتفاظ النواة بالذاكرة المخزّنة؛ وبعد العودة يجب إرجاع الذاكرة على حالها. يثبّت `hio_buf` هذه القيود في الأنواع: العناوين ثابتة طوال دورة الحياة، والملكِية تُسلَّم كاملةً ثم تُعاد بناؤها، ولا يُسبّب الفشل أو الإلغاء تسريب أي تخصيص。

## الميزات الأساسية

- التسليم لا يُبقي على تَكَلُيف: الرمز يحمل ملكية الكتلة كاملةً، ولا توجد مراجع معلقة خلال استخدام النواة.
- ثبات العنوان: تُرفَع الأحمال المضمَّنة إلى كتلة مشتركة قبل تسليمها للنواة، ونقل الرمز لا يُبطل المؤشر.
- عرض مضغوط: تُحفَظ الإزاحات بـ `u32`، والتقطيع المتكرر لا يستدعي تخصيصاً جديداً。
- عدّادات غير ذرّية: داخل النواة الواحدة تُدار أعداد المُلّاك بأعداد صحيحة عادية، ما يتجنّب الأوامر الذرّية.
- حوضية بنسخة صفرية: التجميد يُنقل الملكية فقط، وتُرجع الكتلة عند تحرير آخر عرض.
- استرجاع الخامل: يُحدَّد بناءً على الحدّ الأعلى النشط، إمّا فكّ إسناد كتل الصفحات الخاملة أو التخلّص من الصفحات المقيَمة في مكانها。
- لا فُقدان للذاكرة عند الفشل: المُجمِّعات تُرجع الخطأ مع الذاكرة معاً。
- اختياري `bytes`: يوفّر تغليفَ `Bytes` و `BytesMut`。

## تخطيط الملفات

- `src/lib.rs`: تصدير الوحدات؛ جميع الأنواع العلنية مُستورَدة من جذر الحزمة。
- `src/error.rs`: `BufError` والتحويل إلى `io::Error`。
- `src/sys.rs`: استدعاءات نظام خاصة — تلميحات الصفحات الكبيرة، إسناد كتل الصفحات وتحريرها، والتخلّص من الصفحات المقيَمة。
- `src/raw.rs`: `IoPair`، بالإضافة إلى `ByteBuf` و `ByteBufMut` تحت الاعتماد الاختياري `bytes`。
- `src/aligned.rs`: `ALIGN_4K` و `AlignedBuf`。
- `src/slice.rs`: `Slice` وسمات التوسيع للتقطيع في جانبي القراءة والكتابة `IoBufExt` و `IoBufMutExt`。
- `src/local.rs`: `LocalBuf` و `LocalBufMut` والرموز `LocalRaw` و `LocalMutRaw`。
- `src/pool.rs`: `BufPool` و `PoolCfg` و `PooledBuf` و `PooledRaw` و `SizeClass` و `CLASS_CNT`。
- `src/comb.rs`: أربع سمات مُجمِّعات، بالإضافة إلى `copy_managed` و `copy_managed_pooled`。
- `examples/buf_basic.rs`: عرض كامل قابل للتشغيل。

## الاستخدام والواجهة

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

انظر العرض الكامل القابل للتشغيل في [examples/buf_basic.rs](../../examples/buf_basic.rs)。

## الواجهة

### تخزين محاذاة

عنوان بداية `AlignedBuf` محاذاة إلى `ALIGN_4K` (4096 بايت)؛ البنية تشغل 24 بايتاً للكتابة والقراءة المباشرة؛ تملك التخصيص بالكامل حصرياً، يمكن نقلها بين الخيوط، لكنها لا تشارك بايتات قابلة للكتابة。

- `try_with_cap` / `with_cap`: تخصص `cap` بايتاً بالطول المرئي صفراً؛ عند تعذّر التمثيل بالبنية، يعيد الأول `BufError::CapOverflow` ويهبط الثاني مباشرةً。
- `with_zeroed`: تخصص `cap` بايتاً وتُصفِّر تهيئتها؛ الطول المرئي يساوي السعة。
- `from_slice`: تخصص وتُنسخ `src`؛ الطول المرئي يساوي طول المقتطع。
- `cap` / `len` / `is_empty`: السعة، الطول المرئي، والتحقق من الفراغ。
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: عنوان أول بايت والسُحْبة المرئية。
- `clear` / `truncate` / `set_len`: إخفاء كل البايتات، القَصّ، تعديل الطول المرئي؛ `set_len` غير آمن، وإذا تجاوز السعة يُقصّ إلى السعة。
- `hint_hugepage`: تطلب من النواة تغطية التخصيص بصفحات كبيرة؛ `false` تعني غير مدعومة أو مرفوضة أو لا توجد بايتات للتلميح。

القيمة الفارغة تستخدم مؤشراً معلقاً عند العنوان `ALIGN_4K`؛ مقتطع الطول صفراً ما زال صالحاً. `Deref` و `AsRef` و `AsMut` جميعها تُشير إلى السُحْبة المرئية. رمز `IoBuf` هو العنوان والسعة والطول، و `IoBufMut` يُسلّم النواة السعة الكاملة أيضاً。

### عرض مضغوط

`Slice<B>` يحفظ `start..end` فوق الذاكرة المخزّنة الأساس؛ الإزاحات الاثنتان مضغوطتان في `u32`، و `Slice<Vec<u8>>` تشغل 32 بايتاً بالضبط؛ التقطيع المتكرر لا يستدعي تخصيصاً。

- `Slice::new` / `new_mut`: يفحص النطاق مقابل السُحْبة المُهيَّأة والسعة القابلة للكتابة على التوالي؛ تجاوز النطاق يعيد `BufError::SliceOutOfBound`، وعدم احتواء إزاحة النهاية في `u32` يعيد `CapOverflow`。
- `into_inner` / `as_inner` / `as_inner_mut`: استرجاع أو استعارة المُلّاك؛ الأخيران يُخرجان من العرض。
- `start` / `end` / `range`: الإزاحات المطلقة للعرض داخل الذاكرة المخزّنة الأساس。
- `sub_slice` / `sub_slice_mut` / `flatten`: مواصلة التقطيع، أو دمج مستويين من العرض في مستوى واحد。
- `IoBufExt::try_slice` / `slice`: يُنتج عرضاً من كل ذاكرة مخزّنة للقراءة فقط؛ `slice` يهبط عند تجاوز النطاق。
- `IoBufMutExt::try_slice_mut` / `slice_mut`: يُنتج عرضاً قابلاً للكتابة من كل ذاكرة مخزّنة قابلة للكتابة。

`Slice` يتحقق `IoBuf` و `IoBufMut` و `SetLen`: عند التفكيك يُزاح العنوان الأساس إلى بداية الجزء المرئي، والرمز يحمل التخصيص كاملاً، وعند إعادة البناء يُستعاد العرض نفسه من الرمز。

### متجه مزدوج

`IoPair<A, B>` زوج من ذاكرتين مخزّنتين بحقول علنية؛ استدعاء واحد يُقدّم المقطعين معاً。

- `new` / `into_inner`: تغليف المُلّاكين واسترجاعهما。
- `IoVecBuf`: `vec_len` ثابت عند 2، و `total_len` مجموع الطولين المُهيَّئين، و `into_raw_vec` يكتب بحدّ أقصى خانتين。
- `IoVecBufMut`: `total_cap` مجموع سعتي المذاكرتين، و `into_raw_mut_vec` يكتب بحدّ أقصى خانيتين قابلتين للكتابة، و `set_vec_len` يملأ المقطع الأول قبل تخصيص الثاني。

بعد تفكيك الذاكرة الأولى، يحمل الحارس الرمز؛ لو هبط التفكيك الثاني، يُعيد الحارس الأول إلى حالته — لا تسريب ولا تحرير مكرر。

### ملكية محلية

`LocalBuf` و `LocalBufMut` تنتمي لنواة واحدة فقط؛ عدّاد المراجع في `Cell<u32>`، والأنواع موسَّمة كغير `Send` وغير `Sync`。

يتوفّر في `LocalBuf` ثلاث طرق للتخزين: توضع الحمولة التي لا يتجاوز حجمها 23 بايتًا (`INLINE_CAP`) داخل القيمة؛ وتستعير الحمولة الثابتة `&'static [u8]`؛ أما الحمولات الأكبر فتوضع في كتلة مشتركة. وللكتل المشتركة نوعان من الترويسات: تضع الكتلة العادية `RcShared` بحجم 16 بايتًا مع الحمولة في التخصيص نفسه، بينما تُخصَّص الترويسة المنفصلة `DetachedShared` بصورة مستقلة وتشير إلى كتلة خام بالحجم الدقيق. و`LocalBuf` وحده هو الذي يطبّق `Clone`: تُنسخ الحمولة المضمّنة بايتًا بايتًا، وتُشارَك الحمولة الثابتة، ويُزاد عدّاد الكتلة المشتركة بمقدار واحد.

- `new` / `from_static`: القيمة الفارغة لا تخصص، والحمولة الثابتة لا تُنسخ。
- `copy_from_slice`: تنسخ الحمولة إلى قيمة مضمّنة أو كتلة مشتركة عادية.
- `from_vec`: تُنسخ الحمولة التي لا تتجاوز `INLINE_CAP` داخل القيمة؛ أما الحمولات الأكبر فتتولى مباشرةً تخصيص `Vec` في الكومة، دون نسخ أو إعادة تخصيص؛ ويُعالَج المتجه الفارغ بمسار النسخ العادي ويُحرَّر تلقائيًا.
- `len` / `is_empty` / `as_slice`: البايتات المرئية。
- `slice`: الحمولة المضمَّنة تُنسخ إلى قيمة مضمَّنة جديدة；الثابتة والمشاركة تُشارَك بنسخة صفرية، والمشاركة تزداد إحداً ثم يتقدّم المؤشر。
- `split_to` / `split_off`: تقسيم البايتات المرئية إلى قسمين عند المواضع المحددة؛ الكتلة المشتركة تزداد مراجعها ويتحرك المؤشر فقط، والحمولة المضمَّنة تُنسخ في مكانها。
- `try_into_mut`: لا ينجح إلا إذا كانت الحمولة كتلة مشتركة عادية أو كتلة ذات ترويسة منفصلة وكان `ref_cnt == 1`؛ أما الحمولة المضمّنة أو الثابتة، أو التي ما زال لها مالكون آخرون، والكتل المخصصة من المجمع، فتُعاد كما هي. وتنفصل الكتلة ذات الترويسة المنفصلة عن ترويستها أيضًا، وتُستعاد، استنادًا إلى العنوان الأساسي الأصلي وسعته، بوصفها مخزنًا مؤقتًا قابلًا للكتابة بلا ترويسة. وعند النجاح، إذا كان `len > 0`، تكون المنطقة الممتدة من `ptr` إلى نهاية الكتلة كلها قابلة للكتابة؛ وإذا كان `len == 0`، فتُسترد البادئة مباشرةً.

`IoBuf::into_raw` لـ `LocalBuf`: يرفع الحمولة المضمَّنة غير الفارغة إلى كتلة مشتركة أولاً؛ نقل الرمز لا يُبطل العنوان المسلَّم للنواة. المضمَّنة الفارغة تُعيد عنواناً معلقاً بطول صفري. الرمز `LocalRaw` يحمل القيمة الأصلية كاملةً، و `from_raw` يستعيدها مباشرةً。

`LocalBufMut` لا يوفّر مسارًا مضمّنًا، ولا يطبّق `Clone`: تخصّص `with_cap` عندما `cap > 0` كتلة خام بلا ترويسة حجمها `cap` بايت بالضبط مباشرةً، دون إضافة أي ترويسة، ولذلك يصيب طلب 4 KiB فئة الحجم 4 KiB في المخصّص بدقة؛ وعندما `cap == 0` لا تخصّص شيئًا مثل `new`. وعند إتلاف قيمة مملوكة انفراديًا، تُحرَّر الكتلة الخام مباشرةً.

- `len` / `cap` / `is_empty` / `remaining_mut`: الطول المرئي، السعة، التحقق من الفراغ، والمتبقي القابل للكتابة。
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: قراءة وكتابة البايتات المرئية وتعديل الطول؛ `set_len` غير آمن。
- `clear`: تخفي جميع البايتات، وعندما تكون مملوكة لمالك وحيد تُعيد احتساب البادئة التي أصبحت خالية في بداية الكتلة ضمن السعة؛ أما الكتلة ذات الترويسة المنفصلة فتنفصل عن ترويستها أيضًا وتعود إلى حالة بلا ترويسة.
- `reserve`: لا تخصّص شيئًا إذا كانت السعة المتبقية كافية؛ وإذا كانت مملوكة لمالك وحيد وكانت الكتلة بأكملها تكفي، فتنقل البادئة إلى بداية الكتلة وتسترد البادئة؛ وإلا فتخصّص كتلة خام جديدة، وتجعل سعتها أكبر قيمة من بين `len + additional` و`GROW_MIN` (64) وضعف السعة القديمة، ثم تنسخ البادئة.
- `put_slice` / `put_u8`: تضمن المساحة أولاً ثم تُضيف。
- `split_to_frozen` / `freeze`: تُجمّدان أول `at` بايت أو المقطع بأكمله في `LocalBuf` للقراءة فقط، بحيث تتشاركان مع القيمة المتغيرة الكتلة نفسها دون تداخل النطاقين؛ وعند مشاركة كتلة بلا ترويسة لأول مرة، تُضاف إليها ترويسة منفصلة، أما `freeze` فتنسخ الحمولة التي لا تتجاوز `INLINE_CAP` داخل القيمة بدلًا من ذلك وتحرّر الكتلة الخام.

`LocalMutRaw` هو الرمز المسلَّم للنواة؛ `into_raw` لـ `LocalBufMut` يُسلّم البادئة المرئية، و `into_raw_mut` يُسلّم السعة الكاملة。

### حوض كتل الصفحات

`SizeClass` خمس فئات حجم كتل، و `CLASS_CNT` يساوي 5。

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` هي 1 و 2 و 4 و 16 و 64 ك.ب. على التوالي。
- `block_per_arena`: الفئات الثلاث الأولى لكل منطقة صفحات 64 كتلة، `K16` لها 32 كتلة، و `K64` لها 16 كتلة。
- `arena_byte_len`: حجم الكتلة × عدد الكتل، دائماً مضاعف صحيح من 4 ك.ب.
- `for_size`: أصغر فئة تستوعب الحجم المعطى؛ يعيد `None` للصفر أو ما يتجاوز 64 ك.ب.

`PoolCfg` يصف استراتيجية الاسترجاع؛ `new` افتراضياً لا يحتفظ بمناطق الصفحات، ولا يسترجع إلا بعد ضربتين خاليتين متتاليتين。

- `with_min_keep_arena` / `min_keep_arena`: الحدّ الأدنى لعدد مناطق الصفحات المُحتفاة بها لكل فئة عند الخمول。
- `with_idle_tick_min` / `idle_tick_min`: عدد الضربات الخالية المتتالية قبل السماح بالاسترجاع。

يحتفظ `BufPool` داخل النواة الواحدة بخمس فئات من مناطق كتل الصفحات، وتُربط كل منطقة مباشرةً بالنواة، وتُحزَم حالات الكتل في خرائط بتية من النوع `u64`: تُضمَّن بتات الإتاحة لأول 64 منطقة من مناطق كتل الصفحات في الحاوية، بينما توضع بتات المناطق الإضافية في خريطة بتية تكميلية. وتتبع عمليتا التخصيص والإرجاع مسارات ساخنة مضمّنة؛ وعند الإرجاع، لا يُكتب بت الإتاحة إلا إذا انتقلت منطقة كتل الصفحات من الامتلاء التام إلى احتواء كتلة حرة، ولا تُلمَس الخريطة البتية في بقية الحالات. توضع حالة الحاوية في `UnsafeCell`، ولا تحصل كل عملية على استعارة حصرية إلا مرة واحدة داخل الاستدعاء نفسه وتنهيها فورًا، وبذلك لا تنشأ تعارضات في الاستعارة، ولا تُتكبَّد كلفة فحوص `RefCell` أثناء التشغيل؛ ويوضع `handle_cnt` في أول حقول البنية، ويتشارك أول سطر لذاكرة التخزين المؤقت مع عدّاد `Rc` والحقول الساخنة للحاوية الأولى، ويقرأه مسار الإرجاع أولًا، ثم يقرر ما إذا كان سيلمس حالة الفراغ.

- `new` / `with_cfg` / `cfg`: إنشاء الحوض وقراءة أو ضبط الاستراتيجية。
- `alloc` / `alloc_for`: استدانة كتلة من الفئة المحددة أو أصغر فئة تستوعب الحجم؛ الثاني يعيد `None` للصفر أو الأحجام الضخمة。
- `trim_idle_rss`: يقبل قراءة نانو ثانية أحادية الاتجاه، يُقدّر الحدّ الأعلى بمتوسط متحرك أُسّي مرجَّح بأعداد صحيحة، يفكّ إسناد مناطق الصفحات الخاملة أو يتخلّص من الصفحات المقيَمة في مكانها، ويعيد عدد المسترجع。
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: الكتل النشطة، مناطق الصفحات المُسندة، وعدد البايتات المُسندة。
- النسخة تُزيد عدّاد المقبض فقط؛ عند تحرير آخر مقبض، مناطق الصفحات الخالية تماماً تُفكّ إسنادها فوراً، والمُتعبة تُحرَّر ذاتياً عند إرجاع آخر كتلة。
- يتحقق `ReclaimHook`؛ `on_reclaim` يحوّل إلى `trim_idle_rss`。

`PooledBuf` كتلة قابلة للكتابة مُستدانة؛ التحرير أو التجميد أو تحرير الرمز يُرجع الكتلة إلى منطقة الصفحات。

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: الطول المرئي، حجم الكتلة، الفئة، وتعديل الطول。
- `as_slice` / `as_mut_slice` / `set_len`: البايتات المرئية وتعديل الطول غير الآمن。
- `freeze`: يجمّد البايتات المرئية في `LocalBuf`، يستبدل الرأس برأس كتلة مع استدعاء تحرير مخصص؛ حتى لو أُحرّر جميع مقابض الحوض، تحرير آخر عرض يُرجع الكتلة إلى منطقة الصفحات الصحيحة، والقيمة الفارغة تُرجع مباشرةً。
- يتحقق `IoBuf` و `IoBufMut` و `SetLen`؛ الرمز `PooledRaw` يحمل الكتلة كاملةً。

### المُجمِّعات

`ReadRentExt` و `WriteRentExt` و `ReadAtRentExt` و `WriteAtRentExt` تُنفَّذ تلقائياً لكل تدفقاتها المقابلة، تعيد `impl Future` أصلياً دون تَصَفُّير。

- `read_exact`: تملأ النطاق `0..buf_cap()` بالكامل؛ وفي الجولة الأولى تسلّم المخزن المؤقت إلى الدفق مباشرةً دون تغليفه بـ`Slice`، وتعود فور امتلائه، ولا تدخل حلقة المتابعة إلا عند حدوث قراءة جزئية أو `Interrupted`؛ وتنجح مباشرةً إذا كانت السعة صفرًا، وترفض قبل التسليم ما يتجاوز `u32::MAX`؛ وإذا انتهى المصدر قبل الأوان أبلغت عن `UnexpectedEof`، وإذا قلّص الدفق المخزن المؤقت أبلغت عن `InvalidData`.
- `write_all`: تكتب البادئة المهيأة بأكملها؛ وفي الجولة الأولى تسلّم المخزن المؤقت مباشرةً أيضًا، وتعود إذا كُتب دفعةً واحدة؛ وإذا لم يقبل المستلِم أي بايت، أبلغت عن `WriteZero`.
- `write_vec_all`: يكتب المتجه كاملاً حسب `total_len`؛ بعد كتابة جزئية، مؤشر داخلي يُخفي البايتات المقبولة، والفترة التالية تستمر من الموقع الصحيح。
- `read_exact_at`: بـ `&self`، قراءة موضعية متسلسلة من `off`؛ الإزاحة تتقدّم مع التقدم؛ جمع الإزاحات المتجاوز لـ `u64` يُبلّغ `BufError::OffsetOverflow`。
- `write_all_at`: بـ `&mut self`، كتابة موضعية حصرية لتجنّب تداخل كتابات على نفس المقبض。

عند خطأ في أيّ طريقة، تُرجع الذاكرة مع الخطأ。

### نسخ مُدار

`copy_managed` و `copy_managed_pooled` تكتب كل نافذة مُستدانة من القارئ المُدار إلى طرف الكتابة؛ النافذة تُنسخ أولاً في عتَبة مؤقتة، ثم `consume` يُقيّدها، ثم تُقدَّم الكتابة — فلا تستعرّ الكتابة المخزن الدائري للقارئ。

- `copy_managed`: تخصّص في الجولة الأولى مخزنًا مؤقتًا للتخزين الوسيط من النوع `LocalBufMut` بلا ترويسة وبسعة ثابتة قدرها 64 KB، ثم تنفّذ في كل جولة لاحقة `clear` ثم `put_slice`.
- `copy_managed_pooled`: الفترة الأولى تأخذ أصغر كتلة تستوعب حجم النافذة من الحوض؛ عند تضخم النافذة تصعد حتى `K64`، تجاوز كل الفئات يُبلّغ `InvalidInput`؛ كتلة العتبة من الحوض وتُرجع مباشرةً عند الفشل أو الإلغاء。
- كلاهما يعيد إجمالي البايتات المقبولة في طرف الكتابة؛ تجاوز العدّ لـ `u64` يُبلّغ `InvalidData`。

الفرق بينهما فقط في مصدر العتبة: الأول يبني كتلة تخصيمية ذاتية، والثاني يعيد استخدام كتل الحوض。

### مقابض بايتات اختيارية

عند تمكين الاعتماد الاختياري `bytes`، `ByteBuf` يغلّف `Bytes` غير القابل للتغيير، و `ByteBufMut` يغلّف `BytesMut`؛ كلاهما `#[repr(transparent)]`。

- `ByteBuf`: `new`، `into_inner`، `as_inner`، وتحويل ثنائي الاتجاه مع `Bytes`؛ يحقق `IoBuf`، والرمز هو `Bytes` نفسه。
- `ByteBufMut`: `new`، `with_cap`، `into_inner`، `as_inner`، `as_inner_mut`، `freeze`؛ يحقق `IoBuf` و `IoBufMut` و `SetLen`، والعنوان القابل للكتابة يغطي السعة الكاملة。

### الأخطاء

`BufError` له ثلاث تنويعات: `CapOverflow { cap }` و `SliceOutOfBound { start, end, limit }` و `OffsetOverflow { off, delta }`؛ عند التحويل إلى `io::Error` تُخطّ جميعها إلى `InvalidInput`。
