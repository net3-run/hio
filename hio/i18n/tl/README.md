# hio

Asincronong runtime facade na naka-bind sa bawat core. Ang application ay may depende lamang sa iisang crate na ito; ang platform backend ay statis na napipili sa compile time: Linux ay io_uring o epoll, macOS ay kqueue, Windows ay IOCP, bare-metal ay ang completion ring na ibinigay ng board.

Bawat layer ay pinapaanda ayon sa pangangailangan: network (TCP/UDP/UDS), file, DNS, TLS, HTTP client, signal, timer, cross-core scheduling, at channel. Walang global na work stealing, walang cross-core na shared state; bawat core ay may sariling driver, buffer pool, at task queue; ang cross-core na pakikipagtulungan ay sa pamamagitan lamang ng message at wake-up.

## Pangunahing Katangian

- Isang dependency: ang application ay pagsusulat lamang ng `use hio::...`; ang backend at domain packages ay naka-assembly nang static sa pamamagitan ng features; ang pagpipili ng platform ay hindi naaambag sa bawat pagtawag.
- Exclusive per-core: isang `Runtime` ang nagpapaandar ng isang core; ang mga task ay hindi nangangailangan ng `Send`; ang driver, buffer pool, at queue ay hindi lumalabag sa ibang thread.
- Static na alias ng platform: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` ay naka-bind sa target system sa compile time; ang business code ay naka-monomorphize ayon dito.
- Hardware na profile: ang `RuntimeBuilder` ay nag-a-derive ng ring depth, wait mode, at blocking pool limit batay sa preset at hardware probe; ang `Runtime::profile` ay umuulit ng aktwal na naka-apply na halaga.
- Dual-mode na entry: `Runtime::block_on` ay manwal na pagpapaandar; `#[hio::main]` at `#[hio::test]` ay naka-assembly sa compile time para sa single-core o symmetric multi-core na entry.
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
- `spawn` / `spawn_in`: inilalagay ang `!Send` task sa scheduling group ng core na ito, bumababalik ng awaitable na `JoinHandle`.
- `spawn_blocking`: ibinibigay ang blocking closure sa lazy-start na working thread pool ng core na ito.
- `set_group_share` / `group_share`: ayusin ang fair share ng scheduling group.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: bumasa ng driver, capability, profile, at wake handle ng core na ito.
- `current_driver` / `try_current_driver`: kunin ang driver ng kasalukuyang core sa loob ng runtime.

### Multi-core at Macro Entry

Ang `run_each` ay nagbabangun ng naka-bind na `Runtime` para sa bawat core, nagse-simulagan nang simetrong sa iisang closure, at kinakalap ang mga resulta ayon sa core order.

```rust
use hio_trait::Placement;

// 4 na core, bawat isa ay bumabalik ng sarili nitong index.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

Ang `#[hio::main]` at `#[hio::test]` ay re-exported ng [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) sa ilalim ng `macro` feature. Default ay `mode = "master"`; kapag `mode = "each"`, bawat core ay nagse-simulagan ng sarili nitong kopya, bumabalik ng value ng core 0.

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

Ang `hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc`, at `hio::tty` ay nag-e-expose ng mga type ng katumbas na crate ayon sa feature. Ang `hio::time` ay nag-aalok ng `sleep`, `timeout`, at `interval`; ang `hio::topo` ay nag-aalok ng topology detection, list ng available na core, at core pinning.

## Feature Gating

| Feature       | Kasunod na pinapaanda                    | Bagong kakayahan                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Default       | `macro`                         | `Runtime`, alias ng platform at macro entry                          |
| `macro`    | Wala                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Wala                              | `hio::sync` na single-core na synchronization primitive              |
| `mesh`     | Wala                              | `hio::mesh` na cross-core scheduling                      |
| `chan`     | `hio_chan/rt`                   | `hio::chan` na blocking at asynchronous na channel               |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Backend `net`                    | `hio::net` na pundasyon ng socket                            |
| `tcp`      | `net`                           | `hio::tcp` na TCP stream at listener                     |
| `udp`      | `net`                           | `hio::udp` na datagram at batch na pagpapadala at pagkuha       |
| `uds`      | `net`                           | `hio::uds` na Unix domain socket                           |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` na resolver                                     |
| `fs`       | Backend `fs`                     | `hio::fs` na asynchronous na file                              |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` na TLS stream                                     |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` na HTTP client                                   |
| `req-json` | `req`                           | JSON na request body                                         |
| `signal`   | `hio_signal`                    | `hio::signal` na signal stream                               |
| `shm`      | `chan`                          | `hio::shm` na shared memory                                  |
| `watch`    | Backend `watch`                  | `hio::watch` na watcher ng directory at mount                |
| `proc`     | Backend `proc`                   | `hio::proc` na child process                                 |
| `tty`      | Backend `tty`                    | `hio::tty` na impormasyon ng terminal                          |
| `ext`      | `fs`, `net` extension            | Pagpapalawak ng file at socket options                         |
| `pass`     | `uds`                           | Paglipat ng Unix domain descriptor                              |
| `bare`     | `hio_bare`                      | Bare-metal na backend                                        |
| `full`     | Lahat                            | Kumpletong assembly                                          |

Ang `target_os = "none"` ay pinapayagan lamang ang `bare`, `net`, `fs`, at `watch` slice: ang host-specific na `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls`, at `mock` ay hindi available sa bare-metal, at kapag pinapaanda, malinaw na diagnostic ang ibinigay ng `compile_error!`.
