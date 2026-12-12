# hio_mac

Cùl-ghlè macOS airson cùis-fhreagairt hio, air a thogail gu dìreach air eileamaid `kevent64` aig `kqueue`, a' toirt seachad don lùb chur an gnìomh aon-chrid: stiùiridh togal is ìre seirbheis, èisteadh eadar-trèad, còs deuchainn socaid, TCP, UDP, socaidean raon Unix, is linn-fhidhle a thèid a thògail air fàire.

Chan eil `eventfd` aig macOS, agus chan eil comas aige cur socaidean an sàs gu neo-sheasmhach. Tha `hio_mac` a' cumail na lùbe le aon dhòrchaidean `kqueue`, le cur an sàs, cruinneachadh is èisteadh uile air aon shlighe; chan urrainn do `kqueue` faidhlichean chunbhalach a dhruimhead, mar sin tha iad air an cur ris an linn-fhidhle a thèid a thògail air fàire.

## Feartan cridhe

- Cearcall-tachartais aon dhùsrach: tha cur a-steach, còrdadh is soirsneachadh a' roinneadh aon `kqueue`; tha atharrachaidhean air an toirt don eileagair ann an guthan de 128 le `EV_ERROR` air fhaidhlicheadh air ais, is oir mhatach tachartasan cuideachd 128.
- Deuchainn air a bhrosnachadh le oir: aig a' chiad ghabhail, cumid sinn `EVFILT_READ` is `EVFILT_WRITE` (`EV_CLEAR`) ann am mullach, a' cur a-steach gu còmhla le `submit_wait` an ath-thuras; ann an ìre cunbhalach, chan eil atharrachaidhean air an cur a-steach tuilleadh; tha am faile a' roinn einnsean `hio_reactor::Sock`, a' ceangal gu dìreach ri còs aon-chrid `Rc<SockReady>`, slighe teth gun luaidhe. An dèidh soirbheachas cùra, sgrìobhadh gu dìreach `set_registered(true)` a rèir na ro-iomhain a chaidh a chleachdadh, gun `udata` a leugh no clàr a lorg; tha cosgais chomharraichean aig pàir snàith neo-eisimeil bho fhaid atharrachaidh; thèid an ro-iomhain a chaidh a chleachdadh a bhrosnachadh le cuarsaichean `change_head`, gun an siubhal a ghluasad. Nuair a thathar a' gearradh na ro-iomhainn ann am meadhan pàir, bidh am pàir sin a' fuireach neo-dhèanta is cha tèid ach an àireamh a chaidh a chleachdadh a thoirt air falbh; nuair a leigear socaid a-mach, chaidh aon chomharra gràim a chur air a atharrachaidhean is an t-uidhir neo-dhèanta a chur air falbh, thèid an siubhal a choitcheannachadh aon uair aig an ath-chur, gun na slat-mhaoinean eile a re-thaobhadh airson gach socaid.
- Sgaoileadh dàil roinneil: nuair a dh'fhaodas lùb a chur air falbh agus a dòrchaidean air an toirt san iasad, bheir na h-uidhir sgaoilte ann an sreath a rèir an lùb; gach turas, thèid buinneasan na lùibe sin a thoirt a-mach a-mhàin, chan eil na h-uidhir sgaoilte ann an lùban eile a' toirt pàirt san sgan, is thèid buinneasan nan lùban a chaidh air falbh a sgaoileadh gu cothromach leis an trèad sa bhad mus tèid an eileamaid a chrìochnachadh.
- Co-fhreagras duilleag bhun is co-thaobhadh: bheir còs bunch `getattrlistbulk` a dh'fhìor-chuideam a rèir `hio_buf::page_byte()` gu h-àrd, is thillear fiosrachadh tom gu duilleag bhun nuair nach eil `statfs` a' aithris meud bloic; bidh earrann `F_PREALLOCATE` a' dol gu h-àrd a rèir `hio_buf::io_align()` (duilleag bhin nach eil nas lugha na 4 KiB), gun 4 KiB a chleachdadh mar mheud duilleag Apple Silicon tuilleadh.
- Soirsneachadh eadar-sreangan: tha `MacWake` a' gleidheadh comharra cinnt roinneach is `EVFILT_USER` clàraichte; nuair a tha an cuibhle-sruth a' ruith, atharraichidh e am comharra a-mhàir, is chan tig e a-steach don eileagair le `NOTE_TRIGGER` ach nuair a bhios an cuibhle a' còrdadh no a' dol a còrdadh.
- Cuinge ìre seirbheis: bheir `MacTopo` cridhean coileanaidh is cridhean èifeachdais bho `hw.perflevel*`, nuair a chuirear air, thèid clàr ìre seirbheis `pthread` a shuidheachadh, le comharraichean co-fhreagarrach còs Mach air a chur ris; thèid `QOS_CLASS_USER_INTERACTIVE` a ghabhail don lùb chudromach, faodaidh trèadan-obrach a-staighe `QOS_CLASS_UTILITY` a ghabhail tro `background_worker_init`, nuair a dh'fhaodas an eileamaid a dhiùltadh, cha tèid ach am bann air a dhithis a chumail; thèid bann trèad-obrach na linn-chùl a lorg le `hio_fsblock` fhèin.
- Linn-chùl roghnaich: bheir `hio_fsblock::FsPool` a-steach aig a' chiad obrachadh faidhle, bidh trèadan-obrach a' còmhnaich air cridhean coileanaidh le `QOS_CLASS_USER_INITIATED`, a' seachnadh cosgais dàil èisteadh eadar-clàr air leuman co-ghnèitheach; bidh am pàirt chudromach is trèadan-obrach a' conaltradh tro dhà chearcall aon-ghinear aon-chleachdaiche air an co-thaobhadh ri 128 bhiot, le slochaidhean an cearcall cuingichte ri aon sreath chòis (`FsOp` ≤ 48 bhiot, `SubJob` is `DoneJob` ≤ 64 bhiot), is thèid `OpenPath` is `IovSet` sàmhchaidh a chur air ais don chòs airson a-rithist cleachd.
- Milleadh sioncronach: dh'fhalbh `Drop` air `MacFile` agus `MacSock` gu dìreach tro `file_drop` / `sock_drop` àbhaisteach anns an trèid-cuir, a' fuasgladh nan dearbhadair is nan clàraichean deiseachd, gun tasg-obrach, agus gun a bhith an urra ri lùib a' ruith.
- Gearran feartan onar: `net`, `tcp`, `udp`, `uds`, `fs` gach fear air a ghlas, air an toirt a-steach a rèir feum.

## Glacadh feartan

| Ainm an fheàrraidh | Fosgailte còmhla | Comasan ùra |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Feartan tùsail falamh | Gun | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Gun | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, clàr deuchainn co-roinn `hio_reactor`                    |
| `tcp` | `net` | Cur-seasachadh `TcpDriver`、ceangal le `connectx`、lèirsguth veactrach、glacadh pacaid a riaghladh a rèir `kevent64_s::data` |
| `udp` | `net` | Cur-seasachadh `UdpDriver`、iomairt-bhàta 64-phacaid、iomairt ECN、dearbhadh àite-ais a' socaid cheangailte |
| `uds` | `net` | `UdsDriver`、`UdsHandlePassDriver` (glacadh atomach iom-lùb le `SCM_RIGHTS`) |
| `fs`       | Gun | `MacFile`, `FsOp`/`FsPool` bho `hio_fsblock`, faidhlichean neo-sheasmhach gu lèir le `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Chan eil | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pioban) is `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Chan eil | `ShmDriver` is `MacShm` (`shm_open` + `mmap`) |
| `proc` | Chan eil | `ProcSpawnDriver` (leantainn liosta gheal le `posix_spawnp`、`Suspend`/`Resume`/`Kill`) |
| `tty` | Chan eil | `TtyDriver` is `MacRawGuard` |
| `signal` | Chan eil | `SignalDriver` is `MacSignal` (`EVFILT_SIGNAL`) |

Nuair a thèid `fs` is `tcp` a ghleidheadh còmhla, tha `MacDriver` a' cur `SendFileDriver` ris gu breagach, a' gluasad earrann faidhle a-steach do shòcaid le `sendfile` Darwin.

## Cruth-fhadail

- `src/lib.rs`: eagraicheachd moduilean, glacadh feartan is toirt-a-mach foillseach air fhrèam crate.
- `src/tune.rs`: dearbhadairean puraidh neo-eisimeil bhon phlataforam: maipidh bannan ìre seirbheis, cruas ùine-fàg feitheamh a rèir sgèile, cruas earrannan `io_align` is tilleadh deuchainne; faodar deuchainnean aonair a dhèanamh air òstair nach eil Darwin.
- `src/topo.rs`: `MacTopo` - parsachadh togal is cuinge ìre seirbheis, lorg duilleag bhin is ìre bataraidh ìosal, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: comharra cinnt roinneach is gnìomh `EVFILT_USER` soirsneachaidh `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` is lùb chudromach `kevent64`, staid deuchainn co-roinn `ReactorInner`; bidh liosta mullach a' cleachdadh cuarsaichean `change_head` is comharraichean gràim gus an gluasad socaid-le-socaid a sguabadh, is thèid clàran-àrd deuchainn a cho-roinn le `hio_posix::aux`.
- `src/watch.rs`: càball `WatchDriver` airson làimh-fhiosraich cùl-fhiosraich, às-mhacaire pròiseas, is làimh-fhiosraich dòrchaidean gath; bidh clàr-sloc `hio_slab::GenSlab` air a cho-roinn, is glèidh cead-làimh-fhiosraich comharra `watch` anns na bitich àrda.
- `src/net.rs`: càball `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, is tionndadh `NetDriver` / `NetStdDriver` gu einnsean co-roinn.
- `src/tcp.rs`: tionndadh `TcpDriver`, ceangal le `connectx`, cuir an-còmhla `sendfile` is `writev` de `StreamVecHost`.
- `src/udp.rs`: tionndadh `UdpDriver` is pròiseas-bunch `recvmsg_x`/`sendmsg_x` de `UdpBatchHost` le tilleadh pacaid-le-pacad.
- `src/uds.rs`: tionndadh `UdsDriver`; bidh seòladh raon Unix, ceangal, is tilleadh slighean àrsa air an toirt le einnsean co-roinn is `hio_posix::uds`.
- `src/fs.rs`: faile neo-ghlas `MacFile`, ceangal `FsBlockHost`, tionndadh `FsDriver` is `SendFileDriver`; bheir `file_alloc` earrann gu co-thaobhadh a rèir `io_align` mus tèid a chur don linn-chùl, bidh linn-chùl is obrachaidhean faidhle coitcheann bho `hio_fsblock`, is cuideachadh faidhle POSIX bho `hio_posix`.
- `src/fs_bulk.rs`: sgan bunch `getattrlistbulk` is leughadh fiosrachaidh tom le `FsBulkDirDriver`; bheir còs bunch a dh'fhìor-chuideam a rèir duilleag bhin gu h-àrd.
- `src/mount.rs`: snàth clàr-chuinge `EVFILT_FS` + `getfsstat` is cuairt dhiofar (a' cleachdadh `hio_trait::diff_mount_li`, chan eil atharrachadh an t-àirde is an cumhachd iomlan air an àireamhachd mar chuinge ùr); bidh slochaidhean failidh a' cleachdadh `hio_slab::GenSlab`, agus ma dh'fheumas meud bloic tom, thillear gu `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: taisbeanadh soirsneachaidh eadar-sreangan, falamhachadh cuideachaidh, cur-a-steach sàmhach is aiseag saor-fhaireachd.

## Cleachdadh is eadar-aghaidhean

Seo eisimpleir gu lèir a ghabhas a ruith a bhaibhsireas `examples/wake_cancel.rs`:

```rust
//! Èisteadh eadar-trèad, àrd-sgaoileadh, is cur a-steach mullach air aon lùb chudromach macOS.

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

  /// Ùine a tha a ceadachd don làrach a ruith.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Eadar-ama eadar dà èisteadh bho dhà làrach.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Ùine-feasgaidh ghoirid airson a' chiad dheireadh a chur.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Àireamh nan earrainnean a bheir an ginear a-steach gach turas.
  const ITEM_CNT: usize = 3;

  /// Tùsan cuideachaidh a bhios a' lùb a' sgaoileadh mus is às dèidh gach feitheamh.
  struct DrainHook {
    /// Àireamh nan earrainnean a chaidh a chur a-steach leis a' ghinear ach nach deach a sgaoileadh leis a' lùb fhathast.
    pending: Arc<AtomicUsize>,
    /// Àireamh nan earrainnean a bhios an croc seo a' sgaoileadh tron shluidheachd na lùibe.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Ruith an taisbeanadh.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Chan urrainn do macOS id trèad a ghearradh, nuair a chuirear air, faigh clàr ìre seirbheis an chrith a chaidh a thaghadh,
    // is cuir comharraichean co-fhreagarrach còs Mach ri a thaobh.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Chan eil ach thamallag lag aig a' lùb, bidh an tùs a' stiùradh a bheatha fhèin.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Chan eil trèadan gnìomhaiche ùraidh a' cumail na lùbe, mar sin cha bhris ach an àireamh èistidh a thogail,
    // is cuir obair a-steach don àrd-sgaoileadh cuideachaidh.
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
    // Èisteadh a thig a ruigh ro dhùblachadh na lùbe chun an t-sàmhchair, dh'fhaodadh an ath-thuras a bhith gun bheachd eileamaid
    // scan neo-bloic, mar sin bidh an làrach a' èisteadh gu bràth gus an tèid fìor chudromachd èistidh a chruinneachadh.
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

    // Chan eil tógail bunas a' cumail atharrachadh sam bith eileamaid ann am mullach, mar sin cha bhi sgal a' cur a-steach dad.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Feitheamh cumhachdach, eadhon ma cha deach crìochnachadh, tillear an dèidh don chamas-ùine ruigh.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Bidh tilleadh sàmhchaidh a' sgaoileadh còsan a dh'fhaodadh leum a chur air falbh.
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

### Drìbhear bunaiteach is soirsneachadh eadar-sreangan

- Càball `Platform` le `MacPlatform`, bheir `probe_topo` `MacTopo` a-mach, cruthaichidh `new_driver` `Rc<MacDriver>` ceangailte ris an trèad sa bhad is `MacWake` a dh'fhaodar a ghluasad eadar trèadan, is bidh e a' feachd gus an trèad sa bhad a chur gu `QOS_CLASS_USER_INTERACTIVE`. Faodar `MacDriver::new` a chleachdadh gu co-ionann; gabhaidh `new_with_tick` sgèil feitheamh gu dìreach.
- Càball `IoDriver` le `MacDriver`, a' toirt seachad `flush_submit`, `submit_wait`, `reclaim_idle` is `local_wake`. Gabhaidh `submit_wait(None)` gu crìochnachadh, èisteadh no comharra, cumhdaichidh `Some(d)` ùine an feitheimh; an dèidh sgèil a chur, thèid feitheamh neo-nul a dh'fhìor-chuideam gu an sgèil sin, gun sgèil no feitheamh nul glèidh an t-ùine thùsail, agus bidh àm-fàg thar `i32::MAX` diogan air a ghearradh.
- Tha `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` is `register_aux_drain` aig `MacDriver` cuideachd. An dèidh `net` a chur an sàs, thèid `ready_live_cnt` is `ready_seg_cnt` a thoirt; an dèidh `fs`, thèid `fs_pool_started` is `fs_pool` a thoirt.
- Tha `AuxDrain::drain` a' tilleadh àireamh nan eileamaidean air an dealaiche sa chuairt seo. Tha `submit_wait` a' falamhachadh foinsichean clàraichte aon uair ro chòrdadh is aon uair an dèidh tilleadh, mar sin chan fheum eileamaidean a chuir a-steach an t-sreang cridhe feitheamh air clòc-tomhair; bidh eileamaidean a chuir sreangan eile a-steach a' tighinn a-mach leis an soirsneachadh.
- Tha `MacWake` a' gnìomhachadh `RemoteWake`, faodar `wake` a ghairm air sreang sam bith. An dèidh làmh-dhealbh a dhùnadh, bidh gairm a' dòrtadh gu neo-ghnìomh; nuair a tha an cuibhle-sruth a' ruith, seudaidh e am comharra roinneach a-mhàir, is nuair a bhios e saor, brosnaichidh e `EVFILT_USER`.

### Lorg structair is cloc

- Tha `MacTopo` a' gnìomhachadh `Topology`, a' leughadh `hw.nperflevels` is `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, a' comharrachadh ìre nollag mar chearcall cumhachd is a' chuid eile mar chearcall èifeachdach; nuair a dhìollaidh an crann sin, tilleadh gu `hw.logicalcpu`, `hw.ncpu` is `hw.physicalcpu`.
- Tha `pin_current` a' cur `QOS_CLASS_USER_INTERACTIVE` no `QOS_CLASS_UTILITY` a rèir seòrsa cearcall, is a' sgrìobhadh comharra airgileachd chàch le `thread_affinity_policy`; tha `pin_verify` a' leughadh air ais poileasaidh airgileachd, a' cleachdadh moladh càil-seirbheis an t-sreang isg nuair nach eil an eileagair a' leigeil le faighneachd.
- Bheir `probe_page_byte` brath gu h-èigheach air `hw.pagesize`, ma theip, thillear gu `hio_buf::page_byte()`, an uair sin gu 4 KiB; bheir `probe_low_power` leughadh `HIO_LOW_POWER` a-mhàin, ma tha e air a bhith air a ghairbheadh no `0` is e `false` e, gun mhath-luaidhe a bhith a' fosgladh slighe beusach air sgàth theip deuchainne.
- Bheir `profile_env` duilleag bhin, ìre bataraidh ìosal is roghainnean ro-rèidh gu `ProfileEnv`; chan eil NUMA no cgroup aig macOS, tha an dà rud sin air an dùnadh.
- Faodar `background_worker_init` a chur gu dìreach gu `hio_exec::BlockingCfg::with_worker_init`; nuair a chruthaichear `MacDriver`, bidh an aon bhun-eileamaid a' suidheachadh an trèid sa bhad ann an clàr eadar-obrachail. Bidh an dà rud a' cleachdadh `pthread_set_qos_class_np` gus an trèad sa bhad a shuidheachadh, ma theip, cha tèid ach an bann dhithis a chumail.
- Tha `MacClock` a' gnìomhachadh `Clock`, tha `now_ns` is `mono_now_ns` uile a' leughadh `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Tha a' chloc air a thoileachadh le commpage, chan eil samplachadh a' dol a-steach do ghairm-siostaim, agus tha i a' cumail monotoonach tro bheatha a' phròiseis.
- Tha an t-modul `platform` ann a-mhàir ann an togala macOS, is tha `IS_NATIVE` an-còrdte fìor.

### Sreathan gnàthachaidh cruaidh

- Tha meud duilleag stèidhichte air `hw.pagesize`, bheir `io_align` `max(4 KiB, page_byte)`; mar sin, bidh duilleag 16 KiB Apple Silicon a' cuingeachadh còsan I/O dìreach is earrannan ro-sgeulachd an aon àite.
- Gheibh lùb chudromach feitheamh mionaideach an neach-gairm gu ìre; nuair a chuirear sgèil neo-nul a-steach le `new_with_tick`, thèid àm-fàg cumhachdach a dh'fhìor-chuideam gu an sgèil sin, is bidh àm-fàg nul a' dèanamh scan neo-bloic aon uair fhathast.
- Bheir `hw.perflevel*` cridhean P/E a-mach, ma tha iad air a bhith air a ghairbheadh, thillear gu cridhean coileanaidh gu lèir; thèid clàr eadar-obrachail a ghabhail don lùb chudromach, faodaidh trèadan a-staighe clàr uasgaidh a chur, faodaidh suidheachadh a theip saoghal rè ruith, is glèidh trèadan le cridhe ceangailte am bann crith aca fhèin.
- Bheir an neach-tòiseachaidh a-mach ìre bataraidh ìosal tro `HIO_LOW_POWER` (nach eil e falamh is nach e `0` - a chur an sàs); an dèidh a shuidheachadh, dh'fheumas an cùis-fhreagairt `Interrupt` is NAPI a dhùn, chan eil cùl-ghlè macOS a' toirt tuairim staid bataraidh a fhèin.

### Sòcaidean is buaidhean coitcheann

Feumaidh `net` a bhith air a chur an sa.

- Tha `UnboundSock` a' còmhdach dùsrach nach eil air fhaithe ri cuibhle sam bith, a' gnìomhachadh `AsRawFd` is `AsFd`, faodar teann-ghnìomh is seòrsa a shealltainn le `domain` is `sock_type`, is a' gluasad le luach eadar cearcallan.
- Is e sòcaid air a ghlacadh le cuibhle a th' air `MacSock`, a' toirt `raw_fd`, `domain`, `sock_type` is `AsRawFd`. Chan urrainn an seòrsa seo a shealltainn eadar sreangan, is bidh e a' tilleadh bon-deiseachd aig cur-às.
- Tha `MacBufPool` is `MacManagedBuf` àireamhan-ainm `hio_buf::ManagedBufPool` is `ManagedBuf` fa leth, ag aithgionn a' chuibhneis aon-choimhearsnachd ris na cùl-ghlè eile. Bheir a' chòs `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` is `mapped_byte_cnt`; bheir a' bhùsg `len`, `cap`, `is_empty`, `class`, `as_slice`, is càball `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` is `SetLen`.
- Tha `MacDriver` a' cur an gnìomh `NetDriver`, a' toirt seachad `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` agus `sock_drop` àbhaisteach. Tha dearbhadair ùra uile air an suidheachadh gu neo-bhk, `FD_CLOEXEC` agus `SO_NOSIGPIPE`, agus a rèir `SockCfg`, cuiridh e a-steach ath-chleachdadh seòlaidhean, `TCP_NODELAY`, còraich sealladh is iarraidh, agus `IPV6_V6ONLY`.
- Sgrìobhadh codach aiteach a-steach do `sin_len` no `sin6_len`; nuair a thèid codach a bhriseadh, dearbhaich e an toiseach gu bheil an fhad gu leòr gus teann-ghnìomh is an t-seòrsa co-fhreaghach a chòmhdach, an uair sin leughaidh e na raointean.

### Siubhal TCP is cur faidhle

- An dèidh `tcp` a chur an sa, tha `MacDriver` a' gnìomhachadh `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` is `tcp_shutdown`.
- Tha `tcp_connect_with` a' cur `connectx` an toiseach is a' cur am pacaidean-toisich a-mach le SYN; nuair a dhì-lèasas an eileagair an gairm, tilleadh gu `connect` àbhaisteach is cur. An dèidh ceangal fo-sheachdail a chrìochnachadh, tha `SO_ERROR` a' sgaradh riuaidh bho dhì-lèas.
- Tha cur is faigh vectarach a' cleachdadh `readv` is `writev`; suas ri 16 `iovec` air a' staig, os cionn sin air an gluais don drutha fo chuingealachadh `IOV_MAX`. Chan eil slighe glan-ghluasad aig `tcp_send_zc` air Darwin, co-ionann ri `tcp_send`.
- Tha `tcp_recv_managed` a' leughadh moladh bayt a bheirear le tachartas-deiseachd, agus nuair a bheir feum air, a' dearbhadh le `FIONREAD` is `MSG_PEEK` aon-uair, an uair sin a' iasgachadh bloc-lòn sa mhìneachd as lugha a rèir a' mholaidh; nuair a dh'fhailligheas am moladh, tilleadh am bloc-lòn is a' dol a còrdadh a-rithist.
- Nuair a thèid `fs` is `tcp` a chur an sàs a-rèir eile, bheir `MacDriver::send_file_fd` is `SendFileDriver::send_file_raw` `sendfile` a chleachdadh gus earrann faidhle a ghluasad. Eadhon nuair a bhios `EAGAIN` no comharra a' briseadh, bheir an eileamaid an àireamh bhiota a chaidh a ghluasad a-mach, bheir a' lùb an t-eadar-theirm a bhrosnachadh a rèir sin; bheir iarrtas faidhle nul a-mach gu dìreach mus tèid gairm, agus bheir socaid neo-shruthach `InvalidInput`.

### Pròiseas-batach UDP is ECN

Feumaidh `udp` a bhith air a chur an sa.

- Tha `MacDriver` a' gnìomhachadh `UdpDriver`, a' toirt a-steach cruth-chothromachadh còrd (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), cur is faigh fo-sheachdail pacaidear is batach (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) is slighe luath neo-bhlocach (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Is e 64 pacaidean dàta an ìre as àirde aon bhunch. Bheir `recvmsg_x` is `sendmsg_x` a-mach le `dlsym(RTLD_DEFAULT, ...)` aig a' chiad chleachdadh agus glèidh iad a rèir pròiseis; ma tha an comharra air a bhith air a ghairbheadh no a' till `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, thillear pacaid-le-pacad air `recvmsg` is `sendmsg`. Faodar `HIO_MAC_UDP_NO_MSG_X` a shuidheachadh ann an togail deuchainne gus an t-slighe tilleadh a dhèanamh gu pearsanta, leughar an caochladair aon uair a rèir phròiseis.
- Bheir `udp_send_connected` is `try_send_connected` seach seòladh targaid air socaid ceangailte, a' seachnadh XNU a bhith a' diùltadh seòladh soilleir le `EISCONN`.
- Tha `MsghdrX` air a mhìneachadh a rèir `struct msghdr_x` XNU, is tha dearbhaidhean-linnte a' pinneachadh eadar-dhealachadh gach raon de `msghdr` foillseach is meud is co-thàthchadh an t-slèibh gu an structar sin.
- Tha an taobh-faighinn a' leughadh clàra sruthaidh gach pacaide le `IP_RECVTOS` no `IPV6_RECVTCLASS`, a' gabhail an dà dhà-àireamh ìosal mar phuing-chòd ECN; tha `set_tos_ecn` a' sgrìobhadh `IP_TOS` is `IPV6_TCLASS` fa leth.
- Anns a' chur-batach air sòcaid cheangailte, tha `getpeername` a' leughadh a' chùl-taobh is a' dèanamh coimeas pacaidear; nuair nach eil co-fhreagairt, tuairmse `EISCONN`, gus casg a chur air `sendmsg_x` a bhith a' cur an aite-uiridh an taobh a-muigh gu sàmhchair air an slighe luath cheangailte.
- Gabhaidh `set_gro` an iarraidh ach chan eil e a' cur an gnìomh aonachadh, tha `gso_max_seg` a' tilleadh 1; tha `udp_send_gso` a' toirt gach earrann mar dhàta-phacaid neo-eisimeileach don gairm-batach.

### Sòcaidean raointe Unix

Feumaidh `uds` a bhith air a chur an sa.

- Tha `MacDriver` a' gnìomhachadh `UdsDriver`, a' toirt `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` is `uds_shutdown`.
- Feumaidh an t-slighe a bhith na shlìghe-siostam-fhadail neo-fhalamh: bidh ainmearra sònraichte leis a' chiad bhyt NUL air a dhì-lèas, is bidh earrag NUL taobh a-staigh is an t-slighe le NUL-deireach nach bi a' freagairt ri fhad `sun_path` a' cur mearachd an aon dhòigh; aig a' chodach, sgrìobhadh `sun_len`, aig a bheil fhad a' còmhdach teann-ghnìomh, slighe is NUL-deireach.
- Nuair a bhithear a' faicinn `EADDRINUSE` le `uds_bind`, ceangail a' slighe le lorg-dàta an toiseach: bidh a-mhàir earrannan-seann nach eil ach faidhliche-sòcaid a' tilleadh `ECONNREFUSED` air an toirt air falbh is a' feuchainn a-rithist; bidh sealladair beò, faidhliche àbhaisteach, pasgan is ceangal-riochdail air an cumail sa chumantas.

### Sgaoileadh dàil failidh làimh-fhiosraich

- Nuair a bhios failidhean làimh-fhiosraich cùl-fhiosraich is làimh-fhiosraich cuinge air an sgaoileadh agus staid na lùbe air a toirt san iasad, cuiridh iad an sloch is an dòrchaidean air sreath dàil trèidh-ionadail, bidh an ath-thuras `submit_wait` a' dùnadh; bidh an dòrchaidean a' fuireach fosgailte gus an crìochnaich `EV_DELETE`, a' seachnadh ùrachadh failidh a' cleachdadh an aon shamhla dòrchaidean airson làimh-fhiosrachd ùr.
- Nuair a bhios sreath sgaoile socaid falamh, caibidh seachdamaig an t-thamallag lag is an coimeas an t-sealbhair, cha bhi turas sàmhchaidh a' pàigheadh a' phàirt sin den chosgais tuilleadh.

### Gníomhan faidhle is loidhne-làimh

Feumaidh `fs` a bhith air a chur an sa.

- Tha `MacFile` a' toirt `raw_fd`, `AsRawFd` is `Debug`. Tha an dùsrach air a chumail mar `Rc<OwnedFd>`, tha gnìomhan ann an siubhal a' gleidheadh an clòin fhèin, is an dèidh a dhubhadh a-mach an future is an làmh-dhealbh a chur air falbh, bidh an tè mu dheireadh a' cumail air a dhùnadh.
- Thèid `hio_fsblock::FsPool` a thògail air fàire le `MacDriver::fs_pool`. Bheir `submit` `FsFuture` a-mach, bheir `submit_batch` `Vec<FsFuture<R>>` air a rèiteach a rèir òrdugh an t-inntridh, le `FsOutcome, R` mar thasgaire; bheir `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` is `worker_qos` fiosrachadh deuchainne.
- Tha `FsOp` a' toirt `nop`, `callback`, is structairean cunnracc `read_at`, `write_at` a dh'fheumas an neach-gairme a dheimhinn gun robh an dùsrach is am buaidh beò. Nuair a chaidh an future a chur air falbh a dh'fhaighneachd, gabhaidh comharra dhubhadh a' bhon-fàinne air a' phròiseas; tha an t-uachdar air fhalach ri taobh a' bhon, air a shaoradh leis an t-sreang cridhe aig crìth an tachartais-dealaiche.
- Eadar an cearcall is na sreangan-obrach tha dà fhàinne aon-ghinidheadair aon-choimheadoir le 256 bon, is tha gach innleag a' gabhail sreath-càch 128-byt; ro chòrdadh an t-sreang-obrach is ro gairm a' bhuinn leis an t-sreang cridhe, cuiridh gach aca grèis `SeqCst` an sàs, gus casg a chur air ath-òrdugh sgrìobhadh is luadhadh air ARM64 a bhith a' call an soirsneachaidh. Glacadh panic gnìomh le an t-sreang-obrach is sgaoileadh crìth mhearachd, gus casg a chur air bon-fàinne a bhith air a chall gu bràth.
- Càball `FsDriver` le `MacDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` mar as trice, is `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Chan eil `O_DIRECT` aig Darwin, bidh `Cap::direct_io` fìor, nuair a fosglar, dh'fheum `F_NOCACHE` còs aon-choimhearsnachd an dòrchaidean a dhùn; bheireadh dìoltadh an comharra sin air fhosgladh a theip; bheir `no_cache` a dh'fheachd còs a dhùn. Bheir leughadh is sgrìobhadh cumanta `pread` is `pwrite` gu trèadan-obrach fa leth, le fad singilte nach eil thar `i32::MAX`; airson failidhean le `O_APPEND`, bheir `write` a-mach air sgàth 's gu bheil XNU a' cur `pwrite` air falbh le ciall cur-rank.
- Tha `SyncMode::Data` is `SyncMode::Barrier` de `file_sync` a' cleachdadh `F_BARRIERFSYNC`, tha `SyncMode::Full` a' cleachdadh `F_FULLFSYNC`; nuair nach eil an tomh a' cur taic ris an taigheadh iomchaidh, tilleadh gu `fsync`. Tha `fs_sync_dir` a' fuasgladh pasgan le `O_DIRECTORY` is a' cur `F_FULLFSYNC` an sàs.
- Bheir `file_alloc` `[off, off + len)` gu h-àrdaich a-mach a rèir `io_align` an toiseach, an uair sin bheir `F_PREALLOCATE` is `F_PEOFPOSMODE` còmhla gus deireadh an targaid a chur ris, a' feachd le leantainneachd an toiseach, ma theip bheir e air falbh leantainneachd is feuch a-rithist; ma ghèill an t-àrdaich thar `i64::MAX`, glèidh e an t-earrann tùsail gus an tèid sgrùdadh raointe a dhèanamh, is bheir iarrtas a bha air a bheil thar na crìche `InvalidInput` a-mach, gun a bhith a' cearcallachadh.
- Chan eil dòrchaidean air an fosgladh le `F_NOCACHE` a' dol tron chòs aon-choimhearsnachd, bheireadh còsan leughadh-sgrìobhadh is earrannan faidhle air crìchean `io_align`; bheir `hio_buf::AlignedBuf` dìon air an taobh còs, bidh `file_advise` a' cleachdadh `F_RDAHEAD` airson leughadh ro-labhairt siostamach, is bheir `Advise::DontNeed` a-mach gu dìreach.

### Togal eadar-dhèanta neo-macOS

Air sgàilean nach eil macOS, chan eil trèad, lìon no moduil faidhle air an dèanamh, chan eil moduil `platform` ann, is chan eil aon mhoduil falamh aig a' chrate. Mar sin, faodaidh oisean àrd-ìre crìochnachadh co-chruadach is sgrùdadh eadar-phlataforam ann an àiteachan Linux, Windows is eile.
