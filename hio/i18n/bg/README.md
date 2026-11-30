# hio

Асинхронна runtime фасада на потока-по-ядро. Приложението зависи само от този crate; платформеният backend се избира статично в момента на компилация: Linux – io_uring или epoll, macOS – kqueue, Windows – IOCP, bare-metal – completion ring, предоставен от платката.

Всеки слой се активира при необходимост: мрежа (TCP/UDP/UDS), файлове, DNS, TLS, HTTP клиент, сигнали, таймери, междукерно планиране и канали. Няма глобално work-stealing, нямасподелено състояние между ядра; всяко ядро притежава собствен драйвър, пул от буфери и опашка от задачи, а междукерното сътрудничество е само чрез съобщения и събуждания.

## Основни характеристики

- Единична зависимост: приложението пише само `use hio::...`; backends и доменни пакети се събират статично чрез функции, изборът на платформа не се реализира при всяко викване.
- Ексклузивно по ядро: един `Runtime` управлява едно ядро, задаките не изискват `Send`; драйвърът, пулът от буфери и опашките не пресичат потоци.
- Статични платформени алиаси: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` се привличат към целевата система в момента на компилация, бизнес кодът се мономорфизира съответно.
- Апаратурни профили: `RuntimeBuilder` извлича дълбочина на пръстен, режим на изчакване и горна граница на блокиращия пул от претестове и хардуерно откриване; `Runtime::profile` докладва действителните стойности.
- Двустойностен вход: `Runtime::block_on` за ръчно управление, `#[hio::main]` и `#[hio::test]` събират едноядрен или симетричен многоядрен вход в момента на компилация.
- Ортогонални функции: мрежа, файлове, DNS, TLS, HTTP, сигнали, канали, междукерна мрежа – всяка се контролира отделно; неактивирани слоеве не влизат в графа на зависимостите.
- Bare-metal фасада: при `target_os = "none"` се компилира с `#![no_std]` + `alloc`, запазват се доменните типове, премахва се хост-специфичният `Runtime`.

## Използване и интерфейс

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Създаване на едноядрен runtime; цикълът на събитията е обвързан с текущия поток.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Задаките не изискват Send; могат да улавят еднопоточни състояния като Rc и RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Едноядрен runtime

`Runtime::new` се изгражда с по подразбиране; когато трябва да се посочи backend, профил или CPU привличане, се използва `RuntimeBuilder`.

- `RuntimeBuilder::new`: по подразбиране `Backend::Auto`, `ProfilePreset::Balanced`, без привличане към ядро.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` и `Iocp`; посочване на цикъл, неподдръжан от текущата платформа, води до `Unsupported` от `build`.
- `preset` / `profile`: избор на профил или директно инсталиране на изведено `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: привличане към едно логично ядро, група ядра или най-близкия NUMA възел.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: тик на часовниковото колело и геометрия на пръстена.
- `build`: създава `Runtime`; отказани от ядрото полинги или регистрации се откатват, а `profile` докладва вярно.

`Runtime` предоставя:

- `block_on`: управлява future в текущия поток, инсталира активен контекст на драйвъра по време на влизане.
- `spawn` / `spawn_in`: поставя `!Send` задачи в планиращата група на текущото ядро, връща изчакващ `JoinHandle`.
- `spawn_blocking`: предава блокиращи затварящи функции в лениво стартирания пул от работни потоци на текущото ядро.
- `set_group_share` / `group_share`: настройка на справедливата част на планиращата група.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: четене на драйвър, способности, профил и хендъл на събуждане за текущото ядро.
- `current_driver` / `try_current_driver`: извличане на драйвъра на текущото ядро вътре в runtime-а.

### Многоядро и макросен вход

`run_each` създава обвързан `Runtime` за всяко ядро, изпълнява симетрично същата затваряща функция и накрая събира резултатите по поред на ядрата.

```rust
use hio_trait::Placement;

// 4 ядра, всяко връща своя индекс.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` и `#[hio::test]` се преизвозват от [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) при функцията `macro`. По подразбиране `mode = "master"`; при `mode = "each"` всяко ядро изпълнява по едно копие и връща стойността на ядро 0.

```rust
use std::io;

// Компилиране на едноядрен вход.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Апаратурни профили

`ProfilePreset` има `Balanced`, `Latency`, `Throughput` и `LowMemory`. `Runtime::profile` връща дълбочина на пръстен, `poll_mode`, `napi`, `page_byte` и др., действително приети от драйвъра; отказани от ядрото заявки се появяват като резервни стойности, а не като факт.

### Преизвозване на модули

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` и `hio::tty` излагат типовете на съответните crate-ове според функциите. `hio::time` предоставя `sleep`, `timeout` и `interval`; `hio::topo` предоставя откриване на топология, списък на достъпните ядра и CPU привличане.

## Контрол чрез функции

| Функция       | Включва заедно                        | Нови способности                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| По подразбиране       | `macro`                         | `Runtime`, платформени алиаси и макросен вход                          |
| `macro`    | Без                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Без                              | `hio::sync` едноядрени синхронни примитиви                             |
| `mesh`     | Без                              | `hio::mesh` междукерно планиране                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` блокиращи и асинхронни канали                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Backend `net`                      | `hio::net` базови сокети                                |
| `tcp`      | `net`                           | `hio::tcp` TCP потоци и слушане                              |
| `udp`      | `net`                           | `hio::udp` данни и масово изпращане/приемане                          |
| `uds`      | `net`                           | `hio::uds` Unix доменни сокети                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` резолвер                                    |
| `fs`       | Backend `fs`                       | `hio::fs` асинхронни файлове                                   |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS потоци                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP клиент                               |
| `req-json` | `req`                           | JSON тяло на заявка                                          |
| `signal`   | `hio_signal`                    | `hio::signal` сигнални потоци                                 |
| `shm`      | `chan`                          | `hio::shm` споделена памет                                  |
| `watch`    | Backend `watch`                    | `hio::watch` наблюдение на директории и монтиране                          |
| `proc`     | Backend `proc`                     | `hio::proc` подпроцеси                                   |
| `tty`      | Backend `tty`                      | `hio::tty` терминална информация                                  |
| `ext`      | Разширения на `fs`, `net`                | Разширени опции за файлове и сокети                                 |
| `pass`     | `uds`                           | Предаване на Unix доменни дескриптори                                    |
| `bare`     | `hio_bare`                      | Bare-metal backend                                             |
| `full`     | Пълно                            | Пълна конфигурация                                             |

`target_os = "none"` разрешава само `bare`, `net`, `fs` и `watch` сектори: хост-специфичният `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` и `mock` не са налични на bare-metal, активирането им дава ясно диагностика чрез `compile_error!`.
