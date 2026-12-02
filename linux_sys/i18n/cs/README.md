# hio_linux_sys

Základní vrstva linuxových systémových primitiv pro hio runtime, sdílená jak dokonovacím `io_uring` backendem, tak readiness `epoll` backendem: detekce topologie, monotonní hodiny, jádrový TLS, hromadné skenování adresářů, derivace procesů, anonymní sdílená paměť, signálový modul a monitorování souborů a procesů pomocí `inotify` a `pidfd`.

Dva linuxové backends mají odlišný mechanismus dokončení, ale systémová volání na spodní úrovni jsou téměř identická. Primitiva jsou centralizována na jednom místě – backends si ponechávají pouze udalostní cyklus a vazbu na kontrakt, rozdíly mezi jádry se vyjadřují pomocí `cfg` a feature gate.

## Klíčové vlastnosti

- Topologie se přečte najednou: `probe_cpu_li` čte pouze afinitní masky a sysfs atributy hlášené jádrem, limity kontejnerového cpuset a `taskset` se tak přirozeně aplikují; big.LITTLE jádra, NUMA uzly i SMT vrstvy se parsuji současně, `LinuxTopo` a `LinuxClock` přímo implementují `Topology` a `Clock`.
- Separace CPU pinning a hodin: `pin_current` nastaví afinitní masku a pamětovou strategii, `confine_current` omezí vlákno na sadu CPU s flexibilitou plánování, `pin_verify` ověří, zda je aktuální vlákno vázáno pouze na cílové CPU, `mono_now_ns` přečte `CLOCK_MONOTONIC` v nanosekundách.
- Jádrový TLS se mapuje 1:1 na jádrový ABI: `TlsCryptoInfo` a tři struktury záznamových klíčů jsou uspořádány bajt po bajtu dle `linux/tls.h`, rozměry, zarovnání a posuny se ověřují kompilačními asserty, bajty klíčů se při destrukci nulují volatile zapisem. `probe_kernel_tls` v procesu uloží výsledek detekce do cache; po úspěšné instalaci klíče se pokusí aktivovat `TLS_TX_ZEROCOPY_RO` (5.19+) a `TLS_RX_EXPECT_NO_PAD` (6.0+), odmítnutí starším jádrem nebrání instalaci.
- Procesový signálový modul: `sigaction` handler pouze inkrementuje bezzámkové generační počítadlo a zapíše do registrovaného probuzovacího deskriptoru; `LinuxSignalState` podle generace zapíše dodání do čakacích bitů, instalace `0 -> 1` a obnovení `1 -> 0` sdílejí jediný procesový handler.
- Jednocestné skenování adresáře: `read_dir_bulk` v jednom adresářovém deskriptoru cykluje `getdents64`, každý záznam doplní metadatami pomocí `statx` na stejném deskriptoru, starší jádro přepne na `fstatat`; `volume_info` určí kapacitu a case-folding pomocí `statfs` a `FS_IOC_GETFLAGS`.
- Derivace procesů bez závodních podmínek: vyhledávání cest, sloučení prostředí, kódování argumentů, validace dědívaných deskriptorů a napojení standardních proudů se provede před `fork`; dceřiný proces volá pouze asynchronně signálově bezpečné systémová volání, selhání `execve` se vrací přes close-on-exec chybový pipe a dceřiný proces se sbírá.
- Zapečetěná anonymní sdílená paměť: `shm_create` alokuje pomocí `memfd_create` a zapečetí `F_SEAL_SHRINK`, čímž se vyhná kolizím jmen v `/dev/shm` a zbytkům po pádu; `shm_from_raw` před převzetím vlastnictví nejprve zkontroluje platnost deskriptoru.
- Jedno-deskriptorové monitorování: `LinuxDirWatch` drží pouze jeden neblokující `inotify` deskriptor a jeden jádrový watch ID, názvy udalostí se parsuji z raw bajtů; `open_pidfd` a `reap_pidfd` čekají na ukončení dceřiného procesu pomocí `pidfd`, starší jádro přepne na `waitpid`.

## Feature gate

| Název feature | Souvisle aktivuje | Přidané funkce                                                                                   |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Výchozí prázdný feature | – | `LinuxSysError`, modul `topo` (topologie, CPU pinning, monotonní hodiny)                        |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | –               | Prázdný feature; konstanty `SOL_TLS`, `TCP_ULP`, `TLS_*`, struktury záznamových klíčů a `install_ktls_key` se na Linuxu vždy kompilují |
| `proc`    | –               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | –               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` a přeexportovaný `POSIX_SUPPORTED`                           |
| `watch`   | –               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Na nelinuxových cílech se kompiluje pouze modul chyb a `LinuxSysError`, všechny ostatní moduly vyloučí `cfg`, crate se nadále staví bez problémů, což usnadňuje kontrolu celého workspace nařízováním.

## Rozložení souborů

- `src/lib.rs`: organizace modulů a feature gate.
- `src/error.rs`: `LinuxSysError` a konverze do `IoError`.
- `src/topo.rs`: afinitní masky, parsování big.LITTLE a NUMA přes sysfs, CPU pinning, `parse_cpu_list`, aktuální CPU, `LinuxTopo`, `LinuxClock` a `mono_now_ns`.
- `src/eventfd.rs`: vytvoření a vyprazdňování probuzovacího počítadla sdíleného oběma linuxovými backends.
- `src/volume.rs`: detekce blokové geometrie svazku a case-folding, sdíleno hromadným skenováním adresářů a snímkem připojení.
- `src/ktls.rs`: konstanty jádrového TLS, struktury záznamových klíčů, `probe_kernel_tls` a `install_ktls_key` (na Linuxu se vždy kompilují, feature `ktls` zůstává prázdný pro ortogonalitu grafu závislostí).
- `src/signal.rs`: `sigaction` handler, sloty probuzovacích deskriptorů, procesový rejstřík a signálové úchyty (feature `signal`).
- `src/fs_bulk.rs`: hromadné skenování přes `getdents64` a metadata přes `statx` (feature `fs`).
- `src/proc.rs`: bezzávodné `fork`/`execve` derivace, bílá lista deskriptorů a dodávání signálů (feature `proc`).
- `src/shm.rs`: alokace, import a mapování zapečetěné `memfd` sdílené paměti (feature `shm`).
- `src/watch.rs`: `inotify` sledování adresářů, čekání na ukončení procesu pomocí `pidfd` a maska pro pollování surového deskriptoru (funkce `watch`); `drive_dir_watch`, `wait_proc_exit` a `wait_raw_fd` shromažďují zbývající rozdíly v postupech čekání mezi dvěma linuxovými backendy.
- `src/mount.rs`: snímek `/proc/self/mountinfo`, seřazený dif a monitorování připojení (feature `watch`).

## Použití a rozhraní

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Vrací pouze logická jádra povolená jádrem afinitní maskou, limity kontejnerového cpuset a taskset se aplikují přirozeně.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Váže aktuální vlákno a provede zpětné ověření.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotonní nanosekundové hodiny, počátek libovolný, srovatelné pouze s četby stejného hodinného zdroje.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologie a hodiny

`probe_cpu_li` vrátí povolená logická jádra; `LinuxTopo` a `LinuxClock` implementují resp. `Topology` a `Clock`. `pin_current` váže vlákno, `confine_current` omezí vlákno na sadu jader s flexibilitou plánování, `pin_verify` provede zpětné ověření.

### Jádrový TLS

`TlsCryptoInfo` a přenosové záznamové klíče jsou uspořádány dle `linux/tls.h`, `probe_kernel_tls` uloží výsledek detekce do cache, `install_ktls_key` nainstaluje klíč na soketu.

### Monitorování adresářů a procesů

`LinuxDirWatch::open` vytvoří `inotify` monitor, `drain_event_li` parsuje udalosti z raw bajtů; `open_pidfd` a `reap_pidfd` čekají na ukončení dceřiného procesu, starší jádro přepne na `waitpid`.

### Sdílená paměť

`shm_create` alokuje pomocí `memfd_create` a zapečetí `F_SEAL_SHRINK`, `shm_from_raw` před převzetím deskriptoru nejprve zkontroluje jeho platnost.
