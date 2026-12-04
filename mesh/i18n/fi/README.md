# hio_mesh

hio-ajonaikakomponentin ydinten välinen viestintäkerros, tarkoitettu muistia jakaville moniydin- ja lankaan sidottuja ajonaikaympäristöjä varten. Se ylläpitää kullekin ydinparille suunnattua yhden tuottajan ja yhden kuluttajan kanavaa, kullekin ydylle ulkoisten tuottajien rinnakkaiskirjoituksia varten inboxin sekä unen reunaa, joilla koordinoitaa ydinten välistä herättämistä.

Kanavien ja inboxien yläpuolella kerros tarjoaa kolme alijärjestelmää: `SockDispatcher` jakaa kuuntelupuolella vastaanotetut sitoutumattomat pistorasiat kuormituksen mukaan ydinyksikoille; `SpawnHub` luo inboxit ydintä kohti ja jakaa ne worker- ja client-komponentteihin, `SpawnClient::spawn_on` lähettää `!Send`-futeren suoritettavaksi määritettyyn ydylle; `Sharded<T>` pitää kullakin ydylle omalla lankallaan yhden `!Send`-palveluintanssin ja tarjoaa ydinten välisten kutsujen sisäänkäynnin. Nämä polut siirtävät vain omistusta, eivät jakaa tehtävätilaa.

## Ydintoiminnot

- Joutena allokoitu suunnattu SPSC-matriisi: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokoii vain `core_cnt²` kpl `CachePad<LazySpscRing<T>>`-otsikoita, ja sarkasslotit allokoitiin vasta ensimmäisessä kirjoituksessa. Ei-viestivä suunnatut parit ja käyttämättömät diagonaalit eivät vie slot-muistia. `CachePad` on suorittu 128 tavun alignointiin x86_64:llä ja aarch64:llä, joten naapuruksiset suunnatut parit eivät kilpaile cachepiireistä. Matriisi on `!Sync`, ja `split` eristää jokaiselle ydinkulle ainutlaatuisen `CoreEndpoint`-pään; pää on `Send` mutta `!Sync`, mikä takaa, että jokaisella sarkas-kanavaa täsmälleen yksi tuottajaisie ja yksi kuluttajaisie.
- Segmentoitu, laatikointia vaille MPSC-inbox: `MpscInbox<T>` säilyttää arvot suoraan `hio_queue::MpscSeg<T>`:llä, ei allokoita ennen ensimmäistä jonotusta, vakiovirtaukseen 64-slotilohkoja käytetään uudelleen ja varataan kaksi varalohkoa, eikä enää paketa jokaiselle viestille laatikkoon. Jonotus alkaa operaatiolla `pending_cnt.fetch_add(1, Release)` ja arvon kirjoittamisella; unen reunan uudelleentarkistus ei ohita julkaisussa olevaa alusta; `try_pop` suorittaa `fetch_sub(1, AcqRel)` poiston jälkeen, ja jos kohtaa varattu mutta julkaisematon alku, se takautuu sen sijaan että pyörähtäisi tyhjästi, ja `trim_spare` voi palauttaa varalohkot. Tuottaja kirjoittaa `MpscPush<'_, T>`:n kautta, ja inbox säilyy `!Sync`-muotoisena, joten yhden kuluttajan rajoitus pätee.
- Unteilän herätys: `CoreWakeGate<R>` koordinoi kummankin puolen neljällä tilalla: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING` ja `CORE_NOTIFIED`. Tilakone käyttää uudelleen `hio_queue::SleepGate`:tä ja sulkee saman Dekkerin reunan suorittimen ja muiden hio-komponenttien kanssa. Tuottaja julkaistaan ensin viestin, suorittaa `light_barrier`:n ja lukee tilan; vain `CORE_SLEEPING -> CORE_PENDING`-reuna kutsuu `RemoteWake`:n ydinohjelmaan, ja vasta kun backend on hyväksynyt, tila asetetaan `CORE_NOTIFIED`:ksi. Tuottaja, joka törmää `CORE_PENDING`:iin, odottaa tämän varauksen valmistumista eikä pidä toimittamatonta varausta ilmoitettuna; jos herätys epäonnistuu, reuna palautetaan `CORE_SLEEPING`:iin, ja seuraava tuottaja (kutsujan uudelleenyritys) käynnistää herätyksen uudelleen. Kuluttajan `prepare_sleep` siirtyy ensin unitilaan (operaatio sisältää prosessin kirjoituspenkaan tyhjennäksen), sitten uudelleentarkistaa jonon, ja vain kun varmasti ei ole työtä, sallii pysähtymisen; pysähtymisen palautumisen jälkeen kutsutaan `finish_sleep`. `WakeMatrix<R>` tallentaa kullekin ydylle erillisen välimuistirivivalinnaisen portin, joka voidaan luoda itsenäisesti `new`:llä tai jaetaan suorittimen `CoreState`:n kanssa `new_with_state`:lla.
- Etäsuoritus `!Send`-futures: `SpawnClient::spawn_on`-rajoitteet ovat `F: AsyncFnOnce() -> T + Send + 'static` ja `T: Send + 'static`. Sulkkeen ympäristö ja tulostus vaativat lankojen välistä siirtoa, mutta sulkkeen koostama future kohdeydylle voi olla `!Send`, ja se voi pitää `Rc`-ta, `Cell`-ta tai `RefCell`-ta. Kohdeydin suorittaa sulkeen kun lanka on siirtynyt `CoreContext`:iin ja ajoittaa futeren `try_spawn_local`:llä; panicin jaetaan ja muunnetaan `MeshError::TaskPanicked`:iksi. Tulos palautetaan `RemoteJoinHandle<T>`:n kautta, joka perustuu `hio_queue::Oneshot`:iin lukottomaan yksiarvoiseen kanavaan. Kohdeydin julkaista tuloksensa ilman lukitusta, ja sen voi odottaa alkuperäisessä ydylle, kolmannessa ydylle tai ulkoisessa suorittimessa; kahvalluksen hylkäys vain purkaa odotuksen, ei peruuta tehtävää.
- Symmetrinen osituskonteeri: `Sharded<T>` rakentaa kullekin ydylle omalla lankallaan `!Send`-palveluintanssin. `invoke_on` / `invoke_on_all` / `map_reduce` suorittavat ydinten välisten kutsujen ja kokoavat tulokset. `stop` tyhjennää ensin tehtävät ja palauttaa sitten yksitellen. `invoke_on` lähettää herätyksen vain kerran: tehtävän jonotuksen jälkeen osan omalla juuriherättämillä merkitsee samanaikaisesti kohdefuturin ja herättää silmukan. Osan silmukka ja pysäytysviesti käyttävät samaa lukotonta heräyssijaa; vanhan herättämillän korvauksessa vanha laatikko liitetään vain eläkeytelistalle ja vapautetaan vasta kun sijaa puretaan. `start_with_arg` vastaanottaa ydintä kohti argumentit, `start_with_enter` asettaa ohjainrakenteen jälkeen entry guardin, joka elää yhdessä työskentelylankaa loppuun asti ja kattaa `init`- sekä kaikki kutsut; `start_with_enter_tick` mahdollistaa osien suorittimen käyttämään kutsujan ajonaikakomponentin ajastimen syklejä.
- Pistorasioiden jakelu: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` määrittää ydinten lukumäärän, rengaskapasiteetin, herätysmatriisin ja valintastrategian. `split` palauttaa kullekin ydylle yhden `SockCorePort`:in, jaetun `Arc<CoreLoadTable>`:n ja `Arc<WakeMatrix<R>>`:n. `CoreLoadTable` sisältää kullekin ydylle välimuistirivivalin `AtomicU32`:n; `SelectPolicy::PowerOfTwo` suorittaa vain kaksi löysää lukua ja valitsee kohteen vakioajassa, `RoundRobin` käyttää portin omaa kursoria, `LeastLoaded` tekee lineaarisen etsinnän; satunnaislähde on `fastrand::Rng` ja siemen kutsujan antama. Jokaisella jakelulla `OwnedConnGuard::acquire` varaa ensin kohteen kuormauspaikan; renkaan täydentyessä, peruutuksessa tai sulkemisessa palautus tapahtuu automaattisesti kirjeen purkautuessa. Kohdeydin hankkii `AdoptedSock<S>`-esimerkin `try_recv_from`:in tai `drain_inbox`:n kautta; kuormauslaskuri säilyy pistorasian elinaikana. Kun vahti vapautetaan, kyseisen ydinten laskuri vähennetään yhdellä, ja ilman muita yhteyksiä se palautetaan nollaan.

## Tiedostojen rakenne

- `src/lib.rs`: moduulien julistukset, crate-juuren uudelleenjulkaisut, crate-tason dokumentaatio ja globaalit lint-rajoitukset.
- `src/error.rs`: `MeshError`-virhevariantit ja `Result<T>`-alias.
- `src/spsc.rs`: `MeshSpscMatrix` ja ydinkohtainen pää `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ja tuottajakäsittely `MpscPush`.
- `src/wake.rs`: `CoreWakeGate`:n neljän tilan reunat ja `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` ja `hio_queue::Oneshot`:hin perustuva `RemoteJoinHandle`.
- `src/sharded.rs`: `Sharded<T>`-symmetrinen osituskonteeri, kaksivaiheinen käynnistyminen ja entry guardin elinkaari.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ja `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send`-futureiden etäsuorituksen ja ydinkohtaisen socket-hajautuksen kattava esitelmä.

## Käyttö ja rajapinnat

Seuraava täysin ajettava esimerkki vastaa tiedostoa `examples/spawn_dispatch.rs`:

```rust
///! Suorita `!Send`-future työydylle ja jaa pistorasiaita meshin ydinten välillä.

use std::{
  cell::Cell,
  error::Error,
  future::Future,
  io,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::RemoteWake;

/// Vastaanota etäsuoritettu työydin.
const SPAWN_CORE: usize = 0;

/// Jätettävien pistorasioiden lukumäärä jakelijalle.
const CONN_CNT: usize = 16;

/// Jakelijan kattama ydinten lukumäärä.
const CORE_CNT: usize = 3;

/// Rengaskapasiteetti: jokainen jaettu pistorasia mahtuu, eikä täyden jonon vuoksi tapahdu palautuksia.
const RING_CAP: usize = CONN_CNT;

/// Työlankaa kohta käsiteltävien työhakemusten ja tehtävien budjetti jokaisella kierroksella.
const BUDGET: usize = 32;

/// Simuloitu lineaarinen pistorasia: ei ole `Copy`, joten se siirretään jakelussa kuten oikea deskriptori.
struct MockUnboundSock {
  /// Tiedostodeskriptorin tilalla oleva yksilöllinen tunniste.
  fd_id: usize,
}

/// Pistorasian tunnisteesta johdettu deterministinen vastapuolen osoite.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Rajaamatonta kanavaa tukeva herätyskahva.
///
/// Herätys, joka lähetetään unen uudelleentarkistuksen ja pysähtymisen välillä, jää jonoon, joten
/// työydin ei esty johtuneesta ilmoituksesta.
#[derive(Clone)]
struct ParkWake {
  /// Herättää pysähtynyt työydin.
  tx: Sender<()>,
}

impl ParkWake {
  /// Luo työydin säilyttämän vastaanottopään ja vastaavan kahvan.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Luo kahvan ydylle, joka ei koskaan pysäy.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> io::Result<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Paikanomainen tehtävän herättäjä odotussydintä varten.
struct ThreadWake {
  /// `block_on`:ssä estetty lanka.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Ajoita `fut`-futura kutsujalankalla suoritusvalmiuteen.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Tyhjennä yhden ydylle jaetut työhakemukset ja paikalliset tehtävät kunnes `stop`-lippu asetetaan.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` suorittaa ensin jonotetut työhakemukset ja sitten unen portin
    // alla uudelleentarkistaa inboxin ja paikallisen jonon, ja vasta sitten sallii pysähtymisen.
    let may_park = worker
      .run_step(BUDGET, || !ctx.ready().borrow().is_empty())
      .expect("run step");
    ctx.drive_budget(BUDGET);
    if may_park {
      if ctx.ready().borrow().is_empty() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep().expect("finish sleep");
    }
  }
}

/// Suorita `!Send`-future `SPAWN_CORE`:llä ja odota tulosta.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  let handle: RemoteJoinHandle<u32> = client.spawn_on(SPAWN_CORE, async move || {
    // Kaksi `Rc<Cell>`-paikanomaista muuttujaa tekee futeren `!Send`-muotoiseksi; molemmat ovat vain
    // luoduja ja käytettyjä työydylle, koskaan kutsujalankalla.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Vapauta pysähtynyt työydin, jotta sen silmukka havaitsee pysäytyslipun.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Jaa simuloitua pistorasiaa kaksoistodennäköisyydellä ja tarkista kuormauksen vapautuminen.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Ydin 0 toimii vastaanottajana: jokainen pistorasia valitaan kaksoistodennäköisyydellä
  // -strategialla ja siirretään kohdeydin suunnatun renkaan kautta.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Jokainen portti tyhjennää omalle ydylle lähetetyt pistorasiat.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Vastaanotettujen pistorasioiden hylkäys vapauttaa kaikki vartijat ja nollaa kuormauspöydän.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Suunnittelutausta

Ydinten välisten viestinnän yleisiä lähestymistapoja on kaksi: globaalin jonon jakaminen tai kullekin ydinparille luodaan erillinen kanava. Globaali jono vaatii globaalia synkronointia, ja ydinten kasvaessa kilpaileminen kiihtyy. Erilliset kanavat rajoittavat kilpailun yhden ydinparin välille, mutta `core_cnt²` rengaskanavan slotien muistitarve voi ylittää todellisen viestinnän määrän merkittävästi. `hio_mesh` säilyttää erillisten kanavien lukottoman luonteen ja siirtää samalla slotien allokaation ensimmäiseen kirjoitukseen: kiinteä kustannus on vain `core_cnt²` rengaskanavan päätä ja `core_cnt` herätysporttia, ja todellinen kustannus kasvaa aktiivisten suuntautuneiden parien mukaan. Tyhjät ydinparit eivät allokoia slotteja eikä synny välimuistirivien kilpailua.

Unteilän muotoilu huomioi kummankin puolen kustannusten epäsymmetrian. Tuottaja suorittaa viestiä kohden vain yhden `light_barrier`-operaation ja yhden tilan lukutapahtuman. `CORE_RUNNING`- tai `CORE_NOTIFIED`-tarkoitetut eivät synny järjestelmäkäyttöä; kuluttaja suorittaa pysähtymistä kohden vain yhden `heavy_barrier`-operaation ja sulkee unen tilaan siirtymisen jälkeisen jonon uudelleentarkistuksella heikon herätyksen ikkunan. Vain `CORE_SLEEPING`:stä `CORE_PENDING`:iin varaavan tuottajan kutsuu backendin herätyksen, ja vasta kun backend on hyväksynyt, julkaistaan `CORE_NOTIFIED`. Epäonnistumisen tapauksessa palataan `CORE_SLEEPING`:iin, ja seuraavan tuottajan ilmoitus käynnistää herätyksen uudelleen. `CORE_PENDING`-tilassa varaamassa oleva tuottaja odottaa varauksen lopullista varmistumista ennen päätöstä, joten ei voi syntyä tilannetta, jossa "varattu mutta koskaan toimitamaton" reuna tulkittaisiin ilmoitettuna. Portti täytetään ydintä kohti erilliseen välimuistiriviin, joten tuottajan ilmoitus ei invalidoi viereisen ydinten unen tilaa.

Socketin sijoitus käyttää toisen asteen satunnaista valintaa: jokaisella kertaa luetaan vain kahden ydintä rentoja laskureita ja valitaan kevyempi, ei vaadi globaalia lukkoa eikä kaikkien ydinten atomikopiota. `CoreLoadTable`-laskurit ovat kukin itsenäisiä, ja valintatulos on vain sijoitussuositus, ei synkronointipiste; todellinen oikeellisuus takaa `OwnedConnGuard`, ja sarkastäytyminen, peruutus ja sulkeminen kumoavat yhden varaamisen täsmällisesti envelopeen purkautuessa. Valitsin tila jää porttiin paikalliselle ydinkulle, `PowerOfTwo` ja `RoundRobin` ovat vakioaikaisia, ja `LeastLoaded` on lineaarinen skannaus.
