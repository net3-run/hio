[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

Haen system ffeiliau anghynhredol hio.

Drwy un agor, pâr o drosglwyddiadau ffinol a set o weithrediadau rhydd, mae'n cwmpasu pob gofyniad peiriant storio at y disg: darllen ac ysgrifennu yn ôl goshodiad, tri lefel o barhaedd, cadw gofod, awgrymiadau bwfr, crado cyfeiriadau, ail-enwi a rhestru.

Nid oes unrhyw gyfilyngu amodol system weithredoedd yn y rhyngwyneb gyfan; mae'r un alw yn gallu arwain simwleiddio mewn cof fel cysylltwyr kqueue, io_uring ac IOCP.

Mae opsiynau agor yn gysylltiedig i gychwr penodol, ac yn dychwelyd `File` yn uniongyrchol. Mae `File` yn rhoi arfer llawes ffinol yn eu blaen, felly nid oes angen i helpwyr cyffredin enwi math gychwr penodol.

Mae `DirectBufWriter` yn tynnu slyniadau bach o unrhyw hyd i'w troi'n sectorau cyfan, wedi'u ysgrifennu i ffeil a agorodd mewn modd di-bwfr. Mae `FileBufReader` a `FileBufWriter` yn ffiguno un bloc o bwll bwfr ar un waith, ac nid yw llawes dan gamber yn llwytho bwfr eto.

Mae `send_file` dim ond yn dechrau trosglwyddiad y kernel pan fo ffeil a socket yn perthyn i'r un gychwr; mae `send_file_fallback` yn darparu trosglwyddiad pwlyddus ar gyfer cysylltwyr heb sendfile.

Mae gan bob paramedd llwybr ei gylch oes annibynnol. Gellir pasio llwybrau leol o gylch oes byr uniongyrchol i unrhyw weithred, heb ei angen hirhau boriad y gychwr.

## Nodweddion craidd

- Y gychwr yw'r cyd-destun: mae `OpenOpt::new(driver)` yn cofio'r gychwr, ac mae `open` yn dychwelyd `File` yn uniongyrchol; mae `File` yn rhoi arfer `AsyncReadAtRent`, `AsyncWriteAtRent` a `AsDriverFile` at yr un tro, mae darllen yn ôl goshodiad heb symud y gysgod, ac mae llawer o ddarllenwyr yn gallu rhannu'r un llawes.
- Tri lefel o gydweddu: mae `sync_data` yn brwsio data yn unig, mae `sync_barrier` yn llyfnhau metadata i'r disg hefyd, mae `sync_all` yn cyrraedd y tu hwnt i bwfr ysgrifennu'r dyfais (sef `F_FULLFSYNC` ar macOS).
- Tynnu sectorau awtomatig: mae `DirectBufWriter` yn dal bwfr gyd-lyniadu sectorau mewnol, pan fo sector cyfan wedi'i lenwi mae'n llyfnhau'n syth i'r disg, pan fo `flush` mae'n cwmpasu'r bloc diwethaf yn ôl `FlushMode` — llenwi â sero, neu ddarllen y sector gwreiddiol i gadw ei bythiau cefn. Nid oes gytbwys ar y lôn poeth.
- Darllen/ysgrifennu llifo pwlyddus: mae `FileBufReader` a `FileBufWriter` yn ffiguno blociau o [BufPool](https://docs.rs/hio_buf) wrth anghen, yn eu dychwelyd yn syth pan fo'n wag, ac nid yw llawes gwythiol yn llwytho cof.
- Copi sero heb ddibyniaeth croes: mae `send_file` dim ond yn cymhysgu `SendFileDriver`, `AsDriverFile` a `AsDriverSock`, yn gwirio bod ffeil a socket o'r un gychwr cyn trosglwyddo i'r cysylltyr i dddechrau `sendfile`, `SPLICE` neu `TransmitFile`; felly nid yw'r pecyn hwn yn dibynnu ar unrhyw becyn protocol rhwydwaith.
- Perchennogaeth llinol ar henwl: mae `close` yn defalu'r henwl ac yn aros i'r gyrrwr ei gau yn anghydsynol; mae'r dinistrydd yn rhyddhau'r henwl yn gydsynol ar y gwŵyn galw drwy `file_drop`, dim adnodiad, nac yn dibynnu ar weithredydd.

## Strwyddr modwlau

- `src/error.rs`: ganghennau `Io`, `Closed`, `InvalidSectorSize` a `DriverMismatch` o `FsError`, enw gwrthrych `Result` a thrawsnewidiad i `std::io::Error`.
- `src/opt.rs`: adeiladwr cadwyn `OpenOpt`, yn cwmpasu darllen/ysgrifennu, cradio, cradio gwythiol, torri, ychwanegu, ysgrifennu uniongyrchol, di-bwfr a bitiau hawdd.
- `src/file.rs`: agor, trosglwyddiad ffinol, darllen llyfn a ysgrifennu wag, cydweddu, torri, cadwadau, awgrymiadau, metadata a chau ar gyfer `File`.
- `src/op.rs`: ffwythiannau rhydd ar gyfer darllen/ysgrifennu holl ffeil a rheoli cyfeiriadau, yn derbyn gychwr a llwybr.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` a `FileBufWriter`.
- `src/send_file.rs`: `send_file` a `send_file_fallback`.
- `examples/fs_direct.rs`: dangos ardderfynol o ysgrifennu bloci rhyfedd di-bwfr ac ail ddarllen a chyfaddawyd trwy ddarllennydd pwlyddus.

## Enghreifftiau defnydd

Mae'r enghraifft barhannol gyflawn canlynol yn cyfateb i `examples/fs_direct.rs`:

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

## Rhyngwyneb

### Agor

Mae pob dull `OpenOpt` yn defnyddio ac yn dychwelyd yr adeiladwr, ac mae `open` yn bori'r adeiladwr i gwblhau agor. Mae `direct(true)` yn gofyn i'r cysylltyr agor trosglwyddiad di-bwfr yn brodorol; pan na all y dyfais gytuno, mae agor yn methu'n uniongyrchol yn hytrach na dychwelyd yn araf i bwfr tudalennau, felly mae gangen ddiraddio'r alwyr bob amser yn gyrraedd.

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

Mae `raw_opt` yn tynnu `hio_trait::OpenOpt` isafol, ac mae `driver` yn tynnu'r gychwr a gysylltodd.

### Trosglwyddiad ffinol a gweinyggiaeth storio

Mae `File::read_at` a `write_at` bob un yn dechrau un trosglwyddiad, yn dychwelyd nifer y bythiau real a'r bwfr. Mae `read_exact_at` a `write_all_at` yn cylchdroi mewnol, gan darparu dim ond y segment heb ei brosesu i arddangosiad yr un bwfr, heb gopio bythiau ar hyd y llwybr.

Mae `sync_data`, `sync_barrier`, `sync_all` yn cyfateb i dair lefel parhad; mae `set_len` yn taro neu yn ymestyn, mae `allocate` yn cadw gofod heb ymestyn y ffeil, mae `advise` yn rhoi awgrymiad am batern mynediad, mae `stat` yn darllen metadada, mae `close` yn defalu'r henwl ac yn aros i'w ryddhau; mae'r dinistrydd yn ei drosi'n olof yn gydsynol drwy `file_drop`, dim un llwybr yn gollwng disgrifwyr.

Mae `File::open` yn agor mewn modd darllen dim ond, mae `File::create` yn ysgrifennu ac yn torri, ac mae `File::from_raw` yn dderbyn llawes a agorodd y cysylltyr eisoes.

### Ysgrifennu sectorau

Mae `DirectBufWriter::new` yn defnyddio sectorau 4KB, mae `with_sector` yn derbyn unrhyw bwer o 2 na llai na 4KB, ac mae gwerthoedd annilysol yn dychwelyd `FsError::InvalidSectorSize`.

Mae `write` yn derbyn slyniad o unrhyw hyd, a pan fo sector cyfan wedi'i lenwi mae'n llyfnhau i'r disg; mae `flush` yn cwmpasu'r bloc diwethaf, ac gellir parhau i ysgrifennu ar y cyfan; mae `close` yn cwmpasu, torri i hyd y ysgrifeniad ar ddisgwyddiad ac yn cau. Pan fydd ysgrifennu'n methu, mae'r sector hwnnw'n dal i fod mewnol, ac bydd y `write` neu `flush` nesaf yn ailgymell cyn gyntaf, felly nid oes angen i'r alwyr ailgynnal.

Mae `flush_mode` yn dewis y ffordd o gwmpasu: mae `FlushMode::ZeroPad` yn llenwi â sero dim ond, mae `FlushMode::ReadModifyWrite` yn darllen y sector gwreiddiol yn gyntaf i gadw bythiau a gororwyd ar ôl pen diweddol y logig. Mae `sync_on_flush` yn sicrhau bod pob llyfnhau i'r disg yn cyrraedd bwfr ysgrifennu'r dyfais. Mae `exact_len` yn gwneud hyd y ffeil yn hafal i hyd y ysgrifeniad logigol, yn gweithredu yn unig dan llenwi sero — mae darllen-newid-ysgrifennu'n bennaf i gadw gylch y sector.

### Darllen/ysgrifennu llifo pwlyddus

Mae `FileBufReader::new` yn defnyddio blociau 64KB, mae `with_class` yn penodi `SizeClass`. Mae `fill_buf` yn ffiguno'r ffenestr gyfredol, mae `consume` yn dychwelyd yr olwyn, mae `read` a `read_exact` yn copio'n uniongyrchol i slyniad yr alwyr. Pan fo'r ffenestr wedi'i darllen i ffwy, mae'r bwfr yn cael ei dychwelyd yn unwaith; mae `release_idle` hefyd yn dychwelyd ffenestri heb eu darllen i'r pwll bwfr, ac yn tynnu'r goshodiad ffeil yn ôl i'r bythiau heb eu darllen, felly bydd y darllen nesaf yn eu rhadlu eto.

Mae defnydd `FileBufWriter::new` a `with_class` yr un fath. Mae `write_all` yn gadw bythiau mewn bloc pwll, ac yn eu cyflwyno pan fo'n llawn; mae `flush` yn cyflwyno'r bythiau sydd ar ôl ac yn dychwelyd y bwfr. Mae darllen byr yn parhau o'r goshodiad a arhosodd, mae `Interrupted` yn ailgymell yn fewnol, ac nid yw'r bloc pwll yn cael ei ffiguno eto.

Ar gyfer ffeiliau di-bwfr, defnyddiwch `DirectBufWriter`: gall ysgrifennwyr pwlyddus gyflwyno hyd na hyd na sector cyfan pryd `flush`.

### Trosglwyddo ffeiliau heb gopi

Mae `send_file` yn derbyn `AsDriverFile` a `AsDriverSock`, yn gwirio bod y ddau yn perthyn i'r un gychwr cyn cylchdroi trosglwyddiadau'r kernel nes bod hyd y cais wedi'i ddarparu neu ben y ffeil yn cael ei gyrraedd, yn dychwelyd nifer y bythiau a drosglwyddodd.

Mae `send_file_fallback` ar gyfer trosglwyddiadau sydd dim ond â `AsyncWriteRent`: yn ffiguno blociau o 64KB o bwll bwfr, yn darllen a ysgrifennu'n uniongyrchol, yn dychwelyd y bloc ar ôl pob cyflwyniad. Bydd y ystod ysgrifennadwy ar gyfer pob darllen yn cael ei throi i'r interval a ofynnodd, ac nid yw'r gychwr yn darllen y tu hwnt i'r interval.

### Gweithrediadau rhydd

Mae `read` yn darllen y ffeil gyfan, mae `write` yn trosi'r ffeil gyfan, mae `metadata` yn darllen metadata llwybr, mae `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` a `read_dir` yn cyfateb i weithrediadau cyfeirnod o'r enw un, ac mae `list_file_li` yn dychwelyd enwau ffeiliau arferol o dan gyfeirnod dim ond.
