[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

Warstwa asynchronicznego systemu plików w hio.

Jedno otwarcie, para transferów pozycyjnych i zestaw operacji swobodnych pokrywają wszystkie wymagania silnika przechowywania wobec dysku: odczyt i zapis wg przesunięcia, trzy poziomy trwałości, rezerwacja przestrzeni, wskazówki cache'a, tworzenie katalogów, zmiana nazwy i enumeracja.

Cały interfejs nie zawiera żadnego warunkowego kodowania zależnego od systemu operacyjnego; ten sam zestaw wywołań napędza zarówno symulację w pamięci, jak i backendy kqueue, io_uring oraz IOCP.

Opcje otwarcia są przypięte do danego sterownika i zwracają bezpośrednio `File`. `File` implementuje cechę najmu pozycyjnego, dzięki czemu uniwersalne funkcje pomocnicze nie muszą wskazywać konkretnego typu sterownika.

`DirectBufWriter` skleja dowolnie krótkie fragmenty w pełne sektory i zapisuje je do pliku otwartego w trybie niebuforowanym. `FileBufReader` i `FileBufWriter` wypożyczają za każdym razem tylko jeden blok z puli buforów; gdy uchwyt jest wstrzymany, nie zajmuje bufora.

`send_file` uruchamia transfer na poziomie jądra wyłącznie wtedy, gdy plik i gniazdo należą do tego samego sterownika; `send_file_fallback` zapewnia przełączanie oparte na puli buforów dla backendów bez sendfile.

Wszystkie argumenty ścieżek mają niezależne od siebie czas życia. Krótkożyjące ścieżki lokalne można bezpośrednio przekazać dowolnej operacji, bez wydłużania wypożyczenia sterownika.

## Główne cechy

- Sterownik jako kontekst: `OpenOpt::new(driver)` pamięta sterownik, `open` zwraca bezpośrednio `File`; `File` implementuje jednocześnie `AsyncReadAtRent`, `AsyncWriteAtRent` i `AsDriverFile` – odczyt wg przesunięcia nie przesuwa kursora, a wielu czytelników może współdzielić ten sam uchwyt.
- Trzy poziomy synchronizacji: `sync_data` zapisuje wyłącznie dane, `sync_barrier` zapisuje na dysk również metadane, `sync_all` dociera za bufor zapisu urządzenia (na macOS to `F_FULLFSYNC`).
- Automatyczne sklecanie sektorów: `DirectBufWriter` wewnętrznie utrzymuje bufor wyrównany do sektora; po wypełnieniu całego sektora natychmiast zapisuje go na dysk, a `flush` domyka ostatni fragment zgodnie z `FlushMode` – zerowaniem lub odczytem oryginalnego sektora w celu zachowania jego bity końcowych. Na ścieżce krytycznej nie ma przydziałów z kopca.
- Odczyt i zapis oparte na puli: `FileBufReader` i `FileBufWriter` wypożyczają bloki z [BufPool](https://docs.rs/hio_buf) na żądanie; po opróżnieniu blok jest zwracany, a uchwyt w spoczynku nie zajmuje pamięci.
- Zero-copy bez zależności krzyżowych: `send_file` ogranicza się do `SendFileDriver`, `AsDriverFile` i `AsDriverSock`; najpierw weryfikuje, że plik i gniazdo pochodzą z tego samego sterownika, a następnie przekazuje backendowi wywołanie `sendfile`, `SPLICE` lub `TransmitFile`; pakiet ten w związku z tym nie zależy od żadnych pakietów protokołu sieciowego.
- Liniowy model własności uchwytu: `close` konsumuje uchwyt i czeka, aż sterownik asynchronicznie go zamknie; destruktor natomiast zwalnia uchwyt synchronicznie w wątku wywołującym przez `file_drop`, bez alokacji i bez zależności od executora.

## Struktura modułów

- `src/error.rs`: warianty `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` enumu `FsError`, alias `Result` oraz konwersja do `std::io::Error`.
- `src/opt.rs`: łańcuchowy budowniczy `OpenOpt`, obsługujący odczyt/zapis, tworzenie, wykluczające tworzenie, cięcie, dopisywanie, zapis bezpośredni, pomijanie cache'a i bity uprawnień.
- `src/file.rs`: otwieranie, transfer pozycyjny, odczyt z wypełnianiem i zapis z opróżnianiem, synchronizacja, cięcie, rezerwacja, wskazówki, metadane i zamykanie `File`.
- `src/op.rs`: funkcje swobodne do odczytu i zapisu całego pliku oraz zarządzania katalogami; przyjmują sterownik i ścieżkę.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` i `FileBufWriter`.
- `src/send_file.rs`: `send_file` i `send_file_fallback`.
- `examples/fs_direct.rs`: kompletna demonstracja zapisu niebuforowanego fragmentów o nieparzystej długości, a następnie odczytu i weryfikacji przez czytnik oparty na puli.

## Przykład użycia

Poniższy kompletny, działający przykład odpowiada `examples/fs_direct.rs`:

```rust
//! Writes odd-sized chunks to an unbuffered file through the sector-aligned
//! writer, then reads them back through a pooled reader.
//!
//! The mock backend keeps the whole example in memory, so it runs everywhere
//! without touching a real descriptor. Every future is driven by the tiny loop
//! below, which needs no executor crate.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Sizes of the chunks handed to the writer, none of them sector aligned.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Directory the example writes into.
const DIR: &str = "/demo";

/// Drives `fut` to completion by polling it between loop steps.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // The mock refuses unbuffered opens until the backend claims support.
  driver.set_direct_supported(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Chunks of any length, streamed into whole sectors.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Trims the zero padding of the last sector back to the logical length.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Reading back through one pooled block at a time returns exactly those bytes.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Interfejs

### Otwieranie

Każda metoda `OpenOpt` konsumuje i zwraca budowniczy; `open` wypożycza budowniczy, aby zakończyć otwarcie. `direct(true)` wymaga, by backend natywnie włączył transfer niebuforowany; gdy urządzenie nie spełnia tego warunku, otwarcie kończy się błędem zamiast cichego cofnięcia do bufora stronic, dzięki czemu gałąż awaryjna po stronie wywołującej jest zawsze osiągalna.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` zwraca podległy `hio_trait::OpenOpt`, `driver` zwraca przypięty sterownik.

### Transfer pozycyjny i zarządzanie przechowywaniem

`File::read_at` i `write_at` inicjują po jednym transferze, zwracając faktyczną liczbę bajtów i bufor. `read_exact_at` i `write_all_at` działają w pętli wewnętrznej – za każdym razem przekazują widok na tę samą pamięć tylko nieprzetworzony fragment, dzięki czemu żaden bajt nie jest kopiowany.

`sync_data`, `sync_barrier` i `sync_all` odpowiadają trzem poziomom trwałości; `set_len` obcina lub rozszerza plik, `allocate` rezerwuje miejsce bez wydłużania pliku, `advise` wskazuje wzorzec dostępu, `stat` odczytuje metadane, a `close` konsumuje uchwyt i czeka na jego zwolnienie; destruktor natomiast oddaje go synchronicznie przez `file_drop` — żadna z tych dwóch ścieżek nie powoduje wycieku deskryptorów.

`File::open` otwiera w trybie tylko do odczytu, `File::create` tworzy z cięciem, `File::from_raw` przejmuje uchwyt już otwarty przez backend.

### Zapis sektorowy

`DirectBufWriter::new` używa sektora 4 KB, `with_sector` przyjmuje dowolną potęgę 2 nie mniejszą niż 4 KB; nieprawidłowa wartość zwraca `FsError::InvalidSectorSize`.

`write` przyjmuje fragment dowolnej długości; po wypełnieniu całego sektora zapisuje go na dysk. `flush` domyka ostatni fragment, po czym można kontynuować zapis. `close` domyka, w razie potrzeby tnie do długości zapisu i zamyka. Gdy zapis się nie powiedzie, dany sektor pozostaje w pamięci wewnętrznej – kolejny `write` lub `flush` najpierw go powtórzy, a wywołujący nie musi go ponownie przedkładać.

`flush_mode` wybiera sposób domykania: `FlushMode::ZeroPad` wykonuje wyłącznie wypełnianie zerami, `FlushMode::ReadModifyWrite` najpierw odczytuje oryginalny sektor, zachowując zapisane bajty za logicznym końcem. `sync_on_flush` sprawia, że każdy zapis dociera do bufora zapisu urządzenia. `exact_len` ustawia długość pliku na logiczną długość zapisu – działa wyłącznie przy wypełnianiu zerami, bo read-modify-write służy właśnie zachowaniu końcówki sektora.

### Odczyt i zapis oparte na puli

`FileBufReader::new` używa bloków 64 KB, `with_class` określa `SizeClass`. `fill_buf` wypożycza bieżące okno, `consume` zwraca przedrostek, `read` i `read_exact` bezpośrednio kopiują do fragmentu wywołującego. Gdy okno zostanie opróżnione, bufor jest natychmiast zwracany; `release_idle` oddaje do puli również niewykorzystane okno i cofa przesunięcie pliku do nieprzeczytanych bajtów – przy następnym odczycie zostaną one pobrane ponownie.

`FileBufWriter::new` i `with_class` działają analogicznie. `write_all` tymczasowo przechowuje bajty w bloku puli; po wypełnieniu commituje. `flush` commituje pozostałe bajty i zwraca bufor. Niekompletny odczyt wznawia się od przesunięcia, w którym się zatrzymał; `Interrupted` jest ponawiany wewnętrznie, a blok bufora nie jest ponownie wypożyczany.

Do plików niebuforowanych należy stosować `DirectBufWriter`: pisarz oparty na puli podczas `flush` może commitować długość mniejszą niż jeden sektor.

### Transfer plików zero-copy

`send_file` przyjmuje `AsDriverFile` i `AsDriverSock`; po zweryfikowaniu, że oba należą do tego samego sterownika, iteracyjnie inicjuje transfer na poziomie jądra, aż do osiągnięcia żądanej długości lub końca pliku, zwracając faktyczną liczbę przetransferowanych bajtów.

`send_file_fallback` przeznaczony jest dla transferów obsługujących wyłącznie `AsyncWriteRent`: wypożycza bloki 64 KB z puli buforów, odczytując i natychmiast zapisując; blok jest zwracany po każdym commitcie. Zakres zapisu przy każdym odczycie jest zawężany do żądanego przedziału – sterownik nie odczytuje poza ten przedział.

### Operacje swobodne

`read` wczytuje cały plik, `write` nadpisuje cały plik, `metadata` odczytuje metadane ścieżki; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` i `read_dir` odpowiadają operacjom katalogów o tej samej nazwie, a `list_file_li` zwraca wyłącznie nazwy zwykłych plików w katalogu.
