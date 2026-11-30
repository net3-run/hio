[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Haen sylfaenol byfferau rhedfwr hio, sy'n darparu storio cysonnedig, golygiadau cryno, berchnidion lleol heb atomeg, pŵliau bloci tudalen cysonnedig i dudalen, a chymhyrwyr darllen/ysgrifennu heb sbwlio ar gyfer cylch digwyddiadau un craidd.

Yn achos galwadau darllen/ysgrifennu gweithredol, ni all statud defnyddiwr adael pwyntydd unigol tra bod y craidd yn cadw'r byffer; ar ôl dychwelyd, mae'n rhaid dychwelyd y byffer heb ei newid. Mae `hio_buf` yn sefydlu'r terfynau hyn mewn mathau: mae'r cyfeiriad yn sefydlog drwy'r oes fyw, mae perchedigaeth yn cael ei chadw yn gyfan ac yn cael ei ailgympellu, ac nid yw gwall na chancello yn gollwng unrhyw oruchymri.

## Nodweddau craidd

- Dim enwad sydd yn aros wrth drosglwyddo: mae'r tocyn yn dal perchedigaeth y bloc cyfan, heb gyfeiriant digyfarwedd tra bod y craidd yn defnyddio.
- Cyfeiriad sefydlog: mae llwyth mewnol yn cael ei gynnal i bloc rhannol cyn ei gyflwyno i'r craidd, ac nid yw symud y tocyn yn gorfod y pwyntyddau i farw.
- Golygiadau cryno: mae gwrthdrawodiadau yn cael eu cadw mewn `u32`, felly nid oes oruchymri ar gyfer hollti pellach.
- Cyfrif heb atomeg: ar un craidd, defnyddir cyfanrif cyffredin i gadw nifer y berchnidion, gan arbed ymgorfennu atomig.
- Dim copïo gyda phŵl: mae rhewi yn trosglwyddo perchedigaeth yn unig, ac mae'r bloc yn cael ei dychwelyd wrth i'r golygiant olaf gael ei rhyddhau.
- Aildalod yn wag: yn seiliedig ar y lefel uchaf gweithredol, penderfynir a dadfaro mapio neu adael tudalennau presen ar y lle.
- Dim collwng byffer ar wall: mae'r cymhyrwr yn dychwelyd y gwall a'r byffer at ei gilydd.
- `bytes` dewisol: darparu gwrthoddiadau ar `Bytes` ac `BytesMut`.

## Trefn ffeiliau

- `src/lib.rs`: allanfa modwlau, pob math cyhoeddus yn cael ei fewnosod o gwreiddyn y crate.
- `src/error.rs`: `BufError` a throsi i `io::Error`.
- `src/sys.rs`: galwadau system preifat, awgrymiadau tudalennau mawr, mapio a rhyddhau bloci tudalen, a gadael tudalennau presen.
- `src/raw.rs`: `IoPair`, a `ByteBuf` a `ByteBufMut` dan ddibyniaeth `bytes` dewisol.
- `src/aligned.rs`: `ALIGN_4K` a `AlignedBuf`.
- `src/slice.rs`: `Slice` a phrofiadau ehangu hollti ar y ddwy ochr darllen/ysgrifennu, `IoBufExt` a `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` a thocynion `LocalRaw` a `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` a `CLASS_CNT`.
- `src/comb.rs`: pedwar profiad cymhyrwr, a `copy_managed` a `copy_managed_pooled`.
- `examples/buf_basic.rs`: dangoswedd lawn weithredol.

## Defnydd a rhyngwyneb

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

Gweld dangoswedd lawn weithredol yn [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Rhyngwyneb

### Storio cysonnedig

Mae dechrau `AlignedBuf` yn cysonnedig i `ALIGN_4K` (4096 beit), mae'r strwythur yn cymryd 24 beit, ac mae ar gael ar gyfer darllen/ysgrifennu uniongyrchol; mae'n dal y bloc cyfan ar ei ben ei hun, gall symud rhwng hwyliên, ond nid yn rhannu beiciau gyswifr.

- `try_with_cap` / `with_cap`: oruchymri `cap` beit, mae hyd gweladwy yn sero; pan na all y drefn ei gynrychioli, mae'r cyntaf yn dychwelyd `BufError::CapOverflow` ac mae'r ail yn panig yn uniongyrchol.
- `with_zeroed`: oruchymri `cap` beit a'u huno i sero, mae hyd gweladwy yn hafal i'r gylchedigaeth.
- `from_slice`: oruchymri a chopi `src`, mae hyd gweladwy yn hafal i hyd y gloyw.
- `cap` / `len` / `is_empty`: gylchedigaeth, hyd gweladwy a prawf wag.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: cyfeiriad y bet gyntaf a'r flaen-ffrwyth gweladwy.
- `clear` / `truncate` / `set_len`: cuddio pob bet, torri at, addasu hyd gweladwy; mae `set_len` yn `unsafe`, gan dorri at y gylchedigaeth os yw'n eithrio.
- `hint_hugepage`: gofyn i'r craidd gefnogi'r oruchymri hwn gyda thudalennau mawr, `false` yn golygu heb gefnogaeth, wedi cael ei wrthod, neu dim beicio i'w awgrymu.

Mae gwerthoedd wag yn defnyddio pwyntydd digyfarwedd gyda chyfeiriad `ALIGN_4K`, mae gloyw hyd-sero yn dal yn gyfreithlon; mae `Deref`, `AsRef` a `AsMut` i gyd yn pwyntio at y flaen-ffrwyth gweladwy. Mae tocyn `IoBuf` yn gyfeiriad, gylchedigaeth ac hyd, mae `IoBufMut` hefyd yn rhoi'r gylchedigaeth lawn i'r craidd.

### Golygiadau cryno

Mae `Slice<B>` yn cadw `start..end` dros y byffer sylfaenol, mae'r ddau wrthdrawod wedi'u cryno i `u32`, mae `Slice<Vec<u8>>` yn union 32 beit, ac nid yw hollti pellach yn oruchymri.

- `Slice::new` / `new_mut`: gwerthfawrogi yn ôl y flaen-ffrwyth wedi'i huno a gylchedigaeth gyswifr; gwrthdrawod sy'n eithio yn dychwelyd `BufError::SliceOutOfBound`, ac os nad yw'r gwrthdrawod terfynol yn ffitio mewn `u32` mae'n dychwelyd `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: dachos neu fentho perchedigaeth, mae'r ddau olaf yn gadael y golygiant.
- `start` / `end` / `range`: gwrthdrawodiadau absoliwt y golygiant yn y byffer sylfaenol.
- `sub_slice` / `sub_slice_mut` / `flatten`: parhau â hollti, neu gyfuno dau haen o olygiadau i un haen.
- `IoBufExt::try_slice` / `slice`: creu golygiant ar gyfer pob byffer darllen yn unig, mae `slice` yn panig os yw'n eithrio.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: creu golygiant gyswifr ar gyfer pob byffer gyswifr.

Mae `Slice` yn gweithredu `IoBuf`, `IoBufMut` a `SetLen`: wrth ddad-drefnu, mae'r cyfeiriad sylfaenol yn cael ei symud ymlaen at y dechrau gweladwy, mae'r tocyn yn dal y bloc cyfan, ac wrth ailgympellu mae'r un golygiant yn cael ei ailgympellu yn ôl y tocyn.

### Fector dau ran

Mae `IoPair<A, B>` yn bar o ddwy byffer, mae'r meiddo'n gyhoeddus, ac mae'n bosil cyflwyno dau ran mewn un galwad.

- `new` / `into_inner`: gwrthoddi a dachos y ddau berchen.
- `IoVecBuf`: mae `vec_len` bob amser yn 2, mae `total_len` yn swm y ddau hyd wedi eu huno, mae `into_raw_vec` yn ysgrifennu at amlaf dau eitem tabl.
- `IoVecBufMut`: mae `total_cap` yn swm y ddau gylchedigaeth, mae `into_raw_mut_vec` yn ysgrifennu at amlaf dau eitem gyswifr, mae `set_vec_len` yn llawnhau'r ran gyntaf yn gyntaf yna yn oruchymri'r ail ran.

Ar ôl dad-drefnu'r byffer cyntaf, mae'r gwarchodwr yn dal y tocyn; pan fo'r ail ddad-drefnu yn panig, mae'r gwarchodwr yn adfer y cyntaf, heb golli na rhyddhau dwbl.

### Berchnidion lleol

Mae `LocalBuf` a `LocalBufMut` yn perthyn i un craidd yn unig, mae cyfrif cyfeirio mewn `Cell<u32>`, a'r math wedi'i farcio fel naill ai `Send` na `Sync`.

Mae gan `LocalBuf` dri dull storio: caiff llwyth nad yw'n fwy na 23 beint (`INLINE_CAP`) ei roi o fewn y gwerth; mae llwyth statig yn benthyg `&'static [u8]`; ac mae llwyth mwy yn mynd mewn bloc a rennir. Mae gan flociau a rennir ddau fath o bennawd: mae bloc cyffredin yn rhoi `RcShared` 16 beint a'r llwyth yn yr un dyraniad, tra caiff penawd ar wahân `DetachedShared` ei dyrannu ar ei ben ei hun, gan bwyntio at floc amrwd o faint manwl gywir. Dim ond `LocalBuf` sy'n gweithredu `Clone`: caiff llwyth mewnlin ei gopïo beint wrth feint, rhannir llwyth statig, a chynyddir cyfrif cyfeirio bloc a rennir o un.

- `new` / `from_static`: dim oruchymri ar gyfer gwerthoedd wag, dim copïo ar gyfer llwyth statig.
- Mae `copy_from_slice` yn copïo'r llwyth i werth mewnlin neu floc a rennir cyffredin.
- Ar gyfer llwyth nad yw'n fwy na `INLINE_CAP`, mae `from_vec` yn ei gopïo i mewn i'r gwerth; mae llwyth mwy yn cymryd meddiant o dyraniad pentwr y `Vec` yn uniongyrchol, heb ei gopïo na'i ailddyramu; caiff fector gwag ei drin trwy gopïo cyffredin a'i ryddhau.
- `len` / `is_empty` / `as_slice`: beiciau gweladwy.
- `slice`: copi llwyth mewnol i werth mewnol newydd; llwyth statig a bloc rhannol wedi'u rhannu heb gopi, mae bloc rhannol yn cynyddu yn gyntaf yna yn symud y pwyntydd.
- `split_to` / `split_off`: rhannu'r beiciau gweladwy yn ddau ym meid y penodiad, mae bloc rhannol yn cynyddu cyfeiriad ac yn symud y pwyntydd, mae llwyth mewnol yn cael ei gopi ar y lle.
- Mae `try_into_mut` yn llwyddo dim ond pan fo'r llwyth yn floc a rennir cyffredin neu'n floc â phennawd ar wahân a `ref_cnt == 1`; dychwelir llwythi mewnlin a statig, llwythi sydd â pherchnogion eraill o hyd, a blociau wedi'u pyolio yn ddinewid. Mae bloc â phennawd ar wahân hefyd yn datgysylltu o'i bennawd, gan ei adfer yn byffer ysgrifenadwy heb bennawd yn ôl y cyfeiriad sylfaen a'r capasiti gwreiddiol. Pan fydd yn llwyddo a `len > 0`, mae popeth o `ptr` hyd at ddiwedd y bloc yn ysgrifenadwy; pan fo `len == 0`, caiff y rhagddodiad ei adennill yn syth.

Mae `IoBuf::into_raw` ar `LocalBuf` yn cynnal llwyth mewnol heb ddod o'i blaen i bloc rhannol, nid yw symud y tocyn yn gorfod y cyfeiriad a roddwyd i'r craidd i farw; mae mewnol wag yn dychwelyd cyfeiriad digyfarwedd hyd sero. Mae tocyn `LocalRaw` yn dal y gwerth gwreiddiol yn gyw

Nid oes gan `LocalBufMut` lwybr mewnlin, ac nid yw'n gweithredu `Clone` chwaith: pan fo `cap > 0`, mae `with_cap` yn dyrannu bloc amrwd heb bennawd o union `cap` beint yn uniongyrchol, heb ychwanegu unrhyw bennawd, felly mae cais 4 KiB yn taro dosbarth maint 4 KiB y dyrannydd yn union; pan fo `cap == 0`, nid yw'n dyrannu, yr un fath â `new`. Pan fydd meddiant unigryw arno, mae'r distrywidydd yn rhyddhau'r bloc amrwd yn uniongyrchol.

- `len` / `cap` / `is_empty` / `remaining_mut`: hyd gweladwy, cynhwys, prawf wag a gwedd gyswifr.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: darllen/ysgrifennu beiciau gweladwy a addasu hyd, mae `set_len` yn `unsafe`.
- Mae `clear` yn cuddio'r holl feintiau, a phan mai dyma'r unig berchennog, mae'n cyfrif y rhagddodiad a ryddhawyd ar ddechrau'r bloc yn ôl i mewn i'r capasiti; mae bloc â phennawd ar wahân hefyd yn datgysylltu o'r penawd ar yr un pryd, ac yn dychwelyd i gyflwr heb bennawd.
- Nid yw `reserve` yn dyrannu os oes digon o gapasiti yn weddill; os mai dyma'r unig berchennog a bod y bloc cyfan yn ddigon mawr, mae'n symud y rhagddodiad yn ôl i ddechrau'r bloc ac yn ei adennill; fel arall, mae'n dyrannu bloc amrwd newydd, gyda chapasiti yn hafal i'r mwyaf o `len + additional`, `GROW_MIN` (64) a dwywaith yr hen gapasiti, ac yna'n copïo'r rhagddodiad.
- `put_slice` / `put_u8`: sicrhau gofod yn gyntaf yna ychwanegu.
- Mae `split_to_frozen` / `freeze` yn rhewi'r `at` beint cyntaf neu'r segment cyfan yn `LocalBuf` darllen yn unig, sy'n rhannu'r un bloc â'r gwerth newidiadwy heb orgyffwrdd rhwng eu hystodau; pan rannir bloc heb bennawd am y tro cyntaf, ychwanegir penawd ar wahân, ac ar gyfer llwyth nad yw'n fwy na `INLINE_CAP`, mae `freeze` yn ei gopïo i mewn i'r gwerth yn lle hynny ac yn rhyddhau'r bloc amrwd.

Mae `LocalMutRaw` yn y tocyn a roddir i'r craidd; mae `into_raw` ar `LocalBufMut` yn gyflwyno ei flaen-ffrwyth gweladwy, mae `into_raw_mut` yn gyflwyno'r cynhwys cyfan.

### Pŵl bloci tudalen

Mae `SizeClass` yn bum dosbarth o faint bloc, mae `CLASS_CNT` yn 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: mae `block_size` yn 1, 2, 4, 16 a 64 KB yn eu holl gyfan.
- `block_per_arena`: mae'r tair dosbarth cyntaf yn cael 64 bloc fesul bloc tudalen, mae `K16` yn 32 bloc, mae `K64` yn 16 bloc.
- `arena_byte_len`: maint bloc wedi'i luosogi â nifer bloci, bob amser luosrif o 4KB.
- `for_size`: y dosbarth lleiaf sy'n gallu cynnwys y maint hwnnw, sero neu hebed 64 KB yn dychwelyd `None`.

Mae `PoolCfg` yn disgrifio strategaeth aildalod, nid yw `new` yn cadw bloci tudalen yn ddiofyn, dim ond ar ôl dau ddiwn wrthi yn olynol mae'n aildalod.

- `with_min_keep_arena` / `min_keep_arena`: y nifer lleiaf o floci tudalen i'w cadw pan fo'n wrthi fesul dosbarth.
- `with_idle_tick_min` / `idle_tick_min`: faint o ddiwni wrthi yn olynol cyn caniatáu aildalod.

Mae `BufPool` yn cadw pum dosbarth o ardaloedd blociau tudalen ar un craidd, ac mae pob ardal blociau tudalen yn cael ei mapio'n uniongyrchol o'r cernel; caiff cyflwr y blociau ei bacio'n bitmap `u64`: mae bitiau argaeledd y 64 ardal blociau tudalen gyntaf wedi'u mewnlinellu yn y bwced, ac mae'r rhai pellach yn mynd mewn bitmap atodol. Mae dyrannu a dychwelyd yn llwybrau poeth wedi'u mewnlinellu; wrth ddychwelyd, dim ond pan fydd ardal blociau tudalen yn newid o fod yn hollol lawn i gael blociau rhydd y caiff y did argaeledd ei ysgrifennu, ac ni chaiff y bitmap ei gyffwrdd mewn unrhyw achos arall. Caiff cyflwr y bwced ei roi mewn `UnsafeCell`, ac mae pob gweithrediad yn cymryd benthyg unigol unwaith yn unig o fewn yr un galwad ac yn ei ddod i ben ar unwaith, heb achosi gwrthdaro benthyg na thalu cost gwiriadau amser-rhedeg `RefCell`; mae `handle_cnt` wedi'i leoli fel maes cyntaf y strwythur, gan rannu'r llinell storfa gyntaf â chyfrif `Rc` a meysydd poeth y bwced cyntaf, ac mae'r llwybr dychwelyd yn ei ddarllen yn gyntaf cyn penderfynu a yw'n cyffwrdd â chyflwr rhydd.

- `new` / `with_cfg` / `cfg`: creu'r pŵl a darllen neu osod y strategaeth.
- `alloc` / `alloc_for`: benthyci bloc o drosbarth penodol neu'r maint lleiaf sy'n cynnwys, mae'r olaf yn dychwelyd `None` am sero a maint gormawr.
- `trim_idle_rss`: derbyn darlleniadau necnod monotonig, amcangyfrif y lefel dŵr uchaf drwy gyfartaledd symudol esbonyddol pwysigrifiedig cyfanrifol, dadfaro bloci tudalen wrthi neu adael tudalennau presennol ar y lle, dychwelyd nifer wedi ailgymrod.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: bloci gweithredol, bloci tudalen wedi'u mapio a nifer y beiciau wedi'u mapio.
- Mae clone yn cynyddu cyfrif llawlen yn unig; wrth i'r llawlen olaf gael ei rhyddhau, mae bloci tudalen yn llawn wrthi yn cael eu dadfarwo ar unwaith, mae bloci tudalen digyll yn rhyddhau eu hunain wrth i'r bloc olaf gael ei dychwelyd.
- Gweithredu `ReclaimHook`, mae `on_reclaim` yn cyfeirio i `trim_idle_rss`.

Mae `PooledBuf` yn bloc gyswifr a benychydig; mae diddarnu, rhewi neu ryddhau tocyn i gyd yn dychwelyd y bloc i'r bloc tudalen.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: hyd gweladwy, maint bloc, dosbarth a addasu hyd.
- `as_slice` / `as_mut_slice` / `set_len`: beiciau gweladwy a addasu hyd `unsafe`.
- `freeze`: rhewi'r beiciau gweladwy i `LocalBuf`, y pen yn cael ei amnewid â phen bloc gyda callgofnodi gollyng custom; hyd yn oed os caiff pob llawlen pŵl ei rhyddhau, wrth i'r golygiant olaf gael ei ddiddarnu mae'n dal yn dychwelyd y bloc i'r bloc tudalen cywir, gwerthoedd wag yn cael eu dychwelyd yn uniongyrchol.
- Gweithredu `IoBuf`, `IoBufMut` a `SetLen`; mae tocyn `PooledRaw` yn dal y bloc cyfan.

### Cymhyrwr

Mae `ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` a `WriteAtRentExt` wedi'u gweithredu'n awtomatig ar gyfer pob llyn cyfatebol, yn dychwelyd `impl Future` genedigol, heb sbwlio.

- Mae `read_exact` yn llenwi `0..buf_cap()`; ar y tro cyntaf, mae'n rhoi'r byffer yn uniongyrchol i'r ffrwd heb ei lapio mewn `Slice`, ac yn dychwelyd cyn gynted ag y mae'n llawn, a dim ond ar ôl darlleniad rhannol neu `Interrupted` y mae'n mynd i'r ddolen darllen pellach; mae capasiti sero yn llwyddo ar unwaith, a gwrthodir unrhyw gapasiti sy'n fwy na `u32::MAX` cyn ei gyflwyno; os daw'r ffynhonnell i ben yn gynnar, adroddir `UnexpectedEof`, ac os bydd y ffrwd yn gwneud y byffer yn llai, adroddir `InvalidData`.
- Mae `write_all` yn ysgrifennu'r rhagddodiad wedi'i gychwyn yn ei gyfanrwydd; ar y tro cyntaf hefyd, mae'n cyflwyno'r byffer yn uniongyrchol, ac yn dychwelyd os caiff ei ysgrifennu'n gyfan gwbl mewn un gweithrediad ysgrifennu; os nad yw'r derbynnydd yn derbyn hyd yn oed un beint, adroddir `WriteZero`.
- `write_vec_all`: ysgrifennu'r fector cyfan yn ôl `total_len`, ar ôl ysgrifennu rhannol mae'r cwisor mewnol yn cuddio'r beiciau wedi'u dderbyn, mae'r cylch nesaf yn parhau o'r lle cywir.
- `read_exact_at`: gyda `&self` darllen yn olynol o `off` yn lleoliadol, mae'r gwrthdrawod yn symud ymlaen gydag ymlasiant; mae adio gwrthdrawod yn goror `u64` yn adrodd `BufError::OffsetOverflow`.
- `write_all_at`: gyda `&mut self` ysgrifennu lleoliadol unigol, gan atal ysgrifennu cymysgedig ar yr un llawlen.

Ar gwall mewn unrhyw ddull, mae'r byffer yn cael ei dychwelyd gyda'r gwall.

### Copïo arweiniol

Mae `copy_managed` a `copy_managed_pooled` yn ysgrifennu pob ffenestr a benychydig gan y darllenydd arweiniol i ben y ysgrifennu; mae'r ffenestr yn cael ei chopïo i storfa yn gyntaf, yna mae `consume` yn ei gollyng, yna mae'r ysgrifennu yn cael ei gyflwyno, felly nid yw'r ysgrifennu yn benthyci byffer cylchol y darllenydd.

- Ar y rownd gyntaf, mae `copy_managed` yn dyrannu byffer dros dro `LocalBufMut` heb bennawd o faint sefydlog 64 KB; ar bob rownd wedyn, mae'n galw `clear` ac yna `put_slice`.
- `copy_managed_pooled`: mae'r cylch cyntaf yn cymryd y bloc lleiaf sy'n cynnwys o'r pŵl yn ôl maint y ffenestr, pan fo'r ffenestr yn cynyddu gallwn gynyddu hyd at `K64`, goror pob dosbarth yn adrodd `InvalidInput`; mae'r bloc storfa o'r pŵl, gwall na chancello yn ei dychwelyd yn uniongyrchol.
- Mae'r ddau yn dychwelyd cyfanswm y beiciau a dderbyniwyd gan ben y ysgrifennu, cyfrif yn goror `u64` yn adrodd `InvalidData`.

Yr unig wahanoldeb yw ffynhonnell y storfa: mae'r cyntaf yn adeiladu bloc stwff ei hun, mae'r ail yn ailddefnyddio bloci pŵl.

### Llawen beit dewisol

Pan fo'r dibyniaeth dewisol `bytes` wedi'i galledu, mae `ByteBuf` yn gwrthoddi `Bytes` annewidiol, mae `ByteBufMut` yn gwrthoddi `BytesMut`, mae'r ddau yn `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, a throsi dwy gyfeiriad â `Bytes`; gweithredu `IoBuf`, mae'r tocyn yn `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; gweithredu `IoBuf`, `IoBufMut` a `SetLen`, mae'r cyfeiriad gyswifr yn gwahardd y cynhwys cyfan.

### Gwallau

Mae tair amrysiad ar `BufError`, `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` a `OffsetOverflow { off, delta }`, wrth drawsodi i `io::Error` mae pawb yn cael eu mapio'n gyfunol i `InvalidInput`.
