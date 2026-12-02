# hio_linux_sys

Fundamentul de primitive de sistem exclusive Linux pentru timpul de rulare hio, partajat de backendul complet bazat pe `io_uring` și backendul de gatașe bazat pe `epoll`: detectarea topologiei, ceasul monoton, TLS-ul de nucleu, scanarea în masă a directorului, derivarea de procese, memoria partajată anonimă, motorul de semnale, precum și monitorizarea fișierelor și a proceselor bazată pe `inotify` și `pidfd`.

Cele două backend-uri Linux au mecanisme de finalizare diferite, dar apelurile de sistem de sub ele sunt aproape identice. Aceste primitive sunt centralizate într-un singur loc; backend-urile păstrează doar bucla de evenimente și legarea contractelor, iar diferențele de nucleu sunt exprimate prin `cfg` și porțile de funcții.

## Caracteristici principale

- Topologia este citită integral într-o singură tură: `probe_cpu_li` citește doar masca de afinitate raportată de nucleu și atributele sysfs; restricțiile cpuset ale contenerului și cele ale `taskset` se aplică implicit. Nucleele mari/mici, nodurile NUMA și grupurile SMT de același nucleu sunt analizate împreună; `LinuxTopo` și `LinuxClock` implementează direct `Topology` și `Clock`.
- Decuplarea legării de nucleu de ceas: `pin_current` setează masca de afinitate și politica de memorie, `confine_current` limitează firul la un set de CPU-uri păstrând flexibilitatea de programare, `pin_verify` verifică dacă firul curent este legat exclusiv de CPU-urile țintă, iar `mono_now_ns` citește nanosecundele `CLOCK_MONOTONIC`.
- TLS-ul de nucleu reflectă ABI-ul de nucleu la nivel de octet: `TlsCryptoInfo` și cele trei structuri de chei de înregistrare sunt așezate octet cu octet conform `linux/tls.h`; dimensiunea, alinierea și deplasările sunt validate prin aserțiuni la compilare, iar octeții cheii sunt ștegși prin scrieri volatile la distrugere. `probe_kernel_tls` memorează în proces rezultatul unei singure detectări; după instalarea reușită a cheii, se încearcă activarea `TLS_TX_ZEROCOPY_RO` (5.19+) și `TLS_RX_EXPECT_NO_PAD` (6.0+); respingerea din partea unui nucleu mai vechi nu afectează instalarea.
- Motor de semnale la nivel de proces: managerul `sigaction` incrementează doar un contor de generație fără blocare și scrie în descriptorul de trezire înregistrat; `LinuxSignalState` blochează livrarea pe biții de așteptare conform generației; instalarea `0 -> 1` și restaurarea `1 -> 0` partajând un singur mecanism de procesare a procesului.
- Scanare a directorului într-o singură tură: `read_dir_bulk` iterează `getdents64` pe un descriptor de director, fiecare intrare completează metadatele prin `statx` pe același descriptor, cu recul la `fstatat` pe nucleele vechi; `volume_info` determină spațiul și împăturirea majusculel pe baza `statfs` și `FS_IOC_GETFLAGS`.
- Derivare a proceselor fără condiții de cursă: căutarea în cale, fuzionarea mediului, codarea parametrilor, validarea descriptorilor moșteniți și conectarea fluxurilor standard se finalizează înainte de `fork`; procesul fiu utilizează doar apeluri de sistem sigure pentru semnalele asincrone, eșecul `execve` este transmis prin pipa de eroare cu close-on-exec, iar procesul fiu este recuperat.
- Memorie partajată anonimă sigilată: `shm_create` alocă prin `memfd_create` și sigilează cu `F_SEAL_SHRINK`, evitând conflictele de nume pe `/dev/shm` și resturile după eșec; `shm_from_raw` verifică validitatea descriptorului înainte de preluarea proprietății.
- Monitorizare cu un singur descriptor: `LinuxDirWatch` păstrează doar un descriptor `inotify` nebloquant și un identificator de watch din nucleu; numele evenimentelor sunt analizate pe octeți brute. `open_pidfd` și `reap_pidfd` așteaptă ieșirea procesului fiu prin `pidfd`, cu recul la `waitpid` pe nucleele vechi.

## Porți de funcții

| Nume funcție    | Activat implicit         | Capacitate nouă                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Funcție implicită goală | Niciuna              | `LinuxSysError`, modulul `topo` (topologie, legare de nucleu, ceas monoton)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Niciuna               | Funcție goală; constantele `SOL_TLS`, `TCP_ULP`, `TLS_*`, structurile de chei de înregistrare și `install_ktls_key` se compilează întotdeauna pe Linux |
| `proc`    | Niciuna               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Niciuna               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` și `POSIX_SUPPORTED` reexportat                                |
| `watch`   | Niciuna               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Pentru țintele non-Linux se compilează doar modulul de erori și `LinuxSysError`; toate celelalte module sunt excluse prin `cfg`, iar crate-ul se construiește normal, facilitând verificarea prin tăieturi pe tot spațiul de lucru.

## Dispoziția fișierelor

- `src/lib.rs`: organizarea modulelor și porțile de funcții.
- `src/error.rs`: `LinuxSysError` și conversia spre `IoError`.
- `src/topo.rs`: masca de afinitate, analiza nucleei mari/mici și NUMA din sysfs, legarea de nucleu, `parse_cpu_list`, CPU-ul curent, `LinuxTopo`, `LinuxClock` și `mono_now_ns`.
- `src/eventfd.rs`: crearea și golirea numărătorului de trezire, partajat de cele două backend-uri Linux.
- `src/volume.rs`: geometria de bloc a volumului și detectarea împăturirii majusculel, partajate de scanarea în masă a directorului și instantaneele de montare.
- `src/ktls.rs`: constantele TLS de nucleu, structurile de chei de înregistrare, `probe_kernel_tls` și `install_ktls_key` (se compilează întotdeauna pe Linux; funcția `ktls` rămâne goală pentru a menține ortogonalitatea grafului de dependențe).
- `src/signal.rs`: managerele `sigaction`, sloturile pentru descriptori de trezire, registrul la nivel de proces și mânerurile de semnal (funcția `signal`).
- `src/fs_bulk.rs`: scanare în masă cu `getdents64` și metadate `statx` (funcția `fs`).
- `src/proc.rs`: derivare fără condiții de cursă prin `fork`/`execve`, lista albă a descriptorilor și livrarea semnalului (funcția `proc`).
- `src/shm.rs`: alocarea, importul și maparea memoriei partajate sigilate cu `memfd` (funcția `shm`).
- `src/watch.rs`: monitorizarea directorului cu `inotify`, așteptarea ieșirii procesului cu `pidfd` și masca de polling a descriptorului brut (caracteristica `watch`); `drive_dir_watch`, `wait_proc_exit` și `wait_raw_fd` reunesc singurele diferențe rămase în fluxul de așteptare dintre cele două backend-uri Linux.
- `src/mount.rs`: instantanee `/proc/self/mountinfo`, diferențiere prin sortare și monitorizarea montărilor (funcția `watch`).

## Utilizare și interfață

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Returnează doar nucleele logice permise de masca de afinitate a nucleului; restricțiile cpuset ale contenerului și taskset se aplică implicit.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Leagă firul curent și verifică prin lectură.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Ceas monoton în nanosecunde, origine arbitrară; se poate compara doar cu citiri de pe același ceas.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologie și ceas

`probe_cpu_li` returnează nucleele logice permise; `LinuxTopo` și `LinuxClock` implementează respectiv `Topology` și `Clock`. `pin_current` leagă firul, `confine_current` limitează firul la un set de nuclee păstrând flexibilitatea de programare, iar `pin_verify` verifică prin lectură.

### TLS de nucleu

`TlsCryptoInfo` și cheile de înregistrare de transmitere/recepție sunt așezate conform `linux/tls.h`; `probe_kernel_tls` memorează rezultatul unei singure detectări, iar `install_ktls_key` instalează cheia pe socket.

### Monitorizarea directorului și a proceselor

`LinuxDirWatch::open` creează o monitorizare `inotify`, iar `drain_event_li` analizează evenimentele pe octeți brute; `open_pidfd` și `reap_pidfd` așteaptă ieșirea procesului fiu, cu recul la `waitpid` pe nucleele vechi.

### Memorie partajată

`shm_create` alocă prin `memfd_create` și sigilează cu `F_SEAL_SHRINK`; `shm_from_raw` verifică validitatea descriptorului înainte de preluare.
