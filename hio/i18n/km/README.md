# hio

មេហ្វាសុីន runtime អាស៊ីនគី មួយក្នុងមួយស្ទើរ។ កម្មវិធីសម្រេចពឹងប៉ាន់គេទើប crate នេះមួយប៉ុណាស់ ខាងក្រោយ platform ត្រូវបានជ្រើសរើស statik ពេល compile៖ Linux ប្រើ io_uring ឬ epoll, macOS ប្រើ kqueue, Windows ប្រើ IOCP, bare-metal ប្រើ completion ring ដែល board ផ្ដល់។

តួស្ទីត foreach ត្រូវបានបើកតាមតម្រូវការ៖ បណ្ដាញ (TCP/UDP/UDS), ឯកសារ, DNS, TLS, HTTP ក្នុងភ្នែកអតិថិបរិបទ, ឈុច, កាលវេលា, ការគ្រប់គ្រងឆ្លងស្ទើរ និង channel។ គ្មាន global work stealing ក៏គ្មាន cross-core shared state ទេ៖ ស្ទើរ foreach មាន driver, buffer pool និង task queue របស់ខ្លួន ការធ្វើការរួមឆ្លងស្ទើរត្រឹមតែតាមរយៈ message និង wake-up ប៉ុណា។

## លក្ខណៈសំខាន់

- មួយ dependency ប៉ុណា្ម៖ កម្មវិធីសរសេរតែ `use hio::...`, backend និង domain package ត្រូវបានដំឡើង statik តាម feature, ជម្រើស platform មិនធ្លាក់ទៅ call foreach ទេ។
- ស្ទើរ foreach ឯកជន៖ `Runtime` មួយ ដំណើរការស្ទើរមួយ, task មិនតម្រូវ `Send`, driver, buffer pool និង queue មិនឆ្លង thread ទេ។
- platform alias statik៖ `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` ត្រូវបានចាប់ភ្ជាប់ statik ទៅ target system ពេល compile, business code monomorphize តាមនោះ។
- កម្រិត hardware៖ `RuntimeBuilder` ឈានដល់ ring depth, wait mode និង blocking pool ceiling តាម preset និង hardware probing, `Runtime::profile` រាយការណ៍តម្លៃដែលមានប្រសិទ្ធភាពជាក់ស្ដែង។
- ច្រឺមចូលពីរ mode៖ `Runtime::block_on` ដំណើរការដៃ, `#[hio::main]` និង `#[hio::test]` ដំឡើងច្រឺមចូល single-core ឬ symmetric multi-core ពេល compile។
- feature orthogonals៖ បណ្ដាញ, ឯកសារ, DNS, TLS, HTTP, ឈុច, channel, cross-core mesh foreach មាន gate ផ្នែកខ្លួន, តួស្ទីតដែលមិនបានបើកមិនចូល dependency graph ទេ។
- facade bare-metal៖ ក្រោម `target_os = "none"` ប្រើ `#![no_std]` + `alloc` compile, រក្សា domain types, យក `Runtime` របស់ host ចេញ។

## ការប្រើ និង interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // ដំឡើង single-core runtime, event loop ចាប់ភ្ជាប់ thread បច្បប្បបន្ន។
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // task មិនតម្រូវ Send, អាច capture Rc និង RefCell ជា single-thread state បាន។
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Single-core runtime

`Runtime::new` ដំឡើងដោយ config លេខមូល, តម្រូវការបញ្ជាក់ backend, profile ឬ pin CPU ប្រើ `RuntimeBuilder`。

- `RuntimeBuilder::new`៖ លេខមូល `Backend::Auto`, `ProfilePreset::Balanced`, មិន pin CPU។
- `backend`៖ `Auto`, `IoUring`, `Epoll`, `Kqueue` និង `Iocp`៖ បញ្ជាក់ event loop ដែល platform បច្បប្បបន្នមិន support, `build` ត្រឡប់ `Unsupported`។
- `preset` / `profile`៖ ជ្រើសរើស profile, ឬដំឡើង `HardwareProfile` ដែលបាន derive ដោយផ្ទាល់។
- `pin_cpu` / `pin_li` / `numa_local`៖ ចាប់ភ្ជាប់ logical core មួយ, ក្រុម core មួយ ឬ NUMA node ដែលជិត។
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`៖ timer wheel tick និង ring geometry។
- `build`៖ បង្កើត `Runtime`៖ polling ឬ registration ដែល kernel បដិសេធ ត្រូវបាន fallback, ហើយ `profile` រាយការណ៍តាមពិត។

`Runtime` ផ្ដល់៖

- `block_on`៖ ដំណើរការ future មួយលើ thread បច្បប្បបន្ន, អំឡុងពេលនោះ ដំឡើង active driver context។
- `spawn` / `spawn_in`៖ ដាក់ task `!Send` ចូល scheduling group របស់ស្ទើរបច្បប្បបន្ន, ត្រឡប់ `JoinHandle` ដែលអាច await បាន។
- `spawn_blocking`៖ ប្រគាម blocking closure ទៅ worker thread pool ដែល lazy-start របស់ស្ទើរបច្បប្បបន្ន។
- `set_group_share` / `group_share`៖ កែសម្រួល fairness share របស់ scheduling group។
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`៖ អាន driver, capability, profile និង wake handle របស់ស្ទើរបច្បប្បបន្ន។
- `current_driver` / `try_current_driver`៖ ទាញយក driver របស់ស្ទើរបច្បប្បបន្ននៅក្នុង runtime។

### ច្រើនស្ទើរ និង macro ច្រឺមចូល

`run_each` បង្កើត `Runtime` ដែល pin សម្រាប់ស្ទើរ foreach, ដំណើរការ symmetric លើ closure ដូចគ្នា, ចុងក្រោយ collect results តាម core order។

```rust
use hio_trait::Placement;

// 4 ស្ទើរ ត្រឡ់ index របស់ខ្លួន foreach។
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` និង `#[hio::test]` ត្រូវបាន [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) re-export ក្រោម feature `macro`។ លេខមូល `mode = "master"`៖ `mode = "each"` ស្ទើរ foreach ដំណើរការមួយ ក្បាច, ត្រឡប់តម្លៃស្ទើរ #0។

```rust
use std::io;

// ដំឡើង single-core entry ពេល compile។
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### កម្រិត hardware

`ProfilePreset` មាន `Balanced`, `Latency`, `Throughput` និង `LowMemory`។ `Runtime::profile` ត្រឡប់ ring depth, `poll_mode`, `napi`, `page_byte` ដែល driver បាន actual accept; request ដែល kernel បដិសេធ បង្ហាញជា fallback value, មិនសរសេរ request value ជាពិតប្រាកដទេ។

### Module re-export

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` និង `hio::tty` តាម feature បង្ហាញ types របស់ crate ដែលត្រូវគ្នា។ `hio::time` ផ្ដល់ `sleep`, `timeout` និង `interval`៖ `hio::topo` ផ្ដល់ topology probing, available core list និង CPU pinning។

## Feature gate

| Feature    | បើកជាមួយ                       | កម្រិតសមត្ថភាពថ្មី                                    |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| default    | `macro`                         | `Runtime`, platform alias និង macro entry           |
| `macro`    | គ្មាន                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | គ្មាន                           | `hio::sync` single-core sync primitives               |
| `mesh`     | គ្មាន                           | `hio::mesh` cross-core scheduling                     |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blocking និង async channel                |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | backend `net`                   | `hio::net` socket base                                |
| `tcp`      | `net`                           | `hio::tcp` TCP stream និង listener                     |
| `udp`      | `net`                           | `hio::udp` datagram និង batch I/O                     |
| `uds`      | `net`                           | `hio::uds` Unix domain socket                          |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` resolver                                    |
| `fs`       | backend `fs`                   | `hio::fs` async file                                   |
| `tls`      | `hio_tls/ktls`                 | `hio::tls` TLS stream                                  |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP client                                 |
| `req-json` | `req`                           | JSON request body                                      |
| `signal`   | `hio_signal`                   | `hio::signal` signal stream                            |
| `shm`      | `chan`                          | `hio::shm` shared memory                               |
| `watch`    | backend `watch`                | `hio::watch` directory និង mount watch                 |
| `proc`     | backend `proc`                 | `hio::proc` subprocess                                 |
| `tty`      | backend `tty`                  | `hio::tty` terminal info                               |
| `ext`      | `fs`, `net` extension          | ឯកសារ និង socket options បន្ថែម                    |
| `pass`     | `uds`                           | Unix domain descriptor passing                         |
| `bare`     | `hio_bare`                     | bare-metal backend                                     |
| `full`     | ទាំងអស់                         | ដំឡើងពេញលេញ                                       |

`target_os = "none"` អនុញ្ញាតតែ `bare`, `net`, `fs` និង `watch` slice ប៉ុណា៖ host-only `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` និង `mock` មិនមានផ្កាយស្ទើរប្រើនៅ bare-metal, ពេល enable នឹងឱ្យ `compile_error!` ផ្ដល់ diagnosis ច្បាស់លាស់។
