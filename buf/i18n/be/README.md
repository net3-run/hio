[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Базавы пласт буфераў асяроддзя выканання hio, які забяспечвае для адна'ядзернага цыклу падзей выраўнаванае сховішча, кампактныя прадстаўленні, неатамны лакальны ўласнік, пул блокаў старонак, выраўнаваных па старонках, і камбінатары чытання/запісу без упакоўкі.

Выклікі чытання і запісу з завяршэннем: пакуль ядро трымае буфер, у прасторы карыстальніка не павінна заставацца эксклюзіўнага ўказальніка; пасля вяртання буфер трэба аддаць як ёсць. `hio_buf` фіксуе гэтыя абмежаванні ў тыпах: адрас стабільны на працягу жыцця, уласнасць цалкам перадаецца і потым аднаўляецца, няўдача або скасаванне не выклікаюць уцечкі выдзяленняў.

## Асноўныя асаблівасці

- Перадача не пакідае аліясаў: токен валодае цэлым блокам, і падчас выкарыстання ядром няма вісячых спасылак.
- Адрас стабільны: убудаваная нагрузка пераносіцца ў супольны блок перад перадачай ядру; перанос токена не робіць указальнік несапраўдным.
- Кампактнае прадстаўленне: зрух захоўваецца ў `u32`, паўторнае разбіццё больш не выдзяляе памяць.
- Неатамны лічыльнік: у межах аднаго ядра колькасць уласнікаў падтрымліваецца звычайным цэлым, што пазбаўляе ад атамных інструкцый.
- Пул без капіравання: замарожванне перадае толькі ўласнасць, блок вяртаецца пры вызваленні апошняга прадстаўлення.
- Вяртанне пры прастоі: па актыўным высокім узроўні вады вырашаецца, адмяніць адлюстраванне ці адкінуць рэзідэнтныя старонкі на месцы.
- Няўдача не губляе буфер: камбінатар вяртае памылку разам з буферам.
- Неабавязковы `bytes`: забяспечвае абгорткі `Bytes` і `BytesMut`.

## Размяшчэнне файлаў

- `src/lib.rs`: модульныя экспарты; усе публічныя тыпы імпартуюцца з кораня crate.
- `src/error.rs`: `BufError` і пераўтварэнне ў `io::Error`.
- `src/sys.rs`: прыватныя сістэмныя выклікі, падказка на вялікія старонкі, адлюстраванне і вызваленне блокаў старонак, адкіданне рэзідэнтных старонак.
- `src/raw.rs`: `IoPair`, а таксама `ByteBuf` і `ByteBufMut` пры неабавязковай залежнасці `bytes`.
- `src/aligned.rs`: `ALIGN_4K` і `AlignedBuf`.
- `src/slice.rs`: `Slice` і пашыральныя трэйты разбіцця для бакоў чытання і запісу `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` і токены `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` і `CLASS_CNT`.
- `src/comb.rs`: чатыры трэйты камбінатараў, а таксама `copy_managed` і `copy_managed_pooled`.
- `examples/buf_basic.rs`: поўная працаздольная дэманстрацыя.

## Выкарыстанне і інтэрфейс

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

Поўную працаздольную дэманстрацыю гл. [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Інтэрфейс

### Выраўнаванае сховішча

Пачатковы адрас `AlignedBuf` выраўнаваны па `ALIGN_4K` (4096 байт), структура займае 24 байты і прызначана для непасрэднага чытання і запісу; яна эксклюзіўна валодае цэлым выдзяленнем, можа перамяшчацца паміж патокамі, але не абагульвае запісваемыя байты.

- `try_with_cap` / `with_cap`: выдзяляе `cap` байт, бачная даўжыня нулявая; калі размяшчэнне немагчыма выразіць, першы вяртае `BufError::CapOverflow`, другі непасрэдна панікуе.
- `with_zeroed`: выдзяляе `cap` байт і зануляе іх; бачная даўжыня роўная ёмістасці.
- `from_slice`: выдзяляе і капіюе `src`; бачная даўжыня роўная даўжыні зрэзу.
- `cap` / `len` / `is_empty`: ёмістасць, бачная даўжыня і праверка на пустату.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: адрас першага байта і бачная прэфіксная частка.
- `clear` / `truncate` / `set_len`: схаваць усе байты, абрэзаць, змяніць бачную даўжыню; `set_len` — `unsafe`, пры перавышэнні ёмістасці даўжыня абрэзаецца да яе.
- `hint_hugepage`: запытаць у ядра падтрымку вялікіх старонак для гэтага выдзялення; `false` азначае, што не падтрымліваецца, адхілена або няма байт для падказкі.

Пустое значэнне выкарыстоўвае вісячы ўказальнік з адрасам `ALIGN_4K`; зрэз нулявой даўжыні ўсё яшчэ дапушчальны; `Deref`, `AsRef` і `AsMut` усе ўказваюць на бачны прэфікс. Токен `IoBuf` — гэта адрас, ёмістасць і даўжыня; `IoBufMut` дадаткова перадае ядру ўсю ёмістасць.

### Кампактнае прадстаўленне

`Slice<B>` захоўвае `start..end` над базавым буферам, два зрухі сціскаюцца ў `u32`; `Slice<Vec<u8>>` займае роўна 32 байты, і паўторнае разбіццё не выдзяляе памяць.

- `Slice::new` / `new_mut`: правяраюць дыяпазон адпаведна па ініцыялізаваным прэфіксе і па запісваемай ёмістасці; пры выхадзе за межы вяртаецца `BufError::SliceOutOfBound`, а калі канчатковы зрух не змяшчаецца ў `u32` — `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: вяртае або пазычае ўласніка; апошнія два выходзяць за межы прадстаўлення.
- `start` / `end` / `range`: абсалютныя зрухі прадстаўлення ў базавым буферы.
- `sub_slice` / `sub_slice_mut` / `flatten`: працягвае разбіццё або злівае два ўзроўні прадстаўлення ў адзін.
- `IoBufExt::try_slice` / `slice`: вырэзаць прадстаўленне для кожнага буфера толькі для чытання; `slice` панікуе пры выхадзе за межы.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: вырэзаць запісваемае прадстаўленне для кожнага запісваемага буфера.

`Slice` рэалізуе `IoBuf`, `IoBufMut` і `SetLen`: пры разборцы адрас базавага ўказальніка зрушваецца наперад да бачнага пачатку, токен валодае ўсім выдзяленнем, а пры аднаўленні тое ж прадстаўленне аднаўляецца па токене.

### Двухсегментны вектар

`IoPair<A, B>` — гэта пара з двух буфераў; палі публічныя, і за адзін выклік можна перадаць абодва сегменты.

- `new` / `into_inner`: заварочвае і вяртае двух уласнікаў.
- `IoVecBuf`: `vec_len` заўсёды роўны 2, `total_len` — сума дзвюх ініцыялізаваных даўжынь, `into_raw_vec` запісвае не больш за два элементы табліцы.
- `IoVecBufMut`: `total_cap` — сума дзвюх ёмістасцей, `into_raw_mut_vec` запісвае не больш за два запісваемыя элементы, `set_vec_len` спачатку запаўняе першы сегмент, а затым размяркоўвае другі.

Пасля разборкі першага буфера токен спачатку трымае вартаўнік; калі разборка другога выклікае паніку, вартаўнік аднаўляе першы — без уцечкі і без падвойнага вызвалення.

### Лакальны ўласнік

`LocalBuf` і `LocalBufMut` належаць толькі аднаму ядру; лічыльнік спасылак змяшчаецца ў `Cell<u32>`, а тып пазначаны як такі, што не рэалізуе ні `Send`, ні `Sync`.

`LocalBuf` мае тры спосабы захоўвання: нагрузкі, якія не перавышаюць 23 байтоў (`INLINE_CAP`), захоўваюцца ў значэнні; статычная нагрузка трымае спасылку на `&'static [u8]`; большыя нагрузкі кладуцца ў агульны блок. Агульны блок мае два тыпы загалоўкаў: у звычайным блоку 16-байтовы `RcShared` і нагрузка знаходзяцца ў адным выдзяленні, аддзялёны загаловак `DetachedShared` выдзяляецца асобна і паказвае на голы блок дакладнага памеру. Толькі `LocalBuf` рэалізуе `Clone`: унутраная нагрузка копіюецца побайтава, статычная нагрузка агульная, а лічыльнік агульнага блока павялячаецца на адзін.

- `new` / `from_static`: пустое значэнне не выдзяляе памяць, статычная нагрузка не капіюецца.
- `copy_from_slice`: копіюе нагрузку ў унутранае значэнне або ў звычайны агульны блок.
- `from_vec`: нагрузкі, якія не перавышаюць `INLINE_CAP`, копіююцца ўнутрана; большыя нагрузкі безпосрэдна ўспадкоўваюць выдзяленне кавалака `Vec`, без капіравання і перавыдзялення; пусты вектар апрацоўваецца як звычайнае капіраванне і самастойна звольняецца.
- `len` / `is_empty` / `as_slice`: бачныя байты.
- `slice`: убудаваная нагрузка капіюецца ў новае ўбудаванае значэнне; статычная і супольная блокі абагульваюцца без капіравання, супольны блок спачатку павялічвае лічыльнік, потым зрушвае ўказальнік наперад.
- `split_to` / `split_off`: дзеляць бачныя байты на дзве часткі ў паказанай пазіцыі; супольны блок толькі павялічвае спасылку і зрушвае ўказальнік, а ўбудаваная нагрузка капіюецца на месцы.
- `try_into_mut`: паспяховае толькі тады, калі нагрузка з'яўляецца звычайным агульным блокам або аддзялёным загаловак-блокам і `ref_cnt == 1`; унутраныя, статычныя, такія, што яшчэ маюць іншых уласнікаў, а таксама пулавыя блокі вяртаюцца без змен. Аддзялёны загаловак-блок аддзяляе і загаловак, і па зыходным базавым адрасе і ёмкасці вяртаецца ў пісьмовы буфер без загалоўка. Пры поспэху пры `len > 0` запіс магчыма ад `ptr` да канца блока, пры `len == 0` прэфікс проста перадаецца на звольненне.

`IoBuf::into_raw` у `LocalBuf` спачатку пераносіць няпустую ўбудаваную нагрузку ў супольны блок, таму перанос токена не робіць адрас, перададзены ядру, несапраўдным; пустая ўбудаваная нагрузка вяртае вісячы адрас з даўжынёй нуль. Токен `LocalRaw` цалкам трымае зыходнае значэнне, і `from_raw` непасрэдна вяртае яго.

`LocalBufMut` не мае ўнутранага шляху і не рэалізуе `Clone`: `with_cap` пры `cap > 0` безпосрэдна выдзяляе дакладна `cap` байтоў беззагалоўнага гала блока, без ніякога загалоўка, таму запыт на 4 KiB дакладна трапляе ў клас памеру 4 KiB асцыяцера; `cap == 0` і `new` не выдзяляюць. Выключная дэструкцыя проста звольняе голы блок.

- `len` / `cap` / `is_empty` / `remaining_mut`: бачная даўжыня, ёмістасць, праверка на пустату і рэшта для запісу.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: чытанне і запіс бачных байт і змяненне даўжыні; `set_len` — `unsafe`.
- `clear`: сыхавае ўсе байты і, калі гэта адзіны ўласнік, вяртае вызвалены прэфікс блока ў ёмкасць; аддзялёны загаловак-блок аддзяляе і загаловак, вяртаючы ў стан без загалоўка.
- `reserve`: калі астатняя ёмкасць дастатковая, не выдзяляе; калі адзіны ўласнік і цэлы блок дастатковы, прэфікс пераносіцца ў пачатак блока і звольняецца; ў астатніх выпадках выдзяляецца новы голы блок, ёмкасць роўная максімум з `len + additional`, `GROW_MIN` (64) і двое павелічэнню старога выдзялення, потым копіюецца прэфікс.
- `put_slice` / `put_u8`: спачатку забяспечыць месца, потым дапісаць.
- `split_to_frozen` / `freeze`: марозіць першыя `at` байты або ўсю частку ў толькi-чytанне `LocalBuf`, якая дзелiць той жа блок са зменным значэннем і мае не перакрыўваеццае дыяпазон; блок без загалоўка пры першым агульным выкарыстанні дадае аддзялены загаловак, `freeze` для нагрузкі, якая не перавышае `INLINE_CAP`, пераўдае ўнутранае капіраванне і звольняе голы блок.

`LocalMutRaw` — гэта токен, які перадаецца ядру; `into_raw` у `LocalBufMut` аддае яго бачны прэфікс, а `into_raw_mut` аддае ўсю ёмістасць.

### Пул блокаў старонак

`SizeClass` — гэта пяць класаў памеру блока; `CLASS_CNT` роўны 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` адпаведна 1, 2, 4, 16 і 64 KB.
- `block_per_arena`: для першых трох класаў 64 блокі на арэну старонкі, для `K16` — 32, для `K64` — 16.
- `arena_byte_len`: памер блока памножаны на колькасць блокаў; заўсёды кратны 4 KB.
- `for_size`: самы малы клас, які змяшчае гэты памер; для нуля або больш за 64 KB вяртае `None`.

`PoolCfg` апісвае палітыку вяртання; `new` па змаўчанні не захоўвае арэны старонак і вяртае іх пасля двух запар пустых тактаў.

- `with_min_keep_arena` / `min_keep_arena`: мінімальная колькасць арэн старонак, якую трэба захоўваць для кожнага класа пры прастоі.
- `with_idle_tick_min` / `idle_tick_min`: пасля колькіх запар пустых тактаў дазваляецца вяртанне.

`BufPool` у адным ядры трымае пяць ступеняў баглавых блокаў, кожны баглы блок мапуецца прамой з ядра, стан блокаў закодаваны ў `u64` бітавай: даступныя біты першых 64 баглавых блокаў захоўваюцца ўнутра ў вядзе, дадатковыя — у дадаткавай бітавай масцы. Выдзяленне і вяртанне — унутраны гарачы шлях; пры вяртанні даступны біт пішаецца толькi тады, калi баглы блок пераходзіць з поўнага стану ў стан з вольнымі слотамі, у астатніх выпадках бітава не чапаецца. Стан вяджо размешчаны ў `UnsafeCell`, кожная аперацыя бярэ выключнае запзуванне толькi ў межах аднаго выкліку і неадкладна заканчвае, таму не пачынаецца канфлікт запзування і не абымаецца runtime-праверка `RefCell`; `handle_cnt` размешчаны ў першым палеве структуры, дзелiць першую кэшавую лінію з лічыльнікам `Rc` і гарачым полем першага вяджо, шлях вэртання спачатку чытае яго, потым вырашае, ці трэба чапаць стан вольнасці.

- `new` / `with_cfg` / `cfg`: стварыць пул і прачытаць або задаць палітыку.
- `alloc` / `alloc_for`: пазычыць блок паказанага класа або найменшага класа, які змяшчае памер; для нуля і занадта вялікіх памераў апошні вяртае `None`.
- `trim_idle_rss`: прымае монатонныя адлікі ў нанасэкундах, ацэньвае мяжу высокай вады праз цэлаколькаснае экспаненцыйна ўзважанае слізгаючае сярэдняе, адмяняе адлюстраванне пустых арэн старонак або адкідвае рэзідэнтныя старонкі на месцы і вяртае колькасць вызваленых.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: актыўныя блокі, адлюстраваныя арэны старонак і колькасць адлюстраваных байт.
- Кланіраванне павялічвае толькі лічыльнік хэндлаў; калі вызваляецца апошні хэндл, цалкам пустая арэна старонкі адразу адмяняе адлюстраванне, а занятая арэна вызваляецца сама, калі вяртаецца апошні блок.
- Рэалізуе `ReclaimHook`; `on_reclaim` перадае выклік у `trim_idle_rss`.

`PooledBuf` — гэта пазычаны запісваемы блок; дэструктар, замарожванне або вызваленне токена вяртаюць блок у арэну старонкі.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: бачная даўжыня, памер блока, клас і змяненне даўжыні.
- `as_slice` / `as_mut_slice` / `set_len`: бачныя байты і `unsafe` змяненне даўжыні.
- `freeze`: замарозіць бачныя байты ў `LocalBuf`, замяніўшы галаву на загаловак блока з карыстальніцкім зваротным выклікам вызвалення; нават калі ўсе хэндлы пула вызвалены, пры дэструкцыі апошняга прадстаўлення блок усё яшчэ вяртаецца ў правільную арэну старонкі; пустое значэнне вяртаецца адразу.
- Рэалізуе `IoBuf`, `IoBufMut` і `SetLen`; токен `PooledRaw` трымае ўвесь блок.

### Камбінатары

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` і `WriteAtRentExt` аўтаматычна рэалізуюцца для ўсіх адпаведных патокаў і вяртаюць натыўны `impl Future` без упакоўкі.

- `read_exact`: запоўнiвае `0..buf_cap()`; першы праход безпосрэдна перадае буфер паток, без абгорткі ў `Slice`, запоўнена — вярнуцца, толькi частковае чытанне або `Interrupted` пераходзяць у цыкл працягу; нулявая ёмкасць — імгненны поспех, за `u32::MAX` — адмава да перадачы; крыніца заканчваецца раней — `UnexpectedEof`, паток памяняе памер буферу на меншы — `InvalidData`.
- `write_all`: запісвае ўвесь ініцыялізаваны прэфікс; першы праход таксама безпосрэдна перадае буфер, адно запісана — вярнуцца; атрымальнік не прымае ніводнага байта — `WriteZero`.
- `write_vec_all`: запісвае ўвесь вектар па `total_len`; пасля частковага запісу ўнутраны курсор хавае ўжо прынятыя байты, і наступны круг працягваецца з правільнай пазіцыі.
- `read_exact_at`: чытае з `&self` паслядоўна з пазіцыі `off`, зрушваючы зрух па меры прагрэсу; калі зрух пры складанні выходзіць за `u64`, вяртаецца `BufError::OffsetOverflow`.
- `write_all_at`: запісвае эксклюзіўна па пазіцыі з `&mut self`, каб пазбегнуць перамяжоўвання запісаў на адным хэндле.

Пры памылцы ў любым метадзе буфер вяртаецца разам з памылкай.

### Кіраванае капіраванне

`copy_managed` і `copy_managed_pooled` запісваюць у выхадны бок акно, якое кіраваны чытальнік пазычае на кожным раундзе: акно спачатку капіюецца ў прамежкавы буфер, потым `consume` адхіляе яго, і толькі пасля гэтага буфер аддаецца на запіс. Такім чынам, запіс не пазычае кольцавы буфер чытальніка.

- `copy_managed`: першы раўнд выдзяляе фіксаваны 64 KB беззагалоўны `LocalBufMut` для часовага захоўвання, далейшыя раўнды пасля `clear` выкарыстоўваюць `put_slice`.
- `copy_managed_pooled`: у першым раундзе бярэ з пула найменшы блок, які змяшчае памер акна; калі акно расце, клас падымаецца не вышэй за `K64`; калі памер перавышае ўсе класы, вяртаецца `InvalidInput`; прамежкавы блок паходзіць з пула і вяртаецца адразу пры няўдачы або скасаванні.
- Абодва вяртаюць агульную колькасць байт, прынятых выхадным бокам; калі колькасць перавышае `u64`, вяртаецца `InvalidData`.

Розніца паміж імі толькі ў крыніцы прамежкавага буфера: першы сам стварае блок у куче, другі паўторна выкарыстоўвае блок з пула.

### Неабавязковыя хэндлы байт

Пры ўключэнні неабавязковай залежнасці `bytes` `ByteBuf` абгортвае незмяняльны `Bytes`, а `ByteBufMut` абгортвае `BytesMut`; абодва маюць `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, а таксама двухбаковыя пераўтварэнні з `Bytes`; рэалізуе `IoBuf`, токен — гэта сам `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; рэалізуе `IoBuf`, `IoBufMut` і `SetLen`; запісваемы адрас пакрывае ўсю ёмістасць.

### Памылкі

`BufError` мае тры варыянты — `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` і `OffsetOverflow { off, delta }`; пры пераўтварэнні ў `io::Error` усе яны адлюстроўваюцца ў `InvalidInput`.
