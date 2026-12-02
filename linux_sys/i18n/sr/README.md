# hio_linux_sys

Temelj Linux-specifičnih sistemskih primitiva hio runtime-a, zajednički korišćen od `io_uring` completion-tipa i `epoll` readiness-tipa backend-a: otkrivanje topologije, monotonin sat, kernel TLS, batch skeniranje direktorijuma, izvođenje procesa, anonimna deljena memorija, signalni mehanizam, kao i praćenje datoteka i procesa preko `inotify` i `pidfd`.

Dva Linux backend-a imaju različite mehanizme završavanja, ali podnožni sistemski pozivi su gotovo identični. Ovi primitivi su centralizovani na jednom mestu, a backend-i zadržavaju samo event loop i vezivanje ugovora; kernel razlike se izražavaju kroz `cfg` i feature gate-ove.

## Osnovne osobine

- Topologija se jednom pročita: `probe_cpu_li` čita samo afinitet maske i sysfs atribute koje je prijavilo jedro; cpuset kontejnera i `taskset` ograničenja prirodnim putem važe; veliki i mali jezgri, NUMA čvorovi i SMT istog jezgra se analiziraju zajedno, `LinuxTopo` i `LinuxClock` direktno implementiraju `Topology` i `Clock`.
- Povezivanje jezgri i sat odvojeni su: `pin_current` postavlja afinitet maske i memoriju politiku, `confine_current` ograničava thread na skup CPU-a i zadržava raspoređivačku fleksibilnost, `pin_verify` proverava da li je trenutni thread vezan samo za ciljno CPU, `mono_now_ns` čita `CLOCK_MONOTONIC` nanosekunde.
- Kernel TLS se direktno mapira na kernel ABI: `TlsCryptoInfo` i tri struktura za zapise ključeva složene su bajt-po-bajt po `linux/tls.h`, dimenzija, poravnanje i ofset se proveravaju kompajler-time assertima; ključni bajtovi se poništavaju volatile pisanjem prilikom uništavanja. `probe_kernel_tls` kešira jedan otkriveni rezultat u procesu; nakon uspešnog instaliranja ključeva se pokušava uključiti `TLS_TX_ZEROCOPY_RO` (5.19+) i `TLS_RX_EXPECT_NO_PAD` (6.0+), odbijanje starijih jedara ne utiče na instalaciju.
- Procesni signalni mehanizam: `sigaction` handler samo inkrementeše bezblovni generacijski brojač i piše u registrovani buđenje deskriptor; `LinuxSignalState` po generaciji latching-uje isporuku u bitove na čekanju, `0 -> 1` instaliranje i `1 -> 0` vraćanje dele isti procesni tretman.
- Skeniranje direktorijuma u jednom prolazu: `read_dir_bulk` u petlji `getdents64` na jednom deskriptoru direktorijuma, svaka stavka se dopunjuje metapodacima preko `statx` na istom deskriptoru, starija jedra koriste `fstatat`; `volume_info` određuje prostor i mala/velika slova kroz `statfs` i `FS_IOC_GETFLAGS`.
- Bez-race izvođenje procesa: pretraga putanje, spajanje okruženja, kodiranje argumenata, validacija nasleđenih deskriptora i spajanje standardnih tokova završeno pre `fork`; podproces ide samo asinhrono signalno sigurnim sistemskim pozivima, neuspeh `execve`-a se vraća kroz close-on-exec grešku cev i podproces se reciklira.
- Zapečaćena anonimna deljena memorija: `shm_create` koristi `memfd_create` za alokaciju i zapečaćuje sa `F_SEAL_SHRINK`, izbegavši imenske konflikte na `/dev/shm` i reziduale nakon kršenja; `shm_from_raw` proverava validnost deskriptora pre preuzimanja vlasništva.
- Praćenje jednim deskriptorom: `LinuxDirWatch` drži samo jedan neblokiran `inotify` deskriptor i jedan kernel watch identifikator, nazivi događaja se parsiraju po sirovim bajtovima; `open_pidfd` i `reap_pidfd` čekaju završetak podprosesa preko `pidfd`, starija jedra koriste `waitpid`.

## Feature gate-ovi

| Ime feature-a    | Povezano uključuje         | Dodate mogućnosti                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Prazan default feature | Nema              | `LinuxSysError`, `topo` modul (topologija, povezivanje jezgri, monotonin sat)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Nema               | Prazan feature; `SOL_TLS`, `TCP_ULP`, `TLS_*` konstante, struktura zapisa ključeva i `install_ktls_key` se uvek kompajliraju na Linux-u |
| `proc`    | Nema               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Nema               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` i re-eksponovani `POSIX_SUPPORTED`                                |
| `watch`   | Nema               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Ne-Linux ciljevi kompajliraju samo modul za greške i `LinuxSysError`, ostali moduli su isključeni preko `cfg`, crate se i dalje normalno gradi, što olakšava slicing provere preko celog radnog prostora.

## Raspored datoteka

- `src/lib.rs`: organizacija modula i feature gate-ovi.
- `src/error.rs`: `LinuxSysError` i konverzija u `IoError`.
- `src/topo.rs`: afinitet maske, sysfs analiza velikih/malih jezgri i NUMA, povezivanje jezgri, `parse_cpu_list`, trenutno CPU, `LinuxTopo`, `LinuxClock` i `mono_now_ns`.
- `src/eventfd.rs`: kreiranje i pražnjenje buđenja brojača zajedničkog za dva Linux backend-a.
- `src/volume.rs`: volumen blok geometrija i detekcija malih/velikih slova, zajednički za batch skeniranje direktorijuma i snapshot montiranih sistema.
- `src/ktls.rs`: kernel TLS konstante, struktura zapisa ključeva, `probe_kernel_tls` i `install_ktls_key` (uvek se kompajliraju na Linux-u, `ktls` feature ostaje prazan da bi se održala pravougaonost dependencijskog grafa).
- `src/signal.rs`: `sigaction` handler, slot za buđenje deskriptora, procesni registar i signalni handle (`signal` feature).
- `src/fs_bulk.rs`: `getdents64` batch skeniranje i `statx` metapodaci (`fs` feature).
- `src/proc.rs`: bez-race `fork`/`execve` izvođenje, beleza lista deskriptora i signalna isporuka (`proc` feature).
- `src/shm.rs`: `memfd` zapečaćena deljena memorija – alokacija, import i mapiranje (`shm` feature).
- `src/watch.rs`: `inotify` надгледање директоријума, `pidfd` чекање на излазак процеса и маска анкетирања сирових дескриптора (`watch` карактеристика); `drive_dir_watch`, `wait_proc_exit` и `wait_raw_fd` обједињују преостале разлике у токовима чекања између два Linux бекенда.
- `src/mount.rs`: `/proc/self/mountinfo` snapshot, sortiranje diff-a i praćenje montaži (`watch` feature).

## Korišćenje i interfejs

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Vraća samo logičke jezgre koje dozvoljava kernel afinitet maska; cpuset kontejnera i taskset prirodno važe.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Vezuje trenutni thread i čita nazad za proveru.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotonin nanosekundni sat, polazna tačka proizvoljna, poredi se samo sa čitanjima istog sata.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologija i sat

`probe_cpu_li` vraća dozvoljene logičke jezgre; `LinuxTopo` i `LinuxClock` implementiraju `Topology` i `Clock` odvojeno. `pin_current` vezuje thread, `confine_current` ograničava thread na skup jezgri i zadržava raspoređivačku fleksibilnost, `pin_verify` čita nazad za proveru.

### Kernel TLS

`TlsCryptoInfo` i ključevi slanja/primanja zapisa složeni su po `linux/tls.h` rasporedu, `probe_kernel_tls` kešira jedan otkriveni rezultat, `install_ktls_key` instalira ključ na socket-u.

### Praćenje direktorijuma i procesa

`LinuxDirWatch::open` kreira `inotify` praćenje, `drain_event_li` parsira događaje po sirovim bajtovima; `open_pidfd` i `reap_pidfd` čekaju završetak podprosesa, starija jedra koriste `waitpid`.

### Deljena memorija

`shm_create` koristi `memfd_create` za alokaciju i zapečaćuje sa `F_SEAL_SHRINK`, `shm_from_raw` proverava validnost deskriptora pre preuzimanja.
