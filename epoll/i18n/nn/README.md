# hio_epoll

hio-runtime sin readiness-tilpassa Linux-bakende. Den brukar éin enkelt `epoll`-deskriptor som bærer einkjerne-hendingsslinga, og gjev oppvaking over trådar, topologi og klokke, sokkel-readiness-styring, TCP, UDP, Unix-domene-sokklar, filoperasjonar, signaløying og `sendfile`-sendjing.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) kan brukast direkte av dette crate-iet, eller i automodus falle tilbake til dette crate-iet når kjernen ikkje støttar `io_uring` (til dømes under 5.1) eller når kontainerrettar er avgrensa. Dei to delar same sett med opne typar og [hio_trait](https://docs.rs/hio_trait) drivenotavtale, og overlagsprotokollar treng ikkje vite kva for ein bakende som faktisk vert brukt.

`epoll` kan ikkje driva vanlege filar; diskrelaterte kall vert overlatst til delte diskpool-trådar som startast når trengst, og fullføringshendingar vert slegne tilbake til hendingsslinga ved oppvaking.

## Kjerneegenskapar

- Éin deskriptor hendingssling: `epoll_create1` lagar slinga, `epoll_pwait2` hestar readiness med nanosekundtidsavbremsing (gamle kjerne fell tilbake til `epoll_wait` avrunda opp til millisekund), i éin runde maksimalt 128 hendingar, og etter inaktivt gjenhenting vert 32 plassar bevarte.
- Kantutløyst: Ved sokkeladopsjon vert lesetilstanda `EPOLLIN | EPOLLET | EPOLLRDHUP` registrert éin gong; lesekant utløyste kjernen rapporterer berre sanne tilstandhoppar; `HIO_EPOLL_ET=0` kan ved oppretting av slinga falle tilbake til horisontalt utløyst. `EPOLLOUT` held seg horisontalt utløyst og vert berre utstyrt når skrivaren er parkert, for å unngå at nesten alltid sann skrivbar tilstand gjer at slinga ikkje kan gå i dvale. Kvart sokkel held eit spor av kjernen sin registrerte interessemønster, og `EPOLL_CTL_MOD` vert berre sendt når mønsteret endrar seg; mislykkade endringar reynar pakkete readiness-bitar og gjev feilen til neste venting, og vert aldri tolka som readiness.
- Leseside readiness-pakkeportering: Når éin lese er kortare enn bufrerstorleiken, bevise det at sokkelen er tømde, og `RD_READY` / `RD_ASSUMED` vert straks reyt; neste mottak stoppar i `epoll_pwait2`. Når lese fyller heile vindauget vert pakkabita bevarte; kantutløyste kjernen rapporterer ikkje att same lesbare tilstand, og pakkabita gjer at neste mottak går direkte inn i kjernen utan å stansa permanent. Null-byte resultat (motparten delvis stengd) held òg pakkabita, og vidare lesar fortset å returnere 0. Moduldokumentasjonen skriv denne invarianten: "tøm til `EAGAIN` eller bevare fyllt vindauge".
- Readiness-pakke og generasjonsverifisering: Handtak pakkjer delte motor [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` og held direkte på `Rc<SockReady>`; varmpålle lesar pakkabita utan å låne drivaren eller slå opp i tabell; `SockReadyTable` verifiserer `ReadyKey`-generasjon for kvar plass, og seina kjernehendingar treiff ikkje fridde eller reuse-plassar.
- Delvis stengd og utgåande feilisolering: `EPOLLRDHUP` vert teke som `RD_EOF`, som berre tyder at motparten stengde skrive side, og vekkar ikkje skriveventar; ved `WouldBlock` vert pakkabita og utgåande `RD_ERR` reyt, og enno eksisterande feil vert rapportert ved neste `EPOLLERR`.
- Ingen signal-sending: `send`-løypene har alle `MSG_NOSIGNAL`, motparts-reset vert returnert som feil, og det vert ikkje generert `SIGPIPE`.
- Sokkel-okkupering: Når `DriverCfg.net_busy_poll_us` er ikkje-null, vert adopsjonerte sokklar (inkludert `sock_from_std_tcp` / `sock_from_std_udp`) sett med `SO_BUSY_POLL` i éin handling, og `SO_INCOMING_CPU` vert sett til kjernen kalla tråden er på, slik at nettverkstacken held pakkmottaks-sovkjeringane for den sokkelen på same kjerne. Når kjernen ikkje støttar eller avviser eit av alternativa, held det seg til standard-kjeringa, og adopsjonen held seg suksessfull.
- Oppvaking over trådar: `EpollWake` er sett saman av `eventfd` og delt `AwakeFlag`. Når målslinga kjører vert berre flagget sett; berre når målet skal gå i dvale vert tellaren skriven; oppvaking etter at slinga er stengt er nullhandling.
- Rengjort runde utan langing: Signaletableringstilstand er pakked i `EpollDriver`; når det ikkje er lyttar vert heile runden hoppa over for signaltilstandslaning; fire trådalokale seinløyndingskøar vert først sjekka for tomyt, og tomme rundar gjer ikkje svakreferanse-nedgradering og tek ikkje kølang.
- Generasjons plasstabell reuse: Plassar for katalog-/prosess-/rå deskriptorøying og monteringøying er vedlikehaldne av `GenSlab` i [hio_slab](https://docs.rs/hio_slab), og vert lokaliserte med indeks og generasjon i O(1); seina kjernehendingar treiff ikkje fridde eller reuse-plassar.
- Delte fellesgrunn del: [hio_posix](https://docs.rs/hio_posix) gjev filtrådspool og sokkelhjelp, [hio_linux_sys](https://docs.rs/hio_linux_sys) gjev topologi, klokke, signalmotor, partiskatalogskanning, prosessafledning, delt minne, filøying og rå deskriptor polling; dei to Linux-bakendene deler same implementasjon.
- Kjernen null-kopi: Når både `fs` og `tcp` er slått på, vert `SendFileDriver` implementert, som via `libc::sendfile` gjevst over filintervall til strømsokklar, maksimalt 1 MiB pr. gang, og stoppar på skrivbar readiness når sendebufre er full og fortset sendinga.
- Synkron oppbrot: `Drop` for `EpollSock` avregistrerer interesser trygt i kalla tråd, gjev tilbake plassen, stengjer deskriptoren og vekkar parkerte oppgåver; `EpollFile` deler deskriptoren via `Rc<OwnedFd>`, og i gang operasjonar held kvar sin klone; den siste eigenaren stengjer. Overlag kastar handtak direkte via standard `sock_drop` / `file_drop`, utan å sende oppgåver ved frigjeving.
- Ortogonale trekk-snitt: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` er kvar portgata for seg, med tilsvarende primitive henta inn etter behov; ikkje-Linux-mål kan likevel kompilerast.

## Eigskapportar

| Eigskapnamn     | Saman slått på | Nye evnar                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Standard tom eigenskap | Ingen       | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, sokkel-beredskapstilstand og `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | `TcpDriver`-implementering, vektor-sending og -mottak, handsamt mottakspackage der blokkar blir utlån med adaptiv storleiksclass                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | `UdpDriver`-implementering, 64-pakke-batjmottak og -sending, ECN-sending og -mottak og segmentert sending                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | `UdsDriver`-implementering, sti- og abstrakt-namespace-sokkelar                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, delt [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)-motor                              |
| `ktls`     | `hio_linux_sys/ktls` | Når `tcp` er slått på, implementerer `EpollSock` `AsKtlsFd`: `ktls_supported` rapporterer probe-resultat, `install_ktls` installerer send- og mottaksnøkklar via `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, signalhendel er hio_linux_sys sitt `LinuxSignal`                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` og `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` og `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` og `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, katalogobservasjon, venting på prosessavslutting, rådeskriptorventing og monteringstabell-observasjon `EpollMountWatch`            |

Når både `fs` og `tcp` er slått på, implementerer `EpollDriver` i tillegg `SendFileDriver`.

## Filsamling

- `src/lib.rs`: modullag, eigenskapportar og crate-rots opne eksportar.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll`-hendelsløkke, delt beredskapstilstand `ReactorInner`, bistandstomming og `hio_slab::DeferQueue`-utsett kø (endring av skriving interesse, sokkel/lyttarfråplass).
- `src/wake.rs`: `EpollWake` sett saman av `eventfd` og `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost`-implementasjon, `NetDriver` / `NetStdDriver` forwarding til delte motor, og leseside readiness-pakkeportering (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver`-forwarding og `StreamVecHost` si `MSG_NOSIGNAL` streusending.
- `src/udp.rs`: `UdpDriver`-forwarding og `UdpBatchHost` si pakke-til-pakke fallback.
- `src/uds.rs`: `UdsDriver`-forwarding; filsystemsti og abstrakt namnerom koderast av delte motor.
- `src/fs.rs`: Uklar `EpollFile`-handtak, `FsBlockHost`-binding og `FsDriver`-forwarding; generelle operasjonar gjevst av `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, streusamling lese/skrive, intervalllås, lenker og tidsstempel.
- `src/fs_bulk.rs`: Gjevst over hio_linux_sys sin partiskatalogskanning og voluminfoquery til diskpoolen for utføring.
- `src/signal.rs`: `SignalDriver`, kople til hio_linux_sys sin prosessnivå signalregister.
- `src/watch.rs`: `WatchDriver` og `GenSlab`-basert token-plasstabell; katalog, prosessavslutting og rå deskriptor venting.
- `src/mount.rs`: Monteringstabell øying `EpollMountWatch` og `GenSlab`-basert venteplass-tabell.
- `src/proc.rs`: `ProcSpawnDriver`, binding av hio_linux_sys sin prosessafledningsimplementasjon.
- `src/shm.rs`: `ShmDriver` og `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, gjevst over filintervall via `libc::sendfile`.
- `src/net_ext.rs`: `NetExtDriver` sokkeljustering og innsleggs handtakseksport.
- `src/uds_pass.rs`: Flere deskriptor overføring, `MAX_PASS_FD` og mottaksending hjelpemiddel kjem frå delte motor.
- `src/tty.rs`: Terminal råmodus og storleik lese/skrive.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` og `epoll.rs` dekkjer beredskapsporgating, slottabell og utsett kø; integrasjonstestane ligg i `tests/`-rotmappa.
- Topologi og klokke gjevst av hio_linux_sys, dette crate-iet eksporterer dei ikkje på ny.

## Bruk og grensesnitt

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Andre trådar kan kloner `EpollWake` og deretter kalle `wake`.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Grunndrivar og oppvaking over trådar

- `EpollPlatform` implementerer `Platform`: `probe_topo` gjev tilbake `LinuxTopo` i hio_linux_sys, `new_driver` lagar `Rc<EpollDriver>` bunden til gjeldande tråd og klonbar over trådar `EpollWake`. `EpollDriver::new` er privat; konstruksjon går alltid via denne inngangen.
- `EpollDriver` implementerer `IoDriver`: `flush_submit` (readiness-modell har ingen sendekø, returnerer signal-utleveringstallet som er låst i denne runden), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (returnerer `epoll`-deskriptoren) og `local_wake`.
- `EpollDriver::cfg()` gjev tilbake `DriverCfg` frå konstruksjon; `register_aux_drain` registrerer svakreferanse hjelpetømme-krøkke; med `fs` slått på, rapporterer `fs_pool_started` og startar `fs_pool` diskpoolen for denne slinga.
- `EpollWake` implementerer `RemoteWake`; `wake` kan kallast frå kva som helst tråd. Handtaket vert generert av `new_driver`, og klonar deler same `eventfd`; kall etter at slinga er stengt er nullhandling.
- `hio_posix::aux::AuxDrain::drain` returnerer talet på element handtert i denne runden. `submit_wait` tømmar registrerte kjelder éin gong før dvale og éin gong etter return; element putte inn av kjerne-tråd treng ikkje vente på timer.

### Topologi og klokke

- `LinuxTopo` i hio_linux_sys implementerer `Topology`, lesar kva logiske CPU som er tillate å brukast og gjev `pin_current`, `pin_verify` kjernebinding.
- `LinuxClock` i hio_linux_sys implementerer `Clock`; `now_ns` les monotone klokka; `mono_now_ns` returnerer monotone klokka si nanosekundtidsstempel.
- `platform::IS_NATIVE` seier om gjeldande bygg er retta mot Linux-plattform.

### Sokklar og bufar

Krev at `net`-eigenskapen er slått på.

- `UnboundSock` kapsler ein deskriptor som enno ikkje er tilordna ein slinga; implementerer `AsRawFd` og `AsFd`, kan sjå protokolffamilie og type med `domain`, `sock_type`, og vert flyttad med verdi til målkjernen.
- `EpollSock` er ein sokkel som er adopsjonert av slinga; gjev `raw_fd`, `domain`, `sock_type` og `AsRawFd`. Denne typen kan ikkje brukast over trådar; etter stenging returnerer `raw_fd` `-1`.
- `EpollBufPool` og `EpollManagedBuf` er typaaliasar for høvesvis `ManagedBufPool` og `ManagedBuf` i [hio_buf](https://docs.rs/hio_buf), og deler same implementasjon som andre bakendar.
- `EpollDriver` implementerer `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` og standard `sock_drop`; implementerer òg `NetStdDriver` med `sock_from_std_tcp` og `sock_from_std_udp`.
- Nya deskriptorar vert alt sett til ikkje-blokerande og `FD_CLOEXEC`, og `SockCfg` sine alternativ som adressegjenvinning, mottaks-/sendebufar og `IPV6_V6ONLY` vert applicert.

### TCP og filsending

Krev at `tcp`-eigenskapen er slått på.

- `EpollDriver` implementerer `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_connect_with` fullfør fyrst vanleg oppretting og sender så fyrste pakke; asynkron oppretting brukar skrivbar readiness som signal, og `SO_ERROR` skil suksess frå avslag.
- `tcp_recv_managed` accepterer berre kjernens levering av lesetilstand; per sokkel vert blokkar leidt frå poolen basert på 3-bitas adaptiv storleiksklasse (K1/K2/K4/K16/K64, start K4): når blokka er fyllt aukar ein klasse, etter kontinuerlege korte lesar nedsankar ein klasse, `EAGAIN` held klassen. Varmpålle kallar ikkje lenger `FIONREAD` og treng ikkje lenger `MSG_PEEK` for å kontrollere gamle kanter; `FIONREAD` er berre bevart som opne evnequery-grensesnitt i `NetExtDriver::sock_fionread`.
- Vektormottak brukar `readv`, vektor sending brukar `sendmsg` med `MSG_NOSIGNAL`; inntil 16 `iovec` vert lagde på stakkene, og over det vert flytta til hopen og avgrensa av `UIO_MAXIOV`. `tcp_send_zc` har ingen null-kopiløype på `epoll`, og er same som `tcp_send`.
- Når både `fs` og `tcp` er slått på, gjevst over filintervall med `sendfile` via `SendFileDriver::send_file_raw`; når forskyving overskrir `i64` representabelt område vert det rapportert som feil, lengd vert kutta til gjenatt representabelt intervall, og null-lengd request returnerer direkte.
- Når `ktls` er slått på, rapporterer `AsKtlsFd`-implementeringa i `EpollSock` via `ktls_supported` den kasserte resultatet frå `probe_kernel_tls`, `install_ktls` forkastar ikkje-stream-hendel via `install_ktls_stream` og installerer deretter send- og mottaksnøkklar; når dette trekket er slått av, er `AsKtlsFd` ei tom implementering med kapabilitetsbit på falsk.

### UDP-transport

Krev at `udp`-eigenskapen er slått på.

- `EpollDriver` implementerer `UdpDriver`: synkrone innstillingar `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynkron sending og mottak `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; ikkje-blokkerande hurtigbane `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Partiel øvre grense er 64 datagram. Partimottaksending forsøker fyrst å fullføra heile partiet med éin `recvmmsg`/`sendmmsg`, og fell tilbake til pakke-til-pakke `recvmsg`/`sendmsg` når kjernen ikkje har det implementert.
- `set_gro` set `UDP_GRO`; `gso_max_seg` prøver å set `UDP_SEGMENT` med éin undersøkingssetting og returnerer laste øvre grense per adressefamilie (IPv4 65507, IPv6 65487); ved mislukka undersøkje eller nulstillingsfeil returnerer 1; `udp_send_gso` slår saman inntil 64 segment i éin `sendmsg` med `UDP_SEGMENT`.
- For tilkopla sokklar vert mottakadresse validert mot pakkad motpart frå adopsjon og `udp_connect`; partil sending kallar ikkje `getpeername` per parti; ved mottaksadresse mismatch vert det avvist med `EISCONN`.

### Unix-domene-sokklar

Krev at `uds`-eigenskapen er slått på.

- `EpollDriver` implementerer `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`, med stotte for filsystemsti og abstrakte namn der fyrste byte er NUL.
- `uds_bind` ved `EADDRINUSE` undersøkjer fyrst stien; berre om stien enno er ein sokkelfil og ein gammal avslagoppføring vert slette og prøve att; aktive lyttarar og vanlege filar vert att i same stand.

### Filoperasjonar

Krev at `fs`-eigenskapen er slått på.

- `EpollFile` gjev `raw_fd`, `AsRawFd` og `Debug`. Etter stenging returnerer `raw_fd` `-1`.
- `EpollDriver` implementerer `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, og `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` støttar `O_DIRECT` og cache-stengje hint; posisjonsbasert lese/skrive brukar `pread` og `pwrite` utan å flytte delt filkurseur; `file_sync` med `SyncMode::Data` og `Barrier` går gjennom `fdatasync`, `Full` går gjennom `fsync`.
- `EpollDriver` implementerer `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` og `fs_set_time`.

### Signal

Krev at `signal`-eigenskapen er slått på.

- `EpollDriver` implementerer `SignalDriver`; `Cap::signal` er `POSIX_SUPPORTED`, og gjev `signal_open`, `signal_next` og `signal_close`; signalhandtak er `hio_linux_sys::signal::LinuxSignal`, og deler same prosessnivå signalregistrering og prosessor med `io_uring`-bakenden.
- Etableringstilstand er pakked i drivaren; `signal_open` set til sann, `signal_close` og stenging av slinga oppdaterer med sanne tilstand; rundar utan lyttar lantar ikkje signaltilstand.

### Krossplattform bygg

Under ikkje-Linux-smål er crate-hovudet tomt; drivar, nettverk, fil og signaltypar finst ikkje. Overlagsverksbu kan difor fullføra krossplattform kompiler og kontroller i macOS, Windows mbl.a. miljø.
