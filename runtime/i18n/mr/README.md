# hio

प्रत्येक-कोर असिंक रनटाइम फेसाड. अ‍ॅपलिकेशन फक्त ह्या एकच crate वर अवलंबून असते; प्लॅटफॉर्म बॅकएंड कम्पायल-टाइमवर स्थिरपणे निवडले जाते: Linux साठी io_uring किंवा epoll, macOS साठी kqueue, Windows साठी IOCP, बेट-मशीनसाठी बोर्डकडून प्रदान केलेले कॉम्प्लिशन रिंग.

प्रत्येक स्तर आवश्यकतेनुसार सुरू केला जातो: नेटवर्किंग (TCP/UDP/UDS), फाइल, DNS, TLS, HTTP क्लायंट, सिग्नल्स, टायमर्स, क्रॉस-कोर शेड्यूलिंग व चॅनेल. ग्लोबल वर्क-स्टीलिंग नाही, तसेच क्रॉस-कोर शेअर्ड स्टेटही नाही; प्रत्येक कोरकडे आपले स्वतःचे ड्राइव्हर, बफर पूल आणि टास्क क्यूलू आहे, क्रॉस-कोर केवळ मेसेज व वेकअपद्वारे सहकार्य होते.

## मूळ वैशिष्ट्ये

- एकच dependency: अ‍ॅपलिकेशन फक्त `use hio::...` लिहिते, बॅकएंड व डोमेन पॅकेजेज features द्वारे स्थिरपणे जुळवले जातात, प्लॅटफॉर्म निवड प्रत्येक कॉलवर पडत नाही.
- प्रत्येक-कोर एक्सक्लूसिव्ह: एक `Runtime` एक कोर चालवतो, टास्कना `Send` आवश्यक नाही, ड्राइव्हर, बफर पूल आणि क्यूलू हे थ्रेड-पार जात नाहीत.
- स्थिर प्लॅटफॉर्म अ‍ॅलियाज: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` हे कम्पायल-टाइमवर टार्गेट सिस्टेमशी बद्ध होतात, बिझनेस कोड यांनुसार मोनोमॉर्फाइजड केला जातो.
- हार्डवेअर टियर: `RuntimeBuilder` प्रीसेट व हार्डवेअर डिटेक्शननुसार रिंग डेप्थ, वेटिंग मोड आणि ब्लॉकिंग पूल लिमिट व्युत्पन्न करते, `Runtime::profile` प्रत्यक्ष प्रभावी मूल्ये सूचित करते.
- डुअल-मॉड इन्ट्री: `Runtime::block_on` हस्तश्रू चालवतो, `#[hio::main]` आणि `#[hio::test]` कम्पायल-टाइमवर सिंगल-कोर किंवा सिमेट्रिक मल्टी-कोर इन्ट्री जुळवते.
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
- `spawn` / `spawn_in`: `!Send` टास्क या कोरच्या शेड्यूलिंग ग्रुपमध्ये क्यूर करते, वेट करू शकणारे `JoinHandle` परत करते.
- `spawn_blocking`: ब्लॉकिंग क्लोजर या कोरच्या लेझी-स्टार्ट वर्क-थ्रेड पूलकडे देते.
- `set_group_share` / `group_share`: शेड्यूलिंग ग्रुपचे फेयर शेअर समायोजित करा.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: या कोरचा ड्राइव्हर, क्षमता, टियर आणि वेकअप हँडल वाचा.
- `current_driver` / `try_current_driver`: रनटाइम अ‍ॅटीर सध्याच्या कोरचा ड्राइव्हर घ्या.

### मल्टी-कोर आणि मॅक्रो इन्ट्री

`run_each` प्रत्येक कोरसाठी बाइंड केलेला `Runtime` तयार करते, त्याच क्लोजरवर सिमेट्रिक चालवते, शेवटी कोर-ऑर्डरनुसार निकाल संकलन करते.

```rust
use hio_trait::Placement;

// ४ कोर आपापली index परत करतात.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` आणि `#[hio::test]` हे [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) द्वारे `macro` feature खाली re-export केलले जातात. डिफॉल्ट `mode = "master"`; `mode = "each"` असताना प्रत्येक कोरवर एक कॉपी चालते, ०-निम्बर कोरचे मूल्य परतते.

```rust
use std::io;

// कम्पायल-टाइमवर सिंगल-कोर इन्ट्री जुळवले जाते.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### हार्डवेअर टियर

`ProfilePreset` मध्ये `Balanced`, `Latency`, `Throughput` आणि `LowMemory` आहेत. `Runtime::profile` ड्राइव्हरने प्रत्यक्ष स्वीकारलेली रिंग डेप्थ, `poll_mode`, `napi`, `page_byte` इत्यादी परत करते; कर्नेलने रिजेक्ट केलेली रिक्वेस्ट बॅकफॉल मूल्यांदेखतेत, रिक्वेस्ट मूल्य प्रमाणीत केले जात नाही.

### मॉड्यूल re-export

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` आणि `hio::tty` हे featuresनुसार संबंधित crate चे टायप्स उघड करतात. `hio::time` मध्ये `sleep`, `timeout` आणि `interval` देते; `hio::topo` टोपोलॉजी डिटेक्शन, उपलब्ध कोर सूची आणि कोर बाइंडिंग देते.

## feature गेटिंग

| feature    | सादृश्य सुरू                    | नवीन क्षमता                                         |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| डिफॉल्ट    | `macro`                         | `Runtime`, प्लॅटफॉर्म अ‍ॅलियाज व मॅक्रो इन्ट्री      |
| `macro`    | नाही                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | नाही                           | `hio::sync` सिंगल-कोर सिंक प्रिमिटिव्ह              |
| `mesh`     | नाही                           | `hio::mesh` क्रॉस-कोर शेड्यूलिंग                    |
| `chan`     | `hio_chan/rt`                   | `hio::chan` ब्लॉकिंग व असिंक चॅनेल               |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | बॅकएंड `net`                    | `hio::net` सोकेट बेसलेव्हल                         |
| `tcp`      | `net`                           | `hio::tcp` TCP स्ट्रीम व लिसनर                     |
| `udp`      | `net`                           | `hio::udp` डेटाग्राम व बॅच I/O                    |
| `uds`      | `net`                           | `hio::uds` Unix डोमेन सोकेट                         |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` रेझॉल्वर                                |
| `fs`       | बॅकएंड `fs`                     | `hio::fs` असिंक फाइल                               |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS स्ट्रीम                              |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP क्लायंट                            |
| `req-json` | `req`                           | JSON रिक्वेस्ट बॉडी                                 |
| `signal`   | `hio_signal`                    | `hio::signal` सिग्नल स्ट्रीम                        |
| `shm`      | `chan`                          | `hio::shm` शेअर्ड मेमरी                             |
| `watch`    | बॅकएंड `watch`                  | `hio::watch` डायरेक्टरी व माउंट वॉचिंग            |
| `proc`     | बॅकएंड `proc`                   | `hio::proc` सबप्रोसेस                               |
| `tty`      | बॅकएंड `tty`                    | `hio::tty` टर्मिनल माहिती                           |
| `ext`      | `fs`, `net` extensions          | विस्तारित फाइल व सोकेट ऑप्शन्स                    |
| `pass`     | `uds`                           | Unix डोमेन डिस्क्रिप्टर पासिंग                      |
| `bare`     | `hio_bare`                      | बेट-मशीन बॅकएंड                                     |
| `full`     | सर्व                            | पूर्ण अ‍ॅसंब्ली                                      |

`target_os = "none"` मध्ये फक्त `bare`, `net`, `fs` आणि `watch` स्लाइसेस परवानगी आहे: होस्ट-एक्सक्लूसिव्ह `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` आणि `mock` बेट-मशीनवर उपलब्ध नाहीत, सुरू केल्यास `compile_error!` द्वारे स्पष्ट डायग्नोस्टिक दिले जाते.
