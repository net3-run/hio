# hio_mac

Cefndiwr macOS amser rhedeg `hio`, wedi'i adeiladu'n uniongyrchol ar y rhyngwyneb `kevent64` o `kqueue`, yn darparu rheolaeth topoleg ac ansawr gwasanaeth, deffro croes-hilen, cyleiddiad barod sŵcys, TCP, UDP, sŵcys meudraen Unix a phol ffeiliau sy'n cael eu dechrau ar gais i gylch gweithredol un-crag.

Nid oes gan macOS `eventfd`, ac nid yw'n gwneud cais anghydlynol at sŵcys hefyd. Mae `hio_mac` yn defnyddio disgrifwr `kqueue` unigol i dal y cylch; mae cyflwyno, casglu a deffro pob un yn cydgrynhoi i'r un llwybr; ni ellir gyrru ffeiliau rheolaidd drwy `kqueue`, felly rhennir hynny i hilen y pol ffeiliau sy'n cael ei dechrau ar gais.

## Nodweddau craidd

- Cylch digwyddiadau perthnasyn unigol: mae cyflwyno, collido a gadael yn rhannu un `kqueue`; mae newidiadau yn cael eu rhoi i'r kernel mewn bachau o 128 ac yn darllen `EV_ERROR` atebion, gyda chyfrif uchaf batch digwyddiadau hefyd o 128.
- Barodolrwydd triggio mymryn: ar y ddefnydd cyntaf, mae `EVFILT_READ` a `EVFILT_WRITE` (`EV_CLEAR`) yn cael eu stocio dros dro, a'u cyflwyno mewn llun ar gylch `submit_wait` nesaf i gofrestru; yn y sefyllfa sefydlog, nid yw anfon a darllen yn cyflwyno newidiadau mwyach; mae'r rhwymyn llaw yn rhannu `hio_reactor::Sock` yr injan gyffredin, yn cysylltu'n uniongyrchol â choelud un-crag `Rc<SockReady>`, llwybr poeth heb lo. Ar lwyddiannus cyflwyno, mae `set_registered(true)` yn cael ei ysgrifennu'n uniongyrchol yn ôl y rhagen a ddefnyddiwyd, heb ddecodi `udata` na phrisu tabl; mae cost marcio'r hidlydd paru yn annibynol ar hyd y newidiad; mae'r rhagen a ddefnyddiwyd yn cael ei symud ymlaen gan gercwr `change_head`, heb symud y gornel mwyach. Pan gaiff y rhagen ei thori ym canol paru, mae'r paru yn aros ar y gweled a dim ond y cyfrif a ddefnyddiwyd yn cael ei dynnu; mae rhyddhau sŵcs yn dim ond gosod cerrig ffan ar ei newidiadau ac yn tynnu'r eitem ar y gweled gyfatebol, mae'r gornel yn cael ei chwasgu unwaith ar y cyflwyniad nesaf, heb ail-ghyfraddoli'r arwyddion eraill am bob sŵcs.
- Rhyddhau oedi wedi'i rhannu: pan gaiff disgrifwr a morthwyid ei gau, mae eitemau rhyddhau yn cael eu grwpio yn ôl y cylch sydd eu perthyn ac yn cael eu porio; ar bob cylch, dim ond grŵp y cylch cyfredol sy'n cael ei ddal, nid yw eitemau rhyddhau ar y gweled o gilgylchoedd eraill yn cymryd rhan yn y sganiad, a grwpiau cylchoedd a wnaeth golli'n cael eu rhyddhau'n unedig gan y hilen gyfredol cyn i'r crwn orffen.
- Addasu tudalen sail a llinoli: mae byffer llun `getattrlistbulk` yn cael ei rhundir uwch yn ôl `hio_buf::page_byte()`, ac mae gwybodaeth cyfaint yn ôl tudalen sail pan nad yw `statfs` yn adrodd maint bloc; mae ystod `F_PREALLOCATE` yn cael ei rhundir allanol yn ôl `hio_buf::io_align()` (tudalen sail ddim yn llai na 4 KiB), heb fwyach ystyried 4 KiB fel maint tudalen Apple Silicon.
- Gadael rhwng llinellau: mae `MacWake` yn dal flag clir rhannol a `EVFILT_USER` a gofrestrwyd; pan mae'r cylch targed yn rhedeg, dim ond y flag sy'n cael ei newid; dim ond pan mae'r targed mewn cysgu neu ar fin cysgu caiff `NOTE_TRIGGER` fynd i mewn i'r kernel.
- Lleoli ansawr gwasanaeth: mae `MacTopo` yn parsio crannau perfformiad a chrannau effigion o `hw.perflevel*`, gan osod dosbarth ansawr gwasanaeth `pthread` wrth leoli, ac yn atodi awgrym cyfystyron cof Mach; mae'r cylch digwyddiadau yn cymryd `QOS_CLASS_USER_INTERACTIVE`, gall hilennau gweithwroc blocio gael `QOS_CLASS_UTILITY` drwy `background_worker_init`, pan gaiff y crwn gwrthod dim ond y dosbarth etifeddedig sy'n aros; mae dosbarth y gweithwroc pol disg yn cael ei archwilio'n hunan gan `hio_fsblock`.
- Pol disg dewisol: mae `hio_fsblock::FsPool` yn dechrau ar y gweithrediad ffeil cyntaf, mae hilennau gweithwroc yn cael eu cadw mewn crannau perfformiad gyda `QOS_CLASS_USER_INITIATED`, gan osgoi cost oedi deffro croes-clustwr ar derfyn cydlynol; mae'r craig a'r hilennau gweithwroc yn cyfathrebu drwy ddwy gylch un-cynhyrchydd-un-defnyddiwr wedi'u llinoli 128 beit, mae sbotiau'r cylch yn cael eu cyfyngu i linell cof unigol (`FsOp` ≤ 48 beit, `SubJob` a `DoneJob` ≤ 64 beit), a sbots `OpenPath` a `IovSet` sydd wrth galed yn cael eu dychwelyd i'r pol i'w aildddefnyddio.
- Dilenwiad cydlywodraethus: mae `Drop` `MacFile` a `MacSock` yn rhyddhau disgriflyddion a chofrestrion barudrwydd ar y heffordd galw trwy `file_drop` / `sock_drop` ddiofynol uniongyrchol, heb ddosbarthu tasg, ac nid yw'n dibynnu ar y dolen yn gweithredu.
- Taniâu nodwedd oerthogol: mae `net`, `tcp`, `udp`, `uds`, `fs` bob un yn cael eu hadael, gyda gwefrnodau cyfatebol yn cael eu hanesynnu wrth anghen.

## Adael nodwedd

| Enw'r nodwedd | Galleddir | Galluod newydd                                                                                       |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Nodwedd wag rhagosodedig | Dim       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Dim       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabl barod wedi'i rhannu `hio_reactor`                    |
| `tcp` | `net` | gweithdrefn `TcpDriver`, cysylltu trwy `connectx`, derbyn a chodiad vector, derbyn paciau ar gyferi yn ôl argrif `kevent64_s::data` |
| `udp` | `net` | gweithdrefn `UdpDriver`, derbyn a chodiad plent 64 pac, derbyn a chodiad ECN, dilysu pwrdd socket cysylltiedig |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (pasio atomaidd niferus o dleadau drwy `SCM_RIGHTS`) |
| `fs`       | Dim       | `MacFile`, `FsOp`/`FsPool` o `hio_fsblock`, ffeiliau anghydlynol llawn a `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Dim | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/piabau) ac `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Dim | `ShmDriver` ac `MacShm` (`shm_open` + `mmap`) |
| `proc` | Dim | `ProcSpawnDriver` (enwedd ar rhestr wen trwy `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Dim | `TtyDriver` ac `MacRawGuard` |
| `signal` | Dim | `SignalDriver` ac `MacSignal` (`EVFILT_SIGNAL`) |

Pan gaiff `fs` a `tcp` eu hadael gyda'i gilydd, mae `MacDriver` hefyd yn gweithredu `SendFileDriver`, gan ddefnyddio `sendfile` Darwin i roi cyfnod ffeil i mewn i sŵc.

## Dosbarthiad ffeiliau

- `src/lib.rs`: trefnu modwlau, adael nodwedd a chynhesiad cyhoeddus gwreiddyn crafft.
- `src/tune.rs`: deilliad pur annibyn ar y platfform: mapio dosbarth ansawr gwasanaeth, amser terfyn aros wedi'i rhundir i'r cloc, rhundir ystod `io_align` a chwymp yn ôl archwilio, gellir ei brofi mewn uned ar weinydd gwledig Darwin.
- `src/topo.rs`: parsio topoleg a lleoli ansawr gwasanaeth `MacTopo`, archwilio tudalen sail a pŵer isel, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: flag clir rhannol a gweithredu gadael `EVFILT_USER` o `MacWake`。
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` a chylch digwyddiadau `kevent64`, cyflwr barod wedi'i rhannu `ReactorInner`; mae'r rhestr storiad yn defnyddio gercwr `change_head` a marc cerrig ffan i gael gwared ar symud sŵcs un wrth un, mae cofrestru gwaddo ategol yn aildddefnyddio `hio_posix::aux`.
- `src/watch.rs`: gweithrediad `WatchDriver` ar gyfer cyfarneilldd, allforiad broses a gwyliw disgrifwr nwd; mae'r tabl sbotiau yn aildddefnyddio `hio_slab::GenSlab`, mae tocyn gwyliw yn cadw marc gwyliw ar y bit uchel.
- `src/net.rs`: gweithrediad `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, a chyrradd `NetDriver` / `NetStdDriver` i'r injan gyffredin.
- `src/tcp.rs`: cyrradd `TcpDriver`, cysylltu `connectx`, anfon gwasg `writev` a `sendfile` gyda `StreamVecHost`.
- `src/udp.rs`: cyrradd `UdpDriver` a prosesu llun `recvmsg_x`/`sendmsg_x` gyda `UdpBatchHost` a gwymp yn ôl fesyn.
- `src/uds.rs`: cyrradd `UdsDriver`; mae cyfeiriadau meudraen Unix, cysylltu a chasglu llwybrau hen yn cael eu darparu gan yr injan gyffredin a `hio_posix::uds`.
- `src/fs.rs`: llaw anweledig `MacFile`, rhwymyn `FsBlockHost`, cyrradd `FsDriver` a `SendFileDriver`; mae `file_alloc` yn rhundir yr ystod yn ôl `io_align` cyn ei rhoi i'r pol disg, mae'r pol disg a gweithrediadau ffeil cyffredin yn dod o `hio_fsblock`, mae help ffeil POSIX yn dod o `hio_posix`.
- `src/fs_bulk.rs`: sganiad llun `getattrlistbulk` a darllen gwybodaeth cyfaint gan `FsBulkDirDriver`; mae'r byffer llun yn cael ei rhundir uwch yn ôl y tudalen sail.
- `src/mount.rs`: llun tabl gosod `EVFILT_FS` + `getfsstat` a chyfuno gwahaniaeth (yn aildddefnyddio `hio_trait::diff_mount_li`, nid yw newid yn y cyfaint sydd ar hyd y cyfanswm yn cael ei gyfrif fel ail-gosod); mae sbotiau llaw yn aildddefnyddio `hio_slab::GenSlab`, pan fo maint bloc y cyfaint yn absennol mae'n ôl i `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: arddangos gadael rhwng llinellau, hollt arafol, cyflwyno dros ben ac adennym gwaith.

## Defnydd a rhyngwynebau

Mae'r enghraifft llawn gweithredol a ganlyn yn cyfateb i `examples/wake_cancel.rs`:

```rust
//! Deffro croes-hilen, gwaddo ategol a storiad cyflwyno ar un cylch digwyddiadau macOS.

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

  /// Amser y gall y gollongydd weithredu yn y demo.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Gofod rhwng dau ddeffro gan y gollongydd.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Terfyn byr oed yn ôl i orffen y demo.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Nifer eitemau a gynnig gan y cynhyrchydd ar bob deffro.
  const ITEM_CNT: usize = 3;

  /// Ffynonellau ategol sy'n cael eu gwaddo cyn ac ar ôl pob aros yn y cylch.
  struct DrainHook {
    /// Nifer eitemau a gynnig gan y cynhyrchydd ond heb eu rhyddhau gan y cylch eto.
    pending: Arc<AtomicUsize>,
    /// Nifer eitemau a rhyddhawyd gan y gwyliwr hwn yn olyniant bywyd y cylch.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Rhedwch y demo.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Nid yw macOS yn gallu cadw id hilen, felly wrth leoli caiff dosbarth ansawr gwasanaeth y craig a ddewisodd ei gofyn,
    // ac yn atodi awgrym cyfystyron cof Mach ei ochr.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Dim ond gyferbyniad gwan mae'r cylch yn ei gario, mae'r ffynhonnell yn rheoli ei olyniant bywyd ei hun.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Nid yw hilennau rhagorol y system weithredu yn caru'r cylch, felly dim ond codi cyfrif deffro,
    // a chynnig gwaith i gwaddo ategol.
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
    // Mae deffro sy'n cyrradd cyn i'r cylch ailosod i fod yn oedyn, dim ond yn gadael i'r cylch nesaf fod yn
    // sganiad heb flocio, felly mae'r gollongydd yn deffro'n barhaus, nes cael casglu digwyddiad deffro'n wirioneddol.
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

    // Nid yw'r adeilad sylfaenol yn storio unrhyw newidiadau crwn, felly nid yw golchi'n cyflwyno dim.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Mae aros rhoddig yn dychwelyd ar ôl i'r timer gynhyrchu hyd yn oed os nad yw wedi gorffen.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Mae adfer oedyn yn rhyddhau byfferau a adawyd gan derfyn wedi'i gwaddo.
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

### Gyrrwr sylfaenol a gadael rhwng llinellau

- Mae `MacPlatform` yn gweithredu `Platform`, mae `probe_topo` yn dychwelyd `MacTopo`, mae `new_driver` yn creu `Rc<MacDriver>` wedi'i ffinio at y hilen gyfredol a `MacWake` sy'n gallu cael ei basio croes-hilen, ac yn gwn yn gobeithio gosod y hilen gyfredol i `QOS_CLASS_USER_INTERACTIVE`. Mae `MacDriver::new` yn gymharol ar gael; mae `new_with_tick` yn derbyn cloc aros yn uniongyrchol.
- Mae `MacDriver` yn gweithredu `IoDriver`, yn darparu `flush_submit`, `submit_wait`, `reclaim_idle` a `local_wake`. Mae `submit_wait(None)` yn aros nes gorffen, deffro neu signal, mae `Some(d)` yn cyfyngu hyd yr aros; ar ôl gosod cloc, mae aros annilys yn cael ei rhundir uwch i'r cloc hwnnw, nid yw cloc heb ei osod neu aros sero yn cadw'r hyd gwreiddiol, mae amser terfyn yn fwy na `i32::MAX` eiliad yn cael ei dorri.
- Mae gan `MacDriver` hefyd `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` a `register_aux_drain`. Ar ôl gychwyn `net`, mae `ready_live_cnt` a `ready_seg_cnt` ar gael; ar ôl gychwyn `fs`, mae `fs_pool_started` a `fs_pool` ar gael.
- Mae `AuxDrain::drain` yn dychwelyd nifer y mynegion a broseswyd yn y tro cyfredol. Mae `submit_wait` yn hollt unrhyw fynhonnau a gofrestrwyd unwaith cyn cysgu ac unwaith ar ôl dychwelyd, felly nid oes angen aros am ddyfynnu i'r mynegion a rwymo gan y llinell grafft; mae mynegion eraill llinellau yn cyrraedd gyda'r gadael.
- Mae `MacWake` yn gweithredu `RemoteWake`, gellir galw `wake` ar unrhyw linell。Ar ôl cau'r darpar, mae'r galw yn operation wag; pan mae'r cylch targed yn rhedeg, dim ond y flag rhannol sy'n cael ei osod; dim ond pan mae'r targed yn ffôn yn achosi `EVFILT_USER`。

### Archwilio topoleg a chloc

- Mae `MacTopo` yn gweithredu `Topology`, yn darllen `hw.nperflevels` a `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, yn labelu lefel sero fel grafft perfformiad a'r gweddill fel graffteau core; pan nad oes y coeden honno, yn gorchwilio at `hw.logicalcpu`, `hw.ncpu` a `hw.physicalcpu`。
- Mae `pin_current` yn gosod `QOS_CLASS_USER_INTERACTIVE` neu `QOS_CLASS_UTILITY` yn ôl math y grafft, ac yn ysgrifennu label perthynedd cyflenwedd gyda `thread_affinity_policy`; mae `pin_verify` yn darllen y strategaeth perthynedd, ac os na all y kernel archwilio, mae'n defnyddio awgrymiad gwasanaeth y llinell gyfredol.
- Mae `probe_page_byte` yn darllen `hw.pagesize` yn gyntaf, ar fethiant mae'n ôl i `hio_buf::page_byte()`, yna yn ôl i 4 KiB; mae `probe_low_power` yn dim ond darllen `HIO_LOW_POWER`, os yw'n absennol neu `0` mae'n `false`, ni chaiff pŵllio'ch bwy ei gychwyn yn anghywir oherwydd methiant archwilio.
- Mae `profile_env` yn cyfuno tudalen sail, pŵer isel a rhagosodiadau i `ProfileEnv`; nid oes gan macOS NUMA na cgroup, mae'r ddwy bwynt ar gau.
- Gellir pasio `background_worker_init` yn uniongyrchol i `hio_exec::BlockingCfg::with_worker_init`; wrth greu `MacDriver`, gyda'r un uned sylfaenol mae'r hilen gyfredol yn cael ei osod i'r dosbarth rhyngweithiol. Mae'r ddwy yn defnyddio `pthread_set_qos_class_np` i osod y hilen gyfredol, ar fethiant dim ond dosbarth etifedded sy'n cael ei gadw.
- Mae `MacClock` yn gweithredu `Clock`, mae `now_ns` a `mono_now_ns` pob un yn darllen `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`。Cynhyrchir y cloc hwn gan commpage, nid mae samplu yn mynychu galw system, ac mae'n aros yn unffurf oherwydd oes y broses。
- Mae modwl `platform` yn bodi ar gynydd macOS yn unig, mae `IS_NATIVE` bob amser yn wir.

### Tarddfannau addasu goffer

- Mae maint tudalen yn seiliedig ar `hw.pagesize`, mae `io_align` yn cymryd `max(4 KiB, page_byte)`; felly mae tudalen 16 KiB Apple Silicon yn cyfyngu byfferau I/O uniongyrchol a'rstodau rhagalluo ar yr un pryd.
- Mae'r cylch digwyddiadau yn cadw aros manwl y galwyr yn rhagosodedig; pan gaiff cloc annilys ei basio drwy `new_with_tick`, mae amser terfyn rhoddig yn cael ei rhundir uwch i'r cloc hwnnw, mae amser terfyn sero dim ond yn gwneud sganiad heb flocio unwaith.
- Mae crannau P/E yn cael eu pennu gan `hw.perflevel*`, pan fo'n absennol mae'r holl yn ôl i gannau perfformiad; mae'r cylch digwyddiadau yn cymryd y dosbarth rhyngweithiol, gall hilennau blocio gosod y dosbarth offeryn, gellir i gosod yn methu'n ddiogel wrth weithredu, mae hilennau â chraig gysylltiedig yn cadw dosbarth eu craig.
- Mae pŵer isel yn cael ei ddatgan gan y dechryno drwy `HIO_LOW_POWER` (dim wag ac yn fwy na `0` sy'n gychwyn); ar ôl gosod, mae'r amser rhedeg yn gorfodi `Interrupt` a chau NAPI, nid yw'r cefndiwr macOS yn rhagwyrdo statws y batri ei hun.

### Sŵc cyffredinol a chyflenweddau

Angen adael y nodwedd `net`.

- Mae `UnboundSock` yn casáu pherthnasyn sydd heb ei chysylltu â chylch, yn gweithredu `AsRawFd` a `AsFd`, gellir gweld teulu protocol a math gyda `domain`, `sock_type`, ac yn cael ei symud gan werth rhwng graffteau.
- Mae `MacSock` yn sŵc a archifodd gan gylch, sy'n darparu `raw_fd`, `domain`, `sock_type` a `AsRawFd`。Nid yw'r math hwn yn gellir ei basio rhwng llinellau; wrth ddadseilio, caiff y slot parod ei atgyfnerthu。
- `MacBufPool` a `MacManagedBuf` yw aliau math o `hio_buf::ManagedBufPool` a `ManagedBuf` yn ystod, yn rhannu'r un gweithrediad â chefnndiroedd eraill. Mae'r pol yn darparu `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` a `mapped_byte_cnt`; mae'r byffer yn darparu `len`, `cap`, `is_empty`, `class`, `as_slice`, ac yn gweithredu `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` a `SetLen`.
- Mae `MacDriver` yn gweithredu `NetDriver`, sy'n darparu `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` a `sock_drop` ddiofynol. Mae disgriflyddion newydd yn cael eu gosod yn gyson fel di-gwath, `FD_CLOEXEC` a `SO_NOSIGPIPE`, ac maent yn defnyddio ailgyrchu cyfeiriad, `TCP_NODELAY`, storffannau anfon/dderbyn a `IPV6_V6ONLY` yn ôl `SockCfg`.
- Mae codi cyfeiriad yn ysgrifennu i `sin_len` neu `sin6_len`; wrth ddechrydu, dilysir yn gyntaf bod y hyd yn ddigonol i orchuddio teulu cyfeiriad a'r amrywiad cyfatebol, yna caiff meysydd eu darllen.

### Trosglwyddo TCP a anfon ffeil

- Ar ôl adael y nodwedd `tcp`, mae `MacDriver` yn gweithredu `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`。
- Mae `tcp_connect_with` yn gwirio `connectx` yn gyntaf ac yn anfon y pecyn cyntaf gyda SYN; pan dymura'r kernel y galw, mae'n gorchwilio at `connect` arferol ynghyd ag anfon. Ar ôl cysylltu asyncron gorffen, mae `SO_ERROR` yn gwahaniaethu llwyddiant a chymryd.
- Mae anfon/darllen fector yn defnyddio `readv` a `writev`; hyd at 16 `iovec` ar y stack, yna symud i'r tro a chyfyngedig gan `IOV_MAX`. Nid oes llwybr zero-copy ar Darwin ar gyfer `tcp_send_zc`, yr un peth â `tcp_send`.
- Mae `tcp_recv_managed` yn darllen gwybodaeth beit a gario gan digwyddiad parod, pan fo'n angen defnyddio `FIONREAD` a `MSG_PEEK` unwaith i ddilysu, yna'n poeri bloc pool maint lleiaf yn ôl y gwybodaeth; pan fo'r gwybodaeth yn anafal, caiff y bloc pool ei atgyfnerthu ac ail-cysgu.
- Ar yr un pryd pan fo `fs` a `tcp` wedi'u chychwyn, mae `MacDriver::send_file_fd` a `SendFileDriver::send_file_raw` yn defnyddio `sendfile` i gludo ystod ffeil. Mae'r crwn yn ysgrifennu nifer y beidiau a symudodd hyd yn oed ar `EAGAIN` neu dorri signal, mae'r cylch yn symud yr amhwysedd yn ôl hynny; mae cais hyd sero yn dychwelyd yn uniongyrchol cyn yr alwad, mae sŵcs annid yn `InvalidInput`.

### Prosesu batch UDP a ECN

Angen adael y nodwedd `udp`.

- Mae `MacDriver` yn gweithredu `UdpDriver`, gan gynnwys gosod sync (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), anfon/darllen pecyn unigol a batch asyncron (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) a lwybr cyflym ganiatâd (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Mae terfyn llun unigol yn 64 datagram. Mae `recvmsg_x` a `sendmsg_x` yn cael eu hanesu ar y defnydd cyntaf drwy `dlsym(RTLD_DEFAULT, ...)` a'u cyleiddio fesyn; pan fo symbol yn absennol neu yn dychwelyd `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` mae'n ôl fesyn i `recvmsg` a `sendmsg`. Ar godel debug, osod `HIO_MAC_UDP_NO_MSG_X` yn gorfodi llwybr y gwymp yn ôl, mae'r newidyn yn cael ei ddarllen unwaith fesyn.
- Mae `udp_send_connected` a `try_send_connected` yn heblau cyfeiriad dargyn ar sŵcs cysylltiedig, gan osgoi i XNU wrthod cyfeiriad esblydd gyda `EISCONN`.
- Mae `MsghdrX` wedi'i ddatgani yn ôl `struct msghdr_x` XNU, mae gwrthdarn cyfnod cynllunio yn ffonio pob newidyn cyfeiriad y `msghdr` cyhoeddus a maint a alinio cyffredinol i'r strwythur hwnnw.
- Mae'r derbynydd yn darllen dosbarth llif pob pecyn drwy `IP_RECVTOS` neu `IPV6_RECVTCLASS`, yn cymryd y ddau bit isaf fel codpwynt ECN; mae `set_tos_ecn` yn ysgrifennu i `IP_TOS` a `IPV6_TCLASS` yn wahanol。
- Mae anfon batch sŵc cysylltiedig yn ddefnyddio `getpeername` i darllen yr ogwydd a'i chymharu pecyn-wr-pecyn; pan na fydd yn cyfateb, caiff `EISCONN` ei hadnabod, i atal `sendmsg_x` rhag anwybyddu'r cyfeiriad targed yn dawel ar y llwybr cysylltiad cyflym.
- Mae `set_gro` yn derbyn y cais ond yn gweithredynghymeri; mae `gso_max_seg` yn dychwelyd 1; mae `udp_send_gso` yn rhoi pob segment fel datagram annibynnol i'r galw batch.

### Sŵc ardal Unix

Angen adael y nodwedd `uds`.

- Mae `MacDriver` yn gweithredu `UdsDriver`, gan darparu `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`。
- Rhaid i'r llwybr fod yn llwybr system ffeil nad yw'n wag: caiff enwau hollweddol gyda'r byt cyntaf NUL eu cymryd, mae NUL mewnol a llwybr gyda NUL terfynol sydd yn fwy na hyd `sun_path` yn gwneud gwall hefyd; wrth godi, caiff `sun_len` ei ysgrifennu, gyda'r hyd yn gorchuddio teulu cyfeiriad, llwybr a NUL terfynol.
- Pan gaiff `uds_bind` `EADDRINUSE`, mae'n ymdrosgynhaws gyda phrofiad datagram at y llwybr hwnnw: dim ond eitemau hen sy'n dal yn ffeil sŵc a'n dychwelyd `ECONNREFUSED` a gaiff eu dileu ac ailgeisio; mae gwrandoeg gweithredol, ffeiliau arferol, cyfeiriadau a gysylltiadau symbolig yn aros fel maent.

### Rhyddhau oedi llaw gwyliw

- Pan fo llaw cyfarneilldd a llaw gosod wedi'u dymaturo wrth i gyflwr y cylch gael ei morthwyo, mae'r sbot a'r disgrifwr yn cael eu rhoi i gilyn oedi lleol y hilen, mae'r cylch nesaf o `submit_wait` yn eu cau; mae'r disgrifwr yn aros agored nes i `EV_DELETE` orffen, gan osgoi dileu gwyliw newydd sy'n aildddefnyddio un symbol disgrifwr.
- Pan fo cilyn rhyddhau sŵcs yn wag mae'n anghydnod y gwymp i lawr gyferbyniad gwan a chymhariaeth perchennog, nid yw cylchoedd oedyn yn talu'r cost honno eto.

### Gweithrediadau ffeil a pool disg

Angen adael y nodwedd `fs`.

- Mae `MacFile` yn darparu `raw_fd`, `AsRawFd` a `Debug`。Caiff y perthnasyn ei gadw fel `Rc<OwnedFd>`, mae gweithrediadau ar y llwybr yn dal eu hatgopau, ac ar ôl cancel future a goll y darpar, caiff y cynhaliwr olaf yn dal ei gau。
- Mae `hio_fsblock::FsPool` yn cael ei dechrau ar gais gan `MacDriver::fs_pool`. Mae `submit` yn dychwelyd `FsFuture`, mae `submit_batch` yn dychwelyd `Vec<FsFuture<R>>` wedi'i drefnu yn ôl trefn y mewnlan, mae eu hadolygiad cyffredin yn `(FsOutcome, R)`; defnyddir `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` a `worker_qos` ar gyfer arsyl.
- Mae `FsOp` yn darparu `nop`, `callback`, ac adeiladwyr anffurfiannol `read_at`, `write_at` sy'n gofyn i'r alwyr sicrhau bod y perthnasyn a'r cyflenwedd yn goroesi。Pan fo'r future wedi'i golli'n barod, mae flag cancel slot y cylch yn byrhau; mae'r gwarchod a gollir wedi'i osod wrth y slot, ac yn cael ei ryddhau gan y llinell grafft wrth hollt digwyddiad cwblhau。
- Rhwng y grafft a'r llinell waith mae dau gylch un-crefyddwr un-frynedd o 256 slot, pob un o'r ddau gysylltwyn yn cymryd llinell cyflenwedd 128 beit; cyn i'r llinell waith fynd i gysgu a chyn i'r grafft droi'r bell, mae `SeqCst` rhew i'w gyflawn, i atal ailaddasu storio a chwylio ar ARM64 rhag colli'r gadael. Mae'r llinell waith yn dal panic gweithred ac yn cyhoeddi cwblhau gwall, i atal slot y cylch rhag gollwng yn barhau.
- Mae `MacDriver` yn gweithredu `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` rhagosodedig, ac `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Nid oes gan Darwin `O_DIRECT`, mae `Cap::direct_io` yn wir, wrth agor mae côf byffer unedig y disgrifwr yn cael ei cau gyda `F_NOCACHE`, gwrthod yr awgrym hwnnw fyddai'n methu agor; mae `no_cache` dim ond yn gwn yn gobeithio cau'r côf. Mae darllen ac ysgrifennu arferol yn cael eu rhoi i hilennau gweithwroc trwy `pread` a `pwrite` yn annibynnol, hyd unigol yn fwy na `i32::MAX`; mae llaw gyda `O_APPEND` yn defnyddio `write` yn lle hynny, oherwydd bod XNU yn cael ei semegoleg ychwanegu wedi'i chod ar `pwrite`.
- Mae `SyncMode::Data` a `SyncMode::Barrier` yn `file_sync` yn mynd i `F_BARRIERFSYNC`, mae `SyncMode::Full` yn mynd i `F_FULLFSYNC`; pan nad yw'r tom wedi'i gefnogi'n gytunddymau, caiff gorchwilio at `fsync`。Mae `fs_sync_dir` yn agor y cyfeiriad gyda `O_DIRECTORY` ac yn gweithredu `F_FULLFSYNC`。
- Mae `file_alloc` yn rhundir `[off, off + len)` allanol yn ôl `io_align` yn gyntaf, yna'n defnyddio `F_PREALLOCATE` a `F_PEOFPOSMODE` i wrthod i diwedd y targed, yn gofyn am gysondeb yn gyntaf, ar fethiant yn codi cysondeb a phrofi eto; pan fo'r rhundir yn gorwedd ar `i64::MAX` mae'r ystod wreiddiol yn cael ei chadw i benderfyniad gwerthusiad ystod, mae cais a oedd eiswes yn gorwedd yn dychwelyd mewnlan annilys, dim o amgylch.
- Nid yw disgrifwr a agorwyd trwy `F_NOCACHE` yn pasio côf unedig, dylai byfferau darllen/ysgrifennu ac ystod ffeil fod ar ffiniau `io_align`; mae ochr y byffer yn cael ei gwirdd gan `hio_buf::AlignedBuf`, mae `file_advise` yn defnyddio `F_RDAHEAD` i newid rhuddiant dyluniadol, mae `Advise::DontNeed` yn dychwelyd yn uniongyrchol.

### Adeiladu croes nad yw'n macOS

O dan targed yn macOS, nid yw modiwlaidd gweithredwr, rhwyd a ffeil yn cael eu cyfieithu, nid yw'r modiwl `platform` yn bodoli naill ai, mae'r crate yn dim ond cadw'r modiwl gwreiddiol wag. Felly gall gweithle uwch gyflawni cyfieithu a gwerthusiad croes-fformat mewn amgylcheddau Linux, Windows ac eraill.
