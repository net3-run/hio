[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio sitt grunnleggjande bufferlag for køyretida, med justert lagring, kompakte visningar, ikkje-atomiske lokale eigarar, sidejustert sideblokkpool og lese-/skrivekombinatorar utan boksing for einkjerna hendingssløyfe.

Ved fullføringsbaserte lese-/skrivekall kan ikkje brukarrommet stå att med ein eksklusiv peikar medan kjernen held bufferet, og etter retur skal bufferet gjevast tilbake uendra. `hio_buf` fest desse krava i typane: adressa er stabil gjennom heile levetida, eigarskapet blir gjeve frå seg i sin heilskap og bygd opp att, og verken feil eller avbrot lekk tildelingar.

## Kjernefunksjonar

- Overlevering utan alias: tokenet held heile eigarskapet til blokka, og det finst ingen dinglande referansar medan kjernen brukar ho.
- Stabile adresser: inline-nyttelast blir fremja til delt blokk før ho blir gjeven til kjernen, og å flytte tokenet ugyldiggjer ikkje peikaren.
- Kompakt visning: offset blir lagra som `u32`, og gjenteke slicingar tildeler ikkje på nytt.
- Ikkje-atomisk teljing: på éin kjerne blir eigartalet halde med vanlege heiltal, slik at atominstruksjonar ikkje trengst.
- Pool-basert nullkopiering: frysing overfører berre eigarskapet, og blokka blir gjeven tilbake når den siste visninga blir frigjeven.
- Gjenvinning ved ledig kapasitet: det aktive høgvassmerket avgjer om residente sider skal avmappast eller forkastast på staden.
- Bufferet går ikkje tapt ved feil: kombinatorane gjev feilen og bufferet tilbake saman.
- Valfri `bytes`: gir omslag for `Bytes` og `BytesMut`.

## Filstruktur

- `src/lib.rs`: moduleksportar, alle offentlege typar blir importerte frå crate-rota.
- `src/error.rs`: `BufError` og konvertering til `io::Error`.
- `src/sys.rs`: private systemkall, hugepage-hint, mapping og frigjering av sideblokker og forkasting av residente sider.
- `src/raw.rs`: `IoPair`, samt `ByteBuf` og `ByteBufMut` med den valfrie `bytes`-avhengnaden.
- `src/aligned.rs`: `ALIGN_4K` og `AlignedBuf`.
- `src/slice.rs`: `Slice` og slice-utvidings-traitane `IoBufExt` og `IoBufMutExt` for høvesvis lesing og skriving.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` og tokena `LocalRaw` og `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` og `CLASS_CNT`.
- `src/comb.rs`: dei fire kombinator-traitane, samt `copy_managed` og `copy_managed_pooled`.
- `examples/buf_basic.rs`: komplett køyrbar demo.

## Bruk og grensesnitt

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

Sjå [examples/buf_basic.rs](../../examples/buf_basic.rs) for ein komplett køyrbar demo.

## Grensesnitt

### Justert lagring

`AlignedBuf` har startadressa justert etter `ALIGN_4K` (4096 byte), strukturen er på 24 byte og er meint for direkte lesing og skriving; han eig heile tildelinga åleine, kan flyttast mellom trådar, men deler ikkje skrivbare byte.

- `try_with_cap` / `with_cap`: tildeler `cap` byte med synleg lengd null; når layouten ikkje kan representerast, returnerer den første `BufError::CapOverflow`, medan den siste panikkerer direkte.
- `with_zeroed`: tildeler `cap` byte og nullinitialiserer dei; synleg lengd er lik kapasiteten.
- `from_slice`: tildeler og kopierer `src`; synleg lengd er lik lengda på slicen.
- `cap` / `len` / `is_empty`: kapasitet, synleg lengd og sjekk av om bufferet er tomt.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adressa til første byte og det synlege prefikset.
- `clear` / `truncate` / `set_len`: gøymer alle byte, kortar av og justerer synleg lengd; `set_len` er `unsafe`, og blir avkorta til kapasiteten ved overskriding.
- `hint_hugepage`: ber kjernen om å underbygge tildelinga med store sider; `false` tyder at dette ikkje er støtta, vart avvist, eller at det ikkje finst byte å gje hint om.

Ein tom verdi brukar ein dinglande peikar med adresse `ALIGN_4K`, og slicar med null lengd er framleis gyldige; `Deref`, `AsRef` og `AsMut` peikar alle på det synlege prefikset. Eit `IoBuf`-token er adresse, kapasitet og lengd, medan `IoBufMut` i tillegg gjev heile kapasiteten til kjernen.

### Kompakte visningar

`Slice<B>` lagrar `start..end` oppå det underliggjande bufferet, med to offset pressa inn i `u32`; `Slice<Vec<u8>>` er nøyaktig 32 byte, og ny slicing tildeler ikkje.

- `Slice::new` / `new_mut`: kontrollerer området høvesvis mot det initialiserte prefikset og den skrivbare kapasiteten; utanfor grensene gir `BufError::SliceOutOfBound`, og når slutt-offsetet ikkje får plass i `u32`, blir `CapOverflow` returnert.
- `into_inner` / `as_inner` / `as_inner_mut`: hentar tilbake eller lånar eigaren; dei to siste går ut or visninga.
- `start` / `end` / `range`: dei absolutte offseta til visninga i det underliggjande bufferet.
- `sub_slice` / `sub_slice_mut` / `flatten`: held fram med slicing, eller slår saman to visningslag til eitt.
- `IoBufExt::try_slice` / `slice`: lag ei visning for kvart skrivebeskytta buffer; `slice` panikkerer når området er utanfor grensene.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: lag ei skrivbar visning for kvart skrivbare buffer.

`Slice` implementerer `IoBuf`, `IoBufMut` og `SetLen`: ved nedbryting blir den underliggjande adressa flytt fram til synleg start, tokenet held heile tildelinga, og ved gjenoppretting blir same visninga bygd opp att etter tokenet.

### Todelt vektor

`IoPair<A, B>` er eit par med to buffer, felta er offentlege, og begge segmenta kan sendast inn i eitt kall.

- `new` / `into_inner`: pakkar inn og hentar tilbake dei to eigarane.
- `IoVecBuf`: `vec_len` er alltid 2, `total_len` er summen av dei to initialiserte lengdene, og `into_raw_vec` skriv høgst to oppføringar.
- `IoVecBufMut`: `total_cap` er summen av dei to kapasitetane, `into_raw_mut_vec` skriv høgst to skrivbare oppføringar, og `set_vec_len` fyller først det første segmentet før det andre blir tildelt.

Etter at det første bufferet er brote ned, held ein guard på tokenet; om nedbrytinga av det andre panikkerer, byggjer guarden det første opp att, slik at det verken lekk eller blir dobbelt frigjeve.

### Lokale eigarar

`LocalBuf` og `LocalBufMut` høyrer berre til éin kjerne, referanseteljinga ligg i `Cell<u32>`, og typane er markerte som verken `Send` eller `Sync`.

`LocalBuf` har tre lagringsmåtar: last på inntil 23 byte (`INLINE_CAP`) lagast inne i verdien; statiske lastar lånar `&'static [u8]`; større lastar lagast i delte blokkar. Delte blokkar har to hovudtypar: vanlege blokkar lagar 16 byte `RcShared` og lasta i same allokering, medan separert hovud `DetachedShared` blir allokert for seg åleine og peikar mot ein råblokk av nøyaktig storleik. Berre `LocalBuf` implementerer `Clone`: inlinelast kopierast byte for byte, statiske lastar delast, referansetalet på delte blokkar aukast med éin.

- `new` / `from_static`: tomme verdiar tildeler ikkje, og statisk nyttelast blir ikkje kopiert.
- `copy_from_slice`: kopierer lasta inn i inlinverdi eller vanleg delt blokk.
- `from_vec`: last på inntil `INLINE_CAP` kopierast inlinest; større lastar tek direkte eigarskap over `Vec` si heap-allokering, kopierer ikkje og allokerer ikkje på nytt; tom vektor blir hanelt som vanleg kopiering og frigitt sjølv.
- `len` / `is_empty` / `as_slice`: synlege byte.
- `slice`: inline-nyttelast blir kopiert til ein ny inline-verdi; statisk nyttelast og delte blokker blir delte utan kopiering, og for delt blokk blir teljaren auka med éin før peikaren flyttast fram.
- `split_to` / `split_off`: deler dei synlege byta i to på den oppgjevne posisjonen; delte blokker aukar berre referansen og flyttar peikaren, medan inline-nyttelast blir kopiert på staden.
- `try_into_mut`: vellykkast berre når lasta er ein vanleg delt blokk eller ein separert-hovud-blokk og `ref_cnt == 1`; inlin, statisk, med andre eigarar, og poola blokkar blir returnert som dei er. Ein separert-hovud-blokk blir også separert frå hovudet og gjenoppregt som hovudlaus skrivebar buffert ved opphavleg base og kapasitet. Ved suksess: `len > 0` gjer alt frå `ptr` til blokkeinde skrivebart; `len == 0` henter prefikset direkte tilbake.

`IoBuf::into_raw` for `LocalBuf` fremjar først ikkje-tom inline-nyttelast til delt blokk, slik at å flytte tokenet ikkje ugyldiggjer adressa som er gjeven til kjernen; tom inline returnerer ei dinglande adresse med lengd null. Tokenet `LocalRaw` held heile den opphavelege verdien, og `from_raw` hentar han direkte tilbake.

`LocalBufMut` har ingen inlin-sti, og implementerer ikkje `Clone`: `with_cap` allokerer direkte nøyaktig `cap` byte som ein hovudlaus råblokk når `cap > 0`, utan noko hovud, slik at ein 4 KiB-forespurnad treffer nøyaktig 4 KiB-størrelsklassen hos allokeraren; `cap == 0` allokerer ikkje, på same måte som `new`. Einaukastig destruksjon frir råblokka direkte.

- `len` / `cap` / `is_empty` / `remaining_mut`: synleg lengd, kapasitet, sjekk av tomme og attverande skrivbar kapasitet.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: lesing og skriving av synlege byte samt lengdejustering; `set_len` er `unsafe`.
- `clear`: skjuler alle byte, og når objektet er den einaste eigaren, tel den tomme prefikset ved blokkstarta tilbake i kapasiteten; ein separert-hovud-blokk blir også separert frå hovudet og gjenoppregt i hovudlaus tilstand.
- `reserve`: når gjenværande kapasitet er nok, allokerer ikkje; er objektet den einaste eigaren og heile blokka er stor nok, flyttar prefikset tilbake til blokkstarta og henter prefikset tilbake; annars allokerer ein ny råblokk, med kapasitet som maksimum av `len + additional`, `GROW_MIN` (64) og det doble av den gamle kapasiteten, og kopierer deretter prefikset.
- `put_slice` / `put_u8`: sikrar plass først og legg deretter til.
- `split_to_frozen` / `freeze`: fryser de `at` første byte eller heile segmentet til ein berre-les `LocalBuf`, del same blokk som den variabelle verdien, og områda overlappar ikkje; ein hovudlaus blokk får ein separert hovud ved første deling; `freeze` for last på inntil `INLINE_CAP` kopierer inlinest og frir råblokka.

`LocalMutRaw` er tokenet som blir gjeve til kjernen; `into_raw` for `LocalBufMut` gjev frå seg det synlege prefikset, medan `into_raw_mut` gjev frå seg heile kapasiteten.

### Sideblokkpool

`SizeClass` er fem blokkstorleiksklassar, og `CLASS_CNT` er 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` er høvesvis 1, 2, 4, 16 og 64 KB.
- `block_per_arena`: dei tre første klassane har 64 blokker per arena, `K16` har 32 blokker og `K64` har 16 blokker.
- `arena_byte_len`: blokkstorleik gonga med tal blokker, alltid eit heiltalsmultiplum av 4 KB.
- `for_size`: den minste klassen som har plass til storleiken; null eller over 64 KB gir `None`.

`PoolCfg` beskriv gjenvinningsstrategien; `new` held som standard ikkje på nokon arena, og gjenvinn først etter to ledige tikkar på rad.

- `with_min_keep_arena` / `min_keep_arena`: minste talet arenaer som skal haldast per klasse når ho er ledig.
- `with_idle_tick_min` / `idle_tick_min`: kor mange ledige tikkar på rad som må gå før gjenvinning er tillate.

`BufPool` held fem nivå med sideblokk-område innan éin kjerne; kvart sideblokk-område blir direkte kartlagt frå kjernen, og blokkstatus pressast inn i ein `u64`-bitmaske: dei første 64 sideblokk-områda sine tilgjengelege bitar er inline i haket, medan fleire går inn i ein supplementær bitmaske. Allokering og returnering er inlin varmløypar; ved returnering skriv berre sideblokk-området ein tilgjengeleg bit når det går frå fullt til å ha ledige blokkar, annars rører ein ikkje bitmasken. Haketstatus ligg i `UnsafeCell`; kvar operasjon tek berre eitt eksklusive lånes i same kallet og sluttar det straks, slik at det oppstår ingen lånekollisjonar og ein betaler ikkje `RefCell` sine runtime-sjekkar; `handle_cnt` er plassert som første felt i strukturen, og del første cache-line med `Rc`-teljar og det varme feltet i det første haket; returneringsløypa les den først, og avgjer deretter om å røre ledigstatusen.

- `new` / `with_cfg` / `cfg`: opprettar poolen og les eller set strategien.
- `alloc` / `alloc_for`: låner ut ei blokk i oppgjeven klasse eller den minste blokka som har plass til storleiken; den siste returnerer `None` for null og for store storleikar.
- `trim_idle_rss`: tek imot ei monoton nanosekundavlesing, estimerer høgvassmerket med heiltalsbasert eksponentielt vekta glidande gjennomsnitt, avmappar ledige arenaer eller forkastar residente sider på staden, og returnerer talet gjenvunne.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktive blokker, mappede arenaer og tal mappede byte.
- Kloning aukar berre handtaksteljaren; når det siste handtaket blir frigjeve, blir heilt ledige arenaer avmappa med det same, medan opptekne arenaer frigjer seg sjølve når den siste blokka kjem tilbake.
- Implementerer `ReclaimHook`; `on_reclaim` vidaresender til `trim_idle_rss`.

`PooledBuf` er ei utlånt skrivbar blokk; destruksjon, frysing eller frigjering av tokenet gjev alle blokka tilbake til arenaen.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: synleg lengd, blokkstorleik, klasse og lengdejustering.
- `as_slice` / `as_mut_slice` / `set_len`: synlege byte og `unsafe` lengdejustering.
- `freeze`: frys dei synlege byta til ein `LocalBuf`, og byt hovudet ut med eit blokkhovud med eigendefinert frigjerings-callback; sjølv om alle pool-handtak er frigjevne, gjev den siste visninga ved destruksjon framleis blokka tilbake til rett arena, og ein tom verdi blir returnert direkte.
- Implementerer `IoBuf`, `IoBufMut` og `SetLen`; tokenet `PooledRaw` held heile blokka.

### Kombinatorar

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` og `WriteAtRentExt` blir automatisk implementerte for alle tilsvarande straumar og returnerer `impl Future` direkte, utan boksing.

- `read_exact`: fyller `0..buf_cap()`; første runde leverer buffertet direkte til straumen utan `Slice`, og returnerer når det er fullt; berre delvis lesing eller `Interrupted` går inn i fortsetjingssløypa; kapasitet null vellykkast direkte, over `u32::MAX` avvisast før levering; at kjelda sluttar tidleg gir `UnexpectedEof`, og at straumen krympar buffertet gir `InvalidData`.
- `write_all`: skriv heile det initialiserte prefikset; første runde leverer buffertet direkte og returnerer når det er fullt skrive; mottaker som ikkje accepterer eitt einaste byte gir `WriteZero`.
- `write_vec_all`: skriv ferdig heile vektoren i samsvar med `total_len`; etter delvis skriving gøymer ein intern markør dei aksepterte byta, og neste runde held fram frå rett posisjon.
- `read_exact_at`: med `&self` blir det lese posisjonert frå `off` i ein samanhengande sekvens, og offsetet flyttast fram med framdrifta; når summen av offset overstig `u64`, blir `BufError::OffsetOverflow` rapportert.
- `write_all_at`: med `&mut self` blir det skrive eksklusivt og posisjonert, slik at skrivingar på same handtak ikkje flettast.

Når ein metode feilar, blir bufferet returnert saman med feilen.

### Handsama kopiering

`copy_managed` og `copy_managed_pooled` skriv kvart vindauge som den handsama lesaren låner ut, inn i skriveenden; vindauget blir først kopiert til mellomlagring og deretter avslutta med `consume`, før skrivinga blir sendt inn, slik at skrivinga ikkje lånar ringbufferet til lesaren.

- `copy_managed`: første runde allokerer ein fast 64 KB hovudlaus `LocalBufMut` som midlertidig oppbevaring, og kvar påfølgjande runde `clear` og `put_slice`.
- `copy_managed_pooled`: i første runde blir den minste blokka som har plass til vindaugsstorleiken henta frå poolen; når vindauget veks, stig det høgst til `K64`, og større enn alle klassar gir `InvalidInput`; mellomlagerblokka kjem frå poolen og blir returnert direkte ved feil eller avbrot.
- Begge returnerer totalt tal byte som skriveenden har teke imot, og om teljaren overstig `u64`, blir `InvalidData` rapportert.

Skilnaden ligg berre i kjelda til mellomlagringa: den første lagar sin eigen heap-blokk, den siste gjenbruker pool-blokker.

### Valfrie byte-handtak

Når den valfrie `bytes`-avhengnaden er slått på, pakkar `ByteBuf` inn immutable `Bytes`, og `ByteBufMut` pakkar inn `BytesMut`; begge er `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner` og konvertering til og frå `Bytes`; implementerer `IoBuf`, og tokenet er sjølve `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementerer `IoBuf`, `IoBufMut` og `SetLen`, og den skrivbare adressa dekkjer heile kapasiteten.

### Feil

`BufError` har dei tre variantane `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` og `OffsetOverflow { off, delta }`, og ved konvertering til `io::Error` blir alle mappa til `InvalidInput`.
