[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

De Linux-backend van de hio-runtime, rechtstreeks geïmplementeerd op de ruwe `io_uring`-kernelinterface, levert aan de single-core-executielus topologiedetectie, hybride activering, vaste bestandsslots, TCP, kernel-TLS, UDP-batchverwerking en segmentaggregatie, Unix-domainsockets en asynchrone bestandsprimitieven.

Kernelaanvragen van het voltooingstype bewaken buffers en descriptortoestand tot het antwoord; gewone systeemthreads horen niet bij enige ring. `hio_linux` pindt ringinstanties, in-richting-slots en de bufferpool aan één workerkern en deelt alleen het activeringshandle `LinuxWake` over threads. Activering geeft voorkeur aan de gedeelde atoomwakevlag; workerkernen in hetzelfde proces kunnen voltooiingsgebeurtenissen rechtstreeks via de messagering bezorgen.

## Keren kenmerken

- Kerninterface zonder encapsulatie: submitqueue-items, completionqueue-items en gedeelde ringkoppen worden bytevoorbyte gemappt conform de kernel-ABI, geverifieerd door compileertijd-grootte- en offset-asserties, zonder derden-encapsulatiebibliotheek.
- Progressieve functiesonderhandeling: ringinitialisatie valt op `EINVAL`-vlaggen terug conform de kernelversie-ondersteuning; opcode-onderzoeken en ringdescriptorregistratie worden zo ver mogelijk ingeschakeld en bij ontbreken teruggevallen op de generieke route.
- Hybride cross-core-activering: `LinuxWake` bevat de wakevlag, `eventfd` en de doelringdescriptor; wanneer de doolkern niet slaapt, wordt geen systeemcall getriggerd. Cross-workerkern-activering geeft voorkeur aan `IORING_OP_MSG_RING`-nulhandle-bezorging, gewone threads vallen terug op `eventfd`.
- Asynchrone annulering en verlaten-item-herstel: wanneer `OpFuture` in de in-richting-toestand wordt losgelaten, wordt buffereigendom overgedragen naar de slotcontext en wordt asynchrone annulering ingekwalificeerd. Na de vertraagde kernelteruggang worden de buffer, het buffer-ring-leenblok of het nieuwe ontvangstdescriptor vrijgegeven.
- Enkele submit-wacht: wake-up-polling en staged submissions stappen via dezelfde `submit_and_wait(1, ...)` de kernel in; de wachtronde betaalt niet langer een extra systeemcall voor de submit.
- Herbruik van scratch-buffer: short-path open en kleine scatter-gather delen de `ScratchPool` van de driver; de padbuffer en `iovec`-tabel worden per ronde hergebruikt, en de herstel bij inactiviteit wordt gedauwd via de retentie-grens.
- Enkele slot-opzoeking: completion-events gebruiken één `get_checked_mut` om zowel de generatie te valideren als de slot te verwerven; vrijgegeven of verlopen completions worden rechtstreeks verworpen, zonder dubbele tabelopzoeking.
- Synchronede destructie: `LinuxFile` en `LinuxSock` delen een single-core `Rc<OwnedFd>`; in-flight operaties houden elk een kloon vast; `Drop` annuleert veilig in het aanroepende thread via de standaard `file_drop` / `sock_drop`, zonder taken in de wachtrij te plaatsen.
- Conditionele idle-terugwinning: `has_dirty_reclaim` wordt alleen true als de slab herstelbare pagina's bevat, een herstelhook geregistreerd is of de staged-buffer de retentie-grens overschrijdt; de idle-loop kan daardoor onbeperkt blokkeren zonder te spinnen.
- Orthogonale functie-slices: `net`, `tcp`, `udp`, `uds`, `fs` en `ktls` zijn elk onafhankelijk gating-gecompyleerd; niet-Linux-doelen compileren nog steeds correct, alleen `LinuxError` wordt geëxporteerd.

## Functiegating

| Functie                | Medegeactiveerd              | Nieuwe capaciteit                                                                                                           |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Standaard-lege functie | Geen                         | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                        |
| `net`                  | Geen                         | Sparse vaste bestandsslot-tabel, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                              |
| `tcp`                  | `net`                        | `TcpDriver`-implementatie, buffer-ring-beheerde ontvangst (incl. `ENOBUFS`-herstel) en `SEND_ZC` zero-copy-write terugval   |
| `ktls`                 | Geen (verlangt tevens `tcp`) | `SOL_TLS` / `TCP_ULP` sleutelinstallatie en `AsKtlsFd`                                                                      |
| `udp`                  | `net`                        | `UdpDriver`-implementatie, 64-pakket batch verzenden/ontvangen, GSO/GRO segmentaggregatie en niet-blokkerende burst-snelpad |
| `uds`                  | `net`                        | `UdsDriver`-implementatie, `AF_UNIX` paden en abstracte-socket asynchrone verbindingsopbouw en verzenden/ontvangen          |
| `fs`                   | Geen                         | `LinuxFile`, `FsDriver` positiewijze lezen/schrijven, `O_DIRECT`, `fsync`/`fdatasync`, voorafreservering en directorybeheer |

Wanneer zowel `fs` als `tcp` geactiveerd zijn, implementeert `LinuxDriver` additioneel `SendFileDriver` en gebruikt een pipe-pool om via `splice` zero-copy-overdracht van bestand naar socket te volbrengen.

## Bestandsindeling

- `src/lib.rs`: module-indeling, functiegating en publieke exporten op crate-root.
- `src/error.rs`: `LinuxError` en conversie naar `io::Error`.
- `src/topo.rs`: `LinuxTopo` topologie-onderzoeksing (volgt cgroup/cpuset quota's) en `LinuxClock`.
- `src/uring/abi.rs`: `io_uring`-kernelstructuren, constanten, `op_code` en systeemcall-encapsulatie.
- `src/uring/ring.rs`: ring-geheugenmapping, submit- en completie-cursortranslatie.
- `src/uring/mod.rs`: `LinuxPlatform` en `LinuxDriver` eventlusimplementatie.
- `src/wake.rs`: atoomwakevlag, `eventfd` en messagering-activeringsimplementatie `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` annulering/herstel-statemachine en timeout-primitieven.
- `src/net.rs`: sparse vaste bestandsslots, `LinuxSock`, `UnboundSock`, `LinuxBufPool` en `NetDriver`.
- `src/bufring.rs`: door de kernel geregistreerde buffer-ring `PbufRing` en slot-herstel.
- `src/tcp.rs`: `TcpDriver`, vector-verzenden/ontvangen en `MSG_FASTOPEN`-verbindingsopbouw.
- `src/tcp_zc.rs`: beheerde ontvangst, buffer-ring `ENOBUFS`-zelfherstel en `SEND_ZC` zero-copy-verzenden.
- `src/ktls.rs`: `SOL_TLS` sleutelstructuren en `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO controlebericht-encodering/decodering en automatische terugval bij niet-ondersteunde kernel.
- `src/uds.rs`: `UdsDriver` en verlaten-verbinding-ontvangstdescriptor-herstel.
- `src/fs.rs`: `LinuxFile` en `FsDriver` volledige asynchrone bestands-, directory- en synchronisatieprimitieven.
- `src/splice.rs`: pipe-pool-beheer en `SendFileDriver`.
- `examples/wake_cancel.rs`: cross-thread-activering, asynchrone no-op en timeout-bufferteruggave demonstratie.

## Gebruik en interface

Het volgende complete, draaibare voorbeeld komt overeen met `examples/wake_cancel.rs`:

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

### Basisdriver en cross-core-activering

- `LinuxPlatform` implementeert `Platform` en creeert via `new_driver` een aan de huidige thread gebonden `Rc<LinuxDriver>` en een cross-thread overdraagbare `LinuxWake`.
- `LinuxDriver` implementeert `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) en biedt `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` evenals methoden voor staatsobservatie (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementeert `RemoteWake`; `wake` is bestemd voor gewone threads, `wake_from_core` geeft voorkeur aan messering-richtbezorging wanneer het aanroepende thread de driver bezit.
- `op_code` exposeert de `io_uring`-opcodeconstanten die door interne sondes worden gebruikt.

### Topologiedetectie en klok

- `LinuxTopo` implementeert `Topology`, leest systeem-CPU's, NUMA-nodes, hyperthreading-groepen en cpuset/cgroup-beperkingen en biedt kernaffiniteitsbinding.
- `LinuxClock` implementeert `Clock`; `mono_now_ns` retourneert een monotone nanosecondetijdstempel.
- `platform::IS_NATIVE` geeft aan of de huidige build voor een Linux-platform bestemd is.

### Generieke sockets en vaste bestandstabel

Verlangt de `net`-functie te activeren.

- `UnboundSock` encapsuleert een onderliggende socketdescriptor die niet aan een specifieke `io_uring`-ring is gebonden (implementeert `AsRawFd` en `AsFd`; `domain` / `sock_type` om protocolfamilie en type te controleren), kan via `sock_adopt` naar de doolkern gemigreerd worden.
- `LinuxSock` heeft een optionele vaste bestandsslot-index (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) die bij eigendomsdestructie automatisch de slot ontkoppelt en de descriptor sluit.
- `LinuxBufPool` en `LinuxManagedBuf` bieden paginarena-beheerde ontvangstbuffers; ondersteunt kernel-buffer-ringregistratie (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementeert `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, de standaard `sock_drop`) en biedt een observatie- en polling-interface voor de vaste bestandslijst (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP-transmissie en kernel-encryptie

- Wanneer de `tcp`-functie is geactiveerd, implementeert `LinuxDriver` `TcpDriver`, dekkend `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (ondersteunt TFO-verbindingsopbouw), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown`.
- Wanneer zowel `tcp` als `ktls` geactiveerd zijn, worden `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` constanten en de `TlsCryptoInfo`-structuurreeks geëxporteerd; `LinuxSock` biedt een werkende `AsKtlsFd`-implementatie om verstuurt/receptie-sleutels naar de kernel in te spuiten.

### UDP-batchverwerking en segmentaggregatie

Verlangt de `udp`-functie te activeren.

- `LinuxDriver` implementeert `UdpDriver`, inclusief synchrone configuratie (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchrone een-pakket- en batch-verzenden/ontvangen (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) en niet-blokkerende snelpaden (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Het batchmaximum is 64 datagrams; de GSO een-pakket-betalingslimiet convergeert per protocolfamilie naar IPv4 65507 bytes / native IPv6 65487 bytes (`gso_max_seg`-sonde mislukt of degradeert, retourneert 1); wanneer de kernel `UDP_SEGMENT` niet ondersteunt of een overschrijdingsfout geeft, wordt automatisch gesplitst of omgeschakeld naar de `sendmmsg`-route voor verzending.

### Unix-domainsockets

Verlangt de `uds`-functie te activeren.

- `LinuxDriver` implementeert `UdsDriver`, biedt `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown`, met ondersteuning voor pad- en abstracte-namespace-sockets.

### Bestandsoperaties en zero-copy-verzending

- Met de `fs`-feature ingeschakeld worden `LinuxFile` (`raw_fd` en `AsRawFd`) geëxporteerd; `LinuxDriver` implementeert `FsDriver` en biedt `direct_supported`-detectie, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` en `SyncMode::Barrier` gebruiken `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, de standaard `file_drop`, alsook `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Wanneer zowel `fs` als `tcp` geactiveerd zijn, implementeert `LinuxDriver` `SendFileDriver::send_file_raw` en cacheert een per-kern gepaarde pipe om via `splice` asynchroon bestandsintervallen naar streaming-sockets te verplaatsen.

### Niet-Linux kruiscompile

Voor niet-Linux-doelen worden drivers, netwerk- en bestandstypen niet geëxporteerd; alleen `LinuxError` en `From<LinuxError> for io::Error` blijven behouden, zodat de bovenliggende workspace op macOS, Windows e.d. cross-platform compilatie en controles kan volbrengen.
