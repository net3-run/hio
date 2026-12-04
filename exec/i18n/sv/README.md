# hio_exec

hio:s enkärnsschemaläggarkärna. En OS-tråd exkluderar en exekveringskärna; uppgifter, redo-kö, tidsradial och blockerande pool tillhör alla tråden. Schemaläggningens hetaste väg låser inte och utför inga atomära instruktioner.

Den erbjuder tre saker till överliggande skikt: skapa och vakna uppgifter, vakna uppgifter enligt tidsgräns, samt delegera blockerande anrop till tråder utanför kärnan. Slutevender levereras av anroparens drivrutin, så samma kärna kan köra både på drivrutiner för verkliga plattformar och på en ren minnesbaserad deterministisk testbackend.

## Prestandaevaluering

${ ./bench.md }

## Huvudegenskaper

- Vinklad referensräkning: 56-bytes upgiftshuvud använder vanlig räkning hos ägartråden; endast klonade vaknare som sträcker sig mellan kärnor använder fjärrräkning. Lokal uppväckning, klonning och frigörning är alla vanliga läs-/skrivoperationer.
- Paginerade upgiftsslots: fem storleksslänter från 128 till 2048 byte, 16-bytejusterade, skåpade från 16 KiB-sidor. Varje kärna cachelagrar lediga block; derivations- och slutförandens hetaste väg utför inga atomära instruktioner, och adressen är oföränderlig under upgiftens livstid. När alla block på en hel sida returnerats lämnas sidan direkt till den globala tilldelaren; storleksslänter som inte använts under en konsekvent 1 Hz-takt flyttar cachade block tillbaka till sidan, så att lediga kärnor inte håller minne under lång tid. Futures med justeringskrav över 16 byte återskrivs till oberoende heap-tilldelning.
- Atomfri rotväckning: `block_on`-rotfutures väckare lagrar referensräknare och väckningsbit i ägartrådens vanliga fält; lokal väckning, kloning och frigörning utför inga atomära instruktioner. Endast väckare klonade till andra trädgar utvecklas till starka referenser och noterar cykeln via atomära fält. Tvärkärnsväckning utfärs via ett låsfritt krokhål, utan lås per väckning; vid stängning väntas först på pågående tvärkärnssignaler att avlutas, därefter omvandlas återstående lokala referenser till starka referensräkningsantal, och sena väckare återvinns av den sista tråden som frigör dem.
- Enkel inträdescykel: exekveraren utför endast ett kontextinträde per omgång; väckningsbiljetter, tidsfördjupning och upgiftsdrivning återanvänder samma inträdesstånd. Omgångar utan timer lazy-samplar återvinningsklockan med 64-omgångsintervall, och lediga eller rent lokala cykler ringer inte klockan per omgång längre.
- Fjärrväckningsstyrd adaptiv spin: endast när biljetter faktiskt flödat tvärs över kärnor, eller rotfuture observerat en fjärrväckning, återställs vistelbudgeten till `SHORT_SPIN_CNT`; varje spin som inte fångar arbete halveras. En ren enkärnss I/O-cykel spinner därför noll gånger före kärnväntan, och vid fjärrproducentens utbrändningar fångas den nästföljande väckningen i efterhand.
- Uppgifter bär inga referenser: uppgifter deriverade via kärnkontexten registrerar endast kontextnummer, inkassnål och generation; skapande och frigörning krävar var och en en referensräkning mindre. Tvärkärnsbiljetter placeras direkt i det inkassot, utan att den globala registret skannas. Inkassot återanvänds per generation; utgångna biljetter returneras till avsändaren, så sena väckare inte skriver till en ny kontext.
- Allokationsfri redo-kö: en fast ring på 2 KB som bor i L1-cache, plus ett senast-vaknat-fält och en intrusiv overflow-länkad lista som återanvänder upgiftshuvudens fält. När toppen dragit sig tillbaka återgår kön till sin fasta storlek.
- Konstant tids timer: fyranivåers 64-slot bitmörningstidsradial upptar totalt 4 KB; nästa förfallstid beräknas i ett steg via bitmörningsrotation och antalet trailing zeros, tomma slots skippas alla. `with_tick_ns` kan ändra tick till 250 µs eller 500 µs; fyranivåers 64-slotlayout och 4 KB-usage är oförändrade medan radialens representerbara tidsrymd förkortas proportionellt med tick. Sub-tick förfallstider går via en exakt nanosekundsnälg; om ej förfallen, länklistan påverkas inte. Vid kaskadnivå omfördelas hela förfallna länklistan i parti, och FIFO bevaras inom samma slot. Partiell avbokning kräver endast en omräkning efter att det aktuella minsta värdet tagits bort, vilket undviker individuell omskning.
- Viktgrupperad schemaläggning: sekundära schemaläggningsgrupper väljs efter minsta skalade virtuell körtid; andel-omvandling använder förberäknade fastpunktsreciproker – en multiplicering-addition och en högerforsättning räcker för avgörande, utan heltalsdivision. Avgörning samplar monotona klockan en gång per 8 uppgifter och bokförs per uppgift med partiets medelvärde, vilket bevarar andelsfeedback samtidigt som klockanrop minskas. Kärnor som aldrig använt sekundärråden skippar helt ledigstörning.
- Ledigt minnes återvinning: 1 Hz-återvinningskroken drivs med cykeln; slot-tabeller, buffertpoolar eller drivrutiner kan via denna återlämna ledigt fysiskt minne, utan en dedikerad tidstyrd uppgift. Kroken lagras i en tät slot-tabell med generation; avregistrering och liveness-check är båda konstant tid, taktslagets snapshot återanvänder samma buffert, och vid stabil körning görs ingen tilldelning. Uppgiftsslot-tabellens lediga storleksklasser är också hängda på detta taktslag, och nästa återvinningstid tas endast med i vistelgränsen om det faktiskt finns cachade block.
- Lat blockerande pool: första blockerande upgiften skapar en arbetstråd; efter inaktivitetsgränsning lämnar tråden av sig själv, och kärnor som aldrig använt blockerande kapacitet lämnar inga kvarvarande trädgar. Resultatet returneras via ett låsfritt envärdekanal; väntande pollar låser inte, och avbokning samt poolstängning omvandlas till explicita fel.
- Ordnad stängning: exekveraren stänger först rotvaknandet, avbryter sedan aktiva uppgifter, rensar timmerhjul, ansluter arbetstrådarna och slutligen frigör drivrutinen. Sena vaknanden träffar bara ett stängt signal.
- `no_std` + `alloc` dubbelspår: standard-`std`-featuret tillhandahåller systemklocka, blockerande trådpool och standardbiblioteks felomvandling. Med standardfeatures stängda, schemaläggarkärna, tidsradial och biljett-inkasso kompileras fult. Lokal state bär istället av ett enhetligt slotgränssnitt; bare-metal-plattformar kan registrera "aktuell kärnnummer + per-kärna slotpekare"-callback med `register_bare_tls_hook`, och återskrivs till kärna 0:s inbyggda statiska slot om inte registrerat.

## Filstruktur

| Fil                     | Innehåll                                                                                                  |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pakknivåöversikt och export av publika gränssnitt.                                                        |
| `src/task/`             | Taskhuvud, biasad referensräkning, statmaskin och rå taskhanter.       |
| `src/slab.rs`           | Per-kärna storleksslänt upgiftsslot-cache, 16 KiB sidskåpning och sid-nivå återvinning.  |
| `src/tls.rs`            | Per-kärna state enhetliga slots, värd-trädslokal och bare-metal slot-callback.   |
| `src/cold_mutex.rs`     | Kalla-vägs mutex: värd `Mutex` eller bare-metal enbytes spinlock.      |
| `src/portable.rs`       | Panik-konvergens, referensräkningsöverskott terminering och yield fallback.             |
| `src/waker.rs`          | Tvåvägss vaktabell, utlånat vaknare och mellan-kärns biljettinbox.                                        |
| `src/queue/`            | Redoring, overflowlänklista, kooperativ budget och kärnkontext.             |
| `src/timer/`            | Tidshjul, sömn- och timeout-primitiver, periodisk schemaläggning och återvinningshooks.       |
| `src/blocking.rs`       | On-demand skapad, inaktivt avlägsnad blockerande trådpool (endast `std`).       |
| `src/exec/`             | Exekveringsloop, systemklocka och stängningsordning.                   |
| `src/join.rs`           | Anslutningshandtag för uppgifter och resultatutökning.                                                    |
| `src/comb.rs`           | Noll-tilldelade `join`, `try_join`, `select` och `Either`. |
| `src/error.rs`          | Anledningar till upgiftsmisslyckanden.                                                                    |
| `examples/exec_loop.rs` | Komplett demonstration: avledda uppgifter, utlämning, inplanering, blockering och rensning vid stängning. |

## Användning och gränssnitt

```rust
//! Driva en `Executor` på ett deterministiskt mock-bakände: derivat av uppgifter,
//! kooperativ yield, vänta på sleep, interval och timeout, lasta av en
//! blockerande closure, montera en 1 Hz återvinningskrok, och demonstrera
//! att bakgrunds-uppgifter avbokas när exekveraren destrueras.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Räkna antalet mottagna återvinnings-
struct TickHook {
  /// takt-slagen.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sätter ett flagga när dess future skräppas.
struct DropProbe {
  /// Flagga delad med huvudtråden.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonstrerat samlat värde.
struct Summary {
  /// Deriverad upgifts utdata, läst via `JoinResultExt`.
  joined: u32,
  /// Friskontext-deriverad upgifts utdata.
  nested: u32,
  /// Avlastat blockerande closure-utdata.
  offloaded: u32,
  /// Antal mottagna återvinnings-takt-slagen under rotfutures sömn.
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
    // Deriverad upgift yieldar tre gånger innan den producerar värdet.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Friskontext pekar på den tråd som inträde.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blockerande closure körs utanför kärnan och rapporterar resultatet via cykeln.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // En takt-slag per period, tillhandahållen av samma 4 KB tidsradial.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Inre sleep överstiger förfallstiden, så race:an timeout:ar först.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Avbokad upgift rapporterar avbokning istället för returnerade värde.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // När simulerad klocka korsar ett intervall, 1 Hz-
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // kroken utlöses.
    // Bakgrunds-uppgiften parkeras här; att skräppa exekveraren avbokar den.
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

Se `examples/exec_loop.rs` för en komplett demonstration, körd på den deterministiska testbackenden.

## Gränssnitt

### Exekverare

`Executor<D, C = SystemClock>` är ett alias för `ExecutorWithClock<D, C>` under `std` som binder en kärnkontext och en drivrutin tillsammans; bare-metal har ingen systemklocka, så `Executor<D, C>` måste explicit ange klocktypen. En enda generisk strukturbärare bärdar båda byggerna, och cykel- och stängningsordning skrivs endast en gång.

- `new`, `with_driver_clock`, `with_clock`: konstruerar med systemklocka, drivrutinens egen klocka respektivt godtycklig klocka; `new` är endast tillgänglig under `std`.
- `driver`, `ctx`, `local_wake`, `enter`: hämtar drivrutin, kärnkontext, loopvakningshandtag, eller går in i kontexten.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: derivat av uppgifter, skicka blockerande closure, ställa in poolkonfiguration innan pool skapas; de två sistnämnda finns endast under `std`.
- `set_poll_budget`, `poll_budget`: installerar eller läser poll-budget; `PollBudget` delas i kooperativ upgifts-budget och användargränssnitt busy-poll-budget, `from_mode` mappar `PollMode::BusyPoll` till en spinfönster på högst 50 µs, övriga väntstrategier behåller avbrottsbudget.
- `register_reclaim`, `unregister_reclaim`: lägger till eller tar bort 1 Hz-insamlingsgahar.
- `block_on`: drivar rotfuture. Varje omgång rensar först tvärkärnsbiljetter, fördjupar tidsradialen och återvinnings-takt-slagn, utför en kooperativ budget; enkärns snabb väg går direkt till nästa omgång om lokal kö, oanvända biljetter eller rotväckning fortfarande har arbete, och väntar endast när alla tre är tomma. Utan timer och drivrutin `has_dirty_reclaim()` falskt, skickas `None` oändlig blockering, annars begränsad väntan efter närmaste förfallstid. Lokal tom kö-täckning läser bara längd-räknare, utan att skanna redoring. Om tidsradialen har ingen förfallstid, ingen återvinningskrok och drivrutinen inte dirty, skippas klockläsning – läget stannar vid senaste fördjupning; senare monterade relativa förfallstider och periodiska takt-slagn uppdaterar först denna läse via klockan, sedan tolkas till absolut tid. Ointräde i egen drivrutins future ger direkt fel.
- Implementerar `Clock` och `LocalSpawn`; destruction stänger signal, avbryter uppgifter, ansluter arbetstrådar och frigör drivrutinen i fast ordning.

`SystemClock` använder `Instant` som ursprung, läser monotona nanosekunder, exkluderar system-sömn, tillhandahålles endast under `std`. Bare-metal använder anroparens egen `Clock` via `with_clock`.

### Kärnkontext och uppgifter

`CoreContext` bär redo-kön, aktivtabellen för uppgifter, timmerhjulet, mellan-kärns biljettinboxen och den blockerande poolen.

- `new`, `with_now_ns`: skapar från noll eller ett givet läsvärde.
- `enter`: går in i kontexten tills vaktobjektets destruction; `spawn` avleder uppgifter.
- `drive_budget`, `drive_until_idle`, `drain_remote`: utför en kooperativ budget, kör tills inaktivitet, eller behandlar enbart fjärrbiljetter.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: fördjupa och fråga tidslinjen; `next_deadline_ns` läser en cache som uppdateras vid varje montering, avbokning och fördjupning; själva frågan låner inte tidsradialen.
- `next_slab_reclaim_ns`: nästa 1 Hz takt-slag för upgiftsslot lediga återvinning, returneras endast om det finns cachade block.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` finns endast under `std`.

`ReadyQueue` är en nolltilldelad redokö, åtkomstlig via `CoreContext::ready`, internt komponerad med `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` och längdfråga; `drive_budget` returnerar `DriveStat { polled, has_more }`. Fast form beskrivs av konstanterna `L1_RING_CAP`, `LIFO_STREAK_MAX` och `COOP_BUDGET`.

`spawn_local` och `try_spawn_local` deriverar uppgifter till nuvarande inträdeskontext, `yield_now` yieldar en gång och överlåter omskänning till FIFO-änden. `RawTask` tillhandahåller upgiftnivå schemaläggning, avbokning, väckning och anslutning; `TaskSched` är upgiftens schemaläggarekontrakt, `TaskHdr` är ett fast 56-bytes upgiftshuvud, `current_owner_id` returnerar nuvarande trådars ägar-id.

Vänta på `JoinHandle<T>`s mötningsupgift placeras på FIFO-änden snarare än närmaste väckningslot: nyss slutförda peer-uppgifter tenderar att avslutas i samma omgång, och att köra mötningsparten först skulle bara blockera den igen. `JoinHandle<T>` implementerar `Future<Output = ExecResult<T>>`, under `std` är detta aliaset `io::Result<T>`, bare-metal är det tilldelningsoberoende `hio_trait::IoResult<T>`; tillhandahåller `is_finished`, `cancel`, `detach` och `abort`. `JoinResultExt` tillhandahåller `exec_error`, `is_cancelled`, `is_panicked` och `unwrap_or_cancel` på resultatet, så att avbokning och panik kan hanteras differentierat.

### Inplanering

`TimerWheel` är en fyranivåers bitmörningstidsradial; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` täcker montering, avbokning, fördjupning och fråga; `SLOT_CNT`, `WHEEL_SPAN` och `NS_PER_TICK` beskriver dess fasta slots och standard-tick, medan `tick_ns` och `span_ns` rapporterar körningstidens tick och representerbar längsta tidsrymd. `WHEEL_SPAN` räknar alltid i tick (2²⁴ takt), så `span_ns = WHEEL_SPAN × tick_ns`: standard 1 ms ≈ 4,7 timmar, 250 µs ≈ 70 minuter, 125 µs ≈ 35 minuter.

`sleep` och `sleep_until` returnerar en inbäddad `TimerNode`-bärande `Sleep`, utan minnestilldelning; noden initieras in-situ vid första pollet, så inre future som redan är redo, en aldrig polgad `Timeout` skriver endast förfallstidbeskrivning, konstruerar ingen nod, och `node` returnerar `None` före sin första pol. `timeout` och `timeout_at` returnerar `Timeout<F>`, timeout rapporterar `Elapsed`; `interval` returnerar `Interval`, `tick` fördjupas per period och hoppar över ackumulerade takt-slagn. `Deadline` accepterar `Instant` (endast `std`) eller nanosekundläsning.

`register_reclaim`, `try_register_reclaim` och `unregister_reclaim` hanterar återvinningshooks på 1 Hz som tas in i kontexten; perioden är `RECLAIM_INTERVAL_NS`, och registrering returnerar ett `ReclaimId` med generation; `TimerStat { fired, reclaimed }` rapporterar antalet noder som aktiverades och hooks som utfördes under en framskjutning.

`WeakReclaim<T>` nedgraderar `Rc<T>` till en svag referens och registrerar sedan; återvinningsbeaten förlänger inte ägarens livslängd: varje beat försöker uppgradera referensen en enda gång, och om ägaren redan har släppts blir det en no-op – `is_alive` och `has_reclaim` returnerar båda `false`, och vilolöppen pausar obegränsat utifrån detta. `new` kapslar in ägaren, och `is_alive` kontrollerar direkt livslängd.

### Blockerande trådpool

Blockerande poolen ligger helt under `std`-feature. `BlockingPool` skapar första arbetstråden först vid `spawn`; trädgar som varit inaktiva längre än `idle_timeout` lämnar av sig själva.

- `new(cfg)`, `with_wake(cfg, wake)`: skapar poolen enligt konfigurationen; sistnämnda har dessutom en uppväckningskälla för loopen.
- `spawn`: skickar in en closure och returnerar ett `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observera räknare eller stäng poolen.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: standardtak `DEFAULT_MAX_THREAD`, standard-inaktivitet `DEFAULT_IDLE_TIMEOUT`; `worker_init` är en krok som varje arbetstråd körs en gång innan första upgiften, standard no-op, plattformen kan använda den för att ställa in energihuvud kärnbindning eller bakgrund QoS.
- `BlockingHandle` implementerar `Future<Output = io::Result<R>>` och erbjuder `is_finished`, `cancel` samt `abort`; att förkasta handtaget avbryter uppgiften.
- `spawn_blocking` och `try_spawn_blocking`: skickar in closures till den aktuella aktiva kontexten.

### Mellan-kärns vaknande och fel

`WakeDrainQueue` är biljettinbådet på ägartrådens sida, och `set_remote_wake` installerar loopens uppväckningskälla; `WakeReturn` är producerhandtaget som överlämnas till fjärrtråden.

Varje kärnkontexts inbox registreras i en shaptrad registry med ägartråd och kontext-id. Produktenthandtaget hämtas per id först när biljetten återflödat. Innboxen avregistreras först vid stängning; sena biljetter frigörs av sändaren på plats.

`ExecError` skiljer mellan upgifts-avbokning, upgiftspunik, saknad exekverare och stängd exekverare; under `std` omvandlas till `std::io::Error`, bare-metal till `hio_trait::IoError`, och den specifika orsaken kodas i raw systemfelkodfältet, så `JoinResultExt` fortfarande kan skilja avbokning från panik. `TaskWakeRef` hålls som 8-byte atomfritt handle, `TaskHdr` hålls som 56 byte, båda nålas av compile-tid `assert_size!`.

## Detaljerad prestandaevaluering

${ ./bench/detail.md }
