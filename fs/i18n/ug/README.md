[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

hio نىڭ ئاسىمخروم ھۆججەت سىستېمىسى قاتلىمى.

ئۇ بىر قېتىم ئېچىش، بىر جۈپ مۇقىم نۇقتىدا يۆتكىلىش ۋە بىر تۈركۈم ئەركىن ئوپېراتسىيە ئارقىلىق، ساخلاش مۇدىرىگىنىڭ دىسكىغا بولغان بارلىق تەلەپلىرىنى قاپلايدۇ: offset بويىچە ئوقۇش/يېزىش، ئۈچ دەرىجىلىك تۇراقلىق يۈكلەش، بوشلۇق رېزېرۋلاش، كېشى ئېلانى، دىرېكتورىيە قۇرۇش، ئىسمىنى ئۆزگەرتىش ۋە تىزىملىق.

بۇ ئۇچۇرلىنىشنىڭ پۈتۈن قۇرۇلمىسىدا ھېچقانداق OS شەرتلىك تىزىغى يوق؛ ئوخشاش بىر قېتىملىق چاقىرۇش ھەم memory سىمۇلياتسىيەسىنى، ھەم kqueue، io_uring ۋە IOCP تەپلەكلىرىنى قوزغىتالايدۇ.

ئېچىش تاللاشلىرى بىر دراۋېرغا باغلانغان ۋە بىۋاسىتە `File` قايتۇرىدۇ. `File` مۇقىم نۇقتىدا ئىجارە trait نى ئىجرا قىلغان؛ ئومۇمىي ياردەمچىلەر بىۋاسىتە بىر تەپلەك تىپىنى ئاتلىمايلا بولىدۇ.

`DirectBufWriter` ئىختىيارىي ئۇزۇنلۇقتىكى كىچىك slice لارنى پۈتۈن سېكتورغا بىرىملىدۇ، يېزىش بۇففېرسىز ئېچىلغان ھۆججەتكە يېتەكلەنىدۇ. `FileBufReader` بىلەن `FileBufWriter` ھەر قېتىم پەقەت بۇففېر بۇرمىسىدىن بىر بۆلەك ئىجارىلىدۇ؛ ھەندىكە توختىتىلغاندا كېشىنى بىۋاسىتە باسمايدۇ.

`send_file` پەقەت ھۆججەت بىلەن socket بىر دراۋېردا بولغاندا ئىچكى يادرو يۆتكىلىشىنى قوزغىتىدۇ؛ `send_file_fallback` sendfile يوق تەپلەكلەر ئۈچۈن بۇففېرلىق ئوتتۇرىمچىلىق بېرىدۇ.

بارلىق يول (path) پېرىمېترلىرىنىڭ ھەر بىرىنىڭ ئۆزىگە ئىگە ھاياتلىق ۋاقتى بار. قىسقا ھاياتلىق ۋاقىتلىق ئورۇنلىق يولنى ھەر قانداق ئوپېراتسىيىگە بىۋاسىتە بېرىشكە بولىدۇ، دراۋېر ئىجارىسىنى ئۇزارتىش شەرت ئەمەس.

## ئاساسىي ئالاھىدىلىكلەر

- دراۋېر = context: `OpenOpt::new(driver)` دراۋېرنى ەسلىتىدۇ، `open` بىۋاسىتە `File` قايتۇرىدۇ؛ `File` بىرلا ۋاقىتتا `AsyncReadAtRent`، `AsyncWriteAtRent` ۋە `AsDriverFile` نى ئىجرا قىلىدۇ، offset بويىچە ئوقۇش كۇرسۇرنى ئىلگىرى سۈرمىدۇ، بىر نەچچە ئوقۇغۇچى بىر ئوخشاش ھەندىكە بىلەن ئورتاقلىشالايدۇ.
- ئۈچ دەرىجىلىك سىنخرونلاشتۇرۇش: `sync_data` پەقەت سانلارنى (data) بېسىپ چىقىرىدۇ، `sync_barrier` مېتادېتا بىلەن بىرگە دىسكىغا يۈكلەيدۇ، `sync_all` قۇرۇلما يېزىش كېشىگىچە يېتىدۇ (macOS دا `F_FULLFSYNC`).
- سېكتور ئاپتوماتىك بىرىلگۈسى: `DirectBufWriter` ئىچىدە بىر سېكتور تەڭشىك بۇففېر بار، پۈتۈن سېكتور تولغىنى ئازار دىسكىغا يۈكلەيدۇ؛ `flush` ۋاقتىدا `FlushMode` بويىچە ئاخىرغى بۆلەكنى تولۇقلايدۇ——نول بىلەن تولۇلاش، ياكى ئەسلى سېكتورنى قايتا ئوقۇپ ئۇنىڭ ئاخرىدىكى بىتلارنى ساقلاش. قىزغۇن يولدا heap بۆلۈملىشى يوق.
- بۇففېرلىق ئاقىملىق ئوقۇش/يېزىش: `FileBufReader` بىلەن `FileBufWriter` [BufPool](https://docs.rs/hio_buf) دىن تەلەپ بويىچە بۆلەك ئىجارىلىدۇ، تۈگىگەندە قايتۇرىدۇ، پۇتۇن ھەندىكە يادرو ئىشغىللانمايدۇ.
- ھېچقانداق كرىسس چىڭكەشكە ئىگە بولمىغان كۆچۈرمەس: `send_file` پەقەت `SendFileDriver`، `AsDriverFile` ۋە `AsDriverSock` نى تەلەپ قىلىدۇ، ھۆججەت بىلەن socket نىڭ بىر دراۋېردا كېلىپ چىققانلىقىنى دەلىللەپ، ئانان تەپلەككە `sendfile`، `SPLICE` ياكى `TransmitFile` قوزغىتىشقا بېرىدۇ؛ شۇڭا بۇ پاكە ھېچقانداق تور پروتوكول پاكىسىغا باغلىنىمايدۇ.
- تۇتقۇچنىڭ سىزىقلىق ئىگىدارلىقى: `close` تۇتقۇچنى ئىستېمال قىلىدۇ ھەمدە قوزغاتقۇچنىڭ ئاسىنكرون ھالدا يېپىشىنى كۈتىدۇ؛ دېسترۇكتور بولسا `file_drop` ئارقىلىق چاقىرىش جەريانىدا تۇتقۇچنى ماس قەدەمدە قويۇپ بېرىدۇ، ھېچقانداق تەقسىملەش قىلمايدۇ، ئىجرا قىلغۇچقىمۇ بېقىنمايدۇ。

## مودۇل قۇرۇلمىسى

- `src/error.rs`: `FsError` نىڭ `Io`، `Closed`، `InvalidSectorSize`، `DriverMismatch` تارماقلىرى، `Result` ئالماشتۇرغۇچىسى ۋە `std::io::Error` غا ئايلاندۇرۇش.
- `src/opt.rs`: `OpenOpt` زەنجىرىلىك قۇرغۇچى، ئوقۇش/يېزىش، قۇرۇش، ئېكسكلۇزىپ قۇرۇش، كېسىش، قوشۇش، بىۋاسىتە يېزىش، كېشىسىز ۋە ھوقۇق بىتلىرى قاپلانغان.
- `src/file.rs`: `File` نىڭ ئېچىش، مۇقىم نۇقتىدا يۆتكىلىش، تولۇقلاش ئوقۇش ۋە تۈگىتىش يېزىش، سىنخرونلاشتۇرۇش، كېسىش، رېزېرۋلاش، ئېلانى، مېتادېتا ۋە تاقاش.
- `src/op.rs`: پۈتۈن ھۆججەت ئوقۇش/يېزىش ۋە دىرېكتورىيە باشقۇرۇش ئەركىن فۇنكسىيەلىرى، دراۋېر ۋە يول قوبۇل قىلىدۇ.
- `src/buf_io.rs`: `DirectBufWriter`، `FlushMode`، `FileBufReader` ۋە `FileBufWriter`.
- `src/send_file.rs`: `send_file` ۋە `send_file_fallback`.
- `examples/fs_direct.rs`: بۇففېرسىز يېزىش تاقاسان پىسلىقنى، ئانان بۇففېرلىق ئوقۇغۇچى ئارقىلىق قايتا ئوقۇپ دەلىللەشنىڭ تولۇق كۆرسىتىشى.

## ئىشلىتىش مىساللىرى

تۆۋەندىكى تولۇق ئىجرا قىلىدىغان مىسال `examples/fs_direct.rs` كە ماس:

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

## ئۇچۇرلىنىش

### ئېچىش

`OpenOpt` نىڭ ھەر بىر ئۇسۇلى قۇرغۇچىنى سەرپ قىلىپ قايتۇرىدۇ، `open` قۇرغۇچىدىن ئېچىشنى تاماملايدۇ. `direct(true)` تەپلەكنىڭ بىۋاسىتە بۇففېرسىز يۆتكىلىشنى ئېچىشنى تەلەپ قىلىدۇ؛ قۇرۇلما قانالغىلىالمىسا ئېچىش بىۋاسىتە مەغلۇپ بولىدۇ، سۈكۈتتەن page cache غا قايتمايدۇ، چاقىرغۇچىنىڭ بوسۇغۇش تارماقلىرى ھەمىشە يېتىلگەندە بولىدۇ.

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

`raw_opt` ئاستىدىكى `hio_trait::OpenOpt` نى ئالىدۇ، `driver` باغلانغان دراۋېرنى ئالىدۇ.

### مۇقىم نۇقتىدا يۆتكىلىش ۋە ساخلاش باشقۇرۇش

`File::read_at` بىلەن `write_at` ھەر بىرى بىر قېتىم يۆتكىلىشنى قوزغىتىدۇ، ئەمەلىي بىت سانى ۋە بۇففېر قايتۇرىدۇ. `read_exact_at` بىلەن `write_all_at` ئىچكى داۋامسىزدا، ھەر قېتىم پەقەت تۈگىتىلمىگەن بۆلەكنى ئوخشاش بۇففېرنىڭ كۆرسىتىشلىكى بېرىدۇ، پۈتۈن جەرياندا بىتنى كۆچۈرمەيدۇ.

`sync_data`، `sync_barrier`، `sync_all` مەڭگۈلۈك ساقلاشنىڭ ئۈچ دەرىجىسىگە ماس كېلىدۇ؛ `set_len` ھۆججەتنى قىسقارتىدۇ ياكى ئۇزارتىدۇ، `allocate` ھۆججەتنى ئۇزارتماي بوشلۇقنى ئالدىن ساقلايدۇ، `advise` زىيارەت ئەندىزىسى توغرىسىدا ئەسكەرتىش بېرىدۇ، `stat` مېتا ئۇچۇرىنى ئوقۇيدۇ، `close` تۇتقۇچنى ئىستېمال قىلىدۇ ھەمدە قويۇپ بېرىلىشىنى كۈتىدۇ؛ دېسترۇكتور بولسا `file_drop` ئارقىلىق تۇتقۇچنى ماس قەدەمدە قايتۇرىدۇ، ئىككى يولنىڭ ھېچقايسىسىدا تەسۋىرلىگۈچ ئېقىپ كەتمەيدۇ。

`File::open` پەقەت ئوقۇش ھالىتىدە ئېچىدۇ، `File::create` يېزىپ كېسىدۇ، `File::from_raw` تەپلەك تەرىپىدىن ئېچىلغان ھەندىكەنى قاپلايدۇ.

### سېكتور يېزىش

`DirectBufWriter::new` 4KB سېكتور ئىشلىتىدۇ، `with_sector` 4KB دىن كىچىك ئەمەس 2 نىڭ قۋۋۋېتىنى قوبۇل قىلىدۇ، سەلەھىسىز قىممەت `FsError::InvalidSectorSize` قايتۇرىدۇ.

`write` ئىختىيارىي ئۇزۇنلۇقتىكى slice قوبۇل قىلىدۇ، پۈتۈن سېكتور تولغىنى ئازار دىسكىغا يۈكلەيدۇ؛ `flush` ئاخىرغى بۆلەكنى تولۇقلايدۇ، ئاندىن داۋامەن يېزىشقا بولىدۇ؛ `close` تولۇقلايدۇ، كېرەك بولسا يېزىلغان ئۇزۇنلۇققا كېسىدۇ ۋە تاقايدۇ. يېزىش مەغلۇپ بولغاندا ئۇ سېكتور ئاسلەك ئىچىدە قالامدۇ، كېلەرسى `write` ياكى `flush` ئالدى بىلەن قايتا سىنايدۇ، چاقىرغۇچى قايتا يوللىشى شەرت ئەمەس.

`flush_mode` تولۇقلاش ئۇسۇلىنى تاللايدۇ: `FlushMode::ZeroPad` پەقەت نول بىلەن تولۇلايدۇ، `FlushMode::ReadModifyWrite` ئالدى بىلەن ئەسلى سېكتورنى قايتا ئوقۇپ، لوگىكىلىق ئاخرىدىن كېيىنكى مەۋجۇت بىتلارنى ساقلايدۇ. `sync_on_flush` ھەر قېتىم دىسكىغا يۈكلەش قۇرۇلما يېزىش كېشىگىچە بولىدۇ. `exact_len` ھۆججەت ئۇزۇنلۇقى لوگىكىلىق يېزىلغان ئۇزۇنلۇققا تەڭ بولىدۇ، پەقەت نول تولۇلاشتا ئۈنۈملۈك——ئوقۇش-ئۆزگەرتىش-يېزىش دەل سېكتور ئاخرىنى ساقلاش ئۈچۈن.

### بۇففېرلىق ئاقىملىق ئوقۇش/يېزىش

`FileBufReader::new` 64KB بۆلەك ئىشلىتىدۇ، `with_class` `SizeClass` نى بېكىتىدۇ. `fill_buf` ھازىرقى كۆزىتىش دۆۋرىنى بىرىدۇ، `consume` ئالدىنى قايتۇرىدۇ، `read` بىلەن `read_exact` بىۋاسىتە چاقىرغۇچىنىڭ slice غا كۆچۈرىدۇ. كۆزىتىش دۆۋرى بوشاغان ئازار بۇففېر قايتۇرىدۇ؛ `release_idle` ئوقۇلمىغان كۆزىتىش دۆۋرىنىمۇ بۇففېر بۇرمىسىغا قايتۇرىدۇ، ھۆججەت offset نى ئوقۇلمىغان بىتلارغا قايتۇرىدۇ، كېلەرسى ئوقۇش قايتا ئالالايدۇ.

`FileBufWriter::new` بىلەن `with_class` ئىشلىتىش ئۇسۇلى ئوخشاش. `write_all` بىتلارنى بۇففېر بۆلىكىگە ئاسلىملىدۇ، تولغىنى ئازار يوللىيدۇ؛ `flush` قالغان بىتلارنى يوللاپ بۇففېر قايتۇرىدۇ. قىسقا ئوقۇش توختىغان offset تىن داۋامىنى ئوقۇيدۇ، `Interrupted` ئىچكى سىنايدۇ، بۇففېر بۆلىكى قايتا ئىجارىلىنمايدۇ.

بۇففېرسىز ھۆججەتلەرگە `DirectBufWriter` تاللاڭ: بۇففېرلىق يېزغۇچى `flush` ۋاقتىدا سېكتوردىن كىچىك ئۇزۇنلۇقنىلا يوللىشى مۇمكىن.

### كۆچۈرمەس ھۆججەت يۆتكىلىش

`send_file` `AsDriverFile` بىلەن `AsDriverSock` قوبۇل قىلىدۇ، ئىككىسىنىڭ بىر دراۋېردا ئىكەنلىكىنى دەلىللاپ داۋاملىق ئىچكى يادرو يۆتكىلىش قوزغىتىدۇ، تەلەپ قىلىنغان ئۇزۇنلۇق يېتىلگىچە ياكى ھۆججەت ئاخرىغا يېتىلگىچە، ئەمەلىي يۆتكىلگەن بىت سانى قايتۇرىدۇ.

`send_file_fallback` پەقەت `AsyncWriteRent` بار يۆتكىلىشلەرگە يوللانغان: 64KB بويىچە بۇففېر بۇرمىسىدىن بۆلەك ئىجارىلىدۇ، ئوقۇلغان بىلەن يېزىلىدۇ، بۆلەك ھەر قېتىم يوللانغاندىن كېيىن قايتۇرىدۇ. ھەر قېتىملىق ئوقۇشتىكى يېزىش دائىرىسى تەلەپ ئارىلىقىغا تارىتىلىدۇ، دراۋېر ئارىلىقتىن سىرتقا ئوقۇمايدۇ.

### ئەركىن ئوپېراتسىيەلەر

`read` پۈتۈن ھۆججەتنى ئوقۇيدۇ، `write` پۈتۈن ھۆججەتنى يېزىپ چىقىرىدۇ، `metadata` يول مېتادېتاسىنى ئوقۇيدۇ، `create_dir`، `create_dir_all`، `remove_file`، `remove_dir`، `rename`، `sync_dir` بىلەن `read_dir` ئوخشاش ئاتلىق دىرېكتورىيە ئوپېراتسىيەلىرىگە ماس، `list_file_li` پەقەت دىرېكتورىيە ئاستىدىكى ئادەتتىكى ھۆججەتلەرنىڭ ئاتلىرىنىلا قايتۇرىدۇ.
