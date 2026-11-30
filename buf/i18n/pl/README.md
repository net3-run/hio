[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Podstawowa warstwa buforów w czasie wykonania hio; dostarcza pętli zdarzeń pojedynczego rdzenia: wyrównaną pamięć, zwarte widoki, nieatomowych lokalnych właścicieli, pulę bloków stron wyrównanych do stron oraz nieopakowane kombinatory odczytu i zapisu.

W synchronicznych wywołaniach odczytu i zapisu, podczas gdy kernel trzyma bufor, strona użytkownika nie może pozostawić wykluczonego wskaźnika; po powrocie bufor musi zostać oddany w nienaruszonym stanie. `hio_buf` zakodowało te ograniczenia w typach: adres pozostaje stabilny przez cały cykl życia, właścicielstwo jest przekazywane jako całość i odbudowywane, a niepowodzenie ani odwołanie nie powodują wycieku alokacji.

## Kluczowe cechy

- Przekazanie bez aliasowania: żeton trzyma pełne właścicielstwo, podczas użycia przez kernel nie ma zwisających odwołań.
- Stabilność adresu: osadzony ładunek jest podnoszony do wspólnego bloku przed przekazaniem kernelowi; przeniesienie żetonu nie unieważnia wskaźnika.
- Zwarte widoki: przesunięcia zapisywane są jako `u32`; powtarzalne podziałanie nie alokuje ponownie.
- Nieatomowe zliczanie: wewnątrz pojedynczego rdzenia liczba właścicieli jest utrzymywana zwykłą liczbą całkowitą, co eliminuje instrukcje atomowe.
- Pule zero-kopiowania: zamrażanie jedynie przenosi właścicielstwo; blok jest zwracany do puli, gdy ostatni widok go puszona.
- Odzyskiwanie nieaktywnych: decyzja o odmapowaniu lub o usunięciu rezydujących stron w miejscu jest podejmowana na podstawie wysokiego znacznika aktywności.
- Niepowodzenie nie gubi bufora: kombinatory zwracają błąd razem z buforem.
- Opcjonalne `bytes`: dostarcza opakowania `Bytes` i `BytesMut`.

## Układ plików

- `src/lib.rs`: eksport modułów; wszystkie publiczne typy importowane z korzenia crate.
- `src/error.rs`: `BufError` i konwersja do `io::Error`.
- `src/sys.rs`: prywatne wywołania systemowe, podpowiedzi o stronach olbrzymich, mapowanie i zwalnianie bloków stron, usuwanie rezydujących stron.
- `src/raw.rs`: `IoPair`, a przy opcjonalnej zależności `bytes` również `ByteBuf` i `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` i `AlignedBuf`.
- `src/slice.rs`: `Slice` oraz cechy rozszerzeń podziału po stronie odczytu i zapisu: `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` oraz żetony `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` i `CLASS_CNT`.
- `src/comb.rs`: cztery cechy kombinatorów, a także `copy_managed` i `copy_managed_pooled`.
- `examples/buf_basic.rs`: kompletny działający przykład.

## Użycie i interfejs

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

Kompletny działający przykład patrz [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Interfejs

### Pamięć wyrównana

Adres początkowy `AlignedBuf` jest wyrównany do `ALIGN_4K` (4096 bajtów); struktura zajmuje 24 bajty i służy do bezpośredniego odczytu/zapisu. Posiada wyłączną alokację całego bloku, może być przenoszona między wątkami, ale nie współdzieli bajtów zapisu.

- `try_with_cap` / `with_cap`: alokuje `cap` bajtów; widoczna długość wynosi zero; gdy układu nie da się przedstawić, pierwszy zwraca `BufError::CapOverflow`, drugi powoduje panikę.
- `with_zeroed`: alokuje `cap` bajtów i zeruje pamięć; widoczna długość jest równa pojemności.
- `from_slice`: alokuje i kopiuje `src`; widoczna długość jest równa długości kreski.
- `cap` / `len` / `is_empty`: pojemność, widoczna długość i sprawdzenie pustości.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adres pierwszego bajtu i widoczny przedrostek.
- `clear` / `truncate` / `set_len`: ukrycie wszystkich bajtów, obcięcie, zmiana widocznej długości; `set_len` jest `unsafe`, przy przekroczeniu pojemności obcina do pojemności.
- `hint_hugepage`: prosi kernel o wsparcie tej alokacji stronami olbrzymimi; `false` oznacza brak wsparcia, odrzucenie lub brak bajtów do podpowiedzi.

Wartość pusta używa zwisającego wskaźnika o adresie `ALIGN_4K`; kreska zerowej długości pozostaje legalna. `Deref`, `AsRef` i `AsMut` kierują się na widoczny przedrostek. Żeton `IoBuf` to adres, pojemność i długość; `IoBufMut` dodatkowo przekazuje kernelowi całą pojemność.

### Zwarte widoki

`Slice<B>` przechowuje `start..end` na buforze bazowym; oba przesunięcia są spakowane do `u32`, `Slice<Vec<u8>>` zajmuje dokładnie 32 bajty; ponowne podziałanie nie alokuje.

- `Slice::new` / `new_mut`: sprawdzają zakres odpowiednio względem zainicjowanego przedrostka i zapisywalnej pojemności; wyjście poza zakres zwraca `BufError::SliceOutOfBound`, a gdy przesunięcie końcowe nie mieści się w `u32` zwraca `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: pobranie lub wypożyczenie właściciela; dwa ostatnie wychodzą z widoku.
- `start` / `end` / `range`: absolutne przesunięcia widoku w buforze bazowym.
- `sub_slice` / `sub_slice_mut` / `flatten`: dalsze podziałanie lub scalenie dwóch warstw widoków w jedną.
- `IoBufExt::try_slice` / `slice`: tworzą widok dla każdego buforu tylko do odczytu; `slice` powoduje panikę przy wyjściu poza zakres.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: tworzą widok zapisywalny dla każdego bufora zapisywalnego.

`Slice` implementuje `IoBuf`, `IoBufMut` i `SetLen`: przy rozbiórce adres bazowy jest przesuwany do widocznego początku, żeton trzyma całą alokację, a przy odbudowie ten sam widok jest odtwarzany na podstawie żetonu.

### Wektor dwusegmentowy

`IoPair<A, B>` to para dwóch buforów; pola są publiczne, jedno wywołanie pozwala przesłać oba segmenty.

- `new` / `into_inner`: opakowanie i pobranie dwóch właścicieli.
- `IoVecBuf`: `vec_len` zawsze wynosi 2, `total_len` to suma dwóch zainicjowanych długości, `into_raw_vec` zapisuje co najwyżej dwa wpisy.
- `IoVecBufMut`: `total_cap` to suma dwóch pojemności, `into_raw_mut_vec` zapisuje co najwyżej dwa wpisy zapisywalne, `set_vec_len` najpierw wypełnia pierwszy segment, a dopiero potem przydziela drugi.

Po rozbiórce pierwszego bufora strażnik trzyma żeton; gdy rozbiórka drugiego powoduje panikę, strażnik odtwarza pierwszy – bez wycieku ani podwójnego zwolnienia.

### Lokalni właściciele

`LocalBuf` i `LocalBufMut` należą wyłącznie do jednego rdzenia; licznik odwołań umieszczony jest w `Cell<u32>`, typy są oznaczone jako niespełniające ani `Send`, ani `Sync`.

`LocalBuf` ma trzy sposoby przechowywania: obciążenia nieprzekraczające 23 bajtów (`INLINE_CAP`) są umieszczane bezpośrednio w wartości; statyczne obciążenia pożyczają `&'static [u8]`; większe obciążenia trafiają do wspólnego bloku. Wspólne bloki mają dwa rodzaje nagłówków: zwykły blok umieszcza 16-bajtowy `RcShared` wraz z obciążeniem w tym samym przydziale, a oderwany nagłówek `DetachedShared` jest alokowany osobno i wskazuje na surowy blok o dokładnym rozmiarze. Tylko `LocalBuf` implementuje `Clone`: obciążenie inline jest kopiowane bajt po bajcie, statyczne obciążenie jest współdzielone, a licznik referencji wspólnego bloku jest zwiększany o jeden.

- `new` / `from_static`: wartość pusta nie alokuje, statyczny ładunek nie jest kopiowany.
- `copy_from_slice`: kopiuje obciążenie do wartości inline lub do zwykłego bloku wspólnego.
- `from_vec`: obciążenia nieprzekraczające `INLINE_CAP` są kopiowane inline; większe obciążenia bezpośrednio przejmują przydział stosowy `Vec`, bez kopiowania i ponownego alokowania; puste wektory są traktowane jako zwykła kopia i samodzielnie zwalniane.
- `len` / `is_empty` / `as_slice`: widoczne bajty.
- `slice`: ładunek osadzany jest kopiowany do nowej wartości osadzonej; statyczny i wspólny blok są współdzielone zero-kopiowania – wspólny blok najpierw inkrementuje, a następnie przesuwa wskaźnik.
- `split_to` / `split_off`: dzielą widoczne bajty na dwa fragmenty w podanej pozycji; wspólny blok tylko inkrementuje odwołanie i przesuwa wskaźnik, ładunek osadzany jest kopiowany w miejscu.
- `try_into_mut`: udaje się tylko wtedy, gdy obciążenie jest zwykłym blokiem wspólnym lub blokiem z oderwanym nagłówkiem i `ref_cnt == 1`; obciążenia inline, statyczne, wciąż posiadające innych właścicieli oraz bloki z puli są zwracane bez zmian. Blok z oderwanym nagłówkiem jest jednocześnie oderwany od nagłówka i przywracany do beznagłówkowego bufora do zapisu za pomocą oryginalnego adresu bazowego i pojemności. Po sukcesie, gdy `len > 0`, od `ptr` do końca bloku można zapisywać; gdy `len == 0`, prefiks jest bezpośrednio odzyskiwany.

`IoBuf::into_raw` dla `LocalBuf` najpierw podnosi niepusty ładunek osadzony do wspólnego bloku; przeniesienie żetonu nie unieważnia adresu przekazanego kernelowi; pusty osadzony zwraca zwisający adres o długości zero. Żeton `LocalRaw` w całości trzyma oryginalną wartość; `from_raw` pobiera ją bezpośrednio.

`LocalBufMut` nie ma ścieżki inline i nie implementuje `Clone`: `with_cap` przy `cap > 0` bezpośrednio alokuje surowy beznagłówkowy blok o dokładnym rozmiarze `cap` bajtów, bez jakiegokolwiek nagłówka, więc żądanie 4 KiB dokładnie trafia do klasy rozmiaru 4 KiB alokatora; `cap == 0` nie alokuje niczego, tak jak `new`. Destructór wyłączny bezpośrednio zwalnia surowy blok.

- `len` / `cap` / `is_empty` / `remaining_mut`: widoczna długość, pojemność, sprawdzenie pustości i pozostała część zapisywalna.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: odczyt i zapis widocznych bajtów oraz zmiana długości; `set_len` jest `unsafe`.
- `clear`: ukrywa wszystkie bajty, a gdy jest jedynym właścicielem, odzyskuje zwolniony prefiks na początku bloku i zwraca go do pojemności; bloki z oderwanym nagłówkiem są jednocześnie oderwane od nagłówka i przywracane do stanu beznagłówkowego.
- `reserve`: gdy pozostała pojemność jest wystarczająca, nie alokuje; gdy jest jedynym właścicielem i cały blok wystarcza, przenosi prefiks na początek bloku i odzyskuje prefiks; w przeciwnym razie alokuje nowy surowy blok, pojemność przyjmuje maksimum z `len + additional`, `GROW_MIN` (64) i dwukrotności starej pojemności, po czym kopiuje prefiks.
- `put_slice` / `put_u8`: najpierw zapewnia miejsce, a następnie dokleja.
- `split_to_frozen` / `freeze`: zamraża pierwsze `at` bajty lub cały segment w postaci tylko do odczytu `LocalBuf`, współdzieląc ten sam blok z wartością zmienną przy nieprzekrywających się zakresach; bloki beznagłówkowe przy pierwszym współdzieleniu otrzymują oderwany nagłówek, `freeze` dla obciążeń nieprzekraczających `INLINE_CAP` przechodzi na kopiowanie inline i zwalnia surowy blok.

`LocalMutRaw` to żeton przekazywany kernelowi; `into_raw` dla `LocalBufMut` przekazuje widoczny przedrostek, `into_raw_mut` przekazuje całą pojemność.

### Pula bloków stron

`SizeClass` to pięć klas rozmiaru bloku, `CLASS_CNT` wynosi 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` wynosi odpowiednio 1, 2, 4, 16 i 64 KB.
- `block_per_arena`: trzy pierwsze klasy mają po 64 bloki w strefie, `K16` ma 32 bloki, `K64` ma 16 bloków.
- `arena_byte_len`: rozmiar bloku pomnożony przez liczbę bloków; zawsze wielokrotność 4 KB.
- `for_size`: najmniejsza klasa, która pomieści podany rozmiar; zero lub więcej niż 64 KB zwraca `None`.

`PoolCfg` opisuje strategię odzyskiwania; `new` domyślnie nie zatrzymuje stref; odzyskiwanie następuje dopiero po dwóch kolejnych nieaktywnych taktach.

- `with_min_keep_arena` / `min_keep_arena`: minimalna liczba stref zatrzymywanych, gdy dana klasa jest nieaktywna.
- `with_idle_tick_min` / `idle_tick_min`: liczba kolejnych nieaktywnych taktów, po której dozwolone jest odzyskiwanie.

`BufPool` w ramach jednego rdzenia utrzymuje pięć poziomów stref bloków stronicowych; każda strefa jest mapowana bezpośrednio z jądra, a stany bloków są spakowane do bitmapy `u64`: bity dostępności pierwszych 64 stref bloków stronicowych są inline w wiadrze, dalsze trafiają do uzupełniających bitmap. Alokacja i zwalnianie to zinlineowane gorące ścieżki; przy zwalnianiu tylko wtedy, gdy strefa bloków stronicowych przechodzi ze stanu pełnego na posiadanie wolnych bloków, zapisywany jest bit dostępności, w pozostałych przypadkach bitmapa pozostaje nietknięta. Stan wiadra jest przechowywany w `UnsafeCell`, każda operacja bierze wyłączone pożyczenie tylko raz w ramach tego samego wywołania i natychmiast je kończy, dzięki czemu nie występują konflikty pożyczenia ani nie ponosi się kosztu sprawdzania w czasie wykonania `RefCell`; `handle_cnt` znajduje się w pierwszym polu struktury, współdzieląc pierwszy wiersz cache z licznikiem `Rc` i gorącym polem pierwszego wiadra; ścieżka zwalniania najpierw odczytuje je, zanim zdecyduje, czy dotknąć stanu wolnych.

- `new` / `with_cfg` / `cfg`: utworzenie puli oraz odczytanie lub ustawienie strategii.
- `alloc` / `alloc_for`: wypożyczenie bloku z podanej klasy lub z minimalnej klasy pomieściwej podany rozmiar; druga opcja zwraca `None` dla zera i nadmiarowych rozmiarów.
- `trim_idle_rss`: przyjmuje monotoniczny odczyt w nanosekundach, szacuje wysoki znacznik przez wykładniczo ważoną średnią kroczącą na liczbach całkowitych, odmapowuje nieaktywne strefy lub usuwa rezydujące strony w miejscu; zwraca liczbę odzyskanych.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktywna liczba bloków, stref i bajtów w mapowaniu.
- Klonowanie zwiększa tylko licznik uchwytów; gdy ostatni uchwyt jest zwalniany, całkowicie nieaktywne strefy są natychmiast odmapowywane, a zajęte strefy samoczynnie się zwalniają, gdy ostatni blok zostanie zwrócony.
- Implementuje `ReclaimHook`; `on_reclaim` przekazuje wywołanie do `trim_idle_rss`.

`PooledBuf` to wypożyczony blok zapisywalny; niszczenie, zamrażanie lub zwolnienie żetonu zwracają blok do strefy.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: widoczna długość, rozmiar bloku, klasa oraz zmiana długości.
- `as_slice` / `as_mut_slice` / `set_len`: widoczne bajty oraz `unsafe` zmiana długości.
- `freeze`: zamraża widoczne bajty w `LocalBuf`, zastępując nagłówek bloku na nagłówek z niestandardowym wywołaniem zwrotnym zwalniania; nawet gdy wszystkie uchwyty puli zostaną zwolnione, destrukcja ostatniego widoku zwróci blok do właściwej strefy, a wartość pusta jest zwracana bezpośrednio.
- Implementuje `IoBuf`, `IoBufMut` i `SetLen`; żeton `PooledRaw` trzyma cały blok.

### Kombinatory

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` i `WriteAtRentExt` są automatycznie implementowane dla wszystkich odpowiadających strumieni; zwracają natywny `impl Future` bez opakowywania.

- `read_exact`: wypełnia zakres `0..buf_cap()`; w pierwszej próbie bufor jest bezpośrednio przekazywany do strumienia, bez owijania w `Slice`, po wypełnieniu zwraca; tylko częściowe odczyty lub `Interrupted` wchodzą w pętlę kontynuacji; pojemność zero zwraca sukces bezpośrednio, przekroczenie `u32::MAX` jest odrzucane przed przekazaniem; gdy źródło kończy się wcześniej, zgłaszane jest `UnexpectedEof`, gdy strumień zmniejszy bufor, zgłaszane jest `InvalidData`.
- `write_all`: zapisuje cały zainicjalizowany prefiks; w pierwszej próbie bufor również jest bezpośrednio przekazywany, po zapisaniu w jednej próbie zwraca; gdy odbiorca nie przyjmuje żadnego bajtu, zgłaszane jest `WriteZero`.
- `write_vec_all`: zapisuje cały wektor zgodnie z `total_len`; po częściowym zapisie wewnętrzny kursor ukrywa przyjęte bajty, a kolejna runda kontynuuje z właściwej pozycji.
- `read_exact_at`: odczyt lokalizowany przez `&self` począwszy od `off`; przesunięcie przesuwa się wraz z postępem; gdy suma przesunięć przekroczy `u64`, zgłasza `BufError::OffsetOverflow`.
- `write_all_at`: zapis lokalizowany przez `&mut self` (wyłączny), co eliminuje krzyżowanie się zapisów na tym samym uchwycie.

W przypadku błędu każda metoda zwraca bufor razem z błędem.

### Kopia zarządzana

`copy_managed` i `copy_managed_pooled` zapisują w strumieniu wyjściowym okna wypożyczane przez zarządzany odczytywacz; okno jest najpierw kopiowane do bufora tymczasowego, następnie wycofywane przez `consume`, i dopiero wtedy przekazywane do zapisu – dzięki temu zapis nie wypożycza bufora pierścieniowego odczytywacza.

- `copy_managed`: w pierwszej rundzie alokuje stały beznagłówkowy `LocalBufMut` o rozmiarze 64 KB jako przestrzeń tymczasową, w każdej kolejnej rundzie wykonuje `clear`, a następnie `put_slice`.
- `copy_managed_pooled`: pierwsza runda pobiera z puli najmniejszy blok pomieściwj rozmiar okna; gdy okno rośnie, maksymalnie do `K64`; przekroczenie wszystkich klas zgłasza `InvalidInput`; blok tymczasowy pochodzi z puli – przy niepowodzeniu lub odwołaniu jest zwracany bezpośrednio.
- Obie funkcje zwracają całkowitą liczbę bajtów przyjętych przez strumień wyjściowy; przekroczenie `u64` w liczeniu zgłasza `InvalidData`.

Jedyna różnica między nimi to źródło bufora tymczasowego: pierwszy tworzy własny blok stogu, drugi ponownie wykorzystuje blok z puli.

### Opcjonalne uchwyty bajtów

Przy włączeniu opcjonalnej zależności `bytes`: `ByteBuf` opakowuje niezmienne `Bytes`, `ByteBufMut` opakowuje `BytesMut`; oba są `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner` oraz dwukierunkowa konwersja z `Bytes`; implementuje `IoBuf`, żetonem jest `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementuje `IoBuf`, `IoBufMut` i `SetLen`; adres zapisywalny obejmuje całą pojemność.

### Błędy

`BufError` ma trzy warianty: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` i `OffsetOverflow { off, delta }`; konwersja do `io::Error` jednolicie mapuje je na `InvalidInput`.
