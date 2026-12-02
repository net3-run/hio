# hio_mac

Hifadhi ya macOS ya runtime ya hio, iliyojengwa moja kwa moja kwenye kijamii cha `kevent64` cha `kqueue`, ikiwa na uwezo wa kutoa usimamizi wa topolojia na daraja la huduma, kutawala kupitia nyuzi, hifadhi ya uandaa wa socket, TCP, UDP, socket za domain za Unix, na punzi ya faili inayozindulishwa kwa mahitaji.

macOS haina `eventfd`, wala haiwezi kufanya kutuma kwa asynchrone kwa socket. `hio_mac` inatumia muambizi mmoja wa `kqueue` kubeba mzunguko; kutuma, ukuzaji, na kutawala zote zinagubikizwa kwenye njia moja; faili za kawaida hazizinduliwi na `kqueue`, hazichukuliwe na nyuzi za punzi ya faili inayozindulishwa kwa mahitaji.

## Vipengele vya msingi

- Mzunguko wa tukio wa desriptia moja: wasilisho, ukuzaji na uthawishaji hutumia `kqueue` moja; mabadiliko hupakia kwa kikundi cha 128 kwa kiini na kusoma taarifa ya `EV_ERROR`, na kizuizi cha kikundi cha matukio ni 128 pia.
- Uandaa wa uongoja: wakati wa kuamua kwa mara ya kwanza, `EVFILT_READ` na `EVFILT_WRITE` (`EV_CLEAR`) huwekwa mahali pale, zikitumwa kwa kikundi kwenye mzunguko unaofuata wa `submit_wait`; katika hali ya wastani, kutuma na kupokea havisubiri tenya mabadiliko; hifadhi ya mzunguko inavuta `hio_reactor::Sock` ya injini ya pamoja, inayoungana moja kwa moja na hifadhi ya kiini kimoja cha `Rc<SockReady>`, njia ya joto haina kilio. Baada ya kutuma kufanikiwa, `set_registered(true)` hufungwa moja kwa moja kulingana na awali iliyotumwa, `udata` haijifungwi tena na jumba la taarifa halijichunguzwi; gharama ya alama za kichujio cha jozi haiathiriwi na urefu wa mabadiliko; awali iliyotumwa inasukumiwa kwa mshauri wa `change_head`, mwisho haihamishiwi tena. Awaali inakatali katikati ya jozi, jozi hiyo hubaki ilisubiriwa na kupunguzwa kwa idadi iliyotumwa tu; kuachiliwa kwa socket huweka alama ya msitima kwa mabadiliko yake na kuondoa vitu vilisubiriwa vinavyolingana, mwisho husindwa mara moja kwenye kutuma lijuu, na hakutengenezwa upya la takwimu nyingine kwa kila socket.
- Utengano wa kutoa uongoja: mwamba wa muambizi unaogodolewa kwa mzunguko unaofungwa, vitu vya kutoa hugurushiwa na kuwekwa katika ratiba kulingana na mzunguko unaouawa; kila mzunguko huchukua kikundi chake tu, vitu vya kutoa vilisubiriwa vya mizunguko mingine hawashiriki katika kuchunguza, na vikundi vya mizunguko iliyotoweka hutolewa kwa pamoja na mshikiliaji huu kabla ya mnying'ono kumaliza.
- Mwenendo wa ukurasa wa msingi na usawazishaji: hifadhi ya kikundi cha `getattrlistbulk` inarungishwa juu kwa `hio_buf::page_byte()`, taarifa ya ukingo zinagonga ukurasa wa msingi wakati `statfs` haireporti ukubwa wa bloki; sehemu ya `F_PREALLOCATE` inarungishwa nje kwa `hio_buf::io_align()` (ukurasa wa msingi si chini ya 4 KiB), 4 KiB haishughulikiwi tena kama ukubwa wa ukurasa wa Apple Silicon.
- Uthawishaji kati ya nyuzi: `MacWake` hutia alama ya uawaki ya pamoja na `EVFILT_USER` iliyoelezwa; mzunguko unaolinganishwa ukienda hufanyiwa alama peke yake, na ukiwa uamesamaki au ukitaka kusamaka ndipo anaruka kwenye kiini kwa `NOTE_TRIGGER`.
- Uwekaji wa daraja la huduma: `MacTopo` inajaza kiini cha ufanisi na kiini cha ufanisi kutoka `hw.perflevel*`, ikawaacha daraja la huduma la `pthread` wakati wa uwekaji, na kuongeza maelekezo ya ufadhili wa hifadhi ya Mach; mzunguko wa matukio huchukua `QOS_CLASS_USER_INTERACTIVE`, nyuzi za utendaji zinazorudisha zinaweza kuchukua `QOS_CLASS_UTILITY` kupitia `background_worker_init`, mnying'ono akikataa daraja linalorithiwa linabaki tu; daraja la worker ya punzi ya diski linajadiliwa na `hio_fsblock` yenyewe.
- Punzi ya diski ya hiari: `hio_fsblock::FsPool` inanzindulishwa wakati wa utendaji wa kwanza wa faili, nyuzi za utendaji zikijaa kiini cha ufanisi kwa `QOS_CLASS_USER_INITIATED`, ikikabiliana na upungufu wa kutawala kupitia makundi kwa mabadiliko ya shidhidi; kiini na nyuzi za utendaji hubadilishana kwenye zaha mbili za kizalizi mmoja na mtumiaji mmoja zilizosawazishwa kwa baiti 128, nafasi za zaha zinazozuiliwa kwenye mstari mmoja wa hifadhi (`FsOp` ≤ baiti 48, `SubJob` na `DoneJob` ≤ baiti 64), sanduku za `OpenPath` na `IovSet` zilizo wazi zinarejea kwenye punzi kwa kutumwa tena.
- Uharibifu unaolingana: `Drop` ya `MacFile` na `MacSock` hutumia moja kwa moja `file_drop` / `sock_drop` chaguomsingi ili kuachilia vielezelezi na usajili wa utayari kwenye thread inayotoa wito; haitengenezi kazi, wala haititegemei mzunguko kuwa unaendeshwa.
- Vipengele vilivyang'au: `net`, `tcp`, `udp`, `uds`, `fs` kila moja inasimamiwa kwa kichwa chake, na misingi inayoingiliwa inavyohitajika.

## Usimamizi wa vipengele

| Jina la Sifa     | Huanzisishwa Pamoja | Uwezo Mpya                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Ustadi wa chanzo wa sasa | Hakuna       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Hakuna       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, jumba la uandaa la pamoja la `hio_reactor`                    |
| `tcp`      | `net`    | Utekelezo wa `TcpDriver`, kujenga muunganisho kwa `connectx`, kusongwa na kutuma kwa vekta, kupokea pakiti iliyodhibitiwa kulingana na dalili za `kevent64_s::data`                    |
| `udp`      | `net`    | Utekelezo wa `UdpDriver`, kusongwa na kutuma pakiti 64 kwa kundi, kusongwa na kutuma ECN, uhakiki wa mwisho wa socket iliyounganishwa                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (kusafirishwa kwa atomiki kwa mvutano nyingi za `SCM_RIGHTS`)                                    |
| `fs`       | Hakuna       | `MacFile`, `FsOp`/`FsPool` ya `hio_fsblock`, faili za asynchrone zote na `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Hakuna       | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/maabara) na `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Hakuna       | `ShmDriver` na `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Hakuna       | `ProcSpawnDriver` (urithi wa orodha ya idhini ya `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Hakuna       | `TtyDriver` na `MacRawGuard`                                                                         |
| `signal`   | Hakuna       | `SignalDriver` na `MacSignal` (`EVFILT_SIGNAL`)                                                     |

Kwa `fs` na `tcp` zikiwazi pamoja, `MacDriver` inatewekeza ziada `SendFileDriver`, ikipeleka kanda za faili kwenye socket kupitia `sendfile` ya Darwin.

## Mpangilio wa faili

- `src/lib.rs`: mpangilio wa moduli, usimamizi wa vipengele na usafirishaji wa umma kutoka rasimu ya crate.
- `src/tune.rs`: Usambazaji usiotegemea jimbo: kufikisha daraja la huduma, kugawanya muda wa kusubiri kwa kizungu, kugawanya sehemu za `io_align` na kurejea kwa kujadilisha, inaweza kufanywa kwa kichezo cha kipekee kwenye mwenyekiti usio Darwin.
- `src/topo.rs`: Uchambuzi wa topolojia ya `MacTopo` na uwekaji wa daraja la huduma, kujadilisha ukurasa wa msingi na nishati ya chini, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: alama ya uawaki ya pamoja na utewekezaji wa uthawishaji wa `EVFILT_USER` `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` na mzunguko wa matukio wa `kevent64`, hali ya uandaa ya pamoja `ReactorInner`; orodha ya mahali pale inatumia mshauri wa `change_head` na alama za msitima kuondoa kuhamisha kwa kila socket, kumbusho ya kuondoa ya msaada hutumia tena `hio_posix::aux`.
- `src/watch.rs`: Ujumuisho wa `WatchDriver` kwa kufuatilia saraka, kuondoka kwa mabadiliko na muambizi wa nyoo; jumba la nafasi linatumia tena `hio_slab::GenSlab`, alama ya kufuatilia inahifadhi nyuso juu za alama ya watch.
- `src/net.rs`: Ujumuisho wa `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, pamoja na mgeuzi wa `NetDriver` / `NetStdDriver` kwenda injini ya pamoja.
- `src/tcp.rs`: Mgeuzi wa `TcpDriver`, kuunda muunganisho wa `connectx`, kutuma kwa `sendfile` na `writev` ya `StreamVecHost` kwa usambishaji.
- `src/udp.rs`: Mgeuzi wa `UdpDriver` na usambishaji wa kikundi wa `recvmsg_x`/`sendmsg_x` ya `UdpBatchHost` na kurejea kwa pakeje kwa pakeje.
- `src/uds.rs`: Mgeuzi wa `UdsDriver`; anwani za domain za Unix, uunganishaji na uokoleaji wa njia zamani hutolewa na injini ya pamoja na `hio_posix::uds`.
- `src/fs.rs`: Hifadhi ya `MacFile` isiyo na wazi, uunganishaji wa `FsBlockHost`, mgeuzi wa `FsDriver` na `SendFileDriver`; `file_alloc` ingawanya sehemu kwa `io_align` kabla ya kupa punzi ya diski, punzi ya diski na utendaji wa faili za kawaida zinatoka `hio_fsblock`, msaada wa faili wa POSIX unatoka `hio_posix`.
- `src/fs_bulk.rs`: Uchunguzi wa kikundi wa `getattrlistbulk` na kusoma taarifa ya ukingo wa `FsBulkDirDriver`; hifadhi ya kikundi ingawanywa juu kwa ukurasa wa msingi.
- `src/mount.rs`: Picha ya orodha ya uunganishaji na muungano tofauti ya `EVFILT_FS` + `getfsstat` (kutumia tena `hio_trait::diff_mount_li`, mabadiliko ya baki na jumla hayingilii kama uunganisho upya); nafasi za hifadhi zinatumia tena `hio_slab::GenSlab`, ukubwa wa bloki ya ukingo ukikosa, inagonga `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: mifano ya uthawishaji kati ya nyuzi, kutoa kwa msaada, wasilisho ya kushikamana na urejeshaji wa usitawahi.

## Matumizi na kioo

Sweli kamili inayoelezewa hapa chini inalingana na `examples/wake_cancel.rs`:

```rust
//! Kutawala kupitia nyuzi, kuondoa kwa msaada na kutuma kwa awali kwenye mzunguko mmoja wa matukio ya macOS.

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

  /// Muda wa demonstrasheni ambao mtumaji anakuruhusiwa kufanya.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Mwisho kati ya kutawala mbili kutoka mtumaji.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Kikomo kifupi cha muda wa kuondoa demonstrasheni.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Idadi ya vitu mzalishi anakitoa kwa kila kutawala.
  const ITEM_CNT: usize = 3;

  /// Chanzo cha msaada ambao mzunguko huondoa kabla na baada ya kila subiri.
  struct DrainHook {
    /// Idadi ya vitu mzalishi anakitoa lakini mzunguko hujatoa bado.
    pending: Arc<AtomicUsize>,
    /// Idadi ya vitu ambazo hii mshikio hutoa ndani ya maisha ya mzunguko.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Fanya demonstrasheni.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS haitoshi idadi ya nyuzi, hivyo uwekaji humtakia daraja la huduma la kiini ilichochaguliwa,
    // na kuweka maelekezo ya ufadhili wa hifadhi ya Mach kwenye upande.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Mzunguko unashika rejafee dhaifu tu; chanzo linasimamia maisha yake yenyewe.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Mshikiliaji wa kawaida wa OS hawezi mzunguko, hivyo huongeza tu hesabu ya kutawala,
    // na kutoa kazi kwa kuondoa kwa msaada.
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
    // Kutawala linalofika kabla mzunguko uendelee kuwa wazi, halikuwa na matukio ya mnying'ono
    // itakuwa mzunguko unaofuata si uchunguzi usio na mnying'ono, hivyo mtumizi hushikilia kutawala hadi tukio la kutawala litushe.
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

    // Ujenzi wa msingi hauweki mabadiliko yoyote ya mnying'ono, hivyo kufumua hakutoi chochote.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Usimamizi wa wakati unaorudi baada ya saa kupita ingawa haijamaliza.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Uokoleaji wa wazi hutolea hifadhi zilizobaki za mabadiliko ya shidhidi.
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

- `MacPlatform` inajumlisha `Platform`, `probe_topo` inarudisha `MacTopo`, `new_driver` inaunda `Rc<MacDriver>` iliyounganishwa na mshikiliaji wa sasa na `MacWake` inayoweza kupitishwa kupitia nyuzi, na kufanya kila inayowezeka kuziba mshikiliaji wa sasa kama `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` inatumika kwa ulinganifu; `new_with_tick` inakataa kizungu cha kusubiri moja kwa moja.
- `MacDriver` inajumlisha `IoDriver`, inatoa `flush_submit`, `submit_wait`, `reclaim_idle` na `local_wake`. `submit_wait(None)` inasubiri hadi kamisho, kutawala au ishara, `Some(d)` inakataa muda wa kusubiri; baada ya kuweka kizungu, usubiri usio sifuri unarungishwa juu kwenye kizungu hicho, kizungu kilichowekwa au usubiri sifuri unashikilia muda asilia, muda wa kusimama unaofikia `i32::MAX` sekunde utakataliwa.
- `MacDriver` ina `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` na `register_aux_drain` pia. Baada ya kuwasha `net` inatoa `ready_live_cnt`, `ready_seg_cnt`; baada ya kuwasha `fs` inatoa `fs_pool_started` na `fs_pool`.
- `AuxDrain::drain` inarudisha idadi ya ala zilizoendeshwa katika ziki hii. `submit_wait` hutoa chanzo kilichoelezwa mara moja kabla ya kusamaka na mara moja baada ya kurudisha, hivyo ala zilizotumwa na kiini haihitaji kusubiri taimu, ala zilizotumwa na nyuzi nyingine zinateremka pamoja na uthawishaji.
- `MacWake` inatewekeza `RemoteWake`, `wake` inaweza kupigwa kwa nyuzi yoyote. Baada ya kufunga handle, kupiga hufanya kazi tupu; mzunguko unaolinganishwa ukienda hutengeneza alama ya pamoja peke yake, na ukiwa usitawahi ndipo anashusha `EVFILT_USER`.

### Utambuzi wa topolojia na saa

- `MacTopo` inatewekeza `Topology`, inasoma `hw.nperflevels` pamoja na `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, ikiamuru kiini cha ngazi sifuri kama kiini cha ufanisi na zote nyingine kama kiini cha ufanisi-kifupi; ukimelala mti huo, inarejea kwenye `hw.logicalcpu`, `hw.ncpu` na `hw.physicalcpu`.
- `pin_current` inaweka `QOS_CLASS_USER_INTERACTIVE` au `QOS_CLASS_UTILITY` kulingana na aina ya kiini, na kuandika ishara ya ushawishi wa hifadhi kwa `thread_affinity_policy`; `pin_verify` inasoma tena sera ya ushawishi, kiini kikiwa haitumii utafutaji inatumia ishara ya ubora-huduma ya nyuzi yake.
- `probe_page_byte` inasoma `hw.pagesize` kwa utajiri, ikiwa imeshindwa inagonga `hio_buf::page_byte()`, baadaye 4 KiB; `probe_low_power` inasoma `HIO_LOW_POWER` tu, isipokuwa au ni `0` ni `false`, haiwezi kuwasha uchakani wa kuzungusha kwa kushindwa kwa kujadilisha.
- `profile_env` inachanganya ukurasa wa msingi, nishati ya chini na usanifu kama `ProfileEnv`; macOS haina NUMA na cgroup, mambo mawili hayo yanabaki imezimwa.
- `background_worker_init` inaweza kupa moja kwa moja `hio_exec::BlockingCfg::with_worker_init`; wakati `MacDriver` inoundwa, kanuni ileyo huziba mshikiliaji wa sasa kama daraja la mawasiliano. Vyote viwili vinatumia `pthread_set_qos_class_np` kuziba mshikiliaji wa sasa, kushindwa kinahifadhi daraja linalorithiwa tu.
- `MacClock` inatewekeza `Clock`, `now_ns` na `mono_now_ns` zote zinasoma `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Saa hii inatoa na commpage, ushakiki hauingii katika kwito la mfumo, na inaendelea kuwa ya utulivu katika maisha ya mchakato.
- Moduli ya `platform` inapatikana tu katika ujenzi wa macOS, `IS_NATIVE` ni ukweli daima.

### Daraja la uongoja wa vifaa vya chombo

- Ukubwa wa ukurasa unatiba `hw.pagesize`, `io_align` unachukua `max(4 KiB, page_byte)`; ukurasa wa 16 KiB wa Apple Silicon unazuiwa kwa hiyo kwa wakati mmoja hifadhi ya I/O ya moja kwa moja na sehemu za kukusanya mstari.
- Mzunguko wa matukio kwa utajiri huhifadhi usubiri sawa wa mtaalamu; kizungu chasiyo sifuri kinapokatawa na `new_with_tick`, muda wa kusimama unaorudishwa unarungishwa juu kwenye kizungu hicho, usubiri sifuri bado hufanya uchakani usio na mnying'ono mara moja.
- Kiini cha P/E kinachambuliwa na `hw.perflevel*`, kikiwepo kila inagonga kiini cha ufanisi; mzunguko wa matukio unachukua daraja la mawasiliano, nyuzi zinazorudisha zinaweza kuweka daraja la vifaa, uwajibika unaweza kushindwa kwa usalama wakati wa matumizi, mshikiliaji ambaye tayari anabaki kiini hushikilia daraja lake la kiini.
- Nishati ya chini inataja na `HIO_LOW_POWER` na kuzindulisha (isikubidi na si `0` ni kuwasha); baada ya kuwekwa, runtime inahitaji `Interrupt` na kuzima NAPI, hifadhi ya macOS haitabiri hali ya betri yenyewe.

### Socket za jumla na vikundi vya kumbukumbu

Inahitaji kipengele cha `net` kufunguliwa.

- `UnboundSock` inafunga desriptia ambayo bado haijatoa kwa mzunguko fulani, inatewekeza `AsRawFd` na `AsFd`, inaweza kutumika `domain`, `sock_type` kuona familia ya protokoli na aina, na kusafirishwa kwa thamani kati ya kiini.
- `MacSock` ni socket iliyochukuliwa na mzunguko, inayoanza `raw_fd`, `domain`, `sock_type` na `AsRawFd`. Aina hii haiwezi kusafirishwa kati ya nyuzi, unapozima inarudisha nafasi ya ujasiri.
- `MacBufPool` na `MacManagedBuf` ni majina ya aina ya `hio_buf::ManagedBufPool` na `ManagedBuf` kwa mtiririko, zikiwa na mfululizo mmoja wa jumla na hifadhi nyingine. Punzi inatoa `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` na `mapped_byte_cnt`; hifadhi inatoa `len`, `cap`, `is_empty`, `class`, `as_slice`, na kujumlisha `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` na `SetLen`.
- `MacDriver` hutekeleza `NetDriver`, na hutoa `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` na `sock_drop` chaguomsingi. Vielezelezi vipya huwekwa kwa njia isiyozuia, pamoja na `FD_CLOEXEC` na `SO_NOSIGPIPE`, na kulingana na `SockCfg` hutumia matumizi tena ya anwani, `TCP_NODELAY`, vihifadhi vya kutuma na kupokea, na `IPV6_V6ONLY`.
- Uchanganuzi wa anwani unandika `sin_len` au `sin6_len`; wakati wa kufuta maelezo kwanza hutathminiwa urefu kweli unafikisha familia ya anwani na aina inayolingana, kisha vidonda vinakaswa.

### Usafirishaji wa TCP na kutuma faili

- Baada ya kufungua kipengele cha `tcp`, `MacDriver` inatewekeza `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` na `tcp_shutdown`.
- `tcp_connect_with` hupendelea kupiga `connectx` na kutuma datagramu ya kwanza pamoja na SYN; kiini chikikataa, inarejea kwa `connect` ya kawaida pamoja na kutuma. Baada ya uunganisho wa asynkroni kukamilika, `SO_ERROR` hutofautisha mafanikio na kukanushwa.
- Kupokea na kutuma kwa vekta hutumia `readv` na `writev`; `iovec` 16 au chini zinawekwa juu ya stack, zikizidi zinasafirishwa kwenye heap na kuingizwa na `IOV_MAX`. `tcp_send_zc` kwenye Darwin haina njia ya usakili-sifuri, inafanana na `tcp_send`.
- `tcp_recv_managed` inasoma ishara ya baiti iliyoleta na tukio la ujasiri, wakati inahitajika hutumia `FIONREAD` na mara moja `MSG_PEEK` kutathmini, kisha kutumia sehemu ndogo zaidi kutoka kwa pouli; ishara kikaangamizwa inarejesha sehemu na kusubiri tena.
- `fs` na `tcp` zikiwa zimeshwa pamoja, `MacDriver::send_file_fd` na `SendFileDriver::send_file_raw` zinatumia `sendfile` kusukuma sehemu za faili. Mnying'ono unarudisha idadi ya baiti zilizopanda hata kwenye `EAGAIN` au kutokea kwa ishara, mzunguko unasuka kulingana na hilo; maombi ya urefu sifuri hurudishwa moja kwa moja kabla ya kuandamana, socket isiyo mteremsho inatoa `InvalidInput`.

### Ushawishi wa kikundi wa UDP na ECN

Inahitaji kipengele cha `udp` kufunguliwa.

- `MacDriver` inatewekeza `UdpDriver`, ikiwa na usanidi wa synkroni (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), kupokea na kutuma kwa asynkroni kwa datagramu moja na kwa kikundi (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) na njia za harisa zisizosubiri (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Kikomo cha kikundi kimoja ni ripoti 64. `recvmsg_x` na `sendmsg_x` zinatafsiriwa na `dlsym(RTLD_DEFAULT, ...)` wakati wa matumizi ya kwanza na kuhifadhiwa kwa mabadiliko; alama isiyoipo au kurudisha `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` inasuka kwa ripoti kwa ripoti `recvmsg` na `sendmsg`. Ujenzi wa kichunguza unaoweka `HIO_MAC_UDP_NO_MSG_X` unaweza kutekeleza njia ya kurejea, kiasi kinakumbushwa mara moja kwa mabadiliko.
- `udp_send_connected` na `try_send_connected` hazingua anwani ya lengo kwenye socket zilizounganiwa, ikiikabiliana na XNU kukataa anwani wazi kwa `EISCONN`.
- `MsghdrX` imeelezwa kulingana na `struct msghdr_x` ya XNU, ukweli wa ujenzi huingiza nafasi ya kila vidonda vya `msghdr` iliyo wazi na ukubwa na mlinganyo wa jumla kwenye muundo huo.
- Muhudhiriti hupasua daraja la mtiririko kwa kila datagramu kupitia `IP_RECVTOS` au `IPV6_RECVTCLASS`, kushambuta tarajimu mbili za chini kama enzi la ECN; `set_tos_ecn` inandika `IP_TOS` na `IPV6_TCLASS` tofauti.
- Kutumia kwa kikundi cha socket iliyounganishwa kwanza husoma mshiriki kupitia `getpeername` na kulinganisha kwa kila datagramu, ukiwa halingani unaruhusu `EISCONN`, kizuia `sendmsg_x` kukiwa na kusahau enzi la maeneo bila sauti njia ya haraka ya uunganisho.
- `set_gro` hupokea ombi lakini haina uunganisho, `gso_max_seg` inarudisha 1; `udp_send_gso` inatoa kila sehemu kama datagramu huria kwa utumiaji wa kikundi.

### Socket za eneo la Unix

Inahitaji kipengele cha `uds` kufunguliwa.

- `MacDriver` inatewekeza `UdsDriver`, ikitoa `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` na `uds_shutdown`.
- Njia lazima iwe njia ya mfumo wa faili isiwe tupu: jina la dhana lenye baiti ya kwanza NUL linaaibwa, NUL ya ndani na urefu wa njia na NUL ya mwisho isifikii `sun_path` linaaibiwa pia; wakati wa kuchanganua inandikwa `sun_len`, urefu unafikisha familia ya anwani, njia na NUL ya mwisho.
- `uds_bind` ikikuta `EADDRINUSE` huanza kupiga probi ya datagramu kwenye njia hiyo: taja la zamani bado likiwa faili ya socket na lilarudisha `ECONNREFUSED` ndilo litachukiwa na kutarajiwa tena, waangalizi haijai, faili za kawaida, saru na viungo vya sanamu vinabaki kama zimekabiliwa.

### Kutolewa uongoja la hifadhi ya kufuatilia

- Hifadhi za kufuatilia saraka na uunganishaji zikiwa hifadhi za mzunguko, zitaburudishwa, nafasi na muambizi zitapiwa ratiba ya uongoja ya mshikiliaji, mzunguko unaofuata wa `submit_wait` ufungue; muambizi unabaki wazi hadi `EV_DELETE` ikamilika, ikikabiliana na kutoa kufuatilia kipya kinachotumia tena ishara hiyo hiyo ya muambizi.
- Ratiba ya kutoa socket ikiwa tupu, kudhasili kwa rejafee dhaifu na ulinganishaji wa msimamizi huzungukizwa, mizunguko isiyo na shughuli haihamii gharama hii tena.

### Kazi za faili na pouli ya disk

Inahitaji kipengele cha `fs` kufunguliwa.

- `MacFile` inatoa `raw_fd`, `AsRawFd` na `Debug`. Desriptia huhifadhiwa kwa `Rc<OwnedFd>`, kazi inayoenda huleta nakala yake, baada ya kufuta future na kuondoa handle bado mwenyewe wa mwisho anayufunga.
- `hio_fsblock::FsPool` inazindulishwa na `MacDriver::fs_pool` kwa mahitaji. `submit` inarudisha `FsFuture`, `submit_batch` inarudisha `Vec<FsFuture<R>>` iliyojengwa kwa mpangilio wa ingilio, matokeo yake yote ni `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` na `worker_qos` hutumika kwa uangalizi.
- `FsOp` inatoa `nop`, `callback`, na maboko hatari `read_at`, `write_at` yanayolazimisha mtumiaji kuhakikisha desriptia na kikundi havikatiwa. Future ikikataliwa mapema, inachoka kwa alama ya kufuta ya nafasi ya mzinga, mzigo uliokataliwa unasimama kando ya nafasi, na kiini kinakaa wakati wa kutoa tukio la kumaliza.
- Kati ya kiini na nyuzi za kazi ni mizinga miwili ya nafasi 256 ya mtandaji-mmoja mtumiaji-mmoja, index zote mbili zikiangalia mstari mmoja wa hifadhi ya baiti 128; nyuzi za kazi kabla ya kusamaka na kiini kabla ya kufunga alama zote hufanya `SeqCst` kizuizi, kuzuia mabadiliko ya kuandika na kusoma kwenye ARM64 kupoteza uthawishaji. Nyuzi za kazi zinachukua mshuka wa kazi na kutoa kumaliza la kosa, kuzuia nafasi ya mzinga kupotea milele.
- `MacDriver` inajumlisha `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` ya chanzo, pamoja na `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin haina `O_DIRECT`, `Cap::direct_io` ni kweli, wakati wa kufungua `F_NOCACHE` inazima hifadhi ya pamoja ya buffer ya muambizi huo, kukataa maagizo haya kitasababisha kufungua kushindwa; `no_cache` inakusanya kuzima hifadhi tu. Kusoma na kuandika za kawaida zikitumia `pread` na `pwrite` kwa nyuzi za utendaji, urefu mmoja hauzidi `i32::MAX`; hifadhi za `O_APPEND` zinatumia `write` badala yake, kwa sababu XNU huzima maana ya kuongeza kwenye `pwrite`.
- `file_sync` ya `SyncMode::Data` na `SyncMode::Barrier` hutumia `F_BARRIERFSYNC`, `SyncMode::Full` hutumia `F_FULLFSYNC`; drive isipotii amri inayolingana inarejea kwenye `fsync`. `fs_sync_dir` inafungua saru kwa `O_DIRECTORY` kisha kufanya `F_FULLFSYNC`.
- `file_alloc` kwanza ingawanya `[off, off + len)` nje kwa `io_align`, kisha kuitumia `F_PREALLOCATE` na `F_PEOFPOSMODE` kukusanya hadi mwisho wa lengo, kwa kwanza inahitaji mfululuo, ikiwa imeshindwa inaondoa mfululuo na kurudia; kugawanya kikiita `i64::MAX` inahifadhi sehemu asilia na kuipa ukaguzi wa uwiano kama uamuzi, maombi ya awali yaliyokita mpaka yanarudisha ingilio lisilo sahihi, halijirudi.
- Muambizi ulioutumia `F_NOCACHE` haupiti hifadhi ya pamoja, hifadhi za kusoma na kuandika na sehemu za faili zinapaswa kuwa kwenye mipaka ya `io_align`; upande wa hifadhi unahakikishwa na `hio_buf::AlignedBuf`, `file_advise` nayo inatumia `F_RDAHEAD` kuzonga kusoma mbele kwa mpangilio, `Advise::DontNeed` inarudi moja kwa moja.

### Ujenzi wa kupita kwa utendaji isitosi macOS

Cheti isiyo macOS haitengenezi moduli ya driver, mtandao na faili, moduli ya `platform` pia haiwepi, crate inabaki na moduli ya msingi tupu tu. Eneo juu kwa hiyo linaweza kumaliza kutengeneza na ukaguzi wa kupita vya mtandao kwenye mazingira kama Linux, Windows na vingine.
