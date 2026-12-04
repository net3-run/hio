# hio_linux

Linux-bakken for hio-runtime. Tilbyr både en `io_uring`-fullføringsbasert eventløkke og en `epoll`-readybasert eventløkke, og gir enkeltkjerne-utføringssløyfen topologideteksjon, tråddvers oppvåkning, fikserte filslott, TCP, kjerne-TLS, UDP-batching og segmentagregasjon, Unix-domainsokler samt asynkrone filprimitiver.

En utgivelse velger automatisk backend basert på kjøringsmiljø: nyere kjerner bruker `io_uring`, eldre kjerner eller begrensede containere faller tilbake til `epoll`. Begge eventløkkene deler samme sett med offentlige typer; `LinuxDriver` og de enkelte handler er enumerasjoner av kompileringsfase-backend, slik at protokollagget ikke trenger å kjenne til faktisk implementasjon.

Fullføringsbaserte kjerneforespørsler holder i buffere og beskrivningsstatus inntil de returneres, mens vanlige systemtråder ikke tilhører noen ring. `hio_linux` fester ringens instans, aktive slott og bufferpool til en enkeltarbeidskjerne, og deler kun oppvåkningshandleren `LinuxWake` tråddvers. Oppvåkning foregår foretrukket via et delt atomt våkent flagg; arbeidskjerne i samme prosess kan levere fullføringshendelser direkte via meldingsringen.

## Kjerneegenskaper

- Automatisk dual-backend-tilpasning: `LinuxBackend` skiller mellom automatisk, tvungen `io_uring` og tvungen `epoll`. Automatisk modus lagrer deteksjonsresultatet i en prosessnivå tre-tilstands-cache (ukjent, tilgjengelig, utilgjengelig). Ved ukjent: først sjekkes `io_uring_disabled`, deretter bygges faktisk ring; vellykket registrering markerer tilgjengelig, evneavvisning markerer utilgjengelig. Ved tilgjengelig: ring bygges direkte; om deaktivert under kjøring endres til utilgjengelig. Ved utilgjengelig: går direkte til `epoll`. Midlertidig resursmangel faller tilbake uten å endre cache.
- Ved feil faller tilbake: når `io_uring_setup` returnerer `ENOSYS`, `EPERM`, `EACCES` eller `EINVAL` registreres det som permanent utilgjengelig og byttes til `epoll`. Systemer med `io_uring_disabled=2` utfører ikke deteksjon. Feil utover midlertidig mangel overføres opp uendret og cachees ikke.
- Handler gir øyeblikkelig feil ved backendkryss: å gi en socket eller fil fra en `epoll`-løkke til `io_uring`-driveren gir `InvalidInput` og berører ikke deskriptor som ikke tilhører den aktuelle løkken.
- Null-innkapsling av kjernegrunnleggingsgrensesnitt: inngangsrekkeposter, utførelsesrekkeposter og felles ringhode er byte-for-byte kartlagt etter kjerne-ABI, validert ved kompileringstids størrelse- og offset-assertjoner, uten tredjeparts-innkapslingsbibliotek.
- Gradvis funksjonsforhandling: ringinitiering trekker tilbake `EINVAL`-flagg etter kjernens versjonsstøtte, operaskode-detektering og ringbeskriverregistrering aktiveres på best tilgjengelige nivå og faller tilbake til den generelle stien ved manglende støtte.
- Hybrid tværkjern-oppvåkning: `LinuxWake` inneholder våkenhetsflagg, `eventfd` og mottakers ringbeskriver; når mottakerkjernen ikke er i dvale utløses ingen systemsjikkal, tværarbeidskjern-oppvåkning foregår prioritert via `IORING_OP_MSG_RING` nullhåndter-levering, vanlige tråder faller tilbake til `eventfd`.
- Asynkron avbrytelse og foreldreløs gjenvinning: `OpFuture` overdrar bufferopphav til slottekstrakt og legger inn asynkron avbrytelse i kø når en aktiv tilstand forkastes, deretter frigjøres buffere, buffer-ringlån eller ny mottatt beskriver etter kjernens forsinkede retur.
- Énkel innsending og vent: oppvåkspolling og bufferede innsendinger går inn i kjernen via samme `submit_and_wait(1, ...)`, slik at venterunden ikke lenger må betale et ekstra systemkall for innsendingen.
- Gjenbruk av midlertidige buffere: Korte stisoppgivelser og små spred-samle-operasjoner deler `ScratchPool` i driveren, stibuffer og `iovec`-tabeller gjenbrukes mellom runder, og gjenvinnes tråkkontrollert når ledig, inntil beholdningsgrensen.
- Énkel sporeoppslag: Fullføringshendelser bruker én `get_checked_mut` for samtidig å validere generasjon og hente sporet; frigitte eller utgåtte fullføringer forkastes direkte uten gjentatt tabellslags.
- Synkron frigjøring: `LinuxFile` og `LinuxSock` deler en enkelkjernet `Rc<OwnedFd>`, hver pågående operasjon holder en klon; `Drop` frigjør via standard `file_drop` / `sock_drop` avbrytningssikkert på kallertråden, uten å stille opp oppgaver i køen.
- Betinget lediggjenvinning: `has_dirty_reclaim` settes kun til sann når slaben har gjenvinnbare sider, en gjenvinningshakk er registrert, eller den midlertidige bufferen overskrider beholdningsgrensen, slik at ledigsløyka kan blokkere uende langt uten å spenke.
- Ortogonale funksjonskutt: `uring`, `poll` samt `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` kompileres hver for seg med uavhengig gatering; ikke-Linux-mål kompileres til tom library, slik at øverste workspace kan fullføre cross-plattform-sjekk.
- Maskinvare- og miljødeteksjon: `tune`-modulen leser `topology/core_type` og `cpu_capacity` for å skille mellom Perf/Eff-kjerner (mangler fil eller ukjent verdi: alle behandles som Perf), avgjør CPU-kvotter langs stamrekken i prosessens cgroup v2 `cpu.max` (eller v1 `cpu,cpuacct`-monteringens `cpu.cfs_quota_us`), og bestemmer lavestrømmodus fra ACPI-plattformtrinnet eller batteritilstand; `profile_env` pakker resultatene inn i `ProfileEnv`. `probe_eff_cpu_li` gir en liste over energieffektive kjerner i samme deteksjonspass, `confine_eff_cpu` begrenser blokkerende worker til denne mengden, `bind_local_numa` setter `MPOL_PREFERRED` for den tillatte første kjerneens NUMA-node; kaller som allerede holder topologi bruker i stedet `bind_local_numa_node` til å spesifisere node direkte; returnerer `false` (ikke feil) ved kjernesupportedmangel, utilstrekkelige rettigheter eller node utenfor område.
- Delte Linux-primitiver: topologi, klokke, signalmotor, batchkatalogskanning, prosessavledelse, delt minne, filvakt og kjerne-TLS implementeres sentralt i [hio_linux_sys](https://docs.rs/hio_linux_sys); denne crate-en gjør kun kontraktbinding og gjeneksport.

## Funksjonsportering

| Egenskapsnavn | Medfølgende aktivert | Nye funksjoner |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Standard | `uring`, `poll` | Begge backend velges |
| `uring` | Ingen | `io_uring` fullføringsbasert løkke, rå ring operasjonsskoder `op_code` |
| `poll` | `hio_epoll` | `epoll` readybasert løkke |
| `net` | Ingen | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` felles for begge backend; fiksert filslott-tabell for `io_uring` |
| `tcp` | `net` | `TcpDriver`; `io_uring` buffer-ring-styrket mottak (inkl. `ENOBUFS`-gjenoppfylling) og `SEND_ZC`, `epoll` readystyrt send/mottak |
| `ktls` | Ingen | `SOL_TLS` / `TCP_ULP` nøkkelinstallasjon; ved samtidig `tcp`-aktivering implementerer `LinuxSock` `AsKtlsFd` |
| `udp` | `net` | `UdpDriver`, 64-pakksending/mottaksbatch og ikke-blokkerende utbrudd-snarbane; `io_uring` i tillegg GSO/GRO-segmentagregasjon |
| `uds` | `net` | `UdsDriver`-implementasjon, `AF_UNIX`-stier og abstrakte sokler med asynkron opprettning/inn/ut |
| `fs` | Ingen | `LinuxFile`, `FsDriver` med posisjonsspesifikk lese/skrive, `O_DIRECT`, `fsync`/`fdatasync`, forutallokering og katalogadministrasjon |
| `signal` | Ingen | `SignalDriver`, `LinuxSignal`; `sigaction`-håndterer og våkendesktor-slott felles for begge backend |
| `shm` | Ingen | `ShmDriver` og `LinuxShm` |
| `proc` | Ingen | `ProcSpawnDriver`, `proc_spawn` og `proc_kill` |
| `tty` | Ingen | `TtyDriver` og `LinuxRawGuard` |
| `watch` | Ingen | `WatchDriver`, katalogovervåking, prosessavsluttingsventing og rå deskriptorvakt |

Minst én av `uring` eller `poll` må være aktivert, ellers mislykkes Linux-målkompileringen. Ved samtidig aktivering av `fs` og `tcp` implementerer `LinuxDriver` i tillegg `SendFileDriver`: `io_uring` bruker pipepool `splice`, `epoll` bruker `sendfile`.

## Filsammensetning

Denne crate-en beholder kun backendvalg og portabel handler-lag; implementasjonene av de to eventløkkene ligger i sine respektive backend-crate.

- `src/lib.rs`: modulorganisasjon, funksjonsportering og crate-rot offentlige eksporter.
- `src/tune.rs`: P/E-kjernetyper og energieffektive kjerneliste, cgroup CPU-kvotter, lavstrømstilstand og NUMA-lokal binding deteksjon.
- `src/select/mod.rs`: `LinuxBackend`-valg, engangsdeteksjon, kontraktvideresending av `LinuxDriver` / `LinuxWake` / `LinuxPlatform` og de enkelte handler-enumerasjoner.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` felles for begge backend, samt `LinuxSock`-s `AsKtlsFd` nøkkelbasert installasjon.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: videresender de enkelte driverkontrakter til `io_uring` eller `epoll` basert på gjeldende backend.
- Topologi, klokke, signalmotor, batchkatalogskanning, prosessavledelse, delt minne, filvakt og kjerne-TLS implementeres av hio_linux_sys; crate-rot gjeneksporterer kun `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` og kTLS-grensesnitt.
- `io_uring`-fullføringsbasert implementasjon (kjerne-ABI, ring, avbrudd, oppvåkning, sokler, buffer-ring og filprimitiver) finnes i [hio_uring](https://docs.rs/hio_uring).
- `epoll`-readybasert implementasjon finnes i [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: tværtråds oppvåkning, asynkron tomoperasjon og timeout buffer returnering demonstrasjon.

## Bruk og grensesnitt

Følgende fullt kjørbar tilsvarende er `examples/wake_cancel.rs`:

```rust
//! Blandet oppvåkning, asynkron nulloperasjon og timeout-bufferreturnering på en enkelt Linux-eventløkke.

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

  /// Kjør demonstrasjon.
  pub fn run() -> io::Result<()> {
    // Rå nulloperasjon og timeout-slott finnes kun i fullføringsbackend.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Vanlige systemtråder holder ikke i ringen, og kan derfor bare øke hendelsesantallet.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynkron nulloperasjon fullføres via samme løkke.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout holder bufferen i live; den returneres uendret ved utløp.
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

### Backendvalg

- `LinuxBackend::Auto` utfører automatisk deteksjon som standard: miljøvariabelen `HIO_LINUX_BACKEND` har foretrekk, dernest leses `/proc/sys/kernel/io_uring_disabled`, og til slutt verifiseres med en ekte `io_uring_setup`; vellykket etablert ring settes i bruk direkte uten å lage ekstra deteksjonsring.
- `HIO_LINUX_BACKEND` godtar `auto`, `uring`, `io_uring`, `epoll` og `poll`; andre verdier returnerer `InvalidInput`.
- `LinuxDriver::with_backend` kan eksplicit tvunge backend; å be om backend som ikke er kompillt inn returnerer `Unsupported`.
- `LinuxDriver::backend` returnerer faktisk brukt `IoUring` eller `Epoll`.
- `LinuxPlatform::new_driver` er ekvivalent med `LinuxDriver::new` og bruker automatisk modus.

### Basisdriver og tværkjern oppvåkning

- `LinuxPlatform` implementerer `Platform`, og via `new_driver` oppretter en `Rc<LinuxDriver>` bundet til gjeldende tråd og en `LinuxWake` som kan overleses tvers over tråder.
- `LinuxDriver` implementerer `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) og tilbyr `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` samt tilstandsobservasjonsmetoder (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). `epoll`-backend har ingen rå ring-slott; disse observasjonsmetodene returnerer null eller `false`, og submissionsmetoder returnerer `Unsupported`.
- `LinuxWake` implementerer `RemoteWake`; `wake` er for vanlige tråder, mens `wake_from_core` foretrekker direkte meldingsring-levering når kallertråden holder i driveren og begge ender er `io_uring`, ellers faller tilbake til `eventfd`.
- `op_code` eksponerer `io_uring` operaskode konstanter brukt av interne probe.

### Topologiutforsking og klokket

- `LinuxTopo` implementerer `Topology`, leser system-CPU, NUMA-noder, hypertråds grupper og cpuset/cgroup restriksjoner, og tilbyr kjernaffinitetsbinding.
- `LinuxClock` implementerer `Clock`, `mono_now_ns` returnerer monoton nanosekund tidsstempel.
- `platform::IS_NATIVE` indikerer om gjeldende byggeretning er for Linux-plattform.

### Generelle sokler og fast filtabell

Krever aktivert `net` funksjon.

- `UnboundSock` kapsler en underliggende sokledeskriptor som ennå ikke er bundet til en bestemt eventløkke (implementerer `AsRawFd` og `AsFd`; `domain` / `sock_type` avdekker protokollfamilie og type) og kan migreres til mål kjerne via `sock_adopt`.
- `LinuxSock` består av `io_uring`- eller `epoll`-variant og tilbyr `raw_fd`, `domain`, `sock_type` og `detach_fd`; `io_uring`-varianten har i tillegg fiksert filslott-indeks `fixed_idx`, som ved eierskapsdekonstruksjon automatisk avregistrerer slottet og lukker deskriptoren.
- `LinuxBufPool` og `LinuxManagedBuf` tilbyr mottaksbuffere administrert pr. sidearena; observerer `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; `io_uring`-varianten har i tillegg `pbuf_active`, `enobuf_cnt` og direkte `alloc`, mens `epoll`-varianten leier via kjerne byte-hint på forespørsel.
- Begge `LinuxDriver`-backend implementerer `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, standard `sock_drop`); fiksert filtabell-observasjon (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) returnerer null under `epoll`.

### TCP-overføring og kjernekryptering

- Når `tcp`-funksjonen er aktivert, implementerer `LinuxDriver` `TcpDriver`, som omfatter `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (støtter TFO-oppkobling), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- Når både `tcp` og `ktls` er aktivert, eksporteres `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` konstanter og `TlsCryptoInfo` strukturserier, `LinuxSock` tilbyr bruk av `AsKtlsFd` for å injisere sendemottak-nøkler til kernen.

### UDP-brosingering og segmentaggregering

Krever aktivert `udp` funksjon.

- `LinuxDriver` implementerer `UdpDriver`, som inneholder synkron konfigurasjon (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkron enkel-pakke og batch mottak/utsendelse (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) og ikke-blokkerende snarvei (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Batch-grensen er 64 datagram, GSO enkel-pakke lastegren konvergerer til IPv4 65507 byte / native IPv6 65487 byte (etter `gso_max_seg` probe fiasko eller nedgradering returneres 1); når kernen ikke støtter `UDP_SEGMENT` eller overskridelse feil, deles automatisk eller skiftes til `sendmmsg`-stien for sending.

### Unix-domnesokler

Krever aktivert `uds` funksjon.

- `LinuxDriver` implementerer `UdsDriver`, som tilbyr `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`, med støtte for stier og abstrakte navnerom-sokler.

### Filoperasjoner og nullkopierings-sending

- Når `fs`-egenskapen er aktivert eksporteres `LinuxFile` (`raw_fd` og `AsRawFd`); `LinuxDriver` implementerer `FsDriver`: `Cap::direct_io` er sann, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (under `io_uring` går `SyncMode::Data` og `SyncMode::Barrier` via `IORING_FSYNC_DATASYNC`, under `epoll` tilsvarer `fdatasync`; `SyncMode::Full` går via `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Ved samtidig aktivering av `fs` og `tcp` implementerer `LinuxDriver` `SendFileDriver::send_file_raw`: `io_uring` buffrer parvise røyr innenfor kjernen og flytter asynkront filintervall til stream-sokler via `splice`; `epoll` bruker i stedet `sendfile(2)` for samme zero-copy-sending.
- `io_uring` støtter fikserte buffere: `register_buf_li` registrerer `IORING_REGISTER_BUFFERS` med en `IoSliceRaw`-liste; `file_read_fixed_at` og `file_write_fixed_at` går via slott-indeks `READ_FIXED` / `WRITE_FIXED`, noe som sparer side-sperringskostnad per overføring; `unregister_buf_li` avregistrerer, og driverdekonstruksjon avregistrerer også automatisk før ringen lukkes.
- `register_buf_li` er en `unsafe`-metode: bufferens adresse og lengde må forblide gyldige i registreringsperioden og kan ikke frigjøres eller tildeles på nytt. `epoll`-backend har ingen fiksert buffer-tabell; registrering returnerer `Unsupported` og avregistrering er en tomoperasjon.

### Ikke-Linux kryssbygger

For ikke-Linux-mål eksporteres ingen driver-, nett- eller filtyper; crate-kroppen er tom, slik at øverste workspace kan fullføre cross-plattform-kompilering og -sjekk i miljøer som macOS, Windows osv.
