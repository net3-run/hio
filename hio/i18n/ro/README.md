# hio

Fațadă de runtime asincron cu un singur fir de execuție per nucleu. Aplicația depinde doar de acest crate, iar backendul de platformă este ales static la compilare: Linux folosește io_uring sau epoll, macOS folosește kqueue, Windows folosește IOCP, iar bare-metal folosește inelul de completare furnizat de placă.

Numele pachetului și numele bibliotecii sunt ambele `hio`. Simbolurile de legătură, cum ar fi grupurile de schedulare, etichetele tipurilor de canal și conversia kTLS, sunt marcate ca `#[doc(hidden)]`; contractele de backend precum `DriverCfg` și `PollMode` sunt expuse acum prin `hio::r#trait`, iar suprafața publică este cea a modulelor de mai jos.

Straturile se activează la cerere: rețea (TCP/UDP/UDS), fișiere, DNS, TLS, client HTTP, semnale, timere, programare inter-nucleară și canale. Nu există furt global de lucrări, nici stări partajate inter-nucleare; fiecare nucleu își deține propriul driver, pool de bufferi și coadă de sarcini, colaborarea inter-nucleară fiind realizată exclusiv prin mesaje și treziri.

## Caracteristici principale

- Dependență unică: aplicația scrie doar `use hio::...`; pachetele de back-end și de domeniu sunt asamblate static prin features, iar selecția platformei nu se reduce la fiecare apel.
- Exclusivitate pe nucleu: un `Runtime` conduce un nucleu, sarcinile nu necesită `Send`; driverul, pool-ul de bufferi și cozile nu traversează firele.
- Aliasuri statice de platformă: `PlatPlatform`, `PlatDriver` și `PlatTopo` sunt legate de sistemul țintă la momentul compilării, iar codul aplicației se monomorfizează pe baza lor; `PlatWake` este handle-ul de trezire returnat de `local_wake`.
- Profiluri hardware: `RuntimeBuilder` deduce adâncimea inelului, modul de așteptare și plafonul pool-ului blocant pe baza presetelor și detectării hardware; `Runtime::profile` raportează valorile efectiv în vigoare.
- Intrare bimodală: `Runtime::block_on` este condus manual, iar `#[hio::main]` și `#[hio::test]` asamblează la compilare intrări pentru un nucleu sau pentru multi-nucler simetric.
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
- `spawn` / `spawn_in`: programează sarcini `!Send` în grupul de schedulare al nucleului local și returnează un `JoinHandle` care poate fi așteptat; elementele de reglare a grupurilor de schedulare și a cotelor se iau din `hio::rt::tuning`.
- `spawn_blocking`: încredințează închisorile blocante pool-ului de fire de lucru cu pornire în întârziere al nucleului curent.
- `set_group_share` / `group_share`: ajustează cota de echitate a grupului de programare.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: citește driverul, capacitățile, profilul și mânerele de trezire ale nucleului curent.
- `current_driver` / `try_current_driver`: recuperează driverul nucleului curent din interiorul runtime-ului.

### Buffere fixe

`hio::fs` expune citirea și scrierea pe buffere înregistrate deja implementate de backend, iar apelantul nu trebuie să numească tipuri `io_uring`:

- `fixed_buf`: dacă driverul curent folosește buffere înregistrate fixe; `epoll`, `kqueue` și IOCP returnează `false`, iar bare-metal nu oferă această suită de fațade.
- `register_buf_li` / `unregister_buf_li`: înregistrează o zonă contiguă de memorie ca buffer fix; în timpul înregistrării, această zonă de memorie nu trebuie eliberată sau realocată.

După înregistrare, `read_at` / `write_at` obișnuite vor folosi automat `READ_FIXED` / `WRITE_FIXED` atunci când bufferul se află în întregime într-un slot de înregistrare, iar bufferele aflate în afara acestuia continuă pe calea obișnuită. Transferurile fixe păstrează în continuare proprietatea asupra bufferului; dacă future-ul este anulat, driverul păstrează bufferul până la finalizare, așa că nu este nevoie de o interfață suplimentară cu pointeri bruți. O cauză comună a eșecului înregistrării este limita de locked-memory a kernelului; în acest caz `fixed_buf` rămâne `true`, iar apelantul ar trebui să decidă dacă mai continuă înregistrarea pe baza valorii returnate de `register_buf_li`. `unregister_buf_li` este `unsafe`: trebuie să se aștepte finalizarea tuturor transferurilor fixe înainte de dezînregistrare.

### Multicrore și intrări prin macro

`run_each` construiește pentru fiecare nucleu un `Runtime` legat, rulează simetric aceeași închisoare și, în final, colectează rezultatele în ordinea nucleelor.

```rust
use hio_trait::Placement;

// Fiecare dintre cele 4 nuclee își returnează propriul indice.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` și `#[hio::test]` sunt reexportate de [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) sub feature-ul `macro`. Implicit, `mode = "master"`; la `mode = "each"`, fiecare nucleu rulează o copie, iar se returnează valoarea nucleului 0.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` și `hio::tty` expun tipurile din cratele corespunzătoare în funcție de feature. `hio::rt` furnizează `Runtime`, `CoreCtx`, `run_each` și aliasuri de platformă statice; submodulul `tuning` expune ajustarea grupurilor de planificare, preemției și stării nucleelor; `hio::r#trait` furnizează contracte de backend precum `DriverCfg`, `PollMode` și `SetupTier`. `hio::time` furnizează `sleep`, `timeout` și `interval`; `hio::topo` furnizează detectarea topologiei, lista de nuclee disponibile și fixarea pe nucleu. `hio::tcp` furnizează, de asemenea, `listen`, `listen_reused`, `connect` și `connect_host`; `hio::idle` expune, sub feature-ul `idle-poll`, `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` și `idle_set_on`; `hio::dns` reexportează, sub feature-ul `tcp`, `connect_happy` și `connect_happy_with`; `hio::tls` reexportează `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` și `ktls_compiled`.

## Portare pe trăsături

| Trăsătură  | Activează și                    | Capacitate nouă                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| implicit   | `macro`                         | `Runtime`, aliasuri de platformă și intrări prin macro |
| `macro`    | Niciuna                         | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Niciuna                         | primitive de sincronizare pe un singur nucleu în `hio::sync` |
| `mesh`     | Niciuna                         | programare între nuclee în `hio::mesh`               |
| `chan`     | `hio_chan/rt`                   | canale blocante și asincrone în `hio::chan`          |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | back-end `net`                 | bază de socket în `hio::net`                         |
| `tcp`      | `net`                           | fluxuri TCP și ascultare în `hio::tcp`               |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` — ascultare batch de conexiuni TCP idle cu densitate mare (zero overhead pe calea fierbinte normală) |
| `udp`      | `net`                           | datagrame și trimitere/primire în lot în `hio::udp`  |
| `uds`      | `net`                           | socket-uri de domeniu Unix în `hio::uds`             |
| `dns`      | `net`, `udp`, `sync`           | resolver în `hio::dns`                               |
| `fs`       | back-end `fs`                  | fișiere asincrone în `hio::fs`                       |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | flux TLS `hio::tls`                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`     | client HTTP în `hio::req`                            |
| `req-json` | `req`                           | corpuri de cerere JSON                                |
| `signal`   | `hio_signal`, backend `signal`     | flux de semnale `hio::signal`                                 |
| `shm`      | `chan`                         | memorie partajată în `hio::shm`                      |
| `watch`    | back-end `watch`              | supraveghere de directoare și puncte de montare în `hio::watch` |
| `proc`     | back-end `proc`               | procese fiice în `hio::proc`                         |
| `tty`      | back-end `tty`                | informații despre terminal în `hio::tty`             |
| `ext`      | extensii `fs`, `net`           | opțiuni extinse de fișiere și socluri                 |
| `pass`     | `uds`                           | transmitere de descriptori pe domeniu Unix            |
| `bare`     | `hio_bare`                     | back-end bare-metal                                  |
| `full`     | toate                           | asamblare completă                                    |

`target_os = "none"` permite doar porțiunile `bare`, `net`, `fs` și `watch`: `Runtime` exclusiv pentru gazdă, `chan`, `dns`, `mesh`, `signal`, `tls` și `mock` sunt indisponibile pe bare-metal; activarea lor produce un diagnostic clar prin `compile_error!`.
