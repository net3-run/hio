[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

طبقة نظام الملفات غير المتزامِن في hio.

تُغطي بفتحٍ واحدٍ ونقَلَين ثابتَي الموقع ومجموعةٍ من العمليات الحرة جميعَ متطلبات محرِّك التخزين من القرص: القراءة والكتابة بإزاحة، ثلاث درجات من التثبيت، حجز المساحة، تلميحات التخزين المؤقّت، إنشاء المجلدات، إعادة التسمية، والتعداد.

لا تتضمن واجهة البرنامج بأكملها أيَّ تجميعٍ شرطيٍّ للنظام التشغيل؛ فالنَّداء الواحد نفسه يقود المحاكاة في الذاكرة كما يقود مُحرِّكات الخلفية kqueue وio_uring وIOCP.

خيارات الفتح مرتبطة بمحرِّكٍ معيّن، وتُرجع `File` مباشرة. تطبّق `File` سمة الإيجار الثابت الموقع، فلا يحتاج المساعد العام إلى تحديد نوع المحرِّك على وجه الدقة.

يجمّع `DirectBufWriter` شذرات قصيرة بأيِّ طولٍ في قطاعٍ كامل، ويكتب في الملف المفتوح بغير تخزينٍ مؤقّت. يستعير `FileBufReader` و`FileBufWriter` كتلةً واحدة فقط من حوض التخزين المؤقّت في كلِّ مرة، فلا تشغل المؤشّرات المتوقّفة عن الاستخدام مساحةً في التخزين المؤقّت.

لا يُطلق `send_file` النقل في النواة إلّا عندما ينتمي الملف والجراب إلى محرِّكٍ واحد؛ ويوفّر `send_file_fallback` مُرورًا مُجمَّعًا للمُحرِّكات الخلفية التي لا تملك sendfile.

تمتلك جميع معاملات المسارات دورة حياة مستقلة. يمكن تمرير مسارٍ محليٍّ بعمرٍ قصير إلى أيِّ عملية مباشرةً دون الحاجة إلى تمديد استعارة المحرِّك.

## أبرز المزايا

- المحرِّك هو السياق: يتذكّر `OpenOpt::new(driver)` المحرِّك، وتُرجع `open` كائن `File` مباشرة؛ وتطبّق `File` في آنٍ واحد `AsyncReadAtRent` و`AsyncWriteAtRent` و`AsDriverFile`، حيث لا تُقدّم القراءة بالإزاحة المؤشّر، فيستطيع قُرّاء متعدّدون تقاسم المؤشّر نفسه.
- ثلاث درجات للمزامنة: `sync_data` يُغسِل البيانات فقط، `sync_barrier` يُثبّت البيانات مع البيانات الوصفية على القرص، و`sync_all` يصل إلى ما بعد ذاكرة التخزين المؤقّت للكتابة في الجهاز (أي `F_FULLFSYNC` على macOS).
- تجميع تلقائي للقطاعات: يحتفظ `DirectBufWriter` داخليًّا بكتلة تخزينٍ مؤقّت محاذاة للقطاع؛ وعند امتلاء القطاع يُثبَّت فورًا، وتُكمَّل الكتلة الأخيرة عند `flush` وفق `FlushMode`—تعبئةٌ بالصفــر، أو إعادةُ قراءة القطاع الأصلي للحفاظ على بايتاته الخلفية. لا يوجد تخصيصٌ من الكومة في المسار الساخن.
- قراءة وكتابة مُجرّاة مُجمَّعة: يستعير `FileBufReader` و`FileBufWriter` الكتل من [BufPool](https://docs.rs/hio_buf) عند الطلب، ويُعيدها فور تفريغها، ولا تشغل المؤشّرات الخاملة ذاكرة.
- نقلٌ بدون نسخٍ وبدون اعتماد متقاطع: تُقيَّد `send_file` بـ `SendFileDriver` و`AsDriverFile` و`AsDriverSock` فقط؛ فتتحقّق أولًا من أن الملف والجراب من محرِّكٍ واحد، ثم تُمرّرهما للمحرِّك الخلفي ليطلق `sendfile` أو `SPLICE` أو `TransmitFile`؛ ولذا لا تعتمد هذه الحزمة على أيِّ حزمة بروتوكول شبكي.
- الملكية الخطية للمقبض: `close` تستهلك المقبض وتنتظر إغلاق السائق غير المتزامن؛ بينما يُحرَّر المقبض عند التدمير عبر `file_drop` بشكل متزامن على خيط الاستدعاء، بدون تخصيص، ولا يعتمد على المنفِّذ.

## بنية الحزم

- `src/error.rs`: فروع `FsError`—`Io` و`Closed` و`InvalidSectorSize` و`DriverMismatch`—واسم `Result` المعرَّف وتحويله إلى `std::io::Error`.
- `src/opt.rs`: مُنشئ سلسليّ لـ `OpenOpt`، يغطّي القراءة والكتابة، الإنشاء، الإنشاء الحصري، القصّ، الإضافة، الكتابة المباشرة، الإعفاء من التخزين المؤقّت، وبتات الصلاحيات.
- `src/file.rs`: فتح `File`، النقل الثابت الموقع، القراءة المملوءة والكتابة المفرَّغة، المزامنة، القصّ، الحجز، التلميحات، البيانات الوصفية، والإغلاق.
- `src/op.rs`: دوال حرة لقراءة وكتابة الملف كاملًا وإدارة المجلدات، تستقبل المحرِّك والمسار.
- `src/buf_io.rs`: `DirectBufWriter` و`FlushMode` و`FileBufReader` و`FileBufWriter`.
- `src/send_file.rs`: `send_file` و`send_file_fallback`.
- `examples/fs_direct.rs`: عرضٌ شامل لكتابة شذرات ذات أحجامٍ فردية بغير تخزينٍ مؤقّت، ثم قراءتها للتحقّق عبر القارئ المُجمَّع.

## مثال الاستخدام

المثال التام القابل للتشغيل أدناه يُقابل `examples/fs_direct.rs`:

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

## الواجهة

### الفتح

كلُّ طريقةٍ في `OpenOpt` تستهلك المُنشئ وتُرجعه، و`open` تستعير المُنشئ لإتمام الفتح. تطلب `direct(true)` من المحرِّك الخلفي تفعيل النقل غير المخزَّن مؤقّتًا على مستوى النظام؛ فإذا عجز الجهاز عن الوفاء، يفشل الفتح مباشرةً بدلًا من التراجع صامتًا إلى ذاكرة التخزين المؤقّت للصفحات، فيبقى مسار التراجع لدى المستدعي دائمًا قابلاً للبلوغ.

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

تُستخرج `raw_opt` كائن `hio_trait::OpenOpt` الأساسي، وتُستخرج `driver` المحرِّك المرتبط.

### النقل الثابت الموقع وإدارة التخزين

يُطلق كلٌّ من `File::read_at` و`write_at` عملية نقلٍ واحدة، ويُرجعان عدد البايتات الفعلية والتخزين المؤقّت. يعمل `read_exact_at` و`write_all_at` في حلقةٍ داخلية، حيث لا يُمرَّر في كلِّ تمريرة إلّا الجزء غير المعالَج بعد إلى عرضٍ على نفس التخزين المؤقّت، دون أيِّ نسخٍ للبايتات طوال العملية.

`sync_data` و`sync_barrier` و`sync_all` تقابل ثلاث مراتب من الاستمرارية؛ `set_len` تقصّ أو تمدّد، `allocate` تحجز مساحة دون إطالة الملف، `advise` تُفيد بنمط الوصول، `stat` تقرأ البيانات الوصفية، `close` تستهلك المقبض وتنتظر تحريره؛ بينما يُعاد المقبض عند التدمير عبر `file_drop` بشكل متزامن، ولا تسرّب المسارّتان أي مُعرِّف.

تفتح `File::open` للقراءة فقط، وتكتب `File::create` وتُقصّ، وتُسلّم `File::from_raw` المؤشّر المفتوح مسبقًا لدى المحرِّك الخلفي.

### كتابة القطاع

يستخدم `DirectBufWriter::new` قطاعًا بحجم 4KB، ويقبل `with_sector` أيَّ قوةٍ لعدد 2 لا تقلّ عن 4KB، وتُرجع القيمة غير الصالحة `FsError::InvalidSectorSize`.

تقبل `write` شذرةً بأيِّ طول، وعند امتلاء القطاع يُثبَّت فورًا؛ وتُكمّل `flush` الكتلة الأخيرة ثمّ يمكن مواصلة الكتابة؛ وتُكمّل `close` وتُقصّ عند الحاجة إلى طول الكتابة ثمّ تُغلق. عند فشل الكتابة، يبقى القطاع محفوظًا مؤقّتًا داخليًّا، فتعيد `write` أو `flush` التالية المحاولة أولًا، فلا يحتاج المستدعي إلى إعادة الإرسال.

تختار `flush_mode` طريقة الإكمال: `FlushMode::ZeroPad` تعبئ بالصفــر فقط، أمّا `FlushMode::ReadModifyWrite` فتقرأ القطاع الأصلي أولًا للحفاظ على البايتات المخزّنة بعد نهاية الكتابة المنطقية. تجعل `sync_on_flush` كلَّ تثبيتٍ يصل إلى ذاكرة التخزين المؤقّت للكتابة في الجهاز. تجعل `exact_len` طول الملف يساوي طول الكتابة المنطقية، ولا تُفعَّل إلّا مع التعبئة بالصفــر—فإنّ القراءة-التعديل-الكتابة تهدف بالأساس إلى حفظ نهاية القطاع.

### قراءة وكتابة مُجرّاة مُجمَّعة

يستخدم `FileBufReader::new` كتلًا بحجم 64KB، وتُحدّد `with_class` نوع `SizeClass`. يستعير `fill_buf` النافذة الحالية، وتُعيد `consume` الجزء المُستهلك، وتنسخ `read` و`read_exact` مباشرةً في شذرة المستدعي. عند تفريغ النافذة تُعاد الكتلة فورًا؛ وتُعيد `release_idle` النافذة غير المفروغة أيضًا إلى حوض التخزين المؤقّت، وتُرجع إزاحة الملف إلى البايتات غير المقروءة، فيُعاد قراءتها في المرة التالية.

استخدام `FileBufWriter::new` و`with_class` مطابق. تُجمّع `write_all` البايتات مؤقّتًا في كتل الحوض، وتُقدِمها عند امتلائها؛ وتُقدّم `flush` البايتات المتبقّية وتُعيد التخزين المؤقّت. تُستأنف القراءة القصيرة من الإزاحة التي توقّف عندها، وتُعاد محاولة `Interrupted` داخليًّا، فلا يُستعير كتلة التخزين المؤقّت من جديد.

يُستحسن إقران الملفات غير المخزّنة مؤقّتًا مع `DirectBufWriter`: فقد تُقدِم الكاتبة المُجمَّعة عند `flush` طولًا أقلّ من قطاعٍ واحد.

### نقل الملفات بدون نسخ

تقبل `send_file` كائن `AsDriverFile` وكائن `AsDriverSock`، فتتحقّق من انتمائهما إلى محرِّكٍ واحد ثمّ تُطلق النقل في النواة في حلقةٍ حتى بلوغ الطول المطلوب أو الوصول إلى نهاية الملف، وتُرجع عدد البايتات المنقولة فعليًّا.

تستهدف `send_file_fallback` النقل الذي يملك `AsyncWriteRent` فقط: تستعير كتلًا بحجم 64KB من حوض التخزين المؤقّت، تُقرأ وتُكتب فورًا، وتُعاد الكتلة بعد كلِّ تقديم. يضيق نطاق الكتابة القابل للقراءة في كلِّ مرّة إلى المدى المطلوب، فلا يقرأ المحرِّك خارج المدى.

### العمليات الحرة

تقرأ `read` الملف كاملًا، وتُغني `write` الملف كاملًا، وتقرأ `metadata` بيانات المسار الوصفية، وتقابل `create_dir` و`create_dir_all` و`remove_file` و`remove_dir` و`rename` و`sync_dir` و`read_dir` عمليات المجلدات بنفس الأسماء، وتُرجع `list_file_li` أسماء الملفات الاعتيادية في المجلد فقط.
