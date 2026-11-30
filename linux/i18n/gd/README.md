[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Cùl-bhaise Linux airson hio aig an àm ruith, air a chur an gnìomh gu dìreach air bunait eagar beag cearnal `io_uring`, a' toirt seachad a luach aon-choigreach lorg topos, disgen measgaichte, sgoile faile stèidhichte, TCP, KTLS, pròiseasadh batch UDP is cruinneachadh roinnean, soiseasan sgòth Unix, agus prìomhan asanach faile.

Tha iarrtasan cearnal crìochnach a' cumail air bufs is stàit dhìreach gus an tèid iad a thilgeadh air ais, agus chan eil snàithleanan siostam àbhaisteach ceangailte ri fàinne sam bith. Tha `hio_linux` a' cumail stèidhichte eisimpleir fàinne, sgoilean ann an grèim, agus cionn-bufs aig aon choigreach-obrach, a' roinn chan ann ach làimh-dhè `LinuxWake` air feadh snàithleanan; tha disgen a' leantainn shàr-mhodal flag air a roinn gu aon-àireamh, is faodaidh coigreach-obrach san aon phròiseas lìbhrigeadh tachartas crìochnach gu dìreach tro fàinne teachdaireachdan.

## Prìomh fheartan

- Eagar cearnal gun bhall: tha eileamaidean cuir a-steach, eileamaidean crìochnach, agus ceann fàinne a chaidh a roinn air a mhapaicheadh byte air byte a-rèir ABI cearnal, air a dhol an sàs le dearbhadh meud is gluasad aig ìre co-thaomhaidh, gun leabharlann ball treas phàrtaidh.
- Dhealbhadh fheartan leantainneach: aig tòiseachadh fàinne, tha flaighean `EINVAL` a' faighinn air ais a-rèir sgil cearnal, agus tha lorg op-còd agus clàradh dhìreach fàinne a' feuchainn ri gach rud a chur an gnìomh agus a' tilleadh dhar a-rèir slighe choitcheann nuair a tha dad a dhìth.
- Disgen measgaichte eadar choigreach: tha `LinuxWake` a' cumail flag air an toirt beò, `eventfd`, agus dhìreach fàinne-sgoinne; nuair nach eil an coigreach-sgoinne a' cadal, chan eil crìoch-rèiteach siostam a' toirt; air feadh choigreach-obrach, tha lìbhrigh gun làimh-dhè tro `IORING_OP_MSG_RING` air a chur an toiseach, agus snàithleanan àbhaisteach a' faighinn air ais gu `eventfd`.
- Dhìon asanach is cruinneachadh osnagan: nuair a chaidh `OpFuture` a dhìteadh ann an stàit ann an grèim, tha e a' sealltainn seilbh a' bhufaid gu cunntas sgoilidh agus a' cur an ciad air dhìon asanach, an uair sin a' leigeil a-mach an buf, bloca a' bhuf-fàinne, no dhìreach faighinn ùr an dèidh tilleadh dhealaichte an cearnal.
- Aon cur a-steach le feitheamh: bidh an poll aiseirbheachd agus an cur a-steach eadar-ama a' dol a-steach don kernel còmhla ri aon `submit_and_wait(1, ...)` aon, agus chan eil a' chùirt feitheamh a' pàigheadh glacadh siostam a bharrachd airson an cur a-steach.
- A' cur a-steach atharrach air cuspairean: tha fosgladh slighe goirid agus sgaoil-bhuaidh beag a' roinn `ScratchPool` taobh a-staigh an draibhear, bidh cuspairean slighe agus taibhleannan `iovec` air an cur a-rèir a' chùirt, agus bidh iad air an ath-thaghadh le srianadh a rèir an ìre uachdar nuair a tha iad an-asgaidh.
- Aon lorg slat: bidh tachartasan crìochnachaidh a' cleachdadh aon `get_checked_mut` gus an gin a dhearbhadh agus an slat a ghabhail aig an aon àm, bidh crìochnachaidh sgaoileil no dachaigh air an cur air falbh gu dìreach, gun thaisbeag taibhle a-rithist.
- Dì-làmhachadh co-sheòrsa: tha `LinuxFile` agus `LinuxSock` a' roinn `Rc<OwnedFd>` aon chrith, bidh gach obair ann an slighe a' cumail claon; bidh `Drop` a' sgaoileadh gu sàbhailte air an snàithlean gairm le `file_drop` / `sock_drop` àbhaisteach, sàbhailte a thaobh ceàill, gun tasgaidhean san sreath.
- Ath-thaghadh an-asgaidh cumhachail: chan eil `has_dirty_reclaim` fìor ach nuair a tha slaidean a' nochdadh duilleagan ath-thaghadh, nuair a tha sèide ath-thaghadh ceàrntaichte, no nuair a tha cuspairean eadar-ama a' dol thairis air an ìre uachdar, faodaidh cearcallan an-asgaidh blocaidh gun chrìoch gun spinn.
- Gearradh fheartan ceart-cheàrnach: tha `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` air an roinneachadh gu neo-eisimeileach; faodaidh targaid sam bith nach e Linux a th' ann a co-thaomhadh gu h-àbhaisteach fhathast, a' cur a-mach chan ann ach `LinuxError`.

## Geatan fheartan

| Ainm fheart           | A' fosgladh còmhla                                              | Comas ùr                                                                                                                                             |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Fheart falamh dà-raon | Gun aon                                                         | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                 |
| `net`                 | Gun aon                                                         | Taobh sgoile faile stèidhichte sparse, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                 |
| `tcp`                 | `net`                                                           | `TcpDriver`, faighinn bhùthaithe le buf-fàinne (a' gabhail a-steach `ENOBUFS` ath-chumail) agus `SEND_ZC` sgrìobhadh còip-fhillte air a chur air ais |
| `ktls`                | Gun aon (feumaidh `tcp` a bhith air a chur an gnìomh cuideachd) | Stàlaidh eòin `SOL_TLS` / `TCP_ULP` agus `AsKtlsFd`                                                                                                  |
| `udp`                 | `net`                                                           | `UdpDriver`, cur a-steach is faighinn batch 64 pàimpean, cruinneachadh roinnean GSO/GRO agus slighe luath gun bhlocadh airson spùin                  |
| `uds`                 | `net`                                                           | `UdsDriver`, còrr is soiseasan àbharraichte `AF_UNIX` asanach a' togail ceangal                                                                      |
| `fs`                  | Gun aon                                                         | `LinuxFile`, `FsDriver` leugh/sgrìobh aig puing, `O_DIRECT`, `fsync`/`fdatasync`, ro-leithid agus stiùireadh taobh                                   |

Nuair a tha `fs` is `tcp` air an cur an gnìomh aig an aon àm, tha `LinuxDriver` a' cur an gnìomh `SendFileDriver` eile, a' cleachdadh cionn-phìoba tro `splice` gus gluaisadh còip-fhillte bho faile gu soiseasg a chrìochnachadh.

## Cuir a-steach failean

- `src/lib.rs`: eagar modhan, geatan fheartan is cur a-mach poblach aig freumh a' chrate.
- `src/error.rs`: `LinuxError` is tionndadh gu `io::Error`.
- `src/topo.rs`: mìneachadh topos `LinuxTopo` (a' leanum càraidean cgroup/cpuset) is `LinuxClock`.
- `src/uring/abi.rs`: structan cearnal `io_uring`, seasmhach, `op_code` is ball crìoch-rèiteach siostam.
- `src/uring/ring.rs`: mapaicheadh cuimhne fàinne, adhartas cuairt cuir-a-steach is crìochnachadh.
- `src/uring/mod.rs`: cur an gnìomh luach tachartais `LinuxPlatform` is `LinuxDriver`.
- `src/wake.rs`: cur an gnìomh disgen le flag air a toirt beò gu aon-àireamh, `eventfd`, is fàinne teachdaireachdan airson `LinuxWake`.
- `src/cancel.rs`: inneal stàite dhìon is cruinneachadh `UringOp`, `OpFuture` is prìomhan ùine-thaigh.
- `src/net.rs`: sgoile faile stèidhichte sparse, `LinuxSock`, `UnboundSock`, `LinuxBufPool` is `NetDriver`.
- `src/bufring.rs`: buf-fàinne clàraichte leis a' chearnal `PbufRing` is cruinneachadh sgoilean.
- `src/tcp.rs`: `TcpDriver`, cur a-steach is faighinn veactar is ceangal `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: faighinn bhùthaithe, fèin-làimhseachadh `ENOBUFS` buf-fàinne is cur a-mach còip-fhillte `SEND_ZC`.
- `src/ktls.rs`: struct eòin `SOL_TLS` is `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, eancodachd is dhìchodachd teachdaireachdan smachd GSO/GRO is tilleadh fèin-ghnàthach nuair nach eil cearnal rim faighinn.
- `src/uds.rs`: `UdsDriver` is cruinneachadh dhìreach faighinn ceanglaichean osnag.
- `src/fs.rs`: `LinuxFile` is `FsDriver` le prìomhan asanach faile, taobh is sanachd uile.
- `src/splice.rs`: stiùireadh cionn-phìoba agus `SendFileDriver`.
- `examples/wake_cancel.rs`: seallaidh disgen air feadh snàithleanan, gnìomh falamh asanach is tilleadh buf ùine-thaigh.

## Cleachdadh is eagar-làimh

Seo eisimpleir làn-obrachail a' freagairt `examples/wake_cancel.rs`:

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

### Draibhear bunasach is disgen eadar choigreach

- `LinuxPlatform` a' cur an gnìomh `Platform`, a' cruthachadh `Rc<LinuxDriver>` ceangailte ris an t-snàithlean làithreach tro `new_driver` agus `LinuxWake` a ghabhas a ghluasad air feadh snàithleanan.
- Tha `LinuxDriver` a' cur an gnìomh `IoDriver`（`submit_wait`、`flush_submit`、`reclaim_idle`、`has_dirty_reclaim`、`local_wake`），agus a' toirt seachad `nop`、`timeout_with_buf`、`submit_nop`、`submit_poll_in`、`take_slot_res` is dòighean sgrùdadh staid（`setup_flag`、`feat_flag`、`supports_op`、`ring_registered`、`no_iowait`、`live_slot_cnt`、`live_page_cnt`、`msg_wake_cnt`、`event_wake_cnt`）。
- `LinuxWake` a' cur an gnìomh `RemoteWake`, `wake` airson snàithleanan àbhaisteach, `wake_from_core` a' gabhail puing gu dìreach tro fàinne teachdaireachdan nuair a tha an snàithlean gairm a' cumail an draibhear.
- `op_code` a' cur a-mach seasmhach op-còd `io_uring` a thathar a' cleachdadh le pròbairean a-staigh.

### Lorg topos is uaireadair

- `LinuxTopo` a' cur an gnìomh `Topology`, a' leughadh CPU siostam, nodan NUMA, buidhnean hyperthread is crìochan cpuset/cgroup, agus a' toirt seachad ceangal co-ghluais coigreach.
- `LinuxClock` a' cur an gnìomh `Clock`, `mono_now_ns` a' tilleadh stàmp-ùine nanos air a dh'fhaighinn gu mona-tonn.
- `platform::IS_NATIVE` a' sealltainn a bheil an togala làithreach airson plataform Linux.

### Soiseasan coitcheann is taobh faile stèidhichte

Feumar a bheil `net` air a chur an gnìomh.

- `UnboundSock` a' ballachadh dhìreach soiseasg nach eil ceangailte ri fàinne `io_uring` sònraichte (a' cur an gnìomh `AsRawFd` is `AsFd`, `domain` / `sock_type` gus teaghlach pròtacail is seòrsa a shealltainn), a ghabhas a ghluasad gu coigreach-sgoinne tro `sock_adopt`.
- `LinuxSock` a' cùmail comas sgoile faile stèidhichte roghnach (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), a' dithisteadh an sgoile gu fèin-ghnàthach is a' dùnadh an dhìreach aig sgriobhadh seilbh.
- `LinuxBufPool` is `LinuxManagedBuf` a' toirt seachad bufan faighinn air an stiùireadh le còmhdach earrachaidh le duilleig; taic le clàradh buf-fàinne an cearnal (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- Tha `LinuxDriver` a' cur an gnìomh `NetDriver`（`sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close`、`sock_drop` àbhaisteach），agus a' toirt seachad eileagaidhean aiceartaidh slighe faidhle seasmhach is poll（`fixed_fd_cap`、`fixed_fd_live_cnt`、`fixed_fd_active`、`submit_poll_sock`）。

### Gluaisadh TCP is crioptachadh cearnal

- Nuair a thathar `tcp` air a chur an gnìomh, tha `LinuxDriver` a' cur an gnìomh `TcpDriver`, a' còmhdach `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (taic le ceangal TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` is `tcp_shutdown`.
- Nuair a tha `tcp` is `ktls` air an cur an gnìomh aig an aon àm, tha `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, seasmhach `TLS_CIPHER_*` is structan `TlsCryptoInfo` air an cur a-mach, tha `LinuxSock` a' toirt seachad `AsKtlsFd` rim cleachdadh gus eòin cur a-steach is faighinn a chur a-steach don chearnal.

### Pròiseasadh batch UDP is cruinneachadh roinnean

Feumar a bheil `udp` air a chur an gnìomh.

- `LinuxDriver` a' cur an gnìomh `UdpDriver`, a' toirt a-steach rèiteachadh sanach (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), cur a-steach is faighinn pàimpeach asanach agus batch (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) is slighe luath gun bhlocadh (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Is e 64 pàimpean an cinn-uidheir airson batch aon, tha cinn-uidheir luchd aon phàimpe GSO a' toirt a-steach gu 65507 baidht gach IPv4 / 65487 baidht gach IPv6 tùsail (a' tilleadh 1 nuair a theuras pròbhaire `gso_max_seg` no nuair a thèid e air falbh); nuair nach eil an cearnal a' taic ri `UDP_SEGMENT` no nuair a gheibhear mearachd thar-cinn-uidheir, tha e a' roinn gu fèin-ghnàthach no a' sùthadh ri slighe `sendmmsg` a cur a-mach.

### Soiseasan sgòth Unix

Feumar a bheil `uds` air a chur an gnìomh.

- `LinuxDriver` a' cur an gnìomh `UdsDriver`, a' toirt seachad `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` is `uds_shutdown`, a' taic ri soiseasan slighe is eadar-àite àbharraichte.

### Gnìomhan faile is cur a-mach còip-fhillte

- Nuair a thèid feart `fs` a chur air, bidh `LinuxFile`（`raw_fd` is `AsRawFd`）air a chur a-mach, tha `LinuxDriver` a' cur an gnìomh `FsDriver`, a' toirt seachad sgrùdadh `direct_supported`、`file_open`、`file_read_at`、`file_write_at`、`file_sync`（bidh `SyncMode::Data` is `SyncMode::Barrier` a' dol tro `IORING_FSYNC_DATASYNC`）、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、`file_drop` àbhaisteach, is `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- Nuair a tha `fs` is `tcp` air an cur an gnìomh aig an aon àm, tha `LinuxDriver` a' cur an gnìomh `SendFileDriver::send_file_raw`, a' cùmair phìoban caochlaideach a-staigh an t-coigreach agus a' gluaisadh raon faile gu soiseasg-srutha asanach tro `splice`.

### Togala eadar-chrìochail neo-Linux

Ann an targaid neo-Linux, chan eil draibhear, seòrsan lìonra no faile air an cur a-mach, a chan ann ach `LinuxError` is `From<LinuxError> for io::Error` a ghabhail, a' dèanamh cinnteach gum faod an t-seòmar-obrach os a h-uileas togala eadar-phlataform is sgrùdadh a chur gu crìch ann an macOS, Windows no àrainneachdan eile.
