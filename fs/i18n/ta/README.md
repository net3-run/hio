[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

hio இன் இயக்கம் இல்லா கோப்பு முறை அடுக்கு.

ஒரு திறப்பு, இரட்டையான fixed-point transfers, மற்றும் ஒரு தொகுதி free operations மூலம், storage engine-இன் disk-க்குரிய அனைத்து தேவைகளையும் இது மூடிக்கொள்கிறது: OFFSET அடிப்படையிலான read/write, மூன்று நிலை persistence, space reservation, cache hints, directory creation, rename மற்றும் enumeration.

முழு interface-லும் எந்த OS conditional compilation-வும் இல்லை; ஒரே invocation memory simulation-யும், kqueue, io_uring, IOCP backends-யும் இரண்டையும் ஊன்றும்.

Open options-ஐ ஒரு particular driver-க்கு bind செய்து, நேரடியாக `File`-ஐ return செய்கிறது. `File` fixed-point lease trait-ஐ implement செய்கிறது; generic helpers-க்கு specific driver type-ஐ குறிப்பிட வேண்டாம்.

`DirectBufWriter` எந்த length-இலான சிறிய slices-ஐ முழு sector-ஆக combine செய்து, unbuffered-வாக open செய்த file-இல் write செய்கிறது. `FileBufReader` மற்றும் `FileBufWriter` ஒவ்வொரு முறையும் buffer pool-லிருந்து ஒரு block-மட்டுமே borrow செய்கின்றன; handle idle-ஆக இருக்கும்போது buffer-ஐ hold செய்யாது.

`send_file` file மற்றும் socket ஒரே driver-ல் இருந்தால் மட்டுமே kernel transfer-ஐ initiate செய்கிறது; `send_file_fallback` sendfile இல்லாத backends-க்கு pooled intermediary-ஐ வழங்குகிறது.

அனைத்து path parameters-மும் தனி lifecycle-உடையவை. Short-lived local path-ஐ எந்த operation-க்கும் நேரடியாக pass செய்யலாம்; driver borrow-ஐ extend செய்ய வேண்டாம்.

## முக்கிய அம்சங்கள்

- Driver-யே context: `OpenOpt::new(driver)` driver-ஐ store செய்து, `open` நேரடியாக `File`-ஐ return செய்கிறது; `File` `AsyncReadAtRent`, `AsyncWriteAtRent` மற்றும் `AsDriverFile`-ஐ implement செய்கிறது; OFFSET அடிப்படையிலான read cursor-ஐ advance செய்யாது, பல readers ஒரே handle-ஐ share செய்யலாம்.
- மூன்று நிலை sync: `sync_data` data-யை மட்டுமே flush செய்கிறது, `sync_barrier` metadata-உடன் disk-இல் write செய்கிறது, `sync_all` device write cache-க்கு அப்பால் செல்கிறது (macOS-இல் `F_FULLFSYNC`).
- Sector auto-stitching: `DirectBufWriter` உள் ஒரு sector-aligned buffer-ஐ hold செய்து, முழு sector write ஆகும்போது தடையாக flush செய்கிறது; `flush`-இல் `FlushMode` அடிப்படையில் கடைசி block-ஐ complete செய்கிறது—zero-padding அல்லது original sector-ஐ read-back செய்து அதன் trailing bytes-ஐ preserve செய்தல். Hot path-இல் heap allocation இல்லை.
- Pooled streaming I/O: `FileBufReader` மற்றும் `FileBufWriter` [BufPool](https://docs.rs/hio_buf)-லிருந்து தேவைப்படி blocks-ஐ borrow செய்து, drain ஆகும்போது immediately return செய்கின்றன; idle handles memory-ஐ use செய்யாது.
- Cross-dependency இல்லாத zero-copy: `send_file` `SendFileDriver`, `AsDriverFile`, `AsDriverSock`-களை மட்டுமே constrain செய்து, file மற்றும் socket ஒரே driver-லிருந்து வந்ததை முதலில் verify செய்து, பின் backend-க்கு `sendfile`, `SPLICE` அல்லது `TransmitFile`-ஐ trigger செய்ய தந்திடுகிறது; இதனால் இந்த package எந்த network protocol package-க்கும் depend செய்யாது.
- ஹேண்டிலுக்கான நேரியல் உரிமை: `close` ஹேண்டிலை உட்கொண்டு, டிரைவர் அதை ஒத்திசையாமல் மூடும் வரை காத்திருக்கிறது; அழிப்பானோ `file_drop` வழியாக அழைக்கும் நூலில் ஹேண்டிலை ஒத்திசைவாக விடுவிக்கிறது, எந்த ஒதுக்கீடும் இல்லை, எக்சிக்யூட்டரையும் சார்ந்திருக்கவில்லை.

## module அமைவு

- `src/error.rs`: `FsError` இன் `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` variants, `Result` alias மற்றும் `std::io::Error`-க்கு conversion.
- `src/opt.rs`: `OpenOpt` chain builder; read/write, create, exclusive create, truncate, append, direct write, no-cache மற்றும் permission bits-ஐ cover செய்கிறது.
- `src/file.rs`: `File` இன் open, fixed-point transfers, fill/read மற்றும் drain/write, sync, truncate, reserve, hint, metadata மற்றும் close.
- `src/op.rs`: முழு file read/write மற்றும் directory management free functions; driver மற்றும் path-ஐ receive செய்கின்றன.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` மற்றும் `FileBufWriter`.
- `src/send_file.rs`: `send_file` மற்றும் `send_file_fallback`.
- `examples/fs_direct.rs`: unbuffered-வாக odd-sized fragments-ஐ write செய்து, pooled reader மூலம் read-back செய்து verify செய்யும் complete demonstration.

## பயன்பாட்டு உதாரணம்

கீழ்க்கண்ட complete runnable example `examples/fs_direct.rs`-உடன் correspond செய்கிறது:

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

## interface

### open

`OpenOpt` இன் ஒவ்வொரு method-மும் builder-ஐ consume செய்து return செய்து, `open` builder-ஐ borrow செய்து open-ஐ complete செய்கிறது. `direct(true)` backend-இல் native unbuffered transfer-ஐ require செய்கிறது; device-க்கு satisfy-க்க முடியாதபோது open directly fail, அமைதியாக page cache-க்கு fall back ஆகாது; caller இன் fallback branch எப்போதும் reachable.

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

`raw_opt` underlying `hio_trait::OpenOpt`-ஐ extract செய்து, `driver` bound driver-ஐ extract செய்கிறது.

### fixed-point transfers மற்றும் storage governance

`File::read_at` மற்றும் `write_at` ஒவ்வொன்றும் ஒரு transfer-ஐ initiate செய்து, actual byte count மற்றும் buffer-ஐ return செய்கின்றன. `read_exact_at` மற்றும் `write_all_at` internal loop-இல், ஒவ்வொரு iteration-லும் unprocessed segment-ஐ அதே buffer-இன் view-ஆக pass செய்து, முழுவதும் byte copy செய்யாது.

`sync_data`, `sync_barrier`, `sync_all` ஆகியன தரவு நிலைப்புத்தன்மையின் மூன்று நிலைகளைக் குறிக்கின்றன; `set_len` கோப்பைத் துண்டிக்கிறது அல்லது விரிவுபடுத்துகிறது, `allocate` கோப்பை நீட்டாமல் இடத்தை முன்பதிவு செய்கிறது, `advise` அணுகல் முறை பற்றிய குறிப்பைத் தருகிறது, `stat` மேல்தரவைப் படிக்கிறது, `close` ஹேண்டிலை உட்கொண்டு அது விடுவிக்கப்படும் வரை காத்திருக்கிறது; அழிப்பானோ `file_drop` வழியாக அதை ஒத்திசைவாகத் திருப்பித் தருகிறது, இரு பாதைகளிலும் விவரிப்பான்கள் கசிவதில்லை.

`File::open` read-only-ஆக open, `File::create` write செய்து truncate, `File::from_raw` backend-இல் already opened handle-ஐ take over.

### sector writing

`DirectBufWriter::new` 4KB sector-ஐ use செய்து, `with_sector` 4KB-க்கு சமமான அல்லது பெரிய 2-இன் power-ஐ accept; invalid value `FsError::InvalidSectorSize`-ஐ return.

`write` எந்த length-இலான slice-ஐ accept; முழு sector write ஆகும்போது immediately flush. `flush` கடைசி block-ஐ complete; பிறகும் write-ஐ continue செய்யலாம். `close` complete, தேவைப்படி written length-க்கு truncate செய்து close. Write fail ஆகும்போது அந்த sector internal-இல் pending-ஆக இருக்கும்; அடுத்த `write` அல்லது `flush`-இல் முதலில் retry; caller-க்கு re-submit செய்ய வேண்டாம்.

`flush_mode` complete-ஐ செய்யும் முறை-ஐ select; `FlushMode::ZeroPad` zero-padding மட்டுமே, `FlushMode::ReadModifyWrite` original sector-ஐ read-back செய்து logical end-க்கு பிறகும் existing bytes-ஐ preserve. `sync_on_flush` ஒவ்வொரு flush-இலும் device write cache-க்கு reach. `exact_len` file length-ஐ logical written length-க்கு சமமாக்குகிறது; zero-padding-இல் மட்டுமே effective—read-modify-write sector end-ஐ preserve செய்யவே.

### pooled streaming I/O

`FileBufReader::new` 64KB block-ஐ use செய்து, `with_class` `SizeClass`-ஐ specify. `fill_buf` current window-ஐ borrow, `consume` prefix-ஐ return, `read` மற்றும் `read_exact` caller-இன் slice-இல் directly copy. Window empty ஆகும்போது buffer-ஐ immediately return; `release_idle` still unread window-ஐ buffer pool-க்கு return செய்து, file offset-ஐ unread bytes-க்கு rollback; அடுத்த read-இல் அவை மீண்டும் fetch.

`FileBufWriter::new` மற்றும் `with_class` usage ஒரே. `write_all` bytes-ஐ pool block-இல் store, block full ஆகும்போது commit; `flush` remaining bytes-ஐ commit செய்து buffer-ஐ return. Short read stopped offset-லிருந்து resume; `Interrupted` internal-இல் retry; buffer block-ஐ மீண்டும் borrow செய்யாது.

Unbuffered file-களுக்கு `DirectBufWriter`-ஐ use செய்யவும்: pooled writer `flush`-இல் ஒரு sector-க்கு குறைவான length-மட்டுமே commit செய்யலாம்.

### zero-copy file transfer

`send_file` `AsDriverFile` மற்றும் `AsDriverSock`-ஐ accept செய்து, இருவரும் ஒரே driver-லிருந்ததை verify செய்து, requested length-க்கு arrive அல்லது file end-ஐ hit ஆகும்வரை loop-இல் kernel transfers-ஐ initiate; actual transferred bytes-ஐ return.

`send_file_fallback` `AsyncWriteRent` மட்டும் உள்ள transfers-க்கு: 64KB-ஆக buffer pool-லிருந்து block-ஐ borrow, read செய்ததையே write, block ஒவ்வொரு commit-இன் பிறகும் return. ஒவ்வொரு read-இலும் writable range requested range-க்கு narrow; driver-க்கு range-க்கு அப்பால் read செய்யாது.

### free operations

`read` முழு file-ஐ read, `write` முழு file-ஐ overwrite, `metadata` path metadata-ஐ read, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` மற்றும் `read_dir` ஒரே name-இன் directory operations-க்கு correspond, `list_file_li` directory-இல் உள்ள regular files இன் names மட்டுமே return.
