# hio_epoll

Stèidh deiseil Linux airson runtime hio. Tha e a' cumail loop tachartasan aon-chruinn air aon lorgaire `epoll`, a' toirt seachad ciamha eadar-tnagach, togalach is uaireadan, riaghladh deiseil socaid, TCP, UDP, socaidean raon Unix, obraichean faidhle, leantainn comharran is cur `sendfile`.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) Faodar a chleachdadh sa chràta seo gu dìreach, no faodaidh e tuiteam air ais air a' chràta seo ann am modh fèin-ghluasadach nuair nach eil an niadh a' taicheadh `io_uring` (mar as trice fo 5.1) no nuair a tha ceadan nan tomhasan cuingealaichte. Tha an dà chuid a' roinn an aon sheata seòrsaichean poblach is conrach stàrd [hio_trait](https://docs.rs/hio_trait), chan eil pròtacalan àrd ag adhbhar a bhith fiosrach air an stàrd a tha ann gu dearbh.

Chan urrainn do `epoll` faidhlichean cumanta a stiùrachd; thèil gairmean a thaobh disga a chur thar do phòla disga cho-roinnte a dh'fheumas a bhith air a thòiseachadh air feum, agus thig tachartasan crìochnachaidh air ais don loop tachartasan le ciamha.

## Prìomh fheartan

- Loop tachartasan aon-lorgaire: chruthaicheas `epoll_create1` an loop, gheibh `epoll_pwait2` deiseil le cuing diugh (thèil niadh nas sine a chur air ais gu `epoll_wait` le millidiog air a chur suas), gu mòr 128 tachartas ann an aon shiubhal, agus 32 àite glèidhte às dèidh aiseag saor.
- Trigrigeadh-oir: nuair a thèil socaid a ghlacadh, thèil ùidh leughaidh `EPOLLIN | EPOLLET | EPOLLRDHUP` a chlàradh aon uair; chan aibidh oir taobh na leughaidh ach jump staid fìor; faodaidh `HIO_EPOLL_ET=0` tilleadh gu trigrigeadh-leibhile nuair a thèil an loop a chruthachadh. Tha `EPOLLOUT` a' fuireach mar thrigrigeadh-leibhile is chan eil e air a chur ach nuair a tha an neach-sgrìobhaidh a' cur stad, gus a bhith a' seachnadh staid sgrìobhailt a tha beaga gu fìor a' cur stad air an loop a ghabhadh aodach. Tha pàtran ùidh a chlàraich an niadh air a chlàradh air gach socaid, chan eil `EPOLL_CTL_MOD` air a chur ach nuair a bhios pàtran a' atharrachadh; ma dh'fhailligheas a' mhodh, thèil bit deiseil an còmhda a sguabadh is an t-earradh a chur don oidhche a mhàireach, is cha tèid a chunntadh mar dheiseil.
- Gàire deiseil leughaidh: nuair a tha leughadh nas giorra na comas an àmhainn, tha sin a' dearbhadh gu bheil an socaid air a thomhath, thèil `RD_READY` / `RD_ASSUMED` a sguabadh sa bhad, agus stàlaicheas an ath-thoil air `epoll_pwait2`; nuair a tha an uinneag lom làn, tha bit còmhda a' fuireach, chan aibidh niadh trigrigeadh-oir an aon staid leughailte a chur an cèile a-rithist, is bidh bit còmhda a' leigeil leis an ath-thoil fhalbhadh gu dìreach don niadh gun a bhith a' cur stad gu bràth. Thèil bit còmhda a ghleidheadh cuideachd air toradh niallas (leath-dhùnadh an eile), is leanadh leughaidhean a leanabh a' tilleadh 0 gu dìreach. Tha an riaghailt seasmhach "tomhath gu `EAGAIN` no uinneag lom làn glèidhte" air a sgrìobhadh ann an doc an tagraidh.
- Còmhda deiseil is dearbhadh gin: tha paca-tagra a' cùramachadh `Sock` an innse co-roinnte [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs), a' cumail `Rc<SockReady>` gu dìreach, bidh slighe teth a' leughadh bit còmhda gun a bhith a' faighinn stàrd no a' faighinn clàr; bidh `SockReadyTable` a' dearbhadh gin `ReadyKey` airson gach àite, chan builleach tachartas niadh a dhìreach air àite air a leigeil ma sgàth no air a chleachdadh a-rithist.
- Leath-dhùnadh is earradh fàs air an sgaradh: thèil `EPOLLRDHUP` a chlàradh mar `RD_EOF`, a' ciallachadh gu bheil an eile a' dèanamh dàimh air taobh na sgrìobhaidh a dhùnadh, gun a bhith a' ciamha fèithearan sgrìobhaidh; nuair a thèig `WouldBlock`, thèil bit còmhda is `RD_ERR` fàs air an sguabadh, is bidh earradh nach eil fhathast ann air a chur an cèile leis an ath `EPOLLERR`.
- Gun chomharra cur: bidh slighe `send` uile a' giùlan `MSG_NOSIGNAL`, thèil ath-thòiseachadh an eile air a thilleadh mar earradh, chan eil `SIGPIPE` air a dhèanamh.
- Polladh binn socaid: nuair nach eil `DriverCfg.net_busy_poll_us` niallas, thèil socaidean air an glacadh (gach `sock_from_std_tcp` / `sock_from_std_udp`) `SO_BUSY_POLL` a shuidheachadh aon uair, is `SO_INCOMING_CPU` a shuidheachadh a rèir a' chruinn far a bheil an t-tnagach làithreach, gus an leig an creak-lìonaidh ris a' phaca a ghabhail air an aon chruinn. Nuair nach eil an niadh a' taic no a' cur às do roghainn sam bith, thèil slighe earrach àbhaisteach a chumail, is bidh an glacadh fhathast a' soirbheachadh.
- Ciamha eadar-tnagach: tha `EpollWake` air a dhèanamh de `eventfd` is `AwakeFlag` co-roinnte. Anns a' loop-targaid a' ruith, thèil an t-suidhe a chur a-mhàin; chan eil an cunntaire air a sgrìobhadh ach nuair a tha an targaid a' dol aodach; tha ciamha às dèidh an loop a dhùnadh na ghnìomh niallas.
- Siubhal glan gun àile: tha staid sgrìobhaidh comharran air a chòmhda ann an `EpollDriver`, nuair nach eil leantainn ann, thèil an t-siubhal gu lèir a leum thar àile staid chomharran; bidh ceithir sreath sgiathadh eanta-tnagach a' dearbhadh niallas an toiseach, chan eil siubhal niallas a' dèanamh tuiteam iomraidh lag no a' gabhail àile sreath.
- Ath-choileachadh clàr àitean gin: thèil àitean leantainn cunntais / pròiseas / lorgaire tùsail is leantainn ceangail a dhìon le `GenSlab` [hio_slab](https://docs.rs/hio_slab), air an sònrachadh le innseach is gin O(1), chan builleach tachartas niadh a dhìreach air àite air a leigeil ma sgàth no air a chleachdadh a-rithist.
- Ath-choileachadh bunait cho-roinnte: bidh [hio_posix](https://docs.rs/hio_posix) a' toirt seachad pòla-tnagach faidhlichean is cuideachadh socaid, bidh [hio_linux_sys](https://docs.rs/hio_linux_sys) a' toirt seachad togalach, uaireadan, innse comharran, scan cunntais balaidh, giùlan pròiseis, cuimhne cho-roinnte, leantainn faidhlichean is polladh lorgaire tùsail, bidh an dà stàrd Linux a' cleachdadh an aon chudromachd.
- Niallas-chothang sa niadh: nuair a tha `fs` is `tcp` gach tè air, bidh `SendFileDriver` air a chudromachadh, a' cur earrann faidhle a-steach do shocaid strom le `libc::sendfile`, gu mòr 1 MiB aig aon àm, nuair a tha an t-àmhainn cur làn, bidh e a' cur stad air deiseil sgrìobhalta gus a' chur a leantainn.
- Dì-chriochachd co-chothromach: bidh `Drop` air `EpollSock` a' toirt às an ùidh gu sàbhailte an aghaidh cràdh air a' t-tnagach gairm, a' tilleadh an àite, a' dùnadh an lorgaire, is a' ciamha gnìomhan a dh'fhalbh; bidh `EpollFile` a' roinn an lorgaire le `Rc<OwnedFd>`, bidh gach obrach anns an t-slighe a' cumail cothang, bidh an t-uidhear mu dheireadh a' dùnadh. Leughadh ùr airson a' chumail a' phaca-tagra le `sock_drop` / `file_drop` a' mheudachadh, chan eil tasgadh a' toirt seachad gnìomhan.
- Sreatha feartan a' cur crìoch air a chèile: bidh `net`, `tcp`, `udp`, `uds`, `fs`, `signal`, `shm`, `proc`, `tty`, `watch` gach tè air a ghatanachd, thèil prìomh-ghnìomhan co-fhreagarrach a thaghadh air feum; faodar cruth-àireachd fhathast air targaichean nach e Linux a th' orra.

## Gatanachd feartan

| Feart     | A' cur às | Dùmhnachdan ùra                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Feart niallas | Chan eil | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | Chan eil | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, staid deiseil socaid is `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`    | Cudromachadh `TcpDriver`, cur/thoill vectarach, riaghladh cothang le gin ghotharach; cudromachadh `AsKtlsFd` air `EpollSock`                  |
| `udp`      | `net`    | Cudromachadh `UdpDriver`, cur/thoill balaidh 64-phacaid, cur/thoill ECN is cur roinn                                                        |
| `uds`      | `net`    | Cudromachadh `UdsDriver`, socaidean slighe is raon àbhaisgte                                                               |
| `fs`       | Chan eil | `EpollFile`, `FsDriver`, `FsExtDriver`, innse co-roinnte [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)                                          |
| `signal`   | Chan eil | `SignalDriver`, paca-tagra comharran mar `LinuxSignal` bho hio_linux_sys                                                |
| `shm`      | Chan eil | `ShmDriver` is `EpollShm`                                                                                 |
| `proc`     | Chan eil | `ProcSpawnDriver`, `proc_spawn` is `proc_kill`                                                            |
| `tty`      | Chan eil | `TtyDriver` is `EpollRawGuard`                                                                            |
| `watch`    | Chan eil | `WatchDriver`, leantainn cunntais, feith pròiseas a dhol à bith is feith lorgaire tùsail                                                     |

Nuair a tha `fs` is `tcp` gach tè air, bidh `EpollDriver` a' cur cudromachadh a bharrachd air `SendFileDriver`.

## Suidheachadh faidhill

- `src/lib.rs`: eagrachadh tagraidhean, gatanachd feartan is àrachadh poblach aig freumh a' chràta.
- `src/epoll.rs`: `EpollPlatform`, `EpollDriver`, loop tachartasan `epoll`, staid deiseil cho-roinnte `ReactorInner` is tomhathadh cuideachaidh.
- `src/wake.rs`: `EpollWake` air a dhèanamh de `eventfd` is `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, cudromachadh `ReactorHost`, tionndadh `NetDriver` / `NetStdDriver` gu innse cho-roinnte, is gatanachd còmhda deiseil taobh leughaidh (`note_stream_read`).
- `src/tcp.rs`: tionndadh `TcpDriver` is cur sgaoilte `MSG_NOSIGNAL` aig `StreamVecHost`.
- `src/udp.rs`: tionndadh `UdpDriver` is tuiteam paca air phaca aig `UdpBatchHost`.
- `src/uds.rs`: tionndadh `UdsDriver`; slighean is raon àbhaisgte air an codadh leis an innse cho-roinnte.
- `src/fs.rs`: paca-tagra `EpollFile` neo-thrasta, ceangal `FsBlockHost` is tionndadh `FsDriver`; obrachan coitcheann air an toirt seachad le `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, leughadh/sgrìobhadh sgaoile-cruinneachaidh, cianntaidhean raoin, ceanglaichean is mionaid-ama.
- `src/fs_bulk.rs`: a' cur scan cunntais balaidh is fiosrachadh vùil bho hio_linux_sys don phòla disga gus a choileanadh.
- `src/signal.rs`: `SignalDriver`, a' ceangal clàradh comharran pròiseis bho hio_linux_sys.
- `src/watch.rs`: `WatchDriver` is clàr àitean tagain stèidhichte air `GenSlab`; leantainn cunntais, feith pròiseas a dhol à bith is feith lorgaire tùsail.
- `src/mount.rs`: leantainn clàr ceangail `EpollMountWatch` is clàr àitean feith stèidhichte air `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`, a' ceangal cudromachadh giùlan pròiseis bho hio_linux_sys.
- `src/shm.rs`: `ShmDriver` is `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, a' gluasad earrainn faidhle tro `libc::sendfile`.
- `src/net_ext.rs`: stèidh-riaghladh socaid is àrachadh paca-tagra tùsail aig `NetExtDriver`.
- `src/uds_pass.rs`: cur thar iomadh lorgaire, `MAX_PASS_FD` is cuideachadh cur/thoill bhon innse cho-roinnte.
- `src/tty.rs`: modh tùsail teirminnail is leughadh/sgrìobhadh meud.
- Tha togalach is uaireadan air an toirt seachad le hio_linux_sys, chan eil a' chràta seo a' àrach iad a-rithist.

## Cleachdadh is eòine

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Faodaidh tnagach eile EpollWake a chopiesachd is wake a ghairm.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Stàrd bhunasach is ciamha eadar-tnagach

- Bidh `EpollPlatform` a' cur cudromachadh air `Platform`: thèil `probe_topo` `LinuxTopo` bho hio_linux_sys a thilleadh, bidh `new_driver` a' cruthachadh `Rc<EpollDriver>` ceangailte ris an tnagach làithreach is `EpollWake` a ghabhas a chopiesachd eadar-tnagach. Tha `EpollDriver::new` prìobhaideach, bidh gach cruthachadh a' dol tro an t-athraiche sin.
- Bidh `EpollDriver` a' cur cudromachadh air `IoDriver`: `flush_submit` (chan eil còrd làimhseachaidh aig an modail deiseil, a' tilleadh àireamh seachadairean comharran a chaidh a ghliobadh sa shiubhal seo), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (a' tilleadh lorgaire `epoll`) is `local_wake`.
- Bidh `EpollDriver::cfg()` a' tilleadh `DriverCfg` aig an àm cruthachaidh; bidh `register_aux_drain` a' clàradh croc tomhathaidh cuideachaidh le iomradh lag; nuair a tha `fs` air, bidh `fs_pool_started` is `fs_pool` a' rabhacadh is a' tòiseachadh pòla disga a' chuibhneachaidh seo.
- Bidh `EpollWake` a' cur cudromachadh air `RemoteWake`, faodar `wake` a ghairm air tnagach sam bith. Chaidh a' phaca-tagra a ghineadh le `new_driver`, bidh copiasan a' roinneadh an aon `eventfd`; bidh gairmean às dèidh an loop a dhùnadh na ghnìomh niallas.
- Bidh `hio_posix::aux::AuxDrain::drain` a' tilleadh àireamh earrannan air an toir an siubhal seo. Bidh `submit_wait` a' tomhathadh aon uair roimh aodach is aon uair às dèidh tilleadh air tùsan air an clàradh, chan fheum earrannan a chur a-steach leis an tnagach cridhe feitheamh air uaireadair.

### Togalach is uaireadan

- Bidh `LinuxTopo` bho hio_linux_sys a' cur cudromachadh air `Topology`, a' leughadh CPUan loidsigeach a chaidh an cur an cèile is a' toirt seachad `pin_current`, `pin_verify` gus ceangal ris an chruinn.
- Bidh `LinuxClock` bho hio_linux_sys a' cur cudromachadh air `Clock`, bidh `now_ns` a' leughadh an uaireadain mhonotonaich; bidh `mono_now_ns` a' tilleadh mionaid-ama diugh dhen aon uaireadair.
- Bidh `platform::IS_NATIVE` a' comharrachadh an e plataform Linux a tha a' cruth-àireachadh làithreach air.

### Socaid is àmhainn

Feumaidh feart `net` a bhith air.

- Bidh `UnboundSock` a' gairmeachadh lorgaire nach eil fhathast air a mheasgachd ri loop sam bith, a' cur cudromachadh air `AsRawFd` is `AsFd`, faodar teaghlaichean pròtacail is seòrsa a shealltainn le `domain`, `sock_type`, agus a ghluasad luach gu cruinn-targaid.
- Tha `EpollSock` na sho-caid a chaidh a ghlacadh leis a' loop, a' toirt seachad `raw_fd`, `domain`, `sock_type` is `AsRawFd`. Chan eil an t-seòrsa seo a' dol thar-tnagach; às dèidh a dhùnadh bidh `raw_fd` a' tilleadh `-1`.
- Tha `EpollBufPool` is `EpollManagedBuf` na ainmean seòrsa ann an [hio_buf](https://docs.rs/hio_buf) airson `ManagedBufPool` is `ManagedBuf`, a' roinn an aon chudromachadh ris na cinn-eile.
- Bidh `EpollDriver` a' cur cudromachadh air `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` is `sock_drop` àbhaisteach; a' cur cudromachadh a bharrachd air `NetStdDriver`, a' toirt seachad `sock_from_std_tcp` is `sock_from_std_udp`.
- Tha lorgairean ùra air an suidheachadh uile gu neo-bhlocach is `FD_CLOEXEC`, is roghainnean mar ath-choileachadh seòlaidh, àmhainn cur/thoill is `IPV6_V6ONLY` air an cur an sàs a rèir `SockCfg`.

### TCP is cur faidhle

Feumaidh feart `tcp` a bhith air.

- Bidh `EpollDriver` a' cur cudromachadh air `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` is `tcp_shutdown`.
- Bidh `tcp_connect_with` a' crìochnachadh ceangal cumanta an toiseach, an uair sin a' cur a' chiù phaca; tha ceangal asioncronach a' cleachdadh deiseil-sgrìobhail mar chomharra, is `SO_ERROR` a' sgaradh eadar soirbheachas is dìon.
- Bidh `tcp_recv_managed` a' gabhail ach leughadh-deiseil a chaidh an niadh a chur, a' gabhail blocaichean a' phòla a rèir gin 3-bit ghotharach meud air gach socaid (K1/K2/K4/K16/K64, tùs K4): nuair a tha leughadh làn comas a' bhloca, thig e a-nas àirde aon gheàrdh; às dèidh leughaidhean giorra leantainneach, thig e a-nas ìsle aon gheàrdh; bidh `EAGAIN` a' cumail a' gheàir. Chan eil slighe teth a' gairm `FIONREAD` tuilleadh, is chan eil `MSG_PEEK` a dh'fheumas oir dhath a chomharrachadh; tha `FIONREAD` air a ghleidheadh a-mhàin mar eòine lorg cumhachd phoblach `NetExtDriver::sock_fionread`.
- Bidh toill bheactarach a' cleachdadh `readv`, bidh cur bheactar a' cleachdadh `sendmsg` le `MSG_NOSIGNAL`; 16 `iovec` no nas lugha air a' bhrag, nas motha air an glusadh chun a' chòmh is fo chrìoch `UIO_MAXIOV`. Chan eil slighe niallas-chothang aig `tcp_send_zc` air `epoll`, tha e co-ionann ri `tcp_send`.
- Nuair a tha `fs` is `tcp` gach tè air, bidh `SendFileDriver::send_file_raw` a' gluasad earrainn faidhle le `sendfile`; nuair a tha offset thairis air raon a ghabh `i64` a riochdachadh, thèil earradh; thèil an fhad a chur às a rèir an earrainn riochdachail a dh'fhalbh, bidh iarrtas niallas-fhaid a' tilleadh gu dìreach.

### Gluasad UDP

Feumaidh feart `udp` a bhith air.

- Bidh `EpollDriver` a' cur cudromachadh air `UdpDriver`: stèidh shioncronach `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`; cur/toill asioncronach `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; slighean luath neo-bhlocach `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Tha crìoch aon bhalaidh de 64 datagram. Bidh cur/toill bhalaidh a' gabhail aon `recvmmsg`, `sendmmsg` gus a' bhalaidh gu lèir a choileadhadh; nuair nach eil an niadh a' cur an gnìomh, tuiteam air `recvmsg`, `sendmsg` paca air phaca.
- Bidh `set_gro` a' cur `UDP_GRO` sa bhad; bidh `gso_max_seg` a' lorg taic airson `UDP_SEGMENT` le suidheachadh deuchainn aon, a' tilleadh crìoch a' bhuaid a rèir teaghlaich seòlaidh (IPv4 65507, IPv6 65487); nuair a dh'fhailligheas an deuchainn no an ath-shuidheachadh, thilleadh 1; bidh `udp_send_gso` a' measgachadh gu mòr 64 roinn a-steach do `sendmsg` aon le `UDP_SEGMENT`.
- Bidh seòladh-targaid socaid cheangailte air a dhearbhadh le pàirtí a chaidh a chòmhda aig glacadh is `udp_connect`, chan eil cur bhalaidh a' gairm `getpeername` gu balaidean; nuair nach eil seòladh-targaid a' freagairt, thèil dìon le `EISCONN`.

### Socaidean raon Unix

Feumaidh feart `uds` a bhith air.

- Bidh `EpollDriver` a' cur cudromachadh air `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` is `uds_shutdown`, a' taic slighean siostam-faidhlichean is ainmean àbhaisgte le NUL mar a' chiù bhiote.
- Nuair a lorgas `EADDRINUSE`, nì `uds_bind` deuchainn air a' chlò an toiseach; chan eil ach earrann dhathach nach eil fhathast na fhaidhle-shocaid is a dhìonas ceangal air a cur às is a dhèanamh a-rithist; bidh luchd-èisteachd gnìomhach is faidhlichean cumanta air an cumail far a bheil iad.

### Obraichean faidhle

Feumaidh feart `fs` a bhith air.

- Bidh `EpollFile` a' toirt seachad `raw_fd`, `AsRawFd` is `Debug`. Às dèidh a dhùnadh bidh `raw_fd` a' tilleadh `-1`.
- Bidh `EpollDriver` a' cur cudromachadh air `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` àbhaisteach, is `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Bidh `file_open` a' taic `O_DIRECT` is comhairle dhùn còmhda; bidh leughadh/sgrìobhadh le suim a' cleachdadh `pread` is `pwrite`, gun a bhith a' gluasad comasan-coitcheann faidhle; bidh `SyncMode::Data` is `Barrier` aig `file_sync` a' gabhail `fdatasync`, bidh `Full` a' gabhail `fsync`.
- Bidh `EpollDriver` a' cur cudromachadh air `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` is `fs_set_time`.

### Comharran

Feumaidh feart `signal` a bhith air.

- Bidh `EpollDriver` a' cur cudromachadh air `SignalDriver`, tha `Cap::signal` na `POSIX_SUPPORTED`, is a' toirt seachad `signal_open`, `signal_next` is `signal_close`; is e `hio_linux_sys::signal::LinuxSignal` a th' ann am paca-tagra comharran, a' roinn an aon chlàradh is dealbhadairean comharran pròiseis ris an stàrd `io_uring`.
- Tha staid sgrìobhaidh air a chòmhda air an stàrd; bidh `signal_open` a' cur gu fìor, bidh `signal_close` is a dhùnadh a' chuibhneachaidh a' ùrachadh a rèir staid fhìor; chan eil siubhail gun leantainn a' gabhail àile staid chomharran.

### Cruth-àireachd eadar-phlataform

Air targaichean neo-Linux tha prìomh chuid a' chràta fosgach, chan eil seòrsaichean stàrd, lìonaidh, faidhle no comharran ann. Faodaidh an sgìre-obrach àrd air sgòr sin cruth-àireachd is sgrùdadh eadar-phlataform a chrìochnachadh ann an àiteachan mar macOS, Windows msaa.
