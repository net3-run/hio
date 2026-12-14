# hio

प्रति-कोअर सिंगल-थ्रेड असिंक्रोनस रनटाइम फसाड. ॲप्लिकेशन फक्त या एकाच crate वर अवलंबून आहे; प्लॅटफॉर्म बॅकएंड कंपाइल-टाइमला स्थिरपणे निवडला जातो: Linux साठी io_uring किंवा epoll, macOS साठी kqueue, Windows साठी IOCP, आणि बेअर-मेटलसाठी बोर्डने पुरवलेला completion ring.

पॅकेजचे नाव आणि लायब्ररीचे नाव दोन्ही `hio` आहे. शेड्युलिंग ग्रुप, चॅनेल-प्रकार टॅग आणि kTLS रूपांतरणे यांसारखी वायरिंग चिन्हे `#[doc(hidden)]` म्हणून चिन्हांकित केली आहेत; `DriverCfg`, `PollMode` यांसारखे बॅकएंड करार आता `hio::r#trait` द्वारे उघड केले जातात, आणि सार्वजनिक पृष्ठभाग खालील मॉड्यूल्सनुसार आहे.

प्रत्येक स्तर आवश्यकतेनुसार सुरू केला जातो: नेटवर्किंग (TCP/UDP/UDS), फाइल, DNS, TLS, HTTP क्लायंट, सिग्नल्स, टायमर्स, क्रॉस-कोर शेड्यूलिंग व चॅनेल. ग्लोबल वर्क-स्टीलिंग नाही, तसेच क्रॉस-कोर शेअर्ड स्टेटही नाही; प्रत्येक कोरकडे आपले स्वतःचे ड्राइव्हर, बफर पूल आणि टास्क क्यूलू आहे, क्रॉस-कोर केवळ मेसेज व वेकअपद्वारे सहकार्य होते.

## मूळ वैशिष्ट्ये

- एकमात्र अवलंबन: ॲप्लिकेशन फक्त `use hio::...` लिहिते, बॅकएंड आणि डोमेन पॅकेज फीचर्सद्वारे स्थिरपणे संयोजित केले जातात, प्लॅटफॉर्म निवड प्रत्येक कॉलवर येत नाही.
- प्रत्येक-कोर एक्सक्लूसिव्ह: एक `Runtime` एक कोर चालवतो, टास्कना `Send` आवश्यक नाही, ड्राइव्हर, बफर पूल आणि क्यूलू हे थ्रेड-पार जात नाहीत.
- स्थिर प्लॅटफॉर्म उपनावे: `PlatPlatform`, `PlatDriver` आणि `PlatTopo` कंपाइल-टाइमला लक्ष्य प्रणालीशी बांधले जातात, व्यवसायिक कोड यांच्या आधारे मोनोमॉर्फाइझ होतो; `PlatWake` हे `local_wake` ने परत केलेले वेकअप हँडल आहे.
- हार्डवेअर टियर: `RuntimeBuilder` प्रीसेट व हार्डवेअर डिटेक्शननुसार रिंग डेप्थ, वेटिंग मोड आणि ब्लॉकिंग पूल लिमिट व्युत्पन्न करते, `Runtime::profile` प्रत्यक्ष प्रभावी मूल्ये सूचित करते.
- द्विमोड एंट्रीपॉइंट: `Runtime::block_on` मॅन्युअल ड्राइव्ह, `#[hio::main]` आणि `#[hio::test]` कम्पाईल काळात सिंगल-कोर किंवा सममित मल्टी-कोर एंट्रीपॉइंट संयोजित करतात.
- ऑर्थोगोनल फीचर्स: नेटवर्किंग, फाइल, DNS, TLS, HTTP, सिग्नल्स, चॅनेल, क्रॉस-कोर मेश - प्रत्येक स्वतंत्रपणे गेटेड आहे; सुरू न केलेले स्तर dependency graph मध्ये येत नाहीत.
- बेट-मशीन फेसाड: `target_os = "none"` खाली `#![no_std]` + `alloc` ने कम्पायल केले जाते, डोमेन टायप्स राखले जातात, होस्ट-एक्सक्लूसिव्ह `Runtime` काढले जाते.

## वापरा आणि इंटरफेस

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // सिंगल-कोर रनटाइम तयार करा, इव्हेंट लूप सध्याच्या थ्रेडशी बद्ध.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // टास्कना Send आवश्यक नाही, Rc व RefCell इतर सिंगल-थ्रेड स्टेट कॅप्चर करता येते.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### सिंगल-कोर रनटाइम

`Runtime::new` डिफॉल्ट कॉन्फिगुरेशनने तयार करते; बॅकएंड, टियर किंवा कोर बाइंडिंग निर्दिष्ट करायची असेल तेव्हा `RuntimeBuilder` वापरा.

- `RuntimeBuilder::new`: डिफॉल्ट `Backend::Auto`, `ProfilePreset::Balanced`, कोर बाइंडिंग नाही.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` आणि `Iocp`; सध्याच्या प्लॅटफॉर्मवर समर्थित नसलेला लूप निर्दिष्ट केल्यास `build` `Unsupported` परत करते.
- `preset` / `profile`: टियर निवडा, किंवा प्रि-डिवायर्ड `HardwareProfile` थेट इन्स्टॉल करा.
- `pin_cpu` / `pin_li` / `numa_local`: एक लॉजिकल कोर, कोरांचा गट किंवा जवळचा NUMA नोड बाइंड करा.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: टाइम व्ह्हील टिक व रिंग जिओमेट्री.
- `build`: `Runtime` तयार करते; कर्नेलने रिजेक्ट केलेल्या पॉलिंग किंवा रजिस्ट्रेशन बॅकफॉल करतात, आणि `profile` त्यांची प्रामाणिक रिपोर्टिंग करते.

`Runtime` खालील देते:

- `block_on`: सध्याच्या थ्रेडवर एक future चालवतो, एंट्रीदरम्यान अ‍ॅक्टिव्ह ड्राइव्हर कॉन्टेक्स्ट इन्स्टॉल करते.
- `spawn` / `spawn_in`: `!Send` टास्क या कोअरच्या शेड्युलिंग ग्रुपमध्ये रांगेत ठेवतात आणि प्रतीक्षा करण्यायोग्य `JoinHandle` परत करतात; शेड्युलिंग ग्रुप आणि शेअर ट्यूनिंग घटक `hio::rt::tuning` मधून वापरले जातात.
- `spawn_blocking`: ब्लॉकिंग क्लोजर या कोरच्या लेझी-स्टार्ट वर्क-थ्रेड पूलकडे देते.
- `set_group_share` / `group_share`: शेड्यूलिंग ग्रुपचे फेयर शेअर समायोजित करा.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: या कोरचा ड्राइव्हर, क्षमता, टियर आणि वेकअप हँडल वाचा.
- `current_driver` / `try_current_driver`: रनटाइम अ‍ॅटीर सध्याच्या कोरचा ड्राइव्हर घ्या.

### सिग्नल आणि Ctrl+C

`hio::signal` सिग्नल स्ट्रीम, एकदाची प्रतीक्षा, ओवरराइड आणि शटडाउन लॅच, तसेच सध्याच्या रनटाइमशी गुपतपणे बाइंड केलेला Ctrl+C एंट्री पॉइंट उघड करतो. `ShutdownFlag` Ctrl+C (`watch_ctrl_c_shutdown` मध्ये Unix च्या `SIGTERM` चीही समावेशना असते) ला कोरमध्ये सामायिक करता येणाऱ्या लॅचमध्ये नोंदवते; प्रतीक्षा करता न येणाऱ्या फ्रेम लूपला फक्त प्रत्येक फ्रेम दरम्यान `hit` चे पोलिंग करणे पुरेसे असते.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // रनटाइमच्या बाहेर कॉल केल्यास त्रुटी परत येते; आता ते false मध्ये कॉलप्स केले जात नाही.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // टर्मिनल पुनर्स्थापित करा, सारांश प्रिंट करा आणि नंतर बाहेर पडा.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: लॅच तयार करणे, पोलिंग करणे, सिग्नल प्रकार वाचणे, हस्तचालितपणे सेट करणे आणि रीसेट करणे.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: सध्याच्या रनटाइमवर अनुक्रमे Ctrl+C आणि शटडाउन सिग्नल लिसन करणे, पाठवणी आधीच असलेल्या लॅचमध्ये नोंदवून बॅकएंड `SignalWatch` परत देणे; रनटाइमच्या बाहेर कॉल केल्यास त्रुटी परत येते.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: पहिल्या पाठवणीच्या वेळी एकदा कॉलबॅक चालवणे; टास्क अजूनही सध्याच्या रनटाइमला अधीन राहते.

`SignalWatch` डिस्कार्ड केल्यास फक्त हँडल अनरजिस्टर केला जातो; लिसनिंग टास्क रनटाइमसह जिवंत राहते; रद्द करण्याची गरज असल्यास त्याचा `abort` कॉल करा.

### स्थिर बफर

`hio::fs` बॅकएंडने आधीच अंमलात आणलेले नोंदणीकृत बफर वाचन/लेखन उघड करतो; कॉलरला `io_uring` प्रकार नाव देण्याची गरज नाही:

- `fixed_buf`: सध्याचा ड्रायव्हर नोंदणीकृत बफरला स्थिर (fixed) करतो का; `epoll`, `kqueue` आणि IOCP `false` परत करतात, बेअर-मेटल हा फसाड-संच पुरवत नाही.
- `register_buf_li` / `unregister_buf_li`: सलग मेमरीचा एक भाग स्थिर बफर म्हणून नोंदणी करा; नोंदणीच्या काळात हा मेमरीचा भाग मुक्त करू नये किंवा पुन्हा वाटप करू नये.

नोंदणी केल्यानंतर, सामान्य `read_at` / `write_at` संपूर्ण बफर एखाद्या नोंदणी स्लॉटमध्ये बसत असल्यास स्वयंचलितपणे `READ_FIXED` / `WRITE_FIXED` वापरतील; बाहेर राहणारे बफर सामान्य मार्गानेच पुढे जातात. स्थिर ट्रान्सफर तरीही बफरची मालकी सोबत घेतात; future रद्द झाल्यास ड्रायव्हर बफर पूर्ण होईपर्यंत राखून ठेवतो, म्हणून अतिरिक्त raw pointer इंटरफेसची गरज नसते. नोंदणी अयशस्वी होण्याचे सामान्य कारण कर्नलची locked-memory मर्यादा असते; अशा वेळी `fixed_buf` तरीही `true` असतो, त्यामुळे कॉलरने `register_buf_li` च्या रिटर्न मूल्यानुसार पुढे नोंदणी सुरू ठेवायची की नाही हे ठरवावे. `unregister_buf_li` हे `unsafe` आहे: सर्व स्थिर ट्रान्सफर पूर्ण झाल्यानंतरच नोंदणी रद्द करणे आवश्यक आहे.

### मल्टी-कोर आणि मॅक्रो इन्ट्री

`run_each` प्रत्येक कोरसाठी बाइंड केलेला `Runtime` तयार करते, त्याच क्लोजरवर सिमेट्रिक चालवते, शेवटी कोर-ऑर्डरनुसार निकाल संकलन करते.

```rust
use hio_trait::Placement;

// ४ कोर आपापली index परत करतात.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` आणि `#[hio::test]` हे [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) द्वारे `macro` फीचरखाली पुनर्निर्यात केले जातात. डिफॉल्ट `mode = "master"`; `mode = "each"` असताना प्रत्येक कोरवर एक कॉपी चालते आणि 0-व्या कोरचे मूल्य परत होते.

```rust
use std::io;

// कम्पायल-टाइमवर सिंगल-कोर इन्ट्री जुळवले जाते.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP सर्व्हर

`srv` फीचर सक्रिय केल्यानंतर, `hio::srv` हे `hio_srv` सध्याच्या प्लॅटफॉर्म ड्रायव्हरशी स्थिरपणे बाइंड करते आणि सध्याच्या रनटाइमचा गुपतपणे मिळवणारे `Server::bind` व `with_ctrl_c` उपलब्ध करून देते:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // लिसनिंग पत्ता रनटाइम कोअरवर बाइंड केला जातो आणि त्यासोबत Ctrl+C लॅचही इंस्टॉल होतो.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: सध्याच्या रनटाइम कोअर, स्पष्टपणे निर्दिष्ट नेटवर्क कोअर किंवा आधीच लिसन केलेल्या सॉकेटशी बाइंड करणे.
- `with_ctrl_c`: फक्त `serve` द्वारे एकदा सक्रिय केलेला Ctrl+C / `SIGTERM` मॉनिटरिंग इंस्टॉल करणे; हे `ShutdownFlag::new()` पासवण्यास समतुल्य आहे.
- `as_inner` / `into_inner`: ड्रायव्हर पॅरामीटर स्पष्ट असलेला `hio_srv::Server` परत मिळवणे.
- `with_tls` आणि `serve_h3` अनुक्रमे `srv-tls` व `srv-h3` फीचर्सद्वारे सादर केले जातात.

### हार्डवेअर टियर

`ProfilePreset` मध्ये `Balanced`, `Latency`, `Throughput` आणि `LowMemory` आहेत. `Runtime::profile` ड्राइव्हरने प्रत्यक्ष स्वीकारलेली रिंग डेप्थ, `poll_mode`, `napi`, `page_byte` इत्यादी परत करते; कर्नेलने रिजेक्ट केलेली रिक्वेस्ट बॅकफॉल मूल्यांदेखतेत, रिक्वेस्ट मूल्य प्रमाणीत केले जात नाही.

### मॉड्यूल re-export

`hio::buf`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::cert`、`hio::req`、`hio::srv`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` आणि `hio::tty` वैशिष्ट्यनुसार संबंधित crate चे प्रकार प्रकट करतात. `hio::rt` मध्ये `Runtime`、`CoreCtx`、`run_each` आणि स्थिर प्लॅटफॉर्म उपनाम (यात `PlatWake` समाविष्ट) आहेत; त्याचा `tuning` उपमॉड्यूल शेड्यूलिंग ग्रुप, प्रतिस्पर्धा आणि कोअर स्थिती समायोजन प्रकट करतो; `hio::r#trait` मध्ये `DriverCfg`、`PollMode` आणि `SetupTier` हे बॅकएंड कॉन्ट्रॅक्ट आहेत. `hio::time` मध्ये `sleep`、`timeout`、`interval`、`TimerSlot` आणि वॉल-क्लॉक वाचन आहे; `hio::slab` हे इनव्हेसिव्ह लिंक्ड लिस्ट, `WakerSlot`, `WeakHookList` आणि विलंबित को यांचे अतिरिक्त पुनरुत्सर्जन करते; `hio::buf` हे `ManagedBuf` आणि पूल्ड कॉपी प्रिमिटिव्ह यांचे अतिरिक्त पुनरुत्सर्जन करते; `hio::sync` मध्ये `watch` ब्रॉडकास्ट चॅनल आहे; `hio::topo` मध्ये टॉपॉलॉजी शोध, उपलब्ध कोअर यादी आणि कोअर बॉइंडिंग आहे. `hio::tcp` मध्ये तसेच `listen`、`listen_reused`、`connect` आणि `connect_host` आहेत; `hio::idle` हे `idle` वैशिष्ट्याखाली `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with` आणि `idle_set_on` प्रदान करते; `hio::dns` हे `tcp` वैशिष्ट्याखाली `connect_happy` आणि `connect_happy_with` पुनरुत्सरण करते; `hio::tls` हे `TlsSplit`、`TlsReadHalf`、`TlsReadIo`、`TlsWriteHalf` आणि `ktls_compiled` पुनरुत्सरण करते; `hio::cert` हे `cert` वैशिष्ट्याखाली `hio_cert` आणि `hio_cert_trait` चे एकत्रित पुनरुत्सरण करते; `hio::signal` मध्ये तसेच `ShutdownFlag`、`ReloadFlag`、`PlatSignal`、`PlatControl`、`open_signal`、`open_control`、`watch_reload` आणि `watch_ctrl_c*` आहेत. थ्रेड कॉन्टेक्स्ट एक्सेसर आणि जगृतिनंतर हुक एकात्मिकपणे crate मूळाकडून घेण्यात येतात: `current_driver`、`current_net_core`、`current_resolver` (आणि त्यांच्या `try_` रूपांसह) आणि `register_wake_hook` / `unregister_wake_hook`.

## feature गेटिंग

| feature    | सादृश्य सुरू                    | नवीन क्षमता                                         |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| डीफॉल्ट       | `macro`, `epoll`, `uring`       | `Runtime`, प्लॅटफॉर्म अलियास, मॅक्रो एंट्री व डीफॉल्ट इव्हेंट लूप            |
| `macro`    | नाही                            | `#[hio::main]`、`#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`、`MockRuntimeBuilder`、`run_each_mock` |
| `sync`     | नाही                            | `hio::sync` सिंगल-कोर सिंक्रोनस प्रिमिटिव्ह                             |
| `mesh`     | नाही                            | `hio::mesh` क्रॉस-कोर शेड्युलिंग                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` ब्लॉकिंग आणि असिंक्रोनस चॅनेल                           |
| `net`      | बॅकएंड `net`                      | `hio::net` सोकेट बेसलेअर                                |
| `tcp`      | `net`                           | `hio::tcp` TCP फ्लो आणि लिस्टनिंग                              |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` उच्च-घनतेचे आइडल TCP बॅच लिसनिंग (सामान्य हॉट-पाथवर शून्य ओव्हरहेड) |
| `udp`      | `net`                           | `hio::udp` डेटाग्राम आणि बॅच पाठवणे/वाचणे                          |
| `uds`      | `net`                           | `hio::uds` Unix डोमेन सोकेट                             |
| `dns`      | `net`、`udp`、`sync`            | `hio::dns` रिझॉल्वर                                    |
| `fs`       | बॅकएंड `fs`                       | `hio::fs` असिंक्रोनस फाइल्स                                   |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` यूझर-स्पेस TLS स्ट्रीम                             |
| `cert`     | `tls`、`hio_cert`、`hio_cert_trait` | `hio::cert` एक-कोअर डायनामिक प्रमाणपत्र कॅश आणि लोडिंग कॉन्ट्रॅक्ट               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | हँडशेकनंतर पर्यायी कर्नेल TLS अनअफ्लोडिंग                            |
| `req`      | `tcp`、`dns`、`tls`、`fs`       | `hio::req` HTTP क्लायंट                               |
| `req-json` | `req`                           | JSON रिक्वेस्ट बॉडी                                 |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP सर्व्हर                              |
| `srv-mw`   | `srv`                          | `hio::srv` सामान्य HTTP मिडलवेअर                          |
| `srv-tls`  | `srv`、`tls`                   | सर्व्हर TLS हँडशेक                                      |
| `srv-h2`   | `srv`                           | HTTP/2 सर्व्हर                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 सर्व्हर                                        |
| `srv-cert` | `srv-tls`、`cert`              | SNI नुसार प्रमाणपत्र डायनामिकपणे रिझॉल्व्ह करणारा TLS सर्व्हर                      |
| `signal`   | `hio_signal`, बॅकएंड `signal`     | `hio::signal` सिग्नल प्रवाह                                 |
| `shm`      | `hio_queue`                     | `hio::shm` शेअर्ड मेमरी                                  |
| `watch`    | बॅकएंड `watch`                    | `hio::watch` डिरेक्टरी आणि माउंट वॉचिंग                          |
| `proc`     | बॅकएंड `proc`                     | `hio::proc` सबप्रोसेस                                   |
| `tty`      | बॅकएंड `tty`                      | `hio::tty` टर्मिनल माहिती                                  |
| `ext`      | `hio_fs`                       | `hio_fs::ext` फाइल-सिस्टम विस्तारासाठी सोयीच्या फंक्शन्स                    |
| `bare`     | `hio_bare`                      | बेअर-मेटल बॅकएंड                                             |
| `full`     | `macro`、`sync`、`mesh`、`chan`、`idle`、`tcp`、`udp`、`uds`、`shm`、`watch`、`ext`、`proc`、`tty`、`signal`、`dns`、`fs`、`tls`、`cert`、`req-json`、`srv-mw`、`srv-h2`、`srv-h3`、`srv-cert` | `srv-h2`/`srv-h3`/`srv-cert` समाविष्ट; `mock` आणि `bare` नाहीत |

`target_os = "none"` वर `bare`、`net`、`fs`、`watch`、`proc`、`tty` आणि `shm` स्लाइस कंपाइल करता येतात; होस्ट-विशिष्ट `Runtime` तसेच `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` इत्यादी होस्ट-स्तरीय घटक उपलब्ध नाहीत, त्या सक्रिय केल्यास कंपाइल होत नाहीत (`unresolved import` किंवा `std` अनुपलब्ध).
