[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Linux-Backend für hio-Runtimes, direkt auf der rohen Kernel-Schnittstelle von `io_uring` aufbauend; stellt einem Single-Core-Ausführungslauf Topologieerkennung, hybrides Wecken, fixierte Datei-Slots, TCP, Kernel-TLS, UDP-Batchverarbeitung und Segmentaggregation, Unix-Domain-Sockets sowie asynchrone Datei-Primitiven bereit.

Komplette Kernel-Anfragen halten Puffer- und Deskriptor-Zustände bis zum Rückgabepunkt; gewöhnliche Systemthreads gehören keinem Ring an. `hio_linux` fixiert Ring-Instanzen, in-Transit-Slots und Pufferpools an einem einzelnen Worker-Kern und teilt ausschließlich den Weck-Handle `LinuxWake` threadübergreifend; Weckungen werden bevorzugt über das gemeinsame atomare Wach-Flag gesetzt, Worker-Kerne desselben Prozesses können Fertigereignisse direkt über den Nachrichting einreichen.

## Kernmerkmale

- Kernel-Schnittstelle ohne zusätzliche Abstraktionsschicht: Submit-Queue-Einträge, Completion-Queue-Einträge und gemeinsame Ring-Header werden gemäß Kernel-ABI bytegenau abgebildet, per Compile-Time-Größen- und Offset-Assertionen validiert – ohne Drittanbieter-Wrapperbibliotheken.
- Progressives Feature-Verhandeln: Die Ring-Initialisierung stützt `EINVAL`-Flags je nach Kernelversion ab; Opcode-Erkennung und Ring-Deskriptor-Registrierung werden bestmöglich aktiviert und auf den generischen Pfad zurückgefallen, wenn die Funktion fehlt.
- Hybrides interkern-Wecken: `LinuxWake` hält das Wach-Flag, `eventfd` und den Zielring-Deskriptor; ist der Zielkern nicht im Sleep-Modus, wird kein Systemcall ausgelöst; zwischen Worker-Kernen wird bevorzugt über `IORING_OP_MSG_RING` ohne Handle zugestellt, gewöhnliche Threads fallen auf `eventfd` zurück.
- Asynchrone Abbrechung und Waisen-Recycling: `OpFuture` übergibt bei Verwerfung im in-Transit-Zustand das Puffer-Ownership an den Slot-Kontext und stellt eine asynchrone Abbrechung in die Warteschlange; erst nach der verzögerten Kernel-Rückgabe werden Puffer, Puffering-Blöcke oder neu empfangene Deskriptoren freigegeben.
- Einzelsubmit mit Wartezeit: Wake-up-Polling und gestufte Übermittlung gelangen über denselben `submit_and_wait(1, ...)`-Aufruf in den Kernel; die Warteiterung verursacht keinen zusätzlichen Systemaufruf mehr für die Übermittlung.
- Wiederverwendung von Zwischenspeichern: Kurzpfad-Öffnung und kleine Scatter-Gather-Operationen teilen sich den `ScratchPool` innerhalb des Treibers; Puffer und `iovec`-Tabellen werden über Runden hinweg wiederverwendet und bei Inaktivität nach dem Retention-Limit gedrosselt freigegeben.
- Einzelner Slot-Lookup: Abschlussereignisse nutzen einen einzigen `get_checked_mut`-Aufruf, um die Generation zu validieren und zugleich den Slot zu beziehen; bereits freigegebene oder abgelaufene Abschlüsse werden direkt verworfen, ohne erneute Tabellensuche.
- Synchrones Destruieren: `LinuxFile` und `LinuxSock` teilen einen Single-Core-`Rc<OwnedFd>`; in-flight-Operationen halten jeweils einen Klon. `Drop` gibt über den Standard-`file_drop` / `sock_drop` im aufrufenden Thread abbruch-sicher frei, ohne Tasks einzureihen.
- Konditionale Idle-Reklamation: `has_dirty_reclaim` wird nur auf true gesetzt, wenn der Slab wiederfreie Seiten enthält, ein Reklamationshook registriert wurde oder der Staging-Puffer das Retention-Limit überschreitet; die Busy-Wait-Schleife kann dadurch unendlich blockieren, ohne zu spinnen.
- Orthogonale Feature-Slices: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` werden jeweils unabhängig gate-compiliert; nicht-Linux-Ziele lassen sich weiterhin fehlerfrei kompilieren, wobei lediglich `LinuxError` exportiert wird.

## Feature-Gates

| Feature-Name           | Mitaktivierung                         | Neu hinzugefügte Funktionalität                                                                                                  |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Standard-Empty-Feature | Keine                                  | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                             |
| `net`                  | Keine                                  | Verdünnte fixierte Datei-Slot-Tabelle, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                             |
| `tcp`                  | `net`                                  | `TcpDriver`-Implementierung, puffering-verwalteter Empfang (inkl. `ENOBUFS`-Nachschub) und `SEND_ZC`-Zero-Copy-Write-Backoff     |
| `ktls`                 | Keine (erfordert gleichzeitiges `tcp`) | `SOL_TLS` / `TCP_ULP`-Schlüsselinstallation und `AsKtlsFd`                                                                       |
| `udp`                  | `net`                                  | `UdpDriver`-Implementierung, 64-Paket-Batch-Empfang/Sendung, GSO/GRO-Segmentaggregation und nicht blockierender Burst-Quick-Path |
| `uds`                  | `net`                                  | `UdsDriver`-Implementierung, `AF_UNIX`-Pfad- und Abstrakt-Socket-Async-Connect, -Empfang und -Sendung                            |
| `fs`                   | Keine                                  | `LinuxFile`, `FsDriver`-Read/Write an fester Position, `O_DIRECT`, `fsync`/`fdatasync`, Preallocation und Verzeichnisverwaltung  |

Sind `fs` und `tcp` gleichzeitig aktiviert, implementiert `LinuxDriver` zusätzlich `SendFileDriver` und realisiert per Pipe-Pool über `splice` einen Zero-Copy-Transfer von Datei zu Socket.

## Dateistruktur

- `src/lib.rs`: Modulorganisation, Feature-Gates und öffentliche Exporte an der Crate-Wurzel.
- `src/error.rs`: `LinuxError` und die Konvertierung nach `io::Error`.
- `src/topo.rs`: Topologie-Auflösung von `LinuxTopo` (unter Berücksichtigung von cgroup/cpuset-Quoten) und `LinuxClock`.
- `src/uring/abi.rs`: `io_uring`-Kernel-Strukturen, Konstanten, `op_code` und Systemcall-Wrapper.
- `src/uring/ring.rs`: Ring-Speicherabbildung, Fortschritt von Submit- und Completion-Cursors.
- `src/uring/mod.rs`: Ereignislauf-Implementierung von `LinuxPlatform` und `LinuxDriver`.
- `src/wake.rs`: Atomares Wach-Flag, `eventfd`- und Nachrichting-Weckung, Implementierung von `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture`-Abbrechungs- und Recycling-Zustandsmaschine sowie Timeout-Primitiven.
- `src/net.rs`: Verdünnte fixierte Datei-Slots, `LinuxSock`, `UnboundSock`, `LinuxBufPool` und `NetDriver`.
- `src/bufring.rs`: Kernel-registrierter Puffering `PbufRing` und Slot-Recycling.
- `src/tcp.rs`: `TcpDriver`, Vektor-Sendung/-Empfang und `MSG_FASTOPEN`-Connect.
- `src/tcp_zc.rs`: Verwalteter Empfang, Puffering-`ENOBUFS`-Selbstheilung und `SEND_ZC`-Zero-Copy-Sendung.
- `src/ktls.rs`: `SOL_TLS`-Schlüssel-Strukturen und `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO-Steuerdaten-Encode/Decode und automatischer Fallback bei nicht verfügbaren Kernels.
- `src/uds.rs`: `UdsDriver` und Waisen-Verbindungs-Empfangsdeskriptor-Recycling.
- `src/fs.rs`: `LinuxFile` und `FsDriver` – kompletter Satz asynchroner Datei-, Verzeichnis- und Synchronisations-Primitiven.
- `src/splice.rs`: Pipe-Pool-Verwaltung und `SendFileDriver`.
- `examples/wake_cancel.rs`: Demo für threadübergreifendes Wecken, asynchronen No-Op und Timeout-basierte Puffer-Rückgabe.

## Nutzung und Schnittstellen

Das folgende vollständig lauffähige Beispiel entspricht `examples/wake_cancel.rs`:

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

### Basis-Treiber und interkern-Wecken

- `LinuxPlatform` implementiert `Platform` und erstellt über `new_driver` ein an den aktuellen Thread gebundenes `Rc<LinuxDriver>` sowie ein threadübergreifend übertragbares `LinuxWake`.
- `LinuxDriver` implementiert `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) und stellt `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` sowie Zustands-Beobachtungs-Methoden (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) bereit.
- `LinuxWake` implementiert `RemoteWake`; `wake` ist für gewöhnliche Threads vorgesehen, `wake_from_core` bevorzugt die direkte Nachrichting-Zustellung, wenn der aufrufende Thread den Treiber hält.
- `op_code` exportiert die von internen Probes genutzten `io_uring`-Opcode-Konstanten.

### Topologieerkennung und Uhr

- `LinuxTopo` implementiert `Topology`, liest System-CPU, NUMA-Knoten, Hyperthreading-Gruppen und cpuset/cgroup-Beschränkungen aus und bietet Kern-Affinitätsbindung.
- `LinuxClock` implementiert `Clock`; `mono_now_ns` liefert einen monotonen Nanosekunden-Zeitstempel zurück.
- `platform::IS_NATIVE` gibt an, ob der aktuelle Build für die Linux-Plattform bestimmt ist.

### Generische Sockets und fixierte Dateitabelle

Erfordert das Aktivieren des `net`-Features.

- `UnboundSock` kapselt einen nicht an einen konkreten `io_uring`-Ring gebundenen unterliegenden Socket-Deskriptor (implementiert `AsRawFd` und `AsFd`, `domain` / `sock_type` zum Ablesen von Protokollfamilie und Typ) und kann per `sock_adopt` auf den Zielkern migriert werden.
- `LinuxSock` führt einen optionalen fixierten Datei-Slot-Index ein (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); bei Ownership-Abriss wird der Slot automatisch abgemeldet und der Deskriptor geschlossen.
- `LinuxBufPool` und `LinuxManagedBuf` stellen seitenbasiert per Arena verwaltete Empfangspuffer bereit; unterstützt die Registrierung im Kernel-Puffering (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementiert `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, Standard-`sock_drop`) und stellt Beobachtungs- sowie Polling-Schnittstellen für die fixe Dateitabelle bereit (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP-Transfer und Kernel-Verschlüsselung

- Nach Aktivierung des `tcp`-Features implementiert `LinuxDriver` `TcpDriver` und deckt ab: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO-Connect-Unterstützung), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` sowie `tcp_shutdown`.
- Sind `tcp` und `ktls` gleichzeitig aktiviert, werden `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*`-Konstanten und die `TlsCryptoInfo`-Strukturserie exportiert; `LinuxSock` stellt eine nutzbare `AsKtlsFd`-Implementierung bereit, um Senden-/Empfangsschlüssel in den Kernel einzuspielen.

### UDP-Batchverarbeitung und Segmentaggregation

Erfordert das Aktivieren des `udp`-Features.

- `LinuxDriver` implementiert `UdpDriver`, einschließlich synchroner Konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchroner Einzelpaket- und Batch-Empfang/Sendung (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) sowie nicht blockierender Quick-Paths (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Die Batch-Obergrenze beträgt 64 Datagramme; die GSO-Einzelpaket-Nutzlast-Obergrenze konvergiert je Protokollfamilie auf 65507 Byte für IPv4 bzw. 65487 Byte für natives IPv6 (bei Fehlschlagen oder Downgrading des `gso_max_seg`-Probes wird 1 zurückgegeben); wird `UDP_SEGMENT` vom Kernel nicht unterstützt oder tritt ein Überlauf-Fehler auf, werden Pakete automatisch aufgeteilt oder der `sendmmsg`-Pfad gewählt.

### Unix-Domain-Sockets

Erfordert das Aktivieren des `uds`-Features.

- `LinuxDriver` implementiert `UdsDriver` und stellt `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` sowie `uds_shutdown` bereit; unterstützt Sockets in Pfad- und Abstrakt-Namespaces.

### Dateioperationen und Zero-Copy-Sendung

- Nach Aktivierung des `fs`-Features werden `LinuxFile` (`raw_fd` und `AsRawFd`) exportiert; `LinuxDriver` implementiert `FsDriver` und stellt eine `direct_supported`-Ermittlung, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` und `SyncMode::Barrier` nutzen `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, Standard-`file_drop` sowie `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` bereit.
- Sind `fs` und `tcp` gleichzeitig aktiviert, implementiert `LinuxDriver` `SendFileDriver::send_file_raw`, cached kerninterne Paarfipes und transportiert per `splice` asynchron Dateibereiche auf Streaming-Sockets.

### Nicht-Linux-Cross-Builds

Unter nicht-Linux-Zielen werden keine Treiber-, Netzwerk- oder Dateitypen exportiert; lediglich `LinuxError` und `From<LinuxError> for io::Error` bleiben erhalten, sodass obere Workspaces unter macOS, Windows usw. fehlerfrei cross-plattform-kompiliert und geprüft werden können.
