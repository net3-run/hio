[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio орындау уақытының Linux арты, тікелей `io_uring` түпкі ядро интерфейсіне негізделген; жалпы ядро орындау цикліне топологияны анықтауды, аралас оятуды, бекітілген файл слоттарын, TCP, ядро TLS, UDP пакеттік өңдеу мен сегменттеу агрегациясын, Unix домені сокеттерін және файл асинхронды примитивтерін қамтамасыз етеді.

Аяқталған ядро сұраныстары қайтарымға дейін буферлерді және дескриптор күйін ұстайды, ал қарапайым жүйелік потоктар ешқандай сақинаға тиесілі емес. `hio_linux` сақина инстансын, үстіндегі слоттарды және буфер жинағын жекелеген жұмыс ядросына бекітеді, тек потоктар арасында ояту қолын `LinuxWake` бөліседі; ояту бірінші кезекте ортақ атомдық ояу белгісін қолданады, бір процестегі жұмыс ядросы тікелей хабар сақины арқылы аяқталу оқиғаларын жеткізе алады.

## Негізгі ерекшеліктер

- Төлдік ядро интерфейсі: жігу қатары элементтері, орындалу қатары элементтері және бөлісімілген сақина басы ядро ABI бойынша байт сайын сәйкестендіріледі, компиляция кезеңіндегі өлшем мен ығысу дәлелдерімен тексеріледі, үшінші жақ қаптама кітапханалары арқылы өтпейді.
- Баспалық функциялы келісім: сақина бастау ядро нұсқасы қолдау деңгейі бойынша `EINVAL` белгісіне дейін қайтады, операция кодтарын анықтау мен сақина дескрипторын тіркеу мүмкін болғанша қосылады, болмаса жалпы жолға қайтады.
- Аралас ядроаралық ояту: `LinuxWake` ояу белгісін, `eventfd` және мақсат сақина дескрипторын ұстайды; мақсат ядросы ұйқыда болмаса жүйелік шақыру қозғалмайды, жұмыс ядролары арасында `IORING_OP_MSG_RING` нөл қолды жеткізу басым, қарапайым потоктар `eventfd`-ге қайтады.
- Асинхронды болдырмау және жетім жинақтау: `OpFuture` үстіндегі күйде тасталғанда буфер иелігін слот контекстіне өткізіп асинхронды болдырмауды кезекке қояды, ядро кешіккен қайтарымнан кейін буферлерді, буфер сақина жалған блоктарды немесе жаңа қабылдау дескрипторларын босатады.
- Бір реттік жіберіп-күту: ояту сұрауы мен уақытша жіберілу бірдей `submit_and_wait(1, ...)` арқылы ядроға кіреді; күту айналымы жіберу үшін қосымша жүйелік шақыру төлемейді.
- Уақытша буферді қайта пайдалану: қысқа жол ашу мен кішкентай шашыраңқы-жинақтау драйвер ішіндегі `ScratchPool`-ді ортақ пайдаланады; жол буфері мен `iovec` кестесі айналымдар бойынша қайта пайдаланылады, бос кезде сақтау шегі бойынша бөгептіріп қалпына келтіріледі.
- Бір реттік орын іздеу: аяқталу оқиғалары бір рет `get_checked_mut` арқылы бір мезгілде буынды растап, орынды алады; босатылған немесе мерзімі өткен аяқталулар тікелей лақтырылады, кесте қайтадан ізтелмейді.
- Синхронды бұзу: `LinuxFile` пен `LinuxSock` бір ядролы `Rc<OwnedFd>`-ді бөліседі; жүріп жатқан операциялардың әрқайсысы көшірме ұстайды; `Drop` үстем `file_drop` / `sock_drop` арқылы шақырушы тілде бұлдыру қауіпсіздігімен босатылады, есеп кезегіне қойылмайды.
- Шартты бос қалпына келтіру: `has_dirty_reclaim` тек slab-та қалпына келтіруге қолайлы беттер пайда болғанда, қалпына келтіру hook-тары тіркелгенде немесе уақытша буфер сақтау шегін асқанда ғана нақты болады; айналу циклі бос иірмеусіз шексіз блоктап тұра алады.
- Перпендикуляр функциялы бөліктер: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` әрқайсысы тәуелсіз қақпамен компиляцияланады; Linux емес мақсаттар қалыпты компиляциялана берме, тек `LinuxError` экспортталады.

## Функциялы қақпа

| Функциялы атауы       | Бірге ашылатын                        | Жаңа қабілеттер                                                                                                                    |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Негізгі бос функциялы | Жоқ                                   | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                               |
| `net`                 | Жоқ                                   | Сирек бекітілген файл слоттау кестесі, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                               |
| `tcp`                 | `net`                                 | `TcpDriver` іске асыруы, буфер сақина басқармалы қабылдау (ішінде `ENOBUFS` қайта толығуы) және `SEND_ZC` нөл көшіру жазу қайтпасы |
| `ktls`                | Жоқ (`tcp` бір мезгілде ашылуы керек) | `SOL_TLS` / `TCP_ULP` кілт орнату және `AsKtlsFd`                                                                                  |
| `udp`                 | `net`                                 | `UdpDriver` іске асыруы, 64 пакетті пакеттік жігу/қабылдау, GSO/GRO сегменттеу агрегациясы және блоктамайтын бүрігу жылдам жолы    |
| `uds`                 | `net`                                 | `UdsDriver` іске асыруы, `AF_UNIX` жол және абстрактілі сокеттер асинхронды қосылу, жігу және қабылдау                             |
| `fs`                  | Жоқ                                   | `LinuxFile`, `FsDriver` белгілі нүктедегі оқу/жазу, `O_DIRECT`, `fsync`/`fdatasync`, алдын ала бөлу және каталог басқару           |

`fs` және `tcp` бір мезгілде қосылған кезде, `LinuxDriver` қосымша `SendFileDriver` іске асырады, құбыр жинағы арқылы `splice` жолымен файлдан сокетке нөл көшіру тасымалын орындайды.

## Файл түйіндесі

- `src/lib.rs`: модульдерді ұйымдастыру, функциялы қақпа және crate түбін ашық экспорттау.
- `src/error.rs`: `LinuxError` және `io::Error`-ға ауысу.
- `src/topo.rs`: `LinuxTopo` тополияны талдау (cgroup/cpuset квоталарын сақтау) және `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` ядро құрылымдары, тұрақтылар, `op_code` және жүйелік шақыру қаптасуы.
- `src/uring/ring.rs`: сақина жады сәйкестендіруі, жігу және орындалу курсорын алға жылжу.
- `src/uring/mod.rs`: `LinuxPlatform` және `LinuxDriver` оқиға циклін іске асыруы.
- `src/wake.rs`: атомдық ояу белгісі, `eventfd` және хабар сақины арқылы ояту `LinuxWake` іске асыруы.
- `src/cancel.rs`: `UringOp`, `OpFuture` болдырмау жинақтау күй машинасы және уақыт шектеу примитивтері.
- `src/net.rs`: сирек бекітілген файл слоттары, `LinuxSock`, `UnboundSock`, `LinuxBufPool` және `NetDriver`.
- `src/bufring.rs`: ядро тіркелген буфер сақинасы `PbufRing` және слот қайта қалпына келтіруі.
- `src/tcp.rs`: `TcpDriver`, векторлық жігу/қабылдау және `MSG_FASTOPEN` қосылу.
- `src/tcp_zc.rs`: басқармалы қабылдау, буфер сақинасы `ENOBUFS` өзін-өзі қалпына келтіру және `SEND_ZC` нөл көшіру жігу.
- `src/ktls.rs`: `SOL_TLS` кілт құрылымдары және `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO басқару хабарларын кодтау/декодтау және қолжетімсіз ядро автоматты қайтуы.
- `src/uds.rs`: `UdsDriver` және жетім қосылу қабылдау дескрипторын жинақтау.
- `src/fs.rs`: `LinuxFile` және `FsDriver` толық асинхронды файл, каталог және синхрондау примитивтері.
- `src/splice.rs`: құбыр жинағы басқару және `SendFileDriver`.
- `examples/wake_cancel.rs`: потоктар арасында ояту, асинхронды бос операция және уақыт шектеу буферін қайтару демонстрациясы.

## Пайдалану және интерфейс

Төмендегі толық іске қосылатын мысал `examples/wake_cancel.rs` сәйкес:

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

### Негізгі драйвер және ядроаралық ояту

- `LinuxPlatform` `Platform` іске асырады, `new_driver` арқылы ағымдағы потокқа байланысқан `Rc<LinuxDriver>` және потоктар арасында өткізілетін `LinuxWake` жасайды.
- `LinuxDriver` `IoDriver`-ді орындайды (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), сондай-ақ `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` және жағдайды бақылау әдістерін (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) қамтамасыз етеді.
- `LinuxWake` `RemoteWake` іске асырады, `wake` қарапайым потоктарға арналған, `wake_from_core` шақыру поток драйверді ұстағанда хабар сақины арқылы тікелей жеткізуді басым түсіреді.
- `op_code` ішкі зондтау қолданылатын `io_uring` операция кодтары тұрақтыларын ашады.

### Тополияны анықтау және сағат

- `LinuxTopo` `Topology` іске асырады, жүйе CPU-ларын, NUMA түйіндерін, гипержелілік топтарды және cpuset/cgroup шектеулерін оқиды, ядро аффинділік байланысын қамтамасыз етеді.
- `LinuxClock` `Clock` іске асырады, `mono_now_ns` монотонды наносекундтық мөрді қайтарады.
- `platform::IS_NATIVE` ағымдағы құрастыру Linux платформасына бағытталғанын көрсетеді.

### Жалпы сокеттер және бекітілген файл кестесі

`net` функциялын қосу қажет.

- `UnboundSock` нақты `io_uring` сақинасына байланбаған төменгі сокет дескрипторын қаптайды (`AsRawFd` және `AsFd` іске асыруы, `domain` / `sock_type` арқылы протокол отбасы мен түрі көрінеді), `sock_adopt` арқылы мақсат ядросына көшіруге болады.
- `LinuxSock` қажеті кезіндегі бекітілген файл слоты индексімен (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) жалғанады, иелік құрылысы кезінде слотты автоматты түрде тіркеуден шығарып дескрипторды жабады.
- `LinuxBufPool` және `LinuxManagedBuf` бет арена бөлімде қабылдау буферлерін қамтамасыз етеді; ядро буфер сақинасы тіркеуін қолдайды (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` `NetDriver`-ді орындайды (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, үстем `sock_drop`), сондай-ақ тұрақты файлдар кестесін бақылау мен сұрау интерфейсін (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) қамтамасыз етеді.

### TCP тасымал және ядро шифрлау

- `tcp` функциялы қосылғаннан кейін, `LinuxDriver` `TcpDriver` іске асырады, ішінде `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO қосылуы қолдауы), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` және `tcp_shutdown`.
- `tcp` және `ktls` бір мезгілде қосылғанда, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` тұрақтылары және `TlsCryptoInfo` құрылым отбасы экспортталады, `LinuxSock` қол жетімді `AsKtlsFd` арқылы ядроға жігу/қабылдау кілттерін сиға алады.

### UDP пакеттік өңдеу және сегменттеу агрегациясы

`udp` функциялын қосу қажет.

- `LinuxDriver` `UdpDriver` іске асырады, ішінде синхронды баптау (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхронды бір пакет және пакеттік жігу/қабылдау (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) және блоктамайтын жылдам жол (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Бір пакеттік максимум 64 датаграмма, GSO бір пакет пайдалы жүгі протокол отбасы бойынша IPv4 65507 байт / табиғи IPv6 65487 байтқа дейін жинақталады (`gso_max_seg` зондтауы сәтсіз болса немесе төмендетілсе 1 қайтарады); ядро `UDP_SEGMENT` қолдамайтын немесе шектен асып қате болғанда автоматты бөлу немесе `sendmmsg` жолына ауысу арқылы жігу орындалады.

### Unix домені сокеттері

`uds` функциялын қосу қажет.

- `LinuxDriver` `UdsDriver` іске асырады, ішінде `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` және `uds_shutdown`, жол және абстрактілі namespace сокеттерін қолдайды.

### Файл операциялары және нөл көшіру жігу

- `fs` мүмкіндігін қосқаннан кейін `LinuxFile` (`raw_fd` және `AsRawFd`) шығарылады, `LinuxDriver` `FsDriver`-ді орындайды, `direct_supported` зерттеуін, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` және `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` арқылы өтеді), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, үстем `file_drop`, сондай-ақ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` қамтамасыз етеді.
- `fs` және `tcp` бір мезгілде қосылған кезде, `LinuxDriver` `SendFileDriver::send_file_raw` іске асырады, ядро ішіндегі жұп құбырларды кешеліп `splice` арқылы файл аралығын ағынды сокетке асинхронды тасымалдайды.

### Linux емес кросс-компиляция

Linux емес мақсаттарда драйвер, желі және файл типтері экспортталмайды, тек `LinuxError` және `From<LinuxError> for io::Error` қалады, жоғарғы деңгейлік жұмыс кеңістігі macOS, Windows қоршауларында кросс-платформалық компиляция мен тексеруді орындай алатындығын қамтамасыз етеді.
