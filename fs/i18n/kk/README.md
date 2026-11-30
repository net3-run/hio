[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

hio асинхронды файл жүйесі деңгейі.

Ол бір ашу, бір жұп бекіткен өткізу және бір топ еркін амал арқылы сақтау қозғалтышының дискіге қойған барлық талаптарын қамтиды: оффсет бойымен оқу/жазу, үш деңгейлі тұрақтандыру, кеңістікті алдын ала бөлу, кэш кеңесі, каталог жасау, атауын өзгерту және тізімдеу.

Бұл түйіннің ішінде операциялық жүйеге байланысты шартты компиляция жоқ; бір ғана шақыру жадыдағы модельді де, kqueue, io_uring пен IOCP артындағы қозғалтыштарды да басқара алады.

Ашу опциялары белгілі бір қозғалтышқа байланады және тікелей `File` қайтарады. `File` бекіткен жаласау сипаттамаларын іске асырады, жалпы көмекшілер нақты қозғалтыш түрін атамауы мүмкін.

`DirectBufWriter` кез келген ұзақтықтағы кіші бөліктерді бүтін секторға жинайды да, буферленбеген режимде ашылған файлға жазады. `FileBufReader` мен `FileBufWriter` әр рет буферлік қордан тек бір бөлік алады; хандел қолданыстан шыққанда буферді босатады.

`send_file` файл мен сокет бір қозғалтышқа тиесілі болғанда ғана ядро арқылы өткізуді бастайды, `send_file_fallback` sendfile жоқ артындағы қозғалтыштар үшін қор арқылы арналым береді.

Барлық жол параметрлері өзара тәуелсіз өмір сүру уақытына ие. Қысқа өмірлік кезеңді жергілікті жолды кез келген амалға тікелей беру мүмкін, қозғалтыштың жаласын ұзартудың қажеті жоқ.

## Негізгі ерекшеліктер

- Қозғалтыш контекст ретінде: `OpenOpt::new(driver)` қозғалтышты есте сақтайды, `open` тікелей `File` қайтарады; `File` бір мезгілде `AsyncReadAtRent`, `AsyncWriteAtRent` пен `AsDriverFile` сипаттамаларын іске асырады, оффсет бойымен оқу курсорды алға жылжырмайды, бірнеше оқытушы бір ханделді бөлісе алады.
- Үш деңгейлі синхрон: `sync_data` тек деректерді жуықтайды, `sync_barrier` метаберекеттерді де дискіге тидіреді, `sync_all` құрылғының жазу кэшіне дейін жетеді (macOS-та `F_FULLFSYNC`).
- Секторды автоматты жинау: `DirectBufWriter` ішінде секторға теңестірілген буфер ұстап тұрады, бүтін сектор толыға қалса дереу дискіге жазады, `flush` кезінде `FlushMode` бойымен соңғы бөлікті толықтау — нөлмен толтыру немесе бастапқы секторды оқып, оның соңғы байттарын сақтау. Жылдам жолда жинақтама бөлу жоқ.
- Қор арқылы ағынды оқу/жазу: `FileBufReader` пен `FileBufWriter` [BufPool](https://docs.rs/hio_buf) қорынан сұраныс бойынша бөлік алады, босатылғаннан кейін қайтарады; бос ханделдер жадыны иемденбейді.
- Шұбар тәуелсіздіксіз нөл көшіру: `send_file` тек `SendFileDriver`, `AsDriverFile` мен `AsDriverSock`-ті шектейді, файл мен сокет бір қозғалтыштан екенін алдымен тексеріп, артындағы қозғалтышқа `sendfile`, `SPLICE` немесе `TransmitFile`-ті қозғауға береді; бұл пакет тізбегі ешқандай желілік хаттама пакетіне тәуелсіз.
- Сипаттаушының сызықтық иелігі: `close` сипаттаушыны тұтынып, драйвердің асинхрон жабылуын күтеді; деструктор болса `file_drop` арқылы шақырушы потокта синхрон түрде сипаттаушыны босатады, нөлдік бөлу, executor-ден тәуелсіз.

## Модуль құрылымы

- `src/error.rs`: `FsError`-дың `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` тармақтары, `Result` синонимі мен `std::io::Error`-ге аудару.
- `src/opt.rs`: `OpenOpt` тізбекті құрылысшы — оқу/жазу, жасау, эксклюзивті жасау, қысқарту, қосу, тікелей жазу, кэшсіз режим және рұқсат биттерін қамтиды.
- `src/file.rs`: `File` ашуы, бекіткен өткізу, толтыру оқу мен босату жазу, синхрон, қысқарту, қор, кеңес, метабайланыс және жабу.
- `src/op.rs`: Бүтін файлды оқу/жазу және каталог басқару еркін функциялары, қозғалтыш пен жолды қабылдайды.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` мен `FileBufWriter`.
- `src/send_file.rs`: `send_file` мен `send_file_fallback`.
- `examples/fs_direct.rs`: Буферленбеген жазуда тақ бөлшектер жазып, содан кейін қорлы оқытуды оқу арқылы тексерудің толық демонстрациясы.

## Қолдану мысалы

Төмендегі толық іске қосылатын мысал `examples/fs_direct.rs`-қа сәйкес келеді:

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

## Түйін

### Ашу

`OpenOpt` әр әдісі құрылысшыны сіңіріп қайтарады, `open` құрылысшыны жалап ашуды аяқтайды. `direct(true)` артындағы қозғалтыштан туынды буферленбеген өткізуді сұрайды; құрылғы оны қанағаттандыра алмаса ашу тікелей сәтсіз аяқталады, жасырын жапырақ кэшіне оралмайды, сондықтан шақырушының төмендеу тармағы әрқашан жетімді.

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

`raw_opt` төменгі қабаттағы `hio_trait::OpenOpt`-ті алады, `driver` байланған қозғалтышты алады.

### Бекіткен өткізу және сақтау басқару

`File::read_at` мен `write_at` әрқайсысы бір өткізуді бастайды, нақты байт саны мен буферді қайтарады. `read_exact_at` мен `write_all_at` ішкі циклде жұмыс істейді, әр рет өңделмеген бөлігін ғана бір буфердің көрінісіне береді, бүкіл барысында байттар көшірмеделмейді.

`sync_data`, `sync_barrier`, `sync_all` — үш деңгейлі тұрақтылыққа сәйкес; `set_len` қию немесе кеңейту, `allocate` көлемді босатып файлды ұзартпайды, `advise` қолдану тәртібін хабарлайды, `stat` метадеректерді оқиды, `close` сипаттаушыны тұтынып босатуды күтеді; деструктор болса `file_drop` арқылы синхрон қайтарады, екі бағытта да сипаттаушы жоғалмайды.

`File::open` тек оқу үшін ашады, `File::create` жазады да қысқартады, `File::from_raw` артындағы қозғалтыш ашқан ханделді қабылдайды.

### Сектор жазу

`DirectBufWriter::new` 4KB секторды қолданады, `with_sector` 4KB-тан кем емес кез келген 2 дәрежесін қабылдайды, заңсыз мән `FsError::InvalidSectorSize` қайтарады.

`write` кез келген ұзақтықтағы бөлікті қабылдайды, бүтін сектор толыға қалса дереу дискіге жазады; `flush` соңғы бөлікті толықтау, содан кейін жазуды жалғастыруға болады; `close` толықтау, қажет болса жазылған ұзындыққа дейін қысқарту және жабу. Жазу сәтсіз болса ол сектор ішкі жақта уақытша сақталады, келесі `write` немесе `flush` алдында қайта тырысады, шақырушы қайта ұсынудың қажеті жоқ.

`flush_mode` толықтау әдісін таңдайды: `FlushMode::ZeroPad` тек нөлмен толтырады, `FlushMode::ReadModifyWrite` бастапқы секторды оқып, логикалық соңнан кейінгі сақталған байттарды қорғайды. `sync_on_flush` әр дискіге жазуды құрылғының жазу кэшіне дейін жеткізеді. `exact_len` файл ұзындығы логикалық жазу ұзындығына тең етеді, тек нөлмен толтыру режимінде ғана жұмыс істейді — оқу-өзгерту-жазу сектордың соңын сақтау үшін ғана қажет.

### Қор арқылы ағынды оқу/жазу

`FileBufReader::new` 64KB бөлік қолданады, `with_class` `SizeClass`-ті көрсетеді. `fill_buf` ағымдағы терезені береді, `consume` алдыңғы бөлікті қайтарады, `read` пен `read_exact` байттарды тікелей шақырушының бөлігіне көшіреді. Терезе оқылған соң буферді дереу қайтарады; `release_idle` оқылмаған терезені де буферлік қорға қайтарады және файл оффсетін оқылмаған байттарға кері қайтарады, келесі оқу оларды қайта алады.

`FileBufWriter::new` пен `with_class` қолданылуы бірдей. `write_all` байттарды қор бөлігінде уақытша сақтайды, толыға қалса тіркейді; `flush` қалған байттарды тіркеп буферді қайтарады. Қысқа оқу тоқтаған оффсеттен жалғасады, `Interrupted` ішінде қайта тырысады, буфер бөлігі оның үшін қайта алынбайды.

Буферленбеген файлдарға `DirectBufWriter` сәйкестендіріңіз: қорлы жазушы `flush` кезінде бір сектордан кем ұзындықты ғана тіркеуі мүмкін.

### Нөл көшірумен файл беру

`send_file` `AsDriverFile` пен `AsDriverSock`-ті қабылдайды, екеуінің бір қозғалтышқа тиесілі екенін тексерген соң ядро арқылы өткізуді циклмен бастайды, сұраныс ұзындығы жеткізілгенге дейін немесе файл соңына жеткенге дейін, нақты берілген байт санын қайтарады.

`send_file_fallback` тек `AsyncWriteRent` бар өткізулерге арналған: 64KB бойынша буферлік қордан бөлік алады, оқып алыстаған соң дереу жазады, бөлік әр тіркеуден кейін қайтарады. Әр оқудың жазылатын ауқамы сұраныс аралығына дейін тармалыды, қозғалтыш аралықтан тыс оқымайды.

### Еркін амалдар

`read` бүтін файлды оқиды, `write` бүтін файлды жабады, `metadata` жол метабайланысын оқиды, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` мен `read_dir` сол атты каталог амалдарына сәйкес, `list_file_li` тек бөлімше астындағы қалыпты файлдардың атауларын қайтарады.
