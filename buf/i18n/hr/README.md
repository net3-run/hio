[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Osnovni sloj za međuspremnike u hio runtimeu – za petlju događaja na jednoj jezgri: poravnano skladištenje, kompaktne poglede, neatomski lokalni vlasnici, bazen blokov stranica poravnan po stranicama te kombinatori za čitanje i pisanje bez boxinga.

Završni pozivi za čitanje i pisanje – dok kernel drži međuspremnik, korisnička razina ne smije zadržavati isključivu pokazivač; nakon povratka međuspremnik se vraća nepromijenjen. `hio_buf` fiksira ta ograničenja u tipove: adresa je stabilna tijekom cijelog životnog vijeka, vlasništvo se u cijelosti predoziva pa se ponovno uspostavlja, a ni neuspjeh ni poništavanje ne uzrokuju curenje alokacija.

## Glavne značajke

- Prenos bez aliaseva: token drži vlasništvo nad cijelom blokom; tijekom korištenja u kernelu ne postoje viseće reference.
- Stabilna adresa: ugrađena opterećenja podižu se u dijeljeni blok prije predaje kernelu; oduzimanje tokena ne invalidira pokazivač.
- Kompaktan pogled: pomaci se čuvaju kao `u32`; ponovno dijeljenje ne zahtijeva novu alokaciju.
- Neatomsko brojanje: unutar jedne jezgre broj vlasnika održava se običnim cjelobrojnim brojem, bez atomskih naredbi.
- Bazen s nultim kopiranjem: zamrzavanje samo prebačuje vlasništvo; blok se vraća kad se oslobodi zadnji pogled.
- Reklamacija praznog: prema aktivnom vrhunskom razredu određuje se hoće li se poništiti mapiranje ili na licu mjesta odbaciti rezidentne stranice.
- Neuspjeh ne gubi međuspremnik: kombinator vraća pogrešku zajedno s međuspremnikom.
- Opcionala `bytes`: pruža omotače za `Bytes` i `BytesMut`.

## Raspored datoteka

- `src/lib.rs`: izvoz modula; svi javni tipovi uvođeni iz korijena cratea.
- `src/error.rs`: `BufError` i pretvorba u `io::Error`.
- `src/sys.rs`: privatni pozivi sustava – savjetovanje o velikim stranicama, mapiranje i oslobađanje blokov stranica, odbacivanje rezidentnih stranica.
- `src/raw.rs`: `IoPair`, te `ByteBuf` i `ByteBufMut` pod opcionalom ovisnošću `bytes`.
- `src/aligned.rs`: `ALIGN_4K` i `AlignedBuf`.
- `src/slice.rs`: `Slice` i proširena značajka za dijeljenje na čitaonoj i pisaonoj strani – `IoBufExt` i `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` te tokeni `LocalRaw` i `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` i `CLASS_CNT`.
- `src/comb.rs`: četiri značajke kombinatora, te `copy_managed` i `copy_managed_pooled`.
- `examples/buf_basic.rs`: potpuna pokretljiva demonstracija.

## Korištenje i sučelja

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

Potpuna pokretljiva demonstracija u [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Sučelje

### Poravnano skladištenje

Početna adresa `AlignedBuf` poravnana je prema `ALIGN_4K` (4096 bajtova); struktura zauzima 24 bajta i služi za direktno čitanje i pisanje; izlučuje cijelu alokaciju, može se pomicati preko nitki, ali ne dijeli upisive bajtove.

- `try_with_cap` / `with_cap`: dodjeljuje `cap` bajtova, vidljiva duljina je nula; ako raspored ne može prikazati, prvi vraća `BufError::CapOverflow`, drugi panikira.
- `with_zeroed`: dodjeljuje `cap` bajtova i inicijalizira nulama; vidljiva duljina jednaka je kapacitetu.
- `from_slice`: dodjeljuje i kopira `src`; vidljiva duljina jednaka je duljini isječka.
- `cap` / `len` / `is_empty`: kapacitet, vidljiva duljina i provjera praznine.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adresa prvog bajta i vidljivi prefiks.
- `clear` / `truncate` / `set_len`: skrivanje svih bajtova, kraćenje, podešavanje vidljive duljine; `set_len` je `unsafe`, ako premaši kapacitet skraćuje se na kapacitet.
- `hint_hugepage`: traži od kernela da potakne tu alokaciju velikim stranicama; `false` znači da nije podržano, odbijeno ili nema bajtova za savjetovanje.

Prazna vrijednost koristi viseći pokazivač s adresom `ALIGN_4K`; isječak duljine nula i dalje je valjan. `Deref`, `AsRef` i `AsMut` svi pokazuju na vidljivi prefiks. `IoBuf` token je adresa, kapacitet i duljina; `IoBufMut` dodatno predaje cijeli kapacitet kernelu.

### Kompaktan pogled

`Slice<B>` čuva `start..end` nad donjim međuspremnikom; dva pomaka stisnuta su u `u32`; `Slice<Vec<u8>>` zauzima točno 32 bajta; ponovno dijeljenje ne alokira.

- `Slice::new` / `new_mut`: provjerava raspon prema inicijaliziranom prefiksu, odnosno upisivom kapacitetu; izvan granica vraća `BufError::SliceOutOfBound`; ako krajnji pomak ne stane u `u32` vraća `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: preuzima ili pozajmljuje vlasnika; zadnja dva izlaze iz pogleda.
- `start` / `end` / `range`: apsolutni pomaci pogleda u donjem međuspremniku.
- `sub_slice` / `sub_slice_mut` / `flatten`: nastavak dijeljenja ili spajanje dva sloja pogleda u jedan.
- `IoBufExt::try_slice` / `slice`: za svaki samo-zčitani međuspremnik izdvaja pogled; `slice` panikira kod izlaska iz granica.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: za svaki upisiv međuspremnik izdvaja upisiv pogled.

`Slice` implementira `IoBuf`, `IoBufMut` i `SetLen`: pri raskopavanju donja adresa pomakne se do vidljive početne točke; token drži cijelu alokaciju; pri obnovi se iz tokena ponovno uspostavlja isti pogled.

### Dvostruki vektor

`IoPair<A, B>` je uređeni par dva međuspremika; polja su javna; jednim pozivom predaju se dva segmenta.

- `new` / `into_inner`: omotavanje i preuzimanje dva vlasnika.
- `IoVecBuf`: `vec_len` je uvijek 2; `total_len` je zbroj dva inicijalizirana duljina; `into_raw_vec` piše najviše dva elementa.
- `IoVecBufMut`: `total_cap` je zbroj dva kapaciteta; `into_raw_mut_vec` piše najviše dva upisiva elementa; `set_vec_len` prvo ispunjava prvi segment pa dodjeljuje drugi.

Nakon raskopavanja prvog međuspremika čuvar prvo drži token; ako raskopavanje drugog panikira, čuvar vraća prvi – bez curenja ni dvostrukog oslobađanja.

### Lokalni vlasnik

`LocalBuf` i `LocalBufMut` pripadaju samo jednoj jezgri; referentno brojanje u `Cell<u32>`; tipi označeni ni `Send` ni `Sync`.

`LocalBuf` ima tri načina pohrane: korisni podaci koji ne premašuju 23 bajta (`INLINE_CAP`) pohranjuju se unutar same vrijednosti; statički korisni podaci posuđuju `&'static [u8]`; veći korisni podaci smještaju se u zajednički blok. Zajednički blokovi imaju dvije vrste zaglavlja: obični blok 16-bajtno `RcShared` i korisne podatke smješta u istu alokaciju, dok se odvojeno zaglavlje `DetachedShared` alocira zasebno i pokazuje na sirovi blok točne veličine. Samo `LocalBuf` implementira `Clone`: ugrađeni korisni podaci kopiraju se bajt po bajt, statički se korisni podaci dijele, a brojač referenci zajedničkog bloka povećava se za jedan.

- `new` / `from_static`: prazna vrijednost ne alokira; statičko opterećenje ne kopira.
- `copy_from_slice`: kopira korisne podatke u ugrađenu vrijednost ili obični zajednički blok.
- `from_vec`: korisni podaci koji ne premašuju `INLINE_CAP` kopiraju se u ugrađenu vrijednost; za veće korisne podatke izravno preuzima alokaciju `Vec`-a na gomili, bez kopiranja i ponovne alokacije; prazan vektor obrađuje se postupkom običnog kopiranja i sam se oslobađa.
- `len` / `is_empty` / `as_slice`: vidljivi bajtovi.
- `slice`: ugrađeno opterećenje kopira se u novu ugrađenu vrijednost; statička i dijeljena bloka dijele se bez kopiranja – dijeljeni blok prvo se inkrementira pa se pokazivač pomakne naprijed.
- `split_to` / `split_off`: na zadanom mjestu dijeli vidljive bajtove na dva; dijeljeni blok samo dodaje referencu i pomakne pokazivač; ugrađeno opterećenje kopira se na licu mjesta.
- `try_into_mut`: uspijeva samo ako su korisni podaci u običnom zajedničkom bloku ili bloku s odvojenim zaglavljem i ako je `ref_cnt == 1`; ugrađeni i statički korisni podaci, blokovi koji još imaju druge vlasnike te blokovi iz poola vraćaju se neizmijenjeni. Blok s odvojenim zaglavljem istodobno se odvaja od zaglavlja i, na temelju izvorne bazne adrese i kapaciteta, obnavlja kao zapisivi međuspremnik bez zaglavlja. U slučaju uspjeha, ako je `len > 0`, cijelo područje od `ptr` do kraja bloka zapisivo je, a ako je `len == 0`, prefiks se izravno oslobađa.

`IoBuf::into_raw` na `LocalBuf` prvo diže neprazno ugrađeno opterećenje u dijeljeni blok; uklanjanje tokena ne invalidira adresu predanu kernelu; prazno ugrađeno vraća viseću adresu duljine nula. Token `LocalRaw` u potpunosti drži izvornu vrijednost; `from_raw` ju neposredno preuzima.

`LocalBufMut` nema putanju za ugrađenu pohranu i ne implementira `Clone`: `with_cap` za `cap > 0` izravno alocira sirovi blok bez zaglavlja od točno `cap` bajtova i ne dodaje nikakvo zaglavlje, pa zahtjev od 4 KiB točno odgovara klasi veličine alokatora od 4 KiB; za `cap == 0`, kao i `new`, ne alocira ništa. U slučaju isključivog vlasništva destruktor izravno oslobađa sirovi blok.

- `len` / `cap` / `is_empty` / `remaining_mut`: vidljiva duljina, kapacitet, provjera praznine i preostali upisivi.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: čitanje i pisanje vidljivih bajtova te podešavanje duljine; `set_len` je `unsafe`.
- `clear`: skriva sve bajtove i, ako je jedini vlasnik, oslobođeni prefiks na početku bloka ponovno uračunava u kapacitet; blok s odvojenim zaglavljem istodobno se odvaja od zaglavlja i vraća u stanje bez zaglavlja.
- `reserve`: ne alocira ako je preostali kapacitet dovoljan; ako je jedini vlasnik i cijeli blok dovoljno velik, prefiks premješta natrag na početak bloka i oslobađa prefiks; inače alocira novi sirovi blok čiji je kapacitet maksimum vrijednosti `len + additional`, `GROW_MIN` (64) i dvostrukog starog kapaciteta, a zatim kopira prefiks.
- `put_slice` / `put_u8`: prvo osigurava prostor pa dodaje.
- `split_to_frozen` / `freeze`: zamrzavaju prvih `at` bajtova ili cijeli segment u `LocalBuf` samo za čitanje, koji s promjenjivom vrijednošću dijeli isti blok, a rasponi se ne preklapaju; bloku bez zaglavlja pri prvom dijeljenju dodaje se odvojeno zaglavlje, a `freeze` za korisne podatke koji ne premašuju `INLINE_CAP` umjesto toga kopira ih u ugrađenu vrijednost i oslobađa sirovi blok.

`LocalMutRaw` je token predan kernelu; `into_raw` na `LocalBufMut` predaje vidljivi prefiks; `into_raw_mut` predaje cijeli kapacitet.

### Bazen blokov stranica

`SizeClass` ima pet razreda veličina bloka; `CLASS_CNT` iznosi 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` redom 1, 2, 4, 16 i 64 KB.
- `block_per_arena`: za prva tri razreda 64 bloka po zoni stranice; za `K16` 32 bloka; za `K64` 16 bloka.
- `arena_byte_len`: veličina bloka pomnožena s brojem blokova; uvijek višekratnik od 4 KB.
- `for_size`: najmanji razred koji može primiti tu veličinu; nula ili iznad 64 KB vraća `None`.

`PoolCfg` opisuje strategiju oporavka; `new` po osnutku ne zadržava zone stranica; oporavak tek nakon dva uzastopna prazna tika.

- `with_min_keep_arena` / `min_keep_arena`: najmanji broj zona stranica koje se po razredu zadržavaju u praznom stanju.
- `with_idle_tick_min` / `idle_tick_min`: koliko uzastopnih praznih tikova prije dopuštenog oporavka.

`BufPool` unutar jedne procesorske jezgre drži pet klasa regija blokova stranica, a svaka se regija izravno mapira iz jezgre operacijskog sustava; stanja blokova zbijena su u `u64` bitmapu: bitovi dostupnosti prvih 64 regija blokova stranica ugrađeni su u sam spremnik, a bitovi za daljnje regije smještaju se u dodatnu bitmapu. Alokacija i vraćanje ugrađene su vruće putanje; pri vraćanju bit dostupnosti zapisuje se samo kada regija blokova stranica prijeđe iz potpuno popunjenog stanja u stanje sa slobodnim blokovima, a u ostalim slučajevima bitmapa se ne dira. Stanje spremnika nalazi se u `UnsafeCell`; svaka operacija samo jednom, unutar istog poziva, uzima isključivu posudbu i odmah je završava, pa ne može doći do sukoba posudbi niti se plaća trošak provjera `RefCell`-a tijekom izvođenja; `handle_cnt` smješten je u prvo polje strukture i prvu cache liniju dijeli s brojačem `Rc` i vrućim poljima prvog spremnika, a putanja vraćanja najprije ga čita, pa tek onda odlučuje hoće li dirati stanje slobodnih blokova.

- `new` / `with_cfg` / `cfg`: stvaranje bazena te čitanje ili postavljanje strategije.
- `alloc` / `alloc_for`: posudba bloka zadane razreda ili minimalno odgovarajuće veličine; za nulu i prevelike veličine vraća `None`.
- `trim_idle_rss`: prima monotona očitavanja u nanosekundama; procjenjuje visoki prag pomoću eksponencijalno ponderiranog pokretnog prosjeka s cjelobrojnim faktorom; poništava mapiranje praznih zona stranica ili na licu mjesta odbacuje rezidentne stranice; vraća broj oporavljenih.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktivni blokovi, mapirane zone stranica i mapirani bajtovi.
- Kloniranje samo povećava broj ručka; pri oslobađanju zadnjeg ručka potpuno prazne zone stranica odmah poništavaju mapiranje; zauzete zone oslobađaju se same kad se vrati zadnji blok.
- Implementira `ReclaimHook`; `on_reclaim` usmjerava na `trim_idle_rss`.

`PooledBuf` je posuđeni upisiv blok; destruktura, zamrzavanje ili oslobađanje tokena vraćaju blok u zonu stranica.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: vidljiva duljina, veličina bloka, razred i podešavanje duljine.
- `as_slice` / `as_mut_slice` / `set_len`: vidljivi bajtovi i `unsafe` podešavanje duljine.
- `freeze`: vidljive bajtove zamrzne u `LocalBuf`; zaglavlje se zamijeni zaglavljem s vlastitim pozadnim pozivom za oslobađanje; čak i ako se svi ručki bazena oslobode, pri destrukturi zadnjeg pogleda blok se vraća u pravu zonu stranica; prazna vrijednost odmah se vraća.
- Implementira `IoBuf`, `IoBufMut` i `SetLen`; token `PooledRaw` drži cijeli blok.

### Kombinatori

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` i `WriteAtRentExt` automatski su implementirani za sve odgovarajuće tokove; vraćaju nativni `impl Future`, bez boxinga.

- `read_exact`: popunjava raspon `0..buf_cap()`; u prvom prolazu međuspremnik predaje izravno toku, bez omotavanja u `Slice`, i vraća se čim se napuni, dok samo djelomično čitanje ili `Interrupted` ulazi u petlju nastavka prijenosa; kod nultog kapaciteta odmah uspješno završava, a kapacitet veći od `u32::MAX` odbija se prije predaje; ako izvor završi prerano, prijavljuje `UnexpectedEof`, a ako tok smanji međuspremnik, prijavljuje `InvalidData`.
- `write_all`: zapisuje cijeli inicijalizirani prefiks; i u prvom prolazu međuspremnik predaje izravno te se vraća ako se sve zapiše jednim zapisivanjem; ako primatelj ne prihvati niti jedan bajt, prijavljuje `WriteZero`.
- `write_vec_all`: upisuje cijeli vektor prema `total_len`; nakon djelomičnog upisa interni kursor skriva prihvaćene bajtove; sljedeća rundna nastavlja s točnog mjesta.
- `read_exact_at`: s `&self` kontinuirano čita na zadanoj poziciji od `off`; pomak se pomakne prema naprijed s napretkom; ako se zbroj pomaka izloži `u64` vraća `BufError::OffsetOverflow`.
- `write_all_at`: s `&mut self` isključivo upisuje na zadanoj poziciji; sprječava preplitanje upisa na istom ručku.

Pri pogrešci svake metode međuspremnik se vraća zajedno s pogreškom.

### Upravljano kopiranje

`copy_managed` i `copy_managed_pooled` upisuju u izlazni kraj svaki prozor koji upravljani čitač posudi; prozor se prvo kopira u međuspremnik za pripremu, zatim se `consume` povuče, tek onda se predaje za upis – pa izlazni ne posuđuje prstenasti međuspremnik čitača.

- `copy_managed`: u prvom krugu alocira `LocalBufMut` bez zaglavlja fiksne veličine 64 KB kao privremenu memoriju, a u svakom sljedećem krugu nakon `clear` poziva `put_slice`.
- `copy_managed_pooled`: prva rundna iz bazena uzima najmanji blok koji može primiti prozor; kad prozor raste, najviše do `K64`; iznad svih razreda vraća `InvalidInput`; međuspremnik za pripremu dolazi iz bazena, pri neuspjehu ili poništavanju odmah se vraća.
- Oba vraćaju ukupan broj bajtova koje izlazni kraj prihvaća; ako se brojanje izloži `u64` vraća `InvalidData`.

Razlika je samo u izvoru međuspremka za pripremu: prvi samostalno gradi blok na gomili; drugi ponovno koristi blok iz bazena.

### Opcijski bytes ručki

Kada se omogući opcionalna ovisnost `bytes`, `ByteBuf` omotava nemjenjivi `Bytes`, `ByteBufMut` omotava `BytesMut`; oba su `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, uz dvosmjernu pretvorbu s `Bytes`; implementira `IoBuf`; token je upravo `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementira `IoBuf`, `IoBufMut` i `SetLen`; upisiva adresa pokriva cijeli kapacitet.

### Pogreške

`BufError` ima tri varijante: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` i `OffsetOverflow { off, delta }`; pri pretvorbi u `io::Error` sve se mapira na `InvalidInput`.
