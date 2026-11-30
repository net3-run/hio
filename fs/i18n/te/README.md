[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

hio యొక్క అసింక్ ఫైల్ సిస్టమ్ పొర.

ఇది ఒకసారి ఓపెన్, ఒక జోడు ఫిక్స్డ్-పాయింట్ ట్రాన్స్‌ఫర్‌లు, ఒక సమూహం ఫ్రీ ఆపరేషన్‌ల ద్వారా స్టోరేజ్ ఇంజిన్ యొక్క డిస్క్‌పై అన్ని అవసరాలను కవర్ చేస్తుంది: ఆఫ్‌సెట్-ఆధారిత రీడ్/రైట్, మూడు స్థాయిల పర్సిస్టెన్స్, స్పేస్ రిజర్వేషన్, కేష్ హింట్‌లు, డైరెక్టరీ సృష్టి, రీనమే మరియు లీస్టింగ్.

మొత్తం ఇంటర్‌ఫేస్‌లో ఎటువంటి OS కండిషనల్ కాంపైల్‌రేషన్ లేదు; ఒకే కాల్ మెమరీ సిమ్యులేషన్‌ను నడిపించగలలాగూ, kqueue, io_uring మరియు IOCP బ్యాండ్‌లను కూడా నడిపించగలదు.

ఓపెన్ ఆప్షన్స్ ఒక డ్రైవర్‌కు బౌండ్ అయి, నేరుగా `File` ను తిరిగి ఇస్తుంది. `File` ఫిక్స్డ్-లీస్ రెంట్ ట్రేట్‌ను అమలు చేస్తుంది, జనరల్ హెల్పర్‌లు నిర్దిష్ట డ్రైవర్ టైప్‌ను పేరు చెప్పకుండానే ఉపయోగించవచ్చు.

`DirectBufWriter` ఏదైనా పొడవు ఉన్న చిన్న స్లిస్‌లను పూర్తి సెక్టార్‌లుగా జోడీ చేసి, అన్‌బఫర్డ్‌గా ఓపెన్ చేసిన ఫైల్‌లో రాయడానికి ఉపయోగిస్తుంది. `FileBufReader` మరియు `FileBufWriter` ప్రతిసారీ బఫర్ పూల్‌నుండి ఒకే బ్లాక్‌ను అరుస్తాయి; హ్యాండల్ విరామిలో ఉన్నప్పుడు బఫర్‌ను ఆక్రమించదు.

`send_file` ఫైల్ మరియు సాకెట్ ఒకే డ్రైవర్‌కు చెందినప్పుడు మాత్రమే కర్నల్ ట్రాన్స్‌ఫర్‌ను ప్రారంభిస్తుంది; `send_file_fallback` sendfile లేని బ్యాండ్‌లకు పూల్డ్ రిలే యిచ్చిస్తుంది.

అన్ని పాస్‌పరామీటర్‌లు ప్రత్యేక జీవనకాలాన్ని కలిగి ఉంటాయి. చిన్న జీవనకాలం ఉన్న లోకల్ పాస్‌లను ఏ ఆపరేషన్‌కు నేరుగా అందివ్వవచ్చు, డ్రైవర్ బోరోయింగ్‌ను పొడవుగా ఉంచుకోవలసిన అవసరం లేదు.

## కీలక విశేషాలు

- డ్రైవర్ అంటే కాంటెక్స్ట్: `OpenOpt::new(driver)` డ్రైవర్‌ను గుర్తు పెడుతుంది, `open` నేరుగా `File` ను తిరిగి ఇస్తుంది; `File` ఒకేసారి `AsyncReadAtRent`, `AsyncWriteAtRent` మరియు `AsDriverFile` ను అమలు చేస్తుంది, ఆఫ్‌సెట్ రీడింగ్ కర్సర్‌ను ముందుకు చలనం చేయదు, అనేక రీడర్లు ఒకే హ్యాండల్‌ను పంచుకోవచ్చు.
- మూడు స్థాయిల సింక్: `sync_data` డేటా మాత్రమే ఫ్లష్ చేస్తుంది, `sync_barrier` మెటాడేటాతో పాటు డిస్క్‌పై పెడుతుంది, `sync_all` డివైస్ వ్రైట్ కేష్ దాకా వెళ్తుంది (macOS లో `F_FULLFSYNC`).
- సెక్టార్ ఆటో కంపోజిషన్: `DirectBufWriter` లోపలి భాగంలో సెక్టార్-ఆలైండ్ బఫర్ ఒకటి ఉంటుంది, పూర్తి సెక్టార్ నింపితే వెంటనే డిస్క్‌పై పెడుతుంది; `flush` సమయంలో `FlushMode` ప్రకారం చివరి బ్లాక్‌ను పూర్తి చేస్తుంది—జీరో పాడ్, లేదా అసలు సెక్టార్‌ను తిరిగి రీడ్ చేసి దాని టెయిల్ బైట్స్‌ను పోచుకుంటుంది. హాట్ పాత్‌లో హీప్ యాలోకేషన్‌లు లేవు.
- పూల్డ్ స్ట్రీమింగ్ రీడ్/రైట్: `FileBufReader` మరియు `FileBufWriter` [BufPool](https://docs.rs/hio_buf) నుండి అవసరం ఉన్నప్పుడు బ్లాక్‌లు అరుస్తాయి, ఖాళీ చేసిన వెంటనే వెనక్కి ఇస్తాయి; ఐడ్ల్ హ్యాండల్స్ మెమరీని ఆక్రమించవు.
- క్రాస్-డీపెండెన్సీ లేని జీరో-కోపీ: `send_file` `SendFileDriver`, `AsDriverFile` మరియు `AsDriverSock` మాత్రమే పరిగణిస్తుంది, ముందుగా ఫైల్ మరియు సాకెట్ ఒకే డ్రైవర్‌నుండి వచ్చాయాని తనిఖీ చేసి, తర్వాత బ్యాండ్‌కు `sendfile`, `SPLICE` లేదా `TransmitFile` ను ట్రిగర్ చేయడానికి అప్పగిస్తుంది; ఈ ప్యాకేజీ ఎటువంటి నెట్వర్క్ ప్రోటోకాల్ ప్యాకేజీలపై ఆధారపడదు.
- హ్యాండ్లీన్ లీనియర్ ఐపర్‌షిప్: `close` హ్యాండిల్‌ను వినియోగించి డ్రైవర్ అసింక్ క్లోజ్‌కు వేచిపడుతుంది; డీకంపాజిషన్ `file_drop` ద్వారా కాలింగ్ త్రెడ్‌లో సింక్‌గా హ్యాండిల్‌ను విడుదల చేస్తుంది, శూన్య ఆలోకేషన్, ఎగ్జిక్యూటర్ పై ఆధారపడదు.

## మోడ్యూల్ నిర్మాణం

- `src/error.rs`: `FsError` యొక్క `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` బ్రాంచ్‌లు, `Result` ఆలియాస్ మరియు `std::io::Error` కు కనవర్జన్.
- `src/opt.rs`: `OpenOpt` చైన్డ్ బీల్డర్, రీడ్/రైట్, క్రియేట్, ఎక్స్‌క్లూసివ్ క్రియేట్, ట్రంక్, అప్‌యెండ్, డైరెక్ట్, నో-కేష్ మరియు పర్మిషన్ బిట్‌లను కవర్ చేస్తుంది.
- `src/file.rs`: `File` యొక్క ఓపెన్, ఫిక్స్డ్-పాయింట్ ట్రాన్స్‌ఫర్, ఫిల్ రీడింగ్ మరియు డ్రైన్ వ్రైటింగ్, సింక్, ట్రంక్, రిజర్వేషన్, హింట్, మెటాడేటా మరియు క్లోజ్.
- `src/op.rs`: పూర్తి ఫైల్ రీడ్/రైట్ మరియు డైరెక్టరీ నిర్వహణ ఫ్రీ ఫంక్షన్‌లు, డ్రైవర్ మరియు పాస్‌ను అందుకుంటాయి.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` మరియు `FileBufWriter`.
- `src/send_file.rs`: `send_file` మరియు `send_file_fallback`.
- `examples/fs_direct.rs`: అన్‌బఫర్డ్ రైటింగ్‌తో బిన్‌దృష్ట స్మార్ట్‌ఫ్రింట్స్ రాయడం, తర్వాత పూల్డ్ రీడర్‌తో తిరిగి రీడ్ చేసి వ్యవస్థీకరణ చేయడం యొక్క పూర్తి డెమో.

## ఉపయోగ ఉదాహరణలు

క్రింది పూర్తిగా రన్ అయ్యే ఉదాహరణ `examples/fs_direct.rs` కు సంబంధించినది:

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

## ఇంటర్‌ఫేస్

### ఓపెన్

`OpenOpt` యొక్క ప్రతి మెత్డ్ బీల్డర్‌ను ఖర్చు చేసి తిరిగి ఇస్తుంది, `open` బీల్డర్‌ను బోరోయింగ్ చేసి ఓపెన్ పూర్తి చేస్తుంది. `direct(true)` బ్యాండ్ నేటివ్‌గా అన్‌బఫర్డ్ ట్రాన్స్‌ఫర్‌ను ఆన్ చేయాలని అడిగిస్తుంది; డివైస్ ఐచ్ఛికంగా తీసుకోలేకపోతే ఓపెన్ నేరుగా ఫెయిల్ అవుతుంది, సైలెంట్‌గా పేజ్ కేష్‌కి వెనక్కి పడదు, కాబట్టి కాల్‌లర్ యొక్క డిగ్రేషన్ బ్రాంచ్‌లు ఎల్లప్పుడూ చేరుకోవచ్చు.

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

`raw_opt` లోపలి `hio_trait::OpenOpt` ను తీస్తుంది, `driver` బౌండ్ చేయబడిన డ్రైవర్‌ను తీస్తుంది.

### ఫిక్స్డ్-పాయింట్ ట్రాన్స్‌ఫర్ మరియు స్టోరేజ్ గవర్నెన్స్

`File::read_at` మరియు `write_at` ఒకటో ఒకటూ ట్రాన్స్‌ఫర్‌ను ప్రారంభిస్తాయి, నిజమైన బైట్ సంఖ్య మరియు బఫర్‌ను తిరిగి ఇస్తాయి. `read_exact_at` మరియు `write_all_at` లోపలి లూప్‌లో, ప్రతిసారీ ఇంకా ప్రాసెస్ చేయని భాగాన్ని మాత్రమే అదే బఫర్‌లో వ్యూగా ఇస్తాయి, మొత్తం ప్రక్రియలో బైట్‌లను కాపీ చేయదు.

`sync_data`, `sync_barrier`, `sync_all` మూడు స్థాయిల నిరంతరాయతను సూచిస్తాయి; `set_len` ఛేదన లేదా విస్తరణ చేస్తుంది, `allocate` స్థలాన్ని కేటాయిస్తుంది అయినా ఫైల్ పొడవును పెంచదు, `advise` యాక్సెస్ మోడ్‌ను సూచిస్తుంది, `stat` మెటాడేటాను చదువుతుంది, `close` హ్యాండిల్‌ను వినియోగించి విడుదలకు వేచిపడుతుంది; డీకంపాజిషన్ `file_drop` ద్వారా సింక్‌గా తిరిగి ఇస్తుంది, రెండు మార్గాల్లోనూ డెస్క్రిప్టర్ లీక్ అవ్వదు.

`File::open` రీడ్-ఆన్లీ మోడ్‌లో ఓపెన్ చేస్తుంది, `File::create` రైట్ చేసి ట్రంక్ చేస్తుంది, `File::from_raw` బ్యాండ్ ఇప్పటికే ఓపెన్ చేసిన హ్యాండల్‌ను టేక్‌ఓవర్ చేస్తుంది.

### సెక్టార్ రైటింగ్

`DirectBufWriter::new` 4KB సెక్టార్‌లను ఉపయోగిస్తుంది, `with_sector` 4KB కంటే తక్కువ కాని ఏదైనా 2 యొక్క పవర్‌ను అంగీకరిస్తుంది, అమలు విలువలు `FsError::InvalidSectorSize` ను తిరిగి ఇస్తాయి.

`write` ఏదైనా పొడవు ఉన్న స్లిస్‌ను అంగీకరిస్తుంది, పూర్తి సెక్టార్ నింపితే వెంటనే డిస్క్‌పై పెడుతుంది; `flush` చివరి బ్లాక్‌ను పూర్తి చేస్తుంది, తర్వాత ఇంకా రాయవచ్చు; `close` పూర్తి చేసి, అవసరం ఉంటే రైటెన్ పొడవుకు ట్రంక్ చేసి క్లోజ్ చేస్తుంది. రైటింగ్ ఫెయిల్ అయినప్పుడు ఆ సెక్టార్ ఇంకా లోపలి భాగంలో ఉంటుంది, తర్వాత `write` లేదా `flush` ముందుగా రీట్రయ్ చేస్తుంది, కాల్‌లర్ తిరిగి సబ్మిట్ చేయడం అవసరం లేదు.

`flush_mode` పూర్తి చేసే విధానాన్ని ఎంచుకుంటుంది: `FlushMode::ZeroPad` జీరో పాడింగ్ మాత్రమే చేస్తుంది, `FlushMode::ReadModifyWrite` ముందుగా అసలు సెక్టార్‌ను తిరిగి రీడ్ చేసి, లాజికల్ ఎండ్ తర్వాత ఉన్న అల్రిడ్-స్టోర్డ్ బైట్స్‌ను పోచుకుంటుంది. `sync_on_flush` ప్రతి డిస్క్ రైట్ డివైస్ వ్రైట్ కేష్ దాకా వెళ్తుంది. `exact_len` ఫైల్ పొడవు లాజికల్ రైటెన్ పొడవుకు సమానం చేస్తుంది, జీరో పాడింగ్‌లో మాత్రమే పని చేస్తుంది—రీడ్-మోడైఫై-రైట్ యొక్క లక్ష్యమే సెక్టార్ టెయిల్‌ను పోచుకోవడం.

### పూల్డ్ స్ట్రీమింగ్ రీడ్/రైట్

`FileBufReader::new` 64KB బ్లాక్‌లను ఉపయోగిస్తుంది, `with_class` `SizeClass` ను నిర్దేశిస్తుంది. `fill_buf` కరెంట్ వీండ్‌ను అరుస్తుంది, `consume` ప్రీఫక్స్‌ను వెనక్కి ఇస్తుంది, `read` మరియు `read_exact` నేరుగా కాల్‌లర్ స్లిస్‌లో కాపీ చేస్తాయి. వీండ్ ఖాళీ అయిన వెంటనే బఫర్‌ను వెనక్కి ఇస్తుంది; `release_idle` ఇంకా ఖాళీ చేయని వీండ్‌ను కూడా బఫర్ పూల్‌కు వెనక్కి ఇస్తుంది, మరియు ఫైల్ ఆఫ్‌సెట్‌ను అన్‌రీడ్ బైట్స్‌కు వెనక్కి చేస్తుంది, తర్వాత రీడింగ్‌లో తిరిగి వాటిని పొందుతుంది.

`FileBufWriter::new` మరియు `with_class` యొక్క ఉపయోగం ఒకే విధంగా ఉంటుంది. `write_all` బైట్‌లను పూల్ బ్లాక్‌లో టెంపరరీగా నిల్వ చేస్తుంది, నింపితే వెంటనే కమిట్ చేస్తుంది; `flush` మిగిలిన బైట్స్‌ను కమిట్ చేసి బఫర్‌ను వెనక్కి ఇస్తుంది. శార్ట్ రీడ్ వద్ద ఆగిన ఆఫ్‌సెట్‌నుండి కొనసాగుతుంది, `Interrupted` లోపలి భాగంలో రీట్రయ్ చేస్తుంది, బఫర్ బ్లాక్ దీని వల్ల తిరిగి అరుపబడదు.

అన్‌బఫర్డ్ ఫైల్‌లకు `DirectBufWriter` ను కట్టించండి: పూల్డ్ రైటర్ `flush` సమయంలో సెక్టార్ కంటే తక్కువ పొడవును మాత్రమే కమిట్ చేయవచ్చు.

### జీరో-కోపీ ఫైల్ ట్రాన్స్‌ఫర్

`send_file` `AsDriverFile` మరియు `AsDriverSock` ను అంగీకరిస్తుంది, రెండూ ఒకే డ్రైవర్‌కు చెందేలా తనిఖీ చేసి, లూప్‌లో కర్నల్ ట్రాన్స్‌ఫర్‌లు ప్రారంభిస్తుంది, రిక్వెస్టెడ్ పొడవు చేరేవరకు లేదా ఫైల్ ఎండ్ కనిపించేవరకు, నిజమైన ట్రాన్స్‌ఫర్డ్ బైట్ సంఖ్యను తిరిగి ఇస్తుంది.

`send_file_fallback` `AsyncWriteRent` మాత్రమే ఉన్న ట్రాన్స్‌ఫర్‌లకు: 64KB చొప్పున బఫర్ పూల్‌నుండి బ్లాక్‌లు అరుస్తాయి, రీడ్ అయిన వెంటనే రైట్ చేస్తాయి, ప్రతి కమిట్ తర్వాత బ్లాక్‌ను వెనక్కి ఇస్తారు. ప్రతి రీడింగ్ యొక్క రైటేబుల్ రేంజ్ రిక్వెస్టెడ్ ఇంటర్వల్‌కు తగినట్లుగా తగ్గించబడుతుంది, డ్రైవర్ ఇంటర్వల్ బయటకు రీడ్ చేయదు.

### ఫ్రీ ఆపరేషన్‌లు

`read` మొత్తం ఫైల్‌ను రీడ్ చేస్తుంది, `write` మొత్తం ఫైల్‌ను అవర్‌రైట్ చేస్తుంది, `metadata` పాస్ మెటాడేటాను రీడ్ చేస్తుంది, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` మరియు `read_dir` పేరుతో సంబంధిత డైరెక్టరీ ఆపరేషన్‌లకు సంబంధించాయి, `list_file_li` డైరెక్టరీలోని రెగ్యులర్ ఫైల్ పేర్లను మాత్రమే తిరిగి ఇస్తుంది.
