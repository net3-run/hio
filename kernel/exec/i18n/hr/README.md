# hio_exec

Jednojezgreni kernel za raspoređivanje hio-a. Nit operativnog sustava isključivo zauzima jedno izvršno jezgro; zadaci, spremni redovi, vremenski kotač i blokirajući bazen svi pripadaju toj niti. Vrući put raspoređivanja radi bez zaključavanja i bez atomarnih instrukcija.

Gornjim slojevima pruža tri stvari: stvaranje i buđenje zadataka, buđenje zadataka prema roku te delegiranje blokirajućih poziva niti izvan jezgre. Događaje završetka šalje upravljač pozivatelja, pa ista jezgra može raditi na stvarnim upravljačima platforme i na determinističkom testnom pozadinskom sloju u čistoj memoriji.

## Procjena performansi

${ ./bench.md }

## Ključne značajke

- Pomaknuto brojanje referenci: 56-byte zaglavlje zadatka u vlasničkoj niti koristi obično brojanje; samo međuprocesorski klonirane budilice koriste udaljeni brojač. Lokalno buđenje, kloniranje i oslobađanje su obična čitanja i pisanja.
- Paginirani task slab: pet razreda veličina (128–2048 B), poravnani na 16 B, isječeni iz 16 KiB stranica; svako jezgro kešira slobodne blokove, vrući put izvođenja i završavanja ne emitira atomarne instrukcije, adresa ostaje nepromijenjena tijekom trajanja zadatka; kada se svi blokovi cijele stranice vrate, stranica se izravno predaje globalnom alocatoru, a razred veličine koji tijekom jednog 1 Hz takta nije korišten također ispisuje keširane blokove natrag u stranicu, slobodna jezgra stoga ne zadržava memoriju dugo. Future zahtjev za poravnanje veći od 16 B povlači se na zasebno heap alociranje.
- Nultatomarno buđenje korijena: waker za korijenski future `block_on` čuva referentni broj i bit buđenja u običnom polju niti-vlasnika; lokalno buđenje, kloniranje i oslobađanje ne emitiraju atomarne instrukcije; samo wakeri klonirani u drugu nitu eskaliraju se u jake referencije i obavješćavaju petlju preko atomarnih polja. Međujezgro buđenje emitira se preko bezzaključnog hook-slota, više se ne zaključava za svako buđenje; pri signalu zatvaranja prvo se čeka izlaz in-flight međujezgro signala, zatim se preostale lokalne referencije preračunavaju u broj jakih referenci, a kasni wakeri preuzima zadnja nit koja ih oslobodi.
- Jednokratna ulazna petlja: izvršitelj po krugu obavlja samo jedan ulazak konteksta; buđene tikete, napredovanje vremena i pokretanje zadataka dijele isti ulazni stan; krug bez tajmera lenjo uzorkuje oporavni sat po 64-krugu takta, prazne ili čisto lokalne petlje više ne pozivaju sat svaki krug.
- Adaptivni spin pokretni udaljenim buđenjem: park budžet vraća se na `SHORT_SPIN_CNT` samo kada je tiketa zaista pritisnuta natrag međujezgro ili kada korijenski future primijeti udaljeno buđenje; svaki spin se prepolovi ako se posao nije dočekao. Čisto jednojezgreni I/O krugovi stoga imaju nula spin prije jezgrenog čekanja, a pri naglu udaljenog proizvođača opet hvataju sljedeće buđenje neposredno nakon.
- Zadatci ne drže referencije: zadaci izvedeni putem jezgrenog konteksta bilježe samo broj konteksta, pokazivač inboxa i generaciju; stvaranje i oslobađanje svaki štedi jednu referentnu operaciju; međujezgre tikete idu izravno u taj inbox, bez skeniranja globalnog registra. Inboxes se ponovno koriste po generaciji, istekle tikete vraćaju se pošiljatelju, pa kasni wakeri ne pišu u novi kontekst.
- Red spremnosti bez alokacija: 2 KB fiksni prsten ostaje u L1 kešu, uz najnovije buđeno mjesto i invazijsku prelivajuću povezanu listu koja ponovno koristi polja zaglavlja zadatka. Kada se vršni val povuče, red se vraća na fiksnu zauzetost.
- Konstantno-vremensko tajmeriranje: četiri razine od 64 slotova bitmap vremenskog kotača zauzimaju ukupno 4 KB; sljedeći deadline izračunava se jednim potezom rotacijom bitmapa i brojanjem zadnjih nula, svi prazni slotovi preskaču se. `with_tick_ns` može promijeniti takt na 250 µs ili 500 µs; raspored 4×64 slotova i zauzimanje 4 KB ostaju nepromijenjeni, predstavljanje cjelokupnog raspona kotača skraćuje se s manjim taktom; sub-takt deadlineovi idu preciznim nanosekundnim brzim putem – dok nisu istekli, povezana lista ostaje netaknuta, a pri prelasku preko razina cijela istekla lista batch-om se preraspodijeli, u istom slotu zadržava se FIFO. Batch-puknuće preračunava tek jednom nakon uklanjanja trenutnog minimuma, izbjegavajući poelementno pre-skeniranje.
- Utežano grupno raspoređivanje: pomoćne rasporedbene grupe odabiru prema najmanjem skaliranom virtualnom vremenu izvođenja; pretvorba udjela koristi preizračunane fiksne reciproke – jedno množenje-dodavanje i jedan desni shift za obračun, bez cjelobrojnog dijeljenja; obračun uzorkuje monotonu sat otvorenja svakih 8 zadataka, po batchu se prosjek bilježi po zadatku, čime se zadržava povratna informacija o udjelima uz smanjenu brojku poziva sata; jezgre koje nikad nisu koristile pomoćne grupe potpuno preskaču prazno resetiranje.
- Oporavak slobodne memorije: 1 Hz oporavni hook napreduje uz petlju; tablice slotova, buffer bazen ili driveri time mogu vratiti slobodnu fizičku memoriju, bez posvećenog tajmer zadatka; hook se čuva u gustoj tablici slotova s generacijama, odjava i provjera aktivnosti konstantnog su vremena, snapshot takta reuse isti buffer, u stabilnom radu više se ne alocira; slobodni razred veličina tablice za zadatke također je vezan uz ovaj takt, i tek kad postoje keširani blokovi sljedeće vrijeme oporavka ubraja se u gornju granicu parkiranja.
- Kašnjeni start blokirajućeg bazena: prvi blokirajući zadatak stvara worker nit; nakon isteka praznog timeouta nit se sama prekida; jezgre koje nisu koristile blokirajuću mogućnost ne ostavljaju ostale niti; rezultat se vraća putem bezzaključnog kanala s jednom vrijednošću, čekajući se opituje bez zaključavanja, a otkazivanje i zatvaranje bazena oba se prevode u eksplicitne greške.
- Redovito gašenje: Izvršitelj prvo zatvara korenski signal buđenja, zatim poništava aktivne zadatke, isprazni vremensku točku, usklađuje radne niti i na kraju oslobađa upravljača. Kašnjeni signali buđenja pogodit će samo zatvoreni signal.
- `no_std` + `alloc` dvokolnička: zadani `std` feature osigurava sustavski sat, blokirajući bazen niti i konverziju grešaka standardne biblioteke; nakon isključivanja zadanih featurea, kernel raspoređivanja, vremenski kotač i tiketa-inbox se u potpunosti kompiliraju, lokalni stan nosi jedinstveno sučelje za slotove, bare-metal platforme mogu `register_bare_tls_hook`-om registrirati callback "broj trenutne jezgre + pokazivač po-jezgre slota", a pri nedostupnosti callbacka vraća se na ugrađeni statički slot jezgre 0.

## Raspored datoteka

| Datoteka                | Sadržaj                                                                                           |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pregled paketa i izvoz javnih sučelja.                                                            |
| `src/task/`             | Zaglavlje zadatka, pristrano brojanje referenci, automat stanja i sirova ručka zadatka.       |
| `src/slab.rs`           | Keširanje razreda veličina za zadatke po jezgri, 16 KiB paginirano rezanje i stranica-razina oporavak.  |
| `src/tls.rs`            | Jedinstveni slot za lokalni stan jezgre, TLS domaćeg sustava i bare-metal slot callback.   |
| `src/cold_mutex.rs`     | Hladna putanja uzajamnog isključivanja: domaći `Mutex` ili bare-metal jednobajt spin lock.      |
| `src/portable.rs`       | Konvergencija panike, terminacija na premost referentnog broja i yield povlačenje.             |
| `src/waker.rs`          | Dvoputna tablica buđenja, posuđena budilica i međuprocesorska kutija kartica.                     |
| `src/queue/`            | Prsten spremnih, povezana lista prelijevanja, kooperativni proračun i kontekst jezgre.             |
| `src/timer/`            | Vremenski kotač, primitivi za spavanje i istek vremena, periodičko planiranje i kuke za oslobađanje.       |
| `src/blocking.rs`       | Blokirajući bazen niti: stvaranje po potrebi, izlazak pri praznini (samo `std`).       |
| `src/exec/`             | Petlja izvršitelja, sustavni sat i redoslijed gašenja.                   |
| `src/join.rs`           | Upravljač spajanja zadatka i proširenje rezultata.                                                |
| `src/comb.rs`           | Nula-alokacija `join`, `try_join`, `select` i `Either`. |
| `src/error.rs`          | Razlozi neuspjeha zadatka.                                                                        |
| `examples/exec_loop.rs` | Potpuna demo: izvedeni zadaci, predaja, vremensko planiranje, blokiranje i čišćenje pri gašenju.  |

## Uporaba i sučelja

```rust
//! Vodi `Executor` na determinističkom mock backendu: izvođenje zadataka,
//! kooperativni yield, čekanje sleep, interval i timeout, offload jednog
//! blokirajućeg closure-a, priključivanje 1 Hz oporavnog hooka, te demo destrukcije izvršitelja
//! kojom se poništava pozadinski zadatak.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Brojanje primljenih oporavnih tickova.
struct TickHook {
  /// Broj primljenih tickova.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Postavlja flag kada se future koji ga drži odloži.
struct DropProbe {
  /// Flag podijeljen s glavnom niti.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demo prikupljena vrijednost.
struct Summary {
  /// Izlazni podatak izvedenog zadatka, čitan putem `JoinResultExt`.
  joined: u32,
  /// Izlazni podatak zadatka izvedenog putem free entry pointa.
  nested: u32,
  /// Izlazni podatak offloaded blokirajućeg closure-a.
  offloaded: u32,
  /// Broj oporavnih tickova primljenih tijekom spavanja korijenskog futurea.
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
    // Izvedeni zadatak tri puta yielda prije nego proizvede vrijednost.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Free entry point ukazuje na kontekst u koji ulazi ova nit.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokirajući closure radi izvan jezgre, a rezultat se vraća putem petlje.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Po jedan tick po ciklusu, osiguran od strane istog 4 KB vremenskog kotača.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Unutarnji sleep prelazi deadline, pa race prvo istekne.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Poništene zadatke izvještavaju otkazivanje umjesto povratne vrijednosti.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Nakon što mock sat prijeđe jedan interval, 1 Hz hook se aktivira.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Pozadinski zadatak parkira ovdje; otpuštanje izvršitelja ga poništava.
    // Probe hvata future, pa čak i ne-opitovani zadatak ga odloži.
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

Za potpuni demo pogledajte `examples/exec_loop.rs`, pokreće se na determinističkom testnom pozadinskom sloju.

## Sučelja

### Izvršitelj

`Executor<D, C = SystemClock>` je alias od `ExecutorWithClock<D, C>` pod `std`, veže jezgreni kontekst i driver zajedno; bare-metal nema sustavski sat, pa `Executor<D, C>` mora eksplicitno navesti tip sata. Jedan generički struct nosi obje varijante gradnje, redoslijed petlje i zatvaranja piše se samo jednom.

- `new`, `with_driver_clock`, `with_clock`: konstrukcija sa sustavskim satom, vlastitim satom drivera ili proizvoljnim satom; `new` dostupan je samo pod `std`.
- `driver`, `ctx`, `local_wake`, `enter`: preuzmi upravljača, kontekst jezgre, ručku buđenja petlje, ili uđi u kontekst.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: izvođenje zadatka, predaja blokirajućeg closure-a, konfiguracija prije kreiranja bazena; zadnja dva postoje samo pod `std`.
- `set_poll_budget`, `poll_budget`: postavljanje ili očitavanje poll budžeta; `PollBudget` se dijeli na kooperativni task budžet i user-space busy-poll budžet, `from_mode` mapira `PollMode::BusyPoll` u spin prozor od najviše 50 µs, ostale strategije čekanja zadržavaju prekidni budžet.
- `register_reclaim`, `unregister_reclaim`: dodavanje i uklanjanje hookova za otpremu na 1 Hz.
- `block_on`: vozi korijenski future. Svaki krug prvo isprazni međujezgre tikete, napreduje vremenski kotač i oporavni tick, izvrši jedan krug kooperativnog budžeta; single-core brza putanja izravno ulazi u sljedeći krug kada lokalna redovnica, izostale tikete ili korijensko buđenje još imaju posla, čeka se tek kada su sva tri prazna. Bez tajmera i kada driver `has_dirty_reclaim()` vrati false, ulazi `None` za beskonačno blokiranje, inače ograničeno čekanje do najbližeg deadline-a. Provjera praznog lokalnog redovnice čita samo duljinu brojača, bez skeniranja ready prstena. Krug vremenskog kotača bez deadlineova, bez oporavnih hookova i s čistim driverom preskače očitavanje sata, očitavanje ostaje na zadnjoj poziciji napredovanja; naknadno priključeni relativni deadlineovi i periodički tickovi prvo svježaju to očitavanje satom, tek se onda rješavaju u apsolutno vrijeme. Re-entrance unutar vlastito voženog futurea odmah vraća grešku.
- Implementira `Clock` i `LocalSpawn`; destruktor zatvara signale fiksne sekvence, poništava zadatke, usklađuje radne niti i oslobađa upravljača.

`SystemClock` koristi `Instant` kao polaznu točku, očitavanje je monoton u nanosekundama, isključuje vrijeme sustavnog spavanja, dostupan samo pod `std`. Na bare-metalu pozivatelj vlastiti `Clock` ulazi putem `with_clock`.

### Kontekst jezgre i zadaci

`CoreContext` drži red spremnosti, tablicu aktivnih zadataka, vremensku točku, međuprocesorsku kutiju kartica i bazen blokiranja.

- `new`, `with_now_ns`: kreiranje iz nule ili s danim mjeranjem.
- `enter`: ulazak u kontekst do destrukcije čuvara; `spawn` izvede zadatak.
- `drive_budget`, `drive_until_idle`, `drain_remote`: izvedite jedan krug kooperativnog budžeta, pokrenite do neaktivnosti, ili obradite samo udaljene kartice.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: napredovanje i upit vremenske linije; `next_deadline_ns` čita keš osvježavan svaki pri mountu, opozivu i napredovanju, sam upit ne posuđuje vremenski kotač.
- `next_slab_reclaim_ns`: sljedeći 1 Hz tick za oporavak slobodnih blockova u task slabu, vraća se samo kada postoje keširani blokovi.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` postoje samo pod `std`.

`ReadyQueue` je zero-allocation ready redovnica, pristupa se putem `CoreContext::ready`; interno se sastoji od `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` i upita duljine; `drive_budget` vraća `DriveStat { polled, has_more }`. Fiksni oblik opisuju konstante `L1_RING_CAP`, `LIFO_STREAK_MAX` i `COOP_BUDGET`.

`spawn_local` i `try_spawn_local` izvode zadatke u trenutno ulazni kontekst, `yield_now` odustaje jednom i predaje preraspoređivanje FIFO kraju. `RawTask` osigurava task-level raspoređivanje, otkazivanje, buđenje i join; `TaskSched` je ugovor raspoređivača koji nosi zadatak, `TaskHdr` je fiksno 56-bajt task zaglavlje, `current_owner_id` vraća vlasnički broj trenutne niti.

Zadaci koji čekaju `JoinHandle<T>` se raspoređuju na FIFO kraj putem obavijesti o završetku, a ne na najskoriji wake slot: zadataci iste razine koji su upravo završili obično se završavaju u istom krugu, pokretanje joinera prvi bi ga samo ponovno blokiralo. `JoinHandle<T>` implementira `Future<Output = ExecResult<T>>`, pod `std` ovaj alias jest `io::Result<T>`, na bare-metalu alocacijski-agnostic `hio_trait::IoResult<T>`; osigurava `is_finished`, `cancel`, `detach` i `abort`. `JoinResultExt` na rezultatu osigurava `exec_error`, `is_cancelled`, `is_panicked` i `unwrap_or_cancel`, čime se otkazivanje i panika mogu razlikovati.

### Vremensko planiranje

`TimerWheel` je bitmap vremenski kotač s četiri razine; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` pokrivaju montiranje, opoziv, napredovanje i upit; `SLOT_CNT`, `WHEEL_SPAN` i `NS_PER_TICK` opisuju njegove fiksne slotove i zadani takt, `tick_ns` i `span_ns` izvijavaju radni takt i najdulje predstavljanje trajanje. `WHEEL_SPAN` se uvijek broji u tickovima (2²⁴ beatova), pa je `span_ns = WHEEL_SPAN × tick_ns`: zadani 1 ms ≈ 4,7 sata, 250 µs ≈ 70 minuta, 125 µs ≈ 35 minuta.

`sleep` i `sleep_until` vraćaju `Sleep` s ugrađenim `TimerNode`, bez alociranja memorije; čvor se in-place inicijalizira pri prvom pollu, pa unutrašnji future koji je već spreman i nikad-ne-opitovani `Timeout` samo upiše deadline deskriptor, bez izgradnje čvora; `node` prije prvog polla vraća `None`. `timeout` i `timeout_at` vraćaju `Timeout<F>`, timeout izvještava `Elapsed`; `interval` vraća `Interval`, `tick` napreduje po periodu i preskače zaostale tickove. `Deadline` prihvaća `Instant` (samo `std`) ili očitavanje u nanosekundama.

`register_reclaim`, `try_register_reclaim` i `unregister_reclaim` upravljuju 1 Hz hookovima za oslobađanje u kontekstu; razdoblje iznosi `RECLAIM_INTERVAL_NS`, registracija vraća `ReclaimId` s generacijom; `TimerStat { fired, reclaimed }` izvještava o broju pokrenutih čvorova i broju izvršenih hookova u jednom koraku.

`WeakReclaim<T>` spušta `Rc<T>` na slabu referencu i zatim se registrira; ritam oslobađanja ne produljuje vijek trajanja vlasnika: svaki takat pokušava nadograditi referencu samo jednom, kada je vlasnik oslobođen postaje prazna operacija, `is_alive` i `has_reclaim` vraćaju `false`, a prazan ciklus na temelju toga neograničeno pauzira. `new` obavija vlasnika, `is_alive` izravno provjerava živost.

### Bazen blokiranja

Blokirajući bazen u cijelosti se nalazi pod `std` featureom. `BlockingPool` stvara prvu worker nit tek pri prvom `spawn`; niti prazne duže od `idle_timeout` same se prekida.

- `new(cfg)`, `with_wake(cfg, wake)`: stvara spremnik prema konfiguraciji; drugi dodaje izvor buđenja ciklusa.
- `spawn`: predaja closurea i povraćanje `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: praćenje brojača ili gašenje bazena.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: zadani gornji limit `DEFAULT_MAX_THREAD`, zadani prazni `DEFAULT_IDLE_TIMEOUT`; `worker_init` je hook koji se jednom izvrši po worker niti prije prvog zadatka, zadano je no-op, platforma ga može koristiti za vezanje energy-efficiency jezgre ili pozadinski QoS.
- `BlockingHandle` implementira `Future<Output = io::Result<R>>`, nudi `is_finished`, `cancel` i `abort`; odbacivanje upravljača poništava zadatak.
- `spawn_blocking` i `try_spawn_blocking`: predaja closurea u trenutno ulazni kontekst.

### Međuprocesorsko buđenje i greške

`WakeDrainQueue` je poštanski sandučić za tickete na strani vlasničke niti; `set_remote_wake` instalira izvor buđenja ciklusa; `WakeReturn` je handle proizvođača predan udaljenoj niti.

Svaki kontekst jezgre registrira svoju kutiju kartica u registr po segmentima pomoću vlasničke niti i broja konteksta; upravljač proizvođača uzima se po broju tek pri povratku kartice. Kutija se deregistrira tek pri zatvaranju; kašnje kartice oslobađa pošiljatelj na mjestu.

`ExecError` razlikuje poništavanje zadatka, paniku zadatka, nedostatak izvršitelja i zatvoren izvršitelj; pod `std` se prevodi u `std::io::Error`, na bare-metalu u `hio_trait::IoError`, a specifičan razlog kodira se u polje raw system code, pa `JoinResultExt` i dalje može razlikovati poništavanje od panike. `TaskWakeRef` ostaje 8-bajt zero-atomic handle, `TaskHdr` ostaje 56 bajtova, oba fiksira compile-time `assert_size!`.

## Detalji procjene performansi

${ ./bench/detail.md }
