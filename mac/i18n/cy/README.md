[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Cefndir macOS ar gyfer amser-rrhedeg hio, wedi'i fewnhyddio'n uniongyrchol ar sail rhyngwyneb `kevent64` `kqueue`, sy'n darparu rheolaeth deunydd ac ansawr gwasanaeth, gwythiadau rhyng-heffordd, storfa barudrwydd sŵc, TCP, UDP, sŵc rhwyngwyneb Unix a phŵl ffeiliau ar gais i'w gychwyn i'r dolen weithredol un-gryn.

Nid oes gan macOS `eventfd`, ac ni ellir cychwyn cyflwyniad anghydlywodraethus i sŵciau. Mae `hio_mac` yn defnyddio disgriflydd `kqueue` i gario'r dolen; mae cyflwyniad, casglu a gwythiadau i gyd yn cydio i'r un llwybr; ni ellid gyrru ffeiliau cyffredin gan `kqueue`, ac maent yn cael eu trosglwyddo i heffordd pŵl ffeiliau a gychwynnir ar gais.

## Nodweddau craidd

- Cylch digwyddiadau perthnasyn unigol: mae cyflwyno, collido a gadael yn rhannu un `kqueue`; mae newidiadau yn cael eu rhoi i'r kernel mewn bachau o 128 ac yn darllen `EV_ERROR` atebion, gyda chyfrif uchaf batch digwyddiadau hefyd o 128.
- Trigol-ymylliannau barudrwydd: ar y cyntaf cychwyn ymgymeru, cadw `EVFILT_READ` a `EVFILT_WRITE` (`EV_CLEAR`) yn dros dro, cyflwyno'r cofrestru'n grŵp gyda'r `submit_wait` nesaf; yn y cyflwr gyson, nid yw anfon a derbyn yn cyflwyno newidiadau; mae pob sŵc wedi'i gysylltu'n uniongyrchol â storfa un-gryn `Rc<SockReady>`, llwybr poeth heb lawes.
- Gadael rhwng llinellau: mae `MacWake` yn dal flag clir rhannol a `EVFILT_USER` a gofrestrwyd; pan mae'r cylch targed yn rhedeg, dim ond y flag sy'n cael ei newid; dim ond pan mae'r targed mewn cysgu neu ar fin cysgu caiff `NOTE_TRIGGER` fynd i mewn i'r kernel.
- Gosod gwasanaeth: mae `MacTopo` yn parodi `hw.perflevel*` i gylluro graffteau perfformiad a pherfformiad, osod dosbarth gwasanaeth `pthread` wrth osod, ac yn ychwanegu awgrymiad perthynedd cyflenwedd Mach.
- Pŵl dysg ddewisol: mae `FsPool` yn cychwyn ar yr weithrediad ffeil cyntaf, mae hefforddi gweithredol yn gorwedd ar griniau perfformiad gyda `QOS_CLASS_USER_INITIATED`, sy'n osgod dal arhosyniad gwythiad rhyng-grwps am ffrwd cydlywodraethus; mae'r grin a hefforddi gweithredol yn cyfathrebu trwy dau rwng un-chynhyrchydd un-defnyddiwr wedi'u cysoni i 128 eithin, mae slotiau'r rwng wedi'u cyfyngu i linell storfa sengl (`FsOp` ≤ 48 eithin, `SubJob` a `DoneJob` ≤ 64 eithin), caiff bocs `OpenPath` a `IovSet` wrthor eu dychwelyd i'r pŵl i'w aildefnyddio.
- Dilenwiad cydlywodraethus: mae `Drop` `MacFile` a `MacSock` yn rhyddhau disgriflyddion a chofrestrion barudrwydd ar y heffordd galw trwy `file_drop` / `sock_drop` ddiofynol uniongyrchol, heb ddosbarthu tasg, ac nid yw'n dibynnu ar y dolen yn gweithredu.
- Taniâu nodwedd oerthogol: mae `net`, `tcp`, `udp`, `uds`, `fs` bob un yn cael eu hadael, gyda gwefrnodau cyfatebol yn cael eu hanesynnu wrth anghen.

## Adael nodwedd

| Enw'r nodwedd | Galleddir | Galluod newydd                                                                                       |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Nodwedd wag ddangr | Dim | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Dim | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabl parodrwydd socket |
| `tcp` | `net` | gweithdrefn `TcpDriver`, cysylltu trwy `connectx`, derbyn a chodiad vector, derbyn paciau ar gyferi yn ôl argrif `kevent64_s::data` |
| `udp` | `net` | gweithdrefn `UdpDriver`, derbyn a chodiad plent 64 pac, derbyn a chodiad ECN, dilysu pwrdd socket cysylltiedig |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (pasio atomaidd niferus o dleadau drwy `SCM_RIGHTS`) |
| `fs` | Dim | `MacFile`, `FsOp`, `FsPool`, rhaglen ffeil anghydsynol lawn ac `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Dim | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/piabau) ac `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Dim | `ShmDriver` ac `MacShm` (`shm_open` + `mmap`) |
| `proc` | Dim | `ProcSpawnDriver` (enwedd ar rhestr wen trwy `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty` | Dim | `TtyDriver` ac `MacRawGuard` |
| `signal` | Dim | `SignalDriver` ac `MacSignal` (`EVFILT_SIGNAL`) |

Pan gaiff `fs` a `tcp` eu hadael gyda'i gilydd, mae `MacDriver` hefyd yn gweithredu `SendFileDriver`, gan ddefnyddio `sendfile` Darwin i roi cyfnod ffeil i mewn i sŵc.

## Dosbarthiad ffeiliau

- `src/lib.rs`: trefnu modwlau, adael nodwedd a chynhesiad cyhoeddus gwreiddyn crafft.
- `src/error.rs`: `MacError` a thrawsnewidiad i `io::Error`.
- `src/topo.rs`: parody topoleg `MacTopo` a gosod gwasanaeth, `MacClock`, `mono_now_ns`。
- `src/wake.rs`: flag clir rhannol a gweithredu gadael `EVFILT_USER` o `MacWake`。
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` a chylch digwyddiadau `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, codi cyfeiriad sŵc a pharcio parod.
- `src/tcp.rs`: `TcpDriver`, cysylltu `connectx`, anfon/darllen fector, derbyn trefenedig a `sendfile`。
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, prosesu batch `recvmsg_x`/`sendmsg_x` a gorchwilio pecyn-wr-pecyn.
- `src/uds.rs`: `UdsDriver`, codi cyfeiriad ardal Unix a adennym llwybr hen.
- `src/fs_pool.rs`: `FsPool`, cylch un-crefyddwr un-frynedd, `FsOp`, `FsFuture`, `FsOutcome`。
- `src/fs.rs`: `MacFile`, `FsDriver` a `SendFileDriver`。
- `examples/wake_cancel.rs`: arddangos gadael rhwng llinellau, hollt arafol, cyflwyno dros ben ac adennym gwaith.

## Defnydd a rhyngwynebau

Mae'r enghraifft llawn gweithredol a ganlyn yn cyfateb i `examples/wake_cancel.rs`:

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

### Gyrrwr sylfaenol a gadael rhwng llinellau

- Mae `MacPlatform` yn gweithredu `Platform`, mae `probe_topo` yn dychwelyd `MacTopo`, mae `new_driver` yn creu `Rc<MacDriver>` wedi'i gysylltu â'r llinell gyfredol a `MacWake` gellir ei basio rhwng llinellau。Mae `MacDriver::new` yn gyfwerth gweithredol。
- Mae `MacDriver` yn gweithredu `IoDriver`, gan darparu `flush_submit`, `submit_wait`, `reclaim_idle` a `local_wake`。Mae `submit_wait(None)` yn aros hyd at orffen, gadael neu signal; `Some(d)` yn cyfyngu hyd y paroi; bydd amser am gael ei dori pan fydd yn mynd dros `i32::MAX` eiliad。
- Mae gan `MacDriver` hefyd `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` a `register_aux_drain`。Ar ôl adael `net`, darperir `ready_live_cnt` a `ready_seg_cnt`; ar ôl adael `fs`, darperir `fs_pool_started` a `fs_pool`。
- Mae `AuxDrain::drain` yn dychwelyd nifer y mynegion a broseswyd yn y tro cyfredol. Mae `submit_wait` yn hollt unrhyw fynhonnau a gofrestrwyd unwaith cyn cysgu ac unwaith ar ôl dychwelyd, felly nid oes angen aros am ddyfynnu i'r mynegion a rwymo gan y llinell grafft; mae mynegion eraill llinellau yn cyrraedd gyda'r gadael.
- Mae `MacWake` yn gweithredu `RemoteWake`, gellir galw `wake` ar unrhyw linell。Ar ôl cau'r darpar, mae'r galw yn operation wag; pan mae'r cylch targed yn rhedeg, dim ond y flag rhannol sy'n cael ei osod; dim ond pan mae'r targed yn ffôn yn achosi `EVFILT_USER`。

### Archwilio topoleg a chloc

- Mae `MacTopo` yn gweithredu `Topology`, yn darllen `hw.nperflevels` a `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, yn labelu lefel sero fel grafft perfformiad a'r gweddill fel graffteau core; pan nad oes y coeden honno, yn gorchwilio at `hw.logicalcpu`, `hw.ncpu` a `hw.physicalcpu`。
- Mae `pin_current` yn gosod `QOS_CLASS_USER_INTERACTIVE` neu `QOS_CLASS_UTILITY` yn ôl math y grafft, ac yn ysgrifennu label perthynedd cyflenwedd gyda `thread_affinity_policy`; mae `pin_verify` yn darllen y strategaeth perthynedd, ac os na all y kernel archwilio, mae'n defnyddio awgrymiad gwasanaeth y llinell gyfredol.
- Mae `MacClock` yn gweithredu `Clock`, mae `now_ns` a `mono_now_ns` pob un yn darllen `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`。Cynhyrchir y cloc hwn gan commpage, nid mae samplu yn mynychu galw system, ac mae'n aros yn unffurf oherwydd oes y broses。
- Mae modwl `platform` yn bodi ar gynydd macOS yn unig, mae `IS_NATIVE` bob amser yn wir.

### Sŵc cyffredinol a chyflenweddau

Angen adael y nodwedd `net`.

- Mae `UnboundSock` yn casáu pherthnasyn sydd heb ei chysylltu â chylch, yn gweithredu `AsRawFd` a `AsFd`, gellir gweld teulu protocol a math gyda `domain`, `sock_type`, ac yn cael ei symud gan werth rhwng graffteau.
- Mae `MacSock` yn sŵc a archifodd gan gylch, sy'n darparu `raw_fd`, `domain`, `sock_type` a `AsRawFd`。Nid yw'r math hwn yn gellir ei basio rhwng llinellau; wrth ddadseilio, caiff y slot parod ei atgyfnerthu。
- Mae `MacBufPool` yn darparu `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` a `mapped_byte_cnt`; mae `MacManagedBuf` yn darparu `len`, `cap`, `is_empty`, `class`, `as_slice`, ac yn gweithredu `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` a `SetLen`。
- Mae `MacDriver` yn gweithredu `NetDriver`, sy'n darparu `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` a `sock_drop` ddiofynol. Mae disgriflyddion newydd yn cael eu gosod yn gyson fel di-gwath, `FD_CLOEXEC` a `SO_NOSIGPIPE`, ac maent yn defnyddio ailgyrchu cyfeiriad, `TCP_NODELAY`, storffannau anfon/dderbyn a `IPV6_V6ONLY` yn ôl `SockCfg`.
- Mae codi cyfeiriad yn ysgrifennu i `sin_len` neu `sin6_len`; wrth ddechrydu, dilysir yn gyntaf bod y hyd yn ddigonol i orchuddio teulu cyfeiriad a'r amrywiad cyfatebol, yna caiff meysydd eu darllen.

### Trosglwyddo TCP a anfon ffeil

- Ar ôl adael y nodwedd `tcp`, mae `MacDriver` yn gweithredu `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`。
- Mae `tcp_connect_with` yn gwirio `connectx` yn gyntaf ac yn anfon y pecyn cyntaf gyda SYN; pan dymura'r kernel y galw, mae'n gorchwilio at `connect` arferol ynghyd ag anfon. Ar ôl cysylltu asyncron gorffen, mae `SO_ERROR` yn gwahaniaethu llwyddiant a chymryd.
- Mae anfon/darllen fector yn defnyddio `readv` a `writev`; hyd at 16 `iovec` ar y stack, yna symud i'r tro a chyfyngedig gan `IOV_MAX`. Nid oes llwybr zero-copy ar Darwin ar gyfer `tcp_send_zc`, yr un peth â `tcp_send`.
- Mae `tcp_recv_managed` yn darllen gwybodaeth beit a gario gan digwyddiad parod, pan fo'n angen defnyddio `FIONREAD` a `MSG_PEEK` unwaith i ddilysu, yna'n poeri bloc pool maint lleiaf yn ôl y gwybodaeth; pan fo'r gwybodaeth yn anafal, caiff y bloc pool ei atgyfnerthu ac ail-cysgu.
- Pan gaiff `fs` a `tcp` eu hadael gyda'i gilydd, mae `MacDriver::send_file_fd` a `SendFileDriver::send_file_raw` yn defnyddio `sendfile` i gludo cyfnodau ffeil. Mae'r kernel yn ysgrifennu nifer y beit sydd wedi'u cynyddu hyd yn oed ar `EAGAIN` neu dyaniad signal; mae'r cylch yn cynyddu'r offset ar y sail hon; caiff cais zero-hyd ei ddychwylo'n uniongyrchol cyn y galw.

### Prosesu batch UDP a ECN

Angen adael y nodwedd `udp`.

- Mae `MacDriver` yn gweithredu `UdpDriver`, gan gynnwys gosod sync (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), anfon/darllen pecyn unigol a batch asyncron (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) a lwybr cyflym ganiatâd (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Yr uchafswm batch unigol yw 64 datagram。Mae `recvmsg_x` a `sendmsg_x` yn cael eu parodi drwy `dlsym(RTLD_DEFAULT, ...)` ar gyntaf eu defnyddio ac yn cael eu cysgynnu fesul proses; pan fo symbol yn collwng neu'n dychwelyd `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, caiff pecyn-wr-pecyn gorchwilio at `recvmsg` a `sendmsg`。Gellir gosod `HIO_MAC_UDP_NO_MSG_X` ar gyfer adeiladu gwerthwys i orfodi'r llwybr gorchwilio。
- Mae `MsghdrX` wedi'i ddatgani yn ôl `struct msghdr_x` XNU, mae gwrthdarn cyfnod cynllunio yn ffonio pob newidyn cyfeiriad y `msghdr` cyhoeddus a maint a alinio cyffredinol i'r strwythur hwnnw.
- Mae'r derbynydd yn darllen dosbarth llif pob pecyn drwy `IP_RECVTOS` neu `IPV6_RECVTCLASS`, yn cymryd y ddau bit isaf fel codpwynt ECN; mae `set_tos_ecn` yn ysgrifennu i `IP_TOS` a `IPV6_TCLASS` yn wahanol。
- Mae anfon batch sŵc cysylltiedig yn ddefnyddio `getpeername` i darllen yr ogwydd a'i chymharu pecyn-wr-pecyn; pan na fydd yn cyfateb, caiff `EISCONN` ei hadnabod, i atal `sendmsg_x` rhag anwybyddu'r cyfeiriad targed yn dawel ar y llwybr cysylltiad cyflym.
- Mae `set_gro` yn derbyn y cais ond yn gweithredynghymeri; mae `gso_max_seg` yn dychwelyd 1; mae `udp_send_gso` yn rhoi pob segment fel datagram annibynnol i'r galw batch.

### Sŵc ardal Unix

Angen adael y nodwedd `uds`.

- Mae `MacDriver` yn gweithredu `UdsDriver`, gan darparu `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`。
- Rhaid i'r llwybr fod yn llwybr system ffeil nad yw'n wag: caiff enwau hollweddol gyda'r byt cyntaf NUL eu cymryd, mae NUL mewnol a llwybr gyda NUL terfynol sydd yn fwy na hyd `sun_path` yn gwneud gwall hefyd; wrth godi, caiff `sun_len` ei ysgrifennu, gyda'r hyd yn gorchuddio teulu cyfeiriad, llwybr a NUL terfynol.
- Pan gaiff `uds_bind` `EADDRINUSE`, mae'n ymdrosgynhaws gyda phrofiad datagram at y llwybr hwnnw: dim ond eitemau hen sy'n dal yn ffeil sŵc a'n dychwelyd `ECONNREFUSED` a gaiff eu dileu ac ailgeisio; mae gwrandoeg gweithredol, ffeiliau arferol, cyfeiriadau a gysylltiadau symbolig yn aros fel maent.

### Gweithrediadau ffeil a pool disg

Angen adael y nodwedd `fs`.

- Mae `MacFile` yn darparu `raw_fd`, `AsRawFd` a `Debug`。Caiff y perthnasyn ei gadw fel `Rc<OwnedFd>`, mae gweithrediadau ar y llwybr yn dal eu hatgopau, ac ar ôl cancel future a goll y darpar, caiff y cynhaliwr olaf yn dal ei gau。
- Mae `FsPool` yn cael ei chychwyn gan `MacDriver::fs_pool` wrth anghen. Mae `submit` yn dychwelyd `FsFuture`, mae `submit_batch` yn dychwelyd `Vec<FsFuture<R>>` wedi'i drefnu yn ôl trefn yr fewnod, eu allbwn yn `(FsOutcome, R)`; defnyddir `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` a `worker_qos` ar gyfer gwylio.
- Mae `FsOp` yn darparu `nop`, `callback`, ac adeiladwyr anffurfiannol `read_at`, `write_at` sy'n gofyn i'r alwyr sicrhau bod y perthnasyn a'r cyflenwedd yn goroesi。Pan fo'r future wedi'i golli'n barod, mae flag cancel slot y cylch yn byrhau; mae'r gwarchod a gollir wedi'i osod wrth y slot, ac yn cael ei ryddhau gan y llinell grafft wrth hollt digwyddiad cwblhau。
- Rhwng y grafft a'r llinell waith mae dau gylch un-crefyddwr un-frynedd o 256 slot, pob un o'r ddau gysylltwyn yn cymryd llinell cyflenwedd 128 beit; cyn i'r llinell waith fynd i gysgu a chyn i'r grafft droi'r bell, mae `SeqCst` rhew i'w gyflawn, i atal ailaddasu storio a chwylio ar ARM64 rhag colli'r gadael. Mae'r llinell waith yn dal panic gweithred ac yn cyhoeddi cwblhau gwall, i atal slot y cylch rhag gollwng yn barhau.
- Mae `MacDriver` yn gweithredu `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` ddiofynol, yn ogystal â `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Nid oes `O_DIRECT` ar Darwin, mae `direct_supported` yn dychwelyd gwr, wrth agor caiff cyflenwedd buffer unffurf y perthnasyn ei ddadlaid gyda `F_NOCACHE`; cymryd y awgrymiad hwnn yn achosi i'r agor ffail; mae `no_cache` yn ceisio dadlaid y cyflenwedd yn unig. Mae darllen/anfon arferol yn cael eu rhoi at y llinell waith gyda `pread` a `pwrite` yn wahanol, hyd unwaith heb orrhif i `i32::MAX`; caiff darpar gyda `O_APPEND` ddefnyddio `write`, oherwydd bydd XNU yn gollwng gweithred ychwanegu ar `pwrite`.
- Mae `SyncMode::Data` a `SyncMode::Barrier` yn `file_sync` yn mynd i `F_BARRIERFSYNC`, mae `SyncMode::Full` yn mynd i `F_FULLFSYNC`; pan nad yw'r tom wedi'i gefnogi'n gytunddymau, caiff gorchwilio at `fsync`。Mae `fs_sync_dir` yn agor y cyfeiriad gyda `O_DIRECTORY` ac yn gweithredu `F_FULLFSYNC`。
- Mae `file_alloc` yn defnyddio `F_PREALLOCATE` a `F_PEOFPOSMODE` i wrthod y terfyn targed, yn gofyn am gylchdro yn gyntaf, ar wallgofnodi yn tynnu'r cylchdro ac yn ceisio eto; mae `file_advise` yn defnyddio `F_RDAHEAD` i drefnu darllen cyn-llunio, mae `Advise::DontNeed` yn dychwelyd yn uniongyrchol.

### Adeiladu croes nad yw'n macOS

Ar ddarpar nad yw'n macOS, nid yw modwlau gyrrwr, rhwydwaith ac ffeil yn cael eu cyfansoddi; dim ond `MacError` a `From<MacError> for io::Error` sy'n cael eu chynhesu, ac nid oes modwl `platform` hefyd. Felly gall y gweithle uwch orffen cyfansoddi a chwilio croes-fater ar Linux, Windows ac amgylcheddau eraill.
