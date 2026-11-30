[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

hio નું એસિન્ક્રોનસ ફાઈલ સિસ્ટમ સ્તર.

એ એક વાર ખોલવા, એક જોડી સ્થિર-બિંદુ ટ્રાન્સફર અને એક જૂથ મુક્ત ઓપરેશન દ્વારા સ્ટોરેજ એન્જિનના ડિસ્ક માટેનાં સંપૂર્ણ આવશ્યકતાઓને કવર કરે છે: ઓફસેટ પ્રમાણે વંચન-લેખન, ત્રિ-સ્તર ટકાઉપણું, સ્પેસ રિસર્વેશન, કેશ હિંત, ડિરેક્ટરી સર્જન, નામ બદલવા અને યાદી.

પૂરો ઇન્ટરફેસમાં કોઈ ઓપરેટિંગ સિસ્ટમ કન્ડિશનલ કંપાઈલ નથી; એ જ કોલ ઇન-મેમોરી સિમ્યુલેશન પણ ડ્રાઇવ કરી શકે છે અને kqueue, io_uring અને IOCP બેકએન્ડ પણ.

ખોલવાના વિકલ્પ કોઈ ડ્રાઈવરને બાંધે છે અને સીધું `File` ને આપે છે. `File` સ્થિર-બિંદુ લીઝ ટ્રેઈટ અમલ કરે છે, સામાન્ય સહાયકોને ચોક્કસ ડ્રાઈવર પ્રકારનો ઉલ્લેખ કરવાની જરૂર નથી.

`DirectBufWriter` કોઈપણ લંબાઈના નાના સ્લાઈસને સંપૂર્ણ સેક્ટરમાં જોડીને, નોન-બફરેડ રીતે ખોલેલી ફાઈલમાં લખે છે. `FileBufReader` અને `FileBufWriter` દરેક વાર માત્ર બફર પૂલમાંથી એક બ્લોક ધંધાવે છે; હેન્ડલ રોકાયેલો હોય ત્યારે તે બફર રોકતો નથી.

`send_file` ફક્ત ત્યારે જ કર્નલ ટ્રાન્સફર શરૂ કરે છે જ્યારે ફાઈલ અને સોકેટ એક જ ડ્રાઈવર હાથમાં હોય; `send_file_fallback` sendfile ન હોય તેવા બેકએન્ડ માટે પૂલ-મધ્યસ્થી આપે છે.

ધાબે પાથ પરામીત્રોને પ્રત્યેકનો પોતાનો લાઈફસિકલ છે. ટૂંકા આયુષ્યના સ્થાનિક પાથ કોઈપણ ઓપરેશનમાં સીધા ઘડી શકાય; ડ્રાઈવરનું ધંધાવવાનું વધારવાની જરૂર નથી.

## મુખ્ય લક્ષણો

- ડ્રાઈવર એ જ કોન્ટેક્સ્ટ છે: `OpenOpt::new(driver)` ડ્રાઈવર યાદ રાખે છે, `open` સીધું `File` ને આપે છે; `File` એકસાથે `AsyncReadAtRent`, `AsyncWriteAtRent` અને `AsDriverFile` અમલ કરે છે, ઓફસેટ પ્રમાણે વંચન કર્સર ધકેલતું નથી, અને અનેક વાચકો એક જ હેન્ડલ કોમન કરી શકે છે.
- ત્રિ-સ્તર સિંક: `sync_data` ફક્ત ડેટા ડહીને છે, `sync_barrier` મેટાડેટા પણ ડિસ્ક પર લાવે છે, `sync_all` ડિવાઈસ રાઈટ કેશ પછી સુધી જાય છે (macOS પર તે `F_FULLFSYNC` છે).
- સેક્ટર આધું-સંયોજન: `DirectBufWriter` અંદર એક સેક્ટર-સેલિન બફર રાખે છે, સંપૂર્ણ સેક્ટર લખાય એટલે તરત ડિસ્ક પર નાખે છે; `flush` વખતે `FlushMode` મુજબ છેલ્લી બ્લોક પૂરી કરે છે—ઝેરો ફિલ કરો, અથવા મૂળ સેક્ટર ફરી વંચીને તેના અંતિમ બાઈટસ સમાવો. ગરમ પાથમાં કોઈ હીપ એલોકેશન નથી.
- પૂલેડ સ્ટ્રિમિંગ વંચન-લેખન: `FileBufReader` અને `FileBufWriter` [BufPool](https://docs.rs/hio_buf) માંથી જોઈએ તેટલે બ્લોક્સ ધંધાવે છે, ખાલી થતાં હાથે લાવે છે, નીશ્ચલ હેન્ડલ્સ મેમરી રોકતે નથી.
- ક્રોસ-ડિપેન્ડન્સિ ન હોય તેવું ઝીરો-કોપિ: `send_file` ફક્ત `SendFileDriver`, `AsDriverFile` અને `AsDriverSock` ની મર્યાદામાં છે, પહેલા ચકાસે કે ફાઈલ અને સોકેટ એક જ ડ્રાઈવરમાંથી આવ્યા છે, પછી બેકએન્ડને `sendfile`, `SPLICE` અથવા `TransmitFile` ઉશ્કેરવા માટે આપે છે; આ પેકેજ તેથી કોઈ નેટવર્ક પ્રોટોકોલ પેકેજ પર આધાર રાખતું નથી.
- હેન્ડલ રેખીય માલિકી: `close` હેન્ડલ વાપરે છે અને ડ્રાઈવરના અસિંક્રનસ ક્લોઝની રાહ જુએ છે; વિનાશ `file_drop` દ્વારા કૉલિંગ થ્રેડ પર સિંક્રનસ રીતે હેન્ડલ મુક્ત કરે છે, શૂન્ય અલોકેશન, અને એક્ઝિક્યુટર પર કોઈ નિર્ભરતા નથી.

## મૉડ્યુલ રૂપરેખ

- `src/error.rs`: `FsError` ના `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` શાખાઓ, `Result` એલિયાસ અને `std::io::Error` પરથી રૂપાંતર.
- `src/opt.rs`: `OpenOpt` ચેઇન્ડ બિલ્ડર, વંચન-લેખન, સર્જન, એક્સક્લુસિવ સર્જન, ટ્રંકેશન, એપેન્ડ, ડાયરેક્ટ વ્રાઈટ, કેશ-મુક્ત અને પરમિશન બિટ્સ સમાવે.
- `src/file.rs`: `File` નું ખોલવું, સ્થિર-બિંદુ ટ્રાન્સફર, ફિલ વ્રાઈટ અને ડ્રેઈન વ્રાઈટ, સિંક, ટ્રંકેશન, રિસર્વેશન, હિંત, મેટાડેટા અને બંધ.
- `src/op.rs`: પૂરી ફાઈલ વંચન-લેખન અને ડિરેક્ટરી મેનેજમેન્ટ મુક્ત ફંક્શનો, ડ્રાઈવર અને પાથ સ્વીકારે છે.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` અને `FileBufWriter`.
- `src/send_file.rs`: `send_file` અને `send_file_fallback`.
- `examples/fs_direct.rs`: નોન-બફરેડ લેખનમાં એકમ-સંખ્યા ટુકડા લખવા અને પછી પૂલેડ રિડર દ્વારા પાછી વંચીને ચકાસણીનું સંપૂર્ણ ડેમો.

## વ્યવહારુ ઉદાહરણ

નીચે સંપૂર્ણ ચાલકું ઉદાહરણ `examples/fs_direct.rs` ને યોગ્ય છે:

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

## ઇન્ટરફેસ

### ખોલવું

`OpenOpt` ની દરેક પદ્ધતિ બિલ્ડર ખર્ચે અને પાછી આપે છે, `open` બિલ્ડરને ધંધાવીને ખોલણ પૂર્ણ કરે છે. `direct(true)` બેકએન્ડની પ્રાથમિક નોન-બફરેડ ટ્રાન્સફર માંગે છે; ડિવાઈસ પૂર્ણ કરી ન શકે તો ખોલણ સીધું નિષ્ફળ થાય છે, ધીમા રીતે પેજ કેશ પર પાછું જવાને બદલે, કોલરનો ડિગ્રેડેશન બ્રાન્ચ હંમેશા પહોંચી શકાય તેવો છે.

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

`raw_opt` નીચલા `hio_trait::OpenOpt` ને કાઢે છે, `driver` બાંધેલા ડ્રાઈવરને કાઢે છે.

### સ્થિર-બિંદુ ટ્રાન્સફર અને સ્ટોરેજ ગવર્નન્સ

`File::read_at` અને `write_at` દરેક એક વાર ટ્રાન્સફર શરૂ કરે છે, વાસ્તવિક બાઈટ નંબર અને બફર પાછો આપે છે. `read_exact_at` અને `write_all_at` અંદર લૂપ કરે છે, દરેક વાર માત્ર અધેવલિલ ભાગને એ જ બફરનાં ડિયુ સાથે આપે છે, સંપૂર્ણ પ્રક્રિયામાં કોઈ બાઈટ કોપિ નથી.

`sync_data`, `sync_barrier`, `sync_all` ત્રણ સ્તરની ટકાવ સાથે સંબંધિત છે; `set_len` ટ્રંકેટ કરે અથવા વિસ્તારે, `allocate` ફાઇલ લંબાવ્યા વગર જગ્યા અલગ રાખે, `advise` એક્સેસ મોડના સૂચન આપે, `stat` મેટાડેટા વાંચે, `close` હેન્ડલ વાપરે અને રિલીઝની રાહ જુએ છે; વિનાશ `file_drop` દ્વારા સિંક્રનસ રીતે પાછું લાવે છે, બંને ટ્રેક ડેસ્ક્રિપ્ટર લીક કરતા નથી.

`File::open` રીડ-ઓનલી રીતે ખોલે છે, `File::create` લખે છે અને ટ્રંકેટ કરે છે, `File::from_raw` બેકએન્ડ દ્વારા પહેલેથી ખોલેલા હેન્ડલનું હાવો-પાવું લે છે.

### સેક્ટર લેખન

`DirectBufWriter::new` 4KB સેક્ટર વપરાય છે, `with_sector` 4KB પાછળથી કોઈપણ 2 ની શક્તિ સ્વીકારે છે, અમાન્ય મૂલ્ય `FsError::InvalidSectorSize` પાછું આપે છે.

`write` કોઈપણ લંબાઈનો સ્લાઈસ સ્વીકારે છે, સંપૂર્ણ સેક્ટર લખાય એટલે તરત ડિસ્ક પર નાખે છે; `flush` છેલ્લી બ્લોક પૂરી કરે છે, પછી પણ લેખન ચાલુ રાખી શકાય છે; `close` પૂર્ણ કરે છે, જોઈએ તે પ્રમાણે લખેલી લંબાઈ સુધી ટ્રંકેટ કરે છે અને બંધ કરે છે. લેખન નિષ્ફળ થાય તો તે સેક્ટર અંદર મુજળ રહે છે, આગલી `write` અથવા `flush` પહેલા ફરી પ્રયત્ન કરશે, કોલરને પાછું સબમિટ કરવાની જરૂર નથી.

`flush_mode` પૂર્ણિતીની રીત પસંદ કરે છે: `FlushMode::ZeroPad` ફક્ત ઝેરો ફિલ કરે છે, `FlushMode::ReadModifyWrite` પહેલા મૂળ સેક્ટર ફરી વંચે છે, લોજિકલ અંત પછીના પહેલેથી જાહેર બાઈટસ સમાવે છે. `sync_on_flush` દરેક ડિસ્ક પર નાખ્યા વખતે ડિવાઈસ રાઈટ કેશ સુધી પહોંચી જાય છે. `exact_len` ફાઈલ લંબાઈને લોજિકલ લેખન લંબાઈ સમાન રાખે છે, ફક્ત ઝેરો ફિલ પર અસર કરે છે—રિડ-મોડિફાઈ-વાઈટનો ઉદ્દેશ્ય જ સેક્ટરના અંતિમ ભાગને સમાવવાનો છે.

### પૂલેડ સ્ટ્રિમિંગ વંચન-લેખન

`FileBufReader::new` 64KB બ્લોક્સ વપરાય છે, `with_class` `SizeClass` નિર્દેશ કરે છે. `fill_buf` વર્તમાન વિન્ડો ધંધાવે છે, `consume` પ્રેફિક્સ પાછો આપે છે, `read` અને `read_exact` કોલરનાં સ્લાઈસમાં સીધું કોપિ કરે છે. વિન્ડો ખાલી થાય એટલે તરત બફર પાછો આપે છે; `release_idle` વંચાયા વગરની વિન્ડો પણ બફર પૂલને પાછી આપે છે અને ફાઈલ ઓફસેટને વંચાયા વગરના બાઈટસ સુધી પાછો ખેંચે છે, આગળ વંચતાં તે ફરી મેળવશે.

`FileBufWriter::new` અને `with_class` વાપરવાનું સમાન છે. `write_all` બાઈટસને પૂલ બ્લોકમાં તાત્કાલિક રાખે છે, સંપૂર્ણ થાય એટલે સબમિટ કરે છે; `flush` બાકીનાં બાઈટસ સબમિટ કરે છે અને બફર પાછો આપે છે. ટૂંકું વંચન થોભેલા ઓફસેટથી ફરી વંચે છે, `Interrupted` અંદર ફરી પ્રયત્ન કરે છે, બફર બ્લોક તેથી ફરી ધંધાવાતો નથી.

નોન-બફરેડ ફાઈલ્સ માટે `DirectBufWriter` વાપરો: પૂલેડ વ્રાઈટર `flush` વખતે એક સેક્ટરની નીચેની લંબાઈ સબમિટ કરી શકે છે.

### ઝીરો-કોપિ ફાઈલ ટ્રાન્સફર

`send_file` `AsDriverFile` અને `AsDriverSock` સ્વીકારે છે, બંને એક જ ડ્રાઈવર હાથમાં હોવાની ચકાસણી પછી કર્નલ ટ્રાન્સફરનાં લૂપ શરૂ કરે છે, જ્યાં સુધી માંગેલી લંબાઈ પહોંચે અથવા ફાઈલનો અંત મળે, વાસ્તવિક ટ્રાન્સફર થયેલા બાઈટસ પાછાં આપે છે.

`send_file_fallback` ફક્ત `AsyncWriteRent` ધરાવતાં ટ્રાન્સફર માટે છે: 64KB પ્રમાણે બફર પૂલમાંથી બ્લોક ધંધાવે છે, વંચીને તરત લખે છે, બ્લોક દરેક સબમિશન પછી પાછો આવે છે. દરેક વંચનનું લેખન-ક્ષેત્ર માંગેલાં અંતરાને સીમિત થાય છે, ડ્રાઈવર અંતરની બહાર વંચતું નથી.

### મુક્ત ઓપરેશન

`read` પૂરી ફાઈલ વંચે છે, `write` પૂરી ફાઈલ ઓવરવાઈટ કરે છે, `metadata` પાથ મેટાડેટા વંચે છે, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` અને `read_dir` એ જ નામ ધરાવતાં ડિરેક્ટરી ઓપરેશનો સાથે સંબંધિત છે, `list_file_li` ફક્ત ડિરેક્ટરીમાં નિયમિત ફાઈલોનાં નામ આપે છે.
