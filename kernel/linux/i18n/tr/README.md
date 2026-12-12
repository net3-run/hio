# hio_linux

hio çalışma zamanının Linux arka ucu; hem `io_uring` tamamlama tabanlı olay döngüsü hem de `epoll` hazırlık tabanlı olay döngüsü sunar. Tek çekirdekli yürütme döngüsüne topoloji algılama, işler arası uyandırma, sabit dosya yuvaları, TCP, çekirdek TLS, UDP toplu işleme ve segment birleştirme, Unix alan soketleri ve dosya eşzamansız temel işlemler sağlar.

Bir dağıtım paketi çalışma ortamına göre arka ucu otomatik olarak seçer: yeni çekirdekler `io_uring` kullanır, eski çekirdekler veya kısıtlı konteynerler `epoll`'a düşer. Her iki döngü de aynı ortak tipleri paylaşır; `LinuxDriver` ve tüm sapalar derleme zamanı arka ucunun birer sayacıdır, protokol katmanı gerçek uygulamanın farkında olmak zorunda değildir.

Tamamlama tabanlı çekirdek istekleri dönmelerinden önce tamponları ve betim durumunu sürekli tutar; sıradan sistem işleri ise hiçbir halka ile ilişkili değildir. `hio_linux`, halka örneklerini, uçuşta yuvaları ve tampon havuzlarını tek bir çalışma çekirdeğine sabitler; yalnızca işler arası uyandırma sapası `LinuxWake` paylaşılır. Uyandırma öncelikli olarak paylaşılan atomik uyanık bayrağı üzerinden yapılır; aynı süreçteki çalışma çekirdekleri tamamlama olaylarını doğrudan mesaj halkası iletebilir.

## Temel Özellikler

- Çift arka uç otomatik uyum: `LinuxBackend` otomatik, zorunlu `io_uring` ve zorunlu `epoll` modlarını ayırt eder. Otomatik mod, algılama sonucunu süreç düzeyinde üç durumlu önbelleğe kaydeder (bilinmiyor, kullanılabilir, kullanılamaz). Bilinmiyorsa önce `io_uring_disabled` kontrol edilir, ardından gerçekte halka oluşturulur; başarıda kullanılabilir olarak, yetenek reddedilmesinde kullanılamaz olarak kaydedilir. Kullanılabilirse doğrudan halka oluşturulur; çalışma zamanında devre dışı bırakılırsa kullanılamaz olarak değiştirilir. Kullanılamazsa doğrudan `epoll` üzerinden gider. Geçici kaynak eksikliği yalnızca düşürme yapar, önbelleği değiştirmez.
- Hatalarda anında düşürme: `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` veya `EINVAL` döndürdüğünde kalıcı olarak kullanılamaz kaydedilir ve `epoll`'a geçilir. `io_uring_disabled=2` olan sistemlerde algılama yapılmaz. Geçici eksiklik dışındaki diğer hatalar olduğu gibi yukarı iletilir ve önbelleğe alınmaz.
- Saplar arka uçlar arasında anında hata verir: `epoll` döngüsüne ait bir soketi veya dosyayı `io_uring` sürücüsüne vermek `InvalidInput` üretir; o döngüye ait olmayan tanımlayıcılara dokunulmaz.
- Sıfır sarmalayıcı çekirdek arayüzü: gönderim kuyruğu öğeleri, tamamlama kuyruğu öğeleri ve paylaşılan halka başı, çekirdek ABI'sine bayt bayt eşitlenir; derleme dönemi boyut ve ofset iddiaları ile doğrulanır, üçüncü taraf sarmalayıcı kütüphane kullanılmaz.
- Kademeli özellik müzakeresi: halka başlatma, çekirdek sürüm destek seviyesine göre `EINVAL` bayraklarını düşürür; işlem kodu keşfi ve halka betikçisi kaydı, mümkün olduğunca etkinleştirilir ve mevcut değilse genel yola düşer.
- Hibrit çekirdekler arası uyandırma: `LinuxWake`, uyanık bayrağını, `eventfd` ve hedef halka betikçisini tutar; hedef çekirdek uyku hâlinde değilse sistem çağrısı tetiklenmez, iş çekirdekleri arası öncelik `IORING_OP_MSG_RING` sıfır sapayla iletmeye aittir, sıradan iş parçacıkları `eventfd`'ye düşer.
- Asenkron iptal ve yetim geri kazanımı: `OpFuture`, yoldaki durum terk edildiğinde tampon sahipliğini yuva bağlamına devreder ve asenkron iptali sıraya koyar; çekirdek gecikmeli dönüşten sonra tamponu, tampon halkası ödünç bloğunu veya yeni kabul betikçisini serbest bırakır.
- Tek gönderim bekleme: Uyandırma yoklaması ve bekleyen gönderimler aynı `submit_and_wait(1, ...)` ile çekirdeğe alınır; bekleme turu artık gönderim için ek bir sistem çağrısı ödemez.
- Geçici tampon yeniden kullanımı: Kısa yol açma ve küçük dağıtım-toplama işlemleri sürücü içindeki `ScratchPool`'u paylaşır; yol tamponu ve `iovec` tablosu tur bazında yeniden kullanılır, boşta iken saklama sınırına göre sınırlı hızda geri alınır.
- Tek slot araması: Tamamlanma olayları tek `get_checked_mut` çağrısıyla nesli doğrulayıp slotu alır; serbest bırakılmış veya süresi dolmuş tamamlamalar doğrudan atılır, tablo tekrar aranmaz.
- Eşzamanlı sonlandırma: `LinuxFile` ve `LinuxSock` ortak tek `Rc<OwnedFd>` paylaşır; uçuştaki işlemler klon tutar; `Drop`, varsayılan `file_drop` / `sock_drop` üzerinden çağrı yapan iş parçacığında iptal güvenliğiyle serbest bırakır, kuyruğa görev koymaz.
- Koşullu boşta geri alma: `has_dirty_reclaim`, yalnızca slab'ta geri alınabilir sayfa varsa, geri alma kancası kayıtlıysa veya geçici tampon saklama sınırını aşıyorsa true yapar; bu sayede boşta döngü boş dönmeden sonsuza dek bekleyebilir.
- Ortogonal özellik dilimleri: `uring`, `poll` ile `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` birbirinden bağımsız olarak derleme zamanı kapılıdır; Linux dışı hedefler boş kütüphane olarak derlenir, üst düzey çalışma alanının platformlar arası denetimi tamamlayabilmesini sağlar.
- Donanım ve ortam algılama: `tune` modülü Perf/Eff çekirdekleri ayırt etmek için `topology/core_type` ve `cpu_capacity` dosyalarını okur (dosya yoksa veya değer bilinmiyorsa tümü Perf kabul edilir); bu sürecin cgroup v2 `cpu.max` (veya v1 `cpu,cpuacct` birimi altındaki `cpu.cfs_quota_us`) atas zinciri boyunca CPU kotaını belirler ve ACPI platform profili veya pil durumundan düşük güç modunu algılar; `profile_env` sonuçları `ProfileEnv` olarak toplar. `probe_eff_cpu_li` aynı algılamada enerji verimliliği çekirdeği listesini verir, `confine_eff_cpu` engellenen işçileri bu kümeyle sınırlar, `bind_local_numa` ilk izni verilen çekirdeğin NUMA düğümü için `MPOL_PREFERRED` ayarlar, topolojiye sahip çağrıcılar düğümü doğrudan belirtmek için `bind_local_numa_node` kullanır; çekirdek desteklemiyorsa, yetki yetersizse veya düğüm sınırı aşılırsa hata vermeden `false` döner.
- Ortak Linux temel işlemleri: topoloji, saat, sinyal motoru, toplu dizin tarama, süreç türetme, ortak bellek, dosya izleme ve çekirdek TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) tarafından merkezi olarak uygulanır; bu crate yalnızca sözleşme bağlama ve yeniden dışa aktarım yapar.

## Özellik Kapıları

| Özellik Adı   | Birlikte Açılan              | Yeni Yaptırımı                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Varsayılan Özellik | `uring`, `poll`       | Çift arka uç seçilebilir                                                                                   |
| `uring`  | Yok                    | `io_uring` tamamlama tabanlı döngü, ham halka komut kodu `op_code`                                                  |
| `poll`   | `hio_epoll`           | `epoll` hazırlık tabanlı döngü                                                                             |
| `net`    | Yok                    | İki arka uç tarafından ortak kullanılan `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` sabit dosya yuvaları tablosu |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` tampon halkasıyla yönetilen paket alma (`ENOBUFS` yeniden tamamlama dahil) ve `SEND_ZC`, `epoll` hazırlık tabanlı iletim/alım   |
| `ktls`   | Yok                    | `SOL_TLS` / `TCP_ULP` anahtar kurulumu; `tcp` ile birlikte açıldığında `LinuxSock` `AsKtlsFd` uygular                      |
| `udp`    | `net`                 | `UdpDriver`, 64 paket toplu iletim/alım ve engellenmemesiz patlama hızlı yolu; `io_uring` ayrıca GSO/GRO segment birleştirme                   |
| `uds`    | `net`                 | `UdsDriver` uygulaması, `AF_UNIX` yol ve soyut soketler için eşzamansız bağlantı/iletişim                                       |
| `fs`     | Yok                    | `LinuxFile`, `FsDriver` sabit konum okuma/yazma, `O_DIRECT`, `fsync`/`fdatasync`, önceden ayırma ve dizin yönetimi            |
| `signal` | Yok                    | `SignalDriver`, `LinuxSignal`; iki arka uç ortak `sigaction` işleyici ve uyandırma tanımlayıcı yuvası                   |
| `shm`    | Yok                    | `ShmDriver` ve `LinuxShm`                                                                      |
| `proc`   | Yok                    | `ProcSpawnDriver`, `proc_spawn` ve `proc_kill`                                                  |
| `tty`    | Yok                    | `TtyDriver` ve `LinuxRawGuard`                                                                 |
| `watch`  | Yok                    | `WatchDriver`, dizin izleme, süreç çıkış bekleme ve ham tanımlayıcı bekleme                                           |

En az `uring` veya `poll`'den biri gereklidir, aksi hâlde Linux hedefinde derleme başarısız olur. `fs` ve `tcp` aynı anda açıldığında `LinuxDriver` ek olarak `SendFileDriver` uygular: `io_uring` boru havuzunda `splice` kullanır, `epoll` `sendfile` kullanır.

## Dosya Düzeni

Bu crate yalnızca arka uç seçimi ve taşınabilir sapa katmanını barındırır; iki olay döngüsünün uygulaması ilgili arka uç crate'lerinde yer alır.

- `src/lib.rs`: Modül organizasyonu, özellik kapıları ve crate kök genel dışa aktarımı.
- `src/tune.rs`: P/E çekirdek türü ve enerji verimliliği çekirdeği listesi, cgroup CPU kotası, düşük güç durumu ve NUMA yerel bağlama algılama.
- `src/select/mod.rs`: `LinuxBackend` seçimi, tek seferlik algılama, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ve tüm sapa sayaçlarının sözleşme yönlendirmesi.
- `src/select/net.rs`: İki arka uç tarafından ortak kullanılan `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` ve `LinuxSock`'in `AsKtlsFd` anahtar tabanlı kurulumu.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Her sürücü sözleşmesini geçerli arka uca göre `io_uring` veya `epoll`'a yönlendirir.
- Topoloji, saat, sinyal motoru, toplu dizin tarama, süreç türetme, ortak bellek, dosya izleme ve çekirdek TLS hio_linux_sys tarafından uygulanır; crate kökü yalnızca `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` ve kTLS arayüzünü yeniden dışa aktarır.
- `io_uring` tamamlama tabanlı uygulaması (çekirdek ABI, halka, iptal, uyandırma, soket, tampon halkası ve dosya temel işlemleri) [hio_uring](https://docs.rs/hio_uring) içinde yer alır.
- `epoll` hazırlık tabanlı uygulaması [hio_epoll](https://docs.rs/hio_epoll) içinde yer alır.
- `examples/wake_cancel.rs`: İş parçacıkları arası uyandırma, asenkron boş işlem ve zaman aşımı tampon iadesi örneği.

## Kullanım ve Arayüz

Aşağıdaki tam çalışır örnek `examples/wake_cancel.rs` dosyasına karşılık gelir:

```rust
//! Tek bir Linux olay döngüsünde karışık uyandırma, eşzamansız boş işlem ve zaman aşımı tampon iadesi.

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

  /// Çalıştırma demo'su.
  pub fn run() -> io::Result<()> {
    // Ham boş işlem ve zaman aşımı yuvası yalnızca tamamlama tabanlı arka uçta bulunur.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Sıradan sistem işleri halka tutmadığından yalnızca olay sayacını artırabilir.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Eşzamansız boş işlem aynı döngü aracılığıyla tamamlanır.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Zaman aşımı tamponun canlı kalmasını sağlar, süre dolunca orijinal hâliyle iade edilir.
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

### Arka Uç Seçimi

- `LinuxBackend::Auto` varsayılan olarak otomatik algılama yapar: öncelik ortam değişkeni `HIO_LINUX_BACKEND`'dedir, ardından `/proc/sys/kernel/io_uring_disabled` okunur, son olarak gerçek bir `io_uring_setup` ile doğrulama yapılır; başarıyla oluşturulan halka doğrudan kullanıma verilir, ek algılama halkası oluşturulmaz.
- `HIO_LINUX_BACKEND` `auto`, `uring`, `io_uring`, `epoll` ve `poll` değerlerini kabul eder; diğer değerler `InvalidInput` döndürür.
- `LinuxDriver::with_backend` arka ucu açıkça zorlayabilir; derlenmemiş bir arka uç istenirse `Unsupported` döner.
- `LinuxDriver::backend` fiilen kullanılan `IoUring` veya `Epoll`'u döndürür.
- `LinuxPlatform::new_driver`, `LinuxDriver::new` ile eşdeğerdır ve otomatik modu kullanır.

### Temel Sürücü ve Çekirdekler Arası Uyandırma

- `LinuxPlatform`, `Platform` uygulamasını sağlar; `new_driver` ile mevcut iş parçacığına bağlı `Rc<LinuxDriver>` ve iş parçacıkları arası aktarılabilen `LinuxWake` oluşturulur.
- `LinuxDriver`, `IoDriver` uygular (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) ve `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ile durum gözlemleme yöntemleri (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) sunar. `epoll` arka ucunda ham halka yuvaları olmadığından bu gözlemleme yöntemleri sıfır veya `false` döner, gönderim yöntemleri `Unsupported` döner.
- `LinuxWake`, `RemoteWake` uygular; `wake` sıradan işler içindir, `wake_from_core` ise çağıran işin sürücüyü tuttuğu ve her iki ucun da `io_uring` olduğu durumda öncelikli olarak mesaj halkasıyla doğrudan iletim yapar, aksi hâlde `eventfd`'ye düşer.
- `op_code`, iç keşif araçlarının kullandığı `io_uring` işlem kodu sabitlerini dışa açar.

### Topoloji Keşfi ve Saat

- `LinuxTopo`, `Topology` uygulamasını sağlar; sistem CPU'larını, NUMA düğümlerini, aşırı iş parçacıklı grupları ve cpuset/cgroup kısıtlamalarını okuyarak çekirdek yakınlık bağlaması sunar.
- `LinuxClock`, `Clock` uygulamasını sağlar; `mono_now_ns` monoton nanosaniye zaman damgası döndürür.
- `platform::IS_NATIVE`, geçerli derlemenin Linux platformuna yönelik olup olmadığını belirtir.

### Genel Soketler ve Sabit Dosya Tablosu

`net` özelliğinin etkin olması gerekir.

- `UnboundSock`, henüz belirli bir olay döngüsüne bağlı olmayan alt katman soket tanımlayıcısını kapsar (`AsRawFd` ve `AsFd` uygular, `domain` / `sock_type` protokol ailesi ve türü için); `sock_adopt` ile hedef çekirdeğe taşınabilir.
- `LinuxSock`, `io_uring` veya `epoll` varyantlarından oluşur; `raw_fd`, `domain`, `sock_type` ve `detach_fd` sunar. `io_uring` varyantında ayrıca sabit dosya yuvası indeksi `fixed_idx` vardır; sahiplik çözümlendiğinde yuva otomatik olarak kayıttan çıkarılır ve tanımlayıcı kapatılır.
- `LinuxBufPool` ve `LinuxManagedBuf`, sayfa arenası üzerinden yönetilen alma tamponları sağlar; `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` gözlemlenir. `io_uring` varyantında ayrıca `pbuf_active`, `enobuf_cnt` ve doğrudan `alloc` bulunur; `epoll` varyantı çekirdek bayt ipuçlarıyla gerektiğinde kiralar.
- `LinuxDriver`'ın her iki arka ucu da `NetDriver` uygular (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, varsayılan `sock_drop`); sabit dosya tablosu gözlemleri (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` altında sıfır döner.

### TCP Aktarımı ve Çekirdek Şifreleme

- `tcp` özelliği etkinleştirildikten sonra `LinuxDriver`, `TcpDriver` uygulamasını sağlar; `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO bağlantı kurulumu desteği), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ve `tcp_shutdown` kapsar.
- `tcp` ve `ktls` birlikte açık olduğunda, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` sabitleri ve `TlsCryptoInfo` yapıları dışa aktarılır; `LinuxSock`, `AsKtlsFd` uygulaması aracılığıyla çekirdeğe alım-gönderim anahtarı enjeksiyonu sağlar.

### UDP Toplu İşleme ve Segment Agregasyonu

`udp` özelliğinin etkin olması gerekir.

- `LinuxDriver`, `UdpDriver` uygulamasını sağlar; senkron yapılandırma (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asenkron tek paket ve toplu alım-gönderim (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ve engellemez süratli yol (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) içerir.
- Tek toplu sınırları 64 datagramdır; GSO tek paket yük sınırı, protokol ailesine göre IPv4 65507 bayt / yerel IPv6 65487 bayt'a daraltılır (`gso_max_seg` keşfi başarısız olursa veya düşürülürse 1 döner); çekirdek `UDP_SEGMENT`'i desteklemiyorsa veya sınırı aşım hatası veriyorsa otomatik olarak bölme yapılır veya `sendmmsg` yoluna geçilerek gönderim tamamlanır.

### Unix Alan Soketleri

`uds` özelliğinin etkin olması gerekir.

- `LinuxDriver`, `UdsDriver` uygulamasını sağlar; `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ve `uds_shutdown` sunar, yol ve soyut ad alanı soketlerini destekler.

### Dosya İşlemleri ve Kopyasız Gönderim

- `fs` özelliği açıldığında `LinuxFile` (`raw_fd` ve `AsRawFd`) dışa aktarılır; `LinuxDriver` `FsDriver` uygular, `Cap::direct_io` doğru, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` altında `SyncMode::Data` ve `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` kullanır, `epoll` altında karşılığı `fdatasync`, `SyncMode::Full` `fsync` kullanır), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, varsayılan `file_drop`, ayrıca `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` ve `tcp` aynı anda açıldığında `LinuxDriver` `SendFileDriver::send_file_raw` uygular: `io_uring`, çekirdek içinde eşleştirilmiş boru havuzunu önbellekleme yoluyla `splice` ile dosya aralıklarını eşzamansız olarak akış soketine aktarır; `epoll` aynı sıfır kopyalı gönderimi `sendfile(2)` ile tamamlar.
- `io_uring` sabit tampon destekler: `register_buf_li`, `IoSliceRaw` listesiyle `IORING_REGISTER_BUFFERS` kaydeder; `file_read_fixed_at` ve `file_write_fixed_at`, yuva indeksine göre `READ_FIXED` / `WRITE_FIXED` kullanır, böylece her transferdeki sayfa kilitleme maliyeti ortadan kalkar. `unregister_buf_li` kaydı siler; sürücü çözümlendiğinde halka kapatılmadan önce otomatik olarak kayıt silinir.
- `register_buf_li` bir `unsafe` yöntemdir: kayıt sırasında tampon adresi ve uzunluğu geçerli kalmalı, serbest bırakılamaz veya yeniden atanamaz. `epoll` arka ucunda sabit tampon tablosu yoktur; kayıt `Unsupported` döner, kayıt silme boş işlemdir.

### Linux Dışı Çapraz Derleme

Linux dışı hedeflerde sürücü, ağ ve dosya tipleri dışa aktarılmaz; crate gövdesi boş kalır, böylece üst düzey çalışma alanının macOS, Windows gibi ortamlarda platformlar arası derleme ve denetimi tamamlayabilmesi sağlanır.
