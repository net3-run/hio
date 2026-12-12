# hio

Depolama motorları ve çok yollu ağ aktarımı için tasarlanmış, platformlar arası, çekirdek başına tek iş parçacıklı ve düşük bellek kullanımlı bir asenkron çalışma zamanı.

Her yürütme çekirdeği, kendine özel olay döngüsünü ve bellek havuzunu bağımsız olarak çalıştırır; sıcak yolda atomik işlemleri ve kilit çekişmesini ortadan kaldırır ve yüksek eşzamanlılık dalgası çekildikten sonra boş fiziksel belleği otomatik olarak işletim sistemine geri verir.

## Performans Değerlendirmesi

11 gerçek cihazda yerel derleme; `tokio`, `smol`, `compio`, `monoio` ve çeşitli kanal, kuyruk, baytam tamponu kütüphaneleriyle aynı makinede karşılaştırma; Linux (x86_64, aarch64), macOS ve Windows'u kapsayan toplam 103 karşılaştırılabilir senaryo. Tüm senaryoların geometrik ortalama hızlanma çarpanı ×1.4 (1'den büyük olması hio'nun daha hızlı olduğunu gösterir):

| Platform | Ana bilgisayar sayısı | Geometrik ortalama hızlanma oranı |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Senkronizasyon primitifleri (×6.6), alan adı çözümlemesi (×4.4), zamanlayıcılar (×3.8), sinyaller (×3) ve görev türetme (×2.6) önde; kanallar, ağ ve istemci istekleri referans seviyesine (×1) ulaşmış durumdadır; yalnızca yuva tablosu (×0.7) hâlâ geridedir. İyileştirme maddeleri [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) adresinde kaydedilmiştir. Sınıflandırılmış özet, senaryo bazlı karşılaştırmalar ve alt modül detayları için [değerlendirme raporuna](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md) bakınız.

## Temel özellikler

- Tek çekirdek zamanlaması: 56 baytlık ofsetli sayaç görev başlığı, 2 KB sabit hazır halkası invaziv taşma bağlı listesiyle birlikte, 4 KB bit eşlemeli katmanlı zaman çarkı; tek çekirdekte kalıcı bellek 64 KB'nin altındadır, sıcak yolda atomik talimat sıfırdır.
- Fiziksel sayfa esnek geri kazanımı: 4 KB mikro sayfalar için çift katmanlı bitmap yuva tablosu ve ayırt edici olmayan `PagedGenSlab`, monoton nesil alt sınırı ile yanlış isabetleri önler; beş seviyeli sayfa hizalamalı arabellek havuzu, kayan su seviyesine göre fiziksel belleği otomatik olarak geri verir. `hio_tcp`'nin `idle` modülüyle birlikte Linux üzerinde 20.000 boş TCP bağlantısının her biri yalnızca 15 bayt yığın kullanır (toplam 311.2 KiB yığın belleği; ayrıntılar için [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) ve [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) adreslerine bakınız).
- Yerel tüm platform sürücüleri: Linux, modern çekirdeklerde (5.1+) varsayılan olarak `io_uring` kullanır ve çekirdek ofload'ını korur; eski çekirdeklerde veya kısıtlı konteynerlerde `epoll`'e otomatik olarak geri düşer. `RuntimeBuilder::backend` / `Backend` veya `HIO_LINUX_BACKEND` ile belirtilebilir, `Runtime::backend()` üzerinden etkin backend sorgulanabilir; macOS, büyük/küçük çekirdek hizmet seviyeleri ve olay bayt ipuçlarına uyumludur; Windows, sıfır bayt canlılık kontrolü ile işİtsiz girdi-çıkış halkasını birleştirir. Her platform bağımsız paketleme ile yalıtılmış derleme yapılır.
- Platforma uyumlu otomatik ayarlama: Derleme sırasında düşük güç tüketimi, cgroup CPU kotası ve NUMA yerel düğümleri algılanır; otomatik olarak kesme bekleme moduna geçilir, çekirdek sorgulama iş parçacığından kaçınılır ve halka kuyruklar yerel düğümlere tahsis edilir; engelleyici iş parçacıkları platforma göre düşürülür (macOS arka plan hizmet seviyesi, Windows EcoQoS, Linux enerji verimliliği çekirdek kümesine kısıtlama), `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` ile geçersiz kılınabilir.
- Yeteneklerin ortogonal dilimlenmesi: Ağ altyapısı, akış aktarımı, datagram, yerel alan yuvaları, dosya okuma/yazma, alan adı çözümleme, şifreli aktarım ve hiper metin istekleri birbirinden ayrıştırılır; özellikler gerektiğinde etkinleştirilir ve etkinleştirilmeyen modüllerin derleme yükü sıfırdır.
- Saf sahiplik ödünç alma: Tüm yığın, sahiplik ödünç alma ve yönetilen pencerelere dayalı sıfır kopyalama modelini kullanır; şifreli akışlar, çift arabellekleme yapmadan yerinde şifreleme ve şifre çözme gerçekleştirir ve çekirdek yük devrini destekler; istek motoru, satır içi site anahtarları ve sözcük genişliğinde vektör taraması kullanır.

## Katmanlı paket yapısı

Çalışma alanı, bağımlılık yönüne göre katmanlandırılmıştır: sözleşme, temel, POSIX altyapısı, arka uç, zamanlama, alan ve protokol, uygulama ve arayüz. Ayrıca çalışma zamanları arası değerlendirme paketi de bulunur. Her katman yalnızca altındaki katmana bağımlıdır ve üyeler bağımsız olarak yayınlanabilir.

1. Sözleşme katmanı: `hio_trait` (tampon ayrıştırma protokolü, donanım topolojisi, çekirdekler arası uyandırma ve ortogonal sürücü özellikleri).
2. Temel katman: `hio_slab` (intruzif bağlı liste ve mikro sayfa yuvası tablosu), `hio_buf` (çıplak işaretçi ayrıştırma, atomik olmayan dilim tamponu, beş kademeli bellek havuzu ve genel amaçlı akış kombinatörü), `hio_queue` (süreçler arası kilitlenmemiş ortak bellek halkası, sıralı kilit yuvası tablosu ve adres bekleme senkronizasyonu).
3. POSIX temel katmanı: `hio_posix` (Linux ve macOS arka uçlarının paylaştığı POSIX sarmalayıcısı), `hio_linux_sys` (iki Linux olay döngüsünün paylaştığı sistem ilkelileri), `hio_fsblock` (engelleyen dosya motoru; `fs_driver_impl!` ile dosya sürücüsü yönlendirmesi üretir), `hio_reactor` (iki POSIX olay döngüsünün paylaştığı hazır durum motoru; `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` ve `uds_driver_impl!` ile soket sürücüsü yönlendirmesi üretir).
4. Arka uç katmanı: `hio_uring` (sıfır sarmalayıcı ile doğrudan `io_uring` halkasına bağlanır; çoklu-shot bekleyiciler `multishot` durum makinesini paylaşır), `hio_linux` (`io_uring` ve `epoll` için otomatik uyarlama), `hio_epoll`, `hio_mac`, `hio_win`, saf bellek kesin kaos test arka ucu `hio_mock` ve çıplak makine arka ucu `hio_bare`. `hio_epoll` ve `hio_mac`'ın soket ve dosya sürücüleri temel katman makrolarıyla oluşturulur; yalnızca olay döngüsü, herkese açık tutamaçlar ve platform sistem çağrıları korunur.
5. Zamanlama katmanı: `hio_exec` (tek çekirdek olay döngüsü ve tembel başlatma engelleyici havuzu), `hio_sync` (yığın satır içi sıfır yığın atama senkronizasyon primisifleri), `hio_mesh` (istek üzerine tembel atama çekirdekler arası kanal ızgarası), `hio_chan` (engelleyici ve asenkron kilitlenmemiş kanallar).
6. Alan ve Protokol Katmanı: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` ve `hio_req`; istemci ile sunucu arasında ortak kullanılan `hio_http_base` (HTTP/1.1, HTTP/2 ve HTTP/3 için ortak alan grameri, Huffman ve önekli tamsayılar), `hio_h2` (HPACK, RFC 9113 çerçeve kodlama/çözme ve tek çekirdek jenerasyon yayılım kapısı) ile `hio_http1` (SIMD kontrol baytı tarama, RFC 9110 belirteç tablosu, alan satırı bölme, önceden okuma penceresi ve parçalı çözümleme).
7. Uygulama katmanı: `hio_srv` (HTTP/1.1, HTTP/2 ve HTTP/3 sunucusu), `hio_srv_mw` (genel amaçlı HTTP ara katmanı: güvenilir istemci IP'leri, CORS, istem gövdesi boyut sınırı ve istem süresi), `hio_restart` (kesintisiz dinleme devri ve eBPF yönlendirme), `hio_quic` (QUIC aktarımı), `hio_quic_dcid` (QUIC hedef bağlantı kimliği düzeni; kullanıcı modu yığınları ve eBPF yeniden başlatma yönlendirmesi tarafından paylaşılır), `hio_h3` (HTTP/3 ve QPACK), `hio_api_core` (tek çekirdekli icode RPC çekirdeği), `hio_api_cookie` (cihaz Cookie ara katmanı ve çıkarıcısı), `hio_api_captcha` (doğrulama kodu yeniden deneme kimlik bilgisi çıkarıcısı), `hio_api_gen` (sıfır makro API taraması ve kod oluşturma), `hio_cert` (tek çekirdekli dinamik sertifika önbelleği) ve `hio_cert_trait` (sertifika yükleme sözleşmesi).
8. Arayüz katmanı: `hio_macro` (yalnızca standart kütüphaneye dayalı, sıfır bağımlılıklı işlem makroları) ve üst düzey statik birleştirme arayüzü `hio` (paket ve kütüphane adı `hio`'dur; dahili ayarlamalar ve bağlantı sembolleri `#[doc(hidden)]` ile gizlenir).
9. Değerlendirme paketi: `hio_bench` (çalışma zamanı arası performans referansı) ve `hio_bench_mem` (izole süreç boşta bağlantı bellek kanıtı).

## Kullanım ve arabirimler

Görev bölümü ve mimari evrim için bkz. [issue](https://atomgit.com/net3/hio/tree/main/issue). Fasiat paketi adı `hio`, kütüphane adı `hio`'dur.

Arayüz varsayılan olarak `macro`, `epoll` ve `uring` özelliklerini etkinleştirir; aşağıdaki tek çekirdekli örnek için `req` özelliğinin (örtük olarak `tcp`, `dns`, `tls` ve `fs` özelliklerini getirir) açılması, çok çekirdekli örnek için ise `tcp` özelliğinin açılması gerekir.

Vitrin ayrıca `hio::slab` genel yuva tablosu, `hio::http` hat formatı grameri ve kodlama/çözme, `hio::mock` deterministik test arka ucunu açığa çıkarır; protokol uygulamaları ve testler alt katman paketlerine doğrudan bağlanmadan yeniden kullanılabilir.

Tek çekirdekli en yalın çalıştırma örneği:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // İstemci oluştur ve HTTPS isteği gönder, tam yanıt gövdesini oku
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Kolaylık arayüzleri

`hio::tcp` cephesi, mevcut çekirdeğe dayalı kolay fonksiyonlar ekleyerek `NetCore`'u manuel oluşturma gereğini ortadan kaldırdı:

```rust
#[hio::main]
async fn main() -> std::io::Result<()> {
    let listener = hio::tcp::listen("127.0.0.1:8080")?;
    let stream = hio::tcp::connect_host("example.com", 443).await?;
    // ...
    drop((listener, stream));
    Ok(())
}
```

- `listen` / `listen_reused`: mevcut çalışma zamanı çekirdeğinde dinleme adresini bağlar; ikincisi adres yeniden kullanımını etkinleştirir.
- `connect`: sayısal adrese bağlanır.
- `connect_host` (`dns` özelliği gerektirir): IP sabit değerleriyle doğrudan bağlantı; alan adları A/AAAA kayıtlarına göre dönüşümlü olarak çözülür ve her adrese zamanlama farkıyla yarışılır; geçersiz veya ölü adresler yalnızca bir RTT'nin küçük bir kısmını kaybettirir.
- `hio::current_resolver` / `hio::try_current_resolver`: Mevcut çekirdeğin iş parçacığı içi çözüleyicisini alır.

Arabellek ve dosya tarafındaki kolaylık arayüzleri:

- `hio::buf::ReadRentExt::append(buf)`: doğrudan `Vec`'in kalan kapasitesine okur ve uzunluğu genişletir; boş kapasite sıfır olduğunda `Ok(0)` döner, ara bir atama yapılmaz.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: konumlanmış yazma ortak alıcıya dönüştürüldü, arka uç açık bir kaydırma ile iletir, birden fazla ayrık aralığa ait yazma eşzamanlı olarak yola çıkabilir.

Çok çekirdekli simetrik dinleme örneği (sıfır çekirdekler arası kuyruk yükü):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Dinleme adresini bağla ve yeniden kullan
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Yönetilen pencere alımı ve ardından orijinal haliyle geri yazma (`write`, yük boyutuna göre sıfır kopyalamaya uyarlanır)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
