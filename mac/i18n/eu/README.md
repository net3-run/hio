# hio_mac

hio runtime-eko macOS atzealdea, `kqueue`-ren `kevent64` interfazearen oinarrian zuzenean egina; nukleo-erdiko exekuzio-zikloari topologia-eta zerbitzu-kalitate kudeaketa, hiletazain oherketa, soketa-presttasun cache-a, TCP, UDP, Unix-eremuko soketak eta beharrean abiarazitako fitxategi-pilak ematen zaizkio.

macOS-ek ez du `eventfd`, eta ezin da soketei asinkro bidalketak egin. `hio_mac`-k `kqueue` deskriptore batekin eramaten du zikloa; bidalketa, bilketa eta oherketak bide berean biltzen dira; fitxategi arruntak ezin du `kqueue`-k gidatu, beharrean abiarazitako fitxategi-pilako hiletaren esku utzita.

## Ezaugarri nagusiak

- Deskriptore-berriko gertaera-zikloa: aurkepena, bilketa eta piztea `kqueue` berdinak partekatzen dituzte; aldaketak 128 artxopeka kernelari ematen zaizkio eta `EV_ERROR` erantzunak irakurten dira, gertaera-artxo muga ere 128 da.
- Ertz-jakindarritasun prestutasuna: lehenengo atxiketan `EVFILT_READ` eta `EVFILT_WRITE` (`EV_CLEAR`) atxikitzen dira, hurrengo `submit_wait` biran bidalketa-tarte handian erregistratzen dira; egoera-egonkorreko bidalketa-eta jasoetan aldaketa-erabilerik ez dago; eskuila-pastakiz `hio_reactor::Sock` partekatuen motorra, `Rc<SockReady>` nukle-erdiko cache-a zuzenean, bide beroan giltzarik. Bidalketa arrakastatsuen ondoren kontsumitu aurrenekoan zuzenean `set_registered(true)` idazten da, ez da `udata` deskodekatzen edo taula-bilketarik egiten, parekatutako iragazleen markakostua aldaketa-luzerarekiko menpekoa ez da; kontsumitu aurrenekoa `change_head` kursorraren bidez aurreratzen da, ez da amaiera-mugara mugitzen. Aurrenekoa parekatze-erdian moztu bada, parekatzea itxaronetan mantentzen da eta kontsumitu kopurua besterik ez ken egiten; soketa askatzeak bere aldaketetan hileta-marka bat jartzen du eta dagokion itxaron-eremua kendu, amaiera hurrengo bidalketan behin-behinean konprimitzen da, ez da soketa bakoitzeko gainerako indexuak berriro antolatzen.
- Zati-jakindarri berreturketako askapena: deskriptorea mailegatu dagoen zikloa itxita badago, askapen-eremuak dagokion zikloaren arabera taldeka lerratan jarri ohi dira; bira bakoitzan ziklo propioaren taldea besterik ez hartzen da, beste zikloen itxaronetan dauden askapen-eremuak ez dute eskaneatzean parte hartzen, galdu diren zikloen taldeak nukleoak osatu arte hileta honek askatu egiten ditu.
- Oinarrizko orrialde-eta lerrokatze egokitzapena: `getattrlistbulk`-en tarte handiko cache-a `hio_buf::page_byte()`-ra goiko alderantzera biribiltzen da, bolumen-informazioak `statfs`-ek bloke-tamaina eman gabe badago, oinarrizko orrialdera biratzen du; `F_PREALLOCATE` tarteak `hio_buf::io_align()`-ra (4 KiB baino eztxikiagoa ez den oinarrizko orrialdera) kanpoko alderantzera biribiltzen dira, ez da 4 KiB Apple Silicon-en orrialde-tamainatzat hartzen.
- Thread arteko piztea: `MacWake`-k partekatutako pizte-izena eta erregistratutako `EVFILT_USER` gordetzen ditu; helburu zikloa martxan dagoenean izena soilik aldatzen da, helburua loan edo lo-etekean dagoenean besterik ez `NOTE_TRIGGER` bidez kernelari sartzen da.
- Zerbitzu-kalitate kokapena: `MacTopo`-k `hw.perflevel*`-tik errendimendu- eta eraginkortasun-nukleak irakasten ditu, kokatzean `pthread` zerbitzu-kalitate maila ezartzen du, Mach cache-afinitate iradokia eranstasiz; gertaera-zikloak `QOS_CLASS_USER_INTERACTIVE` erabiltzen du, blokeatzen duen lan-hiletak `background_worker_init` bidez `QOS_CLASS_UTILITY` har dezake, nukleoak ukatzen duenean jasotako maila besterik ez mantentzen; disko-pilako langile-maila `hio_fsblock`-ek bere borondatean detektatzen du.
- Aukarako disko-pila: `hio_fsblock::FsPool` lehenengo fitxategi-eraketa egitean abiarazten da, lan-hileta `QOS_CLASS_USER_INITIATED` mailarekin errendimendu-nuklean egoertzen da, sinkrono iraintzeak elkartasun-erdiko oherketa-atzerapena ordatzeko saihesten; nuklea eta lan-hileta 128 byte lerrokatutako bi ekoizle-zenbakatzaile erriixa bidez komunikatzen dira, erriixa-eremuak cache-lerro bakar batean mugatuta (`FsOp` ≤ 48 byte, `SubJob` eta `DoneJob` ≤ 64 byte), aske `OpenPath` eta `IovSet` ontziak pilara berriro erabiltzeko itzultzen dira.
- Sinkronizatutako deseraiketa: `MacFile` eta `MacSock`-ren `Drop`-ek deitzen duen hiletan zuzenean deskritoreak eta prestutasun-erregistroak askatzen ditu lehenetsitako `file_drop` / `sock_drop` bidez, ez du zereginik esleitzen, eta ez da zikloaren exekuzioaren araberakoa.
- Ezaugarri-irismen zehatzak: `net`, `tcp`, `udp`, `uds`, `fs` bakoitza berez kontrolatzen da, primitiboak beharrean sartzen dira.

## Ezaugarri-kontrola

| Ezaugarri izena | Lotutako ezaugarriak | Gaitasun berriak |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Lehenetsita ezaugarri hutsak | Ez | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain` |
| `net` | Ez | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` partekatutako prest-taula |
| `tcp` | `net` | `TcpDriver` inplementazioa, `connectx`-aren bidezko konexioa, beektore bidezko bideta/jasotzea, `kevent64_s::data`-ren arabera kudeatutako pakete-jasotzea |
| `udp` | `net` | `UdpDriver` inplementazioa, 64 paketeen taldeka bideta/jasotzea, ECN bideta/jasotzea, konexiotako sokeeta helmuga-egiaztapena |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS`-ren bidezko kareta anitzeko transferentzia atomikoa) |
| `fs` | Ez | `MacFile`, `hio_fsblock`-en `FsOp`/`FsPool`, asinkro fitxategi-osasuna eta `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Ez | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/hodeiak) eta `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Ez | `ShmDriver` eta `MacShm` (`shm_open` + `mmap`) |
| `proc` | Ez | `ProcSpawnDriver` (`posix_spawnp` zerrenda zurian ondoratzea, `Suspend`/`Resume`/`Kill`) |
| `tty` | Ez | `TtyDriver` eta `MacRawGuard` |
| `signal` | Ez | `SignalDriver` eta `MacSignal` (`EVFILT_SIGNAL`) |

`fs` eta `tcp` aldi berean aktibatzean, `MacDriver`-k `SendFileDriver` inplementatzen du, Darwin `sendfile` bidez fitxategi-tarteak socketetara bidaltzeko.

## Fitxategi-kokapena

- `src/lib.rs`: moduluen antolaketa, ezaugarri-kontrolak eta crate erroan esportazio publikoak.
- `src/tune.rs`: plataforma-eragile orokorren ahoztaketa garbia: zerbitzu-kalitate maila-mapa, itxaron-muga gradu-araizko biribiltzea, `io_align` tarte-biribiltzea eta detekzio-iraulketa, Darwin ez den ostalari-biltegian sakon-mailegatzeak ahal dituzte.
- `src/topo.rs`: `MacTopo` topologia-irakurketa eta zerbitzu-kalitate kokapena, oinarrizko orrialde- eta bateria-baxu detekzioa, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: partekatutako pizte-izena eta `EVFILT_USER` pizte-inplementazioa `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` eta `kevent64` gertaera-zikloa, partekatutako prest-egoera `ReactorInner`; atxiki-zerrendak `change_head` kursorra eta hileta-markak erabiliz soketa banako mugitzeak kendu ditu, laguntzaile-purgaketa erregistroak `hio_posix::aux` berrerabiltzen du.
- `src/watch.rs`: direktorio-, prozesu-irtenbide- eta deskriptore zuto-lerrendako `WatchDriver` inplementazioa; slot-taulak `hio_slab::GenSlab` berrerabiltzen du, lerro-txertak altu bitziko watch-marka gordetzen du.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` inplementazioak, eta `NetDriver` / `NetStdDriver` partekatutako motorrerako bideraketa.
- `src/tcp.rs`: `TcpDriver` bideraketa, `connectx` lotura-eraketa, `sendfile` eta `StreamVecHost`-en `writev` sakabanatu bidalketa.
- `src/udp.rs`: `UdpDriver` bideraketa eta `UdpBatchHost`-en `recvmsg_x`/`sendmsg_x` talde-eragiketa eta pake-bakoitzeko iraulketa.
- `src/uds.rs`: `UdsDriver` bideraketa; Unix-eremu helbideak, loturak eta zahar bide birkudeaketa partekatutako motorrak eta `hio_posix::uds`-k ematen ditu.
- `src/fs.rs`: opako `MacFile` eskuila, `FsBlockHost` lotura, `FsDriver` eta `SendFileDriver` bideraketa; `file_alloc`-k disko-pilari eman aurretik tarteak `io_align`-ra biribiltzen ditu, disko-pila eta orokor fitxategi-eraketa `hio_fsblock`-etik datoz, POSIX fitxategi-laguntza `hio_posix`-tik.
- `src/fs_bulk.rs`: `FsBulkDirDriver`-en `getattrlistbulk` tarte-erdiko eskaneatzea eta bolumen-informazio irakurketa; tarte-erdiko cache-a oinarrizko orrialdera goiko alderantzera biribiltzen da.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` muntaketa-taulako argazkia eta alde batzuk batzea (`hio_trait::diff_mount_li` berrerabilera, gainerakoa eta gabe-tamaina aldaketak ez dira berriro-muntatzetzat kontatzen); eskuila-slota `hio_slab::GenSlab` berrerabiltzen du, bolumen bloke-tamaina ezean badago `hio_buf::page_byte()`-ra biratzen du.
- `examples/wake_cancel.rs`: thread arteko pizketa, laguntza-baliatzea, behin-behineko aurkepena eta inaktibo-birkudeaketa demostrazioa.

## Erabilerak eta interfazeak

Hurrengo adibide osagai eta martxan gailea `examples/wake_cancel.rs`-ren balioa du:

```rust
//! macOS gertaera-ziklo bateko hiletazain oherketa, laguntzaile-purgaketa eta atxikitutako bidalketak.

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

  /// Erakusketa baimendutako bidaltzailearen denbora-muga.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Bidaltzailearen bi oherketaren arteko tartea.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Erakusketa amaitzeko txiki-itxaron muga.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Ekoizleak oherketa bakoitzean sartzen dituen eremuen kopurua.
  const ITEM_CNT: usize = 3;

  /// Zikloak itxaron bakoitzaren aurretik eta ondoren purgatzen dituen laguntza-iturriak.
  struct DrainHook {
    /// Ekoizleak sartu baina zikloak oraindik askatu gabeko eremuen kopurua.
    pending: Arc<AtomicUsize>,
    /// Hook honek zikloaren bizitza-osasun osoan askatutako eremuen kopurua.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Erakusketa exekutzeko.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS-ek ezin du hileta-id finkatu, kokatzean aukeratutako nuklearen zerbitzu-kalitate maila eskatzen du,
    // eta bere ertzean Mach cache-afinitate iradokia eranstasiz.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Zikloak erreferentzia ahulak besterik ez ditu, iturriak bere bizitza-osasuna kudeatzen du.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // OS ohiko hiletak ez dute ziklorik, beraz oherketa-kontaketa goratzen dute besterik ez,
    // eta laguntzaile-purgaketarako lana sartzen dute.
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
    // Zikloak askean itzulitu aurretik iristen diren oherketak, hurrengo birak nukleo-gertaerarik
    // blokeatu-eragozkorriko eskaneaketa izatea besterik ez dute, beraz bidaltzaileak etengabe oheratzen du, benetan oherketa-gertaera bat biltzen da arte.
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

    // Oinarrizko eraikuntzak ez du nukleo-aldakerik atxikitzen, beraz purgaketak ezer ez du aurkezten。
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Mugatutako itxaronak, osatuta ez badago ere, denbora-eremua iragandakoan itzultzen du.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Aske berreskuraketak purgatutako irainetik geldo diren cache-ak askatzen ditu.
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

### Oinarrizko gidaria eta thread arteko pizketa

- `MacPlatform`-k `Platform` inplementatzen du, `probe_topo`-k `MacTopo` itzultzen du, `new_driver`-k uneko hiletari lotutako `Rc<MacDriver>` eta hiletazain igarotzeko `MacWake` sortzen du, eta ahal bada uneko hileta `QOS_CLASS_USER_INTERACTIVE`-ra ezartzen du. `MacDriver::new` baliozkotzat hartzen da; `new_with_tick`-k zuzenean itxaron-graduak jaso egiten ditu.
- `MacDriver`-k `IoDriver` inplementatzen du, `flush_submit`, `submit_wait`, `reclaim_idle` eta `local_wake` emanez. `submit_wait(None)` osaketa, oherketa edo seinalea itxaroten du, `Some(d)`-k itxaron-tartea mugatzen du; gradua instalatuta badu, ez-zerokun itxarona gradu-araizko goiko alderantzera biribiltzen da, gradurik instalatu gabe edo zerokun itxaronean tartea mantentzen da, `i32::MAX` segundo baino gehiagoko muga moztu egiten da.
- `MacDriver`-k gainera `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` eta `register_aux_drain` ditu. `net` aktibatzean `ready_live_cnt` eta `ready_seg_cnt` ematen ditu; `fs` aktibatzean `fs_pool_started` eta `fs_pool` ematen ditu.
- `AuxDrain::drain`-k zirkulu honetan prozesatutako sarrera kopurua itas dezake. `submit_wait`-k lo-etekean eta itulian berenba baliatzen du, beraz nukleo-threadtik sartutako sarrerak ez dute itxaron-timerik itxaron behar, beste threadek sartutako sarrerak piztearekin iristen dira.
- `MacWake`-k `RemoteWake` inplementatzen du, `wake` edozein threadean deitu daiteke. Eremua ixtean deialdia zer-egiteko bihurtzen da; helburu zikloa martxan dagoenean partekatutako izena soilik ezartzen da, helburua inaktiboan dagoenean `EVFILT_USER` pizten da.

### Topo-maketa detekzioa eta erloia

- `MacTopo`-k `Topology` inplementatzen du, `hw.nperflevels` eta `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` irakurrita, maila zeroa errendimendu-nuklo gisa eta gainerakoak eraginkortasun-nuklo gisa markatuz; zuhaitza ez dagoenean `hw.logicalcpu`, `hw.ncpu` eta `hw.physicalcpu`-ra itzulera egiten du.
- `pin_current`-ek nuklo-motaren arabera `QOS_CLASS_USER_INTERACTIVE` edo `QOS_CLASS_UTILITY` ezartzen du, eta `thread_affinity_policy`-kin cache afinitate-etiketak idazten ditu; `pin_verify`-k afinitate-estrategia irakurten du, kernelak ez bale baloratzean, thread bera zerbitzu-maila gogorarazpena erabiltzen du.
- `probe_page_byte`-k lehenago `hw.pagesize` irakurten du, porrotan `hio_buf::page_byte()`-ra biratzen du, gero 4 KiB-ra; `probe_low_power`-k `HIO_LOW_POWER` besterik ez irakurten du, ez badago edo `0` bada `false` da, detekzio-akatsak ez du begizta-lana akatsuan pizten.
- `profile_env`-k oinarrizko orrialdea, bateria-baxua eta aurretik-presetak `ProfileEnv`-tan biltzen ditu; macOS-ek ez du NUMA ezta cgroup ere, biak itxita mantentzen dira.
- `background_worker_init` zuzenean `hio_exec::BlockingCfg::with_worker_init`-ri pasatzen da; `MacDriver` sortzean uneko hileta interaktibo-maila ezartzen du primitibo bera erabiliz. Biak `pthread_set_qos_class_np` erabiltzen dute uneko hileta ezartzeko, porrotan jasotako maila mantentzen besterik ez da。
- `MacClock`-k `Clock` inplementatzen du, `now_ns` eta `mono_now_ns` `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` irakurten dituzte. Erlaia hau commpage-k ematen du, laginketa ez da sistemari deitu, eta prozesu bizi-aldian monotono mantentzen da.
- `platform` modula macOS eraikuntzak soilik dago, `IS_NATIVE` beti egia da.

### Hardware egokitzapen mailak

- Orrialde-tamaina `hw.pagesize`-ra begira, `io_align`-k `max(4 KiB, page_byte)` hartzen du; Apple Silicon-en 16 KiB orrialdeak zuzenean I/O cache-a eta aurretik-esleitutako tarteak mugatzen ditu.
- Gertaera-zikloak deitzailaren zehaztasun-itzarona gordetzen du lehenetsita; `new_with_tick` bidez ez-zeroko gradua sartuta badago, mugatutako muga gradu-araizko goiko alderantzera biribiltzen da, zerokun mugatik behin-behineko blokeatu-eragozkorriko eskaneaketa besterik ez egiten da.
- P/E nukleak `hw.perflevel*`-k zehazten ditu, ezean guztiak errendimendu-nukletzat hartzen dira; gertaera-zikloak interaktibo-maila hartzen du, blokeatzen duen hileta tresna-maila instalatu dezake, ezarpenak seguru porrotatu dezake exekuzioan, nukleari lotutako hiletak bere nukle-maila mantentzen du.
- Bateria-baxua abiarazleak `HIO_LOW_POWER` bidez adierazten du (hutsik ez eta `0` ez bada aktibatuta); markatuta badago runtime-ak `Interrupt` behartzen du eta NAPI itxiten du, macOS atzealdeak ez du bateria-egoera bera asmoz iragartzen.

### Socket orokorrak eta bufferak

`net` ezaugarria aktibatzea eskatzen du.

- `UnboundSock`-k ziklo batera ez lotutako deskriptorea bildzen du, `AsRawFd` eta `AsFd` inplementatuz; `domain` eta `sock_type` bidez protokolo-familia eta mota begiratu daitezke, eta nukloen artean balioan garraiatzen da.
- `MacSock` zikloak harrapatutako socketa da, `raw_fd`, `domain`, `sock_type` eta `AsRawFd` eskaintzen ditu. Mota hau ezin da threaden artean transferi, suntsitzean gero-sa berreskuratzen du.
- `MacBufPool` eta `MacManagedBuf` hurrenez hurren `hio_buf::ManagedBufPool` eta `ManagedBuf` mota-aliasak dira, beste atzealdeekin inplementazio bera partekatzen dute. Pilak `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` eta `mapped_byte_cnt` ematen ditu; cache-ak `len`, `cap`, `is_empty`, `class`, `as_slice` ematen ditu, eta `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` eta `SetLen` inplementatzen dituzte.
- `MacDriver`-k `NetDriver` inplementatzen du, eta hauek eskaintzen ditu: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` eta lehenetsitako `sock_drop`. Deskritore berriak guztiz blokeo-gabe, `FD_CLOEXEC` eta `SO_NOSIGPIPE` modura konfiguratzen dira, eta `SockCfg`-ren arabera helbide-berrerabilera, `TCP_NODELAY`, irteera-sarrera-mugetak eta `IPV6_V6ONLY` aplikatzen dira.
- Helbide-kodifikazioak `sin_len` edo `sin6_len` idazten du; deskodifikatzean, lehen helbide-familia eta balio berenbako luzera nahikoa den egiaztapena egiten da, gero eremuak irakurtzen dira.

### TCP transmisioa eta fitxategi-igorera

- `tcp` ezaugarria aktibatzean, `MacDriver`-k `TcpDriver` inplementatzen du: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` eta `tcp_shutdown`.
- `tcp_connect_with`-k lehenik `connectx` deitu eta lehen paketa SYN-arekin bidaltzeko saiatzen da; kernelak deialdia ukatzean ohiko `connect` eta igerera bideratu. Asinc konexioa osatzean `SO_ERROR`-kin arrakasta eta uka bereizten dira.
- Bektore-irakurketa/igorera `readv` eta `writev` erabiltzen ditu; 16 edo gutxiago `iovec` stackean jartzen dira, gehiago bada heap-ean mugitzen dira eta `IOV_MAX`-ekin mugatzen dira. `tcp_send_zc`-k Darwin-en ez du zero-copy bidea, `tcp_send`-kin berdin da.
- `tcp_recv_managed`-k gertaera-geroak dakartzan byte gogorarazpena irakurten du, beharrez bada `FIONREAD` eta `MSG_PEEK` batekin berrikus egiten du, gogorarazpenarekin tamainarik pixkarrenak pilako blokea mailegatzen du; gogorarazpena huts egiten badu, pilako blokea berreskuratu eta berriro loan uzten du.
- `fs` eta `tcp` aldi berean aktibatuta, `MacDriver::send_file_fd` eta `SendFileDriver::send_file_raw` `sendfile` erabiltzen dute fitxategi-tarteak garraiatzeko. Nukleoak `EAGAIN` edo seinale-interrupzioan ere aurreratutako byte kopurua idazten du, zikloak bertan oinarrituta desplazamendua aurreratzen du; zero-luzerako eskaera deitze aurretik zuzenean itzultzen da, ez-fluxu soketa batek `InvalidInput` ematen du。

### UDP artxo-prozesaketa eta ECN

`udp` ezaugarria aktibatzea eskatzen du.

- `MacDriver`-k `UdpDriver` inplementatzen du, konfigurazio sinkronikoak (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async paketa berriko eta artxo-irakurketa/igorera (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) eta ezblokeante bide azkarrak (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) barne hartzen ditu.
- Talde-erdiko goi-muga 64 datagramekoa da. `recvmsg_x` eta `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` bidez lehenengo erabileran iraganki izenatzen dira eta prozesu-ka cache-atzen dira; sinboloa ezean edo `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` itzultzen badu, pake-bakoitzeko `recvmsg` eta `sendmsg`-ra biratzen da. Arazketa-eraikuntzan `HIO_MAC_UDP_NO_MSG_X` ezartzen bada, iraulketa-bidea behartzen da, aldea prozesu-ka behin besterik irakurrita.
- `udp_send_connected` eta `try_send_connected` lotuta dagoen soketan helburu-helbidea utzten dute, XNU-ek `EISCONN`-ez helburu explicitoa ukatzeko saihesten.
- `MsghdrX` XNU-ren `struct msghdr_x` arabera deklaraturik dago, konpilazio-denborako asmendioak `msghdr` publikoko eremu baten desplazamendua eta osoko tamaina, lerrokatzea egitura horiaren mende finkatzen du.
- Jasotzaileak `IP_RECVTOS` edo `IPV6_RECVTCLASS` bidez paketa bakoitzeko trafiko-kategoria irakurten du, bi biten bidez ECN kode-puntua ateratzen da; `set_tos_ecn` `IP_TOS` eta `IPV6_TCLASS` idazten ditu.
- Konektatutako socketen artxo-igorera `getpeername` bidez kontrakoa irakurri eta paketa bakoitza alderatu egiten du, bat egiten ez bada `EISCONN` txerra ematen da, `sendmsg_x` konektatutako bide azkarran helbidea isildasunez utzi ez dezan.
- `set_gro` eskaera onartzen du baina ez du konbinatzea egiten, `gso_max_seg` 1 itas dezake; `udp_send_gso` segmentu bakoitza datagrama independentetzat artxo-deialdian ematen du.

### Unix domeinuko socketak

`uds` ezaugarria aktibatzea eskatzen du.

- `MacDriver`-k `UdsDriver` inplementatzen du, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` eta `uds_shutdown` eskaintzen ditu.
- Bidea ez hutsen fitxategi-sistemako bidea izan behar du: lehen bytea NUL den abstraktu izenak ukatzen dira, barruko NUL eta bideak amaiera NUL barne `sun_path` luzeran sartzen ez bada txerra ere; kodifikatzean `sun_len` idazten da, luzerak helbide-familia, bidea eta amaiera NUL estaltzen dituena.
- `uds_bind`-k `EADDRINUSE` aurkitzean lehen datagrama proba bidez bide horretara konektatzen saiatzen da: soilik socket-fitxategia eta `ECONNREFUSED` itulian dagoen zaharretako sarrera ezabatzen dira eta saioa egiten da, zaindari aktiboak, fitxategi arruntak, direktorioak eta lotura sinbolikoak berdin utzita.

### Lerro-eskulen berreturketako askapena

- Direktorio-lerroa eta muntaketa-lerroaren eskuilak zikloaren egoera mailegatu dagoenean desegonera daudenean, slotak eta deskriptorea hileta-lokal berreturketako ilarari eman egiten dira, hurrengo `submit_wait` bira itxita; deskriptorea `EV_DELETE` amaitu arte irekita mantentzen da, deskripzio-sinbolo bera erabiltzen duen lerro berria ez ezabatzeko.
- Soketa askapen-ilara hutsik badago, erreferentzia-ahul murrizketa eta jabe-aldereak gainditu egiten dira, aske birak ez du zatiketa horren kostua ordaintzen.

### Fitxategi-eragiketak eta disko-pila

`fs` ezaugarria aktibatzea eskatzen du.

- `MacFile`-k `raw_fd`, `AsRawFd` eta `Debug` eskaintzen ditu. Deskriptorea `Rc<OwnedFd>` gisa gordetzen da, zirkuluko eragiketa propioa klonatzen du, future cancelatu eta eremua baztertzean azken harrapilarriak ixten du.
- `hio_fsblock::FsPool` `MacDriver::fs_pool`-k beharrean abiarazten du. `submit`-k `FsFuture` itzultzen du, `submit_batch`-k sarrera-orduan antolatutako `Vec<FsFuture<R>>` itzultzen du, haien irteerak `(FsOutcome, R)` dira; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` eta `worker_qos` behaketa helburuz erabiltzen dira.
- `FsOp`-k `nop`, `callback`, eta deskriptorea eta bufferak bizirik mantentzea deileiari eskatzen zaizkion ezseguruen konstruktoreak `read_at`, `write_at` eskaintzen ditu. future goiz baztertzen bada errenako slot cancel-izena bidez txertatzen da, bazterturiko karga slotetik gertu gelditzen da, nukleo-threadak gertaera-osatzeak baliatzean askatuz.
- Nukloa eta lan-threadak artean 256 slot ekoizle-berriko kontsumitzaile-berriko bi errenak daude, bi eraketa indizeek bakoitza 128 byte cache-lerroa dute; lan-threadak loan sartu aurretik eta nukleo-threadak kanpa-jotze aurretik `SeqCst` hesiak exekutatzen dira, ARM64-n bidezki eta irakurketa berantzeratzeak piztea gal ez dezan. Lan-threadak eragiketa panic harrapatzen du eta akats-osatzea argitaratzen du, errenako slot ez gal daitezen.
- `MacDriver`-k `FsDriver` inplementatzen du: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, lehenetsitako `file_drop`, eta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin-ek ez du `O_DIRECT`, `Cap::direct_io` egia da, irekitzean `F_NOCACHE` deskriptorea erabiliz cache bateratua itxiten da, iradokia ukatuz irekiera porrotxeko; `no_cache` ahal dena cache-a ixteko. irakurketa-eta idazketa arruntak `pread` eta `pwrite` bidez lan-hiletari pasatzen dira, behin-behineko luzera `i32::MAX` ez igaroz; `O_APPEND` duten eskuilak `write` erabiltzen dute, XNU-ak `pwrite`-n gehigarriaren semantika utziko duelako.
- `file_sync`-ren `SyncMode::Data` eta `SyncMode::Barrier` `F_BARRIERFSYNC` bideratu, `SyncMode::Full` `F_FULLFSYNC` bideratu; bolua komandu hori eusten ez badu `fsync`-era itzuli. `fs_sync_dir`-k `O_DIRECTORY` bidez direktorioa irekitzen du eta `F_FULLFSYNC` exekutatzen du.
- `file_alloc`-k lehen `[off, off + len)` tarteak `io_align`-ra kanpoko alderantzera biribiltzen ditu, gero `F_PREALLOCATE` eta `F_PEOFPOSMODE` erabiliz helburu-amaierara esleitzen du, lehenago jarraitutasuna eskatuz, porrotan jarraitutasuna kentzen du eta berriro saiatzen da; biribiltzeak `i64::MAX`-gaindoan igarotzen bada, jatorrizko tarte mantentzen du eta muga-egiaztasunari ematen dio, jatorriz ere muga gainditzen zuen eskerekin sarrera baliogabea itzultzen du, ez da inguratu.
- `F_NOCACHE`-rekin irekitako deskriptoreak ez du cache bateratuan pasatzen, irakurketa-eta idazketa cache-ak eta fitxategi-tarteak `io_align` mugen artean egon behar dute; cache-ertzeak `hio_buf::AlignedBuf`-k ziurtatzen du, `file_advise`-k `F_RDAHEAD` txandagailuarekin jarraian irakurketa-aurrerakoa egiten du, `Advise::DontNeed` zuzenean itzultzen du.

### macOS ez diren xehetasun-eraikuntzak

macOS ez den helburutan ez da gidari-, sare- eta fitxategi-moduluak konpilatzen, `platform` modulea ez dago, crate-ak goiko module hutsa besterik ez du gordetzen. Goiko lan-gelak Linux, Windows eta bestelako inguruetan plataforma-arteko konpilazioa eta egiaztatzea osatu ditzake.
