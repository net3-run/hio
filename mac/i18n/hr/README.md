[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

macOS pozadi hio radnog okruženja, izravno implementirana na temelju sučelja `kevent64` iz `kqueue`, koja jednomeđarskoj izvršnoj petlji osigurava upravljanje topologijom i razredom usluge, buđenje između jedi, predmemoriju spremnosti soketa, TCP, UDP, Unix domenske sokete te bazen datoteka koji se pokreće po potrebi.

macOS nema `eventfd`, niti dopušta asinkrono slanje za sokete. `hio_mac` koristi jedan `kqueue` deskriptor kao oslonac petlje; slanje, berba i buđenje sve se svode na istu stazu; redovite datoteke ne može pokretati `kqueue`, pa se prepustaju jeda bazena datoteka koji se pokreće po potrebi.

## Ključne značajke

- Ciklus jednog deskriptora događaja: slanje, žetva i buđenje dijele isti `kqueue`; promjene se po 128 šalju jezgri i čita se povratna `EV_ERROR` potvrda, a gornja granica partije događaja također iznosi 128
- Spremnost na temelju ivice: pri prvom usvajanju privremeno se zadržavaju `EVFILT_READ` i `EVFILT_WRITE` (`EV_CLEAR`), a registracija se sljedećom rundom `submit_wait` predaje u paketu; u stacionarnom stanju prijem i slanje više ne predaju promjene; svaki socket izravno je povezan s jednomeđarskom predmemorijom `Rc<SockReady>`, topla staza je bez zaključavanja.
- Buđenje između natjera: `MacWake` drži dijeljeni signal budnosti i registrirani `EVFILT_USER`; kad ciljni ciklus radi, mijenja se samo signal, tek kad je cilj u mirovanju ili se sprema u mirovanje, ulazi se u jezgru putem `NOTE_TRIGGER`
- Smještaj po kvaliteti usluge: `MacTopo` razlučuje performanse i učinkovite jezgre iz `hw.perflevel*`, pri smještaju postavlja klasu kvalitete usluge `pthread` te dodaje upute za afinitet Mach predmemorije
- Izborni diskovski bazen: `FsPool` pokreće se pri prvom file operaciji; radne jeda borave na performansnoj jezgri s postavkom `QOS_CLASS_USER_INITIATED`, izbjegavajući plaćanje latencije buđenja između cluster-ova pri sinkronim burstovima; jezgra i radne jeda komuniciraju putem dviju 128-bajtno poravnanih prstenova jednog proizvođača i jednog potrošača, prstenaša su ograničena na jedan cache line (`FsOp` ≤ 48 bajtova, `SubJob` i `DoneJob` ≤ 64 bajta), a slobodne instancije `OpenPath` i `IovSet` vraćaju se u bazen za ponovnu uporabu.
- Sunkrono razrušenje: `Drop` za `MacFile` i `MacSock` izravno oslobađa deskriptore i registracije spremnosti putem zadanih `file_drop` / `sock_drop` na pozivnoj jedi, ne dodjeljuje zadatke, niti ovisi o izvršavanju petlje.
- Ortogonalni izrez značajke: `net`, `tcp`, `udp`, `uds`, `fs` ograničeni su posebno, proupravnici se uvode po potrebi

## Ograničenja značajki

| Naziv značajke | Povezano uključeno | Nova mogućnost                                                                                       |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Prazna značajka po zadanoj | Nema | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net`      | Nema | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabela spremnosti soketa                   |
| `tcp`      | `net`    | `TcpDriver` implementacija, `connectx` uspostavljanje veze, vektorsko slanje/primanje, upravljanje primanjem prema uputi `kevent64_s::data` |
| `udp`      | `net`    | `UdpDriver` implementacija, slanje/primanje u skupinama od 64 paketa, ECN slanje/primanje, provjera odredišta povezanih soketa |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (atomsko predavanje više ručki putem `SCM_RIGHTS`)                |
| `fs`       | Nema | `MacFile`, `FsOp`, `FsPool`, kompletan set asinkronih datoteka i `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Nema | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/cev) i `MountWatchDriver` (`EVFILT_FS` + `getfsstat`)    |
| `shm`      | Nema | `ShmDriver` i `MacShm` (`shm_open` + `mmap`)                                                         |
| `proc`     | Nema | `ProcSpawnDriver` (naslijeđenje bijelog popisa putem `posix_spawnp`, `Suspend`/`Resume`/`Kill`)      |
| `tty`      | Nema | `TtyDriver` i `MacRawGuard`                                                                          |
| `signal`   | Nema | `SignalDriver` i `MacSignal` (`EVFILT_SIGNAL`)                                                       |

Kad su `fs` i `tcp` istovremeno uključeni, `MacDriver` dodatno implementira `SendFileDriver` te putem Darwin `sendfile` prenosi datotečne intervale u soket

## Raspored datoteka

- `src/lib.rs`: organizacija modula, ograničenja značajki i javni izvozi iz korijena cratea
- `src/error.rs`: `MacError` i pretvorba u `io::Error`
- `src/topo.rs`: `MacTopo` razlučivanje topologije i smještaj po kvaliteti usluge, `MacClock`, `mono_now_ns`
- `src/wake.rs`: dijeljeni signal budnosti i implementacija buđenja `EVFILT_USER` — `MacWake`
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` i ciklus `kevent64` događaja
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, kodiranje soketkih adresa i čekanje spremnosti
- `src/tcp.rs`: `TcpDriver`, povezivanje `connectx`, vektorsko slanje/primanje, upravljano primanje i `sendfile`
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, partijska obrada `recvmsg_x`/`sendmsg_x` i povratno rješenje po paketu
- `src/uds.rs`: `UdsDriver`, kodiranje Unix domenskih adresa i povratak zastarjelih putanja
- `src/fs_pool.rs`: `FsPool`, prsteni jednoproducentni–jednokonzumenci, `FsOp`, `FsFuture`, `FsOutcome`
- `src/fs.rs`: `MacFile`, `FsDriver` i `SendFileDriver`
- `examples/wake_cancel.rs`: demo buđenja između natjera, pomoćnog pražnjenja, spremljenog slanja i povrata u mirovanju

## Upotreba i sučelja

Sljedeći kompletan pokretni primjer odgovara `examples/wake_cancel.rs`:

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

### Osnovni upravljač i buđenje između natjera

- `MacPlatform` implementira `Platform`, `probe_topo` vraća `MacTopo`, `new_driver` stvara vezanom-na-tekući-nater `Rc<MacDriver>` i prijenosivim-između-natjera `MacWake`. `MacDriver::new` je ekvivalentno dostupno
- `MacDriver` implementira `IoDriver` i pruža `flush_submit`, `submit_wait`, `reclaim_idle` i `local_wake`. `submit_wait(None)` čeka dovršetak, buđenje ili signal, `Some(d)` ograničava trajanje čekanja; vremensko razdoblje dulje od `i32::MAX` sekundi se odsijeca
- `MacDriver` ima i `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` i `register_aux_drain`. S uključenim `net` dostupni su `ready_live_cnt` i `ready_seg_cnt`; s uključenim `fs` dostupni su `fs_pool_started` i `fs_pool`
- `AuxDrain::drain` vraća broj obradenih stavki u tom prolazu. `submit_wait` prije spavanja i nakon povratka svaki puta ispuni registrirane izvore, pa stavke koje jezgrini nater ubaci ne moraju čekati tajmer, dok stavke iz drugih natjera stižu zajedno s buđenjem
- `MacWake` implementira `RemoteWake`, `wake` poziva se s bilo kojeg natjera. Zatvaranjem ručke poziv postaje no-op; kad je ciljni ciklus aktivan postavlja se samo dijeljeni signal, `EVFILT_USER` se okida tek kad je cilj u mirovanju

### Razlučivanje topologije i sat

- `MacTopo` implementira `Topology`, čita `hw.nperflevels` te `hw.perflevel{level}.logicalcpu` i `hw.perflevel{level}.physicalcpu`, razinu nula označava kao performansnu jezgru, ostatak kao učinkovitu; kad to stablo nedostaje, povlači se na `hw.logicalcpu`, `hw.ncpu` i `hw.physicalcpu`
- `pin_current` prema vrsti jezgre postavlja `QOS_CLASS_USER_INTERACTIVE` ili `QOS_CLASS_UTILITY` te putem `thread_affinity_policy` upisuje oznaku afiniteta predmemorije; `pin_verify` čita nazad politiku afiniteta, kad jezgra ne podržava upit, koristi se kvaliteta usluge tekog natjera
- `MacClock` implementira `Clock`, `now_ns` i `mono_now_ns` oba čitaju `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. taj sat osigurava commpage, uzorkovanje ne ulazi u sustavni poziv i monotono je tijekom cijelog životnog ciklusa procesa
- Modul `platform` postoji isključivo u macOS izdanjima, `IS_NATIVE` je stalno točno

### Opći soketi i buferi

Zahtijeva uključenu značajku `net`

- `UnboundSock` pakira deskriptor koji još ne pripada nekom ciklusu, implementira `AsRawFd` i `AsFd`, porodicu protokola i tip se provjeravaju preko `domain` i `sock_type`, a po vrijednosti migrira između jezgri
- `MacSock` je soket koji je ciklus već preuzeo, pruža `raw_fd`, `domain`, `sock_type` i `AsRawFd`. taj tip nije prijenosiv između natjera, pri uništavanju vraća spremno ležište
- `MacBufPool` pruža `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` i `mapped_byte_cnt`; `MacManagedBuf` pruža `len`, `cap`, `is_empty`, `class`, `as_slice` te implementira `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` i `SetLen`
- `MacDriver` implementira `NetDriver` i osigurava `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` te zadani `sock_drop`. Novi deskriptori ujedno se postavljaju na neblokiranje, `FD_CLOEXEC` i `SO_NOSIGPIPE`, te se prema `SockCfg` primjenjuju ponovna uporaba adrese, `TCP_NODELAY`, bufferi za prijem i slanje i `IPV6_V6ONLY`.
- Kodiranje adrese upisuje u `sin_len` ili `sin6_len`; kod dekodiranja prvo se provjerava da duljina pokriva porodicu adrese i odgovarajući varijante, tek onda se čitaju polja

### TCP prijenos i slanje datoteka

- S uključenom značajkom `tcp`, `MacDriver` implementira `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`
- `tcp_connect_with` prvo pokušava `connectx` i šalje prvi paket uz SYN; kad jezgra odbije taj poziv, povlači se na obični `connect` s slanjem. Po dovršetku asinkronog povezivanja `SO_ERROR` razlikuje uspjeh od odbijanja
- Vektorsko slanje/primanje koristi `readv` i `writev`; do 16 `iovec` stavki ide na stack, preko toga se preselju na heap uz ograničenje `IOV_MAX`. `tcp_send_zc` na Darwinu nema nultkopirni put, ponaša se isto kao `tcp_send`
- `tcp_recv_managed` čita uputu o broju bajtova koju nosi događaj spremnosti, pri potrebi provjerava s `FIONREAD` i jednim `MSG_PEEK`, zatim po uputi posuđuje najmanji mogući blok iz bazena; kad uputa pogriješava, blok se vraća i ponovno se ulazi u mirovanje
- Kad su istovremeno uključeni `fs` i `tcp`, `MacDriver::send_file_fd` i `SendFileDriver::send_file_raw` koriste `sendfile` za prijenos datotečnih intervala. Jezgra pri `EAGAIN` ili prekidanju signalom i dalje upisuje broj premaknutenih bajtova, ciklus prema tome pomiče pomak; zahtjev nule dužine izravno se vraća prije poziva

### UDP partijska obrada i ECN

Zahtijeva uključenu značajku `udp`

- `MacDriver` implementira `UdpDriver` i uključuje sinkrono postavljanje (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinkrono jednopaketno i partijsko slanje/primanje (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) te neblokirajuće brze staze (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)
- Gornja granica partije iznosi 64 datagrama. `recvmsg_x` i `sendmsg_x` rješavaju se putem `dlsym(RTLD_DEFAULT, ...)` pri prvoj upotrebi i predmemorišaju po procesu; kad simbol nedostaje ili se vrati `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, povlači se po paketu na `recvmsg` i `sendmsg`. U odlažbenom izdanju postavljanjem `HIO_MAC_UDP_NO_MSG_X` prisilno se koristi povratni put
- `MsghdrX` deklariran je prema XNU `struct msghdr_x`; tvrdnja u vrijeme kompajliranja veže svaki poljni pomak javnog `msghdr` te ukupnu veličinu i poravnanje na tu strukturu
- Primajuća strana čita po-paketnu klasu prometa putem `IP_RECVTOS` ili `IPV6_RECVTCLASS` i uzima donja dva bita kao ECN kodnu točku; `set_tos_ecn` upisuje u `IP_TOS` i `IPV6_TCLASS`
- Partijsko slanje na povezanim socketima prvo `getpeername`om izvuče protusobnika i po paketu usporedi, pri neskladu javlja `EISCONN`, čime se izbjegava da `sendmsg_x` na brzoj stazi za povezane sokete tiho zanemari adresu odredišta
- `set_gro` prihvaća zahtjev, ali ne izvodi spajanje; `gso_max_seg` vraća 1; `udp_send_gso` svaki segment kao neovisan datagram proslijeđuje partijskom pozivu

### Unix domenski soketi

Zahtijeva uključenu značajku `uds`

- `MacDriver` implementira `UdsDriver` i pruža `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`
- Putanja mora biti prazna datotečna putanja: apstraktna imena s NUL prvim bajtom odbijaju se, unutrašnji NUL i putanja koja s završnim NUL ne stane u `sun_path` također daju pogrešku; kod kodiranja upisuje se `sun_len`, duljina pokriva porodicu adrese, putanju i završni NUL
- `uds_bind` pri `EADDRINUSE` prvo datagramske sondom pokušava povezivanje na tu putanju: samo zastarjela stavke koje su još uvijek datoteke soketa i vraćaju `ECONNREFUSED` brišu se i ponovno pokušava; aktivni slušatelji, obične datoteke, direktoriji i simboličke veze ostaju netaknuti

### Datotečne operacije i diskovski bazen

Zahtijeva uključenu značajku `fs`

- `MacFile` pruža `raw_fd`, `AsRawFd` i `Debug`. Deskriptor se čuva kao `Rc<OwnedFd>`; operacije u tijeku drže vlastiti klon, nakon poništavanja futurea i odvajanja ručke zatvara ga posljednji posjednik
- `FsPool` pokreće se po potrebi putem `MacDriver::fs_pool`. `submit` vraća `FsFuture`, `submit_batch` vraća `Vec<FsFuture<R>>` u redoslijedu ulaza, izlaz je uvijek `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` i `worker_qos` služe za promatranje
- `FsOp` pruža `nop`, `callback` te nesigurne konstruktore `read_at` i `write_at` koji zahtijevaju da pozivatelj osigura živost deskriptora i bufera. Budući se naprijed odbaci, skraćeno se proupravnici prema flagu poništavanja u slotu prstena; napuštene opterećenja parkiraju se uz ležište, jezgrini nater ih oslobađa pri pražnjenju dovršenih događaja
- Između jezgrinog i radnog natjera nalaze se dva prstena jednoproducentni–jednokonzumenci od 256 slotova, svaka od dviju indeksa zauzima po jednu redicu predmemorije od 128 bajtova; radni nater prije ulaska u mirovanje i jezgrini nater prije kucanja u zvonče izvršavaju `SeqCst` ogradu, čime se sprječava gubitak buđenja zbog preraspoređivanja pohrane i učitavanja na ARM64. Radni nater hvata paniku operacije i objavljuje dovršetak s pogreškom, čime se sprječava trajni gubitak slotova prstena
- `MacDriver` implementira `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, zadani `file_drop`, te `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nema `O_DIRECT`; `direct_supported` vraća točno, pri otvaranju se s `F_NOCACHE` isključuje unificirana bufer-predmemorija za taj deskriptor, odbijanje te upute dovodi do neuspjeha otvaranja; `no_cache` samo najbolje u skladu s mogućnostima isključuje predmemoriju. Obično čitanje i pisanje odvajaju se na radni nater putem `pread` i `pwrite`, jedнократna duljina ne smije premašiti `i32::MAX`; ručke s `O_APPEND` umjesto toga koriste `write` jer XNU na `pwrite` baci semantiku dodavanja
- `file_sync` s `SyncMode::Data` i `SyncMode::Barrier` koristi `F_BARRIERFSYNC`, `SyncMode::Full` koristi `F_FULLFSYNC`; kad volumen ne podržava odgovarajuću naredbu, povlači se na `fsync`. `fs_sync_dir` otvori direktorij s `O_DIRECTORY` te izvrši `F_FULLFSYNC`
- `file_alloc` putem `F_PREALLOCATE` i `F_PEOFPOSMODE` rezervira do ciljnog kraja, prvo traži kontinuiranost, pri neuspjehu ukloni kontinuiranost i ponovi; `file_advise` s `F_RDAHEAD` uključuje/isključuje sekvencijalno unaprijed čitanje, `Advise::DontNeed` izravno se vraća

### Križno kompajliranje vani macOS-a

Na ciljevima izvan macOS-a ne kompajliraju se moduli upravljača, mreže i datoteka; izvozi se samo `MacError` i `From<MacError> for io::Error`, a modul `platform` ne postoji. Radni prostor gornje razine time može dovršiti prekrižno platformsko kompajliranje i provjeru na Linuxu, Windowsu i sličnim okruženjima
