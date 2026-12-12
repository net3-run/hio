# hio_epoll

Backend de listo para Linux do tempo de execución hio. Sustenta un bucle de eventos dun só núcleo mediante un único descriptor `epoll`, e ofrece desperte entre fíos, topoloxía e reloxo, xestión do estado listo dos soquetes, TCP, UDP, soquetes de dominio Unix, operacións de ficheiros, escucha de sinais e envío mediante `sendfile`.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) permite usar este crate directamente, tamén como alternativa en modo automático cando o kernel non soporte `io_uring` (por exemplo, versións anteriores a 5.1) ou os permisos do contedor estean limitados. Ambos comparten o mesmo conxunto de tipos públicos e o contrato de driver [hio_trait](https://docs.rs/hio_trait), de modo que os protocolos de nivel superior non precisan coñecer o backend real.

`epoll` non pode manexar ficheiros regulares; as chamadas que implican disco entréganse a fíos dun conxunto de disco compartido que se inician baixo demanda, e os eventos de completude volven ao bucle de eventos xunto co desperte.

## Características principais

- Bucle de eventos dun único descriptor: `epoll_create1` crea o bucle; `epoll_pwait2` recolle os eventos listos cun tempo de espera en nanosegundos (nos kernels antigos rétese a `epoll_wait` arredondando cara arriba en milisegundos); un máximo de 128 eventos por volta; após a recollida de ociosidade, mantéñense 32 slots.
- Activación por fronte: ao adoptarse un soquete rexístrase unha soa vez o interese de lectura `EPOLLIN | EPOLLET | EPOLLRDHUP`; a fronte de lectura só informa das transicións reais de estado; con `HIO_EPOLL_ET=0` pódese réter a activación por nivel ao crear o bucle. `EPOLLOUT` mantén a activación por nivel e só se activa cando o escritor está detido, evitando que o estado de escritura, case sempre verdadeiro, impida que o bucle durma. Por soquete guárdase o patrón de interese rexistrado no kernel, e `EPOLL_CTL_MOD` só se emite cando o patrón cambia; se a modificación falla, líquídanse os bits de listo en caché e o erro entrégase á próxima espera; nunca se interpreta como listo.
- Comportamento da caché de listo no lado de lectura: cando unha lectura é menor que a capacidade do búfer, pródase que o soquete está baleiro e líquídanse inmediatamente `RD_READY` / `RD_ASSUMED`; a seguinte recepción detense en `epoll_pwait2`. Cando se le unha fiestra completa, mantense o bit en caché; o kernel con activación por fronte non volerá informar do mesmo estado de lectura repetidamente, e o bit en caché fai que a seguinte recepción entre directamente no kernel sen deterse permanentemente. Un resultado de cero bytes (feche parcial do extremo oposto) tamén mantén o bit en caché, e as lecturas seguintes seguen a devolver 0 directamente. A documentación do módulo establece esta invariante de «baleeiro ata `EAGAIN` ou manter a fiestra completa».
- Caché de listo e verificación xeracional: o manexo envolta `Sock` do motor compartido [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs), detén directamente un `Rc<SockReady>`; as rutas quentes leen os bits en caché sen tomar emprestado o driver nin consultar unha táboa; `SockReadyTable` verifica a xeración de `ReadyKey` para cada slot, de modo que os eventos tardíos do kernel non acertan en slots liberados ou reutilizados.
- Aislamento do feche parcial e de erros caducados: `EPOLLRDHUP` rexístrase como `RD_EOF`, o que só indica que o extremo oposto pechou o lado de escritura, sen despertar as esperas de escritura; ao atopar `WouldBlock` líquídanse os bits en caché e `RD_ERR` caducado; calquera erro que persista informase na seguinte `EPOLLERR`.
- Envío sen sinais: as rutas de `send` traen sempre `MSG_NOSIGNAL`; un reinicio do extremo oposto devólvese como erro, sen xerar `SIGPIPE`.
- Sondeo activo de soquetes: cando `DriverCfg.net_busy_poll_us` é distinto de cero, os soquetes adoptados (incluídos `sock_from_std_tcp` / `sock_from_std_udp`) configúranse unha soa vez con `SO_BUSY_POLL`, e `SO_INCOMING_CPU` establécese no núcleo onde se atopa actualmente o fío chamador, para que a pila de rede manteña a interrupción de software de recepción dese soquete no mesmo núcleo. Se o kernel non soporta ou rexeita calquera opción, só se mantén a ruta de interrupción predeterminada, e a adopción continúa a ter éxito.
- Desperte entre fíos: `EpollWake` componse dun `eventfd` e dunha `AwakeFlag` compartida. Cando o bucle obxectivo está en execución só se pon a bandeiña; só se escribe no contador cando o bucle obxectivo está a piques de durmir; un desperte tras pechar o bucle é unha operación nula.
- Volta limpa sen préstamos: o estado de disposición de sinais está en caché en `EpollDriver`; cando non hai escucha, a volta enteira omite o préstamo do estado de sinais; as catro colas de liberación retardada locais de fío compróbanse antes por baleiro; nunha volta baleira non se fai degradación a referencia débil nin se toma préstamo da cola.
- Reutilización de táboas de slots xeracionais: os slots de escucha de directorios / procesos / descritores e de montaxes mantéñense mediante `GenSlab` de [hio_slab](https://docs.rs/hio_slab), localizables en O(1) por índice e xeración; os eventos tardíos do kernel non acertan en slots liberados ou reutilizados.
- Reutilización dunha base compartida: [hio_posix](https://docs.rs/hio_posix) fornece un conxunto de fíos para ficheiros e utilidades de soquetes; [hio_linux_sys](https://docs.rs/hio_linux_sys) fornece topoloxía, reloxo, motor de sinais, escaneo masivo de directorios, derivación de procesos, memoria compartida, escucha de ficheiros e sondeo de descritores; os dous backends de Linux comparten a mesma implementación.
- Cero copias a nivel de kernel: cando se activan `fs` e `tcp` simultaneamente, implímase `SendFileDriver`, que mediante `libc::sendfile` envía intervalos de ficheiro a un soquete de fluxo, con un máximo de 1 MiB por chamada; cando o búfer de envío está cheo, detense no estado listo para escritura e continúa o envío.
- Destrución síncrona: o `Drop` de `EpollSock` execútase con seguranza de cancelamento no fío chamador: desrexistra os intereses, devolve o slot, pecha o descriptor e desperta as tarefas detidas; `EpollFile` comparte o descriptor mediante `Rc<OwnedFd>`, cada operación pendente detén un clon, e o último propietario pecha. O nivel superior simplemente descarta o manexo mediante o `sock_drop` / `file_drop` predeterminado; a liberación non despacha tarefas.
- Seccións de características ortogonais: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch`; cada unha con o seu control de portón, inxectan as primitivas correspondentes segundo a necesidade; os obxectivos non Linux seguen compilándose.

## Control de funcións

| Nome da función     | Activa tamén | Capacidade engadida                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Función baleira predeterminada | Ninguna       | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, estado de preparación de sockets e `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | Implementación de `TcpDriver`, transferencia por vectores, bloques xestionados de recepción asignados por clase de tamaño adaptativo                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | Implementación de `UdpDriver`, remisión e recepción por lotes de 64 paquetes, remisión e recepción ECN e remisión segmentada                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | Implementación de `UdsDriver`, sockets de camiño e de espazo de nomes abstracto                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, motor compartido [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)                              |
| `ktls`     | `hio_linux_sys/ktls` | Cando tamén se activa `tcp`, `EpollSock` implementa `AsKtlsFd`: `ktls_supported` informa do resultado da sondeira, `install_ktls` instala as claves de remisión e recepción a través de `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, o manipuleiro de sinal é `LinuxSignal` de hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` e `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` e `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` e `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, monitorización de directorios, espera de finalización de procesos, espera de descritores crús e monitorización da táboa de montaxes `EpollMountWatch`            |

Cando se activan `fs` e `tcp` simultaneamente, `EpollDriver` tamén implementa `SendFileDriver`.

## Disposición de ficheiros

- `src/lib.rs`: organización de módulos, control de funcións e exportacións públicas na raíz do crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, bucle de eventos `epoll`, estado de preparación compartido `ReactorInner`, drenado auxiliar e cola diferida `hio_slab::DeferQueue` (cambios no interese de escritura, liberación de sockets/escuta).
- `src/wake.rs`: `EpollWake` composto por `eventfd` e `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementación de `ReactorHost`, reenvío de `NetDriver` / `NetStdDriver` ao motor compartido e control da caché de listo no lado de lectura (`note_stream_read`).
- `src/tcp.rs`: reenvío de `TcpDriver` e envío disperso con `MSG_NOSIGNAL` en `StreamVecHost`.
- `src/udp.rs`: reenvío de `UdpDriver` e retroceso paquete a paquete en `UdpBatchHost`.
- `src/uds.rs`: reenvío de `UdsDriver`; as rutas e o espazo de nomes abstracto codifícanse no motor compartido.
- `src/fs.rs`: manexo opaco `EpollFile`, ligazón de `FsBlockHost` e reenvío de `FsDriver`; as operacións xerais Fórnanse en `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, lectura/escritura dispersa-axustada, bloqueos de intervalo, ligazóns e marcas temporais.
- `src/fs_bulk.rs`: entrégase ao conxunto de disco a execución do escaneo masivo de directorios e a consulta de volumes de hio_linux_sys.
- `src/signal.rs`: `SignalDriver`, conexión co rexistro de sinais a nivel de proceso de hio_linux_sys.
- `src/watch.rs`: `WatchDriver` e táboa de slots de tokens baseada en `GenSlab`; esperas de directorios, final de procesos e descritores.
- `src/mount.rs`: escucha da táboa de montaxes `EpollMountWatch` e táboa de slots de espera baseada en `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`, ligazón á implementación de derivación de procesos de hio_linux_sys.
- `src/shm.rs`: `ShmDriver` e `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, transferencia de intervalos de ficheiro mediante `libc::sendfile`.
- `src/net_ext.rs`: axuste de soquetes e exportación de manexos nativos en `NetExtDriver`.
- `src/uds_pass.rs`: paso de múltiples descritores; `MAX_PASS_FD` e as utilidades de envío/recepción Fórnanse no motor compartido.
- `src/tty.rs`: modo bruto da terminal e lectura/escritura da dimensión.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` e `epoll.rs` cubren o control de portón de preparación, a táboa de ranuras e a cola diferida; as probas de integración están no directorio raíz de `tests/`.
- A topoloxía e o reloxo Fórnanse en hio_linux_sys; este crate non os volven exportar.

## Uso e interface

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Desde outros fíos pode clonarse EpollWake e chamar a wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Driver básico e desperte entre fíos

- `EpollPlatform` implementa `Platform`: `probe_topo` devolve `LinuxTopo` de hio_linux_sys; `new_driver` crea un `Rc<EpollDriver>` ligado ao fío actual e un `EpollWake` que se pode clonar entre fíos. `EpollDriver::new` é privado; a construción fai-se sempre a través desa entrada.
- `EpollDriver` implementa `IoDriver`: `flush_submit` (o modelo de listo non ten cola de envío; devolve o número de entregas de sinais recollidas nesta volta), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (devolve o descriptor `epoll`) e `local_wake`.
- `EpollDriver::cfg()` devolve o `DriverCfg` da construción; `register_aux_drain` rexistra un gancho de baleamento auxiliar de referencia débil; cando se activa `fs`, `fs_pool_started` e `fs_pool` informan e inician, respectivamente, o conxunto de disco deste bucle.
- `EpollWake` implementa `RemoteWake`; `wake` pode chamarse desde calquera fío. O manexo xérase en `new_driver`; os clones comparten o mesmo `eventfd`; tras pechar o bucle, a chamada convértese nunha operación nula.
- `hio_posix::aux::AuxDrain::drain` devolve o número de entradas procesadas nesta volta. `submit_wait` balea cada fonte rexistrada unha vez antes de durmir e outra ao volver; as entradas empuñadas polo fío central non precisan agardar a un temporizador.

### Topoloxía e reloxo

- `LinuxTopo` de hio_linux_sys implementa `Topology`; le os CPUs lóxicos permitidos e proporciona `pin_current` e `pin_verify` para fixar o fío a un núcleo.
- `LinuxClock` de hio_linux_sys implementa `Clock`; `now_ns` le o reloxo monotono; `mono_now_ns` devolve o selo temporal en nanosegundos dese mesmo reloxo.
- `platform::IS_NATIVE` indica se a compilación actual está dirixida a unha plataforma Linux.

### Soquetes e búferes

Requírese activar a función `net`.

- `UnboundSock` encapsula un descriptor que aínda non está asignado a ningún bucle; implementa `AsRawFd` e `AsFd`; `domain` e `sock_type` permiten ver a familia de protocolos e o tipo; pódese migrar por valor ao núcleo obxectivo.
- `EpollSock` é un soquete adoptado polo bucle; proporciona `raw_fd`, `domain`, `sock_type` e `AsRawFd`. Este tipo non se pode usar entre fíos; despois de pechar, `raw_fd` devolve `-1`.
- `EpollBufPool` e `EpollManagedBuf` son, respectivamente, sinónimos de tipo de `ManagedBufPool` e `ManagedBuf` en [hio_buf](https://docs.rs/hio_buf); comparten a mesma implementación que os demais backends.
- `EpollDriver` implementa `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` e o `sock_drop` predeterminado; tamén implementa `NetStdDriver`, que fornece `sock_from_std_tcp` e `sock_from_std_udp`.
- Os novos descritores establécense sempre en modo non bloqueante cunha bandeiña de `FD_CLOEXEC`; segúndo `SockCfg` aplícanse opcións como reutilización de enderezos, búferes de envío/recepción e `IPV6_V6ONLY`.

### TCP e envío de ficheiros

Requírese activar a función `tcp`.

- `EpollDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_connect_with` finaliza primeiro a conexión ordinaria e despois envía o primeiro paquete; a conexión asíncrona sinaliza co estado listo para escritura e emprega `SO_ERROR` para distinguir o éxito da rexeita.
- `tcp_recv_managed` só acepta listos de lectura entregados polo kernel; aluga bloques do conxunto segundo unha clase de tamaño adaptativa de 3 bits por soquete (K1/K2/K4/K16/K64, inicial K4): cando se le a capacidade completa do bloque, súbease un nivel; tras lecturas curtas consecutivas, báixase un nivel; `EAGAIN` mantén o nivel actual. A ruta quente xa non chama a `FIONREAD` nin precisa `MSG_PEEK` para revisar frentes obsoletas; `FIONREAD` só se conserva como interface pública de consulta de capacidades en `NetExtDriver::sock_fionread`.
- A recepción vectorial emprega `readv`; o envío vectorial emprega `sendmsg` con `MSG_NOSIGNAL`; ata 16 `iovec` colócanse na pila, e cando exceden eses, módense á pila e suxeitanse ao límite de `UIO_MAXIOV`. `tcp_send_zc` non ten un camiño de cero copias en `epoll`; é idéntico a `tcp_send`.
- Cando se activan `fs` e `tcp` simultaneamente, `SendFileDriver::send_file_raw` transfere intervalos de ficheiro mediante `sendfile`; cando o desprazamento supera o rango representable por `i64`, devólvese un erro; a lonxitude trúncase ao intervalo restante representable; unha solicitude de lonxitude cero devolve directamente.
- Cando se activa `ktls`, a implementación de `AsKtlsFd` de `EpollSock` informa do resultado en caché de `probe_kernel_tls` mediante `ktls_supported`, e `install_ktls` rexeita os manipuleiros non de fluxo antes de instalar as claves de remisión e recepción a través de `install_ktls_stream`; cando non se activa este corte, `AsKtlsFd` é unha implementación baleira, co bit de capacidade a falso.

### Transmisión UDP

Requírese activar a función `udp`.

- `EpollDriver` implementa `UdpDriver`: configuración síncrona `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; remisión e recepción asíncronas `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; camiño rápido sen bloqueo `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- O máximo por lote é de 64 datagramas. O envío/recepción por lotes prefire completar o lote nunha soa `recvmmsg` ou `sendmmsg`; cando o kernel non o soporte, rétese a `recvmsg` e `sendmsg` paquete a paquete.
- `set_gro` establecen `UDP_GRO`; `gso_max_seg` explora o soporte de `UDP_SEGMENT` mediante unha configuración probatoria e devolve o límite de carga segundo a familia de enderezos (IPv4: 65507, IPv6: 65487); se a exploración ou a reposición fallan, devolve 1; `udp_send_gso` combina ata 64 segmentos nunha soa `sendmsg` con `UDP_SEGMENT`.
- O enderezo de destino dos soquetes conectados veríficase co extremo oposto en caché da adopción e de `udp_connect`; o envío por lotes non chama a `getpeername` lote a lote; cando o enderezo de destino non coincide, rexeitase con `EISCONN`.

### Soquetes de dominio Unix

Requírese activar a función `uds`.

- `EpollDriver` implementa `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`; admiten rutas de sistema de ficheiros e nomes abstractos cun primeiro byte NUL.
- Cando `uds_bind` se encontra con `EADDRINUSE`, explora primeiro a ruta; só os elementos obsoletos que sexan ficheiros de soquete e que rexeiten a conexión bórranse e repítese; os listeners activos e os ficheiros ordinarios permanecen intactos.

### Operacións de ficheiros

Requírese activar a función `fs`.

- `EpollFile` fornece `raw_fd`, `AsRawFd` e `Debug`. Despois de pechar, `raw_fd` devolve `-1`.
- `EpollDriver` implementa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, o `file_drop` predeterminado, así como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` e `fs_read_dir`.
- `file_open` admite `O_DIRECT` e hints para pechar a caché; a lectura/escritura localizada usa `pread` e `pwrite`, sen mover o cursor compartido do ficheiro; `SyncMode::Data` e `Barrier` de `file_sync` usan `fdatasync`, e `Full` usa `fsync`.
- `EpollDriver` implementa `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` e `fs_set_time`.

### Sinais

Requírese activar a función `signal`.

- `EpollDriver` implementa `SignalDriver`; `Cap::signal` é `POSIX_SUPPORTED`; ofrece `signal_open`, `signal_next` e `signal_close`; o manexo de sinais é `hio_linux_sys::signal::LinuxSignal`, compartido co backend `io_uring` como rexistro e manexo de sinais a nivel de proceso.
- O estado de disposición cáese no driver; `signal_open` pon o valor a verdadeiro; `signal_close` e o peche do bucle actualízanse segundo o estado real; as voltas sen escucha non prestan o estado de sinais.

### Compilación multiplataforma

En obxectivos non Linux, o corpo do crate está baleiro; os tipos de driver, rede, ficheiros e sinais non existen. Aínda así, o espazo de traballo superior pode completar a compilación e a verificación multiplataforma en entornos como macOS e Windows.
