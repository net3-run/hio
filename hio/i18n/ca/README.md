# hio

Una façana de runtime asíncron d'un sol fil per nucli. L'aplicació només depèn d'aquest crate; el backend de plataforma es selecciona estàticament en temps de compilació: Linux amb io_uring o epoll, macOS amb kqueue, Windows amb IOCP, i el bare metal amb l'anell de completació proporcionat per la placa.

El nom del paquet i el de la biblioteca són tots dos `hio`. Els símbols de cablejat com ara els grups de planificació, les etiquetes dels tipus de canal i les conversions de kTLS estan marcats com a `#[doc(hidden)]`; els contractes de backend com `DriverCfg`, `PollMode` ara s'exposen mitjançant `hio::r#trait`, i la superfície pública és la que determinen els mòduls següents.

Cada cap s'activa sota demanda: xarxa (TCP/UDP/UDS), fitxers, DNS, TLS, client HTTP, senyals, temporitzadors, planificació entre nuclis i canals. No hi ha robatori de feina global ni estat compartit entre nuclis; cada nucli disposa del seu propi conductor, pool d'amortidors i cua de tasques, i la col·laboració entre nuclis es fa només per missatges i desperts.

## Característiques principals

- Dependència única: l'aplicació només escriu `use hio::...`; els backends i els paquets de domini s'assemblen estàticament mitjançant features, i la selecció de plataforma no recau en cada crida.
- Exclusivitat per nucli: un `Runtime` mana un nucli, les tasques no requereixen `Send`, i ni el conductor, ni el pool d'amortidors ni la cua travessen fils.
- Àlies de plataforma estàtics: `PlatPlatform`, `PlatDriver` i `PlatTopo` s'enllacen al sistema objectiu en temps de compilació, i el codi de negoci es monomorfitza a partir d'això; `PlatWake` és el handle de despertament retornat per `local_wake`.
- Perfils de maquinari: `RuntimeBuilder` dedueix la profunditat del bucle, el mode d'espera i el límit del pool de bloqueig a partir de predefinicions i detecció de maquinari; `Runtime::profile` informa dels valors efectivament en vigor.
- Entrada bimodal: `Runtime::block_on` per a conducció manual; `#[hio::main]` i `#[hio::test]` munta en temps de compilació una entrada d'un sol nucli o d'un multiprocessador simètric.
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
- `spawn` / `spawn_in`: encua una tasca `!Send` al grup de planificació d'aquest nucli i retorna un `JoinHandle` esperable; el grup de planificació i les peces d'ajust de quota es prenen de `hio::rt::tuning`.
- `spawn_blocking`: entrega el tancament de bloqueig al pool de fils de treball d'inici diferit d'aquest nucli.
- `set_group_share` / `group_share`: ajusta la quota justa del grup de planificació.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: llegeixen el conductor, les capacitats, el perfil i el manillar de despert d'aquest nucli.
- `current_driver` / `try_current_driver`: recupera el conductor del nucli actual dins de l'execució.

### Buffers fixos

`hio::fs` exposa les operacions de lectura i escriptura de buffers registrats que el backend ja implementa; el cridador no necessita nomenar els tipus `io_uring`:

- `fixed_buf`: indica si el controlador actual fixa buffers registrats; `epoll`, `kqueue` i IOCP retornen `false`, i el bare metal no ofereix aquest conjunt de façanes.
- `register_buf_li` / `unregister_buf_li`: registra una regió contigua de memòria com a buffer fix; durant el registre, aquesta memòria no es pot alliberar ni reassignar.

Després del registre, les operacions `read_at` / `write_at` normals passen automàticament a `READ_FIXED` / `WRITE_FIXED` quan el buffer sencer cau dins d'una ranura de registre; els buffers que queden fora continuen pel camí normal. Les transferències fixes encara porten la propietat del buffer; si es cancel·la el future, el controlador conserva el buffer fins que es completa, de manera que no cal cap interfície addicional de punters en brut. La causa habitual d'un registre fallit és el límit de locked-memory del nucli; en aquest cas `fixed_buf` continua sent `true`, i el cridador ha de decidir si continua registrant segons el valor de retorn de `register_buf_li`. `unregister_buf_li` és `unsafe`: cal esperar que totes les transferències fixes s'hagin completat abans de desregistrar.

### Multinucli i entrades de macros

`run_each` crea un `Runtime` acoblat per a cada nucli, executa simètricament el mateix tancament i finalment recull els resultats en ordre de nucli.

```rust
use hio_trait::Placement;

// 4 nuclis; cadascun retorna el seu propi índex.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` i `#[hio::test]` són reexportats per [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) sota la feature `macro`. Per defecte, `mode = "master"`; quan `mode = "each"`, cada nucli executa una còpia pròpia i es retorna el valor del nucli 0.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` i `hio::tty` exposen els tipus del crate corresponent segons el feature. `hio::rt` proporciona `Runtime`, `CoreCtx`, `run_each` i àlies estàtics de plataforma; el seu mòdul subordinat `tuning` exposa la configuració de grups de programació, preemptió i estat dels nuclis; `hio::r#trait` proporciona contractes de backend com `DriverCfg`, `PollMode` i `SetupTier`. `hio::time` proporciona `sleep`, `timeout` i `interval`; `hio::topo` proporciona detecció de topologia, llista de nuclis disponibles i fixació a nucli. `hio::tcp` a més proporciona `listen`, `listen_reused`, `connect` i `connect_host`; `hio::idle`, sota el feature `idle-poll`, proporciona `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` i `idle_set_on`; `hio::dns`, sota el feature `tcp`, reexporta `connect_happy` i `connect_happy_with`; `hio::tls` reexporta `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` i `ktls_compiled`.

## Control de portada de característiques

| Característica | Activació conjunta            | Capacitat afegida                                    |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Per defecte  | `macro`                         | `Runtime`, àlies de plataforma i entrades de macros  |
| `macro`    | cap                             | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | cap                             | `hio::sync` primitius de sincronització d'un nucli   |
| `mesh`     | cap                             | `hio::mesh` programació entre nuclis                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` canals bloquejants i asíncrons          |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | backend `net`                   | `hio::net` base de sockets                            |
| `tcp`      | `net`                           | `hio::tcp` fluxos i escolta TCP                      |
| `idle-poll`| `tcp`, `hio_idle`               | Escolta per lot de TCP en repòs d'alta densitat de `hio::idle` (zero sobrecàrrega al camí calent normal) |
| `udp`      | `net`                           | `hio::udp` datagrames i transferència en lot          |
| `uds`      | `net`                           | `hio::uds` sockets de domini Unix                     |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` analitzador                                |
| `fs`       | backend `fs`                   | `hio::fs` fitxers asíncrons                          |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | Flux TLS de `hio::tls`                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` client HTTP                                |
| `req-json`  | `req`                           | Cos de sol·licitud JSON                              |
| `signal`   | `hio_signal`, `signal` del backend     | Flux de senyals de `hio::signal`                                 |
| `shm`      | `chan`                          | `hio::shm` memòria compartida                         |
| `watch`    | backend `watch`                 | `hio::watch` observació de directoris i muntatges     |
| `proc`     | backend `proc`                  | `hio::proc` subprocessos                               |
| `tty`      | backend `tty`                   | `hio::tty` informació de terminal                      |
| `ext`       | Extensions de `fs`, `net`      | Opcions ampliades de fitxers i socats                |
| `pass`      | `uds`                           | Passada de descriptors per domini Unix               |
| `bare`     | `hio_bare`                      | backend bare-metal                                    |
| `full`      | Tot                             | Assemblatge complet                                  |

Amb `target_os = "none"` només es permeten les rebanades `bare`, `net`, `fs` i `watch`: el `Runtime` exclusiu de l'amfitrió, `chan`, `dns`, `mesh`, `signal`, `tls` i `mock` no estan disponibles en baremetal; si s'activen, es dona un diagnòstic clar mitjançant `compile_error!`.
