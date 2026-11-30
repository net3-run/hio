# hio

Platformlar arası, hər çekirək üçün tək başlıq, aşağı yaddaşlı async icra mühiti – xüsusilə saxlama mühərrikləri və çoxmənzilli şəbəkə ötürməsi üçün dizayn edilmişdir.

Hər icra çekirəyi müstəqil olaraq öz şəxsi hadisə dövrünü və yaddaş hovuzunu işlədir, isti yollarda atomik əməliyyatları və blok kontentasiyasını aradan qaldırır, yüksək eyni vaxtlılıq zirvələri azaldıqdan sonra isə boş fiziki yaddaşı avtomatik əməliyyat sistemə qaytarır.

## Əsas xüsusiyyətlər

- Tək Çekirək Planlaşdırması: 56 bayt sürüşməli sayğac vəzifə başlığı, 2 KB sabit hazırlıq halqası invaziv daşma zəncirlənmiş siyahısı ilə birləşdirilmiş, 4 KB bit xəritəsi qatlı vaxt təkəri, tək çekirəkdə daimi yaddaş 64 KB-dan aşağı, isti yolda atomar əmrlər sıfır.
- Fiziki səhifə elastik bərpası: 4 KB mikro-səhifə qatlı bitmap slot cədvəli monoton nəsil alt sərhədi ilə yanlış hit-ə qarşı qoruyur, beş dərəcəli səhifə-uyğun bufer hovuzları süzgəc su səviyyəsi üzrə avtomatik fiziki yaddaş qaytarır; on min boş bağlantı üçün istifadəçi məkanı yaddaş 13 MB-dan aşağıdır.
- Yerli bütün platforma sürücüləri: Linux müasir kernel (5.1+) üçün standart olaraq `io_uring` istifadə edir və kernel offload xüsusiyyətini qoruyur, köhnə kernel və ya məhdud konteynerlərdə isə avtomatik `epoll`-a geri keçir; backend `RuntimeBuilder::backend` / `Backend` və ya `HIO_LINUX_BACKEND` ilə müəyyən edilə bilər, əsl backend isə `Runtime::backend()` ilə sorğulanır; macOS-da böyük/kiçik çekirək xidmət səviyyələrinə və hadisə bayt göstərişlərinə uyğunlaşdırma; Windows-da sıfır bayt canlılıq yoxlaması və threadsiz giriş-çıxış halqalarının birləşdirilməsi. Hər platforma müstəqil paketləmə ilə izolyasiya olunmuş şəkildə kompilyasiya olunur.
- Platforma uyğunlaşdırmalı optimallaşdırma: build zamanı aşağı güc rejimi, cgroup CPU kvotası və NUMA lokal düyünü aşkarlanır; avtomatik olaraq irq gözləməsinə keçilir, kernel pollinq xətindən qaçınılır və lokal düyündə halqa növbəsi bölüşdürülür; bloklanmış xətlər platformaya görə endirilir (macOS arxa plan xidmət səviyyəsi, Windows EcoQoS, Linux-da enerji səmərəli çekirək toplusuna məhdudlaşdırma); `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` ilə üstünə yazıla bilər.
- Ortoqonal qabiliyyət kəsimləri: şəbəkə əsas qatı, axın ötürmə, datqramlar, lokal domen soyetləri, fayl oxuma-yazma, domen adı təhlili, şifrəli ötürmə və hipermətən istəkləri bir-birindən ayırılmışdır; xüsusiyyətlər tələb olunduqda aktivləşdirilir, aktivləşdirilməyən modulların kompilyasiya xərcləməsi sıfırdır.
- Saf sahiblik icarəsi: bütün stek sahiblik icarəsi və idarə olunan pəncərə sıfır kopyalama modelinə əsaslanır; şifrəli axınlar buferləməsiz yerində şifrələmə/açma tətbiq edir və kernel offload dəstəkləyir, istəək mühərriki düz sayt açarları və söz genişliyi vektor skanlaması işlədir.

## Performans qiymətləndirməsi

`tokio`, `smol`, `compio`, `monoio` və müxtəlif kanal, növbə, bayt bufer kitabxanaları ilə 11 həqiqi maşında eyni maşında müqayisə edilib; Linux (x86_64, aarch64), macOS və Windows əhatə olunur, ümumilikdə 100 müqayisə oluna bilən ssenari var.

Ən yaxşı rəqibə nisbətdə həndəsi orta sürətlənmə nisbəti (1-dən böyük olması hio-nun daha sürətli olduğunu göstərir):

| Platforma | Maşın sayı | Sürətlənmə |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Sinkronlaşdırma primitivləri, ad həll edilməsi, siqnallar, vaxt sayğacı və vəzifə yaranması aydın liderdir; şəbəkədə kiçik paket əks yansımaları və yuva cədvəli hələ geridə qalır, fərqlər və yaxşılaşdırma maddələri [issue](https://atomgit.com/net3/hio/tree/main/issue/todo)-da qeyd olunub. Kateqoriya üzrə xülasə, ssenari üzrə müqayisə və maşın üzrə detallar [qiymətləndirmə hesabatı](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md)-da yerləşir.

## Qatlı paket quruluşu

Layihə 31 iş sahəsi üzvündən ibarətdir: altı qat və POSIX əsas qatı cəmi 30 əsas crate, əlavə olaraq cross-runtime qiymətləndirmə paketi `hio_bench`.

1. Müqavilə qatı: `hio_trait` (bufffer parçalanma protokolu, donanım topologiyası, cross-core oyatma və ortogonal sürücü xüsusiyyətləri).
2. Təməl qat: `hio_slab` (intruziv zəncirvari siyahılar və mikro-səhifə slot cədvəlləri), `hio_buf` (çıplaq pointer parçalanması, atomik olmayan dilim buferləri, beş səviyyəli yaddaş hovuzları və ümumi axın kombinatorları), `hio_queue` (cross-process qıfalsız paylaşılan yaddaş halqaları, ardıcıllıq qıfalı slot cədvəlləri və ünvan gözləmə sinxronizasiyası).
3. POSIX əsas qatı: `hio_posix` (Linux və macOS backend-ləri üçün paylaşılan POSIX qabığı), `hio_linux_sys` (iki Linux hadisə dövrü üçün paylaşılan sistem primitivləri), `hio_fsblock` (bloklanmış fayl mühərriki), `hio_reactor` (iki POSIX hadisə dövrü üçün paylaşılan hazır mühərrik).
4. Backend qatı: `hio_uring` (sıfır qabıqla birbaşa `io_uring` halqasına bağlantı), `hio_linux` (`io_uring` və `epoll` avtomatik uyğunlaşdırması), `hio_epoll`, `hio_mac`, `hio_win`, saf yaddaşda deterministik xaotik test backendi `hio_mock` və çıplaq mühərrik backendi `hio_bare`.
5. Planlaşdırma qatı: `hio_exec` (tək çekirək hadisə dövrü və tənbəl başlanğıc bloklanmış hovuz), `hio_sync` (stəkdə inline, sıfır heap təyinatı sinxronizasiya primitivləri), `hio_mesh` (tələbə görə tənbəl təyinat cross-core kanal şəbəkəsi), `hio_chan` (bloklanmış və asinxron qıfalsız kanallar).
6. Domen qatı: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` və `hio_req`.
7. Façade qatı: `hio_macro` (saf standart kitabxana, sıfır asılılıq prosedural makrolar) və yuxarı səviyyədə statik yığma fasadı `hio`.
8. Qiymətləndirmə paketi: `hio_bench` (cross-runtime əsas qiymətləndirmə).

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
