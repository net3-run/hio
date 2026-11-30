[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio çalışma zamanı Linux arka ucu, doğrudan `io_uring` ham çekirdek arayüzü üzerine inşa edilmiştir; tek çekirdekli yürütme döngüsüne topoloji keşfi, hibrit uyandırma, sabit dosya yuvaları, TCP, çekirdek TLS, UDP toplu işleme ve segment agregasyonu, Unix alan soketleri ve dosya asenkron ilkel sağlar.

Yerleşik çekirdek istekleri, dönüşlerinden önce tampon ve betim durumunu sürekli tutar; sıradan sistem iş parçacıkları ise hiçbir halkaya bağlı değildir. `hio_linux`, halka örneğini, yoldaki yuvaları ve tampon havuzunu tek bir iş çekirdeğine sabitler; yalnızca `LinuxWake` uyandırma sapasını iş parçacıkları arası paylaşır. Uyandırma öncelikli olarak paylaşılan atomik uyanık bayrağı üzerinden yürütülür; aynı süreçteki iş çekirdekleri tamamlanma olaylarını doğrudan mesaj halkası aracılığıyla iletebilir.

## Temel Özellikler

- Sıfır sarmalayıcı çekirdek arayüzü: gönderim kuyruğu öğeleri, tamamlama kuyruğu öğeleri ve paylaşılan halka başı, çekirdek ABI'sine bayt bayt eşitlenir; derleme dönemi boyut ve ofset iddiaları ile doğrulanır, üçüncü taraf sarmalayıcı kütüphane kullanılmaz.
- Kademeli özellik müzakeresi: halka başlatma, çekirdek sürüm destek seviyesine göre `EINVAL` bayraklarını düşürür; işlem kodu keşfi ve halka betikçisi kaydı, mümkün olduğunca etkinleştirilir ve mevcut değilse genel yola düşer.
- Hibrit çekirdekler arası uyandırma: `LinuxWake`, uyanık bayrağını, `eventfd` ve hedef halka betikçisini tutar; hedef çekirdek uyku hâlinde değilse sistem çağrısı tetiklenmez, iş çekirdekleri arası öncelik `IORING_OP_MSG_RING` sıfır sapayla iletmeye aittir, sıradan iş parçacıkları `eventfd`'ye düşer.
- Asenkron iptal ve yetim geri kazanımı: `OpFuture`, yoldaki durum terk edildiğinde tampon sahipliğini yuva bağlamına devreder ve asenkron iptali sıraya koyar; çekirdek gecikmeli dönüşten sonra tamponu, tampon halkası ödünç bloğunu veya yeni kabul betikçisini serbest bırakır.
- Tek gönderim bekleme: Uyandırma yoklaması ve bekleyen gönderimler aynı `submit_and_wait(1, ...)` ile çekirdeğe alınır; bekleme turu artık gönderim için ek bir sistem çağrısı ödemez.
- Geçici tampon yeniden kullanımı: Kısa yol açma ve küçük dağıtım-toplama işlemleri sürücü içindeki `ScratchPool`'u paylaşır; yol tamponu ve `iovec` tablosu tur bazında yeniden kullanılır, boşta iken saklama sınırına göre sınırlı hızda geri alınır.
- Tek slot araması: Tamamlanma olayları tek `get_checked_mut` çağrısıyla nesli doğrulayıp slotu alır; serbest bırakılmış veya süresi dolmuş tamamlamalar doğrudan atılır, tablo tekrar aranmaz.
- Eşzamanlı sonlandırma: `LinuxFile` ve `LinuxSock` ortak tek `Rc<OwnedFd>` paylaşır; uçuştaki işlemler klon tutar; `Drop`, varsayılan `file_drop` / `sock_drop` üzerinden çağrı yapan iş parçacığında iptal güvenliğiyle serbest bırakır, kuyruğa görev koymaz.
- Koşullu boşta geri alma: `has_dirty_reclaim`, yalnızca slab'ta geri alınabilir sayfa varsa, geri alma kancası kayıtlıysa veya geçici tampon saklama sınırını aşıyorsa true yapar; bu sayede boşta döngü boş dönmeden sonsuza dek bekleyebilir.
- Ortogonal özellik dilimleri: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` her biri bağımsız şekilde kapılı derlenir; Linux dışı hedefler yine normal derlenir, yalnızca `LinuxError` dışa aktarılır.

## Özellik Kapıları

| Özellik Adı            | Birlikte Etkilen                 | Yeni Yetenek                                                                                                                                |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Varsayılan boş özellik | Yok                              | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                        |
| `net`                  | Yok                              | Seyrek sabit dosya yuvası tablosu, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                            |
| `tcp`                  | `net`                            | `TcpDriver` uygulaması, tampon halkası üzerinden yönetilen paket alımı (`ENOBUFS` yeniden besleme dahil) ve `SEND_ZC` kopyasız yazma düşüşü |
| `ktls`                 | Yok (`tcp` birlikte açık olmalı) | `SOL_TLS` / `TCP_ULP` anahtar kurulumu ve `AsKtlsFd`                                                                                        |
| `udp`                  | `net`                            | `UdpDriver` uygulaması, 64 paket toplu alım-gönderim, GSO/GRO segment agregasyonu ve engellemez süratli yol                                 |
| `uds`                  | `net`                            | `UdsDriver` uygulaması, `AF_UNIX` yol ve soyut alan asenkron bağlantı kurma-alım-gönderim                                                   |
| `fs`                   | Yok                              | `LinuxFile`, `FsDriver`定点 okuma-yazma, `O_DIRECT`, `fsync`/`fdatasync`, önceden tahsis ve dizin yönetimi                                  |

`fs` ve `tcp` birlikte açık olduğunda, `LinuxDriver` ek olarak `SendFileDriver` uygulamasını sağlar; boru havuzu aracılığıyla `splice` ile dosyadan sokaete kopyasız aktarımı tamamlar.

## Dosya Düzeni

- `src/lib.rs`: Modül organizasyonu, özellik kapıları ve crate kök genel dışa aktarımı.
- `src/error.rs`: `LinuxError` ve `io::Error` dönüşümü.
- `src/topo.rs`: `LinuxTopo` topoloji çözümlemesi (cgroup/cpuset kota kurallarına uyar) ve `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` çekirdek yapıları, sabitler, `op_code` ve sistem çağrısı sarmalayıcıları.
- `src/uring/ring.rs`: Halka bellek eşlemesi, gönderim ve tamamlama imleci ilerletme.
- `src/uring/mod.rs`: `LinuxPlatform` ve `LinuxDriver` olay döngüsü uygulaması.
- `src/wake.rs`: Atomik uyanık bayrağı, `eventfd` ve mesaj halkası uyandırma uygulaması `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` iptal-geri kazanma durum makinesi ve zaman aşımı ilkel.
- `src/net.rs`: Seyrek sabit dosya yuvaları, `LinuxSock`, `UnboundSock`, `LinuxBufPool` ve `NetDriver`.
- `src/bufring.rs`: Çekirdek kayıtli tampon halkası `PbufRing` ve yuva geri kazanımı.
- `src/tcp.rs`: `TcpDriver`, vektör alım-gönderim ve `MSG_FASTOPEN` bağlantı kurulumu.
- `src/tcp_zc.rs`: Yönetilen paket alımı, tampon halkası `ENOBUFS` öz-iyileşmesi ve `SEND_ZC` kopyasız gönderim.
- `src/ktls.rs`: `SOL_TLS` anahtar yapıları ve `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO kontrol mesajı kodlama-çözümleme ve kullanılabilir olmayan çekirdekte otomatik düşüş.
- `src/uds.rs`: `UdsDriver` ve yetim bağlantı kabul betikçisi geri kazanımı.
- `src/fs.rs`: `LinuxFile` ve `FsDriver` tam asenkron dosya, dizin ve senkronizasyon ilkel seti.
- `src/splice.rs`: Boru havuzu yönetimi ve `SendFileDriver`.
- `examples/wake_cancel.rs`: İş parçacıkları arası uyandırma, asenkron boş işlem ve zaman aşımı tampon iadesi örneği.

## Kullanım ve Arayüz

Aşağıdaki tam çalışır örnek `examples/wake_cancel.rs` dosyasına karşılık gelir:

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

### Temel Sürücü ve Çekirdekler Arası Uyandırma

- `LinuxPlatform`, `Platform` uygulamasını sağlar; `new_driver` ile mevcut iş parçacığına bağlı `Rc<LinuxDriver>` ve iş parçacıkları arası aktarılabilen `LinuxWake` oluşturulur.
- `LinuxDriver` `IoDriver`'i uygular (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) ve `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ile durum gözlem yöntemlerini (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) sağlar.
- `LinuxWake`, `RemoteWake` uygulamasını sağlar; `wake` sıradan iş parçacıkları içindir, `wake_from_core` çağrı iş parçacığı sürücüyü tuttuğunda öncelikli olarak mesaj halkası doğrudan iletimi kullanır.
- `op_code`, iç keşif araçlarının kullandığı `io_uring` işlem kodu sabitlerini dışa açar.

### Topoloji Keşfi ve Saat

- `LinuxTopo`, `Topology` uygulamasını sağlar; sistem CPU'larını, NUMA düğümlerini, aşırı iş parçacıklı grupları ve cpuset/cgroup kısıtlamalarını okuyarak çekirdek yakınlık bağlaması sunar.
- `LinuxClock`, `Clock` uygulamasını sağlar; `mono_now_ns` monoton nanosaniye zaman damgası döndürür.
- `platform::IS_NATIVE`, geçerli derlemenin Linux platformuna yönelik olup olmadığını belirtir.

### Genel Soketler ve Sabit Dosya Tablosu

`net` özelliğinin etkin olması gerekir.

- `UnboundSock`, belirli bir `io_uring` halkasına bağlanmamış alt katman soket betikçisini sarmalar (`AsRawFd` ve `AsFd` uygulaması; `domain` / `sock_type` ile protokol ailesi ve türü görüntülenebilir); `sock_adopt` ile hedef çekirdeğe taşınabilir.
- `LinuxSock`, isteğe bağlı sabit dosya yuvası dizini bağlar (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); sahiplik imhasında yuva otomatik olarak kalkanır ve betikçi kapatılır.
- `LinuxBufPool` ve `LinuxManagedBuf`, sayfa arenası yönetimli kabul tamponları sağlar; çekirdek tampon halkası kaydını destekler (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` `NetDriver`'i uygular (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, varsayılan `sock_drop`) ve sabit dosya tablosu gözlemi ile yoklama arayüzünü (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) sağlar.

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

- `fs` özelliği etkinleştirildiğinde `LinuxFile` (`raw_fd` ve `AsRawFd`) dışa aktarılır, `LinuxDriver` `FsDriver`'i uygular; `direct_supported` algılama, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` ve `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` üzerinden), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, varsayılan `file_drop` ve `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` sağlar.
- `fs` ve `tcp` birlikte açık olduğunda `LinuxDriver`, `SendFileDriver::send_file_raw` uygulamasını sağlar; çekirdek içi eş boruları önbelleğe alarak `splice` ile dosya aralıklarını akış soketine asenkron olarak taşır.

### Linux Dışı Çapraz Derleme

Linux dışı hedeflerde sürücü, ağ ve dosya türleri dışa aktarılmaz; yalnızca `LinuxError` ve `From<LinuxError> for io::Error` korunur; üst katman çalışma alanının macOS, Windows gibi ortamlarda platformlar arası derleme ve denetimi tamamlayabilmesi sağlanır.
