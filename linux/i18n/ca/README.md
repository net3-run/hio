[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Backend de Linux del runtime de hio, implementat directament sobre la interfície de nucli crua d'`io_uring`, que proporciona al bucle d'execució monocore la detecció de topologia, l'activació híbrida, les ranures de fitxers fixos, TCP, TLS de nucli, el processament per lots i l'agregació de segments UDP, els connectes de domini Unix i les primitives asíncrones de fitxers.

Les sol·licituds de nucli de tipus complet mantenen els buffers i l'estat de la descripció fins que retornen, i les fils de sistema normals no pertanyen a cap anell. `hio_linux` fixa les instàncies d'anell, les ranures en trànsit i el pool de buffers a un sol nucli de treball, i només comparteix entre fils el manipul d'activació `LinuxWake`; l'activació prioritza la bandera atòmica d'estat despert compartida, i els nuclis de treball del mateix procés poden lliurar esdeveniments de completació directament a través de l'anell de missatges.

## Característiques principals

- Interfície de nucli sense embolcall: les entrades de la cua d'enviament, les entrades de la cua de completació i la capçalera compartida de l'anell es mapegen byte a byte segons l'ABI del nucli, i es validen amb assercions de mida i desplaçament en temps de compilació, sense cap biblioteca d'embolcall de tercers.
- Negociació progressiva de característiques: la inicialització de l'anell relliga les banderes `EINVAL` segons el grau de suport de la versió del nucli; la detecció d'operadors i el registre de descriptors d'anell s'activen al màxim possible i es retrocedeix a la via genèrica quan no estiguin disponibles.
- Activació híbrida entre nuclis: `LinuxWake` conté la bandera d'estat despert, `eventfd` i el descriptor de l'anell objectiu; si el nucli objectiu no està en repòs, no es dispara cap crida al sistema; entre nuclis de treball s'usa prioritàriament el lliurament sense manipul d'`IORING_OP_MSG_RING`, i les fils normals retrocedeixen a `eventfd`.
- Cancel·lació asíncrona i recollida d'orphans: quan `OpFuture` es descarta en estat en trànsit, transfereix la propietat del buffer al context de la ranura i encola una cancel·lació asíncrona; el nucli retorna amb retard i després es lliura el buffer, el bloc prestat de l'anell de buffers o el descriptor de rebuda nou.
- Espera de comissió única: la consulta de despertador i la comissió provisional entren al nucli mitjançant el mateix `submit_and_wait(1, ...)`, i la tornada d'espera ja no implica una crida al sistema extra per a la comissió.
- Reutilització del bufer temporal: l'obertura de camins curts i les operacions petites de dispersió-connexió comparteixen el `ScratchPool` intern del controlador; el bufer de camí i la taula `iovec` es reutilitzen entre tornades, i en estat d'oció es recullen segons el límit de retenció.
- Consulta de ranura única: els esdeveniments de finalització fan servir una sola `get_checked_mut` per verificar la generació i obtenir la ranura alhora; les finalitzacions alliberades o caducades es descarten directament, sense tornar a consultar la taula.
- Destructió síncrona: `LinuxFile` i `LinuxSock` comparteixen un nucli únic `Rc<OwnedFd>`; cada operació en curs manté un clon; `Drop` allibera de manera segura per a la cancel·lació en el fil d'execució de la crida mitjançant `file_drop` / `sock_drop` predeterminats, sense encolar tasques.
- Recollida condicional d'oció: `has_dirty_reclaim` només s'estableix a cert quan al slab hi ha pàgines recuperables, s'ha registrat un ganxó de recollida o el bufer provisional supera el límit de retenció; per tant, el bucle de gir en buit pot bloquejar-se indefinidament sense estar en gir en buit.
- Tallades de característiques ortogonals: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` es compilen cadascuna amb control independent; els objectius no Linux encara es compilen correctament, només s'exporta `LinuxError`.

## Control de característiques

| Nom de la característica         | Activació associada                    | Capacitats noves                                                                                                                                            |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Característica per defecte buida | Cap                                    | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                        |
| `net`                            | Cap                                    | Taulell de ranures de fitxers fixos escasses, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                 |
| `tcp`                            | `net`                                  | Implementació de `TcpDriver`, rebuda administrada per l'anell de buffers (inclòsa la rellena de `ENOBUFS`) i retrocés d'escriptura sense còpia de `SEND_ZC` |
| `ktls`                           | Cap (cal activar `tcp` simultàniament) | Instal·lació de claus `SOL_TLS` / `TCP_ULP` i `AsKtlsFd`                                                                                                    |
| `udp`                            | `net`                                  | Implementació de `UdpDriver`, enviament i rebuda per lots de 64 paquets, agregació de segments GSO/GRO i via ràpida de burst no bloquejant                  |
| `uds`                            | `net`                                  | Implementació de `UdsDriver`, connexions i transferències asíncrones per connectes de camí i de l'espai de noms abstracte `AF_UNIX`                         |
| `fs`                             | Cap                                    | `LinuxFile`, `FsDriver` amb lectura/escrita a desplaçament fix, `O_DIRECT`, `fsync`/`fdatasync`, preal·locació i gestió de directoris                       |

Quan s'activen simultàniament `fs` i `tcp`, `LinuxDriver` implementa a més `SendFileDriver`, aprofitant un pool de canoneres per completar la transferència sense còpia de fitxer a connecte mitjançant `splice`.

## Disposició de fitxers

- `src/lib.rs`: organització de mòduls, control de característiques i exports públics de la arrel del crate.
- `src/error.rs`: `LinuxError` i la conversió a `io::Error`.
- `src/topo.rs`: `LinuxTopo` per a l'anàlisi de topologia (respectant les quotes cgroup/cpuset) i `LinuxClock`.
- `src/uring/abi.rs`: estructures de nucli, constants, `op_code` i encapsulament de crides al sistema d'`io_uring`.
- `src/uring/ring.rs`: mapeig de memòria de l'anell i avançament dels curursors d'enviament i completació.
- `src/uring/mod.rs`: implementació del bucle d'esdeveniments de `LinuxPlatform` i `LinuxDriver`.
- `src/wake.rs`: bandera atòmica d'estat despert, `eventfd` i implementació de l'activació per anell de missatges de `LinuxWake`.
- `src/cancel.rs`: `UringOp`, màquina d'estats de cancel·lació i recollida d'`OpFuture` i primitives de temporitzador.
- `src/net.rs`: ranures de fitxers fixos escasses, `LinuxSock`, `UnboundSock`, `LinuxBufPool` i `NetDriver`.
- `src/bufring.rs`: anell de buffers registrat al nucli `PbufRing` i recollida de ranures.
- `src/tcp.rs`: `TcpDriver`, enviaments i rebudes per vectors i connexió `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: rebuda administrada, autoguil·la de `ENOBUFS` de l'anell de buffers i enviament sense còpia de `SEND_ZC`.
- `src/ktls.rs`: estructures de claus `SOL_TLS` i `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, codificació i decodificació de missatges de control GSO/GRO i retrocés automàtic quan el nucli no ho suporta.
- `src/uds.rs`: `UdsDriver` i recollida de descriptors de rebuda de connexions orphenes.
- `src/fs.rs`: `LinuxFile` i `FsDriver` amb les primitives asíncrones completas de fitxers, directoris i sincronització.
- `src/splice.rs`: gestió del pool de canoneres i `SendFileDriver`.
- `examples/wake_cancel.rs`: demostració d'activació entre fils, operació nul·la asíncrona i devolució de buffers de temporitzador.

## Ús i interfícies

El següent exemple complet i executable correspon a `examples/wake_cancel.rs`:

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

### Driver bàsic i activació entre nuclis

- `LinuxPlatform` implementa `Platform` i, mitjançant `new_driver`, crea un `Rc<LinuxDriver>` lligat al fil actual i un `LinuxWake` transferible entre fils.
- `LinuxDriver` implementa `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) i proporciona `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` així com mètodes d'observació de l'estat (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementa `RemoteWake`; `wake` és per a fils normals, i `wake_from_core`, quan el fil cridant manté el driver, prioritza el lliurament directe per anell de missatges.
- `op_code` exposa les constants d'operadors d'`io_uring` utilitzades pels detectius interns.

### Detecció de topologia i rellotge

- `LinuxTopo` implementa `Topology`; llegeix els CPU del sistema, els nodes NUMA, els grups de superllançament i les limitacions de cpuset/cgroup, i proporciona el lligament d'afinitat de nucli.
- `LinuxClock` implementa `Clock`; `mono_now_ns` retorna una marca de temps de nanosegons monòtona.
- `platform::IS_NATIVE` indica si la compilació actual està dirigida a una plataforma Linux.

### Connectes genèrics i taula de fitxers fixos

Cal activar la característica `net`.

- `UnboundSock` encapsula un descriptor de connecte subjacent no lligat a un anell `io_uring` concret (implementa `AsRawFd` i `AsFd`; `domain` / `sock_type` per veure la família de protocols i el tipus) i es pot transferir al nucli objectiu mitjançant `sock_adopt`.
- `LinuxSock` munta un índex opcional de ranura de fitxer fix (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), i a la destrucció de la propietat es desregistra automàticament la ranura i es tanca el descriptor.
- `LinuxBufPool` i `LinuxManagedBuf` proporcionen buffers de rebuda gestionats per arena de pàgines; admeten el registre de l'anell de buffers del nucli (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementa `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` predeterminat) i proporciona interfícies d'observació i de consulta per a la taula de fitxers fixa (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### Transmissió TCP i xifratge del nucli

- Quan s'activa la característica `tcp`, `LinuxDriver` implementa `TcpDriver`, que inclou `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (amb suport per a connexió TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- Quan s'activen simultàniament `tcp` i `ktls`, s'exporten `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, les constants `TLS_CIPHER_*` i les estructures de la sèrie `TlsCryptoInfo`, i `LinuxSock` ofereix una implementació `AsKtlsFd` disponible per injectar claus d'enviament i rebuda al nucli.

### Processament per lots d'UDP i agregació de segments

Cal activar la característica `udp`.

- `LinuxDriver` implementa `UdpDriver`, que inclou la configuració síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), els enviaments i rebudes asíncrones per paquet i per lots (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) i la via ràpida no bloquejant (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- El màxim per lot és de 64 datagrames; el màxim de càrrega per paquet GSO es convergix a 65507 bytes per IPv4 / 65487 bytes per IPv6 natiu (el detectiu de `gso_max_seg` falla o es degrada i retorna 1); quan el nucli no suporta `UDP_SEGMENT` o es produeix un error per excedir el límit, es particiona automàticament o es commuta a la via d'`sendmmsg` per a l'enviament.

### Connectes de domini Unix

Cal activar la característica `uds`.

- `LinuxDriver` implementa `UdsDriver`, que ofereix `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`, amb suport per a connectes de camí i de l'espai de noms abstracte.

### Operacions de fitxers i enviament sense còpia

- Quan s'activa el tret `fs`, s'exporta `LinuxFile` (`raw_fd` i `AsRawFd`); `LinuxDriver` implementa `FsDriver` i proporciona el sondeig de `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` i `SyncMode::Barrier` passen per `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` predeterminat, així com `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Quan s'activen simultàniament `fs` i `tcp`, `LinuxDriver` implementa `SendFileDriver::send_file_raw`, que manté canoneres emparellades en memòria cau del nucli i usa `splice` per transportar asíncronament intervals de fitxer a connectes de flux.

### Compilació creuada no Linux

En objectius no Linux no s'exporten tipus de driver, xarxa ni fitxers; només es manté `LinuxError` i `From<LinuxError> for io::Error`, garantint que l'espaí de treball superior pugui completar la compilació i les comprovacions multipatforma en entorns com macOS, Windows, etc.
