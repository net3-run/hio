# hio_exec

Hio ni kiini cha utelewaji wa kiini-mo. Thredi moja ya mfumo wa operesheni inashika kiini cha utekelezaji kimoja; kazi, kaula ya tayari, gurudumu la muda na puli ya kukangwa zote ziko mamlaka ya thredi hiyo; njia ngumu ya utelewaji haiweki vifunguo, na haitumi amri za atomiki.

Inatoa vichungu vitatu kwa ngazi za juu: kutengeneza na kusema jukumu, kusema jukumu kwa kufuata muda wa mwisho, na kumpa thread za nje ya kiini vitendo vya ukandamizaji. Matukio ya kumaliza yanatuma na drivua ya kuita; hivyo kiini kimoja hiki kinaweza kuendesha juu ya drivua halisi ya jukumu pamoja na kizuizi cha ukarimu cha kumbukumbu.

## Uchunguzi wa Utendaji

${ ./bench.md }

## Sifa Kuu

- Mchakato wa marejeo wenye upendeleo: kichwa cha jukumu cha baibaiti 56 kinatumia mchakato wa kawaida katika thread ya mwenendo; wale tu wanakopwa wakii wa kusema wanaendelea na kuingia na kufuata; kusema ndani, kukopwa na kutoa ni maandishi ya kawaida.
- Nafasi za kazi za kurasa：aina tano za ukubwa kutoka 128 hadi 2048 baiti zinakotwa kutoka kurasa za 16 KiB kwa usawazisho wa 16 baiti; kiini kimoja kinahifadhi mabaka yaliyotolewa, na njia ngumu za kuzalisha na kumaliza zisitumi amri za atomiki, anwani haibadiliki wakati kazi hai; kama mabaka yote ya kurasa kamili yamerudishiwa, kurasa husafirishwa moja kwa moja kwa msambaji wa jumla, na aina ya ukubwa isiyoatumika kwa pindi moja la 1 Hz pia hurejesha mabaka ya hifadhi hadi kurasa, hivyo viini vilivyodumu havishiki kumbukumbu kwa muda mrefu. future zinahitaji usawazisho zaidi ya 16 baiti zinarudi kwenye uwepo wa heap tofauti.
- Awamu ya msingi bila atomiki：msamahi wa future ya msingi ya `block_on` unaweka idadi ya marejeleo na alama ya awamu kwenye seli za kawaida za thredi ya mwenyekiti; awamu ya ndani, nuru na kutoa nafasi hazitumii amri za atomiki; msamahi unayonurushwa kwenye thredi nyingine pekee ndiyo unaboreshwa kuwa marejeleo imara na kuhudumisha mzunguko kupitia sehemu za atomiki. Awamu inayopitia viini inatoka kupitia nafasi moja ya kukamata bila funguo, sio tena kuweka funguo kwa awamu zote; wakati ishara ya kufunga, inasubiri kwanza ishara za kupitia viini zilizoko zikamatisha, kisha marejeleo ya ndani bado yako yakabadilishwe kuwa idadi ya marejeleo imara, na msamahi uliosalia unakusanywa na thredi ya mwisho iliyozitoka.
- Mzunguko wa kuingia mara moja：mtekelezaji kwa kila zunguko hufanya kuingia kwa mazingira mara moja; tikiti za awamu, kusongeza muda na kuanzisha kazi zinarejea kutumia hali moja ya kuingia; zungumo lisilo na timer linaangalia saa kwa lazima kwa pindi la zungumo 64 ili kukusanya saa, na mzunguko wa kutulia au wa ndani tu usitumie saa kila zungumo.
- Kuzunguka lenyewe inayoongozwa na awamu ya mbali：budjeti ya kupumzika inasimuliwa kuwa `SHORT_SPIN_CNT` tu kwa wakati tikiti ilipita kiini kisha kurudi, au future ya msingi inaona awamu ya mbali; kuzunguka kila mara kama hakiipati kazi hupunguzwa nusu. Mzunguko wa I/O wa kiini-mo hivyo hautumii kuzunguka kabla ya kusubiri kati ya kiume, na wakati mtengeneza wa mbali anaporuka, unashikilia awamu inayofuata.
- Kazi haziwezi marejeleo：kazi iliyotokana na mazingira ya kiini inaandika tu namba ya mazingira, kiashiria cha sanduku la kupokea na kizazi; kuzalisha na kutengwa kila moja hupunguza idadi ya marejeleo. Tikiti ya kupitia viini inashuka moja kwa moja kwenye sanduku hilo la kupokea, ikichakata sarufi ya jumla tena. Sanduku la kupokea linarejea kutumwa kwa kizazi, tikiti zilizopita zinarudishwa kwa mtangazi, hivyo msamahi uliosalia hawakiubali kwenye mazingira mapya.
- Wila ya kuthibiti isiyo na utumwaji: mzunguko thabiti wa KB 2 unashikilia kumbukumbu ya L1; kuna nafasi moja ya kusema wa karibuni na mnyororo wa kuongezeka unaoingiliza sehemu za kichwa cha jukumu. Baada ya mawimbi makubwa kugauza, wila hupunguka hadi kiasi thabiti.
- Udaifishaji kwa muda thabiti: wili wa muda wenye mchoro wa vifaa wa viwango vinne vya nafasi 64 unalishia 4 KB, muda wa mwisho hupangiwa kwa kuzungusha mchoro na kuhesabu sifuri za mwisho mara moja, nafasi tupu zote hazipitilizi; pia kuna `TimerSlot` huru inayoweza kurejeshwa mahallile na kughairiwa. `with_tick_ns` inaweza kubadilisha kipimo kuwa 250 µs au 500 µs, mpangilio wa viwango vinne vya nafasi 64 na matumizi ya 4 KB haviathiriki, muda wa jumla unaoonekana hupungua kwa kipimo; muda wa mwisho chini ya kipimo unapita njia ya haraka ya nanosekundi sahihi, ukiruhusiwa muda usisimame, wakati wa kushangana viwango, mfululizo wote wa muda umeisha hupandikishwa upya kwa kikundi, ndani ya nafasi moja FIFO inahifadhiwa. Ughairi kwa kikundi unafanyika mara moja baada ya kuondoa thamani ndogo zilizopo, kudhalilisha upya kwa kila moja.
- Saa ya ukuta na kichwa cha kufungua baada ya kufunguliwa: `now_ns` / `now_ms` hujifunza saa ya monotoniki iliyohifadhiwa kwenye kumbukumbu ya msimamizi wa kila zamu, `wall_clock_us` / `wall_clock_ms` hufanya usahihi wa kuanzisha baadaye ili kuingiza matokeo ya `clock_gettime` mara nyingi; `register_wake_hook` inaruhusu mkusanyiko wa mawasiliano au mashine ya hali kurejista mwitikio wa gharama ndogo baada ya kurejea kutoka kufungua kiini.
- Usimamizi kwa vikundi vya uzito: kikundi cha usimamizi msaidizi huchaguliwa kwa wakati wa utendaji wa wumba uliopunguzwa zaidi, ubadilishaji wa sehemu sasa unatumia kinyume cha namba ya decimal zilizohesabiwa mbele, kuzidisha na kujumlisha mara moja na kusogeza kulia mara moja inatosha kufanya hesabu, hakuna mgawanyo wa namba kamili tena; kila uchunguzi hufanya hesabu kulingana na tofauti ya saa ya ukuta, hesabu ya mara moja inapinga kipande cha ushirikiano kama kiwango cha juu, wakati kiti cha kiini kinapodhihirishwa na mfumo wa operesheni hakuwezi kuhesabiwa kwenye kikundi kilichodhihirishwa; uimara wa kweli ndani ya poll pia unahesabiwa kipande kimoja tu, kwa sababu tayari imehijiri kiini kamili, kazi iliyosimama inapaswa kuwasilishwa kwa pwili ya kusimama; kiini kilichotumwa kikundi cha msaada kinakosa kabisa urejeshaji wa upumzisho.
- Kukusanya kumbukumbu tupu：hook ya kukusanya ya 1 Hz inasonga pamoja na mzunguko; jipya la nafasi, puli ya mifumo au driver zina uwezo wa kurudisha kumbukumbu ya kimwili tupu, bila kazi maalum ya timer; hooks zinasimama kwenye jipya la nzito la nafasi lenye mizizi, kufuta na kuhakiki uhai zote ni muda thabiti, mshikamano wa pindi hurejea kutumia buffer ile ile, wakati wa utulivu haitengenezi tena; aina tupu za nafasi za kazi ziko kwenye pindi hii, na wakati pekee kama kuna mabaka ya hifadhi halisi, muda wa kukusanya unaofuata unakamilika kwa kiwango cha kupumzika.
- Anza polepole puli ya kukangwa：kazi ya kukangwa ya kwanza ndiyo huunda thredi ya kazi, baada ya kupita muda wa kutu thredi hujitoa; kiini chisichotumia uwezo wa kukangwa hakina thredi zilizobaki; matokeo yanarudishwa kupitia njia ya thamani moja bila funguo, upokeaji anapopima hufanya bila funguo, ukaghirizi na kufunga puli zote zikabadilishwa kwa kosa wazi.
- Kupunguzwa kwa mpangilio: kitekelezaji hufunga kwanza kusema mizizi, kisha hutenga majukumu yanayotumika, haifai gurudumu la muda, huunganisha thread za kazi, na hupunguzia drivua kwa mwisho; kisio cha kufuata hushika tu ishara zilizo punguzwa.
- Mnyingina wa `no_std` + `alloc`：sifa ya msingi ya `std` inatoa saa ya mfumo, puli ya thredi za kukangwa na kubadilisha kosa la kitabu cha msingi; baada ya kuzima sifa ya msingi, kiume cha utelewaji, gurudumu la muda na sanduku la tikiti la kupokea vinafungwa kikamilifu, hali ya ndani sasa inabeba kupitia kifaa kinachojumuisha nafasi; mifumo ya bare-metal inaweza kutumia `register_bare_tls_hook` kuwasilisha callback ya “namba ya kiini ya sasa + kiashiria cha nafasi kwa kila kiini”, baada ya kutokuwa na kile kilichowasilishwa, inashuka kwenye nafasi thabiti ya kimwili ya kiini 0.

## Mpangilio wa faili

- `src/lib.rs`: muhtasari wa kiwango cha paki na usafirishaji wa intafesi ya umma.
- `src/task/`: kichwa cha kazi, kiasi cha marejeleo zilizopunguzwa, mashine ya hali na mshambulizi wa kazi ya asili.
- `src/slab.rs`: hifadhi ya nafasi za kazi kwa kiwango cha ukubwa kwa kila kiini, vipunguza vya kurukuba 16 KiB na marejeshi ya kiwango cha kurukuba.
- `src/tls.rs`: nafasi sawa ya hali ya ndani ya kiini, eneo la kiti la mwenyeji na kutekeleza nafasi ya mwinara.
- `src/cold_mutex.rs`: ukingano wa njia baridi: `Mutex` ya mwenyeji au kitufe cha mzunguko cha baiti moja ya mwinara.
- `src/portable.rs`: mlinganyo wa msongo, kusitisha kwa kiasi cha marejeleo kinachozidisha na kurejea kwa kutoa.
- `src/waker.rs`: jedwali la kufungua kwa njia mbili, kifungu cha kufungua kinachotumwa na sanduku la barua za kufungua zinazoelekeza kati ya viini.
- `src/queue/`: mzunguko wa uandishaji tayari, mfululuo wa kufukia, bajeti ya ushirikiano na muktadha wa kiini.
- `src/timer/`: wili wa muda, misingi ya kupumzika na muda wa kufikika, upanga wa muda na kichwa cha marejeshi.
- `src/blocking.rs`: pwili ya vitufe vinavyosimama vinavyotengenezwa kama inavyohitajika na vinavyotoka ukisimama (tatu `std` tu).
- `src/exec/`: mzunguko wa msimamizi, saa ya mfumo na mpangilio wa kufunga.
- `src/join.rs`: mshambulizi wa kuunganisha kazi na kuongezeka kwa matokeo.
- `src/comb.rs`: `join`, `try_join`, `select` na `Either` bila kukodisha.
- `src/error.rs`: sababu ya kushindwa kwa kazi.
- `examples/exec_loop.rs`: muonkoo kamili: kazi zinazozalishwa, kutoa, upanga wa muda, kusimama na usafishaji wa wakati wa kufunga.

## Matumizi na Vifungo

```rust
//! Inendesha `Executor` kwenye backend ya mock thabiti: kuzalisha kazi,
//! kutoa nafasi kwa ushirikiano, kusubiri sleep, interval na timeout, kutumwa nje
//! kizushi cha kukangwa, kuweka hook ya ukusanyaji wa 1 Hz, na kuonyesha wakati mtoaji unapotoweka
//! kazi ya mandhari zikaghairiwa.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Kuhesabu mara ambazo pindi za ukusanyaji zimepokelewa.
struct TickHook {
  /// Idadi ya pindi zilizopokelewa.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Kukuweka alama wakati future inayoihusisha inapopuawa.
struct DropProbe {
  /// Alama iliyojumuishwa na thredi kuu.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Thamani ya mifano zilizokusanywa.
struct Summary {
  /// Matokeo ya kazi iliyozalishwa, yanayosemwa kwa `JoinResultExt`.
  joined: u32,
  /// Matokeo ya kazi iliyozalishwa kupitia kiingilio huru.
  nested: u32,
  /// Matokeo ya kizushi cha kukangwa kilichotumwa nje.
  offloaded: u32,
  /// Idadi ya pindi za ukusanyaji zilizopokelewa wakati future ya msingi inasinzika.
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
    // Kazi iliyozalishwa hutoa nafasi mara tatu kabla ya kutoa thamani.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Kiingilio huru kinashikilia mazingira ambayo thredi hii imeingia.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Kizushi cha kukangwa kinaendeshwa nje ya kiini, na katoa matokeo kupitia mzunguko.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Pindi moja kwa kila mzunguko, zilizotolewa na gurudumu la muda la 4 KB moja.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // sleep ya ndani inazidi muda wa mwisho, hivyo mpinzano unashindwa kwa muda kwanza.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Kazi iliyoghairi huibainisha kughairi badala ya kurudisha thamani.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Baada ya saa ya simbio kuzidi nafasi moja, hook ya 1 Hz hufanyika.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Kazi ya mandhani inasimama hapa; kupuawa mtoaji kighairi.
    // Probe imezuiliwa na future, hivyo kazi isiyopimwa bado itapua.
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

Mfano kamili umeriacho kwenye `examples/exec_loop.rs`, unafanya kazi juu ya kizuizi cha ukarimu cha kumbukumbu.

## Vifungo

### Kitekelezaji

`Executor<D, C = SystemClock>` ni alama ya `ExecutorWithClock<D, C>` chini ya `std`, ikiunganisha mazingira ya kiini kimoja na driver mmoja; bare-metal hauna saa ya mfumo, hivyo `Executor<D, C>` lazima ibainishe aina ya saa. Muundo mmoja wa jenareiki unabeba jenga mbili pamoja, mzunguko na mpangilio wa kufunga vinakandwa mara moja tu.

- `new`, `with_driver_clock`, `with_clock`：kujenga kwa saa ya mfumo, saa ya driver yenyewe au saa yoyote; `new` inapatikana chini ya `std` pekee.
- `driver`, `ctx`, `local_wake`, `enter`: kupata drivua, muktadha wa kiini, mfungo wa kusema mzunguko, au kuingia muktadhani.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`：kuzalisha kazi, kutuma kizushi cha kukangwa, kuweka muundo wake kabla ya puli kuundwa; viwili vya mwisho vipo chini ya `std` pekee.
- `set_poll_budget`, `poll_budget`：kuweka au kusoma budjeti ya kupima; `PollBudget` inabainisha bahira ya kazi za ushirikiano na bahira ya kupima kwa shughuli ya user, `from_mode` huanzisha `PollMode::BusyPoll` kwenye dirisha la kuzunguka lisilozidi 50 µs, na mbinu nyingine za kusubiri zinahifadhi bahira ya kumbusho.
- `register_reclaim`, `unregister_reclaim`: kuongeza au kuondoa nguzi ya urejeleshi ya Hz 1.
- `block_on`：kuendesha future ya msingi. Kila zungumo kwanza husafisha tikiti za kupitia viini, kusongeza gurudumu la muda na pindi ya ukusanyaji, na kutekeleza zungumo la bahira ya ushirikiano; njia ya kasi ya kiini-mo inasonga moja kwa moja zungumo linalofuata kama jumla ya ndani, tikiti zilizosubiriwa au awamu ya msingi bado zina kazi, na inasubiri tu zote tatu zikiwa tupu. Ikiwa hakuna timer na driver `has_dirty_reclaim()` inatoa uongo, `None` hupelekwa ili kukanga bila kikomo, vinginevyo inasubiri kwa kikomo kulingana na muda wa mwisho uliofanyika karibu. Hukumu ya kupata jumla tupu ya ndani inasoma tu idadi ya urefu, hautabiri mzunguko wa tayari. Zungumo la gurudumu la muda lisilo na muda wa mwisho, lisilo na hook ya ukusanyaji na driver isiyobaki na uchafu linaacha kusoma saa, takwimu inasimama sehemu ambayo ilisongea mara ya mwisho; vifuniko vya uwiano na mizunguko ya mzunguko vilivyoongezwa baadaye kwanza hubadilisha takwimu hiyo kwa saa, kisha vikatiliwa kama muda wa mutamaduni. Kuingia upya kwenye future inayoendesha yenyewe hutoa kosa moja kwa moja.
- Tendea `Clock` na `LocalSpawn`; kutengwa kufunga ishara, kufuta kazi, kujumisha mithiti ya kazi na kutoa driver kwa mpangilio thabiti.

`SystemClock` inatumia `Instant` kama asili, takwimu ni nanosekunde za monotone, zikitolea muda wa hushusho wa mfumo, na inapatikana chini ya `std` pekee. Kwenye bare-metal, mtaka huleta `Clock` yake yenyewe kupitia `with_clock`.

### Muktadha wa Kiini na Majukumu

`CoreContext` hushika wila ya kuthibiti, kundi la majukumu yanayotumika, gurudumu la muda, sanduku ya kuleta ya tikiti za kiini nyingine na pwani ya ukandamizaji.

- `new`, `with_now_ns`: kutengeneza kutoka sifuri au chaguo iliyopewa.
- `enter`: kuingia muktadhani hadi kizuizi kipungue; `spawn` hutengeneza jukumu.
- `drive_budget`, `drive_until_idle`, `drain_remote`: kufanya mzunguko wa bajeti ya ushirikiano, kumwaga hadi ukungu, au kutumia tikiti za nje tu.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`：kusonga na kuhoja mstari wa muda; `next_deadline_ns` husoma hifadhi inayobadilishwa kila wakati wa kuunganisha, kughairi na kusonga, na uhoji wenyewe hauambii gurudumu la muda.
- `next_slab_reclaim_ns`：pindi ya 1 Hz inayofuata ya ukusanyaji wa nafasi za kazi tupu, inarudishwa tu wakati kuna mabaka ya hifadhi.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` zipo chini ya `std` tu.

Kifurushi cha uandishaji tayari hunasishwa na `CoreContext::drive_budget` na `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` na `clear` ni siri za mpangilio ndani ya crate. `drive_budget` inarudisha `DriveStat { polled, has_more }`. `COOP_BUDGET` ni bajeti ya ushirikiano ya umma; uwezo wa mzunguko, kiwango cha juu cha LIFO ya mfululuo na umbo thabiti ni takamari za mpangilio ndani ya crate, hazijaitwa nje.

`spawn_local` na `try_spawn_local` kuzalisha kazi kwenye mazingira ambayo imeingia sasa, `yield_now` hutoa nafasi mara moja na kupeleka upya upangaji kwenye ukingo wa FIFO. `RawTask` inatoa utelewaji wa ngeli ya kazi, kughairi, kuumizisha na kuunganisha; `TaskSched` ni muamala wa mteulezi unaobeba na kazi, `TaskHdr` ni kichwa cha kazi cha baiti 56 lisilobadilika, `current_owner_id` inarudisha namba ya mwenyekiti wa thredi ya sasa.

Kazi ya kuunganisha inayosubiri `JoinHandle<T>` inaandikwa kwenye ukingo wa FIFO na taarifa ya kumalizia badala ya nafasi ya awamu ya karibu: kazi za ngeli ile ile zilizokamilika karibu huwa zikimaliza kwenye zungumo hilo, kuanza kazi ya kutangaza kwanza ingewezeka kufunga tena. `JoinHandle<T>` inategemea `Future<Output = ExecResult<T>>`, chini ya `std` alama hiyo ni `io::Result<T>`, chini ya bare-metal ni `hio_trait::IoResult<T>` isiyoategemea uwepo; inatoa `is_finished`, `cancel`, `detach` na `abort`. `JoinResultExt` kwenye matokeo inatoa `exec_error`, `is_cancelled`, `is_panicked` na `unwrap_or_cancel`, ikiruhusu kughairi na panic kufarukizwa.

### Muda

`TimerWheel` ni wili wa muda wenye mchoro wa vifaa wa viwango vinne, `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` huwasi kuweka, kughairi, kusonga na kuuliza; `SLOT_CNT` na `WHEEL_SPAN` ni takamari za mpangilio ndani ya crate, `NS_PER_TICK` ni kipimo ch-msingi cha umma, `NS_PER_TICK_NZ` ni umbo la `NonZeroU64` linalotumika na kitengenezi cha kipimo; `tick_ns` na `span_ns` huripoti kipimo cha uendeshaji na muda mrefu zaidi unaoonekana. `WHEEL_SPAN` daima hupimwa kwa vipimo (2²⁴ mizunguko), kwa hiyo `span_ns = WHEEL_SPAN × tick_ns`: chaguo-msingi 1 ms takriban 4.7 saa, 250 µs takriban dakika 70, 125 µs takriban dakika 35.

`sleep` na `sleep_until` hurudisha `Sleep` yenye `TimerNode`, hakiwezi kujenga kumbukumbu; node hufungwa mahali pale mara ya kwanza ya kupima, hivyo future ya ndani tayari, `Timeout` isipimwe kamwe inaandika tu muundo wa muda wa mwisho, haujengi node, `node` inarudisha `None` kabla ya kupima mara ya kwanza. `timeout` na `timeout_at` hurudisha `Timeout<F>`, kuzidi muda huripoti `Elapsed`；`interval` hurudisha `Interval`，`tick` husonga kwa mzunguko na kutoroka pindi zilizopita. `Deadline` inakubali `Instant`（kwa `std` pekee） au takwimu ya nanosekunde.

`register_reclaim`, `try_register_reclaim` na `unregister_reclaim` husimamia kichwa cha marejeshi cha 1 Hz cha muktadha unaoinuliwa, kipindi ni `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` huripoti idadi ya nodi zilizoshawishiwa na idadi ya michwa iliyofanyika katika usongo mmoja. Usajili unawaka muktadha unaoinuliwa wakati wa kurudia au muktadha ulioungwa neno la `Executor`/`CoreContext`, `ReclaimId` inayarudishi inarekodi muktadha wa mnajili na kiufungo cha nafasi yenye kizazi, na ni `!Send`: naimba huangalisha mnajili tu, bila kulinganisha na muktadha uliowaki hivi sasa, baada ya mnajili kufutwa inarudisha `false`.

`WeakReclaim<T>` hupunguza `Rc<T>` kuwa rejea dhaifu kisha kuwasilisha, mapigo ya kurejesha hayazidi muda wa mwenyekiti: kila mapigo inajaribu kufanya ya juu mara moja tu, mwenyekiti ametoshelezwa wacha inakuwa utenda sifa, `is_alive` na `has_reclaim` zote zinarudisha `false`, mzunguko usiostawi unamuamini bila mwisho kwa sababu hii. `new` huwaacha mwenyekiti, `is_alive` inahakiki maisha moja kwa moja.

### Pwani ya Ukandamizaji

Puli ya kukangwa kote iko chini ya sifa ya `std`. `BlockingPool` inounda thredi ya kazi ya kwanza mara ya kwanza ya `spawn`, na thredi inayotulia zaidi ya `idle_timeout` hutokaa yenyewe.

- `new(cfg)`, `with_wake(cfg, wake)`: inunda mfululizo kwa muundo, hii inahusisha chanzo cha kumtuma mzunguko.
- `spawn`: kuwasilisha kifungo na kurudi `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: kutazama hesabu au kufunga pwani.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`：kiwango cha msingi `DEFAULT_MAX_THREAD`，kutulia cha msingi `DEFAULT_IDLE_TIMEOUT`；`worker_init` ni hook ambayo kila thredi ya kazi hufanya mara moja kabla ya kazi yake ya kwanza，kwa msingi haiwezi kufanya kitu，mifumo inaweza kuitumia kuweka mawiano ya kiini cha uwezo wa nishati au QoS ya mandhari.
- `BlockingHandle` inatekeleza `Future<Output = io::Result<R>>`, inatoa `is_finished`, `cancel` na `abort`; kupoteza mfungo ni kufuta jukumu.
- `spawn_blocking` na `try_spawn_blocking`: kuwasilisha kifungo kwa muktadha ulioingiliwa sasa.

### Kusema Kati ya Viini na Makosa

`WakeDrainQueue` ni sanduku ya ratiba upande wa ugari wa mwenyekiti, `set_remote_wake` inaweka chanzo cha kumtuma mzunguko; `WakeReturn` ni mshika wa mmtengenezi unaoendeshwa kwenye ugari wa mbali.

Barua za kati ya viini zinawaka moja kwa moja kwenye kielekezo cha sanduku la barua la kumbukumbu ya kazi, bila kupita chati yoyote ya usajili au kufunga; sanduku la barua linaondolewa kwa kizazi, barua zenye kizazi kislilo sawa zinarudishwa kwa mtumia kama zilizopo, kwa hiyo kifungu cha kufungua kinalichofika uoni hakutandika muktadha mpya; wakati muktadha unafutwa sanduku la barua linarudi pwili ya kutozwa ndani ya mchakato, sio naimba.

`ExecError` inatofautisha kughairiwa kwa kazi, panic ya kazi, kutokuwemo mtoaji na mtoaji amefungwa；chini ya `std` hubadilishwa kuwa `std::io::Error`，chini ya bare-metal hubadilishwa kuwa `hio_trait::IoError`，na sababu maalum hukodiwa kwenye ukingo wa msingi wa nambari ya mfumo，`JoinResultExt` hivyo bado inaweza kutofautisha kughairi na panic. `TaskWakeRef` hubaki kama kiashiria cha baiti 8 cha atomiki-sifuri，`TaskHdr` hubaki baiti 56，viwili vimekandamizwa na `assert_size!` wakati wa compilation.

## Maelezo ya Uchunguzi wa Utendaji

${ ./bench/detail.md }
