# hio_linux_sys

Základná vrstva Linuxových systémových prím pre runtime hio, zdieľaná dokončovacím backendom `io_uring` aj pripravenostným backendom `epoll`: topologické preskúmanie, monotónne hodiny, jadro TLS, hromadné skenovanie adresárov, odvodenie procesov, anonymná zdieľaná pamäť, signálový mechanizmus a monitorovanie súborov a procesov na báze `inotify` a `pidfd`.

Dva Linuxové backendy majú odlišné dokončovacie mechanizmy, ale základné systémové volania sú takmer identické. Tieto prímy sú centralizované na jednom mieste, backendy si ponechávajú len event loop a viazanie kontraktov; rozdiely v jadre vyjadruje `cfg` a feature gate.

## Hlavné vlastnosti

- Topológia sa načíta naraz: `probe_cpu_li` číta len afinitnú masku a vlastnosti sysfs reportované jadrom, obmedzenia kontajnerového cpuset a `taskset` platia automaticky; veľké a malé jadrá, NUMA uzly a SMT skupiny rovnakého jadra sa analyzujú spolu, `LinuxTopo` a `LinuxClock` priamo implementujú `Topology` a `Clock`.
- Viazanie jadier a hodiny sú oddelené: `pin_current` nastaví afinitnú masku a stratégiu pamäte, `confine_current` obmedzí vlákno na skupinu CPU s ponechaním flexibility plánovania, `pin_verify` overí, či sa aktuálne vlákno viaže len na cieľové CPU, `mono_now_ns` číta `CLOCK_MONOTONIC` v nanosekundách.
- Jadro TLS mapuje jadro ABI 1:1: `TlsCryptoInfo` a tri štruktúry záznamových kľúčov sú usporiadané bajt po baji podľa `linux/tls.h`, veľkosť, zarovnanie a ofsety overujú kompilačné asserty; bajty kľúčov sa pri deštrukcii vynulujú volatile zápisom. `probe_kernel_tls` uloží do cache výsledok jedného preskúmania v procese; po úspešnej inštalácii kľúča sa s maximálnym úsilím aktivuje `TLS_TX_ZEROCOPY_RO` (5.19+) a `TLS_RX_EXPECT_NO_PAD` (6.0+), zamietnutie starším jadrom neovplyvňuje inštaláciu.
- Procesový signálový mechanizmus: spracovateľ `sigaction` len inkrementuje bezuzemkovú generačnú hodnotu a zapisuje do registrovaného wake-up deskriptora; `LinuxSignalState` podľa generácie uchováva doručenie do čakajúcich bitov, inštalácia `0 -> 1` a obnovenie `1 -> 0` zdieľajú jedno procesové rozporiadenie.
- Jeden prechod skenovania adresára: `read_dir_bulk` v cykle vola `getdents64` na jednom adresárovom deskriptore, každý záznam doplní metadáta pomocou `statx` na tom istom deskriptore; staršie jadrá spadnú na `fstatat`. `volume_info` určuje kapacitu a case folding cez `statfs` a `FS_IOC_GETFLAGS`.
- Odvodenie procesov bez pretekania: vyhľadávanie cesty, zlúčenie prostredia, kódovanie parametrov, overenie dedičenských deskriptorov a pripojenie štandardných prúdov sa vykonajú pred `fork`; dcérsky proces používa len asynchrónne signálové bezpečné systémové volania, zlyhanie `execve` sa vráti cez close-on-exec chybový potok a dcérsky proces sa zlikviduje.
- Utesnená anonymná zdieľaná pamäť: `shm_create` alokuje cez `memfd_create` a utesi `F_SEAL_SHRINK`, čím sa eliminujú menovacie kolízie a reziduí po páde v `/dev/shm`; `shm_from_raw` pred prevzatím vlastníctva skontroluje platnosť deskriptora.
- Monitorovanie jedným deskriptorom: `LinuxDirWatch` drží len jeden neblokovací `inotify` deskriptor a jedno jadrové watch ID, mená udalostí sa paršujú z raw bajtov; `open_pidfd` a `reap_pidfd` čakajú na ukončenie dcérskeho procesu cez `pidfd`, staršie jadrá spadnú na `waitpid`.

## Bránenie funkcií

| Názov funkcie | Spojené zapnutie | Nové schopnosti |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Štandardná prázdna feature | Žiadne | `LinuxSysError`, modul `topo` (topológia, viazanie jadier, monotónne hodiny) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls` | Žiadne | Prázdna feature; konštanty `SOL_TLS`, `TCP_ULP`, `TLS_*`, štruktúry záznamových kľúčov a `install_ktls_key` sa na Linuxe vždy kompiluje |
| `proc` | Žiadne | `proc_spawn`, `proc_kill` |
| `shm` | Žiadne | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` a prepísané `POSIX_SUPPORTED` |
| `watch` | Žiadne | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Ne-Linuxové ciele kompilujú len chybový modul a `LinuxSysError`, ostatné moduly sa vylučujú cez `cfg`; crate sa stále buduje správne, čo uľahčuje kontrolu rezu cez celý workspace.

## Štruktúra súborov

- `src/lib.rs`: organizácia modulov a bránenie funkcií.
- `src/error.rs`: `LinuxSysError` a konverzia na `IoError`.
- `src/topo.rs`: afinitná maska, analýza veľkých a malých jadier a NUMA cez sysfs, viazanie jadier, `parse_cpu_list`, aktuálne CPU, `LinuxTopo`, `LinuxClock` a `mono_now_ns`.
- `src/eventfd.rs`: vytvorenie a vyčistenie wake-up počítadla zdieľaného dvomi Linuxovými backendmi.
- `src/volume.rs`: bloková geometria zväzku a detekcia case folding, zdieľané pre hromadné skenovanie adresárov a snapshot montáže.
- `src/ktls.rs`: konštanty jadra TLS, štruktúry záznamových kľúčov, `probe_kernel_tls` a `install_ktls_key` (na Linuxe sa vždy kompiluje, feature `ktls` zostáva prázdna pre zachovanie ortogonality závislostí).
- `src/signal.rs`: spracovateľ `sigaction`, sloty wake-up deskriptorov, procesový registr a signálové úchyty (feature `signal`).
- `src/fs_bulk.rs`: hromadné skenovanie `getdents64` a metadáta `statx` (feature `fs`).
- `src/proc.rs`: odvodenie `fork`/`execve` bez pretekania, biela lista deskriptorov a doručovanie signálov (feature `proc`).
- `src/shm.rs`: alokácia, import a mapovanie utesnenej zdieľanej pamäte `memfd` (feature `shm`).
- `src/watch.rs`: sledovanie adresárov pomocou `inotify`, čakanie na ukončenie procesu pomocou `pidfd` a maska dopytovania surového deskriptora (funkcia `watch`); `drive_dir_watch`, `wait_proc_exit` a `wait_raw_fd` zhromažďujú jediné zostávajúce rozdiely v priebehu čakania medzi dvoma Linux backendmi.
- `src/mount.rs`: snapshot `/proc/self/mountinfo`, zoradený diff a monitorovanie montáže (feature `watch`).

## Použitie a rozhranie

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Vráti len logické jadrá povolené jadrovou afinitnou maskou; obmedzenia kontajnerového cpuset a taskset platia automaticky.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Viaže aktuálne vlákno a overí spätným čítaním.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotónne nanosekundové hodiny; počiatok je ľubovoľný, porovnanie len s čítaniami z tých istých hodín.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topológia a hodiny

`probe_cpu_li` vráti povolené logické jadrá; `LinuxTopo` a `LinuxClock` implementujú resp. `Topology` a `Clock`. `pin_current` viaže vlákno, `confine_current` obmedzí vlákno na skupinu jadier s ponechaním flexibility plánovania, `pin_verify` overí spätným čítaním.

### Jadro TLS

`TlsCryptoInfo` a záznamové kľúče pre odosielanie/príjem sú usporiadané podľa `linux/tls.h`, `probe_kernel_tls` uloží výsledok preskúmania do cache, `install_ktls_key` inštaluje kľúč na sokete.

### Monitorovanie adresárov a procesov

`LinuxDirWatch::open` vytvorí `inotify` monitor, `drain_event_li` paršuje udalosti z raw bajtov; `open_pidfd` a `reap_pidfd` čakajú na ukončenie dcérskeho procesu, staršie jadrá spadnú na `waitpid`.

### Zdieľaná pamäť

`shm_create` alokuje cez `memfd_create` a utesi `F_SEAL_SHRINK`, `shm_from_raw` pred prevzatím deskriptora skontroluje platnosť.
