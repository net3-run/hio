# hio

Per-magos, egyszálas aszinkron runtime-facade. Az alkalmazás kizárólag erre az egy crate-re támaszkodik; a platform-háttér fordítási időben statikusan választódik ki: Linux esetén io_uring vagy epoll, macOS esetén kqueue, Windows esetén IOCP, bare-metal esetén pedig a kártya által biztosított completion ring.

A csomag és a könyvtár neve egyaránt `hio`. A scheduler group, a channel kind label, a kTLS conversion és más wiring szimbólumok `#[doc(hidden)]` jelölést kapnak; a `DriverCfg`, `PollMode` és hasonló backend szerződések mostantól a `hio::r#trait` révén kerülnek exportálásra, a nyilvános felületet az alábbi modulok határozzák meg.

A rétegek igény szerint aktiválhatók: hálózat (TCP/UDP/UDS), fájl, DNS, TLS, HTTP-kliens, jelzések, időzítők, magok közti ütemezés és csatornák. Nincs globális munkalopás, nincs magok közti megosztott állapot; minden mag saját meghajtót, puffertárcsát és feladat-sorokat birtokol, a magok közti kommunikáció csak üzenetekkel és ébresztésekkel történik.

## Főbb jellemzők

- Egyetlen függőség: az alkalmazás csak `use hio::...`-t ír, a backendek és a tartomanyi csomagok a feature-eken keresztül statikusan összeszerelődnek, a platformválasztás nem történik meg minden egyes híváskor.
- Magonkénti kizárólag: egy `Runtime` egy magot hajt, a feladatok nem igényelnek `Send`-et, a meghajtó, a puffertárcsa és a sorok nem lépnek át szálhatárokon.
- Statikus platform aliasok: a `PlatPlatform`, `PlatDriver` és `PlatTopo` fordítási időben a célrendszerhez vannak kötve, az üzleti kód ennek megfelelően monomorfizálódik; a `PlatWake` a `local_wake` által visszaadott ébresztési handle.
- Hardverprofil: a `RuntimeBuilder` előre definiált elrekeszek és hardverdetektálás alapján levezti a gyűrűmélységet, a várakozási módot és a blokkoló-pool felső korlátját; a `Runtime::profile` az élesben hatályos értékeket jelenti.
- Kétmódusú belépési pont: `Runtime::block_on` manuális meghajtású, `#[hio::main]` és `#[hio::test]` fordítási időben összeszereli az egymagos vagy szimmetrikus többmagos belépési pontot.
- Ortogonális feature-ok: hálózat, fájl, DNS, TLS, HTTP, jelzések, csatornák, magok közti háló mindegyik saját feature-kappal rendelkezik; a nem aktivált rétegek nem jelennek meg a függőséggráfban.
- Bare-metal burkolat: `target_os = "none"` esetén `#![no_std]` + `alloc` fordítással, a tartomány-típusok megőrzése, a gazda-specifikus `Runtime` eltávolítása.

## Használat és interfész

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Egyetlen magos futtatóközeg létrehozása, az eseménykörforgás a jelenlegi szálhoz kötve.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // A feladatok nem igényelnek Send-et; single-threaded állapotokat, pl. Rc-t és RefCell-t is foghatnak.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Egymagos futtatóközeg

`Runtime::new` alapértelmezett beállításokkal hozza létre; ha a meghajtót, a profilt vagy a magkötést kell megadni, `RuntimeBuilder` használata szükséges.

- `RuntimeBuilder::new`: alapértelmezetten `Backend::Auto`, `ProfilePreset::Balanced`, nincs magkötés.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` és `Iocp`; ha olyan gyűrűt adunk meg, amelyet az aktuális platform nem támogat, a `build` `Unsupported`-ot ad vissza.
- `preset` / `profile`: profilszint választása, vagy közvetlenül egy levezetett `HardwareProfile` telepítése.
- `pin_cpu` / `pin_li` / `numa_local`: egyetlen logikai maghoz, egy magcsoporthoz vagy a legközelebbi NUMA-csomphoz kötve.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: időkerék-beosztás és gyűrű-geometria.
- `build`: `Runtime` létrehozása; a mag által elutasított lekérdezések vagy regisztrációk visszaállítási értékre mennek, és a `profile` azt hitelesen jelenti.

A `Runtime` a következőket biztosítja:

- `block_on`: egy future-t hajt a jelenlegi szálon; a belépés során aktív meghajtói kontextust állít be.
- `spawn` / `spawn_in`: a `!Send` taskokat az adott maghoz tartozó scheduler groupba sorolja, és egy awaitelhető `JoinHandle`-t ad vissza; a scheduler group és a share tuning elemek a `hio::rt::tuning`-ból érhetők el.
- `spawn_blocking`: a blokkoló bezárófüggvényt a jelenlegi mag késleltetett indítási munkaszál-pooljához adja.
- `set_group_share` / `group_share`: az ütemezési csoport méltányos részarányának beállítása.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: a jelenlegi mag meghajtójának, képességeinek, profiljának és ébresztési fogantjának elolvasása.
- `current_driver` / `try_current_driver`: a futtatóközeg belső logikájában a jelenlegi mag meghajtójának visszakeresése.

### Jelek és Ctrl+C

A `hio::signal` jeláramokat, egyszeri várakozásokat, újratöltési és lezárási reteszeket, valamint a jelenlegi futásidőhöz implicit módon kötött Ctrl+C belépési pontot tesz elérhetővé. A `ShutdownFlag` a Ctrl+C-t (a `watch_ctrl_c_shutdown` a Unix `SIGTERM`-jét is) egy magok között megosztható reteszben rögzíti; a várakozni nem képes keretciklusoknak csak a keretek között kell lekérdezniük a `hit` állapotot.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Futásidőn kívüli meghívás esetén hibát ad vissza, már nem false-ra csomagolódik.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Terminál visszaállítása, összefoglaló kiírása, majd kilépés.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: retesz létrehozása, lekérdezés, jel típusának olvasása, kézi be- és visszaállítás.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: a jelenlegi futásidőn külön-külön figyelik a Ctrl+C-t és a lezárási jelet; a beérkezendő jeleket a meglévő reteszbe írják, majd a háttérrendszeri `SignalWatch`-t adják vissza; futásidőn kívüli meghívás hibát ad vissza.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: az első jel beérkezésekor egyszer végrehajt egy visszahívást; a feladat továbbra is a jelenlegi futásidőhöz tartozik.

Amikor a `SignalWatch` eldobásra kerül, csak a fogantyú szabadul fel; a figyelő feladat a futásidővel együtt él tovább. Megszakításhoz a `abort` metódusát kell meghívni.

### Rögzített puffer

A `hio::fs` a backend által már megvalósított regisztrált puffer olvasás/írást teszi elérhetővé; a hívónak nem kell megneveznie az `io_uring` típusokat:

- `fixed_buf`: hogy az aktuális driver rögzíti-e a regisztrált puffereket; az `epoll`, a `kqueue` és az IOCP `false`-t ad vissza, bare-metal esetén pedig ez a facade-csoport nem áll rendelkezésre.
- `register_buf_li` / `unregister_buf_li`: egy összefüggő memóriaterületet rögzített pufferként regisztrál; a regisztráció ideje alatt ezt a memóriaterületet tilos felszabadítani vagy újraallokálni.

Regisztráció után a szokásos `read_at` / `write_at` automatikusan `READ_FIXED` / `WRITE_FIXED`-re vált, amikor a puffer teljes egészében egy regisztrációs slotba esik; a sloton kívül eső pufferek továbbra is a normál útvonalon haladnak. A fixed átvitel továbbra is magában hordozza a puffer ownershipjét; ha a future megszakításra kerül, a driver a puffert a befejezésig visszatartja, ezért nincs szükség külön nyers pointer interfészre. A regisztráció sikertelenségének gyakori oka a kernel locked-memory korlátja; ilyenkor a `fixed_buf` továbbra is `true`, és a hívónak a `register_buf_li` visszatérési értéke alapján kell eldöntenie, hogy folytassa-e a regisztrációt. Az `unregister_buf_li` `unsafe`: csak akkor lehet deregisztrálni, ha minden fixed átvitel befejeződött.

### Többmagos és makro belépési pontok

`run_each`: minden maghoz kötött `Runtime`-t hoz létre, ugyanazt a bezárófüggvényt szimmetrikusan hajtja, végül magrendezés szerint gyűjti az eredményeket.

```rust
use hio_trait::Placement;

// 4 mag mindegyike saját indexét adja vissza.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

Az [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) újraexportálja az `#[hio::main]`-t és az `#[hio::test]`-et a `macro` feature alatt. Alapértelmezett `mode = "master"`; `mode = "each"` esetén minden mag saját példányt futtat, és a 0-s mag értékét adja vissza.

```rust
use std::io;

// Fordításkor egyetlen magos belépési pont összeépítése.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP-kiszolgáló

A `srv` funkció bekapcsolása után a `hio::srv` a `hio_srv`-t a jelenlegi platform meghajtójához rögzíti, és implicit módon a jelenlegi futásidőt lekérő `Server::bind`-et, valamint `with_ctrl_c`-t kínál:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // A figyelési cím a futásidő magjához kötődik, a Ctrl+C retesz is telepítésre kerül.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: kötés a jelenlegi futásidő magjához, egy explicit hálózati maghoz vagy egy már figyelő csatlakozóhoz.
- `with_ctrl_c`: Ctrl+C / `SIGTERM` figyelést telepít, amelyet csak egyszer engedélyez a `serve`; ez megegyezik a `ShutdownFlag::new()` átadásával.
- `as_inner` / `into_inner`: visszaadja a meghajtóparamétereket explicit módon tartalmazó `hio_srv::Server` példányt.
- A `with_tls` és a `serve_h3` függvényt rendre a `srv-tls` és a `srv-h3` funkció teszi elérhetővé.

### Hardverprofil

Elérhető `ProfilePreset`-ek: `Balanced`, `Latency`, `Throughput` és `LowMemory`. A `Runtime::profile` a meghajtó által ténylegesen elfogadott gyűrűmélységet, `poll_mode`-ot, `napi`-t, `page_byte`-t stb. adja vissza; a mag által elutasított kérelmek visszaállítási értékkel jelennek meg, a kért értéket nem írija tényként.

### Modul-újraexportálás

A `hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` és `hio::tty` modulsávok a kapcsolódó crate-ok típusait teszik elérhetővé. A `hio::rt` a `Runtime`, `CoreCtx`, `run_each` és a statikus platform aliasokat kínálja; `tuning` almodulja az ütemezési csoportokat, az előnybitorlást és a magállapot-szabályozást teszi elérhetővé. A `hio::r#trait` a `DriverCfg`, `PollMode` és `SetupTier` háttérrendszeri szerződéseket biztosítja. A `hio::time` a `sleep`, `timeout` és `interval` függvényeket kínál; a `hio::topo` topológiavizsgálatot, elérhető magok listáját és maghoz kötést biztosít. A `hio::tcp` emellett `listen`, `listen_reused`, `connect` és `connect_host` függvényeket kínál; az `hio::idle` az `idle` funkció mellett `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` és `idle_set_on` típusokat biztosít; az `hio::dns` a `tcp` funkció mellett újraexportálja a `connect_happy` és `connect_happy_with` függvényeket; a `hio::tls` újraexportálja a `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` és `ktls_compiled` típusokat. A `hio::signal` emellett `ShutdownFlag` és `watch_ctrl_c*` függvényeket kínál. A szálkontextus-hozzáférők egységesen a crate gyökeréből érhetők el: `current_driver`, `current_net_core` és `current_resolver` (valamint `try_` előtagú változataik); az explicit elérési út továbbra is a `hio::rt`.

## Feature-kapu

| Feature    | Egységesen engedélyezett        | Új képességek                                        |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Alapértelmezett | `macro`, `epoll`, `uring` | `Runtime`, platformaliasok, makróbelépés és alapértelmezett eseménykör |
| `macro`    | Nincs                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Nincs                              | `hio::sync` egymagos szinkronizációs primitívek                             |
| `mesh`     | Nincs                              | `hio::mesh` magok közötti ütemezés                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokkoló és aszinkron csatornák                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | backend `net`                      | `hio::net` socket-alapréteg                                |
| `tcp`      | `net`                           | `hio::tcp` TCP áram és figyelés                              |
| `idle` | `tcp`, `hio_tcp/idle` | `hio::idle` nagy sűrűségű, üres TCP-csomagos figyelése (nulla forró út többletköltsége) |
| `udp`      | `net`                           | `hio::udp` datagram és tétel-egységű adás-vevés                          |
| `uds`      | `net`                           | `hio::uds` Unix domain socket                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` feloldó                                    |
| `fs`       | backend `fs`                       | `hio::fs` aszinkron fájlműveletek                                   |
| `tls` | `hio_tls`, `hio_req?/tls` | `hio::tls` felhasználói szintű TLS-folyamok |
| `ktls` | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Kézrátétel után választható, magbeli TLS-leterhelés-könnyítés |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP kliens                               |
| `req-json` | `req`                           | JSON kérelemtest                                      |
| `srv` | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP-kiszolgáló |
| `srv-mw` | `srv` | `hio::srv` általános HTTP-köztesprogramok |
| `srv-tls`  | `srv`、`tls`                   | Szerveroldali TLS-kézfogás                                      |
| `srv-h2`   | `srv`                           | HTTP/2 szerveroldal                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 szerveroldal                                        |
| `srv-cert` | `srv-tls`、`hio_cert`       | SNI alapján dinamikusan tanúsítványokat feloldó TLS szerver                      |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` jelzési-folyam                                 |
| `shm`      | `hio_queue`                     | `hio::shm` megosztott memória                                  |
| `watch`    | backend `watch`                    | `hio::watch` könyvtár- és mount-figyelés                          |
| `proc`     | backend `proc`                     | `hio::proc` alprocesszus                                   |
| `tty`      | backend `tty`                      | `hio::tty` terminál-információk                                  |
| `ext`      | `hio_fs`                       | `hio_fs::ext` fájlrendszer-bővítmény kényelmi függvényei                    |
| `bare`     | `hio_bare`                      | Meztelen gép backend                                             |
| `full`     | `macro`、`sync`、`mesh`、`chan`、`idle`、`tcp`、`udp`、`uds`、`shm`、`watch`、`ext`、`proc`、`tty`、`signal`、`dns`、`fs`、`tls`、`bytes`、`req-json`、`srv-mw`、`srv-h2`、`srv-h3`、`srv-cert` | Tartalmazza a `srv-h2`/`srv-h3`/`srv-cert` feature-okat, a `mock` és `bare` feature-okat nem |

`target_os = "none"` esetén a `bare`, `net`, `fs`, `watch`, `proc`, `tty`, `shm` és `bytes` szeletek fordíthatók; a gazdagéphez kötött `Runtime`, valamint a `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` és egyéb gazdagépszintű részek nem érhetők el – bekapcsolásuk után a fordítás nem sikerül (`unresolved import` vagy a `std` hiánya).
