[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Cùl-taigh macOS airson runtime `hio`, air a chur an gnìomh gu dìreach air an earrach `kevent64` aig `kqueue`, a' toirt seachad stiùiridh topostachd is càileachd-sheirbheis don lùib-eagrachaidh aon-chèid, fàs thar thrèid, còrach deiseachd-sockaid, TCP, UDP, sockaid raoin Unix, agus pool faidhlan air a thòiseachadh air iarrtas.

Chan eil `eventfd` aig macOS, agus chan urrainn cur a-steach asinkronach a dhèanamh air sockaid. Is `hio_mac` a' cumail an lùib le aon dheasbhric `kqueue`, is tèid cur a-steach, cruinneachadh is fàs uile a chur a-steach don aon shlighe; chan fhaodar faidhlean àbhaisteach a ghluasad le `kqueue`, 's mar sin thèid iad a chur ris an thrèid pool faidhlan air a thòiseachadh air iarrtas.

## Feartan cridhe

- Cearcall-tachartais aon dhùsrach: tha cur a-steach, còrdadh is soirsneachadh a' roinneadh aon `kqueue`; tha atharrachaidhean air an toirt don eileagair ann an guthan de 128 le `EV_ERROR` air fhaidhlicheadh air ais, is oir mhatach tachartasan cuideachd 128.
- Deiseachd fosgailte-oire: nuair a thathar a' gabhail a-steach air a' chiad uair, 's e `EVFILT_READ` agus `EVFILT_WRITE` (`EV_CLEAR`) a chaidh a ghlèidheadh gu sealaine, agus cuiridh iad a-steach ann an batch le `submit_wait` an ath shreath; anns an staid stèidhichte, chan eil atharrachaidhean a' gairme no a' cur a-steach; tha gach sockaid ceangailte gu dìreach ri còrach aon-chèid `Rc<SockReady>`, gun lùb san slighe teth.
- Soirsneachadh eadar-sreangan: tha `MacWake` a' gleidheadh comharra cinnt roinneach is `EVFILT_USER` clàraichte; nuair a tha an cuibhle-sruth a' ruith, atharraichidh e am comharra a-mhàir, is chan tig e a-steach don eileagair le `NOTE_TRIGGER` ach nuair a bhios an cuibhle a' còrdadh no a' dol a còrdadh.
- Suidheachadh càil-seirbheis: tha `MacTopo` a' briseadh a-mach cearcallan cumhachd is cearcallan èifeachdach bho `hw.perflevel*`, a' cur `pthread` ann an clàra càil-seirbheis, is a' cur moladh airgileachd chàch Mach ris.
- Pool dìosgan roghainneil: thèid `FsPool` a thòiseachadh air a' chiad ghnìomh faidhle, agus bios an trèid-obrach a' seilbh air cèidean-foirfeachd `QOS_CLASS_USER_INITIATED`, a' seachnadh cùis eadar-chlaos fhas airson sturs sioncronach; tha an t-seallbhair agus an trèid-obrach a' conaltradh tro dhà fhothainn aon-thaghadair aon-chleachdaiche 128-phaidhir a' cothromachadh, le slaodan fothan cuingichte gu aon loidhne-chòraich (`FsOp` ≤ 48 paidhir, `SubJob` agus `DoneJob` ≤ 64 paidhir), agus boills `OpenPath` agus `IovSet` a tha an-asgaidh air an cur air ais don phool airson ath-chleachdadh.
- Milleadh sioncronach: dh'fhalbh `Drop` air `MacFile` agus `MacSock` gu dìreach tro `file_drop` / `sock_drop` àbhaisteach anns an trèid-cuir, a' fuasgladh nan dearbhadair is nan clàraichean deiseachd, gun tasg-obrach, agus gun a bhith an urra ri lùib a' ruith.
- Gearran feartan onar: `net`, `tcp`, `udp`, `uds`, `fs` gach fear air a ghlas, air an toirt a-steach a rèir feum.

## Glacadh feartan

| Ainm an fheàrraidh | Fosgailte còmhla | Comasan ùra |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Feart falamh le làimh | Chan eil | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError` |
| `net` | Chan eil | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、clàr deiseilte socaigean |
| `tcp` | `net` | Cur-seasachadh `TcpDriver`、ceangal le `connectx`、lèirsguth veactrach、glacadh pacaid a riaghladh a rèir `kevent64_s::data` |
| `udp` | `net` | Cur-seasachadh `UdpDriver`、iomairt-bhàta 64-phacaid、iomairt ECN、dearbhadh àite-ais a' socaid cheangailte |
| `uds` | `net` | `UdsDriver`、`UdsHandlePassDriver` (glacadh atomach iom-lùb le `SCM_RIGHTS`) |
| `fs` | Chan eil | `MacFile`、`FsOp`、`FsPool`、an siostam fhiosan asaintach slàn is `FsExtDriver`、`FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Chan eil | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pioban) is `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Chan eil | `ShmDriver` is `MacShm` (`shm_open` + `mmap`) |
| `proc` | Chan eil | `ProcSpawnDriver` (leantainn liosta gheal le `posix_spawnp`、`Suspend`/`Resume`/`Kill`) |
| `tty` | Chan eil | `TtyDriver` is `MacRawGuard` |
| `signal` | Chan eil | `SignalDriver` is `MacSignal` (`EVFILT_SIGNAL`) |

Nuair a thèid `fs` is `tcp` a ghleidheadh còmhla, tha `MacDriver` a' cur `SendFileDriver` ris gu breagach, a' gluasad earrann faidhle a-steach do shòcaid le `sendfile` Darwin.

## Cruth-fhadail

- `src/lib.rs`: eagraicheachd moduilean, glacadh feartan is toirt-a-mach foillseach air fhrèam crate.
- `src/error.rs`: `MacError` is tionndadh gu `io::Error`.
- `src/topo.rs`: mìneachadh structair `MacTopo` is suidheachadh càil-seirbheis, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: comharra cinnt roinneach is gnìomh `EVFILT_USER` soirsneachaidh `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` is cearcall-tachartais `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, codach aiteach sòcaidean is feitheamh-deiseachd.
- `src/tcp.rs`: `TcpDriver`, ceangal `connectx`, cur is faigh vectarach, faighinn riaghlte is `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, pròiseas-batach `recvmsg_x`/`sendmsg_x` is tilleadh pacaidear.
- `src/uds.rs`: `UdsDriver`, codach aiteach raointe Unix is aiseag slighean seann.
- `src/fs_pool.rs`: `FsPool`, fàinne aon-ghinidheadair aon-choimheadoir, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` is `SendFileDriver`.
- `examples/wake_cancel.rs`: taisbeanadh soirsneachaidh eadar-sreangan, falamhachadh cuideachaidh, cur-a-steach sàmhach is aiseag saor-fhaireachd.

## Cleachdadh is eadar-aghaidhean

Seo eisimpleir gu lèir a ghabhas a ruith a bhaibhsireas `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Drìbhear bunaiteach is soirsneachadh eadar-sreangan

- Tha `MacPlatform` a' gnìomhachadh `Platform`, a' tilleadh `MacTopo` le `probe_topo`, a' cruthachadh `Rc<MacDriver>` ceangailte ris an t-sreang isg is `MacWake` a ghabhas sealltainn eadar sreangan le `new_driver`. Tha `MacDriver::new` co-ionann ri iomradh.
- Tha `MacDriver` a' gnìomhachadh `IoDriver`, a' toirt `flush_submit`, `submit_wait`, `reclaim_idle` is `local_wake`. Tha `submit_wait(None)` a' feitheamh gu crìoch, soirsneachadh no comharra; tha `Some(d)` a' cuingealachadh fad an fheumaidh; thèid cion-fhaireachd os cionn `i32::MAX` diogan a ghearradh.
- Tha `MacDriver` a' toirt `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` is `register_aux_drain` cuideachd. An dèidh `net` a chur an sa, tha `ready_live_cnt` is `ready_seg_cnt` ann; an dèidh `fs` a chur an sa, tha `fs_pool_started` is `fs_pool` ann.
- Tha `AuxDrain::drain` a' tilleadh àireamh nan eileamaidean air an dealaiche sa chuairt seo. Tha `submit_wait` a' falamhachadh foinsichean clàraichte aon uair ro chòrdadh is aon uair an dèidh tilleadh, mar sin chan fheum eileamaidean a chuir a-steach an t-sreang cridhe feitheamh air clòc-tomhair; bidh eileamaidean a chuir sreangan eile a-steach a' tighinn a-mach leis an soirsneachadh.
- Tha `MacWake` a' gnìomhachadh `RemoteWake`, faodar `wake` a ghairm air sreang sam bith. An dèidh làmh-dhealbh a dhùnadh, bidh gairm a' dòrtadh gu neo-ghnìomh; nuair a tha an cuibhle-sruth a' ruith, seudaidh e am comharra roinneach a-mhàir, is nuair a bhios e saor, brosnaichidh e `EVFILT_USER`.

### Lorg structair is cloc

- Tha `MacTopo` a' gnìomhachadh `Topology`, a' leughadh `hw.nperflevels` is `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, a' comharrachadh ìre nollag mar chearcall cumhachd is a' chuid eile mar chearcall èifeachdach; nuair a dhìollaidh an crann sin, tilleadh gu `hw.logicalcpu`, `hw.ncpu` is `hw.physicalcpu`.
- Tha `pin_current` a' cur `QOS_CLASS_USER_INTERACTIVE` no `QOS_CLASS_UTILITY` a rèir seòrsa cearcall, is a' sgrìobhadh comharra airgileachd chàch le `thread_affinity_policy`; tha `pin_verify` a' leughadh air ais poileasaidh airgileachd, a' cleachdadh moladh càil-seirbheis an t-sreang isg nuair nach eil an eileagair a' leigeil le faighneachd.
- Tha `MacClock` a' gnìomhachadh `Clock`, tha `now_ns` is `mono_now_ns` uile a' leughadh `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Tha a' chloc air a thoileachadh le commpage, chan eil samplachadh a' dol a-steach do ghairm-siostaim, agus tha i a' cumail monotoonach tro bheatha a' phròiseis.
- Tha an t-modul `platform` ann a-mhàir ann an togala macOS, is tha `IS_NATIVE` an-còrdte fìor.

### Sòcaidean is buaidhean coitcheann

Feumaidh `net` a bhith air a chur an sa.

- Tha `UnboundSock` a' còmhdach dùsrach nach eil air fhaithe ri cuibhle sam bith, a' gnìomhachadh `AsRawFd` is `AsFd`, faodar teann-ghnìomh is seòrsa a shealltainn le `domain` is `sock_type`, is a' gluasad le luach eadar cearcallan.
- Is e sòcaid air a ghlacadh le cuibhle a th' air `MacSock`, a' toirt `raw_fd`, `domain`, `sock_type` is `AsRawFd`. Chan urrainn an seòrsa seo a shealltainn eadar sreangan, is bidh e a' tilleadh bon-deiseachd aig cur-às.
- Tha `MacBufPool` a' toirt `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` is `mapped_byte_cnt`; tha `MacManagedBuf` a' toirt `len`, `cap`, `is_empty`, `class`, `as_slice`, is a' gnìomhachadh `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` is `SetLen`.
- Tha `MacDriver` a' cur an gnìomh `NetDriver`, a' toirt seachad `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` agus `sock_drop` àbhaisteach. Tha dearbhadair ùra uile air an suidheachadh gu neo-bhk, `FD_CLOEXEC` agus `SO_NOSIGPIPE`, agus a rèir `SockCfg`, cuiridh e a-steach ath-chleachdadh seòlaidhean, `TCP_NODELAY`, còraich sealladh is iarraidh, agus `IPV6_V6ONLY`.
- Sgrìobhadh codach aiteach a-steach do `sin_len` no `sin6_len`; nuair a thèid codach a bhriseadh, dearbhaich e an toiseach gu bheil an fhad gu leòr gus teann-ghnìomh is an t-seòrsa co-fhreaghach a chòmhdach, an uair sin leughaidh e na raointean.

### Siubhal TCP is cur faidhle

- An dèidh `tcp` a chur an sa, tha `MacDriver` a' gnìomhachadh `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` is `tcp_shutdown`.
- Tha `tcp_connect_with` a' cur `connectx` an toiseach is a' cur am pacaidean-toisich a-mach le SYN; nuair a dhì-lèasas an eileagair an gairm, tilleadh gu `connect` àbhaisteach is cur. An dèidh ceangal fo-sheachdail a chrìochnachadh, tha `SO_ERROR` a' sgaradh riuaidh bho dhì-lèas.
- Tha cur is faigh vectarach a' cleachdadh `readv` is `writev`; suas ri 16 `iovec` air a' staig, os cionn sin air an gluais don drutha fo chuingealachadh `IOV_MAX`. Chan eil slighe glan-ghluasad aig `tcp_send_zc` air Darwin, co-ionann ri `tcp_send`.
- Tha `tcp_recv_managed` a' leughadh moladh bayt a bheirear le tachartas-deiseachd, agus nuair a bheir feum air, a' dearbhadh le `FIONREAD` is `MSG_PEEK` aon-uair, an uair sin a' iasgachadh bloc-lòn sa mhìneachd as lugha a rèir a' mholaidh; nuair a dh'fhailligheas am moladh, tilleadh am bloc-lòn is a' dol a còrdadh a-rithist.
- Nuair a thèid `fs` is `tcp` a ghleidheadh còmhla, tha `MacDriver::send_file_fd` is `SendFileDriver::send_file_raw` a' cleachdadh `sendfile` gus earrann-fhadail a ghluasad. Sgrìobhaidh an eileagair àireamh nan bayt air an cur air adhart cuideachd nuair a ghabhail `EAGAIN` no briseadh-comharrach, is thèid an t-eadar-dhealachadh a ghluasad air an dòigh sin; thig iarraidh le fhad nollag air ais gu h-ionnsaichte mus tèid a ghairm.

### Pròiseas-batach UDP is ECN

Feumaidh `udp` a bhith air a chur an sa.

- Tha `MacDriver` a' gnìomhachadh `UdpDriver`, a' toirt a-steach cruth-chothromachadh còrd (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), cur is faigh fo-sheachdail pacaidear is batach (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) is slighe luath neo-bhlocach (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Is e 64 dhàta-phacaid an oir air batach aon-ùine. Tha `recvmsg_x` is `sendmsg_x` air an lorg le `dlsym(RTLD_DEFAULT, ...)` aig a' chiad chleachdadh is air an càch-dealbhachadh a rèir phròiseis; nuair a dhìollaidh an comharra no nuair a thig `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` air ais, tilleadh pacaidear gu `recvmsg` is `sendmsg`. Ma chuireas tu `HIO_MAC_UDP_NO_MSG_X` ann an togal deuchainn, ghabhaidh e slighe-thilleadh a-mhàir gu fìor-thuarg.
- Tha `MsghdrX` air a mhìneachadh a rèir `struct msghdr_x` XNU, is tha dearbhaidhean-linnte a' pinneachadh eadar-dhealachadh gach raon de `msghdr` foillseach is meud is co-thàthchadh an t-slèibh gu an structar sin.
- Tha an taobh-faighinn a' leughadh clàra sruthaidh gach pacaide le `IP_RECVTOS` no `IPV6_RECVTCLASS`, a' gabhail an dà dhà-àireamh ìosal mar phuing-chòd ECN; tha `set_tos_ecn` a' sgrìobhadh `IP_TOS` is `IPV6_TCLASS` fa leth.
- Anns a' chur-batach air sòcaid cheangailte, tha `getpeername` a' leughadh a' chùl-taobh is a' dèanamh coimeas pacaidear; nuair nach eil co-fhreagairt, tuairmse `EISCONN`, gus casg a chur air `sendmsg_x` a bhith a' cur an aite-uiridh an taobh a-muigh gu sàmhchair air an slighe luath cheangailte.
- Gabhaidh `set_gro` an iarraidh ach chan eil e a' cur an gnìomh aonachadh, tha `gso_max_seg` a' tilleadh 1; tha `udp_send_gso` a' toirt gach earrann mar dhàta-phacaid neo-eisimeileach don gairm-batach.

### Sòcaidean raointe Unix

Feumaidh `uds` a bhith air a chur an sa.

- Tha `MacDriver` a' gnìomhachadh `UdsDriver`, a' toirt `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` is `uds_shutdown`.
- Feumaidh an t-slighe a bhith na shlìghe-siostam-fhadail neo-fhalamh: bidh ainmearra sònraichte leis a' chiad bhyt NUL air a dhì-lèas, is bidh earrag NUL taobh a-staigh is an t-slighe le NUL-deireach nach bi a' freagairt ri fhad `sun_path` a' cur mearachd an aon dhòigh; aig a' chodach, sgrìobhadh `sun_len`, aig a bheil fhad a' còmhdach teann-ghnìomh, slighe is NUL-deireach.
- Nuair a bhithear a' faicinn `EADDRINUSE` le `uds_bind`, ceangail a' slighe le lorg-dàta an toiseach: bidh a-mhàir earrannan-seann nach eil ach faidhliche-sòcaid a' tilleadh `ECONNREFUSED` air an toirt air falbh is a' feuchainn a-rithist; bidh sealladair beò, faidhliche àbhaisteach, pasgan is ceangal-riochdail air an cumail sa chumantas.

### Gníomhan faidhle is loidhne-làimh

Feumaidh `fs` a bhith air a chur an sa.

- Tha `MacFile` a' toirt `raw_fd`, `AsRawFd` is `Debug`. Tha an dùsrach air a chumail mar `Rc<OwnedFd>`, tha gnìomhan ann an siubhal a' gleidheadh an clòin fhèin, is an dèidh a dhubhadh a-mach an future is an làmh-dhealbh a chur air falbh, bidh an tè mu dheireadh a' cumail air a dhùnadh.
- Tha `FsPool` air a thòiseachadh le `MacDriver::fs_pool` air fheum. Tha `submit` a' tilleadh `FsFuture`, tha `submit_batch` a' tilleadh `Vec<FsFuture<R>>` air a chur ann an òrdugh an t-àireachaidh, tha am pròthaid gu lèir `(FsOutcome, R)`; tha `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` is `worker_qos` airson ìmrich.
- Tha `FsOp` a' toirt `nop`, `callback`, is structairean cunnracc `read_at`, `write_at` a dh'fheumas an neach-gairme a dheimhinn gun robh an dùsrach is am buaidh beò. Nuair a chaidh an future a chur air falbh a dh'fhaighneachd, gabhaidh comharra dhubhadh a' bhon-fàinne air a' phròiseas; tha an t-uachdar air fhalach ri taobh a' bhon, air a shaoradh leis an t-sreang cridhe aig crìth an tachartais-dealaiche.
- Eadar an cearcall is na sreangan-obrach tha dà fhàinne aon-ghinidheadair aon-choimheadoir le 256 bon, is tha gach innleag a' gabhail sreath-càch 128-byt; ro chòrdadh an t-sreang-obrach is ro gairm a' bhuinn leis an t-sreang cridhe, cuiridh gach aca grèis `SeqCst` an sàs, gus casg a chur air ath-òrdugh sgrìobhadh is luadhadh air ARM64 a bhith a' call an soirsneachaidh. Glacadh panic gnìomh le an t-sreang-obrach is sgaoileadh crìth mhearachd, gus casg a chur air bon-fàinne a bhith air a chall gu bràth.
- Tha `MacDriver` a' cur an gnìomh `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` àbhaisteach, agus `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Chan eil `O_DIRECT` aig Darwin, tha `direct_supported` a' tilleadh fìor, aig fuadaich, caoidh e càch-ghlanadair coitcheann a' dhùsrach le `F_NOCACHE`, bidh dì-lìonadh a' mhìneachaidh sin a' cur fuadaich air falbh; chan eil `no_cache` a' cur ach feum air càch a dhùnadh. Tha leughadh is sgrìobhadh àbhaisteach air an cur don t-sreang-obrach le `pread` is `pwrite` fa leth, le fhad aon-ùine gun a bhith os cionn `i32::MAX`; bidh làmh-dhealbh le `O_APPEND` a' cleachdadh `write` seach `pwrite`, oir bidh XNU a' cur fàilte air ciall-cuir-ri air `pwrite`.
- Tha `SyncMode::Data` is `SyncMode::Barrier` de `file_sync` a' cleachdadh `F_BARRIERFSYNC`, tha `SyncMode::Full` a' cleachdadh `F_FULLFSYNC`; nuair nach eil an tomh a' cur taic ris an taigheadh iomchaidh, tilleadh gu `fsync`. Tha `fs_sync_dir` a' fuasgladh pasgan le `O_DIRECTORY` is a' cur `F_FULLFSYNC` an sàs.
- Tha `file_alloc` a' cleachdadh `F_PREALLOCATE` is `F_PEOFPOSMODE` gus àite a chumail gu deireadh-stèidh, a' cur gu math a-rèir an toiseach, nuair a dh'fhailligheas, a' toirt air falbh an t-suidheachadh is a' feuchainn a-rithist; tha `file_advise` a' cleachdadh `F_RDAHEAD` gus leughadh-ro-àirde a chur air no dheth, tha `Advise::DontNeed` a' tilleadh sa bhad.

### Togal eadar-dhèanta neo-macOS

Air spèiridhean neo-macOS, chan eil modulan drìbhear, lìonra is faidhliche air an cur an sàs, chan eil ach `MacError` is `From<MacError> for io::Error` air an toirt a-mach, is chan eil an t-modul `platform` ann. Mar sin faodaidh an t-aghaidh-obrach gu h-àrd crìochnachadh compalachd is sgrùdadh eadar-phlataform air Linux, Windows is comharran eile.
