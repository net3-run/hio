# hio

Platformalararo, har yadro uchun yakka xotirali, past xotira asinxron ishlash muhiti — saqlash dvigatellari va koʻp yoʻnalishli tarmoq uzatish uchun maxsus ishlab chiqilgan.

Har bir ishlash yadrosi xususiy voqea siklini va xotira havuzini mustaqil ishlataadi; qizil yoʻllarda atomiy amallar va qulflash raqobati yoʻq etiladi, yuqori parallelizm toshqini oʻtganidan keyin boʻsh fizik xotira avtomatik ravishda operatsion tizimga qaytariladi.

## Asosiy xususiyatlar

- Yagona yadro jadvali: 56 bayt siljishli hisoblagich vazifa sarlavhasi, 2 KB oʻrta qamrov tayyor halqasi invaziv toshib ketish roʻyxati bilan, 4 KB bit kartali qatlamli vaqt roʻlati; yagona yadro doimiy xotirasi 64 KB dan kam, issik yoʻlda atomik buyruqlar yoʻq.
- Fizik sahifalarni elastli qaytarish: 4 KB mikrosahifali ikki qatlamli bitmatritsali slot jadvali monoton avlod pastki chegarasi bilan notoʻgʻri moslikni oldini oladi; besh bosqichli sahifaga mos buffer havuzi surʼiy koʻrsatkich boʻyicha avtomatik fizik xotirani qaytaradi; 100 ming boʻsh aloqa foydalanuvchi holati xotira sarfi 13 MB dan past.
- Tug'ma platforma bo'yicha to'liq dasturlash: Linux zamonaviy yadrolarda (5.1+) `io_uring` ni standart ravishda ishlatadi va yadro bo'shatishni saqlab qoladi; eski yadrolarda yoki cheklangan konteynerlarda avtomatik ravishda `epoll` ga qaytadi. `RuntimeBuilder::backend` / `Backend` yoki `HIO_LINUX_BACKEND` orqali ko'rsatiladi, `Runtime::backend()` orqali amaldagi backend so'raladi; macOS katta-kichik yadro xizmat darajalari va hodisa baytlari ogohlantirishiga moslashtiriladi; Windows nol bayt jonliligi tekshiruvi va tsarsiz kirish/chiqish halqalarini birlashtiradi. Har platforma mustaqil paketlanib ajratilgan kompilyatsiya qilinadi.
- Platforma moslashuvli sozlash: qurilish paytida past quvvat, cgroup CPU kvotasi va NUMA lokal tuguni aniqlanadi; avtomatik ravishda uzilish kutishiga o'tiladi, yadro aylanma tsaridan qochiladi va lokal tugunda halqali navbatlar ajratiladi; bloklash tsaralari platformaga qarab pastga tushiriladi (macOS orqa xizmat darajasi, Windows EcoQoS, Linux energiya samaradorligi yadro to'plamiga cheklanadi), `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` orqali yutilishi mumkin.
- Imkoniyatlar ortogonal kesimi: tarmoq poydevori, oqim uzatish, datagramlar, lokal soha soketlari, fayl oʻqish-yozish, domen yechimi, shifrlangan uzatish va gipertext soʻrovlari bir-biridan ajratilgan; funksiyalar talab boʻyicha yoqiladi, faol boʻlmagan modullar tuzilishda nol xarajat.
- Toza mulk ijarasi: butun yechim mulk ijarasi va boshqarilgan oyna nol nusxalash modeliga asoslangan; shifrlangan oqimlar ikki bufferdan ozod holda joyida shifrlash/decode qiladi va kernel ofsetini qoʻllab-quvvatlaydi; soʻrov dvigateli ichki sayt kalitlari va soʻz kengligidagi vektor skaneridan foydalanadi.

## Samaradorlik baholash

`tokio`, `smol`, `compio`, `monoio` hamda turli kanallar, navbatlar, bayt bufer kutubxonalaridan iborat 11 ta real asbobda bir xil mashinada taqqoslash olib borildi; Linux (x86_64, aarch64), macOS va Windows qamrab olinib, jami 100 ta taqqoslanadigan ssenariyni qamrasdi.

Eng yaxshi raqobatdoshga nisbatan geometrik oʻrtacha tezlashtirish koʻrsatkichi (1 dan katta qiymat hio tezroq ekanini bildiradi):

| Platforma | Asboblar soni | Tezlashtirish |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Sinkron primitivlar, domen nomlarini hal qilish, signallar, taymerlar va vazifa hosil qilish jihatidan aniq ustunlik mavjud; tarmoq kichik paket echo'si va slot jadvali hali orqada qolmoqda, farq va yaxshilanish tashabbuslari [issue](https://atomgit.com/net3/hio/tree/main/issue/todo)da keltirilgan. Turlar boʻyicha umumlashtirilgan, ssenariy boʻyicha taqqoslash va asbob boʻyicha batafsil ma'lumotlar [baholash hisoboti](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md)da mavjud.

## Qatlamli paket tuzilishi

Loyihada 31 ta ish maydoni a'zosi bor: olti qatlam va POSIX asos qatlami jami 30 ta yadroviy crate, shuningdek cross-runtime baholash to'plami `hio_bench`.

1. Shartnoma qatlami: `hio_trait` (buffer parchalash protokoli, qurilma topologiyasi, yadro orqali uyg'otish va ortogonal dastur xususiyatlari).
2. Asos qatlami: `hio_slab` (invyaziv tizma va mikro-sahifa joy jadvali), `hio_buf` (xom ko'rsatkich parchalash, atomli bo'lmagan slice buferlari, besh bosqichli xotira havuzi va universal oqim kombineytorlari), `hio_queue` (protsesslararo qulflisiz umumiy xotira halqasi, ketma-ket qulf joy jadvali va manzil kutish sinxronizatsiyasi).
3. POSIX asos qatlami: `hio_posix` (Linux va macOS backendlari uchun umumiy POSIX qoplamasi), `hio_linux_sys` (ikki Linux hodisa sikli uchun umumiy tizimiy primitivlar), `hio_fsblock` (bloklashchi fayl dvigateli), `hio_reactor` (ikki POSIX hodisa sikli uchun umumiy tayyorlik dvigateli).
4. Backend qatlami: `hio_uring` (qoplamasiz to'g'ridan-to'g'ri `io_uring` halqasiga ulanish), `hio_linux` (`io_uring` va `epoll` avtomatik moslashuvi), `hio_epoll`, `hio_mac`, `hio_win`, toza xotirada aniq chaotik test backendi `hio_mock` va yallaq backendi `hio_bare`.
5. Jadalash qatlami: `hio_exec` (yakkartaroq hodisa sikli va kechiktirilgan putil bloklash havuzi), `hio_sync` (stolda ichki nola heap ajratish sinxron primitivlari), `hio_mesh` (kechiktirilgan ajratishda yadro orqali kanal to'ri), `hio_chan` (bloklash va asinxron qulflisiz kanallar).
6. Soha qatlami: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` va `hio_req`.
7. Front-end qatlami: `hio_macro` (toza standart kutubxona, nol bog'liqlik process macro) va yuqori darajadagi statik yig'ish front-end `hio`.
8. Baholash to'plami: `hio_bench` (cross-runtime bazaviy baholash).

## Ishlatish va interfeyslar

Vazifalarni ajratish va arxitektura evolyutsiyasi haqida [issue](https://atomgit.com/net3/hio/tree/main/issue) bo‘limiga qarang. Fasad paketining paket nomi `hio`, kutubxona nomi esa `hio`.

Facade standart ravishda faqat `macro` ni yoqadi; quyidagi yadroli misol uchun `req` xususiyati yoqilishi kerak (yashirin ravishda `tcp`, `dns`, `tls`, `fs` ni olib keladi), ko'p yadroli misol uchun `tcp` yoqilishi kerak.

Bir yadro uchun minimal ishlatish namunasi:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Klien yaratish va HTTPS so'rovini yuborish, to'liq javob telenini o'qish
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Koʻp yadro simmetrik kuzatuv namunasi (yadro-ora navbat xarajatsiz):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Tinglash manzilini bog'lash va qayta ishlatish
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Boshqarilgan oyna orqali qabul qilish, so'ngra nol nusxalanishda asl holatida yozib qaytarish
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
