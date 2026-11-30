# hio

ଥ୍ରେଡ୍-ପ୍ରତି-କୋର ଆସିଙ୍କରେସନ୍ ରଟାଇମ୍ ଫାସେଡ୍। ଆପ୍ଲିକେସନ୍ କେବଳ ଏକାଟି crate ଉପରେ ନିର୍ଭର କରେ, ପ୍ଲାଟଫର୍ମ backend କମ୍ପାଇଲ୍-ଟାଇମ୍ରେ ସ୍ଥିର ଭାବେ ଚୟନ ହୁଏ: Linux-ରେ io_uring କିମ୍ବା epoll, macOS-ରେ kqueue, Windows-ରେ IOCP, ବେଅ-ମେଟାଲ୍-ରେ ବୋର୍ଡ ଦ୍ୱାରା ପ୍ରଦତ୍ତ completion ring।

ପ୍ରତି-ସ୍ତର ଆବଶ୍ୟକ ଅନୁସାରେ ଉନ୍ମୁକ୍ତ: ନେଟୱର୍କ (TCP/UDP/UDS), ଫାଇଲ୍, DNS, TLS, HTTP client, ସିଗ୍ନାଲ୍, ଟାଇମର୍, କ୍ରସ୍-କୋର scheduling ଓ channel। କୌଣସି ଗ୍ଲୋବାଲ୍ work-stealing ନାହିଁ, କୌଣସି କ୍ରସ୍-କୋର shared state ନାହିଁ; ପ୍ରତ୍ୟେକ କୋର ନିଜର driver, buffer pool ଓ task queue ରଖେ, କ୍ରସ୍-କୋର କେବଳ message ଓ wakeup ମାଧ୍ୟମରେ ସହଯୋଗ କରେ।

## ମୂଳ ସ୍ୱଭାବ

- ଏକାତମ ଡିପେଣ୍ଡେନ୍ସୀ: ଆପ୍ଲିକେସନ୍ କେବଳ `use hio::...` ଲେଖେ, backend ଓ domain package feature ଦ୍ୱାରା ସ୍ଥିର ଭାବେ ସଂଯୁକ୍ତ, ପ୍ଲାଟଫର୍ମ ଚୟନ ପ୍ରତି-କଲ୍ରେ ପଡ଼େ ନାହିଁ।
- ପ୍ରତି-କୋର ଏକାଧିକାର: ଗୋଟିଏ `Runtime` ଗୋଟିଏ କୋର ଚଳାଏ, task-କୁ `Send` ଦରକାର ନାହିଁ, driver, buffer pool ଓ queue କୌଣସି ଥ୍ରେଡ୍ ଦେଇ ଯାଏ ନାହିଁ।
- ସ୍ଥିର ପ୍ଲାଟଫର୍ମ ଆଲିଅସ୍: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` କମ୍ପାଇଲ୍-ଟାଇମ୍ରେ ଟାର୍ଗେଟ୍ ସିସ୍ଟମ୍ ସହ ଯୋଡ଼ି ହୁଏ, ବ୍ୟାବସାୟିକ କୋଡ୍ ଡାହିଁକି monomorphize ହୁଏ।
- ହାର୍ଡୱେର ଟିୟର: `RuntimeBuilder` preset ଓ hardware probing ଅନୁସାରେ ring depth, wait mode ଓ blocking pool cap ନିର୍ଣ୍ଣୟ କରେ, `Runtime::profile` ବାସ୍ତବିକ ପ୍ରଭାବିତ ମୂଲ୍ୟ ରିପୋର୍ଟ କରେ।
- ଦ୍ୱି-ମୋଡ୍ ଏଣ୍ଟ୍ରି: `Runtime::block_on` ମାନୁଆଲ୍ ଡ୍ରାଇଭିଂ, `#[hio::main]` ଓ `#[hio::test]` କମ୍ପାଇଲ୍-ଟାଇମ୍ରେ ସିଙ୍ଗଲ-କୋର କିମ୍ବା symmetric multi-core ଏଣ୍ଟ୍ରି ତିଆରି କରେ।
- ଅର୍ଥୋଗୋନାଲ୍ feature: ନେଟୱର୍କ, ଫାଇଲ୍, DNS, TLS, HTTP, ସିଗ୍ନାଲ୍, channel, କ୍ରସ୍-କୋର mesh ପ୍ରତ୍ୟେକ ନିଜ gate ଦ୍ୱାରା ସିଫ୍ଟ ହୁଏ, ଅନୁନ୍ମୁକ୍ତ ସ୍ତର dependency graph-ରେ ଆସେ ନାହିଁ।
- ବେଅ-ମେଟାଲ୍ ଫାସେଡ୍: `target_os = "none"` ରେ `#![no_std]` + `alloc` ଦ୍ୱାରା compile ହୁଏ, domain type ରହେ, host-ବିଶେଷ `Runtime` ବାଦ୍ ପଡ଼େ।

## ବ୍ୟବହାର ଓ interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // ସିଙ୍ଗଲ-କୋର runtime ତିଆରି, event loop ବର୍ତ୍ତମାନ thread ସହ ଧରିତ।
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // task-କୁ Send ଦରକାର ନାହିଁ, Rc ଓ RefCell ପରି single-threaded state capture କରିପାରେ।
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### ସିଙ୍ଗଲ-କୋର runtime

`Runtime::new` ମୂଳଭୂତ configuration ରେ ତିଆରି; backend, ଟିୟର କିମ୍ବା core pin ନିର୍ଦ୍ଧାରିବାକୁ ହେଲେ `RuntimeBuilder` ବ୍ୟବହାର କର।

- `RuntimeBuilder::new`: ମୂଳଭୂତ `Backend::Auto`, `ProfilePreset::Balanced`, core pin ନାହିଁ।
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` ଓ `Iocp`; ବର୍ତ୍ତମାନ ପ୍ଲାଟଫର୍ମ ସମର୍ଥନ ନକରା loop ନିର୍ଦ୍ଧାରିଲେ `build` `Unsupported` ଫେରାଏ।
- `preset` / `profile`: ଟିୟର ଚୟନ କର, କିମ୍ବା ସିଧାସଳଖ ନିର୍ଣ୍ଣୟ କରା ଯାଇଥିବା `HardwareProfile` install କର।
- `pin_cpu` / `pin_li` / `numa_local`: ଗୋଟିଏ logical core, core ର ଏକ ଗ୍ରୁପ୍ କିମ୍ବା ନିକଟତମ NUMA node ସହ pin କର।
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: time-wheel tick ଓ ring geometry।
- `build`: `Runtime` ତିଆରି; kernel ଦ୍ୱାରା ଅସ୍ୱୀକୃତ polling କିମ୍ବା registration fallback ହୁଏ, ଓ `profile` ସତ୍ୟ ଅନୁସାରେ ରିପୋର୍ଟ କରେ।

`Runtime` ପ୍ରଦାନ କରେ:

- `block_on`: ବର୍ତ୍ତମାନ thread ରେ future ଚଳାଏ, ଏଣ୍ଟ୍ରି ସମୟରେ active driver context install କରେ।
- `spawn` / `spawn_in`: `!Send` task-କୁ ଏହି କୋରର scheduling group-ରେ enqueue କରେ, awaitable `JoinHandle` ଫେରାଏ।
- `spawn_blocking`: blocking closure-କୁ ଏହି କୋରର lazy-start worker thread pool-ରେ ଦେଏ।
- `set_group_share` / `group_share`: scheduling groupର fair share ସଂଶୋଧନ କରେ।
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: ଏହି କୋରର driver, capability, ଟିୟର ଓ wakeup handle ପଢ଼େ।
- `current_driver` / `try_current_driver`: runtime ଭିତରେ ବର୍ତ୍ତମାନ କୋରର driver ନେ।

### ବହୁ-କୋର ଓ macro ଏଣ୍ଟ୍ରି

`run_each` ପ୍ରତ୍ୟେକ core ପାଇଁ pinned `Runtime` ତିଆରି, ସମାନ closure ଉପରେ symmetric ଭାବେ ଚଳାଏ, ଶେଷରେ core କ୍ରମ ଅନୁସାରେ ଫଳ ସଂଗ୍ରହ କରେ।

```rust
use hio_trait::Placement;

// 4 ଟି core ନିଜର index ଫେରାଏ।
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` ଓ `#[hio::test]` [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) ଦ୍ୱାରା `macro` feature ଠାରେ re-export ହୁଏ। ମୂଳଭୂତ `mode = "master"`; `mode = "each"` ହେଲେ ପ୍ରତ୍ୟେକ core ନିଜର ଏକ copy ଚଳାଏ, core 0 ର ମୂଲ୍ୟ ଫେରାଏ।

```rust
use std::io;

// କମ୍ପାଇଲ୍-ଟାଇମ୍ରେ ସିଙ୍ଗଲ-କୋର ଏଣ୍ଟ୍ରି assemble।
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### ହାର୍ଡୱେର ଟିୟର

`ProfilePreset` ରେ `Balanced`, `Latency`, `Throughput` ଓ `LowMemory` ଅଛି। `Runtime::profile` driver ଦ୍ୱାରା ବାସ୍ତବିକ ଗ୍ରହଣ କରା ring depth, `poll_mode`, `napi`, `page_byte` ଇତ୍ୟାଦି ଫେରାଏ; kernel ଦ୍ୱାରା ଅସ୍ୱୀକୃତ request fallback ମୂଲ୍ୟ ଭାବେ ଦେଖାଏ, request-କୃତ ମୂଲ୍ୟକୁ ସତ୍ୟ ଭାବେ ଲେଖେ ନାହିଁ।

### module re-export

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ଓ `hio::tty` feature ଅନୁସାରେ ପରସ୍ପର crate ର type ପ୍ରଦର୍ଶନ କରେ। `hio::time` `sleep`, `timeout` ଓ `interval` ପ୍ରଦାନ କରେ; `hio::topo` topology probing, available core list ଓ core pin ପ୍ରଦାନ କରେ।

## feature gating

| feature       | ସହ-ଉନ୍ମୁକ୍ତ                        | ନୂଆ ସମ୍ବଳ                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| ମୂଳଭୂତ       | `macro`                         | `Runtime`, ପ୍ଲାଟଫର୍ମ ଆଲିଅସ୍ ଓ macro ଏଣ୍ଟ୍ରି                          |
| `macro`    | ନାହିଁ                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | ନାହିଁ                              | `hio::sync` single-core sync primitive                             |
| `mesh`     | ନାହିଁ                              | `hio::mesh` cross-core scheduling                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blocking ଓ async channel                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | backend `net`                      | `hio::net` socket base                                |
| `tcp`      | `net`                           | `hio::tcp` TCP stream ଓ listen                              |
| `udp`      | `net`                           | `hio::udp` datagram ଓ batch send/receive                          |
| `uds`      | `net`                           | `hio::uds` Unix domain socket                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` resolver                                    |
| `fs`       | backend `fs`                       | `hio::fs` async file                                   |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS stream                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP client                               |
| `req-json` | `req`                           | JSON request body                                          |
| `signal`   | `hio_signal`                    | `hio::signal` signal stream                                 |
| `shm`      | `chan`                          | `hio::shm` shared memory                                  |
| `watch`    | backend `watch`                    | `hio::watch` directory ଓ mount watch                          |
| `proc`     | backend `proc`                     | `hio::proc` child process                                   |
| `tty`      | backend `tty`                      | `hio::tty` terminal info                                  |
| `ext`      | `fs`, `net` extension                | extended file ଓ socket option                                 |
| `pass`     | `uds`                           | Unix domain descriptor passing                                    |
| `bare`     | `hio_bare`                      | bare-metal backend                                             |
| `full`     | ସବୁ                            | ସମ୍ପୂର୍ଣ୍ଣ assembly                                             |

`target_os = "none"` କେବଳ `bare`, `net`, `fs` ଓ `watch` slice ଅନୁମତି ଦିଏ: host-ବିଶେଷ `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` ଓ `mock` bare-metal-ରେ ଅଧିକ୍ୟ, ଉନ୍ମୁକ୍ତ କଲେ `compile_error!` ସ୍ପଷ୍ଟ diagnostic ଦିଏ।
