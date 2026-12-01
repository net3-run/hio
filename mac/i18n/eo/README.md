# hio_mac

La macOS-malantaŭa parto de la hio-ruldaŭro, rekte realigita sur la `kevent64`-interfaĵo de `kqueue`, provas al la unukerna ekzeka ciklo topologion kaj servokvalit-administradon, interŝiran vekadon, sokelan prestadekon, TCP, UDP, Unix-domenajn sokelojn kaj laŭ-bezonan dosierpulvoron.

macOS ne havas `eventfd` kaj ne eblas fari asinkronan submeton al sokeloj. `hio_mac` tenas la ciklon per unu `kqueue`-deskriptoro; submeto, rikolto kaj veko konverĝas al sama vojo; ordinaraj dosieroj ne estas stirablaj de `kqueue`, do ili estas aldonitaj al laŭ-bezona dosierpula fadeno.

## Kernaj trajtoj

- Unu-priskribila eventociklo: submeto, rikolto kaj vekado komumas unun `kqueue`-n; ŝanĝoj estas enigitaj al la kerno en grupoj de 128 kaj legante `EV_ERROR`-respondojn; la grupo-supro por eventoj ankaŭ estas 128.
- Rando-trigita preteco: ĉe la unua adopcio provizore konservi `EVFILT_READ` kaj `EVFILT_WRITE` (`EV_CLEAR`), submeti registadon pakite kun la sekva `submit_wait`; en stabila stato sendado kaj ricevo ne plu submetas ŝanĝojn; la poŝtukovro kompartikas motoran `hio_reactor::Sock`, rekta ligilo al `Rc<SockReady>` unukerna kaĉo, varma vojo sen ŝlosilo. Post sukcesa submeto, laŭ konsumita prefikso rekte skribi `set_registered(true)`, ne plu decodi `udata` aŭ enketi tablon; la markokosto de gepara filtrilo ne dependas de la ŝanĝolongo; konsumita prefikso estas antaŭenigita per `change_head` kursoro, ne plu movi laoston. Kiam prefikso trankiĝas en gepara mezpunkto, tiu geparo restas penda kaj nur malkalkuli la konsumitan nombron; liberigo de sokelo nur donas tomboŝtonon al ĝiaj ŝanĝoj kaj forigas la korespondan pendaĵon; laosto estas kompresita unufoje ĉe la sekva submeto, ne plu ŝancei la ceterajn indicojn por ĉiu sokelo.
- Per-parta malfrua liberigo: kiam ciklo, kies deskriptoro estas pruntita, fermitiĝas, liberigindoj estas grupigitaj laŭ sia ciklo kaj vikitaj; ĉiu turno nur forprenas la grupon de la propra ciklo, liberigindoj de aliaj cikloj ne partoprenas skanadon; grupoj de forveturinta ciklo estas kolektive liberigitaj de ĉi tiu fadeno antaŭ ol kerno finas.
- Baza paĝo kaj aligona adaptiĝo: la pakuma bufro de `getattrlistbulk` estas rundingigita supren laŭ `hio_buf::page_byte()`; voluma informo falas al baza paĝo kiam `statfs` ne raportas blokgrandon; la intervalo de `F_PREALLOCATE` estas rundingigita eksteren laŭ `hio_buf::io_align()` (baza paĝo ne malpli granda ol 4 KiB), ne plu konsideras 4 KiB kiel paĝgrandon de Apple Silicon.
- Intertrada vekado: `MacWake` tenas komunan vekflagon kaj enskribitan `EVFILT_USER`; kiam la celo-ciklo ekzekutas, nur la flago estas ŝangita; nur kiam la celo dormas aŭ baldaŭ dormos, `NOTE_TRIGGER` eniras la keron.
- Servokvalita alojado: `MacTopo` analizas performativajn kaj efikecajn nukeloĵojn el `hw.perflevel*`; ĉe alojado fiksi `pthread`-servokvalitan klason kaj aldoni Mach-kaĉan afinitatan indikilon; eventciklo prenas `QOS_CLASS_USER_INTERACTIVE`, blokeblaj laborfadenoj povas per `background_worker_init` preni `QOS_CLASS_UTILITY`, ĉe kerna rifuzo nur la heredita klaso restas; la worker-klaso de diskopulo estas mem-detektita de `hio_fsblock`.
- Elektigebla diskopulo: `hio_fsblock::FsPool` lanĉiĝas ĉe la unua dosiera operaco; laborfadenoj loĝas sur performativaj nukeloj kun `QOS_CLASS_USER_INITIATED`, evitante sinkronan subaton kiu pagus interskaran vekan malrapidecon; kerno kaj laborfadenoj komunikas per du 128-bajtaj aligitaj unuproducente-unukonsuminte ringoj, ringaj lokoj limigitaj al unu kaĉlinio (`FsOp` ≤ 48 bajtoj, `SubJob` kaj `DoneJob` ≤ 64 bajtoj), liberaj `OpenPath` kaj `IovSet` buksitoj revenas al pulo por reuzo.
- Sinkrona disfalo: la `Drop` de `MacFile` kaj `MacSock` rekte per la defaŭltaj `file_drop` / `sock_drop` liberas la priskribilojn kaj preta registrojn en la vokanta fadeno, ne asignas taskojn, ne dependas de la funkcianta cirklo.
- Perpendikulaj funkciaj tranĉaĵoj: `net`, `tcp`, `udp`, `uds`, `fs` estas ĉiuje pordigitaj kaj la koncernaj primumoj estas enigitaj laŭ peto.

## Funkciaj pordoj

| Nomo de eco | Kunligite aktivigita | Nova kapablo                                                                                         |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Defaŭta nula trajto | Nenio       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Nenia       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, kompartikata preta tabelo de `hio_reactor`                    |
| `tcp`      | `net`    | implemento de `TcpDriver`, konekto per `connectx`, vektoraj send-ricevo, administrita ricevo laŭ indiko de `kevent64_s::data` |
| `udp`      | `net`    | implemento de `UdpDriver`, send-ricevo de 64 pakaĵoj, send-ricevo de ECN, celadreso-verifo de konekta soketo |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (atomia transigo de pluraj manipuloj per `SCM_RIGHTS`)            |
| `fs`       | Nenia       | `MacFile`, `FsOp`/`FsPool` de `hio_fsblock`, plena asinkrona dosieraro kaj `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Neniun | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/tubo) kaj `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Neniun | `ShmDriver` kaj `MacShm` (`shm_open` + `mmap`)                                                        |
| `proc`     | Neniun | `ProcSpawnDriver` (heredo de permeslisto per `posix_spawnp`, `Suspend`/`Resume`/`Kill`)              |
| `tty`      | Neniun | `TtyDriver` kaj `MacRawGuard`                                                                        |
| `signal`   | Neniun | `SignalDriver` kaj `MacSignal` (`EVFILT_SIGNAL`)                                                      |

Kiam `fs` kaj `tcp` estas samtempe ŝaltitaj, `MacDriver` plue realigas `SendFileDriver`, kiu per Darwin `sendfile` metas dosieran intervallon en soketon.

## Dosiera agordo

- `src/lib.rs`: modulara ordo, funkcio-pordoj kaj publikaj eksportoj ĉe la crate-rako.
- `src/tune.rs`: platformsendependa pura dedukto: mapado de servokvalaj klasoj, atenda tempoelira rundingigita laŭ takto, `io_align` interala rundingigo kaj detektfalgo; eblas unuopa testado sur nedarvena ŝosta maŝino.
- `src/topo.rs`: `MacTopo` topologia analizado kaj servokvala alojado, baza paĝo kaj malkarga detekto, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: komunaj vekaj flagoj kaj `EVFILT_USER`-vekigo kiel `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` kaj `kevent64` eventciklo, kompartikata preta stato `ReactorInner`; provizora listo uzas `change_head` kursoron kaj tomboŝtonajn markojn por elimini per-sokelan movadon; helpa elpura registado reuzas `hio_posix::aux`.
- `src/watch.rs`: `WatchDriver`-realigo por dosierujaj, proceza-fina kaj nuda-deskriptora viglado; slotar tabelo reuzas `hio_slab::GenSlab`; vigla tokeno konservas altaan bitan watch-markon.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`-realigoj, kaj antaŭenigo de `NetDriver` / `NetStdDriver` al kompartikata motoro.
- `src/tcp.rs`: `TcpDriver`-antaŭenigo, `connectx` konektado, `sendfile` kaj `StreamVecHost` `writev` dispersa sendado.
- `src/udp.rs`: `UdpDriver`-antaŭenigo kaj `UdpBatchHost` `recvmsg_x`/`sendmsg_x` pakuma traktado kaj per-paka falgo.
- `src/uds.rs`: `UdsDriver`-antaŭenigo; Unix-domenaj adresoj, ligado kaj malaktuala voja rekuperado estas provitaj de kompartikata motoro kaj `hio_posix::uds`.
- `src/fs.rs`: nepreprava `MacFile` poŝtuko, `FsBlockHost`-ligo, `FsDriver` kaj `SendFileDriver`-antaŭenigo; `file_alloc` rundingigas la intervalon laŭ `io_align` antaŭ ol doni ĝin al diskopulo; diskopulo kaj generalaj dosieraj operacioj venas el `hio_fsblock`, POSIX dosieraj helpiloj el `hio_posix`.
- `src/fs_bulk.rs`: `FsBulkDirDriver` `getattrlistbulk` pakuma skanado kaj voluma informa legado; pakuma bufro rundingigita supren laŭ baza paĝo.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` montotabla fotonigilo kaj diferenca kunigo (reuzante `hio_trait::diff_mount_li`; restanta kaj totala kapacita ŝanĝo ne kalkuliĝas kiel remonto); poŝtukaj lokoj reuzas `hio_slab::GenSlab`; kiam voluma blokgrando mankas, falas al `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: demo de intertrada vekado, helpa malplenigo, provizora submeto kaj libera rikolto.

## Uzo kaj interfaco

La jena plene funkciuma ekzemplo korespondas al `examples/wake_cancel.rs`:

```rust
//! Interŝira veko, helpa elpuro kaj provizora submeto sur unu macOS eventciklo.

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

  /// Tempo permesita por la sendanto funkcii en la demonstrado.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervalo inter du veko de la sendanto.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Supralimo de mallonga atendo por fini la demonstradon.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Nombron de eroj enŝovitaj de produktanto ĉe ĉiu veko.
  const ITEM_CNT: usize = 3;

  /// Helpaj fontoj kiujn la ciklo elpuras antaŭ kaj post ĉiu atendo.
  struct DrainHook {
    /// Nombron de eroj jam enŝovitaj de produktanto sed ne ankoraŭ liberigitaj de la ciklo.
    pending: Arc<AtomicUsize>,
    /// Nombron de eroj liberigitaj de ĉi tiu kancero dum la cikla vivdaŭro.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Ruli la demonstradon.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ne eblas fiksi fadendan id; ĉe alojado peti anstataŭe la servokvalitan klason de la elektita nukelo,
    // kaj aldoni Mach-kaĉan afinitatan indikilon ĝianflanke.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // La ciklo nur tenas malfortan referencon; la fonto mem administras sian vivdaŭron.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Ordina OS-fadeno ne tenas cirklo, do nur altas la vekan nombron,
    // kaj enŝovas laboron por helpa elpuro.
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
    // Veko kiu alvenas antaŭ ol la ciklo reĝiras al idleo nur faros la sekvan turnon
    // neblokecan skanon sen kernaj eventoj; do la sendanto daŭre wekas, ĝis vere rikolte veka evento.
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

    // Baza konstruo ne provizore konservas ajnan kerman ŝanĝon, do forŝovo ne submetas ion.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Limitita atendo, eĉ sen kompleto, revenos post laŭhorila ekspiro.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idlea rekuperado liberigas bufron lasitan de elpurita subato.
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

- `MacPlatform` realigas `Platform`; `probe_topo` revenu `MacTopo`; `new_driver` kreas `Rc<MacDriver>` ligitan al la nuna fadeno kaj `MacWake` transferable inter fadenoj, kaj proove metas la nunan fadenon al `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` estas ekvivalente uzebla; `new_with_tick` rekte ricevas atendan takton.
- `MacDriver` realigas `IoDriver`, provante `flush_submit`, `submit_wait`, `reclaim_idle` kaj `local_wake`. `submit_wait(None)` atendas kompletigon, vekon aŭ signalon; `Some(d)` limigas la atendodaŭron; post takto instalita, nelula atendo estas supren rundingigita al tiu takto; neinstalita takto aŭ nula atendo konservas originalan daŭron; tempoelira super `i32::MAX` sekundoj estas trankiĝigita.
- `MacDriver` aldonas `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` kaj `register_aux_drain`. Post ŝalto de `net`, proviĝas `ready_live_cnt`, `ready_seg_cnt`; post ŝalto de `fs`, proviĝas `fs_pool_started` kaj `fs_pool`.
- `AuxDrain::drain` redonas la nombron de tiurondaj prilaboritaj eroj. `submit_wait` malplenigas la registritajn fontojn antaŭ dormado kaj post reveno, do eroj ŝovitaj de la kerna trado bezonas ne atendi la horloĝon, kaj eroj ŝovitaj de aliaj tradoj alvenas kun la vekado.
- `MacWake` realigas `RemoteWake`; `wake` eblas enigi en iu trado. Post fermito de la tenilo la enligo fariĝas nulo-ago; kiam la celo-ciklo ekzekutas nur la komunaj flagoj estas agorditaj, kaj `EVFILT_USER` estas aktigata nur kiam la celo estas libera.

### Topologia esplorado kaj horloĝo

- `MacTopo` realigas `Topology`; ĝi legas `hw.nperflevels` kaj `hw.perflevel{level}.logicalcpu` respektive `hw.perflevel{level}.physicalcpu`, markante nivelon nulon kiel performancajn nukleojn kaj la ceterajn kiel efikajn; se tiu arbo mankas, oni reiras al `hw.logicalcpu`, `hw.ncpu` kaj `hw.physicalcpu`.
- `pin_current` agordas `QOS_CLASS_USER_INTERACTIVE` aŭ `QOS_CLASS_UTILITY` laŭ la nuklea tipo kaj skribas kaŝmemor-afinitan etikedon per `thread_affinity_policy`; `pin_verify` legas ree la afinitan politikon; se la kerno ne subtenas interagon, oni uzas la servokvalitan indikon de la nuna trado.
- `probe_page_byte` unue legas `hw.pagesize`; ĉe malsukceso falas al `hio_buf::page_byte()`, poste al 4 KiB; `probe_low_power` nur legas `HIO_LOW_POWER`, manko aŭ `0` signifas `false`; malsukcesa detekto ne falas malbone busy-polon.
- `profile_env` kombinas bazan paĝon, malkargon kaj antaŭkonfigurajn valorojn en `ProfileEnv`; macOS ne havas NUMA-n kaj cgroup-on, do ĉi tiuj du restas fermitaj.
- `background_worker_init` povas rekte transdoni al `hio_exec::BlockingCfg::with_worker_init`; ĉe `MacDriver`-kreado, sama primumo metas la nunan fadenon al interaga klaso. Ambaŭ uzas `pthread_set_qos_class_np` por fiksi la nunan fadenon; malsukceso nur konservas hereditan klason.
- `MacClock` realigas `Clock`; `now_ns` kaj `mono_now_ns` ambaŭ legas `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Tiu horloĝo estas provizita de commpage; elprovado ne eniras sisteman alvokon kaj restas monotona dum la vivo da la procezo.
- La `platform`-modulo ekzistas nur en macOS-konstruoj; `IS_NATIVE` estas ĉiam vera.

### Hardware-adaptaj niveloj

- Paĝgrando estas `hw.pagesize`; `io_align` prenas `max(4 KiB, page_byte)`; la 16-KiB paĝo de Apple Silicon do samtempe limigas rektan I/O bufron kaj prealokatan intervalon.
- Eventciklo defaŭle konservas la precizan atendon de la vokanto; kiam `new_with_tick` alportas nelulan takton, limita tempoelira supren rundingiĝas al tiu takto; nula tempoelira faras nur unu neblokecan skanon.
- P/E nukeloj estas determinitaj per `hw.perflevel*`; manko falas al performativaj nukeloj por ĉiuj; eventciklo prenas interagan klason, blokeblaj fadenoj povas instali utilan klason; fiksado povas sekure malsukcesi dum ekzisto; fadenoj jam nukel-ligitaj konservas sian nukelan klason.
- Malkargo estas deklaratata de lanĉanto per `HIO_LOW_POWER` (nelanĝa kaj ne `0` signifas ŝaltitan); post ŝalto, ruldaŭro forteigas `Interrupt` kaj fermas NAPI; macOS-malantaŭa parto ne mem inferencas baterian staton.

### Universalaj soketoj kaj nebuloj

La `net`-funkcio estas necesa.

- `UnboundSock` enkapsulas priskribilon, kiu ankoraŭ ne apartenas al iu cirklo; ĝi realigas `AsRawFd` kaj `AsFd`; per `domain` kaj `sock_type` oni povas vidi la protokolan familion kaj tipon, kaj ĝi migras laŭ valoro inter nukleoj.
- `MacSock` estas soketo jam akceptita de la cirklo; ĝi provizas `raw_fd`, `domain`, `sock_type` kaj `AsRawFd`. Tiu tipo ne estas intertrade uzebla; ĉe malkonstruo la preta-ŝlosilelo estas redonita.
- `MacBufPool` kaj `MacManagedBuf` estas tipe alinomoj de `hio_buf::ManagedBufPool` kaj `ManagedBuf` respektive, kompartikataj kun aliaj malantaŭaj partoj. Pulo provizas `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` kaj `mapped_byte_cnt`; bufro provizas `len`, `cap`, `is_empty`, `class`, `as_slice`, kaj realigas `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` kaj `SetLen`.
- `MacDriver` realigas `NetDriver`, provante `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` kaj la defaŭlta `sock_drop`. Novaj priskribiloj unue estas agataj kiel neblokaj, `FD_CLOEXEC` kaj `SO_NOSIGPIPE`, kaj laŭ `SockCfg` aplikiĝas adres-reuzo, `TCP_NODELAY`, en- kaj elsendaj bufraroj kaj `IPV6_V6ONLY`.
- Adresa kodigo skribas en `sin_len` aŭ `sin6_len`; ĉe malkodo oni unue kontrolas ke la longo sufiĉas kovri la adresan familion kaj la koncernan varianton, poste legas la kampojn.

### TCP-transporto kaj dosierumsendo

- Post ŝaltado de `tcp`, `MacDriver` realigas `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` kaj `tcp_shutdown`.
- `tcp_connect_with` preferas voki `connectx` kaj sendi la unuan pakaĵon kun la SYN; se la kerno rifuzas la alvokon, oni reiras al ordinaran `connect` kun sendado. Post asinkrona kunligo `SO_ERROR` distingas sukceson de rifuzo.
- Vektura sendado kaj ricevado uzas `readv` kaj `writev`; ĝis 16 `iovec`-oj estas sur la stako, super tio ili estas movitaj al la kujo kaj limitataj de `IOV_MAX`. `tcp_send_zc` ne havas nulkopilan vojon en Darwin kaj estas sama kiel `tcp_send`.
- `tcp_recv_managed` legas la bajtan indicon kunportitan de la preta evento; se necese, `FIONREAD` kaj unu `MSG_PEEK` servas por kontroli, poste la plej malgranda pulblogo estas pruntata laŭ la indiko; se la indiko ne kongruas, la pulblogo estas redonata kaj oni redis dordas.
- Kiam `fs` kaj `tcp` ambaŭ estas ŝaltitaj, `MacDriver::send_file_fd` kaj `SendFileDriver::send_file_raw` uzas `sendfile` por transloki dosieran intervalon. Kerno ankaŭ elskribas jam progresigitan bajtnombroĉion ĉe `EAGAIN` aŭ signalinterrompo; la ciklo laŭ tiu progresas la ofseton; nul-linga peto rekte revenas antaŭ alvoko; nelanda sokelo raportas `InvalidInput`.

### UDP-Gruptraktado kaj ECN

La `udp`-funkcio estas necesa.

- `MacDriver` realigas `UdpDriver`, kiu enhavas sinkronan agordon (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinkronan unupakaĵan kaj grupan sendadon/recevadon (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) kaj ne-blokan rapidvojon (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Unuopa pakuma supralimo estas 64 datagramoj. `recvmsg_x` kaj `sendmsg_x` estas analizitaj per `dlsym(RTLD_DEFAULT, ...)` ĉe unua uzo kaj kaŝitaj per procezo; ĉe manka signifo aŭ `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` reveno per-paka al `recvmsg` kaj `sendmsg`. Debuga konstruo per `HIO_MAC_UDP_NO_MSG_X` povas forci la falgan vojon; variablo legiĝas unufoje per procezo.
- `udp_send_connected` kaj `try_send_connected` forlasas celadreson sur konektita sokelo, evitante ke XNU rifuzu eksplicitan adreson per `EISCONN`.
- `MsghdrX` estas deklarita laŭ la XNU `struct msghdr_x`; kompila epoko-aserto fiksas ĉiun kampan ofseton de la publika `msghdr` kune kun la tuta grandeco kaj aliĝo al tiu strukturo.
- La ricevanta flanko legas la pakaĵan trafikan klason per `IP_RECVTOS` aŭ `IPV6_RECVTCLASS` kaj prenas la malsuprajn du bitojn kiel ECN-kodon; `set_tos_ecn` skribas en `IP_TOS` kaj `IPV6_TCLASS` respektive.
- Grupsendado per kunligita soketo unue legas la kromflankon per `getpeername` kaj komparas pakaĵon post pakaĵo; nekonformeco raportas `EISCONN`, evitante ke `sendmsg_x` silente ignoru la celan adreson sur la kunliga rapidvojo.
- `set_gro` akceptas la peton sed ne faras kunigon; `gso_max_seg` redonas 1; `udp_send_gso` donas ĉion segmenton kiel sendependan datagramon al la grupo-alvoko.

### Unix-domanaj soketoj

La `uds`-funkcio estas necesa.

- `MacDriver` realigas `UdsDriver` kaj provizas `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` kaj `uds_shutdown`.
- La vojo devas esti ne-vacia dosiersista vojo: abstraktaj nomoj kun unua NUL-byto estas rifuzitaj, internaj NUL-oj kaj vojoj kun fina NUL kiuj ne eniras en la `sun_path`-longon ankaŭ eraras; ĉe kodigo oni skribas `sun_len`, kies longo kovras la adresan familion, la vojon kaj la finan NUL-on.
- `uds_bind`, renkontante `EADDRINUSE`, unue provas datagraman sondon al tiu vojo: nur malnovaj eroj, kiuj ankoraŭ estas soketa dosiero kaj redonas `ECONNREFUSED`, estas forigitaj kaj provitaj denove; aktiva aŭskultanto, ordinaj dosieroj, dosierumoj kaj simbolaj ligoj restas seneŝanĝaj.

### Malfrua liberigo de viglaj poŝtukoj

- Dosierujaj kaj montaj vigla poŝtukoj kiuj detruas dum la cikla stato estas pruntita, transdonas la lokon kaj deskriptoron al fadena-loka malfrua viceto; la sekva `submit_wait` fermitos; la deskriptoro restas malfermita ĝis `EV_DELETE` finiĝas, evitante forigon de nova viglo kiu reuzas la saman deskriban simboleon.
- Kiam la sokela liberiga viceto estas malplena, malforta referenca degrado kaj posedanto-komparo estas omisitaj; idleaj turnoj ne plu pagas ĉi tiun koston.

### Dosieraj operacioj kaj diska pulo

La `fs`-funkcio estas necesa.

- `MacFile` provizas `raw_fd`, `AsRawFd` kaj `Debug`. La priskribilo estas stocita kiel `Rc<OwnedFd>`; envoja operacio tenas sian klonon, kaj post nuligo de la futuro kaj ĵetado de la tenilo la lasta tenilo fermas ĝin.
- `hio_fsblock::FsPool` estas lanĉita laŭ bezono per `MacDriver::fs_pool`. `submit` revenu `FsFuture`; `submit_batch` revenu `Vec<FsFuture<R>>` ordigitan laŭ enira ordo; ĉiuj eliroj estas `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` kaj `worker_qos` servas por observado.
- `FsOp` provizas `nop`, `callback` kaj la nesecurajn konstruilojn `read_at` kaj `write_at`, kiuj postulas de la alvokanto ke la priskribilo kaj nebulo restu vivantaj. Se la futuro estas frue ĵetita, la ringa ŝlosilela nuligo-flago kurcircirculas, kaj la forlasita ŝarĝo haltas ĉe la ŝlosilelo kaj estas liberigata de la kerna trado ĉe la malplenigo de la fin-eventoj.
- Inter la kerna trado kaj la laboraj tradoj estas du 256-ŝlosilelaj unu-produkanto-unu-konsumanto ringoj; la du indicoj okupas po unu 128-bajtajan kaŝmemoran vicon; antaŭ dormigo de la labora trado kaj antaŭ la kerna trado bati la sonĝelon, oni efikas `SeqCst`-ĉion, evitante sur ARM64 ke stoko kaj ŝarĝo estu reordigitaj kaj vekado estu perdita. La labora trado kaptas operaciajn panikojn kaj publikigas eraran finon, evitante ke ringa ŝlosilelo estu perpetue perdita.
- `MacDriver` realigas `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, defaŭla `file_drop`, kaj `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin ne havas `O_DIRECT`; `Cap::direct_io` estas vera; ĉe malfermo, `F_NOCACHE` turnas for la unuigatkaŝan kaĉon de tiu deskriptoro; rifuzo de tiu flago faras la malfermon malsukcesi; `no_cache` nur proove forigas kaĉon. Ordinara legado kaj skribo estas respektive transdonitaj al laborfadeno per `pread` kaj `pwrite`; unuopa longo ne superas `i32::MAX`; poŝtukoj kun `O_APPEND` ŝanĝas al `write`, ĉar XNU forlasas aldonaĵan semantikon en `pwrite`.
- Ĉe `file_sync`, `SyncMode::Data` kaj `SyncMode::Barrier` uzas `F_BARRIERFSYNC`, `SyncMode::Full` uzas `F_FULLFSYNC`; se la volumo ne subtenas la koncernan ordenon, oni reiras al `fsync`. `fs_sync_dir` malfermas la dosierumon per `O_DIRECTORY` kaj poste faras `F_FULLFSYNC`.
- `file_alloc` unue rundingigas `[off, off + len)` eksteren laŭ `io_align`, tiam rezervas ĝis la celo per `F_PREALLOCATE` kaj `F_PEOFPOSMODE`, unue postulas kontinuecon, ĉe malsukceso forigas kontinuecon kaj reprovos; kiam rundingigo superus `i64::MAX`, la originala intervalo estas konservita por intervale kontrola juĝo; peto jam forlimita revenu nevalidan eniron, ne envolviĝos.
- Deskriptoro malfermita per `F_NOCACHE` ne pasas tra unuigata kaĉo; legado-skrivado bufraroj kaj dosieraj intervaloj devas fali sur `io_align`-randojn; la bufra flanko estas garantita de `hio_buf::AlignedBuf`; `file_advise` uzas `F_RDAHEAD` por sekvanta antaŭlegado, `Advise::DontNeed` rekte revenas.

### Ne-macOS kruckonstruado

Sur ne-macOS-celoj, laŭdreviloj, retaj kaj dosieraj moduloj ne estas kompilitaj; `platform` modulo ankaŭ ne ekzistas; la krate nur konservas malplenan radikan modulon. Supra laborzono do povas kompleti interplatforman kompilon kaj kontrolojn en Linux, Windows kaj aliaj medioj.
