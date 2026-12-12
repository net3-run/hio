# hio_linux_sys

Het Linux-specifieke systeemprimitiefundament van de hio-runtime, gezamenlijk hergebruikt door de `io_uring`-voltoeiingsbackend en de `epoll`-readinessbackend: topolgiescan, monotone klok, kernel TLS, bulkmapscans, procesafleiding, anoniem gedeeld geheugen, signaalengine, en bestands- en procesbewaking via `inotify` en `pidfd`.

De voltooiingsmechanismen van de twee Linux-backends verschillen, maar de onderliggende systeemopropes zijn grotendeels identiek. Deze primitieven zijn centraal gehuisvest, zodat de backends alleen de eventloop en contractbinding behouden; kernelverschillen worden uitgedrukt via `cfg` en featuregating.

## Kernkenmerken

- Topologie in één keer gelezen: `probe_cpu_li` leest alleen de door de kernel gemelde affiniteitsmaskers en sysfs-attributen; container-cpuset- en `taskset`-restricties gelden vanzelf. Grote/kleine cores, NUMA-knooppunten en SMT-coregroepen worden tegelijk ontdekt; `LinuxTopo` en `LinuxClock` implementeren `Topology` en `Clock` direct.
- Corebinding en klok gescheiden: `pin_current` stelt het affiniteitsmasker en de geheugenstrategie in, `confine_current` beperkt de thread tot een groep CPU's met behoud van scheduling-flexibiliteit, `pin_verify` controleert of de huidige thread uitsluitend aan de doelse CPU is gebonden, en `mono_now_ns` leest nanosecondes van `CLOCK_MONOTONIC`.
- Kernel TLS spiegelt de kernel-ABI één-op-één: `TlsCryptoInfo` en de drie record-keystructuren volgen de byte-voor-byte indeling van `linux/tls.h`; afmetingen, uitlijning en offset worden met compile-time asserts gecontroleerd, en keybytes worden bij destructie met een volatile write naar nul gezet. `probe_kernel_tls` cacheert per proces één detectieresultaat; na succesvolle keyinstallatie worden `TLS_TX_ZEROCOPY_RO` (5.19+) en `TLS_RX_EXPECT_NO_PAD` (6.0+) zo mogelijk ingeschakeld — afwijzing door oudere kernels belemmert de installatie niet.
- Signaalengine op procesniveau: `sigaction`-handlers incrementen uitsluitend de lockvrije generatieteller en schrijven naar de geregistreerde wake-up-descriptor; `LinuxSignalState` latcht bezorging per generatie naar de pending-bit; de `0 -> 1`-installatie en de `1 -> 0`-herstel delen één procesafhandeling.
- Enkelvoudige mapscans: `read_dir_bulk` loop over `getdents64` op één mapdescriptor en vult voor elk item de metadata aan via `statx` op dezelfde descriptor; op oudere kernels wordt `fstatat` als fallback gebruikt. `volume_info` bepaalt via `statfs` en `FS_IOC_GETFLAGS` de opslagruimte en casefolding.
- Race-vrije procesafleiding: padzoeken, omgevingsfusie, argumentcodering, validatie van geërfde descriptors en aansluiting van de standaardstromen zijn vóór `fork` voltooid; het dochterproces gebruikt uitsluitend asynchroon signaalveilige systeemopropes, en een `execve`-fout wordt via een close-on-exec foutpipe teruggegeven waarna het dochterproces wordt gereapt.
- Gesealde anonieme gedeelde geheugens: `shm_create` allocatieert via `memfd_create` en sealde met `F_SEAL_SHRINK`, zodat `/dev/shm`-naamconflicten en crash-residuen worden voorkomen; `shm_from_raw` valideert de descriptor-geldigheid vóór het overnemen van eigendom.
- Enkel-descriptorbewaking: `LinuxDirWatch` houdt slechts één niet-blokkerende `inotify`-descriptor en één kernel-watch-ID vast; eventnamen worden als ruwe bytes geparst. `open_pidfd` en `reap_pidfd` wachten via `pidfd` op het beëindigen van dochterprocessen, met `waitpid` als fallback op oudere kernels.

## Featuregating

| Featurenaam | Meegeschakeld | Nieuwe functionaliteit |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Standaard (geen features) | Geen | `LinuxSysError`, `topo`-module (topologie, corebinding, monotone klok) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls` | Geen | Leeg feature; `SOL_TLS`, `TCP_ULP`, `TLS_*`-constanten, record-keystructuren en `install_ktls_key` worden op Linux altijd gecompileerd |
| `proc` | Geen | `proc_spawn`, `proc_kill` |
| `shm` | Geen | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` en de hergeëxporteerde `POSIX_SUPPORTED` |
| `watch` | Geen | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Op niet-Linux targets worden alleen de foutmodule en `LinuxSysError` gecompileerd; alle andere modules worden via `cfg` uitgesloten. De crate blijft daardoor normaal bouwen, wat handig is voor workspace-brede checks.

## Bestandssstructuur

- `src/lib.rs`: moduleindeling en featuregating.
- `src/error.rs`: `LinuxSysError` en de conversie naar `IoError`.
- `src/topo.rs`: affiniteitsmaskers, sysfs-ontleding van grote/kleine cores en NUMA, corebinding, `parse_cpu_list`, huidige CPU, `LinuxTopo`, `LinuxClock` en `mono_now_ns`.
- `src/eventfd.rs`: aanmaken en leegmaken van de wakeup-teller, gedeeld door beide Linux-backends.
- `src/volume.rs`: volume-blockgeometrie en casefolding-detectie, gedeeld door bulkmapscans en mount-snapshots.
- `src/ktls.rs`: kernel-TLS-constanten, record-keystructuren, `probe_kernel_tls` en `install_ktls_key` (altijd gecompileerd op Linux; het `ktls`-feature blijft leeg om de afhankelijkheidsgraaf orthogonaal te houden).
- `src/signal.rs`: `sigaction`-handlers, wake-up-descriptorslots, procesniveauregister en signaalhandels (feature `signal`).
- `src/fs_bulk.rs`: `getdents64`-bulkscans en `statx`-metadata (feature `fs`).
- `src/proc.rs`: race-vrije `fork`/`execve`-afleiding, descriptor-whitelist en signaalbezorging (feature `proc`).
- `src/shm.rs`: allocatie, import en mapping van gesealde `memfd`-gedeelde geheugens (feature `shm`).
- `src/watch.rs`: `inotify`-directorybewaking, wachten op procesbeëindiging via `pidfd` en pollmasker voor ruwe descriptoren (de `watch`-feature); `drive_dir_watch`, `wait_proc_exit` en `wait_raw_fd` bundelen de enige overgebleven verschillen in wachtprocedures tussen de twee Linux-backends.
- `src/mount.rs`: `/proc/self/mountinfo`-snapshots, gesorteerde diff en mountbewaking (feature `watch`).

## Gebruik en interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Geeft alleen de logische cores terug die door het kernel-affiniteitsmasker worden toegestaan; container-cpuset en taskset gelden vanzelf.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Bindt de huidige thread en leest ter controle terug.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotone nanosecondeklok; het nulpunt is willekeurig en aflezingen zijn alleen vergelijkbaar met waarden uit dezelfde klok.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologie en klok

`probe_cpu_li` geeft de toegestane logische cores terug; `LinuxTopo` en `LinuxClock` implementeren respectievelijk `Topology` en `Clock`. `pin_current` bindt de thread, `confine_current` beperkt de thread tot een groep cores met behoud van scheduling-flexibiliteit, en `pin_verify` leest ter controle terug.

### Kernel TLS

`TlsCryptoInfo` en de send/receive record-keys volgen de `linux/tls.h`-indeling; `probe_kernel_tls` cacheert het detectieresultaat, en `install_ktls_key` installeert de key op de socket.

### Map- en procesbewaking

`LinuxDirWatch::open` maakt een `inotify`-watch aan; `drain_event_li` parst events als ruwe bytes. `open_pidfd` en `reap_pidfd` wachten op het beëindigen van dochterprocessen, met `waitpid` als fallback op oudere kernels.

### Gedeeld geheugen

`shm_create` allocatieert via `memfd_create` en sealde met `F_SEAL_SHRINK`; `shm_from_raw` valideert de descriptor vóór het overnemen.
