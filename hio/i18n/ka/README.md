# hio

ბირთვზე ერთნაკადიანი ასინქრონული runtime-ის ფასადი. აპლიკაცია დამოკიდებულია მხოლოდ ამ ერთ crate-ზე; პლატფორმის backend კომპილაციის დროს სტატიკურად შეირჩევა: Linux-ზე — io_uring ან epoll, macOS-ზე — kqueue, Windows-ზე — IOCP, bare-metal-ზე — დაფის მიერ მოწოდებული completion ring.

პაკეტისა და ბიბლიოთეკის სახელები ორივე `hio`-ია. დაგეგმვის ჯგუფები, არხის ტიპის ტეგები და kTLS კონვერტაციის მსგავსი გაყვანილობის სიმბოლოები მონიშნულია როგორც `#[doc(hidden)]`; backend-ის კონტრაქტები, როგორიცაა `DriverCfg` და `PollMode`, ახლა `hio::r#trait`-ის მეშვეობით ვლინდება, ხოლო საჯარო ზედაპირი განისაზღვრება ქვემოთ მოცემული მოდულებით.

თითო ფენა საჭიროების მიხედვით აქტივირდება: ქსელი (TCP/UDP/UDS), ფაილები, DNS, TLS, HTTP კლიენტი, სიგნალები, ტაიმერები, ბირთვთაშორისი დაგეგმვა და არხები. გლობალური work stealing არ არის, ბირთვთაშორისი გაზიარებული მდგომარეობაც არ არის; თითოეულ ბირთვს საკუთარი driver, ბუფერების პული და ამოცანების რიგი აქვს, ბირთვთაშორისი კოოპერაცია მხოლოდ შეტყობინებებითა და wake-ით ხდება.

## მთავარი თვისებები

- ერთიანი დამოკიდებულება: აპლიკაცია მხოლოდ `use hio::...` წერს; ბექენდები და დომენის პაკეტები ფიჩერებით სტატიკურად იწყობიან; პლატფორმის არჩევა ყოველ გამოწვევაზე არ ხდება.
- ბირთვზე ექსკლუზიურად: ერთი `Runtime` ერთ ბირთვს აწარმოებს; ამოცანები `Send`-ს არ საჭიროებენ, driver, ბუფერების პული და რიგი thread-ებს შორის არ გადავიწროვება.
- სტატიკური პლატფორმის ალიასები: `PlatPlatform`, `PlatDriver` და `PlatTopo` კომპილაციის დროს ებმიან სამიზნე სისტემას; ბიზნეს კოდი ამის მიხედვით მონომორფიზდება. `PlatWake` არის `local_wake`-ის მიერ დაბრუნებული გამოღვიძების handle.
- ჰარდუერის პროფილი: `RuntimeBuilder` პრესეტებისა და ჰარდუერის დეტექციის საფუძველზე გამოითვლის რგოლის სიღრმეს, expect რეჟიმს და blocking pool-ის ზედადაბას; `Runtime::profile` ავლენს რეალურად მოქმედი მნიშვნელობებს.
- ორმაგი რეჟიმის შესასვლელი: `Runtime::block_on` – ხელოვნური მართვის რეჟიმი; `#[hio::main]` და `#[hio::test]` კომპილაციის დროს ერთი ბირთვის ან სიმეტრული მრავალბირთვის შესასვლელს აწყობენ.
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
- `spawn` / `spawn_in`: `!Send` დავალებებს ათავსებს მიმდინარე ბირთვის დაგეგმვის ჯგუფში და აბრუნებს დასალოდ `JoinHandle`-ს; დაგეგმვის ჯგუფები და წილების რეგულირების კომპონენტები მიიღება `hio::rt::tuning`-იდან.
- `spawn_blocking`: blocking closure-ის ამ ბირთვში lazy-start worker pool-ში გადაცემა.
- `set_group_share` / `group_share`: სკედულირებული ჯგუფის fair share-ის კორექცია.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: ამ ბირთვის driver, capabilities, პროფილი და wake handle-ების წაკითხვა.
- `current_driver` / `try_current_driver`: runtime-ში მიმდინარე ბირთვის driver-ის მისაღებად.

### სიგნალები და Ctrl+C

`hio::signal` გამოაშკარავებს სიგნალების ნაკადს, ერთჯერად დალოდვას, გადატვირთვასა და დახურვის საკეტს, ასევე იმპლიციტურად უკავშირებს მიმდინარე რუნტაიმის Ctrl+C შესასვლელს. `ShutdownFlag` Ctrl+C-ს (`watch_ctrl_c_shutdown` ასევე მოიცავს Unix-ის `SIGTERM`-ს) აფიქსირებს ბირთვებს შორის საერთო საკეტში; ჩარჩოების ციკლებს, რომლებსაც დალოდება არ შეუძლიათ, მხოლოდ თითოეულ ჩარჩოს შორის უნდა შეამოწმონ `hit`.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // რუნტაიმის გარეთ გამოძახება შეცდომას აბრუნებს და აღარ აქცევს false-ად.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // აღადგენს ტერმინალს, ბეჭდავს შეჯამებას და შემდეგ გამოდის.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: საკეტის შექმნა, შემოწმება, სიგნალის ტიპის წაკითხვა, ხელით დაყენება და აღდგენა.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: მიმდინარე რუნტაიმზე შესაბამისად უსმენს Ctrl+C-სა და დახურვის სიგნალს, მისაღებ შეტყობინებებს აფიქსირებს არსებულ საკეტში და აბრუნებს უკანა მხარის `SignalWatch`-ს; რუნტაიმის გარეთ გამოძახება შეცდომას აბრუნებს.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: პირველი მისაღები შეტყობინებისას ერთხელ ასრულებს კოლბაკს; დავალება კვლავ მიმდინარე რუნტაიმს მიეკუთვნება.

`SignalWatch`-ის გაუქმებისას მხოლოდ ჰანდლი იშლება; მისი მონიტორინგის დავალება რუნტაიმთან ერთად რჩება. გაუქმებისას გამოიძახეთ მისი `abort`.

### ფიქსირებული ბუფერები

`hio::fs` ავლენს backend-ის მიერ უკვე დანერგილ რეგისტრირებული ბუფერით კითხვა-წერას; გამომძახებელს `io_uring` ტიპების დასახელება არ სჭირდება:

- `fixed_buf`: აფიქსირებს თუ არა მიმდინარე driver რეგისტრირებულ ბუფერებს; `epoll`, `kqueue` და IOCP აბრუნებენ `false`-ს, bare-metal-ზე კი ფასადების ეს ნაკრები არ არის ხელმისაწვდომი.
- `register_buf_li` / `unregister_buf_li`: უწყვეტი მეხსიერების მონაკვეთს ფიქსირებულ ბუფერად არეგისტრირებს; რეგისტრაციის პერიოდში ეს მეხსიერება არ უნდა გათავისუფლდეს ან ხელახლა გამოიყოს.

რეგისტრაციის შემდეგ, ჩვეულებრივი `read_at` / `write_at` ავტომატურად გადაირთვება `READ_FIXED` / `WRITE_FIXED`-ზე, როცა ბუფერი მთლიანად ხვდება რომელიმე რეგისტრირებულ სლოტში; სლოტის გარეთ მყოფი ბუფერები კვლავ ჩვეულებრივი ბილიკით მუშავდებიან. ფიქსირებული გადაცემები მაინც თან ატარებენ ბუფერის მესაკუთრეობას; future-ის გაუქმებისას driver ბუფერს დასრულებამდე ინახავს, ამიტომ დამატებითი naked-pointer ინტერფეისი არ არის საჭირო. რეგისტრაციის წარუმატებლობის ხშირი მიზეზი ბირთვის locked-memory ლიმიტია; ამ შემთხვევაში `fixed_buf` კვლავ `true`-ია და გამომძახებელმა `register_buf_li`-ის დაბრუნებული მნიშვნელობის მიხედვით უნდა გადაწყვიტოს, გააგრძელოს თუ არა რეგისტრაცია. `unregister_buf_li` არის `unsafe`: რეგისტრაციის მოხსნა დასაშვებია მხოლოდ ყველა ფიქსირებული გადაცემის დასრულების შემდეგ.

### მრავალბირთვიანი და macro entry

`run_each` თითო ბირთვზე მიბმულ `Runtime`-ს ქმნის, ერთი და იგივე closure-ზე სიმეტრიულად რეგისტრირება, ბოლოს ბირთვთა ნომრის მიხედვით შედეგების შეგროვება.

```rust
use hio_trait::Placement;

// 4 ბირთვი თითოეული საკუთარ index-ს აბრუნებს.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` და `#[hio::test]` [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md)-ით `macro` ფიჩერის ქვეშ ხელახლა ექსპორტდება. ნაგულისხმობი `mode = "master"`; `mode = "each"`-ის შემთხვევაში ყოველი ბირთვი საკუთარ ასლს ასრულებს და 0-ე ბირთვის მნიშვნელობას ბრუნავს.

```rust
use std::io;

// კომპილაციის დროს ერთბირთვიანი entry-ის მონტაჟი.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP სერვერი

`srv` მახასიათებლის ჩართვის შემდეგ, `hio::srv` `hio_srv`-ს მიმდინარე პლატფორმის დრაივერთან ამაგრებს და იმპლიციტურად იღებს მიმდინარე რუნტაიმის `Server::bind`-სა და `with_ctrl_c`-ს:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // სასმენი მისამართი რუნტაიმის ბირთვზე იბმება და მასთან ერთად Ctrl+C-ის საკეტიც იყენება.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: მიბმა მიმდინარე რუნტაიმის ბირთვზე, ქსელის მკაფიო ბირთვზე ან უკვე სასმენ სოკეტზე.
- `with_ctrl_c`: აყენებს Ctrl+C / `SIGTERM` მონიტორინგს, რომელსაც მხოლოდ `serve` ამართავს ერთხელ; ეკვივალენტურია `ShutdownFlag::new()`-ის გადაცემისა.
- `as_inner` / `into_inner`: იღებს დრაივერის პარამეტრებით მკაფიოდ აღწერილ `hio_srv::Server`-ს.
- `with_tls` და `serve_h3` შესაბამისად შემოაქვთ `srv-tls` და `srv-h3` მახასიათებლები.

### ჰარდუერის პროფილი

`ProfilePreset` მოიცავს `Balanced`, `Latency`, `Throughput` და `LowMemory`. `Runtime::profile` აბრუნებს driver-ის მიერ რეალურად მიღებულ რგოლის სიღრმეს, `poll_mode`, `napi`, `page_byte` და ა.შ.; kernel-ის მიერ უარად მიღებული მოთხოვნა fallback მნიშვნელობად გამოჩნდება — მოთხოვნილი მნიშვნელობა არ სჩანს, როგორც ფაქტი.

### მოდულების რე-ექსპორტი

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` და `hio::tty` თავიანთი ფუნქციონალის მიხედვით შესაბამისი crate-ის ტიპებს წარმოაჩენენ. `hio::rt` უზრუნველყოფს `Runtime`, `CoreCtx`, `run_each`-სა და სტატიკურ პლატფორმულ ალიასებს (მათ შორის `PlatWake`); მისი `tuning` ქვემოდული წარმოაჩენს სქედულის ჯგუფებს, პრეემფციასა და ბირთვების მდგომარეობის მორგებას. `hio::r#trait` უზრუნველყოფს `DriverCfg`, `PollMode` და `SetupTier`-სა და სხვა უკანა კონტრაქტებს. `hio::time` უზრუნველყოფს `sleep`, `timeout`, `interval`, `TimerSlot`-სა და კედლის საათის კითხვას; `hio::slab` დამატებით ხელახლა აქვეყნებს ინვაზიურ დაკავშირებულ სიებს, `WakerSlot`-ს, `WeakHookList`-სა და გადადებულ რიგებს; `hio::buf` დამატებით ხელახლა აქვეყნებს `ManagedBuf`-სა და პულური კოპირების პრიმიტივებს; `hio::sync` მოიცავს `watch`-ის საბრუნვო არხს; `hio::topo` უზრუნველყოფს ტოპოლოგიის აღმოჩენას, ხელმისაწვდომი ბირთვების სიასა და ბირთვებზე მიბმას. `hio::tcp` ასევე უზრუნველყოფს `listen`, `listen_reused`, `connect` და `connect_host`-ს; `hio::idle` `idle` ფუნქციონალის ქვეშ უზრუნველყოფს `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` და `idle_set_on`-ს; `hio::dns` `tcp` ფუნქციონალის ქვეშ ხელახლა აქვეყნებს `connect_happy` და `connect_happy_with`-ს; `hio::tls` ხელახლა აქვეყნებს `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` და `ktls_compiled`-ს; `hio::cert` `cert` ფუნქციონალის ქვეშ აგრეგირებულად ხელახლა აქვეყნებს `hio_cert` და `hio_cert_trait`-ს; `hio::signal` ასევე უზრუნველყოფს `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` და `watch_ctrl_c*`-ს. ნაკადის კონტექსტის მისაწვდომები და გაღვიძების შემდგომი ჰუკები ერთიანად იღება crate-ის ფესვიდან: `current_driver`, `current_net_core`, `current_resolver` (და მისი `try_` ფორმები) და `register_wake_hook` / `unregister_wake_hook`.

## feature-ებით გაკონტროლება

| Feature | თანაქცევა | ახალი functionality |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| ნაგულისხმევი       | `macro`, `epoll`, `uring`       | `Runtime`, პლატფორმის ალიასები, მაკრო-შესასვლელები და მოვლენების ნაგულისხმევი ციკლი            |
| `macro`    | არა                             | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | არა                             | `hio::sync` ერთი ბირთვის სინქრონული პრიმიტივები     |
| `mesh`     | არა                             | `hio::mesh` ბირთვთაშორისი განაწილება                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` ბლოკირებადი და ასინქრონული არხები       |
| `net`      | ბექენდი `net`                   | `hio::net` სოკეტების საბაზისო ფენა                   |
| `tcp`      | `net`                           | `hio::tcp` TCP ნაკადები და გასმენა                  |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle`-ის მაღალი სიმჭიდროვის უმოქმედო TCP-ის პაკეტური მონიტორინგი (ნორმალური ცხელი გზის ზედმეტი ხარჯის გარეშე) |
| `udp`      | `net`                           | `hio::udp` დაგრამები და მასიური გაგზავნა/მიღება     |
| `uds`      | `net`                           | `hio::uds` Unix დომენის სოკეტები                    |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` რეზოლვერი                               |
| `fs`       | ბექენდი `fs`                   | `hio::fs` ასინქრონული ფაილები                       |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls`-ის მომხმარებლის მდგომარეობის TLS ნაკადები                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert`-ის ერთბირთვიანი დინამიური სერტიფიკატების ქეში და ჩატვირთვის კონტრაქტი               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | მას შემდეგ, რაც ხელშეკრულება დასრულდა, არჩევითი ბირთვული TLS-ის განტვირთვა                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP კლიენტი                              |
| `req-json` | `req` | JSON request bodies |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP სერვერი                              |
| `srv-mw`   | `srv`                          | `hio::srv`-ის საყოველთაო HTTP შუამავლები                          |
| `srv-tls`  | `srv`、`tls`                   | სერვერის TLS ხელშეკრულება                                      |
| `srv-h2`   | `srv`                           | HTTP/2 სერვერი                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 სერვერი                                        |
| `srv-cert` | `srv-tls`, `cert`              | SNI-ის მიხედვით სერტიფიკატების დინამიური გასაღების TLS სერვერი                      |
| `signal`   | `hio_signal`, ბექენდი `signal`     | `hio::signal` სიგნალის ნაკადი                                 |
| `shm`      | `hio_queue`                     | `hio::shm` საერთო მეხსიერება                                  |
| `watch`    | ბექენდი `watch`                 | `hio::watch` კატალოგისა და მონტაჟის დაკვირვება     |
| `proc`     | ბექენდი `proc`                  | `hio::proc` ქალი პროცესები                           |
| `tty`      | ბექენდი `tty`                   | `hio::tty` ტერმინალის ინფორმაცია                     |
| `ext`      | `hio_fs`                       | `hio_fs::ext` ფაილური სისტემის გაფართოების მოსახერხებელი ფუნქციები                    |
| `bare`     | `hio_bare`                      | bare-metal ბექენდი                                   |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | მოიცავს `srv-h2`/`srv-h3`/`srv-cert`-ს, არ მოიცავს `mock`-ს და `bare`-ს |

`target_os = "none"`-ზე შესაძლებელია `bare`, `net`, `fs`, `watch`, `proc`, `tty` და `shm` სლაისების კომპილაცია; ჰოსტზე მხოლოდ განკუთვნილი `Runtime` და `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` მათ შორის ჰოსტის დონის კომპონენტები ხელმისაწვდომი არ არის — ჩართვის შემდეგ კომპილაცია შეუძლებელია (`unresolved import` ან `std`-ის არარსებობა).
