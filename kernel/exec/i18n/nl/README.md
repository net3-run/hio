# hio_exec

De enkernal-schikkingskern van hio. Een besturingssysteemthread bezit exclusief één uitvoerkern: taken, de klaarwacht, het tijdwiel en de blokkerende pool behoren allemaal tot die thread. De schikkings-hot-path gebruikt geen sloten en stuurt geen atomaire instructies.

Het biedt aan de bovenliggende laag drie mogelijkheden: een taak aanmaken en wakker maken, een taak op deadline wakker maken, en blokkerende oproepen uitbesteden aan draden buiten de kern. Completiemodificaties worden door de driver van de aanroeper geleverd, zodat dezelfde kernel zowel op een echte platformdriver als op een zuiver in-memory deterministische testbackend kan draaien.

## Prestatietest

${ ./bench.md }

## Kernkenmerken

- Geforceerde referentiecounting: de 56-byte taakheader gebruikt in de eigenaardraad een gewone teller; alleen de over de kern geklonde wakers gaan via de externe teller. Lokaal wakker maken, klonen en vrijgeven zijn gewone lees/schrijfbewerkingen.
- Paginerende taaksloten: vijf grootteklassen van 128 tot 2048 byte, in 16-byte uitlijningen uit 16 KiB-pagina's gesneden; elke kern cacheert vrije blokken; de hot-paths voor afleiding en voltooiing sturen geen atomaire instructies; adressen blijven stabiel gedurende de levensduur van de taak. Wanneer alle blokken in een pagina zijn geretourneerd, wordt de pagina rechtstreeks teruggegeven aan de globale toewijzer; grootteklassen die langer dan één volledige 1 Hz-slaag onbenut zijn, spoelen eveneens de gecachte blokken terug naar de pagina, zodat inactieve kernen geen geheugen voor langdurig vasthouden. Futures met uitlijningsvereisten boven de 16 byte vallen terug op aparte staptoewijzing.
- Zero-atomic root wakeup: de wake-up-handler voor de `block_on`-root-future plaatst de referentieteller en de wake-up-bit in een gewone cel van de eigenaarsthread; lokale wake-up, clonen en vrijgeven sturen allen geen atomaire instructies; alleen wake-up-handlers die naar andere threads zijn gekloond worden opgewaardeerd naar sterke referenties en gemeld via het atomaire veld. Inter-kern wake-ups worden uitgezonden via een lock-free hook-slot, er wordt niet meer per wake-up gesloten; bij de shutdown-signalering worden eerst de in-flight inter-kern signalen afgehandeld, waarna de resterende lokale referenties omgerekend worden naar sterke referentietellingen en vertraagde wake-up-handlers worden opgehaald door de laatste thread die ze vrijgeeft.
- Enkele entry-loop: de executor voert per ronde slechts één context-entry uit; wake-up-tickets, tijdsvoortgang en taaksturing delen dezelfde entry-status; rondes zonder timers monsteren de klok per 64-rondenslaag op een luizige manier, en inactieve of puur lokale loops roepen niet meer per ronde de klok aan.
- Door remote wake-ups gedreven adaptieve spin: pas als er daadwerkelijk tickets inter-kern zijn teruggevloeden, of als de root-future een remote wake-up heeft waargenomen, wordt het parkbudget gereset naar `SHORT_SPIN_CNT`; elke spin die geen werk aantikt halveert dit. Een puur enkernal I/O-loop draait dus nul spins vóór de kernel-wacht, en vangt na een remote-producent-uitbarsting de onmiddellijk daaropvolgende wake-up op.
- Taken dragen geen referenties: via de kerncontext afgeleiden taken registreren alleen de context-ID, inbox-pointer en generatie; generatie en vrijgave besparen elk één referentietelling. Inter-kern tickets vallen direct in die inbox; er wordt niet meer in de globale registratietabel gezoekt. Inboxes worden per generatie hergebruikt; verlopen tickets worden aan de afzender teruggestuurd, zodat vertraagde wake-up-handlers niet in een nieuwe context schrijven.
- Zero-allocation ready-wachtrij: een 2 KB vaste ring resideert in L1-cache, aangevuld met een most-recent-wake-up slot en een invasieve overflow-lijst die taakheader-velden hergebruikt; na een piek keert de wachtrij terug naar de vaste bezetting.
- Constant-time timing: een vier-niveau bitmap-tijdswiel met 64 slots beslaat in totaal 4 KB. De volgende deadline wordt in één stap berekend via bitmapprotaties en tellen van trailing zeros, waarbij alle lege slots worden overgeslagen. Daarnaast wordt een onafhankelijke `TimerSlot` aangeboden die ter plaatse kan worden herladen en geannuleerd. `with_tick_ns` kan de tick afstellen op 250 µs of 500 µs; de vier-niveau-indeling met 64 slots en de bezetting van 4 KB blijven ongewijzigd, terwijl de maximaal representeerbare duur per volledig wiel afneemt naarmate de tick korter wordt. Sub-tick-deadlines volgen een exacte nanoseconde-snelpad; zolang de deadline nog niet is bereikt blijft de linked list ongewijzigd, en bij cascade over niveaus wordt de volledige vervallen lijst in één batch opnieuw verdeeld, terwijl binnen één slot de FIFO-volgorde wordt behouden. Massale annulering recalculeert slechts één keer na het verwijderen van de huidige minimale waarde, zodat herhaald scannen per item wordt vermeden.
- Inertiële wall clock en hooks na ontwaken: `now_ns` / `now_ms` lezen de per executorronde gecachte monotone klok. `wall_clock_us` / `wall_clock_ms` vermijden frequente `clock_gettime`-systemoproepen via inertiële kalibratie. `register_wake_hook` laat connection pools of state machines toe om per generatie low-overhead callbacks te registreren die na de return van de kernelwake worden aangeroepen.
- Gewogen groepsplanning: de ondersteunende planningsgroep selecteert op basis van de minimaal geschaalde virtuele runtime. De quota-omrekening maakt gebruik van vooraf berekende vaste-komma-reciproken; één multiply-add en één right shift volstaan voor facturering, zonder geheeltallige deling. Elke polling wordt gefactureerd op basis van het wall-clock-verschil, waarbij de collaboratieve time slice als bovengrens geldt. De tijd dat een core-thread door het OS wordt gepreempted, wordt niet aan de gepreempted groep toegekend. Echte blokkering binnen `poll` wordt eveneens slechts als één slice geregistreerd, omdat de thread de hele core exclusief bezet en de blokkerende taak in principe aan de blokkeringspool zou moeten worden overgelaten. Cores die nooit ondersteunende groepen hebben gebruikt, slaan de idle-reset volledig over.
- Inactieve geheugenherstel: de 1 Hz-reclaim hook stevent met de loop mee; slottabellen, bufferpools of drivers kunnen hiermee inactief fysiek geheugen teruggeven zonder een gewijde getimerde taak nodig te hebben. Hooks staan in een dichte slottabel met generaties; deregistratie en liveness-checks zijn constantetijd; slag-snapshots hergebruiken dezelfde buffer, zodat stabiele draaitijd niets meer toewijst. De inactieve grootteklassen van de taakslottabel hangen eveneens aan deze slag, en de volgende herstel-tijd wordt alleen in de park-uitloop opgenomen als er daadwerkelijk gecachte blokken zijn.
- Lazy-start blokkerende pool: de eerste blokkerende taak creëert de worker-thread; na inactieve timeout sluiten de threads zichzelf. Kernen die de blokkerende functionaliteit niet hebben gebruikt, laten geen threads achter. Resultaten komen terug via een lock-free single-value-kanaal; de wachtende kant polst zonder te sluiten; annulering en pool-sluitering worden omgezet in expliciete fouten.
- Geordene afsluiting: de executor sluit eerst de root wake-up, annuleert daarna actieve taken, leegt de timerwiel, join de werkdaden en vrijgave de driver pas als allerlaatste; late wake-ups komen alleen op een reeds gesloten signaal terecht.
- `no_std` + `alloc` dubbel-spoor: het standaard `std`-feature levert systeemklok, blokkerende threadpool en stdlib-foutconversie; met standaardfeatures uitgeschakeld compileren de schikkingskern, het tijdwiel en de ticket-inbox volledig; lokale status wordt gedragen door een uniform slot-interface; bare-metal platforms kunnen via `register_bare_tls_hook` een callback registreren met "huidige kern-ID + per-kern slot-pointer"; bij ontbreken van registratie valt terug op de ingebouwde statische slot van kern 0.

## Bestandsstructuur

- `src/lib.rs`: pakketniveauterugblik en export van openbare interfaces.
- `src/task/`: taakheaders, biased reference counting, state machines en ruwe taakhandles.
- `src/slab.rs`: per-core taakslotcaches per grootteklasse, 16 KiB-paginablokken en recycling op paginaniveau.
- `src/tls.rs`: uniforme slots voor core-lokale status, host-thread-lokale slots en callbacks voor bare-metal slots.
- `src/cold_mutex.rs`: mutex voor koude paden: een host-`Mutex` of een bare-metal single-byte spinlock.
- `src/portable.rs`: panic-convergentie, beëindiging bij reference-count-overflow en terugval via yield.
- `src/waker.rs`: dual-path wake-up tables, geleende wakers en cross-core ticket-inboxes.
- `src/queue/`: ready ring, overflow linked list, collaboratief budget en core-context.
- `src/timer/`: tijdswielen, slaap- en timeout-primitieven, periodieke timers en recycling-hooks.
- `src/blocking.rs`: blokkerende thread pool die on-demand wordt aangemaakt en bij idle-stand afsluit (alleen `std`).
- `src/exec/`: executor-lus, systeemklok en afsluitingsvolgorde.
- `src/join.rs`: taak-joinhandles en resultaatuitbreidingen.
- `src/comb.rs`: zero-allocation `join`, `try_join`, `select` en `Either`.
- `src/error.rs`: redenen voor taakfalen.
- `examples/exec_loop.rs`: volledige demonstratie: afgeleide taken, yield, timing, blokkering en opruimen bij afsluiting.

## Gebruik en interface

```rust
//! Stuur een `Executor` aan op een deterministische mock-backend: taken afleiden,
//! coöperatief opgeven, wachten op sleep, interval en timeout, een
//! blokkerende closure uitladen, een 1 Hz-reclaim hook koppelen, en demonstreren dat
//! achtergrondaak geannuleerd wordt bij destructie van de executor.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Telt het aantal ontvangen herstel-slagen.
struct TickHook {
  /// Aantal ontvangen slagen.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Zet een vlag wanneer de future die dit houdt wordt verworpen.
struct DropProbe {
  /// De vlag die met de hoofddraad wordt gedeeld.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// De gedemonstreerde verzamelde waarde.
struct Summary {
  /// De output van de afgeleide taak, te lezen via `JoinResultExt`.
  joined: u32,
  /// De taakoutput afgeleid via de vrije ingang.
  nested: u32,
  /// De output van de uitgeladen blokkerende closure.
  offloaded: u32,
  /// Aantal herstel-slagen ontvangen tijdens het slapen van de root-future.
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
    // De afgeleide taak geeft drie keer op vóórdat hij een waarde produceert.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // De vrije ingang wijst naar de context waarin deze thread is binnengekomen.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // De blokkerende closure draait buiten de kern en rapporteert het resultaat via de loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Eén slag per periode, geleverd door hetzelfde 4 KB-tijdwiel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // De innerlijke sleep overschrijdt de deadline, dus de race time-outt als eerste.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // De geannuleerde taak rapporteert annulering in plaats van een returnwaarde.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Na de mock-klok één interval is gepasseerd, triggert de 1 Hz-hook.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // De achtergrondaak parkt hier; de executor verwerpen annuleert hem.
    // De probe wordt door de future gevangen, dus een ongepolste taak verwerpt hem toch.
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

Zie `examples/exec_loop.rs` voor een volledige demonstratie, uitgevoerd op de deterministische testbackend.

## Interface

### Executor

`Executor<D, C = SystemClock>` is een alias van `ExecutorWithClock<D, C>` onder `std`, die een kerncontext aan een driver bindt; bare-metal heeft geen systeemklok, dus `Executor<D, C>` vereist een expliciete kloktijd. Eén generieke structuur draagt beide builds tegelijk; de loop- en sluitvolgorde wordt slechts één keer geschreven.

- `new`, `with_driver_clock`, `with_clock`: construeren respectievelijk met de systeemklok, de eigen klok van de driver of een willekeurige klok; `new` is alleen beschikbaar onder `std`.
- `driver`, `ctx`, `local_wake`, `enter`: de driver, de kerncontext of de loop-wake-up handle terugkrijgen, of de context betreden.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: taak afleiden, blokkerende closure indienen, configuratie voor poolcreatie instellen; de laatste twee bestaan alleen onder `std`.
- `set_poll_budget`, `poll_budget`: installeren of lezen van de poll-budget; `PollBudget` splitst zich op in coöperatieve taakbudget en user-mode busy-poll budget; `from_mode` mapt `PollMode::BusyPoll` naar een spinvenster van maximaal 50 µs, overige wachtstrategieën behouden de interrupt-budget.
- `register_reclaim`, `unregister_reclaim`: 1 Hz afvalhaken toevoegen of verwijderen.
- `block_on`: stuurt de root-future aan. Per ronde wordt eerst de inter-kern ticket-queue geleegd, het tijdwiel en herstel-slag geavanceerd, en één coöperatieve budgetronde uitgevoerd; de enkernal fast-path springt direct naar de volgende ronde als de lokale queue, afwachtende tickets of de root-wake-up nog werk hebben; alleen als alle drie leeg zijn, wordt er gewacht. Zonder timer en als `has_dirty_reclaim()` van de driver false is, wordt `None` doorggegeven voor onbeperkt blokkeren; anders wordt er een beperkte wacht uitgevoerd op de dichtstbijzijnde deadline. De lokale lege-queue check leest alleen de lengteteller en scant de ready-ring niet. Een ronde waarin het tijdwiel geen deadline, geen reclaim hook en de driver niet dirty is, slaat het klok-lezen over; de reading blijft staan op de laatste geavanceerde positie. Daarna gekoppelde relatieve deadlines en periodieke slagen vernieuwen eerst die reading via de klok, waarna ze geresolveerd worden naar absolute tijd. Herinnering binnen een eigen gedreven future resulteert direct in een fout.
- Implementeert `Clock` en `LocalSpawn`; de destructor sluit in vaste volgorde de signalen, annuleert taken, join de werkdaden en vrijgave de driver.

`SystemClock` heeft `Instant` als oorsprong, leest monotone nanoseconden, en exclusief systeem-slaaptijd; alleen beschikbaar onder `std`. Op bare-metal levert de aanroeper eigen `Clock` via `with_clock`.

### Kerncontext en taken

`CoreContext` bevat de ready-wachtrij, de actieve-takentabel, de timerwiel, de cross-core ticket inbox en de blocking pool.

- `new`, `with_now_ns`: aanmaken vanuit nul of een gegeven leeswaarde.
- `enter`: de context betreden tot de guard wordt afgebroken; `spawn`: een taak afleiden.
- `drive_budget`, `drive_until_idle`, `drain_remote`: een coöperatief budget uitvoeren, draaien tot inactiviteit, of alleen externe tickets verwerken.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: tijdslijn advance en query; `next_deadline_ns` leest de cache die bij elk koppelen, intrekken en avancen wordt vernieuwd; de query zelf leent het tijdwiel niet.
- `next_slab_reclaim_ns`: de volgende 1 Hz-slag voor inactieve taakslot-herstel; alleen geretourneerd als er gecachte blokken zijn.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` bestaan alleen onder `std`.

De ready queue wordt aangestuurd door `CoreContext::drive_budget` en `has_queued`. `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` en `clear` zijn interne layoutdetails van de crate. `drive_budget` geeft `DriveStat { polled, has_more }` terug. `COOP_BUDGET` is het openbare collaboratieve budget; ringcapaciteit, LIFO opeenvolgend-haal limiet en vaste vorm zijn allemaal interne layoutconstanten van de crate en hebben geen externe benaming.

`spawn_local` en `try_spawn_local` leiden taken af in de huidige ingetreden context; `yield_now` geeft een keer op en draagt de herplanning over aan de FIFO-kant. `RawTask` biedt taakniveau-schikking, annulering, wake-up en connectie; `TaskSched` is de scheduler-contract die de taak draagt; `TaskHdr` is een vaste 56-byte taakhkop; `current_owner_id` retourneert de eigenaars-ID van de huidige thread.

De join-taak die wacht op `JoinHandle<T>` wordt bij voltooiingsnotificatie op de FIFO-kant geplaatst in plaats van in de meest recente wake-up-slot: een net voltooide gelijke taak eindigt doorgaans in dezelfde ronde; de joiner eerst laten draaien blokkeert hem alleen opnieuw. `JoinHandle<T>` implementeert `Future<Output = ExecResult<T>>`; onder `std` is dit alias `io::Result<T>`, op bare-metal een allocatie-onafhankelijke `hio_trait::IoResult<T>`; biedt `is_finished`, `cancel`, `detach` en `abort`. `JoinResultExt` levert op het resultaat `exec_error`, `is_cancelled`, `is_panicked` en `unwrap_or_cancel`, zodat annulering en paniek apart afgehandeld kunnen worden.

### Timering

`TimerWheel` is een vier-niveau bitmap-tijdswiel. `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` en `next_deadline_ns` dekken reserveren, annuleren, vooruitschuiven en opvragen. `SLOT_CNT` en `WHEEL_SPAN` zijn interne layoutconstanten van de crate. `NS_PER_TICK` is de openbare standaardtick, en `NS_PER_TICK_NZ` is de `NonZeroU64`-vorm die door tick-constructors wordt gebruikt. `tick_ns` en `span_ns` rapporteren respectievelijk de actieve tick-instelling en de maximaal representeerbare duur. `WHEEL_SPAN` wordt altijd in ticks geteld (2²⁴ ticks), dus `span_ns = WHEEL_SPAN × tick_ns`: bij de standaardinstelling van 1 ms is dit ca. 4,7 uur, bij 250 µs ca. 70 minuten, bij 125 µs ca. 35 minuten.

`sleep` en `sleep_until` retourneren `Sleep` met een ingebed `TimerNode`, zonder geheugentoewijzing; de node wordt bij de eerste poll in-place geïnitieerd, dus een `Timeout` waarvan de innerlijke future al klaar is en die nooit gepolst wordt, schrijft alleen de deadline-beschrijving en bouwt geen node; `node` retourneert `None` vóór de eerste poll. `timeout` en `timeout_at` retourneren `Timeout<F>`; time-out rapporteert `Elapsed`; `interval` retourneert `Interval`, `tick` avanceert per periode en slaat ophopende slagen over. `Deadline` accepteert `Instant` (alleen `std`) of een nanoseconden-reading.

`register_reclaim`, `try_register_reclaim` en `unregister_reclaim` beheren 1 Hz-recyclinghooks die in een context worden opgenomen, met een interval van `RECLAIM_INTERVAL_NS`. `TimerStat { fired, reclaimed }` rapporteert het aantal getriggerde nodes en het aantal uitgevoerde hooks tijdens één advance-stap. Registratie vindt plaats in de context die op het moment van de aanroep actief is, of in een context die expliciet is benoemd als `Executor`/`CoreContext`. De geretourneerde `ReclaimId` registreert de bezittende context en de slotkey met generatie, en is `!Send`: bij annulering wordt alleen de bezittende context gecontroleerd, onafhankelijk van welke context momenteel actief is. Nadat de bezitter is vernietigd, wordt `false` geretourneerd.

`WeakReclaim<T>` demoot `Rc<T>` naar een zwakke referentie en registreert deze; het reclaimritme verlengt de levensduur van de eigenaar niet: elke tik probeert slechts éénmalig op te waarderen, wanneer de eigenaar is vrijgegeven is het een no-op, `is_alive` en `has_reclaim` retourneren beide `false`, waarna de idle-lus eindeloos in rust blijft. `new` verpakt de eigenaar, `is_alive` controleert de levensvatbaarheid rechtstreeks.

### Blocking pool

De blokkerende pool staat volledig onder het `std`-feature. `BlockingPool` creëert de eerste worker-thread pas bij de eerste `spawn`; threads die langer dan `idle_timeout` inactief zijn, sluiten zichzelf.

- `new(cfg)`, `with_wake(cfg, wake)`: maakt een pool aan volgens de configuratie; de laatste voegt een lus-wekkerbron toe.
- `spawn`: een closure indienen en een `BlockingHandle<R>` retourneren.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: tellingen observeren of de pool afsluiten.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: standaardlimiet `DEFAULT_MAX_THREAD`, standaard inactieve timeout `DEFAULT_IDLE_TIMEOUT`; `worker_init` is een hook die per worker-thread één keer vóór de eerste taak wordt uitgevoerd; standaard no-op, platforms kunnen hiermee energie-efficiënte kernbinding of achtergrond-QoS instellen.
- `BlockingHandle` implementeert `Future<Output = io::Result<R>>` en biedt `is_finished`, `cancel` en `abort`; de handle laten vallen annuleert de taak.
- `spawn_blocking` en `try_spawn_blocking`: een closure indienen in de huidige betreden context.

### Cross-core wake-up en fouten

`WakeDrainQueue` is de ticket-inbox aan de eigenaarthreadzijde; `set_remote_wake` installeert de lus-wekkerbron; `WakeReturn` is het producerhandvat dat aan de afgelegen thread wordt doorgegeven.

Cross-core tickets worden rechtstreeks op de inbox-pointer van het taakrecord geschreven, zonder via een register te gaan en zonder locking. De inbox wordt per generatie hergebruikt; tickets met een onjuiste generatie worden ongewijzigd teruggestuurd naar de verzender, zodat vertraagde wakers niet in een nieuwe context worden geschreven. Bij vernietiging van de context keert de inbox terug naar de procesinterne hergebruikspool in plaats van te worden geannuleerd.

`ExecError` distingueert taak-annulering, taak-paniek, afwezigheid van executor en gesloten executor; onder `std` wordt omgezet naar `std::io::Error`, op bare-metal naar `hio_trait::IoError`, met de specifieke oorzaak gecodeerd in het raw system-code veld; `JoinResultExt` kan daardoor annulering en paniek nog steeds apart afhandelen. `TaskWakeRef` blijft een 8-byte zero-atomic handle, `TaskHdr` blijft 56 byte; beiden zijn compile-time vastgespeld via `assert_size!`.

## Details van de prestatietest

${ ./bench/detail.md }
