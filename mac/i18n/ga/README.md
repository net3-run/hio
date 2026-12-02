# hio_mac

Cúl-ghné macOS do threorú hio, curtha i bhfeidhm go díreach ar an gcomhéadan `kevent64` de `kqueue`, ag soláthar do chiorcal rith aon-chluach: bainisteacht toipeolaíochta is cáilíochta seirbhíse, arbháil idir-sneachta, gléaslán réidh socket, TCP, UDP, soccais ceannais Unix agus pull comhaid a chuirtear ar siúl ar dhíothú.

Níl `eventfd` ag macOS, agus ní féidir seoladh asionach a thosú ar shoccais. Iolraíonn `hio_mac` an ciorcal le haon eascribir `kqueue`; tagann seoladh, bua is arbháil le chéile ar an mbealach céanna; ní féidir comhaid ginearálta a thiomáint le `kqueue`, tugtar iad chuig sneachtaí an phulla comhaid ar dhíothú.

## Príomhghnéithe

- Lúb imeachtaí aon-tuairisceora: úsáideann aighneacht, baint agus múscailt an `kqueue` céanna; seoltar athruithe chuig an eithne i mbaisc 128 agus léitear admháil `EV_ERROR`, agus is é 128 an uasteorainn chéanna do bhaisc imeachtaí.
- Réidhecthecht imeáin: ar an nglacadh chéad uair, gléasaítear `EVFILT_READ` is `EVFILT_WRITE` (`EV_CLEAR`), agus clárítear iad i mbaic leis an gciorcal eile de `submit_wait`; ní sheolann gnothaíocht iisteach/amach sa staid choinneach athrú níos mó; roinneann an tscamall láimhseáin `hio_reactor::Sock` an innil chomhroinnte, ceangailte go díreach le gléaslán aon-chluach `Rc<SockReady>`, gan slat ar an mbealach te. Tar éis seolta rathúil, scríobhann sé `set_registered(true)` go díreach de réir an réamhfhíric taitnithe, gan `udata` a dhíchódú ná táscaire a lorg; ní bhraitheann costas comhartha an chnagadóra péaraithe ar fhaid an athraithe; aistítear an réamhfhíric taitnithe ag an gcomharthóir `change_head`, gan an t-eaball a bhogadh a thuilleadh. Nuair a ghearrtar an réamhfhíric in aice láir an phéire, fanann an péir sin ar feabhas agus díolann sé líon taitnithe amháin; ní thugann scaoileadh socket ach cloch mháire ar a chuid athruithe agus bainionn sé na haicmí ar feabhas a oireann, comhbhrúnn an t-eaball uair amháin ag an seoladh eile, gan athshocrú eile ar na réamhghlúinéaráin in aghaidh gach socket.
- Scaoileadh moillithe eangalta: nuair a dhúnann an ciorcal atá iompartha ag an eascribir in úsáid, grúpaítear na leideanna scaoilte de réir a gcuid ciorcal úinéara; ní ghlacann gach ciorcal ach a ghrúpa féin, ní ghlacann leideanna scaoilte eile le scannál, agus scaoiltear grúpaí ciorcal imithe go díreach ag an tsneachta seo sula gcomhlánóidh an núicléas é.
- Oibriú leabhar comhpháirteach is ailíniú: slánaítear buafáil bhaic `getattrlistbulk` suas de réir `hio_buf::page_byte()`, agus téann eolas toir do `statfs` ar ais chuig an leabhar comhpháirteach nuair nach gcomhthaionnaíonn sé méid bloc; slánaítear raon `F_PREALLOCATE` amach de réir `hio_buf::io_align()` (níl níos lú ná 4 KiB leis an leabhar comhpháirteach), gan 4 KiB a mheas mar mhéid leabhar Apple Silicon a thuilleadh.
- Múscailt tras-snáithe: coinníonn `MacWake` bratach dúisithe chomhroinnte agus `EVFILT_USER` cláraithe; nuair a bhíonn an lúb sprice ag rith ní athraítear ach an bhratach, agus ní théitear isteach san eithne le `NOTE_TRIGGER` ach amháin nuair a bhíonn an sprioc ina chodladh nó ar tí codladh.
- Cuidiú cáilíochta seirbhíse: parsálann `MacTopo` chluachanna féachraíochta is chluachanna éifeachtúlachta ó `hw.perflevel*`, socraíonn sé clas `pthread` cáilíochta seirbhíse ag an gcuidiú, agus cuirtear comhartha cuimsíochta gléas Mach leis; glacann an ciorcal imeachta `QOS_CLASS_USER_INTERACTIVE`, is féidir le sneachtaí oibreach blocacha glacáil `QOS_CLASS_UTILITY` trí `background_worker_init`, nuair a dhiúltaíonn an núicléas fanann an clas oidhreachta amháin; déanann `hio_fsblock` clasaigh an tionscnóra don phull dísc féin.
- Pull dísc roghnach: cuireann `hio_fsblock::FsPool` i bhfeidhm ar an gcéad ghníomh comhaid, tá na sneachtaí oibreacha suite ar chluachanna féachraíochta le `QOS_CLASS_USER_INITIATED`, chun seachaint ag íoc moill arbhála idir-chluicre maidir le bualadh ginearálta; cumarsáid idir an núicléas is na sneachtaí oibreacha trí dhá fháinne tionscnóra amháin tomhalta amháin ailinithe 128 bheart, tá suíocháin na fáinne teoranta do líne gléasláin amháin (`FsOp` ≤ 48 beart, `SubJob` is `DoneJob` ≤ 64 beart), agus filleann boscaí folama `OpenPath` is `IovSet` ar an bpull chun athúsáide.
- Milleadh sioncrónach: scaoil `Drop` ar `MacFile` agus `MacSock` deascriúchán agus clárú gáire go díreach ar an léaráin a thógann iad, trí `file_drop` / `sock_drop` réamhshocraithe; níl aon chur i gcló á dhéanamh, agus níl braithe ar an luasgluaire a bheith ag rith.
- Slisní gnéithe ortagánacha: tá geataí ar leith ag `net`, `tcp`, `udp`, `uds` agus `fs`, agus tugtar isteach na bunphrionsabail chomhfhreagracha de réir mar is gá.

## Geataí gnéithe

| Ainm Gné     | Gnéithe comhcheangailte | Cumais nua                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Gné fholamh bhunúiseach | Níl | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain` |
| `net` | Níl | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, táscaire gléasláin réidh chomhroinnte `hio_reactor` |
| `tcp` | `net` | `TcpDriver` cur chun feidhme、ceangal a dhéanamh le `connectx`、seoladh/gabháil veicteoireach、pacéid ábhailte a ghabháil de réir thuairim `kevent64_s::data` |
| `udp` | `net` | `UdpDriver` cur chun feidhme、sealúdú/glacadh i ngrúpaí 64 phacéid、seoladh/gabháil ECN、seiceáil spriocphointe ar sheoladach ceangailte |
| `uds` | `net` | `UdsDriver`、`UdsHandlePassDriver`（aistríú adamach il-láimhse le `SCM_RIGHTS`） |
| `fs` | Níl | `MacFile`, `FsOp`/`FsPool` ó `hio_fsblock`, gach gníomh comhaid asionach is `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Gan | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/píopa）le `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm` | Gan | `ShmDriver` le `MacShm`（`shm_open` + `mmap`） |
| `proc` | Gan | `ProcSpawnDriver`（oidhreacht ábhartha le `posix_spawnp`、`Suspend`/`Resume`/`Kill`） |
| `tty` | Gan | `TtyDriver` le `MacRawGuard` |
| `signal` | Gan | `SignalDriver` le `MacSignal`（`EVFILT_SIGNAL`） |

Nuair a chumasaítear `fs` agus `tcp` le chéile, cuireann `MacDriver` `SendFileDriver` i bhfeidhm de bhreis, ag aistriú raonta comhaid chuig soicéad trí `sendfile` Darwin.

## Leagan amach comhad

- `src/lib.rs`: eagrú modúl, geataí gnéithe agus onnmhairí poiblí fhréamh an chráta.
- `src/tune.rs`: díorthú glan neamh-thoipeolaíoch: léimhriú clasaigh cáilíochta seirbhíse, slánú am fanachta de réir scála, slánú raon `io_align` is cúltaca déimhrithe, féin-ábhartha ar óstaí neamh-Darwin do thástálacha aonaid.
- `src/topo.rs`: parsáil toipeolaíochta `MacTopo` is cuidiú cáilíochta seirbhíse, déimhriú leabhar comhpháirteach is fuinnimh íseal, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: bratach dúisithe chomhroinnte agus cur i bhfeidhm múscailte `EVFILT_USER` mar `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` is ciorcal imeachta `kevent64`, staid réidh chomhroinnte `ReactorInner`; úsáideann an liosta gléasaithe comharthóir `change_head` is comhartha clocha mháire chun bogadh socket ar fhad a scrios, agus athúsáideann an clárú draineáil chomhchabhair `hio_posix::aux`.
- `src/watch.rs`: cur i bhfeidhm `WatchDriver` do chlóin, amharc ar dhúine próiseas is ar eascribithe gan chosaint; athúsáideann an tábla suíochán `hio_slab::GenSlab`, coinníonn tógán an watch comhartha watch ar na bithanna arda.
- `src/net.rs`: cur i bhfeidhm `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, chomh maith le seoladh `NetDriver` / `NetStdDriver` chuig an innil chomhroinnte.
- `src/tcp.rs`: seoladh `TcpDriver`, ceangal `connectx`, `sendfile` is seoladh scaipthe `writev` ó `StreamVecHost`.
- `src/udp.rs`: seoladh `UdpDriver` is próiseáil bhaic `recvmsg_x`/`sendmsg_x` ó `UdpBatchHost` le cúltaca in aghaidh an phacáiste.
- `src/uds.rs`: seoladh `UdsDriver`; soláthraítear seoltaí ceannais Unix, ceangal is aisghearráil bealaí sean ón innil chomhroinnte is ó `hio_posix::uds`.
- `src/fs.rs`: láimhseán neamhthréthrach `MacFile`, ceangal `FsBlockHost`, seoladh `FsDriver` is `SendFileDriver`; slánaíonn `file_alloc` an raon de réir `io_align` sula gcuirtear ar an bpull dísc, tagann an pull dísc is gníomhaíocht ginearálta comhaid ó `hio_fsblock`, cabhrú comhaid POSIX ó `hio_posix`.
- `src/fs_bulk.rs`: scanadh baic `getattrlistbulk` is léamh eolais toir ó `FsBulkDirDriver`; slánaítear an buafáil bhaic suas de réir an leabhair chomhpháirteach.
- `src/mount.rs`: léarscáil dheachta tábla cuingithe `EVFILT_FS` + `getfsstat` is measc difríochta (athúsáid `hio_trait::diff_mount_li`, ní chaitheann athrú fágtha is toir iomlán mar athchuingeáil); athúsáideann suíocháin an láimhseáin `hio_slab::GenSlab`, téann méid bloc toir atá in easaint ar ais chuig `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: taispeántas de mhúscailt tras-snáithe, de dhraenáil chúnta, d'aighneacht shealadach agus d'aisghabháil díomhaoin.

## Úsáid agus comhéadan

Freagraíonn an sampla iomlán inrite thíos do `examples/wake_cancel.rs`:

```rust
//! Arbháil idir-sneachta, draineáil chomhchabhair is seoladh gléasaithe ar chiorcal imeachta macOS amháin.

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

  /// Tréimhse a cheadaítear don seoltóir a rith.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Idirbhliain idir dá arbháil ón seoltóir.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Fanacht ghearr chun an léiriú a stopadh.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Líon na n-aicmeanna a chuirtear isteach ag gach arbháil ón táirgeoir.
  const ITEM_CNT: usize = 3;

  /// Foinse draineáil chomhchabhair a dréanann an ciorcal sula is iarrach gach fanacht.
  struct DrainHook {
    /// Líon na n-aicmeanna a chuir an táirgeoir isteach ach nach scaoíl an ciorcal fós.
    pending: Arc<AtomicUsize>,
    /// Líon na n-aicmeanna a scaoil an gúc seo sa mhaurlaí ciorcal.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Rith an léiriú.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Ní féidir aithint sneachta a chur in ionad ar macOS, ag an gcuidiú cuirtear clas cáilíochta seirbhíse an chluacha roghnaithe i gcustaim,
    // agus cuirtear comhartha cuimsíochta gléas Mach leis.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Ní choinníonn an ciorcal ach tagairt lag, rialaíonn an fhoinse a mhaurlaí féin.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Ní iompraíonn sneachta córais oibriúcháin ábhartha an ciorcal, mar sin nódlaíonn sé an t-áireamh arbhála amháin,
    // agus cuireann sé oibreach isteach don draineáil chomhchabhair.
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
    // Arbháil a shéan sula n-aschurfaidh an ciorcal ar ais, ní dhéanann sé ach scanadh neamh-blocach gan imeachta núicléise,
    // mar sin leanann an seoltóir ag arbháil, go dtí go mbriseann imeachta arbhála go díreach.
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

    // Ní ghléasaíonn an tógáil bhunúsach aon athrú núicléise, mar sin ní sheolann an glanadh aon rud.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Filltear fanacht theoranta nuair a bhíonn an t-uaireadóir tar éile, fiú mura gcríochnófar an gníomh.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Scaoileann glanadh folama na buafoinse a fág an bualadh ginearálta dréanthe ina dhiaidh.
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

- Cuireann `MacPlatform` `Platform` i bhfeidhm, a dtugann `probe_topo` `MacTopo`, a chruthaíonn `new_driver` `Rc<MacDriver>` ceangailte leis an tsneachta reatha is `MacWake` atá in-ghluaiseacht idir sneachtaí, agus déanann sé an tsneachta reatha a shocrú mar `QOS_CLASS_USER_INTERACTIVE` de réir a cumhachta. Tá `MacDriver::new` comhionann in úsáid; glacann `new_with_tick` scála fanachta go díreach.
- Cuireann `MacDriver` `IoDriver` i bhfeidhm, ag soláthar `flush_submit`, `submit_wait`, `reclaim_idle` is `local_wake`. Fanann `submit_wait(None)` go dtí go gcríochnóidh gno, arbháil nó comhartha; teorantaíonn `Some(d)` fad na fanachta; tar éis scála a chur, slánaítear fanacht neamh-nol suas chuig an scála, leanann fanacht nialasach nó gan scála leis an bhfad bunaidh, agus giorraíonn imeart teiméir níos faide ná `i32::MAX` soicind.
- Tá `cfg` eile ag `MacDriver`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` is `register_aux_drain`. Nuair a bhíonn `net` oscailte, soláthraítear `ready_live_cnt`, `ready_seg_cnt`; nuair a bhíonn `fs` oscailte, soláthraítear `fs_pool_started` is `fs_pool`.
- Filleann `AuxDrain::drain` líon na n-iontrálacha a próiseáladh sa bhabhta seo. Déanann `submit_wait` draenáil ar fhoinsí cláraithe uair amháin roimh chodladh agus uair eile tar éis filleadh, mar sin ní gá fanacht le hamadóir le haghaidh iontrálacha a bhrúnn an snáithe lárnach isteach; sroicheann iontrálacha a bhrúnn snáitheanna eile isteach in éineacht leis an múscailt.
- Cuireann `MacWake` `RemoteWake` i bhfeidhm; is féidir `wake` a ghlaoch ar aon snáithe. Tar éis an láimhseáil a dhúnadh, ní dhéanann an glao aon rud; nuair a bhíonn an lúb sprice ag rith, ní shocraítear ach an bhratach chomhroinnte, agus ní spreagtar `EVFILT_USER` ach amháin nuair a bhíonn an sprioc díomhaoin.

### Iniúchadh toipeolaíochta agus clog

- Cuireann `MacTopo` `Topology` i bhfeidhm; léann sé `hw.nperflevels` chomh maith le `hw.perflevel{level}.logicalcpu` agus `hw.perflevel{level}.physicalcpu`, agus cuireann sé leibhéal náid síos mar eithrí feidhmíochta agus an chuid eile mar eithrí éifeachtúlachta. Nuair nach bhfuil an crann sin ann, téitear ar ais chuig `hw.logicalcpu`, `hw.ncpu` agus `hw.physicalcpu`.
- Socraíonn `pin_current` `QOS_CLASS_USER_INTERACTIVE` nó `QOS_CLASS_UTILITY` de réir chineáil an eithre, agus scríobhann sé lipéad cleamhnais taisce trí `thread_affinity_policy`; léann `pin_verify` an beartas cleamhnais ar ais, agus nuair nach dtacaíonn an eithne leis an bhfiosrú, úsáidtear leid cáilíochta seirbhíse an tsnáithe reatha.
- Luíonn `probe_page_byte` `hw.pagesize` ar dtús, téann sé ar ais chuig `hio_buf::page_byte()` ar theip, ansin chuig 4 KiB; léann `probe_low_power` `HIO_LOW_POWER` amháin, má tá sé ar iarraidh nó `0` is é `false`, ní bhuanóidh sé póiliú gnáthmhaireachta ar theip déimhrithe.
- Cuimíonn `profile_env` an leabhar comhpháirteach, fuinneamh íseal is réamhshocruithe le chéile mar `ProfileEnv`; ní dhíltear NUMA ná cgroup ar macOS, fanann an dá rud dúntha.
- Is féidir `background_worker_init` a chur ar aghaidh go díreach chuig `hio_exec::BlockingCfg::with_worker_init`; nuair a chruthaítear `MacDriver` socraíonn an prionsabal céanna an tsneachta reatha mar chlas idirghearrtha. Úsáidean siad araon `pthread_set_qos_class_np` chun an tsneachta reatha a shocrú, ar theip fanann an clas oidhreachta amháin.
- Cuireann `MacClock` `Clock` i bhfeidhm; léann `now_ns` agus `mono_now_ns` araon `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Soláthraíonn commpage an clog seo, ní théann an sampláil isteach i nglao córais, agus fanann sé monataónach feadh shaolré an phróisis.
- Ní bhíonn an modúl `platform` ann ach i dtógálacha macOS, agus bíonn `IS_NATIVE` fíor i gcónaí.

### Rúin oibríochta eangail an chineál

- Is é `hw.pagesize` an t-eas tá i bhfeidhm ar mhéid an leabhair, glactar `io_align` le `max(4 KiB, page_byte)`; mar sin cuireann leabhar 16 KiB Apple Silicon srian ar bhuafóin I/O díreacha is ar raonta réamhshuite.
- Coinníonn an ciorcal imeachta an fanacht bheasach an glaoighora de ghnáth; nuair a chuirtear scála neamh-nolach isteach le `new_with_tick`, slánaítear teimer teoranta suas chuig an scála sin, níl scanadh neamh-blocach uair amháin ach teimer nialasach.
- Deimhnítear chluachanna P/E ó `hw.perflevel*`, má tá siad ar iarraidh téann gach rud ar ais mar chluachanna féachraíochta; glacann an ciorcal imeachta an chlas idirghearrtha, is féidir le sneachtaí blocacha an chlas uirlis a chur, is féidir leis an suíomh teip go sábháilte in rith an rathaithe, coinníonn sneachtaí ceangailte láimhse a gclasaigh féin.
- Glacann an túsáitheoir leis `HIO_LOW_POWER` chun fuinneamh íseal a ráiteas (níl é folamh agus níl sé `0` is é oscailte); nuair a chuirtear, cuireann an treorú `Interrupt` i bhfeidhm agus dúnann sé NAPI, ní dhéanann an cúl-ghné macOS a staid ceallraí a thomhas féin.

### Soicéid ghinearálta agus maoláin

Ní mór an ghné `net` a chumasú.

- Iamhann `UnboundSock` tuairisceoir nach mbaineann le haon lúb fós; cuireann sé `AsRawFd` agus `AsFd` i bhfeidhm; is féidir `domain` agus `sock_type` a úsáid chun an teaghlach prótacal agus an cineál a fheiceáil, agus aistrítear idir eithrí é de réir luacha.
- Is soicéad é `MacSock` atá uchtáilte ag lúb cheana féin, agus soláthraíonn sé `raw_fd`, `domain`, `sock_type` agus `AsRawFd`. Ní féidir an cineál seo a thrasnú idir snáitheanna, agus tugtar an sliotán réidheachta ar ais nuair a scriostar é.
- Is iad `MacBufPool` is `MacManagedBuf` ailiasanna cineál do `hio_buf::ManagedBufPool` is `ManagedBuf` faoi seach, a roinneann an cur i bhfeidhm céanna le cúl-ghné eile. Soláthraíonn an pull `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` is `mapped_byte_cnt`; soláthraíonn an buafóin `len`, `cap`, `is_empty`, `class`, `as_slice`, agus cuireann sé `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` is `SetLen` i bhfeidhm.
- Tá `NetDriver` curtha i bhfeidhm ag `MacDriver`, ag soláthar `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, agus `sock_drop` réamhshocraithe. Cuirtear gach deascriúchán nua i gcomhbhrúnas, `FD_CLOEXEC`, agus `SO_NOSIGPIPE`, agus déantar athúsáid seolta, `TCP_NODELAY`, buafanna cur/taisce, agus `IPV6_V6ONLY` de réir `SockCfg`.
- Scríobhtar ionchódú an tseoladh isteach i `sin_len` nó `sin6_len`; agus é á dhíchódú, seiceáiltear ar dtús go bhfuil an fad sách fada chun an teaghlach seoladh agus an t-athraitheach comhfhreagrach a chlúdach, ansin léitear na réimsí.

### Iompar TCP agus seoladh comhad

- Tar éis an ghné `tcp` a chumasú, cuireann `MacDriver` `TcpDriver` i bhfeidhm: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` agus `tcp_shutdown`.
- Glaonn `tcp_connect_with` ar `connectx` ar dtús agus seolann sé an chéad phacáid in éineacht le SYN; nuair a dhiúltaíonn an eithne don ghlao sin, téann sé ar ais chuig `connect` rialta móide seoladh. Tar éis nasc aisioncronach a chríochnú, idirdhealaítear rath agus diúltú le `SO_ERROR`.
- Úsáideann veicteoir-ghlacadh agus veicteoirsheoladh `readv` agus `writev`; coinnítear suas le 16 `iovec` ar an chruach, agus aistrítear iad siúd thar a bhfuil chuig an gcarn faoi theorainn `IOV_MAX`. Níl aon chosán nialas-chóipeála ag `tcp_send_zc` ar Darwin, agus tá sé mar an gcéanna le `tcp_send`.
- Léann `tcp_recv_managed` an leid beart atá ag gabháil leis an imeacht réidheachta, agus má bhíonn gá leis déanann sé athsheiceáil le `FIONREAD` agus le haon `MSG_PEEK` amháin, ansin faigheann sé ar iasacht an bloc linne is lú de réir an leide; má thiteann an leid ar gcúl, tugtar an bloc linne ar ais agus téitear a chodladh arís.
- Nuair a bhíonn `fs` is `tcp` oscailte ag an am céanna, úsáideann `MacDriver::send_file_fd` is `SendFileDriver::send_file_raw` `sendfile` chun raonta comhaid a iompar. Scríobhann an núicléas líon na mbeart atá chomhaoinithe fiú ar `EAGAIN` nó ar bhriseadh comhartha, agus aistíonn an ciorcal an t-oibléis de réir sin; filltear iarratas nialasach go díreach sula glaoitear, agus cuireann socket neamh-sruthach `InvalidInput` ar aghaidh.

### Baiscphróiseáil UDP agus ECN

Ní mór an ghné `udp` a chumasú.

- Cuireann `MacDriver` `UdpDriver` i bhfeidhm, lena n-áirítear cumraíocht shioncronach (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), glacadh/seoladh aonphacáid agus baiscphacáid aisioncronach (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), agus cosáin thapa neamhbhacacha (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Is é 64 pacáiste an teorainn in aghaidh na baice. Réitítear `recvmsg_x` is `sendmsg_x` trí `dlsym(RTLD_DEFAULT, ...)` ar an gcéad úsáid agus glasann siad iad féin de réir an phróisis; nuair a bhíonn an chomhartha ar iarraidh nó a dtugann `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` ar ais, filltear ar `recvmsg` is `sendmsg` in aghaidh an phacáiste. Is féidir `HIO_MAC_UDP_NO_MSG_X` a chur i bhfeidhm ar an tógáil dhífhabhtaithe chun an bealach cúltaca a dhéanamh dlíthigh, léitear an athrú uair amháin de réir an phróisis.
- Scaoileann `udp_send_connected` is `try_send_connected` an seoladóir cinn ar socket ceangailte, chun seachaint XNU a chur as `EISCONN` ar cheann cinn soiléir.
- Dearbhaítear `MsghdrX` de réir `struct msghdr_x` XNU, agus ceanglaíonn dearbhuithe ag am tiomsaithe fritháireamh gach réimse den `msghdr` phoiblí, chomh maith le méid agus ailíniú an fhionraíonaigh iomláin, leis an struchtúr sin.
- Léann an taobh glactha aicme tráchta gach pacáid trí `IP_RECVTOS` nó `IPV6_RECVTCLASS`, agus tógtar an dá ghiotán is ísle mar chódphointe ECN; scríobhann `set_tos_ecn` `IP_TOS` agus `IPV6_TCLASS` faoi seach.
- I mbaiscsheoladh ar shocéad nasctha, léitear an taobh eile ar dtús le `getpeername` agus déantar é a chur i gcomparáid pacáid ar phacáid; má bhíonn neamhréir ann, tuairiscítear `EISCONN`, chun nach dtugann `sendmsg_x` neamhaird chiúin ar an seoladh cinn scríbe ar an gcosán tapa nasctha.
- Glacann `set_gro` le hiarratas ach ní dhéanann sé aon chomhtháthú, filleann `gso_max_seg` 1; tugann `udp_send_gso` gach deighleog don ghlao bhaisc mar dhatafram neamhspleách.

### Soicéid fhearann Unix

Ní mór an ghné `uds` a chumasú.

- Cuireann `MacDriver` `UdsDriver` i bhfeidhm agus soláthraíonn sé `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` agus `uds_shutdown`.
- Ní mór an cosán a bheith ina chosán comhaid neamhfholamh: diúltaítear d'ainm teibí a bhfuil NUL sa chéad bheart; déantar earráid freisin má tá NUL inmheánach ann nó mura n-oireann an cosán móide an NUL deiridh isteach i bhfad `sun_path`; agus é á ionchódú scríobhtar `sun_len`, agus clúdaíonn an fad an teaghlach seoladh, an cosán agus an NUL deiridh.
- Nuair a thagann `EADDRINUSE` ar `uds_bind`, déantar iniúchadh ar an gcosán ar dtús le hiniúchóir datafram: ní scriostar agus ní atriailtear ach iontrálacha atá imithe i léig ar comhad soicéid iad fós agus a fhilleann `ECONNREFUSED`; fanann éisteoirí gníomhacha, gnáthchomhaid, eolairí agus nascshiombailí mar atá siad.

### Scaoileadh moillithe láimhseáin an watch

- Má dhéantar na láimhseáin clóin-watch is toir-watch a dhíchur agus go bhfuil staid an chiorcail iompartha, caitheann sé an suíochán is an eascribir isteach i gcuaire moillithe sneachtaíona, agus déanann an gciorcal eile de `submit_wait` iad a dhúnadh; fanann an t-eascribir oscailte go dtí `EV_DELETE` a bheith déanta, chun seachaint an watch nua a úsáideann an comhartha eascribir céanna a scriosadh a chosaint.
- Nuair atá an cuaire scaoilte socket folamh, scaoiltear an díghrádú tagartha lag is an comparáid úinéara, ní íocann ciorcal folamh a chuid chostas a thuilleadh.

### Oibríochtaí comhaid agus comhlann diosca

Ní mór an ghné `fs` a chumasú.

- Soláthraíonn `MacFile` `raw_fd`, `AsRawFd` agus `Debug`. Sábháiltear an tuairisceoir mar `Rc<OwnedFd>`; coinníonn oibríochtaí atá ar siúl a gclón féin, agus má chealaítear future agus má chaitear an láimhseáil uaidh, dúnann an sealbhóir deireanach fós é.
- Cuireann `hio_fsblock::FsPool` i bhfeidhm le `MacDriver::fs_pool` ar dhíothú. Tugann `submit` `FsFuture` ar ais, tugann `submit_batch` `Vec<FsFuture<R>>` i gclár na n-ionsúlaithe ar ais, is iad `(FsOutcome, R)` a n-aschur; úsáidtear `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` is `worker_qos` mar áireamhairí.
- Soláthraíonn `FsOp` `nop` agus `callback`, chomh maith leis na cruthaitheoirí neamhshábháilte `read_at` agus `write_at` a éilíonn ar an nglaoiteoir a chinntiú go bhfanann an tuairisceoir agus an maolán beo. Nuair a chaitear future uaidh roimh ré, déantar aicearú air de réir bhrataigh chealaithe an tsliotáin; feistítear an t-ualach tréigthe in aice an tsliotáin, agus scaoileann an snáithe lárnach é nuair a dhraenáiltear imeachtaí críochnaithe.
- Idir an snáithe lárnach agus na snáitheanna oibre tá dhá fháinne 256 sliotán d'aon-táirgeoir/aon-tomhaltóir; tá gach ceann den dá innéacs ar a líne taisce 128 beart. Sula dtéann snáithe oibre a chodladh agus sula mbuaileann an snáithe lárnach an clog, déantar fál `SeqCst`, chun nach gcaillfear múscailt de bharr atheagrú stórála agus lódála ar ARM64. Gabhann snáithe oibre panic in oibríocht agus foilsíonn sé críochnú earráide, chun nach gcaillfear sliotán fáinne go buan.
- Cuireann `MacDriver` `FsDriver` i bhfeidhm: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, an `file_drop` bunúiseach, chomh maith le `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Níl `O_DIRECT` ag Darwin, tá `Cap::direct_io` fíor, déanann an oscailt `F_NOCACHE` chun an gléaslán chomhroinnte ar an eascribir a dhúnadh, diúltóidh an comhairle sin an oscailt a theip; ní dhéanann `no_cache` ach a cheile a dhéanamh chun an gléaslán a dhúnadh. Tugtar léamh is scríobh ginearálta chuig an tsneachta oibreach le `pread` is `pwrite` faoi seach, fad in aghaidh an ghlaoigh níos lú ná `i32::MAX`; úsáideann láimhseáin le `O_APPEND` `write` in ionad, mar scríobhann XNU an teideal ceangail ar `pwrite`.
- Téann `SyncMode::Data` agus `SyncMode::Barrier` de `file_sync` trí `F_BARRIERFSYNC`, agus téann `SyncMode::Full` trí `F_FULLFSYNC`; nuair nach dtacaíonn an t-imleabhar leis an ordú comhfhreagrach, téitear ar ais chuig `fsync`. Osclaíonn `fs_sync_dir` eolaire le `O_DIRECTORY` agus ansin déanann sé `F_FULLFSYNC`.
- Slánaíonn `file_alloc` `[off, off + len)` amach de réir `io_align` ar dtús, ansin cuirtear `F_PREALLOCATE` is `F_PEOFPOSMODE` chun réamhshuite suas go dtí deireadh an sprioc, ag iarraidh leanúnachta ar dtús, ar theip scaoiltear an leanúnacht agus triailtear arís; nuair a ghearrann an tslánú thar `i64::MAX`, coinnítear an raon bunaidh chun an tseiceáil raon a réiteach, agus tugann iarratas atá thar an raon cheana féin ionchur neamhchreidiúnach ar ais, gan cearc.
- Ní thagann eascribithe a oscailtear le `F_NOCACHE` tríd an gléaslán chomhroinnte, ba chóir go mbeadh buafóin léamh/scríobh is raonta comhaid ar sheárais `io_align`; ráthaíonn `hio_buf::AlignedBuf` an taobh buafoin, agus úsáideann `file_advise` `F_RDAHEAD` chun réamh-léamh seicheimh a chur chun cinn, filltear `Advise::DontNeed` go díreach.

### Tras-thógáil nach macOS

Ar theic neamh-macOS, ní dhéantar na gnóllaigh, na móidí reipte is comhaid a bhunaithe, agus ní bhíonn módúil `platform` ann, ní fhágann an crate ach módúil fréin folamh. Mar sin is féidir leis an spás oibre uachtarach cruinneas tras-phláta a dhéanamh is a sheiceáil ar Linux, Windows srl.
