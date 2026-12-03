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

Synkroniseringsprinsippa (×6,6), domeneparsing (×4,4), timarar (×3,8), signal (×3) og oppgåvespretting (×2,6) ligg føre, medan kanalar, nettverk og forespurningsklientar har henta inn avstanden til basenivået (×1). Berre slottetabellen (×0,7) ligg framleis bak. Forbetringspunkt er registrerte i [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategorisert oppsummering, samanlikning skanse for skanse og instansdetaljar finst i [evalueringsrapporten](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Kjerneegenskapar

- Ein-kjernescheduling: 56-byte bias-teljing i oppgåvehode, 2 KB fastt beredskapsring med invasiv overflyttlenkeliste, 4 KB hierarkisk tidshjul med bitmap, fastt minne per kjerne under 64 KB, ingen atomære kommandoar på den varme bana.
- Elastisk gjenvinning av fysiske sider: 4 KB-mikrosider med tolags bitmott-slottabell og null-diskriminant `PagedGenSlab`, i kombinasjon med monotont generasjonsnedre gren mot falske treff; femniveå sidejustert buffertank gjev automatisk attende fysisk minne ved glidande vassgrense; saman med uavhengig crate `hio_idle`, berre 20 000 idle TCP-tilkoplingar på Linux krev 15 byte haugbruk per tilkopling (311,2 KiB totalt haugminne, sjå [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) og [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Innbygde fullplattformsdtrar: Linux brukar som standard `io_uring` på moderne kjernar (5.1+) med bevart kjerneavlasting, fell automatisk tilbake til `epoll` på eldre kjernar eller avgrensa kontainerar; kan angis med `RuntimeBuilder::backend` / `Backend` eller `HIO_LINUX_BACKEND`, og den faktiske backend kan holtast med `Runtime::backend()`; macOS tilpassar tenenivå for store/små kjarnar og hendingbytes-hint; Windows smeltar saman nullbytes-livssjekk og trådlause inndata- og utdataringar. Kvart plattform pakkar eigen modul med isolert kompilering.
- Plattformadaptiv justering: Ved bygging detekterer lågstrømsmodus, cgroup-CPU-kvote og NUMA-lokal node; byttar automatisk over til bruddventing, unngår kjernepollingstrådar og allokerer ringkjø på lokal node; blokkerande trådar nedgraderast etter plattform (macOS bakgrunns-tenenivå, Windows EcoQoS, Linux avgrensa til energieffektive kjarnar), kan overstyrast med `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonale evneskive: nettverksgrunnlegg, strømsending, datagram, lokale domenetoppleggingar, fillesing og -skriving, domenenaamnauklaring, kryptert sending og hypertekstforespur er alle avkopla frå kvarandre. Aktivér funksjonar etter behov, uaktiverte modular gir null kompileringskostnad.
- Rent eigedomslei: heile stakken bygger på eigedomslei og vertskapsvindu nullkopieringsmodell, krypterte strømar brukar bufferlaus på-staden kryptering og dekryptering med støtte for kjernefrålading, forespursmotoren bruker inline stasjonsnøklar og ordbreidd vektorskanning.

## Lagdelt pakkstruktur

Prosjektet inneheld 33 arbeidsromsmedlemmar: 30 kjerne-crate fordelt på sju grupper – avtale, grunning, POSIX-grunnlag, backend, planleggjaring, domene og fasade – i tillegg til kross-runtime ytseingsuite `hio_bench`, uavhengig referanse for idle-minnesamanlikning `hio_bench_mem` og Ctrl+C-adapterpakke `hio_ctrl_c`.

1. Kontraktlaget: `hio_trait` (bufferoppdelingsprotokoll, hardvarettopologi, tverrkjerne vekking og ortogonale drivartrekk).
2. Grunnlagslaget: `hio_slab` (invasive lenkelister og mikrosideslottstabellar), `hio_buf` (råpeikargjenverdling, ikkje-atomære slice-buffar, femnivå minnepool og generiske straumkompositorar), `hio_queue` (tverr-prosess låslause delte minneringar, sekvenslåsslottstabellar og adresseventingssynkronisering).
3. POSIX-grunnlag: `hio_posix` (POSIX-omslagg som delast mellom Linux- og macOS-bakende), `hio_linux_sys` (systemprimitive som delast mellom dei to Linux-hendingssykla), `hio_fsblock` (blokkerande filmotor, som med `fs_driver_impl!` genererar fildriverframoverføring), `hio_reactor` (beredskapsmotor som delast mellom dei to POSIX-hendingssykla, som med `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` og `uds_driver_impl!` genererar sokkeldriverframoverføring).
4. Bakendelag: `hio_uring` (noll-omslagg direkte til `io_uring`-ring, flerskot-ventarar deler `multishot`-tilstandsmaskin), `hio_linux` (auto-tilpassing mellom `io_uring` og `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, rein minnebasert deterministisk kaos-testbakende `hio_mock` og nakenmaskin-bakende `hio_bare`. Sokkel- og fildrivarar i `hio_epoll` og `hio_mac` genererast av makkar i grunnlaget; berre hendingssykla, opne handtak og plattform-systemkall er bevarte.
5. Planleggjingslaget: `hio_exec` (enkjernes hendingsyklus og lat-start blokkerande pulle), `hio_sync` (stakk-inlinerte null-happallokering-synkroniseringsprimitivar), `hio_mesh` (etter-behov lat-allokerande tverrkjernes kanalnett), `hio_chan` (blokkerande og asynkrone låslause kanalar).
6. Domenelag: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` og `hio_req`.
7. Fasadelag: `hio_macro` (rein standardbibliotek-prosessmakro med null avhengigheiter) og toppnivå statisk montert fasade `hio` (både pakkenamn og biblioteksnamn er `hio`, interne finjusterings- og opptakssymbol er lukka med `#[doc(hidden)]`, `idle-poll`-egenskapen er berre bevart i dette fasadelaget).
8. Tilpassingslag: `hio_ctrl_c` (Ctrl+C-polling-lås ovanfor fasaden, avhengig av `signal`-eigenskapen i `hio`).
9. Evalueringssuite: `hio_bench` (kross-runtime ytseingsreferanse) og `hio_bench_mem` (minnenedvising for idle tilkoplingar i isolert prosess).

## Bruk og grensesnitt

Sjå oppgåvesplitting og arkitekturutvikling i [issue](https://atomgit.com/net3/hio/tree/main/issue). Fasadepakkens pakkenamn er `hio`, biblioteksnamnet er `hio`.

Fasaden aktiverer berre `macro` som standard; enkelkjernedømet nedanfor krev at `req`-egenskap er aktivert (medfører implisitt `tcp`, `dns`, `tls`, `fs`); fleirkjernedømet krev at `tcp` er aktivert.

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

### Nytt grensesnitt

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
- `connect_host`: Direkte kopling til IP-literalar; domenennamn blir løyste med vekling mellom A/AAAA, og adressene startar med tidsforskyning for kappe – ein defekt adressefamilie eller død adresse kostar berre ein brøkdel av ein RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: Hentar løysaren i tråden for den gjeldande kjernen.

To nye grensesnitt er lagt til på buffersida og filsidea:

- `hio::buf::ReadRentExt::append(buf)`: Les direkte inn i gjenvæande kapasitet i `Vec` og utvidar lengda; gir `Ok(0)` når gjenvæande kapasitet er null, utan mellomallokering.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: Posisjonsskriving endra til delt mottakar; backenden sender med eksplicit forskyning, slik at skriving til fleire ikkje-overlappande intervall kan vere i gang samstundes.

For polling av `Ctrl+C` / `SIGTERM`, sjå uavhengig krate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

Symmetrisk fleirkjernelyttedøme (null tverrkjekerøskostnad):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Binde og gjenbruke lytteadresse
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Forvalta vindauge-mottak, deretter nullkopiering og uendra skriving tilbake
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
