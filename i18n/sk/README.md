# hio

Krížovo platformové asynchrónne prostredie s jednoväkovým modelom pre každé jadro a nízkou spotrebou pamäte, navrhnuté špecificky pre diskovacie enginy a viaccestný síťový prenos.

Každé výkonné jadro samostatne prevádzkuje vlastnú slučku udalostí a pool pamäte; na horúcich cestách sa eliminujú atomárne operácie a konflikt zamkov a po uplynutí špičkového záťaže s vysokou konkurenciou sa voľná fyzická pamäť automaticky vráta operačnému systému.

## Testovanie výkonu

Natívny preklad na 11 fyzických strojoch, porovnanie na tých istých strojoch s `tokio`, `smol`, `compio`, `monoio` a rôznymi knižnicami kanálov, front a byteových buffrov. Pokrytie: Linux (x86_64, aarch64), macOS a Windows, spolu 103 porovnateľných scenárov. Geometrický priemer akcelerácie pre všetky scenáre je ×1,4 (hodnota väčšia ako 1 znamená, že hio je rýchlejšia):

| Platforma | Počet hostov | Geometrický priemer zrýchlenia |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Synchronizačné primitívy (×6,6), riešenie domén (×4,4), časovače (×3,8), signály (×3) a odvodenie úloh (×2,6) vedú, kanály, sieť a klient požiadaviek dohnali referenčnú úroveň (×1), iba slotová tabuľa (×0,7) stále zaostáva, body na zlepšenie sú uvedené v [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategorizovaný súhrn, porovnanie po scenároch a podrobnosti podľa jednotlivých zariadení nájdete v [evaluačnom reporte](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Hlavné vlastnosti

- Jednojadvrový plánovač: 56-bajtová hlavička úlohy s posuvným počítadlom, 2 KB pevný pripravený kruh s invazívnym prehodovým zoznamom, 4 KB bitmapové hierarchické časové koleso, rezidentná pamäť jedného jadra pod 64 KB, horúca cesta bez atómových inštrukcií.
- Elasticke uvoľňovanie fyzických strán: 4 KB mikrostratová dvojjahrová bitmapová tabuľa slotov s monotónnou dolnou hranicou generácie proti falošným zrážkam, päťúrovňové zarovnané bufferové pooly strán automaticky vracajú fyzickú pamäť podľa posuvných hladín; pamäť v uživatelskom režime pre sto tisíc voľných pripojení je pod 13 MB.
- Natívne viacplatforiemové ovládače: Linux v moderných jadrách (5.1+) predvolene používa `io_uring` so zachovaním jadrového offloadu, v starších jadrách alebo obmedzených kontajneroch sa automaticky prepne na `epoll`; backend je možno určiť prostredníctvom `RuntimeBuilder::backend` / `Backend` alebo `HIO_LINUX_BACKEND` a skutočný backend skontrolovať cez `Runtime::backend()`; macOS sa prispôsobí služobným triedam veľkých a malých jadier aj bajtovým nápovedám udalostí; Windows integruje detekciu živosti nulovým bajtom a bezvláknové I/O prstence. Každá platforma je nezávisle balená a kompilovaná v izolácii.
- Platforiemovo adaptívne ladenie: pri buildovaní detekuje nízku spotrebu energie, kvótu CPU cgroup a lokálny NUMA uzel, automaticky prejde na čakanie na prerušenie, vyhne sa jadrovému opýtavaciemu vláknaniu a alokuje prstenecové fronty na lokálnom uzle; blokujúce vlákna sa podľa platformy podriaďujú (macOS – pozadová služobná trieda, Windows – EcoQoS, Linux – obmedzenie na množinu energeticky efektívnych jadier), prekrýtime pomocou `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonálne rezy funkcií: sieťová základňa, prúdový prenos, datagramy, lokálne doménové sokety, vstup-výstup súborov, riešenie doménových mien, šifrovaný prenos a hypertextové požiadavky sú navzájom oddelené; funkcie sa zapínajú podľa potreby a nepoužívané moduly nemajú žiadne kompilačné náklady.
- Čisté prepožičanie vlastníctva: celý stack je založený na prepožičaní vlastníctva a modeli riadených okien bez kopírovania; šifrované prúdy používajú in-place šifrovanie a dešifrovanie bez dvojpufrovania so wsparím offloadu do jadra, výkonnostný motor požiadaviek používa inline kľúče strán a vektorové skenovanie šírky slova.

## Vrstvená štruktúra balíkov

Projekt obsahuje 32 členov workspacu: 30 jadroových crate rozdelených do siedmich skupín – konnatty, základňa, POSIXové základy, backend, plánovanie, doména a fasáda – a navyše medzi-runtime sada benchmarkov `hio_bench` a adaptérový balík `hio_ctrl_c` pre Ctrl+C.

1. Zmluvná vrstva: `hio_trait` (protokol rozkladu bufferov, hardvérová topológia, prebúdanie medzi jadrami a ortogonálne vlastnosti ovládačov).
2. Základná vrstva: `hio_slab` (invazívne prepojené zoznamy a tabuľky slotov mikrostrán), `hio_buf` (rozklad surových ukazovateľov, neatomické sekčné buffery, päťúrovňové pamäťové pooly a všeobecné prúdové kombinátory), `hio_queue` (medziprocesový bezuzamykací zdieľaný pamäťový prstenec, tabuľky slotov sekvenčných zámkov a synchronizácia čakania na adresu).
3. POSIX základná vrstva: `hio_posix` (POSIX obaly zdieľané backendmi Linux a macOS), `hio_linux_sys` (systémové primitíva zdieľané dvoma Linux event slučkami), `hio_fsblock` (blokujúci súborový engine, generuje preposielanie súborového riadiaceho programu pomocou `fs_driver_impl!`), `hio_reactor` (engine pre pripravenosť zdieľaný dvoma POSIX event slučkami, generuje preposielanie socketových riadiacich programov pomocou `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` a `uds_driver_impl!`).
4. Backend vrstva: `hio_uring` (priame pripojenie k prstencu `io_uring` bez obalu, viaczáberové čakacie prvky zdieľajú stavový automát `multishot`), `hio_linux` (automatická adaptácia `io_uring` a `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, čistá pamäťová deterministická chaos testovacie backend `hio_mock` a bare-metal backend `hio_bare`. Socketové a súborové riadiace programy v `hio_epoll` a `hio_mac` generujú makrá základnej vrstvy; ponechávajú sa len event slučka, verejné úchyty a platformové systémové volania.
5. Rozvrhovacia vrstva: `hio_exec` (event loop pre jedno jadro a lenivý štart blokujúceho poolu), `hio_sync` (stack inlinované synchronizačné prímity s nulovou heap alokáciou), `hio_mesh` (lenivo alokovaná sieť kanálov medzi jadrami na požiadanie), `hio_chan` (blokujúce a asynchrónne bezuzamykacie kanály).
6. Doménová vrstva: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` a `hio_req`.
7. Fasádová vrstva: `hio_macro` (čistý process macro na báze štandardnej knižnice s nulovými závislosťami) a top-level statická montážna fasáda `hio` (názov balíka aj knižnice je `hio`, interné optimalizačné a prepojené symboly sú konzolidované pomocou `#[doc(hidden)]`).
8. Adaptačná vrstva: `hio_ctrl_c` (západka na cyklické dopytovanie `Ctrl+C` nad fasádou, závislá od funkcie `signal` v `hio`)。
9. Evaluačný súbor: `hio_bench` (medzi-runtime referenčné merania).

## Použitie a rozhrania

Rozdelenie úloh a architektonický vývoj nájdete v [issue](https://atomgit.com/net3/hio/tree/main/issue). Názov balíka bránového balíka je `hio`, názov knižnice je `hio`.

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

### Novo pridané rozhranie

Fasáda `hio::tcp` pridáva nové pohodlné funkcie založené na aktuálnom jadre, čím odpadá ručné vytváranie `NetCore`:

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

- `listen` / `listen_reused`: viaže adresné miesto na počúvanie v aktuálnom runtime jadre; druhá funkcia povoľuje opätovné použitie adresy.
- `connect`: pripojí sa k číselnej adrese.
- `connect_host`: pri IP doslovných hodnotách sa pripojí priamo; názvy hostiteľov sa riešia striedavo podľa A/AAAA a pre každú adresu sa spúšta rozložené pretekanie – chybná rodina alebo mŕtva adresa stratí len zlomok jedného RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: získa vláknový riešiteľ aktuálneho jadra.

Na strane buffrov a súborov sa pridávajú dva nové rozhrania:

- `hio::buf::ReadRentExt::append(buf)`: priamo číta do zostávajúcej kapacity `Vec` a predlžuje dĺžku; pri nulovej voľnej kapacite vráti `Ok(0)` bez medznej alokácie.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: pozorové pínanie prechádza na zdieľaného prijímateľa; backend odosiela podľa explicitného posunu a zápis do viacerých nesúvislých intervalov môže prebiehať súčasne.

Polling `Ctrl+C` / `SIGTERM` nájdete v nezávislom crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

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
