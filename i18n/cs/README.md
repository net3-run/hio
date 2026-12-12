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

V čele jsou synchronizační primitiva (×6,6), rozklad domén (×4,4), časovače (×3,8), signály (×3) a odvozování úloh (×2,6); kanály, síť a klienti požadavků dosáhly základní úrovně (×1), zaostává už jen tabulka slotů (×0,7). Zápisy o zlepšeních najdete v [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Souhrn podle kategorií, srovnání jednotlivých scénářů a podrobnosti pro každou instanci viz [zpráva o vyhodnocení](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Klíčové vlastnosti

- Jednojádrové plánování: 56býtková hlavička úlohy s biasovaným počítadlem, 2 KB pevný hotový prstenec s invazivním přelivovým seznamem, 4 KB hierarchické časové kolo s bitmapou, rezidentní paměť na jedno jádro pod 64 KB, nulový počet atomických instrukcí na horké cestě.
- Pružné uvolňování fyzických stránek: dvouúrovňová bitová tabulka slotů pro mikrostránky 4 KB a `PagedGenSlab` bez diskriminátoru spolu s monotonním dolním mezem generace brání falešným zásahům; vyrovnávací zásobník s pěti úrovněmi zarovnání stránek automaticky vrací fyzickou paměť podle posuvné hladiny. Ve spojení s modulem `idle` v `hio_tcp` zabírá každá z 20 000 nečinných TCP spojení na Linuxu na haldě jen 15 bajtů (celkem 311,2 KiB haldové paměti; podrobněji viz [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) a [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Nativní multiplatformní ovladač: Linux na moderních jádrech (5.1+) implicitně používá `io_uring` s odloadem do jádra, na starších jádrech nebo v omezených kontaineřích automaticky přepíná na `epoll`, lze specifikovat přes `RuntimeBuilder::backend` / `Backend` nebo `HIO_LINUX_BACKEND`, skutečný backend lze doptat přes `Runtime::backend()`; macOS se přizpůsobuje úrovním služeb heterogenních jader a byteovým pokynům událostí; Windows integruje zero-byte keepalive a bezvláknové vstupní/výstupní kroužky. Každá platforma má nezávislé balíkování s izolovaným kompilováním.
- Platformně adaptivní ladění: Při sestavování detekuje režim nízké spotřeby, cgroup CPU kvótu a lokální NUMA uzel, automaticky přepne na čekání na přerušení, vyvaruje se jádrových pollingových vláken a alokuje kroužkové fronty na lokálním uzlu; blokovací vlákna se dle platformy degradují (macOS pozadí service level, Windows EcoQoS, Linux omezeno na množinu energeticky úsporných jader), lze přepsat pomocí `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonální řezy funkcí: síťová základna, streamovací přenos, datagramy, lokální doménové sokety, souborový vstup/výstup, rozklad doménových jmen, šifrovaný přenos a hypertextové požadavky jsou vzájemně decouplé, funkce se aktivují podle potřeby, nepoužitý moduly mají nulové kompilační náklady.
- Čisté půjčení vlastnictví: celý stack je postaven na modelu půjčení vlastnictví a spravovaného okna s nulovým kopírováním, šifrovaný stream používá in-place šifrování/dekódování bez dvojího bufferu a podporuje offload jádra, požadavkový engine používá inlinované klíčové body a slovníkovou vektorovou skenovací metodu.

## Vrstvená struktura balíčků

Pracovní prostor je vrstven podle směru závislostí: smlouvy, základy, POSIXové základy, backend, plánování, domény a protokoly, aplikace, rozhraní; k dispozici je také sada pro vyhodnocování napříč runtimey. Každá vrstva závisí pouze na vrstvách pod sebou a její členy lze vydávat nezávisle.

1. Smluvní vrstva: `hio_trait` (protokol rozkládání bufferů, hardwarová topologie, cross-core probuzení a ortogonální drivarové traits).
2. Základní vrstva: `hio_slab` (intrusive singly-linked lists a slotové tabulky mikrostran), `hio_buf` (rozkládání raw pointerů, neatomické slice buffery, pětistranné paměťové pooly a univerzální streamové kombinatora), `hio_queue` (cross-process lock-free kroužky sdílené paměti, sequence-lock slotové tabulky a synchronizace čekání na adresu).
3. Základní vrstva POSIX: `hio_posix` (POSIX obal sdílený back-endy Linux a macOS), `hio_linux_sys` (systémové primitiva sdílená oběma Linuxovými event loop), `hio_fsblock` (blokovací souborový engine; přeposílání souborových driverů generuje makro `fs_driver_impl!`), `hio_reactor` (ready engine sdílený oběma POSIX event loop; přeposílání socket driverů generují makra `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` a `uds_driver_impl!`).
4. Vrstva back-endů: `hio_uring` (přímý přístup k kroužku `io_uring` bez obalu; multishot čekací moduly sdílejí `multishot` stroj stavů), `hio_linux` (automatická adaptace `io_uring` i `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, čistě in-memory deterministický chaos testovací back-end `hio_mock` a bare-metal back-end `hio_bare`. Socket i souborové drivery v `hio_epoll` a `hio_mac` jsou generovány makry z základní vrstvy; zachovány jsou pouze event loop, veřejné handle a systémová volání platformy.
5. Dispeching vrstva: `hio_exec` (single-core event loop a lazy-start blokovací pool), `hio_sync` (stack-inline zero-allocation synchronizační primitivy), `hio_mesh` (on-demand lazy-alokovaná cross-core channel mřížka), `hio_chan` (blokovací a asynchronní lock-free kanály).
6. Domény a protokolové vrstvy: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` a `hio_req`, dále `hio_http_base` sdílené klientem i serverem (gramatika polí společná pro HTTP/1.1, HTTP/2 a HTTP/3, Huffmanovo kódování a prefixové celé čísla), `hio_h2` (HPACK, kódování a dekódování rámů podle RFC 9113 a jednovláknová generická brána pro šíření) a `hio_http1` (skenování řídicích bajtů pomocí SIMD, tabulka tokenů podle RFC 9110, dělení řádků s poli, okno předčítání a dekódování chunked).
7. Aplikační vrstva: `hio_srv` (servery pro HTTP/1.1, HTTP/2 a HTTP/3), `hio_srv_mw` (univerzální HTTP middleware: důvěryhodné IP adresy klientů, CORS, omezení velikosti těla požadavku a doba zpracování), `hio_restart` (přechod naslouchání bez přerušení a směrování pomocí eBPF), `hio_quic` (přenos QUIC), `hio_quic_dcid` (uspořádání cílového ID spojení QUIC, sdílené mezi uživatelským stohem a restartovacím směrováním eBPF), `hio_h3` (HTTP/3 a QPACK), `hio_api_core` (jednovláknové jádro RPC s icode), `hio_api_cookie` (middleware a extraktor Cookie pro zařízení), `hio_api_captcha` (extraktor ověřovacích údajů pro opakovaný pokus o CAPTCHA), `hio_api_gen` (skenování API bez makel a generování kódu), `hio_cert` (jednovláknová dynamická mezipaměť certifikátů) a `hio_cert_trait` (smlouva pro načítání certifikátů).
8. Vrstva rozhraní: `hio_macro` (procedurální makra čistě se standardní knihovnou, bez závislostí) a statické vrchní rozhraní `hio` (název balíčku i knihovny je `hio`; interní ladicí a propojovací symboly jsou uzavřeny pomocí `#[doc(hidden)]`).
9. Testovací sady: `hio_bench` (mezi-runtime výkonový benchmark) a `hio_bench_mem` (důkaz paměťové náročnosti volných spojení v izolovaném procesu).

## Použití a rozhraní

Rozdělení úkolů a vývoj architektury viz [issue](https://atomgit.com/net3/hio/tree/main/issue). Název bránového balíčku je `hio`, název knihovny je `hio`.

Výchozí zapnutí rozhraní zahrnuje `macro`, `epoll` a `uring`; níže uvedený jednovláknový příklad vyžaduje povolení funkcionality `req` (implicitně přináší `tcp`, `dns`, `tls` a `fs`), vícejádrový příklad vyžaduje povolení `tcp`.

Fasáda navíc zveřejňuje univerzální tabulku slotů `hio::slab`, gramatiku linkového formátu a kódování/dekódování `hio::http` a deterministické testovací backendy `hio::mock`; implementace protokolů i testy lze přímo znovu využít bez přímého napojení na nižší balíčky.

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

### Praktická rozhraní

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
- `connect_host` (vyžaduje funkcionalitu `dns`): přímé spojení pomocí IP literálu; domény se rozkládají střídavě na A/AAAA a pro každou adresu se provádí závod s časovým posunem, takže vadná adresa nebo nefunkční adresa ztratí jen zlomek jednoho RTT.
- `hio::current_resolver` / `hio::try_current_resolver`: získá vláknový resolver pro aktuální jádro.

Praktická rozhraní pro vyrovnávací paměti a soubory:

- `hio::buf::ReadRentExt::append(buf)`: čte přímo do zbývající kapacity `Vec` a prodluží jeho délku; při nulové volné kapacitě vrací `Ok(0)`, bez mezipřidělení.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: poziční zápis nyní používá sdíleného příjemce; backend odesílá podle explicitního posunu a zápisy do více nesouvisejících intervalů mohou probíhat současně.

Příklad symetrického naslouchání na více jader (nulový náklad mezipřádrových front):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Bindnout a znovu použít naslouchací adresu
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Přijímání do spravovaného okna a zpětné zapsání beze změn (`write` automaticky přizpůsobí nulové kopírování podle velikosti užitečného zatížení)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
