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

Synchronizačné primitíva (×6,6), rozlišovanie doménových mien (×4,4), časovače (×3,8), signály (×3) a vetvenie úloh (×2,6) vedú; kanály, sieťové funkcie a klienti žiadostí dosiahli referenčnú úroveň (×1), zaostáva už iba tabuľka slotov (×0,7); body na zlepšenie sú zaznamenané v [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategorizovaný súhrn, porovnanie jednotlivých scenárov a podrobnosti podľa stroka nájdete v [hodnotiacej správe](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Hlavné vlastnosti

- Jednojadvrový plánovač: 56-bajtová hlavička úlohy s posuvným počítadlom, 2 KB pevný pripravený kruh s invazívnym prehodovým zoznamom, 4 KB bitmapové hierarchické časové koleso, rezidentná pamäť jedného jadra pod 64 KB, horúca cesta bez atómových inštrukcií.
- Pružné uvoľňovanie fyzických stránok: dvojvrstvová bitová mapa slotov pre 4 KB mikrostoránky a `PagedGenSlab` bez diskriminátora spolu s monotónnou dolnou hranicou generácie zabraňujú falošným zásahom; päťvrstvový vyrovnávací buffer zarovnaný podľa stránok automaticky vracia fyzickú pamäť podľa posuvnej vodnej hladiny; v kombinácii s modulom `idle` v `hio_tcp` zaberá každá z 20 000 nečinných TCP spojení na Linuxe iba 15 bajtov zásobníka (celkovo 311,2 KiB pamäte zásobníka; pozri [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) a [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Natívne viacplatforiemové ovládače: Linux v moderných jadrách (5.1+) predvolene používa `io_uring` so zachovaním jadrového offloadu, v starších jadrách alebo obmedzených kontajneroch sa automaticky prepne na `epoll`; backend je možno určiť prostredníctvom `RuntimeBuilder::backend` / `Backend` alebo `HIO_LINUX_BACKEND` a skutočný backend skontrolovať cez `Runtime::backend()`; macOS sa prispôsobí služobným triedam veľkých a malých jadier aj bajtovým nápovedám udalostí; Windows integruje detekciu živosti nulovým bajtom a bezvláknové I/O prstence. Každá platforma je nezávisle balená a kompilovaná v izolácii.
- Platforiemovo adaptívne ladenie: pri buildovaní detekuje nízku spotrebu energie, kvótu CPU cgroup a lokálny NUMA uzel, automaticky prejde na čakanie na prerušenie, vyhne sa jadrovému opýtavaciemu vláknaniu a alokuje prstenecové fronty na lokálnom uzle; blokujúce vlákna sa podľa platformy podriaďujú (macOS – pozadová služobná trieda, Windows – EcoQoS, Linux – obmedzenie na množinu energeticky efektívnych jadier), prekrýtime pomocou `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonálne rezy funkcií: sieťová základňa, prúdový prenos, datagramy, lokálne doménové sokety, vstup-výstup súborov, riešenie doménových mien, šifrovaný prenos a hypertextové požiadavky sú navzájom oddelené; funkcie sa zapínajú podľa potreby a nepoužívané moduly nemajú žiadne kompilačné náklady.
- Čisté prepožičanie vlastníctva: celý stack je založený na prepožičaní vlastníctva a modeli riadených okien bez kopírovania; šifrované prúdy používajú in-place šifrovanie a dešifrovanie bez dvojpufrovania so wsparím offloadu do jadra, výkonnostný motor požiadaviek používa inline kľúče strán a vektorové skenovanie šírky slova.

## Vrstvená štruktúra balíkov

Pracovné priestory sú vrstvené podľa smeru závislostí: zmluva, základ, POSIXové základy, backend, plánovanie, domény a protokoly, aplikácie a rozhranie; navyše je tu testovacia sada pre rôzne runtime prostredia. Každá vrstva závisí výlučne od vrstvy pod ňou; jej členovia môžu byť vydávaní nezávisle.

1. Zmluvná vrstva: `hio_trait` (protokol rozkladu bufferov, hardvérová topológia, prebúdanie medzi jadrami a ortogonálne vlastnosti ovládačov).
2. Základná vrstva: `hio_slab` (invazívne prepojené zoznamy a tabuľky slotov mikrostrán), `hio_buf` (rozklad surových ukazovateľov, neatomické sekčné buffery, päťúrovňové pamäťové pooly a všeobecné prúdové kombinátory), `hio_queue` (medziprocesový bezuzamykací zdieľaný pamäťový prstenec, tabuľky slotov sekvenčných zámkov a synchronizácia čakania na adresu).
3. POSIX základná vrstva: `hio_posix` (POSIX obaly zdieľané backendmi Linux a macOS), `hio_linux_sys` (systémové primitíva zdieľané dvoma Linux event slučkami), `hio_fsblock` (blokujúci súborový engine, generuje preposielanie súborového riadiaceho programu pomocou `fs_driver_impl!`), `hio_reactor` (engine pre pripravenosť zdieľaný dvoma POSIX event slučkami, generuje preposielanie socketových riadiacich programov pomocou `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` a `uds_driver_impl!`).
4. Backend vrstva: `hio_uring` (priame pripojenie k prstencu `io_uring` bez obalu, viaczáberové čakacie prvky zdieľajú stavový automát `multishot`), `hio_linux` (automatická adaptácia `io_uring` a `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, čistá pamäťová deterministická chaos testovacie backend `hio_mock` a bare-metal backend `hio_bare`. Socketové a súborové riadiace programy v `hio_epoll` a `hio_mac` generujú makrá základnej vrstvy; ponechávajú sa len event slučka, verejné úchyty a platformové systémové volania.
5. Rozvrhovacia vrstva: `hio_exec` (event loop pre jedno jadro a lenivý štart blokujúceho poolu), `hio_sync` (stack inlinované synchronizačné prímity s nulovou heap alokáciou), `hio_mesh` (lenivo alokovaná sieť kanálov medzi jadrami na požiadanie), `hio_chan` (blokujúce a asynchrónne bezuzamykacie kanály).
6. Doména a protokolová vrstva: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` a `hio_req`, ako aj `hio_http_base` spoločný pre klienta a servera (gramatika polí spoločná pre HTTP/1.1, HTTP/2 a HTTP/3, Huffmanovo kódovanie a prefixové celé čísla), `hio_h2` (HPACK, kódovanie a dekódovanie rámcov podľa RFC 9113 a jednójadrová generačná brána šírenia) a `hio_http1` (SIMD skenovanie kontrolných bajtov, tabuľka tokenov podľa RFC 9110, delenie riadkov polí, okno predčítania a dekódovanie chunked).
7. Aplikačná vrstva: `hio_srv` (servery HTTP/1.1, HTTP/2 a HTTP/3), `hio_srv_mw` (univerzálne HTTP middleware: dôveryhodné IP adresy klientov, CORS, obmedzenie veľkosti tela žiadosti a čas spracovania žiadosti), `hio_restart` (prijímanie spojení bez prerušenia a smerovanie pomocou eBPF), `hio_quic` (prenos QUIC), `hio_quic_dcid` (usporiadanie ID cieľového spojenia QUIC, zdieľané medzi používateľskou zásobou a reštartovacím smerovaním eBPF), `hio_h3` (HTTP/3 a QPACK), `hio_api_core` (jednjadrové jadro RPC icode), `hio_api_cookie` (middleware a extraktor zariadenových súborov cookie), `hio_api_captcha` (extraktor overovacích údajov na opätovné vyskúšanie overovacieho kódu), `hio_api_gen` (skenovanie API bez makier a generovanie kódu), `hio_cert` (jednjadrová dynamická vyrovnávacia pamäť certifikátov) a `hio_cert_trait` (zmluva načítavania certifikátov).
8. Vrstva rozhrania: `hio_macro` (procedurálne makrá bez závislostí, založené výlučne na štandardnej knižnici) a statické zostavovacie rozhranie najvyššej úrovne `hio` (názov balíka aj knižnice je `hio`; interné ladenie a pripojovacie symboly sú uzavreté pomocou `#[doc(hidden)]`).
9. Evaluačná sada: `hio_bench` (cross-runtime výkonnostné benchmarkovanie) a `hio_bench_mem` (dôkaz o pamäti voľných pripojení v izolovanom procese).

## Použitie a rozhrania

Rozdelenie úloh a architektonický vývoj nájdete v [issue](https://atomgit.com/net3/hio/tree/main/issue). Názov balíka bránového balíka je `hio`, názov knižnice je `hio`.

Rozhranie predvolene aktivuje `macro`, `epoll` a `uring`; nižšie uvedené príklady pre jedno jadro vyžadujú zapnutie funkcie `req` (ktorá implicitne zahrnuje `tcp`, `dns`, `tls` a `fs`), zatiaľ čo príklady pre viaceré jadrá vyžadujú zapnutie `tcp`.

Fasáda navyše verejne sprístupňuje všeobecnú tabuľku slotov `hio::slab`, gramatiku a kódovanie/dekódovanie formátu linky `hio::http` a deterministický testovací backend `hio::mock`; implementácie a testy protokolov ich môžu priamo opätovne využiť bez nutnosti priameho pripojenia k nižším balíkom.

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

### Praktické rozhrania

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
- `connect_host` (vyžaduje funkciu `dns`): priame pripojenie pomocou IP adresy v textovej podobe; doménové mená sa rozlišujú striedavo podľa záznamov A/AAAA a s každou adresou sa preteká s rozvrhnutým štartom, takže neplatná rodina alebo nefunkčná adresa spôsobí stratu iba zlomku jedného RTT.
- `hio::current_resolver` / `hio::try_current_resolver`: získava rezolútor viazaný na vlákno aktuálneho jadra.

Praktické rozhrania pre vyrovnávacie pamäte a súbory:

- `hio::buf::ReadRentExt::append(buf)`: priamo číta do zostávajúcej kapacity `Vec` a predlžuje dĺžku; pri nulovej voľnej kapacite vráti `Ok(0)` bez medznej alokácie.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: pozorové pínanie prechádza na zdieľaného prijímateľa; backend odosiela podľa explicitného posunu a zápis do viacerých nesúvislých intervalov môže prebiehať súčasne.

Príklad symetrického naslúchania na viacerých jadrách (nulové náklady medzijadrovej fronty):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Pripojí a opakovane využije počúvajúcu adresu
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Prijímanie do spravovaného okna a následné prepísanie bez úprav (`write` adaptívne využíva kopírovanie s nulovou nákladnosťou podľa veľkosti užitočného zaťaženia)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
