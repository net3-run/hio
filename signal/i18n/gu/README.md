[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio માટે ક્રોસ-પ્લેટફોર્મ પ્રક્રિયા સિગ્નલ મોનિટરિંગ, હોટ રીલોડ અને ગ્રેસફલ શટડાઉન લાઇબ્રેરી.

મૂળભૂત સ્તરે વિવિધ ઓપરેટિંગ સિસ્ટમો `hio_trait::SignalDriver` દ્વારા એકસિત સિગ્નલ કંટ્રૅક્ટ પ્રદાન કરે છે. આની ઊપર, `hio_signal` પ્લેટફોર્મ તફાવતોને ઢંકે છે અને સતત મલ્ટી-સિગ્નલ સ્ટ્રિમ, એક-વારની એસિંક્રેનિયસ વેઇટ, એકસિત સર્વિસ કંટ્રોલ ફ્લો `Control`, ક્રોસ-થ્રેડ લોક-ફ્રી રીલોડ અને શટડાઉન ફ્લેગ, તેમજ સિંક્રોનસ અર્મ્ડ કૉલબેક મોનિટરિંગ પ્રદાન કરે છે.

રીલોડ અને શટડાઉન કંટ્રૅક્ટ સ્તરે બે પરસ્પર-વિરોધી સિગ્નલ સેટ છે: Unix માં `SIGHUP` થી રીલોડ, Windows માં કન્સોલ ક્લોઝ ઇવેન્ટ થી શટડાઉન. તેથી ડેમન પ્રક્રિયા કન્સોલ ક્લોઝ ઇવેન્ટને હોટ રીલોડ તરીકે ખોટું અર્થઘટન કરતી નથી, નાતો HUP ને શટડાઉન તરીકે ખોટું અર્થઘટન કરતી નથી.

`watch_with`, `ShutdownFlag::watch` અથવા `ReloadFlag::watch` કૉલ કરવાથી વાપસા પહેલાં ઓપરેટિંગ સિસ્ટમ સિગ્નલ હેન્ડલર નોંધણી સિંક્રોનસ રીતે પૂર્ણ થાય છે. વાપસા પછી તરતો આવી પહોંચેલો સિગ્નલ પણ બેકએન્ડ દ્વારા હેન્ડલ કતારમાં ગોઠવવામાં આવે છે, એસિંક્રેનિયસ ટાસ્કની પ્રથમ સ્કેડ્યુલિંગ પહેલાંની વિંડોમાં ગુમ થતો નથી.

## ડિઝાઇન મુખ્યબિંદુઓ

- શૂન્ય પ્લેટફોર્મ કન્ડિશનલ કમ્પાઈલિંગ: પૅકેજમાં કોઈ `#[cfg]` નથી, સર્વ `SignalDriver` અને `SignalSet` માટે એકસિત રીતે લખાયેલું છે.
- સતત વેઇટમાં સિગ્નલ ગુમ ન થાય: `Signal` તેની લાઇફટાઇમ દરમિયાન સબસ્ક્રાઇબ કરેલા સિગ્નલને સતત લૅચ રાખે છે, બે `recv` ની વચ્ચે આવેલું ઇવેન્ટ આગળની વેઇટમાં તરત વાપસ કરવામાં આવે છે.
- એકસિત કંટ્રોલ ફ્લો: `Control` એક જ `recv` થી એકસાથે રીલોડ અને શટડાઉન સિગ્નલ મેળવે છે, સિગ્નલ પ્રકાર મુજબ `ControlEvent` તરીકે પારસ કરે છે; એક જ સિગ્નલ બંને સેટમાં હોય ત્યારે તે રીલોડ તરીકે ગણાય છે.
- ક્રોસ-થ્રેડ લોક-ફ્રી પોલિંગ: `ShutdownFlag` એક બાઇટની એટોમિક સ્થિતિથી શટડાઉન થયું કે નહીં અને ચોક્કસ `SignalKind` નો રેકોર્ડ કરે છે, `ReloadFlag` માનવિધેય વધતી એપોક વાપરે છે જેથી બહુ થ્રેડો એકદમ પોતાના કુરસર જાળવે છે અને રીલોડ ચેક કરે છે.
- સિંક્રોનસ અર્મિંગ દ્વારા રેસ-કન્ડિશન અટકાવો: બેકએન્ડ લિસ્ટનર ટાસ્ક ડીરિવેશન પહેલાં ખોલવામાં આવે છે; જો વર્તમાન થ્રેડ `hio_exec` એક્સિક્યુટર ચલાવતું ન હોય, તો હેન્ડલ તરત છોડવામાં આવે છે અને `SignalError::NoRuntime` વાપસાય છે.

## ફાઇલ લેઆઉટ

| ફાઇલ                | સામગ્રી                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | પૅકેજ-સ્તર સારાંશ અને પબ્લિક સિમ્બોલ નિકાસ.                                                            |
| `src/error.rs`      | `SignalError` ત્રુટિ વ્યાખ્યા અને `io::Error` રૂપાંતરણ.                                         |
| `src/signal.rs`     | સતત સિગ્નલ સ્ટ્રિમ `Signal`, એક-વારની એસિંક્રેનિયસ વેઇટ અને એકસિત કંટ્રોલ ફ્લો `Control`.                         |
| `src/flag.rs`       | શટડાઉન ફ્લેગ `ShutdownFlag`, રીલોડ એપોક `ReloadFlag`, ટાસ્ક ગાર્ડ `SignalWatch` અને કૉલબેક મોનિટરિંગ. |
| `examples/watch.rs` | સિમ્યુલેટેડ બેકએન્ડ પર એકસિત કંટ્રોલ ફ્લો, રીલોડ એપોક પોલિંગ અને શટડાઉન ફ્લેગનું ડેમો.                          |

## વપરાશ અને ઇન્ટરફેસ

```rust
//! નિશ્ચિત સિમ્યુલેટેડ બેકએન્ડ પર એકસિત સર્વિસ કંટ્રોલ ફ્લો ચલાવો: એક જ [`Control`] હેન્ડલથી રીલોડ અને શટડાઉન ઇવેન્ટ ડિસ્પેચ કરો,
//! [`ReloadFlag`] થી ક્રોસ-થ્રેડ રીલોડ એપોક ટ્રેક કરો, [`ShutdownFlag`] થી શટડાઉન સિગ્નલનો રેકોર્ડ કરો.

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

/// પોલિંગ થ્રેડ રીલોડ સિગ્નલ માટે રાહ જોવાની ટાઇમઆઉટ સીમ.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // બંને ફ્લેગો શેર્ડ એટોમિક સ્થિતિ છે, વર્કર થ્રેડો સ્વતંત્ર કુરસરથી રીલોડ એપોક પોલ કરી શકે છે, એક્સિક્યુટર વધારે
  // લિસ્ટનર હેન્ડલ રાખી રહે છે; થ્રેડ શરૂ કરવા પહેલાં પ્રારંભિક એપોક વાંચો, જેથી થ્રેડ પાછળથી શરૂ થાય ત્યારે પ્રથમ રીલોડ ખોટી ન થાય.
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

  // એક જ કંટ્રોલ હેન્ડલ બંને પ્રકારના સિગ્નલો સાથે કામ કરે: રીલોડ મળે તો ચાલુ રહો, શટડાઉન મળે તો બહાર નીકળો.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // સિગ્નલ નોંધણી પ્રથમ await પહેલાં સિંક્રોનસ રીતે પૂર્ણ થાય છે, વાપસા પછી તરત આવી પહોંચેલો સિગ્નલ બેકએન્ડ દ્વારા કતારમાં ગોઠવવામાં આવે છે અને ગુમ થતો નથી.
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

  // સિગ્નલો એક-એક રીતે ઇન્જેક્ટ કરો અને બે ઇન્જેક્શન વચ્ચે એક્સિક્યુટર ચલાવો, જેથી દરેક ડિલિવરી ખાસીતરિકે નિરીક્ષિત થાય.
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

ડેમો નિશ્ચિત સિમ્યુલેટેડ બેકએન્ડ પર ચલાવાય છે, આઉટપુટ જેવું હોય: `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` એ પોલિંગ થ્રેડ દ્વારા નિરીક્ષિત એપોક છે, વધુ સમય રાહ જોવાથી દ્વિતીય રીલોડ દેખાય, તેથી તે `Some(1)` અથવા `Some(2)` હોઈ શકે છે.

## ઇન્ટરફેસ

### સતત સિગ્નલ સ્ટ્રિમ

`Signal<D>` માં `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` અને `close` ઉપલબ્ધ છે.

- `open` સેટ ખાલી નથી અને બધા સિગ્નલો વર્તમાન બેકએન્ડ દ્વારા સપોર્ટેડ છે તે ચકાસે છે, નહીંતર અલગ-અલગ `SignalError::EmptySet` અથવા `SignalError::Unsupported` વાપસાય છે.
- `open_supported` રિક્વેસ્ટ કરેલા સેટ અને બેકએન્ડ ક્ષમતાનો પરસ્પર મંત્રી કાઢે છે, પરસ્પર મંત્રી ખાલી હોય ત્યારે `SignalError::Unsupported` વાપસાય છે; `shutdown` એ `SignalSet::TERM` ની ઓળખ છે, `shutdown_all` એ `SignalSet::SHUTDOWN` ની ઓળખ છે, `reload` એ `SignalSet::RELOAD` ની ઓળખ છે.

### એક-વારની એસિંક્રેનિયસ વેઇટ

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` અને `reload` એક જ `await` દરમિયાન હેન્ડલ અર્મ કરે છે અને વાપસા કે રદ્દી વખતે છોડે છે. `wait_any` ઇનપુટ સેટની ચોકસાઈથી ચકાસણી કરે છે, બાકીના કન્વીનિયન્સ ફંક્શન વર્તમાન પ્લેટફોર્મ દ્વારા સપોર્ટેડ ઉપ-સેટમાં સ્વચાલિત રીતે ફિલ્ટર કરે છે.

### એકસિત સર્વિસ કંટ્રોલ ફ્લો

`Control<D>` એક રીલોડ સેટ અને એક શટડાઉન સેટને એક જ લિસ્ટનર હેન્ડલમાં ભેગા કરે છે.

- `open` ડિફૉલ્ટ કમ્બિનેશન વાપરે છે: `SignalSet::SHUTDOWN` શટડાઉન માટે, `SignalSet::RELOAD` રીલોડ માટે.
- `with_set` કસ્ટમ બે સેટ્સ માન્ય છે; જો સાંજોયન (union) ખાલી હોય તો `SignalError::EmptySet` વાપસાય છે, જો બેકએન્ડ કોઈ પણ સિગ્નલ સપોર્ટ ન કરતું હોય તો `SignalError::Unsupported` વાપસાય છે.
- `set` વાસ્તવિકમાં અર્મ થયેલો સિગ્નલ સેટ વાપસે છે.
- `recv` આગળના ઇવેન્ટ માટે રાહ જોય છે, `ControlEvent::Reload` અથવા `ControlEvent::Shutdown(SignalKind)` વાપસે છે. જો સેટોમાં પરસ્પર મંત્રી હોય તો તે સિગ્નલ `Reload` તરીકે ગણાય છે, તેથી કસ્ટમ સેટો પરસ્પર-અલગ રાખવા જોઈએ, નાતો શટડાઉન સિગ્નલ રીલોડ તરીકે ઘટાડાયું થઈ જશે.
- એક જ હેન્ડલ પર એકસાથે માત્ર એક જ `recv` હાલમાં હોવો જોઈએ, ડ્રાઇવર કંટ્રૅક્ટ પ્રમાણે દરેક હેન્ડલ માટે માત્ર એક વૉકર નોંધાય છે.
- `close` લિસ્ટનર હેન્ડલ છોડે છે.

### ક્રોસ-થ્રેડ શટડાઉન અને રીલોડ ફ્લેગ

`ShutdownFlag` માં `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, તેમજ વર્તમાન એક્સિક્યુટર સાથે જોડાયેલા `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` ઉપલબ્ધ છે.

`ReloadFlag` એક માનવિધેય એપોક કાઉન્ટર છે, જે `new`, `epoch`, `trigger`, `changed`, `watch` અને `watch_set` પ્રદાન કરે છે. `changed(&mut seen)` એપોક આગળ વધે ત્યારે કુરસર અપડેટ કરે છે અને `true` વાપસે છે; બહુ થ્રેડો પોતાના કુરસર રાખી એક જ રીલોડનું સ્વતંત્ર નિરીક્ષણ કરી શકે છે, બે પોલ વચ્ચે આવેલી બહુ રીલોડો એક જ નિરીક્ષણમાં મળી જાય, પરંતુ એપોક મૂલ્ય ગુમ થતું નથી.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` અને `watch_control_with` `SignalWatch` વાપસે છે. `watch_control_with` `ControlEvent` પ્રમાણે કૉલબેક કરે છે, જે સિંક્રોનસ રીતે `Control` ખોલવા અને દરેક ઇવેન્ટ વધે ટ્રાન્સફર કરવા સમતૂલ્ય છે. `SignalWatch` ની વિનશ્ચતિ વખતે ટાસ્ક અલગ પડે છે અને લિસ્ટનિંગ પ્રભાવશાળી રહે છે, `cancel`, `abort` અથવા `is_finished` કૉલ કરી સક્રિય રીતે સંરક્ષણ દૂર કરી શકાય અને સ્થિતિ પૂછી શકાય.

### ત્રુટિ

`SignalError` ચાર પ્રકારની સ્થિતિ અલગ કરે છે: `Io` મૂળભૂત સિસ્ટમ ત્રુટિ પારદર્શક રીતે ફૉરવર્ડ કરે છે, `EmptySet` ખાલી સિગ્નલ સેટ દર્શાવે છે, `Unsupported` બેકએન્ડ રિક્વેસ્ટ કરેલો સિગ્નલ સપોર્ટ નથી કરતો તે દર્શાવે છે, `NoRuntime` વર્તમાન થ્રેડ `hio_exec` એક્સિક્યુશન કોન્ટેક્સ્ટમાં નથી તે દર્શાવે છે, અને `From<SignalError> for io::Error` અમલ કરે છે.
