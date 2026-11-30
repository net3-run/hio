[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

שכבת היסוד של המטמון בזמן ההרצה של hio, המספקת ללולאת האירועים החד־ליבית: אחסון מיושר, תצוגות צפופות, בעלות מקומית לא־אטומית, בריכות בלוקי־דף מיושרים, וקומבינטורי קריאה־כתיבה ללא אריזה.

קריאות קריאה־כתיבה מסוג השלמה: בזמן שהגרעין מחזיק את המטמון, צד המשתמש אינו רשום להשאיר מצביין ייחודי, ובחזרה המטמון חייב להימסר במצבו המקורי. `hio_buf` מקבע את האילוצים האלה כסוגים: הכתובת יציבה במשך מחזור החיים, הבעלות מוסרת כולה ונבנית מחדש, וכשל או ביטול אינם דולפים הקצאות.

## מאפיינים מרכזיים

- העברה ללא אלביות: הטוקן מחזיק את הבעלות המלאה, ואין רפרנציות תלואות בזמן שימוש הגרעין.
- יציבות כתובות: תכולה מוטמעת מועלה לבלוק משותף לפני המסירה לגרעין, והסרת הטוקן אינה מבטלת את המצביין.
- תצוגה צפופה: הסטות נשמרות ב־`u32`, ופירוק חוזר אינו מבצע הקצאה נוספת.
- מונה לא־אטומי: בליבה בודדת, מספר הבעלים נשמר במספר שלם רגיל, לחיסכון בפקודות אטומיות.
- הקצאה מהבריכה ללא העתקה: הקפאה מעבירה בעלות בלבד, והבלוק מוחזר עם שחרור התצוגה האחרונה.
- אסיפה של דפים פנויים: ההחלטה בין ביטול מיפוי לשטף דפים מתמידים נעשית בהתאם לרמת־שיא פעילה.
- כשל אינו מאבד מטמון: הקומבינטור מחזיר את השגיאה יחד עם המטמון.
- תלות `bytes` אופציונלית: מספקת עטיפות ל־`Bytes` ול־`BytesMut`.

## פריסת הקבצים

- `src/lib.rs`: ייצוא מודולים; כל הסוגים הציבוריים נייבאים משורש ה־crate.
- `src/error.rs`: `BufError` והמרה ל־`io::Error`.
- `src/sys.rs`: קריאות מערכת פרטיות; רמזים לדפים גדולים, מיפוי ושחרור בלוקי־דף, ושטפת דפים מתמידים.
- `src/raw.rs`: `IoPair`, וכן `ByteBuf` ו־`ByteBufMut` במסגרת תלות `bytes` אופציונלית.
- `src/aligned.rs`: `ALIGN_4K` ו־`AlignedBuf`.
- `src/slice.rs`: `Slice` ותכונות הרחבת פירוק משני צידי קריאה וכתיבה — `IoBufExt` ו־`IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` והטוקנים `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ו־`CLASS_CNT`.
- `src/comb.rs`: ארבע תכונות קומבינטור, וכן `copy_managed` ו־`copy_managed_pooled`.
- `examples/buf_basic.rs`: הדגמה מלאה בר־ריצה.

## שימוש וממשות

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

להדגמה מלאה בר־ריצה ראו [examples/buf_basic.rs](../../examples/buf_basic.rs).

## ממשות

### אחסון מיושר

הכתובת הראשונה של `AlignedBuf` מיושרת לפי `ALIGN_4K` (4096 בתים); המבנה תופס 24 בתים ומשמש קריאה וקטיבה ישירות; הוא שולט בבלוק ההקצאה כולו, ניתן לעברת בין תהליים, אך אינו שותף בתים לכתיבה.

- `try_with_cap` / `with_cap`: הקצאת `cap` בתים באורך נראה אפס; כשהמבנה אינו יכול להציג את הערך — הראשון משיב `BufError::CapOverflow`, והשני גורם לפאניקה.
- `with_zeroed`: הקצאת `cap` בתים עם איפוס, האורך הנראה שווה לנפח.
- `from_slice`: הקצאה והעתקת `src`, האורך הנראה שווה לאורך הפרוסה.
- `cap` / `len` / `is_empty`: נפח, אורך נראה ובדיקת ריק.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: כתובת הבית הראשון והמקדים הנראה.
- `clear` / `truncate` / `set_len`: הסתרת כל הבתים, קיצוץ, התאמת אורך נראה; `set_len` היא `unsafe`, וכשמעבר לנפח — קיצוץ לנפח.
- `hint_hugepage`: בקשה מהגרעין לתמוך בהקצאה בדפים גדולים; `false` פירושו תמיכה חסרה, סירוב או אין בתים להצגה.

ערך ריק משתמש במצביין תלוי עם כתובת `ALIGN_4K`; פרוסה באורך אפס עדיין חוקית; `Deref`, `AsRef` ו־`AsMut` מצביעים למקדים הנראה. טוקן `IoBuf` הוא כתובת, נפח ואורך; `IoBufMut` מוסר נוסף את כל הנפח לגרעין.

### תצוגה צפופה

`Slice<B>` שומר את `start..end` מעל המטמון הבסיסי; שתי הסטות נדחסות ל־`u32`, `Slice<Vec<u8>>` תופס בדיוק 32 בתים, ופירוק חוזר אינו מבצע הקצאה.

- `Slice::new` / `new_mut`: בדיקת טווח לפי מקדים מאופס ולפי נפח כתיבה בהתאמה; חריגה מחזירה `BufError::SliceOutOfBound`, והסטת סוף שלא נכנסת ל־`u32` מחזירה `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: החזרה או שאלת הבעלים; שניים האחרונים יוצאים מחוץ לתצוגה.
- `start` / `end` / `range`: הסטות מוחלטות של התצוגה בתוך המטמון הבסיסי.
- `sub_slice` / `sub_slice_mut` / `flatten`: המשך פירוק, או מיזוג שתי תצוגות לשכבה אחת.
- `IoBufExt::try_slice` / `slice`: חיתוך תצוגה לכל מטמון קריאה־בלבד; `slice` גורם לפאניקה בחריגה.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: חיתוך תצוגה לכתיבה לכל מטמון כתיבה.

`Slice` ממישא `IoBuf`, `IoBufMut` ו־`SetLen`: בפירוק, הכתובת הבסיסית מקדימה לנקודת ההתחלה הנראית; הטוקן מחזיק את כל ההקצאה; באיפוס — בנייה מחדש של אותה תצוגה לפי הטוקן.

### וקטור דו־סגמנטי

`IoPair<A, B>` הוא צמוד של שני מטמונים, השדות פומביים, והגשה נעשית בחייל קריאה אחד.

- `new` / `into_inner`: עטיפה והחזרה של שני הבעלים.
- `IoVecBuf`: `vec_len` תמיד 2, `total_len` הוא סכום שתי האורכים המאופסים, ו־`into_raw_vec` כותב לכל היותר שני פריטים.
- `IoVecBufMut`: `total_cap` הוא סכום שני הנפחים, `into_raw_mut_vec` כותב לכל היותר שני פריטים לכתיבה, ו־`set_vec_len` ממלא תחילה את הסגמנט הראשון ואז מקצה את השני.

לאחר פירוק המטמון הראשון, השומר מחזיק את הטוקן; אם הפירוק השני גורם לפאניקה, השומר משחזר את הראשון — ללא דליפה וללא שחרור כפול.

### בעלות מקומית

`LocalBuf` ו־`LocalBufMut` שייכים לליבה בודדת בלבד; מספר הפניות שמור ב־`Cell<u32>`, והסוג מסומן כלא־`Send` ולא־`Sync`.

ל־`LocalBuf` יש שלושה מצבי אחסון: פלוד של עד 23 בתים (`INLINE_CAP`) מאוחסן בתוך הערך; פלוד סטטי מתבסס על `&'static [u8]`; פלודים גדולים יותר מוכנסים לבלוקים משותפים. לבלוקים משותפים יש שני סוגי כותרת: בלוק רגיל שם 16 בתים של `RcShared` לצד הפלוד באותה הזיכרון המשוגר, וכותרת מנותקת `DetachedShared` משויגת בנפרד ומצביעה על בלוק חיבתי בגודל מדויק. רק `LocalBuf` מממש `Clone`: פלוד מוטמע מועתק בית־בית, פלוד סטטי משותף, ובבלוקים משותפים נדביל מונה ההצגה.

- `new` / `from_static`: ערך ריק אינו מבצע הקצאה, ותכולה סטטית אינה נעשתה.
- `copy_from_slice`: העתקת הפלוד לערך מוטמע או לבלוק משותף רגיל.
- `from_vec`: פלודים עד `INLINE_CAP` מועתקים במוטמעת; פלודים גדולים יותר נוטלים ישירות את הזיכרון החיבתי של ה־`Vec` בלי העתקה ובלי שינוי גודל; וקטור ריק נטפל כהעתקה רגילה ונמחק.
- `len` / `is_empty` / `as_slice`: בתים נראים.
- `slice`: תכולה מוטמעת נעשתה לערך מוטמע חדש; תכולה סטטית ובלוק משותף נשתפים ללא העתקה; בבלוק משותף — קודם העלאה ב־1 ואז הזזת המצביין קדימה.
- `split_to` / `split_off`: פיצול הבתים הנראים לשניים בנקודה הנתונה; בבלוק משותף — רק חיזוק פנייה והזזת מצביין, ובתכולה מוטמעת — העתקה במיקום.
- `try_into_mut`: מצליחה רק כאשר הפלוד הוא בלוק משותף רגיל או בלוק כותרת מנותקת וגם `ref_cnt == 1`; פלוד מוטמע, סטטי, בעל בעלים נוספים, ובלוקים מאגור – חוזרים ללא שינוי. בלוק כותרת מנותקת נותק גם כותרתו וחוזר לבלוק חיבתי כתיבה ללא כותרת, בהתבסס על הכתובת הבסיסית והקיבולת המקוריות. בהצלחה: `len > 0` – ניתן לכתיבה מ־`ptr` ועד סוף הבלוק; `len == 0` – הקידומת מתפנה מיד.

`IoBuf::into_raw` של `LocalBuf` מעלה תכולה מוטמעת לא־ריקה לבלוק משותף; הסרת הטוקן אינה מבטלת את הכתובת שניתנה לגרעין; מוטמעת ריקה מחזירה כתובת תלוי באורך אפס. הטוקן `LocalRaw` מחזיק את הערך המקורי כולו, ו־`from_raw` שוחזר ישירות.

ל־`LocalBufMut` אין מסלול מוטמע, והוא אינו מממש `Clone`: `with_cap` כאשר `cap > 0` משאיגה יחידה חיבתית ללא כותרת בגודל `cap` בתים בדיוק, בלי שום כותרת, כך שדרישת 4 KiB נופלת בדיוק למעמד 4 KiB במשאיג; `cap == 0` אינו משאיג כמו `new`. משמיד יחידה משחררת את הבלוק החיבתי ישירות.

- `len` / `cap` / `is_empty` / `remaining_mut`: אורך נראה, נפח, בדיקת ריק וכמות כתיבה פנויה.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: קריאה וכתיבה של בתים נראים והתאמת אורך; `set_len` היא `unsafe`.
- `clear`: מסווה את כל הבתים, וכאשר הוא הבעלים היחיד – מוסיפה חזרה לקיבולת את הקידומת הפנויה בראש הבלוק; בלוק כותרת מנותקת נותק גם כותרתו ומתחזר למצב ללא כותרת.
- `reserve`: אם הקיבולת הזמינה מספיקה – אין שינוי גודל; אם הוא הבעלים היחיד והבלוק כולו מספיק – הקידומת מועברת חזרה לראש הבלוק ומתפנה; אחרת משויג בלוק חיבתי חדש, הקיבולת היא המקסימום מתוך `len + additional`, `GROW_MIN` (64) ופי שניים מהקיבולת הישנה, ואז הקידומת מועתקת.
- `put_slice` / `put_u8`: קודם ודאות במקום ואז הצמדה.
- `split_to_frozen` / `freeze`: מקפיאה את `at` הבתים הראשונים או את כל הטווח ל־`LocalBuf` ר־קריאה בלבד, שותף את אותו הבלוק עם הערך המשתנה והטווחים אינם חופפים; בלוק ללא כותרת מקבל כותרת מנותקת בפעם הראשונה שהוא משותף; `freeze` לפלודים עד `INLINE_CAP` מעביר להעתקה מוטמעת ומשחררת את הבלוק החיבתי.

`LocalMutRaw` הוא הטוקן המומסר לגרעין; `into_raw` של `LocalBufMut` מוסר את המקדים הנראה, ו־`into_raw_mut` מוסר את כל הנפח.

### בריכת בלוקי־דף

`SizeClass` הוא חמש מדרגות גודל בלוקים, `CLASS_CNT` שווה ל־5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` הוא 1, 2, 4, 16 ו־64 KB בהתאמה.
- `block_per_arena`: בשלוש המדרגות הראשונות — 64 בלוקים לכל ארנה; `K16` — 32; `K64` — 16.
- `arena_byte_len`: גודל בלוק כפול מספר בלוקים, תמיד multiple שלם של 4KB.
- `for_size`: המדרגה הקטנה ביותר המכילה את הגודל הנתון; אפס או מעל 64 KB מחזירים `None`.

`PoolCfg` מתאר את אסטרטגיית האסיפה; `new` כברירת מחדל אינו שומר ארנות, ואסיפה מתבצעת רק לאחר שתי פעימות בטל רצופות.

- `with_min_keep_arena` / `min_keep_arena`: מספר הארנות שיש לשמור לכל הפחות בכל מדרגה בפעימות בטל.
- `with_idle_tick_min` / `idle_tick_min`: כמה פעימות בטל רצופות דרושות לפני שאסיפה מותרת.

`BufPool` מחזיקה בליבה יחידה חמישה אזורי פג'ים, כל אזור ממופה ישירות מהליבה, ומצב הבלוקים ארוז ב־bitmap של `u64`: ב־64 אזורי הפג'ים הראשונים בתי הזמינות מוטמעים בדלי, והיתר בbitmap משלימה. שיגור והחזרה הם מסלולים חמים מוטמעים; בהחזרה רק כאשר אזור הפג'ים עובר מהיותו מלא ל־היהיו בו בלוקים פנויים נכתבת תא הזמינות, וכל השאר – אין נגיעה לbitmap. מצב הדלי מוחזק ב־`UnsafeCell`, כל פעולה לוקחת השאלה בלעדית פעם אחת באותה הקריאה ומסיימת מיד – אין סתירות השאלה ולא תשלום על בדיקות ריצה של `RefCell`; `handle_cnt` ממוקם כשדה הראשון במבנה, שותף את שורת הקאש הראשונה עם מונה ה־`Rc` ועם השדות החמים של הדלי הראשון, ומסלול ההחזרה קורא אותו תחילה ומכריע האם לגעת במצב הפנוי.

- `new` / `with_cfg` / `cfg`: יצירת בריכה וקריאה או הגדרת אסטרטגיה.
- `alloc` / `alloc_for`: מסירת בלוק במדרגה שמוגדרת או במדרגה הקטנה ביותר המכילה את הגודל; השני מחזיר `None` לאפס ולגודלים מעל־התפוסה.
- `trim_idle_rss`: מקבל קריאת ננו־שניות מונוטוניתית, מעריך את רמת־השיא בממוצע נייד משוקלל־אקספוננציאלי שלם, מבטל מיפוי של ארנות בטליות או שורף דפים מתמידים במיקום, ומחזיר את מספר הדפים שנאספו.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: בלוקים פעילים, ארנות ממופות ומספר בתים ממופים.
- העתקה (קלון) מגדילה רק את ספירת המבוארים; כשהמבואר האחרון משוחרר — ארנה בטלית לחלוטין נפתקת מיד, וארנה תפוסה משוחררת כשהבלוק האחרון חוזר.
- ממישא `ReclaimHook`; `on_reclaim` מעביר ל־`trim_idle_rss`.

`PooledBuf` הוא בלוק לכתיבה שהוסר מהבריכה; שחרור, הקפאה או שחרור הטוקן — כולם מחזירים את הבלוק לארנה.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: אורך נראה, גודל בלוק, מדרגה והתאמת אורך.
- `as_slice` / `as_mut_slice` / `set_len`: בתים נראים והתאמת אורך `unsafe`.
- `freeze`: קיפאון הבתים הנראים ל־`LocalBuf`; הכותרת מוחלפת בבלוק־כותרת עם קול־חזרת שחרור מותאם; אף־על־אם כל המבוארים של הבריכה שוחררו, שחרור התצוגה האחרונה עדיין מחזיר את הבלוק לארנה הנכונה; ערך ריק מוחזר מיד.
- ממישא `IoBuf`, `IoBufMut` ו־`SetLen`; הטוקן `PooledRaw` מחזיק את כל הבלוק.

### קומבינטורים

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ו־`WriteAtRentExt` מומשים אוטומטית לכל זרימה מתאימה, וחוזרים `impl Future` טבעי — ללא אריזה.

- `read_exact`: ממלא את `0..buf_cap()`; במעבר הראשון הבלוק נמסר ישירות לזרם בלי עטיפה ב־`Slice`, כשנמלא – חזרה, רק קריאה חלקית או `Interrupted` מובילים ללולאת המשך; קיבולת אפס מצליחה מיד, מעבר ל־`u32::MAX` נדחה לפני המסירה; סיום מוקדם של המקור מדווח `UnexpectedEof`, וזרם שמצטמצם עם הבלוק מדווח `InvalidData`.
- `write_all`: כותבת את כל הקידומת המיוזגת; במעבר הראשון גם כאן הבלוק נמסר ישירות, כתיבה בודדת – חזרה; מקבל שלא קולט שום בת מדווח `WriteZero`.
- `write_vec_all`: כותב את כל הווקטור לפי `total_len`; לאחר כתיבה חלקית, הסמן הפנימי מסתיר את הבתים שהתקבלו, והסבב הבא ממשיך מהמיקום הנכון.
- `read_exact_at`: קריאת מיקום רציפה מ־`off` עם `&self`; ההסט נע קדימה עם ההתקדמות; אם סיכום הסטות חורג מ־`u64` — `BufError::OffsetOverflow`.
- `write_all_at`: כתיבת מיקום בלעדית עם `&mut self`, למניעת כתיבות מתחלפות באותו מבואר.

בכל שיטה, בשגיאה — המטמון מוחזר יחד עם השגיאה.

### העתקה מנוהלת

`copy_managed` ו־`copy_managed_pooled` כותבים את החלון שמסור על־ידי הקורא המנוהל לתור הכתיבה; החלון נעשה תחילה למזנון, אחר כך `consume` משחרר אותו, ואז נשלח לכתיבה — כך שהכתיבה אינה משתמשת במטמון המעגלי של הקורא.

- `copy_managed`: במעגל הראשון משויג `LocalBufMut` ללא כותרת בגודל קבוע של 64 KB כזיכרון ביניים, ומאז בכל מעגל `clear` ואז `put_slice`.
- `copy_managed_pooled`: בסבב הראשון לוקח מהבריכה את הבלוק הקטן ביותר המכיל את גודל החלון; כשהחלון גדל — עד `K64`; מעל כל המדרגות — `InvalidInput`; המזנון מגיע מהבריכה, וכשל או ביטול — החזרה מיד.
- שניהם מחזירים את סך הבתים שהתקבלו בצד הכתיבה; מנייה מעל `u64` — `InvalidData`.

ההבדל ביניהם הוא רק במקור המזנון: הראשון מקצה בלוק גישה עצמאי, השני משתמש בבלוק מהבריכה.

### מטמון בתים אופציונלי

עם השגת התלות האופציונלית `bytes`, `ByteBuf` מעטף `Bytes` לא־משתנה, ו־`ByteBufMut` מעטף `BytesMut`; שניהם `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, והמרה דו־כיונית עם `Bytes`; ממישא `IoBuf`, והטוקן הוא `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; ממישא `IoBuf`, `IoBufMut` ו־`SetLen`, והכתובות לכתיבה מכסות את כל הנפח.

### שגיאות

ל־`BufError` שלושה וריאנטים: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ו־`OffsetOverflow { off, delta }`; בהמרה ל־`io::Error` כולם ממופים ל־`InvalidInput`.
