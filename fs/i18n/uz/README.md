# hio_fs

hio ning asinxron fayl tizimi qatlami.

U bitta ochish, bir juft joyga asoslangan uzatish va bir guruh erkin amallar orqali saqlash dvijiki diskga qoʻyiladigan barcha talablarni qamrab oladi: ofset boʻyicha oʻqish-yozish, uch bosqichli barqarorlik, joy ajratish, kesh maslahatlari, katalog yaratish, ismni oʻzgartirish va roʻyxat.

Butun interfeysda operatsion tizimga bogʻliq sharoitli kompilyatsiya yoʻq; bir xil chaqiruv xotira modelirlovini ham, kqueue, io_uring va IOCP drayverlarini ham boshqara oladi.

Ochish parametrlari maʼlum bir drayverga bogʻlanadi va toʻgʻridan-toʻgʻri `File` qaytaradi. `File` joyga asoslangan ijarasiya xususiyatini amalda; umumiy yordamchilar aniq drayver turini koʻrsatish shart emas.

`DirectBufWriter` ixtiyoriy uzunlikdagi kichik toʻplamlarni butun sektorga jamlab, bufersiz rejimda ochilgan faylga yozadi. `FileBufReader` va `FileBufWriter` har safar faqat bufer kolleksiyasidan bir blok oladi; dastak faol boʻlmasa bufer band boʻlmaydi.

`send_file` faqat fayl va soket bitta drayverga tegishli boʻlganda yadro uzatishini boshlaydi; `send_file_fallback` sendfile boʻlmagan drayverlar uchun kolleksiyalangan oʻtkazish taʼminlaydi.

Barcha yoʻl parametrlari mustaqil hayot davriga ega. Qisqa umrli mahalliy yoʻlni istalgan amalga toʻgʻridan-toʻgʻri berish mumkin, drayver ijarasini uzaytirish shart emas.

## Samaradorlikni baholash

${ ./bench.md }

## Asosiy xususiyatlar

- Drayver — kontekst: `OpenOpt::new(driver)` drayverni eslab qoladi, `open` toʻgʻridan-toʻgʻri `File` qaytaradi; `File` bir vaqtda `AsyncReadAtRent`, `AsyncWriteAtRent` va `AsDriverFile` ni amalda; ofset boʻyicha oʻqish kursorini ilgari silkitmaydi, bir necha oʻquvchi bitta dastakni ulashishi mumkin.
- Uch bosqichli sinxronizatsiya: `sync_data` faqat maʼlumotlarni tozalaydi, `sync_barrier` metamaʼlumotni ham diskka yozadi, `sync_all` qurilma yozish keshigacha oʻtadi (macOS da bu `F_FULLFSYNC`).
- Avtomatik sektor jamlash: `DirectBufWriter` ichida sektor moslashtirilgan bufferni ushlab turadi, butun sektor toʻlganda darhol diskka yozadi; `flush` `FlushMode` ga qarab soʻnggi blokni toʻldiradi — nol bilan toʻldirish yoki asl sektorni qayta oʻqib uning dumi baytlarini saqlash. Issiq yoʻlda toʻplam ajratish yoʻq.
- Kuzovli oqimli o'qish-yozish: `FileBufReader` va `FileBufWriter` [BufPool](https://docs.rs/hio_buf) dan talabga qarab bloklarni ajratadi, bo'shatilganda qaytaradi, foydalanilmayotgan eshiklar xotirani band etmaydi.
- Kesishuvga bogʻliqliksiz nol qoʻshish: `send_file` faqat `SendFileDriver`, `AsDriverFile` va `AsDriverSock` ni cheklaydi; avval fayl va soket bitta drayverdan kelishini tekshiradi, soʻng drayverga `sendfile`, `SPLICE` yoki `TransmitFile` ni ishga tushishni topshiradi; shu sababdan bu paket hech qanday tarmoq protokol paketiga bogʻliq emas.
- Boshqaruvi chiziqli mulkiyati: `close` boshqaruvni iste'mol qilib, driverning asinxron yopishini kutadi; destruktor esa `file_drop` orqali chaqiruvchi oqimda boshqaruvni sinkron ravishda erkin qiladi, nol ajratish, ijrochi toʻgariga ham tayanmaydi.

## Fayl joylashtirilishi

- `src/error.rs`: `FsError` ning `Io`, `InvalidSectorSize`, `DriverMismatch` tarmoqlari, `Result` aliasi va `std::io::Error` ga o'tkazish.
- `src/opt.rs`: `OpenOpt` zanjirli quruvchi; oʻqish-yozish, yaratish, eksklyuziv yaratish, kesish, qoʻshish, toʻgʻridan-toʻgʻri yozish, keshsiz va ruxsat bitlarini qamrab oladi.
- `src/file.rs`: `File` ning ochish, joyga asoslangan uzatish, toʻldirish oʻqish va boʻshatish yozish, sinxronizatsiya, kesish, ajratish, maslahat, metamaʼlumot va yopish.
- `src/op.rs`: Butun faylni oʻqish-yozish va katalog boshqaruvi uchun erkin funksiyalar; drayver va yoʻl qabul qiladi.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` va `FileBufWriter`, umumiy uzilish qayta urinish va vaqtincha saqlash sikli.
- `src/watch.rs`: `FileWatch`, katalog kuzatishini yagona fayl nomiga qisqartiradi.
- `src/send_file.rs`: `send_file` va `send_file_fallback`.
- `examples/fs_direct.rs`: Bufersiz rejimda toq sonli toʻplamlarni yozish, soʻng kolleksiyalangan oʻquvchi orqali qayta oʻqib tekshirishning toʻliq demoʻsi.

## Ishlatish va interfeys

Quyidagi toʻliq ishlaydigan misol `examples/fs_direct.rs` ga mos keladi:

```rust
//! Sektor tenglashtirilgan yozuvchi orqali toq sonli uzunlikdagi qisqalar bufferlanmagan faylga yoziladi, so'ng kuzovli o'quvchi orqali qayta o'qiladi.
//!
//! Simulyatsiya qilingan backend butun namunani xotirada saqlaydi, shuning uchun haqiqiy deskriptorlarga tegmasdan istalgan muhitda ishga tushirish mumkin. Har bir future ni
//! pastdagi kichik sikl boshqaradi, ijrochi crate shart emas.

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

/// Yozuvchiga beriladigan qisqa o'lchamlari, hammasi sektorga moslashtirilmagan.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Namuna yoziladigan katalog.
const DIR: &str = "/demo";

/// Sikl qadamlari oralig'ida `fut` ni poll qilish, u yakunlan guningacha boshqarish.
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
  // Backend qo'llab-quvvatlashni e'lon qilgunga qadar, simulyatsiya qilingan backend bufferlanmagan ochishni rad etadi.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Ixtiyoriy uzunlikdagi qisqalar, oqimli qilib to'liq sektorlar bilan tushlanadi.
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
  // Oxirgi sektorning nol to'ldirishini mantiqiy uzunlikka qaytarib kesish.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Bir kuzov bloki orqali qayta o'qish, aynan shu baytlarni beradi.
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

## Interfeys

### Ochish

`OpenOpt` ning har bir usuli quruvchini isteʼmol qilib qaytaradi, `open` quruvchidan ijaraga olib ochishni tugatadi. `direct(true)` drayverdan bufersiz uzatishni asl rejimda yoqishni talab qiladi; qurilma bu talabni bajara olmasa ochish toʻgʻridan-toʻgʻri xato beradi, jim qilib sahifa keshiga qaytmaydi, shuning uchun chaqiruvchi tomondagi pasaytirish tarmogʻi doim erishiladigan boʻladi.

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

`raw_opt` pastdagi `hio_trait::OpenOpt` ni oladi, `driver` bog'langan driverni oladi.

### Joyga asoslangan uzatish va saqlash boshqaruvi

`File::read_at` va `write_at` har birida bitta uzatishni boshlaydi, haqiqiy baytlar soni va bufferni qaytaradi. `read_exact_at` va `write_all_at` ichki siklda ishlaydi; har safar faqat hali ishlamagan qismani bir xil bufferning koʻrinishiga beradi, butun jarayonda baytlarni koʻchirmaydi.

`sync_data`, `sync_barrier`, `sync_all` uch bosqichli doimiylikka mos keladi; `set_len` qisqartiradi yoki kengaytiradi, `allocate` fazani ajratadi, lekin faylni uzaytmaydi, `advise` kirish rejimini koʻrsatadi, `stat` meta ma'lumotni o'qiydi, `close` boshqaruvni iste'mol qilib, erkin qilinishni kutadi; destruktor esa `file_drop` orqali sinkron ravishda qaytaradi, ikkala yo'l ham deskriptorni yo'qotmaydi.

`File::open` faqat oʻqish rejimida ochadi, `File::create` yozadi va kesadi, `File::from_raw` drayver tomonidan allaqachon ochilgan dastakni qabul qiladi.

### Sektorga yozish

`DirectBufWriter::new` 4KB sektor ishlatadi; `with_sector` 4KB dan kichik boʻlmasligi shart boʻlgan istalgan 2 darajasini qabul qiladi, notoʻgʻri qiymat `FsError::InvalidSectorSize` qaytaradi.

`write` ixtiyoriy uzunlikdagi toʻplamlarni qabul qiladi; butun sektor toʻlganda darhol diskka yozadi. `flush` soʻnggi blokni toʻldiradi, keyin ham yozishni davom ettirish mumkin; `close` toʻldiradi, kerak boʻlsa yozilgan uzunlikka kesadi va yopadi. Yozish xatoga uchraganda bu sektor ichki holatda vaqtincha saqlanadi; keyingi `write` yoki `flush` avval qayta urinish qiladi, chaqiruvchi qayta yuborish shart emas.

`flush_mode` toʻldirish usulini tanlaydi: `FlushMode::ZeroPad` faqat nol bilan toʻldiradi; `FlushMode::ReadModifyWrite` avval asl sektorni qayta oʻqib, mantiqiy oxiridan keyingi mavjud baytlarni saqlaydi. `sync_on_flush` har bir diskka yozishni qurilma yozish keshigacha oʻtkazadi. `exact_len` fayl uzunligini mantiqiy yozish uzunligiga teng qilib qoʻyadi; faqat nol toʻldirishda ishlaydi — oʻqish-oʻzgartirish-yozish aynan sektor dumini saqlash uchun.

### Kolleksiyalangan oqim oʻqish-yozish

`FileBufReader::new` 64KB bloklarni ishlatadi; `with_class` `SizeClass` ni belgilaydi. `fill_buf` joriy oynani beradi, `consume` old qismini qaytaradi, `read` va `read_exact` toʻgʻridan-toʻgʻri chaqiruvchi toʻplamiga nusxalaydi. Oyna boʻshaganda bufer darhol qaytariladi; `release_idle` hali toʻliq oʻqilmagan oynani ham bufer kolleksiyasiga qaytaradi va fayl ofsetini oʻqilmagan baytlarga qaytaradi; keyingi oʻqish ularni qayta oladi.

`FileBufWriter::new` va `with_class` ishlash usuli bir xil. `write_all` baytlarni kolleksiya bloklariga vaqtincha saqlaydi; toʻlganda yuboradi. `flush` qolgan baytlarni yuborib bufferni qaytaradi. Qisqa oʻqish toʻxtagan ofsetdan davom etadi; `Interrupted` ichki qatlamda qayta urinish qilinadi, bufer bloklari shu sababdan qayta olinmaydi.

Bufersiz fayllar uchun `DirectBufWriter` ni ishlatish tavsiya etiladi: kolleksiyalangan yozuvchi `flush` da bir sektordan kam uzunlikni yuborishi mumkin.

### Nol qoʻshish bilan fayl uzatish

`send_file` `AsDriverFile` va `AsDriverSock` ni qabul qiladi; ikkalasi bitta drayverga tegishligini tekshirgach siklda yadro uzatishini boshlaydi, soʻralgan uzunlik yetkazilguncha yoki fayl oxiriga kelguncha; haqiqiy uzatilgan baytlar sonini qaytaradi.

`send_file_fallback` faqat `AsyncWriteRent` ga ega uzatishlar uchun: 64KB da bufer kolleksiyasidan blok oladi, oʻqib chiqadi; blok har yuborishdan keyin qaytariladi. Har oʻqishdagi yozilishi mumkin interval soʻrov oraligʻiga toraytiriladi; drayver oralictan tashqariga oʻqimaydi.

### Erkin amallar

`read` butun faylni oʻqiydi, `write` butun faylni yopib yozadi, `metadata` yoʻl metamaʼlumotini oʻqiydi; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` va `read_dir` bir nomli katalog amallariga mos; `list_file_li` katalog ostidagi oddiy fayllar nomlarini qaytaradi.

## Samaradorlikni baholash tafsilotlari

${ ./bench/detail.md }
