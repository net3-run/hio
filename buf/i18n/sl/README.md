[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Osnutna plast medpomnilnikov za hio zanko, ki enojedrni zanki dogodkov zagotavlja poravnano shranjevanje, kompaktne poglede, neatomske lokalne lastnike, pool poravnanih po straneh blokov in kombinatorja za branje in pisanje brez pakiranja.

Pri dokončnih klicih za branje in pisanje uporabniška停止 ne sme medtem, ko jedro drži medpomnilnik, obdržati izključnih kazalcev; po povrnitvi se medpomnilnik vrne nespremenjen. `hio_buf` te omejitve zakuje v tipe: naslov ostane stabilen skozi življenjsko dobo, lastništvo se prenese v celoti in ponovno sestavi, ob napaki ali preklicu pa ne pride do razpluta dodelitve.

## Ključne lastnosti

- Predaja brez aliasanja: žeton drži lastništvo celotnega bloka, med uporabo v jedru ni visečih referenc.
- Stabilen naslov: vgrajeno naložbo se pred predajo jedru dvigne v skupni blok, premik žetona ne neveljavi kazalca.
- Kompaktni pogled: odmiki se shranijo v `u32`, ponovno rezanje ne dodeljuje več.
- Neatomska števcija: v enojedru se število lastnikov vzdržuje s navadnimi celimi števili, brez atomskih ukazov.
- Poolno kopiranje brez kopiranja: zamrznitev prenesede samo lastništvo, blok se vrne ob sprostitvi zadnjega pogleda.
- Počistitev neaktivnega: po aktivni vrhunski oznaki se odloči, ali se sprostí preslikava ali na mestu odpade rezidentna stran.
- Napaka ne izgubi medpomnilnika: kombinator vrne napako in medpomnilnik skupaj.
- Izbirni `bytes`: zagotavlja ovje za `Bytes` in `BytesMut`.

## Razporeditev datotek

- `src/lib.rs`: izvoz modula, vse javne tipe se uvozi iz korena crate.
- `src/error.rs`: `BufError` in pretvorba v `io::Error`.
- `src/sys.rs`: zasebni klici sistema, namig za velike strani, preslikava in sprostitev blokov strani, odpustitev rezidentnih strani.
- `src/raw.rs`: `IoPair` ter pod izbirno odvisnostjo `bytes` tudi `ByteBuf` in `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` in `AlignedBuf`.
- `src/slice.rs`: `Slice` ter razširitveni lastnosti za rezanje na obeh straneh branja in pisanja `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` in žetona `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` in `CLASS_CNT`.
- `src/comb.rs`: štiri kombinatorske lastnosti ter `copy_managed` in `copy_managed_pooled`.
- `examples/buf_basic.rs`: popoln izvedljiv demo.

## Uporaba in vmesnik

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

Popoln izvedljiv demo je na voljo v [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Vmesnik

### Poravnano shranjevanje

Začetni naslov `AlignedBuf` je poravnan po `ALIGN_4K` (4096 bajtov), struktura zaseda 24 bajtov in služi za neposredno branje in pisanje; izključno lasti celotno dodelitev, se lahko premika med nitmi, a ne deli zapisljivih bajtov.

- `try_with_cap` / `with_cap`: dodelita `cap` bajtov, vidna dolžina je nič; če postavitev ne more biti predstavljena, prvi vrne `BufError::CapOverflow`, drugi pa povzroči paniko.
- `with_zeroed`: dodeli `cap` bajtov in jih ničelno inicializira, vidna dolžina je enaka kapaciteti.
- `from_slice`: dodeli in kopira `src`, vidna dolžina je enaka dolžini seka.
- `cap` / `len` / `is_empty`: kapaciteta, vidna dolžina in preverjanje praznosti.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: naslov prvega bajta in vidni prefiks.
- `clear` / `truncate` / `set_len`: skrije vse bite, pokrajša, prilagodi vidno dolžino; `set_len` je `unsafe`, če preseže kapaciteto, se pokrajša do kapacitete.
- `hint_hugepage`: zahteva od jedra, da dodelitev podpre z velikimi stranicami, `false` pomeni, da ni podprto, zavrnjeno ali ni bajtov za namig.

Prazna vrednost uporablja viseči kazalec z naslovom `ALIGN_4K`, sek ničelne dolžine je še vedno veljaven; `Deref`, `AsRef` in `AsMut` kažejo na vidni prefiks. Žeton `IoBuf` je naslov, kapaciteta in dolžina, `IoBufMut` pa dodatno vroči celotno kapaciteto jedru.

### Kompaktni pogled

`Slice<B>` nad osnovnim medpomnilnikom hrani `start..end`, dva odmika sta stisnjena v `u32`, `Slice<Vec<u8>>` je točno 32 bajtov, ponovno rezanje ne dodeljuje.

- `Slice::new` / `new_mut`: območje preverita glede na inicializiran prefiks oziroma zapisljivo kapaciteto; izven meja vrne `BufError::SliceOutOfBound`, če končni odmik ne stane v `u32`, pa `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: vzamete ali pobotate lastnika, zadnja dva prekineta pogled.
- `start` / `end` / `range`: absolutna odma v osnovnem medpomnilniku.
- `sub_slice` / `sub_slice_mut` / `flatten`: nadaljujte rezanje ali združita dva pogleda v enega.
- `IoBufExt::try_slice` / `slice`: za vsak medpomnilnik samo za branje izreže pogled, `slice` povzroči paniko ob izpadu iz meja.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: za vsak zapisljiv medpomnilnik izreže zapisljiv pogled.

`Slice` implementira `IoBuf`, `IoBufMut` in `SetLen`: pri razredu se osnovni naslov premakne na začetek vidnega dela, žeton drži celotno dodelitev, ob obnovi pa se iz žetona ponovno sestavi isti pogled.

### Dvojni vektor

`IoPair<A, B>` je dvojec dveh medpomnikov, polja so javna, en klic omogoči oddajo dveh odsekov.

- `new` / `into_inner`: ovoji oziroma povrni dva lastnika.
- `IoVecBuf`: `vec_len` je vedno 2, `total_len` je vsota dveh inicializiranih dolžin, `into_raw_vec` zapiše največ dve stavki.
- `IoVecBufMut`: `total_cap` je vsota dveh kapacitet, `into_raw_mut_vec` zapiše največ dve zapisljivi stavki, `set_vec_len` najprej napolni prvi odsek, nato pa dodeli drugi.

Po razredu prvega medpomnika žeton najprej drži stražar, če panika razredu drugega, stražar prvi povrne v prvotno stanje – ne razpluta in ne sprosti dvakrat.

### Lokalno lastništvo

`LocalBuf` in `LocalBufMut` pripadajo samo enemu jedru, števec referenc je v `Cell<u32>`, tip pa je označen kot niti `Send` niti `Sync`.

`LocalBuf` ima tri načine shranjevanja: obremenitve, ki ne presegajo 23 bajtov (`INLINE_CAP`), se shranijo v vrednosti; statične obremenitve posodljujejo `&'static [u8]`; večje obremenitve se postavijo v skupne bloke. Skupni bloki imajo dva tipa glave: navadni blok postavi 16-bajtno `RcShared` in obremenitev v isto alokacijo, ločena glava `DetachedShared` se alokira ločeno in kaže na gol blok natančne velikosti. Le `LocalBuf` implementira `Clone`: vgrajene obremenitve se kopirajo bajt za bajtom, statične obremenitve se delijo, pri skupnih blokih pa se števec poveča za eno.

- `new` / `from_static`: prazna vrednost ne dodeljuje, statična naložba se ne kopira.
- `copy_from_slice`: kopira obremenitev v vgrajeno vrednost ali v navadni skupni blok.
- `from_vec`: obremenitve, ki ne presegajo `INLINE_CAP`, se kopirajo vgrajeno; večje obremenitve pa neposredno prevzamejo podpisno alokacijo `Vec` brez kopičenja in brez ponovne alokacije; prazen vektor se obravnava kot navadno kopičenje in se samostojno sprosti.
- `len` / `is_empty` / `as_slice`: vidni bite.
- `slice`: vgrajena naložba se kopira v novo vgrajeno vrednost; statična in skupni blok se delita brez kopiranja, skupnemu bloku se najprej poveča števec, nato pa se kazalec premakne naprej.
- `split_to` / `split_off`: na določeni točki razdeli vidne bite na dva dela, skupni blok samo poveča referenco in premakne kazalec, vgrajena naložba se kopira na mestu.
- `try_into_mut`: uspešna le, ko je obremenitev v navadnem skupnem bloku ali v bloku z ločeno glavo in `ref_cnt == 1`; vgrajene, statične, obremenitve, ki imajo še druge lastnike, ter bazenski bloki se vrnejo nespremenjene. Bloki z ločeno glavo hkrati odtrgajo glavo in se po izvirnem baznem naslovu in kapaciteti obnovijo kot zapisljivi brezglavi pufer. Ob uspehu je ob `len > 0` celoten obseg od `ptr` do konca bloka zapisljiv, ob `len == 0` pa se glavi del neposredno sprosti.

`IoBuf::into_raw` za `LocalBuf` nespremenjeno vgrajeno naložbo najprej dvigne v skupni blok, premik žetona ne neveljavi naslova, ki se vroči jedru; prazna vgrajena naložba vrne viseči naslov z ničelno dolžino. Žeton `LocalRaw` v celoti drži izvirno vrednost, `from_raw` pa jo neposredno vrne.

`LocalBufMut` nima vgrajenega poteka in ne implementira `Clone`: `with_cap` ob `cap > 0` neposredno alokira točno `cap` bajtov gola brezglava blok, brez kakršnekoli glave, zato zahteva 4 KiB točno zadane velikostni razred alokatorja 4 KiB; `cap == 0` enako kot `new` ničesar ne alokira. Ekskluzivni destruktor gola blok neposredno sprosti.

- `len` / `cap` / `is_empty` / `remaining_mut`: vidna dolžina, kapaciteta, preverjanje praznosti in preostanek zapisljivega.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: branje in pisanje vidnih bajtov ter prilagajanje dolžine, `set_len` je `unsafe`.
- `clear`: skrije vse bajte in, če je edini lastnik, vrne glavi del bloka nazaj v kapaciteto; bloki z ločeno glavo hkrati odtrgajo glavo in se obnovijo v brezglavo stanje.
- `reserve`: kadar je preostala kapaciteta zadostna, se ničesar ne alokira; če je edini lastnik in celoten blok zadošča, se glavi del premakne nazaj na začetek bloka in se sprosti; sicer se alokira nov gola blok, kapaciteta pa je največja vrednost med `len + additional`, `GROW_MIN` (64) in podvojitvijo stare kapacitete, nato se kopira glavi del.
- `put_slice` / `put_u8`: najprej zagotovi prostor, nato doda.
- `split_to_frozen` / `freeze`: prve `at` bajte ali celotno območje zamrznje v le-lastniški `LocalBuf`, ki z mutabilno vrednostjo deli isti blok z neprekrivajočim se obsegom; brezglavi bloki pri prvem deljenju dobijo ločeno glavo, `freeze` pa za obremenitve, ki ne presegajo `INLINE_CAP`, preklopi na vgrajeno kopičenje in sprosto gola blok.

`LocalMutRaw` je žeton, ki se vroči jedru; `into_raw` za `LocalBufMut` vroči vidni prefiks, `into_raw_mut` pa celotno kapaciteto.

### Pool blokov strani

`SizeClass` je pet razredov velikosti blokov, `CLASS_CNT` znaša 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` znaša 1, 2, 4, 16 oziroma 64 KB.
- `block_per_arena`: prve tri razredi imajo po 64 blokov na predel, `K16` 32 blokov, `K64` pa 16 blokov.
- `arena_byte_len`: velikost bloka pomnožena s številom blokov, vedno celostni večkratnik 4 KB.
- `for_size`: najmanjši razred, ki lahko vsebova to velikost, nič ali nad 64 KB vrne `None`.

`PoolCfg` opisuje strategijo počiščenja, `new` privzeto ne zadrži predelov, sprostitev pa se zgodi šele po dveh zaporednih neaktivnih taktnih.

- `with_min_keep_arena` / `min_keep_arena`: najmanjše število predelov, ki se za vsak razred zadrži ob neaktivnosti.
- `with_idle_tick_min` / `idle_tick_min`: koliko zaporednih neaktivnih taktnih je preden je sprostitev dovoljena.

`BufPool` v eni jedri hrani pet razredov slabov, vsak slab se neposredno presliči iz jedra; stanje blokov se stisne v `u64` bitmapo: razpoložljive biti prvih 64 slabov so vgrajene v vedru, preostale pa v dopolnilni bitmapi. Razdeljevanje in vračanje sta vgrajene vroče poti; ob vračanju se razpoložljivi biti zapišejo le, ko slab preide iz popolnoma zapolnjenega v stanje s prostim blokom, sicer se bitmapi ne dotika. Stanje vedra je v `UnsafeCell`, vsaka operacija ga v isti klici enkrat vzame ekskluzivno in takoj konča, s čimer se izognemo konfliktom posodb in plačilu `RefCell`-ovih runtime preverjanj; `handle_cnt` je v prvem polju strukture, skupaj s `Rc`-ovim števcem in vročimi polji prvega vedra deli prvo predpomnilniško vrstico, pot vračanja ga najprej prebere in šele potem odloči, ali se dotakne prostih stanj.

- `new` / `with_cfg` / `cfg`: ustvari pool in prebere oziroma nastavi strategijo.
- `alloc` / `alloc_for`: izposodi blok določenega razreda oziroma najmanjšega razreda, ki vsebova dan velikost, slednji za nič in preveliko velikost vrne `None`.
- `trim_idle_rss`: prejme monotono nansesekunde odčitek, po celoštevilčni eksponentno uteženi držeči povprečju oceni vrhunsko oznako, sprostí preslikavo neaktivnih predelov oziroma na mestu odpade rezidentne strani, vrne število poklica.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktivni blokovi, preslikani predeli in število preslikanih bajtov.
- Kloniranje samo poveča število ročnic; ob sprostitvi zadnje ročnice se povsem neaktivni predeli takoj sprostijo iz preslikave, zasedeni predeli pa se sprostijo ob vrnitvi zadnjega bloka.
- Implementira `ReclaimHook`, `on_reclaim` usmeri v `trim_idle_rss`.

`PooledBuf` je izposojen zapisljiv blok, uničenje, zamrznitev ali sprostitev žetona vrne blok v predel.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: vidna dolžina, velikost bloka, razred in prilagajanje dolžine.
- `as_slice` / `as_mut_slice` / `set_len`: vidni bite in `unsafe` prilagajanje dolžine.
- `freeze`: vidne bite zamrzne v `LocalBuf`, glavo zamenja z blokovno glavo s po-meri sprostitvenim povratnim klicem; tudi ob sprostitvi vseh ročnic poola, uničenje zadnjega pogleda blok vrne v pravilni predel, prazna vrednost pa se neposredno vrne.
- Implementira `IoBuf`, `IoBufMut` in `SetLen`; žeton `PooledRaw` drži celoten blok.

### Kombinaterji

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` in `WriteAtRentExt` so samodejno implementirani za vse ustrezne tokove, vrnejo izvirni `impl Future`, brez pakiranja.

- `read_exact`: napolni obseg `0..buf_cap()`; v prvi začetni krog neposredno preda pufer toku, brez ovija `Slice`, napolnjenega se takoj vrne, le delno branje ali `Interrupted` vstopi v krog nadaljevanja; kapaciteta nič se takoj uspešno vrne, nad `u32::MAX` pa se zavrže pred predajo; če vir predčasno konča, se vrne `UnexpectedEof`, če tok pufer zmanjša, pa `InvalidData`.
- `write_all`: izpiše celoten inicializiran glavi del; v prvi začetni krog se pufer prav tako neposredno preda, enkratno zapisovanje se takoj vrne; če prejemnik ne sprejme nobenega bajta, se vrne `WriteZero`.
- `write_vec_all`: izpiše celoten vektor po `total_len`, po delnem zapisu notranji kazalec skrije sprejete bite, naslednji krog nadaljuje z pravilne točke.
- `read_exact_at`: s `&self` neprekinjeno branje na določeni lokaciji od `off`, odmik se s postopkom pomika naprej; če seštevek odmikov preseže `u64`, poroča `BufError::OffsetOverflow`.
- `write_all_at`: izključno pisanje na določeni lokaciji s `&mut self`, da prepreči prepletanje zapisov na isti ročnici.

Ob napaki se medpomnilnik v vsaki metodi vrne skupaj z napako.

### Upravljano kopiranje

`copy_managed` in `copy_managed_pooled` zapišeta okno, ki ga voden beralec vsakokrat izposodi, v izstopni tok; okno se najprej kopira v medpomnik, nato se `consume` umakne, šele nato se odda pisanje, zato izstopni tok ne posoja obročnega medpomnika bralcu.

- `copy_managed`: v prvem krogu se alokira fiksno 64 KB brezglava `LocalBufMut` za medsko, nato v vsakem naslednjem krogu `clear` in `put_slice`.
- `copy_managed_pooled`: prva zanka iz poola izbere najmanjši blok, ki vsebova velikost okna, ko okno raste, najvišji do `K64`, nad vse razrede pa poroča `InvalidInput`; medpomnilni blok prihaja iz poola, ob napaki ali preklicu se neposredno vrne.
- Oba vrneta skupno število bajtov, ki jih je sprejel izstopni tok, če seštevek preseže `u64`, poroča `InvalidData`.

Razlika med njima je samo v viru medpomnika: prvi sam dodeli skladiščni blok, drugi ponovno uporabi blok iz poola.

### Izbirni ročaji za bite

Ko je omogočena izbirna odvisnost `bytes`, `ByteBuf` ovoji nespremenljivo `Bytes`, `ByteBufMut` pa `BytesMut`, oba sta `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner` ter dvo smerna pretvorba z `Bytes`; implementira `IoBuf`, žeton je `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementira `IoBuf`, `IoBufMut` in `SetLen`, zapisljivi naslov pokrije celotno kapaciteto.

### Napake

`BufError` ima tri variante: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` in `OffsetOverflow { off, delta }`, pri pretvorbi v `io::Error` se vse enotno preslika v `InvalidInput`.
