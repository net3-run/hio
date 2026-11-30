[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio runtime Linux аркасы, `io_uring` ядро интерфейсларына турыдан-туры нигезләнеп тормышка аштырылган; бер чип башкару циклы өчен топологияне ачыклау, катнаш будыру, тотыштырылган файл слотлары, TCP, ядро TLS, UDP җыелма эшкәртү һәм фрагмент җыелтыру, Unix домен сокетлары һәм файл асинхрон примитивларын тәэмин итә.

Тәмамланучы ядро соравы кире кайтуына кадәр буфер һәм тасвирлама халәтен тотып тора, ә гади система тредлары бер дә түгәрәккә карамаый. `hio_linux` түгәрәк үрнәген, юлдагы слотларны һәм буфер пулын бер эшче чипкә тотыштыра, тредлар арасында бары тик `LinuxWake` будыру сәңкәсен уртак куллана; будыру беренче урында уртак атом ягу тамгасы аша бара, шул ук процесс эчендәге эшче чип `IORING_OP_MSG_RING` аша тәмамлану вакыйгасын туры тапшыра ала.

## Төп үзенчәлекләр

- Нуль капламсыз ядро интерфейсы: тапшыру тәртибе элементлары, тәмамлау тәртибе элементлары һәм уртак түгәрәк башы ядро ABI буенча байт-байт карата, компиляция вакытындагы зурлык һәм офсет тикшерүләре белән раслана, өченче тараф каплам кушылмый.
- Адымлап мөмкинлекләрне килешү: түгәрәк инициализациясе ядро версиясенең яракшылыгы буенча `EINVAL` тамгасын кире кайтыра, операция кодларын ачыклау һәм түгәрәк тасвирлама теркәлүе мөмкин булганча активлаштырыла, юк булганда гомуми юлга кире кайта.
- Катнаш чип аша будыру: `LinuxWake` ягу тамгасын, `eventfd` һәм максат түгәрәк тасвирламасын тотып тора; максат чипы уйып тормаса системалы чакыру активлашмый, чипләр арасында `IORING_OP_MSG_RING` нуль-сәңкә тапшыруы өстенлек итә, гади тредлар `eventfd` кына куллана.
- Асинхрон баш тарту һәм ятимнәрне җыю: `OpFuture` юлдагы халәттә ташланганда буфер мөлкәтен слот контекстына тапшыра һәм асинхрон баш тартуны тәртипкә куя, ядро кичектереп кире кайткач буферларны, буфер түгәрәгеннән алынган битләрне яки яңа кабул итү тасвирламаларын азат итә.
- Бер тапшыру көтүе: уяту циклы һәм вакытлы тапшыру бер үк `submit_and_wait(1, ...)` аша ядрога керәләр; көтү циклы тапшыру өчен өстәреннән бер системалы чакырыу түләми.
- Вакытлы буфернең кайтанышы: кыска юл ачулары һәм кечкенә таралма-җыймалар драйвер эчендәге `ScratchPool`не уртак кулланалар, юл буферы һәм `iovec` таблицасы цикллар аша кайтанып кулланыла, буш булганда сакланган чик буенча чикләнгән рәвештә кабыз алына.
- Бер тапшыру слот эзләү: тулыштыру вакыйгасы бер тапшырым `get_checked_mut` аша дәверне тикшереп слотны ала; бушатылган яки мөдәте узган тулыштырулар турыдан-туры аталалалалар, таблицаны кабат тикшермәсләр.
- Синхрон юк итү: `LinuxFile` һәм `LinuxSock` бер уртак `Rc<OwnedFd>`не кулланалар, бара торган операцияләр аның копияләрен тоталар; `Drop` тәгълим `file_drop` / `sock_drop` аша чакыру төшкәндә имин рәвештә җибәрелә, задачаларны чиратка куймый.
- Шартлы буш кабыз алу: `has_dirty_reclaim` slab-та кабыз алына торган бит бар, кабыз алу хуҗы теркәлгән яки вакытлы буфер сакланган чиктән арткан очракта гына чын ителә, шуңа күрә бошта әйләнү циклы чиксез көтә алып бошта әйләнми.
- Бәйсез мөмкинлек кисемнәре: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` һәрберсе бәйсез контрольлек белән компиляцияләнә; Linux булмаган максатлар да кагыйлә буенча компиляцияләнә ала, бары тик `LinuxError` экспорт ителә.

## Мөмкинлекләрне контрольләү

| Мөмкинлек исеме      | Бәйле ачу                        | Яңа мөмкинлекләр                                                                                                                              |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Гомуми буш мөмкинлек | Юк                               | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                          |
| `net`                | Юк                               | Сирәк тотыштырылган файл слотлары җыелмасы, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                     |
| `tcp`                | `net`                            | `TcpDriver` тормышка ашыруы, буфер түгәрәге аша идарә ителгән кабул ( `ENOBUFS` кайта-бәяләү белән) һәм `SEND_ZC` нуль-копия язучы кире кайту |
| `ktls`               | Юк (`tcp` белән бергә ачу кирәк) | `SOL_TLS` / `TCP_ULP` ачкыч урнаштыру һәм `AsKtlsFd`                                                                                          |
| `udp`                | `net`                            | `UdpDriver` тормышка ашыруы, 64 пакет җыелма җибәрү/кабул итү, GSO/GRO фрагмент җыелтыру һәм блокланмаган тиз юл                              |
| `uds`                | `net`                            | `UdsDriver` тормышка ашыруы, `AF_UNIX` юллары һәм абстракт сокетлар асинхрон тоташтыру/җибәрү/кабул итү                                       |
| `fs`                 | Юк                               | `LinuxFile`, `FsDriver` төгәл урында укыру/язу, `O_DIRECT`, `fsync`/`fdatasync`, алдан бүләү һәм каталог башкаруы                             |

`fs` һәм `tcp` бергә ачылганда, `LinuxDriver` өстәвеннән `SendFileDriver` тормышка ашый, шланг пулы аша `splice` аркылы файллardan сокетларга нуль-копия күчерүне башкара.

## Файл урнаштыруы

- `src/lib.rs`: модул оештыруы, мөмкинлекләр контрольлеге һәм crate түбәсендәге җәмәгать экспортлары.
- `src/error.rs`: `LinuxError` һәм `io::Error` гә күчерү.
- `src/topo.rs`: `LinuxTopo` топологияне ачыклау (cgroup/cpuset квота сайларын карый) һәм `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` ядро структуралары, даимиләр, `op_code` һәм системалы чакыру капламнары.
- `src/uring/ring.rs`: түгәрәк хәтере каратылуы, тапшыру һәм тәмамлау курсорларын алга сөрү.
- `src/uring/mod.rs`: `LinuxPlatform` һәм `LinuxDriver` вакыйга циклы тормышка ашыруы.
- `src/wake.rs`: атом ягу тамгасы, `eventfd` һәм хәбәр түгәрәге будыру тормышка ашыруы `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` баш тарту/җыю автоматы һәм вакыт чыгу примитивлары.
- `src/net.rs`: сирәк тотыштырылган файл слотлары, `LinuxSock`, `UnboundSock`, `LinuxBufPool` һәм `NetDriver`.
- `src/bufring.rs`: ядрода теркәлгән буфер түгәрәге `PbufRing` һәм слотларны кире алу.
- `src/tcp.rs`: `TcpDriver`, векторлы җибәрү/кабул итү һәм `MSG_FASTOPEN` тоташтыру.
- `src/tcp_zc.rs`: идарә ителгән кабул, буфер түгәрәге `ENOBUFS` үз-үзен дәвалу һәм `SEND_ZC` нуль-копия җибәрү.
- `src/ktls.rs`: `SOL_TLS` ачкыч структуралары һәм `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO контроль хәбәрләрен кодлау/декодлау һәм яракусыз ядроларда автоматик кире кайту.
- `src/uds.rs`: `UdsDriver` һәм ятим тоташу кабул итү тасвирламаларын җыю.
- `src/fs.rs`: `LinuxFile` һәм `FsDriver` тулы асинхрон файл, каталог һәм синхронлаштыру примитивлары.
- `src/splice.rs`: шланг пул башкаруы һәм `SendFileDriver`.
- `examples/wake_cancel.rs`: тредлар арасындагы будыру, асинхрон башкарусыз операция һәм вакыт чыгу буферын кире кайтару күрсәтмәсе.

## Куллану һәм интерфейс

Төбәлдә тулы эшләүче күрмә `examples/wake_cancel.rs` файлына туры килә:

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

### Нигезә драйвер һәм чип аша будыру

- `LinuxPlatform` `Platform` тормышка ашый, `new_driver` аша җирле тредкә тоташтырылган `Rc<LinuxDriver>` һәм тредлар арасында бирелә торган `LinuxWake` тудыра.
- `LinuxDriver` `IoDriver`не үтәлә (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), шулай ук `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` шунда ук халәт күзәтү ысулларын (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) тәкъдим итә.
- `LinuxWake` `RemoteWake` тормышка ашый, `wake` гади тредлар өчен кулланыла, `wake_from_core` чакыручы тред драйвер тотып тursa `IORING_OP_MSG_RING` аша туры тапшыруны өстенлек итә.
- `op_code` эчке зондлар кулланган `io_uring` операция кодлары даимиләрен күрсәтә.

### Топологияне ачыклау һәм сәгать

- `LinuxTopo` `Topology` тормышка ашый, система CPU, NUMA төерләрен, гипертред төркемнәрен һәм cpuset/cgroup чикләрен укый һәм чип аффинность тоташтыруын тәэмин итә.
- `LinuxClock` `Clock` тормышка ашый, `mono_now_ns` монотон наносекунд вакыт тамгасын кайтара.
- `platform::IS_NATIVE` хәзерге төзү Linux платформасына юнәлтелгәнен билгели.

### Гомуми сокетлар һәм тотыштырылган файл җыелмасы

`net` мөмкинлеге ачылганга тиеш.

- `UnboundSock` конкрет `io_uring` түгәрәгенә тоташтырылмаган түбән сокет дескрипторын каплый (`AsRawFd` һәм `AsFd` тормышка ашый, `domain` / `sock_type` протокол гаиләсен һәм типны күрсәтә), `sock_adopt` аша максат чипына күчерелә ала.
- `LinuxSock` ихтияри тотыштырылган файл слоты индексы (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) белән тоташтырыла, мөлкет беткәндә слотны автоматик теркәтүне бетерә һәм дескрипторны ябыла.
- `LinuxBufPool` һәм `LinuxManagedBuf` бит-арена башкаруы буенча кабул буферларын тәэмин итә; ядро буфер түгәрәгендә теркәлүне (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`) тотый.
- `LinuxDriver` `NetDriver`не үтәлә (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, тәгълим `sock_drop`), шулай ук билгеле файл таблицасын күзәтү һәм тикләү интерфейслары (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) тәкъдим итә.

### TCP тапшыру һәм ядро шифрлау

- `tcp` мөмкинлеге ачылганнан соң, `LinuxDriver` `TcpDriver` тормышка ашый: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO тоташтыруы яраклы), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` һәм `tcp_shutdown`.
- `tcp` һәм `ktls` бергә ачылганда, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` даимиләре һәм `TlsCryptoInfo` сериясе структуралары экспорт ителә, `LinuxSock` `AsKtlsFd` аша ядрог

### UDP җыелма эшкәртү һәм фрагмент җыелтыру

`udp` мөмкинлеге ачылганга тиеш.

- `LinuxDriver` `UdpDriver` тормышка ашый: синхрон конфигурация (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрон яки пакет җибәрү/кабул итү (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) һәм блокланмаган тиз юл (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Бер җыелмада максимум 64 датаграм, GSO бер пакет йөк чиге протокол гаиләсе буенча IPv4 өчен 65507 байт / тулы IPv6 өчен 65487 байтка җыела (`gso_max_seg` зонд уңышсыз булса яки деградацияләнгәннән соң 1 кайтара); ядро `UDP_SEGMENT` тотмый яки чик ташланганда автоматик кисештерә яки `sendmmsg` юлына күчеп җибәрә.

### Unix домен сокетлары

`uds` мөмкинлеге ачылганга тиеш.

- `LinuxDriver` `UdsDriver` тормышка ашый: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` һәм `uds_shutdown` тәэмин итә, юл һәм абстракт namespace сокетларын тотый.

### Файл операцияләре һәм нуль-копия җибәрү

- `fs` фичасын ачканда `LinuxFile` (`raw_fd` һәм `AsRawFd`) чыгара, `LinuxDriver` `FsDriver`не үтәлә, `direct_supported` тикшерү, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` һәм `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` аша бара), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, тәгълим `file_drop`, шулай ук `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` тәкъдим итә.
- `fs` һәм `tcp` бергә ачылганда, `LinuxDriver` `SendFileDriver::send_file_raw` тормышка ашый, чип эчендәге пар шлангларны кэшкә саклый һәм `splice` аша файл аралыгын агым сокетка асинхрон күчерә.

### Linux булмаган кросс-компиляция

Linux булмаган максатларда драйвер, сеть һәм файл типларын экспорт итмичә, бары тик `LinuxError` һәм `From<LinuxError> for io::Error` калдырыла; югары дәрәҗә эшлекле урын macOS, Windows һәм башка тәэминнәрдә кросс-платформа компиляция һәм тикшерүне ахыртта ясауы гарантияләнә.
