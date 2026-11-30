[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

چینی سیستەمی فایلی ئاسینکرۆنی hio.

بە یەک کردنەوە، جووتێک گواستنەوەی خال-دیاریکراو و کۆمەڵێک کرداری ئازاد، هەموو داواکارییەکانی بزوێنەری کۆگاکردن بۆ دیسک دەپۆشێت: خوێندنەوە و نووسین بەپێی ئۆفسێت، سێ ئاستی بەردەوامبوون، حیجابکردنی بۆشایی، ئاماژەکانی کاش، دروستکردنی بوخچە، گۆڕینی ناو و ڕیزکردن.

لە هەموو ئەم ڕووکارەدا هیچ کۆمپایلکردنێکی مەرجداری سیستەمی کارپێکردن نییە، هەمان بانگکردن دەتوانێت هەم سینیۆلەکردنی ناو بیرگە بخاتە کار و هەم باکئێندەکانی kqueue و io_uring و IOCP.

هەڵبژاردەکانی کردنەوە بە درایڤەرێکی دیاریکراو دەبەسترێنەوە و ڕاستەوخۆ `File` دەگەڕێننەوە. `File` تایبەتمەندییەکانی کرێی خال-دیاریکراو جێبەجێ دەکات، بۆیە یارمەتیدەرە گشتییەکان پێویست ناکات جۆری درایڤەری دیاریکراو بناسێنن.

`DirectBufWriter` پارچە بچووکەکانی بە هەر درێژییەک کۆدەکاتەوە بۆ سێکتەری تەواو و دەینووسێتە ناو فایلێک کە بە شێوەی بێ-بەفەر کراوەتەوە. `FileBufReader` و `FileBufWriter` هەر جارە تەنها یەک بلۆک لە حەوزی بەفەر قەرز دەدەن، و کاتێک بەکارهێنانی دەسەڵاک وەستێنرێت بەفەرەکە لە دەست ناهێڵن.

`send_file` تەنها کاتێک گواستنەوەی ناوکی دەستپێدەکات کە فایل و سۆکێت هاوبەشن لە هەمان درایڤەر، `send_file_fallback` بۆ باکئێندەکان کە sendfile یان نییە گواستنەوەی ناوەندی حەوزکراو دابین دەکات.

هەموو پارامێتەرەکانی ڕێڕەو ژیاننامەی سەربەخۆی خۆیان هەیە. ڕێڕەوە ناوخۆییەکانی ژیاننامە کورت دەتوانرێت ڕاستەوخۆ ڕادەستی هەر کردارێک بکرێن، بێ پێویستی بە درێژکردنەوەی قەرزکردنی درایڤەرەکە.

## تایبەتمەندییە سەرەکییەکان

- درایڤەر خۆی کۆنتێکستە: `OpenOpt::new(driver)` درایڤەرەکە لەبیر دەهێڵێت، `open` ڕاستەوخۆ `File` دەگەڕێنێتەوە؛ `File` بە هەمان کات `AsyncReadAtRent` و `AsyncWriteAtRent` و `AsDriverFile` جێبەجێ دەکات، خوێندنەوە بەپێی ئۆفسێت کەرسەر پێش نەخات، و چەند خوێنەرێک دەتوانن هەمان دەسەڵاک هاوبەش بکەن.
- سێ ئاستی هاوکاتکردن: `sync_data` تەنها داتا دەشوێنێتەوە، `sync_barrier` مێتاداتاش لەگەڵدا دەکاتە سەر دیسک، `sync_all` دەگاتە دوای کاشی نووسینی ئامێر (لە macOS دا هەمان `F_FULLFSYNC`ە).
- کۆکردنەوەی خۆکاری سێکتەر: `DirectBufWriter` لە ناوەوە بەفەرێکی هێڵکراو-بە-سێکتەر لە دەست دادە، کاتێک سێکتەرێکی تەواو پڕ بوو یەکسەر دەکاتە سەر دیسک، لە کاتی `flush` دا بەپێی `FlushMode` پارچە کۆتاییەکە تەواو دەکات — یان بە پڕکردنەوەی سفر، یان بە خوێندنەوەی سێکتەری ڕەسەن بۆ پاراستنی بایتەکانی سەرەوەی. لە ڕێڕەوەی گەرمدا هیچ دابەشکردنێکی heap نییە.
- خوێندنەوە و نووسینی ڕەوانی حەوزکراو: `FileBufReader` و `FileBufWriter` بەپێی پێویست بلۆک لە [BufPool](https://docs.rs/hio_buf) قەرز دەدەن، کاتێک بەتاڵ بوون یەکسەر دەریان دەدەنەوە، دەسەڵاکە بێکارەکان بیرگە ناگرن.
- کۆپی سفری بێ پەیوەستبوونی متقابل: `send_file` تەنها سنووردارکردن بۆ `SendFileDriver` و `AsDriverFile` و `AsDriverSock` دادەنێت، سەرەتا پشکنین دەکات کە فایل و سۆکێت لە هەمان درایڤەرن، پاشان ڕادەستی باکئێند دەکات بۆ کارخستنی `sendfile` یان `SPLICE` یان `TransmitFile`؛ بۆیە ئەم پاکێجە پەیوەست نییە بە هیچ پاکێجێکی پرۆتۆکۆلی تۆڕ.
- مڵکیەتی خێتاییی هاندل: `close` هاندلی دەبێت و چاوەڕوانی داخستنی نەهەمەنی درایڤەر دەکات؛ دەستڕابردنیش بەناو `file_drop` هاندلی بە ڕاهەنگییەوە لە سڕینگى ڕاگرتن دەرباز دەکات، بەبێ هیچ جیاهێنانێک، و پشت بە جێبەجێکەرێک ناخات.

## پێکهاتەی مۆدیوول

- `src/error.rs`: لقەکانی `Io` و `Closed` و `InvalidSectorSize` و `DriverMismatch` ی `FsError`، ناوی تری `Result` و گۆڕین بۆ `std::io::Error`.
- `src/opt.rs`: دروستکەری زنجیرەیی `OpenOpt`، کە خوێندنەوە و نووسین، دروستکردن، دروستکردنی تایبەت، بڕین، زیادکردن، نووسینی ڕاستەوخۆ، بێ-کاش و بیتەکانی مۆڵەت دەپۆشێت.
- `src/file.rs`: کردنەوەی `File`، گواستنەوەی خال-دیاریکراو، خوێندنەوەی پڕکەر و نووسینی بەتاڵکەر، هاوکاتکردن، بڕین، حیجابکردن، ئاماژە، مێتاداتا و داخستن.
- `src/op.rs`: فەنکشنە ئازادەکانی خوێندنەوە و نووسینی تەواوی فایل و بەڕێوەبردنی بوخچە، درایڤەر و ڕێڕەو وەردەگرن.
- `src/buf_io.rs`: `DirectBufWriter` و `FlushMode` و `FileBufReader` و `FileBufWriter`.
- `src/send_file.rs`: `send_file` و `send_file_fallback`.
- `examples/fs_direct.rs`: دیمۆی تەواو کە پارچەکانی درێژی تاک بە شێوەی بێ-بەفەر دەنوسرێن و پاشان بە خوێنەری حەوزکراو دەخوێنرێنەوە و پشکنین دەکرێن.

## نموونەی بەکارهێنان

نموونەی تەواو و جێبەجێبوونی خوارەوە هاوتای `examples/fs_direct.rs`ە:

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

## ڕووکار

### کردنەوە

هەر میسۆدێکی `OpenOpt` دروستکەرەکە بەکاردەهێنێت و دەیدەدێتەوە، `open` دروستکەرەکە قەرز دەدات و کردنەوەکە تەواو دەکات. `direct(true)` داوا دەکات باکئێند بە شێوەی ڕەسەن گواستنەوەی بێ-بەفەر چالاک بکات؛ کاتێک ئامێرەکە ناتوانێت جێبەجێی بکات کردنەوە ڕاستەوخۆ شکست دەهێنێت، لەبری ئەوەی بە بێدەنگی بگەڕێتەوە بۆ کاشی پەڕە، بۆیە لقی دابەزینی بانگکەر هەمیشە دەتوانرێت بگەڕێت.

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

`raw_opt` `hio_trait::OpenOpt` ی بنەڕەتی دەرهێنات، `driver` درایڤەرە بەستراوەکە دەرهێنات.

### گواستنەوەی خال-دیاریکراو و بەڕێوەبردنی کۆگاکردن

`File::read_at` و `write_at` هەر یەکێکیان یەک گواستنەوە دەستپێدەکەن، ژمارەی بایتی ڕاستەقینە و بەفەرەکە دەگەڕێننەوە. `read_exact_at` و `write_all_at` لە ناوەوە خول دەهێنن، هەر جارە تەنها ئەو بەشەی کە هێشتا مامەڵەی لەگەڵ نەکراوە ڕادەستی دیمەنێک لە هەمان بەفەر دەکەن، بە درێژایی پرۆسەکە هیچ بایتێک کۆپی ناکرێت.

`sync_data`، `sync_barrier`، `sync_all` لەگەڵ سێ زەماوەری بەردەوامی دەگوەزنەوە؛ `set_len` دەبڕێت یان درێژی دەکات، `allocate` بۆشایی دڵخواز دەگەڕێنێتەوە بەبێ ئەوەی فایلی درێژ بکاتەوە، `advise` بارودۆخی دەستڕاگرتن دەخەوێنێتەوە، `stat` مێتادیتا دەخوێنێتەوە، `close` هاندلی دەبێت و چاوەڕوانی ڕەوانە دەکات؛ دەستڕابردنیش بەناو `file_drop` بە ڕاهەنگییەوە دەگەڕێنێتەوە، ھەردوو ڕێڕەوەش دەسکریپتەر بەرناچێن.

`File::open` بە شێوەی تەنها-خوێندنەوە دەکاتەوە، `File::create` بۆ نووسین و بڕینە، `File::from_raw` دەسەڵاکێک وەردەگرێت کە باکئێند پێشتر کردوویەتەوە.

### نووسینی سێکتەر

`DirectBufWriter::new` سێکتەری 4KB بەکاردەهێنێت، `with_sector` هەر توانێکی 2 وەردەگرێت کە لە 4KB کەمتر نەبێت، نرخی نایاسایی `FsError::InvalidSectorSize` دەگەڕێنێتەوە.

`write` پارچە بە هەر درێژییەک وەردەگرێت، کاتێک سێکتەری تەواو پڕ بوو دەکاتە سەر دیسک؛ `flush` پارچە کۆتاییەکە تەواو دەکات، دوای ئەوەش دەتوانرێت بەردەوام بوو لە نووسین؛ `close` تەواوکاری دەکات، بەپێی پێویست تا درێژی نووسراو دەبڕێت و دادەخات. کاتێک نووسین شکست هێنا ئەو سێکتەرە هێشتا لە ناوەوە کاتی دەمێنێتەوە، جاری داهاتووی `write` یان `flush` سەرەتا دووبارە هەوڵ دەداتەوە، بانگکەر پێویست ناکات دووبارە پێشکەشی بکاتەوە.

`flush_mode` شێوازی تەواوکردن دیاری دەکات: `FlushMode::ZeroPad` تەنها پڕکردنەوەی سفر دەکات، `FlushMode::ReadModifyWrite` سەرەتا سێکتەری ڕەسەن دەخوێنێتەوە، بۆ پاراستنی بایتە هەڵگیراوەکانی دوای کۆتایی لۆجیکی. `sync_on_flush` وا دەکات هەر جارە دیسککردن بگاتە دوای کاشی نووسینی ئامێر. `exact_len` درێژی فایل یەکسان دەکات بە درێژی نووسینی لۆجیکی، تەنها لەژێر پڕکردنەوەی سفر کاردەکات — خوێندنەوە-گۆڕین-نووسین لە سەرەتاوە بۆ پاراستنی سەرەوەی سێکتەرە.

### خوێندنەوە و نووسینی ڕەوانی حەوزکراو

`FileBufReader::new` بلۆکی 64KB بەکاردەهێنێت، `with_class` `SizeClass` دیاری دەکات. `fill_buf` پەنجەرەی ئێستا قەرز دەدات، `consume` پێشگرەکە دەداتەوە، `read` و `read_exact` ڕاستەوخۆ کۆپی دەکەنە ناو پارچەی بانگکەر. کاتێک پەنجەرەکە بەتاڵ خوێنرایەوە بەفەرەکە یەکسەر دەدرێتەوە؛ `release_idle` پەنجەرە هێشتا نەخوێندراوە بەتاڵەکانیش دەداتەوە بۆ حەوزی بەفەر و ئۆفسێتی فایل دەگەڕێنێتەوە بۆ بایتە نەخوێندراوەکان، جاری داهاتووی خوێندنەوە دووبارە وەریاندەگرێت.

`FileBufWriter::new` و `with_class` هەمان بەکارهێنانیان هەیە. `write_all` بایتەکان کاتی دەخاتە ناو بلۆکی حەوز، کاتێک پڕ بوو پێشکەشی دەکات؛ `flush` بایتە ماوەکان پێشکەش دەکات و بەفەر دەداتەوە. خوێندنەوەی کورت لە ئۆفسێتی وەستانەوە بەردەوام دەبێت، `Interrupted` لە ناوەوە دووبارە هەوڵ دەداتەوە، بلۆکی بەفەر بەهۆی ئەوە دووبارە قەرز نادرێت.

بۆ فایلی بێ-بەفەر تکایە `DirectBufWriter` بەکاربهێنە: نووسەری حەوزکراو لە کاتی `flush` دا لەوانەیە تەنها درێژییەک کەمتر لە سێکتەرێک پێشکەش بکات.

### گواستنەوەی فایل بە کۆپی سفر

`send_file` `AsDriverFile` و `AsDriverSock` وەردەگرێت، دوای پشکنینی ئەوەی هەردووکیان هاوتای هەمان درایڤەرن، بە خول گواستنەوەی ناوکی دەستپێدەکات، تا درێژی داواکراو دەگات یان دەگاتە کۆتایی فایل، ژمارەی بایتی ڕاستەقینە گواستراو دەگەڕێنێتەوە.

`send_file_fallback` بۆ گواستنەوەیە کە تەنها `AsyncWriteRent` ی هەیە: بە پێی 64KB بلۆک لە حەوزی بەفەر قەرز دەدات، دەخوێنێتەوە و یەکسەر دەینووسێت، بلۆک دوای هەر پێشکەشکردنێک دەدرێتەوە. مەودای نووسینتوانی هەر خوێندنەوەیەک دەچەقێتەوە بۆ مەودای داواکراو، درایڤەر ناچێتە دەرەوەی مەوداکە بۆ خوێندنەوە.

### کردارە ئازادەکان

`read` تەواوی فایل دەخوێنێتەوە، `write` سەرنووسینی تەواوی فایل دەکات، `metadata` مێتاداتای ڕێڕەو دەخوێنێت، `create_dir` و `create_dir_all` و `remove_file` و `remove_dir` و `rename` و `sync_dir` و `read_dir` هاوتای کردارە بوخچەییە هەمان ناوەکانن، `list_file_li` تەنها ناوی فایلە ئاساییەکانی ژێر بوخچە دەگەڕێنێتەوە.
