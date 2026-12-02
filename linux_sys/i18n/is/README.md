# hio_linux_sys

Linux-eiginlegur kerfisfrumstilla grunnur fyrir hio-vélrann, sem bæði `io_uring`-lokunarhálfur og `epoll`-klærðisshálfur deila: netfrumgerðargreining, einbeint klukka, kjarnat TLS, rýmissköpun, ferlisfæðing, ónefnd samdeilt minni, merkjahreyfl, og skjal- og ferlisvarðskipti byggð á `inotify` og `pidfd`.

Lokunarvirkni tveggja Linux-hálfa er ólík, en kerfisgögnin undir eru nær eins. Þessar frumstillur eru samfelldar á einum stað, hálfarnir halda aðeins atburðahringum og samningsbókum, og kjarnamunur er táknaður með `cfg` og eiginleikasíun.

## Grunnatriði

- Netfrumgerð lesin í einu: `probe_cpu_li` les aðeins samstöðumasku og sysfs-eiginleika sem kjarninn tilkennir, íbúðar cpuset- og `taskset`-takmarkanir gilda sjálfkrafa; stór- og lítilkjarnar, NUMA-nútur og SMT-kjarnahópar greindir í einu, `LinuxTopo` og `LinuxClock` gilda beint sem `Topology` og `Clock`.
- Kjarnabinding og klukka aðskilin: `pin_current` stillir samstöðumasku og minnisstefnu, `confine_current` takmarkar þráð í kjarnaás og kemur við stjórnþreifimögnun, `pin_verify` athvarpar hvort núverandi þráð sé aðeins bundinn við markkjarna, `mono_now_ns` les `CLOCK_MONOTONIC` í nánósekúndum.
- Kjarnat TLS varpa beint í kjarna ABI: `TlsCryptoInfo` og þrjár skipunarlykilagerðir fylgja `linux/tls.h` víddum, stærð, samstilling og hliðrun girt með tímasöfnunarprófunum, lykilvíddir eyddar með óðrum skrifu við útskrá. `probe_kernel_tls` geymir einu sinni skoðunarafurð á ferli; eftir að lykill er settur, er reynsla gerð við að virkja `TLS_TX_ZEROCOPY_RO` (5.19+) og `TLS_RX_EXPECT_NO_PAD` (6.0+), sem eldri kjarnar hafa ekki; afvísun skemmst ekki setningunni.
- Ferlismerkjahreyfl: `sigaction`-vistunari eykur aðeins án skrunings aldarfjölda og skrefar inn á skráðan vekjarás; `LinuxSignalState` festur skipun í biðstæðu samkvæmt aldri, `0 -> 1` setning og `1 -> 0` endurkjöfun deila einni ferlisvistun.
- Eina ferlur rýmissköpun: `read_dir_bulk` keyr í hring á einum rýmiskilingsási með `getdents64`, hver skrálisti fullkominn með `statx` á sama ási, eldri kjarnar skrefa aftur með `fstatat`; `volume_info` metur stað og háls/læg skiptingu með `statfs` og `FS_IOC_GETFLAGS`.
- Kamplaus ferlisfæðing: gögnaleit, umhverfissamruni, stillingakóðun, skilingsátta skýring og stöðlstraumursetning lokið áður en `fork`; undirferli notar aðeins ótímabundnar merkjauðkennar sem kerfisgögn, `execve` mistók skrefar aftur með slótt-á-virkjun villu pípu og undirferli er sótt.
- Innlokkuð ónefnd samdeilt minni: `shm_create` skrefar með `memfd_create` og lokar með `F_SEAL_SHRINK`, kemur í veg fyrir `/dev/shm` nafnkipp og hvorkaup; `shm_from_raw` skoðar ása gildni áður en eign tekur við.
- Eitt ási varðskipti: `LinuxDirWatch` heldur aðeins einum óstimplandi `inotify` ási og einu kjarna vaktamerki, atburðarnöfn greind beint úr víddum; `open_pidfd` og `reap_pidfd` bíða með `pidfd` eftir að undirferli ljúki, eldri kjarnar skrefa aftur með `waitpid`.

## Eiginleikasíun

| Eiginleikasafn    | Samtengt virkjað         | Nýjir getur                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Sjálfgefinn tómr eiginleiki | Engin              | `LinuxSysError`, `topo` eining (netfrumgerð, kjarnabinding, einbeint klukka)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Engin               | Tómr eiginleiki; `SOL_TLS`, `TCP_ULP`, `TLS_*` fastar, skipunarlykilagerðir og `install_ktls_key` kóðar alltað á Linux |
| `proc`    | Engin               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Engin               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` og endurgreidd `POSIX_SUPPORTED`                                |
| `watch`   | Engin               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Ó-Linux markmið kóðar aðeins villueiningu og `LinuxSysError`, allar aðrar einingar útundan með `cfg`, crate byggjast samt vel, sem auðveldar yfirgripandi skurðsýn á heila vinnusvæðinu.

## Skjalauppsetning

- `src/lib.rs`: Einingskipan og eiginleikasíun.
- `src/error.rs`: `LinuxSysError` og umbreyting í `IoError`.
- `src/topo.rs`: Samstöðumaska, sysfs stór-/lítilkjaran og NUMA greining, kjarnabinding, `parse_cpu_list`, núverandi CPU, `LinuxTopo`, `LinuxClock` og `mono_now_ns`.
- `src/eventfd.rs`: Vekjaratalskrefa og hreinsun sem bæði Linux-hálfur deila.
- `src/volume.rs`: Rýmis blokkfrumgerð og háls/læg skiptingarvottun, sameiginlegt rýmissköpun og festmynd.
- `src/ktls.rs`: Kjarnat TLS fastar, skipunarlykilagerðir, `probe_kernel_tls` og `install_ktls_key` (kóðar alltað á Linux, `ktls` eiginleiki helst tómur til að halda skilgreiningargraf rétthórs).
- `src/signal.rs`: `sigaction`-vistunari, vekjaáslóðir, ferlisskrá og merkagripir (`signal` eiginleiki).
- `src/fs_bulk.rs`: `getdents64` mælski skoðun og `statx` lýsigögn (`fs` eiginleiki).
- `src/proc.rs`: Kamplaus `fork`/`execve` fæðing, skilingsátta hvíttlær og merkipóst (`proc` eiginleiki).
- `src/shm.rs`: `memfd` innlokuð samdeilt minni: skref, innflutning og varpa (`shm` eiginleiki).
- `src/watch.rs`: `inotify` möppuvöktun, `pidfd` bið eftir að ferli hætti og pollunarmaska fyrir hráa skráarlykla (`watch` eiginleiki); `drive_dir_watch`, `wait_proc_exit` og `wait_raw_fd` sameina þann mismun sem eftir er á biðflæði tveggja Linux bakenda.
- `src/mount.rs`: `/proc/self/mountinfo` festmynd, raðað munur og festvarðskipti (`watch` eiginleiki).

## Notkun og skynslóð

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Aðeins skrifar heim eiginlegum kjarnum sem kjarnasamstöðumaskur leyfir; íbúðar cpuset og taskset gilda sjálfkrafa.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Binda núverandi þráð og endurlauma til staðfestingar.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Einbeint nánósekúnduklukka, uppruni hvern sem er, aðeins samanburðar við sömu klukku lesningu.
  let _now = mono_now_ns();
  Ok(())
}
```

### Netfrumgerð og klukka

`probe_cpu_li` skrefar heim leyfða eiginlegum kjarna; `LinuxTopo` og `LinuxClock` gilda sem `Topology` og `Clock`. `pin_current` bindur þráð, `confine_current` takmarkar þráð í kjarnaás og kemur við stjórnþreifimögnun, `pin_verify` endurlaumar til staðfestingar.

### Kjarnat TLS

`TlsCryptoInfo` og sendi/móttaki skipunarlyklar fylgja `linux/tls.h` frumgerð, `probe_kernel_tls` geymir einu sinni skoðunarafurð, `install_ktls_key` setur lykil á stak.

### Rými- og ferlisvarðskipti

`LinuxDirWatch::open` stofnar `inotify` varðskipti, `drain_event_li` greinir atburði beint úr víddum; `open_pidfd` og `reap_pidfd` bíða eftir að undirferli ljúki, eldri kjarnar skrefa aftur með `waitpid`.

### Samdeilt minni

`shm_create` skrefar með `memfd_create` og lokar með `F_SEAL_SHRINK`, `shm_from_raw` staðfestir ása gildni áður en eign tekur við.
