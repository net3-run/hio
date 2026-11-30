[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

שכבת מערכת הקבצים האסינכרונית של hio.

באמצעות פתיחה אחת, זוג העברות לפי הסטה ומגוון פעולות חופשיות, כיסוי מלא של כל דרישות מנוע האחסון מול הדסק: קריאה וכתיבה לפי הסטה, שלוש רמות קיבעון, שמירת מרחב, רמזי מטמון, יצירת תיקיות, שינוי שם ורשימת תוכן.

בכולה הממשק אין אף קומפילציה תנאית לפי מערכת הפעלה; אותה קריאה מתאימה הן להנעת סימולציית זיכרון והן להנעת backend של kqueue, io_uring ו־IOCP.

אפשרויות הפתיחה מקושרות ל־driver מסוים ומחזירות ישירות `File`. `File` מִיֵּשׂם את טרֶייט־ההשכרה לפי הסטה, ולכן עוזרים גנריים אינם צריכים לציין סוג driver ספציפי.

`DirectBufWriter` אספים פיסות קטנות באורך חופשי לסקטורים שלמים וכותבים לקובץ שנופק במצב ללא מאגר. `FileBufReader` ו־`FileBufWriter` שוהים בכל פעם רק בלוק אחד מבריכת המאגרים; ידית שנמסרה אינה תופסת עוד מאגר.

`send_file` מַתחיל העברה בקרֶנוֹ רק כאשר הקובץ והsocket שייכים ל־driver זהה; `send_file_fallback` מספק מעבר מבריכה ל־backends ללא sendfile.

לכל פרמטר מסלול יש סביב־חיים עצמאי. מסלול מקומי בעל סביב־חיים קצר ניתן להעברה ישירה לכל פעולה, ללא הארכת ההשאלה מה־driver.

## מאפיינים מרכזיים

- ה־driver הוא ההקשר: `OpenOpt::new(driver)` זוכר את ה־driver ו־`open` מחזיר ישירות `File`; `File` מִיֵּשׂם גם את `AsyncReadAtRent`, `AsyncWriteAtRent` וגם את `AsDriverFile`; קריאה לפי הסטה אינה מזזית את הסמן, וקוראים רבים יכולים לשתף ידית אחת.
- שלוש רמות סנכרון: `sync_data` מפריקה נתונים בלבד, `sync_barrier` מפריקה גם מטא־נתונים לדיסק, `sync_all` נכנסת עד מעבר למטמון־הכתיבה של ההתקן (ב־macOS – `F_FULLFSYNC`).
- הרכבה אוטומטית של סקטורים: `DirectBufWriter` מחזיקה פנימית מאגר ישר־סקטור; כשסקטור שלם נמלא, הוא נמגר לדיסק מיד. ב־`flush` הבלוק האחרון מושלים בהתאם ל־`FlushMode` – תיזון אפסים, או קריאה חוזרת של הסקטור המקורי לשמור על הבайтים הסופיים. אין הקצאות בזיכרון על המסלול החם.
- קריאה וכתיבה זורמת מבריכה: `FileBufReader` ו־`FileBufWriter` שוהים בלוקים מ־[BufPool](https://docs.rs/hio_buf) לפי ביקוש, ומחזירים אותם כשמאגים; ידיות במנוחה אינן תופסות זיכרון.
- העברה ללא העתקה בלי תלות־צולבת: `send_file` מציב מגבלות רק על `SendFileDriver`, `AsDriverFile` ו־`AsDriverSock`; מקיף תחילה שהקובץ והsocket מקורנים מאותו driver, ואז מסר ל־backend להפעיל `sendfile`, `SPLICE` או `TransmitFile`; החבילה איפא אינה תלויה באף פקגת פרוטוקול רשת.
- בעלות לינארית על הידית: `close` צורך את הידית וממתין לסגירה א-סינכרונית של הדריוור; הdestructor משחרר את הידית בצורה סנכרונית באשכול החוזר דרך `file_drop`, ללא אלוקים, וללא תלות במבציע.

## מבנה המודול

- `src/error.rs`: סניפי `FsError` – `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch`; כינוי־`Result` והמרה ל־`std::io::Error`.
- `src/opt.rs`: כונן שרשרת ל־`OpenOpt`, כולל קריאה/כתיבה, יצירה, יצירה בלעדית, קיצוץ, הצקה, כתיבה ישירה, ללא מטמון וסימני הרשאות.
- `src/file.rs`: פתיחה, העברות לפי הסטה, קריאה־מילוי וכתיבה־ריקון, סנכרון, קיצוץ, שמירה, רמז, מטא־נתונים וסגירה של `File`.
- `src/op.rs`: פונקציות חופשיות לקריאה וכתיבה של קובץ כולו ולניהול תיקיות, המקבלות driver ומסלול.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` ו־`FileBufWriter`.
- `src/send_file.rs`: `send_file` ו־`send_file_fallback`.
- `examples/fs_direct.rs`: הדגמה מלאה של כתיבה ללא מאגר של פריצות בגודל אי־זוגי, וקריאה חוזרת לאימות דרך קורא מבריכה.

## דוגמאות שימוש

דוגמת הרצה מלאה הבאה תואמת את `examples/fs_direct.rs`:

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

## ממשק

### פתיחה

כל שיטה ב־`OpenOpt` צורכת ומחזירה את הכונן; `open` שואל את הכונן להשלים את הפתיחה. `direct(true)` דורש מה־backend הפעלה נטיבית של העברה ללא מאגר; כאשר ההתקן אינו יכול להיענות, הפתיחה נכשלת מיד ולא חוזרת בשקט למטמון הדפים, ולכן ענף ה־fallback בצד הקורא תמיד נגיש.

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

`raw_opt` מוציא את `hio_trait::OpenOpt` הבסיסי; `driver` מוציא את ה־driver המוקשר.

### העברות לפי הסטה וניהול אחסון

`File::read_at` ו־`write_at` מַתחילים כל אחד העברה אחת ומחזירים את מספר הבайтים בפועל ואת המאגר. `read_exact_at` ו־`write_all_at` מתגלגלים פנימי, ומסררים בכל סיבוב רק את הקטע שעדיין לא עובד כרְאיה לאותו מאגר, ללא העתקת בایтים לאורכו.

`sync_data`, `sync_barrier`, `sync_all` — שלוש רמות הקפצה; `set_len` מקצר או מאריך, `allocate` מוריש מקום ללא הארכת הקובץ, `advise` מצביע על דפוס גישה, `stat` קורא מטא-נתונים, `close` צורך את הידית וממתין לשחרורה; הdestructor מחזיר בצורה סנכרונית דרך `file_drop`, ובשני המסלולים אין דליפת מזהה.

`File::open` פותח במצב קריאה־בלבד, `File::create` כותב ומקצץ, `File::from_raw` יורש ידית שכבר נפתחה על־ידי ה־backend.

### כתיבת סקטורים

`DirectBufWriter::new` משתמש בסקטורי 4KB; `with_sector` מקבל כל כוח של 2 הגדול או השווה ל־4KB; ערכים לא־חוקיים מחזירים `FsError::InvalidSectorSize`.

`write` מקבלת פרוסה באורך חופשי; כשסקטור שלם נמלא, הוא נמגר לדיסק מיד. `flush` משלים את הבלוק האחרון, ואז ניתן להמשיך לכתוב. `close` משלים, מקצץ לאורך הכתוב כדורש ומסגיר. בכישלון כתיבה, הסקטור נשמר זמנית פנימי; `write` או `flush` הבאים ינסו שוב קודם, והקורא אינו צריך להגיש שוב.

`flush_mode` בוחרת את שיטת ההשלמה: `FlushMode::ZeroPad` מעשה תיזון אפסים בלבד; `FlushMode::ReadModifyWrite` קורא קודם את הסקטור המקורי ומשמר בایтים שנספרו אחרי הסיום הלוגי. `sync_on_flush` מגירה כל נפיקה לעבור דרך מטמון־הכתיבה של ההתקן. `exact_len` הופכת את אורך הקובץ לשווה לאורך הכתיבה הלוגית, ומתפקד רק תחת תיזון אפסים – קריאה־שינוי־כתיבה נועדה בדיוק לשמור על זנב הסקטור.

### קריאה וכתיבה זורמת מבריכה

`FileBufReader::new` משתמש בבלוקי 64KB; `with_class` מצביע `SizeClass`. `fill_buf` שואל את החלון הנוכחי, `consume` מחזיר את הקדמה, `read` ו־`read_exact` מַעתיקים ישירות לפרוסה של הקורא. כשהחלון מתרוקן, המאגר נמסר מיד; `release_idle` מחזיר גם את החלון שלא נקרא לבריכת המאגרים, ומחזיר את הסטה של הקובץ לצד הבайтים שלא נקראו, כך שקריאה הבאה תאסוף אותם שוב.

`FileBufWriter::new` ו־`with_class` בעלי אותו שימוש. `write_all` שומר בایтים בבלוקי הבריכה; כשמתמלא, נפרק. `flush` נפרק את השאר ומחזיר את המאגר. קריאה־קצרה ממשיכה מהסטה שבה נעצרה; `Interrupted` מתחדש פנימי, ובלוקי המאגר אינם נשאלים שוב.

לקבצים ללא מאגר יש לשלב `DirectBufWriter`: כותב מבריכה עשוי להנפיק ב־`flush` אורך הקטן מסקטור שלם.

### העברת קבצים ללא העתקה

`send_file` מקבלת `AsDriverFile` ו־`AsDriverSock`; לאחר אימות ששניהם שייכים לאותו driver, היא מתגלגלת בהעברות בקרֶנוֹ עד להגעת האורך המבוקש או לסוף הקובץ, ומחזירה את מספר הבайтים שהועברו בפועל.

`send_file_fallback` מיועדת להעברות עם `AsyncWriteRent` בלבד: שואלת בלוקים מבריכת המאגרים בגודל 64KB, קוראת ומיד כותבת, ומחזירה את הבלוק לאחר כל נפיקה. הטווח הכתיבתי של כל קריאה נמצר לרצף המבוקש, וה־driver אינו קורא מחוץ לרצף.

### פעולות חופשיות

`read` קורא את הקובץ כולו, `write` כותב מחדש את הקובץ כולו, `metadata` קורא מטא־נתונים של המסלול; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` ו־`read_dir` תואמים לפעולות תיקיות באותו שם; `list_file_li` רומז רק את שמות הקבצים הרגילים תחת התיקיה.
