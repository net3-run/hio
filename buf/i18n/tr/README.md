[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio çalışma zamanının bölüntü (buffer) temel katmanı; tek çekirdekli olay döngüsü için hizalı depolama, sıkı görünüm, atomik olmayan yerel sahiplik, sayfa hizalı sayfa bloğu havuzu ve kutulamasız okuma-yazma birleştiricileri sağlar.

Tamamlanabilir okuma-yazma çağrıları, çekirdeğin bölüntüyü tutuğu süre boyunca kullanıcı modunda tek başına işaretçi bırakılamaz; dönüşte bölüntü olduğu gibi geri teslim edilir. `hio_buf` bu kısıtlamaları tiplere döker: adres yaşam döngüsü boyunca kararlıdır, sahiplik bütünüyle devredilip yeniden inşa edilir, başarısızlık veya iptalde hiçbir dağıtım sızıntısı olmaz.

## Öne Çıkan Özellikler

- Devir teslimde takma ad bırakılmaz: belirteç tüm bloğun sahipliğini tutar, çekirdek kullanımı süresince asla asılı referans oluşmaz.
- Adres kararlılığı: satır içi yük, çekirdeğe devredilmeden önce paylaşılan bloğa yükseltilir; belirteç kaldırıldığında işaretçi geçersiz duruma düşmez.
- Sıkı görünüm: ofsetler `u32` ile saklanır, tekrarlı dilimleme ek dağıtım gerektirmez.
- Atomik olmayan sayaç: tek çekirdek içinde sahip sayısı sıradan tamsayılarla sürdürülür, atomik talimatlara gerek kalmaz.
- Havuzlanmış sıfır kopya: dondurma yalnızca sahipliği devreder, blok son görünüm serbest bırakıldığında geri dönür.
- Boşta geri alma: aktif yüksek su seviyesine göre eşlenmenin kaldırılacağı mı yoksa kalıcı sayfanın yerinde atılacağı mı belirlenir.
- Başarısızlıkta bölüntü kaybolmaz: birleştirici hatayı bölüntüyle birlikte geri verir.
- Opsiyonel `bytes`: `Bytes` ve `BytesMut` için sarmalayıcılar sunar.

## Dosya Düzeni

- `src/lib.rs`: modül dışa aktarımı; tüm genel tipler crate kökünden içe aktarılır.
- `src/error.rs`: `BufError` ve `io::Error`'a dönüştürme.
- `src/sys.rs`: özel sistem çağrıları; büyük sayfa ipucu, sayfa bloğu eşleme ve serbest bırakma, kalıcı sayfa atma.
- `src/raw.rs`: `IoPair`, ayrıca opsiyonel `bytes` bağımlılığı altındaki `ByteBuf` ve `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` ve `AlignedBuf`.
- `src/slice.rs`: `Slice` ve okuma-yazma taraflarındaki dilimleme uzantı trait'leri `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` ve belirteçler `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ve `CLASS_CNT`.
- `src/comb.rs`: dört birleştirici trait ve `copy_managed` ile `copy_managed_pooled`.
- `examples/buf_basic.rs`: tam çalıştırılabilir demo.

## Kullanım ve Arayüz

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

Tam çalıştırılabilir demo için [examples/buf_basic.rs](../../examples/buf_basic.rs) adresine bakın.

## Arayüz

### Hizalı Depolama

`AlignedBuf`'un başlangıç adresi `ALIGN_4K` (4096 bayt) hizalıdır, yapı 24 bayt kaplar ve doğrudan okuma-yazma için kullanılır; tüm bloğun dağıtımını tek başına tutar, işler arasında taşınabilir, ancak yazılabilir baytları paylaşmaz.

- `try_with_cap` / `with_cap`: `cap` bayt dağıtır, görünür uzunluk sıfırdır; yerleşim ifade edilemediğinde ilki `BufError::CapOverflow` döndürür, ikincisi doğrudan panik yapar.
- `with_zeroed`: `cap` bayt dağıtır ve sıfırla başlatır, görünür uzunluk kapasiteye eşittir.
- `from_slice`: dağıtır ve `src`'i kopyalar, görünür uzunluk dilim uzunluğuna eşittir.
- `cap` / `len` / `is_empty`: kapasite, görünür uzunluk ve boşluk kontrolü.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: ilk bayt adresi ve görünür ön ek.
- `clear` / `truncate` / `set_len`: tüm baytları gizle, kısalt, görünür uzunluğu ayarla; `set_len` `unsafe`'tır, kapasiteyi aşarsa kapasiteye kısaltır.
- `hint_hugepage`: çekirdekten bu dağıtımı büyük sayfa ile desteklemesini ister; `false` desteklenmediğini, reddedildiğini veya ipucu verilecek bayt olmadığını belirtir.

Boş değer, adresi `ALIGN_4K` olan asılı bir işaretçi kullanır; sıfır uzunluklu dilim hâlâ geçerlidir; `Deref`, `AsRef` ve `AsMut` hepsi görünür ön eği gösterir. `IoBuf` belirteci adres, kapasite ve uzunluktur; `IoBufMut` ayrıca tüm kapasiteyi çekirdeğe devreder.

### Sıkı Görünüm

`Slice<B>`, alt katman bölüntüsü üzerinde `start..end` saklar; iki ofset `u32`'ye sıkıştırılır, `Slice<Vec<u8>>` tam 32 bayttır, tekrar dilimleme ek dağıtım gerektirmez.

- `Slice::new` / `new_mut`: sırasıyla başlatılmış ön ek ve yazılabilir kapasiteye göre aralığı denetler; sınıra aşım `BufError::SliceOutOfBound` döndürür, son ofset `u32`'ye sığmazsa `CapOverflow` döndürür.
- `into_inner` / `as_inner` / `as_inner_mut`: sahibini geri alır veya ödünç verir; son ikisi görünüm dışına çıkar.
- `start` / `end` / `range`: görünümün alt katman bölüntüsündeki mutlak ofsetleri.
- `sub_slice` / `sub_slice_mut` / `flatten`: dilimlemeye devam et veya iki katman görünümü tek katmana birleştir.
- `IoBufExt::try_slice` / `slice`: her salt-okunur bölüntü için görünüm keser; `slice` sınıra aşarsa panik yapar.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: her yazılabilir bölüntü için yazılabilir görünüm keser.

`Slice`, `IoBuf`, `IoBufMut` ve `SetLen` uygular: çözüldüğünde alt adres görünür başlangıca kaydırılır, belirteç tüm bloğun dağıtımını tutar; geri yüklendiğinde belirtece göre aynı görünüm yeniden inşa edilir.

### İki Parçalı Vektör

`IoPair<A, B>`, iki bölüntünün sıralı ikilisidir, alanları açıktır ve tek çağrıda iki parça gönderilir.

- `new` / `into_inner`: iki sahibinin sarılması ve geri alınması.
- `IoVecBuf`: `vec_len` her zaman 2'dir, `total_len` iki başlatılmış uzunluğun toplamıdır, `into_raw_vec` en fazla iki kayıt yazar.
- `IoVecBufMut`: `total_cap` iki kapasitenin toplamıdır, `into_raw_mut_vec` en fazla iki yazılabilir kayıt yazar, `set_vec_len` önce birinci parçayı doldurur, sonra ikincini ayırır.

Birinci bölüntü çözüldüğünde belirteç önce koruyucu (guard) tarafından tutulur; ikincisi çözümlenirken panik olursa koruyucu birinciyi geri yükler — ne sızıntı ne de çifte serbest bırakma.

### Yerel Sahiplik

`LocalBuf` ve `LocalBufMut` yalnızca tek çekirdeğe aittir, referans sayısı `Cell<u32>` içinde tutulur, tipler ne `Send` ne de `Sync` olarak işaretlenmiştir.

`LocalBuf` üç depolama biçimi kullanır: 23 bayt (`INLINE_CAP`) eşiğini aşmayan yükler değerin içinde satır içi tutulur; statik yükler `&'static [u8]` ödünç alır; daha büyük yükler ortak bloklara yerleştirilir. Ortak blokların iki tür başlığı vardır: normal bloklarda 16 baytlık `RcShared` ve yük aynı atamaya gömülür; ayrılmış başlık `DetachedShared` ayrı atanır ve kesin boyutlu bir ham bloğa işaret eder. Yalnızca `LocalBuf`, `Clone` uygulayan türdür: satır içi yük bayt bayt kopyalanır, statik yük paylaşılır, ortak blok referans sayısı bir artırılır.

- `new` / `from_static`: boş değer dağıtım yapmaz, statik yük kopyalanmaz.
- `copy_from_slice`: Yükü satır içi değere veya normal ortak bloğa kopyalar.
- `from_vec`: `INLINE_CAP` eşiğini aşmayan yük satır içi kopyalanır; daha büyük yükler, `Vec`'in yığın atamasını doğrudan devralır, kopyalama veya yeniden atama yapılmaz; boş vektörler normal kopyalama gibi işlenir ve kendi kendine serbest bırakılır.
- `len` / `is_empty` / `as_slice`: görünür baytlar.
- `slice`: satır içi yük yeni bir satır içi değer olarak kopyalanır; statik ve paylaşılan bloklar sıfır kopya ile paylaşılır, paylaşılan blokta önce sayaç artırılır, sonra işaretçi ileri kaydırılır.
- `split_to` / `split_off`: belirtilen konumda görünür baytları ikiye böler; paylaşılan blokta yalnızca referans artırılır ve işaretçi taşınır, satır içi yük yerinde kopyalanır.
- `try_into_mut`: Yalnızca yük normal ortak blok veya ayrılmış başlıklı blok ve `ref_cnt == 1` olduğunda başarılı olur; satır içi, statik, hâlâ başka sahipleri bulunan veya havuzlanmış bloklar olduğu gibi döner. Ayrılmış başlıklı blok, başlığından da ayrılır; orijinal taban adresi ve kapasitesiyle başlıksız yazılabilir bir tampona geri döndürülür. Başarılı olduğunda `len > 0` durumunda `ptr`'dan blok sonuna kadar yazılabilir olur; `len == 0` durumunda önek doğrudan geri kazanılır.

`LocalBuf`'un `IoBuf::into_raw`'ı, boş olmayan satır içi yükü önce paylaşılan bloğa yükseltir; belirteç kaldırıldığında çekirdeğe devredilen adres geçersiz duruma düşmez. Boş satır içi, uzunluğu sıfır olan asılı bir adres döndürür. Belirteç `LocalRaw` orijinal değeri bütünüyle tutar, `from_raw` doğrudan geri alır.

`LocalBufMut`'in satır içi yolu yoktur ve `Clone` uygulamaz: `with_cap`, `cap > 0` iken tam olarak `cap` baytlık başlıksız bir ham blok atar, hiçbir başlık eklenmez; bu yüzden 4 KiB'lik istek doğrudan atayıcının 4 KiB boyut sınıfına isabet eder; `cap == 0` ise `new` ile aynı şekilde atama yapmaz. Yalnızca bu türü yok eden ayrıştırıcı ham bloğu doğrudan serbest bırakır.

- `len` / `cap` / `is_empty` / `remaining_mut`: görünür uzunluk, kapasite, boşluk kontrolü ve kalan yazılabilir alan.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: görünür baytların okuma-yazması ve uzunluk ayarı; `set_len` `unsafe`'tır.
- `clear`: Tüm baytları gizler; tek sahip olduğu durumda blok başındaki boşalan öneği kapasiteye geri sayar; ayrılmış başlıklı blok, başlığından da ayrılır ve başlıksız duruma geri döner.
- `reserve`: Kalan kapasite yeterliyse atama yapılmaz; tek sahip olup tüm blok yeterliyse önek blok başına geri taşınır ve önek geri kazanılır; yoksa yeni bir ham blok atanır, kapasite `len + additional`, `GROW_MIN` (64) ve eski kapasitenin iki katından en büyüğü olarak belirlenir, ardından önek kopyalanır.
- `put_slice` / `put_u8`: önce alan ayarlar, sonra ekler.
- `split_to_frozen` / `freeze`: İlk `at` bayt veya tüm aralık, okunur-yalnızca `LocalBuf` olarak dondurulur; değişken değeriyle aynı bloğu paylaşır ve aralıklar üst üste gelmez; başlıksız bloklar ilk paylaşımda ayrılmış başlık alır, `freeze` ise `INLINE_CAP` eşiğini aşmayan yükleri satır içi kopyalamaya çevirip ham bloğu serbest bırakır.

`LocalMutRaw`, çekirdeğe devredilen belirteçtir; `LocalBufMut`'un `into_raw`'ı görünür ön eği devreder, `into_raw_mut` ise tüm kapasiteyi devreder.

### Sayfa Bloğu Havuzu

`SizeClass` beş kademeli blok büyüklüğüdür, `CLASS_CNT` 5'tir.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` sırasıyla 1, 2, 4, 16 ve 64 KB'dir.
- `block_per_arena`: ilk üç kademede her sayfa bloğu arenasında 64 blok, `K16`'da 32 blok, `K64`'de 16 blok vardır.
- `arena_byte_len`: blok boyutu × blok sayısı, her zaman 4 KB'nin tam katıdır.
- `for_size`: bu boyutu alabilen en küçük kademe; sıfır veya 64 KB üzeri `None` döndürür.

`PoolCfg` geri alma stratejisini tanımlar; `new` varsayılan olarak sayfa bloğu arenasını tutmaz, ardışık iki boş zaman döngüsünden sonra geri alır.

- `with_min_keep_arena` / `min_keep_arena`: her kademe boşta en az tutulacak sayfa bloğu arenasının sayısı.
- `with_idle_tick_min` / `idle_tick_min`: kaç ardışık boş zaman döngüsü sonrası geri almanın izin verileceği eşik.

`BufPool`, tek bir çekirdek içinde beş kademeli sayfa blok bölgesi tutar; her sayfa blok bölgesi doğrudan çekirdekten eşlenir, blok durumları `u64` bit eşlemesine sıkıştırılır: ilk 64 sayfa blok bölgesinin boş bitleri kovada satır içi tutulur, fazlası tamamlayıcı bit eşlemesine taşınır. Atama ve iade satır içi sıcak yollardır; iade sırasında yalnızca bir sayfa blok bölgesi tam dolu durumundan boş blok içermeye geçerse boş bit yazılır, diğer durumlarda bit eşlemesine dokunulmaz. Kova durumu `UnsafeCell` içinde tutulur, her işlem yalnızca aynı çağrı içinde bir kez münhasır ödünç alır ve hemen sonlandırır; ödünç çakışması oluşmaz ve `RefCell`'in çalışma zamanı denetim maliyeti ödenmez; `handle_cnt` yapıda ilk alan olarak konumlandırılmış, `Rc` sayısı ve ilk kovanın sıcak alanlarıyla ilk önbellek satırını paylaşır; iade yolu önce onu okur, ardından boş durumuna dokunulup dokunulmayacağına karar verir.

- `new` / `with_cfg` / `cfg`: havuzu oluşturur ve stratejiyi okur ya da ayarlar.
- `alloc` / `alloc_for`: belirli kademenin veya boyutu alabilen en küçük kademenin bloğunu ödünç verir; ikincisi sıfır ve aşırı büyük boyutlar için `None` döndürür.
- `trim_idle_rss`: artan nanosaniye okumasını alır, tam sayı üstel ağırlıklı hareketli ortalama ile yüksek su seviyesini tahmin eder, boşta sayfa bloğu arenasının eşlemesini kaldırır veya kalıcı sayfayı yerinde atar, geri alınan miktarı döndürür.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktif blok, eşlenmiş sayfa bloğu arenası ve eşlenmiş bayt sayısı.
- Klonlama yalnızca işaretçi sayacını artırır; son işaretc
- `ReclaimHook` uygular; `on_reclaim` çağrısı `trim_idle_rss`'e iletilir.

`PooledBuf`, ödünç verilen yazılabilir bloktur; ayrıştırma, dondurma veya belirteç serbest bırakma bloğu sayfa bloğu arenasına geri döndürür.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: görünür uzunluk, blok boyutu, kademe ve uzunluk ayarı.
- `as_slice` / `as_mut_slice` / `set_len`: görünür baytlar ve `unsafe` uzunluk ayarı.
- `freeze`: görünür baytları `LocalBuf` olarak dondurur, başlığı özel serbest bırakma geri çağrılı olan blok başlığıyla değiştirir; havuz işaretçilerinin tümü serbest bırakılsa bile son görünüm ayrıştırıldığında blok doğru sayfa bloğu arenasına geri döner, boş değer doğrudan iade edilir.
- `IoBuf`, `IoBufMut` ve `SetLen` uygular; belirteç `PooledRaw` tüm bloğu tutar.

### Birleştirici

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ve `WriteAtRentExt` tüm uygun akışlar için otomatik uygulanır, kutulamasız yerel `impl Future` döndürür.

- `read_exact`: `0..buf_cap()` aralığını doldurur; ilk geçişte tamponu doğrudan akışa verir, `Slice` ile sarmalamaz, dolduğunda döner; yalnızca kısmi okuma veya `Interrupted` durumunda devam döngüsüne girilir; kapasite sıfır doğrudan başarılı olur, `u32::MAX`'i aşan istek teslimat öncesi reddedilir; kaynak erken biterse `UnexpectedEof`, akış tamponu küçültürse `InvalidData` raporlanır.
- `write_all`: Tamamı başlatılmış öneği yazar; ilk geçişte de tampon doğrudan teslim edilir, tek seferde yazılıp biterse döner; alıcı tek bayt kabul etmezse `WriteZero` raporlanır.
- `write_vec_all`: `total_len`'e göre tüm vektörü yazar; kısmi yazmada iç imleç kabul edilen baytları gizler, sonraki tur doğru konumdan devam eder.
- `read_exact_at`: `&self` ile `off` konumundan itibaren ardışık konumlandırılmış okuma yapar, ofset ilerledikçe ileri kayar; ofset toplami `u64`'ü aşarsa `BufError::OffsetOverflow` döndürür.
- `write_all_at`: `&mut self` ile tek başına konumlandırılmış yazma yapar, aynı işaretçi üzerindeki yazmalarda iç içe geçmeyi önler.

Yöntemler hata verdiğinde bölüntü hata ile birlikte geri döner.

### Yönetilen Kopyalama

`copy_managed` ve `copy_managed_pooled`, yönetilen okuyucunun her seferinde ödünç verdiği pencereyi yazı ucuna aktarır; pencere önce geçiciye kopyalanır, sonra `consume` ile emekli edilir, ardından yazma devredilir; böylece yazma okuyucunun halka bölüntüsünü ödünç almaz.

- `copy_managed`: İlk turda sabit 64 KB'lık başlıksız bir `LocalBufMut` geçici tampon atanır, sonraki her turda `clear` ardından `put_slice` uygulanır.
- `copy_managed_pooled`: ilk turda pencere boyutuna göre havuzdan en küçük sığan bloğu alır, pencere büyüdükçe en fazla `K64`'e yükselir, tüm kademeleri aşarsa `InvalidInput` döndürür; geçici blok havuzdan gelir, başarısızlık veya iptal durumunda doğrudan iade edilir.
- İkisi de yazı ucunun kabul ettiği toplam baytı döndürür, sayaç `u64`'ü aşarsa `InvalidData` döndürür.

İkilik arasındaki tek fark geçici kaynağıdır: ilki kendi yığın bloğunu oluşturur, ikincisi havuz bloğunu yeniden kullanır.

### Opsiyonel Bayt İşaretçisi

Opsiyonel `bytes` bağımlılığı etkinleştirildiğinde, `ByteBuf` salt-okunur `Bytes`'i saralar, `ByteBufMut` `BytesMut`'u saralar; ikisi de `#[repr(transparent)]`'dir.

- `ByteBuf`: `new`, `into_inner`, `as_inner` ve `Bytes` ile çift yönlü dönüşüm; `IoBuf` uygular, belirteç doğrudan `Bytes`'tır.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` ve `SetLen` uygular, yazılabilir adres tüm kapasiteyi kapsar.

### Hata

`BufError`'un `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ve `OffsetOverflow { off, delta }` olmak üzere üç değişeni vardır; `io::Error`'a dönüştürülürken hepsi `InvalidInput`'a eşlenir.
