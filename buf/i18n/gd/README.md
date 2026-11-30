[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Seata bhun-bhufar an ruathar hio, a' toirt seachad stòradh cothromach, seallaidhean teann, eileanachd ionadail neo-atomach, lòn bloigean duilleig cothromach le duilleag, is co-thagadairean leugh-sgrìobh gun chiste airson cearcall tachairtean aon-chèit.

Fhad 's a bheil an niùclás a' cumail a' bhufradh rè gairm leugh-sgrìobh crìochnach, chan urrainn don spàs-luchd-cleachdaidh comharra dligheach a chur air ais; an dèidh tilleadh, feumar a' bhufradh a chur air ais gu mionaideach. Tha `hio_buf` a' leaghadh nan cumhaichean sin nan seòrsaichean: seòladh seasmhach tro bheatha, eileanachd air a chur a-mach gu lèir is air ath-thogail, chan eil meach no cur às a' sgur roinnte.

## Na prìomh fheartan

- Chan eil co-theip air fhàgail ann an eadar-theachd: tha an comharra a' cumail eileanachd a' bhloc gu lèir, chan eil iomradh anail fad 's a bheil an niùclás a' cleachdadh.
- Seòladh seasmhach: tha an tasgadh ceadach air a thogail gu bloca co-roinnte mus tèid a chur chun niùclais; chan eil a' gluasad a' chomharra a' cur às don chomharra.
- Sealladh teann: sgaoileadh air a shàbhaladh ann an `u32`, chan eil gearradh eile a' roinn.
- Àireamh neo-atomach: a-staigh aon chèit, tha àireamhan àbhaisteach a' cumail àireamh nan eileanach, gan sàbhaladh bho àireamhan atomach.
- Lòn gun chòip: chan eil an stuth a' cur a-mach ach an eileanachd; tha an bloca air a chur air ais nuair a thèid an sealladh mu dheireadh a sgur.
- Ais-ghabhail falamh: air bunait an àrd-uisge ghnìomhaich, dearbhadh a bheil dì-mheòrachadh no caochlaidh nan duilleag còmhnaigich san àite.
- Chan eil meach a' call a' bhufradh: tha na co-thagadairean a' cur an mhearachd is a' bhufradh air adhart còmhla.
- `bytes` roghainneil: a' toirt còmhdach air `Bytes` is `BytesMut`.

## Cuir a-mach nan faidhealan

- `src/lib.rs`: eadar-dhèanadh nam moduilean, gach seòrach foillseachail air a lorg o chòrn a' chràite.
- `src/error.rs`: `BufError` is tionndadh gu `io::Error`.
- `src/sys.rs`: gairmean siostam prìobhaideach, comharran mòr-duilleig, meòrachadh is sgur nan duilleag-bhloc, caochlaidh nan duilleag còmhnaigich.
- `src/raw.rs`: `IoPair`, is `ByteBuf` is `ByteBufMut` fo bhuaidh `bytes` roghainneil.
- `src/aligned.rs`: `ALIGN_4K` is `AlignedBuf`.
- `src/slice.rs`: `Slice` is feartan leudachaidh gearraidh don taobh leugh is sgrìobh, `IoBufExt` is `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` is na comharran `LocalRaw` is `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` is `CLASS_CNT`.
- `src/comb.rs`: ceithir fheartan co-thagaire, is `copy_managed` is `copy_managed_pooled`.
- `examples/buf_basic.rs`: taisbeanadh coileanta a ghabhas ruith.

## Cleachdadh is eadar-aghaidh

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

Faigh an taisbeanadh coileanta a ghabhas ruith aig [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Eadar-aghaidh

### Stòradh cothromach

Tha seòladh toiseach `AlignedBuf` cothromach ri `ALIGN_4K` (4096 byte); tha an structair a' gabhail 24 byte, airson leugh is sgrìobh dìreach; tha e a' cumail a' bhloc gu lèir gu sònraichte, faodaidh e gluais eadar snàithnean, ach chan eil e a' co-roinn byte sgrìobhail.

- `try_with_cap` / `with_cap`: roinn `cap` byte, fad so-leabhair nialasach; nuair nach urrainn airson an cuir a-mach a chruthachadh, a' chiad fhear a' cur air ais `BufError::CapOverflow`, an dàrna a' pancaig gu dìreach.
- `with_zeroed`: roinn `cap` byte is an toiseach gu nialas, fad so-leabhair co-ionann ris an choimas.
- `from_slice`: roinn is còip `src`, fad so-leabhair co-ionann ri fhad a' ghearraidh.
- `cap` / `len` / `is_empty`: comas, fad so-leabhair is dearbhadh falamh.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: seòladh a' chiad byte is ro-cheann so-leabhair.
- `clear` / `truncate` / `set_len`: falach gach byte, gearradh, fhad so-leabhair a dh'atharrachadh; `set_len` na `unsafe`, ma thèid thar an choimas, gearraidh gu fhad an choimas.
- `hint_hugepage`: iarr air an niùclás a' roinneadh a bhith air a chur seachad le mòr-dhuilleag; `false` a' ciallachadh nach eil taic ann, gu bheil e air a dhiùltadh, no nach eil byte ann as urrainn comharra a chur orra.

Tha luach falamh a' cleachdadh comharra anail aig seòladh `ALIGN_4K`; tha gearradh fad nialasach laghail fhathast; `Deref`, `AsRef` is `AsMut` uile a' buntainn ris an ro-cheann so-leabhair. Is e seòladh, comas is fad a th' ann an comharra `IoBuf`; `IoBufMut` a' cur a' choimas gu lèir chun niùclais cuideachd.

### Seallaidhean teann

Tha `Slice<B>` a' sàbhaladh `start..end` os cionn a' bhufradh bunait, dà shgaoileadh air am pàcadh gu `u32`; `Slice<Vec<u8>>` dìreach 32 byte, chan eil gearradh eile a' roinn.

- `Slice::new` / `new_mut`: sgrùdadh na raon stèidhichte air an ro-cheann tùsach is comas sgrìobhail; thar chrìochan a' cur air ais `BufError::SliceOutOfBound`, ma tha an sgaoileadh deireannach a' falbh `u32`, a' cur air ais `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: gabh air ais no iarr eileanachd; an dithis mu dheireadh a' falbh bhon shealladh.
- `start` / `end` / `range`: sgaoileadh absalo an seallaidh sa bhufradh bunait.
- `sub_slice` / `sub_slice_mut` / `flatten`: lean gun gearradh, no dhà shealladh a cheangal ann an aon.
- `IoBufExt::try_slice` / `slice`: gearr sealladh bho gach bufradh leugh-a-mhàin; `slice` a' pancaig ma thèid thar crìochan.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: gearr sealladh sgrìobhail bho gach bufradh sgrìobhail.

Tha `Slice` a' cur an `IoBuf`, `IoBufMut` is `SetLen` an gnìomh: nuair a dh'bruthas e, a' putadh an seòladh bunait air adhart chun t-òir so-leabhair, tha an comharra a' cumail a' bhloc gu lèir, nuair a thilleas e, a' togail an aon sheallaidh a-rithist stèidhichte air a' chomharra.

### Beactar dà-phàirteach

Is e dà-phàirt de dhà bhufradh a th' ann an `IoPair<A, B>`, raointean fosgailte, aon ghairm a' seachdainean dà phàirt.

- `new` / `into_inner`: còmhdach is gabhail air ais dà eileanach.
- `IoVecBuf`: `vec_len` an-còmhla 2, `total_len` suim fhad dà phàirt tùsach, `into_raw_vec` a' sgrìobhadh gu farsaich dà ionad.
- `IoVecBufMut`: `total_cap` suim dà choimas, `into_raw_mut_vec` a' sgrìobhadh gu farsaich dà ionad sgrìobhail, `set_vec_len` a' lìonadh a' chiad phàirt an toiseach an uairs sin a' roinn an dàrna.

An dèidh a' chiad bhufradh a bhriseadh, tha an dìon a' cumail a' chomharra; ma phancaig an dàrna brisadh, dh'ath-thòisicheas an dìon an ciad fhear — chan eil sgur a' roinn ach chan eil sgur dà uair.

### Eileanachd ionadail

Tha `LocalBuf` is `LocalBufMut` a' buntainn ri aon chèit a-mhàin; tha àireamh iomraidh ann an `Cell<u32>`; tha an seòrach a' ciallachadh nach eil e na `Send` is nach eil e na `Sync`.

Tha trì dòighean stòraidh aig `LocalBuf`: tha bàraidean nach fheàrr ri 23 bhiot (`INLINE_CAP`) air an cumail sa luach; tha bàraidean staitigeach a' faighinn `&'static [u8]`; tha bàraidean nas motha air an cur a-steach do bhlocaichean roinnte. Tha dà sheòrs de chin aig blocaichean roinnte: chuireas blocaichean àbhaisteach 16 bhiot de `RcShared` is an bàradh sa stèidh aon; tha cinn air falbh `DetachedShared` air a stèidheadh gu h-eadar-dhealaichte, a' comharrachadh bloc amhaireach de mheud ceart. Chan eil ach `LocalBuf` a' cur `Clone` an gnìomh: thèid bàraidean sa luach a chopaigeadh bhiot air bhiot, thèid bàraidean staitigeach a roinn, agus thèid cunntas a mheudachadh air blocaichean roinnte.

- `new` / `from_static`: chan eil luach falamh a' roinn; chan eil tasgadh seasmhach a' còip.
- Tha `copy_from_slice` a' copaidh a' bhàraidh a-steach don luach sa luach no do bhloc roinnte àbhaisteach.
- Tha `from_vec` a' copaidh gu h-innse a-muigh bàraidean nach fheàrr ri `INLINE_CAP`; tha bàraidean nas motha a' gabhail thairis stèidh dhealaichte a' `Vec` gun chopaigeadh no ath-stèidheadh; tha beacaidh fhalamh air a làimhseachadh mar chopaigeadh àbhaisteach is a' leigeil ma th' air fhèin.
- `len` / `is_empty` / `as_slice`: byte so-leabhair.
- `slice`: tasgadh ceadach air a chòipeachadh gu luach ceadach ùr; tasgadh seasmhach is bloc co-roinnte co-roinnte gun chòip; bloca co-roinnte air a mheudachadh an toiseach an uairs a bheir e an comharra air adhart.
- `split_to` / `split_off`: na byte so-leabhair air an roinn ann an dà leaghan aig an àite sònraichte; bloca co-roinnte dìreach iomradh a' meudachadh is an comharra a ghluasad; tasgadh ceadach air a chòipeachadh san àite.
- Tha `try_into_mut` a' fàs soirbheachail a-mhàin nuair a tha am bàradh na bhloc roinnte àbhaisteach no na bhloc le cinn air falbh is `ref_cnt == 1`; thèid bàraidean sa luach, staitigeach, le ùidhrichean eile fhathast, is blocaichean àmhainn a thilgeil mar as àbhaist. Thèid cinn air falbh a dhìol às an t-suidheachadh aig an aon àm, a' toirt air ais mar bhùfar sgrìobhaidh gun chin aig an seòladh bun is an cumail as tùs. Nuair a bheir e soirbheachadh, ma `len > 0` tha sgrìobhadh comasach bho `ptr` gu deireadh a' bhloc, ma `len == 0` thèid a' phrìomh-phàirt a ghlanadh gu dìreach.

`IoBuf::into_raw` aig `LocalBuf` a' togail tasgadh ceadach nach eil falamh gu bloca co-roinnte an toiseach; chan eil a' gluasad a' chomharra a' cur às don sheòladh a chaidh a chur chun niùclais; ceadach falamh a' cur air ais seòladh anail fad nialasach. Tha an comharra `LocalRaw` a' cumail an luach tùsail gu lèir; `from_raw` a' gabhail air ais gu dìreach.

Chan eil slighe sa luach aig `LocalBufMut`, chan eil `Clone` a' cur an gnìomh: nuair `cap > 0`, thèid `with_cap` stèidh a dhèanamh de bhiot `cap` de bhloc amhaireach gun chin, gun chin sam bith air a chur ris, mar sin bidh iarrtas 4 KiB a' bualadh ri gèine 4 KiB aig an t-seòrsaichear gu mìn; chan eil `cap == 0` is `new` a' stèidheadh dad. Thèid an leaghadh sònraichte a leigeil ma th' sa bhiot amhaireach gu dìreach.

- `len` / `cap` / `is_empty` / `remaining_mut`: fad so-leabhair, comas, dearbhadh falamh is sgìr sgrìobhail a tha air fhaid.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: leugh is sgrìobh byte so-leabhair is fhad a dh'atharrachadh; `set_len` na `unsafe`.
- Tha `clear` a' falach gach bhiot, is ma 's e an t-ùidhrich a' aon e, a' cur a' phrìomh-phàirt aig toiseach a' bhloc air ais don chumail; thèid cinn air falbh a dhìol aig an aon àm, a' toirt air ais gu staid gun chin.
- Ma tha cumail le fànaidh gu leòr, cha mhìnichear dad; ma 's e an t-ùidhrich a' aon e is ma tha am bloc gu lèir gu leòr, thèid a' phrìomh-phàirt a ghluasad air ais gu toiseach a' bhloc is a' phrìomh-phàirt a ghlanadh; ma chan eil, thèid bloc amhaireach ùr a stèidheadh, le cumail mar as motha de `len + additional`, `GROW_MIN` (64), is dà uiread den chumail a bha ann roimhe, agus thèid a' phrìomh-phàirt a chopaigeadh.
- `put_slice` / `put_u8`: cinntich àite an toiseach an uairs cuir ris.
- Tha `split_to_frozen` / `freeze` a' gèil an t-suim a' chiad `at` bhiot no an t-suim gu lèir mar `LocalBuf` a' leughadh a-mhàin, a' roinn an aon bhloc ris an luach atharraichte gun a' raon a' bualadh; thèid cinn air falbh a chur ris nuair a roinneas bloc gun chin a' chiad uair, is thèid `freeze` a chopaigeadh gu h-innse a-muigh is a' leigeil ma th' am bloc amhaireach airson bàraidean nach fheàrr ri `INLINE_CAP`.

Is e `LocalMutRaw` an comharra a chaidh a chur chun niùclais; `into_raw` aig `LocalBufMut` a' cur a ro-cheann so-leabhair air adhart, `into_raw_mut` a' cur a' choimas gu lèir air adhart.

### Lòn duilleag-bhloc

Is e `SizeClass` còig clàsan meud bhloc, `CLASS_CNT` = 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` = 1, 2, 4, 16 is 64 KB.
- `block_per_arena`: 64 bloca gach lòn duilleag-bhloc airson a' chiad trì, 32 bloca airson `K16`, 16 bloca airson `K64`.
- `arena_byte_len`: meud a' bhloc × àireamh bhloc, an-còmhla iomradh slàn de 4KB.
- `for_size`: an clàras as lugha a ghabh an meud sin; nialas no thar 64 KB a' cur air ais `None`.

Tha `PoolCfg` a' mìneachadh poileasais ais-ghabail; `new` gu dìleab chan eil e a' cumail lòn duilleag-bhloc; fad dà bheant falamh còmhla an uairs a thèid ais-ghabhail.

- `with_min_keep_arena` / `min_keep_arena`: àireamh lòn duilleag-bhloc as lugha a chan fhaodar a bhith nas lugha airson gach clàras nuair a thann a fhalamh.
- `with_idle_tick_min` / `idle_tick_min`: cia mheud beant falamh còmhla a dh'fheumar mus tèid ais-ghabhail a leigeil maith.

Tha `BufPool` a' cumail còig ìre de roinnean blocaichean-làir aig aon chrìochan, tha gach roinn a' mapadh gu dìreach bhon niùclais, tha staid nam blocaichean air a phasgadh ann am bitmap `u64`: tha bittichean fa leth den chiad 64 roinn-làir sa luach air an bhogsa, tha na h-àirdean a' dol a-steach do bhiotmapa a bharrachd. Tha stèidh is toirt air air ais nan slighean teinne sa luach; nuair a thèid a thoirt air ais, chan eil ach nuair a dh'fhuasglas roinn-làir bho làn gu fa leth a' sgrìobhadh bitt fa leth, ann an suimean eile chan eil an bitmap air a bhrùthadh. Tha staid a' bhogsa ann an `UnsafeCell`, bha gach gnìomh a' gabhail aon fhaighne sònraichte taobh a-staigh an gairme aon is a' crìochnachadh sa bhad, chan eil faighneachd a' bualadh, chan eil sealladh runtime `RefCell` air a phàigheadh; tha `handle_cnt` air a chur mar a' chiad raon den structar, a' roinn a' chiad shreath chumail ris an chunntas `Rc` is an raon teth den bhogsa a' chiad uair, leughas a' slighe toirt-air-ais e an toiseach, an uair sin thèid a dhearbhadh a bheil staid shìthichte air a bhrùthadh.

- `new` / `with_cfg` / `cfg`: cruthaich a' lòn is leugh no suidhich am poileasaidh.
- `alloc` / `alloc_for`: iarr bloca den chlàras sònraichte no den chlàras as lugha a ghabh an meud; an dàrna a' cur air ais `None` airson nialas is meudan ro mhòr.
- `trim_idle_rss`: gabh leugh nanoseconds monotonach; meudachadh àrd-uisge le cuibheas easponantach cuaimhichte gluais eadar-àireamh; dì-mheòrachadh lòn falamh no caochlaidh duilleagan còmhnaigich san àite; cur air ais àireamh na h-ais-ghabhal.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: blocaichean gnìomhach, lòn duilleag-bhloc meòrachadh is àireamh byte meòrachadh.
- Clònochan dìreach a' meudachadh àireamh nan làimh; nuair a thèid an làmh mu dheireadh a sgur, lòn falamh gu tur air a dhi-mheòrachadh sa bhad; lòn trang air a sgur gu fèin-fhulachadh nuair a thilleas a' bhloc mu dheireadh.
- A' cur `ReclaimHook` an gnìomh; `on_reclaim` a' toir air adhart gu `trim_idle_rss`.

Is e `PooledBuf` bloca sgrìobhail air a dh'fhaighinn; dì-dhèanta, stuth, no sgur a' chomharra — uile a' cur a' bhloc air ais don lòn duilleag-bhloc.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: fad so-leabhair, meud a' bhloc, clàras is fhad a dh'atharrachadh.
- `as_slice` / `as_mut_slice` / `set_len`: byte so-leabhair is fhad a dh'atharrachadh `unsafe`.
- `freeze`: na byte so-leabhair air an stuthadh gu `LocalBuf`, an ceann air atharrachadh gu ceann bloca le cùis-eagrais sgur cusgair; eadhon ma thèid gach làmh a' lùin a sgur, nuair a thèid an sealladh mu dheireadh a dhì-dhèanta, tha e a' cur a' bhloc air ais don lòn ceart; luach falamh air a chur air ais gu dìreach.
- A' cur `IoBuf`, `IoBufMut` is `SetLen` an gnìomh; tha an comharra `PooledRaw` a' cumail a' bhloc gu lèir.

### Co-thagadairean

Tha `ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` is `WriteAtRentExt` air an cur an gnìomh gu fèin-ghluasadach air gach sruth fhreagarrach; a' cur air ais `impl Future` tùsail, gun chiste.

- Tha `read_exact` a' lìonadh `0..buf_cap()`; anns a' chiad chuairt thèid am bùfar a thairgheadh gu dìreach don sruth gun `Slice`, nuair a thèid e a lìonadh thèid a thilgeadh, chan eil ach leughadh pàirteach no `Interrupted` a' dol a-steach don chuairleachd leantainn; ma tha cumail neoni, soirbheachas sa bhad, ma tha e os cionn `u32::MAX` thèid a dhiùltadh mus tèid e a chur; ma thèid an tùs air ais ro thric thèid `UnexpectedEof` a chur, ma thèid an sruth a' bùfar a dh'fhaidiceadh thèid `InvalidData` a chur.
- Tha `write_all` a' sgrìobhadh a' phrìomh-phàirt air a chur ann gu lèir; anns a' chiad chuairt thèid am bùfar a thairgheadh gu dìreach, nuair a sgrìobhas e aon uair thèid a thilgeadh; ma gheibh an t-òrach aon bhiot gu b' fheàrr thèid `WriteZero` a chur.
- `write_vec_all`: sgrìobh am beactar gu lèir a rèir `total_len`; an dèidh sgrìobhadh pàirteach, tha cuirsidh in-imche a' falach nan byte a ghabh e, an ath-thuras a leantainn on àite ceart.
- `read_exact_at`: le `&self`, leugh leantainneach stèidhichte air `off`, sgaoileadh a' gluasad le adhartas; ma thèid suim sgaoileadh thar `u64`, `BufError::OffsetOverflow`.
- `write_all_at`: le `&mut self`, sgrìobhadh stèidhichte gu sònraichte, eileamaid sgrìobhadh air an aon làimh a sheachnadh.

Nuair a thachras mearachd airson gin de na dòighean, a' bhufradh air a chur air ais còmhla ris a' mhhearachd.

### Còipeadh riaghlaidh

Tha `copy_managed` is `copy_managed_pooled` a' sgrìobhadh an uinneig a bheir an leughadair riaghlaichte a-mach gach turas don t-sgrìobhadair; an uinneig air a còipeachadh don chruach-tùis an toiseach, an uair sin `consume` air a cheangal, an uair sin a sheachdain don sgrìobhadair; mar sin chan eil an sgrìobhadair a' toirt iarrt air bhufradh fàinne an leughadair.

- Tha `copy_managed` a' stèidheadh `LocalBufMut` gun chin de 64 KB seasmhach san chiad chuairt mar làraimh eadar-amais, an uair sin gach cuairt `clear` an uair sin `put_slice`.
- `copy_managed_pooled`: an turas ciad, gabh a' bhloc as lugha a ghabh meud an uinneig bhon lòn; nuair a mhòthaicheas an uinneig, suas gu `K64`; thar a h-uile clàras, `InvalidInput`; is e bloca on lòn a th' anns a' chruach-tùis, air meach no cur às air a chur air ais gu dìreach.
- Tha iad uile a' cur air ais suim nan byte a ghabh an sgrìobhadair; ma thèid an àireamh thar `u64`, `InvalidData`.

'S e tùs a' chruach-tùis an eadar-dhealachadh eatarra: bidh an ciad fhear a' cruthachadh bloca cruach fhèin; bidh an dàrna a' cleachdadh blocaichean lùin a-rithist.

### Còmhdach byte roghainneil

Nuair a chuirear an eis-air `bytes` roghainneil an gnìomh, tha `ByteBuf` a' cumail `Bytes` neo-atharrach, tha `ByteBufMut` a' cumail `BytesMut`, tha iad uile `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, is tionndadh dà-thaobh le `Bytes`; a' cur `IoBuf` an gnìomh, is e `Bytes` an comharra fhèin.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; a' cur `IoBuf`, `IoBufMut` is `SetLen` an gnìomh, seòladh sgrìobhail a' còmhdach a' choimas gu lèir.

### Mearachdan

Tha trì seòrsaichean aig `BufError`: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` is `OffsetOverflow { off, delta }`; nuair a thionndaidhear gu `io::Error`, tha iad uile a' map gu `InvalidInput`.
