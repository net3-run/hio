[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio-runtimeets Linux-bagdel, implementeret direkte baseret på `io_uring`s rå kerneinterface, der leverer topologiopdagelse, hybrid wake-up, faste filslot, TCP, kerne-TLS, UDP-parti- og segmentaggregering, Unix-domænesokler og filasync-primitiver til en enkeltkerne-kørselslør.

Færdiggørelsestype-kerneforespørgsler holder buffere og beskriverstatus indtil returnering, mens almindelige systemtråde ikke tilhører nogen ring. `hio_linux` fixerer ringinstanser, løbende slots og bufferpool på en enkelt arbejdskerne og deler kun wake-up-håndtaget `LinuxWake` tværs af tråde; wake-up foretrækker den delte atomare vågen-flag, og arbejdskerner i samme proces kan direkte levere færdiggørelsesbegivenheder via meldingsringen.

## Kerneverden

- Nul-encapsulerede kernegrænseflader: sendekø-entries, færdiggørelseskø-entries og delte ringehoveder kortlægges byte for byte efter kerne-ABI og verificeres af compile-time størrelse- og offset-assertioner, uden tredje parts wrapper-biblioteker.
- Gradvis funktionsforhandling: ringinitialisering trækker `EINVAL`-flag tilbage efter kerneversionssupportgrad; opkodedetektering og ringdeskriptorregistrering aktiveres i det omfang muligt med tilbagespilning til generel sti ved fravær.
- Hybrid tværkerne wake-up: `LinuxWake` holder vågen-flag, `eventfd` og målringdeskriptor; når målkerne ikke er i dvale udløses intet systemskald, tværs af arbejdskerner foretrækkes `IORING_OP_MSG_RING` nul-håndtagsaflevering, almindelige tråde trækker tilbage til `eventfd`.
- Asynkron annullering og orphan-genvindelse: `OpFuture` overdrager buffer-ejerrettigheder til slot-kontekst og rangerer asynkron annullering, når løbende status kastes; efter kerneforsinket returnering frigives buffer, buffer-ring udlånsblok eller ny modtagelsesdeskriptor.
- Samlet indsendelse og afventning: Polling af opvågninger og parkerede indsendelser følger med samme `submit_and_wait(1, ...)` ind i kernen, så venteomgangen ikke længere bruger et ekstra systemkald på indsendelsen.
- Genbrug af midlertidige buffere: Åbning af korte stier og små scatter/gather-operationer deler driverens `ScratchPool`; stibuffere og `iovec`-tabeller genbruges mellem omgange, og i inaktive perioder genindvindes de gradvist, så fastholdelsesgrænsen overholdes.
- Et enkelt slotopslag: Fuldførelseshændelser bruger ét `get_checked_mut`-kald til både at validere generationen og hente slotten; fuldførelser for frigivne eller forældede slots kasseres direkte uden yderligere tabelopslag.
- Synkron destruktion: `LinuxFile` og `LinuxSock` deler et enkelttrådet `Rc<OwnedFd>`, og hver igangværende operation har sin egen klon; `Drop` annullerer sikkert og frigiver via standardmetoderne `file_drop` / `sock_drop` på den kaldende tråd uden at sætte opgaver i kø.
- Betinget genindvinding i inaktive perioder: `has_dirty_reclaim` er kun sand, når slabben indeholder sider, der kan genindvindes, når der er registreret en genindvindingshook, eller når de midlertidige buffere overskrider fastholdelsesgrænsen; tomgangsløkken kan derfor blokere på ubestemt tid uden aktiv venten.
- Ortogonal funktions-snit: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` hver kompilere uafhængigt med porte; ikke-Linux mål kan stadig kompilere normalt med kun `LinuxError` eksporteret.

## Funktionsportering

| Funktionsnavn        | Sammenkoblet aktivering | Nye evner                                                                                                                                         |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Default tom funktion | Ingen                   | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                              |
| `net`                | Ingen                   | Sparsomme faste filslot-tabeller, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                   |
| `tcp`                | `net`                   | `TcpDriver`-implementation, buffer-ring forvaltet modtagelse (inkl. `ENOBUFS` genopfyldning) og `SEND_ZC` nul-kopieringsskrivning-tilbagespilning |
| `ktls`               | Ingen (kræver `tcp`)    | `SOL_TLS` / `TCP_ULP` nøgleinstallation og `AsKtlsFd`                                                                                             |
| `udp`                | `net`                   | `UdpDriver`-implementation, 64-pakket batch send/modtag, GSO/GRO segmentaggregering og ikke-blokerende burst-hurtigsti                            |
| `uds`                | `net`                   | `UdsDriver`-implementation, `AF_UNIX` stier og abstrakte navnerum-sokler asynkron forbindelse/send-modtag                                         |
| `fs`                 | Ingen                   | `LinuxFile`, `FsDriver` positionsspecifikt læs/skriv, `O_DIRECT`, `fsync`/`fdatasync`, forudalokation og katalogstyring                           |

Når både `fs` og `tcp` er aktiveret, implementerer `LinuxDriver` desuden `SendFileDriver` og fuldfører nul-kopieringsfil-til-sokel overføring via en pipepool ved hjælp af `splice`.

## Filsstruktur

- `src/lib.rs`: moduleorganisering, funktionsportering og publike eksport fra crate-roden.
- `src/error.rs`: `LinuxError` og konvertering til `io::Error`.
- `src/topo.rs`: `LinuxTopo` topologi-parsing (overholder cgroup/cpuset-kvoter) og `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` kerne-structs, konstanter, `op_code` og systemskald-wrapper.
- `src/uring/ring.rs`: ring hukommelsesmapping, submission og færdiggørelsesmarkør fremskridt.
- `src/uring/mod.rs`: `LinuxPlatform` og `LinuxDriver` begivenhedslør-implementation.
- `src/wake.rs`: atomar vågen-flag, `eventfd` og meldingsring wake-up-implementation `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` annullering/genvindelse tilstandsmaskine og timeout-primitiver.
- `src/net.rs`: sparsomme faste filslot, `LinuxSock`, `UnboundSock`, `LinuxBufPool` og `NetDriver`.
- `src/bufring.rs`: kerne-registreret buffer-ring `PbufRing` og slot-genvindelse.
- `src/tcp.rs`: `TcpDriver`, vektor send/modtag og `MSG_FASTOPEN` forbindelse.
- `src/tcp_zc.rs`: forvaltet modtagelse, buffer-ring `ENOBUFS` selvheling og `SEND_ZC` nul-kopieringssending.
- `src/ktls.rs`: `SOL_TLS` nøgle-structs og `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO kontrolbesked-encodering/dækodning og automatisk tilbagespilning ved utilgængelig kerne.
- `src/uds.rs`: `UdsDriver` og orphan-forbindelsesmodtagelsesdeskriptor genvindelse.
- `src/fs.rs`: `LinuxFile` og `FsDriver` komplet sæt asynkron fil-, katalog- og synkroniseringsprimitiver.
- `src/splice.rs`: pipepool forvaltning og `SendFileDriver`.
- `examples/wake_cancel.rs`: tværtråds wake-up, asynkron no-op og timeout-buffer-aflevering demonstration.

## Brug og interface

Følgende komplet kørbart eksempel svarer til `examples/wake_cancel.rs`:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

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

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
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

### Grundlæggende driver og tværkerne wake-up

- `LinuxPlatform` implementerer `Platform` og opretter via `new_driver` en `Rc<LinuxDriver>` bundet til den aktuelle tråd samt et tværtråds-`LinuxWake`.
- `LinuxDriver` implementerer `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) og tilbyder desuden `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` samt metoder til at inspicere tilstanden (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementerer `RemoteWake`; `wake` er til almindelige tråde, mens `wake_from_core` foretrækker meldingsring-aflevering, når kaldetråden holder driveren.
- `op_code` eksponerer de `io_uring` operationkode-konstanter, der bruges af interne prober.

### Topologiopdagelse og ur

- `LinuxTopo` implementerer `Topology` og læser system-CPU'er, NUMA-noder, hypertrådsgrupper og cpuset/cgroup-begrænsninger samt tilbyder kerne-afhængighedsbinding.
- `LinuxClock` implementerer `Clock`; `mono_now_ns` returnerer monoton nanosekunds-tidsstempel.
- `platform::IS_NATIVE` angiver om den aktuelle build er Linux-platform-rettet.

### Generelle sokler og faste filtabeller

Kræver `net`-funktion aktiveret.

- `UnboundSock` indkapsler underliggende sokeldeskriptor ikke bundet til en specifik `io_uring`-ring (implementerer `AsRawFd` og `AsFd`; `domain` / `sock_type` viser protokolfamilie og type) og kan migreres til målkerne via `sock_adopt`.
- `LinuxSock` har valgfri faste filslot-indices (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); slot afregistreres automatisk og deskriptor lukkes ved ejerskabsdestruktion.
- `LinuxBufPool` og `LinuxManagedBuf` tilbyder modtagelsesbuffere styret pr. sidearena; understøtter kerne-buffer-ring registrering (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementerer `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` og standardmetoden `sock_drop`) og tilbyder desuden observations- og pollinggrænseflader til den faste fildeskriptortabel (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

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

- Når featuren `fs` er aktiveret, eksporteres `LinuxFile` (`raw_fd` og `AsRawFd`), og `LinuxDriver` implementerer `FsDriver` med en `direct_supported`-test, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (både `SyncMode::Data` og `SyncMode::Barrier` bruger `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standardmetoden `file_drop` samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` og `fs_read_dir`.
- Når både `fs` og `tcp` er aktiveret, implementerer `LinuxDriver` `SendFileDriver::send_file_raw` og cacher parrede piper i kerne samt flytter asynkront filintervaller til streamende sokler via `splice`.

### Ikke-Linux kryds-build

På ikke-Linux mål eksporteres ikke driver-, netværks- og filtyper; kun `LinuxError` og `From<LinuxError> for io::Error` bevares, hvilket sikrer at øvre workspace kan gennemføre tværplatform-kompilering og tjek på macOS, Windows osv.
