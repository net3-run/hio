# hio_epoll

Linux pozadina za hio runtime, zasnovana na spremnosti. Jedan `epoll` deskriptor nosi jednonuklearni ciklus događaja, a pruža buđenje između navoja, topologiju i sat, upravljanje spremnošću utičnica, TCP, UDP, Unix domenske utičnice, operacije s datotekama, praćenje signala i `sendfile` slanje.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) može se koristiti izravno, a u automatskom režimu služi kao rezervna pozadina kada jezgra ne podržava `io_uring` (npr. ispod 5.1) ili kada su dozvole spremnika ograničene. Oba dijele isti skup javnih tipova i ugovor za pogon [hio_trait](https://docs.rs/hio_trait); gornji protokoli ne moraju znati koju pozadinu stvarno koriste.

`epoll` ne može pokretati uobičajene datoteke; pozivi koji uključuju disk preusmjeravaju se u zajednički navoj diskovog bazena koji se pokreće po potrebi, a događaji završetka se vraćaju u ciklus događaja uz buđenje.

## Ključne značajke

- Ciklus događaja s jednim deskriptorom: `epoll_create1` stvara ciklus, `epoll_pwait2` ubire spremne događaje s nasekundskim tajmerom (starije jezgre se vraćaju na `epoll_wait` s milisekundama zaokruženim prema gore); najviše 128 događaja po krugu, a nakon oporavka neaktivnosti zadržava se 32 slot-a.
- Ivično okidanje: pri usvojenju utičnice jednom se registrira čitalački interes `EPOLLIN | EPOLLET | EPOLLRDHUP`; ivica na čitačkoj strani izvještava samo o stvarnim skokovima stanja; `HIO_EPOLL_ET=0` omogućuje povratak na razinsko okidanje pri stvaranju ciklusa. `EPOLLOUT` ostaje razinski okidač i aktivira se samo kada pavač stane, čime se sprječava da gotovo uvijek istinito pisačko stanje spriječi ciklus da se uspava. Po utičnici se bilježi obrazac interesa koji je jezgra registrirala; `EPOLL_CTL_MOD` šalje se samo kad se obrazac promijeni; neuspjela izmjena briše keširane bitove spremnosti i prepusta grešku sljedećem čekanju – nikad se ne tretira kao spremnost.
- Vrata keširanja spremnosti na čitačkoj strani: kad je čitanje kraće od kapaciteta bufera, dokazuje se da je utičnica ispražnjena i odmah se brišu bitovi `RD_READY` / `RD_ASSUMED`, pa sljedeće primanje stane na `epoll_pwait2`; kad se prozor ispuni, keširani bitovi se zadržavaju – ivična jezgra više neće izvještavati o istom čitačkom stanju, a keširani bitovi omogućuju da sljedeće primanje uđe izravno u jezgru bez trajnog stajanja. Rezultat od nula bajtova (poluzatvaranje na drugom kraju) također zadržava keširane bitove, a naknadna čitanja i dalje izravno vraćaju 0. Dokumentacija modula navodi ovaj invariant "isprazni do `EAGAIN` ili zadrži puni prozor".
- Keširanje spremnosti i provjera generacija: ručka omota dijeljeni pogon [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock`, izravno drži `Rc<SockReady>`; vrući put čita keširane bitove, ne posuđuje pogon ni traži tablu; `SockReadyTable` za svaki slot provjerava generaciju `ReadyKey` – kasni jezgrini događaji ne pogađaju oslobođene ili ponovno korištene slotove.
- Izolacija poluzatvaranja i isteklih grešaka: `EPOLLRDHUP` bilježi se kao `RD_EOF`, što označava samo da je drugi kraj zatvorio pisačku stranu – ne budi pisačko čekanje; pri `WouldBlock` brišu se keširani bitovi i zastarjeli `RD_ERR`, a greške koje još postoje izvještava sljedeći `EPOLLERR`.
- Slanje bez signala: putanja `send` uvijek nosi `MSG_NOSIGNAL`; reset na drugom kraju vraća se kao greška, bez stvaranja `SIGPIPE`.
- Brzo upitivanje utičnica: kada `DriverCfg.net_busy_poll_us` nije nula, usvojene utičnice (uključujući `sock_from_std_tcp` / `sock_from_std_udp`) jednom postavljaju `SO_BUSY_POLL`, a prema jezgru na kojem se trenutno nalazi pozivni navoj postavljaju `SO_INCOMING_CPU`, tako da mrežni stack zadrži meki prekid za primanje paketa te utičnice na istom jezgru. Ako jezgra ne podržava ili odbija bilo koju opciju, zadržava se samo zadani put prekidova, a usvajanje i dalje uspije.
- Buđenje između navoja: `EpollWake` sastoji se od `eventfd` i zajedničkog `AwakeFlag`. Dok ciljni ciklus radi, postavlja se samo zastavica; brojač se piše tek kada ciklus upravo ulazi u san; buđenje nakon zatvaranja ciklusa ništa ne radi.
- Čist krug s nulom posuđivanja: stanje signalnog dežurstva kešira se u `EpollDriver`-u; kada nema poslušalaca, cijeli krug preskače posuđivanje signalnog stanja; četiri navojno-lokalna odložena oslobađajuća retka prvo se provjeravaju za praznost – prazan krug ne razrađuje slabe reference ni uzima posudbu retka.
- Ponovna upotreba generacijskih tablica slotova: slotove za poslušanje kataloga / procesa / sirovih deskriptora i montiranja održava `GenSlab` iz [hio_slab](https://docs.rs/hio_slab); po indeksu i generaciji O(1) se locira – kasni jezgrini događaji ne pogađaju oslobođene ili ponovno korištene slotove.
- Ponovna upotreba zajedničkog temelja: [hio_posix](https://docs.rs/hio_posix) pruža navojni bazen datoteka i utičnične pomoćne funkcije; [hio_linux_sys](https://docs.rs/hio_linux_sys) pruža topologiju, sat, signalni pogon, grupno skeniranje kataloga, izvođenje procesa, zajedničku memoriju, praćenje datoteka i opitivanje sirovih deskriptora – obje Linux pozadine dijele istu implementaciju.
- Zero-copy unutar jezgre: kad su istodobno uključeni `fs` i `tcp`, implementira se `SendFileDriver` – preko `libc::sendfile` datotečni raspon se prenosi u tokovnu utičnicu; najviše 1 MiB po pozivu, a kad se priradna sprema ispuni, stane na spremnost pisanja i nastavi.
- Sinhrono uništavanje: `Drop` na `EpollSock` u pozivnom navoju, siguran prema poništavanju, odjavljuje interes, vraća slot, zatvara deskriptor i budi zadržane zadatke; `EpollFile` dijeli deskriptor preko `Rc<OwnedFd>`, svaka operacija u tijeku drži klon, a zadnji posjedovatelj zatvara. Gornji sloj preko zadanih `sock_drop` / `file_drop` izravno otklanja ručice – oslobađanje ne raspoređuje zadatke.
- Ortogonalno razdijeljene značajke: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty` i `watch` svaka se zasebno kontroliraju, a odgovarajući primitivi uvode se prema potrebi; i dalje je moguće kompajlirati za ciljeve koji nisu Linux.

## Ograničenja značajki

| Značajka | Uključuje | Nova sposobnost |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Zadana prazna značajka | Bez | `EpollPlatform`, `EpollDriver`, `EpollWake` |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, stanja spremnosti soketa te `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | implementacija `TcpDriver`, vektorski prijem i slanje, upravljani prijem paketa s blokovima iznajmljenim prema prilagodljivim klasama veličina                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | implementacija `UdpDriver`, grupni prijem i slanje po 64 paketa, prijem i slanje s ECN-om te segmentirano slanje                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | implementacija `UdsDriver`, soketi s putanjama i apstraktnim prostorima naziva                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, sa zajedničkim mehanizmom [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)                              |
| `ktls`     | `hio_linux_sys/ktls` | kad je uz to omogućen i `tcp`, `EpollSock` implementira `AsKtlsFd`: `ktls_supported` prijavljuje rezultat ispitivanja, a `install_ktls` putem `install_ktls_stream` instalira ključeve za prijem i slanje |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, pri čemu je ručica signala `LinuxSignal` iz hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` i `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` i `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` i `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, praćenje direktorija, čekanje na završetak procesa, čekanje na sirovim deskriptorima i praćenje tablice montiranja `EpollMountWatch`            |

Kad su istodobno uključeni `fs` i `tcp`, `EpollDriver` dodatno implementira `SendFileDriver`.

## Raspored datoteka

- `src/lib.rs`: organizacija modula, ograničenja značajki i javno izvoz iz crate korijena.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, petlja događaja `epoll`, zajedničko stanje spremnosti `ReactorInner`, pomoćno pražnjenje i odgođeni red `hio_slab::DeferQueue` (promjene interesa za pisanje, oslobađanje soketa i slušatelja).
- `src/wake.rs`: `EpollWake` sastavljeno od `eventfd` i `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementacija `ReactorHost`, preusmjeravanje `NetDriver` / `NetStdDriver` u zajednički pogon te vrata keširanja spremnosti na čitačkoj strani (`note_stream_read`).
- `src/tcp.rs`: preusmjeravanje `TcpDriver` i raspršeno `MSG_NOSIGNAL` slanje `StreamVecHost`.
- `src/udp.rs`: preusmjeravanje `UdpDriver` i paket-po-paket povlačenje `UdpBatchHost`.
- `src/uds.rs`: preusmjeravanje `UdsDriver`; putanje i apstraktne imenske prostore kodira zajednički pogon.
- `src/fs.rs`: nejasna `EpollFile` ručka, vezanje `FsBlockHost` i preusmjeravanje `FsDriver`; opće operacije pruža `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, raspršeno-sakupno čitanje/pisanje, zaključavanje raspona, veze i vremenski pečati.
- `src/fs_bulk.rs`: grupno skeniranje kataloga i upit podataka volumena iz hio_linux_sys prebacuje se u diskovni bazen za izvršenje.
- `src/signal.rs`: `SignalDriver`, povezan s procesnim signalnim registrom iz hio_linux_sys.
- `src/watch.rs`: `WatchDriver` i tablica tokena slotova temeljena na `GenSlab`; čekanje kataloga, završetka procesa i sirovih deskriptora.
- `src/mount.rs`: poslušanje tablice montiranja `EpollMountWatch` i tablica čekanja slotova temeljena na `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`, vezan na implementaciju izvođenja procesa iz hio_linux_sys.
- `src/shm.rs`: `ShmDriver` i `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, prenošenje datotečnih raspona preko `libc::sendfile`.
- `src/net_ext.rs`: prilagodba utičnica `NetExtDriver` i izvoz nativnih ručica.
- `src/uds_pass.rs`: prijenos više deskriptora; `MAX_PASS_FD` i pomoćne funkcije slanja/primanja dolaze iz zajedničkog pogona.
- `src/tty.rs`: sirovi način terminala i čitanje/pisanje dimenzija.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` i `epoll.rs` pokrivaju kontrolu spremnosti, tablice slotova i odgođene redove; integracijski testovi nalaze se u korijenskom direktoriju `tests/`.
- Topologiju i sat pruža hio_linux_sys; ovaj crate ih ne izvozi ponovno.

## Uporaba i sučelje

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Drugi navoji mogu klonirati EpollWake i zatim pozvati wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Osnovni pogon i buđenje između navoja

- `EpollPlatform` implementira `Platform`: `probe_topo` vraća `LinuxTopo` iz hio_linux_sys, a `new_driver` stvara `Rc<EpollDriver>` vezan uz trenutačni navoj i `EpollWake` koji se može klonirati između navoja. `EpollDriver::new` je privatan; konstruiranje ide isključivo kroz taj ulaz.
- `EpollDriver` implementira `IoDriver`: `flush_submit` (model spremnosti nema red za slanje, vraća broj signaliziranih dostava zaključanih u ovom krugu), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (vraća `epoll` deskriptor) i `local_wake`.
- `EpollDriver::cfg()` vraća `DriverCfg` iz konstrukcije; `register_aux_drain` registrira sloju referencu pomoćni hook za ispražnjenje; nakon uključivanja `fs`, `fs_pool_started` i `fs_pool` odnoso izvještavaju i pokreću diskovni bazen ovog ciklusa.
- `EpollWake` implementira `RemoteWake`; `wake` može se pozvati iz bilo kojeg navoja. Ručku generira `new_driver`, a klonovi dijele isti `eventfd`; nakon zatvaranja ciklusa poziv postaje prazna operacija.
- `hio_posix::aux::AuxDrain::drain` vraća broj stavki obrađenih u ovom krugu. `submit_wait` ispražnjava registrirane izvore jednom prije sna i jednom nakon povratka; stavke koje navoj potisne ne moraju čekati tajmer.

### Topologija i sat

- `LinuxTopo` iz hio_linux_sys implementira `Topology`; čita dopuštene logičke procesore i pruža vezanje na jezgro putem `pin_current` i `pin_verify`.
- `LinuxClock` iz hio_linux_sys implementira `Clock`; `now_ns` čita monoton sat, a `mono_now_ns` vraća nasekundski pečat istog sata.
- `platform::IS_NATIVE` označava je li trenutačna gradnja usmjerena na Linux platformu.

### Utičnice i buferi

Potrebno je uključiti značajku `net`.

- `UnboundSock` omotava deskriptor koji još ne pripada nekom ciklusu; implementira `AsRawFd` i `AsFd`, a putem `domain` i `sock_type` mogu se pregledati obitelj protokola i tip; po vrijednosti se premješta na ciljno jezgro.
- `EpollSock` je utičnica koju je ciklus usvojio; pruža `raw_fd`, `domain`, `sock_type` i `AsRawFd`. Ovaj tip nije prenosiv između navoja; nakon zatvaranja `raw_fd` vraća `-1`.
- `EpollBufPool` i `EpollManagedBuf` tipni su sinonimi za `ManagedBufPool` i `ManagedBuf` iz [hio_buf](https://docs.rs/hio_buf), a dijele istu implementaciju s ostalim pozadinama.
- `EpollDriver` implementira `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` i zadani `sock_drop`; dodatno implementira `NetStdDriver`, koji pruža `sock_from_std_tcp` i `sock_from_std_udp`.
- Novi deskriptori se jednoliko postavljaju u neblokirajući način s `FD_CLOEXEC`, a prema `SockCfg` primjenjuju se opcije poput ponovne upotrebe adrese, bufera za primanje i slanje te `IPV6_V6ONLY`.

### TCP i slanje datoteke

Potrebno je uključiti značajku `tcp`.

- `EpollDriver` implementira `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- `tcp_connect_with` prvo dovrši uobičajenu uspostavu veze pa pošalje prvi paket; asinhrona uspostava koristi spremnost pisanja kao signal, a `SO_ERROR` razlikuje uspjeh od odbijanja.
- `tcp_recv_managed` prihvata samo čitalku spremnost koju je dostavila jezgra; po utičnici se koristi 3-bitni prilagodljivi razred veličine (K1/K2/K4/K16/K64, početni K4) za zakup blokova iz bazena: puno čitanje bloka diže za jedan razred, uzastopna kratka čitanja spuštaju za jedan razred, `EAGAIN` zadržava razred. Vrući put više ne poziva `FIONREAD`, niti treba `MSG_PEEK` provjeru zastarjelih ivica; `FIONREAD` zadržan je isključivo kao javni upit sposobnosti u `NetExtDriver::sock_fionread`.
- Vektorsko primanje koristi `readv`, vektorsko slanje koristi `sendmsg` s `MSG_NOSIGNAL`; do 16 `iovec` stavki stavi se na stack, a prekomjeranje se preseli na heap i podliježe ograničenju `UIO_MAXIOV`. `tcp_send_zc` u `epoll`-u nema zero-copy putanje, ponaša se isto kao `tcp_send`.
- Kad su istodobno uključeni `fs` i `tcp`, `SendFileDriver::send_file_raw` prenosi datotečni raspon putem `sendfile`; pomak izvan opsega predstavitivog za `i64` izaziva grešku, dužina se skraćuje preostalim predstavljivim rasponom, a zahtjev nulte dužine se izravno vraća.
- Nakon omogućavanja `ktls`, implementacija `AsKtlsFd` za `EpollSock` putem `ktls_supported` prijavljuje predmemorirani rezultat funkcije `probe_kernel_tls`, a `install_ktls` putem `install_ktls_stream` odbacuje ručice koje nisu tipa stream te instalira ključeve za prijem i slanje; kada ta značajka nije omogućena, `AsKtlsFd` ima praznu implementaciju, a bit mogućnosti nije postavljen.

### UDP prijenos

Potrebno je uključiti značajku `udp`.

- `EpollDriver` implementira `UdpDriver`: sinkrono konfigurira `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asinkroni prijem i slanje putem `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; neblokirajuće brze putanje `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Ograničenje po batchu je 64 datagrama. Batch primanje/slanje prvo pokušava dovršiti cijeli batch jednim `recvmmsg` / `sendmmsg`; ako jezgra nema implementaciju, povlači se na paket-po-paket `recvmsg` / `sendmsg`.
- `set_gro` postavlja `UDP_GRO`; `gso_max_seg` jednom probnim postavljanjem detektira podršku `UDP_SEGMENT` i vraća gornju granicu opterećenja prema obitelji adresa (IPv4 65507, IPv6 65487); kod neuspjelog detektiranja ili resetiranja vraća 1; `udp_send_gso` spaja najviše 64 segmenta u jedan `sendmsg` s `UDP_SEGMENT`.
- Ciljna adresa povezane utičnice provjerava se keširanim parnim upisnikom iz usvojenja i `udp_connect`; batch slanje ne poziva `getpeername` za svaki batch; kod neusklađenosti ciljne adrese odbija se s `EISCONN`.

### Unix domenske utičnice

Potrebno je uključiti značajku `uds`.

- `EpollDriver` implementira `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`; podržava putanje u datotečnom sustavu i apstraktne nazive čiji je prvi bajt NUL.
- `uds_bind` pri `EADDRINUSE` prvo ispituje putanju; samo zastarjeli upisnik koji je još utičnična datoteka i odbija povezivanje briše se i ponovno se pokušava; aktivni poslušatelji i obične datoteke ostaju nepromijenjeni.

### Operacije s datotekama

Potrebno je uključiti značajku `fs`.

- `EpollFile` pruža `raw_fd`, `AsRawFd` i `Debug`. Nakon zatvaranja `raw_fd` vraća `-1`.
- `EpollDriver` implementira `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, zadani `file_drop`, te `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` podržava `O_DIRECT` i upute za isključivanje keširanja; pozicionirano čitanje/pisanje koristi `pread` i `pwrite`, ne pomiče zajedničku kazaljku datoteke; `SyncMode::Data` i `Barrier` u `file_sync` koriste `fdatasync`, a `Full` koristi `fsync`.
- `EpollDriver` implementira `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` i `fs_set_time`.

### Signali

Potrebno je uključiti značajku `signal`.

- `EpollDriver` implementira `SignalDriver`; `Cap::signal` je `POSIX_SUPPORTED`; pruža `signal_open`, `signal_next` i `signal_close`; signalna ručka je `hio_linux_sys::signal::LinuxSignal`, a dijeli istu procesnu signalnu registraciju i procesor s `io_uring` pozadinom.
- Stanje dežurstva kešira se u pogonu; `signal_open` postavlja istinito, `signal_close` i zatvaranje ciklusa osvježavaju prema stvarnom stanju; krug bez poslušalaca ne posuđuje signalno stanje.

### Međuplatformeni build

Na ne-Linux ciljevima tijelo crate-a je prazno – tipovi pogona, mreže, datoteka i signala ne postoje. Gornja radna područja zato mogu dovršiti međuplatformeno kompiliranje i provjeravanje u okruženjima poput macOS i Windows.
