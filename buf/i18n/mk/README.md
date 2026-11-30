[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Основниот слој за буфери во извршниот систем на hio, кој за еднojарен циклус на настани нуди порамнето складирање, компактни погледи, неатомски локални сопственици, базен на блокови порамнети по страници, и комбинатори за читање/пишување без пакување.

Комплетионските повици за читање/пишување бараат: додека јадрото го држи буферот, корисничката област не смее да остави ексклузивен покажувач, а по враќањето буферот мора да се предаде непроменет. `hio_buf` ги кодира овие ограничувања во типови: адресите се стабилни во текот на животниот век, сопственоста се предава целинска и потоа се реконструира, а ни неуспехот ни откажувањето не истекуваат алокација.

## Основни карактеристики

- Предавањето не остави алиаси: токенот ја држи целата сопственост, додека јадрото го користи нема висечки референци.
- Стабилни адреси: инлайн товарот се покачува во споделен блок пред предавање на јадрото; поместувањето на токенот не го невалидира покажувачот.
- Компактни погледи: поместувањата се чуваат во `u32`; повторното сечување не алоцира.
- Неатомско бројување: во рамките на еден јадро обичен integer го одржува бројот на сопственици, се заштедуваат атомски наредби.
- Базенски zero-copy: замрзнувањето само ја пренесува сопственоста; блокот се враќа кога последниот поглед се ослободи.
- Празно отстранување: според активното максимално ниво се одлучува дали ќе се отстрани мапата или ќе се отфрат резидентните страни на лице место.
- Неуспехот не го губи буферот: комбинаторот ја враќа грешката заедно со буферот.
- Опционално `bytes`: нуди обвивки за `Bytes` и `BytesMut`.

## Распоред на фајлови

- `src/lib.rs`: извоз на модули, сите јавни типови се увезени од коренот на crate.
- `src/error.rs`: `BufError` и конверзија кон `io::Error`.
- `src/sys.rs`: приватни системски повици, совети за големи страни, мапирање и ослободување на блокови на страни, отфрлање на резидентни страни.
- `src/raw.rs`: `IoPair`, како и `ByteBuf` и `ByteBufMut` под опционалната `bytes` зависност.
- `src/aligned.rs`: `ALIGN_4K` и `AlignedBuf`.
- `src/slice.rs`: `Slice` и карактеристики за проширување на сечување од двете страни на читање/пишување `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` и токени `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` и `CLASS_CNT`.
- `src/comb.rs`: четири карактеристики за комбинатори, како и `copy_managed` и `copy_managed_pooled`.
- `examples/buf_basic.rs`: комплетна изврлива демонстрација.

## Користење и интерфејс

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

Комплетна изврлива демонстрација погледнете во [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Интерфејс

### Порамнето складирање

Почетната адреса на `AlignedBuf` е порамнета според `ALIGN_4K` (4096 бајти), структурата зазема 24 бајти и служи за директно читање/пишување; таа ексклузивно ја држи целата алокација, може да се помести меѓу нишки, но не дели запишуваеки бајти.

- `try_with_cap` / `with_cap`: алоцираат `cap` бајти, видливата должина е нула; кога распоредот не може да се претстави, првиот враќа `BufError::CapOverflow`, вториот директно паникува.
- `with_zeroed`: алоцира `cap` бајти и ги иницира со нула, видливата должина е еднаква на капацитетот.
- `from_slice`: алоцира и копира `src`, видливата должина е еднаква на должината на сечото.
- `cap` / `len` / `is_empty`: капацитет, видлива должина и проверка за празнина.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: адресата на првиот бајт и видливиот предлог.
- `clear` / `truncate` / `set_len`: крие сите бајти, скратува, ја прилагодува видливата должина; `set_len` е `unsafe`, кога надминува капацитет се скратува до капацитетот.
- `hint_hugepage`: бара од јадрото да ја поддржи алокацијата со големи страни, `false` значи неподдржано, одбиено или нема бајти за совет.

Празната вредност користи висечки покажувач со адреса `ALIGN_4K`, сечот со нула должина останува валиден; `Deref`, `AsRef` и `AsMut` сите укажуваат на видливиот предлог. `IoBuf` токенот е адреса, капацитет и должина, `IoBufMut` дополнително му предава на јадрото целиот капацитет.

### Компактни погледи

`Slice<B>` чува `start..end` над основниот буфер, двата поместувања се притиснати во `u32`, `Slice<Vec<u8>>` зазема точно 32 бајти, повторното сечување не алоцира.

- `Slice::new` / `new_mut`: поединечно проверуваат опсег според иницијализиран предлог и запишуван капацитет; надвор од опсегот враќа `BufError::SliceOutOfBound`, кога крајниот поместувач не влегува во `u32` враќа `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: земање назад или позајмување на сопственикот, последните два излегуваат од погледот.
- `start` / `end` / `range`: апсолутни поместувања на погледот во основниот буфер.
- `sub_slice` / `sub_slice_mut` / `flatten`: продолжи сечување, или спои два нивоа погледи во едно.
- `IoBufExt::try_slice` / `slice`: за секој буфер само за читање сече поглед, `slice` паникува кога е надвор од опсег.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: за секој запишуван буфер сече запишуван поглед.

`Slice` имплементира `IoBuf`, `IoBufMut` и `SetLen`: при декомпозиција, основната адреса се поместува кон видливата почетна точка, токенот ја држи целата алокација, при рестаурација се реконструира истиот поглед според токенот.

### Двoсeкоjн вeктoр

`IoPair<A, B>` е двојка на два буфери, полјата се јавни, со еден повик се поднесуваат два дела.

- `new` / `into_inner`: пакување и земање назад на двајте сопственици.
- `IoVecBuf`: `vec_len` е секогаш 2, `total_len` е збир на иницијализираните должини на двете, `into_raw_vec` пишува до две ставки.
- `IoVecBufMut`: `total_cap` е збир на двете капацитети, `into_raw_mut_vec` пишува до две запишуваеки ставки, `set_vec_len` прво го полни првиот дел па алоцира во вториот.

По декомпозицијата на првиот буфер, прво чуварот го држи токенот, кога вториот декомпозирање паникува чуварот го враќа првиот, ниту истекување ниту двојно ослободување.

### Локален сопственик

`LocalBuf` и `LocalBufMut` припаѓаат само на еден јадро, референтниот број е во `Cell<u32>`, типот е обележан како ни `Send` ни `Sync`.

`LocalBuf` има три начини на чување: оптовар од не повеќе од 23 бајта (`INLINE_CAP`) се чува внатре во вредноста; статички оптовари позајмуваат `&'static [u8]`; поголемите оптовари се чуваат во споделен блок. Споделениот блок има два вида глави: обичниот блок чува 16-бајтен `RcShared` и оптоворот во иста алокација, одвоената глава `DetachedShared` се алокира посебно и покажува кон блок со точна големина, без глава. Само `LocalBuf` ја имплементира `Clone`: инлајн оптоворот се копира бајта по бајт, статичкиот оптовар се споделува, кај споделениот блок се зголемува бројачот за еден.

- `new` / `from_static`: празна вредност не алоцира, статичен товар не се копира.
- `copy_from_slice`: го копира оптоворот во инлајн вредност или во обичен споделен блок.
- `from_vec`: оптовори од не повеќе од `INLINE_CAP` се копираат инлајн; поголемите оптовари директно ја преземаат калопската алокација на `Vec`, без копирање и без реалокација; празниот вектор се третира како обично копирање и се ослободува сам.
- `len` / `is_empty` / `as_slice`: видливи бајти.
- `slice`: инлайн товарот се копира во нова инлайн вредност; статичниот и споделениот блок се споделуваат без копирање, споделениот блок прво се зголемува за еден па се поместува покажувачот напред.
- `split_to` / `split_off`: на наведена позиција ги дели видливите бајти на два дела, споделениот блок само ги зголемува референците и ги поместува покажувачите, инлайн товарот се копира на лице место.
- `try_into_mut`: успева само кога опворот е обичен споделен блок или одвоен главен блок и `ref_cnt == 1`; инлајн, статички, кога постојат други сопственици, и пулски блокови се вратени непроменети. Одвоениот главен блок се одвојува и од главата, се враќа во безглавен записувачки пуфер со оригинална основна адреса и капацитет. Кога успева, за `len > 0` од `ptr` до крајот на блокот е записувачки, за `len == 0` префиксот се отфрла директно.

`IoBuf::into_raw` на `LocalBuf` прво го покачува не-празниот инлайн товар во споделен блок, поместувањето на токенот не ја невалидира адресата предадена на јадрото; празен инлайн враќа висечка адреса со нула должина. Токенот `LocalRaw` целосно ја држи оригиналната вредност, `from_raw` директно ја зема назад.

`LocalBufMut` нема инлајн пат и не ја имплементира `Clone`: `with_cap` кога `cap > 0` директно алокира точно `cap` бајта безглавен сиров блок, без никаква глава, па барање од 4 KiB точно погодува 4 KiB класа на големина на алокаторот; `cap == 0` не алокира, како и `new`. Деструкторот на единствениот сопственик директно го ослободува сириов блок.

- `len` / `cap` / `is_empty` / `remaining_mut`: видлива должина, капацитет, проверка за празнина и преостанати запишувања.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: читање/пишување на видливи бајти и прилагодување на должина, `set_len` е `unsafe`.
- `clear`: ги крие сите бајти и, кога е единствен сопственик, го враќа предниот ослободен префикс во капацитетот; одвоениот главен блок се одвојува и од главата и се враќа во безглавна состојба.
- `reserve`: кога преостанатиот капацитет е доволен, не алокира; ако е единствен сопственик и целиот блок е доволен, го поместува префиксот назад на почетокот на блокот и го слободува претходниот префикс; во спротивно алокира нов сиров блок, капацитетот е максимумот од `len + additional`, `GROW_MIN` (64) и двојно од стариот капацитет, потоа го копира префиксот.
- `put_slice` / `put_u8`: прво обезбедува простор па додава.
- `split_to_frozen` / `freeze`: ги замрзнува првите `at` бајта или целиот опсег во само-за-читање `LocalBuf`, делат истиот блок со променливата вредност и опсозите не се преклопуваат; безглавниот блок при прво споделување добива одвоена глава, `freeze` за оптовори од не повеќе од `INLINE_CAP` преминува на инлајн копирање и ослободување на сириов блок.

`LocalMutRaw` е токенот предаден на јадрото; `into_raw` на `LocalBufMut` го предава видливиот предлог, `into_raw_mut` го предава целиот капацитет.

### Базен на блокови на страни

`SizeClass` е пет степени на големина на блокови, `CLASS_CNT` е 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` е 1, 2, 4, 16 и 64 KB соодветно.
- `block_per_arena`: првите три степени имаат 64 блокови по аerea, `K16` има 32, `K64` има 16.
- `arena_byte_len`: големина на блокот помножена со бројот на блокови, секогаш е целосен множител на 4KB.
- `for_size`: минималниот степен што може да ја смести дадената големина, нула или над 64 KB враќа `None`.

`PoolCfg` ја опишува стратегијата за отстранување, `new` по подразбирање не задржува аerea на блокови, отстранува дури по две последователни празни циклуси.

- `with_min_keep_arena` / `min_keep_arena`: минималниот број на аerei на блокови што се задржуваат по степен кога е празно.
- `with_idle_tick_min` / `idle_tick_min`: колку последователни празни циклуси пред да се дозволи отстранување.

`BufPool` во рамките на едно јадро држи пет нивоа на странични блокови, секој страничен блок се мапира директно од кернетот, состојбата на блоковите се притиска во `u64` бит-мапа: првите 64 странични блокови имаат достапни битови инлајн во кочањето, поголемиот број оди во дополнителна бит-мапа. Алокацијата и враќањето се инлајн топли патеки; при враќање, само кога страничниот блок преминува од целосно полн во има-слободно се пишува достапниот бит, во сите други случаи бит-мапата не се допира. Состојбата на кочањото е во `UnsafeCell`, секоја операција зема една изолки позајмање во истото повикување и веднаш го завршува, нема конфликти на позајмања и нема runtime проверка на `RefCell`; `handle_cnt` е првото поле на структурата, споделува прва кеш линија со `Rc` бројачот и горещото прво поле на првото кочање, патот на враќање прво го чита тоа, потоа одлучува дали да се допрате слободните состојби.

- `new` / `with_cfg` / `cfg`: креирање базен и читање или поставување на стратегијата.
- `alloc` / `alloc_for`: позајмување блок од даден степен или минимална сместувајќа големина, вториот за нула и над-големи димензии враќа `None`.
- `trim_idle_rss`: прима монотона наносекундна вредност, со целосен индексиски поврзана подвижна средина го проценува максималното ниво, ја отстранува мапата на празни аerei или ги отфрла резидентните страни на лице место, враќа број на отстранети.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: активни блокови, мапирани аerei на блокови и мапирани бајти.
- Клонирањето само го зголемува бројот на рачки; кога последната рака се ослободи, целосно празната аerea се отстранува директно, заетата аerea се ослободува кога последниот блок се врати.
- Имплементира `ReclaimHook`, `on_reclaim` напредува кон `trim_idle_rss`.

`PooledBuf` е позајмен запишуван блок, декомпозиција, замрзнување или ослободување на токен го враќа блокот во аереата на блокови.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: видлива должина, големина на блокот, степен и прилагодување на должина.
- `as_slice` / `as_mut_slice` / `set_len`: видливи бајти и `unsafe` прилагодување на должина.
- `freeze`: ги замрзнува видливите бајти во `LocalBuf`, заглавието се менува на блок со прилагодлива повика за ослободување; дури кога сите рачки на базенот се ослободени, кога последниот поглед се декомпозира блокот сепак се враќа во точната аerea на блокови, празна вредност се враќа директно.
- Имплементира `IoBuf`, `IoBufMut` и `SetLen`; токенот `PooledRaw` го држи целиот блок.

### Комбинатори

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` и `WriteAtRentExt` се автоматски имплементирани за сите соодветни стримови, враќаат нативен `impl Future`, без пакување.

- `read_exact`: го полни `0..buf_cap()`; првата патиња директно му ја дава буферот на потокот, без `Slice`, кога сеполни веднаш се враќа, само делумно читање или `Interrupted` влегува во циклус на продолжување; капацитет нула директно успева, над `u32::MAX` се одбива пред испорака; изворот завршува рано — `UnexpectedEof`, потокот го намалува буферот — `InvalidData`.
- `write_all`: го пишува целиот иницијализиран префикс; првата патиња исто така директно го испоракува буферот, кога се запише едноставно се враќа; примачот не прифаќа ниту еден бајт — `WriteZero`.
- `write_vec_all`: го пишува целиот вектор според `total_len`, по делумно пишување внатрешниот курсор ги скрива прифатените бајти, следниот круг продолжува од точната позиција.
- `read_exact_at`: со `&self` чита секвенционално лоцирано од `off`, поместувањето се преместува со напредокот; збирот на поместувања над `u64` дава `BufError::OffsetOverflow`.
- `write_all_at`: со `&mut self` ексклузивно лоцирано пишување, избегнувајќи се пресечење на пишувања на истата рака.

Кога секоја метода дава грешка, буферот се враќа заедно со грешката.

### Управувани копирање

`copy_managed` и `copy_managed_pooled` го пишуваат секој позајмен прозорец на управуваниот читач во излезната страна, прозорецот прво се копира во привремено, па се `consume` повлакува, и тогаш се предава пишувањето, затоа пишувањето не го позајмува кружниот буфер на читачот.

- `copy_managed`: првиот круг алокира фиксен 64 KB безглавен `LocalBufMut` за привремено чување, потоа секој круг по `clear` го користи `put_slice`.
- `copy_managed_pooled`: првиот круг зема минимален блок од базенот според големината на прозорецот, кога прозорецот расте до `K64`, над сите степени дава `InvalidInput`; привремениот блок доаѓа од базенот, при неуспех или откажување се враќа директно.
- Двата враќаат вкупен број на бајти што излезната страна ги прифати, бројот над `u64` дава `InvalidData`.

Разликата меѓу двете е само изворот на привременото: првиот сам алоцира крсташки блок, вториот повторно користи блок од базенот.

### Опционални рачки за бајти

Кога опционалната `bytes` зависност е активирана, `ByteBuf` го завитлува неизменливиот `Bytes`, `ByteBufMut` го завитлува `BytesMut`, двата се `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, и двонасочна конверзија со `Bytes`; имплементира `IoBuf`, токенот е `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; имплементира `IoBuf`, `IoBufMut` и `SetLen`, запишуваната адреса покрива целиот капацитет.

### Грешки

`BufError` има три варијанти `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` и `OffsetOverflow { off, delta }`, при конверзија во `io::Error` сите се мапираат кон `InvalidInput`.
