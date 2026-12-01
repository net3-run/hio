[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Maktaba ya hio kwa kusikiliza ishara za michakato kwenye majukwaa mbalimbali, kupakia upya papo hapo na kuzima kwa utaratibu.

Mifumo tofauti ya uendeshaji hutoa mkataba moja wa ishara kupitia `hio_trait::SignalDriver`. Kwa msingi huu, `hio_signal` huficha tofauti za majukwaa na kutoa mtiririko endelevu wa ishara nyingi, kungojea mara moja kwa njia ya asynchronous, mtiririko moja wa udhibiti wa huduma `Control`, bendera za kupakia upya na kuzima zisizotumia kufuli kati ya nyuzi, pamoja na wasikilizaji wa callback wanaowekwa tayari kwa usawazaji.

Kupakia upya na kuzima ni seti mbili za ishara zinazokinzana tayari katika safu ya mkataba: Unix hutumia `SIGHUP` kwa kupakia upya, huku Windows ikitumia tukio la kufunga console ili kuzima. Kwa hiyo, daemon haitachukua kufunga dirisha kama kupakia upya papo hapo kwa makosa, wala kuchukua kukatika kwa mawasiliano kama kuzima.

Kuita `watch_with`, `ShutdownFlag::watch` au `ReloadFlag::watch` hukamilisha usajili wa kishughulikia ishara cha mfumo wa uendeshaji kwa usawazaji kabla ya kurejeshwa. Hata ishara ikifika mara tu baada ya kurejeshwa, backend huiweka kwenye foleni ya kishikilio, hivyo haipotezi katika kipindi kabla ya kazi ya asynchronous kupangwa kwa mara ya kwanza.

## Mambo muhimu ya muundo

- Bila ukusanyaji masharti unaotegemea jukwaa: kifurushi hakina `#[cfg]`, na kila kitu kimeandikwa kwa kuelekea `SignalDriver` na `SignalSet`.
- Kungojea mfululizo bila kupoteza ishara: `Signal` huhifadhi ishara zilizosajiliwa katika maisha yake yote, na matukio yanayofika kati ya miito miwili ya `recv` hurejeshwa mara moja kwenye kungojea kunachofuata.
- Mtiririko moja wa udhibiti: `Control` hutumia `recv` moja kupokea ishara za kupakia upya na kuzima kwa pamoja, na kuzichanganua kuwa `ControlEvent` kulingana na aina ya ishara; ishara inayokuwa katika seti zote mbili kwa wakati mmoja hushughulikiwa kama kupakia upya.
- Uchunguzi kati ya nyuzi bila kufuli: `ShutdownFlag` hutumia hali ya atomiki ya baiti moja kurekodi kama kuzima kumetokea na `SignalKind` husika, huku `ReloadFlag` ikitumia kizazi kinachoongezeka bila kupungua ili nyuzi nyingi zihifadhi kila moja kielezi chake cha kukagua kupakia upya.
- Kuweka tayari kwa usawazaji kuzuia hali za mbio: kusikiliza kwa backend hufunguliwa kabla ya kuzindua kazi; kama thread ya sasa haiendeshi executor ya `hio_exec`, kishikilio hutolewa mara moja na `SignalError::NoRuntime` hurejeshwa.

## Mpangilio wa faili

| Faili               | Yaliyomo                                                                            |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Muhtasari wa kifurushi na usafirishaji wa alama za umma.                            |
| `src/error.rs`      | Ufafanuzi wa hitilafu `SignalError` na ubadilishaji wa `io::Error`.                  |
| `src/signal.rs`     | Mtiririko endelevu wa ishara `Signal`, kungojea mara moja kwa njia ya asynchronous na mtiririko moja wa udhibiti `Control`. |
| `src/flag.rs`       | Bendera ya kuzima `ShutdownFlag`, kizazi cha kupakia upya `ReloadFlag`, mlinzi wa kazi `SignalWatch` na kusikiliza callback. |
| `examples/watch.rs` | Onyesho la kuendesha mtiririko moja wa udhibiti, uchunguzi wa kizazi cha kupakia upya na bendera ya kuzima kwenye backend ya uigaji. |

## Matumizi na API

```rust
//! Endesha mtiririko moja wa udhibiti wa huduma kwenye backend ya uigaji yenye uhakika: tumia kishikilio kimoja cha [`Control`] kusambaza matukio ya kupakia upya na kuzima,
//! Tumia [`ReloadFlag`] kufuatilia vizazi vya kupakia upya kati ya nyuzi, na [`ShutdownFlag`] kurekodi ishara ya kuzima.

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// Kikomo cha juu cha muda wa kusubiri kwa thread inayochunguza ishara ya kupakia upya.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Bendera zote mbili ni hali za atomiki zinazoshirikiwa; nyuzi za kazi zinaweza kutumia vielezi huru kuchunguza kizazi cha kupakia upya, huku executor ikiendelea kushikilia
  // kishikilio cha kusikiliza; soma kizazi cha awali kabla ya kuzindua thread ili kuepuka kukosa kupakia upya kwa mara ya kwanza ikiwa thread itaanza kuchelewa.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // Kishikilio kimoja cha udhibiti hushughulikia aina zote mbili za ishara: endelea kuendesha inapopokea kupakia upya, na toka inapopokea kuzima.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Usajili wa ishara hukamilika kwa usawazaji kabla ya await ya kwanza; ishara zinazofika mara tu baada ya kurejeshwa huwekwa foleni na backend badala ya kupotea.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // Ingiza ishara moja baada ya nyingine na endesha executor kati ya kila uingizaji, ili kuhakikisha kuwa kila ishara inayowasilishwa inaonekana kivyake.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

Onyesho hili huendeshwa kwenye backend ya uigaji yenye uhakika, na matokeo yake huwa ya umbo kama `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` ni kizazi kilichoonwa na thread inayochunguza; inahitaji kusubiri muda mrefu zaidi ili kuona kupakia upya kwa mara ya pili, hivyo inaweza kuwa `Some(1)` au `Some(2)`.

## API

### Mtiririko endelevu wa ishara

`Signal<D>` hutoa `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` na `close`.

- `open` huthibitisha kwa ukali kuwa seti si tupu na kwamba ishara zote zinaungwa mkono na backend ya sasa; vinginevyo hurejesha `SignalError::EmptySet` au `SignalError::Unsupported` mtawalia.
- `open_supported` huchukua makutano ya seti iliyoombwa na uwezo wa backend; makutano yakiwa matupu, hurejesha `SignalError::Unsupported`; `shutdown` hulingana na `SignalSet::TERM`, `shutdown_all` hulingana na `SignalSet::SHUTDOWN`, na `reload` hulingana na `SignalSet::RELOAD`.

### Kungojea mara moja kwa njia ya asynchronous

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` na `reload` huweka kishikilio tayari wakati wa `await` moja na kukitoa inaporejeshwa au kufutwa. `wait_any` huthibitisha seti ya ingizo kwa ukali; function nyingine za urahisi huchuja kiotomatiki ili kubaki na subset inayoungwa mkono na jukwaa la sasa.

### Mtiririko moja wa udhibiti wa huduma

`Control<D>` huunganisha seti moja ya kupakia upya na seti moja ya kuzima kwenye kishikilio kimoja cha kusikiliza.

- `open` hutumia mchanganyiko chaguomsingi: `SignalSet::SHUTDOWN` kwa kuzima na `SignalSet::RELOAD` kwa kupakia upya.
- `with_set` hupokea seti mbili maalum; muungano ukiwa mtupu hurejesha `SignalError::EmptySet`, na backend isipounga mkono hata ishara moja hurejesha `SignalError::Unsupported`.
- `set` hurejesha seti halisi ya ishara zilizowekwa tayari.
- `recv` hungojea tukio linalofuata na kurejesha `ControlEvent::Reload` au `ControlEvent::Shutdown(SignalKind)`. Seti zikiwa na makutano, ishara hiyo hushughulikiwa kama `Reload`; kwa hiyo, seti maalum zinapaswa kutokutana, vinginevyo ishara za kuzima zitapunguzwa hadi kuwa kupakia upya.
- `recv` moja pekee inapaswa kuwa inaendelea kwa kila kishikilio kwa wakati mmoja; mkataba wa kiendeshaji husajili kiamshaji kimoja tu kwa kila kishikilio.
- `close` hutoa kishikilio cha kusikiliza.

### Bendera za kuzima na kupakia upya kati ya nyuzi

`ShutdownFlag` hutoa `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, pamoja na `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` zinazounganishwa na executor ya sasa.

`ReloadFlag` ni kihesabi cha kizazi kinachoongezeka bila kupungua, na hutoa `new`, `epoch`, `trigger`, `changed`, `watch` na `watch_set`. `changed(&mut seen)` husasisha kielezi kizazi kinapokwenda mbele na kurejesha `true`; nyuzi nyingi zikinawa na vielezi vyao zinaweza kuona kupakia upya kumoja kwa uhuru. Marudio kadhaa ya kupakia upya yanayofika kati ya uchunguzi mara mbili huchanganywa kuwa uangalizi mmoja, lakini thamani ya kizazi haipotezi.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` na `watch_control_with` hurejesha `SignalWatch`. `watch_control_with` hufanya callback kwa `ControlEvent`, sawa na kufungua `Control` kwa usawazaji kisha kusambaza matukio moja baada ya jingine. Inapoharibiwa, `SignalWatch` hutenganisha kazi na kuendesha kusikiliza kuwa halali; pia unaweza kuita `cancel`, `abort` au `is_finished` ili kuondoa uandaaji na kuuliza hali.

### Hitilafu

`SignalError` hutofautisha hali nne: `Io` hupitisha hitilafu za mfumo wa ngazi ya chini bila kuzificha, `EmptySet` huashiria seti tupu ya ishara, `Unsupported` huashiria kuwa backend haiungi mkono ishara zilizoombwa, na `NoRuntime` huashiria kuwa thread ya sasa haijaingia katika muktadha wa utekelezaji wa `hio_exec`; pia hutekeleza `From<SignalError> for io::Error`.
