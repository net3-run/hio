# hio_mesh

hio ajakirjastuse tuumadevaheline kanalisatsioonikiht, suunatud jagatud mäluga mitme tuumaga ja lõigabinditud ajakirjastustele. See hoob iga tuupairi jaoks suunatud ühe tootja ühe tarbija kanali, iga tuuma jaoks sisselaski, kuhu välised tootjad saavad konkureerivalt kirjutada, ning koordineerib une servadega tuumadevahelist ärkama.

Kanaalide ja sisselaskide kohal pakub kolm alamsüsteemi: `SockDispatcher` jaotab kuulja poolt saadud sidumata sokle tuumade vahel koormuse järgi; `SpawnHub` loob iga tuuma jaoks sisselaski ja jagab need töötajaks ja kliendiks, `SpawnClient::spawn_on` suunab `!Send` future'i määratud tuuma täitmiseks; `Sharded<T>` hoiab iga tuuma jaoks eraldatud lõigul ühe `!Send` teenuseinstantsi ja pakub tuumadevahelist väljakutsuste sissepääsu. Need rajad edastavad ainult omandust ega jaga ülesannete olekute.

## Põhjatomused

- Passiivselt jaotatav suunatud SPSC maatriks: `MeshSpscMatrix::new(core_cnt, ring_cap)` eraldab ainult `core_cnt²` `CachePad<LazySpscRing<T>>` pead, slotimassiivid jaotatakse esimesel kirjutamisel. Suletud suunatud paared ja kasutamata diagonaal ei hõivi slotimällu. `CachePad` on x86_64 ja aarch64 arhitektuuridel 128-baasiline joondatud, naabrpaared ei konkureeri puhverririda pärast. Maatriks on `!Sync`, `split` jagab südamike kaupa ainulaadse `CoreEndpoint`i; lõpp on `Send` aga `!Sync`, tagades, et igas ringis on üks tootjalõim ja üks tarbijalõim.
- Lõigutud kasti ilma MPSC sisselask: `MpscInbox<T>` salvestab väärtused otse `hio_queue::MpscSeg<T>` kujul, ei allokeeri enne esimest sissepaigutamist, püsiv voog kordab kasutust 64 slotti osadena ja hoiab kaks varuribana, iga sõnumit ei kasti enam. Sissepaigutus käivitub `pending_cnt.fetch_add(1, Release)` järelmängimisega väärtuse kirjutamise eel, une serva ümberkontroll ei jäta välja avaldamist ootavaid elemente; `try_pop` eemaldamisel `fetch_sub(1, AcqRel)` ja juba hõivatud, kuid veel avaldamata elemendi puhul taganeb selle asemel, et tühikäigul pööritada, `trim_spare` võimaldab tagastada varuribad. Tootjad kirjutavad `MpscPush<'_, T>` kaudu, sisselask ise jääb `!Sync`-iks ja üksik tarbijas piirang kehtib.
- Une serva ärkamine: `CoreWakeGate<R>` koordineerib mõlemat poolt nelja oleku kaudu: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; olekumasin kordab kasutust `hio_queue::SleepGate`-ist, sulgema sama Dekker servi teiste hio komponentidega ja täituriiga. Tootjad avaldavad sõnumi esmalt, loevad oleku `light_barrier`-i järelmängimisel; ainult `CORE_SLEEPING -> CORE_PENDING` kitsas serv käivitab `RemoteWake`-i kernelisse, backendi vastuvõtmisel määratakse `CORE_NOTIFIED`. `CORE_PENDING`-i tabav tootja ootab selle vastuvõtmise lõppemist, ei loeta saatmata vastuvõtmist teavitatuks; ärkamise puudumisel tagastatakse serv `CORE_SLEEPING`-i, järgmine tootja (või väljakutsuja kordus) käivitab ärkamise uuesti. Tarbija `prepare_sleep` liigub esmalt unekeskmesse (see operatsioon sisaldab protsessi kirjutamispuhvri taastamist), seejärel ümberkontrollib veerus, ainult tõelise töö puudumisel lubab peatuda; peatumise tagasilükkamisel käivitub `finish_sleep`. `WakeMatrix<R>` hoiab iga tuuma jaoks sõltumatu puhvertiida joondatud värava, saab kasutada `new`-i sõltumatu oleku loomiseks või `new_with_state`-i täituri `CoreState` jagamiseks.
- Kaugtäitmine `!Send` future: `SpawnClient::spawn_on` piirang on `F: AsyncFnOnce() -> T + Send + 'static` ja `T: Send + 'static`, sulgemise keskkond ja väljund vajavad lõigudevahelist üleminekku, sulema määratud tuumas ehitatud future võib olla `!Send`, võib hoida `Rc`, `Cell`, `RefCell`. Määratud tuum käivitab sulema lõigu sisenemisega `CoreContext`-i ja ajastab future `try_spawn_local`-ga; panic koondatakse ja muudetakse `MeshError::TaskPanicked`-iks. Tulemus tagastatakse `RemoteJoinHandle<T>` kaudu, see käesolek põhineb `hio_queue::Oneshot` lukuta ühe väärtuse kanalis, määratud tuum ei kinni tulemust avaldades, saab ootada algse tuuma, kolmanda tuuma või välist täituriiga; käesoleku loobumine lõpetab ainult ootuse, ei tühista ülesannet.
- Sümmeetriline katkadkonteiner: `Sharded<T>` loob iga tuuma jaoks eraldatud lõigul ühe `!Send` teenuseinstantsi, `invoke_on` / `invoke_on_all` / `map_reduce` teevad tuumadevahelised väljakutsed ja viivad tulemused kokku, `stop` tühjendab esmalt ülesanded ja seejärel kogub need üksikult tagasi. `invoke_on` käivitab ärkama ainult ühe korrani: ülesande sissepaigutamisel katkaste oma juuräärkaja tähistab siht Future'i ja äratab tsükli korraga; katkatsükkel ja peatussignaal jagavad sama lukuta ärkamissloti, vanat ärkajat asendades riputatakse vanast kastist pensionilejäänud sidele, vabastatakse alles sloti hävitamisel. `start_with_arg` vastuvõtab iga tuuma parameetrid, `start_with_enter` paigaldab draivi loomisel sisenemisvalve, mis elab töölõiguni lõpuni ja hõlmab `init`-i ja kõiki väljakutseid; `start_with_enter_tick` võimaldab katkastele täituriil kasutada väljakutsuja ajakirjastuse takti.
- Sokkide jaotamine: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fikseerib tuumade arvu, rõnga mahutavuse, ärkamismaatriksi ja valikustrateegia, `split` annab iga tuuma jaoks ühe `SockCorePort`-i, jagatud `Arc<CoreLoadTable>`-i ja `Arc<WakeMatrix<R>>`-i. `CoreLoadTable` on iga tuuma jaoks puhvertiida joondatud `AtomicU32`; `SelectPolicy::PowerOfTwo` teeb ainult kaks vaba lugemist ja valib sihi konstantse ajaga, `RoundRobin` kasutab portaali omavat kursorit, `LeastLoaded` teeb lineaarse skaneerimise; juhuslikusallikas on `fastrand::Rng`, seemet annab väljakutsuja. Iga jagamisel `OwnedConnGuard::acquire` hõivab esmalt sihtkoormuse slotti, rõnga täitumisel, tühistamisel või sulgemisel veekirja hävitamisel toimub automaatne tagasilükkamine. Sihttuum saab `try_recv_from`-i või `drain_inbox`-i kaudu `AdoptedSock<S>`-i, sokli eluajal koormusloendur säilib, valve vabastamisel vähendatakse selle tuuma loendurit ühe võrra, puuduliste teiste ühenduste puhul nulliks.

## Failide paigutus

- `src/lib.rs`: moodulide deklareerimine, crate juure reeksport, crate tasandi dokumentatsioon ja globaalsed lint piirangud.
- `src/error.rs`: `MeshError` mitmed ebaõnnestumise harud ja `Result<T>` pseudonim.
- `src/spsc.rs`: `MeshSpscMatrix` ja iga südamiku lõpp `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ja tootja käsitlus `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` neli oleku servad ja `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` ja `hio_queue::Oneshot`-il põhinev `RemoteJoinHandle`.
- `src/sharded.rs`: `Sharded<T>` sümmeetriline katkadkonteiner, kahe faasi käivitamine ja sisenemisvalve elutsükkel.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ja `SelectPolicy`.
- `examples/spawn_dispatch.rs`: kaugtäitmine `!Send` future'i ja südamike kaupa soketi jaotuse täielik demonstratsioon.

## Kasutamine ja liides

Järgmine täielik täidetav näide vastab `examples/spawn_dispatch.rs`ile:

```rust
//! Töötuuma käivitamine `!Send` future ja sokkide jaotamine võrgu tuumade vahel.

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

/// Võtab vastu kaugelt genereeritud töötuum.
const SPAWN_CORE: usize = 0;

/// Sokkide arv, mis jagatakse jaotajaga.
const CONN_CNT: usize = 16;

/// Tuumade arv, mida jaotaja katavad.
const CORE_CNT: usize = 3;

/// Rõnga mahutavus: iga jagatud sokel mahub, ei saa täissilmi tõttu tagasi lükata.
const RING_CAP: usize = CONN_CNT;

/// Iga tsükli tööliikide ja ülesannete eelarve, mida töölõik töötleb.
const BUDGET: usize = 32;

/// Lineaarne sokli simulatsioon: mitte `Copy`, seega liigub jagamisel nagu tegelik kirjeldaja.
struct MockUnboundSock {
  /// Failikirjeldaja asendav unikaalne identifikaator.
  fd_id: usize,
}

/// Sokli identifikaatorist tuletatud deterministlik vastaspoola aadress.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Piiramata kanali poolt toetav ärkamiskäesolek.
///
/// Une ümberkontrolli ja peatumise vahel väljastatud ärkamine jääb veerusse, seega
/// töölõik ei blokeeru juba toimunud teavitamisel.
#[derive(Clone)]
struct ParkWake {
  /// Äratada juba peatatud töölõik.
  tx: Sender<()>,
}

impl ParkWake {
  /// Loon töölõiku hoiatava vastuvõtja ja vastava käesoleku.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Loon käesoleku tuumale, mis ei kunagi peatu.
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

/// Vabasta ootava lõigu peatamise kohalik ülesande ärkaja.
struct ThreadWake {
  /// Blokeerib lõiku `block_on`-is.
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

/// Juhib `fut` väljakutsuja lõigul kuni lõpuni.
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

/// Tühjenda ühe tuuma genereeritud tööd ja kohalikud ülesanded, kuni `stop` määratakse.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` käivitab esmalt ridadele ootavad tööd, seejärel une lukuga täisbarjääri all
    // ümberkontrollib sisselaski ja kohalikku veerus, alles siis lubab peatuda.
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

/// Käivitada `SPAWN_CORE`-il `!Send` future ja oota tulemust.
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
    // Kaks `Rc<Cell>` kohalikku muutujat muudavad selle future `!Send`-iks; mõlemad
    // looda ja kasutata ainult töötuumal, kunagi väljakutsuja lõigul.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Vabasta peatatud töölõik, et selle tsükkel näeks peatumislipu.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Jagada simuleeritud sokle kahe juhusliku valikuga ja kontrolli koormuse vabanemist.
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

  // Tuum 0 toimib vastuvõtjana: iga sokel valitakse kahe
  // juhusliku strateegiaga ja liigutatakse sihttuuma suunatud rõnga kaudu.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Iga portaal tühjendab oma tuumale saadetud sokid.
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

  // Loobumine vastu võetud sokkidest vabastab kõik valve ja viib koormustabeli nulli.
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

## Kujunduse taust

Tuumadevahelise kanalisatsiooni jaoks on kaks tavalist lähenemist: jagada üks globaalne veerus või luua iga tuupairi jaoks sõltumatu kanal. Globaalne veerus nõuab globaalset sünkronisatsiooni, mida rohkem tuume, seda raskem on võitlus; sõltumatud kanalid piiravad võitlust ühe tuupairi vahel, kuid `core_cnt²` rõnga slotti mälumahu suurus võib ületada tegeliku kanalisatsiooni kogust. `hio_mesh` hoiab sõltumatu kanali lukuta omaduse, viivitades samal ajal slotti allokeerimist esimese kirjutamiseni: fikseeritud kulu on ainult `core_cnt²` rõnga pea ja `core_cnt` ärkamisluku, tegelik kulu kasvab aktiivsete suunatud paaridega. Tühja tuumaga paared ei allokeeri slote ega tekita puhvertiida võitlust.

Une serva disain suunab mõlemat poolt kulu asümmeetriale. Tootjad teevad iga sõnumi kohta ainult ühe `light_barrier`-i ja ühe olekuluengu, `CORE_RUNNING` või `CORE_NOTIFIED` siht ei käivita süsteemikutsust; tarbija teeb iga peatumise kohta ainult ühe `heavy_barrier`-i ja sulgeb unekeskmesse sisenemisjärgse veerusümmberkontrolliga kaotatud ärkamise akna. Ainult `CORE_SLEEPING`-ist `CORE_PENDING`-i vastuvõtva tootja käivitab backendi ärkama, backendi vastuvõtmisel avaldab `CORE_NOTIFIED`-i; ebaõnnestumisel tagastatakse `CORE_SLEEPING`-i, hilisemate tootjate teavitused käivitavad selle ärkamise uuesti. `CORE_PENDING`-i käigus olevat vastuvõtmist tabav tootja ootab selle lõppemist enne otsustamist, seega ei tekita «vastuvõetud, kuid kunagi ei jõudnud» serva, mida peetakse teavitatuks. Lukud täidavad iga tuumaga sõltumatult puhvertiid, ühe tootja teavitamine ei tühista naabertuuma unekeskust.

Soketi paigutuses kasutatakse kaheikvaliku meetodit: igal korral loetakse ainult kahe südamiku lõdva loendurit ja valitakse kergem – globaalset lukku ei ole vaja ega kõigi südamike aatomsnappi. `CoreLoadTable` loendurid on omavahel iseseisvad; valiku tulemus on vaid paigutusvihje, mitte sünkroniseerimispunkt. Tõeline õigsus on tagatud `OwnedConnGuard`i kaudu: ringi täitumine, tühistamine ja suletamine käivitavad kirju destrueerimisel täpselt ühe hõibe tagasivõtmise. Valiku olek jääb porta kaupa käesolevasse südamikku; `PowerOfTwo` ja `RoundRobin` on konstantse ajaga, `LeastLoaded` on lineaarne skaneerimine.
