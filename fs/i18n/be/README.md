[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

Асінхронны пласт файлавай сістэмы hio.

Адзін відкрыццё, пара перадач у фіксаваных пазіцыях і набор свабодных аперацый пакрываюць усе патрабаванні рухавіка сховішча да дыска: чытанне/запіс па зруху, тры ўзроўні персыстыўнасці, рэзервіраванне прасторы, падказкі кэшу, стварэнне каталогаў, пераіменаванне і пералічэнне.

Увесь інтэрфейс не змяшчае ўмоўнай кампіляцыі пад аператыўную сістэму: адно і тое ж выклік здольнае кіраваць і памятнай мадэллю, і крывымі kqueue, io_uring і IOCP.

Параметры адкрыцця сцвярджаюцца да пэўнага драйвера і вяртаюць `File` непасрэдна. `File` рэалізуе рысу перадачы ў фіксаваных пазіцыях з арэндай, таму агульныя дапаможнікі не павінны ўказваць канкрэтны тып драйвера.

`DirectBufWriter` збірае фрагменты давольнага даўжыні ў цэлую секторы і запісвае іх у файл, адкрыты без кэшування. `FileBufReader` і `FileBufWriter` за кожны раз адымаюць з пула кэшу толькі адзін блок; калі сярэднік простаіць, ён больш не трымае кэш.

`send_file` ініцыюе ядровую перадачу толькі калі файл і сокет належаць аднаму драйверу; `send_file_fallback` забяспечвае пулавую прамежную перадачу для backend без sendfile.

Усе параметры шляхоў маюць незалежныя цыклы жыцця. Кароткажыўныя лакальныя шляхі можна перадаваць любой аперацыі без падоўжвання запазычвання драйвера.

## Асноўныя рысы

- Драйвер як кантэкст: `OpenOpt::new(driver)` памятае драйвер, `open` вяртае `File` непасрэдна; `File` адначасова рэалізуе `AsyncReadAtRent`, `AsyncWriteAtRent` і `AsDriverFile` — чытанне па зруху не срухоўвае курсор, некалькі чытачоў могуць карыстацца адным і тым самым сярэднікам.
- Тры ўзроўні сінхранізацыі: `sync_data` адрывае толькі дадзеныя, `sync_barrier` адвесьвае ў дыск разам з метаданымі, `sync_all` прыходзіць за пішуцый кэш ўстройства (на macOS гэта `F_FULLFSYNC`).
- Аўтаматычнае аб'яднанне сектараў: унутры `DirectBufWriter` трымаецца сектар-выраўнаваны буфер; калі сектар запоўнены цалкам, ён адразу адвесьваецца ў дыск; пры `flush` апошні блок дапаўняецца паводле `FlushMode` — нулямі або чытаннем зыходнага сектара для захавання апошніх байтаў. На гарачым сцежку няма дынамічных асцыгненняў.
- Пулавае паточнае чытанне/запіс: `FileBufReader` і `FileBufWriter` бяруць з [BufPool](https://docs.rs/hio_buf) блокі па патрэбе, аддаюць іх адразу пасля спажывання; простаючыя сярэднікі не займаюць памяць.
- Нулявое капіраванне без перасячэнных залежнасцей: `send_file` абмяжоўваецца толькі `SendFileDriver`, `AsDriverFile` і `AsDriverSock` — спачатку правяраецца, што файл і сокет аднаго драйвера, потым задача перадаецца backend для выкліку `sendfile`, `SPLICE` або `TransmitFile`; пак таму не залежыць ад жоднага сеткавага пратакальнага пакета.
- Лінейнае валоданне ручкамі: `close` спажывае ручку і чакае асінхронага закрыцця драйверам; дэструктар сінхрона звольняе ручку праз `file_drop` у пацяку выклікальніка, без вылучэння памяці, і не залежыць ад выканаўцы.

## Структура модуляў

- `src/error.rs`: варыянты `FsError` — `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch`, асацыятыўны псеўданім `Result` і канверсія ў `std::io::Error`.
- `src/opt.rs`: лаццовы канструятар `OpenOpt`, які пакрывае чытанне/запіс, стварэнне, эксклюзіўнае стварэнне, абразанне, дадаванне, непасрэднае пісанне, безкэшаваанне і біты правоў.
- `src/file.rs`: адкрыццё `File`, перадачы ў фіксаваных пазіцыях, чытанне з папоўненнем і запіс з дрэнам, сінхранізацыя, абразанне, рэзервіраванне, падказкі, метаданыя і закрыццё.
- `src/op.rs`: свабодныя функцыі для чытання/запісу цэлага файла і кіравання каталогамі, якія прымаюць драйвер і шлях.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` і `FileBufWriter`.
- `src/send_file.rs`: `send_file` і `send_file_fallback`.
- `examples/fs_direct.rs`: поўная дэманстрацыя — непасрэднае пісанне няцотных адрывкоў без кэшування і далейшае чытанне назад праз пулавага чытача для праверкі.

## Прыклад выкарыстання

Наступны поўны працуючы прыклад адпавядае `examples/fs_direct.rs`:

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

## Інтэрфейс

### Адкрыццё

Кожны метад `OpenOpt` спажывае і вяртае канструктар; `open` запазычвае канструктар для завяршэння адкрыцця. `direct(true)` патрабуе ад backend нарматыўнага ўключэння безкэшавага перадавання; калі ўладанне не можа гэта выканаць, адкрыццё адразу хібнае, а не ціха вяртаецца да страўніковага кэшу — таму ветка пераходу на ніжэйшы ўзровень у выклікальніку заўсёды даступная.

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

`raw_opt` дае ніжэйшаслоявае `hio_trait::OpenOpt`; `driver` дае сцвярдзаны драйвер.

### Перадачы ў фіксаваных пазіцыях і кіраванне сховішчам

`File::read_at` і `write_at` кожная ініцыюе адно перадаванне і вяртае рэальную колькасць байтаў і буфер. `read_exact_at` і `write_all_at` унутры цыклуюць: за кожны раз толькі яшчэ неапрацаваны фрагмент перадаецца ў выглядзе прагляду таго ж буфера, байты не капіруюцца на ўсю працу.

`sync_data`, `sync_barrier`, `sync_all` адпавядаюць трём узроўням персіяўнасці; `set_len` скрачае або павялічвае, `allocate` рэзервуе прастору, не павялічваючы файл, `advise` паказвае рэжым доступу, `stat` чытае метаданныя, `close` спажывае ручку і чакае звальнення; дэструкцыя ж сінхрона вяртае праз `file_drop`, абодва шляхі не губаюць дэскрыптары.

`File::open` адкрывае толькі для чытання, `File::create` запісвае і абразжае, `File::from_raw` прымае на сябе ўжо адкрыты ў backend сярэднік.

### Запіс сектараў

`DirectBufWriter::new` карыстаецца сектарамі 4 КБ; `with_sector` прымае любую ступень дзевяці не менш за 4 КБ; нязгоднае значэнне вяртае `FsError::InvalidSectorSize`.

`write` прымае зрэз давольнага даўжыні; калі сектар папоўнены цалкам, ён адразу адвесьваецца ў дыск. `flush` дапаўняе апошні блок, пасля чаго можна працягваць запіс; `close` дапаўняе, пры патрэбе абразжае да даўжыні запісу і закрывае. Калі запіс прайшоў з хібам, сектар захоўваецца ўнутры, і наступны `write` або `flush` спачатку паўторна спрабуюць — выклікальніку не трэба падаваць дадзеныя зноў.

`flush_mode` вызначае спосаб дапаўнення: `FlushMode::ZeroPad` робіць толькі нулевае дапаўненне, `FlushMode::ReadModifyWrite` спачатку чытае зыходны сектар і захоўвае захаваныя байты пасля лагічнага канца. `sync_on_flush` прымусова вядзе кожнае адвесьванне праз пішуцый кэш ўстройства. `exact_len` робіць даўжыню файла роўнай лагічнай даўжыні запісу; дзейнічае толькі пры нулявым дапаўненні — чыт-прац-піс менавіта для захавання хваста сектара。

### Пулавае паточнае чытанне і запіс

`FileBufReader::new` карыстаецца блокамі 64 КБ; `with_class` задае `SizeClass`. `fill_buf` дае бягучы акно, `consume` аддае пярэднік, `read` і `read_exact` непасрэдна капіруюць у зрэз выклікальніка. Калі акно прачытана цалкам, буфер адразу аддаецца; `release_idle` таксама вяртае ў пул кэшу яшчэ не прачытанае акно і адкідвае зрух файла да непрочытаных байтаў, якія наступнае чытанне зноў трапіць.

`FileBufWriter::new` і `with_class` выкарыстоўваюцца аналагічна. `write_all` часова захоўвае байты ў пулавым блоку; калі блок папоўнены — камітуецца. `flush` камітуе астатнія байты і вяртае буфер. Кароткае чытанне працягаецца з таму зруху, дзе спынілася; `Interrupted` унутры паўторна спрабуе, і блокі кэшу не запазічаюцца нанова.

Для файлаў без кэшування карыстайцеся `DirectBufWriter`: пулавы пісьменнік пры `flush` можа камітаваць даўжыню меншую за сектар.

### Нулявое капіраванне файлаў

`send_file` прымае `AsDriverFile` і `AsDriverSock`; пасля праверкі, што абодва належаць аднаму драйверу, у цыкле ініцыюецца ядровая перадача, пакуль не перададзена запытаная даўжыня або не дасягнуты канец файла; вяртаецца фактычная колькасць перададзеных байтаў.

`send_file_fallback` прызначаны для перадач з адзіным `AsyncWriteRent`: блокі па 64 КБ бяруцца з пула кэшу, прачытанае адразу запісваецца, блок вяртаецца пасля кожнага каміту. Перапісвальны дыяпазон кожнага чытання звужваецца да запытанага інтэрвалу, драйвер не чытае за межы інтэрвалу.

### Свабодныя аперацыі

`read` чытае ўвесь файл, `write` запісвае ўвесь файл, `metadata` чытае метаданыя шляху, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` і `read_dir` — адпаведныя аднаменныя аперацыі з каталогамі, `list_file_li` вяртае толькі імёны звычайных файлаў у каталозе.
