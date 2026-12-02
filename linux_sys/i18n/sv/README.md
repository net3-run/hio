# hio_linux_sys

Linux-exklusiv systemprimitivbas för hio-runtiden, delad mellan en `io_uring`-baserad kompletionsbackend och en `epoll`-baserad readiness-backend: topologistegning, monotklocka, kärn-TLS, batchskanning av kataloger, processderiv, anonym delad minne, signalmotor samt fil- och processövervakning baserad på `inotify` och `pidfd`.

De två Linux-backendarna har olika kompletionsmekanismer, men de underliggande systemsätningsanrop är i stort sett identiska. Genom att samla dessa primitiver på en plats behåller backendarna endast evenemangsslingan och kontraktbindning, medan kärnskillnader uttrycks genom `cfg` och features gates.

## Nyckelfunktioner

- Topologi läses in i ett steg: `probe_cpu_li` läser enbart de affinmasker som kärnan rapporterar samt sysfs-attribut; containrars cpuset- och `taskset`-begränsningar gäller som standard. Stora/små kärnor, NUMA-noder och SMT-syskens kärngroupningar parsas tillsammans; `LinuxTopo` och `LinuxClock` implementerar `Topology` respektive `Clock` direkt.
- Kärnbinding och klocka är åtskilda: `pin_current` ställer in affinmask och minnespolicy, `confine_current` begränsar tråden till en grupp av CPU:er med behållen schemaläggningsflexibilitet, `pin_verify` verifierar att aktuell tråd endast är bunden till målkärnan, `mono_now_ns` läser `CLOCK_MONOTONIC` i nanosekunder.
- Kärn-TLS speglar kärn-ABI:et byte för byte: `TlsCryptoInfo` och de tre recordsnyckelstrukturerna follows layouten i `linux/tls.h`; storlek, justering och offset verifieras av kompileringstidspåståenden, och nyckelbyte nollställs med volatile-skrivning vid destrukturering. `probe_kernel_tls` cachar ett proberesultat per process; efter lyckad nyckelinstallation försöker man aktivera `TLS_TX_ZEROCOPY_RO` (5.19+) och `TLS_RX_EXPECT_NO_PAD` (6.0+), men avvisande från äldre kärnor påverkar inte installationen.
- Processnivå signalmotor: `sigaction`-hanteraren inkrementerar enbart en låslös generationsräknare och skriver till en registrerad vaktdeskriptor; `LinuxSignalState` låser inleverans per generation till en out-of-band bit, och installation (`0 -> 1`) samt återställning (`1 -> 0`) delar en processdisposition.
- Enstegskatalogskanning: `read_dir_bulk` itererar `getdents64` på en katalogdeskriptor; varje post kompletteras med metadata via `statx` på samma deskriptor, med fallback till `fstatat` på äldre kärnor. `volume_info` avgör utrymme och storlekskänslighet via `statfs` och `FS_IOC_GETFLAGS`.
- Race-free processderiv: sökvägssökning, miljömerge, argumentenkodning, verifiering av ärvda deskriptorer och anslutning av standardflöden slutförs före `fork`. Barnprocessen använder uteslutande asynkront signalsäkra systemsätningsanrop; vid misslyckad `execve` för fel meddelas via en close-on-exec-felpipeline och barnprocessen återställs.
- Förseglat anonymt delat minne: `shm_create` allokerar via `memfd_create` och förseglar med `F_SEAL_SHRINK` för att undvika namnkonflikter och kvarlämnade resurser i `/dev/shm`; `shm_from_raw` verifierar deskriptorens giltighet innan övertagande av äganderätten.
- Enda deskriptorövervakning: `LinuxDirWatch` håller enbart en icke-blockerande `inotify`-deskriptor och ett kärnwatch-id; händelsebenen parsas som råbyte. `open_pidfd` och `reap_pidfd` väntar på barnprocessers avslutning via `pidfd`, med fallback till `waitpid` på äldre kärnor.

## Features gates

| Funktionsnamn | Aktiverar tillsammans | Ny funktionalitet |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Standardtom functionality | Ingen | `LinuxSysError`, `topo`-modul (topologi, kärnbinding, monotklocka) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls` | Ingen | Tom functionality; `SOL_TLS`, `TCP_ULP`, `TLS_*`-konstanter, recordsnyckelstrukturer och `install_ktls_key` kompileras alltid på Linux |
| `proc` | Ingen | `proc_spawn`, `proc_kill` |
| `shm` | Ingen | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` samt omdexporterad `POSIX_SUPPORTED` |
| `watch` | Ingen | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Icke-Linux-mål kompilerar endast felmodulen och `LinuxSysError`; alla övriga moduler exkluderas via `cfg`. Crate:n kan byggas normalt, vilket underlättar slice-verification i hela arbetsytan.

## Fillytning

- `src/lib.rs`: Moduldistribution och features gates.
- `src/error.rs`: `LinuxSysError` och konvertering till `IoError`.
- `src/topo.rs`: Affinmasker, sysfs-stora/små kärnor och NUMA-parsning, kärnbinding, `parse_cpu_list`, aktuell CPU, `LinuxTopo`, `LinuxClock` samt `mono_now_ns`.
- `src/eventfd.rs`: Skapande och dränning av väckräknare, delad mellan de två Linux-backendarna.
- `src/volume.rs`: Volymblockgeometri och storlekskänslighetsdetektering, delad mellan batchkatalogskanning och monteringssnabbbilder.
- `src/ktls.rs`: Kärn-TLS-konstanter, recordsnyckelstrukturer, `probe_kernel_tls` och `install_ktls_key` (kompileras alltid på Linux; `ktls`-functionality hålls tom för att bevara beroendegrafens orthogonalitet).
- `src/signal.rs`: `sigaction`-hanterare, vaktdeskriptorslot, processnivå registertabell och signalhandlare (`signal`-functionality).
- `src/fs_bulk.rs`: `getdents64`-batchskanning och `statx`-metadata (`fs`-functionality).
- `src/proc.rs`: Race-free `fork`/`execve`-deriv, deskriptorvitlistor och signalleverans (`proc`-functionality).
- `src/shm.rs`: Allokering, import och mappning av `memfd`-förseglat delat minne (`shm`-functionality).
- `src/watch.rs`: `inotify`-katalogbevakning, väntan på processavslut via `pidfd` och pollningsmask för råa deskriptorer (`watch`-funktionen); `drive_dir_watch`, `wait_proc_exit` och `wait_raw_fd` samlar de enda kvarvarande skillnaderna i vänteflödena mellan de två Linux-backendarna.
- `src/mount.rs`: `/proc/self/mountinfo`-snabbbilder, sorterad differentiering och monteringsovervakning (`watch`-functionality).

## Användning och gränssnitt

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Returnerar enbart de logiska kärnor som kärnans affinmask tillåter; containrars cpuset och taskset gäller som standard.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Binder aktuell tråd och verifierar genom läsning.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monot nanosekundklocka, godtycklig origo, jämförbar endast med läsningar från samma klocka.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologi och klocka

`probe_cpu_li` returnerar tillåtna logiska kärnor; `LinuxTopo` och `LinuxClock` implementerar `Topology` respektive `Clock`. `pin_current` binder tråden, `confine_current` begränsar tråden till en grupp av kärnor med behållen schemaläggningsflexibilitet, `pin_verify` verifierar genom läsning.

### Kärn-TLS

`TlsCryptoInfo` samt sänd-/mottagningsrecordsnycklar follows `linux/tls.h`-layout; `probe_kernel_tls` cachar ett proberesultat, `install_ktls_key` installerar nyckeln på socketen.

### Katalog- och processövervakning

`LinuxDirWatch::open` skapar en `inotify`-övervakare, `drain_event_li` parsar händelser som råbyte; `open_pidfd` och `reap_pidfd` väntar på barnprocessers avslutning, med fallback till `waitpid` på äldre kärnor.

### Delat minne

`shm_create` allokerar via `memfd_create` och förseglar med `F_SEAL_SHRINK`; `shm_from_raw` verifierar deskriptorens giltighet innan övertagande.
