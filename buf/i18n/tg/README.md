[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Қабати бинии буферҳо барои hio-и ҷорӣ, ки ба даври ҳодисаҳои якядроя нигоҳдории мувозиншуда, назари зич, милокияти маҳаллии ноатомӣ, пули китобаи саҳҳаҳои мувозиншуда ва муҷамъкунандаҳои хондан-навиштани бе кутакунии дохилӣро таъмин мекунад.

Ҳангоми вулоти хондан-навиштани пурра, ҳоле ки ядро буферро дар даст дорад, ҳолати корбарӣ наметавонад ишораи мустақилонаи ягона нигоҳ дорад, баъд аз баргашт буфер бояд бе тағйирот баргардонида шавад. `hio_buf` ин маҳдудиятро ба шакли намуд мустаҳкам мекунад: суроға дар давоми ҳаёти объекти мустақар аст, милокият пурра дода ва аз нав сохта мешавад, дар сурати шикор ё бекоркунӣ ҷойгиршавӣ нодучор нест.

## Хусусиятҳои асосӣ

- Интиқол бе алиас: токен қисми пурраи милокиятро дар худ нигоҳ медорад, ҳангоми истифода аз ҷониби ядро ишораи мотун нест.
- Суроғаи мустақар: боркунандаи дархусусӣ пеш аз супориш ба ядро ба китобаи тақсимшуда баланд карда мешавад, интиқоли токен ишораҳоро бекор намекунад.
- Назари зич: интиқотҳо бо `u32` нигоҳ дошта мешаванд, тақсимоти такрорӣ ҷойгиршавиро талаб намекунад.
- Шумориши ноатомӣ: дар дохили якядроя шумораи милокият бо рақами оддӣ нигоҳ дошта мешавад, фармонҳои атомӣ талаб намешаванд.
- Пули нусхагирии сифрӣ: яхкунӣ танҳо милокиятро интиқол медиҳад, китоба ҳангоми озоди назари охирин баргардонида мешавад.
- Баргардонии омор: вобаста ба баландии сатҳи фаъол муайян карда мешавад, ки ҳаракат аз хотира хориҷ карда шавад ё саҳҳаи доимӣ ҷойҳаш хомӯш карда шавад.
- Дар сурати шикор буфер гум намешавад: муҷамъкунанда хато ва буферро якҷоя бармегардонад.
- `bytes` ихтиёрӣ: лампҳои `Bytes` ва `BytesMut`-ро фароҳам меорад.

## Тақсимоти файлҳо

- `src/lib.rs`: экспортҳои модул, ҳамаи намудҳои ошкор аз решаи crate ворид карда мешаванд.
- `src/error.rs`: `BufError` ва табдил ба `io::Error`.
- `src/sys.rs`: зерваколатҳои системаии махфӣ, исмори саҳҳаҳои калон, харитакунии ва озоди китобаи саҳҳаҳо, хомӯш кардани саҳҳаҳои доимӣ.
- `src/raw.rs`: `IoPair`, ва дар ҳолати вобастагии ихтиёрии `bytes` – `ByteBuf` ва `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` ва `AlignedBuf`.
- `src/slice.rs`: `Slice` ва ҳуснҳои таҳкими тақсимот `IoBufExt`, `IoBufMutExt` дар ҷониби хондан ва навиштан.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` ва токенҳои `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ва `CLASS_CNT`.
- `src/comb.rs`: чор ҳусни муҷамъкунанда, ва `copy_managed` ва `copy_managed_pooled`.
- `examples/buf_basic.rs`: намоиши пурраи корӣ.

## Истифода ва сатҳи ҳатмонӣ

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

Намоиши пурраи корӣ дар [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Сатҳи ҳатмонӣ

### Нигоҳдории мувозиншуда

Суроғаи ибтидоии `AlignedBuf` бо `ALIGN_4K` (4096 байт) мувозин шудааст, сохтор 24 байтро ишғол мекунад, барои хондан-навиштани мустақим; он қисми пурраи ҷойгиршавиро мустақилона дорад, метавонад байни хатҳо интиқол дода шавад, аммо байти навишшавидоштаро тақсим намекунад.

- `try_with_cap` / `with_cap`: `cap` байтро ҷойгир мекунад, дарозии намоён сифр аст; агар чинҳо таърифи ҷойгиршавиро ифода накунад, аввал `BufError::CapOverflow` бармегардонад, дуюм рост хирам мекунад.
- `with_zeroed`: `cap` байтро ҷойгир карда сифрӣ ибтиё менамояд, дарозии намоён ба қобилият баробар аст.
- `from_slice`: `src`-ро ҷойгир карда нусхабардорӣ мекунад, дарозии намоён ба дарозии буриш баробар аст.
- `cap` / `len` / `is_empty`: қобилият, дарозии намоён ва санҷиши холӣ.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: суроғаи байти аввал ва пешниҳоди намоён.
- `clear` / `truncate` / `set_len`: пинҳон кардани ҳамаи байтҳо, қатъ, танзими дарозии намоён; `set_len` `unsafe` аст, агар аз қобилият зиёд шавад то қобилият қатъ мекунад.
- `hint_hugepage`: аз ядро хоста мекунад, ки ин ҷойгиршавиро бо саҳҳаҳои калон дастгирӣ кунад, `false` маънои ғайридастагирифта, радшуда ё нестии байтҳои исмормехоҳӣ дорад.

Қимати холӣ ишораи мотуни суроғаи `ALIGN_4K`-ро истифода мекунад, буриши дарозии сифр бадхоҳон аст; `Deref`, `AsRef` ва `AsMut` ҳамагӣ ба пешниҳоди намоён ишора мекунанд. Токени `IoBuf` суроға, қобилият ва дарозиро дорад, `IoBufMut` қисми пурраи қобилиятро ба ядро супорад.

### Назари зич

`Slice<B>` дар болои буфери зериин `start..end`-ро нигоҳ медорад, ду интиқотро ба `u32` фишурдааст, `Slice<Vec<u8>>` маҳз 32 байт аст, тақсимоти такрорӣ ҷойгиршавиро талаб намекунад.

- `Slice::new` / `new_mut`: ҳар яки онҳо барои пешниҳоди ибтиёшуда ва қобилияти навишда самт санҷиш мекунад; хориҷ аз ҳад `BufError::SliceOutOfBound`-ро бармегардонад, агар интиқоти охир дар `u32` ҷойгир нашавад `CapOverflow` бармегардонад.
- `into_inner` / `as_inner` / `as_inner_mut`: гирифтан ё қарзгирӣ кардани милоки, дуюм ва сеюм аз назар мебароянд.
- `start` / `end` / `range`: интиқотҳои мутлақи назар дар буфери зериин.
- `sub_slice` / `sub_slice_mut` / `flatten`: идомаи тақсимот, ё ду ҳалқаи назарро ба як ҳалқа муттаҳид кардан.
- `IoBufExt::try_slice` / `slice`: барои ҳар як буфери танҳо-хона назарро тақсим мекунад, `slice` ҳангоми хориҷ аз ҳад хирам мекунад.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: барои ҳар як буфери навишшавӣ назари навишшавиро тақсим мекунад.

`Slice` ҳуснҳои `IoBuf`, `IoBufMut` ва `SetLen`-ро татбиқ мекунад: ҳангоми парокандӣ суроғаи зериинро ба ибтиёи намоён интиқол медиҳад, токен қисми пурраи ҷойгиршавиро нигоҳ медорад, ҳангоми барқарорӣ ҳамон назарро аз токен аз нав сохта дорад.

### Вектори ду қисма

`IoPair<A, B>` ҷуфти ду буфер аст, майдонҳо ошкоранд, як зерваколат барои супоридани ду қисм кифоя аст.

- `new` / `into_inner`: лампгузорӣ ва гирифтани ду милокӣ.
- `IoVecBuf`: `vec_len` ҳамеша 2 аст, `total_len` ҷамъи ду дарозии ибтиёшуда аст, `into_raw_vec` то ду қобилияти рӯйхатро менависад.
- `IoVecBufMut`: `total_cap` ҷамъи ду қобилият аст, `into_raw_mut_vec` то ду қобилияти навишшавии рӯйхатро менависад, `set_vec_len` аввал қисми якумро пур мекунад ва баъд қисми дуюмро тақсим мекунад.

Парокандагӣ аз буфери аввал аввал нигоҳдор бо токен нигоҳ медорад, агар парокандагии дуюм хирам кунад, нигоҳдор аввалро барқарор мекунад, на ҷойгиршавӣ ва на озодкунии такрорӣ нест.

### Милокияти маҳаллӣ

`LocalBuf` ва `LocalBufMut` танҳо ба як ядро тааллуқ доранд, шумори ишораҳоро дар `Cell<u32>` нигоҳ медоранд, намуд ҳам `Send` ва ҳам `Sync` нест.

`LocalBuf` се шакли нигоҳдорӣ дорад: бори назиёд 23 байт (`INLINE_CAP`) дар дохили қимат ҷойгир мешавад; бори статикӣ `&'static [u8]`-ро истифода мебарад; бори калонтар ба блоки ишторакӣ гузошта мешавад. Дар блоки ишторакӣ ду навъи сар мавҷуд аст: блоки оддӣ 16 байти `RcShared`-ро бо бор дар як тақсимот ҷойгир мекунад, сари ҷудосhaftа `DetachedShared` алоҳида тақсим карда мешавад, ба блоки хом бо андозаи дақиқ ишора мекунад. Танҳо `LocalBuf` `Clone`-ро амалӣ менамояд: бори инлайн байт ба байт нусхабардорӣ мешавад, бори статикӣ ишторак аст, блоки ишторакӣ ҳисобро +1 мекунад.

- `new` / `from_static`: қимати холӣ ҷойгиршавиро талаб намекунад, боркунандаи статикӣ нусхабардорӣ намешавад.
- `copy_from_slice`: борро ба қимати инлайн ё блоки ишторакӣ оддӣ нусхабардорӣ мекунад.
- `from_vec`: бори назиёд `INLINE_CAP` инлайн нусхабардорӣ мешавад; бори калонтар тақсимоти хупи `Vec`-ро мустақиман ба дастрасӣ мегирад, на нусхабардорӣ ва на тақсимоти дубора; вектори холӣ бо нусхабардории оддӣ коркард мешавад ва худӣ озод карда мешавад.
- `len` / `is_empty` / `as_slice`: байтҳои намоён.
- `slice`: боркунандаи дархусусиро ба қимати нави дархусусӣ нусхабардорӣ мекунад; статикӣ ва китобаи тақсимшуда бе нусхабардорӣ тақсим мешаванд, китобаи тақсимшуда аввал ишора зиёд карда сипас ишора интиқол меёбад.
- `split_to` / `split_off`: дар мақоми муайян байтҳои намоёнро ба ду қисм ҷудо мекунад, китобаи тақсимшуда танҳо ишора зиёд карда ишора интиқол медиҳад, боркунандаи дархусусӣ ҷойи худро нусхабардорӣ мекунад.
- `try_into_mut`: танҳо ҳангоми он муваффақ мешавад, ки бор блоки ишторакӣ оддӣ ё блок бо сари ҷудосhaftа бошад ва `ref_cnt == 1` бошад; инлайн, статикӣ, ҳанӯз соҳибони дигар дорад ва блоки ҳавзӣ ҷинобат бармегарданд. Блоки ҷудосhaftа ҳамзамон сарро ҷудо мекунад, бо суроғаи асосӣ ва қобилияти аслӣ ба буфери навиштаниш безар бармегардонад. Дар ҳолати мувафақият, агар `len > 0`, аз `ptr` то охири блок навиштаниш аст, `len == 0` пешкуниро мустақиман озод мекунад.

`IoBuf::into_raw`-и `LocalBuf` боркунандаи дархусусии ғайрихолро аввал ба китобаи тақсимшуда баланд мекунад, интиқоли токен суроғаи супордашударо ба ядро бекор намекунад; дархусусии холӣ суроғаи мотун бо дарозии сифр бармегардонад. Токени `LocalRaw` қимати аслро пурра нигоҳ медорад, `from_raw` мустақиман мегирад.

`LocalBufMut` роҳи инлайн надорад, `Clone`-ро низ амалӣ намешавад: `with_cap` вақти `cap > 0` мустақиман блоки хом безар бо дақиқан `cap` байт тақсим мекунад, ягон сар илова намекунад, бинобар ин дархости 4 KiB дақиқан ба синфи андозаи 4 KiB-и тақсимкунанда мерасад; `cap == 0` ҳамчун `new` тақсимот намекунад. Хоми эксклюзивӣ блоки хомро мустақиман озод мекунад.

- `len` / `cap` / `is_empty` / `remaining_mut`: дарозии намоён, қобилият, санҷиши холӣ ва навишшавии боқимонда.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: хондан-навиштани байтҳои намоён ва танзими дарозӣ, `set_len` `unsafe` аст.
- `clear`: ҳамаи байтҳоро пинҳон мекунад, агар соҳиби ягона бошад, пешкунии озодшудаи оғози блокро ба қобилият бармегардонад; блоки ҷудосhaftа ҳамзамон сарро ҷудо мекунад, ба ҳолати безар бармегардонад.
- `reserve`: қобилияти боқимонда кифоя бошад, тақсимот намешавад; соҳиби ягона ва тамоми блок кифоя бошад, пешкуниро ба оғози блок мебарорад ва пешкуниро озод мекунад; агар не, блоки хом-и нав тақсим карда мешавад, қобилият калонтарини `len + additional`, `GROW_MIN` (64) ва дубора қобилияти кӯҳна гирифта мешавад, баъд пешкунӣ нусхабардорӣ карда мешавад.
- `put_slice` / `put_u8`: аввал ҷойро таъмин карда аз пас илова мекунад.
- `split_to_frozen` / `freeze`: `at` байти аввал ё тамоми қисмро ба `LocalBuf`-и фақатхон яқидан, бо қимати тағйирёбанда ҳамон блокро ишторак мекунад ва доираҳо такрор намешаванд; блоки безар ҳангоми аввалин ишторакӣ шудан сари ҷудосhaftа меивад, `freeze` бори назиёд `INLINE_CAP`-ро инлайн нусхабардорӣ карда блоки хомро озод мекунад.

`LocalMutRaw` токенест барои супориш ба ядро; `into_raw`-и `LocalBufMut` пешниҳоди намоёнро супорад, `into_raw_mut` қисми пурраи қобилиятро супорад.

### Пули китобаи саҳҳаҳо

`SizeClass` панҷ андозаи китобаро нишон медиҳад, `CLASS_CNT` баробар 5 аст.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` мувофиқан 1, 2, 4, 16 ва 64 КБ аст.
- `block_per_arena`: се андозаи аввал 64 китоба дар ҳар минтақа, `K16` – 32 китоба, `K64` – 16 китоба.
- `arena_byte_len`: андозаи китоба зарби шумораи китобаҳо, ҳамеша 4КБ-ро тақсимшаванда аст.
- `for_size`: хурдтарин андозае, ки андозаи мазкурро мегӯзорад, сифр ё зиёда аз 64 КБ `None` бармегардонад.

`PoolCfg` стратегияи баргардониро тавсиф мекунад, `new` пешфарз китобаи минтақаро нигоҳ надорад, пас аз ду нақби холӣ пайдарпаю бармегардонад.

- `with_min_keep_arena` / `min_keep_arena`: шумораи камтарини китобаҳои минтақаро дар ҳолати холӣ дар ҳар андоза нигоҳ дорад.
- `with_idle_tick_min` / `idle_tick_min`: чанд нақби холӣ пайдарпаю барои иҷозати баргардонӣ.

`BufPool` дар ядрои ягона панҷ синфи минтақаи блоки саҳифаро нигоҳ медорад, ҳар синф мустақиман аз ядрӯ мапушавӣ мешавад, ҳолати блокҳо дар битмаи `u64` фишурда мешавад: қобилияти истифодаи 64 блоки саҳифаи аввал дар бакет инлайн ҷойгир аст, бештарашон дар битмаи иловагӣ ҷойгир мешаванд. Тақсимот ва баргашт роҳи гарми инлайн аст; ҳангоми баргашт танҳо вақте блоки саҳифа аз пурра пур ба доштани блоки холӣ табдил меёбад, қобилияти истифода навишта мешавад, дар дигар ҳолатҳо битма лағар намешавад. Ҳолати бакет дар `UnsafeCell` ҷойгир аст, ҳар амал дар дохили як қӯривии ҳамон эксклюзивӣ як бор гирифта ва фавран баста мешавад, на таъбои истифода вуҷуд меояд, на санҷиши иҷроии `RefCell`-ро мекашид; `handle_cnt` дар майдони аввали сохтор ҷойгир аст, бо ҳисоби `Rc` ва майдони гарми аввалин бакет ҳамон саҳифаи аввали кэширо мубодила мекунад, роҳи баргашт аввал онро мехонад, баъд муқаррар мекунад, ки оё ҳолати хоб лағар карда шавад.

- `new` / `with_cfg` / `cfg`: пулро эҷод карда стратегияро хондан ё танзим кардан.
- `alloc` / `alloc_for`: китобаи андозаи муайян ё хурдтарин андозаеро, ки андозаи мазкурро мегӯзорад, қарз медиҳад, дуюм барои сифр ва андозаи зиёд `None` бармегардонад.
- `trim_idle_rss`: қарони миллисонияҳои яксонро қабул мекунад, баландии сатҳро бо миёнаи ҳаракатшудаи вазни экспоненсиалии рақамӣ тахмин мекунад, китобаҳои минтақаи холӣро аз хотира хориҷ мекунад ё саҳҳаҳои доимиро ҷойҳаш хомӯш мекунад, шумораи баргардонодаро мегирад.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: китобаҳои фаъол, китобаҳои минтақаи хариташуда ва байтҳои хариташуда.
- Нусхабардорӣ танҳо шумораи ишораҳоро зиёд мекунад; ҳангоми озодшавии ишораи охирин, китобаҳои минтақаи пурраи холӣ фавран аз хотира хориҷ мешаванд, китобаҳои минтақаи машғул ҳангоми баргардонии китобаи охирин худро озод мекунанд.
- `ReclaimHook`-ро татбиқ мекунад, `on_reclaim` ба `trim_idle_rss` рафтор мекунад.

`PooledBuf` китобаи қарзшудаи навишшавӣ аст, вазъи таъхир, яхкунӣ ё озодии токен китобаро ба китобаи минтақа бармегардонад.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: дарозии намоён, андозаи китоба, андоза ва танзими дарозӣ.
- `as_slice` / `as_mut_slice` / `set_len`: байтҳои намоён ва танзими `unsafe` дарозӣ.
- `freeze`: байтҳои намоёнро ба `LocalBuf` ях мекунад, сарура бо сарураи китоба бо зероҳи озодкунандаи мутобиқшуда иваз мешавад; ҳатто агар ҳама ишораҳои пул озод шуда бошанд, вақте назари охирин вазъ мекунад, китоба ба китобаи минтақаи дуруст баргардонида мешавад, қимати холӣ рост бармегардонад.
- `IoBuf`, `IoBufMut` ва `SetLen`-ро татбиқ мекунад; токен `PooledRaw` қисми пурраи китобаро нигоҳ медорад.

### Муҷамъкунандаҳо

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ва `WriteAtRentExt` барои ҳамаи равонҳои мутаносиб худӣ иҷро мешаванд, `impl Future`-и аслро бармегардонанд, бе кутакунии дохилӣ.

- `read_exact`: `0..buf_cap()`-ро пур мекунад; дар даври аввал буферро мустақиман ба ҷарронӣ супоридан, `Slice` нагузоштан, токи пур шуд бозгашт мекунад, танҳо хонидани қисмӣ ё `Interrupted` ба ҷараёни идомакунанда меафтад; қобилияти сифр мустақиман муваффақ аст, зиёд аз `u32::MAX` пеш аз супоридан рад карда мешавад; манбаъ пеш аз вақт хомӯш мешавад `UnexpectedEof` мегирад, ҷаррон буферро хурд кунад `InvalidData` мегирад.
- `write_all`: тамоми пешкунии ибтидоӣ навиштаниш мешавад; дар даври аввал ҳам мустақиман буфер супоридан, як бор навиштаниш бозгашт; гирянда ягон байт нагиряд `WriteZero` мегирад.
- `write_vec_all`: мувофиқи `total_len` ҳамаи векторро менависад, баъд аз навиштани қисмӣ курсори дохилӣ байтҳои қабулшударо пинҳон мекунад, даври оянда аз ҷои дуруст идома мекунад.
- `read_exact_at`: бо `&self` аз `off` хондани муттаҳиди муайян-мақомро иҷро мекунад, интиқот бо пешрафт интиқол меёбад; ҷамъи интиқотҳо аз `u64` зиёд шудан `BufError::OffsetOverflow`-ро мегирад.
- `write_all_at`: бо `&mut self` навиштани мутаносиби худоро иҷро мекунад, навиштани партобишро дар ҳамон ишора пешгирӣ мекунад.

Дар сурати хато ҳар усул буферро бо хато якҷоя бармегардонад.

### Нусхабардории таваҷҷуҳашуда

`copy_managed` ва `copy_managed_pooled` ҳар маротиба пинҳонидаи хонданро, ки мунтазам қарз медиҳад, ба қисми навиштан менависанд: пинҳон аввал ба мавқеи муваққатӣ нусхабардорӣ мешавад, сипас бо `consume` хомӯш карда мешавад, вақте навиштан супорида мешавад; бинобар ин навиштан аз буфери ҳалқавии хондан қарз намегирад.

- `copy_managed`: дар даври аввал блоки `LocalBufMut`-и безар бо андозаи муқаррарии 64 KB барои нигоҳдории вақтӣ тақсим карда мешавад, дар даври баъдӣ ҳар давр пас аз `clear` бо `put_slice` кор карда мешавад.
- `copy_managed_pooled`: даври аввал мувофиқи андозаи пинҳон аз пул китобаи хурдтаринеро мегиряд, ки андозаи мазкурро мегӯзорад, ҳангоми калоншавии пинҳон то `K64` боло меравад, агар аз ҳама андозаҳо зиёд бошад `InvalidInput`-ро мегирад; китобаи муваққатӣ аз пул аст, дар сурати шикор ё бекоркунӣ рост бармегардонад.
- Ҳарду шумораи байтҳои қабулшударо аз ҷониби навиштан бармегардонанд, агар шумор аз `u64` зиёд шавад `InvalidData`-ро мегирад.

Фарқият дар миёни дучаш танҳо сарчашмаи мавқеи муваққатӣ аст: аввал худ китобаи дастаро эҷод мекунад, дуюм китобаи пулро такрор истифода мекунад.

### Ишораҳои байтии ихтиёрӣ

Вақте вобастагии ихтиёрии `bytes` фаъол аст, `ByteBuf` `Bytes`-и ғайритағйирёбиро ламп мекунад, `ByteBufMut` `BytesMut`-ро ламп мекунад, ҳарду `#[repr(transparent)]` ҳастанд.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, ва табдили ду самтӣ бо `Bytes`; `IoBuf`-ро татбиқ мекунад, токен маҳз `Bytes` аст.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` ва `SetLen`-ро татбиқ мекунад, суроғаи навишшавӣ қисми пурраи қобилиятро фаро мегирад.

### Хатоҳо

`BufError` се вариант дорад: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ва `OffsetOverflow { off, delta }`, ҳангоми табдил ба `io::Error` ҳамае ба `InvalidInput` мунтақил карда мешаванд.
