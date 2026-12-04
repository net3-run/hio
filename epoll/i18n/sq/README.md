# hio_epoll

Backend-i me bazë gatishmëri për Linux në kohën e ekzekutimit të hio. Ai mban cikin e ngjarjeve me një bërthorë duke përdorur një deskriptor të vetëm `epoll` dhe ofron zgjutje ndërrrëthore, topologji e orari, menaxhim gatishmërie socket-esh, TCP, UDP, socket-e Unix domain, operacione skedarësh, vërejtje sinjalesh dhe dërgesë me `sendfile`.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) mund përdoret direkt si crate, ose në mënyrën automatike mund të kthehet te ky crate kur bërthora nuk e mbështet `io_uring` (p.sh. më e vjetër se 5.1) ose kur privilegjet e kontenierit janë të kufizuara. Të dyja ndajnë të njëjtat tipe publike dhe marrëveshjen e drejtuesit me [hio_trait](https://docs.rs/hio_trait); protokollat e sipërme nuk kanë nevojë të dinë backend-in konkret.

`epoll` nuk mund të drejtojë skedarë të rregullt; thirrjet që prekin diskun përcjehen te një rrëth i përbashkët i pishinit të diskut që niset vetëm kur kërkohet, dhe ngjarjet e përfundimit kthehen te cikli i ngjarjeve me zgjutjen.

## Veçoritë kryesore

- Cikli i ngjarjeve me një deskriptor: `epoll_create1` krijon cikin, `epoll_pwait2` merr gatishmëritë me kohërrëfim në nanosekonda (bërthorat e vjetra kthehen te `epoll_wait` me rrëthim lartë në milisekonda), maksimumi 128 ngjarje në rrotullim; pas ribashkimit në prani ruhen 32 vende.
- Shkakuar nga krena: kur një socket adoptohet, regjistrohet njëherë interesi i leximit `EPOLLIN | EPOLLET | EPOLLRDHUP`; krena e anës së leximit raportojnë vetëm tranzicionet e vërteta të gjendjes; `HIO_EPOLL_ET=0` lejon kthim te shkakuari me nivel gjatë krijimit të cikit. `EPOLLOUT` mbahe me nivel-shkakues dhe aktivizohet vetëm kur shkruasi është i ndaluar, për të shmangur që gjendja e dritshkrueshmërisë pothuajse gjithmonë e vërtetë të mos e lejojë cikin të flaksojë. Për çdo socket ruhet modeli i interesit i regjistruar nga bërthora, dhe `EPOLL_CTL_MOD` dërgohet vetëm kur modeli ndryshon; dështimi i ndryshimit pastron bitet e gatishmërisë të keshuarit dhe i dorëzon gabimin pritjes së ardhshme, kurrë nuk trajtohet si gatishmëri.
- Kontroll me keshim nga ana e leximit: kur një lexim është më i shkurtër se kapaciteti i butësë, kjo dërgon se socket-i është zbrazur, menjëherë pastrohen `RD_READY` / `RD_ASSUMED`; pranimi i ardhshëm ndalet te `epoll_pwait2`. Kur lexohet dritësa e plotë, bitet e keshuarit mbahen; bërthora e shkaktuar nga krena nuk raporton përsëri të njëjtën gjendje lexohshmërie, bitet e keshuarit lejojnë pranimin tjetër të hyjë direkt te bërthora pa ndalim të përhershëm. Rezultati me zero bajta (gjysmë-mbyllje e anës tjetër) gjithashtu mban bitet e keshuarit; leximet e mëvonshme kthejnë 0 direkt. Dokumenti i modulit specifikon këtë invariant "zbrazje deri te `EAGAIN` ose ruajtje dritëse e plotë".
- Kesh i gatishmërisë dhe verifikim gjinash: rrjeta mbyll `Sock` të motorit të përbashkët [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs), mban direkt `Rc<SockReady>`, rruga e ngrohtë lexon bitet e keshuarit pa huazuar drejtuesin dhe pa kërkuar tabelën; `SockReadyTable` verifikon gjeninën e `ReadyKey` për çdo vend, ngjarjet e vonuara të bërthorës nuk bien te vende të lirohuara ose ripërdorura.
- Gjysmë-mbyllje dhe izolim gabimesh të shpifura: `EPOLLRDHUP` shënohet si `RD_EOF`, tregon vetëm se ana tjetër mbylli anën e shkruarit, nuk zgjon pritësit e shkruarit; në `WouldBlock`, pastrohen bitet e keshuarit dhe `RD_ERR` i shpifur, gabimet e ende ekzistues raportohen nga `EPOLLERR` e ardhshme.
- Dërgim pa sinjale: rruga `send` përdor gjithmonë `MSG_NOSIGNAL`; rikthimi i kundërshtimit kthehet si gabim, pa gjenerim `SIGPIPE`.
- Kullim i ngarkuar i socket-esh: kur `DriverCfg.net_busy_poll_us` jo-zero, socket-et e adoptuara (përfshirë `sock_from_std_tcp` / `sock_from_std_udp`) caktojnë njëherësh `SO_BUSY_POLL` dhe sipas bërthorës ku ndodhet rrëthi thirrës caktojnë `SO_INCOMING_CPU`, që rrjeti të mbajë ndërprerjet e buta të pranimit të atij socket në të njëjtën bërthorë. Nëse bërthora nuk i mbështet ose i refuzon opsionet, mbetet rruga e default e ndërprerjeve, adoptions mbaron me sukses.
- Zgjutje ndërrrëthore: `EpollWake` përbëhet nga `eventfd` dhe `AwakeFlag` i përbashkët. Nëse cikli target po ekzekutohet, vetëm vë flamën; shkron counter vetëm kur cikli target po flen; zgjutja pas mbylljes së cikit është operim bosh.
- Rrotullim i pastër me zero huazime: gjendja e vërejtjes së sinjaleve keshohet te `EpollDriver`; pa dëgjues, rrotullimi i tërë e kalon huazimin e gjendjes së sinjaleve; katër radhatë vone-lirojmë lokale të rrëthit parandalojnë bos-in, rrotullimet bos nuk bëjnë degradim në referencë të dobët dhe nuk marrin huazim të radhatës.
- Ripërdorim i tabelës së vendeve me gjina: dëgjuesit e direktorisë / procesit / deskriptorëve origjinalë dhe dëgjimet e montimeve mbahen nga `GenSlab` i [hio_slab](https://docs.rs/hio_slab), vendosen me O(1) sipas indekseve dhe gjinave; ngjarjet e vonuara të bërthorës nuk bien te vende të lirohuara ose ripërdorura.
- Ripërdorim i bazës së përbashkët: [hio_posix](https://docs.rs/hio_posix) ofron pishin rrëthesh skedarësh dhe ndihmës socket-esh, [hio_linux_sys](https://docs.rs/hio_linux_sys) ofron topologji, orar, motor sinjalesh, skanim masiv direktorie, përcjellje procesesh, kujtesë të përbashkët, dëgjim skedarësh dhe kullim deskriptorësh origjinalë; të dyja backend-et Linux ndajnë të njëjtat implementime.
- Zero-copy brenda bërthorës: kur janë të aktivuara njëkohësisht `fs` dhe `tcp`, implementohet `SendFileDriver`, përmes `libc::sendfile` dërgon intervale skedarish te socket rrjedhës, maksimumi 1 MiB për thirrje; kur butësa e dërgimit plotësohet, ndalet te gatishmëria e dritshkrueshmërisë për vazhdim.
- Destruksion sinkron: `Drop` i `EpollSock` në rrëthin thirrës anulon sigurtësisht interesi, rikthen vendin, mbyll deskriptorin dhe zgjon detyrat e ndaluara; `EpollFile` ndan deskriptorin me `Rc<OwnedFd>`, operacionet në rrugë çdo i mban kopje, mbanësi i fundit mbyll. Sipërme merr me default `sock_drop` / `file_drop` duke lënë rrjetën, liroja nuk dërgon detyra.
- Fishekë ortogonale vetimesh: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — seci e ka portën e vet; primitivat korreshtëse vendosen sipas nevojës; synetë jo-Linux mbeten të kompilueshme.

## Kontroll i veçorive

| Emri i veçorisë     | Aktivizim bashkë | Aftësi të reja                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Veçori bosh default | Asnjë     | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, gjendja e gatishmërisë së soketeve dhe `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | Zbatimi i `TcpDriver`, transmetim/receptim vektorial, paketat e marra të mbajtura me blloqe të qirasuara sipas klasës së madhësisë adaptive                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | Zbatimi i `UdpDriver`, transmetim/receptim me 64 paketa nga një herë, transmetim/receptim ECN dhe dërgim me segmentim                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | Zbatimi i `UdsDriver`, sokete me shteg dhe me hapësirë emërtimi abstrakt                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, motor i përbashkët [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)                              |
| `ktls`     | `hio_linux_sys/ktls` | Kur `tcp` është e aktivizuar, `EpollSock` zbaton `AsKtlsFd`: `ktls_supported` raporton rezultatin e sondimit, `install_ktls` instalon kyçet e transmetimit/receptimit përmes `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, dëllgëza e sinjaleve është `LinuxSignal` i hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` dhe `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` dhe `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` dhe `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, ndjekje kopshe, pritje për dalje të procesit, pritje për deskriptorë të papërpunuar dhe ndjekje të tabelës së montimeve `EpollMountWatch`            |

Kur janë të aktivuara njëkohësisht `fs` dhe `tcp`, `EpollDriver` implementon shtesë `SendFileDriver`.

## Strukturë skedarësh

- `src/lib.rs`: organizimi i moduleve, kontrolli i veçorive dhe eksportet publike në rrënjën e crate-it.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, cikli i ngjarjeve `epoll`, gjendja e përbashkët e gatishmërisë `ReactorInner`, zbrazje ndihmëse dhe sllavë e vonuar `hio_slab::DeferQueue` (ndryshime interesimi të shkrimit, çlirim soketesh/dëgjuesesh).
- `src/wake.rs`: `EpollWake` i përbërë nga `eventfd` dhe `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementimi i `ReactorHost`, transferi i `NetDriver` / `NetStdDriver` te motori i përbashkët, si dhe kontrolli me keshim të gatishmërisë nga ana e leximit (`note_stream_read`).
- `src/tcp.rs`: transferi i `TcpDriver` dhe dërgim i shpërndarë me `MSG_NOSIGNAL` te `StreamVecHost`.
- `src/udp.rs`: transferi i `UdpDriver` dhe kthim paketë-paketë te `UdpBatchHost`.
- `src/uds.rs`: transferi i `UdsDriver`; rruga dhe hapësira e emrave abstrakte enkodohen nga motori i përbashkët.
- `src/fs.rs`: rrjeta e paqartë `EpollFile`, lidhja e `FsBlockHost` dhe transferi i `FsDriver`; operacionet e përgjithshme ofrohen nga `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, lexim-shkrim i shpërndarë-përgrumbulluar, kufiza intervale, lidhje dhe gjurmë kohe.
- `src/fs_bulk.rs`: skanimi masiv i direktorisë dhe pyetjet për informacionin e shtresave të hio_linux_sys përcillen te pishini i diskut.
- `src/signal.rs`: `SignalDriver`, lidhje me registrin e sinjaleve në nivel procesi të hio_linux_sys.
- `src/watch.rs`: `WatchDriver` dhe tabela e tokave me bazë `GenSlab`; dëgjim direktorie, mbarim procesi dhe pritje deskriptorësh origjinalë.
- `src/mount.rs`: dëgjimi i tabelës së montimeve `EpollMountWatch` dhe tabela e pritjes me bazë `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`, lidhje me implementimin e përcjelljes së procesit të hio_linux_sys.
- `src/shm.rs`: `ShmDriver` dhe `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, transport i intervaleve të skedarit përmes `libc::sendfile`.
- `src/net_ext.rs`: optimizimi i socket-esh dhe eksportimi i rrjetave native te `NetExtDriver`.
- `src/uds_pass.rs`: kalimi i shumë deskriptorëve, `MAX_PASS_FD` dhe ndihmëset e dërgimit-pranimit vijnë nga motori i përbashkët.
- `src/tty.rs`: modaliteti i papërpunuar i terminalit dhe lexim-shkrim i matës.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` dhe `epoll.rs` mbulojnë portën e gatishmërisë, tavolinën e vendave dhe sllavën e vonuar; testet e integruara ndodhen në rrënjën e `tests/`.
- Topologjia dhe orari ofrohen nga hio_linux_sys, ky crate nuk i eksporton përsëri.

## Përdorim e ndërfaqe

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Rrëthet e tjera mund të kopjojnë EpollWake dhe të thërrajnë wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Drejtues bazë dhe zgjutje ndërrrëthore

- `EpollPlatform` implementon `Platform`: `probe_topo` kthen `LinuxTopo` të hio_linux_sys, `new_driver` krijon `Rc<EpollDriver>` të lidhur me rrëthin aktual dhe `EpollWake` që mund të kopjohet ndërrrëthore. `EpollDriver::new` është private, konstruksi kalon gjithmonë nga ky hyrës.
- `EpollDriver` implementon `IoDriver`: `flush_submit` (modeli i gatishmërisë nuk ka radhë dërgimi, kthen numrin e sinjaleve të ndërruara në këtë rrotullim), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (kthen deskriptorin `epoll`) dhe `local_wake`.
- `EpollDriver::cfg()` kthen `DriverCfg` të konstruksit; `register_aux_drain` regjistron anën ndihmëse të zbrazjes me referencë të dobët; pas aktivizimit të `fs`, `fs_pool_started` dhe `fs_pool` raportojnë dhe nisin pishinin e diskut të këtij ciki.
- `EpollWake` implementon `RemoteWake`, `wake` mund të thirret nga çdo rrëth. Rrjeta gjenerohet nga `new_driver`, kopjet ndajnë të njëjtin `eventfd`; pas mbylljes së cikit, thirrja bëhet operim bosh.
- `hio_posix::aux::AuxDrain::drain` kthen numrin e të dhënave të punuara në këtë rrotullim. `submit_wait` zbraz një herë burimet e regjistruara para flakësime dhe pas kthimit; të dhënat e shtura nga rrëthi kryesor nuk presin orarin.

### Topologji e orari

- `LinuxTopo` i hio_linux_sys implementon `Topology`, lexon CPU-t logjike të lejuara dhe ofron `pin_current`, `pin_verify` për lidhje me bërthorë.
- `LinuxClock` i hio_linux_sys implementon `Clock`, `now_ns` lexon orarin monoton; `mono_now_ns` kthen vulën kohore në nanosekonda të të njëjtit orari.
- `platform::IS_NATIVE` tregon nëse ndërtimi aktual synon platformën Linux.

### Socket-e dhe butësa

Kërkohet aktivizimi i veçorisë `net`.

- `UnboundSock` mbështjell deskriptorin që ende nuk i përket asnjë ciki, implementon `AsRawFd` dhe `AsFd`, mund të shikojnë familjen e protokolit dhe tipin me `domain`, `sock_type`, dhe të transferohet me vlerë te bërthora target.
- `EpollSock` është socket i adoptuar nga cikli, ofron `raw_fd`, `domain`, `sock_type` dhe `AsRawFd`. Ky tip nuk kalon rrëthet; pas mbylljes `raw_fd` kthen `-1`.
- `EpollBufPool` dhe `EpollManagedBuf` janë respektivisht aliaset e tipeve `ManagedBufPool` dhe `ManagedBuf` në [hio_buf](https://docs.rs/hio_buf), ndajnë të njëjtën implementim me backend-et e tjera.
- `EpollDriver` implementon `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` dhe default `sock_drop`; implementon gjithashtu `NetStdDriver`, ofron `sock_from_std_tcp` dhe `sock_from_std_udp`.
- Deskriptoret e reë përcaktohen gjithmonë jo-blokuar dhe `FD_CLOEXEC`, dhe sipas `SockCfg` aplikohen opsionet e përdorimit të adresës, butësat e dërgimit-pranimit dhe `IPV6_V6ONLY`.

### TCP dhe dërgim skedarësh

Kërkohet aktivizimi i veçorisë `tcp`.

- `EpollDriver` implementon `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dhe `tcp_shutdown`.
- `tcp_connect_with` para se të dërgojë paketën e parë mbaron lidhjen standarde; lidhja asinkrone përdor gatishmërinë e shkruarit si signal dhe `SO_ERROR` e dallon suksesin nga refuzimi.
- `tcp_recv_managed` pranon vetëm gatishmërinë e leximit të dërguar nga bërthora, dhe merr blloqe nga pishini sipas klasës së madhësisë adaptive me 3 bite për socket (K1/K2/K4/K16/K64, fillestare K4): kur lexohet kapaciteti i plotë i bllokit, ngrihet një nivel; pas leximesh të shkurtra radhazi, bie një nivel; `EAGAIN` mban nivelin. Rruga e ngrohtë nuk thërret më `FIONREAD` dhe nuk ka nevojë për `MSG_PEEK` për ripërvendosje krenash të vjetra; `FIONREAD` mbetet vetëm si ndërfaqe publike e pyetjes së aftësisë te `NetExtDriver::sock_fionread`.
- Pranimi vektorial përdor `readv`, dërgimi vektorial përdor `sendmsg` me `MSG_NOSIGNAL`; deri në 16 `iovec` vendosen te stack, te mospërmbajtja transferohen te heap dhe kufizohen nga `UIO_MAXIOV`. `tcp_send_zc` te `epoll` nuk ka rrugë zero-copy, është i njëjtë me `tcp_send`.
- Kur janë të aktivuara njëkohësisht `fs` dhe `tcp`, `SendFileDriver::send_file_raw` transporton intervale skedarish me `sendfile`; ofshimi që tejkalon gamën e përfaqësueshme të `i64` kthen gabim, gjatësia preret sipas gamës së mbetur përfaqësueshme, kërkesa me gjatësi zero kthet direkt.
- Me `ktls` të aktivizuar, zbatimi i `AsKtlsFd` te `EpollSock` raporton rezultatin e keshuar të `probe_kernel_tls` me `ktls_supported`; `install_ktls` refuzon dëllgëza jo-tumbe përmes `install_ktls_stream` dhe pastaj instalon kyçet e transmetimit/receptimit; kur kjo vetimi nuk është e aktivizuar, `AsKtlsFd` është zbatim bosh dhe bitet e aftësisë janë false.

### Transmetim UDP

Kërkohet aktivizimi i veçorisë `udp`.

- `EpollDriver` zbaton `UdpDriver`: konfigurim sinkron `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; transmetim/receptim asinkron `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; shtigje jo-bllokoze të shpejta `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Maksimumi për part të vetme është 64 datagrame. Dërgimi-pranimi masiv përdor një `recvmmsg`, `sendmmsg` për të përfunduar partën e plotë; kur bërthora nuk e ka implementuar, kthehet te `recvmsg`, `sendmsg` paketë-paketë.
- `set_gro` cakton `UDP_GRO`; `gso_max_seg` me një caktim eksplorues zbulon mbështetjen e `UDP_SEGMENT`, kthen maksimumin e mbajtjes sipas familjes së adresës (IPv4 65507, IPv6 65487), në dështim eksplorimi ose riaktualizimi kthen 1; `udp_send_gso` bashkon deri në 64 segmente në një `sendmsg` me `UDP_SEGMENT`.
- Adresa target e socket-ave të lidhura verifikohet nga ana e kundër e keshuar te adoptions dhe `udp_connect`, dërgimi masiv nuk thërret `getpeername` për secilën part; kur adresa target nuk përputhet, refuzohet me `EISCONN`.

### Socket-e Unix domain

Kërkohet aktivizimi i veçorisë `uds`.

- `EpollDriver` implementon `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dhe `uds_shutdown`, mbështet rrugët e sistemit të skedarëve dhe emrat abstraktë me byte-in e parë NUL.
- `uds_bind` në `EADDRINUSE` fillimisht eksploron rrugën; vetë hyrjet e vjetra që janë ende skedarë socket dhe refuzojnë lidhjen fshihen dhe riprovojë, dëgjuesit aktivë dhe skedarët e zakonshëm lihen siç janë.

### Operacione skedarësh

Kërkohet aktivizimi i veçorisë `fs`.

- `EpollFile` ofron `raw_fd`, `AsRawFd` dhe `Debug`. Pas mbylljes `raw_fd` kthen `-1`.
- `EpollDriver` implementon `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, si dhe `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` mbështet `O_DIRECT` dhe sugjerime për mbyllje keshi; lexim-shkrim me pozicion përdor `pread` dhe `pwrite`, nuk lëviz kursorin e përbashkët të skedarit; `SyncMode::Data` dhe `Barrier` te `file_sync` kalojnë te `fdatasync`, `Full` te `fsync`.
- `EpollDriver` implementon `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` dhe `fs_set_time`.

### Sinjale

Kërkohet aktivizimi i veçorisë `signal`.

- `EpollDriver` implementon `SignalDriver`, `Cap::signal` është `POSIX_SUPPORTED`, dhe ofron `signal_open`, `signal_next` dhe `signal_close`; rrjeta e sinjaleve është `hio_linux_sys::signal::LinuxSignal`, ndan me backend-in `io_uring` të njëjtin regjistrim dhe procesues sinjalesh në nivel procesi.
- Gjendja e vërejtjes keshohet te drejtuesi, `signal_open` e vë true, `signal_close` dhe mbyllja e cikit e ripërditësojnë sipas gjendjes reale; rrotullimet pa dëgjues nuk e huazojnë gjendjen e sinjaleve.

### Ndërtim ndër-platformë

Në objektivet jo-Linux, trupi i crate-it është bosh; tipet e drejtuesit, rrjetit, skedarëve dhe sinjaleve nuk ekzistojnë. Prandaj hapësira e punës e sipërme mund të përfundojë kompilimin dhe kontrolin ndër-platformë në mjedise si macOS, Windows.
