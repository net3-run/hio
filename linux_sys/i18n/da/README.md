# hio_linux_sys

hio-runtidets Linux-specifikke systemprimitivgrundlag, delt af `io_uring`-fuldførelsesbagende og `epoll`-læskedbagende: topologiopsporing, monoton ur, kerne-TLS, mappebulkscanning, procesfrembringelse, anonym delt hukommelse, signalmotor samt fil- og prosessovervågning baseret på `inotify` og `pidfd`.

De to Linux-bagender har forskellige fuldførelsesmekanismer, men de underliggende systemskaldninger er næsten identiske. Ved at centralisere disse primitiver ét sted, bevarer bagenderne kun hendelsesloop og kontraktbinding, mens kerneforskelle udtrykkes via `cfg` og egenskabsport.

## Kerneegenskaber

- Topologi læses engang: `probe_cpu_li` læser kun de kernerapporterede affinitetsmasker og sysfs-egenskaber, container-cpuset og `taskset`-begrænsninger gælder naturligt; store/små kerne, NUMA-noder og SMT-sysling-grupper udledes samlet, `LinuxTopo` og `LinuxClock` implementerer direkte `Topology` og `Clock`.
- Kernetilknapping og ur adskilt: `pin_current` sætter affinitetsmaske og hukommelsesstrategi, `confine_current` begrænser tråd til en gruppe CPU'er og bevarer skeduleringssjælvstændighed, `pin_verify` genverificerer om nuværende tråd kun er tilknyttet mål-CPU, `mono_now_ns` læser `CLOCK_MONOTONIC`-nanosekunder.
- Kerne-TLS kortlægges byte-for-byte til kerne-ABI: `TlsCryptoInfo` og tre optagningsnøglestrukturer følger `linux/tls.h`'s byte-layout, størrelser, justering og forskydninger valideres med kompileringsperiode-assertioner, nøglebytes nulstilles med volatile-skrivninger ved ødelæggelse. `probe_kernel_tls` cacherer ét sonderingsresultat pr. proces; efter succesfuld nøgleinstallation aktiveres `TLS_TX_ZEROCOPY_RO` (5.19+) og `TLS_RX_EXPECT_NO_PAD` (6.0+) i bedste bestræbelse, afvisning fra gamle kerne påvirker ikke installationen.
- Signalmotor på procesniveau: `sigaction`-håndteringen inkrementerer kun en låsfri generationsæller og skriver til den registrerede vågnebeskrivelse; `LinuxSignalState` lækker levering til ventende bits pr. generation, `0 -> 1`-installation og `1 -> 0`-restaurering deler én procesbehandling.
- Enkelpass-mappescanning: `read_dir_bulk` loopper `getdents64` på én mappebeskrivelse, hvert element supplementeres med metadata via `statx` på samme beskrivelse, gamle kerne falder tilbage til `fstatat`; `volume_info` afgøres af `statfs` og `FS_IOC_GETFLAGS` for plads og case-folding.
- Konkurrencefri procesfrembringelse: stisøgning, miljøfletning, argumentkodning, validering af arvede beskrivelser og tilslutning af standardstrømme udføres alle før `fork`; barnet bruger kun asynkron signalsejre systemskaldninger, `execve`-fejl returneres via en close-on-exec-fejlpipe og barnet reaperes.
- Forseglet anonym delt hukommelse: `shm_create` allokerer med `memfd_create` og forsegles med `F_SEAL_SHRINK`, undgående `/dev/shm`-navnestødder og krasrester; `shm_from_raw` sonderer beskrivelses gyldighed før ejerskabsovertagelse.
- Overvågning med én beskrivelse: `LinuxDirWatch` holder kun én ikke-blokerende `inotify`-beskrivelse og ét kernevagt-ID, hændelsesnavne analyseres efter rå bytes; `open_pidfd` og `reap_pidfd` venter på børns afslutning via `pidfd`, gamle kerne falder tilbage til `waitpid`.

## Egenskabsport

| Egenskabsnavn | Samtidig aktivering | Nye evner |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Standard tom egenskab | Ingen | `LinuxSysError`, `topo`-modul (topologi, kernetilknapping, monoton ur) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls` | Ingen | Tom egenskab; `SOL_TLS`, `TCP_ULP`, `TLS_*` konstanter, optagningsnøglestrukturer og `install_ktls_key` kompileres altid på Linux |
| `proc` | Ingen | `proc_spawn`, `proc_kill` |
| `shm` | Ingen | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` og geneksporterede `POSIX_SUPPORTED` |
| `watch` | Ingen | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Ikke-Linux-mål kompilerer kun fejlmoduler og `LinuxSysError`, øvrige moduler udelukkes alle af `cfg`, krate bygges stadig normalt, let for hel-arbejdsområde-skivekontrol.

## Filstruktur

- `src/lib.rs`: modulorganisation og egenskabsport.
- `src/error.rs`: `LinuxSysError` og konvertering til `IoError`.
- `src/topo.rs`: affinitetsmasker, sysfs store/små kerne og NUMA-analyse, kernetilknapping, `parse_cpu_list`, nuværende CPU, `LinuxTopo`, `LinuxClock` og `mono_now_ns`.
- `src/eventfd.rs`: vågnetejllers oprettelse og afløbning, delt af de to Linux-bagender.
- `src/volume.rs`: volumenblokkeometri og case-folding-sondering, delt af mappebulkscanning og monteringssnapshot.
- `src/ktls.rs`: kerne-TLS konstanter, optagningsnøglestrukturer, `probe_kernel_tls` og `install_ktls_key` (altid kompileret på Linux, `ktls`-egenskab holdes tom for at vedligeholde afhængighedsgrafens ortonogonalitet).
- `src/signal.rs`: `sigaction`-håndtering, vågnebeskrivelsespladser, procestilpasningsregister og signalhåndtag (`signal`-egenskab).
- `src/fs_bulk.rs`: `getdents64`-bulkscanning og `statx`-metadata (`fs`-egenskab).
- `src/proc.rs`: konkurrencefri `fork`/`execve`-frembringelse, beskrivelseswhitelist og signaludlevering (`proc`-egenskab).
- `src/shm.rs`: `memfd`-forseglet delt hukommelse — allokering, import og mapping (`shm`-egenskab).
- `src/watch.rs`: `inotify`-mappeovervågning, `pidfd`-ventetid på procesafslutning og polling-maske for rå deskriptorer (`watch`-feature); `drive_dir_watch`, `wait_proc_exit` og `wait_raw_fd` samler de eneste tilbageværende forskelle i venteprocessen mellem de to Linux-backends.
- `src/mount.rs`: `/proc/self/mountinfo`-snapshot, sorteret differential og monteringsovervågning (`watch`-egenskab).

## Brug og grænseflade

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Returnerer kun logiske kerne tilladt af kernes affinitetsmaske, container-cpuset og taskset gælder naturligt.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Tilknytter nuværende tråd og genlæser for at verificere.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monoton nanosekundur, oprindelse vilkårlig, kan kun sammenlignes med læsninger fra samme ur.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologi og ur

`probe_cpu_li` returnerer tilladte logiske kerne; `LinuxTopo` og `LinuxClock` implementerer henholdsvis `Topology` og `Clock`. `pin_current` tilknytter tråd, `confine_current` begrænser tråd til en gruppe kerne og bevarer skeduleringssjælvstændighed, `pin_verify` genlæser for at verificere.

### Kerne-TLS

`TlsCryptoInfo` og TX/RX-optagningsnøgler følger `linux/tls.h`-layout, `probe_kernel_tls` cacherer ét sonderingsresultat, `install_ktls_key` installerer nøgle på sokkel.

### Mappe- og prosessovervågning

`LinuxDirWatch::open` opretter `inotify`-overvågning, `drain_event_li` analyserer hændelser efter rå bytes; `open_pidfd` og `reap_pidfd` venter på børns afslutning, gamle kerne falder tilbage til `waitpid`.

### Delt hukommelse

`shm_create` allokerer med `memfd_create` og forsegles med `F_SEAL_SHRINK`, `shm_from_raw` validerer beskrivelse før overtagelse.
