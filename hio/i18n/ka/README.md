# hio

ერთ-ბირთვზე ერთ-წრფის async runtime-ის facade. აპლიკაცია მხოლოდ ამ ერთ crate-ზეა დამოკიდებული; პლატფორმის backend კომპილაციის დროს სტატიკურად ირჩევა: Linux-ზე io_uring ან epoll, macOS-ზე kqueue, Windows-ზე IOCP, bare-metal-ზე ბარათის მიერ მოწოდებული completion ring.

თითო ფენა საჭიროების მიხედვით აქტივირდება: ქსელი (TCP/UDP/UDS), ფაილები, DNS, TLS, HTTP კლიენტი, სიგნალები, ტაიმერები, ბირთვთაშორისი დაგეგმვა და არხები. გლობალური work stealing არ არის, ბირთვთაშორისი გაზიარებული მდგომარეობაც არ არის; თითოეულ ბირთვს საკუთარი driver, ბუფერების პული და ამოცანების რიგი აქვს, ბირთვთაშორისი კოოპერაცია მხოლოდ შეტყობინებებითა და wake-ით ხდება.

## მთავარი თვისებები

- ერთი დამოკიდებულება: აპლიკაცია მხოლოდ `use hio::...` წერს; backend-ები და დომენის პაკეტები feature-ებით სტატიკურად იმონტაჟება, პლატფორმის არჩევა ყოველ invocation-ზე არ ხდება.
- ბირთვზე ექსკლუზიურად: ერთი `Runtime` ერთ ბირთვს აწარმოებს; ამოცანები `Send`-ს არ საჭიროებენ, driver, ბუფერების პული და რიგი thread-ებს შორის არ გადავიწროვება.
- სტატიკური პლატფორმის alias-ები: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` კომპილაციის დროს target სისტემას უკავშირდება; ბიზნეს კოდი ამ საფუძველზე მონომორფიზდება.
- ჰარდუერის პროფილი: `RuntimeBuilder` პრესეტებისა და ჰარდუერის დეტექციის საფუძველზე გამოითვლის რგოლის სიღრმეს, expect რეჟიმს და blocking pool-ის ზედადაბას; `Runtime::profile` ავლენს რეალურად მოქმედი მნიშვნელობებს.
- ორეგიმი entry: `Runtime::block_on` ხელით მართავს; `#[hio::main]` და `#[hio::test]` კომპილაციის დროს ერთბირთვიან ან სიმეტრიულ მრავალბირთვიან entry-ს აწყობენ.
- ორთოგონალური features: ქსელი, ფაილები, DNS, TLS, HTTP, სიგნალები, არხები, ბირთვთაშორისი mesh — თითოეული დამოუკიდებლად feature-ით გაკონტროლებულია; გამორთული ფენები dependency graph-ში არ შედიან.
- bare-metal facade: `target_os = "none"`-ის შემთხვევაში `#![no_std]` + `alloc`-ით კომპილაცია; დომენის ტიპები ინარჩუნდება, ჰოსტს მხოლოდ `Runtime` ამოიღება.

## გამოყენება და interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // ერთბირთვიანი runtime-ის შექმნა; event loop მიბმულია მიმდინარე წრფაზე.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // ამოცანებს Send არ სჭირდება; შესაძლებელია Rc, RefCell და სხვა ერთ-წრფიანი მდგომარეობის გაჭერა.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### ერთბირთვიანი runtime

`Runtime::new` საწყისი კონფიგურაციაზე აგება; backend-ის, პროფილის ან ბირთვზე მიბმის დასაფიქსირებლად გამოიყენება `RuntimeBuilder`.

- `RuntimeBuilder::new`: საწყისი `Backend::Auto`, `ProfilePreset::Balanced`, ბირთვზე მიბმა არ ხდება.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` და `Iocp`; მიმდინარე პლატფორმის მიერ არადაშვებული loop-ის შემთხვევაში `build` `Unsupported`-ს აბრუნებს.
- `preset` / `profile`: პროფილის არჩევა ან უშუალოდ გამოთვლილი `HardwareProfile`-ის დაყენება.
- `pin_cpu` / `pin_li` / `numa_local`: ერთი ლოგიკური ბირთვზე, ბირთვთა ჯგუფზე ან ახლო NUMA node-ზე მიბმა.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: ტაიმერის რგოლის მონიშვნა და რგოლის გეომეტრია.
- `build`: `Runtime`-ის შექმნა; kernel-ის მიერ უარად მიღებული polling ან რეგისტრაცია fallback-ზე გადადის, `profile` კი ამას ღიად ავლენს.

`Runtime` გთავაზობთ:

- `block_on`: მიმდინარე წრფაზე future-ის მართვა; entry-ში აქტიური driver context-ის დაყენება.
- `spawn` / `spawn_in`: `!Send` ამოცანის ამ ბირთვში სკედულირებული ჯგუფში დაყენება; დაბრუნებულია await-ად მზად `JoinHandle`.
- `spawn_blocking`: blocking closure-ის ამ ბირთვში lazy-start worker pool-ში გადაცემა.
- `set_group_share` / `group_share`: სკედულირებული ჯგუფის fair share-ის კორექცია.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: ამ ბირთვის driver, capabilities, პროფილი და wake handle-ების წაკითხვა.
- `current_driver` / `try_current_driver`: runtime-ში მიმდინარე ბირთვის driver-ის მისაღებად.

### მრავალბირთვიანი და macro entry

`run_each` თითო ბირთვზე მიბმულ `Runtime`-ს ქმნის, ერთი და იგივე closure-ზე სიმეტრიულად რეგისტრირება, ბოლოს ბირთვთა ნომრის მიხედვით შედეგების შეგროვება.

```rust
use hio_trait::Placement;

// 4 ბირთვი თითოეული საკუთარ index-ს აბრუნებს.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` და `#[hio::test]` [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md)-ში `macro` feature-ით რე-ექსპორტდებიან. საწყისი `mode = "master"`; `mode = "each"`-ის შემთხვევაში თითო ბირთვი ერთ კოპიას ახორციელებს და 0-ე ბირთვის მნიშვნელობას აბრუნებს.

```rust
use std::io;

// კომპილაციის დროს ერთბირთვიანი entry-ის მონტაჟი.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### ჰარდუერის პროფილი

`ProfilePreset` მოიცავს `Balanced`, `Latency`, `Throughput` და `LowMemory`. `Runtime::profile` აბრუნებს driver-ის მიერ რეალურად მიღებულ რგოლის სიღრმეს, `poll_mode`, `napi`, `page_byte` და ა.შ.; kernel-ის მიერ უარად მიღებული მოთხოვნა fallback მნიშვნელობად გამოჩნდება — მოთხოვნილი მნიშვნელობა არ სჩანს, როგორც ფაქტი.

### მოდულების რე-ექსპორტი

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` და `hio::tty` feature-ებით შესაბამისი crate-ის ტიპებს ავლენს. `hio::time` გთავაზობთ `sleep`, `timeout` და `interval`-ს; `hio::topo` — topologia detection, ხელმისაწვდომი ბირთვების სია და ბირთვზე მიბმა.

## feature-ებით გაკონტროლება

| Feature | თანაქცევა | ახალი functionality |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| საწყისი | `macro` | `Runtime`, პლატფორმის alias-ები და macro entry |
| `macro` | არა | `#[hio::main]`, `#[hio::test]` |
| `mock` | `hio_mock` | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync` | არა | `hio::sync` ერთბირთვიანი synchronization primitives |
| `mesh` | არა | `hio::mesh` ბირთვთაშორისი დაგეგმვა |
| `chan` | `hio_chan/rt` | `hio::chan` blocking და async არხები |
| `bytes` | `hio_buf/bytes` | `ByteBuf`, `ByteBufMut` |
| `net` | backend `net` | `hio::net` socket infrastructure |
| `tcp` | `net` | `hio::tcp` TCP flows და listeners |
| `udp` | `net` | `hio::udp` datagrams და batch I/O |
| `uds` | `net` | `hio::uds` Unix domain sockets |
| `dns` | `net`, `udp`, `sync` | `hio::dns` resolver |
| `fs` | backend `fs` | `hio::fs` async files |
| `tls` | `hio_tls/ktls` | `hio::tls` TLS flows |
| `req` | `tcp`, `dns`, `tls`, `fs` | `hio::req` HTTP client |
| `req-json` | `req` | JSON request bodies |
| `signal` | `hio_signal` | `hio::signal` signal streams |
| `shm` | `chan` | `hio::shm` shared memory |
| `watch` | backend `watch` | `hio::watch` directory და mount monitoring |
| `proc` | backend `proc` | `hio::proc` subprocesses |
| `tty` | backend `tty` | `hio::tty` terminal info |
| `ext` | `fs`, `net` extensions | გაფართოებული file და socket options |
| `pass` | `uds` | Unix domain descriptor passing |
| `bare` | `hio_bare` | bare-metal backend |
| `full` | ყველა | სრული მონტაჟი |

`target_os = "none"` მხოლოდ `bare`, `net`, `fs` და `watch` slice-ებს აშვებს: ჰოსტს მხოლოდ `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` და `mock` bare-metal-ზე ხელმისაწვდომი არ არის; ჩართვისას `compile_error!` მკაფიო diagnostics-ით გამოიწვევება.
