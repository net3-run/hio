[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Қисми паси Linux барои runtime-и hio, ки мустақиман бар сурати ибтидоии ядро `io_uring` асос ёфта, ба даври иҷрои ягона-ядроӣ кашфи топология, будонидани омехта, слотҳои собити файлҳо, TCP, TLS-и ядроӣ, коркарди партиявӣ ва ҷамъбасти парчаҳо, сокетҳои домени Unix ва примитивҳои асинхронии файлро таъмин мекунад

Талаботҳои ядроии анҷомӣ то баргашт буферҳо ва ҳолати тавсифкунандаро нигоҳ медоранд, хатҳои системаии оддӣ ба ягон ҳалқа тааллуқ надоранд. `hio_linux` намунаи ҳалқа, слотҳои дар роҳ ва пули буферро ба як якаи корӣ собит мекунад ва танҳо дастаи будонидан `LinuxWake`-ро байни хатҳо баҳш мекунад; будонидан аввал аз аломаи бозомии атомии баҳшида сар мебарсад, якаи кории ҳамон раванд бевосита тавассути ҳалқаи паҳам ҳодисаҳои анҷомро фиристонад

## Хусусиятҳои асосӣ

- Сурати ядроии бидуни фармоиш: элементҳои қатори тақдимот, элементҳои қатори анҷом ва сари ҳалқаи баҳшӣ тибқи ABI-и ядро байт ба байт инъикос мешаванд, бо санҷиши андоза ва ҷойгиршавӣ дар вақти компилатсия таъйид карда мешаванд, бидуни китобхонаи фармоишгирии сеюм
- Музоироти хусусиятҳои тадريجӣ: ибтидои ҳалқа тибқи дараҷаи дастгирии версияи ядро аломатҳои `EINVAL`-ро бармегардонад, кашифи оператсияҳо ва бақайдгирии тавсифкунандаи ҳалқа ҳарду таҳсилӣ фаъол карда мешаванд ва дар набудан ба роҳи умумӣ бозгашт мекунанд
- Будонидани байни-ядроии омехта: `LinuxWake` аломаи бозомӣ, `eventfd` ва тавсифкунандаи ҳалқаи мақсаддорро дар бар мегирад; агар якаи мақсаддор хобида набошад, даъвати системаӣ сурат намегирад, байни якаҳои корӣ аввал тавассути фиристониши бидуни даста `IORING_OP_MSG_RING` гузашт мекунад, хатҳои оддӣ ба `eventfd` бозгашт мекунанд
- Лайҳарии асинхронӣ ва баргардонии ҷудогона: `OpFuture` ҳангоми партофти ҳолати дар роҳ, ҳуқуқи буферро ба контексти слот мегузорад ва қатори лайҳарии асинхрониро мебарорад, ядро бо таъхир баргашт ва баъд аз он буферҳо, блоку бақарзгирифтаи ҳалқаи буфер ё тавсифкунандаи қабули нав озод мешаванд
- Пешниҳоди якбора бо интизорӣ: polling-и бӯдонокунӣ ва пешниҳоди мавқуъ бо ҳамон `submit_and_wait(1, ...)` ба ядро дохил мешаванд; давраи интизорӣ дигар барои пешниҳод як даъвати системавӣ илова намепардозад.
- Истифодаи такрории буферҳои муваққатӣ: кушодани роҳҳои кӯтоҳ ва scatter-gather-и хурд `ScratchPool`-и муштаракро дар дохили драйвер истифода мебранд; буферҳои роҳ ва ҷадвали `iovec` аз давра ба давра такрор мешаванд, ҳангоми бошорӣ бо танзими ҳадди нигоҳдорӣ баргардада мешаванд.
- Ёфтани слот бо як маротиба: рӯйдодҳои анҷом бо як `get_checked_mut` ҳамзамон наслро тасдиқ мекунанд ва слотро мегиранд; анҷомҳои озодшуда ё мӯҳлатгузашта бевосита партофта мешаванд, бозгашт ба ҷадвал вуҷуд надорад.
- Вайронкунии ҳамкорӣ: `LinuxFile` ва `LinuxSock` як `Rc<OwnedFd>`-и якҳастаро мутаваққиф мебошанд; амалҳои дар роҳи анҷом ҳар кадом клон доранд; `Drop` тавассути `file_drop` / `sock_drop`-и пешфарз дар рӯдхонаи даъвокунанда бехатари бекорсозӣ озод карда мешавад, вазифаҳо ба навбат гузошта намешаванд.
- Баргардонии бошорӣ бо шарт: `has_dirty_reclaim` танҳо ҳангоми пайдои саҳифаҳои баргардониданӣ дар slab, қайдшудани хуки баргардонӣ ё фазолидани буфери мавқуъ аз ҳадди нигоҳдорӣ содир мешавад; давраи бошорӣ инчунин бе-фаъолияти бесарҳад хомӯш шуда метавонад.
- Пайҳатҳои хусусияти амудӣ: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` ҳар кадом мудирияти мустақили компилатсия доранд; мақсадҳои ғайри-Linux боз ҳам бе мушкилӣ компилатсия мешаванд, танҳо `LinuxError` содир мешавад

## Мудирияти хусусиятҳо

| Номи хусусият         | Фаъолшавии ҳамроҳ                       | Имконоти нав                                                                                                           |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Хусусияти поёнии холӣ | Не                                      | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                   |
| `net`                 | Не                                      | Ҷадвали спарси слотҳои собити файлҳо, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                    |
| `tcp`                 | `net`                                   | Иҷрои `TcpDriver`, қабули идоракунандаи ҳалқаи буфер (бо бозомӯзӣ `ENOBUFS`) ва бозгашти навишти бекопия `SEND_ZC`     |
| `ktls`                | Не (бо `tcp` бояд ҳамраҳон омада бошад) | Насби калиди `SOL_TLS` / `TCP_ULP` ва `AsKtlsFd`                                                                       |
| `udp`                 | `net`                                   | Иҷрои `UdpDriver`, фиристониш ва қабули партиявии 64 даҳидагӣ, ҷамъбасти GSO/GRO ва роҳи бебоздории зуд барои партобҳо |
| `uds`                 | `net`                                   | Иҷрои `UdsDriver`, сокетҳои роҳ ва хонаи асим `AF_UNIX`, қабул ва фиристониши асинхронӣ                                |
| `fs`                  | Не                                      | `LinuxFile`, `FsDriver` хондиш ва навишти мустақар, `O_DIRECT`, `fsync`/`fdatasync`, пештағинӣ ва идоракунии директорӣ |

Вақте ҳам `fs` ва ҳам `tcp` фаъол бошанд, `LinuxDriver` иҷрои иловагии `SendFileDriver`-ро дастрас мекунад ва тавассути пули лӯлаҳо бо `splice` интиқоли бекопия аз файл ба сокетро анҷом медиҳад

## Сохтори файлҳо

- `src/lib.rs`: ташкили модулҳо, мудирияти хусусиятҳо ва содироти ошкори рӯи crate
- `src/error.rs`: `LinuxError` ва табдили он ба `io::Error`
- `src/topo.rs`: таҳлили топологии `LinuxTopo` (бо риояи квотаси cgroup/cpuset) ва `LinuxClock`
- `src/uring/abi.rs`: сохторҳои ядроии `io_uring`, доимӣҳо, `op_code` ва фармоишҳои системаии коркардшуда
- `src/uring/ring.rs`: инъикоси ҳотироти ҳалқа, паешрафти курсорҳои тақдимот ва анҷом
- `src/uring/mod.rs`: иҷрои даври ҳодисаҳо барои `LinuxPlatform` ва `LinuxDriver`
- `src/wake.rs`: аломаи бозомии атомӣ, `eventfd` ва иҷрои будонидан тавассути ҳалқаи паҳам `LinuxWake`
- `src/cancel.rs`: `UringOp`, `OpFuture`, ҳолати баргардонии лайҳарӣ ва примитивҳои моҳим
- `src/net.rs`: слотҳои спарси собити файлҳо, `LinuxSock`, `UnboundSock`, `LinuxBufPool` ва `NetDriver`
- `src/bufring.rs`: ҳалқаи буфери бақайдгирифташудаи ядро `PbufRing` ва баргардонии слотҳо
- `src/tcp.rs`: `TcpDriver`, қабул ва фиристониши векторӣ ва сохтани пайвасти `MSG_FASTOPEN`
- `src/tcp_zc.rs`: қабули идоракунанда, худшифои `ENOBUFS` дар ҳалқаи буфер ва фиристониши бекопия `SEND_ZC`
- `src/ktls.rs`: сохтори калиди `SOL_TLS` ва `install_ktls_key`
- `src/udp.rs`: `UdpDriver`, кодиш ва декоди паҳои идоракунии GSO/GRO ва бозгашти худкор вақте ядро дастгирӣ накунад
- `src/uds.rs`: `UdsDriver` ва баргардонии тавсифкунандаи қабули пайвасти ҷудогона
- `src/fs.rs`: `LinuxFile` ва `FsDriver` бо тамоми примитивҳои асинхронии файлӣ, директорӣ ва ҳамрасмӣ
- `src/splice.rs`: идоракунии пули лӯлаҳо ва `SendFileDriver`
- `examples/wake_cancel.rs`: намоиши будонидани байни хатҳо, амали холӣ асинхронӣ ва баргардонии буфер бо моҳим

## Истифода ва сатҳи мубодила

Намуни пурраи иҷрошавандаи зер мувофиқи `examples/wake_cancel.rs`:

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

### Ракуни асосӣ ва будонидани байни-ядроӣ

- `LinuxPlatform` иҷрои `Platform`-ро дорад, тавассути `new_driver` намунаи `Rc<LinuxDriver>`-ро ба хати ҷорӣ пайваст мекунад ва `LinuxWake`-ро барои мубодилаи байни хатҳо дастрас месозад
- `LinuxDriver` `IoDriver`-ро иҷро мекунад (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) ва `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ҳамчунин усулҳои мушоҳидаи ҳолатро (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) пешниҳод мекунад.
- `LinuxWake` иҷрои `RemoteWake`-ро дорад; `wake` барои хатҳои оддӣ дастрас аст, `wake_from_core` вақте хати даънок радарро дар бар дорад, авлавиятро ба фиристониши мустақими ҳалқаи паҳам мекунад
- `op_code` доимии оператсияҳои `io_uring`-ро, ки дар санҷишҳои дохилӣ истифода мешаванд, ошкор мекунад

### Кашфи топология ва соат

- `LinuxTopo` иҷрои `Topology`-ро дорад, CPU-ҳои система, нодаҳои NUMA, гурӯҳҳои хатҳои афзоишӣ ва маҳдудиятҳои cpuset/cgroup-ро мекунад ва пайвасти ядроӣ таъмин мекунад
- `LinuxClock` иҷрои `Clock`-ро дорад, `mono_now_ns` аломати вақти монотоникии наносекундагиро бармегардонад
- `platform::IS_NATIVE` нишон медиҳад, ки сохтнокунии ҷорӣ барои платформаи Linux аст ё не

### Сокетҳои умумӣ ва ҷадвали собити файлҳо

Лазим аст хусусияти `net` фаъол бошад

- `UnboundSock` тавсифкунандаи пойнии сокетеро, ки ба ҳалқаи мушаххаси `io_uring` пайваст нашудааст, дар бар мегирад (иҷрои `AsRawFd` ва `AsFd` дорад, `domain` / `sock_type` оила ва навъи протоколро нишон медиҳад) ва тавассути `sock_adopt` ба якаи мақсаддор интиқол дода мешавад
- `LinuxSock` индекси слоти собити файлро, ки тахминӣ аст (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) дар бар мегирад ва бо таҷҳизшавии ҳуқуқ худкор слотро аз қайд мебардорад ва тавсифкунандаро пӯшидан мекунад
- `LinuxBufPool` ва `LinuxManagedBuf` буфери қабулро бо идоракунии аренаи саҳифаҳо таъмин мекунанд; дастгирии бақайдгирии ҳалқаи буфери ядроӣ доранд (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`)
- `LinuxDriver` `NetDriver`-ро иҷро мекунад (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop`-и пешфарз) ва сурогаҳои мушоҳида ва polling-и ҷадвали устувори файллҳоро (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) пешниҳод мекунад.

### Интиқоли TCP ва рамзиёти ядроӣ

- Баъд аз фаъол шудани хусусияти `tcp`, `LinuxDriver` иҷрои `TcpDriver`-ро дорад, ки `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (бо дастгирии сохтани пайвасти TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ва `tcp_shutdown`-ро дар бар мегирад
- Вақте ҳам `tcp` ва ҳам `ktls` фаъол бошанд, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, доимии `TLS_CIPHER_*` ва сохторҳои ҷинси `TlsCryptoInfo` содир мешаванд; `LinuxSock` иҷрои дастраси `AsKtlsFd` дорад, ки калиди қабул ва фиристонишро ба ядро ворид мекунад

### Партиявӣ ва ҷамъбасти парчаҳо барои UDP

Лазим аст хусусияти `udp` фаъол бошад

- `LinuxDriver` иҷрои `UdpDriver`-ро дорад, ки самти мушаххаси ҷорӣ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), қабул ва фиристониши якпаҳам ва партиявӣ асинхронӣ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ва роҳи бебоздории зуд (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) дар бар мегирад
- Паси партия ба 64 даҳидагӣ маҳдуд аст, ченаки максималии парчаи GSO барои як даҳидагӣ ба оилаи протокол танзим мешавад: 65507 байт барои IPv4 / 65487 байт барои IPv6-и аслӣ (агар санҷиши `gso_max_seg` бокӯбӣ ё пастшавӣ овард, 1 бармегардонида мешавад); вақте ядро `UDP_SEGMENT`-ро дастгирӣ накунад ё хатои беш аз ҳад барояд, худкор ба парчаҳо тақсим карда ё роҳи `sendmmsg` иваз карда мешавад

### Сокетҳои домени Unix

Лазим аст хусусияти `uds` фаъол бошад

- `LinuxDriver` иҷрои `UdsDriver`-ро дорад, ки `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ва `uds_shutdown`-ро таъмин мекунад, бо дастгирии сокетҳои роҳ ва хонаи асим

### Амолишҳои файлӣ ва фиристониши бекопия

- Бо фаъол кардани хусусияти `fs`, `LinuxFile` (бо `raw_fd` ва `AsRawFd`) содир мешавад; `LinuxDriver` `FsDriver`-ро иҷро мекунад ва `direct_supported`-ро ҳамчун кӯшиш, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` ва `SyncMode::Barrier` аз роҳи `IORING_FSYNC_DATASYNC` мегузаранд), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop`-и пешфарз, инчунин `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`-ро пешниҳод мекунад.
- Вақте ҳам `fs` ва ҳам `tcp` фаъол бошанд, `LinuxDriver` иҷрои `SendFileDriver::send_file_raw`-ро дорад, ҷуфт лӯлаҳои дохил ба якро захира мекунад ва тавассути `splice` қисми файлҳоро ба сокетҳои равонӣ асинхронӣ интиқол медиҳад

### Сохтнокунии бардӯз-бардӯз барои ғайри-Linux

Дар мақсадҳои ғайри-Linux радарҳо, бастаҳои шабакавӣ ва намудҳои файлӣ содир намешаванд, танҳо `LinuxError` ва `From<LinuxError> for io::Error` нигоҳ дошта мешаванд, то ки коргоҳи болоӣ дар муҳитҳои macOS, Windows ва дигар платформаҳо компилатсия ва санҷиши байниплатформаро бе мушкилӣ анҷом диҳад
