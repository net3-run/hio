[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Бэкенд Linux асяроддзя выканання hio, рэалізаваны непасрэдна на першасных інтэрфейсах ядра `io_uring`, прадастаўляе цыклу выканання на адным ядры выяўленне тапалогіі, гібрыднае абуджэнне, слоты фіксаваных файлаў, TCP, TLS у ядры, пакетную апрацоўку UDP, сегментацыю і агрэгацыю, сокеты дамена Unix і асінхронныя файлавыя прымітывы.

Запыты ядра, арыентаваныя на завяршэнне, утрымліваюць буферы і стан дэскрыптара да вяртання, а звычайныя сістэмныя патокі не належаць ні да аднаго кольца. `hio_linux` прывязвае асобнікі кольца, слоты аперацый у выкананні і пулы буфераў да аднаго працоўнага ядра; паміж патокамі распаўсюджваецца толькі дэскрыптар абуджэння `LinuxWake`. Пры абуджэнні перавага аддаецца агульнаму атамарнаму сцягу абуджанасці, а працоўныя ядры таго ж працэса могуць непасрэдна дастаўляць падзеі завяршэння праз кольца паведамленняў.

## Асноўныя асаблівасці

- Інтэрфейсы ядра без абгортак: элементы чэргі адпраўкі, элементы чэргі завяршэння і агульныя загалоўкі кольца пабайтава адлюстроўваюцца паводле ABI ядра, а іх памеры і зрушэнні правяраюцца сцвярджэннямі падчас кампіляцыі, без выкарыстання старонніх бібліятэк-абгортак.
- Паступовае ўзгадненне магчымасцей: пры ініцыялізацыі кольца сцягі, якія прыводзяць да `EINVAL`, паслядоўна адключаюцца з улікам іх падтрымкі дадзенай версіяй ядра; выяўленне кодаў аперацый і рэгістрацыя дэскрыптараў кольца па магчымасці ўключаюцца, а пры іх адсутнасці выконваецца вяртанне да агульнага шляху.
- Гібрыднае абуджэнне паміж ядрамі: `LinuxWake` захоўвае сцяг абуджанасці, `eventfd` і дэскрыптар мэтавага кольца; калі мэтавае ядро не спіць, сістэмны выклік не выконваецца. Пры абуджэнні паміж працоўнымі ядрамі перавага аддаецца дастаўцы праз `IORING_OP_MSG_RING` без дэскрыптара, а звычайныя патокі вяртаюцца да `eventfd`.
- Асінхронная адмена і ўтылізацыя сірат: пры знішчэнні `OpFuture` у стане выканання ўласнасць на буфер перадаецца кантэксту слота, а асінхронная адмена ставіцца ў чаргу; пасля затрыманага вяртання ядром вызваляюцца буфер, запазычаны блок буфернага кольца або зноў атрыманы дэскрыптар.
- Адзіная падаўка з чакаваннем: прабуджальны апрос і тымчасовая падаўка трапіваюць у ядро праз адзін і той жа выклік `submit_and_wait(1, ...)`; раўнд чакаання больш не ўносіць дадатковы сістэмны выклік за падаўку.
- Пераўжыванне тымчасовых буфераў: кароткі шлях адкрыцця і невялікія scatter-gather абарачэнні выкарыстоўваюць агульны `ScratchPool` драйвера; буфер шляху і табліца `iovec` пераўжываюцца паміж раўндамі, у беспрэцэдным стане аднаўленне дэмпіруецца па ліміце захавання.
- Адзіны пошук слота: падзея завяршэння адным выклікам `get_checked_mut` адначасова правярае пакаленне і атрымлівае слот; выдаленыя або просрочаныя завяршэнні проста выкідваюцца, без паўторнага пошуку ў табліцы.
- Сінхроннае разбурэнне: `LinuxFile` і `LinuxSock` раздзяляюць адзінае ядро `Rc<OwnedFd>`, аперацыі ў палёце трымаюць клары; `Drop` праз стандартныя `file_drop` / `sock_drop` адменазбяспечна вызваляе рэсурсы ў паток выклікача, не ставячы задачы ў чагу.
- Умоўнае беспрэцэднае аднаўленне: `has_dirty_reclaim` устаўляецца толькі тады, калі ў slab з'яўляюцца аднаўляльныя старонкі, зарэгістраваны хук аднаўлення або тымчасовы буфер перавысіў ліміт захавання; пры гэтым цыкл беспрэцэднай працы можа блакавацца бясконца, не кручачы напустую.
- Артаганальныя сегменты магчымасцей: `net`, `tcp`, `udp`, `uds`, `fs` і `ktls` незалежна кіруюцца ўмоўнай кампіляцыяй; мэтавыя платформы, адрозныя ад Linux, па-ранейшаму кампілююцца, але экспартуюць толькі `LinuxError`.

## Кіраванне магчымасцямі

| Назва магчымасці                     | Дадаткова ўключае                            | Новыя магчымасці                                                                                                                                                                   |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Пусты набор магчымасцей па змаўчанні | Няма                                         | `LinuxPlatform`、`LinuxDriver`、`LinuxWake`、`LinuxTopo`、`LinuxClock`、`LinuxError`                                                                                               |
| `net`                                | Няма                                         | Разрэджаная табліца слотаў фіксаваных файлаў, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                                        |
| `tcp`                                | `net`                                        | Рэалізацыя `TcpDriver`, кіраваны прыём пакетаў праз буфернае кольца (уключаючы паўторнае папаўненне пры `ENOBUFS`) і запіс з нулявым капіраваннем праз `SEND_ZC` з запасным шляхам |
| `ktls`                               | Няма (патрабуе адначасовага ўключэння `tcp`) | Устаноўка ключоў `SOL_TLS` / `TCP_ULP` і `AsKtlsFd`                                                                                                                                |
| `udp`                                | `net`                                        | Рэалізацыя `UdpDriver`, пакетная адпраўка і прыём па 64 пакеты, сегментацыя і агрэгацыя GSO/GRO, а таксама неблакуючы хуткі шлях апрацоўкі серый                                   |
| `uds`                                | `net`                                        | Рэалізацыя `UdsDriver`, асінхроннае ўстанаўленне злучэнняў, адпраўка і прыём для сокетаў `AF_UNIX` са шляхамі і ў абстрактнай прасторы імёнаў                                      |
| `fs`                                 | Няма                                         | `LinuxFile`, пазіцыйнае чытанне і запіс `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, папярэдняе размеркаванне і кіраванне каталогамі                                               |

Пры адначасовым ўключэнні `fs` і `tcp` `LinuxDriver` дадаткова рэалізуе `SendFileDriver`, выкарыстоўваючы пул каналаў для перадачы файла ў сокет з нулявым капіраваннем праз `splice`.

## Структура файлаў

- `src/lib.rs`: арганізацыя модуляў, кіраванне магчымасцямі і адкрытыя экспарты з каранёвага модуля crate.
- `src/error.rs`: `LinuxError` і пераўтварэнне ў `io::Error`.
- `src/topo.rs`: разбор тапалогіі `LinuxTopo` (з улікам квот cgroup/cpuset) і `LinuxClock`.
- `src/uring/abi.rs`: структуры ядра `io_uring`, канстанты, `op_code` і абгорткі сістэмных выклікаў.
- `src/uring/ring.rs`: адлюстраванне памяці кольца і прасоўванне курсораў адпраўкі і завяршэння.
- `src/uring/mod.rs`: рэалізацыя цыкла падзей `LinuxPlatform` і `LinuxDriver`.
- `src/wake.rs`: рэалізацыя `LinuxWake` для абуджэння праз атамарны сцяг абуджанасці, `eventfd` і кольца паведамленняў.
- `src/cancel.rs`: `UringOp`, аўтамат станоў адмены і ўтылізацыі `OpFuture`, а таксама прымітывы тайм-аўтаў.
- `src/net.rs`: разрэджаныя слоты фіксаваных файлаў, `LinuxSock`, `UnboundSock`, `LinuxBufPool` і `NetDriver`.
- `src/bufring.rs`: зарэгістраванае ў ядры буфернае кольца `PbufRing` і ўтылізацыя слотаў.
- `src/tcp.rs`: `TcpDriver`, вектарная адпраўка і прыём, а таксама ўстанаўленне злучэння з `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: кіраваны прыём пакетаў, самааднаўленне буфернага кольца пры `ENOBUFS` і адпраўка з нулявым капіраваннем праз `SEND_ZC`.
- `src/ktls.rs`: структуры ключоў `SOL_TLS` і `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, кадаванне і дэкадаванне кіруючых паведамленняў GSO/GRO, а таксама аўтаматычны пераход на запасны шлях для ядраў без патрэбнай падтрымкі.
- `src/uds.rs`: `UdsDriver` і ўтылізацыя дэскрыптараў прынятых сірацкіх злучэнняў.
- `src/fs.rs`: поўны набор асінхронных прымітываў `LinuxFile` і `FsDriver` для файлаў, каталогаў і сінхранізацыі.
- `src/splice.rs`: кіраванне пулам каналаў і `SendFileDriver`.
- `examples/wake_cancel.rs`: дэманстрацыя абуджэння паміж патокамі, асінхронных пустых аперацый і вяртання буфера па тайм-аўце.

## Выкарыстанне і інтэрфейсы

Наступны поўны прыklad, які можна запусціць, адпавядае `examples/wake_cancel.rs`:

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

### Базавы драйвер і абуджэнне паміж ядрамі

- `LinuxPlatform` рэалізуе `Platform` і праз `new_driver` стварае прывязаны да бягучага патока `Rc<LinuxDriver>`, а таксама `LinuxWake`, які можна перадаваць паміж патокамі.
- `LinuxDriver` рэалізуе `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) і прадастаўляе `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, а таксама метад назірання за станам (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` рэалізуе `RemoteWake`; `wake` прызначаны для звычайных патокаў, а `wake_from_core`, калі паток, які выклікае, валодае драйверам, аддае перавагу прамой дастаўцы праз кольца паведамленняў.
- `op_code` адкрывае канстанты кодаў аперацый `io_uring`, якія выкарыстоўваюцца ўнутранымі зондамі.

### Выяўленне тапалогіі і гадзіннік

- `LinuxTopo` рэалізуе `Topology`, счытвае звесткі пра CPU сістэмы, вузлы NUMA, групы гіперпатокаў і абмежаванні cpuset/cgroup, а таксама прадастаўляе прывязку да працэсарных ядраў.
- `LinuxClock` рэалізуе `Clock`; `mono_now_ns` вяртае манатонную часавую пазнаку ў нанасекундах.
- `platform::IS_NATIVE` паказвае, ці прызначана бягучая зборка для платформы Linux.

### Агульныя сокеты і табліца фіксаваных файлаў

Патрабуецца ўключыць магчымасць `net`.

- `UnboundSock` інкапсулюе базавы дэскрыптар сокета, не прывязаны да канкрэтнага кольца `io_uring` (рэалізуе `AsRawFd` і `AsFd`; `domain` / `sock_type` дазваляюць праглядаць сямейства пратаколаў і тып); праз `sock_adopt` яго можна перанесці на мэтавае ядро.
- `LinuxSock` захоўвае неабавязковы індэкс слота фіксаванага файла (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); пры знішчэнні ўладальніка слот аўтаматычна выключаецца з рэгістрацыі, а дэскрыптар закрываецца.
- `LinuxBufPool` і `LinuxManagedBuf` прадастаўляюць буферы прыёму, якімі кіруе арэна старонак; падтрымліваецца рэгістрацыя буферных кольцаў у ядры (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` рэалізуе `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, стандартны `sock_drop`) і прадастаўляе інтэрфейс назірання і апросу фіксаванага файлавага рэестра (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### Перадача TCP і шыфраванне ў ядры

- Пасля ўключэння магчымасці `tcp` `LinuxDriver` рэалізуе `TcpDriver`, які ахоплівае `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (з падтрымкай ўстанаўлення злучэння TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` і `tcp_shutdown`.
- Пры адначасовым ўключэнні `tcp` і `ktls` экспартуюцца `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, канстанты `TLS_CIPHER_*` і сямейства структур `TlsCryptoInfo`; `LinuxSock` прадастаўляе рэалізацыю `AsKtlsFd`, якая дазваляе ўстанаўліваць у ядры ключы для адпраўкі і прыёму.

### Пакетная апрацоўка UDP, сегментацыя і агрэгацыя

Патрабуецца ўключыць магчымасць `udp`.

- `LinuxDriver` рэалізуе `UdpDriver`, уключаючы сінхронную канфігурацыю (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асінхронную адпраўку і прыём асобных датаграм і партый (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), а таксама неблакуючыя хуткія шляхі (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Адна партыя можа змяшчаць да 64 датаграм. Максімальная карысная нагрузка аднаго пакета GSO зводзіцца ў залежнасці ад сямейства пратаколаў да 65507 байтаў для IPv4 / 65487 байтаў для натыўнага IPv6 (пры няўдалым зондзіраванні `gso_max_seg` або пасля паніжэння магчымасцей вяртаецца 1); пры адсутнасці ў ядры падтрымкі `UDP_SEGMENT` або памылках з-за перавышэння ліміту аўтаматычна выконваецца падзел або пераключэнне на адпраўку праз `sendmmsg`.

### Сокеты дамена Unix

Патрабуецца ўключыць магчымасць `uds`.

- `LinuxDriver` рэалізуе `UdsDriver`, прадастаўляючы `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` і `uds_shutdown`, з падтрымкай сокетаў са шляхамі і сокетаў у абстрактнай прасторы імёнаў.

### Файлавыя аперацыі і адпраўка з нулявым капіраваннем

- Пасля ўключэння функцыяналу `fs` экспартуецца `LinuxFile` (`raw_fd` і `AsRawFd`), `LinuxDriver` рэалізуе `FsDriver` і прадастаўляе праверку `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` і `SyncMode::Barrier` ідуць праз `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, стандартны `file_drop`, а таксама `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Пры адначасовым ўключэнні `fs` і `tcp` `LinuxDriver` рэалізуе `SendFileDriver::send_file_raw`, кэшуе папарныя каналы для кожнага ядра і праз `splice` асінхронна перадае дыяпазон файла ў паточны сокет.

### Крос-кампіляцыя для платформаў, адрозных ад Linux

Для мэтавых платформаў, адрозных ад Linux, тыпы драйвераў, сеткі і файлаў не экспартуюцца; захоўваюцца толькі `LinuxError` і `From<LinuxError> for io::Error`, што дазваляе выконваць кросплатформенную кампіляцыю і праверку верхнеузроўневай працоўнай прасторы ў macOS, Windows і іншых асяроддзях.
