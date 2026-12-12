# hio_linux_sys

Osnova izključno za Linux sistemskih primitivov hio runtimesa, ki jo skupno uporabljata ozadje `io_uring` z dokončanjem in ozadje `epoll` s pripravljenostjo: raziskava topologije, monotono uriranje, jedrski TLS, množično raziskovanje imenikov, izpeljavanje procesov, anonimen skupni pomnilnik, signalni motor ter opazovanje datotek in procesov s pomočjo `inotify` in `pidfd`.

Ozadji dveh Linux imata različna mehanizma dokončanja, a ležeči sistemski klici so skoraj enaki. Zbiranje teh primitivov na enem mestu omogoči ozadjem, da ohrani samo zanko dogodkov in vezavo pogodb, jedrske razlike pa izražajo `cfg` in vrzelna ograjenost.

## Glavne lastnosti

- Topologija se prebere enkratno: `probe_cpu_li` prebere le afinitetno masko, ki jo poroča jedro, in lastnosti sysfs, omejitvi kontejnerskega cpuset in `taskset` delujejo naravno; velika in majhna jedra, NUMA vozli ter SMT skupine enega jedra se razrešijo skupaj, `LinuxTopo` in `LinuxClock` neposredno ujemata `Topology` in `Clock`.
- Pripetanje z jedrom in uriranje sta ločena: `pin_current` nastavi afinitetno masko in strategijo pomnilnika, `confine_current` omezi navoj na skupino CPU in ohrani fleksibilnost razporejanja, `pin_verify` preveri, ali je tekoči navoj pripet izključno na ciljni CPU, `mono_now_ns` prebere nanosekunde `CLOCK_MONOTONIC`.
- Jedrski TLS neposredno preslika jedrsko ABI: `TlsCryptoInfo` in trije ključni zapisni strukturni tipi so postavljeni po `linux/tls.h` bajt za bajtom, velikost, poravnava in odmik preverjajo trditve v času prevajanja, ključni bajti se ob uničenju počistijo s volatile pisavo. `probe_kernel_tls` v procesu medpomni enkratno raziskavo; po uspešni namestitvi ključa se po moči omogoči `TLS_TX_ZEROCOPY_RO` (5.19+) in `TLS_RX_EXPECT_NO_PAD` (6.0+), zavrnitev starejših jeder ne vpliva na namestitev.
- Procesni signalni motor: `sigaction` obdelovalec samo poviša nezaklenjen generacijski števec in zapiše v registrirani budilni deskriptor; `LinuxSignalState` po generaciji zaklene oddajo v čakalni bit, namestitev `0 -> 1` in povrnitev `1 -> 0` si delita en procesni postopek.
- Enoprogno raziskovanje imenika: `read_dir_bulk` v zanki kliče `getdents64` na enem imeniškem deskriptorju, vsak vnos dopolni s `statx` na istem deskriptorju, starejša jedra uporabijo `fstatat`; `volume_info` določi prostino in prepogibanje velikosti črk s `statfs` in `FS_IOC_GETFLAGS`.
- Izpeljavanje procesov brez tekmovanja: iskanje poti, združevanje okolja, kodiranje parametrov, preverjanje dedovanih deskriptorjev in povezovanje standardnih tokov se izvede pred `fork`; podproces klice le sistemske klice varne pred asinhronimi signali, neuspeh `execve` se povrne prek cevi napake close-on-exec in podproces se pobere.
- Zaprt anonimen skupni pomnilnik: `shm_create` dodeli s `memfd_create` in zapre s `F_SEAL_SHRINK`, da se izogne naslovnim sporem in ostankom ob sesutju v `/dev/shm`; `shm_from_raw` pred prevzemom lastništva preveri veljavnost deskriptorja.
- Enoprogno opazovanje: `LinuxDirWatch` drži le en neblokirajoč `inotify` deskriptor in en jedrski watch ID, imena dogodkov se razrešijo po surovih bajtih; `open_pidfd` in `reap_pidfd` čakajo na izhod podprocesa s `pidfd`, starejša jedra uporabijo `waitpid`.

## Vrzelna ograjenost

| Ime vrzele | Povezani vklop | Nove zmogljivosti |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Privzeta prazna vrzela | Ni | `LinuxSysError`, modul `topo` (topologija, pripetanje z jedrom, monotono uriranje) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls` | Ni | Prazna vrzela; `SOL_TLS`, `TCP_ULP`, konstante `TLS_*`, ključni zapisni strukturni tipi in `install_ktls_key` se vedno prevajajo na Linuxu |
| `proc` | Ni | `proc_spawn`, `proc_kill` |
| `shm` | Ni | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` in ponovno izvožen `POSIX_SUPPORTED` |
| `watch` | Ni | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Ne-Linux cilji prevajajo samo modul napak in `LinuxSysError`, preostali moduli so izključeni s `cfg`, crate se vseeno pravilno gradi, kar olajša rezno preverjanje celotnega dela.

## Razporeditev datotek

- `src/lib.rs`: organizacija modulov in vrzelna ograjenost.
- `src/error.rs`: `LinuxSysError` in pretvorba v `IoError`.
- `src/topo.rs`: afinitetna maska, analiza velikih in majhnih jedri ter NUMA prek sysfs, pripetanje z jedrom, `parse_cpu_list`, tekoči CPU, `LinuxTopo`, `LinuxClock` in `mono_now_ns`.
- `src/eventfd.rs`: ustvarjanje in praznjenje skupnega budilnega števca za oba Linux ozadja.
- `src/volume.rs`: detekcija blokovske geometrije zavoja in prepogibanja velikosti črk, skupno za množično raziskovanje imenikov in posnetek namestitev.
- `src/ktls.rs`: jedrski TLS konstante, ključni zapisni strukturni tipi, `probe_kernel_tls` in `install_ktls_key` (vedno prevaja na Linuxu, vrzela `ktls` ostane prazna za ohranitev ortogonalnosti grafa odvisnosti).
- `src/signal.rs`: `sigaction` obdelovalec, sloti za budilni deskriptor, procesni registrirnik in ročaji za signale (vrzela `signal`).
- `src/fs_bulk.rs`: množično raziskovanje z `getdents64` in kovarni podatki `statx` (vrzela `fs`).
- `src/proc.rs`: izpeljavanje z `fork`/`execve` brez tekmovanja, bel seznam deskriptorjev in oddaja signalov (vrzela `proc`).
- `src/shm.rs`: dodelitev, uvoz in mapiranje zapretega skupnega pomnilnika `memfd` (vrzela `shm`).
- `src/watch.rs`: spremljanje imenika z `inotify`, čakanje na izhod procesa s `pidfd` in maska za anketiranje surovih deskriptorjev (funkcionalnost `watch`); `drive_dir_watch`, `wait_proc_exit` in `wait_raw_fd` združujejo preostale razlike v čakalnih tokovih med obema Linux zaledjema.
- `src/mount.rs`: posnetek `/proc/self/mountinfo`, razvrščena diferenca in opazovanje namestitve (vrzela `watch`).

## Uporaba in vmesnik

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Vrne le logična jedra, ki jih dovoli jedrska afinitetna maska; omejitvi kontejnerskega cpuset in taskset delujejo naravno.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Pripete tekoči navoj in preveri s ponovnim prebiranjem.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotono uriranje v nanosekundah, izhodišče poljubno, primerljive le s branji iste ure.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologija in uriranje

`probe_cpu_li` vrne dovoljena logična jedra; `LinuxTopo` in `LinuxClock` ujemata `Topology` oziroma `Clock`. `pin_current` pripete navoj, `confine_current` omezi navoj na skupino jedri in ohrani fleksibilnost razporejanja, `pin_verify` preveri s ponovnim prebiranjem.

### Jedrski TLS

`TlsCryptoInfo` in oddajni/prejemni ključni zapisniki so postavljeni po `linux/tls.h`, `probe_kernel_tls` medpomni enkratno raziskavo, `install_ktls_key` namesti ključ na izteku.

### Opazovanje imenikov in procesov

`LinuxDirWatch::open` ustvari `inotify` opazovalca, `drain_event_li` razreši dogodke po surovih bajtih; `open_pidfd` in `reap_pidfd` čakajo na izhod podprocesa, starejša jedra uporabijo `waitpid`.

### Skupni pomnilnik

`shm_create` dodeli s `memfd_create` in zapre s `F_SEAL_SHRINK`, `shm_from_raw` pred prevzemom deskriptorja preveri veljavnost.
