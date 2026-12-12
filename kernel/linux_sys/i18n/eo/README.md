# hio_linux_sys

La Linux-ekzema bazo de sistempaj primumoj por la hio-rulumtempo, komune uzata de la `io_uring`-kompletiga fono kaj la `epoll`-preta fono: topologia detektado, monotona horloĝo, nuklea TLS, grupdosieruma skanado, proceza forigo, anona komuna memoro, signala motoro, kaj dosiera kaj proceza viglilado bazita sur `inotify` kaj `pidfd`.

La kompletigaj mekanismoj de la du Linux-fonoj diferas, sed la subaj sistemapeloj estas preskaŭ samaj. Tuj primumojn oni kunigas en unu loko; la fonoj tenas nur la eventaĉan cirkon kaj kontrakta ligo, kaj la nukleajn diferencojn esprimas `cfg` kaj trajta portalo.

## Nuklejaj ecoj

- Topologio estas unufoje legita: `probe_cpu_li` nur legas la nukle raportitan afinitetan maskon kaj sysfs-aj atributoj; la kontenera cpuset kaj `taskset`-limoj nature validas; grandaj kaj malgrandaj nukleoj, NUMA-nodoj kaj SMT-samnukleaj grupoj estas konjunkce analizitaj; `LinuxTopo` kaj `LinuxClock` rekte implementas `Topology` kaj `Clock`.
- Nukle-ligado kaj horloĝo estas apartigitaj: `pin_current` metas la afinitetan maskon kaj memortradicion, `confine_current` limas la ŝnuraton al grupo da CPU-oj kaj tenas agendotradiceblecon, `pin_verify` rekonfirmas ĉu la nuna ŝnurato estas nur ligita al la celo-CPU, `mono_now_ns` legas `CLOCK_MONOTONIC` nanosekundojn.
- Nuklea TLS senŝanĝe mapas la nuklan ABI: `TlsCryptoInfo` kaj tri specoj de registro-ŝlosilaj strukturoj estas ĉibyte layout-igitaj laŭ `linux/tls.h`; grandeco, kunordigo kaj deŝovo estas kontrolitaj per kompila-epokaj asertoj; ŝlosilaj bajtoj estas nuligitaj per volatile-skribo ĉe detruo. `probe_kernel_tls` kaŝmemoras unufoje detektitan rezulton ene de la procezo; post ŝlosila instalo-sukceso, oni provas enigi `TLS_TX_ZEROCOPY_RO` (5.19+) kaj `TLS_RX_EXPECT_NO_PAD` (6.0+); malnova nukleo-refuzo ne influas la instaladon.
- Proceza nivela signala motoro: la `sigaction`-traktanto nur incrementas senŝlosilan generacian nombro-n kaj skribas en registritan vek-deskriptoron; `LinuxSignalState` laŭ generacio ŝlosas la liveron al atenda bito; `0 -> 1` instalo kaj `1 -> 0` restaŭro komunas unu procezan traktadon.
- Unufoja dosieruma skanado: `read_dir_bulk` cirklas `getdents64` sur unu dosieruma deskriptoro; ĉiu eniro uzu la saman deskriptoron por `statx` por kompletigi metadatumojn; malnovaj nukleoj repliĝas al `fstatat`; `volume_info` juĝas spacon kaj grandmalgrandecan faldadon per `statfs` kaj `FS_IOC_GETFLAGS`.
- Senkonkurenca proceza forigo: vojaĉa serĉo, ambienta kunfando, argumenta kodigo, hereda deskriptora kontrolo kaj norma flu-alkroĉo estas ĉiuj finitaj antaŭ `fork`; la infana procezo nur uzas asinkron-signal-sekurajn sistemapelojn; `execve`-fiasko estas retrosendita per close-on-exec-erara tubo kaj la infana procezo estas rekuperita.
- Sigilita anona komuna memoro: `shm_create` allokas per `memfd_create` kaj sigilas per `F_SEAL_SHRINK`, evitante `/dev/shm`-nomkonegojn kaj kraŝ-restaĵojn; `shm_from_raw` detektas deskriptoran validecon antaŭ preni posedaĵon.
- Unu-deskriptora viglilado: `LinuxDirWatch` tenas nur unu neblokan `inotify`-deskriptoron kaj unu nuklan watch-identifikilon; eventnomoj estas analizitaj per krudaj bajtoj; `open_pidfd` kaj `reap_pidfd` atendas infanan procezan eliron per `pidfd`; malnovaj nukleoj repliĝas al `waitpid`.

## Trajta portalo

| Trajtnomo    | Kunŝaltataj         | Nova kapableco                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Defaŭlte malplena trajto | Nu              | `LinuxSysError`, `topo`-modulo (topologio, nukle-ligado, monotona horloĝo)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Nu               | Malplena trajto; `SOL_TLS`, `TCP_ULP`, `TLS_*`-konstantoj, registro-ŝlosilaj strukturoj kaj `install_ktls_key` ĉiam kompiliĝas sub Linux |
| `proc`    | Nu               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Nu               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` kaj reeksportita `POSIX_SUPPORTED`                                |
| `watch`   | Nu               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Ne-Linux-celoj kompilas nur eraraĵomodulojn kaj `LinuxSysError`; ĉiuj aliaj moduloj estas ekskluditaj per `cfg`; la crate ankoraŭ konstrueblas normale, por tranĉa kontrolado de la tuta laborzono.

## Dosieraro

- `src/lib.rs`: modula organizado kaj trajta portalo.
- `src/error.rs`: `LinuxSysError` kaj konvertado al `IoError`.
- `src/topo.rs`: afiniteta masko, sysfs grandmalgrandaj nukleoj kaj NUMA-analizo, nukle-ligado, `parse_cpu_list`, nuna CPU, `LinuxTopo`, `LinuxClock` kaj `mono_now_ns`.
- `src/eventfd.rs`: vekanta kontatoro kreo kaj malplenalado komune uzata de la du Linux-fonoj.
- `src/volume.rs`: voluma blokgeometrio kaj grandmalgranda faldodetekto, por grupdosieruma skanado kaj mont-snapŝuto komune.
- `src/ktls.rs`: nukleaj TLS-konstantoj, registro-ŝlosilaj strukturoj, `probe_kernel_tls` kaj `install_ktls_key` (ĉiam kompilitaj sub Linux; la `ktls`-trajto restas malplena por konservi la dependan grafon ortogonale).
- `src/signal.rs`: `sigaction`-traktanto, vek-deskriptora spaco, proceza nivela registro kaj signala poŝeno (`signal`-trajto).
- `src/fs_bulk.rs`: `getdents64`-grupskanado kaj `statx`-metadatumoj (`fs`-trajto).
- `src/proc.rs`: senkonkurenca `fork`/`execve`-forigo, deskriptora blanklisto kaj signala livero (`proc`-trajto).
- `src/shm.rs`: `memfd`-sigilita komuna memora aloko, importo kaj mapado (`shm`-trajto).
- `src/watch.rs`: `inotify`-observado de dosierujoj, `pidfd`-atendo por proceza eliro kaj krudpriskribila enketmasko (trajto `watch`); `drive_dir_watch`, `wait_proc_exit` kaj `wait_raw_fd` kunigas la solajn restantajn diferencojn de la atendfluo inter la du Linuxaj malantaŭaĵoj.
- `src/mount.rs`: `/proc/self/mountinfo`-snapŝuto, ordenita diferenco kaj montigado-viglilado (`watch`-trajto).

## Uzado kaj interfaco

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Nur rendimento de logikaj nukleoj permisitaj de la nuklea afiniteta masko; kontenera cpuset kaj taskset nature validas.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Ligas la nunan ŝnuraton kaj re-legas por kontrolo.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotona nanosekunda horloĝo, arbitra origo, komparebla nur kun samhorloĝaj legoj.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologio kaj horloĝo

`probe_cpu_li` rendimento de permesitaj logikaj nukleoj; `LinuxTopo` kaj `LinuxClock` rekte implementas `Topology` kaj `Clock`. `pin_current` ligas la ŝnuraton, `confine_current` limas la ŝnuraton al grupo de nukleoj kaj tenas agendotradiceblecon, `pin_verify` re-legas por kontrolo.

### Nuklea TLS

`TlsCryptoInfo` kaj sendaj/rajaj registro-ŝlosiloj layout-igitaj laŭ `linux/tls.h`; `probe_kernel_tls` kaŝmemoras unu detektan rezulton; `install_ktls_key` instalas ŝlosilon sur soklo.

### Dosieruma kaj proceza viglilado

`LinuxDirWatch::open` kreas `inotify`-viglilon; `drain_event_li` analizas eventojn per krudaj bajtoj; `open_pidfd` kaj `reap_pidfd` atendas infanan procezan eliron; malnovaj nukleoj repliĝas al `waitpid`.

### Komuna memoro

`shm_create` allokas per `memfd_create` kaj sigilas per `F_SEAL_SHRINK`; `shm_from_raw` kontrolo validon antaŭ preni la deskriptoron.
