# hio_idle

Слой массового опроса высокоплотных простаивающих TCP-соединений в hio: сворачивает ожидание простоя огромного числа длинных соединений из модели «один асинхронный task на соединение» в единую страницевую таблицу и пакетный многоканальный I/O уровня ОС.

На горячем пути обычного занятого соединения `TcpStream` не вводится ни один feature-gate, ни один лишний байт; лишь после помещения неактивного соединения в `IdleTcpSet<D, T>` нативный socket и необязательные инлайновые метаданные `T` упаковываются постранично, а короткие кадры обслуживаются быстрым путём `try_recv` / `try_send` / `rearm` без депаркинга и без аллокаций task.

## Реальное сравнение потребления памяти

Используется изолированный набор тестов [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (включая `CountingAlloc` — глобальную статистику кучи и сэмплирование RSS ОС; все рантаймы проверяются одинаковым двусторонним эхо-XOR-дайджестом):

Linux x86_64 (`sea` Ubuntu, 20 000 простаивающих соединений, 8 портов прослушивания):

| Модель рантайма | Дельта кучи в простое (КиБ) | Пиковая дельта кучи (КиБ) | Выделение кучи на соед. (Б) | Дельта RSS в простое (КиБ) | Освобождение кучи при полном закрытии |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (task на соед. + буфер 4 КиБ) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (безбуферное `readable` на соед.) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (безбуферный task на соед.) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, без task на соед.)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (локальная машина, 2000 простаивающих соединений, 8 портов прослушивания):

| Модель рантайма | Дельта кучи в простое (КиБ) | Пиковая дельта кучи (КиБ) | Выделение кучи на соед. (Б) | Дельта RSS в простое (КиБ) | Освобождение кучи при полном закрытии |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

При масштабе 20 000 соединений пользовательское выделение кучи в простое у `hio-idle` составляет всего 1/305 от `tokio-buf` и 1/48 от `tokio-readable`; после спада пиковой нагрузки на статическое простое освобождается более 98 % транзиторной кучи.

## Ключевые решения

- Компактное хранилище слотов: `ParkedUnix<()>` — ровно 8 байт, `ParkedWin<()>` — не более 40 байт; благодаря `PagedGenSlab<T>` с `[MaybeUninit<T>; 64]` без дискриминатора и `hole_li` $O(1)$-перезаполнением дыр после пакетного паркинга соединений не сохраняются ни рамки task, ни приёмные буферы.
- Linux (`epoll_ctl_mod`): встроенный дескриптор `epoll` в паре с `EPOLLONESHOT`; `clear_read_ready` вызывает повторную дренировку только при фактическом очищении кэшированного флага готовности; на горячих путях `io_uring` и `epoll` обычных соединений — нулевые изменения и нулевые проверки.
- macOS (пакетный rearm через `EV_ONESHOT`): встроенный `kqueue` регистрируется как single-shot, при срабатывании ядро автоматически снимает регистрацию; изменения `rearm` накапливаются в батч и отправляются одним пакетом при следующем `kevent64`; при `close` fd закрывается напрямую, без системного вызова `EV_DELETE`.
- Windows (выровненный по 512 Б `WakePage` + нулевой зонд): используется `WSARecv` на ноль байт без буфера через IOCP (`ZeroRecvArm` / `ZeroRecvOwner`), не блокирующий непагинируемые пулы памяти; каждые 64 слота делят один 512-байтный выровненный `WakePage`; `RawWaker` по строгому источнику указателя маскирует младшие 9 бит, добираясь до базового адреса страницы и проверяя поколение, что исключает dangling `Waker` и ABA。
- Инлайновый быстрый путь: `try_recv`, `try_send`, `rearm` выполняют неблокирующий обмен и переустановку прямо в паркованном слоте; короткие ответы на запросы не вызывают депаркинга, повторного опроса и повторной регистрации.
- Возврат на уровне страниц: после освобождения целой страницы через `close` или `unpark` вызывается `reclaim_idle()`, синхронно возвращающая полностью пустые страницы `Slab` и Windows `WakePageHandle` обратно в аллокатор.

## Feature gates

- Сборка по умолчанию: компилируется только текущая хост-платформа и подпорка `PagedGenSlab`.
- `mock`: включает детерминированный backend в памяти `MockIdleSet` для кроссплатформенных тестов без ядра и примеров.

## Структура файлов

- `src/lib.rs`: контракты `IdleKey`, `IdleEvent`, `IdlePollDriver` и единая точка входа `IdleTcpSet<D, T>`.
- `src/unix.rs`: общие для Linux и macOS 8-байтный `ParkedUnix<T>`, биты состояния и основной цикл `UnixPoller`.
- `src/linux.rs`: `LinuxIdleSet<T>` на основе вложенного `epoll`.
- `src/macos.rs`: `MacIdleSet<T>` на основе `EV_ONESHOT` и пакетной очереди rearm.
- `src/windows.rs`: выровненный по 512 Б `WakePage`, guard отмены `ZeroRecvOwner` и `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` под feature `mock`.
- `examples/basic.rs`: полноценный запускаемый пример: паркинг, ожидание готовности, депаркинг с чтением и возврат страниц.

## Использование и интерфейс

Приведённый ниже полный запускаемый пример соответствует `examples/basic.rs`:

```rust
//! Минимальный пример: парковка простаивающих TCP-соединений в `IdleTcpSet`.

use std::{net::SocketAddr, rc::Rc};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_idle::{IdleEvent, IdleKey, idle_set};
use hio_mock::MockDriver;
use hio_net::{NetCore, Unbound};
use hio_tcp::TcpStream;
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, NetDriver, SockCfg, SockType, TcpDriver,
};

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(driver);

  exec.block_on(async move {
    let listener = {
      let unbound = core
        .driver()
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open listener");
      let sock = core.driver().sock_adopt(unbound).expect("adopt listener");
      let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback");
      core.driver().tcp_bind(&sock, addr).expect("bind");
      core.driver().tcp_listen(&sock, 16).expect("listen");
      sock
    };
    let addr = core.driver().tcp_local_addr(&listener).expect("local addr");

    let mut client = TcpStream::connect(core.clone(), addr)
      .await
      .expect("connect");
    let (raw, _) = core
      .driver()
      .tcp_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = TcpStream::from_unbound(core.clone(), Unbound::from_raw(raw)).expect("adopt");

    let mut set = idle_set(core).expect("idle set");
    let key = set.park(server).map_err(|(_, err)| err).expect("park");

    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        key: IdleKey::from_u64(0),
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait_ready");
      assert_eq!(cnt, 1);
      assert_eq!(out[0].key, key);
      let mut sock = set.unpark(out[0].key).expect("unpark");
      let (res, buf) = sock.read(vec![0u8; 4]).await;
      let n = res.expect("read");
      assert_eq!(&buf[..n], b"hi");
      set.reclaim_idle();
    });

    yield_now().await;
    let (res, _) = client.write(b"hi".to_vec()).await;
    res.expect("write");
    waiter.await.expect("join");
  });
}
```
