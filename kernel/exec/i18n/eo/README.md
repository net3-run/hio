# hio_exec

La unukerna skedule nukleo de hio. Unu opersistemo-nito ekskluzive okupas unu ekzekan kernon; taskoj, preta vico, horlora rondo kaj bloka poŝo ĉiuj apartenas al tiu nito; la skedule varmvojo ne ŝlosas kaj ne elsendas atomajn instrukciojn.

Ĝi al la supraj tavoloj ofertas tri aĵojn: krei kaj veki taskon, veki taskon laŭ finlimo, kaj doni blokegojn al filoj ekster la kerno. Finaĵojn transdonas la pilotilo de la vokanto, do la sama kerno povas functioni super realeca platforma pilotilo aŭ super nur-memora determinisma testa malantaŭaĵo.

## Rendimeco-avaluo

${ ./bench.md }

## Ecaj trajtoj

- Devigita referenc-nombro: la 56-bajta taska kapo uzas normalan nombron en la posedanta filo; nur la transkernaj klonitaj vekiloj iras per la malproksima nombro, kaj lokaj vekoj, klonoj kaj elmetoj estas ordinaraj legoj kaj skriboj.
- Paĝita taska slabo: kvin dimensiaj klasoj de 128 ĝis 2048 bajtoj, laŭ 16-bajta kongruo el 16 KiB paĝoj; ĉiu kerno kaŝmemore tenas liberajn blokojn; la varmvojoj de derivado kaj fini ne elsendas atomajn instrukciojn; la adreso ne ŝanĝiĝas dum la taska ekzisto; kiam ĉiuj pag-blokoj estas resenditaj, la paĝo rekta resendas al la ĝenerala alogeto; dimensia klaso, kiu ne estas uzata dum kontinua 1 Hz takto, ankaŭ forigas siajn kaŝblokojn al la paĝo, do libera kerno ne longe tenas memoron. Futu, kies kongruo superas 16 bajtojn, falas al sendependa ŝta alogeto.
- Nula-atomia radikveko: la vekilo de la radik-futu `block_on` metas referencan nombron kaj vekbiton en la normalajn unuojn de la posedanto-nito; loka veko, kopiado kaj elmeto ne elsendas atomajn instrukciojn; nur vekiloj kopie al alia nito kuras al fortaj referencoj kaj per atomaj kampoj informas la cirkulon. Interkerna veko elsendiĝas per senŝlosa haka slabo, ne plu ŝlosas por ĉiu veko; ĉe fermosignalo, oni atendas la eliranton de en-voja interkerna signalo, tiam konvertas restaĝajn lokajn referencojn al fortaj referencaj nombroj; malfruaj vekiloj estas rekuperitaj de la lasta nito, kiu ilin elmetas.
- Unufoja ene-ĉirkaŭiro: la ekzekulo en ĉiu rondo faras nur unufojan kontaksan eniron; vekbiletoj, tempa antaŭenigo kaj taska premado reuzas la saman eni-staton; rondo sen timeroj laŭ 64-ronda takto laze proviziale kolektas la horloĝon; libera aŭ pure loka ĉirkaŭiro ne plu vokas la horloĝon ĉiurande.
- Malproksima-veka adaptiva spino: nur kiam biletoj vere interkernaj revenis, aŭ la radik-futu observas malproksiman vekon, la halt-budĝeto reagas al `SHORT_SPIN_CNT`; ĉiu spino sen laboro duoniĝas. Pure unukerna I/O ĉirkaŭiro do havas nulan spinon antaŭ kerna atendado, kaj kiam malproksima produktanto ekbrue, ĝi kaptas la tuj sekvan vekon.
- Taskoj ne tenas referencojn: taskoj derivitaj tra kerna kontakso registras nur kontaksan numeron, enirkestan indikilon kaj generacion; kreo kaj elmeto ĉiu malpli unu referencan nombron; interkernaj biletoj rekte falas en tiun enirkeston, ne plu taktas la ĝeneralan registrilon. La enirkesto reuziĝas laŭ generacioj; pasintaj biletoj revenas al la sendinto, do malfruaj vekiloj ne skribas en novan kontekson.
- Sen-alokiga preta vico: la 2 KB fiksa ringo loĝas en la L1-kunmemoro; plue ekzistas plej proksima vek-slokto kaj enmetema superflua ligita listo kiu reuzas taskajn kap-ambalaĵojn; post la pinto la vico revenas al fiksa okupado.
- Konstanttempa tempigado: kvar-nivela 64-fenda bildmapa tempo-ruelo okupas entute 4 KB; la sekvan limtempon oni petas unufoje per bildmapa rotacio kaj Konto de Finulaj Nuloj, ĉiuj malplenaj fendoj estas preterlasataj; aparte disponeblas sendependa `TimerSlot`, kiun oni povas surloke rearme kaj nuligi. `with_tick_ns` povas ŝanĝi la gradon al 250 µs aŭ 500 µs; la kvar-nivela 64-fenda aranĝo kaj la 4 KB-uzo restas senŝanĝaj, sed la maksimuma reprezentata daŭro de la tuta ruego mallongiĝas kun la grado. Subgradaj limtempoj iras tra la preciza nanosekunda rapidvojo; antaŭ ol la tempo alvenas, la ligita listo restas senŝanĝa; ĉe inter-nivela kaskado, la tuta listo de eksvalidiĝintaj elementoj estas amase redistribuata, dum en la sama fendo restas FIFO-ordo. Amasa nuligo postulas nur unu rekalkulon post forigo de la nuna minimumo, evitante unu-post-unuan reskenadon.
- Inerta murhorloĝo kaj vek-kromĉenetoj: `now_ns` / `now_ms` legas la monotonan horloĝon kaŝitan de la rultejanto ĉiumalse; `wall_clock_us` / `wall_clock_ms` uzas ineran kalibradon por eviti oftajn `clock_gettime`-sistemojn. `register_wake_hook` permesas al konektpiloj aŭ statmaŝinoj registri malpezajn revenajn kromĉenetojn post la reveno de la kerna vekiĝo, ŝlosita laŭ generacio.
- Pesita grupiga ordigado: helpaj ordigaj grupoj elektas laŭ la plej malalta skaluanta virtuala funkciotempo; la konvertado de kvotoj nun uzas antaŭkalkulitajn fikspunktajn inversojn — unu multipliko-adicio kaj unu dekstra ŝovo sufiĉas por fakturado, sen plia entjera divido. Ĉiu enketo fakturas laŭ la murhorloĝa diferenco; unuopa fakturado estas limigita de kunlabora tranĉo kiel supra limo. Tempo, dum kiu la kernon aŭ fadenon prenis la operaciumo, ne estas kalkulata al la prenita grupo. Eĉ vera blokado ene de `poll` kalkuliĝas kiel nur unu tranĉo, ĉar ĝi jam ekskluzive okupas la tutan kernon; blokaj taskoj devus esti transdonitaj al la blokada pila. Kerno, kiu neniam uzis helpajn grupojn, tute preterlasas la senokupan restarigon.
- Rekvizigo de libera memoro: 1-Hz rekvizigaj hookoj progresas laŭ la cirklo; slot-tabuloj, bufraj putoj aŭ ŝofiloj povas per tio redoni liberan fizikan memoron, sen neceso de dediĉitaj horlogaj taskoj; la hookoj estas konservataj en densa slot-tabulo kun generacioj, kaj maldonigo kaj vivokonstato ambaŭ estas konstanta-tempaj; la bato-instantbilo reuzas saman bufron, kaj en stabila funkcio ne plu okazas alokado; la liberaj grandeklasoj de la taska slot-tabulo ankaŭ pendas sur tiu bato, kaj nur kiam vere ekzistas kaŝmemoraj blokoj, la sekva rekviziga tempo estas enmetata en la restadan supron.
- La-ek bloka poŝo: la unua blok-tasko kreas la unuan laboran nitan; post libera templeteto la nito mem eliras; kerno, kiu ne uzas blok-ablecon, ne tenas restantajn niton; rezultoj revenas per senŝlosa unuvalora kanalo; atendantoj taktas sen ŝlosi; anulado kaj poŝ-fermo ambaŭ konvertiĝas al klaraj eraroj.
- Ordita fermaĵo: la ekzekanto unue fermas la radan vekon, poste nuligas aktivajn taskojn, malplenigas la tempo-radon, kunigas labor-filojn, kaj fine liberigas la pilotilon; malfrua veko trafos nur jam fermitan signalon.
- `no_std` + `alloc` duŝina: la defaŭta `std`-trajto provizas sisteman horloĝon, blokan nitan poŝon kaj norman-erara konverson; post malŝaltado de la defaŭta trajto, la skedule nukleo, horlora rondo kaj bileto-enirkesto plene kompiliĝas; lokaj statoj nun estas portitaj de unuigita slaba interfaco; nuda-maŝina platformoj povas per `register_bare_tls_hook` registri "nunan keron numeron + po-kerna slaba indikilon" kiel rekron, kaj sen registro falas al la enkonstruita statika slabo de kero 0.

## Dosieraj aranĝoj

- `src/lib.rs`: pakaĝa superrigardo kaj eksportado de publikaj interfacoj.
- `src/task/`: taskkapoj, ofsetaj referencnumeroj, statmaŝinoj kaj krudaj taskaj manĝiloj.
- `src/slab.rs`: per-kernaj kaŝmemoroj de taskfendoj laŭ grandecoklaso, 16 KiB-paĝaj fragmentoj kaj paĝ-nivela reakiro.
- `src/tls.rs`: unuigitaj fendoj por kern-lokalaj statoj, gastigaj faden-lokaj kaj krudaj fendoj, kaj iliaj revenaj kromĉenetoj.
- `src/cold_mutex.rs`: malvarm-voja reciproke ekskluzivo: gastiga `Mutex` aŭ kruda unu-bajta spinŝlosilo.
- `src/portable.rs`: panika kunfluo, ĉesigo pro trofluo de referencnumeraro kaj rezigno por retroiri.
- `src/waker.rs`: duvoja vek-tabeloj, pruntitaj vekantoj kaj interkernaj bileta ricevskatoloj.
- `src/queue/`: pretaj ringoj, troflua ligita listo, kunlabora buĝeto kaj kernaj kuntekstoj.
- `src/timer/`: tempo-rueloj, dormaj kaj tempolimitaj primitivoj, perioda tempigado kaj rekuperaj kromĉenetoj.
- `src/blocking.rs`: blokaj fadenaĵ-piloj kreataj laŭbezone kaj senokupaj foriroj (nur sub `std`).
- `src/exec/`：Ciklo de la ekzekutanto, sistema horloĝo kaj ordo de fermo.
- `src/join.rs`：Taskaj kunligaj pozoj kaj rezultaj etendoj.
- `src/comb.rs`：Nul-alkojaj `join`, `try_join`, `select` kaj `Either`.
- `src/error.rs`：Kialoj de taska fielo.
- `examples/exec_loop.rs`：Plena demonstrado: derivitaj taskoj, cedi, horloĝigado, bloko kaj purigo ĉe fermo.

## Uzado kaj interfacoj

```rust
//! Sur determinisma mock-movilo premadi unu `Executor`: derivi taskojn,
//! kooperativa cedi, atendi sleep, interval kaj timeout, senŝargi unu
//! blokan fermiton, monti 1 Hz rekuperan hakon, kaj demonstri ke dum la disfaro de la ekzekulo
//! fono-taskoj estas anulitaj.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Taktu la nombron de ricevitaj rekupertaktaj batoj.
struct TickHook {
  /// La nombro de ricevitaj batoj.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Kiam la futu, kiu tenas ĝin, estas ĵetita, meti flagon.
struct DropProbe {
  /// Flagto komuna kun la ĉefa nito.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonstrata kolektita valoro.
struct Summary {
  /// Eliro de derivita tasko, legata per `JoinResultExt`.
  joined: u32,
  /// Eliro de tasko derivita per libera eniro.
  nested: u32,
  /// Eliro de la senŝargita bloka fermito.
  offloaded: u32,
  /// La nombro de rekupertaktaj batoj ricevita dum la dormo de la radik-futu.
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
    // La derivita tasko cedis trifoje antaŭ ol eldoni valoron.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // La libera eniro indikas la kontekson, en kiu tiu nito eniris.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // La bloka fermito ekzekas ekster la kero kaj raportas la rezulton tra la ĉirkaŭiro.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Unu bato ĉu periodo, provizita de la sama 4 KB horlora rondo.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // La ena sleep superas la limtempon, do la kurado unue eksvalidas.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Anulita tasko raportas anulacon anstataŭ valoron.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Post kiam la simulita horloĝo pasas unu intervallon, la 1 Hz hako ekigas.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // La fona tasko haltas ĉi tie; ĵeti la ekzekulon anulos ĝin.
    // La sondilo estas kaptita de la futu; do nenitaktita tasko tamen ĵetos ĝin.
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

Plena demonstrado estas en `examples/exec_loop.rs`, egzekutata sur determinisma testa malantaŭaĵo.

## Interfacoj

### Ekzekanto

`Executor<D, C = SystemClock>` estas aliaso de `ExecutorWithClock<D, C>` sub `std`, kiu ligas unu nuklan kuntekston kun unu ŝofilo; nura maŝino ne havas sisteman horloĝon, do `Executor<D, C>` devas eksplicite doni la horloĝan tipon. Unu ĝenerika strukturo samtempe portas ambaŭ konstruojn, kaj la cirklo kaj ferma ordo estas skribitaj nur unufoje.

- `new`, `with_driver_clock`, `with_clock`: konstrui per sistema horloĝo, la propra horloĝo de la movilo aŭ arbitra horloĝo; `new` estas nur sub `std`.
- `driver`, `ctx`, `local_wake`, `enter`: preni pilotilon, kernan kontekston, cirklan vek-manipulon, aŭ eniri kontekston.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: derivi taskon, sendi blokan fermiton, agordi la poŝ-konfiguracion antaŭ ol la poŝo kreiĝas; la lastaj du estas nur sub `std`.
- `set_poll_budget`, `poll_budget`: instali aŭ legi la takto-budĝeton; `PollBudget` dividas kooperativan taskan budĝeton kaj uzanta-ŝatan okupit-takto-budĝeton; `from_mode` mapas `PollMode::BusyPoll` al spin-vindro ne superanta 50 µs, la restantaj atendstrategioj konservas interrupe-budĝeton.
- `register_reclaim`, `unregister_reclaim`: aldoni aŭ forigi 1 Hz-ajn rekvirajn hakilojn.
- `block_on`: radica future de la ŝofilo. Ĉiu rondo komence malplenigas la inter-nuklan bileton, antaŭeniras la tempo-radon kaj la rekvizan baton, kaj plenumas unu rondon de kooperacia buĵeto; la ununukla rapida vojo reiras al la sekva rondo ĉiam kiam la loka vico, atendaj biletoj aŭ la radikala vekiĝo ankoraŭ havas laboron, kaj atendas nur kiam ĉiuj tri estas malplenaj. Sen horloĝo kaj kiam la ŝofila `has_dirty_reclaim()` estas falsa, oni transdonas `None` por senfina blokado; alie limigita atendado laŭ la plej proksima finlimo. La loke malplena vico-kontrolo nur legas la longon, ne balancas la preta ringon. Rondo sen finlimo, sen rekvizigaj hookoj kaj kun ne-ŝuta ŝofilo saltas la horloĝ-lecton; la legado restas ĉe la lasta antaŭenigita pozicio; poste alŝovigitaj relative finlimoj kaj periodaj batoj unue friskas tiun lekadon per la horloĝo, poste interpretas ĝin kiel absolutan tempon. Reeniro ene de la future de sia propra ŝofilo donas rektan eraron.
- Realigas `Clock` kaj `LocalSpawn`; la destrukturo laŭ fiksa ordo fermas signalojn, nuligas taskojn, kunigas labor-filojn kaj liberigas la pilotilon.

`SystemClock` uzas `Instant` kiel originon, la legado estas monotona nanosekundoj, ekskludas sisteman dorm-tempon, estas nur sub `std`. Sur nuda maŝino, la vokanto enas sian propran `Clock` per `with_clock`.

### Kerna konteksto kaj taskoj

`CoreContext` enhavas preta vicon, aktivan taskan tabelon, tempo-radon, transkernan bileta enirkestion kaj blok-puton.

- `new`, `with_now_ns`: kreado de nulo aŭ de donita legado.
- `enter`: eniri la kontekston ĝis la garda destrukturo; `spawn` derivas taskon.
- `drive_budget`, `drive_until_idle`, `drain_remote`: egzekuti unu rondon de kunlabora buĝeto, egzekuti ĝis senuzato, aŭ nur trakti malproksimajn biletojn.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: antaŭenigi kaj taksi la tempolinio; `next_deadline_ns` legas la kaŝmemoron, kiu estas ĉiufoje reŝargata dum montado, reziliĝo kaj antaŭenigo; la takso mem ne prenas la horloran rondon.
- `next_slab_reclaim_ns`: la sekva 1 Hz rekuperta takto por taska slaba libera rekupero; nur kiam kaŝblokoj ekzistas ĝi revenas.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` ekzistas nur sub `std`.

La pretan vicon stiras `CoreContext::drive_budget` kaj `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` kaj `clear` estas internaj aranĝaj detaloj de la krateo. `drive_budget` redonas `DriveStat { polled, has_more }`. `COOP_BUDGET` estas la publika kunlabora buĝeto; la ringa kapacito, la LIFO-konsekva preno-supero kaj la fiksetaj formoj ĉiuj estas internaj aranĝaj konstantoj de la krateo, ne nomitaj de eksteraj uzantoj.

`spawn_local` kaj `try_spawn_local` derivas taskojn al la nune enita konteksto; `yield_now` cedis unufoje kaj transdonas la resurordon al la FIFO-flanko. `RawTask` provizas taskan nivelo-skeduladon, anulacon, vekadon kaj konekton; `TaskSched` estas la skeduler- kontrakto, kiun la tasko portas; `TaskHdr` estas fiksa 56-bajta taska kapo; `current_owner_id` revenas la posedantan numeron de la nuna nito.

Taskoj, kiuj atendas `JoinHandle<T>`, estas rangigitaj al la FIFO-flanko per fini-notico anstataŭ al la plej proksima vek-slabo: samnivele ĵus finitaj taskoj ĝenerale finiĝas en la sama rondo; ekzeki la kunsidiĝanto unue nur farus ĝin denove bloki. `JoinHandle<T>` implementas `Future<Output = ExecResult<T>>`; sub `std` tiu nomumo estas `io::Result<T>`, sur nuda maŝino ĝi estas alogeto-sendependa `hio_trait::IoResult<T>`; provizas `is_finished`, `cancel`, `detach` kaj `abort`. `JoinResultExt` sur la rezulto provizas `exec_error`, `is_cancelled`, `is_panicked` kaj `unwrap_or_cancel`, tiel ke anulaĵo kaj paniko povas esti diferencite traktataj.

### Horado

`TimerWheel` estas kvar-nivela bildmapa tempo-ruelo; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` kovras montadon, nuligon, antaŭenigon kaj demandadon. `SLOT_CNT` kaj `WHEEL_SPAN` estas internaj aranĝaj konstantoj de la krateo; `NS_PER_TICK` estas la publika defaŭlta grado, kaj `NS_PER_TICK_NZ` estas ĝia `NonZeroU64`-formo por gradkonstruantoj. `tick_ns` kaj `span_ns` raportas la rullan gradon kaj la maksimume reprezentan daŭron. `WHEEL_SPAN` ĉiam estas kalkulata en gradoj (2²⁣⁴ paŝoj), do `span_ns = WHEEL_SPAN × tick_ns`: defaŭlte 1 ms ≈ 4,7 horoj, 250 µs ≈ 70 minutoj, 125 µs ≈ 35 minutoj.

`sleep` kaj `sleep_until` revenas `Sleep` kun enmetita `TimerNode`, ne alogetas memoron; la nodo estas loko-iniciata ĉe la unua taktado, do `Timeout`, kies ena futu estas preta kaj neniam taktita, nur skribas la limtempan priskribo, ne konstruas nodon; `node` revenas `None` antaŭ la unua taktado. `timeout` kaj `timeout_at` revenas `Timeout<F>`, eksvalido raportas `Elapsed`; `interval` revenas `Interval`, `tick` antaŭenigas per periodo kaj superas stakitajn batojn. `Deadline` akceptas `Instant` (nur `std`) aŭ nanosekundan legadon.

`register_reclaim`, `try_register_reclaim` kaj `unregister_reclaim` administras la 1 Hz-ajn reprovizajn gancojn en la enirata kunteksto, kun periodo `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` raportas la nombron de atingitaj nodoj kaj la nombron de eksekutitaj gancoj dum unu antaŭenigo. La registado ekzistas en la kunteksto enirata ĉe la vokado aŭ en la per `Executor`/`CoreContext` nomita kunteksto; la revenanta `ReclaimId` registas la posedan kuntekston kaj la slotan ŝlosilon kun generacio, kaj estas `!Send`: anregistrado kontrolas nur la posedanton, sendepende de kiu kunteksto nun estas enirata; post detruo de la posedanto, ĝi revenas `false`.

`WeakReclaim<T>` maldemigas `Rc<T>` al malforta referenco antaŭ registrado; la rekolekta takto ne plilongigas la vivodaŭron de la posedanto: ĉiu takto provas alportiĝon nur unufoje; kiam la posedanto jam estas liberigita, ĝi iĝas nula operaco; `is_alive` kaj `has_reclaim` ambaŭ revenas `false`, kaj la libera ciklo do senlime parkiĝas. `new` enŝovas la posedanton, kaj `is_alive` rekte kontrolas vivstaton.

### Bloka puto

La bloka poŝo tute situas sub la `std`-trajto. `BlockingPool` kreas la unuan laboran nitan nur ĉe la unua `spawn`; niton, kiu estas libera super `idle_timeout`, mem eliras.

- `new(cfg)` kaj `with_wake(cfg, wake)`: kreas la poldon laŭ la agordo; la lasta alportas la ciklan vekfonton.
- `spawn`: submeti fermitan funkcion kaj doni `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observi nombrilojn aŭ fermi la puton.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: defaŭta supro `DEFAULT_MAX_THREAD`, defaŭta libera `DEFAULT_IDLE_TIMEOUT`; `worker_init` estas hako, kiun ĉiu labora nito ekzekas unufoje antaŭ la unua tasko; defaŭte sen ago; platformoj povas per ĝi agordi energian-efik-kernan ligadon aŭ fona QoS.
- `BlockingHandle` realigas `Future<Output = io::Result<R>>`, ofertante `is_finished`, `cancel` kaj `abort`; ĵeti la manipulon nuligas la taskon.
- `spawn_blocking` kaj `try_spawn_blocking`: submeti fermitajn funkciojn al la nuna enirita konteksto.

### Transkerna veko kaj eraroj

`WakeDrainQueue` estas la bileta ricevkesto ĉe la posedanta fadeno; `set_remote_wake` instalas la ciklan vekfonton; `WakeReturn` estas la produktanto-manuko transdonata al la fora fadeno.

Internuklaj biletoj rekte alvenas al la enirkesta ŝlosilo de la taska registro, sen iu registaro kaj sen ŝlosilo; la enirkesto estas reuzata laŭ generacioj, bileto kun malkongrua generacio estas reenvoyita al la sendanto, do malfruantaj vekiloj ne skribas en novan kuntekston; ĉe detruo de la kunteksto la enirkesto revenas al la proceza reuzpulo, anstataŭ ol esti anregistrita.

`ExecError` distingas taskan anulacon, taskan panikon, mankantantan ekzekulon kaj fermitan ekzekulon; sub `std` ĝi konvertiĝas al `std::io::Error`, sur nuda maŝino al `hio_trait::IoError`, kaj la specifan kaŭzon enkodas en la kruda sistemkoda kampo; `JoinResultExt` do kapable restas distingi anulaĵon de paniko. `TaskWakeRef` konservas 8-bajtajn nula-atomajn mandrojn, `TaskHdr` konservas 56 bajtojn; ambaŭ estas fiksataj per `assert_size!` kompiltempa.

## Rendimetaj Avaluadaj Detaloj

${ ./bench/detail.md }
