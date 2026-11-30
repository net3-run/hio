[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

Shtresa asinkrone e sistemit të skedarëve hio.

Me një hapje, një çift transferimesh fikse dhe një grup veprimesh të lira, ajo mbulon kërkesat e plotë të motorit të ruajtjes për disk: lexim dhe shkrim sipas ofsetit, tre nivele persistence, rezervim hapësire, këshillë keshi, krijim direktorësesh, ndryshim emri dhe listim.

Në gjithë ndërfaces nuk ka asnjë kompilim kushtor sipas OS; e njëjta thirrje mund të udhëzojë si simulimin në memorie, ashtu edhe backend-et kqueue, io_uring dhe IOCP.

Opsionet e hapjesit lidhen me një driver dhe kthejnë drejtëpërdrejt `File`. `File` zbaton vetinë e qirasë fikse; ndihmësit e përgjithshëm nuk kanë nevojë të specifikojnë llojin konkret të driverit.

`DirectBufWriter` bashkon copëza me gjatësi të ndryshme në sektorë të plotë, të shkrueshen në skedarë të hapur me transferim pa bufer. `FileBufReader` dhe `FileBufWriter` huazojnë në çdo rast vetëm një bllok nga puçi i buferëve; kur doreza nuk është aktive, nuk zetet më bufer.

`send_file` aktivizon transferim bërthame vetëm kur skedari dhe soketi përbëjnë të njëjtin driver; `send_file_fallback` ofron transitim të puçizuar për backend-et pa sendfile.

Të gjitha argumentet e shtegut kanë cikël të jetës të pavarur. Shtegat lokalë me jetëzgjatje të shkurter mund t'u dorëzohen çdo veprimi pa e zgjatuar huazimin e driverit.

## Karakteristika kryesore

- Driveri është konteksti: `OpenOpt::new(driver)` kujton driverin, `open` kthen drejtëpërdrejt `File`; `File` zbaton njëkohësisht `AsyncReadAtRent`, `AsyncWriteAtRent` dhe `AsDriverFile`; leximi sipas ofsetit nuk shtyn kursorin, dhe lexuesit e shumtë mund të ndajnë të njëjtën dorezë.
- Tre nivele sinxhnizimi: `sync_data` fshin vetëm të dhënat, `sync_barrier` shkruan në disk së bashku me metadatenë, `sync_all` shkon përtej keshit të shkrimit të pajisjes (në macOS është `F_FULLFSYNC`).
- Bashkim automatik i sektorëve: `DirectBufWriter` mban brenda një bufer të ngjitur me sektor; kur plotësohet një sektor i plotë, shkruhet menjëherë në disk. `flush` plotëson bllokun e fundët sipas `FlushMode` — mbushje me zero, ose lexim i pasqyrës së sektorit origjinal për të ruajtur byte-at e fundit të tij. Në shtegun e nxehtë nuk ka asnjë alokim në grumb.
- Lexim/shkrim me rrjedhje të puçizuar: `FileBufReader` dhe `FileBufWriter` huazojnë blloqe nga [BufPool](https://docs.rs/hio_buf) sipas kërkesës; kur zboshohen, i kthejnë menjëherë; dorezat e papërdorura nuk zënë memorie.
- Zero-copy pa varësi kryzore: `send_file` kufizohet vetëm me `SendFileDriver`, `AsDriverFile` dhe `AsDriverSock`; verifikon fillimisht se skedari dhe soketi vijnë nga i njëjti driver, pastaj ia dorëzon backend-it për të aktivizuar `sendfile`, `SPLICE` ose `TransmitFile`; paketa prandaj nuk varas asnjë paketë protokoll rrjeti.
- Pronësia lineare e dorezës: `close` konsumon dorezën dhe pret që drajveri ta mbyllë në mënyrë asinkrone; destruktori, nëpërmjet `file_drop`, e liron dorezën sinkronikisht në fijen thirrëse, me zero alokime dhe pa u varur nga ekzekutori.

## Struktura e moduleve

- `src/error.rs`: degët `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` të `FsError`, alias i `Result` dhe konvertimi te `std::io::Error`.
- `src/opt.rs`: ndërtuesi zinxhi `OpenOpt`, që mbulon lexim/shkrim, krijim, krijim ekskluziv, prerje, shtim, shkrim i drejtpërdrejtë, pa kesh dhe bita e lejeve.
- `src/file.rs`: hapja e `File`, transferime fikse, lexim me mbushje dhe shkrim me boshetim, sinxhnizim, prerje, rezervim, këshillë, metadatenë dhe mbyllje.
- `src/op.rs`: funksione të lira për lexim/shkrim të skedarit të tërë dhe administrim direktorësesh; marrin driver dhe shteg.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` dhe `FileBufWriter`.
- `src/send_file.rs`: `send_file` dhe `send_file_fallback`.
- `examples/fs_direct.rs`: demonstrim i plotë: shkrim pa bufer i fragmenteve me gjatësi jo-të plotë, pastaj lexim përmes lexuesit të puçizuar për verifikim.

## Shembuj përdorimi

Shembulli i mëposhtëm, i plotë dhe i ekzekutueshëm, korrespondon me `examples/fs_direct.rs`:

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

## Ndërfaqja

### Hapja

Çdo metodë e `OpenOpt` konsumon dhe kthen ndërtuesin; `open` huazon ndërtuesin për të përfunduar hapjen. `direct(true)` kërkon nga backend-i të aktivizojë natyrshëm transferimin pa bufer; nëse pajisja nuk e mbështon, hapja dështon direkt në vend që të kthehet qetësisht te keshi faqesh — degja e degradimit te thirrësi prandaj është gjithmonë e arritshme.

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

`raw_opt` merr `hio_trait::OpenOpt` bazë, `driver` merr driverin e lidhur.

### Transferime fikse dhe menaxhim i ruajtjes

`File::read_at` dhe `write_at` secili aktivizon një transferim dhe kthen numrin e vërtetë të byte-ave së bashku me buferin. `read_exact_at` dhe `write_all_at` luan mbrapsht, në çdo rast i dorëzojnë vetëm pjesën e përpunuar te vizat e të njëjtës copëze, pa kopier byte-at gjatë gjithë procesit.

`sync_data`, `sync_barrier` dhe `sync_all` korrespondojnë me tre nivele qëndrueshmërie; `set_len` cungon ose zgjeron skedarin, `allocate` rezervon hapësirë pa e zgjatur atë, `advise` jep një sugjerim për modelin e aksesit, `stat` lexon metadatat, ndërsa `close` konsumon dorezën dhe pret lirimin e saj; destruktori e kthen atë sinkronikisht përmes `file_drop`, dhe në asnjërën nga këto dy rrugë nuk ka rrjedhje përshkruesish.

`File::open` hap vetëm për lexim, `File::create` shkrueen dhe pruan, `File::from_raw` merr dorezën që backend-i e ka hapur tashmë.

### Shkrim me sektorë

`DirectBufWriter::new` përdor sektorë 4KB; `with_sector` prançon çdo fuqi të 2-të jo më të vogël se 4KB; vlerat e paligjshme kthejnë `FsError::InvalidSectorSize`.

`write` pranon copëza me gjatësi të çdo madhësie; kur plotësohet një sektor i plotë, shkruhet menjëherë në disk; `flush` plotëson bllokun e fundit, pas të cilit mund të vazhdohet shkrimi; `close` plotëson, pruan sipas nevojës te gjatësia e shkrirë dhe mbyll. Nëse shkrimi dështon, sektori mbetet përkohësisht brenda; `write` ose `flush` i ardhshëm do ta riprovojë fillimisht — thirrësi nuk ka nevojë ta paraqesë përsëri.

`flush_mode` zgjedh mënyrën e plotësimit: `FlushMode::ZeroPad` bën vetëm mbushje me zero; `FlushMode::ReadModifyWrite` lexon fillimisht sektorin origjinal, duke ruajtur byte-at e ruajtura pas fundit logjik. `sync_on_flush` bën që çdo shkruarje në disk të shkojë te keshi i shkrimit të pajisjes. `exact_len` bën gjatësinë e skedarit të barabartë me gjatësinë logjike të shkrirjes, vlen vetëm me mbushjen me zero — lexo-shndërro-shkruaj ekziston pikërisht për të ruajtur fundin e sektorit.

### Lexim/shkrim me rrjedhje të puçizuar

`FileBufReader::new` përdor blloqe 64KB; `with_class` specifikon `SizeClass`. `fill_buf` huazon dritaren aktuale, `consume` kthen parafiksën, `read` dhe `read_exact` kopiojnë direkt te copëza e thirrësit. Kur dritarja zboshohet, buferi kthehet menjëherë; `release_idle` kthen edhe dritaren jo të boshëtuar te puçi i buferëve dhe tërheq ofsetin e skedarit te byte-at e pa lexuar, të cilat do të merren përsëri te leximi tjetër.

`FileBufWriter::new` dhe `with_class` përdoren njësoj. `write_all` i ruaj provizor byte-at në bllokun e puçit; kur plotësohet, i dorëzon; `flush` dorëzon byte-at e mbetura dhe kthen buferin. Leximet e shkurtra vazhdojnë nga ofseti ku u ndalën; `Interrupted` riprovohet mbrapsht, dhe blloqi i buferit nuk huazohet përsëri.

Për skedarë pa bufer, përdorni `DirectBufWriter`: shkruesit e puçizuar gjatë `flush` mund të dorëzojnë gjatësi më të vogël se një sektor.

### Transfere skedarish pa kopje

`send_file` pranon `AsDriverFile` dhe `AsDriverSock`; pas verifikimit se të dyja përbëjnë të njëjtin driver, aktivizon në mënyrë ciclike transferim bërthame deri sa të dërgohet gjatësia e kërkuar ose të takohet fundi i skedarit, duke kthyer numrin e vërtetë të byte-ave të transferuara.

`send_file_fallback` drejtohet te transferimet që kanë vetëm `AsyncWriteRent`: huazon blloqe 64KB nga puçi i buferëve, lexon dhe shkruar menjëherë, blloqi kthehet pas çdo dorëzimi. Gama e shkrueshme e çdo leximi ngushtohet te intervali i kërkuar; driveri nuk lexon jashtë tij.

### Veprime të lira

`read` lexon tërë skedarin, `write` e mbulon tërë skedarin, `metadata` lexon metadatenë e shtegut, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` dhe `read_dir` përkat veprimet me të njëjtin emër të direktorësve, `list_file_li` kthen vetëm emrat e skedarëve të rregullt nën një direktorë.
