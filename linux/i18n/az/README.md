[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio zamanın Linux arxa tərəfi, birbaşa `io_uring` əsas kernel qovşaqları üzərində reallaşdırılır; tək mərkəz icra dairəsinə topologiya kəşfi, hibrid oyanma, sabit fayl yuvaları, TCP, kernel TLS, UDP partiya işlənməsi və bölmə birləşdirməsi, Unix sahə socketləri və fayl asinxron primitivlər təmin edir.

Tamamlanmış kernel sorğuları qaytarılmadacaq qədər bufer və təsvir statusunu saxlayır, adi sistem işləri isə heç bir həlqəyə aid deyil. `hio_linux` həlqə nümunəsini, yoldakı yuvaları və bufer hovuzunu tək iş mərkəzinə sabitləşdirir, yalnız işlər arasında `LinuxWake` oyanma tutacığını paylaşır; oyanma əvvəlcə ortaq atom oyanma bayrağından keçir, eyni prosesin iş mərkəzi birbaşa mesaj həlqəsi vasitəsilə tamamlanma hadisələrini ötürə bilər.

## Əsas xüsusiyyətlər

- Sıfır qablaşdırma kernel qovşaqları: göndəriş növbəsi elementləri, tamamlanma növbəsi elementləri və ortaq həlqə başları kernel ABI üzrə bayt-bayt xəritə olunur, derləmə zamanı ölçü və yerdəyişmə iddiaları ilə təsdiqlənir, üçüncü tərəf qablaşdırma kitabxanasından keçmir.
- Tədrici xüsusiyyət razılaşması: həlqə başlanğıcı kernel versiyasının dəstək dərəcəsinə görə `EINVAL` bayraqlarına geri düşür, əməliyyat kodu kəşfi və həlqə təsvircisi qeydiyyatı maksimum dərəcədə aktivləşdirilir və çatışmayan hallarda ümumi yola keçilir.
- Hibrid mərkəz arası oyanma: `LinuxWake` oyanma bayrağını, `eventfd`-ni və hədəf həlqə təsvircisini saxlayır; hədəf mərkəz yataqda deyilsə sistem çağırması tetiklənmir, iş mərkəzləri arası əvvəlcə `IORING_OP_MSG_RING` sıfır tutacığlı ötürmə ilə gedir, adi işlər `eventfd`-yə geri düşür.
- Asinxron ləğv və yetim toplama: `OpFuture` yoldakı halda tərk edildikdə bufer mülkiyyətini yuva kontekstinə köçürür və asinxron ləğv növbəsinə qoyur, kernel gecikməli qaytarışından sonra bufer, bufer həlqəsinin ödənmiş bloku və ya yeni qəbul təsvircisi buraxılır.
- Tək göndəriş gözləməsi: oyanma sorğusu və stallaşdırılmış göndərişlər eyni `submit_and_wait(1, ...)` vasitəsilə kernel-ə daxil olur; gözləmə turu artıq göndəriş üçün əlavə sistem çağırışı ödəmir.
- Məqsədli buferlərin təkrar istifadəsi: qısa yol açılışları və kiçik scatter-gather driver daxilindəki `ScratchPool`-u ortaq şəkildə istifadə edir; yol buferləri və `iovec` cədvəlləri turlar arasında təkrar istifadə olunur, boşda isə saxlama limiti əsasında boğulma ilə geri qaytarılır.
- Tək slot axtarışı: başa çatma hadisələri bir `get_checked_mut` çağırışı ilə həm nəslin təsdiqlənməsini, həm də slotun əldə edilməsini həyata keçirir; azad olunmuş və ya müddəti bitmiş başa çatmalar birbaşa atılır, cədvəldə təkrar axtarış aparılmır.
- Sinxron ləğv: `LinuxFile` və `LinuxSock` tək nüvəli `Rc<OwnedFd>`-ni paylaşır; yerdə qalan əməliyyatların hər biri klon saxlayır; `Drop` standart `file_drop` / `sock_drop` vasitəsilə çağırış əleyhinədə lğə etibarlı şəkildə azad olunur, tapşırıq növbəyə qoyulmur.
- Şərti boş geri qaytarma: `has_dirty_reclaim` yalnız slab geri qaytarıla bilən səhifələr ehtiva etdikdə, geri qaytarma qancığı qeydə alındıqda və ya stallaşdırılmış bufer saxlama limitini aşdıqda doğru qoyulur; boş dönən döngə beləliklə boşdan-boşa fırlanmadan sonsuza qədər bloklaya bilir.
- Ortogonal xüsusiyyət dilimləri: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` hər biri müstəqil qapılı derlənir; Linux-dan fərqli hedeflər normal derlənməyə davam edir, yalnız `LinuxError` çıxarılır.

## Xüsusiyyət qapıları

| Xüsusiyyət adı           | Birgə aktivləşdirən                  | Əlavə qabiliyyət                                                                                                                            |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Defoltdan boş xüsusiyyət | Yox                                  | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                        |
| `net`                    | Yox                                  | Seyrek sabit fayl yuvaları cədvəli, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                           |
| `tcp`                    | `net`                                | `TcpDriver` reallaşdırması, bufer həlqəsi idarə olunan qəbul (daxil: `ENOBUFS` təzədən doldurma) və `SEND_ZC` sıfır kopya yazı geri düşməsi |
| `ktls`                   | Yox (`tcp` ilə birlikdə açılmalıdır) | `SOL_TLS` / `TCP_ULP` açar quraşdırması və `AsKtlsFd`                                                                                       |
| `udp`                    | `net`                                | `UdpDriver` reallaşdırması, 64 pakət partiya göndəriş/qəbulu, GSO/GRO bölmə birləşdirməsi və bloklayanmayan partlayma sürət yolu            |
| `uds`                    | `net`                                | `UdsDriver` reallaşdırması, `AF_UNIX` yol və abstrakt socket asinxron bağlantı qurma, göndəriş/qəbul                                        |
| `fs`                     | Yox                                  | `LinuxFile`, `FsDriver` sabit mövqe oxuma-yazma, `O_DIRECT`, `fsync`/`fdatasync`, öncədən ayrılma və kataloq idarəetməsi                    |

`fs` və `tcp` eyni zamanda açıqlıqda, `LinuxDriver` əlavə olaraq `SendFileDriver`-i reallaşdırır, boru hovuzu vasitəsilə `splice` üzrə fayldan socket-ə sıfır kopya ötürməni tamamlayır.

## Fayl düzülüşü

- `src/lib.rs`: modul quruluşu, xüsusiyyət qapıları və crate kökü açıq çıxarışlar.
- `src/error.rs`: `LinuxError` və `io::Error`-a çevrilmə.
- `src/topo.rs`: `LinuxTopo` topologiya təhlili (cgroup/cpuset kvotalarına əməl olunur) və `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` kernel strukturları, sabitlər, `op_code` və sistem çağırması qablaşdırması.
- `src/uring/ring.rs`: həlqə yaddaş xəritələnməsi, göndəriş və tamamlanma imleci irəliləməsi.
- `src/uring/mod.rs`: `LinuxPlatform` və `LinuxDriver` hadisə dairəsi reallaşdırması.
- `src/wake.rs`: atom oyanma bayrağı, `eventfd` və mesaj həlqəsi oyanma reallaşdırması `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` ləğv-toplama vəziyyət mexanizmi və timeout primitivləri.
- `src/net.rs`: seyrek sabit fayl yuvaları, `LinuxSock`, `UnboundSock`, `LinuxBufPool` və `NetDriver`.
- `src/bufring.rs`: kernel qeydiyyat bufer həlqəsi `PbufRing` və yuva toplama.
- `src/tcp.rs`: `TcpDriver`, vektor göndəriş/qəbulu və `MSG_FASTOPEN` bağlantı qurma.
- `src/tcp_zc.rs`: idarə olunan qəbul, bufer həlqəsi `ENOBUFS` öz-özlüyündə bərpası və `SEND_ZC` sıfır kopya göndəriş.
- `src/ktls.rs`: `SOL_TLS` açar strukturları və `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO idarə mesajı kodlaşdırma/decodlaşdırma və dəstəklənməyən kernel üçün avtomatik geri düşmə.
- `src/uds.rs`: `UdsDriver` və yetim bağlantı qəbul təsvircisi toplama.
- `src/fs.rs`: `LinuxFile` və `FsDriver` tam asinxron fayl, kataloq və sinxron primitivlər.
- `src/splice.rs`: boru hovuzu idarəetməsi və `SendFileDriver`.
- `examples/wake_cancel.rs`: işlər arası oyanma, asinxron boş əməliyyat və timeout bufer qaytarışı nümunəsi.

## İstifadə və interfeys

Aşağıdakı tam icra olunan nümunə `examples/wake_cancel.rs`-a uyğundur:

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

### Əsas driver və mərkəz arası oyanma

- `LinuxPlatform` `Platform`-i reallaşdırır, `new_driver` vasitəsilə cari işə bağlı `Rc<LinuxDriver>` və işlər arasında ötürülə bilən `LinuxWake` yaradır.
- `LinuxDriver` `IoDriver`-i təmin edir (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), həmçinin `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` və vəziyyət müşahidə üsullarını (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) təqdim edir.
- `LinuxWake` `RemoteWake`-i reallaşdırır, `wake` adi işlər üçün istifadə olunur, `wake_from_core` isə çağırıçı işin driver-a sahiblik etdiyi halda əvvəlcə mesaj həlqəsi birbaşa ötürmə ilə gedir.
- `op_code` daxili sondların istifadə etdiyi `io_uring` əməliyyat kodu sabitlərini açıqlayır.

### Topologiya kəşfi və saat

- `LinuxTopo` `Topology`-i reallaşdırır, sistem CPU, NUMA düyüləri, hiperthreadinq qrupları və cpuset/cgroup məhdudiyyətlərini oxuyur, mərkəz yaxınlığı bağlamasını təmin edir.
- `LinuxClock` `Clock`-u reallaşdırır, `mono_now_ns` monoton nanosekund zaman damını qaytarır.
- `platform::IS_NATIVE` cari derləmənin Linux platformasına yönəldilib-yoxluğunu qeyd edir.

### Ümumi socket və sabit fayl cədvəli

`net` xüsusiyyətinin açılması tələb olunur.

- `UnboundSock` konkret `io_uring` həlqəsinə bağlanmamış əsas socket təsvircisini qablaşdırır (`AsRawFd` və `AsFd` reallaşdırır, `domain` / `sock_type` protokol ailəsi və növünü göstərir), `sock_adopt` vasitəsilə hədəf mərkəzə köçürülə bilər.
- `LinuxSock` ixtiyari sabit fayl yuvası indeksi ilə bağlanır (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), mülkiyyət tərk edildikdə yuvanı avtomatik ləğv edir və təsvircini bağlayır.
- `LinuxBufPool` və `LinuxManagedBuf` səhifə arenası idarəetməli qəbul buferləri təmin edir; kernel bufer həlqəsi qeydiyyatını dəstəkləyir (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` `NetDriver`-i təmin edir (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, standart `sock_drop`), həmçinin sabit fayl cədvəli müşahidəsi və sorğu ardıcılıqlarını (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) təqdim edir.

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

- `fs` xüsusiyyəti açılanda `LinuxFile` (`raw_fd` və `AsRawFd`) ixrac olunur; `LinuxDriver` `FsDriver`-i təmin edir və `direct_supported` yoxlaması, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` və `SyncMode::Barrier` `IORING_FSYNC_DATASYNC`-dən keçir), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standart `file_drop`, həmçinin `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` təqdim edir.
- `fs` və `tcp` eyni zamanda açıqlıqda, `LinuxDriver` `SendFileDriver::send_file_raw`-ı reallaşdırır, mərkəz içində cütləşmiş boruları keşləyir və `splice` vasitəsilə fayl aralıqlarını axın socketinə asinxron ötürür.

### Linux-dan fərqli cross-derləmə

Linux-dan fərqli hedeflərdə driver, şəbəkə və fayl tipləri çıxarılmır, yalnız `LinuxError` və `From<LinuxError> for io::Error` saxlanılır; yuxarı səviyyə iş qurğusunun macOS, Windows və s. mühitlərdə cross-platform derləmə və yoxlamasını təmin edir.
