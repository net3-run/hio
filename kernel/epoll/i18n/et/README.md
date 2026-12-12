# hio_epoll

hio töökeskkonna Linuxi valmisoleku backend. See toetab ühetuumalist sündmuseloog ühe `epoll` deskriptoriga ning pakub lõimede üle äratamist, topoloogia ja kellad, sokettide valmisoleku haldust, TCP, UDP, Unixi domeni sokette, failioperatsioone, signaalide jälgimist ja `sendfile` edastamist.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) saab kasutada seda crate'i otse või taanduda sellele automaatrežiimis, kui kernel ei toeta `io_uring` (nt alla 5.1) või konteineri õigused on piiratud. Mõlemad jagavad sama avalike tüüpide ja [hio_trait](https://docs.rs/hio_trait) draiverlepingut, mistõttu ei pea ülemmarginaalset protokolli tegelikku backendi tundma.

`epoll` ei suuda juhtida tavapärasi faile; kettakäsitlused suunatakse ühisele kettapagule, mis käivitatakse vajadusel, ja valmisolekusündmused naasevad äratamisel tagasi sündmuselooga.

## Põhiomadused

- Ühe deskriptoriga sündmuseloog: `epoll_create1` loob looga, `epoll_pwait2` koristab valmisoleku nanosekunditaustajaga (vana kernel tahandub üles ümardatud millisekundilise `epoll_wait`i poole), ühes voorus maksimaalselt 128 sündmust; vaba kohtade tagasiandmisel hoitakse 32 kohta varus.
- Ääretugevdatud: soketi omamisel registreeritakse üks kord lugemishuvi `EPOLLIN | EPOLLET | EPOLLRDHUP`; lugemiskülje ääretugevdatud sündmused teatavad ainult tegelike olekumuutuste kohta; `HIO_EPOLL_ET=0` võimaldab looga loomisel taanduda tasemetugevdatud režiimile. `EPOLLOUT` jääb tasemetugevdatuks ning seadistatakse ainult siis, kui kirjutaja on paigutatud, et vältida peaaegu alati tõstetud kirjutatavust, mis takistaks looga puhkamist. Iga soketi puhul salvestatakse tuuma registreeritud huvimustrit ja `EPOLL_CTL_MOD` saadetakse ainult siis, kui mustrit muutub; muutmise ebaõnnestumisel kustutatakse vahemälu valmisolekubitid ja viga suunatakse järgmisele ootusele, mitte kunagi valmisolekule.
- Lugemiskülje valmisolekuvahemälu kontroll: kui lugemine on lühem kui puhvri mahtuvus, tõestab see, et sokett on tühjendatud; `RD_READY` / `RD_ASSUMED` kustutatakse kohe ja järgmine vastuvõtmine seisab `epoll_pwait2`l. Kui lugemine täidab kogu akna, hoiatakse vahemälubit; ääretugevdatud kernel ei teavita enam sama lugemisoleku kohta kord, mistõttu vahemälubit võimaldab järgmisel vastuvõtmisel minna otse tuuma ilma püsivalt peatumata. Nullbaitide tulemus (teise pooluse poolt suletud) hoiab samuti vahemälubiti, edasised lugemised jätkavad 0 naasutamist. Mooduli dokumentatsioonis on kirjas invariant \"tühjendamine kuni `EAGAIN` või täisakna hoidmine\".
- Valmisolekuvahemälu ja generatsiooni kontroll: käepide mässab jagatud mootori [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock`i, hoiab otse `Rc<SockReady>`t; kuumteel lugemisel vaadatakse vahemälubitte, draiverit ei laenata ega tabelit otsita. `SockReadyTable` kontrollib iga koha `ReadyKey` generatsiooni; hilinenud tuuma sündmused ei taba vabastatud või uuesti kasutatud kohti.
- Pool suletud ja aegunud vigade eraldamine: `EPOLLRDHUP` kantakse ära kui `RD_EOF`, tähistades ainult seda, et teine pool sulges kirjutamiskülje; kirjutamisoootust ei ärgatata. `WouldBlock`-il kustutatakse vahemälubitid ja aegunud `RD_ERR`; endiselt eksisteeriv viga teavitatakse järgmisel `EPOLLERR`il.
- Signaalita edastamine: `send` teed kasutavad ühtlasi `MSG_NOSIGNAL`i; teise pooluse reset tagastatakse vigana, `SIGPIPE` ei tekita.
- Sokettide hõivatud ootlusringkond: kui `DriverCfg.net_busy_poll_us` on nullist erinev, seadistatakse omamistud sokettidele (sh `sock_from_std_tcp` / `sock_from_std_udp`) korraga `SO_BUSY_POLL` ning vastavalt kutsuva lõime praegusele tuulele `SO_INCOMING_CPU`, et võrgustak saaks selle soketi sissetulevate pakettide pehmestandardi hoida samal tuul. Kui kernel ei toeta või keeldub ühestki valikust, jääb vaikimisi standarditeel; omamine saab ikkagi edasi.
- Lõimede üle äratamine: `EpollWake` koosneb `eventfd`st ja jagatud `AwakeFlag`ust. Sihtlooga käimisel asetatakse ainult lipu; loendur kirjutatakse ainult siis, kui sihtloog hakkab undma. Loo suletud järgnev äratamine on tühi operatsioon.
- Puhkevoor null laenu: signaalijärelevalve olek vahemälust hoiab `EpollDriver`is; kui järelevalgijat pole, vahelehel signaalistatuse laenamine. Neli lõimekohalikku hilinenud vabastamise järge kontrollitakse esmalt tühjaks; tühja voorus ei tehta nõrgat viidet ega võeta järjest laenu.
- Generatsioonikoha tabeli taaskasutamine: kausta / protsessi / toore deskriptori järelevalve ja monteerimise järelevalve kohad haldab [hio_slab](https://docs.rs/hio_slab) `GenSlab`; asukohta määretakse indeksi ja generatsiooni alusel O(1)-ga, hilinenud tuuma sündmused ei taba vabastatud või uuesti kasutatud kohti.
- Jagatud alusplaat: [hio_posix](https://docs.rs/hio_posix) pakub faililõime basseinu ja soketi abinõusid, [hio_linux_sys](https://docs.rs/hio_linux_sys) pakub topoloogiat, kellad, signaalimootorit, kauste bulk skannimist, protsessi tuletamist, jagatud mällu, failijärelevalvet ja toore deskriptori ringkonda; mõlemad Linuxi backendid jagavad sama implementatsiooni.
- Tuuma nullkopeerimine: kui nii `fs` kui `tcp` on sisse lülitatud, realiseeritakse `SendFileDriver`i, mis edastab faili vahemiku voo soketi kaudu `libc::sendfile`iga, maksimaalselt 1 MiB käiguta; kui edastamispuhver on täis, peetakse kirjutataval valmisolekul jätkamiseks.
- Sünkroonne hävitamine: `EpollSock` `Drop` tühistab kutsuva lõimes turvaliselt huvi, tagastab koha, sulgeb deskriptori ja äratab paigutatud ülesandeid; `EpollFile` jagab deskriptorit `Rc<OwnedFd>` kaudu, igal käimasoleval operatsioonil on koopia, viimane omanik sulgeb. Ülemmarginaal käitab vaikimisi `sock_drop` / `file_drop` käikes otse; vabastamisel ei edastata ülesandeid.
- Ortogonaalsed omadusflagid: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — igaüks on eraldi flagiga juhitav ja toob vajadusel sisse vastavad primaarsed toimingud; mitte-Linux sihtmärkidel on edasigi kompileeritav.

## Omaduste lükkimine

| Omadus | Seotud sisselülitus | Uus võimekus |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Vaikimisi tühi omadus | Ei | `EpollPlatform`, `EpollDriver`, `EpollWake` |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, pistikeseadme valmisolekuseisund ja `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | `TcpDriver`-i realiseerimine, vektoritüüpi saatmine-vastuvõtt, isikohase suurusklassi järgi renditud blokkide hallatud vastuvõtt                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | `UdpDriver`-i realiseerimine, 64 paki partiis saatmine-vastuvõtt, ECN-i saatmine-vastuvõtt ja jagatud saatmine                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | `UdsDriver`-i realiseerimine, teede- ja abstraktse nimekonna pistikeseadmed                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, jagatud [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) mootor                              |
| `ktls`     | `hio_linux_sys/ktls` | Kui `tcp` on samuti sisse lülitatud, realiseerib `EpollSock` `AsKtlsFd`: `ktls_supported` teavitab katse tulemust, `install_ktls` paigaldab saatmis- ja vastuvõtmisavaimed `install_ktls_stream` kaudu |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, signaali hande on hio_linux_sys `LinuxSignal`                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` ja `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` ja `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` ja `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, kausta jälgimine, protsessi väljalangemise ootamine, toore kirjelduse ootamine ja paigaldustabeli jälgimine `EpollMountWatch`            |

Kui nii `fs` kui `tcp` on korraga sisse lülitatud, realiseerib `EpollDriver` lisaks `SendFileDriver`i.

## Failide paigutus

- `src/lib.rs`: moodulite organiseerimine, omaduste lükkimine ja crate juure avalikud ekspordid.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` sündmusring, jagatud valmisolekuseisund `ReactorInner`, abiväärtusteks tühjendus ja `hio_slab::DeferQueue` lükatud järjekord (kirjutushuvide muutus, pistikeseadme/kuulaja vabastamine).
- `src/wake.rs`: `EpollWake`, mis koosneb `eventfd`st ja `AwakeFlag`ust.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` implementatsioon, `NetDriver` / `NetStdDriver` jagatud mootorisse suunamine ning lugemiskülje valmisolekuvahemälu kontroll (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` suunamine ja `StreamVecHost` `MSG_NOSIGNAL` hajus saadetised.
- `src/udp.rs`: `UdpDriver` suunamine ja `UdpBatchHost` pakett-paketti taandumine.
- `src/uds.rs`: `UdsDriver` suunamine; teed ja abstraktsed nimeruumid kodeerib jagatud mootor.
- `src/fs.rs`: opaatne `EpollFile` käepide, `FsBlockHost` sidumine ja `FsDriver` suunamine; üldised operatsioonid pakub `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, hajutatud-kogutud lugemine-kirjutamine, vahemiku lukud, lingid ja ajaväärtused.
- `src/fs_bulk.rs`: hio_linux_sys kauste bulk skannimine ja salvestusandmete päringud suunatakse kettapagule.
- `src/signal.rs`: `SignalDriver`, sidub hio_linux_sys protsessitaseme signaaliregistri.
- `src/watch.rs`: `WatchDriver` ja `GenSlab`il põhinev token-koha tabel; kauste, protsessi lõppu ja toore deskriptori ootamine.
- `src/mount.rs`: monteerimise tabeli jälgija `EpollMountWatch` ja `GenSlab`il põhinev ootamiskoha tabel.
- `src/proc.rs`: `ProcSpawnDriver`, sidub hio_linux_sys protsessi tuletamise implementatsiooni.
- `src/shm.rs`: `ShmDriver` ja `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, faili vahemike edastamine `libc::sendfile` kaudu.
- `src/net_ext.rs`: `NetExtDriver` sokettide optimeerimine ja native käepide ekspordi.
- `src/uds_pass.rs`: mitme deskriptori edastamine; `MAX_PASS_FD` ja sissetuleku-kuvanduse abinõud tulevad jagatud mootorist.
- `src/tty.rs`: terminali toormood ja mõõtmete lugemine-kirjutamine.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` ja `epoll.rs` katavad valmisoleku juhtimist, slotitabelit ja lükatud järjekorda; integreerimiskatsed asuvad `tests/` juures.
- Topoloogia ja kellad pakub hio_linux_sys; seda crate'i ei ekspordi neid korduvat.

## Kasutamine ja liidesed

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Teine lõim võib kloonida EpollWake'i ja kutsuda wake'i.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Põhiline draiver ja lõimede üle äratamine

- `EpollPlatform` realiseerib `Platform`: `probe_topo` naaseb hio_linux_sys `LinuxTopo`, `new_driver` loob praegusele lõime sidutud `Rc<EpollDriver>` ja lõimede üle kloonitav `EpollWake`. `EpollDriver::new` on privaatne; konstrueerimine käib ühtlasi selle sissekände kaudu.
- `EpollDriver` realiseerib `IoDriver`: `flush_submit` (valmisolekumudelid ei omada esitamise järge, naaseb käesolevas voorus lukustatud signaaliedastuste arvu), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (naaseb `epoll` deskriptori) ja `local_wake`.
- `EpollDriver::cfg()` naaseb konstrueerimisel kasutatud `DriverCfg`; `register_aux_drain` registreerib nõrga viite abilise tühjendamise hooki; `fs` sisselülitamisel raporteerib `fs_pool_started` ja käivitab `fs_pool` käesoleva looga kettapagule.
- `EpollWake` realiseerib `RemoteWake`; `wake`i saab kutsuda mistahes lõimes. Käepide loob `new_driver`; koopia jagavad sama `eventfd`. Loo suletud järgnev kutsu on tühi operatsioon.
- `hio_posix::aux::AuxDrain::drain` naaseb käesolevas voorus töödeldud sissekannete arvu. `submit_wait` tühjendab registreeritud allikad undmisen eel ja naasmisel üks kord; pealõime sisestatud sissekanded ei pea ajastit ootama.

### Topoloogia ja kellad

- hio_linux_sys `LinuxTopo` realiseerib `Topology`i, loeb lubatud loogilisi CPU-sid ja pakub `pin_current`i, `pin_verify` tuumale sidumiseks.
- hio_linux_sys `LinuxClock` realiseerib `Clock`i; `now_ns` loeb monotoonseid kella; `mono_now_ns` naaseb sama kella nanosekundiaegseid silti.
- `platform::IS_NATIVE` näitab, kas käesolev kompileerimine on suunatud Linuxi platvormile.

### Soketid ja puhvrid

Vajalik `net` omaduse sisselülitamine.

- `UnboundSock` paabib veel ühelegi looga mitte kuuluva deskriptori, realiseerib `AsRawFd` ja `AsFd`, võimaldab `domain` ja `sock_type` abil vaadata protokolliperekonda ja tüüpi ning väärtusena sihttuule tuulele üle viia.
- `EpollSock` on juba looga omamist sokett, pakub `raw_fd`i, `domain`i, `sock_type` ja `AsRawFd`i. See tüüp ei saa lõimede üle liikuda; suletud `raw_fd` naaseb `-1`.
- `EpollBufPool` ja `EpollManagedBuf` on vastavalt [hio_buf](https://docs.rs/hio_buf) `ManagedBufPool` ja `ManagedBuf` tüübi aliasid; jagavad sama implementatsiooni teiste backendidega.
- `EpollDriver` realiseerib `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` ja vaikimisi `sock_drop`; lisaks realiseerib `NetStdDriver`, pakub `sock_from_std_tcp` ja `sock_from_std_udp`.
- Uued deskriptorid seatakse ühtlasi mittenõudvaks ja `FD_CLOEXEC`iks; rakendatakse `SockCfg` alusel aadressi taaskasutamist, sissetuleku-kuvanduse puhvreid ja `IPV6_V6ONLY` jms valikuid.

### TCP ja faili edastamine

Vajalik `tcp` omaduse sisselülitamine.

- `EpollDriver` realiseerib `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- `tcp_connect_with` lõpetab tavalise ühenduse loomise enne esimese paketi saamist; asünkroonne ühenduse loomine kasutab kirjutatava valmisoleku signaalina ja `SO_ERROR`iga eristab edukust tagasilükkamisel.
- `tcp_recv_managed` aktsepteerib ainult tuuma poolt edastatud lugemisvalmiduse ning rendib pooliblocki iga soketi 3-bitise kohanduva suurusklassi (K1/K2/K4/K16/K64, algne K4) järgi: kui blokki mahtuvus on täielikult loetud, tõuseb üks tase; pärast järjestikke lühikesi lugemisi langeb üks tase; `EAGAIN` hoiab taset. Kuumal teel ei kutsuta enam `FIONREAD`-i ega vajata enam `MSG_PEEK`-i vananenud servade uuesti kontrollimiseks; `FIONREAD` jääb alles ainult `NetExtDriver::sock_fionread` avaliku võimekuse päringu liidestina.
- Vektori vastuvõtmine kasutab `readv`i, vektori edastamine kasutab `MSG_NOSIGNAL`iga `sendmsg`i; kuni 16 `iovec`i hoitakse pila, suurema puhul liigutatakse heapile ja piiratud `UIO_MAXIOV`-ga. `tcp_send_zc` ei omada `epoll`il nullkopeerimise teed, on identne `tcp_send`iga.
- Kui nii `fs` kui `tcp` on korraga sisselülitatud, edastab `SendFileDriver::send_file_raw` faili vahemikke `sendfile` kaudu; nihke kohta, mis ületab `i64` esindatavat vahemikku, tekib viga, pikkus lõigatakse jälejäänud esindatava vahemikuga, nullpikkuse päring naaseb otse.
- Kui `ktls` on sisse lülitatud, realiseerib `EpollSock` `AsKtlsFd`-i, kus `ktls_supported` teavitab `probe_kernel_tls` vahememori tulemust ning `install_ktls` lükkab `install_ktls_stream` kaudu tagasi mittestoogukäsitlused ja paigaldab saatmis- ja vastuvõtmisavaimed; kui see omadus pole sisse lülitatud, on `AsKtlsFd` tühi realiseeritus ja võimebit on väär.

### UDP edastus

Vajalik `udp` omaduse sisselülitamine.

- `EpollDriver` realiseerib `UdpDriver`: sünkroonne konfiguratsioon `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asünkroonne saatmine-vastuvõtt `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; mitteblokeeruv kiirtee `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Ühe partii ülemine piir on 64 datagrammi. Partii sissetulek-kuvandus eelistab kogu partii ühes `recvmmsg` / `sendmmsg` käiguga lõpetamist; kui kernel ei toeta, tahandub pakett-paketti `recvmsg` / `sendmsg`.
- `set_gro` seadistab `UDP_GRO`i; `gso_max_seg` tuvastab `UDP_SEGMENT`i toeta ühe katsega seadistamisega, naaseb aadressipere järgi koormuse ülemist piiri (IPv4 65507, IPv6 65487); katke ebaõnnestumisel või tagasilükkamisel naaseb 1. `udp_send_gso` liidab kuni 64 segmendi üheks `UDP_SEGMENT`iga `sendmsg`-iks.
- Ühendatud soketi siht-aadressi kontrollib omamise ja `udp_connect` vahemälu teise pooluse; bulk edastamisel ei kutsuta iga partii `getpeername`i; siht-aadressi mittesobumisel keeldutakse ikkagi `EISCONN`-iga.

### Unixi domeni soketid

Vajalik `uds` omaduse sisselülitamine.

- `EpollDriver` realiseerib `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`; toetab failisüsteemi teed ja abstraktseid nimesid, mille esimene bait on NUL.
- `uds_bind` kohtab `EADDRINUSE`-i juures esmalt teede kontrolli; ainult endiselt soketi faili ja ühenduse tagasilükkavate vanade sissekannete kustutatakse ning proovitakse uuesti; aktiivsed järelevalvjad ja tavalised failid jäävad puutumata.

### Failioperatsioonid

Vajalik `fs` omaduse sisselülitamine.

- `EpollFile` pakub `raw_fd`i, `AsRawFd` ja `Debug`i. Suletud `raw_fd` naaseb `-1`.
- `EpollDriver` realiseerib `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, vaikimisi `file_drop`, ning `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` toetab `O_DIRECT`i ja vahemälu sulgemise viipa; asukoha lugemine-kirjutamine kasutab `pread`i ja `pwrite`-i, liigutamata jagatud faili kursorit; `file_sync` `SyncMode::Data` ja `Barrier` lähevad `fdatasync`-i, `Full` läheb `fsync`-i.
- `EpollDriver` realiseerib `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` ja `fs_set_time`.

### Signaalid

Vajalik `signal` omaduse sisselülitamine.

- `EpollDriver` realiseerib `SignalDriver`i; `Cap::signal` on `POSIX_SUPPORTED` ning pakub `signal_open`i, `signal_next`i ja `signal_close`i. Signaali käepide on `hio_linux_sys::signal::LinuxSignal`, jagab sama protsessitaseme signaalide registreerimist ja käsitlejat `io_uring` backendiga.
- Järelevalve olek vahemälust hoiab draiveris; `signal_open` paneb tõese, `signal_close` ja looga sulgemisel värskendatakse tegeliku oleku järgi; ilma järelevalvajata voor ei laena signaalistatust.

### Mitmeplatvormiline kompileerimine

Mitted Linuxi sihtmärkudel on crate peamine keha tühi; draiveri, võrgu, faili ja signaalitüüpe ei ole olemas. Ülemmarginaalset workspace suudab seetõttu lõpetada mitmeplatvormilise kompileerimise ja kontrolli macOS, Windows jms keskkondades.
