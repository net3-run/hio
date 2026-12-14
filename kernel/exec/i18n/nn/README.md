# hio_exec

Schedulingkjerne for enkjerner i hio. Ein operativsystemtråd eiger eksklussivt ein utføringsskjern; oppgåver, klar-kø, tidsrulle og blokkeringspool høyrer alle til den tråden. Hot path for scheduling er låsfrï og sender ikkje atomære instruksjonar.

Det gjev øvringa tre ting: opprette og vekje oppgåver, vekje oppgåver ved utsetjingstid, og overlate blokkeringskall til trådar utanfor kjernen. Fullføringshendingar sendast frå drivaren til kalleren, slik at den same kjernen kan køyre både på ekte platformdrivarar og på ein deterministisk test-backend i rein minne.

## Prestasjonstesting

${ ./bench.md }

## Hovudpremiar

- Biasert referanseteljing: 56-bytes oppgåvehovud brukar vanleg teljing i eigartråden; berre tverrkjernen klonde vekjarar går via fjernteljing. Lokal vekking, kloning og frigjering er alle vanlege les- og skriveoperasjonar.
- Paginerte oppgåveslote: fem storleiksclassar (128–2048 byte) blir kutta ut frå 16 KiB-sider med 16-bytes-alignement. Kvar skjern holder ein kache av ledige blokkar. Hot path for avledning og fullføring sender ikkje atomære instruksjonar, og adressa er konstant medan oppgåven lever. Når heile sida med blokkar blir sendt tilbake, overlats sida direkte til den globale allokeringstjenaren. Storleiksclassar som ikkje blir brukte i eint 1 Hz-tak får òg dei cachede blokkane sine sendt tilbake til sida, slik at ledige skjernar ikkje held på minne i lang tid. Futurer som krev meir enn 16 bytes alignement fell tilbake til separat heapallokering.
- Nul-atomar rot-vakning: vakningstjeneren til rot-future i `block_on` legg referanseantall og vakningsbit i vanlege fel i eigartråden. Lokal vakning, kloning og frigjeving sender ikkje atomære instruksjonar. Berre vakningstjenarar som blir klonde til andre tråd oppgraderast til sterke referansar og varslar loopa via atomære felt. Tverskjerns vakningar blir sendte via eit låsfrït hok-slot og låsar ikkje lenger for kvar vakning. Ved stengingsignal ventar ein først på at pågåande tverskjerns signal skal kome ut, før ein konverterer dei verjande lokale referansane til sterke referanseantall. Seint komne vakningstjenarar blir innsamla av den siste tråden som frigjev dei.
- Eint-gang-inngangsloop: køyraren gjer berre eitt kontekst-inngang per runde. Vakningsbillettar, tidsframdrift og oppgåvekøyring delar same innstillingstilstand. I rundar utan timerar blir klocka lat-sampla kvar 64. runde for innsamling, og ledige eller reinte lokale loopar kallar ikkje lenger klocka kvar runde.
- Fjern-tråkk-styrdd adaptiv spinn: berre når ein reell tverskjerns billett har strøma tilbake, eller rot-future observerer ein fjern vakning, blir opphaldsbudsjettet resetta til `SHORT_SPIN_CNT`. Kvar spinn som ikkje får arbeid halverast. Reine enkjernes I/O-loopar får dermed null spinn før kjernvent, og når ein fjern produsent sender ei burst fangar dei neste vakning som følgjer.
- Oppgåver held ikkje referansar: oppgåver avledde via kjernkonteksten registrerer berre kontekstnummer, innboks-punktør og generasjon. Generering og frigjeving krev kvar sin referanseantals-eining mindre. Tverskjerns billettar fall direkte i innboksen utan å skanne den globale registertabellen. Innboksen blir gjenbruken per generasjon; utgå ende billettar blir sende tilbake til avsenderen, slik at seint komne vakningstjenarar ikkje skriv i ny kontekst.
- Null-tildelings klare-kø: Ein 2 KB fast ring bor i L1-cache, pluss ein nyleg vekka slot og ein invaderande overskotkjede som gjenbrukar oppgåvehovudfelt. Etter at høgdepunktet har lagt seg, kjem køa tilbake til fast fotavtrykk.
- Konstanttids-timer: firenivåa 64-slot-bitmap-tidshjul opptek 4 KB i alt; neste utsetjing vert rekna ut i eitt slagg ved bitmaprotasjon og telling av avsluttande nullar, alle tomme slotar vert hoppa over; det finst òg eit sjølvstende `TimerSlot` som kan lastast inn på staden og avlastast. `with_tick_ns` kan endre skalamerket til 250 µs eller 500 µs, firenivåa 64-slot-layoutet og 4 KB-oppnemekket er uendra, den representerbare heilrundvarigheita minkar med skalamerket; under-skala-utsetjingar går gjennom den nøyaktige nanosekund-vegen, og når dei enno ikkje er komne vert lenkelista uendra, ved kryssnivå-kaskader vert heile den utsette lenkelista nyfordeild i partiar, FIFO vert handhaldt i same slot. Partiaavlasting gjer berre ei omrekning etter at det noverande minimumet er fjerna, for å unngå ein-til-ein-omskanning.
- Laue veggklokke- og oppvakningshooks: `now_ns` / `now_ms` les den monotone klokka i cachen hos kvar kjernekøytør per runde, medan `wall_clock_us` / `wall_clock_ms` bruka lauv kalibrering for å halde bort frå hya `clock_gettime`-systemkall; `register_wake_hook` gjer det mogleg for koblingspuler eller tilstandsautomatar å registrera lågkostnads-kallbakar etter at kjernar vekjarar vender, organiserte per generasjon.
- Vekta grupperørsling: hjelpe-rørselgrupper vert valde etter minst skalert virtuell køytid; kvoter-konvertering bruka forreknade faste-tal-inversar, éin multiplisering-pluss-éin høgretøying rekkjer for avlesing utan heiltalsdivisjon; kvar poll vert rekna ut etter veggeklokke-skilnaden, éin avlesing har den kooperative slisset som øvre grense, tid som kjerne-trådar vert forstyrte av operativsystemet blir ikkje rekna inn i den forstyrte gruppa; sanntidspolling inni poll vert òg berre rekna som éin slett, fordi tråden allereie eiga heile kjernen, og blokkerande oppgåver bør overletast til blokkeringspulen; kjerner som aldri har brukt hjelpegrupper hoppar heilt over gjenver-tilbakestilling.
- Innsamling av ledige minne: 1 Hz-innsamlingshoken drivast fram saman med loopa. Slot-tabellar, bufferpoolar eller drivarar kan bruke dette til å sende tilbake ledige fysiske minne utan å krevje ein eigen tidssett oppgåve. Hoken lagrast i ein tettleiksslot-tabell med generasjon; avregistrering og livilivsjekking er begge konstant tid. Tak-snapshot gjenbrukar same buffer, og ved stabil køyring blir det ikkje allokert meir. Dei leiande storleiksclassane i oppgåveslott-tabellen heng òg på dette talet, og erst berre når det reellt finst cachede blokkar at neste innsamlingstid blir rekna med i opphaldsobergrensa.
- Lat-oppstart blokkeringspool: fyrste blokkerande oppgåve opprettar den første arbeidstråden; etter ledig-tidsgrense går tråden av seg sjølv. Skjernar utan blokkeringsfunksjonalitet får ingen gjenståande trådar. Resultatet blir sendt tilbake via ein låsfrï einverdig kanal; ventande part poller utan lås, og både opphald og pool-stenging blir oversette til tydelege feil.
- Ordna avslutting: Eksekveraren stengjer først rotvekkinga, deretter kansellerer aktive oppgåver, ryddar tidsromet, samanleggjer arbeidstrådar, og sluttar først då drivaren. Seint kommande vekkingar treffer berre allereie stengte signal.
- `no_std` + `alloc` dobbelspor: standard `std`-trekk gir systemklokke, blokkeringstrådpool og standardbibliotek-feilkonvertering. Med standardtrekk slått av samlest schedulingkjerne, tidsrulle og billettinnboks heilt. Lokal tilstand bærst no av eitt samla slot-gränseflate. Nakedplattformar kan bruke `register_bare_tls_hook` til å registrere eit «noverande-skjernnummer + skjern-slot-punktør»-kaltilbake; utan registrering fell ein tilbake til kjern 0 sin innebygde statiske slot.

## Fyllag

- `src/lib.rs`: pakkeoversikt og eksport av opne grensesnitt.
- `src/task/`: oppgåvehoder, skia referansteljing, tilstandsautomat og råe oppgåvehandtak.
- `src/slab.rs`: kjernespesifikk storleiksklasjering av oppgåveslotar, 16 KiB-sida-slitting og side-nivå-innsamling.
- `src/tls.rs`: felles slot for kjerne-lokale tilstand, vert-tread-lokale og bar-maskin-slot-kallbakar.
- `src/cold_mutex.rs`: kalde-veg-mutueksjon: vert `Mutex` eller bar-maskin eitt-bita spinnlås.
- `src/portable.rs`: panikk-konvergens, avslutning ved referanse-teljingsoverstyrt og yield-tilbakefall.
- `src/waker.rs`: dobbelt-veg-oppvakningstabell, låna oppvaknar og kryss-kjerne-billett-inngangsboks.
- `src/queue/`: klar-ring, overflow-lenklist, kooperativt budsjett og kjernekontekst.
- `src/timer/`: tidshjul, sømn- og tidsutløp-primitivar, periodetimer og innsamlingshooks.
- `src/blocking.rs`: blokkerande trådpool som opprettest etter behov og slutt ved gjenver (berre `std`).
- `src/exec/`: køytør-løype, systemklokke og stengje-sekvens.
- `src/join.rs`: oppgåve-join-handtak og resultatutvidingar.
- `src/comb.rs`: nullopptaks-`join`, `try_join`, `select` og `Either`.
- `src/error.rs`: oppgåve-feilårsaker.
- `examples/exec_loop.rs`: full demonstrasjon: avleia oppgåver, yield, timer, blokkering og rydding ved stengje.

## Bruk og grenseflate

```rust
//! Drivar ein `Executor` på ein deterministisk mock-bakende: avleder oppgåver,
//! samarbeidsyield, ventar på sleep, interval og timeout, lastar av ein
//! blokkerande closure, monterer ein 1 Hz-innsamlingshok, og viser at
//! bakgrunnsoppgåver blir opphaldne.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Tel kor mange innsamlings-tak som er mottekne.
struct TickHook {
  /// Talet på mottekne tak.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Set ein flagg når future-en som held han blir forkasta.
struct DropProbe {
  /// Flagg delt med hovudtråden.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demo-verdi som blir samlad.
struct Summary {
  /// Utdata frå avleidd oppgåve, lese via `JoinResultExt`.
  joined: u32,
  /// Utdata frå oppgåve avleidd via fridomsgate.
  nested: u32,
  /// Utdata frå avlasta blokkerande closure.
  offloaded: u32,
  /// Talet på innsamlings-tak mottekne medan rot-future-en sovar.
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
    // Avleidd oppgåve yelder tre gongar før ho produserer ei verdi.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Fridomsgate peikar på konteksten denne tråden har gått inn i.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokkerande closure køyrast utanfor kjernen og rapporterer resultatet via loopa.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Eitt tak per periode, tildelt av same 4 KB tidsrulle.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Indre sleep overstig fristen, difor tidmar rasen først.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Opphalden oppgåve rapporterer opphald i staden for retneverdi.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Når simuleringsklokka går over ein intervall, blir 1 Hz-hoken utløyst.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Bakgrunnsoppgåve har stoppa her; forkasting av køyraren opphald han.
    // Probingen er fanget av future-en, difor vil oppgåver som ikkje er polla likevel forkaste ho.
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

Full demonstrasjon i `examples/exec_loop.rs`, køyrer på deterministisk test-backend.

## Grenseflate

### Eksekverar

`Executor<D, C = SystemClock>` er eit alias for `ExecutorWithClock<D, C>` under `std`, som binder saman ein kjernkontekst og ein drivar. Nakedplattformar har ingen systemklokke, difor må `Executor<D, C>` eksplisitt spele fram klocketyppen. Eitt generalisert strukturell bærer begge byggene samstundes; loop og stengingsrekkefølge skrivast berre éin gong.

- `new`, `with_driver_clock`, `with_clock`: konstruerer med systemklokke, drivarens eigen klokke eller vilkårlig klokke. `new` er berre tilgjengeleg under `std`.
- `driver`, `ctx`, `local_wake`, `enter`: henta drivar, kjernekontekst, syklusvekjhande, eller gå inn i konteksten.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: avleider oppgåver, sender blokkerande closure, set konfigurasjonen før poolen opprettest. Dei to siste finst berre under `std`.
- `set_poll_budget`, `poll_budget`: installerer eller les poll-budsjett. `PollBudget` skil samarbeidsoppgåve-budsjett og brukarside-aktiv-poll-budsjett. `from_mode` kartlegg `PollMode::BusyPoll` til eitt spinnvindauge på ikkje meir enn 50 µs; andre ventestrategiar held interrupt-budsjett.
- `register_reclaim`, `unregister_reclaim`: legg til/fjern 1 Hz-tilbakehallingshakke.
- `block_on`: drivar rot-future-en. Kvar runde ryddar fyrst tverskjerns billettar, driv tidsrulle og innsamlings-tak fram, og køyrar eitt samarbeidsbudsjett. Enkjerneschnellveg går direkte til neste runde medan lokal kø, uhandte billettar eller rot-vakning framleis har arbeid; berre når alle tre er tomme ventar ein. Utan timer og når drivaren `has_dirty_reclaim()` er falsk, vert `None` sendt for uendeleg blokkering; elles ventar ein med grense med den næraste fristen. Sjekk av tom lokal kø les berre lengdeantall og skannar ikkje klar-ringen. Rundar utan frist, utan innsamlingshok og utan skitne drivar hoppar over å lesa klokka; avlesinga stannar der ho var sist gangen ho vart drivd fram. Relativa fristar og periodiske tak som blir montera etterpå oppdaterer fyrst avlesinga via klokka, før dei vert tolka som absolutt tid. Re-entrant inn i ein eigen drivande future gir umiddelbar feil.
- Implementerer `Clock` og `LocalSpawn`; øydelagging stengjer i fast rekkjefølgje signal, kansellerer oppgåver, samanleggjer arbeidstrådar og frigjer drivaren.

`SystemClock` bruker `Instant` som opphavspunkt; avlesingar er monotone nanosekund, eksklusivt system-somnes tid. Tilgjengeleg berre under `std`. På nakedplattformar sender kallar si eigen `Clock` via `with_clock`.

### Kjernekontekst og oppgåver

`CoreContext` inneheld klare-kø, aktive oppgåvetabell, tidsrom, tverrkjernelappmottaksboks og blokkeringspool.

- `new`, `with_now_ns`: opprette frå null eller gitt avlesing.
- `enter`: gå inn i konteksten til vaktmannen blir øydd; `spawn` skaper oppgåver.
- `drive_budget`, `drive_until_idle`, `drain_remote`: eksekver ein samvisningsrune, køyre til inaktivt, eller berre handtere fjernte lappar.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: driv og spør tidslinja. `next_deadline_ns` les ein cache som blir fornya kvar gong ein frist blir montera, avretta eller framdrivd; sjølve spørsmålet låner ikkje tidsrulla.
- `next_slab_reclaim_ns`: neste 1 Hz-tak for innsamling av leiande oppgåveslote. Returnerer berre når det finst cachede blokkar.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` finst berre under `std`.

Klar-kø vert driven av `CoreContext::drive_budget` og `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` og `clear` er layoutdetaljer innan i crate-en. `drive_budget` gjev att `DriveStat { polled, has_more }`. `COOP_BUDGET` er eit opne kooperativt budsjett; ringkapasitet, øvre grense for samanhengjande LIFO-henting og fast form er alle layoutkonstantar innan i crate-en, ikkje namngitte frå utanfor.

`spawn_local` og `try_spawn_local` avleider oppgåver til den noverande aktive konteksten. `yield_now` yeld ein gong og overlater omrangering til FIFO-sida. `RawTask` gir oppgåvenivå-scheduling, opphald, vakning og tilkobling. `TaskSched` er schedulerkontrakten oppgåva bærer. `TaskHdr` er ein fast 56-byte oppgåvehode. `current_owner_id` returnerer eigar-id-en til den noverande tråden.

Møteoppgåver som ventar på `JoinHandle<T>` blir via fullføringsvarsel sett i FIFO-sida i staden for forrige vakningsslot: oppgåver på same nivå som nettopp er ferdige vil vanlegvis slutte i same runde; å køyre møtesida først vil berre få han til å blokke igjen. `JoinHandle<T>` implementerer `Future<Output = ExecResult<T>>`; under `std` er dette aliaset `io::Result<T>`, under naked er det allokering-uavhengig `hio_trait::IoResult<T>`. Tilbyr `is_finished`, `cancel`, `detach` og `abort`. `JoinResultExt` tilber oppgåver på resultatet: `exec_error`, `is_cancelled`, `is_panicked` og `unwrap_or_cancel`, slik at opphald og panikk kan handsameras skilt.

### Tidssett

`TimerWheel` er eit firenivåa bitmap-tidshjul; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` og `next_deadline_ns` dekkjer montering, avmontering, framming og query; `SLOT_CNT` og `WHEEL_SPAN` er layoutkonstantar innan i crate-en, `NS_PER_TICK` er det opne standard skalamerket, `NS_PER_TICK_NZ` er `NonZeroU64`-forma som skalamerke-konstruktøren brukar; `tick_ns` og `span_ns` rapporterar skalamerket ved køyring og den lengste representerbare varigheita. `WHEEL_SPAN` tel alltid i skalamerk (2²⁴ slag), dermed `span_ns = WHEEL_SPAN × tick_ns`: standard 1 ms gjev om lag 4,7 timar, 250 µs om lag 70 minutt, 125 µs om lag 35 minutt.

`sleep` og `sleep_until` returnerer `Sleep` med innlagt `TimerNode`, utan å allokere minne. Nodan blir initialisert på staden ved første polling, difor skriv ein `Timeout` med ferdig indre future som aldri blir polla berre frist-beskrivninga, utan å bygge nodan. `node` returnerer `None` før første polling. `timeout` og `timeout_at` returnerer `Timeout<F>`; timeout rapporterer `Elapsed`. `interval` returnerer `Interval`. `tick` driv fram per periode og hoppar over opphoppte tak. `Deadline` godtek `Instant` (berre `std`) eller nanosekundavlesing.

`register_reclaim`, `try_register_reclaim` og `unregister_reclaim` handterer 1 Hz-innsamlingshooks for den gjeldande konteksten, med perioden `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` rapporterer talet på utløyste nodar og køyrde hooks ved éin framming. Registreringa landar i den konteksten som er aktiv ved kallet, eller i den konteksten som er nemnd av `Executor`/`CoreContext`; den attende givne `ReclaimId`-en handterer eigarkonteksten og generasjonsmerka slotnøkkelen, og er `!Send`: avregistrering sjekkar berre eigaren, uavhengig av kva kontekst som er aktiv, og gjev att `false` etter at eigaren er fjerna.

`WeakReclaim<T>` nedgraderer `Rc<T>` til svak referanse før registrering; innsamlingsrytmen forlengjer ikkje levetida til eigaren: kvar rytmeber serber berre éin oppgradering, og når eigaren er fralagt blir operasjonen tomlauk; både `is_alive` og `has_reclaim` returnerer `false`, og ledig-løype stoppa uendeleg på dette. `new` omsluttar eigaren, `is_alive` sjekkar levnad direkte.

### Blokkeringspool

Blokkeringspoolen ligg heilt under `std`-trekket. `BlockingPool` opprettar den første arbeidstråden først ved fyrste `spawn`. Trådar som har vore inaktive lengre enn `idle_timeout` går av seg sjølv.

- `new(cfg)`, `with_wake(cfg, wake)`: oppretter polet i samsvar med konfigureringa, sistnemnde med vedlagd oppvakningskjelde for løypa.
- `spawn`: innsende lukk og gje `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observere teljingar eller stenge poolen.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: standard tak `DEFAULT_MAX_THREAD`, standard inaktivtid `DEFAULT_IDLE_TIMEOUT`. `worker_init` er ein hok som kvar arbeids-tråd køyrar éin gong før den fyrste oppgåven. Standard er ingen operasjon. Plattformen kan bruke dette til å setje effisiens-kjernbinding eller bakgrunn QoS.
- `BlockingHandle` implementerer `Future<Output = io::Result<R>>` og gjev `is_finished`, `cancel` og `abort`; å kaste handlet kansellerer oppgåva.
- `spawn_blocking` og `try_spawn_blocking`: innsende lukk til den noverande konteksten.

### Tverrkjernevekking og feil

`WakeDrainQueue` er billettmottaket på eigartrådsida; `set_remote_wake` installerer oppvakningskjelda for løypa; `WakeReturn` er produsenthandteringa som gjevast til den fjerne tråden.

Kryss-kjerne-billettar landar direkte på innboksvisaren for oppgåveoppteckninga, utan å gå gjennom noka registertabell og utan låsing; innboksen vert gjenbrukt per generasjon, billettar med feil generasjon vert sende att i urørt stand til senderen, slik at seint komne oppvaknarar ikkje skriv i ny kontekst; ved at konteksten vert øyrgjort, går innboksen attende til intraprosess-gjenbrukspoolen, i staden for å bli avregistrert.

`ExecError` skil mellom oppgåveopphald, oppgåvepanikk, manglande køyrar og stengd køyrar. Under `std` konverterast til `std::io::Error`, under naked til `hio_trait::IoError`, med den konkrete årsaka koda i råsystemkods-feltet. `JoinResultExt` kan difor framleis skilje opphald frå panikk. `TaskWakeRef` held på ein 8-byte null-atomar handle, og `TaskHdr` held på 56 byte. Begge blir festa med kjerneverdi `assert_size!`.

## Prestasjonstesting i detalj

${ ./bench/detail.md }
