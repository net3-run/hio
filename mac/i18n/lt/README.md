[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio vykdytosios aplinkos macOS galinė dalis, tiesiogiai įgyvendinta remiantis `kqueue` `kevent64` sąsaja; vienšerdžiui vykdymo cikliui suteikia topologijos ir QoS valdymą, skirtingų gaidynių žadinimą, porthaursnių pasirengimo kešą, TCP, UDP, „Unix" domeninius porthaursnius bei pagal poreikį paleidžiamą failų baseiną.

macOS neturi `eventfd` ir negali porthaursniams inicijuoti asinchroninio pateikimo. `hio_mac` vieną `kqueue` deskriptorių naudoja cikliui prižiūrėti; pateikimas, derlius ir žadinimas konverguoja į tą patį kelią; įprastų failų `kqueue` varyti negali, todėl jie perduodami pagal poreikį paleidžiamiems failų baseino gaidyniams.

## Pagrindinės savybės

- Vienas deskriptoriaus įvykio ciklas: pateikimas, derlius ir pabudimas bendro naudojimo `kqueue`; pakeitimai į branduolį perduodami po 128 ir skaitoma `EV_ERROR` ataskaita, įvykio partijos riba taip pat 128.
- Kraštinio signalo pasirengimas: per pirmąjį perėmimą laikinai kaupiami `EVFILT_READ` ir `EVFILT_WRITE` (`EV_CLEAR`), o sekantį `submit_wait` ratą jie masiškai pateikiami registravimui; stabilioje būsenoje išsiųstas ir gautos srautas pakeitimų nebeatnauja; kiekvienas porthaursnis tiesiogiai sujungiamas su `Rc<SockReady>` vieno šerdies kešu, karštoje takuose be raktų.
- Tarpmenčių pabudimas: `MacWake` laiko bendrą budrumo ženkliuką ir registruotą `EVFILT_USER`; kai tikslinis ciklas veikia, keičiamas tik ženkliukas, o tikslinis ciklas miegant ar artėjant miegui – naudojamas `NOTE_TRIGGER`, kad patektų į branduolį.
- QoS priskyrimas: `MacTopo` iš `hw.perflevel*` nustato našumo ir efektyvumo branduolius, priskyrimo metu nustato `pthread` QoS klasę ir prideda „Mach" talpyklos afiniteto pasiūlymą.
- Nebūtinas disko baseinas: `FsPool` paleidžiamas per pirmą failo veiksmą; darbo gaidyniai su `QOS_CLASS_USER_INITIATED` reziduoja efektyvumo šerdyse, išvengdami sinchroninio antplūdžio tarpklastrinio žadinimo vėlavimo; branduolys ir darbo gaidyniai bendrauja per du 128 baitų išlygintus viengubo gamintojo ir vartotojo žiedus; žiedų laukai riboti viena kešo eilute (`FsOp` ≤ 48 baitų, `SubJob` ir `DoneJob` ≤ 64 baitų), laisvi `OpenPath` ir `IovSet` dėklai grąžinami į baseiną persinaudoti.
- Sinchroninis naikinimas: `MacFile` ir `MacSock` `Drop` per numatytus `file_drop` / `sock_drop` tiesiogiai išlaisvina deskriptorius ir pasirengimo registravimą perkviečiančiame gaidinyje, nealokuoja užduočių ir nepriklauso nuo ciklo veikimo.
- Statmenų savybių skiltys: `net`, `tcp`, `udp`, `uds`, `fs` – kiekviena vartojama atskirai, pagal poreikį įtraukiamos atitinkamos pirminės reikšmės.

## Savybių vartai

| Funkcija     | Įjungiamos kartu | Naujos galimybės                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Numatytoji tuščia funkcija | Nėra       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Nėra       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, lizdo paruoštumo lentelė                                |
| `tcp`      | `net`    | `TcpDriver` įgyvendinimas, `connectx` ryšio kūrimas, vektorinis siuntimas ir gavimas, pagal `kevent64_s::data` nurodymą valdomas gavimas                    |
| `udp`      | `net`    | `UdpDriver` įgyvendinimas, 64 paketų siuntimas ir gavimas partijomis, ECN siuntimas ir gavimas, prisijungusio lizdo paskirties adreso patikrinimas                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` kelių valdymų atomingas perdavimas)                                    |
| `fs`       | Nėra       | `MacFile`, `FsOp`, `FsPool`, visapushkas asinchroninių failų rinkinys su `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | Nėra       | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/kanalai) ir `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Nėra       | `ShmDriver` ir `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Nėra       | `ProcSpawnDriver` (`posix_spawnp` paveldėjimas pagal baltąjį sąrašą, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Nėra       | `TtyDriver` ir `MacRawGuard`                                                                         |
| `signal`   | Nėra       | `SignalDriver` ir `MacSignal` (`EVFILT_SIGNAL`)                                                     |

Kai kartu įjungti `fs` ir `tcp`, `MacDriver` papildomai įgyvendina `SendFileDriver`, per „Darwin" `sendfile` failo sritį perduodant į skelto.

## Failų išdėstymas

- `src/lib.rs`: modulio organizacija, savybių vartai ir crate šaknies viešos eksportai.
- `src/error.rs`: `MacError` ir konversija į `io::Error`.
- `src/topo.rs`: `MacTopo` topologijos analizė ir QoS priskyrimas, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: bendras budrumo ženkliukas ir `EVFILT_USER` pabudimo įgyvendinimas `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` ir `kevent64` įvykio ciklas.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, skelto adreso kodavimas ir paruoštumo laukimas.
- `src/tcp.rs`: `TcpDriver`, `connectx` sujungimas, vektorių persiuntimas, valdomas priėmimas ir `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` partijų apdorojimas ir per paketą atkrepšis.
- `src/uds.rs`: `UdsDriver`, „Unix" srities adreso kodavimas ir pasenusio kelio atkūrimas.
- `src/fs_pool.rs`: `FsPool`, vieno gamintojo vieno vartotojo žiedas, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` ir `SendFileDriver`.
- `examples/wake_cancel.rs`: tarpmenčių pabudimas, pagalbinis ištuvinimas, pakopinis pateikimas ir laisvės atkūrimo demonstracija.

## Naudojimas ir sąsajos

Žemiau pateiktas pilnas paleidžiamas pavyzdys atitinka `examples/wake_cancel.rs`:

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

### Pagrindinis variklis ir tarpmenčių pabudimas

- `MacPlatform` įgyvendina `Platform`, `probe_topo` grąžina `MacTopo`, `new_driver` sukuria dabartinei gredžiai priskirtą `Rc<MacDriver>` ir tarpmenčių perduodamą `MacWake`. `MacDriver::new` ekvivalentiškai naudojamas.
- `MacDriver` įgyvendina `IoDriver`, teikdamas `flush_submit`, `submit_wait`, `reclaim_idle` ir `local_wake`. `submit_wait(None)` laukia, kol bus baigta, pabudinta arba gautas signalas, `Some(d)` riboja laukimo trukmę; viršijant `i32::MAX` sekundžių laikas bus trumpintas.
- `MacDriver` taip pat turi `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ir `register_aux_drain`. Įjungus `net` teikiama `ready_live_cnt`, `ready_seg_cnt`; įjungus `fs` teikiama `fs_pool_started` ir `fs_pool`.
- `AuxDrain::drain` grąžina šio raundo apdorotų įrašų skaičių. `submit_wait` prieš miegą ir po grąžinimo po vieną kartą ištuvinima registratus šaltinius, todėl branduolinės gredelės įtraukti įrašai nelaukia laiko matuoklio, o kitų gredelės įtraukti įrašai atvyksta kartu su pabudimu.
- `MacWake` įgyvendina `RemoteWake`, `wake` gali būti kviečiama bet kurioje gredelėje. Uždarius ženkliuką, kvietimas tampa tuščiu veiksmu; kai tikslinis ciklas veikia, nustatomas tik bendras ženkliukas, o tikslinis ciklas būna laisvas – tik tada paleidžiamas `EVFILT_USER`.

### Topologijos aptikimas ir laikrodis

- `MacTopo` įgyvendina `Topology`, skaito `hw.nperflevels` bei `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, lygio nulį žymi kaip našumo branduolį, likusius – kaip efektyvumo branduolius; kai to medžio nėra, grįžtama prie `hw.logicalcpu`, `hw.ncpu` ir `hw.physicalcpu`.
- `pin_current` pagal branduolio tipą nustato `QOS_CLASS_USER_INTERACTIVE` arba `QOS_CLASS_UTILITY` ir per `thread_affinity_policy` užrašo talpyklos afiniteto ženkliuką; `pin_verify` perskaito afiniteto politiką, kai branduolys nepalaiko užklausos, panaudojama šios gredelės QoS pasiūlymas.
- `MacClock` įgyvendina `Clock`, `now_ns` ir `mono_now_ns` abu skaito `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Šis laikrodis teikiamas commpage, bandymas neprasideda sistemos kvietimo ir procesio gyvavimo metu išlieka monotoniškas.
- `platform` modulis egzistuoja tik macOS statymuose, `IS_NATIVE` visada tikra.

### Bendri skelto ir buferiai

Būtina įjungti `net` savybę.

- `UnboundSock` apgaubia dar nepriklausančio jokiam ciklui deskriptorą, įgyvendina `AsRawFd` ir `AsFd`, galima peržiūrėti protokolo šeimą ir tipą per `domain`, `sock_type`, ir perkelti pagal vertę tarp gredelės.
- `MacSock` yra ciklo priimtas skeltas, teikiantis `raw_fd`, `domain`, `sock_type` ir `AsRawFd`. Šis tipas negali būti perkeliamas tarp gredelės, destruktoriui grąžinama paruoštumo vieta.
- `MacBufPool` teikia `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ir `mapped_byte_cnt`; `MacManagedBuf` teikia `len`, `cap`, `is_empty`, `class`, `as_slice`, ir įgyvendina `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ir `SetLen`.
- `MacDriver` įgyvendina `NetDriver`, suteikdamas `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` bei numatytą `sock_drop`. Nauji deskriptoriai vienodai nustatomi neblokuojantiems, su `FD_CLOEXEC` ir `SO_NOSIGPIPE`, o pagal `SockCfg` taikomas adreso persinaudojimas, `TCP_NODELAY`, išsiųstų ir gautų buferiai bei `IPV6_V6ONLY`.
- Adreso kodavimas užrašomas į `sin_len` arba `sin6_len`; dekoduojant pirmiausia patikrinama, kad ilgis pakanka dengti adreso šeimą ir atitinkamą variantą, tada skaitomi laukai.

### TCP perdavimas ir failų siuntimas

- Įjungus `tcp` savybę, `MacDriver` įgyvendina `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ir `tcp_shutdown`.
- `tcp_connect_with` pirmiausia bando `connectx` ir išsiunčia pirmąjį paketą kartu su SYN; kai branduolys atmeta šį kvietimą, grįžtama įprastam `connect` su siuntimu. Asinhroninio sujungimo baigiantis, `SO_ERROR` skiria sėkmę ir atmetimą.
- Vektorių siuntimas ir priėmimas naudoja `readv` ir `writev`; iki 16 `iovec` laikomi stekelyje, viršijant – perkeliama ant kaupos ir ribojama `IOV_MAX`. `tcp_send_zc` „Darwin" neturi nulio kopijavimo kelio, tas pats kaip `tcp_send`.
- `tcp_recv_managed` skaito paruoštumo įvykio nešamą baitų pasiūlymą, esant poreikiui patikrina `FIONREAD` ir vieną `MSG_PEEK`, tada pagal pasiūlymą skolinasi mažiausios talpos baseino bloką; kai pasiūlymas netikslus, baseino blokas grąžinamas ir vėl miegama.
- Kai kartu įjungti `fs` ir `tcp`, `MacDriver::send_file_fd` ir `SendFileDriver::send_file_raw` naudoja `sendfile` failo sričiai perkelti į skelto. Branduolys ties `EAGAIN` ar signalo nutraukimu taip pat užrašo jau perkeltų baitų skaičių, ciklas pagal tai keičia poslinkį; nulio ilgio užklausos tiesiog grąžinamos prieš kvietimą.

### UDP partijų apdorojimas ir ECN

Būtina įjungti `udp` savybę.

- `MacDriver` įgyvendina `UdpDriver`, įskaitant sinchroninius nustatymus (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinhroninius vieno paketo ir partijų persiuntimus (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ir neblokavimo greitus kelius (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Vienos partijos riba – 64 datagramos. `recvmsg_x` ir `sendmsg_x` pirmojo naudojimo metu skaidomos per `dlsym(RTLD_DEFAULT, ...)` ir kešaujamos procesiui; kai simbolio nėra arba grąžinamas `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` – per paketą grįžtama prie `recvmsg` ir `sendmsg`. Derinimo statyme nustatant `HIO_MAC_UDP_NO_MSG_X` galima priversti eiti atkrepšio keliu.
- `MsghdrX` deklaruojama pagal XNU `struct msghdr_x`, kompiliacijos laikais teiginiai užfiksuojant kiekvieno viešo `msghdr` lauko poslinkį bei bendrą dydį ir suderinimą į tą struktūrą.
- Priėmimo pusė per `IP_RECVTOS` arba `IPV6_RECVTCLASS` skaito kiekvieno paketo srauto klasę, paima žemiausius du bitus kaip ECN kodą; `set_tos_ecn` atskirai užrašo `IP_TOS` ir `IPV6_TCLASS`.
- Sujungto skelto partijų siuntimas pirmiausia per `getpeername` perskaito kito galo ir lygina paketais; nesutapant pranešama `EISCONN`, kad išvengtume `sendmsg_x` sujungto greito keliu tyliai ignoruotų paskirties adresų.
- `set_gro` priima užklausą, bet nevykdo sujungimo, `gso_max_seg` grąžina 1; `udp_send_gso` kiekvieną segmentą perduoda kaip nepriklausomą datagramą partijos kvietimui.

### „Unix" srities skelto

Būtina įjungti `uds` savybę.

- `MacDriver` įgyvendina `UdsDriver`, teikdamas `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ir `uds_shutdown`.
- Kelias turi būti netuščias failų sistemos kelias: abstraktus pavadinimas, kurio pirmas baitas NUL, atmetamas, vidutinis NUL ir kelias, kartu su galiniu NUL, neįtilpstantis į `sun_path` ilgį, taip pat klaida; koduojant užrašomas `sun_len`, ilgis dengia adreso šeimą, kelią ir galinį NUL.
- `uds_bind` susidūrus su `EADDRINUSE` pirmiausia datagramos žondeliu bando prisijungti prie to kelio: tik pasenusi įrašai, kurie vis dar yra skelto failas ir grąžina `ECONNREFUSED`, yra pašalinami ir bandomi iš naujo, aktyvūs klausytojai, įprasti failai, katalogai ir simbolinės nuorodos lieka nepakitę.

### Failų veiksmai ir disko baseinas

Būtina įjungti `fs` savybę.

- `MacFile` teikia `raw_fd`, `AsRawFd` ir `Debug`. Deskriptoras saugomas kaip `Rc<OwnedFd>`, vykstanti operacija laiko savo kopiją, atšaukus ateitį ir atmetus ženkliuką, paskutinis laikytojas vis tiek uždaro.
- `FsPool` paleidžiama `MacDriver::fs_pool` pagal poreikį. `submit` grąžina `FsFuture`, `submit_batch` grąžina pagal įvedimo tvarką surikiuotą `Vec<FsFuture<R>>`, jų išeigos – `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ir `worker_qos` naudojami stebėti.
- `FsOp` teikia `nop`, `callback`, bei reikalaujančius kviečiojo užtikrinti deskriptoriaus ir buferio gyvumą nesaugius konstruktoriai `read_at`, `write_at`. Kai ateitis iš anksto atmesta, žiedo vietos atšaukimo ženkliukas trumpina, atmetama našta paliekama vietoje, o branduolinė grelė ištuvinant baigties įvykius ją paleidžia.
- Tarp branduolio ir darbinės gredelės – du 256 vietų vieno gamintojo vieno vartotojo žiedai, du indeksai užima po vieną 128 baitų talpyklos eilutę; darbinė grelė prieš miegą ir branduolinė grelė prieš durvėlę vykdo `SeqCst` barjerą, kad išvengtume ARM64 krovimo ir užrašymo pertvarkymo, kuris prarastų pabudimą. Darbinė grelė fiksuoja operacijos panikos ir paskelbia klaidingą baigtį, kad žiedo vieta nebūtų prarasta amžinai.
- `MacDriver` įgyvendina `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, numatytas `file_drop`, taip pat `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- „Darwin" neturi `O_DIRECT`, `direct_supported` grąžina tiesą, atidarant per `F_NOCACHE` išjungiamas to deskriptoriaus vieningas buferiavimo kešas, atmetus pasiūlymą atidarymas nepavyksta; `no_cache` tik stengiasi išjungti kešą. Įprasti skaitymai ir rašymai atskirai per `pread` ir `pwrite` pavesti darbinei gredžiai, vienkartinis ilgis neviršija `i32::MAX`; ženkliukas su `O_APPEND` keičiamas `write`, nes XNU `pwrite` atmeta pridedimo savybę.
- `file_sync` `SyncMode::Data` ir `SyncMode::Barrier` eina per `F_BARRIERFSYNC`, `SyncMode::Full` per `F_FULLFSYNC`; kai tomė nepalaiko atitinkamos komandos, grįžtama prie `fsync`. `fs_sync_dir` atidaro katalogą su `O_DIRECTORY` ir vykdo `F_FULLFSYNC`.
- `file_alloc` per `F_PREALLOCATE` ir `F_PEOFPOSMODE` rezervuoja iki tikslio pabaigos, pirmiausia reikalauja vientisumo, nepavykus – bandoma be vientisumo; `file_advise` per `F_RDAHEAD` perjungia seklinį ankstyvą skaitymą, `Advise::DontNeed` tiesiog grąžina.

### Ne macOS kryžmenis statymas

Ne macOS tikslui nemontuojami variklio, tinklo ir failų moduliai, eksportuojamas tik `MacError` ir `From<MacError> for io::Error`, `platform` moduliui nėra. Dėl to aukštesnio lygio darbo sritis gali užbaigti tarpplatforminio statymo ir patikrinimo Linux, Windows ir kt. aplinkose.
