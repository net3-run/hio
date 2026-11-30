[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio-runtidets Linux-bakände, implementerat direkt utifrån `io_uring`s råa kärngränssnitt, som tillhandahåller topologiskanning, hybrid vakning, fasta filslott, TCP, kärn-TLS, UDP-batchning och segmentaggregatoring, Unix-domänsockar samt asynkrona filprimitiver för enkärnsexekutionsloopen.

Kärnanslitar av slutförandestyp håller kvar buffertar och beskrivningstillstånd fram till returmomentet, medan vanliga systemtrådar inte tillhör någon ring. `hio_linux` fixerar ringinstanser, pågående slott och buffertpool till en enda arbet kärna och delar endast vakningshandtaget `LinuxWake` över trådar; vakning går i första hand via en gemensam atomär vaketflagga, och arbetskärnor i samma process kan direkt leverera slutförandesten händelser via meddelanderingen.

## Kernfunktioner

- Okapslade kärngränssnitt: inlämningssköns poster, slutförandeskön poster och gemensamma ringhuvuden är byte för byte kartlagda enligt kärnans ABI och verifieras med dimensionerings- och offsetassertioner vid kompileringssteg, utan tredje parts kapslingsbibliotek.
- Progressiv funktionsförhandling: rings initialisering återfaller till `EINVAL`-flaggor baserat på kärnversiovens stödgrad, och operatorkodskanning samt ringbeskrivningsregistrering aktiveras i största möjliga utsträckning med återfall till den generella vägen vid saknade funktioner.
- Hybrid vakning över kärnor: `LinuxWake` håller vaketflagga, `eventfd` och målringens beskrivare; inget systemanrop utlöses när målkärnan inte sover, vakning mellan arbetskärnor går i första hand via `IORING_OP_MSG_RING`-nollhandtagsleverans, och vanliga trådar faller tillbaka till `eventfd`.
- Asynkron avbokning och återhämtning av föräldralösa objekt: `OpFuture` överlåter buffertägandet till slottskontexten och ställer en asynkron avbokning i kö när det pågående tillståndet kastas bort, varpå buffertar, lånade block ur bufferringen eller nyligen mottagna beskrivare släpps efter kärnans fördröjda retur.
- Ens submissionsvänt: Väckpollning och temporära submissions expedieras till kerneln via densamma `submit_and_wait(1, ...)`, och väntvärden utför inte längre ett ytterligare ssystemanrop för submission.
- Återanvändning av temporär buffert: Kortvägsöppning och små scatter-gather-operationer delar samma `ScratchPool` inom drivern, vägbufferr och `iovec`-tabeller återanvänds per väntvärd, och vid ledighet återvinns de med begränsad hastighet utifrån behållningsgränsen.
- Ens slotsökning: Slutförande händelser använder en enda `get_checked_mut` för att samtidigt validera generationsnummer och få slott; frigjorda eller föråldra slutförande händelser kasseras direkt utan att söka i tabellen igen.
- Synkron destruktion: `LinuxFile` och `LinuxSock` delar en gemensam `Rc<OwnedFd>`, där pågående operationer håller var sin klon; `Drop` friges på ett avbrytessäkert sätt i den anropande tråden via de default `file_drop` / `sock_drop`, utan att köa uppgifter.
- Konditionerad återvinning vid ledighet: `has_dirty_reclaim` ställs sann endast när slabas har återvinningsbara sidor, en återvinningshook är registrerad eller den temporära bufferten överskrider behållningsgränsen, vilket gör att den tomgående löpslingan kan blockera oändligt utan att spinna.
- Ortogonal funktionssegmentering: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` är var för sig oberoende gateade i kompilationen; icke-Linux-mål kan fortfarande kompileras normalt och exporterar endast `LinuxError`.

## Funktionsgating

| Funktionsnamn | Aktiverar även      | Nya funktioner                                                                                                                       |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Standardtom   | Inga                | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                 |
| `net`         | Inga                | Tunn fasta filslottstabell, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                            |
| `tcp`         | `net`               | `TcpDriver`-implementering, bufferringarstyrd mottagning (inkl. `ENOBUFS`-återkomplettering) och `SEND_ZC`-nollkopiskrivfall         |
| `ktls`        | Inga (kräver `tcp`) | `SOL_TLS` / `TCP_ULP`-nyckelinstallation och `AsKtlsFd`                                                                              |
| `udp`         | `net`               | `UdpDriver`-implementering, 64-pakets batch-sändning/mottagning, GSO/GRO-segmentaggregatoring samt icke-blokkerande utbrottsgenvägar |
| `uds`         | `net`               | `UdsDriver`-implementering, asynkron anslutning/sändning/mottagning via `AF_UNIX`-sökvägar och abstrakta sockar                      |
| `fs`          | Inga                | `LinuxFile`, `FsDriver` med positionerad läs/skriv, `O_DIRECT`, `fsync`/`fdatasync`, förreservering samt kataloghantering            |

När både `fs` och `tcp` är aktiverade implementerar `LinuxDriver` dessutom `SendFileDriver` och genomför nollkopi-överföring från fil till socka via `splice` med hjälp av en pipespool.

## Filsstruktur

- `src/lib.rs`: modulorganisation, funktionsgating och pubika exporteringar från crate-rötten.
- `src/error.rs`: `LinuxError` och omvandling till `io::Error`.
- `src/topo.rs`: `LinuxTopo` för topologianalys (i enlighet med cgroup/cpuset-kvoter) samt `LinuxClock`.
- `src/uring/abi.rs`: `io_uring`-kärnstruktur, konstanter, `op_code` och systemanropskapsling.
- `src/uring/ring.rs`: rings minnesmappning samt inlämnings- och slutförandekursorns framsteg.
- `src/uring/mod.rs`: `LinuxPlatform` och `LinuxDriver`-evenemangsloopimplementering.
- `src/wake.rs`: atomär vaketflagga, `eventfd` och meddelanderingsvakningsimplementeringen `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture`-avboknings- och återhämtningstillståndsmaskin samt tidsgränsprimitiver.
- `src/net.rs`: tunna fasta filslott, `LinuxSock`, `UnboundSock`, `LinuxBufPool` och `NetDriver`.
- `src/bufring.rs`: kärnaregistrerad bufferring `PbufRing` samt slottsäterhämtning.
- `src/tcp.rs`: `TcpDriver`, vektorbaserad sändning/mottagning samt `MSG_FASTOPEN`-anslutning.
- `src/tcp_zc.rs`: styrd mottagning, bufferringens `ENOBUFS`-självläkningsmekanism samt `SEND_ZC`-nollkopisändning.
- `src/ktls.rs`: `SOL_TLS`-nyckelstrukturer och `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO-styrningsmeddelandekodning/-avkodning samt automatiskt återfall på otillgängliga kärnor.
- `src/uds.rs`: `UdsDriver` och återhämtning av föräldralösa anslutningars mottagningsbeskrivare.
- `src/fs.rs`: `LinuxFile` och `FsDriver` med komplett uppsättning asynkrona fil-, katalog- och synkronisationsprimitiver.
- `src/splice.rs`: pipespoolhantering och `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstration av vakning över trådar, asynkrona noop-operationer samt buffertåterlämning vid tidsgräns.

## Användning och gränssnitt

Följande fullständigt körbart exempel motsvarar `examples/wake_cancel.rs`:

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

### Grundläggande drivrutin och vakning över kärnor

- `LinuxPlatform` implementerar `Platform` och skapar via `new_driver` en `Rc<LinuxDriver>` bunden till aktuell tråd samt en `LinuxWake` som kan överföras mellan trådar.
- `LinuxDriver` implementerar `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) och tillhandahåller `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` samt metod för statusobservering (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementerar `RemoteWake`, där `wake` är avsedd för vanliga trådar och `wake_from_core` i första hand använder direktleverans via meddelanderingen när anropstråden innehar drivrutinen.
- `op_code` exponerar `io_uring`-operatorkodskonstanter som används av interna probbar.

### Topologiskanning och klocka

- `LinuxTopo` implementerar `Topology`, läser systemets CPU:er, NUMA-noder, hyperthreadgrupper samt cpuset/cgroup-begränsningar och tillhandahåller kärnaffinitetsbinding.
- `LinuxClock` implementerar `Clock`, där `mono_now_ns` returnerar ett monotont nanosekundstidsstämpel.
- `platform::IS_NATIVE` indikerar om aktuell byggd version riktar sig mot Linux-plattformen.

### Allmänna sockar och fasta filtabellen

Kräver att funktionen `net` är aktiverad.

- `UnboundSock` kapslar en grundläggande socketbeskrivare som inte är bunden till en specifik `io_uring`-ring (implementerar `AsRawFd` och `AsFd`; `domain`/`sock_type` visar protokollfamilj och typ) och kan migreras till målkärnan via `sock_adopt`.
- `LinuxSock` bär ett valfritt fast filslottindex (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) och registrerar automatiskt ur slottet samt stänger beskrivaren vid ägandets avslagning.
- `LinuxBufPool` och `LinuxManagedBuf` tillhandahåller mottagningsbuffertar administrerade via sidaarenaer; stöder kärnaregistrering av bufferring (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementerar `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` samt standardimplementeringen av `sock_drop`) och tillhandahåller gränssnitt för inspektion av den fasta filtabellen och för pollning (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP-överföring och kärnchiffrering

- När funktionen `tcp` är aktiverad implementerar `LinuxDriver` `TcpDriver` och omfattar `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (stöder TFO-anslutning), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` samt `tcp_shutdown`.
- När både `tcp` och `ktls` är aktiverade exporteras `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*`-konstanter samt `TlsCryptoInfo`-strukturserien, och `LinuxSock` tillhandahåller en användbar `AsKtlsFd`-implementering för att injicera sänd- och mottagningsnycklar till kärnan.

### UDP-batchning och segmentaggregatoring

Kräver att funktionen `udp` är aktiverad.

- `LinuxDriver` implementerar `UdpDriver` och innehåller synkron konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkron enskild och batch-sändning/mottagning (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) samt icke-blokkerande genvägar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Maxbatchstorlek är 64 datagram. GSO:s maximala last per enskild paketering konvergerar till 65507 byte för IPv4 / 65487 byte för native IPv6 (efter att `gso_max_seg`-proppen misslyckats eller återskapats returneras 1); om kärnan inte stöder `UDP_SEGMENT` eller om storleksgränsfel uppstår utförs automatisk uppdelning eller omkoppling till `sendmmsg`-sändningsvägen.

### Unix-domänsockar

Kräver att funktionen `uds` är aktiverad.

- `LinuxDriver` implementerar `UdsDriver` och tillhandahåller `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` samt `uds_shutdown`, med stöd för sökvägs- och abstrakta namnrymdssockar.

### Filoperationer och nollkopi-sändning

- När funktionen `fs` är aktiverad exporteras `LinuxFile` (`raw_fd` och `AsRawFd`), och `LinuxDriver` implementerar `FsDriver`. Den tillhandahåller detektering via `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (där både `SyncMode::Data` och `SyncMode::Barrier` använder `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standardimplementeringen av `file_drop` samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` och `fs_read_dir`.
- När både `fs` och `tcp` är aktiverade implementerar `LinuxDriver` `SendFileDriver::send_file_raw` och cachar kärnnäsparade pipes samt asynkront flyttar filintervall till streamsocket via `splice`.

### Icke-Linux-krysskompiletering

För icke-Linux-mål exporteras inga drivrutin-, nät- eller filtyper; endast `LinuxError` och `From<LinuxError> for io::Error` bevaras, vilket säkerställer att överliggande arbetsområden kan slutföra plattformsovergripande kompilering och kontroller i miljöer som macOS, Windows m.fl.
