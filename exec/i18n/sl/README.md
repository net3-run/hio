# hio_exec

Jedro jedrnega razporejanja v hio. En operacijski sistemski nit izključno zasede eno jedro izvajanja; naloge, vrsta pripravljenih, koleso časa in blokirajoči povrtinec so izključna lastnost tega nita. Vroča pot razporejanja ne uporablja ključavnic in ne izdaja atomskih ukazov.

Zgornji plasti ponuja tri stvari: ustvarjanje in budenje nalog, budenje nalog po roku in posredovanje blokirajočih klicev nitim zunaj jedra. Dogodki dokončanja vstopijo iz gonila kličočega, zato isto jedro teče tako na gonilih pravih platform kot na backendih za deterministična testiranja v spominu.

## Ocena zmogljivosti

${ ./bench.md }

## Glavne lastnosti

- Pristransko referenčno štetje: glava naloge velikosti 56 B na lastniški niti uporablja navaden števec; le razmnoženi buditelji, ki prečkajo jedra, uporabljajo oddaljeni števec; lokalno budenje, razmnoževanje in sproščanje so navadni branji in pisanji.
- Stranicirane naloge v slotih: pet velikostnih razredov od 128 do 2048 B se iz 16-KiB strani razdeli v bloke, poravnane na 16 B; vsako jedro v predpomnilniku hrani proste bloke, vroče poti za ustvarjanje in dokončanje ne izdajajo atomskih ukazov, naslovi med trajanjem naloge ostanejo nespremenjeni; ko se vrnijo vsi bloki cele strani, se stran neposredno odda globalnemu dodeljevalniku; velikostni razred, ki ni bil uporabljen cel 1-Hz utrip, tudi vrne predpomnjene bloke v stran, tako da prazna jedra ne držijo pomnilnika dolgotrajno. Futures s poravnavo nad 16 B se preusmerijo na ločeno dodeljevanje v skladišču.
- Prebujenje korena brez atomskih ukazov: budilec korenskega futureja v `block_on` števec referenc in bit prebujenja shranjuje v običajne celice lastnige nite; lokalno prebujenje, kloniranje in sproščanje ne izdajajo atomskih ukazov; samo budilec, kloniran v drugo nit, se povrhv v močno referenco in prek atomskega polja obvešča zanko. Prekledno prebujenje se pošlje prek kljuka brez ključavnic, da se ne bi za vsak prebujanje uporabljala ključavnica; ob signalu za zapiranje najprej počakamo, da konča v-teku vmesno prekledno obveščanje, nato preostale lokalne reference pretvorimo v številec močnih referenc; zamudni budilec reši zadnja nit, ki ga sprosti.
- En sam vstop v zanko: izvajalec v vsakem krogu opravi le en vstop v kontekst; boni za prebujenje, napredovanje časa in poganjanje nalog ponovno uporabijo isto stanje vstopa; krog brez časovalnika vsakih 64 krogov leno vzorči povrnjeno uro; prazni ali izključno lokalni zanki ne pokličejo ure v vsakem krogu.
- Prilagodljivo vrtenje, poganjano z daljinskim prebujenjem: pavza se ponovno nastavi na `SHORT_SPIN_CNT` le takrat, ko so boni res prekledno vračeni ali ko korenski future zazna daljinsko prebujenje; vsako vrtenje, ki ni čakalo dela, se polovi. Čisti enojederni I/O zanki zato nima vrtenja pred vstopom v jedro, ob izbru daljinskega proizvajalca pa ugrabijo neposredno naslednje prebujenje.
- Naloge ne nosijo referenc: naloge, ustvarjene prek jedrnega konteksta, zabeležijo le številko konteksta, kazalec na vhodno mapo in generacijo; ustvarjanje in sproščanje sta vsak enkrat manj štetja referenc; prekledni boni padejo neposredno v to vhodno mapo, brez iskanja po globalnem imeniku. Vhodna mapa se ponovno uporablja po generacijah; potrošeni boni se vrnejo pošiljalcu, zato zamudni budilec ne bo pisan v nov kontekst.
- Pripravljalna vrsta brez dodeljevanja: 2 KB fiksni prstan stalno prebiva v L1 predpomnilniku; poleg njega pa en zasedek za nedavno zbudene in invazivna veriga za preliv, ki ponovno uporablja polja glave naloge; ko vrh nazaduje, vrsta povrne svojo fiksno zasedbo.
- Časovanje s konstantnim časom: štiriraveno 64-slotno bitno koleso časa skupaj zasede 4 KB; naslednji rok se izračuna naenkrat z rotacijo bitne mape in štetjem končnih ničel, prazni sloti se v celoti preskočijo. `with_tick_ns` omogoča spremembo ločljivosti na 250 µs ali 500 µs; štiriraveni 64-slotni razpored in 4-KB zasedba ostanejo nespremenjena, celoten razpon kolesa se z manjšo ločljivostjo skrajša; rok pod ločljivostjo gre po natančnem nano-sekundnem hitrem potu, pred potekom ostane veriga nespremenjena, prek stopnje pa se cel potekel veriga naenkrat ponovno razporedi; znotraj istega slota se ohrani vrsta FIFO. Skupno prekrachvanje enkrat znova izračuna šele po odstranitvi trenutne najmanjše vrednosti, da se izogne posamičnemu ponovnemu pregledu.
- Težavno razporejanje skupin: pomožne skupine za razporejanje izbirajo po najmanjšem skaliranem virtualnem času izvajanja; pretvorba deležev uporablja predizračunane fiksno-komatske recipročne faktore – enkratno množenje-dodatke in enkratni desni premik ustrezajo za obračun, brez deljenja s celoštevilko; obračun vsakih 8 nalog vzorči enkrat monotono uro in po povprečju skupa zaračuna po posameznih nalogah, s čimer ohrani povratno informacijo o deležih, hkrati pa zmanjša klice ure; jedra, ki niso nikoli uporabila pomožne skupine, v celoti preskočijo ponovno nastavitev praznega stanja.
- Povrnitev praznega pomnilnika: 1-Hz kljuka za povrnitev napreduje s zanko; tabela slotov, predpomnilniški bazen ali gonilnik s tem lahko vrnejo prazen fizični pomnilnik, brez namenskih časovnih nalog; kljuke so shranjene v gosti tabeli slotov z generacijo, odjava in preverjanje aktivnosti sta konstantnega časa; slika utripa ponovno uporablja isti odsek, v stabilnem delovanju se ne dodeljuje nič novega; prazni velikostni razredi tabela nalog v slotih so prav tako pripeti na ta utrip in naslednji čas povrnjenja se vključi v omejitev pavze le, ko res obstajajo predpomnjeni bloki.
- Len zagon blokirajočega povrtinca: prva blokirajoča naloga ustvari delavski nit; po praznem čakanju nit same od sebe odstopi; jedra, ki niso uporabljala blokirajočih zmogljivosti, ne puščajo ostankov nitij; rezultat se vrne prek kanala brez ključavnic s samo eno vrednostjo, čakajoča stran ob poliranju ne uporablja ključavnic; preklic in zapiranje povrtinca se pretvorita v izrecno napako.
- Uraden zaklep: izvajalek najprej zapre korenito budenje, nato prekliče aktivne naloge, počisti časovna kolesa, združi delavske niti in na koncu sprosti gonilo; zamudna bujenja zadenejo le že zaprt signal.
- Dvojna steza `no_std` + `alloc`: privzeta `std` lastnost ponuja sistemsko uro, blokirajoči povrtinec nitij in pretvorbo napak standardne knjižnice; po izklopu privzetih lastnosti jedro razporejanja, koleso časa in vhod za bone v celoti prevedejo; lokalno stanje prevzame enoten vmesnik za slot; na goli plošci je mogoče z `register_bare_tls_hook` registrirati povratni klic »trenutna številka jedra + kazalec na jedrni slot«, če ni registriranega, pa se usede v zgrajen statični slot jedra 0.

## Postavitev datotek

| Datoteka                | Vsebina                                                                                                          |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pregled nivoja paketa in izvoz javnih vmesnikov.                                                                 |
| `src/task/`             | Glave nalog, pristransko referenčno števljanje, končni avtomat in surovi ročki nalog.       |
| `src/slab.rs`           | Predpomnjenje velikostnih razredov nalog v slotih po jedrih, 16-KiB stranicirano rezanje v bloke in povrnitev na ravni strani.  |
| `src/tls.rs`            | Enoten jedrni lokalni slot za stanje, lokalni nit gostitelja in povratni klici za slot na goli plošci.   |
| `src/cold_mutex.rs`     | Ključavnica hladne poti: gostiteljski `Mutex` ali enobytna vrteča ključavnica na goli plošci.      |
| `src/portable.rs`       | Konvergenca panike, končanje ob prelomu štetja referenc in umik s predajo.             |
| `src/waker.rs`          | Dvostranski mizi budenja, posojeni buditelj in prekjedrski listkovni prejemni predal.                            |
| `src/queue/`            | Kolobar pripravljenosti, veržen seznam pretoka, kooperativni proračun in jedrni kontekst.             |
| `src/timer/`            | Kolo časovalca, primitivi za spanje in časovne omejitve, periodični časovniki in kljuki za prevzem.       |
| `src/blocking.rs`       | Blokirajoči povrtinec nitij po potrebi, samodejno odstopanje ob praznem čakanju (samo `std`).       |
| `src/exec/`             | Zanka izvajalca, sistemski časovnik in zaporedje izklopa.                   |
| `src/join.rs`           | Ročaj za združevanje nalog in razširitve rezultata.                                                              |
| `src/comb.rs`           | `join`, `try_join`, `select` in `Either` brez dodeljevanja. |
| `src/error.rs`          | Razlogi za neuspeh nalog.                                                                                        |
| `examples/exec_loop.rs` | Celoten prikaz: izpeljava nalogov, prepuščanje, časovno merjenje, blokiranje in čiščenje ob zapiranju.           |

## Uporaba in vmesnik

```rust
//! Poganja enega `Executor`a na determinističnem mock koncu: ustvarjanje nalog,
//! sodelavna predaja, čakanje na sleep, interval in timeout, raztovarjanje
//! enega blokirajočega zapora, namestitev 1-Hz kljuke za povrnitev ter prikaz
//! preklica ozadjskih nalog ob razgradnji izvajalca.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Štetje prejetih utripov za povrnitev.
struct TickHook {
  /// Število prejetih utripov.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Postavi zastavico, ko se ovržemo future, ki ga drži.
struct DropProbe {
  /// Zastavica, skupna z glavno nito.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Prikaz zbranih vrednosti.
struct Summary {
  /// Izhod ustvarjene naloge, bran prek `JoinResultExt`.
  joined: u32,
  /// Izhod naloge, ustvarjene prek proste vstopne točke.
  nested: u32,
  /// Izhod raztovarjenega blokirajočega zapora.
  offloaded: u32,
  /// Število prejetih utripov za povrnitev med spanjem korenskega futureja.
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
    // Ustvarjena naloga trikrat predaja pred dajo vrednosti.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Prosta vstopna točka kaže na kontekst, v katerem je vstopila ta nit.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokirajoči zapor se izvaja izven jedra, rezultat pa se prek zanke vrne.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Eden utrip na obdobje, zagotovljen s istimi 4 KB kolesom časa.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Notranji sleep preseže rok, zato tekmovanje prvo poteče.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Preklicena naloga poroča o preklicu, ne o vračeni vrednosti.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Po prestopu enega presledka s simulirano uro se sproži 1-Hz kljuka.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Ozadjska naloga pavzi tukaj; odvrž izvajalca jo prekliče.
    // Sondo ugrabi future, zato tudi naloge, ki niso bile polirane, jo odvržejo.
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

Celoten prikaz je v `examples/exec_loop.rs`, zaženen na backendu za deterministična testiranja.

## Vmesnik

### Izvajalek

`Executor<D, C = SystemClock>` je vzdevek `ExecutorWithClock<D, C>` pod `std`, ki združi en jedrni kontekst in en gonilec; na goli plošci ni sistema ure, zato mora `Executor<D, C>` izrecno podati vrsto ure. En sam sploščeni strukturant nosi oba sestava, vrsta in zaporedje zapiranja se napišeta le enkrat.

- `new`, `with_driver_clock`, `with_clock`: sestavijo z sistemsko uro, uro samega gonilca oziroma s poljubno uro; `new` je na voljo samo pod `std`.
- `driver`, `ctx`, `local_wake`, `enter`: izpostavijo gonilo, jedrski kontekst, klicni ročaj za budenje ali vstopijo v kontekst.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: ustvarjanje nalog, oddaja blokirajočih zapora, nastavitev konfiguracije pred nastopom povrtinca; zadnja dva obstajata samo pod `std`.
- `set_poll_budget`, `poll_budget`: namestitev ali branje proračuna za poliranje; `PollBudget` razlikuje proračun za sodelavske naloge in proračun za vrtenje v uporabniškem prostoru; `from_mode` preslika `PollMode::BusyPoll` v okno vrtenja, ki ne presega 50 µs, ostale čakalne strategije pa ohranijo proračun prek prekinitev.
- `register_reclaim`, `unregister_reclaim`: dodajo ali odstranijo kljuke za ponovno uporabo frekvence 1 Hz.
- `block_on`: poganja korenski future. Vsak krog najprej počisti prekledne bone, napreduje koleso časa in utrip za povrnitev, izvede en krog sodelavskega proračuna; enojederna hitra pot takoj vstopi v naslednji krog, ko ima lokalna vrsta, obdelava bone ali prebujenje korena še delo – čaka le, ko so vsi trije prazni. Brez časovnikov in ko gonilec `has_dirty_reclaim()` vrne lažno, se preda `None` za neomejeno blokiranje, sicer omejeno čakanje do najbližjega roka. Presoja prazne lokalne vrste bere le številec dolžine, ne raziskuje prstana pripravljenih. Krog kolesa časa brez rok, brez kljuk za povrnitev in čistega gonilca preskoči branje ure, odčitek ostane na zadnjem napredovanem položaju; relativni roki in periodični utripi, nameščeni pozneje, najprej s uro osvežijo ta odčitek, nato ga razrešijo v absolutni čas. Ponovni vstop v lastno poganjan futureja povzroči neposredno napako.
- Ureali `Clock` in `LocalSpawn`; razgraditelj po fiksni vrstni redu zapre signale, prekliče naloge, združi delavske niti in sprosti gonilo.

`SystemClock` ima izhodišče v `Instant`, odčitek v monotonih nano-sekundah, izključi čas sistema v stanju spanja, na voljo samo pod `std`. Na goli plošci klicevnik prek `with_clock` vnese svojo `Clock`.

### Jedrski kontekst in naloge

`CoreContext` nosi pripravljalno vrsto, tabelo aktivnih nalog, časovno kolo, prekjedrski listkovni prejemni predal in bazo za blokiranje.

- `new`, `with_now_ns`: ustvari od nič ali z dano meritvijo.
- `enter`: vstopi v kontekst, dokler se varovalka ne razgradi; `spawn` izpelje nalog.
- `drive_budget`, `drive_until_idle`, `drain_remote`: izvede en krog sodelovalnega proračuna, teče do pripravljenosti ali obdela samo oddaljene listke.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: napredovanje in povpraševanje po časovni vrsti; `next_deadline_ns` bere predpomnilnik, osvežene ob vsaki namestitvi, odjavi in napredovanju; samo povpraševanje kolesa časa ne izposoja.
- `next_slab_reclaim_ns`: naslednji 1-Hz utrip za povrnitev praznih nalog v slotih; vrne se le, ko obstajajo predpomnjeni bloki.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` obstajajo samo pod `std`.

`ReadyQueue` je vrsta pripravljenih brez dodeljevanja, dosegljiva prek `CoreContext::ready`, sestavljena iz notranjih `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` in povpraševanja dolžine; `drive_budget` vrne `DriveStat { polled, has_more }`. Fiksno obliko opisujejo konstante `L1_RING_CAP`, `LIFO_STREAK_MAX` in `COOP_BUDGET`.

`spawn_local` in `try_spawn_local` ustvarita nalogi v trenutno vstopanem kontekstu; `yield_now` enkrat predaja in razporeditev preda koncu FIFO. `RawTask` ponuja razporejanje, preklic, prebujenje in povezovanje na ravni naloge; `TaskSched` je pogodba razporejevalca, ki jo naloga nosi; `TaskHdr` je fiksna 56-bytna glava naloge; `current_owner_id` vrne številko lastnika trenutne niti.

Naloga, ki čaka `JoinHandle<T>`, se ob obveščanju o dokončanju uvrsti na koncu FIFO namesto v slot za zadnje prebujenje: sestavne naloge, pravočasi dokončane, običajno končajo v istem krogu; izvedba združevalke prve bi jo samo znova zablokirala. `JoinHandle<T>` izpolni `Future<Output = ExecResult<T>>`; pod `std` je ta vzdevek `io::Result<T>`, na goli plošci pa `hio_trait::IoResult<T>` brez dodeljevanja; ponuja `is_finished`, `cancel`, `detach` in `abort`. `JoinResultExt` na rezultatu ponuja `exec_error`, `is_cancelled`, `is_panicked` in `unwrap_or_cancel`, s čimer omogoča ločeno obravnavo preklica in panike.

### Časovno merjenje

`TimerWheel` je štiriraveno bitno koleso časa; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` pokrijo namestitev, odjavo, napredovanje in povpraševanje; `SLOT_CNT`, `WHEEL_SPAN` in `NS_PER_TICK` opisujejo fiksne sloge in privzeto ločljivost; `tick_ns` in `span_ns` poročata o tekoči ločljivosti in najdaljšem predstavljivem času. `WHEEL_SPAN` vedno šteje v korakih (2²⁴ utripov), zato velja `span_ns = WHEEL_SPAN × tick_ns`: privzeto 1 ms ustreza cca 4,7 ur, 250 µs cca 70 min, 125 µs cca 35 min.

`sleep` in `sleep_until` vrneta `Sleep` z vgrajenim `TimerNode`, brez dodeljevanja pomnilnika; vozlišče se inicializira na mestu ob prvem poliranju, zato `Timeout`, katerega notranji future je že pripravljen in se nikoli ne polira, zapiše le opis roka brez gradnje vozlišča; `node` pred prvim poliranjem vrne `None`. `timeout` in `timeout_at` vrneta `Timeout<F>`, potek roka poroča `Elapsed`; `interval` vrne `Interval`, `tick` napreduje po obdobjih in preskoči zamašene utripe. `Deadline` sprejme `Instant` (samo `std`) ali odčitek v nano-sekundah.

`register_reclaim`, `try_register_reclaim` in `unregister_reclaim` upravlja 1 Hz povratne funkcije za ponovno pridobivanje v kontekstu, obdobje znaša `RECLAIM_INTERVAL_NS`, registracija vrne `ReclaimId` z generacijo; `TimerStat { fired, reclaimed }` poroča o številu vozlišč, sproženih v enem koraku naprej, in številu izvedenih povratnih funkcij.

`WeakReclaim<T>` zniža `Rc<T>` na šibko referenco in jo registrira, ritem ponovnega pridobivanja ne podaljša življenjske dobe lastnika: vsak utrip poskusi posodobitev le enkrat, ko je lastnik sproščen, postane ničelna operacija, `is_alive` in `has_reclaim` povrneta `false`, prosti cikel se na podlagi tega neomejeno ustavi. `new` zavije lastnika, `is_alive` neposredno preveri življenjski status.

### Bazen za blokiranje

Blokirajoči povrtinec v celoti leži pod lastnostjo `std`. `BlockingPool` prvi delavski nit ustvari šele ob prvem `spawn`; niti, ki prazno čakajo dlje od `idle_timeout`, same od sebe odstopijo.

- `new(cfg)` in `with_wake(cfg, wake)`: ustvarita bazen po konfiguraciji, slednja prinaša vir zbuditve cikla.
- `spawn`: odda zaprto funkcijo in vrne `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: opazuje števec ali zapre bazen.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: privzeta omejitev `DEFAULT_MAX_THREAD`, privzet prazen čas `DEFAULT_IDLE_TIMEOUT`; `worker_init` je kljuka, ki jo vsak delavski nit izvede enkrat pred prvo nalogo, privzeto ni opozicije; platforma z njo lahko nastavi vezanje na jedro za učinkovitost oz. ozadjski QoS.
- `BlockingHandle` ureali `Future<Output = io::Result<R>>`, ponuja `is_finished`, `cancel` in `abort`; odvržen ročaj prekliče nalog.
- `spawn_blocking` in `try_spawn_blocking`: oddata zaprto funkcijo v trenutno vstopljeni kontekst.

### Prekjedrsko budenje in napake

`WakeDrainQueue` je nabiralnica za kupone na strani lastniške niti, `set_remote_wake` namesti vir zbuditve cikla; `WakeReturn` je ročaj proizvajalca, prepuščen oddaljeni niti.

Prejemni predal vsakega jedrskega konteksta se v registerku fragmentov prijavi po lastniški niti in številki konteksta; nalog po številki najde proizvajalski ročaj šele, ko se listek vrne. Prejemni predal se odjavi šele ob zapiranju; zamudni listki pošiljatelj sprosti na mestu.

`ExecError` loči preklic naloge, paniko naloge, manjkajoč izvajalec in zaprt izvajalec; pod `std` se pretvori v `std::io::Error`, na goli plošci pa v `hio_trait::IoError`, s konkretnim vzrokom, kodiranim v polju izvirnega sistema kode; `JoinResultExt` zato še vedno loči preklic od panike. `TaskWakeRef` ostane 8-bytna ročaj brez atomskih ukazov, `TaskHdr` ostane 56-bytna; oboje pritrdi `assert_size!` v času prevajanja.

## Podrobnosti o oceni zmogljivosti

${ ./bench/detail.md }
