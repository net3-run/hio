# hio_epoll

hio icra zamanının Linux hazırlıq tipli arxa planı. Tək `epoll` tsviri ilə tək nüvə hadisə dövrünü daşıyır, ümud xəttli oyanma, topologiya və saat, soket hazırlıq idarəetməsi, TCP, UDP, Unix domen soketləri, fayl əməliyyatları, siqnal dinləmə və `sendfile` göndəriş təklif edir.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) bu crate-i birbaşa istifadə edə bilər, həmçinin avtomat rejimdə kernelin `io_uring`-i dəstəkləməməsi (məsələn, 5.1-dən aşağı) və ya konteyner icazələrinin məhdud olması halında bu crate-ə keçid edə bilər. Hər ikisi eyni ictimai tipləri və [hio_trait](https://docs.rs/hio_trait) sürücü müqaviləsini paylaşır, yuxarı qat protokolları faktiki arxa plan barədə məlumatlı olmağa ehtiyac duymur.

`epoll` adətən faylları idarə edə bilməz, disklə bağlı çağırışlar lazımlı olduqda başlayan ortaq disk havuzu xətlərinə ötürülür, tamamlandım hadisələri oyanma ilə hadisə dövrünə qayıdır.

## Əsas xüsusiyyətlər

- Tək tsvir hadisə dövrü: `epoll_create1` dövrü yaradır, `epoll_pwait2` nanosekund zamanlimiti ilə hazırlıq toplayır (qədim kernel millisekund yuxarı yuvarlaqlaşdırmaqla `epoll_wait`-a düşür), tək dövrdə maksimum 128 hadisə, boşqaba yığınca 32 yer saxlanılır.
- Kənar tətikli: soket qəbul zamanı bir dəfə `EPOLLIN | EPOLLET | EPOLLRDHUP` oxuma marağı qeydə alınır, oxuma tərəfinin kənarı yalnız həqiqi hal keçidlərini məlumatlandırır; `HIO_EPOLL_ET=0` dövr yaratma zamanı səviyyəli tətikliyə geri dönüş edə bilər. `EPOLLOUT` səviyyəli tətikli qalır və yalnız yazıçı dayandıqda qoşulur, demək olar ki, həmişə doğru yazıla bilən halın dövrü yuxuya qoymamasını önləyir. Hər soket üçün kerneldə qeydə alınmış maraq nümunəsi saxlanılır, yalnız nümunə dəyişəndə `EPOLL_CTL_MOD` göndərilir; dəyişdirmə uğursuz olarsa, keşdəki hazırlıq bitləri təmizlənir və xəta növbəti gözləməyə ötürülür, heç vaxt hazırlıq kimi qəbul edilmir.
- Oxuma tərəfi hazırlıq keşinin qapısı: bir oxuma bufer tutumundan qısa olduqda, soketin boşaldıldığını sübut edir, dərhal `RD_READY` / `RD_ASSUMED`-i təmizləyir, növbəti qəbul `epoll_pwait2`-də dayanır; pəncərəni dolduran oxuma keş bitlərini saxlayır, kənar tətikli kernel eyni oxuna bilən hal üçün təkrar məlumat verməz, keş bitləri növbəti qəbulun birbaşa kernelə daxil olmasını təmin edir və daimi dayana bilməz. Sıfır bayt nəticəsi (qarşı tərəfin yarıbağlanması) da keş bitlərini saxlayır, sonrakı oxumalar davam etdirərək 0 qaytarır. Modül sənədində bu "boşaltma `EAGAIN`-a qədər və ya tam pəncərəni saxlama" invariantı qeyd olunub.
- Hazırlıq keşi və nesil yoxlaması: müəyyən edən oraq ortaq mühərrikin [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock`-ını sarıyır, birbaşa `Rc<SockReady>` saxlayır, isti yol keş bitlərini oxuyur, sürücünü borcla da cədvəli yoxlaya da; `SockReadyTable` hər yer üçün `ReadyKey` nesilini yoxlayır, gecikmiş kernel hadisələri azad edilmiş və ya yenidən istifadə edilmiş yerləri ələ keçirə bilməz.
- Yarıbağlama və qədim xəta təcridi: `EPOLLRDHUP` `RD_EOF` kimi qeydə alınır, yalnız qarşı tərəfin yazma tərəfini bağlamasını göstərir, yazma gözləmələrini oyaq etmir; `WouldBlock`-ə düçar olduqda keş bitləri və qədim `RD_ERR` təmizlənir, hələ mövcud olan xəta növbəti `EPOLLERR`-də məlumatlandırılır.
- Siqnalsız göndəriş: `send` yolu vahid şəkildə `MSG_NOSIGNAL` daşıyır, qarşı tərəfin sıfırlanması xəta kimi qaytarılır, `SIGPIPE` yaranmır.
- Soket məşğul sorğusu: `DriverCfg.net_busy_poll_us` sıfır olmadıqda, qəbul olunan soketlər (`sock_from_std_tcp` / `sock_from_std_udp` daxil) `SO_BUSY_POLL`-i bir dəfə qurur, çağırış xəttinin cari nüvəsində `SO_INCOMING_CPU`-ni təyin edir, şəbəkə stəkanının bu soketin qəbul yumşaq kəsişməsini eyni nüvədə saxlamasını təmin edir. Kernel heç bir parametrləri dəstəkləməz və ya rədd etsə, yalnız oxşu kəsişmə yolu saxlanılır, qəb uğur qazandır.
- Ümud xəttli oyanma: `EpollWake` `eventfd` və ortaq `AwakeFlag`-dan ibarətdir. Mövzunun dövrü işləyərkən yalnız amblemi qoyur, mövzu yuxuya düşmək üzrə olduqda sayğaca yaza; dövr bağlandıqdan sonra oyanma boş əməliyyatdır.
- Temiz dövr sıfır borc: Siqnal qoruma vəziyyəti `EpollDriver`-da keşdə saxlanılır, dinləmə yoxdursa bütün dövr siqnal vəziyyəti borcunu atlayır; dörd xətt yerli gecikmiş azadlıq növbələri əvvəl boşluq yoxlayır, boş dövr zəif istinad düşməsi etmir və növbə borcunu almayıb.
- Nesil yer cədvəli yenidən istifadə: qatalog / proses / xam tsvir dinləməsi və quraşdırma dinləməsi yerləri [hio_slab](https://docs.rs/hio_slab) `GenSlab`-i tərəfindən idarə olunur, indeks və nesil ilə O(1) mədələyərək, gecikmiş kernel hadisələri azad edilmiş və ya yenidən istifadə edilmiş yerləri ələ keçirə bilməz.
- Ortaq sərhəddən yenidən istifadə: [hio_posix](https://docs.rs/hio_posix) fayl xətt havuzu və soket köməkçilərini təqdim edir, [hio_linux_sys](https://docs.rs/hio_linux_sys) topologiya, saat, siqnal mühərriki, qələmli qatalog axtarışı, proses törəməsi, ortaq yaddaş, fayl dinləməsi və xam tsvir sorğusu təklif edir, iki Linux arxa planı eyni tətbiqi paylaşır.
- Kernel daxilində sıfır kopya: `fs` və `tcp` eyni zaman qurulduqda `SendFileDriver` tətbiq olunur, `libc::sendfile` ilə fayl intervalı axıcı soketə ötürülür, bir dəfədə maksimum 1 MiB, göndəriş buferi dolduqda yazıla bilən hazırlıqda dayanaraq davam edir.
- Simliktik destruksiya: `EpollSock`-in `Drop`-i çağırış xəttində ləğv təhlükəsizliyi ilə marağı ləğv edir, yer qaytarır, tsviri bağlayır və dayanmış tapşırıqları oyaq edir; `EpollFile` `Rc<OwnedFd>` ilə tsviri paylaşır, qalib tapşırıqlar hər biri klonu saxlayır, son sahib bağlayır. Yuxarı qat standart `sock_drop` / `file_drop` vasitəsilə müəyyən edən birbaşa atılır, azadlıq tapşırıq yönləndirmir.
- Ortogonal xüsusiyyət dilimləri: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – hər biri xüsusiyyət qapısı ilə idarə olunur, uyğun primitivlər tələbə daxil edilir; qeyri-Linux obyektlər üçün kompilasiya hələ də mümkündür.

## Xüsusiyyət qapıları

| Xüsusiyyət adı | Əlavə açılan | Yeni qabiliyyət |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Standart boş xüsusiyyət | Yoxdur | `EpollPlatform`, `EpollDriver`, `EpollWake` |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, soket hazırlıq statusu və `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | `TcpDriver` həyata keçirilməsi, vektorlu göndəriş/qəbuz, uyğunlaşdırıcı ölçü sinfi əsasına blok icarəsi ilə idarə olunan paket qəbuzü                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | `UdpDriver` həyata keçirilməsi, 64 pakətlə toplu göndəriş/qəbuz, ECN göndəriş/qəbuz və hissələnmiş göndəriş                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | `UdsDriver` həyata keçirilməsi, məlumat yolu və abstrakt ad sahəsi soketləri                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, ortaq [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) mühərriki                              |
| `ktls`     | `hio_linux_sys/ktls` | `tcp` eyni vaxtda açılanda `EpollSock` `AsKtlsFd` həyata keçirir: `ktls_supported` kəşf nəticələrini hesabatlaşdırır, `install_ktls` `install_ktls_stream` vasitəsilə göndəriş/qəbuz açarlarını quraşdırır |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, siqnal məlumat tutucu hio_linux_sys-in `LinuxSignal`-idir                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` və `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` və `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` və `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, qovluq dinləməsi, proses bitməsi gözləməsi, xam deskriptor gözləməsi və montaj cədvəli dinləməsi `EpollMountWatch`            |

`fs` və `tcp` eyni zaman qurulduqda, `EpollDriver` əlavə olaraq `SendFileDriver` tətbiq edir.

## Fayl yerləşdirməsi

- `src/lib.rs`: modul quruluşu, xüsusiyyət qapıları və crate kökü ictimai ixracı.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` hadisə dövrü, ortaq hazırlıq statusu `ReactorInner`, köməkçi boşaltma və `hio_slab::DeferQueue` təxirə salınmış növbə (yazı marağı dəyişmələri, soket/dinləmə azad edilməsi).
- `src/wake.rs`: `eventfd` və `AwakeFlag`-dan ibarət `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` tətbiqi, `NetDriver` / `NetStdDriver` ortaq mühərriyə yönləndirməsi, həmçinin oxuma tərəfi hazırlıq keş qapısı (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` yönləndirməsi və `StreamVecHost`-un `MSG_NOSIGNAL` ilə səpili göndərişi.
- `src/udp.rs`: `UdpDriver` yönləndirməsi və `UdpBatchHost`-un paket-paket geri dönüşü.
- `src/uds.rs`: `UdsDriver` yönləndirməsi; yol və abstrad ad sahəsi ortaq mühərrik tərəfindən kodlaşdırılır.
- `src/fs.rs`: qamaşıqlı `EpollFile` müəyyən edəni, `FsBlockHost` baqı və `FsDriver` yönləndirməsi; ümumi əməliyyatlar `hio_fsblock::op` tərəfindən təqdim olunur.
- `src/fs_ext.rs`: `FsExtDriver`, səpili toplanma oxu-yazı, interval qıfılları, linklər və vuruş qeydləri.
- `src/fs_bulk.rs`: hio_linux_sys-in qələmli qatalog axtarışı və həcm məlumatı sorğusu disk havuzuna həyata keçirilir.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys-in proses səviyyəli siqnal qeydiyyatına bağlanır.
- `src/watch.rs`: `WatchDriver` və `GenSlab` əsaslı token yer cədvəli; qatalog, proses bitməsi və xam tsvir gözləməsi.
- `src/mount.rs`: Quraşdırma cədvəli dinləmə `EpollMountWatch` və `GenSlab` əsaslı gözləmə yer cədvəli.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys-in proses törəməsi tətbiqinə bağlanır.
- `src/shm.rs`: `ShmDriver` və `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, `libc::sendfile` ilə fayl intervalı daşınır.
- `src/net_ext.rs`: `NetExtDriver` soket tənzimləməsi və xam müəyyən edən ixracı.
- `src/uds_pass.rs`: Ədli tsvir keçirməsi, `MAX_PASS_FD` və göndə-qəb köməkçiləri ortaq mühərrikdən gəlir.
- `src/tty.rs`: Terminal xam rejim və ölçü oxu-yazı.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` və `epoll.rs` hazırlıq qapısını, slot cədvəlini və təxirə salınmış növbəni əhatə edir; inteqrativ testlər `tests/` kök qovluğunda yerləşir.
- Topologiya və saat hio_linux_sys tərəfindən təqdim olunur, bu crate təkrar ixrac etmir.

## İstifadə və interfeys

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Digər xətlər EpollWake klonu edib wake çağıra bilər.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Əsas sürücü və ümud xəttli oyanma

- `EpollPlatform` `Platform`-ı tətbiq edir: `probe_topo` hio_linux_sys-in `LinuxTopo`-sunu qaytarır, `new_driver` cari xəttə bağlı `Rc<EpollDriver>` və ümud xəttli klonlanıla bilən `EpollWake` yaradır. `EpollDriver::new` şəxsidir, quruluş vahid olaraq bu girişdən keçir.
- `EpollDriver` `IoDriver`-ı tətbiq edir: `flush_submit` (hazırlıq modelində təqdimat növbəsi yoxdur, bu dövrün kilidlənmiş siqnal çatdırma sayını qaytarır), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` tsvirini qaytarır) və `local_wake`.
- `EpollDriver::cfg()` quruluşdakı `DriverCfg`-ı qaytarır; `register_aux_drain` zəif istinad köməkçi boşaltma qançonu qeydiyyatdan keçirir; `fs` qurulduqda, `fs_pool_started` və `fs_pool` müvafiq olaraq bu dövrün disk havuzunun məlumatını verir və başlatır.
- `EpollWake` `RemoteWake`-ı tətbiq edir, `wake` istənilən xəttədən çağırıla bilər. Müəyyən edən `new_driver` tərəfindən yaradılır, klonlar eyni `eventfd`-i paylaşır; dövr bağlandıqdan sonra çağırış boş əməliyyata çevrilir.
- `hio_posix::aux::AuxDrain::drain` bu dövrü işlənən məqam sayını qaytarır. `submit_wait` yuxuya düşməzdən əvvəl və qayıtdıqdan sonra qeydə alınmış mənbələri bir dəfədən boşaldır, mərkəzi xətt daxil etdiyi məqamlar zaman sayğacı gözləmir.

### Topologiya və saat

- hio_linux_sys-in `LinuxTopo`-su `Topology`-ni tətbiq edir, icazəli məntiqi CPU-ları oxuyur və `pin_current`, `pin_verify` nüvə bağlamasını təklif edir.
- hio_linux_sys-in `LinuxClock`-u `Clock`-u tətbiq edir, `now_ns` monoton saatı oxuyur; `mono_now_ns` eyni saatın nanosekund vuruş qeydini qaytarır.
- `platform::IS_NATIVE` cari quruluşun Linux platformasına yönəldiyini göstərir.

### Soketlər və buferlər

`net` xüsusiyyətinin qurulması tələb olunur.

- `UnboundSock` hələ bir dövrə aid edilməmiş tsviri sarıyır, `AsRawFd` və `AsFd`-i tətbiq edir, `domain`, `sock_type` ilə protokol ailəsini və növünü göstərə bilər və dəyər əsasılı hədəf nüvəsinə köçürülər.
- `EpollSock` bir dövr tərəfindən qəbul edilmiş soketdir, `raw_fd`, `domain`, `sock_type` və `AsRawFd` təklif edir. Bu tip ümud xəttli deyil; bağlandıqdan sonra `raw_fd` `-1` qaytarır.
- `EpollBufPool` və `EpollManagedBuf` [hio_buf](https://docs.rs/hio_buf)-da `ManagedBufPool` və `ManagedBuf` üçün tip aliqlarıdır, digər arxa planlarla eyni tətbiqi paylaşır.
- `EpollDriver` `NetDriver`-ı tətbiq edir: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` və standart `sock_drop`; həmçinin `NetStdDriver` tətbiq edir, `sock_from_std_tcp` və `sock_from_std_udp` təklif edir.
- Yeni tsvirlər vahid şəkildə blok etməmə və `FD_CLOEXEC` təyin olunur, `SockCfg` əsasından ünvan təkrar istifadəsi, göndə-qəb buferi və `IPV6_V6ONLY` kimi parametrlər tətbiq olunur.

### TCP və fayl göndərişi

`tcp` xüsusiyyətinin qurulması tələb olunur.

- `EpollDriver` `TcpDriver`-ı tətbiq edir: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` və `tcp_shutdown`.
- `tcp_connect_with` əvvəl adəti qoşulmanı tamamlayır sonra ilk paketi göndərir; asinxron qoşulma yazıla bilən hazırlıqdan siqnal alır və `SO_ERROR` ilə uğur və rəddi ayırır.
- `tcp_recv_managed` yalnız kernelin çatdırdığı oxuma hazırlığını qəbul edir, hər soket üçün 3 bit uyğunlaşdırıcı ölçü sinfi (K1/K2/K4/K16/K64, başlanğıc K4) ilə havuz bloku icarə alır: blok tutumunu dolduran oxuma bir sinf artırır, ardıcaldı qısa oxuma bir sinf azaldır, `EAGAIN` sinfi saxlayır. İsti yol `FIONREAD` çağırmaır, `MSG_PEEK` ilə qədim kənar yoxlanışı da lazım deyil; `FIONREAD` yalnız `NetExtDriver::sock_fionread` ictimai qabiliyyət sorğu interfeysi kimi saxlanılır.
- Vektor qəb `readv`, vektor göndəriş `MSG_NOSIGNAL` ilə `sendmsg` istifadə edir, 16-dan az `iovec` stekdə saxlanılır, üstü halda yığa köçürülür və `UIO_MAXIOV` məhdudiyyətinə tabi olur. `tcp_send_zc` `epoll`-da sıfır kopya yolu yoxdur, `tcp_send` ilə eynidir.
- `fs` və `tcp` eyni zaman qurulduqda, `SendFileDriver::send_file_raw` `sendfile` ilə fayl intervalını daşıyır; offset `i64` təmsil oluna bilən intervaldan keçirsə xəta verir, uzunluq qalan təmsil oluna bilən intervala görə kəsilib, sıfır uzunluq istəyi birbaşa qaytarılır.
- `ktls` açıldıqdan sonra `EpollSock`-in `AsKtlsFd` həyata keçirilməsi `ktls_supported` ilə `probe_kernel_tls`-in keşdə saxlanılan nəticələrini hesabatlaşdırır, `install_ktls` `install_ktls_stream` vasitəsilə axın-olmayan tutucuları rədd etdikdən sonra göndəriş/qəbuz açarlarını quraşdırır; bu xüsusiyyət açılmadıqda `AsKtlsFd` boş həyata keçirilmədir, qabiliyyət biti tərkdir.

### UDP ötürmə

`udp` xüsusiyyətinin qurulması tələb olunur.

- `EpollDriver` `UdpDriver`-i həyata keçirir: sinxron konfiqurasiya `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asinxron göndəriş/qəbuz `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; bloklayıcı olmayan sürətli yol `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Qələm limiti 64 datagramdır. Qələm göndə-qəb öncə bir `recvmmsg`, `sendmmsg` ilə bütün qələmi tamamlayır, kerneldə tətbiq olunmamışsa paket-paket `recvmsg`, `sendmsg`-ə düşür.
- `set_gro` `UDP_GRO` qurur; `gso_max_seg` bir səbəb tənzimləmə ilə `UDP_SEGMENT` dəstəyini kəşf edir, ünvansahəsinə görə yükləmə limiti qaytarır (IPv4 65507, IPv6 65487), kəşf uğursuz və ya reset uğursuz olduqda 1 qaytarır; `udp_send_gso` maksimum 64 parçanı bir `UDP_SEGMENT` daşıyan `sendmsg`-da birləşdirir.
- Qoşulmuş soketin məqsəd ünvanı qəb və `udp_connect` keşindəki qarşı tərəf tərəfindən yoxlanılır, qələm göndəriş hər qələmdə `getpeername` çağırmaır; məqsəd ünvanı üst-üstə düşməz `EISCONN` ilə rədd edilir.

### Unix domen soketləri

`uds` xüsusiyyətinin qurulması tələb olunur.

- `EpollDriver` `UdsDriver`-ı tətbiq edir: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` və `uds_shutdown`, fayl sistemi yolu və birinci baytı NUL olan abstrad adları dəstəkləyir.
- `uds_bind` `EADDRINUSE`-ə düşəndə əvvəl yolu kəşf edir; yalnız hələ soket faylı olan və qoşulmayıb qalan köhnə qeydlər silinib təkrarlanır, aktiv dinləyicilər və adətən fayllar əvvəlki vəziyyətində qalır.

### Fayl əməliyyatları

`fs` xüsusiyyətinin qurulması tələb olunur.

- `EpollFile` `raw_fd`, `AsRawFd` və `Debug` təklif edir. Bağlandıqdan sonra `raw_fd` `-1` qaytarır.
- `EpollDriver` `FsDriver`-ı tətbiq edir: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standart `file_drop`, həmçinin `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` `O_DIRECT` və keşi bağlama göstərişlərini dəstəkləyir; mövqeyi oxu-yazı `pread` və `pwrite` istifadə edir, ortaq fayl imlecini hərəkət etdirmir; `file_sync`-in `SyncMode::Data` və `Barrier` `fdatasync`-dan keçir, `Full` `fsync`-dan keçir.
- `EpollDriver` `FsExtDriver`-ı tətbiq edir: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` və `fs_set_time`.

### Siqnallar

`signal` xüsusiyyətinin qurulması tələb olunur.

- `EpollDriver` `SignalDriver`-ı tətbiq edir, `Cap::signal` `POSIX_SUPPORTED`-dur, `signal_open`, `signal_next` və `signal_close` təklif edir; siqnal müəyyən edəni `hio_linux_sys::signal::LinuxSignal`-dir, `io_uring` arxa planı ilə eyni proses səviyyəli siqnal qeydiyyatı və emalatçısını paylaşır.
- Qoruma vəziyyəti sürücüdə keşdə saxlanılır, `signal_open` həqiqi edir, `signal_close` və dövr bağlananda real vəziyyətə görə yenilənir; dinləmə olmayan dövr siqnal vəziyyəti borcunu almayıb.

### Ümudplatformalı quruluş

Linux olmayan məqsədlərdə crate əsas mövzusu boşdur, sürücü, şəbəkə, fayl və siqnal tipləri mövcud deyil. Yuxarı qat iş sahəsi buna görə macOS, Windows və s. mühitlərdə ümudplatformalı kompilasiya və yoxlama tamamlaya bilər.
