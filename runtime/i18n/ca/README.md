# hio

Facilitat d'execució asíncrona per nucli de fil. L'aplicació només depèn d'aquest únic crate; el backend de plataforma s'escull estàticament en temps de compilació: Linux amb io_uring o epoll, macOS amb kqueue, Windows amb IOCP i baremetal amb el bucle de complecions que proveeix la placa.

Cada cap s'activa sota demanda: xarxa (TCP/UDP/UDS), fitxers, DNS, TLS, client HTTP, senyals, temporitzadors, planificació entre nuclis i canals. No hi ha robatori de feina global ni estat compartit entre nuclis; cada nucli disposa del seu propi conductor, pool d'amortidors i cua de tasques, i la col·laboració entre nuclis es fa només per missatges i desperts.

## Característiques principals

- Dependència única: l'aplicació només escriu `use hio::...`; el backend i els paquets de domini s'assemblen estàticament per característiques, i la selecció de plataforma no recau en cada cridada.
- Exclusivitat per nucli: un `Runtime` mana un nucli, les tasques no requereixen `Send`, i ni el conductor, ni el pool d'amortidors ni la cua travessen fils.
- Àlies de plataforma estàtics: `PlatPlatform`, `PlatDriver`, `PlatTopo` i `PlatWake` s'acoblen al sistema objectiu en temps de compilació; el codi de negoci se monomorfitza en conseqüència.
- Perfils de maquinari: `RuntimeBuilder` dedueix la profunditat del bucle, el mode d'espera i el límit del pool de bloqueig a partir de predefinicions i detecció de maquinari; `Runtime::profile` informa dels valors efectivament en vigor.
- Doble mode d'entrada: `Runtime::block_on` per conduir a mà; `#[hio::main]` i `#[hio::test]` assemblen en temps de compilació una entrada mononucli o simètric multinucli.
- Característiques ortogonals: xarxa, fitxers, DNS, TLS, HTTP, senyals, canals i malla entre nuclis tenen control de portada individual; els caps no activats no entren al gràfic de dependències.
- Facilitat baremetal: amb `target_os = "none"` es compila amb `#![no_std]` + `alloc`, es mantenen els tipus de domini i s'elimina el `Runtime` exclusiu de l'amfitrió.

## Ús i interfície

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Construeix un temps d'execució mononucli; el bucle d'esdeveniments s'acobla al fil actual.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Les tasques no necessiten Send; poden capturar estat unifil com Rc i RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Temps d'execució mononucli

`Runtime::new` construeix amb la configuració per defecte; per especificar backend, perfil o acoblament de nucli, utilitzeu `RuntimeBuilder`.

- `RuntimeBuilder::new`: per defecte, `Backend::Auto` i `ProfilePreset::Balanced`, sense acoblament de nucli.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` i `Iocp`; si es especifica un bucle no suportat per la plataforma actual, `build` retorna `Unsupported`.
- `preset` / `profile`: trieu un perfil o instal·leu directament un `HardwareProfile` deduït.
- `pin_cpu` / `pin_li` / `numa_local`: acobleu a un nucli lògic, a un grup de nuclis o al node NUMA proper.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: pas de la roda de temps i geometria del bucle.
- `build`: crea el `Runtime`; si el nucli rebutja una enquesta o un registre, s'aplica un retrocés i `profile` n'informa fidelment.

El `Runtime` ofereix:

- `block_on`: condueix un future al fil actual; durant l'entrada s'instal·la el context de conductor actiu.
- `spawn` / `spawn_in`: classifica tasques `!Send` al grup de planificació d'aquest nucli i retorna un `JoinHandle` esperable.
- `spawn_blocking`: entrega el tancament de bloqueig al pool de fils de treball d'inici diferit d'aquest nucli.
- `set_group_share` / `group_share`: ajusta la quota justa del grup de planificació.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: llegeixen el conductor, les capacitats, el perfil i el manillar de despert d'aquest nucli.
- `current_driver` / `try_current_driver`: recupera el conductor del nucli actual dins de l'execució.

### Multinucli i entrades de macros

`run_each` crea un `Runtime` acoblat per a cada nucli, executa simètricament el mateix tancament i finalment recull els resultats en ordre de nucli.

```rust
use hio_trait::Placement;

// 4 nuclis; cadascun retorna el seu propi índex.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` i `#[hio::test]` es reexporten per [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) sota la característica `macro`. Per defecte, `mode = "master"`; amb `mode = "each"` cada nucli executa una còpia pròpia i es retorna el valor del nucli 0.

```rust
use std::io;

// Assemblatge en temps de compilació d'una entrada mononucli.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Perfils de maquinari

`ProfilePreset` ofereix `Balanced`, `Latency`, `Throughput` i `LowMemory`. `Runtime::profile` retorna la profunditat del bucle que el conductor ha acceptat realment, `poll_mode`, `napi`, `page_byte`, etc.; les sol·licituds rebutjades pel nucli apareixen com a valors de retrocés, mai no s'escriu el valor sol·licitat com a fet.

### Reexportació de mòduls

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` i `hio::tty` exposen, segons la característica, els tipus del crate corresponent. `hio::time` ofereix `sleep`, `timeout` i `interval`; `hio::topo` ofereix detecció de topologia, llista de nuclis disponibles i acoblament de nucli.

## Control de portada de característiques

| Característica | Activació conjunta            | Capacitat afegida                                    |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Per defecte  | `macro`                         | `Runtime`, àlies de plataforma i entrades de macros  |
| `macro`     | Cap                             | `#[hio::main]`, `#[hio::test]`                       |
| `mock`      | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`      | Cap                             | Primordis de sincronització mononucli de `hio::sync` |
| `mesh`      | Cap                             | Planificació entre nuclis de `hio::mesh`             |
| `chan`      | `hio_chan/rt`                   | Canals de bloqueig i asíncrons de `hio::chan`       |
| `bytes`     | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`       | Backend `net`                   | Base de socats de `hio::net`                         |
| `tcp`       | `net`                           | Flux TCP i escolta de `hio::tcp`                     |
| `udp`       | `net`                           | Datagrames i enviament/recepció per lots de `hio::udp` |
| `uds`       | `net`                           | Socats de domini Unix de `hio::uds`                  |
| `dns`       | `net`, `udp`, `sync`           | Analitzador de `hio::dns`                            |
| `fs`        | Backend `fs`                    | Fitxers asíncrons de `hio::fs`                       |
| `tls`       | `hio_tls/ktls`                  | Flux TLS de `hio::tls`                               |
| `req`       | `tcp`, `dns`, `tls`, `fs`      | Client HTTP de `hio::req`                            |
| `req-json`  | `req`                           | Cos de sol·licitud JSON                              |
| `signal`    | `hio_signal`                    | Flux de senyals de `hio::signal`                     |
| `shm`       | `chan`                          | Memòria compartida de `hio::shm`                     |
| `watch`     | Backend `watch`                 | Escolta de directoris i muntatges de `hio::watch`    |
| `proc`      | Backend `proc`                  | Subprocs de `hio::proc`                              |
| `tty`       | Backend `tty`                   | Informació de terminal de `hio::tty`                 |
| `ext`       | Extensions de `fs`, `net`      | Opcions ampliades de fitxers i socats                |
| `pass`      | `uds`                           | Passada de descriptors per domini Unix               |
| `bare`      | `hio_bare`                      | Backend baremetal                                    |
| `full`      | Tot                             | Assemblatge complet                                  |

Amb `target_os = "none"` només es permeten les rebanades `bare`, `net`, `fs` i `watch`: el `Runtime` exclusiu de l'amfitrió, `chan`, `dns`, `mesh`, `signal`, `tls` i `mock` no estan disponibles en baremetal; si s'activen, es dona un diagnòstic clar mitjançant `compile_error!`.
