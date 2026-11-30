[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio izpildes vides bufera pamatslānis, kas viendatora notikumu ciklam nodrošina izlīdzinātu glabāšanu, kompaktus skatus, neatomārus lokālus īpašniekus, lappusesi izlīdzinātu bloku pulciņu un bez kastēšanas lasīšanas/rakstīšanas kombinētājus.

Pabeigtu lasīšanas/rakstīšanas izsaukumu laikā, kamēr kodols tur buferi, lietotāja režīmā nedrīkst atstāt ekskluzīvus rādinātājus, un pēc atgriešanās buferis jāatdod nemainīts. `hio_buf` šīs prasības iekodē tipos: adrese dzīves cikla laikā paliek stabila, īpašums tiek pilnībā pārdots un pēcāk atjaunots, neizdošanās vai atcelšana neatstāj neizmantotus piešķirjumus.

## Galvenās īpašības

- Pārdošana neatstāj aliasus: žetons tur visa bloka īpašumu, kodola lietošanas laikā nav karajošu atsaucešu.
- Stabila adrese: iekļautā slodze pirms nodošanas kodolam tiek pacelta kopīgā blokā, žetona pārvietošana neiznīcina rādinātāju.
- Kompakts skats: nobīdes tiek saglabātas `u32`, atkārtota sadalīšana neprasa piešķiršanu.
- Neatomāri skaitītāji: viendatā ar parastiem veseliem skaitļiem tiek uzturēts īpašnieku skaits, izvairoties no atomārām komandām.
- Pulciņa nulles kopēšana: sasaldēšana tikai pārdod īpašumu, bloks tiek atgriezts, kad atbrīvo pēdējo skatu.
- Brīvo atgūšana: saskaņā ar aktīvo augsto līmeni tiek lemts, vai atcelt attēlojumu, vai uz vietas izmest mērāmo lappusi.
- Kļūda nezaudē buferi: kombinētājs atdod kļūdu kopā ar buferi.
- Neobligais `bytes`: nodrošina `Bytes` un `BytesMut` apvalkus.

## Failu izkārtojums

- `src/lib.rs`: moduļu eksports, visi publiski tipi importēti no crate saknes.
- `src/error.rs`: `BufError` un pārvēršana uz `io::Error`.
- `src/sys.rs`: privātas sistēmas izsaukumi, lielo lappušu norādes, bloku attēlošana un atbrīvošana, mērāmo lappušu izmestana.
- `src/raw.rs`: `IoPair`, kā arī neobligās `bytes` atkarības ietvaros `ByteBuf` un `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` un `AlignedBuf`.
- `src/slice.rs`: `Slice` un lasīšanas/rakstīšanas puses sadalīšanas paplašinājuma īpašības `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` un žetoni `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` un `CLASS_CNT`.
- `src/comb.rs`: četri kombinētāju īpašumi, kā arī `copy_managed` un `copy_managed_pooled`.
- `examples/buf_basic.rs`: pilns darbojošs demonstrējums.

## Lietošana un saskarne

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

Pilns darbojošs demonstrējums atrodams [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Saskarne

### Izlīdzināta glabāšana

`AlignedBuf` sākuma adrese ir izlīdzināta pēc `ALIGN_4K` (4096 baitiem), struktūra aizņem 24 baitus, paredzēta tiešai lasīšanai/rakstīšanai; tā ekskluzīvi tur visu piešķirto bloku, to var pārvietot starp datu, bet rakstāmos baitus nedeļ.

- `try_with_cap` / `with_cap`: piešķir `cap` baitus, redzamais garums ir nulle; ja izkārtojums to nespēj izteikt, pirmā atgriež `BufError::CapOverflow`, otrā panikā.
- `with_zeroed`: piešķir `cap` baitus un nulles inicializē, redzamais garums ir vienāds ar kapacitāti.
- `from_slice`: piešķir un kopē `src`, redzamais garums ir vienāds ar sagriežuma garumu.
- `cap` / `len` / `is_empty`: kapacitāte, redzamais garums un tukšuma pārbaude.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: pirmā bāta adrese un redzamais prefikss.
- `clear` / `truncate` / `set_len`: slēpt visus baitus, saīsināt, mainīt redzamo garumu; `set_len` ir `unsafe`, pārsniedzot kapacitāti saīsinot līdz tām.
- `hint_hugepage`: lūdz kodolam šo piešķirumu atbalstīt ar lielām lappusēm, `false` nozīmē netiek atbalstīts, atsaukts vai nav baitu, ko norādīt.

Tukša vērtība izmanto karajo rādinātāju ar adresi `ALIGN_4K`, nulle garuma sagriezums joprojām ir derīgs; `Deref`, `AsRef` un `AsMut` visi norāda uz redzamo prefiksu. `IoBuf` žetons ir adrese, kapacitāte un garums, `IoBufMut` kodolam nodo arī visu kapacitāti.

### Kompakts skats

`Slice<B>` uz apakšējā bufera saglabā `start..end`, divas nobīdes ievietotas `u32`, `Slice<Vec<u8>>` tieši 32 baiti, atkārtota sadalīšana neprasa piešķiršanu.

- `Slice::new` / `new_mut`: atbilstoši inicializētajam prefiksam un rakstāmajai kapacitātei pārbauda diapazonu; ārpus robežām atgriež `BufError::SliceOutOfBound`, ja beigu nobīde neiet `u32`, atgriež `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: atgriezt vai aizizmantot īpašnieku, pēdējie divi iziet no skata.
- `start` / `end` / `range`: skata absolūtās nobīdes apakšējā bufērā.
- `sub_slice` / `sub_slice_mut` / `flatten`: turpināt sadalīt vai apvienot divus skata slāņus vienā.
- `IoBufExt::try_slice` / `slice`: katram lasāmajam buferim izveidot skatu, `slice` ārpus robežām panikā.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: katram rakstāmajam buferim izveidot rakstāmo skatu.

`Slice` īsteno `IoBuf`, `IoBufMut` un `SetLen`: sadalīšanas laikā apakšējā adrese tiek pārcelta uz redzamo sākumu, žetons tur visu piešķirto bloku, atjaunošanas laikā pēc žetona tiek atjaunots tas pats skats.

### Divu segmentu vektors

`IoPair<A, B>` ir divu buferu pāris, lauki ir publiski, viena izsaukumā var iesniegt divus segmentus.

- `new` / `into_inner`: apvalks un divu īpašnieku atgriešana.
- `IoVecBuf`: `vec_len` vienmēr ir 2, `total_len` ir divu inicializēto garumu summa, `into_raw_vec` raksta ne vairāk kā divas ierakstvienas.
- `IoVecBufMut`: `total_cap` ir divu kapacitāšu summa, `into_raw_mut_vec` raksta ne vairāk kā divas rakstāmas ierakstvienas, `set_vec_len` vispirms aizpilda pirmo segmentu, pēc tam sadala otro.

Sadalot pirmo buferi, sargs vispirms tur žetonu, ja otra sadalīšana panikā, sargs atjauno pirmo, neiznīcinot un neatbrīvojot divreiz.

### Lokāls īpašnieks

`LocalBuf` un `LocalBufMut` pieder tikai vienam datumam, atsauce skaitītājs glabāts `Cell<u32>`, tips marķēts kā ne `Send` un ne `Sync`.

`LocalBuf` ir trīs uzglabāšanas veidi: slodzes, kas nepārsniedz 23 baitus (`INLINE_CAP`), tiek novietotas vērtības iekšpusē; statiskā slodze aizgūst `&'static [u8]`; lielākās slodzes tiek ievietotas koplietošanas blokos. Koplietošanas blokiem ir divu veidu galviņas: parstais bloks ievieto 16 baitu `RcShared` un slodzi vienā piešķīrumā, atdalītā galviņa `DetachedShared` tiek piešķirta atsevišķi un norāda uz precīza izmēra neapstrādātu bloku. Tikai `LocalBuf` implementē `Clone`: iebūvētā slodze tiek kopēta baiti pa baiti, statiskā slodze tiek koplietota, koplietošanas bloka atsauces skaitītājam tiek pievienots viens.

- `new` / `from_static`: tukša vērtība neprasa piešķiršanu, statiskā slodze netiek kopota.
- `copy_from_slice`: slodzi kopīo iebūvētajā vērtībā vai parstajā koplietošanas blokā.
- `from_vec`: slodzes, kas nepārsniedz `INLINE_CAP`, tiek kopīgas iebūvēti; lielākās slodzes tieši pārņem `Vec` kaudzes piešķīrumu — ne kopīo, ne pārsniedz; tukšais vektors tiek apstrādāts kā parasta kopīšana un pats atbrīvojas.
- `len` / `is_empty` / `as_slice`: redzamie baiti.
- `slice`: iekļautā slodze tiek kopota jaunā iekļautajā vērtībā; statiskā un kopīgā bloka slodze tiek dalīta bez kopēšanas, kopīgais bloks vispirms tiek pievienots, pēc tam pārcelts rādinātājs.
- `split_to` / `split_off`: norādītajā vietā sadalīt redzamos baitus divās daļās, kopīgais bloks tikai pievieno atsauces un pārvieto rādinātāju, iekļautā slodze tiek kopota uz vietas.
- `try_into_mut`: ir veiksmīgs tikai tad, ja slodze ir parstais koplietošanas bloks vai atdalītās galviņas bloks un `ref_cnt == 1`; iebūvētās, statiskās, tādas, kurām joprojām ir citi īpašnieki, kā arī puša bloki tiek atgriezti nemainīti. Atdalītās galviņas bloks vienlaikus atdalās no galviņas un tiek atjaunots kā galviņas bez rakstāmais buferis saskaņā ar sākotnējo bāzes adresi un kapacitāti. Veiksmīga gadījumā `len > 0` no `ptr` līdz bloka beigām ir rakstāms, `len == 0` tieši atgriež prefiksu.

`LocalBuf` `IoBuf::into_raw` pirms žetona pārvietošanas pacel nulle iekļauto slodzi kopīgajā blokā, rādinātājs, kas nodots kodolam, netiek iznīcināts; tukša iekļautā atgriež nulle garuma karajo adresi. Žetons `LocalRaw` pilnībā satur sākotnējo vērtību, `from_raw` tieši atgriež.

`LocalBufMut` nav iebūvēta ceļa un neimplementē `Clone`: `with_cap` pie `cap > 0` tieši piešķir precīzi `cap` baitu neapstrādātu bloku bez galviņas, nepiesakar nevienu galviņu, tādēļ 4 KiB pieprasījums precīzi trāpa piešķirēja 4 KiB izmēra klasē; `cap == 0` tāpat kā `new` nekas nepiešķir. Ekskluzīvā iznīcināšana tieši atbrīvo neapstrādāto bloku.

- `len` / `cap` / `is_empty` / `remaining_mut`: redzamais garums, kapacitāte, tukšuma pārbaude un atlikušais rakstāmais.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: redzamo baitu lasīšana/rakstīšana un garuma korekcija, `set_len` ir `unsafe`.
- `clear`: noslēpj visus baitus un, ja tas ir vienīgais īpašnieks, tukšo prefiksu pie bloka sākuma atgriež kapacitātē; atdalītās galviņas bloks vienlaikus atdalās no galviņas un tiek atjaunots kā galviņas bez stāvoklis.
- `reserve`: ja atlikušā kapacitāte ir pietiekama, nekas nepiešķir; ja tas ir vienīgais īpašnieks un viss bloks ir pietiekams, prefiksu pārvieto pie bloka sākuma un atgriež prefiksu; citādi piešķir jaunu neapstrādātu bloku, kapacitāte ir maksimālā no `len + additional`, `GROW_MIN` (64) un divkāršās vecās kapacitātes, pēc tam kopīo prefiksu.
- `put_slice` / `put_u8`: vispirms nodrošina vietu, pēc tam pievieno.
- `split_to_frozen` / `freeze`: saslēdz pirmos `at` baitus vai visu segmentu kā nolasāmu `LocalBuf`, koplieto to pašu bloku ar mainīgo vērtību, un diapazoni nekļūst; neapstrādāts bloks pirmo reizi, kad tiek koplietots, papildina ar atdalīto galviņu, `freeze` slodzēm, kas nepārsniedz `INLINE_CAP`, pāriet uz iebūvēto kopīšanu un atbrīvo neapstrādāto bloku.

`LocalMutRaw` ir žetons, kas nodots kodolam; `LocalBufMut` `into_raw` nodo tā redzamo prefiksu, `into_raw_mut` nodo visu kapacitāti.

### Lappuses bloku pulciņš

`SizeClass` ir piecu līmeņu bloku lielumi, `CLASS_CNT` ir 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` attiecīgi ir 1, 2, 4, 16 un 64 KB.
- `block_per_arena`: pirmie trīs līmeņi katrā arenas ir 64 bloki, `K16` ir 32 bloki, `K64` ir 16 bloki.
- `arena_byte_len`: bloka lielums reizināts ar bloku skaitu, vienmēr ir 4 KB veselais daudzkāršojums.
- `for_size`: mazākais līmenis, kas var saturēt šo izmēru, nulle vai vairāk par 64 KB atgriež `None`.

`PoolCfg` apraksta atgūšanas stratēģiju, `new` noklusējumā neatstāj arenas, atgūta tikai pēc diviem secīgi tukšiem takšiem.

- `with_min_keep_arena` / `min_keep_arena`: minimālais tukšo arenas skaits katrā līmenī.
- `with_idle_tick_min` / `idle_tick_min`: cik secīgi tukšie takši pirms atļaujamas atgūšanas.

`BufPool` vienā kodolī satur piecu līmeņu lapu bloku zonas, katru lapu bloku zonu tieši kartē no kodola, bloku stāvoklis tiek saspiests `u64` bitkartē: pirmo 64 lapu bloku zonu pieejamības biti ir iebūvēti kaudzē, pārējie tiek novietoti papildu bitkartē. Piešķiršana un atgriešana ir iebūvēti karstie ceļi; atgriešanas laikā pieejamības bits tiek rakstīts tikai tad, ja lapu bloku zona pāriet no pilnas uz tādu, kur ir tukši bloki, pārējās situācijās bitkarte netiek skarta. Kaudzes stāvoklis tiek uzglabāts `UnsafeCell`, katrā darbā vienā un tajā pašā izsaukumā tiek ņemts tikai viens ekskluzīvs aizguvis un tas tūliņ beidzas, ne rodas aizguvis konflikts, ne arī maksā par `RefCell` izpildes laika pārbaudēm; `handle_cnt` tiek novietots struktūras pirmajā laukā, koplieto pirmo kešrindu ar `Rc` skaitītāju un pirmās kaudzes karstajiem laukiem, atgriešanas ceļš vispirms to izlasa, pēc tam nosaka, vai skart tukšo stāvokli.

- `new` / `with_cfg` / `cfg`: izveidot pulciņu un lasīt vai iestatīt stratēģiju.
- `alloc` / `alloc_for`: izmantot norādīto līmeņa vai mazāko derīgā izmēra bloku, pēdējais nullei un pārāk lieliem izmēriem atgriež `None`.
- `trim_idle_rss`: pieņem monotoni nanosekunžu skaitījumu, ar veselu eksponentu svara pārvietoto vidējo aprēķina augstā līmeņa, atceļ tukšo arenas attēlojumu vai uz vietas izmet mērāmo lappusi, atgriež atgūto skaitu.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktīvie bloki, attēlotos arenas un attēlojošo baitu skaits.
- Klonēšana tikai pievieno roktāvu skaitītāju; pēdējā roktāva atbrīvošanas laikā pilnīgi tukšas arenas tiek nekavējoties attēlošanas atceltas, aizņemtās arenas tiek atbrīvotas, kad atgriež pēdējo bloku.
- Īsteno `ReclaimHook`, `on_reclaim` nosūta uz `trim_idle_rss`.

`PooledBuf` ir izmantots rakstāmais bloks, dekonstruēšana, sasaldēšana vai žetona atbrīvošana atgriež bloku atpakaļ arenā.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: redzamais garums, bloka lielums, līmenis un garuma korekcija.
- `as_slice` / `as_mut_slice` / `set_len`: redzamie baiti un `unsafe` garuma korekcija.
- `freeze`: sasaldē redzamos baitus `LocalBuf`, virsotne tiek nomainīta ar bloka virsotni ar pielāgotu atbrīvošanas atgriezenisko saiti; pat ja visi pulciņa roktāvi tiek atbrīvoti, pēdējā skata dekonstruēšanas laikā bloks tiek atgriezts pareizajā arenā, tukša vērtība tiek atgriezta tieši.
- Īsteno `IoBuf`, `IoBufMut` un `SetLen`; žetons `PooledRaw` tur visu bloku.

### Kombinētāji

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` un `WriteAtRentExt` automātiski īstenojami visām atbilstošām plūsmām, atgriežot natīvus `impl Future`, bez kastēšanas.

- `read_exact`: aizpilda `0..buf_cap()`; pirmajā kārā buferi tieši nodod plūksmai, neieviež `Slice`, pilnīgi aizpildītu gadījumā tieši atgriežas, tikai daļēja lasīšana vai `Interrupted` ieiet turpinājuma ciklā; kapacitāte nulle tieši ir veiksmīga, pārsniedzot `u32::MAX` tiek noraidīts pirms nodošanas; avota priekšlaicīga beiga ziņo `UnexpectedEof`, plūksma, kas samazina buferi, ziņo `InvalidData`.
- `write_all`: raksta visu inicializēto prefiksu; pirmajā kārā tāpat tieši nodod buferi, pilnībā uzrakstīts gadījumā tieši atgriežas; saņēmējs, kas neuzņem nevienu baitu, ziņo `WriteZero`.
- `write_vec_all`: saskaņā ar `total_len` uzraksta visu vektoru, daļējās rakstīšanas laikā iekšējais kursors slēpj pieņemtos baitus, nākamais kursors turpinās no pareizās pozīcijas.
- `read_exact_at`: ar `&self` no `off` sekojoši adresēta lasīšana, nobīde pārvietojas ar progresu; nobīžu summa, kas pārsniedz `u64`, raksta `BufError::OffsetOverflow`.
- `write_all_at`: ar `&mut self` ekskluzīvi adresēta rakstīšana, izvairās no rakstīšanas sajaukšanas uz tā paša roktāva.

Katra metodes kļūdas gadījumā buferis tiek atgriezts kopā ar kļūdu.

### Pārvaldīta kopēšana

`copy_managed` un `copy_managed_pooled` kopēj pārvaldītā lasītāja katru izmantoto logu uz rakstītāju, logs vispirms tiek kopots uz starpproduktu, pēc tam `consume` atcelts, un tikai tad nodots rakstīšanai, tādējādi rakstīšana nelietoj lasītāja cikliskā buferi.

- `copy_managed`: pirmajā kārā piešķir fiksētu 64 KB neapstrādātu `LocalBufMut` pagaidu uzglabāšanai, pēc tam katrā nākamajā kārā pēc `clear` izpilda `put_slice`.
- `copy_managed_pooled`: pirmajā kārtā no pulciņa ņem mazāko derīgo bloku logs izmēram, logs izaugot, līdz `K64`, visus līmeņus pārsniedzot raksta `InvalidInput`; starpprodukta bloks nāk no pulciņa, kļūdas vai atcelšanas gadījumā tiek atgriezts tieši.
- Abi atgriež kopējo rakstītāja pieņemto baitu skaitu, skaitīšanas pārsniegums `u64` raksta `InvalidData`.

Abu atšķirība ir tikai starpprodukta avots: pirmais pats izveido kļājs bloku, otrs lieto pulciņa bloku.

### Neobligi bāta roktāvi

Ieslēgt neobligu `bytes` atkarību, `ByteBuf` apvalks neatmaināmu `Bytes`, `ByteBufMut` apvalks `BytesMut`, abi ir `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, un divvirzienu pārvēršana ar `Bytes`; īsteno `IoBuf`, žetons ir `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; īsteno `IoBuf`, `IoBufMut` un `SetLen`, rakstāmā adrese aptver visu kapacitāti.

### Kļūdas

`BufError` ir trīs variācijas `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` un `OffsetOverflow { off, delta }`, pārvēršana uz `io::Error` vienojoši tiek kartēta uz `InvalidInput`.
