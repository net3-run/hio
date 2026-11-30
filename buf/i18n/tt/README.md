[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio runtime өчен буфер нигез катламы, бер үзәкле вакыйга циклы өчен сызыклы саклау, тыгыз күренмә, атомиксыз урынылык эяләтү, бәт сызыклы бәт блок пулы һәм җыелыштырмасыз укыу-язу комбинаторлары.

Таматап укыу-язу чакырулары kernel буферне тоту вакытында коллалычы тарәясе эксклюзив указатель калдыра алмый, кайткач буфер иркен бирелгәнче тапшырылырга тиеш. `hio_buf` бу чикләүләрне типларга ныгыта: адрес җомгалу циклы эчендә тотрыклы, эяләтү тулысынча тапшырыла һәм яңадан төзелә, уңышсызлык яки баш тарту очагында аллокация югалмый.

## Нигезле үзенчәлекләр

- Тапшыруда алиас калмый: токен тулы блок эяләтүен тотып тора, kernel куллану вакытында аскыручы чыгарма юк.
- Адрес тотрыклы: инлайн йөк kernel-га тапшырылганчы уртак блокка күтәрелә, токенне алып китү указательне бозмый.
- Тыгыз күренмә: офслар `u32` белән саклана, кабат кисү яңадан аллокациятми.
- Атомиксыз санау: бер үзәк эчендә гади сан белән эяләтүчәнләр саны тотыла, атомик команда кирәкми.
- Пулы нуль көчәрү: катыту бары тик эяләтүне тапшыра, блок соңгы күренмә азартылганда кайтарыла.
- Бошлыкта азарту: актив югары сәвәр буенча картауны баш тарту яки урынында торучы битне ыргайту билгеләнә.
- Уңышсызлык буферны югалтмый: комбинатор хата белән бергә буферне кайтарып бирә.
- Ихтималы `bytes`: `Bytes` һәм `BytesMut` өчен бәйләүләр.

## Файл үзәге

- `src/lib.rs`: модуль экспорты, барлык җәмәгатьле типлар crate тамырыннан кертелә.
- `src/error.rs`: `BufError` һәм `io::Error`-га әйләнерү.
- `src/sys.rs`: приват системалар чакыру, зур бит күрсәтү, бит блок картауы һәм азартуы, торучы битне ыргайту.
- `src/raw.rs`: `IoPair`, шулай ук ихтималы `bytes` тәүләнеше астындагы `ByteBuf` һәм `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` һәм `AlignedBuf`.
- `src/slice.rs`: `Slice` һәм укыу-язу якларындагы кисү киңәйтүчәлекләре `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` һәм токеннар `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` һәм `CLASS_CNT`.
- `src/comb.rs`: дүрт комбинатор киңәйтүчәлеге, шулай ук `copy_managed` һәм `copy_managed_pooled`.
- `examples/buf_basic.rs`: тулы эшләүче демонстрация.

## Куллану һәм интерфейс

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

Тулы эшләүче демонстрация [examples/buf_basic.rs](../../examples/buf_basic.rs) күреге.

## Интерфейс

### Сызыклы саклау

`AlignedBuf` башлангыч адресы `ALIGN_4K` (4096 байт) буенча сызылган, структура 24 байтны били, туры укыу-язу өчен кулланыла; ул тулы блок аллокациясен эксклюзив тотып тора, тредлар аша күчерергә мөмкин, ләкин язучы байтларны уртакләштерми.

- `try_with_cap` / `with_cap`: `cap` байт аллокацияли, күренмә озынлыгы нуль; раскладка буе аңлатып булмаганда беренчесе `BufError::CapOverflow` кайтара, икенчесе турыдан-туры паника ясый.
- `with_zeroed`: `cap` байт аллокацияли һәм нуль инициализацияли, күренмә озынлык кыйммәткә тигез.
- `from_slice`: аллокацияли һәм `src` көчәрә, күренмә озынлык катлам озынлыгына тигез.
- `cap` / `len` / `is_empty`: кыйммәт, күренмә озынлык һәм бушлык тикшәре.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: беренче байт адресы һәм күренмә алмалы.
- `clear` / `truncate` / `set_len`: барлык байтларны яшерү, кисү, күренмә озынлыкны үзгәртү; `set_len` — `unsafe`, кыйммәттән арту очагында кыйммәткә киселә.
- `hint_hugepage`: kernel-га зур бит белән бу аллокацияне тотуны сорау, `false` — тулыштырылмаган, рәхмәт ителмәгән яки күрсәтергә байт юк дигәнне аңлата.

Буш кыйммәт `ALIGN_4K` адреслы аскыручы указатель куллана, нуль озынлыклы катлам әлегә дә законлы; `Deref`, `AsRef` һәм `AsMut` барысы да күренмә алмалыга күрсәтә. `IoBuf` токен — адрес, кыйммәт һәм озынлык, `IoBufMut` өстәвенә тулы кыйммәтне kernel-га тапшыра.

### Тыгыз күренмә

`Slice<B>` аскы буфер өстендә `start..end` саклый, ике офсл `u32`-гә сыгылган, `Slice<Vec<u8>>` төгәл 32 байт, тагын кисү аллокациятми.

- `Slice::new` / `new_mut`: аерым-аерым инициализацияләнгән алмалы һәм язучы кыйммәт буенча диапазон тикшерә; чиктән арту `BufError::SliceOutOfBound` кайтара, ахыр офсы `u32`-гә сыймаса `CapOverflow` кайтара.
- `into_inner` / `as_inner` / `as_inner_mut`: эяләтүчәнен кайтару яки алышу, соңгы икесе күренмәнән чыга.
- `start` / `end` / `range`: аскы буфер эчендәге күренмәнең абсолют офслары.
- `sub_slice` / `sub_slice_mut` / `flatten`: тагын кисү, яки ике катлам күренмәне бер катламга берләштерү.
- `IoBufExt::try_slice` / `slice`: һәр укырга-күзәтү буферыннан күренмә кисә, `slice` чиктән арту вакытында паника ясый.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: һәр язучы буфердан язучы күренмә кисә.

`Slice` `IoBuf`, `IoBufMut` һәм `SetLen` үтәли: таркату очагында аскы адресны күренмә башына күчерә, токен тулы блок аллокациясен тотып тора, торгызу очагында токен буенча шул ук күренмәне яңадан төзи.

### Ике сегментлы вектор

`IoPair<A, B>` — ике буферның ике элементлы пары, кырлар җәмәгатьле, бер чакыру белән ике сегментны бирергә мөмкин.

- `new` / `into_inner`: ике эяләтүчәнгә бәйләү һәм кайтару.
- `IoVecBuf`: `vec_len` һәрвакыт 2, `total_len` — ике инициализацияләнгән озынлыкның суммасы, `into_raw_vec` иң күп ике элемент язый ала.
- `IoVecBufMut`: `total_cap` — ике кыйммәтнең суммасы, `into_raw_mut_vec` иң күп ике язучы элемент язый ала, `set_vec_len` иң беренче сегментны тулысынча тутыра, аннары икенчесен аллокацияли.

Беренче буфер таркатылганнан соң токены башта саклагыч тотып тора, икенчесе таркату вакытында паника булса саклагыч беренчесен торгыза, һичшикем югалмый һәм кабат азарту булмый.

### Урынылык эяләтү

`LocalBuf` һәм `LocalBufMut` бары тик бер үзәккә генә карый, сыгылма санау `Cell<u32>` эчендә, тип һич `Send` тә, `Sync` тә түгел дип билгеләнә.

`LocalBuf` өч саклау ысулы бар: 23 байтка кадәр (`INLINE_CAP`) булган йөкләмә кыйммәт эчендә тотыла; статик йөкләмә `&'static [u8]` кирәк ала; зуррак йөкләмәләр уртак блокка куела. Уртак блокның ике башы бар: гадәти блок 16 байт `RcShared` белән йөкләмәне бер бүленмә эчендә тотырга, аерылган баш `DetachedShared` аерым бүленеп, төгәл зурлыктагы ялангы блокка күрсәтә. Бары тик `LocalBuf` гына `Clone` үтә: инлайн йөкләмә байт-байт күчерелә, статик йөкләмә уртаклана, уртак блок исәбе бергә өстәлә.

- `new` / `from_static`: буш кыйммәт аллокациятми, статик йөк көчәрелмий.
- `copy_from_slice`: йөкләмәне инлайн кыйммәткә яки гадәти уртак блокка күчерү.
- `from_vec`: `INLINE_CAP` ташламаган йөкләмә инлайн күчерелә; зуррак йөкләмә турыдан-туры `Vec` ың куча бүленмәсен кабыл ала, күчермә яки яңадан бүленми; буш вектор гадәти күчеш кебек эшләнә һәм үз куча бүленмәсен җибәрә.
- `len` / `is_empty` / `as_slice`: күренмә байтлар.
- `slice`: инлайн йөк яңа инлайн кыйммәткә көчәрәлә; статик һәм уртак блок нуль көчерле уртаклаша, уртак блокта башта бер өстәлеп, аннары указатель алга күчерелә.
- `split_to` / `split_off`: билгеләнгән урында күренмә байтларны икегә бүлә, уртак блокта бары тик сыгылма өстәлә һәм указатель күчерелә, инлайн йөк урынында көчәрәлә.
- `try_into_mut`: йөкләмә гадәти уртак блок яки аерылган баш булганда һәм `ref_cnt == 1` булганда гына уңайлы; инлайн, статик, башка ияләр һәм пулдан чыккан блоклар үзгәрешсез кайтарыла. Аерылган баш блок башыннан да аерыла, башлангыч төп күрсәткеч һәм сыйдырыш буенча башсыз язылырга яраклы буфергә әйләнә. Уңай булганда `len > 0` булса `ptr` тан блок ахырына кадәр язылырга мөмкин, `len == 0` булса алдынны җибәрә.

`LocalBuf`-ның `IoBuf::into_raw` буш булмаган инлайн йөкне башта уртак блокка күтәрә, токенне алып китү kernel-га тапшырылган адресны бозмый; буш инлайн озынлыгы нуль аскыручы адрес кайтара. Токен `LocalRaw` башлангыч кыйммәтне тулысынча тотып тора, `from_raw` аны турыдан-туры кайтара.

`LocalBufMut` та инлайн юл юк, `Clone` да үтәлми: `with_cap` `cap > 0` булганда төгәл `cap` байт башсыз ялангы блок бүлә, бернинди баш өстәмәми, шуңа 4 КиБ соравы бүлүченең 4 КиБ зурлык клаассына төгәл тәэсир итә; `cap == 0` һәм `new` кебек бүленми. Ялгыз бина ялангы блокны турыдан-туры җибәрә.

- `len` / `cap` / `is_empty` / `remaining_mut`: күренмә озынлык, кыйммәт, бушлык тикшәре һәм калган язучы.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: күренмә байтларның укылуы-язылуы һәм озынлыкны үзгәртү, `set_len` — `unsafe`.
- `clear`: бар байтларны яшерү, һәм ул бердәнбер ия булганда блок башында бушланган алдынны сыйдырышка кайтарырга; аерылган баш блок башыннан да аерыла, башсыз халәткә кайта.
- `reserve`: калган сыйдырыш җитәрлек булганда бүленми; бердәнбер ия һәм бөтен блок җитәрлек булганда алдынны блок башына күчереп алдынны җибәрә; әлләсә яңа ялангы блок бүлә, сыйдырыш өч зурраксыны ала: `len + additional`, `GROW_MIN` (64), элекке сыйдырышның икесе, аннан алдынны күчерә.
- `put_slice` / `put_u8`: башта урынны тәэмин итеп, аннары өсти.
- `split_to_frozen` / `freeze`: беренче `at` байтны яки барлык сегментны укыла торган `LocalBuf` ка ягымлау, үзгәртергә яраклы кыйммәт белән бер блокны уртаклана һәм аралар кисешми; башсыз блок беренче уртакланганда аерылган баш өстәлә, `freeze` `INLINE_CAP` ташламаган йөкләмә өчен инлайн күчешкә әйләнә һәм ялангы блокны җибәрә.

`LocalMutRaw` — kernel-га тапшырылган токен; `LocalBufMut`-ның `into_raw` күренмә алмалысыны тапшыра, `into_raw_mut` тулы кыйммәтне тапшыра.

### Бит блок пулы

`SizeClass` — биш дәрәҗәле блок зурлыгы, `CLASS_CNT` — 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` аерым-аерым 1, 2, 4, 16 һәм 64 KB.
- `block_per_arena`: беренче өч дәрәҗәдә һәр бит блок өлкәсендә 64 блок, `K16`-да 32 блок, `K64`-та 16 блок.
- `arena_byte_len`: блок зурлыгына блок санын тапкылау, һәрвакыт 4KB-ның бөтен тапкырчысы.
- `for_size`: бу үлчәмен сыдырып җәя алган иң кечкенә дәрәҗә, нуль яки 64 KB-тан арту өчен `None` кайтара.

`PoolCfg` азарту стратегиясен тасвирлый, `new` булганча бит блок өлкәсен сакламый, ике бәйле бош такыттан соң гына азартый.

- `with_min_keep_arena` / `min_keep_arena`: һәр дәрәҗәдә бошлыкта иң аз сакланучы бит блок өлкәләре саны.
- `with_idle_tick_min` / `idle_tick_min`: бәйле бош ничә такыттан соң азарту рөхсәте бирелә.

`BufPool` бер ядрода биш дәрәҗәле бит блок бүлексәсен тотырга, һәр бит блок бүлексәсе турыдан-туры тәүшәдән бәйләнә, блок халәтләре `u64` бит картасына баерыла: беренче 64 бит блок бүлексәсенең ирәк битләре саватка инлайн итеп урнаштырыла, калганнары өстәмә бит картасына куела. Бүлү һәм кайтару инлайн җылы юл; кайтарганда бары тик бит блок бүлексәсе тулысынча ирәк блокка күчкәндә генә ирәк бит язела, башка хәлләрдә бит картасына тегмәү. Сават халәтләре `UnsafeCell` дә тотыла, һәр гамәлдә бер үк чакыру эчендә бердәнбер мөхрем булу алына һәм шунда ук бетерелә, шулай булу сәбәпле мөхрем бәрелешүе булмый, `RefCell` ың йөрү вакыты тикшерүе түләми; `handle_cnt` структурасының беренче кысәгенә куела, `Rc` исәбе һәм беренче саватның җылы кысәкләре белән беренче кэш сызыкка уртаклана, кайтару юлы башта аны укый, аннан ирәк халәткә тегәрлек түгел икәнен билгелә.

- `new` / `with_cfg` / `cfg`: пул төзергә һәм стратегияне укырга яки билгеләргә.
- `alloc` / `alloc_for`: билгеләнгән дәрәҗәне яки иң кечкенә сыдырып җәя үлчәнен блок алу, икенчесе нуль һәм зур үлчәм өчен `None` кайтара.
- `trim_idle_rss`: монотон наносекунд укылышларын кабул итә, бөтен санлы экспоненциаль өлгерә торучы уртача белән югары сәвәрне бәяли, бош бит блок өлкәләренең картауын баш тартып яки урынында торучы битне ыргайта, азартылган санын кайтара.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: актив блоклар, картауланган бит блок өлкәләре һәм картауланган байтлар саны.
- Күчерү бары тик куелык санауын гына арттыра; соңгы куелык азартылганда, тулысынча бош бит блок өлкәсенең картауы яңадан баш тартыла, шөгыльле бит блок өлкәсе соңгы блок кайтылганда үзе азартыла.
- `ReclaimHook` үтәлә, `on_reclaim` `trim_idle_rss`-кә юнәлтерелә.

`PooledBuf` — алган язучы блок, таркату, катыту яки токен азарту блокны бит блок өлкәсенә кайтара.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: күренмә озынлык, блок зурлыгы, дәрәҗә һәм озынлыкны үзгәртү.
- `as_slice` / `as_mut_slice` / `set_len`: күренмә байтлар һәм `unsafe` озынлыкны үзгәртү.
- `freeze`: күренмә байтларны `LocalBuf`-ка катыра, башны үзәтәләнгән азарту кире чакыруы белән блок башына алына; пул куелыкларының барысы да азартылганда да, соңгы күренмә таркатылганда блок дөрес бит блок өлкәсенә кайтарыла, буш кыйммәт турыдан-туры кайтара.
- `IoBuf`, `IoBufMut` һәм `SetLen` үтәләнә; токен `PooledRaw` тулы блокны тотып тора.

### Комбинаторлар

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` һәм `WriteAtRentExt` барлык тиешле агымнар өчен автоматик үтәлә, туган `impl Future` кайтара, җыелыштырмый.

- `read_exact`: `0..buf_cap()` ны тулысынча тутырырга; беренче тапшыруда буферны турыдан-туры агымга бирү, `Slice` белән бөтелми, тутырылса кайтырга, өлешчә укучы яки `Interrupted` булганда генә дәвам цикллына керү; сыйдырыш нуль булганда турыдан-туры уңай, `u32::MAX` тан зуррак булганда бирүдән алда кире кагу; чыганак алдан тәмамланса `UnexpectedEof` хатасы, агым буферны кечкенәйтсе `InvalidData`.
- `write_all`: барлык башланган алдынны язу; беренче тапшыруда да буферны турыдан-туры бирү, бер тапшырышта язарга; алучы бер дә байт кабул итмәсә `WriteZero`.
- `write_vec_all`: `total_len` буенча тулы векторны яздыра, кисемтә язу соңында эчке курсор кабул ителгән байтларны яшерә, икенче әйләнә дөрес урыннан дәвам итә.
- `read_exact_at`: `&self` белән `off`-тан башлап өзлексез урынны укый, офсл прогресс белән алга күчә; офслар суммасы `u64`-тан артканда `BufError::OffsetOverflow`.
- `write_all_at`: `&mut self` белән эксклюзив урынны яздыра, бер үк куелыкта языш кисешүе булмаска итә.

Һәр метод хата булганда буфер хата белән бергә кайтара.

### Тотонылган көчәрү

`copy_managed` һәм `copy_managed_pooled` тотонылган укыучының һәр тапкыр алган тәрәзәсен язу чыганагына яздыра, тәрәзә башта вакытлы саклагычка көчәрәлә, аннары `consume` белән кире чакырыла, аннары язу тапшырыла, шуңа язу укыучының түгәрәк буферен ала.

- `copy_managed`: беренче тәүрәдә 64 КиБ билгеле башсыз `LocalBufMut` вакытлы саклау бүлә, аннан соң һәр тәүрәдә `clear` аннан `put_slice`.
- `copy_managed_pooled`: беренче әйләндә тәрәзә үлчәменнән пулдан иң кечкенә сыдырып җәя блок ала, тәрәзә зурлаганда иң күп `K64`-гә кадәр күтәрелә, барлык дәрәҗәләрне арттырганда `InvalidInput`; вакытлы блок пулдан алына, уңышсызлык яки баш тарту очагында турыдан-туры кайтарыла.
- Икесе дә язу чыганагы кабул ителгән байтларның гомуми санын кайтара, сан `u64`-тан артканда `InvalidData`.

Икесе арасындагы аерма бары тик вакытлы саклагыч чыганагында: беренчесе үз җыю блокын ясый, икенчесе пул блокларын кабат куллана.

### Ихтималы байт куелыклары

Ихтималы `bytes` тәүләнеше активланганда, `ByteBuf` үзгәрмәс `Bytes`-ны бәйли, `ByteBufMut` `BytesMut`-ны бәйли, икесе дә `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, һәм `Bytes` белән ике яклы әйләнерү; `IoBuf` үтәлә, токен — `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` һәм `SetLen` үтәләнә, язучы адрес тулы кыйммәтне капрый.

### Хаталар

`BufError`-ның `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` һәм `OffsetOverflow { off, delta }` өч варианты бар, `io::Error`-га әйләнергәндә барысы да `InvalidInput`-ка берләштерелә.
