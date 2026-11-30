[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

Қабати асинхронии системаи файлҳои hio.

Он бо як кушодан, як ҷуфт интиқоли муайян ва як гурӯҳ амалиёти озод, тамоми талаботи муҳаррики захима барои дискиро фаро мегирад: хондан/навиштани бо офсет, се дараҷаи давомандӣ, ҷудо кардани фазо, маълумоти кэш, сохтани папка, тағйири ном ва рӯйхатгирӣ.

Дар тамоми интерфейсе ягон компилатсияи шартӣ барои системаи оператсионӣ вуҷуд надорад; як ҳангома ҳам симулятсияи ҳуширо идора мекунад, ҳам бастакҳои kqueue, io_uring ва IOCP-ро.

Танзимоти кушодан ба ягон драйвер пайваст шуда, мустақиман `File`-ро бармегардонад. `File` хусусияти қарзии бо офсети муайянро иҷро мекунад; кӯмакчии умумӣ намуде мушаххаси драйверро номбар кардан лозим нест.

`DirectBufWriter` зарраҳои хурдро бо дарозии дигар ба сектори пур мепайваняд, ба файле, ки бо усули ғайрибуферӣ кушода шудааст, менависад. `FileBufReader` ва `FileBufWriter` ҳар маротиба танҳо як блокро аз пули буферӣ мегиранд; вақте сутун ба ҳолати мавқут мегардад, ба буфер дигар даъво надорад.

`send_file` танҳо дар сурати будани файл ва сокет дар як драйвер интиқоли ядроиро оғоз мекунад; `send_file_fallback` барои бастакҳое, ки sendfile надоранд, ҳубби пулӣ фароҳам меорад.

Ҳамаи параметрҳои роҳ сикли мӯҳлати мустақилона доранд. Роҳҳои маҳаллии мӯҳлати кӯтоҳро мустақиман ба ягон амал супордан мумкин аст, бе лозимияти дароз кардани қарзи драйвер.

## Хусусиятҳои асосӣ

- Драйвер ҳамон контекст аст: `OpenOpt::new(driver)` драйверро ба ёд меандозад, `open` мустақиман `File`-ро бармегардонад; `File` ҳамзамон `AsyncReadAtRent`, `AsyncWriteAtRent` ва `AsDriverFile`-ро иҷро мекунад, хондани бо офсет курсорро пеш намеронад, чандон хонанда метавонанд як сутуни умумӣ истифода баранд.
- Се дараҷаи ҳамоҳангӣ: `sync_data` танҳо додаҳоро ирсол мекунад, `sync_barrier` метамаълумотро ҳамроҳ ба диск ирсол мекунад, `sync_all` аз кэши навиштани асбоб убур мекунад (дар macOS яъне `F_FULLFSYNC`).
- Пайвасти худкори секторҳо: `DirectBufWriter` дар дохил як буфери секторӣ-мувозин нигоҳ медорад; то пур шудани сектор мустақиман ба диск ирсол мекунад; ҳангоми `flush` бо `FlushMode` блокҳои охиринро пур мекунад — ё бо сифр пур мекунад, ё сектори аслро бозмедонад ва байтҳои охири онро нигоҳ медорад. Дар роҳи гарм ягон тақсимоти ҳушӣ нест.
- Хондан/навиштани ҷорӣ бо пул: `FileBufReader` ва `FileBufWriter` аз [BufPool](https://docs.rs/hio_buf) бо талаб блок мегиранд, то холӣ шудан бозмегардонанд, сутунҳои беҳаракат ҳуширо намегиранд.
- Бе нусхабардорӣ бо вобастагии вобаста: `send_file` танҳо `SendFileDriver`, `AsDriverFile` ва `AsDriverSock`-ро маҳдуд мекунад, аввал санҷиш мекунад, ки файл ва сокет аз як драйвер омадаанд, сипас ба бастак супорида `sendfile`, `SPLICE` ё `TransmitFile`-ро фаъол мекунад; ин пакет аз ин рӯ ба ягон пакети протоколи шабака вобаста нест.
- Милкияти хаттии дескриптор: `close` дескрипторро истеъмол мекунад ва барои пӯшиши асинхронии драйвер интизор мекунад; деструктор бо роҳи `file_drop` дар хредаи даъавокунанда дескрипторро синхронӣ озод мекунад, бе тақсимот, ва ба иҷрогар вобаста нест.

## Сохтори модулҳо

- `src/error.rs`: шохаҳои `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch`-и `FsError`, алиаси `Result` ва табдил ба `std::io::Error`.
- `src/opt.rs`: созандаи занҷирии `OpenOpt`, фарогирии хондан/навиштан, сохтан, сохтани ихосӣ, қатъ кардан, илова кардан, навиштани бевосита, бе кэш ва битҳои ҳуқуқ.
- `src/file.rs`: кушодан, интиқоли муайян, хондани бо пур кардан ва навиштани бо холӣ кардан, ҳамоҳангӣ, қатъ кардан, ҷудо кардан, маълумот, метамаълумот ва бастани `File`.
- `src/op.rs`: амалиёти озоди хондан/навиштани файли пурра ва идоракунии папкаҳо, қабули драйвер ва роҳ.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` ва `FileBufWriter`.
- `src/send_file.rs`: `send_file` ва `send_file_fallback`.
- `examples/fs_direct.rs`: намоиши пурраи навиштани ғайрибуферии блокҳои тоқ ва бозхондан бо хонандаи пулӣ барои санҷиш.

## Намунаи истифода

Намунаи пурраи иҷроти зерин мувофиқи `examples/fs_direct.rs` аст:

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

## Интерфейс

### Кушодан

Ҳар ягон усули `OpenOpt` созандаро таҳаммул карда бармегардонад, `open` созандаро бо қарз гирифтани кушоданро пурра мекунад. `direct(true)` талаб мекунад, ки бастак интиқоли ғайрибуфериро тобистӣ фаъол кунад; агар асбоб имкон надошта бошад, кушодан мустақиман кор намекунад, на ҳам бе овоз ба кэши саҳифаҳо бармегардад, шӯхаи пасдаштшавии паёмрасон доим дастрас аст.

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

`raw_opt` `hio_trait::OpenOpt`-и поёнро мебарорад, `driver` драйвери пайвастшударо мебарорад.

### Интиқоли муайян ва идоракунии захима

`File::read_at` ва `write_at` ҳар ягон як интиқолро оғоз карда, байтҳои воқеӣ ва буферро бармегардонанд. `read_exact_at` ва `write_all_at` дар дохил доира мекӯранд, ҳар маротиба танҳо қисми корнашударо ба намоиши ҳамон буфер супоранд, дар тамоми раванд ягон байтро нусхабардорӣ намекунанд.

`sync_data`, `sync_barrier`, `sync_all` се дараҷаи пастгориро ифода мекунанд; `set_len` файлро кӯтоҳ мекунад ё васеъ мекунад, `allocate` фазоро захира мекунад, вале файлро дароз намерасонад, `advise` ҳолати дастрасиро огоҳ мекунад, `stat` метамаълумотро меخوانд, `close` дескрипторро истеъмол мекунад ва интизори озодшавӣ; деструктор бо роҳи `file_drop` синхронӣ бозмедиҳад, ҳарду роҳ дескрипторро намемаргарзанданд.

`File::open` бо усули танҳо-хондан кушода мешавад, `File::create` менависад ва қатъ мекунад, `File::from_raw` сутуни бастакунаи аллакай кушударо ба қабз мегирад.

### Навиштани секторҳо

`DirectBufWriter::new` сектори 4KB-ро истифода мебарад, `with_sector` ҳар қувваи 2-ро, ки аз 4KB хурд нест, қабул мекунад; қимматҳои ғайриқонунӣ `FsError::InvalidSectorSize`-ро бармегардонанд.

`write` зарраи дарозии дигарро қабул мекунад, то пур шудани сектор ба диск ирсол мекунад; `flush` блокҳои охиринро пур мекунад, пас аз он навиштан идома меёбад; `close` пур кардан, бо талаб қатъ кардан ба дарозии навиштон ва бастан. Дар сурати нокомии навиштан, ин сектор ҳанӯз муваққатан дар дохил нигоҳ дошта мешавад; `write` ё `flush`-и навбатӣ аввал такрор мекунад, паёмрасон дубора ирсол кардан лозим нест.

`flush_mode` усули пуркунии блокҳои охиринро интихоб мекунад: `FlushMode::ZeroPad` танҳо бо сифр пур мекунад, `FlushMode::ReadModifyWrite` аввал сектори аслро бозмедонад ва байтҳои нигоҳдошташудаи пас аз охири мантиқӣро ҳифз мекунад. `sync_on_flush` ҳар ирсол ба дискро то кэши навиштани асбоб мебарад. `exact_len` дарозии файлро баробар ба дарозии навиштони мантиқӣ мекунад, танҳо дар ҳолати пур кардан бо сифр таъсир мекунад — бозхон-тағйир-навиш аввал барои нигоҳ доштани охири сектор буд.

### Хондан/навиштани ҷорӣ бо пул

`FileBufReader::new` блокҳои 64KB-ро истифода мебарад, `with_class` `SizeClass`-ро муайян мекунад. `fill_buf` равзаи ҷориро мебарорад, `consume` пешрафторо бармегардонад, `read` ва `read_exact` мустақиман ба зарраи паёмрасон нусхабардорӣ мекунанд. Вақте равза хонда холӣ шавад, буфер фавран баргашта мешавад; `release_idle` равзае, ки ҳанӯз то охир хонда нашудааст, дигар ба пули буфер бармегардонад ва офсети файлро ба байтҳои хондашуда бармекунад, дар хондани навбатӣ онҳо дубора гирифта мешаванд.

Истифодаи `FileBufWriter::new` ва `with_class` ҳамон аст. `write_all` байтҳоро муваққатан ба блоки пулӣ мегардонад, то пур шудан ирсол мекунад; `flush` байтҳои боқимондаро ирсол карда буферро бармегардонад. Хондани кӯтоҳ аз офсати бозистодан идома меёбад, `Interrupted` дар дохил такрор мешавад, блоки буферӣ барои ин дубора нагирифта мешавад.

Барои файлҳои ғайрибуферӣ `DirectBufWriter`-ро истифода баред: навишандаи пулӣ ҳангоми `flush` метавонад танҳо дарозии камтар аз як секторро ирсол кунад.

### Интиқоли файл бе нусхабардорӣ

`send_file` `AsDriverFile` ва `AsDriverSock`-ро қабул карда, баъди санҷиши ҳарду аз як драйвер будан, дар доира интиқоли ядроиро оғоз мекунад, то дарозии даъво расидан ё ба охири файл расидан, байтҳои воқеии интиқолшударо бармегардонад.

`send_file_fallback` барои интиқолҳое, ки танҳо `AsyncWriteRent` доранд: бо 64KB аз пули буфер блок мегирад, хонда боз менависад, блок пас аз ҳар ирсол баргашта мешавад. Ҳар маротиба соҳаи навишшавии хондан то қабати даъво танг мешавад, драйвер берӯи қабат намехонад.

### Амалиёти озод

`read` файли пурраеро мехонад, `write` файли пурраеро иваз мекунад, `metadata` метамаълумоти роҳро мехонад, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` ва `read_dir` ба амалиёти папкаҳо бо номи мувоҷиб мутобиқанд, `list_file_li` танҳо номҳои файлҳои муқаррарии зер папкарорро бармегардонад.
