[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Parêzgeha Linuxê ya runtime-ya hio, bi awayekî rast li ser rêza navîn a xwerû ya `io_uring` hatiye çêkirin, û ji zivirra pêkanîna yekqövmî re teşxîsên topolîjî, xîmkirina tevlihev, qutiyên pelê dewletkirî, TCP, TLS-ya navîn, birêvebirina komî û komkirina beşî ya UDP, qutikên doméya Unix û şêweyên asincron ên pelê pêşkêş dike.

Daxwazên navîn ên qedandî heta vegerê barêjer û rewşa dîskrîpsyonê digirin, zivirên sîstema adî jî bi tu zivirra ve girêdayî nabin. `hio_linux` nimûneya zivir, qutiyên rêwît û havîna barêjerê li ser yek qövmê karkirinê dewlet dike, û tenê destûra xîmkirinê ya `LinuxWake` di navbera zivirên de dihewîne; xîmkirin pêşî bi ala entegre ya hevpar a hişyarbûnê tê kirin, qövmên karkirinê yên di pêvajoyekê de dikarin bûyerên qedandî bi awayekî rast bi rêya zivirra nameyê radest bikin.

## Taybetmendiyên Sereke

- Rêza navîn a bêgirêdan: xalanên rêza pêşkêşkirinê, xalanên rêza qedandinê û sernavê zivirra hevpar li gorî ABI-ya navîn bi awayekî byte-bi-byte tê xêzkirin, û bi nasyarên pîvan û cîhguherîna dema komîlê tên ekrankirin, bêyî bikaranîna libkirina aliyê sêyem.
- Peymanên pêşketî yên taybetmendiyan: destpêkirina zivir li gorî pîvana piştgiriya versiyonê navîn bi ala `EINVAL` paşve dikişe, teşxîsa kodên kar û qeydkirina dîskrîptorên zivir hemî hewl didin ku werin vekirin û dema nebûnê vedigerin rêya giştî.
- Xîmkirina tevlihev a navbera qövman: `LinuxWake` ala hişyarbûnê, `eventfd` û dîskrîptorê zivirra armancgirtî digire; dema qövma armancgirtî xewîn nine, banga sîstemê nayê kirin, xîmkirina navbera qövmên karkirinê pêşî bi rêya radestkirina destûrabûna sifir a `IORING_OP_MSG_RING` tê kirin, zivirên adî vedigerin `eventfd`.
- Betalkirin û wergirtina sêwî ya asincron: dema rewşa rêwît ya `OpFuture` tê terkkirin, xwediyê barêjerê bo konteksta qutiyê tê veguheztin û betalkirina asincron tê dirêjkirin, piştî vegera paşxîn a navîn, barêjer, qutiyên havîna barêjerê yên dewletkirî an dîskrîptorên nûwergirtî tê berdan.
- Radestkirin-çavê yekser: Polîngkirina vekirinê û radestkirina demî bi heman `submit_and_wait(1, ...)` ve navbera kernelê de diçe; xala çavê ji bo radestkirinê careke din serkeftîna sîstêmê nade.
- Bufirên demkî yên dubare: Vekirina rêyê kurt û scatter-gatherê biçûk li nav driverê bi hev re tevlî `ScratchPool` dibin; bufira rêyê û tabloya `iovec` li gorî xalên dubare tên bikaranîn, dema valahiyê bi sînorê mayînê ve bi rêkûpêk tên berdan.
- Jihevqirtîna yekser a cihê: Bûyerê temamkirinê bi yek `get_checked_mut` ve hem temenê kontrol dike û hem cihê distîne; bûyerê temamkirinê ku berdaye an derbasî temenê bûye rast tê defokirin, tablo careke din nayê lêgerîn.
- Vexwarina heman-dem: `LinuxFile` û `LinuxSock` li ser yek `Rc<OwnedFd>` tevlî hev dikin; operasyonên li rêyê her yek klonê hildigire. `Drop` bi `file_drop` / `sock_drop` yên ji hêlê ve li ser xeta bixwestinê bi ewlehiya bêvekirinê tên berdan, karê di nav rêzê de danîn nake.
- Berdana valahiyê bi şertê: `has_dirty_reclaim` tenê dema ku slab de pelgeyên berdanbar derdikevin, hooka berdanê qeydkirî ye, an bufira demî derbasî sînorê mayînê bibe, rast dibe; girtoya valakirinê ji ber vê yekê dikare bêdawî gihewê bêyî valakirinê.
- Qutkirina taybetmendiyên ortogonal: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` her yek bi awayekî serbixwe di dema komîlê de tên girtin; armancên ne-Linux jî dikarin bi awayekî adî werin komîlkirin, tenê `LinuxError` tê derxistin.

## Girtina Taybetmendiyan

| Navê Taybetmendiyê            | Vekirina Tevlihev                         | Qebaleya Nû                                                                                                                                       |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Taybetmendiya vala ya default | Nema                                      | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                              |
| `net`                         | Nema                                      | Tabloya qutiyên pelê dewletkirî ya nevuz, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                           |
| `tcp`                         | `net`                                     | Pêkanîna `TcpDriver`, wergirtina pelê bi havîna barêjerê ya dewletkirî (bi nûwergirtina `ENOBUFS`) û paşveçûna nivîsîna copy-ya sifir a `SEND_ZC` |
| `ktls`                        | Nema (pêdivî bi vekirina `tcp` ya hevpar) | Sazkirina gewrdeyên `SOL_TLS` / `TCP_ULP` û `AsKtlsFd`                                                                                            |
| `udp`                         | `net`                                     | Pêkanîna `UdpDriver`, danîn û wergirtina koma 64 pelê, komkirina beşî ya GSO/GRO û rêya bilez a bêrawestan                                        |
| `uds`                         | `net`                                     | Pêkanîna `UdsDriver`, girêdana asincron û danîn/wergirtina rêyên `AF_UNIX` û qutikên abstract                                                     |
| `fs`                          | Nema                                      | `LinuxFile`, xwendin/nivîsîna dewletkirî ya `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, belavkirina pêşî û birêvebirina pelnerî                  |

Dema ku `fs` û `tcp` bi hev re vekirî ne, `LinuxDriver` bi awayekî zêde pêkanîna `SendFileDriver` vedigire, bi alîkariya havîna seqeyan bi rêya `splice` veguheztina copy-ya sifir ji pelê bo qutikê pêk tîne.

## Rêxistinbûna Pelê

- `src/lib.rs`: Rêxistinbûna modulan, girtina taybetmendiyan û derxistina giştî ya root-a crate.
- `src/error.rs`: `LinuxError` û veguhertina bo `io::Error`.
- `src/topo.rs`: Veqetandina topolîjî ya `LinuxTopo` (li gorî dîwanên cgroup/cpuset) û `LinuxClock`.
- `src/uring/abi.rs`: Agahdariya navîn a `io_uring`, konstant, `op_code` û girêdana banga sîstemê.
- `src/uring/ring.rs`: Xêzkirina memorî ya zivir, pêşkêşkirin û pêşveçûna nîşaneya qedandinê.
- `src/uring/mod.rs`: Pêkanîna zivirra bûyerên `LinuxPlatform` û `LinuxDriver`.
- `src/wake.rs`: Ala entegre ya hişyarbûnê, `eventfd` û pêkanîna xîmkirina zivirra nameyê ya `LinuxWake`.
- `src/cancel.rs`: Makîna rewşê ya betalkirin û wergirtinê ya `UringOp`, `OpFuture` û şêweyên derbasbûna demê.
- `src/net.rs`: Qutiyên pelê dewletkirî yên nevuz, `LinuxSock`, `UnboundSock`, `LinuxBufPool` û `NetDriver`.
- `src/bufring.rs`: Zivirra barêjera navîn-qeydkirî ya `PbufRing` û wergirtina qutiyên.
- `src/tcp.rs`: `TcpDriver`, danîn/wergirtina vektorî û girêdana `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: Wergirtina pelê ya dewletkirî, başkirina xwe-xwe ya `ENOBUFS` ya zivirra barêjerê û danîna copy-ya sifir a `SEND_ZC`.
- `src/ktls.rs`: Agahdariya gewrdeya `SOL_TLS` û `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, kodekirina/vekodekina nameyên kontrola GSO/GRO û paşveçûna xwe-xwe ya navîn a nepêşkêşikirî.
- `src/uds.rs`: `UdsDriver` û wergirtina dîskrîptorên wergirtina girêdanên sêwî.
- `src/fs.rs`: `LinuxFile` û pakêta tevahî ya şêweyên asincron ên pelê, pelnerî û senkronîzasyonê ya `FsDriver`.
- `src/splice.rs`: Birêvebirina havîna seqeyan û `SendFileDriver`.
- `examples/wake_cancel.rs`: Nîşandayîna xîmkirina navbera zivir, çalakiyên asincron ên vala û vegerê barêjera derbasbûna demê.

## Bikaranîn û Destûr

Nimûneya bêkêmasî û pêkan ya jêr li gel `examples/wake_cancel.rs` ye:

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

### Kerên Sereke û Xîmkirina navbera Qövman

- `LinuxPlatform` pêkanîna `Platform` vedigire, bi rêya `new_driver` `Rc<LinuxDriver>` ya girêdayî zivirra niha û `LinuxWake` ya gengaz ji bo veguheztinê navbera zivirên çêdike.
- `LinuxDriver` `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) digihîne, û `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` û rêbazên ceribandina rewşê (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) peyda dike.
- `LinuxWake` pêkanîna `RemoteWake` vedigire, `wake` ji bo zivirên adî tê bikaranîn, û dema ku zivirra bangker xwediyê kereke ye, `wake_from_core` pêşî bi rêya radestkirina rast a zivirra nameyê pêşve diçe.
- `op_code` konstantên kodên kar ên `io_uring` ya bikaranîn ji bo teşxîsa navxweyî vedigire.

### Teşxîsa Topolîjî û Saet

- `LinuxTopo` pêkanîna `Topology` vedigire, CPU-ya sîstemê, nodên NUMA, komên super-thread û sînorkirina cpuset/cgroup dixwîne û girêdana xwezayî ya qövmê pêşkêş dike.
- `LinuxClock` pêkanîna `Clock` vedigire, `mono_now_ns` nîşaneya demê ya nanosantiyê ya monoton vedigere.
- `platform::IS_NATIVE` nîşan dide ka komîla niha li ser platforma Linuxê ye an na.

### Qutikên Giştî û Tabloya Pelê Dewletkirî

Pêdivî ye taybetmendiya `net` vekirî bibe.

- `UnboundSock` dîskrîptorê qutikê ya binî ya ne girêdayî zivirreke `io_uring`-ê ya taybet giran dike (pêkanîna `AsRawFd` û `AsFd`, `domain` / `sock_type` ji bo dîtina malbata protokol û cûreyê), û bi rêya `sock_adopt` dikare bo qövma armancgirtî were veguheztin.
- `LinuxSock` nîşana qutiyên pelê dewletkirî ya veguherbar (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) vedigire, û bi şikestina xwediyê xwe qutiyê bi awayekî xwe-xwe bê qeydkirin û dîskrîptorê tê girtin.
- `LinuxBufPool` û `LinuxManagedBuf` barêjera wergirtinê ya bi rêxistinê li ser areneya pelê pêşkêş dikin; qeydkirina zivirra barêjerê ya navîn (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`) piştgirî dike.
- `LinuxDriver` `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` ya ji hêlê) digihîne, û pergalê ceribandina tabloya çêkirdî ya pelê û polîngê (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) peyda dike.

### Guheztina TCP û Vegozhdana Navîn

- Piştî vekirina taybetmendiya `tcp`, `LinuxDriver` pêkanîna `TcpDriver` vedigire, û bi awayekî zêde `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (bi piştgiriya girêdana TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` û `tcp_shutdown` tê de tê kirin.
- Dema ku `tcp` û `ktls` bi hev re vekirî ne, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, konstantên `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` û pakêta agahiya `TlsCryptoInfo` tê derxistin, `LinuxSock` pêkanîna `AsKtlsFd` ya gengaz pêşkêş dike ji bo standardkirina gewrdeyên wergirtin û danînê bo navîn.

### Birêvebirina Komî û Komkirina Beşî ya UDP

Pêdivî ye taybetmendiya `udp` vekirî bibe.

- `LinuxDriver` pêkanîna `UdpDriver` vedigire, û bi awayekî zêde danasîna senkron (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), danîn û wergirtina asincron a pelê yek û komî (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) û rêya bilez a bêrawestan (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) tê de tê kirin.
- Sînorê koma yek 64 datgrame, sînorê barêjera pelê yek ê GSO li gorî malbata protokolê ber bi IPv4 65507 byte / IPv6-ya xwerû 65487 byte ve tê berçavkirin (piştî nepêkanîn an paşveçûna teşxîsa `gso_max_seg` vedigere 1); dema navîn `UDP_SEGMENT` piştgirî nake an sînor derbaskirin tê xeletkirin, bi awayekî xwe-xwe tê qutkirin an veguheztina rêya `sendmmsg` ji bo danînê.

### Qutikên Doméya Unix

Pêdivî ye taybetmendiya `uds` vekirî bibe.

- `LinuxDriver` pêkanîna `UdsDriver` vedigire, û bi awayekî zêde `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` û `uds_shutdown` pêşkêş dike, bi piştgiriya qutikên rê û navborî.

### Çalakiyên Pelê û Danîna Copy-ya Sifir

- Demay `fs` taybetiyê vebe, `LinuxFile` (`raw_fd` û `AsRawFd`) derdikeve; `LinuxDriver` `FsDriver` digihîne, `direct_supported` lêgerînê, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` û `SyncMode::Barrier` bi rêya `IORING_FSYNC_DATASYNC` ve diçin), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` ya ji hêlê, û `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` peyda dike.
- Dema ku `fs` û `tcp` bi hev re vekirî ne, `LinuxDriver` pêkanîna `SendFileDriver::send_file_raw` vedigire, seqeyên hevpar ên navxweyî vedigire û bi rêya `splice` beşên pelê bi awayekî asincron bo qutika veguherîner vediguhezîne.

### Komîla Krîs a ne-Linux

Li ser armancên ne-Linux, celebên kerek, tor û pelê nayên derxistin, tenê `LinuxError` û `From<LinuxError> for io::Error` dimînin, bicîhkirin ku kargeha jorîn di hawîrdorên wekî macOS, Windows û din de dikare komîla û ekrankirina navbera-platformê bi awayekî bêkêmasî pêk bîne.
