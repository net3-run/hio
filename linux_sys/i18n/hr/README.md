# hio_linux_sys

Temelj Linux-specifičnih sustavnih primitiva hio runtimea, koji zajednički koriste backend na temelju dovršavanja (`io_uring`) i backend na temelju spremnosti (`epoll`): otkrivanje topologije, monoton sat, jezgrni TLS, skupno skeniranje direktorija, izvedba procesa, anonima zajednička memorija, signalni sustav, te praćenje datoteka i procesa temeljeno na `inotify` i `pidfd`.

Mehanizmi dovršavanja dva Linux backenda razlikuju se, ali ležeći pozivi sustava gotovo su identični. Ovi primitivi centralizirani su na jednom mjestu; backend zadržava samo event loop i vezu ugovora, a razlike jezgre izražene su putem `cfg` i gate značajki.

## Ključne značajke

- Topologija se pročitava u jednom prolazu: `probe_cpu_li` čita samo afinitetnu masku i sysfs atribute koje prijavljuje jezgra; cpuset kontejnera i ograničenja `taskset` automatski se primjenjuju; velike i male jezgre, NUMA čvorovi i SMT grupe analiziraju se odjednom, a `LinuxTopo` i `LinuxClock` izravno implementiraju `Topology` i `Clock`.
- Vezanje jezgre i sat razdvojeni su: `pin_current` postavlja afinitetnu masku i strategiju memorije, `confine_current` ograničava nit na skup CPU-jeva čuvajući elastičnost raspoređivanja, `pin_verify` provjerava je li trenutna nit vezana isključivo na ciljani CPU, a `mono_now_ns` čita nanosekunde s `CLOCK_MONOTONIC`.
- Jezgrni TLS preslikava jezgrni ABI doslovno: `TlsCryptoInfo` i tri strukture ključeva zapisa raspoređene su bajt-po-bajt u skladu s `linux/tls.h`; dimenzije, poravnanje i pomaci provjerava compile-time assert, a bajtove ključa pri uništavanju poništava volatile pisanje. `probe_kernel_tls` u procesu kešira jedan rezultat otkrivanja; nakon uspješne instalacije ključa trudi se uključiti `TLS_TX_ZEROCOPY_RO` (5.19+) i `TLS_RX_EXPECT_NO_PAD` (6.0+), a odbijanje starijih jezgri ne utječe na instalaciju.
- Signalni sustav procesne razine: `sigaction` procesor samo inkrementira bez-zaključni generacijski brojač i piše u registrirani opisnik buđenja; `LinuxSignalState` generacijski latchira dostavu u bit izravanja, a `0 -> 1` instalacija i `1 -> 0` povratak dijele jednu procesnu obradu.
- Skeniranje direktorija u jednom prolazu: `read_dir_bulk` u petlji poziva `getdents64` na jednom deskriptoru direktorija; svaki unos dopunjuje metapodatkima pomoću `statx` na istom deskriptoru, a starije jezgre koriste `fstatat` kao fallback; `volume_info` preko `statfs` i `FS_IOC_GETFLAGS` određuje prostor i folding veličine slova.
- Izvedba procesa bez utrke: pretraga putanje, spajanje okruženja, kodiranje parametara, provjera naslijeđenih deskriptora i povezivanje standardnih tokova završava se prije `fork`-a; kći proces koristi isključivo pozive sustava sigurne za asinkronske signale, neuspjeh `execve`-a prenosi se kroz close-on-exec kanal za greške i kći se oporavi.
- Zapečaćena anonima zajednička memorija: `shm_create` rezervira putem `memfd_create` i zapečaćava s `F_SEAL_SHRINK`, izbjegavajući sukobljavanje imena u `/dev/shm` i ostatke srušenih procesa; `shm_from_raw` prije preuzimanja vlasništva provjerava valjanost deskriptora.
- Praćenje jednim deskriptorom: `LinuxDirWatch` drži samo jedan neblokiran `inotify` deskriptor i jedan kernel watch identifier; naziv događaja analizira se iz sirovih bajtova; `open_pidfd` i `reap_pidfd` putem `pidfd` čekaju završetak kćeri procesa, a starije jezgre koriste `waitpid` kao fallback.

## Gate značajki

| Naziv značajke | Aktivira i    | Nove mogućnosti                                                                                |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Zadano prazna značajka | Ne | `LinuxSysError`, `topo` modul (topologija, vezanje jezgre, monoton sat)                        |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Ne               | Prazna značajka; konstante `SOL_TLS`, `TCP_ULP`, `TLS_*`, strukture ključeva zapisa i `install_ktls_key` na Linuxu su uvijek kompilirane |
| `proc`    | Ne               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Ne               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` i ponovno izvezeno `POSIX_SUPPORTED`                          |
| `watch`   | Ne               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Ciljevi osim Linuxa kompiliraju samo modul za greške i `LinuxSysError`; svi ostali moduli isključeni su putem `cfg`, pa crate i dalje ispravno grade, što olakšava provjere presjeka cijelog radnog prostora.

## Raspored datoteka

- `src/lib.rs`: organizacija modula i gate značajki.
- `src/error.rs`: `LinuxSysError` i konverzija u `IoError`.
- `src/topo.rs`: afinitetna maska, sysfs analiza velikih i malih jezgri i NUMA, vezanje jezgre, `parse_cpu_list`, trenutni CPU, `LinuxTopo`, `LinuxClock` i `mono_now_ns`.
- `src/eventfd.rs`: kreiranje i ispraznjavanje brojača buđenja zajedničkih za dva Linux backenda.
- `src/volume.rs`: detekcija geometrije bloka volumena i foldinga veličine slova, zajednička za batch skeniranje direktorija i snapshot montaže.
- `src/ktls.rs`: jezgrne TLS konstante, strukture ključeva zapisa, `probe_kernel_tls` i `install_ktls_key` (na Linuxu uvijek kompilirano, `ktls` značajka ostaje prazna radi ortogonalnosti grafa ovisnosti).
- `src/signal.rs`: `sigaction` procesor, slotovi opisnika buđenja, procesni registar i signalne ručke (`signal` značajka).
- `src/fs_bulk.rs`: `getdents64` batch skeniranje i `statx` metapodaci (`fs` značajka).
- `src/proc.rs`: izvedba `fork`/`execve` bez utrke, bijela lista deskriptora i dostava signala (`proc` značajka).
- `src/shm.rs`: alokacija, uvoz i mapiranje `memfd` zapečaćene zajedničke memorije (`shm` značajka).
- `src/watch.rs`: `inotify` nadzor direktorija, `pidfd` čekanje na izlaz procesa i maska za anketiranje sirovih deskriptora (značajka `watch`); `drive_dir_watch`, `wait_proc_exit` i `wait_raw_fd` objedinjuju preostale razlike u tijeku čekanja između dvaju Linux pozadinskih sustava.
- `src/mount.rs`: snapshot `/proc/self/mountinfo`, sortiran diff i praćenje montaže (`watch` značajka).

## Korištenje i sučelje

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Vraća samo logičke jezgre koje dopušta jezgrna afinitetna maska; cpuset kontejnera i taskset automatski se primjenjuju.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Vezanje trenutne niti i ponovno čitanje za provjeru.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotone nanosekunde, proizvoljni početak, uspoređuj samo s čitanjima istog sata.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologija i sat

`probe_cpu_li` vraća dopuštene logičke jezgre; `LinuxTopo` i `LinuxClock` implementiraju `Topology` i `Clock` za respektivno. `pin_current` veže nit, `confine_current` ograničava nit na skup jezgri čuvajući elastičnost raspoređivanja, `pin_verify` provjerava ponovnim čitanjem.

### Jezgrni TLS

`TlsCryptoInfo` i ključevi zapisa za prijem i slanje raspoređeni su u skladu s `linux/tls.h`; `probe_kernel_tls` kešira jedan rezultat otkrivanja, a `install_ktls_key` instalira ključ na socketu.

### Praćenje direktorija i procesa

`LinuxDirWatch::open` stvara `inotify` praćenje, `drain_event_li` analizira događaje iz sirovih bajtova; `open_pidfd` i `reap_pidfd` čekaju završetak kćeri procesa, a starije jezgre koriste `waitpid` kao fallback.

### Zajednička memorija

`shm_create` rezervira putem `memfd_create` i zapečaćava s `F_SEAL_SHRINK`, `shm_from_raw` prije preuzimanja deskriptora provjerava valjanost.
