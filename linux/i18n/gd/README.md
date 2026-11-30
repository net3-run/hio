# hio_linux

Cùl-phàirt Linux do runtime `hio`, a' toirt seachad cearcall-tachartais crìochnachaidh `io_uring` agus cearcall-tachartais deiseil `epoll` aig an aon àm, a' toirt seachad lorg toipeolas, smuaint eadar-snhàthaidean, suichealan-faidhile farraich, TCP, TLS crid-eòis, pròiseas-baidh UDP agus cruinneachadh earrannaich, soiseagan raointe Unix agus prìomh-shruthan asionachaidh do chhearcall-tunnaireachd aon-chrid.

Tha seachd-ràdh a' taghadh cùl-phàirt gu fèin-ghluasadach a rèir an àrainneachd-ruidh: crid-eòs ùr a' dol le `io_uring`, crid-eòs sean no container cuingichte a' tilleadh gu `epoll`. Tha an dà cearcall a' roinn aon sheata de sheòrsa-fosgailte; `LinuxDriver` agus gach làmh-aingil ann an enum cùl-phàirt ùine-geàrraidh, chan eil feum air an sreath-phrotocoin a bhith mothachail air an cur an gnìomh fìor.

Tha iarrtasan crid-eòis crìochnachaidh a' cumail buffers agus staid mhionaid gu ruige a' tilleadh, ach chan eil snàthad-siostam àbhaisteach ceangailte ri fàinne sam bith. Tha `hio_linux` a' ceangal fàinne-eisimpleir, suichealan-beò agus buh-faireachail do aon chrid-obrachaidh, a' roinn an làmh-aingil smuaint `LinuxWake` eadar-snhàthaidean a-mhàin; tha smuaint a' toirt amais air comharra-atomach smuaint a roinn, agus faodaidh crid-obrachaidh sa phròiseas-còrdail seachnadh tachartas-crìochnachaidh tro fhàinne-fiosan gu dìrect.

## Prìomh fheartan

- Fèin-ghluasadach dà chùl-phàirt: tha `LinuxBackend` a' cur eadar-ama eadar fèin-ghluasadach, fòrach `io_uring` agus fòrach `epoll`; tha modh fèin-ghluasadach a' cur an toradh-lorg a-steach do chòrach trì-stàd pròiseis (do-àithne, ri fhaotainn, do-ri-fhaotainn). Nuair nach eil fios, sgrùd `io_uring_disabled` an toiseach an uairsinn dèan fàinne dhraing, soirbheachas a' comharrachadh "ri fhaotainn", diùlag comas a' comharrachadh "do-ri-fhaotainn"; nuair ri fhaotainn, dèan fàinne gu dìrect, ma thèid a chur dheth aig àm-ruidh ath-mhìnich mar do-ri-fhaotainn; nuair do-ri-fhaotainn, dèan `epoll` gu dìrect. Chan eil ìomhaigh chuingeal saoghal ach a' tilleadh, chan eil e ag atharrachadh a' chòraich.
- Dìth a' cur a-null gu tilleadh: nuair a thille `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` no `EINVAL`, cuir a-steach mar maireannach do-ri-fhaotainn agus sgaoil gu `epoll`; chan eil siostaman le `io_uring_disabled=2` a' sgrùdadh. Mearachdan eile taobh a-muigh ìomhaigh chuingeal saoghal a' tilleadh mar a thà gun a bhith a' còrachadh.
- Mearachd sa bhad eadar chùl-phàirtean: ma chur soiseag no faidhle cearcall `epoll` don draibhear `io_uring`, gheibhear `InvalidInput`, cha bhi tuairb nach eil a' còrdadh ris a' chearcall sin air a bhrùthadh.
- Eagar cearnal gun bhall: tha eileamaidean cuir a-steach, eileamaidean crìochnach, agus ceann fàinne a chaidh a roinn air a mhapaicheadh byte air byte a-rèir ABI cearnal, air a dhol an sàs le dearbhadh meud is gluasad aig ìre co-thaomhaidh, gun leabharlann ball treas phàrtaidh.
- Dhealbhadh fheartan leantainneach: aig tòiseachadh fàinne, tha flaighean `EINVAL` a' faighinn air ais a-rèir sgil cearnal, agus tha lorg op-còd agus clàradh dhìreach fàinne a' feuchainn ri gach rud a chur an gnìomh agus a' tilleadh dhar a-rèir slighe choitcheann nuair a tha dad a dhìth.
- Disgen measgaichte eadar choigreach: tha `LinuxWake` a' cumail flag air an toirt beò, `eventfd`, agus dhìreach fàinne-sgoinne; nuair nach eil an coigreach-sgoinne a' cadal, chan eil crìoch-rèiteach siostam a' toirt; air feadh choigreach-obrach, tha lìbhrigh gun làimh-dhè tro `IORING_OP_MSG_RING` air a chur an toiseach, agus snàithleanan àbhaisteach a' faighinn air ais gu `eventfd`.
- Dhìon asanach is cruinneachadh osnagan: nuair a chaidh `OpFuture` a dhìteadh ann an stàit ann an grèim, tha e a' sealltainn seilbh a' bhufaid gu cunntas sgoilidh agus a' cur an ciad air dhìon asanach, an uair sin a' leigeil a-mach an buf, bloca a' bhuf-fàinne, no dhìreach faighinn ùr an dèidh tilleadh dhealaichte an cearnal.
- Aon cur a-steach le feitheamh: bidh an poll aiseirbheachd agus an cur a-steach eadar-ama a' dol a-steach don kernel còmhla ri aon `submit_and_wait(1, ...)` aon, agus chan eil a' chùirt feitheamh a' pàigheadh glacadh siostam a bharrachd airson an cur a-steach.
- A' cur a-steach atharrach air cuspairean: tha fosgladh slighe goirid agus sgaoil-bhuaidh beag a' roinn `ScratchPool` taobh a-staigh an draibhear, bidh cuspairean slighe agus taibhleannan `iovec` air an cur a-rèir a' chùirt, agus bidh iad air an ath-thaghadh le srianadh a rèir an ìre uachdar nuair a tha iad an-asgaidh.
- Aon lorg slat: bidh tachartasan crìochnachaidh a' cleachdadh aon `get_checked_mut` gus an gin a dhearbhadh agus an slat a ghabhail aig an aon àm, bidh crìochnachaidh sgaoileil no dachaigh air an cur air falbh gu dìreach, gun thaisbeag taibhle a-rithist.
- Dì-làmhachadh co-sheòrsa: tha `LinuxFile` agus `LinuxSock` a' roinn `Rc<OwnedFd>` aon chrith, bidh gach obair ann an slighe a' cumail claon; bidh `Drop` a' sgaoileadh gu sàbhailte air an snàithlean gairm le `file_drop` / `sock_drop` àbhaisteach, sàbhailte a thaobh ceàill, gun tasgaidhean san sreath.
- Ath-thaghadh an-asgaidh cumhachail: chan eil `has_dirty_reclaim` fìor ach nuair a tha slaidean a' nochdadh duilleagan ath-thaghadh, nuair a tha sèide ath-thaghadh ceàrntaichte, no nuair a tha cuspairean eadar-ama a' dol thairis air an ìre uachdar, faodaidh cearcallan an-asgaidh blocaidh gun chrìoch gun spinn.
- Geàrraidhean-feart cheart-cheàrnach: `uring`, `poll` agus `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` gach fear neo-eisimeileach fo chuingealachd geàrraidh; bidh targaid nach e Linux a' gearradh leabharlann fhalamh, a' dèanamh cinnteach gum faod an raon-obrachaidh gu h-àrd sgrùdadh eadar-phlataform a chrìochnachadh.
- Lorg cearc-chomharrachd is àrainneachd: tha modhul `tune` a' leughadh `topology/core_type` is `cpu_capacity` gus crid-eòisean Perf/Eff a chur ann an eadar-ama (nuair nach eil faidhle no luach do-àithne, tha gach fear air a mheas mar Perf), a' leantainn slighe-seannach `cpu.max` cgroup v2 a' phròiseis (no `cpu.cfs_quota_us` fo ghluasad `cpu,cpuacct` v1) gus cuota CPU a mhìneachadh, agus bho ìre-plataform ACPI no staid bhata gus modh lùth-ìosal a mhìneachadh; tha `profile_env` a' cruithinn an toraidhean gu `ProfileEnv`. Tha `probe_eff_cpu_li` a' toirt seachad liosta chrid-eòisean èifeachdas-lùth anns an aon lorg, tha `confine_eff_cpu` a' cur cuingealachd air obrachaidh-bhacadh ris an t-suidheachadh sin, tha `bind_local_numa` a' cur `MPOL_PREFERRED` airson nod NUMA a' chiad chrid-eòis a tha ceadaichte, bidh luchd-gairt aig a bheil toipeolas mu thràth a' cleachdadh `bind_local_numa_node` gus nod a mhìneachadh gu dìrect; nuair nach eil an crid-eòs a' cur taic ris, cead ìochar no nod thairb na crìche, tille `false` gun faille.
- Prìomh-shruthan Linux a roinn: toipeolas, uaireadair, inneal comharra, sganadh pasgain-baidh, pròiseas a' cur gu bhith ann, cuimhne-roinnte, nasgadh faidhlichean is TLS crid-eòis air am freagairt gu lèir le [hio_linux_sys](https://docs.rs/hio_linux_sys), chan eil an crate seo a' dèanamh ach ceangal conrach is ath-mhalairt.

## Geatan fheartan

| Ainm-feart   | A' fosgladh ceangailte              | Comas ùr                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Feart coitcheann | `uring`, `poll`       | Dà chùl-phàirt faodaidh a bhith air an taghadh                                                                                   |
| `uring`  | Chan eil                    | Cearcall crìochnachaidh `io_uring`, op_code fàinne ghoirid `op_code`                                                  |
| `poll`   | `hio_epoll`           | Cearcall deiseil `epoll`                                                                             |
| `net`    | Chan eil                    | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` a roinn eadar dà chùl-phàirt; àireamh-faidhile farraich `io_uring` |
| `tcp`    | `net`                 | `TcpDriver`; fàinne-buffer `io_uring` a' toirt seachad pròiseas-baidh (le `ENOBUFS` ath-chur) is `SEND_ZC`, draibhear deiseil `epoll` airson cur is faigh   |
| `ktls`   | Chan eil                    | Stàladh iuchraichean `SOL_TLS` / `TCP_ULP`; nuair a tha `tcp` fosgailte cuideachd, tha `LinuxSock` a' cur an gnìomh `AsKtlsFd`                      |
| `udp`    | `net`                 | `UdpDriver`, 64-pacaid batch cur/faigh is slighe luath neo-bhacadh; `io_uring` aig a bheil GSO/GRO cruinneachadh earrannaich cuideachd                   |
| `uds`    | `net`                 | `UdsDriver` cur an gnìomh, slighe `AF_UNIX` is soiseagan abstrachaidh asionachaidh cruthachaidh is cur/faigh                                       |
| `fs`     | Chan eil                    | `LinuxFile`, `FsDriver` leugh/sgrìobh stèidhichte, `O_DIRECT`, `fsync`/`fdatasync`, ro-ghnàthachadh is stiùiradh pasgan            |
| `signal` | Chan eil                    | `SignalDriver`, `LinuxSignal`; dà chùl-phàirt a' roinn làmh-aingil `sigaction` is suicheal tuairb smuaint                   |
| `shm`    | Chan eil                    | `ShmDriver` is `LinuxShm`                                                                      |
| `proc`   | Chan eil                    | `ProcSpawnDriver`, `proc_spawn` is `proc_kill`                                                  |
| `tty`    | Chan eil                    | `TtyDriver` is `LinuxRawGuard`                                                                 |
| `watch`  | Chan eil                    | `WatchDriver`, nasgadh pasgan, feitheamh air crìochnachadh pròiseis is feitheamh air tuairb ghoirid                                           |

Feumar `uring` no `poll` aig aon, mura bheil Linux targaid a' gearradh. Nuair a tha `fs` is `tcp` fosgailte aig an aon àm, tha `LinuxDriver` a' cur an gnìomh `SendFileDriver` a bharrachd: tha `io_uring` a' dol le pìob-pool `splice`, tha `epoll` a' dol le `sendfile`.

## Cuir a-steach failean

Chan eil an crate seo ach a' cumail taghadh-cùl-phàirt is sreath làmh-aingil a ghluasad; tha cur an gnìomh an dà chearcall-tachartais anns na crates-cùl-phàirt aca fhèin.

- `src/lib.rs`: eagar modhan, geatan fheartan is cur a-mach poblach aig freumh a' chrate.
- `src/tune.rs`: seòrsaichean crid-eòis P/E is liosta chrid-eòisean èifeachdas-lùth, cuota CPU cgroup, staid lùth-ìosal is lorg ceangal NUMA ionadail.
- `src/select/mod.rs`: taghadh `LinuxBackend`, lorg aon-ùine, a' toirt seachad conrach `LinuxDriver` / `LinuxWake` / `LinuxPlatform` is gach enum làmh-aingil.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` a roinn eadar dà chùl-phàirt, agus stàladh iuchrach `AsKtlsFd` aig `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: a' toirt seachad gach conrach-draibhear chun `io_uring` no `epoll` a rèir a' chùl-phàirt is tìde.
- Toipeolas, uaireadair, inneal comharra, sganadh pasgain-baidh, pròiseas a' cur gu bhith ann, cuimhne-roinnte, nasgadh faidhlichean is TLS crid-eòis air am freagairt le hio_linux_sys, chan eil freumh crate ach a' mhalairt a-rithist `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` is eadar-aghaidh kTLS.
- Cur an gnìomh crìochnachaidh `io_uring` (ABI crid-eòis, fàinne, cuir dheth, smuaint, soiseagan, fàinne-buffer is prìomh-shruthan-faidhile) suidhichte aig [hio_uring](https://docs.rs/hio_uring).
- Cur an gnìomh deiseil `epoll` suidhichte aig [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: seallaidh disgen air feadh snàithleanan, gnìomh falamh asanach is tilleadh buf ùine-thaigh.

## Cleachdadh is eagar-làimh

Seo eisimpleir làn-obrachail a' freagairt `examples/wake_cancel.rs`:

```rust
//! Smuaint mheasgte, gnìomh falamh asionachaidh is tilleadh buffer le ùine-mhorg air aon chearcall-tachartais Linux.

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

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Ruit sealltainn.
  pub fn run() -> io::Result<()> {
    // Chan eil gnìomh falamh ghoirid no suicheal-ùine-mhorg ach aig cùl-phàirt crìochnachaidh.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Chan eil snàthad-siostam àbhaisteach a' cumail fàinne, mar sin chan urrainn ach àireamh-tachartais àirdeachadh.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Tha gnìomh falamh asionachaidh a' crìochnachadh tro an aon chearcall.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Tha ùine-mhorg a' cumail buffer beò, nuair a thig e thille e mar a thà.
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

### Taghadh-cùl-phàirt

- Tha `LinuxBackend::Auto` a' dèanamh lorg fèin-ghluasadach gu àbhaist: tha caochladair àrainneachd `HIO_LINUX_BACKEND` a' toirt amais, an uairsinn a' leughadh `/proc/sys/kernel/io_uring_disabled`, is mu dheireadh a' dearbhadh le aon `io_uring_setup` fìor; tha fàinne a chaidh a chruthachadh gu soirbheachail air a chleachdadh gu dìrect, chan eil fàinne-lorg a bharrachd air a chruthachadh.
- Ghabh `HIO_LINUX_BACKEND` `auto`, `uring`, `io_uring`, `epoll` is `poll`, bidh luachan eile a' tilleadh `InvalidInput`.
- Faodaidh `LinuxDriver::with_backend` cùl-phàirt a dh'fòrachadh gu soilleir; bidh iarrtas air cùl-phàirt nach eil air a ghearradh a' tilleadh `Unsupported`.
- Thille `LinuxDriver::backend` an `IoUring` no `Epoll` a chleachdar ann an fìrinn.
- Tha `LinuxPlatform::new_driver` co-ionann ri `LinuxDriver::new`, a' cleachdadh modh fèin-ghluasadach.

### Draibhear bunasach is disgen eadar choigreach

- `LinuxPlatform` a' cur an gnìomh `Platform`, a' cruthachadh `Rc<LinuxDriver>` ceangailte ris an t-snàithlean làithreach tro `new_driver` agus `LinuxWake` a ghabhas a ghluasad air feadh snàithleanan.
- Tha `LinuxDriver` a' cur an gnìomh `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), agus a' toirt seachad `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` is dòighean-faicsinneachd stàid (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). Chan eil suichealan-fàinne ghoirid aig cùl-phàirt `epoll`, bidh na dòighean-faicsinneachd sin a' tilleadh nòis no `false`, bidh dòighean-iarrtas a' tilleadh `Unsupported`.
- Tha `LinuxWake` a' cur an gnìomh `RemoteWake`, tha `wake` airson snàthad-siostam àbhaisteach, tha `wake_from_core` nuair a tha an snàthad-a' gairt a' cumail an draibh is an dà cheann aig `io_uring` a' toirt amais air seachnadh dìrect tro fhàinne-fiosan, mura bheil, thille e gu `eventfd`.
- `op_code` a' cur a-mach seasmhach op-còd `io_uring` a thathar a' cleachdadh le pròbairean a-staigh.

### Lorg topos is uaireadair

- `LinuxTopo` a' cur an gnìomh `Topology`, a' leughadh CPU siostam, nodan NUMA, buidhnean hyperthread is crìochan cpuset/cgroup, agus a' toirt seachad ceangal co-ghluais coigreach.
- `LinuxClock` a' cur an gnìomh `Clock`, `mono_now_ns` a' tilleadh stàmp-ùine nanos air a dh'fhaighinn gu mona-tonn.
- `platform::IS_NATIVE` a' sealltainn a bheil an togala làithreach airson plataform Linux.

### Soiseasan coitcheann is taobh faile stèidhichte

Feumar a bheil `net` air a chur an gnìomh.

- Tha `UnboundSock` a' cuairteachadh an tuairb-soiseig bhonn nach eil ceangailte fhathast ri cearcall-tachartais sònraichte (a' cur an gnìomh `AsRawFd` is `AsFd`, `domain` / `sock_type` a' sealltainn teaghlach-pròtacoin is seòrsa), faodar a ghluasad gu crid-eòs-targaid tro `sock_adopt`.
- Tha `LinuxSock` air a dhèanamh suas bho eileamaid `io_uring` no `epoll`, a' toirt seachad `raw_fd`, `domain`, `sock_type` is `detach_fd`; tha eileamaid `io_uring` aig a bheil cuideachd in-decs suicheal-faidhile farraich `fixed_idx`, a' fuasgladh gu fèin-ghluasadach is a' dùnadh an tuairb nuair a thèid an eileamaid a chur dheth.
- Tha `LinuxBufPool` is `LinuxManagedBuf` a' toirt seachad buffers-grèim air an stiùireadh le àrainneachd-ùrachaidh, a' faicsinn `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; tha eileamaid `io_uring` aig a bheil cuideachd `pbuf_active`, `enobuf_cnt` is `alloc` dìrect, bidh eileamaid `epoll` a' cur ann a-steach air òrdugh tro chomharra-bhita crid-eòis.
- Tha dà chùl-phàirt `LinuxDriver` a' cur an gnìomh `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` àbhaisteach); faicsinneachd àireamh-faidhile farraich (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) a' tilleadh nòis fo `epoll`.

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

- Nuair a tha feart `fs` fosgailte, malairt `LinuxFile` (`raw_fd` is `AsRawFd`), tha `LinuxDriver` a' cur an gnìomh `FsDriver`, tha `Cap::direct_io` fìor, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (fo `io_uring` tha `SyncMode::Data` is `SyncMode::Barrier` a' dol le `IORING_FSYNC_DATASYNC`, fo `epoll` tha `fdatasync` co-fhreagarrach, tha `SyncMode::Full` a' dol le `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` àbhaisteach, is `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Nuair a tha `fs` is `tcp` fosgailte aig an aon àm, tha `LinuxDriver` a' cur an gnìomh `SendFileDriver::send_file_raw`: tha `io_uring` a' còrachadh pìoban-paor sa chrid-eòs is a' cur sgòp faidhile tro `splice` gu soiseag-sruth gu asionach, tha `epoll` a' cleachdadh `sendfile(2)` airson a' chur còpachd-nuill a' chèid.
- Tha `io_uring` a' cur taic ris buffers farraich: tha `register_buf_li` a' clàradh `IORING_REGISTER_BUFFERS` le liosta `IoSliceRaw`, tha `file_read_fixed_at` is `file_write_fixed_at` a' dol le in-decs suicheal tro `READ_FIXED` / `WRITE_FIXED`, a' sàbhaladh còst cheangail-ùrachaidh gach sgòp; tha `unregister_buf_li` a' fuasgladh, bidh an draibhear a' fuasgladh gu fèin-ghluasadach mus dùn e an fàinne.
- Tha `register_buf_li` dòigh `unsafe`: fad na clàraidh, feumaidh seòladh is fad an buffer a bhith dligheach, chan urrainn a leigeil ma sgaoil no ath-sgeulachd. Chan eil àireamh-buffer farraich aig cùl-phàirt `epoll`, bidh clàradh a' tilleadh `Unsupported`, fuasgladh gnìomh-falamh.

### Togala eadar-chrìochail neo-Linux

Fo thargaid nach e Linux, chan eil draibhear, seòrsan-luinge is seòrsan-faidhile air an malairt, tha corp a' chrate fhalamh, a' dèanamh cinnteach gum faod an raon-obrachaidh gu h-àrd gearradh is sgrùdadh eadar-phlataform a chrìochnachadh air macOS, Windows is a-mhàin sin.
