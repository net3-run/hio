[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio exekuzio-garaiaren macOS backenda, `kqueue`-ren `kevent64` interfazearen oinarrian zuzenean inplementatua; nukleo bakarreko exekuzio-zikloari honako hauek ematen dizkiona: topologia eta zerbitzu kalitatearen kudeaketa, hileta-zeharkako esnatzea, socket prestutasun-cachea, TCP, UDP, Unix eskualdeko socketak eta eskatzean hasitako fitxategi-pila.

macOS-ek ez du `eventfd`, eta ezin du socket-entzat bidalketa asinkronorik egin. `hio_mac`-k `kqueue` deskritore bakarrarekin darama zikloa; bidalketa, bilketa eta esnatzea bide berean biltzen dira; fitxategi arruntak ezin dira `kqueue`-ren bidez abiarazi, eskatzean hasitako fitxategi-pilaren laneko hiletari uzten zaizkio.

## Ezaugarri nagusiak

- Deskriptore-berriko gertaera-zikloa: aurkepena, bilketa eta piztea `kqueue` berdinak partekatzen dituzte; aldaketak 128 artxopeka kernelari ematen zaizkio eta `EV_ERROR` erantzunak irakurten dira, gertaera-artxo muga ere 128 da.
- Muga-aktibatutako prestutasuna: lehen adopzioan `EVFILT_READ` eta `EVFILT_WRITE` (`EV_CLEAR`) aldian behinean gordetzen dira, hurrengo `submit_wait` biraren tarte-bidalketan erregistratzen dira; egoera egonkorrean ez dira aldaketa gehiago bidaltzen; socket bakoitza `Rc<SockReady>` nukleo bakarreko cachearekin zuzenean konektatuta dago, eta bide beroa blokeorik gabe da.
- Thread arteko piztea: `MacWake`-k partekatutako pizte-izena eta erregistratutako `EVFILT_USER` gordetzen ditu; helburu zikloa martxan dagoenean izena soilik aldatzen da, helburua loan edo lo-etekean dagoenean besterik ez `NOTE_TRIGGER` bidez kernelari sartzen da.
- Zerbitzu-maila kokapena: `MacTopo`-k `hw.perflevel*`-tik errendimendu-nukloak eta eraginkortasun-nukloak ateratzen ditu, kokatzean `pthread` zerbitzu-maila klasea ezartzen du eta Mach cache afinitate-gogorarazpenak erantsitzen ditu.
- Disko-pila aukeragarria: `FsPool`-ek lehen fitxategi-eragiketan hasten du; laneko hiletak `QOS_CLASS_USER_INITIATED`-ekin errendimendu-nukloan kokatzen dira, sinkrono-izpuren klaster-zeharkako esnatze-atzerapena saihesteko; nukleoa eta laneko hileta bi 128 byte-ko lerrokatutako ekoizle- eta kontsumitzaile bakarreko erraiei bidez komunikatzen dira, errai-slotak cache-lerro bakarrean mugatuta (`FsOp` ≤ 48 byte, `SubJob` eta `DoneJob` ≤ 64 byte); aske dauden `OpenPath` eta `IovSet` kutxak pilara itzultzen dira bererabiltzeko.
- Sinkronizatutako deseraiketa: `MacFile` eta `MacSock`-ren `Drop`-ek deitzen duen hiletan zuzenean deskritoreak eta prestutasun-erregistroak askatzen ditu lehenetsitako `file_drop` / `sock_drop` bidez, ez du zereginik esleitzen, eta ez da zikloaren exekuzioaren araberakoa.
- Ezaugarri-irismen zehatzak: `net`, `tcp`, `udp`, `uds`, `fs` bakoitza berez kontrolatzen da, primitiboak beharrean sartzen dira.

## Ezaugarri-kontrola

| Ezaugarri izena | Lotutako ezaugarriak | Gaitasun berriak |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Ezaugarri huts lehenetsia | Ez | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Ez | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, sokeeten prestutasun-taula |
| `tcp` | `net` | `TcpDriver` inplementazioa, `connectx`-aren bidezko konexioa, beektore bidezko bideta/jasotzea, `kevent64_s::data`-ren arabera kudeatutako pakete-jasotzea |
| `udp` | `net` | `UdpDriver` inplementazioa, 64 paketeen taldeka bideta/jasotzea, ECN bideta/jasotzea, konexiotako sokeeta helmuga-egiaztapena |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS`-ren bidezko kareta anitzeko transferentzia atomikoa) |
| `fs` | Ez | `MacFile`, `FsOp`, `FsPool`, asinkrono fitxategi multzo osoa eta `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Ez | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/hodeiak) eta `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Ez | `ShmDriver` eta `MacShm` (`shm_open` + `mmap`) |
| `proc` | Ez | `ProcSpawnDriver` (`posix_spawnp` zerrenda zurian ondoratzea, `Suspend`/`Resume`/`Kill`) |
| `tty` | Ez | `TtyDriver` eta `MacRawGuard` |
| `signal` | Ez | `SignalDriver` eta `MacSignal` (`EVFILT_SIGNAL`) |

`fs` eta `tcp` aldi berean aktibatzean, `MacDriver`-k `SendFileDriver` inplementatzen du, Darwin `sendfile` bidez fitxategi-tarteak socketetara bidaltzeko.

## Fitxategi-kokapena

- `src/lib.rs`: moduluen antolaketa, ezaugarri-kontrolak eta crate erroan esportazio publikoak.
- `src/error.rs`: `MacError` eta `io::Error`-ra bihurketa.
- `src/topo.rs`: `MacTopo` topo-maketa analisia eta zerbitzu-maila kokapena, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: partekatutako pizte-izena eta `EVFILT_USER` pizte-inplementazioa `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` eta `kevent64` gertaera-zikloa.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socket helbide-kodifikazioa eta prestutasun-begirada.
- `src/tcp.rs`: `TcpDriver`, `connectx` konexioak, bektore-irakurketa/igorera, kudeatutako jaso-paketeak eta `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` artxo-prozesaketa eta pakete-berrikus itzulera.
- `src/uds.rs`: `UdsDriver`, Unix domeinu helbide-kodifikazioa eta zaharretako bide-berreskuratzea.
- `src/fs_pool.rs`: `FsPool`, ekoizle-berriko kontsumitzaile-berriko errenak, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` eta `SendFileDriver`.
- `examples/wake_cancel.rs`: thread arteko pizketa, laguntza-baliatzea, behin-behineko aurkepena eta inaktibo-birkudeaketa demostrazioa.

## Erabilerak eta interfazeak

Hurrengo adibide osagai eta martxan gailea `examples/wake_cancel.rs`-ren balioa du:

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

### Oinarrizko gidaria eta thread arteko pizketa

- `MacPlatform`-k `Platform` inplementatzen du, `probe_topo`-k `MacTopo` itas dezake, `new_driver`-k kanpa-irratiari lotutako `Rc<MacDriver>` sortzen du eta thread arteko transferi daitekeen `MacWake`. `MacDriver::new` baliokidea da.
- `MacDriver`-k `IoDriver` inplementatzen du, `flush_submit`, `submit_wait`, `reclaim_idle` eta `local_wake` eskaintzen ditu. `submit_wait(None)` osatzea, piztea edo seinalea itxaraten du, `Some(d)` itxaroen muga egiten du; `i32::MAX` segundutan gainditzen diren itxaroenak mozkor egiten dira.
- `MacDriver`-k `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` eta `register_aux_drain` ere baditu. `net` aktibatzean `ready_live_cnt`, `ready_seg_cnt`; `fs` aktibatzean `fs_pool_started` eta `fs_pool` eskaintzen dira.
- `AuxDrain::drain`-k zirkulu honetan prozesatutako sarrera kopurua itas dezake. `submit_wait`-k lo-etekean eta itulian berenba baliatzen du, beraz nukleo-threadtik sartutako sarrerak ez dute itxaron-timerik itxaron behar, beste threadek sartutako sarrerak piztearekin iristen dira.
- `MacWake`-k `RemoteWake` inplementatzen du, `wake` edozein threadean deitu daiteke. Eremua ixtean deialdia zer-egiteko bihurtzen da; helburu zikloa martxan dagoenean partekatutako izena soilik ezartzen da, helburua inaktiboan dagoenean `EVFILT_USER` pizten da.

### Topo-maketa detekzioa eta erloia

- `MacTopo`-k `Topology` inplementatzen du, `hw.nperflevels` eta `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` irakurrita, maila zeroa errendimendu-nuklo gisa eta gainerakoak eraginkortasun-nuklo gisa markatuz; zuhaitza ez dagoenean `hw.logicalcpu`, `hw.ncpu` eta `hw.physicalcpu`-ra itzulera egiten du.
- `pin_current`-ek nuklo-motaren arabera `QOS_CLASS_USER_INTERACTIVE` edo `QOS_CLASS_UTILITY` ezartzen du, eta `thread_affinity_policy`-kin cache afinitate-etiketak idazten ditu; `pin_verify`-k afinitate-estrategia irakurten du, kernelak ez bale baloratzean, thread bera zerbitzu-maila gogorarazpena erabiltzen du.
- `MacClock`-k `Clock` inplementatzen du, `now_ns` eta `mono_now_ns` `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` irakurten dituzte. Erlaia hau commpage-k ematen du, laginketa ez da sistemari deitu, eta prozesu bizi-aldian monotono mantentzen da.
- `platform` modula macOS eraikuntzak soilik dago, `IS_NATIVE` beti egia da.

### Socket orokorrak eta bufferak

`net` ezaugarria aktibatzea eskatzen du.

- `UnboundSock`-k ziklo batera ez lotutako deskriptorea bildzen du, `AsRawFd` eta `AsFd` inplementatuz; `domain` eta `sock_type` bidez protokolo-familia eta mota begiratu daitezke, eta nukloen artean balioan garraiatzen da.
- `MacSock` zikloak harrapatutako socketa da, `raw_fd`, `domain`, `sock_type` eta `AsRawFd` eskaintzen ditu. Mota hau ezin da threaden artean transferi, suntsitzean gero-sa berreskuratzen du.
- `MacBufPool`-k `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` eta `mapped_byte_cnt` eskaintzen ditu; `MacManagedBuf`-k `len`, `cap`, `is_empty`, `class`, `as_slice` eskaintzen ditu, eta `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` eta `SetLen` inplementatzen ditu.
- `MacDriver`-k `NetDriver` inplementatzen du, eta hauek eskaintzen ditu: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` eta lehenetsitako `sock_drop`. Deskritore berriak guztiz blokeo-gabe, `FD_CLOEXEC` eta `SO_NOSIGPIPE` modura konfiguratzen dira, eta `SockCfg`-ren arabera helbide-berrerabilera, `TCP_NODELAY`, irteera-sarrera-mugetak eta `IPV6_V6ONLY` aplikatzen dira.
- Helbide-kodifikazioak `sin_len` edo `sin6_len` idazten du; deskodifikatzean, lehen helbide-familia eta balio berenbako luzera nahikoa den egiaztapena egiten da, gero eremuak irakurtzen dira.

### TCP transmisioa eta fitxategi-igorera

- `tcp` ezaugarria aktibatzean, `MacDriver`-k `TcpDriver` inplementatzen du: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` eta `tcp_shutdown`.
- `tcp_connect_with`-k lehenik `connectx` deitu eta lehen paketa SYN-arekin bidaltzeko saiatzen da; kernelak deialdia ukatzean ohiko `connect` eta igerera bideratu. Asinc konexioa osatzean `SO_ERROR`-kin arrakasta eta uka bereizten dira.
- Bektore-irakurketa/igorera `readv` eta `writev` erabiltzen ditu; 16 edo gutxiago `iovec` stackean jartzen dira, gehiago bada heap-ean mugitzen dira eta `IOV_MAX`-ekin mugatzen dira. `tcp_send_zc`-k Darwin-en ez du zero-copy bidea, `tcp_send`-kin berdin da.
- `tcp_recv_managed`-k gertaera-geroak dakartzan byte gogorarazpena irakurten du, beharrez bada `FIONREAD` eta `MSG_PEEK` batekin berrikus egiten du, gogorarazpenarekin tamainarik pixkarrenak pilako blokea mailegatzen du; gogorarazpena huts egiten badu, pilako blokea berreskuratu eta berriro loan uzten du.
- `fs` eta `tcp` aldi berean aktibatzean, `MacDriver::send_file_fd` eta `SendFileDriver::send_file_raw` `sendfile` erabiltzen dute fitxategi-tarteak garraiatzeko. Kernelak `EAGAIN` edo seinale-ebakitzean aurreratutako byte kopurua idazten du, zikloak hori oinarri du desplazamendua aurreratzeko; zero luzerako eskaerak deialdia aurretik berenba itas diezazkete.

### UDP artxo-prozesaketa eta ECN

`udp` ezaugarria aktibatzea eskatzen du.

- `MacDriver`-k `UdpDriver` inplementatzen du, konfigurazio sinkronikoak (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async paketa berriko eta artxo-irakurketa/igorera (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) eta ezblokeante bide azkarrak (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) barne hartzen ditu.
- Artxo muga 64 datagrama da. `recvmsg_x` eta `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` bidez lehen erabileran deskribatu eta prozesu-mailan cachekatzen dira; symbola falta edo `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` itulian paketa-berrikus `recvmsg` eta `sendmsg`-ra itzulera egiten da. Debug eraikuntzek `HIO_MAC_UDP_NO_MSG_X` ezartzeak itzulera-bidea behartzen du.
- `MsghdrX` XNU-ren `struct msghdr_x` arabera deklaraturik dago, konpilazio-denborako asmendioak `msghdr` publikoko eremu baten desplazamendua eta osoko tamaina, lerrokatzea egitura horiaren mende finkatzen du.
- Jasotzaileak `IP_RECVTOS` edo `IPV6_RECVTCLASS` bidez paketa bakoitzeko trafiko-kategoria irakurten du, bi biten bidez ECN kode-puntua ateratzen da; `set_tos_ecn` `IP_TOS` eta `IPV6_TCLASS` idazten ditu.
- Konektatutako socketen artxo-igorera `getpeername` bidez kontrakoa irakurri eta paketa bakoitza alderatu egiten du, bat egiten ez bada `EISCONN` txerra ematen da, `sendmsg_x` konektatutako bide azkarran helbidea isildasunez utzi ez dezan.
- `set_gro` eskaera onartzen du baina ez du konbinatzea egiten, `gso_max_seg` 1 itas dezake; `udp_send_gso` segmentu bakoitza datagrama independentetzat artxo-deialdian ematen du.

### Unix domeinuko socketak

`uds` ezaugarria aktibatzea eskatzen du.

- `MacDriver`-k `UdsDriver` inplementatzen du, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` eta `uds_shutdown` eskaintzen ditu.
- Bidea ez hutsen fitxategi-sistemako bidea izan behar du: lehen bytea NUL den abstraktu izenak ukatzen dira, barruko NUL eta bideak amaiera NUL barne `sun_path` luzeran sartzen ez bada txerra ere; kodifikatzean `sun_len` idazten da, luzerak helbide-familia, bidea eta amaiera NUL estaltzen dituena.
- `uds_bind`-k `EADDRINUSE` aurkitzean lehen datagrama proba bidez bide horretara konektatzen saiatzen da: soilik socket-fitxategia eta `ECONNREFUSED` itulian dagoen zaharretako sarrera ezabatzen dira eta saioa egiten da, zaindari aktiboak, fitxategi arruntak, direktorioak eta lotura sinbolikoak berdin utzita.

### Fitxategi-eragiketak eta disko-pila

`fs` ezaugarria aktibatzea eskatzen du.

- `MacFile`-k `raw_fd`, `AsRawFd` eta `Debug` eskaintzen ditu. Deskriptorea `Rc<OwnedFd>` gisa gordetzen da, zirkuluko eragiketa propioa klonatzen du, future cancelatu eta eremua baztertzean azken harrapilarriak ixten du.
- `FsPool` `MacDriver::fs_pool` bidez beharrean hasten da. `submit`-k `FsFuture` itas dezake, `submit_batch`-k sarrera-orduan dagoen `Vec<FsFuture<R>>` itas dezake, irteerak `(FsOutcome, R)` dira; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` eta `worker_qos` behatzerako erabiltzen dira.
- `FsOp`-k `nop`, `callback`, eta deskriptorea eta bufferak bizirik mantentzea deileiari eskatzen zaizkion ezseguruen konstruktoreak `read_at`, `write_at` eskaintzen ditu. future goiz baztertzen bada errenako slot cancel-izena bidez txertatzen da, bazterturiko karga slotetik gertu gelditzen da, nukleo-threadak gertaera-osatzeak baliatzean askatuz.
- Nukloa eta lan-threadak artean 256 slot ekoizle-berriko kontsumitzaile-berriko bi errenak daude, bi eraketa indizeek bakoitza 128 byte cache-lerroa dute; lan-threadak loan sartu aurretik eta nukleo-threadak kanpa-jotze aurretik `SeqCst` hesiak exekutatzen dira, ARM64-n bidezki eta irakurketa berantzeratzeak piztea gal ez dezan. Lan-threadak eragiketa panic harrapatzen du eta akats-osatzea argitaratzen du, errenako slot ez gal daitezen.
- `MacDriver`-k `FsDriver` inplementatzen du: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, lehenetsitako `file_drop`, eta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin-en ez dago `O_DIRECT`, `direct_supported` egia itas dezake, irekitzean `F_NOCACHE` bidez deskriptoraren unifikatutako buffer-kachea ixten da, gogorarazpena ukatzean irekita huts egiten da; `no_cache` ahal den neurrian kachea ixten saiatzen da. Irakurketa/igorera arruntak `pread` eta `pwrite` bidez lan-threadari ematen zaizkio, unitateko luzera ez da `i32::MAX` gainditzen; `O_APPEND` duen eremua `write` erabiltzen du, XNU `pwrite`-n gehikuntza semantika gal baitu.
- `file_sync`-ren `SyncMode::Data` eta `SyncMode::Barrier` `F_BARRIERFSYNC` bideratu, `SyncMode::Full` `F_FULLFSYNC` bideratu; bolua komandu hori eusten ez badu `fsync`-era itzuli. `fs_sync_dir`-k `O_DIRECTORY` bidez direktorioa irekitzen du eta `F_FULLFSYNC` exekutatzen du.
- `file_alloc` `F_PREALLOCATE` eta `F_PEOFPOSMODE` erabiltzen du helburu-amaierara izendatzeko, lehenik jarraituasuna eskatzen du, huts egitean jarraituasuna kenduta saioa egiten du; `file_advise` `F_RDAHEAD` bidez sekuentzial irakurketa aurretik kontrolatzen du, `Advise::DontNeed` berenba itas dezake.

### macOS ez diren xehetasun-eraikuntzak

macOS ez diren helburuetan gidaria, sare eta fitxategi modulak ez dira konpilatzen, `MacError` eta `From<MacError> for io::Error` soilik esportatzen dira, `platform` modula ez dago. Gainerako espazioak beraz Linux, Windows etab. inguruneetan plataforma arteko konpilaketa eta egiaztapena osatu dezakete.
