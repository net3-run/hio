# hio_epoll

Linux-prunta fona subfako de la hio-runtumo. Ĝi portas unukernan eventcirklon per unu `epoll`-priskribilo kaj ofertas interfadan wekon, topologion kaj horloĝojn, prunta administrado de ŝlosiljetoj, TCP, UDP, Unix-domaajn ŝlosiljetojn, dosieroperaciojn, aŭskultadon de signaloj kaj `sendfile`-sendadon.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) povas rekte uzi ĉi tiun crate-on, aŭ, en aŭtomata reĝimo, rifaldi al ĉi tiu crate kiam la kerno ne subtenas `io_uring` (ekz. sub 5.1) aŭ kiam kontejneraj rajtoj estas limigitaj. Ambaŭ kompartumas la saman publikan tiparangeon kaj la [hio_trait](https://docs.rs/hio_trait) piloto-kontrakton; supraj protokoloj ne bezonas scii la realecan fonan subfakon.

`epoll` ne povas peli normalajn dosierojn; diskaj vokiĝoj estas transdatigitaj al la komuna diskpoola fadeno, komencata laŭ bezono; finitaj eventoj revenas al la eventcirklo per la weko.

## Kernaj trajtoj

- Undeskrivila eventcirklo: `epoll_create1` kreas la cirklon; `epoll_pwait2` rikoltas pruntojn per nanosekunda tempoĉeso (malnovaj kerneloj rifalas al `epoll_wait` kun al-ĝispreta milisekundo); maksimume 128 eventojn po rondo; post libera rekonado konserviĝas 32 slotoj.
- Randa ekigo: ĉe ŝlosiljeta adoptado unufoje registriĝas la `EPOLLIN | EPOLLET | EPOLLRDHUP` legintereso; la legflava rando raportas nur verecnajn statŝaltilojn; `HIO_EPOLL_ET=0` eblas rifaldi al horizontala ekigo ĉe cirklokreado. `EPOLLOUT` restas horizontale ekigata kaj ekipas nur kiam la skribanto haltas, evitante ke bejn-ĉiam vera skribebla stato la cirklon malkapacigas dormi. Po ŝlosiljeto registriĝas la kerno-registrata interesmodelo, kaj `EPOLL_CTL_MOD` sendiĝas nur ĉe modela ŝanĝo; fiasko de modifo purigas la kaŝitajn prunto-bitojn kaj transdonas la eraron al la sekva atendado, neniam traktante ĝin kiel prunto.
- Legflava prunta kaŝmem-krancxo: kiam unufoje legita dato estas pli malgranda ol la intermemoraj kapacito, tio prувas ke la ŝlosiljeto estas elfigita; tuj purigi `RD_READY` / `RD_ASSUMED`, la sekva ricevo haltos ĉe `epoll_pwait2`; kiam la lego plenas la tutan fenestron, la kaŝmem-biton konservas – la randa-ekigita kerno ne plu raportos la saman legeblan staton, kaj la kaŝmem-bito perlas la sekvan ricevon rekte en la kernon sen permanenta haltado. Nul-byta rezulto (la kontraŭflanko duonferma) ankaŭ konservas la kaŝmem-biton; postaj legoj daŭre reiras 0. La modula dokumento klarigas ĉi tiun invarion: "elfigi ĝis `EAGAIN` aŭ konservi plenan fenestron".
- Prunta kaŝmemo kaj generacia kontrolo: la manĝilo envolvas la [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` de la kompartumita motoro, rekte tenante `Rc<SockReady>`; la varmvojo legas la kaŝmem-biton, ne pruntas la piloton ne serĉas en la tablo; `SockReadyTable` kontrolas la `ReadyKey`-generacion por ĉiu slot, kaj malfrua kerna evento ne trafos liberigitan aŭ reuzitan sloton.
- Duonferma kaj ekspirintaj eraroj izolitaj: `EPOLLRDHUP` registriĝas kiel `RD_EOF`, signifante nur ke la kontraŭflanko fermis la skribflaŭkon, ne vekante skribatendantojn; ĉe `WouldBlock`, la kaŝmem-bito kaj la ekspirinta `RD_ERR` puriĝas; ankoraŭ ekzistantaj eraroj raportos pere de la sekva `EPOLLERR`.
- Sendado sen signalo: la `send`-vojo unue portas `MSG_NOSIGNAL`; ĉe kontraŭflanka reseto la eraro reiras kiel eraro, ne generante `SIGPIPE`.
- Ŝlosiljeta okupata rulumado: kiam `DriverCfg.net_busy_poll_us` ne estas nulo, la adoptitaj ŝlosiljetoj (inkluzive de `sock_from_std_tcp` / `sock_from_std_udp`) unufoje metas `SO_BUSY_POLL` kaj laŭ la kerno, kie la vokanta fadeno nun estas, metas `SO_INCOMING_CPU`, tiel ke la reto-stako lasu la malduran interrompon de la ricevado de tiu ŝlosiljeto sur la sama kerno. Kiam la kerno ne subtenas aŭ rifuzas ajnan opcion, nur la defaŭta interroma vojo restas; la adoptado daŭre sukcesas.
- Interfadena weko: `EpollWake` konsistas el `eventfd` kaj kompartumita `AwakeFlag`. Dum la cirklo de la celo estas en ekzekuto, nur la flago metas; la kontilo skribas nur kiam la celo baldaŭ dormos; post la fermito de la cirklo, weko estas nula operacio.
- Pura rondo kun nulaj pruntoj: la signalo-defenda stato kaŝmemiĝas sur `EpollDriver`; kiam nenio aŭskultas, la tuta rondo saltas la signalo-statan pruntadon. La kvar fadena-lokaj ŝarĝitaj liberigo-vojeroj unue kontrolas malplenecon; en malplena rondo ne estas malforta-referenca deklaso ne vojeraj pruntoj.
- Generacia slot-tabla reuzo: la slotoj por dosieraro-/proceso-/bruta priskribila aŭskultado kaj montita aŭskultado estas mantenataj de la `GenSlab` de [hio_slab](https://docs.rs/hio_slab), lokaligitaj laŭ indekso kaj generacio en O(1); malfruaj kernaj eventoj ne trafos liberigitajn aŭ reuzitajn slotojn.
- Reuzo de kompartumita bazo: [hio_posix](https://docs.rs/hio_posix) ofertas dosieran faden-poolon kaj ŝlosiljetan helpon; [hio_linux_sys](https://docs.rs/hio_linux_sys) ofertas topologion, horloĝojn, signalan motoron, grupan dosieraroskopon, procezan derivadon, kompartumitan memoron, dosieran aŭskultadon kaj brutan priskribilan rulumadon. Ambaŭ Linux-aj fonaj subfakoj kompartumas la saman implementon.
- Nul-kopio interne de la kerno: kiam `fs` kaj `tcp` ambaŭ estas malfermitaj, oni implementas `SendFileDriver`, per `libc::sendfile` enmetante dosierintervalaĵon en fluan ŝlosiljeton; maksimume 1 MiB po operacio; kiam la sendintermemoro estas plena, la sendado haltas ĉe skribebla prunto kaj daŭrigas.
- Sinkrona detruo: la `Drop` de `EpollSock` ĉe la vokanta fadeno sekure (nulankeble) forregistras interesojn, redonas la sloton, fermas la priskribilon kaj wekas haltitajn taskojn; `EpollFile` kompartumas la priskribilon per `Rc<OwnedFd>`; ĉiu daŭra operacio tenas klodon, kaj la lasta tenanto fermas. Supraj niveloj rekte forlasas la manĝilon per la defaŭltaj `sock_drop` / `file_drop`; liberigo ne sendas taskojn。
- Ortogonala trajto-fascio: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – ĉiu aparte ŝaltata, alportante korespondajn primumojn laŭ bezono; alivaj celoj ol Linux ankaŭ kompilableblas.

## Trajtopartoj

| Trajnomo  | Kondukata malfermo | Aldonataj kapabloj                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Defaŭlta malplena trajno | Neniu | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, soĉeta prepariĝ-stato kaj `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | `TcpDriver`-realigo, veka send-recevo, administra receptado per adapta-ampleksaj bloklejzoj                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | `UdpDriver`-realigo, 64-paka zaba send-recevo, ECN send-recevo kaj segmenta sendo                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | `UdsDriver`-realigo, soĉetoj per vojo kaj abstrakta nomspaco                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, komuna [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) motoro                              |
| `ktls`     | `hio_linux_sys/ktls` | Kiam `tcp` ankaŭ ŝaltita, `EpollSock` realas `AsKtlsFd`: `ktls_supported` raportas ekzamajn rezultojn, `install_ktls` per `install_ktls_stream` instalas send-recevo-ŝlosilojn |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, signal-mano estas `LinuxSignal` de hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` kaj `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` kaj `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` kaj `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, direktoria observo, proceza eliro-atendado, bruta deskriptora atendado kaj montotabla observo `EpollMountWatch`            |

Kiam `fs` kaj `tcp` ambaŭ estas malfermitaj, `EpollDriver` aldone implementas `SendFileDriver`.

## Dosieraj aranĝoj

- `src/lib.rs`: modula organizado, trajtopartaj krancxoj kaj publikaj elportoj ĉe la crate-rako.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` event-ciklo, komuna prepariĝ-stato `ReactorInner`, helpa malplenigo kaj `hio_slab::DeferQueue` malfrua vico (skribo-interesa ŝanĝo, soĉeta/askultanta elliberigo).
- `src/wake.rs`: `EpollWake` konsistanta el `eventfd` kaj `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost`-implemento, transigo de `NetDriver` / `NetStdDriver` al la kompartumita motoro, kaj legflava prunta kaŝmem-krancxo (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver`-transigo kaj `StreamVecHost` disigita sendado per `MSG_NOSIGNAL`.
- `src/udp.rs`: `UdpDriver`-transigo kaj `UdpBatchHost` paka-paka rifaldiĝo.
- `src/uds.rs`: `UdsDriver`-transigo; voja kaj abstraktaj nomspacoj estas kodigitaj de la kompartumita motoro.
- `src/fs.rs`: opaka `EpollFile` manĝilo, `FsBlockHost`-ligo kaj `FsDriver`-transigo; ĝenerala operacio estas provata de `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, disigita/kolekta lego kaj skribo, intervala ŝlosilo, ligiloj kaj horstampoj.
- `src/fs_bulk.rs`: transigas la grupan dosieraroskopon kaj volumnaj informojn de hio_linux_sys al la diskpoola ekzekuto.
- `src/signal.rs`: `SignalDriver`, liganta al la proceza-nivela signala registaro de hio_linux_sys.
- `src/watch.rs`: `WatchDriver` kaj `GenSlab`-baza markoslotaro; dosierara, proceza eliriĝa kaj brutpriskribila atendado.
- `src/mount.rs`: montitabla aŭskultanto `EpollMountWatch` kaj `GenSlab`-baza atendslotaro.
- `src/proc.rs`: `ProcSpawnDriver`, liganta al la proceza derivado de hio_linux_sys.
- `src/shm.rs`: `ShmDriver` kaj `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, transportante dosierintervalaĵojn per `libc::sendfile`.
- `src/net_ext.rs`: ŝlosiljeta agordo de `NetExtDriver` kaj elportado de naturaj manĝiloj.
- `src/uds_pass.rs`: plurpriskribila transigo; `MAX_PASS_FD` kaj send/ricevado-helpoj venas el la kompartumita motoro.
- `src/tty.rs`: terminala bruta reĝimo kaj grandeca lego/skribo.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` kaj `epoll.rs` kovras prepariĝ-ŝaltadon, fosan tabelon kaj malfruajn vicojn; integraj testoj situas en la radodirektorio de `tests/`.
- Topologio kaj horloĝoj estas provataj de hio_linux_sys; ĉi tiu crate ne re-eksporas ilin.

## Uzado kaj interfacoj

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Alia fadeno povas kloni EpollWake kaj voki wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Baza piloto kaj interfadena weko

- `EpollPlatform` implementas `Platform`: `probe_topo` reiras `LinuxTopo` de hio_linux_sys; `new_driver` kreas `Rc<EpollDriver>` ligitan al la nuna fadeno kaj `EpollWake`-kloneblan inter fadenoj. `EpollDriver::new` estas privata; konstruado iras unue tra tiu enira punkto.
- `EpollDriver` implementas `IoDriver`: `flush_submit` (la prunta modelo ne havas sendvoĵeron; reiras la nombron de tiurondaj ŝlosilitaj signalaj liveroj), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (reiras la `epoll` priskribilon) kaj `local_wake`.
- `EpollDriver::cfg()` reiras la `DriverCfg` de konstruado; `register_aux_drain` registras malfortreferencan suban elfigilon; post la malfermo de `fs`, `fs_pool_started` kaj `fs_pool` raportas kaj ekigas la diskpoolon de ĉi tiu cirklo respektive.
- `EpollWake` implementas `RemoteWake`; `wake` estas vokebla en ajna fadeno. La manĝilo estas generata de `new_driver`; klonoj kompartumas la saman `eventfd`; post la fermito de la cirklo, vokiĝo fariĝas nula operacio。
- `hio_posix::aux::AuxDrain::drain` reiras la nombron de tiurondaj pritraktitaj eroj. `submit_wait` elfigas la registritajn fontojn unufoje antaŭ dormo kaj unufoje post reveno; eroj ŝovita de kernaj fadenoj ne bezonas atendi horloĝilojn.

### Topologio kaj horloĝo

- `LinuxTopo` de hio_linux_sys implementas `Topology`, legas la permesitajn logikajn CPU-enojn kaj ofertas `pin_current` kaj `pin_verify` por kerna fiksado.
- `LinuxClock` de hio_linux_sys implementas `Clock`; `now_ns` legas la monotonan horloĝon; `mono_now_ns` reiras nanosekutan horstemon de la sama horloĝo.
- `platform::IS_NATIVE` indikas ĉu la nuna konstruo celas Linuxan platformon.

### Ŝlosiljetoj kaj intermemoroj

Bezonas malfermi la `net` trajton.

- `UnboundSock` envolvas priskribilon ankoraŭ ne apartenanta al ajna cirklo; implementas `AsRawFd` kaj `AsFd`; la protokolaro kaj tipo videblas per `domain` kaj `sock_type`; la valoro estas transeblable al la celta kerno.
- `EpollSock` estas ŝlosiljeto jam adoptita de cirklo; ofertas `raw_fd`, `domain`, `sock_type` kaj `AsRawFd`. Tiu tipo ne estas interfadene uzebla; post fermado `raw_fd` reiras `-1`.
- `EpollBufPool` kaj `EpollManagedBuf` estas respektive tipoaliĝoj por `ManagedBufPool` kaj `ManagedBuf` en [hio_buf](https://docs.rs/hio_buf); ili kompartumas la saman implementon kun aliaj fonaj subfakoj.
- `EpollDriver` implementas `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` kaj la defaŭlta `sock_drop`; ankaŭ implementas `NetStdDriver`, oferte `sock_from_std_tcp` kaj `sock_from_std_udp`.
- Nova priskribilo unue metas neblokecon kaj `FD_CLOEXEC`; laŭ `SockCfg` aplikas adresan reuzadon, send/ricev-memorejojn kaj `IPV6_V6ONLY`-ajn opciojn.

### TCP kaj dosiersendado

Bezonas malfermi la `tcp` trajton.

- `EpollDriver` implementas `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` kaj `tcp_shutdown`.
- `tcp_connect_with` unue finas la normalan ligan konektadon, tiam sendas la unuan pakaĵon; asinkrona konektado uzas skribeblan prunto kiel signalon kaj `SO_ERROR` por distingi sukceson de rifuzo.
- `tcp_recv_managed` akceptas nur kernajn legpruntajn liverojn; ĝi lulas poolblokojn laŭ 3-bitaj adaptaj grandecaj klasoj po ŝlosiljeto (K1/K2/K4/K16/K64, komence K4): kiam bloko estas legplena, grimpas unu nivelon; post daŭraj mallongaj legoj, malsupras unu nivelon; `EAGAIN` tenas la nivelon. La varmvojo plu ne vokas `FIONREAD` kaj ne bezonas `MSG_PEEK` por rekontroli malnovajn randojn; `FIONREAD` restas nur kiel publika kapablakontrolo por `NetExtDriver::sock_fionread`.
- Vektorricevo uzas `readv`; vektorsendo uzas `sendmsg` kun `MSG_NOSIGNAL`; ĝis 16 `iovec`-eroj restas sur la stako; pli ol tio transloĝiĝas al la heapo kaj limiĝas de `UIO_MAXIOV`. `tcp_send_zc` sur `epoll` ne havas nul-kopian vojon; ĝi funkcias kiel `tcp_send`.
- Kiam `fs` kaj `tcp` ambaŭ estas malfermitaj, `SendFileDriver::send_file_raw` portas dosierintervalaĵojn per `sendfile`; se la ofsingo superskumas la `i64`-repradeblan intervalon, eraro raportas; la longo trankutiĝas laŭ la restanta reprezentinda intervalo; nul-longa peto reiras rekte.
- Post ŝaltado de `ktls`, la `AsKtlsFd`-realigo de `EpollSock` per `ktls_supported` raportas kaŝitajn rezultojn de `probe_kernel_tls`, kaj `install_ktls` per `install_ktls_stream` rifuzas nefluajn manojn antaŭ ol instali send-recevo-ŝlosilojn; kiam la trajto ne estas ŝaltita, `AsKtlsFd` estas malplena realigo, kaj la kapablo-bitoj estas falsaj.

### UDP-transporto

Bezonas malfermi la `udp` trajton.

- `EpollDriver` realas `UdpDriver`: sinkrona konfiguro `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asinkrona send-recevo `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; neblosa rapida vojo `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Maksimume 64 datenoj po grupo. Grupsendado kaj -ricevo preferas unufojan `recvmmsg`/`sendmmsg` por la tuta grupo; kiam la kerno ne implementis tiujn, rifaldiĝas paka-paka `recvmsg`/`sendmsg`.
- `set_gro` metas `UDP_GRO`; `gso_max_seg` provas unufoje meti por detekti `UDP_SEGMENT`-subtenon kaj reiras la ŝargaĵan maksimumon laŭ adresara familio (IPv4: 65507, IPv6: 65487); ĉe detekta fiasko aŭ restaŭra fiasko, reiras 1; `udp_send_gso` kunfandas maksimume 64 segmentojn en unu `sendmsg` kun `UDP_SEGMENT`.
- Ĉe ligita ŝlosiljeto, la celo-adreso kontrolas laŭ la kontraŭflankoj kaŝmemitaj dum adoptado kaj `udp_connect`; grupsendado ne vokas `getpeername` po grupo; ĉe nekonformeco de la celo-adreso, rifuzo faras kiel `EISCONN`.

### Unix-domaaj ŝlosiljetoj

Bezonas malfermi la `uds` trajton.

- `EpollDriver` implementas `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` kaj `uds_shutdown`; subtenas dosiersistemajn vojojn kaj abstraktajn nomojn kies unua bajto estas NUL.
- `uds_bind`, renonte `EADDRINUSE`, unue esploras la vojon; nur malnovaj eroj, kiuj estas ankoraŭ ŝlosiljetodosieroj kaj rifuzas konektadon, forigantas kaj reprovataj; aktivaj aŭskultantoj kaj ordinaraj dosieroj restas netaŭpitaj.

### Dosieroperacioj

Bezonas malfermi la `fs` trajton.

- `EpollFile` ofertas `raw_fd`, `AsRawFd` kaj `Debug`. Post fermado `raw_fd` reiras `-1`.
- `EpollDriver` implementas `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, la defaŭlta `file_drop`, kaj `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` subtenas `O_DIRECT` kaj indikojn por forigo de kaŝmemo; pozicia lego kaj skribo uzas `pread` kaj `pwrite`, ne movante la komunan dosierkursoron; `SyncMode::Data` kaj `Barrier` de `file_sync` iras tra `fdatasync`; `Full` iras tra `fsync`.
- `EpollDriver` implementas `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` kaj `fs_set_time`.

### Signaloj

Bezonas malfermi la `signal` trajton.

- `EpollDriver` implementas `SignalDriver`; `Cap::signal` estas `POSIX_SUPPORTED`; ofertas `signal_open`, `signal_next` kaj `signal_close`. La signalo-manĝilo estas `hio_linux_sys::signal::LinuxSignal`, kompartumante kun la `io_uring` fona subfako la saman procezan-nivelan signalan registradon kaj traktiston.
- La defenda stato kaŝmemiĝas sur la piloto: `signal_open` metas veran, `signal_close` kaj la fermito de la cirklo rifreŝas laŭ la realeca stato; rondoj sen aŭskultado ne pruntas la signalan staton.

### Intersistema konstruo

Sub ne-Linuxaj celo, la crate-korpo estas malplena; pilotaj, retaj, dosieraj kaj signalaj tipoj ne ekzistas. Supraj laborfaroj povas do pleni intersistemajn kompilon kaj kontrolojn en macOS, Windows kaj aliaj medioj.
