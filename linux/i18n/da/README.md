# hio_linux

hio-runtimeens Linux-bagende, som samtidig tilbyder en `io_uring`-baseret færdighedsorienteret eventløkke og en `epoll`-baseret klarhedsorienteret eventløkke, og leverer topologidetektering, tværgående trådvågning, faste filslotte, TCP, kerne-TLS, UDP-batch og segmentaggregering, Unix-domænesocket samt asynkrone filprimitiver til en enkeltkernekøreløkke.

Et release-artifact vælger automatisk bagende efter køremiljøet: nye kernel bruger `io_uring`, ældre kernel eller begrænsede containere falder tilbage til `epoll`. Begge løkker deler samme sæt af offentlige typer, `LinuxDriver` og alle handles er kompileringsperiode-enum'er for bagende, så protokollaget ikke behøver at kende den faktiske implementering.

Færdighedsbaserede kerneforespørgelser holder buffere og beskrivelsestilstand indtil returnering, og almindelige systemtråde tilhører ingen ring. `hio_linux` fastgør ringinstansen, in-flight slotte og bufferpool på en enkelt workerkerne, og deler kun vågningshandlet `LinuxWake` tværgående; vågning foregår primært via en delt atomar vågneflag, og workerkernen i samme proces kan levere færdighedshændelser direkte via beskedringen.

## Kerneverden

- Automatisk tilpasning til begge bagender: `LinuxBackend` skelner mellem automatisk, tvungen `io_uring` og tvungen `epoll`; automatisk tilstand gemmer detektionskonklusionen i en procesniveau tri-state cache (ukendt, tilgængelig, utilgængelig). Når ukendt, tjekkes først `io_uring_disabled`, derefter oprettes en ring faktisk; succes markeres som tilgængelig, evneafvisning markeres som utilgængelig; når tilgængelig, oprettes ringen direkte, hvis den forhindres under kørsel, markeres den som utilgængelig; når utilgængelig, bruges `epoll` direkte. Midlertidig resursmangel falder kun tilbage uden at ændre cachede.
- Fejl med det samme falder tilbage: når `io_uring_setup` returnerer `ENOSYS`, `EPERM`, `EACCES` eller `EINVAL`, markeres det som permanent utilgængeligt og skifter til `epoll`; systemer med `io_uring_disabled=2` detekteres ikke. Andre fejl end midlertidig resursmangel kastes op som de er uden caching.
- Handle tværs af bagender giver øjeblikkelig fejl: at give en `epoll`-løkkens socket eller fil til `io_uring`-driveren giver `InvalidInput`, uden at røre deskriptorer, der ikke tilhører den løkke.
- Nul-encapsulerede kernegrænseflader: sendekø-entries, færdiggørelseskø-entries og delte ringehoveder kortlægges byte for byte efter kerne-ABI og verificeres af compile-time størrelse- og offset-assertioner, uden tredje parts wrapper-biblioteker.
- Gradvis funktionsforhandling: ringinitialisering trækker `EINVAL`-flag tilbage efter kerneversionssupportgrad; opkodedetektering og ringdeskriptorregistrering aktiveres i det omfang muligt med tilbagespilning til generel sti ved fravær.
- Hybrid tværkerne wake-up: `LinuxWake` holder vågen-flag, `eventfd` og målringdeskriptor; når målkerne ikke er i dvale udløses intet systemskald, tværs af arbejdskerner foretrækkes `IORING_OP_MSG_RING` nul-håndtagsaflevering, almindelige tråde trækker tilbage til `eventfd`.
- Asynkron annullering og orphan-genvindelse: `OpFuture` overdrager buffer-ejerrettigheder til slot-kontekst og rangerer asynkron annullering, når løbende status kastes; efter kerneforsinket returnering frigives buffer, buffer-ring udlånsblok eller ny modtagelsesdeskriptor.
- Samlet indsendelse og afventning: Polling af opvågninger og parkerede indsendelser følger med samme `submit_and_wait(1, ...)` ind i kernen, så venteomgangen ikke længere bruger et ekstra systemkald på indsendelsen.
- Genbrug af midlertidige buffere: Åbning af korte stier og små scatter/gather-operationer deler driverens `ScratchPool`; stibuffere og `iovec`-tabeller genbruges mellem omgange, og i inaktive perioder genindvindes de gradvist, så fastholdelsesgrænsen overholdes.
- Et enkelt slotopslag: Fuldførelseshændelser bruger ét `get_checked_mut`-kald til både at validere generationen og hente slotten; fuldførelser for frigivne eller forældede slots kasseres direkte uden yderligere tabelopslag.
- Synkron destruktion: `LinuxFile` og `LinuxSock` deler et enkelttrådet `Rc<OwnedFd>`, og hver igangværende operation har sin egen klon; `Drop` annullerer sikkert og frigiver via standardmetoderne `file_drop` / `sock_drop` på den kaldende tråd uden at sætte opgaver i kø.
- Betinget genindvinding i inaktive perioder: `has_dirty_reclaim` er kun sand, når slabben indeholder sider, der kan genindvindes, når der er registreret en genindvindingshook, eller når de midlertidige buffere overskrider fastholdelsesgrænsen; tomgangsløkken kan derfor blokere på ubestemt tid uden aktiv venten.
- Ortogonale featureskiver: `uring`, `poll` samt `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` er hver for sig uafhængigt compile-gated; ikke-Linux-mål kompileres som tomme biblioteker, hvilket sikrer at øvre workspaces kan gennemføre tværplatformsjek.
- Hardware- og miljødetektering: `tune`-modulet læser `topology/core_type` og `cpu_capacity` for at skelne mellem Perf/Eff-kerner (ved fraværende fil eller ukendt værdi betragtes alle som Perf), følger processens cgroup v2 `cpu.max` (eller v1 `cpu,cpuacct`-mounts `cpu.cfs_quota_us`) forfædrekæde for at vurdere CPU-kvoter, og fra ACPI-platformtræg eller batteristatus for at vurdere lavforbrugstilstand; `profile_env` samler resultaterne til en `ProfileEnv`. `probe_eff_cpu_li` giver en effektivitetskerneliste i samme detektion, `confine_eff_cpu` begrænser blokerende worker til det sæt, `bind_local_numa` sætter `MPOL_PREFERRED` for den første tilladte kernes NUMA-node; kaldende med allerede fastgjort topologi bruger i stedet `bind_local_numa_node` til direkte at angive noden; når kerne ikke understøtter, mangler tilladelse eller node er uden for grænsen, returneres `false` uden fejl.
- Delte Linux-primitiver: topologi, ure, signalemotor, batch katalogscanning, procesafledning, delt hukommelse, filovervågning og kerne-TLS implementeres centralt i [hio_linux_sys](https://docs.rs/hio_linux_sys), og dette crate udfører kun kontraktbinding og geneksport.

## Funktionsportering

| Featurenavn | Aktiverer samlet | Ny funktion |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Default-features | `uring`, `poll` | Dobbeltbagende-valg |
| `uring` | Ingen | `io_uring` færdighedsorienteret løkke, rå ring opkode `op_code` |
| `poll` | `hio_epoll` | `epoll` klarhedsorienteret løkke |
| `net` | Ingen | Begge bagenders delte `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` faste filslottetabel |
| `tcp` | `net` | `TcpDriver`; `io_uring` bufferet ring for modtag (inkl. `ENOBUFS`-genopfyldning) og `SEND_ZC`, `epoll` klarhedsdriver for send/modtag |
| `ktls` | Ingen | `SOL_TLS` / `TCP_ULP` nøgleinstallation; ved samlet `tcp` implementerer `LinuxSock` `AsKtlsFd` |
| `udp` | `net` | `UdpDriver`, 64-pakker batch send/modtag og ikke-blokerende burst-hurtigsti; `io_uring` har også GSO/GRO segmentaggregering |
| `uds` | `net` | `UdsDriver`-implementering, `AF_UNIX` stier og abstrakte socket asynkrone opret/send-modtag |
| `fs` | Ingen | `LinuxFile`, `FsDriver` fastpunkts læs/skriv, `O_DIRECT`, `fsync`/`fdatasync`, forudallokering og kataloghåndtering |
| `signal` | Ingen | `SignalDriver`, `LinuxSignal`; begge bagender deler `sigaction`-handler og vågningsdeskriptorslotte |
| `shm` | Ingen | `ShmDriver` og `LinuxShm` |
| `proc` | Ingen | `ProcSpawnDriver`, `proc_spawn` og `proc_kill` |
| `tty` | Ingen | `TtyDriver` og `LinuxRawGuard` |
| `watch` | Ingen | `WatchDriver`, katalogovervågning, procesafslutningsafventning og rå deskriptorafventning |

Mindst `uring` eller `poll` kræves, ellers fejler Linux-måls kompilerings. Når `fs` og `tcp` aktiveres sammen, implementerer `LinuxDriver` yderligere `SendFileDriver`: `io_uring` bruger pipe-pool `splice`, `epoll` bruger `sendfile`.

## Filsstruktur

Dette crate bevarer kun bagendevælg og portable hændelseslag; de to eventløkkers implementeringer ligger i deres respektive bagendecrates.

- `src/lib.rs`: moduleorganisering, funktionsportering og publike eksport fra crate-roden.
- `src/tune.rs`: P/E kerntype og effektivitetskerneliste, cgroup CPU-kvote, lavforbrugstilstand og NUMA-lokalt binding detektering.
- `src/select/mod.rs`: `LinuxBackend`-vælg, engangsdetektering, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` og hver hændelses enums kontraktforwarding.
- `src/select/net.rs`: Begge bagenders delte `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, samt `LinuxSock`'s `AsKtlsFd` nøglebaseret installation.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Forwarder hver driverkontrakt til `io_uring` eller `epoll` efter nuværende bagende.
- Topologi, ure, signalemotor, batch katalogscanning, procesafledning, delt hukommelse, filovervågning og kerne-TLS implementeres i hio_linux_sys, crate-roden geneksporterer kun `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` og kTLS-grænseflade.
- `io_uring` færdighedsorienteret implementering (kerne ABI, ring, annullering, vågning, socket, bufferet ring og filprimitiver) ligger i [hio_uring](https://docs.rs/hio_uring).
- `epoll` klarhedsorienteret implementering ligger i [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: tværtråds wake-up, asynkron no-op og timeout-buffer-aflevering demonstration.

## Brug og interface

Følgende komplet kørbart eksempel svarer til `examples/wake_cancel.rs`:

```rust
//! Blandet vågning, asynkron no-op og timeoutbuffer-aflevering på en enkelt Linux eventløkke.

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

  /// Kør demonstration.
  pub fn run() -> io::Result<()> {
    // Rå no-op og timeout-slots eksisterer kun i færdighedsbaserede bagender.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Almindelige systemtråde holder ikke en ring, og kan derfor kun hæve hændelsessætning.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynkron no-op gennemføres via den samme løkke.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout holder buffere aktive, og ved udløb levereres de tilbage som de er.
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

### Bagendevælg

- `LinuxBackend::Auto` detekterer automatisk som standard: miljøvariabel `HIO_LINUX_BACKEND` har højeste forrang, derefter læses `/proc/sys/kernel/io_uring_disabled`, og til sidst valideres med en enkelt reel `io_uring_setup`; vellykket oprettet ring bruges direkte uden at oprette en ekstra detekteringsring.
- `HIO_LINUX_BACKEND` accepterer `auto`, `uring`, `io_uring`, `epoll` og `poll`, andre værdier returnerer `InvalidInput`.
- `LinuxDriver::with_backend` kan eksplicit tvinge bagende; forespørgsel af ikke-kompileret bagende returnerer `Unsupported`.
- `LinuxDriver::backend` returnerer det faktisk brugte `IoUring` eller `Epoll`.
- `LinuxPlatform::new_driver` er ækvivalent med `LinuxDriver::new`, bruger automatisk tilstand.

### Grundlæggende driver og tværkerne wake-up

- `LinuxPlatform` implementerer `Platform` og opretter via `new_driver` en `Rc<LinuxDriver>` bundet til den aktuelle tråd samt et tværtråds-`LinuxWake`.
- `LinuxDriver` implementerer `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) og tilbyder `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` samt tilstandsovervågningsmetoder (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). `epoll`-bagenden har ingen rå ringslots, disse overvågningsmetoder returnerer nul eller `false`, og submittmetoder returnerer `Unsupported`.
- `LinuxWake` implementerer `RemoteWake`, `wake` er til almindelige tråde, `wake_from_core` bruger beskedringens direkte levering når kaldtråden holder driveren og begge ender er `io_uring`, ellers falder tilbage til `eventfd`.
- `op_code` eksponerer de `io_uring` operationkode-konstanter, der bruges af interne prober.

### Topologiopdagelse og ur

- `LinuxTopo` implementerer `Topology` og læser system-CPU'er, NUMA-noder, hypertrådsgrupper og cpuset/cgroup-begrænsninger samt tilbyder kerne-afhængighedsbinding.
- `LinuxClock` implementerer `Clock`; `mono_now_ns` returnerer monoton nanosekunds-tidsstempel.
- `platform::IS_NATIVE` angiver om den aktuelle build er Linux-platform-rettet.

### Generelle sokler og faste filtabeller

Kræver `net`-funktion aktiveret.

- `UnboundSock` kapsler en endnu ikke bundet til en specifik eventløkke underliggende socket-deskriptor (implementerer `AsRawFd` og `AsFd`, `domain` / `sock_type` undersøger protokolfamilie og type), kan migreres til målkerne via `sock_adopt`.
- `LinuxSock` består af `io_uring`- eller `epoll`-variant, tilbyder `raw_fd`, `domain`, `sock_type` og `detach_fd`; `io_uring`-varianten har også faste filslottes indeks `fixed_idx`, der ved eigenhedsafslutning automatisk afregistrerer slotten og lukker deskriptoren.
- `LinuxBufPool` og `LinuxManagedBuf` tilbyder sidebaseret arena-administrerede modtagebuffere, overvåger `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; `io_uring`-varianten har også `pbuf_active`, `enobuf_cnt` og direkte `alloc`, `epoll`-varianten lejer efter behov via kerne byte-hint.
- Begge bagender af `LinuxDriver` implementerer `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`); faste filtabelovervågning (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) returnerer nul under `epoll`.

### TCP-overførsel og kernekryptering

- Når `tcp`-funktion er aktiveret, implementerer `LinuxDriver` `TcpDriver` med `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO-forbindelsesunderstøttelse), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- Når både `tcp` og `ktls` er aktiveret, eksporteres `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` konstanter og `TlsCryptoInfo`-strukturserie; `LinuxSock` tilbyder en anvendelig `AsKtlsFd`-implementation til at injicere sende-/modtagenøgler i kerne.

### UDP-parti og segmentaggregering

Kræver `udp`-funktion aktiveret.

- `LinuxDriver` implementerer `UdpDriver` med synkron konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkron enkelt-pakke og parti send/modtag (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) samt ikke-blokerende hurtigsti (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Maksimal partistørrelse er 64 datagrammer; GSO-én-pakke payload-max konvergerer pr. protokolfamilie til IPv4 65507 byte / native IPv6 65487 byte (returnerer 1 når `gso_max_seg`-probe fejler eller nedgraderes); når kerne ikke understøtter `UDP_SEGMENT` eller der opstår fejl ved overskridelse, splittes automatisk eller skiftes til `sendmmsg`-sti.

### Unix-domænesokler

Kræver `uds`-funktion aktiveret.

- `LinuxDriver` implementerer `UdsDriver` med `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`; understøtter sti- og abstrakte navnerum-sokler.

### Filoperationer og nul-kopieringssending

- Når `fs`-feature er aktiveret, eksporteres `LinuxFile` (`raw_fd` og `AsRawFd`), `LinuxDriver` implementerer `FsDriver`, `Cap::direct_io` er sand, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (under `io_uring` går `SyncMode::Data` og `SyncMode::Barrier` via `IORING_FSYNC_DATASYNC`, under `epoll` svarer til `fdatasync`, `SyncMode::Full` går via `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Når `fs` og `tcp` aktiveres sammen, implementerer `LinuxDriver` `SendFileDriver::send_file_raw`: `io_uring` cacherer kernen indre parvis pipe og transporterer filområder asynkront til streamende socket via `splice`, `epoll` bruger i stedet `sendfile(2)` til at udføre den samme zero-copy-sending.
- `io_uring` understøtter faste buffere: `register_buf_li` registrerer `IORING_REGISTER_BUFFERS` med `IoSliceRaw`-liste, `file_read_fixed_at` og `file_write_fixed_at` bruger slottes indeks til `READ_FIXED` / `WRITE_FIXED`, undgåer side-låse-omkostningerne for hver overførsel; `unregister_buf_li` afregistrerer, og driver-afslutning afregistrerer også automatisk før lukning af ringen.
- `register_buf_li` er en `unsafe`-metode: i registreringsperioden skal bufferadresser og længde forblive gyldige, må ikke frigøres eller omallokeres. `epoll`-bagenden har ingen fast bufferetabel, registrering returnerer `Unsupported`, afregistrering er en no-op.

### Ikke-Linux kryds-build

Under ikke-Linux-mål eksporteres der ingen drivere, netværk eller filtyper, crate-kroppen er tom, hvilket sikrer at øvre workspaces kan gennemføre tværplatformskompile og -check på macOS, Windows osv.
