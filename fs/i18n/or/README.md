[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

hio ର ଏସିଙ୍କ୍ରନସ୍ ଫାଇଲ୍ ସିଷ୍ଟମ୍ ସ୍ତର।

ଏହା ଗୋଟିଏ open, ଗୋଟିଏ ଯୋଡ଼଼ା ଫିକ୍ସଡ୍-ପଏଣ୍ଟ ଟ୍ରାନ୍ସଫର୍ ଏବଂ ଏକ ସେଟ୍ ଫ୍ରି ଅପରେସନ୍ ଦ୍ୱାରା ସ୍ଟୋରେଜ୍ ଇଞ୍ଜିନର ଡିସ୍କ ପ୍ରତି ସମସ୍ତ ଆବଶ୍ୟକତାକୁ ଆବରଣ କରେ: ଅଫ୍ସେଟ୍ ଅନୁସାରେ ପଢ଼ିବା/ଲେଖିବା, ତିନି ସ୍ତରୀୟ ପରସ୍ଥିତିକରଣ, ସ୍ପେସ୍ ରିଜର୍ଭେସନ୍, କେଶ୍ ଟିପ୍, ଡିରେକ୍ଟରୀ ସୃଷ୍ଟି, ନାମ ପରିବର୍ତ୍ତନ ଏବଂ ଲିଷ୍ଟିଂ।

ସମ୍ପୂର୍ଣ୍ଣ ଇଣ୍ଟରଫେସରେ କୌଣସି OS କଣ୍ଡିସନାଲ୍ କମ୍ପାଇଲେସନ୍ ନାହିଁ; ସେହି ଟିକେ କଲ୍ ମେମୋରି ସିମ୍ୟୁଲେସନ୍ ମଧ୍ୟ ଚାଳିତ କରିପାରେ, kqueue, io_uring ଏବଂ IOCP ବ୍ୟାକ୍ଏଣ୍ଡ୍ ମଧ୍ୟ।

ଅପନ୍ ଅପ୍ସନ୍ଗୁଡ଼ିକୁ ଏକ ଡ୍ରାଇଭରକୁ ବାଣ୍ଡ କରାଯାଏ, ଏବଂ ସିଧାସଳଖ `File` ପରିସରଣ କରେ। `File` ଫିକ୍ସଡ୍-ପଏଣ୍ଟ ରିଣ୍ଟାଲ୍ ଟ୍ରେଟ୍ ପାଳନ କରେ, ସାଧାରଣ ହେଲ୍ପରଗୁଡ଼ିକୁ ନିର୍ଦ୍ଦିଷ୍ଟ ଡ୍ରାଇଭର ପ୍ରକାର ଉଲ୍ଲେଖ କରିବାକୁ ହୁଏ ନାହିଁ।

`DirectBufWriter` ଯେକୌଣସି ଦୈର୍ଘ୍ୟର ଛୋଟ ଶ୍ରେଣୀକୁ ପୂର୍ଣ୍ଣ ସେକ୍ଟରରେ ଯୋଡ଼େ, ଏବଂ ଅଣ-ବୁଫରଡ୍ ଭାବରେ ଖୋଲିଥିବା ଫାଇଲ୍‌ରେ ଲେଖେ। `FileBufReader` ଏବଂ `FileBufWriter` ପ୍ରତ୍ୟେକ ଥରେ ବୁଫର ପୁଲରୁ ଗୋଟିଏ ବ୍ଲକ୍ ଋଣ କରେ, ହ୍ୟାଣ୍ଡିଲ୍ ବିରାମରେ ଗୋଟିଥିବା ବେଳେ ଆଉ ବୁଫର ଦଖଳ କରେ ନାହିଁ।

`send_file` କେବଳ ଫାଇଲ୍ ଏବଂ ସକେଟ୍ ଗୋଟିଏ ଡ୍ରାଇଭରର ଅଧୀନରେ ଥିଲେ କର୍ନଲ୍ ଟ୍ରାନ୍ସଫର୍ ଆରମ୍ଭ କରେ; `send_file_fallback` sendfile ନ ଥିବା ବ୍ୟାକ୍ଏଣ୍ଡ୍ ପାଇଁ ପୁଲଡ୍ ରିଲା ଅପ୍ରେଟର ପ୍ରଦାନ କରେ।

ସମସ୍ତ ପାଥ୍ ପାରାମିଟରର ନିଜସ୍ୱ ସ୍ୱାଧୀନ ଲାଇଫସିକେଲ୍ ଅଛି। ଛୋଟ ଲାଇଫସିକେଲ୍‌ର ଲୋକାଲ୍ ପାଥକୁ ସିଧାସଳଖ ଯେକୌଣସି ଅପରେସନ୍‌କୁ ଦିଆଯାଇପାରେ, ଡ୍ରାଇଭରର ବ୍ରୋ କାମକୁ ଦୀର୍ଘ କରିବାକୁ ପଡ଼େ ନାହିଁ।

## ମୁଖ୍ୟ ବୈଶିଷ୍ଟ୍ୟ

- ଡ୍ରାଇଭର ହିଁ କଣ୍ଟେକ୍ସଟ୍: `OpenOpt::new(driver)` ଡ୍ରାଇଭରକୁ ସମ୍ଭାଳେ, `open` ସିଧାସଳଖ `File` ପରିସରଣ କରେ; `File` ଏକତ୍ର `AsyncReadAtRent`, `AsyncWriteAtRent` ଏବଂ `AsDriverFile` ପାଳନ କରେ, ଅଫ୍ସେଟ୍ ଅନୁସାରେ ପଢ଼ିବାରେ କୁର୍ସର ଆଗକୁ ବଢ଼େ ନାହିଁ, ଏକାଧିକ ପାଠକେତା ଏକା ହ୍ୟାଣ୍ଡିଲ୍ ଭାଗିଦାର୍ କରିପାରେନ୍ତି।
- ତିନି ସ୍ତରୀୟ ସିଙ୍କ: `sync_data` କେବଳ ଡାଟା ଫ୍ଲାସ୍ କରେ, `sync_barrier` ମେଟାଡାଟା ସହିତ ଡିସ୍କରେ ଲେଖେ, `sync_all` ଡିଭାଇସ୍ ଲେଖ ବୁଫର ପର୍ଯ୍ୟନ୍ତ ଯାଏ (macOS ରେ ଏହା ହେଉଛି `F_FULLFSYNC`)।
- ସେକ୍ଟର୍ ଅଟୋମେଟିକ୍ ଷ୍ଟିଚିଂ: `DirectBufWriter` ଭିତରେ ଗୋଟିଏ ସେକ୍ଟର୍-ଆଲାଇନ୍ଡ ବୁଫର ସମ୍ଭାଳେ, ପୂର୍ଣ୍ଣ ସେକ୍ଟର୍ ଲେଖା ହୁଏବେଳେ ତୁରନ୍ତ ଡିସ୍କକୁ ଯାଏ, `flush` ସମୟରେ `FlushMode` ଅନୁସାରେ ଶେଷ ବ୍ଲକ୍ ପୂରଣ କରେ—ଜିରୋ ପାଡ଼ିଂ୍, କିମ୍ବା ମୂଳ ସେକ୍ଟରକୁ ପାଢ଼ି ପଛ ଭାଗର ବାଇଟ୍ ରଖି ରଖେ। ହୋଟ୍ ପାଥରେ କୌଣସି ହିପ୍ ଅଲୋକେସନ୍ ନାହିଁ।
- ପୁଲଡ୍ ସ୍ଟ୍ରିମିଂ I/O: `FileBufReader` ଏବଂ `FileBufWriter` [BufPool](https://docs.rs/hio_buf) ରୁ ଆବଶ୍ୟକତା ଅନୁସାରେ ବ୍ଲକ୍ ଋଣ କରେ, ଖାଲି ହେଲେ ତୁରନ୍ତ ଫେରାଏ, ଟୁଟୁକୁ ଚାଲିଥିବା ହ୍ୟାଣ୍ଡିଲ୍ ମେମୋରି ଦଖଳ କରେ ନାହିଁ।
- କ୍ରସ୍-ଡିପେଣ୍ଡେନ୍ସି ମୁକ୍ତ ଜିରୋ-କପି: `send_file` କେବଳ `SendFileDriver`, `AsDriverFile` ଏବଂ `AsDriverSock` ପାଇଁ ସୀମିତ, ପ୍ରଥମେ ଚେକ୍ କରେ ଫାଇଲ୍ ଏବଂ ସକେଟ୍ ଗୋଟିଏ ଡ୍ରାଇଭରରୁ ଆସିଛି କି ନାହିଁ, ତା'ପରେ ବ୍ୟାକ୍ଏଣ୍ଡକୁ ଦେଇ `sendfile`, `SPLICE` କିମ୍ବା `TransmitFile` ଚାଳିତ କରେ; ଏହି ପ୍ୟାକେଜ୍ ତେଣୁ କୌଣସି ନେଟୱର୍କ ପ୍ରୋଟୋକଲ୍ ପ୍ୟାକେଜ୍‌ର ଉପରେ ନିର୍ଭର କରେ ନାହିଁ।
- ହ୍ୟାଣ୍ଡଲ ରେଖୀୟ ମାଲିକାନା: `close` ହ୍ୟାଣ୍ଡଲକୁ ଖପଡ଼ିଦିଏ ଏବଂ ଡ୍ରାଇଭରର ଅସଂକ୍ରାନ୍ତିକ ବନ୍ଦ ହେବାର ଅପେକ୍ଷା କରେ; ବିଘଟନ `file_drop` ମାଧ୍ୟମରେ କଲିଂ ଥ୍ରେଡ଼ରେ ସଂକ୍ରାନ୍ତିକ ଭାବେ ହ୍ୟାଣ୍ଡଲ ମୁକ୍ତ କରେ, ଶୂନ୍ୟ ଆଲୋକେସନ, ଏବଂ କାର୍ଯ୍ୟକାରୀ ଉପରେ ନିର୍ଭର କରେ ନାହିଁ।

## ମଡ୍ୟୁଲ୍ ଗଞ୍ଚନା

- `src/error.rs`: `FsError` ର `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` ବ୍ରାଞ୍ଚଗୁଡ଼ିକ, `Result` ଆଲିଆସ୍ ଏବଂ `std::io::Error` କୁ ପରିଣତ କରିବା।
- `src/opt.rs`: `OpenOpt` ଚେଇନ୍ଡ୍ ବୁଇଲ୍ଡର, ପଢ଼ିବା/ଲେଖିବା, ସୃଷ୍ଟି, ଏକାକୀ ସୃଷ୍ଟି, ଟ୍ରଙ୍କେଟ୍, ଅପ୍ଲାଇ, ଡାଇରେକ୍ଟ ଲେଖ, କେଶ୍-ମୁକ୍ତ ଏବଂ ପରମିଶନ୍ ବିଟ୍ ଶେଷ କରି।
- `src/file.rs`: `File` ର ଅପନ୍, ଫିକ୍ସଡ୍-ପଏଣ୍ଟ ଟ୍ରାନ୍ସଫର୍, ଫିଲ୍ ରିଡ୍ ଏବଂ ଡ୍ରେଇନ୍ ଲେ, ସିଙ୍କ, ଟ୍ରଙ୍କେଟ୍, ରିଜର୍ଭେସନ୍, ଟିପ୍, ମେଟାଡାଟା ଏବଂ କ୍ଲୋଜ୍।
- `src/op.rs`: ପୂର୍ଣ୍ଣ ଫାଇଲ୍ ପଢ଼ିବା/ଲେଖିବା ଏବଂ ଡିରେକ୍ଟରୀ ପରିଚାଳନା ପାଇଁ ଫ୍ରି ଫଙ୍କ୍ସନ୍, ଡ୍ରାଇଭର ଏବଂ ପାଥ୍ ଗ୍ରହଣ କରେ।
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` ଏବଂ `FileBufWriter`।
- `src/send_file.rs`: `send_file` ଏବଂ `send_file_fallback`।
- `examples/fs_direct.rs`: ଅଣ-ବୁଫରଡ୍ ଲେଖରେ ଅଜ୍ଞାନ୍ନ ଡେବିଏସ ଟୁକ୍ଡା, ତା'ପରେ ପୁଲଡ୍ ରିଡର ଦ୍ୱାରା ପାଢ଼ି ପ୍ରମାଣିତ କରିବା ପାଇଁ ସମ୍ପୂର୍ଣ୍ଣ ଡେମୋ।

## ବ୍ୟବହାର ଉଦାହରଣ

ନିମ୍ନରେ ଦିଆଯାଇଥିବା ସମ୍ପୂର୍ଣ୍ଣ ଚାଳନାଯୋଗ୍ୟ ଉଦାହରଣଟି `examples/fs_direct.rs` ସହ ମେଳ ଖାଏ:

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

## ଇଣ୍ଟରଫେସ

### ଅପନ୍

`OpenOpt` ର ପ୍ରତ୍ୟେକ ମେଥୋଡ୍ ବୁଇଲ୍ଡରକୁ ଖପପା କରେ ଏବଂ ପରିସରଣ କରେ, `open` ବୁଇଲ୍ଡରକୁ ବ୍ରୋ କରି ଅପନ୍ ସମ୍ପୂର୍ଣ୍ଣ କରେ। `direct(true)` ବ୍ୟାକ୍ଏଣ୍ଡକୁ ମୂଳ ବୁଫର-ମୁକ୍ତ ଟ୍ରାନ୍ସଫର୍ ଚାଳିତ କରିବାକୁ କହେ; ଡିଭାଇସ୍ ପାଳନ ନକରିଲେ ଅପନ୍ ସିଧାସଳଖ ବିଫଳ ହୁଏ, ଶାନ୍ତରେ ପେଜ୍ କେଶକୁ ଫିରି ନାହିଁ, ତେଣୁ କଲରର ଡିଗ୍ରେଡେସନ୍ ବ୍ରାଞ୍ଚ ସବସ଼ମ୍ୟା ପହଞ୍ଚିପାରେ।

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

`raw_opt` ତଳରୁ `hio_trait::OpenOpt` ବାହାର କରେ, `driver` ବାଣ୍ଡ୍ ଡ୍ରାଇଭର ବାହାର କରେ।

### ଫିକ୍ସଡ୍-ପଏଣ୍ଟ ଟ୍ରାନ୍ସଫର୍ ଏବଂ ସ୍ଟୋରେଜ୍ ଗଭର୍ନେନ୍ସ

`File::read_at` ଏବଂ `write_at` ପ୍ରତ୍ୟେକ ଗୋଟିଏ ଟ୍ରାନ୍ସଫର୍ ଆରମ୍ଭ କରେ, ପ୍ରକୃତ ବାଇଟ୍ ସଂଖ୍ୟା ଏବଂ ବୁଫର ପରିସରଣ କରେ। `read_exact_at` ଏବଂ `write_all_at` ଭିତରେ ଲୁପ୍ କରେ, ପ୍ରତ୍ୟେକ ଥରେ କେବଳ ଏପର୍ସେସଡ୍ ଅଂଶକୁ ସେହି ବୁଫରର ଭ୍ୟୁ ଦିଏ, ପୂର୍ଣ୍ଣ ଗତିରେ ବାଇଟ୍ କପି ହୁଏ ନାହିଁ।

`sync_data`, `sync_barrier`, `sync_all` ତିନି ସ୍ତରର ଅବିଚଳନ ସହିତ ସମ୍ପର୍କିତ; `set_len` ଛନ୍ଦାଦ କରେ କିମ୍ବା ପ୍ରସାରିତ କରେ, `allocate` ସ୍ଥାନ ଅବକାଳିତ କରେ କିନ୍ତୁ ଫାଇଲର ଦୈର୍ଘ୍ୟ ବୃଦ୍ଧି ନ କରେ, `advise` ପ୍ରବେଶ ମୋଡ୍ ସୂଚନା ଦେଏ, `stat` ମେଟାଡାଟା ପଢ଼େ, `close` ହ୍ୟାଣ୍ଡଲକୁ ଖପଡ଼ିଦିଏ ଏବଂ ମୁକ୍ତି ହେବାର ଅପେକ୍ଷା କରେ; ବିଘଟନ `file_drop` ମାଧ୍ୟମରେ ସଂକ୍ରାନ୍ତିକ ଭାବେ ପରିତ୍ୟାଗ କରେ, ଦୁଇଟି ରେଳ ଦୋହି ଦେସକ୍ରିପ୍ଟର ଲିକ୍ କରେ ନାହିଁ।

`File::open` ରିଡ୍-ଓନଲି ଭାବରେ ଖୋଲେ, `File::create` ଲେଖେ ଏବଂ ଟ୍ରଙ୍କେଟ୍ କରେ, `File::from_raw` ବ୍ୟାକ୍ଏଣ୍ଡ ଦ୍ୱାରା ପୂର୍ବରୁ ଖୋଲିଥିବା ହ୍ୟାଣ୍ଡିଲ୍ ସମ୍ଭାଳେ।

### ସେକ୍ଟର୍ ଲେଖିବା

`DirectBufWriter::new` 4KB ସେକ୍ଟର୍ ବ୍ୟବହାର କରେ, `with_sector` 4KB କିମ୍ବା ତା'ଠାରୁ ବଡ଼ ଯେକୌଣସି 2 ର ଘାତ ଗ୍ରହଣ କରେ, ଅବୂଲ୍ଯ ମାନ `FsError::InvalidSectorSize` ପରିସରଣ କରେ।

`write` ଯେକୌଣସି ଦୈର୍ଘ୍ୟର ଶ୍ରେଣୀ ଗ୍ରହଣ କରେ, ପୂର୍ଣ୍ଣ ସେକ୍ଟର୍ ଲେଖା ହୁଏବେଳେ ତୁରନ୍ତ ଡିସ୍କକୁ ଯାଏ; `flush` ଶେଷ ବ୍ଲକ୍ ପୂରଣ କରେ, ତା'ପରେ ଆହୁରି ଲେଖିବାର ଅବସର ରହେ; `close` ପୂରଣ କରେ, ଆବଶ୍ୟକତା ଅନୁସାରେ ଲିଖିତ ଦୈର୍ଘ୍ୟରେ ଟ୍ରଙ୍କେଟ୍ କରେ ଏବଂ ବନ୍ଦ କରେ। ଲେଖିବା ବିଫଳ ହେଲେ ସେହି ସେକ୍ଟର ଭିତରେ ଆଧାରିକ ଭାବରେ ରହେ, ପରବର୍ତ୍ତୀ `write` କିମ୍ବା `flush` ପ୍ରଥମେ ପୁନଃପ୍ରୟାସ କରେ, କଲରକୁ ପୁଣି ଥରେ ଡିଏବିଏ କରାଯିବାକୁ ହୁଏ ନାହିଁ।

`flush_mode` ପୂରଣ ପଦ୍ଧତି ବଛେ: `FlushMode::ZeroPad` କେବଳ ଜିରୋ ପାଡ଼ିଂ୍ କରେ, `FlushMode::ReadModifyWrite` ପ୍ରଥମେ ମୂଳ ସେକ୍ଟରକୁ ପାଢ଼ି ଆଣେ, ଲଓଜିକାଲ୍ ମୁନ୍ତା ପରେ ଥିବା ସଂରକ୍ଷିତ ବାଇଟ୍ ରଖେ। `sync_on_flush` ପ୍ରତ୍ୟେକ ଡିସ୍କ-ଲେକୁ ଡିଭାଇସ୍ ଲେ ବୁଫର ପର୍ଯ୍ୟନ୍ତ ନେଇଯାଏ। `exact_len` ଫାଇଲ୍ ଦୈର୍ଘ୍ୟକୁ ଲଓଜିକାଲ୍ ଲେଖ ଦୈର୍ଘ୍ୟ ସହ ସମାନ କରେ, କେବଳ ଜିରୋ ପାଡ଼ିଂ୍ ରେ ପ୍ରଭାବୀ—ପଢ଼-ପରିବର୍ତ୍ତନ-ଲେଖର ମୂଳ ଉଦ୍ଦେଶ୍ୟ ହିଁ ସେକ୍ଟର ପଛ ଭାଗ ରଖିବା।

### ପୁଲଡ୍ ସ୍ଟ୍ରିମିଂ ପଢ଼ିବା/ଲେଖିବା

`FileBufReader::new` 64KB ବ୍ଲକ୍ ବ୍ୟବହାର କରେ, `with_class` `SizeClass` ନିର୍ଦ୍ଦିଷ୍ଟ କରେ। `fill_buf` ବର୍ତ୍ତମାନର ୱିଣ୍ଡୋ ବାହାର କରେ, `consume` ପୂର୍ବଭାଗକୁ ଫେରାଏ, `read` ଏବଂ `read_exact` ସିଧାସଳଖ କଲରର ଶ୍ରେଣୀରେ କପି କରେ। ୱିଣ୍ଡୋ ଖାଲି ହେଲେ ତୁରନ୍ତ ବୁଫର ଫେରାଏ; `release_idle` ଅସମ୍ପୂର୍ଣ୍ଣ ପାଢ଼ିଥିବା ୱିଣ୍ଡୋକୁ ମଧ୍ୟ ବୁଫର ପୁଲକୁ ଫେରାଏ, ଏବଂ ଫାଇଲ୍ ଅଫ୍ସେଟ୍‌କୁ ଅପାଢ଼ା ବାଇଟ୍ ପର୍ଯ୍ୟନ୍ତ ଫିରି ଦିଏ, ପରବର୍ତ୍ତୀ ପଢ଼ିବାରେ ସେଗୁଡ଼ିକୁ ପୁଣି ମିଳିବ।

`FileBufWriter::new` ଏବଂ `with_class` ବ୍ୟବହାର ସମାନ। `write_all` ବାଇଟ୍‌ଗୁଡ଼ିକୁ ପୁଲ ବ୍ଲକ୍‌ରେ ଅସ୍ଥାୟୀ ଭାବରେ ରଖେ, ପୂର୍ଣ୍ଣ ହୁଏବେଳେ ତୁରନ୍ତ ସବ୍ମିଟ୍ କରେ; `flush` ବାକି ବାଇଟ୍ ସବ୍ମିଟ୍ କରେ ଏବଂ ବୁଫର ଫେରାଏ। ଶୋର୍ଟ ରିଡ୍ ବନ୍ଦ ହୋଇଥିବା ଅଫ୍ସେଟ୍ ରୁ ଆଗକୁ ପାଢ଼େ, `Interrupted` ଭିତରେ ପୁନଃପ୍ରୟାସ କରେ, ବୁଫର ବ୍ଲକ୍ ପୁଣି ଋଣ ନୁହେଁ।

ଅଣ-ବୁଫରଡ୍ ଫାଇଲ୍ ପାଇଁ `DirectBufWriter` ବ୍ୟବହାର କରନ୍ତୁ: ପୁଲଡ୍ ଲେଖକ `flush` ସମୟରେ ଗୋଟିଏ ସେକ୍ଟର୍‌ଠାରୁ କମ୍ ଦୈର୍ଘ୍ୟ ସବ୍ମିଟ୍ କରିପାରେ।

### ଜିରୋ-କପି ଫାଇଲ୍ ପରିବହନ

`send_file` `AsDriverFile` ଏବଂ `AsDriverSock` ଗ୍ରହଣ କରେ, ଉଭୟ ଗୋଟିଏ ଡ୍ରାଇଭରର ଅଧୀନରେ ଥିବା ସତ୍ୟାପିତ ହେଲେ କର୍ନଲ୍ ଟ୍ରାନ୍ସଫର୍ ଲୁପ୍ରେ ଆରମ୍ଭ କରେ, ଆବଶ୍ୟକ ଦୈର୍ଘ୍ୟ ପର୍ଯ୍ୟନ୍ତ କିମ୍ବା ଫାଇଲ୍ ମୁନ୍ତା ପର୍ଯ୍ୟନ୍ତ, ପ୍ରକୃତ ଟ୍ରାନ୍ସଫର୍ ବାଇଟ୍ ସଂଖ୍ୟା ପରିସରଣ କରେ।

`send_file_fallback` କେବଳ `AsyncWriteRent` ଥିବା ଟ୍ରାନ୍ସଫରକୁ ଟାର୍ଗେଟ୍ କରେ: 64KB ଅନୁସାରେ ବୁଫର ପୁଲରୁ ବ୍ଲକ୍ ଋଣ କରେ, ପାଢ଼ି ତୁରନ୍ତ ଲେଖେ, ବ୍ଲକ୍ ପ୍ରତ୍ୟେକ ସବ୍ମିଶନ୍ ପରେ ଫେରାଏ। ପ୍ରତ୍ୟେକ ପାଢ଼ିବାରେ ଲେଖିବା ପରିସର ଆବଶ୍ୟକ ଅନ୍ତରାଳକୁ ସଂକୁଚିତ ହୁଏ, ଡ୍ରାଇଭର ଅନ୍ତରାଳର ବାହାରେ ପାଢ଼େ ନାହିଁ।

### ଫ୍ରି ଅପରେସନ୍

`read` ପୂର୍ଣ୍ଣ ଫାଇଲ୍ ପାଢ଼େ, `write` ପୂର୍ଣ୍ଣ ଫାଇଲ୍ ଅଭିଡ୍ କରେ, `metadata` ପାଥ୍ ମେଟାଡାଟା ପାଢ଼େ, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` ଏବଂ `read_dir` ସମାନ ନାମର ଡିରେକ୍ଟରୀ ଅପରେସନ୍ ସହ ମେଳ ଖାଏ, `list_file_li` କେବଳ ଡିରେକ୍ଟରୀ ତଳେ ସାଧାରଣ ଫାଇଲ୍ ନାମଗୁଡ଼ିକୁ ପରିସରଣ କରେ।
