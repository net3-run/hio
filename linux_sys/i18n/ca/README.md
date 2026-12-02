# hio_linux_sys

La base de primitives de sistema exclusives de Linux per a l'execució de hio, compartida pel dorsal de completament `io_uring` i el dorsal de llestesa `epoll`: detecció de topologia, rellotge monòton, TLS de nucli, escaneig massiu de directoris, derivació de processos, memòria compartida anònima, motor de senyals, i vigilància de fitxers i processos basada en `inotify` i `pidfd`.

Els dos dorsals de Linux tenen mecanismes de completament diferents, però les crides de sistema subjacents són gairebé idèntiques. Aquestes primitives es concentren en un sol lloc; els dorsals només mantenen el bucle d'esdeveniments i l'enllaç del contracte, i les diferències de nucli s'expressen mitjançant `cfg` i control de característiques.

## Característiques principals

- Topologia llegida en un sol pas: `probe_cpu_li` només llegeix la màscara d'affinitat i les propietats de sysfs informades pel nucli; les restriccions de cpuset del contenidor i `taskset` són vàlides per defecte; les grans i petites nuclis, els nodes NUMA i els grups SMT de mateix nucli s'analitzen conjuntament; `LinuxTopo` i `LinuxClock` implementen directament `Topology` i `Clock`.
- Separació d'encobrament de nucli i rellotge: `pin_current` configura la màscara d'affinitat i la política de memòria, `confine_current` restringeix el fil a un conjunt de CPUs conservant l'elasticitat de programació, `pin_verify` verifica que el fil actual estigui només lligat al CPU objectiu, i `mono_now_ns` llegeix `CLOCK_MONOTONIC` en nanosegons.
- El TLS de nucli reflectia la ABI del nucli tal qual: `TlsCryptoInfo` i les tres estructures de clau de registre es disposen byte a byte segons `linux/tls.h`; la mida, l'alineament i la desviació es verifiquen amb assertions en temps de compilació, i els bytes de clau es posen a zero amb escriptura volátil en la destrucció. `probe_kernel_tls` desa a memòria cau el resultat d'una sola detecció dins del procés; després d'instal·lar la clau amb èxit, s'intenta activar `TLS_TX_ZEROCOPY_RO` (5.19+) i `TLS_RX_EXPECT_NO_PAD` (6.0+); el rebuig d'un nucli antic no afecta la instal·lació.
- Motor de senyals a nivell de procés: el gestor `sigaction` només incrementa un comptador generacional sense pany i escriu al descriptor de despertador registrat; `LinuxSignalState` reté la lliurament per generació al bit pendient, i la instal·lació `0 -> 1` i la restitució `1 -> 0` comparteixen un únic tractament de procés.
- Escaneig de directoris en un sol pas: `read_dir_bulk` itera `getdents64` sobre un únic descriptor de directori; cada entrada completa la metadada amb `statx` al mateix descriptor, amb retrocés a `fstatat` en nuclis antics; `volume_info` determina l'espai i el plegament de majúscules/minúscules mitjançant `statfs` i `FS_IOC_GETFLAGS`.
- Derivació de processos sense condicions de carrera: la cerca de camí, la fusió de l'entorn, la codificació de paràmetres, la validació de descriptors heretats i la connexió dels fluxos estàndard es fan abans de `fork`; el procés fill només utilitza crides de sistema segures per a senyals asíncrons, i el fracàs de `execve` es retorna mitjançant un tub d'error close-on-exec i es recull el fill.
- Memòria compartida anònima sel·lada: `shm_create` assigna mitjançant `memfd_create` i la sela amb `F_SEAL_SHRINK`, evitant conflictes de nom a `/dev/shm` i residus de fallada; `shm_from_raw` verifica la validesa del descriptor abans de prendre'n la propietat.
- Vigilància amb un sol descriptor: `LinuxDirWatch` manté només un descriptor `inotify` no bloquejant i un identificador de vigilància de nucli; els noms d'esdeveniments s'analitzen en bytes cruss; `open_pidfd` i `reap_pidfd` esperen la sortida del procés fill mitjançant `pidfd`, amb retrocés a `waitpid` en nuclis antics.

## Control de característiques

| Nom de característica | Activació conjunta | Nova capacitat                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Característica buida per defecte | Cap | `LinuxSysError`, mòdul `topo` (topologia, encobrament de nucli, rellotge monòton)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Cap               | Característica buida; les constants `SOL_TLS`, `TCP_ULP`, `TLS_*`, les estructures de clau de registre i `install_ktls_key` es compilen sempre a Linux |
| `proc`    | Cap               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Cap               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` i la reexportació de `POSIX_SUPPORTED`                        |
| `watch`   | Cap               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Els objectius no Linux només compilen el mòdul d'errors i `LinuxSysError`; tots els altres mòduls s'exclouen amb `cfg`, i el crate continua compilant correctament, cosa que facilita la inspecció per fites de tot l'espai de treball.

## Disposició de fitxers

- `src/lib.rs`: organització de mòduls i control de característiques.
- `src/error.rs`: `LinuxSysError` i la conversió a `IoError`.
- `src/topo.rs`: màscara d'affinitat, anàlisi de grans i petites nuclis i NUMA de sysfs, encobrament de nucli, `parse_cpu_list`, CPU actual, `LinuxTopo`, `LinuxClock` i `mono_now_ns`.
- `src/eventfd.rs`: creació i buidat del comptador de despertador compartit pels dos dorsals de Linux.
- `src/volume.rs`: geometria de blocs de la unitat i detecció de plegament de majúscules/minúscules, compartit entre l'escaneig massiu de directoris i les instantànies de muntatge.
- `src/ktls.rs`: constants de TLS de nucli, estructures de clau de registre, `probe_kernel_tls` i `install_ktls_key` (sempre compilat a Linux; la característica `ktls` es manté buida per preservar l'ortogonalitat del graf de dependències).
- `src/signal.rs`: gestor `sigaction`, llocs de descriptor de despertador, registre a nivell de procés i mànigues de senyals (característica `signal`).
- `src/fs_bulk.rs`: escaneig massiu amb `getdents64` i metadades `statx` (característica `fs`).
- `src/proc.rs`: derivació `fork`/`execve` sense condicions de carrera, llista blanca de descriptors i lliurament de senyals (característica `proc`).
- `src/shm.rs`: assignació, importació i mapeig de memòria compartida sel·lada amb `memfd` (característica `shm`).
- `src/watch.rs`: monitorització de directoris amb `inotify`, espera de sortida de procés amb `pidfd` i màscara de sondeig de descriptors raw (tret `watch`); `drive_dir_watch`, `wait_proc_exit` i `wait_raw_fd` unifiquen les diferències restants en el flux d'espera dels dos backends de Linux.
- `src/mount.rs`: instantània de `/proc/self/mountinfo`, diferenciació ordenada i vigilància de muntatges (característica `watch`).

## Ús i interfície

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Només retorna els nuclis lògics permesos per la màscara d'affinitat del nucli; el cpuset del contenidor i taskset són vàlids per defecte.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Lliga el fil actual i verifica amb rellegida.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Rellotge monòton en nanosegons; l'origen és arbitrari; només es pot comparar amb lectures del mateix rellotge.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologia i rellotge

`probe_cpu_li` retorna els nuclis lògics permesos; `LinuxTopo` i `LinuxClock` implementen respectivament `Topology` i `Clock`. `pin_current` lliga el fil, `confine_current` restringeix el fil a un conjunt de nuclis conservant l'elasticitat de programació, i `pin_verify` verifica amb rellegida.

### TLS de nucli

`TlsCryptoInfo` i les claus de registre de rebuda i enviament es disposen segons `linux/tls.h`; `probe_kernel_tls` desa a memòria cau el resultat d'una sola detecció, i `install_ktls_key` instal·la la clau al socket.

### Vigilància de directoris i processos

`LinuxDirWatch::open` crea la vigilància `inotify`, `drain_event_li` analitza els esdeveniments en bytes cruss; `open_pidfd` i `reap_pidfd` esperen la sortida del procés fill, amb retrocés a `waitpid` en nuclis antics.

### Memòria compartida

`shm_create` assigna amb `memfd_create` i sela amb `F_SEAL_SHRINK`; `shm_from_raw` verifica la validesa abans de prendre el descriptor.
