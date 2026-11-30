[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Linux бекенд hio раундтајма, директно имплементиран на сурог `io_uring` кернел интерфејсу, обезбеђује једном језгру извршног циклуса: детекцију топологије, хибридно будњење, фиксне слотове датотека, TCP, кернел TLS, UDP батчно прање и слање са сегментном агрегацијом, Unix домен сокетови и асинхроне примитиве за датотеке.

Комплејт-кернел захтеви држе буфер и описно стање до врата, док обични системски нитови не припадају ни једном прстену. `hio_linux` фиксира инстанце прстена, в-полету слотове и пул буфера на један радни језгро, међунитовски дељен је само будњак `LinuxWake`; будњење приоритетно иде преко дељеног атомског флага будности, радни језгро истог процеса може директно доставити завршне догађаје преко прстена порука.

## Кључне карактеристике

- Нула-инкапсулација кернел интерфејса: ставки подносног реда, ставки завршног реда и заједничке врхове прстена мапирају се бита-по-бита према кернел ABI, валидирани компилацијским асерцијама величине и помераја, без трећостручних завојних библиотека.
- Прогресивна преговарачка способност: иницијализација прстена повлака `EINVAL` знакове према степеноу подршке кернел верзије, детекција оперативних кодова и регистрација описива прстена укључују се у меру могућности и повлаче се на генеричке путање када недостају.
- Хибридно међу-језгро будњење: `LinuxWake` држи флаг будности, `eventfd` и циљани описник прстена; када циљани језгро није у спавању, не активира се системски позив, међу радним језгрима приоритетно се користи `IORING_OP_MSG_RING` нула-ручка достављање, обични нитови повлаче на `eventfd`.
- Асинхрона отмена и повлачење сироса: `OpFuture` када се в-полету стање одбаци преноси власништво буфера на контекст слота и поставља асинхрону отмену у ред, након кашњења кернела вратања ослобађа се буфер, позајмљени блок прстена буфера или нови примајући описник.
- Jednostruko čekanje pri slanju: polling za buđenje i stagirani slanje ulaze u jezgro istom `submit_and_wait(1, ...)` pozivom; krug čeka više ne plaća dodatni sistemski poziv radi slanja.
- Ponovna upotreba privremenog međuspremnika: otvaranje kratkim putanjama i mali scatter-gather dele `ScratchPool` unutar drajvera; bufer putanje i `iovec` tabela se ponovo koriste po krugovima, a opuštanje u praznom hodu se prigušuje po zadržanom maksimumu.
- Jednostruko traženje slota: događaj završavanja koristi jedan poziv `get_checked_mut` da istovremeno proveri generaciju i uzme slot; već oslobođene ili istekle završnice se direktno oducaju, bez ponovnog traženja po tabeli.
- Sinhrono uništavanje: `LinuxFile` i `LinuxSock` dele zajednički `Rc<OwnedFd>`; operacije u toku svake drže klon; `Drop` preko podrazumevanog `file_drop` / `sock_drop` bezbedno oslobađa na nitko poziva, bez stavljanja zadataka u red.
- Uslovno opuštanje u praznom hodu: `has_dirty_reclaim` postavlja istinu samo kada u slabu ima oporavljivih stranica, kada je registrovan oporavljivi hak ili kada stagirani bufer prelazi zadržani maksimum; prazan krug može neograničeno da blokira bez praznog kruganja.
- Ортогоналне сеченија карактеристика: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` свако независно гати компилацију; не-Linux циљови и даље се компилују исправно, извозе се само `LinuxError`.

## Гати карактеристика

| Име карактеристике                  | Активира уз                       | Нове способности                                                                                                                         |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Подразумевана празна карактеристика | Нема                              | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                     |
| `net`                               | Нема                              | Редукантна табела фиксних слотова датотека, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                |
| `tcp`                               | `net`                             | Имплементација `TcpDriver`, хостирано примање преко прстена буфера (укључујући `ENOBUFS` поновопуна) и `SEND_ZC` нула-копирање повлачење |
| `ktls`                              | Нема (потребно истовремено `tcp`) | `SOL_TLS` / `TCP_ULP` инсталација кључева и `AsKtlsFd`                                                                                   |
| `udp`                               | `net`                             | Имплементација `UdpDriver`, батчно прање/слање 64 пакета, GSO/GRO сегментна агрегација и неблокеријућа брза путања                       |
| `uds`                               | `net`                             | Имплементација `UdsDriver`, `AF_UNIX` путање и асинхрону повезивање и прање/слање апстрактних сокетова                                   |
| `fs`                                | Нема                              | `LinuxFile`, `FsDriver` фиксирано читање/писање, `O_DIRECT`, `fsync`/`fdatasync`, пре-алокација и управљање директоријумом               |

Када су истовремено укључени `fs` и `tcp`, `LinuxDriver` додатно имплементира `SendFileDriver`, користећи пул цеви за нула-копирање преношење датотеке на сокет преко `splice`.

## Структура датотека

- `src/lib.rs`: организација модула, гати карактеристика и јавни извоз корена крејта.
- `src/error.rs`: `LinuxError` и конверзија у `io::Error`.
- `src/topo.rs`: `LinuxTopo` резоулција топологије (поштује cgroup/cpuset квоте) и `LinuxClock`.
- `src/uring/abi.rs`: кернел структуре `io_uring`, константе, `op_code` и обавезе системских позива.
- `src/uring/ring.rs`: меморијско мапирање прстена, померање курсора подношења и завршетка.
- `src/uring/mod.rs`: имплементација догађајног циклуса `LinuxPlatform` и `LinuxDriver`.
- `src/wake.rs`: атомски флаг будности, `eventfd` и прстен-порука будњење имплементација `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` машина стања за отмену-повлачење и примитива истека.
- `src/net.rs`: редукантни фиксни слотови датотека, `LinuxSock`, `UnboundSock`, `LinuxBufPool` и `NetDriver`.
- `src/bufring.rs`: кернел регистровани прстен буфера `PbufRing` и повлачење слотова.
- `src/tcp.rs`: `TcpDriver`, векторско прање/слање и `MSG_FASTOPEN` повезивање.
- `src/tcp_zc.rs`: хостирано примање, аутоматско поправљање `ENOBUFS` прстена буфера и `SEND_ZC` нула-копирање слање.
- `src/ktls.rs`: `SOL_TLS` структура кључева и `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO кодовање/декодовање контролних порука и аутоматско повлачење када кернел није подржан.
- `src/uds.rs`: `UdsDriver` и повлачење сироских описива примајућих конекција.
- `src/fs.rs`: `LinuxFile` и `FsDriver` комплетан скуп асинхроних примитива за датотеке, директоријуме и синхронизацију.
- `src/splice.rs`: пул управљање цевима и `SendFileDriver`.
- `examples/wake_cancel.rs`: демо међунитовског будњења, асинхроних нула-операција и повраћања буфера по истеку.

## Користење и интерфејс

Следећи комплетан изводљив пример одговара `examples/wake_cancel.rs`:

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

### Основни драйвер и међу-језгро будњење

- `LinuxPlatform` имплементира `Platform`, преко `new_driver` креира `Rc<LinuxDriver>` везан за текући нит и `LinuxWake` који се може пренети међу нитовима.
- `LinuxDriver` implementira `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) i obezbeđuje `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` kao i metode za posmatranje stanja (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` имплементира `RemoteWake`, `wake` за обичне нитове, `wake_from_core` када позивајући нит држи драйвер приоритетно иде преко прстена порука директно.
- `op_code` излаже константе оперативних кодова `io_uring` које користе интерне пробе.

### Детекција топологије и сат

- `LinuxTopo` имплементира `Topology`, чита системске CPU, NUMA чворове, хипер-тред групе и cpuset/cgroup ограничења и обезбеђује везивање афинитета језгра.
- `LinuxClock` имплементира `Clock`, `mono_now_ns` враћа монотону наносекундну временску ознаку.
- `platform::IS_NATIVE` означава да ли је тренутна изградња усмерена на Linux платформу.

### Генерички сокетови и табела фиксних датотека

Потребно укључити `net` карактеристику.

- `UnboundSock` упакива нижњи сокет описник не-везан за конкретан `io_uring` прстен (имплементира `AsRawFd` и `AsFd`, `domain` / `sock_type` за преглед породице протокола и типа), може се мигровати на циљани језгро преко `sock_adopt`.
- `LinuxSock` монтира опционални индекс фиксног слота датотеке (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), са распадањем власништва аутоматски откачује слот и затвара описник.
- `LinuxBufPool` и `LinuxManagedBuf` обезбеђују страница-арена управљање примајућих буфера; подржавају кернел регистрацију прстена буфера (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementira `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, podrazumevani `sock_drop`) i obezbeđuje posmatranje i polling interfejs fiksnog tabele fajlova (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP трансфер и кернел енкрипција

- Након укључивања `tcp` карактеристике, `LinuxDriver` имплементира `TcpDriver`, обухвата `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (подржава TFO повезивање), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`.
- Када су истовремено укључени `tcp` и `ktls`, извозе се `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` константе и `TlsCryptoInfo` серијске структуре, `LinuxSock` обезбеђује употребљив `AsKtlsFd` за убацивање примајућих/слајућих кључева у кернел.

### UDP батчно прање и сегментна агрегација

Потребно укључити `udp` карактеристику.

- `LinuxDriver` имплементира `UdpDriver`, укључујући синхрону конфигурацију (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрону једно-пакет и батчно прање/слање (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) и неблокеријуће брзе путање (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Максимум по батчу је 64 датаграма, GSO једно-пакетно оптерећење максимум по породици протокола конвергира на IPv4 65507 бајта / нативни IPv6 65487 бајта (`gso_max_seg` проба неуспех или повлачење враћа 1); када кернел не подржава `UDP_SEGMENT` или грешка преко лимита, аутоматски се дели или пребацује на `sendmmsg` путање слања.

### Unix домен сокетови

Потребно укључити `uds` карактеристику.

- `LinuxDriver` имплементира `UdsDriver`, обезбеђује `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`, подржава путање и апстрактни називни простор сокетова.

### Операције над датотекама и нула-копирање слање

- Omogućavanjem `fs` mogućnosti izvozi se `LinuxFile` (`raw_fd` i `AsRawFd`); `LinuxDriver` implementira `FsDriver` i obezbeđuje otkrivanje `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` i `SyncMode::Barrier` idu preko `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, podrazumevani `file_drop`, kao i `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Када су истовремено укључени `fs` и `tcp`, `LinuxDriver` имплементира `SendFileDriver::send_file_raw`, кешира парне цеви унутар језгра и преко `splice` асинхрон преноси датотечне интервале на стриминг сокет.

### Не-Linux крос-изградња

На не-Linux циљовима не извозе се драйвери, мрежне нити датотечне типове, само се задржавају `LinuxError` и `From<LinuxError> for io::Error`, обезбеђујући да горњи радни простор може завршити међуплатформу компилацију и проверу на macOS, Windows и другим окружњима.
