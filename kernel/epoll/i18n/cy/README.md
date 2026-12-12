# hio_epoll

Penefnbariad Linux baroder y rhedegyn hio. Mae'n carchu cylch digwyddiadau un-caernïol ar ddisgrifwr `epoll` unigol, gan darparu deffro croes-ffrwyth, tobyleg a chloci, rheoli baroder sietiau, TCP, UDP, sietiau Unix domain, gweithrediadau ffeil, gwylio signalau a chanolfod `sendfile`.

Gellir defnyddio [hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) yn uniongyrchol, neu mewn modd awtomatig disgyn i'r crate hwn pan nad yw'r gwrthrych yn cefnogaethu `io_uring` (e.e. is na 5.1) neu pan fo hawdd cerbydau yn gyfyngedig. Mae'r ddau'n rhannu'r un set o fathau cyhoeddus a chyntract gyrru [hio_trait](https://docs.rs/hio_trait), nid oes angen i fuddsoddi protocolau uwch am y penefnbariad go iawn.

Ni all `epoll` gyrru ffeiliau arferol; caiff galwadau sy'n ymwneud â disgiau eu trosglwyddo i ffrwyth tawel disgiau cyffredin a wnaethpwyd ar ofn, gydag digwyddiadau cwblhau'n dychwelyd i'r cylch digwyddiadau ar ddeffro.

## Nodweddau craidd

- Cylch digwyddiadau un-dysgrifwr: mae `epoll_create1` yn creu'r cylch, mae `epoll_pwait2` yn casglu baroder gydag amser ddigwyd nanosecond (gyda gwrthrych hyn yn disgyn i `epoll_wait` gydag amser ddigwyd milieiliad wedi'i gylchu i fyny), hyd at 128 o ddigwyddiadau fesul cylch, gyda 32 o safleoedd yn cael eu cadw ar ôl adennu gwag.
- Deffro ymyl: prynhynny siet yn cael ei dargysgu, caiff diddordeb darl `EPOLLIN | EPOLLET | EPOLLRDHUP` ei gofrestru unwaith; nid yw ochr darl ymyl ond yn adrodd newidiadau cyflwr go iawn; gall `HIO_EPOLL_ET=0` dargyffwr y cylch i dargyffwr lefel prynhynny ei adeiladu. Mae `EPOLLOUT` yn parhau i dargyffwr lefel ac yn cael ei osod dim ond prynhynny ydyys yn sefydlu, i osgodi cyflwr dyddan sydd bron bob amser yn wir yn atal y cylch rhag cysuro. Cafir nodi'r patren diddordeb a gofrestru gan y gwrthrych i bob siet, a chanfon `EPOLL_CTL_MOD` dim ond prynhynny newid y patren; os ffailir y newid, caiff y bit baroder wedi'i grynchi ei glirio a'r gwall ei drosglwyddo i'r aros nesaf, byth fel arall yn cael ei drin fel baroder.
- Llywio grynchi baroder ochr darl: prynhynny darll sydd yn llai na chymdeithaswch y stwff, tynnir bod y siet wedi'i gwacaru, caiff `RD_READY` / `RD_ASSUMED` eu glirio ar unwaith, ac mae'r derbyn nesaf yn sefydlu ar `epoll_pwait2`; prynhynny darll y fan gyfan o'r ffenestr, mae'r bit grynchi'n cael ei gadw, nid yw gwrthrych targyffwr ymyl yn ailadrodd yr un cyflwr darl-adwy, ac mae'r bit grynchi'n canu i'r derbyn nesaf fynd yn union i'r gwrthrych heb sefydlu am byth. Mae canlyniad zer byth (clodd gan y gwyddog) hefyd yn cadw'r bit grynchi, a chafniadau nesaf yn parhau i ddychwelyd 0 yn union. Mae dogfennaeth y modwl yn nodi'r angydnaws "cwacaru hyd at `EAGAIN` neu gadw ffenestr llawn" hon.
- Grynchi baroder a chadarnhau cyfnodau: mae'r dalem yn rhwyddo `Sock` o'r einjen cyffredin [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs), yn dal `Rc<SockReady>` yn union, yn darll y bit grynchi ar y llwybr poeth, heb loen drif na chwilio tablw; mae `SockReadyTable` yn cadarnhau cyfnod `ReadyKey` ar gyfer pob safle, nid yw digwyddiadau hwyr o'r gwrthrych yn taro safle sydd eisoes wedi'i ryddhau neu'n ei aildefnyddio.
- Clodd a gwallau hewydol gwyliedig: mae `EPOLLRDHUP` yn cael ei nodi fel `RD_EOF`, yn dangos dim ond bod y gwyddog wedi cau'r ochr ysgrif, heb deffro aros ysgrif; prynhynny cyfarwys `WouldBlock`, caiff y bit grynchi a `RD_ERR` hewydol eu glirio, ac mae gwallau sy'n parhau i fod yn cael eu hysbysu gan `EPOLLERR` nesaf.
- Anfon heb signal: mae llwybr `send` yn unedig gyda `MSG_NOSIGNAL`, mae ailgychu gan y gwyddog yn cael ei ddychwelyd fel gwall, heb greu `SIGPIPE`.
- Plellfeyr digys sietiau: prynhynny nad yw `DriverCfg.net_busy_poll_us` yn sero, caiff sietiau a ddargysgu (gan gynnwys `sock_from_std_tcp` / `sock_from_std_udp`) `SO_BUSY_POLL` ei osod unwaith, ac yn ôl y caernïol lle mae'r ffrwyth galw ar y pryd mae `SO_INCOMING_CPU` yn cael ei osod, gan gadw i'r steg ryddegos gyrru interriwtsyn sof y siet hwn ar yr un caernïol. Os nad yw'r gwrthrych yn cefnogaethu neu'n gwrthod unrhyw opsiwn, rhoddir y llwybr interriwtsyn rhagosodedig ar gyfer, ac mae dargysgu'n dal yn llwyddiannus.
- Deffro croes-ffrwyth: mae `EpollWake` wedi'i ffurffu o `eventfd` a `AwakeFlag` cyffredin. Prynhynny y cylch targed yn gweithredu, mae'n gosod y rhif; dim ond prynhynny y cylch targed ar fin cysuro y caiff y cyfrifnydd ei ysgrifennu; mae deffro ar ôl cau'r cylch yn weithred gwag.
- Cylch glân sero-loen: mae cyflwr gwylio signalau wedi'i grynchi ar `EpollDriver`, prynhynny nad oes gwylio, caiff y cylch cyfan beidio â lenu cyflwr signalau; ceir gwirio na chwedlo'r chwech tawel hwadlog leol-gylch yn gyntaf, a chylch wag yn gwneud dim daddasu loen gwan na lenu tawel.
- Aildefnydd tablw cyfnodau: mae safleoedd gwylio cyfeiriadur / proses / disgrifwr gwreiddiol a gwylio gosod yn cael eu cadw gan `GenSlab` [hio_slab](https://docs.rs/hio_slab), yn lleol yn O(1) yn ôl mynyth ac cyfnod, nid yw digwyddiadau hwyr o'r gwrthrych yn taro safle sydd eisoes wedi'i ryddhau neu'n ei aildefnyddio.
- Aildefnydd sylfaen gyffredin: mae [hio_posix](https://docs.rs/hio_posix) yn darparu tawel ffrwythau ffeil a chymorth sietiau, mae [hio_linux_sys](https://docs.rs/hio_linux_sys) yn darparu tobyleg, cloci, einjen signalau, synhwyra cyfeiriadur batch, cynnal prosesau, cof cysylltiedig, gwylio ffeil a phlellfeyr disgrifwr gwreiddiol, gyda'r ddau benefnbariad Linux yn rhannu'r un gweithredu.
- Zero-clipu mewn gwrthrych: prynhynny bod `fs` a `tcp` wedi'u chael ar unwaith, mae `SendFileDriver` wedi'i weithredu, yn cario cylchran ffeil i siet ffrwd drwy `libc::sendfile`, hyd at 1 MiB fesul gweithred, a sefydlo ar baroder ysgrifosod ar ôl llawni'r cwbl anfon.
- Datddefradu cydamser: mae `Drop` ar `EpollSock` yn dymaturo diddordeb, yn dychwelyd y safle, yn cau'r disgrifwr a'n deffro tasgau sefydlog mewn diogelwch canslo ar y ffrwyth galw; mae `EpollFile` yn rhannu'r disgrifwr trwy `Rc<OwnedFd>`, gyda gweithrediadau ar y daith yn dal gopïau, ac yn cael y ddalwr olaf eu cau. Mae'r haen uwch yn gadael y dalem trwy'r `sock_drop` / `file_drop` rhagosodedig, heb dascwl gweithredu.
- Slysgiau nodweddiadol ogyryddol: mae `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` pob un wedi'i rhwygudo'n annibynnol, gan gyflwyno'r meini cyfatebol ar ddiofyn; mae targedau llain na Linux yn dal i gyfansoddi.

## Rheoli nodwedd

| Enw nodwedd | Yn cael ei hanesu ynghyd | Gallu newydd |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Nodwedd wag rhagosodedig | Dim | `EpollPlatform`, `EpollDriver`, `EpollWake` |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, cyflwr baroddeb sset a `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | Gweithredu `TcpDriver`, anfon/cymryd vectoriol, acymryd sgyfaint wedi'u rhentio yn ôl maint addasol |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | Gweithredu `UdpDriver`, anfon/cymryd twfyn o 64, anfon/cymryd ECN ac anfon segmentiedig |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | Gweithredu `UdsDriver`, sset i llwybr a rhyngwyneb enwiad abstract |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, rhannu einjin [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) |
| `ktls`     | `hio_linux_sys/ktls` | Ar agor `tcp` hefyd, gweithredu `EpollSock` o `AsKtlsFd`: `ktls_supported` yn adrodd canlyniadau archwilio, `install_ktls` yn gosod allweddau anfon/cymryd trwy `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, delwedd signal fel `LinuxSignal` hio_linux_sys |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` a `EpollShm` |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` a `proc_kill` |
| `tty`      | `hio_posix/tty` | `TtyDriver` a `EpollRawGuard` |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, gwylio catalogau, aros am orffen proses, aros am ddisgribydd crudd a gwylio tabl gosodiadau `EpollMountWatch` |

Prynhynny bod `fs` a `tcp` wedi'u chael ar unwaith, mae `EpollDriver` yn gweithredu `SendFileDriver` yn ychwanegol.

## Trefniant ffeil

- `src/lib.rs`: trefniant modwlau, rheoli nodwedd ac allforiad cyhoeddus gwreiddiol y crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, cylch digwyddiadau `epoll`, cyflwr baroddeb rhannol `ReactorInner`, gwacáu cymorth a chwestiell diweddigedig `hio_slab::DeferQueue` (newid diddordeb ysgrifennu, rhyddhau sset/glywsynnau).
- `src/wake.rs`: `EpollWake` wedi'i ffurffu o `eventfd` a `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, gweithredu `ReactorHost`, trosglwyddo `NetDriver` / `NetStdDriver` i'r einjen cyffredin, a llywio grynchi baroder ochr darl (`note_stream_read`).
- `src/tcp.rs`: trosglwyddo `TcpDriver` ac anfon gwasgar `MSG_NOSIGNAL` ar `StreamVecHost`.
- `src/udp.rs`: trosglwyddo `UdpDriver` a disgyniad pecynnus ar `UdpBatchHost`.
- `src/uds.rs`: trosglwyddo `UdsDriver`; mae llwybr a namespace absolt yn cael eu codi gan y einjen cyffredin.
- `src/fs.rs`: dalem `EpollFile` anhysbryd, cysyllt `FsBlockHost` a throsglwyddo `FsDriver`; mae gweithrediadau cyffredinol yn cael eu darparu gan `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, darll/anfon gwasgar a chasglu, clethio cylchran, cysyllt a stamp amser.
- `src/fs_bulk.rs`: rhoi synhwyra cyfeiriadur batch a hysbysiad cylchran o hio_linux_sys i'r tawel disgiau eu gweithredu.
- `src/signal.rs`: `SignalDriver`, yn cysylltu cofrestr signalau lefel proses hio_linux_sys.
- `src/watch.rs`: `WatchDriver` a thablw tocwnau yn seiliedig ar `GenSlab`; aros cyfeiriadur, gorffen proses a phlellfeyr disgrifwr gwreiddiol.
- `src/mount.rs`: gwylio tablw gosod `EpollMountWatch` a thablw aros yn seiliedig ar `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`, yn cysylltu gweithredu cynnal prosesau hio_linux_sys.
- `src/shm.rs`: `ShmDriver` a `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, yn cario cylchran ffeil trwy `libc::sendfile`.
- `src/net_ext.rs`: tywydd siet a allforiad dalem gorfen `NetExtDriver`.
- `src/uds_pass.rs`: pasio disgrifwrau lluosog, mae `MAX_PASS_FD` a chymorth anfon/darll o'r einjen cyffredin.
- `src/tty.rs`: modd gorffen terminal a darll/anfon maint.
- `tests/unit/`: mae `net.rs`, `mount.rs`, `watch.rs` a `epoll.rs` yn gorchuddio rhwygodi baroddeb, tablau slotiau a chwestiell diweddigedig; mae prawf integreiddio yn y cartref `tests/`.
- Mae tobyleg a chloci yn cael eu darparu gan hio_linux_sys, nid yw'r crate hwn yn ailallforio.

## Defnydd a rhyngwyneb

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Gall ffrwythau eraill gloi EpollWake yna galw wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Drif sylfaenol a deffro croes-ffrwyth

- Mae `EpollPlatform` yn gweithredu `Platform`: mae `probe_topo` yn dychwelyd `LinuxTopo` o hio_linux_sys, mae `new_driver` yn creu `Rc<EpollDriver>` wedi'i gysylltu â'r ffrwyth presennol a `EpollWake` a gellir ei gloi ar draws ffrwythau. Mae `EpollDriver::new` yn breifat, mae adeiladu yn mynd trwy'r fynedfa hon yn unedig.
- Mae `EpollDriver` yn gweithredu `IoDriver`: `flush_submit` (nid oes dorf cynnal yn y model baroder, yn dychwelyd nifer y signalau sydd wedi'u gwahardd yn y cylch hwn), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (yn dychwelyd disgrifwr `epoll`) a `local_wake`.
- Mae `EpollDriver::cfg()` yn dychwelyd `DriverCfg` prynhynny adeiladu; mae `register_aux_drain` yn cofrestru croc gwacaru ategol cyfeiriad gwan; ar ôl cau `fs`, mae `fs_pool_started` a `fs_pool` yn adrodd a thychwelu tawel disgiau'r cylch hwn yn wahanol.
- Mae `EpollWake` yn gweithredu `RemoteWake`, gellir galw `wake` ar unrhyw ffrwyth. Mae'r dalem yn cael ei gynhyrchu gan `new_driver`, mae gloi yn rhannu'r un `eventfd`; ar ôl cau'r cylch, mae galw yn troi'n weithred gwag.
- Mae `hio_posix::aux::AuxDrain::drain` yn dychwelyd nifer y manylion a brosesuwyd yn y cylch hwn. Mae `submit_wait` yn gwacaru gwahoddiadau cofrestredig unwaith cyn cysuro ac unwaith ar ôl dychwelyd, nid oes angen ar fynegion a gansoddir gan y prif ffrwyth aros i'r amserlen.

### Tobyleg a chloci

- Mae `LinuxTopo` o hio_linux_sys yn gweithredu `Topology`, yn darll CPUau rhyngweithiol a ganiateir eu defnyddio ac yn darparu `pin_current`, `pin_verify` i gysylltu caernïol.
- Mae `LinuxClock` o hio_linux_sys yn gweithredu `Clock`, mae `now_ns` yn darll cloci unigrychiol; mae `mono_now_ns` yn dychwelyd stamp amser nanosecond yr un cloci.
- Mae `platform::IS_NATIVE` yn dangos a yw'r adeiladu presennol yn targedu platfform Linux.

### Sietiau a chwble

Mae'n rhaid cau `net`.

- Mae `UnboundSock` yn rhwyddo disgrifwr nad yw eto wedi'i gysylltu â chylch penodol, yn gweithredu `AsRawFd` a `AsFd`, gellir gweld deulu a math protocolau gyda `domain`, `sock_type`, ac yn cael ei gario i'r caernïol targed yn ôl gwerth.
- Mae `EpollSock` yn siet a ddargysguwyd gan y cylch, yn darparu `raw_fd`, `domain`, `sock_type` a `AsRawFd`. Nid yw'r math hwn yn croes-ffrwyth; ar ôl cau, mae `raw_fd` yn dychwelyd `-1`.
- Mae `EpollBufPool` a `EpollManagedBuf` yn aliadau math ar `ManagedBufPool` a `ManagedBuf` yn [hio_buf](https://docs.rs/hio_buf) yn unigol, yn rhannu'r un gweithredu â phenefnbariad eraill.
- Mae `EpollDriver` yn gweithredu `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` a'r `sock_drop` rhagosodedig; hefyd yn gweithredu `NetStdDriver`, yn darparu `sock_from_std_tcp` a `sock_from_std_udp`.
- Mae disgrifwrau newydd yn cael eu gosod yn unedig fel anghlo a `FD_CLOEXEC`, ac yn cael eu gweithredu yn ôl `SockCfg` gydag opsiynau aildefnyddio cyfeiriad, cwbl anfon/darll a `IPV6_V6ONLY` a rhywun.

### TCP a chanfon ffeil

Mae'n rhaid cau `tcp`.

- Mae `EpollDriver` yn gweithredu `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- Mae `tcp_connect_with` yn cwblhau cysylltiad arferol yna'n anfon y phec cyntaf; mae cysylltiad asinc yn defnyddio baroder ysgrifosod fel signal, ac yn gwahaniaethu llwyddiad a gwrthod gyda `SO_ERROR`.
- Mae `tcp_recv_managed` yn derbyn baroder darl a ddarparir gan y gwrthrych dim ond, yn rhentio blockiau tawel yn ôl classau maint cyd-adeiladu 3 bit fesul siet (K1/K2/K4/K16/K64, cynnar K4): prynhynny darll i grynchi'r block, codi un radd; ar ôl darlliadau byr cyfain, tynnu un radd; mae `EAGAIN` yn cadw'r radd. Nid yw'r llwybr poeth yn galw `FIONREAD` mwyach, na chais `MSG_PEEK` i adolygu ymylau hen; mae `FIONREAD` wedi'i gadw dim ond fel rhyngwyneb ymchwilio gallu cyhoeddus `NetExtDriver::sock_fionread`.
- Mae derbyn fectorol yn defnyddio `readv`, anfon fectorol yn defnyddio `sendmsg` gyda `MSG_NOSIGNAL`, hyd at 16 o `iovec` ar y stec, ar ôl hynny'n symud i'r bryn ac wedi'u cyfyngu gan `UIO_MAXIOV`. Nid oes llwybr zero-clipu ar `epoll` ar `tcp_send_zc`, yn debyg i `tcp_send`.
- Prynhynny bod `fs` a `tcp` wedi'u chael ar unwaith, mae `SendFileDriver::send_file_raw` yn cario cylchran ffeil drwy `sendfile`; os yw'r osgodiad yn gorwedd ystod `i64`, caiff gwall ei adrodd; mae hyd yn cael ei dorri yn ôl yr ystod aros ar gael; caiff cais zer-hyd ei ddychwelyd yn uniongyrchol.
- Ar agor `ktls`, mae gweithredu `AsKtlsFd` ar `EpollSock` yn adrodd canlyniad wedi'i grynhoi o `probe_kernel_tls` drwy `ktls_supported`, ac mae `install_ktls` yn gwrthod delweddau an-lifol trwy `install_ktls_stream` cyn gosod allweddau anfon/cymryd; pan nad yw'r nodwedd yn cael ei hagosor, mae `AsKtlsFd` yn weithredu gwag, gyda blaid cynhwysedd yn gamarweithiol.

### Trosglwyddo UDP

Mae'n rhaid cau `udp`.

- `EpollDriver` yn gweithredu `UdpDriver`: gosod cyncord `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; anfon/cymryd anghynerth `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; llwybr cyflym anghatlas `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Uchafswm batch unigol yw 64 datgryd. Mae anfon/darll batch yn bryderu unwaith o `recvmmsg`/`sendmmsg` i gwblhau'r batch cyfan; os nad yw'r gwrthrych wedi'i weithredu, disgyn i `recvmsg`/`sendmsg` pecynnus.
- Mae `set_gro` yn gosod `UDP_GRO`; mae `gso_max_seg` yn profi cefnogaeth `UDP_SEGMENT` trwy gynnig gosod unwaith, yn dychwelyd uchafswm lwyth yn ôl deulu cyfeiriad (IPv4 65507, IPv6 65487), yn dychwelyd 1 prynhynny profi gwall neu ailosod gwall; mae `udp_send_gso` yn cyfuno hyd at 64 segment mewn un `sendmsg` gyda `UDP_SEGMENT`.
- Mae cyfeiriad targed siet cysylltiedig yn cael ei gadarnhau gan y gwyddog a grynchiwyd gan dargysgu a `udp_connect`, nid yw anfon batch yn galw `getpeername` fesul batch; prynhynny nad yw cyfeiriad targed yn cyfateb, caiff ei wrthod yn unffurff â `EISCONN`.

### Sietiau Unix domain

Mae'n rhaid cau `uds`.

- Mae `EpollDriver` yn gweithredu `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`, yn cefnogaethu llwybr system ffeil a enw absolt gyda NUL fel y byth cyntaf.
- Prynhynny bod `uds_bind` yn cyfarwys `EADDRINUSE`, caiff y llwybr ei archwilio yn gyntaf; dim ond eitemiau hen sydd yn dal i fod yn ffeil siet a'n gwrthod cysylltu sy'n cael eu dileu ac eu ceisio eto; mae gwyliwyr gweithredig a ffeiliau cyffredinol yn parhau fel maen nhw.

### Gweithrediadau ffeil

Mae'n rhaid cau `fs`.

- Mae `EpollFile` yn darparu `raw_fd`, `AsRawFd` a `Debug`. Ar ôl cau, mae `raw_fd` yn dychwelyd `-1`.
- Mae `EpollDriver` yn gweithredu `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, y `file_drop` rhagosodedig, a `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Mae `file_open` yn cefnogaethu `O_DIRECT` ac awgrym grynchi gwan; mae darll/anfon leoledig yn defnyddio `pread` a `pwrite`, heb symud lludfa ffeil gyffredin; mae `SyncMode::Data` a `Barrier` o `file_sync` yn mynd trwy `fdatasync`, mae `Full` yn mynd trwy `fsync`.
- Mae `EpollDriver` yn gweithredu `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` a `fs_set_time`.

### Signalau

Mae'n rhaid cau `signal`.

- Mae `EpollDriver` yn gweithredu `SignalDriver`, mae `Cap::signal` yn `POSIX_SUPPORTED`, ac yn darparu `signal_open`, `signal_next` a `signal_close`; mae dalem signalau yn `hio_linux_sys::signal::LinuxSignal`, yn rhannu'r un cofrestr signalau a proseswr lefel proses â phenefnbariad `io_uring`.
- Mae cyflwr gwylio wedi'i grynchi ar y drif, mae `signal_open` yn gosod yn wir, mae `signal_close` a chau'r cylch yn diweddaru yn ôl y cyflwr go iawn; nid yw cylchoedd heb wylio yn lenu cyflwr signalau.

### Adeiladu croes-platfform

O dan targed na Linux, mae corff y crate yn wag, nid oes mathau drif, rhwyd, ffeil na signalau. Felly gellir i'r gylchwaith uwch gwblhau cyfansoddiad ac archwilio croes-platfform mewn amgylcheddau fel macOS a Windows.
