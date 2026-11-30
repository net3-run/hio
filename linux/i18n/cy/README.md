[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Y gwanlyn Linux y ddal hio, wedi'i adeiladu'n uniongyrchol ar y rhyngwyneb cenhedol craidd `io_uring`, sy'n darparu i gylch gweithredol un-niwcleus: archwilio deallgof, deffro cyfunol, slot ffeil sefydlog, TCP, TLS y cenhedol, prosesio traws UDP a chynnullu segmentau, sosit ddomen Unix, a phrimegen anweithredol ffeil.

Mae cae cenhedol o fath gorffenedig yn dal yr storiwedd a chyflwr disgrifiadol nes iddhi dychwelyd, ac nid yw hydrec system arferol yn perthyn i unrhyw gylch. Mae `hio_linux` yn cadw'r enghraifft gylch, y slotiau'n-sylwedd a'r pwl storiwedd ar un niwcleus gweithredol, yn rhannu dim ond y dâl deffro traw-hydrec `LinuxWake`; mae deffro'n rhedeg ar y baner atomig rhannol ysbrydus yn gyntaf, gall niwcleus gweithredol yr un broses gyrraedd digwyddiadau gorffenedig drwy'r cylch negesebau'n uniongyrchol.

## Nodweddion allweddol

- Rhyngwyneb cenhedol heb ffwcio: mae eitemau'r ateb gylch, eitemau'r gorffen gylch a phen y cylch rhannol wedi'u mapio fesul byte yn ôl ABI'r cenhedol, wedi'u dilysu gan ddatganiadau maint ac ôl-bennod gweithredol, heb ddefnyddio amgylchyn trydydd-ochr.
- Cysondeb nodwedd gwyllt: mae cynllunio'r cylch yn troi yn ôl i'r baner `EINVAL` yn ôl cefnogaeth fersiwn y cenhedol, mae archwilio cod gweithred ac cofrestru disgrifiad y cylch yn cael eu rhoi ar waith yn anystadlon ac yn troi yn ôl i'r llwybr cyffredin pan nad oes gan nhw.
- Deffro cyfunol traws-niwcleus: mae `LinuxWake` yn dal baner ysbrydus, `eventfd` a disgrifiad y cylch targed; nid yw'n deffro galw system pan nad yw'r niwcleus targed yn gysgu, mae traws-niwcleus gweithredol yn rhedeg drwy ddiffug `IORING_OP_MSG_RING` heb dâl yn gyntaf, mae hydrec system arferol yn troi yn ôl i `eventfd`.
- Canslo anweithredol ac ailgyllid llifai: pan gaiff `OpFuture` ei daisio mewn cyflwr yn-sylwedd, mae'n symud eiddogrwydd y storiwedd i gynnwys y slot ac yn iau cwestiwn canslo anweithredol, wedyn i'r cenhedol yn oedi dychwelyd yn rhyddhau'r storiwedd, bloc y cenhedol storiwedd neu disgrifiad derbyn newydd.
- Un cyflud arhos: mae archwilio gwybu a chyflud stadiad yn mynd i mewn i'r cragen gyda'r un `submit_and_wait(1, ...)`, ac nid yw'r tro arhos bellach yn talu galwad system ychwanegol am y cyflud.
- Ailddefnyddio buffor dros dro: mae agor llwybr byr a gwasgariad-casgliad bach yn rhannu `ScratchPool` y gyrrydd, mae bufforau llwybr a thablau `iovec` yn cael eu hailddefnyddio fesul tro, ac ar wag caiff ailddal ei reoleiddio gan derfyn cadw.
- Un chwilio slef: mae digwyddiad cwblhau yn defnyddio un `get_checked_mut` i wirio genhedlaeth ac ennill y slef ar y cyd; caiff cwblhannau wedi'u rhyddhau neu wedi'i ddadweddio eu gwertho yn uniongyrchol, heb ail chwilio tabl.
- Diddodiad cyfoes: mae `LinuxFile` a `LinuxSock` yn rhannu un niwcle `Rc<OwnedFd>`, mae gweithrediadau ar y daith bob un yn dal glon; mae `Drop` yn rhyddhau'n ddiogel o ran diddymeru ar y gwellen galw trwy'r `file_drop` / `sock_drop` rhagosodedig, heb dargyllo tasgau.
- Ailddal amodol ar wag: dim ond pan fo tudalennau adferadwy yn ymddangos yn y slab, pan fo crogl ar adfer wedi'i gofrestru, neu pan fydd buffor stadiad yn trechu terfyn cadw, y mae `has_dirty_reclaim` yn cael ei osod yn wir; felly gall cylchoedd gwag rwystro'n ddiddorol heb bwrando.
- Torrnodwedd orthogonol: mae `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` bob un yn cael ei chympylgu'n annibynnol drwy ffordd; mae targed an-Linux yn parhau i gympylgu'n ddelfrydol, dim ond `LinuxError` yn cael ei hollforio.

## Gwefusau nodwedd

| Enw'r nodwedd           | Gwefusau cysylltiedig        | Amlenwadau newydd                                                                                                                                        |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Nodwedd wag rhagosodiad | Dim                          | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                     |
| `net`                   | Dim                          | Tabl slot ffeil sefydlog sibrin, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                           |
| `tcp`                   | `net`                        | Gweithrediad `TcpDriver`, derbyn paciau ganlynol gan y cenhedol storiwedd (gan gynnwys ail-llenwi `ENOBUFS`) a throi'n ôl i'r llwybr `SEND_ZC` heb gopïo |
| `ktls`                  | Dim (anghymwys `tcp` ynghyd) | Gosod allwedd `SOL_TLS` / `TCP_ULP` a `AsKtlsFd`                                                                                                         |
| `udp`                   | `net`                        | Gweithrediad `UdpDriver`, derbyn/ganran 64 pach traws, cynnullu segmentau GSO/GRO ac llwybr cyflym arafu anghydnawsedd                                   |
| `uds`                   | `net`                        | Gweithrediad `UdsDriver`, llwybr `AF_UNIX` a chysylltu/derbyn/ganran anweithredol sosit hychdan                                                          |
| `fs`                    | Dim                          | `LinuxFile`, `FsDriver` darllen/cofleinol, `O_DIRECT`, `fsync`/`fdatasync`, rhagosod a rheoli cae                                                        |

Pan gaiff `fs` a `tcp` eu hagor gyda'i gilydd, mae `LinuxDriver` hefyd yn gweithredu `SendFileDriver`, gan ddefnyddio pwl pibellau drwy `splice` i gyflawni trosglwyddiad heb gopïo o ffeil i sosit.

## Trefniant ffeiliau

- `src/lib.rs`: trefniant modiwlaidd, gwefusau nodwedd a allforiad cyhoeddus gofenod y crate.
- `src/error.rs`: `LinuxError` a throsglwyddo i `io::Error`.
- `src/topo.rs`: dadansoddi deallgof `LinuxTopo` (yn dilyn coti cgroup/cpuset) a `LinuxClock`.
- `src/uring/abi.rs`: strwythurau cenhedol `io_uring`, cysonion, `op_code` a ffwcëau galw system.
- `src/uring/ring.rs`: mapio atal ar gyfer y cenhedol, a symud y sylwedd ateb ac ymlaen.
- `src/uring/mod.rs`: gweithrediad cylch digwyddiad `LinuxPlatform` a `LinuxDriver`.
- `src/wake.rs`: gweithrediad deffro baner atomig ysbrydus, `eventfd` a chylch negesebau `LinuxWake`.
- `src/cancel.rs`: peiriant cyflwr canslo a ailgyllid `UringOp`, `OpFuture` ac ysbryd araf.
- `src/net.rs`: slotiau ffeil sefydlog sibrin, `LinuxSock`, `UnboundSock`, `LinuxBufPool` a `NetDriver`.
- `src/bufring.rs`: cofrestru cenhedol storiwedd `PbufRing` yn y cenhedol a ailgyllid slotiau.
- `src/tcp.rs`: `TcpDriver`, derbyn/ganran fector a chysylltu `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: derbyn paciau ganlynol, adfer `ENOBUFS` y cenhedol storiwedd a hanfon `SEND_ZC` heb gopïo.
- `src/ktls.rs`: strwythur allwedd `SOL_TLS` a `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, codiad/goddatgodi negesau rheoli GSO/GRO a throi'n ôl awtomatig pan na all y cenhedol.
- `src/uds.rs`: `UdsDriver` a ailgyllid disgrifïau derbyn cysylltiadau llif.
- `src/fs.rs`: `LinuxFile` a `FsDriver` cyfan o ysbrydau anweithredol ffeil, cae ac cysondeb.
- `src/splice.rs`: rheoli pwl pibellau a `SendFileDriver`.
- `examples/wake_cancel.rs`: dangos deffro traw-hydrec, gweithred gwag anweithredol a throi'n ôl araf storiwedd.

## Defnydd a rhyngwyneb

Y dangoslen gweithredol llawn a ganlynol yn cyfateb i `examples/wake_cancel.rs`:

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

### Gweithred sylfaenol a deffro traws-niwcleus

- Mae `LinuxPlatform` yn gweithredu `Platform`, gan greu `Rc<LinuxDriver>` sy'n cysylltu'r hydrec gyfredol a `LinuxWake` sy'n gallu trosglwyddo traw-hydrec trwy `new_driver`.
- Mae `LinuxDriver` yn gweithredu `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), ac yn darparu `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` a methodau archwilio cyflwr (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- Mae `LinuxWake` yn gweithredu `RemoteWake`, mae `wake` ar gael i hydrec system arferol, mae `wake_from_core` yn rhedeg drwy'r cylch negesebau'n uniongyrchol pan fydd y hydrec alw yn dal y gweithred.
- Mae `op_code` yn datgloi cysonion cod gweithred `io_uring` a ddefnyddir gan y prif archwiliad mewnol.

### Archwilio deallgof a chloc

- Mae `LinuxTopo` yn gweithredu `Topology`, yn darllen CPU'r system, nodaï NUMA, grwpiau uwch-hydrec a chanralliadau cpuset/cgroup ac yn darparu cysylltu cynlliant niwcleus.
- Mae `LinuxClock` yn gweithredu `Clock`, mae `mono_now_ns` yn dychwelyd marc amser nanocrannog unigol.
- Mae `platform::IS_NATIVE` yn nodi a yw'r adeilad cyfredol yn wynebu platfform Linux.

### Sosit cyffredinol a thabl ffeil sefydlog

Angen agor y nodwedd `net`.

- Mae `UnboundSock` yn amgylchyn disgrifëwr sosit sylfaenol heb ei gysylltu i gylch `io_uring` penodol (yn gweithredu `AsRawFd` a `AsFd`, mae `domain` / `sock_type` yn edrych ar deulu a math y protocol), gellid ei symud i'r niwcleus targed trwy `sock_adopt`.
- Mae `LinuxSock` yn cysylltu index slot ffeil sefydlog dewisol (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), a throscwistir y slot yn awtomatig ac caewir y disgrifiad wrth dynnu eiddogrwydd.
- Mae `LinuxBufPool` a `LinuxManagedBuf` yn darparu storiwedd derbyn rheoli ar sail arena tudalen; cefnogaeth cofrestru cenhedol storiwedd y cenhedol (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- Mae `LinuxDriver` yn gweithredu `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` rhagosodedig), ac yn darparu rhyngwynebau archwilio a phollio tabl ffeiliau sefydlog (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### Trosglwyddo TCP ac amguedd y cenhedol

- Ar agor y nodwedd `tcp`, mae `LinuxDriver` yn gweithredu `TcpDriver`, gan gynnwys `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (yn cefnogaeth TFO i gysylltu), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- Pan gaiff `tcp` a `ktls` eu hagor gyda'i gilydd, yn allforio `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, cysonion `TLS_CIPHER_*` a strwythurau `TlsCryptoInfo`, mae `LinuxSock` yn darparu gweithredu `AsKtlsFd` i wneud allwedd derbyn/llwytho i'r cenhedol.

### Prosesio traws UDP a chynnullu segmentau

Angen agor y nodwedd `udp`.

- Mae `LinuxDriver` yn gweithredu `UdpDriver`, gan gynnwys gosod sydyn (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), derbyn/anfon un-pac a traws anweithredol (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ac llwybr cyflym anghydnawsedd (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ceiling traws yn 64 datagram, ceiling payload pac un GSO yn cydgyfeirio i 65507 byt IPv4 / 65487 byt IPv6 brodorol yn ôl deulu'r protocol (yn dychwelyd 1 ar fethiant neu ostyngiadau prif `gso_max_seg`); pan nad yw'r cenhedol yn cefnogaeth `UDP_SEGMENT` neu gwall tair terfyn, yn rhannu neu newid i'r llwybr `sendmmsg` yn awtomatig i anfon.

### Sosit ddomen Unix

Angen agor y nodwedd `uds`.

- Mae `LinuxDriver` yn gweithredu `UdsDriver`, gan darparu `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`, yn cefnogaeth sosit llwybr ac enw-sbaes hychdan.

### Gweithred ffeil ac anfon heb gopïo

- Ar ôl gweithgynu'r nodwedd `fs`, caiff `LinuxFile` (`raw_fd` a `AsRawFd`) ei allforio, mae `LinuxDriver` yn gweithredu `FsDriver`, gan darparu archwilio `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (mae `SyncMode::Data` a `SyncMode::Barrier` yn mynd drwy `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` rhagosodedig, a `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Pan gaiff `fs` a `tcp` eu hagor gyda'i gilydd, mae `LinuxDriver` yn gweithredu `SendFileDriver::send_file_raw`, yn parhau pibellau parïdd mewn niwcleus ac yn cludo parth ffeil i sosit troed yn anweithredol drwy `splice`.

### Adeiladu croes an-Linux

O dan targed an-Linux, nid yw gweithredion, mathau rhwydwaith na ffeil yn cael eu hollforio, dim ond `LinuxError` a `From<LinuxError> for io::Error` yn aros, yn sicrhau bod yr ardal waith uchaf yn gallu gwblhau cympylgu a gweithgofnodi croes platfform mewn amgylcheddau fel macOS, Windows.
