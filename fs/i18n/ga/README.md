[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

Ciseal comharchórais chomhaid asincrónach hio.

Clúdaíonn sé riachtanais uile an innill stórála maidir le diosca trí oscailt amháin, péire aistrithe ag suíomh seasta agus tacar oibríochtaí saora: léamh agus scríobh de réir fritháirimh, trí leibhéal marthanachta, áirithint spáis, leideanna maidir le taisce, cruthú comhadlainne, athainmniú agus liostáil.

Níl aon tiomsú coinníollach de réir an chórais oibriúcháin sna comhéadain ar fad; is féidir leis na glaonna céanna insamhlóir i gcuimhne a thiomáint, chomh maith le cúlchríocha kqueue, io_uring agus IOCP.

Ceanglaítear roghanna oscailte le tiománaí áirithe, agus filleann siad `File` go díreach. Cuireann `File` tréithe léasa ag suíomh seasta i bhfeidhm, agus mar sin ní gá do chúntóirí ginearálta cineál sonrach tiománaí a ainmniú.

Comhcheanglaíonn `DirectBufWriter` slisní beaga de fhad ar bith ina seachtair iomlána, agus scríobhann sé chuig comhad a osclaíodh gan maolánú iad. Ní fháigheann `FileBufReader` ná `FileBufWriter` ach bloc amháin ar iasacht ón linn mhaolán ag an am céanna, agus ní choinníonn láimhseálacha maolán a thuilleadh nuair nach bhfuil siad in úsáid go sealadach.

Ní thionscnaíonn `send_file` aistriú eithne ach amháin nuair a bhaineann an comhad agus an soicéad leis an tiománaí céanna; soláthraíonn `send_file_fallback` idirchur linn-bhunaithe do chúlchríocha nach bhfuil sendfile acu.

Tá saolré neamhspleách ag gach paraiméadar conaire. Is féidir conairí áitiúla gearrshaolré a thabhairt go díreach d’aon oibríocht, gan iasacht an tiománaí a leathnú amach.

## Príomhghnéithe

- An tiománaí mar chomhthéacs: coinníonn `OpenOpt::new(driver)` an tiománaí, agus filleann `open` `File` go díreach; cuireann `File` `AsyncReadAtRent`, `AsyncWriteAtRent` agus `AsDriverFile` i bhfeidhm araon. Ní bhogann léamh de réir fritháirimh an cúrsóir ar aghaidh, agus is féidir le roinnt léitheoirí an láimhseáil chéanna a chomhroinnt.
- Trí leibhéal sioncronaithe: ní scríobhann `sync_data` ach na sonraí chuig an diosca, scríobhann `sync_barrier` na meiteashonraí chuig an diosca chomh maith, agus téann `sync_all` thar thaisce scríofa an ghléis (is é sin `F_FULLFSYNC` ar macOS).
- Comhcheangal uathoibríoch seachtar: coinníonn `DirectBufWriter` maolán seachtar-ailínithe go hinmheánach, agus a luaithe a líontar seachtar iomlán scríobhtar chuig an diosca é. Ag `flush`, líontar an bloc deiridh de réir `FlushMode`—le nialais, nó léitear an seachtar bunaidh ar ais chun na bearta ag a eireaball a choinneáil. Níl aon leithdháileadh chairn ar an gconair the.
- Léamh agus scríobh sruthaíoch linn-bhunaithe: faigheann `FileBufReader` agus `FileBufWriter` bloic ar iasacht ó [BufPool](https://docs.rs/hio_buf) de réir mar is gá, agus tugtar ar ais iad a luaithe a dhraenáiltear iad; ní choinníonn láimhseálacha díomhaoin cuimhne mhaolánach.
- Nialaschóipeáil gan spleáchais trasphacáistí: ní chuireann `send_file` srianta ach ar `SendFileDriver`, `AsDriverFile` agus `AsDriverSock`. Fíoraíonn sé ar dtús go dtagann an comhad agus an soicéad ón tiománaí céanna, agus ansin tugann sé don chúlchríoch `sendfile`, `SPLICE` nó `TransmitFile` a spreagadh; mar sin níl an pacáiste seo ag brath ar aon phacáiste prótacail líonra.
- Úinéireacht líneach ar láimhseáil: ídíonn `close` an láimhseáil agus fanann sé leis an tiománaí í a dhúnadh go neamhshioncronach; nuair a scriostar í, scaoiltear an láimhseáil go sioncronach trí `file_drop` ar snáithe an ghlaoigh, gan aon leithdháileadh agus gan brath ar fheidhmítheoir.

## Struchtúr na modúl

- `src/error.rs`: brainsí `Io`, `Closed`, `InvalidSectorSize` agus `DriverMismatch` de chuid `FsError`, ailias `Result` agus comhshó go `std::io::Error`.
- `src/opt.rs`: tógálaí slabhrúil `OpenOpt`, a chlúdaíonn léamh agus scríobh, cruthú, cruthú eisiach, teasnú, iarcheangal, scríobh díreach, modh gan taisceáil agus giotáin ceadanna.
- `src/file.rs`: oscailt `File`, aistrithe ag suíomh seasta, léamh líonta agus scríobh draenála, sioncronú, teasnú, áirithint, leideanna, meiteashonraí agus dúnadh.
- `src/op.rs`: feidhmeanna saora chun comhaid iomlána a léamh agus a scríobh agus chun comhadlanna a bhainistiú; glacann siad le tiománaí agus le conair.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` agus `FileBufWriter`.
- `src/send_file.rs`: `send_file` agus `send_file_fallback`.
- `examples/fs_direct.rs`: taispeántas iomlán ina scríobhtar smután de mhéideanna corra gan maolánú, agus ansin léitear ar ais iad le léitheoir linn-bhunaithe chun iad a fhíorú.

## Sampla úsáide

Freagraíonn an sampla iomlán inrite thíos do `examples/fs_direct.rs`:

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

## Comhéadain

### Oscailt

Ídíonn gach modh de chuid `OpenOpt` an tógálaí agus cuireann sé ar ais é, agus faigheann `open` an tógálaí ar iasacht chun an oscailt a chríochnú. Éilíonn `direct(true)` ar an gcúlchríoch aistrithe neamh-mhaolánaithe a chumasú go dúchasach; mura féidir leis an ngléas é seo a shásamh, teipeann ar an oscailt go díreach seachas titim ar ais go ciúin ar thaisce leathanach, agus mar sin is féidir teacht i gcónaí ar bhrainse ísghrádaithe an ghláchteora.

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

Faigheann `raw_opt` an `hio_trait::OpenOpt` bunúsach, agus faigheann `driver` an tiománaí atá ceangailte.

### Aistrithe ag suíomh seasta agus rialú stórála

Tionscnaíonn `File::read_at` agus `write_at` aistriú amháin an ceann, agus filleann siad líon iarbhír na mbeart agus an maolán. Lúbann `read_exact_at` agus `write_all_at` go hinmheánach, agus ní thugann siad gach uair ach an chuid nach bhfuil próiseáilte fós do radharc ar an maolán céanna; ní chóipeáltar bearta ar bith le linn an phróisis ar fad.

Freagraíonn `sync_data`, `sync_barrier` agus `sync_all` do thrí leibhéal seasmhachta; gearrann `set_len` nó leathanann, comhshónaíonn `allocate` spás gan an comhad a fhadhú, leagann `advise` patrún rochtana, léann `stat` an mhéidshonraí, íonn `close` an uaireadár agus fanann le scaoileadh; díghníomhaíonn trí `file_drop` go sioncronach, agus ní sceallaíonn curthach ar cheann amháin den dá bhealach.

Osclaíonn `File::open` comhad go léamh amháin, osclaíonn `File::create` le haghaidh scríofa agus teasnú, agus glacann `File::from_raw` seilbh ar láimhseáil atá oscailte cheana ag an gcúlchríoch.

### Scríobh seachtar

Úsáideann `DirectBufWriter::new` seachtair 4KB, agus glacann `with_sector` le cumhacht ar bith de 2 nach lú ná 4KB; filleann luach neamhbhailí `FsError::InvalidSectorSize`.

Glacann `write` le slisní de fhad ar bith, agus a luaithe a líontar seachtar iomlán scríobhtar chuig an diosca é. Líonann `flush` an bloc deiridh, agus is féidir leanúint de scríobh ina dhiaidh sin. Líonann `close` an bloc, teasnaíonn sé go fad na scríofa de réir mar is gá, agus dúnann sé. Má theipeann ar scríobh, fanann an seachtar sin i stór inmheánach go sealadach; déanfaidh an chéad `write` nó `flush` eile iarracht arís ar dtús, agus ní gá don ghláchteoir é a chur isteach arís.

Roghnaíonn `flush_mode` modh an líonta: ní dhéanann `FlushMode::ZeroPad` ach líonadh nialas, agus léann `FlushMode::ReadModifyWrite` an seachtar bunaidh ar ais ar dtús chun na bearta stóráilte atá ann cheana i ndiaidh na deireadh loighciúla a choinneáil. Cinntíonn `sync_on_flush` go dtéann gach scríobh diosca thar thaisce scríofa an ghléis. Cinntíonn `exact_len` go bhfuil fad an chomhaid cothrom le fad loighciúil na scríofa, agus ní bhíonn sé i bhfeidhm ach le líonadh nialais—is chun eireaball an tseachtair a choimeád atá léamh-mionathrú-scríobh.

### Léamh agus scríobh sruthaíoch linn-bhunaithe

Úsáideann `FileBufReader::new` bloic 64KB, agus sonraíonn `with_class` an `SizeClass`. Tugann `fill_buf` an fhuinneog reatha ar iasacht, tugann `consume` an réimir ar ais, agus cóipeálann `read` agus `read_exact` go díreach isteach i slisní an ghláchteora. A luaithe a léitear an fhuinneog go folamh, tugtar an maolán ar ais láithreach. Tugann `release_idle` fuinneog nach bhfuil léite go folamh fós ar ais don linn mhaolán freisin, agus cuireann sé fritháireamh an chomhaid ar ais go dtí na bearta neamhléite, agus gheobhaidh an chéad léamh eile iad arís.

Úsáidtear `FileBufWriter::new` agus `with_class` ar an mbealach céanna. Stórálann `write_all` bearta go sealadach i mbloc linne, agus cuirtear isteach é a luaithe a líontar é. Cuireann `flush` na bearta atá fágtha isteach agus tugann sé an maolán ar ais. Leanann an léamh tar éis gearrléamh ón bhfritháireamh inar stad sé, déantar `Interrupted` a atriail go hinmheánach, agus ní fháightear bloc maolánach ar iasacht arís dá bharr sin.

Maidir le comhaid neamh-mhaolánaithe, bain úsáid as `DirectBufWriter`: d’fhéadfadh an scríbhneoir linn-bhunaithe fad atá níos lú ná seachtar amháin a chur isteach ag `flush`.

### Aistriú comhaid le nialaschóipeáil

Glacann `send_file` le `AsDriverFile` agus `AsDriverSock`; fíoraíonn sé go mbaineann siad araon leis an tiománaí céanna, agus ansin lúbann sé aistrithe eithne a thionscnamh go dtí go seachadtar an fad iarrtha nó go sroichtear deireadh an chomhaid, agus filleann sé líon iarbhír na mbeart a aistríodh.

Tá `send_file_fallback` dírithe ar aistrithe nach bhfuil ach `AsyncWriteRent` acu: faigheann sé bloic 64KB ar iasacht ón linn mhaolán, léann sé as agus scríobhann sé láithreach, agus tugtar an bloc ar ais tar éis gach cur isteach. Cúngaítear raon inscríofa gach léithe chuig an eatramh iarrtha, agus mar sin ní léifidh an tiománaí lasmuigh den eatramh.

### Oibríochtaí saora

Léann `read` an comhad iomlán, forscríobhann `write` an comhad iomlán, agus léann `metadata` meiteashonraí na conaire. Comhfhreagraíonn `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` agus `read_dir` d’oibríochtaí den ainm céanna ar chomhaid agus ar chomhadlanna, agus ní fhilleann `list_file_li` ach ainmneacha na gcomhad rialta faoi chomhadlann.
