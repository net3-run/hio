# hio_epoll

hio exekutatzailearen Linux prestutasun-backenda. `epoll` deskriptore bakarrak mononu gertaera-zikloa eramaten du, eta hilo arteko esnartzea, topologia eta erloia, socket prestutasun-kudeaketa, TCP, UDP, Unix domeinuako socketak, fitxategi-eragiketak, seinale-misalaketa eta `sendfile` bidalketak ematen ditu.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) zuzenean erabil daiteke crate hau, eta modu automatikoan nukleoak `io_uring` ez duenean (adib. 5.1 baino zaharragoa) edo ontzi-muga mugatuta dagoenean crate honetara itzul daiteke. Biak publiko mota berdinak partekatzen dituzte [hio_trait](https://docs.rs/hio_trait) gidari-hitarmenean, gainerako protokolek backend errea ez badakite.

`epoll` ezin du fitxategi arruntak gidatu; diskoarekin lotutako deiak partekatutako disko-hilo-piletara bidaltzen dira behar bezala abiarazita, eta osatze-gertaerak esnartzearen bidez itzultzen dira gertaera-ziklori.

## Ezaugarri nuklearrak

- Deskriptore bakarreko gertaera-zikloa: `epoll_create1` zikloa sortzen du, `epoll_pwait2` nanosegundo-ordainpekin jasotzen ditu prestutasunak (nukleo zaharretan milisegundo gorako `epoll_wait`-ra itzul), ziklo bakoitzeko gehienez 128 gertaera, atsedenean 32 leku gordetzen dira.
- Ertza-gaitasuna: socket onartzean behin bakarrik `EPOLLIN | EPOLLET | EPOLLRDHUP` irakurketa-interesa erregistratu; irakurketa-ertzak egoera-aldaketa errealek bakarrik jakinarazten dituzte. `HIO_EPOLL_ET=0` zikloa sortzean maila-ertza erabilera itzul daiteke. `EPOLLOUT` maila-ertza mantentzen da eta idazlea gelditu denean soilik ekipatzen da, ia beti idazteko prest dagoen egoerak gertaera-zikloa loean mantentzea saihesteko. Socket bakoitzan nukleoak erregistratutako interesa-eredua gordetzen da, eta `EPOLL_CTL_MOD` modu-aldaketan soilik bidaltzen da; aldaketa huts egitean cachean dauden prestutasun-bitak ezabatzen dira eta errorea hurrengo zainbideari utzitzen zaio, inoiz prestutasun gisa ez da tratatzen.
- Irakurketa-aldeko prestutasun-cachearen ateak: irakurketak bolumen-tamaina baino laburragoa bada socket-a hutsa dela frogatzen du, berehala `RD_READY` / `RD_ASSUMED` ezabatzen dira, hurrengo jasokira `epoll_pwait2`-n gelditzen da; bolumen guztia betetzean cache-bitea mantentzen da, ertz-gaitasuneko nukleok ez du irakurketa-prestutasun bera berriro jakinarazten, cache-bitek hurrengo jasokira nukleora zuzenean sartzea ahalbidetzen dute geldorik geratu gabe. Byte zerorako emaitza (aurreko aldearen erdia itxita) ere cache-bitea mantentzen du, hurrengo irakurketek 0 zuzenean itzultzen jarraitzen dute. Modulua-dokumentazioan "hutsatu `EAGAIN`-ra edo bolumen guztia betetzeko" inbariante hau zehaztu da.
- Prestutasun-cachea eta belaunaldi-begiaraztea: euskarriak euskarri partekatuen [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` izendatzen du, `Rc<SockReady>` zuzenean du, bide beroan cache-biteak irakurtzen ditu gidaria mailegatzean edo taula-bilaketan ez; `SockReadyTable` slot bakoitzeko `ReadyKey` belaunaldia begiarazten du, nukleoko gertaera berretxiek ez dute askatu edo berriz erabili diren slotak jo.
- Erdia itxi eta zeharritako errore isolamendua: `EPOLLRDHUP` `RD_EOF` gisa izendatzen da, aurreko aldearen idazketa-aldea itxi zela soilik adierazten du, ez du idazteko-zainak pizten; `WouldBlock` aurkitzean cache-biteak eta zeharritako `RD_ERR` ezabatzen dira, oraindik dauden erroreak hurrengo `EPOLLERR`-k jakinarazten ditu.
- Seinaleik gabeko bidalketak: `send` bidea `MSG_NOSIGNAL` berez eramaten du, aurreko aldeak berriro pizteak erroreak itzultzen du, `SIGPIPE` ez du sortzen.
- Socket bizirik begiratu: `DriverCfg.net_busy_poll_us` ez-bakarra bada, onartutako socketak (barne `sock_from_std_tcp` / `sock_from_std_udp`) behin bakarrik `SO_BUSY_POLL` ezartzen du, eta deilekuko hiloaren unean dagoen nukleora `SO_INCOMING_CPU` ezartzen du, sare-sakabanak socket horren jaso-soft-erreflexua nuklo berean uzteko. Nukleak aukera horietako bat ez duenean edo ukatzean default-erreflexu bidea mantentzen da, onartzeak arrakasta izaten jarraitzen du.
- Hilo arteko esnartzea: `EpollWake` `eventfd` eta partekatutako `AwakeFlag` osatzen du. Helburu-zikloa martxan dagoenean flaga soilik ezartzen da, helburua lo egitera geratzen denean kontatzailea idazten da; zikloa itxita dagoenean esnartzea ez-egindarria da.
- Garbiki ziklo mailegatze-gabea: seinale-defentsa egoera `EpollDriver`-en cachean gordetzen da, misalatzerik gabe ziklo osoan seinale-egoera mailegatzeak saltatzen dira; hileko lokal lau berriro-askatze taula lehengoan hutsik egiten dira, hutsik zikloak ez du weak-ref murrizketarik ez taula mailegatzerik egiten.
- Belaunaldi-slot taula berrerasoko: zuzenean / prozesu / deskriptore-zurruneako misalaketa eta muntazio-misalaketa slotak [hio_slab](https://docs.rs/hio_slab) `GenSlab`-ek kudeatzen ditu, indize eta belaunaldi O(1) kokapenarekin, gertaera berretxiek ez dute askatu edo berriz erabili diren slotak jo.
- Oin partekatua berrerasoko: [hio_posix](https://docs.rs/hio_posix) fitxategi-hilo-piloiak eta socket laguntzak ematen ditu, [hio_linux_sys](https://docs.rs/hio_linux_sys) topologia, erloia, seinale-motorra, zuzeneko eskaneatze, prozesu-jaio, partekatutako memoria, fitxategi-misalaketa eta deskriptore-zurruneako begirada ematen ditu, bi Linux backendek bere exekutze bera partekatzen dute.
- Nuklo barruko kopia-gabe: `fs` eta `tcp` aldi berean piztuta `SendFileDriver` exekutatzen da, `libc::sendfile` bidez fitxategi-tartea izoztutako socketari bidaltzen du, gehienez 1 MiB bidalketa bakarrean, bidalketa-izotza betean idazteko prestutasunean gelditzen da jarraian bidaltzeko.
- Deskonpilo sinkronikoa: `EpollSock`-en `Drop` deilekuko hilean desegin-egoera seguru de-erregistroa, slot-erregela, deskriptorea ixtea eta geldituta dauden zainak esnartzea; `EpollFile` `Rc<OwnedFd>` deskriptorea partekatzen du, prozesutan dauden eragiketako bakoitzak bere klonia du, azken jabeak ixten du. Goikoak default `sock_drop` / `file_drop` bidez euskarriak zuzenean baztertzen ditu, askatzeak ez du zain banatzen.
- Ezaugarri ortogonalen zatiketak: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` bakoitza bereziki kudeatuta, behar den arabera primitive dagokinak sartu; Linux ez den helburuak oraindik konpilatu daitezke.

## Ezaugarri gateak

| Ezaugarri-izena     | Lotutako pizketa | Gaitasun berriak                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Ezaugarri hutsak default | Ez       | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, socket geroztasun-egoera eta `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | `TcpDriver` inplementazioa, bektore bidezko bidalketa eta jasoko, tamaina doitzeko klasearen bidez alokatutako blokeetara kudeatutako jaso-paketeak |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | `UdpDriver` inplementazioa, 64 pakete-tarteetako bidalketa eta jasoko, ECN bidalketa eta jasoko eta segmentu-bidalketa |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | `UdsDriver` inplementazioa, bide-eta abstrakzio-izengela socket |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) motor partekatua |
| `ktls`     | `hio_linux_sys/ktls` | `tcp` aktibatzearekin batera `EpollSock`-ek `AsKtlsFd` inplementatzen du: `ktls_supported` probaketa-emaitza berri ematen du, `install_ktls` `install_ktls_stream` bidez bidalketa eta jasoko gak instalatzen ditu |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, seinale-errailua hio_linux_sys-en `LinuxSignal` da |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` eta `EpollShm` |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` eta `proc_kill` |
| `tty`      | `hio_posix/tty` | `TtyDriver` eta `EpollRawGuard` |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, direktorio-ikuskapena, prozesu-irteera itxaron, deskripzio gordin itxaron eta muntatutako taula-ikuskapena `EpollMountWatch` |

`fs` eta `tcp` aldi berean piztuta, `EpollDriver`-k `SendFileDriver` ere exekutatzen du.

## Fitxategi antolamendua

- `src/lib.rs`: moduluen antolaketa, ezaugarri-gateak eta crate root publiko esportazioak.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` gertaera-zikloa, geroztasun-egoera partekatua `ReactorInner`, laguntzaile huts egitea eta `hio_slab::DeferQueue` atzeratutako ilara (idatzi-interes aldaketa, socket/entzunari askatzea).
- `src/wake.rs`: `eventfd` eta `AwakeFlag` osatzen duten `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` exekuzioa, `NetDriver` / `NetStdDriver` motor partekatura aurrerakoa, eta irakurketa-aldeko prestutasun-cachearen ateak (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` aurrerakoa eta `StreamVecHost`-en `MSG_NOSIGNAL` sakabanak bidalketak.
- `src/udp.rs`: `UdpDriver` aurrerakoa eta `UdpBatchHost`-en pakete-bakarrik itzulera.
- `src/uds.rs`: `UdsDriver` aurrerakoa; bide eta abstraktu-namespaceak motor partekatuak kodeatzen ditu.
- `src/fs.rs`: ez-gara `EpollFile` euskarria, `FsBlockHost` lotura eta `FsDriver` aurrerakoa; eragiketa orokorrak `hio_fsblock::op` ematen ditu.
- `src/fs_ext.rs`: `FsExtDriver`, sakabanak irakurketa/idazketa, tarteko blokeoak, esteka eta data-markak.
- `src/fs_bulk.rs`: hio_linux_sys zuzeneko eskaneatzea eta bolumen-info kudeaketa disko-piloiarekin exekutatzen du.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys prozesu-mailako seinale-erregistroa konektatzen du.
- `src/watch.rs`: `WatchDriver` eta `GenSlab`-etan oinarritutako token-slot taula; zuzenean, prozesu-aiteratze eta deskriptore-zurruneako zain.
- `src/mount.rs`: muntazio-taularen misalaketa `EpollMountWatch` eta `GenSlab`-etan oinarritutako zain-slot taula.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys prozesu-jaio exekuzioarekin lotuta.
- `src/shm.rs`: `ShmDriver` eta `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, `libc::sendfile` bidez fitxategi-tarteak eramaten ditu.
- `src/net_ext.rs`: `NetExtDriver`-en socket optimizazioa eta euskarri natibo esportazioa.
- `src/uds_pass.rs`: deskriptore asko pasatzea, `MAX_PASS_FD` eta bidalketa/laguntza motor partekatuak datoz.
- `src/tty.rs`: terminal modu zurrunak eta tamaina irakurketa/idazketa.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` eta `epoll.rs` geroztasun kontrola, slot-taula eta atzeratutako ilarak estaltzen dituzte; integratze probak `tests/` erroan daude.
- Topologia eta erloia hio_linux_sys-emaitzenak dira, crate honek ez du berriro esportatzen.

## Erabilera eta interfazea

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Beste hilek EpollWake klonatu eta wake deitu dezakete.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Oin gidaria eta hilo arteko esnartzea

- `EpollPlatform` `Platform` exekutatzen du: `probe_topo` hio_linux_sys `LinuxTopo` itzultzen du, `new_driver` hileko lotutako `Rc<EpollDriver>` eta hilo artean klonatuko den `EpollWake` sortzen du. `EpollDriver::new` pribatua da, eraikuntza sarrera bera dabil.
- `EpollDriver` `IoDriver` exekutatzen du: `flush_submit` (prestutasun modeloak ez du bidalketa ilara, ziklo honetan blokeatutako seinale-kopurua itzultzen du), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` deskriptorea itzultzen du) eta `local_wake`.
- `EpollDriver::cfg()` eraikuntzako `DriverCfg` itzultzen du; `register_aux_drain` mailekatutako huts-erregela hooka erregistratzen du; `fs` piztuta, `fs_pool_started` eta `fs_pool` ziklo honen disko-piloa txertatzen eta abiarazten dute.
- `EpollWake` `RemoteWake` exekutatzen du, `wake` edozein hiletan deitu daiteke. Euskarriak `new_driver` sortzen ditu, klonak `eventfd` berea partekatzen du; zikloa itxita deialdia ez-eginda bihurtzen da.
- `hio_posix::aux::AuxDrain::drain` ziklo honetan prozesatutako sarrera-kopurua itzultzen du. `submit_wait` lo-begian eta itzulera ondoren erregistro-iturriak huts egiten du, hileko nukleak sartutako sarrerak ez zaiten denbora-markak.

### Topologia eta erloia

- hio_linux_sys `LinuxTopo` `Topology` exekutatzen du, logika CPU erabilgarriak irakurtzen ditu eta `pin_current`, `pin_verify` nuklo-erloak ematen ditu.
- hio_linux_sys `LinuxClock` `Clock` exekutatzen du, `now_ns` monotono-erloia irakurten du; `mono_now_ns` erloia bereko nanosegundo-marka itzultzen du.
- `platform::IS_NATIVE` build orain Linux helbururakoan dagoela adierazten du.

### Socketak eta bufferak

`net` ezaugarria piztu behar da.

- `UnboundSock` ziklori lotutako deskriptorea biltzen du, `AsRawFd` eta `AsFd` exekutatzen ditu, `domain`, `sock_type` protokolo-familia eta mota ikusteko erabil daitezke, eta balio bidez helburu-nukleara eraman daiteke.
- `EpollSock` zikloak onartutako socket bat da, `raw_fd`, `domain`, `sock_type` eta `AsRawFd` ematen ditu. Mota hau ezin da hila artean pasa; ixtean `raw_fd` `-1` itzultzen du.
- `EpollBufPool` eta `EpollManagedBuf` [hio_buf](https://docs.rs/hio_buf)-ko `ManagedBufPool` eta `ManagedBuf` mota-izenak dira, beste backendekin bere exekutzea partekatzen dute.
- `EpollDriver` `NetDriver` exekutatzen du: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` eta default `sock_drop`; `NetStdDriver` ere, `sock_from_std_tcp` eta `sock_from_std_udp` ematen ditu.
- Deskriptore berriak blokeatu gabe eta `FD_CLOEXEC` ezarrita, eta `SockCfg` bidez helbide-birrasoko, bidalketa/laguntza-izozta eta `IPV6_V6ONLY` aukerak aplikatzen dira.

### TCP eta fitxategi-bidalketa

`tcp` ezaugarria piztu behar da.

- `EpollDriver` `TcpDriver` exekutatzen du: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` eta `tcp_shutdown`.
- `tcp_connect_with` lehenik ohikoa konektatzea amaitzen du eta ondoren lehen paketea bidaltzen du; asinkro konektatzeak idazteko prestutasun seinala ematen du, eta `SO_ERROR` arrakasta eta ukazio bereizteko.
- `tcp_recv_managed` nukleak emandako irakurketa-prestutasunak soilik onartzen ditu, socket bakoitzeko 3 bit auto-tamaina klasea (K1/K2/K4/K16/K64, lehenengoa K4) izotza blokeak lortzeko: bloke-tamaina betean igo, jarraian labur irakurketan jeitsi, `EAGAIN` maila mantentzen du. Bide berroan `FIONREAD` ez da deitzen, ez `MSG_PEEK` ertz zaharrak berresteko; `FIONREAD` `NetExtDriver::sock_fionread` gaitasun-eskura publikoa mantentzen da.
- Bektore irakurketa `readv` erabiltzen du, bektore bidalketa `MSG_NOSIGNAL`-dun `sendmsg`, 16 `iovec` baino gutxiago stackean, gehiago heapera eta `UIO_MAXIOV` mugatuta. `tcp_send_zc` `epoll`-en ez du kopia-gabe biderik, `tcp_send`-ekin bera da.
- `fs` eta `tcp` aldi berean piztuta, `SendFileDriver::send_file_raw` `sendfile` bidez fitxategi-tarteak eramaten ditu; desplazaketa `i64` adierazterik gabeak erroreak ematen ditu, luzera geratzen adierazterik muga-trukatzen da, zero-luzeko eskerrak zuzenean itzultzen dira.
- `ktls` gaituta, `EpollSock`-en `AsKtlsFd` inplementazioak `ktls_supported` bidez `probe_kernel_tls`-en cache-eko emaitza eman egiten du, `install_ktls` `install_ktls_stream` bidez ez-fluxu errailuak baztertuta bidalketa eta jasoko gak instalatzen ditu; ezaugarria ez gaitzean `AsKtlsFd` inplementazio hutsa da, gaitasun-bitak faltsua.

### UDP transmisioa

`udp` ezaugarria piztu behar da.

- `EpollDriver`-ek `UdpDriver` inplementatzen du: sinkronoki konfiguratzen `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asinkronoki bidali eta jaso `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; blokeo gabeko bide azkarra `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Bat-eremuko muga 64 datagrama da. Bat-bidalketa/laguntza lehenengoz `recvmmsg`, `sendmmsg` bidez bat osoa betetzen du, nukleak ez duenean pakete-bakarrik `recvmsg`, `sendmsg`-ra itzul.
- `set_gro` `UDP_GRO` ezartzen du; `gso_max_seg` proba-bakarrik `UDP_SEGMENT` euskarria detektatzen du, helbide-familia araberakotzat emana (IPv4 65507, IPv6 65487), proba huts edo berreskuratze hutsak 1 itzultzen du; `udp_send_gso` gehienez 64 segmentu `UDP_SEGMENT`-dun `sendmsg` batean batu.
- Konendutako socket-en helburu-helbidea onartzean eta `udp_connect` cache-eko aurreko aldeak balidatzen du, bat-bidalketak ez du `getpeername` bat-bat deitzen; helburu-helbidea ez-batdatu ordea `EISCONN` ukitzea.

### Unix domeinuako socketak

`uds` ezaugarria piztu behar da.

- `EpollDriver` `UdsDriver` exekutatzen du: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` eta `uds_shutdown`, fitxategi-sistemaren bideak eta lehen byte NUL abstraktu izenak lagundu.
- `uds_bind` `EADDRINUSE` topatzean bide lehenik probatzen da; soilik socket fitxategi izaten jarraitzen duen eta konektatzea ukatzen duen zahar erregistroa ezabatzen da berriz saiatzeko, aktibo misalariak eta fitxategi arruntak jaso daudela mantentzen dira.

### Fitxategi eragiketak

`fs` ezaugarria piztu behar da.

- `EpollFile` `raw_fd`, `AsRawFd` eta `Debug` ematen ditu. Ixtean `raw_fd` `-1` itzultzen du.
- `EpollDriver` `FsDriver` exekutatzen du: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, eta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` `O_DIRECT` eta cache-itxi hintak lagundu; kokatu irakurketa/idazketa `pread` eta `pwrite` erabiltzen du, fitxategi partekatutako kursora mugatu gabe; `file_sync` `SyncMode::Data` eta `Barrier` `fdatasync` bidez, `Full` `fsync` bidez.
- `EpollDriver` `FsExtDriver` exekutatzen du: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` eta `fs_set_time`.

### Seinaleak

`signal` ezaugarria piztu behar da.

- `EpollDriver` `SignalDriver` exekutatzen du, `Cap::signal` `POSIX_SUPPORTED`, eta `signal_open`, `signal_next` eta `signal_close` ematen ditu; seinale-euskarria `hio_linux_sys::signal::LinuxSignal` da, `io_uring` backendarekin bere prozesu-mailako seinale erregistroa eta kudeaketa partekatzen du.
- Defentsa-egoera gidarian cachean mantentzen da, `signal_open` egia ezartzen du, `signal_close` eta zikloa ixtean benetako egoerarekin eguneratzen du; misalatzerik gabeko zikloak ez du seinale-egoera mailegatzen.

### Plataforma arteko eraikuntza

Ez-Linux helburuetan crate-gorputza hutsa da, gidari, sare, fitxategi eta seinale motak ez dira daude. Goiko workspakek macOS, Windows eta ingurune besteetan plataforma arteko konpilazioa eta egiaztapena burutzeko aukera.
