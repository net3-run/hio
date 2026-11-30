[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Linux-backend for hio-runtid, implementert direkte på det råe `io_uring`-kjernegrensesnittet, som gjev enkelkjernedørslingen topologidetektering, blanda vakking, faste fileslot, TCP, kjernet TLS, UDP-batching og segmentaggregering, Unix-domnesokklar og filasynkrone primitivar.

Fullførstypede kjernekrav haldt bufer og skildartilstand inntil dei kjem tilbake, medan vanlege systemtrådar ikkje høyrer til nokon ring. `hio_linux` festar ringeksensemplar, aktive slot og buffertanken til éin arbeidskjerne, og deler berre vekkjehandtelet `LinuxWake` mellom trådar; vakking prioriterer det delte atomære vakteflagget, og arbeidskjernar i same prosess kan direkte levere fullføringshendlingar via meldingsringen.

## Kjerneeigenskapar

- Utan innkapsla kjernegrensesnitt: innsendingsskogposter, fullføringskogposter og delte ringhodes blir bytemappa etter kjernens ABI og verifisert med kompileringsstørrelsar og offset-assertjonar, utan tredjeparts-innkapslingsbibliotek.
- Gradvis eigenskapsforhandling: ringeinitering trekker tilbake `EINVAL`-flagg etter kjernaversjonssupport; operatorkode-sonding og ringdeskriptorregistrering blir aktiverte på beste mogeleg måte og trekkjast tilbake til den generelle stien når dei manglar.
- Blanda vakking mellom kjernar: `LinuxWake` held vakteflagg, `eventfd` og målringdeskriptor; når målkjernen ikkje er i dvale, blir inga systemkall utløyst, mellom arbeidskjernar vert nullhandtlevering via `IORING_OP_MSG_RING` prioritert, og vanlege trådar fell tilbake til `eventfd`.
- Asynkron annullering og gjenvinning av foreldralause objekt: når `OpFuture` i aktiv tilstand blir forkasta, overleveres eigarskapen til bufer til slotkonteksten og asynkron annullering blir sett i køen; etter at kjernen seinare returnerer, blir bufer, bufferringlån eller nyopptatte skildarar frigjorde.
- Enkel sending-venting: oppvakningspolling og midlagra sending går inn i kjernen med same `submit_and_wait(1, ...)`, og venterunden kostar ikkje lenger eit ekstra systemkall for sendinga.
- Gjenbruk av midlærbuffar: kortveg-opening og små scatter-gather deler `ScratchPool` i drivaren, veggbuff og `iovec`-tabell gjenbrukast over rundane, og ved inaktivitet gjenvinnast trøgt med haldgrense som tak.
- Éin enkelt sledd-søk: fullføringshendingar brukar eitt `get_checked_mut` for å samstundes verifisere generasjon og hente sleddet; allereie frigitte eller utgåtte fullføringer kastast rett ut utan att-søk i tabellen.
- Synkron destruksjon: `LinuxFile` og `LinuxSock` deler ein kjernes `Rc<OwnedFd>`, aktive operasjonar hald kvar sine klonar; `Drop` via standard `file_drop` / `sock_drop` frigir avbrotssikkert i kallelstraaden utan å køberre oppgåver.
- Vilkårsstyrt inaktiv gjenvinning: `has_dirty_reclaim` verð sann berre når slab har gjenvinnbare sider, eit gjenvinningshøke er registrert, eller midlærbuffen overstig haldgrensen, slik at spenningssyklus kan blokkere i uendeleg tid utan å spenne.
- Ortogonale eigenskapsmodular: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` blir kvar for seg uavhengig kontrollera ved kompilerings tid; ikkje-Linux-mål kan framleis byggjast normalt, berre `LinuxError` blir eksportert.

## Eigenskapskontroll

| Eigenskapsnamn         | Aktiverer samstundes               | Ny funksjonalitet                                                                                                                    |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Standard tom eigenskap | Ingen                              | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                 |
| `net`                  | Ingen                              | Tynne faste fileslot-tabell, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                           |
| `tcp`                  | `net`                              | `TcpDriver`-implementering, bufferring-styrt mottak (inkludert `ENOBUFS`-tilfyll) og `SEND_ZC` nullkopi-skriving med tilbakeslag     |
| `ktls`                 | Ingen (krev `tcp` samstundes opna) | `SOL_TLS` / `TCP_ULP` nøkkelinnstilling og `AsKtlsFd`                                                                                |
| `udp`                  | `net`                              | `UdpDriver`-implementering, 64-pakke batchsend/-mottak, GSO/GRO-segmentaggregering og blokkeringsfri utbrots-hurtigsti               |
| `uds`                  | `net`                              | `UdsDriver`-implementering, `AF_UNIX`-stigar og abstrakte namnerom-sokklar med asynkron tilkobling og sending/mottak                 |
| `fs`                   | Ingen                              | `LinuxFile`, `FsDriver` med fastplasseringslesing/-skriving, `O_DIRECT`, `fsync`/`fdatasync`, forhandstildeling og kataloghandsaming |

Når både `fs` og `tcp` er opne, implementerer `LinuxDriver` i tillegg `SendFileDriver` og brukar røyrtanken til å utføre nullkopioverføring frå fil til sokkel via `splice`.

## Filstuktur

- `src/lib.rs`: modulorganisasjon, eigenskapskontroll og offentlege eksportar på crate-rotnivå.
- `src/error.rs`: `LinuxError` og konvertering til `io::Error`.
- `src/topo.rs`: `LinuxTopo`-topologianalysen (respekterar cgroup/cpuset-kvoter) og `LinuxClock`.
- `src/uring/abi.rs`: `io_uring`-kjernestrukturar, konstantar, `op_code` og systemkall-innkapsling.
- `src/uring/ring.rs`: ringminnemapping, innsending og fullføringsmarkørføring.
- `src/uring/mod.rs`: implementering av `LinuxPlatform` og `LinuxDriver`-hendlingsløopa.
- `src/wake.rs`: atomært vakteflagg, `eventfd` og meldingsring-vakking, implementeringa `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture`-annullering og gjenvinningstilstandsmaskin og tidstutprimitivar.
- `src/net.rs`: tynne faste fileslot, `LinuxSock`, `UnboundSock`, `LinuxBufPool` og `NetDriver`.
- `src/bufring.rs`: kjerneregistrert bufferring `PbufRing` og slottgjenvinning.
- `src/tcp.rs`: `TcpDriver`, vektorbasert sending/mottak og `MSG_FASTOPEN`-tilkobling.
- `src/tcp_zc.rs`: styrt pakkemottak, `ENOBUFS`-sjølvhelbreding av bufferring og `SEND_ZC` nullkopi-sending.
- `src/ktls.rs`: `SOL_TLS`-nøkkelsstruktur og `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO-kontrollmelding kodning/avkodning og automatisk tilbakeslag ved ikkje tilgjengeleg kjerne.
- `src/uds.rs`: `UdsDriver` og gjenvinning av skildarar for foreldralause tilkoblingsmottak.
- `src/fs.rs`: `LinuxFile` og `FsDriver` med fullsett asynkrone fil-, katalog- og synkroniseringsprimitivar.
- `src/splice.rs`: røyrtanken og `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstrasjon av tværtråds vakking, asynkron tomoperasjon og tidstut-buffergjengjeving.

## Bruk og grensesnitt

Følgjande fullstendig køyrbar demonstrasjon svarer til `examples/wake_cancel.rs`:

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

### Grunndriver og vakking mellom kjernar

- `LinuxPlatform` implementerer `Platform` og skaper via `new_driver` ein `Rc<LinuxDriver>` bunden til gjeldande tråd og ein `LinuxWake` som kan overførast mellom trådar.
- `LinuxDriver` implementerer `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) og gir `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` samt statusovervåkingsmetodar (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementerer `RemoteWake`; `wake` er tilgjengeleg for vanlege trådar, medan `wake_from_core` prioriterer direkte meldingsring-levering når den kallande tråden held på driveren.
- `op_code` gjev tilgjengelege konstantar for `io_uring`-operatorkodar som brukt i interne sonderingsfunksjonar.

### Topologidetektering og klokke

- `LinuxTopo` implementerer `Topology`, les systemet sine CPU-ar, NUMA-nodar, hyperthreading-grupper og cpuset/cgroup-restruksjonar og gir kjerne-affinitetbinding.
- `LinuxClock` implementerer `Clock`; `mono_now_ns` returnerer monotont nanosekundtidsstempel.
- `platform::IS_NATIVE` viser om gjeldande bygg er retta mot Linux-plattformen.

### Generelle sokklar og faste filtabellar

Krev at `net`-eigenskapen er opna.

- `UnboundSock` innkapslar underliggjande sokkelskildarar som ikkje er bundne til ein spesifikk `io_uring`-ring (implementerer `AsRawFd` og `AsFd`; `domain` / `sock_type` viser protokollfamili og type), og kan overførast til målkjernen via `sock_adopt`.
- `LinuxSock` har ein valfri fast fileslot-indeks (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); når eigarskapen går ut, blir slottet automatisk avregistrert og skildaren stengt.
- `LinuxBufPool` og `LinuxManagedBuf` gir mottaksbufer organiserte etter sidearena; support for kjerneregistrert bufferring (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementerer `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, standard `sock_drop`) og gir overvakting av fast filtabell og pollingsgrensflate (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP-overføring og kryptering i kjernen

- Når `tcp`-eigenskapen er opna, implementerer `LinuxDriver` `TcpDriver` som dekkjer `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (support for TFO-tilkobling), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- Når både `tcp` og `ktls` er opne, blir `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*`-konstantar og `TlsCryptoInfo`-strukturar eksporterte; `LinuxSock` gir ein brukbar `AsKtlsFd`-implementering for å injisere sendemottaksnøklar til kjernen.

### UDP-batching og segmentaggregering

Krev at `udp`-eigenskapen er opna.

- `LinuxDriver` implementerer `UdpDriver` med synkron konfigurasjon (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkron enkel- og batchsend/mottak (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) og blokkeringsfri hurtigsti (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Eit batch har øvra grense på 64 datagrams; GSO si enkeltbaspakkegrense konvergerer etter protokollfamili til 65 507 byte for IPv4 / 65 487 byte for native IPv6 (når `gso_max_seg`-sonden feilar eller nedgraderer, returnerer 1); når kjernen ikkje støttar `UDP_SEGMENT` eller gir overgrensefeil, blir dataen automatisk delt eller `sendmmsg`-stien vert brukt for sending.

### Unix-domnesokklar

Krev at `uds`-eigenskapen er opna.

- `LinuxDriver` implementerer `UdsDriver` med `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`; støttar stigar og abstrakte namnerom-sokklar.

### Filoperasjonar og nullkopioverføring

- Når `fs`-eigenskapen er slått på, eksporteres `LinuxFile` (`raw_fd` og `AsRawFd`), `LinuxDriver` implementerer `FsDriver` og gir `direct_supported`-detektering, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` og `SyncMode::Barrier` går via `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Når både `fs` og `tcp` er opne, implementerer `LinuxDriver` `SendFileDriver::send_file_raw`; paret røyr blir kassert i kjernen og filintervall blir asynkront flytta til stremsokklar via `splice`.

### Ikkje-Linux kryssbygg

Under ikkje-Linux-mål blir ikkje drivar-, nettverk- eller filetype eksporterte; berre `LinuxError` og `From<LinuxError> for io::Error` ver att, noko som tryggjer at overliggjande arbeidsområde kan fullførje plattformtvørs kompilerings- og sjekkprosesser i macOS, Windows og liknande miljø.
