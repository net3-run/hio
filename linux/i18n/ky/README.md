[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio иш жүргүзүү чөйрөсүнүн Linux арка планды, түздөн-түз `io_uring` түпкү ядро интерфейсинин негизинде иштелип чыккан; бир ядрolu аткаруу циклине топологияны аныктоо, аралаш ойготуу, туруктуу файл слоттору, TCP, ядродогу TLS, UDP пакеттик иштөө жана сегмент агрегациясы, Unix домен сокеттери жана файл асинхрондуу примитивдерин камсыз кылат.

Аяктоочу ядро суроо-талаптары кайтарылганга чейин буфер жана сүрөттөө абалын уруксат берет, адис системалык потоктор эч бир циклга таандык эмес. `hio_linux` цикл инстансын, жолдогу слотторду жана буфер пулун бир жумушчу ядрого бекитет, келгенде гана поток аралык орток ойготуу колдонуучусун `LinuxWake` орток кылат; ойготуу биринчилик орток атомдук ойгон белгисин колдонот, бир процесс ичиндеги жумушчу ядролор түз сөз цикли аркылуу аяктоо окуяларын жеткирише алат.

## Негизги өзгөчөлүктөр

- Нол каптоочу ядро интерфейси: жөнөтүү тартиби элементтери, аяктоо тартиби элементтери жана орток цикл башы ядро ABI боюнча байт-байт карталанат, компиляция учурунда өлчөм жана ыйыктык тийбестүүлүктөрү менен текшерилет, үчүнчү тарап каптоочу китепкана аркылуу өтпөйт.
- Адам баскыч өзгөчөлүктөр сүйлөшүү: цикл инициализациясы ядро версиясынын колдоо деңгээли боюнча `EINVAL` белгисин кайтарат, операция кодун аныктоо жана цикл сүрөттөөчү катталуу мүмкүн болгон чейин активдештирилет жана жок болсо жалпы жолго кайтат.
- Аралаш ядро аралык ойготуу: `LinuxWake` ойгон белгиси, `eventfd` жана максат цикл сүрөттөөчүсүн сактайт; максат ядросу уктабай жатканда системалык чакыруу илгерилет, жумушчу ядролор аралыгында `IORING_OP_MSG_RING` нол колдонуучу жеткирүү биринчиликте, адис потоктор `eventfd` ге кайтат.
- Асинхрондуу жокко чыгаруу жана жетим калбын кайтарып алуу: `OpFuture` жолдогу абалда четке кагылганда буфер ээлигин слот контекстинде жеткирип асинхрондуу жокко чыгаруу кезегине коёт, ядро кечиккен кайтаруудан кийин буферди, буфер циклиндеги киргизүүнү же жаңы кабыл алуу сүрөттөөчүсүн бошотот.
- Бир жолку submit-wait: ооруу poll жана stash submit бир эле `submit_and_wait(1, ...)` менен ядрого кирип, күтүү айланасы submit үчүн кошумча системдик чакырууну төлөбөйт.
- Убактылуу буферди кайра колдонуу: кыска жол менен ачуу жана кичинекей scatter-gather драйвер ичиндеги `ScratchPool`ду бирге колдонуп, жол буфери жана `iovec` таблицасы айлана боюнча кайра колдонулат, бош кезде сактоо чегине ылайык кайтаруу жүргүзүлөт.
- Бир жолку слот издөө: аяктоо окуясы бир жолку `get_checked_mut` менен бир учурда generationди текшерип, слотту алат; бошотулган же мөөнөтү өткөн аяктоо түз четке кагылып, кайра таблицага каралбайт.
- Синхрондуу destroy: `LinuxFile` жана `LinuxSock` бир жалпы `Rc<OwnedFd>`ду бөлүшүп, жолдогу операциялар ар бири клонду кармашат; `Drop` default `file_drop` / `sock_drop` аркылуу чакыруучу threadде cancel-safe түрдө бошотуп, тапшырма катарга коюлбайт.
- Шарттуу бош кайтаруу: `has_dirty_reclaim` бир гана slabда кайтарууга болгон бет болгондо, кайтаруу hook катталганда же stash буфери сактоо чектен өткөндө гана true болот, мындайча бош цикл чексиз block болуп, бош иштебейт.
- Перпендикуляр өзгөчөлүк кесиндилери: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` ар бири өз алдынча капка менен компиляцияланат; Linux эмес максаттар дагы туура компиляцияланат, бирок `LinuxError` гана экспорттолот.

## Өзгөчөлүк капкасы

| Өзгөчөлүк аталышы  | Кошулган активдештирүү          | Жаңы мүмкүнчүлүк                                                                                                                          |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Өтмө өзгөчөлүк жок | Жок                             | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                      |
| `net`              | Жок                             | Сирек туруктуу файл слоттук таблицасы, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                      |
| `tcp`              | `net`                           | `TcpDriver` иштештирүү, буфер циклиндеги жетекчилдик кабыл алуу (`ENOBUFS` кайра толтуруу менен) жана `SEND_ZC` нол көчүрүү жазуу кайтышы |
| `ktls`             | Жок (`tcp` бирге ачылышы керек) | `SOL_TLS` / `TCP_ULP` ачкыч орнотуу жана `AsKtlsFd`                                                                                       |
| `udp`              | `net`                           | `UdpDriver` иштештирүү, 64 пакеттик жөнөтүү-кабыл алуу, GSO/GRO сегмент агрегациясы жана блокацияланбаган секүүнүү жолу                   |
| `uds`              | `net`                           | `UdsDriver` иштештирүү, `AF_UNIX` жол жана абстрактоо сокеттери асинхрондуу байланыш түзүү жана жөнөтүү-кабыл алуу                        |
| `fs`               | Жок                             | `LinuxFile`, `FsDriver` так жазуу-окуу, `O_DIRECT`, `fsync`/`fdatasync`, алдын ала бөлүштүрүү жана каталог башкаруу                       |

`fs` жана `tcp` бир эле учурда ачылганда, `LinuxDriver` кошумча `SendFileDriver` иштештирет, чурок пулу аркылуу `splice` менен файлдан сокетке нол көчүрүү берүүнү аткарат.

## Файл жайгашуусу

- `src/lib.rs`: модуль уюштуруу, өзгөчөлүк капкасы жана crate тамыр ачык экспорттору.
- `src/error.rs`: `LinuxError` жана `io::Error` ге айлануу.
- `src/topo.rs`: `LinuxTopo` топологияны чечмелөө (cgroup/cpuset квоталарын колдонуу) жана `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` ядро структуралары, константалар, `op_code` жана системалык чакыруу каптоосу.
- `src/uring/ring.rs`: цикл эсептөө карталоо, жөнөтүү жана аяктоо курсорлун алдыга жылдыруу.
- `src/uring/mod.rs`: `LinuxPlatform` жана `LinuxDriver` окуя цикли иштештирүү.
- `src/wake.rs`: атомдук ойгон белгиси, `eventfd` жана сөз цикли ойготуу иштештирүү `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` жокко чыгаруу калыбына келтирүү абал машинасы жана убакыт чекити примитивдери.
- `src/net.rs`: сирек туруктуу файл слоттору, `LinuxSock`, `UnboundSock`, `LinuxBufPool` жана `NetDriver`.
- `src/bufring.rs`: ядрода катталган буфер цикли `PbufRing` жана слот кайтарып алуу.
- `src/tcp.rs`: `TcpDriver`, вектордук жөнөтүү-кабыл алуу жана `MSG_FASTOPEN` байланыш түзүү.
- `src/tcp_zc.rs`: жетекчилдик кабыл алуу, буфер циклиндеги `ENOBUFS` өзүнөн-өзүн калыбына келтирүү жана `SEND_ZC` нол көчүрүү жөнөтүү.
- `src/ktls.rs`: `SOL_TLS` ачкыч структуралары жана `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO башкаруу билдирүүлөрүн коддоо-декоддоо жана колдонулбоочу ядро автоматтуу кайтышы.
- `src/uds.rs`: `UdsDriver` жана жетим байланыш кабыл алуу сүрөттөөчүсүн кайтарып алуу.
- `src/fs.rs`: `LinuxFile` жана `FsDriver` толук асинхрондуу файл, каталог жана синхрондоо примитивдери.
- `src/splice.rs`: чурок пулу башкаруу жана `SendFileDriver`.
- `examples/wake_cancel.rs`: поток аралык ойготуу, асинхрондуу бош иш жана убакыт чекитиндеги буфер кайтаруу демонстрациясы.

## Колдонуу жана интерфейс

Төмөнкү толук иштөөчү мисал `examples/wake_cancel.rs` катары ылайык:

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

### Негизги драйвер жана ядро аралык ойготуу

- `LinuxPlatform` `Platform` иштештирет, `new_driver` аркылуу учурдагы потокко байланыштырылган `Rc<LinuxDriver>` жана поток аралык бериле турган `LinuxWake` жаратат.
- `LinuxDriver` `IoDriver`ду аткарат (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), ошондой эле `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` жана абал байкоо ыкмаларын (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) камсыз кылат.
- `LinuxWake` `RemoteWake` иштештирет, `wake` адис потоктор үчүн, `wake_from_core` чакыруу потогу драйверди сактап турганда сөз цикли түз жеткирүүнү биринчиликте колдонот.
- `op_code` ички зонддоочу колдонуучу `io_uring` операция код константаларын ачат.

### Топологияны аныктоо жана саат

- `LinuxTopo` `Topology` иштештирет, системанын CPU, NUMA түйүн, гипер-тред тобу жана cpuset/cgroup чектөөлөрүн окуйт жана ядро ыңгайлоо байланыштыруусун сунуш кылат.
- `LinuxClock` `Clock` иштештирет, `mono_now_ns` монотондуу наносекунддук белгини кайтарат.
- `platform::IS_NATIVE` учурдагы курулуш Linux платформасына каратканбы же жок экенин билдирет.

### Жалпы сокет жана туруктуу файл таблицасы

`net` өзгөчөлүгүн ачуу керек.

- `UnboundSock` анык `io_uring` циклеген байланыштырылбаган төмөнкү сокет дескрипторун капташат (`AsRawFd` жана `AsFd` иштештирет, `domain` / `sock_type` протокол үй-бүлөсүн жана түрүн көрсөтөт), `sock_adopt` аркылуу максат ядрого жылдырууга болот.
- `LinuxSock` каалаган туруктуу файл слот индексини орноптурат (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), ээлик жок болгондо слотту автоматтуу катталбайт жана дескрипторду жагат.
- `LinuxBufPool` жана `LinuxManagedBuf` бет аренасы боюнче башкарылган кабыл алуу буферин камсыз кылат; ядро буфер циклиндеги каттоого колдонулат (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` `NetDriver`ду аткарат (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`), ошондой эле туруктуу fd таблицасын байкоо жана poll интерфейстерин (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) камсыз кылат.

### TCP берүү жана ядро шифрлоо

- `tcp` өзгөчөлүгү ачылгандан кийин, `LinuxDriver` `TcpDriver` иштештирет, `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO байланышты колдоот), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` жана `tcp_shutdown` камтыйт.
- `tcp` жана `ktls` бир эле учурда ачылганда, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` константалары жана `TlsCryptoInfo` серия структуралары экспорттолот, `LinuxSock` колдонулган `AsKtlsFd` иштештирүү аркылуу ядрого жөнөтүү-кабыл алуу ачкычтарын киргизүүгө мүмкүнчүлүк берет.

### UDP пакеттик иштөө жана сегмент агрегациясы

`udp` өзгөчөлүгүн ачуу керек.

- `LinuxDriver` `UdpDriver` иштештирет, синхрондуу конфигурация (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрондуу жалгыз пакет жана пакеттик жөнөтүү-кабыл алуу (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) жана блокацияланбаган тез жол (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Бир пакет чектүү чекти 64 датаграмма, GSO жалгыз пакет жүгөмү чекти протокол үй-бүлөсүнө ылайык IPv4 65507 байт / нативдүү IPv6 65487 байтка жыйналат (`gso_max_seg` зонддоочу иштебегенде же төмөндөргөндө 1 кайтарат); ядро `UDP_SEGMENT` колдонбогон же чектен ашып ката бергенде автоматтык бөлүү же `sendmmsg` жолуна өтүп жөнөтөт.

### Unix домен сокеттери

`uds` өзгөчөлүгүн ачуу керек.

- `LinuxDriver` `UdsDriver` иштештирет, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` жана `uds_shutdown` камсыз кылат, жол жана абстрактоо мейкиндиги сокеттерин колдоот.

### Файл операциялары жана нол көчүрүү жөнөтүү

- `fs` feature иштетилгенде `LinuxFile` (`raw_fd` жана `AsRawFd`) экспорттолуп, `LinuxDriver` `FsDriver`ду аткарат, `direct_supported` probe, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` жана `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` аркылуу), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, ошондой эле `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` камсыз кылат.
- `fs` жана `tcp` бир эле учурда ачылганда, `LinuxDriver` `SendFileDriver::send_file_raw` иштештирет, ядро ичиндеги жуп чурокторду кэшке алып `splice` аркылуу файл аралыкты агыштырылган сокетке асинхрондуу жеткирет.

### Linux эмес кесинди курулуш

Linux эмес максаттарда драйвер, тармак жана файл типтери экспорттолбойт, `LinuxError` жана `From<LinuxError> for io::Error` гана сакталат, жогорку деңгээл иш аянтчасы macOS, Windows ж.б. чөйрөлөрдө кесинди платформалык курулуш жана текшерүүнү бүтүрө алат.
