# hio

Цонхил бүрт нэг цөмийн асинхрон runtime фасад. Апп зөвхөн энэ нэг crate-д л хамаарна; платформын бэкэндийг компиляцийн үед статикээр сонгоно: Linux-д io_uring эсвэл epoll, macOS-д kqueue, Windows-д IOCP, наян машинд самбарын өгдөг completion ring ашиглагдана.

Давхарга бүр шаардлагаар идэвхждэг: сүлжээ (TCP/UDP/UDS), файл, DNS, TLS, HTTP хэрэглэгч, дохио, таймер, цөм хоорондын зохицуулалт болон канал. Нийтлэл work stealing байхгүй, цөм хооронд хуваасан төлөв ч байхгүй; нэг цөм бүр өөрийн драйв, буферийн пул болон ажилны хүртээлд эзэлнэ, цөм хооронд зөвхөн мэдээ болон wakeup-ээр л хамтарна.

## Гол онцлог

- Нэг хамаарал: апп зөвхөн `use hio::...` бичнэ; бэкэнд ба салбарын багыг онцлогийн статик ассемблиар тохируулна; платформын сонголт тунш дуудлагад шилждэггүй.
- Нэг цөм ганц: нэг `Runtime` нэг цөмийг удирдна; ажилд `Send` шаардлагагүй; драйв, буферийн пул болон хүртээл нь цонхил хооронд шилждэггүй.
- Статик платформын алиас: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` компиляцийн үед зорилтот системд холбогдоно; бизнес код үүний дагуу монофороз болно.
- Харварын профайл: `RuntimeBuilder` урьдчилсан тохиргоо болон харварын шалгалтаас эргэлтийн гүн, хүлээх горим, блоклогийн пулын дээд хязгаарыг дүрслэнэ; `Runtime::profile` бодитоор хүчинтэй утгыг тайлбарлана.
- Хоёр горимын оролтын хэсэг: `Runtime::block_on` гараар удирдах; `#[hio::main]` ба `#[hio::test]` компиляцийн үед нэг цөм эсвэл тэгш олон цөмийн оролтыг ассемблилнэ.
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
- `spawn` / `spawn_in`: `!Send` ажилыг энэ цөмний зохицуулах бүлэгт хийх; хүлээх боломжит `JoinHandle` буцаана.
- `spawn_blocking`: блоклогийн closure-ийг энэ цөмний удаан эхлүүлэгч ажилт цонхилын пулд өгнө.
- `set_group_share` / `group_share`: зохицуулах бүлгийн шударга хувийг тохируулах.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: энэ цөмийн драйв, чадвар, профайл болон wakeup handle-ийг унших.
- `current_driver` / `try_current_driver`: runtime-ийн дотор одоо цөмийн драйвыг авч ирэх.

### Олон цөм ба макросын оролтын хэсэг

`run_each` нэг цөм бүрд холбогдсон `Runtime` бүтээж, нэг closure-д тэгш хэмт ажиллуулж, эцэст нь цөмний дарааллаар үр дүнг цуглуулна.

```rust
use hio_trait::Placement;

// 4 цөм тус бүр өөрийн индексыг буцаана.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` ба `#[hio::test]` нь [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) -г `macro` онцлог дээр дахин экспортилжээ. Дефолт `mode = "master"`; `mode = "each"` үед нэг цөм бүр нэг хэсэг ажиллуулж, 0-р цөмийн утгыг буцаана.

```rust
use std::io;

// Компиляцийн үед нэг цөмийн оролтын хэсгийг ассемблилнэ.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Харварын профайл

`ProfilePreset`-д `Balanced`, `Latency`, `Throughput`, `LowMemory` байна. `Runtime::profile` драйв бодитоор хүлээсэн эргэлтийн гүн, `poll_mode`, `napi`, `page_byte` гэх мэтгээ буцаана; kernel хүлээгээгүй хүсэлт буцаах утгаар илэрхийлэгдэнэ, хүссэн утгыг үнэн гэж бичихгүй.

### Модулийн дахин экспорт

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ба `hio::tty` нь онцлогийн дагуу харгалзах crate-ийн төрлүүдийг илэрхийлнэ. `hio::time` нь `sleep`, `timeout`, `interval` өгнө; `hio::topo` нь топологийн шалгалт, ашиглах боломжит цөмний жагсаалт болон цөм тогтоолтыг өгнө.

## Онцлогийн хяналт

| Онцлог       | Хамт нээх                        | Шинэ чадвар                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Дефолт       | `macro`                         | `Runtime`, платформын алиас ба макросын оролтын хэсэг  |
| `macro`    | Үгүй                            | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | Үгүй                            | `hio::sync` нэг цөмний синхрон примоор                |
| `mesh`     | Үгүй                            | `hio::mesh` цөм хоорондын зохицуулалт                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` блоклог болон асинхрон канал              |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | Бэкэнд `net`                    | `hio::net` сокет суурь                                 |
| `tcp`      | `net`                           | `hio::tcp` TCP урсгал ба сонсогч                      |
| `udp`      | `net`                           | `hio::udp` датаграм болон бүтэн багцаар илгээх/авалт  |
| `uds`      | `net`                           | `hio::uds` Unix domain socket                          |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` загасагч                                   |
| `fs`       | Бэкэнд `fs`                    | `hio::fs` асинхрон файл                                |
| `tls`      | `hio_tls/ktls`                 | `hio::tls` TLS урсгал                                  |
| `req`      | `tcp`, `dns`, `tls`, `fs`     | `hio::req` HTTP хэрэглэгч                              |
| `req-json` | `req`                           | JSON хүсэлтийн бүдүүр                                  |
| `signal`   | `hio_signal`                    | `hio::signal` дохионы урсгал                          |
| `shm`      | `chan`                         | `hio::shm` хуваасан санах ойд                         |
| `watch`    | Бэкэнд `watch`                 | `hio::watch` каталог ба суулгасны сонсогч             |
| `proc`     | Бэкэнд `proc`                  | `hio::proc` дотоод процесс                             |
| `tty`      | Бэкэнд `tty`                   | `hio::tty` терминалын мэдээлэл                         |
| `ext`      | `fs`, `net` өргөтгөл           | Файл болон сокетийн өргөтгөлийн сонголтууд            |
| `pass`     | `uds`                          | Unix domain тодорхойлогчийн дамжуулалт                |
| `bare`     | `hio_bare`                     | Нян машин бэкэнд                                      |
| `full`     | Бүгд                            | Бүрэн ассембли                                        |

`target_os = "none"` нь зөвхөн `bare`, `net`, `fs`, `watch` хэсгийг зөвшөөрдөг: хост зориулалтын `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` нь наян машинд ашиглах боломжгүй; идэвхжүүлэхэд `compile_error!`-оор тодорхой diagnostics гаргана.
