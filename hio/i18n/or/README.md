# hio

ପ୍ରତି କୋର୍ ପାଇଁ ସିଙ୍ଗଲ୍-ଥ୍ରେଡେଡ୍ ଆସିନ୍କ୍ରୋନସ୍ ରନ୍ଟାଇମ୍ ଫେସାଡ୍। ଆପ୍ଲିକେସନ୍ କେବଳ ଏହି ଗୋଟିଏ crate ଉପରେ ନିର୍ଭର କରେ, ପ୍ଲାଟଫର୍ମ ବ୍ୟାକଏଣ୍ଡ୍ କମ୍ପାଇଲ୍-ସମୟରେ ସ୍ଥିର ଭାବରେ ବଛାଯାଏ: Linux ରେ io_uring କିମ୍ବା epoll, macOS ରେ kqueue, Windows ରେ IOCP, ବେୟର୍-ମେଟାଲ୍ ରେ ବୋର୍ଡ ପ୍ରଦାନ କରିଥିବା completion ring।

ପ୍ୟାକେଜ୍ ନାମ ଏବଂ ଲାଇବ୍ରେରୀ ନାମ ଉଭୟ `hio`। ସ୍କେଡ୍ୟୁଲିଂ ଗ୍ରୁପ୍, ଚ୍ୟାନେଲ୍ ପ୍ରକାରର ଲେବଲ୍ ଏବଂ kTLS ରୂପାନ୍ତରଣ ଆଦି ୱାୟରିଂ ସିମ୍ବଲ୍ଗୁଡ଼ିକ `#[doc(hidden)]` ଭାବରେ ଚିହ୍ନିତ; `DriverCfg`, `PollMode` ଆଦି ବ୍ୟାକଏଣ୍ଡ୍ ଚୁକ୍ତିଗୁଡ଼ିକ `hio::r#trait` ଦ୍ୱାରା ଉନ୍ମୋଚିତ ହେବ, ଏବଂ ସାର୍ବଜନୀନ ପୃଷ୍ଠଟି ନିମ୍ନଲିଖିତ ମଡ୍ୟୁଲ୍ ଅନୁଯାୟୀ ରହିବ।

ପ୍ରତି-ସ୍ତର ଆବଶ୍ୟକ ଅନୁସାରେ ଉନ୍ମୁକ୍ତ: ନେଟୱର୍କ (TCP/UDP/UDS), ଫାଇଲ୍, DNS, TLS, HTTP client, ସିଗ୍ନାଲ୍, ଟାଇମର୍, କ୍ରସ୍-କୋର scheduling ଓ channel। କୌଣସି ଗ୍ଲୋବାଲ୍ work-stealing ନାହିଁ, କୌଣସି କ୍ରସ୍-କୋର shared state ନାହିଁ; ପ୍ରତ୍ୟେକ କୋର ନିଜର driver, buffer pool ଓ task queue ରଖେ, କ୍ରସ୍-କୋର କେବଳ message ଓ wakeup ମାଧ୍ୟମରେ ସହଯୋଗ କରେ।

## ମୂଳ ସ୍ୱଭାବ

- ଏକ ନିର୍ଭରତା: ଆପ୍ଲିକେସନ୍ କେବଳ `use hio::...` ଲେଖେ, ବ୍ୟାକେଣ୍ଡ ଓ ଡୋମେନ୍ ପ୍ୟାକେଜ ଫିଚର୍ ଦ୍ୱାରା ସ୍ଥିରକାଳୀନ ସମ୍ବନ୍ଧୀୟ ହୁଏ, ପ୍ଲାଟଫରମ୍ ଚୟନ ପ୍ରତ୍ୟେକ କଲ୍‌କୁ ପଡ଼େନାହିଁ।
- ପ୍ରତି-କୋର ଏକାଧିକାର: ଗୋଟିଏ `Runtime` ଗୋଟିଏ କୋର ଚଳାଏ, task-କୁ `Send` ଦରକାର ନାହିଁ, driver, buffer pool ଓ queue କୌଣସି ଥ୍ରେଡ୍ ଦେଇ ଯାଏ ନାହିଁ।
- ସ୍ଥିର ପ୍ଲାଟଫର୍ମ ଆଲିଆସ୍: `PlatPlatform`, `PlatDriver` ଏବଂ `PlatTopo` କମ୍ପାଇଲ୍-ସମୟରେ ଲକ୍ଷ୍ୟ ସିଷ୍ଟମ୍ ସହିତ ବାନ୍ଧନୀ ହୋଇଥାଏ, ବ୍ୟବସାୟିକ କୋଡ୍ ଏହା ଅନୁସାରେ ମୋନୋମର୍ଫାଇଜ୍ ହୁଏ; `PlatWake` ହେଉଛି `local_wake` ଫେରାଇଥିବା ଉଥାପନ ହ୍ୟାଣ୍ଡେଲ୍।
- ହାର୍ଡୱେର ଟିୟର: `RuntimeBuilder` preset ଓ hardware probing ଅନୁସାରେ ring depth, wait mode ଓ blocking pool cap ନିର୍ଣ୍ଣୟ କରେ, `Runtime::profile` ବାସ୍ତବିକ ପ୍ରଭାବିତ ମୂଲ୍ୟ ରିପୋର୍ଟ କରେ।
- ଦ୍ୱି-ମୋଡ୍ ଇଣ୍ଟ୍ରି: `Runtime::block_on` ହାତରେ ଚାଳନା, `#[hio::main]` ଓ `#[hio::test]` କମ୍ପାଇଲ୍-ସମୟରେ ସିଙ୍ଗଲ୍-କୋର କିମ୍ବା ସମମିତ ବହୁ-କୋର ଇଣ୍ଟ୍ରି ସମ୍ବନ୍ଧୀୟ କରେ।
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
- `spawn` / `spawn_in`: `!Send` କାର୍ଯ୍ୟଗୁଡ଼ିକୁ ସ୍ଥାନୀୟ କୋରର ସ୍କେଡ୍ୟୁଲିଂ ଗ୍ରୁପ୍ ରେ ପ୍ରବେଶ କରାନ୍ତୁ, ଏବଂ ଅପେକ୍ଷା କରାଯାଇପାରୁଥିବା `JoinHandle` ଫେରାନ୍ତୁ; ସ୍କେଡ୍ୟୁଲିଂ ଗ୍ରୁପ୍ ଏବଂ ସେୟାର୍ ଟ୍ୟୁନିଂ ଉପକରଣଗୁଡ଼ିକୁ `hio::rt::tuning` ରୁ ନିଆଯାଏ।
- `spawn_blocking`: blocking closure-କୁ ଏହି କୋରର lazy-start worker thread pool-ରେ ଦେଏ।
- `set_group_share` / `group_share`: scheduling groupର fair share ସଂଶୋଧନ କରେ।
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: ଏହି କୋରର driver, capability, ଟିୟର ଓ wakeup handle ପଢ଼େ।
- `current_driver` / `try_current_driver`: runtime ଭିତରେ ବର୍ତ୍ତମାନ କୋରର driver ନେ।

### ଫିକ୍ସଡ୍ ବଫର୍

`hio::fs` ବ୍ୟାକଏଣ୍ଡ୍ ଦ୍ୱାରା ପୂର୍ବରୁ କାର୍ଯ୍ୟକାରୀ କରାଯାଇଥିବା ପଞ୍ଜୀକୃତ ବଫର୍ ପଢ଼ା/ଲେଖା ପ୍ରକାଶ କରେ, କଲର୍ଙ୍କୁ `io_uring` ପ୍ରକାରର ନାମ ଦେବାର ଆବଶ୍ୟକ ନାହିଁ:

- `fixed_buf`: ବର୍ତ୍ତମାନର ଡ୍ରାଇଭର୍ ସ୍ଥିର ଭାବରେ ପଞ୍ଜୀକୃତ ବଫର୍ ବ୍ୟବହାର କରୁଛି କି ନାହିଁ; `epoll`, `kqueue` ଏବଂ IOCP `false` ଫେରାନ୍ତି, ବେୟର୍-ମେଟାଲ୍ ଏହି ଫେସାଡ୍ ଗୁଚ୍ଛ ପ୍ରଦାନ କରେ ନାହିଁ।
- `register_buf_li` / `unregister_buf_li`: ଏକ ଅବିରତ ମେମୋରୀ ଅଂଶକୁ ସ୍ଥିର ବଫର୍ ଭାବରେ ପଞ୍ଜୀକରଣ କରନ୍ତୁ; ପଞ୍ଜୀକରଣ ସମୟରେ ଏହି ମେମୋରୀ ମୁକ୍ତ କିମ୍ବା ପୁନଃବଣ୍ଟନ କରାଯିବା ଉଚିତ୍ ନୁହେଁ।

ପଞ୍ଜୀକରଣ ପରେ, ସାଧାରଣ `read_at` / `write_at` ଯେତେବେଳେ ସମ୍ପୂର୍ଣ୍ଣ ବଫର୍ କୌଣସି ଗୋଟିଏ ପଞ୍ଜୀକୃତ ସ୍ଲଟ୍ ଭିତରେ ରହେ, ସ୍ୱୟଂଚାଳିତ ଭାବରେ `READ_FIXED` / `WRITE_FIXED` କୁ ବଦଳିଯିବ; ବାହାରେ ରହୁଥିବା ବଫର୍ଗୁଡ଼ିକ ସାଧାରଣ ପଥ ଦେଇ ଚାଲୁ ରହିବ। ଫିକ୍ସଡ୍ ଟ୍ରାନ୍ସଫର୍ ତଥାପି ବଫର୍ ମାଲିକାନା ବହନ କରେ, ଏବଂ future କ୍ୟାନସେଲ୍ ହେଲେ ଡ୍ରାଇଭର୍ ସମ୍ପୂର୍ଣ୍ଣ ହେବା ପର୍ଯ୍ୟନ୍ତ ବଫର୍କୁ ସଂରକ୍ଷିତ ରଖେ, ତେଣୁ ଅତିରିକ୍ତ ରୋ ପଏଣ୍ଟର୍ ଇଣ୍ଟରଫେସ୍ ଆବଶ୍ୟକ ନାହିଁ। ପଞ୍ଜୀକରଣ ବିଫଳ ହେବାର ସାଧାରଣ କାରଣ ହେଉଛି kernelର locked-memory ସୀମା; ଏହି ସମୟରେ `fixed_buf` ତଥାପି `true` ରହେ, ତେଣୁ କଲର୍ `register_buf_li`ର ପ୍ରତ୍ୟାବର୍ତ୍ତନ ମୂଲ୍ୟ ଅନୁସାରେ ପଞ୍ଜୀକରଣ ଜାରି ରଖିବା କି ନାହିଁ ନିର୍ଣ୍ଣୟ କରିବ। `unregister_buf_li` ହେଉଛି `unsafe`: ସମସ୍ତ ଫିକ୍ସଡ୍ ଟ୍ରାନ୍ସଫର୍ ସମ୍ପୂର୍ଣ୍ଣ ହେବା ପରେ ହିଁ ପଞ୍ଜୀକରଣ ହଟାଇବା ଆବଶ୍ୟକ।

### ବହୁ-କୋର ଓ macro ଏଣ୍ଟ୍ରି

`run_each` ପ୍ରତ୍ୟେକ core ପାଇଁ pinned `Runtime` ତିଆରି, ସମାନ closure ଉପରେ symmetric ଭାବେ ଚଳାଏ, ଶେଷରେ core କ୍ରମ ଅନୁସାରେ ଫଳ ସଂଗ୍ରହ କରେ।

```rust
use hio_trait::Placement;

// 4 ଟି core ନିଜର index ଫେରାଏ।
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` ଓ `#[hio::test]` [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) ଦ୍ୱାରା `macro` ଫିଚର୍ ଅଧୀନରେ ପୁନଃ-ନିର୍ଗତ ହୁଏ। ମୌଳିକ `mode = "master"`; `mode = "each"` ହେଲେ ପ୍ରତ୍ୟେକ କୋର ନିଜର ଏକ ନମୁନା ଚାଳନା କରେ, 0 ନମ୍ବର କୋରର ମୂଲ୍ୟ ପ୍ରତ୍ୟାହ୍ୱନ କରେ।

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

### ମଡ୍ୟୁଲ୍ ପୁନଃ-ଏକ୍ସପୋର୍ଟ

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ଓ `hio::tty` ବୂଣ୍ତୁ ଅନୁଯାୟୀ ଉପଯୁକ୍ତ crate ର ଟାଇପ୍ ପ୍ରଦାନ କରେ। `hio::rt` `Runtime`, `CoreCtx`, `run_each` ଓ ସ୍ଥିର ପ୍ଲାଟଫର୍ମ ଆଲିଅସ୍ ପ୍ରଦାନ କରେ, ଏହାର `tuning` ଉପ-ମଡ୍ୟୁଲ୍ ସ୍କେଡ୍ୟୁଲିଂ ଗ୍ରୁପ୍, ପ୍ରିଏମ୍ପ୍ସନ ଓ କୋର୍ ସ୍ଥିତି ଟ୍ୟୁନିଂ ପ୍ରଦାନ କରେ; `hio::r#trait` `DriverCfg`, `PollMode` ଓ `SetupTier` ପରି ବ୍ୟାକେଣ୍ଡ କନ୍ଟ୍ରାକ୍ଟ ପ୍ରଦାନ କରେ। `hio::time` `sleep`, `timeout` ଓ `interval` ପ୍ରଦାନ କରେ; `hio::topo` ଟପୋଲୋଜି ଧ୍ୟାନ, ଉପଲବ୍ଧ କୋର୍ ତାଲିକା ଓ କୋର୍ ବାଣ୍ଡିଂ ପ୍ରଦାନ କରେ। `hio::tcp` ଅଧିକରେ `listen`, `listen_reused`, `connect` ଓ `connect_host` ପ୍ରଦାନ କରେ; `hio::idle` `idle-poll` ବୂଣ୍ତୁରେ `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` ଓ `idle_set_on` ପ୍ରଦାନ କରେ; `hio::dns` `tcp` ବୂଣ୍ତୁରେ `connect_happy` ଓ `connect_happy_with` ପୁନଃ-ଏକ୍ସପୋର୍ଟ କରେ; `hio::tls` `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` ଓ `ktls_compiled` ପୁନଃ-ଏକ୍ସପୋର୍ଟ କରେ।

## feature gating

| feature       | ସହ-ଉନ୍ମୁକ୍ତ                        | ନୂଆ ସମ୍ବଳ                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| ମୂଳଭୂତ       | `macro`                         | `Runtime`, ପ୍ଲାଟଫର୍ମ ଆଲିଅସ୍ ଓ macro ଏଣ୍ଟ୍ରି                          |
| `macro`    | ନାହିଁ                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | ନାହିଁ                              | `hio::sync` ସିଙ୍ଗଲ୍-କୋର ସିଙ୍କ୍ରୋନସ୍ ପ୍ରମିତିଭ                             |
| `mesh`     | ନାହିଁ                              | `hio::mesh` ଅନ୍ୟ-କୋର ସଂଯୋଜନ                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` ଅବରୋଧକ ଓ ଅସିଙ୍କ୍ରୋନସ୍ ଚ୍ୟାନେଲ୍                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | ବ୍ୟାକେଣ୍ଡ `net`                      | `hio::net` ସକେଟ୍ ମୂଳସ୍ଥାନ                                |
| `tcp`      | `net`                           | `hio::tcp` TCP ପ୍ରବାହ ଓ ଲିଷ୍ଟନ୍                              |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` ଉଚ୍ଚ ଘନତ୍ୱ ଇଡିଲ୍ TCP ବ୍ୟାଚ୍ ଲିସେନ୍ (ଶୂନ ନର୍ମାଲ୍ ହୋଟ୍-ପାଥ୍ ଓଭରହେଡ୍) |
| `udp`      | `net`                           | `hio::udp` ଡାଟାଗ୍ରାମ ଓ ବ୍ୟାଚ୍ ପଠା/ଅଭିଜ୍ଞା                          |
| `uds`      | `net`                           | `hio::uds` Unix ଡୋମେନ୍ ସକେଟ୍                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` ରିଜୋଲ୍ଭର                                    |
| `fs`       | ବ୍ୟାକେଣ୍ଡ `fs`                       | `hio::fs` ଅସିଙ୍କ୍ରୋନସ୍ ଫାଇଲ୍                                   |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS ସ୍ଟ୍ରିମ୍                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP କ୍ଲାଏଣ୍ଟ୍                               |
| `req-json` | `req`                           | JSON request body                                          |
| `signal`   | `hio_signal`, ବ୍ୟାକେଣ୍ଡ `signal`     | `hio::signal` ସିଗ୍ନାଲ୍ ସ୍ଟ୍ରିମ୍                                 |
| `shm`      | `chan`                          | `hio::shm` ସେୟାରଡ୍ ମେମୋରି                                  |
| `watch`    | ବ୍ୟାକେଣ୍ଡ `watch`                    | `hio::watch` ଡିରେକ୍ଟୋରୀ ଓ ମାଉଣ୍ଟ ନିରୀକ୍ଷଣ                          |
| `proc`     | ବ୍ୟାକେଣ୍ଡ `proc`                     | `hio::proc` ସବ-ପ୍ରୋସେସ୍                                   |
| `tty`      | ବ୍ୟାକେଣ୍ଡ `tty`                      | `hio::tty` ଟର୍ମିନାଲ୍ ତଥ୍ୟ                                  |
| `ext`      | `fs`, `net` extension                | extended file ଓ socket option                                 |
| `pass`     | `uds`                           | Unix ଡୋମେନ୍ ଡେସ୍କ୍ରିପ୍ଟର ପରିବହନ                                    |
| `bare`     | `hio_bare`                      | ବେଅର-ମେଟାଲ୍ ବ୍ୟାକେଣ୍ଡ                                             |
| `full`     | ସବୁ                            | ସମ୍ପୂର୍ଣ୍ଣ assembly                                             |

`target_os = "none"` କେବଳ `bare`, `net`, `fs` ଓ `watch` slice ଅନୁମତି ଦିଏ: host-ବିଶେଷ `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` ଓ `mock` bare-metal-ରେ ଅଧିକ୍ୟ, ଉନ୍ମୁକ୍ତ କଲେ `compile_error!` ସ୍ପଷ୍ଟ diagnostic ଦିଏ।
