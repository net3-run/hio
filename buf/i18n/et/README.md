[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio tööaeg puhverpõhikiht, mis ühetuumalisele sündmustsüklile pakub joonestatud salvestust, kompaktseid vaateid, mitteauatomilisi lokaalseid omanikke, lehekülgejoonestatud leheküljeblokkide püüdi ning kasti kasutamata lugemiskirjutuskombinatoore.

Valmislugemise ja kirjutamise väljakutsed: kuni tuum hoiab puhvrit, kasutajaasenduses ei tohi jätta eksklusiivset näitajat; tagasipöördumisel antakse puhver samas olekus tagasi. `hio_buf` kinnitab need piirangud tüüpide kaudu: aadress on eluajal stabiilne, omandus antakse tervikuna välja ja taastatakse, ebaõnnestumisel või tüttumisel ei leki ühtegi eraldust.

## Põhimõttelised tunnused

- Üleminek ei jäta aliaseid: sümbol hoiab kogu eralduse omanikuna, tuuma kasutamise ajal ei ole rippuvaid viideteid.
- Aadress on stabiilne: sisekoormus tõstetakse jagatud blokki enne tuulele üleandmist, sümboli eemaldamine ei kehtita näitajat.
- Kompaktne vaade: nihked salvestatakse `u32`-kauduna, korduv lõikamine ei eralda enam.
- Mittestauatomiline loendamine: ühel tuulal hoitakse omanikke arvu tavalise arvina, säästes auatomilisi juhiseid.
- Püüdi põhine nullkopeerimine: külmumine edastab ainult omanduse, blokk antakse tagasi püüdi, kui viimane vaade vabaneb.
- Vabaoleku taastamine: aktiivse kõrgeima taseme põhjal otsustatakse, kas lehekülgede maping tühistatakse või residentseid lehekülgi visatakse ära kohapeal.
- Ebaõnnestumisel ei kaota puhvrit: kombinator tagastab vea koos puhveriga.
- Valikuline `bytes`: pakub `Bytes` ja `BytesMut` mappu.

## Failide asukoht

- `src/lib.rs`: moodulite eksport, kõik avalikud tüübid imporditakse crate juurest.
- `src/error.rs`: `BufError` ja konversioon `io::Error`-iks.
- `src/sys.rs`: privaatseid süsteemikõnesid, suurette lehekülgede esitusi, leheküljeblokkide mapimist ja vabastamist, residentsete lehekülgede hävitamist.
- `src/raw.rs`: `IoPair` ning valikulise `bytes` sõltuvuse all olevad `ByteBuf` ja `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` ja `AlignedBuf`.
- `src/slice.rs`: `Slice` ning lugemis- ja kirjutuspoole lõikamise laiendusomadused `IoBufExt` ja `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` ning sümbolid `LocalRaw` ja `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ja `CLASS_CNT`.
- `src/comb.rs`: neli kombinatri omadust ning `copy_managed` ja `copy_managed_pooled`.
- `examples/buf_basic.rs`: täielik, töötav demo.

## Kasutamine ja liidesed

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

Täielik töötav demo leiate siit: [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Liidesed

### Jonestatud salvestus

`AlignedBuf` algusaadress on joonestatud `ALIGN_4K` (4096 baiti) järgi, struktuur hoiab 24 baiti, ette nähtud otse lugemiseks ja kirjutamiseks; see omab eksklusiivselt kogu eralduse, saab liikuda läbi voodete, kuid ei jaga kirjutatavaid baidi.

- `try_with_cap` / `with_cap`: eraldab `cap` baiti, nähtav pikkus on null; kui paigutus ei suuda seda esitada, tagastab esine `BufError::CapOverflow` ja teine paneb kohe paanikasse.
- `with_zeroed`: eraldab `cap` baiti ja initsialiseerib nullidega, nähtav pikkus võrdub mahtuvusega.
- `from_slice`: eraldab ja kopeerib `src`, nähtav pikkus võrdub viilu pikkusega.
- `cap` / `len` / `is_empty`: mahtuvus, nähtav pikkus ja tühjuse kontroll.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: esimese baidi aadress ja nähtav prefiks.
- `clear` / `truncate` / `set_len`: peidab kõik baidid, lühendab, reguleerib nähtavat pikkust; `set_len` on `unsafe`, kui ületab mahtuvust, lühendatakse mahtuvuseni.
- `hint_hugepage`: palub tuumel toetada seda eraldust suuretete lehekülgede abil, `false` tähendab, et toetamata, keelatud või ei ole baidi esitada.

Tühiväärtus kasutab rippuvat näitajat aadressiga `ALIGN_4K`, null pikkusega viil on siiski kehtiv; `Deref`, `AsRef` ja `AsMut` viitavad kõik nähtavale prefiksile. `IoBuf` sümbol on aadress, mahtuvus ja pikkus, `IoBufMut` annab lisaks kogu mahtvuse tuulele.

### Kompaktne vaade

`Slice<B>` salvestab aluspuhvri kohal `start..end`, kaks nihket pressitakse `u32`-ks, `Slice<Vec<u8>>` on täpselt 32 baiti, uuesti lõikamine ei eralda.

- `Slice::new` / `new_mut`: kontrollivad vahemikku vastavalt initsialiseeritud prefiksile ja kirjutatavale mahtuvusele; piiride ületamisel tagastatakse `BufError::SliceOutOfBound`, kui lõppnihe ei mahu `u32`-le, tagastatakse `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: võtavad tagasi või laenuvad omaniku, viimased kaks väljuvad vaatest.
- `start` / `end` / `range`: vaate absoluutsed nihked aluspuhvris.
- `sub_slice` / `sub_slice_mut` / `flatten`: lõikavad edasi või liidavad kaks vaatekihti üheks.
- `IoBufExt::try_slice` / `slice`: lõikavad iga lugemispuhvrist vaate, `slice` paneb piiride ületamisel paanikasse.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: lõikavad iga kirjutuspuhvrist kirjutatava vaate.

`Slice` implementeerib `IoBuf`, `IoBufMut` ja `SetLen`: kokku paneades nihutatakse alus-aadress nähtava alguspunkti juurde, sümbol hoiab kogu eralduse, taastamisel taastatakse sama vaade sümbooli põhjal.

### Kahe segmendi vektor

`IoPair<A, B>` on kahe puhvri paar, väljad on avalikud, ühe väljakutsiga saab esitada kaks segmenti.

- `new` / `into_inner`: pakivad ja võtavad tagasi kaks omanikku.
- `IoVecBuf`: `vec_len` on alati 2, `total_len` on kahe initsialiseeritud pikkuse summa, `into_raw_vec` kirjutab maksimaalselt kaks esimest.
- `IoVecBufMut`: `total_cap` on kahe mahtvuse summa, `into_raw_mut_vec` kirjutab maksimaalselt kaks kirjutatavat esimest, `set_vec_len` täidab esmalt esimese segmendi ja seejärel eraldab teise.

Esimese puhvri kokku panekust peab esmalt kaitsja hoidma sümbooli, kui teise kokku panek paneb paanikasse, taastab kaitsja esimese, ei leki ega vabasta korduvat.

### Lokaalne omanik

`LocalBuf` ja `LocalBufMut` kuuluvad ainult ühele tuulele, viideteluge salvestatakse `Cell<u32>`-s, tüüp on märgitud nii `Send`-i kui `Sync`-i mittetoeta.

`LocalBuf` on omab kolm salvestusviisi: mitte-rohkem kui 23 baadi (`INLINE_CAP`) koormus asub väärtuses; staatiline koormus laenab `&'static [u8]`; suurem koormus käib jagatud bloki sisse. Jagatud blokil on kaks pead: tavaline blokk hoiab 16-baidist `RcShared` ja koormust ühes eraldises, eraldatud peaga `DetachedShared` eraldatakse eraldi ja viitab täpselt suurusjärgus raamle. Ainult `LocalBuf` rakendab `Clone`: sisseehitatud koormus kopeeritakse baidi kaupa, staatiline koormus jagatakse, jagatud blokki viidete arvu suurendatakse.

- `new` / `from_static`: tühiväärtus ei eralda, staatiline koormus ei kopeerita.
- `copy_from_slice`: kopiereerib koormuse sisseehitatud väärtusse või tavalisse jagatud blokki.
- `from_vec`: mitte-rohkem kui `INLINE_CAP` koormus kopeeritakse sisseehitatult; suurem koormus võtab `Vec`i mälueraldise otse üle, ei kopeeri ega uuesti eralda; tühi vektor käsitletakse tavalise kopeerimisena ja vabastatakse iseeneslikult.
- `len` / `is_empty` / `as_slice`: nähtavad baidid.
- `slice`: sisekoormus kopeeritakse uude sisendväärtusse; staatiline ja jagatud blokk jagatakse nullkopeerimise kaudu, jagatud blokki loendur suureneb enne näitaja nihutamist.
- `split_to` / `split_off`: jagab nähtavad baidid kaheks määratud kohas, jagatud blokk lihtsalt suurendab viidet ja nihutab näitajat, sisekoormus kopeeritakse kohapeal.
- `try_into_mut`: õnnestub ainult siis, kui koormus on tavaline jagatud blokk või eraldatud peaga blokk ja `ref_cnt == 1`; sisseehitatud, staatiline, teiste omanikega ning poolidega blokid tagastatakse muutmata. Eraldatud peaga blokilt eemaldatakse ka pea, taastades algse baasaadressi ja võimsusega peata kirjutatava puhvri. Edukal juhul kui `len > 0` on kirjutatav `ptr`-st bloki lõpuni, `len == 0` korral taastatakse prefiks.

`LocalBuf` `IoBuf::into_raw` tõstab mittetühja sisekoormuse esmalt jagatud blokki, sümboli eemaldamine ei kehtita tuulele antud aadressi; tühi sisekoormus tagastab nullpikkusega rippuva aadressi. Sümbol `LocalRaw` hoiab täielikult algset väärtust, `from_raw` võtab selle otse tagasi.

`LocalBufMut`-il puudub sisseehitatud tee ja ta ei rakenda `Clone`-i: `with_cap` eraldab `cap > 0` korral otse täpselt `cap` baidi peata raambloki ilma ühegi peata, seega 4 KiB taotlus tabab täpselt eraldaja 4 KiB suurusklassi; `cap == 0` ei eralda midagi sarnaselt `new`-iga. Eksklusiivne lammutamine vabastab raambloki otse.

- `len` / `cap` / `is_empty` / `remaining_mut`: nähtav pikkus, mahtuvus, tühjuse kontroll ja allesjäänud kirjutatav.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: nähtavate baitide lugemine/kirjutamine ja pikkuse reguleerimine, `set_len` on `unsafe`.
- `clear`: peidab kõik baasid ja ainuke omanikuna arvestab bloki alguses vabanenud prefiksi uuesti võimsusega; eraldatud peaga blokilt eemaldatakse ka pea, taastades peata oleku.
- `reserve`: kui järelejäänud võimsus piisab, ei eralda; ainuke omanik ja kogu blokk piisab, eemaldatakse prefiks bloki algusesse ja vabastatakse; muidu eraldatakse uus raamblokk, võimsus määratakse `len + additional`, `GROW_MIN` (64) ja vanade võimsuse kahekordistuse maksimaalina, seejärel kopeeritakse prefiks.
- `put_slice` / `put_u8`: tagab esmalt ruumi, seejärel liidab.
- `split_to_frozen` / `freeze`: jäatab esimesed `at` baiti või kogu vahemiku lugemisemistele `LocalBuf`-iks, jagades muudatava väärtusega sama blokki ilma katkemata vahemikuta; peata blokk täidab eraldatud pea esimesel jagamisel, `freeze` muudab mitte-rohkem kui `INLINE_CAP` koormuse sisseehitatud kopeerimiseks ja vabastab raambloki.

`LocalMutRaw` on tuulele antav sümbol; `LocalBufMut` `into_raw` annab nähtava prefiksi, `into_raw_mut` annab kogu mahtvuse.

### Leheküljeblokkide püüd

`SizeClass` viie taseme blokki suuruse, `CLASS_CNT` on 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` on vastavalt 1, 2, 4, 16 ja 64 KB.
- `block_per_arena`: esimesed kolm taset iga leheküljebloki ala jaoks 64 blokki, `K16` 32 blokki, `K64` 16 blokki.
- `arena_byte_len`: bloki suurus korrutatud blokkide arvuga, alati 4 KB täisarvuline kordne.
- `for_size`: väikimaim tase, mis mahutab selle suuruse, null või üle 64 KB juures tagastatakse `None`.

`PoolCfg` kirjeldab taastustrateegiat, `new` vaikimisi ei säilita leheküljeblokke, taastamine toimub pärast kahte järjestikust vaba takti.

- `with_min_keep_arena` / `min_keep_arena`: iga taseme vabaoleku minimaalselt säilitatavate leheküljeblokkide arv.
- `with_idle_tick_min` / `idle_tick_min`: mitu järjestikust vaba takti peab mööduma enne taastamist.

`BufPool` hoiab ühel tuumal viie taseme lehtriblokke, iga lehtriblokk kaardistatakse otse tuumast, blokkide olek pressitakse `u64` bittkaardile: esimeste 64 lehtriblokki kasutussaadavused on sisseehitatud kausis, suurem hulk käib täiendava bittkaardi sisse. Eraldamine ja tagastamine on sisseehitatud kuumad teed; tagastamisel kirjutatakse kasutussaadavus ainult siis, kui lehtriblokk muutub täielt osaselt vabaks, muudel juhtudel bittkaarti ei puuduta. Kaus olek hoitakse `UnsafeCell`-is, iga operatsioon võtab sama kutse sees korra eksklusiivse laenu ja lõpetab kohe, ei tekita laenu konflikti ega maksa `RefCell`-i ajasõnade kontrolli; `handle_cnt` asub struktuuri esimeses väljas, jagab esimest vahemälu rida `Rc` loendajaga ja esimese kausi kuumade väljadega, tagastamistee loeb seda esmalt, enne kui otsustab, kas puudutada vabaolekut.

- `new` / `with_cfg` / `cfg`: loob püüdi ning loeb või määrab strateegia.
- `alloc` / `alloc_for`: laenab määratud taseme või väikimaima mahutava suurusega blokki, teine tagastab nulli ja üle 64 KB juures `None`.
- `trim_idle_rss`: võtab vastu moneotoonse nanosekundide lugemisnäidu, hindab kõrget taset täisarvulise eksponentsiaalse kaaluga liikuva keskmisena, tühistab vabade leheküljeblokkide mapingud või viskab residentseid lehekülgi kohapeal ära, tagastab taastatud arvu.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktiivsed blokid, mapitud leheküljeblokid ja mapitud baitide arv.
- Kloonimine suurendab ainult käepide loendurit; viimase käepide vabastamisel tühistatakse täielikult vaba leheküljeblokkide maping koheselt, hõivatud leheküljeblokid vabastavad ise viimase bloki tagastamisel.
- Implementeerib `ReclaimHook`-i, `on_reclaim` suunab edasi `trim_idle_rss`-i.

`PooledBuf` on laenatud kirjutatav blokk, hävitamine, külmumine või sümboli vabastamine annavad bloki tagasi leheküljeblokkide püüdi.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: nähtav pikkus, bloki suurus, tase ja pikkuse reguleerimine.
- `as_slice` / `as_mut_slice` / `set_len`: nähtavad baidid ja `unsafe` pikkuse reguleerimine.
- `freeze`: külmundab nähtavad baidid `LocalBuf`-iks, otsa asendatakse kohandatud vabastuskallbacki blokki pea; isegi kui kõik püüdi käepidemed vabastatakse, viimase vaate hävitamisel tagastatakse blokk õige leheküljeblokki püüdi, tühiväärtus antakse otse tagasi.
- Implementeerib `IoBuf`, `IoBufMut` ja `SetLen`; sümbol `PooledRaw` hoiab kogu blokki.

### Kombinatrood

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ja `WriteAtRentExt` implementeeritakse automaatselt kõigi vastavate voogude jaoks, tagastavad natiivse `impl Future`-i, kasti kasutamata.

- `read_exact`: täidab `0..buf_cap()`; esimesel käigul antakse puhver otse voogule ilma `Slice` ümbritsemata, täitmisel naabetakse, ainult osaline lugemine või `Interrupted` viib jätkuringlusse; võimsuse null naasab edukalt, `u32::MAX`-i ületamine keeldetakse enne esitamist; allika vara lõppu annab `UnexpectedEof`, voo poolt väiksemaks muutmine annab `InvalidData`.
- `write_all`: kirjutab kogu alguseiniitialiseeritud prefiksi; esimesel käigul antakse puhver otse, ühel kirjutamisel naabetakse; vastuvõtja ei poogu ühtegi baiti, annab `WriteZero`.
- `write_vec_all`: kirjutab `total_len` järgi terve vektori, osakirjutuse järel peidab sisemine kursor aktsepteeritud baidid, järgmine voor jätkab õigest kohast.
- `read_exact_at`: `&self` kaudu `off`-ist algav jättevaba lukitud lugemine, nihed nihkuvad edasiminekuga; nihkude summa `u64`-st ületades annab `BufError::OffsetOverflow`.
- `write_all_at`: `&mut self` kaudu eksklusiivne lukitud kirjutamine, väldib sama käepide kirjutuste kattumist.

Kõigi meetodite vea puhul tagastatakse puhver koos veaga.

### Haldatav kopeerimine

`copy_managed` ja `copy_managed_pooled` kirjutavad haldatava lugija iga laenu aken kirjutuspõhjale, aken kopeeritakse esmalt vahetusmällu, seejärel `consume`-ga tagasi, alles siis esitatakse kirjutamine, seega kirjutamine ei laenu lugija ringpuhvrit.

- `copy_managed`: esimesel voorul eraldab fikseeritud 64 KB peata `LocalBufMut` vahemälu, seejärel iga vooru `clear` järel `put_slice`.
- `copy_managed_pooled`: esimeses voorus valitakse püüdilt aken suurusega väikimaim mahutav blokk, aken suurenedes kuni `K64`-ni, kõigi tasemete ületamisel `InvalidInput`; vahetusblokk pärineb püüdilt, ebaõnnestumisel või tüttumisel antakse kohe tagasi.
- Mõlemad tagastavad kirjutuslõpu aktsepteeritud baitide koguarvu, loenduse `u64` ületamisel `InvalidData`.

Kahe vaheline erinevus on ainult vahetusmäluka: esimene loob oma kopaerakende, teine taaskasutab püüdi blokke.

### Valikuline baithoob

Valikulise `bytes` sõltuvuse kasutamisel mabib `ByteBuf` muutmatu `Bytes`-i, `ByteBufMut` mabib `BytesMut`-i, mõlemad on `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner` ning kahesuunaline konversioon `Bytes`-iga; implementeerib `IoBuf`, sümbol on `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementeerib `IoBuf`, `IoBufMut` ja `SetLen`, kirjutatav aadress katteb kogu mahtvuse.

### Vead

`BufError` kolm varianti: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ja `OffsetOverflow { off, delta }`, konversioonil `io::Error`-iks viitavad kõik `InvalidInput`-ile.
