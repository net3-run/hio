# hio_exec

hio egy magos ütemezési magja. Egy operációs rendszerszál kizárólagosan birtokol egy kivitelmagot; a feladatok, a készlista, az időkerék és a blokkolómedence mind ennek a szálnak a tulajdonát képezik. Az ütemezési forró úton nem használnak zárat, és nem adnak ki atomi utasítást.

Felé három dolgot nyújt: feladat létrehozása és ébresztése, határidő szerinti feladat-ébredés, valamint a blokkolási hívások magon kívüli szálakra való delegálása. A befejeítési eseményeket a hívó drivere adja, így ugyanaz a mag fut valós platform-drivereken és tisztán memórialapú determinisztikus teszt backendeken is.

## Teljesítmény-értékelés

${ ./bench.md }

## Főbb jellemzők

- Eltolott referenciaszámlálás: a 56 bájtosságú feladatfejl a tulajdonos szálban szokványos számlálót használ; csak a magok közti klónozott ébresztők távoli számlálót használnak. A helyi ébresztés, a klónozás és a felszabadítás mind megszokott olvasási-írási műveletek.
- Oldalszeményű feladatorok: 128 és 2048 bájtos öt méretosztály 16 bájtos szakra igazítva 16 KiB-os oldalakról vágva; magonként pufferelik a szabad blokkokat, a levezetés és a befejezés forró úton nem ad ki atomi utasítást, a cím a feladat élettartama alatt nem változik. Ha egy teljes oldal blokkjai mind visszakerülnek, az oldalt közvetlenül átadják a globális memóriakezelőnek; egy 1 Hz-es ütemben folyamatosan nem használt méretosztály pufferelt blokkjait is visszapumpálják az oldalba, így egy inaktív mag nem tartja meg sokáig a memóriát. 16 bájtnál nagyobb igazítási követelményű future-ek önálló heap-allokációra esnek vissza.
- Nulla atomi gyökérbudorítás: a `block_on` gyökérfuture budorítójának hivatkozásszámlálója és budorítási bitje a birtokos szál sima egységeiben van; a helyi budorítás, a klónozás és a felszabadítás egyaránt atomi utasítás nélkül történik. Csak akkor emelkedik erős hivatkozássá, ha a budorítót másik szálra klónozzák, és atomi mezőn keresztül adnak jelzést a ciklusnak. A magok közti budorítást egy zárolásmentes hook-szemen keresztül adják ki; leállítási jelnél előbb megvárják, hogy az úton lévő magok közti jelek kilépjenek, majd a megmaradó helyi hivatkozásokat erős hivatkozásszámlálóba alakítják, a késő budorítókat pedig az utolsó, felszabadító szál szedi fel.
- Egyszeri belépési ciklus: a végrehajtó minden körben csak egyszer lép be kontextusba; a budorítási jegyek, az időhaladás és a feladatvezérlés ugyanabban a belépési állapotban működnek. Timer nélküli körben 64 körös ütemben lazy mintavételezésre épülő óravissza; üres vagy tisztán helyi ciklusok már nem hívják meg az órát minden körben.
- Távoldali budorítás vezérelt adaptív pörges: csak akkor állítják vissza `SHORT_SPIN_CNT`-re a pihenő keretet, ha ténylegesen magok közt tért vissza jegy, vagy a gyökérfuture távoldali budorítást észlel; minden pörgésnél, ha nem vár munkát, felezik. A tisztán egymagos I/O-ciklus így magvárnoki várakozás előtt nulla pörgéssel működik, távoldali termelők kitörésekor pedig a közvetlenül követő következő budorítást is befogja.
- A feladatok nem tartanak hivatkozást: a magkontextuson keresztül levezetett feladat csak a kontextus sorszámát, a postaláda mutatóját és a generációt rögzíti; a létrehozás és a felszabadítás egy-egy hivatkozásszámláló-csökkenéssel kevesebbet igényel; a magok közti jegyek közvetlenül e postaládába kerülnek, a globális regisztrációs táblát már nem pásztázzák. A postaládát generációnként újrahasznosítják, a lejárt jegyeket visszaküldik a küldőnek, így egy késő budorító nem ír az új kontextusba.
- Allokációmentes készenléti sor: a 2 KB-os fix gyűrű első szintű cache-ben tartóskodik; emellett van egy legutóbbi ébresztési slot és egy a feladatfejl mezőit áthasadó behatoló túlfolyó sorozat. A terhelési csúcs elmúltával a sor a fix méretére csökken.
- Konstansidő-idegenítés: a négyszintű, 64 réses bitkés időkerék összesen 4 KB-ot foglal; a következő lejárati időt a bitkép elforgatásával és a végzéró-számlálással egyetlen lépésben számoljuk ki, az üres részeket teljesen átugorjuk; emellett elérhető egy önálló `TimerSlot`, amely helyben újratelepíthető és lemondható. A `with_tick_ns` 250 µs-re vagy 500 µs-re módosíthatja a skálát; a négyszintű, 64 réses elrendezés és a 4 KB-os foglalás változatlan, a teljes kerék által reprezentálható időtartam azonban a skála lerövidülésével csökken. Az alalskálos lejárati idők a pontos nanoszekundumos gyorsutat használják: amíg nem jár le, a lánclista változatlan marad; szintek közötti áthelyezéskor a lejárati lánclista egészét tömegesen újra elosztjuk, ugyanabban a résben a FIFO sorrend marad. A tömeges lemondás csak az aktuális minimális érték eltávolítása után számít újra egyszer, így elkerülhető az elemenkénti újbóli végigpásztázás.
- Lényegi falóra és ébresztést követő horogfüggvények: a `now_ns` / `now_ms` a körönkénti végrehajtó gyorsítótárazott monoton óráját olvassa le; a `wall_clock_us` / `wall_clock_ms` lényegi kalibrációval kerüli a gyakori `clock_gettime` rendszerhívásokat; a `register_wake_hook` lehetővé teszi, hogy a kapcsolattartó-pool vagy az állapotgép generációnként regisztráljon alacsonyköltségű visszafejtséket a kernel ébresztéséből való visszatérésre.
- Súlyozott csoportos ütemezés: a segédütemező csoportok a minimális skálázott virtuális futási idő alapján választanak; a részesedés átszámításához előre számolt fixpontos reciprokokat használunk, egy szorzás-összeadás és egy jobbira tolás elegendő a számláláshoz, egész osztást már nem végzünk. Minden lekérdezés a falóra-különbség alapján számol; az egyszeri számlálás felső határát a kooperatív szelet szabja meg, a mag-szál operációs rendszer által való előterjesztésének időtartama nem kerül a meg előterjesztett csoport számlájára. A poll belső valódi blokkolás is csak egy szeletet számít, mivel az már egyedül uralja az egész magot, és a blokkoló feladatok eredetileg a blokkoló poolhoz tartoznak; a soha nem használt segédcsoportos magok teljesen átugorják az üres állapot visszaállítását.
- Inaktív memória visszaszerzése: a 1 Hz-es visszaszerzés hook a ciklussal halad; a személy-tábla, a bufferpool vagy a driver így fizikai memóriát adhat vissza szabad állapotban, dedikált időzített feladat nélkül; a hook generációs sűrű személy-táblában van, a lejegyzés és az élletkérdezés konstans idős; az ütem-snapshot ugyanazt a buffert használja, stabil futásnél nem allokalál többé; a feladatorok-tábla szabad méretosztályai is ehhez az ütemhez kapcsolódnak, és csak valóban pufferelt blokkok esetén veszi figyelembe a következő visszaszerzési időpontot a pihenő plafonban.
- Lazy indítású blokkolómedence: csak az első blokkoló feladat hoz létre munkaszált; inaktív időtúllépés után a szál magától kilép, blokkoló képesség nélkül használatos mag nem hagy szálmaradványt; az eredmény zárolásmentes egyértékű csatornán kerül vissza, a várakozó fél poll-oláskor nem zárol, a lemondás és a medence leállítása egyértelmű hibakódot ad.
- Rendszerű bezárás: a futtató először a gyökér-ébredést lezárja, majd megszakítja az aktív feladatokat, üríti az időkereket, összehozza a munkaszalakat, és csak ezután szabadítja fel a drivert. A késő ébresztések már csak lezárt jeleket érnének el.
- `no_std` + `alloc` dual: az alapértelmezett `std` feature rendszerórával, blokkoló munkaszál-medencével és standard könyvtári hibaátalakítással szolgál; az alapértelmezett feature kikapcsolása után az ütemezési mag, az időkerék és a jegy-postaláda teljes egészében kompilálódik, a helyi állapotot egy egységes személy-interface hordozza; baremetal platformon `register_bare_tls_hook`-kal regisztrálható „aktuális mag-sorszám + magonkénti személy-mutató" hook, ha nincs regisztrálva, a 0. mag beépített statikus személye az alapértelmezett.

## Fájlszerkezet

- `src/lib.rs`: csomagszintű áttekintés és nyilvános interfészek exportálása.
- `src/task/`: feladatfejek, elfogult hivatkozásszámlálás, állapotgépek és nyers feladati kezek.
- `src/slab.rs`: magonkénti méretosztályú feladatrés-gyorsítótárak, 16 KiB-os lapos blokkokra való felosztás és laponkénti visszanyerés.
- `src/tls.rs`: maglokális állapotok egységes rései, gazdaszál-helyi adatok és natív réskiszolgáló visszafejtések.
- `src/cold_mutex.rs`: hideg útvonalú kizárás: gazda `Mutex` vagy natív, bájt-sized pörgetőzár.
- `src/portable.rs`: pánikkonvergencia, hivatkozásszámlálás-átcsordulás miatti leállás és átengedési visszalépés.
- `src/waker.rs`: kétpályás ébresztőtáblázat, kölcsönzött ébresztők és magok közti jegybefogadó postaládák.
- `src/queue/`: készenléti gyűrű, túlcsordulási lánclista, kooperatív költségvetés és magkontextusok.
- `src/timer/`: időkerék, alvás- és időtúllépési primitívek, periodikus időzítés és visszanyerési horogfüggvények.
- `src/blocking.rs`: igény szerinti létrehozású, üres állapotban kilépő blokkoló szálpool (csak `std`).
- `src/exec/`: végrehajtói ciklus, rendszeróra és bezárási sorrend.
- `src/join.rs`: feladati összekötő kezek és eredménykiterjesztések.
- `src/comb.rs`: nullaallokációs `join`, `try_join`, `select` és `Either`.
- `src/error.rs`: feladathibák okai.
- `examples/exec_loop.rs`: teljes bemutató: származtatott feladatok, átengedés, időzítés, blokkolás és bezáráskori tisztítás.

## Használat és interfész

```rust
//! Egy determinisztikus mock hátsóvégen egy `Executor` meghajtása: feladatok levezetése,
//! kooperatív yield, sleep/interval/timeout várakozás, egy
//! blokkoló closure letöltése, 1 Hz-es visszaszerzés hook csatolása, és demonstrálás a végrehajtó destruktoránál
//! hogy a háttérfeladatok lemondva lesznek.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// A kapott visszaszerzési ütemek számának könyvelése.
struct TickHook {
  /// A kapott ütemek száma.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Jelölő beállítása, amikor a tartó future-t eldobják.
struct DropProbe {
  /// A főszállal megosztott jelző.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonstrációra gyűjtött érték.
struct Summary {
  /// A levezetett feladat kimenete, `JoinResultExt`-en keresztül olvasható.
  joined: u32,
  /// Szabad bejáraton keresztül levezetett feladat kimenete.
  nested: u32,
  /// Letöltött blokkoló closure kimenete.
  offloaded: u32,
  /// A gyökérfuture alvása alatt kapott visszaszerzési ütemek száma.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // A levezetett feladat háromszor yield-el a kiadás előtt.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // A szabad bejárat ezt a szál által beléptetett kontextusra mutat.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // A blokkoló closure a magon kívül fut, és a cikluson keresztül ad vissza eredményt.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Ütemenként egy ticket, ugyanaz a 4 KB-os időkerék biztosít.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // A belső sleep a lejárati időt meghaladja, így a verseny előbb lejár.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A lemondott feladat lemondást jelez, nem értéket.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // A szimulált óra egy intervallum megtétele után a 1 Hz-es hook kiléphet.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A háttérfeladat itt áll meg; a végrehajtó eldobása lemondja.
    // A szonda a future által befogva van, így a nem poll-olt feladat is eldobja.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

A teljes bemutatkozás a `examples/exec_loop.rs`-ban található, determinisztikus teszt backenden futtatva.

## Interfész

### Futtató

`Executor<D, C = SystemClock>` az `ExecutorWithClock<D, C>` álnévje `std` alatt; egy magkontextust egy vezérlőhöz köt; a baremetal nem rendelkezik rendszerórával, ezért `Executor<D, C>` expliciten megadja az óratípust. Egyetlen generikus struktúra hordoz mindkét buildet; a ciklus és a lezárási sorrendet csak egyszer kell leírni.

- `new`, `with_driver_clock`, `with_clock`: illetve rendszerórával, a vezérlő saját órájával vagy tetszőleges órával; a `new` csak `std` alatt elérhető.
- `driver`, `ctx`, `local_wake`, `enter`: driver, magkontextus, ciklus-ébredési keznyél lekérése, illetve kontextusba lépés.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: feladat levezetése, blokkoló closure beküldése, a medence konfigurációja annak létrehozása előtt; az utolsó kettő csak `std` alatt létezik.
- `set_poll_budget`, `poll_budget`: poll-keret beállítása vagy beolvasása; a `PollBudget` kooperatív feladatkeretet és user-szintű busy-poll keretet tartalmaz; a `from_mode` a `PollMode::BusyPoll`-t 50 µs alatt maradó pörgési ablakba ábrázolja, a többi várakozási stratégia megszakítási keretet tart.
- `register_reclaim`, `unregister_reclaim`: 1 Hz-es visszakeresési hook hozzáadása és eltávolítása.
- `block_on`: a gyökérfuture meghajtása. Minden körben először kitörli a magok közti jegyeket, halad az időkerékkel és a visszaszerzési ütemmel, egy kör kooperatív keretet futtat; a magos gyorsúton, ha a helyi sorban, függő jegyekben vagy a gyökér-budorításban még van munka, közvetlenül a következő körbe lép; csak ha mindhárom üres, vár. Timer nélkül, ha a vezérlő `has_dirty_reclaim()` hamis, `None`-t ad végtelen blokka, máskor a legközelebbi lejárati idő szerinti korlátozott várakozás. A helyi üres-sor ellenőrzés csak a hossz-számlálót olvassa, nem pásztázza a készgyűrűt. Az időkerék nélkül, visszaszerzési hook nélkül és nem szennyezett vezérlőnél egy kör kihagyja az óráolvasást, a mérés az utolsó haladásnál marad; utólag csatolt relatíva lejárati idők és periódusütemek előbb az órát frissítik ezen a mérésen, majd abszolút időre bontják. A saját vezérlésű future-ban újrabelépés egyenesen hibát ad.
- Megvalósítja a `Clock` és a `LocalSpawn` interfészt; a lebomlás rögzített sorrendben lezárja a jeleket, megszakítja a feladatokat, összehozza a munkaszalakat és felszabadítja a drivert.

A `SystemClock` az `Instant`-t használ origónak; a mérés monoton nanoszekundumos, a rendszeralvás idejét kizárva; csak `std` alatt érhető el. Baremetal-en a hívó `with_clock`-on keresztül adja a saját `Clock`-ját.

### Magkontextus és feladatok

A `CoreContext` tartalmazza a készenléti sort, az aktív feladatok tábláját, az időkereket, a magok közti jegy-postafiókot és a blokkolási medencét.

- `new`, `with_now_ns`: nullából vagy megadott olvasatból való létrehozás.
- `enter`: kontextusba lépés a őr lebomlásáig; `spawn`: feladat levezetése.
- `drive_budget`, `drive_until_idle`, `drain_remote`: egy kooperatív keret végrehajtása, futás inaktivitásig, illetve csak a távoli jegyek feldolgozása.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: idővonal haladtatása és lekérdezése; a `next_deadline_ns` minden csatolási, lemondási és haladtási ponton frissített puffert olvas, maga a lekérdezés nem használja az időkerékét.
- `next_slab_reclaim_ns`: a feladatorok inaktív visszaszerzésének következő 1 Hz-es üteme, csak pufferelt blokkok esetén tér vissza.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; a `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt` és `has_blocking_pool` csak `std` alatt érhető el.

A készenléti sort a `CoreContext::drive_budget` és a `has_queued` vezérli; a `ReadyQueue`, a `push_fifo`, a `push_lifo`, a `pop` és a `clear` a crate belső elrendezésének részletei. A `drive_budget` egy `DriveStat { polled, has_more }` értéket ad vissza. A `COOP_BUDGET` nyilvános kooperatív költségvetés; a gyűrű kapacitása, a LIFO folytonos kivételek felső határa és a rögzített alakzatok crate-belső elrendezési konstansok, nem nevezik meg kívülről.

A `spawn_local` és a `try_spawn_local` az aktuálisan beléptetett kontextusba vezet feladatot; a `yield_now` egyszer yield-el és a sorbaállítást a FIFO végére adja. A `RawTask` feladatszintű ütemezést, lemondást, budorítást és kapcsolást kínál; a `TaskSched` a feladat által hordozott ütemezési szerződés, a `TaskHdr` fix 56 bájtos feladatfejléc, a `current_owner_id` az aktuális szál birtokos sorszámát adja.

A `JoinHandle<T>` várakozási feladata a befejezési értesítést a FIFO végére ütemezi, nem a legközelebbi budorítási személyre: egy frissen befejezett, azonos szintű feladat általában ugyanabban a körben zárul, ha először a join-felet futtatom, az ismét elblokkol. A `JoinHandle<T>` implementálja a `Future<Output = ExecResult<T>>`-t; `std` alatt ez a `io::Result<T>` alias, baremetal-en az allokações-független `hio_trait::IoResult<T>`; kínál `is_finished`, `cancel`, `detach` és `abort`-ot. A `JoinResultExt` az eredményre `exec_error`, `is_cancelled`, `is_panicked` és `unwrap_or_cancel`-t ad, így lemondás és panik elkülöníthetően kezelhető.

### Ütemezés

A `TimerWheel` egy négyszintű bitkés időkerék; a `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` és `next_deadline_ns` a csatlakoztatást, a visszavonást, az előrelépést és a lekérdezést egyaránt lefedi. A `SLOT_CNT` és a `WHEEL_SPAN` crate-belső elrendezési konstansok; az `NS_PER_TICK` a nyilvános alapértelmezett skála, az `NS_PER_TICK_NZ` pedig ennek a skálakonstruktőrök által használt `NonZeroU64` alakja. A `tick_ns` és a `span_ns` a futás alatti skálát, illetve a reprezentálható maximális időtartamot jelenti. A `WHEEL_SPAN` mindig skálában van megadva (2²⁴ ütem), ezért `span_ns = WHEEL_SPAN × tick_ns`: alapértelmezésnél 1 ms körülbelül 4,7 órát, 250 µs körülbelül 70 percet, 125 µs körülbelül 35 percet jelent.

A `sleep` és a `sleep_until` beágyazott `TimerNode`-ot tartalmazó `Sleep`-t ad vissza, nem allokalál; a node az első poll-olásnál inicializálódik helyben, így ha a belső future már készen áll és soha nem poll-ol, a `Timeout` csak a lejárati leírást írja, node-t nem épít; a `node` az első poll-olás előtt `None`-t ad. A `timeout` és a `timeout_at` `Timeout<F>`-ot ad, a lejárás `Elapsed`-t jelez; az `interval` `Interval`-t ad, a `tick` periódusonként halad és a felhalmozott ütemeket kihagyja. A `Deadline` `Instant`-ot (csak `std` alatt) vagy nanoszekundumos mérést fogad.

A `register_reclaim`, a `try_register_reclaim` és az `unregister_reclaim` a kontextusba belépő 1 Hz-es visszanyerési horogfüggvényeket kezeli, periódusuk `RECLAIM_INTERVAL_NS`; a `TimerStat { fired, reclaimed }` egy előrelépés során aktivált csomópontok és végrehajtott horogfüggvények számát jelenti. A regisztráció az adott híváskor beléptetett kontextushoz, illetve az `Executor`/`CoreContext` által megnevezett kontextushoz kapcsolódik; a visszaadott `ReclaimId` rögzíti a tulajdonos kontextust és a generációval ellátott réskulcsot, és `!Send`: a törléskor csak a tulajdonost vizsgáljuk, függetlenül attól, hogy éppen melyik kontextusba léptünk; a tulajdonos megsemmisítése után `false`-t ad vissza.

A `WeakReclaim<T>` egy `Rc<T>`-t gyenge referenciaivá alacsonyítva regisztrál; a szabadítási ütem nem hosszabbítja meg a tulajdonos élettartamát: ütemenként csupán egyszer próbálkozik a promote-tal, ha a tulajdonos már felszabadítva van, üres műveletté válik, az `is_alive` és a `has_reclaim` is `false`-t ad vissza, az idle ciklus ennek alapján végtelenül parkol. A `new` a tulajdonost csomagolja be, az `is_alive` közvetlenül ellenőrzi az élést.

### Blokkolási medence

A blokkolómedence teljes egészében a `std` feature alatt van. A `BlockingPool` csak az első `spawn`-nél hozza létre az első munkaszált; az `idle_timeout`-ot meghaladóan inaktív szál magától kilép.

- `new(cfg)`, `with_wake(cfg, wake)`: konfiguráció alapján medencét hoz létre; utóbbi ciklus-feltébítő forrást is tartalmaz.
- `spawn`: zárt kifejezés benyújtása és `BlockingHandle<R>` visszaadása.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: számlálók megfigyelése vagy a medence lezárása.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: alapértelmezett felső határ `DEFAULT_MAX_THREAD`, alapértelmezett inaktív `DEFAULT_IDLE_TIMEOUT`; a `worker_init` minden munkaszál számára az első feladat előtt egyszer futó visszahívás, alapértelmezésben no-op; a platform ezzel beállíthatja a hatékonyságmag-kötést vagy háttéri QoS-t.
- A `BlockingHandle` a `Future<Output = io::Result<R>>` interfészt valósítja meg, és `is_finished`, `cancel` valamint `abort` funkciót kínál; a keznyél eldobása a feladat megszakítását jelenti.
- `spawn_blocking` és `try_spawn_blocking`: a jelenleg betöltött kontextusba zárt kifejezés benyújtása.

### Magok közti ébresztés és hibák

A `WakeDrainQueue` a tulajdonos szál oldalán lévő jegy-bevétel; a `set_remote_wake` telepíti a ciklus-feltébítő forrást; a `WakeReturn` a távoli szálnak átadott producer fogantyú.

A magok közti jegyek közvetlenül a feladat-rekord postaládapointerére kerülnek, regisztrációs táblán vagy záron keresztül nem mennek át; a postaládák generációnként újrahasznosíthatók, így a nem megfelelő generációjú jegyet változatlanul visszaküldjük a küldőnek, emiatt a késedelmes ébresztők nem írnak bele az új kontextusba; a kontextus megsemmisítésekor a postaláda a folyamat belső újrahasznosító-pooljába kerül vissza, nem törlésre kerül.

Az `ExecError` feladatlemondást, feladatpanikot, hiányzó végrehajtót és lezárt végrehajtót különböztet meg; `std` alatt `std::io::Error`-ra, baremetal-en `hio_trait::IoError`-ra alakul, a konkrét okot a nyers rendszerkód mezőbe kódolva; így a `JoinResultExt` továbbra is megkülönbözteti a lemondást és a panikot. A `TaskWakeRef` 8 bájtos nulla-atomi kezet tart, a `TaskHdr` 56 bájtos marad; mindkettőt fordítási időbeli `assert_size!` rögzít.

## Teljesítmény-értékelés részletei

${ ./bench/detail.md }
