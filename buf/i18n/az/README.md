[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio işləmə vaxtı bufer fundamental təbəqəsi, tək-çekirdekli hadis dövrü üçün hizalı saxlama, sıxı görünüşlər, atomik olmayan lokal sahiblər, səhifə hizalı səhifə blok hovuzu və qutulanmayan oxuma-yazma birləşdiriciləri təmin edir.

Tamamlaşan oxuma-yazma çağırışlarında kernel buferi saxladıqca istifadəçi məkanı eksklüziv imlec qoya bilməz, qaytarılanda bufer olduğu kimi geri verilməlidir. `hio_buf` bu məhdudiyyətləri tipə bəndir: ünvan ömrü boyunca sabit qalır, sahiblik tam olaraq verilərək yenidən qurulur, uğursuzluq və ya ləğv heç bir bölməni əritmir.

## Əsas xüsusiyyətlər

- Təslimdə alias qalmır: token tam blok sahibini saxlayır, kernel istifadə etdiyi müddətdə asılı istinad yoxdur.
- Ünvan sabitliyi: inline yük kernelə verilməzdən əvvəl ortaq bloka qaldırılır, tokeni köçürmək imleci əsassızlaşdırmır.
- Sıxı görünüş: ofsetlər `u32`-də saxlanılır, təkrar kəsimlər bölmə tələb etmir.
- Atomik olmayan sayğac: tək çekirdekdə adi int-lərlə sahib sayı idarə olunur, atomik təlimatlar ləğv edilir.
- Hovuzdan sıfır kopyalama: dondurma yalnız sahibliyi köçürür, blok son görünüş azad olunduqda qaytarılır.
- Boş qaytarış: aktiv hündürlük səviyyəsinə əsasən ya əlaqənin həll edilməsi, ya da daimi səhifələrin yerindəcə atılması seçilir.
- Uğursuzluq buferi itməz: birləşdirici xəta və buferi birlikdə geri qaytarır.
- İhtiyari `bytes`: `Bytes` və `BytesMut` sarğınları təqdim edir.

## Fayl düzülüşü

- `src/lib.rs`: modul eksportları, bütün ictimai tiplər crate kökündən idxal olunur.
- `src/error.rs`: `BufError` və `io::Error`-ə çevrilməsi.
- `src/sys.rs`: privat sistem çağırışları, böyük səhifə hintləri, səhifə blok əlaqəsi və azad edilməsi, daimi səhifələrin atılması.
- `src/raw.rs`: `IoPair`, və ihtiyari `bytes` asılılığında `ByteBuf` və `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` və `AlignedBuf`.
- `src/slice.rs`: `Slice` və oxuma-yazma tərəflər üçün kəsim genişləndirmə xüsuliyyətləri `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` və tokenlər `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` və `CLASS_CNT`.
- `src/comb.rs`: dörd birləşdirici xüsuliyyəti, və `copy_managed` və `copy_managed_pooled`.
- `examples/buf_basic.rs`: tam icra olunan nümayiş.

## İstifadə və interfeys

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

Tam icra olunan nümayiş [examples/buf_basic.rs](../../examples/buf_basic.rs)-də.

## İnterfeys

### Hizalı saxlama

`AlignedBuf`-ın başlanğıc ünvanı `ALIGN_4K` (4096 bayt) üzrə hizalanır, strukt 24 bayt tutur, birbaşa oxuma-yazma üçün xidmət edir; o, tam blok bölməsini eksklüziv saxlayır, cross-thread köçürülə bilər, amma yazıla bilən baytları paylaşmır.

- `try_with_cap` / `with_cap`: `cap` bayt bölmə, görünən uzunluq sıfır; düzülüş təmsil olunmadıqda ilki `BufError::CapOverflow` qaytarır, ikincisi birbaşa panika atır.
- `with_zeroed`: `cap` bayt bölmə və sıfırla təchiz et, görünən uzunluq qabiliyyətə bərabər.
- `from_slice`: `src`-i bölmə və kopyala, görünən uzunluq kəsikin uzunluğuna bərabər.
- `cap` / `len` / `is_empty`: qabiliyyət, görünən uzunluq və boşluq yoxlaması.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: ilk bayt ünvanı və görünən prefiks.
- `clear` / `truncate` / `set_len`: bütün baytları gizlət, qısqalt, görünən uzunluğu tənzimlə; `set_len` `unsafe`-dir, qabiliyyətdən kənara çıxanda qabiliyyətə qısaltılır.
- `hint_hugepage`: kernelə bu bölmə üçün böyük səhifə ilə dəstəklənməsini tələb et, `false` dəstək yoxdur, rədd edilib və ya hint ediləcək bayt yoxdur deməkdir.

Boş dəyər ünvansız `ALIGN_4K` asılı imlec istifadə edir, sıfır uzunluq kəsik hələ də etibarlıdır; `Deref`, `AsRef` və `AsMut` bütün görünən prefiksləri göstərir. `IoBuf` token ünvansız, qabiliyyət və uzunluqdur, `IoBufMut` isə tam qabiliyyəti kernelə verir.

### Sıxı görünüş

`Slice<B>` alt bufer üzərində `start..end` saxlayır, iki ofset `u32`-ə sıxılır, `Slice<Vec<u8>>` dəqiq 32 bayt olur, təkrar kəsim bölmə tələb etmir.

- `Slice::new` / `new_mut`: müvafiq olaraq təchiz edilmiş prefiks və yazıla bilən qabiliyyətə görə diapazon yoxlayır; hüdudan kənara `BufError::SliceOutOfBound`, son ofset `u32`-ə sığmadıqda `CapOverflow` qaytarır.
- `into_inner` / `as_inner` / `as_inner_mut`: sahibliyi alma və ya qirayə götürmə, son ikisi görünüşdən çıxır.
- `start` / `end` / `range`: görünüşün alt buferdəki mütləq ofsetləri.
- `sub_slice` / `sub_slice_mut` / `flatten`: davam kəsimi, və ya iki görünüşü bir qatda birləşdirmək.
- `IoBufExt::try_slice` / `slice`: hər oxuma-yalnız buferi üçün görünüş kəsimi, `slice` hüdudan kənara çıxanda panika atır.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: hər yazıla bilən bufer üçün yazıla bilən görünüş kəsimi.

`Slice` `IoBuf`, `IoBufMut` və `SetLen`-i həyata keçirir: parçalananda alt ünvan görünən başlanğıca qaldırılır, token tam blok bölməsini saxlayır, bərpada token üzrə eyni görünüş yenidən qurulur.

### İki seqmentli vektor

`IoPair<A, B>` iki buferin cətləridir, sahələri açıqdır, bir çağırımla iki seqment təqdim oluna bilər.

- `new` / `into_inner`: iki sahibliyi sarğımla və geri alma.
- `IoVecBuf`: `vec_len` həmişə 2-dir, `total_len` iki təchiz edilmiş uzunluğun cəmi, `into_raw_vec` ən çox iki cədvəl elementini yazır.
- `IoVecBufMut`: `total_cap` iki qabiliyyətin cəmi, `into_raw_mut_vec` ən çox iki yazıla bilən cədvəl elementini yazır, `set_vec_len` əvvəl birinci seqmentı doldurur, sonra ikinci seqmentə təyinat verir.

İlk bufer parçalandıqda əvvəlcə qoruyucu tokeni saxlayır, ikinci parçalanma panika atanda qoruyucu birincini bərpalar, nə əritmə, nə də təkrar azad etmə yoxdur.

### Lokal sahib

`LocalBuf` və `LocalBufMut` yalnız bir çekirdekə məxsusdur, istinad sayğacları `Cell<u32>`-də saxlanılır, tip nə `Send` nə də `Sync` işarəlidir.

`LocalBuf` üçün üç saxlama üsulu var: 23 baytdan (`INLINE_CAP`) çox olmayan yük dəyərin özündə saxlanılır; statik yük `&'static [u8]` qirayə götürülür; daha böyük yük ortaq bloqa yerləşdirilir. Ortaq bloğun iki başlıq növü var: normal blok 16 bayt `RcShared`-ı və yükü eyni yerləşdirməyə qoyur, ayrılmış başlıq `DetachedShared` ayrıca yerləşdirilərək dəqiq ölçülü xam bloqa işarə edir. Yalnız `LocalBuf` `Clone` implement edir: daxili yük bayt-bayt kopyalanır, statik yük paylaşılır, ortaq blok üçün istinad sayı artırılır.

- `new` / `from_static`: boş dəyər bölmə etmir, statik yük kopyalanmır.
- `copy_from_slice`: yükü daxili dəyəriyə və ya normal ortaq bloqa kopyalayır.
- `from_vec`: `INLINE_CAP`-dan çox olmayan yük daxili kopyalanır; daha böyük yük `Vec`-in yığın yerləşdirməsini birbaşa devralır — nə kopyalama, nə yenidən yerləşdirmə aparılmır; boş vektor normal kopyalama kimi işlənir və öz-özünə azad olunur.
- `len` / `is_empty` / `as_slice`: görünən baytlar.
- `slice`: inline yük yeni inline qiymətə kopyalanır; statik və ortaq bloklar sıfır kopyalama ilə paylaşılır, ortaq blok əvvəl artırılır və sonra imlec qaldırılır.
- `split_to` / `split_off`: göstərilən mövqeedə görünən baytları ikinə böl, ortaq blok yalnız istinadı artırır və imleci köçürür, inline yük yerindəcə kopyalanır.
- `try_into_mut`: yalnız yük normal ortaq blok və ya ayrılmış başlıq bloqu olduqda və `ref_cnt == 1` olduqda uğur qazandırır; daxili, statik, hələ digər sahibə malik olanlar və toplanmış bloklar olduğu kimi qaytarılır. Ayrılmış başlıq bloqu başlıqdan ayrılır, ilkin əsas ünvani və qabiliyyət əsasında başlıqsız yazıla bilən bufera bərpasına qaytarılır. Uğur hallarında `len > 0` olduqda `ptr`-dan blokun sonuna qədər yazıla bilir, `len == 0` olduqda ön qısm birbaşa geri qaytarılır.

`LocalBuf`-un `IoBuf::into_raw`-ı boş olmayan inline yükü əvvəlcə ortaq bloka qaldırır, tokeni köçürmək kernelə verilən ünvanı əsassızlaşdırmır; boş inline uzunluğu sıfır olan asılı ünvan qaytarır. Token `LocalRaw` original qiyməti tam saxlayır, `from_raw` birbaşa geri alır.

`LocalBufMut`-ın daxili yolu yoxdur və `Clone` implement etmir: `with_cap` `cap > 0` olduqda dəqiq `cap` bayt başlıqsız xam blok birbaşa yerləşdirilir, heç bir başlıq əlavə olunmur, beləliklə 4 KiB tələbi tamamilə ayrılanın 4 KiB ölçü sinfinə düşür; `cap == 0` `new` kimi yerləşdirmə aparılmır. Müstəqil azad edilmə xam bloku birbaşa azad edir.

- `len` / `cap` / `is_empty` / `remaining_mut`: görünən uzunluq, qabiliyyət, boşluq yoxlaması və qalan yazıla bilən.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: görünən baytların oxuma-yazması və uzunluq tənzimi, `set_len` `unsafe`-dir.
- `clear`: bütün baytları gizlədir və təkcə sahib olduqda blok başında boşalan ön qısmı qabiliyyətə geri hesablayır; ayrılmış başlıq bloqu eyni zamanda başlıqdan ayrılır və başlıqsız vəziyyətə qaytarılır.
- `reserve`: qalan qabiliyyət kifayət olduqda yerləşdirmə aparılmır; təkcə sahibdirlər və bütün blok kifayət olduqda ön qısm blok başına köçürülərək geri qaytarılır; əks halda yeni xam blok yerləşdirilir, qabiliyyət `len + additional`, `GROW_MIN` (64) və köhnə qabiliyyətin iki misli üçündən ən böyük dəyərlə müəyyən edilir, sonra ön qısm kopyalanır.
- `put_slice` / `put_u8`: əvvəl yer təmin et, sonra əlavə et.
- `split_to_frozen` / `freeze`: ilk `at` baytını və ya bütün müddəti yalnız oxunan `LocalBuf`-a dondurur, dəyişən dəyərlə eyni bloğu paylaşır və müddətlər üst-üstə düşmür; başlıqsız blok ilk paylaşımda ayrılmış başlıq əlavə olunur, `freeze` `INLINE_CAP`-dan çox olmayan yük üçün daxili kopyalamaya çevrilir və xam blok azad olunur.

`LocalMutRaw` kernelə verilən tokendir; `LocalBufMut`-un `into_raw` görünən prefiksi verir, `into_raw_mut` tam qabiliyyəti verir.

### Səhifə blok hovuzu

`SizeClass` beş dərəcə blok ölçüsüdür, `CLASS_CNT` 5-dir.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` müvafiq olaraq 1, 2, 4, 16 və 64 KB-dır.
- `block_per_arena`: ilk üç dərəcə hər səhifə blok arены 64 blok, `K16` 32 blok, `K64` 16 blok.
- `arena_byte_len`: blok ölçüsü blokların sayına vurulur, həmişə 4KB-nin tam katəlidir.
- `for_size`: bu ölçüyə sığan ən kiçik dərəcə, sıfır və ya 64 KB-dan yuxarı `None` qaytarır.

`PoolCfg` qaytarış strategiyasını təsvir edir, `new` defolt olaraq səhifə blok arены saxlamır, ardıcıl iki boş zəncirdən sonra qaytarır.

- `with_min_keep_arena` / `min_keep_arena`: hər dərəcə boş olduqda ən azı saxlanacaq səhifə blok arены sayı.
- `with_idle_tick_min` / `idle_tick_min`: neçə ardıcıl boş zəncirdən sonra qaytarışa icazə verilir.

`BufPool` tək nüvə daxilində beş pilləli səhifə blok sahələrini saxlayır; hər səhifə blok sahəsi birbaşa kerndən xəritələnir, blok vəziyyəti `u64` bit xəritəsinə sıxışdırılır: ilk 64 səhifə blok sahəsinin boş yer bitləri kovada daxili saxlanılır, digərləri əlavə bit xəritəsinə qoyulur. Yerləşdirmə və qaytarma daxili isti yollardır; qaytarma zamanı yalnız səhifə blok sahəsi tam dolduqdan sonra boş blok var vəziyyətinə keçəndə boş yer biti yazılır, digər hallarda bit xəritəsinə toxunulmur. Kova vəziyyəti `UnsafeCell`-də saxlanılır; hər əməliyyat eyni çağırma daxilində yalnız bir dəfə müstəqil borc götürülür və dərhal bitir — borc münaqişəsi yaranmır, `RefCell`-ın iş zamanı yoxlaması da ödənmir; `handle_cnt` strukturun ilk sahəsi qoyulur, `Rc` saylayıcısı və ilk kovanın isti sahələri ilə ilk keş sətirini paylaşır; qaytarma yolu əvvəlcə onu oxuyur, sonra boş vəziyyətə toxunub-toxunmamağa qərar verir.

- `new` / `with_cfg` / `cfg`: hovuzu yarat və strategiyanı oxu və ya təyin et.
- `alloc` / `alloc_for`: göstərilən dərəcə və ya ən az sığan ölçü üçün blok qirayə et, ikincisi sıfır və super-böyük ölçülər üçün `None` qaytarır.
- `trim_idle_rss`: artım nanosaniyə oxunuşlarını qəbul et, tam eksponensial ağırlıqlı hərəkətli ortalamayla hündürlük səviyyəsini təxmin et, boş səhifə blok arены əlaqəsini həll et və ya daimi səhifələri yerindəcə at, qaytarılan sayını qaytar.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktiv bloklar, əlaqəli səhifə blok arены və əlaqəli baytların sayı.
- Kopyalama yalnız növbəti sayğacları artırır; son növbəti azad olunduqda, tam boş səhifə blok arены birbaşa əlaqəsi həll olunur, məşğul olanlar son blok qaytarıldıqda öz azad olurlar.
- `ReclaimHook` həyata keçirir, `on_reclaim` `trim_idle_rss`-ə yönləndirir.

`PooledBuf` qirayə edilən yazıla bilən blokdur, ləğv, dondurma və ya token azad edilməsi blok aranya qaytarır.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: görünən uzunluq, blok ölçüsü, dərəcə və uzunluq tənzimi.
- `as_slice` / `as_mut_slice` / `set_len`: görünən baytlar və `unsafe` uzunluq tənzimi.
- `freeze`: görünən baytları `LocalBuf`-a dondur, başlığı xüsusi azad edilmə geriçağrısı olan blok başlığı ilə əvəz et; hovuz növbəti bütövən azad olunduqda belə, son görünüş ləğv olunduqda blok düzgün aranya qaytarılır, boş dəyər birbaşa qaytarılır.
- `IoBuf`, `IoBufMut` və `SetLen` həyata keçirir; token `PooledRaw` tam blok saxlayır.

### Birləşdiricilər

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` və `WriteAtRentExt` bütün uyğun axınlar üçün avtomatik həyata keçirilir, native `impl Future` qaytarır, qutulanmadan.

- `read_exact`: `0..buf_cap()` müddətini doldurur; ilk mərhələdə bufer birbaşa axına verilir, `Slice` əlavə olunmur, doldurulanda qaytarılır, yalnız qismən oxuma və ya `Interrupted` halında davam döngəsinə keçilir; qabiliyyət sıfırsa birbaşa uğur, `u32::MAX`-ı aşdıqda təhvil verməzdən əvvəl rədd edilir; mənbə əvvəl bitirsə `UnexpectedEof`, axın buferi kiçildirsə `InvalidData` qeyd olunur.
- `write_all`: bütün təchiz edilmiş ön qısmı yazır; ilk mərhələ eyni şəkildə birbaşa buferi təhvil verir, bir dəfə yazılanda qaytarılır; qəbuledici heç bir bayt qəbul etmirsə `WriteZero` qeyd olunur.
- `write_vec_all`: `total_len` üzrə bütün vektoru yaz, qismən yazmadan sonra daxili kursor qəbul olunmuş baytları gizlətir, növbəti dövr düzgün mövqedən davam edir.
- `read_exact_at`: `&self` ilə `off`-dan ardıcıl müəyyən oxuma, ofset irəliləyişlə qaldırılır; ofsetlərin cəmi `u64`-dan kənara çıxarsa `BufError::OffsetOverflow`.
- `write_all_at`: `&mut self` ilə eksklüziv müəyyən yazma, eyni növbət üzərində yazma çalxalanmasının qarşısını alır.

Bütün metodlar xəta olduqda bufer xəta ilə birlikdə qaytarılır.

### İdarə olunan kopyalama

`copy_managed` və `copy_managed_pooled` idarə olunan oxucunun hər dəfə qirayə etdiyi pəncərəni yazma tərəfinə yazır, pəncərə əvvəl stonda kopyalanır, sonra `consume` ilə təqaüd etdirilir, sonra yazma təqdim olunur, beləliklə yazma oxucunun halqabufərdən istifadə etmir.

- `copy_managed`: ilk raundda sabit 64 KB başlıqsız `LocalBufMut` vaxtıçıqlığı yerləşdirilir; sonrakı raundlarda `clear`-dən sonra `put_slice` çağırılır.
- `copy_managed_pooled`: ilk dövr pəncərə ölçüsünə görə hovuzdan ən az sığan bloğu götürür, pəncərə böyüdükdə ən çox `K64`-ə qalxır, bütün dərəcələrdən kənara çıxarsa `InvalidInput` xətası; ston bloqu hovuzdan gəlir, uğursuzluq və ya ləğvdə birbaşa qaytarılır.
- İkisi də yazma tərəfinin qəbul etdiyi ümumi bayt sayını qaytarır, sayğac `u64`-dan kənara çıxarsa `InvalidData`.

İkisinin fərqi yalnız ston mənbəyindədir: ilki öz yaddaş blokunu yaradır, ikincisi hovuz bloklarını təkrar istifadə edir.

### İhtiyari bayt növbəti

İhtiyari `bytes` asılılığı aktiv olduqda, `ByteBuf` dəyişməz `Bytes`-i sarğımlayır, `ByteBufMut` `BytesMut`-i sarğımlayır, ikisi də `#[repr(transparent)]`-dır.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, və `Bytes` ilə iki istiqamətdə çevrilmə; `IoBuf` həyata keçirir, token `Bytes`-dir.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` və `SetLen` həyata keçirir, yazıla bilən ünvan tam qabiliyyəti örtür.

### Xəta

`BufError` `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` və `OffsetOverflow { off, delta }` üç variantı var, `io::Error`-ə çevrildikdə hamısı `InvalidInput`-ə yönləndirilir.
