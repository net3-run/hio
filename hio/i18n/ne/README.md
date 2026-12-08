# hio

प्रत्येक कोरका लागि सिंगल-थ्रेडेड असिंक्रोनस रनटाइम फेकाड। एप्लिकेसनले मात्र यही एउटा crate मा निर्भर गर्छ; प्लेटफर्म ब्याकएन्ड कम्पाइल-टाइममा स्थिर रूपमा छनोट हुन्छ: Linux मा io_uring वा epoll, macOS मा kqueue, Windows मा IOCP, र बेयर-मेटलमा बोर्डले उपलब्ध गराएको कम्प्लिशन रिङ प्रयोग हुन्छ।

ब्याकेज नाम र लाइब्रेरी नाम दुवै `hio` हुन्। स्केडुलिङ समूह, च्यानल किसिमका ट्याग र kTLS रूपान्तरणजस्ता वायरिङ सङ्केतहरू `#[doc(hidden)]` का रूपमा चिन्हित गरिन्छन्; `DriverCfg`, `PollMode` जस्ता ब्याकएन्ड करारहरू अब `hio::r#trait` बाट एक्सपोज गरिन्छन्, र सार्वजनिक सतह तल उल्लेखित मोड्युलहरूमा आधारित हुन्छ।

प्रत्येक तह आवश्यकताअनुसार सक्रिय गरिन्छ: नेटवर्क (TCP/UDP/UDS), फाइल, DNS, TLS, HTTP क्लाइन्ट, सिग्नल, टाइमर, क्रस-न्यु शेडुलिङ र च्यानल। ग्लोबल वर्क-स्टेालिङ छैन, क्रस-न्यु साझा अवस्था पनि छैन; प्रत्येक न्युको आफ्नै ड्राइभर, बफर पूल र टास्क क्यु हुन्छ, र क्रस-न्यु सहकार्य केवल सन्देश र वेकअपमार्फत हुन्छ।

## मुख्य विशेषताहरू

- एकल निर्भरता: एप्लिकेशनले `use hio::...` मात्र लेख्छ, ब्याकएन्ड र डोमेन प्याकेजहरू फिचरमार्फत स्थिर रूपमा जडान गरिन्छन्, र प्लेटफर्म छनोट प्रत्येक कलमा गरिनु पर्दैन।
- प्रत्येक न्यु विशिष्ट: एउटा `Runtime` ले एउटा न्यु चलाउँछ, टास्कहरूमा `Send` आवश्यक हुँदैन, ड्राइभर, बफर पूल र क्यु कुनै पनि थ्रेडमा सारिएनन्।
- स्थिर प्लेटफर्म एलियासहरू: `PlatPlatform`, `PlatDriver` र `PlatTopo` कम्पाइल-टाइममा लक्ष्य प्रणालीमा बाँधिन्छन्; व्यवसायिक कोडले यिनका आधारमा मोनोमोर्फाइज गर्छ; `PlatWake` `local_wake` ले फर्काउने वेकअप ह्यान्डल हो।
- हार्डवेयर प्रोफाइल: `RuntimeBuilder` ले प्रिसेट र हार्डवेयर डटेक्सन अनुसार रिङ डेप्थ, पर्ल मोड र ब्लकिङ पूल सीमा निकाल्छ; `Runtime::profile` ले वास्तविक लागू मानहरू प्रतिवेदन गर्छ।
- दोहोरो-मोड प्रवेशद्वार: `Runtime::block_on` मार्फत म्यानुअल रूपमा सञ्चालन गरिन्छ, जबकि `#[hio::main]` र `#[hio::test]` ले कम्पाइल समयमा एकल-कोर वा सिमेट्रिक मल्टिकोर प्रवेशद्वार जडान गर्छन्।
- प्रसथ-लम्ब फिचर: नेटवर्क, फाइल, DNS, TLS, HTTP, सिग्नल, च्यानल, क्रस-न्यु ग्रिड — प्रत्येक आफ्नै गेटेड हुन्छ; सक्रिय नभएको तह निर्भरता-चित्रमा पर्दैन।
- बेयरमेटर फेसड: `target_os = "none"` मा `#![no_std]` + `alloc` ले कम्पाइल हुन्छ; डोमेन टाइपहरू राखिन्छ, होस्ट-विशिष्ट `Runtime` हटाइन्छ।

## प्रयोग र इन्टरफेस

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // सिङ्गल-न्यु रनटाइम बनाउने, इभेन्ट लुप वर्तमान थ्रेडमा बन्धित हुन्छ।
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // टास्कहरूलाई Send चाहिँदैन, Rc र RefCell जस्ता सिङ्गल-थ्रेड अवस्थाहरू लिने सकिन्छ।
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### सिङ्गल-न्यु रनटाइम

`Runtime::new` ले डिफол्ट कन्फिगरेसनमा बनाउँछ; ब्याकएन्ड, प्रोफाइल वा CPU बन्धन चाहिन्छ भने `RuntimeBuilder` प्रयोग गर्नुहोस्।

- `RuntimeBuilder::new`: डिफोल्ट `Backend::Auto`, `ProfilePreset::Balanced`, CPU बन्धन छैन।
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` र `Iocp`; वर्तमान प्लेटफर्मले समर्थन नगर्ने लुप छुट्यो भने `build` ले `Unsupported` फर्काउँछ।
- `preset` / `profile`: प्रोफाइल छान्नुहोस्, वा सिधै निकालिएको `HardwareProfile` स्थापना गर्नुहोस्।
- `pin_cpu` / `pin_li` / `numa_local`: एउटा लोजिकल न्यु, न्युहरूको समूह वा नजिकैको NUMA नोडमा बन्धन गर्छ।
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: टाइम-विल् टिक र रिङ ज्यामिती।
- `build`: `Runtime` बनाउँछ; कर्नलले अस्वीकार गरेको पोल वा रेजिस्ट्रेसन फोल्ब्याक हुन्छ, र `profile` ले वास्तविक मान प्रतिवेदन गर्छ।

`Runtime` ले प्रदान गर्छ:

- `block_on`: वर्तमान थ्रेडमा एउटा future चलाउँछ, प्रवेश गर्दा सक्रिय ड्राइभर सन्दर्भ स्थापना गर्छ।
- `spawn` / `spawn_in`: `!Send` कार्यहरूलाई यही कोरको स्केडुलिङ समूहमा इन्क्यु गर्छ, र प्रतीक्षा गर्न मिल्ने `JoinHandle` फर्काउँछ; स्केडुलिङ समूह र शेयर ट्युनिङका सामग्रीहरू `hio::rt::tuning` बाट लिनुहोस्।
- `spawn_blocking`: ब्लकिङ क्लोजरलाई यस न्युको लेजी-स्टार्ट वर्क-थ्रेड पूलमा दिन्छ।
- `set_group_share` / `group_share`: शेड्युलिङ समूहको न्यायपूर्ण हिस्सा समायोजन गर्छ।
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: यस न्युको ड्राइभर, क्षमता, प्रोफाइल र वेकअप ह्यान्डल पढ्छ।
- `current_driver` / `try_current_driver`: रनटाइम भित्रबाट वर्तमान न्यु ड्राइभर प्राप्त गर्छ।

### स्थिर बफर

`hio::fs` ले ब्याकएन्डमा पहिले नै कार्यान्वयन भइसकेको दर्ता गरिएको बफर पढ्ने/लेख्ने सुविधा एक्सपोज गर्छ; कल गर्नेले `io_uring` प्रकारहरूको नामकरण गर्नु आवश्यक पर्दैन:

- `fixed_buf`: हालको ड्राइभरमा स्थिर दर्ता गरिएका बफरहरू छन् कि छैनन्; `epoll`, `kqueue` र IOCP ले `false` फर्काउँछन्, बेयर-मेटलले यो फेकाड समूह उपलब्ध गराउँदैन।
- `register_buf_li` / `unregister_buf_li`: एउटा निरन्तर मेमोरी खण्डलाई स्थिर बफरका रूपमा दर्ता गर्छ; दर्ताको अवधिभर यो मेमोरी खण्ड मुक्त वा पुनः आवंटन गर्न पाइँदैन।

दर्ता गरेपछि, सामान्य `read_at` / `write_at` ले बफर पूरै कुनै दर्ता गरिएको स्लटभित्र पर्दा स्वचालित रूपमा `READ_FIXED` / `WRITE_FIXED` प्रयोग गर्न थाल्छ; स्लटबाहिर पर्ने बफरहरू सामान्य मार्गबाटै जान्छन्। स्थिर ट्रान्सफरहरूले अझै पनि बफरको स्वामित्व बोक्छन्; future रद्द हुँदा ड्राइभरले बफरलाई पूरा नभएसम्म राख्छ, त्यसैले अतिरिक्त raw pointer इन्टरफेस आवश्यक पर्दैन। दर्ता असफल हुनुको सामान्य कारण कर्नेलको locked-memory सीमा हो; त्यस्तो अवस्थामा `fixed_buf` अझै `true` रहन्छ, र कल गर्नेले `register_buf_li` को फर्काउने मानअनुसार थप दर्ता जारी राख्ने वा नराख्ने निर्णय गर्नुपर्छ। `unregister_buf_li` `unsafe` हो: सबै स्थिर ट्रान्सफरहरू पूरा भएपछि मात्र दर्ता हटाउन सकिन्छ।

### मल्टी-न्यु र म्याक्रो एन्ट्रीपాయిन्ट

`run_each` ले प्रत्येक न्युको लागि बन्धित `Runtime` बनाउँछ, एउटै क्लोजरमा सिमेट्रिक रूपमा चलाउँछ, र अन्तमा न्यु क्रमअनुसार नतिजा संकलन गर्छ।

```rust
use hio_trait::Placement;

// ४ न्युहरूले आफ्नै इन्डेक्स फर्काउँछन्।
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` र `#[hio::test]` लाई `macro` फिचर अन्तर्गत [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) ले पुनः निर्यात गर्छ। पूर्वनिर्धारित `mode = "master"` हुन्छ; `mode = "each"` हुँदा हरेक कोरमा छुट्टै प्रति चल्छ र 0 नम्बर कोरको मान फर्काइन्छ।

```rust
use std::io;

// कम्पाइल-टाइममा सिङ्गल-न्यु एन्ट्रीपాయిन्ट एकत्र गरिन्छ।
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### हार्डवेयर प्रोफाइल

`ProfilePreset` मा `Balanced`, `Latency`, `Throughput` र `LowMemory` छन्। `Runtime::profile` ले ड्राइभरले वास्तवमा स्वीकार गरेको रिङ डेप्थ, `poll_mode`, `napi`, `page_byte` आदि फर्काउँछ; कर्नलले अस्वीकार गरेको अनुरोध फोल्ब्याक मानमा देखिन्छ, अनुरोधको मानलाई तथ्य भन्ने गरिदैन।

### मोड्युल पुनर्निर्देश

`hio::buf`、`hio::slab`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::req`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` र `hio::tty` ले feature अनुसार सम्बन्धित crate का types प्रकट गर्छन्।`hio::rt` ले `Runtime`、`CoreCtx`、`run_each` र static platform alias प्रदान गर्छ, जसको `tuning` उप-मोड्युल ले scheduling group, preemption र core state tuning प्रकट गर्छ; `hio::r#trait` ले `DriverCfg`、`PollMode` र `SetupTier` आदि backend contract प्रदान गर्छ।`hio::time` ले `sleep`、`timeout` र `interval` प्रदान गर्छ; `hio::topo` ले topology detection, available core list र core binding प्रदान गर्छ।`hio::tcp` ले अतिरिक्त `listen`、`listen_reused`、`connect` र `connect_host` प्रदान गर्छ; `hio::idle` ले `idle-poll` feature अन्तर्गत `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with` र `idle_set_on` प्रदान गर्छ; `hio::dns` ले `tcp` feature अन्तर्गत `connect_happy` र `connect_happy_with` पुनः-निर्यात गर्छ; `hio::tls` ले `TlsSplit`、`TlsReadHalf`、`TlsWriteHalf` र `ktls_compiled` पुनः-निर्यात गर्छ।

## फिचर गेटिङ

| फिचर       | सह-सक्रिय                        | नयाँ क्षमता                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| डिफोल्ट       | `macro`                         | `Runtime`, प्लेटफर्म एलियास र म्याक्रो एन्ट्रीपాయిन्ट                          |
| `macro`    | छैन                              | `#[hio::main]`、`#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`、`MockRuntimeBuilder`、`run_each_mock` |
| `sync`     | छैन                              | `hio::sync` एकल-कोर सिंक्रोनाइजेसन प्रिमिटिभहरू                             |
| `mesh`     | छैन                              | `hio::mesh` क्रस-कोर शेड्युलिङ                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` ब्लकिङ र एसिन्क्रोनस च्यानलहरू                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`、`ByteBufMut`                              |
| `net`      | ब्याकएन्ड `net`                      | `hio::net` सकेटको आधार                                |
| `tcp`      | `net`                           | `hio::tcp` TCP स्ट्रिम र लिसनिङ                              |
| `idle-poll`| `tcp`、`hio_idle`               | `hio::idle` उच्च घनत्व idle TCP batch listen (सामान्य hot-path मा शून्य overhead) |
| `udp`      | `net`                           | `hio::udp` डेटाग्राम र ब्याच प्रेषण-प्राप्ति                          |
| `uds`      | `net`                           | `hio::uds` Unix डोमेन सकेट                             |
| `dns`      | `net`、`udp`、`sync`            | `hio::dns` रिजल्भर                                    |
| `fs`       | ब्याकएन्ड `fs`                       | `hio::fs` एसिन्क्रोनस फाइल                                   |
| `tls`      | `hio_tls/ktls`、`hio_linux/ktls`、`hio_req?/tls` | `hio::tls` TLS stream                                    |
| `req`      | `tcp`、`dns`、`tls`、`fs`       | `hio::req` HTTP क्लायन्ट                               |
| `req-json` | `req`                           | JSON अनुरोध बडी                                          |
| `signal`   | `hio_signal`、ब्याकएण्ड `signal`     | `hio::signal` सिग्नल प्रवाह                                 |
| `shm`      | `chan`                          | `hio::shm` साझा मेमोरी                                  |
| `watch`    | ब्याकएन्ड `watch`                    | `hio::watch` डाइरेक्टरी र माउन्ट निगरानी                          |
| `proc`     | ब्याकएन्ड `proc`                     | `hio::proc` चाइल्ड प्रोसेस                                   |
| `tty`      | ब्याकएन्ड `tty`                      | `hio::tty` टर्मिनल जानकारी                                  |
| `ext`      | `fs`, `net` एक्सटेंशन                | एक्सटेंडेड फाइल र सोकेट विकल्प                                 |
| `pass`     | `uds`                           | युनिक्स डोमेन डिस्क्रिप्टर हस्तान्तरण                                    |
| `bare`     | `hio_bare`                      | बेयर-मेटल ब्याकएन्ड                                             |
| `full`     | सबै                            | पूर्ण एकत्रीकरण                                             |

`target_os = "none"` मा `bare`, `net`, `fs` र `watch` स्लाइस मात्र अनुमित छ: होस्ट-विशिष्ट `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` र `mock` बेयरमेटरमा उपलब्ध हुँदैनन्, सक्रिय गर्दा `compile_error!` ले स्पष्ट निदान दिन्छ।
