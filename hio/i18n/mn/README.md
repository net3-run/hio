# hio

Нэг цөмд нэг thread-тай ажиллах асинхрон runtime-ийн фасад. Аппликейшн зөвхөн энэ crate-д хамаарах бөгөөд платформын backend нь компиляцийн үед статикаар сонгогдоно: Linux дээр io_uring эсвэл epoll, macOS дээр kqueue, Windows дээр IOCP, bare metal дээр board-оос өгөгдсөн completion ring-ийг ашиглана.

Багц болон library-ийн нэр хоёулаа `hio` байна. Scheduler бүлэг, channel-ийн төрлийн шошго, kTLS хөрвүүлэлт зэрэг холболтын тэмдэгтүүд `#[doc(hidden)]` гэж тэмдэглэгдсэн; `DriverCfg`, `PollMode` зэрэг backend-ийн гэрээг `hio::r#trait`-ээр ил гаргахаар өөрчилсөн бөгөөд нийтийн гадаргуу нь дараах модулиудаар тодорхойлогдоно.

Давхарга бүр шаардлагаар идэвхждэг: сүлжээ (TCP/UDP/UDS), файл, DNS, TLS, HTTP хэрэглэгч, дохио, таймер, цөм хоорондын зохицуулалт болон канал. Нийтлэл work stealing байхгүй, цөм хооронд хуваасан төлөв ч байхгүй; нэг цөм бүр өөрийн драйв, буферийн пул болон ажилны хүртээлд эзэлнэ, цөм хооронд зөвхөн мэдээ болон wakeup-ээр л хамтарна.

## Гол онцлог

- Нэгж хамаарал: Хэрэглэгч зөвхөн `use hio::...` бичих; арын болон салбарын пакетуудыг feature статик нэгтгэлээр агуулна, платформын сонголтыг хайрлыг бүрд шийддэггүй.
- Нэг цөм ганц: нэг `Runtime` нэг цөмийг удирдна; ажилд `Send` шаардлагагүй; драйв, буферийн пул болон хүртээл нь цонхил хооронд шилждэггүй.
- Статик платформын alias: `PlatPlatform`, `PlatDriver`, `PlatTopo` нь компиляцийн үед зорилтот системд холбогдох ба бизнесийн код үүгээр мономорфжилт хийнэ; `PlatWake` нь `local_wake`-ийн буцаасан сэрээх handle юм.
- Харварын профайл: `RuntimeBuilder` урьдчилсан тохиргоо болон харварын шалгалтаас эргэлтийн гүн, хүлээх горим, блоклогийн пулын дээд хязгаарыг дүрслэнэ; `Runtime::profile` бодитоор хүчинтэй утгыг тайлбарлана.
- Хоёр горимын оролт: `Runtime::block_on` гараар хөдөлгөх; `#[hio::main]` ба `#[hio::test]` нийлүүлэх үед нэг ястай эсвэл симметрик олон ястай оролтыг нэгтгэнэ.
- Ортгонал онцлогууд: сүлжээ, файл, DNS, TLS, HTTP, дохио, канал, цөм хоорондын mesh тус бүр тусдаа хянагдана; идэвхжээгүй давхарга хамаарлын зургийн олдгүй.
- Нян машин фасад: `target_os = "none"` дор `#![no_std]` + `alloc`-оор компилицлэгдэнэ; салбарын төрлүүдийг хадгалан, хост зориулалтын `Runtime`-ийг хасна.

## Ашиглалт ба интэрфэйс

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Нэг цөмний runtime бүтээх; үйл явдлын эргэлт одоо цонхилд холбогддог.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Ажилд Send шаардлагагүй; Rc, RefCell зэрэг нэг цонхилын төлөвийг авч чадна.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Нэг цөмний runtime

`Runtime::new` дефолт тохиргоогоор бүтээнэ; бэкэнд, профайл эсвэл цөм тогтоолтоор заахыг хүсвэл `RuntimeBuilder` ашиглана.

- `RuntimeBuilder::new`: дефолт `Backend::Auto`, `ProfilePreset::Balanced`, цөм тогтоогохгүй.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue`, `Iocp`; одоо платформ дэмжихгүй эргэлтийг заахад `build` нь `Unsupported` буцаана.
- `preset` / `profile`: профайл сонгох эсвэл дүрсэлсэн `HardwareProfile`-ийг шууд суулгах.
- `pin_cpu` / `pin_li` / `numa_local`: нэг логик цөм, цөмний бүлэг эсвэл ойролцоо NUMA баганад тогтоох.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: цагийн хөрөний шат болон эргэлтийн геометр.
- `build`: `Runtime` бүтээнэ; kernel хүлээгээгүй polling эсвэл бүртгүүллэлт буцаах утга руу шилжнэ, `profile`-оор бодитоор тайлбарлана.

`Runtime` нь дараахыг өгнө:

- `block_on`: одоо цонхилд future-ийг удирдана; орох үед идэвхтэй драйв контекст суулгана.
- `spawn` / `spawn_in`: `!Send` task-уудыг энэ цөмийн scheduler бүлэгт оруулж, хүлээх боломжтой `JoinHandle` буцаана; scheduler бүлэг болон quota тохируулгын хэрэгслүүдийг `hio::rt::tuning`-оос авна.
- `spawn_blocking`: блоклогийн closure-ийг энэ цөмний удаан эхлүүлэгч ажилт цонхилын пулд өгнө.
- `set_group_share` / `group_share`: зохицуулах бүлгийн шударга хувийг тохируулах.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: энэ цөмийн драйв, чадвар, профайл болон wakeup handle-ийг унших.
- `current_driver` / `try_current_driver`: runtime-ийн дотор одоо цөмийн драйвыг авч ирэх.

### Дохи болон Ctrl+C

`hio::signal` нь дохины урсгал, нэг удаах хүлээлт, дахин ачаалал болон хаах шигшүүрүүдийг ил гаргаж, мөн одоогийн гүйцэтгэлийн орчинд далд холбосон Ctrl+C оролтыг санал болгоно. `ShutdownFlag` нь Ctrl+C-г (`watch_ctrl_c_shutdown` нь Unix-ийн `SIGTERM`-ыг мөн багтаана) олон цөм хооронд хуваалцах боломжтой шигшүүрт тэмдэглэдэг; хүлээж чадахгүй фреймийн циклүүд фрейм бүрийн хооронд `hit`-ийг лавлахад л хангалттай.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Гүйцэтгэлийн орчноос гадуур дуудвал алдаа буцааж, дахин false болгож хураахгүй.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Терминалыг сэргээж, дэлгэцийн хуваарийг хэвлээд гарна.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: шигшүүр үүсгэх, лавлах, дохины төрлийг унших, гараар тохируулах болон буцаан цэвэрлэх.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: одоогийн гүйцэтгэлийн орчин дээр тус тус Ctrl+C болон хаах дохиог хянаж, ирсэн дохиог бэлэн шигшүүрт тэмдэглээд ар талын `SignalWatch`-ыг буцаана; гүйцэтгэлийн орчноос гадуур дуудвал алдаа буцаана.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: анхны дохио ирэхэд нэг удаа коллбэк гүйцэтгэнэ, даалгавар нь одоогоор ч одоогийн гүйцэтгэлийн орчинд харьяалагдсаар байна.

`SignalWatch`-ыг хаяхад зөвхөн гар баригчийг таслана, хянах даалгавар нь гүйцэтгэлийн орчинтой хамт үргэлжилнэ; цуцлах шаардлагатай бол түүний `abort`-ыг дуудна.

### Тогтмол буфер

`hio::fs` нь backend-ийн аль хэдийн хэрэгжүүлсэн бүртгэгдсэн буферын уншилт/бичилтийг ил гаргадаг бөгөөд дуудагч тал `io_uring` төрлийг нэрлэх шаардлагагүй:

- `fixed_buf`: одоогийн драйвер тогтмол бүртгэгдсэн буфертэй эсэх; `epoll`, `kqueue`, IOCP нь `false` буцаана, bare metal дээр энэ бүлгийн фасад байхгүй.
- `register_buf_li` / `unregister_buf_li`: нэг хэсэг тасралтгүй санах ойг тогтмол буфер болгон бүртгэх; бүртгэлтийн хугацаанд энэ санах ойг чөлөөлөх эсвэл дахин хуваарилахыг хориглоно.

Бүртгэсний дараа ердийн `read_at` / `write_at` нь буфер бүхэлдээ аль нэг бүртгэгдсэн slot дотор байвал автоматаар `READ_FIXED` / `WRITE_FIXED` руу шилжинэ; бүртгэгдсэн slot-оос гадуур байгаа буферууд ердийн замаар үргэлжилнэ. Fixed transfer нь буферын эзэмшлийг дагуулсаар байх ба future цуцлагдсан үед драйвер буферыг гүйцэтгэл дуустал хадгалдаг тул нэмэлт raw pointer интерфэйс шаардлагагүй. Бүртгэл амжилтгүй болох нийтлэг шалтгаан нь kernel-ийн locked-memory хязгаарлалт юм; энэ үед `fixed_buf` `true` хэвээр байх ба дуудагч тал `register_buf_li`-ийн буцаах утгаар бүртгэлээ үргэлжлүүлэх эсэхийг шийднэ. `unregister_buf_li` нь `unsafe`: бүх fixed transfer дууссаны дараа л бүртгэлээс гаргах ёстой.

### Олон цөм ба макросын оролтын хэсэг

`run_each` нэг цөм бүрд холбогдсон `Runtime` бүтээж, нэг closure-д тэгш хэмт ажиллуулж, эцэст нь цөмний дарааллаар үр дүнг цуглуулна.

```rust
use hio_trait::Placement;

// 4 цөм тус бүр өөрийн индексыг буцаана.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` ба `#[hio::test]` нь [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) -оор `macro` feature-т дахин экспортлогддог. Өгөгдсөн нь `mode = "master"`; `mode = "each"` үед бүрэн яст нь тус бүр нэг хэсгээс ажиллана, 0-р ясны утгыг буцаана.

```rust
use std::io;

// Компиляцийн үед нэг цөмийн оролтын хэсгийг ассемблилнэ.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP сервер

`srv` шинж чанарыг идэвхжүүлбэл `hio::srv` нь `hio_srv`-ийг одоогийн платформын драйверт тогтмол холбож, одоогийн гүйцэтгэлийн орчныг далд авдаг `Server::bind` болон `with_ctrl_c`-ыг санал болгоно:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Хянах хаягийг гүйцэтгэлийн орчны цөмд холбож, Ctrl+C шигшүүрийг мөн хамт суурилна.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: одоогийн гүйцэтгэлийн орчны цөм, ил сүлжээний цөм эсвэл аль хэдийн хянаж буй сокетод холбоно.
- `with_ctrl_c`: зөвхөн `serve`-ээр нэг удаа идэвхжүүлэгддэг Ctrl+C / `SIGTERM` хяналтыг суурилна; `ShutdownFlag::new()`-ыг дамжуулахтай адил.
- `as_inner` / `into_inner`: драйверын параметрүүд нь ил харагддаг `hio_srv::Server`-ийг буцаан авна.
- `with_tls` болон `serve_h3` нь тус тус `srv-tls`, `srv-h3` шинж чанараар нэвтэрдэг.

### Харварын профайл

`ProfilePreset`-д `Balanced`, `Latency`, `Throughput`, `LowMemory` байна. `Runtime::profile` драйв бодитоор хүлээсэн эргэлтийн гүн, `poll_mode`, `napi`, `page_byte` гэх мэтгээ буцаана; kernel хүлээгээгүй хүсэлт буцаах утгаар илэрхийлэгдэнэ, хүссэн утгыг үнэн гэж бичихгүй.

### Модулийн дахин экспорт

`hio::buf`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::cert`、`hio::req`、`hio::srv`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` болон `hio::tty` нь шинж чанарын дагуу хамаатай crate-ийн төрлүүдийг ил гаргана. `hio::rt` нь `Runtime`、`CoreCtx`、`run_each` болон статик платформын товч нэрүүдийг (`PlatWake`-ийг багтаан) санал болгох бөгөөд түүний `tuning` дэд модуль нь цаг удирдлагын бүлэг, түрэмгийлэл болон цөмийн төлөвийн тохируулгыг ил гаргана; `hio::r#trait` нь `DriverCfg`、`PollMode`、`SetupTier` зэрэг арын хэсгийн гэрээг санал болгоно. `hio::time` нь `sleep`、`timeout`、`interval`、`TimerSlot` болон бодит цагийн уншилтыг санал болгоно; `hio::slab` нь орж очих төрлийн холбоотой жагсаалт、`WakerSlot`、`WeakHookList` болон хойшлуулах дарааллыг дахин экспортыг нэмж гаргана; `hio::buf` нь `ManagedBuf` болон пулын хуулбарын примитивүүдийг дахин экспортыг нэмж гаргана; `hio::sync` нь `watch` бүх рүү хуваарилах сувгыг агуулна; `hio::topo` нь топологи илрүүлэлт、ашиглах боломжтой цөмийн жагсаалт болон цөмд холбох үйлдлийг санал болгоно. `hio::tcp` нь мөн `listen`、`listen_reused`、`connect` болон `connect_host`-ийг санал болгоно; `hio::idle` нь `idle` шинж чанарын хүрээнд `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with` болон `idle_set_on`-ыг санал болгоно; `hio::dns` нь `tcp` шинж чанарын хүрээнд `connect_happy` болон `connect_happy_with`-ийг дахин экспортлоно; `hio::tls` нь `TlsSplit`、`TlsReadHalf`、`TlsReadIo`、`TlsWriteHalf` болон `ktls_compiled`-ийг дахин экспортлоно; `hio::cert` нь `cert` шинж чанарын хүрээнд `hio_cert` болон `hio_cert_trait`-ыг нэгтгэн дахин экспортлоно; `hio::signal` нь мөн `ShutdownFlag`、`ReloadFlag`、`PlatSignal`、`PlatControl`、`open_signal`、`open_control`、`watch_reload` болон `watch_ctrl_c*`-ийг санал болгоно. Урсалын контекстийн хандалт болон сэргээгдсэний дараах хукнуудыг crate-ийн үндэснээс нэгэн адил авна: `current_driver`、`current_net_core`、`current_resolver` (түүний `try_` хэлбэрүүд) болон `register_wake_hook` / `unregister_wake_hook`.

## Онцлогийн хяналт

| Онцлог       | Хамт нээх                        | Шинэ чадвар                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Анхнаас      | `macro`, `epoll`, `uring`       | `Runtime`, платформын нэр томьёо, макророор орох цэг болон анхны үйл явдлын эргэлт            |
| `macro`    | гүй                              | `#[hio::main]`、`#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`、`MockRuntimeBuilder`、`run_each_mock` |
| `sync`     | гүй                              | `hio::sync` нэг яст синхрон хэрэглээ                |
| `mesh`     | гүй                              | `hio::mesh` олон ястын диспетчерлэл                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` блоктой ба асинхрон ханга             |
| `net`      | арын `net`                      | `hio::net` сокет суурь                              |
| `tcp`      | `net`                           | `hio::tcp` TCP урсгал ба сонирхол                   |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle`-ийн өндөр нягтралтай завсарлагатай TCP олон тооны хяналт (хэвийн халуун замын зардалгүй) |
| `udp`      | `net`                           | `hio::udp` датаграм ба бүлгийн илгээлт/буцаалт      |
| `uds`      | `net`                           | `hio::uds` Unix бүсийн сокет                        |
| `dns`      | `net`、`udp`、`sync`            | `hio::dns` шийдвэрлэгч                              |
| `fs`       | арын `fs`                       | `hio::fs` асинхрон файл                              |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls`-ийн хэрэглэгчийн талын TLS урсгал                             |
| `cert`     | `tls`、`hio_cert`、`hio_cert_trait` | `hio::cert`-ийн нэг цөмийн динамик гэрчилгээний кэш болон ачааллын гэрээ               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Гэрээлэлтийн дараа сонголтоор ашиглах цөмийн TLS хөнгөлөлт                            |
| `req`      | `tcp`、`dns`、`tls`、`fs`       | `hio::req` HTTP хэрэглэгч                           |
| `req-json` | `req`                           | JSON хүсэлтийн бүдүүр                                  |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP сервер                              |
| `srv-mw`   | `srv`                          | `hio::srv`-ийн ерөнхий HTTP интермэйвер                          |
| `srv-tls`  | `srv`, `tls`                   | Сервер талын TLS гарсан харилцаа                                      |
| `srv-h2`   | `srv`                           | HTTP/2 сервер                                        |
| `srv-h3`   | `srv-tls`, `udp`                | HTTP/3 сервер                                        |
| `srv-cert` | `srv-tls`、`cert`              | SNI-ийн дагуу гэрчилгээг динамик тайлбарладаг TLS сервер                      |
| `signal`   | `hio_signal`, арын `signal`     | `hio::signal` дохионы урсгал                                 |
| `shm`      | `hio_queue`                     | `hio::shm` хуваалцсан санах ой                                  |
| `watch`    | арын `watch`                    | `hio::watch` сан болон mount сонирхол            |
| `proc`     | арын `proc`                     | `hio::proc` дэд процесс                              |
| `tty`      | арын `tty`                      | `hio::tty` терминалын мэдээлэл                       |
| `ext`      | `hio_fs`                       | `hio_fs::ext` файлын системийн өргөтгөлийн тав тухай функцууд                    |
| `bare`     | `hio_bare`                      | барааны арын                                          |
| `full`     | `macro`、`sync`、`mesh`、`chan`、`idle`、`tcp`、`udp`、`uds`、`shm`、`watch`、`ext`、`proc`、`tty`、`signal`、`dns`、`fs`、`tls`、`cert`、`req-json`、`srv-mw`、`srv-h2`、`srv-h3`、`srv-cert` | `srv-h2`/`srv-h3`/`srv-cert`-ийг агуулна, `mock` болон `bare`-ийг агуулахгүй |

`target_os = "none"` дээр `bare`、`net`、`fs`、`watch`、`proc`、`tty` болон `shm` цуулбарыг компиляцилах боломжтой; хост зориулсан `Runtime`, мөн `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` зэрэг хостын түвшний модулууд ашиглах боломжгүй, идэвхжүүлснээр компиляцилагдахгүй (`unresolved import` эсвэл `std` дутуу).
