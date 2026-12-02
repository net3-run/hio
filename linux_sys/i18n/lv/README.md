# hio_linux_sys

hio izpildes vides Linux specifiskās sistēmas primitīvu pamatne, ko kopīgi lieto `io_uring` pabeigšanas veida aizmure un `epoll` gatavības veida aizmure: topoloģijas izmeklēšana, monotons pulkstenis, kodola TLS, katalogu kopēja skenēšana, procesu atvasināšana, anonīma koplietojamā atmiņa, signālu dzinējs, kā arī uz `inotify` un `pidfd` balstīta failu un procesu novērošana.

Aba Linux aizmuru pabeigšanas mehānismi atšķiras, bet zem esošie sistēmas izsaukumi ir gandrīz identiski. Šīs primitīvas tiek centralizētas vienā vietā, aizmure saglabā tikai notikumu apli un kontrakta saistīšanu, kodola atšķirības izsaka ar `cfg` un īpašumu vārtiem.

## Galvenās īpašības

- Topoloģiju nolasiet vienā kārtā: `probe_cpu_li` lasa tikai kodola ziņoto afinitātes masku un sysfs atribūtus, konteinera cpuset un `taskset` ierobežojumi darbojas dabiski; lielo un mazo kodolu, NUMA mezglu un SMT brāļu grupu parsēšana notiek kopā, `LinuxTopo` un `LinuxClock` tieši realizē `Topology` un `Clock`.
- Kodolu piesaiste un pulkstenis atdalīti: `pin_current` iestata afinitātes masku un atmiņas politiku, `confine_current` ierobežo vīteni uz CPU grupas, saglabājot plānošanas elastību, `pin_verify` pārbauda, vai pašreizējā vītene ir piesaistīta tikai mērķa CPU, `mono_now_ns` nolasīt `CLOCK_MONOTONIC` nanosekundēs.
- Kodola TLS tieši atspoguļo kodola ABI: `TlsCryptoInfo` un trīs reģistra atslēgu struktūras izvietotas pēc `linux/tls.h` baitu līmenī, izmērs, izlīdzinājums un nobīdes pārbaudāmi ar kompilācijas laika apgalvojumiem, atslēgas baits izdzēsts ar nestabilo rakstīšanu destrukturējot. `probe_kernel_tls` procesa iekšienē kešoj vienas reizes izmeklēšanas rezultātu; pēc atslēgas veiksmīgas uzstādīšanas mēģina iespējot `TLS_TX_ZEROCOPY_RO` (5.19+) un `TLS_RX_EXPECT_NO_PAD` (6.0+), vecā kodola noraidīšana neietekmē uzstādīšanu.
- Procesa līmeņa signālu dzinējs: `sigaction` apkalpotājs tikai palielina bez slēdzene paaudžu skaitītāju un ieraksta reģistrētajā pamodināšanas deskriptorā; `LinuxSignalState` pēc paaudzes fiksē piegādi gaidīšanas bitā, `0 -> 1` uzstādīšana un `1 -> 0` atjaunošana koplieto vienu procesa apstrādi.
- Vienas kārtas kataloga skenēšana: `read_dir_bulk` ieciklo `getdents64` uz vienu kataloga deskriptoru, katru ierakstu papildina ar metadatu via `statx` uz tā paša deskriptora, vecā kodolā atpakaļgaita uz `fstatat`; `volume_info` ar `statfs` un `FS_IOC_GETFLAGS` nosaka vietu un lielo/mazo burtu apvienošanu.
- Bez sacensībām procesu atvasināšana: ceļa meklēšana, vides apvienošana, argumentu kodēšana, pārmantoto deskriptoru validācija un standarta plūsmu savienošana pabeigta pirms `fork`; meitas process izmanto tikai asinhroni signālam drošus sistēmas izsaukumus, `execve` kļūda tiek nodota caur close-on-exec kļūdu cauruli un meitas process tiek atgūts.
- Aizslēgta anonīma koplietojamā atmiņa: `shm_create` piešķir ar `memfd_create` un aizslēdz ar `F_SEAL_SHRINK`, izvārs no `/dev/shm` nosaukumu konfliktiem un krāšas atlikumiem; `shm_from_raw` pirms apmaiņas tiesību pieņemšanas vispirms pārbauda deskriptora derīgumu.
- Viena deskriptora novērošana: `LinuxDirWatch` tur tikai vienu neblokojošu `inotify` deskriptoru un vienu kodola novērošanas ID, notikumu nosaukumi analizēti pēc izaugšu baits; `open_pidfd` un `reap_pidfd` ar `pidfd` gaida meitas procesa beigas, vecā kodolā atpakaļgaita uz `waitpid`.

## Īpašumu vārti

| Īpašuma nosaukums    | Kopā ieslēgti         | Jaunā funkcionalitāte                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Noklusētais tukšais īpašums | Nav              | `LinuxSysError`, `topo` modulis (topoloģija, kodolu piesaiste, monotons pulkstenis)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Nav               | Tukšs īpašums; `SOL_TLS`, `TCP_ULP`, `TLS_*` konstantes, reģistra atslēgu struktūras un `install_ktls_key` Linux vienmēr tiek kompilēti |
| `proc`    | Nav               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Nav               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` un atkopā izlaists `POSIX_SUPPORTED`                                |
| `watch`   | Nav               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Ne-Linux mērķos tiek kompilēti tikai kļūdu modulis un `LinuxSysError`, pārējie moduļi tiek izslēgti ar `cfg`, kreite var parasti tikt izveidota, atvieglojot visa darba vietas šķēles pārbaudi.

## Failu izkārtojums

- `src/lib.rs`: moduļu organizācija un īpašumu vārti.
- `src/error.rs`: `LinuxSysError` un pāreja uz `IoError`.
- `src/topo.rs`: afinitātes maska, sysfs lielo/mazo kodolu un NUMA parsēšana, kodolu piesaiste, `parse_cpu_list`, pašreizējā CPU, `LinuxTopo`, `LinuxClock` un `mono_now_ns`.
- `src/eventfd.rs`: abu Linux aizmuru kopīgais pamodināšanas skaitītāja izveidošana un iztukošana.
- `src/volume.rs`: apjoma bloku ģeometrija un lielo/mazo burtu apvienošanas izmeklēšana, kopīgs bulk kataloga skenēšanai un pievienošanas momentuzņēmumiem.
- `src/ktls.rs`: kodola TLS konstantes, reģistra atslēgu struktūras, `probe_kernel_tls` un `install_ktls_key` (Linux vienmēr tiek kompilēts, `ktls` īpašums paliek tukšs, lai uzturētu atkarību grafu ortogonālu).
- `src/signal.rs`: `sigaction` apkalpotājs, pamodināšanas deskriptora sloti, procesa līmeņa reģistrs un signālu rokturi (`signal` īpašums).
- `src/fs_bulk.rs`: `getdents64` kopēja skenēšana un `statx` metadati (`fs` īpašums).
- `src/proc.rs`: bez sacensībām `fork`/`execve` atvasināšana, deskriptoru baltā saraksta un signālu piegāde (`proc` īpašums).
- `src/shm.rs`: `memfd` aizslēgtas koplietotās atmiņas piešķiršana, importēšana un kartēšana (`shm` īpašums).
- `src/watch.rs`: `inotify` direktoriju novērošana, `pidfd` procesa iziešanas gaidīšana un neapstrādātu deskriptoru aptaujas maska (`watch` iespēja); `drive_dir_watch`, `wait_proc_exit` un `wait_raw_fd` apkopo vienīgās atlikušās gaidīšanas plūsmas atšķirības starp divām Linux aizmugurēm.
- `src/mount.rs`: `/proc/self/mountinfo` momentuzņēmums, kārtošanas atšķirības un pievienošanas novērošana (`watch` īpašums).

## Lietošana un saskarne

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Atgriež tikai kodola afinitātes maskas atļautos loģiskos kodolus, konteinera cpuset un taskset darbojas dabiski.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Piesaista pašreizējo vīteni un izlasa atpakaļ pārbaudei.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotons nanosekundu pulkstenis, sākotnējais punkts brīvs, salīdzināms tikai ar tā paša pulksteņa nolasījumiem.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topoloģija un pulkstenis

`probe_cpu_li` atgriež atļautos loģiskos kodolus; `LinuxTopo` un `LinuxClock` atbilstoši realizē `Topology` un `Clock`. `pin_current` piesaista vīteni, `confine_current` ierobežo vīteni uz kodolu grupas, saglabājot plānošanas elastību, `pin_verify` izlasa atpakaļ pārbaudei.

### Kodola TLS

`TlsCryptoInfo` un sūtīšanas/uztveršanas reģistra atslēgas izvietotas pēc `linux/tls.h` izkārtojuma, `probe_kernel_tls` kešoj vienas reizes izmeklēšanas rezultātu, `install_ktls_key` uzstāda atslēgu uz ligzdas.

### Katalogu un procesu novērošana

`LinuxDirWatch::open` izveido `inotify` novērošanu, `drain_event_li` notikumus analizē pēc izaugšu baits; `open_pidfd` un `reap_pidfd` gaida meitas procesa beigas, vecā kodolā atpakaļgaita uz `waitpid`.

### Koplietojamā atmiņa

`shm_create` piešķir ar `memfd_create` un aizslēdz ar `F_SEAL_SHRINK`, `shm_from_raw` pirms deskriptora pieņemšanas vispirms pārbauda derīgumu.
