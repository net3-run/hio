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

### ସିଗ୍ନାଲ୍ ଏବଂ Ctrl+C

`hio::signal` ସିଗ୍ନାଲ୍ ଧାରା, ଏକ-ବାର ଅପେକ୍ଷା, ରିଲୋଡ୍ ଓ ଶଟ୍‌ଡାଉନ୍ ଲାଚ୍, ଏବଂ ବର୍ତ୍ତମାନର ରନ୍‌ଟାଇମ୍‌ରେ ଅନ୍ତର୍ନିହିତ ଭାବେ ବାଇଣ୍ଡ୍ ହୋଇଥିବା Ctrl+C ଏଣ୍ଟ୍ରି ପଏଣ୍ଟକୁ ଉପଲବ୍ଧ କରାଏ। `ShutdownFlag` Ctrl+Cକୁ (ଏହା ସହ `watch_ctrl_c_shutdown`ରେ Unix ର `SIGTERM` ମଧ୍ୟ ଅନ୍ତର୍ଭୁକ୍ତ) କୋର୍‌ଗୁଡ଼ିକ ମଧ୍ୟରେ ସେୟାର୍ କରିହୁଏ ଲାଚ୍‌ରେ ରେକର୍ଡ କରେ; ଅପେକ୍ଷା କରିହେବ ନଥିବା ଫ୍ରେମ୍ ଲୁପ୍‌ଗୁଡ଼ିକୁ କେବଳ ପ୍ରତ୍ୟେକ ଫ୍ରେମ୍ ମଧ୍ୟରେ `hit`କୁ ପୋଲ୍ କରିବା ଯଥେଷ୍ଟ।

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // ରନ୍‌ଟାଇମ୍ ବାହାରେ କଲ୍ କଲେ ତ୍ରୁଟି ଫେରାଏ; ଆଉ falseରେ ସଂକୋଚିତ କରାଯାଏ ନାହିଁ।
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // ଟର୍ମିନାଲ୍ ପୁନରୁଦ୍ଧାର କରି, ସାରାଂଶ ପ୍ରିଣ୍ଟ କରି, ତା’ପରେ ବାହାରିଯାଏ।
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: ଲାଚ୍ ସୃଷ୍ଟି, ପୋଲିଂ, ସିଗ୍ନାଲ୍ ପ୍ରକାର ପଢ଼ିବା, ହସ୍ତଚାଳିତ ଭାବେ ସେଟ୍ କରିବା ଓ ରିସେଟ୍ କରିବା।
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: ବର୍ତ୍ତମାନର ରନ୍‌ଟାଇମ୍‌ରେ ଯଥାକ୍ରମେ Ctrl+C ଓ ଶଟ୍‌ଡାଉନ୍ ସିଗ୍ନାଲ୍‌କୁ ଲିସେନ୍ କରି, ପହଞ୍ଚାଯାଇଥିବା ସିଗ୍ନାଲ୍‌କୁ ପୂର୍ବରୁ ଥିବା ଲାଚ୍‌ରେ ରେକର୍ଡ କରି ପଛପଟର `SignalWatch` ଫେରାଏ; ରନ୍‌ଟାଇମ୍ ବାହାରେ କଲ୍ କଲେ ତ୍ରୁଟି ଫେରାଏ।
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: ପ୍ରଥମ ଡିଲିଭରି ସମୟରେ ଥରେ କଲ୍‌ବ୍ୟାକ୍ କାର୍ଯ୍ୟ କରାଏ; ଟାସ୍କ୍‌ଟି ଏବେ ମଧ୍ୟ ବର୍ତ୍ତମାନର ରନ୍‌ଟାଇମ୍‌ର ଅଧୀନରେ ରହେ।

`SignalWatch`କୁ ଡିସ୍କାର୍ଡ କଲେ କେବଳ ହ୍ୟାଣ୍ଡଲ୍‌ଟି ଅନ୍‌ରେଜିଷ୍ଟର୍ ହୁଏ; ଲିସେନିଂ ଟାସ୍କ୍‌ଟି ରନ୍‌ଟାଇମ୍ ସହିତ ଜୀବିତ ରହେ। ବାତିଲ କରିବାକୁ ହେଲେ ଏହାର `abort`କୁ କଲ୍ କରନ୍ତୁ।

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

### HTTP ସର୍ଭର

`srv` ଫିଚର୍ ସକ୍ରିୟ କଲେ, `hio::srv` `hio_srv`କୁ ବର୍ତ୍ତମାନର ପ୍ଲାଟଫର୍ମ ଡ୍ରାଇଭର୍‌ ସହିତ ସ୍ଥିର ଭାବେ ବାଇଣ୍ଡ୍ କରେ ଏବଂ ବର୍ତ୍ତମାନର ରନ୍‌ଟାଇମ୍‌କୁ ଅନ୍ତର୍ନିହିତ ଭାବେ ନେଉଥିବା `Server::bind` ଓ `with_ctrl_c` ଯୋଗାଏ:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // ଲିସେନିଂ ଠିକଣାଟି ରନ୍‌ଟାଇମ୍ କୋର୍‌ରେ ବାଇଣ୍ଡ୍ ହୁଏ ଏବଂ ସାଙ୍ଗରେ Ctrl+C ଲାଚ୍ ମଧ୍ୟ ଇନ୍‌ଷ୍ଟଲ୍ ହୁଏ।
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: ବର୍ତ୍ତମାନର ରନ୍‌ଟାଇମ୍ କୋର୍, ସ୍ପଷ୍ଟ ନେଟୱର୍କ କୋର୍ କିମ୍ବା ପୂର୍ବରୁ ଲିସେନ୍ କରାଯାଇଥିବା ସକେଟ୍‌କୁ ବାଇଣ୍ଡ୍ କରେ।
- `with_ctrl_c`: କେବଳ `serve` ଦ୍ୱାରା ଥରେ ସକ୍ରିୟ ହେଉଥିବା Ctrl+C / `SIGTERM` ଲିସେନିଂ ଇନ୍‌ଷ୍ଟଲ୍ କରେ; ଏହା `ShutdownFlag::new()`କୁ ପାସ୍ କରିବା ସହ ସମତୁଲ୍ୟ।
- `as_inner` / `into_inner`: ଡ୍ରାଇଭର୍ ପାରାମିଟର୍ ସ୍ପଷ୍ଟ ଭାବେ ଥିବା `hio_srv::Server`କୁ ପୁନରୁଦ୍ଧାର କରେ।
- `with_tls` ଏବଂ `serve_h3`କୁ ଯଥାକ୍ରମେ `srv-tls` ଓ `srv-h3` ଫିଚର୍ ଦ୍ୱାରା ଆଣାଯାଏ।

### ହାର୍ଡୱେର ଟିୟର

`ProfilePreset` ରେ `Balanced`, `Latency`, `Throughput` ଓ `LowMemory` ଅଛି। `Runtime::profile` driver ଦ୍ୱାରା ବାସ୍ତବିକ ଗ୍ରହଣ କରା ring depth, `poll_mode`, `napi`, `page_byte` ଇତ୍ୟାଦି ଫେରାଏ; kernel ଦ୍ୱାରା ଅସ୍ୱୀକୃତ request fallback ମୂଲ୍ୟ ଭାବେ ଦେଖାଏ, request-କୃତ ମୂଲ୍ୟକୁ ସତ୍ୟ ଭାବେ ଲେଖେ ନାହିଁ।

### ମଡ୍ୟୁଲ୍ ପୁନଃ-ଏକ୍ସପୋର୍ଟ

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ଏବଂ `hio::tty` ଫିଚର ଅନୁଯାୟୀ ଅନୁରୂପ crate ର ଟାଇପ୍ ପ୍ରଦର୍ଶନ କରେ। `hio::rt` ରେ `Runtime`, `CoreCtx`, `run_each` ଏବଂ ସ୍ଥିର ପ୍ଲାଟଫର୍ମ ଆଲିଆସ୍ (ଯେଉଁଥିରେ `PlatWake` ଅନ୍ତର୍ଭୁକ୍ତ) ପ୍ରଦାନ କରାଯାଏ, ଏହାର `tuning` ଉପମଡ୍ୟୁଲ୍ ସ୍କେଜୁଲିଂ ଗ୍ରୁପ୍, ପ୍ରିଆମ୍ପ୍ଟେସନ ଏବଂ କର୍ଣ୍ଣ ସ୍ଥିତି ଟ୍ୟୁନିଂ ପ୍ରଦର୍ଶନ କରେ; `hio::r#trait` ରେ `DriverCfg`, `PollMode` ଏବଂ `SetupTier` ଇତ୍ୟାଦି ବ୍ୟାକ୍ଏଣ୍ଡ କୋନ୍ଟ୍ରାକ୍ଟ ପ୍ରଦାନ କରାଯାଏ। `hio::time` ରେ `sleep`, `timeout`, `interval`, `TimerSlot` ଏବଂ ୱାଲ୍-କ୍ଲକ୍ ପଢ଼ିବା ପ୍ରଦାନ କରାଯାଏ; `hio::slab` ରେ ଅଭିନ୍ନ ଲିଙ୍କଡ୍ ଲିଷ୍ଟ, `WakerSlot`, `WeakHookList` ଏବଂ ପରେ-କ୍ୟୁ ପୁନର୍ଦ୍ଦ୍ରୁତ୍ତେଜନ କରାଯାଏ; `hio::buf` ରେ `ManagedBuf` ଏବଂ ପୁଲ୍ଡ କପି ପ୍ରମିଟିଭ୍ ପୁନର୍ଦ୍ଦ୍ରୁତ୍ତେଜନ କରାଯାଏ; `hio::sync` ରେ `watch` ବ୍ରୋଡ୍‌କାଷ୍ଟ ଚ୍ୟାନେଲ୍ ଅନ୍ତର୍ଭୁକ୍ତ; `hio::topo` ରେ ଟପୋଲୋଜି ଡିଟେକ୍ସନ, ଉପଲବ୍ଧ କର୍ଣ୍ଣ ତାଲିକା ଏବଂ କର୍ଣ୍ଣ ବାଇଣ୍ଡିଂ ପ୍ରଦାନ କରାଯାଏ। `hio::tcp` ରେ ଅତିରିକ୍ତ ଭାବେ `listen`, `listen_reused`, `connect` ଏବଂ `connect_host` ପ୍ରଦାନ କରାଯାଏ; `hio::idle` `idle` ଫିଚର ଅଧୀନରେ `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` ଏବଂ `idle_set_on` ପ୍ରଦାନ କରେ; `hio::dns` `tcp` ଫିଚର ଅଧୀନରେ `connect_happy` ଏବଂ `connect_happy_with` ପୁନର୍ଦ୍ଦ୍ରୁତ୍ତେଜନ କରେ; `hio::tls` ରେ `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` ଏବଂ `ktls_compiled` ପୁନର୍ଦ୍ଦ୍ରୁତ୍ତେଜନ କରାଯାଏ; `hio::cert` `cert` ଫିଚର ଅଧୀନରେ `hio_cert` ଏବଂ `hio_cert_trait` ଏକତ୍ର ପୁନର୍ଦ୍ଦ୍ରୁତ୍ତେଜନ କରେ; `hio::signal` ରେ ଅତିରିକ୍ତ ଭାବେ `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` ଏବଂ `watch_ctrl_c*` ପ୍ରଦାନ କରାଯାଏ। ଥ୍ରେଡ୍ କଣ୍ଟେକ୍ସଟ୍ ଆକ୍ସେସର ଏବଂ ୱେକ୍-ଆଫଟର ହୁକ୍ କ୍ରେଟ୍ ଧ୍ରୁବରୁ ଏକତ୍ର ପ୍ରାପ୍ତ ହୁଏ: `current_driver`, `current_net_core`, `current_resolver` (ଏବଂ ଏହାର `try_` ରୂପ) ଏବଂ `register_wake_hook` / `unregister_wake_hook`।

## feature gating

| feature       | ସହ-ଉନ୍ମୁକ୍ତ                        | ନୂଆ ସମ୍ବଳ                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| ଡିଫଲ୍ଟ       | `macro`、`epoll`、`uring`       | `Runtime`、ପ୍ଲାଟଫର୍ମ ଆଲିଆସ୍、ମ୍ୟାକ୍ରୋ ଏଣ୍ଟ୍ରି ଏବଂ ଡିଫଲ୍ଟ ଇଭେଣ୍ଟ ଲୁପ୍            |
| `macro`    | ନାହିଁ                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | ନାହିଁ                              | `hio::sync` ସିଙ୍ଗଲ୍-କୋର ସିଙ୍କ୍ରୋନସ୍ ପ୍ରମିତିଭ                             |
| `mesh`     | ନାହିଁ                              | `hio::mesh` ଅନ୍ୟ-କୋର ସଂଯୋଜନ                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` ଅବରୋଧକ ଓ ଅସିଙ୍କ୍ରୋନସ୍ ଚ୍ୟାନେଲ୍                           |
| `net`      | ବ୍ୟାକେଣ୍ଡ `net`                      | `hio::net` ସକେଟ୍ ମୂଳସ୍ଥାନ                                |
| `tcp`      | `net`                           | `hio::tcp` TCP ପ୍ରବାହ ଓ ଲିଷ୍ଟନ୍                              |
| `idle`    | `tcp`、`hio_tcp/idle`           | `hio::idle` ଉଚ୍ଚ-ଘନତା ଇଡଲ୍ TCP ବ୍ୟାଚ୍ ଲିସେନିଂ (ସାଧାରଣ ହଟ୍ ପାଥ୍‌ରେ କୌଣସି ଓଭରହେଡ୍ ନାହିଁ) |
| `udp`      | `net`                           | `hio::udp` ଡାଟାଗ୍ରାମ ଓ ବ୍ୟାଚ୍ ପଠା/ଅଭିଜ୍ଞା                          |
| `uds`      | `net`                           | `hio::uds` Unix ଡୋମେନ୍ ସକେଟ୍                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` ରିଜୋଲ୍ଭର                                    |
| `fs`       | ବ୍ୟାକେଣ୍ଡ `fs`                       | `hio::fs` ଅସିଙ୍କ୍ରୋନସ୍ ଫାଇଲ୍                                   |
| `tls`      | `hio_tls`、`hio_req?/tls`       | `hio::tls` ୟୁଜର୍-ସ୍ପେସ୍ TLS ଷ୍ଟ୍ରିମ୍                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert` ଏକ-କର୍ଣ୍ଣ ଡାଇନାମିକ୍ ସର୍ଟିଫିକେଟ୍ କେଶ୍ ଏବଂ ଲୋଡିଂ କୋନ୍ଟ୍ରାକ୍ଟ               |
| `ktls`     | `tls`、`hio_tls/ktls`、`hio_linux/ktls` | ହ୍ୟାଣ୍ଡଶେକ୍ ପରେ ବୈକଳ୍ପିକ କର୍ଣ୍ଣେଲ୍ TLS ଅନ୍‌ଲୋଡ୍                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP କ୍ଲାଏଣ୍ଟ୍                               |
| `req-json` | `req`                           | JSON request body                                          |
| `srv`      | `hio_srv`、`tcp`、`signal` | `hio::srv` HTTP ସର୍ଭର                              |
| `srv-mw`   | `srv`                          | `hio::srv` ସାଧାରଣ HTTP ମିଡଲ୍‌ୱେୟାର୍                          |
| `srv-tls`  | `srv`、`tls`                   | ସର୍ଭର-ପାର୍ଶ୍ୱ TLS ହ୍ୟାଣ୍ଡଶେକ୍                                      |
| `srv-h2`   | `srv`                           | HTTP/2 ସର୍ଭର                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 ସର୍ଭର                                        |
| `srv-cert` | `srv-tls`, `cert`              | SNI ଅନୁଯାୟୀ ଡାଇନାମିକ୍ ସର୍ଟିଫିକେଟ୍ ରିଜୋଲ୍ୟୁସନ୍ ଥିବା TLS ସର୍ଭର୍                      |
| `signal`   | `hio_signal`, ବ୍ୟାକେଣ୍ଡ `signal`     | `hio::signal` ସିଗ୍ନାଲ୍ ସ୍ଟ୍ରିମ୍                                 |
| `shm`      | `hio_queue`                     | `hio::shm` ସେୟାର୍ଡ ମେମୋରୀ                                  |
| `watch`    | ବ୍ୟାକେଣ୍ଡ `watch`                    | `hio::watch` ଡିରେକ୍ଟୋରୀ ଓ ମାଉଣ୍ଟ ନିରୀକ୍ଷଣ                          |
| `proc`     | ବ୍ୟାକେଣ୍ଡ `proc`                     | `hio::proc` ସବ-ପ୍ରୋସେସ୍                                   |
| `tty`      | ବ୍ୟାକେଣ୍ଡ `tty`                      | `hio::tty` ଟର୍ମିନାଲ୍ ତଥ୍ୟ                                  |
| `ext`      | `hio_fs`                       | `hio_fs::ext` ଫାଇଲ୍ ସିଷ୍ଟମ୍ ଏକ୍ସଟେନ୍ସନ୍ କନଭିନିଏନ୍ସ ଫଙ୍କସନ୍                    |
| `bare`     | `hio_bare`                      | ବେଅର-ମେଟାଲ୍ ବ୍ୟାକେଣ୍ଡ                                             |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | `srv-h2`/`srv-h3`/`srv-cert` ସହିତ, `mock` ଏବଂ `bare` ବିହୀନ |

`target_os = "none"` ରେ `bare`、`net`、`fs`、`watch`、`proc`、`tty` ଓ `shm` ସ୍ଲାଇସ୍‌ଗୁଡ଼ିକ କମ୍ପାଇଲ୍ କରାଯାଇପାରେ; ହୋଷ୍ଟ-ନିର୍ଦ୍ଦିଷ୍ଟ `Runtime`, ଏବଂ `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` ଭଳି ହୋଷ୍ଟ-ସ୍ତରୀୟ ଅଂଗଗୁଡ଼ିକ ଅଲଭ୍ୟ ନୁହେଁ, ସକ୍ରିୟ କଲେ କମ୍ପାଇଲ୍ ହେବ ନାହିଁ (`unresolved import` କିମ୍ବା `std` ଅଭାବ)।
