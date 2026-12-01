[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio నెట్‌వర్క్ స్టాక్‌కు సాధారణ పునాది. ఇది వివిధ ట్రాన్స్‌ఫర్ బ్యాక్‌ఎండ్‌ల సాధారణ భాగాన్ని ఒకే స్థరంలో ఉంచుతుంది: అద్దెస్సు లీటరల్‌ల అదే-స్థాన పార్సింగ్, కోర్‌వారీ లేజీగా సృష్టించే బఫర్ పూల్, సాకెట్ ఆప్షన్ బీల్డర్, మరియు ఇంకా ఏ కోర్‌కైనా స్వీకరించని లీనియర్ సాకెట్ హ్యాండిల్.

ఇంటర్‌ఫేస్‌ను సింగిల్-కోర్ ఈవెంట్ లూప్ చుట్టూ రూపొందించారు. `NetCore<D>` ఒక డ్రైవర్‌ను మరియు ఒక బఫర్ పూల్‌ను కలిగి ఉంటుంది, `Unbound<D>` అమర్చబడిన కానీ నమోదు చేయని సాకెట్‌ను సూచిస్తుంది, `ToSockAddr` సంఖ్యాత్మక అద్దెస్సు‌లను మాత్రమే పార్స్ చేస్తుంది, డొమైన్ నేమ్ క్వెరీలు చేయదు.

## ప్రధాన లక్షణాలు

- సున్నా అలొకేషన్ అద్దెస్సు పార్సింగ్: `ToSockAddr` యొక్క `to_sock_addr` మరియు `first_sock_addr` టెక్స్ట్‌ను అదే స్థానంలో `SocketAddr`‌గా పార్స్ చేస్తాయి, డొమైన్ పార్సింగ్ చేయవు. `SingleAddrIter` ఫలితాన్ని స్ట్యాక్‌పై ఉన్న `Option<SocketAddr>`‌లో భరిస్తుంది, `size_hint`, `count` మరియు `ExactSizeIterator::len` ఈ ఒక ఫీల్డ్ నుండే తీసుకువస్తాయి. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` మరియు `&T` కు అమలు చేయబడింది; టెక్స్ట్ చెల్లదు అయితే `NetError::InvalidAddr` తిరిగి వస్తుంది, మూలం ఖాళీ అయితే `NetError::EmptyAddr` తిరిగి వస్తుంది.
- లేజీ బఫర్ పూల్: `NetBufPool<D>` రెండు `OnceCell`‌లను వాడి డ్రైవర్-నిర్వహిత పూల్‌ను మరియు స్థానిక అరీనా పూల్‌ను వేరుగా భరిస్తుంది. `NetBufPool::new` మరియు `NetCore::new` కేవలం ఖాళీ స్లాట్‌లు సృష్టిస్తాయి, బఫర్‌లను అలొకేట్ చేయవు; `driver_pool` మొదటిసారి పిలవబడినప్పుడు మాత్రమే `NetDriver::buf_pool_new`‌ను అడుగుతుంది, విఫలమైతే కాష్ చేయదు, తదుపరి పిలుపులో మళ్ళీ ప్రయత్నిస్తుంది; `local_pool` మొదటిసారి పిలవబడినప్పుడు మాత్రమే `BufPool::with_cfg` తో పూల్ సృష్టిస్తుంది. `alloc(size)` `size`‌ను భరించగల అతి చిన్న `SizeClass`‌ను ఎంచుకుంటుంది, `alloc_class(class)` నిర్దిష్ట సైజ్ క్లాస్‌ను నేరుగా తీసుకుంటుంది.
- 1 Hz రీక్లేమ్ హుక్: స్థానిక పూల్ సృష్టించబడినప్పుడు ఇప్పటికే `hio_exec::CoreContext` లో ఉంటే, `hio_exec::try_register_reclaim` ద్వారా `ReclaimHook`‌గా నమోదు చేస్తుంది, ఎగ్జిక్యూటర్‌యొక్క ప్రతి-సెకను రీక్లేమ్ టిక్ తర్వాత `on_reclaim`‌ను పిలిచి ఖాళీ అరీనాను విడుదల చేస్తుంది. `is_reclaim_registered` నమోదు ఫలితాన్ని రిపోర్ట్ చేస్తుంది; కాంటెక్స్ట్ లో లేనప్పుడు పూల్ అనమోదితంగా ఉంటుంది, స్టార్ట్-అప్ లూప్ కంటే ముందు పూల్ సృష్టించవచ్చు. `trim_idle_rss(now_ns)` పూల్ ఇప్పటికే ఉంటే ఒకే రీక్లేమ్ ప్రక్రియను మాన్యువల్‌గా ట్రిగర్ చేస్తుంది, సృష్టించని పూల్ అందువల్ల సృష్టించబడదు; `NetBufPool` విలీనమయ్యే సమయంలో హుక్‌ను డిస్‌రిజిస్టర్ చేస్తుంది.
- లీనియర్ అన్‌బౌండ్డ్ హ్యాండిల్: `Unbound<D>` `NetDriver::UnboundSock`‌ను వ్రాప్ చేస్తుంది, `Domain` మరియు `SockType`‌ను భరిస్తుంది, విలువగా త్రెడ్ల మధ్య మరబాటు చేస్తుంది. `adopt` హ్యాండిల్‌ను వినియోగించి లక్ష్య కోర్‌లో `NetDriver::sock_adopt`‌ను పిలుస్తుంది, అదే డెస్క్రిప్టర్ రెండుసార్లు నమోదు చేయబడదు. `SockOpt` `SockCfg` యొక్క కోపీయేబుల్ బీల్డర్, `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` మరియు `with_v6_only`‌ను అందిస్తుంది. `NetCore<D>` రెండు `Rc`‌లు వాడి డ్రైవర్ మరియు పూల్‌ను షేర్ చేస్తుంది, `clone` రెఫరెన్స్ కౌంట్‌ను మాత్రమే పెంచుతుంది.
- తక్కువ కప్లింగ్ మరియు త్రెడ్ సింక్‌క్రొనైజేషన్ లేనిది: క్రేట్ `thiserror` తప్ప `hio_trait`, `hio_buf` మరియు `hio_exec`‌లకు మాత్రమే అవలంబన, `hio_sync`, `hio_dns` లేదా ప్రోటోకల్ క్రేట్‌లకు అవలంబన లేదు. `NetBufPool` `PhantomData<*mut ()>` వాడి `!Send + !Sync`‌ను నిలుపుతుంది, `NetCore<D>` లోని `Rc<NetBufPool<D>>` ద్వారా అదే నిబంధనను వారసంగా పొందుతుంది; త్రెడ్ల మధ్య కేవలం `Unbound<D>` యొక్క ఓనర్‌షిప్‌ను మరబాటు చేస్తుంది. పూల్ లోని స్థితి `Rc`, `Cell` మరియు `RefCell` ద్వారా సాధించబడుతుంది, యాటమిక్ ఇన్‌స్ట్రక్షన్‌లు లేదా లాక్‌లు లేవు.

## మోడ్యూల్ నిర్మాణం

- `src/lib.rs`: మోడ్యూల్ ప్రకటనలు, క్రేట్ స్థాయి డాక్యుమెంటేషన్, గ్లోబల్ లింట్ నిబంధనలు మరియు క్రేట్ రూట్ రీ-ఎక్స్‌పోర్ట్‌లు.
- `src/error.rs`: `NetError` విఫలం శాఖలు, `Result<T>` అలీయాస్ మరియు `std::io::Error`‌కు మార్పిడి.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` మరియు అన్ని అద్దెస్సు మూలాల అమలు.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` మరియు `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` మరియు `NetCore<D>`.
- `examples/net_base.rs`: అద్దెస్సు పార్సింగ్, లేజీ బఫర్ పూల్ మరియు అన్‌బౌండ్డ్ సాకెట్‌ల పూర్తి ప్రదర్శన.

## ఉపయోగ ఉదాహరణలు

క్రింది పూర్తిగా రనబుల్ ఉదాహరణ `examples/net_base.rs`‌కు అనుగుణంగా ఉంది:

```rust
//! Parse socket addresses in place, borrow lazily created pool buffers and
//! adopt a linear unbound socket on one core.

use std::{
  error::Error,
  net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use hio_buf::SizeClass;
use hio_exec::CoreContext;
use hio_mock::MockDriver;
use hio_net::{DEFAULT_DRIVER_BUF_CAP, DEFAULT_DRIVER_BUF_LEN, NetCore, SockOpt, ToSockAddr};
use hio_trait::{Domain, DriverCfg, SockType};

/// Parses text and value sources without touching the heap.
fn parse_demo() -> Result<(), Box<dyn Error>> {
  // A text literal is parsed in place: no DNS lookup and no intermediate
  // string. IPv4 and IPv6 literals share the same entry point.
  let v4 = "127.0.0.1:8080".first_sock_addr()?;
  let v6 = "[::1]:443".first_sock_addr()?;
  assert_eq!(v4.to_string(), "127.0.0.1:8080");
  assert_eq!(v6.to_string(), "[::1]:443");

  // An address value plus a port is already in memory, so the tuple source
  // only wraps it into a `SocketAddr`.
  let pair4 = (IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 9000).first_sock_addr()?;
  let pair6 = (IpAddr::V6(Ipv6Addr::LOCALHOST), 9001).first_sock_addr()?;
  assert_eq!(pair4.to_string(), "10.0.0.1:9000");
  assert_eq!(pair6.to_string(), "[::1]:9001");

  println!("v4={v4} v6={v6} pair4={pair4} pair6={pair6}");
  Ok(())
}

/// Creates both pools on first use and adopts one unbound socket.
fn core_demo() -> Result<(), Box<dyn Error>> {
  let cfg = DriverCfg::new();
  let (driver, _wake) = MockDriver::new(&cfg)?;
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  let core = NetCore::new(driver);

  // `NetCore::new` wraps an uninitialised pool: neither backing pool exists
  // yet, so constructing the core allocates no buffer storage.
  assert!(!core.pool().is_driver_init());
  assert!(!core.pool().is_local_init());
  assert!(!core.pool().is_reclaim_registered());

  // The first local borrow creates the arena pool. Because this runs inside an
  // entered core context, the pool also registers its 1 Hz reclaim hook.
  let block = core.pool().alloc_class(SizeClass::K1);
  assert_eq!(block.class(), SizeClass::K1);
  assert_eq!(block.cap(), SizeClass::K1.block_size());
  assert_eq!(block.len(), 0);
  assert!(core.pool().is_local_init());
  assert!(core.pool().is_reclaim_registered());

  // `alloc` picks the smallest class that holds the requested size.
  let sized = core.pool().alloc(3000).expect("3000 fits a size class");
  assert_eq!(sized.class(), SizeClass::K4);
  assert_eq!(sized.cap(), SizeClass::K4.block_size());

  // The driver-owned receive pool is created by the backend on its first
  // borrow and cached afterwards; a failed creation would not be cached.
  let pool = core.pool().driver_pool(core.driver())?;
  assert_eq!(pool.total_cap(), usize::from(DEFAULT_DRIVER_BUF_CAP));
  assert_eq!(pool.buf_len(), DEFAULT_DRIVER_BUF_LEN as usize);
  assert!(core.pool().is_driver_init());

  // Options are a copyable builder over the contract's `SockCfg`.
  let opt = SockOpt::new()
    .with_reuse_addr_port()
    .with_nodelay(true)
    .with_buf_size(64 * 1024, 32 * 1024);
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &opt)?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);

  // `Unbound` is a linear handle: adoption consumes it and registers it on
  // this core, so the same descriptor cannot be adopted twice.
  let sock = unbound.adopt(core.driver())?;
  println!("adopted socket: {sock:?}");
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  parse_demo()?;
  core_demo()?;
  Ok(())
}
```

## డిజైన్ నేపథ్యం

స్టాండర్డ్ లైబ్రరీ యొక్క `ToSocketAddrs` టెక్స్ట్‌ను డొమైన్ పార్సింగ్‌కు అందిస్తుంది, అలొకేషన్ కావచ్చు, బ్లాకింగ్ కావచ్చు, మరియు న్యూమరికల్ పార్సింగ్‌ను నేమ్ పార్సింగ్‌తో ఒకే పథంలో కలిపుతుంది. `hio_net` సంఖ్యాత్మక అద్దెస్సు‌లకు మాత్రమే బాధ్యత: టెక్స్ట్‌ను అదే స్థానంలో `SocketAddr::parse`‌కు అందిస్తుంది, డొమైన్ నేమ్ ష్ట్ర్‌కింగ్‌ను పై స్థరంలో ఉన్న `hio_dns`‌కు వదిలేస్తుంది. `ToSockAddr` ట్రేట్‌తో టెక్స్ట్, `SocketAddr`, అద్దెస్సు-పోర్ట్ ట్యూపుల్స్ మరియు అరేల వంటి మూలాలను ఏకీకరిస్తుంది, ప్రోటోకల్ కోడ్ కాల్ చేసినది ఏ రకమైనదో గుర్తించాల్సిన అవసరం లేదు; `SingleAddrIter` ఫలితం ఒకటి కూడా ఇటరేటర్ రూపంలో తిరిగి రావడాన్ని అనుమతిస్తుంది, బాక్సింగ్ లేదా `Vec` అలొకేషన్ అవసరం లేకుండా.

బఫర్ పూల్ ఎంపిక కనెక్షన్లు నిజంగా నిర్వహిత రీసీవ్‌ను ఉపయోగిస్తున్నాయో లేదోపై ఆధారపడుతుంది. సాధారణ సాకెట్లను మాత్రమే పంపే-వెచ్చు ప్రోగ్రామ్‌లకు డ్రైవర్ పూల్ అవసరం లేదు, కొంత తక్కువ ప్రోటోకల్ పార్సింగ్ మాత్రమే చేసే ప్రోగ్రామ్‌లకు పెద్ద అరీనా అవసరం లేదు. రెండు `OnceCell`‌లు సృష్టించే సమయాన్ని మొదటి బోరోయ్ వరకు వాయిదా వేస్తాయి, `NetBufPool::new` దానితో హీప్ అలొకేషన్ ఉత్పత్తి చేయదు, `NetCore::new` షేర్డ్ హ్యాండిల్‌కు మాత్రమే ఒక `Rc` అలొకేట్ చేస్తుంది; `driver_pool` విఫల ఫలితం స్లాట్‌లో రాయబడదు, ఒకసారి తాత్కాలిక లోపం పూల్‌ను శాశ్వతంగా అప్రాప్యంగా చేయకుండా ఉండటం కోసం. డ్రైవర్ పూల్ బ్యాక్‌ఎండ్ నిర్దీష్ట బ్లాక్ సంఖ్యతో అలొకేట్ చేస్తుంది, స్థానిక పూల్ సైజ్ క్లాస్‌ల ద్వారా అరీనా మ్యాప్ చేస్తుంది, రెండు వివిధ ఉద్దేశ్యాలను కలిగి ఉన్నాయి, అందువల్ల ఒకటి మరొకటిని ట్రిగర్ చేయదు.

అరీనా ట్రాఫిక్ బర్స్ట్‌లు సమయంలో విస్తరిస్తుంది, బర్స్ట్ ముగిసిన తర్వాత ఖాళీ బ్లాక్‌లు ఇంకా మ్యాప్డ్ పేజెస్‌ను ఆక్రమిస్తున్నాయి. ప్రతి కోర్‌కు ఇప్పటికే ఎగ్జిక్యూటర్ రీక్లేమ్ టిక్ ఉంది, పూల్ కేవలం `ReclaimHook`‌గా నమోదు చేసుకోవడం చాలు, స్వంత టైమర్ లేదా బ్యాక్‌గ్రౌండ్ త్రెడ్ అవసరం లేదు; ఒక సెకన్ గ్రానులారిటీ ఖాళీ మెమరీని రీక్లేమ్ చేయడానికి పుష్కరం, మరియు రీక్లేమ్ దానివల్ల బలన్ తయారవ్వదు. రీక్లేమ్ పూల్‌పై కాదు ఎగ్జిక్యూటర్‌పై వుండుతుంది: ఖాళీ నిర్ణయానికి ఏకీకృత క్లాక్ మూలం ఉంటుంది, పూల్ దాని స్వంత టైమర్‌ను భరించాల్సిన అవసరం లేదు, మరియు తాను ఎన్నైన రన్‌నింగ్ లూప్ లో ఉందని అనుకరించాల్సిన అవసరం లేదు.

సాకెట్ డెస్క్రిప్టర్ ఒకసారే నమోదు చేయబడుతుంది, `Unbound` కాన్‌యూమ్-స్టైల్ `adopt` ద్వారా ఈ నిబంధనను టైప్ సిస్టమ్‌లో రాయబడుతుంది: హ్యాండిల్ విలువగా పంపబడుతుంది, స్వీకరించిన తర్వాత అసలు విలువ ఇంకా ఉండదు. పూల్ స్థితి సింగిల్-కోర్‌కు చెందింది, `NetBufPool` యొక్క `!Send + !Sync` త్రెడ్ల మధ్య షేరింగ్‌ను కాంపైల్ ఎర్రర్‌గా చేస్తుంది; క్రాస్-కోర్ కేవలం `Unbound`‌ను మరబాటు చేస్తుంది, అది కలిగి ఉన్న స్వరూప హ్యాండిల్ `Send`. అందువల్ల యాటమిక్ కౌంట్‌లు లేదా లాక్‌లు అవసరం లేవు, యథార్థతను ఓనర్‌షిప్ తో సింక్‌క్రొనైజేషన్ ప్రత్యేకాలు తో కాదు హామీ ఇస్తుంది.
