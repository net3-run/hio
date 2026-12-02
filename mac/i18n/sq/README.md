# hio_mac

Backend-i macOS për kohën ekzekutuese hio, i implementuar drejtë mbi ndërfaqen `kevent64` të `kqueue`, ofron menaxhimin e topologjisë dhe cilësisë së shërbimit, zbudhjen ndër-fila, keshin e gati-së së soketave, TCP, UDP, soketa të domain-it Unix dhe një grup skedarësh që niset sipas kërkesës.

macOS nuk ka `eventfd`, dhe nuk mund të nisin dërgim asinkron për soketa. `hio_mac` mban ciklin me një deskriptor `kqueue`; dërgimi, mbledhja dhe zbudhja konvergojnë në të njëjtën rrugë; skedarët e zakonshëm nuk mund të shtyhen nga `kqueue`, prandaj dorëzohen në filat e grupit të skedarëve që niset sipas kërkesës.

## Karakteristikat kryesore

- Cikli i ngjarjeve me një përshkrues të vetëm: dorëzimi, mbledhja dhe zgjimi ndajnë një `kqueue` të vetëm; ndryshimet dërgohen në kernel në tufa nga 128 dhe lexohen përgjigjet `EV_ERROR`, ndërsa kufiri i tufës së ngjarjeve është gjithashtu 128.
- Aktivizim me kufi: Në përshpirtjen e parë, `EVFILT_READ` dhe `EVFILT_WRITE` (`EV_CLEAR`) depózitohen përkohësisht dhe regjistrohen me dërgim të grupuar me ciklin tjetër të `submit_wait`; në gjendjen e përhershme, as dërgimi as marrja nuk dërgojnë më ndryshime; kapsulimi i dorës përdor `hio_reactor::Sock` të motorit të përbashkët, i lidhur drejtpërdrejt me keshin një-bërthamë `Rc<SockReady>`, rruga e nxehtë pa shtresë. Pas dërgimit me sukses, sipas parafisë së konsumuar shuhet drejtpërdrejt `set_registered(true)`, nuk zbarkohet më `udata` as nuk kërkohet tabelë; shpenjtura e shenjës së filtrit të çiftuar nuk varet nga gjatësia e ndryshimit; parafia e konsumuar shtyhet nga kursori `change_head`, koka nuk shtyhet më. Kur parafia pritet në mes të një çifti, çifti mbetet në pritje dhe vetëm zbritet numri i konsumuar; lirimi i një soketi vetëm i vë shenjën e varrit ndryshimeve të tij dhe e heq elementin përkatës të pritjes, koka kompresohet një herë me dërgimin tjetër, indekset e tjerë nuk rirregjistrohen më për çdo soket.
- Lirim me vonesë i pjesës: Kur cikli që ka marrë një deskriptor mbyllet, elementet e lirimit grutohen sipas ciklit përkatës; çdo cikël merr vetëm grupin e vet, elementet e lira të cikleve të tjera nuk përfshihen në skanim, grupet e cikleve të paekzistuesve lirohen nga ky fil para se bërthama të mbarojë.
- Përshtatje e faqes bazë dhe përputhjes: Bufferi i grupuar i `getattrlistbulk` rrumbullakohet lart sipas `hio_buf::page_byte()`; informacioni i vëllimit kthehet te faqa bazë kur `statfs` nuk raporton madhësinë e bllokut; intervali `F_PREALLOCATE` rrumbullakohet jashtë sipas `hio_buf::io_align()` (faqe bazë jo më e vogël se 4 KiB), nuk më traktohen 4 KiB si madhësia e faqes për Apple Silicon.
- Zgjimi ndër-thread: `MacWake` mban një flamur të përbashkët zgjimi dhe një `EVFILT_USER` të regjistruar; kur cikli i synuar është duke u ekzekutuar, ndryshohet vetëm flamuri, ndërsa vetëm kur cikli i synuar fle ose është gati të flejë futet në kernel me `NOTE_TRIGGER`.
- Vendosja e cilësisë së shërbimit: `MacTopo` zbarkon bërthamat e performancës dhe bërthamat e efikasitetit nga `hw.perflevel*`, gjatë vendosjes vë klasën e cilësisë së shërbimit të `pthread` dhe shton sugjerim afiniteti keshi Mach; cikli i ngjarjeve merr `QOS_CLASS_USER_INTERACTIVE`, filat e bllokuara të punëtorëve mund të marrin `QOS_CLASS_UTILITY` përmes `background_worker_init`, kur bërthama e refuzon mbetet vetëm klasa e trashëguar; klasa e punëtorëve të grupit të diskut zbarkohet nga `hio_fsblock` vetë.
- Grup diskut opsional: `hio_fsblock::FsPool` niset me operacionin e parë të skedarit, filat e punëtorëve rrinë në bërthamat e performancës me `QOS_CLASS_USER_INITIATED`, duke shmangur shpenzimin e vonesës së zbudhjes ndër-klaster për rritjen sinkrone; bërthama dhe filat e punëtorëve komunikojnë përmes dy unazash me prodhues të vetëm konsumues të vetëm të përputhura 128-byte, vendet e unazës kufizohen në një rresht keshi (`FsOp` ≤ 48 byte, `SubJob` dhe `DoneJob` ≤ 64 byte), kutitë `OpenPath` dhe `IovSet` të lira kthehen në grup për ripërdorim.
- Destruksion sinkron: `Drop` i `MacFile` dhe `MacSock` liron numëruesit dhe regjistrimet e gatishmërisë drejtpërdrejt përmbarimit `file_drop` / `sock_drop` në telin thirrës, pa ndarë detyra dhe pa varetur nga ekzekuimi i rrotullimit.
- Feta ortogonale veçorish: `net`, `tcp`, `udp`, `uds` dhe `fs` secila kontrollohet nga porta e vet, dhe primitivat përkatëse futen sipas nevojës.

## Kontrolli i veçorive

| Emri i veçorisë | Aktivizon edhe | Aftësitë e reja |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Karakteristika e gjymtë e bosh | Pa       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Pa       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabelë e përbashkët gati-së së `hio_reactor`                    |
| `tcp` | `net` | Implementimi i `TcpDriver`, krijimi i lidhjeve me `connectx`, dërgimi dhe marrja e vektorizuar, marrja e menaxhuar e paketave sipas indikacionit të `kevent64_s::data` |
| `udp` | `net` | Implementimi i `UdpDriver`, dërgimi dhe marrja në grupe prej 64 paketash, dërgimi dhe marrja me ECN, verifikimi i destinacionit të soketave të lidhur |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver`（transferim atomik i disa dorezave me `SCM_RIGHTS`） |
| `fs`       | Pa       | `MacFile`, `FsOp`/`FsPool` të `hio_fsblock`, i gjithë skedarët asinkronë dhe `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Asnjë | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/tuba）dhe `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm` | Asnjë | `ShmDriver` dhe `MacShm`（`shm_open` + `mmap`） |
| `proc` | Asnjë | `ProcSpawnDriver`（trashëgimi i listës së bardhë me `posix_spawnp`, `Suspend`/`Resume`/`Kill`） |
| `tty` | Asnjë | `TtyDriver` dhe `MacRawGuard` |
| `signal` | Asnjë | `SignalDriver` dhe `MacSignal`（`EVFILT_SIGNAL`） |

Kur `fs` dhe `tcp` aktivizohen njëkohësisht, `MacDriver` implementon gjithashtu `SendFileDriver`, i cili dërgon intervale skedarësh në socket përmes `sendfile` të Darwin.

## Struktura e skedarëve

- `src/lib.rs`: organizimi i moduleve, kontrolli i veçorive dhe eksportet publike të rrënjës së crate.
- `src/tune.rs`: Përcjellje e pastër pa varësi platforme: mapimi i klasave të cilësisë së shërbimit, rrumbullakosja e kohës së pritjes sipas tikut, rrumbullakosja e intervalit `io_align` dhe rikthimi i zbarkimit, mund të provohet me test unitar në host jo-Darwin.
- `src/topo.rs`: Zbarkimi i topologjisë `MacTopo` dhe vendosja e cilësisë së shërbimit, zbarkimi i faqes bazë dhe i baterisë së ulët, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: flamuri i përbashkët i zgjimit dhe implementimi i zgjimit me `EVFILT_USER` i `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` dhe cikli i ngjarjeve `kevent64`, gjendja e përbashkët e gati-së `ReactorInner`; lista e depózituar përdor kursorin `change_head` dhe shenjat e varrit për të eliminuar zhvendosjen e çdo soketi, regjistrimi i zbrazjes shtesë ripërdor `hio_posix::aux`.
- `src/watch.rs`: Implementimi i `WatchDriver` për skanimin e drektorive, daljen e proceseve dhe monitorimin e deskriptorëve të lirë; tabela e vendeve ripërdor `hio_slab::GenSlab`, faleta e monitorimit mban bitet e lartë të shenjës së watch.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, implementimi i `ReactorHost`, si dhe transferimi i `NetDriver` / `NetStdDriver` te motori i përbashkët.
- `src/tcp.rs`: Transferimi i `TcpDriver`, lidhja `connectx`, dërgimi i shpërndarë `sendfile` dhe `writev` i `StreamVecHost`.
- `src/udp.rs`: Transferimi i `UdpDriver` dhe përpunimi i grupuar `recvmsg_x`/`sendmsg_x` i `UdpBatchHost` dhe rikthimi paketë-paketë.
- `src/uds.rs`: Transferimi i `UdsDriver`; adresa e domain-it Unix, lidhja dhe rikuperimi i rrugëve të vjetra ofrohen nga motori i përbashkët dhe `hio_posix::uds`.
- `src/fs.rs`: Dorë e paqartë `MacFile`, lidhja e `FsBlockHost`, transferimi i `FsDriver` dhe `SendFileDriver`; `file_alloc` rrumbullakos intervalin sipas `io_align` para se t'i dorëzohet grupit të diskut, grupi i diskut dhe operacionet e përgjithshme të skedarëve vijnë nga `hio_fsblock`, ndihmësit POSIX të skedarëve vijnë nga `hio_posix`.
- `src/fs_bulk.rs`: Skanimi i grupuar `getattrlistbulk` dhe leximi i informacionit të vëllimit për `FsBulkDirDriver`; bufferi i grupuar rrumbullakohet lart sipas faqes bazë.
- `src/mount.rs`: Snapshots dhe bashkim i dallimeve të tabelës së montimeve `EVFILT_FS` + `getfsstat` (ripërdor `hio_trait::diff_mount_li`, ndryshimet e mbetjeve dhe kapacitetit total nuk llogariten si rimontim); vendet e dorës ripërdorin `hio_slab::GenSlab`, kur madhësia e bllokut të vëllimit mungon kthehet te `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: demonstrim i zgjimit ndër-thread, kullimit ndihmës, dorëzimit të përkohshëm dhe riciklimit në kohën e papunë.

## Përdorimi dhe ndërfaqja

Shembulli i plotë i ekzekutueshëm më poshtë përputhet me `examples/wake_cancel.rs`:

```rust
//! Zbudhja ndër-fila, zbrazja shtesë dhe dërgimi i depózituar mbi një cikel të vetëm ngjarjesh macOS.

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

  /// Koha e lejuar që dërguesi të funksionojë.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervali midis dy zbudhjeve të dërguesit.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Kufiri i shkurtër i pritjes për të mbaruar demonstrimin.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Numri i elementeve që prodhuesi shton me çdo zbudhje.
  const ITEM_CNT: usize = 3;

  /// Burimet shtesë që cikli i zbraz para dhe pas çdo pritjeje.
  struct DrainHook {
    /// Numri i elementeve që prodhuesi i ka shtuar por cikli nuk i ka liruara ende.
    pending: Arc<AtomicUsize>,
    /// Numri i elementeve që ky hook i liron gjatë ciklit të jetës së cikelit.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Ekzekuton demonstrimin.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS nuk mund të fiksoj ID e filat, gjatë vendosjes kërkohet klasa e cilësisë së shërbimit e bërthamës së zgjedhur,
    // dhe shtohet sugjerim afiniteti keshi Mach af saj.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Cikli mban vetëm një referencë të dobët, burimi i mbledh vetë ciklin e jetës së tij.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Filat e zakonshëm të sistemit operativ nuk mbajnë ciklin, prandaj vetëm rritin numrin e zbudhjeve,
    // dhe shtojnë punë për zbrazjen shtesë.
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
    // Zbudhjet që mbërrijnë para se cikli të rikthehet në prazësi, vetëm bëjnë ciklin tjetër skanim pa bllokim pa ngjarje bërthame,
    // prandaj dërguesi vazhdon të zbudojë derisa të mbledhet me të vërtetë një ngjarje zbudhjeje.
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

    // Ndërtimi bazë nuk depóziton asnjë ndryshim bërthame, prandaj përlauja nuk dorëzon asgjë.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Pritja me kufi kthehet pas skadimit të kohës së pritur edhe nëse nuk ka përfundim.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Përmbledhja e prazës liron buferët e lënë nga rritja e zbrazur.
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

- `MacPlatform` implementon `Platform`, `probe_topo` kthen `MacTopo`, `new_driver` krijon `Rc<MacDriver>` të lidhur me filat e tanishme dhe `MacWake` të transferueshme ndër-fila, dhe përpiqet të vërë filatin e tanishëm në `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` është ekuivalente dhe funksionale; `new_with_tick` merr direkt tikun e pritjes.
- `MacDriver` implementon `IoDriver`, ofron `flush_submit`, `submit_wait`, `reclaim_idle` dhe `local_wake`. `submit_wait(None)` pret deri në përfundim, zbudhje ose sinjal, `Some(d)` kufizon kohën e pritjes; pas vendosjes së tikut, pritja jo-zero rrumbullakohet lart te ai tiki, pa tiki të vendosur ose pritje zero mban kohën origjinale, kohëzgjatjet mbi `i32::MAX` sekonda priten.
- `MacDriver` ka gjithashtu `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` dhe `register_aux_drain`. Pas aktivizimit të `net` ofron `ready_live_cnt`, `ready_seg_cnt`; pas aktivizimit të `fs` ofron `fs_pool_started` dhe `fs_pool`.
- `AuxDrain::drain` kthen numrin e artikujve të përpunuar në këtë raund. `submit_wait` kullon burimet e regjistruara një herë përpara gjumit dhe një herë pas kthimit, kështu që artikujt e futur nga thread-i i bërthamës nuk kanë nevojë të presin kohëmatësin, ndërsa artikujt e futur nga thread-et e tjerë mbërrijnë bashkë me zgjimin.
- `MacWake` implementon `RemoteWake`; `wake` mund të thirret nga çdo thread. Pas mbylljes së dorezës, thirrja bëhet veprim bosh; kur cikli i synuar është duke u ekzekutuar, vendoset vetëm flamuri i përbashkët, ndërsa `EVFILT_USER` aktivizohet vetëm kur cikli i synuar është i papunë.

### Zbulimi i topologjisë dhe ora

- `MacTopo` implementon `Topology`, lexon `hw.nperflevels` si dhe `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, e shënon nivelin zero si bërthama performance dhe të tjerët si bërthama efikase; kur kjo pemë mungon, rikthehet në `hw.logicalcpu`, `hw.ncpu` dhe `hw.physicalcpu`.
- `pin_current` cakton `QOS_CLASS_USER_INTERACTIVE` ose `QOS_CLASS_UTILITY` sipas llojit të bërthamës dhe shkruan etiketën e afinitetit të cache-së me `thread_affinity_policy`; `pin_verify` lexon politikën e afinitetit dhe, kur kerneli nuk e mbështet kërkimin, kalon në sugjerimin e cilësisë së shërbimit të këtij thread-i.
- `probe_page_byte` lexon prioritarisht `hw.pagesize`, në dështim kthen te `hio_buf::page_byte()`, pastaj 4 KiB; `probe_low_power` lexon vetëm `HIO_LOW_POWER`, në mungesë ose `0` atëherë `false`, nuk aktivizon polling me punë nga dështimi i zbarkimit.
- `profile_env` kombinon faqen bazë, baterinë e ulët dhe parapakimin në `ProfileEnv`; macOS nuk ka NUMA dhe cgroup, të dy mbeten të çaktivuara.
- `background_worker_init` mund të dorëzohet direkt te `hio_exec::BlockingCfg::with_worker_init`; kur krijohet `MacDriver`, me të njëjtën primitiv vë filatin e tanishëm në klasën interactive. Të dy përdorin `pthread_set_qos_class_np` për të vërë filatin e tanishëm, në dështim mbetet vetëm klasa e trashëguar.
- `MacClock` implementon `Clock`; `now_ns` dhe `mono_now_ns` të dy lexojnë `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Kjo orë sigurohet nga commpage, marrja e mostrës nuk hyn në thirrje sistemi dhe mbetet monotone gjatë jetës së procesit.
- Moduli `platform` ekziston vetëm në ndërtimet për macOS; `IS_NATIVE` është gjithmonë i vërtetë.

### Nivel i përshtatur me hardware-in

- Madhësia e faqes mbasehet te `hw.pagesize`, `io_align` merr `max(4 KiB, page_byte)`; faqet 16 KiB të Apple Silicon kështu kufizojnë njëkohësisht buferët e I/O direkte dhe intervalin e parakërcimit.
- Cikli i ngjarjeve në mënyrë të parapërdorur ruan pritjen e saktë të thirrësit; kur `new_with_tick` përfiton tiki jo-zero, koha e pritjes me kufi rrumbullakohet lart te ai tiki, pritja zero bën vetëm një skanim pa bllokim.
- Bërthamat P/E përcillen nga `hw.perflevel*`, në mungesë të gjitha kthehen te bërthamat e performancës; cikli i ngjarjeve merr klasën interactive, filat e bllokuara mund të vendosin klasën e mjeteve, vendosja mund të dështojë me siguri gjatë ekzekutimit, filat që kanë bërthamë të lidhur mbajnë klasën e bërthamës së tyre.
- Bateria e ulët shpallet nga nismëtarit përmes `HIO_LOW_POWER` (jo-bosh dhe jo `0` aktivizon); kur vëhet, koha ekzekutuese detyron `Interrupt` dhe çaktivizon NAPI, backend-i macOS nuk zgjedh vetë gjendjen e baterisë.

### Socket-et e përgjithshme dhe buferat

Kërkohet aktivizimi i veçorisë `net`.

- `UnboundSock` mbështjell një përshkrues që nuk i përket ende një cikli, implementon `AsRawFd` dhe `AsFd`, lejon shikimin e familjes së protokollit dhe llojit me `domain` e `sock_type`, dhe mund të migrohet sipas vlerës midis bërthamave.
- `MacSock` është një socket i adoptuar tashmë nga cikli; ofron `raw_fd`, `domain`, `sock_type` dhe `AsRawFd`. Ky lloj nuk mund të kalojë ndër-thread dhe në shkatërrim kthen slotin e gatishmërisë.
- `MacBufPool` dhe `MacManagedBuf` janë aliaset e tipeve të `hio_buf::ManagedBufPool` dhe `ManagedBuf`, të përbashkëta me backend-et e tjera. Grupi ofron `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` dhe `mapped_byte_cnt`; bufferi ofron `len`, `cap`, `is_empty`, `class`, `as_slice` dhe implementon `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` dhe `SetLen`.
- `MacDriver` implementon `NetDriver`, ofron `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` dhe `sock_drop` të parazgjedhur. Numëruesit e rinj veshen uniformisht si jo-blokuar, `FD_CLOEXEC` dhe `SO_NOSIGPIPE`, dhe sipas `SockCfg` aplikohen përdorimi i përsërritur i adresave, `TCP_NODELAY`, buferë transmetimi/pranimi dhe `IPV6_V6ONLY`.
- Kodimi i adresës shkruan `sin_len` ose `sin6_len`; gjatë dekodimit, fillimisht verifikohet që gjatësia është e mjaftueshme për të mbuluar familjen e adresës dhe variantin përkatës, pastaj lexohen fushat.

### Transporti TCP dhe dërgimi i skedarëve

- Pas aktivizimit të veçorisë `tcp`, `MacDriver` implementon `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dhe `tcp_shutdown`.
- `tcp_connect_with` thërret me përparësi `connectx` dhe dërgon paketën e parë bashkë me SYN; kur kerneli e refuzon këtë thirrje, rikthehet në `connect` të zakonshëm plus dërgim. Pas përfundimit të lidhjes asinkrone, suksesi dhe refuzimi dallohen me `SO_ERROR`.
- Marrja/dërgimi vektorial përdor `readv` dhe `writev`; deri në 16 `iovec` vendosen në stack, mbi këtë numër zhvendosen në heap dhe kufizohen nga `IOV_MAX`. `tcp_send_zc` në Darwin nuk ka rrugë zero-copy dhe sillet njësoj si `tcp_send`.
- `tcp_recv_managed` lexon sugjerimin e bajteve të sjellë nga ngjarja e gatishmërisë, kur është e nevojshme e riverifikon me `FIONREAD` dhe një `MSG_PEEK`, pastaj huazon bllokun më të vogël të pool-it sipas sugjerimit; nëse sugjerimi nuk përmbushet, kthen bllokun e pool-it dhe fle përsëri.
- Kur `fs` dhe `tcp` janë aktivizuar njëkohësisht, `MacDriver::send_file_fd` dhe `SendFileDriver::send_file_raw` përdorin `sendfile` për të lëvizur intervalin e skedarit. Bërthama, edhe në `EAGAIN` ose ndërpretje sinjali, shkruan numrin e byte-eve të avancuara, cikli sipas kësaj avancon zhvendosjen; kërkesa zero-gjatësi kthehet direkt para thirrjes, soketi jo-stream raporton `InvalidInput`.

### Përpunimi në tufa i UDP-së dhe ECN

Kërkohet aktivizimi i veçorisë `udp`.

- `MacDriver` implementon `UdpDriver`, duke përfshirë konfigurimin sinkron (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), marrjen/dërgimin asinkron të një pakete të vetme dhe në tufa (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) dhe rrugët e shpejta jo-bllokuese (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Kufiri i një grupi është 64 paketa. `recvmsg_x` dhe `sendmsg_x` zbarkohen me `dlsym(RTLD_DEFAULT, ...)` me përdorimin e parë dhe keshohen sipas procesit; kur simboli mungon ose kthen `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` rikthehet paketë-paketë `recvmsg` dhe `sendmsg`. Ndërtimi i debug-ut vendos `HIO_MAC_UDP_NO_MSG_X` për të detyruar rrugën e rikthimit, ndryshorja lexohet një herë sipas procesit.
- `udp_send_connected` dhe `try_send_connected` te soketi i lidhur lëjnë adresën e destinacionit, për të shmangur refuzimin me `EISCONN` nga XNU për adresën eksplícite.
- `MsghdrX` deklarohet sipas `struct msghdr_x` të XNU; pohimet në kohën e kompilimit fiksojnë në atë strukturë offset-in e çdo fushe të `msghdr`-it publik, si dhe madhësinë dhe rreshtimin e përgjithshëm.
- Ana marrëse lexon klasën e trafikut për çdo paketë përmes `IP_RECVTOS` ose `IPV6_RECVTCLASS` dhe merr dy bitët më të ulët si kodpikën ECN; `set_tos_ecn` shkruan përkatësisht në `IP_TOS` dhe `IPV6_TCLASS`.
- Dërgimi në tufa për socket-et e lidhura fillimisht lexon palën tjetër me `getpeername` dhe e krahason për çdo paketë; në rast mospërputhjeje raportohet `EISCONN`, për të shmangur që `sendmsg_x` të injorojë në heshtje adresën e destinacionit në rrugën e shpejtë të lidhjes.
- `set_gro` e pranon kërkesën por nuk kryen bashkim; `gso_max_seg` kthen 1; `udp_send_gso` i dorëzon thirrjes në tufa çdo segment si datagram të pavarur.

### Socket-et e domenit Unix

Kërkohet aktivizimi i veçorisë `uds`.

- `MacDriver` implementon `UdsDriver` dhe ofron `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dhe `uds_shutdown`.
- Rruga duhet të jetë një rrugë e skedarëve jo boshe: emrat abstraktë që fillojnë me bajtin NUL refuzohen, dhe NUL-et e brendshme si dhe rrugët që bashkë me NUL-in përfundimtar nuk futen në gjatësinë e `sun_path` raportojnë gjithashtu gabim; gjatë kodimit shkruhet `sun_len`, ku gjatësia mbulon familjen e adresës, rrugën dhe NUL-in përfundimtar.
- Kur `uds_bind` haset `EADDRINUSE`, fillimisht lidhet me atë rrugë përmes një sonde datagrame: vetëm hyrjet e vjetruara që janë ende skedarë socket-i dhe kthejnë `ECONNREFUSED` fshihen dhe provohen përsëri; dëgjuesit aktivë, skedarët e rregullt, drejtoritë dhe lidhjet simbolike mbeten të pandryshuar.

### Lirimi me vonesë i dorëve të monitorimit

- Dorët e monitorimit të drektorive dhe montimeve kur gjendja e cikelit është e marrë destrukturohen, dorat dhe deskriptorat dorëzohen te radha e vonesës gjysmë-lore, ciklin tjetër `submit_wait` i mbyll; deskriptori mbetet hapur deri në përfundimin e `EV_DELETE`, duke shmangur fshirjen që ripërdor një simbol të njëjtë deskriptori për monitorim të ri.
- Radha e lirimit të soketave kur është bosh kalon degradimin e referencës së dobët dhe krahasimin e zotit, rrotet e lira nuk më shpenzojnë këtë pjesë.

### Operacionet e skedarëve dhe pool-i i diskut

Kërkohet aktivizimi i veçorisë `fs`.

- `MacFile` ofron `raw_fd`, `AsRawFd` dhe `Debug`. Përshkruesi ruhet si `Rc<OwnedFd>`; operacionet në fluturim mbajnë klonat e tyre, dhe pas anulimit të future-it dhe hedhjes së dorezës, përshkruesi mbyllet ende nga mbajtësi i fundit.
- `hio_fsblock::FsPool` niset sipas kërkesës nga `MacDriver::fs_pool`. `submit` kthen `FsFuture`, `submit_batch` kthen `Vec<FsFuture<R>>` të renditura sipas rendit të hyrjes, të cilat dalen janë `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` dhe `worker_qos` përdoren për vëzhgim.
- `FsOp` ofron `nop`, `callback`, si dhe konstruktorët e pasigurt `read_at`, `write_at`, të cilët kërkojnë që thirrësi të garantojë që përshkruesi dhe buferi të mbeten të gjallë. Kur future hidhet para kohe, shkurtohet sipas flamurit të anulimit të slotit të unazës; ngarkesa e braktisur qëndron pranë slotit dhe lirohet nga thread-i i bërthamës kur kullohen ngjarjet e përfundimit.
- Midis thread-it të bërthamës dhe thread-it punues ka dy unaza njëprodhues-njëkonsumator me 256 slot-e, ku secili nga dy indekset zë një rresht cache prej 128 bajtësh; thread-i punues ekzekuton një barrierë `SeqCst` përpara se të flejë, dhe thread-i i bërthamës përpara se të trokasë, për të shmangur humbjen e zgjimit nga rirenditja e ruajtjeve dhe ngarkesave në ARM64. Thread-i punues kap panic-et e operacioneve dhe publikon përfundimin me gabim, për të shmangur humbjen e përhershme të një sloti të unazës.
- `MacDriver` implementon `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` në mënyrë të parapërdorur, si dhe `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nuk ka `O_DIRECT`, `Cap::direct_io` është i vërtetë, gjatë hapjesi mbyl keshi i përbashkët i këtij deskriptori me `F_NOCACHE`, refuzimi i këtij sugjerimi do të dështojë hapjen; `no_cache` vetëm përpiqet të mbyllë keshin. Leximi dhe shkrimi i zakonshëm dorëzohen te filat e punëtorëve me `pread` dhe `pwrite` përkatësisht, gjatësia e njëjtë nuk e tejon `i32::MAX`; dorët me `O_APPEND` përdorin `write`, sepse XNU do të hedhë semantikën e shtjesës në `pwrite`.
- `SyncMode::Data` dhe `SyncMode::Barrier` të `file_sync` përdorin `F_BARRIERFSYNC`, ndërsa `SyncMode::Full` përdor `F_FULLFSYNC`; kur volumi nuk e mbështet komandën përkatëse, rikthehet në `fsync`. `fs_sync_dir` hap drejtorinë me `O_DIRECTORY` dhe pastaj ekzekuton `F_FULLFSYNC`.
- `file_alloc` së pari rrumbullakos `[off, off + len)` jashtë sipas `io_align`, pastaj rezervo deri në fundin e synuar me `F_PREALLOCATE` dhe `F_PEOFPOSMODE`, fillon me kërkesë për vazhdimësi, në dështim hiq vazhduesinë dhe provon përsëri; kur rrumbullakosja do të tejojë `i64::MAX`, ruhet intervali origjinal për vendosje me kontrollin e intervalit, kërkesat që ishin tej intervalit kthejnë hyrje të pavlefshme, nuk do të kthehen mbrapsht.
- Deskriptorët e hapur me `F_NOCACHE` nuk kalojnë keshin e përbashkët, bufferët e leximit/shkrimit dhe intervali i skedarit duhet të bien në kufijtë e `io_align`; ana e bufferit garanto nga `hio_buf::AlignedBuf`, `file_advise` përdor `F_RDAHEAD` për paralexim në radhë, `Advise::DontNeed` kthen direkt.

### Ndërtimi i kryqëzuar për jo-macOS

Në destinacionet jo-macOS, moduli i driver-it, rrjetit dhe skedarëve nuk kompilohet, moduli `platform` nuk ekziston, krateja mban vetëm një modül bazë bosh. Pra hapësira e punës sipër mund të përfundojë kompilimin dhe kontrollin ndër-platformë në ambiente Linux, Windows etj.
