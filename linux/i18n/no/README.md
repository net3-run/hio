[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio-runtidens Linux-backend, implementert direkte over `io_uring`-rå kjernegrunnleggingsgrensesnitt, som gir topologiutforsking, hybrid oppvåkning, faste fil-slotter, TCP, kjerne-TLS, UDP-brosingering og segmentaggregering, Unix-domnesokler og fil-asynkrone primitive til kjerneløkket for en enkelt kjern.

Fullførte kjernegrunnleggings-behandling holder buffere og beskrivningsstatus inntil retur, mens vanlige systemtråder ikke tilhører noen ring. `hio_linux` fikser ringens instanser, aktive slotter og bufferpools til en enkelt arbeidskjern, og deler kun oppvåkningshåndteringen `LinuxWake` tvers over tråder; oppvåkning foregår prioritert via felles atomar våkenhetsflagg, og arbeidskjerner i samme prosess kan direkte levere fullføringshendelser via meldingsringen.

## Kjerneegenskaper

- Null-innkapsling av kjernegrunnleggingsgrensesnitt: inngangsrekkeposter, utførelsesrekkeposter og felles ringhode er byte-for-byte kartlagt etter kjerne-ABI, validert ved kompileringstids størrelse- og offset-assertjoner, uten tredjeparts-innkapslingsbibliotek.
- Gradvis funksjonsforhandling: ringinitiering trekker tilbake `EINVAL`-flagg etter kjernens versjonsstøtte, operaskode-detektering og ringbeskriverregistrering aktiveres på best tilgjengelige nivå og faller tilbake til den generelle stien ved manglende støtte.
- Hybrid tværkjern-oppvåkning: `LinuxWake` inneholder våkenhetsflagg, `eventfd` og mottakers ringbeskriver; når mottakerkjernen ikke er i dvale utløses ingen systemsjikkal, tværarbeidskjern-oppvåkning foregår prioritert via `IORING_OP_MSG_RING` nullhåndter-levering, vanlige tråder faller tilbake til `eventfd`.
- Asynkron avbrytelse og foreldreløs gjenvinning: `OpFuture` overdrar bufferopphav til slottekstrakt og legger inn asynkron avbrytelse i kø når en aktiv tilstand forkastes, deretter frigjøres buffere, buffer-ringlån eller ny mottatt beskriver etter kjernens forsinkede retur.
- Énkel innsending og vent: oppvåkspolling og bufferede innsendinger går inn i kjernen via samme `submit_and_wait(1, ...)`, slik at venterunden ikke lenger må betale et ekstra systemkall for innsendingen.
- Gjenbruk av midlertidige buffere: Korte stisoppgivelser og små spred-samle-operasjoner deler `ScratchPool` i driveren, stibuffer og `iovec`-tabeller gjenbrukes mellom runder, og gjenvinnes tråkkontrollert når ledig, inntil beholdningsgrensen.
- Énkel sporeoppslag: Fullføringshendelser bruker én `get_checked_mut` for samtidig å validere generasjon og hente sporet; frigitte eller utgåtte fullføringer forkastes direkte uten gjentatt tabellslags.
- Synkron frigjøring: `LinuxFile` og `LinuxSock` deler en enkelkjernet `Rc<OwnedFd>`, hver pågående operasjon holder en klon; `Drop` frigjør via standard `file_drop` / `sock_drop` avbrytningssikkert på kallertråden, uten å stille opp oppgaver i køen.
- Betinget lediggjenvinning: `has_dirty_reclaim` settes kun til sann når slaben har gjenvinnbare sider, en gjenvinningshakk er registrert, eller den midlertidige bufferen overskrider beholdningsgrensen, slik at ledigsløyka kan blokkere uende langt uten å spenke.
- Ortogonale funksjonsseksjoner: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` er hver uavhengig kompilasjonsportert; ikke-Linux-mål kan fortsatt kompileres korrekt, med kun `LinuxError` eksportert.

## Funksjonsportering

| Funksjonsnavn         | Medaktivering                 | Nye funksjoner                                                                                                               |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Standard tom funksjon | Ingen                         | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                         |
| `net`                 | Ingen                         | Sparsomt faset fil-slott-tabell, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                               |
| `tcp`                 | `net`                         | `TcpDriver`-implementering, buffer-ringdrevet mottak (inkl. `ENOBUFS`-tilpasning) og `SEND_ZC` nullkopieringskriv-fallback   |
| `ktls`                | Ingen (krever samtidig `tcp`) | `SOL_TLS` / `TCP_ULP` nøkkeltidtaking og `AsKtlsFd`                                                                          |
| `udp`                 | `net`                         | `UdpDriver`-implementering, 64 pakker batch mottak/utsendelse, GSO/GRO segmentaggregering og ikke-blokkerende burst snarvei  |
| `uds`                 | `net`                         | `UdsDriver`-implementering, `AF_UNIX` stier og abstrakte sokler asynkron oppkobling/mottak                                   |
| `fs`                  | Ingen                         | `LinuxFile`, `FsDriver` fastplassert les/skriv, `O_DIRECT`, `fsync`/`fdatasync`, fortilgangsklæring og katalogadministrasjon |

Når både `fs` og `tcp` er aktivert, implementerer `LinuxDriver` i tillegg `SendFileDriver`, og fullfører nullkopierings-overføring fra fil til sokkel via pipepool med `splice`.

## Filsammensetning

- `src/lib.rs`: modulorganisasjon, funksjonsportering og crate-rot offentlige eksporter.
- `src/error.rs`: `LinuxError` og konvertering til `io::Error`.
- `src/topo.rs`: `LinuxTopo` topologioppnøtning (etter cgroup/cpuset kvoter) og `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` kjernestrukturer, konstanter, `op_code` og systemsjikkal-innkapsling.
- `src/uring/ring.rs`: ringminnemann, innsending og fullføringsmarkør fremdrift.
- `src/uring/mod.rs`: `LinuxPlatform` og `LinuxDriver` hendelsesløkkeimplementering.
- `src/wake.rs`: atomar våkenhetsflagg, `eventfd` og meldingsrings oppvåkning implementasjon `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` avbrytelse/gjenvinning tilstandsmaskin og timeout primitive.
- `src/net.rs`: sparsomt faset fil-slott, `LinuxSock`, `UnboundSock`, `LinuxBufPool` og `NetDriver`.
- `src/bufring.rs`: kjerneregistrert buffer-ring `PbufRing` og slott gjenvinning.
- `src/tcp.rs`: `TcpDriver`, vektor mottak/utsendelse og `MSG_FASTOPEN` oppkobling.
- `src/tcp_zc.rs`: drevet mottak, buffer-ring `ENOBUFS` selvhelbredelse og `SEND_ZC` nullkopierings-sending.
- `src/ktls.rs`: `SOL_TLS` nøkkelstrukturer og `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO kontrollmelding koding/dekoding og automatisk fallback for utilgjengelige kjerner.
- `src/uds.rs`: `UdsDriver` og foreldreløs tilkoblings mottakbeskriver gjenvinning.
- `src/fs.rs`: `LinuxFile` og `FsDriver` komplett asynkrone fil, katalog og synkroniserings primitive.
- `src/splice.rs`: pipepool-administrasjon og `SendFileDriver`.
- `examples/wake_cancel.rs`: tværtråds oppvåkning, asynkron tomoperasjon og timeout buffer returnering demonstrasjon.

## Bruk og grensesnitt

Følgende fullt kjørbar tilsvarende er `examples/wake_cancel.rs`:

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

### Basisdriver og tværkjern oppvåkning

- `LinuxPlatform` implementerer `Platform`, og via `new_driver` oppretter en `Rc<LinuxDriver>` bundet til gjeldende tråd og en `LinuxWake` som kan overleses tvers over tråder.
- `LinuxDriver` implementerer `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), og tilbyr `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` samt tilstandsstøtte-metoder (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementerer `RemoteWake`, `wake` er for vanlige tråder, `wake_from_core` foregår prioritert via meldingsring direkte levering når kalletråden inneholder driveren.
- `op_code` eksponerer `io_uring` operaskode konstanter brukt av interne probe.

### Topologiutforsking og klokket

- `LinuxTopo` implementerer `Topology`, leser system-CPU, NUMA-noder, hypertråds grupper og cpuset/cgroup restriksjoner, og tilbyr kjernaffinitetsbinding.
- `LinuxClock` implementerer `Clock`, `mono_now_ns` returnerer monoton nanosekund tidsstempel.
- `platform::IS_NATIVE` indikerer om gjeldende byggeretning er for Linux-plattform.

### Generelle sokler og fast filtabell

Krever aktivert `net` funksjon.

- `UnboundSock` inkapsler underliggende sokkelbeskriver ikke bundet til en spesifikk `io_uring` ring (implementerer `AsRawFd` og `AsFd`, `domain` / `sock_type` for å se protokollfamilie og type), kan migreres til mottakerkjernen via `sock_adopt`.
- `LinuxSock` har valgfritt faset fil-slott indeks (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), ved eierskapsdestruksjon registreres slott automatisk og beskrivningen lukkes.
- `LinuxBufPool` og `LinuxManagedBuf` tilbyr sidearena-administrerte mottaksbuffere; støtter kjerneregistrert buffer-ring (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementerer `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, standard `sock_drop`), og tilbyr interfacere for observasjon av fast filtabell og polling (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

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

- Når `fs`-funksjonen er aktivert, eksporteres `LinuxFile` (`raw_fd` og `AsRawFd`); `LinuxDriver` implementerer `FsDriver` og tilbyr `direct_supported`-deteksjon, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` og `SyncMode::Barrier` går gjennom `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Når både `fs` og `tcp` er aktivert, implementerer `LinuxDriver` `SendFileDriver::send_file_raw`, caching av parvise pipe i kjernen, og bruker `splice` for asynkron transport av filområder til streamsokkel.

### Ikke-Linux kryssbygger

For ikke-Linux mål eksporteres ikke drivere, nettverks- eller filtyper, kun `LinuxError` og `From<LinuxError> for io::Error` beholdes, slik at øverste arbeidsområder kan fullføre tverrplattform-kompilasjon og sjekk i macOS, Windows og lignende miljøer.
