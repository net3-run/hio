[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

hio चा असिंक फाइल सिस्टम लेयर.

ते एका उघडणी, एका जोडी पॉइन्टेड ट्रान्सफर व एका गट स्वतंत्र ऑपरेशन्सद्वारे स्टोरेज इंजिनला डिस्कपासून असलेली सर्व आवश्यकता पूर्ण करते: ऑफसेटनुसार वाचणं/लिहिणं, तीन टप्प्यांचे टिकाऊपण, जागा राखून ठेवणं, कॅश इशारा, डायरेक्टरी तयार करणं, नाव बदलणं आणि यादी काढणं.

संपूर्ण इंटरफेसमध्ये कोणतीही ऑपरेटिंग सिस्टम अटीत्मक कंपाइलेशन नाही; त्याच कॉलने मेमरी सिमुलेशन चालवू शकतो आणि kqueue, io_uring व IOCP बॅकएंडही चालवू शकतो.

उघडण्याचा पर्याय एखाद्या ड्रायव्हरशी बांधला जातो आणि थेट `File` परत करतो. `File` ने पॉइन्टेड रेंटल ट्रिट फॉललो करतो; सामान्य हेल्पर्सला विशिष्ट ड्रायव्हर प्रकार नमूदा करण्याची गरज भासत नाही.

`DirectBufWriter` विविध लांबीच्या लहान स्लाइस एकत्र जोडून पूर्ण सॅक्टर तयार करतो आणि अनबफर्ड पद्धतीने उघडलेल्या फायलमध्ये लिहितो. `FileBufReader` व `FileBufWriter` प्रत्येक वेळी बफर पूलपासून फक्त एक ब्लॉक उभारात घेतो; हँडल वापरात थांबवल्यास बफर आधिकृत राहत नाही.

`send_file` फक्त फायल व सोकेट एकाच ड्रायव्हरशी असल्यास कर्नल ट्रान्सफर सुरू करतो; `send_file_fallback` sendfile नसलेल्या बॅकएंडसाठी पूलमध्ये इंटरमीडिएट प्रदान करते.

सर्व पाठ पॅरामिटर स्वतः स्वतंत्र आयुष्यकाल ठेवतात. कमी आयुष्यकालाची स्थानिक पाठ कोणत्याही ऑपरेशनला थेट देता येते; ड्रायव्हरच्या उभाराचा कालावधी वाढवण्याची गरज नाही.

## मुख्य वैशिष्ट्ये

- ड्रायव्हर म्हणजे संदर्भ: `OpenOpt::new(driver)` ड्रायव्हर लक्षात ठेवतो, `open` थेट `File` परत करतो; `File` एकत्रितपणे `AsyncReadAtRent`, `AsyncWriteAtRent` व `AsDriverFile` फॉललो करते; ऑफसेटनुसार वाचण्याने कर्सर पुढे जात नाही, अनेक वाचक एकाच हँडल शेअर करू शकतात.
- तीन टप्प्यांचा सिंक: `sync_data` फक्त डेटा फ्लश करते, `sync_barrier` मेटाडेटासह डिस्कवर लिहितो, `sync_all` डिव्हाईस राइट कॅशपर्यंत जाते (macOS वर `F_FULLFSYNC`).
- सॅक्टर स्वयंचलित जोडणी: `DirectBufWriter` आतला एक सॅक्टर-अलाइन्ड बफर ठेवतो; पूर्ण सॅक्टर भरताच त्याला डिस्कवर लिहितो, `flush` वेळी `FlushMode`नुसार शेवटचा ब्लॉक पूर्ण करतो—शून्य भरण, किंवा मूळ सॅक्टर परत वाचून त्याचे शेवटचे बाईट्स राखतो. हॉट पाथवर कोणतीही हीप अलोकेशन नाही.
- पूल स्ट्रीमिंग वाचन/लेखन: `FileBufReader` व `FileBufWriter` [BufPool](https://docs.rs/hio_buf) वरून गरजेनुसार ब्लॉक उभारात घेतात; संपताच परत देतात; निष्क्रिय हँडल मेमरी जडत नाहीत.
- क्रॉस-डिपेंडन्सी नसलेला झेरो-कॉपी: `send_file` फक्त `SendFileDriver`, `AsDriverFile` व `AsDriverSock` बांधतो; आधी फायल व सोकेट एकाच ड्रायव्हरपासून येते का ते तपासतो, मग बॅकएंडला `sendfile`, `SPLICE` किंवा `TransmitFile` सुरू करण्यासाठी देतो; त्यामुळे हा पॅक कोणत्याही नेटवर्क प्रोटोकॉल पॅकवर अवलंबून नाही.
- हँडलचा रेषीय स्वत्वाचा अधिकार: `close` हँडल खर्च करून ड्रायव्हराच्या अ-सिंक्रोनस बंदीची वाट पाहतो; डिस्ट्रक्टर `file_drop` द्वारे कॉलिंग थ्रेडवर हँडल सिंक्रोनसपणे मुक्त करतो, शून्य आवंटन, आणि एक्सिक्युटरवर अवलंबून नसतो.

## मॉड्यूल रचना

- `src/error.rs`: `FsError` चे `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` शाखा; `Result` पदनाम व `std::io::Error` मध्ये रूपांतरण.
- `src/opt.rs`: `OpenOpt` चेन ब्लडर; वाचन/लेखन, निर्मिती, एक्सक्लूसिव निर्मिती, ट्रंकेट, अपेंड, डायरेक्ट राइट, कॅश-मुक्त व परवानगी बिट्स कव्हर करतो.
- `src/file.rs`: `File` ची उघडणी, पॉइन्टेड ट्रान्सफर, फिल वाचन व ड्रेन लेखन, सिंक, ट्रंकेट, राखून ठेवणं, इशारा, मेटाडेटा व बंद करणं.
- `src/op.rs`: संपूर्ण फायल वाचन/लेखन व डायरेक्टरी व्यवस्थापनाची स्वातंत्र्य फंक्शन्स; ड्रायव्हर व पाठ स्वीकारतात.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` व `FileBufWriter`.
- `src/send_file.rs`: `send_file` व `send_file_fallback`.
- `examples/fs_direct.rs`: अनबफर्ड लेखनात विषम लहान तुकडे लिहिणे, मग पूल वाचकाने परत वाचून तपासणी करण्याची संपूर्ण देमो.

## वापराचे उदाहरण

खालील संपूर्ण चालवता येणारे उदाहरण `examples/fs_direct.rs` शी संबंधित आहे:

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

## इंटरफेस

### उघडणं

`OpenOpt` चे प्रत्येक पद्धत ब्लडर वापरून घेते व परत करते; `open` ब्लडर उभारून उघडणं पूर्ण करते. `direct(true)` बॅकएंडमधून नेटिव्ह अनबफर्ड ट्रान्सफर सुरू करण्याची मागणी करते; डिव्हाईस पूर्ण करू शकत नसल्यास उघडणं थेट अपयशी होते, मूकपणे पेज कॅशकडे परतत नाही—म्हणून कॉलर्सचा डीग्रेडेशन शाखा नेहमी पोहोचता येते.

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

`raw_opt` खालील स्तरावरील `hio_trait::OpenOpt` काढतो; `driver` बांधलेला ड्रायव्हर काढतो.

### पॉइन्टेड ट्रान्सफर व स्टोरेज व्यवस्थापन

`File::read_at` व `write_at` प्रत्येकी एकदा ट्रान्सफर सुरू करतात; प्रत्यक्षातील बाईट्सची संख्या व बफर परत करतात. `read_exact_at` व `write_all_at` आतले लूप वापरतात; प्रत्येक वेळी फक्त अजून प्रक्रिया होत नसलेला भाग त्याच बफरचा विव्य देतात, संपूर्ण प्रक्रियेत बाईट्स कॉपी होत नाहीत.

`sync_data`, `sync_barrier`, `sync_all` हे तिन्ही टिकाऊतेच्या टप्प्यांशी संबंधित; `set_len` कपात किंवा विस्तार, `allocate` जागा राखतो पण फाइल लांब करत नाही, `advise` एक्सेस मोडची सूचना देतो, `stat` मेटाडेटा वाचतो, `close` हँडल खर्च करून मुक्तीची वाट पाहतो; डिस्ट्रक्टर `file_drop` द्वारे सिंक्रोनसपणे परत देतो, दोन्ही मार्गांचे डिस्क्रिप्टर लीक होत नाहीत.

`File::open` फक्त-वाचन पद्धतीने उघडतो, `File::create` लिहून ट्रंकेट करते, `File::from_raw` बॅकएंडने आधी उघडलेला हँडल स्वीकारतो.

### सॅक्टर लेखन

`DirectBufWriter::new` 4KB सॅक्टर वापरतो; `with_sector` 4KB पेक्षा कमी नसलेली 2 ची घात स्वीकारतो; अवैध मूल्य `FsError::InvalidSectorSize` परत करते.

`write` विविध लांबीची स्लाइस स्वीकारतो; पूर्ण सॅक्टर भरताच डिस्कवर लिहितो. `flush` शेवटचा ब्लॉक पूर्ण करतो, त्यानंतरही लेखन चालू ठेवता येते. `close` पूर्ण करतो, गरजेनुसार लेखन लांबीपर्यंत ट्रंकेट करून बंद करतो. लेखन अपयशी झाल्यास तो सॅक्टर आतला राहतो; पुढील `write` किंवा `flush` आधी पुन्हा प्रयत्न करतो, कॉलरला पुन्हा सबमिट करण्याची गरज नाही.

`flush_mode` भरण पद्धत निवडतो: `FlushMode::ZeroPad` फक्त शून्य भरण करतो; `FlushMode::ReadModifyWrite` आधी मूळ सॅक्टर परत वाचून लॉजिकल शेवटांनंतरची आधीच जतन केलेली बाईट्स राखतो. `sync_on_flush` प्रत्येक डिस्क लेखन डिव्हाईस राइट कॅशपर्यंत जाऊ देते. `exact_len` फायल लांबी लॉजिकल लेखन लांबीइतकी ठेवते, फक्त शून्य भरणमध्येच वापरले जाते—वाच-सुधारणा-लिहणे हेच सॅक्टरच्या शेवटीचे बाईट्स राखण्यासाठी असते.

### पूल स्ट्रीमिंग वाचन/लेखन

`FileBufReader::new` 64KB ब्लॉक्स वापरतो; `with_class` `SizeClass` निरूपित करतो. `fill_buf` सध्याचा विंडो उभारात देतो, `consume` प्रीफिक्स परत करतो, `read` व `read_exact` कॉलर्सच्या स्लाइसमध्ये थेट कॉपी करतात. विंडो वाचून संपताच बफर परत दिला जातो; `release_idle` अजून वाचून संपलेले विंडोही बफर पूलमध्ये परत देतो, व फायल ऑफसेट वाचलेल्या बाईट्सपर्यंत परत घेतो—पुढील वाचणीत ते परत येतात.

`FileBufWriter::new` व `with_class` वापर सारखाच. `write_all` बाईट्स पूल ब्लॉकमध्ये तात्पुरते ठेवतो, भरलाच सबमिट करतो; `flush` उरलेले बाईट्स सबमिट करून बफर परत देतो. शॉर्ट रीड थांबलेल्या ऑफसेटून पुढे चालू ठेवतो; `Interrupted` आत पुन्हा प्रयत्न करतो, बफर ब्लॉक त्यामुळे परत उभारात घेतले जात नाही.

अनबफर्ड फायलसाठी `DirectBufWriter` वापरा: पूल लेखक `flush` वेळी एक सॅक्टरापेक्षा कमी लांबीच सबमिट करू शकतो.

### झेरो-कॉपी फायल ट्रान्सफर

`send_file` `AsDriverFile` व `AsDriverSock` स्वीकारतो; दोन्ही एकाच ड्रायव्हरशी असल्याची पडताळणी केल्यावर कर्नल ट्रान्सफरच्या लूपमध्ये सुरू करतो, मागितलेली लांबी पोहोच्येपर्यंत किंवा फायल शेवट मिळेपर्यंत; प्रत्यक्षातील ट्रान्सफर बाईट्स परत करतो.

`send_file_fallback` फक्त `AsyncWriteRent` असलेल्या ट्रान्सफरसाठी: 64KB ने बफर पूलपासून ब्लॉक उभारात घेता; वाचले तेव्हा लिहितो, प्रत्येक सबमिटनंतर ब्लॉक परत दिला जातो. प्रत्येक वाचणीतील लिहिता येणारा परिसर मागण्याच्या अंतरालापर्यंत संकुचित होतो; ड्रायव्हर अंतरालाबाहेर वाचत नाही.

### स्वतंत्र ऑपरेशन्स

`read` संपूर्ण फायल वाचतो, `write` संपूर्ण फायल ओवरराइट करतो, `metadata` पाठ मेटाडेटा वाचतो, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` व `read_dir` त्याच नावाच्या डायरेक्टरी ऑपरेशन्सशी संबंधित; `list_file_li` फक्त डायरेक्टरीखालील साधारण फायलंची नावे परत करतो.
