# hio_linux_sys

Base de primitivas de sistema exclusivas de Linux para o tempo de execución de hio, compartida pola backend de completación de `io_uring` e pola backend de dispoñibilidade de `epoll`: sondeaxe de topoloxía, reloxo monótono, TLS de núcleo, escaneo por lotes de directorios, derivación de procesos, memoria compartida anónima, motor de sinais, así como monitorización de ficheiros e procesos baseada en `inotify` e `pidfd`.

As dúas backends de Linux teñen mecanismos de completación distintos, pero as chamadas de sistema subxacentes case son idénticas. Concentrar estas primitivas nun só lugar fai que as backends manteñan só o bucle de eventos e o enlace de contratos; as diferenzas de núcleo exprésanse mediante `cfg` e control por características.

## Características principais

- Lectura da topoloxía nunha soa pasada: `probe_cpu_li` só le a máscara de afinidade informada polo núcleo e os atributos de sysfs; as restricións de cpuset de contedores e de `taskset` téñense en conta de forma natural; os núcleos grandes e pequenos, os nós NUMA e os grupos SMT de mesmo núcleo resólvense en conxunto; `LinuxTopo` e `LinuxClock` implementan directamente `Topology` e `Clock`.
- Separación da afinidade a CPU e do reloxo: `pin_current` establece a máscara de afinidade e a política de memoria; `confine_current` limita o fío a un conxunto de CPUs mantendo a flexibilidade de planificación; `pin_verify` comprobando se o fío actual só está ligado aos CPUs obxectivo; `mono_now_ns` le `CLOCK_MONOTONIC` en nanosegundos.
- O TLS de núcleo mapea a ABI do núcleo tal cal: `TlsCryptoInfo` e as tres estruturas de chave de rexistro seguen a disposición byte a byte de `linux/tls.h`; tamaño, aliñamento e desprazamento verifícanse mediante asertos en tempo de compilación; os bytes da chave límpanse a cero mediante escrituras volatile na destrución. `probe_kernel_tls` almacena nunha caché a nivel de proceso un único resultado de sondeaxe; tras a instalación exitosa da chave actívase de forma optimista `TLS_TX_ZEROCOPY_RO` (5.19+) e `TLS_RX_EXPECT_NO_PAD` (6.0+); a rexeitución en núcleos antigos non afecta á instalación.
- Motor de sinais a nivel de proceso: o manexador de `sigaction` só incrementa un contador de xeración sen candado e escribe no descriptor de desperte rexistrado; `LinuxSignalState` retén a entrega por xeración nun bit pendente; a instalación `0 -> 1` e a restauración `1 -> 0` comparten un único manexo a nivel de proceso.
- Escaneo de directorio nunha soa pasada: `read_dir_bulk` itera sobre `getdents64` nun único descriptor de directorio; cada entrada completa os metadatos mediante `statx` no mesmo descriptor, con retroceso a `fstatat` en núcleos antigos; `volume_info` determina o espazo dispoñible e o rebatido de maiúsculas/minúsculas mediante `statfs` e `FS_IOC_GETFLAGS`.
- Derivación de procesos sen condicións de carreira: a procura de camiños, a fusión do entorno, a codificación dos argumentos, a validación dos descriptores heredados e o emparellamento dos fluxos estándar remátanse antes de `fork`; o fillo só usa chamadas de sistema seguras para sinais asíncronos; os erros de `execve` retransmítense mediante un tubo de erro con close-on-exec e recóllese o proceso fillo.
- Memoria compartida anónima sellada: `shm_create` aloca mediante `memfd_create` e sella con `F_SEAL_SHRINK`, evitando conflitos de nomenclatura en `/dev/shm` e restos tras un abono; `shm_from_raw` verifica a validez do descriptor antes de asumir a propiedade.
- Monitorización cun único descriptor: `LinuxDirWatch` só retén un descriptor de `inotify` non bloqueante e un identificador de supervisión do núcleo; os nomes dos eventos resólvense a partir dos bytes orixinais; `open_pidfd` e `reap_pidfd` esperan a saída do proceso fillo mediante `pidfd`, con retroceso a `waitpid` en núcleos antigos.

## Control por características

| Nome da característica | Actívase xunto  | Capacidade engadida                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Característica por defecto baleira | Ningunha      | `LinuxSysError`, módulo `topo` (topoloxía, afinidade a CPU, reloxo monótono)                                |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Ningunha         | Característica baleira; as constantes `SOL_TLS`, `TCP_ULP`, `TLS_*`, as estruturas de chave de rexistro e `install_ktls_key` compílanse sempre en Linux |
| `proc`    | Ningunha         | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Ningunha         | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` e a reexportación de `POSIX_SUPPORTED`                                |
| `watch`   | Ningunha         | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Os obxectivos non Linux só compilan o módulo de erros e `LinuxSysError`; o resto dos módulos exclúsense todos mediante `cfg`; a crate segue compilando correctamente, o que facilita a inspección por fatiamento de todo o espazo de traballo.

## Disposición de ficheiros

- `src/lib.rs`: organización de módulos e control por características.
- `src/error.rs`: `LinuxSysError` e a conversión a `IoError`.
- `src/topo.rs`: máscara de afinidade, análise de sysfs para núcleos grandes e pequenos e NUMA, afinidade a CPU, `parse_cpu_list`, CPU actual, `LinuxTopo`, `LinuxClock` e `mono_now_ns`.
- `src/eventfd.rs`: creación e esvaziado do contador de desperte compartido entre as dúas backends de Linux.
- `src/volume.rs`: xeometría de blocos de volume e detección de rebatido de maiúsculas/minúsculas, compartidos polo escaneo por lotes de directorios e os instantes de montaxe.
- `src/ktls.rs`: constantes de TLS de núcleo, estruturas de chave de rexistro, `probe_kernel_tls` e `install_ktls_key` (compílase sempre en Linux; a característica `ktls` mantense baleira para preservar a ortogonalidade do grao de dependencias).
- `src/signal.rs`: manexador de `sigaction`, slots de descriptores de desperte, rexistro a nivel de proceso e mans de sinais (característica `signal`).
- `src/fs_bulk.rs`: escaneo por lotes con `getdents64` e metadatos de `statx` (característica `fs`).
- `src/proc.rs`: derivación sen condicións de carreira mediante `fork`/`execve`, lista branca de descriptores e entrega de sinais (característica `proc`).
- `src/shm.rs`: aloctación, importación e mapeo da memoria compartida sellada con `memfd` (característica `shm`).
- `src/watch.rs`: vixilancia de directorios con `inotify`, agardo pola saída do proceso con `pidfd` e máscara de sondeo de descriptor en bruto (característica `watch`); `drive_dir_watch`, `wait_proc_exit` e `wait_raw_fd` unifican as únicas diferenzas restantes nos fluxos de agardo entre os dous backends de Linux.
- `src/mount.rs`: instante de `/proc/self/mountinfo`, diferencial ordenado e monitorización de montaxes (característica `watch`).

## Uso e interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Devolve só os núcleos lóxicos permitidos pola máscara de afinidade do núcleo; as restricións de cpuset de contedores e taskset téñense en conta de forma natural.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Liga o fío actual e verifica por lectura.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Reloxo monótono en nanosegundos; o orixe é arbitrario; só comparable con lecturas do mesmo reloxo.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topoloxía e reloxo

`probe_cpu_li` devolve os núcleos lóxicos permitidos; `LinuxTopo` e `LinuxClock` implementan respectivamente `Topology` e `Clock`. `pin_current` liga o fío; `confine_current` limita o fío a un conxunto de núcleos mantendo flexibilidade de planificación; `pin_verify` verifica por lectura.

### TLS de núcleo

`TlsCryptoInfo` e as chaves de rexistro de envío e recepción seguen a disposición de `linux/tls.h`; `probe_kernel_tls` almacena nunha caché un único resultado de sondeaxe; `install_ktls_key` instala a chave nun socket.

### Monitorización de directorios e procesos

`LinuxDirWatch::open` crea a supervisión con `inotify`; `drain_event_li` resolve os eventos a partir dos bytes orixinais; `open_pidfd` e `reap_pidfd` esperan a saída do proceso fillo, con retroceso a `waitpid` en núcleos antigos.

### Memoria compartida

`shm_create` aloca mediante `memfd_create` e sella con `F_SEAL_SHRINK`; `shm_from_raw` verifica a validez do descriptor antes de asumilo.
