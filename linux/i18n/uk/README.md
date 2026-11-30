[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Linux-бекенд рантайму hio, реалізований безпосередньо на вихідному інтерфейсі ядра `io_uring`, що забезпечує єдиному циклу виконання на ядрі виявлення топології, гібридне пробудження, фіксовані слоти файлів, TCP, ядерний TLS, пакетну обробку UDP та агрегацію сегментів, сокети домену Unix і асинхронні примітиви файлів.

Завершувані запити ядра тримають буфер і стан описників до моменту повернення, а звичайні системні потоки не належать жодному кільцю. `hio_linux` прив'язує екземпляри кілець, активні слоти та пули буферів до одного робочого ядра, спільно між потоками передається лише обробник пробудження `LinuxWake`; пробудження в першу чергу відбувається через спільний атомарний прапорець активності, робоче ядро в тому самому процесі може напряму доставляти події завершення через кільце повідомлень.

## Основні особливості

- Безпроміжний інтерфейс ядра: елементи черги надсилання, елементи черги завершення та спільний заголовок кільця відображаються побайтово відповідно до ABI ядра, перевіряються асертами розміру та зміщення на етапі компіляції, без використання сторонніх бібліотек-обгорток.
- Поступова угода щодо функцій: ініціалізація кільця відмикає прапори `EINVAL` відповідно до рівня підтримки поточною версією ядра; виявлення кодів операцій та реєстрація дескрипторів кільця виконуються з максимальними зусиллями, а за відсутності відповідної підтримки повертаються до універсального шляху.
- Гібридне міждерове пробудження: `LinuxWake` містить прапорець активності, `eventfd` та дескриптор цільового кільця; якщо цільове ядро не в стані сну, системний виклик не запускається; між робочими ядрами перевага надається доставці без дескрипторів через `IORING_OP_MSG_RING`, а звичайні потоки повертаються до `eventfd`.
- Асинхронне скасування та збирання сиріт: `OpFuture` у стані «в обробці» при відкиданні передає право власності на буфер у контекст слота та ставить асинхронне скасування до черги; після відстроченого повернення ядра звільняються буфери, запозичені блоки кільця буферів або нові дескриптори приймання.
- Одноразове очікування подання: пробуждення опитування та тимчасове подання разом передаються в ядро через єдиний `submit_and_wait(1, ...)`, тому цикл очікування не витрачає додатковий системний виклик на подання.
- Повторне використання тимчасового буфера: короткий шлях відкриття та невеликі розкидані збірки спільно використовують `ScratchPool` у драйвері, буфер шляху та таблицю `iovec` повторно використовують за циклами, при вилізі збирають з регульованим обмеженням збереження.
- Одноразовий пошук слота: подія завершення використовує єдиний `get_checked_mut`, що одночасно перевіряє покоління та отримує слот, звільнені або прострочені результати завершення видаляються безпосередньо, без повторного пошуку в таблиці.
- Синхронна деструкція: `LinuxFile` та `LinuxSock` спільно використовують один `Rc<OwnedFd>`, кожен виконання в процесі зберігає свій клон; `Drop` через стандартні `file_drop` / `sock_drop` звільняє ресурси безпечно для припинення у викликаючому потоці, без відкладання завдань в чергу.
- Умовне збирання інактивних ресурсів: `has_dirty_reclaim` становиться правдой лише за наявності віддаваючих сторінок у slab, зареєстрованого загину для збирання або перевищення ліміту збереження тимчасового буфера, тому цикл пустого обертання може блокуватися необмежено, без пустих циклів.
- Ортогональні нарізки функцій: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` компілюються незалежно через окремі гейти; не-Linux цілі все одно компілюються, експортується лише `LinuxError`.

## Гейтування функцій

| Назва функції          | Підключає разом                             | Нові можливості                                                                                                                              |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Типово порожня функція | Немає                                       | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                         |
| `net`                  | Немає                                       | Розріджена таблиця фіксованих слотів файлів, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                   |
| `tcp`                  | `net`                                       | Реалізація `TcpDriver`, кероване кільцем буферів приймання пакетів (з поповненням при `ENOBUFS`) та відкат безкопіювального запису `SEND_ZC` |
| `ktls`                 | Немає (потрібне одночасне увімкнення `tcp`) | Встановлення ключів `SOL_TLS` / `TCP_ULP` та `AsKtlsFd`                                                                                      |
| `udp`                  | `net`                                       | Реалізація `UdpDriver`, пакетний обмін до 64 пакетів, агрегація сегментів GSO/GRO та неблокувальний швидкий шлях для сплесків                |
| `uds`                  | `net`                                       | Реалізація `UdsDriver`, асинхронне встановлення з'єднань та обмін через сокети шляху `AF_UNIX` і абстрактного простору іменування            |
| `fs`                   | Немає                                       | `LinuxFile`, `FsDriver` з точковим читанням/записом, `O_DIRECT`, `fsync`/`fdatasync`, преалокацією та керуванням каталогами                  |

При одночасному увімкненні `fs` та `tcp` `LinuxDriver` додатково реалізує `SendFileDriver`, виконуючи безкопіювальну передачу з файлу в сокет через `splice` за допомогою пулу конвеїв.

## Структура файлів

- `src/lib.rs`: організація модулів, гейтування функцій та публічний експорт кореня crate.
- `src/error.rs`: `LinuxError` та перетворення на `io::Error`.
- `src/topo.rs`: `LinuxTopo` — аналіз топології (з урахуванням квот cgroup/cpuset) та `LinuxClock`.
- `src/uring/abi.rs`: структурні типи ядра `io_uring`, константи, `op_code` та обгортки системних викликів.
- `src/uring/ring.rs`: мапування пам'яті кільця, просування курсорів надсилання та завершення.
- `src/uring/mod.rs`: реалізація подієвого циклу `LinuxPlatform` та `LinuxDriver`.
- `src/wake.rs`: атомарний прапорець активності, `eventfd` та реалізація пробудження через кільце повідомлень `LinuxWake`.
- `src/cancel.rs`: станова машина скасування та збирання для `UringOp` і `OpFuture` і примітиви виходу за встановленим часом.
- `src/net.rs`: розріджені фіксовані слоти файлів, `LinuxSock`, `UnboundSock`, `LinuxBufPool` та `NetDriver`.
- `src/bufring.rs`: зареєстроване ядром кільце буферів `PbufRing` та збирання слотів.
- `src/tcp.rs`: `TcpDriver`, векторний обмін та встановлення з'єднання `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: кероване приймання пакетів, самовідновлення кільця буферів при `ENOBUFS` та безкопіювальне надсилання `SEND_ZC`.
- `src/ktls.rs`: структурні типи ключів `SOL_TLS` та `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, кодування/розкодування контрольних повідомлень GSO/GRO та автоматичний відкат за недоступності ядра.
- `src/uds.rs`: `UdsDriver` та збирання дескрипторів приймання сиротських з'єднань.
- `src/fs.rs`: `LinuxFile` та повний набір асинхронних примітивів файлів, каталогів і синхронізації `FsDriver`.
- `src/splice.rs`: пулове керування конвеями та `SendFileDriver`.
- `examples/wake_cancel.rs`: демонстрація міждеробного пробудження, асинхронної порожньої операції та повернення буфера за закінченням таймауту.

## Використання та інтерфейси

Нижче наведено повний приклад, що відповідає `examples/wake_cancel.rs`:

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

### Базовий драйвер та міждерове пробудження

- `LinuxPlatform` реалізує `Platform`; через `new_driver` створює `Rc<LinuxDriver>`, прив'язаний до поточного потоку, та `LinuxWake`, який можна передавати між потоками.
- `LinuxDriver` реалізує `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) та пропонує `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` і методи стеження за станом (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` реалізує `RemoteWake`; `wake` призначений для звичайних потоків, `wake_from_core` при утриманні драйвера викликуючим потоком надає перевагу безпосередній доставці через кільце повідомлень.
- `op_code` відкриває константи кодів операцій `io_uring`, що використовуються внутрішніми зондами.

### Виявлення топології та годинник

- `LinuxTopo` реалізує `Topology`; читає CPU системи, вузли NUMA, групи гіперпотоку та обмеження cpuset/cgroup і надає прив'язку афінітивності ядер.
- `LinuxClock` реалізує `Clock`; `mono_now_ns` повертає монотонну наносекундну часову мітку.
- `platform::IS_NATIVE` вказує, чи сучасна збірка призначена для платформи Linux.

### Універсальні сокети та таблиця фіксованих файлів

Потребує увімкнення функції `net`.

- `UnboundSock` інкапсулює базовий дескриптор сокета, не прив'язаний до конкретного кільця `io_uring` (реалізує `AsRawFd` та `AsFd`; `domain` / `sock_type` дозволяють переглянути родину протоколу та тип); переноситься на цільове ядро через `sock_adopt`.
- `LinuxSock` містить опційний індекс фіксованого слота файлу (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); при знищенні власника автоматично скасовує реєстрацію слота та закриває дескриптор.
- `LinuxBufPool` та `LinuxManagedBuf` забезпечують буфери приймання з керуванням через арени сторінок; підтримують реєстрацію кільця буферів ядра (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` реалізує `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, стандартний `sock_drop`) та пропонує інтерфейси стеження за стабільним зображенням файлів та опитування (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP-транспорти та шифрування ядра

- Після увімкнення функції `tcp` `LinuxDriver` реалізує `TcpDriver`, що охоплює `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (з підтримкою встановлення з'єднання TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` та `tcp_shutdown`.
- При одночасному увімкненні `tcp` та `ktls` експортуються `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, константи `TLS_CIPHER_*` та структурні типи серії `TlsCryptoInfo`; `LinuxSock` надає `AsKtlsFd` для ін'єкції ключів приймання/надсилання в ядро.

### Пакетна обробка UDP та агрегація сегментів

Потребує увімкнення функції `udp`.

- `LinuxDriver` реалізує `UdpDriver`, що включає синхронне налаштування (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхронне приймання/надсилання одиночних пакетів і партій (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) та неблокувальні швидкі шляхи (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ліміт на одну партію — 64 датаграми; максимальний розмір вантажу одного пакета GSO обмежується родиною протоколу: 65507 байт для IPv4 / 65487 байт для нативного IPv6 (пробник `gso_max_seg` повертає 1 у разі невдачі або деградації); якщо ядро не підтримує `UDP_SEGMENT` або виникає помилка перевищення ліміту, виконується автоматичний розріз або перемикання на шлях `sendmmsg`.

### Сокети домену Unix

Потребує увімкнення функції `uds`.

- `LinuxDriver` реалізує `UdsDriver`, що надає `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` та `uds_shutdown`; підтримує сокети шляхів та абстрактного простору іменування.

### Файлові операції та безкопіювальне надсилання

- Після увімкнення функціональності `fs` експонується `LinuxFile` (`raw_fd` та `AsRawFd`), `LinuxDriver` реалізує `FsDriver`, пропонує обстеження `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (які для `SyncMode::Data` та `SyncMode::Barrier` виконують `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, стандартний `file_drop`, а також `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- При одночасному увімкненні `fs` та `tcp` `LinuxDriver` реалізує `SendFileDriver::send_file_raw`, кешує парні конвеї в межах ядра та асинхронно транспортує файлові інтервали до потокового сокета через `splice`.

### Хрестова збірка для не-Linux

Для не-Linux цілей не експортуються типи драйверів, мережі та файлів; зберігаються лише `LinuxError` та `From<LinuxError> for io::Error`, що гарантує завершення кросплатформеної компіляції та перевірки на вищому рівні робочих просторів у середовищах macOS, Windows тощо.
