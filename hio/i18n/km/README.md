# hio

ផ្នែកខាងមុខនៃ async runtime មួយ thread ក្នុងមួយ core។ Application ពឹងផ្អែកតែលើ crate មួយនេះប៉ុណ្ណោះ ហើយ platform backend ត្រូវបានជ្រើសរើសជា static នៅពេល compile៖ Linux ប្រើ io_uring ឬ epoll, macOS ប្រើ kqueue, Windows ប្រើ IOCP, ចំណែក bare metal ប្រើ completion ring ដែលផ្តល់ដោយ board។

Package name និង library name សុទ្ធតែជា `hio`។ និមិត្តសញ្ញាភ្ជាប់ដូចជា scheduling group, channel kind tag និង kTLS conversion ត្រូវបានសម្គាល់ថាជា `#[doc(hidden)]`; backend contract ដូចជា `DriverCfg`, `PollMode` ត្រូវបានបង្ហាញឡើងវិញតាមរយៈ `hio::r#trait` ហើយផ្ទៃសាធារណៈយកតាម module ខាងក្រោមនេះជាគោល។

តួស្ទីត foreach ត្រូវបានបើកតាមតម្រូវការ៖ បណ្ដាញ (TCP/UDP/UDS), ឯកសារ, DNS, TLS, HTTP ក្នុងភ្នែកអតិថិបរិបទ, ឈុច, កាលវេលា, ការគ្រប់គ្រងឆ្លងស្ទើរ និង channel។ គ្មាន global work stealing ក៏គ្មាន cross-core shared state ទេ៖ ស្ទើរ foreach មាន driver, buffer pool និង task queue របស់ខ្លួន ការធ្វើការរួមឆ្លងស្ទើរត្រឹមតែតាមរយៈ message និង wake-up ប៉ុណា។

## លក្ខណៈសំខាន់

- ពឹងផ្អែកតែមួយ៖ កម្មវិធីសរសេរតែ `use hio::...` ប៉ុណ្ណោះ ក្រោមផ្ទាំង និងកញ្ចប់ផ្នែកត្រូវបានរៀបចំជាស្តាទិកតាមលក្ខណៈ ការជ្រើសរើសផ្លាតមិនធ្វើនៅរៀងរាល់ការហៅ។
- ស្ទើរ foreach ឯកជន៖ `Runtime` មួយ ដំណើរការស្ទើរមួយ, task មិនតម្រូវ `Send`, driver, buffer pool និង queue មិនឆ្លង thread ទេ។
- Alias របស់ static platform៖ `PlatPlatform`, `PlatDriver` និង `PlatTopo` ត្រូវបានភ្ជាប់ជាមួយប្រព័ន្ធគោលដៅនៅពេល compile ហើយ business code ធ្វើ monomorphization ដោយផ្អែកលើនេះ; `PlatWake` គឺជា wake handle ដែល `local_wake` ត្រឡប់មកវិញ។
- កម្រិត hardware៖ `RuntimeBuilder` ឈានដល់ ring depth, wait mode និង blocking pool ceiling តាម preset និង hardware probing, `Runtime::profile` រាយការណ៍តម្លៃដែលមានប្រសិទ្ធភាពជាក់ស្ដែង។
- ចំណុចចូលពីររបៀប៖ `Runtime::block_on` ដំណើរការដោយដៃ `#[hio::main]` និង `#[hio::test]` រៀបចំចំណុចចូលមួយគុណឬច្រើនគុណស៊ីមេទ្រីនៅពេលបង្កើត។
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

### រ៉ាយទីវើតមួយខ្នង

`Runtime::new` ដំឡើងដោយ config លេខមូល, តម្រូវការបញ្ជាក់ backend, profile ឬ pin CPU ប្រើ `RuntimeBuilder`。

- `RuntimeBuilder::new`៖ លេខមូល `Backend::Auto`, `ProfilePreset::Balanced`, មិន pin CPU។
- `backend`៖ `Auto`, `IoUring`, `Epoll`, `Kqueue` និង `Iocp`៖ បញ្ជាក់ event loop ដែល platform បច្បប្បបន្នមិន support, `build` ត្រឡប់ `Unsupported`។
- `preset` / `profile`៖ ជ្រើសរើស profile, ឬដំឡើង `HardwareProfile` ដែលបាន derive ដោយផ្ទាល់។
- `pin_cpu` / `pin_li` / `numa_local`៖ ចាប់ភ្ជាប់ logical core មួយ, ក្រុម core មួយ ឬ NUMA node ដែលជិត។
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`៖ timer wheel tick និង ring geometry។
- `build`៖ បង្កើត `Runtime`៖ polling ឬ registration ដែល kernel បដិសេធ ត្រូវបាន fallback, ហើយ `profile` រាយការណ៍តាមពិត។

`Runtime` ផ្ដល់៖

- `block_on`៖ ដំណើរការ future មួយលើ thread បច្បប្បបន្ន, អំឡុងពេលនោះ ដំឡើង active driver context។
- `spawn` / `spawn_in`៖ ដាក់ task `!Send` ចូលក្នុង scheduling group នៃ core នេះ ហើយត្រឡប់ `JoinHandle` ដែលអាច await បាន; scheduling group និង share tuning component ត្រូវយកពី `hio::rt::tuning`។
- `spawn_blocking`៖ ប្រគាម blocking closure ទៅ worker thread pool ដែល lazy-start របស់ស្ទើរបច្បប្បបន្ន។
- `set_group_share` / `group_share`៖ កែសម្រួល fairness share របស់ scheduling group។
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`៖ អាន driver, capability, profile និង wake handle របស់ស្ទើរបច្បប្បបន្ន។
- `current_driver` / `try_current_driver`៖ ទាញយក driver របស់ស្ទើរបច្បប្បបន្ននៅក្នុង runtime។

### Buffer ថេរ

`hio::fs` បង្ហាញការអាន/សរសេរ buffer ដែលបានចុះឈ្មោះ ដែល backend បានអនុវត្តរួចហើយ ដោយអ្នកហៅមិនចាំបាច់ដាក់ឈ្មោះប្រភេទ `io_uring` ទេ៖

- `fixed_buf`៖ តើ driver បច្ចុប្បន្នចុះឈ្មោះ buffer ជាប់ជាប្រចាំឬទេ; `epoll`, `kqueue` និង IOCP ត្រឡប់ `false` ហើយ bare metal មិនផ្តល់ក្រុម facade នេះទេ។
- `register_buf_li` / `unregister_buf_li`៖ ចុះឈ្មោះអង្គចងចាំបន្តបន្ទាប់មួយកំណាត់ជា buffer ថេរ ហើយក្នុងអំឡុងពេលចុះឈ្មោះ អង្គចងចាំនេះមិនត្រូវបានបញ្ចេញ ឬបែងចែកឡើងវិញទេ។

បន្ទាប់ពីចុះឈ្មោះរួច `read_at` / `write_at` ធម្មតានឹងប្តូរទៅប្រើ `READ_FIXED` / `WRITE_FIXED` ដោយស្វ័យប្រវត្តិ នៅពេល buffer ទាំងមូលស្ថិតនៅក្នុង slot ចុះឈ្មោះណាមួយ ចំណែក buffer ដែលស្ថិតនៅខាងក្រៅបន្តប្រើផ្លូវធម្មតា។ ការផ្ទេរបែបថេរនៅតែផ្ទុកកម្មសិទ្ធិលើ buffer ហើយនៅពេល future ត្រូវបានលុបចោល driver រក្សា buffer ទុករហូតដល់បញ្ចប់ ដូច្នេះមិនចាំបាច់មាន interface ទ្រនិច raw បន្ថែមទេ។ មូលហេតុធម្មតានៃការចុះឈ្មោះបរាជ័យគឺដែនកំណត់ locked-memory របស់ kernel ហើយនៅពេលនេះ `fixed_buf` នៅតែជា `true` ដូច្នេះអ្នកហៅគួរសម្រេចថាតើបន្តចុះឈ្មោះឬអត់ ដោយយោងតាមតម្លៃត្រឡប់របស់ `register_buf_li`។ `unregister_buf_li` គឺ `unsafe`៖ ត្រូវរង់ចាំឱ្យការផ្ទេរបែបថេរទាំងអស់បញ្ចប់សិន ទើបអាចដោះចុះឈ្មោះបាន។

### ច្រើនស្ទើរ និង macro ច្រឺមចូល

`run_each` បង្កើត `Runtime` ដែល pin សម្រាប់ស្ទើរ foreach, ដំណើរការ symmetric លើ closure ដូចគ្នា, ចុងក្រោយ collect results តាម core order។

```rust
use hio_trait::Placement;

// 4 ស្ទើរ ត្រឡ់ index របស់ខ្លួន foreach។
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` និង `#[hio::test]` ត្រូវបានបញ្ជូនឡើងវិញដោយ [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) ក្រោមលក្ខណៈ `macro`។ តាមលំនាំដើម `mode = "master"` ចំណែក `mode = "each"` គ្រប់គុណរត់មួយកម្មវិធី ត្រឡប់តម្លៃពីគុណទី 0។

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

### ការបង្ហាញម៉ូឌុលឡើងវិញ

`hio::buf`、`hio::slab`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::req`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` និង `hio::tty` បង្ហាញប្រភេទ crate ដែលត្រូវនឹងលក្ខណៈ។ `hio::rt` ផ្តល់ `Runtime`、`CoreCtx`、`run_each` និងឈ្មោះរងផ្លាតហ្វូមស្តាទិក ដែលម៉ូឌុលកូន `tuning` របស់វាបង្ហាញក្រុមស្គេទុល ការកាត់ និងការប្រក្រតីស្ថិតុខ្នង។ `hio::r#trait` ផ្តល់ `DriverCfg`、`PollMode` និង `SetupTier` ជាដើម ជាអំណត់ខាងក្រោយ។ `hio::time` ផ្តល់ `sleep`、`timeout` និង `interval`។ `hio::topo` ផ្តល់ការស្វែងរកតូប៉ូឡូជី បញ្ជីខ្នងដែលអាចប្រើបាន និងការភ្ជាប់ខ្នង។ `hio::tcp` ផ្តល់ជាមួយ `listen`、`listen_reused`、`connect` និង `connect_host` ផងដែរ។ `hio::idle` ក្នុងលក្ខណៈ `idle-poll` ផ្តល់ `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with` និង `idle_set_on`។ `hio::dns` ក្នុងលក្ខណៈ `tcp` បង្ហាញឡើងវិញ `connect_happy` និង `connect_happy_with`។ `hio::tls` បង្ហាញឡើងវិញ `TlsSplit`、`TlsReadHalf`、`TlsWriteHalf` និង `ktls_compiled`។

## Feature gate

| Feature    | បើកជាមួយ                       | កម្រិតសមត្ថភាពថ្មី                                    |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| default    | `macro`                         | `Runtime`, platform alias និង macro entry           |
| `macro`    | គ្មាន                          | `#[hio::main]` `#[hio::test]`                        |
| `mock`     | `hio_mock`                      | `MockRuntime` `MockRuntimeBuilder` `run_each_mock`   |
| `sync`     | គ្មាន                          | `hio::sync` មូលដ្ឋានសមកាលកម្មមួយគុណ               |
| `mesh`     | គ្មាន                          | `hio::mesh` កម្មាភីធនធានរវាងគុណ                   |
| `chan`     | `hio_chan/rt`                   | `hio::chan` ឆានែលបិទ និងឆានែលមិនបិទ             |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf` `ByteBufMut`                               |
| `net`      | ក្រោមផ្ទាំង `net`              | `hio::net` គ្រឹះសុកេត                               |
| `tcp`      | `net`                           | `hio::tcp` រលាយ TCP និងការស្តាប់                    |
| `idle-poll`| `tcp`、`hio_idle`               | `hio::idle` ការស្តាប់ TCP idle ជា batch ដង់ស៊ីតេខ្ពស់ (គ្មានការចំណាយផ្លូវក្តៅធម្មតា) |
| `udp`      | `net`                           | `hio::udp` កំណត់ទិន្នន័យ និងផ្ញើ/ទទួលជាជួរ       |
| `uds`      | `net`                           | `hio::uds` សុកេតកម្មវិធី Unix                      |
| `dns`      | `net` `udp` `sync`             | `hio::dns` កម្មវិធីបកស្រាយ                         |
| `fs`       | ក្រោមផ្ទាំង `fs`               | `hio::fs` ឯកសារមិនបិទ                              |
| `tls`      | `hio_tls/ktls`、`hio_linux/ktls`、`hio_req?/tls` | លំហូរ TLS `hio::tls`                                    |
| `req`      | `tcp` `dns` `tls` `fs`         | `hio::req` ក្រុមម៉ាស៊ីន HTTP                        |
| `req-json` | `req`                           | JSON request body                                      |
| `signal`   | `hio_signal`、ខាងក្រោយ `signal`     | លំហូរសេណា `hio::signal`                                 |
| `shm`      | `chan`                          | `hio::shm` មេមរីរួម                                 |
| `watch`    | ក្រោមផ្ទាំង `watch`            | `hio::watch` ការស្តាប់ថត និងការភ្ជាប់                |
| `proc`     | ក្រោមផ្ទាំង `proc`             | `hio::proc` កម្មវិធីកូន                             |
| `tty`      | ក្រោមផ្ទាំង `tty`               | `hio::tty` ព័ត៌មានមុខជាន់                        |
| `ext`      | `fs`, `net` extension          | ឯកសារ និង socket options បន្ថែម                    |
| `pass`     | `uds`                           | ការបញ្ជូនធារករដ្បាចត Unix                                    |
| `bare`     | `hio_bare`                      | ក្រោមផ្ទាំង bare metal                               |
| `full`     | ទាំងអស់                         | ដំឡើងពេញលេញ                                       |

`target_os = "none"` អនុញ្ញាតតែ `bare`, `net`, `fs` និង `watch` slice ប៉ុណា៖ host-only `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` និង `mock` មិនមានផ្កាយស្ទើរប្រើនៅ bare-metal, ពេល enable នឹងឱ្យ `compile_error!` ផ្ដល់ diagnosis ច្បាស់លាស់។
