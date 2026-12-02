# hio_linux_sys

Fondamenta di primitivi di sistema esclusivamente per Linux per il runtime hio, condivise tra il backend di completamento `io_uring` e il backend di readiness `epoll`: rilevamento della topologia, clock monotono, TLS di kernel, scansione batch di directory, fork di processi, memoria condivisa anonima, motore di segnali e monitoraggio di file e processi basato su `inotify` e `pidfd`.

I due backend Linux hanno meccanismi di completamento diversi, ma le syscall sottostanti sono pressoché identiche. Centralizzare questi primitivi in un unico punto consente ai backend di mantenere solo il ciclo di eventi e l'adesione ai contratti, mentre le differenze tra kernel vengono espresse tramite `cfg` e feature gate.

## Caratteristiche principali

- Lettura topologica in un solo passaggio: `probe_cpu_li` legge solo la mask di affinità riportata dal kernel e gli attributi sysfs; i vincoli di cpuset di container e `taskset` sono efficaci per natura; core grandi/piccoli, nodi NUMA e gruppi SMT vengono analizzati insieme, e `LinuxTopo` e `LinuxClock` implementano direttamente `Topology` e `Clock`.
- Separazione tra pinning e clock: `pin_current` imposta la mask di affinità e la policy di memoria, `confine_current` confina il thread su un insieme di CPU preservando l'elasticità di scheduling, `pin_verify` verifica che il thread corrente sia vincolato solo alla CPU di destinazione, `mono_now_ns` legge i nanosecondi di `CLOCK_MONOTONIC`.
- TLS di kernel: mappatura diretta dell'ABI del kernel. `TlsCryptoInfo` e le tre strutture di record key seguono il layout byte-a-byte di `linux/tls.h`; dimensioni, allineamento e offset sono validati da assert a tempo di compilazione; i byte delle chiavi vengono azzerati con write volatile alla distruzione. `probe_kernel_tls` fa caching in-process del risultato di una singola sonda; dopo l'installazione riuscita di una chiave tenta di abilitare `TLS_TX_ZEROCOPY_RO` (5.19+) e `TLS_RX_EXPECT_NO_PAD` (6.0+); il rifiuto da parte di kernel più vecchi non compromette l'installazione.
- Motore di segnali a livello di processo: il handler `sigaction` incrementa solo un contatore di generazione lock-free e scrive nel wakeup descriptor già registrato; `LinuxSignalState` lancia in latch la consegna alla generazione corrente sul bit pending; l'installazione `0 -> 1` e il ripristino `1 -> 0` condividono un'unica disposizione a livello di processo.
- Scansione di directory in un solo passaggio: `read_dir_bulk` esegue un loop su `getdents64` usando un unico descrittore di directory, arricchendo ogni entry con i metadati tramite `statx` sullo stesso descrittore; kernel più vecchi passano a `fstatat`; `volume_info` usa `statfs` e `FS_IOC_GETFLAGS` per determinare lo spazio e la case folding.
- Fork di processo senza race: ricerca del percorso, merging dell'ambiente, encoding dei parametri, validazione dei descrittori ereditati e wiring dei flussi standard avvengono prima di `fork`; il figlio esegue solo syscall async-signal-safe, un fallimento di `execve` viene restituito tramite un pipe di errore close-on-exec e il figlio viene reaped.
- Memoria condivisa anonima sigillata: `shm_create` alloca con `memfd_create` e la sigilla con `F_SEAL_SHRINK`, evitando conflitti di naming su `/dev/shm` e residui da crash; `shm_from_raw` verifica la validità del descrittore prima di assumerne la ownership.
- Watch a descrittore singolo: `LinuxDirWatch` mantiene solo un descrittore `inotify` non bloccante e un identificatore di watch del kernel; i nomi evento vengono parsati sui byte grezzi; `open_pidfd` e `reap_pidfd` aspettano la terminazione di un figlio tramite `pidfd`, con fallback su `waitpid` per kernel più vecchi.

## Feature gate

| Feature    | Attiva anche     | Nuove capacità                                                                                 |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Feature vuota predefinita | Nessuno | `LinuxSysError`, modulo `topo` (topologia, pinning, clock monotono)                          |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Nessuno          | Feature vuota; costanti `SOL_TLS`, `TCP_ULP`, `TLS_*`, strutture di record key e `install_ktls_key` sempre compilate su Linux |
| `proc`    | Nessuno          | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Nessuno          | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` e `POSIX_SUPPORTED` ri-esportato                              |
| `watch`   | Nessuno          | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Le target non Linux compilano solo il modulo di errore e `LinuxSysError`; tutti gli altri moduli sono esclusi tramite `cfg`. La crate resta compilabile, facilitando la verifica di slicing sull'intero workspace.

## Layout dei file

- `src/lib.rs`: organizzazione dei moduli e feature gate.
- `src/error.rs`: `LinuxSysError` e la conversione verso `IoError`.
- `src/topo.rs`: mask di affinità, parsing di core grandi/piccoli e NUMA da sysfs, pinning, `parse_cpu_list`, CPU corrente, `LinuxTopo`, `LinuxClock` e `mono_now_ns`.
- `src/eventfd.rs`: creazione e drain del contatore di wakeup condiviso dai due backend Linux.
- `src/volume.rs`: geometria dei blocchi del volume e rilevamento della case folding, condivisa tra scansione batch di directory e snapshot dei mount.
- `src/ktls.rs`: costanti TLS di kernel, strutture di record key, `probe_kernel_tls` e `install_ktls_key` (sempre compilate su Linux; la feature `ktls` resta vuota per preservare l'ortogonalità del grafo dipendenze).
- `src/signal.rs`: handler `sigaction`, slot del descrittore di wakeup, registro a livello di processo e handle di segnale (feature `signal`).
- `src/fs_bulk.rs`: scansione batch con `getdents64` e metadati `statx` (feature `fs`).
- `src/proc.rs`: fork/execve senza race, whitelist dei descrittori e consegna di segnali (feature `proc`).
- `src/shm.rs`: alloc, import e mapping di memoria condivisa sigillata con `memfd` (feature `shm`).
- `src/watch.rs`: monitoraggio delle directory tramite `inotify`, attesa della terminazione del processo tramite `pidfd` e maschera di polling del descrittore grezzo (feature `watch`); `drive_dir_watch`, `wait_proc_exit` e `wait_raw_fd` raccolgono le sole differenze rimaste nei flussi di attesa tra i due backend Linux.
- `src/mount.rs`: snapshot di `/proc/self/mountinfo`, diff ordinato e watch di mount (feature `watch`).

## Utilizzo e interfaccia

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Restituisce solo i core logici consentiti dalla mask di affinità del kernel; i vincoli di cpuset di container e taskset sono efficaci per natura.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Pina il thread corrente ed esegue una verifica di lettura.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Clock monotono in nanosecondi; origine arbitraria, confrontabile solo con letture dello stesso clock.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologia e clock

`probe_cpu_li` restituisce i core logici consentiti; `LinuxTopo` e `LinuxClock` implementano rispettivamente `Topology` e `Clock`. `pin_current` pina il thread, `confine_current` lo confina su un insieme di core preservando l'elasticità di scheduling, `pin_verify` esegue una verifica di lettura.

### TLS di kernel

`TlsCryptoInfo` e le record key di TX/RX seguono il layout di `linux/tls.h`; `probe_kernel_tls` fa caching del risultato di una singola sonda, `install_ktls_key` installa la chiave sul socket.

### Monitoraggio di directory e processi

`LinuxDirWatch::open` crea un watch `inotify`; `drain_event_li` parsea gli eventi sui byte grezzi; `open_pidfd` e `reap_pidfd` aspettano la terminazione di un figlio, con fallback su `waitpid` per kernel più vecchi.

### Memoria condivisa

`shm_create` alloca con `memfd_create` e sigilla con `F_SEAL_SHRINK`; `shm_from_raw` verifica la validità del descrittore prima di assumerne il possesso.
