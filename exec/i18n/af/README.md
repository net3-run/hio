# hio_exec

hio se enkelkern-skeduleringskern. Een bedryfstelseldraad besit 'n uitvoerikern uitgesluit; take, gereedskoes, tydrol en blokkeerput behoort almal aan hierdie draad, en die skedulerings-hitpaadjie neem nie slotte nie en stuur ook nie atominse opdragte nie.

Dit bied boontoe drie dinge: skep en wek 'n taak, wek 'n taak teen 'n uiterste deadline, en oorhandig blokkerende oproepe aan buitekern-drades. Voltooi-gebeurtenisse word deur die aanroeper se drywer ingevoer, sodat dieselfde kern op 'n werklike platformdrywer kan hardloop as op 'n suiwer-geheue deterministiese toets-terugkant.

## Prestasietoetsing

${ ./bench.md }

## Kernkenmerke

- Gebaasde verwysingstelling: die 56-baie taakkop gebruik 'n gewone teller in die eienaar-draad; slegs die oor-kern geklone wekker volg die verre teller; plaaslike wekking, kloning en vrylating is gewone lees-skrif-bewerkinge.
- Bladsy-blok taaksluise: Vyf grootteskategorieë van 128 tot 2048 bytes, 16-byte gelyk, word uit 16 KiB bladsye in blokke gesny; elke kern gediene vrye blokke, en die hitpaaie van afleiding en voltoeiing stuur nie atominse opdragte nie; adresse bly ongewysig gedurende die taak se lewensduur; wanneer alle blokke van 'n volledige bladsy teruggegee word, word die bladsy direk aan die globale toewyser oorgedra; 'n grootteskategorie wat een 1 Hz-tik lank onbenut bly, skryf ook sy gediende blokke terug na die bladsy, sodat vrye kerne geheue nie vir lang periodes vasthou nie. Futures met 'n gelykingsvereiste van meer as 16 bytes val terug op onafhanklike hoop-toewysing.
- Nul-atomiese wortelwekker: Die wekker vir `block_on` se wortel-future plaas die verwysingstelling en wekkerbit in die besitterdraad se gewone eenheid; plaaslike wek, kloon en vrygawe stuur nie atominse opdragte nie; slegs 'n wekker wat na 'n ander draad gekloone is, word opgegradeer na 'n sterk verwysing en meld die lus via atominse velde. Tussen-kernwekking word via 'n vry-sonder-slot-ookiesluis gestuur, sonder om vir elke wek 'n slot te neem; by die sluitsein word eers gewag tot in-vlug tussen-kern seine uitgaan, dan word oorblywende plaaslike verwysings omgeskakel na 'n sterk-verwysingstelling, en laat aankomende wekkers word deur die laaste draad wat dit vrygee herroep.
- Enkele-ingang lus: Die uitvoerder voer slegs een konteks-intrad per ronde uit; wekkerses, tydvoorberekening en taak-aandryf hergebruik dieselfde intradtoestand; 'n ronde sonder styp neem lui monsternames op die klok in 64-ronde tik-intervalle vir herwinning, en vrye of suiwer plaaslike lusse skakel nie meer elke ronde die klok nie.
- Distale-wekker-gestuurde aanpasende selftoe: Slegs wanneer werklik 'n ses tussen-kern teruggevloei het, of die wortel-future 'n distale wek waargeneem het, word die stilstand-budget gereset na `SHORT_SPIN_CNT`; elke selftoe wat nie werk wag nie, halveer. 'n Suiwer enkelkern I/O-lus het dus nul selftoe voor kernwag, en kan by 'n distale produsent se piek die onmiddellik volgende wek vanga.
- Take hou nie verwysings nie: Take wat via die kernkonteks afgelei word, registreer slegs die konteksnommer, inkas-wyser en generasie, met elk een minder verwysingstelling by skep en vrygawe; tussen-kern-ses val direk in daardie inkas sonder om die globale registrasie te deursoek. Die inkas word per generasie hergebruik; verouderde ses word na die stuurder teruggestuur, sodat laat aankomende wekkers nie in 'n nuwe konteks skryf nie.
- Geen-toewysing gereedkoe: 'n 2 KB vaste ring bly in die L1-cache; daar is ook 'n laas-gegewe slot en 'n invasiestof-oorloop-lys wat taakkopvelders hergebruik; nadat 'n piek verby is, keer die koe terug na sy vaste grootte.
- Konstante-tyd styp: 'n Vier-veld 64-slot bitkaart-tydrol beslaan saam 4 KB; die volgende deadline word in een stap deur bitkaart-rotasie en stertnul-telling bereken, en leë slots word almal oorgeslaan. `with_tick_ns` kan die tik na 250 µs of 500 µs verander; die vier-veld 64-slot-opleg en 4 KB-gebruik bly ongewysig, en die totale verteenwoordigbare tydspan kort saam met die tik; sub-tik deadlines neem 'n presiese-nanosekonde-ekspressspoor, en totdat die termyn verstryk het, bly die kettinglys onbeweeg; by 'n kaskade-oorloop word die hele verstrykte kettinglys in 'n bondel herversprei, met FIFO binne dieselfde slot. Bondel-afkanceling doen slegs een herberekening na die huidige minimum verwyder is, om gelede deursoekings te vermy.
- Geweegde groep-skedulering: Sub-skeduleringsgroepe kies die kleinste geskaamde virtuele loopdure; aandeel-omskakeling gebruik nou vooraf-berekende vasdesimale omgekeerde, met een vermenigvuldiging-toevoeging en een regsverskuiwing vir fakturering, sonder heelgetal-del; fakturering neem 'n monotoon-klok monster elke 8 take en skryf per bondelgemiddeld per taak op, wat aandeel-terugvoer behou en klok-oproepe verminder; kerne wat die sub-groep nooit gebruik het nie, slaan vrye-herstel volledig oor.
- Vrye-geheue-herwinning: Die 1 Hz-herwin-ookie word saam met die lus voorbereke; slottabels, bufferputte of drywers kan hiermee vrye fisiese geheue teruggee, sonder 'n wyde-tyd taak; ookies word in 'n digte slottabel met generasie opbewaar, en uitskryf en lewendige-opsig is alle konstante tyd; tik-snapshots hergebruik dieselfde buffer, en in stabiele loop word nie meer toegewys nie; die vrye grootteskategorieë van die taakslottabel hang ook aan hierdie tik, en die volgende herwin-tyd word slegs in die stilstand-maksimum opgeneem wanneer daar werklik gediende blokke is.
- Lui-opstart-blokkeerput: Slegs die eerste blokkerende taak skep 'n werkdraad; na 'n vrye-time-uit skorting die draad homself op, en kerne wat nie die blokkeervermoë gebruik nie, laat geen resies-draad nie; resultate word via 'n vry-sonder-slot-enkel-waarde-kanale teruggegee; wagters pols sonder slotte, en beide afkanceling en put-sluiting word omgeskakel na 'n duidelike fout.
- Gekleurde ontsluiting: die uitvoerder sluit eers die wortel-wekker, kanselleer dan aktiewe taakke, skoon die tydwiel, verenig werker-drades en vry die drywer laastens; late wek-gebeurtenisse tref slegs 'n reeds-toe-uitsending.
- `no_std` + `alloc` dubbel-sporig: Die verstelde `std`-eienskap verskaf 'n stelselklok, blokkerende draadput en standaardbibliotek-fout-omskakeling; met die verstelde eienskappe afgeskakel, compileer die skeduleringskern, tydrol en ses-inkas volledig; plaaslike toestand word nou gedra deur 'n eenheid slot-iederskerm, en baas-masing-platforms kan `register_bare_tls_hook` registreer vir 'n "huidige-kernnommer + per-kern-slotwyser" terugroei; sonder registrasie val dit terug na kern 0 se ingeboude statiese slot.

## Lêerindeling

| Lêer                    | Inhoud                                                                                     |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pakkies-oorhoof en openbare koppelvlak-eksporte.                                           |
| `src/task/`             | Taakopkopies, bevooragde verwysingstellings, toestandsmasjiene en ruwe taakhandvatsels.       |
| `src/slab.rs`           | Per-kern grootteskategorie taakslot-gediende, 16 KiB bladsy-blok-opdeling en bladsyveldige herwinning.  |
| `src/tls.rs`            | Kern-plaaslike-toestand eenheid-slot, gasbedryfstelsel draad-lokaal en baas-masing-slot terugroei.   |
| `src/cold_mutex.rs`     | Koue-paadjie-uitsluiting: gasbedryfstelsel `Mutex` of baas-masing een-byte selftoe-slot.      |
| `src/portable.rs`       | Paniek-konvergensie, verwysingstelling-oorvul-afsluiting en opoffering-terugval.             |
| `src/waker.rs`          | Dual-pad wekkertabel, geleende wekker en oor-kern biljet-inkas.                            |
| `src/queue/`            | Gereedheidring, oorvloeiketting, saamwerkingbegroting en kerskonteks.             |
| `src/timer/`            | Tydwiel, slaap- en timeout-primitiewe, periodiese skedulering en herwinningshakies.       |
| `src/blocking.rs`       | Op-eis-skepping, vrye-opskorting blokkerende draadput (slegs `std`).       |
| `src/exec/`             | Uitvoeringlus, stelselklok en afsluitvolgorde.                   |
| `src/join.rs`           | Taak-samevoeg-handvatsel en resultaat-uitbreiding.                                         |
| `src/comb.rs`           | Nul-toewysing `join`, `try_join`, `select` en `Either`. |
| `src/error.rs`          | Taak-misluk-oorsake.                                                                       |
| `examples/exec_loop.rs` | Volledige dempo: taak-afleiding, opgee, tydmeting, blokkering en skoonmaak by ontsluiting. |

## Gebruik en koppelvlak

```rust
//! Dryf 'n `Executor` op 'n deterministiese nagedag-agterkant: afgeleide take,
//! samewerkende opoffering, wag vir sleep, interval en timeout, onlaai 'n
//! blokkerende sluit, koppel 'n 1 Hz-herwin-ookie aan, en demoes dat
//! agtergrond-take gekanselleer word by uitvoerder-afbraak.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Tel die aantal ontvange herwin-tikke.
struct TickHook {
  /// Aantal ontvange tikke.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Stel 'n vlag wanneer die future wat dit hou, weggewerp word.
struct DropProbe {
  /// Vlag gedeel met die hoofdraad.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demoes versamelde waarde.
struct Summary {
  /// Afgeleide taak-uitvoer, via `JoinResultExt` gelees.
  joined: u32,
  /// Taak-uitvoer via 'n vrye ingang afgelei.
  nested: u32,
  /// Ongeleide blokkerende sluit-uitvoer.
  offloaded: u32,
  /// Aantal ontvange herwin-tikke tydens die wortel-future se slaap.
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
    // Afgeleide taak offer dryv keer op voor dit 'n waarde produseer.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Vrye ingang wys na hierdie draad se ingetrede konteks.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokkerende sluit loop buite-kern en dra via die lus die resultaat terug.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // 'n Tik per siklus, verskaf deur dieselfde 4 KB-tydrol.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Binneste sleep oorskry die deadline, dus word die wedloop eers tyd-uit.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Gekanselleerde taak rapporteer afkanceling eerder as 'n terugwaarde.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Na die nagedag-klok 'n interval oorgesteken het, tree die 1 Hz-ookie aan.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Agtergrond-taak stilstand hier; om die uitvoerder weg te gooi, sal dit gekanselleer word.
    // Sonde word deur die future vasgevang, dus sal onbevraag take dit nogsteeds weggooi.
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

Volledige dempo in `examples/exec_loop.rs`, wat op 'n deterministiese toets-terugkant loop.

## Koppelvlak

### Uitvoerder

`Executor<D, C = SystemClock>` is 'n bynaam vir `ExecutorWithClock<D, C>` onder `std`, wat 'n kernkonteks aan 'n drywer koppel; baas-masing het geen stelselklok nie, dus moet `Executor<D, C>` die kloktipe eksplisiet gee. 'n Enkele generiese struktuur dra beide boue gelyk, en lus- en sluitvolgorde word net een keer geskryf.

- `new`, `with_driver_clock`, `with_clock`: konstrueer respektively met stelselklok, drywer se eie klok of enige klok; `new` is slegs onder `std` beskikbaar.
- `driver`, `ctx`, `local_wake`, `enter`: haal die drywer, kernkonteks, siklus-wekker-handvatsel terug, of tree die konteeks in.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: lei take af, dien blokkerende sluite in, en stel die put se konfig voor skep; die laaste twee bestaan slegs onder `std`.
- `set_poll_budget`, `poll_budget`: installeer of lees die polsbudget; `PollBudget` verdeel in samewerkende-taakbudget en gebruikersmodus-besy-polsbudget, `from_mode` karteer `PollMode::BusyPoll` na 'n selftoe-venster van nie meer as 50 µs nie, terwyl ander wagstrategieë die onderbrekbudget behou.
- `register_reclaim`, `unregister_reclaim`: voeg of verwyder 'n 1 Hz herwinnings-haak.
- `block_on`: dryf die wortel-future. Elke ronde leeg eers die tussen-kern-ses, bereken die tydrol en herwin-tik voor, en voer 'n ronde samewerkende budget uit; die enkelkern vinnige pad gaan direk na die volgende ronde wanneer die plaaslike koes, uitstaande ses of wortelwekker nog werk het, en wag slegs wanneer alledrie leeg is. Sonder styp en met `has_dirty_reclaim()` vals word `None` ingehard vir onbeperkte blokkeer, anders word daar volgens die naaste deadline begrens gewag. Plaaslike leeg-koes-oorweging lees slegs die lengte-telling en soek nie die gereed-ronde deur nie. 'n Ronde sonder deadline, sonder herwin-ookie en met 'n nie-vuil drywer slaan die klok-lees oor; die reading bly by die laaste voorbereke posisie; relatiewe deadlines en siklustikke wat daarna gekoppel word, verfris eers die reading met die klok en ontleed dit dan na absolute tyd. Herintrede binne 'n self-gedrewe future rapporteer direk 'n fout.
- Implementeer `Clock` en `LocalSpawn`; verwoeging ontsluit op vaste volgorde: sluit uitsendings, kanselleer taakke, verenig werker-drades en vry die drywer.

`SystemClock` gebruik `Instant` as oorsprong; die reading is monotoon nanosekondes, uitgesluit stelsel-slaaptyd, en word slegs onder `std` verskaf. Op baas-masing hard die oproeper sy eie `Clock` via `with_clock` in.

### Kernkonteks en taakke

`CoreContext` hou die gereedkoe, aktiewe-taak-tabel, tydwiel, oor-kern biljet-inkas en blokkeringstoet.

- `new`, `with_now_ns`: skep uit nul of 'n gegewe leesaans.
- `enter`: tree die konteeks in tot die bewaarder verwoeg; `spawn` lei 'n taak af.
- `drive_budget`, `drive_until_idle`, `drain_remote`: voer 'n saamwerkingsbegroting uit, hardloop tot vry, of verwerk slegs verre biljette.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: bereken en query die tydlyn; `next_deadline_ns` lees 'n gediende wat by elke aankoppel, intrek en voorbereke verfris word; die query self leen nie die tydrol nie.
- `next_slab_reclaim_ns`: die volgende 1 Hz-tik vir taakslot vrye-herwinning; slegs teruggegee wanneer daar gediende blokke is.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` bestaan slegs onder `std`.

`ReadyQueue` is 'n nul-toewysing gereedskoes, via `CoreContext::ready` toeganklik, binne-in opgebou uit `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` en lengte-opsig; `drive_budget` terugdra `DriveStat { polled, has_more }`. Die vaste vorm word beskryf deur die konstantes `L1_RING_CAP`, `LIFO_STREAK_MAX` en `COOP_BUDGET`.

`spawn_local` en `try_spawn_local` lei take af na die huidige ingetrede konteks; `yield_now` offer een keer op en skeduleer oor aan die FIFO-kant. `RawTask` verskaf taakvlak-skedulering, afkanceling, wek en koppel; `TaskSched` is die skeduleerder-vertrak wat die taak dra, `TaskHdr` is 'n vaste 56-byte taakhooftekst, en `current_owner_id` terugdra die huidige draad se eienaarsnommer.

'n Samenkoms-taak wat vir `JoinHandle<T>` wag, word deur die voltooi-melding na die FIFO-kant en nie na die naaste wekker-slot nie geskeduleer: 'n gelyke-vlak taak wat net voltooi het, eindig gewoonlik in dieselfde ronde; die samenkoms eers te dra, sal dit net weer blokkeer. `JoinHandle<T>` implementeer `Future<Output = ExecResult<T>>`; onder `std` is hierdie bynaam `io::Result<T>`, onder baas-masing is dit die toewysings-vry `hio_trait::IoResult<T>`; verskaf `is_finished`, `cancel`, `detach` en `abort`. `JoinResultExt` verskaf op die resultaat `exec_error`, `is_cancelled`, `is_panicked` en `unwrap_or_cancel`, sodat afkanceling en paniek apart behandel kan word.

### Tydmeting

`TimerWheel` is 'n vier-veld bitkaart-tydrol; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` dek aankoppel, intrek, voorbereke en query; `SLOT_CNT`, `WHEEL_SPAN` en `NS_PER_TICK` beskryf sy vaste slots en verstelde tik, terwyl `tick_ns` en `span_ns` die loopstyp-tik en langste verteenwoordigbare tydspan rapporteer. `WHEEL_SPAN` tel altyd in tikke (2²⁴ tikke), dus `span_ns = WHEEL_SPAN × tick_ns`: verstel 1 ms is ongeveer 4,7 ure, 250 µs ongeveer 70 minute, 125 µs ongeveer 35 minute.

`sleep` en `sleep_until` terugdra 'n `Sleep` met 'n ingebedde `TimerNode`, sonder geheue-toewysing; die knoop word by die eerste pols plaaslik geïnisialiseer, dus 'n binneste future wat reeds gereed is en 'n `Timeout` wat nooit gepols word nie, skryf slegs 'n deadline-beskrywing en bou nie die knoop nie; `node` terugdra `None` voor sy eerste pols. `timeout` en `timeout_at` terugdra `Timeout<F>`, waar tyduit `Elapsed` rapporteer; `interval` terugdra `Interval`, en `tick` bereken per siklus voor en slaan opgehoopte tikke oor. `Deadline` aanvaar `Instant` (slegs `std`) of 'n nanoseconde-reading.

`register_reclaim`, `try_register_reclaim` en `unregister_reclaim` beheer die 1 Hz herwinningshake in die konteks met 'n siklus van `RECLAIM_INTERVAL_NS`; registrasie keer 'n `ReclaimId` met generasie terug; `TimerStat { fired, reclaimed }` verslaan die aantal gevire nodeë en die aantal uitgevoerde hake in een vordering.

`WeakReclaim<T>` daal `Rc<T>` af na 'n swak verwysing en registreer dit; die herwinningsklop verleng nie die lewenstyd van die eienaar nie: elke klop probeer slegs een keer op te gradeer, en wanneer die eienaar reeds vrygestel is, is dit 'n nie-operasie; `is_alive` en `has_reclaim` keer allebei `false` terug, en die inaktiewe lus rus daardeur eindeloos. `new` omsluit die eienaar; `is_alive` kontroleer direk lewendigheid.

### Blokkeringstoet

Die blokkeerput is geheel onder die `std`-eienskap. `BlockingPool` skep by die eerste `spawn` die eerste werkdraad; draade wat langer as `idle_timeout` vry is, skorting homself op.

- `new(cfg)`, `with_wake(cfg, wake)`: skep 'n poel volgens konfigurasie; die laasgenoemde sluit 'n lus-waakbron in.
- `spawn`: versend 'n sluiting en gee `BlockingHandle<R>` terug.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: waarnem tellers of sluit die toet.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: verstelde maksimum `DEFAULT_MAX_THREAD`, verstelde vrye `DEFAULT_IDLE_TIMEOUT`; `worker_init` is 'n ookie wat per werkdraad een keer voor die eerste taak uitgevoer word, verstelde inaktiewe; die platform kan dit gebruik om energie-effektiwiteit kern-binding of agtergrond-QoS te stel.
- `BlockingHandle` implementeer `Future<Output = io::Result<R>>`, bied `is_finished`, `cancel` en `abort`; gooi die handvatsel weg om die taak te kanselleer.
- `spawn_blocking` en `try_spawn_blocking`: versend 'n sluiting na die tans-betrede konteeks.

### Oor-kern wekking en foute

`WakeDrainQueue` is die eienaar-draad se biljet-inboks; `set_remote_wake` installeer die lus-waakbron; `WakeReturn` is die produsent-handvat wat aan die verste-draad oorhandig word.

Elke kernkonteks se inkas is geregistreer in 'n skof-regsiter per eienaar-draad en konteksnommer; die produkter-handvatsel word slegs per nommer opgehaal wanneer 'n biljet terugvloei. Die inkas word slegs by ontsluiting afgemeld; late biljette word deur die sender op die plek vrygemaak.

`ExecError` onderskei taak-afkanceling, taak-paniek, ontbrekende uitvoerder en uitvoerder-afgesluit; onder `std` omskakel na `std::io::Error`, onder baas-masing na `hio_trait::IoError`, met die spesifieke rede gekodeer in die ruwe stelselkodeveld, sodat `JoinResultExt` nogsteeds afkanceling en paniek kan onderskei. `TaskWakeRef` behou 'n 8-byte nul-atomiese handvatsel, `TaskHdr` behou 56 bytes; beide word deur kompiltyd `assert_size!` vasgepyn.

## Prestasietoetsing-besonderhede

${ ./bench/detail.md }
