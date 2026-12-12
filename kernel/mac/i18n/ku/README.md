# hio_mac

Pêşxaneya macOS a runtime-ê hio, raster li ser navgihê `kevent64` yê `kqueue` hatiye çêkirin; ji çerxa çalakkirina yek-tekneyê re topoloji û birêvebirina kalîteya xizmetê, bexşandina nav-xebatî, pejmarê amadebûna soketan, TCP, UDP, soketên qada Unix û herma pelan a li gorî hewceyê destpêkirî peyda dike.

macOS `eventfd` nîne, û ne jî dikare veguhestinê asînkron li soketan pêk bîne. `hio_mac` bi navgihê `kqueue` yek çerxa loop dide; veguhestin, biristîn û bexşandin hemû li ser heman rêyê kom dibin; pelên asayî bi `kqueue` nayên çalakirin, lê li xebatên herma pelan a li gorî hewceyê destpêkirî tên dîtin.

## Taybetmendiyên sereke

- Xalê bûyeran a yek-dastnîşanê: şandin, berhevandin û lêkdan hemû yek `kqueue` bi kar tînin; guherîn bi partiyên 12î bo navberê tên danîn û bersiva `EV_ERROR` tê xwendin; sînorê partiyê bûyeran jî 128 e.
- Amadebûna ser-çerx: dema destpêka wergirtinê, `EVFILT_READ` û `EVFILT_WRITE` (bi `EV_CLEAR`) tên pejmarandina destpêkê, di gerdûna paşîn a `submit_wait` de wekî toman tên veguhestin, di xal-stendina berfireh de veguhestinê nayên kirin; pakçeya soka bi `hio_reactor::Sock` a motorê parvekirî ve tê, raster bi `Rc<SockReady>` ya pejmarê yek-tekneyê ve girêdayî ye, rêya germ bê qefel e. Piştî serkeftina veguhestinê, li gorî pêşgirkê vexwarî raster `set_registered(true)` lê tên nivîsîn, `udata` nayên şifre-şikandin an jî tablo nayên lêgerîn, lêvêna nîşana qewrên cotî bi dirêjahiya guherînê re têkiliya wê tune; pêşgirkê vexwarî bi `change_head` ve tê pêşxistin, paşî nayê veguhestin. Dema pêşgirk di navbera cotan de were qutkirin, cot wekî nerêbûyî dimîne û tenê hejmara vexwarî derdikeve; valakirina soka tenê guherînên wê bi nîşana mezarê nîşan dike û nûnerên nerêbûyî yên têkildar tên derxistin, paşî di veguhestina paşîn de yek car tê berhevkirin, nayê ku ji bo her soka din hejmarên din tên nû-ralandin.
- Valakirina parçeyî: dema nîşanker di qarzkirina çerxê de were girtin, nûnerên valakirinê li gorî çerxa xwedî tên rêzkirin; her gerdûn tenê tomana vê çerxê derdixe, nûnerên valakirina çerxên din di lêgerînê de rolekê nînin, tomara çerxên tunebûyî berî temamîbûna navendî ji hêla vê xebatê ve bi yekcarî tên valakirin.
- Bingeh-perr û hevsengiya xwe-şopî: pejmarê tomanî yê `getattrlistbulk` li gorî `hio_buf::page_byte()` jêrîn-bir dibe, agahdariya volê dema `statfs` mezinahiya blokê nayê nîşandan vegerîne bingeh-perrê; navbera `F_PREALLOCATE` li gorî `hio_buf::io_align()` (bingeh-perra ne zêdetir ji 4 KiB) dervebir dibe, 4 KiB ewqas wekî mezinahiya perra ya Apple Silicon nayê hesibandin.
- Lêkdana nav-mîkan: `MacWake` nîşana hevpar a xew-şopand û `EVFILT_USER` ya tomarkirî digire; dema xalê armanc çal e, tenê nîşan tê guhertin; tenê dema armanc dixweve an nêzîkî xewê ye, bi `NOTE_TRIGGER` ve di navberê de tê deketin.
- Rêzandina kalîteya xizmetê: `MacTopo` ji `hw.perflevel*` ve tekneyên lez û tekneyên bêner derdixe, dema rêzandinê qasima kalîteya xizmetê ya `pthread` dide û nîşana hevgirtîbûna pejmarê Mach zêde dike; çerxa bûyeran `QOS_CLASS_USER_INTERACTIVE` digire, xebatên rawestîner dikarin bi `background_worker_init` ve `QOS_CLASS_UTILITY` bistînin, dema navendî naqil bike tenê qasima mirasgirtî dimîne; qasima worker a herma diskê ji hêla `hio_fsblock` ve xweşopî tê lêgerîn.
- Herma diskê ya bijartî: `hio_fsblock::FsPool` dema operasyona pelan a yekem tê destpêkirin, xebatên kar bi `QOS_CLASS_USER_INITIATED` li ser tekneyên lez diminin, xetereya derengiya bexşandina nav-kom a fêrîya heman-demê qut dike; nûk û xebatên kar bi du gungên yek-hilberîner yek-xweyî yên 128 bayt hevsengî têlêr dibin, qutiyên gungê tenê yek rêza pejmarê de (`FsOp` ≤ 48 bayt, `SubJob` û `DoneJob` ≤ 64 bayt), qutiya `OpenPath` û `IovSet` a bêkar tên vegerandina bermahiyê.
- Berdankirina heman-dem: `Drop` a `MacFile` û `MacSock` raster bi default `file_drop` / `sock_drop` li ser girta bixwazî destpêka û tomarbûna amadebûnê berdidin; karnamek nabeje û ne bi xulê ve girêdayî ye.
- Perçeyên taybetmendiyên stûr: `net`, `tcp`, `udp`, `uds`, `fs` her yek bi darbasî xwe ve ne; perçeyên têkildar li ser daxwazê tên têxin.

## Darbasî taybetmendiyan

| Navê Navendê     | Vekirina Têkildar | Kapasîteya Nû                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Taybetmendiya bingehîn | tune       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | tune       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabloya amadebûna parvekirî ya `hio_reactor`                    |
| `tcp`      | `net`    | Pêkanîna `TcpDriver`, avakirina girêdanê ya `connectx`, wergirtin û şandina vektor, wergirtina birêvebirî ya bi pêşniyara `kevent64_s::data`                    |
| `udp`      | `net`    | Pêkanîna `UdpDriver`, wergirtin û şandina koma 64 pakêt, wergirtin û şandina ECN, verifîkirina cihê girêdana soket                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver`（`SCM_RIGHTS` şandina atomî ya çend handleyan）                                    |
| `fs`       | tune       | `MacFile`, `FsOp`/`FsPool` a `hio_fsblock`, hemû pelên asînkron û `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Tu       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/nîvîs）û `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | Tu       | `ShmDriver` û `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | Tu       | `ProcSpawnDriver`（`posix_spawnp` wergirtina listê spî, `Suspend`/`Resume`/`Kill`）                            |
| `tty`      | Tu       | `TtyDriver` û `MacRawGuard`                                                                         |
| `signal`   | Tu       | `SignalDriver` û `MacSignal`（`EVFILT_SIGNAL`）                                                     |

Dema `fs` û `tcp` bi hev re tên kirin, `MacDriver` bi awayekî zêde `SendFileDriver` mehnûs dike û bi `sendfile` ya Darwin ve navbera dosya dixe socketê.

## Rêya dosyan

- `src/lib.rs`: rêya modulan, darbasî taybetmendiyan û derxistina vekirî ya kokê crate-ê.
- `src/tune.rs`: Fermonkirina paqij a ne-platforma: nîşandina qasimên kalîteya xizmetê, dem-derbasbûna rawestandinê li gorî qat birîn, dervebirina navbera `io_align` û veguherîna lêgerînê, dikare li mehfaz-beriya ne-Darwin ceribandina yekane were kirin.
- `src/topo.rs`: `MacTopo` şirovekirina topolojiyê û rêzandina kalîteya xizmetê, lêgerîna bingeh-perr û hêz-kêm, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: nîşana hevpar a xew-şopand û mehnûskirina lêkdana `EVFILT_USER` ya `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` û çerxa bûyerên `kevent64`, rewşa amadebûna parvekirî `ReactorInner`; lîsteya pejmarandina destpêkê bi `change_head` nîşank û nîşana mezaran xetereya veguhestina soketeke bi soke dixe navber, nîşana valakirina alîkar ji nû ve `hio_posix::aux` bikar tîne.
- `src/watch.rs`: Pêkanîna `WatchDriver` ji bo şopandina pûlê, derketina prosê û nîşankerên xal; tabloya cihan `hio_slab::GenSlab` vegerîne, tokena şopa bitên jorîn parastina nîşana watch dike.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, pêkanîna `ReactorHost`, û fîrdastandina `NetDriver` / `NetStdDriver` bo motorê parvekirî.
- `src/tcp.rs`: Fîrdastandina `TcpDriver`, girêdana `connectx`, `sendfile` û veguhestina belavkirî ya `writev` a `StreamVecHost`.
- `src/udp.rs`: Fîrdastandina `UdpDriver` û tomanîkirina `recvmsg_x`/`sendmsg_x` ya `UdpBatchHost` û veguherîna pakêteke pakêt.
- `src/uds.rs`: Fîrdastandina `UdsDriver`; navnîşanên qada Unix, girêdan û berhevkirina rêyên kevn ji hêla motorê parvekirî û `hio_posix::uds` ve tên peydan.
- `src/fs.rs`: Kontrolê `MacFile` a ne-dîtbar, girêdana `FsBlockHost`, fîrdastandina `FsDriver` û `SendFileDriver`; `file_alloc` navberê berî danîna herma diskê li gorî `io_align` dervebir dike, herma diskê û operasyonên pelan ên giştî ji `hio_fsblock` in, alîkarên pelan ên POSIX ji `hio_posix` in.
- `src/fs_bulk.rs`: Lêgerîna tomanî ya `getattrlistbulk` û xwendina agahdariya volê ya `FsBulkDirDriver`; pejmarê tomanî li gorî bingeh-perrê jêrîn-bir dibe.
- `src/mount.rs`: Wênekê tabloya ligirtinê ya `EVFILT_FS` + `getfsstat` û tevlihevkirina cuda-bûnan (vegerîna `hio_trait::diff_mount_li`, guherîna mayî û qebareya giştî wekî nû-ligirtin nayên hesibandin); cihên kontrolê `hio_slab::GenSlab` vegerînin, dema mezinahiya blokê volê tune be vegerîne `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: nîşandana lêkdana nav-mîkan, valakirina alîkar, şandina di bin de û veberdina bêtegihîştî.

## Bikaranîn û navber

Mînakê temam û çalakkirî jêr li gorî `examples/wake_cancel.rs` e:

```rust
//! Bexşandina nav-xebatî, valakirina alîkar û pejmarandina destpêkê ya veguhestinê li ser çerxa bûyeran a macOS a yekane.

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

  /// Dema ku nîşankerek destûra nûvegerandinê dide.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Navbera du bexşandinên nûvegerandê.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Sînorê rawestandina kurt ji bo bidawîkirina nîşankerek.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Hejmara nûneran ku hilberîner bi her bexşandinê vedixîne.
  const ITEM_CNT: usize = 3;

  /// Çavkaniyên alîkar ku çerx berî û paşî her rawestandînê vala dike.
  struct DrainHook {
    /// Hejmara nûneran ku hilberîner vexistîne lê çerx hînê valakiriye.
    pending: Arc<AtomicUsize>,
    /// Hejmara nûneran ku vê koma li ser jiyanê çerxê vala dike.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Nîşankerek bide mebest.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS nikare nîşana xebatê bihêle, ji ber vê yê dema rêzandinê qasima kalîteya xizmetê ya tekneya hilbijartî dixwaze,
    // û nîşana hevgirtîbûna pejmarê Mach li dû ve zêde dike.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Çerx tenê referensa qels dide, çavkanî xwe bi xweyî bihêz dike.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Xebata asayî ya xebata xebatê çerxê qezenc nake, ji ber vê yê tenê hejmara bexşandinê zêde dike,
    // û kar ji bo valakirina alîkar vedixîne.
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
    // Bexşandinê ku berî vegerandina çerxê bo rewşa bêkar bigihêje, tenê gerdûna paşînê dibe
    // lêgerîna ne-blokeker bê bûyerên navendî, ji ber vê yê nûveger bi domdarî bexşîne, heta ku bûyereke bexşandînê bi rastî were biristîn.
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

    // Ceribandina bingehîn tu guherîna navendî napejmarîne, ji ber vê yê berdana tu tiştê nayê pêşxistin.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Rawestandina sînorî her çend temam nebe jî dema demjimêrê bi dawî bibe vedigere.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Berhevkirina bêkar pejmaran ku fêrîya valakirî berhiştibe vala dike.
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

- `MacPlatform` `Platform` pêkanîne, `probe_topo` `MacTopo` vedigere, `new_driver` `Rc<MacDriver>` yê ku bi xebata nû ve girêdayî ye û `MacWake` yê ku dikare nav-xebatî were veguhestin çêdike, û hewl dide ku xebata nû wekî `QOS_CLASS_USER_INTERACTIVE` bihêle. `MacDriver::new` bi heman awayî tê bikaranîn; `new_with_tick` raster qatê rawestandînê distîne.
- `MacDriver` `IoDriver` pêkanîne, `flush_submit`, `submit_wait`, `reclaim_idle` û `local_wake` pêşkêş dike. `submit_wait(None)` heta temamîbûn, bexşandin an nîşanekê rawestîne, `Some(d)` dema rawestandînê sînordar dike; piştî danîna qatê, rawestandina ne-sifir li qatê jêrîn-bir dibe, bê qat an sifir dema rawestandînê wekî berê dimîne, dem-derbasbûna zêdetir ji `i32::MAX` saniyan tê kurtkirin.
- `MacDriver` ji bilî `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` û `register_aux_drain` jî heye. Piştî vekirina `net`, `ready_live_cnt` û `ready_seg_cnt` pêşkêş dike; piştî vekirina `fs`, `fs_pool_started` û `fs_pool` pêşkêş dike.
- `AuxDrain::drain` hejmarê nûvebarên vê zextê vedigere. `submit_wait` berî xewê û piştî veguhastinê çavkarîya çavkarîkî du caran dide, ji ber vê yê nûvebarên ku mezin dixe nayên çavkarîkirin, nûvebarên ku mîlên din dixin bi lêkdanê digihîn.
- `MacWake` `RemoteWake` mehnûs dike; `wake` di her mîlek de dikare were danîn. Piştî girtina destekê, banga wê vala dibe; dema xalê armanc çal e, tenê nîşana hevpar tê guhertin; dema armanc bêtegihîştî be, `EVFILT_USER` tê derxistin.

### Dîtina toposê û demsal

- `MacTopo` `Topology` mehnûs dike; `hw.nperflevels` û `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` dixwîne; asta sifir wekî gerdûna xerakî û yên din wekî gerdûna kar-bilind destnîşan dike; dema ev dar tune be, vegerîna `hw.logicalcpu`, `hw.ncpu` û `hw.physicalcpu` tê kirin.
- `pin_current` li gorî cûreya gerdûnê `QOS_CLASS_USER_INTERACTIVE` an `QOS_CLASS_UTILITY` datîne û bi `thread_affinity_policy` nîşana nêzîkbûna keşa lê dike; `pin_verify` polîtikeya nêzîkbûnê vedixwîne, dema navber pirsandina wê neçar nake, nîşana kalîteya xizmetê ya mîla cihê heyî tê bikaranîn.
- `probe_page_byte` pêşî `hw.pagesize` dixwîne, bi têkçûn vegerîne `hio_buf::page_byte()`, dîsa vegerîne 4 KiB; `probe_low_power` tenê `HIO_LOW_POWER` dixwîne, tunebûn an `0` wateya wê `false` e, ji ber têkçûna lêgerînê xelesî rawestandina xebatê nayê vekirin.
- `profile_env` bingeh-perr, hêz-kêm û pêş-birêhatî wekî `ProfileEnv` dihevre; macOS ne NUMA ne jî cgroup heye, her du dimînin girtî.
- `background_worker_init` raster dikare bo `hio_exec::BlockingCfg::with_worker_init` were veguhestin; `MacDriver` dema çêbûnê bi heman yek-destê xebata nû wekî qasima nûveger bihêlîne. Her du jî `pthread_set_qos_class_np` ji bo xebata nû bikar tînin, têkçûn tenê qasima mirasgirtî disepîne.
- `MacClock` `Clock` mehnûs dike; `now_ns` û `mono_now_ns` hemû `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` dixwînin. Ev demsal ji commpage tê dide; çavkaniya wê nakeve ser banga sîstemê û di jiyana procesê de monoton dimîne.
- Modula `platform` tenê di ava ji bo macOS-ê de heye; `IS_NATIVE` her dem rast e.

### Qasimên xwe-şopî yên amûrê

- Mezinahiya perra bi `hw.pagesize` ve tê qebûlkirin, `io_align` `max(4 KiB, page_byte)` digire; perra 16 KiB ya Apple Silicon ji ber vê yê hem berfirehiya I/O ya raster û navbera pêş-veqetandî sînordar dike.
- Çerxa bûyeran bi bingehîn dema rawestandina texsîsî ya nûvegerê diparêze; dema `new_with_tick` qatek ne-sifir bide, dem-derbasbûna sînorî li qatê jêrîn-bir dibe, sifir tenê carekê lêgerîna ne-blokeker dike.
- Tekneyên P/E bi `hw.perflevel*` ve tên diyarkirin, dema tunebûnê hemû wekî tekneyên lez tên vegerandin; çerxa bûyeran qasima nûveger digire, xebatên rawestîner dikarin qasima alîkar saz bikin, sazkirin dikare di dema çalakkirinê de bi ewlehî têk bike, xebatên ku ji berê bihûriya tekneyê heye qasima xwe ya nûkê diparêze.
- Hêz-kêm ji hêla destpêker ve bi `HIO_LOW_POWER` ve tê nîşandan (ne-vala û ne `0` wateya wê vekirin e); dema ku were danîn, runtime `Interrupt` bi zorê dike û NAPI digirê, paşxana macOS xwe hawîrdarî rewşa pîlê nake.

### Socketên gelemperî û hêzgerên qoçikê

Destpêkirina taybetmendiya `net` hewce dike.

- `UnboundSock` dastnîşanê yê hîn neyî nêçîrandina xalêyek wicîtkirin; `AsRawFd` û `AsFd` mehnûs dike; bi `domain` û `sock_type` malbat û cûreya protokolê tê dîtin û di navbera mezinan de bi nirxê tê veguhestin.
- `MacSock` socket e ku hate nêçîrandina xalê ye; `raw_fd`, `domain`, `sock_type` û `AsRawFd` dide. Ev cure navmîk nabe; dema tê valakirin cihê amadebûnê tê vegerandin.
- `MacBufPool` û `MacManagedBuf` bi rêz navnîşanên wateyî yên `hio_buf::ManagedBufPool` û `ManagedBuf` in; hemû paşxan bi heman pêkanînê ve têkildar in. Herma `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` û `mapped_byte_cnt` pêşkêş dike; pejmar `len`, `cap`, `is_empty`, `class`, `as_slice` pêşkêş dike, û `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` û `SetLen` pêkanîne.
- `MacDriver` `NetDriver` temam dike û `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` û default `sock_drop` peyda dike. Destpêkên nû wekî bê-asteng, `FD_CLOEXEC` û `SO_NOSIGPIPE` tên danîn, û li gorî `SockCfg` jîndana adresê, `TCP_NODELAY`, keşa ragihandin û wergirtina û `IPV6_V6ONLY` tê bikaranîn.
- Kodkirina navnîşanê `sin_len` an `sin6_len` tê nivîsîn; dema destşûnkirinê, berî xwendina qadan, dirêjahî bi karanîna navnîşanê û cihê têkildar tê kontrolkirin.

### Veguhestina TCP û şandina dosya

- Bi destpêkirina `tcp`, `MacDriver` `TcpDriver` mehnûs dike: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` û `tcp_shutdown`.
- `tcp_connect_with` berî hember `connectx` dibêje û pakêta yekem bi SYN re dişîne; dema navber banga wê qet dike, vegerîna asayî `connect` û şandin. Piştî temamkirina girêdanê asîronî, bi `SO_ERROR` serkeftin û neqetandin tê cuda kirin.
- Şandin û wergirtina vektorî `readv` û `writev` bi kar tîne; 16 `iovec` an kêmtir li ser stêrkê tên danîn, zêdetir li ser heap-ê tên guhastin û bi `IOV_MAX` sînordar in. `tcp_send_zc` li Darwin-ê rêya bêtevger tune ye; wekî `tcp_send` e.
- `tcp_recv_managed` nîşana baytên ku di bûyera amadebûnê de hene dixwîne; hewce be bi `FIONREAD` û `MSG_PEEK` yek carî tê kontrolkirin, û li gorî nîşanê beşê herî biçûk ê pool-ê tê bikaranîn; dema nîşan xelet be, beşê pool-ê tê vegerandin û xew tê dayîn.
- Dema `fs` û `tcp` her du tên vekirin, `MacDriver::send_file_fd` û `SendFileDriver::send_file_raw` `sendfile` ji bo veguhestina navbera pelan bikar tînin. Navendî dema `EAGAIN` an qutandina nîşaneyê jî hejmara baytan pêş-çûyî dinivîse, çerx li gorî wê derengiyê pêş dike; daxwaza sifir berî bixwestinê raster vedigere, sokeya ne-çem `InvalidInput` nîşan dide.

### Partî-çalakiya UDP û ECN

Destpêkirina taybetmendiya `udp` hewce dike.

- `MacDriver` `UdpDriver` mehnûs dike; tevahî veavastina hevseng (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), şandin û wergirtina pakêtekî û partiyî ya asîronî (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) û rêya bilez a ne-hevpar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) di nav de hene.
- Sînorê her tomanî 64 danagram e. `recvmsg_x` û `sendmsg_x` bi `dlsym(RTLD_DEFAULT, ...)` dema yekem bikaranînê tên şirovekirin û li gorî prosesa tên pejmarandin; dema nîşan tune be an `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` vegere, pakêteke pakêt veguherîne `recvmsg` û `sendmsg`. Ceribandina debug bi danîna `HIO_MAC_UDP_NO_MSG_X` dikare rêya veguherînê bi zorê bike, guherbar li gorî prosesa carekê tê xwendin.
- `udp_send_connected` û `try_send_connected` li ser soketên girêdayî navnîşana armancê tune dike, ji bo ku XNU bi `EISCONN` navnîşana texsîsî neqil neke.
- `MsghdrX` li gorî `struct msghdr_x` ya XNU tê daxwazkirin; dîtinên dem-çêkirinê her qada navnîşana `msghdr` a vekirî û mezinahî û rastbûna tevahî li ser vê pêkhateyê datînin.
- Alîgirê wergirtinê bi `IP_RECVTOS` an `IPV6_RECVTCLASS` cûreya her pakêtê dixwîne; du bitên jêrîn wekî xalên kodê yên ECN tên girtin; `set_tos_ecn` li `IP_TOS` û `IPV6_TCLASS` bi cih ve tê nivîsîn.
- Şandina partiyî ya socketa girêdayî berî şandinê bi `getpeername` alîgirê duyem dixwîne û pakêt-pakêtî bi hev re dibîne; dema neyê wekhevkirin, `EISCONN` tê rapordan da ku `sendmsg_x` li ser rêya bilez a girêdanê navnîşana armancê bi bêtevgerî nebişîne.
- `set_gro` daxwazê qebûl dike lê hevgirtinê nake; `gso_max_seg` 1 vedigere; `udp_send_gso` her beşek wekî datagrama serbixwe dide banga partiyî.

### Socketên qada Unix

Destpêkirina taybetmendiya `uds` hewce dike.

- `MacDriver` `UdsDriver` mehnûs dike; `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` û `uds_shutdown` dide.
- Rê divê rêya dosyayan a ne-vala be: navên abstrakt yên ku bayta yekem NUL e tên neqetandin; NUL navxweyî û rê bi NUL-a dawî re li `sun_path` nayê girtin, ev jî xeletiyê dide; dema kodkirinê `sun_len` tê nivîsîn, dirêjahî malbata navnîşanê, rê û NUL-a dawî vedigire.
- `uds_bind` dema `EADDRINUSE` bibîne, ber bi wê rêyê ve bi datagrama testê ve girêdanê çêdike: tenê nûvebarên kevn yên ku hîn jî dosyeya socketê ne û `ECONNREFUSED` vedigerînin tên jêbirin û dîsa tê mehnûskirin; dinîroserên çal, dosyayên asayî, peldarîk û girêdanên sîmbolîk wekî ne tên guhertin.

### Valakirina dereng a kontrolên şopandinê

- Kontrolên şopandina pûlê û şopandina ligirtinê dema rewşa çerxê were qarz kirin tên tune kirin, cih û nîşanker bo rêza dereng a xebata xweser tên dan, gerdûna paşîn a `submit_wait` digirê; nîşanker heta ku `EV_DELETE` temam bibe vekirî dimîne, ji bo ku nû-şopa li ser heman nîşana nîşankerê neyê şikandin.
- Dema rêza valakirina soketan vala be, neçûna referensa qels û berawirdkirina xwedî tên derbas kirin, gerdûnên bêkar hîn vê barê nadin.

### Operasyonên dosya û poola diskê

Destpêkirina taybetmendiya `fs` hewce dike.

- `MacFile` `raw_fd`, `AsRawFd` û `Debug` dide. Dastnîşan bi `Rc<OwnedFd>` tên parastin; operasyona li ser rê dibe xweza xwe digire; piştî beşxistina future û valakirina destekê, hîn jî dawî nûveberekî dide girtina.
- `hio_fsblock::FsPool` ji hêla `MacDriver::fs_pool` ve li gorî hewceyê tê destpêkirin. `submit` `FsFuture` vedigere, `submit_batch` `Vec<FsFuture<R>>` li gorî rêza têkistanê vedigere, daketina wan hemû `(FsOutcome, R)` in; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` û `worker_qos` ji bo dîtinê tên bikaranîn.
- `FsOp` `nop`, `callback` û avakirina ne-gewreyî ya ku ji bikêr xwestina ku dastnîşan û hêzger zindî bin digire: `read_at`, `write_at`. Dema future berî wextê were valakirin, bi nîşana beşxistina çerxê yekeyê tê qutkirin; barê beşxistî li aliyê cihê dimîne û mezin dema çavkarîya bûyeran qedandinê tê valakirin.
- Di navbera mezin û mîla kar de du çerxên yek-çêker-yek-xweşkî yên 256 cih in; her du nîşanker her cihê cache-yê ya 128 baytî digirin; mîla kar berî xewê û mezin berî lêdana qeraxê `SeqCst` fence kirin da ku li ser ARM64 re-çêkirina danişîn û xwendinê lêkdana neyê windakirin. Mîla kar panîka operasyonê digire û xeletiya temamkirinê belav dike da ku cihê çerxê qet neyê windakirin.
- `MacDriver` `FsDriver` pêkanîne: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, bingehîn `file_drop`, û `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin `O_DIRECT` nîne, `Cap::direct_io` rast e, dema vekirinê bi `F_NOCACHE` pejmarê berfireh ê nîşankerê digirê, qeyrana vê nîşana dibêje vekirin têk dike; `no_cache` tenê bi hêz pejmarê digirê. Xwendin û nivîsandina asayî bi rêz `pread` û `pwrite` bo xebatên kar tên dan, dirêjahiya carekê ne zêdetir ji `i32::MAX` e; kontrolên bi `O_APPEND` li şûna wê `write` bikar tînin, ji ber ku XNU li ser `pwrite` wateya zêdekirinê diavêje.
- `SyncMode::Data` û `SyncMode::Barrier` yên `file_sync` bi `F_BARRIERFSYNC` ve diçin; `SyncMode::Full` bi `F_FULLFSYNC` ve diçe; dema qat fermana têkildar neçar neke, vegerîna `fsync` tê kirin. `fs_sync_dir` peldarîkê bi `O_DIRECTORY` vedike û paşê `F_FULLFSYNC` dike.
- `file_alloc` pêşî `[off, off + len)` li gorî `io_align` dervebir dike, paşê bi `F_PREALLOCATE` û `F_PEOFPOSMODE` heta dawîya armancê vala dike, pêşî berdewamî dixwaze, bi têkçûn berdewamî tê tunekirin û dîsa tê ceribandin; dema dervebir derbasî `i64::MAX` bibe navbera orjînal ji bo lêkolîna mezinahiyê tê parastin, daxwaza ku bi xwe derketiba sînor têkistinek ne-soz vedigere, naçivirîne.
- Nîşankerên bi `F_NOCACHE` vekirî ne li pejmarê berfireh derbas dibin, berfirehîya xwendin/nivîsînê û navbera pelan divê li sînorên `io_align` bin; aliyê pejmarê ji hêla `hio_buf::AlignedBuf` ve tê garantîkirin, `file_advise` jî `F_RDAHEAD` bikar tîne ji bo xwendina pêşîya rêzî, `Advise::DontNeed` raster vedigere.

### Ava ji-der ve ya ne-macOS

Li ser armancên ne-macOS, modûlên rêber, tor û pel nayên ceribandin, modûla `platform` jî tune ye, crate tenê modûla kokê vala diparêze. Ji ber vê yê qada kareya jorîn dikare li hawirgehan wekî Linux, Windows û hwd. ceribandin û lêkolîna nav-platforma temam bike.
