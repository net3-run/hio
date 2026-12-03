# hio_epoll

hio-runtidets Linux-readiness-baserede backend. Den bærer en enkeltcore-begivenhedsløkke på en enkelt `epoll`-beskrivelse og tilbyder tværgående trådvækling, topologi og ur, sokletilberedningshåndtering, TCP, UDP, Unix-domænesokler, filoperationer, signalovervågning og `sendfile`-sends.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) kan bruges direkte til denne crate, eller i automatisk tilstand fungere som fallback, når kernen ikke understøtter `io_uring` (fx ældre end 5.1) eller når containerrettigheder er begrænsede. Begge deler samme sæt offentlige typer og [hio_trait](https://docs.rs/hio_trait) driverkontrakt, så øverlagsprotokoller ikke behøver at kende den faktiske backend.

`epoll` kan ikke drive almindelige filer – diskrelaterede opkald afleveres til en delt diskpool-tråd, der startes efter behov, og færdighedsbegivenheder vender tilbage til begivenhedsløkken ved næste vækling.

## Kærnegenskaber

- Enkeltbeskrivelses-begivenhedsløkke: `epoll_create1` opretter løkken, `epoll_pwait2` samler tilberedning med nanosekundtimeout (ældre kerner falder tilbage til `epoll_wait` med opadrunderede millisekunder), maksimalt 128 begivenheder pr. runde, og 32 pladser holdes efter inaktiv genudvinding.
- Kantudløst: ved sokkel-adoptering registreres `EPOLLIN | EPOLLET | EPOLLRDHUP` læseinteresse én gang; læsesidens kantudløser rapporterer kun egentlige tilstandsdrift; `HIO_EPOLL_ET=0` kan ved løkkeoprettelse slå om til nivautdløst. `EPOLLOUT` holdes nivautløst og udstyres kun, når skrive-siden er parkeret, så et næsten altid sand skriveklar-tilstand ikke forhindrer løkken i at sove. Hver sokkel gemmer den interessescore, kernen har registreret; `EPOLL_CTL_MOD` udsendes kun ved skift i scoren – ved mislykket ændring ryddes den cache-ede tilberedningsbit, og fejlen overdrages til næste vent; den betragtes aldrig som tilberedning.
- Læside-tilberedningscache-gating: et kort læse under buffertørskens kapacitet beviser, at soklen er drænet – `RD_READY` / `RD_ASSUMED` ryddes med det samme, og næste modtagelse stopper i `epoll_pwait2`; et fuldt vinduelæse bevarer cache-biten, da en kantudløst kernen ikke rapporterer samme læseklarescore igen, så cache-biten lader næste modtagelse gå direkte ind i kernen uden at parkere permanent. Nul-byte-resultat (modpart har halvt lukket) bevarer ligeledes cache-biten, og efterfølgende læsninger returnerer fortsat 0 direkte. Moduldokumentationen fastsætter denne »dræn til `EAGAIN` eller bevar fuldt vindue«-invariant.
- Tilberedningscache og generationsvalidering: håndtaget pakker den delte engines [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` og holder direkte `Rc<SockReady>` – varmpasset læser cache-biten uden at låne driveren eller slå op i en tabel; `SockReadyTable` validerer `ReadyKey`-generation pr. plads, så forsinkede kernebegivenheder ikke rammer frigjorte eller genbrugte pladser.
- Halvluk og forbigangt fejlisolering: `EPOLLRDHUP` noteres som `RD_EOF`, der kun signalerer, at modpart har lukket skrive-siden, og vækker ikke skriveventende; ved `WouldBlock` ryddes cache-biten og forbigangt `RD_ERR`, mens stadig eksisterende fejl rapporteres ved næste `EPOLLERR`.
- Fejl-signal-sending: `send`-passet bærer altid `MSG_NOSIGNAL`; modpart-reset returneres som fejl uden at udløse `SIGPIPE`.
- Sokkel-busypolling: når `DriverCfg.net_busy_poll_us` er ikke-nul, sættes `SO_BUSY_POLL` én gang ved adoptering af sokler (inkl. `sock_from_std_tcp` / `sock_from_std_udp`), og `SO_INCOMING_CPU` sættes efter den kalderendes aktuelle core, så netværksstacken holder den pågældende soklens modtagelses-softinterrupt på samme core. Hvis kernen ikke understøtter eller afviser ét af optionerne, beholdes standard-interrupt-pisteen, og adoptering gennemføres stadig.
- Tværgående trådvækling: `EpollWake` består af `eventfd` og en delt `AwakeFlag`. Når målløkken kører, sættes kun flaget; tælleren skrives først, når løkken er ved at falde i dvale. Vækling efter løkkens lukning er et no-op.
- Rengøringsrunde nul-lån: signalvåbenstillstand er cache-t på `EpollDriver` – uden overvågning springes hele rundens signalstatus-lån over; fire tråds lokale forskydede frigørelseskøer kontrolleres for tomhed først – tomme runde foretager ingen svag reference-degradation og tager ingen kø-lån.
- Generationspladstabel-genbrug: katalog-/proces-/råbeskrivelse-overvågning og monteringsovervågningens pladser vedligeholdes af [hio_slab](https://docs.rs/hio_slab)'s `GenSlab`, lokaliseret O(1) pr. index og generation, så forsinkede kernebegivenheder ikke rammer frigjorte eller genbrugte pladser.
- Genbrug af delt fundament: [hio_posix](https://docs.rs/hio_posix) leverer filtrådpool og sokkehelperer, [hio_linux_sys](https://docs.rs/hio_linux_sys) leverer topologi, ur, signalengine, batched katalogscanning, procesopspaltning, delt hukommelse, filovervågning og råbeskrivelsespolling – begge Linux-backend'er deler den samme implementering.
- Kernel-intern zero-copy: når både `fs` og `tcp` er aktiveret, implementeres `SendFileDriver`, der via `libc::sendfile` sender filinterval ind i en streamsokkel, maksimalt 1 MiB pr. gang; ved fuld sendebuffer parkeres ved skriveklar-tilberedning for fortsat sending.
- Synkron dekonstruktion: `EpollSock`'s `Drop` afregistrerer interesser, returnerer pladsen, lukker beskrivelsen og våkker parkerede opgaver – alt på den kalderendes tråd, afbrudssikkert. `EpollFile` deler beskrivelsen via `Rc<OwnedFd>`; pågående operationer holder hver sin klon, og den sidste ejer lukker. Øverlaget smider håndtaget direkte via standard `sock_drop` / `file_drop` – frigørelse udløser ikke opgaver.
- Ortogene featureskiver: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` er hver for sig feature-gated og indfører de tilsvarende primitive efter behov; ikke-Linux-mål kan stadig kompileres.

## Feature-gating

| Feature | Transitivt aktiverer | Nye evner |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Standard tom feature | Ingen | `EpollPlatform`, `EpollDriver`, `EpollWake` |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, sokkelklarstatus og `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | Implementering af `TcpDriver`, vektorbaseret afsending og modtagelse, administrerede modtagepakker lejet i adaptive størrelsesklasser                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | Implementering af `UdpDriver`, batch-baseret afsending/modtagelse af 64 pakker, ECN-afsending/modtagelse og segmentbaseret afsending                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | Implementering af `UdsDriver`, stibaserede og abstrakte navnerumssokler                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, delt [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) -motor                              |
| `ktls`     | `hio_linux_sys/ktls` | Med `tcp` aktiveret implementerer `EpollSock` `AsKtlsFd`: `ktls_supported` rapporterer probe-resultatet, `install_ktls` installerer afsendings-/modtagenøgler via `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, signalhåndtag er `LinuxSignal` fra hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` og `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` og `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` og `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, mappeovervågning, procesafslutningsvent, rå deskriptorvent og mounttabellovervågning `EpollMountWatch`            |

Når både `fs` og `tcp` er aktiveret, implementerer `EpollDriver` yderligere `SendFileDriver`.

## Filstruktur

- `src/lib.rs`: modulorganisation, feature-gating og crate-rot offentlige eksport.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll`-begivenhedsskifte, delte klarstatus `ReactorInner`, sekundær afdrain og `hio_slab::DeferQueue` udskydtkø (skift i skrivinteresse, frigivelse af sokkel/lytter).
- `src/wake.rs`: `EpollWake` sammensat af `eventfd` og `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost`-implementering, `NetDriver` / `NetStdDriver`-forwarding til delte engine, samt læside-tilberedningscache-gating (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver`-forwarding og `StreamVecHost`'s `MSG_NOSIGNAL` scatter-send.
- `src/udp.rs`: `UdpDriver`-forwarding og `UdpBatchHost`'s pakke-for-pakke-fallback.
- `src/uds.rs`: `UdsDriver`-forwarding; stispalte og abstrakt navnerum kodes af den delte engine.
- `src/fs.rs`: uigennemskueligt `EpollFile`-håndtag, `FsBlockHost`-binding og `FsDriver`-forwarding; generelle operationer leveres af `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, scatter-gather læse/skrive, interval-lås, links og tidsstempler.
- `src/fs_bulk.rs`: hio_linux_sys' batched katalogscanning og volumeninfo-forespørgsler afleveres til diskpoolen.
- `src/signal.rs`: `SignalDriver`, forbinde hio_linux_sys' procesniveau signalregistry.
- `src/watch.rs`: `WatchDriver` og `GenSlab`-baseret token-pladstabel; katalog, procesafslutning og råbeskrivelse-vent.
- `src/mount.rs`: Mountingsovervågning `EpollMountWatch` og `GenSlab`-baseret vent-pladstabel.
- `src/proc.rs`: `ProcSpawnDriver`, binding til hio_linux_sys' procesopspaltning.
- `src/shm.rs`: `ShmDriver` og `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, filinterval-overførsel via `libc::sendfile`.
- `src/net_ext.rs`: `NetExtDriver`'s sokkeljustering og native håndtag-eksport.
- `src/uds_pass.rs`: multi-descriptor passing, `MAX_PASS_FD` og send/modtag helperer fra delte engine.
- `src/tty.rs`: terminal raw-mode og størrelses læse/skrive.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` og `epoll.rs` dækker klar-feature-gating, slottabeller og udskydtkø; integrationstests finderes i `tests/`-rod.
- Topologi og ur leveres af hio_linux_sys – denne crate geneksporterer dem ikke.

## Brug og grænseflader

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Andre tråde kan kloner EpollWake og derefter kalde wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Grundlæggende driver og tværgående trådvækling

- `EpollPlatform` implementerer `Platform`: `probe_topo` returnerer hio_linux_sys' `LinuxTopo`, `new_driver` opretter en `Rc<EpollDriver>` bundet til den aktuelle tråd og en tværgående tråd-klonbar `EpollWake`. `EpollDriver::new` er privat; konstruktion sker udelukkende gennem denne indgang.
- `EpollDriver` implementerer `IoDriver`: `flush_submit` (tilberedningsmodellen har ingen submissionskø – returnerer antallet af signalleveringer låst denne runde), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (returnerer `epoll`-beskrivelsen) og `local_wake`.
- `EpollDriver::cfg()` returnerer `DriverCfg` fra konstruktion; `register_aux_drain` registrerer en svag reference aux-dræn-hook; med `fs` aktiveret rapporterer `fs_pool_started` og `fs_pool` henholdsvis og starter denne løkkes diskpool.
- `EpollWake` implementerer `RemoteWake`, `wake` kan kaldes fra vilkårlig tråd. Håndtaget genereres af `new_driver`; kloner deler samme `eventfd`. Efter løkkens lukning bliver kaldet et no-op.
- `hio_posix::aux::AuxDrain::drain` returnerer antallet af entreringer behandlet denne runde. `submit_wait` dræner registrerede kilder én gang før dvale og én gang efter return – entreringer skubbet af kerne-tråden behøver ikke at vente på timer.

### Topologi og ur

- hio_linux_sys' `LinuxTopo` implementerer `Topology`, læser tilladte logiske CPU'er og tilbyder `pin_current`, `pin_verify` CPU-binding.
- hio_linux_sys' `LinuxClock` implementerer `Clock`, `now_ns` læser monotont ur; `mono_now_ns` returnerer samme urs nanosekstidsstempel.
- `platform::IS_NATIVE` indikerer, om den aktuelle build sigter mod Linux-platform.

### Sokler og buffere

Kræver `net`-feature.

- `UnboundSock` inkapsulerer en beskrivelse, der endnu ikke tilhører en løkke, implementerer `AsRawFd` og `AsFd`, kan se protokolfamilie og type via `domain`, `sock_type`, og migrerer pr. værdi til målkernen.
- `EpollSock` er en sokkel, der er adopteret af løkken, og tilbyder `raw_fd`, `domain`, `sock_type` og `AsRawFd`. Typen kan ikke krydse tråde; efter lukning returnerer `raw_fd` `-1`.
- `EpollBufPool` og `EpollManagedBuf` er henholdsvis typealias for `ManagedBufPool` og `ManagedBuf` i [hio_buf](https://docs.rs/hio_buf), deler samme implementering som andre backend'er.
- `EpollDriver` implementerer `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` og standard `sock_drop`; implementerer desuden `NetStdDriver` med `sock_from_std_tcp` og `sock_from_std_udp`.
- Nye beskrivelser sættes ikke-blokerende med `FD_CLOEXEC` og får `SockCfg`-optioner som adressegenbrug, sende/modtagebuffer og `IPV6_V6ONLY`.

### TCP og sends

Kræver `tcp`-feature.

- `EpollDriver` implementerer `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_connect_with` fuldfører først almindelig tilslutning og sender derefter første pakke; asynkron tilslutning signaleres ved skriveklar-tilberedning, og `SO_ERROR` skelner succes fra afvisning.
- `tcp_recv_managed` accepterer udelukkende kerneleveret læseklar-tilberedning og lejer poolblokke pr. sokkel med 3-bit adaptiv størrelsesklasse (K1/K2/K4/K16/K64, start K4): fuld blok stiger en gang, gentagne korte læsninger synker en gang, `EAGAIN` bevarer klassen. Varmpasset kalder ikke længere `FIONREAD`, og der kræves ikke `MSG_PEEK`-revalidering af forældede kanter; `FIONREAD` beholdes kun som `NetExtDriver::sock_fionread` offentlig evne-forespørgselsgrænseflade.
- Vektor-modtagelse bruger `readv`, vektor-sending bruger `sendmsg` med `MSG_NOSIGNAL`, op til 16 `iovec` placeres på stack, derudover flyttes til heap med begrænsning via `UIO_MAXIOV`. `tcp_send_zc` har ingen zero-copy-piste på `epoll` og opfører sig som `tcp_send`.
- Når både `fs` og `tcp` er aktiveret, transporterer `SendFileDriver::send_file_raw` filintervaller via `sendfile`; offset ud over `i64`'s repræsenterelige interval giver fejl, længde afkortes til det resterende repræsenterelige interval, nul-længde forespørgsler returneres umiddelbart.
- Med `ktls` aktiveret rapporterer `EpollSock`s `AsKtlsFd`-implementering `ktls_supported` den cachelagrede resultat af `probe_kernel_tls`, `install_ktls` afviser ikke-streambaserede håndtag via `install_ktls_stream` før installation af afsendings-/modtagenøgler; uden denne feature er `AsKtlsFd` en tom implementering med evnebit sat til falsk.

### UDP-transport

Kræver `udp`-feature.

- `EpollDriver` implementerer `UdpDriver`: synkron konfiguration `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynkron afsending/modtagelse `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; ikke-blokerende hurtigsti `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Maksimalt 64 datagram pr. batch. Batch send/modtag foretrækker en enkelt `recvmmsg`/`sendmmsg` for hele batchen, med pakke-for-pakke `recvmsg`/`sendmsg`-fallback hvis kernen ikke understøtter det.
- `set_gro` sætter `UDP_GRO`; `gso_max_seg` udforsker `UDP_SEGMENT`-understøttelse med en enkelt probe-sætning, returnerer payload-grænse pr. adressefamilie (IPv4 65507, IPv6 65487), ved mislykket probe eller reset returneres 1; `udp_send_gso` samler op til 64 segmenter i en enkelt `sendmsg` med `UDP_SEGMENT`.
- For tilsluttede sokler valideres destinationsadresse via adopteringens og `udp_connect`'s cache'ede modpart – batch-sending kalder ikke `getpeername` pr. batch; adressemismatch afvises stadig med `EISCONN`.

### Unix-domænesokler

Kræver `uds`-feature.

- `EpollDriver` implementerer `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`, understøtter filsystemstis og abstrakte navne (første byte NUL).
- `uds_bind` ved `EADDRINUSE` undersøger først stien; kun forældede indlægger, der stadig er soklefil og afviser tilslutning, slettes og forsøges igen – aktive lyttere og almindelige filer beholdes uændret.

### Filoperationer

Kræver `fs`-feature.

- `EpollFile` tilbyder `raw_fd`, `AsRawFd` og `Debug`. Efter lukning returnerer `raw_fd` `-1`.
- `EpollDriver` implementerer `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` understøtter `O_DIRECT` og cache-afslutningshint; positionerede læsninger/skrivninger bruger `pread` og `pwrite` uden at flytte den delte filcursor; `file_sync`'s `SyncMode::Data` og `Barrier` går via `fdatasync`, `Full` via `fsync`.
- `EpollDriver` implementerer `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` og `fs_set_time`.

### Signal

Kræver `signal`-feature.

- `EpollDriver` implementerer `SignalDriver`, `Cap::signal` er `POSIX_SUPPORTED`, og tilbyder `signal_open`, `signal_next` og `signal_close`; signalhåndtaget er `hio_linux_sys::signal::LinuxSignal` og deler samme procesniveau signalregistry og handler som `io_uring`-backenden.
- Våbenstillstand cache's på driveren, `signal_open` sætter den til sand, `signal_close` og løkkelukning opdaterer den til faktisk tilstand; runde uden overvågning låner ikke signalstatus.

### Tværplatforms-build

På ikke-Linux-mål er crate-legend tom – driver, netværk, fil og signaltyper eksisterer ikke. Det øverlagsworkspace kan derfor fuldføre tværplatforms-kompilering og tjek på macOS, Windows m.m.
