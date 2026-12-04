# hio

Platformalararo, har yadro uchun yakka xotirali, past xotira asinxron ishlash muhiti — saqlash dvigatellari va koʻp yoʻnalishli tarmoq uzatish uchun maxsus ishlab chiqilgan.

Har bir ishlash yadrosi xususiy voqea siklini va xotira havuzini mustaqil ishlataadi; qizil yoʻllarda atomiy amallar va qulflash raqobati yoʻq etiladi, yuqori parallelizm toshqini oʻtganidan keyin boʻsh fizik xotira avtomatik ravishda operatsion tizimga qaytariladi.

## Samaradorlik baholash

11 ta fizik mashinada nativ kompilyatsiya qilinib, `tokio`, `smol`, `compio`, `monoio` hamda turli kanal, navbat va bayt buferi kutubxonalari bilan bir mashinada solishtirildi; Linux (x86_64, aarch64), macOS va Windows platformalari qamrab olindi, jami 103 ta solishtiriladigan stsenariy. Barcha stsenariylar bo‘yicha geometrik o‘rtacha tezlanish nisbati ×1.4 (1 dan katta qiymat hio tezroq ekanini bildiradi):

| Platforma | Uskunalar soni | Geometrik o'rtacha tezlashish ko'rsatkichi |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Sinxronizatsiya primarlari（×6.6）、domen yechimi（×4.4）、taymerlar（×3.8）、signallar（×3） va vazifa ajratish（×2.6） yetakchi; kanallar, tarmoq va soʻrov mijozlari asosiy koʻrsatkichga yetib keldi（×1）, faqat slot jadvali（×0.7） hali ham ortda qolmoqda. Yaxshilanish bandlari [masala](https://atomgit.com/net3/hio/tree/main/issue/todo) da qayd etilgan. Toifalar boʻyicha umumlashtirish, sahna-sahna solishtirish va VM boʻyicha batafsil maʼlumot [baholash hisoboti](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md) da keltirilgan.

## Asosiy xususiyatlar

- Yagona yadro jadvali: 56 bayt siljishli hisoblagich vazifa sarlavhasi, 2 KB oʻrta qamrov tayyor halqasi invaziv toshib ketish roʻyxati bilan, 4 KB bit kartali qatlamli vaqt roʻlati; yagona yadro doimiy xotirasi 64 KB dan kam, issik yoʻlda atomik buyruqlar yoʻq.
- Fizik sahifalarning elastik qaytarilishi: 4 KB mikro-sahifa ikki qatlamli bitmap slot jadvali va nol farqlashuvchi `PagedGenSlab` monotonal avlod pastki chegarasi orqali noto'g'ri isituvlarni oldini oladi; besh darajali sahifaga moslashtirilgan buffer havuzi suzuvchi suv sathi bo'yicha avtomatik ravishda fizik xotirani qaytaradi; mustaqil crate `hio_idle` bilan birga, Linux'da 20 000 ta bo'sh TCP ulanishining har biri atigi 15 bayt heap xarajatiga ega (umumiy heap xotirasi 311,2 KiB, batafsil [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) va [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) ko'rilgan).
- Tug'ma platforma bo'yicha to'liq dasturlash: Linux zamonaviy yadrolarda (5.1+) `io_uring` ni standart ravishda ishlatadi va yadro bo'shatishni saqlab qoladi; eski yadrolarda yoki cheklangan konteynerlarda avtomatik ravishda `epoll` ga qaytadi. `RuntimeBuilder::backend` / `Backend` yoki `HIO_LINUX_BACKEND` orqali ko'rsatiladi, `Runtime::backend()` orqali amaldagi backend so'raladi; macOS katta-kichik yadro xizmat darajalari va hodisa baytlari ogohlantirishiga moslashtiriladi; Windows nol bayt jonliligi tekshiruvi va tsarsiz kirish/chiqish halqalarini birlashtiradi. Har platforma mustaqil paketlanib ajratilgan kompilyatsiya qilinadi.
- Platforma moslashuvli sozlash: qurilish paytida past quvvat, cgroup CPU kvotasi va NUMA lokal tuguni aniqlanadi; avtomatik ravishda uzilish kutishiga o'tiladi, yadro aylanma tsaridan qochiladi va lokal tugunda halqali navbatlar ajratiladi; bloklash tsaralari platformaga qarab pastga tushiriladi (macOS orqa xizmat darajasi, Windows EcoQoS, Linux energiya samaradorligi yadro to'plamiga cheklanadi), `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` orqali yutilishi mumkin.
- Imkoniyatlar ortogonal kesimi: tarmoq poydevori, oqim uzatish, datagramlar, lokal soha soketlari, fayl oʻqish-yozish, domen yechimi, shifrlangan uzatish va gipertext soʻrovlari bir-biridan ajratilgan; funksiyalar talab boʻyicha yoqiladi, faol boʻlmagan modullar tuzilishda nol xarajat.
- Toza mulk ijarasi: butun yechim mulk ijarasi va boshqarilgan oyna nol nusxalash modeliga asoslangan; shifrlangan oqimlar ikki bufferdan ozod holda joyida shifrlash/decode qiladi va kernel ofsetini qoʻllab-quvvatlaydi; soʻrov dvigateli ichki sayt kalitlari va soʻz kengligidagi vektor skaneridan foydalanadi.

## Qatlamli paket tuzilishi

Ilova 33 ta ish hududi a'zosi o'z ichiga oladi: 30 ta asosiy crate shartnoma, asos, POSIX asosi, orqa qism, tayanch, soha va fasad degan yetti guruhga bo'linadi; bundan tashqari runtime'lararo baholash to'plami `hio_bench`, mustaqil bo'sh xotira taqqoslash me'yori `hio_bench_mem` va Ctrl+C moslashtiruvchi paketi `hio_ctrl_c` mavjud.

1. Shartnoma qatlami: `hio_trait` (buffer parchalash protokoli, qurilma topologiyasi, yadro orqali uyg'otish va ortogonal dastur xususiyatlari).
2. Asos qatlami: `hio_slab` (invyaziv tizma va mikro-sahifa joy jadvali), `hio_buf` (xom ko'rsatkich parchalash, atomli bo'lmagan slice buferlari, besh bosqichli xotira havuzi va universal oqim kombineytorlari), `hio_queue` (protsesslararo qulflisiz umumiy xotira halqasi, ketma-ket qulf joy jadvali va manzil kutish sinxronizatsiyasi).
3. POSIX asos qatlami: `hio_posix` (Linux va macOS backendlari uchun umumiy POSIX qoplamasi), `hio_linux_sys` (ikki Linux hodisalar sikli uchun umumiy tizim primitivlari), `hio_fsblock` (bloklovchi fayl dvigateli, `fs_driver_impl!` orqali fayl dvigateli yo'naltirishini generatsiya qiladi), `hio_reactor` (ikki POSIX hodisalar sikli uchun umumiy tayyorlik dvigateli, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` va `uds_driver_impl!` orqali soket dvigateli yo'naltirishini generatsiya qiladi).
4. Backend qatlami: `hio_uring` (no'x qoplama, `io_uring` halqasiga to'g'ridan-to'gir ulanish; ko'p-shot kutuvchilar `multishot` holat mashinasini umumiy ishlatadi), `hio_linux` (`io_uring` va `epoll` avtomatik moslashuvi), `hio_epoll`, `hio_mac`, `hio_win`, sof xotiradagi aniqka asoslangan xaos test backendi `hio_mock` va baremetal backend `hio_bare`. `hio_epoll` va `hio_mac` soket va fayl dvigatellari asos qatlam makrolari orqali generatsiya qilinadi, faqat hodisalar sikli, ochiq tarmoqchilar va platforma tizim chaqiruvlari qoladi.
5. Jadalash qatlami: `hio_exec` (yakkartaroq hodisa sikli va kechiktirilgan putil bloklash havuzi), `hio_sync` (stolda ichki nola heap ajratish sinxron primitivlari), `hio_mesh` (kechiktirilgan ajratishda yadro orqali kanal to'ri), `hio_chan` (bloklash va asinxron qulflisiz kanallar).
6. Soha qatlami: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` va `hio_req`.
7. Fasad qatlami: `hio_macro` (toza standart kutubxonaga asoslangan, bog'liqliksiz jarayon makrosi) va yuqori darajadagi statik yig'ilish fasadi `hio` (paket nomi ham, kutubxona nomi ham `hio`; ichki sozlash va ulash symbolari `#[doc(hidden)]` orqali yashirilgan, `idle-poll` xususiyati faqat shu fasad qatlamida saqlanib qolgan).
8. Moslashuv qatlami: `hio_ctrl_c` (fasad ustidagi `Ctrl+C` polling latch, `hio`ning `signal` xususiyatiga bog'liq).
9. Baholash to'plami: `hio_bench` (runtime'lararo samaradorlik me'yori) va `hio_bench_mem` (ajratilgan jarayonda bo'sh ulanishlarning xotira isboti).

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

### Yangi interfeys

`hio::tcp` fasadiga joriy yadro asosidagi qulay funksiyalar qo'shildi, shuning bilan `NetCore` ni qo'lda yaratish shart emas:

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

- `listen` / `listen_reused`: joriy runtime yadrosida kuzatuv manzilini bog'lash, ikkinchisi manzil qayta ishlatishni yoqadi.
- `connect`: sonli manzilga ulanish.
- `connect_host`: IP literal to'g'ridan-to'g'ri ulanish; domen ismlari A/AAAA navbatlashuv asosida tahlil qilinadi va har bir manzil uchun keskin raqobat olib boriladi, yomon oila yoki o'lik manzil faqat bitta RTT qoldig'iga xalaqit beradi.
- `hio::dns::current_resolver` / `try_current_resolver`: joriy yadroning ichidagi parslagichni olish.

Bufer va fayl qismiga ikkita yangi interfeys qo'shildi:

- `hio::buf::ReadRentExt::append(buf)`: `Vec` ning qolgan sig'imiga to'g'ridan-to'g'ri o'qish va uzunlikni kengaytirish, bo'sh sig'im nolga teng bo'lsa `Ok(0)` qaytaradi, o'rtada aloqador ajratishni amalga oshirmaydi.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: ko'rsatilgan joylashgan yozish umumiy qabul qiluvchiga o'tkazildi, backend aniq siljish asosida topshiradi, bir nechta kesishmaydigan oraliklarning yozishlari bir vaqtda harakatda bo'lishi mumkin.

`Ctrl+C` / `SIGTERM` sikllashish haqidagi ma'lumot alohida crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) da ko'rsatilgan.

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
