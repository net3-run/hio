# hio_linux_sys

hio sin Linux-eige systemprimitivgrunnlag, delt mellom `io_uring`-fullføringsbakende og `epoll`-beredskapsbakende: topologiavlesing, monotone klokke, kjernet TLS, mappemassskanning, prosessavledning, anonymt delt minne, signalmotor, og fil- og prosessovervaking basert på `inotify` og `pidfd`.

Dei to Linux-bakendane har ulike fullføringsmekanismar, men systemkalla under er nesten identiske. Desse primitive er samla på eitt stadle, medan bakendane berre behalde løkkjernen og kontraktsbinding; kjernetilpassing uttrykkjast med `cfg` og eigenskapsgate.

## Kjerneeigenskapar

- Topologi lesast i éin gong: `probe_cpu_li` les berre kjernarapporterte affinitetsmasker og sysfs-egenskapar; kontainer cpuset- og `taskset`-restriksjonar gjeld automatisk; store/litne kjerner, NUMA-nodar og SMT-same kjernegrupper blir alle tolka, og `LinuxTopo` og `LinuxClock` implementerer `Topology` og `Clock` direkte.
- Kjernbinding og klokke er skilte: `pin_current` setjar affinitetsmaske og minnestrategi, `confine_current` grensar tråden til ei samansetnad av CPU-er med bevaring av skeduleringselastisitet, `pin_verify` korrigerer at gjeldande tråd berre er bunden til måle CPU-ene, og `mono_now_ns` les `CLOCK_MONOTONIC` i nanosekund.
- Kjernet TLS speglar kjernet ABI: `TlsCryptoInfo` og tre typar postnøkkelsstrukturar følgjer byte-for-byte-oppsettet i `linux/tls.h`; storleik, justering og offset verifiserast ved kompiletidskrav, og nøkkelbyte nullstillas med volatile-skriv ved øydeleggjande avlitsing. `probe_kernel_tls` cachar eitt sondingsteg per prosess; etter suksessfull nøkkeltasting blir `TLS_TX_ZEROCOPY_RO` (5.19+) og `TLS_RX_EXPECT_NO_PAD` (6.0+) slått på der det er mogleg, men eldre kjerne som avslår påverkar ikkje installasjon.
- Prosessnivå signalmotor: `sigaction`-håndteraren aukar berre ein låsfrå generasjonstellerar og skriv inn ein registrert veklingsbeskrivar; `LinuxSignalState` lagra kvar levering per generasjon i ein ventande bit, og `0 -> 1`-installasjon og `1 -> 0`-gjenoppretting deler eitt prosessbehandlingssett.
- Éin-gang mappelesing: `read_dir_bulk` looperer `getdents64` på ein mappebeskrivar, og brukar `statx` på same beskrivar for å fylle inn metadatat; eldre kjerne fell tilbake til `fstatat`; `volume_info` brukar `statfs` og `FS_IOC_GETFLAGS` for å avgjere rom og versalsveiving.
- Konfliktfrå prosessavledning: søke i stigar, miljøsmilting, parameterkoding, arveskrivarvalidering og standardstrømtilkopling skjedur alt før `fork`; underprosess går berre gjennom asynkrone signaltrygge systemkall, og `execve`-feilastilbakeførast gjennom close-on-exec-feilrøyr og underprosessen blir innsamla.
- Innsperre anonymt delt minne: `shm_create` allokere med `memfd_create` og sperre med `F_SEAL_SHRINK` for å unngå navnekollisjonar i `/dev/shm` og krasjrester; `shm_from_raw` sonder skrivarvalidiheit før eigenskapsovertaking.
- Éin-beskrivar overvaking: `LinuxDirWatch` held berre éin ikkje-blokkerande `inotify`-beskrivar og éin kjernetilsynidentifikator; hendingarnamn tolkast frå råbyte; `open_pidfd` og `reap_pidfd` ventar på underprosessavslutting med `pidfd`, eldre kjerne fell tilbake til `waitpid`.

## Eigenskapsgate

| Eigenskapsnamn | Medfølgjande påslått | Ny eigne funksjonalitet                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Tom standard-eigenskap | Ingen | `LinuxSysError`, `topo`-modul (topologi, kjernbinding, monotone klokke)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Ingen            | Tom eigenskap; `SOL_TLS`, `TCP_ULP`, `TLS_*`-konstantar, postnøkkelstrukturar og `install_ktls_key` vert alltid kompilert på Linux |
| `proc`    | Ingen            | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Ingen            | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` og re-eksporterte `POSIX_SUPPORTED`                                |
| `watch`   | Ingen            | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Ikkje-Linux-mål kompilar berre feilmodulen og `LinuxSysError`; alle andre modul er utelukkede via `cfg`, og kratelet kan byggjast normalt, noko som gjer det lettare å sjekke heile arbeidsområdet.

## Filstruktur

- `src/lib.rs`: Modulorganisering og eigenskapsgate.
- `src/error.rs`: `LinuxSysError` og omskriving til `IoError`.
- `src/topo.rs`: Affinitetsmasker, sysfs store/litne kjerner og NUMA-tolking, kjernbinding, `parse_cpu_list`, gjeldande CPU, `LinuxTopo`, `LinuxClock` og `mono_now_ns`.
- `src/eventfd.rs`: Vaknaropptellar generering og uttøming delt mellom dei to Linux-bakendane.
- `src/volume.rs`: Volumblokkgeometri og versalsveivingssondring, delt mellom mappemassskanning og monteringssnapshot.
- `src/ktls.rs`: Kjernet TLS-konstantar, postnøkkelstrukturar, `probe_kernel_tls` og `install_ktls_key` (alltid kompilert på Linux, `ktls`-eigenskap held tom for å halde avhengigheitsgrafen ortogonal).
- `src/signal.rs`: `sigaction`-håndtererar, veklingsbeskrivarslot, prosessnivå register og signaldelar (`signal`-eigenskap).
- `src/fs_bulk.rs`: `getdents64`-massskanning og `statx`-metadata (`fs`-eigenskap).
- `src/proc.rs`: Konfliktfrå `fork`/`execve`-avledning, skrivarvitskapsliste og signallevering (`proc`-eigenskap).
- `src/shm.rs`: `memfd`-innsperre delt minne – allokering, import og kartlegging (`shm`-eigenskap).
- `src/watch.rs`: `inotify` katalogovervaking, `pidfd` venting på prosessavslutning og pollingsmaske for råe deskriptorar (`watch`-funksjonen); `drive_dir_watch`, `wait_proc_exit` og `wait_raw_fd` samlar dei einaste attverande skilnadene i venteflyten mellom dei to Linux-bakendane.
- `src/mount.rs`: `/proc/self/mountinfo`-snapshot, sortert differanse og monteringsovervaking (`watch`-eigenskap).

## Bruk og grensesnitt

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Berre logiske kjerner som kjernaraffinitetsmasken tillèt; kontainer cpuset og taskset gjeld automatisk.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Binde gjeldande tråd og les heilt korrigersteg.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotone nanosekundklokke, opphavspunkt vilkårleg, kan berre samanliknast med lesingar frå same klokke.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologi og klokke

`probe_cpu_li` returnerer tillytte logiske kjerner; `LinuxTopo` og `LinuxClock` implementerer høvesvis `Topology` og `Clock`. `pin_current` binde tråd, `confine_current` grensar tråden til ei samansetnad av kjerner med bevaring av skeduleringselastisitet, `pin_verify` les heilt korrigersteg.

### Kjernet TLS

`TlsCryptoInfo` og send/mottak postnøkklar følgjer `linux/tls.h`-oppsett, `probe_kernel_tls` cachar eitt sondingsteg, `install_ktls_key` installerer nøkkel på sokkelen.

### Mappe- og prosessovervaking

`LinuxDirWatch::open` opprettar `inotify`-tilsyn, `drain_event_li` tolkar hendingsnavn frå råbyte; `open_pidfd` og `reap_pidfd` ventar på underprosessavslutting, eldre kjerne fell tilbake til `waitpid`.

### Delt minne

`shm_create` allokere med `memfd_create` og sperre med `F_SEAL_SHRINK`, `shm_from_raw` validerer skrivarvalidiheit før eigenskapsovertaking.
