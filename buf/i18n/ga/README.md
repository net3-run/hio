[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Sraith bhunaidh do bhufairísí sa rúntáim hio: stóráil ailíneáilte, radharcí tiodhánacha, inallaithe áitiúla neamh-adamacha, iomparach bloc-leathán ailíneáilte le leathán, agus comhdhéantóirí léamha/scríobre gan pacáistiú, do lúb tionscnamh aon-chatrach.

I gcríochtaí léamha/scríobre críochnaithe, ní cheadaítear pointeoir mionsonrúil a fhágáil sa mhód úsáideora agus an núicléas ag coimeád an bhufairís; nuair a fhilleann an glao, caithfear an bufairís a chur ar ais ina riocht bhunaidh. Sraitheann `hio_buf` na sriantacha seo mar theip: bíonn seoltachanna cobhsaí thar a mbealach saolré, seoltar an t-ualach iomlán ar a ghéag arís agus aththógtha, agus ní shleachtaíonn aon éagóir ná cealaigh allocation.

## Príomhthréithe

- Ní fhágann an seoladh aon ailiús: gleacaíonn an leictreon an t-ualach iomlán, agus ní bhíonn tagairt chluasach ann le linn úsáid an núicléas.
- Seoltachan cobhsaí: ardaítear ualaigh inmheánacha go bloc roinnte sular seolann iad don núicléas; ní dhéanann bogadh an leictreona an pointeoir neamhbhailí.
- Radharc tiodhánach: stórtar éagthartaí i `u32`; ní dhéanann roinnt aonair aon socrú.
- Comhairle neamh-adamach: ar chatar amháin, coinnítear líon inallaithe le slán-uimhir, gan ordún adamach.
- Gan chópáil tríd an iomparach: ní dhéanann frithghníomhú ach uaineireacht a sheoladh; cuirear an bloc ar ais sa iomparach nuair a scaoiltear an radharc deiridh.
- Athfheidhmiú saor in oileáin: cinnitear díléaráid nó éirí as in-áit ar leithéid ghníomhach ard.
- Ní chailleann an bufairís ar éagóir: seolann an comhdhéantóir an earráid agus an bufairís le chéile ar ais.
- Roghach `bytes`: pacáil do `Bytes` agus `BytesMut`.

## Leagan comhaid

- `src/lib.rs`: aschur modúil; gach teip phoiblí á importáil ó bhun an crate.
- `src/error.rs`: `BufError` agus traschur go `io::Error`.
- `src/sys.rs`: glaochanna córais príobáideacha; amlach leathán mhór, léaráid agus scaoileadh bloc-leatháin, éirí as leatháin bhuan.
- `src/raw.rs`: `IoPair`, agus `ByteBuf` agus `ByteBufMut` faoi riarachán roghnach `bytes`.
- `src/aligned.rs`: `ALIGN_4K` agus `AlignedBuf`.
- `src/slice.rs`: `Slice` agus treiseacha roinnte `IoBufExt`, `IoBufMutExt` ar an dá thaobh léimha/scríobhtha.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` agus leictreacha `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` agus `CLASS_CNT`.
- `src/comb.rs`: ceithre theip chomhdhéantóra, agus `copy_managed` agus `copy_managed_pooled`.
- `examples/buf_basic.rs`: taispeáint iomlán in-oibrithe.

## Úsáid agus comhéag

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

Taispeáint iomlán in-oibrithe i [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Comhéag

### Stóráil ailíneáilte

Tá seoladh tosaigh `AlignedBuf` ailínithe le `ALIGN_4K` (4096 bheart); is 24 bheart é an struchtúr, in-úsáid le haghaidh léamh/scríobh díreach; gleacaíonn sé allocation mionsonrúil iomlán, féadann sé a bheith á shiúil thar snáithintí, ach ní roinneann sé bearta in-éireach.

- `try_with_cap` / `with_cap`: socróidh `cap` bheart, fad in-éireach nialas; nuair nach féidir an leagan a léiriú, tabharann an ceann is mó `BufError::CapOverflow`, agus déanann an ceann eile panic.
- `with_zeroed`: socróidh `cap` bheart agus nialas, fad in-éireach cothrom leis an toillead.
- `from_slice`: socróidh agus cóipeálfaidh `src`, fad in-éireach cothrom le fad an ghearra.
- `cap` / `len` / `is_empty`: toillead, fad in-éireach agus breaithne.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: seoladh an chéad bheart agus réamh-theanga in-éireach.
- `clear` / `truncate` / `set_len`: folaigh gach beart, gearr, déan cothromú ar an bhfad in-éireach; `set_len` is `unsafe`, má théann sé thar an toillead, gearraítear go dtí an toillead.
- `hint_hugepage`: iarr ar an núicléas an allocation a thacaigh le leatháin mhóra; `false` a chiallaíonn nach gcuirtear taca, gan cheadú, nó nach bhfuil aon bheart le hint.

Úsáideann fánaonn seoladh cluasach le `ALIGN_4K`; tá gearr nialas-faid léiteach fós bailí; tagann `Deref`, `AsRef` agus `AsMut` go léir chuig an réamh-theanga in-éireach. Is é `IoBuf` leictreon a sholáthraíonn seoladh, toillead agus fad; cuirtear `IoBufMut` an toillead iomlán chuig an núicléas ar a gcómh.

### Radharc tiodhánach

Coinníonn `Slice<B>` `start..end` thar an mbufairís bhunúsach; brúitear an dá éagthart i `u32`; is 32 bheart go díobh `Slice<Vec<u8>>`; ní dhéanann roinnt aonair aon socrú.

- `Slice::new` / `new_mut`: seiceáil an raon de réir an réamh-theanga nialaithe agus an toillead in-éireach; má théann sé thar an teorainn, tabharann `BufError::SliceOutOfBound`; má theastaíonn éagthart deiridh ón `u32`, tabharann `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: faigh an t-ualach nó é a úsáid; déanann an dá cheann is mó an radharc a dhéantach.
- `start` / `end` / `range`: éagthartaí absalúite sa mbufairís bhunúsach.
- `sub_slice` / `sub_slice_mut` / `flatten`: lean ar aghaidh ag roinnt, nó cuíonn dhá eangla radhairc i ngearr amháin.
- `IoBufExt::try_slice` / `slice`: gearr radharc as gach bufairís léamh-amháin; déanann `slice` panic ar égthartú.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: gearr radharc in-éireach as gach bufairís in-éireach.

Cumasaíonn `Slice` `IoBuf`, `IoBufMut` agus `SetLen`: nuair a bhraistear, bogtar an seoladh bunúsach go dtí an tús in-éireach; gleacaíonn an leictreon an allocation iomlán; nuair a athbheartaítear, tóghtar an radharc céanna ón leictreon.

### Veictear dé-threoshneach

Is é `IoPair<A, B>` péire dhá bhufairís, réimse oscailte, a fhéadann dhá théacs a sheoladh i nglao amháin.

- `new` / `into_inner`: pacáil agus tógáil ar an dá ualú.
- `IoVecBuf`: is 2 an `vec_len` i gcónaí; is é suim dá fhad nialaithe an `total_len`; scriobhann `into_raw_vec` go hard an dá réimse.
- `IoVecBufMut`: is é suim dá thaillead an `total_cap`; scriobhann `into_raw_mut_vec` go hard an dá réimse in-éireach; líonann `set_vec_len` an chéad chuid ar dtús ansin socróidh an dara cuid.

Nuair a bhraistear an chéad bufairís, ghlacann an coscomh an leictreon; má panic an dara ceann, cuireann an coscomh an chéad cheann ar ais — ní shleachtaíonn, ní dhéantar athscorthú.

### Ualú áitiúil

Níl `LocalBuf` agus `LocalBufMut` ach ar chatar amháin; bíonn comhairle tagartha i `Cell<u32>`; sainithe gan `Send` ná `Sync`.

Tá trí bhealach stórála ag `LocalBuf`: ualaigh nach bhfuil níos mó ná 23 baidrián (`INLINE_CAP`) coinnítear sa luach féin; gabhann ualach staiticiúil le `&'static [u8]`; teipíonn ualaigh níos mó isteach i mbloc roinnte. Tá dhá cheann ag bloic roinnte: cuireann bloic ghinearálta 16 baidrián de `RcShared` in éineacht leis an ualach san aghnuíocht chéanna, agus aghnaítear ceann scartha `DetachedShared` go hiomlán, a léiríonn go dtí bloic amha de mhéid cruinn. Níl ach `LocalBuf` a chuireann `Clone` i bhfeidhm: copáiltear ualach inléin baidrián ar bhadrián, roinneann ualach staiticiúil, agus ardóidh bloic roinnte an comhaireamh.

- `new` / `from_static`: ní dhéanann fánaonn allocation; ní dhéanann ualaigh staitseacha cóipeáil.
- `copy_from_slice`: copáiltear an t-ualach isteach sa luach inléin nó sa bhloc ghinearálta roinnte.
- `from_vec`: copáiltear ualaigh nach mbíonn níos mó ná `INLINE_CAP` go hinléin; glacann ualaigh níos mó le hathchuing `Vec` go díreach, gan aon chopaí agus gan aghnuíocht; déantar an chopaí ghinearálta ar veacal folamh agus scaoiltear a aghnuíocht féin.
- `len` / `is_empty` / `as_slice`: bearta in-éireach.
- `slice`: ualaigh inmheánacha → cóip nua inmheánach; ualaigh staitseacha agus bloic roinnte → gan chópáil, bloc roinnte +1 ar dtús ansin pointeoir ar aghaidh.
- `split_to` / `split_off`: ag pointe sonrach, roinn na bearta in-éireach ina dhá chuid; bloc roinnte → tagairt + agus pointeoir bog; ualaigh inmheánacha → cóip in-áit.
- `try_into_mut`: níl sé ríthiúnach ach amháin nuair atá an t-ualach ina bhloc ghinearálta roinnte nó ina bhloc cheann scartha agus `ref_cnt == 1`; fillear inléin, staiticiúil, nuair a bhfuil úinéirí eile fós ann, agus bloic poolaithe gan athrú. Scarann bloic cheann scartha an cheann freisin, agus déanann sí an comhráiteacht arís mar bhualán amha scríobhtha gan cheann, ag úsáid an áit chadhalacha agus an chumhachta bhunaidh. Nuair a n-éiríonn, má tá `len > 0`, tá gach rud ó `ptr` go deireadh na bloic scríofaíochtúla; má tá `len == 0`, scaoiltear an réigiún tosaigh go dírect.

`IoBuf::into_raw` do `LocalBuf`: ualaigh inmheánacha neamhnialas → ardaítear go bloc roinnte, ní dhéanann bogadh an leictreona an seoladh don núicléas neamhbhailí; fánaonn inmheánach → seoladh cluasach le fad nialas. Gníomhaíonn an leictreon `LocalRaw` an luach bunaidh iomlán; `from_raw` a fhilleann.

Níl bealach inléin ag `LocalBufMut`, agus ní chuireann sé `Clone` i bhfeidhm: aghnaíonn `with_cap` bloic amha gan cheann de mhéid cruinn `cap` baidrián nuair `cap > 0`, gan aon cheann a chur leis, mar sin téann iarratas 4 KiB go dírect isteach i gclás méide 4 KiB den ghiniúinín; ní dhéanann `cap == 0` aghnuíocht ar bith, mar an gcéanna le `new`. Scaoileann dí-ghníomhachtú aonairíoch an bloic amha go dírect.

- `len` / `cap` / `is_empty` / `remaining_mut`: fad in-éireach, toillead, breaithne, agus in-éireach fágtha.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: léamh/scríobh agus cothromú ar bhearta in-éireach; `set_len` is `unsafe`.
- `clear`: falaíonn gach baidrián, agus nuair gur é an t-únúinéir é, cuirtear an réigiún tosaigh saor ar an mbloc ar ais don chumhacht; scarann bloic cheann scartha an cheann freisin, agus déanann sí an comhráiteacht arís mar staid gan cheann.
- `reserve`: má tá an chumhacht fhágtha leor, ní aghnaítear; má é an t-únúinéir é agus tá an bhloc iomlán ináis, iompraítear an réigiún tosaigh ar ais go dtí tús na bloic agus scaoiltear é; ar a mhadh, aghnaítear bloic nua amha, tugtar an luach is mó as `len + additional`, `GROW_MIN` (64), agus faoi dhá an chumhacht seo chionn, agus copáiltear an réigiún tosaigh.
- `put_slice` / `put_u8`: cinntigh spás ar dtús, ansin cuir ar an gcéim.
- `split_to_frozen` / `freeze`: ghealaítear na chéad `at` baidrián nó an t-eangach iomlán i `LocalBuf` inléithe, agus ronnann sé an t-ábhar céanna leis an luach athraitheach gan aon chomhthartú; cuirtear ceann scartha le bloic gan cheann ag an gcéad uair a roinnítear, agus athraíonn `freeze` ualaigh nach mbíonn níos mó ná `INLINE_CAP` chun copáil inléin agus scaoileann an bloic amha.

Is é `LocalMutRaw` an leictreon don núicléas; `into_raw` do `LocalBufMut` seolann a réamh-theanga in-éireach; `into_raw_mut` seolann an toillead iomlán.

### Iomparach bloc-leathán

Is cúig theaghrann mhéide `SizeClass`; `CLASS_CNT` = 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` = 1, 2, 4, 16, 64 KB.
- `block_per_arena`: 64 bloc in aghaidh an iompairaigh leatháin do na trí theaghrán is mó; 32 do `K16`; 16 do `K64`.
- `arena_byte_len`: méid bloc × líon, i gcónaí iolraí de 4KB.
- `for_size`: an teaghrán is lú a bhfuil an méid ann; nialas nó > 64 KB → `None`.

`PoolCfg` a mhíníonn polasaí athfheidhmithe; `new` gan iomparacha leatháin a choinneáil mar réamhghnéis; athfheidhmiú tar éis dhá bheart saor in oileáin as a chéile.

- `with_min_keep_arena` / `min_keep_arena`: líon is lú iomparach leathán in aghaidh an theagranna le coinní mar shaor in oileáin.
- `with_idle_tick_min` / `idle_tick_min`: líon beart saor in oileáin as a chéile sular cheadófar athfheidhmiú.

Coimhdeann `BufPool` cúig áit bhloic phéige laistigh den núicléas amháin; maipálaidh gach áit bhloic phéige go dírect ón gcóras oibriúcháin, agus brúitear staid na m-bloic isteach i mbeirphictéir `u64`: beirpictéir inléin ar an mbacainn don chéad 64 áit bhloic phéige, agus an chuid eile i mbeirphictéir chomhlánaithe. Is cosáin te inléin iad an aghnuíocht agus an sábháil; ag sábháil, níl beirpictéir inléin a scríobhtar ach nuair a athraíonn áit bhloic phéige ó iomlán go folamh, agus ní thagann aon chás eile ar an mbeirphictéir. Coinnítear staid na m-bacainní i `UnsafeCell`, agus ní ghlactar aon úsáid ar leor ach uair amháin san iarratas céanna agus scoirithear láithreach, mar sin ní tharlóidh coinbhliú úsáide, agus ní bhailítear costais seiceála rith-ama `RefCell`; tá `handle_cnt` sa chéad réimse den struchtúr, agus comhroinneann sé an chéad chaighin líne le comhaireamh `Rc` agus réimse te den chéad bhacainn; ar an bhealach sábhálaithe, lúithear é ar dtús, ansin cinnteofar an sraigh siar staid fhólamh.

- `new` / `with_cfg` / `cfg`: cruthaigh an t-iomparach agus faigh nó socraigh an pholasaí.
- `alloc` / `alloc_for`: glacadh bloc san teaghrán sainaitithe nó san teaghrán is lú a fhreagraíonn don mhéid; an dara ceann → `None` do nialas agus méid sárthar.
- `trim_idle_rss`: glacann le léamh nanashúin monatónach; tuairceach an leibhéil arda le meán ghníomhach éifeachta; díléaráid iomparach saor in oileáin nó éirí as leatháin bhuan in-áit; filleann an líon athfheidhmithe.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: bloic ghníomhacha, iomparacha leathán léaráitithe, agus bearta léaráitithe.
- Clóin → comhairle +1; nuair a scaoiltear an cuingeach deiridh, díléaráíonn iomparacha gan aon ghníomh láithreach; scaolfaidh iomparacha gníomhacha nuair a seolann an chéad bhloc deiridh.
- Cumasaíonn `ReclaimHook`; `on_reclaim` → `trim_idle_rss`.

Is é `PooledBuf` an bloc in-éireach a ghlacadh; díréimíonn, frithghníomhann nó scaoiltear an leictreon → seoladh ar ais don iomparach.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: fad in-éireach, méid bloic, teaghrán, agus cothromú.
- `as_slice` / `as_mut_slice` / `set_len`: bearta in-éireach agus cothromú `unsafe`.
- `freeze`: frithghníomhaigh bearta in-éireach ina `LocalBuf`, cinn bloc le callback scaoilte custaim; fiú nuair a scaoiltear gach cuingeach iompair, cuireann an radharc deiridh an bloc ar ais sa iomparach ceart; fánaonn → seoladh díreach.
- Cumasaíonn `IoBuf`, `IoBufMut` agus `SetLen`; leictreon `PooledRaw` a ghlacann an t-ualach iomlán.

### Comhdhéantóirí

Cumasaíonn `ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` agus `WriteAtRentExt` do gach sruth oiriúnach go huathoibríneach; filleann `impl Future` naidiúnta, gan pacáistiú.

- `read_exact`: líonn sé an raon `0..buf_cap()`; sa chéad chuairt, tugtar an t-árasán go dírect don sruth, gan `Slice` air, agus nuair a bhíonn sé líonta, fillear; ní thagann sé isteach sa timpeallacht leanúnta ach nuair a bhíonn léamh páirteach ann nó `Interrupted`; má tá an chumhacht nialas, ríthiúnach go dírect; má théann sé thar `u32::MAX`, diúltaítear sula gcuirtear chuig an sruth; má chríochnaíonn an fhoins go luath, tugtar `UnexpectedEof`; má laghdaíonn an sruth an t-árasán, tugtar `InvalidData`.
- `write_all`: scríobhtar an réigiún tosaigh uilithe; sa chéad chuairt, tugtar an t-árasán go dírect freisin, agus nuair a scríobhtar go léir ag an am céanna, fillear; má nglacann an glacadóir gan aon baidrián, tugtar `WriteZero`.
- `write_vec_all`: scríobh an veictear iomlán de réir `total_len`; tar éis scríobh páirteach, folaíonn an cuar inmheánach na bearta a ghlacadh; leanann an chéad chuar eile ón bpointe ceart.
- `read_exact_at`: le `&self`, léamh áitiúil leanúnach ó `off`; bogann an éagthart de réir dul chun cinn; má théann suim éagthartha thar `u64` → `BufError::OffsetOverflow`.
- `write_all_at`: le `&mut self`, scríobh áitiúil mionsonrúil, gan scríobh mí-ordú ar an gcuineach céanna.

Má earráíonn aon mhodh, filleann an bufairís leis an earráid.

### Cóipeáil áriúil

`copy_managed` agus `copy_managed_pooled`: cuirtear an fuinneog a ghlacann an léitheoir áriúil ar gach glacadh isteach sa scríobh-chúigi; cóipeálfar an fuinneog go stóras sealadach ar dtús, ansin `consume` scart, ansin cuirtear chuig an scríobh-chúigi — ní úsáideann an scríobh an bufairís fhéideach an léitheora.

- `copy_managed`: ar an gcéad chuairt, aghnaítear `LocalBufMut` gan cheann 64 KB seasmhach mar árasán eagarthach, agus ansin gach chuairt, `clear` ansin `put_slice`.
- `copy_managed_pooled`: ar dtús, glacann an fuinneog méid ón iomparach sa teaghrán is lú a fhreagraíonn; má mhéadaíonn an fuinneog, ar a lúig go dtí `K64`; má théann sé thar gach teaghrán → `InvalidInput`; tá an stóras sealadach as an iomparach; ar teip nó cealaigh, seoladh díreach.
- Filleann an dá cheann an líon iomlán bearta a ghlac an scríobh-chúigi; má théann an comhairle thar `u64` → `InvalidData`.

Níl an t-éagsúlachadh ach an fhoinse stórais sealadaigh: bloc stáisiúin féin sa cheann is mó, bloc iompairaigh sa cheann eile.

### Lámhainn bheart roghnach

Má chumasaítear an riarachán roghnach `bytes`, cuíonn `ByteBuf` `Bytes` ath-athraithe agus `ByteBufMut` `BytesMut`, an dá ceann `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`; traschur dártaí le `Bytes`; cumasaíonn `IoBuf`, is é `Bytes` an leictreon.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; cumasaíonn `IoBuf`, `IoBufMut` agus `SetLen`; seoladh in-éireach a chlúdaíonn an toillead iomlán.

### Earráidí

Tá trí athrú ag `BufError`: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` agus `OffsetOverflow { off, delta }`; nuair a thrasfógraítear go `io::Error`, maidreann siad go léir go `InvalidInput`.
