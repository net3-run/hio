[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio exekuzio-garaiko bufferren oinarri-geruza da: nukleo bakarreko gertaera-begiztari biltegiratze lerrokatua, bista trinkoak, jabe lokal ez-atomikoak, orrialde-lerrokatutako orrialde-blokeen pool-a eta boxingik gabeko irakurketa/idazketa konbinatzaileak eskaintzen dizkio.

Osatze-motako irakurketa/idazketa deiek, kernelak bufferra eusten duen bitartean, erabiltzaile-espazioak ezin du puntero esklusiborik utzi, eta itzultzean bufferra hasierako egoeran itzuli behar da. `hio_buf`-ek murrizketa hauek tipo gisa finkatzen ditu: helbidea bizitzan zehar egonkorra da, jabetza osoa eskualdatzen da eta gero berreraikitzen da, eta hutsegiteek zein ezeztapenek ez dute esleipenik ihesarazten.

## Ezaugarri nagusiak

- Eskualdaketan ez da aliasik uzten: tokenak bloke osoaren jabea dauka, eta kernelak erabiltzen duen bitartean ez dago erreferentzia zintzilik.
- Helbidea egonkorra: inline karga kernelari eman aurretik bloke partekatura igotzen da; tokena mugitzeak ez du erakuslea baliogabetzen.
- Bista trinkoa: desplazamenduak `u32`-n gordetzen dira; behin eta berriz zatitzeak ez du esleipen gehiagorik egiten.
- Zenbaketa ez-atomikoa: nukleo bakarrean zenbaki arruntekin mantentzen da jabe-kopurua, instrukzio atomikoak saihestuz.
- Pool bidezko zero-kopia: izozteak jabetza soilik eskualdatzen du; blokea azken bista askatzean itzultzen da.
- Aisialdi-berreskurapena: aktiboen ur-marka altuaren arabera erabakitzen da mapatzea kentzea edo residente orrialdeak tokian bertan botatzea.
- Hutsegiteak ez du bufferra galtzen: konbinatzaileak errorea eta bufferra batera itzultzen ditu.
- Aukerako `bytes`: `Bytes` eta `BytesMut`-en bilusteak eskaintzen ditu.

## Fitxategi-egitura

- `src/lib.rs`: modulu-esportazioak; tipo publiko guztiak cratearen errotik inportatzen dira.
- `src/error.rs`: `BufError` eta `io::Error`-rako bihurketa.
- `src/sys.rs`: sistema-dei pribatuak, orrialde handien iradokizuna, orrialde-blokeen mapatzea eta askatzea, residente orrialdeak botatzea.
- `src/raw.rs`: `IoPair`, eta aukerako `bytes` dependentziarekin `ByteBuf` eta `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` eta `AlignedBuf`.
- `src/slice.rs`: `Slice`, eta irakurketa/idazketa aldeetako zatiketa luzapen-traitak `IoBufExt` eta `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut`, eta `LocalRaw` eta `LocalMutRaw` tokenak.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` eta `CLASS_CNT`.
- `src/comb.rs`: lau konbinatzaile-trait, eta `copy_managed` eta `copy_managed_pooled`.
- `examples/buf_basic.rs`: demo oso exekutagarria.

## Erabilera eta interfazea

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

Demo oso exekutagarria [examples/buf_basic.rs](../../examples/buf_basic.rs) fitxategian dago.

## Interfazea

### Biltegiratze lerrokatua

`AlignedBuf`-en hasierako helbidea `ALIGN_4K`-ren arabera lerrokatuta dago (4096 byte); egiturak 24 byte hartzen ditu eta zuzenean irakurtzeko/idazteko erabiltzen da. Esleipen osoa esklusiboki dauka; harien artean mugi daiteke, baina ez ditu byte idazgarririk partekatzen.

- `try_with_cap` / `with_cap`: `cap` byte esleitzen ditu; ikusgai den luzera zero da. Layoutak ezin duenean adierazi, lehenak `BufError::CapOverflow` itzultzen du, eta bigarrenak zuzenean paniko egiten du.
- `with_zeroed`: `cap` byte esleitu eta zeroz hasieratzen ditu; ikusgai den luzera kapazitatearen berdina da.
- `from_slice`: `src` esleitu eta kopiatzen du; ikusgai den luzera slicearen luzeraren berdina da.
- `cap` / `len` / `is_empty`: kapazitatea, ikusgai den luzera eta hutsik dagoen egiaztatzea.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: lehen bytearen helbidea eta ikusgai den aurrizkia.
- `clear` / `truncate` / `set_len`: byte guztiak ezkutatu, moztu eta ikusgai den luzera doitu; `set_len` `unsafe` da, eta kapazitatea gainditzen badu kapazitatera mozten du.
- `hint_hugepage`: kernelari eskatzen dio esleipen hori orrialde handiz babesteko; `false` balioak adierazten du ez dela onartzen, ukatua izan dela edo ez dagoela iradokitzeko byteik.

Balio hutsak `ALIGN_4K` helbidea duen erakusle zintzilik erabiltzen du; zero luzerako sliceak oraindik baliozkoak dira. `Deref`, `AsRef` eta `AsMut` ikusgai den aurrizkira seinalatzen dute. `IoBuf` tokena helbidea, kapazitatea eta luzera da; `IoBufMut`-ek, gainera, kapazitate osoa ematen dio kernelari.

### Bista trinkoa

`Slice<B>`-k `start..end` gordetzen du azpiko bufferraren gainean; bi desplazamenduak `u32` batean biltzen dira; `Slice<Vec<u8>>` zehazki 32 byte da; berriro zatitzeak ez du esleipenik egiten.

- `Slice::new` / `new_mut`: hasieratutako aurrizkiaren eta idazteko kapazitatearen arabera egiaztatzen dute barrutia hurrenez hurren; barrutitik kanpo bada `BufError::SliceOutOfBound` itzultzen dute, eta amaierako desplazamendua `u32`-n sartzen ez bada `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: jabea berreskuratu edo maileguan hartu; azken biak bistatik ateratzen dira.
- `start` / `end` / `range`: bistaren desplazamendu absolutuak azpiko bufferran.
- `sub_slice` / `sub_slice_mut` / `flatten`: zatitzen jarraitu, edo bi bista-maila maila bakarrera bateratu.
- `IoBufExt::try_slice` / `slice`: buffer irakurtzeko soilik bakoitzeko bista bat mozten dute; `slice` barrutitik kanpo bada paniko egiten du.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: idazteko buffer bakoitzeko bista idazgarri bat mozten dute.

`Slice`-k `IoBuf`, `IoBufMut` eta `SetLen` inplementatzen ditu: desmuntatzean azpiko helbidea ikusgai den hasierara aurreratzen du; tokenak esleipen osoa dauka; berreraikitzean, tokenaren arabera bista bera berreraikitzen du.

### Bi segmentuko bektorea

`IoPair<A, B>` bi bufferen bikotea da; eremuak publikoak dira, eta dei bakar batean bi segmentuak bidal daitezke.

- `new` / `into_inner`: bi jabeak bildu eta berreskuratu.
- `IoVecBuf`: `vec_len` beti 2 da; `total_len` bi luzera hasieratuen batura da; `into_raw_vec`-ek gehienez bi sarrera idazten ditu.
- `IoVecBufMut`: `total_cap` bi kapazitateen batura da; `into_raw_mut_vec`-ek gehienez bi sarrera idazgarri idazten ditu; `set_vec_len`-ek lehen segmentua betetzen du lehenik eta gero bigarrena esleitzen du.

Lehen bufferra desmuntatu ondoren, guardak tokena edukitzen du lehenik; bigarrena desmuntatzean paniko egiten badu, guardak lehena berrezartzen du; ez du memoriarik ihesarazten eta ez du bikoiztuta askatzen.

### Jabe lokala

`LocalBuf` eta `LocalBufMut` nukleo bakar bati soilik dagozkio; erreferentzia-kontagailua `Cell<u32>`-n dago; mota ez `Send` eta ez `Sync` gisa markatuta dago.

`LocalBuf`-k hiru biltegiratze modu ditu: 23 byte edo gutxiago (`INLINE_CAP`) diren kargak balioaren barruan gordetzen dira; karga estatikoak `&'static [u8]` mailean hartzen dituzte; karga handiagoak bloke partekatuetan jartzen dira. Bloke partekatuek bi buru mota dituzte: bloke arronek 16 byte-ko `RcShared` eta karga banaketa berean jartzen dituzte; buru bereiztua `DetachedShared` banaketa bereizian alokatzen da, tamaina zehatzeko bloke gurrutsu bati doakio. Bakarrik `LocalBuf`-k `Clone` inplementatzen du: karga inlinak bytez byte kopiatzen dira, karga estatikoak partekatzen dira, bloke partekatuak kontagailua bat goranzko lantzen du.

- `new` / `from_static`: balio hutsak ez du esleipenik egiten; karga estatikoak ez ditu kopiatzen.
- `copy_from_slice`: karga balio inlinerara edo bloke partekatu arrunera kopiatzen du.
- `from_vec`: `INLINE_CAP`-tik gora ez diren kargak inlinan kopiatzen dira; handiagoak `Vec`-en banaketa gorratza zuzenean hartzen du, ez kopiatu ez berriz alokatu; bektore hutsa kopia arrunt gisa tratatzen da eta bere buru askatzen du.
- `len` / `is_empty` / `as_slice`: ikusgai dauden byteak.
- `slice`: inline karga balio inline berri batera kopiatzen du; karga estatikoak eta bloke partekatuak zero-kopiaz partekatzen dira; bloke partekatuak erreferentzia bat gehitzen du lehenik eta gero erakuslea aurreratzen du.
- `split_to` / `split_off`: ikusgai dauden byteak posizio jakin batean bitan banatzen dituzte; bloke partekatuak erreferentzia soilik gehitzen du eta erakuslea mugitzen du; inline karga tokian bertan kopiatzen da.
- `try_into_mut`: bakarrik karga bloke partekatu arruna edo buru bereiztuko blokea denez gero eta `ref_cnt == 1` denean lortzen da; inlina, estatikoa, beste jabeak ere badituztenak eta bloke pooleratuek jatorriz itzultzen dute. Buru bereiztuko blokeak burua deskonektatzen du eta oinarriaren eta gaitasunaren jatorrizko balioekin bururik gabeko balio idazkaria berrezartzen du. Lortzen denean `len > 0` kasuan `ptr`-tik blokearen amaiera arte idazteko gaitasuna du; `len == 0` kasuan atsa zuzenean berreskuratzen da.

`LocalBuf`-en `IoBuf::into_raw`-ek karga inline ez-hutsa lehenengo bloke partekatura igotzen du; tokena mugitzeak ez du kernelari emandako helbidea baliogabetzen; inline hutsak zero luzerako helbide zintzilikatua itzultzen du. `LocalRaw` tokenak jatorrizko balioa osorik edukitzen du; `from_raw`-ek zuzenean berreskuratzen du.

`LocalBufMut` ez du bide inlinerik, eta ez du `Clone` inplementatzen: `with_cap`-ek `cap > 0` denean zehazki `cap` byte-ko bururik gabeko bloke gurrutsua alokatzen du, bururik gabe, beraz 4 KiB-ko eskakizunak banatzailearen 4 KiB tamaina-taldea zuzenean jaso egiten du; `cap == 0` denean `new`-ren antzera ez da ezer allokatzen. Deskonexio bakandua bloke gurrutsua zuzenean askatzen du.

- `len` / `cap` / `is_empty` / `remaining_mut`: ikusgai den luzera, kapazitatea, hutsik dagoen egiaztatzea eta geratzen den idazgunea.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: ikusgai dauden byteak irakurtzea/idaztea eta luzera doitzea; `set_len` `unsafe` da.
- `clear`: byte guztiak ezkutatzen ditu, eta jabe bakarra denean blokearen hasieran utzitako atsa gaitasunari berriro erantszten dio; buru bereiztuko blokeak burua deskonektatzen du eta bururik gabeko egoerara itzultzen da.
- `reserve`: gaitasun geratza nahikorik denean ez da ezer alokatzen; jabe bakarra da eta bloke osoa nahikorik denean atsa blokearen hasierara eraman eta atsa berreskuratzen du; bestela bloke gurrutsu berria alokatzen du, gaitasuna `len + additional`, `GROW_MIN` (64) eta gaitasun zaharren bikoizketa hiru balioen arteko maximoa izanik, gero atsa kopiatuz.
- `put_slice` / `put_u8`: lehenengo espazioa ziurtatzen dute eta gero erantsi.
- `split_to_frozen` / `freeze`: lehen `at` byteak edo atal osoa irakurtzeko soilik `LocalBuf`-ra izozten du, balio aldagarriarekin bloke bera partekatuz eta tartea ez gainjartuz; bururik gabeko blokek lehen partekatzean buru bereiztua gehitzen dute; `freeze`-k `INLINE_CAP`-tik gora ez diren kargak inlinan kopiatu eta bloke gurrutsua askatzen du.

`LocalMutRaw` kernelari ematen zaion tokena da; `LocalBufMut`-en `into_raw`-ek ikusgai den aurrizkia ematen du, eta `into_raw_mut`-ek kapazitate osoa.

### Orrialde-blokeen pool-a

`SizeClass` bost bloke-tamaina maila ditu; `CLASS_CNT` 5 da.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` hurrenez hurren 1, 2, 4, 16 eta 64 KB dira.
- `block_per_arena`: lehen hiru mailetan orrialde-blokeen arena bakoitzeko 64 bloke daude; `K16`-ren kasuan 32; `K64`-ren kasuan 16.
- `arena_byte_len`: bloke-tamaina bider bloke-kopurua; beti da 4 KB-ren multiploa.
- `for_size`: tamaina hori sar dezakeen mailarik txikiena; zero bada edo 64 KB gainditzen badu `None` itzultzen du.

`PoolCfg`-ek berreskurapen-politika deskribatzen du; `new`-ek lehenespenez ez ditu arena-ak atxikitzen; bi tick alfer jarraitu ondoren soilik berreskuratzen da.

- `with_min_keep_arena` / `min_keep_arena`: klase bakoitzeko aisialdian gutxienez atxikitzen diren arena kopurua.
- `with_idle_tick_min` / `idle_tick_min`: berreskurapena baimendu aurretik behar diren tick alfer jarraituen kopurua.

`BufPool`-k nukle bakarrean bost mailako orrialde-bloke guneak ditu; gune bakoitza kernelaren mapeo zuzeneko da, eta bloke-egoera `u64` bit-mapetan zapaltzen dira: lehenengo 64 orrialde-bloke gunen eskuragarritasun-bitak sotoko inlinatuta daude, gehiagora bit-map osagarrietan sartzen dira. Banaketa eta itzulera bide bero inlinatuak dira; itzuleroan, orrialde-bloke gunea betetik huts-bloke bat izatera aldatzen denean soilik idazten da eskuragarritasun-bitak, beste kasuetan bit-mapa ukitu gabe. Soto-egoera `UnsafeCell`-ean gordetzen da; eragiketa bakoitzean deialdi berean maileu bakarraren hartzera bakerra egiten da eta berehala amaitzen da, ez maileu-izkiren sortzen, ezta `RefCell`-en denbora-exekuzioko egiaztapenak ez dira ordaintzen; `handle_cnt` egituraren lehen eremuan jartzen da, `Rc`-en kontagailuarekin eta lehen sotoaren eremu beroekin lehen cache-lerroa partekatuz; itzulera-bideak lehen irakurtzen du, eta gero erabakitzen du huts-egoera ukituko duen.

- `new` / `with_cfg` / `cfg`: pool-a sortu eta politika irakurri edo ezarri.
- `alloc` / `alloc_for`: zehaztutako mailako edo tamaina sar dezakeen gutxieneko bloke bat maileguan ematen dute; bigarrenak `None` itzultzen du zero eta tamaina handiegi kasuetan.
- `trim_idle_rss`: nanosegundo irakurketa monotonoak jasotzen ditu; ur-marka altua zenbaki osoen batez besteko mugikor esponentzialki haztatuaren bidez kalkulatzen du; arena alferrak mapatik kentzen ditu edo residente orrialdeak tokian bertan botatzen ditu; berreskuratutako kopurua itzultzen du.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: bloke aktiboak, mapatutako arena-k eta mapatutako byte-kopurua.
- Clonak soilik helduleku-kontagailua handitzen du; azken heldulekua askatzean, erabat alfer dauden arenak berehala mapatik kentzen dira; arena lanpetuak azken blokea itzultzean askatzen dira bere kabuz.
- `ReclaimHook` inplementatzen du; `on_reclaim`-ek `trim_idle_rss`-era pasatzen du.

`PooledBuf` mailegatutako bloke idazgarria da; destruktoreak, izozteak edo tokena askatzeak blokea orrialde-blokeen arlora itzultzen du.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: ikusgai den luzera, bloke-tamaina, klasea eta luzeraren doikuntza.
- `as_slice` / `as_mut_slice` / `set_len`: ikusgai dauden byteak eta `unsafe` luzera-doikuntza.
- `freeze`: ikusgai dauden byteak `LocalBuf` bihurtuz izozten ditu; burua askapen-callback pertsonalizatua duen bloke-buru batekin ordezkatzen du; poolaren helduleku guztiak askatu arren, azken bistaren destruktoreak blokea arena egokira itzultzen du; balio hutsak zuzenean itzultzen dira.
- `IoBuf`, `IoBufMut` eta `SetLen` inplementatzen ditu; `PooledRaw` tokenak bloke osoa edukitzen du.

### Konbinatzaileak

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` eta `WriteAtRentExt` automatikoki inplementatzen dira dagozkien korronte guztietarako; `impl Futurelok` natiboa itzultzen dute, boxingik gabe.

- `read_exact`: `0..buf_cap()` betetzen du; lehen pasadan buferra zuzenean korriari ematen dio, `Slice`-rik gabe, betean itzultzen da, irakurketa partziala edo `Interrupted` denean soilik jarraipen-zikloran sartzen da; gaitasuna zero denean zuzenean lortzen da, `u32::MAX`-tik gora denean oraindik ematean erabatzen da; iturria aurretik amaitzen bada `UnexpectedEof`-a ematen da, korriak buferra txikitzen badu `InvalidData`-a ematen da.
- `write_all`: hasieratutako atsa osoa idazten du; lehen pasadan buferra zuzenean ematen da, behin idazita itzultzen da; jasoak ez du byte bakarra ere onartzen `WriteZero` ematen da.
- `write_vec_all`: `total_len`-en arabera bektore osoa idazten du; idazketa partzialen ondoren barne-kurtsoreak onartutako byteak ezkutatzen ditu, eta hurrengo txandak posizio egokitik jarraitzen du.
- `read_exact_at`: `&self` erabiliz, `off`-tik hasita posizio bidezko irakurketa jarraitua egiten du; desplazamendua aurrerapenarekin batera aurreratzen da; desplazamenduen batura `u64`-tik kanpo geratzen bada `BufError::OffsetOverflow` ematen du.
- `write_all_at`: `&mut self` erabiliz, posizio bidezko idazketa esklusiboa egiten du; helduleku bereko idazketak elkar gurutzatzea saihesten du.

Metodoek errorea ematen dutenean, bufferra errorearekin batera itzultzen da.

### Kudeatutako kopia

`copy_managed` eta `copy_managed_pooled` irakurgailu kudeatuak aldi bakoitzean mailegatutako leihoa idazgailura idazten dute; leihoa lehenik tarteko biltegira kopiatzen da, gero `consume`-rekin erretiratzen da, eta azkenik idazketa bidaltzen da; beraz, idazketak ez du irakurgailuaren eraztun-bufferrik maileguan hartzen.

- `copy_managed`: lehen biraan 64 KB finkoko bururik gabeko `LocalBufMut` artxibo-probisinoa alokatzen da, horrelako bira bakoitzean `clear`-en ondoren `put_slice` eginik.
- `copy_managed_pooled`: lehen txandan leihoaren tamainaren arabera pooltik sar dezakeen bloke txikiena hartzen du; leihoa handitzen denean gehienez `K64` arte igotzen da; klase guztiak gainditzen baditu `InvalidInput` ematen du; tarteko blokea pooletik dator eta huts egite edo ezeztapen kasuetan zuzenean itzultzen da.
- Biek idazgailuak onartutako byteen guztizko kopurua itzultzen dute; kontagailuak `u64` gainditzen badu `InvalidData` ematen du.

Bien arteko aldea tarteko biltegien jatorrian soilik dago: lehenak heap-blokea sortzen du, bigarrenak pool-blokea berrerabiltzen du.

### Aukerako byte-heldulekuak

Aukerako `bytes` dependentzia gaituta dagoenean, `ByteBuf`-ek `Bytes` aldaezina bilusten du, eta `ByteBufMut`-ek `BytesMut`; biak `#[repr(transparent)]` dira.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, eta `Bytes`-ekin bi noranzkoko bihurketa; `IoBuf` inplementatzen du; tokena `Bytes` bera da.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` eta `SetLen` inplementatzen ditu; idazteko helbidea kapazitate osoa estaltzen du.

### Erroreak

`BufError`-ek hiru bariantza ditu: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` eta `OffsetOverflow { off, delta }`; `io::Error` bihurtzean, denak `InvalidInput`-era mapatzen dira batera.
