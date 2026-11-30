# hio

Depolama motorları ve çok yollu ağ aktarımı için tasarlanmış, platformlar arası, çekirdek başına tek iş parçacıklı ve düşük bellek kullanımlı bir asenkron çalışma zamanı.

Her yürütme çekirdeği, kendine özel olay döngüsünü ve bellek havuzunu bağımsız olarak çalıştırır; sıcak yolda atomik işlemleri ve kilit çekişmesini ortadan kaldırır ve yüksek eşzamanlılık dalgası çekildikten sonra boş fiziksel belleği otomatik olarak işletim sistemine geri verir.

## Temel özellikler

- Tek çekirdek zamanlaması: 56 baytlık ofsetli sayaç görev başlığı, 2 KB sabit hazır halkası invaziv taşma bağlı listesiyle birlikte, 4 KB bit eşlemeli katmanlı zaman çarkı; tek çekirdekte kalıcı bellek 64 KB'nin altındadır, sıcak yolda atomik talimat sıfırdır.
- Fiziksel sayfaların esnek geri kazanımı: 4 KB'lik mikro sayfalar için iki katmanlı bit eşlemli yuva tablosu, yanlış isabetleri önlemek üzere monoton nesil alt sınırıyla birlikte çalışır; beş kademeli sayfa hizalı arabellek havuzları, kayan eşiğe göre fiziksel belleği otomatik olarak geri verir; yüz bin boş bağlantıda kullanıcı alanındaki bellek kullanımı 13 MB'nin altındadır.
- Yerel tüm platform sürücüleri: Linux, modern çekirdeklerde (5.1+) varsayılan olarak `io_uring` kullanır ve çekirdek ofload'ını korur; eski çekirdeklerde veya kısıtlı konteynerlerde `epoll`'e otomatik olarak geri düşer. `RuntimeBuilder::backend` / `Backend` veya `HIO_LINUX_BACKEND` ile belirtilebilir, `Runtime::backend()` üzerinden etkin backend sorgulanabilir; macOS, büyük/küçük çekirdek hizmet seviyeleri ve olay bayt ipuçlarına uyumludur; Windows, sıfır bayt canlılık kontrolü ile işİtsiz girdi-çıkış halkasını birleştirir. Her platform bağımsız paketleme ile yalıtılmış derleme yapılır.
- Platforma uyumlu otomatik ayarlama: Derleme sırasında düşük güç tüketimi, cgroup CPU kotası ve NUMA yerel düğümleri algılanır; otomatik olarak kesme bekleme moduna geçilir, çekirdek sorgulama iş parçacığından kaçınılır ve halka kuyruklar yerel düğümlere tahsis edilir; engelleyici iş parçacıkları platforma göre düşürülür (macOS arka plan hizmet seviyesi, Windows EcoQoS, Linux enerji verimliliği çekirdek kümesine kısıtlama), `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` ile geçersiz kılınabilir.
- Yeteneklerin ortogonal dilimlenmesi: Ağ altyapısı, akış aktarımı, datagram, yerel alan yuvaları, dosya okuma/yazma, alan adı çözümleme, şifreli aktarım ve hiper metin istekleri birbirinden ayrıştırılır; özellikler gerektiğinde etkinleştirilir ve etkinleştirilmeyen modüllerin derleme yükü sıfırdır.
- Saf sahiplik ödünç alma: Tüm yığın, sahiplik ödünç alma ve yönetilen pencerelere dayalı sıfır kopyalama modelini kullanır; şifreli akışlar, çift arabellekleme yapmadan yerinde şifreleme ve şifre çözme gerçekleştirir ve çekirdek yük devrini destekler; istek motoru, satır içi site anahtarları ve sözcük genişliğinde vektör taraması kullanır.

## Performans Değerlendirmesi

`tokio`, `smol`, `compio`, `monoio` ve çeşitli kanal, kuyruk, bayt tampon kütüphaneleriyle 11 gerçek cihaz üzerinde aynı cihazda karşılaştırma yapılmıştır; Linux (x86_64, aarch64), macOS ve Windows platformları kapsanır, toplam 100 karşılaştırılabilir senaryo.

En iyi rakibe göre geometrik ortalama hızlanma oranı (1'den büyük olması hio'nun daha hızlı olduğunu gösterir):

| Platform | Ana Bilgisayar Sayısı | Hızlanma |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Senkron primitifler, alan adı çözümleme, sinyal, zamanlayıcı ve görev türetme belirgin şekilde önde; ağ küçük paket yankısı ve yuva tablosu hâlâ geride, farklar ve iyileştirme maddeleri [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) altında kayıtlıdır. Kategori bazlı özet, senaryo bazlı karşılaştırma ve cihaz bazlı ayrıntılar [değerlendirme raporu](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md)'da mevcuttur.

## Katmanlı paket yapısı

Proje 31 iş alanı üyesi içerir: altı katman ve POSIX temel katmanı dahil 30 temel crate, ayrıca çalışma zamanları arası değerlendirme paketi `hio_bench`.

1. Sözleşme katmanı: `hio_trait` (tampon ayrıştırma protokolü, donanım topolojisi, çekirdekler arası uyandırma ve ortogonal sürücü özellikleri).
2. Temel katman: `hio_slab` (intruzif bağlı liste ve mikro sayfa yuvası tablosu), `hio_buf` (çıplak işaretçi ayrıştırma, atomik olmayan dilim tamponu, beş kademeli bellek havuzu ve genel amaçlı akış kombinatörü), `hio_queue` (süreçler arası kilitlenmemiş ortak bellek halkası, sıralı kilit yuvası tablosu ve adres bekleme senkronizasyonu).
3. POSIX temel katmanı: `hio_posix` (Linux ve macOS arka uçlarının paylaştığı POSIX sarmalayıcısı), `hio_linux_sys` (iki Linux olay döngüsünün paylaştığı sistem primisifleri), `hio_fsblock` (engelleyici dosya motoru), `hio_reactor` (iki POSIX olay döngüsünün ortak hazır durum motoru).
4. Arka uç katmanı: `hio_uring` (sıfır sarmalayıcı ile doğrudan `io_uring` halkası), `hio_linux` (`io_uring` ve `epoll` otomatik uyumu), `hio_epoll`, `hio_mac`, `hio_win`, saf bellek temelli deterministik kaos test arka ucu `hio_mock` ve çıplak makine arka ucu `hio_bare`.
5. Zamanlama katmanı: `hio_exec` (tek çekirdek olay döngüsü ve tembel başlatma engelleyici havuzu), `hio_sync` (yığın satır içi sıfır yığın atama senkronizasyon primisifleri), `hio_mesh` (istek üzerine tembel atama çekirdekler arası kanal ızgarası), `hio_chan` (engelleyici ve asenkron kilitlenmemiş kanallar).
6. Alan katmanı: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` ve `hio_req`.
7. Vitrin katmanı: `hio_macro` (saf standart kütüphane, sıfır bağımlılık prosedürel makro) ve üst düzey statik kurulum vitrini `hio`.
8. Değerlendirme paketi: `hio_bench` (çalışma zamanları arası referans değerlendirmesi).

## Kullanım ve arabirimler

Görev bölünmesi ve mimari gelişimi [issue](https://atomgit.com/net3/hio/tree/main/issue) adresinde görüntülenir. Geçit paketinin paket adı `hio_runtime`, kütüphane adı `hio`'dur.

Facade varsayılan olarak yalnızca `macro`'yu etkinleştirir; aşağıdaki tek çekirdek örneği için `req` özelliğinin açılması gerekir (gizli olarak `tcp`, `dns`, `tls`, `fs`'i içerir), çok çekirdekli örneği için `tcp` özelliğinin açılması gerekir.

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

Çok çekirdekli simetrik dinleme örneği (sıfır çekirdekler arası kuyruk yükü):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Dinleme adresini bağla ve yeniden kullan
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Yönetilen pencere ile al, ardından sıfır kopyalama ile orijinal haliyle geri yaz
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
