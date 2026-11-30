[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

hio-ի համաժամանակային ֆայլերի համակարգի շերտը։

Մեկ բացումով, զույգ նշված դիրքի փոխանցումներով և ազատ գործողությունների խմբով՝ այն ընդգրկում է պահարանի շարժիչի դիսկային բոլոր պահանջները. ըստ շեղման կարդալ-գրել, երեք մակարդակի մշտականացում, տարածքի նախագրավորում, կեստի ցուցումներ, տեղեկատեղի ստեղծում, վերանվանում և ցանկացնում։

Արդիականացման ամբողջական ինտերֆեյսում ՕՀ-ի պայմանական բարդման տարբերակներ չկան. նույն հրավերը կարող է ակտիվացնել և՛ հիշողության էմուլյացիա, և՛ kqueue, io_uring և IOCP հետին հատվածներ։

Բացման պարամետրերը կապված են որոշակի շարժիչի հետ և ուղղակի վերադարձնում են `File`-ը։ `File`-ը իրականացնում է նշված դիրքի վարձքի հատկությունը, ընդհանուր օգնականները չեն պարտադրվում նշել կոնկրետ շարժիչի տեսակը։

`DirectBufWriter`-ը ցանկացած երկարությամբ փոքր հատվածները հավաքում ամբողջական ոլորտի մեջ և գրում ոչ կեստավոր ձևով բացված ֆայլին։ `FileBufReader`-ը և `FileBufWriter`-ը ամեն անգամ փորձանքների հավաքարանից վարձում են միայն մեկ փորձանք, ձեռոցի կասեցված օգտագործման դեպքում չեն զբաղեցնում փորձանքը։

`send_file`-ը ծավալի փոխանցում ակտիվացնում է միայն այն դեպքում, երբ ֆայլն ու սոկետը մեկ շարժիչին են պատկանում, `send_file_fallback`-ը sendfile-ի չունեցող հետին հատվածների համար ապահովում է հավաքարանային միջնադիր։

Բոլոր ուղիների պարամետրերն ունեն անկախ կենսացիկլեր։ Կարճ կենսացիկլով տեղական ուղին ուղղակի հանձնվում է ցանկացած գործողությանը, շարժիչի վարձքը երկարացնելու անհրաժեշտություն չկա։

## Կարևորագույն առանձնահատկություններ

- Շարժիչը համատեքստ է. `OpenOpt::new(driver)`-ը հիշում է շարժիչը, `open`-ը ուղղակի վերադարձնում է `File`-ը։ `File`-ը միաժամանակ իրականացնում է `AsyncReadAtRent`, `AsyncWriteAtRent` և `AsDriverFile`, ըստ շեղման կարդալը չի տեղաշարժում կուրսորը, բազմաթիվ կարողացողները կարող են կիսել նույն ձեռոցը։
- Երեք մակարդակի համաժամեցում. `sync_data`-ը թարմացնում է միայն տվյալները, `sync_barrier`-ը մետատվյալների հետ միասին ինքնաթարմացնում է դիսկում, `sync_all`-ը հասնում է սարքի գրող կեստից ավել (macOS-ում՝ `F_FULLFSYNC`-ը)։
- Ոլորտների ավտոմատ հավաքում. `DirectBufWriter`-ը ներսում պահում է ոլորտային հավասարեցված փորձանք, ամբողջական ոլորտը լիքը գրված անհապճեռ ինքնաթարմացվում է դիսկում, `flush`-ի ժամանակ վերջին փորձանքը `FlushMode`-ի համաձայն լրացվում է. զրոյով լցում կամ նախնական ոլորտի հետ կարդում՝ պահպանելով վերջին բայթերը։ Տաք ուղիներում խմբավորման նշանակումներ չկան։
- Հավաքարանային հոսքային կարդալ-գրել. `FileBufReader`-ը և `FileBufWriter`-ը [BufPool](https://docs.rs/hio_buf)-ից ըստ անհրաժեշտության վարձում են փորձանքներ, դատարկ դրսևած անհապճեռ վերադարձվում են, անգործ ձեռոցները հիշողություն չեն զբաղեցնում։
- Առանց փոխակապակցված կախվածությունների զրո փոխանցում. `send_file`-ը սահմանափակում է միայն `SendFileDriver`, `AsDriverFile` և `AsDriverSock`-ը, նախ ստուգում է, որ ֆայլն ու սոկետը մեկ շարժիչից են, ապա հանձնում է հետին հատվածին՝ ակտիվացնելու համար `sendfile`, `SPLICE` կամ `TransmitFile`. Այս հաշվողը հետևաբար ցանկացած ցանցային փոխպայմանական հաշվողից անկախ է։
- Համքարի գծային սեփականություն՝ `close`-ը ծխում է համքարը և սպասում է ցեղիչի ասինխրոն փակմանը։ Ավերիչը `file_drop`-ի միջոցով համաժամանակային ազատում է համքարը կանչող թռեդում, զրեռ ալոկացիա, չի կախվում կատարողից։

## Մոդուլների կառուցվածք

- `src/error.rs`՝ `FsError`-ի `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` ճյուղերը, `Result` կեղծանունը և `std::io::Error`-ի փոխարկումը։
- `src/opt.rs`՝ `OpenOpt` շղթայական կառուցիչ, ընդգրկում է կարդալ-գրել, ստեղծում, բացառիկ ստեղծում, կտրում, ապադրոշում, ուղղակի գրում, անկեստ և իրավունքների բիթեր։
- `src/file.rs`՝ `File`-ի բացում, նշված դիրքի փոխանցումներ, լցնող կարդալ և դատարկող գրում, համաժամեցում, կտրում, նախագրավորում, ցուցումներ, մետատվյալներ և փակում։
- `src/op.rs`՝ ամբողջ ֆայլի կարդալ-գրելի և տեղեկատեղների կառավարման ազատ ֆունկցիաներ, ընդունում են շարժիչ և ուղի։
- `src/buf_io.rs`՝ `DirectBufWriter`, `FlushMode`, `FileBufReader` և `FileBufWriter`։
- `src/send_file.rs`՝ `send_file` և `send_file_fallback`։
- `examples/fs_direct.rs`՝ ոչ կեստավոր գրման անհավասար փոքր հատվածներով, հետո հավաքարանային կարողի միջոցով հետ կարդալով ստուգման ամբողջական նշանավորում։

## Օգտագործման օրինակ

Ստորև բերված ամբողջական, իրականացվող օրինակը համապատասխանում է `examples/fs_direct.rs`-ին՝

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

## Ինտերֆեյս

### Բացում

`OpenOpt`-ի յուրաքանչյուր մեթոդը սպառում և վերադարձնում է կառուցիչը, `open`-ը վարձում է կառուցիչը՝ բացումն ավարտելու համար։ `direct(true)`-ը պահանջում է, որ հետին հատվածը բնօրինակ ապակեստավոր փոխանցում ակտիվացնի. սարքը չի կարողանում բավարարելիս բացումը ուղղակի ձախողվում է, թաքուն կերպով էջային կեստ չի վերադարվում, զանգողի Փոխարինման ճյուղը հետևաբար միշտ հասանելի է։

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

`raw_opt`-ը հանում է ներքին `hio_trait::OpenOpt`-ը, `driver`-ը հանում է կապված շարժիչը։

### Նշված դիրքի փոխանցումներ և պահարանի կառավարում

`File::read_at`-ը և `write_at`-ը յուրաքանչյուրը իրականացնում են մեկ փոխանցում, վերադարձնում իրական բայթերի քանակն ու փորձանքը։ `read_exact_at`-ը և `write_all_at`-ը ներսում ցիկլում են, ամեն անգամ միայն չմշակված հատվածը հանձնում են նույն փորձանքի տեսքին, ընթացքում բայթերը չեն բազմապատկվում։

`sync_data`-ը, `sync_barrier`-ը, `sync_all`-ը համապատասխանում են պահոցման երեք աստիճանների։ `set_len`-ը կրճտում կամ ընդարձակում է, `allocate`-ը պահուստ է ապահովում, առանց ընդարձակելու ֆայլը, `advise`-ը խորհուրդ է տալիս հասանելիության ռեժիմի մասին, `stat`-ը կարդում է մետախտվություն, `close`-ը ծխում է համքարը և սպասում ազատմանը։ Ավերիչը `file_drop`-ի միջոցով համաժամանակային վերադարձնում է, երկու ուղիներն էլ դեսկրիպտոր չեն թողնում։

`File::open`-ը բացում է միայն կարդալու ռեժիմով, `File::create`-ը գրում է և կտրում, `File::from_raw`-ը ընդունում է հետին հատվածի արդեն բաց ձեռոցը։

### Ոլորտային գրում

`DirectBufWriter::new`-ը օգտագործում է 4KB ոլորտ, `with_sector`-ը ընդունում է 2-ի ցանկացած աստիճան, որը փոքր չէ 4KB-ից, անվավեր արժեքը վերադարձնում է `FsError::InvalidSectorSize`։

`write`-ը ընդունում է ցանկացած երկարության հատված, ամբողջական ոլորտը լիքը գրված անհապճեռ ինքնաթարմացվում է դիսկում. `flush`-ը լրացնում է վերջին փորձանքը, հետո կարող է շարունակել գրել. `close`-ը լրացնում, անհրաժեշտության դեպքում կտրում գրված երկարությանը և փակում։ Գրման ձախողման դեպքում այդ ոլորտը շարունակում է ներսում պահվել, հաջորդ `write`-ը կամ `flush`-ը նախ նորից փորձում է, զանգողը կրկին ուղարկելու անհրաժեշտություն չկա։

`flush_mode`-ը ընտրում է լրացման եղանակը. `FlushMode::ZeroPad`-ը միայն զրոյով լցում է, `FlushMode::ReadModifyWrite`-ը նախ հետ կարդում է նախնական ոլորտը, պահպանելով իմաստական վերջնակից հետո արդեն պահված բայթերը։ `sync_on_flush`-ը ամեն ինքնաթարմացում սարքի գրող կեստի միջոցով է։ `exact_len`-ը ֆայլի երկարությունը հավասարում է իմաստական գրված երկարությանը, գործառիվ է միայն զրոյի լցման դեպքում. կարդալ-փոխել-գրելը հենց ոլորտի վերջը պահելու համար է։

### Հավաքարանային հոսքային կարդալ-գրել

`FileBufReader::new`-ը օգտագործում է 64KB փորձանք, `with_class`-ը նշում է `SizeClass`-ը։ `fill_buf`-ը վարձում է ներկա պատուհանը, `consume`-ը վերադարձնում է առաջանումը, `read`-ը և `read_exact`-ը ուղղակի բազմապատկում են զանգողի հատվածում։ Պատուհանը դատարկ կարդալիս անհապճեռ փորձանքը վերադարձվում է. `release_idle`-ը դեռ չկարդացված պատուհանը նույնպես վերադարձնում է հավաքարան, և ֆայլի շեղումը հետ է տանվում չկարդացված բայթերին, հաջորդ կարդալիս նորից կհանձնվեն։

`FileBufWriter::new`-ը և `with_class`-ը նույն կերպ են գործածվում։ `write_all`-ը բայթերը ամրագրում է հավաքարանային փորձանքում, լիքը գրված անհապճեռ ուղարդվում է. `flush`-ը ուղարդում է մնացած բայթերը և վերադարձնում փորձանքը։ Կարճ կարդալը շարունակում է կանգնած շեղումից, `Interrupted`-ը ներսում նորից փորձվում է, փորձանքն այլևս նորից չի վարձվում։

Ոչ կեստավոր ֆայլերի համար կիրառեք `DirectBufWriter`-ը. հավաքարանային գրողը `flush`-ի ժամանակ կարող է ուղարդել ոլորտից փոքր երկարություն։

### Ֆայլերի զրո փոխանցում

`send_file`-ը ընդունում է `AsDriverFile` և `AsDriverSock`-ը, ստուգելուց հետո, որ երկուսը մեկ շարժիչին են պատկանում, ցիկլիկ կերպով ակտիվացնում է ծավալի փոխանցում՝ մինչև զանգվածային երկարությունը հասցվի կամ ֆայլի վերջը հանդիպի, վերադարձնում է իրական փոխանցված բայթերի քանակը։

`send_file_fallback`-ը նախատեսված է միայն `AsyncWriteRent` ունեցող փոխանցումների համար. 64KB փորձանքներ հավաքարանից վարձվում են, կարդացվածն անմիջապես գրվում է, փորձանքը յուրաքանչյուր ուղարկումից հետո վերադարձվում է։ Յուրաքանչյուր կարդալի գրելի սահմանը սեղմվում է զանգվածային միջակայքին, շարժիչը չի կարդում միջակայքից դուրս։

### Ազատ գործողություններ

`read`-ը կարդում է ամբողջ ֆայլը, `write`-ը վերագրում է ամբողջ ֆայլը, `metadata`-ը կարդում է ուղու մետատվյալները, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` և `read_dir`-ը համապատասխանում են նույնանուն տեղեկատեղային գործողություններին, `list_file_li`-ը վերադարձնում է միայն տեղեկատեղի սովորական ֆայլերի անունները։
