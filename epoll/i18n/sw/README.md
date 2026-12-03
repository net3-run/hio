# hio_epoll

Mzunguko wa nyuma wa Linux wenye uhakika wa mzunguko wa hio. Unabeba mzunguko wa matukio ya kiungo mmoja kwa kutumia maelezo ya `epoll` mmoja, na kutoa kutawisha krossi-kanda, muundo na saa, usimamizi wa uhakika wa soketi, TCP, UDP, soketi za ukungu wa Unix, operesheni za faili, ufuati wa ishara na usafirishaji wa `sendfile`.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) inaweza kutumia crate hii moja kwa moja, au katika hali ya otomatiki kurudi kwenye crate hii kiinsha kikiwa haina tija ya `io_uring` (kama chini ya 5.1) au mamlaka ya kontena imezuiwa. Wawili huo hushiriki aina zilizowasilishwa na makubaliano ya mwshinazishi wa [hio_trait](https://docs.rs/hio_trait), na protokoli za juu hazihitaji kujua mzunguko wa nyuma halisi.

`epoll` haiwezi kushinazisha faili za kawaida; simulizi zinazohusiana na diski zinatolewa kwa kanda ya mazingira ya diski ya pamoja inayowezeshwa kama inahitajika, na matukio ya kukamilishwa yanarudi kwenye mzunguko wa matukio kwa kutawisha.

## Sifa za Msingi

- Mzunguko wa matukio ya maelezo mmoja: `epoll_create1` huelea mzunguko, `epoll_pwait2` inakusanya uhakika kwa muda wa nanosekondi (kiinsha cha kale kinakataa kwenye `epoll_wait` inayofuata kwa milisekondi), tukio la juu la 128 kwa mzunguko mmoja, na nafasi 32 zinabaki baada ya kufungua nafasi tupu.
- Kushinazisha kwa ukingo: soketi inapochukuliwa, kila la `EPOLLIN | EPOLLET | EPOLLRDHUP` kwa kufunua linarejisitra mara moja; ukingo wa upande wa kusoma huwasilisha tu mabadiliko halisi ya hali; `HIO_EPOLL_ET=0` inaweza kurudi kwenye kushinazisha kwa kiwango wakati mzunguko unaelewa. `EPOLLOUT` inabaki kushinazisha kwa kiwango na kutegemeshwa tu wakati mwandishi ameshikilia, kukulisha hali ya kuweza kuandika ambayo mara nyingi ni ya kweli isijalie mzunguko usilale. Kila soketi inarekodi mfumo wa kila unaoandikishwa na kiinsha; `EPOLL_CTL_MOD` inatolewa tu wakati mfumo unabadilika; kushindwa kwa kubadilisha hufuta vibepa vya uhakika vilivyohifadhiwa na kutuma kosa kwa simulizi ijayo, kamwe si kuwa tayari.
- Kudhibiti kashio la uhakika upande wa kusoma: ukaguzi ambao ni mfupi kuliko uwezo wa hifadhi huthibitisha soketi imeshikishiwa, hivyo kufuta `RD_READY` / `RD_ASSUMED` mara moja, na ukaguzi ufuaje ukiwa katika `epoll_pwait2`; kufungua kipande kamili kinahifadhi kashio, na kiinsha kilichoashwa kwa ukingo hakikatakiwi kuwasilisha tena hali ileile ya kufunua, kashio hupatia ukaguzi ufuaje kuingia moja kwa moja kiinshani bila kusimama milele. Matokeo ya bati sifuri (upande mwingine umefungwa nusu) pia yanahifadhi kashio, na kukosa fupiokwisha huendelea kurudi 0. Nukuu ya sehemu inasema hali hii isiyoingiliana ya "kushikisha hadi `EAGAIN` au kufungua kamili".
- Kashio la uhakika na ukaguzi wa jeni: shati inaganda [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` ya injini ya pamoja, ikishika moja kwa moja `Rc<SockReady>`, na kashio la njia ya joto linakusanya vibepa bila kukopa mwshinazishi au kutafuta katika jedwali; `SockReadyTable` hufanya ukaguzi wa jeni ya `ReadyKey` kwa kila nafasi, na matukio ya kiinsha yaliyostahili hayafiki nafasi zilizotengwa au zilizorejea.
- Kufungwa nusu na kutengwa kwa kosa ya zamani: `EPOLLRDHUP` inarekodiwa kama `RD_EOF`, inamaanisha tu upande mwingine umefunga upande wa kuandika, haidai kosa za kuandika; kumkaribia `WouldBlock` hufuta vibepa vya kashio na `RD_ERR` ya zamani, na kosa inayobaki inatuwea na `EPOLLERR` ifuatayo.
- Hakuna kutuma ishara: njia ya `send` huwa na `MSG_NOSIGNAL` kwa uwaongo, upande mwingine anarudisha kosa, haitokezi `SIGPIPE`.
- Kukagua kwa kasi soketi: `DriverCfg.net_busy_poll_us` ikiwa sifuri siyo sifuri, soketi zilizochukuliwa (ikiwa na `sock_from_std_tcp` / `sock_from_std_udp`) zinaweka `SO_BUSY_POLL` mara moja, na kulingana na kiungo ambacho kanda ya simulizi iko, zinaandaa `SO_INCOMING_CPU`, kupungua mtandao wa mtandao kufanya kutolea kwa ukanda wa kutolea soketi hii kiungo hicho. Kiinsha haina tija au kukianga opsheni yoyote huwa na mfululizo wa awali, na kuchukua bado kunafaulu.
- Kutawisha krossi-kanda: `EpollWake` inoundwa na `eventfd` na `AwakeFlag` ya pamoja. Mzunguko lengo unakua unaweka tu alama, unaweka kwa kizige tu wakati mzunguko unaanza kulala; kutawisha baada ya mzunguko kufungwa ni tupu.
- Mzunguko safi bila kukopa: hali ya usimamizi wa ishara inahifadhiwa kwenye `EpollDriver`; hapana ufuati, mzunguko mzima hupita kufungua hali ya ishara; majira 4 ya kanda-mwili ya kutolea kwa uongo wa baadaye huuangalisha tupu kwanza, mzunguko tupu hufuta kwa nguvu ya dhaifu au kujenga kanda kwa kufungua.
- Marejeo ya nafasi za jeni: nafasi za kufuati faili / mchakato / maelezo ya asili na kufuati kwa kuingiza huwekwa na `GenSlab` ya [hio_slab](https://docs.rs/hio_slab), kufikisha kwa kiashiria na jeni kwa O(1), matukio ya kiinsha yaliyostahili hayafiki nafasi zilizotengwa au zilizorejea.
- Kupanua injini ya pamoja: [hio_posix](https://docs.rs/hio_posix) hutoa kanda ya faili na msaada wa soketi, [hio_linux_sys](https://docs.rs/hio_linux_sys) hutoa muundo, saa, injini ya ishara, ufuati wa faili kwa kundi, kutengeneza mchakato, hifadhi ya pamoja, na ufuati wa maelezo ya asili; mizunguko miwili ya nyuma ya Linux hushiriki mwenendo mmoja.
- Usafirishaji bila kunakili ndani ya kiinsha: `fs` na `tcp` zikiwawezeshwa pamoja, `SendFileDriver` inategemea `libc::sendfile` kupiga kipande cha faili kwenye soketi ya mtiririko, hadi 1 MiB kwa simulizi moja, kisha kusimama kwenye uhakika wa kuandika wakati hifadhi ya kufungua imejaa.
- Kusimamisha kwa utendaji: `Drop` ya `EpollSock` inafuta kwa usalama kwenye kanda ya simulizi kufuta kila, kurejesha nafasi, kufunga maelezo, na kutawisha kanda zilizoshikiliwa; `EpollFile` hushiriki maelezo kwa `Rc<OwnedFd>`, operesheni zilizoelekezwa zina shati zake, mshika wa mwisho anafunga. Vipande vya juu vinafuta shati kwa `sock_drop` / `file_drop` chache, mchakato haufanywi operesheni.
- Sehemu za sifa ortogonali: `net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` kila moja inasimamiziwa kwa kipekee, kuingiza viungo vya msingi kulingana na mahitaji; lengo la si Linux bado linaweza kukusanywa。

## Kudhibiti Sifa

| Jina la sifa     | Inawezesha iliwekane | Uwezo mpya                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Sifa tupu ya chache | Haina       | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`、`hio_reactor/net`、`hio_buf` | `UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、hali ya tayari ya socket na `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`、`hio_posix/tcp`、`hio_reactor/tcp` | `TcpDriver` uteuzo、kumtoa na kukandiza kwa vekta、kukandiza paketi kwa uongozi kupitia mkopo wa sehemu za ukubwa unaobadilika                                  |
| `udp`      | `net`、`hio_posix/udp`、`hio_reactor/udp` | `UdpDriver` uteuzo、kumtoa na kukandiza paketi 64 kwa mkusanyiko、ECN kumtoa na kukandiza na utoaji wa vipengele                                          |
| `uds`      | `net`、`hio_posix/uds`、`hio_reactor/uds` | `UdsDriver` uteuzo、socket za njia na eneo la jina la abstract                                                 |
| `fs`       | `hio_posix/fs`、`hio_linux_sys/fs`、`hio_fsblock` | `EpollFile`、`FsDriver`、`FsExtDriver`，injini ya pamoja ya [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)                              |
| `ktls`     | `hio_linux_sys/ktls` | Wakati `tcp` inafunguliwa pamoja `EpollSock` kuteuza `AsKtlsFd`：`ktls_supported` kupiga taarifa ya matokeo ya ukaguzi，`install_ktls` kupitia `install_ktls_stream` kuingiza vidakuzi vya kumtoa na kukandiza |
| `signal`   | `hio_posix/signal`、`hio_linux_sys/signal` | `SignalDriver`，mshikaji wa ishara ni `LinuxSignal` ya hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` na `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`、`proc_spawn` na `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` na `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`、usikivu wa directory、kusubiri matoleo ya mfululizo、kusubiri mfichuo wa asili na usikivu wa orodha ya kuunganisha `EpollMountWatch`            |

`fs` na `tcp` zikiwawezeshwa pamoja, `EpollDriver` inaunda pia `SendFileDriver`.

## Muundo wa faili

- `src/lib.rs`: mpangilio wa sehemu, kudhibiti sifa na vuto vya crate mizizi.
- `src/epoll/`：`EpollPlatform`、`EpollDriver`、hurito ya matukio ya `epoll`、hali ya tayari ya pamoja `ReactorInner`、kutoa msaada wa kuondoa na msafiri uliochelewa wa `hio_slab::DeferQueue`（mabadiliko ya msimamo wa kuandika、ukandamizaji wa socket/usikivu）。
- `src/wake.rs`: `EpollWake` inoundwa na `eventfd` na `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` imeundwa, mchanganyiko wa `NetDriver` / `NetStdDriver` kwa injini ya pamoja, pamoja na kudhibiti kashio la uhakika upande wa kusoma (`note_stream_read`).
- `src/tcp.rs`: mchanganyiko wa `TcpDriver` na kutosha kwa `StreamVecHost` yenye `MSG_NOSIGNAL`.
- `src/udp.rs`: mchanganyiko wa `UdpDriver` na kurudi kwa kila fungo kwa `UdpBatchHost`.
- `src/uds.rs`: mchanganyiko wa `UdsDriver`; njia na ukungu wa kumbukumbu huundwa na injini ya pamoja.
- `src/fs.rs`: shati isiyo wazi ya `EpollFile`, kuingiza `FsBlockHost` na mchanganyiko wa `FsDriver`; operesheni za kawaida huundwa na `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, kukosa kwa kugawanya, lock ya kipande, na kufunga na kumbukumbu ya muda.
- `src/fs_bulk.rs`: kutolea kwa kundi la faili ya hio_linux_sys na utafutaji wa habari ya volu kwa kanda ya diski.
- `src/signal.rs`: `SignalDriver`, inayoingiza rejista ya ishara za kiinsha ya hio_linux_sys.
- `src/watch.rs`: `WatchDriver` na jedwali la nafasi la jeni la `GenSlab`; faili, kuzidi mchakato na kukosa kwa maelezo ya asili.
- `src/mount.rs`: kufuati jedwali la kuingiza `EpollMountWatch` na nafasi za kukosa za `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`, inayoingiza operesheni za kutengeneza mchakato za hio_linux_sys.
- `src/shm.rs`: `ShmDriver` na `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, inatumia `libc::sendfile` kutuma kipande cha faili.
- `src/net_ext.rs`: usawazishwaji wa soketi na kutolea kwa shati ya asili ya `NetExtDriver`.
- `src/uds_pass.rs`: kutoa kwa maelezo vingi, `MAX_PASS_FD` na msaada wa kufungua kwa injini ya pamoja.
- `src/tty.rs`: hali ya kawaida ya terminali na kusoma na kuandika kwa ukubwa.
- `tests/unit/`：`net.rs`、`mount.rs`、`watch.rs` na `epoll.rs` kufunika kufunga hali ya tayari、orodha ya nafasi na msafiri uliochelewa；mahojiano ya mwingiliano yupo katika sanudu ya mizizi ya `tests/`.
- Muundo na saa hutoa na hio_linux_sys, crate hii hairejeshi tena.

## Matumizi na Kichwa

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Kanda nyingine zinaweza kufupya EpollWake kisha kutumia wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Mwshinazishi wa chache na Kutawisha Krossi-kanda

- `EpollPlatform` imeunda `Platform`: `probe_topo` inarudi `LinuxTopo` ya hio_linux_sys, `new_driver` huelea `Rc<EpollDriver>` inayoingiza kanda ya sasa na `EpollWake` inayoweza kufupya krossi-kanda. `EpollDriver::new` ni ya siri, kuanzisha hufuata mwelekeo mmoja.
- `EpollDriver` imeunda `IoDriver`: `flush_submit` (mazingira ya uhakika haina jira la kutuma, inarudi idadi ya ishara zilizohifadhiwa kwa mzunguko huu), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (inarudi maelezo ya `epoll`) na `local_wake`.
- `EpollDriver::cfg()` inarudi `DriverCfg` iliyotengenezwa wakati wa kuanzisha; `register_aux_drain` hurejisitra kanda ya msaada ya kupumua ya kufupya; `fs` ikikuweshwa, `fs_pool_started` na `fs_pool` hujadili na kuanzisha mazingira ya diski ya mzunguko huu.
- `EpollWake` imeunda `RemoteWake`, `wake` inaweza kutumika kanda yoyote. Shati inatolewa na `new_driver`, kufupya hushiriki `eventfd` ileile; simulizi baada ya mzunguko kufungwa inakuwa tupu.
- `hio_posix::aux::AuxDrain::drain` inarudi idadi ya vitu vilivyofanyika kwa mzunguko huu. `submit_wait` hufuta mara mbili zilizorejisitwa kabla ya kulala na baada ya kurudi, vitu vilivyotumwa na kanda ya msingi havihitaji kusubiri saa.

### Muundo na Saa

- `LinuxTopo` ya hio_linux_sys imeunda `Topology`, inasoma CPU za kisasa zinazoruhusiwa na kutoa `pin_current`, `pin_verify` kufunga kiungo.
- `LinuxClock` ya hio_linux_sys imeunda `Clock`, `now_ns` inasoma saa isiyoingiliana; `mono_now_ns` inarudi tambari ya nanosekondi ya saa ileile.
- `platform::IS_NATIVE` inaonyesha kusema mzunguko wa sasa unalenga Linux.

### Soketi na Hifadhi

Hitaji la kuwasha sifa ya `net`.

- `UnboundSock` inaganda maelezo bado hayajapewa mzunguko fulani, imeunda `AsRawFd` na `AsFd`, inaweza kutazamwa na `domain`, `sock_type` kugundua ukungu na aina, na kugeuzwa kwa kiungo lengo.
- `EpollSock` ni soketi iliyochukuliwa na mzunguko, inatoa `raw_fd`, `domain`, `sock_type` na `AsRawFd`. Aina hii haiwezi krossi-kanda; baada ya kufungwa `raw_fd` inarudi `-1`.
- `EpollBufPool` na `EpollManagedBuf` ni viwili vya aina ya `ManagedBufPool` na `ManagedBuf` kwenye [hio_buf](https://docs.rs/hio_buf), hushiriki mwenendo ileile na mizunguko mingine.
- `EpollDriver` imeunda `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` na `sock_drop` chache; pia imeunda `NetStdDriver`, inayotoa `sock_from_std_tcp` na `sock_from_std_udp`.
- Maelezo mapya yote hufungwa kama isiyo-blokina na `FD_CLOEXEC`, na kufuata `SockCfg` kufanya upitishwaji wa anwani, hifadhi ya kufungua/kuandika na opsheni kama `IPV6_V6ONLY`.

### TCP na Kusafirisha Faili

Hitaji la kuwasha sifa ya `tcp`.

- `EpollDriver` imeunda `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` na `tcp_shutdown`.
- `tcp_connect_with` hufungua kwanza uunganisho wa kawaida kisha kufungua fungo la kwanza; kufungua kwa hali ya kupumua hutumia uhakika wa kuandika kwa ishara, na `SO_ERROR` inatofautisha kufaulu na kukata.
- `tcp_recv_managed` inakubali tu uhakika wa kusoma ulioundwa na kiinsha, inafungua vipande vya hifadhi kwa kundi la ukubwa linalobadilika kwa soketi kila (K1/K2/K4/K16/K64, mwanzoni K4): kufungua kinachozalisha uwezo kamili wa kipande kinaweka ngazi moja, kukosa kwa mfululizo hushusha ngazi moja, `EAGAIN` hahifadhi ngazi. Njia ya joto tena haitumii `FIONREAD`, na `MSG_PEEK` haishikili tena ukingo wa zamani; `FIONREAD` inabaki tu kwa `NetExtDriver::sock_fionread` kwa kichwa cha kuangalia uwezo.
- Kukosa kwa kundi hutumia `readv`, kufungua kwa kundi hutumia `sendmsg` yenye `MSG_NOSIGNAL`, `iovec` hadi 16 zinabaki kwenye stack, zikiita kushikwa kwenye heap na kuwazuwa na `UIO_MAXIOV`. `tcp_send_zc` kwenye `epoll` haina njia ya bila-kunakili, ni sawa na `tcp_send`.
- `fs` na `tcp` zikiwawezeshwa pamoja, `SendFileDriver::send_file_raw` inatumia `sendfile` kutuma kipande cha faili; nafasi ikikizidi kikubwa cha `i64` inatoa kosa, urefu hupunguzwa kwa kipande chobaki kinachowezekana, ombi la urefu sifuri linarudi mara moja.
- Baada ya kufungua `ktls`，uteuzo wa `AsKtlsFd` wa `EpollSock` unapiga taarifa ya matokeo ya hifadhi ya `probe_kernel_tls` kwa `ktls_supported`，`install_ktls` kupitia `install_ktls_stream` ikikataa mshikaji wa si mtiririko kabla ya kuingiza vidakuzi vya kumtoa na kukandiza；ikiwa sifa hii haijafunguliwa `AsKtlsFd` ni uteuzo tupu，bit ya uwezo ni si kweli。

### Usafirishaji wa UDP

Hitaji la kuwasha sifa ya `udp`.

- `EpollDriver` kuteuza `UdpDriver`：usambazaji wa sync `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`；kumtoa na kukandiza wa async `udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`；njia ya haraka ya si blocking `try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`。
- Kikubwa cha fungo moja ni 64 vifungo. Kufungua na kufungua kwa kundi hujaribu kufungua kundi kamili kwa `recvmmsg`, `sendmmsg` moja, kiinsha kikiwa haina tija kurudi kwa fungo-kwa-fungo `recvmsg`, `sendmsg`.
- `set_gro` huweka `UDP_GRO`; `gso_max_seg` hujaribu kukagua `UDP_SEGMENT` kwa upitishaji mmoja, inarudi kikubwa cha kiasi kulingana na ukungu wa anwani (IPv4 65507, IPv6 65487), kushindwa kwa ukaguzi au kushindwa kwa kurudisha inarudi 1; `udp_send_gso` hushikisha vifungo hadi 64 katika `sendmsg` moja yenye `UDP_SEGMENT`.
- Anwani ya upande lengo ya soketi iliyounganishwa huangaliwa na ukumbukumbu wa upande mwingine uliowekwa na kufungua na `udp_connect`; kufungua kwa kundi haitumii `getpeername` kwa kila fungo; anwani iliyokosa hata bado inakataliwa kwa `EISCONN`.

### Soketi za Ukungu wa Unix

Hitaji la kuwasha sifa ya `uds`.

- `EpollDriver` imeunda `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` na `uds_shutdown`, hujitolea njia za faili na jina la ukungu linaloanza kwa NUL.
- `uds_bind` inapokutana na `EADDRINUSE` hujaribu njia kwanza; ni vitu vya zamani tu vilivyobaki vya faili ya soketi na vilivyokata uunganisho vinafutwa kisha kurudi, wasimamizi walio na maisha na faili za kawaida vinabaki vilevile.

### Operesheni za Faili

Hitaji la kuwasha sifa ya `fs`.

- `EpollFile` inatoa `raw_fd`, `AsRawFd` na `Debug`. Baada ya kufungwa `raw_fd` inarudi `-1`.
- `EpollDriver` imeunda `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` chache, na `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` inajitolea `O_DIRECT` na ishara ya kufunga hifadhi; kusoma na kuandika kwa nafasi hutumia `pread` na `pwrite`, haitumii mkonyo wa faili ya pamoja; `SyncMode::Data` na `Barrier` ya `file_sync` hutumia `fdatasync`, `Full` hutumia `fsync`.
- `EpollDriver` imeunda `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` na `fs_set_time`.

### Ishara

Hitaji la kuwasha sifa ya `signal`.

- `EpollDriver` imeunda `SignalDriver`, `Cap::signal` ni `POSIX_SUPPORTED`, na kutoa `signal_open`, `signal_next` na `signal_close`; shati ya ishara ni `hio_linux_sys::signal::LinuxSignal`, hushiriki rejista ileile ya ishara za kiinsha na mwimbiaji na mzunguko wa nyuma wa `io_uring`.
- Hali ya usimamizi inahifadhiwa kwenye mwshinazishi, `signal_open` inaweka kweli, `signal_close` na kuf

### Ujenzi wa Kikundi-Platform

Lengo lisilo la Linux, mstari mkuu wa crate ni tupu; aina za mwshinazishi, mtandao, faili na ishara hazipo. Mzunguko wa juu hivyo unaweza kukamilisha kusanywa na ukaguzi wa kikundi-platform katika mazingira kama macOS, Windows.
