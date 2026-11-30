[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Backend macOS i runtime-it hio, i realizuar drejtpërdrejt mbi ndërfacen `kevent64` të `kqueue`, që i ofron rrotullimit me monobërës menaxhim topologjie dhe cilësie shërbimi, ngjallje ndër-tela, kosh i gatishmërisë së soketëve, TCP, UDP, soketë Unix-domain dhe pish i skedarëve me fillim sipas kërkesës.

macOS nuk ka `eventfd` dhe nuk mund të kryesojë dërgim asinkron mbi soketi. `hio_mac` mbart rrotullimin me një numërues `kqueue`, ku dërgimi, mbledhja dhe ngjallja konvergjohen në të njëjtën rrugë; skedarët e rregullt nuk mund të udhëzohen nga `kqueue`, pra dorëzohen te tela e pishit të skedarëve me fillim sipas kërkesës.

## Karakteristikat kryesore

- Cikli i ngjarjeve me një përshkrues të vetëm: dorëzimi, mbledhja dhe zgjimi ndajnë një `kqueue` të vetëm; ndryshimet dërgohen në kernel në tufa nga 128 dhe lexohen përgjigjet `EV_ERROR`, ndërsa kufiri i tufës së ngjarjeve është gjithashtu 128.
- Gatishmëri me aktivizim në skaj: në momentin e parë të adoptimit, ruhen paraprakisht `EVFILT_READ` dhe `EVFILT_WRITE` (`EV_CLEAR`), të cilat dërgohen në grup për regjistrim me `submit_wait` të radhës; në regjim të qëndrueshëm transmetimit/pranimi nuk dërgohet ndryshim; çdo soket lidhet drejtpërdrejt te koshi monobërës `Rc<SockReady>`, rruga e nxehtë pa blloqe.
- Zgjimi ndër-thread: `MacWake` mban një flamur të përbashkët zgjimi dhe një `EVFILT_USER` të regjistruar; kur cikli i synuar është duke u ekzekutuar, ndryshohet vetëm flamuri, ndërsa vetëm kur cikli i synuar fle ose është gati të flejë futet në kernel me `NOTE_TRIGGER`.
- Vendosja e cilësisë së shërbimit: `MacTopo` nxjerr bërthamat e performancës dhe të efikasitetit nga `hw.perflevel*`; gjatë vendosjes cakton klasën e cilësisë së shërbimit të `pthread` dhe shton një sugjerim afiniteti për cache-in Mach.
- Pish i diskut opsional: `FsPool` niset me veprimin e parë të skedarit, tela e punës rezident në bërës të performancës me `QOS_CLASS_USER_INITIATED`, duke shmangur vonesën e ngjalljes ndër-grupe për shpërthime sinkrone; bërësi dhe telat e punës komunikojnë me dy rreze me një prodhues dhe një konsumues, të alinuara në 128 bajta, me qeliza të kufizuara në një rresht koshi (`FsOp` ≤ 48 bajta, `SubJob` dhe `DoneJob` ≤ 64 bajta); kutitë e lira `OpenPath` dhe `IovSet` kthehen në pish për përdorim të përsërritur.
- Destruksion sinkron: `Drop` i `MacFile` dhe `MacSock` liron numëruesit dhe regjistrimet e gatishmërisë drejtpërdrejt përmbarimit `file_drop` / `sock_drop` në telin thirrës, pa ndarë detyra dhe pa varetur nga ekzekuimi i rrotullimit.
- Feta ortogonale veçorish: `net`, `tcp`, `udp`, `uds` dhe `fs` secila kontrollohet nga porta e vet, dhe primitivat përkatëse futen sipas nevojës.

## Kontrolli i veçorive

| Emri i veçorisë | Aktivizon edhe | Aftësitë e reja |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Veçoria parazgjedhore bosh | Asnjë | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Asnjë | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabela e gatishmërisë së soketave |
| `tcp` | `net` | Implementimi i `TcpDriver`, krijimi i lidhjeve me `connectx`, dërgimi dhe marrja e vektorizuar, marrja e menaxhuar e paketave sipas indikacionit të `kevent64_s::data` |
| `udp` | `net` | Implementimi i `UdpDriver`, dërgimi dhe marrja në grupe prej 64 paketash, dërgimi dhe marrja me ECN, verifikimi i destinacionit të soketave të lidhur |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver`（transferim atomik i disa dorezave me `SCM_RIGHTS`） |
| `fs` | Asnjë | `MacFile`, `FsOp`, `FsPool`, kompleti i plotë i operacioneve asinkrone me skedarë, si dhe `FsExtDriver`, `FsBulkDirDriver`（`getattrlistbulk`） |
| `watch` | Asnjë | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/tuba）dhe `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm` | Asnjë | `ShmDriver` dhe `MacShm`（`shm_open` + `mmap`） |
| `proc` | Asnjë | `ProcSpawnDriver`（trashëgimi i listës së bardhë me `posix_spawnp`, `Suspend`/`Resume`/`Kill`） |
| `tty` | Asnjë | `TtyDriver` dhe `MacRawGuard` |
| `signal` | Asnjë | `SignalDriver` dhe `MacSignal`（`EVFILT_SIGNAL`） |

Kur `fs` dhe `tcp` aktivizohen njëkohësisht, `MacDriver` implementon gjithashtu `SendFileDriver`, i cili dërgon intervale skedarësh në socket përmes `sendfile` të Darwin.

## Struktura e skedarëve

- `src/lib.rs`: organizimi i moduleve, kontrolli i veçorive dhe eksportet publike të rrënjës së crate.
- `src/error.rs`: `MacError` dhe konvertimi në `io::Error`.
- `src/topo.rs`: analizimi i topologjisë dhe vendosja e cilësisë së shërbimit nga `MacTopo`, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: flamuri i përbashkët i zgjimit dhe implementimi i zgjimit me `EVFILT_USER` i `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` dhe cikli i ngjarjeve `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, kodimi i adresave të socket-eve dhe pritja e gatishmërisë.
- `src/tcp.rs`: `TcpDriver`, lidhja me `connectx`, marrja/dërgimi vektorial, marrja e menaxhuar e paketave dhe `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, përpunimi në tufa me `recvmsg_x`/`sendmsg_x` dhe rikthimi paketë-për-paketë.
- `src/uds.rs`: `UdsDriver`, kodimi i adresave të domenit Unix dhe riciklimi i rrugëve të vjetruara.
- `src/fs_pool.rs`: `FsPool`, unaza njëprodhues-njëkonsumator, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` dhe `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstrim i zgjimit ndër-thread, kullimit ndihmës, dorëzimit të përkohshëm dhe riciklimit në kohën e papunë.

## Përdorimi dhe ndërfaqja

Shembulli i plotë i ekzekutueshëm më poshtë përputhet me `examples/wake_cancel.rs`:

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

### Driveri bazë dhe zgjimi ndër-thread

- `MacPlatform` implementon `Platform`; `probe_topo` kthen `MacTopo`; `new_driver` krijon një `Rc<MacDriver>` të lidhur me thread-in aktual dhe një `MacWake` që mund të kalohet ndër-thread. `MacDriver::new` mund të përdoret në të njëjtën mënyrë.
- `MacDriver` implementon `IoDriver` dhe ofron `flush_submit`, `submit_wait`, `reclaim_idle` dhe `local_wake`. `submit_wait(None)` pret derisa të përfundojë, të zgjidhet ose të marrë sinjal; `Some(d)` kufizon kohëzgjatjen e pritjes; timeout-et mbi `i32::MAX` sekonda prihen.
- `MacDriver` ka gjithashtu `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` dhe `register_aux_drain`. Pas aktivizimit të `net` ofron `ready_live_cnt` dhe `ready_seg_cnt`; pas aktivizimit të `fs` ofron `fs_pool_started` dhe `fs_pool`.
- `AuxDrain::drain` kthen numrin e artikujve të përpunuar në këtë raund. `submit_wait` kullon burimet e regjistruara një herë përpara gjumit dhe një herë pas kthimit, kështu që artikujt e futur nga thread-i i bërthamës nuk kanë nevojë të presin kohëmatësin, ndërsa artikujt e futur nga thread-et e tjerë mbërrijnë bashkë me zgjimin.
- `MacWake` implementon `RemoteWake`; `wake` mund të thirret nga çdo thread. Pas mbylljes së dorezës, thirrja bëhet veprim bosh; kur cikli i synuar është duke u ekzekutuar, vendoset vetëm flamuri i përbashkët, ndërsa `EVFILT_USER` aktivizohet vetëm kur cikli i synuar është i papunë.

### Zbulimi i topologjisë dhe ora

- `MacTopo` implementon `Topology`, lexon `hw.nperflevels` si dhe `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, e shënon nivelin zero si bërthama performance dhe të tjerët si bërthama efikase; kur kjo pemë mungon, rikthehet në `hw.logicalcpu`, `hw.ncpu` dhe `hw.physicalcpu`.
- `pin_current` cakton `QOS_CLASS_USER_INTERACTIVE` ose `QOS_CLASS_UTILITY` sipas llojit të bërthamës dhe shkruan etiketën e afinitetit të cache-së me `thread_affinity_policy`; `pin_verify` lexon politikën e afinitetit dhe, kur kerneli nuk e mbështet kërkimin, kalon në sugjerimin e cilësisë së shërbimit të këtij thread-i.
- `MacClock` implementon `Clock`; `now_ns` dhe `mono_now_ns` të dy lexojnë `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Kjo orë sigurohet nga commpage, marrja e mostrës nuk hyn në thirrje sistemi dhe mbetet monotone gjatë jetës së procesit.
- Moduli `platform` ekziston vetëm në ndërtimet për macOS; `IS_NATIVE` është gjithmonë i vërtetë.

### Socket-et e përgjithshme dhe buferat

Kërkohet aktivizimi i veçorisë `net`.

- `UnboundSock` mbështjell një përshkrues që nuk i përket ende një cikli, implementon `AsRawFd` dhe `AsFd`, lejon shikimin e familjes së protokollit dhe llojit me `domain` e `sock_type`, dhe mund të migrohet sipas vlerës midis bërthamave.
- `MacSock` është një socket i adoptuar tashmë nga cikli; ofron `raw_fd`, `domain`, `sock_type` dhe `AsRawFd`. Ky lloj nuk mund të kalojë ndër-thread dhe në shkatërrim kthen slotin e gatishmërisë.
- `MacBufPool` ofron `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` dhe `mapped_byte_cnt`; `MacManagedBuf` ofron `len`, `cap`, `is_empty`, `class`, `as_slice` dhe implementon `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` dhe `SetLen`.
- `MacDriver` implementon `NetDriver`, ofron `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` dhe `sock_drop` të parazgjedhur. Numëruesit e rinj veshen uniformisht si jo-blokuar, `FD_CLOEXEC` dhe `SO_NOSIGPIPE`, dhe sipas `SockCfg` aplikohen përdorimi i përsërritur i adresave, `TCP_NODELAY`, buferë transmetimi/pranimi dhe `IPV6_V6ONLY`.
- Kodimi i adresës shkruan `sin_len` ose `sin6_len`; gjatë dekodimit, fillimisht verifikohet që gjatësia është e mjaftueshme për të mbuluar familjen e adresës dhe variantin përkatës, pastaj lexohen fushat.

### Transporti TCP dhe dërgimi i skedarëve

- Pas aktivizimit të veçorisë `tcp`, `MacDriver` implementon `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dhe `tcp_shutdown`.
- `tcp_connect_with` thërret me përparësi `connectx` dhe dërgon paketën e parë bashkë me SYN; kur kerneli e refuzon këtë thirrje, rikthehet në `connect` të zakonshëm plus dërgim. Pas përfundimit të lidhjes asinkrone, suksesi dhe refuzimi dallohen me `SO_ERROR`.
- Marrja/dërgimi vektorial përdor `readv` dhe `writev`; deri në 16 `iovec` vendosen në stack, mbi këtë numër zhvendosen në heap dhe kufizohen nga `IOV_MAX`. `tcp_send_zc` në Darwin nuk ka rrugë zero-copy dhe sillet njësoj si `tcp_send`.
- `tcp_recv_managed` lexon sugjerimin e bajteve të sjellë nga ngjarja e gatishmërisë, kur është e nevojshme e riverifikon me `FIONREAD` dhe një `MSG_PEEK`, pastaj huazon bllokun më të vogël të pool-it sipas sugjerimit; nëse sugjerimi nuk përmbushet, kthen bllokun e pool-it dhe fle përsëri.
- Kur `fs` dhe `tcp` aktivizohen njëkohësisht, `MacDriver::send_file_fd` dhe `SendFileDriver::send_file_raw` përdorin `sendfile` për të transportuar intervale skedarësh. Kerneli shkruan gjithashtu numrin e bajteve të përparuara edhe në rast `EAGAIN` ose ndërprerjeje nga sinjal, dhe cikli e përdor këtë për të avancuar offset-in; kërkesat me gjatësi zero kthehen menjëherë përpara thirrjes.

### Përpunimi në tufa i UDP-së dhe ECN

Kërkohet aktivizimi i veçorisë `udp`.

- `MacDriver` implementon `UdpDriver`, duke përfshirë konfigurimin sinkron (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), marrjen/dërgimin asinkron të një pakete të vetme dhe në tufa (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) dhe rrugët e shpejta jo-bllokuese (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Kufiri i një tufe është 64 datagrame. `recvmsg_x` dhe `sendmsg_x` zgjidhen me `dlsym(RTLD_DEFAULT, ...)` në përdorimin e parë dhe ruhen në cache për procesin; kur simboli mungon ose kthen `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, rikthehen në `recvmsg` dhe `sendmsg` për çdo paketë veç e veç. Në ndërtimet e debug-ut, caktimi i `HIO_MAC_UDP_NO_MSG_X` detyron përdorimin e rrugës së rikthimit.
- `MsghdrX` deklarohet sipas `struct msghdr_x` të XNU; pohimet në kohën e kompilimit fiksojnë në atë strukturë offset-in e çdo fushe të `msghdr`-it publik, si dhe madhësinë dhe rreshtimin e përgjithshëm.
- Ana marrëse lexon klasën e trafikut për çdo paketë përmes `IP_RECVTOS` ose `IPV6_RECVTCLASS` dhe merr dy bitët më të ulët si kodpikën ECN; `set_tos_ecn` shkruan përkatësisht në `IP_TOS` dhe `IPV6_TCLASS`.
- Dërgimi në tufa për socket-et e lidhura fillimisht lexon palën tjetër me `getpeername` dhe e krahason për çdo paketë; në rast mospërputhjeje raportohet `EISCONN`, për të shmangur që `sendmsg_x` të injorojë në heshtje adresën e destinacionit në rrugën e shpejtë të lidhjes.
- `set_gro` e pranon kërkesën por nuk kryen bashkim; `gso_max_seg` kthen 1; `udp_send_gso` i dorëzon thirrjes në tufa çdo segment si datagram të pavarur.

### Socket-et e domenit Unix

Kërkohet aktivizimi i veçorisë `uds`.

- `MacDriver` implementon `UdsDriver` dhe ofron `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dhe `uds_shutdown`.
- Rruga duhet të jetë një rrugë e skedarëve jo boshe: emrat abstraktë që fillojnë me bajtin NUL refuzohen, dhe NUL-et e brendshme si dhe rrugët që bashkë me NUL-in përfundimtar nuk futen në gjatësinë e `sun_path` raportojnë gjithashtu gabim; gjatë kodimit shkruhet `sun_len`, ku gjatësia mbulon familjen e adresës, rrugën dhe NUL-in përfundimtar.
- Kur `uds_bind` haset `EADDRINUSE`, fillimisht lidhet me atë rrugë përmes një sonde datagrame: vetëm hyrjet e vjetruara që janë ende skedarë socket-i dhe kthejnë `ECONNREFUSED` fshihen dhe provohen përsëri; dëgjuesit aktivë, skedarët e rregullt, drejtoritë dhe lidhjet simbolike mbeten të pandryshuar.

### Operacionet e skedarëve dhe pool-i i diskut

Kërkohet aktivizimi i veçorisë `fs`.

- `MacFile` ofron `raw_fd`, `AsRawFd` dhe `Debug`. Përshkruesi ruhet si `Rc<OwnedFd>`; operacionet në fluturim mbajnë klonat e tyre, dhe pas anulimit të future-it dhe hedhjes së dorezës, përshkruesi mbyllet ende nga mbajtësi i fundit.
- `FsPool` niset sipas kërkesës nga `MacDriver::fs_pool`. `submit` kthen `FsFuture`, `submit_batch` kthen `Vec<FsFuture<R>>` të renditur sipas rendit të hyrjes, ku daljet janë të gjitha `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` dhe `worker_qos` përdoren për vëzhgim.
- `FsOp` ofron `nop`, `callback`, si dhe konstruktorët e pasigurt `read_at`, `write_at`, të cilët kërkojnë që thirrësi të garantojë që përshkruesi dhe buferi të mbeten të gjallë. Kur future hidhet para kohe, shkurtohet sipas flamurit të anulimit të slotit të unazës; ngarkesa e braktisur qëndron pranë slotit dhe lirohet nga thread-i i bërthamës kur kullohen ngjarjet e përfundimit.
- Midis thread-it të bërthamës dhe thread-it punues ka dy unaza njëprodhues-njëkonsumator me 256 slot-e, ku secili nga dy indekset zë një rresht cache prej 128 bajtësh; thread-i punues ekzekuton një barrierë `SeqCst` përpara se të flejë, dhe thread-i i bërthamës përpara se të trokasë, për të shmangur humbjen e zgjimit nga rirenditja e ruajtjeve dhe ngarkesave në ARM64. Thread-i punues kap panic-et e operacioneve dhe publikon përfundimin me gabim, për të shmangur humbjen e përhershme të një sloti të unazës.
- `MacDriver` implementon `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` të parazgjedhur, si dhe `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nuk ka `O_DIRECT`; `direct_supported` kthen të vërtetë, gjatë hapjes me `F_NOCACHE` fiket cache-i i unifikuar i buferit për atë përshkrues, dhe refuzimi i këtij sugjerimi e bën hapjen të dështojë; `no_cache` vetëm përpiqet të fikë cache-in. Leximi dhe shkrimi i zakonshëm i dorëzohen thread-it punues përkatësisht me `pread` dhe `pwrite`, me gjatësi të vetme jo më shumë se `i32::MAX`; dorezat me `O_APPEND` përdorin `write`, sepse XNU e hedh semantikën e shtimit në `pwrite`.
- `SyncMode::Data` dhe `SyncMode::Barrier` të `file_sync` përdorin `F_BARRIERFSYNC`, ndërsa `SyncMode::Full` përdor `F_FULLFSYNC`; kur volumi nuk e mbështet komandën përkatëse, rikthehet në `fsync`. `fs_sync_dir` hap drejtorinë me `O_DIRECTORY` dhe pastaj ekzekuton `F_FULLFSYNC`.
- `file_alloc` përdor `F_PREALLOCATE` dhe `F_PEOFPOSMODE` për të rezervuar deri në fundin e objektivit; fillimisht kërkon vazhdimësi dhe, pas dështimit, heq kërkesën për vazhdimësi dhe provon përsëri; `file_advise` ndez ose fik leximin përpara sekuencial me `F_RDAHEAD`, ndërsa `Advise::DontNeed` kthehet menjëherë.

### Ndërtimi i kryqëzuar për jo-macOS

Për objektivat jo-macOS nuk kompilohen modulet e drajverit, rrjetit dhe skedarëve; eksportohen vetëm `MacError` dhe `From<MacError> for io::Error`, dhe moduli `platform` nuk ekziston. Kështu, workspace-i i sipërm mund të kryejë kompilim dhe kontroll ndër-platformë në mjedise si Linux, Windows, etj.
