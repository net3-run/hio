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
- Usawazishaji wa muda thabiti：gurudumu la muda la ramani ya bit ngeli nne na nafasi 64 linatumia 4 KB kwa jumla; muda wa mwisho unaofuata hutolewa mara moja kupitia mzunguko wa bita na kuhesabu sifuri za mwisho, nafasi tupu zote zikikataliwa. `with_tick_ns` inaweza kubadilisha pindi kwenda 250 µs au 500 µs; mpangilio wa nafasi 64 ngeli nne na matumizi ya 4 KB hubaki sawa, kipindi kirefu kinachowezekana kwenye gurudumu kote kinasahaulika pindi inapopunguzwa; vifuniko vya chini ya pindi vinaenda njia ya haraka ya nanosekunde sahihi, hukishipotezi huchunguza mfumo usipobadilike, wakati wa kufuga ngeli mfumo mzima wa vifuniko vilivyofika hukusanywa upya kama kikundi, kwenye nafasi moja bado ikibaki FIFO. Ukaghirishi wa kundi hufanya upya wa hesabu mara moja tu baada ya kuondoa thamani ya chini ya sasa, ikikataa kuchimba upya kimoja kwa mmoja.
- Utelewaji wa kundi kwa uzito：kundi cha msaada cha utelewaji kinachaguliwa kwa muda wa uendeshaji wa bandia uliolainishwa mdogo zaidi; kubadilisha hisa sasa hutumia kinyume cha pointi-safli kilichohesabwa mapema, kugharamisha kunahitaji kuzidisha-ongeza mara moja na kusonga kulia mara moja, kutofanya mgawanyo wa namba; ugaji huchota saa thabiti mara moja kwa kazi 8, ukidai kwa wastani wa kundi kila kazi, hivyo linahifadhi matokeo ya hisa na kupunguza vitivuo vya saa; kiini chisichotumii kundi cha msaada kinatahema kurejesha hali ya kutu.
- Kukusanya kumbukumbu tupu：hook ya kukusanya ya 1 Hz inasonga pamoja na mzunguko; jipya la nafasi, puli ya mifumo au driver zina uwezo wa kurudisha kumbukumbu ya kimwili tupu, bila kazi maalum ya timer; hooks zinasimama kwenye jipya la nzito la nafasi lenye mizizi, kufuta na kuhakiki uhai zote ni muda thabiti, mshikamano wa pindi hurejea kutumia buffer ile ile, wakati wa utulivu haitengenezi tena; aina tupu za nafasi za kazi ziko kwenye pindi hii, na wakati pekee kama kuna mabaka ya hifadhi halisi, muda wa kukusanya unaofuata unakamilika kwa kiwango cha kupumzika.
- Anza polepole puli ya kukangwa：kazi ya kukangwa ya kwanza ndiyo huunda thredi ya kazi, baada ya kupita muda wa kutu thredi hujitoa; kiini chisichotumia uwezo wa kukangwa hakina thredi zilizobaki; matokeo yanarudishwa kupitia njia ya thamani moja bila funguo, upokeaji anapopima hufanya bila funguo, ukaghirizi na kufunga puli zote zikabadilishwa kwa kosa wazi.
- Kupunguzwa kwa mpangilio: kitekelezaji hufunga kwanza kusema mizizi, kisha hutenga majukumu yanayotumika, haifai gurudumu la muda, huunganisha thread za kazi, na hupunguzia drivua kwa mwisho; kisio cha kufuata hushika tu ishara zilizo punguzwa.
- Mnyingina wa `no_std` + `alloc`：sifa ya msingi ya `std` inatoa saa ya mfumo, puli ya thredi za kukangwa na kubadilisha kosa la kitabu cha msingi; baada ya kuzima sifa ya msingi, kiume cha utelewaji, gurudumu la muda na sanduku la tikiti la kupokea vinafungwa kikamilifu, hali ya ndani sasa inabeba kupitia kifaa kinachojumuisha nafasi; mifumo ya bare-metal inaweza kutumia `register_bare_tls_hook` kuwasilisha callback ya “namba ya kiini ya sasa + kiashiria cha nafasi kwa kila kiini”, baada ya kutokuwa na kile kilichowasilishwa, inashuka kwenye nafasi thabiti ya kimwili ya kiini 0.

## Mpangilio wa faili

| Faili                   | Maandishi                                                                                                   |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Mfano wa jumla ya kumbukumbu na usafirishaji wa vifungo vya umma.                                           |
| `src/task/`             | Kichwa cha kazi, ukokotoaji wa viungo vya kijamii, mashine ya hali na kiungo cha kazi cha msingi.       |
| `src/slab.rs`           | Hifadhi ya nafasi za kazi za aina za ukubwa kwa kila kiini, kukata kurasa za 16 KiB na kukusanya kurasa-ngeli.  |
| `src/tls.rs`            | Nafasi ya pamoja ya hali ya ndani ya kiini, hali ya thredi ya mwenyeji na kumbuka ya nafasi ya bare-metal.   |
| `src/cold_mutex.rs`     | Kikabilio cha njia baridi：`Mutex` ya mwenyeji au kufunga cha baiti-mo cha kuzunguka cha bare-metal.      |
| `src/portable.rs`       | Kukusanya panic, kusimamisha ukio wa idadi ya marejeleo na kurejea kwa kutoa nafasi.             |
| `src/waker.rs`          | Kundi la kusema la njia mbili, kitawezao cha kuletwa na sanduku ya kuleta ya tikiti za kiini nyingine.      |
| `src/queue/`            | Mzunguko wa tayari, mfululuo wa zaidi wa viungo, bajeti ya ushirikiano na muktamo wa kiini.             |
| `src/timer/`            | Gurudumu la wakati, vitu vya msingi vya kulala na kupita wakati, kupanga kwa awamu na vifunga vya kushambulia.       |
| `src/blocking.rs`       | Puli ya thredi za kukangwa inayoundwa kwa mahitaji na kutoka kwa kutu（kwa `std` pekee）.       |
| `src/exec/`             | Mzunguko wa utekelezaji, saa ya mfumo na mpangilio wa kufunga.                   |
| `src/join.rs`           | Mfungo wa kuunganisha jukumu na kuongeza matokeo.                                                           |
| `src/comb.rs`           | `join` isiyo na uwepo, `try_join`, `select` na `Either`. |
| `src/error.rs`          | Sababu za kushindwa kwa jukumu.                                                                             |
| `examples/exec_loop.rs` | Mfano kamili: kutengeneza jukumu, kupa nafasi, muda, ukandamizaji na safisho wakati wa kupungua.            |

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
- Inatekeleza `Clock` 与 `LocalSpawn`；kupunguza kwa mpangilio thabiti hufisha ishara、hufuta majukumu、huunganisha thread za kazi na kutoa drivua。

`SystemClock` inatumia `Instant` kama asili, takwimu ni nanosekunde za monotone, zikitolea muda wa hushusho wa mfumo, na inapatikana chini ya `std` pekee. Kwenye bare-metal, mtaka huleta `Clock` yake yenyewe kupitia `with_clock`.

### Muktadha wa Kiini na Majukumu

`CoreContext` hushika wila ya kuthibiti, kundi la majukumu yanayotumika, gurudumu la muda, sanduku ya kuleta ya tikiti za kiini nyingine na pwani ya ukandamizaji.

- `new`, `with_now_ns`: kutengeneza kutoka sifuri au chaguo iliyopewa.
- `enter`: kuingia muktadhani hadi kizuizi kipungue; `spawn` hutengeneza jukumu.
- `drive_budget`, `drive_until_idle`, `drain_remote`: kufanya mzunguko wa bajeti ya ushirikiano, kumwaga hadi ukungu, au kutumia tikiti za nje tu.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`：kusonga na kuhoja mstari wa muda; `next_deadline_ns` husoma hifadhi inayobadilishwa kila wakati wa kuunganisha, kughairi na kusonga, na uhoji wenyewe hauambii gurudumu la muda.
- `next_slab_reclaim_ns`：pindi ya 1 Hz inayofuata ya ukusanyaji wa nafasi za kazi tupu, inarudishwa tu wakati kuna mabaka ya hifadhi.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` vipo chini ya `std` pekee.

`ReadyQueue` ni kaula ya tayari isiyo na uwepo, inayofikiwa kupitia `CoreContext::ready`, ndani ikitegemea `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` na uhoji wa urefu; `drive_budget` inarudisha `DriveStat { polled, has_more }`. Umbo lisilobadilika linabainishwa kwa konstanti `L1_RING_CAP`, `LIFO_STREAK_MAX` na `COOP_BUDGET`.

`spawn_local` na `try_spawn_local` kuzalisha kazi kwenye mazingira ambayo imeingia sasa, `yield_now` hutoa nafasi mara moja na kupeleka upya upangaji kwenye ukingo wa FIFO. `RawTask` inatoa utelewaji wa ngeli ya kazi, kughairi, kuumizisha na kuunganisha; `TaskSched` ni muamala wa mteulezi unaobeba na kazi, `TaskHdr` ni kichwa cha kazi cha baiti 56 lisilobadilika, `current_owner_id` inarudisha namba ya mwenyekiti wa thredi ya sasa.

Kazi ya kuunganisha inayosubiri `JoinHandle<T>` inaandikwa kwenye ukingo wa FIFO na taarifa ya kumalizia badala ya nafasi ya awamu ya karibu: kazi za ngeli ile ile zilizokamilika karibu huwa zikimaliza kwenye zungumo hilo, kuanza kazi ya kutangaza kwanza ingewezeka kufunga tena. `JoinHandle<T>` inategemea `Future<Output = ExecResult<T>>`, chini ya `std` alama hiyo ni `io::Result<T>`, chini ya bare-metal ni `hio_trait::IoResult<T>` isiyoategemea uwepo; inatoa `is_finished`, `cancel`, `detach` na `abort`. `JoinResultExt` kwenye matokeo inatoa `exec_error`, `is_cancelled`, `is_panicked` na `unwrap_or_cancel`, ikiruhusu kughairi na panic kufarukizwa.

### Muda

`TimerWheel` ni gurudumu la muda la ramani ya bit ngeli nne; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` hufunuka kuunganisha, kughairi, kusonga na uhoji; `SLOT_CNT`, `WHEEL_SPAN` na `NS_PER_TICK` zinabainisha nafasi zisizobadilika na pindi ya msingi, `tick_ns` na `span_ns` zinaripota pindi inayotumika na kipindi kirefu zaidi kinachowezekana. `WHEEL_SPAN` daima inahesabiwa kwa pindi (2²⁴ pindi), hivyo `span_ns = WHEEL_SPAN × tick_ns`：kwa msingi 1 ms takriban masaa 4.7, 250 µs takriban dakika 70, 125 µs takriban dakika 35.

`sleep` na `sleep_until` hurudisha `Sleep` yenye `TimerNode`, hakiwezi kujenga kumbukumbu; node hufungwa mahali pale mara ya kwanza ya kupima, hivyo future ya ndani tayari, `Timeout` isipimwe kamwe inaandika tu muundo wa muda wa mwisho, haujengi node, `node` inarudisha `None` kabla ya kupima mara ya kwanza. `timeout` na `timeout_at` hurudisha `Timeout<F>`, kuzidi muda huripoti `Elapsed`；`interval` hurudisha `Interval`，`tick` husonga kwa mzunguko na kutoroka pindi zilizopita. `Deadline` inakubali `Instant`（kwa `std` pekee） au takwimu ya nanosekunde.

`register_reclaim`, `try_register_reclaim` na `unregister_reclaim` husimamia viingizo vya kurejesha vya 1 Hz ndani ya muktadha, tempo ni `RECLAIM_INTERVAL_NS`, usajili urudisha `ReclaimId` wenye kizazi; `TimerStat { fired, reclaimed }` inaripoti idadi ya nodi zilizozindushwa na viingizo vilivyotekelezwa katika mapigo moja.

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

Sanduku ya kuleta ya kila muktadha wa kiini hurajisajili kwenye kumbukumbu ya vifungu kwa thread ya mwenendo na namba ya muktadha，jika jukumu linaporudi tikiti ndipo mfungo wa mhasiri unachukuliwa kwa namba。Sanduku hufutwa tu inapofungwa，tikiti zilizofika msingino zinatolewa na mpelekezi mahali pamoja。

`ExecError` inatofautisha kughairiwa kwa kazi, panic ya kazi, kutokuwemo mtoaji na mtoaji amefungwa；chini ya `std` hubadilishwa kuwa `std::io::Error`，chini ya bare-metal hubadilishwa kuwa `hio_trait::IoError`，na sababu maalum hukodiwa kwenye ukingo wa msingi wa nambari ya mfumo，`JoinResultExt` hivyo bado inaweza kutofautisha kughairi na panic. `TaskWakeRef` hubaki kama kiashiria cha baiti 8 cha atomiki-sifuri，`TaskHdr` hubaki baiti 56，viwili vimekandamizwa na `assert_size!` wakati wa compilation.

## Maelezo ya Uchunguzi wa Utendaji

${ ./bench/detail.md }
