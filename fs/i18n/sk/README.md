[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

Asynchrónna súborová vrstva hio.

Jedným otvorením, párom bodových prenosov a sadou voľných operácií pokrýva všetky požiadavky storage engine na disk: čítanie a zápis podľa offsetu, tri úrovne perzistentnosti, rezervovanie miesta, nápoveda cache, vytváranie adresárov, premenúvanie a enumerácia.

Celé rozhranie neobsahuje žiadny podmienkový preklad podľa operačného systému; rovnaké volanie poháňa aj simulaciu v pamäti, aj backendy kqueue, io_uring aj IOCP.

Možnosti otvorenia sú viazané na konkrétny driver a vracajú priamo `File`. `File` implementuje bodové požičané rozhranie, takže všeobecné pomocné funkcie netrebuje menovať konkrétny typ drivera.

`DirectBufWriter` spája krátke úseky ľubovoľnej dĺžky do celých sektorov a zapisuje ich do súboru otvoreného v nebufrovom režime. `FileBufReader` aj `FileBufWriter` si z buffer pool požičajú vždy len jeden blok; keď je úchyt neaktívny, buffer sa uvoľní.

`send_file` spustí jadrový prenos len vtedy, keď súbor a socket patria do toho istého drivera; `send_file_fallback` poskytuje poolovanú prepravu pre backendy bez sendfile.

Každý parameter cesty má vlastný životný cyklus. Lokálne cesty s krátkym životným cyklom možno priamo predať ktorejkoľvek operácii bez nutnosti predĺžovať požičanie drivera.

## Kľúčové vlastnosti

- Driver je kontext: `OpenOpt::new(driver)` si driver zapamätá, `open` vracia priamo `File`; `File` súčasne implementuje `AsyncReadAtRent`, `AsyncWriteAtRent` aj `AsDriverFile` – čítanie podľa offsetu neposúva kurzor, viac čitateľov môže zdieľať ten istý úchyt.
- Tri úrovne synchronizácie: `sync_data` prehodí len dáta, `sync_barrier` zapíše aj metadáta na disk, `sync_all` sa prehodí až za write cache zariadenia (na macOS je to `F_FULLFSYNC`).
- Automatické spájanie sektorov: `DirectBufWriter` interné drží buffer zarovnaný na sektor; po napísaní celého sektora sa okamžite prehodí na disk, pri `flush` sa posledný blok doplní podľa `FlushMode` – nulové doplnenie, alebo prečítanie pôvodného sektora s zachovaním záverečných bajtov. Na horúcej ceste nejaká alokácia z heapu nenastane.
- Poolované prúdové čítanie a zápis: `FileBufReader` aj `FileBufWriter` si blok z [BufPool](https://docs.rs/hio_buf) požičajú podľa potreby, po vyprázdnení ho vrátia; nečinné úchyty neobsadzujú žiadnu pamäť.
- Zero-copy bez krížových závislostí: `send_file` vyžaduje len `SendFileDriver`, `AsDriverFile` a `AsDriverSock`; najprv overí, či súbor a socket pochádzajú z toho istého drivera, potom prenechá backendu výzvu `sendfile`, `SPLICE` alebo `TransmitFile`; tento balík preto nezávisí od žiadneho balíka sietových protokolov.
- Lineárne vlastníctvo úchytov: `close` spotrebuje úchyt a čaká, kým ovládač asynchrónne uzavrie; deštruktór prostredníctvom `file_drop` synchronne uvoľní úchyt v volajúcom vlákne, s nulovou alokáciou a bez závislosti od vykonávača.

## Štruktúra modulov

- `src/error.rs`: vetvy `FsError` – `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` – alias `Result` a konverzia na `std::io::Error`.
- `src/opt.rs`: reťazový builder `OpenOpt` pokrývajúci čítanie/zápis, vytvorenie, výhradné vytvorenie, zrezanie, pridávanie na koniec, priamy zápis, obíjanie cache a povolenia.
- `src/file.rs`: otváranie, bodové prenosy, plnené čítanie a vypúšťaný zápis, synchronizácia, zrezanie, rezervovanie, nápoveda, metadáta a zatváranie v `File`.
- `src/op.rs`: voľné funkcie na čítanie/zápis celých súborov a správu adresárov, prijímajúce driver a cestu.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` a `FileBufWriter`.
- `src/send_file.rs`: `send_file` a `send_file_fallback`.
- `examples/fs_direct.rs`: kompletná ukázka nebufrového zápisu nepárnych krátkych úsekov a ich následného načítania a overenia cez poolovaného čitateľa.

## Príklad použitia

Nasledujúci kompletný spustiteľný príklad zodpovedá `examples/fs_direct.rs`:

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

## Rozhranie

### Otváranie

Každá metóda `OpenOpt` spotrebuje a vracia builder; `open` požičia buildera a dokončí otvorenie. `direct(true)` vyžaduje, aby backend natívne zapol nebufrový prenos; ak zariadenie to nedokáže zabezpečiť, otvorenie priamo zlyhá namiesto tichého reťu na page cache – degradačná vetva volajúceho je preto vždy dosiahnuteľná.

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

`raw_opt` vráti podkladový `hio_trait::OpenOpt`, `driver` vráti viazaný driver.

### Bodové prenosy a správa úložiska

`File::read_at` a `write_at` spustia po jednom prenose a vrátia skutočný počet bajtov spolu s bufferom. `read_exact_at` a `write_all_at` sa vo vnútri opakujú v cykle; pri kažtom kole podajú len ešte nespracovaný úsek pohľadu na ten istý buffer – počas celého procesu sa žiadne bajty nekopírujú.

`sync_data`, `sync_barrier` a `sync_all` zodpovedajú trom stupňom perzistentnosti; `set_len` skráti alebo rozšíri súbor, `allocate` rezervuje priestor bez rozširovania súboru, `advise` oznamuje režim prístupu, `stat` prečíta metadáta, `close` spotrebuje úchyt a čaká na uvoľnenie; deštruktór prostredníctvom `file_drop` synchronne vráti úchyt, a v žiadnej z oboch dráh nedochádza k úniku deskriptorov.

`File::open` otvorí iba na čítanie, `File::create` zapíše a zreže, `File::from_raw` prevzme už otvorený úchyt backendu.

### Zápis sektorov

`DirectBufWriter::new` používa 4 kB sektor; `with_sector` prijme ľubovoľnú mocninu 2, ktorá je aspoň 4 kB, neplatná hodnota vráti `FsError::InvalidSectorSize`.

`write` prijme rez ľubovoľnej dĺžky; po napísaní celého sektora sa okamžite prehodí na disk. `flush` doplní posledný blok, ďalej možno pokračovať vo výpise. `close` doplní, podľa potreby zreže na zapísanú dĺžku a uzavrie. Po zlyhaní zápisu zostáva sektor interné prechodne uložený; ďalšie `write` alebo `flush` ho najprv skúsia znova – volajúci nemusí odovzdávať znova.

`flush_mode` vyberá spôsob dopĺňania: `FlushMode::ZeroPad` len nuly doplní, `FlushMode::ReadModifyWrite` najprv prečíta pôvodný sektor a zachová bajty uložené za logickým koncom. `sync_on_flush` zabezpečí, že každý zápis na disk prejde cez write cache zariadenia. `exact_len` nastaví dĺžku súboru presne na logickú dĺžku zápisu – platí len pri nulovom doplnení; read-modify-write slúži práve na zachovanie záveru sektora.

### Poolované prúdové čítanie a zápis

`FileBufReader::new` používa 64 kB bloky; `with_class` určí `SizeClass`. `fill_buf` požičia aktuálne okno, `consume` vráti spotrebovaný predpon, `read` a `read_exact` skopírujú priamo do rezu volajúceho. Po vyprázdnení okna sa buffer okamžite vráti; `release_idle` vráti do buffer pool aj nespomnané okno a posunie offset súboru naspäť k neprečítaným bajtom – pri ďalšom čítaní sa k nim opäť dostanú.

`FileBufWriter::new` a `with_class` sa používajú rovnako. `write_all` prechodne uloží bajty do poolovaného bloku; po napísaní celého bloku sa odovzdá. `flush` odovzdá zostávajúce bajty a vráti buffer. Skraté čítanie pokračuje od pozastaveného offsetu; `Interrupted` sa interné znova skúsi – poolovaný blok sa preto nepožičia znova.

Pre nebufrové súbory používajte `DirectBufWriter`: poolovaný zapisovateľ pri `flush` môže odovzdať dĺžku kratšiu ako jeden sektor.

### Zero-copy prenos súborov

`send_file` prijme `AsDriverFile` a `AsDriverSock`; po overení, že oba patria do toho istého drivera, cyklicky spúšťa jadrové prenosy, kým sa nedoručí požadovaná dĺžka alebo sa nedosiahe koniec súboru, a vráti skutočný počet prenesených bajtov.

`send_file_fallback` slúži pre prenos s len `AsyncWriteRent`: po 64 kB požičia blok z buffer pool, prečíta ho a ihneď zapíše; po každom odovzdaní sa blok vráti. Priestor na zápis pri každom čítaní sa zužuje na požadovanú hranicu – driver nečíta za jej hranice.

### Voľné operácie

`read` načíta celý súbor, `write` prepíše celý súbor, `metadata` prečíta metadáta cesty; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` a `read_dir` zodpovedajú adresárovým operáciám s rovnakým menom; `list_file_li` vráti len názvy bežných súborov v adresári.
