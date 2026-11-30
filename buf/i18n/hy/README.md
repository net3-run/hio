[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio-ի իրականացման բուֆերային հիմնական շերտը, որը մեկ միցման իրադարձական ցիկլին ապահովում է համաձայնեցված պահեստ, համեմատական տեսարան, ատոմային չհանգեցվող տեղական սեփականատեր, էջային համաձայնեցված էջային բլոկային բազար, և առանց արկղավորման կարդալ/գրել խառնարար։

Գործարկված կարդալ/գրել հրավիրումների դեպքում, մինչը միջուկը բուֆերը սեփականավորում է, օգտատիրոջ մակարդակում չի թույլատրվում միացված ցուցիչ թողնել. վերադարձից հետո բուֆերը պետք է փոփոխված չեղի հետ վերադարձվի։ `hio_buf`-ը այս սահմանափակումները ֆիքսացել է տիպերում. հասցեն կենսական ցիկլի ընթացքում կայուն է, սեփականությունը ամբողջովին հանձնվում է և վերստին ստեղծվում, ձախողման կամ չեղարկման դեպքում բաշխումը միացված չի թողնվում։

## Հիմնական հատկանիշներ

- Հանձնում առանց կեղծանունների. տոկենը ամբողջ բլոկի սեփականատերն է, միջուկի օգտագործման ընթացքում կախված հղում չկա։
- Հասցեի կայունություն. ներկառուցված բեռը միջուկին հանձնելուց առաջ բարձրացվում է հանրային բլոկում, տոկենի արտագրումը ցուցիչը չի անվավերացնում։
- Համեմատական տեսարան. Շեղումները պահվում են `u32`-ում, զուգազուգեցված հատումներն արդեն բաշխում չեն անում։
- Ատոմային չհանգեցված հաշվում. մեկ միցման ներսում սեփականատերերի քանակը սովորական ամբողջ թվով է պահվում, ատոմային հրամայիներ չեն օգտագործվում։
- Բազարի միջոցով զրոյական պատճենում. սառեցումը միայն սեփականությունն է փոխանցում, բլոկը վերադարձվում է վերջին տեսարանի ազատման պահին։
- Ազատ վերադարձ. Ակտիվ բարձր մակերեսի հիման վրա որոշվում է, թե արդյոք մափինգը պետք է ապակցվի, թե բնորոշ էջերը տեղում փոխարինվեն։
- Ձախողման դեպքում բուֆերը չի կորչում. խառնարարը սխալը և բուֆերը միասին է վերադարձնում։
- Ընտրովի `bytes`. Ապահովում է `Bytes` և `BytesMut` պատվերներ։

## Ֆայլերի դասավորություն

- `src/lib.rs`. Մոդուլների արտահանում, բոլոր հանրային տիպերը արտահանվում են crate-ի արմատից։
- `src/error.rs`. `BufError` և `io::Error`-ի փոխակերպում։
- `src/sys.rs`. Գաղտնի համակարգային հրավիրումներ, մեծ էջերի ցուցում, էջային բլոկների մափինգ և ազատում, բնորոշ էջերի փոխարինում։
- `src/raw.rs`. `IoPair`, ինչպես նաև ընտրովի `bytes` կախվածության դեպքում՝ `ByteBuf` և `ByteBufMut`։
- `src/aligned.rs`. `ALIGN_4K` և `AlignedBuf`։
- `src/slice.rs`. `Slice` և կարդալ/գրել երկու կողմերի հատումների ընդլայնված հատկանիշներ՝ `IoBufExt`, `IoBufMutExt`։
- `src/local.rs`. `LocalBuf`, `LocalBufMut` և տոկեններ՝ `LocalRaw`, `LocalMutRaw`։
- `src/pool.rs`. `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` և `CLASS_CNT`։
- `src/comb.rs`. Կազմակերպված չորս հատկանիշներ, ինչպես նաև `copy_managed` և `copy_managed_pooled`։
- `examples/buf_basic.rs`. Կատարելագույն գործադրվող ցուցադրություն։

## Օգտագործում և հարկադիր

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

Կատարելագույն գործադրվող ցուցադրությունը տես [examples/buf_basic.rs](../../examples/buf_basic.rs)։

## Հարկադիր

### Համաձայնեցված պահեստ

`AlignedBuf`-ի սկզբնական հասցեն համաձայնեցված է `ALIGN_4K`-ի հետ (4096 բայթ), կառուցվածքը զբաղեցնում է 24 բայթ, հասանելի է անմիջական կարդալ/գրել. այն միացված է ամբողջ բաշխմանը, կարող է տեղափոխվել միջուկների միջև, բայց գրելի բայթերը չի բաժնում։

- `try_with_cap` / `with_cap`. Բաշխում է `cap` բայթ, տեսանելի երկարությունը զրո է. թույլատրելի դասավորության դեպքում առաջինը վերադարձնում է `BufError::CapOverflow`, երկրորդը կատարյալ ձախողում է առաջացնում։
- `with_zeroed`. Բաշխում է `cap` բայթ և զրոյով սկսում, տեսանելի երկարությունը հավասար է լիցքին։
- `from_slice`. Բաշխում և պատճենում է `src`-ը, տեսանելի երկարությունը հավասար է հատվածի երկարությանը։
- `cap` / `len` / `is_empty`. Լիցք, տեսանելի երկարություն և դատարկության ստուգում։
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`. Առաջին բայթի հասցեն և տեսանելի նախածանց։
- `clear` / `truncate` / `set_len`. Բոլոր բայթերի քողման, կրճատում, տեսանելի երկարության ճոռացում. `set_len`-ը `unsafe` է, լիցքից ավելին դեպքում կրճատվում է լիցքին։
- `hint_hugepage`. Միջուկին հաշվի է առնում մեծ էջերով այս բաշխումը ապահովելը, `false`-ը նշանակում է անհասանելիություն, մերժում կամ հուշում չունեցող բայթերի բացակայություն։

Դատարկ արժեքը օգտագործում է `ALIGN_4K` հասցեով կախված ցուցիչ, զրո երկարությամբ հատվածը մնում է օրինական. `Deref`, `AsRef` և `AsMut` բոլորն էլ ցույց են տալիս տեսանելի նախածանցին։ `IoBuf` տոկենը հասցե, լիցք և երկարություն է, `IoBufMut`-ը ամբողջ լիցքը հանձնում է միջուկին։

### Համեմատական տեսարան

`Slice<B>` հիմնական բուֆերի վրա պահպանում է `start..end` երկու շեղումները սեղմված `u32`-ում, `Slice<Vec<u8>>` ճիշտ 32 բայթ է, կրկնվող հատումներն արդեն բաշխում չեն անում։

- `Slice::new` / `new_mut`. Նախապես նախատեսված նախածանցով և գրելի լիցքով սահմանների ստուգում. սահմաններից դուրս՝ `BufError::SliceOutOfBound`, վերջին շեղումը `u32`-ում չի մտնելու դեպքում՝ `CapOverflow`։
- `into_inner` / `as_inner` / `as_inner_mut`. Սեփականատիրոջ վերադարձ կամ բերում, վերջին երկուսը ընկճում են տեսարանը։
- `start` / `end` / `range`. Տեսարանի բացարձակ շեղումները հիմնական բուֆերում։
- `sub_slice` / `sub_slice_mut` / `flatten`. Կրկին հատում կամ երկու մակարդակի տեսարանների միավորում մեկ մակարդակի։
- `IoBufExt::try_slice` / `slice`. Յուրաքանչյուր միայն կարդալի բուֆերի համար հատում է տեսարան, `slice` սահմաններից դուրս դեպքում կատարյալ ձախողում է առաջացնում։
- `IoBufMutExt::try_slice_mut` / `slice_mut`. Յուրաքանչյուր գրելի բուֆերի համար հատում է գրելի տեսարան։

`Slice`-ը իրականացնում է `IoBuf`, `IoBufMut` և `SetLen`։ Արծարձման դեպքում հիմնական հասցեն տեղափոխվում է տեսանելի սկզբի, տոկենը պահպանում է ամբողջ բաշխումը, վերականգնման դեպքում նույն տեսարանը վերստին ստեղծվում է տոկենի հիման վրա։

### Երկսեգմենտային վեկտոր

`IoPair<A, B>` երկու բուֆերի երկտար է, դաշտերը հանրային են, մեկ հրավիրմամբ հնարավոր է խոնարհվել երկու հատված։

- `new` / `into_inner`. Պատվում և վերադարձնում է երկու սեփականատերեր։
- `IoVecBuf`. `vec_len`-ը միշտ 2 է, `total_len`-ը երկու նախապես նախատեսված երկարությունների գումարն է, `into_raw_vec`-ը ամենապատված գրում է երկու գրառում։
- `IoVecBufMut`. `total_cap`-ը երկու լիցքերի գումարն է, `into_raw_mut_vec`-ը ամենապատված գրում է երկու գրելի գրառում, `set_vec_len`-ը նախ լցնում է առաջին հատվածը, ապա բաշխում երկրորդը։

Առաջին բուֆերի արծարձումից հետո վահանը նախ պահպանում է տոկենը, երկրորդ արծարձման կատարյալ ձախողման դեպքում վահանը առաջինը վերականգնում է, ինչպես չի թողնում միացված, այնպես էլ չի կրկնապատկում ազատումը։

### Տեղական սեփականատեր

`LocalBuf` և `LocalBufMut` պատկանում են միայն մեկ միցման, հղումների հաշվումը պահվում է `Cell<u32>`-ում, տիպը նշված է, որ թե `Send` չէ, թե `Sync`։

`LocalBuf` ունի երեք պահուման եղանակ. 23 բայթից ոչ ավելի (`INLINE_CAP`) բեռը պահվում է արժեքի ներսում, անշարժ բեռը վարձում է `&'static [u8]`, իսկ ավելի մեծ բեռը թափվում է համատեղ բլոկում։ Համատեղ բլոկն ունի երկու տեսակի գլուխ. սովորական բլոկը 16 բայթանոց `RcShared`-ը և բեռը տեղավորում է նույն հատման մեջ, անջատված գլուխ `DetachedShared`-ը առանձին հատվում է և ցույց է տալիս ճշգրիտ չափի պարզ բլոկ։ Միայն `LocalBuf`-ն իրականացնում է `Clone`-ը. ներփակելի բեռը բայթ առ բայթ պատճենվում է, անշարժ բեռը բաժանվում է, համատեղ բլոկի հաշվիչը մեկ է ավելանում։

- `new` / `from_static`. Դատարկ արժեքը բաշխում չի անում, նշանակված բեռը չի պատճենվում։
- `copy_from_slice`՝ բեռը պատճենում է ներփակելի արժեք կամ սովորական համատեղ բլոկ։
- `from_vec`՝ `INLINE_CAP`-ից ոչ ավելի բեռը ներփակվում է պատճենման ճանապարհով, ավելի մեծ բեռը ուղղակի ստանում է `Vec`-ի հում հատումը՝ առանց պատճենման կամ վերահատման, դատարկ վեկտորը մշակվում է որպես սովորական պատճենում և ինքնուրույն ազատվում է։
- `len` / `is_empty` / `as_slice`. Տեսանելի բայթեր։
- `slice`. Ներկառուցված բեռը պատճենվում է նոր ներկառուցված արժեք. նշանակված և հանրային բլոկները զրոյական պատճենմամբ բաժնվում են, հանրային բլոկը նախ մեկով ավելանում է, ապա ցուցիչը տեղաշարժվում է։
- `split_to` / `split_off`. Թույլատրված դիրքում տեսանելի բայթերը բաժնվում են երկու մասի, հանրային բլոկը միայն հղումը մեկով ավելացնում և ցուցիչը տեղաշարժում է, ներկառուցված բեռը տեղում պատճենվում է։
- `try_into_mut`՝ հաջողվում է միայն այն դեպքում, երբ բեռը սովորական համատեղ բլոկ կամ անջատված գլխի բլոկ է և `ref_cnt == 1` է, ներփակելի, անշարժ, դեռ այլ տիրացուներ ունեցող և հավաքատեղ բլոկները վերադարձվում են անփոփոխ։ Անջատված գլխի բլոկը միաժամանակ անջատվում է գլխից և վերականգնվում է որպես գլխազուրկ գրելի բուֆեր՝ սկզբնական հիմնով և տրամաչափով։ Հաջողության դեպքում `len > 0`-ի ժամանակ `ptr`-ից բլոկի ծայրին գրելի է, `len == 0`-ի դեպքում առաջնային հատվածը ուղիղ ապահատվում է։

`LocalBuf`-ի `IoBuf::into_raw`-ը ցուցում ներկառուցված բեռը նախ բարձրացնում է հանրային բլոկ, տոկենի արտագրումը միջուկին հանձնված հասցեն չի անվավերացնում. դատարկ ներկառուցվածը վերադարձնում է զրո երկարությամբ կախված հասցե։ Տոկեն `LocalRaw`-ը ամբողջությամբ պահպանում է սկզբնական արժեքը, `from_raw`-ը անմիջապես վերադարձնում է։

`LocalBufMut`-ն ներփակելի ուղի չունի և `Clone`-ը չի իրականացնում. `with_cap`-ը `cap > 0` դեպքում ուղիղ հատում է ճշգրիտ `cap` բայթանոց գլխազուրկ պարզ բլոկ՝ առանց որևէ գլխի, այնպես որ 4 KiB պահանջը ճշգրիտ հարվածում է ալոկատորի 4 KiB չափային դասին, `cap == 0` դեպքում `new`-ի նման հատում չի կատարվում։ Եզակի ավարտումը ուղիղ ազատում է պարզ բլոկը։

- `len` / `cap` / `is_empty` / `remaining_mut`. Տեսանելի երկարություն, լիցք, դատարկության ստուգում և մնացյալ գրելի մաս։
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`. Տեսանելի բայթերի կարդալ/գրել և երկարության ճոռացում, `set_len`-ը `unsafe` է։
- `clear`՝ թաքնում է բոլոր բայթերը և, եթե այն միակ տիրացուն է, բլոկի սկզբում ազատված առաջնային հատվածը հաշվվում է վերադարձված տրամաչափի մեջ, անջատված գլխի բլոկը միաժամանակ անջատվում է գլխից և վերականգնվում է գլխազուրկ վիճակ։
- `reserve`՝ մնացորդային տրամաչափը բավարար է՝ հատում չի կատարվում, միակ տիրացու է և ամբողջ բլոկը բավարար է՝ առաջնային հատվածը տեղափոխվում է բլոկի սկզբին և ապահատվում, դեպույթ նոր պարզ բլոկ է հատվում, տրամաչափը վերցվում է `len + additional`-ի, `GROW_MIN`-ի (64) և հին տրամաչափի կրկնապատիկի առավելագույն արժեքով, առաջնային հատվածը պատճենվում է։
- `put_slice` / `put_u8`. Նախ տեղն է ապահովվում, ապա ավելացնում։
- `split_to_frozen` / `freeze`՝ առաջին `at` բայթերը կամ ամբողջ հատվածը սառեցվում են միայն կարդվող `LocalBuf` որպես, փոփոխելի արժեքի հետ միանշանակ բլոկ բաժանում՝ առանց հատվածների հանձնման, գլխազուրկ բլոկը առաջին բաժանման ժամանակ լցվում է անջատված գլխով, `freeze`-ը `INLINE_CAP`-ից ոչ ավելի բեռների համար փոխում է ներփակելի պատճենման և ազատում պարզ բլոկը։

`LocalMutRaw` միջուկին հանձնվող տոկեն է։ `LocalBufMut`-ի `into_raw`-ը հանձնում է տեսանելի նախածանցը, `into_raw_mut`-ը՝ ամբողջ լիցքը։

### Էջային բլոկային բազար

`SizeClass` հինգ մ

- `K1` / `K2` / `K4` / `K16` / `K64`. `block_size` համապատասխանաբար 1, 2, 4, 16 և 64 KB է։
- `block_per_arena`. Առաջին երեք դասի յուրաքանչյուր էջային բլոկային տիրույթում 64 բլոկ է, `K16`-ում՝ 32 բլոկ, `K64`-ում՝ 16 բլոկ։
- `arena_byte_len`. Բլոկի չափն արտաշարժվում է բլոկների քանակով, միշտ 4KB-ի բնորոշ բազմապատիկ է։
- `for_size`. Թույլատրված չափը տեղավորող նվազագույն դաս, զրո կամ 64 KB-ից ավելի դեպքում վերադարձնում է `None`։

`PoolCfg`-ը նկարագրում է վերադարձի ռազմավարությունը, `new`-ը լռելյայն էջային բլոկային տիրույթ չի պահում. վերադարձը տեղի է ունենում միայն երկու անընդհատ դատարկ կարգից հետո։

- `with_min_keep_arena` / `min_keep_arena`. Յուրաքանչյուր դասի դատարկության ժամանակ պահպանվող նվազագույն էջային բլոկային տիրույթների քանակը։
- `with_idle_tick_min` / `idle_tick_min`. Նախքան վերադարձ թույլատրել, ինչքան անընդհատ դատարկ կարգ պետք է անցնի։

`BufPool`-ը մեկ սալիկում պահում է հինգ մակարդակի էջային բլոկային շրջաններ, յուրաքանչյուրը ուղղակիորեն մապսավորվում է կերնելից, բլոկի վիճակը սեղմվում է `u64` բիտմաքսի մեջ. առաջին 64 էջային շրջանների ազատ բիտերը ներփակված են ամբյարի վրա, ավելին թափվում է լրացուցիչ բիտմաքսում։ Հատումը և վերադարձը ներփակելի տաք ճանապարհներ են, վերադարձի ժամանակ միայն այն էջային շրջանը, որը լիցից անցնում է ազատ բլոկ ունենալու վիճակ, է գրում ազատ բիտը, մնացած դեպքերում բիտմաքսին չի շոշափվում։ Ամբյարի վիճակը պահվում է `UnsafeCell`-ում, յուրաքանչյուր գործողությունը նույն կանչի ներսում մեկ անգամ է վերցնում բացառական օգտագործումը և անմիջապես ավարտում այն, թե՛ օգտագործման հակասություն չի առաջանում, թե՛ `RefCell`-ի աշխատանքային ստուգումը չի վճարվում, `handle_cnt`-ը տեղակայված է կառուցվածքի առաջին դաշինում և `Rc` հաշվիչի ու առաջին ամբյարի տաք դաշինների հետ բաժանում է առաջին կաշի տողը, վերադարձի ճանապարհը նախ կարդում է այն, ապա որոշում է, թե արդյոք ազատ վիճակին շոշափի։

- `new` / `with_cfg` / `cfg`. Բազարի ստեղծում և ռազմավարության կարդալ կամ կարգավորում։
- `alloc` / `alloc_for`. Թույլատրված դասի կամ չափը տեղավորող նվազագույն դասի բլոկի զուգավորում, երկրորդը զրո և չափազանց մեծ չափերի դեպքում վերադարձնում է `None`։
- `trim_idle_rss`. Ճանաչում է մեկնարկական նանոթվային ընթերցումներ, ամբողջական ցուցիչային կշիռավորված շարժվող միջինով գնահատում բարձր մակերեսը, ապամափում դատարկ էջային բլոկային տիրույթներ կամ տեղում փոխարինում բնորոշ էջերը, վերադարձնում է վերադարձված քանակը։
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`. Ակտիվ բլոկներ, մափված էջային բլոկային տիրույթներ և մափված բայթերի քանակը։
- Պատճենումը միայն մեկնարկի հաշվումը ավելացնում է. վերջին մեկնարկի ազատման դեպքում ամբողջությամբ դատարկ տիրույթն անմիջապես ապամափվում է, զբաղված տիրույթը թողնվում է վերջին բլոկի վերադարձի պահին ինքնաազատվելու։
- Իրականացնում է `ReclaimHook`, `on_reclaim`-ը առաքում է `trim_idle_rss`։

`PooledBuf` թույլատրված գրելի բլոկ է. արծարձումը, սառեցումը կամ տոկենի ազատումը բլոկը վերադարձնում է էջային բլոկային տիրույթ։

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`. Տեսանելի երկարություն, բլոկի չափ, դաս և երկարության ճոռացում։
- `as_slice` / `as_mut_slice` / `set_len`. Տեսանելի բայթեր և `unsafe` երկարության ճոռացում։
- `freeze`. Տեսանելի բայթերը սառեցվում են `LocalBuf` որպես, գլուխը փոխարինվում է անհատական ազատման հրավիրով բլոկի գլուխով. նույնիսկ բազարի բոլոր մեկնարկներն ազատված լինելու դեպքում վերջին տեսարանի արծարձման պահին բլոկը վերադարձվում է ճիշտ էջային բլոկային տիրույթ, դատարկ արժեքն անմիջապես վերադարձվում է։
- Իրականացնում է `IoBuf`, `IoBufMut` և `SetLen`. Տոկեն `PooledRaw`-ը պահում է ամբողջ բլոկը։

### Խառնարար

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` և `WriteAtRentExt` ավտոմատորեն իրականացվում են բոլոր համապատասխան հոսքերի համար, վերադարձնում են բնօրիգինալ `impl Future`, առանց արկղավորման։

- `read_exact`՝ լցնում է `0..buf_cap()`-ը, առաջին անցումը ուղիղ հանձնում է բուֆերը հոսքին՝ առանց `Slice` շրջափակման, լցված պահի դեպքում անմիջապես վերադարձում է, միայն մասնակի կարդաք կամ `Interrupted` դեպքում անցնում է շարունակման ցիկլ, զրոյական տրամաչափը ուղիղ հաջողություն է, `u32::MAX`-ից ավելին անցնելուց առաջ մերժվում է, աղբյուրը նախադեպքում ավարտվում է՝ հաշվում է `UnexpectedEof`, հոսքը բուֆերը փոքրացնում է՝ հաշվում է `InvalidData`։
- `write_all`՝ գրում է ամբողջական սկզբնավորված առաջնային հատվածը, առաջին անցումը նույնպես ուղիղ հանձնում է բուֆերը, մեկ անգամից գրված՝ վերադարձ, ընդունող կողմը մեկ բայթ չի ընդունում՝ հաշվում է `WriteZero`։
- `write_vec_all`. Ըստ `total_len`-ի գրում է ամբողջ վեկտորը, մասնակի գրելուց հետո ներքին cursor-ը քողում է ընդունված բայթերը, հաջորդ քայլում շարունակում է ճիշտ դիրքից։
- `read_exact_at`. `&self`-ով անընդհատ թույլատրված կարդալ `off` դիրքից, շեղումը ըստ առաջընթացի առաջ է տեղաշարժվում. շեղումների գումարը `u64`-ից անցնելիս հաղորդվում է `BufError::OffsetOverflow`։
- `write_all_at`. `&mut self`-ով միացված թույլատրված գրում, նույն մեկնարկի գրումների խառնման խուժաչափում։

Եթե որոնյան մեթոդ սխալի է ընկնում, բուֆերը սխալի հետ միասին վերադարձվում է։

### Կառավարվող պատճենում

`copy_managed` և `copy_managed_pooled` կառավարվող կարդողի յուրաքանչյուր անգամ թույլատրված window-ը գրում են գրիչ, window-ը նախ պատճենվում է անցույց, ապա `consume`-ով թոթուփվում, ապա խոնարհվում է գրումը, որպեսզի գրիչը չօգտագործի կարդողի թույլատրված բուֆերը։

- `copy_managed`՝ առաջին անցումը հատում է ֆիքսված 64 KB-անոց գլխազուրկ `LocalBufMut` միջանկյալ, դեպույթ յուրաքանչյուր անցում `clear`-ից հետո `put_slice` է կատարվում։
- `copy_managed_pooled`. Առաջին քայլում window-ի չափի համաձայն բազարից վերցվում է չափը տեղավորող նվազագույն բլոկը, window-ը մեծանալիս ամենաշատը բարձրանում է մինչև `K64`, բոլոր դասերից անցնելիս հաղորդվում է `InvalidInput`. Անցույց բլոկը բազարից է, ձախողման կամ չեղարկման դեպքում անմիջապես վերադարձվում է։
- Երկուսն էլ վերադարձնում են գրիչի ընդունած բայթերի ընդհանուր քանակը, հաշվումը `u64`-ից անցնելիս հաղորդվում է `InvalidData`։

Երկուսի տարբերությունը միայն անցույցի սկզբնակետում է. առաջինը սեփական հիշողության բլոկ է ստեղծում, երկրորդը վերօգտագործում է բազարի բլոկը։

### Ընտրովի բայթերի մեկնարկ

Ընտրովի `bytes` կախվածությունը փոխանցելիս `ByteBuf`-ը ծուղարում է անփոփոխ `Bytes`, `ByteBufMut`-ը՝ `BytesMut`, երկուսն էլ `#[repr(transparent)]` են։

- `ByteBuf`. `new`, `into_inner`, `as_inner`, ինչպես նաև `Bytes`-ի հետ երկկողմանի փոխակերպում. Իրականացնում է `IoBuf`, տոկենը ճիշտ `Bytes`-ն է։
- `ByteBufMut`. `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`. Իրականացնում է `IoBuf`, `IoBufMut` և `SetLen`, գրելի հասցենը ծածկում է ամբողջ լիցքը։

### Սխալներ

`BufError` ունի երեք վարիանտ՝ `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` և `OffsetOverflow { off, delta }`, `io::Error`-ի փոխակերպման դեպքում բոլորը միատեսակ քարտեզագրվում են `InvalidInput`։
