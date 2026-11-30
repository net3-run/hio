# hio_linux

hio రన్‌టైమ్‌ యొక్క లీనుక్స్ బ్యాక్‌ఎండ్; `io_uring` కంప్లిషన్-టైప్ ఈవెంట్ లూప్ మరియు `epoll` రెడీనెస్-టైప్ ఈవెంట్ లూప్‌లను అందిస్తుంది. సింగిల్-కోర్ ఎగ్జియూషన్ లూప్‌కు టోపాలజీ డిటెక్షన్, క్రాస్-థ్రెడ్ వాక్-అప్, ఫిక్స్డ్ ఫైల్ స్లాట్స్, TCP, కర్నల్ TLS, UDP బ్యాచ్‌ప్రోసెసింగ్ మరియు సెగ్మెంటేషన్ అగ్రిగేషన్, యూనిక్స్ డొమెయిన్ సాకెట్లు, ఫైల్ అసింక్‌రుష్న్ ప్రైమిటీవ్స్‌లను అందిస్తుంది.

ఒక రిలీజ్ ఆర్టిఫ్యాక్ట్ రన్‌టైమ్ వాతావరణం ఆధారంగా బ్యాక్‌ఎండ్‌ను ఆటోమేటిక్‌గా ఎంచుకుంటుంది: కొత్త కర్నల్‌కు `io_uring`, పాత కర్నల్ లేదా పరిమిత కంటైనర్‌కు `epoll` కి ఫాల్‌బ్యాక్. రెండు లూప్‌లు అదే సెట్‌లోని పబ్లిక్ టైప్‌లను పంచుకుంటాయి; `LinuxDriver` మరియు ప్రతి హ్యాండ్ల్ కాంపైల్-టైమ్ బ్యాక్‌ఎండ్ ఎనమ్‌లు, ప్రోటోకాల్ స్థరం వాస్తవ ఇంప్లిమెంటేషన్‌ను గమనించాల్సిన అవసరం లేదు.

కంప్లిషన్-టైప్ కర్నల్ రిక్వెస్టులు రిటర్న్ అయేవరకు బఫర్లు మరియు డెస్క్రిప్టర్ స్టేట్‌ను హోల్డ్ చేస్తాయి; సాధారణ సిస్టమ్ థ్రెడ్లు ఏ రింగ్‌కీ చెందినవి కావు. `hio_linux` రింగ్ ఇన్‌స్టాన్స్‌లు, ఇన్-ఫ్లైట్ స్లాట్లు మరియు బఫర్ పూల్‌లను ఒకే వర్కర్ కోర్‌కు పిన్ చేస్తుంది; క్రాస్-థ్రెడ్‌గా పంచుకునేది వాక్-అప్ హ్యాండ్ల్ `LinuxWake` మాత్రమే; వాక్-అప్ ప్రియారిటీగా శేయర్డ్ అటామిక్ అవేక్ ఫ్లాగ్‌ను ఉపయోగిస్తుంది, అదే ప్రాసెస్ వర్కర్ కోర్లు మెసేజ్ రింగ్ ద్వారా కంప్లిషన్ ఈవెంట్‌లను డైరెక్ట్‌గా డెలివర్ చేయగలవు.

## కేంద్ర లక్షణాలు

- డ్యువల్-బ్యాక్‌ఎండ్ ఆటో అడాప్టేషన్: `LinuxBackend` ఆటో, ఫోర్స్డ్ `io_uring` మరియు ఫోర్స్డ్ `epoll` మధ్య భేదపరుస్తుంది; ఆటో మోడ్ డిటెక్షన్ నిర్ణయాన్ని ప్రాసెస్-లెవెల్ ట్రీ-స్టేట్ కెష్‌లో (అజ్ఞాతం, అవైలబుల్, అన్‌అవైలబుల్) నిల్వ చేస్తుంది. అజ్ఞాతంగా ఉన్నప్పుడు ముందుగా `io_uring_disabled` చూసి అనంతరం వాస్తవంగా రింగ్ ఏర్పాటు చేస్తుంది; సక్సెస్ అయితే అవైలబుల్‌గా రికార్డ్, కేపబిలిటీ రిజెక్ట్ అయితే అన్‌అవైలబుల్‌గా రికార్డ్; అవైలబుల్‌గా ఉన్నప్పుడు డైరెక్ట్‌గా రింగ్ ఏర్పాటు, రన్‌టైమ్‌లో డిసిబుల్ అయితే అన్‌అవైలబుల్‌గా రికార్డ్; అన్‌అవైలబుల్‌గా ఉన్నప్పుడు డైరెక్ట్‌గా `epoll` వాడటం. ట్రాన్సియెంట్ రీసోర్స్ షార్ట్‌జె అయితే ఫాల్‌బ్యాక్ మాత్రమే, కెష్ మార్చదు.
- ఫెయిల్ అయిన వెంటనే ఫాల్‌బ్యాక్: `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` లేదా `EINVAL` తిరిగి ఇస్తే పర్మానెంట్‌గా అన్‌అవైలబుల్‌గా రికార్డ్ చేసి `epoll` కి స్విచ్ చేస్తుంది; `io_uring_disabled=2` వ్యవస్థలు ప్రోబ్ చేయవు. ట్రాన్సియెంట్ షార్ట్‌జె తప్ప మిగిలిన లోపాలను అసలు రూపంలోనే అప్‌వార్డ్ చేస్తుంది మరియు కెష్ చేయదు.
- హ్యాండ్ల్స్ క్రాస్-బ్యాక్‌ఎండ్ ఇంమీడియేట్ ఎర్రర్: `epoll` లూప్‌లోని సాకెట్ లేదా ఫైల్‌ను `io_uring` డ్రైవర్‌కు ఇస్తే `InvalidInput` వస్తుంది, ఆ లూప్‌కి చెందని డెస్క్రిప్టర్‌లను తాకదు.
- Zero-wrapper kernel interfaces: submission queue items, completion queue items, shared ring headers - అన్నీ kernel ABI తో byte-by-byte mapping చేయబడతాయి, compile-time size and offset assertions ద్వారా verify చేయబడతాయి, third-party wrapper libraries ద్వారా వెళ్లవు.
- Progressive feature negotiation: ring initialization kernel version support స్థాయిని బట్టి `EINVAL` flags ను fallback చేస్తుంది; opcode probing, ring descriptor registration - రెండూ best-effort తో enable చేయబడి, unavailability వల్ల generic paths కి fallback అవుతాయి.
- Hybrid cross-core wakeup: `LinuxWake` awake flag, `eventfd`, target ring descriptor లను కలిగి ఉంది; target core sleeping కానప్పుడు system call trigger అవ్వదు, cross working cores `IORING_OP_MSG_RING` zero-handle delivery priority తో వెళ్తుంది, ordinary threads `eventfd` కి fallback అవుతాయి.
- Async cancellation and orphan reclamation: `OpFuture` in-flight state లో discard అయినప్పుడు buffer ownership ను slot context కి hand-off చేసి async cancellation queue లో enqueue చేస్తుంది, kernel delayed return తర్వాత bufferలు, buffer ring borrowed blocks, లేదా new receive descriptors ను release చేస్తుంది.
- ఒకే సబ్మిషన్‌తో వేచి ఉండటం: వేక్‌అప్ పోలింగ్ మరియు స్టేజ్ చేసిన సబ్మిషన్‌లు ఒకే `submit_and_wait(1, ...)` ద్వారా కెర్నల్‌లోకి వెళ్తాయి, వెయిట్ రౌండ్‌లలో సబ్మిషన్ కోసం ఇకపై అదనంగా ఒక సిస్టమ్ కాల్ ఖర్చు పడదు。
- తాత్కాలిక బఫర్‌ల పునర్వినియోగం: చిన్న పాత్‌లను తెరిచే ఆపరేషన్‌లు మరియు చిన్న స్కాటర్-గదర్ ఆపరేషన్‌లు డ్రైవర్‌లోని `ScratchPool`ను ఉమ్మడిగా వాడతాయి, పాత్ బఫర్‌లు మరియు `iovec` పట్టికలు రౌండ్‌ల వారీగా పునర్వినియోగం అవుతాయి, ఖాళీ సమయంలో నిలుపుకోలు పరిమితి ఆధారంగా నియంత్రిత వేగంతో రీక్లెయిమ్ చేయబడతాయి。
- ఒకేసారి స్లాట్ శోధన: కంప్లీషన్ ఈవెంట్‌లు ఒకే `get_checked_mut`తో జనరేషన్‌ను ధృవీకరించడంతో పాటు స్లాట్‌ను కూడా పొందుతాయి, ఇప్పటికే విడుదలయిన లేదా కాలంచెల్లిన కంప్లీషన్‌లను మళ్లీ పట్టికలో శోధించకుండా నేరుగా విస్మరిస్తాయి。
- సింక్రనస్ డిస్ట్రక్షన్: `LinuxFile` మరియు `LinuxSock` సింగిల్-కోర్ `Rc<OwnedFd>`ను పంచుకుంటాయి, ప్రోగ్రెస్‌లో ఉన్న ఆపరేషన్‌లు ఒక్కొక్కటి దాని క్లోన్‌ను కలిగి ఉంటాయి; `Drop`, డిఫాల్ట్ `file_drop` / `sock_drop` ద్వారా కాలింగ్ థ్రెడ్‌లో రద్దు చేసి, టాస్క్‌లను క్యూలో పెట్టకుండా సురక్షితంగా విడుదల చేస్తుంది。
- షరతులతో కూడిన ఐడిల్ రీక్లెయిమ్: slabలో రీక్లెయిమ్ చేయగల పేజీలు కనిపించినప్పుడు, రీక్లెయిమ్ హుక్ నమోదై ఉన్నప్పుడు లేదా స్టేజింగ్ బఫర్ నిలుపుకోలు పరిమితిని మించినప్పుడు మాత్రమే `has_dirty_reclaim` నిజం అవుతుంది, ఫలితంగా ఐడిల్ లూప్ ఖాళీగా తిరుగుతూ ఉండకుండా అనిర్దిష్ట కాలం బ్లాక్ అవ్వగలదు。
- ఆర్థోగోనల్ ఫీచర్ స్లైసెస్: `uring`, `poll` మరియు `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` ప్రత్యేకంగా గేటెడ్ కాంపైలేషన్; ని-లీనుక్స్ టార్గెట్‌లు ఖాళీ లైబ్రరీగా కాంపైల్ అవుతాయి, ఇపరం వర్క్‌స్పేస్ క్రాస్-ప్లాట్‌ఫారం చెక్‌లు పూర్తి చేయగలుగుతుంది.
- హార్డ్వేర్ మరియు వాతావరణ డిటెక్షన్: `tune` మోడ్యూల్ `topology/core_type` మరియు `cpu_capacity` ను రీడ్ చేసి Perf/Eff కోర్‌లను భేదపరుస్తుంది (ఫైల్ లేదా విలుపు అజ్ఞాతం అయితే అన్నీ Perf గా భరిస్తుంది), ఈ ప్రాసెస్ cgroup v2 `cpu.max` (లేదా v1 `cpu,cpuacct` మౌంట్ క్రింద `cpu.cfs_quota_us`) అనాస్థ్ర్స్ చైన్ ద్వారా CPU కోటాను నిర్ణయించుతుంది, ACPI ప్లాట్‌ఫారం ప్రొఫైల్ లేదా బ్యాటరీ స్టేట్ నుండి లో-పవర్ మోడ్‌ను నిర్ణయించుతుంది; `profile_env` ఫలితాలను `ProfileEnv` గా అసెంబిల్ చేస్తుంది. `probe_eff_cpu_li` అదే డిటెక్షన్ లో ఎనర్జీ-ఎఫీషియెంట్ కోర్ల లిస్ట్‌ను ఇస్తుంది, `confine_eff_cpu` బ్లాకింగ్ వర్కర్‌ను ఆ సెట్‌పరిమితం చేస్తుంది, `bind_local_numa` మొదటి అనుమతించిన కోర్ NUMA నోడ్‌కు `MPOL_PREFERRED` సెట్ చేస్తుంది, ఇప్పటికే టోపాలజీ హోల్డ్ చేసిన కాల్‌ర్‌లు `bind_local_numa_node` ద్వారా నోడ్‌ను డైరెక్ట్‌గా సూచించగలరు; కర్నల్ సపోర్ట్ లేకపోతే, పర్మిషన్ అపరిశిష్టం లేదా నోడ్ అవుట్-ఆఫ్-బౌండ్ అయితే `false` తిరిగి ఇస్తుంది, ఫెయిల్ అవదు.
- శేయర్డ్ లీనుక్స్ ప్రైమిటీవ్స్: టోపాలజీ, క్లాక్, సిగ్నల్ ఇంజిన్, బ్యాచ్ డైరెక్టరీ స్కాన్, ప్రాసెస్ స్పావ్, శేయర్డ్ మెమరీ, ఫైల్ వాచ్ మరియు కర్నల్ TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) ద్వారా సెంట్రల్‌గా ఇంప్లిమెంట్ చేయబడింది; ఈ crate కంట్రాక్ట్ బైండింగ్ మరియు రీ-ఎక్స్‌పోర్ట్ మాత్రమే చేస్తుంది.

## ఫీచర్ గేటింగ్

| ఫీచర్ పేరు   | సంబంధిత యాక్టివేషన్  | కొత్త కేపబిలిటీ                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| డిఫాల్ట్ ఫీచర్‌లు | `uring`, `poll`       | డ్యువల్-బ్యాక్‌ఎండ్ ఎలెక్టాబుల్                                                                                   |
| `uring`  | లేదు                    | `io_uring` కంప్లిషన్-టైప్ లూప్, రా రింగ్ ఆపరేటర్ `op_code`                                                  |
| `poll`   | `hio_epoll`           | `epoll` రెడీనెస్-టైప్ లూప్                                                                             |
| `net`    | లేదు                    | రెండు బ్యాక్‌ఎండ్‌లకు శేయర్డ్ `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` ఫిక్స్డ్ ఫైల్ స్లాట్ టేబుల్ |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` బఫర్డ్ రింగ్ మాన్జర్డ్ రీసెప్షన్ (`ENOBUFS` రీ‌ఫిల్ సహా) మరియు `SEND_ZC`, `epoll` రెడీనెస్-డ్రైవెన్ రీడ్/రాइट   |
| `ktls`   | లేదు                    | `SOL_TLS` / `TCP_ULP` కీ ఇన్‌స్టలేషన్; `tcp` కూడా ఆన్ అయితే `LinuxSock` `AsKtlsFd` ఇంప్లిమెంట్ చేస్తుంది                      |
| `udp`    | `net`                 | `UdpDriver`, 64-ప్యాక్ బ్యాచ్ రీడ్/రాइट మరియు నాన్-బ్లాకింగ్ బర్స్ట్ ఫాస్ట్-పాత్; `io_uring` కి అదనంగా GSO/GRO సెగ్మెంటేషన్ అగ్రిగేషన్                   |
| `uds`    | `net`                 | `UdsDriver` ఇంప్లిమెంటేషన్, `AF_UNIX` పాత్ మరియు అబ్‌స్ట్రాక్ట్ సాకెట్ అసింక్‌రుష్న్ కనెక్షన్/రీడ్/రాइट                                       |
| `fs`     | లేదు                    | `LinuxFile`, `FsDriver` పాయింట్డ్ రీడ్/రాइट, `O_DIRECT`, `fsync`/`fdatasync`, ప్రీ-అలాగేషన్ మరియు డైరెక్టరీ మేనేజ్‌మెంట్            |
| `signal` | లేదు                    | `SignalDriver`, `LinuxSignal`; రెండు బ్యాక్‌ఎండ్‌లు శేయర్డ్ `sigaction` హ్యాండలర్ మరియు వాక్-అప్ డెస్క్రిప్టర్ స్లాట్స్                   |
| `shm`    | లేదు                    | `ShmDriver` మరియు `LinuxShm`                                                                      |
| `proc`   | లేదు                    | `ProcSpawnDriver`, `proc_spawn` మరియు `proc_kill`                                                  |
| `tty`    | లేదు                    | `TtyDriver` మరియు `LinuxRawGuard`                                                                 |
| `watch`  | లేదు                    | `WatchDriver`, డైరెక్టరీ వాచ్, ప్రాసెస్ ఎగ్జిట్ వేయిట్ మరియు రా డెస్క్రిప్టర్ వేయిట్                                           |

కనీసం `uring` లేదా `poll` ఒకదానికైనా అవసరం, లేకపోతే లీనుక్స్ టార్గెట్ కాంపైలేషన్ ఫెయిల్ అవుతుంది. `fs` మరియు `tcp` ఒకేసారి ఆన్ అయితే, `LinuxDriver` అదనంగా `SendFileDriver` ఇంప్లిమెంట్ చేస్తుంది: `io_uring` పైప్ పూల్ `splice` ద్వారా, `epoll` `sendfile` ద్వారా.

## ఫైల్ లేఅౌట్

ఈ crate బ్యాక్‌ఎండ్ సెలెక్షన్ మరియు పోర్టబుల్ హ్యాండ్ల్ స్థరం మాత్రమే పరిహరిస్తుంది; రెండు ఈవెంట్ లూప్ ఇంప్లిమెంటేషన్లు వాటి అనుగుణ బ్యాక్‌ఎండ్ crateలలో ఉన్నాయి.

- `src/lib.rs`: module organization, feature gating మరియు crate root public exports.
- `src/tune.rs`: P/E కోర్ టైప్ మరియు ఎనర్జీ-ఎఫీషియెంట్ కోర్ల లిస్ట్, cgroup CPU కోటా, లో-పవర్ స్టేట్ మరియు NUMA లొకల్ బైండింగ్ డిటెక్షన్.
- `src/select/mod.rs`: `LinuxBackend` సెలెక్షన్, వన్-టైమ్ ప్రోబ్, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` మరియు ప్రతి హ్యాండ్ల్ ఎనమ్‌ల కంట్రాక్ట్ ఫార్వార్డింగ్.
- `src/select/net.rs`: రెండు బ్యాక్‌ఎండ్‌లకు శేయర్డ్ `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, మరియు `LinuxSock` యొక్క `AsKtlsFd` కీ-బేస్డ్ ఇన్‌స్టలేషన్.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: ప్రతి డ్రైవర్ కంట్రాక్ట్‌ను ప్రస్తుత బ్యాక్‌ఎండ్ ఆధారంగా `io_uring` లేదా `epoll` కి ఫార్వర్డ్ చేయడం.
- టోపాలజీ, క్లాక్, సిగ్నల్ ఇంజిన్, బ్యాచ్ డైరెక్టరీ స్కాన్, ప్రాసెస్ స్పావ్, శేయర్డ్ మెమరీ, ఫైల్ వాచ్ మరియు కర్నల్ TLS hio_linux_sys ద్వారా ఇంప్లిమెంట్ చేయబడింది; crate రూట్ `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` మరియు kTLS ఇంటర్‌ఫేస్‌లను మాత్రమే రీ-ఎక్స్‌పోర్ట్ చేస్తుంది.
- `io_uring` కంప్లిషన్-టైప్ ఇంప్లిమెంటేషన్ (కర్నల్ ABI, రింగ్, క్యాన్సలెషన్, వాక్-అప్, సాకెట్లు, బఫర్డ్ రింగ్ మరియు ఫైల్ ప్రైమిటీవ్స్) [hio_uring](https://docs.rs/hio_uring) లో ఉంది.
- `epoll` రెడీనెస్-టైప్ ఇంప్లిమెంటేషన్ [hio_epoll](https://docs.rs/hio_epoll) లో ఉంది.
- `examples/wake_cancel.rs`: cross-thread wakeup, async nop మరియు timeout buffer return demo.

## ఉపయోగం మరియు ఇంటర్ఫేస్‌లు

క్రింద complete runnable example `examples/wake_cancel.rs` కు correspond అవుతుంది:

```rust
//! ఒకే లీనుక్స్ ఈవెంట్ లూప్ పైన మిక్స్‌డ్ వాక్-అప్, అసింక్‌రుష్న్ నాప్ మరియు టైమ్‌అవుట్ బఫర్ రిటర్న్.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// రన్ డెమో.
  pub fn run() -> io::Result<()> {
    // రా నాప్ మరియు టైమ్‌అవుట్ స్లాట్లు కంప్లిషన్-టైప్ బ్యాక్‌ఎండ్‌లో మాత్రమే ఉంటాయి.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // సాధారణ సిస్టమ్ థ్రెడ్లు రింగ్‌ను హోల్డ్ చేయవు, కాబట్టి ఈవెంట్ కౌంట్‌ను మాత్రమే పెంచగలవు.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // అసింక్‌రుష్న్ నాప్ అదే లూప్ ద్వారా పూర్తి అవుతుంది.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // టైమ్‌అవుట్ బఫర్‌ను లైవ్‌గా ఉంచుతుంది, డెడ్‌లైన్ తర్వాత అసలు రూపంలోనే తిప్పి ఇస్తుంది.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### బ్యాక్‌ఎండ్ సెలెక్షన్

- `LinuxBackend::Auto` డిఫాల్ట్‌గా ఆటోమేటిక్ డిటెక్షన్: ఎన్వయరాన్‌మెంట్ వేరియబుల్ `HIO_LINUX_BACKEND` ప్రియారిటీగా, అనంతరం `/proc/sys/kernel/io_uring_disabled` చదవడం, చివరగా ఒక వాస్తవ `io_uring_setup` ని ధృవీకరణ చేయడం; సక్సెస్‌గా ఏర్పాటైన రింగ్‌ను డైరెక్ట్‌గా ఉపయోగిస్తుంది, అదనంగా ప్రోబ్ రింగ్ ఏర్పాటు చేయదు.
- `HIO_LINUX_BACKEND` `auto`, `uring`, `io_uring`, `epoll` మరియు `poll` విలువలను అంగీకరిస్తుంది, మిగతా విలువలు `InvalidInput` తిరిగి ఇస్తాయి.
- `LinuxDriver::with_backend` బ్యాక్‌ఎండ్‌ను ఎక్స్‌ప్లిసిట్‌గా ఫోర్స్ చేయగలదు; కాంపైల్ అనీలిన బ్యాక్‌ఎండ్‌ను రిక్వెస్ట్ చేస్తే `Unsupported` తిరిగి ఇస్తుంది.
- `LinuxDriver::backend` వాస్తవంగా ఉపయోగించబడుతున్న `IoUring` లేదా `Epoll` తిరిగి ఇస్తుంది.
- `LinuxPlatform::new_driver` `LinuxDriver::new` కు సమానం, ఆటో మోడ్‌ను వాడుతుంది.

### ముఖ్య తుది driver మరియు cross-core wakeup

- `LinuxPlatform` `Platform` ని implement చేసి, `new_driver` ద్వారా current thread కి bound `Rc<LinuxDriver>` మరియు thread-crossing `LinuxWake` ని create చేస్తుంది.
- `LinuxDriver` `IoDriver` ఇంప్లిమెంట్ చేస్తుంది (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), మరియు `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` అలాగే స్టేట్ ఆబ్జర్వేషన్ పద్ధతులను అందిస్తుంది (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). `epoll` బ్యాక్‌ఎండ్‌కు రా రింగ్ స్లాట్లు లేవు, ఈ ఆబ్జర్వేషన్ పద్ధతులు జెరో లేదా `false` తిరిగి ఇస్తాయి, సబ్మిట్ పద్ధతులు `Unsupported` తిరిగి ఇస్తాయి.
- `LinuxWake` `RemoteWake` ఇంప్లిమెంట్ చేస్తుంది; `wake` సాధారణ థ్రెడ్‌లకు ఉపయోగించడానికి, `wake_from_core` కాల్‌ర్ థ్రెడ్ డ్రైవర్‌ను హోల్డ్ చేసి రెండు వైపులా `io_uring` అయితే మెసేజ్ రింగ్ డైరెక్ట్ డెలివరీని ప్రియారిటీగా తీసుకుంటుంది, లేకపోతే `eventfd` కి ఫాల్‌బ్యాక్.
- `op_code` internal probing లో ఉపయోగించే `io_uring` opcode constants ను expose చేస్తుంది.

### Topology detection మరియు clock

- `LinuxTopo` `Topology` ని implement చేసి, system CPU, NUMA nodes, SMT groups, cpuset/cgroup limits ను read చేసి core affinity binding ని అందిస్తుంది.
- `LinuxClock` `Clock` ని implement చేస్తుంది, `mono_now_ns` monotonic nanosecond timestamp ను return చేస్తుంది.
- `platform::IS_NATIVE` current build Linux platform కు targeted అని సూచిస్తుంది.

### General sockets మరియు fixed file table

`net` feature ను enable చేయాలి.

- `UnboundSock` నిర్దిష్ట ఈవెంట్ లూప్‌కు ఇంకా బైండ్ అనయిన అండర్లయింగ్ సాకెట్ డెస్క్రిప్టర్‌ను ఎన్‌క్యాప్సులేట్ చేస్తుంది (`AsRawFd` మరియు `AsFd` ఇంప్లిమెంట్, `domain` / `sock_type` ద్వారా ప్రోటోకాల్ ఫ్యామిలీ మరియు టైప్ చూడవచ్చు), `sock_adopt` ద్వారా టార్గెట్ కోర్‌కి మైగ్రేట్ చేయగలరు.
- `LinuxSock` `io_uring` లేదా `epoll` వేరియంట్లతో ఏర్పడుతుంది; `raw_fd`, `domain`, `sock_type` మరియు `detach_fd` అందిస్తుంది; `io_uring` వేరియంట్‌కు ఫిక్స్డ్ ఫైల్ స్లాట్ ఇండెక్స్ `fixed_idx` ఉంటుంది, ఓనర్షిప్ డీస్ట్రక్షన్‌తో స్లాట్‌ను ఆటోమేటిక్‌గా అన్‌రిజిస్టర్ చేసి డెస్క్రిప్టర్‌ను క్లోజ్ చేస్తుంది.
- `LinuxBufPool` మరియు `LinuxManagedBuf` పేజ్ అరేనా బేస్డ్ మేనేజ్‌మెంట్ తో రీసెప్షన్ బఫర్లను అందిస్తాయి; `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` ను ఆబ్జర్వ్ చేయవచ్చు; `io_uring` వేరియంట్‌కు అదనంగా `pbuf_active`, `enobuf_cnt` మరియు డైరెక్ట్ `alloc` ఉంటాయి, `epoll` వేరియంట్ కర్నల్ బైట్ హింట్ ద్వారా ఆన్-డిమాండ్ రెంట్ వాడుతుంది.
- `LinuxDriver` యొక్క రెండు బ్యాక్‌ఎండ్‌లు రెండూ `NetDriver` ఇంప్లిమెంట్ చేస్తాయి (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, డిఫాల్ట్ `sock_drop`); ఫిక్స్డ్ ఫైల్ టేబుల్ ఆబ్జర్వేషన్ (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` కింది జెరో తిరిగి ఇస్తుంది.

### TCP transfer మరియు kernel encryption

- `tcp` feature enable చేసిన తర్వాత, `LinuxDriver` `TcpDriver` ని implement చేస్తుంది, `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO connect support తో), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, `tcp_shutdown` ని కలిగి ఉంటుంది.
- `tcp` మరియు `ktls` రెండూ enable చేసినప్పుడు, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` constants మరియు `TlsCryptoInfo` series structs export అవుతాయి, `LinuxSock` `AsKtlsFd` implement చేసి kernel కు transmit/receive keys ని inject చేయగలుగుతుంది.

### UDP batch processing and segment aggregation

`udp` feature ను enable చేయాలి.

- `LinuxDriver` `UdpDriver` ని implement చేస్తుంది, synchronous configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet and batch send/receive (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) మరియు non-blocking fast paths (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ని కలిగి ఉంటుంది.
- Single batch limit 64 datagrams; GSO single-payload limit protocol family మేరకు IPv4 65507 bytes / native IPv6 65487 bytes కు converge అవుతుంది (`gso_max_seg` probe failure లేదా downgrade తర్వాత 1 return అవుతుంది); kernel `UDP_SEGMENT` ని support చేయకపోతే లేదా limit exceeded error వస్తే automatic గా split లేదా `sendmmsg` path కు switch చేసి send చేస్తుంది.

### Unix domain sockets

`uds` feature ను enable చేయాలి.

- `LinuxDriver` `UdsDriver` ని implement చేస్తుంది, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, `uds_shutdown` ని అందిస్తుంది, path మరియు abstract namespace sockets ను support చేస్తుంది.

### File operations and zero-copy send

- `fs` ఫీచర్ ఆన్ చేస్తే `LinuxFile` (`raw_fd` మరియు `AsRawFd`) ఎక్స్‌పోర్ట్ అవుతుంది, `LinuxDriver` `FsDriver` ఇంప్లిమెంట్ చేస్తుంది; `Cap::direct_io` ట్రూ, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` కింది `SyncMode::Data` మరియు `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` ద్వారా, `epoll` కింది అనుగుణంగా `fdatasync`, `SyncMode::Full` `fsync` ద్వారా), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, డిఫాల్ట్ `file_drop`, మరియు `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` మరియు `tcp` ఒకేసారి ఆన్ అయితే, `LinuxDriver` `SendFileDriver::send_file_raw` ఇంప్లిమెంట్ చేస్తుంది: `io_uring` కోర్-ఇన్ పేర్డ్ పైపులను కేష్ చేసి `splice` ద్వారా ఫైల్ ఇంటర్వల్‌ను అసింక్‌రుష్న్‌గా స్ట్రీమింగ్ సాకెట్‌కి తీసుకెళ్తుంది, `epoll` `sendfile(2)` ద్వారా అదే జీరో-కాపీ సెండును పూర్తి చేస్తుంది.
- `io_uring` ఫిక్స్డ్ బఫర్లను సపోర్ట్ చేస్తుంది: `register_buf_li` `IoSliceRaw` లిస్ట్ ద్వారా `IORING_REGISTER_BUFFERS` రిజిస్టర్ చేస్తుంది, `file_read_fixed_at` మరియు `file_write_fixed_at` స్లాట్ ఇండెక్స్ ఆధారంగా `READ_FIXED` / `WRITE_FIXED` ద్వారా వెళ్తాయి, ప్రతి ట్రాన్స్‌ఫర్‌లోని పేజ్-లాక్ ఖర్చును తొలగిస్తాయి; `unregister_buf_li` అన్‌రిజిస్టర్ చేస్తుంది, డ్రైవర్ డీస్ట్రక్షన్ వేళ రింగ్ క్లోజ్ చేయడానికి ముందు ఆటోమేటిక్‌గా అన్‌రిజిస్టర్ చేస్తుంది.
- `register_buf_li` `unsafe` పద్ధతి: రిజిస్ట్రేషన్ కాలంలో బఫర్ అడ్రెస్ మరియు లెంగ్త్ వాలిడ్‌గా ఉండాలి, రీలీజ్ లేదా రీ-అలాగేషన్ అవ్వకూడదు. `epoll` బ్యాక్‌ఎండ్‌కు ఫిక్స్డ్ బఫర్ టేబుల్ లేదు, రిజిస్ట్రేషన్ `Unsupported` తిరిగి ఇస్తుంది, అన్‌రిజిస్ట్రేషన్ నాప్.

### Non-Linux cross-build

ని-లీనుక్స్ టార్గెట్‌లలో డ్రైవర్లు, నెట్‌వర్క్ మరియు ఫైల్ టైప్‌లు ఎక్స్‌పోర్ట్ అవ్వవు; crate బాడీ ఖాళీ, ఇపరం వర్క్‌స్పేస్ macOS, Windows మొదలైన వాతావరణాల్లో క్రాస్-ప్లాట్‌ఫారం కాంపైలేషన్ మరియు చెక్‌లు పూర్తి చేయగలుగుతుంది.
