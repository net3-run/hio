# hio

Krížovo platformové asynchrónne prostredie s jednoväkovým modelom pre každé jadro a nízkou spotrebou pamäte, navrhnuté špecificky pre diskovacie enginy a viaccestný síťový prenos.

Každé výkonné jadro samostatne prevádzkuje vlastnú slučku udalostí a pool pamäte; na horúcich cestách sa eliminujú atomárne operácie a konflikt zamkov a po uplynutí špičkového záťaže s vysokou konkurenciou sa voľná fyzická pamäť automaticky vráta operačnému systému.

## Hlavné vlastnosti

- Jednojadvrový plánovač: 56-bajtová hlavička úlohy s posuvným počítadlom, 2 KB pevný pripravený kruh s invazívnym prehodovým zoznamom, 4 KB bitmapové hierarchické časové koleso, rezidentná pamäť jedného jadra pod 64 KB, horúca cesta bez atómových inštrukcií.
- Elasticke uvoľňovanie fyzických strán: 4 KB mikrostratová dvojjahrová bitmapová tabuľa slotov s monotónnou dolnou hranicou generácie proti falošným zrážkam, päťúrovňové zarovnané bufferové pooly strán automaticky vracajú fyzickú pamäť podľa posuvných hladín; pamäť v uživatelskom režime pre sto tisíc voľných pripojení je pod 13 MB.
- Natívne viacplatforiemové ovládače: Linux v moderných jadrách (5.1+) predvolene používa `io_uring` so zachovaním jadrového offloadu, v starších jadrách alebo obmedzených kontajneroch sa automaticky prepne na `epoll`; backend je možno určiť prostredníctvom `RuntimeBuilder::backend` / `Backend` alebo `HIO_LINUX_BACKEND` a skutočný backend skontrolovať cez `Runtime::backend()`; macOS sa prispôsobí služobným triedam veľkých a malých jadier aj bajtovým nápovedám udalostí; Windows integruje detekciu živosti nulovým bajtom a bezvláknové I/O prstence. Každá platforma je nezávisle balená a kompilovaná v izolácii.
- Platforiemovo adaptívne ladenie: pri buildovaní detekuje nízku spotrebu energie, kvótu CPU cgroup a lokálny NUMA uzel, automaticky prejde na čakanie na prerušenie, vyhne sa jadrovému opýtavaciemu vláknaniu a alokuje prstenecové fronty na lokálnom uzle; blokujúce vlákna sa podľa platformy podriaďujú (macOS – pozadová služobná trieda, Windows – EcoQoS, Linux – obmedzenie na množinu energeticky efektívnych jadier), prekrýtime pomocou `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonálne rezy funkcií: sieťová základňa, prúdový prenos, datagramy, lokálne doménové sokety, vstup-výstup súborov, riešenie doménových mien, šifrovaný prenos a hypertextové požiadavky sú navzájom oddelené; funkcie sa zapínajú podľa potreby a nepoužívané moduly nemajú žiadne kompilačné náklady.
- Čisté prepožičanie vlastníctva: celý stack je založený na prepožičaní vlastníctva a modeli riadených okien bez kopírovania; šifrované prúdy používajú in-place šifrovanie a dešifrovanie bez dvojpufrovania so wsparím offloadu do jadra, výkonnostný motor požiadaviek používa inline kľúče strán a vektorové skenovanie šírky slova.

## Testovanie výkonu

Porovnanie s `tokio`, `smol`, `compio`, `monoio` a rôznymi knižnicami kanálov, front a bytových buffrov na 11 skutočných strojoch, pokrývajúce Linux (x86_64, aarch64), macOS a Windows, celkom 100 porovnateľných scenárov.

Geometrický priemer urýchlenia oproti najlepšiemu konkurentovi (hodnota väčšia ako 1 znamená, že hio je rýchlejšia):

| Platforma | Počet strojov | Úrýchlenie |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Synchronizačné primitívy, riešenie doménových mien, signály, časovače a odvodenie úloh výrazne vedú; sieťové echo malých pakietov a tabuľka slotov stále zaostávajú, rozdiely a položky na zlepšenie sú zaznamenané v [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Súhrn podľa kategórií, porovnanie po jednotlivých scenároch a detaily podľa stroja pozrite v [správe o testovaní](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Vrstvená štruktúra balíkov

Projekt obsahuje 31 členov workspace: šesť vrstiev a POSIX základná vrstva spolu 30 základných crate, plus medzi-runtime evaluačný súbor `hio_bench`.

1. Zmluvná vrstva: `hio_trait` (protokol rozkladu bufferov, hardvérová topológia, prebúdanie medzi jadrami a ortogonálne vlastnosti ovládačov).
2. Základná vrstva: `hio_slab` (invazívne prepojené zoznamy a tabuľky slotov mikrostrán), `hio_buf` (rozklad surových ukazovateľov, neatomické sekčné buffery, päťúrovňové pamäťové pooly a všeobecné prúdové kombinátory), `hio_queue` (medziprocesový bezuzamykací zdieľaný pamäťový prstenec, tabuľky slotov sekvenčných zámkov a synchronizácia čakania na adresu).
3. POSIX základná vrstva: `hio_posix` (POSIX obaly zdieľané backendmi Linux a macOS), `hio_linux_sys` (systémové prímity zdieľané dvomi Linux event loopmi), `hio_fsblock` (blokujúci súblový engine), `hio_reactor` (engine pripravenosti zdieľaný dvomi POSIX event loopmi).
4. Backendová vrstva: `hio_uring` (priamy `io_uring` prstenec bez obalu), `hio_linux` (automatická adaptácia medzi `io_uring` a `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, čistý pamäťový deterministický chaotický testovací backend `hio_mock` a bare-metal backend `hio_bare`.
5. Rozvrhovacia vrstva: `hio_exec` (event loop pre jedno jadro a lenivý štart blokujúceho poolu), `hio_sync` (stack inlinované synchronizačné prímity s nulovou heap alokáciou), `hio_mesh` (lenivo alokovaná sieť kanálov medzi jadrami na požiadanie), `hio_chan` (blokujúce a asynchrónne bezuzamykacie kanály).
6. Doménová vrstva: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` a `hio_req`.
7. Facade vrstva: `hio_macro` (procedurálne makrá s nulovými závislosťami a čistou štandardnou knižnicou) a vrchná statická zostavovacia facade `hio`.
8. Evaluačný súbor: `hio_bench` (medzi-runtime referenčné merania).

## Použitie a rozhrania

Rozdelenie úloh a vývoj architektúry pozrite v [issue](https://atomgit.com/net3/hio/tree/main/issue). Názov fascádnového balíka je `hio_runtime`, názov knižnice je `hio`.

Fasáda predvolene povoľuje iba `macro`; jednojadrový príklad vyžaduje zapnutie vlastnosti `req` (implikuje `tcp`, `dns`, `tls`, `fs`), viacjadrový príklad vyžaduje zapnutie `tcp`.

Minimálny príklad spustenia na jednom jadre:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Vytvorí klienta a odošle HTTPS požiadavku, prečíta celý tel odpovede
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Príklad symetrického naslúchania na viacerých jadrách (nulové náklady medzijadrovej fronty):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Pripojí a opakovane využije počúvajúcu adresu
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Prijíma cez spravované okno, potom zapisuje pôvodný obsah bez kopírovania
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
