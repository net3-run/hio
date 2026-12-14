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

### Senyals i Ctrl+C

`hio::signal` exposa el flux de senyals, l'espera d'una sola vegada, la sobrecàrrega i el bloqueig de tancament, així com l'enllaç implícit de l'entrada de Ctrl+C del temps d'execució actual. `ShutdownFlag` registra Ctrl+C (`watch_ctrl_c_shutdown` també inclou `SIGTERM` d'Unix) en un bloqueig compartible entre nuclis; els bucles de fotogrames que no poden esperar només han de consultar `hit` entre cada fotograma.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Les crides fora del temps d'execució retornen un error; ja no es redueixen a false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Restaureu el terminal, imprimeu el resum i després sortiu.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: creen el bloqueig, el consulten, llegeixen el tipus de senyal i el configuren o el restableixen manualment.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: escolten respectivament Ctrl+C i els senyals de tancament en el temps d'execució actual, registren les entregues en el bloqueig existent i retornen un `SignalWatch` de backend; les crides fora del temps d'execució retornen un error.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: executen una vegada una funció de retornada en la primera entrega; la tasca continua pertanyent al temps d'execució actual.

Quan es descarta un `SignalWatch`, només es desvincula el manipulador; la tasca d'escolta continua viva amb el temps d'execució. Per cancel·lar-la, cal cridar el seu `abort`.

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

### Servidor HTTP

En activar la característica `srv`, `hio::srv` fixa `hio_srv` al controlador de la plataforma actual i proporciona `Server::bind` i `with_ctrl_c` que obtenen implícitament el temps d'execució actual:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // L'adreça d'escolta s'enllaça al nucli del temps d'execució, i el bloqueig de Ctrl+C s'instal·la alhora.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: s'enllacen al nucli del temps d'execució actual, a un nucli de xarxa explícit o a un sòcol ja escoltat.
- `with_ctrl_c`: instal·la una supervisió de Ctrl+C / `SIGTERM` que `serve` només activa una vegada; equival a passar `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: recuperen un `hio_srv::Server` amb els paràmetres del controlador explícits.
- `with_tls` i `serve_h3` són introduïts respectivament per les característiques `srv-tls` i `srv-h3`.

### Perfils de maquinari

`ProfilePreset` ofereix `Balanced`, `Latency`, `Throughput` i `LowMemory`. `Runtime::profile` retorna la profunditat del bucle que el conductor ha acceptat realment, `poll_mode`, `napi`, `page_byte`, etc.; les sol·licituds rebutjades pel nucli apareixen com a valors de retrocés, mai no s'escriu el valor sol·licitat com a fet.

### Reexportació de mòduls

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` i `hio::tty` exposen els tipus del crate corresponent segons la característica. `hio::rt` proporciona `Runtime`, `CoreCtx`, `run_each` i àlies estàtics de plataforma (incloent-hi `PlatWake`); el seu submòdul `tuning` exposa grups de planificació, preempció i ajustos de l'estat del nucli. `hio::r#trait` proporciona contractes de backend com ara `DriverCfg`, `PollMode` i `SetupTier`. `hio::time` proporciona `sleep`, `timeout`, `interval`, `TimerSlot` i lectura del rellotge de paret. `hio::slab` afegeix reexportacions de llistes enllaçades intrusives, `WakerSlot`, `WeakHookList` i cues diferides. `hio::buf` afegeix reexportacions de `ManagedBuf` i primitives de còpia amb pools. `hio::sync` inclou el canal de difusió `watch`. `hio::topo` proporciona detecció de topologia, llista de nuclis disponibles i vinculació a nuclis. `hio::tcp` també proporciona `listen`, `listen_reused`, `connect` i `connect_host`. `hio::idle`, amb la característica `idle`, proporciona `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` i `idle_set_on`. `hio::dns`, amb la característica `tcp`, reexporta `connect_happy` i `connect_happy_with`. `hio::tls` reexporta `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` i `ktls_compiled`. `hio::cert`, amb la característica `cert`, agrupa i reexporta `hio_cert` i `hio_cert_trait`. `hio::signal` també proporciona `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` i `watch_ctrl_c*`. Els accedors del context del fil i els ganchos posteriors al despertar s'obtenen uniformament des de l'arrel del crate: `current_driver`, `current_net_core`, `current_resolver` (i les seves formes `try_`) i `register_wake_hook` / `unregister_wake_hook`.

## Control de portada de característiques

| Característica | Activació conjunta            | Capacitat afegida                                    |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Per defecte       | `macro`, `epoll`, `uring`       | `Runtime`, alias de plataforma, entrades de macro i bucle d'esdeveniments per defecte            |
| `macro`    | cap                             | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | cap                             | `hio::sync` primitius de sincronització d'un nucli   |
| `mesh`     | cap                             | `hio::mesh` programació entre nuclis                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` canals bloquejants i asíncrons          |
| `net`      | backend `net`                   | `hio::net` base de sockets                            |
| `tcp`      | `net`                           | `hio::tcp` fluxos i escolta TCP                      |
| `idle`    | `tcp`, `hio_tcp/idle`           | Escolta massiva d'TCP inactius d'alta densitat de `hio::idle` (sense càrrega addicional en el recorregut normal) |
| `udp`      | `net`                           | `hio::udp` datagrames i transferència en lot          |
| `uds`      | `net`                           | `hio::uds` sockets de domini Unix                     |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` analitzador                                |
| `fs`       | backend `fs`                   | `hio::fs` fitxers asíncrons                          |
| `tls`      | `hio_tls`, `hio_req?/tls`       | Fluxos TLS en espai d'usuari de `hio::tls`                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Contracte de memòria cau i càrrega dinàmica de certificats per a un sol nucli de `hio::cert`               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Descàrrega opcional de TLS al nucli després del protocol de mà (handshake)                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` client HTTP                                |
| `req-json`  | `req`                           | Cos de sol·licitud JSON                              |
| `srv`      | `hio_srv`, `tcp`, `signal` | Servidor HTTP de `hio::srv`                              |
| `srv-mw`   | `srv`                          | Middleware HTTP genèric de `hio::srv`                          |
| `srv-tls`  | `srv`、`tls`                   | Intercanvi TLS del servidor                          |
| `srv-h2`   | `srv`                           | Servidor HTTP/2                                      |
| `srv-h3`   | `srv-tls`、`udp`                | Servidor HTTP/3                                      |
| `srv-cert` | `srv-tls`, `cert`              | Servidor TLS que resol dinàmicament certificats segons el SNI                      |
| `signal`   | `hio_signal`, `signal` del backend     | Flux de senyals de `hio::signal`                                 |
| `shm`      | `hio_queue`                     | Memòria compartida `hio::shm`                        |
| `watch`    | backend `watch`                 | `hio::watch` observació de directoris i muntatges     |
| `proc`     | backend `proc`                  | `hio::proc` subprocessos                               |
| `tty`      | backend `tty`                   | `hio::tty` informació de terminal                      |
| `ext`      | `hio_fs`                       | Funcions auxiliars d'extensió del sistema de fitxers `hio_fs::ext` |
| `bare`     | `hio_bare`                      | backend bare-metal                                    |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Inclou `srv-h2`/`srv-h3`/`srv-cert`, però no inclou `mock` ni `bare` |

En `target_os = "none"` es poden compilar els segments `bare`, `net`, `fs`, `watch`, `proc`, `tty` i `shm`; el `Runtime` exclusiu de l'host, així com `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` i altres elements de la capa de l'host, no estan disponibles, i un cop activats no es poden compilar (`unresolved import` o absència de `std`).
