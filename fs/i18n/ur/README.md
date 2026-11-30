[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

hio کی غیرمتزامنی فائل سسٹم تہہ۔

یہ ایک بار کھولنے، ایک جوڑی آفسیٹ مبنی منتقلیوں اور آزاد عملوں کے مجموعے کے ذریعے اسٹوریج انجن کے ڈسک کے تمام تقاضوں کو پورا کرتا ہے： آفسیٹ پر پڑھنا اور لکھنا، تین درجوں کی دائمیہ، جگہ کی ریزرویشن، کیش سنجے، ڈائریکٹری بنانا، نام تبدیل کرنا اور فہرست۔

پورے انٹرفیس میں کسی بھی آپریٹنگ سسٹم کی مشروط کمپائلنگ نہیں ہے؛ ایک ہی کال میموری سمولیشن چلا سکتی ہے، ساتھ ساتھ kqueue، io_uring اور IOCP بیک اینڈز کو بھی۔

کھولنے کے آپشن کسی ڈرائیور سے منسلک ہوتے ہیں اور براہِ راست `File` واپس کرتے ہیں۔ `File` مقررہ آفسیٹ کرایہ ٹریٹ کو نافذ کرتا ہے، عام معاونین کو مخصوص ڈرائیور قسم کا نام لینے کی ضرورت نہیں۔

`DirectBufWriter` کسی بھی لمبائی کے چھوٹے چڑھیں کو مکمل سیکٹر میں جوڑتا ہے، اور غیر بفر طریقے سے کھلے فائل میں لکھتا ہے۔ `FileBufReader` اور `FileBufWriter` ہر بار بفر پول سے صرف ایک بلاک ادھار لیتے ہیں، جب ہینڈل غیر فعال ہوتا ہے تو بفر گھیرتا نہیں۔

`send_file` صرف تب کورل منتقلی شروع کرتا ہے جب فائل اور سوکٹ ایک ہی ڈرائیور کے تحت ہوں؛ `send_file_fallback` sendfile سے محروم بیک اینڈز کے لیے پولڈ ریلے فراہم کرتا ہے۔

تمام راستہ پیرامیٹرز اپنے الگ از الگ لائف سائیکل رکھتے ہیں۔ مختصر عرصے کے مقامی راستے کسی بھی عمل کو براہِ راست دے دیے جا سکتے ہیں، بغیر ڈرائیور کے ادھار کو طویل کرنے کے۔

## مرکزی خصوصیات

- ڈرائیور ہی کونٹیکسٹ ہے： `OpenOpt::new(driver)` ڈرائیور کو یاد رکھتا ہے، `open` براہِ راست `File` واپس کرتا ہے؛ `File` ساتھ ہی `AsyncReadAtRent`، `AsyncWriteAtRent` اور `AsDriverFile` کو نافذ کرتا ہے، آفسیٹ پر پڑھنا کرسر کو آگے نہیں بڑھاتا، اور متعدد پڑھنے والے ایک ہی ہینڈل کو مشترک طور پر استعمال کر سکتے ہیں۔
- تین درجوں کی سنک: `sync_data` صرف ڈیٹا برش کرتا ہے، `sync_barrier` میٹاڈیٹا کو بھی ڈسک پر لکھ دیتا ہے، `sync_all` ڈیوایس لکھنے کی کیش کے بعد تک پہنچتا ہے (macOS پر یہ `F_FULLFSYNC` ہے)۔
- سیکٹر خودکار جوڑ: `DirectBufWriter` اندر ایک سیکٹر متساوی بفر رکھتا ہے، مکمل سیکٹر بھرتے ہی فوراً ڈسک پر لکھ دیتا ہے، `flush` پر `FlushMode` کے مطابق آخری بلاک پورا کیا جاتا ہے—صفر بھرنے یا اصل سیکٹر واپس پڑھ کر اس کی آخری بائٹس کو برقرار رکھنے کے لیے۔ گرم راستے میں ہیپ پر کوئی الوکیشن نہیں ہوتی۔
- پولڈ اسٹریمنگ پڑھائی/لکھائی: `FileBufReader` اور `FileBufWriter` [BufPool](https://docs.rs/hio_buf) سے ضرورت کے مطابق بلاک ادھار لیتے ہیں، خالی ہوتے ہی واپس کر دیتے ہیں، اور غیر فعال ہینڈلز میموری نہیں گھیرتے۔
- بغیر باہمی انحصار کے زیرو کاپی: `send_file` صرف `SendFileDriver`، `AsDriverFile` اور `AsDriverSock` پر مشروط ہے، پہلے فائل اور سوکٹ کے ایک ہی ڈرائیور سے ہونے کی توثیق کرتا ہے، پھر بیک اینڈ کو `sendfile`، `SPLICE` یا `TransmitFile` کو چلانے کے لیے دیتا ہے؛ اس لیے یہ پیکیج کسی نیٹ ورک پروٹوکول پیکیج پر انحصار نہیں کرتا۔
- ہینڈل کی لینئر ملکیت: `close` ہینڈل کو کھاتا ہے اور ڈرائیو کے غیر متوقع بند ہونے کا انتظار کرتا ہے؛ ڈیسٹرکٹر `file_drop` کے ذریعے کالنگ تھریڈ میں سنکرونیزد طور پر ہینڈل کو چھوڑتا ہے، صفر الیکیشن، اور ایکزیوٹر پر انحصار نہیں۔

## ماڈیول ساخت

- `src/error.rs`： `FsError` کے `Io`، `Closed`، `InvalidSectorSize` اور `DriverMismatch` برانچ، `Result` ایلیاس اور `std::io::Error` میں تبدیلی۔
- `src/opt.rs`： `OpenOpt` چینی بلڈر، جو پڑھنا/لکھنا، تخلیق، حراستی تخلیق، ٹرنکیٹ، اضافہ، مستقیم لکھائی، کیش سے معاف اور اجازت بٹس کو کور کرتا ہے۔
- `src/file.rs`： `File` کے کھولنا، مقررہ آفسیٹ منتقلی، بھرنے والی پڑھائی اور خالی کرنے والی لکھائی، سنک، ٹرنکیٹ، ریزرویشن، سنجے، میٹاڈیٹا اور بند کرنا۔
- `src/op.rs`： پوری فائل پڑھنا/لکھنا اور ڈائریکٹری انتظام کے لیے آزاد عمل، جو ڈرائیور اور راستہ وصول کرتے ہیں۔
- `src/buf_io.rs`： `DirectBufWriter`، `FlushMode`، `FileBufReader` اور `FileBufWriter`۔
- `src/send_file.rs`： `send_file` اور `send_file_fallback`۔
- `examples/fs_direct.rs`： غیر بفر لکھائی میں طاق سائز کے ٹکڑے اور پھر پولڈ ریڈر کے ذریعے واپس پڑھ کر تصدیق کرنے کا مکمل مظہر۔

## استعمال کے نمونے

ذیل میں مکمل قابلِ عمل نمونہ `examples/fs_direct.rs` سے مطابقت رکھتا ہے：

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

## انٹرفیس

### کھولنا

`OpenOpt` کے ہر طریقہ بلڈر کو استعمال کر کے واپس کرتا ہے، `open` بلڈر کو ادھار لے کر کھولنا مکمل کرتا ہے۔ `direct(true)` بیک اینڈ سے غیر بفر منتقلی کو بنیادی طور پر آن کرنے کا تقاضا کرتا ہے؛ اگر ڈیوایس پورا نہیں کر سکتا تو کھولنا براہِ راست ناکام ہوتا ہے، نہ کہ خاموشی سے پیج کیش پر واپس جاتا ہے، اس لیے کالر کی ڈگریڈ برانچ ہمیشہ دستیاب رہتی ہے۔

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

`raw_opt` بنیادی `hio_trait::OpenOpt` کو نکالتا ہے، `driver` منسلک ڈرائیور کو نکالتا ہے۔

### متعین آفسیٹ منتقلی اور اسٹوریج انتظام

`File::read_at` اور `write_at` ہر ایک ایک بار منتقلی شروع کرتے ہیں، اصل بائٹس کی تعداد اور بفر واپس کرتے ہیں۔ `read_exact_at` اور `write_all_at` اندر لوپ کرتے ہیں، ہر بار صرف ابھی تک پروسیس نہ ہونے والا حصہ اسی بفر کے ویو کے سپرد کرتے ہیں، پورے عمل میں بائٹس کی کاپی نہیں ہوتی۔

`sync_data`، `sync_barrier`، `sync_all` تین درجوں کی برقراری کے متعلق ہیں؛ `set_len` فائل کو کٹاتا یا طویل کرتا ہے، `allocate` جگہ مختص کرتا ہے مگر فائل طویل نہیں کرتا، `advise` رسائی کے موڈ کی رہنمائی کرتا ہے، `stat` میٹا ڈیٹا پڑھتا ہے، `close` ہینڈل کو کھاتا ہے اور چھوٹے کا انتظار کرتا ہے؛ ڈیسٹرکٹر `file_drop` کے ذریعے سنکرونیزد واپسی کرتا ہے، دونوں ٹریکس ڈیسکرپٹر لیک نہیں کرتیں۔

`File::open` صرف پڑھنے کے طریقے سے کھولتا ہے، `File::create` لکھ کر ٹرنکیٹ کرتا ہے، `File::from_raw` بیک اینڈ کے پہلے سے کھلے ہینڈل کو سنبھالتا ہے۔

### سیکٹر لکھائی

`DirectBufWriter::new` 4KB سیکٹر استعمال کرتا ہے، `with_sector` 4KB سے کم نہ ہونے والی کسی بھی 2 کی طاقت کو قبول کرتا ہے، غلط قدر `FsError::InvalidSectorSize` واپس کرتا ہے۔

`write` کسی بھی لمبائی کی سلح کو قبول کرتا ہے، مکمل سیکٹر بھرتے ہی ڈسک پر لکھ دیتا ہے؛ `flush` آخری بلاک کو پورا کرتا ہے، اس کے بعد بھی لکھائی جاری رکھ سکتی ہے؛ `close` پورا کرتا ہے، ضرورت کے مطابق لکھی گئی لمبائی تک ٹرنکیٹ کرتا ہے اور بند کر دیتا ہے۔ لکھائی ناکام ہونے پر وہ سیکٹر ابھی بھی اندر موجود رہتا ہے، اگلے `write` یا `flush` پہلے دوبارہ کوشش کرتے ہیں، کالر کو دوبارہ جمع کرنے کی ضرورت نہیں۔

`flush_mode` پورا کرنے کا انداز منتخب کرتا ہے: `FlushMode::ZeroPad` صرف صفر بھرتا ہے، `FlushMode::ReadModifyWrite` پہلے اصل سیکٹر واپس پڑھ کر منطق آخر کے بعد موجود محفوظ بائٹس کو برقرار رکھتا ہے۔ `sync_on_flush` ہر ڈسک لکھائی کو ڈیوایس لکھنے کی کیش تک پہنچا دیتا ہے۔ `exact_len` فائل کی لمبائی کو منطقی لکھی گئی لمبائی کے برابر کرتا ہے، جو صرف صفر بھرنے کے تحت عمل میں آتا ہے—پڑھ-ترمیم-لکھ اصل میں ہی سیکٹر کی دم برقرار رکھنے کے لیے ہے۔

### پولڈ اسٹریمنگ پڑھائی/لکھائی

`FileBufReader::new` 64KB بلاک استعمال کرتا ہے، `with_class` `SizeClass` مقرر کرتا ہے۔ `fill_buf` موجودہ ونڈو ادھار دیتا ہے، `consume` استعمال شدہ پیش کردہ حصے کو واپس کرتا ہے، `read` اور `read_exact` کالر کی سلح میں براہِ راست کاپی کرتے ہیں۔ ونڈو خالی ہوتے ہی بفر فوراً واپس دیا جاتا ہے؛ `release_idle` ابھی خالی نہ ہونے والی ونڈو کو بھی بفر پول کو واپس کرتا ہے اور فائل آفسیٹ کو غیر پڑھی گئی بائٹس پر واپس لے جاتا ہے، اگلی پڑھائی وہیں سے دوبارہ لے سکتی ہے۔

`FileBufWriter::new` اور `with_class` کا استعمال وہی ہے۔ `write_all` بائٹس کو پول بلاک میں عارضی طور پر رکھتا ہے، بھر جاتے ہی جمع کر دیتا ہے؛ `flush` باقی بائٹس جمع کرتا ہے اور بفر واپس کرتا ہے۔ مختصر پڑھائی رک جانے والے آفسیٹ سے دوبارہ شروع کرتی ہے، `Interrupted` اندر سے دوبارہ کوشش کرتا ہے، اور بفر بلاک اس کے باعث دوبارہ ادھار نہیں لیا جاتا۔

غیر بفر فائل کے لیے `DirectBufWriter` استعمال کریں: پولڈ رائٹر `flush` پر ایک سیکٹر سے کم لمبائی کو جمع کر سکتا ہے۔

### زیرو کاپی فائل منتقلی

`send_file` `AsDriverFile` اور `AsDriverSock` کو قبول کرتا ہے، دونوں ایک ہی ڈرائیور کے تحت ہونے کی توثیق کے بعد لوپ میں کورل منتقلی شروع کرتا ہے، یہاں تک کہ مطلوبہ لمبائی پہنچ جائے یا فائل کے آخر پر پہنچے، اور اصل منتقل شدہ بائٹس واپس کرتا ہے۔

`send_file_fallback` صرف `AsyncWriteRent` والی منتقلیوں کے لیے ہے: 64KB کے حساب سے بفر پول سے بلاک ادھار لیتا ہے، پڑھتے ہی لکھ دیتا ہے، بلاک ہر جمع کے بعد واپس کیا جاتا ہے۔ ہر پڑھائی کے لکھنے کے قابل دائرے کو مطلوبہ وقفے تک محدود کر دیا جاتا ہے، ڈرائیور وقفے سے باہر نہیں پڑھتا۔

### آزاد عمل

`read` پوری فائل پڑھ لیتا ہے، `write` پوری فائل پر لکھ دیتا ہے، `metadata` راستے کی میٹاڈیٹا پڑھتا ہے، `create_dir`، `create_dir_all`، `remove_file`، `remove_dir`، `rename`، `sync_dir` اور `read_dir` اسی نام والی ڈائریکٹری عمل ہیں، `list_file_li` صرف ڈائریکٹری کے نیچے عام فائلوں کے نام واپس کرتا ہے۔
