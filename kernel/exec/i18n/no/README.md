# hio_exec

Kjernen i hio sin enkelkjern-skedulering. En operativsystemtråd eier eksklusivt én utførelskjerne; oppgaver, klar-køer, tidshjul og blokkeringspulje tilhører alle denne tråden. Skeduleringsvarmebanen bruker ingen lås og utfører ingen atomare instruksjoner.

Den tilbyr tre ting til det øvre laget: å opprette og vekke oppgaver, vekke oppgaver ved frist, og overlevere blockerende kall til tråder utenfor kjernen. Fullføringshendelser sendes inn av kallerens driver, slik at samme kjerner kan kjøre både på en ekte plattformdriver og på en deterministisk i-minne testbackend.

## Prestandavurdering

${ ./bench.md }

## Kjerneegenskaper

- Biasert referanseopptelling: 56-byte oppgavehode bruker vanlig telling i eiertråden; kun klonede vekkere over kjernebårn bruker fjern telling. Lokal vekking, kloning og frigjøring er vanlige lesekall/skrivekall.
- Paginerte oppgavespalter: Fem størrelsesklasser fra 128 til 2048 byte, 16-byte justert, kuttes fra 16 KiB-sider. Hver kjerne mellomlagrer frie blokker. Varmebanen for utledning og fullføring utfører ingen atomare instruksjoner, og adressene er stabile under oppgavens levetid. Når alle blokkene på en hel side returneres, leveres siden direkte til den globale allokatoren. Størrelsesklasser som ikke brukes i en sammenhengende 1 Hz-takt skriver også mellomlagrede blokker tilbake til siden, slik at inaktive kjerner ikke holder minne i lang tid. Futures med justeringskrav over 16 byte faller tilbake til uavhengig haugallokering.
- Nul atomar rot-vekking: Vekkeren for `block_on`-rot-future lagrer referanseteller og vekkebit i eiertrådens ordinære felter. Lokal vekking, kloning og frigjøring utfører ingen atomare instruksjoner. Kun vekkere som klones til andre tråder oppgraderes til sterke referanser og varsler løkken via et atomart felt. Tverr-kjerne-vekking sendes via et låsfritt hakeslot, og lås legges ikke lenger til per vekking. Ved oppryddingssignal avventes først igangværende tverr-kjernet signaler å fullføres, deretter omregnes gjenværende lokale referanser til sterke referansetellere, og forsinkede vekkere hentes av den siste tråden som frigjør dem.
- Én-gangs-inngått løkke: Utføreren går inn i konteksten kun én gang per runde. Vekketilskudd, tidspassering og oppgavestyring gjenbruker samme innførte tilstand. I runder uten tidsur gjenvinner kloka trøgt prøvetatt med en 64-runders takt; tomgang eller ren lokal løkke kaller ikke lenger kloka hver runde.
- Fjern-vekking-drevet adaptiv spinning: Spinnsbudgett resettes kun til `SHORT_SPIN_CNT` når et tilskudd faktisk strømmer tilbake tverr kjerne, eller når rot-future observerer en fjern-vekking. Hver spinning som ikke møter arbeid halverer det gjenværende budgettet. En ren enkelkjern I/O-løkke spinner dermed null ganger før kjernet vent, men fanger like etterfølgende vekking når en fjernprodusent sender en burst.
- Oppgaver holder ingen referanser: Oppgaver utledet via kjernekontekst noterer kun kontekstnummer, innbokspekere og generasjon. Opprettelse og frigjøring sparer henholdsvis én referanseteller. Tverr-kjernetilskudd plasseres direkte i innboksen, og den globale registreringen skannes ikke lenger. Innboks gjenbrukes per generasjon; utgåtte tilskudd returneres til avsenderen, slik at forsinkede vekkere aldri skrives inn i en ny kontekst.
- Null-allokerings klar-kø: 2 KB fast ring bor i L1-cache, i tillegg en nylig vekket slot og en invasiv overflyt-lenke som gjenbruker oppgavehodetfelt. Når flommen recederer, returnerer køen til fast fotavtrykk.
- Konstant tid: fire nivåers 64-slott bitmap tidsrull okkuperer samlet 4 KB, neste forfallstid beregnes i ett steg ved bitmaprotasjon og telning av avsluttende nuller, tomme slott hoppes alle over; i tillegg tilbys uavhengig `TimerSlot` som kan om lastes og kanselleres på plass. `with_tick_ns` kan endre skala til 250 µs eller 500 µs, fire nivåers 64-slott-oppsett og 4 KB-forbruk uendret, representabel varighet per hel rull forkortes ved kortere skala; forfallstider under skala går gjennom nøyaktig nanosekund-snarvei, ikke forfalte beholdes lenkelisten uforandret, ved tverrnivå-kaskade omfordeltes hele forfallslenken i ett stykke, samme slott opprettholder FIFO. Batch-kansellering gjøres kun én gang etter at gjeldende minimumsverdi er fjernet, for å unngå gjentatt gennomsøkning per element.
- Seig veggklokke og vekkehakk: `now_ns` / `now_ms` leser den monotone klokka cached i hver eksøktur, `wall_clock_us` / `wall_clock_ms` bruker seig kalibrering for å unngå høyfrekvente `clock_gettime`-systemkall; `register_wake_hook` lar tilkoblingspøl eller tilstandsmaskin registrere lavoverhead-tilbakemeldinger etter at kjernet-vekking er returnert, organisert etter generasjon.
- Vektet gruppedisponering: hjelpe-disponeringsgrupper velges etter minste skalert virtuell kjøretid, andelkonvertering bruker forutregnede fastpunktsrekkersiproker, én ganke-addisjon og én høyreskifting er nok for fakturering, ingen heltallsdivisjon lenger; hver polling fakturerer etter veggklokkeforskjell, enkeltfaktura er øvre-bundet av kooperative tidsseksjoner, tid som kjernetraden forstyrrer av operativsystemet regnes ikke inn i forstyrret gruppe; ekte blokkering i poll registrerer også bare én tidsseksjon, fordi den allerede har eksklusiv tilgang til hele kjernen, blokkerende oppgaver skal henvise til blokkeringspøl; kjerner som aldri har brukt hjelpegrupper hopper helt over tomgangstilbakestilling.
- Gjenvinning av ledig minne: 1 Hz gjenvinningshook fremmes med løkken; slot-tabeller, bufferpuljer eller drivere kan bruke den til å returnere ledig fysisk minne uten en dedikert tidstyttet oppgave. Hooks lagres i en tettle, generasjonstegnet slot-tabell; avregistrering og livssjekk er begge konstant tid, og taktsnapshot gjenbruker samme buffer, slik at ingen allokering skjer ved stabil drift. Task-slottabellens ledige størrelsesklasser henger også på denne takten, og neste gjenvinningstid inkluderes kun i spinngrensen når det faktisk er mellomlagrede blokker.
- Seint-oppstart blokkeringspulje: Første blokkerende oppgave er det som oppretter arbeidertråden; etter tomgangstidutløp slutter tråden selv av. Kjerner som aldri bruker blokkeringsfasiliteten lar ingen resterende tråder. Resultater returneres via en låsløs enkelt-verdi-kanal; venteren spoler uten å oppnå lås, og både avbokning og puljeslutt omregnes til eksplicitte feil.
- Ordenlig nedstengning: Eksekveringen lukker først rotvekkingen, deretter kansellerer aktive oppgaver, tømmer timerhjulet, synkroniserer arbeidstrådene, og til slutt frigjør driveren. Senkommende vekkinger treffer kun lukkede signaler.
- `no_std` + `alloc` dobbeltspor: Standard `std`-funksjon gir systemklokke, blokkerende trådpulje og standardbiblioteks feilkonvertering. Med standardfunksjoner deaktivert kompiles skeduleringskjernen, tidshjul og tilskudds-innboks fullstendig; lokal tilstand bæres i stedet av et unified slot-grensesnitt. Baremetal-plattformer kan registrere en «gjeldende kjerne-nummer + per-kjerne slot-pekere»-callback via `register_bare_tls_hook`; ved ikke å være registrert faller det tilbake til kjerne 0 sin innebygde statiske slot.

## Filstuktur

- `src/lib.rs`: pakkenivå-oversikt og eksport av offentlig grensesnitt.
- `src/task/`: oppgavehode, biasert referanseantall, tilstandsmaskin og rå oppgavehåndtak.
- `src/slab.rs`: per-kjerne størrelsesklasse-oppgaveslot-cache, 16 KiB sidesnittsdeling og side-nivå gjenvinning.
- `src/tls.rs`: kjerne-lokal tilstand med felles slot, vertstrådelokale og bare-metal slot-tilbakemelding.
- `src/cold_mutex.rs`: kald bane-ekskludering: vert `Mutex` eller bare-metal enkeltbyte-spinnlåse.
- `src/portable.rs`: panikk-konvergens, referanseantall-overflow-terminasjon og yield-tilbakefall.
- `src/waker.rs`: dobbeltbane vekketabell, lånt vekker og tverrgjennem-kjerner billett mottaksboks.
- `src/queue/`: klar-ringe, overflow-lenkeliste, kooperativt budsjett og kjerne-tilstand.
- `src/timer/`: tidsrull, søvn og tidsutløp-primitiver, periodisk tidtaking og gjenvinning hooks.
- `src/blocking.rs`: blokkerende trådpøl som opprettes ved behov og avslutter ved tomgang (kun `std`).
- `src/exec/`: eksekutor-løkke, systemklokke og stengingsrekkefølge.
- `src/join.rs`: oppgave-tilknytningshåndtak og resultatutvidelse.
- `src/comb.rs`: null-allokerende `join`, `try_join`, `select` og `Either`.
- `src/error.rs`: årsaker til oppgavesvikt.
- `examples/exec_loop.rs`: full demonstrasjon: avledede oppgaver, yield, tidtaking, blokkering og rydding ved laging.

## Bruk og grensesnitt

```rust
//! Drev en `Executor` på en deterministisk mock-bakende: utled oppgaver,
//! samarbeidende yield, vent på sleep, interval og timeout, last av en
//! blokkerende closure, monter en 1 Hz gjenvinningshook, og demonstrer at
//! bakgrunnsoppgaver avbokses når utføreren forkastes.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Tel antallet mottatte gjenvinningstaktsignaler.
struct TickHook {
  /// Antall mottatte taktsignaler.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Setter en flagg når future som eier den forkastes.
struct DropProbe {
  /// Flag delt med hovedtråden.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Verdi samlet for demonstrasjon.
struct Summary {
  /// Utdata fra en utledet oppgave, lest via `JoinResultExt`.
  joined: u32,
  /// Utdata fra en oppgave utledet via fri inngangspunkt.
  nested: u32,
  /// Utdata fra den avlastede blokkerende closure.
  offloaded: u32,
  /// Antall gjenvinningstaktsignaler mottatt under rot-future sin sleep.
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
    // Den utledede oppgaven yielder tre ganger før den produserer en verdi.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Det frie inngangspunktet peker på konteksten denne tråden gikk inn i.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Den blokkerende closure kjører utenfor kjernen og rapporterer tilbake via løkken.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Én takt per periode, servert av samme 4 KB tidshjul.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Den indre sleep overstiger fristen, slik at racen timeouter først.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // En avbokket oppgave rapporterer avbokning i stedet for en returverdi.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Når mock-klokka krysser et intervall, utløses 1 Hz-hoken.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Bakgrunnsoppgaven stopper her; å forkaste utføreren avbokser den.
    // Proba-capture av future, så en oppgave som aldri polles forkaster den likevel.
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

Fullstendig demo finnes i `examples/exec_loop.rs`, kjørt på deterministisk testbackend.

## Grensesnitt

### Eksevering

`Executor<D, C = SystemClock>` er et alias for `ExecutorWithClock<D, C>` under `std`, og binder én kjernekontekst til én driver; baremetal har ingen systemklokke, slik at `Executor<D, C>` må eksplicit oppgi klokketypen. Én generisk struct tjener begge bygg; løkke og nedstengningsrekkefølge skrives kun én gang.

- `new`, `with_driver_clock`, `with_clock`: konstruer henholdsvis med systemklokke, driverens egen klokke eller vilkårlig klokke; `new` er kun tilgjengelig under `std`.
- `driver`, `ctx`, `local_wake`, `enter`: henter tilbake driver, kjernekontekst, syklisk vekkehåndtak, eller går inn i konteksten.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: utled oppgaver, send inn blokkerende closures, og sett deres konfigurering før puljens opprettelse; de to sistnevnte finnes kun under `std`.
- `set_poll_budget`, `poll_budget`: installer eller les poll-budgett; `PollBudget` deles i et samarbeidende oppgavebudgett og et bruker-modus busy-poll budgett. `from_mode` mapper `PollMode::BusyPoll` til et spinnvindu som ikke overstiger 50 µs; alle andre ventestrategier beholder avbrytingsbudgettet.
- `register_reclaim`, `unregister_reclaim`: legger til/fjerner 1 Hz-resirkuleringskroken.
- `block_on`: Drev rot-future. Hver runde rydder først tverr-kjernetilskudd, fremmer tidshjul og gjenvinningstakt, og utfører én samarbeidende budgettrunde. Enkelkjern-snakkbane går direkte til neste runde når lokal kø, vedvent tilskudd eller rot-vekking fortsatt har arbeid; kun når alle tre er tomme venter den. Uten tidsur og når driverens `has_dirty_reclaim()` returnerer false, sendes `None` for ubegrenset blokkering; ellers brukes en begrenset ventetid basert på nærmeste frist. Lokal tom-kø-sjekk leser kun lengdetelleren, ikke klar-ringen. En runde uten frister, uten gjenvinningshooks og med ikke-dirty driver hopper over klokklesing; lesningen parkeres på siste fremmede posisjon. Relative frister og periodiske takter montert etterpå oppdaterer først lesningen via kloka før de løses til absolutt tid. Re-inngang i driverens egen future rapporteres som en umiddelbar feil.
- Implementerer `Clock` og `LocalSpawn`; ødeleggelse lukker signaler i fast rekkfølge, kansellerer oppgaver, synkroniserer arbeidstråder og frigjør driver.

`SystemClock` er rotfestet i `Instant`, med lesninger i monotone nanosekunder, eksklusive system-sovetid, og er kun tilgjengelig under `std`. På baremetal leverer kalleren sin egen `Clock` via `with_clock`.

### Kjernekontekst og oppgaver

`CoreContext` holder klar-kø, aktiv oppgavetabell, timerhjul, kjerne-overskridende billettinngang og blockerende pool.

- `new`, `with_now_ns`: oppretter fra null eller gitt lesning.
- `enter`: går inn i konteksten inntil vakter ødelegges; `spawn` avleder oppgave.
- `drive_budget`, `drive_until_idle`, `drain_remote`: utfører ett sammarbeidsbudsjett, kjører inntil inaktiv, eller behandler kun fjerne billetter.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: fremme og spørre tidslinja; `next_deadline_ns` leser en cache oppdatert ved hver montering, avbokning og fremming; spørringen selv låner ikke tidshjul.
- `next_slab_reclaim_ns`: Neste 1 Hz-takt for task-slot ledig gjenvinning; returneres kun når mellomlagrede blokker finnes.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` finnes kun under `std`.

Klar-poen drives av `CoreContext::drive_budget` og `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` og `clear` er layoutdetaljer i crate. `drive_budget` returnerer `DriveStat { polled, has_more }`. `COOP_BUDGET` er det offentlige kooperative budsjettet; ringkapasitet, LIFO-kontinuerlig-hent-øvre og fast form er alle layoutkonstanter i crate, ikke navngitt eksternt.

`spawn_local` og `try_spawn_local` utleder oppgaver til den gjeldende innførte konteksten. `yield_now` yielder én gang og gir omplanlegging til FIFO-enden. `RawTask` tilbyr oppgavenivå skedulering, avbokning, vekking og joining; `TaskSched` er skeduleringskontrakten bæres av en oppgave; `TaskHdr` er en fast 56-bytes oppgavehod; `current_owner_id` returnerer gjeldende tråd eier-nummer.

Join-oppgaven som venter på `JoinHandle<T>` skeduleres til FIFO-enden i stedet for den siste vekkeslot: likeferd oppgaver som akkurat fullførte fullfører typisk i samme runde, og å kjøre join-parten først ville kun blokkere den igjen. `JoinHandle<T>` implementerer `Future<Output = ExecResult<T>>`; under `std` er aliasen `io::Result<T>`, på baremetal er den allokering-fri `hio_trait::IoResult<T>`. Tilbyr `is_finished`, `cancel`, `detach` og `abort`. `JoinResultExt` tilbyr `exec_error`, `is_cancelled`, `is_panicked` og `unwrap_or_cancel` på resultatet, slik at avbokning og panikk kan behandles adskilt.

### Timer

`TimerWheel` er en fire nivåers bitmap tidsrull, `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` dekker montering, avvikling, fremrykk og querying; `SLOT_CNT` og `WHEEL_SPAN` er layoutkonstanter i crate, `NS_PER_TICK` er det offentlige standard-skala, `NS_PER_TICK_NZ` er dens `NonZeroU64`-form for skala-konstruktøren; `tick_ns` og `span_ns` rapporterer gjeldende skala og representabel lengste varighet. `WHEEL_SPAN` telles alltid i skala (2²⁴ slår), derfor `span_ns = WHEEL_SPAN × tick_ns`: standard 1 ms ≈ 4,7 timer, 250 µs ≈ 70 minutter, 125 µs ≈ 35 minutter.

`sleep` og `sleep_until` returnerer en `Sleep` med innebygd `TimerNode`, uten å alloke minne; noden initialiseres på plass ved første poll, så en inner future som allerede er klar, eller en `Timeout` som aldri polles, skriver kun fristbeskrivelsen og bygger ikke noden; `node` returnerer `None` før sin første poll. `timeout` og `timeout_at` returnerer `Timeout<F>`, rapporterer `Elapsed` ved timeout. `interval` returnerer `Interval`; `tick` fremmer per periode og hopper over akkumulerte takter. `Deadline` aksepterer `Instant` (kun `std`) eller en nanosekundlesing.

`register_reclaim`, `try_register_reclaim` og `unregister_reclaim` håndterer 1 Hz gjenvinning hooks som går inn i konteksten, med periode `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` rapporterer antall noder utløst og hooks utført per fremrykk. Registrering legger i konteksten som kalles inn i, eller konteksten navngitt av `Executor`/`CoreContext`, returnert `ReclaimId` registrerer eier-kontekst og slot-tang med generasjon, og er `!Send`: avregistrering sjekker kun eier, uavhengig av hvilken kontekst som er aktiv nå, returnerer `false` etter at eieren er ødelagt.

`WeakReclaim<T>` nedgraderer `Rc<T>` til en svak referanse før registrering, og gjenvinningstikkene forlenger ikke eierens levetid: Ved hvert tikk forsøkes oppgradering bare én gang. Hvis eieren er frigitt, blir det en nulloperasjon, både `is_alive` og `has_reclaim` returnerer `false`, og den ledige sløyfen parkerer dermed på ubestemt tid. `new` pakker inn eieren, og `is_alive` sjekker direkte om den er i live.

### Blockerende pool

Blokkeringspuljen som helhet ligger under `std`-funksjonen. `BlockingPool` oppretter sin første arbeidertråd kun ved første `spawn`; tråder som er i tomgang over `idle_timeout` slutter av seg selv.

- `new(cfg)`, `with_wake(cfg, wake)`: Oppretter en pool i henhold til konfigurasjonen. Den sistnevnte har også en vekkekilde for sløyfen.
- `spawn`: leverer lukket funksjon og returnerer `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observerer tellere eller lukker pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: Standardgrense `DEFAULT_MAX_THREAD`, standard tomgang `DEFAULT_IDLE_TIMEOUT`; `worker_init` er en hook som kjøres én gang før første oppgave på hver arbeidertråd; standard er ingen operasjon, og plattformen kan bruke den til å sette energikjernebinding eller bakgrunns-QoS.
- `BlockingHandle` implementerer `Future<Output = io::Result<R>>`, tilbyr `is_finished`, `cancel` og `abort`; forkastelse av håndtak kansellerer oppgaven.
- `spawn_blocking` og `try_spawn_blocking`: leverer lukket funksjon til innegressert kontekst.

### Kjerne-overskridende vekking og feil

`WakeDrainQueue` er en ticket-innboks på eiertrådens side, og `set_remote_wake` installerer en vekkekilde for sløyfen. `WakeReturn` er et produsenthåndtak som overgis til den eksterne tråden.

Tverrgjennem-kjerner billetter lands direkte på oppgave-innholds mottaksbokspeker, uten å gå gjennom noen register eller låse; mottaksboks er gjenbrukt etter generasjon, billetter med feil generasjon returneres uendret til senderen, derfor skriver sent vekker ikke inn i ny kontekst; ved kontekst ødeleggelse returneres mottaksboks til prosess-intern gjenbruks-pøl, i stedet for å bli avregistrert.

`ExecError` skiller mellom oppgave-avbokning, oppgave-panikk, mangle utfører og stengt utfører; under `std` konverteres den til `std::io::Error`, på baremetal til `hio_trait::IoError`, og koder den spesifikke årsak i det rå systemkodesfeltet. `JoinResultExt` kan dermed fortsatt skille avbokning fra panikk. `TaskWakeRef` forblir en 8-bytes null-atomar håndter; `TaskHdr` forblir 56 byte; begge er festet av en kompileringstid `assert_size!`.

## Prestandavurdering – detaljer

${ ./bench/detail.md }
