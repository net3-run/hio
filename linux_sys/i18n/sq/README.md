# hio_linux_sys

Baza e primitiveve sistemike ekskluzive Linux për kohën ekzekutuese të hio, e përdorur së bashku nga backend-i i plotësimimit `io_uring` dhe backend-i i gatishmërisë `epoll`: zbulimi i topologjisë, orari monoton, TLS bërësi, skanim me tërësi i direktorive, shpërbja e proceseve, kujtesa e përbashkët anonime, inxhinierja e sinjaleve, si dhe monitorimi i skedarëve dhe proceseve bazuar në `inotify` dhe `pidfd`.

Mekanizmat e plotësimit të dy backend-eve Linux janë të ndryshëm, por thirrjet sistemike nën to janë pothuajse identike. Duke qendëruar këto primitive në një vend, backend-et ruajnë vetëm ciklin e ngjarjeve dhe lidhjen e kontratës, ndërsa dallimet e bërësit shprehen me `cfg` dhe portat e veçorive.

## Veçori kryesore

- Topologjia lexohet një herë: `probe_cpu_li` lexon vetëm maskën e afërsisë që raporton bërësi dhe vetitë e sysfs, kufizimet e cpuset të kontejnerit dhe `taskset` aplikohen natyrshëm; bërësit e mëdhenj dhe të vegjël, nyjet NUMA dhe grupet e bërësve me SMT parandalesohen njëkohësisht, `LinuxTopo` dhe `LinuxClock` implementojnë direkt `Topology` dhe `Clock`.
- Ngjitja e bërësve dhe orari janë të ndara: `pin_current` vendos maskën e afërsisë dhe politikën e kujtesës, `confine_current` e kufizon thikën në një grup CPU-esh duke ruajtur elasticitetin e shpërndarjes, `pin_verify` verifikon nëse thika aktuale është e lidhur vetëm me CPU-në e synuar, `mono_now_ns` lexon nanosekondat e `CLOCK_MONOTONIC`.
- TLS bërësi pasqyron direkt ABI-n e bërësit: `TlsCryptoInfo` dhe tre strukturat e çelave të regjistrit organizohen byte-për-byte sipas `linux/tls.h`, madhësia, ndryshimi dhe zhvendosjet verifikohen me asertione në kohën e kompilimit, byte-t e çelave zero-sohen me shkruarje volatile gjatë shkatërrimit. `probe_kernel_tls` e ruan në memorinë e procesit rezultatet e një zbulimi; pas instalimit me sukses të çelave, përpiqet të aktivizojë `TLS_TX_ZEROCOPY_RO` (5.19+) dhe `TLS_RX_EXPECT_NO_PAD` (6.0+), refuzimi nga bërës të vjetër nuk ndikon instalimin.
- Inxhinierja e sinjaleve në nivel procesi: procesuesi `sigaction` vetëm rrit numërruesin e brezit pa kyç dhe shkron në deskriptorin e regjistruar të zgjalljes; `LinuxSignalState` e llogarit dorëzimin sipas brezit te biti e pritjes, `0 -> 1` installimi dhe `1 -> 0` rikthimi përdorin një trajtim procesi të përbashkët.
- Skanim me një rrugë i direktorive: `read_dir_bulk` qarkon `getdents64` mbi një deskriptor direktorish, çdo entry plotëson metadatat me `statx` mbi të njëjtin deskriptor, bërësit e vjetër rikthehen te `fstatat`; `volume_info` përcakton hapësirën dhe palosjen e madhësisë së shkronjave me `statfs` dhe `FS_IOC_GETFLAGS`.
- Shpërbje procesesh pa konflikt: kërkimi i rrugës, bashkimi i ambientit, kodimi i argumenteve, verifikimi i deskriptorëve të trashuruar dhe lidhja e rrjedhave standarde përfundojnë para `fork`; nën-procesi përdor vetëm thirrje sistemike të sigurta ndaj sinjaleve asinkrone, dështimi i `execve` kthehet përmes kanalit të gabimeve me close-on-exec dhe nën-procesi rikthehet.
- Kujtesë e përbashkët anonime e sigeluar: `shm_create` e ndan me `memfd_create` dhe e sigelon me `F_SEAL_SHRINK`, duke evituar konfliktet e emërtimit në `/dev/shm` dhe mbetje nga dështimet; `shm_from_raw` zbulon vlefshmërinë e deskriptorit para se të marrë pronësinë.
- Monitorim me një deskriptor: `LinuxDirWatch` mban vetëm një deskriptor `inotify` jo-blokues dhe një identifikues watch bërësi, emrat e ngjarjeve parandalesohen sipas byte-ve origjinale; `open_pidfd` dhe `reap_pidfd` presin dalje të nën-procesit me `pidfd`, bërësit e vjetër rikthehen te `waitpid`.

## Portat e veçorive

| Emri i veçorisë    | Aktivizohet bashkë         | Aftësi e re                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Veçoria bosh e parazgjedhur | Asnjë              | `LinuxSysError`, moduli `topo` (topologji, ngjitje bërësish, orari monoton)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Asnjë               | Veçori bosh; konstantet `SOL_TLS`, `TCP_ULP`, `TLS_*`, strukturat e çelave të regjistrit dhe `install_ktls_key` kompilojnë gjithmonë në Linux |
| `proc`    | Asnjë               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Asnjë               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` dhe re-eksporti i `POSIX_SUPPORTED`                                |
| `watch`   | Asnjë               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Objektet jo-Linux kompilojnë vetëm modulin e gabimeve dhe `LinuxSysError`, modulet e tjera të gjitha përjashtohen me `cfg`, crate-i vazhdon të ndërtohet me sukses, duke lehtësuar kontrollin me feta mbarë-hapësirë.

## Struktura e skedarëve

- `src/lib.rs`: organizimi i moduleve dhe portat e veçorive.
- `src/error.rs`: `LinuxSysError` dhe konvertimi te `IoError`.
- `src/topo.rs`: maska e afërsisë, parandalesja e bërësve të mëdhenj/të vegjël dhe NUMA përmes sysfs, ngjitja e bërësve, `parse_cpu_list`, CPU aktuale, `LinuxTopo`, `LinuxClock` dhe `mono_now_ns`.
- `src/eventfd.rs`: krijimi dhe zhverdhja e numërruesit të zgjalljes të përbashkët për dy backend-et Linux.
- `src/volume.rs`: gjeometria e blloqeve të vëllimit dhe zbulimi i palosjes së madhësisë së shkronjave, e përdorur së bashku për skanim me tërësi të direktorive dhe snapshot-e të montimeve.
- `src/ktls.rs`: konstantet e TLS bërësit, strukturat e çelave të regjistrit, `probe_kernel_tls` dhe `install_ktls_key` (kompilojnë gjithmonë në Linux, veçoria `ktls` mbetet bosh për të ruajtur ortogonalitetin e grafikut të varësisë).
- `src/signal.rs`: procesuesi `sigaction`, slotet e deskriptorëve të zgjalljes, regjistri në nivel procesi dhe duart e sinjaleve (veçoria `signal`).
- `src/fs_bulk.rs`: skanim me tërësi `getdents64` dhe metadatat `statx` (veçoria `fs`).
- `src/proc.rs`: shpërbje pa konflikt `fork`/`execve`, lista e bardhë e deskriptorëve dhe dorëzimi i sinjaleve (veçoria `proc`).
- `src/shm.rs`: ndarja, importimi dhe mapimi i kujtesës së përbashkët të sigeluar `memfd` (veçoria `shm`).
- `src/watch.rs`: vëzhgim direktorie me `inotify`, pritje për daljen e procesit me `pidfd` dhe maskë polling-u për deskriptorë të papërpunuar (tipari `watch`); `drive_dir_watch`, `wait_proc_exit` dhe `wait_raw_fd` konsolidojnë dallimet e vetme të mbetura në rrjedhat e pritjes midis dy backend-eve Linux.
- `src/mount.rs`: snapshot i `/proc/self/mountinfo`, dallimi i renditur dhe monitorimi i montimeve (veçoria `watch`).

## Përdorimi dhe ndërfaqja

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Kthen vetëm bërësit logjikë që lejon maska e afërsisë së bërësit, cpuset i kontejnerit dhe taskset aplikohen natyrshëm.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Lidh thikën aktuale dhe bën verifikim me riletim.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Orari monoton në nanosekonda, origjina arbitrare, mund të krahasohet vetëm me lexime të të njëjtit orari.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologji dhe orari

`probe_cpu_li` kthen bërësit logjikë të lejuar; `LinuxTopo` dhe `LinuxClock` implementojnë përkatësisht `Topology` dhe `Clock`. `pin_current` lidh thikën, `confine_current` e kufizon thikën në një grup bërësish duke ruajtur elasticitetin e shpërndarjes, `pin_verify` bën verifikim me riletim.

### TLS bërësi

`TlsCryptoInfo` dhe çelat e regjistrit të dërgimit/pranimës organizohen sipas `linux/tls.h`, `probe_kernel_tls` e ruan në memorie rezultatet e një zbulimi, `install_ktls_key` i instalon çelat mbi soketin.

### Monitorimi i direktorive dhe proceseve

`LinuxDirWatch::open` krijon monitorim `inotify`, `drain_event_li` parandaleson ngjarjet sipas byte-ve origjinale; `open_pidfd` dhe `reap_pidfd` presin dalje të nën-procesit, bërësit e vjetër rikthehen te `waitpid`.

### Kujtesa e përbashkët

`shm_create` e ndan me `memfd_create` dhe e sigelon me `F_SEAL_SHRINK`, `shm_from_raw` verifikon vlefshmërinë para se të marrë deskriptorin.
