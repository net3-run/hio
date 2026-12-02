# hio_linux_sys

Die Linux-opsione stelselprimitiefbasis van hio se loopstelsel, gedeel deur `io_uring`-voltooi-tipe en `epoll`-gereed-tipe agterkante: topologie-ontdekking, monoton klok, kernel TLS, gidsmassaskandering, prosesaanmaai, anonieme gedeelde geheue, sein-enjin, asook `inotify`- en `pidfd`-gebaseerde lêer- en prosesaandag.

Die voltooi-meganismes van die twee Linux-agterkante verskil, maar die onderliggende stelselaanroepe is byna identies. Hierdie primitiewe word by een plek sentraal geplaas; die agterkant behou slegs die gebeurtenislus en kontrakbinding, en kernerlvarkomstes word deur `cfg` en fiksiegatkontrole uitgedruk.

## Kernkenmerke

- Topologie word in een leessiklus voltooi: `probe_cpu_li` lees slegs die deur die kernel gerapporteerde affine-maske en sysfs-eienskappe; houer-cpuset- en `taskset`-beperkings tree outomaties in; groot- en kleinkerne, NUMA-nodes en SMT-same-kernelgroepe word saam ontleed; `LinuxTopo` en `LinuxClock` implementeer `Topology` en `Clock` direk.
- Kernbind en klok is geskei: `pin_current` stel die affine-maske en geheue-strategie in; `confine_current` beperk die draad tot 'n groep CPU's en behou skeduleringsbuigsaamheid; `pin_verify` herbevestig of die huidige draad slegs aan die teiken-CPU gebind is; `mono_now_ns` lees `CLOCK_MONOTONIC`-nanosekondes.
- Kernel TLS karteer die kernel ABI ongewysig: `TlsCryptoInfo` en die drie rekordsleutel-strukture volg die byte-vir-byte-uitleg van `linux/tls.h`; grootte, uitlyning en afstanding word deur kompiltiestyd-afleidinge geverifieer; sleutelbytes word by destrusie met 'n volatile-skrif opgeskoon. `probe_kernel_tls` kas 'n enkele ontdekkingsresultaat binne die proses; na suksesvolle sleutelinstallasie word `TLS_TX_ZEROCOPY_RO` (5.19+) en `TLS_RX_EXPECT_NO_PAD` (6.0+) bestuig geaktiveer; ouer kernels wat dit afwys beïnvloed nie die installasie nie.
- Prosedegradese sein-enjin: die `sigaction`-verwerker verhoog slegs die onvergrendel generasieteller en skryf na die geregistreerde wek-deskriptor; `LinuxSignalState` latch die lewering per generasie na 'n onafgehandelde bit; `0 -> 1`-installasie en `1 -> 0`-herstel deel 'n enkele prosedehandling.
- Enkelesyfer-gidsaanslag: `read_dir_bulk` herhaal `getdents64` op 'n enkele gidsdeskriptor; elke item se metadata word met `statx` op dieselfde deskriptor aangevul; ouer kernels terugspring na `fstatat`; `volume_info` bepaal spasie en grootte-kleinletters-opsaming met `statfs` en `FS_IOC_GETFLAGS`.
- Vry-van-ras prosesaanmaai: pagsoek, omgewingsamevoeging, parameter-kodering, geërfde deskriptor-verifikasie en standaarstroom-bedraging word almal voor `fork` voltooi; die kindproses gebruik slegs asinhron seineveilige stelselaanroepe; 'n `execve`-mislukking word via 'n close-on-exec foutbuis teruggevoer en die kindproses word herstel.
- Geverselle anonieme gedeelde geheue: `shm_create` verseer met `memfd_create` en verseël met `F_SEAL_SHRINK`, wat `/dev/shm`-naamkollies en val-residue voorkom; `shm_from_raw` toets die deskriptor se geldigheid voordat eigendom oorgeneem word.
- Enkeldeskriptor-aandag: `LinuxDirWatch` hou slegs 'n enkele nie-blokkerende `inotify`-deskriptor en 'n enkele kernel-wagidentifikator; gebeurtenisname word as ruwe bytes ontleed; `open_pidfd` en `reap_pidfd` wag met `pidfd` vir kindproses-afsluiting; ouer kernels terugspring na `waitpid`.

## Fiksiegatkontrole

| Fiksienaam    | Vergeselende aktivering         | Nuwe vaardigheid                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Verstek leë fiksie | Geen              | `LinuxSysError`, `topo`-moduul (topologie, kernbind, monoton klok)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Geen               | Leë fiksie; `SOL_TLS`, `TCP_ULP`, `TLS_*`-konstantes, rekordsleutel-strukture en `install_ktls_key` word op Linux altyd gekompileer |
| `proc`    | Geen               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Geen               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` en her-geëksporteerde `POSIX_SUPPORTED`                                |
| `watch`   | Geen               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Nie-Linux-doelwitte kompileer slegs die foutmoduul en `LinuxSysError`; alle ander moduele word deur `cfg` uitgesluit; die crate bou steeds korrek, wat werkswyde snit-onderboue vergemaklik.

## Lêer-uitleg

- `src/lib.rs`: Moduulorganisasie en fiksiegatkontrole.
- `src/error.rs`: `LinuxSysError` en omskakeling na `IoError`.
- `src/topo.rs`: Affine-maske, sysfs groot- en klein-kernel- en NUMA-ontleding, kernbind, `parse_cpu_list`, huidige CPU, `LinuxTopo`, `LinuxClock` en `mono_now_ns`.
- `src/eventfd.rs`: Wekker-teller-skep en -ontleeg, gedeel deur beide Linux-agterkante.
- `src/volume.rs`: Volume-blokgeometrie en grootte-kleinletters-opsaming-ontdekking, gebruik deur gidsmassaskandering en bergingsnapskoot.
- `src/ktls.rs`: Kernel-TLS-konstantes, rekordsleutel-strukture, `probe_kernel_tls` en `install_ktls_key` (word op Linux altyd gekompileer; die `ktls`-fiksie bly leë om die afhanklikheidsgrafiek ortogonaal te handhaaf).
- `src/signal.rs`: `sigaction`-verwerker, wek-deskriptorskuf, prosedegradese register en sein-handvatsels (`signal`-fiksie).
- `src/fs_bulk.rs`: `getdents64`-massaskandering en `statx`-metadata (`fs`-fiksie).
- `src/proc.rs`: Vry-van-ras `fork`/`execve`-aanmaai, deskriptor-wyslys en sein-lewering (`proc`-fiksie).
- `src/shm.rs`: `memfd`-verseëlde gedeelde geheue toewysing, invoer en uitwerking (`shm`-fiksie).
- `src/watch.rs`: `inotify`-gidsmonitering, `pidfd`-prosesbeëindigingwag en rou-beskrywer-peilingmasker (`watch`-kenmerk); `drive_dir_watch`, `wait_proc_exit` en `wait_raw_fd` versamel die oorblywende verskille in die wagvloei tussen twee Linux-agterkante.
- `src/mount.rs`: `/proc/self/mountinfo`-snapskoot, gesorteerde verskille en bergingsaandag (`watch`-fiksie).

## Gebruik en koppelvlak

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Stel slegs logiese kerne wat deur die kernel affine-maske toegelaat word terug; houer-cpuset en taskset tree outomaties in.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Bind die huidige draad en lees terug om te verifieer.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monoton nanosekondeklok; oorsprong willekeurig, slegs vergelykbaar met leesings van dieselfde klok.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologie en klok

`probe_cpu_li` stel die toegelate logiese kerne terug; `LinuxTopo` en `LinuxClock` implementeer onderskeidelik `Topology` en `Clock`. `pin_current` bind die draad; `confine_current` beperk die draad tot 'n groep kerne en behou skeduleringsbuigsaamheid; `pin_verify` lees terug om te verifieer.

### Kernel TLS

`TlsCryptoInfo` en stuur- en ontvangsrekordsleutels volg die `linux/tls.h`-uitleg; `probe_kernel_tls` kas 'n enkele ontdekkingsresultaat; `install_ktls_key` installeer die sleutel op 'n sokkel.

### Gids- en prosesaandag

`LinuxDirWatch::open` skep 'n `inotify`-aandag; `drain_event_li` ontleed gebeurtenisse as ruwe bytes; `open_pidfd` en `reap_pidfd` wag vir kindproses-afsluiting; ouer kernels terugspring na `waitpid`.

### Gedeelde geheue

`shm_create` verseer met `memfd_create` en verseël met `F_SEAL_SHRINK`; `shm_from_raw` verifieer geldigheid voordat die deskriptor se eigendom oorgeneem word.
