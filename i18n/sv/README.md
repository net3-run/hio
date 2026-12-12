# hio

Crossplattform, per-core single-threaded, low-memory asynchronous runtime, designat för lagringsmotorer och multipath-nätverkstransport.

Varje exekveringskärna kör ett eget privat evenemangscykelsked och minnespool, eliminerar atomära operationer och låskonkurrens på het sökväg samt återför automatiskt inaktive fysiskt minne till operativsystemet när högkonkurrensflöden avtar.

## Prestandaevaluerings

Natív kompilerat på 11 fysiska enheter och jämfört med `tokio`, `smol`, `compio`, `monoio` samt olika kanal-, kö- och bytebuffertbibliotek på samma maskin, med täckning av Linux (x86_64, aarch64), macOS och Windows – totalt 103 jämförbara scenarion. Fartfaktorns geometriska snitt över alla scenarion är ×1,4 (större än 1 anger att hio är snabbare):

| Plattform | Antal värddatorer | Geometriskt medelvärde av speedup |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Synkroniseringsprimitiver (×6,6), domänupplösning (×4,4), timrar (×3,8), signaler (×3) och uppdragsderiv (×2,6) leder, medan kanaler, nätverk och klienter har uppnått baslinjen (×1); endast slottabellen (×0,7) är fortfarande efter. Förbättringar dokumenteras i [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategoriserad sammanfattning, scen-för-scen-jämförelser och detaljer per maskin finns i [testrapporten](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Kernfunktioner

- Enkelkärnsskedulering: 56 byte uppgiftsheader med offsetträkning, 2 KB fast beredtringsring med invasiv överloppslinkedlist, 4 KB bitmappad hierarkisk tidsring, permanent minnesfotavtryck under 64 KB per kärna, noll atomära instruktioner i den varma sökvägen.
- Elastisk återhämtning av fysiska sidor: slottabell med dubbla bitmap-nivåer för 4 KB-mikrosidor samt noll-diskriminatorer i `PagedGenSlab`, kombinerad med monotont stigande generationsundre gräns för att förhindra felträffar; buffertpool med fem sidjusteringsnivåer återger fysiskt minne automatiskt utifrån glidande vattennivåer; i kombination med `idle`-modulen i `hio_tcp` kräver 20 000 inaktiva TCP-anslutningar på Linux endast 15 byte heap per anslutning (311,2 KiB total heapminne, se [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) och [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Inbyggda drivrutiner för alla plattformar: Linux använder som standard `io_uring` på moderna kärnor (5.1+) och behåller avlastning till kärnan, med automatisk återgång till `epoll` på äldre kärnor eller i begränsade containrar. Backend kan anges med `RuntimeBuilder::backend` / `Backend` eller `HIO_LINUX_BACKEND`, och den faktiska backenden kan hämtas via `Runtime::backend()`; macOS anpassar tjänsteklasser för prestanda- och effektivitetskärnor samt byteindikationer för händelser; Windows kombinerar nollbyteskontroller av aktivitet med en I/O-ring utan trådar. Varje plattform paketeras separat och kompileras isolerat.
- Plattformsanpassad optimering: Vid bygget identifieras lågeffektläge, cgroup-CPU-kvoter och lokala NUMA-noder. Systemet växlar då automatiskt till avbrottsbaserad väntan, undviker pollingtrådar i kärnan och allokerar ringköer på den lokala noden. Blockerande trådar nedprioriteras plattformsspecifikt (tjänsteklass för bakgrund på macOS, EcoQoS på Windows och begränsning till en uppsättning effektivitetskärnor på Linux). Detta kan åsidosättas med `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` och `HIO_NO_NUMA_LOCAL`.
- Ortogonala förmågeskivor: nätverksgrund, strömtransport, data gram, lokala domänfällor, fil I/O, domännamnuppslagning, krypterad transport och HTTP-anrop är fullständigt avkople från varandra, funktioner aktiveras efter behov, ej aktiverade moduler har noll kompilationskostnad.
- Ren äganderelag: hela stacken bygger på äganderelag och hanterad fönster null-kopieringsmodell, krypterade strömar använder dubbelbuffertfri platskrypto med stöd för kärnofflast, anropsmotorn använder inline stäcken och ordbreddsvikteradevektorskanning.

## Lagrat paketstruktur

Arbetsområdet är uppdelat i lager enligt beroenderiktning: kontrakt, grund, POSIX-bas, backend, schemaläggning, domän och protokoll, applikationer, fasad, utöver en tvärgående evalueringssviten för runtime. Varje lager beror enbart på lagret under, och medlemmar kan släppas oberoende.

1. Kontraktlagret: `hio_trait` (protokoll för buffertuppdelning, hårdvarutopologi, väckning mellan kärnor och ortogonala traits för drivrutiner).
2. Baslagret: `hio_slab` (intrusiva länkade listor och slottabeller för mikrosidor), `hio_buf` (uppdelning via råa pekare, icke-atomiska slice-buffertar, minnespooler i fem nivåer och generiska strömkombinatorer), `hio_queue` (låsfria ringar i delat minne mellan processer, slottabeller med sekvenslås och synkronisering via adressväntan).
3. POSIX-grundlagret: `hio_posix` (POSIX-inkapsling som delas av Linux- och macOS-backend:arna), `hio_linux_sys` (systemprimitiver som delas av de två Linux-händelseslingorna), `hio_fsblock` (den blockerande filmotorn, som använder `fs_driver_impl!` för att generera vidarebefordringskod för fildrivrutinen) och `hio_reactor` (beredskapsmotorn som delas av de två POSIX-händelseslingorna och som använder `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` och `uds_driver_impl!` för att generera vidarebefordringskod för socketdrivrutiner).
4. Backend-lagret: `hio_uring` (direkt åtkomst till `io_uring`-ringen utan wrapperskikt, med multishot-väntare som delar tillståndsmaskinen `multishot`), `hio_linux` (automatisk anpassning till `io_uring` och `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend:en `hio_mock` för deterministiska kaostester helt i minnet samt bare-metal-backend:en `hio_bare`. Socket- och fildrivrutinerna i `hio_epoll` och `hio_mac` genereras av makron i grundlagret; endast händelseslingorna, de publika handtagen och plattformens systemanrop behålls.
5. Schemaläggningslagret: `hio_exec` (enkärnig händelseloop och pool för blockerande arbete med lat start), `hio_sync` (synkroniseringsprimitiver som lagras inline på stacken utan heap-allokeringar), `hio_mesh` (kanalnät mellan kärnor med lat allokering vid behov), `hio_chan` (låsfria blockerande och asynkrona kanaler).
6. Domän- och protokollskikt: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` och `hio_req`, samt `hio_http_base` (fältsyntax gemensam för HTTP/1.1, HTTP/2 och HTTP/3, Huffman-kodning och prefixheltal) som delas mellan klient och server, `hio_h2` (HPACK, ramkodning och -avkodning enligt RFC 9113 samt single-core generation-broadcast-grind) och `hio_http1` (SIMD-scanning av kontrollbytes, RFC 9110 token-tabell, uppdelning av fältrender, förhandsläsningsfönster och chunked-avkodning).
7. Applikationslager: `hio_srv` (HTTP/1.1-, HTTP/2- och HTTP/3-servrar), `hio_srv_mw` (allmänna HTTP-mellanskikt: betrodd klient-IP, CORS, begärningsstorleksbegränsning och begärningstid), `hio_restart` (nollbrytande lyssnareövertagande och eBPF-begärningsfördelning), `hio_quic` (QUIC-transport), `hio_quic_dcid` (QUIC-målanslutnings-ID-layout, delad mellan användarlägesstacken och eBPF-omstartsrutning), `hio_h3` (HTTP/3 och QPACK), `hio_api_core` (enkärnig icode-RPC-kärna), `hio_api_cookie` (enhetscookie-mellanskikt och -extraherare), `hio_api_captcha` (verifieringskods-retrykredentialextraherare), `hio_api_gen` (makrolös API-skanning och kodgenerering), `hio_cert` (enkärnig dynamisk certifikatcache) och `hio_cert_trait` (certifikatinläsningskontrakt).
8. Fasadlager: `hio_macro` (procedurmakror med ren standardbibliotek och nollberoenden) och fasaden `hio` på högst nivå (statiskt sammansatt; paketnamn och biblioteknamn är båda `hio`, interna justerings- och kopplingssymboler inneslutna med `#[doc(hidden)]`).
9. Utvärderingssvit: `hio_bench` (tvär-runtime prestandabenchmark) och `hio_bench_mem` (isolerad process – bevis för inaktiva anslutningars minne).

## Användning och gränssnitt

Uppdelning av uppgifter och arkitekturutveckling – se [issue](https://atomgit.com/net3/hio/tree/main/issue). Fassadpaketets paketnamn är `hio`, och biblioteksnamnet är `hio`.

Fasaden aktiverar som standard `macro`, `epoll` och `uring`; exemplen nedan med en kärna kräver att `req`-egenskapen är aktiverad (vilket implicit medför `tcp`, `dns`, `tls`, `fs`), och exempel med flera kärnor kräver `tcp`.

Facaden publicerar även `hio::slab` (generell slot-tabell), `hio::http` (wireformatets syntax och kodning/avkodning) samt `hio::mock` (deterministisk testbackend). Protokollimplementeringar och tester kan återanvändas direkt utan att ansluta till underliggande paket.

Minimalt enkärnsexekveringsexempel:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Skapa en klient, skicka en HTTPS-begäran och läs hela svarskroppen
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Bekväma gränssnitt

Fasaden `hio::tcp` har nya konveniensfunktioner baserade på den aktuella kärnan, så att man slipper manuellt skapa `NetCore`:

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

- `listen` / `listen_reused`: binder en lyssningsadress på den aktuella runtimekärnan; den senare aktiverar adressåteranvändning.
- `connect`: ansluter till en numerisk adress.
- `connect_host` (kräver `dns`-egenskap): IP-literaler ansluts direkt; domäner upplöses med A/AAAA växelvis och varje adress tävlar med stegvis förskjutning. Felfamilj eller död adress kostar bara en bråkdel av ett RTT.
- `hio::current_resolver` / `hio::try_current_resolver`: hämtar den trådlokala upplösaren för aktuell kärna.

Bekväma gränssnitt för buffert- och filsidan:

- `hio::buf::ReadRentExt::append(buf)`: läser direkt in i `Vec`-ens återstående kapacitet och utökar dess längd; returnerar `Ok(0)` när återstående kapacitet är noll, utan mellanliggande allokering.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: positionella skrifter ändras till en delad mottagare; backenden skickar in med explicit offset, och skrifter till flera disjunkta intervall kan vara i flyg samtidigt.

Symmetrisk flerkärns lyssnande-exempel (noll tvärkärns kö-kostnad):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Bind och återanvänd lyssningsadressen
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Mottag i hanterat fönster, skriv sedan tillbaka oförändrad (`write` använder adaptiv nollkoppling efter laststorlek)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
