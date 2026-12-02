# hio_ctrl_c

टर्मिनल इंटरफेस, गेम लूप किंवा रेंडरिंग प्रोग्राम्स सहसा फ्रेमच्या मधल्या वेळी `.await` करू शकत नाहीत; प्रोसेसकडे `Ctrl+C` मिळाल्यावर तो मधल्या टाक्यात थेट बंद केला जातो, आणि टर्मिनल स्थिती पुन्हा आणण्याचा वेळ मिळत नाही.

`hio_ctrl_c` हे [hio](https://crates.io/crates/hio) runtime साठी एकदाच सिग्नल मॉनिटर स्थापन करते, `Ctrl+C` (आणि Unix चे `SIGTERM`) हा एक लॉक-मुक्त लॅंचमध्ये नोंदवतो जो कрос-कोर शेअर करता येतो; बिझनेस कोड प्रत्येक फ्रेमनंतर सक्रियपणे पॉल करतो.

सिग्नल अटक करणे फक्त समाप्तीची वेळ पुढे ढकलते, परत जाण्याची विनंती गिळून नाहीसे करत नाही: सिग्नल आढळल्यावर कॉलर ठरवतो की टर्मिनल पुनर्स्थापित करायचा, प्रगति सेव्ह करायची की थेट बाहेर जायचे.

## वापर

डेमो कोड [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs) मध्ये पाहिला जाऊ शकतो.

चालवण्याचे कमांड: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Ctrl+C येण्याची वाट पाहून परिणाम सांगणे
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` hio runtime मध्ये चालू असणे अनिवार्य आहे; `false` परतल्यास सध्या runtime नाही, अशा वेळी OS ची डिफॉल्ट कृती अपरिवर्तित राहते.

### फ्रेम लूपमध्ये पॉल करणे

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // एका फ्रेमची रचना करून त्यानंतर इंटर्प्शन मिळाले आहे का ते तपासणे
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` फक्त एका acquire read करते, कोणतेही असाइनमेंट किंवा लॉक करत नाही, आणि हॉट पाथमध्ये प्रत्येक फ्रेमसाठी कॉल करता येते.

### कрос-कोर नोटिफिकेशन

`flag()` खालच्या `hio::signal::ShutdownFlag` परत करते; क्लोन खर्च म्हणजे एक रेफरन्स काउंट, इतर एक्झिक्युशन कोर किंवा ब्लॉकिंग थ्रेडकडे पॉल करायला द्यायला येतो.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // flag त्या कोरकडे द्या जो परत जाण्याची जाण घेण्याची गरज असते
  while !flag.hit() {
    // ...
  }
}
```

### बाहेर जाण्याआधी एकदा क्लीनअप करणे

`watch_with` पहिल्यांदा सिग्नल मिळाल्यावर क्लोजर कॉल करते, टर्मिनल पुनर्स्थापित करणे, डिस्क फ्लश किंवा आकडेवारी छापण्यासाठी उपयुक्त; पुनरावृत्ती सिग्नल पुन्हा ट्रिगर करत नाही.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // टर्मिनल पुनर्स्थापित करून प्रगति सेव्ह करणे
  }));
  // मुख्य लूप
}
```

Unix `SIGTERM` देखील एका ساتھ मॉनिटर करायचे असल्यास `watch_shutdown` किंवा `watch_shutdown_with` वापरा.

## इंटरफेस

### CtrlC

क्लोन करायला येणारे लॅंच आणि मॉनिटरिंग इन्ट्री पॉइंट.

- `CtrlC::new()`: आरामातील लॅंच तयार करते, सिग्नल हँडलर स्थापन करत नाही.
- `watch()`: सध्याच्या hio runtime मध्ये `Ctrl+C` मॉनिटर स्थापन करते, स्थापन यशस्वी झाले की का ते परत करते.
- `watch_shutdown()`: अतिरिक्त Unix `SIGTERM` मॉनिटर करते, Windows वर फक्त `Ctrl+C` मॉनिटर करते.
- `hit()`: लॅंच सिग्नल किंवा मॅन्युअल रिक्वेस्टने सेट केले आहे की नाही.
- `set()`: मॅन्युअलपणे सेट करणे, टेस्टिंग, कस्टम की किंवा इतर शटडाउन स्रोत फॉरवर्ड करण्यासाठी उपयुक्त.
- `flag()`: खालच्या `ShutdownFlag` चे क्लोन, इतर कोर पॉल करण्यासाठी.

`watch` / `watch_shutdown` प्रत्येक कॉलमध्ये स्वतंत्र मॉनिटरिंग टास्क स्थापन होते, टास्क सध्याच्या runtime ला नोंदवला जातो, आणि runtime च्या आयुष्यकाळात टिकून राहतो.

### watch_with आणि watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

सध्याच्या runtime मध्ये मॉनिटर स्थापन करते आणि पहिल्यांदा सिग्नल मिळाल्यावर `on_signal` एकदा चालवते. क्लोजर सिग्नल टास्कमध्ये चालतो, ब्लॉक करता येत नाही; असिंक्रोनस क्लीनअप हवा असल्यास चॅनेलद्वारे बिझनेस टास्क जाग करायला हवे.

`false` परतल्यास सध्या hio runtime नाही, मॉनिटर स्थापन झालेले नाही.

## hio::signal शी संबंध

लॅंच थेट `hio::signal::ShutdownFlag` पुनर्वापरतो, दुसरा चॅनेल किंवा लॉक नसतो:

- `CtrlC` फक्त `ShutdownFlag` चा थिन रॅप आहे, `watch` वेळी सध्याच्या runtime ड्राइवर शोधण्याची जबाबदारी घेतो.
- सिग्नल बॅकएंड, डिड्यूप्लिकेशन आणि कрос-कोर वेकअप `hio::signal` देते; हा crate कोणतेही ग्लोबल स्टेट रजिस्टर करत नाही.
- Unix आणि Windows سپोर्ट करतात; इतर टार्गेट्सवर कॉम्पायल टाइम एरर येते.
