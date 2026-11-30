[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio-suorittajan puskuripohjakerros, joka yksiydiniselle tapahtulosilmukalle tarjoaa tasattua tallennustilaa, tiiviin näkymän, ei-atomisen paikallisen omistajan, sivutasaamman sivukappalakertymän sekä laatimattomat luku- ja kirjoituskombinaattorit.

Valmiiksi toteutetut luku- ja kirjoituskutsut: kun ydin pitää puskurin, käyttötaso ei saa jättää yksinomaisia viittauksia, ja paluun jälkeen puskuri on luovutettava muuttumattomana. `hio_buf` kiteyttää nämä rajoitukset tyypeiksi: osoite on vakaa elinkaaren ajan, omistus siirretään kokonaisuutena ja rakennetaan uudelleen, virhe tai peruutus eivät vuoduta varausta.

## Ydintoiminnallisuudet

- Vuorovaihto ei jätä aliaseja: tokeni omistaa koko kappaleen, ja ydinkäytön aikana ei ole roikkuvia viittauksia.
- Osoitevakaus: inline-kuorma nostetaan jaetun kappaleen päälle ennen ytimelle luovutusta, tokenin siirtäminen ei mitätöi osoitetta.
- Tiivis näkymä: siirtymät tallennetaan `u32`:llä, toistuvat leikkaukset eivät enää varaa muistia.
- Ei-atomiset laskurit: yksiydimeessä omistajamäärää ylläpidetään tavallisilla kokluvuilla, välttääkseen atomikomennot.
- Kertymäpohjainen nollakopiointi: jäädytys siirtää vain omistuksen, ja kappale palautetaan, kun viimeinen näkymä vapautetaan.
- Tyhjyyteen perustuva uudelleenkäyttö: aktiivinen korkein taso ratkaisee, mitätetäänkö kartoitus vai hylätäänkö pysyvät sivut paikoillaan.
- Virhe ei menetä puskuria: kombinaattori palauttaa virheen ja puskurin yhdessä.
- Valinnainen `bytes`: tarjoaa `Bytes`- ja `BytesMut`-kääreet.

## Tiedorakenne

- `src/lib.rs`: moduulivienti, kaikki juliset tyypit tuodaan cratteen juuresta.
- `src/error.rs`: `BufError` ja sen muuntaminen `io::Error`:ksi.
- `src/sys.rs`: privatit järjestelmäkausut, suursivuvihjeet, sivukappaleiden kartoitus ja vapautus, pysyvien sivujen hylkäys.
- `src/raw.rs`: `IoPair` sekä valinnaisen `bytes`-riippuvuuden alla `ByteBuf` ja `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` ja `AlignedBuf`.
- `src/slice.rs`: `Slice` sekä luku- ja kirjoitussivujen leikkauslaajennustunnukset `IoBufExt` ja `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` sekä tokenit `LocalRaw` ja `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ja `CLASS_CNT`.
- `src/comb.rs`: neljä kombinaattoritunnusta sekä `copy_managed` ja `copy_managed_pooled`.
- `examples/buf_basic.rs`: täydellinen ajettava esitelmä.

## Käyttö ja rajapinnat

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

Täydellinen ajettava esitelmä: [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Rajapinnat

### Tasattu tallennustila

`AlignedBuf`n alkuosoite on tasattu `ALIGN_4K`-rajaan (4096 tavua), rakenne vie 24 tavua ja sitä voi lukea ja kirjoittaa suoraan; se omistaa koko varauksen yksinomaisesti, sen voi siirtää säieiden välillä, mutta kirjoitettavia tavuja ei jaeta.

- `try_with_cap` / `with_cap`: varaa `cap` tavua, näkyvä pituus on nolla; jos rakenne ei voi esittää kokoa, ensimmäinen palauttaa `BufError::CapOverflow`, toinen panikoi suoraan.
- `with_zeroed`: varaa `cap` tavua ja alustaa nollilla, näkyvä pituus on yhtä suuri kuin kapasiteetti.
- `from_slice`: varaa ja kopioi `src`:n, näkyvä pituus on yhtä suuri kuin leikkauksen pituus.
- `cap` / `len` / `is_empty`: kapasiteetti, näkyvä pituus ja tyhjyyden tarkistus.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: ensimmäisen tavun osoite ja näkyvä etuliite.
- `clear` / `truncate` / `set_len`: piilottaa kaikki tavut, katkaistaan, näkyvän pituuden säätö; `set_len` on `unsafe`, ja jos kapasiteettia suurempi, katkaistaan kapasiteettiin.
- `hint_hugepage`: pyytää ydintä tukemaan varausta suursivuin; `false` tarkoittaa, ettei tukea, hylkäys tai ei tavuja vihtejä varten.

Tyhjyys käyttää roikkuvaa osoitetta osoitteella `ALIGN_4K`, nollapituiset leikkaukset ovat silti laillisia; `Deref`, `AsRef` ja `AsMut` osoittavat kaikki näkyvään etuliitteeseen. `IoBuf`-tokeni on osoite, kapasiteetti ja pituus, `IoBufMut` luovuttaa lisäksi koko kapasiteetin ytimelle.

### Tiivis näkymä

`Slice<B>` tallentaa alimman puskurin päälle `start..end`-välin, kaksi siirtymää pakataan `u32`:ksi, `Slice<Vec<u8>>` on tasan 32 tavua, ja uudet leikkaukset eivät varaa muistia.

- `Slice::new` / `new_mut`: tarkistaa alueen alustetun etuliitteen ja kirjoitettavan kapasiteetin mukaan; alueesta ulos palauttaa `BufError::SliceOutOfBound`, lopun siirtymä ei mahdu `u32`:iin palauttaa `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: ottaa omistajan takaisin tai lainaa sen, kaksi jälkimmäistä poikkeavat näkymästä.
- `start` / `end` / `range`: näkymän absoluuttiset siirtymät alimman puskurin päällä.
- `sub_slice` / `sub_slice_mut` / `flatten`: jatka leikkaamista tai yhdistä kaksi näkymääksi yhdelle.
- `IoBufExt::try_slice` / `slice`: leikkaa näkymän jokaiselle lukuvaihtoehtoiselle puskurille, `slice` panikoi alueesta ulos.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: leikkaa kirjoitettavan näkymän jokaiselle kirjoitettavalle puskurille.

`Slice` toteuttaa `IoBuf`:n, `IoBufMut`:n ja `SetLen`:n: purkaminen siirtää alimman osoitteen näkyvän alkupisteen eteen, tokeni omistaa koko varauksen, ja palautus rakentaa samman näkymän tokenin mukaan.

### Kaksoisjakso

`IoPair<A, B>` on kahden puskurin kaksis, kentät julkiset, ja yhdellä kutsulla voi lähettää kaksi jaksoa.

- `new` / `into_inner`: kääre ja omistajoiden palautus.
- `IoVecBuf`: `vec_len` on aina 2, `total_len` on kahden alustetun pituuden summa, `into_raw_vec` kirjoittaa enintään kaksi kohtaa.
- `IoVecBufMut`: `total_cap` on kahden kapasiteetin summa, `into_raw_mut_vec` kirjoittaa enintään kaksi kirjoitettavaa kohtaa, `set_vec_len` täyttää ensin ensimmäisen jakson ja varaa sitten toisen.

Ensimmäisen puskurin purkamisen jälkeen tokeni on guardaation hallinnassa; toisen purkamisen panikoitaessa guards palauttaa ensimmäisen, ei vuoduta eikä vapauta kaksinkertaisesti.

### Paikallinen omistaja

`LocalBuf` ja `LocalBufMut` kuuluvat yhteen ydimeen, viittauslaskuri on `Cell<u32>`-sessiossa, tyyppi on merkitty eikään `Send` eikä `Sync`.

`LocalBuf`llä on kolme tallennustapaa: enintään 23 tavun (`INLINE_CAP`) kuurma sijoitetaan arvon sisään; staattinen kuurma lainaa `&'static [u8]`:n; suuremmat kuormat sijoitetaan yhteismaiseen lohkoon. Yhteismaisella lohkolla on kaksi otsaketyyppiä: tavallisessa lohkossa 16 tavun `RcShared` ja kuurma ovat samassa allokaatiossa, eriytynyt otsake `DetachedShared` allokatetaan erikseen ja osoittaa täsmälleen kokoisen raakalohkon. Vain `LocalBuf` toteuttaa `Clone`:n: inline-kuurma kopioituu tavu tavulta, staattinen kuurma jaetaan, yhteismaisen lohkon viitasmäärä kasvaa yhdellä.

- `new` / `from_static`: tyhjyys ei varaa, staattinen kuroma ei kopioitu.
- `copy_from_slice`: kopioi kuorman inline-arvoon tai tavalliseen jakolohkoon.
- `from_vec`: enintään `INLINE_CAP` pitkä kuurma kopioituu inline; suuremmat kuormat ottavat suoraan haltuun `Vec`:n kerrosallokaation, ei kopioinnia eikä uudelleenallokaatiota; tyhjät vektorit käsitellään tavallisina kopioina ja vapautetaan.
- `len` / `is_empty` / `as_slice`: näkyvät tavut.
- `slice`: inline-kuroma kopioi uudeksi inline-arvoksi; staattinen ja jaettu kappale jaetaan nollakopiointina, jaetussa kappaleessa laskuri nostetaan ensin ja osoite siirretään.
- `split_to` / `split_off`: jakaa näkyvät tavut kahteen osaan annetussa paikassa, jaettu kappale vain lisää viittauksen ja siirtää osoitetta, inline-kuroma kopioi paikalleen.
- `try_into_mut`: onnistuu vain, kun kuurma on tavallinen jakolohko tai eriytetyllä otsakkeella varustettu lohko ja `ref_cnt == 1`; inline, staattinen, edelleen muiden omistamat ja poolatut lohkot palautetaan sellaisenaan. Eriytetyllä otsakkeella varustettu lohko eriyttää otsakkeen samalla ja palautetaan otsakkeettomaksi kirjoitettavaksi puferiksi alkuperäisellä alkuosoitteella ja kapasiteetilla. Onnistuessa `len > 0` julkaisee `ptr`:stä lohkopaatteen asti kirjoitettavaksi, `len == 0` poistaa etuliitteen suoraan.

`LocalBuf`:n `IoBuf::into_raw` nostaa tyhjää inline-kuroman ensin jaettuun kappaleeseen, tokenin siirto ei mitätöi ytimelle luovutettua osoitetta; tyhjä inline palauttaa nollapituisen roikuvan osoitteen. Tokeni `LocalRaw` omistaa alkuperäisarvon kokonaan, `from_raw` ottaa sen takaisin suoraan.

`LocalBufMut`:lla ei ole inline-polkua eikä se toteuta `Clone`:a: `with_cap` allokoittaa suoraan täsmälleen `cap` tavun otsakkeettoman raakalohkon, kun `cap > 0`, ilman otsaketta, joten 4 KiB:n pyyntö osuu allokaattorin 4 KiB:n kokoluokkaan täsmälleen; `cap == 0` ei allokoikaa kuten `new`. Yksinoikeudellinen tuhoaja vapauttaa raakalohkon suoraan.

- `len` / `cap` / `is_empty` / `remaining_mut`: näkyvä pituus, kapasiteetti, tyhjyys ja jäljellä oleva kirjoitettava.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: näkyvien tavyjen luku ja kirjoitus sekä pituuden säätö, `set_len` on `unsafe`.
- `clear`: piilottaa kaikki tavut ja, jos se on ainoa omistaja, laskee lohkossa alussa vapautuneen etuliitteen takaisin kapasiteettiin; eriytetyllä otsakkeella varustettu lohko eriyttää otsakkeen samalla ja palauttaa otsakkeettomaan tilaan.
- `reserve`: ei allokoia, jos jäljellä oleva kapasiteetti riittää; ainoana omistajana, jos koko lohko riittää, siirretään etuliite takaisin lohkon alkuun ja vapautetaan etuliite; muuten allokoituu uusi raakalohko, jonka kapasiteetti on `len + additional`:n, `GROW_MIN`:n (64) ja vanhan kapasiteetin tuplan maksimi, jonka jälkeen kopioitu etuliite.
- `put_slice` / `put_u8`: varmistaa tilan ensin ja lisää sitten.
- `split_to_frozen` / `freeze`: jäädyttää ensimmäiset `at` tavua tai koko välittämä vain lukuun `LocalBuf`iksi, jakaa saman lohkon muuttavan arvon kanssa eikä välillä ole päällekkäisyyttä; otsakkeeton lohko saa eriytetyn otsakkeen ensimmäisellä jakamisella, `freeze` muuttaa enintään `INLINE_CAP` tavun kuorman inline-kopioinniksi ja vapauttaa raakalohkon.

`LocalMutRaw` on ytimelle luovutettava tokeni; `LocalBufMut`:n `into_raw` luovuttaa sen näkyvän etuliitteen, `into_raw_mut` luovuttaa koko kapasiteetin.

### Sivukappalakertymä

`SizeClass` on viisi kappalekoon luokkaa, `CLASS_CNT` on 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` on 1, 2, 4, 16 ja 64 kB.
- `block_per_arena`: kolme ensimmäistä luokkaa 64 kappaletta per sivualue, `K16` 32 kappaletta, `K64` 16 kappaletta.
- `arena_byte_len`: kappalekoko kertaa kappaletta, aina 4 kB:n monikerta.
- `for_size`: pienin luokka, joka mahtaa kyseisen koon; nolla tai yli 64 kB palauttaa `None`.

`PoolCfg` kuvaa uudelleenkäyttöstrategiaa, `new` olettaa ettei sivualueita pidetä, uudelleenkäyttö vasta kahden peräkkäisen tyhjähetken jälkeen.

- `with_min_keep_arena` / `min_keep_arena`: jokaiselle luokalle tyhjään tilaan pidettävän sivualueiden minimimäärä.
- `with_idle_tick_min` / `idle_tick_min`: kuinka monta peräkkäistä tyhjähettelyä ennen kuin uudelleenkäyttö sallitaan.

`BufPool` pitää yhdessä ydintä viisi tasoa sivulohkovyöhykettä, jokainen sivulohkovyöhyke on suoraan ydinkartattu, lohkon tila pakataan `u64`-bittikarttoihin: ensimmäisen 64 sivulohkovyöhykkeen käytettävyytbittit ovat kaapelin sisällä, lisää on lisäbittikartoissa. Allokaatio ja palautus ovat inline-kuumat polut; palautuksessa vain, kun sivulohkovyöhyke siirtyy täydestä tilaan, jossa on vapaita lohkoja, kirjoitetaan käytettävyytbittit, muuten bittikarttoja ei kosketa. Kaapelitila on `UnsafeCell`:ssä, jokainen operaatio ottaa yksinoikeudellisen lainan kerran samassa kutsussa ja päättää välittömästi, ei lainausriitoja eikä `RefCell`:n ajonaikaisia tarkistuksia; `handle_cnt` on rakenteen ensimmäinen kenttä, jakaa ensimmäisen välimuistirivin `Rc`:n viittauslkmän ja ensimmäisen kaapelin kuuman kenttien kanssa, palautuspolku lukee sen ensin ja päättää sitten, kosketetaanko vapautusatilaa.

- `new` / `with_cfg` / `cfg`: luo kertymän ja lukee tai asettaa strategian.
- `alloc` / `alloc_for`: lainaa kappaleen määrätystä luokasta tai pienimmästä mahtuvasta koosta; jälkimmäinen palauttaa `None`:n nolulle ja liian suurille kokoille.
- `trim_idle_rss`: vastaanottaa monotoniset nanosekuntilukemat, arvioi korkeimman tason kokonaisluvuksi eksponentiaalisesti painotetulla liukuvalle keskiarvolle, mitätöi tyhjien sivualuiden kartoituksen tai hylkää pysyvät sivut paikoillaan, palauttaa uudelleenkäytetyn määrän.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktiiviset kappaleet, kartoitetut sivualuet ja kartoitetut tavut.
- Klonaus lisää vain kahvaslaskuria; viimeisen kahvajan vapautuessa kokonaan tyhjät sivualuet mitätetään heti, kiireiset sivualuet vapauttavat itsensä, kun viimeinen kappale palautetaan.
- Toteuttaa `ReclaimHook`:n, `on_reclaim` siirtää `trim_idle_rss`:iin.

`PooledBuf` on lainattu kirjoitettava kappale, tuhoaminen, jäädytys tai tokenin vapautus palauttaa kappaleen sivualueeseen.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: näkyvä pituus, kappalekoko, luokka ja pituuden säätö.
- `as_slice` / `as_mut_slice` / `set_len`: näkyvät tavut ja `unsafe`-pituuden säätö.
- `freeze`: jäädyttää näkyvät tavut `LocalBuf`:ksi, otsikko vaihdetaan kustomipalautuskutsun kappaleen otsikoksi; vaikka kaikki kertymän kahvas vapautettaisiin, viimeisen näkymän tuhoaminen palauttaa silti kappaleen oikeaan sivualueeseen, tyhjyys palautetaan suoraan.
- Toteuttaa `IoBuf`:n, `IoBufMut`:n ja `SetLen`:n; tokeni `PooledRaw` omistaa koko kappaleen.

### Kombinaattorit

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ja `WriteAtRentExt` toteutetaan automaattisesti kaikille vastaaville virtauksille, palauttaa natiivin `impl Future`:n, ei laatimatta.

- `read_exact`: täyttää `0..buf_cap()`; ensi kierroksella bufferi luovutetaan virtaan suoraan ilman `Slice`-kietoutusta, täyttyy ja palautetaan, vain osittainen luku tai `Interrupted` siirtyy jatkosilmukkaan; nollakapasiteetti onnistuu suoraan, `u32::MAX`:n ylitäminen hylätään luovutusta ennen; lähde päättyy ennenaikaisesti, ilmoitetaan `UnexpectedEof`, virta pienentää buffertä, ilmoitetaan `InvalidData`.
- `write_all`: kirjoittaa koko alustettu etuliite; ensi kierroksella luovutetaan bufferi suoraan, palautetaan yhden kirjoituksen jälkeen; jos vastaanottaja ei hyväksy yhtäkään tavua, ilmoitetaan `WriteZero`.
- `write_vec_all`: kirjoittaa koko vektorin `total_len` mukaan, osittaisen kirjoituksen jälkeen sisäinen kursori piilottaa hyväksytyt tavut, seuraava kierros jatkaa oikeasta kohdasta.
- `read_exact_at`: lukee `&self`:llä peräkkäin osoitetusta kohdasta `off` lähtien, siirtymä etenee edistymisen mukana; siirtymän summa ylittää `u64`:n ilmoittaa `BufError::OffsetOverflow`.
- `write_all_at`: kirjoittaa `&mut self`:llä yksinomaisesti osoitettuna, välttää kirjoitusten sekoittumista samassa kahvassa.

Kunkin menetelmän virheenä puskuri palautetaan virheen mukana.

### Hallittu kopiointi

`copy_managed` ja `copy_managed_pooled` kirjoittavat hallitun lukijan jokaisen lainaaman ikkunan kirjoittajalle: ikkuna kopiotetaan ensin väliaikaisuuteen, sitten `consume` eläkelee, vasta sitten luovutetaan kirjoitettavaksi, joten kirjoittaminen ei lainaa lukijan rengaspuhkurin tilaa.

- `copy_managed`: ensimmäinen kierros allokoii kiinteän 64 KiB otsakkeettoman `LocalBufMut` väliaikaiseen käyttöön, jokainen seuraava kierros `clear` ja sitten `put_slice`.
- `copy_managed_pooled`: ensimmäinen kierros ottaa kertymästä pienimmän ikkunaan mahtuvan kappaleen, ikkunan kasvaessa korkeintaan `K64`:iin, yli kaikkien luokkien ilmoittaa `InvalidInput`; väliaikainen kappale tulee kertymästä, virheessä tai peruutuksessa palautetaan suoraan.
- Molemmat palauttavat kirjoittajan hyväksymien tavyjen kokonaismäärän, lasku ylittää `u64`:n ilmoittaa `InvalidData`.

Molempien ainoa ero on väliaikaisen kappaleen lähde: ensimmäinen luo oman kumikappaleen, jälkimmäinen käyttää kertymän kappaleita uudelleen.

### Valinnainen tavukahva

Kun valinnainen `bytes`-riippuvuus on käytössä, `ByteBuf` kääreet muuttumattoman `Bytes`:n, `ByteBufMut` kääreet `BytesMut`:n, molemmat ovat `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, sekä kaksisuuntainen muunnos `Bytes`:n kanssa; toteuttaa `IoBuf`:n, tokeni on `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; toteuttaa `IoBuf`:n, `IoBufMut`:n ja `SetLen`:n, kirjoitettava osoite kattaa koko kapasiteetin.

### Virheet

`BufError`:llä on kolme variantia: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ja `OffsetOverflow { off, delta }`; muunnos `io::Error`:ksi kartoittaa kaikki yhdistetyksi `InvalidInput`:ksi.
