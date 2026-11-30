[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio साठी क्रास-प्लॅटफॉर्म प्रॉसेस सिग्नल निरीक्षण, हॉट रीलोड व सुसंगत शटडाउन लायब्ररी.

मजबुत आधारावर विविध ऑपरेटिंग सिस्टम `hio_trait::SignalDriver` द्वारे बाहेर एकसंगत सिग्नल करार पुरवतात. त्यावर, `hio_signal` प्लॅटफॉर्म फरक दडवून टिकाऊ बहु-सिग्नल प्रवाह, एकदाची असिंकप्रतीक्षा, एकसंगत सर्व्हिस कंट्रोल प्रवाह `Control`, क्रास-थ्रेड लॉक-मुक्त रीलोड व शटडाउन फ्लॅग, तसेच सिंक आर्म केलेलं कॉलबॅक निरीक्षण पुरवतो.

रीलोड व शटडाउन करार स्तरावर दोन परस्परवैरी सिग्नल संच आहेत: Unix `SIGHUP` रीलोडसाठी वापरतो, Windows कन्सोल बंद करणारा इवेंट शटडाउनसाठी वापरतो. त्यामुळे डेमन बंद करणारे विंडो हॉट रीलोड समजू शकत नाही, नुकावणीही शटडाउन समजू शकत नाही.

`watch_with`, `ShutdownFlag::watch` किंवा `ReloadFlag::watch` कडे कॉल केल्यास परत येण्यापूर्वी ऑपरेशनल सिस्टम सिग्नल हँडलर नोंदवणी सिंक पूर्ण होते. परत येण्यानंतर तत्काळ आलेले सिग्नलही बॅकएंडने हँडल क्यूपमध्ये ठेवले जातात, असिंक टास्कची पहिली शेड्यूलिंगपूर्वीच्या विंडोमध्ये कधीही गमावले जात नाहीत.

## डिझाइन मुद्दे

- शून्य प्लॅटफॉर्म कंडिशनल कॉम्पायलेशन: पॅकमध्ये `#[cfg]` नाही, `SignalDriver` व `SignalSet` च्या दिशी एकसंगत लिहिलंय.
- सलग प्रतीक्षा सिग्नल गमावत नाही: `Signal` आपल्या आयुऱ्यात सबस्क्राइब केलेले सिग्नल सतत लॉच करतो, दोन `recv` मधील अंतरात आलेले इव्हेंट पुढील प्रतीक्षेत तत्काळ परत येतात.
- एकसंगत कंट्रोल प्रवाह: `Control` एका `recv` मध्ये रीलोड व शटडाउन सिग्नल दोन्ही प्राप्त करतो, सिग्नल प्रकारानुसार `ControlEvent` म्हणून पार्स करतो; एकच सिग्नल दोन्ही संचात आल्यास रीलोड म्हणून हाताळलं जातं.
- क्रास-थ्रेड लॉक-मुक्त पोलिंग: `ShutdownFlag` एका बाइटच्या अटॉमिक स्थितीने शटडाउन झाले का आणि कोणता `SignalKind` हे नोंदवतो, `ReloadFlag` मोनोटोनिक वाढणाऱ्या युगांकद्वारे अनेक थ्रेड्स स्वतःचा कर्सर ठेवून रीलोड तपासतात.
- सिंक आर्म सेल-कंडीशन रोख: बॅकएंड निरीक्षण टास्क डेरिव्हेशनपूर्वी उघडलं जातं; जर सध्याचा थ्रेड `hio_exec` इक्झिक्यूटर चालवत नसेल, तर हँडल तत्काळ सोडला जाईल आणि `SignalError::NoRuntime` परत येईल.

## फाइल लेआउट

| फाइल                | मजकूर                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | पॅक-स्तरीय सार व जाहिर प्रतीद निर्यात.                                                            |
| `src/error.rs`      | `SignalError` त्रुटी व्याख्या व `io::Error` रुपांतरण.                                         |
| `src/signal.rs`     | टिकाऊ सिग्नल प्रवाह `Signal`, एकदाची असिंकप्रतीक्षा व एकसंगत कंट्रोल प्रवाह `Control`.                         |
| `src/flag.rs`       | शटडाउन फ्लॅग `ShutdownFlag`, रीलोड युगांक `ReloadFlag`, टास्क गार्ड `SignalWatch` व कॉलबॅक निरीक्षण. |
| `examples/watch.rs` | सिम्युलेटेड बॅकएंडवर एकसंगत कंट्रोल प्रवाह, रीलोड युगांक पोलिंग व शटडाउन फ्लॅगचा डेमो.                          |

## वापर व इंटरफेस

```rust
//! निश्चित सिम्युलेटेड बॅकएंडवर एकसंगत सर्व्हिस कंट्रोल प्रवाह चालवा: एका [`Control`] हँडलने रीलोड व शटडाउन इव्हेंट डिस्पॅच करा,
//! [`ReloadFlag`] ने क्रास-थ्रेड रीलोड युगांक ट्रॅक करा, [`ShutdownFlag`] ने शटडाउन सिग्नल नोंदवा.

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

/// पोलिंग थ्रेड रीलोड सिग्नलची प्रतीक्षा करण्याची टाइमआउट मर्यादा.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // दोन्ही फ्लॅग शेअर्ड अटॉमिक स्थिती आहेत, वर्क थ्रेड स्वतंत्र कर्सरने रीलोड युगांक पोल करू शकतो, इक्झिक्यूटर हँडल
  // जपून ठेवतो; थ्रेड सुरू करण्यापूर्वी प्रारंभिक युगांक वाचा, थ्रेड उशिरा सुरू झाल्यास पहिली रीलोड गमावण्या टाळा.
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

  // एक कंट्रोल हँडल दोन्ही प्रकारचे सिग्नल समानांतर हाताळतो: रीलोड आल्यास चालू ठेव, शटडाउन आल्यास निघा.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // सिग्नल नोंदवणी पहिल्या await पूर्वी सिंक पूर्ण होते, परत येताच आलेले सिग्नल बॅकएंडने क्यूपमध्ये ठेवले जातात व गमावले जात नाहीत.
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

  // सिग्नल एक एक करून इंजेक्ट करा व दोन इंजेक्शनमधील अंतरात इक्झिक्यूटर चालवा, जेणेकरून प्रत्येक डिलिव्हरी स्वतंत्रपणे ऑब्झर्व्हेड होईल.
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

डेमो निश्चित सिम्युलेटेड बॅकएंडवर चालतो, आउटपुट `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` यांसारखं असतं. `polled` ही पोलिंग थ्रेडने ऑब्झर्व्हेड केलेली युगांक आहे, दुसरी रीलोड दिसण्यासाठी अधिक प्रतीक्षा करावी लागते, त्यामुळे `Some(1)` किंवा `Some(2)` असू शकते.

## इंटरफेस

### टिकाऊ सिग्नल प्रवाह

`Signal<D>` मध्ये `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` व `close` उपलब्ध आहेत.

- `open` संच रिक्त नसून सर्व सिग्नल सध्याच्या बॅकएंडकडे समर्थित आहेत हे कडकपणे तपासतो, अन्यथा वेगवेगळे `SignalError::EmptySet` किंवा `SignalError::Unsupported` परत येतात.
- `open_supported` विचारलेला संच बॅकएंड क्षमतेशी इंटरसेक्ट करतो, इंटरसेक्शन रिक्त असल्यास `SignalError::Unsupported` परत येतो; `shutdown` हे `SignalSet::TERM` शी संबंधित, `shutdown_all` हे `SignalSet::SHUTDOWN` शी, `reload` हे `SignalSet::RELOAD` शी.

### एकदाची असिंकप्रतीक्षा

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` व `reload` एका `await` दरम्यान हँडल आर्म करतात आणि परत येण्यास किंवा कॅन्सेल झाल्यास सोडतात. `wait_any` इनपुट संच कडकपणे तपासतो, इतर सुविधा फंक्शन सध्याच्या प्लॅटफॉर्मवर समर्थित उपसंचात अतिरुपण करतो.

### एकसंगत सर्व्हिस कंट्रोल प्रवाह

`Control<D>` एक रीलोड संच व एक शटडाउन संच एकाच निरीक्षण हँडलमध्ये मॅज करते.

- `open` डीफॉल्ट कॉम्बिनेशन वापरतो: `SignalSet::SHUTDOWN` शटडाउनसाठी, `SignalSet::RELOAD` रीलोडसाठी.
- `with_set` कस्टम दोन संच स्वीकारतो; युनियन रिक्त असल्यास `SignalError::EmptySet` परत येतो, बॅकएंडने एकही समर्थित नसल्यास `SignalError::Unsupported`.
- `set` खरं आर्म केलेले सिग्नल संच परत देतो.
- `recv` पुढील इव्हेंटची प्रतीक्षा करतो, `ControlEvent::Reload` किंवा `ControlEvent::Shutdown(SignalKind)` परत देतो. संचात ओव्हरलॅप असल्यास तो सिग्नल `Reload` म्हणून हाताळला जातो, त्यामुळे कस्टम संच एकमेकांपासून स्वतंत्र ठेवावेत, अन्यथा शटडाउन सिग्नल रीलोडमध्ये डीग्रेड होईल.
- एका हँडलला एका वेळी फक्त एक `recv` on-the-fly असू द्यावा, ड्रायव्हिंग करारप्रमाणे प्रत्येक हँडलला फक्त एक वॉकअर नोंदवला जातो.
- `close` निरीक्षण हँडल सोडतो.

### क्रास-थ्रेड शटडाउन व रीलोड फ्लॅग

`ShutdownFlag` मध्ये `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, व सध्याच्या इक्झिक्यूटरशी बद्ध `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` उपलब्ध आहेत.

`ReloadFlag` ही मोनोटोनिक युगांक काउंटर आहे, `new`, `epoch`, `trigger`, `changed`, `watch` व `watch_set` पुरवते. `changed(&mut seen)` युगांक पुढे गेल्यावर कर्सर अपडेट करून `true` परत देतो; अनेक थ्रेड्स स्वतःचा कर्सर ठेवून समान रीलोड स्वतंत्रपणे ऑब्झर्व्ह करू शकतात, दोन पोलिंगमधील अंतरात आलेल्या अनेक रीलोड एकच ऑब्झर्वेशनमध्ये मॅज होतात, पण युगांक व्हॅल्यू गमावली जात नाही.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` व `watch_control_with` `SignalWatch` परत देतात. `watch_control_with` `ControlEvent` कॉलबॅकने, `Control` सिंक उघडून प्रत्येक इव्हेंट फॉरवर्ड करायला समतुल्य आहे. `SignalWatch` डेस्ट्रॉक्ट झाल्यास टास्क डिटॅच होतो व निरीक्षण सक्रिय राहते, `cancel`, `abort` किंवा `is_finished` टाकून सक्रिय डि-आर्म व स्थिती तपासणीही करता येते.

### त्रुटी

`SignalError` चार प्रकारे विभाजित करतो: `Io` मजबुत आधार सिस्टम त्रुटी पारदर्शकपणे फॉरवर्ड करते, `EmptySet` रिक्त सिग्नल संच दर्शवतो, `Unsupported` बॅकएंड विचारलेला सिग्नल समर्थित करत नाही दर्शवतो, `NoRuntime` सध्याचा थ्रेड `hio_exec` इक्झिक्युशन कॉन्टेक्स्टमध्ये नाही दर्शवतो, व `From<SignalError> for io::Error` implement करते.
