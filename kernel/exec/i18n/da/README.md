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
- Konstant tidsforbrug ved timing: Det firetrins bitmappet tidsdæk med 64 slots optager i alt 4 KB. Næste udløbsdato bestemmes i ét trin ved rotation af bitmappen og tælling af ledende nuller, og alle tomme slots springes over. Desuden tilbydes en uafhængig `TimerSlot`, som kan geninstalleres og annulleres på stedet. `with_tick_ns` kan ændre intervallet til 250 µs eller 500 µs, mens det firetrins layout med 64 slots og forbruget på 4 KB forbliver uændret; den maksimale periode, en hel cyklus kan repræsentere, forkortes i takt med intervallet. Udløbsdatoer med subinterval følger den præcise nanosekundbane, og linked listen forbliver uændret, mens tiden endnu ikke er inde. Ved overgang mellem niveauer genfordeles hele listen over udløbne poster samlet i ét hug, og FIFO-ordningen bevares inden for hvert slot. Masseannullering foretager kun én genberegning efter fjernelse af den aktuelle mindste værdi, så man undgår at genindsætte poster én ad gangen.
- Inertielt vægur og hooks efter opvågning: `now_ns` / `now_ms` læser den monotone klokke, som kørselscyklusserne cacher, mens `wall_clock_us` / `wall_clock_ms` undgår hyppige `clock_gettime`-systemkald ved inertiel kalibrering; `register_wake_hook` tillader forbindelsespools eller tilstandsmaskiner at registrere ressourcelette callbacks pr. generation efter kernalens opvågning.
- Vægtet gruppeplanlægning: Hjælpeplanlægningsgrupper vælges efter den mindste skalede virtuelle køretid. Omregning af andele erstattes af forudberegnede fastkomma-reciprokker, så beregningen kræver kun én multiplikation-akkumulation og én højrebitsskift i stedet for heltalsdivision. Ved hver poll beregnes forbruget ud fra forskellen på vægurklokken, og en enkelt beregning begrænses af det samarbejdende tidsstykke; tid, hvor en kerne-tråd overtages af operativsystemet, medregnes ikke i den overtagede gruppe. Selv ægte blokering inden for en poll registreres kun som ét tidsstykke, fordi den allerede besætter hele kernen, og blokerende opgaver burde i stedet håndteres af blokeringpoolen. Kerner, der aldrig bruger hjælpegrupper, springer fuldstændig genindstillingen ved inaktivitet over.
- Inaktiv hukommelsegenindvindelse: 1 Hz-genvindelseshook advancerer med sløkken; slot-tabeller, bufferpulje eller drivere kan dermed aflevere inaktiv fysisk hukommelse uden dedikeret timed opgave. Hooks opbevares i en generation-denseret slot-tabel; afmelding og livstjek er konstant tid, taktsnapshot genbruger samme buffer, ingen allokering ved stationær drift. Opgave-slottabellens inaktive størrelsesklasser hænger også på denne takt, og kun når der er bufferede blokke, inddrages næste genvindelsestid i stopbudgettets øvre grænse.
- Ladstart blokeringspulje: først ved den første blokerende opgave oprettes en arbejstråd; efter inaktiv timeout afslutter tråden sig selv, og kernel uden blokeringsmulighed efterlader ingen tråde. Resultater returneres via en låsfri enkeltværdikanal; ventende poler uden lås, og både afbestilling og puljefluksering løses til eksplicitte fejl.
- Ordnet lukning: afvikleren lukker først den rod-vækning, derefter annullerer aktive opgaver, rydder tidshulet, samler arbejds-tråde, og endelig frigør driveren. For sent komne vækninger rammer kun den lukkede signal.
- `no_std` + `alloc` dobbeltspor: standard `std`-feature giver systemur, blokerende trådpulje og standardbiblioteks-fejlkonvertering. Med standardfeatures lukket compileres schedulerkernal, tidshjul og ticketindkasse fuldt ud; lokal tilstand bæres nu af en enhedlig slotinterface. Bare-metal-platforme kan bruge `register_bare_tls_hook` til at registrere en callback for "nuværende kern-id + per-kern-slot-pige"; uregistrerede falder tilbage til kern 0's indbyggede statiske slot.

## Filstruktur

- `src/lib.rs`: Oversigt på pakkeniveau og eksport af offentlige grænseflader.
- `src/task/`: Opgavehoveder, biaserede referencetællinger, tilstandsmaskiner og rå opgavehåndtag.
- `src/slab.rs`: Cache af opgaveslots pr. kerne og størrelsesklasse, opdeling i 16 KiB-sider og genindvinding på sidenu niveau.
- `src/tls.rs`: Enhedlige slots til kerne-lokal status, værts-trådslokal data og callbacks for slots i bare-metal-kode.
- `src/cold_mutex.rs`: Mutex til kolde spor: en værts-`Mutex` eller en bare-metal-spinlock med ét byte.
- `src/portable.rs`: Konvergens ved panic, afslutning ved overflow i referencetællingen og tilbagevenden efter yield.
- `src/waker.rs`: Vække-tabeller med to spor, udlånte vækkere og kerneoverskridende postkasser til billetter.
- `src/queue/`: Klarhedshjul, overflow-linked lister, samarbejdende budgetter og kernekontekster.
- `src/timer/`: Tidsdæk, søvn- og timeout-primitiver, periodisk timing og genindvindingshooks.
- `src/blocking.rs`: Blokerende trådpool, der oprettes ved behov og lukker ved inaktivitet (kun `std`).
- `src/exec/`: Kørselsloop, systemklokke og nedlukningsrækkefølge.
- `src/join.rs`: Håndtag til opgaveforbindelse og udvidelse af resultater.
- `src/comb.rs`: `join`, `try_join`, `select` og `Either` uden allokering.
- `src/error.rs`: Årsager til opgavefejl.
- `examples/exec_loop.rs`: Fuldstændig demonstration: afledte opgaver, yield, timing, blokering og oprydning ved nedlukning.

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
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` findes kun under `std`.

Køen af klare opgaver styres af `CoreContext::drive_budget` og `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` og `clear` er interne implementeringsdetaljer i crate. `drive_budget` returnerer `DriveStat { polled, has_more }`. `COOP_BUDGET` er det offentlige samarbejdsbudget; kapaciteten i den cirkulære kø, øgrænsen for efterfølgende LIFO-hentninger og de faste former er interne implementeringskonstanter i crate og navngives ikke eksternt.

`spawn_local` og `try_spawn_local` udleder opgaver i den nuværende indgåede kontekst; `yield_now` afleverer én gang og lader FIFO-enden håndtere genplanlægning. `RawTask` tilbyder opgaveniveau planlægning, afbestilling, wake og tilslutning; `TaskSched` er den schedulerkontrakt, opgaven bærer, `TaskHdr` er et fast 56 bytes opgavehoved, og `current_owner_id` returner nuværende trådens ejernummer.

Opgaver, der afventer en `JoinHandle<T>`, placeres af færdiggørelsens notifikation i FIFO-enden i stedet for den seneste wake-slot: ligesiden opgaver, der lige er færdige, slutter normalt samme runde, og at køre samlebemand først kun får den til at bloker igen. `JoinHandle<T>` implementerer `Future<Output = ExecResult<T>>`; under `std` er dette alias `io::Result<T>`, på bare-metal en allokering-uafhængig `hio_trait::IoResult<T>`; tilbyder `is_finished`, `cancel`, `detach` og `abort`. `JoinResultExt` tilbyder på resultaterne `exec_error`, `is_cancelled`, `is_panicked` og `unwrap_or_cancel`, så afbestilling og panik kan behandles adskilt.

### Timer

`TimerWheel` er et firetrins bitmappet tidsdæk. `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` og `next_deadline_ns` dækker montering, annullering, fremrykning og forespørgsel; `SLOT_CNT` og `WHEEL_SPAN` er interne implementeringskonstanter i crate, mens `NS_PER_TICK` er det offentlige standardinterval, og `NS_PER_TICK_NZ` er dets `NonZeroU64`-form, som intervalkonstruktoren bruger; `tick_ns` og `span_ns` rapporterer henholdsvis det aktuelle interval og den længste periode, som dækket kan repræsentere. `WHEEL_SPAN` beregnes altid i intervaller (2²⁴ ticks), således at `span_ns = WHEEL_SPAN × tick_ns`: ved standardværdien svarer det til cirka 4,7 timer ved 1 ms, cirka 70 minutter ved 250 µs og cirka 35 minutter ved 125 µs.

`sleep` og `sleep_until` returnerer en `Sleep` med indlejret `TimerNode`, uden at allokere hukommelse; noden initialiseres in-place ved første polling, så en `Timeout`, hvis inder future allerede er klar og aldrig polles, kun skriver en udløbstidsbeskrivelse uden at konstruere noden; `node` returnerer `None` før første polling. `timeout` og `timeout_at` returnerer `Timeout<F>`; timeout rapporteres som `Elapsed`; `interval` returnerer `Interval`, og `tick` fremskyder pr. periode og springer over opsamlede takt. `Deadline` accepterer `Instant` (kun `std`) eller et nanosekund-reading.

`register_reclaim`, `try_register_reclaim` og `unregister_reclaim` håndterer 1 Hz-genindvindingshooks, der føjes til kontekster, med et interval på `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` rapporterer antallet af knuder, der blev udløst under én fremrykning, samt antallet af hooks, der blev kørt. Registrering sker i den kontekst, der var aktiv ved kaldet, eller i en kontekst navngivet af `Executor`/`CoreContext`. Den returnerede `ReclaimId` registrerer ejer-konteksten samt en slot-nøgle med generationstal og er `!Send`: Ved annullering undersøges kun ejer-konteksten, uafhængigt af hvilken kontekst der aktuelt er aktiv; når ejer-konteksten destrueres, returneres `false`.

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

Kerneoverskridende billetter leveres direkte til postkassepejleren i opgaveregistreringen uden at passere gennem nogen registreringsdatabase eller låse. Postkasser genbruges pr. generation, og billetter med forkert generationstal returneres uændret til afsenderen, så forsinkede vækkere ikke skriver til en ny kontekst. Når en kontekst destrueres, returneres postkassen til en genbrugsdatabase inden for processen i stedet for at blive annulleret.

`ExecError` skelner mellem opgave-afbestilling, opgave-panik, manglende eksekutør og lukket eksekutør; under `std` konverteres til `std::io::Error`, på bare-metal til `hio_trait::IoError`, med den konkrete årsag kodet i råsystemkod-feltet, så `JoinResultExt` stadig kan skelne afbestilling fra panik. `TaskWakeRef` forbliver en 8 bytes nul-atomær handle, og `TaskHdr` forbliver 56 bytes; begge fastlåst af kompileringstidens `assert_size!`.

## Detaljer for ydeevneudværing

${ ./bench/detail.md }
