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
- Vremensko planiranje s konstantnim vremenom: vremenski kotač s četiri razine i 64 utora bitovne mape zauzima ukupno 4 KB; sljedeći rok izračunava se jednokratnom rotacijom bitovne mape i brojanjem završnih nula, pri čemu se svi prazni utori preskaču; dodatno se pruža neovisni `TimerSlot` koji se može ponovno armirati na mjestu i otkazati. `with_tick_ns` može promijeniti interval na 250 µs ili 500 µs; raspored s četiri razine i 64 utora te zauzeće od 4 KB ostaju nepromijenjeni, a ukupno razdoblje koje se može prikazati jednim punim ciklusom skraćuje se s intervalom; rokovi s podintervalom koriste precizan nanosekundni brzi put, dok rok ne istekne povezana lista ostaje nepromijenjena, a pri prelasku razina cijela lista isteklih elemenata masovno se ponovno raspoređuje, pri čemu se unutar istog utora održava FIFO redoslijed. Masovno otkazivanje ponovno izračunava samo jednom nakon uklanjanja trenutne minimalne vrijednosti, izbjegavajući ponovnu pretragu po elementima.
- Lijen zidni sat i kuke nakon buđenja: `now_ns` / `now_ms` čitaju monotoni sat pohranjen u predmemoriji izvršitelja za svaku rundu, dok `wall_clock_us` / `wall_clock_ms` koriste lijenom kalibracijom kako bi izbjegli visokofrekventne sustavne pozive `clock_gettime`; `register_wake_hook` omogućuje bazama veza ili stanima da po generacijama registriraju nisko troškovne povratne funkcije nakon povratka iz buđenja jezgre.
- Ponderirano raspoređivanje po skupinama: pomoćne skupine raspoređivanja biraju najbolji element na temelju najmanjeg skaliranog virtualnog vremena izvršavanja; pretvorba udjela zamijenjena je unaprijed izračunatim recipročnim vrijednostima s fiksnim zarezom, pa za obračun jedva jedno množenje s akumulacijom i jedno pomakanje udesno, bez cjelobrojnog dijeljenja. Svako ispitivanje obračunava se prema razlici zidnog sata, a obračun za jednu operaciju ograničen je suradničkim presjekom; vrijeme tijekom kojeg je niz jezgre preotet od strane operacijskog sustava ne ubraja se u preotetu skupinu. Stvarno blokiranje unutar `poll` također se obračunava kao samo jedan presjek, jer taj niz već isključivo zauzima cijelu jezgru, a blokirani bi zadati ionako trebali pripadati bazi blokiranja. Jezgre koje nikada ne koriste pomoćne skupine potpuno preskaču resetiranje praznog stanja.
- Oporavak slobodne memorije: 1 Hz oporavni hook napreduje uz petlju; tablice slotova, buffer bazen ili driveri time mogu vratiti slobodnu fizičku memoriju, bez posvećenog tajmer zadatka; hook se čuva u gustoj tablici slotova s generacijama, odjava i provjera aktivnosti konstantnog su vremena, snapshot takta reuse isti buffer, u stabilnom radu više se ne alocira; slobodni razred veličina tablice za zadatke također je vezan uz ovaj takt, i tek kad postoje keširani blokovi sljedeće vrijeme oporavka ubraja se u gornju granicu parkiranja.
- Kašnjeni start blokirajućeg bazena: prvi blokirajući zadatak stvara worker nit; nakon isteka praznog timeouta nit se sama prekida; jezgre koje nisu koristile blokirajuću mogućnost ne ostavljaju ostale niti; rezultat se vraća putem bezzaključnog kanala s jednom vrijednošću, čekajući se opituje bez zaključavanja, a otkazivanje i zatvaranje bazena oba se prevode u eksplicitne greške.
- Redovito gašenje: Izvršitelj prvo zatvara korenski signal buđenja, zatim poništava aktivne zadatke, isprazni vremensku točku, usklađuje radne niti i na kraju oslobađa upravljača. Kašnjeni signali buđenja pogodit će samo zatvoreni signal.
- `no_std` + `alloc` dvokolnička: zadani `std` feature osigurava sustavski sat, blokirajući bazen niti i konverziju grešaka standardne biblioteke; nakon isključivanja zadanih featurea, kernel raspoređivanja, vremenski kotač i tiketa-inbox se u potpunosti kompiliraju, lokalni stan nosi jedinstveno sučelje za slotove, bare-metal platforme mogu `register_bare_tls_hook`-om registrirati callback "broj trenutne jezgre + pokazivač po-jezgre slota", a pri nedostupnosti callbacka vraća se na ugrađeni statički slot jezgre 0.

## Raspored datoteka

- `src/lib.rs`: pregled na razini paketa i izvoz javnih sučelja.
- `src/task/`: zaglavlja zadataka, pristrano brojanje referenci, stanje i izvorne ručke zadataka.
- `src/slab.rs`: predmemorije utora za zadatke po razini veličine na svakoj jezgri, dijeljenje na blokove od 16 KiB i recikliranje na razini stranica.
- `src/tls.rs`: jedinstveni utori za stanja lokalna jezgri, lokalne varijable hostiranih niti i povratne funkcije za utore u surovom okruženju.
- `src/cold_mutex.rs`: uzajamno isključivanje za hladne putanje: hostirani `Mutex` ili samospirajući bravi od jednog bajta u surovom okruženju.
- `src/portable.rs`: stabilizacija u panici, prekid zbog prekoračenja brojanja referenci i povlačenje radi ustupanja.
- `src/waker.rs`: tabele buđenja s dva putova, posuđeni buditelji i sandučići za međujezgrene žetone.
- `src/queue/`: krug spremnih zadataka, povezane liste za prelijevanje, suradnički budžet i konteksti jezgri.
- `src/timer/`: vremenski kotač, primitivi za spavanje i vremenske granice, periodično vremensko planiranje i kuke za recikliranje.
- `src/blocking.rs`: blokirana baza niti koja se stvara po potrebi i napušta kada je prazna (samo `std`).
- `src/exec/`: ciklusi izvršitelja, sustavni sat i redoslijed gašenja.
- `src/join.rs`: ručke za povezivanje zadataka i proširenja rezultata.
- `src/comb.rs`: `join`, `try_join`, `select` i `Either` bez dodjele memorije.
- `src/error.rs`: razlozi neuspjeha zadataka.
- `examples/exec_loop.rs`: cjelovita demonstracija: izvedeni zadaci, ustupanje, vremensko planiranje, blokiranje i čišćenje pri gašenju.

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
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` postoje samo u `std`.

Red spremnosti pokreću `CoreContext::drive_budget` i `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` i `clear` detalji su unutrašnjeg rasporeda krate. `drive_budget` vraća `DriveStat { polled, has_more }`. `COOP_BUDGET` javna je suradnička kvota; kapacitet kružnog reda, gornja granica uzastopnih LIFO izvlačenja i fiksni oblikovi unutarnje su konstante rasporeda krate i nemaju vanjska imena.

`spawn_local` i `try_spawn_local` izvode zadatke u trenutno ulazni kontekst, `yield_now` odustaje jednom i predaje preraspoređivanje FIFO kraju. `RawTask` osigurava task-level raspoređivanje, otkazivanje, buđenje i join; `TaskSched` je ugovor raspoređivača koji nosi zadatak, `TaskHdr` je fiksno 56-bajt task zaglavlje, `current_owner_id` vraća vlasnički broj trenutne niti.

Zadaci koji čekaju `JoinHandle<T>` se raspoređuju na FIFO kraj putem obavijesti o završetku, a ne na najskoriji wake slot: zadataci iste razine koji su upravo završili obično se završavaju u istom krugu, pokretanje joinera prvi bi ga samo ponovno blokiralo. `JoinHandle<T>` implementira `Future<Output = ExecResult<T>>`, pod `std` ovaj alias jest `io::Result<T>`, na bare-metalu alocacijski-agnostic `hio_trait::IoResult<T>`; osigurava `is_finished`, `cancel`, `detach` i `abort`. `JoinResultExt` na rezultatu osigurava `exec_error`, `is_cancelled`, `is_panicked` i `unwrap_or_cancel`, čime se otkazivanje i panika mogu razlikovati.

### Vremensko planiranje

`TimerWheel` je vremenski kotač s četiri stupnja bitovne slike; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` i `next_deadline_ns` pokrivaju priključivanje, poništavanje, napredovanje i upitivanje; `SLOT_CNT` i `WHEEL_SPAN` unutarnje su konstante rasporeda krate, `NS_PER_TICK` javno je zadana jedinica vremenskog koraka, a `NS_PER_TICK_NZ` njezin je oblik `NonZeroU64` namijenjen konstruktorima koraka; `tick_ns` i `span_ns` izvješćuju o aktivnoj jedinici koraka i najduljem predstavljanom razdoblju. `WHEEL_SPAN` uvijek se računa u jedinicama koraka (2²⁴ tik), pa vrijedi `span_ns = WHEEL_SPAN × tick_ns`: zadano 1 ms iznosi otprilike 4,7 sata, 250 µs otprilike 70 minuta, 125 µs otprilike 35 minuta.

`sleep` i `sleep_until` vraćaju `Sleep` s ugrađenim `TimerNode`, bez alociranja memorije; čvor se in-place inicijalizira pri prvom pollu, pa unutrašnji future koji je već spreman i nikad-ne-opitovani `Timeout` samo upiše deadline deskriptor, bez izgradnje čvora; `node` prije prvog polla vraća `None`. `timeout` i `timeout_at` vraćaju `Timeout<F>`, timeout izvještava `Elapsed`; `interval` vraća `Interval`, `tick` napreduje po periodu i preskače zaostale tickove. `Deadline` prihvaća `Instant` (samo `std`) ili očitavanje u nanosekundama.

`register_reclaim`, `try_register_reclaim` i `unregister_reclaim` upravljaju hvatićima za povrat u kontekst od 1 Hz s intervalom `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` izvješćuje o broju čvorova okidanih u jednom koraku napredovanja i broju izvršenih hvatića. Registracija se veže na kontekst u koji se ulazi prilikom poziva ili na kontekst s imenom `Executor`/`CoreContext`, a vraćeni `ReclaimId` bilježi vlasnički kontekst i ključ utora s generacijom te nije `!Send`: poništavanje provjerava samo vlasnika, bez obzira na to u koji se kontekst trenutačno ulazi; nakon uništenja vlasnika vraća se `false`.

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

Žetoni između jezgara izravno se upisuju u pokazivač sandučića za zapise zadatka, bez prolaska kroz bilo kakav registar i bez zaključavanja; sandučići se ponovno koriste po generacijama, pa se žetoni s netočnom generacijom vraćaju pošiljatelju bez izmjena, čime se osigurava da zakasnjeli pokretači ne pišu u novi kontekst; pri uništenju konteksta sandučić se vraća u internu spremnu skupinu procesa, a ne poništava.

`ExecError` razlikuje poništavanje zadatka, paniku zadatka, nedostatak izvršitelja i zatvoren izvršitelj; pod `std` se prevodi u `std::io::Error`, na bare-metalu u `hio_trait::IoError`, a specifičan razlog kodira se u polje raw system code, pa `JoinResultExt` i dalje može razlikovati poništavanje od panike. `TaskWakeRef` ostaje 8-bajt zero-atomic handle, `TaskHdr` ostaje 56 bajtova, oba fiksira compile-time `assert_size!`.

## Detalji procjene performansi

${ ./bench/detail.md }
