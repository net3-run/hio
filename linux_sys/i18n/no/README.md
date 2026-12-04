# hio_linux_sys

Grunnlaget for Linux-spesifikke systemprimitiver i hio-runtime, delt mellom `io_uring`-basert fullføringsbakende og `epoll`-basert readiness-bakende: topologiundersøkelse, monoton klokke, kjernel-TLS, katalog-masseskanne, prosessavledning, anonym delt minne, signalmotor, samt fil- og prosessovervåking basert på `inotify` og `pidfd`.

De to Linux-bakendene har ulike fullføringsmekanismer, men de underliggende systemkallene er nesten identiske. Primitivene konsolideres på ett sted, bakendene beholder kun eventløkke og kontraktbinding, kjernelforskjeller uttrykkes med `cfg` og funksjonsgater.

## Kjerneegenskaper

- Topologi leses én gang: `probe_cpu_li` leser kun de affinitetsmasker og sysfs-egenskaper som kjernen rapporterer, container-cpuset- og `taskset`-restriksjoner gjelder naturlig; store/små kjerner, NUMA-noder og SMT-sammenkjernegrupper tolkes sammen, `LinuxTopo` og `LinuxClock` implementerer `Topology` og `Clock` direkte.
- Kjernebinding og klokke er adskilte: `pin_current` setter affinitetsmaske og minnepolicy, `confine_current` begrenser tråden til en gruppe CPU-er og bevarer planleggingselastisitet, `pin_verify` kontrollerer at gjeldende tråd kun er bundet til mål-CPU-en, `mono_now_ns` leser `CLOCK_MONOTONIC` i nanosekunder.
- Kjernel-TLS mapper kjernel-ABI-et som det er: `TlsCryptoInfo` og de tre rekords nøkkelstrukturer følger `linux/tls.h` byte-for-byte, dimensjon, justering og offset valideres med kompileringsperiodeassertjoner, nøkkellytter nullstilles med volatile-skriv ved destruksjon. `probe_kernel_tls` cachar ettdags undersøkelsesresultat i prosessen; etter vellykket nøkkellasting aktiveres `TLS_TX_ZEROCOPY_RO` (5.19+) og `TLS_RX_EXPECT_NO_PAD` (6.0+) så langt det lar seg gjøre, avvisning fra eldre kjerner påvirker ikke ladingen.
- Prosessnivå signalmotor: `sigaction`-håndtering øker kun en låsfri generasjonsteller og skriver til registrert våknedeskriptor; `LinuxSignalState` fastlåser utleveringen til ventende biter per generasjon, `0 -> 1`-installasjon og `1 -> 0`-restaurering deler én prosessdisposisjon.
- Éngangs katalogskanne: `read_dir_bulk` kjører `getdents64` i en løkke på én katalogdeskriptor, hver post suppleres med metadata via `statx` på samme deskriptor, eldre kjerner faller tilbake til `fstatat`; `volume_info` avgjøres av `statfs` og `FS_IOC_GETFLAGS` for kapasitet og case-fold.
- Konfliktfri prosessavledning: leting etter stier, samling av miljø, argumentkodeering, validerting av arvede deskriptorer og kobling av standardstrømmer fullføres alle før `fork`; barnproessen bruker kun asynkront signaltrygge systemkall, `execve`-feil sendes tilbake via close-on-exec-feilpipe og barnproessen hentes.
- Seglert anonym delt minne: `shm_create` allokerer med `memfd_create` og seglert med `F_SEAL_SHRINK`, unngår `/dev/shm`-navnestøt og rester etter krasj; `shm_from_raw` sjekker deskriptor gyldighet før overtagelse av eierskap.
- Enkeltdeskriptor overvåking: `LinuxDirWatch` holder kun én ikke-blokkerende `inotify`-deskriptor og én kjernel watch-identifikator, hendelsesnavn tolkes etter rå byte; `open_pidfd` og `reap_pidfd` bruker `pidfd` for å vente på barnprosessavslutning, eldre kjerner faller tilbake til `waitpid`.

## Funksjonsgater

| Funksjonsnavn    | Medfølgende aktiv         | Ny tilleggsfunksjon                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Standard tom funksjon | Ingen              | `LinuxSysError`, `topo`-modul (topologi, kjernebinding, monoton klokke)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Ingen               | Tom funksjon; `SOL_TLS`, `TCP_ULP`, `TLS_*`-konstanter, rekords nøkkelstrukturer og `install_ktls_key` kompileres alltid på Linux |
| `proc`    | Ingen               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Ingen               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` og gjeneksportert `POSIX_SUPPORTED`                                |
| `watch`   | Ingen               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Ikke-Linux-mål kompilerer kun feilmodulen og `LinuxSysError`, alle øvrige moduler ekskluderes med `cfg`, crate bygger fortsatt normalt, hensiktsmessig for fullverksstedsjekk.

## Filstruktur

- `src/lib.rs`: modulorganisasjon og funksjonsgater.
- `src/error.rs`: `LinuxSysError` og konvertering til `IoError`.
- `src/topo.rs`: affinitetsmasker, sysfs store/små kjerner og NUMA-tolking, kjernebinding, `parse_cpu_list`, gjeldende CPU, `LinuxTopo`, `LinuxClock` og `mono_now_ns`.
- `src/eventfd.rs`: våkneteller-oppretting og uttømming delt mellom de to Linux-bakendene.
- `src/volume.rs`: volumblokkeometri og case-fold-undersøkelse, delt mellom katalog-masseskanne og monteringsnapshot.
- `src/ktls.rs`: kjernel-TLS-konstanter, rekords nøkkelstrukturer, `probe_kernel_tls` og `install_ktls_key` (kompileres alltid på Linux, `ktls`-funksjonen forblir tom for å bevare avhengighetgrafens ortogonalitet).
- `src/signal.rs`: `sigaction`-håndtering, våknedeskriptorskjøter, prosessnivå register og signalhåndtak (`signal`-funksjon).
- `src/fs_bulk.rs`: `getdents64`-masseskanne og `statx`-metadata (`fs`-funksjon).
- `src/proc.rs`: konfliktfri `fork`/`execve`-avledning, deskriptorhvitliste og signalutlevering (`proc`-funksjon).
- `src/shm.rs`: `memfd`-seglert delt minne – allokering, import og kartlegging (`shm`-funksjon).
- `src/watch.rs`: `inotify` katalogovervåking, `pidfd` venting på prosessavslutning og pollmaske for rå deskriptorer (`watch`-funksjonen); `drive_dir_watch`, `wait_proc_exit` og `wait_raw_fd` samler de gjenværende forskjellene i venteflyten mellom de to Linux-backendene.
- `src/mount.rs`: `/proc/self/mountinfo`-snapshot, sortert differanse og monteringsovervåking (`watch`-funksjon).

## Bruk og grensesnitt

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Returnerer kun logiske kjerner tillatt av kjernens affinitetsmaske, container-cpuset og taskset gjelder naturlig.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Binder gjeldende tråd og leser tilbake for verifisering.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monoton nanosekundklokke, vilkårlig opphav, kan kun sammenlignes med leser av samme klokke.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologi og klokke

`probe_cpu_li` returnerer tillatte logiske kjerner; `LinuxTopo` og `LinuxClock` implementerer `Topology` og `Clock` henholdsvis. `pin_current` binder tråden, `confine_current` begrenser tråden til en gruppe kjerner med planleggingselastisitet, `pin_verify` leser tilbake for verifisering.

### Kjernel-TLS

`TlsCryptoInfo` og send/mottak-rekordnøkkler følger `linux/tls.h`-plassering, `probe_kernel_tls` cachar ettdags undersøkelsesresultat, `install_ktls_key` installerer nøkkelen på sokkelen.

### Katalog- og prosessovervåking

`LinuxDirWatch::open` oppretter `inotify`-overvåking, `drain_event_li` tolker hendelser etter rå byte; `open_pidfd` og `reap_pidfd` venter på barnprosessavslutning, eldre kjerner faller tilbake til `waitpid`.

### Delt minne

`shm_create` allokerer med `memfd_create` og seglert med `F_SEAL_SHRINK`, `shm_from_raw` sjekker gyldighet før deskriptor overtagelse.
