[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio runtime-ийн буферийн суурь давхарга; ган ядраар ажилдаг үйл явцын тойрогт хувьцаасан хадгалалт, нягт харагдах хэсэг, атом биш локаль эзэнлэл, хуудасны хуваасан блок пул, хайрцалалгүй унш-бичих композер нийлүүлнэ.

Гүйцэтгэлт унш-бичих дуудлага ядрал буферийг барьж байх үед хэрэглэгч төлөвт ганцаарчилсан зааварчлал үлдээхгүй; буцахад буферийг үндсэндээ буцааж өгнө. `hio_buf` эдгээр хязгаарлалтыг төрлөөр тогтоосон: хаяг амьдралын хугацаанд тогтвортой, эзэнлэлийг бүрэн гаргаж өгч дахин бүтээн, хохирох эсвэл цуцлахад хуваариулалт алдагддаггүй.

## Үндсэн онцлогууд

- Шилжүүлгэд нийлбэр үлдэхгүй: токен бүх блокын эзэнлэлийг барьдаг, ядрал ашиглах үед сул зааварчлал байхгүй.
- Хаяг тогтвортой: дотоод бие ядралд өгөхөөс өмнө хуваах давхаргад дээшлэгдэнэ, токен шилжүүлэхэд зааварчлал хүчингүй болохгүй.
- Нягт харагдах хэсэг: зурвасыг `u32`-ээр хадгална, давтагдсан хуваарилахад нэмэлт хуваариулалт хийхгүй.
- Атом биш тоолох: ган ядраар дэлхийн тоогоор эзэнлэлийн тоог хадгална, атом зааварчлал хэрэглэхгүй.
- Пулын хайрцалалгүй нууцаар: саатгал зөвхөн эзэнлэлийг шилжүүлнэ, блок сүүлийн харагдах хэсэг чөлөөлөгдөхөд буцаж өгнө.
- Чөлөө татах: идэвхтэй өндөр түвшинд ялгахад зураглалыг хасах эсвэл тогтмол хуудсыг гүйцэтгэл дээр нь хаяхыг шийднэ.
- Хохироход буферийг алдагддаггүй: композер алдаа болон буферыг хамтдаа буцааж өгнө.
- Сонгосон `bytes`: `Bytes` ба `BytesMut`-ийн багана нийлүүлнэ.

## Файлын байрлал

- `src/lib.rs`: модулийн гаралт, бүх нийтлэг төрлүүд crate-ийн үндсээс импортлогддог.
- `src/error.rs`: `BufError` ба `io::Error` рүү хөрвүүлэлт.
- `src/sys.rs`: нууц системийн дуудлага, том хуудасны зааварчлал, блок хуудасны зураглал ба чөлөөлөх, тогтмол хуудас хаях.
- `src/raw.rs`: `IoPair`, мөн сонгосон `bytes` хамаарал дор `ByteBuf` ба `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` ба `AlignedBuf`.
- `src/slice.rs`: `Slice` ба унш-бичих талын хуваарилах үүрэгтүүд `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` ба токен `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ба `CLASS_CNT`.
- `src/comb.rs`: дөрвөн композер үүрэг, мөн `copy_managed` ба `copy_managed_pooled`.
- `examples/buf_basic.rs`: бүрэн ажилладаг дэлгэрэнгүй тайлбар.

## Ашиглалт ба холбоо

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

Бүрэн ажилладаг дэлгэрэнгүй тайлбар [examples/buf_basic.rs](../../examples/buf_basic.rs) хаягт байна.

## Холбоо

### Хувьцаасан хадгалалт

`AlignedBuf`-ийн эхлэх хаяг `ALIGN_4K` (4096 байт)-ээр хуваасан, бүтцийн хэмжээ 24 байт, шууд унш-бичихэд зориулсан; бүх блокын эзэнлэлийг ганцаарчилсан барьдаг, хөндлөн шилжүүлж болох боловч бичдэх баитаа хуваарчдаггүй.

- `try_with_cap` / `with_cap`: `cap` байт хуваариулна, харагдах урт нь тэг; хэрэгжилт илэрхийлэгдэхгүй байх үед өмнөх нь `BufError::CapOverflow` буцааж өгнө, хойдох нь шууд гэмтэл үүсгэнэ.
- `with_zeroed`: `cap` байт хуваариулж тэгтэй эхлүүлнэ, харагдах урт нь боломжтой хэмжээтэй тэнцүү.
- `from_slice`: хуваариулж `src`-ийг хуулна, харагдах урт нь хуваасны уртад тэнцүү.
- `cap` / `len` / `is_empty`: боломжтой хэмжээ, харагдах урт болон хоосон шалгах.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: эхний байтын хаяг болон харагдах эхний хэсэг.
- `clear` / `truncate` / `set_len`: бүх баитаа нуух, хогцлох, харагдах уртыг тохируулах; `set_len` нь `unsafe`, боломжтой хэмжээгээс давбал боломжтой хэмжээнд хогцлогдсон.
- `hint_hugepage`: ядралаас том хуудсараар уг хуваариулалтыг дэмжихийг хуулна, `false` нь дэмжигдэхгүй, үл хүлээн авсан эсвэл зааварчлалын байт байхгүйг илэрхийлнэ.

Хоосон утга нь хаяг `ALIGN_4K`-тэй сул зааварчлал ашиглах бөгөөд тэг урттай хуваасан хэсэг хэвээр үнэн бөгөөд `Deref`, `AsRef` болон `AsMut` нь харагдах эхний хэсэгтэй зөвлөх. `IoBuf` токен нь хаяг, боломжтой хэмжээ, урт болно, `IoBufMut` нь бүх боломжтой хэмжээг ядралд өгнө.

### Нягт харагдах хэсэг

`Slice<B>` нь доод буферийн дээр `start..end` хадгалж, хоёр зурвасыг `u32`-д дарсан, `Slice<Vec<u8>>` яг 32 байт, дахин хуваарилахад хуваариулалт хийхгүй.

- `Slice::new` / `new_mut`: тус бүр эхлэсэн эхний хэсэг ба бичих боломжтой хэмжээгээр зурвасыг шалгана; зурвасны бугаа `BufError::SliceOutOfBound` буцааж өгнө, сүүлийн зурвас `u32`-д хамрагдахгүй байхад `CapOverflow` буцааж өгнө.
- `into_inner` / `as_inner` / `as_inner_mut`: эзэнлэлийг авах эсвэл зээлэх, хойд хоёр нь харагдах хэсгээс гадуур гарах болно.
- `start` / `end` / `range`: доод буфер дэх харагдах хэсгийн тусгай зурвас.
- `sub_slice` / `sub_slice_mut` / `flatten`: дахин хуваарилах эсвэл давхар харагдах хэсгийг нэг давхар болгон нийлүүлэх.
- `IoBufExt::try_slice` / `slice`: тус бүрийн унших буфер харагдах хэсэг хуваарилах, `slice` зурвасны бугаа гэмтэл үүсгэнэ.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: тус бүрийн бичих буфер бичдэг харагдах хэсэг хуваарилах.

`Slice` нь `IoBuf`, `IoBufMut`, `SetLen`-ийг хэрэгжүүлнэ: задалж байхад доод хаягийг харагдах эхлэлтэй дагуулна, токен бүх хуваариулалтыг барьдаг, сэргээхэд токенаар ижил харагдах хэсгийг дахин бүтээнэ.

### Хоёр хэсэгт вектор

`IoPair<A, B>` нь хоёр буферийн хос, талбар нийтлэг, нэг дуудлагаар хоёр хэсгийг илгээх боломжтой.

- `new` / `into_inner`: хоёр эзэнлэлийг багана болон авах.
- `IoVecBuf`: `vec_len` нь тогтмол 2, `total_len` нь хоёр эхлэсэн уртын нийлбэр, `into_raw_vec` хамгийн ихдээ хоёр бүрэлдэхүүн бичнэ.
- `IoVecBufMut`: `total_cap` нь хоёр боломжтой хэмжээний нийлбэр, `into_raw_mut_vec` хамгийн ихдээ хоёр бичдэг бүрэлдэхүүн бичнэ, `set_vec_len` эхний хэсгийг тэгж хангаж нэгдүгээрийг хуваариулна.

Эхний буферийг задалсаны дараа эхэнд оролцуулагч токен барьдаг, хоёр дахь задалдаж гэмтэл үүсвэл оролцуулагч эхнийг сэргээх бөгөөд хуваариулалт алдагддаггүй, давхцаж чөлөөлөгддөггүй.

### Локаль эзэнлэл

`LocalBuf` ба `LocalBufMut` нь ган ядрад зориулагдсан, цитатын тоо `Cell<u32>`-д хадгалсан, төрөл нь `Send` мөн `Sync` биш гэж тэмдэглэгдсэн.

`LocalBuf` нь гурав төрлийн хадгалах аргатай: `INLINE_CAP`-аас хэтрэхгүй, 23 байтаас бага эсвэл тэнцэх ачааллыг утгын дотор хийнэ; тогтсон ачаалал `&'static [u8]`-ийг зээлнэ; илүү том ачаалалыг хуваасан блокт хийнэ. Хуваасан блокны толгой хоёр төрөлтэй: өрөөн блок нь 16 байтын `RcShared`-ийг ачаалалтайг нь нэг хуваалтад байрлуулна, тусгаар төлгийн толгой `DetachedShared` нь тусдаа хуваасан, яг хэмжээтэй эзгэн блоkhoо чиглүүлнэ. Зөвхөн `LocalBuf` нь `Clone`-ийг гүйцэтгэнэ: инлайн ачаалалыг байт бүрээр хуулна, тогтсон ачаалалыг хуваана, хуваасан блокны тоолуурыг нэг нэмэгдүүлнэ.

- `new` / `from_static`: хоосон утга хуваариулалт хийхгүй, статик бие хуулдаггүй.
- `copy_from_slice`: ачааллыг инлайн утга эсвэл өрөөн хуваасан блокт хуулна.
- `from_vec`: `INLINE_CAP`-аас хэтрэхгүй ачааллыг инлайнаар хуулна; илүү том ачаалал `Vec`-ийн өгнөөний хуваалтыг шууд авч хэрэглэнэ, хуулах ч дахин хуваах ч биш; хоосон векторыг өрөөн хуулалтаар боловсруулж өөрийнх нь чөлөөлнө.
- `len` / `is_empty` / `as_slice`: харагдах байтууд.
- `slice`: дотоод бие шинэ дотоод утгад хуулна; статик болон хуваах блок хуваариулалтгүй хуваарна, хуваах блок эхлээд нэг нэмж дараа нь зааварчлалыг дагуулна.
- `split_to` / `split_off`: заасан байрлалд харагдах баитаар хоёр хэсэгт хуваана, хуваах блок зөвхөн цитат нэмж зааварчлалыг хөөрнө, дотоод бие газар дээр нь хуулна.
- `try_into_mut`: зөвхөн ачаалал нь өрөөн хуваасан блок эсвэл тусгаар төлгийн блок мөн `ref_cnt == 1` үед амжилттай; инлайн, тогтсон, бусад эзэмшигчтэй, мөн пуллагдсан блок бол огцлоо буцаана. Тусгаар төлгийн блок нь толгойг мөн тусгаарлаж, анхны суурь хаяг ба хэмжээгээр толгойгүй бичиж болох бүфер болгон сэргээх. Амжилттай үед `len > 0` бол `ptr`-ээс блокны сүүл хүртэл бичиж болно, `len == 0` бол урьд хэсгийг шууд чөлөөлнө.

`LocalBuf`-ийн `IoBuf::into_raw` нь хоосон биш дотоод биег эхлээд хуваах давхаргад дээшлүүлнэ, токен шилжүүлэхэд ядралд өгсөн хаяг хүчингүй болохгүй; хоосон дотоод нь урт нь тэг болох сул хаяг буцааж өгнө. Токен `LocalRaw` нь үндсэн утгыг бүрэн барьдаг, `from_raw` шууд авчирна.

`LocalBufMut` нь инлайн замыггүй, `Clone`-ийг мөн гүйцэтгэхгүй: `with_cap` нь `cap > 0` үед яг `cap` байтын толгойгүй эзгэн блок шууд хуваана, ямар ч толгой нэмэхгүй, иймээс 4 КиБ хүсэлт яг хуваагчийн 4 КиБ хэмжээний ангилалд тохиолно; `cap == 0` нь `new` шиг хуваахгүй. Хүртэлцэгч нь эзгэн блокийг шууд чөлөөлнө.

- `len` / `cap` / `is_empty` / `remaining_mut`: харагдах урт, боломжтой хэмжээ, хоосон шалгах болон үлдэгдэл бичих боломж.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: харагдах байтуудын унш-бичих болон урт тохируулах, `set_len` нь `unsafe`.
- `clear`: бүх байтыг нуух, мөн түүн ердийн эзэн байх үед блокны эхэнд чөлөөлсөн урьд хэсгийг дахин хэмжээнд тооцно; тусгаар төлгийн блок нь толгойг мөн тусгаарлаж, толгойгүй байдалд сэргээх.
- `reserve`: үлдсэн хэмжээ ядажтай үед хуваахгүй; ердийн эзэн мөн бүх блок хангалттай үед урьд хэсгийг блокны эх рүү зөөж урьд хэсгийг чөлөөлнө; эсвэл шинэ эзгэн блок хуваана, хэмжээ нь `len + additional`, `GROW_MIN` (64), хуучин хэмжээний хоёр дахин гэсэн гуравын хамгийн их утгыг авч, урьд хэсгийг хуулна.
- `put_slice` / `put_u8`: эхлээд орон зайг хангаж дараа нь нэмж бичнэ.
- `split_to_frozen` / `freeze`: эхний `at` байтыг эсвэл бүх хэсгийг зөвхөн унших `LocalBuf` болгон тогтоох, хувиргагдах утгатай ижил блокийг хуваах ба хэлбэр нь давхцахгүй; толгойгүй блок анх удаа хуваах үед тусгаар төлгөө нэмж, `freeze` нь `INLINE_CAP`-аас хэтрэхгүй ачааллыг инлайнаар хуулж эзгэн блокийг чөлөөлнө.

`LocalMutRaw` нь ядралд өгдөг токен; `LocalBufMut`-ийн `into_raw` нь харагдах эхний хэсгийг өгнө, `into_raw_mut` нь бүх боломжтой хэмжээг өгнө.

### Хуудасны блок пул

`SizeClass` нь таван зэрэг блок хэмжээ, `CLASS_CNT` нь 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` нь тус бүр 1, 2, 4, 16, 64 KB.
- `block_per_arena`: эхний гурван зэрэгт блок бүрт 64 блок, `K16` нь 32 блок, `K64` нь 16 блок.
- `arena_byte_len`: блок хэмжээ үрж блок тоо, үргэлж 4KB-ийн бүхэл кратна.
- `for_size`: уг хэмжээг хамрах хамгийн бага зэрэг, тэг эсвэл 64 KB-аас илүү нь `None` буцааж өгнө.

`PoolCfg` нь татах бодлогыг тайлбарлана, `new` нь дефолтоор блок бүр хадгалахгүй, дараалсан хоёр чөлөөт тактын дараа нь татана.

- `with_min_keep_arena` / `min_keep_arena`: зэрэг бүр чөлөөтөнд хамгийн багадаа хадгалах блок бүр тоо.
- `with_idle_tick_min` / `idle_tick_min`: дараалсан чөлөөт тактуудын тоо дараа татахыг зөвшөөрнө.

`BufPool` нь нэг цэс бүр дээр таван шаттай хуудасны блок бүс хадгална, хуудасны блок бүс нь шууд kernelээс зураглал авна, блокны төлөв `u64` бит картуудад даргана: эхний 64 хуудасны блок бүсийн боломжит битүүг цуу дээр инлайн хийнэ, илүү ихийг нэмэлт бит картуудад хийнэ. Хуваах болон буцаах нь инлайн горимын зам; буцаах үед зөвхөн хуудасны блок бүс бүрэн дүүрэгтэйгээс хоосон блоктой болж хөрвөхөд л боломжит бит бичих, бусад тохиолдолд бит карт дүрэхгүй. Цууны төлөв `UnsafeCell` дотор, бүрэн ажиллагаа зөвхөн нэг дуудгана дотор нэг удаа ялгарсан зээл авахад л зогсох, ямар ч зээлийн зөрүүлдэл бий болгохгүй, `RefCell`-ийн ажиллагааны шалгалтын төлбөр мөн өгөхгүй; `handle_cnt` нь бүтцэний эхний халдвар болон байрлана, `Rc` тоолох болон эхний цууны горимын халдвартай эхний кэш мөр хуваадаг, буцаах зам нь эхний нь уншиж, дараа нь хоосон төлөвт хүрэх эсэхийг шийднэ.

- `new` / `with_cfg` / `cfg`: пул үүсгэх болон бодлогыг унших эсвэл тохируулах.
- `alloc` / `alloc_for`: заасан зэрэг эсвэл хамгийн бага хангалуун хэмжээний блок зээлэх, хойдох нь тэг болон илүү том хэмжээнд `None` буцааж өгнө.
- `trim_idle_rss`: дараалсан наностань уншлалыг хүлээн авч, бүхэл экспоненциал жинтэй шилжүүлэг дундаж оройг тооцоолно, чөлөөт блок бүрийн зураглалыг хассан эсвэл тогтмол хуудсыг гүйцэтгэл дээр нь хаях, татсан тоог буцааж өгнө.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: идэвхтэй блок, зурагдсан блок бүр болон зурагдсан байтын тоо.
- Хуулах нь зөвхөн хандалтын тоог нэмэгдүүлнэ; сүүлийн хандалт чөлөөлөгдөхөд бүрэн чөлөөт блок бүр шууд зураглалыг хасана, идэвхтэй блок бүр сүүлийн блок буцахад өөрөө чөлөөлнө.
- `ReclaimHook` хэрэгжүүлнэ, `on_reclaim` нь `trim_idle_rss` рүү дамжуулна.

`PooledBuf` нь зээлсэн бичих блок, задлах, саатах эсвэл токен чөлөөлөгдөхөд блок блок бүрт буцааж өгнө.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: харагдах урт, блок хэмжээ, зэрэг болон урт тохируулах.
- `as_slice` / `as_mut_slice` / `set_len`: харагдах байтууд болон `unsafe` урт тохируулах.
- `freeze`: харагдах баитаар `LocalBuf` болгон саатна, толгойг дараах чөлөөлөх буцаагчтай блок толгойд сольно; пул хандалт бүр чөлөөлөгдсөн ч сүүлийн харагдах хэсэг задлахад блок зөв блок бүрт буцааж өгнө, хоосон утга шууд буцааж өгнө.
- `IoBuf`, `IoBufMut`, `SetLen` хэрэгжүүлнэ; токен `PooledRaw` нь бүх блокыг барьдаг.

### Композер

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt`, `WriteAtRentExt` нь зөвхөн хэрэгжилт бүрд автоматаар хэрэгжүүлэгдэж, үндсэн `impl Future` буцааж өгнө, хайрцалалгүй.

- `read_exact`: `0..buf_cap()`-ийг дүүргэнэ; эхний замд бүфферийг шууд урсгалд хаяж `Slice`-ээр бүрэхгүй, дүүргэвэл буцна, зөвхөн хэсэг уншилт эсвэл `Interrupted` үед үргэлжилэх зургаас орох; хэмжээ тэг бол шууд амжилт, `u32::MAX`-аас илүү бол нийлүүлэхийн өмнө хүлээхгүй; эх урвал дурасгалан дуусвал `UnexpectedEof`, урсгал бүфферийг жижигрүүлбэл `InvalidData`.
- `write_all`: бүх баталгаажсан урьд хэсгийг бичнэ; эхний замд мөн бүфферийг шууд хаяж, нэг удаад бичиж дуусвал буцна; хүлээн авах тал нэг байт ч хүлээхгүй бол `WriteZero`.
- `write_vec_all`: `total_len`-ээр бүх векторыг бичнэ, хэсэгт бичиж дотоод курсор хүлээн авсан баитаа нууж, дараагийн эргэлт зөв байрлалаас үргэлжилнэ.
- `read_exact_at`: `&self`-ээр `off`-оос дараалсан байрлалт уншлал, зурвас явцаар дагуулна; зурвас нийлбэр `u64`-ыг давбал `BufError::OffsetOverflow`.
- `write_all_at`: `&mut self`-ээр ганцаарчилсан байрлалт бичих, нэг хандалт дээр бичлэлүүдийн давхцахаас сэргийлнэ.

Арга бүр алдаа үүсвэл буфер алдаатай хамт буцаж өгнө.

### Түшиглэгдсэн хуулбар

`copy_managed` ба `copy_managed_pooled` нь хяналттай уншигч тус бүрийн зээлсэн цонгыг бичих зүг рүү бичнэ, цонг эхлээд буферд хуулж, дараа нь `consume`-ээр сүйрлэнэ, дараа нь бичих зүгт илгээх бөгөөд бичих нь уншигчийн шугаман буферийг зээлдэггүй.

- `copy_managed`: эхний замд тогтсон 64 КиБ-ийн толгойгүй `LocalBufMut` түр хадгалах хуваана, дараах бүрэн замд `clear`-ийн дараа `put_slice`.
- `copy_managed_pooled`: эхний эргэлт нь цонгийн хэмжээгээр пулаас хамгийн бага хангалуун блок авна, цонг ихсэхэд хамгийн ихдээ `K64` хүртэл өргөнэ, бүх зэрэгээс давбал `InvalidInput`; буфер блок пулаас ирсэн, хохирох эсвэл цуцлахад шууд буцааж өгнө.
- Хоёулаа бичих зүг хүлээн авсан бүх байтын нийт тоог буцааж өгнө, тоолох `u64`-ыг давбал `InvalidData`.

Хоёрын зөрүү зөвхөн буферын эх шигүүд: өмнөх нь өөрөө куч блок хийнэ, хойдох нь пулын блок ашигладаг.

### Сонгосон байтын хандалт

Сонгосон `bytes` хамаарал идэвхжүүлэхэд, `ByteBuf` нь өөрчлөгдөхгүй `Bytes`-ийг багана, `ByteBufMut` нь `BytesMut`-ийг багана, хоёулаа `#[repr(transparent)]` юм.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, мөн `Bytes`-тай хоёр талд хөрвүүлэх; `IoBuf` хэрэгжүүлнэ, токен нь `Bytes` байна.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut`, `SetLen` хэрэгжүүлнэ, бичих хаяг бүх боломжтой хэмжээг хамрана.

### Алдаа

`BufError`-д `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }`, `OffsetOverflow { off, delta }` гурван хувилбар бөгөөд `io::Error` руу хөрвүүлэхдээ нэгтгэлээ `InvalidInput` рүү татах болно.
