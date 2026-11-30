[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio-ajonajan ydintenvälinen viestintäkerros, suunnattu jakamuistipohjaisiin moniydin- ja säiekosketuksiin. Se ylläpitää jokaiselle ydinparille suunnattua SPSC-kanavaa, jokaiselle ydinkolle postilaatikon, johon ulkoinen tuottaja voi kirjoittaa samanaikaisesti, ja koordinoi ydintenväliset herättämiset kolmen tilan nukkumisreunoilla.

Kanavien ja postilaatikkojen päällä tarjotaan kaksi alijärjestelmää: `SockDispatcher` hajauttaa kuuntelupuolelta saadut sitomattomat socketit ydinkoihin kuorman mukaan; `SpawnHub` luo ydinkohtaiset postilaatikot ja jakaa ne worker- ja client-rooleihin, ja `SpawnClient::spawn_on` lähettää `!Send`-futureen määräydinelle suoritettavaksi. Molemmissa reiteissä siirretään vain omistus, ei jaeta tehtävätilaa.

## Ydintoiminnot

- Joutena allokoitu suunnattu SPSC-matriisi: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokoii vain `core_cnt²` kpl `CachePad<LazySpscRing<T>>`-otsikoita, ja sarkasslotit allokoitiin vasta ensimmäisessä kirjoituksessa. Ei-viestivä suunnatut parit ja käyttämättömät diagonaalit eivät vie slot-muistia. `CachePad` on suorittu 128 tavun alignointiin x86_64:llä ja aarch64:llä, joten naapuruksiset suunnatut parit eivät kilpaile cachepiireistä. Matriisi on `!Sync`, ja `split` eristää jokaiselle ydinkulle ainutlaatuisen `CoreEndpoint`-pään; pää on `Send` mutta `!Sync`, mikä takaa, että jokaisella sarkas-kanavaa täsmälleen yksi tuottajaisie ja yksi kuluttajaisie.
- Sisään liitety MPSC-postilaatikko: `MpscInbox<T>` allokoii jokaiselle arvolle `#[repr(C)]`-envelopen, jossa linkkysolmu on kenttä nolla, joten yhteen jonoon laittamiseen liittyy vain yksi box-allokointi ja yksi lukittomaton `swap`. Jonoon laittaminen ensin lisää odottavien laskuria ja julkaisee sitten linkin; nukkumisreunan uudelleentarkistus ei ohita linkittämistä olevia elementtejä; kuluttajan `try_pop` käyttää perääntymistä kohdataessa `PopRes::Busy`-tilaa eikä pyöritä tyhjäänsä. Tuottaja kirjoittaa `MpscPush<'_, T>`-käsittelyn kautta, ja postilaatikko itsessään on `!Sync`, jolloin yksikkuluttajan ehto säilyy.
- Kolmen tilan nukkumisreunan herättäminen: `CoreWakeGate<R>` koordinoi molempia osapuolia tiloilla `CORE_RUNNING`, `CORE_SLEEPING` ja `CORE_NOTIFIED`. Tuottaja julkaisee ensin viestin, suorittaa `light_barrier`-eristeen ja lukee sitten tilan; vain `CORE_SLEEPING -> CORE_NOTIFIED`-reuna kutsuu `RemoteWake`-kutsua ydinohjelmistoon. Kuluttajan `prepare_sleep` siirtyy ensin nukkumistilaan, suorittaa `heavy_barrier`-eristeen ja tarkistaa jonon uudelleen; vasta todella tyhjällä jonolla luvataan keskeytys; keskeytyksen palattua kutsutaan `finish_sleep`. `WakeMatrix<R>` tallentaa jokaiselle ydinkulle itsenäisen, cachepiiriin suoritun portin, jonka voi luoda itsenäisesti `new`-menetelmällä tai jakaa suorittimen `CoreState`-tila `new_with_state`-menetelmällä.
- `!Send`-futureiden etäsuoritus: `SpawnClient::spawn_on` rajoitteet ovat `F: AsyncFnOnce() -> T + Send + 'static` ja `T: Send + 'static`; closure-ympäristö ja tulos tarvitsevat säieiden välisen siirron, ja closureen määräydissä koostettu future voi olla `!Send` ja pitää `Rc`, `Cell` tai `RefCell`. Kohdeydin suorittaa closureen, kun säie on siirtynyt `CoreContext`-tilaan, ja aikatauluttaa futureen `try_spawn_local`-menetelmällä; panicit otetaan haltuun ja muunnellaan `MeshError::TaskPanicked`-virheeksi. Tulos palautetaan `RemoteJoinHandle<T>`-käsittelynä, joka perustuu yksiarvoiseen atomislottiin; sitä voi odottaa alkuperäisessä ydissä, kolmannessa ydissä tai ulkoisessa suorittimessa; käsittelyn hylkääminen irrottaa vain odotuksen, ei perua tehtävää.
- Socket-hajautus: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` kiinnittää ydinmäärän, sarkaskapasiteetin, herättymatriisin ja valintapolitiikan, ja `split` antaa jokaiselle ydinkulle `SockCorePort`-pään, jaettavan `Arc<CoreLoadTable>`-kohteen ja `Arc<WakeMatrix<R>>`-kohteen. `CoreLoadTable` sisältää jokaiselle ydinkulle yhden cachepiiriin suoritun `AtomicU32`-laskurin; `SelectPolicy::PowerOfTwo` suorittaa vain kaksi rentoa lukua ja valitsee kohteen vakioajassa, `RoundRobin` käyttää porttiin yksityistä kursoria, ja `LeastLoaded` suorittaa lineaarin skannauksen. Jokainen hajautus alkaa `OwnedConnGuard::acquire`-kutsulla, joka varaa kohdeydin kuormalaskurin; kun sarkas täyttyy, toiminto perutaan tai suljetaan, envelopeen purkautuessa allokointi kumotaan automaattisesti. Kohdeydin hakee `AdoptedSock<S>`-kohteen `try_recv_from`- tai `drain_inbox`-menetelmällä; kuormalaskuri pysyy socketin eliniän ajan, ja guardin vapautuessa kohdeydin laskuri vähennetään yhdellä; laskuri palautetaan nollaan, kun ei ole muita yhteyksiä.

## Rakenne

- `src/lib.rs`: moduulien julistukset, crate-juuren uudelleenjulkaisut, crate-tason dokumentaatio ja globaalit lint-rajoitukset.
- `src/error.rs`: `MeshError`-virhevariantit ja `Result<T>`-alias.
- `src/spsc.rs`: `MeshSpscMatrix` ja ydinkohtainen pää `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ja tuottajakäsittely `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` kolmen tilan nukkumisreunat ja `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` ja yksiarvoinen palautuslotti.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ja `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send`-futureiden etäsuorituksen ja ydinkohtaisen socket-hajautuksen kattava esitelmä.

## Käyttöesimerkki

Seuraava täysin ajettava esimerkki vastaa tiedostoa `examples/spawn_dispatch.rs`:

```rust
//! Run a `!Send` future on a worker core and dispatch sockets across mesh cores.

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

/// Worker core that receives the remote spawn.
const SPAWN_CORE: usize = 0;

/// Sockets handed to the dispatcher.
const CONN_CNT: usize = 16;

/// Cores covered by the dispatcher.
const CORE_CNT: usize = 3;

/// Ring capacity: every dispatched socket fits without a queue-full rollback.
const RING_CAP: usize = CONN_CNT;

/// Jobs and tasks drained per worker turn.
const BUDGET: usize = 32;

/// Mock linear socket: not `Copy`, so dispatch moves it like a real descriptor.
struct MockUnboundSock {
  /// Unique identifier standing in for a file descriptor.
  fd_id: usize,
}

/// Deterministic peer address derived from the socket identifier.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wake handle backed by an unbounded channel.
///
/// A wake sent between the sleep recheck and the park stays queued, so the
/// worker never blocks on a notification that already happened.
#[derive(Clone)]
struct ParkWake {
  /// Signals the parked worker.
  tx: Sender<()>,
}

impl ParkWake {
  /// Creates a handle together with the receiver owned by the worker.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Creates a handle for a core that never parks.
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

/// Local task waker that unparks the awaiting thread.
struct ThreadWake {
  /// Thread blocked in `block_on`.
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

/// Drives `fut` on the calling thread until it completes.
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

/// Drains spawn jobs and local tasks for one core until `stop` is set.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` runs queued jobs, then rechecks the inbox and local queue
    // under the sleep gate's full barrier before arming the park.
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

/// Runs a `!Send` future on `SPAWN_CORE` and awaits its result.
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
    // The two `Rc<Cell>` locals make the future `!Send`; both are created and
    // used on the worker core, never on the calling thread.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Releasing the parked worker lets its loop observe the stop flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispatches mock sockets with power-of-two choices and checks load release.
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

  // Core 0 plays the acceptor: every socket is placed by the power-of-two
  // policy and moved through the directed ring of its target core.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Every port drains the sockets addressed to its own core.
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

  // Dropping the adopted sockets releases every guard and zeroes the table.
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

Ydintenvälistä viestintää on kaksi yleistä lähestymistapaa: jakaa yksi globaali jono tai perustaa jokaiselle ydinparille itsenäinen kanava. Globaali jono vaatii globaalia synkronointia, ja ydinmäärän kasvaessa kilpailu kiristyy; itsenäiset kanavat rajavat kilpailun yhden ydinparin sisälle, mutta `core_cnt²` sarkaskanaavaa vie slot-muistia, joka voi ylittää todellisen liikenteen. `hio_mesh` säilyttää itsenäisten kanavien lukittoman luonteen samanaikaisesti siirtämällä slot-allokoinnin vasta ensimmäiseen kirjoitukseen: kiinteä kulu on vain `core_cnt²` sarkasotsikkoa ja `core_cnt` herätysporttia, ja todellinen kulu kasvaa aktiivisten suunnattujen parien mukaan. Tyhjillään olevat ydinparit eivät alloko slot-muistia eikä aiheuta cachepiirikilpailua.

Nukkumisreunan suunnittelu huolehtii kahden osapuolen kustannusten epäsymmetriasta. Tuottaja suorittaa jokaisessa viestissä yhden `light_barrier`-eristeen ja yhden tilalukutarkistuksen; toimiva tai jo ilmoitettu kohde ei laukaise järjestelmäkutsua. Kuluttaja suorittaa jokaisessa keskeytyksessä yhden `heavy_barrier`-eristeen ja tarkistaa jonon uudelleen nukkumistilaan siirtymisen jälkeen, peittäen hävitty herätysikkunan. Vasta viestit, jotka todella ylittävät `CORE_SLEEPING -> CORE_NOTIFIED`-reunan, kutsuvat backendin herättämisen; näin korkean läpimenoaikatien polku pysyy käyttäjätilassa, ja tyhjä polku maksaa ydinohjelmiston hinnan. Portit suorittavat itsenäisen cachepiirin ydintä kohti, joten yhden tuottajan ilmoitus ei kumoa naapurisydin nukkumistilaansa.

Socketin sijoitus käyttää toisen asteen satunnaista valintaa: jokaisella kertaa luetaan vain kahden ydintä rentoja laskureita ja valitaan kevyempi, ei vaadi globaalia lukkoa eikä kaikkien ydinten atomikopiota. `CoreLoadTable`-laskurit ovat kukin itsenäisiä, ja valintatulos on vain sijoitussuositus, ei synkronointipiste; todellinen oikeellisuus takaa `OwnedConnGuard`, ja sarkastäytyminen, peruutus ja sulkeminen kumoavat yhden varaamisen täsmällisesti envelopeen purkautuessa. Valitsin tila jää porttiin paikalliselle ydinkulle, `PowerOfTwo` ja `RoundRobin` ovat vakioaikaisia, ja `LeastLoaded` on lineaarinen skannaus.
