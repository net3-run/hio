[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Backend Linux do runtime hio, implementado directamente sobre a interface de kernel orixinal `io_uring`, que fornece ao bucle de execución dun só núcleo sondaxe de topoloxía, espertar híbrido, slots de ficheiro fixos, TCP, TLS de kernel, procesamento por lotes e agregación de segmentos UDP, sockets de dominio Unix e primitivas asíncronas de ficheiros.

As solicitudes de kernel de tipo completado manteñen o buffer e o estado do descritor ata o retorno, mentres que os fíos de sistema normais non pertencen a ningún anel. `hio_linux` fixa as instancias de anel, os slots en voo e as pools de buffers nun único núcleo de traballo, e só comparte entre fíos o identificador de espertar `LinuxWake`; o espertar pasa preferentemente polo indicador atómico de espertar compartido, e os núcleos de traballo do mesmo proceso poden entregar eventos de finalización directamente a través do anel de mensaxes.

## Características principais

- Interface de kernel sen envoltorio: os elementos da cola de submisión, os elementos da cola de finalización e as cabeceiras de anel compartidas mapéanse byte a byte segundo a ABI do kernel, validados por asercións de tamaño e desprazamento en tempo de compilación, sen pasar por bibliotecas de envoltorio de terceiros.
- Negociación progresiva de características: a inicialización do anel retrocede os indicadores `EINVAL` segundo o grao de soporte da versión do kernel; tanto a sondaxe de códigos de operación como o rexistro de descritores de anel actívanse con esforzo e, cando faltan, volven á ruta xenérica.
- Espertar híbrido entre núcleos: `LinuxWake` mantén a bandeira de espertar, `eventfd` e o descritor do anel destino; se o núcleo destino non está durmido non se dispara ningunha chamada ao sistema, e entre núcleos de traballo dáse prioridade á entrega de cero handles `IORING_OP_MSG_RING`, mentres que os fíos normais retroceden a `eventfd`.
- Cancelacións asíncronas e recollida de orfos: cando se descarta o estado en voo de `OpFuture`, este transfire a propiedade do buffer ao contexto do slot e encola unha cancelación asíncrona; despois de que o kernel retorne con atraso, libéranse o buffer, o bloque prestado do anel de buffers ou o novo descritor recibido.
- Espera cun único envío: a sondaxe de espertar e os envíos aparcados entran no kernel coa mesma `submit_and_wait(1, ...)`; as roldas de espera xa non requiren unha chamada ao sistema adicional para o envío。
- Reutilización de búferes temporais: a apertura de rutas curtas e as operacións pequenas de dispersión e recollida comparten o `ScratchPool` do controlador; os búferes de rutas e as táboas `iovec` reutilízanse entre roldas e, en repouso, a recuperación limítase segundo o límite de retención。
- Busca única de posicións: os eventos de finalización usan unha única chamada a `get_checked_mut` para validar a xeración e obter a posición á vez; as finalizacións correspondentes a posicións xa liberadas ou obsoletas descártanse directamente, sen repetir a busca na táboa。
- Destrución sincrónica: `LinuxFile` e `LinuxSock` comparten un `Rc<OwnedFd>` de fío único e cada operación en curso conserva un clon; `Drop` cancela e libera de forma segura no fío chamante mediante os `file_drop` / `sock_drop` predeterminados, sen poñer tarefas na cola。
- Recuperación condicional en repouso: `has_dirty_reclaim` só se establece en verdadeiro cando o slab contén páxinas recuperables, hai un hook de recuperación rexistrado ou os búferes aparcados superan o límite de retención; así, o bucle inactivo pode bloquearse indefinidamente sen espera activa。
- Fatías de características ortogonais: `net`, `tcp`, `udp`, `uds`, `fs` e `ktls` compílanse con portas independentes; os obxectivos non Linux aínda poden compilarse normalmente, exportando só `LinuxError`.

## Portas de características

| Nome da característica             | Activa tamén                          | Capacidades engadidas                                                                                                                                  |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Característica baleira por defecto | Ningunha                              | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                   |
| `net`                              | Ningunha                              | Táboa dispersa de slots de ficheiro fixos, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                               |
| `tcp`                              | `net`                                 | Implementación de `TcpDriver`, recepción xestionada do anel de buffers (incluída a recarga de `ENOBUFS`) e retroceso da escritura cero-copia `SEND_ZC` |
| `ktls`                             | Ningunha (cómpre activar tamén `tcp`) | Instalación de chaves `SOL_TLS` / `TCP_ULP` e `AsKtlsFd`                                                                                               |
| `udp`                              | `net`                                 | Implementación de `UdpDriver`, envío e recepción por lotes de 64 paquetes, agregación de segmentos GSO/GRO e ruta rápida de ráfaga non bloqueante      |
| `uds`                              | `net`                                 | Implementación de `UdsDriver`, conexión e envío/recepción asíncronos de sockets `AF_UNIX` de camiño e abstractos                                       |
| `fs`                               | Ningunha                              | `LinuxFile`, lectura/escritura posicionada de `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, preasignación e xestión de directorios                      |

Cando se activan á vez `fs` e `tcp`, `LinuxDriver` implementa adicionalmente `SendFileDriver`, que mediante un pool de pipes e `splice` realiza a transferencia cero-copia de ficheiros a sockets.

## Estrutura de ficheiros

- `src/lib.rs`: organización de módulos, portas de características e exportacións públicas da raíz do crate.
- `src/error.rs`: `LinuxError` e a conversión a `io::Error`.
- `src/topo.rs`: análise de topoloxía de `LinuxTopo` (respectando as cotas de cgroup/cpuset) e `LinuxClock`.
- `src/uring/abi.rs`: estruturas do kernel `io_uring`, constantes, `op_code` e envoltorios de chamadas ao sistema.
- `src/uring/ring.rs`: mapeamento de memoria do anel, avance dos cursores de submisión e finalización.
- `src/uring/mod.rs`: implementación do bucle de eventos de `LinuxPlatform` e `LinuxDriver`.
- `src/wake.rs`: implementación de `LinuxWake` con bandeira atómica de espertar, `eventfd` e anel de mensaxes.
- `src/cancel.rs`: máquina de estados de cancelación e recollida de `UringOp` e `OpFuture`, e primitivas de tempo de espera.
- `src/net.rs`: slots de ficheiro fixos dispersos, `LinuxSock`, `UnboundSock`, `LinuxBufPool` e `NetDriver`.
- `src/bufring.rs`: anel de buffers rexistrado no kernel `PbufRing` e recuperación de slots.
- `src/tcp.rs`: `TcpDriver`, envío/recepción vectorial e conexión con `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: recepción xestionada, autoreparación de `ENOBUFS` no anel de buffers e envío cero-copia con `SEND_ZC`.
- `src/ktls.rs`: estruturas de chaves `SOL_TLS` e `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, codificación e decodificación de mensaxes de control GSO/GRO e retroceso automático en kernels non dispoñibles.
- `src/uds.rs`: `UdsDriver` e recuperación de descritores de recepción de conexións orfas.
- `src/fs.rs`: `LinuxFile` e o conxunto completo de primitivas asíncronas de ficheiros, directorios e sincronización de `FsDriver`.
- `src/splice.rs`: xestión do pool de pipes e `SendFileDriver`.
- `examples/wake_cancel.rs`: demostración de espertar entre fíos, operacións baleiras asíncronas e devolución de buffers por tempo de espera.

## Uso e interface

O seguinte exemplo completo e executable corresponde a `examples/wake_cancel.rs`:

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

### Controlador básico e espertar entre núcleos

- `LinuxPlatform` implementa `Platform`; mediante `new_driver` crea un `Rc<LinuxDriver>` ligado ao fío actual e un `LinuxWake` que se pode transmitir entre fíos.
- `LinuxDriver` implementa `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) e ofrece `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, así como métodos de observación do estado (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`)。
- `LinuxWake` implementa `RemoteWake`; `wake` úsase desde fíos normais e `wake_from_core` prioriza a entrega directa polo anel de mensaxes cando o fío chamador posúe o controlador.
- `op_code` expón as constantes de código de operación de `io_uring` usadas polas sondas internas.

### Sondaxe de topoloxía e reloxo

- `LinuxTopo` implementa `Topology`, le as CPU do sistema, os nodos NUMA, os grupos de hyperthreading e as restricións de cpuset/cgroup, e fornece vinculación de afinidade de núcleos.
- `LinuxClock` implementa `Clock`; `mono_now_ns` devolve unha marca temporal monotónica en nanosegundos.
- `platform::IS_NATIVE` indica se a compilación actual está dirixida á plataforma Linux.

### Sockets xenéricos e táboa de ficheiros fixos

Cómpre activar a característica `net`.

- `UnboundSock` encapsula un descritor de socket subxacente non vinculado a un anel `io_uring` concreto (implementa `AsRawFd` e `AsFd`; `domain` / `sock_type` permiten consultar a familia de protocolos e o tipo), e pódese migrar ao núcleo destino mediante `sock_adopt`.
- `LinuxSock` leva opcionalmente un índice de slot de ficheiro fixo (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); ao se destruír por propiedade, desrexistra automaticamente o slot e pecha o descritor.
- `LinuxBufPool` e `LinuxManagedBuf` fornecen buffers de recepción xestionados por áreas de páxina; admiten o rexistro no anel de buffers do kernel (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementa `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` e o `sock_drop` predeterminado) e ofrece interfaces de observación da táboa de ficheiros fixos e de sondaxe (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`)。

### Transporte TCP e cifrado do kernel

- Despois de activar a característica `tcp`, `LinuxDriver` implementa `TcpDriver`, que abrangue `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (con soporte de conexión TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- Cando se activan á vez `tcp` e `ktls`, expórtanse `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, as constantes `TLS_CIPHER_*` e a familia de estruturas `TlsCryptoInfo`; `LinuxSock` fornece unha implementación dispoñible de `AsKtlsFd` para inxectar no kernel as claves de envío e recepción.

### Procesamento por lotes e agregación de segmentos UDP

Cómpre activar a característica `udp`.

- `LinuxDriver` implementa `UdpDriver`, que inclúe configuración síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), envío e recepción asíncronos dun só paquete e por lotes (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) e rutas rápidas non bloqueantes (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- O límite dun lote é de 64 datagramas; o límite de carga útil dun paquete GSO redúcese segundo a familia de protocolos a 65507 bytes para IPv4 / 65487 bytes para IPv6 nativo (se a sonda `gso_max_seg` falla ou se degrada, devolve 1); cando o kernel non admite `UDP_SEGMENT` ou hai un erro por exceso de límite, divídese automaticamente ou cámbiase á ruta de envío `sendmmsg`.

### Sockets de dominio Unix

Cómpre activar a característica `uds`.

- `LinuxDriver` implementa `UdsDriver`, que fornece `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`, con soporte para sockets de camiño e do espazo de nomes abstracto.

### Operacións de ficheiro e envío cero-copia

- Coa característica `fs` activada, expórtase `LinuxFile` (`raw_fd` e `AsRawFd`), `LinuxDriver` implementa `FsDriver` e ofrece a comprobación `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (tanto `SyncMode::Data` como `SyncMode::Barrier` usan `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, o `file_drop` predeterminado e tamén `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` e `fs_read_dir`。
- Cando se activan á vez `fs` e `tcp`, `LinuxDriver` implementa `SendFileDriver::send_file_raw`, que cachea pares de pipes dentro do núcleo e move asíncronamente intervalos de ficheiro a sockets de fluxo mediante `splice`.

### Compilación cruzada non Linux

En obxectivos non Linux non se exportan os tipos de controlador, rede e ficheiros; só se conserva `LinuxError` e `From<LinuxError> for io::Error`, para garantir que o espazo de traballo superior poida realizar compilación e comprobación multiplataforma en contornos como macOS e Windows.
