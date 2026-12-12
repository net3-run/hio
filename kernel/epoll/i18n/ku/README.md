# hio_epoll

Paş-xanîya amade-bûna Linux a karanîna hio. Ew xulana bûyeran a yek-nav bi nîşanderek tenê yek `epoll` hilgira û dirandina nav-hêlk, topoloji û demjimêr, rêveberiya amadebûna sokeretan, TCP, UDP, sokeretên qada Unix, operasyonên pelan, guhdariya sînyalan û şandina `sendfile` peyda dike.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) dikare vê crate rasterast bikar bîne, an jî di moda xweber de dema kernal `io_uring` piştgirî nake (mînak ji 5.1 kêmtir) an destûrên konteyner sînirkirî bin, bigere ser vê crate. Her du heman cureyên alîkar û [hio_trait](https://docs.rs/hio_trait) peymana driver parve dikin; protokola jorîn hewce nabe ku xweşnasî bi paş-xanîya rastîn re hebe.

`epoll` nikare pelên asayî bi dest bigire; bixwehiyên girêdayî dîskê li hêlka hevpar a havza dîskê ya li gorî hewcekirinê tên danîn, bûyerên temamkirinê bi dirandinê vegere xulana bûyeran.

## Taybetmendiyên sereke

- Xulana bûyeran bi nîşanderek tenê: `epoll_create1` xulavê çêdike, `epoll_pwait2` amadebûnê bi derbasbûna demê ya nanosecond berhev dike (kernalên kevn berdewî `epoll_wait` a bi millîsanî ya berê ve yekgirtî vedigere), her giraşê herî zû 128 bûyer, piştî veqetandina bêkar 32 cih tên paşdekirin.
- Tetîqkirina ser: dema sokeret tê qebûnkirin, `EPOLLIN | EPOLLET | EPOLLRDHUP` bixwepêjandina xwînê carekê tê qeydkirin; serê xwînê tenê guherînên rastîn ên rewşê derdixe; `HIO_EPOLL_ET=0` dema çêkirina xulavê berdewî tetîqkirina astê dike. `EPOLLOUT` li astê dimîne û tenê dema nûner li cihê wê ye tê lêkirin, ji ber ku rewşa nûsbar-bûyî ya hema hema herdem rast xula ji xewê derdixe. Her sokeret nûsera xweya di kernalê de qeydkirî tomar dike; tenê dema nûser diguhere `EPOLL_CTL_MOD` tê şandin; şikestina guherînê bîtên amadebûna cache ji hev vediqet û xeletiyê li çavê paşîn dide, qet wekî amade nayê hesibandin.
- Kontrolkirina cache a amadebûna aliyê xwînê: dema xwinek ji qada tamponê kêmtir be, nîşan dide ku sokeret tofandayî ye, rasterast `RD_READY` / `RD_ASSUMED` ji hev vediqet, carê paşîn ê werandînê li `epoll_pwait2` dikeve; dema xwîna temam pencere vegire, bîtên cache tên paşdekirin, kernalê ser-tetîqkirî nika ji bo heman rewşa xwendar-bûyî dîsa nake raporekê; bîtên cache carê paşîn ê werandînê rasterast ber bi kernalê ve dibin û ne li cihê nav-dawî diqetin. Encama sifir byte (nîv-agirtina alîka din) jî bîtên cache paşde dike, xwînên paşîn hîn jî rasterast 0 vedigirin. Belgeya modûlê vê invariantê ya "tofanî heta `EAGAIN` an pencereya temam paşde kirin" nîşan dide.
- Cache ya amadebûnê û kontrolkirina nifşî: dest [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` a motorê hevpar qur dike, rasterast `Rc<SockReady>` xwedî dike, rêya germ bîtên cache dixwîne, ne driverê xwedî dike ne jî tabloyê lêdigere; `SockReadyTable` ji bo her cihê `ReadyKey` nifşê kontrol dike, bûyerên dereng ên kernalê ne cihên berdanî an dubarekirî nakin.
- Nîv-agirtin û veqetandina xeletiyên qelsbûyî: `EPOLLRDHUP` wekî `RD_EOF` tê tomar kirin, tenê nîşan dide ku alîka din aliyê nûsînê girtiye, çavên nûsînê na dirandîne; dema `WouldBlock` tê rûxistin, bîtên cache û `RD_ERR` qelsbûyî ji hev vediqetin, xeletiyên hîn jî hene ji hêla `EPOLLERR` a paşîn ve tên raporkirin.
- Bê şandina sînyalê: rêya `send` hemû bi `MSG_NOSIGNAL` re ye, reset a alîka din wekî xeletî vedigere, `SIGPIPE` nayê çêkirin.
- Çavpeyveya meşûr a sokeretan: dema `DriverCfg.net_busy_poll_us` ne-sifir be, sokeretên qebûnkirî (di nav de `sock_from_std_tcp` / `sock_from_std_udp`) carekê `SO_BUSY_POLL` lê dikin, û li gorî navê niha yê hêlka bixwehîkar `SO_INCOMING_CPU` lê dikin, da ku stoka torê nîv-pervekirina pakêtên werandî yên vê sokeretê li heman navê bisekîne. Dema kernal ne piştgirî dike an red dike ser vebijêrkekê, tenê rêya nîv-pervekirina giştî dimîne, qebûnkirin hîn jî serkeftî ye.
- Dirandina nav-hêlk: `EpollWake` ji `eventfd` û `AwakeFlag` a hevpar pêk tê. Dema xulana armanc di karanînê de ye tenê nîşanê dide, tenê dema armanc nêzî xewê ye hejmartinê dinivîse; dirandina piştî girtina xulavê bê-kirî ye.
- Giraşa paşoke ya bê-xwedîbûnê: rewşa amadebûna sînyalan li ser `EpollDriver` cache tê; dema guhdarî tune ye giraşa temam xwedîbûna rewşa sînyalan derbas dike; çar rêzên berdana-dereng a xwecihî-hêlk pêşîn valîtî kontrol dikin, giraşa valî ne daxûlîstina referansa lawaz dike ne jî xwedîbûna rêzê digire.
- Dubarekirina tabloya nifşî ya cihan: cihên guhdariya pellan / pêvajoyan / nîşanderên xwecihî û guhdariya montkirinê ji hêla `GenSlab` a [hio_slab](https://docs.rs/hio_slab) ve tên parvekirin, li gorî nîşan û nifşê O(1) tên diyarkirin, bûyerên dereng ên kernalê ne cihên berdanî an dubarekirî nakin.
- Dubarekirina bingeha hevpar: [hio_posix](https://docs.rs/hio_posix) havza hêlkanên pelan û alîkarî sokeretan peyda dike, [hio_linux_sys](https://docs.rs/hio_linux_sys) topoloji, demjimêr, motorê sînyalan, scan a kûp ji pellan, çêkirina pêvajoyî, bîra hevpar, guhdariya pelan û polling a nîşanderên xwecihî peyda dike, her du paş-xaniyên Linux heman sepandinê parve dikin.
- Zero-copy di nav kernalê de: dema `fs` û `tcp` her du di heman demê de tên vekirin, `SendFileDriver` tê sepandin, bi rêya `libc::sendfile` qada pelê tê danîna sokereta herêkî, carekê herî zû 1 MiB, dema tampona şandinê tam be li amadebûna nûsbar-bûyî disekine û şandinê berdewam dike.
- Nûvekirina hemser: `Drop` ya `EpollSock` li hêlka bixwehîkar bê-ezîm bixwepêjandina tê derxistin, cihê vedan, nîşanderê girtin û karê li cihê dirandin; `EpollFile` bi `Rc<OwnedFd>` nîşanderê parve dike, operasyonên di rê de her yek klonek xwedî dike, xwedîdarê dawî digire. Qata jorîn bi `sock_drop` / `file_drop` a default destê rasterast avê dide, berdan karê ne belav dike.
- Slice'ên taybetmendiyên ortogonal: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — her yek bi awayekî serbixwe hatiye girtin, prensîbên têkildar bi awayê hewce tên dahûrîn; armancên ne-Linux hîn jî dikarin bên kompîlkirin.

## Kontrolkirina taybetmendiyan

| Navê taybetmendiê     | Bi ... ve diwerberin | Destûrên nû                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Taybetmendiya giştî ya valî | tune       | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, rewşa amadebûna soketan û `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | împlemantasyona `TcpDriver`, şandin û ragirtina vektorî, pakêtên werandî bi awayê babetî bi blokekê li gorî qewareya xwe-guncan |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | împlemantasyona `UdpDriver`, şandin û ragirtina 64 pakêtan bi komî, ECN û şandina perçeyî |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | împlemantasyona `UdsDriver`, soketan bi rêyê û bi navgîna abstrakt |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, mîna hevpar a [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) |
| `ktls`     | `hio_linux_sys/ktls` | Dema `tcp` jî hatî vekirin, `EpollSock` `AsKtlsFd` împlemantasyon dike: `ktls_supported` encamên lêgerînê rapore dike, `install_ktls` bi rêya `install_ktls_stream` kîlîdên şandin û ragirtinê saz dike |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, karta sînyalan `LinuxSignal` e ya hio_linux_sys |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` û `EpollShm` |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` û `proc_kill` |
| `tty`      | `hio_posix/tty` | `TtyDriver` û `EpollRawGuard` |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, çavdêrîkirina pûlan, çavdêrîkirina qutbûna pêvajoyî, çavdêrîkirina nîşanderên xav û çavdêrîkirina tabloya girêdanê `EpollMountWatch` |

Dema `fs` û `tcp` her du di heman demê de tên vekirin, `EpollDriver` bi awayekî zêde `SendFileDriver` di sepinde.

## Rêzkirina pelan

- `src/lib.rs`: rêzkirina modûlan, kontrolkirina taybetmendiyan û derxistina alîkar a bingeha crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, guhera bûyerên `epoll`, rewşa amadebûna hevpar `ReactorInner`, valakirina alîkar û rêzika demdirêj a `hio_slab::DeferQueue` (guherîna berdewaya nivîsandinê, berdana soket/çavdêrî).
- `src/wake.rs`: `EpollWake` ya ji `eventfd` û `AwakeFlag` pêkhatî.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, sepandina `ReactorHost`, veguhastina `NetDriver` / `NetStdDriver` ber bi motorê hevpar ve, û kontrolkirina cache a amadebûna aliyê xwînê (`note_stream_read`).
- `src/tcp.rs`: Veguhastina `TcpDriver` û şandina belavkirî ya `MSG_NOSIGNAL` a `StreamVecHost`.
- `src/udp.rs`: Veguhastina `UdpDriver` û berdana pakêt bi pakêt a `UdpBatchHost`.
- `src/uds.rs`: Veguhastina `UdsDriver`; rê û navbera abstrakt ji hêla motorê hevpar ve tên kodkirin.
- `src/fs.rs`: Destê nepê `EpollFile`, girêdana `FsBlockHost` û veguhastina `FsDriver`; operasyonên giştî ji hêla `hio_fsblock::op` ve tên peydakirin.
- `src/fs_ext.rs`: `FsExtDriver`, xwîn û nûsîna scatter-gather, kilîta qadê, girêdan û nîşana demê.
- `src/fs_bulk.rs`: Scan a kûp ji pellan û xweşnasîya agahiyên cildan a hio_linux_sys li havza dîskê tê danîn da ku were kirin.
- `src/signal.rs`: `SignalDriver`, girêdana qeydnameya sînyalê ya asta pêvajoyî a hio_linux_sys.
- `src/watch.rs`: `WatchDriver` û tabloya nifşî ya cihan a li ser `GenSlab`; çava pellan, derketina pêvajoyî û nîşanderên xwecihî.
- `src/mount.rs`: Guhdariya tabloya montkirinê `EpollMountWatch` û tabloya nifşî ya cihan a çavê li ser `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`, girêdana sepandina çêkirina pêvajoyî a hio_linux_sys.
- `src/shm.rs`: `ShmDriver` û `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, bi rêya `libc::sendfile` qada pelê tê veguhastin.
- `src/net_ext.rs`: Tûnkirina sokeretan û derxistina destên xwecihî yên `NetExtDriver`.
- `src/uds_pass.rs`: Veguhastina nîşanderên pir, `MAX_PASS_FD` û alîkarî şandin û werandinê ji motorê hevpar tên.
- `src/tty.rs`: Moda xwecihî ya terminalê û xwîn û nûsîna pîvanê.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` û `epoll.rs` li ser girtina amadebûnê, tabloya slotan û rêzika demdirêjê gihîştinê peyda dike; testên entegrasyonê li gira `tests/` ne.
- Topoloji û demjimêr ji hêla hio_linux_sys ve tên peydakirin, vê crate dîsa ne derdixe.

## Bikaranîn û rûber

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Hêlka din dikare EpollWake bike clone û paşê wake bixwepêje.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Driver bingehîn û dirandina nav-hêlk

- `EpollPlatform` `Platform` di sepinde: `probe_topo` `LinuxTopo` a hio_linux_sys vedigere, `new_driver` `Rc<EpollDriver>` a girêdayî hêlka niha û `EpollWake` a ku dikare di nav hêlkanan de were clone çêdike. `EpollDriver::new` xweş e, avakirin hemû ji vê deriyê diçe.
- `EpollDriver` `IoDriver` di sepinde: `flush_submit` (modela amadebûnê rêza şandinê tune ye, hejmara sînyalên di vê giraşê de qelibandî vedigere), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (nîşanderê `epoll` vedigere) û `local_wake`.
- `EpollDriver::cfg()` `DriverCfg` a dema avakirinê vedigere; `register_aux_drain` kûça tofandîna alîkar a referansa lawaz qeyd dike; piştî vekirina `fs`, `fs_pool_started` û `fs_pool` bi rêz agahdariya û destpêka havza dîskê ya vê xulavê rapor dikin.
- `EpollWake` `RemoteWake` di sepinde, `wake` dikare li ser hêlka her çend were xwepêjandin. Dest ji hêla `new_driver` ve tê çêkirin, clone heman `eventfd` parve dike; piştî girtina xulavê bixwehî wekî bê-kirî diguhere.
- `hio_posix::aux::AuxDrain::drain` hejmara termên di vê giraşê de tên kirin vedigere. `submit_wait` pêşîn û paşî vegertinê carekê çavkaniyên qeydkirî tofan dike, termên ku hêlka navê dide nav de hewce nabe ku binişê demjimêrê.

### Topoloji û demjimêr

- `LinuxTopo` a hio_linux_sys `Topology` di sepinde, CPUyên lojîkî yên destûrdar hêz dike û `pin_current`, `pin_verify` danîna nav peyda dike.
- `LinuxClock` a hio_linux_sys `Clock` di sepinde, `now_ns` demjimêra monoton dixwîne; `mono_now_ns` nîşana demê ya nanosecond a heman demjimêrê vedigere.
- `platform::IS_NATIVE` nîşan dide ka avakirina niha ji bo platforma Linux e yan na.

### Sokeret û tampon

Hewceye ku taybetmendiya `net` were vekirin.

- `UnboundSock` nîşanderên ku hîn ji bo xulekê nehatine girêdan qur dike, `AsRawFd` û `AsFd` di sepinde, bi `domain`, `sock_type` malbata protokolê û cure dikare were dîtin, û bi nirxê ber bi navê armanc ve tê veguhastin.
- `EpollSock` sokereta ku ji hêla xulavê ve hate qebûnkirin e, `raw_fd`, `domain`, `sock_type` û `AsRawFd` peyda dike. Vê cure hêlk di navberê de nayê bikaranîn; piştî girtinê `raw_fd` `-1` vedigere.
- `EpollBufPool` û `EpollManagedBuf` bi rêz navên cureyî yên `ManagedBufPool` û `ManagedBuf` di [hio_buf](https://docs.rs/hio_buf) de ne, bi paş-xaniyên din heman sepandinê parve dikin.
- `EpollDriver` `NetDriver` di sepinde: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` û `sock_drop` a giştî; hûn `NetStdDriver` jî di sepinde, `sock_from_std_tcp` û `sock_from_std_udp` peyda dike.
- Nîşanderên nû hemû wekî ne-asteng û `FD_CLOEXEC` tên danîn, û li gorî `SockCfg` vebijêrkên wekî dubarekirina navnîşanê, tampona şandin û werandinê û `IPV6_V6ONLY` tên sepandin.

### TCP û şandina pelan

Hewceye ku taybetmendiya `tcp` were vekirin.

- `EpollDriver` `TcpDriver` di sepinde: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` û `tcp_shutdown`.
- `tcp_connect_with` pêşîn girêdana asayî temam dike û paşê pakêta yekem dişîne; girêdana asînkrone bi amadebûna nûsbar-bûyî wekî nîşan bikar tîne, û bi `SO_ERROR` serkeftin û redkirin veqetîne.
- `tcp_recv_managed` tenê amadebûna xwînê ya ji kernalê hildiber digire, li gorî her sokeretê 3 bîtên pîvana xwe-veguherbar (K1/K2/K4/K16/K64, destpêk K4) blokek ji havzê kirî: dema xwîna temam qada blokê be yek qat berê diçe, piştî xwînên bi domdarî kurt yek qat paş de diçe, `EAGAIN` qatê di cihê xwe de bihêlê. Rêya germ nika `FIONREAD` naxwepêje, nika jî `MSG_PEEK` ji bo kontrolkirina serê qelsbûyî hewce nabe; `FIONREAD` tenê wekî deriyê xweşnasiyê ya alîkar a `NetExtDriver::sock_fionread` tên paşdekirin.
- Werandina vektora `readv` bikar tîne, şandina vektora `sendmsg` bi `MSG_NOSIGNAL` bikar tîne, 16 `iovec` an kêmtir li ser navxê ve tên danîn, zêdetir ji wê li heap tê veguhestin û bi `UIO_MAXIOV` ve tête sînirkirin. `tcp_send_zc` li `epoll` rêya zero-copy nîne, wekî `tcp_send` e.
- Dema `fs` û `tcp` her du tên vekirin, `SendFileDriver::send_file_raw` bi `sendfile` qada pelê veguhaste; dema jiyana zêdetir ji qada nîşanderbar a `i64` ve bibe xeletî tê nîşandan, dirêjî li gorî qada mayî ya nîşanderbar tê qutkirin, daxwaza sifir-dirêjî rasterast vedigere.
- Dema `ktls` hatî vekirin, împlemantasyona `AsKtlsFd` ya `EpollSock` bi `ktls_supported` encama depoya `probe_kernel_tls` rapore dike, `install_ktls` bi rêya `install_ktls_stream` karta ne-çemxî red dike paşê kîlîdên şandin û ragirtinê saz dike; dema ev taybetmendî nayê vekirin `AsKtlsFd` xalî ye, bita karûbare ne-rast e.

### Veguhastina UDP

Hewceye ku taybetmendiya `udp` were vekirin.

- `EpollDriver` `UdpDriver` împlemantasyon dike: sazkirina syncron `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; şandin û ragirtina asînkron `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; rêya bilez a ne-girêdayî `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Herî zû ya her kûpê 64 datagram e. Şandin û werandina kûpê pêşîn carekê `recvmmsg`, `sendmmsg` bikar tîne da ku kûpa temam biqedîne, dema kernal ne sepandiye berdana pakêt bi pakêt a `recvmsg`, `sendmsg` vedigere.
- `set_gro` `UDP_GRO` lê dixe; `gso_max_seg` bi danînekê bi-ajam piştgiriya `UDP_SEGMENT` lêkolîn dike, li gorî malbata navnîşanê herî zû ya barkêşê vedigere (IPv4 65507, IPv6 65487), dema ajam an nûvekirin bikeve şikestî 1 vedigere; `udp_send_gso` herî zû 64 parçeyan di `sendmsg`-ekê bi `UDP_SEGMENT` de yek dike.
- Navnîşana armanc a sokereta girêdayî ji aliyê alîka din a bi qebûnkirin û `udp_connect` tomarkirî ve tê kontrolkirin, şandina kûpî `getpeername` ji bo her kûpê naxwepêje; dema navnîşana armanc ne li hev were `EISCONN` red dike.

### Sokeretên qada Unix

Hewceye ku taybetmendiya `uds` were vekirin.

- `EpollDriver` `UdsDriver` di sepinde: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` û `uds_shutdown`, piştgiriya rêyên sîstema pelan û navên abstrakt ên byteyê yekem NUL heye.
- `uds_bind` dema rûbûna `EADDRINUSE` de pêşîn rêyê lêkolîn dike; tenê termên qelsbûyî yên hîn jî pelê sokeretê bin û girêdanê red bikin tên jêbirin û dîsa têne hewl dan, guhdarên çalak û pelên asayî wekî ne di cihê xwe de dimînin.

### Operasyonên pelan

Hewceye ku taybetmendiya `fs` were vekirin.

- `EpollFile` `raw_fd`, `AsRawFd` û `Debug` peyda dike. Piştî girtinê `raw_fd` `-1` vedigere.
- `EpollDriver` `FsDriver` di sepinde: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` a giştî, û `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` piştgiriya `O_DIRECT` û nîşana girtina cache dike; xwîn û nûsîna bi cihê `pread` û `pwrite` bikar tîne, nêzêkîna pelê hevpar naherike; `SyncMode::Data` û `Barrier` ya `file_sync` bi `fdatasync` diçe, `Full` bi `fsync` diçe.
- `EpollDriver` `FsExtDriver` di sepinde: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` û `fs_set_time`.

### Sînyal

Hewceye ku taybetmendiya `signal` were vekirin.

- `EpollDriver` `SignalDriver` di sepinde, `Cap::signal` wekî `POSIX_SUPPORTED` e, û `signal_open`, `signal_next` û `signal_close` peyda dike; destê sînyalê `hio_linux_sys::signal::LinuxSignal` e, bi paş-xanîya `io_uring` heman qeydkirin û derbarê sînyalan ya asta pêvajoyî parve dike.
- Rewşa amadebûnê li ser driver cache tê; `signal_open` rast dike, `signal_close` û girtina xulavê li gorî rewşa rastîn nûve dike; giraşên bê guhdarî rewşa sînyalan na xwedî digirin.

### Avakirina multi-platform

Li binê armancên ne-Linux laşê crate valî ye, cureyên driver, tor, pel û sînyal hene tune. Ji ber vê yekê work-spaceya jorîn dikare li hawîrdorên wekî macOS, Windows karanîna multi-platform û lêkolînê temam bike.
