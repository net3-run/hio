# hio_epoll

Linux-baserad readiness-bakände för hio-runtime. Den kör en enkel kärnas eventloop via en enskild `epoll`-beskrivare och tillhandahåller uppväckning mellan trådar, topologi och klocka, socket readiness-hantering, TCP, UDP, Unix-domänsockets, filoperationer, signalbevakning samt `sendfile`-sändning.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) kan användas direkt från det här crate:t, eller som fallback i automatläge när kärnan inte stöder `io_uring` (t.ex. version under 5.1) eller när containerrättigheter är begränsade. Båda delar samma publika typer och [hio_trait](https://docs.rs/hio_trait) drivarkontrakt, så överliggande protokoll behöver inte känna till den faktiska bakhälen.

`epoll` kan inte driva vanliga filer; skivrelaterade anrop skickas till trådar i en delad skivpool som startas vid behov, och händelser för slutförda uppgifter återvänder till eventloopen via uppväckning.

## Huvudfunktioner

- Enskild beskrivare eventloop: `epoll_create1` skapar loopen, `epoll_pwait2` skördar redo-händelser med nanosekundstidstid (på äldre kärnor faller den tillbaka på `epoll_wait` avrundad uppåt till millisekunder), maximalt 128 händelser per varv, och efter återvinning av inaktiva resurser behålls 32 platser.
- Kantutlösta: vid socket-intagning registreras en `EPOLLIN | EPOLLET | EPOLLRDHUP`-läsintresse en gång, och läskanten rapporterar endast riktiga statusövergångar; `HIO_EPOLL_ET=0` kan återskapa horisontell utlösning vid loopskapning. `EPOLLOUT` förblir horisontellt utlöst och aktiveras endast när skribenten stannar, för att undvika att ett nästan alltid sant skrivbart tillstånd förhindrar loopen att sova. Varje socket registrerar det intressomönster som kärnan har registrerat, och `EPOLL_CTL_MOD` skickas endast när mönstret ändras; vid misslyckad ändring rensas cacheade redo-bitar och felet skickas till nästa väntan, och tas aldrig som redo.
- Läs-sidans readiness-cache port: när en läsning är kortare än buffertstorleken bevisar det att socketen är tömd, och `RD_READY` / `RD_ASSUMED` rensas omedelbart så att nästa mottagning stannar i `epoll_pwait2`; när en läsning fyller hela fönstret behålls cache-biten, och den kantutlösta kärnan rapporterar inte samma läsbara tillstånd igen, så cache-biten låter nästa mottagning gå rakt in i kärnan utan att stanna för alltid. Nollbytesresultat (motpartens halva stängning) behåller också cache-biten, och påföljande läsningar fortsätter att direkt returnera 0. Moduldokumentationen specificerar denna invariant: "töm till `EAGAIN` eller behåll fullt fönster".
- Readiness-cache och generationsskiffer: handtagswrapparen delar engine-ens [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock`, innehåller direkt `Rc<SockReady>`, väghårn läser cache-bitar utan att låna drivare eller slå upp i tabell; `SockReadyTable` verifierar `ReadyKey`-generation per plats, och sena kärnhändelser träffar inte frigjorda eller återanvända platser.
- Isolering av halv stängning och utgångna fel: `EPOLLRDHUP` registreras som `RD_EOF`, vilket endast indikerar att motparten stängt skrivsidan och inte väcker skrivväntar; vid `WouldBlock` rensas cache-bitar och utgångna `RD_ERR`, och fel som fortfarande existerar rapporteras vid nästa `EPOLLERR`.
- Signalfri sändning: `send`-söken bär alltid `MSG_NOSIGNAL`, motpartens reset returneras som fel och orsakar inte `SIGPIPE`.
- Socket-buspollning: när `DriverCfg.net_busy_poll_us` är icke-noll sätter intagna sockets (inklusive `sock_from_std_tcp` / `sock_from_std_udp`) `SO_BUSY_POLL` en gång, och ställer in `SO_INCOMING_CPU` enligt anropstrådens aktuella kärna, så att nätverksstacken håller den här socketens mottagnings mjuk interrupt på samma kärna. Om kärnan inte stöder eller avser något alternativ behålls endast standard interrupt-söken, och intagningen lyckas fortfarande.
- Tvärdelning av uppväckning: `EpollWake` består av `eventfd` och en delad `AwakeFlag`. När mållöopen kör sätts bara flaggan, och räknaren skrivs först när mållöopen ska sova; uppväckning efter att loopen stängts är en no-op.
- Rent varv utan låning: signalbevakningsstatus cacheas på `EpollDriver`; vid frånvaro av bevakning hoppas hela varvet signalstatuslåning över; fyra trådslokala försenade frigivningsköer kontrolleras först för tomhet, och ett tomt varv gör ingen svagreferensnergradering och tar ingen kölåning.
- Generationsslotåteranvändning: katalog-/process-/råbeskrivarebevakare och monteringarbevakares platser underhålls av [hio_slab](https://docs.rs/hio_slab) `GenSlab`, lokaliserade O(1) per index och generation, så att sena kärnhändelser inte träffar frigjorda eller återanvända platser.
- Återanvänd delad bas: [hio_posix](https://docs.rs/hio_posix) tillhandahåller filtrådpool och socket-hjälpmedel, [hio_linux_sys](https://docs.rs/hio_linux_sys) tillhandahåller topologi, klocka, signalengine, batchkatalogskanning, processavledning, delat minne, filbevakning och råbeskrivarepollning; båda Linux-bakändena delar samma implementation.
- Kärninområde zero-copy: när både `fs` och `tcp` är aktiverade implementeras `SendFileDriver`, där `libc::sendfile` skickar filintervall till strömsockets, maximalt 1 MiB per anrop, och stannar på skrivbart redo-tillstånd vid full sändbuffert för att fortsätta sändningen.
- Synkron destruktion: `EpollSock` `Drop` avregistrerar intresse, returnerar plats, stänger beskrivare och väcker uppehållna uppgifter säkert i anropstråden; `EpollFile` delar beskrivaren via `Rc<OwnedFd>`, löpande operationer håller kloner, och den sista innehavaren stänger. Överliggande källor kastas handtag direkt via standard `sock_drop` / `file_drop`, och frigivning dispatchar inga uppgifter.
- Ortogonala funktionsdelar: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – var och en med egen gatekontroll, motsvarande primitiver införs efter behov; icke-Linux-mål kan fortfarande kompileras.

## Funktionsportar

| Funktionsnamn     | Aktiverar | Nya förmågor                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Default tom feature | Inget | `EpollPlatform`、`EpollDriver`、`EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, socket-beredskapsstatus och `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | `TcpDriver`-implementering, vektor-I/O, hanterade mottagningar med slaballokering i anpassade storleksklasser                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | `UdpDriver`-implementering, batch-I/O av 64 paket, ECN sänd-/mottagning och segmenterad sändning                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | `UdsDriver`-implementering, sökvägs- och abstrakta namnrymds-socketar                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, gemensam [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)-motor                              |
| `ktls`     | `hio_linux_sys/ktls` | När `tcp` också är aktiverat implementerar `EpollSock` `AsKtlsFd`: `ktls_supported` rapporterar utforskningsresultat, `install_ktls` installerar sänd-/mottagningsnycklar via `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, signalkontrakt är hio_linux_sys `LinuxSignal`                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` och `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` och `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` och `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, katalogövervakning, väntan på processavslut, väntan på råa deskriptorer och monteringstabellövervakning `EpollMountWatch`            |

När både `fs` och `tcp` är aktiverade implementerar `EpollDriver` ytterligare `SendFileDriver`.

## Filstruktur

- `src/lib.rs`: modulsorganisation, funktionsportar och crate-rotens publika exporter.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll`-händelselängd, delad beredskapsstatus `ReactorInner`, sekundär dränning och `hio_slab::DeferQueue`-förseningskö (skrivintresseändringar, socket-/lyssnarsläpp).
- `src/wake.rs`: `EpollWake` bestående av `eventfd` och `AwakeFlag`.
- `src/net.rs`: `UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、`ReactorHost`-implementation, `NetDriver` / `NetStdDriver` forwardering till delad engine, samt läs-sidans readiness-cache port (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` forwardering och `StreamVecHost` `MSG_NOSIGNAL` spridd sändning.
- `src/udp.rs`: `UdpDriver` forwardering och `UdpBatchHost` paketvis fallback.
- `src/uds.rs`: `UdsDriver` forwardering; sökvägs- och abstrakt namnrymds koderas av delad engine.
- `src/fs.rs`: opaker `EpollFile` handtag, `FsBlockHost` bindning och `FsDriver` forwardering; generella operationer tillhandahålls av `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, spridd/samlat läs/skriv, intervallskott, länkar och tidsstämplar.
- `src/fs_bulk.rs`: skickar hio_linux_sys batchkatalogskanning och volyminfofrågor till skivpoolen.
- `src/signal.rs`: `SignalDriver`, ansluter hio_linux_sys processnivå signalregister.
- `src/watch.rs`: `WatchDriver` och `GenSlab`-baserad tokenslottabell; katalogbevakning, processavslutavakt och råbeskrivareavakt.
- `src/mount.rs`: monteringstabellbevakning `EpollMountWatch` och `GenSlab`-baserad avakt slottabell.
- `src/proc.rs`: `ProcSpawnDriver`, binder hio_linux_sys processavledningsimplementation.
- `src/shm.rs`: `ShmDriver` och `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, transporterar filintervall via `libc::sendfile`.
- `src/net_ext.rs`: `NetExtDriver` socketjustering och native handtagsexport.
- `src/uds_pass.rs`: flerbeskrivareöverföring, `MAX_PASS_FD` och sänd/mottagningshjälpmedel kommer från delad engine.
- `src/tty.rs`: terminalrawläge och storleksläs/skriv.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` och `epoll.rs` täcker gatekontroll för beredskap, slottabeller och förseningskö; integrationstester ligger i `tests/` rotkatalog.
- Topologi och klocka tillhandahålls av hio_linux_sys, det här crate:t exporterar dem inte igen.

## Användning och gränssnitt

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Andra trådar kan klona EpollWake och sedan kalla wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Basdrivare och tvärdelning av uppväckning

- `EpollPlatform` implementerar `Platform`: `probe_topo` returnerar hio_linux_sys `LinuxTopo`, `new_driver` skapar en trådbunden `Rc<EpollDriver>` och en tvärdelbar `EpollWake`. `EpollDriver::new` är privat, konstruktion sker alltid via denna ingång.
- `EpollDriver` implementerar `IoDriver`: `flush_submit` (readiness-modellen har ingen skickkö, returnerar antalet låsta signalleveranseringar för det här varvet), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (returnerar `epoll`-beskrivaren) och `local_wake`.
- `EpollDriver::cfg()` returnerar konstruktionens `DriverCfg`; `register_aux_drain` registrerar svagreferens hjälptömningshak; med `fs` aktiverat rapporterar `fs_pool_started` och `fs_pool` respektive startar loopens skivpool.
- `EpollWake` implementerar `RemoteWake`, `wake` kan anropas från vilken tråd som helst. Handtaget skapas av `new_driver`, kloner delar samma `eventfd`; anrop efter att loopen stängts blir no-op.
- `hio_posix::aux::AuxDrain::drain` returnerar antalet bearbetade poster för det här varvet. `submit_wait` tömmer registrerade källor en gång före sova och en gång vid retur, poster som kört in i kärntråden behöver inte vänta på timer.

### Topologi och klocka

- hio_linux_sys `LinuxTopo` implementerar `Topology`, läser tillåtna logiska CPU:er och tillhandahåller `pin_current`、`pin_verify` kärnbindning.
- hio_linux_sys `LinuxClock` implementerar `Clock`, `now_ns` läser monotön klocka; `mono_now_ns` returnerar samma klockas nanosekunderstidstid.
- `platform::IS_NATIVE` anger om nuvarande build riktar sig till Linux-plattform.

### Sockets och buffertar

Kräver `net`-funktionsbit.

- `UnboundSock` kapslar in en beskrivare som inte ännu tillhör en loop, implementerar `AsRawFd` och `AsFd`, kan visa protokollfamilj och typ via `domain`、`sock_type`, och migreras per värde till målkärna.
- `EpollSock` är en socket som redan har tagits emot av loopen, tillhandahåller `raw_fd`、`domain`、`sock_type` och `AsRawFd`. Denna typ kan inte delas mellan trådar; efter stängning returnerar `raw_fd` `-1`.
- `EpollBufPool` och `EpollManagedBuf` är respektivvis typaliaser för `ManagedBufPool` och `ManagedBuf` i [hio_buf](https://docs.rs/hio_buf), delar samma implementation med andra bakändar.
- `EpollDriver` implementerar `NetDriver`: `sock_open`、`sock_adopt`、`buf_pool_new`、`sock_close` och standard `sock_drop`; implementerar även `NetStdDriver`, tillhandahåller `sock_from_std_tcp` och `sock_from_std_udp`.
- Nya beskrivare sätts alltid till icke-blockerande och `FD_CLOEXEC`, och `SockCfg` tillämpar adressåteranvändning, sänd/mottagningsbuffertar och `IPV6_V6ONLY` alternativ.

### TCP och sändfil

Kräver `tcp`-funktionsbit.

- `EpollDriver` implementerar `TcpDriver`: `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` och `tcp_shutdown`.
- `tcp_connect_with` slutför först en normal anslutning innan den skickar första paketen; asynkron anslutning signaleras av skrivbart redo-tillstånd, och `SO_ERROR` skiljer framgång från avvisning.
- `tcp_recv_managed` accepterar endast kärnlevererad läs- redo, och poolar block per socket 3-bit anpassningsstorleksklass (K1/K2/K4/K16/K64, initialt K4): vid full block kapacitet stiger en klass, vid konsekventa korta läsningar sjunker en klass, `EAGAIN` behåller klassen. Väghårn anropar inte längre `FIONREAD`, och kräver inte `MSG_PEEK` för att verifiera utgångna kanter; `FIONREAD` behålls endast som `NetExtDriver::sock_fionread` publikt förmågafrågan.
- Vektor-mottagning använder `readv`, vektor-sändning använder `sendmsg` med `MSG_NOSIGNAL`, 16 eller färre `iovec` placeras på stacken, överskridande flyttas till heap och begränsas av `UIO_MAXIOV`. `tcp_send_zc` har ingen zero-copy-sök på `epoll`, är samma som `tcp_send`.
- När både `fs` och `tcp` är aktiverade transporterar `SendFileDriver::send_file_raw` filintervall via `sendfile`; om offset överstiger `i64`-räkansområde rapporteras fel, längd trunceras till kvarvarande räknbart intervall, nollängdsfrågor returneras direkt.
- När `ktls` är aktiverat rapporterar `EpollSock` `AsKtlsFd`-implementering `probe_kernel_tls` cachat resultat via `ktls_supported`, `install_ktls` avvisar icke-strömmande handtag via `install_ktls_stream` innan sänd-/mottagningsnycklar installeras; när funktionen inte är aktiverad är `AsKtlsFd` en tom implementering och förmågebiten är falsk.

### UDP-transport

Kräver `udp`-funktionsbit.

- `EpollDriver` implementerar `UdpDriver`: synkron konfiguration `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynkron I/O `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; icke-blockerande snabbspår `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Max per batch är 64 datagram. Batch sänd/mottagning föredrar en enda `recvmmsg`、`sendmmsg` för hela batchen, faller tillbaka till paketvis `recvmsg`、`sendmsg` när kärnan inte implementerar.
- `set_gro` ställer in `UDP_GRO`; `gso_max_seg` utforskar `UDP_SEGMENT`-stöd med en enda probeinställning, returnerar lastövre gräns per adressfamilj (IPv4 65507, IPv6 65487), vid misslyckad probe eller reset returneras 1; `udp_send_gso` slår ihop maximalt 64 segment i en enda `sendmsg` med `UDP_SEGMENT`.
- Hos anslutna sockets valideras destinationen via cachead motpart från intagning och `udp_connect`, batch sändning anropar inte `getpeername` per batch; vid ej matchande destination avvisas fortfarande per `EISCONN`.

### Unix-domänsockets

Kräver `uds`-funktionsbit.

- `EpollDriver` implementerar `UdsDriver`: `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` och `uds_shutdown`, stöder filsystemssökvägar och abstrakta namn som börjar med NUL.
- `uds_bind` vid `EADDRINUSE` utforskar först sökvägen; endast om den fortfarande är en socketfil och en utgångn anslutningsavvisad post raderas och försöker igen, aktiva lyssnare och vanliga filer behålls.

### Filoperationer

Kräver `fs`-funktionsbit.

- `EpollFile` tillhandahåller `raw_fd`、`AsRawFd` och `Debug`. Efter stängning returnerar `raw_fd` `-1`.
- `EpollDriver` implementerar `FsDriver`: `file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、standard `file_drop`, samt `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`.
- `file_open` stöder `O_DIRECT` och hint om att stänga cache; positionerade läs/skriv använder `pread` och `pwrite` utan att flytta delad filmarkör; `file_sync` `SyncMode::Data` och `Barrier` använder `fdatasync`, `Full` använder `fsync`.
- `EpollDriver` implementerar `FsExtDriver`: `file_from_raw`、`file_readv_at`、`file_writev_at`、`file_try_lock_range`、`file_unlock_range`、`fs_read_link`、`fs_symlink`、`fs_hard_link` och `fs_set_time`.

### Signal

Kräver `signal`-funktionsbit.

- `EpollDriver` implementerar `SignalDriver`, `Cap::signal` är `POSIX_SUPPORTED`, och tillhandahåller `signal_open`、`signal_next` och `signal_close`; signalhandtaget är `hio_linux_sys::signal::LinuxSignal`, delar samma processnivå signalregistrering och handler med `io_uring`-bakänden.
- Bevakningsstatus cacheas på drivaren, `signal_open` sätter sant, `signal_close` och loopstängning uppdaterar enligt faktisk status; varv utan bevakning låner ingen signalstatus.

### Tvärsplattformskompilering

På icke-Linux-mål är crate-huvudkroppen tom, drivare, nätverk, filer och signaltyper existerar inte. Överliggande arbetsrum kan därför slutföra tvärsplattformskompilering och kontroll på macOS, Windows och andra miljöer.
