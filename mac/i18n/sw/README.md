[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Mfumo wa nyuma wa macOS wa wakati wa utekelezaji wa hio, uliotekelezwa moja kwa moja kulingana na kiolesura `kevent64` cha `kqueue`, unaotoa usimamizi wa topolojia na ubora wa huduma, kuamsha kati ya nyuzi, uhifadhi wa utayari wa soketi kwenye akiba, TCP, UDP, soketi za kikoa cha Unix na dimbwi la faili linaloanzishwa inapohitajika kwa mzunguko wa utekelezaji wa msingi mmoja.

macOS haina `eventfd`, wala haiwezi kuanzisha kuwasilisha kwa operesheni zisizolingana kwenye soketi. `hio_mac` huendesha mzunguko kwa kielezelezi kimoja cha `kqueue`; kuwasilisha, kukusanya matokeo na kuamsha vyote huunganishwa katika njia ile ile. Faili za kawaida haziwezi kuendeshwa na `kqueue`, kwa hivyo hupokelezwa kwa nyuzi za dimbwi la faili linaloanzishwa inapohitajika.

## Vipengele vya msingi

- Mzunguko wa tukio wa desriptia moja: wasilisho, ukuzaji na uthawishaji hutumia `kqueue` moja; mabadiliko hupakia kwa kikundi cha 128 kwa kiini na kusoma taarifa ya `EV_ERROR`, na kizuizi cha kikundi cha matukio ni 128 pia.
- Utayari unaozinduliwa na kingo: inapochukuliwa kwa mara ya kwanza, `EVFILT_READ` na `EVFILT_WRITE` (`EV_CLEAR`) huhifadhiwa kwa muda, kisha usajili huwasilishwa kwa makundi katika mzunguko unaofuata wa `submit_wait`; wakati wa kutuma na kupokea katika hali imara, mabadiliko hayawasilishwi tena. Kila soketi huunganishwa moja kwa moja na akiba ya msingi mmoja ya `Rc<SockReady>`, na njia ya moto haina kufuli.
- Uthawishaji kati ya nyuzi: `MacWake` hutia alama ya uawaki ya pamoja na `EVFILT_USER` iliyoelezwa; mzunguko unaolinganishwa ukienda hufanyiwa alama peke yake, na ukiwa uamesamaki au ukitaka kusamaka ndipo anaruka kwenye kiini kwa `NOTE_TRIGGER`.
- Uwekaji wa ubora-huduma: `MacTopo` hutafsiri kiini vya ufanisi na vya ufanisi-kifupi kutoka `hw.perflevel*`, unapoweka hutengeneza daraja la ubora-huduma la `pthread`, na kuongeza ishara ya ushawishi wa hifadhi ya Mach.
- Dimbwi la diski la hiari: `FsPool` huanzishwa wakati wa operesheni ya kwanza ya faili, na nyuzi za kazi hupangwa kwenye misingi ya utendaji kwa `QOS_CLASS_USER_INITIATED`, ili kuzuia milipuko ya operesheni zinazolingana isipate ucheleweshaji wa kuamsha kati ya makundi ya misingi. Msingi mkuu na nyuzi za kazi huingiana kupitia pete mbili za mtayarishaji mmoja na mteja mmoja zilizopangiliwa kwa baiti 128; nafasi za pete hupunguzwa ili ziwe katika mstari mmoja wa akiba (`FsOp` ≤ baiti 48, `SubJob` na `DoneJob` ≤ baiti 64), na visanduku visivyotumika vya `OpenPath` na `IovSet` hurudishwa dimbwini ili kutumika tena.
- Uharibifu unaolingana: `Drop` ya `MacFile` na `MacSock` hutumia moja kwa moja `file_drop` / `sock_drop` chaguomsingi ili kuachilia vielezelezi na usajili wa utayari kwenye thread inayotoa wito; haitengenezi kazi, wala haititegemei mzunguko kuwa unaendeshwa.
- Vipengele vilivyang'au: `net`, `tcp`, `udp`, `uds`, `fs` kila moja inasimamiwa kwa kichwa chake, na misingi inayoingiliwa inavyohitajika.

## Usimamizi wa vipengele

| Jina la Sifa     | Huanzisishwa Pamoja | Uwezo Mpya                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Sifa tupu ya msingi | Hakuna       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Hakuna       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, jedwali la ukooshaji wa socket                                |
| `tcp`      | `net`    | Utekelezo wa `TcpDriver`, kujenga muunganisho kwa `connectx`, kusongwa na kutuma kwa vekta, kupokea pakiti iliyodhibitiwa kulingana na dalili za `kevent64_s::data`                    |
| `udp`      | `net`    | Utekelezo wa `UdpDriver`, kusongwa na kutuma pakiti 64 kwa kundi, kusongwa na kutuma ECN, uhakiki wa mwisho wa socket iliyounganishwa                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (kusafirishwa kwa atomiki kwa mvutano nyingi za `SCM_RIGHTS`)                                    |
| `fs`       | Hakuna       | `MacFile`, `FsOp`, `FsPool`, faili zote zisizo za panga na `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | Hakuna       | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/maabara) na `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Hakuna       | `ShmDriver` na `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Hakuna       | `ProcSpawnDriver` (urithi wa orodha ya idhini ya `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Hakuna       | `TtyDriver` na `MacRawGuard`                                                                         |
| `signal`   | Hakuna       | `SignalDriver` na `MacSignal` (`EVFILT_SIGNAL`)                                                     |

Kwa `fs` na `tcp` zikiwazi pamoja, `MacDriver` inatewekeza ziada `SendFileDriver`, ikipeleka kanda za faili kwenye socket kupitia `sendfile` ya Darwin.

## Mpangilio wa faili

- `src/lib.rs`: mpangilio wa moduli, usimamizi wa vipengele na usafirishaji wa umma kutoka rasimu ya crate.
- `src/error.rs`: `MacError` na mabadiliko hadi `io::Error`.
- `src/topo.rs`: uchanganuzi wa topolojia ya `MacTopo` na uwekaji wa ubora-huduma, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: alama ya uawaki ya pamoja na utewekezaji wa uthawishaji wa `EVFILT_USER` `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` na mzunguko wa tukio la `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, uchanganuzi wa mawiano ya socket na kusubiri ujasiri.
- `src/tcp.rs`: `TcpDriver`, uunganisho wa `connectx`, kupokea na kutuma kwa vekta, kupokea kwa usimamizi na `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, ushawishi wa kikundi wa `recvmsg_x`/`sendmsg_x` na urejeshaji kwa datagramu kwa datagramu.
- `src/uds.rs`: `UdsDriver`, uchanganuzi wa mawiano ya eneo la Unix na urejeshaji wa njia za zamani.
- `src/fs_pool.rs`: `FsPool`, mzinga wa mtandaji-mmoja mtumiaji-mmoja, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` na `SendFileDriver`.
- `examples/wake_cancel.rs`: mifano ya uthawishaji kati ya nyuzi, kutoa kwa msaada, wasilisho ya kushikamana na urejeshaji wa usitawahi.

## Matumizi na kioo

Sweli kamili inayoelezewa hapa chini inalingana na `examples/wake_cancel.rs`:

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

### Draiwa ya msingi na uthawishaji kati ya nyuzi

- `MacPlatform` inatewekeza `Platform`, `probe_topo` inarudisha `MacTopo`, `new_driver` inatengeneza `Rc<MacDriver>` iliyoandikishwa kwenye nyuzi ya sasa na `MacWake` inayoweza kusafirishwa kati ya nyuzi. `MacDriver::new` ni sawa na kutumika.
- `MacDriver` inatewekeza `IoDriver`, ikiwa na `flush_submit`, `submit_wait`, `reclaim_idle` na `local_wake`. `submit_wait(None)` inasubiri kumaliza, uthawishaji au ishara, `Some(d)` inaweka muda wa kusubiri; muda wa kusubiri unaotimia `i32::MAX` sekunde unakatiwa.
- `MacDriver` ina pia `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` na `register_aux_drain`. Baada ya kufungua `net`, inatoa `ready_live_cnt`, `ready_seg_cnt`; baada ya kufungua `fs`, inatoa `fs_pool_started` na `fs_pool`.
- `AuxDrain::drain` inarudisha idadi ya ala zilizoendeshwa katika ziki hii. `submit_wait` hutoa chanzo kilichoelezwa mara moja kabla ya kusamaka na mara moja baada ya kurudisha, hivyo ala zilizotumwa na kiini haihitaji kusubiri taimu, ala zilizotumwa na nyuzi nyingine zinateremka pamoja na uthawishaji.
- `MacWake` inatewekeza `RemoteWake`, `wake` inaweza kupigwa kwa nyuzi yoyote. Baada ya kufunga handle, kupiga hufanya kazi tupu; mzunguko unaolinganishwa ukienda hutengeneza alama ya pamoja peke yake, na ukiwa usitawahi ndipo anashusha `EVFILT_USER`.

### Utambuzi wa topolojia na saa

- `MacTopo` inatewekeza `Topology`, inasoma `hw.nperflevels` pamoja na `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, ikiamuru kiini cha ngazi sifuri kama kiini cha ufanisi na zote nyingine kama kiini cha ufanisi-kifupi; ukimelala mti huo, inarejea kwenye `hw.logicalcpu`, `hw.ncpu` na `hw.physicalcpu`.
- `pin_current` inaweka `QOS_CLASS_USER_INTERACTIVE` au `QOS_CLASS_UTILITY` kulingana na aina ya kiini, na kuandika ishara ya ushawishi wa hifadhi kwa `thread_affinity_policy`; `pin_verify` inasoma tena sera ya ushawishi, kiini kikiwa haitumii utafutaji inatumia ishara ya ubora-huduma ya nyuzi yake.
- `MacClock` inatewekeza `Clock`, `now_ns` na `mono_now_ns` zote zinasoma `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Saa hii inatoa na commpage, ushakiki hauingii katika kwito la mfumo, na inaendelea kuwa ya utulivu katika maisha ya mchakato.
- Moduli ya `platform` inapatikana tu katika ujenzi wa macOS, `IS_NATIVE` ni ukweli daima.

### Socket za jumla na vikundi vya kumbukumbu

Inahitaji kipengele cha `net` kufunguliwa.

- `UnboundSock` inafunga desriptia ambayo bado haijatoa kwa mzunguko fulani, inatewekeza `AsRawFd` na `AsFd`, inaweza kutumika `domain`, `sock_type` kuona familia ya protokoli na aina, na kusafirishwa kwa thamani kati ya kiini.
- `MacSock` ni socket iliyochukuliwa na mzunguko, inayoanza `raw_fd`, `domain`, `sock_type` na `AsRawFd`. Aina hii haiwezi kusafirishwa kati ya nyuzi, unapozima inarudisha nafasi ya ujasiri.
- `MacBufPool` inatoa `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` na `mapped_byte_cnt`; `MacManagedBuf` inatoa `len`, `cap`, `is_empty`, `class`, `as_slice`, na inatewekeza `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` na `SetLen`.
- `MacDriver` hutekeleza `NetDriver`, na hutoa `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` na `sock_drop` chaguomsingi. Vielezelezi vipya huwekwa kwa njia isiyozuia, pamoja na `FD_CLOEXEC` na `SO_NOSIGPIPE`, na kulingana na `SockCfg` hutumia matumizi tena ya anwani, `TCP_NODELAY`, vihifadhi vya kutuma na kupokea, na `IPV6_V6ONLY`.
- Uchanganuzi wa anwani unandika `sin_len` au `sin6_len`; wakati wa kufuta maelezo kwanza hutathminiwa urefu kweli unafikisha familia ya anwani na aina inayolingana, kisha vidonda vinakaswa.

### Usafirishaji wa TCP na kutuma faili

- Baada ya kufungua kipengele cha `tcp`, `MacDriver` inatewekeza `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` na `tcp_shutdown`.
- `tcp_connect_with` hupendelea kupiga `connectx` na kutuma datagramu ya kwanza pamoja na SYN; kiini chikikataa, inarejea kwa `connect` ya kawaida pamoja na kutuma. Baada ya uunganisho wa asynkroni kukamilika, `SO_ERROR` hutofautisha mafanikio na kukanushwa.
- Kupokea na kutuma kwa vekta hutumia `readv` na `writev`; `iovec` 16 au chini zinawekwa juu ya stack, zikizidi zinasafirishwa kwenye heap na kuingizwa na `IOV_MAX`. `tcp_send_zc` kwenye Darwin haina njia ya usakili-sifuri, inafanana na `tcp_send`.
- `tcp_recv_managed` inasoma ishara ya baiti iliyoleta na tukio la ujasiri, wakati inahitajika hutumia `FIONREAD` na mara moja `MSG_PEEK` kutathmini, kisha kutumia sehemu ndogo zaidi kutoka kwa pouli; ishara kikaangamizwa inarejesha sehemu na kusubiri tena.
- Kwa `fs` na `tcp` zikiwazi pamoja, `MacDriver::send_file_fd` na `SendFileDriver::send_file_raw` hutumia `sendfile` kuboheza kanda za faili. Kiini kikiwa na `EAGAIN` au kumzimwa kwa ishara huleta idadi ya baiti zilizosogeza, mzunguko husonga nafasi kulingana na hivyo; ombi la urefu sifuri linarudisha mara moja kabla ya kupiga.

### Ushawishi wa kikundi wa UDP na ECN

Inahitaji kipengele cha `udp` kufunguliwa.

- `MacDriver` inatewekeza `UdpDriver`, ikiwa na usanidi wa synkroni (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), kupokea na kutuma kwa asynkroni kwa datagramu moja na kwa kikundi (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) na njia za harisa zisizosubiri (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Kizuizi cha kikundi kimoja ni datagramu 64. `recvmsg_x` na `sendmsg_x` huteuzwa kwa `dlsym(RTLD_DEFAULT, ...)` mara ya kwanza zinapotumiwa na kuhifadhiwa kwa mchakato; kiambishi kikiwa kisipo wazi au kikiwa linarudisha `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, inarejea kwa `recvmsg` na `sendmsg` kwa datagramu kwa datagramu. Ujenzi wa ukaguzi kukiwa na `HIO_MAC_UDP_NO_MSG_X` unalazimisha njia ya urejeshaji.
- `MsghdrX` imeelezwa kulingana na `struct msghdr_x` ya XNU, ukweli wa ujenzi huingiza nafasi ya kila vidonda vya `msghdr` iliyo wazi na ukubwa na mlinganyo wa jumla kwenye muundo huo.
- Muhudhiriti hupasua daraja la mtiririko kwa kila datagramu kupitia `IP_RECVTOS` au `IPV6_RECVTCLASS`, kushambuta tarajimu mbili za chini kama enzi la ECN; `set_tos_ecn` inandika `IP_TOS` na `IPV6_TCLASS` tofauti.
- Kutumia kwa kikundi cha socket iliyounganishwa kwanza husoma mshiriki kupitia `getpeername` na kulinganisha kwa kila datagramu, ukiwa halingani unaruhusu `EISCONN`, kizuia `sendmsg_x` kukiwa na kusahau enzi la maeneo bila sauti njia ya haraka ya uunganisho.
- `set_gro` hupokea ombi lakini haina uunganisho, `gso_max_seg` inarudisha 1; `udp_send_gso` inatoa kila sehemu kama datagramu huria kwa utumiaji wa kikundi.

### Socket za eneo la Unix

Inahitaji kipengele cha `uds` kufunguliwa.

- `MacDriver` inatewekeza `UdsDriver`, ikitoa `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` na `uds_shutdown`.
- Njia lazima iwe njia ya mfumo wa faili isiwe tupu: jina la dhana lenye baiti ya kwanza NUL linaaibwa, NUL ya ndani na urefu wa njia na NUL ya mwisho isifikii `sun_path` linaaibiwa pia; wakati wa kuchanganua inandikwa `sun_len`, urefu unafikisha familia ya anwani, njia na NUL ya mwisho.
- `uds_bind` ikikuta `EADDRINUSE` huanza kupiga probi ya datagramu kwenye njia hiyo: taja la zamani bado likiwa faili ya socket na lilarudisha `ECONNREFUSED` ndilo litachukiwa na kutarajiwa tena, waangalizi haijai, faili za kawaida, saru na viungo vya sanamu vinabaki kama zimekabiliwa.

### Kazi za faili na pouli ya disk

Inahitaji kipengele cha `fs` kufunguliwa.

- `MacFile` inatoa `raw_fd`, `AsRawFd` na `Debug`. Desriptia huhifadhiwa kwa `Rc<OwnedFd>`, kazi inayoenda huleta nakala yake, baada ya kufuta future na kuondoa handle bado mwenyewe wa mwisho anayufunga.
- `FsPool` hufunguliwa inavyohitajika kwa `MacDriver::fs_pool`. `submit` inarudisha `FsFuture`, `submit_batch` inarudisha `Vec<FsFuture<R>>` iliyopangwa kulingana na mpangilio wa kuingiza, matokeo yake yote ni `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` na `worker_qos` hutumika kwa uangalizi.
- `FsOp` inatoa `nop`, `callback`, na maboko hatari `read_at`, `write_at` yanayolazimisha mtumiaji kuhakikisha desriptia na kikundi havikatiwa. Future ikikataliwa mapema, inachoka kwa alama ya kufuta ya nafasi ya mzinga, mzigo uliokataliwa unasimama kando ya nafasi, na kiini kinakaa wakati wa kutoa tukio la kumaliza.
- Kati ya kiini na nyuzi za kazi ni mizinga miwili ya nafasi 256 ya mtandaji-mmoja mtumiaji-mmoja, index zote mbili zikiangalia mstari mmoja wa hifadhi ya baiti 128; nyuzi za kazi kabla ya kusamaka na kiini kabla ya kufunga alama zote hufanya `SeqCst` kizuizi, kuzuia mabadiliko ya kuandika na kusoma kwenye ARM64 kupoteza uthawishaji. Nyuzi za kazi zinachukua mshuka wa kazi na kutoa kumaliza la kosa, kuzuia nafasi ya mzinga kupotea milele.
- `MacDriver` hutekeleza `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` chaguomsingi, pamoja na `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` na `fs_read_dir`.
- Darwin haina `O_DIRECT`, `direct_supported` inarudisha ukweli, wakati wa kufungua hutumia `F_NOCACHE` kufunga hifadhi ya kikundi cha pamoja ya desriptia hiyo, kukanusha ishara hii kitasababisha kufungua kushindwa; `no_cache` inatafuta tu kufunga hifadhi. Kusoma na kuandika za kawaida zinatumiwa kwa `pread` na `pwrite` kwa nyuzi za kazi, urefu wa wakati mmoja hauzidi `i32::MAX`; handle yenye `O_APPEND` hufafanua kwa `write`, kwa sababu XNU hutoa maana ya kuongeza kwenye `pwrite`.
- `file_sync` ya `SyncMode::Data` na `SyncMode::Barrier` hutumia `F_BARRIERFSYNC`, `SyncMode::Full` hutumia `F_FULLFSYNC`; drive isipotii amri inayolingana inarejea kwenye `fsync`. `fs_sync_dir` inafungua saru kwa `O_DIRECTORY` kisha kufanya `F_FULLFSYNC`.
- `file_alloc` hutumia `F_PREALLOCATE` na `F_PEOFPOSMODE` kuhifadhi hadi mwisho wa lengo, kwanza inahitaji mwingiliano, ikitokosa inaondoa mwingiliano na jaribu tena; `file_advise` hutumia `F_RDAHEAD` kufungua na kufunga kusoma kwa mpangilio, `Advise::DontNeed` inarudisha mara moja.

### Ujenzi wa kupita kwa utendaji isitosi macOS

Chini ya lengo lisilosisi macOS, moduli za draiwa, mtandao na faili hazijengwe, huzalishwa `MacError` na `From<MacError> for io::Error` peke yake, moduli ya `platform` haipo pia. Maeneo ya juu kwa hiyo yanaweza kumaliza ujenzi na ukaguzi wa kupita kwa utendaji katika mazingira kama Linux, Windows na nyingine.
