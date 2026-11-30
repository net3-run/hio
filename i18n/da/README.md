# hio

Tværplatforms asynkron runtime, enkelttrådet pr. kerne med lavt mindeforbrug, designet til lagermotorer og multipath-netværkstransport.

Hver eksekveringskerne kører uafhængigt en privat begivenhedsløkke og mindepulje; varmstien eliminerer atomare operationer og låsekonkurrence, og inaktive fysiske sider returneres automatisk til operativsystemet, når højkonkurrencespitserne aftager.

## Kerneegenskaber

- Enkelkernet-scheduling: 56 bytes bias-baseret task-header, 2 KB fast ready-ringe med invasiv overflow-liste, 4 KB bitmap-baseret hierarkisk tidshjul, enkeltkernet resident hukommelse under 64 KB, nul atomare instruktioner i den varme sti.
- Elastisk genoptagelse af fysiske sider: 4 KB mikro-siders to-lags bitmønster-slottetabel med monotone generations-undretningsgrænse mod falske treffere; fem-trins sidejusterede bufferpuljer returnerer automatisk fysisk minde ved glidende vandstand; 100.000 inaktive forbindelser bruger under 13 MB brugerminde.
- Native tværplatformsdrev: Linux bruger som standard `io_uring` på moderne kernel (5.1+) med bevaret kernel-offload og går automatisk tilbage til `epoll` på ældre kernel eller i begrænsede containere. Backend kan angives via `RuntimeBuilder::backend` / `Backend` eller `HIO_LINUX_BACKEND`, og den faktiske backend kan slås op via `Runtime::backend()`; macOS tilpasser servicegrad for performance-/effektivitetskernel og eventbytehints; Windows integrerer nulbytes-sondering og trådløse I/O-ringe. Hver platform kompileres isoleret i separate pakker.
- Platformtilpasset optimering: Ved bygtid detekteres lavt strømforbrug, cgroup CPU-kvota og NUMA-lokale noder, hvorefter afbrydtsvent anvendes, kernel-polling-tråde undgås, og ringekøer allokeres på den lokale node; blokerende tråde nedgraderes pr. platform (macOS baggrundsservicegrad, Windows EcoQoS, Linux begrænsning til energieffektive kernetil). `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` og `HIO_NO_NUMA_LOCAL` kan bruges til at overskrive.
- Ortogonale evneskær: netværksfundament, strømmende transport, datagrammer, lokale domænesockets, fil-I/O, DNS-opsløsning, krypteret transport og HTTP-anmodninger er gensidigt løsrevet; funktioner aktiveres efter behov, uaktiverede moduler med nul kompilieringsomkostning.
- Ren ejendomsudlejning: hele stacken baseret på ejendomsudlejning og forvaltede nul-kopi-vinduer; krypterede strømme bruger dobbeltbufferfri in-platse kryptering/afkryptering med kernetoffload-støtte; anmodningsmotoren bruger inline site-nøgler og ord-bredde vektor-scan.

## Ydelsestest

Direkte sammenligning med `tokio`, `smol`, `compio`, `monoio` samt diverse channel-, queue- og bytebuffer-biblioteker på 11 rigtige maskiner, dækkende Linux (x86_64, aarch64), macOS og Windows, i alt 100 sammenlignelige scenerier.

Geometrisk gennemsnitlig accelerationsfaktor i forhold til den bedste konkurrent (værdi over 1 angiver at hio er hurtigere):

| Platform | Antal maskiner | Accelerationsfaktor |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Synkroniseringsprimitiver, DNS-resolution, signaller, timer og task-spawning leder markant; netværks-småpakke-echo og slot-tabeller ligger stadig bagud, og forskelle samt forbedringspunkter er dokumenteret i [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategoriseret oversigt, sammenligning pr. scenarie og maskinspecifikke detaljer ses i [evalueringerapport](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Lagdelt pakkestruktur

Projektet omfatter 31 workspace-medlemmer: seks lag og POSIX-baselag med i alt 30 kernecrates samt tvær-runtime evalueringssuite `hio_bench`.

1. Kontraktlag: `hio_trait` (bufferdekonstruktionsprotokol, hardwaretopologi, inter-core-ophed og ortogonale drevtræk).
2. Grundlaglag: `hio_slab` (intrusiv kædelist og mikroside-slåetabel), `hio_buf` (råmarkørdekonstruktion, ikke-atomære slice-buffer, femtrins hukommelsespulje og generelle stream-kombinatorer), `hio_queue` (procesmellemliggende spirløse delte hukommelserringe, sekvenslåsbaseret slåetabel og adressebaseret vent-synkronisering).
3. POSIX-baselag: `hio_posix` (delte POSIX-inkapsling for Linux- og macOS-backends), `hio_linux_sys` (delt systemprimitiver for de to Linux-eventsløkker), `hio_fsblock` (blokerende filmotor), `hio_reactor` (fælles redskabsmotor for de to POSIX-eventsløkke).
4. Backendlag: `hio_uring` (nulkapslering direkte til `io_uring`-ringe), `hio_linux` (automatisk tilpasning af `io_uring` og `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, ren hukommelsesbaseret deterministisk kaostest-backend `hio_mock` og naked-metal-backend `hio_bare`.
5. Schedulerlag: `hio_exec` (enkeltkernel eventsløkke og lazy-start blokerende pulje), `hio_sync` (stackinline nul-hed-allokeringssynkroniseringsprimitiver), `hio_mesh` (på-efterførsel lazy-allokeret inter-core kanalgrid), `hio_chan` (blokerende og asynkron spirløse kanaler).
6. Domænelag: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` og `hio_req`.
7. Facadelag: `hio_macro` (ren standardbibliotek nulkapacitets procemacro) og toplevel statisk samling facade `hio`.
8. Evalueringssuite: `hio_bench` (tvær-runtime referencemåling).

## Brug og grænseflader

Task-opdeling og arkitekturevolution ses i [issue](https://atomgit.com/net3/hio/tree/main/issue). Facade-pakkens pagnavn er `hio_runtime`, og bibliotekets navn er `hio`.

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
