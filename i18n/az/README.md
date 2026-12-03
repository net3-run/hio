# hio

Platformlar arası, hər çekirək üçün tək başlıq, aşağı yaddaşlı async icra mühiti – xüsusilə saxlama mühərrikləri və çoxmənzilli şəbəkə ötürməsi üçün dizayn edilmişdir.

Hər icra çekirəyi müstəqil olaraq öz şəxsi hadisə dövrünü və yaddaş hovuzunu işlədir, isti yollarda atomik əməliyyatları və blok kontentasiyasını aradan qaldırır, yüksək eyni vaxtlılıq zirvələri azaldıqdan sonra isə boş fiziki yaddaşı avtomatik əməliyyat sistemə qaytarır.

## Performans qiymətləndirməsi

11 fiziki maşında nativ kompilyasiya aparılıb, `tokio`, `smol`, `compio`, `monoio` və müxtəlif kanal, növbə, bayt buferi kitabxanaları ilə eyni maşında müqayisə olunub. Linux (x86_64, aarch64), macOS və Windows əhatə olunub, ümumilikdə 103 müqayisə oluna bilən ssenari mövcuddur. Bütün ssenarilər üzrə sürətlənmə əmsalının həndəsi ortası ×1.4-dir (1-dən böyük olması hio-nun daha sürətli olduğunu bildirir):

| Platform | Cihaz sayı | Həndəsi orta sürətlənmə əmsalı |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Sinxronizasiya primitivləri (×6.6), domen adının təhlili (×4.4), zamanlayıcılar (×3.8), siqnallar (×3) və tapşırıq törəməsi (×2.6) irəlidədir; kanallar, şəbəkə və sorğu müştərisi standartla bərabərdir (×1), yalnız slot cədvəli (×0.7) hələ geridədir. Yaxşılaşdırma əməliyyatları [issue](https://atomgit.com/net3/hio/tree/main/issue/todo)-da qeyd olunub. Kateqoriya üzrə xülasə, sahə-sahə müqayisə və hər maşın üçün təfərrüatlı məlumat [qiymətləndirmə hesabatı](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md)-da verilib.

## Əsas xüsusiyyətlər

- Tək Çekirək Planlaşdırması: 56 bayt sürüşməli sayğac vəzifə başlığı, 2 KB sabit hazırlıq halqası invaziv daşma zəncirlənmiş siyahısı ilə birləşdirilmiş, 4 KB bit xəritəsi qatlı vaxt təkəri, tək çekirəkdə daimi yaddaş 64 KB-dan aşağı, isti yolda atomar əmrlər sıfır.
- Fiziki səhifələrin elastlı geri qaytarılması: 4 KB mikro-səhifə iki qatlı bit-məpəsi yuvası cədvəli sıfır diskriminantlı `PagedGenSlab`-la birləşdirilir, monoton nəsil alt sərhədi vasitəsilə yanlış tuğuşlardan qorunur; beş pilləli səhifə hizalı bufer hovuzu süzülən su səviyyəsinə əsasən fiziki yaddaşı avtomatik geri qaytarır; müstəqil crate `hio_idle` ilə birlikdə Linux-da 20 000 boş TCP bağlantısı üçün hər bağlantının yığın işğalı cəmi 15 baytdır (311,2 KiB ümumi yığın yaddaşı; ətraflı [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) və [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) haqqında baxın).
- Yerli bütün platforma sürücüləri: Linux müasir kernel (5.1+) üçün standart olaraq `io_uring` istifadə edir və kernel offload xüsusiyyətini qoruyur, köhnə kernel və ya məhdud konteynerlərdə isə avtomatik `epoll`-a geri keçir; backend `RuntimeBuilder::backend` / `Backend` və ya `HIO_LINUX_BACKEND` ilə müəyyən edilə bilər, əsl backend isə `Runtime::backend()` ilə sorğulanır; macOS-da böyük/kiçik çekirək xidmət səviyyələrinə və hadisə bayt göstərişlərinə uyğunlaşdırma; Windows-da sıfır bayt canlılıq yoxlaması və threadsiz giriş-çıxış halqalarının birləşdirilməsi. Hər platforma müstəqil paketləmə ilə izolyasiya olunmuş şəkildə kompilyasiya olunur.
- Platforma uyğunlaşdırmalı optimallaşdırma: build zamanı aşağı güc rejimi, cgroup CPU kvotası və NUMA lokal düyünü aşkarlanır; avtomatik olaraq irq gözləməsinə keçilir, kernel pollinq xətindən qaçınılır və lokal düyündə halqa növbəsi bölüşdürülür; bloklanmış xətlər platformaya görə endirilir (macOS arxa plan xidmət səviyyəsi, Windows EcoQoS, Linux-da enerji səmərəli çekirək toplusuna məhdudlaşdırma); `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` ilə üstünə yazıla bilər.
- Ortoqonal qabiliyyət kəsimləri: şəbəkə əsas qatı, axın ötürmə, datqramlar, lokal domen soyetləri, fayl oxuma-yazma, domen adı təhlili, şifrəli ötürmə və hipermətən istəkləri bir-birindən ayırılmışdır; xüsusiyyətlər tələb olunduqda aktivləşdirilir, aktivləşdirilməyən modulların kompilyasiya xərcləməsi sıfırdır.
- Saf sahiblik icarəsi: bütün stek sahiblik icarəsi və idarə olunan pəncərə sıfır kopyalama modelinə əsaslanır; şifrəli axınlar buferləməsiz yerində şifrələmə/açma tətbiq edir və kernel offload dəstəkləyir, istəək mühərriki düz sayt açarları və söz genişliyi vektor skanlaması işlədir.

## Qatlı paket quruluşu

Layihə 33 iş məkanı üzvündən ibarətdir: 30 əsas crate müqavilə, fundamental, POSIX əsas, backend, sərtləmə, domen və fasad olmaqla yedi qrupa bölünür; əlavə olaraq işçi mühitləri arası test dəsti `hio_bench`, müstəqil boş yaddaş müqayisə benchmark-ı `hio_bench_mem` və Ctrl+C uyğunlaşdırma paketi `hio_ctrl_c` daxildir.

1. Müqavilə qatı: `hio_trait` (bufffer parçalanma protokolu, donanım topologiyası, cross-core oyatma və ortogonal sürücü xüsusiyyətləri).
2. Təməl qat: `hio_slab` (intruziv zəncirvari siyahılar və mikro-səhifə slot cədvəlləri), `hio_buf` (çıplaq pointer parçalanması, atomik olmayan dilim buferləri, beş səviyyəli yaddaş hovuzları və ümumi axın kombinatorları), `hio_queue` (cross-process qıfalsız paylaşılan yaddaş halqaları, ardıcıllıq qıfalı slot cədvəlləri və ünvan gözləmə sinxronizasiyası).
3. POSIX əsas səviyyəsi: `hio_posix` (Linux və macOS backend-lərinin ortaq POSIX sarğısı), `hio_linux_sys` (iki Linux hadisə dövrünün ortaq sistem primitivləri), `hio_fsblock` (bloklanan fayl motoru, `fs_driver_impl!` ilə fayl sürücüsü ötürməsi yaradılır), `hio_reactor` (iki POSIX hadisə dövrünün ortaq hazırlıq mühərriki, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` və `uds_driver_impl!` ilə soket sürücüsü ötürmələri yaradılır).
4. Backend səviyyəsi: `hio_uring` (sıfır sarğıla birbaşa `io_uring` həlqəsinə bağlantı, çox atış gözləyiciləri `multishot` hal maşını paylaşıb), `hio_linux` (`io_uring` və `epoll` avtomat uyğunlaşdırma), `hio_epoll`, `hio_mac`, `hio_win`, saf yaddaşda deterministik xaos test backend-i `hio_mock` və əsas cihaz backend-i `hio_bare`. `hio_epoll` və `hio_mac`-in soket və fayl sürücüləri əsas səviyyəsi makroları ilə yaradılır, yalnız hadisə dövrü, ictimai əlma və platforma sistem çağırışları qorunur.
5. Planlaşdırma qatı: `hio_exec` (tək çekirək hadisə dövrü və tənbəl başlanğıc bloklanmış hovuz), `hio_sync` (stəkdə inline, sıfır heap təyinatı sinxronizasiya primitivləri), `hio_mesh` (tələbə görə tənbəl təyinat cross-core kanal şəbəkəsi), `hio_chan` (bloklanmış və asinxron qıfalsız kanallar).
6. Domen qatı: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` və `hio_req`.
7. Fasad qatı: `hio_macro` (təmiz standart kitabxana, sıfır asılılıqlı prosedural makro) və üst səviyyəli statik quraşdırma fasadı `hio` (paket adı və kitabxana adı hər ikisi `hio`-dur; daxili tənzimləmə və quraşdırma simvolları `#[doc(hidden)]` ilə bağlanır; `idle-poll` xüsusiyyəti yalnız bu fasad qatında saxlanılır).
8. Adaptasiya qatı：`hio_ctrl_c`（fasadın üzərində yerləşən `Ctrl+C` sorğulama latch-i，`hio`-nun `signal` xüsusiyyətindən asılıdır）。
9. Test dəsti: `hio_bench` (işçi mühitləri arası performans benchmark-ı) və `hio_bench_mem` (izolyasiya olunmuş prosesin boş bağlantı yaddaş sübutu).

## İstifadə və interfeys

Tapşırıqların bölməsi və arxitekturanın inkişafı [issue](https://atomgit.com/net3/hio/tree/main/issue) üzərində təsvir olunub. Qapı paketinin adı `hio`, kitabxanasının adı isə `hio`-dur.

Fasad standart olaraq yalnız `macro`-yu aktivləşdirir; aşağıdakı tək nüvə nümunəsi üçün `req` xüsusiyyətinin aktivləşdirilməsi tələb olunur (onlayın `tcp`, `dns`, `tls`, `fs` daxil edir), çox nüvə nümunəsi üçün `tcp` aktivləşdirilməlidir.

Tək çekirək minimal icra nümunəsi:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Müştəri yaradılır və HTTPS sorğu göndərilir, tam cavab gövdəsi oxunur
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Yeni interfeys əlavəsi

`hio::tcp` fasadına mövcud kernelə əsaslanan rahat funksiyalar əlavə edildi, beləliklə `NetCore`-nun əl ilə yaradılması zəruri olmur:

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

- `listen` / `listen_reused`: cari runtime kernelində dinləmə ünvanını bağlayır; ikincisi ünvanın yenidən istifadəsini ələ keçirir.
- `connect`: ədədi ünvanla bağlantı qurur.
- `connect_host`: IP literalı üçün birbaşa bağlantı; domen adları A/AAAA növbəli şəkildə həll olunur və hər ünvan üçün sürüşməli yarış apardılır — qeyri-düzgün qeyd növü və ya ölü ünvan yalnız bir RTT-in kiçik qalığını itirir。
- `hio::dns::current_resolver` / `try_current_resolver`: cari kernelin thread-daxili həllçisini əldə edir。

Bufer və fayl tərəfində iki yeni interfeys əlavə edildi:

- `hio::buf::ReadRentExt::append(buf)`: birbaşa `Vec`-in qalan tutumuna oxuyur və uzunluğu uzadır; sərbəst tutum sıfır olduqda `Ok(0)` qaytarır, ara yaddaş ayırması yaratmır。
- `AsyncWriteAtRent::write_at(&self, buf, off)`: mövqeləndirilən yazma paylaşılan qəbulediciyə keçir; backend açıq ofset üzrə yerləşdirir və keçişməyən müxtəlif aralıqlara dair bir neçə yazma eyni anda yolda ola bilər。

`Ctrl+C` / `SIGTERM` sorğusu üçün ayrıca crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c)-a baxın。

Çox çekirək simmetrik dinləmə nümunəsi (sıfır çekirəklərarası növbə xərcləməsi):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Dinləmə ünvanı bağlanır və yenidən istifadə edilir
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Host edilən pəncərəyə qəbul, sonra sıfır kopyalama ilə orijinal halında geri yazılır
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
