# hio_exec

Cerrynt cynlawnrhaglen crich-singl hio. Mae gwifren gosod system yn rheola cric gweithredu unigol; tasgau, ciawau parod, olwyni amser a chychwyn blocio i gyd yn perthyn i'r gwifren honno. Nid oes lachau yn y llwybr poeth cynlawnrhaglen, nac yn rhagor o gorchediadau atomig.

Mae'n darparu tri pheth i'r haen uwch: creu a gwywo tasgau, gwywo tasgau yn ôl dyddiad cau, a throsglwyddo galwadau blocio i fyny i fyny hreadiau all-graidd. Mae digwyddiadau cwblhau yn cael eu mwyto gan gyrchwr y galwodd, felly gall y meichell unaf redeg ar gyrchwr platfform go iawn neu ar gefndir prawf penderfynol mewn cof ar ben ei ben.

## Arholiad Perfformiad

${ ./bench.md }

## Nodweddion craidd

- Cyfrif nifer cyfeirio gwrthrychu: mae pen tasg 56 o bytiau yn defnyddio cyfrif arferol ar y thread perchen; dim ond gwyboddion a glofonir gwasg craidd sy'n mynd trwy gyfrif gwyfannol, ac mae gwywo lleol, clofonio a rhyddhau i gyd yn darlleniadau a chlyweidiau arferol.
- Sloti tasg tudalennog: deg dosbarth maint o 128 i 2048 eiliw wedi'u cysoni at 16 eiliw o dudalennau 16 KiB; storiad anghynnil ar gyfer pob cric. Nid oes gorchymyn atomig yn y llwybr poeth arfer ac gweithredu. Nid yw cyfeiriadau yn newid yn ystod oes tasg; pan gaiff pob slot tudalen ei ail-drefnu, caiff y dudalen ei chael yn dunion gan yr adnodydd clyd; dosbarth maint sydd heb ei ddefnyddio am un dae 1 Hz hefyd yn gwrthdroi sloti storiad at dudalennau, fel na chadwa cric anghynnil storioff am amser hir. Ad-dro ffrwd sydd yn gofyn am gysoniad dros 16 eiliw at adnodiad stac annibynnol.
- Deffryd cridd llais: mae deffrydwr ffrwd cridd `block_on` yn gosod cyfrif cyfeiriad a chof deffryd mewn uned gyffredinol gwifren y perchen; nid oes gorchymyn atomig ar deffryd lleol, clymri na chael; dim ond deffrydwr wedi'i glunio i gwifren arall sy'n codi at gyfeiriad cryf ac yn hysbysu drwy faes atomig. Mae deffryd traws-gric yn cael ei derbyn trwy slot croch llais, hebddig lachau ar bob deffryd; wrth dorri, aros hyd nes i signal croch traws-gric yn ystod gael ei gwblhau, yna trosi cyfeiriadau lleol sy'n aros i gyfrif cyfeiriad cryf; caiff deffrydwr hwyr ei ail-drefnu gan y gwifren olaf sydd yn ei gael.
- Gwefr unigol gweithredu: mae'r gweithredydd yn gwneud dim ond un gwefr gweithrediad ymgynllus pob cyfnod; mae tocyni deffryd, symud amser a gyrru tasgau'n aildefnyddio yr un sefyllfa wefr. Cyfnod heb deffryd amser yn samplio cloc yn araf bob 64 dae; cylch anghynnil neu lleol pur yn bellach ddim yn galw cloc pob cyfnod.
- Cylchdro addasyddol a dderfynwyd gan ddeffryd gell: dim ond pan gaiff tocyn gwirioneddol traws-gric ei ddiswyddo, neu bod ffrwd cridd yn gwybod am ddeffryd gell, caiff swyddfa oedi ei ailosod i `SHORT_SPIN_CNT`; os ddim gwaith i'w gael, mae pob cylchdro yn lleihau i hanner. Felly mae cylch I/O crich-singl pur yn bellach heb gylchdro cyn aros y cerrynt, ac yn dal yr ad-drefnu nesaf ar gyfleoedd cynhyrchydd gell.
- Tasgau heb gyfeiriad: tasgau wedi'u deillio drwy gylch cyd-destun cric yn cofnodi dim ond rhif cyd-destun, pwyntydd mewnblwch a genhedigaeth; un cyfrif cyfeiriad llai ar greu ac ar dderfyn; tocyn traws-gric yn mynd yn union i'r mewnblwch hwnnw, heb sbarduno cofrestr clyd. Mae'r mewnblwch yn cael ei aildefnyddio fesul genhedigaeth; tocyni ddiweddari'n dychwelyd at y anfonwr, felly nid yw deffrydwr hwyr yn ysgrifennu i gylch cyd-destun newydd.
- Cwdd barod ddim-cydrannu: cylch sefydlog 2 KB sy'n aros mewn cyledd L1, yn ogystal â sloc gwywo diweddaraf a rhestr gorymddel mewntrwsiadol a ddefnyddia maes pen tasg; ar ôl i'r lledbwynt faddau, mae'r cwdd yn dychwelyd at ei lwyth sefydlog.
- Taimro cyson: olwyn amser pedwar lefel, bitmap 64 slot, yn cymryd 4 KB; caiff yr ail-drefnu nesaf ei chynhyrchu unwaith trwy gylchdroi bitmap a niferu sero ddarn, gan sipsynio pob slot gwag. Gall `with_tick_ns` newid y gradd i 250 µs neu 500 µs; nid yw dosbarth pedwar lefel 64 slot na chymryd 4 KB yn newid, ond mae hyd gell gellir yn ferbynu gyda'r gradd. Mae terfyni amser is-gradd yn mynd drwy lwybr cyflym nanos eiliw cywir; tra heb ddod i ben, rhwystro'r dolen; wrth gado rhwng lefelau, ailddosbarthir y dolen gyfan yn bartï; yn y fath slot, parhau i FIFO. Mae canslo partï dim ond yn ailbwrdd unwaith ar ôl tynnu'r gwerth lleiaf presennol, gan osgoi ailsganiad unigol.
- Cynlawnrhaglen grwp pwysog: mae grwp cynlawnrhaglen cynorthwïol yn dewis trwy amser gweithredu rhithiol lleiaf wedi'i graddio; trosi cyfran yn defnyddio gwrthdro pwynt-sefydlog wedi'i gyfrifo ar gyn, un lluosi-chyflun a symud i'r dde ar gyfer bwydo, heb rannu cyfanrhif; samplio cloc monotonig bob 8 tasg, bwydo fesul tasg ar gyfartaledd partï, gan gadw adlais cyfran ac lleihau galwadau cloc; cricio nad oes defnydd o grwp cynorthwïol yn sipsynio ailosod anghynnil yn llwyr.
- Adennill storioff anghynnil: croch adennill 1 Hz yn symud gyda'r cylch; gellir gan tabl slot, pool buffr neu gyrru ad-drefnu storioff eang anghynnil drwyddi, heb dasg taimr bersonol; mae crochi wedi'u cadw mewn tabl slot dwys â genhedigaeth, difrestru a gwirio bywyd yn amser cyson, llun dae yn aildefnyddio'r un buffr, dim adnodiad mewn gweithrediad sefydlog; mae dosbarth maint anghynnil tabl slot tasg hefyd yn dangos ar y dae hon, ac yn bellach dim ond pan fo sloti storiad go iawn y caiff amser adennill nesaf ei gynnwys mewn terfyn cylchdro.
- Cychwyn blocio anarfer: dim ond y dasg blocio gyntaf sy'n creu gwifren gweithiwr; ar ôl terfyn amser anghynnil, mae gwifreni'n gorffwys eu hunain; cricio nad oes defnydd o allu blocio heb wifreni ar ôl; caiff canlyniad ei drefnu trwy sianel un-gwerth llais; nid yw ymchwiliad y arosydd yn lachau; canslo a chau pool yn cael eu trosi i wall clir.
- Cau trefnus: mae'r gweithredwr yn cau'r gwybodd gwreiddiol yn gyntaf, yna yn canslo tasgau gweithredol, yn clario'r olwyn amser, yn cyfuno threadiau gweithredu, ac yn olaf yn rhyddhau'r gyrchwr; gwybodd hwad yn cwympo ar arwydd wedi cau yn unig.
- `no_std` + `alloc` dau olwyn: mae nodwedd `std` rhagosodol yn darparu cloc system, cychwyn gwifren gweithiwr blocio a chyfieithu gwall llyfrgell safonol; ar ôl cau nodweddion rhagosodol, mae cerrynt cynlawnrhaglen, olwyn amser a mewnblwch tocyni yn cael eu cynnyn llawn, mae cyflwr lleol bellach yn cael ei gludo gan rhyngwyneb slot unedig, gall platfformi metel craidd ddefnyddio `register_bare_tls_hook` i gofrestru ad-alsgawn "rhif cric presennol + pwyntydd slot pob cric", os heb ei gofrestru, dychwelyd i slot statig fewnol cric 0.

## Trefediad ffeiliau

| Ffeil                   | Cynnwys                                                                           |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Crynodeb lefel pecyn a allgofnodiad rhyngwynebau cyhoeddus.                       |
| `src/task/`             | Pen tasg, cyfrif rhagorol cyfeirio, peiriant cyflwr a llawrhesi tasg craidd.       |
| `src/slab.rs`           | Storiad dosbarth maint pob cric, tudalen 16 KiB a chanfod tudalen.  |
| `src/tls.rs`            | Rhyngwyneb slot unedig cyflwr lleol cric, lleol gwifren gwestaiwr a chroch slot metel craidd.   |
| `src/cold_mutex.rs`     | Llwfrwydd llwybr oer: `Mutex` gwestaiwr neu lach cylchdro un eiliw metel craidd.      |
| `src/portable.rs`       | Cydlynu panig, gorlif cyfrif cyfeiriad gororffwms a dychwelyd gwastraff.             |
| `src/waker.rs`          | Tabl gwybo dau lôn, gwybodd cyfran a blwch mewn tocynnau gwasg craidd.            |
| `src/queue/`            | Cylch barod, cadwyn gollwng, budged cydweithredol a chyd-destun craidd.             |
| `src/timer/`            | Olwyn amser, gwreiddiolion ymsugrifo a throsgwylio, trefnu cyfnodol a hoci adilyncu.       |
| `src/blocking.rs`       | Cychwyn gwifren gweithiwr blocio ar ofynniant, gorffwys anghynnil (dim ond `std`).       |
| `src/exec/`             | Cylch gweithredydd, cloc system a drefn cau.                   |
| `src/join.rs`           | Llawes ymun tasg a chlusteiriad canlyniad.                                        |
| `src/comb.rs`           | `join`, `try_join`, `select` a `Either` heb adnodiad. |
| `src/error.rs`          | Rhesymau methiant tasg.                                                           |
| `examples/exec_loop.rs` | Dangosad lawn: deilliad tasgau, gadael, amseru, blocio ac egluro wrth gau.        |

## Defnydd a rhyngwyneb

```rust
//! Cyrru `Executor` ar gefn mwg gwirion: deillio tasgau,
//! gwastraff cydweithredol, aros ar sleep, interval a timeout, dadorolli
//! cau blocio, gosod croch adennill 1 Hz, a dangos pan fo
//! tasg cefndir yn cael ei chanslo.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Cyfrif nifer y daleu adennill a dderbynnir.
struct TickHook {
  /// Nifer y daleu a dderbynnir.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Gosod baner pan gaiff y ffrwd sy'n ei dal ei chael.
struct DropProbe {
  /// Baner wedi'i rhannu â'r gwifren brif.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Gwerth i'w casglu yn y dangos.
struct Summary {
  /// Allbwr dasg wedi'i deillio, darllen drwy `JoinResultExt`.
  joined: u32,
  /// Allbwr dasg wedi'i deillio drwy fynedfa rhydd.
  nested: u32,
  /// Allbwr cau blocio wedi'i dadorolli.
  offloaded: u32,
  /// Nifer y daleu adennill a dderbynnir tra bod y ffrwd cridd yn cysgu.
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
    // Mae tasg wedi'i deillio'n gwastraffu tair gwaith cyn gwerth.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Mae'r fynedfa rhydd yn pwyntio at y cyd-destun mewn i'r gwifren hon.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Mae'r cau blocio'n gweithredu allan o'r cric, a chan y cylch yn dychwelyd y canlyniad.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Un dae bob cyfnod, darparwyd gan yr un olwyn amser 4 KB.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Mae'r cysgu mewnol yn treisio'r terfyn amser, felly mae'r gwrthryfel yn amseru'n gyntaf.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Mae tasg wedi'i chanslo'n adrodd canslo yn hytrach nag allbwr.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Ar ôl i'r cloc modelio gyrraedd cyfnod arall, mae croch 1 Hz yn cael ei chymeryd.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Mae tasg cefndir yn oedi yma; caiff ei chanslo wrth dorri'r gweithredydd.
    // Mae'r prawfwr wedi'i gipio gan y ffrwd, fychan tasg heb ei ymchwilio yn dal yn ei chael.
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

Gweler dangosad lawn yn `examples/exec_loop.rs`, wedi'i redeg ar gefndir prawf penderfynol.

## Rhyngwyneb

### Gweithredwr

Mae `Executor<D, C = SystemClock>` yn enw gwrthrych `ExecutorWithClock<D, C>` o dan `std`, yn rhoi cyd-destun cric a chyrru mewn cysylltiad; dim cloc system ar metel craidd, felly rhaid i `Executor<D, C>` roi math cloc yn glir. Mae un struct gweddgarol yn cario'r ddau adeiladu; mae cylch a drefn cau yn cael eu ysgrifennu unwaith.

- `new`, `with_driver_clock`, `with_clock`: adeiladu gyda chloc system, cloc y gweithredydd ei hun, neu gloc ar hap yn wrthdro; `new` yn unig ar gael o dan `std`.
- `driver`, `ctx`, `local_wake`, `enter`: adennlu'r gyrchwr, y cyd-destun craidd, llawes gwybo cylchol, neu symud i mewn i'r cyd-destun.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: deillio tasg, anfon cau blocio, gosod ei gyfansoddiad cyn creu'r pool; y ddwy olaf yn unig o dan `std`.
- `set_poll_budget`, `poll_budget`: gosod neu darllen swyddfa ymchwiliad; mae `PollBudget` yn rhannu swyddfa tasgau cydweithredol a swyddfa ymchwiliad bŵs defnyddiwr; mae `from_mode` yn mapio `PollMode::BusyPoll` at ffenestr cylchdro dros 50 µs, mae strategaelliad aros arall yn cadw swyddfa torriadau.
- `register_reclaim`, `unregister_reclaim`: ychwanegu neu dynnu croch adfer 1 Hz.
- `block_on`: cyrru ffrwd cridd. Mae pob cyfnod yn gwlan y tocyni traws-gric yn gyntaf, yn symud y olwyn amser a'r dae adennill, yn gweithredu cyfnod o swyddfa cydweithredol; mae llwybr cyflym crich-singl yn mynd yn union i'r cyfnod nesaf pan fo ciaw lleol, tocyni ar gael neu ddeffryd cridd wedi'u gweithredu; dim ond pan fo'r tair yn wag y mae'n aros. Os oes taimr heb ei osod ac mae `has_dirty_reclaim()` yn gwir, pasio `None` at blocio anfeiddiant; yn gwrthdro, aros terfynol yn ôl terfyn amser olaf. Mae penderfyniad ciaw lleol wag yn darllen cyfrif hyd yn unig, heb sbarduno cylch parod. Cyfnod heb derfyn amser, heb groch adennill ac mae'r gweithredydd yn glên yn sipsynio darllen y cloc; mae'r darlleniad yn aros yn y safle lle cafodd ei symud o'r diwethaf; terfyni amser perthnasol a daleu cyfnodol wedi'u gosod yn ddiweddarach yn adnewyddu'r darlleniad gyda'r cloc yn gyntaf, yna datrys i amser absoliwt. Mewngofio o fewn ffrwd sydd wedi'i chyrodd gan ei hun yn adrodd gwall yn uniongyrchol.
- Mae'n gweithredu `Clock` a `LocalSpawn`; mae'r dadluniwr yn cau arwyddion, canslo tasgau, cyfuno threadiau gweithredu a rhyddhau'r gyrchwr mewn trefn sefydlog.

Mae `SystemClock` yn defnyddio `Instant` fel dechrau, darlleniad monotonig mewn nanos eiliw, gan gael system gysgu allan, ar gael yn unig o dan `std`. Ar metel craidd, pasia'r alwyr ei `Clock` ei hun drwy `with_clock`.

### Cyd-destun craidd a thasgau

Mae `CoreContext` yn dal cwdd barod, tabl tasgau gweithredol, olwyn amser, blwch mewn tocynnau gwasg craidd a phael blocio.

- `new`, `with_now_ns`: creu o sero neu o ddarlleniad penodedig.
- `enter`: symud i mewn i'r cyd-destun tan i'r gwyliwr ddadlunio; `spawn` yn deillio tasg.
- `drive_budget`, `drive_until_idle`, `drain_remote`: gweithredu cylch o fuddled cydweithredol, gweithredu tan bod yn wag, neu weithredu tocynnau gweddol ond.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: symud a holi amserlenni; mae `next_deadline_ns` yn darllen storiad sy'n cael ei adnewyddu wrth osod, canslo a symud, mae'r holi ei hun ddim yn morthwyo'r olwyn amser.
- `next_slab_reclaim_ns`: y dae adennill 1 Hz nesaf ar gyfer sloti tasg anghynnil, yn dychwelyd dim ond pan fo sloti storiad.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` yn unig o dan `std`.

Mae `ReadyQueue` yn giaw parod heb adnodiad, hygyrch drwy `CoreContext::ready`, yn cael ei ffurfio o fewnol â `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` a holi hyd; mae `drive_budget` yn dychwelyd `DriveStat { polled, has_more }`. Mae siâp sefydlog yn cael ei ddisgrifio gan gysonion `L1_RING_CAP`, `LIFO_STREAK_MAX` a `COOP_BUDGET`.

Mae `spawn_local` a `try_spawn_local` yn deillio tasgau at y cyd-destun presennol sydd mewn, mae `yield_now` yn gwastraffu unwaith ac yn gadael ail-drefnu at ben FIFO. Mae `RawTask` yn darparu cynlawnrhaglen lefel tasg, canslo, deffryd a chysylltu; mae `TaskSched` yn gysylltiad cynlawnrhaglen a garcharir gan dasg, mae `TaskHdr` yn ben tasg 56 eiliw sefydlog, mae `current_owner_id` yn dychwelyd rhif perchen y gwifren presennol.

Mae tasg cyfuno'n aros am `JoinHandle<T>` wedi'i threfnu i ben FIFO gan hysbysiad gororffoedd yn hytrach nag olwyn deffryd ddiweddaraf: tasgau o'r un lefel sydd wedi gorffen yn aml yn gorffen yn yr un cyfnod, rhedeg y cyfunwr yn gyntaf yn dim ond ei wneud yn blocio eto. Mae `JoinHandle<T>` yn gweithredu `Future<Output = ExecResult<T>>`; o dan `std` mae'r enw gwrthrych hwnnw'n `io::Result<T>`, ar metel craidd mae'n `hio_trait::IoResult<T>` heb adnodiad; darparu `is_finished`, `cancel`, `detach` ac `abort`. Mae `JoinResultExt` yn darparu `exec_error`, `is_cancelled`, `is_panicked` a `unwrap_or_cancel` ar y canlyniad, gan ganiatáu canslo a phanig gael eu gwahaniaethu.

### Amseru

Mae `TimerWheel` yn olwyn amser bitmap pedwar lefel; mae `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` yn gofrestru osod, canslo, symud a holi; mae `SLOT_CNT`, `WHEEL_SPAN` a `NS_PER_TICK` yn disgrifio sloti sefydlog a chynnig gradd rhagosodol; mae `tick_ns` a `span_ns` yn adrodd gradd rhedeg a'r hyd mwyaf a ellir ei gynrychioli. Mae `WHEEL_SPAN` bob amser yn cyfrif fesul gradd (2²⁴ dae), felly `span_ns = WHEEL_SPAN × tick_ns`: 1 ms rhagosodol tua 4.7 awr, 250 µs tua 70 munud, 125 µs tua 35 munud.

Mae `sleep` a `sleep_until` yn dychwelyd `Sleep` â `TimerNode` mewngyffredin, heb storioff yn adnodiad; mae'r nodyn yn cael ei gyrraedd lleol ar y pwrin cyntaf, felly `Timeout` sydd eisoes ar gael, heb ei bwrin yn unig yn ysgrifennu disgrifiad terfyn amser, heb adeiladu nodyn; mae `node` yn dychwelyd `None` cyn ei bwryn gyntaf. Mae `timeout` a `timeout_at` yn dychwelyd `Timeout<F>`, amseru yn adrodd `Elapsed`; mae `interval` yn dychwelyd `Interval`, mae `tick` yn symud fesul cyfnod ac yn sipsynio daleu benderfynol. Mae `Deadline` yn derbyn `Instant` (yn unig `std`) neu darlleniad nanos eiliw.

`register_reclaim`, `try_register_reclaim` a `unregister_reclaim` rheoli crochlynnau adfer 1 Hz sy'n mynedo i'r cyd-destun, gyda chyfnod o `RECLAIM_INTERVAL_NS`; mae cofrestru yn dychwelyd `ReclaimId` gyda gennedlaeth; mae `TimerStat { fired, reclaimed }` yn adrodd nifer y nodedigau a gyffredwyd a nifer y crochlynnau a weithredwyd mewn un tiwt.

`WeakReclaim<T>` yn cofrestru ar ôl ostwng `Rc<T>` i gyfeirnod gwan; ni fydd tiwt adfer yn ymestyn oes y perchennog: mae pob tiwt yn ceisio graddio i gyfeirnod cryf unwaith yn unig, pan mae'r perchennog wedi'i ryddhau mae'n weithlith wag, mae `is_alive` a `has_reclaim` yn dychwelyd `false`, ac mae'r cylch hew yn parcio yn hewlawn ar ei sail. Mae `new` yn gollwng amgylch y perchennog, ac mae `is_alive` yn gwirio bywyddeb yn uniongyrchol.

### Pael blocio

Mae'r cychwyn blocio cyfan dan nodwedd `std`. Mae `BlockingPool` yn creu y gwifren gweithiwr gyntaf ar y `spawn` cyntaf yn unig; gwifreni sydd anghynnil dros `idle_timeout` yn gorffwys eu hunain.

- `new(cfg)`, `with_wake(cfg, wake)`: creu'r poel yn ôl y cyfluniad; mae'r ffynhonnell arall yn dod gyda ffynhonnell dynnu'r cylch.
- `spawn`: cyflwyno cudw ac yn dychwelyd `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: gwylio cyfrifon neu cau'r pael.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: terfyn rhagosodol `DEFAULT_MAX_THREAD`, anghynnil rhagosodol `DEFAULT_IDLE_TIMEOUT`; mae `worker_init` yn groch sy'n cael ei gweithredu unwaith gan bob gwifren gweithiwr cyn y dasg gyntaf; rhagosodol dim-gweithred; gall platfformi ei ddefnyddio i osod cysylltu cric egni-neidra neu QoS cefndir.
- Mae `BlockingHandle` yn gweithredu `Future<Output = io::Result<R>>`, yn darparu `is_finished`, `cancel` ac `abort`; tynnu'r llawes yn canslo'r tasg.
- `spawn_blocking` a `try_spawn_blocking`: cyflwyno cudw i'r cyd-destun presennol a fewngofrodd.

### Gwybo gwasg craidd a gwallau

`WakeDrainQueue` yw blwch derbyn tichnodau ar ochr y ffrwyd y percheniog, mae `set_remote_wake` yn gosod ffynhonnell dynnu'r cylch; mae `WakeReturn` yn delfryn cynhyrchu a roddir i'r ffrwyd pell.

Mae blwch mewn pob cyd-destun craidd wedi'i gofnodi mewn cofrestrys llunau gyda rhif y thread perchen a chyf-destun; nid yw tocynnau tasg yn cael eu hanner ond trwy rhif. Mae'r blwch mewn yn cael ei ddaianfod dim ond wrth gau; tocynnau hwad yn cael eu rhyddhau ar y lle gan y gyrru.

Mae `ExecError` yn gwahaniaethu canslo tasg, panig tasg, gwefr ardderch ac adnif gweithredydd; o dan `std` yn cael ei chyfieithu i `std::io::Error`, ar metel craidd i `hio_trait::IoError`, gyda'r rheswm penodol wedi'i godio mewn maes cod system craidd; felly mae `JoinResultExt` yn dal yn gallu gwahaniaethu canslo a phanig. Mae `TaskWakeRef` yn cadw 8 eiliw llais gorchymyn atomig sero, mae `TaskHdr` yn cadw 56 eiliw, y ddwy yn cael eu gadael gan `assert_size!` cyfnod cynnyn.

## Manylion Arholiad Perfformiad

${ ./bench/detail.md }
