# hio_linux

Linux pozadina za hio runtime, koja istovremeno osigurava `io_uring` ciklus događaja tipa završetak i `epoll` ciklus događaja tipa spremnost, te jednonuklearnom izvedbenom ciklusu pruža otkrivanje topologije, buđenje između nitki, fiksne datotečne slotove, TCP, kernel TLS, UDP batch obradu i agregaciju segmenata, Unix domenske utičnice te asinkrone datotečne primitive.

Jedno izdanje automatski odabire pozadinu prema okolišu izvršavanja: novi kerneli koriste `io_uring`, stariji kerneli ili ograničeni kontejneri koriste `epoll`. Oba ciklusa dijele isti skup javnih tipova; `LinuxDriver` i sve ručke su prebrojive vrste (enum) pozadine na razini kompilacije, sloj protokola ne mora znati stvarnu implementaciju.

Zahtjevi jezgre tipa završetak zadržavaju spremište i stanje opisa do povratka, a obične sustavne nitki ne pripadaju nijednom prstenu. `hio_linux` fiksira instancu prstena, aktivne slotove i spremište na jednome radnom jezgru, dijelajući samo ručku buđenja `LinuxWake` između nitki; buđenje ima prednost kroz zajednički atomski znak budnosti, radno jezgro u istom procesu može direktno isporučiti događaj završetka kroz prsten poruka.

## Ključna značajka

- Dvostruka adaptacija pozadina: `LinuxBackend` razlikuje automatski, prisiljeni `io_uring` i prisiljeni `epoll`; automatski način čuva zaključke otkrivanja u procesnoj tri-stanskoj keš memoriji (nepoznat, dostupan, nedostupan). U nepoznatom stanju prvo se provjeri `io_uring_disabled`, pa stvarni prsten – uspjeh označi dostupnost, odbacivanje sposobnosti označi nedostupnost; u dostupnom stanju prsten se odmah izgradi, a ako se u radu onemogući, promijeni u nedostupnost; u nedostupnom stanju direktno se koristi `epoll`. Privremeni nedostatak resursa samo se povlači, keš se ne mijenja.
- Neuspjeh znači povlačenje: kada `io_uring_setup` vrati `ENOSYS`, `EPERM`, `EACCES` ili `EINVAL`, označi se kao trajno nedostupno i prebaci na `epoll`; sustav s `io_uring_disabled=2` ne otkriva. Ostale greške izvan privremenog nedostatka resursa propagiraju se nepromijenjene i ne keširaju.
- Ručke preko pozadina odmah daju grešku: kada se utičnica ili datoteka iz `epoll` ciklusa prebaci `io_uring` vozaču, dobije se `InvalidInput`; ne dira se deskriptor koji ne pripada tom ciklusu.
- Sučelje jezgre bez omota: stavke reda za slanje, stavke reda za dovršetak i zajedničke zaglavlja prstena mapirane su bajt-po-bajt prema ABI jezgre, provjerene kompilacijskim assertionima veličine i pomaka, bez korištenja omotnih biblioteka trećih strana.
- Postupno pregovaranje značajki: inicijalizacija prstena vraća se na `EINVAL` zastave prema razini podrške verzije jezgre; otkrivanje operacijskih kodova i registracija deskriptora prstena aktiviraju se najbolje moguće te se u nedostatku vraćaju na opću stazu.
- Hibridno međujezgrno buđenje: `LinuxWake` drži zastavu probuđenosti, `eventfd` i deskriptor ciljanog prstena; ako ciljna jezgra ne spava, ne aktivira se poziv sustava, a dostava između radnih jezgri prioritetno koristi `IORING_OP_MSG_RING` dostavu bez ručke, dok obični prozori vraćaju se na `eventfd`.
- Asinkrono poništavanje i prikupljanje osiđenih: `OpFuture` u stanju u toku priprema vlasništvo nad buferom u kontekst slotova i postavlja asinkrono poništavanje na red; nakon kasnijeg povratka jezgre oslobađaju se bufri, posuđeni blokovi prstena bufera ili novi primljeni deskriptori.
- Jedna predaja s čekanjem: cikličko ispitivanje buđenja i privremeno pohranjene predaje ulaze u jezgru istim pozivom `submit_and_wait(1, ...)`, pa krug čekanja više ne zahtijeva dodatni sistemski poziv za predaju.
- Ponovna upotreba privremenih međuspremnika: otvaranje kratkih putanja i male operacije raspršenog prijenosa zajednički koriste `ScratchPool` unutar upravljačkog programa; međuspremnici putanja i tablice `iovec` ponovno se upotrebljavaju kroz krugove, a u mirovanju se višak postupno oslobađa do gornje granice zadržavanja.
- Jedno traženje slota: događaj završetka jednim pozivom `get_checked_mut` istodobno provjerava generaciju i dohvaća slot; završetci za oslobođene ili zastarjele slotove izravno se odbacuju, bez ponovljenog pretraživanja tablice.
- Sinkrona destrukcija: `LinuxFile` i `LinuxSock` dijele `Rc<OwnedFd>` za rad na jednoj jezgri, a svaka operacija u tijeku drži vlastiti klon; `Drop` putem zadanih `file_drop` / `sock_drop` u niti pozivatelja otkazuje i sigurno oslobađa, bez stavljanja zadataka u red čekanja.
- Uvjetni povrat resursa u mirovanju: `has_dirty_reclaim` postavlja se na istinito samo kada u slabu postoje stranice pogodne za povrat, kada je registriran hook za povrat ili kada privremeno pohranjeni međuspremnici premaše gornju granicu zadržavanja; petlja u mirovanju stoga može blokirati neograničeno dugo, a da se pritom ne vrti u prazno.
- Orogonalni rezovi značajki: `uring`, `poll` te `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` neovisno se gate kompiliraju; ne-Linux ciljevi kompiliraju se kao prazna knjižnica, osiguravajući da gornji workspace može dovršiti prekrossplatformske provjere.
- Hardversko i okolišno otkrivanje: modul `tune` čita `topology/core_type` i `cpu_capacity` za razlikovanje Perf/Eff jezgri (kada je datoteka nedostupna ili vrijednost nepoznata, sve se smatra Perfom), prati cgroup v2 `cpu.max` (ili v1 `cpu,cpuacct` montirani `cpu.cfs_quota_us`) lanac predaka za procjenu CPU kvote, te iz ACPI platformskih razina ili stanja baterije procjenjuje način niskog trošenja; `profile_env` sastavlja rezultate u `ProfileEnv`. `probe_eff_cpu_li` unutar istog otkrivanja daje popis energetski učinkovitih jezgri, `confine_eff_cpu` ograničava blokiranog radnika na taj skup, `bind_local_numa` postavlja `MPOL_PREFERRED` za NUMA čvor prvog dopuštene jezgre; pozvatelj koji već ima topologiju koristi `bind_local_numa_node` za direktnu specifikaciju čvora; kada kernel ne podržava, nema privilegija ili je čvor izvan raspona, vraća `false` bez greške.
- Zajedničke Linux primitive: topologija, satovi, signalni inžinija, batch skeniranje direktorija, izvedba procesa, zajednička memorija, praćenje datoteka i kernel TLS centralno su implementirani u [hio_linux_sys](https://docs.rs/hio_linux_sys); ova knjižnica samo veže ugovore i ponovno izvozi.

## Kontrola značajki

| Ime značajke   | Uključuje              | Nova sposobnost                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Značajke po zadanoj | `uring`, `poll`       | Dvostruka pozadina biriva                                                                                   |
| `uring`  | Nema                    | `io_uring` ciklus tipa završetak, sirovi prsten operacijski kôd `op_code`                                                  |
| `poll`   | `hio_epoll`           | `epoll` ciklus tipa spremnost                                                                             |
| `net`    | Nema                    | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` zajednički za obje pozadine; tabela fiksnih datotečnih slotova `io_uring` |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` upravlja primanje putem prstena spremišta (uključujući dopunu `ENOBUFS`) i `SEND_ZC`, `epoll` vozi prijenos tipa spremnost   |
| `ktls`   | Nema                    | Ugradnja ključeva `SOL_TLS` / `TCP_ULP`; kada je istovremeno uključen `tcp`, `LinuxSock` implementira `AsKtlsFd`                      |
| `udp`    | `net`                 | `UdpDriver`, batch prijenos 64 paketa i neblokantna brza staza; `io_uring` dodatno GSO/GRO agregacija segmenata                   |
| `uds`    | `net`                 | Implementacija `UdsDriver`, `AF_UNIX` putanje i apstraktne utičnice, asinkrono povezivanje i prijenos                                       |
| `fs`     | Nema                    | `LinuxFile`, `FsDriver` čitanje/pisanje na specifičnoj poziciji, `O_DIRECT`, `fsync`/`fdatasync`, predalokacija i upravljanje direktorijima            |
| `signal` | Nema                    | `SignalDriver`, `LinuxSignal`; obje pozadine dijele `sigaction` rukovatelj i deskriptor slot buđenja                   |
| `shm`    | Nema                    | `ShmDriver` i `LinuxShm`                                                                      |
| `proc`   | Nema                    | `ProcSpawnDriver`, `proc_spawn` i `proc_kill`                                                  |
| `tty`    | Nema                    | `TtyDriver` i `LinuxRawGuard`                                                                 |
| `watch`  | Nema                    | `WatchDriver`, praćenje direktorija, čekanje završetka procesa i čekanje sirovog deskriptora                                           |

Potrebno je imati barem `uring` ili `poll`, inače Linux cilj ne može kompilirati. Kada su istovremeno uključene `fs` i `tcp`, `LinuxDriver` dodatno implementira `SendFileDriver`: `io_uring` koristi prsten cijevi `splice`, `epoll` koristi `sendfile`.

## Raspored datoteka

Ova knjižnica zadrži samo odabir pozadine i prijenosivni sloj ručki; implementacije dvaju ciklusa događaja nalaze se u njihovim respektivnim pozadinskim knjižnicama.

- `src/lib.rs`: organizacija modula, kontrola značajki i javni izvozi korijena cratea.
- `src/tune.rs`: Vrsta P/E jezgri i popis energetski učinkovitih jezgri, cgroup CPU kvota, stanje niskog trošenja i NUMA lokalno vezanje otkrivanja.
- `src/select/mod.rs`: Odabir `LinuxBackend`, jednokratno otkrivanje, ugovorno preusmjeravanje za `LinuxDriver` / `LinuxWake` / `LinuxPlatform` i sve prebrojive vrste ručki.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` zajednički za obje pozadine, te ugradnja ključeva `AsKtlsFd` za `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Preusmjeravanje svakog ugovora vozača prema trenutnoj pozadini u `io_uring` ili `epoll`.
- Topologija, satovi, signalni inžinija, batch skeniranje direktorija, izvedba procesa, zajednička memorija, praćenje datoteka i kernel TLS implementirani su u hio_linux_sys; korijen knjižnice samo ponovno izvozi `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` i kTLS sučelje.
- Implementacija `io_uring` tipa završetak (kernel ABI, prsten, otkaživanje, buđenje, utičnice, prsten spremišta i datotečne primitive) nalazi se u [hio_uring](https://docs.rs/hio_uring).
- Implementacija `epoll` tipa spremnost nalazi se u [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demo međuprozorskog buđenja, asinkronog praznog opsega i povratka bufera pri isteku vremena.

## Korištenje i sučelje

Sljedeći potpuni pokretljivi primjer odgovara `examples/wake_cancel.rs`:

```rust
//! Miješano buđenje, asinkrona prazna operacija i vraćanje spremišta s vremenom isteka na jednoj Linux ciklusu događaja.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Pokretanje demo.
  pub fn run() -> io::Result<()> {
    // Sirova prazna operacija i slot vremena isteka postoje samo u pozadini tipa završetak.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Obične sustavne nitki ne drže prsten, stoga mogu samo povećati broj događaja.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asinkrona prazna operacija završava se kroz isti ciklus.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Vrijeme isteka zadržava spremište živim; nakon isteka vraća se nepromijenjeno.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Odabir pozadine

- `LinuxBackend::Auto` po zadanoj automatski otkriva: varijabla okoliša `HIO_LINUX_BACKEND` ima prednost, zatim se čita `/proc/sys/kernel/io_uring_disabled`, na kraju se provjerava jednim stvarnim `io_uring_setup`; uspješno izgrađeni prsten odmah se stavlja u upotrebu, ne stvara se dodatni prsten za otkrivanje.
- `HIO_LINUX_BACKEND` prihvaća `auto`, `uring`, `io_uring`, `epoll` i `poll`; ostale vrijednosti vraćaju `InvalidInput`.
- `LinuxDriver::with_backend` može eksplicitno prisiliti pozadinu; zahtjev za pozadinom koja nije kompilirana vraća `Unsupported`.
- `LinuxDriver::backend` vraća stvarno korištenu `IoUring` ili `Epoll`.
- `LinuxPlatform::new_driver` ekvivalentno je `LinuxDriver::new`, koristi automatski način.

### Osnovni driver i međujezgrno buđenje

- `LinuxPlatform` implementira `Platform`, putem `new_driver` stvara vezu s trenutnim prozorom `Rc<LinuxDriver>` i `LinuxWake` koji se može prenijeti između prozora.
- `LinuxDriver` implementira `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) te pruža `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` i metode opažanja stanja (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). `epoll` pozadina nema sirove prstene slotove; te opažajne metode vraćaju nulu ili `false`, metode predaje vraćaju `Unsupported`.
- `LinuxWake` implementira `RemoteWake`; `wake` namijenjen je običnim nitkama, `wake_from_core` preferira direktno slanje kroz prsten poruka kada pozivajuća nitka drži vozač i obje strane su `io_uring`, inače se povlači na `eventfd`.
- `op_code` izlaže konstante `io_uring` operacijskih kodova koje koristi unutarnja sonda.

### Detekcija topologije i satnica

- `LinuxTopo` implementira `Topology`, čita CPU sustava, NUMA čvorove, skupove hyperthreadinga te ograničenja cpuset/cgroup i pruža vezanje afinosti jezgri.
- `LinuxClock` implementira `Clock`; `mono_now_ns` vraća monotonu nanosekundnu vremensku oznaku.
- `platform::IS_NATIVE` označava je li trenutna izgradnja namijenjena Linux platformi.

### Opći utici i fiksna datotečna tablica

Potrebno uključiti značajku `net`.

- `UnboundSock` enkapsulira sirovi deskriptor utičnice još nije vezan za specifični ciklus događaja (implementira `AsRawFd` i `AsFd`, `domain` / `sock_type` pokazuju obitelj i tip protokola), može se migrirati na ciljno jezgro putem `sock_adopt`.
- `LinuxSock` sastoji se od `io_uring` ili `epoll` varijante, pruža `raw_fd`, `domain`, `sock_type` i `detach_fd`; `io_uring` varijanta ima i indeks fiksne datotečne slotove `fixed_idx`, pri oslobađanju vlasništva automatski se odjavljuje slot i zatvara deskriptor.
- `LinuxBufPool` i `LinuxManagedBuf` pružaju primanja spremišta upravljanu po arénama stranica, opažanje `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; `io_uring` varijanta dodatno ima `pbuf_active`, `enobuf_cnt` i direktno `alloc`, `epoll` varijanta uzima prema potrebi kroz kernel bytes hint.
- Obje pozadine `LinuxDriver` implementiraju `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, zadani `sock_drop`); opažanje fiksne datotečne tabele (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) pod `epoll` vraća nulu.

### TCP prijenos i šifriranje jezgre

- Nakon uključivanja značajke `tcp`, `LinuxDriver` implementira `TcpDriver`, pokrivajući `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (podrška za TFO povezivanje), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- Kada se istovremeno uključe `tcp` i `ktls`, izvoze se `install_ktls_key`, konstante `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` te strukture serije `TlsCryptoInfo`; `LinuxSock` omogućuje upotrebu `AsKtlsFd` za ugradnju ključeva za slanje/primanje u jezgru.

### UDP obrada u serijama i agregacija segmenata

Potrebno uključiti značajku `udp`.

- `LinuxDriver` implementira `UdpDriver`, uključujući sinkrono podešavanje (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinkrono slanje/primanje pojedinačnih i serijskih paketa (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) i neblokirajući brzi put (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Gornja granica po seriji je 64 datagrama; GSO gornja granica opterećenja po paketu konvergira po obitelji protokola na 65507 bajtova za IPv4 / 65487 bajtova za nativni IPv6 (nakon neuspjeha sonde `gso_max_seg` ili eskalacije vraća 1); kada jezgra ne podržava `UDP_SEGMENT` ili prijavljuje pogrešku prekoračenja, automatski se dijeli ili prebacuje na put `sendmmsg`.

### Unix domenski utici

Potrebno uključiti značajku `uds`.

- `LinuxDriver` implementira `UdsDriver`, pružajući `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`, s podrškom za staze i apstraktne imenske prostore utika.

### Operacije s datotekama i zero-copy slanje

- Nakon uključivanja značajke `fs` izvozi se `LinuxFile` (`raw_fd` i `AsRawFd`), `LinuxDriver` implementira `FsDriver`, `Cap::direct_io` je istinito, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (pod `io_uring` `SyncMode::Data` i `SyncMode::Barrier` koriste `IORING_FSYNC_DATASYNC`, pod `epoll` odgovara `fdatasync`, `SyncMode::Full` koristi `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, zadani `file_drop`, te `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kada su istovremeno uključene `fs` i `tcp`, `LinuxDriver` implementira `SendFileDriver::send_file_raw`: `io_uring` kešira par cijevi unutar jezgre i asinkrono prenosi datotečni interval do streaming utičnice putem `splice`, `epoll` umjesto toga koristi `sendfile(2)` za isto nul-kopiranje slanje.
- `io_uring` podržava fiksna spremišta: `register_buf_li` registrira `IORING_REGISTER_BUFFERS` s `IoSliceRaw` popisom, `file_read_fixed_at` i `file_write_fixed_at` koriste indeks slotova za `READ_FIXED` / `WRITE_FIXED`, izbjegavajući troškove zaključavanja stranica pri svakom prijenosu; `unregister_buf_li` odjavljuje, a pri oslobađanju vozača se automatski odjavljuje prije zatvaranja prstena.
- `register_buf_li` je `unsafe` metoda: tijekom registracije adresa i duljina spremišta moraju ostati valjane, ne mogu se osloboditi ni preraspodijeliti. `epoll` pozadina nema fiksnu tablicu spremišta, registracija vraća `Unsupported`, odjava je prazna operacija.

### Kroz-platformska izgradnja van Linuxa

Pod ne-Linux ciljevima ne izvoze se vozači, mrežne ni datotečne vrste; tijelo knjižnice je prazno, osiguravajući da gornji workspace može dovršiti prekrossplatformsku kompilaciju i provjere u okruženjima poput macOS i Windows.
