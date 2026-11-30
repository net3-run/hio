[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

hio-ийн асинхрон файл системний давхарга.

Энэ нь нэг нээлт, байрлалын тогтсон шилжүүлэгний хос болон чөлөөн үйлдлийн бүлэгээр хадгалах движокны диск хэрэглэхийн бүх шаардлаар хамруулна: шилжилтээр унших/бичих, гурван түвшинт тогтворжуулалт, зайн захиалга, кэсийн зөвлөмж, каталог үүсгэх, нэрлэх ба жагсаах.

Бүх интерфейс дотор арын хэмжигдэхүүний нөхцөлт хуваах огт байхгүй; ижил дуудлага нь хаягт эдлэлд хуваах, kqueue, io_uring болон IOCP арын хэсгийг хэрэгжүүлнэ.

Нээлтийн сонголтыг тодорхой драйвэрт холбох ба шууд `File` буцаана. `File` нь байрлалын тогтсон өрөмдлөгийн хангамжийг хэрэгжүүлнэ, ерөнхий туслах хэрэглэгч нь тодорхой драйвэрийн төрлийг заасаар хэрэггүй.

`DirectBufWriter` нь ямар ч урттай бага сегментийг бүрэн сектор болгож нэгтгэнэ, буфергүй горимд нээсэн файл руу бичнэ. `FileBufReader` ба `FileBufWriter` нь урьдчилан зориулсан буферын пулээс нэг зургаас олгодог, хэрэглэлт түр зогсолтоор буфер дэлгүүрлэхгүй.

`send_file` нь файл ба socket ижил драйвэр үйлдэх үед л түвшний шилжүүлэг эхлүүлнэ, `send_file_fallback` нь sendfile байхгүй арын хэсэгт пул шилжүүлэг өгнө.

Бүх зам параметр нь өөрсдийн бие даасан амьдралын циклийг эзлэнэ. Богино амьдралын локал замыг ямар ч үйлдэлд шууд өглөө драйвэрийн зээлгээ сунгахаар хэрэггүй.

## Үндсэн онцлог

- Драйвэр бол контекст: `OpenOpt::new(driver)` драйвэрийг санах, `open` шууд `File` буцаана; `File` нь `AsyncReadAtRent`, `AsyncWriteAtRent` болон `AsDriverFile`-ийг зэрэг хэрэгжүүлнэ, шилжилтээр уншихад курсор урагшгүй, олон уншигч ижил хэсгийг хуваалцана.
- Гурван түвшинт синхронизаци: `sync_data` зөвхөн өгөгдлийг хийлгэнэ, `sync_barrier` мета өгөгдөлийг хамт дискэнд хийлгэнэ, `sync_all` нь төхөөмжийн бичих кэсийн дараах хүртэл хийлгэнэ (macOS-д `F_FULLFSYNC`).
- Сектор автоматак нэгтгэх: `DirectBufWriter` дотор секторын тэнцэвэрлэгээ буфертэй, бүрэн сектор бичлэгдсэнгүйд үргэлж дискэнд хийлгэнэ, `flush`-д `FlushMode`-ийн дагуу сүүлийн бүхэлдүүрэх — нөл зургаасаар, эсвэл анхны секторыг буцааж уншиж сүүлчийн байтын хэсгийг хадгалах. Галуурт зургаасаар хаяглахгүй.
- Пул урсгалт унших/бичих: `FileBufReader` ба `FileBufWriter` нь [BufPool](https://docs.rs/hio_buf) дээр шүүмжлэх хэрэгтэй зургаас болгодог, хоосолбол буцаана, хэрэглэгдэж буй хэсэг нь санах ороо эзэлдэггүй.
- Гараасалгүй зогсолтгүй шилжүүлэг: `send_file` нь зөвхөн `SendFileDriver`, `AsDriverFile`, `AsDriverSock`-ийг хамааруулна, эхлээд файл ба socket ижил драйвэрээс гарсан эсэхийг шалгаж, дараа нь арын хэсгээр `sendfile`, `SPLICE` эсвэл `TransmitFile`-ийг эхлүүлнэ; иймээс энэ пакет нь ямар ч сүлжээ протоколын пакетэд хамаардаггүй.
- Хэнцэгийн шугаман эрх: `close` хэнцгийг хэрэглэж, драйвын асинхрон хаалтыг хүлээх; дэконструктор нь `file_drop`-ийн дамжлагаар дуудагч хөргөөд синхрон хэнцгийг чөлөөлнө, тэмдэглэлгүй, мөн гүйцэтгэгчдэд хамааралгүй.

## Модулийн бүтэц

- `src/error.rs`: `FsError`-ийн `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` салбар, `Result` биелүүлэг болон `std::io::Error`-д шилжүүлэх.
- `src/opt.rs`: `OpenOpt` гинжин бүтээгч, унших/бичих, үүсгэх, ганцаарчилсан үүсгэх, огцрох, нэмэгдүүлэх, шууд бичих, кэшгүй болон эрхийн битүүр хамарна.
- `src/file.rs`: `File`-ийн нээлт, байрлалын тогтсон шилжүүлэг, дүүргэсэн уншилт ба хоосолсон бичлэг, синхронизаци, огцрох, захиалга, зөвлөмж, мета өгөгдөл болон хаалт.
- `src/op.rs`: Бүтэлгүй файл унших/бичих ба каталог удирдлагын чөлөөт функцүүд, драйвэр ба замыг хүлээн авна.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` болон `FileBufWriter`.
- `src/send_file.rs`: `send_file` ба `send_file_fallback`.
- `examples/fs_direct.rs`: Буфергүй бичлэгээр сондгой урттай хэсгийг бичиж, дараа нь пул уншигчаар буцааж уншиж шалгах бүтэн загвар.

## Хэрэглээний жишээ

Дараах бүтэн ажиллуулдаг жишээ нь `examples/fs_direct.rs`-д таарах:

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

## Интерфэйс

### Нээлт

`OpenOpt`-ийн тус бүрийн арга бүтээгчийг ашиглаж буцаана, `open` нь бүтээгчийг зээлж нээлтийг дуусгадаг. `direct(true)` нь арын хэсэгт буфергүй шилжүүлгийг анхны байдлаар идэвхжүүлэхийг шаардана; төхөөрөмж хангаж чадахгүй үед нээлт шууд алдагдана, илүүдэл цагт өгөгдлийн кэш рүү буцахгүй тул дуудлагчийн буцаах салбар үргэлж хангагдана.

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

`raw_opt` нь доод `hio_trait::OpenOpt`-ийг авна, `driver` нь холбогдсон драйвэрийг авна.

### Байрлалын тогтсон шилжүүлэг ба хадгалалтын удирдлага

`File::read_at` ба `write_at` тус бүр нэг байрлалын тогтсон шилжүүлэг эхлүүлнэ, бодит байтын хэмжээ болон буферийг буцаана. `read_exact_at` ба `write_all_at` дотоод дагуулна, тус бүр хийгдээгүй хэсгийг ижил буферийн харагдлыг өгнө, бүх явцад байрлал хуваахгүй.

`sync_data`, `sync_barrier`, `sync_all` нь гурван түвшний тогтмол байдалтай таарна; `set_len` нь хогцрол эсвэл удзаргах, `allocate` нь орон зайг урьдчилан захиалах боловч файлын уртанд нэмэхгүй, `advise` нь хандах горимыг зарлах, `stat` нь метадататай ухих, `close` нь хэнцгийг хэрэглэж чөлөөлөлтийг хүлээх; дэконструктор нь `file_drop`-ийн дамжлагаар синхрон буцааж өгнө, хоёр зам мэдээгүүрт урсгал гарахгүй.

`File::open` нь зөвхөн унших байдлаар нээнэ, `File::create` нь бичиж огцруулна, `File::from_raw` нь арын хэсэгт нээгдсэн хэсгийг авчирна.

### Сектор бичлэг

`DirectBufWriter::new` нь 4KB сектор хэрэглэнэ, `with_sector` нь 4KB-ээс бага биш 2-ийн зэрэгтэй ямар ч утгыг хүлээн авна, хууль бус утга нь `FsError::InvalidSectorSize` буцаана.

`write` нь ямар ч урттай сегментийг хүлээн авна, бүрэн сектор бичлэгдсэнгүйд үргэлж дискэнд хийлгэнэ; `flush` нь сүүлийн бүхэлдүүргэнэ, дараа нь үргэлжилүүлэн бичих боломжтой; `close` нь дүүргэн, хэрэгтэй бол бичлэсэн уртад огцруулан хаана. Бичлэг амжилтгүй үед энэ сектор дотор түр хадгалагдана, дараах `write` эсвэл `flush` нь эхлээд дахин оролдвол, дуудлагч дахин илгээх шаардлагагүй.

`flush_mode` нь дүүргэлтийн арга сонгоно: `FlushMode::ZeroPad` нь зөвхөн нөл зургаасаар, `FlushMode::ReadModifyWrite` нь эхлээд анхны секторыг буцааж уншиж, логик сүүлчийн дараах хадгалж буй байтын хэсгийг хадгална. `sync_on_flush` нь бүрэн хийлгэлтийг төхөөмжийн бичих кэш хүртэл хийнэ. `exact_len` нь файлын уртыг логик бичлэгийн урттай тэнцүү байлгана, зөвхөн нөл зургаасаар үйлчлэх — унших-орлуулэх-бичих нь секторын сүүлийн хэсгийг хадгалахын тулд байдаг.

### Пул урсгалт унших/бичих

`FileBufReader::new` нь 64KB зургаасаар хэрэглэнэ, `with_class` нь `SizeClass` заана. `fill_buf` нь одоо байгаа цонхыг зээлж, `consume` нь үндэс хэсгийг буцааж, `read` ба `read_exact` нь дуудлагчийн сегмент рүү шууд хуулна. Цонх хоосолбол буферийг шууд буцаана; `release_idle` нь хоосолжгүй цонхийг пул буфер рүү буцааж, файлын шилжилтийг уншигдсан байт руу буцаана, дараагийн уншилт нь тэдгээрийг дахин авна.

`FileBufWriter::new` ба `with_class` нь ижил аргаар хэрэглэгдэнэ. `write_all` нь байтуул пул зургаасд түр хадгална, бүрэн бичлэгдсэнгүйд илгээнэ; `flush` нь үлдсэн байтуул илгэж буферийг буцаана. Богино уншилт зогсолтын шилжилтээс үргэлжилүүлэн уншина, `Interrupted` нь дотоод дахин оролдвол, буфер зургаас дахин зээлэгдэхгүй.

Буфергүй файлын хувьд `DirectBufWriter`-ийг хэрэглэнэ үү: пул бичигч `flush` үед нэг сектороос бага уртыг зөвхөн илгээж мэдэх.

### Зогсолтгүй файлын шилжүүлэг

`send_file` нь `AsDriverFile` ба `AsDriverSock`-ийг хүлээн авна, хоёр нь ижил драйвэрээс гарсан эсэхийг шалгаад, түвшний шилжүүлгийг эхлүүлэхийг давтана, хүссэн урт хүртлэг эсвэл файлын сүүлд очтол, бодит шилжүүлэгдсэн байтыг буцаана.

`send_file_fallback` нь зөвхөн `AsyncWriteRent` байх шилжүүлэгт зориулагдсан: 64KB-ээр буфер пулаас зургаас зээлж, унших үед бичих, зургаас бүрэн илгээлтийн дараа буцаана. Унших бүр тохирох мужийг хүссэн интервалд хасна, драйвэр интервалын гаднаас уншихгүй.

### Чөлөөт үйлдлүүд

`read` нь бүх файлаа унших, `write` нь бүх файлаа орлуулж, `metadata` нь замын мета өгөгдлийг унших, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir`, `read_dir` нь ижил нэртэй каталог үйлдлүүд, `list_file_li` нь зөвхөн каталог дорх дараалсан файлын нэвтрүүлэгийг буцаана.
