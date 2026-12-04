# hio_linux_sys

Baza bingehîn a pirr-çavkaniyên sîstemê yên tenê Linux ê ji bo dema çalakkirina hio, ku bi hev re ji aliyê paşxaneyê `io_uring` (têkçûn) û paşxaneyê `epoll` (amadebûn) ve tê parvekirin: şopandina topoloxiyê, saeta monoton, TLS-a navxweyî, lêzkirina pergalan bi karanîna pir, çêkirina pêvajo, bîrxaniya hevbeş a bênav, motorê sînyalan, û guhdarîkirina pel û pêvajo bi bingeha `inotify` û `pidfd`.

Mekanîzmaya qedandina du paşxaneyên Linux cuda in, lê banga sîstemê yên binê nêzîkî wek hev in. Ev pirr-çavkanî di cihê yek de tên komkirin, paşxane tenê xelelê bûyeran û girêdana peymanê dihêlin, cûdahiya navxweyî ji hêla `cfg` û girtina taybetmendiyan ve tê diyarkirin.

## Taybetmendiyên Bingehîn

- Topoloxî bi carekê tê xwendin: `probe_cpu_li` tenê maska nêzîkbûnê ya ku navxweyî dibêje û taybetmendiyên sysfs dixwîne, sînorkirinên cpuset a konteynerê û `taskset` bi xweber bandor dikin; kerên mezin û biçûk, node-ên NUMA û koma kerên SMT bi hev re tên şîrovekirin, `LinuxTopo` û `LinuxClock` rasterast `Topology` û `Clock` pêk tînin.
- Girandina kerê ji saetê veqetandin: `pin_current` maska nêzîkbûnê û polîtîkaya bîrxanê danîn, `confine_current` hilberê di ser komek CPU de sînorkir û nermiya rêzkirinê parast, `pin_verify` dîsa kontrola kir ka hilbera niha tenê li CPU-ya armancê gihîştî ye, `mono_now_ns` nanosecan `CLOCK_MONOTONIC` dixwîne.
- TLS-a navxweyî bi rêzkirina xwe ya wekî ABI-ya navxweyî: `TlsCryptoInfo` û sê qalibên serekeyên tomarê li gorî rêzkirina `linux/tls.h` bi byte ve hatine danîn, mezinahî, hevsengî û guhêztin bi tesîsatên dema kombînêkirinê tên kontrolkirin, baytên serekeyê di dema xanînê de bi nivîsina volatile tên sifirkirin. `probe_kernel_tls` di nava pêvajo de encama lêkolînê carekê dihewîne; piştî serkeftina sazkirina serekeyê hewl dide `TLS_TX_ZEROCOPY_RO` (5.19+) û `TLS_RX_EXPECT_NO_PAD` (6.0+) veke, redkirina navxweyî kevn bandorê li sazkirina serekeyê nake.
- Motorê sînyalên asteya pêvajo: hilgênera `sigaction` tenê hejmarbixa bê-dor a nifşê zêde dike û di deskriptora vekirinê ya qeydkirî de dinivîse; `LinuxSignalState` li gorî nifşê radestkirinê li bitê çawa-çêtînê digire, sazkirina `0 -> 1` û veguherandina `1 -> 0` bûyerê pêvajo-tekane parve dikin.
- Lêzkirina pergalê ya carekê: `read_dir_bulk` li ser deskriptorek pergalê `getdents64` dawî-dibêje, her teqas bi `statx` li ser heman deskriptorê metadata temam dike, navxweyî kevn dîvê `fstatat`; `volume_info` bi `statfs` û `FS_IOC_GETFLAGS` cih û tevgera mezin-biçûk diyar dike.
- Çêkirina pêvajo ya bê-şer: lêzkirina rêyê, tevlihevkirina jîngehê, kodkirina parametreyan, kontrolkirina deskriptorên mîras û girandina herêmên standard hemû berî `fork` tên qedandin; pêvajoya zarok tenê banga sîstemê yên asînkron û ewle li hember sînyalan bikar tîne, têkçûna `execve` bi boriya xeletiyê ya close-on-exec dîvê tê vegerandin û pêvajoya zarok tê berhevkirin.
- Bîrxaniya hevbeş a bênav a mûhrkirî: `shm_create` bi `memfd_create` cihê bîr xweş û bi `F_SEAL_SHRINK` mûhr dike, ji nûbûna navê `/dev/shm` û bîna qelsiyê dûr dike; `shm_from_raw` berî stûna dewlemendiya xwe, karîgeriya deskriptorê dîsa lêkolîn dike.
- Guhdarîkirina bi deskriptorekê: `LinuxDirWatch` tenê deskriptorek `inotify` ya ne-asteng û nîşaneyek guhdarîkirina navxweyî digire, navên bûyeran li gorî baytên asayî tên şîrovekirin; `open_pidfd` û `reap_pidfd` bi `pidfd` li çûna pêvajoya zarok hê dike, navxweyî kevn dîvê `waitpid`.

## Girtina Taybetmendiyan

| Navê taybetmendiyê | Wekî hev vekirî | Hêza zêde |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Taybetmendî vala bi destpêkê | Tu | `LinuxSysError`, modûla `topo` (topoloxî, girandina kerê, saeta monoton) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls` | Tu | Taybetmendî vala; `SOL_TLS`, `TCP_ULP`, guherbarên `TLS_*`, qalibên serekeyên tomarê û `install_ktls_key` li Linux hêj jî tên kombîn |
| `proc` | Tu | `proc_spawn`, `proc_kill` |
| `shm` | Tu | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` û vegerandina `POSIX_SUPPORTED` |
| `watch` | Tu | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Armanca ne-Linux tenê modûla xeletiyê û `LinuxSysError` dibêje, hemû modûlên din bi `cfg` ve tên derxistin, crate hê dikare bi normal were kombîn kirin, ji bo kontrolkirina dilîşka qada karkirinê hêsan e.

## Rêzkirina Pelan

- `src/lib.rs`: rêzkirina modûlan û girtina taybetmendiyan.
- `src/error.rs`: `LinuxSysError` û veguherandina bo `IoError`.
- `src/topo.rs`: maska nêzîkbûnê, şîrovekirina kerên mezin-biçûk û NUMA ya sysfs, girandina kerê, `parse_cpu_list`, CPU-ya niha, `LinuxTopo`, `LinuxClock` û `mono_now_ns`.
- `src/eventfd.rs`: çêkirin û valakirina hejmarbixa vekirinê ya ku ji hêla her du paşxaneyên Linux ve tê parvekirin.
- `src/volume.rs`: cihêbûna blokên qertelê û lêzkirina tevgera mezin-biçûk, ji bo lêzkirina pergalan bi karanîna pir û çêketina mûşekira barkirinê tê parvekirin.
- `src/ktls.rs`: guherbarên TLS-a navxweyî, qalibên serekeyên tomarê, `probe_kernel_tls` û `install_ktls_key` (li Linux hêj jî tên kombîn, taybetmendiya `ktls` vala tê bihîstinkirin ji bo domandina ortogonalîteya nexşeya bihîstînan).
- `src/signal.rs`: hilgênera `sigaction`, cihên deskriptora vekirinê, qayda-navxweyî ya asteya pêvajo û destgira sînyalên (taybetmendiya `signal`).
- `src/fs_bulk.rs`: lêzkirina `getdents64` ya bi karanîna pir û metadata ya `statx` (taybetmendiya `fs`).
- `src/proc.rs`: çêkirina `fork`/`execve` ya bê-şer, lîsteya spakirina deskriptoran û radestkirina sînyalan (taybetmendiya `proc`).
- `src/shm.rs`: danîn, kişandin û xêzkirina bîrxaniya hevbeş a mûhrkirî ya `memfd` (taybetmendiya `shm`).
- `src/watch.rs`: guhdarîkirina rêgezê ya `inotify`, li benda derketina pêvajoyê ya `pidfd` û maskeya pollkirinê ya deskrîptora xav (taybetmendiya `watch`); `drive_dir_watch`, `wait_proc_exit` û `wait_raw_fd` cudahiyên pêvajoya bendewariyê yên ku tenê di her du paşperdeyên Linux de mane kom dikin.
- `src/mount.rs`: mûşekira `/proc/self/mountinfo`, cudahîkirina rêzkirî û guhdarîkirina barkirinê (taybetmendiya `watch`).

## Bikaranîn û Navber

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Tenê kera lojîk a ku maska nêzîkbûna navxweyî dihêlê vedigere, cpuset a konteynerê û taskset bi xweber bandor dikin.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Hilbera niha dişopîne û bi xwendina dîsa kontrol dike.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Saeta monoton a nanosecan, xala eslê xwe erê, tenê dikare bi xwendina heman saetê were berawirdkirin.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topoloxî û Saet

`probe_cpu_li` kera lojîk a destûrkirî vedigere; `LinuxTopo` û `LinuxClock` bi serê xwe `Topology` û `Clock` pêk tînin. `pin_current` hilberê dişopîne, `confine_current` hilberê di ser komek keran de sînorkir û nermiya rêzkirinê parast, `pin_verify` bi xwendina dîsa kontrol dike.

### TLS-a Navxweyî

`TlsCryptoInfo` û serekeyên tomarên şandin/standin li gorî rêzkirina `linux/tls.h` in, `probe_kernel_tls` encama lêkolînê carekê dihewîne, `install_ktls_key` serekeyê li ser sokeretê dike.

### Guhdarîkirina Pergalan û Pêvajo

`LinuxDirWatch::open` guhdarîkirina `inotify` çêdike, `drain_event_li` bûyeran li gorî baytên asayî şîrove dike; `open_pidfd` û `reap_pidfd` li çûna pêvajoya zarok hê dike, navxweyî kevn dîvê `waitpid`.

### Bîrxaniya Hevbeş

`shm_create` bi `memfd_create` cihê bîr xweş û bi `F_SEAL_SHRINK` mûhr dike, `shm_from_raw` berî stûna deskriptorê karîgeriyê kontrol dike.
