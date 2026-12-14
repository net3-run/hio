# hio

Ang single-threaded per-core na async runtime facade. Ang aplikasyon ay umaasa lamang sa isang crate na ito, ang platform backend ay statically na napipili sa compile time: Linux ay gumagamit ng io_uring o epoll, macOS ay kqueue, Windows ay IOCP, ang bare metal ay gumagamit ng completion ring na ibinibigay ng board.

Ang package name at library name ay parehong `hio`. Ang mga wiring symbol tulad ng scheduling group, channel kind labels, at kTLS conversion ay minarkahan bilang `#[doc(hidden)]`; ang mga backend contract tulad ng `DriverCfg`, `PollMode` ay inilalantad na ng `hio::r#trait`, ang public surface ay batay sa mga sumusunod na module.

Bawat layer ay pinapaanda ayon sa pangangailangan: network (TCP/UDP/UDS), file, DNS, TLS, HTTP client, signal, timer, cross-core scheduling, at channel. Walang global na work stealing, walang cross-core na shared state; bawat core ay may sariling driver, buffer pool, at task queue; ang cross-core na pakikipagtulungan ay sa pamamagitan lamang ng message at wake-up.

## Pangunahing Katangian

- Isang depensya: Ang app ay pagsusulat lang ng `use hio::...`; ang mga backend at domain crate ay ipinagkakasama nang estadiko sa pamamagitan ng mga feature, kaya't hindi pumapatuloy ang pagpili ng platform sa bawat tawag.
- Exclusive per-core: isang `Runtime` ang nagpapaandar ng isang core; ang mga task ay hindi nangangailangan ng `Send`; ang driver, buffer pool, at queue ay hindi lumalabag sa ibang thread.
- Static platform aliases: ang `PlatPlatform`, `PlatDriver` at `PlatTopo` ay naka-bind sa target system sa compile time, ang business code ay nag-monomorphize batay dito; ang `PlatWake` ay ang wake handle na ibinabalik ng `local_wake`.
- Hardware na profile: ang `RuntimeBuilder` ay nag-a-derive ng ring depth, wait mode, at blocking pool limit batay sa preset at hardware probe; ang `Runtime::profile` ay umuulit ng aktwal na naka-apply na halaga.
- Dual-mode na pinto: Ang `Runtime::block_on` ay manu-manong pinagbabago; ang `#[hio::main]` at `#[hio::test]` ay nagpipila ng single-core o symmetric multi-core na pinto sa oras ng pag-compile.
- Orthogonal na features: network, file, DNS, TLS, HTTP, signal, channel, cross-core mesh ay bawat isa ay naka-gate; ang mga layer na hindi pinapaanda ay hindi pumapasok sa dependency graph.
- Bare-metal facade: sa `target_os = "none"`, na-compile gamit ang `#![no_std]` + `alloc`, pinapanatili ang domain types, tinatanggal ang host-specific na `Runtime`.

## Paggamit at Interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Bangunin ang single-core runtime, ang event loop ay naka-bind sa kasalukuyang thread.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Ang task ay hindi nangangailangan ng Send, maaaring kumapit ng Rc at RefCell at iba pang single-thread na state.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Single-core Runtime

Ang `Runtime::new` ay nabubuo gamit ang default na configuration; kung kailangan ng specific na backend, profile, o core pinning, gumamit ng `RuntimeBuilder`.

- `RuntimeBuilder::new`: default ay `Backend::Auto`, `ProfilePreset::Balanced`, walang core pinning.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue`, at `Iocp`; kung tinatawag ang event loop na hindi supported sa kasalukuyang platform, ang `build` ay bumabalik ng `Unsupported`.
- `preset` / `profile`: piliin ang profile, o direkta na i-install ang na-derive na `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: i-bind ang isang logical core, isang set ng core, o ang pinakamalapit na NUMA node.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: tick ng time wheel at geometry ng ring.
- `build`: lumilikha ng `Runtime`; ang polling o registration na tinanggihan ng kernel ay may fallback, at na-uulat nang totoo ng `profile`.

Tinatanggi ng `Runtime`:

- `block_on`: nagpapaandar ng isang future sa kasalukuyang thread, naka-install ang active na driver context habang nasa loob.
- `spawn` / `spawn_in`: inilalagay ang `!Send` na task sa local-core scheduling group, nagbabalik ng awaitable na `JoinHandle`; ang scheduling group at share tuning components ay kinukuha mula sa `hio::rt::tuning`.
- `spawn_blocking`: ibinibigay ang blocking closure sa lazy-start na working thread pool ng core na ito.
- `set_group_share` / `group_share`: ayusin ang fair share ng scheduling group.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: bumasa ng driver, capability, profile, at wake handle ng core na ito.
- `current_driver` / `try_current_driver`: kunin ang driver ng kasalukuyang core sa loob ng runtime.

### Mga Signal at Ctrl+C

`hio::signal` naglalantad ng signal stream, one-shot wait, overload at shutdown latch, pati na rin ang implicit na Ctrl+C entry na nakabind sa kasalukuyang runtime. Itinatala ng `ShutdownFlag` ang Ctrl+C (kasama rin ng `watch_ctrl_c_shutdown` ang `SIGTERM` ng Unix) sa isang cross-core shareable latch; ang mga frame loop na hindi kayang mag-block ay nagpo-poll lamang ng `hit` sa pagitan ng bawat frame.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Ang pagtawag nito sa labas ng runtime ay nagbabalik ng error; hindi na ito i-co-collapse sa false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Ibalik ang terminal, i-print ang buod, at pagkatapos ay lumabas.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: lumilikha ng latch, nagpo-poll, nababasa ang uri ng signal, at manu-manong pagset at pag-reset.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: pinapakinggan ang Ctrl+C at shutdown signal sa kasalukuyang runtime, itinatala ang delivery sa umiiral na latch at nagbabalik ng backend na `SignalWatch`; ang pagtawag sa labas ng runtime ay nagbabalik ng error.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: nagsasagawa ng isang callback sa unang pag-deliver; ang task ay nananatiling pag-aari ng kasalukuyang runtime.

Kapag itinapon ang `SignalWatch`, ang handle lang ang ina-unregister; ang listening task ay mananatili buhay kasama ang runtime. Kung kailangang kanselahin, tawagin ang `abort` nito.

### Fixed buffer

Ang `hio::fs` ay naglalantad ng registered buffer read/write na naipatupad na ng backend, hindi kailangan ng caller na pangalanan ang `io_uring` type:

- `fixed_buf`: kung ang kasalukuyang driver ay may fixed registered buffer; ang `epoll`, `kqueue` at IOCP ay nagbabalik ng `false`, ang bare metal ay hindi nagbibigay ng set ng facade na ito.
- `register_buf_li` / `unregister_buf_li`: ini-register ang isang contiguous memory block bilang fixed buffer, hindi dapat i-release o i-reallocate ang memory na ito habang nakarehistro.

Pagkatapos ng registration, ang ordinaryong `read_at` / `write_at` ay awtomatikong gagamit ng `READ_FIXED` / `WRITE_FIXED` kapag ang buong buffer ay nasa loob ng isang registered slot, ang buffer na nasa labas ay magpapatuloy sa normal na path. Ang fixed transfer ay may dala pa ring buffer ownership, kapag na-cancel ang future ay pinapanatili ng driver ang buffer hanggang matapos, kaya hindi kailangan ng extra na raw pointer interface. Ang karaniwang dahilan ng registration failure ay ang locked-memory limit ng kernel, sa pagkakataong ito ang `fixed_buf` ay `true` pa rin, dapat magpasya ang caller batay sa return value ng `register_buf_li` kung patuloy na mag-register. Ang `unregister_buf_li` ay `unsafe`: kailangan munang matapos ang lahat ng fixed transfer bago mag-unregister.

### Multi-core at Macro Entry

Ang `run_each` ay nagbabangun ng naka-bind na `Runtime` para sa bawat core, nagse-simulagan nang simetrong sa iisang closure, at kinakalap ang mga resulta ayon sa core order.

```rust
use hio_trait::Placement;

// 4 na core, bawat isa ay bumabalik ng sarili nitong index.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

Ang `#[hio::main]` at `#[hio::test]` ay muling ipinalilabas ng [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) sa ilalim ng `macro` feature. Ang default ay `mode = "master"`; kapag `mode = "each"`, bawat core ay gumagana ng sariling copy at binabawi ang halaga ng core 0.

```rust
use std::io;

// Naka-assembly sa compile time para sa single-core na entry.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP Server

Kapag naka-enable ang `srv` feature, ikinakabit ng `hio::srv` ang `hio_srv` sa kasalukuyang platform driver at nagbibigay ng `Server::bind` at `with_ctrl_c` na kumukuha sa kasalukuyang runtime nang implicit:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Ang listening address ay ini-bind sa core ng runtime, at kasabay nito ay ini-install ang Ctrl+C latch.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: nagbi-bind sa core ng kasalukuyang runtime, sa isang explicit na network core, o sa isang naka-listen na socket.
- `with_ctrl_c`: nag-i-install ng Ctrl+C / `SIGTERM` monitoring na isang beses lang i-e-enable ng `serve`; katumbas ng pagpasa ng `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: kinukuha ang `hio_srv::Server` na may explicit na driver parameter.
- `with_tls` at `serve_h3` ay ipinakilala ng `srv-tls` at `srv-h3` features, ayon sa pagkakabanggit.

### Hardware Profile

Ang `ProfilePreset` ay may `Balanced`, `Latency`, `Throughput`, at `LowMemory`. Ang `Runtime::profile` ay bumabalik ng ring depth na aktwal na tinanggap ng driver, `poll_mode`, `napi`, `page_byte`, atbp.; ang mga request na tinanggihan ng kernel ay lumalabas bilang fallback value, hindi isinusulat ang hiniiling na halaga bilang katotohanan.

### Re-export ng Modyul

Ang `hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc`, at `hio::tty` ay naglalantad ng mga uri ng katunggang crate ayon sa katangian. Ang `hio::rt` ay nagbibigay ng `Runtime`, `CoreCtx`, `run_each`, at mga static na alias ng platform (kabilang ang `PlatWake`); ang kanyang sub-module na `tuning` ay naglalantad ng mga grupo ng pag-schedule, preemption, at pag-optimize ng estado ng core. Ang `hio::r#trait` ay nagbibigay ng mga backend contract tulad ng `DriverCfg`, `PollMode`, at `SetupTier`. Ang `hio::time` ay nagbibigay ng `sleep`, `timeout`, `interval`, `TimerSlot`, at pagbasa ng wall-clock. Ang `hio::slab` ay nagdaragdag na re-export ng intrusive linked list, `WakerSlot`, `WeakHookList`, at delayed queue. Ang `hio::buf` ay nagdaragdag na re-export ng `ManagedBuf` at mga primitive para sa pooling at copy. Kasama sa `hio::sync` ang `watch` broadcast channel. Ang `hio::topo` ay nagbibigay ng topology discovery, listahan ng mga available na core, at core binding. Ang `hio::tcp` ay nagbibigay din ng `listen`, `listen_reused`, `connect`, at `connect_host`. Sa ilalim ng `idle` feature, ang `hio::idle` ay nagbibigay ng `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with`, at `idle_set_on`. Sa ilalim ng `tcp` feature, muling ini-e-export ng `hio::dns` ang `connect_happy` at `connect_happy_with`. Muling ini-e-export ng `hio::tls` ang `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf`, at `ktls_compiled`. Sa ilalim ng `cert` feature, pinagsama at muling ini-e-export ng `hio::cert` ang `hio_cert` at `hio_cert_trait`. Ang `hio::signal` ay nagbibigay din ng `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload`, at `watch_ctrl_c*`. Ang mga thread context accessor at wake-up hook ay pangkalahatang kinukuha mula sa root ng crate: `current_driver`, `current_net_core`, `current_resolver` (kasama ang `try_` variant nito), at `register_wake_hook` / `unregister_wake_hook`.

## Feature Gating

| Feature       | Kasunod na pinapaanda                    | Bagong kakayahan                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Default       | `macro`, `epoll`, `uring`       | `Runtime`, mga platform alias, macro entry point, at default event loop            |
| `macro`    | Wala                            | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | Wala                            | `hio::sync` single-core na synchronization primitives |
| `mesh`     | Wala                            | `hio::mesh` inter-core scheduling                     |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blocking at async na mga channel          |
| `net`      | Backend `net`                   | `hio::net` socket na pundasyon                         |
| `tcp`      | `net`                           | `hio::tcp` TCP streams at listeners                     |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` high-density idle TCP batch listening (walang overhead sa normal hot path) |
| `udp`      | `net`                           | `hio::udp` datagrams at batch na pagpapadala/pag-accept |
| `uds`      | `net`                           | `hio::uds` Unix domain sockets                          |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` resolver                                     |
| `fs`       | Backend `fs`                    | `hio::fs` async na mga file                             |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` user-space TLS stream                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Kontrata para sa single-core dynamic certificate cache at loading sa `hio::cert` |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Opsyonal na kernel TLS offloading pagkatapos ng handshake                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP client                                   |
| `req-json` | `req`                           | JSON na request body                                         |
| `srv`      | `hio_srv`、`tcp`、`signal` | `hio::srv` HTTP server                              |
| `srv-mw`   | `srv`                          | `hio::srv` pangkalahatang HTTP middleware                          |
| `srv-tls`  | `srv`、`tls`                   | TLS handshake sa server side                                      |
| `srv-h2`   | `srv`                           | HTTP/2 server side                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 server side                                        |
| `srv-cert` | `srv-tls`, `cert`              | TLS server na dinamikong nagre-resolve ng mga certificate ayon sa SNI |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` signal stream                                 |
| `shm`      | `hio_queue`                     | `hio::shm` shared memory                                  |
| `watch`    | Backend `watch`                 | `hio::watch` directory at mount na pagmamasid           |
| `proc`     | Backend `proc`                  | `hio::proc` child processes                              |
| `tty`      | Backend `tty`                   | `hio::tty` terminal na impormasyon                       |
| `ext`      | `hio_fs`                       | mga convenient function para sa `hio_fs::ext` file system extension                    |
| `bare`     | `hio_bare`                      | Bare-metal na backend                                    |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Kasama ang `srv-h2`/`srv-h3`/`srv-cert`, hindi kasama ang `mock` at `bare` |

Sa `target_os = "none"`, maaaring i-compile ang mga slice ng `bare`, `net`, `fs`, `watch`, `proc`, `tty`, at `shm`; ang `Runtime` na eksklusibo sa host, pati na ang mga `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock`, at iba pang host layer ay hindi magagamit — kapag na-enable ay hindi na maaaring i-compile (`unresolved import` o kawalan ng `std`).
