[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio:n deterministinen kaaosbackendi, joka tukee yksiydistä tapahtulosilmua toistettavilla vikainjektioilla, pelkkään muistiin perustuvalla tiedostojärjestelmällä ja verkolla sekä manuaalisesti edistettävällä kellolla. Se sijoittaa completion-tyyppisten operaatioiden lähettämisen, valmiiksi saamisen, peruutuksen ja tilaamisen samaan testisilmuun, jotta zero-copy-, puferinvuokraus- ja sivun tilausradat voidaan toistuvasti todentaa ilman oikeaa ydintä.

## Keskeiset ominaisuudet

- Yksiydinen vikainjektio: kaikki operaatiot jonotetaan saman säieteen driveriin, ja siemenestä generoidaan sekava valmiiksi saaminen, lyhyt siirto, hallinnoitujen puferien loppu ja myöhästynyt valmiiksi saaminen.
- Sivuttu slottaulu: `PagedSlab` käyttää 4 kB:n sivuja 64 käynnissä olevan slotin tallentamiseen. Täysin tyhjät sivut vapautetaan jaksotetussa tai manuaalisessa tilauksessa, ja vesiraja perustuu eksponentiaaliseen liukuvasti keskiarvoon. Tilaus nostaa `gen_floor`-arvoa, jolloin myöhästynyt valmiiksi saaminen ei osu uudelleenkäytettyyn slotiin.
- Kaksivaiheinen zero-copy: `tcp_send_zc` vastaanottaa ensin valmiiksi saamisen `MORE`-merkillä, puferi on yhä ydintä pitämässä, minkä jälkeen `NOTIF` herättää tehtävän ja palauttaa saman puferin. Kun tehtävä hävitetään, `ManuallyDrop`-token jättää omistajuuden slotiin, ja vapautus tapahtuu vasta ilmoituksen saavuttua.
- Pelkkä muistipohjainen backend: `MockFs` tallentaa hakemistopuun ja tiedostojen sisällön, `MockNet` yhdistää stream-loppupisteet tavusilmukalla; datagrammit tukevat erittelyn lähetys- ja vastaanottopuolella, ositusoffloadin ja eksplisiittisen ruuhdanilmoituksen bitin.
- Muistipohjainen signaalien injektointi: `SignalState` ylläpitää `MockSignal`-kuuntelijoita slottien vapaalistalla, ja `inject_signal` sekä `inject_signal_err` salpaavat toimitukset ja viat signaalibittikartan mukaan; tapahtumia ei katoa peräkkäisten `await`-odotusten välissä, eikä järjestelmäkutsuja tai atomisia käskyjä tarvita.
- Manuaalinen kello: `MockClock` ei lue käyttöjärjestelmän aikaa; testisilmu edistää sitä askeleittain, ja kullakin askeleella kello etenee täsmälleen millisekunnin.
- Siementä toistettavuus: sama `ChaosCfg`-siemen tuottaa saman vikajärjestyksen, ja laskureiden sekä slottisivujen muutosten voi vertailla askeleittain.

## Tiedostorakenne

| Tiedosto                 | Sisältö                                                                                           |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Moduulien vienti; kaikki julkiset rajapinnat importoidaan pakkausrakista.                         |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` ja satunnaisvirtojen generointi.        |
| `src/clock.rs`           | `MockClock` ja millisekunnin nanosekuntivakio.                                                    |
| `src/wake.rs`            | `MockWake`, säiellokaalinen herätysrekisteröinti ja driverin numero.                              |
| `src/signal.rs`          | `SignalState`, `MockSignal` ja signaalislottien vapaa lista.                                |
| `src/topo.rs`            | `MockTopo` ja kiinteä 12 prosessorin topologia.                                                   |
| `src/fs.rs`              | `MockFs` pelkkä muistipohjainen hakemistopuu ja `MockFile`-käsike.                                |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ja `MockUnboundSock`.                      |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, operatioiden jono ja erilaiset asynkroniset tehtävät.               |
| `examples/mock_chaos.rs` | Täysi demo: topologia, zero-copy, peruutus, tiedostot, vuokraamat puferit, sivun tilaus ja kello. |

## Käyttö ja rajapinnat

```rust
//! Drives the deterministic chaos backend on one thread: probes the simulated
//! topology, sends with the two-stage zero-copy path, cancels a future while
//! the kernel still owns its buffer, streams a mock file onto a mock socket,
//! rents managed receive buffers and shrinks the 4KB slot pages.

use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IoDriver, NetDriver, OpenOpt, Placement, Platform,
  SendFileDriver, TcpDriver, Topology,
};

/// Seed of the reproducible fault stream.
const SEED: u64 = 0x5eed_cafe;
/// Payload of the zero-copy demonstration.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Payload written to the mock file.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Payload sent to the managed receive.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nanoseconds in one simulated millisecond.
const NS_PER_MS: u64 = 1_000_000;
/// Slots submitted in the page-shrink demonstration, above two 4KB pages.
const BURST_CNT: usize = 130;

/// Polls `fut` between loop steps until it completes.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// Prints the 12-CPU, two-node topology and one core placement.
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// Runs the two-stage zero-copy send and returns the same buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // First stage: the kernel posts `MORE` and keeps the buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Second stage: `NOTIF` wakes the future and hands the same buffer back.
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// Drops a zero-copy future while the kernel still owns its buffer.
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // The future is gone, yet the slot still owns the buffer.
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// Writes a mock file, reserves space and streams it onto a mock socket.
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(driver, driver.file_open(Path::new("/mock.bin"), opt)).expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// Rents managed receive buffers and tolerates the injected exhaustion.
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// Fills several slot pages, then returns the idle pages to the allocator.
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // Let the late completions of the recycled pages arrive and be discarded.
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// Reads both clocks and advances the driver time by hand.
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// Prints the counters collected by the chaos engine.
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(2)
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

Täysi toimiva demo: [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Rajapinnat

### Driver ja alusta

`MockPlatform` implementoi `Platform`-rajapinnan: `probe_topo` palauttaa `MockTopo`n, `new_driver` palauttaa driverin ja herätyskäsikkeen; assosiaattityypit `Topo`, `Wake` ja `Driver` ovat vastaisesti `MockTopo`, `MockWake` ja `MockDriver`.

`MockDriver` pitää koko testisilmun tilan, ja sitä voidaan käyttää vain luoneessaan säietehtävässä.

- `new` / `with_chaos`: luo rauhallisen driverin `DriverCfg`-mukaisesti tai mukana eksplisiittinen kaaosasetus; molemmat palauttavat `Rc<Self>`n ja `MockWake`n.
- `tick`: siirtää väliaikaisen jonon käynnissä olevaan listaan ja edistää yhden askeleen, palauttaen askeleella valmiiksi saaneiden operaatioiden määrän.
- `advance_clock` / `now_ns`: edistäyksen manuaalinen toimittaminen tai simuloitavan ajan lukeminen.
- `chaos_stat`: hakee laskureiden otoskohdan.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: käynnissä olevien slotien määrä, 4 kB:n sivujen määrä, generaation alaosa ja kumulatiivisesti tilattujen sivujen määrä.
- `tcp_pair` / `uds_pair`: luo yhden kytketyn stream-loppupisteparin.
- `set_direct_supported`: valitaan, hyväksytäänkö puferittomia avauksia.
- `take_wake_cnt` / `take_wake_record`: lukee ja nollaa säiellokaalisen herätysrekisterin; jälkimmäinen palauttaa samalla viimeisimmän omistajan säietehtävässä `wake_from_core`-menetelmällä rekisteröidyn lähtöydin.
- Implementoi `Clock`: `now_ns` ohjataan simuloituun kelloon.
- Implementoi `IoDriver`: `flush_submit` siirtää väliaikaisen jonon, `submit_wait` edistää yhden askeleen, `reclaim_idle` tilaa välittömästi tyhjät sivut, `local_wake` palauttaa tähän silmuun osoittavan herätyskäsikkeen.
- Implementoi myös `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ja `FsDriver`, sijoittaen tiedosto- ja sokettipyyntöjä samaan käynnissä olevaan listaan.

### Kaaosasetukset ja laskurit

`ChaosCfg` kuvaa vikojen esiintymistiheyttä; prosenttialueet leikataan 100:een `with_*`-menetöillä asetettaessa.

- `seed`: toistettavan satunnaisvirran siemen.
- `reorder_pct`: valmiiksi saamisten sekavien järjestyksten prosenttiosuus.
- `short_io_pct`: siirtojen katkaisujen prosenttiosuus.
- `short_max_len`: lyhyiden siirtojen enimmäispituus tavuina.
- `enobufs_pct`: hallinnoitujen puferien allokaation epäonnistumisten prosenttiosuus.
- `zc_notif_delay_max`: enimmäsviiveaskelien määrä zero-copy-ilmoituksen edellä.
- `stale_cqe_pct`: myöhästynyttä valmiiksi saamista jättävien operaatioiden prosenttiosuus.
- `reclaim_every_tick`: kuinka monen askeleen välein tyhjät sivut tilataan; nolla sammuttaa.
- `new`: rauhallinen asetukset ilman vikoja; `Default` vastaa `new(0)`:tä.
- `stress`: korkeajännitteiset asetukset: 40 % sekaannus, 35 % lyhyet siirrot, 64 tavua enimmäislyhyt, 15 % lopetus, 3 askeleen viive, 30 % myöhästymis, tilaus joka 16. askel.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: yksittäisen kentän ylivirtaus vastaavalle kentälle.

`ChaosStat` tallentaa laskureita: `submit_cnt` lähetysten määrä, `complete_cnt` valmiiksi saamisten määrä, `reorder_cnt` sekavien järjestyksten määrä, `short_io_cnt` lyhyiden siirtojen määrä, `enobufs_cnt` lopetusjen määrä (sekä poolin loppu että injektoidut lopetukset lasketaan mukaan), `zc_more_cnt` `MORE`-merkillä tapahtuneiden valmiiksi saamisten määrä, `zc_notif_cnt` ilmoitusvalmiiksi saamisten määrä, `cancel_cnt` käynnissä olevien tehtävien hävitetyt määrät, `orphan_drop_cnt` vapautettujen orvojen slotien määrä (valmiiksi saamisessa vapautetut orvot sekä tuhoamisessa vapautetut omistamattomat loput lasketaan mukaan), `stale_cqe_injected_cnt` injektoidut myöhästynyttä valmiiksi saamiset, `stale_cqe_ignored_cnt` hävitettyjen myöhästynyttä valmiiksi saamisten määrä, `reclaim_page_cnt` tilattujen sivujen määrä.

`MOCK_ENOBUFS_MSG` on injektoidun lopetuksen mukana kulkeva virheilmoitus; `is_enobufs` testaa, onko virhe kyseinen injektio – ehto on `OutOfMemory` ja viesti sisältää `ENOBUFS`.

### Topologia

`MockTopo` simuloi 2 NUMA-solmua, joista jokaisessa on 2 suorituskykyydintä ja 2 tehokykyydintä, jokaisella suorituskykyydillä 2 hyperthread-kahleisveljestä, yhteensä 12 logiista prosessoria.

- `new` / `with_cpu_li` / `Default`: luo oletuslogiikan tai kutsujan antaman prosessorilistan perusteella.
- `reset_pin`: tyhjennää nykyisen säieteen ydinliittymän rekisteröinnin.
- `Topology`: `probe` palauttaa kiinteän logiikan, `allowed_cpu_li` antaa prosessorilistan, `pin_current` rekisteröi nykyisen prosessorin, `pin_verify` tarkistaa rekisteröinnin.

### Herätys

`MockWake` on säienvälisen herättämisen käsike, joka implementoi `RemoteWake`.

- `wake` / `wake_from_core`: omistavassa säietehtävässä kerrytetään laskuri, ja `wake_from_core` rekisteröi myös lähtöydin; toisessa säietehtävässä molemmat kutsuvat vain `Thread::unpark` eivätkä muuta rekisteröitä.
- Driverin tuhoutumisen jälkeen saapuvat herätykset eivät luo uusia rekisteröintejä; säiellokaalinen rekisteröinti ei karkaa.
- `MockDriver::take_wake_record` lukee ja nollaa laskurit sekä viimeisimmän lähtöydin; `take_wake_cnt` palauttaa vain laskurin ja nollaa samoin rekisteröinnin.

### Kello

`MockClock` on monotoninen kello, joka ei lue käyttöjärjestelmän aikaa.

- `new`: pysähtyy nolla-ajankohdassa.
- `now_ns` / `tick_cnt`: nykyinen nanosekuntimäärä ja suoritettujen askelten määrä.
- `advance` / `advance_ns`: edistäyminen aikavälillä tai nanosekunteina, kyllästymislasku.
- `step_tick`: edistäyminen annetun nanosekuntimäärän ja askeltilannen kerrytys.
- `Clock::now_ns`: samanniminen perusmenetelmä, ohjataan samaan lukemiseen.

### Tiedostojärjestelmä

`MockFs` on `FsDriver`in takana oleva pelkkä muistipohjainen toteutus: juuri on `/`, polut jaetaan `/`- ja `\`-merkeillä ja `.` ja `..` poistetaan, jokainen avattu tiedosto vastaa käsikettä, ja hakemistoluettelo on nimien mukaisessa järjestyksessä. `MockFile` on numeroitu käsike, joka implementoi `Debug`.

- Avauksessa tarkistetaan `direct`, `create`, `create_new` ja `truncate`; tyypolun on oltava hakemisto, toistuva luonti palauttaa `AlreadyExists`.
- Luku ja kirjoitus tarkistavat avaukseen liitetyn tilan; lisäyskirjoitus osuu tiedoston loppuun; kirjoitus laajentaa tiedoston nollalla; `file_alloc` varaa vain kapasiteetin; `file_set_len` säätää pituutta.
- Hakemisto-operaatiot kattavat luomisen, rekursiivisen luomisen, tiedoston poiston, tyhjän hakemiston poiston, uudelleen nimeämisen, hakemiston synkronoinnin ja luettelon; juurihakemistoa ei voi poistaa eikä uudelleen nimetä, eikä hakemistoa voi siirtää oman alipuun sisään.
- Polku ei ole validia UTF-8:tä, alue ylittää osoiteavaruuden, tai hakemisto ei ole tyhjä – nämä karttuvat vastaaviin `io::ErrorKind`-arvoihin.

`FsDriver`in assosiaattityyppi `File` on `MockFile`, ja menetelmät ovat `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` sekä `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`in `send_file_raw` lukee simuloitua tiedostoa annetulta väliltä ja kirjoittaa stream-loppupisteeseen, palauttaen todellisen tavumäärän.

### Puferipooli ja soketit

`MockBufPool` luodaan `NetDriver::buf_pool_new`:llä ja tallentaa kiinteän määrän nollatavoitettuja lohkoja.

- `total_cap` / `buf_len` / `free_cnt`: lohkojen kokonaismäärä, tavut per lohko ja nykyiset vapaat lohkot.
- Lohkon haku epäonnistuu `ENOBUFS`-virheellä; injektoidu lopetus vie samaan virheeseen.
- `MockManagedBuf` on vuokrattu lohko: `as_slice` antaa alustettu etuliide, `cap` koko lohkon kapasiteetin; implementoi `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ja `SetLen`; tuhoamisessa lohko palautetaan pooliin.

`MockSock` on driveriin rekisteröity sokettikäsike. `MockUnboundSock` on driverin avattu mutta tapahtulosilmulle vielä luovuttamaton käsike; `sock_adopt` tarkistaa driverin ja omistajan säieteen, vieras käsike palauttaa `Unsupported`; omistamaton mutta hyväksytty käsike rekisteröidään omistajan säietehtävän tuhoamisessa, ja driveri vapauttaa lopun seuraavalla askeleella.

`NetDriver`in menetelmät ovat `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ja `sock_close`; kaksi standardikokkasin perusteltua menetelmää palauttaa `Unsupported`.

`TcpDriver` kattaa `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`; `tcp_connect_with` yhdistää ensin ja lähettää sitten puferin.

`UdpDriver` kattaa `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` ja `udp_send_gso`, lisäksi ei-estävät `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` ja `try_send_gso`. Oletusosituksen kuorma on 1472 tavua, datagrammien tilapäiset portit jaetaan alkaen 50000:sta.

`UdsDriver` kattaa `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`; polkurekisteri varmistaa, että sama polku sidotaan vain kerran, ja paikallinen osoite ilmaistaan määrittämättömällä osoitteella.

### Chaossimulaation laajentaminen

- `ExtChaosCfg` ja `ExtChaosStat`: injeektoivat kansionvalvontavirheet (`watch_overflow_pct`), sekaisinjäsennystä (`watch_reorder_pct`), tavulukittien konfliktit (`lock_conflict_pct`), UDS-kahvojen kiintiörajan (`handle_quota_cap`) ja ohjausviestin katkelman (`cmsg_trunc_pct`).
- Kattavuussopimus: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, kovavalinnaiset, symboliset valinnaiset, välikoodilukit, aikaleimat ja vektorin luku- ja kirjoitusoperaatiot), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ja `TtyDriver`; kaikki pysyvät ydinnopeudella ilman järjestelmä- ja atomikauppoja ja soveltuvat Mirin tiukoihin tarkistuksiin.
