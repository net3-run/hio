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
- Demkirina bi dema sabît: Dîmendera demê ya çarastî bi 64 şûnên dîmendera bitan bi giştî 4 KB digire; dema dawî ya din bi carekê ji zivirîna dîmendera bitan û jimartina sifirên dawî tê hesabkirin; hemû şûnên vala tên derbaskirin; herwiha `TimerSlot`eke serbixwe heye ku sazkirina li cihê xwe û betalkirina wê dihembûye. `with_tick_ns` dikare pîvanê biguhezîne 250 µs an 500 µs; avahiya çarastî ya 64 şûnan û xerckirina 4 KB bêguher dimînin, lê dema herî dirêj a ku dorvegera tevahî dikare nîşan bide bi kurtbûna pîvanê kêm dibe; demên dawî yên binpîvanî rêya bilez a nanosekondên rast derbas dikin; heta ku dem nehatibe, lîsteya girêdayî bêguher dimîne; dema ku ast bi ast derbas dibe, tevahiya lîsteya demkirî bi komî ji nû ve tê belavkirin; di nav heman şûnê de rêza FIFO tê parastin. Betalkirina komî tenê piştî rakirina nirxa herî biçûk a heyî carekê ji nû ve hesab dike, da ku ji skanîna yek bi yek were dûrketin.
- Saeta dîwarî ya pasîv û hookên piştî hişyarkirinê: `now_ns` / `now_ms` saeta monoton a ku her pêkxîner di her dorvegerê de depokiriye dixwîne; `wall_clock_us` / `wall_clock_ms` bi kalîbrasyona pasîv ji gazîkirinên pergala `clock_gettime` ên pir caran dûr dikeve; `register_wake_hook` dihêle ku komên girêdanan an makîneyên rewşê, li gorî nifşan, paşveçûnên kêm-xerc piştî vegera ji hişyarkirina navokê tomar bikin.
- Rêxistina komên bi giranî: Komên alîkar ên rêxistinê li gorî dema xebata virtual a herî biçûk a piçûkkirî têne hilbijartin; veguhertina parçeyan bi berevajiyên sabît ên pêş-hesabkirî tê kirin, tenê çarpkirin-zêdekirinek û veguhastineke rastê ji bo hesabkirinê bes e, parvekirina tam êdî nêye kirin; di her sondajê de hesab li gorî cudahiya saeta dîwarî tê kirin; sînorê jorîn ê hesabkirina yekcarî parçeya hevkariyê ye; dema ku têra prosesorê ji aliyê pergala xebitandinê ve tê desteserkirin, ew di koma desteserkirî de nayê tomarkirin; astengkirina rast di hundirê `poll`ê de jî tenê wekî yek parçe tê tomarkirin, ji ber ku ew hemû prosesorê bi tenê dagirtiye, karên astengkirî divê ji koma astengkirinê ve werin birêvebirin; prosesorên ku qet koma alîkar bi kar neaniye, vegerandina valahiyê bi tevahî derbas dikin.
- Vegerandina bîra valakirî: Çava vegerandinê ya 1 Hz bi velêyînê pêşve diçe, tabloya slotan, mefrûka tamponê an drişker dikare bi vê yekê bîra fîzîkî ya valakirî vegere, bê bûxurka dema taybet; çav li nav tabloya slotan a tîr bi nifşan tê danîn, vegerandina navxweyî û kontrolkirina zindan her du jî dema sabîtan in, wêneya lepa heman tamponê dîsa bi kar tîne, dema xebata aram neyê belavandin; kategoriya mezinahiyê ya valakirî ya tabloya slotên karan jî li ser vê lepa tê girtin, û tena dema blokên hêdîk ên rastîn hebin, dema vegerandinê ya paşîn di nav sînorê rawestandinê de tê girtin.
- Destpêkirina hêdî ya mefrûka astengkirinê: Tena yekem karê astengkirinê xêla xebatê çêdike, pişta qelsbûna valakirî xêl bi xwe derdikeve, kerneyên ku bihîstina astengkirinê nayên bi kar anîn xêlên mayî nanînin; encam bi kanala yek-arî ya bê-qûlk tê vegerandin, hêlîkar dema lixwekirinê ne qûlk dike, lê û rakirina mefrûkê her du jî wekî xeletiyekî zelal tên hesibandin.
- Girtina rêkûpêk: Çalakker berê girtina vexwandina serî, paşê betalkirina karên çalak, valakirina çerxa demjimêrê, danîna hilên çalak û di dawî de berdanîna drîverê; vexwandinên dereng tena li sînyala girtî dicin.
- `no_std` + `alloc` du rê: Taybetmendiya `std` ya bingehîn demjimêra pergalê, mefrûka xêlên astengkirinê û veguherandina xeletiya kitêba pîvanê peyda dike; pişta valakirina taybetmendiya bingehîn, navoka ajandeyî, çerxa demjimêrê û sembera bîletan bi temamî tên guhertin, rewşa navxweyî niha bi navberekî yekgira ya slotan tê hildan, platformên nakev dikarin bi `register_bare_tls_hook` vegerandina "hejmarê kerneya niha + nîşana slotê ya her kerneyî" tomar bikin, dema tomar nebûyî dîsa digerin ber şûna statîk a navxweyî ya kerneya 0.

## Arasteya pelan

- `src/lib.rs`: Nêrîna giştî ya astê pakêtê û derxistina navgînên giştî.
- `src/task/`: Serê peywirê, jimartina referansan a bi lewg, makîneya rewşan û destika peywirê ya bingehîn.
- `src/slab.rs`: Depoyên şûnên peywirên li gorî çînên mezinahiyê ji bo her prosesorê, parçekirina rûpelên 16 KiB û vegerandina rûpelan.
- `src/tls.rs`: Şûnên yekbûyî yên rewşa her prosesorê, rewşa her têra hostê û paşveçûnên şûnên bêhost.
- `src/cold_mutex.rs`: Muhafaza ya rêyên sar: `Mutex`a hostê an kilîta xwe-bispor a yek-byte ya bêhost.
- `src/portable.rs`: Kêmkirina panîkê, rawestandina ji ber zêdebûna jimartina referansan û vegerandina desthilatdariyê.
- `src/waker.rs`: Tabloya hişyarkirinê ya du-riyê, hişyarkerên deynkirî û qutiya wergirtina tîketên di navbera prosesoran de.
- `src/queue/`: Xeleka amade, lîsteya zêdebûnê, budçeya hevkariyê û konteksta prosesorê.
- `src/timer/`: Dîmendera demê, peywendiyên bingehîn ên xewa û derengmayînê, demkirina periyodî û hookên vegerandinê.
- `src/blocking.rs`: Koma têrên astengkirinê ku li gorî pêdiviyê tê afirandin û bi valahiyê tê derxistin (tenê `std`).
- `src/exec/`: Dorvegera pêkxîneran, saeta pergala û rêza girtinê.
- `src/join.rs`: Destika girêdana peywirê û berfirehkirina encaman.
- `src/comb.rs`: `join`, `try_join`, `select` û `Either` ên bê veqetandina bîranînê.
- `src/error.rs`: Sedemên têkçûna peywirê.
- `examples/exec_loop.rs`: Nîşandana tevahî: peywirên ji dayikbûyî, vegerandina desthilatdariyê, demkirin, astengkirin û paqijkirina dema girtinê.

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
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` tenê di bin `std`ê de hene.

Lîsteya amade ji aliyê `CoreContext::drive_budget` û `has_queued` ve tê ajotin; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` û `clear` hûrguliyên avahiyê yên hundirê crate-yê ne. `drive_budget` nirxa `DriveStat { polled, has_more }` vedigerîne. `COOP_BUDGET` budçeya hevkariyê ya giştî ye; kapasîteya xelekê, sînorê kişandina LIFO ya rêzkirî û şêweyên sabît hemû sabîtên avahiyê yên hundirê crate-yê ne û ji derve bi nav nayên zanîn.

`spawn_local` û `try_spawn_local` kar ber xala bingeha niha ve birêve dibin, `yield_now` carekê dûr dixe û rêza nû dide aliyê FIFO. `RawTask` ajandeyî ya asta kar, lûstikandin, xwarbûn û girêdanê peyda dike; `TaskSched` rêveberê ajandekere ku kar hildigire, `TaskHdr` serê karê 56 baytan e, `current_owner_id` hejmarê xwediyê xêla niha dide.

Karê hêlîna `JoinHandle<T>` bi agahdariya qanîbûnê li aliyê FIFO tê danîn ne li slotê xwarbûna dawî: bi gelemperî karan heman astê ku hatine qanîkirin di heman zevrê de diqedin, pêşî lûtika kirinê tena wê dîsa asteng dike. `JoinHandle<T>` `Future<Output = ExecResult<T>>` ji bo hildibin, li jêr `std` wê nîşana `io::Result<T>` ye, li ser nakev ji bo `hio_trait::IoResult<T>` ya bê girêdana belavandinê ye; `is_finished`, `cancel`, `detach` û `abort` peyda dike. `JoinResultExt` li ser encamê `exec_error`, `is_cancelled`, `is_panicked` û `unwrap_or_cancel` peyda dike, da ku lûstikandin û panîk ji hev cuda bên birêvebirin.

### Demjimêrkirin

`TimerWheel` dîmendera demê ya çarastî ya dîmendera bitan e; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` sazkirin, betalkirin, pêşxistin û pirsînê digirin nav xwe; `SLOT_CNT` û `WHEEL_SPAN` sabîtên avahiyê yên hundirê crate-yê ne; `NS_PER_TICK` pîvana bingehîn a giştî ye; `NS_PER_TICK_NZ` forma wê ya `NonZeroU64` e ku avakerên pîvanê bi kar tînin; `tick_ns` û `span_ns` pîvana dema xebatê û dema herî dirêj a nîşandarî ragihînin. `WHEEL_SPAN` her tim bi pîvanan tê jimartin (2²⁴ pikosekond), ji ber vê yekê `span_ns = WHEEL_SPAN × tick_ns`: bi awayê bingehîn 1 ms nêzîkî 4.7 saetan e, 250 µs nêzîkî 70 deqîqeyan e, 125 µs nêzîkî 35 deqîqeyan e.

`sleep` û `sleep_until` `Sleep` ya ku `TimerNode` di nav de e didin, bîranînê nanin; node di carê yekem lixwekirinê de li cihê xwe diavakir, ji ber vê yekê `Timeout` ya ku future-a navxweyî amade ye û carinan lixwe nayê tena dema dawiyê dinivîse, node nîne, `node` beriya carê yekem lixwekirinê `None` dide. `timeout` û `timeout_at` `Timeout<F>` didin, qelsbûna demê `Elapsed` rapor dike; `interval` `Interval` dide, `tick` bi periyodê ve pêşve diçe û lepanên kombûyî diguhêre. `Deadline` `Instant` (tena `std`) an xwendina nêsoyan qebûl dike.

`register_reclaim`, `try_register_reclaim` û `unregister_reclaim` hookên vegerandinê yên 1 Hz ên ku dikevin kontekstê bi serdestî digirin; periyoda wan `RECLAIM_INTERVAL_NS` e. `TimerStat { fired, reclaimed }` di pêşxistineke yekcarî de hejmara nodên ku hatine aktîvkirin û hejmara hookên ku hatine pêkanîn ragihîne. Tomarkirin di konteksta ku di dema gazîkirinê de tê ketin an jî di konteksta bi navê `Executor`/`CoreContext` de pêk tê; `ReclaimId`a vegerandî konteksta xwedîkar û mifteya şûnê ya bi nifşê re tomar dike û `!Send` e. Betalkirin tenê xwedîkariyê kontrol dike, bêyî ku niha di kîjan kontekstê de hatibe ketin; piştî ku xwedîkar were hilweşandin, `false` vedigere.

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

Tîketên di navbera prosesoran de rasterast dikevin nîşanderê qutiya wergirtinê ya tomarên peywirê, bêyî ku ji tu rejîsterekê derbas bibin an kilîtekê bi kar bînin. Qutiya wergirtinê li gorî nifşan ji nû ve tê bikaranîn; tîketên ku nifşê wan li hev nayê bi heman awayî vedigerin nêrînerê, ji ber vê yekê hişyarkerên dereng qet nav konteksta nû nanînin. Dema ku kontekst were hilweşandin, qutiya wergirtinê vedigere koma ji nû ve bikaranînê ya hundirê pêvajoyê, ne ku bê betalkirin.

`ExecError` lûstikandina kar, panîka kar, nîne drişker û drişker hate girtin cuda dike; li jêr `std` dike `std::io::Error`, li ser nakev dike `hio_trait::IoError`, û sedema taybet di polê koda sîstemê ya orjînal de kode dike, `JoinResultExt` ji ber vê yekê hîn jî lûstikandin û panîk ji hev cuda dike. `TaskWakeRef` 8 baytê nîşana bê-atomî diparêze, `TaskHdr` 56 baytê diparêze, her du jî bi `assert_size!` ya dema guhertinê têne danîn.

## Detayên Nirxandina Performansê

${ ./bench/detail.md }
