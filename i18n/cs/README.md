# hio

Krosplatformní asynchronní runtime s jedním vláknem na jádro a nízkou spotřebou paměti, navržený speciálně pro úložišťové enginy a vícestupňový síťový přenos.

Každé výkonné jádro běží s vlastním privátním cyklem událostí a paměťovým bazénem, na horkých cestách jsou eliminovány atomické operace a zámočný závod, a po odeznění špičky vysoké konkurence se volná fyzická paměť automaticky vrací operačnímu systému.

## Klíčové vlastnosti

- Jednojádrové plánování: 56býtková hlavička úlohy s biasovaným počítadlem, 2 KB pevný hotový prstenec s invazivním přelivovým seznamem, 4 KB hierarchické časové kolo s bitmapou, rezidentní paměť na jedno jádro pod 64 KB, nulový počet atomických instrukcí na horké cestě.
- Elastické obnovení fyzických stránek: 4 KB mikrostránková dvouvrstvá bitmapová tabulka slotů s monotónní generací proti falešným zásahům, pětistupňová stránkově zarovnaná buffrová paměť podle posuvné hladiny automaticky vrací fyzickou paměť, stovka tisíc volných spojení má uživatelský stav paměti pod 13 MB.
- Nativní multiplatformní ovladač: Linux na moderních jádrech (5.1+) implicitně používá `io_uring` s odloadem do jádra, na starších jádrech nebo v omezených kontaineřích automaticky přepíná na `epoll`, lze specifikovat přes `RuntimeBuilder::backend` / `Backend` nebo `HIO_LINUX_BACKEND`, skutečný backend lze doptat přes `Runtime::backend()`; macOS se přizpůsobuje úrovním služeb heterogenních jader a byteovým pokynům událostí; Windows integruje zero-byte keepalive a bezvláknové vstupní/výstupní kroužky. Každá platforma má nezávislé balíkování s izolovaným kompilováním.
- Platformně adaptivní ladění: Při sestavování detekuje režim nízké spotřeby, cgroup CPU kvótu a lokální NUMA uzel, automaticky přepne na čekání na přerušení, vyvaruje se jádrových pollingových vláken a alokuje kroužkové fronty na lokálním uzlu; blokovací vlákna se dle platformy degradují (macOS pozadí service level, Windows EcoQoS, Linux omezeno na množinu energeticky úsporných jader), lze přepsat pomocí `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonální řezy funkcí: síťová základna, streamovací přenos, datagramy, lokální doménové sokety, souborový vstup/výstup, rozklad doménových jmen, šifrovaný přenos a hypertextové požadavky jsou vzájemně decouplé, funkce se aktivují podle potřeby, nepoužitý moduly mají nulové kompilační náklady.
- Čisté půjčení vlastnictví: celý stack je postaven na modelu půjčení vlastnictví a spravovaného okna s nulovým kopírováním, šifrovaný stream používá in-place šifrování/dekódování bez dvojího bufferu a podporuje offload jádra, požadavkový engine používá inlinované klíčové body a slovníkovou vektorovou skenovací metodu.

## Vyhodnocení výkonu

Srovnání na stejném stroji s `tokio`, `smol`, `compio`, `monoio` a s řadou knihoven kanálů, front a bytových bufferů provedeno na 11 reálných strojích, pokrývající Linux (x86_64, aarch64), macOS a Windows, celkem 100 srovnatelných scénářů.

Geometrický průměrný zrychlovací poměr vůči nejlepší konkurenci (hodnota > 1 znamená, že hio je rychlejší):

| Platforma | Počet strojů | Zrychlovací poměr |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Synchronizační primitiva, resolvování doménových jmen, signály, časovače a odvíjení úloh výrazně vedou; echo malých síťových paketů a tabulka slotů stále zaostávají, rozdíly a body ke zlepšení jsou zaznamenány v [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategorizovaný souhrn, srovnání scénář po scénáři a detaily podle jednotlivých strojů viz [report o vyhodnocení](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Vrstvená struktura balíčků

Projekt obsahuje 31 členů workspace: šest vrstev spolu s POSIX základní vrstvou celkem tvoří 30 core crate, navíc cross-runtime sada benchmarků `hio_bench`.

1. Smluvní vrstva: `hio_trait` (protokol rozkládání bufferů, hardwarová topologie, cross-core probuzení a ortogonální drivarové traits).
2. Základní vrstva: `hio_slab` (intrusive singly-linked lists a slotové tabulky mikrostran), `hio_buf` (rozkládání raw pointerů, neatomické slice buffery, pětistranné paměťové pooly a univerzální streamové kombinatora), `hio_queue` (cross-process lock-free kroužky sdílené paměti, sequence-lock slotové tabulky a synchronizace čekání na adresu).
3. POSIX základní vrstva: `hio_posix` (POSIX obálky sdílené backenty Linux a macOS), `hio_linux_sys` (systémové primity sdílené dvěma Linux event loop), `hio_fsblock` (blokovací souborový engine), `hio_reactor` (readiness engine sdílený dvěma POSIX event loop).
4. Backend vrstva: `hio_uring` (zero-wrapper přímý `io_uring` kroužek), `hio_linux` (autoadaptace mezi `io_uring` a `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, čistě paměťový deterministický chaos test backend `hio_mock` a bare-metal backend `hio_bare`.
5. Dispeching vrstva: `hio_exec` (single-core event loop a lazy-start blokovací pool), `hio_sync` (stack-inline zero-allocation synchronizační primitivy), `hio_mesh` (on-demand lazy-alokovaná cross-core channel mřížka), `hio_chan` (blokovací a asynchronní lock-free kanály).
6. Doménová vrstva: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` a `hio_req`.
7. Facade vrstva: `hio_macro` (čistá standard library zero-dependency procedurální makra) a top-level statická assembler facade `hio`.
8. Sada benchmarků: `hio_bench` (cross-runtime benchmarky).

## Použití a rozhraní

Rozdělování úloh a evoluční vývoj architektury viz [issue](https://atomgit.com/net3/hio/tree/main/issue). Název façádového balíčku je `hio_runtime`, název knihovny je `hio`.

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
