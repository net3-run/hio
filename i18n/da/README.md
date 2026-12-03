# hio

Tværplatforms asynkron runtime, enkelttrådet pr. kerne med lavt mindeforbrug, designet til lagermotorer og multipath-netværkstransport.

Hver eksekveringskerne kører uafhængigt en privat begivenhedsløkke og mindepulje; varmstien eliminerer atomare operationer og låsekonkurrence, og inaktive fysiske sider returneres automatisk til operativsystemet, når højkonkurrencespitserne aftager.

## Ydelsestest

Nativt kompileret på 11 rigtige maskiner, sammenlignet med `tokio`, `smol`, `compio`, `monoio` samt diverse kanal-, kø- og bytebuffer-biblioteker på samme maskin, med dækning af Linux (x86_64, aarch64), macOS og Windows – i alt 103 sammenlignelige scenarier. Den geometriske gennemsnitlige fremskytningsfaktor over alle scenarier er ×1.4 (større end 1 betyder at hio er hurtigere):

| Platform | Antal maskiner | Geometrisk gennemsnitsacceleration |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Synkroniseringsprimitiver (×6,6), domænenavnløsning (×4,4), timer (×3,8), signaler (×3) og opgaveudledning (×2,6) ligger foran, kanaler, netværk og forespørgselsclient har indhentet referencen (×1), kun slottegn (×0,7) ligger stadig tilbage – forbedringspunkter er optaget i [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategoriseret oversigt, scene-for-scene-sammenligning og detaljer pr. enhed findes i [evalueringsrapport](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Kerneegenskaber

- Enkelkernet-scheduling: 56 bytes bias-baseret task-header, 2 KB fast ready-ringe med invasiv overflow-liste, 4 KB bitmap-baseret hierarkisk tidshjul, enkeltkernet resident hukommelse under 64 KB, nul atomare instruktioner i den varme sti.
- Elastisk tilbagevinning af fysiske sider: En slot-tabel baseret på to-lags bitmaps for 4 KB-mikrosider og den diskriminantfri `PagedGenSlab` forebygger fejlagtige treffere via en monoton generationsnedre grænse; en fem-trins sideudjusteret bufferpool returnerer fysisk hukommelse automatisk baseret på glidende vandstand. Kombineret med det uafhængige crate `hio_idle` bruger 20.000 inaktive TCP-tilslutninger på Linux kun 15 bytes heap pr. tilslutning (311,2 KiB samlet heap-hukommelse; se [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) og [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Native tværplatformsdrev: Linux bruger som standard `io_uring` på moderne kernel (5.1+) med bevaret kernel-offload og går automatisk tilbage til `epoll` på ældre kernel eller i begrænsede containere. Backend kan angives via `RuntimeBuilder::backend` / `Backend` eller `HIO_LINUX_BACKEND`, og den faktiske backend kan slås op via `Runtime::backend()`; macOS tilpasser servicegrad for performance-/effektivitetskernel og eventbytehints; Windows integrerer nulbytes-sondering og trådløse I/O-ringe. Hver platform kompileres isoleret i separate pakker.
- Platformtilpasset optimering: Ved bygtid detekteres lavt strømforbrug, cgroup CPU-kvota og NUMA-lokale noder, hvorefter afbrydtsvent anvendes, kernel-polling-tråde undgås, og ringekøer allokeres på den lokale node; blokerende tråde nedgraderes pr. platform (macOS baggrundsservicegrad, Windows EcoQoS, Linux begrænsning til energieffektive kernetil). `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` og `HIO_NO_NUMA_LOCAL` kan bruges til at overskrive.
- Ortogonale evneskær: netværksfundament, strømmende transport, datagrammer, lokale domænesockets, fil-I/O, DNS-opsløsning, krypteret transport og HTTP-anmodninger er gensidigt løsrevet; funktioner aktiveres efter behov, uaktiverede moduler med nul kompilieringsomkostning.
- Ren ejendomsudlejning: hele stacken baseret på ejendomsudlejning og forvaltede nul-kopi-vinduer; krypterede strømme bruger dobbeltbufferfri in-platse kryptering/afkryptering med kernetoffload-støtte; anmodningsmotoren bruger inline site-nøgler og ord-bredde vektor-scan.

## Lagdelt pakkestruktur

Projektet omfatter 33 workspace-medlemmer: 30 kerne-crates fordelt på syv grupper – kontrakt, fundament, POSIX-basis, backend, planlægning, domæne og facade – samt tværruntime-evalueringssuiten `hio_bench`, det uafhængige inaktive-hukommelses-sammenligningsbenchmark `hio_bench_mem` og Ctrl+C-tilpasningspakken `hio_ctrl_c`.

1. Kontraktlag: `hio_trait` (bufferdekonstruktionsprotokol, hardwaretopologi, inter-core-ophed og ortogonale drevtræk).
2. Grundlaglag: `hio_slab` (intrusiv kædelist og mikroside-slåetabel), `hio_buf` (råmarkørdekonstruktion, ikke-atomære slice-buffer, femtrins hukommelsespulje og generelle stream-kombinatorer), `hio_queue` (procesmellemliggende spirløse delte hukommelserringe, sekvenslåsbaseret slåetabel og adressebaseret vent-synkronisering).
3. POSIX-bundlag: `hio_posix` (POSIX-inkapsling delagt af Linux- og macOS-backends), `hio_linux_sys` (systemprimitiver delagt af de to Linux-eventloop), `hio_fsblock` (blokerende filmotor, genererer fildriver-videresendelse via `fs_driver_impl!`), `hio_reactor` (ready-motor delagt af de to POSIX-eventloop, genererer sokkeldriver-videresendelse via `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` og `uds_driver_impl!`).
4. Backend-lag: `hio_uring` (direkte tilkobling til `io_uring`-ringe uden inkapsling; multi-shot-ventere deler `multishot`-tilstandsmaskinen), `hio_linux` (automatisk tilpasning mellem `io_uring` og `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, ren minne-baseret deterministisk chaos-testbackend `hio_mock` og bare-metal-baseret backend `hio_bare`. Sokkel- og fildriverne i `hio_epoll` og `hio_mac` genereres af bundlagets makroer; der opretholdes kun eventloop, offentlige håndtag og platformsspecifikke systemkald.
5. Schedulerlag: `hio_exec` (enkeltkernel eventsløkke og lazy-start blokerende pulje), `hio_sync` (stackinline nul-hed-allokeringssynkroniseringsprimitiver), `hio_mesh` (på-efterførsel lazy-allokeret inter-core kanalgrid), `hio_chan` (blokerende og asynkron spirløse kanaler).
6. Domænelag: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` og `hio_req`.
7. Facadelag: `hio_macro` (ren standardbibliotek, nul afhængigheder, procedure-macro) og det øverste statiske sammensætningsfacade `hio` (både pakkenavn og biblioteknavn er `hio`; interne optimerings- og wiring-symboler lukkes med `#[doc(hidden)]`, og `idle-poll`-feature bevares kun i dette facadelag).
8. Adapterlag: `hio_ctrl_c` (en `Ctrl+C`-polling-latch oven på facaden, der afhænger af `hio`s `signal`-feature).
9. Evalueringssuit: `hio_bench` (tværruntime ydelsesbenchmark) og `hio_bench_mem` (isoleret proces inaktive tilslutninger hukommelsesbevis).

## Brug og grænseflader

Opgaveopdeling og arkitekturudvikling – se [issue](https://atomgit.com/net3/hio/tree/main/issue). Facadepakken har pakkenavnet `hio` og biblioteksnavnet `hio`.

Facaden aktiverer som standard kun `macro`; det nedenstående enkeltkernet-eksempel kræver aktivering af `req`-egenskab (medbringer implicit `tcp`, `dns`, `tls`, `fs`), mens flerkernet-eksemplet kræver aktivering af `tcp`.

Eksempel på minimal enkeltkernet kørsel:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Opret klient og send HTTPS-anmodning, læs hele responskroppen
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Ny API-endepunkt

Facaden i `hio::tcp` har fået nye bekvemmelighedsfunktioner baseret på den nuværende kerne, så du slipper for manuelt at oprette `NetCore`:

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

- `listen` / `listen_reused`: Binder lytteadresse på den nuværende runtime-kerne; den sidstnævnte aktiverer adressegenbrug.
- `connect`: Forbinder til en numerisk adresse.
- `connect_host`: Direkte forbindelse til IP-litteral; domænenavne opløses med skiftende A/AAAA-rækkefølge, og der konkurreres med forskudt start pr. adresse – en defekt recordtype eller død adresse koster kun en brøkdel af et RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: Henter den trådlokkale resolver på den nuværende kerne.

Buffere og filer får to nye interfaces:

- `hio::buf::ReadRentExt::append(buf)`: Læser direkte ind i `Vec`'s resterende kapacitet og forlænger længden; ved nul ledig kapacitet returneres `Ok(0)` uden midlertidig allokering.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: Positioned skrivning skifter til delt modtager; bagenden commit'er ved eksplicit offset, og skriver i flere disjunkte intervaller kan køre parallelt.

`Ctrl+C` / `SIGTERM`-polling: se den uafhængige crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

Eksempel på multicore symmetrisk lytning (nul tværkerne-kø-omkostning):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Bind og genbrug lytteadresse
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Modtag i forvalgt vindue, skriv derefter tilbage uændret med nul-kopiering
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
