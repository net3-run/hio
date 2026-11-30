# hio

Fațadă de runtime asincron pe-nucleu, per fir. Aplicația depinde exclusiv de acest crate; backend-ul de platformă este selectat static la compilare: pe Linux se folosește io_uring sau epoll, pe macOS kqueue, pe Windows IOCP, iar pe bare-metal inelul de completări furnizat de placă.

Straturile se activează la cerere: rețea (TCP/UDP/UDS), fișiere, DNS, TLS, client HTTP, semnale, timere, programare inter-nucleară și canale. Nu există furt global de lucrări, nici stări partajate inter-nucleare; fiecare nucleu își deține propriul driver, pool de bufferi și coadă de sarcini, colaborarea inter-nucleară fiind realizată exclusiv prin mesaje și treziri.

## Caracteristici principale

- O singură dependență: aplicația scrie doar `use hio::...`; backend-ul și pachetele de domeniu sunt asamblate static prin trăsături, iar alegerea platformei nu cade pe fiecare apel.
- Exclusivitate pe nucleu: un `Runtime` conduce un nucleu, sarcinile nu necesită `Send`; driverul, pool-ul de bufferi și cozile nu traversează firele.
- Aliasuri de platformă statice: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` sunt legate de sistemul țintă la compilare, iar codul de afaceri se monomorfizează în consecință.
- Profiluri hardware: `RuntimeBuilder` deduce adâncimea inelului, modul de așteptare și plafonul pool-ului blocant pe baza presetelor și detectării hardware; `Runtime::profile` raportează valorile efectiv în vigoare.
- Intrare bimod: `Runtime::block_on` conduce manual; `#[hio::main]` și `#[hio::test]` asamblează la compilare intrări monocore sau simetrice multicrore.
- Trăsături ortogonale: rețea, fișiere, DNS, TLS, HTTP, semnale, canale, grilă inter-nucleară – fiecare are propria poartă; straturile neactivate nu intră în graficul de dependențe.
- Fațadă bare-metal: sub `target_os = "none"` se compilează cu `#![no_std]` + `alloc`, se păstrează tipurile de domeniu, iar `Runtime` exclusiv pentru gazdă este eliminat.

## Utilizare și interfață

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Construiește un runtime monocore; bucla de evenimente este legată de firul curent.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Sarcinile nu necesită Send; pot captura stări single-thread precum Rc și RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Runtime monocore

`Runtime::new` construiește cu configurarea implicită; pentru a specifica backend-ul, profilul sau legarea de nucleu, folosiți `RuntimeBuilder`.

- `RuntimeBuilder::new`: implicit `Backend::Auto`, `ProfilePreset::Balanced`, fără legare de nucleu.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` și `Iocp`; dacă se specifică o buclă nesuportată de platforma curentă, `build` returnează `Unsupported`.
- `preset` / `profile`: alegeți un profil sau instalați direct un `HardwareProfile` dedus.
- `pin_cpu` / `pin_li` / `numa_local`: leagă un singur nucleu logic, un set de nuclee sau nodul NUMA din vecinătate.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: tick-ul roții de timp și geometria inelului.
- `build`: creează un `Runtime`; solicitările de polare sau înregistrare respinse de nucleu sunt degradate, iar `profile` le raportează fidel.

`Runtime` oferă:

- `block_on`: conduce un future pe firul curent; pe parcursul intrării se instalează contextul activ de driver.
- `spawn` / `spawn_in`: inseră sarcini `!Send` în grupul de programare al nucleului curent, returnând un `JoinHandle` așteptabil.
- `spawn_blocking`: încredințează închisorile blocante pool-ului de fire de lucru cu pornire în întârziere al nucleului curent.
- `set_group_share` / `group_share`: ajustează cota de echitate a grupului de programare.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: citește driverul, capacitățile, profilul și mânerele de trezire ale nucleului curent.
- `current_driver` / `try_current_driver`: recuperează driverul nucleului curent din interiorul runtime-ului.

### Multicrore și intrări prin macro

`run_each` construiește pentru fiecare nucleu un `Runtime` legat, rulează simetric aceeași închisoare și, în final, colectează rezultatele în ordinea nucleelor.

```rust
use hio_trait::Placement;

// Fiecare dintre cele 4 nuclee își returnează propriul indice.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` și `#[hio::test]` sunt reexportate de [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) sub trăsătura `macro`. Implicit `mode = "master"`; la `mode = "each"`, fiecare nucleu rulează propriu lui, iar valoarea returnată este cea a nucleului 0.

```rust
use std::io;

// Assemblează la compilare intrarea monocore.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Profiluri hardware

`ProfilePreset` cuprinde `Balanced`, `Latency`, `Throughput` și `LowMemory`. `Runtime::profile` returnează adâncimea inelului, `poll_mode`, `napi`, `page_byte` etc. efectiv acceptate de driver; solicitările respinse de nucleu apar ca valori de degradare, fără ca valorile cerute să fie prezentate ca adevărate.

### Reexportarea modulelor

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` și `hio::tty` expun tipurile crate-ului corespunzător conform trăsăturilor. `hio::time` oferă `sleep`, `timeout` și `interval`; `hio::topo` oferă detectarea topologiei, lista nucleelor disponibile și legarea de nucleu.

## Portare pe trăsături

| Trăsătură  | Activează și                    | Capacitate nouă                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| implicit   | `macro`                         | `Runtime`, aliasuri de platformă și intrări prin macro |
| `macro`    | niciuna                         | `#[hio::main]`, `#[hio::test]`                        |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | niciuna                         | primitive de sincronizare monocore din `hio::sync`    |
| `mesh`     | niciuna                         | programare inter-nucleară din `hio::mesh`             |
| `chan`     | `hio_chan/rt`                   | canale blocante și asincrone din `hio::chan`         |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | backend `net`                   | bază de socluri `hio::net`                            |
| `tcp`      | `net`                           | fluxuri TCP și ascultare din `hio::tcp`               |
| `udp`      | `net`                           | datagrame și trimitere/receprare în lot din `hio::udp` |
| `uds`      | `net`                           | socluri de domeniu Unix din `hio::uds`                |
| `dns`      | `net`, `udp`, `sync`            | resolver `hio::dns`                                   |
| `fs`       | backend `fs`                    | fișiere asincrone `hio::fs`                           |
| `tls`      | `hio_tls/ktls`                  | fluxuri TLS `hio::tls`                                |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | client HTTP `hio::req`                                |
| `req-json` | `req`                           | corpuri de cerere JSON                                |
| `signal`   | `hio_signal`                    | fluxuri de semnale `hio::signal`                      |
| `shm`      | `chan`                          | memorie partajată `hio::shm`                          |
| `watch`    | backend `watch`                 | supraveghere directoare și montări `hio::watch`       |
| `proc`     | backend `proc`                  | procese fiice `hio::proc`                             |
| `tty`      | backend `tty`                   | informații TTY `hio::tty`                             |
| `ext`      | extensii `fs`, `net`           | opțiuni extinse de fișiere și socluri                 |
| `pass`     | `uds`                           | transmitere de descriptori pe domeniu Unix            |
| `bare`     | `hio_bare`                      | backend bare-metal                                    |
| `full`     | toate                           | asamblare completă                                    |

`target_os = "none"` permite doar porțiunile `bare`, `net`, `fs` și `watch`: `Runtime` exclusiv pentru gazdă, `chan`, `dns`, `mesh`, `signal`, `tls` și `mock` sunt indisponibile pe bare-metal; activarea lor produce un diagnostic clar prin `compile_error!`.
