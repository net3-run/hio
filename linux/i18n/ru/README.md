[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Linux-бэкэнд рантайма hio, реализованный непосредственно на примитивном ядровом интерфейсе `io_uring`, предоставляет одноядерному циклу выполнения топологическое обнаружение, гибридное пробуждение, фиксированные слоты файлов, TCP, ядровый TLS, пакетную обработку UDP с агрегацией сегментов, Unix domain socket и асинхронные файловые примитивы.

Завершаемые ядровые запросы удерживают буферы и описательное состояние до возврата, а обычные системные нити не привязаны ни к одному кольцу. `hio_linux` закрепляет экземпляр кольца, висящие слоты и пул буферов за одним рабочим ядром, разделяя между нитями только дескриптор пробуждения `LinuxWake`; пробуждение в первую очередь использует общий атомарный флаг активности, а рабочие ядра одного процесса могут напрямую доставлять события завершения через кольцевой канал сообщений.

## Ключевые особенности

- Нулевая инкапсуляция ядровых интерфейсов: элементы очереди отправки, элементы очереди завершения и заголовок общего кольца маппируются побайтово в соответствии с ABI ядра и валидируются компиляторными утверждениями о размере и смещении, без сторонних библиотек-обёрток.
- Пошаговое согласование возможностей: при инициализации кольца флаги `EINVAL` пересматриваются в зависимости от уровня поддержки версии ядра; зондирование операционных кодов и регистрация описателей кольца выполняются в режиме best-effort с откатом на универсальный путь при отсутствии поддержки.
- Гибридное межъядерное пробуждение: `LinuxWake` содержит флаг активности, `eventfd` и описатель целевого кольца; если целевое ядро не в сонном режиме, системный вызов не выполняется; между рабочими ядрами приоритет отдаётся `IORING_OP_MSG_RING` (нулевой дескриптор доставки), а для обычных нитей используется откат на `eventfd`.
- Асинхронная отмена и сборка осиротевших ресурсов: `OpFuture` при отбрасывании в висящем состоянии передаёт владение буфером контексту слота и ставит в очередь асинхронную отмену; после отложенного возврата из ядра освобождается буфер, заём из буферного кольца или новый дескриптор приёма.
- Единовременное ожидание отправки: пробуждение опроса и отложенная отправка входят в ядро через один вызов `submit_and_wait(1, ...)`; ожидающий раунд более не несёт дополнительных затрат на системный вызов для отправки.
- Повторное использование временного буфера: открытие по короткому пути и малый рассеянный сбор разделяют `ScratchPool` внутри драйвера; буферы пути и таблицы `iovec` переиспользуются между раундами, а при простое изъятие осуществляется с дросселированием по пределу резервирования.
- Единственный поиск слота: события завершения используют один вызов `get_checked_mut` для одновременной проверки поколения и получения слота; уже освобождённые или устаревшие завершения отбрасываются без повторного обращения к таблице.
- Синхронное уничтожение: `LinuxFile` и `LinuxSock` разделяют единое ядро `Rc<OwnedFd>`; операции в полёте удерживают его клон; `Drop` безопасно освобождает в вызывающем потоке через стандартные `file_drop` / `sock_drop` без постановки задач в очередь.
- Условное освобождение при простое: `has_dirty_reclaim` становится истинным лишь при наличии освобождаемых страниц в slab, регистрации хука освобождения или превышении предела резервирования объёмом отложенных буферов, благодаря чему цикл ожидания может блокироваться неограниченно без безпродукного кружения.
- Ортогональные срезы возможностей: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` — независимые флаги компиляции; не-Linux цели компилируются нормально, экспортируя только `LinuxError`.

## Флаги возможностей

| Флаг              | Включает              | Добавляемые возможности                                                                                                                 |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Флаг по умолчанию | Нет                   | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                    |
| `net`             | Нет                   | Разреженная таблица фиксированных файловых слотов, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                        |
| `tcp`             | `net`                 | Реализация `TcpDriver`, управляемый приём пакетов буферным кольцом (включая пополнение при `ENOBUFS`) и откат `SEND_ZC` без копирования |
| `ktls`            | Нет (требуется `tcp`) | Установка ключей `SOL_TLS` / `TCP_ULP` и `AsKtlsFd`                                                                                     |
| `udp`             | `net`                 | Реализация `UdpDriver`, пакетная отправка/приём до 64 пакетов, агрегация GSO/GRO и неблокируемый быстрый путь                           |
| `uds`             | `net`                 | Реализация `UdsDriver`, асинхронное соединение и приём/отправка по путям и абстрактным `AF_UNIX` сокетам                                |
| `fs`              | Нет                   | `LinuxFile`, `FsDriver`, адресное чтение/запись, `O_DIRECT`, `fsync`/`fdatasync`, предварительное выделение и управление каталогами     |

При одновременном включении `fs` и `tcp` `LinuxDriver` дополнительно реализует `SendFileDriver`, используя пул конвейеров для безкопировой передачи файла в сокет через `splice`.

## Размещение файлов

- `src/lib.rs`: организация модулей, флаги возможностей и публичный экспорт корня crate.
- `src/error.rs`: `LinuxError` и преобразование в `io::Error`.
- `src/topo.rs`: топологический разбор `LinuxTopo` (с учётом квот cgroup/cpuset) и `LinuxClock`.
- `src/uring/abi.rs`: структуры, константы, `op_code` и обёртки системных вызовов ядра `io_uring`.
- `src/uring/ring.rs`: маппинг памяти кольца, продвижение курсоров отправки и завершения.
- `src/uring/mod.rs`: реализация цикла событий `LinuxPlatform` и `LinuxDriver`.
- `src/wake.rs`: атомарный флаг активности, `eventfd` и реализация пробуждения через кольцевой канал сообщений — `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` — конечный автомат отмены/сборки и примитивы таймаута.
- `src/net.rs`: разреженные фиксированные файловые слоты, `LinuxSock`, `UnboundSock`, `LinuxBufPool` и `NetDriver`.
- `src/bufring.rs`: ядровое буферное кольцо `PbufRing` и освобождение слотов.
- `src/tcp.rs`: `TcpDriver`, векторный приём/отправка и соединение через `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: управляемый приём, самоисцеление буферного кольца при `ENOBUFS` и безкопировая отправка `SEND_ZC`.
- `src/ktls.rs`: структуры ключей `SOL_TLS` и `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, кодирование/декодирование управляющих сообщений GSO/GRO и автоматический откат на несовместимом ядре.
- `src/uds.rs`: `UdsDriver` и сборка осиротевших дескрипторов приёма соединений.
- `src/fs.rs`: `LinuxFile` и `FsDriver` — полный набор асинхронных файловых, каталожных и синхронных примитивов.
- `src/splice.rs`: пул конвейеров и `SendFileDriver`.
- `examples/wake_cancel.rs`: демонстрация межнитьевого пробуждения, асинхронного no-op и возврата буфера по таймауту.

## Использование и интерфейс

Ниже приведён полный рабочий пример, соответствующий `examples/wake_cancel.rs`:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Базовый драйвер и межъядерное пробуждение

- `LinuxPlatform` реализует `Platform`, создавая через `new_driver` `Rc<LinuxDriver>`, привязанный к текущей нити, и `LinuxWake` для передачи между нитями.
- `LinuxDriver` реализует `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), а также предоставляет `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` и методы наблюдения состояния (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` реализует `RemoteWake`; `wake` используется обычными нитями, а `wake_from_core` при наличии драйвера в вызывающей нити предпочтительно доставляет через кольцевой канал сообщений.
- `op_code` экспортирует константы операционных кодов `io_uring`, используемые внутренними зондами.

### Топологическое обнаружение и часы

- `LinuxTopo` реализует `Topology`: чтение системных CPU, NUMA-узлов, групп гиперпоточности и ограничений cpuset/cgroup, а также привязка к ядрам.
- `LinuxClock` реализует `Clock`; `mono_now_ns` возвращает монотонную метку времени в наносекундах.
- `platform::IS_NATIVE` указывает, скомпилирована ли текущая сборка под Linux.

### Универсальные сокеты и фиксированная файловая таблица

Требуется флаг `net`.

- `UnboundSock` инкапсулирует базовый файловый дескриптор сокета, не привязанный к конкретному кольцу `io_uring` (реализует `AsRawFd` и `AsFd`, `domain` / `sock_type` для просмотра семейства и типа протокола), можно перенести на целевое ядро через `sock_adopt`.
- `LinuxSock` имеет необязательный индекс фиксированного файлового слота (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); при уничтожении владения автоматически deregisters слот и закрывает дескриптор.
- `LinuxBufPool` и `LinuxManagedBuf` предоставляют приёмные буферы, управляемые постранично через арены; поддерживается регистрация буферного кольца ядра (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` реализует `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, стандартный `sock_drop`), а также предоставляет интерфейс наблюдения и опроса фиксированной таблицы файловых дескрипторов (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP-перенос и ядровое шифрование

- При включённом флага `tcp` `LinuxDriver` реализует `TcpDriver`, включая `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (поддержка TFO-соединения), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`.
- При одновременном включении `tcp` и `ktls` экспортируются `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, константы `TLS_CIPHER_*` и структуры серии `TlsCryptoInfo`; `LinuxSock` предоставляет `AsKtlsFd` для вставки ключей отправки/приёма в ядро.

### UDP-обработка пакетами и агрегация сегментов

Требуется флаг `udp`.

- `LinuxDriver` реализует `UdpDriver`: синхронная конфигурация (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхронные одиночные и пакетные приём/отправка (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) и неблокируемый быстрый путь (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Лимит на пакет — 64 датаграммы; максимальная нагрузка GSO на пакет конвергируется по семейству протоколов до 65507 байт для IPv4 и 65487 байт для нативного IPv6 (зонд `gso_max_seg` при неудаче или деградации возвращает 1); если ядро не поддерживает `UDP_SEGMENT` или возвращает ошибку превышения лимита — автоматическое расщепление или переключение на путь `sendmmsg`.

### Unix domain socket

Требуется флаг `uds`.

- `LinuxDriver` реализует `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`, с поддержкой путевых и абстрактных именованных пространств сокетов.

### Файловые операции и безкопировая отправка

- При включённой функции `fs` экспортируется `LinuxFile` (`raw_fd` и `AsRawFd`), `LinuxDriver` реализует `FsDriver`, предоставляя обнаружение `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` и `SyncMode::Barrier` проходят через `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, стандартный `file_drop`, а также `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- При одновременном включении `fs` и `tcp` `LinuxDriver` реализует `SendFileDriver::send_file_raw`, кешируя пары конвейеров внутри ядра и асинхронно перемещая файловые интервалы в потоковый сокет через `splice`.

### Кросс-компиляция не под Linux

На не-Linux целях не экспортируются типы драйверов, сети и файлов; сохраняется только `LinuxError` и `From<LinuxError> for io::Error`, чтобы верхние слои рабочей области могли завершать кроссплатформенную компиляцию и проверки под macOS, Windows и др.
