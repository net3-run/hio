[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Beşa macOS a runtime ya hio, raster li ser navbera `kevent64` a `kqueue` hatiye çêkirin; ji bo xula yek-lûgeya çakirkirinê topolojî û rêveberiya kalîteya xizmetê, vekandina navber-girtan, keşa amadebûna socket, TCP, UDP, socketên Domain-Unix û hêza pelên li gorî pêwîstiyê destpêkirî pêşkêş dike.

Di macOS de `eventfd` nîne, û ne mumkîn e peyamdana asîmkrî ji bo socketan pêk bîne. `hio_mac` bi destpêka `kqueue` yekê xulê bar dike; pêşxistin, komkirin û vekandin hemû li ser heman rêyê digihîjin; pelên asayî nayên birêxistin ji aliyê `kqueue` ve, û tên gihîştina hêza pelên li gorî pêwîstiyê destpêkirî.

## Taybetmendiyên sereke

- Xalê bûyeran a yek-dastnîşanê: şandin, berhevandin û lêkdan hemû yek `kqueue` bi kar tînin; guherîn bi partiyên 12î bo navberê tên danîn û bersiva `EV_ERROR` tê xwendin; sînorê partiyê bûyeran jî 128 e.
- Amadebûna êlêj-destpêk: Di derketina yekem de `EVFILT_READ` û `EVFILT_WRITE` (`EV_CLEAR`) weqtiyî tên paşdehewandin; bi xula din a `submit_wait` wekî komî tên pejirandin; di rewşa aram de ragihandin û wergirtin êdî guhertinan pêşkêş nakin; her socket rasterast bi keşa yek-lûgeya `Rc<SockReady>` ve girêdayî ye, rêya germ bê-qlavê ye.
- Lêkdana nav-mîkan: `MacWake` nîşana hevpar a xew-şopand û `EVFILT_USER` ya tomarkirî digire; dema xalê armanc çal e, tenê nîşan tê guhertin; tenê dema armanc dixweve an nêzîkî xewê ye, bi `NOTE_TRIGGER` ve di navberê de tê deketin.
- Danîna kalîteya xizmetê: `MacTopo` ji `hw.perflevel*` ve gerdûnên xerakî û gerdûnên kar-bilind destnîşan dike; dema danînê, cûreya kalîteya xizmetê ya `pthread` tê danîn û nîşana nêzîkbûna keşa Mach tê zêdekirin.
- Hêza dîskê ya bijêr: `FsPool` di lêkêşana yekem a pelê de dest pê dike; girta kar bi `QOS_CLASS_USER_INITIATED` li ser lûgeya performansê rûniştî ye, ji bo ku lêkêşana heman-dem a vekandina navber-komkerê qebûjî bête; lûge û girta kar bi du gerdûnên yek-hilberîner-yek-xerexker ên li 128 baytan rastkirî têkiliyê datînin; cira gerdûnê di xeta keşa yek de sînorkirî ye (`FsOp` ≤ 48 bayt, `SubJob` û `DoneJob` ≤ 64 bayt), `OpenPath` û `IovSet` yên bêtekîn tên vegerandina hêzê ji bo bikaranîna din.
- Berdankirina heman-dem: `Drop` a `MacFile` û `MacSock` raster bi default `file_drop` / `sock_drop` li ser girta bixwazî destpêka û tomarbûna amadebûnê berdidin; karnamek nabeje û ne bi xulê ve girêdayî ye.
- Perçeyên taybetmendiyên stûr: `net`, `tcp`, `udp`, `uds`, `fs` her yek bi darbasî xwe ve ne; perçeyên têkildar li ser daxwazê tên têxin.

## Darbasî taybetmendiyan

| Navê Navendê     | Vekirina Têkildar | Kapasîteya Nû                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Navenda Vala ya Default | Tu       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Tu       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabloya soketên amade                                |
| `tcp`      | `net`    | Pêkanîna `TcpDriver`, avakirina girêdanê ya `connectx`, wergirtin û şandina vektor, wergirtina birêvebirî ya bi pêşniyara `kevent64_s::data`                    |
| `udp`      | `net`    | Pêkanîna `UdpDriver`, wergirtin û şandina koma 64 pakêt, wergirtin û şandina ECN, verifîkirina cihê girêdana soket                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver`（`SCM_RIGHTS` şandina atomî ya çend handleyan）                                    |
| `fs`       | Tu       | `MacFile`, `FsOp`, `FsPool`, dosyayên asinkron ên temam û `FsExtDriver`, `FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | Tu       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/nîvîs）û `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | Tu       | `ShmDriver` û `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | Tu       | `ProcSpawnDriver`（`posix_spawnp` wergirtina listê spî, `Suspend`/`Resume`/`Kill`）                            |
| `tty`      | Tu       | `TtyDriver` û `MacRawGuard`                                                                         |
| `signal`   | Tu       | `SignalDriver` û `MacSignal`（`EVFILT_SIGNAL`）                                                     |

Dema `fs` û `tcp` bi hev re tên kirin, `MacDriver` bi awayekî zêde `SendFileDriver` mehnûs dike û bi `sendfile` ya Darwin ve navbera dosya dixe socketê.

## Rêya dosyan

- `src/lib.rs`: rêya modulan, darbasî taybetmendiyan û derxistina vekirî ya kokê crate-ê.
- `src/error.rs`: `MacError` û veguherîna bo `io::Error`.
- `src/topo.rs`: analîza toposê ya `MacTopo` û danîna kalîteya xizmetê, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: nîşana hevpar a xew-şopand û mehnûskirina lêkdana `EVFILT_USER` ya `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` û xalê bûyeran a `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, kodkirina navnîşanên socketan û çavkarîya amadebûnê.
- `src/tcp.rs`: `TcpDriver`, girêdana `connectx`, şandin û wergirtina vektorî, wergirtina bi rêvebirinê û `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, partî-çalakiya `recvmsg_x`/`sendmsg_x` û vegerandina pakêt-pakêtî.
- `src/uds.rs`: `UdsDriver`, kodkirina navnîşanên qada Unix û vegerandina rêyên kevn.
- `src/fs_pool.rs`: `FsPool`, çerxa yek-çêker-yek-xweşkî, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` û `SendFileDriver`.
- `examples/wake_cancel.rs`: nîşandana lêkdana nav-mîkan, valakirina alîkar, şandina di bin de û veberdina bêtegihîştî.

## Bikaranîn û navber

Mînakê temam û çalakkirî jêr li gorî `examples/wake_cancel.rs` e:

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

### Pêvegera bingehîn û lêkdana nav-mîkan

- `MacPlatform` `Platform` mehnûs dike; `probe_topo` `MacTopo` vedigere; `new_driver` `Rc<MacDriver>` yê girêdayî mîla cihê heyî û `MacWake` yê veguhastinavmîk çêdike. `MacDriver::new` wekhev heye.
- `MacDriver` `IoDriver` mehnûs dike; `flush_submit`, `submit_wait`, `reclaim_idle` û `local_wake` dide. `submit_wait(None)` heta temamkirinê, lêkdanê an sînyalê çavkarî dike; `Some(d)` dema çavkarîyê sînordar dike; demê ji `i32::MAX` qetirîyan zêde dike tê qutkirin.
- `MacDriver` bi `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` û `register_aux_drain` ve girêdayî ye. Bi destpêkirina `net`, `ready_live_cnt`, `ready_seg_cnt` tên dide; bi destpêkirina `fs`, `fs_pool_started` û `fs_pool` tên dide.
- `AuxDrain::drain` hejmarê nûvebarên vê zextê vedigere. `submit_wait` berî xewê û piştî veguhastinê çavkarîya çavkarîkî du caran dide, ji ber vê yê nûvebarên ku mezin dixe nayên çavkarîkirin, nûvebarên ku mîlên din dixin bi lêkdanê digihîn.
- `MacWake` `RemoteWake` mehnûs dike; `wake` di her mîlek de dikare were danîn. Piştî girtina destekê, banga wê vala dibe; dema xalê armanc çal e, tenê nîşana hevpar tê guhertin; dema armanc bêtegihîştî be, `EVFILT_USER` tê derxistin.

### Dîtina toposê û demsal

- `MacTopo` `Topology` mehnûs dike; `hw.nperflevels` û `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` dixwîne; asta sifir wekî gerdûna xerakî û yên din wekî gerdûna kar-bilind destnîşan dike; dema ev dar tune be, vegerîna `hw.logicalcpu`, `hw.ncpu` û `hw.physicalcpu` tê kirin.
- `pin_current` li gorî cûreya gerdûnê `QOS_CLASS_USER_INTERACTIVE` an `QOS_CLASS_UTILITY` datîne û bi `thread_affinity_policy` nîşana nêzîkbûna keşa lê dike; `pin_verify` polîtikeya nêzîkbûnê vedixwîne, dema navber pirsandina wê neçar nake, nîşana kalîteya xizmetê ya mîla cihê heyî tê bikaranîn.
- `MacClock` `Clock` mehnûs dike; `now_ns` û `mono_now_ns` hemû `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` dixwînin. Ev demsal ji commpage tê dide; çavkaniya wê nakeve ser banga sîstemê û di jiyana procesê de monoton dimîne.
- Modula `platform` tenê di ava ji bo macOS-ê de heye; `IS_NATIVE` her dem rast e.

### Socketên gelemperî û hêzgerên qoçikê

Destpêkirina taybetmendiya `net` hewce dike.

- `UnboundSock` dastnîşanê yê hîn neyî nêçîrandina xalêyek wicîtkirin; `AsRawFd` û `AsFd` mehnûs dike; bi `domain` û `sock_type` malbat û cûreya protokolê tê dîtin û di navbera mezinan de bi nirxê tê veguhestin.
- `MacSock` socket e ku hate nêçîrandina xalê ye; `raw_fd`, `domain`, `sock_type` û `AsRawFd` dide. Ev cure navmîk nabe; dema tê valakirin cihê amadebûnê tê vegerandin.
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` û `mapped_byte_cnt` dide; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` dide û `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` û `SetLen` mehnûs dike.
- `MacDriver` `NetDriver` temam dike û `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` û default `sock_drop` peyda dike. Destpêkên nû wekî bê-asteng, `FD_CLOEXEC` û `SO_NOSIGPIPE` tên danîn, û li gorî `SockCfg` jîndana adresê, `TCP_NODELAY`, keşa ragihandin û wergirtina û `IPV6_V6ONLY` tê bikaranîn.
- Kodkirina navnîşanê `sin_len` an `sin6_len` tê nivîsîn; dema destşûnkirinê, berî xwendina qadan, dirêjahî bi karanîna navnîşanê û cihê têkildar tê kontrolkirin.

### Veguhestina TCP û şandina dosya

- Bi destpêkirina `tcp`, `MacDriver` `TcpDriver` mehnûs dike: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` û `tcp_shutdown`.
- `tcp_connect_with` berî hember `connectx` dibêje û pakêta yekem bi SYN re dişîne; dema navber banga wê qet dike, vegerîna asayî `connect` û şandin. Piştî temamkirina girêdanê asîronî, bi `SO_ERROR` serkeftin û neqetandin tê cuda kirin.
- Şandin û wergirtina vektorî `readv` û `writev` bi kar tîne; 16 `iovec` an kêmtir li ser stêrkê tên danîn, zêdetir li ser heap-ê tên guhastin û bi `IOV_MAX` sînordar in. `tcp_send_zc` li Darwin-ê rêya bêtevger tune ye; wekî `tcp_send` e.
- `tcp_recv_managed` nîşana baytên ku di bûyera amadebûnê de hene dixwîne; hewce be bi `FIONREAD` û `MSG_PEEK` yek carî tê kontrolkirin, û li gorî nîşanê beşê herî biçûk ê pool-ê tê bikaranîn; dema nîşan xelet be, beşê pool-ê tê vegerandin û xew tê dayîn.
- Bi destpêkirina `fs` û `tcp` bi hev re, `MacDriver::send_file_fd` û `SendFileDriver::send_file_raw` `sendfile` bi kar tînin bo veguhestina navbera dosya. Navber di `EAGAIN` an qutbûna sînyalê de jî hejmara baytên pêşveçûyî dinivîse; xal li gorî vê offset-ê pêşve diçe; daxwaza sifirê dirêjahiyê berî banga rasterast vedigere.

### Partî-çalakiya UDP û ECN

Destpêkirina taybetmendiya `udp` hewce dike.

- `MacDriver` `UdpDriver` mehnûs dike; tevahî veavastina hevseng (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), şandin û wergirtina pakêtekî û partiyî ya asîronî (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) û rêya bilez a ne-hevpar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) di nav de hene.
- Sînorê her partiyê 64 datagram e. `recvmsg_x` û `sendmsg_x` bi `dlsym(RTLD_DEFAULT, ...)` li bikaranîna yekem tên destşûnkirin û li ser procesê tên cachekirin; dema nîşan tune be an `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` werin vegerandin, pakêt-pakêtî vegerîna `recvmsg` û `sendmsg` tê kirin. Bi ava debug, `HIO_MAC_UDP_NO_MSG_X` tê danîn da ku rêya vegerandinê bi zor were kirin.
- `MsghdrX` li gorî `struct msghdr_x` ya XNU tê daxwazkirin; dîtinên dem-çêkirinê her qada navnîşana `msghdr` a vekirî û mezinahî û rastbûna tevahî li ser vê pêkhateyê datînin.
- Alîgirê wergirtinê bi `IP_RECVTOS` an `IPV6_RECVTCLASS` cûreya her pakêtê dixwîne; du bitên jêrîn wekî xalên kodê yên ECN tên girtin; `set_tos_ecn` li `IP_TOS` û `IPV6_TCLASS` bi cih ve tê nivîsîn.
- Şandina partiyî ya socketa girêdayî berî şandinê bi `getpeername` alîgirê duyem dixwîne û pakêt-pakêtî bi hev re dibîne; dema neyê wekhevkirin, `EISCONN` tê rapordan da ku `sendmsg_x` li ser rêya bilez a girêdanê navnîşana armancê bi bêtevgerî nebişîne.
- `set_gro` daxwazê qebûl dike lê hevgirtinê nake; `gso_max_seg` 1 vedigere; `udp_send_gso` her beşek wekî datagrama serbixwe dide banga partiyî.

### Socketên qada Unix

Destpêkirina taybetmendiya `uds` hewce dike.

- `MacDriver` `UdsDriver` mehnûs dike; `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` û `uds_shutdown` dide.
- Rê divê rêya dosyayan a ne-vala be: navên abstrakt yên ku bayta yekem NUL e tên neqetandin; NUL navxweyî û rê bi NUL-a dawî re li `sun_path` nayê girtin, ev jî xeletiyê dide; dema kodkirinê `sun_len` tê nivîsîn, dirêjahî malbata navnîşanê, rê û NUL-a dawî vedigire.
- `uds_bind` dema `EADDRINUSE` bibîne, ber bi wê rêyê ve bi datagrama testê ve girêdanê çêdike: tenê nûvebarên kevn yên ku hîn jî dosyeya socketê ne û `ECONNREFUSED` vedigerînin tên jêbirin û dîsa tê mehnûskirin; dinîroserên çal, dosyayên asayî, peldarîk û girêdanên sîmbolîk wekî ne tên guhertin.

### Operasyonên dosya û poola diskê

Destpêkirina taybetmendiya `fs` hewce dike.

- `MacFile` `raw_fd`, `AsRawFd` û `Debug` dide. Dastnîşan bi `Rc<OwnedFd>` tên parastin; operasyona li ser rê dibe xweza xwe digire; piştî beşxistina future û valakirina destekê, hîn jî dawî nûveberekî dide girtina.
- `FsPool` bi `MacDriver::fs_pool` li ser daxwazê tê destpêkirin. `submit` `FsFuture` vedigere; `submit_batch` `Vec<FsFuture<R>>` li gorî rêza têketinê vedigere; encamên wan hemû `(FsOutcome, R)` in; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` û `worker_qos` ji bo piştrasiyê tên bikaranîn.
- `FsOp` `nop`, `callback` û avakirina ne-gewreyî ya ku ji bikêr xwestina ku dastnîşan û hêzger zindî bin digire: `read_at`, `write_at`. Dema future berî wextê were valakirin, bi nîşana beşxistina çerxê yekeyê tê qutkirin; barê beşxistî li aliyê cihê dimîne û mezin dema çavkarîya bûyeran qedandinê tê valakirin.
- Di navbera mezin û mîla kar de du çerxên yek-çêker-yek-xweşkî yên 256 cih in; her du nîşanker her cihê cache-yê ya 128 baytî digirin; mîla kar berî xewê û mezin berî lêdana qeraxê `SeqCst` fence kirin da ku li ser ARM64 re-çêkirina danişîn û xwendinê lêkdana neyê windakirin. Mîla kar panîka operasyonê digire û xeletiya temamkirinê belav dike da ku cihê çerxê qet neyê windakirin.
- `MacDriver` `FsDriver` temam dike: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, û `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Li Darwin-ê `O_DIRECT` tune ye; `direct_supported` rast vedigere; dema vekirinê bi `F_NOCACHE` ve keşa yekparçeyî ya vê dastnîşanê tê girtin; neqetandina vê nîşanê vekirina dike xelet; `no_cache` tenê bi hêzê keşa digire. Xwendin û nivîsandina asayî bi `pread` û `pwrite` ve tên danîna mîla kar; dirêjahîya yek carî ji `i32::MAX` zêdetir nabe; destekên bi `O_APPEND` ve bi `write` tên bikaranîn, ji ber ku XNU li ser `pwrite` wateya zêdekirinê dibire.
- `SyncMode::Data` û `SyncMode::Barrier` yên `file_sync` bi `F_BARRIERFSYNC` ve diçin; `SyncMode::Full` bi `F_FULLFSYNC` ve diçe; dema qat fermana têkildar neçar neke, vegerîna `fsync` tê kirin. `fs_sync_dir` peldarîkê bi `O_DIRECTORY` vedike û paşê `F_FULLFSYNC` dike.
- `file_alloc` bi `F_PREALLOCATE` û `F_PEOFPOSMODE` ve heta dawiya armancê cihê bide destnîşankirin; berî destpêkirinê domdarî tê xwestin, piştî neqetandinê bêyî domdarîya dîsa tê hewldan; `file_advise` bi `F_RDAHEAD` xwenda bi rê ve dike/digire; `Advise::DontNeed` rasterast vedigere.

### Ava ji-der ve ya ne-macOS

Li ser armanca ne-macOS-ê, modûla pêveger, tor û dosya nayên çêkirin; tenê `MacError` û `From<MacError> for io::Error` tên derxistin; modûla `platform` jî tune ye. Ji ber vê yê karûsarê jorîn dikare li ser Linux, Windows û hwd. ava ji-der ve û kontrolê temam bike.
