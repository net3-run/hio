[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

La macOS-retroa modulo de la hio-runtimo, rekte konstruita sur la `kevent64`-interfaco de `kqueue`, liveras al la ununukla ekzeka cirklo topologion kaj servisqualitatan administradon, interfadenajn vekojn, soklan pretkaŝmemoron, TCP, UDP, Unix-domajnajn soklojn kaj laŭbezon lanĉeblan dosierpulon.

macOS ne havas `eventfd`, kaj ne eblas fari asinkronan submeton por sokloj. `hio_mac` portas la cirklon per unu `kqueue`-priskribilo; submeto, rikolto kaj veko konverĝas al la sama vojo; ordinariaj dosieroj ne povas esti movataj per `kqueue`, do ili estas transdonataj al la laŭbezon lanĉita dosierpula fadeno.

## Kernaj trajtoj

- Unu-priskribila eventociklo: submeto, rikolto kaj vekado komumas unun `kqueue`-n; ŝanĝoj estas enigitaj al la kerno en grupoj de 128 kaj legante `EV_ERROR`-respondojn; la grupo-supro por eventoj ankaŭ estas 128.
- Preteco rando-triggerita: ĉe la unua adopto provizore konserviĝas `EVFILT_READ` kaj `EVFILT_WRITE` (`EV_CLEAR`), kiu submetiĝas kiel grupa registrado kun la sekva `submit_wait`; en stabila stato en- kaj elsendo ne plu submetas ŝanĝojn; ĉiu soklo rekte konektas al la ununukla `Rc<SockReady>`-kaŝmemoro, la varma vojo estas sen ŝlosa.
- Intertrada vekado: `MacWake` tenas komunan vekflagon kaj enskribitan `EVFILT_USER`; kiam la celo-ciklo ekzekutas, nur la flago estas ŝangita; nur kiam la celo dormas aŭ baldaŭ dormos, `NOTE_TRIGGER` eniras la keron.
- Servokvalita disponigo: `MacTopo` analizas `hw.perflevel*` por trovi performancajn kaj efikajn nukleojn; ĉe disponigo la `pthread`-servokvalitklaso estas agordata kaj Mach-kaŝmemor-afinita indiko estas aldonata.
- Elektebla diska pulo: `FsPool` lanĉiĝas ĉe la unua dosiera operaco; la laborfadenlo loĝas en la rendaj nukoj per `QOS_CLASS_USER_INITIATED`, evitante ke sinkronaj ekpafoj pagu interklustan veklatencon; la kerno kaj la laborfadenlo komunikas per du 128-bajtaj kunordigitaj unuproducentaj-unukonsumantaj ringoj; ringaj lokoj limiĝas al unu kaŝmemora linio (`FsOp` ≤ 48 bajtoj, `SubJob` kaj `DoneJob` ≤ 64 bajtoj), senaktivaj `OpenPath` kaj `IovSet`-kesto recikligiĝas en la pulon por reuzo.
- Sinkrona disfalo: la `Drop` de `MacFile` kaj `MacSock` rekte per la defaŭltaj `file_drop` / `sock_drop` liberas la priskribilojn kaj preta registrojn en la vokanta fadeno, ne asignas taskojn, ne dependas de la funkcianta cirklo.
- Perpendikulaj funkciaj tranĉaĵoj: `net`, `tcp`, `udp`, `uds`, `fs` estas ĉiuje pordigitaj kaj la koncernaj primumoj estas enigitaj laŭ peto.

## Funkciaj pordoj

| Nomo de eco | Kunligite aktivigita | Nova kapablo                                                                                         |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Defaŭta malplena eco | Neniun | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net`      | Neniun | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, soketa preteco-tabelo                      |
| `tcp`      | `net`    | implemento de `TcpDriver`, konekto per `connectx`, vektoraj send-ricevo, administrita ricevo laŭ indiko de `kevent64_s::data` |
| `udp`      | `net`    | implemento de `UdpDriver`, send-ricevo de 64 pakaĵoj, send-ricevo de ECN, celadreso-verifo de konekta soketo |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (atomia transigo de pluraj manipuloj per `SCM_RIGHTS`)            |
| `fs`       | Neniun | `MacFile`, `FsOp`, `FsPool`, kompleta asinkrona dosierservo kaj `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Neniun | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/tubo) kaj `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Neniun | `ShmDriver` kaj `MacShm` (`shm_open` + `mmap`)                                                        |
| `proc`     | Neniun | `ProcSpawnDriver` (heredo de permeslisto per `posix_spawnp`, `Suspend`/`Resume`/`Kill`)              |
| `tty`      | Neniun | `TtyDriver` kaj `MacRawGuard`                                                                        |
| `signal`   | Neniun | `SignalDriver` kaj `MacSignal` (`EVFILT_SIGNAL`)                                                      |

Kiam `fs` kaj `tcp` estas samtempe ŝaltitaj, `MacDriver` plue realigas `SendFileDriver`, kiu per Darwin `sendfile` metas dosieran intervallon en soketon.

## Dosiera agordo

- `src/lib.rs`: modulara ordo, funkcio-pordoj kaj publikaj eksportoj ĉe la crate-rako.
- `src/error.rs`: `MacError` kaj konvertado al `io::Error`.
- `src/topo.rs`: `MacTopo`-topologia analizo kaj servokvalita disponigo, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: komunaj vekaj flagoj kaj `EVFILT_USER`-vekigo kiel `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` kaj la `kevent64`-eventociklo.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, soketa adresa kodigo kaj preta-atreo.
- `src/tcp.rs`: `TcpDriver`, `connectx`-kunligo, vektura send-recevo, administrata ricevado kaj `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x`-gruptraktado kaj paŝo-paŝa retro.
- `src/uds.rs`: `UdsDriver`, Unix-doma adresa kodigo kaj forigo de malnovaj vojoj.
- `src/fs_pool.rs`: `FsPool`, unu-produkanto-unu-konsumanto ringoj, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` kaj `SendFileDriver`.
- `examples/wake_cancel.rs`: demo de intertrada vekado, helpa malplenigo, provizora submeto kaj libera rikolto.

## Uzo kaj interfaco

La jena plene funkciuma ekzemplo korespondas al `examples/wake_cancel.rs`:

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

### Bazaj motoroj kaj intertrada vekado

- `MacPlatform` realigas `Platform`; `probe_topo` redonas `MacTopo`; `new_driver` kreas al la nuna trado ligitan `Rc<MacDriver>`-n kaj intertrade transigeblan `MacWake`-n. `MacDriver::new` estas ekvivalente uzebla.
- `MacDriver` realigas `IoDriver` kaj provizas `flush_submit`, `submit_wait`, `reclaim_idle` kaj `local_wake`. `submit_wait(None)` atendas ĝis fino, vekado aŭ signalo; `Some(d)` limas la atendantemon; tempo-superiro super `i32::MAX` sekundoj estas troncigata.
- `MacDriver` ankaŭ havas `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` kaj `register_aux_drain`. Post ŝaltado de `net` oni havas `ready_live_cnt` kaj `ready_seg_cnt`; post ŝaltado de `fs` oni havas `fs_pool_started` kaj `fs_pool`.
- `AuxDrain::drain` redonas la nombron de tiurondaj prilaboritaj eroj. `submit_wait` malplenigas la registritajn fontojn antaŭ dormado kaj post reveno, do eroj ŝovitaj de la kerna trado bezonas ne atendi la horloĝon, kaj eroj ŝovitaj de aliaj tradoj alvenas kun la vekado.
- `MacWake` realigas `RemoteWake`; `wake` eblas enigi en iu trado. Post fermito de la tenilo la enligo fariĝas nulo-ago; kiam la celo-ciklo ekzekutas nur la komunaj flagoj estas agorditaj, kaj `EVFILT_USER` estas aktigata nur kiam la celo estas libera.

### Topologia esplorado kaj horloĝo

- `MacTopo` realigas `Topology`; ĝi legas `hw.nperflevels` kaj `hw.perflevel{level}.logicalcpu` respektive `hw.perflevel{level}.physicalcpu`, markante nivelon nulon kiel performancajn nukleojn kaj la ceterajn kiel efikajn; se tiu arbo mankas, oni reiras al `hw.logicalcpu`, `hw.ncpu` kaj `hw.physicalcpu`.
- `pin_current` agordas `QOS_CLASS_USER_INTERACTIVE` aŭ `QOS_CLASS_UTILITY` laŭ la nuklea tipo kaj skribas kaŝmemor-afinitan etikedon per `thread_affinity_policy`; `pin_verify` legas ree la afinitan politikon; se la kerno ne subtenas interagon, oni uzas la servokvalitan indikon de la nuna trado.
- `MacClock` realigas `Clock`; `now_ns` kaj `mono_now_ns` ambaŭ legas `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Tiu horloĝo estas provizita de commpage; elprovado ne eniras sisteman alvokon kaj restas monotona dum la vivo da la procezo.
- La `platform`-modulo ekzistas nur en macOS-konstruoj; `IS_NATIVE` estas ĉiam vera.

### Universalaj soketoj kaj nebuloj

La `net`-funkcio estas necesa.

- `UnboundSock` enkapsulas priskribilon, kiu ankoraŭ ne apartenas al iu cirklo; ĝi realigas `AsRawFd` kaj `AsFd`; per `domain` kaj `sock_type` oni povas vidi la protokolan familion kaj tipon, kaj ĝi migras laŭ valoro inter nukleoj.
- `MacSock` estas soketo jam akceptita de la cirklo; ĝi provizas `raw_fd`, `domain`, `sock_type` kaj `AsRawFd`. Tiu tipo ne estas intertrade uzebla; ĉe malkonstruo la preta-ŝlosilelo estas redonita.
- `MacBufPool` provizas `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` kaj `mapped_byte_cnt`; `MacManagedBuf` provizas `len`, `cap`, `is_empty`, `class`, `as_slice` kaj realigas `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` kaj `SetLen`.
- `MacDriver` realigas `NetDriver`, provante `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` kaj la defaŭlta `sock_drop`. Novaj priskribiloj unue estas agataj kiel neblokaj, `FD_CLOEXEC` kaj `SO_NOSIGPIPE`, kaj laŭ `SockCfg` aplikiĝas adres-reuzo, `TCP_NODELAY`, en- kaj elsendaj bufraroj kaj `IPV6_V6ONLY`.
- Adresa kodigo skribas en `sin_len` aŭ `sin6_len`; ĉe malkodo oni unue kontrolas ke la longo sufiĉas kovri la adresan familion kaj la koncernan varianton, poste legas la kampojn.

### TCP-transporto kaj dosierumsendo

- Post ŝaltado de `tcp`, `MacDriver` realigas `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` kaj `tcp_shutdown`.
- `tcp_connect_with` preferas voki `connectx` kaj sendi la unuan pakaĵon kun la SYN; se la kerno rifuzas la alvokon, oni reiras al ordinaran `connect` kun sendado. Post asinkrona kunligo `SO_ERROR` distingas sukceson de rifuzo.
- Vektura sendado kaj ricevado uzas `readv` kaj `writev`; ĝis 16 `iovec`-oj estas sur la stako, super tio ili estas movitaj al la kujo kaj limitataj de `IOV_MAX`. `tcp_send_zc` ne havas nulkopilan vojon en Darwin kaj estas sama kiel `tcp_send`.
- `tcp_recv_managed` legas la bajtan indicon kunportitan de la preta evento; se necese, `FIONREAD` kaj unu `MSG_PEEK` servas por kontroli, poste la plej malgranda pulblogo estas pruntata laŭ la indiko; se la indiko ne kongruas, la pulblogo estas redonata kaj oni redis dordas.
- Kiam `fs` kaj `tcp` estas samtempe ŝaltitaj, `MacDriver::send_file_fd` kaj `SendFileDriver::send_file_raw` uzas `sendfile` por transloki dosieran intervallon. La kerno skribas ankaŭ la jam progresigitajn bajtojn ĉe `EAGAIN` aŭ signalinterrompo; la cirklo laŭ tio avancas la ofseton; nula-longa peto reiras antaŭ la alvoko.

### UDP-Gruptraktado kaj ECN

La `udp`-funkcio estas necesa.

- `MacDriver` realigas `UdpDriver`, kiu enhavas sinkronan agordon (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinkronan unupakaĵan kaj grupan sendadon/recevadon (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) kaj ne-blokan rapidvojon (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- La grupo-supro estas 64 datogramoj. `recvmsg_x` kaj `sendmsg_x` estas solvitaj per `dlsym(RTLD_DEFAULT, ...)` je la unua uzo kaj kaŝitaj laŭ procezo; se la simbolo mankas aŭ redonas `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, oni reiras paŝo-paŝe al `recvmsg` kaj `sendmsg`. En debuga konstruo, agordo de `HIO_MAC_UDP_NO_MSG_X` forcie uzas la retro-vojon.
- `MsghdrX` estas deklarita laŭ la XNU `struct msghdr_x`; kompila epoko-aserto fiksas ĉiun kampan ofseton de la publika `msghdr` kune kun la tuta grandeco kaj aliĝo al tiu strukturo.
- La ricevanta flanko legas la pakaĵan trafikan klason per `IP_RECVTOS` aŭ `IPV6_RECVTCLASS` kaj prenas la malsuprajn du bitojn kiel ECN-kodon; `set_tos_ecn` skribas en `IP_TOS` kaj `IPV6_TCLASS` respektive.
- Grupsendado per kunligita soketo unue legas la kromflankon per `getpeername` kaj komparas pakaĵon post pakaĵo; nekonformeco raportas `EISCONN`, evitante ke `sendmsg_x` silente ignoru la celan adreson sur la kunliga rapidvojo.
- `set_gro` akceptas la peton sed ne faras kunigon; `gso_max_seg` redonas 1; `udp_send_gso` donas ĉion segmenton kiel sendependan datagramon al la grupo-alvoko.

### Unix-domanaj soketoj

La `uds`-funkcio estas necesa.

- `MacDriver` realigas `UdsDriver` kaj provizas `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` kaj `uds_shutdown`.
- La vojo devas esti ne-vacia dosiersista vojo: abstraktaj nomoj kun unua NUL-byto estas rifuzitaj, internaj NUL-oj kaj vojoj kun fina NUL kiuj ne eniras en la `sun_path`-longon ankaŭ eraras; ĉe kodigo oni skribas `sun_len`, kies longo kovras la adresan familion, la vojon kaj la finan NUL-on.
- `uds_bind`, renkontante `EADDRINUSE`, unue provas datagraman sondon al tiu vojo: nur malnovaj eroj, kiuj ankoraŭ estas soketa dosiero kaj redonas `ECONNREFUSED`, estas forigitaj kaj provitaj denove; aktiva aŭskultanto, ordinaj dosieroj, dosierumoj kaj simbolaj ligoj restas seneŝanĝaj.

### Dosieraj operacioj kaj diska pulo

La `fs`-funkcio estas necesa.

- `MacFile` provizas `raw_fd`, `AsRawFd` kaj `Debug`. La priskribilo estas stocita kiel `Rc<OwnedFd>`; envoja operacio tenas sian klonon, kaj post nuligo de la futuro kaj ĵetado de la tenilo la lasta tenilo fermas ĝin.
- `FsPool` estas komencata laŭ peto de `MacDriver::fs_pool`. `submit` redonas `FsFuture`; `submit_batch` redonas `Vec<FsFuture<R>>` ordenite laŭ eniga vico, kies eliroj estas `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` kaj `worker_qos` servas por observado.
- `FsOp` provizas `nop`, `callback` kaj la nesecurajn konstruilojn `read_at` kaj `write_at`, kiuj postulas de la alvokanto ke la priskribilo kaj nebulo restu vivantaj. Se la futuro estas frue ĵetita, la ringa ŝlosilela nuligo-flago kurcircirculas, kaj la forlasita ŝarĝo haltas ĉe la ŝlosilelo kaj estas liberigata de la kerna trado ĉe la malplenigo de la fin-eventoj.
- Inter la kerna trado kaj la laboraj tradoj estas du 256-ŝlosilelaj unu-produkanto-unu-konsumanto ringoj; la du indicoj okupas po unu 128-bajtajan kaŝmemoran vicon; antaŭ dormigo de la labora trado kaj antaŭ la kerna trado bati la sonĝelon, oni efikas `SeqCst`-ĉion, evitante sur ARM64 ke stoko kaj ŝarĝo estu reordigitaj kaj vekado estu perdita. La labora trado kaptas operaciajn panikojn kaj publikigas eraran finon, evitante ke ringa ŝlosilelo estu perpetue perdita.
- `MacDriver` realigas `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, la defaŭlta `file_drop`, kaj `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin ne havas `O_DIRECT`; `direct_supported` redonas veran, kaj ĉe malfermo `F_NOCACHE` estas uzata por fermi la unuan bufluan kaŝmemoron de la priskribilo; rifuzo de tiu indiko igus la malfermon fiaski; `no_cache` nur elprovas fermi la kaŝmemoron. Ordinara legado kaj skribado estas transdonitaj al laboraj tradoj per `pread` respektive `pwrite`, unufoja longo ne superas `i32::MAX`; teniloj kun `O_APPEND` uzas `write` anstataŭe, ĉar XNU forlasas la aldonan semantikon sur `pwrite`.
- Ĉe `file_sync`, `SyncMode::Data` kaj `SyncMode::Barrier` uzas `F_BARRIERFSYNC`, `SyncMode::Full` uzas `F_FULLFSYNC`; se la volumo ne subtenas la koncernan ordenon, oni reiras al `fsync`. `fs_sync_dir` malfermas la dosierumon per `O_DIRECTORY` kaj poste faras `F_FULLFSYNC`.
- `file_alloc` uzas `F_PREALLOCATE` kaj `F_PEOFPOSMODE` por anticipe rezervi ĝis la celfinaĵo, unue postulas kontinuecon, kaj post malsukceso forigas la kontinuecon kaj provas denove; `file_advise` uzas `F_RDAHEAD` por ŝalti ordan antaŭlegadon; `Advise::DontNeed` reiras rekte.

### Ne-macOS kruckonstruado

Sub ne-macOS celoj ne estas konstruitaj la motoraj, retaj kaj dosieraj moduloj; oni eksportas nur `MacError` kaj `From<MacError> for io::Error`, kaj la `platform`-modulo ne ekzistas. La supera laborarejo do povas kompleti transversan platforman kompiladon kaj kontrolojn sub Linux, Windows ktp.
