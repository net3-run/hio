# hio_exec

Navoka ajandeyî ya tena-kerne ya hio. Xêla pergala xebatan tena kerneya birîndarê digire; kar, rêzika amade, çerxa demjimêrê û mefrûka astengkirinê hemû ji van xêlan in; rêya germ a ajandeyî ne-qûlk dike, û ne jî fermen atomî derdixe.

Ji qereba serî ve sê tiştan pêşkêş dike: çêkirin û vexwendina kar, vexwendina kar li gorî dema dawî, û dayîna bîrînên girtî bo hilên derveyî kernek. Rûdawanên temamkirinê ji aliyê drîvera bi kar tîner ve têne birîn, lewma heman kernel hem li ser drîvera platforma rastîn kar dike, hem jî li ser paşxaneya ceribana diyarkirî ya tena bîran.

## Nirxandina Performansê

${ ./bench.md }

## Taybetmendiyên sereke

- Hejmartina referansê ya şaşxwestî: Sereka karekî ya 56 bayê di hila bi kar tînerê de hejmarbûna asayî bikar tîne; tena vexwînerên klonkirî yên navberkern li ser hejmarbûna dûr diçin. Vexwandin, klonkirin û berdanîna cihê tena xwendin û nivîsandina asayî ne.
- Slotên karên bi rûpêj: Pênc kategoriya mezinahiyê ji 128 heta 2048 bayt, bi hevsengiya 16 baytan ji rûpêjên 16 KiB parçeyê dikin, her kerne blokên vala di nava hêdî de bihêl dike, rêyên germ ên birêvebirin û qanîbûnê ne fermen atomî derdixin, adres di dema jiyana karê de guherînan nabe; dema blokên tevahî rûpêjê vegerin, rûpêj rasterast dibe ber belavkerê giştî, kategoriya mezinahiyê ku di yek lepta 1 Hz de bi kar nayê jî blokên hêdîkirî dîsa vegerîne rûpêjê, ji ber vê yekê kerneyên valakirî ji bîranînê dirêj nayê girtin. Future-yên ku hevsengiya wê zêdetirî 16 baytan be, vegerin ber belavandina serbixw a birê.
- Xwarbûna kokê bê-atomî: Xwarbera future-a kokê ya `block_on` hejmarandina referansê û bîta xwarbûnê di şûna normal a xêla xwedî de dihêle, xwarbûna navxweyî, kopîkirin û berdan ne fermen atomî derdixin; tena xwarbera ku li xêlek din kopî bûye digihîje referansa xurt û bi polen atomî agahdariya velêyînê dike. Xwarbûna navber-kerne bi slotek çavê bê-qûlk tê şandin, ne ji bo her xwarbûnekê qûlk tê dan; dema nîşana rakirinê tê, pêşî li nîşana navber-kerne ya di nav rê de çav dikin derbas bibe, paşê referansên navxweyî yên manî heta referansa xurt tê hesibandin, xwarberên dereng ji hêla dawî xêlê ku wê berda ve tê vegerandin.
- Yek car veguherandina velêyînê: Drişk her zevrê tena carekê tê nav xala bingehîn, bîletên xwarbûnê, pêşvebirina demê û birêvebirina kar heman rewşa navbûnê ji nû ve bi kar tînin; zevreke bê demjimêrê her 64 zevrê bi hêdî hêdî demjimêra vegerandina bîrê bi kar tîne, velêyînên valakirî an navxweyî ne hê di her zevrê de demjimêrê nexwîne.
- Spîna adaptîf bi xwarbûna dûr: Tena dema bîletek rastîn navber-kerne vegeriya, an future-a kokê xwarbûnek dûr dît, budceya rawestandinê dîsa bo `SHORT_SPIN_CNT` tê danîn; her spînek ku karê wê negihîşt, nîvî tê. Ji ber vê yekê, velêyînên tena-kerne I/O ji ber rawestandina navokê bê spînê tên girtin, û dema hilberînerê dûr spîndarê be, xwarbûna piştre jî digirin.
- Kar referansê nanegirîne: Karên ji xala bingeha kerneyê birêvehatî tena hejmarê xala bingehîn, nîşana semberê û nifşê tomar dikin, çêkirin û berdan her carekê referansê kêmtir digirin; bîletên navber-kerne rasterast li wî semberê digihijin, ne dî li ser tabloya tomarên giştî baskirinê dike. Sember bi nifşan ji nû ve tê bi kar anîn, bîletên qelsbûyî dîsa vegerin şandeke, ji ber vê yekê xwarberên dereng nakevin xala bingeha nû.
- Rêzika amadebûyî ya bê daxwaz: Xeleka 2 KB ya sabît her dem di bîra yekem de mayî ye; carekî din tena yek slotê vexwandina dawî û rêzeke derve ya li gorî qadên sereka karekî heye; dema lêkçûnê derbas bibe, rêzika dîsa li xala sabît vedigere.
- Demjimêrî ya dema sabît: Çerxa demjimêrê ya nîqadî ya çar astan bi 64 slotan tev 4 KB digire, dema dawiyê ya paşîn bi zivirandina nîqadê û hejmarandina sifirên dawî carekê tê xerakirin, slotên vala hemû tên guhertin. `with_tick_ns` dikare lepa bike 250 µs an 500 µs, awayekê çar astî 64-slot û girtina 4 KB nayê guhertin, dema ku dikare were nîşandan bi kêmbûna lepa kurt dibe; dema dawiyê ya ji lepa kêmtir bi rêya zû ya nêsoyên rast tê, dema ku nêzîk nebûyê lîsteya girêdanê neyê guhertin, dema derbasbûna astan hemû lîsteya hatî qelsbûn bi komî tê veguhertin, di heman slotê de FIFO dimîne. Lûtka komî tena pişta valakirina nirxa herî biçûk a niha carekê hesabê dîsa dike, ji baskirina yek bi yek dûr dikeve.
- Ajandeyî ya komkirina bi aqalekî: Komên alîkar ên ajandeyî li gorî dema xebata fonksiyonî ya herî biçûk têne bijartin, veguherandina hisse û şûna sabît a pêşbexşdayî bi kar tînin, carekê lêkdana zêde û carekê valahiya rastê tê xerakirin, ne dî dabeşkirina hejmarê dike; lêkdana her 8 karan carekê demjimêra monotonîk bi kar tîne, bi navînî komî her kar tê xerakirin, hem vegerandina hisse diparêze û hem jî bîra demjimêrê kêm dike; kerneyên ku carinan komên alîkar nebûne bi temamî ji guherandina valakirinê dûr dikevin.
- Vegerandina bîra valakirî: Çava vegerandinê ya 1 Hz bi velêyînê pêşve diçe, tabloya slotan, mefrûka tamponê an drişker dikare bi vê yekê bîra fîzîkî ya valakirî vegere, bê bûxurka dema taybet; çav li nav tabloya slotan a tîr bi nifşan tê danîn, vegerandina navxweyî û kontrolkirina zindan her du jî dema sabîtan in, wêneya lepa heman tamponê dîsa bi kar tîne, dema xebata aram neyê belavandin; kategoriya mezinahiyê ya valakirî ya tabloya slotên karan jî li ser vê lepa tê girtin, û tena dema blokên hêdîk ên rastîn hebin, dema vegerandinê ya paşîn di nav sînorê rawestandinê de tê girtin.
- Destpêkirina hêdî ya mefrûka astengkirinê: Tena yekem karê astengkirinê xêla xebatê çêdike, pişta qelsbûna valakirî xêl bi xwe derdikeve, kerneyên ku bihîstina astengkirinê nayên bi kar anîn xêlên mayî nanînin; encam bi kanala yek-arî ya bê-qûlk tê vegerandin, hêlîkar dema lixwekirinê ne qûlk dike, lê û rakirina mefrûkê her du jî wekî xeletiyekî zelal tên hesibandin.
- Girtina rêkûpêk: Çalakker berê girtina vexwandina serî, paşê betalkirina karên çalak, valakirina çerxa demjimêrê, danîna hilên çalak û di dawî de berdanîna drîverê; vexwandinên dereng tena li sînyala girtî dicin.
- `no_std` + `alloc` du rê: Taybetmendiya `std` ya bingehîn demjimêra pergalê, mefrûka xêlên astengkirinê û veguherandina xeletiya kitêba pîvanê peyda dike; pişta valakirina taybetmendiya bingehîn, navoka ajandeyî, çerxa demjimêrê û sembera bîletan bi temamî tên guhertin, rewşa navxweyî niha bi navberekî yekgira ya slotan tê hildan, platformên nakev dikarin bi `register_bare_tls_hook` vegerandina "hejmarê kerneya niha + nîşana slotê ya her kerneyî" tomar bikin, dema tomar nebûyî dîsa digerin ber şûna statîk a navxweyî ya kerneya 0.

## Arasteya pelan

| Pel                     | Naver                                                                                           |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Pêşkira serekeya pakêtê û derxistina rêjên giştî.                                               |
| `src/task/`             | Serekên gotinê, hejmartina referansê ya şaşt, makîneya rewşê û destê gotinê xav.       |
| `src/slab.rs`           | Hêdîya slotên karê bi kategoriya mezinahiyê ya her kerneyê, parçeyên rûpêjî yên 16 KiB û vegerandina asta rûpêjê.  |
| `src/tls.rs`            | Navberekî yekgira ya şûnên rewşa navxweyî ya kerneyê, navxweyî xêla mêvan û vegerandina şûnên nakev.   |
| `src/cold_mutex.rs`     | Rêya sar a lihevhatinê: `Mutex` a mêvan an qûlkê spînê yek-bayta nakev.      |
| `src/portable.rs`       | Hevkirinê panîkê, qelsbûna zêdebûna hejmarandina referansê û vegerandina dûrxistina.             |
| `src/waker.rs`          | Tabloya vexwandinê ya du-rêyî, vexwînerê bi berhevî û sandoka şîretên navberkern.               |
| `src/queue/`            | Qeraxa amadebûyî, zincîra berdebûnê, budceta hevgirtî û konteksta kernekê.             |
| `src/timer/`            | Çerxa demê, prîmên wexşînê û derbasbûna demê, saetgîriya periodîk û guncikên geriyanê.       |
| `src/blocking.rs`       | Mefrûka xêlên astengkirinê ya li gorî hewlê çêkirinê, derketina valakirî (tena `std`).       |
| `src/exec/`             | Xelekê çalakkerê, saeta sîstemê û dordşa girtinê.                   |
| `src/join.rs`           | Desteka girêdana karekî û firehkirina encamê.                                                   |
| `src/comb.rs`           | `join`, `try_join`, `select` û `Either` yên bê belavandinê. |
| `src/error.rs`          | Sedemên şikestina karekî.                                                                       |
| `examples/exec_loop.rs` | Nîşandana temam: çêkirina karekî, dayîna carê, demjimêrkirin, girtin û paqijkirin dema girtinê. |

## Bikaranîn û Rêje

```rust
//! Driştekî `Executor` li ser baxurekî mock a diyar: kar birêvebirinê,
//! dûrxistina hevkarî, lixwekirina sleep, interval û timeout, barandina yek
//! astengkirina girtî, girtina çava vegerandinê ya 1 Hz û nîşandan dema
//! karê paşîn tê lûstikandin.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Hejmarandina caran lepa vegerandinê hatî wergirtin.
struct TickHook {
  /// Hejmara lepa hatî wergirtin.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Dema future-a ku wê hildigire tê berdan, nîşanekê danîn.
struct DropProbe {
  /// Nîşana bi xêla sereke re hevpar.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Nirxa ku hate komkirin nîşan dide.
struct Summary {
  /// Deryaya karê birêvehatî, bi `JoinResultExt` tê xwendin.
  joined: u32,
  /// Deryaya karê ku ji navberekî azad birêvehatî.
  nested: u32,
  /// Deryaya girtiya astengkirina hatiye barandin.
  offloaded: u32,
  /// Hejmara lepa vegerandinê ya di dema neşewandina future-a kokê de hatî wergirtin.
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
    // Karê birêvehatî beriya derxistina nirxê sê caran dûr dixe.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Navberekî azad nîşana xala bingeha ku vê xêlê dikeve nav de.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Girtiya astengkirinê derveyî kerneyê dikeve, û bi velêyînê encamê dide.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Her çerxê carekê lept, bi heman çerxa demjimêra 4 KB peyda dibe.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Sleep-a navxweyî zêdetirî dema dawiyê ye, ji ber vê yekê pelîstina demê pêşî qels dibe.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Karê lûstikandî li şûna vegerandina nirxê, lûstikandinê rapor dike.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Pişta demjimêra simulasyonê yek aralîkê derbas bûyî, çava 1 Hz diçalîne.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Karê paşîn li vir rawestiyaye; berdana drişkerê wê lûstik dike.
    // Pêvendiya probe hate girtina future, ji ber vê yekê karê ku lixwe nehatiye dîsa wê ber dide.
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

Nîşandana temam li `examples/exec_loop.rs` ye, li ser paşxaneya ceribana diyarkirî tê meşandin.

## Rêje

### Çalakker

`Executor<D, C = SystemClock>` nîşana `ExecutorWithClock<D, C>` li jêr `std` e, xelekê kerneyê bi drişkekê ve girê dide; nakev demjimêra pergalê nîne, ji ber vê yekê `Executor<D, C>` divê bi awayekî zelal cureya demjimêrê bide. Yek strukturê jenerîk hem du avakirinê hildigire, velêyîn û rêza valakirinê carekê tê nivîsandin.

- `new`, `with_driver_clock`, `with_clock`: bi demjimêra pergalê, demjimêra xwe ya drişkerê an her demjimêrê ve tên çêkirin; `new` tena li jêr `std` heye.
- `driver`, `ctx`, `local_wake`, `enter`: drîvera, navxeyna kernek, desteka vexwandina çerxeyî ve dixin, an navxeynê de diçin.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: kar birêvebirinê, girtiya astengkirinê şandinê, rêvebirina wê beriya çêkirina mefrûkê; her du yên paşîn tena li jêr `std` hene.
- `set_poll_budget`, `poll_budget`: budceta lixwekirinê danîn an xwendin; `PollBudget` budceta karên hevkarî û budceta lixwekirina giranî ya rewşa bikarhênerê dabeş dike, `from_mode` `PollMode::BusyPoll` dixe ser pencereya spînê ku ji 50 µs zêdetir nabe, stratejiyên lixwekirin ên din budceta qutbûnê diparêzin.
- `register_reclaim`, `unregister_reclaim`: çavkaniya vegertandina 1 Hz zêde dikin an jê dibirin.
- `block_on`: future-a kokê dide riya. Her zevrê pêşî bîletên navber-kerne vala dike, çerxa demjimêrê û lepa vegerandinê pêşve dibirre, zevrêke budceta hevkarî ye; rêya zû ya tena-kerne dema ku di rêzika navxweyî, bîletên li pey an xwarbûna kokê hîn kar hebe rasterast tê zevra paşîn, tena dema her sê vala bin hêlî dike. Bê demjimêr û dema drişker `has_dirty_reclaim()` neçawa be, `None` tê xwestin bê dawî astengkirin, ne jî li gorî dema dawî ya nêzîktirîn bi sînor hêlî dike. Bîra rêzika vala ya navxweyî tena hejmarê dirêjahiyê dixwîne, ne lîsteya amade bask dike. Zevrêke çerxa demjimêrê bê dema dawî, bê çava vegerandinê û drişker paç nebe, xwendina demjimêrê diguherîne, xwendin li cihê dawî pêşvebirînê radiweste; piştî vê dema dawiyê ya girêdanî û lepa periyodîk pêşî bi demjimêrê wê xwendinê nû dike, paşî dixe dema mutleq. Di nav future-a xwe drişker de vegerî dibe xeletiyekê rasterast.
- `Clock` û `LocalSpawn` dide; valakirin bi rêzeke sabît sînyala digire, karekî betal dike, hilên çalak danî dike û drîvera berdidide.

`SystemClock` bi `Instant` wekî xala destpêkê, xwendin nêsoyên monotonîk e, dema neşewandina pergalê derxist, tena li jêr `std` peyda dibe. Li ser nakev, alîkara bi `with_clock` xwe `Clock` dide.

### Navxeyna Kernek û Kar

`CoreContext` rêzika amadebûyî, tabloya karên çalak, çerxa demjimêrê, sandoka şîretên navberkern û hoka girtî di dest de dike.

- `new`, `with_now_ns`: ji sifirê an ji nirxê diyarkirî ve çêdike.
- `enter`: navxeynê de diçe heya ku stûrka valakirinê dike; `spawn` karekî çêdike.
- `drive_budget`, `drive_until_idle`, `drain_remote`: yek budçeya hevkarî çalak dike, heya valahiya tê, an tena şîretên dûr dixe.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: pêşvebirin û bîra xeta demê; `next_deadline_ns` nava hêdî ya ku bi her girtin, paşvekirin û pêşvebirînê nû dibe, dixwîne, bîr bixwe xerîba çerxa demjimêrê nake.
- `next_slab_reclaim_ns`: lepa 1 Hz ya paşîn a vegerandina valakirî ya slotên karê, tena dema blokên hêdîk hene dide vegerandina.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` tena li jêr `std` hene.

`ReadyQueue` rêzika amade ya bê belavandin e, bi `CoreContext::ready` tê destpêkirin, di nav de bi `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` û bîra dirêjahiyê tê avakirin; `drive_budget` `DriveStat { polled, has_more }` dide vegerandina. Şêla sabît bi neguheran `L1_RING_CAP`, `LIFO_STREAK_MAX` û `COOP_BUDGET` tê nîşandan.

`spawn_local` û `try_spawn_local` kar ber xala bingeha niha ve birêve dibin, `yield_now` carekê dûr dixe û rêza nû dide aliyê FIFO. `RawTask` ajandeyî ya asta kar, lûstikandin, xwarbûn û girêdanê peyda dike; `TaskSched` rêveberê ajandekere ku kar hildigire, `TaskHdr` serê karê 56 baytan e, `current_owner_id` hejmarê xwediyê xêla niha dide.

Karê hêlîna `JoinHandle<T>` bi agahdariya qanîbûnê li aliyê FIFO tê danîn ne li slotê xwarbûna dawî: bi gelemperî karan heman astê ku hatine qanîkirin di heman zevrê de diqedin, pêşî lûtika kirinê tena wê dîsa asteng dike. `JoinHandle<T>` `Future<Output = ExecResult<T>>` ji bo hildibin, li jêr `std` wê nîşana `io::Result<T>` ye, li ser nakev ji bo `hio_trait::IoResult<T>` ya bê girêdana belavandinê ye; `is_finished`, `cancel`, `detach` û `abort` peyda dike. `JoinResultExt` li ser encamê `exec_error`, `is_cancelled`, `is_panicked` û `unwrap_or_cancel` peyda dike, da ku lûstikandin û panîk ji hev cuda bên birêvebirin.

### Demjimêrkirin

`TimerWheel` çerxa demjimêrê ya nîqadî ya çar astan e, `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` girtin, paşvekirin, pêşvebirin û bîrê digirin; `SLOT_CNT`, `WHEEL_SPAN` û `NS_PER_TICK` slotên sabît û lepa bingehînê nîşan didin, `tick_ns` û `span_ns` lepa xebatê û herî dirêj dema ku dikare were nîşandan rapor dikin. `WHEEL_SPAN` her car bi lepan tê hejmarandin (2²⁴ lepa), ji ber vê yekê `span_ns = WHEEL_SPAN × tick_ns`: bingehîn 1 ms nêzîkî 4.7 saet, 250 µs nêzîkî 70 deqîq, 125 µs nêzîkî 35 deqîq.

`sleep` û `sleep_until` `Sleep` ya ku `TimerNode` di nav de e didin, bîranînê nanin; node di carê yekem lixwekirinê de li cihê xwe diavakir, ji ber vê yekê `Timeout` ya ku future-a navxweyî amade ye û carinan lixwe nayê tena dema dawiyê dinivîse, node nîne, `node` beriya carê yekem lixwekirinê `None` dide. `timeout` û `timeout_at` `Timeout<F>` didin, qelsbûna demê `Elapsed` rapor dike; `interval` `Interval` dide, `tick` bi periyodê ve pêşve diçe û lepanên kombûyî diguhêre. `Deadline` `Instant` (tena `std`) an xwendina nêsoyan qebûl dike.

`register_reclaim`, `try_register_reclaim` û `unregister_reclaim` lîstokên vegerandina 1 Hz yên ku di nav kontekstê de têne qeydkirin bi rê ve dixin, perîod `RECLAIM_INTERVAL_NS` e, qeydkirin `ReclaimId` bi nifşê vedide; `TimerStat { fired, reclaimed }` hejmarê xalên destpêkkirî û lîstokên çalakirî di yek pîştekê de rapor dike.

`WeakReclaim<T>` `Rc<T>`-yê daketîna referansa nerm dike û piştre qeyd dike, perava vegerandinê jiyanê xwedîkarê dirêj nake: her pîştek tena carekê hewl dide referansê bilind bike, dema xwedîkar hatibe berdan dibe çalakiya vala, `is_alive` û `has_reclaim` her du jî `false` vedigerînin, çerxa bêkar li gorî vê bi bêdawî rawestîne. `new` xwedîkarê pak dike, `is_alive` rasterast jiyanê kontrol dike.

### Hoka Girtî

Mefrûka astengkirinê bi tevahî li jêr taybetmendiya `std` e. `BlockingPool` tena di yem `spawn` de xêla yekem a xebatê çêdike, xêlên ku ji `idle_timeout` zêdetir vala bûn bi xwe derdikevin.

- `new(cfg)`, `with_wake(cfg, wake)`: li gorî daneyan havzê çêdike, ya duyem jî çavkaniya bichandinê ya çerxê bi xwe ve tîne.
- `spawn`: kapa birin û `BlockingHandle<R>` vedigere.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: hejmaran bi çavdîrî dike an hoka digire.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: sînorê bingehîn `DEFAULT_MAX_THREAD`, valakirina bingehîn `DEFAULT_IDLE_TIMEOUT`; `worker_init` çav e ku her xêla xebatê beriya yekem karê carekê tê çalakirin, bingehîn bê kar e, platform dikare wê bi kar bîne ji bo girêdana asta xebata kerneyê an QoS ya paşîn.
- `BlockingHandle` `Future<Output = io::Result<R>>` dide; `is_finished`, `cancel` û `abort` pêşkêş dike; desteka avêtinê karekî betal dike.
- `spawn_blocking` û `try_spawn_blocking`: kapa ber navxeyna niha ve dibirin.

### Vexwandina Navberkern û Çewtî

`WakeDrainQueue` sandûka tîcketan li aliyê hêla xwedîkarê ye, `set_remote_wake` çavkaniya bichandinê ya çerxê saziye; `WakeReturn` destê hilberînerê ye ku ji bo hêla dûr tê dayîn.

Sandoka her navxeyna kernekê bi hejmara hila bi kar tînerê û navxeynê li navtabloya parçeyî tê toliya kirin; karekî dema şîret vedigere, li gorî hejmarê desteka hilberînerê digire. Sandok tena dema girtinê tê beranîn; şîretên dereng ji aliyê bişîner ve li cihê xwe tên berdan.

`ExecError` lûstikandina kar, panîka kar, nîne drişker û drişker hate girtin cuda dike; li jêr `std` dike `std::io::Error`, li ser nakev dike `hio_trait::IoError`, û sedema taybet di polê koda sîstemê ya orjînal de kode dike, `JoinResultExt` ji ber vê yekê hîn jî lûstikandin û panîk ji hev cuda dike. `TaskWakeRef` 8 baytê nîşana bê-atomî diparêze, `TaskHdr` 56 baytê diparêze, her du jî bi `assert_size!` ya dema guhertinê têne danîn.

## Detayên Nirxandina Performansê

${ ./bench/detail.md }
