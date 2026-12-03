# hio_linux

hio çalışma zamanının Linux arxa planı, eyni vaxtda `io_uring` tamamlanma-əsaslı hadisə dövrü və `epoll` hazırlıq-əsaslı hadisə dövrü təqdim edir; tək çekirək icra dövrünə topologiya kəşfi, cross-thread oyanış, sabit fayl yuvası, TCP, kernel TLS, UDP partiyası və parçalanma birləşdirməsi, Unix domen yuvası və fayl asimrik primitivlər təqdim edir.

Buraxılış iş mühitinə görə arxa planı avtomatik seçir: yeni kernel `io_uring`-dən istifadə edir, köhnə kernel və ya məhdudlaşdırılmış konteyner isə `epoll`-ə qaytarılır. Hər iki dövr eyni ictimai tipləri paylaşır; `LinuxDriver` və bütün handle-lar kompilasiya dövründə arxa plan enum-u olduğu üçün protokol qatı faktiki həyata keçirməni qavramaq məcburiyyəti yoxdur.

Tamamlanma-əsaslı kernel tələbləri qaytarılandan əvvəl buffer və təsvir vəziyyətini saxlayır, adi sistem threadləri isə heç bir halqa aid deyil. `hio_linux` halqa nümunəsini, gedən yuvaları və buffer havuzunu tək işçi çəkirinə sabitləyir, yalnız cross-thread oyanış handle-si `LinuxWake`-i paylaşır; oyanış əsasən paylaşılmış atomik ayıq flag-larından keçir, eyni prosesdə işçi çekirəklər birbaşa mesaj halqası ilə tamamlanma hadisələrini göndərə bilər.

## Əsas xüsusiyyətlər

- İkitərəfli avtomatik uyğunlaşma: `LinuxBackend` avtomatik, məcburi `io_uring` və məcburi `epoll`-u fərq edir; avtomatik rejim kəşf nəticəsini proses səviyyəli üç vəziyyətli keşdə saxlayır (naməlum, mövcud, mövcud deyil). Naməlum olduqda əvvəl `io_uring_disabled` yoxlanılır, sonra faktiki halqa qurulur; uğur "mövcud" kimi qeyd olunur, qabiliyyət rəddi isə "mövcud deyil" kimi; mövcud olduqda birbaşa halqa qurulur, işləmə zamanı qadağa olarsa "mövcud deyil" kimi qeyd olunur; mövcud deyilsə birbaşa `epoll`-ə keçilir. Müvəqqətli resurs çatışmazlığı yalnız qaytarır, keş dəyişdirilmir.
- Uğursuzluq dərhal qaytara: `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` və ya `EINVAL` qaytarırsa, daimi "mövcud deyil" kimi qeyd olunur və `epoll`-ə keçilir; `io_uring_disabled=2` olan sistemlərdə kəşf aparılmır. Müvəqqətli çatışmazlıqdan başqa qalan xatəlar olduğu kimi yuxarı qalxır və keşlənir.
- Handle-lar arxa planlar arasında dərhal xata verir: `epoll` dövrünün yuvası və ya faylını `io_uring` sürücüsünə vermək `InvalidInput` qaytarır, həmin dövrə aid olmayan təsvircini toxunmur.
- Sıfır qablaşdırma kernel qovşaqları: göndəriş növbəsi elementləri, tamamlanma növbəsi elementləri və ortaq həlqə başları kernel ABI üzrə bayt-bayt xəritə olunur, derləmə zamanı ölçü və yerdəyişmə iddiaları ilə təsdiqlənir, üçüncü tərəf qablaşdırma kitabxanasından keçmir.
- Tədrici xüsusiyyət razılaşması: həlqə başlanğıcı kernel versiyasının dəstək dərəcəsinə görə `EINVAL` bayraqlarına geri düşür, əməliyyat kodu kəşfi və həlqə təsvircisi qeydiyyatı maksimum dərəcədə aktivləşdirilir və çatışmayan hallarda ümumi yola keçilir.
- Hibrid mərkəz arası oyanma: `LinuxWake` oyanma bayrağını, `eventfd`-ni və hədəf həlqə təsvircisini saxlayır; hədəf mərkəz yataqda deyilsə sistem çağırması tetiklənmir, iş mərkəzləri arası əvvəlcə `IORING_OP_MSG_RING` sıfır tutacığlı ötürmə ilə gedir, adi işlər `eventfd`-yə geri düşür.
- Asinxron ləğv və yetim toplama: `OpFuture` yoldakı halda tərk edildikdə bufer mülkiyyətini yuva kontekstinə köçürür və asinxron ləğv növbəsinə qoyur, kernel gecikməli qaytarışından sonra bufer, bufer həlqəsinin ödənmiş bloku və ya yeni qəbul təsvircisi buraxılır.
- Tək göndəriş gözləməsi: oyanma sorğusu və stallaşdırılmış göndərişlər eyni `submit_and_wait(1, ...)` vasitəsilə kernel-ə daxil olur; gözləmə turu artıq göndəriş üçün əlavə sistem çağırışı ödəmir.
- Məqsədli buferlərin təkrar istifadəsi: qısa yol açılışları və kiçik scatter-gather driver daxilindəki `ScratchPool`-u ortaq şəkildə istifadə edir; yol buferləri və `iovec` cədvəlləri turlar arasında təkrar istifadə olunur, boşda isə saxlama limiti əsasında boğulma ilə geri qaytarılır.
- Tək slot axtarışı: başa çatma hadisələri bir `get_checked_mut` çağırışı ilə həm nəslin təsdiqlənməsini, həm də slotun əldə edilməsini həyata keçirir; azad olunmuş və ya müddəti bitmiş başa çatmalar birbaşa atılır, cədvəldə təkrar axtarış aparılmır.
- Sinxron ləğv: `LinuxFile` və `LinuxSock` tək nüvəli `Rc<OwnedFd>`-ni paylaşır; yerdə qalan əməliyyatların hər biri klon saxlayır; `Drop` standart `file_drop` / `sock_drop` vasitəsilə çağırış əleyhinədə lğə etibarlı şəkildə azad olunur, tapşırıq növbəyə qoyulmur.
- Şərti boş geri qaytarma: `has_dirty_reclaim` yalnız slab geri qaytarıla bilən səhifələr ehtiva etdikdə, geri qaytarma qancığı qeydə alındıqda və ya stallaşdırılmış bufer saxlama limitini aşdıqda doğru qoyulur; boş dönən döngə beləliklə boşdan-boşa fırlanmadan sonsuza qədər bloklaya bilir.
- Perpendikular xüsusiyyət dilimləri: `uring`, `poll` və `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` hər biri müstəqil kompilasiya qapalı ilə idarə olunur; Linux-dan başqa hədəflər boş library kimi kompilasiya olunur, bu yuxarı iş sahəsinin cross-platform yoxlamasını tamamlamasını təmin edir.
- Aqır və mühit kəşfi: `tune` modul `topology/core_type` və `cpu_capacity`-ni oxuyaraq Perf/Eff çəkirəklərini fərq edir (faylın olmaması və ya qiymətin naməlum olması halında hamısı Perf sayılır), bu prosesin cgroup v2 `cpu.max` (və ya v1 `cpu,cpuacct` montajı altındakı `cpu.cfs_quota_us`) əcdad zənciri üzrə CPU kvotasını müəyyənləşdirir, ACPI platforma pilləsi və ya batareya vəziyyətindən aşağı enerjili rejimi müəyyənləşdirir; `profile_env` nəticəni `ProfileEnv`-a toplayır. `probe_eff_cpu_li` eyni kəşf ərzində enerji-əsaslı çekirək siyahısını verir, `confine_eff_cpu` bloklanma işçilərini həmin çoxluğa məhdudlaşdırır, `bind_local_numa` ilk icazə verilən çekirəyin NUMA düyünü üçün `MPOL_PREFERRED` qurur, topologiyaya artıq malik olan çağıran tərəflər `bind_local_numa_node` ilə düyünü birbaşa göstərirlər; kernel dəstəkləmədiyi, səlahiyyət çatışmazlığı və ya düyün sərhədindən kənar olunduqda `false` qaytarılır, uğursuzluq qeyd olunmur.
- Paylaşılan Linux primitivləri: topologiya, saat, siqnal motoru, partiya kataloq skanı, proses törətmə, paylaşılan yaddaş, fayl izləmə və kernel TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) mərkəzi halda həyata keçirilir, bu crate yalnız müqavilə bəndləməsi və yenidən ixrac edir.

## Xüsusiyyət qapıları

| Xüsusiyyət adı | Əlaqəli açılış      | Yeni qabiliyyət                                                                                 |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Defolt xüsusiyyətlər | `uring`, `poll`    | İkitərəfli arxa plan seçilə bilər                                                              |
| `uring`  | Yox                   | `io_uring` tamamlanma-əsaslı dövr, xam halqa əməliyyat kodu `op_code`                           |
| `poll`   | `hio_epoll`           | `epoll` hazırlıq-əsaslı dövr                                                                    |
| `net`    | Yox                   | Hər iki arxa planın ortaq `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` sabit fayl yuvası cədvəli |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` buffer halqası ilə idarəolunan qəbul ( `ENOBUFS` bərpası daxil) və `SEND_ZC`, `epoll` hazırlıq-əsaslı göndəriş/qəbul |
| `ktls`   | Yox                   | `SOL_TLS` / `TCP_ULP` açar quraşdırması; `tcp` eyni vaxtda açılanda `LinuxSock` `AsKtlsFd` həyata keçirir |
| `udp`    | `net`                 | `UdpDriver`, 64 pakət partiyası ilə göndəriş/qəbul və qeyri-bloklanma ani partiyası sürətli yolu; `io_uring`-də əlavə GSO/GRO parçalanma birləşdirməsi |
| `uds`    | `net`                 | `UdsDriver` həyata keçirilməsi, `AF_UNIX` yolu və abstrakt yuva asimrik bağlantı qurma, göndəriş/qəbul |
| `fs`     | Yox                   | `LinuxFile`, `FsDriver` möcəli oxu/yazma, `O_DIRECT`, `fsync`/`fdatasync`, öncə təyinat və kataloq idarəetməsi |
| `signal` | Yox                   | `SignalDriver`, `LinuxSignal`; hər iki arxa planın ortaq `sigaction` emalçısı və oyanış təsvirci yuvası |
| `shm`    | Yox                   | `ShmDriver` və `LinuxShm`                                                                      |
| `proc`   | Yox                   | `ProcSpawnDriver`, `proc_spawn` və `proc_kill`                                                  |
| `tty`    | Yox                   | `TtyDriver` və `LinuxRawGuard`                                                                 |
| `watch`  | Yox                   | `WatchDriver`, kataloq izləmə, proses çıxış gözləməsi və xam təsvirci gözləməsi                |

Minimum `uring` və ya `poll`-dan birinin aktiv olması tələb olunur, əks halda Linux hədəfi üçün kompilasiya uğursuz nəticələnir. Eyni vaxtda `fs` və `tcp` açılanda `LinuxDriver` əlavə `SendFileDriver` həyata keçirir: `io_uring` pərakəndə halqa `splice` istifadə edir, `epoll` isə `sendfile`-dən keçir.

## Fayl düzülüşü

Bu crate yalnız arxa plan seçimi və portable handle qatını saxlayır, hər iki hadisə dövrünün həyata keçirilməsi müvafiq arxa plan crate-lərində yerləşir.

- `src/lib.rs`: modul quruluşu, xüsusiyyət qapıları və crate kökü açıq çıxarışlar.
- `src/tune.rs`: P/E çekirək tipi və enerji-əsaslı çekirək siyahısı, cgroup CPU kvotası, aşağı enerjili rejim vəziyyəti və NUMA lokal bağlanma kəşfi.
- `src/select/mod.rs`: `LinuxBackend` seçimi, tək dəfəlik kəşf, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` və bütün handle enum-larının müqavilə önülməsi.
- `src/select/net.rs`: Hər iki arxa planın ortaq `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, eləcə də `LinuxSock`-un `AsKtlsFd` açar quraşdırması.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Hər sürücü müqaviləsini cari arxa plana `io_uring` və ya `epoll`-a önülməsi.
- Topologiya, saat, siqnal motoru, partiya kataloq skanı, proses törətmə, paylaşılan yaddaş, fayl izləmə və kernel TLS hio_linux_sys tərəfindən həyata keçirilir, crate kökü yalnız `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` və kTLS interfeyslərini yenidən ixrac edir.
- `io_uring` tamamlanma-əsaslı həyata keçirilməsi (kernel ABI, halqa, ləğv, oyanış, yuva, buffer halqası və fayl primitivləri) [hio_uring](https://docs.rs/hio_uring)də yerləşir.
- `epoll` hazırlıq-əsaslı həyata keçirilməsi [hio_epoll](https://docs.rs/hio_epoll)da yerləşir.
- `examples/wake_cancel.rs`: işlər arası oyanma, asinxron boş əməliyyat və timeout bufer qaytarışı nümunəsi.

## İstifadə və interfeys

Aşağıdakı tam icra olunan nümunə `examples/wake_cancel.rs`-a uyğundur:

```rust
//! Tək Linux hadisə dövründə qarışıq oyanış, asimrik boş əməliyyat və timeout buffer qaytarılması.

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

  /// Demo icrası.
  pub fn run() -> io::Result<()> {
    // Xam boş əməliyyat və timeout yuvası yalnız tamamlanma-əsaslı arxa planda mövcuddur.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Adi sistem threadləri halqa saxlamır, buna görə yalnız hadisə sayını artıra bilər.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asimrik boş əməliyyat eyni dövr ilə tamamlanır.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout bufferi canlı saxlayır, muddət bitdikdə olduğu kimi qaytarılır.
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

### Arxa plan seçimi

- `LinuxBackend::Auto` avtomatik kəşfə görə avtomatik seçir: mühit dəyişəni `HIO_LINUX_BACKEND` əvvəl üstünlük alır, sonra `/proc/sys/kernel/io_uring_disabled` oxunur, nəhayət bir faktiki `io_uring_setup` yoxlaması aparılır; uğurla qurulmuş halqa birbaşa istifadəyə verilir, əlavə kəşf halqası yaratılmır.
- `HIO_LINUX_BACKEND` `auto`, `uring`, `io_uring`, `epoll` və `poll` qəbul edir, digər qiymətlər `InvalidInput` qaytarır.
- `LinuxDriver::with_backend` arxa planı açıq şəkildə məcbur edə bilər; kompilasiya olunmayan arxa plan tələbi `Unsupported` qaytarır.
- `LinuxDriver::backend` faktiki istifadə olunan `IoUring` və ya `Epoll`-u qaytarır.
- `LinuxPlatform::new_driver` `LinuxDriver::new`-a ekvivalentdir, avtomatik rejimdən istifadə edir.

### Əsas driver və mərkəz arası oyanma

- `LinuxPlatform` `Platform`-i reallaşdırır, `new_driver` vasitəsilə cari işə bağlı `Rc<LinuxDriver>` və işlər arasında ötürülə bilən `LinuxWake` yaradır.
- `LinuxDriver` `IoDriver`-i həyata keçirir (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) və `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` və vəziyyət müşahidə üsullarını təqdim edir (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). `epoll` arxa planında xam halqa yuvası yoxdur, bu müşahidə üsulları sıfır və ya `false` qaytarır, göndəriş üsulları isə `Unsupported` qaytarır.
- `LinuxWake` `RemoteWake`-i həyata keçirir, `wake` adi threadlər üçün, `wake_from_core` isə çağıran thread sürücünü saxlayır və hər iki uqun `io_uring` olduqda əvvəl mesaj halqası ilə birbaşa göndərişi üstün tutur, əks halda `eventfd`-ə qaytarır.
- `op_code` daxili sondların istifadə etdiyi `io_uring` əməliyyat kodu sabitlərini açıqlayır.

### Topologiya kəşfi və saat

- `LinuxTopo` `Topology`-i reallaşdırır, sistem CPU, NUMA düyüləri, hiperthreadinq qrupları və cpuset/cgroup məhdudiyyətlərini oxuyur, mərkəz yaxınlığı bağlamasını təmin edir.
- `LinuxClock` `Clock`-u reallaşdırır, `mono_now_ns` monoton nanosekund zaman damını qaytarır.
- `platform::IS_NATIVE` cari derləmənin Linux platformasına yönəldilib-yoxluğunu qeyd edir.

### Ümumi socket və sabit fayl cədvəli

`net` xüsusiyyətinin açılması tələb olunur.

- `UnboundSock` konkret hadisə dövrünə bağlanmamış alt yuva təsvircini təsvir edir (`AsRawFd` və `AsFd` həyata keçirir, `domain` / `sock_type` protokol ailəsi və tipi göstərir), `sock_adopt` ilə hədəf çekirəyə köçürülə bilər.
- `LinuxSock` `io_uring` və ya `epoll` variantından ibarətdir, `raw_fd`, `domain`, `sock_type` və `detach_fd` təqdim edir; `io_uring` variantında əlavə sabit fayl yuvası indeksi `fixed_idx` var, mülkiyyət strukturu zamanı yuva avtomatik ləğv olunur və təsvirci bağlanır.
- `LinuxBufPool` və `LinuxManagedBuf` səhifə arena idarəedilən qəbul bufferi təqdim edir, `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` müşahidəsi; `io_uring` variantında əlavə `pbuf_active`, `enobuf_cnt` və birbaşa `alloc`, `epoll` variantı kernel bayt göstərişi ilə ehtiyacə uyğun icarə götürür.
- `LinuxDriver`-in hər iki arxa planı `NetDriver`-i həyata keçirir (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, defolt `sock_drop`); sabit fayl cədvəli müşahidəsi (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll`-da sıfır qaytarır.

### TCP ötürmə və kernel şifrələmə

- `tcp` xüsusiyyəti açıldıqda, `LinuxDriver` `TcpDriver`-i reallaşdırır: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO bağlantı qurma dəstəyi), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` və `tcp_shutdown`.
- `tcp` və `ktls` eyni zamanda açıqlıqda, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` sabitləri və `TlsCryptoInfo` strukturları çıxarılır; `LinuxSock` kernel-ə göndəriş/qəbul açarlarını əlavə etmək üçün işlədilə bilən `AsKtlsFd` təmin edir.

### UDP partiya işlənməsi və bölmə birləşdirməsi

`udp` xüsusiyyətinin açılması tələb olunur.

- `LinuxDriver` `UdpDriver`-i reallaşdırır: sinxron tənzimləmə (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinxron tək pakət və partiya göndəriş/qəbulu (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) və bloklayanmayan sürət yolu (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Tək partiya yuxarı limiti 64 datagramdır; GSO tək pakət yükləmə limiti protokol ailəsinə görə IPv4 65507 bayt / native IPv6 65487 bayta enir (`gso_max_seg` sond məğlub olduqda və ya aşağı düşdüyü halda 1 qaytarılır); kernel `UDP_SEGMENT`-i dəstəkləməsə və ya hədd aşım xətası verərsə avtomatik bölmə və ya `sendmmsg` yoluna keçilir.

### Unix sahə socketləri

`uds` xüsusiyyətinin açılması tələb olunur.

- `LinuxDriver` `UdsDriver`-i reallaşdırır, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` və `uds_shutdown` təmin edir, yol və abstrakt ad sahəsi socketlərini dəstəkləyir.

### Fayl əməliyyatları və sıfır kopya göndəriş

- `fs` xüsusiyyəti açılanda `LinuxFile` (`raw_fd` və `AsRawFd`) ixrac olunur, `LinuxDriver` `FsDriver`-i həyata keçirir, `Cap::direct_io` doğrudur, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring`-da `SyncMode::Data` və `SyncMode::Barrier` `IORING_FSYNC_DATASYNC`-dən keçir, `epoll`-da uyğun `fdatasync`, `SyncMode::Full` isə `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, defolt `file_drop`, eləcə də `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` və `tcp` eyni vaxtda açılanda `LinuxDriver` `SendFileDriver::send_file_raw`-i həyata keçirir: `io_uring` çekirək içində cütlənmiş pərakəndə halqa saxlayaraq `splice` vasitəsilə fayl diapazonını axın yuvasına asimrik daşıyır, `epoll` isə eyni sıfır-kopya göndərişi `sendfile(2)` ilə tamamlayır.
- `io_uring` sabit bufferi dəstəkləyir: `register_buf_li` `IoSliceRaw` siyahısı ilə `IORING_REGISTER_BUFFERS` quraşdırır, `file_read_fixed_at` və `file_write_fixed_at` yuva indeksinə görə `READ_FIXED` / `WRITE_FIXED`-dən keçir, hər ötürüdə səhifə qəfəsinin saxlanmasının xərclərini azaldır; `unregister_buf_li` ləğv edir, sürücü strukturu zamanı halqa bağlanmadan əvvəl avtomatik ləğv olunur.
- `register_buf_li` `unsafe` üsuludur: quraşdırma müddətində buffer ünvanı və uzunluğu etibarlı qalmalıdır, buraxıla və ya yenidən təyinat verilə bilməz. `epoll` arxa planında sabit buffer cədvəli yoxdur, quraşdırma `Unsupported` qaytarır, ləğv isə boş əməliyyatdır.

### Linux-dan fərqli cross-derləmə

Linux-dan başqa hədəflərdə sürücülər, şəbəkə və fayl tipləri ixrac olunmur, crate gövdəsi boşdur, bu yuxarı iş sahəsinin macOS, Windows və s. mühitlərdə cross-platform kompilasiya və yoxlamasını tamamlamasını təmin edir.
