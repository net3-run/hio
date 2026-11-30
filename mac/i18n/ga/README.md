[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Cúlchúl macOS do threalán hio, curtha i bhfeidhm go díreach ar an gcluaise `kevent64` a bhaineann le `kqueue`; soláthraíonn sé don luasgluaire aon-chroí: bainistiú toipeolaíochta agus cáilíochta seirbhíse, túsáil idir léaráin, cásca gháire socad, TCP, UDP, socaid idirghníomhaireachta Unix, agus pascale comhaid ar bhonn teagmhas.

Níl `eventfd` ag macOS, agus ní féidir cur isteach asínchrónach a dhéanamh ar shocaid. Iompraíonn `hio_mac` an luasgluaire le deascriúchán amháin `kqueue`; tagann cur isteach, glanadh agus túsáil ar an gcéad bhealach. Ní féidir comhaid ghnátha a thiomnú ag `kqueue`; cuirtear iad le léaráin phascail chomhaid ar bhonn teagmhas.

## Príomhghnéithe

- Lúb imeachtaí aon-tuairisceora: úsáideann aighneacht, baint agus múscailt an `kqueue` céanna; seoltar athruithe chuig an eithne i mbaisc 128 agus léitear admháil `EV_ERROR`, agus is é 128 an uasteorainn chéanna do bhaisc imeachtaí.
- Gáire imeall-bhunaithe: ar an gcéad ghlanú, glactar `EVFILT_READ` agus `EVFILT_WRITE` (`EV_CLEAR`) in éagán, agus cuirtear clárú ar aghaidh go mórán leis an gcúpla eile de `submit_wait`; ní chuirtear athruithe ar aghaidh sa staid bhuan; ceanglaítear gach socad go díreach le cásca aon-chroí `Rc<SockReady>`, is saor ó chluc an bhealach teann.
- Múscailt tras-snáithe: coinníonn `MacWake` bratach dúisithe chomhroinnte agus `EVFILT_USER` cláraithe; nuair a bhíonn an lúb sprice ag rith ní athraítear ach an bhratach, agus ní théitear isteach san eithne le `NOTE_TRIGGER` ach amháin nuair a bhíonn an sprioc ina chodladh nó ar tí codladh.
- Socrú cáilíochta seirbhíse: parsálann `MacTopo` eithrí feidhmíochta agus eithrí éifeachtúlachta ó `hw.perflevel*`; le linn socrúcháin socraítear aicme cáilíochta seirbhíse `pthread` agus cuirtear leid chleamhnais taisce Mach leis.
- Pascale diosca roghnach: osclaíonn `FsPool` ar an gcéad oibríocht comhaid, agus fanann léaráin oibre ar chróin fhulamhach le `QOS_CLASS_USER_INITIATED`, ag seachaint costas túsála idir-chlaiste na gathraithe síneadhtha; cumarsáid idir an croí agus léaráin oibre trí dhá fháinne aon-tháirgeoir-aon-úsáideoir atá comhcheangailte go 128 bheet, na suíomhanna fáinne srianta go líne cháis amháin (`FsOp` ≤ 48 bheet, `SubJob` agus `DoneJob` ≤ 64 bheet), agus na boscaí `OpenPath` agus `IovSet` atá saor a chur ar ais sa phascale chun athúsáid.
- Milleadh sioncrónach: scaoil `Drop` ar `MacFile` agus `MacSock` deascriúchán agus clárú gáire go díreach ar an léaráin a thógann iad, trí `file_drop` / `sock_drop` réamhshocraithe; níl aon chur i gcló á dhéanamh, agus níl braithe ar an luasgluaire a bheith ag rith.
- Slisní gnéithe ortagánacha: tá geataí ar leith ag `net`, `tcp`, `udp`, `uds` agus `fs`, agus tugtar isteach na bunphrionsabail chomhfhreagracha de réir mar is gá.

## Geataí gnéithe

| Ainm Gné     | Gnéithe comhcheangailte | Cumais nua                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Gné bhreosán réamhshocraithe | Gan | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net` | Gan | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、tábla réidhcheadach ceanglacha |
| `tcp` | `net` | `TcpDriver` cur chun feidhme、ceangal a dhéanamh le `connectx`、seoladh/gabháil veicteoireach、pacéid ábhailte a ghabháil de réir thuairim `kevent64_s::data` |
| `udp` | `net` | `UdpDriver` cur chun feidhme、sealúdú/glacadh i ngrúpaí 64 phacéid、seoladh/gabháil ECN、seiceáil spriocphointe ar sheoladach ceangailte |
| `uds` | `net` | `UdsDriver`、`UdsHandlePassDriver`（aistríú adamach il-láimhse le `SCM_RIGHTS`） |
| `fs` | Gan | `MacFile`、`FsOp`、`FsPool`、an tacar iomlán comh-ainmneacha asionnacha le `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`） |
| `watch` | Gan | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/píopa）le `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm` | Gan | `ShmDriver` le `MacShm`（`shm_open` + `mmap`） |
| `proc` | Gan | `ProcSpawnDriver`（oidhreacht ábhartha le `posix_spawnp`、`Suspend`/`Resume`/`Kill`） |
| `tty` | Gan | `TtyDriver` le `MacRawGuard` |
| `signal` | Gan | `SignalDriver` le `MacSignal`（`EVFILT_SIGNAL`） |

Nuair a chumasaítear `fs` agus `tcp` le chéile, cuireann `MacDriver` `SendFileDriver` i bhfeidhm de bhreis, ag aistriú raonta comhaid chuig soicéad trí `sendfile` Darwin.

## Leagan amach comhad

- `src/lib.rs`: eagrú modúl, geataí gnéithe agus onnmhairí poiblí fhréamh an chráta.
- `src/error.rs`: `MacError` agus an tiontú go `io::Error`.
- `src/topo.rs`: parsáil toipeolaíochta agus socrú cáilíochta seirbhíse `MacTopo`, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: bratach dúisithe chomhroinnte agus cur i bhfeidhm múscailte `EVFILT_USER` mar `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` agus lúb imeachtaí `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, ionchódú seoladh soicéid agus fanacht ar réidheacht.
- `src/tcp.rs`: `TcpDriver`, bunú naisc le `connectx`, veicteoir-ghlacadh/veicteoirsheoladh, glacadh bainistithe agus `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, baiscphróiseáil `recvmsg_x`/`sendmsg_x` agus aisiompú de réir pacáid.
- `src/uds.rs`: `UdsDriver`, ionchódú seoladh fearann Unix agus aisghabháil cosán atá imithe i léig.
- `src/fs_pool.rs`: `FsPool`, fáinne aon-táirgeora/aon-tomhaltóra, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` agus `SendFileDriver`.
- `examples/wake_cancel.rs`: taispeántas de mhúscailt tras-snáithe, de dhraenáil chúnta, d'aighneacht shealadach agus d'aisghabháil díomhaoin.

## Úsáid agus comhéadan

Freagraíonn an sampla iomlán inrite thíos do `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Tiománaí bunúsach agus múscailt tras-snáithe

- Cuireann `MacPlatform` `Platform` i bhfeidhm; filleann `probe_topo` `MacTopo`; cruthaíonn `new_driver` `Rc<MacDriver>` atá ceangailte leis an snáithe reatha agus `MacWake` is féidir a aistriú idir snáitheanna. Tá `MacDriver::new` ar fáil mar chomhbhrí.
- Cuireann `MacDriver` `IoDriver` i bhfeidhm agus soláthraíonn sé `flush_submit`, `submit_wait`, `reclaim_idle` agus `local_wake`. Fanann `submit_wait(None)` go dtí críochnú, múscailt nó comhartha; cuireann `Some(d)` teorainn leis an bhfad feithimh; gearrtar amanna feithimh atá níos faide ná `i32::MAX` soicind.
- Tá `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` agus `register_aux_drain` ag `MacDriver` freisin. Nuair a chumasaítear `net`, soláthraítear `ready_live_cnt` agus `ready_seg_cnt`; nuair a chumasaítear `fs`, soláthraítear `fs_pool_started` agus `fs_pool`.
- Filleann `AuxDrain::drain` líon na n-iontrálacha a próiseáladh sa bhabhta seo. Déanann `submit_wait` draenáil ar fhoinsí cláraithe uair amháin roimh chodladh agus uair eile tar éis filleadh, mar sin ní gá fanacht le hamadóir le haghaidh iontrálacha a bhrúnn an snáithe lárnach isteach; sroicheann iontrálacha a bhrúnn snáitheanna eile isteach in éineacht leis an múscailt.
- Cuireann `MacWake` `RemoteWake` i bhfeidhm; is féidir `wake` a ghlaoch ar aon snáithe. Tar éis an láimhseáil a dhúnadh, ní dhéanann an glao aon rud; nuair a bhíonn an lúb sprice ag rith, ní shocraítear ach an bhratach chomhroinnte, agus ní spreagtar `EVFILT_USER` ach amháin nuair a bhíonn an sprioc díomhaoin.

### Iniúchadh toipeolaíochta agus clog

- Cuireann `MacTopo` `Topology` i bhfeidhm; léann sé `hw.nperflevels` chomh maith le `hw.perflevel{level}.logicalcpu` agus `hw.perflevel{level}.physicalcpu`, agus cuireann sé leibhéal náid síos mar eithrí feidhmíochta agus an chuid eile mar eithrí éifeachtúlachta. Nuair nach bhfuil an crann sin ann, téitear ar ais chuig `hw.logicalcpu`, `hw.ncpu` agus `hw.physicalcpu`.
- Socraíonn `pin_current` `QOS_CLASS_USER_INTERACTIVE` nó `QOS_CLASS_UTILITY` de réir chineáil an eithre, agus scríobhann sé lipéad cleamhnais taisce trí `thread_affinity_policy`; léann `pin_verify` an beartas cleamhnais ar ais, agus nuair nach dtacaíonn an eithne leis an bhfiosrú, úsáidtear leid cáilíochta seirbhíse an tsnáithe reatha.
- Cuireann `MacClock` `Clock` i bhfeidhm; léann `now_ns` agus `mono_now_ns` araon `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Soláthraíonn commpage an clog seo, ní théann an sampláil isteach i nglao córais, agus fanann sé monataónach feadh shaolré an phróisis.
- Ní bhíonn an modúl `platform` ann ach i dtógálacha macOS, agus bíonn `IS_NATIVE` fíor i gcónaí.

### Soicéid ghinearálta agus maoláin

Ní mór an ghné `net` a chumasú.

- Iamhann `UnboundSock` tuairisceoir nach mbaineann le haon lúb fós; cuireann sé `AsRawFd` agus `AsFd` i bhfeidhm; is féidir `domain` agus `sock_type` a úsáid chun an teaghlach prótacal agus an cineál a fheiceáil, agus aistrítear idir eithrí é de réir luacha.
- Is soicéad é `MacSock` atá uchtáilte ag lúb cheana féin, agus soláthraíonn sé `raw_fd`, `domain`, `sock_type` agus `AsRawFd`. Ní féidir an cineál seo a thrasnú idir snáitheanna, agus tugtar an sliotán réidheachta ar ais nuair a scriostar é.
- Soláthraíonn `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` agus `mapped_byte_cnt`; soláthraíonn `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice`, agus cuireann sé `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` agus `SetLen` i bhfeidhm.
- Tá `NetDriver` curtha i bhfeidhm ag `MacDriver`, ag soláthar `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, agus `sock_drop` réamhshocraithe. Cuirtear gach deascriúchán nua i gcomhbhrúnas, `FD_CLOEXEC`, agus `SO_NOSIGPIPE`, agus déantar athúsáid seolta, `TCP_NODELAY`, buafanna cur/taisce, agus `IPV6_V6ONLY` de réir `SockCfg`.
- Scríobhtar ionchódú an tseoladh isteach i `sin_len` nó `sin6_len`; agus é á dhíchódú, seiceáiltear ar dtús go bhfuil an fad sách fada chun an teaghlach seoladh agus an t-athraitheach comhfhreagrach a chlúdach, ansin léitear na réimsí.

### Iompar TCP agus seoladh comhad

- Tar éis an ghné `tcp` a chumasú, cuireann `MacDriver` `TcpDriver` i bhfeidhm: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` agus `tcp_shutdown`.
- Glaonn `tcp_connect_with` ar `connectx` ar dtús agus seolann sé an chéad phacáid in éineacht le SYN; nuair a dhiúltaíonn an eithne don ghlao sin, téann sé ar ais chuig `connect` rialta móide seoladh. Tar éis nasc aisioncronach a chríochnú, idirdhealaítear rath agus diúltú le `SO_ERROR`.
- Úsáideann veicteoir-ghlacadh agus veicteoirsheoladh `readv` agus `writev`; coinnítear suas le 16 `iovec` ar an chruach, agus aistrítear iad siúd thar a bhfuil chuig an gcarn faoi theorainn `IOV_MAX`. Níl aon chosán nialas-chóipeála ag `tcp_send_zc` ar Darwin, agus tá sé mar an gcéanna le `tcp_send`.
- Léann `tcp_recv_managed` an leid beart atá ag gabháil leis an imeacht réidheachta, agus má bhíonn gá leis déanann sé athsheiceáil le `FIONREAD` agus le haon `MSG_PEEK` amháin, ansin faigheann sé ar iasacht an bloc linne is lú de réir an leide; má thiteann an leid ar gcúl, tugtar an bloc linne ar ais agus téitear a chodladh arís.
- Nuair a chumasaítear `fs` agus `tcp` le chéile, úsáideann `MacDriver::send_file_fd` agus `SendFileDriver::send_file_raw` `sendfile` chun raon comhaid a aistriú. Scríobhann an eithne an líon beart atá curtha chun cinn fiú ag `EAGAIN` nó nuair a chuirtear isteach ar chomhartha; cuireann an lúb an fritháireamh chun cinn dá réir; filleann iarrataí faid nialas go díreach sula ndéantar an glao.

### Baiscphróiseáil UDP agus ECN

Ní mór an ghné `udp` a chumasú.

- Cuireann `MacDriver` `UdpDriver` i bhfeidhm, lena n-áirítear cumraíocht shioncronach (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), glacadh/seoladh aonphacáid agus baiscphacáid aisioncronach (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), agus cosáin thapa neamhbhacacha (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Is é 64 datafram an uasmhéid in aghaidh na baisc. Réitítear `recvmsg_x` agus `sendmsg_x` trí `dlsym(RTLD_DEFAULT, ...)` ar an gcéad úsáid agus cuirtear i dtaisce iad de réir an phróisis; má bhíonn an tsiombail in easnamh nó má fhilleann `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, téitear ar ais chuig `recvmsg` agus `sendmsg` de réir pacáid. I dtógálacha dífhabhtaithe, cuireann `HIO_MAC_UDP_NO_MSG_X` ar chumas an cosán aisiompthe a fhorceangal.
- Dearbhaítear `MsghdrX` de réir `struct msghdr_x` XNU, agus ceanglaíonn dearbhuithe ag am tiomsaithe fritháireamh gach réimse den `msghdr` phoiblí, chomh maith le méid agus ailíniú an fhionraíonaigh iomláin, leis an struchtúr sin.
- Léann an taobh glactha aicme tráchta gach pacáid trí `IP_RECVTOS` nó `IPV6_RECVTCLASS`, agus tógtar an dá ghiotán is ísle mar chódphointe ECN; scríobhann `set_tos_ecn` `IP_TOS` agus `IPV6_TCLASS` faoi seach.
- I mbaiscsheoladh ar shocéad nasctha, léitear an taobh eile ar dtús le `getpeername` agus déantar é a chur i gcomparáid pacáid ar phacáid; má bhíonn neamhréir ann, tuairiscítear `EISCONN`, chun nach dtugann `sendmsg_x` neamhaird chiúin ar an seoladh cinn scríbe ar an gcosán tapa nasctha.
- Glacann `set_gro` le hiarratas ach ní dhéanann sé aon chomhtháthú, filleann `gso_max_seg` 1; tugann `udp_send_gso` gach deighleog don ghlao bhaisc mar dhatafram neamhspleách.

### Soicéid fhearann Unix

Ní mór an ghné `uds` a chumasú.

- Cuireann `MacDriver` `UdsDriver` i bhfeidhm agus soláthraíonn sé `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` agus `uds_shutdown`.
- Ní mór an cosán a bheith ina chosán comhaid neamhfholamh: diúltaítear d'ainm teibí a bhfuil NUL sa chéad bheart; déantar earráid freisin má tá NUL inmheánach ann nó mura n-oireann an cosán móide an NUL deiridh isteach i bhfad `sun_path`; agus é á ionchódú scríobhtar `sun_len`, agus clúdaíonn an fad an teaghlach seoladh, an cosán agus an NUL deiridh.
- Nuair a thagann `EADDRINUSE` ar `uds_bind`, déantar iniúchadh ar an gcosán ar dtús le hiniúchóir datafram: ní scriostar agus ní atriailtear ach iontrálacha atá imithe i léig ar comhad soicéid iad fós agus a fhilleann `ECONNREFUSED`; fanann éisteoirí gníomhacha, gnáthchomhaid, eolairí agus nascshiombailí mar atá siad.

### Oibríochtaí comhaid agus comhlann diosca

Ní mór an ghné `fs` a chumasú.

- Soláthraíonn `MacFile` `raw_fd`, `AsRawFd` agus `Debug`. Sábháiltear an tuairisceoir mar `Rc<OwnedFd>`; coinníonn oibríochtaí atá ar siúl a gclón féin, agus má chealaítear future agus má chaitear an láimhseáil uaidh, dúnann an sealbhóir deireanach fós é.
- Tosaíonn `MacDriver::fs_pool` `FsPool` de réir mar is gá. Filleann `submit` `FsFuture`, agus filleann `submit_batch` `Vec<FsFuture<R>>` atá curtha in ord na n-ionchur; is `(FsOutcome, R)` a n-aschur go léir; úsáidtear `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` agus `worker_qos` chun breathnadóireachta.
- Soláthraíonn `FsOp` `nop` agus `callback`, chomh maith leis na cruthaitheoirí neamhshábháilte `read_at` agus `write_at` a éilíonn ar an nglaoiteoir a chinntiú go bhfanann an tuairisceoir agus an maolán beo. Nuair a chaitear future uaidh roimh ré, déantar aicearú air de réir bhrataigh chealaithe an tsliotáin; feistítear an t-ualach tréigthe in aice an tsliotáin, agus scaoileann an snáithe lárnach é nuair a dhraenáiltear imeachtaí críochnaithe.
- Idir an snáithe lárnach agus na snáitheanna oibre tá dhá fháinne 256 sliotán d'aon-táirgeoir/aon-tomhaltóir; tá gach ceann den dá innéacs ar a líne taisce 128 beart. Sula dtéann snáithe oibre a chodladh agus sula mbuaileann an snáithe lárnach an clog, déantar fál `SeqCst`, chun nach gcaillfear múscailt de bharr atheagrú stórála agus lódála ar ARM64. Gabhann snáithe oibre panic in oibríocht agus foilsíonn sé críochnú earráide, chun nach gcaillfear sliotán fáinne go buan.
- Tá `FsDriver` curtha i bhfeidhm ag `MacDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` réamhshocraithe, ina theannta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Níl `O_DIRECT` ag Darwin; filleann `direct_supported` fíor, agus ar oscailt múchtar taisce mhaolánach aonfhoirmeach an tuairisceora le `F_NOCACHE`; má dhiúltaítear don leid sin teipeann an oscailt; ní dhéanann `no_cache` ach iarracht an taisce a mhúchadh. Seoltar gnáthléamh agus gnáthscríobh chuig snáithe oibre le `pread` agus `pwrite` faoi seach, agus ní sháraíonn fad aon iarratais amháin `i32::MAX`; i gcás láimhseála le `O_APPEND` úsáidtear `write` ina ionad, mar chaillfidh XNU an tseimeantaic fhoshocraithe ar `pwrite`.
- Téann `SyncMode::Data` agus `SyncMode::Barrier` de `file_sync` trí `F_BARRIERFSYNC`, agus téann `SyncMode::Full` trí `F_FULLFSYNC`; nuair nach dtacaíonn an t-imleabhar leis an ordú comhfhreagrach, téitear ar ais chuig `fsync`. Osclaíonn `fs_sync_dir` eolaire le `O_DIRECTORY` agus ansin déanann sé `F_FULLFSYNC`.
- Úsáideann `file_alloc` `F_PREALLOCATE` agus `F_PEOFPOSMODE` chun áirithint a dhéanamh go dtí deireadh an sprioc-raoin; iarrtar leanúnachas ar dtús, agus má theipeann, baintear an leanúnachas agus triailtear arís; úsáideann `file_advise` `F_RDAHEAD` chun réamhléamh seicheamhach a chur air nó as, agus filleann `Advise::DontNeed` go díreach.

### Tras-thógáil nach macOS

Ar spriocanna nach macOS ní thiomsaítear an tiománaí ná modúil líonra agus comhaid, agus onnmhairítear `MacError` agus `From<MacError> for io::Error` amháin; níl an modúl `platform` ann ach an oiread. Mar sin is féidir leis an spás oibre barr tras-thiomsú agus tras-sheiceáil a chur i gcrích i dtimpeallachtaí ar nós Linux agus Windows.
