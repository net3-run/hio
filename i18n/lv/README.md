# hio

Platforma, katrā kodolā vienvītols, ar zemu atmiņas lietojumu asinhronā izpildes vidē, izstrādāta tieši uzglabāšanas dzinējiem un daudzceļa tīkla pārsūtīšanai.

Katrs izpildes kodols neatkarīgi darbojas ar sava notikumu cikla un atmiņas krātuves, karajos ceļos novēršot atomāras darbības un bloķēšanas konkurensi, un pēc lielas paralēlības plūsmas mazināšanās automātiski atgriež brīvo fizisko atmiņu operētājsistēmā.

## Galvenās īpašības

- Vienkodola vadīšana: 56 baitu nobīdes skaitītāja uzdevumu virsraksts, 2 KB fiksētais gatavības aploks ar invasīvo pārpildes sietu sarakstu, 4 KB bitu kartes hierarhiskais laika riņķis, vienkodola pastāvīgā atmiņa mazāka par 64 KB, karajā ceļā nulle atomāru instrukciju.
- Elastīga fizisko lapu atguve: 4 KB mikrolapas divlīmeņu bitkartes sliežu tabula ar monotoni augošās paaudzes apakšējo robežu pret kļūdainu izlasi, piecu pakāpju lapas sakārtotais buferu krātuve automātiski atgriež fizisko atmiņu pēc slīdošajiem līmeņiem, simts tūkstošu brīvu savienojumu lietojumlīmeņa atmiņa zem 13 MB.
- Natīvi visplatformu vadītāji: Linux modernā kodolā (5.1+) noklusējuma režīmā izmanto `io_uring` un saglabā kodola offloadingu, vecākā kodolā vai ierobežotā konteinerā automātiski pāriet uz `epoll`; var norādīt ar `RuntimeBuilder::backend` / `Backend` vai `HIO_LINUX_BACKEND` un izmeklēt faktisko aizmuguri ar `Runtime::backend()`; macOS pielāgo lielo/mazo kodolu servisa līmeņiem un notikumu bajtu norādēm; Windows apvieno nulles bajtu dzīvības pārbaudi un bezteadu ievadizvades gredzenus. Katra platforma ir neatkarīgi iepakota un izolēti kompilēta.
- Platformas adaptīva optimizācija: būvēšanas laikā detektē zemas jaudas režīmu, cgroup CPU kvotu un NUMA lokālos mezglus, automātiski pāriet uz pārtraukumu gaidīšanu, izvairās no kodola pollēšanas teadiem un piešķir gredzenveida rindas lokālajā mezglā; bloķējošās teadi tiek samazinātas atbilstoši platformai (macOS fona servisa līmenis, Windows EcoQoS, Linux ierobežots līdz enerģijas efektivitātes kodolu kopai), var pārrakstīt ar `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonālas spēju šķēles: tīkla pamatne, straumes pārsūtīšana, datogrammas, lokālās domēna ligzdas, failu lasīšana-rakstīšana, domēnu vārdu izšķīšana, šifrēta pārsūtīšana un hiperkarsteksta pieprasījumi savā starpā atdalīti; iespējas ieslēgt pēc vajadzības, neizmantotajiem moduļiem nulle kompilācijas izmaksu.
- Tīra īpašuma nomāta: visa steka balstīta uz īpašuma nomātas un pārvaldīta loga nulles kopijas modeli, šifrētās straumes izmanto bez dubultbufera vietas šifrēšanu-dekodēšanu ar kodola novietošanas atbalstu, pieprasījumu dzinējs izmanto iebūvētas vietas atslēgas un vārda platumu vektoru skenēšanu.

## Veiktspējas novērtējums

Salīdzinājums ar `tokio`, `smol`, `compio`, `monoio` un dažādām kanālu, rindu un bajātu bufera bibliotēkām, veikts, izmantojot vienas iekārtas salīdzināšanu 11 reālu iekārtu vidē, aptverot Linux (x86_64, aarch64), macOS un Windows, kopā 100 salīdzināmi scenāriji.

Ģeometriskais vidējais paātrinājums attiecībā pret labāko konkurentu (lielāks par 1 nozīmē, ka hio ir ātrāks):

| Platforma | Iekārtu skaits | Paātrinājums |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Sinkronizācijas primitīvas, domēnu vārdiem risināšana, signāli, taimeri un uzdevumu izveide acīmredzami izceļas; tīkla mazo paketu atspiediens un slotu tabulas joprojām atpaliek, atšķirība un uzlabojumi reģistrēti [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategoriju kopsavilkums, scenāriju salīdzinājumi un detaļas pēc iekārtām skatāmas [novērtēšanas ziņojumā](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Hierarhiskā pakas struktūra

Projektā ir 31 darbvietas loceklis: sešu slāņu un POSIX pamatnes slāņa kopā 30 pamata crate, papildu cross-runtime testēšanas suite `hio_bench`.

1. Līguma slānis: `hio_trait` (bufera sadalīšanas protokols, aparatūras topoloģija, starpkodolu pamodināšana un ortogonāli vadītāja atribūti).
2. Pamatnes slānis: `hio_slab` (invazīvi saistītie saraksti un mikro lapas slotu tabulas), `hio_buf` (raw pointeru sadalīšana, neatomāru slice buferi, piecu līmeņu atmiņas bāzes un vispārīgu plūsmu kombinatori), `hio_queue` (starpprocesu bezslēžu kopīgo atmiņu gredzeni, sekvences slēdzu slotu tabulas un adrešu gaidīšanas sinhronizācija).
3. POSIX pamatnes slānis: `hio_posix` (POSIX apvalki, ko koplieto Linux un macOS aizmugures), `hio_linux_sys` (sistēmas primīvi, ko koplieto divi Linux notikumu cikli), `hio_fsblock` (bloķējošs failu dzinējs), `hio_reactor` (gatavības dzinējs, ko koplieto divi POSIX notikumu cikli).
4. Aizmugures slānis: `hio_uring` (bez apvalka tieši `io_uring` gredzeni), `hio_linux` (`io_uring` un `epoll` automātiskā pielāgošana), `hio_epoll`, `hio_mac`, `hio_win`, tīra atmiņa deterministiskais haosa testēšanas aizmuguris `hio_mock` un bare-metal aizmuguris `hio_bare`.
5. Shēdulas slānis: `hio_exec` (vienkodola notikumu cikls un slāgas starta bloķējošā bāze), `hio_sync` (steka inline nulles kaudzes piešķīruma sinhronizācijas primīvi), `hio_mesh` (pēc pieprasījuma slāgas piešķirts starpkodolu kanālu režģis), `hio_chan` (bloķējoši un asinhroni bezslēžu kanāli).
6. Domēna slānis: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` un `hio_req`.
7. Fasādes slānis: `hio_macro` (tīra standarta bibliotēka nulles atkarību procesa makro) un augstākā līmeņa statiskā savārīšanas fasāde `hio`.
8. Testēšanas suite: `hio_bench` (cross-runtime benchmark).

## Lietošana un saskarne

Informāciju par uzdevumu sadalīšanu un arhitektūras attīstību skatiet [issue](https://atomgit.com/net3/hio/tree/main/issue). Fasādes pakotnes nosaukums ir `hio`, bet bibliotēkas nosaukums ir `hio`.

Fasāda noklusējumā aktivizē tikai `macro`; apakšējam vienkodola piemēram jāiespējo `req` īpašība (pārnesot implicīti `tcp`, `dns`, `tls`, `fs`), daudzkodola piemēram jāiespējo `tcp`.

Minimāla vienkodola izpildes piemērs:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Izveidot klientu un uzsākt HTTPS pieprasījumu, lasīt pilnu atbildes korpusu
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Daudzkodolu simetriskās klausīšanās piemērs (nulle starpkodolu rindas izmaksu):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Saistīt un atkārtoti izmantot klausīšanās adresi
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Pārvaldītā loga saņemšana, pēc tam nullas kopijas atpakaļrakstīšana
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
