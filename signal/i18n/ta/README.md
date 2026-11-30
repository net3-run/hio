[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio-க்கு தளங்கடிகள் பரவிய செயல்முறை சைகல் கண்காணிப்பு, நேரடி மறுபதிப்பு, மற்றும் நல்லிதழ் நிறுத்த அமைப்பை வழங்கும் நூலகம்.

அடிப்படை நுண அமைப்புகள் `hio_trait::SignalDriver` வழியாக ஒரே சைகல் ஒப்பந்தத்தை வெளியே வழங்குகின்றன. இதன் மேலே, `hio_signal` தள வேறுபாடுகளை மறைத்து, நெடூரல் பல-சைகல் ஓடைகள், ஒருமுறை அசின்க் காத்திருப்பு, ஒரே சேவல் கட்டுப்பாட்டு ஓட்டம் `Control`, குறுக்கதிர் முட்டுமோதல்-இல்லா மறுபதிப்பு மற்றும் நிறுத்த அறிகுறிகள், மற்றும் ஒத்திசைவு-ஏற்பாடு செய்யப்பட்ட அழைப்பு-பின்செயல் கண்காணிப்புகளை வழங்குகிறது.

மறுபதிப்பு மற்றும் நிறுத்தம் ஒப்பந்த மட்டில் இரண்டு குறுக்கிடை நல சைகல் தொகுப்புகளாக உள்ளன: Unix-இல் `SIGHUP` மறுபதிப்புக்கு, Windows-இல் கன்சோல் மூடல் நிகழ்வு நிறுத்தத்திற்கு பயன்படுத்தப்படுகிறது. எனவே, சேவையாளர் செயல்முறைகள் மூடல் சாளரத்தை நேரடி மறுபதிப்பாக தவறாக எடுத்துக்காணாது, தொலைபேசி கட்டிப்பிடிப்பை நிறுத்தமாக தவறாக எடுத்துக்காணாது.

`watch_with`, `ShutdownFlag::watch` அல்லது `ReloadFlag::watch` ஆகியவற்றை அழைப்பதன் மூலம், திரும்பும் முன் இயக்க அமைப்பு சைகல் செயல்படுத்தி பதிவு ஒத்திசைவில் நிறைவு செய்யப்படுகிறது. திரும்பிய உடனே சைகல் வந்தால், பின்தளம் அதை கையாளி வரிசையில் காத்திருக்க வைக்கும்; எனவே அசின்க் செயல்முறை முதல் அமைப்பதற்கு முந்தைய கால இடைவெளியில் இழக்கப்படாது.

## வடிவமைப்பு சிறப்பம்சங்கள்

- தள இடையீட்டுக் குறியீட்டு அமைப்பு இல்லை: தொகுப்பில் `#[cfg]` இல்லை; `SignalDriver` மற்றும் `SignalSet`-ஐ நோக்கி ஒரே மாதிரியாக எழுதப்பட்டுள்ளது.
- தொடர் காத்திருப்பில் சைகல் இழப்பு இல்லை: `Signal` தனது ஆயுள் காலத்திற்குள் சந்தா செய்யப்பட்ட சைகல்களை தொடர்ச்சியாக தங்க வைக்கும்; இரண்டு `recv` விடைகளில் வரும் நிகழ்வுகள் அடுத்த காத்திருப்பில் உடனடியாக திரும்பும்.
- ஒரே கட்டுப்பாட்டு ஓட்டம்: `Control` ஒரு `recv`-இல் மறுபதிப்பு மற்றும் நிறுத்த சைகல்கள் இரண்டையும் பெற்று, சைகல் வகப்பின்படி `ControlEvent`-ஆக தரவுமீன்மை செய்யும்; ஒரே சைகல் இரண்டு தொகுப்புகளிலும் இருந்தால் மறுபதிப்பாக கருதப்படும்.
- குறுக்கதிர் முட்டுமோதல்-இல்லா விசாரணை: `ShutdownFlag` ஒரு-பைட் அணு நிலையைப் பயன்படுத்தி நிறுத்தமும் குறிப்பிட்ட `SignalKind`-வும் பதிவு செய்யப்படுகிறது; `ReloadFlag` முழுமையாக அதிகரிக்கும் தலைமுறை எண்ணைப் பயன்படுத்தி பல கருவிகள் தனித்தனியாக சுட்டியைப் பராமரித்து மறுபதிப்பைச் சோதிக்கின்றன.
- ஒத்திசைவு-ஏற்பாடு ஒற்றையீட்டுத் தடுப்பு: பின்தள கண்காணிப்பினை செயல்முறை உருவாக்கத்திற்கு முன் திறப்பது; தற்போதைய கருவி `hio_exec` செயலிக்குறிப்பாளரை இயக்கவில்லை என்றால், கையாளி உடனடியாக விடுவிக்கப்பட்டு `SignalError::NoRuntime` திரும்பும்.

## கோப்பு அமைப்பு

| கோப்பு              | உள்ளடக்கம்                                                                          |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | தொகுப்பு-மட்டம் சுருக்கம் மற்றும் பொதுவான குறியீடு வெளியீடு.                       |
| `src/error.rs`      | `SignalError` பிழை வரையறை மற்றும் `io::Error` மாற்றம்.                           |
| `src/signal.rs`     | நெடூரல் சைகல் ஓடை `Signal`, ஒருமுறை அசின்க் காத்திருப்பு, மற்றும் ஒரே கட்டுப்பாட்டு ஓட்டம் `Control`. |
| `src/flag.rs`       | நிறுத்த அறிகுறி `ShutdownFlag`, மறுபதிப்பு தலைமுறை `ReloadFlag`, செயல்முறை காவல் `SignalWatch` மற்றும் அழைப்பு-பின்செயல் கண்காணிப்பு. |
| `examples/watch.rs` | சிமுலேஷன் பின்தளத்தில் ஒரே கட்டுப்பாட்டு ஓட்டம், மறுபதிப்பு தலைமுறை விசாரணை மற்றும் நிறுத்த அறிகுறிகளின் விளக்கம். |

## பயன்பாடு மற்றும் இணைப்புகள்

```rust
//! தீர்மான இயல் மதிப்பீட்டு பின்தளத்தில் ஒரே சேவல் கட்டுப்பாட்டு ஓட்டத்தை இயக்கு: ஒரு [`Control`] கையாளியைப் பயன்படுத்தி மறுபதிப்பு மற்றும் நிறுத்த நிகழ்வுகளை அனுப்பு,
//! [`ReloadFlag`] மூலம் குறுக்கதிர் மறுபதிப்பு தலைமுறையைக் கண்காணி, [`ShutdownFlag`] மூலம் நிறுத்த சைகல்களை பதிவு செய்.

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

/// மறுபதிப்பு சைகலுக்காக காத்திருக்கும் விசாரணை கருவியின் மிக அதிக நேரம்.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // இரு அறிகுறிகளும் பங்கிடப்பட்ட அணு நிலைகள்; பணியாளர் கருவிகள் சுதந்திரமான சுட்டிகளுடன் மறுபதிப்பு தலைமுறையை விசாரிக்கலாம், செயலிக்குறிப்பாளர் தொடர்ந்து
  // கண்காணிப்பு கையாளியை வைத்திருக்கும்; கருவிகளைத் தொடங்கும் முன் முதல் தலைமுறையைப் படிக்க, கருவி தாமதமாகத் தொடங்கும் போது முதல் மறுபதிப்பைத் தவறவிடாமல்.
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

  // ஒரு கட்டுப்பாட்டு கையாளி இரு வகை சைகல்களையும் ஒரே நேரத்தில் செயல்படுத்துகிறது: மறுபதிப்பு வந்தால் இயக்கம் தொடரும், நிறுத்தம் வந்தால் முடிவடையும்.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // சைகல் பதிவு முதல் await-க்கு முன் ஒத்திசைவில் நிறைவு செய்யப்படுகிறது; திரும்பிய உடனே வரும் சைகல்கள் பின்தளம் வரிசையில் வைக்கப்படுவதால் இழக்கப்படாது.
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

  // சைகல்களை ஒவ்வொன்றாகச் செலுத்தி, இரண்டு செலுத்தல்களுக்கிடையே செயலிக்குறிப்பாளரை இயக்கவும்; ஒவ்வொரு அனுப்பலும் தனித்தனியாகக் கவனிக்கப்பட உறுதி செய்க.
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

விளக்கம் தீர்மான இயல் மதிப்பீட்டு பின்தளத்தில் இயங்குகிறது; வெளியீடு `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` போல் இருக்கும். `polled` என்பது விசாரணை கருவி கண்டறிந்த தலைமுறை; இரண்டாவது மறுபதிப்பைக் காண அதிக நேரம் எடுக்கும், எனவே `Some(1)` அல்லது `Some(2)` ஆக இருக்கலாம்.

## இணைப்புகள்

### நெடூரல் சைகல் ஓடை

`Signal<D>`-இல் `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` மற்றும் `close` வழங்கப்படுகின்றன.

- `open` தொகுப்பு காலியாக இல்லை மற்றும் அனைத்து சைகல்களும் தற்போதைய பின்தளத்தால் ஆதரிக்கப்படுகிறது என்பதைக் கண்டிப்பாகச் சோதிக்கும்; இல்லாவிடம் `SignalError::EmptySet` அல்லது `SignalError::Unsupported` திரும்பும்.
- `open_supported` கோரிய தொகுப்பை பின்தள ஆற்றல்களுடன் வெட்டுகிறது; வெட்டு காலியாக இருந்தால் `SignalError::Unsupported` திரும்பும்; `shutdown` என்பது `SignalSet::TERM`-க்கு, `shutdown_all` என்பது `SignalSet::SHUTDOWN`-க்கு, `reload` என்பது `SignalSet::RELOAD`-க்கு பொருந்துகிறது.

### ஒருமுறை அசின்க் காத்திருப்பு

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` மற்றும் `reload` ஆகியவை ஒரு `await` காலத்தில் கையாளியை ஏற்பாடு செய்து, திரும்பும்போது அல்லது ரத்து செய்யும்போது விடுவிக்கும். `wait_any` உள்ளீட்டு தொகுப்பைக் கண்டிப்பாகச் சோதிக்கும்; பிற எளிதமைப்பு செயல்பாடுகள் தற்போதைய தளம் ஆதரிக்கும் துணைத்தொகுப்பாக தானாக வடிகட்டும்.

### ஒரே சேவல் கட்டுப்பாட்டு ஓட்டம்

`Control<D>` ஒரு மறுபதிப்பு தொகுப்பையும் ஒரு நிறுத்த தொகுப்பையும் ஒரே கண்காணிப்பு கையாளியில் இணைக்கிறது.

- `open` இயல்புநிலை சேர்ப்பைப் பயன்படுத்துகிறது: `SignalSet::SHUTDOWN` நிறுத்தத்திற்கு, `SignalSet::RELOAD` மறுபதிப்புக்கு.
- `with_set` பயனர் வரையறுத்த இரண்டு தொகுப்புகளை ஏற்கிறது; கூட்டு காலியாக இருந்தால் `SignalError::EmptySet` திரும்பும், பின்தளம் இரண்டையும் ஆதரிக்கவில்லை என்றால் `SignalError::Unsupported` திரும்பும்.
- `set` உண்மையில் ஏற்படுத்தப்பட்ட சைகல் தொகுப்பைத் திரும்பும்.
- `recv` அடுத்த நிகழ்விக்காக காத்திருக்கிறது, `ControlEvent::Reload` அல்லது `ControlEvent::Shutdown(SignalKind)` திரும்பும். தொகுப்புகளுக்கு இடையே வெட்டு இருந்தால் அந்தச் சைகல் `Reload`-ஆகக் கருதப்படும்; எனவே பயனர் தொகுப்புகள் தனித்தனியாக இருக்க வேண்டும், இல்லையெனில் நிறுத்த சைகல் மறுபதிப்பாகத் தாழ்த்தப்படும்.
- ஒரே கையாளியில் ஒரே நேரத்தில் ஒரு `recv` மட்டுமே நடக்க வேண்டும்; இயக்க ஒப்பந்தம் ஒவ்வொரு கையாளிக்கும் ஒரு எழுச்சிப்போக்கியை மட்டுமே பதிவு செய்கிறது.
- `close` கண்காணிப்பு கையாளியை விடுவிக்கும்.

### குறுக்கதிர் நிறுத்த மற்றும் மறுபதிப்பு அறிகுறிகள்

`ShutdownFlag`-இல் `new`, `hit`, `kind`, `set`, `set_kind`, `reset` ஆகியவற்றைவிட, தற்போதைய செயலிக்குறிப்பாளருடன் பிணைக்கப்பட்ட `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` ஆகியவையும் வழங்கப்படுகின்றன.

`ReloadFlag` முழுமையான தலைமுறை எண்மீட்பான்; `new`, `epoch`, `trigger`, `changed`, `watch` மற்றும் `watch_set` வழங்குகிறது. `changed(&mut seen)` தலைமுறை முன்னேறும்போது சுட்டியைப் புதுப்பித்து `true` திரும்பும்; பல கருவிகள் தனித்தனியாக சுட்டிகளை வைத்திருக்கும்போது ஒரே மறுபதிப்பை சுதந்திரமாகக் கவனிக்கலாம்; இரண்டு விசாரணைகளுக்கு இடையே வரும் பல மறுபதிப்புகள் ஒரு காட்சியாக இணைக்கப்படும், ஆனால் தலைமுறை மதிப்பு இழக்கப்படாது.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` மற்றும் `watch_control_with` ஆகியவை `SignalWatch` திரும்பும். `watch_control_with` ஒவ்வொரு `ControlEvent`-க்கும் அழைப்பு-பின்செயல் செய்யும், இது ஒத்திசைவில் `Control`-ஐத் திறந்து நிகழ்வு அடிப்படையில் முன்னேற்றுவதற்குச் சமம். `SignalWatch` இழைகிறதுபோது செயல்முறையைப் பிரித்து கண்காணிப்பைச் சக்திமிக்கதாக வைத்திருக்கும்; `cancel`, `abort` அல்லது `is_finished`-ஐ அழைத்துத் தன்னார்வமாக எதிர்பார்ப்பி மற்றும் நிலையை விசாரிக்கலாம்.

### பிழைகள்

`SignalError` நான்கு நிலைகளை வேறுபடுத்துகிறது: `Io` அடிப்படை அமைப்பு பிழைகளை நேரடியாக முன்னேற்றும், `EmptySet` காலி சைகல் தொகுப்பைக் குறிக்கும், `Unsupported` பின்தளம் கோரிய சைகல்களை ஆதரிக்கவில்லை என்பதைக் குறிக்கும், `NoRuntime` தற்போதைய கருவி `hio_exec` இயக்க பின்னணியில் உள்ளிடவில்லை என்பதைக் குறிக்கும்; மேலும் `From<SignalError> for io::Error` இயற்றப்படுகிறது.
