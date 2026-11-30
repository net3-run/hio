[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Линукс бекенд на hio runtime, директно имплементиран преку суров `io_uring` кернелски интерфејс, обезбедувајќи тополошко откритие, хибридно будеење, фиксирани филотски слотови, TCP, кернелски TLS, UDP батчинг и сегментација/агрегација, Unix доменски сокетови и асинхрони филотски примитиви за еднојадерен извршен циклус.

Комплетирачки кернелски барања држат бафери и дескрипторска состојба до враќањето, а обичните системски нишки не припаѓаат на ниту еден прстен. `hio_linux` ги закрепнува инстанците на прстенот, слотовите во тек и бафер пулсот на еден работен јадер, делејќи само хендл за будеење `LinuxWake`; будеењето приоритетно оди преку споделена атомска ознака за будност, а работниот јадер од иста процес директно ги доставува комплетирачките настани преку порацки прстен.

## Главни карактеристики

- Нула-обвивка кернелски интерфејси: ставки на ред за испорака, ставки на ред за комплетирање и заеднички прстенски заглавија се мапираат по бајт според кернелскиот ABI, верифицирани со компилерски асерции за димензија и поместување, без третострански обвивки-библиотеки.
- Постепено прегодување за функционалности: иницијализацијата на прстенот се повлекува врз `EINVAL` знаци според ниво на подршка на верзијата на кернелот, истражување на опкодички и регистрирање на дескриптори на прстенот се овозможени по можност и се повлекуваат кон генерички пат при недостиг.
- Хибридно мејадерско будеење: `LinuxWake` држи ознака за будност, `eventfd` и дескриптор на целниот прстен; кога целниот јадер не спи, не се тргнува системско повикување, мејадерскиот приоритет оди преку `IORING_OP_MSG_RING` нула-хендл доставка, а обичните нишки се повлекуваат на `eventfd`.
- Асинхрон отказ и осиромено повраќање: `OpFuture` кога се одработи во во-тек состојба ја пренесува сопственоста на баферот на контекстот на слотот и го наредува асинхроното откажување, кернелот поцедува со враќање потоа се ослободува баферот, позајдени блокови на бафер-прстен или нови прифатени дескриптори.
- Едноставно чекање за поднесување: пробудувањето на полнење и задржаното поднесување заедно влегуваат во јадрото преку истата `submit_and_wait(1, ...)` повикување, при што кругот на чекање повеќе не плаќа дополнителен системски повик за поднесување.
- Повторна употреба на привремени буфери: краткото отворање и малиот распнато-соберачки промет го користат заедничкиот `ScratchPool` во драјверот; буферите за пат и `iovec` табелите се повторуваат од круг на круг, а при мировање се отповикуваат со контрола на притисок според горната граница за задржување.
- Едноставно барање слот: настаните за завршување со една `get_checked_mut` истовремено ја потврдуваат генерацијата и го зафаќаат слотот; веќе ослободените или истечените завршувања се фрлаат директно, без повторно пребарување на табелата.
- Синхрон деструкција: `LinuxFile` и `LinuxSock` го делат едноядрениот `Rc<OwnedFd>`, секоја операција во тек на извршување држи клон; `Drop` преку стандардните `file_drop` / `sock_drop` безбедно ослободува на повикателниот нишек, без наредба за задачи.
- Условна отповикување при мировање: `has_dirty_reclaim` се поставува на вистина само кога слабот има отповикливи страници, кога е регистриран хук за отповикување или кога задржаните буфери ја надминуват горната граница за задржување; циклусите на празно текање затоа можат бесконечно да блокираат без празно текање.
- Ортогонални средови на функционалности: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` се компилираат независно со гейт-контрола; целите без Linux сепак се компилираат правилно, изведувајќи само `LinuxError`.

## Функционални гейтови

| Име на функционалност             | Активира заедно             | Нови способности                                                                                                                           |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Подразбрана празna функционалност | Нема                        | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                       |
| `net`                             | Нема                        | Рарки фиксирани филотски слотови, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                            |
| `tcp`                             | `net`                       | Имплементација на `TcpDriver`, бафер-прстен управувано прифаќање (со `ENOBUFS` пополнување) и `SEND_ZC` нула-копирање пишување-повлекување |
| `ktls`                            | Нема (за бара `tcp` заедно) | `SOL_TLS` / `TCP_ULP` клуч-инсталација и `AsKtlsFd`                                                                                        |
| `udp`                             | `net`                       | Имплементација на `UdpDriver`, 64-пакет батч пратени/примени, GSO/GRO сегментација/агрегација и не-блокирачки брз пат за бурсти            |
| `uds`                             | `net`                       | Имплементација на `UdsDriver`, `AF_UNIX` патеки и апстрактни сокетови асинхрон поставување/примамба/испраќање                              |
| `fs`                              | Нема                        | `LinuxFile`, `FsDriver` позирано читање/писување, `O_DIRECT`, `fsync`/`fdatasync`, преалокација и управување со директориуми               |

Кога се вклучени и `fs` и `tcp`, `LinuxDriver` дополнително го имплементира `SendFileDriver`, користејќи пулс на pipe-ови преку `splice` за нула-копирање пренос од фил до сокет.

## Распоред на филеви

- `src/lib.rs`: организација на модули, функционални гейтови и јавни експорти на коренот на crate-от.
- `src/error.rs`: `LinuxError` и конверзија кон `io::Error`.
- `src/topo.rs`: `LinuxTopo` тополошко решавање (според cgroup/cpuset квоти) и `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` кернелски структури, константи, `op_code` и обвивки за системски повикувања.
- `src/uring/ring.rs`: меморијска мапа на прстенот, напредување на курсорите за испорака и комплетирање.
- `src/uring/mod.rs`: имплементација на `LinuxPlatform` и `LinuxDriver` настани циклус.
- `src/wake.rs`: атомска ознака за будност, `eventfd` и порацки прстен будеење имплементација `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` откажување/повраќање стај машина и примитиви за истек на времето.
- `src/net.rs`: рарки фиксирани филотски слотови, `LinuxSock`, `UnboundSock`, `LinuxBufPool` и `NetDriver`.
- `src/bufring.rs`: кернел-регистриран бафер-прстен `PbufRing` и повраќање на слотови.
- `src/tcp.rs`: `TcpDriver`, векторски пренесување/прифаќање и `MSG_FASTOPEN` поставување врска.
- `src/tcp_zc.rs`: управувано прифаќање, бафер-прстен `ENOBUFS` самоздравење и `SEND_ZC` нула-копирање испраќање.
- `src/ktls.rs`: `SOL_TLS` клуч-структури и `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO контролни пораки кодирање/декодирање и автоматско повлекување за недостапни кернели.
- `src/uds.rs`: `UdsDriver` и осиромено повраќање на прифатени дескриптори за врски.
- `src/fs.rs`: `LinuxFile` и `FsDriver` целосни асинхрони филотски, директориумски и синхронизациски примитиви.
- `src/splice.rs`: пулс-управување со pipe-ови и `SendFileDriver`.
- `examples/wake_cancel.rs`: мејнишко будеење, асинхрон ништо-операција и истек-бафер повраток демонстрација.

## Користење и интерфејс

Следниот целосен изврлив пример одговара на `examples/wake_cancel.rs`:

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

### Основен драјвер и мејадерско будеење

- `LinuxPlatform` го имплементира `Platform`, преку `new_driver` создава `Rc<LinuxDriver>` поврзано со тековната нишка и мејнишко-пренослив `LinuxWake`.
- `LinuxDriver` ја имплементира `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) и нуди `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` како и методи за набљудување на состојбата (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` го имплементира `RemoteWake`, `wake` за обични нишки, `wake_from_core` кога повикувачката нишка држи драјвер приоритетно оди преку порацки прстен директно.
- `op_code` ги изложува `io_uring` опкодички константи користени од внатрешни истражувачки.

### Тополошко откритие и часовник

- `LinuxTopo` го имплементира `Topology`, чита системски CPU, NUMA јадери, SMT групи и cpuset/cgroup ограничувања и обезбедува јадерска афинитет врска.
- `LinuxClock` го имплементира `Clock`, `mono_now_ns` враќа монотона наносекундска временска ознака.
- `platform::IS_NATIVE` го означува дали тековната градиња е насочена кон Linux платформа.

### Генерички сокетови и фиксирана филотска табела

Бара вклучена `net` функционалност.

- `UnboundSock` го обвијува не-поврзаниот сокет-дескриптор што не е врзан за конкретен `io_uring` прстен (го имплементира `AsRawFd` и `AsFd`, `domain` / `sock_type` гледаат протоколна фамилија и тип), може да се помести на целниот јадер преку `sock_adopt`.
- `LinuxSock` носи опционален фиксиран филотски слот индекс (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), при распаѓање на сопственоста автоматски го одјавува слотот и го затвора дескрипторот.
- `LinuxBufPool` и `LinuxManagedBuf` обезбедуваат странично-арена управувани прифаќајки бафери; поддржуваат кернел бафер-прстен регистрација (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` ја имплементира `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, стандардниот `sock_drop`) и нуди интерфејс за набљудување и полнење на фиксираната табела со датотеки (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP транспорт и кернелско шифрување

- Со вклучена `tcp` функционалност, `LinuxDriver` го имплементира `TcpDriver`, опфаќајќи `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (поддржува TFO поставување), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`.
- Со вклучени и `tcp` и `ktls`, се изведуваат `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` константи и `TlsCryptoInfo` фамилија на структури, `LinuxSock` обезбедува достапен `AsKtlsFd` за кернелска TX/RX клуч инјекција.

### UDP батчинг и сегментација/агрегација

Бара вклучена `udp` функционалност.

- `LinuxDriver` го имплементира `UdpDriver`, вклучувајќи синхронско конфигурирање (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрон едно-пакет и батч пренесување/прифаќање (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) и не-блокирачки брзи патишта (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Еден батч има ограничување од 64 датиграми, GSO по-пакет товарна граница се собира на IPv4 65507 бајта / нативен IPv6 65487 бајта (`gso_max_seg` истражувачки неуспех или деградација враќа 1); кога кернелот не поддржува `UDP_SEGMENT` или границата е надвишена автоматски се деле или се менува кон `sendmmsg` пат.

### Unix доменски сокетови

Бара вклучена `uds` функционалност.

- `LinuxDriver` го имплементира `UdsDriver`, обезбедувајќи `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`, поддржува патеки и апстрактни просторни сокетови.

### Филотски операции и нула-копирање испраќање

- Кога е активирана функцијата `fs`, се извезува `LinuxFile` (`raw_fd` и `AsRawFd`); `LinuxDriver` ја имплементира `FsDriver` и нуди детекција на `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` и `SyncMode::Barrier` поминуваат низ `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, стандардниот `file_drop`, како и `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Со вклучени и `fs` и `tcp`, `LinuxDriver` го имплементира `SendFileDriver::send_file_raw`, кешира парови pipe-ови во јадер и асинхронски ги пренесува филотски опсег кон стриминг сокет преку `splice`.

### Не-Linux крстосана градиња

Целите без Linux не изведуваат драјверски, мрежни и филотски типови, задржуваат само `LinuxError` и `From<LinuxError> for io::Error`, обезбедувајќи горен workspace може да заврши крстосана-платформа компилација и проверка на macOS, Windows и сл.
