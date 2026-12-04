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

### Hardware Profile

Ang `ProfilePreset` ay may `Balanced`, `Latency`, `Throughput`, at `LowMemory`. Ang `Runtime::profile` ay bumabalik ng ring depth na aktwal na tinanggap ng driver, `poll_mode`, `napi`, `page_byte`, atbp.; ang mga request na tinanggihan ng kernel ay lumalabas bilang fallback value, hindi isinusulat ang hiniiling na halaga bilang katotohanan.

### Re-export ng Modyul

Ang `hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc`, at `hio::tty` ay nagpapakita ng mga uri ng korresponding crate ayon sa bawat feature. Nag-aalok ang `hio::rt` ng `Runtime`, `CoreCtx`, `run_each`, at mga static na platform na alias; ang kanyang `tuning` submodulo ay nagpapakita ng mga grupo ng scheduling, preemption, at tuning ng estado ng core; nag-aalok naman ang `hio::r#trait` ng mga backend contract tulad ng `DriverCfg`, `PollMode`, at `SetupTier`. Nag-aalok ang `hio::time` ng `sleep`, `timeout`, at `interval`; nag-aalok ang `hio::topo` ng pagsusuri ng topolohiya, listahan ng available na core, at pag-bind ng core. Nag-aalok rin ang `hio::tcp` ng `listen`, `listen_reused`, `connect`, at `connect_host`; sa ilalim ng `idle-poll` feature, nag-aalok ang `hio::idle` ng `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with`, at `idle_set_on`; sa ilalim ng `tcp` feature, re-export ang `hio::dns` ng `connect_happy` at `connect_happy_with`; re-export naman ng `hio::tls` ang `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf`, at `ktls_compiled`.

## Feature Gating

| Feature       | Kasunod na pinapaanda                    | Bagong kakayahan                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Default       | `macro`                         | `Runtime`, alias ng platform at macro entry                          |
| `macro`    | Wala                            | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | Wala                            | `hio::sync` single-core na synchronization primitives |
| `mesh`     | Wala                            | `hio::mesh` inter-core scheduling                     |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blocking at async na mga channel          |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                                |
| `net`      | Backend `net`                   | `hio::net` socket na pundasyon                         |
| `tcp`      | `net`                           | `hio::tcp` TCP streams at listeners                     |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` mataas na densidad na idle TCP batch na listen (walang ordinaryong hot path na gastos) |
| `udp`      | `net`                           | `hio::udp` datagrams at batch na pagpapadala/pag-accept |
| `uds`      | `net`                           | `hio::uds` Unix domain sockets                          |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` resolver                                     |
| `fs`       | Backend `fs`                    | `hio::fs` async na mga file                             |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS stream                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP client                                   |
| `req-json` | `req`                           | JSON na request body                                         |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` signal stream                                 |
| `shm`      | `chan`                          | `hio::shm` shared memory                                 |
| `watch`    | Backend `watch`                 | `hio::watch` directory at mount na pagmamasid           |
| `proc`     | Backend `proc`                  | `hio::proc` child processes                              |
| `tty`      | Backend `tty`                   | `hio::tty` terminal na impormasyon                       |
| `ext`      | `fs`, `net` extension            | Pagpapalawak ng file at socket options                         |
| `pass`     | `uds`                           | Paglipat ng Unix domain descriptor                              |
| `bare`     | `hio_bare`                      | Bare-metal na backend                                    |
| `full`     | Lahat                            | Kumpletong assembly                                          |

Ang `target_os = "none"` ay pinapayagan lamang ang `bare`, `net`, `fs`, at `watch` slice: ang host-specific na `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls`, at `mock` ay hindi available sa bare-metal, at kapag pinapaanda, malinaw na diagnostic ang ibinigay ng `compile_error!`.
