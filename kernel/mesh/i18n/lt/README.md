# hio_mesh

hio veiklos tarpmiškerio ryšių sluoksnis, skirtas bendrosios atminties daugiabrandžioms ir gijoms priskirtoms veiklos laikinoms aplinkoms. Kiekvienai brandžių porai išlaiko vienkryptį vieno gamintojo ir vieno vartotojo kanalą, kiekvienam brandžiui išlaiko inbox, į kurį išoriniai gamintojai gali rašyti lygiagrečiai, ir miego riba koordinuoja tarpmiškerio pažadinimą.

Kanalų ir inbox pagrindu pateikiamos trys posistemės: `SockDispatcher` sklaido neprisijungtus takus, gautus iš klausos pusės, pagal apkrovą branduoliams; `SpawnHub` kiekvienam brandžiui sukuria inbox ir skaido į darbininką ir klientą, `SpawnClient::spawn_on` perduoda `!Send` ateitį nurodytam brandžiui vykdyti; `Sharded<T>` kiekvienam brandžiui specialiojoje gijoje laiko `!Send` paslaugos egzempliorių ir pateikia tarpmiškerio pakeitimo įėjimą. Visi šie keliai perduoda tik savininkystę, nesibendrina užduočių būsena.

## Pagrindinės savybės

- Leningi priskiriamos nukreiptos SPSC matricos: `MeshSpscMatrix::new(core_cnt, ring_cap)` priskiria tik `core_cnt²` `CachePad<LazySpscRing<T>>` antraščių, o slotų masyvas priskiriamas tik pirmojo rašymo metu. Nepanaudotos nukreiptos poros ir nepanaudota įstrižainė neužima slotų atminties. `CachePad` x86_64 ir aarch64 architektūrose išlyguojama pagal 128 baitų, todėl kaimyninės nukreiptos poros nesukelia kešos eilučių konfliktų. Matrica yra `!Sync`, `split` kiekvienam branduoliui išskiria vienintelį `CoreEndpoint`; galūnė yra `Send`, bet `!Sync`, užtikrinant, kad kiekviena žiedinė juosta turi tik vieną kūrėjo giją ir vieną vartotojo giją.
- Segmentuotas be dėžės MPSC inbox: `MpscInbox<T>` tiesiogiai su `hio_queue::MpscSeg<T>` saugo reikšmes, prieš pirmąjį įtraukimą nieko nepskiria, stabilūs srautai naudojami 64 langų blokais ir išlaikomi du atsarginiai blokai, nebebėta dėžiuojant kiekvieną žinutę. Įtraukimas pirmiausia `pending_cnt.fetch_add(1, Release)`, tada įrašoma reikšmė; miego ribos perpatikra nepraaleidžia skelbiamo elemento; `try_pop` po išėmimo `fetch_sub(1, AcqRel)`, susidūrus su užimta, bet nepaskelbta vieta, atsiliepiama, o ne tuščiai sukama, `trim_spare` gali grąžinti atsarginius blokus. Gamintojai rašo per `MpscPush<'_, T>`, pats inbox išlieka `!Sync`, vieno vartotojo apribojimas galioja.
- Miego ribos pažadinimas: `CoreWakeGate<R>` keturiomis būsena – `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` – koordinuoja abi puses; būsenų mašina pasinaudoja `hio_queue::SleepGate`, uždaro tą pačią Dekker ribą kaip vykdytojas ir kiti hio komponentai. Gamintojas pirmiausia paskelbia žinutę, atlikus `light_barrier` perskaityta būsena; tik siaura `CORE_SLEEPING -> CORE_PENDING` riba iškviečia `RemoteWake` pereinant į branduolį, tik galinei sistemai priėmus nustatoma `CORE_NOTIFIED`. Gamintojas, susidūręs su `CORE_PENDING`, laukia kol paskyrimas bus baigtas, nereiškia nenukelto paskyrimo kaip pranešto; nepavykus pažadinti, riba atstatoma į `CORE_SLEEPING`, kitas gamintojas (arba pakartojantis kreipimas) vėl paleidžia pažadinimą. Vartotojas `prepare_sleep` pirmiausia pereina į miego būseną (šis veiksmas savaime perrašo viso proceso rašymo buferį), tada perskaito eilę – tik kai tikrai nėra darbo leidžiama sustabdyti; grįvus iš sustabdymo iškviestas `finish_sleep`. `WakeMatrix<R>` kiekvienam brandžiui laiko nepriklausomą, cache eilutei derintą vartą – galima naudoti `new` nepriklausomai sukurti būseną arba `new_with_state` bendrinti vykdytojo `CoreState`.
- Nuotolinis `!Send` ateities vykdymas: `SpawnClient::spawn_on` apribojimai yra `F: AsyncFnOnce() -> T + Send + 'static` ir `T: Send + 'static`; užsklandos aplinka ir išvestis turi kirsti gijas, užsklando, sukurta tiksliniame brandžiuje, gali būti `!Send` ir gali turėti `Rc`, `Cell`, `RefCell`. Tikslinis branduolis, kai gija patenka į `CoreContext`, vykdo užsklandą ir su `try_spawn_local` tvarko ateitį; panikos imamos ir konvertuojamos į `MeshError::TaskPanicked`. Rezultatas grąžinamas per `RemoteJoinHandle<T>`, rankena remiasi `hio_queue::Oneshot` be spynės vienos reikšmės kanalu; tikslinis branduolis paskelbdamas rezultatą nesurakina, galima laukti pradiname branduolyje, trečiame branduolyje ar išoriniame vykdytoje; rankenos palikimas tik nutraukia laukimą, nekaima užduoties.
- Simetriškas segmentuotas konteineris: `Sharded<T>` kiekvienam brandžiui specialiojoje gijoje sukuria `!Send` paslaugos egzempliorių; `invoke_on` / `invoke_on_all` / `map_reduce` atlieka tarpmiškerius pakeitimus ir surenka rezultatus; `stop` pirmiausia ištuština užduotis, tada po vieną atgaivina. `invoke_on` siunčia pažadinimą tik kartą: užduočiai įtraukus į eilę, segmento pats šakninis žadintuvas vienu metu ženklinia tikslinę Ateitį ir pažadina ciklą; segmento ciklas ir sustabdymo signalas bendrina tą pačią be spynės pažadinimo vietą, keičiant seną žadintuvą sena dėžė tiesiog pakabinama iššūkimo grandinėje, laukiama kol vieta bus sunaikinta, ir tada atleidžiama. `start_with_arg` priima kiekvieno brandžio parametrus; `start_with_enter` po variklio sukūrimo įrengia įėjimo sargą, kuris gyvena su darbininku iki išeinimo, apimdamas `init` ir visus pakeitimus; `start_with_enter_tick` leidžia segmento vykdytojui tęsti kreipiančio veikla laikino laikmačio žingsnius.
- Takų skirstymas: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fiksuoja brandžių skaičių, žiedo talpą, pažadinimo matricą ir pasirinkimo politiką; `split` kiekvienam brandžiui pateikia `SockCorePort`, bendrinamą `Arc<CoreLoadTable>` ir `Arc<WakeMatrix<R>>`. `CoreLoadTable` kiekvienam brandžiui – cache eilutei derintas `AtomicU32`; `SelectPolicy::PowerOfTwo` atlieka tik du laisvus skaitymus ir pastoviu laiku pasirenka tikslą; `RoundRobin` naudoja porto privatų indikatorių; `LeastLoaded` atlieka tiesinį skenavimą; atsitiktinumo šaltinis – `fastrand::Rng`, sėklą pateikia kreipiantysis. Kiekvienas skirstymas pirmiausia su `OwnedConnGuard::acquire` užima tikslinio apkrovos blokelį; kai žiedas pilnas, atšaukiama arba uždoma, su konvėlio sunaikinimu automatiškai grąžinama. Tikslinis branduolis per `try_recv_from` arba `drain_inbox` gauna `AdoptedSock<S>`; tako gyvavimo laikotarpiu apkrovos skaitiklis išlieka, sargui atleidus šio brandžio skaitiklis sumažinamas vienetu, nebegavus kitų ryšių – grįžta į nulis.

## Failų išdėstymas

- `src/lib.rs`: modulio deklaracijos, crate šaknies perdavimas, crate lygmens dokumentacija ir globalūs lint apribojimai.
- `src/error.rs`: `MeshError` nesėkmės šakos ir `Result<T>` aliasas.
- `src/spsc.rs`: `MeshSpscMatrix` ir branduolio galūnė `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ir kūrėjo rankena `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` keturių būsenų riba ir `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` ir remiantis `hio_queue::Oneshot` `RemoteJoinHandle`.
- `src/sharded.rs`: `Sharded<T>` simetriškas segmentuotas konteineris, dviejų etapų paleidimas ir įėjimo sargavimo gyvavimo ciklas.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ir `SelectPolicy`.
- `examples/spawn_dispatch.rs`: nuotolinis `!Send` future vykdymas ir socketų pasiskirstymas branduoliams – pilnas demonstravimas.

## Naudojimas ir sąsaja

Žemiau esantis pilnai veikiamas pavyzdys atitinka `examples/spawn_dispatch.rs`:

```rust
//! Darbiniame branduolyje vykdyti `!Send` ateitį ir tarp tinklelio brandžių skirstyti takus.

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

/// Prijimti nuotoliniškai sukurtą darbinių branduolių.
const SPAWN_CORE: usize = 0;

/// Takų, perduodamų skirstytojui, skaičius.
const CONN_CNT: usize = 16;

/// Brandžių, kuriuos dengia skirstytojas, skaičius.
const CORE_CNT: usize = 3;

/// Žiedo talpa: kiekvienas paskirstytas takas telpa, niekada neatsitraukia dėl pilnos eilės.
const RING_CAP: usize = CONN_CNT;

/// Darbų ir užduočių biudžetas, kuriuos apdoroja darbininko gija kiekviename etape.
const BUDGET: usize = 32;

/// Simuliuojamas linijinis takas: nėra `Copy`, todėl skirstant juda kaip tikras deskryptorius.
struct MockUnboundSock {
  /// Unikalus identifikatorius, atstovaujantis failo deskryptoriui.
  fd_id: usize,
}

/// Determinuotas priešingos pusės adresas, išvestas iš tako identifikatoriaus.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Pažadinimo rankena, remiama neriboto kanalo.
///
/// Pažadinimas, išsiųstas tarp miego perpatikros ir sustabdymo, lieka eilėje, todėl
/// darbininko gija neįstringsta jau atliktame pranešime.
#[derive(Clone)]
struct ParkWake {
  /// Pažadinti jau sustabdytą darbininko giją.
  tx: Sender<()>,
}

impl ParkWake {
  /// Sukurti darbininko gijai priklausančią priėmimo pusę ir atitinkamą rankeną.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Sukurti rankeną brandžiui, kuris niekada nesustabdomas.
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

/// Lokalių užduočių žadintuvas, nutraukiantis laukiančios gijos sustabdymą.
struct ThreadWake {
  /// Gija, užstrigusi `block_on`.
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

/// Kreipiančiojoje gijoje varyti `fut` iki užbaigimo.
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

/// Vieniems branduoliams ištuštinti sukurto darbai ir lokaliai užduotys, kol nustatoma `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` pirmiausia vykdo eilėje stovinčius darbus, tada po miego vartų pilnos barjeros
    // perpatikrina inbox ir lokalias eilutes, ir tik tada leidžia sustabdyti.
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

/// Vykdyti `!Send` ateitį `SPAWN_CORE` ir laukti rezultato.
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
    // Du `Rc<Cell>` lokalūs kintamieji padaro šią ateitį `!Send`; abu tik
    // sukuriami ir naudojami darbininko branduolyje, niekada kreipiančiojoje gijoje.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Atleisti sustabdytą darbininko giją, kad jos ciklas pastebėtų sustabdymo ženklinį.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Skirstyti simuliuojamus takus dvisluoksnio atsitiktinio pasirinkimo metodu ir patikrinti apkrovos atleidimą.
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

  // Branduolis 0 veikia kaip priėmėjas: kiekvienas takas dvisluoksnio
  // politika pasirenkamas ir juda per tikslinio brandžio vienkryptį žiedą.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Kiekvienas portas ištuština takus, skirtus savo branduoliui.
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

  // Palikus priimtus takus, atleidžiami visi sargai ir apkrovos lentelė prilydoma nuliui.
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

## Projektavimo kontekstas

Tarpmiškerio ryšiai paprastai vykdomi dviem būdais: bendrinant vieną globalią eilę arba kiekvienai brandžių porai kuriant nepriklausomą kanalą. Globaliai eilei reikia visuotinio sinchronizavimo, kuo daugiau brandžių, tuo didesnis konfliktas; nepriklausomi kanalai riboja konfliktą tarp vienos brandžių poros, bet `core_cnt²` žiedų blokelio atmintis gali gerokai viršyti tikrąjį susisiekimo tūrą. `hio_mesh` išlaiko nepriklausomų kanalų be spynės savybę, kartu blokelio priskirimą atidėdamas iki pirmojo įrašo: fiksuota kaina – tik `core_cnt²` žiedų galva ir `core_cnt` pažadinimo vartai, faktinė kaina auga kartu su aktyviomis orientuotomis poromis. Nereikalinga brandžių pora nei priskiria blokelio, nei sukelia cache eilutės konflikto.

Miego ribos dizainas skirtas abiejų pusių kaštų asimetrijai. Gamintojas kiekvienai žinutei atlieka tik vieną `light_barrier` ir vieną būsenos skaitymą; `CORE_RUNNING` ar `CORE_NOTIFIED` tikslas nesukelia sistemos kvietimo; vartotojas kiekvieną kartą sustabdydamas atlieka tik vieną `heavy_barrier` ir eilės perpatikra po pereinimo į miego būseną užklopa prarasto pažadinimo langą. Tik gamintojas, pereinantis iš `CORE_SLEEPING` į `CORE_PENDING`, iškviečia galinės sistemos pažadinimą, tik galinei sistemai priėmus paskelbiama `CORE_NOTIFIED`; nepavykus, grįžtama į `CORE_SLEEPING`, vėlesnių gamintojų pranešimai vėl paleidžia šį pažadinimą. Gamintojas, susidūręs su `CORE_PENDING` bėgantiame paskyrime, palaukia kol jis bus baigtas prieš priimant sprendimą, todėl negali būti ribos, kai „paskyrta, bet niekada nenukelta" būtų laikoma pranešta. Vartai kiekvienam brandžiui nepriklausomai užpildomi cache eilute – vieno gamintojo pranešimas nepadaro kaimyninio brandžio miego būsenos nebeaktualia.

Socketų priskyrimas naudoja antrinę atsitiktinę pasirinkimą: kiekvieną kartą skaitomi tik dviejų branduolių atpalaiduoti skaitikliai ir parenkamas lengvesnis – globalaus spynų nei visų branduolių atominių snapshotu nereikia. `CoreLoadTable` skaitikliai yra nepriklausomi, pasirinkimas – tik priskyrimo rekomendacija, o ne sinkronizacijos taškas; tikrą korektiškumą užtikrina `OwnedConnGuard`, žiedo pilnumas, atšaukimas ir uždarymas su konvortu destrukcijos metu tiksliai grąžina vieną užimimą. Selektoriaus būsena kartu su portu lieka šiame branduolyje; `PowerOfTwo` ir `RoundRobin` – pastovus laiko, `LeastLoaded` – tiesinis skenavimas.
