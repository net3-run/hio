# hio

Krosplatformní asynchronní runtime s jedním vláknem na jádro a nízkou spotřebou paměti, navržený speciálně pro úložišťové enginy a vícestupňový síťový přenos.

Každé výkonné jádro běží s vlastním privátním cyklem událostí a paměťovým bazénem, na horkých cestách jsou eliminovány atomické operace a zámočný závod, a po odeznění špičky vysoké konkurence se volná fyzická paměť automaticky vrací operačnímu systému.

## Vyhodnocení výkonu

Nativní kompilace na 11 fyzických strojích, srovnání na stejném stroji s `tokio`, `smol`, `compio`, `monoio` a s různými knihovnami kanálů, front a bajtových buforů; testování zahrnuje Linux (x86_64, aarch64), macOS i Windows, celkem 103 srovnatelných scénářů. Geometrický průměrný poměr zrychlení všech scénářů je ×1,4 (hodnota vyšší než 1 znamená, že hio je rychlejší):

| Platforma | Počet strojů | Geometrický průměr zrychlení |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Synchronizační primitivy (×6,6), rozpisování domén (×4,4), časovače (×3,8), signály (×3) a odvození úloh (×2,6) vedou, kanály, síť a request klient dosáhli úrovně referenční hodnoty (×1), pouze tabulka slotů (×0,7) stále zaostává; vylepšení jsou zaznamenána v [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Shrnutí podle kategorií, srovnání scénář po scénáři a detaily podle jednotlivých instancí najdete v [testovací zprávě](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Klíčové vlastnosti

- Jednojádrové plánování: 56býtková hlavička úlohy s biasovaným počítadlem, 2 KB pevný hotový prstenec s invazivním přelivovým seznamem, 4 KB hierarchické časové kolo s bitmapou, rezidentní paměť na jedno jádro pod 64 KB, nulový počet atomických instrukcí na horké cestě.
- Elastická reklamacie fyzických stránek: dvojsvrstvá bitmapová tabulka slotů pro 4 KB mikrostránky v kombinaci s nulovým diskriminatorem `PagedGenSlab` a monotónní spodní hranicí generace zabraňuje falešným shodám; pětistupňová stránkově zarovnaná bufferová vrstva podle posuvné hladiny automaticky vrací fyzickou paměť; v kombinaci s nezávislým crate `hio_idle` zabírá 20 000 volných TCP spojení na Linuxu pouhých 15 bajtů haldy na spojení (celkem 311,2 KiB haldové paměti, viz [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) a [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Nativní multiplatformní ovladač: Linux na moderních jádrech (5.1+) implicitně používá `io_uring` s odloadem do jádra, na starších jádrech nebo v omezených kontaineřích automaticky přepíná na `epoll`, lze specifikovat přes `RuntimeBuilder::backend` / `Backend` nebo `HIO_LINUX_BACKEND`, skutečný backend lze doptat přes `Runtime::backend()`; macOS se přizpůsobuje úrovním služeb heterogenních jader a byteovým pokynům událostí; Windows integruje zero-byte keepalive a bezvláknové vstupní/výstupní kroužky. Každá platforma má nezávislé balíkování s izolovaným kompilováním.
- Platformně adaptivní ladění: Při sestavování detekuje režim nízké spotřeby, cgroup CPU kvótu a lokální NUMA uzel, automaticky přepne na čekání na přerušení, vyvaruje se jádrových pollingových vláken a alokuje kroužkové fronty na lokálním uzlu; blokovací vlákna se dle platformy degradují (macOS pozadí service level, Windows EcoQoS, Linux omezeno na množinu energeticky úsporných jader), lze přepsat pomocí `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonální řezy funkcí: síťová základna, streamovací přenos, datagramy, lokální doménové sokety, souborový vstup/výstup, rozklad doménových jmen, šifrovaný přenos a hypertextové požadavky jsou vzájemně decouplé, funkce se aktivují podle potřeby, nepoužitý moduly mají nulové kompilační náklady.
- Čisté půjčení vlastnictví: celý stack je postaven na modelu půjčení vlastnictví a spravovaného okna s nulovým kopírováním, šifrovaný stream používá in-place šifrování/dekódování bez dvojího bufferu a podporuje offload jádra, požadavkový engine používá inlinované klíčové body a slovníkovou vektorovou skenovací metodu.

## Vrstvená struktura balíčků

Projekt obsahuje 33 členů pracovního prostoru: 30 jádrových crate rozdělených do sedmi skupin – smluvní vrstva, základní vrstva, POSIX základ, backendy, plánování, doménová vrstva a fasádová vrstva – a dále mezi-runtime testovací sadu `hio_bench`, nezávislý benchmark srovnání volné paměti `hio_bench_mem` a adaptační balíček `hio_ctrl_c` pro Ctrl+C.

1. Smluvní vrstva: `hio_trait` (protokol rozkládání bufferů, hardwarová topologie, cross-core probuzení a ortogonální drivarové traits).
2. Základní vrstva: `hio_slab` (intrusive singly-linked lists a slotové tabulky mikrostran), `hio_buf` (rozkládání raw pointerů, neatomické slice buffery, pětistranné paměťové pooly a univerzální streamové kombinatora), `hio_queue` (cross-process lock-free kroužky sdílené paměti, sequence-lock slotové tabulky a synchronizace čekání na adresu).
3. Základní vrstva POSIX: `hio_posix` (POSIX obal sdílený back-endy Linux a macOS), `hio_linux_sys` (systémové primitiva sdílená oběma Linuxovými event loop), `hio_fsblock` (blokovací souborový engine; přeposílání souborových driverů generuje makro `fs_driver_impl!`), `hio_reactor` (ready engine sdílený oběma POSIX event loop; přeposílání socket driverů generují makra `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` a `uds_driver_impl!`).
4. Vrstva back-endů: `hio_uring` (přímý přístup k kroužku `io_uring` bez obalu; multishot čekací moduly sdílejí `multishot` stroj stavů), `hio_linux` (automatická adaptace `io_uring` i `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, čistě in-memory deterministický chaos testovací back-end `hio_mock` a bare-metal back-end `hio_bare`. Socket i souborové drivery v `hio_epoll` a `hio_mac` jsou generovány makry z základní vrstvy; zachovány jsou pouze event loop, veřejné handle a systémová volání platformy.
5. Dispeching vrstva: `hio_exec` (single-core event loop a lazy-start blokovací pool), `hio_sync` (stack-inline zero-allocation synchronizační primitivy), `hio_mesh` (on-demand lazy-alokovaná cross-core channel mřížka), `hio_chan` (blokovací a asynchronní lock-free kanály).
6. Doménová vrstva: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` a `hio_req`.
7. Fasádová vrstva: `hio_macro` (procesní makra s nulovou závislostí čistě na standardní knihovně) a vrchní statická montážní fasáda `hio` (název balíčku i knihovny je `hio`, interní vyladěné a propojovací symboly jsou skryty prostřednictvím `#[doc(hidden)]`, vlastnost `idle-poll` je zachována pouze v této fasádové vrstvě).
8. Adaptační vrstva: `hio_ctrl_c` (pollingová západka pro `Ctrl+C` nad fasádou, závisí na vlastnosti `signal` knihovny `hio`).
9. Testovací sady: `hio_bench` (mezi-runtime výkonový benchmark) a `hio_bench_mem` (důkaz paměťové náročnosti volných spojení v izolovaném procesu).

## Použití a rozhraní

Rozdělení úkolů a vývoj architektury viz [issue](https://atomgit.com/net3/hio/tree/main/issue). Název bránového balíčku je `hio`, název knihovny je `hio`.

Ve výchozím stavu facade aktivuje pouze `macro`; následující jednójádrený příklad vyžaduje feature `req` (implicitně zahrnuje `tcp`, `dns`, `tls`, `fs`), vícejądrený příklad vyžaduje `tcp`.

Příklad minimálního běhu na jednom jádře:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Vytvořit klienta, odeslat HTTPS požadavek a přečíst celé tělo odpovědi
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Nové rozhraní

Fasáda `hio::tcp` nově nabízí pohodlné funkce založené na aktuálním jádře, které eliminují ruční vytváření `NetCore`:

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

- `listen` / `listen_reused`: váže posluchačskou adresu v aktuálním runtime jádře, druhá varianta navíc zapne opakované použití adresy.
- `connect`: připojí se k číselné adrese.
- `connect_host`: IP literal se propojí přímo; doménové jméno se resolvuje střídavě A/AAAA a pro každou adresu se spouští posunuté závodění — špatná adresní rodina či mrtvá adresa stojí jen zlomek jednoho RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: získá intra-threadový resolver aktuálního jádra.

Na straně buffrů a souborů jsou nově přidána dva rozhraní:

- `hio::buf::ReadRentExt::append(buf)`: čte přímo do zbývající kapacity `Vec` a prodluží jeho délku; při nulové volné kapacitě vrací `Ok(0)`, bez mezipřidělení.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: poziční zápis nyní používá sdíleného příjemce; backend odesílá podle explicitního posunu a zápisy do více nesouvisejících intervalů mohou probíhat současně.

Opakování (polling) `Ctrl+C` / `SIGTERM` je v nezávislém crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

Příklad symetrického naslouchání na více jader (nulový náklad mezipřádrových front):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Bindnout a znovu použít naslouchací adresu
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Přijmout v hostovaném okně, pak nulovou kopíí zapsat zpět beze změn
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
