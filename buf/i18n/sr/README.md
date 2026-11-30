[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Основни слој буфера hio рантајма, који догађајном циклусу једног језгра пружа поравнато складиштење, компактне прегледе, неатомске локалне власнике, басен страничних блокова поравнатих по страницам и комбинаторе за читање/писање без паковања.

У комплетним позивима за читање/писање, док кернел држи буфер, кориснички ниво не сме оставити ексклузивни показивач; након повратка буфер се враћа непромењен. `hio_buf` зацвршћава ова ограничења у типове: адреса је стабилна током целог живота, власништво се предаје у целини и поново гради, ни неуспех ни поништавање не губе алокацију.

## Основне карактеристике

- Предаја не оставља алијасе: токен држи власништво над целом алокацијом; током употребе кернела не постоје сусувене референце.
- Стабилне адресе: уграђено оптерећење се подиже у дељени блок пре предаје кернелу; уклањање токена не неважира показивач.
- Компактни прегледи: помераји се чувају у `u32`; поновно сецење више не алоцира.
- Неатомско бројање: у једном језгру обичан цео број одржава број власника, уштеђену су атомске инструкције.
- Басен без копирања: замрзавање само преноси власништво; блок се враћа када се ослободи последњи преглед.
- Откривање слободног: активни високи водомер одређује да ли се уклања мапирање или се трајне странице одбацују на лицу места.
- Грешка не губи буфер: комбинатор враћа грешку и буфер заједно.
- Опционални `bytes`: обезбеђује обвивке за `Bytes` и `BytesMut`.

## Распоред датотека

- `src/lib.rs`: извоз модулa; сви јавни типови се уводе из корена крејта.
- `src/error.rs`: `BufError` и конверзија у `io::Error`.
- `src/sys.rs`: приватни системски позиви; упутство за велике странице, мапирање и ослобађање страничних блокова, одбацување трајних страница.
- `src/raw.rs`: `IoPair`, као и `ByteBuf` и `ByteBufMut` под опционалном `bytes` зависношћу.
- `src/aligned.rs`: `ALIGN_4K` и `AlignedBuf`.
- `src/slice.rs`: `Slice` и проширивајући трагови `IoBufExt` и `IoBufMutExt` на страни читања и писања.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` и токени `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` и `CLASS_CNT`.
- `src/comb.rs`: четири трагова комбинатора, као и `copy_managed` и `copy_managed_pooled`.
- `examples/buf_basic.rs`: комплетна покренута демонстрација.

## Корисћење и интерфејс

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

Комплетна покренута демонстрација погледајте [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Интерфејс

### Поравнато складиштење

Почетна адреса `AlignedBuf` је поравната на `ALIGN_4K` (4096 бајта); структура заузима 24 бајта и служи за директно читање/писање; има ексклузивно власништво над целом алокацијом, може се преметати преко нити, али се не деле одписиви бајти.

- `try_with_cap` / `with_cap`: алоцира `cap` бајта, видљива дужина је нула; када распоред не може да се израци, први враћа `BufError::CapOverflow`, други директно паникује.
- `with_zeroed`: алоцира `cap` бајта и нулира; видљива дужина је једнака капацитету.
- `from_slice`: алоцира и копира `src`; видљива дужина је једнака дужини сечења.
- `cap` / `len` / `is_empty`: капацитет, видљива дужина и провера празности.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: адреса првог бајта и видљиви префикс.
- `clear` / `truncate` / `set_len`: сакривање свих бајтова, сечење, подешавање видљиве дужине; `set_len` је `unsafe`, када премашује капацитет сече до капацитета.
- `hint_hugepage`: тражи од кернела да велике странице подрже ову алокацију; `false` значи да није подржано, одбијено или нема бајтова за упутство.

Празна вредност користи сусувену адресу на `ALIGN_4K`; сечења дужине нула и даље су легитимна; `Deref`, `AsRef` и `AsMut` упућују на видљиви префикс. `IoBuf` токен је адреса, капацитет и дужина; `IoBufMut` додатно предаје цео капацитет кернелу.

### Компактни прегледи

`Slice<B>` чува `start..end` изнад основног буфера; два помераја су стиснута у `u32`, `Slice<Vec<u8>>` је тачно 32 бајта; поновно сецење не алоцира.

- `Slice::new` / `new_mut`: провера домета по иницијализованом префиксу и одписивом капацитету; иза домета враћа `BufError::SliceOutOfBound`, када крајњи померај не стање у `u32` враћа `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: преузми или позајми власника; последња два излазе из прегледа.
- `start` / `end` / `range`: апсолутни помераји прегледа у основном буферу.
- `sub_slice` / `sub_slice_mut` / `flatten`: настави сецење или споји два нивоа прегледа у један.
- `IoBufExt::try_slice` / `slice`: за сваки само-читан буфер исече преглед; `slice` паникује при излазу из домета.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: за сваки одписив буфер исече одписив преглед.

`Slice` реализује `IoBuf`, `IoBufMut` и `SetLen`: при распакувању се основна адреса помера на почетак видљивог; токен држи целу алокацију; при вратењу се исти преглед поново гради из токена.

### Двоструки вектор

`IoPair<A, B>` је двојка два буфера; поља су јавна, једним позивом предају се два сегмента.

- `new` / `into_inner`: обвивка и преузимање два власника.
- `IoVecBuf`: `vec_len` је увек 2, `total_len` је збир дужина два иницијализована; `into_raw_vec` пише највише два елемента.
- `IoVecBufMut`: `total_cap` је збир два капацитета; `into_raw_mut_vec` пише највише два одписива елемента; `set_vec_len` прве пуни први сегмент, а затим алоцира други.

После распаковања првог буфера, стражар држи први токен; када друго распакување паникује, стражар враћа први — ни не губи, ни двоструко не ослобађа.

### Локални власник

`LocalBuf` и `LocalBufMut` припадају само једном језгру; референтни број је у `Cell<u32>`; типови су обележени ни као `Send` ни као `Sync`.

`LocalBuf` има три начина складиштења: оптерећења дужине до 23 бајта (`INLINE_CAP`) смештају се унутар вредности; статичка оптерећења позајмљују `&'static [u8]`; већа оптерећења иду у дељене блокове. Дељени блокови имају две врсте заглавља: обичан блок држи 16 бајтова `RcShared` и оптерећење у истој алокацији, одвојено заглавље `DetachedShared` алокира се одвојено и указује на сирови блок тачне величине. Само `LocalBuf` реализује `Clone`: уграђена оптерећења се копирају бајт по бајт, статичка се деле, за дељене блокове се повећава бројач.

- `new` / `from_static`: празна вредност не алоцира; статичко оптерећење се не копира.
- `copy_from_slice`: копира оптерећење у уграђену вредност или обичан дељени блок.
- `from_vec`: оптерећења дужине до `INLINE_CAP` се копирају уграђено; већа оптерећења директно преузимају хеп алокацију `Vec`-а, без копирања и поновне алокације; празни вектори се третирају као обично копирање и самостално се ослобађају.
- `len` / `is_empty` / `as_slice`: видљиви бајтови.
- `slice`: уграђено оптерећење се копира у нову уграђену вредност; статичко и дељени блок деле се без копирања; дељени блок се прво инкрементира, па се показивач напредује.
- `split_to` / `split_off`: на наведеном положају подели видљиве бајтове на два; дељени блок само инкрементира референцу и помера показивач; уграђено оптерећење се копира на лицу места.
- `try_into_mut`: успева само када је оптерећење обичан дељени блок или одвојено заглавље и `ref_cnt == 1`; уграђена, статичка, она која имају још власника и базени блокови се враћају непромењени. Одвојено заглавље се истовремено одваја, враћајући у писив блок без заглавља са изворном базном адресом и капацитетом. Успех, `len > 0`, све од `ptr` до краја блока је писиво; `len == 0`, префикс се директно опозире.

`IoBuf::into_raw` за `LocalBuf` подиже непразно уграђено оптерећење у дељени блок; уклањање токена не неважира адресу предаћу KERNELU; празно уграђено враћа сусувену адресу дужине нула. Токен `LocalRaw` у целости држи оригиналну вредност; `from_raw` директно преузима.

`LocalBufMut` нема уграђени пут и не реализује `Clone`: `with_cap` када је `cap > 0` директно алокира сирови блок без заглавља тачно `cap` бајтова, без било каквог заглавља, па зашт 4 KiB захтев тачно погађа 4 KiB класу величине алокатора; `cap == 0` не алокира ништа, као `new`. Искључиво разарање директно ослобађа сирови блок.

- `len` / `cap` / `is_empty` / `remaining_mut`: видљива дужина, капацитет, провера празности и преостало одписиво.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: читање/писање видљивих бајтова и подешавање дужине; `set_len` је `unsafe`.
- `clear`: сакрива све бајтове и, када је једини власник, ослобођени префикс на почетку блока се враћа капацитету; одвојено заглавље се истовремено одваја, враћајући у стање без заглавља.
- `reserve`: не алокира када је преостали капацитет довољан; када је једини власник и цео блок је довољан, префикс се враћа на почетак блока и опозире се; иначе се алокира нови сирови блок, капацитет узима максимум од `len + additional`, `GROW_MIN` (64) и дуплог старог капацитета, па се копира префикс.
- `put_slice` / `put_u8`: прво обезбеди простор, па додати.
- `split_to_frozen` / `freeze`: замрзава првих `at` бајтова или цео сегмент у само-читан `LocalBuf`, делећи исти блок са променљивом вредношћу уз непреклапајуће опсеге; блок без заглавља добија одвојено заглавље при првом дељењу, `freeze` за оптерећења до `INLINE_CAP` прелази на уграђено копирање и ослобађа сирови блок.

`LocalMutRaw` је токен за KERNEЛ; `into_raw` за `LocalBufMut` предаје његов видљиви префикс; `into_raw_mut` предаје цео капацитет.

### Басен страничних блокова

`SizeClass` је пет класа величина блокова; `CLASS_CNT` је 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` је 1, 2, 4, 16 и 64 KB.
- `block_per_arena`: прве три класе по 64 блока по страничној области; `K16` 32 блока; `K64` 16 блокова.
- `arena_byte_len`: величина блока пут број блокова; увек цео множилац 4 KB.
- `for_size`: најмања класа која смести тај размер; нула или преко 64 KB враћа `None`.

`PoolCfg` описује политику опоравка; `new` по основи не задржава страничне области; опоравак тек после два узастопна слободна такта.

- `with_min_keep_arena` / `min_keep_arena`: најмањи број страничних области по класи који се задржава када је слободно.
- `with_idle_tick_min` / `idle_tick_min`: колико узастопних слободних тактова пре опоравка.

`BufPool` у једном језгру држи пет нивоа региона блокова страница, сваки регион блокова страница је директно мапиран из кернела, стање блокова је паковано у `u64` бит-мапу: доступни битови првих 64 региона блокова страница уграђени су у кош, више иде у допунску бит-мапу. Алокација и враћање су уграђени топли путеви; при враћању само када регион блокова страница пређе из потпуно пуног у стање са слободним блоковима пише доступни бит, у осталим случајевима не додирује бит-мапу. Стање кошова је у `UnsafeCell`-у, свака операција узима искључиву позајмицу једном у истом позиву и одмах завршава, па не долази до конфликата позајмица ни не плаћа `RefCell`-ове runtime провере; `handle_cnt` је у првом пољу структуре, дели прву кеш линију са `Rc` бројачем и топлим пољима првог коша, пут враћања прво чита њега, па одлучује да ли да додирне стање слободног.

- `new` / `with_cfg` / `cfg`: креира басен и чита или поставља политику.
- `alloc` / `alloc_for`: позајми блок наведеног класса или најмањег класса који смести; други за нулу и превелике размере враћа `None`.
- `trim_idle_rss`: прима монотону меру у наносекундама; по експоненцијалном просеку са цело-бројним тежинама проценује високи водомер; уклања мапирање слободних страничних области или одбацује трајне странице на лицу места; враћа број опорављених.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: активни блокови, мапиране страничне области и мапирани бајтови.
- Клоновање само инкрементира број рука; када се ослободи последња рука, потпуно слободне страничне области одмах се одмапирају; заузете страничне области саме се ослобађају када се врати последњи блок.
- Реализује `ReclaimHook`; `on_reclaim` упрећује у `trim_idle_rss`.

`PooledBuf` је позајмљен одписив блок; деструкција, замрзавање или ослобађање токена враћа блок страничној области.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: видљива дужина, величина блока, класа и подешавање дужине.
- `as_slice` / `as_mut_slice` / `set_len`: видљиви бајтови и `unsafe` подешавање дужине.
- `freeze`: замрзне видљиве бајтове у `LocalBuf`; заглавље се замењује блок-заглављем са наведеном повратном функцијом; чак и када се ослобе све руке басена, при деструкцији последњег прегледа блок се враћа у исправну страничну област; празна вредност се директно враћа.
- Реализује `IoBuf`, `IoBufMut` и `SetLen`; токен `PooledRaw` држи цели блок.

### Комбинатори

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` и `WriteAtRentExt` се аутоматски реализирају за све одговарајуће токове; враћају нативне `impl Future`, без паковања.

- `read_exact`: испуњава `0..buf_cap()`; први пролаз директно предаје буфер стрими, без завијања у `Slice`, испуни и врати, само делимично читање или `Interrupted` улази у циклус наставка; нула капацитета директно успее, преко `u32::MAX` одбацује се пре предаје; извор који прекине рано пријави `UnexpectedEof`, стрим који смањи буфер пријави `InvalidData`.
- `write_all`: изапише цео иницијализовани префикс; први пролаз такође директно предаје буфер, једним потезом се изапише и врати; примар који не прихвати ниједан бајт пријави `WriteZero`.
- `write_vec_all`: по `total_len` упише цео вектор; након делумног уписа интерни курсор сакрива прихваћене бајтове; следећи круг наставља са исправног положаја.
- `read_exact_at`: са `&self` чита последователно на позицији од `off`; померај се напредује са прогресом; збирање помераја изнад `u64` шаље `BufError::OffsetOverflow`.
- `write_all_at`: са `&mut self` ексклузивно позиционо писње, избегавајући преклапање писања на истом руци.

Свака метода при грешци враћа буфер заједно са грешком.

### Управљано копирање

`copy_managed` и `copy_managed_pooled` пишу прозор коју управљани чилац сваки пут позајми, у крај писања; прозор се прво копира у привремени, па `consume` одмире, па тек потом предаје писање; писање не позајмљује прстенити буфер чилаца.

- `copy_managed`: прва рунда алокира фиксни сирови `LocalBufMut` буфер од 64 KB без заглавља, након тога свака следећа рунда `clear` па `put_slice`.
- `copy_managed_pooled`: први круг из басена узми најмањи блок који смести размер прозора; када прозор расте, највише до `K64`; преко свих класа шаље `InvalidInput`; привремени блок долази из басена; неуспех или поништавање га директно враћа.
- Обоја враћају укупан број бајтова које крај писања прихватио; број преко `u64` шаље `InvalidData`.

Разлика је само у извору привременог: први прави сопствени хип блок; други поново користи блок басена.

### Опционални бајтовски руке

Када је укључена опционална `bytes` зависност, `ByteBuf` обвива неизмењив `Bytes`, `ByteBufMut` обвива `BytesMut`; оба су `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner` и двосмерна конверзија са `Bytes`; реализује `IoBuf`; токен је `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; реализује `IoBuf`, `IoBufMut` и `SetLen`; одписива адреса покрива цео капацитет.

### Грешке

`BufError` има три варијанте: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` и `OffsetOverflow { off, delta }`; при конверзији у `io::Error` све се мапирају у `InvalidInput`.
