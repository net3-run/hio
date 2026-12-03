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

Synkroniseringsprimitiver (×6,6), domännamnslösning (×4,4), timer (×3,8), signal (×3) och uppgiftsskapande (×2,6) ligger före, kanaler, nätverk och begärandeklienter har nått baslinjen (×1), medan enbart slotstabell (×0,7) fortfarande ligger efter. Förbättringspunkterna är dokumenterade i [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategoriserad översikt, jämförelse per scenario och detaljer per maskin finns i [utvärderingsrapporten](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Kernfunktioner

- Enkelkärnsskedulering: 56 byte uppgiftsheader med offsetträkning, 2 KB fast beredtringsring med invasiv överloppslinkedlist, 4 KB bitmappad hierarkisk tidsring, permanent minnesfotavtryck under 64 KB per kärna, noll atomära instruktioner i den varma sökvägen.
- Elastisk återvinnelse av fysiska minnssidor: bitmappslotsar i två lager för 4 KB mikrosidor, kombinerat med `PagedGenSlab` med noll-diskriminant och monoton generationsundregräns för att förhindra falska träffar; femstegs sidanpassad buffertpool lämnar automatiskt tillbaka fysiskt minne enligt glidande trösklar; i kombination med den separata crate:en `hio_idle`, upptar 20 000 inaktiva TCP-anslutningar på Linux endast 15 byte heap per anslutning (311,2 KiB totalt heapminne, se [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) och [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Inbyggda drivrutiner för alla plattformar: Linux använder som standard `io_uring` på moderna kärnor (5.1+) och behåller avlastning till kärnan, med automatisk återgång till `epoll` på äldre kärnor eller i begränsade containrar. Backend kan anges med `RuntimeBuilder::backend` / `Backend` eller `HIO_LINUX_BACKEND`, och den faktiska backenden kan hämtas via `Runtime::backend()`; macOS anpassar tjänsteklasser för prestanda- och effektivitetskärnor samt byteindikationer för händelser; Windows kombinerar nollbyteskontroller av aktivitet med en I/O-ring utan trådar. Varje plattform paketeras separat och kompileras isolerat.
- Plattformsanpassad optimering: Vid bygget identifieras lågeffektläge, cgroup-CPU-kvoter och lokala NUMA-noder. Systemet växlar då automatiskt till avbrottsbaserad väntan, undviker pollingtrådar i kärnan och allokerar ringköer på den lokala noden. Blockerande trådar nedprioriteras plattformsspecifikt (tjänsteklass för bakgrund på macOS, EcoQoS på Windows och begränsning till en uppsättning effektivitetskärnor på Linux). Detta kan åsidosättas med `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` och `HIO_NO_NUMA_LOCAL`.
- Ortogonala förmågeskivor: nätverksgrund, strömtransport, data gram, lokala domänfällor, fil I/O, domännamnuppslagning, krypterad transport och HTTP-anrop är fullständigt avkople från varandra, funktioner aktiveras efter behov, ej aktiverade moduler har noll kompilationskostnad.
- Ren äganderelag: hela stacken bygger på äganderelag och hanterad fönster null-kopieringsmodell, krypterade strömar använder dubbelbuffertfri platskrypto med stöd för kärnofflast, anropsmotorn använder inline stäcken och ordbreddsvikteradevektorskanning.

## Lagrat paketstruktur

Projektet innehåller 33 arbetsytamedlemmar: 30 kärncrates fördelade över sju grupper – kontrakt, bas, POSIX-grund, backend, schemaläggning, domän och fasad – samt tvär-runtime utvärderingssviten `hio_bench`, den fristående inaktivtminnesjämförelsebenchmarker `hio_bench_mem` och Ctrl+C-adaptpaketet `hio_ctrl_c`.

1. Kontraktlagret: `hio_trait` (protokoll för buffertuppdelning, hårdvarutopologi, väckning mellan kärnor och ortogonala traits för drivrutiner).
2. Baslagret: `hio_slab` (intrusiva länkade listor och slottabeller för mikrosidor), `hio_buf` (uppdelning via råa pekare, icke-atomiska slice-buffertar, minnespooler i fem nivåer och generiska strömkombinatorer), `hio_queue` (låsfria ringar i delat minne mellan processer, slottabeller med sekvenslås och synkronisering via adressväntan).
3. POSIX-grundlagret: `hio_posix` (POSIX-inkapsling som delas av Linux- och macOS-backend:arna), `hio_linux_sys` (systemprimitiver som delas av de två Linux-händelseslingorna), `hio_fsblock` (den blockerande filmotorn, som använder `fs_driver_impl!` för att generera vidarebefordringskod för fildrivrutinen) och `hio_reactor` (beredskapsmotorn som delas av de två POSIX-händelseslingorna och som använder `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` och `uds_driver_impl!` för att generera vidarebefordringskod för socketdrivrutiner).
4. Backend-lagret: `hio_uring` (direkt åtkomst till `io_uring`-ringen utan wrapperskikt, med multishot-väntare som delar tillståndsmaskinen `multishot`), `hio_linux` (automatisk anpassning till `io_uring` och `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend:en `hio_mock` för deterministiska kaostester helt i minnet samt bare-metal-backend:en `hio_bare`. Socket- och fildrivrutinerna i `hio_epoll` och `hio_mac` genereras av makron i grundlagret; endast händelseslingorna, de publika handtagen och plattformens systemanrop behålls.
5. Schemaläggningslagret: `hio_exec` (enkärnig händelseloop och pool för blockerande arbete med lat start), `hio_sync` (synkroniseringsprimitiver som lagras inline på stacken utan heap-allokeringar), `hio_mesh` (kanalnät mellan kärnor med lat allokering vid behov), `hio_chan` (låsfria blockerande och asynkrona kanaler).
6. Domänlager: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` och `hio_req`.
7. Fasadlager: `hio_macro` (ren standardbibliotek, nollberoende processmakro) och toppskaps statiska kombinationsfasad `hio` (både paket- och biblioteksnamn är `hio`, interna ställnings- och kopplingssymboler inlåsta med `#[doc(hidden)]`, `idle-poll`-funktionen finns endast i detta fasadlager).
8. Adaptationslager: `hio_ctrl_c` (en `Ctrl+C`-pollningslatch ovanpå fasaden, beroende på `hio`s `signal`-funktion).
9. Utvärderingssvit: `hio_bench` (tvär-runtime prestandabenchmark) och `hio_bench_mem` (isolerad process – bevis för inaktiva anslutningars minne).

## Användning och gränssnitt

Uppdelning av uppgifter och arkitekturutveckling – se [issue](https://atomgit.com/net3/hio/tree/main/issue). Fassadpaketets paketnamn är `hio`, och biblioteksnamnet är `hio`.

Fasaden aktiverar som standard endast `macro`; det enkärniga exemplet nedan kräver att `req`-funktionen aktiveras (vilket implicit tar med `tcp`, `dns`, `tls` och `fs`), medan det flerkärniga exemplet kräver att `tcp` aktiveras.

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

### Nytt gränssnitt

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
- `connect_host`: direkt anslutning till IP-literaler; domännamn löses upp med växelvis A/AAAA-uppslagning och hedgad tävling med förskjutna start för varje adress – en felaktig familj eller död adress kostar bara en bråkdel av ett RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: hämtar den trädlokala resolvern för den aktuella kärnan.

Två nya gränssnitt på buffert- och filsidan:

- `hio::buf::ReadRentExt::append(buf)`: läser direkt in i `Vec`-ens återstående kapacitet och utökar dess längd; returnerar `Ok(0)` när återstående kapacitet är noll, utan mellanliggande allokering.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: positionella skrifter ändras till en delad mottagare; backenden skickar in med explicit offset, och skrifter till flera disjunkta intervall kan vara i flyg samtidigt.

Pollning av `Ctrl+C` / `SIGTERM` – se separat crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

Symmetrisk flerkärns lyssnande-exempel (noll tvärkärns kö-kostnad):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Bind och återanvänd lyssningsadressen
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Ta emot via ett hanterat fönster och skriv sedan tillbaka innehållet oförändrat med nollkopiering
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
