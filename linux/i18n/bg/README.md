[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Linux-бекендът на изпълняващата среда на hio, реализиран директно върху суровия ядрен интерфейс `io_uring`, предлага на едноядрения изпълнителен цикъл откриване на топология, хибридно събуждане, фиксириани файлови слотове, TCP, ядрен TLS, пакетна UDP обработка и сегментна агрегация, Unix домейн сокове и асинхронни файлови примитиви.

Завършителните ядрени заявки задържат буферната и дескрипторната си състояние до завръщане, докато обикновените системни нишки не принадлежат на нито един кръг. `hio_linux` закрепва инстанса на кръга, слотовете в движение и буферния басейн към едно работно ядро и споделя между нишки само ръкоhvаателя за събуждане `LinuxWake`; събуждането предпочита споделения атомарен флаг за будност, а работните ядра в рамките на един процес могат директно да доставят събития за завършване през кръга за съобщения.

## Основни характеристики

- Без инкапсулация на ядрения интерфейс: записите в опашката за изпращане, записите в опашката за завършване и споделените глави на кръга са картографирани байд по байд към ядрения ABI, верифицирани чрез компилационни твърдения за размер и отмествание, без трети-странни библиотеки за инкапсулация.
- Постепенно преговаряне на функции: инициализацията на кръга отстъпва по знаци `EINVAL` в зависимост от поддръжката на ядрения версия; разпознаването на операции и регистрацията на дескриптори на кръга се активират с максимални усилия и отстъпват към универсалния път при отсъствие.
- Хибридно междукерно събуждане: `LinuxWake` задържа флага за будност, `eventfd` и дескриптора на целевия кръг; когато целевото ядро не е в сън, не се задейства системно обаждане; между работните ядра се предпочита нулево-ръкохватна доставка чрез `IORING_OP_MSG_RING`, а обикновените нишки отстъпват към `eventfd`.
- Асинхронно отказване и осиротяване: при отхвърляне на `OpFuture` в състояние на движение собствеността върху буфера се предава на контекста на слота и се поставя в опашка асинхронното отказване; след забавеното завръщане от ядрото се освобождават буферите, отдадените блокове от буферния кръг или новоприетите дескриптори.
- Еднократно подаване и очакване: буденето на poll и запасеното подаване влизат в ядрото заедно чрез същия `submit_and_wait(1, ...)`, цикълът на очакване вече не заплаща допълнително системно повикване за подаване.
- Повторна употреба на временни буфери: отварянето с кратък път и малките разпръснати-събирателни операции споделят `ScratchPool` в водача, буферът на пътя и таблицата `iovec` се използват повторно по цикли, при бездействие се освобождават с ограничение по запазения максимум.
- Еднократно търсене на слот: събитията за завършване с едно `get_checked_mut` едновременно проверяват генерацията и получават слота, освободените или изтекли завършвания се изхвърлят директно, без повторно търсене в таблицата.
- Синхронно разрушаване: `LinuxFile` и `LinuxSock` споделят едноядрен `Rc<OwnedFd>`, операциите в движение всеки държат клон; `Drop` чрез стандартните `file_drop` / `sock_drop` осъществява безопасно при отмяна освобождаване в извикващия поток, без поръчване на задачи.
- Условно освобождаване при бездействие: `has_dirty_reclaim` става вярно само когато в slab има освобождаеми страници, е регистриран хък за освобождаване или запасният буфер надхвърля запазения максимум, затова цикълът на празно въртене може да блокира неограничено без излишно въртене.
- Ортогонални функционални срезове: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` се управляват всеки независимо при компилация; целевите платформи, различни от Linux, също компилират успешно, като се експортира само `LinuxError`.

## Флакове за функции

| Име на функция                   | Съпоставено активиране                            | Нови възможности                                                                                                                                         |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| По подразбиране (празна функция) | Няма                                              | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                     |
| `net`                            | Няма                                              | Скъсена таблица с фиксирани файлови слотове, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                               |
| `tcp`                            | `net`                                             | Имплементация на `TcpDriver`, управлявано през буферния кръг приемане (включително допълване при `ENOBUFS`) и нулево-копирен запис `SEND_ZC` като резерв |
| `ktls`                           | Няма (изисква едновременното активиране на `tcp`) | Инсталиране на ключове `SOL_TLS` / `TCP_ULP` и `AsKtlsFd`                                                                                                |
| `udp`                            | `net`                                             | Имплементация на `UdpDriver`, пакетна обработка на 64 пакета, GSO/GRO сегментна агрегация и бърз път за неблокиращи серии                                |
| `uds`                            | `net`                                             | Имплементация на `UdsDriver`, асинхронно свързване/изпращане/приемане на `AF_UNIX` пътни и абстрактни именни пространства                                |
| `fs`                             | Няма                                              | `LinuxFile`, `FsDriver` точни четене/запис, `O_DIRECT`, `fsync`/`fdatasync`, предварително резервиране и управление на директории                        |

При едновременното активиране на `fs` и `tcp`, `LinuxDriver` допълнително имплементира `SendFileDriver`, използвайки басейн от тръби за нулево-копирен трансфер от файл до сок през `splice`.

## Разпределение на файловете

- `src/lib.rs`: организация на модулите, управление на функции и публични експорти от кореня на crate.
- `src/error.rs`: `LinuxError` и конверсия към `io::Error`.
- `src/topo.rs`: `LinuxTopo` разрешаване на топологията (спазване на квоти на cgroup/cpuset) и `LinuxClock`.
- `src/uring/abi.rs`: ядрени структури, константи, `op_code` и обвивки за системни обаждания на `io_uring`.
- `src/uring/ring.rs`: споделена памет на кръга, изместване на показалеца за изпращане и завършване.
- `src/uring/mod.rs`: имплементация на събитийния цикъл за `LinuxPlatform` и `LinuxDriver`.
- `src/wake.rs`: атомарен флаг за будност, `eventfd` и имплементация на събуждане през кръга за съобщения `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` машина за състояния на отказване/рекламиране и примитиви за изтичане на време.
- `src/net.rs`: скъсени фиксирани файлови слотове, `LinuxSock`, `UnboundSock`, `LinuxBufPool` и `NetDriver`.
- `src/bufring.rs`: регистрирано в ядрото буферен кръг `PbufRing` и реклама на слотове.
- `src/tcp.rs`: `TcpDriver`, векторно в/из и изграждане на връзка през `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: управлявано приемане, самотерапия при `ENOBUFS` в буферния кръг и нулево-копирно изпращане `SEND_ZC`.
- `src/ktls.rs`: структурни описания за `SOL_TLS` ключове и `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, кодироване/декодироване на GSO/GRO контролни съобщения и автоматичен резервен път при неподдържани ядра.
- `src/uds.rs`: `UdsDriver` и реклама на приети дескриптори за осиротели се връзки.
- `src/fs.rs`: `LinuxFile` и `FsDriver` пълен асинхронен набор от файлови, директорийни и синхронни примитиви.
- `src/splice.rs`: управление на басейн от тръби и `SendFileDriver`.
- `examples/wake_cancel.rs`: демонстрация за междонишко събуждане, асинхронни нищооперации и връщане на буфер при изтичане на време.

## Използване и интерфейс

Следното пълно работещо съответствие отговаря на `examples/wake_cancel.rs`:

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

### Базов драйвер и междукерно събуждане

- `LinuxPlatform` имплементира `Platform`, създавайки през `new_driver` обект `Rc<LinuxDriver>` привързан към текущата нишка и прехвърляем между нишки `LinuxWake`.
- `LinuxDriver` реализира `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) и осигурява `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, както и методи за наблюдение на състояние (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` имплементира `RemoteWake`; `wake` е за обикновени нишки, а `wake_from_core` при нишка, притежаваща драйвъра, предпочита директна доставка през кръга за съобщения.
- `op_code` експонира константи за `io_uring` кодове на операции, използвани от вътрешните проби.

### Откриване на топология и часовник

- `LinuxTopo` имплементира `Topology`, като чете системните CPU, NUMA възли, групи за хиперпоток и ограниченията на cpuset/cgroup, осигурявайки привързване на ядра чрез афинитет.
- `LinuxClock` имплементира `Clock`; `mono_now_ns` връща монотонен наносекунден белег за времето.
- `platform::IS_NATIVE` посочва дали текущата компилация е насочена към Linux платформа.

### Универсални сокове и фиксирана файлова таблица

Изисква активирането на функцията `net`.

- `UnboundSock` обвива горен ниво соков дескриптор, не привързан към конкретен `io_uring` кръг (имплементира `AsRawFd` и `AsFd`; `domain` / `sock_type` показват протоколовото семейство и типа), и може да бъде преместен към целевото ядро чрез `sock_adopt`.
- `LinuxSock` има прикачен опционален индекс на фиксиран файлов слот (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); при унищожаване на собствеността слотът се дерегистрира автоматично и дескрипторът се затваря.
- `LinuxBufPool` и `LinuxManagedBuf` предоставят приемни буфери, управлявани по странична арена; поддържа регистрация в ядрения буферен кръг (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` реализира `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, стандартният `sock_drop`) и осигурява фиксирано наблюдение на файловата таблица и poll интерфейс (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP транспорт и ядрено криптиране

- След активиране на функцията `tcp`, `LinuxDriver` имплементира `TcpDriver`, обхващащ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (с поддръжка на TFO връзка), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`.
- При едновременното активиране на `tcp` и `ktls` се експортират `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, константи `TLS_CIPHER_*` и семейството от структури `TlsCryptoInfo`; `LinuxSock` предоставя наличното `AsKtlsFd` за инжектиране на изпращащи/приемащи ключове в ядрото.

### UDP пакетна обработка и сегментна агрегация

Изисква активирането на функцията `udp`.

- `LinuxDriver` имплементира `UdpDriver`, включващ синхронна конфигурация (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхронно единично и пакетно в/из (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) и неблокиращи бързи пътища (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Лимитът на единична партия е 64 датаграми; лимитът на GSO натоварване на пакет се събира към 65507 байта за IPv4 / 65487 байта за native IPv6 (връща 1 при неуспех или деградиране на `gso_max_seg` проба); когато ядрото не поддържа `UDP_SEGMENT` или е надвишен лимитът, се извършва автоматично разделяне или превключване към пътя на `sendmmsg` за изпращане.

### Unix домейн сокове

Изисква активирането на функцията `uds`.

- `LinuxDriver` имплементира `UdsDriver`, предлагайки `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`, с поддръжка на сокове по път и в абстрактни именни пространства.

### Файлови операции и нулево-копирно изпращане

- При активирано `fs` се експортира `LinuxFile` (`raw_fd` и `AsRawFd`), `LinuxDriver` реализира `FsDriver` и осигурява детекция на `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` и `SyncMode::Barrier` минават през `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, стандартният `file_drop`, както и `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- При едновременното активиране на `fs` и `tcp`, `LinuxDriver` имплементира `SendFileDriver::send_file_raw`, кесири парни тръби вътре в ядрото и асинхронно пренася файлови интервали към потокови сокове през `splice`.

### Кръстосана компилация за не-Linux

За целеви платформи, различни от Linux, драйвери, мрежови и файлови типове не се експортират; запазват се само `LinuxError` и `From<LinuxError> for io::Error`, осигурявайки на горните работни пространства възможност за кръстосана компилация и проверка в среди като macOS, Windows и др.
