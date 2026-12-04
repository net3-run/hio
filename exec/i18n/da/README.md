# hio_exec

hio's enkerne-schedulerkernal. Et OS-tråd ejer eksklusivt en eksekveringskern; opgaver, klarhedskø, tidshjul og blokeringspulje tilhører alle dette tråd. Schedulingens hede sti er låsfri og udsteder ingen atomære instruktioner.

Den tilbyder det øverste lag tre funktioner: at oprette og vække opgaver, at vække opgaver efter en udløbetid, og at delegere blokerende kald til tråde uden for kerne. Fuldbydelsesbegivenheder sendes ind af kaldendes driver, så samme kerne kan køre på både en reel platformdriver og en deterministisk testbagende i ren hukommelse.

## Ydeevneudværing

${ ./bench.md }

## Kerneegenskaber

- Forudjusteret referencetælling: 56-bytes opgavehoved bruger en almindelig tæller i ejertråden; kun tværkerne-klonede våkkere bruger fjernt tælling. Lokal vækning, kloning og frigørelse er alle almindelige læs/skriv.
- Paginerede opgaveslots: fem størrelsesklasser fra 128 til 2048 bytes, 16-byte-justerede, skåret fra 16 KiB-sider. Hver kern buffrer frie blokke lokalt; de hede stier for afledning og færdiggørelse udsteder ingen atomære instruktioner, og adressen ændres ikke, mens opgaven lever. Når alle blokke i en side er returnerede, gives siden direkte tilbage til den globale allokator; størrelsesklasser, der ikke er brugt i hele én 1 Hz-takt, skubber også bufferede blokke tilbage til siden, så inaktive kernel ikke holder på hukommelse i lang tid. Futures med justeringskrav over 16 bytes falder tilbage til uafhængig heap-allokering.
- Nul-atomær rod-wake: `block_on`-rodens future-wakker placerer referencetal og wake-bit i ejertrådens almindelige cel; lokal wake, kloning og frigivelse udsteder ingen atomære instruktioner. Kun wakere, der er klonede til andre tråde, opgraderes til stærke referencer og noterer via atomære felter. Tværkern-wake udsendes via en låsfri hookslot, uden lås pr. wake; ved lukkesignal venter man først, indtil pågående tværkern-signaler er afsluttet, hvorefter resterende lokale referencer omsættes til et stærkt referencetal, og forsinkede wakere genindsamles af den sidste tråd, der frigiver dem.
- Én indgangssløkke: eksekutøren indgår kun én gang i kontekst pr. runde; wake-tickets, tidsskridt og opgaavedrivning genbruger samme indgangstilstand. En runde uden timer laver lat sampling af uret hvert 64. taktskridt, og en tom eller ren lokal sløkke kalder ikke uret hver runde mere.
- Fjern-wake-drevet adaptiv spin: kun når tickets faktisk har tværgået kernel, eller rodens future har observeret en fjern-wake, nulstilles stopbudgettet til `SHORT_SPIN_CNT`; hver spin halveres, hvis der ikke ventes på arbejde. En ren enkerne-I/O-sløkke har derfor nul spin før kerneafventning, og fjernproducerersudbrud kan gribe den næste wake straks derefter.
- Opgaver bærer ingen referencer: opgaver, der udledes via kernekontekst, registrerer kun kontekstnummer, indkassespile og generation; oprettelse og frigivelse kræver hver én referenceantal færre. Tværkern-tickets lander direkte i indkassen, uden globalt registertur. Indkasser genbruges pr. generation, udløbne tickets returneres til afsenderen, så forsinkede wakere ikke skriver ind i en ny kontekst.
- Allokationsfri klar-kø: en 2 KB fast ring bor permanent i L1-cache; derudover en seneste-vækning slot og en intrusiv overflow-peeked, der genbruger opgavehovedfelter. Når topbelastningen ebbes, vender køen tilbage til sin faste plads.
- Konstant tidsbestemmelse: fire-niveauer 64-slot bitmap-tidshjul optager i alt 4 KB; næste udløbstid beregnes på én gang ved bitmaps rotation og tælling af hældende nuller, tomme slots springes alle over. `with_tick_ns` kan ændre takten til 250 µs eller 500 µs; fire-niveauer 64-slot-lægning og 4 KB-behøvet er uændret, den repræsenterbare varighed pr. fulde runde forkortes med takten. Undertak-udløbstider går via en præcis nanosekund-hedsti; uafsluttede beholdes som intakte koblet liste; ved tværniveaufokascattering genfordelt hele udløbte listen som batch, samme slot opretholder FIFO. Batch-afbestilling beregner kun én gang efter fjernelse af det nuværende minimum, undgående punktvis gennescan.
- Vægtet gruppeplanlægning: hjælpeplanlægningsgrupper vælges ud fra minimum skaleret virtuel køretid. Andelsoverføring bruger forudberegnede faste-komma-omvendte; én ganke-læg og én højre-shift er tilstrækkelig til atregning, uden heltalsdivision. Atregning sampler monotone ur hvert 8. opgave og bogholder pr. opgave via batch-gennemsnit, bevarer andelsfeedback og reducerer urkalde. Kernel, der aldrig har brugt hjælpegrupper, springer fuldstændigt tom-reset over.
- Inaktiv hukommelsegenindvindelse: 1 Hz-genvindelseshook advancerer med sløkken; slot-tabeller, bufferpulje eller drivere kan dermed aflevere inaktiv fysisk hukommelse uden dedikeret timed opgave. Hooks opbevares i en generation-denseret slot-tabel; afmelding og livstjek er konstant tid, taktsnapshot genbruger samme buffer, ingen allokering ved stationær drift. Opgave-slottabellens inaktive størrelsesklasser hænger også på denne takt, og kun når der er bufferede blokke, inddrages næste genvindelsestid i stopbudgettets øvre grænse.
- Ladstart blokeringspulje: først ved den første blokerende opgave oprettes en arbejstråd; efter inaktiv timeout afslutter tråden sig selv, og kernel uden blokeringsmulighed efterlader ingen tråde. Resultater returneres via en låsfri enkeltværdikanal; ventende poler uden lås, og både afbestilling og puljefluksering løses til eksplicitte fejl.
- Ordnet lukning: afvikleren lukker først den rod-vækning, derefter annullerer aktive opgaver, rydder tidshulet, samler arbejds-tråde, og endelig frigør driveren. For sent komne vækninger rammer kun den lukkede signal.
- `no_std` + `alloc` dobbeltspor: standard `std`-feature giver systemur, blokerende trådpulje og standardbiblioteks-fejlkonvertering. Med standardfeatures lukket compileres schedulerkernal, tidshjul og ticketindkasse fuldt ud; lokal tilstand bæres nu af en enhedlig slotinterface. Bare-metal-platforme kan bruge `register_bare_tls_hook` til at registrere en callback for "nuværende kern-id + per-kern-slot-pige"; uregistrerede falder tilbage til kern 0's indbyggede statiske slot.

## Filstruktur

| Fil                     | Indhold                                                                                      |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pakkeniveauoversigt og eksport af offentligt interface.                                      |
| `src/task/`             | Opgaveshoveder, biaseret referencetælling, tilstandsmaskine og rå opgavehåndtag. |
| `src/slab.rs`           | Per-kern-størrelsesklasse-opgaveslotsbuffer, 16 KiB paginering og side-niveau genindvindelse.  |
| `src/tls.rs`            | Enhedlig kerne-lokal tilstand-slot, værtstråds-locale og bare-metal slots-kallback.   |
| `src/cold_mutex.rs`     | Kold sti-exklusivitet: værts `Mutex` eller bare-metal enkelt-byte spinlås.      |
| `src/portable.rs`       | Panik-konvergens, referencetal-overflow-afslutning og afleveringsfallback.             |
| `src/waker.rs`          | Dobbeltsti vækningstabel, lånt våkker og tværkerne kupon-indboks.                            |
| `src/queue/`            | Klar-ring, overflow-kæde, kooperativt budget og kerneskontekst. |
| `src/timer/`            | Tidshjul, søvn- og timeout-primitiver, periodisk timing og genbrugshager. |
| `src/blocking.rs`       | Blokerende trådpulje med behovsbaseret oprettelse og inaktiv afslutning (kun `std`).       |
| `src/exec/`             | Eksekutor-loop, systemur og nedlukningsrækkefølge. |
| `src/join.rs`           | Opgave-join-håndtag og resultat-udvidelse.                                                   |
| `src/comb.rs`           | Null-allokerende `join`, `try_join`, `select` og `Either`. |
| `src/error.rs`          | Årsager til opgavefejl.                                                                      |
| `examples/exec_loop.rs` | Komplet demo: udledning af opgaver, afståelse, tidbaseret, blokade og oprydning ved lukning. |

## Brug og interface

```rust
//! Driver en `Executor` på en deterministisk mock-baggrund: udled opgaver,
//! samarbejdende afslutning, vent på sleep, interval og timeout, aflever en
//! blokerende closure, monter en 1 Hz genvindelseshook, og demonstrer at
//! baggrundsupgaver afbestilles ved eksekutørens destruering.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Tæl antallet af modtagne genvindelsestakt.
struct TickHook {
  /// Modtagne taktantal.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sætter et flag, når den future, der bærer det, forsvinder.
struct DropProbe {
  /// Flag deles med hovedtråden.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonstrerende samlet værdi.
struct Summary {
  /// Udledte opgaves output, læst via `JoinResultExt`.
  joined: u32,
  /// Opgaveoutput udledt via fri indgang.
  nested: u32,
  /// Afleveret blokerende closure-output.
  offloaded: u32,
  /// Antal genvindelsestakt modtaget under rodens future-sleep.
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
    // Udledte opgave afleverer tre gange før den producerer værdien.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Frie indgang peger på kontekst, som denne tråd er indgået i.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokerende closure kører uden for kerne og returnerer resultat via sløkken.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Én takt pr. periode, leveret af samme 4 KB tidshjul.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Inner sleep overstiger udløbstid, så race slår først med timeout.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Afbestillet opgave rapporterer afbestilling i stedet for returværdi.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Når simuleringuret krydser en interval, udløses 1 Hz hook.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Baggrundsupgave stopper her; forsvinden af eksekutør afbestiller den.
    // Probe fanges af future, så en uforventet opgave forsvinder den stadig.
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

Den komplette demo findes i `examples/exec_loop.rs` og køres på en deterministisk testbagende.

## Interface

### Afvikler

`Executor<D, C = SystemClock>` er et alias for `ExecutorWithClock<D, C>` under `std`, der binder en kernekontekst sammen med en driver. Bare-metal har intet systemur, så `Executor<D, C>` skal eksplicit angive urtypen. Én generic struktur bærer begge builds, og sløkke- og lukkeværdi skrives kun én gang.

- `new`, `with_driver_clock`, `with_clock`: konstruerer henholdsvis med systemur, drivers eget ur eller vilkårligt ur; `new` er kun tilgængeligt under `std`.
- `driver`, `ctx`, `local_wake`, `enter`: hent driver, kerne-kontekst, loop-vækningshåndtag, eller træd ind i konteksten.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: udleder opgaver, indsender blokerende closures og sætter pulje-konfiguration før oprettelse; de sidste to eksisterer kun under `std`.
- `set_poll_budget`, `poll_budget`: installerer eller læser poll-budget; `PollBudget` opdeles i samarbejdende-opgavebudget og brugerfladets-busy-poll-budget; `from_mode` mapper `PollMode::BusyPoll` til et spin-vindue på højst 50 µs, mens øvrige afventningsstrategier beholder interrupt-budget.
- `register_reclaim`, `unregister_reclaim`: tilføj eller fjern en 1 Hz genopvindingshook.
- `block_on`: driver rodens future. Hver runde rydder først tværkern-tickets, fremskynder tidshjul og genvindelsestakt, og udfører én samarbejdse-budgetrunde. Enkerne-hedsti går direkte videre til næste runde, hvis lokal kø, uafklarede tickets eller rod-wake stadig har arbejde; kun når alle tre er tomme, afventes. Med ingen timer og driverens `has_dirty_reclaim()` falsk, indsendes `None` for ubegrænset blokering, ellers begrænset afventning efter nærmeste udløbstid. Lokal tom-kø-tjek læser kun længdetal, scannet ikke klarhedsringen. En runde hvor tidshjul har ingen udløbstid, ingen genvindelseshook, og driveren er ren, springer ur læsning over; aflæsningen forbliver ved seneste fremskridt. Herefter monterede relative udløbstider og periodiske takt opdaterer først aflæsningen via uret, derefter omsættes den til absolut tid. Re-indspring i den selv-drevne future giver direkte fejl.
- Implementerer `Clock` og `LocalSpawn`; destruktøren lukker signalet, annullerer opgaver, samler arbejds-tråde og frigør driveren i en fast rækkefølge.

`SystemClock` bruger `Instant` som referencepunkt; aflæsninger er monotone nanosekunder med system-sleep tid fratrækket, kun tilgængeligt under `std`. På bare-metal indsendes tilkalderen sin egen `Clock` via `with_clock`.

### Kerne-kontekst og opgaver

`CoreContext` indeholder klar-køen, aktive-opgaver-tabel, tidshul, tværkerne kupon-indboks og blok-pulje.

- `new`, `with_now_ns`: oprettelse fra nul eller et givet læsning.
- `enter`: træd ind i konteksten indtil vagten destrueres; `spawn` udleder en opgave.
- `drive_budget`, `drive_until_idle`, `drain_remote`: udfør en runde samarbejdsbudget, kør indtil tomgang, eller behandl kun fjerntliggende kuponer.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: fremskridt og forespørgsler på tidslinjen; `next_deadline_ns` læser en cache, der opdateres ved hver montering, afmelding og fremskridt; forespørgslen låner ikke tidshjulet.
- `next_slab_reclaim_ns`: næste 1 Hz genvindelsestakt for inaktive opgaveslots, returneres kun når der er bufferede blokke.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` eksisterer kun under `std`.

`ReadyQueue` er en null-allokerende klarhedskø, tilgængelig via `CoreContext::ready`; internt sammensat af `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` og længdeforespørgsler; `drive_budget` returnerer `DriveStat { polled, has_more }`. Fast form beskrevet af konstanterne `L1_RING_CAP`, `LIFO_STREAK_MAX` og `COOP_BUDGET`.

`spawn_local` og `try_spawn_local` udleder opgaver i den nuværende indgåede kontekst; `yield_now` afleverer én gang og lader FIFO-enden håndtere genplanlægning. `RawTask` tilbyder opgaveniveau planlægning, afbestilling, wake og tilslutning; `TaskSched` er den schedulerkontrakt, opgaven bærer, `TaskHdr` er et fast 56 bytes opgavehoved, og `current_owner_id` returner nuværende trådens ejernummer.

Opgaver, der afventer en `JoinHandle<T>`, placeres af færdiggørelsens notifikation i FIFO-enden i stedet for den seneste wake-slot: ligesiden opgaver, der lige er færdige, slutter normalt samme runde, og at køre samlebemand først kun får den til at bloker igen. `JoinHandle<T>` implementerer `Future<Output = ExecResult<T>>`; under `std` er dette alias `io::Result<T>`, på bare-metal en allokering-uafhængig `hio_trait::IoResult<T>`; tilbyder `is_finished`, `cancel`, `detach` og `abort`. `JoinResultExt` tilbyder på resultaterne `exec_error`, `is_cancelled`, `is_panicked` og `unwrap_or_cancel`, så afbestilling og panik kan behandles adskilt.

### Timer

`TimerWheel` er et fire-niveauer bitmap-tidshjul; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` dækker montering, afmelding, fremskridt og forespørgsler; `SLOT_CNT`, `WHEEL_SPAN` og `NS_PER_TICK` beskriver dens faste slots og standardtakt; `tick_ns` og `span_ns` rapporterer driftstakt og den længste repræsenterbare varighed. `WHEEL_SPAN` tælles altid i taktskridt (2²⁴ takt), så `span_ns = WHEEL_SPAN × tick_ns`: standard 1 ms giver ca. 4,7 timer, 250 µs ca. 70 minutter, 125 µs ca. 35 minutter.

`sleep` og `sleep_until` returnerer en `Sleep` med indlejret `TimerNode`, uden at allokere hukommelse; noden initialiseres in-place ved første polling, så en `Timeout`, hvis inder future allerede er klar og aldrig polles, kun skriver en udløbstidsbeskrivelse uden at konstruere noden; `node` returnerer `None` før første polling. `timeout` og `timeout_at` returnerer `Timeout<F>`; timeout rapporteres som `Elapsed`; `interval` returnerer `Interval`, og `tick` fremskyder pr. periode og springer over opsamlede takt. `Deadline` accepterer `Instant` (kun `std`) eller et nanosekund-reading.

`register_reclaim`, `try_register_reclaim` og `unregister_reclaim` administrerer 1 Hz-reclaim-hooks i contexten med perioden `RECLAIM_INTERVAL_NS`. Registrering returnerer en generation-bærende `ReclaimId`; `TimerStat { fired, reclaimed }` rapporterer antallet af udløste noder og udførte hooks pr. fremdrift.

`WeakReclaim<T>` nedgraderer `Rc<T>` til en svag reference og registrerer derefter; reclaim-takten forlænger ejerens levetid ikke: hver tak forsøges opgradering kun én gang, og når ejeren er frigivet, er det en tomoperation; `is_alive` og `has_reclaim` returnerer begge `false`, hvorefter idle-loopen parkerer uendeligt. `new` kapsler ejeren; `is_alive` tjekker levestatus direkte.

### Blok-pulje

Blokeringspuljen befinder sig som helhed under `std`-feature. `BlockingPool` opretter sin første arbejstråd først ved den første `spawn`; tråde, der har været inaktive længere end `idle_timeout`, afslutter sig selv.

- `new(cfg)` og `with_wake(cfg, wake)`: opretter poolen efter konfigurationen; sidstnævnte medfølger en loop-vågningskilde.
- `spawn`: indsend en closure og returner `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observer tellet eller luk puljen.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: standard øvre grænse `DEFAULT_MAX_THREAD`, standard inaktiv `DEFAULT_IDLE_TIMEOUT`; `worker_init` er en hook, der udføres én gang pr. arbejstråd før den første opgave; standard er ingen handling, platformen kan bruge den til at sætte energieffektiv kernebinding eller baggrunds-QoS.
- `BlockingHandle` implementerer `Future<Output = io::Result<R>>` og tilbyder `is_finished`, `cancel` og `abort`; at smide håndtaget annullerer opgaven.
- `spawn_blocking` og `try_spawn_blocking`: indsend en closure til den aktuelle indtrådte kontekst.

### Tværkerne-vækning og fejl

`WakeDrainQueue` er en billetterboks på ejertrådens side; `set_remote_wake` installerer loop-vågningskilden; `WakeReturn` er producenthåndtaget, der udleveres til fjerntråden.

Hver kerne-konteksts indboks registreres i et skifte-registrat efter ejertråd og kontekstnummer; når en kupon vender tilbage til en opgave, hentes producenthåndtaget efter nummer. Indbakken registreres først ved lukning; for sent komne kuponer frigøres af afsenderen på stedet.

`ExecError` skelner mellem opgave-afbestilling, opgave-panik, manglende eksekutør og lukket eksekutør; under `std` konverteres til `std::io::Error`, på bare-metal til `hio_trait::IoError`, med den konkrete årsag kodet i råsystemkod-feltet, så `JoinResultExt` stadig kan skelne afbestilling fra panik. `TaskWakeRef` forbliver en 8 bytes nul-atomær handle, og `TaskHdr` forbliver 56 bytes; begge fastlåst af kompileringstidens `assert_size!`.

## Detaljer for ydeevneudværing

${ ./bench/detail.md }
