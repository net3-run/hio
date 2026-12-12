# hio

Plattformuavhengig, lågminne asynkron kjern med éin tråd per kjerne, designa for lagermotorar og flerbanes nettverkstransport.

Kvar køyrkjerne køyrer eigen hendingssyklus og minnepulje uavhengig av dei andre. Varmeparadene er frie for atomære operasjonar og låsekonfliktar, og fritt fysisk minne vert automatisk gjeve attende til operativsystemet når konkurrensespisset er over.

## Ytningsovn

11 sanne maskinar, natively kompilerast, samanlikna på same maskin med `tokio`, `smol`, `compio`, `monoio` og ulike kanalar, køar og bytebuffer-bibliotek, dekkjer Linux (x86_64, aarch64), macOS og Windows, med i alt 103 samanliknbare scenarier. Det geometriske gjennomsnittet for alle scenarier er ×1.4 (større enn 1 tyder at hio er raskare):

| Plattform | Antal maskinar | Geometrisk gjennomsnittleg akselerasjon |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Synkroniseringsprimitivar (×6,6), domenemaneoppløysing (×4,4), tidamarar (×3,8), signal (×3) og oppgåvetilivering (×2,6) ligg i forkant, kanalar, nettverk og etterspørsjasklient har innhenta basenivået (×1), berre sløytetabellen (×0,7) ligg etter. Forbetringar er registrerte i [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategoriwis samandrag, skule-for-skule samanlending og detaljar pr. maskin finnast i [testrapport](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Kjerneegenskapar

- Ein-kjernescheduling: 56-byte bias-teljing i oppgåvehode, 2 KB fastt beredskapsring med invasiv overflyttlenkeliste, 4 KB hierarkisk tidshjul med bitmap, fastt minne per kjerne under 64 KB, ingen atomære kommandoar på den varme bana.
- Elastisk gjenvinning av fysiske sider: 4 KB-mikrosider med tolags bitmottsløytetabell i samspel med nulldiskriminator `PagedGenSlab` og monotone generasjonstak for å hindre feiltreffar, fem stegar sidejusterte bufferpular som automatisk gjev attende fysisk minne etter skreiande vattnivå; saman med `idle`-modulen i `hio_tcp` krev 20 000 inaktive TCP-tilkoplingar på Linux berre 15 byte heap per tilkopling (311,2 KiB total heap, sjå [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) og [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Innbygde fullplattformsdtrar: Linux brukar som standard `io_uring` på moderne kjernar (5.1+) med bevart kjerneavlasting, fell automatisk tilbake til `epoll` på eldre kjernar eller avgrensa kontainerar; kan angis med `RuntimeBuilder::backend` / `Backend` eller `HIO_LINUX_BACKEND`, og den faktiske backend kan holtast med `Runtime::backend()`; macOS tilpassar tenenivå for store/små kjarnar og hendingbytes-hint; Windows smeltar saman nullbytes-livssjekk og trådlause inndata- og utdataringar. Kvart plattform pakkar eigen modul med isolert kompilering.
- Plattformadaptiv justering: Ved bygging detekterer lågstrømsmodus, cgroup-CPU-kvote og NUMA-lokal node; byttar automatisk over til bruddventing, unngår kjernepollingstrådar og allokerer ringkjø på lokal node; blokkerande trådar nedgraderast etter plattform (macOS bakgrunns-tenenivå, Windows EcoQoS, Linux avgrensa til energieffektive kjarnar), kan overstyrast med `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonale evneskive: nettverksgrunnlegg, strømsending, datagram, lokale domenetoppleggingar, fillesing og -skriving, domenenaamnauklaring, kryptert sending og hypertekstforespur er alle avkopla frå kvarandre. Aktivér funksjonar etter behov, uaktiverte modular gir null kompileringskostnad.
- Rent eigedomslei: heile stakken bygger på eigedomslei og vertskapsvindu nullkopieringsmodell, krypterte strømar brukar bufferlaus på-staden kryptering og dekryptering med støtte for kjernefrålading, forespursmotoren bruker inline stasjonsnøklar og ordbreidd vektorskanning.

## Lagdelt pakkstruktur

Arbeidsrommet er lagdelt etter avhengigheitsretning: kontrakt, grunnplattform, POSIX-grunnlag, backend, skedulering, fagområde og protokoll, applikasjonar, fasade, samt testutstyr som spenner over fleire køyringsmiljø. Kvart lag er berre avhengig av lag under seg, og enkeltmedlem kan publiserast uavhengig.

1. Kontraktlaget: `hio_trait` (bufferoppdelingsprotokoll, hardvarettopologi, tverrkjerne vekking og ortogonale drivartrekk).
2. Grunnlagslaget: `hio_slab` (invasive lenkelister og mikrosideslottstabellar), `hio_buf` (råpeikargjenverdling, ikkje-atomære slice-buffar, femnivå minnepool og generiske straumkompositorar), `hio_queue` (tverr-prosess låslause delte minneringar, sekvenslåsslottstabellar og adresseventingssynkronisering).
3. POSIX-grunnlag: `hio_posix` (POSIX-omslagg som delast mellom Linux- og macOS-bakende), `hio_linux_sys` (systemprimitive som delast mellom dei to Linux-hendingssykla), `hio_fsblock` (blokkerande filmotor, som med `fs_driver_impl!` genererar fildriverframoverføring), `hio_reactor` (beredskapsmotor som delast mellom dei to POSIX-hendingssykla, som med `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` og `uds_driver_impl!` genererar sokkeldriverframoverføring).
4. Bakendelag: `hio_uring` (noll-omslagg direkte til `io_uring`-ring, flerskot-ventarar deler `multishot`-tilstandsmaskin), `hio_linux` (auto-tilpassing mellom `io_uring` og `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, rein minnebasert deterministisk kaos-testbakende `hio_mock` og nakenmaskin-bakende `hio_bare`. Sokkel- og fildrivarar i `hio_epoll` og `hio_mac` genererast av makkar i grunnlaget; berre hendingssykla, opne handtak og plattform-systemkall er bevarte.
5. Planleggjingslaget: `hio_exec` (enkjernes hendingsyklus og lat-start blokkerande pulle), `hio_sync` (stakk-inlinerte null-happallokering-synkroniseringsprimitivar), `hio_mesh` (etter-behov lat-allokerande tverrkjernes kanalnett), `hio_chan` (blokkerande og asynkrone låslause kanalar).
6. Domene- og protokollag: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` og `hio_req`, samt `hio_http_base` som er felles for klientar og tenarar (felt-syntaks felles for HTTP/1.1, HTTP/2 og HTTP/3, Huffman og prefiksheiltal), `hio_h2` (HPACK, rammekoding og -dekoding etter RFC 9113 og éinkjerne-generasjons-broadcastsluse) og `hio_http1` (SIMD-skaning av kontrollbyte, token-tabell etter RFC 9110, oppdeling av feltrekkjar, førehandslesevindauge og chunked-dekoding).
7. Applikasjonslag: `hio_srv` (HTTP/1.1-, HTTP/2- og HTTP/3-tenar), `hio_srv_mw` (generiske HTTP-mellomprogram: trygg klient-IP, CORS, etterspørselstoringsgrense og etterspørselstid), `hio_restart` (nullavbrot-lyttarhending og eBPF-omdirigering), `hio_quic` (QUIC-overføring), `hio_quic_dcid` (QUIC-måltilkopplings-ID-layout, delebar mellom brukarmodusstack og eBPF-omstartsrute), `hio_h3` (HTTP/3 og QPACK), `hio_api_core` (enkelkjern-icode-RPC-kjerne), `hio_api_cookie` (enhets-Cookie-mellomprogram og uttrekkjar), `hio_api_captcha` (captcha-omprøvingarbevis-uttrekkjar), `hio_api_gen` (null-makro-API-skaning og kodeoppskaping), `hio_cert` (enkelkjern dynamisk sertifikatbuffer) og `hio_cert_trait` (sertifikatlastekontrakt).
8. Fasadeg: `hio_macro` (rein standardbibliotek-utgangskjerne, nullavhengigheits prosessmakro) og toppnivå statisk montasjefasade `hio` (pakk- og biblioteknamn er begge `hio`, indre justerings- og koblingssymbol er innslukne med `#[doc(hidden)]`).
9. Evalueringssuite: `hio_bench` (kross-runtime ytseingsreferanse) og `hio_bench_mem` (minnenedvising for idle tilkoplingar i isolert prosess).

## Bruk og grensesnitt

Sjå oppgåvesplitting og arkitekturutvikling i [issue](https://atomgit.com/net3/hio/tree/main/issue). Fasadepakkens pakkenamn er `hio`, biblioteksnamnet er `hio`.

Fasaden aktiverer i utgangspunktet `macro`, `epoll` og `uring`; enkeltkjern-eksempela nedanfor krev at `req`-egenkapet er slått på (medfører implisitt `tcp`, `dns`, `tls` og `fs`), fleirkjern-eksempela krev at `tcp` er slått på.

Grensesnittet gjev òg tilgang til `hio::slab` (generell splassertabell), `hio::http` (trådformat-syntaks og koding/dekoding) og `hio::mock` (deterministisk test-backend). Protokollimplementasjonar og testar kan nyttast direkte utan direkte tilkopling til nedre pakkjer.

Minimalt enkeltkjernedøme for kjøring:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Opprett klient og send HTTPS-etterspurnad, les heile responslegemet
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Praktiske grensesnitt

Fasaden `hio::tcp` har fått nye handige funksjonar baserte på den gjeldande kjernen, som fjernar behovet for manuell oppretting av `NetCore`:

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

- `listen` / `listen_reused`: Binder lytteadresse i den gjeldande kjørnetidskjernen, der sistnemnde opnar adressegjenbruk.
- `connect`: Koplar til ein numerisk adresse.
- `connect_host` (krev `dns`-egenkap): IP-literal tilkopplar direkte; domenenamn blir oppløyste med skiftevis A/AAAA og kvar adresse får forskyve konkurranse, ein dårleg adressefamilie eller daud adresse kostar berre ein liten brøkdel av ein RTT.
- `hio::current_resolver` / `hio::try_current_resolver`: Hentar trådbunden løyser for gjeldande kjerne.

Praktiske grensesnitt for buffer og filar:

- `hio::buf::ReadRentExt::append(buf)`: Les direkte inn i gjenvæande kapasitet i `Vec` og utvidar lengda; gir `Ok(0)` når gjenvæande kapasitet er null, utan mellomallokering.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: Posisjonsskriving endra til delt mottakar; backenden sender med eksplicit forskyning, slik at skriving til fleire ikkje-overlappande intervall kan vere i gang samstundes.

Symmetrisk fleirkjernelyttedøme (null tverrkjekerøskostnad):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Binde og gjenbruke lytteadresse
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Motta i forvalta vindauge og skriv deretter uendra attende (write zero-copy adaptivt etter laststorleik)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
