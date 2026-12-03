# hio

Plattformuavhengig asynkron kjøretid med én tråd per kjerne og lavt minnebruk, spesielt utformet for lagringsmotorer og nettverksoverføring over flere stier.

Hver utførelseskjerne kjører uavhengig sin egen private hendelsesløkke og minnepool, eliminerer atomiske operasjoner og låsekonflikter i den kritiske kodeveien, og returnerer automatisk ledig fysisk minne til operativsystemet når en topp med svært høy samtidighet har avtatt.

## Ytelsesvurdering

Nativ kompilerings på 11 fysiske maskiner, sammenlignet med `tokio`, `smol`, `compio`, `monoio` og ulike kanaler, køer og bytebuffer-biblioteker på samme maskin. Dekker Linux (x86_64, aarch64), macOS og Windows, med i alt 103 sammenlignbare scenerier. Den geometriske gjennomsnittsakselerasjonen for alle scenerier er ×1,4 (verdi over 1 betyr at hio er raskere):

| Plattform | Antall maskiner | Geometrisk gjennomsnittshastighetsfaktor |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Synkroniseringsprimitiver (×6,6), domenenavnoppløsing (×4,4), tidsvertere (×3,8), signaler (×3) og oppgaveavledning (×2,6) leder, mens kanaler, nettverk og forespørselsklienter har innhentet referansenivået (×1). Kun slots (×0,7) ligger fortsatt bak. Forbedringspunkter er dokumentert i [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategorisert oppsummering, scenespesifikk sammenligning og detaljer per enhet finnes i [vurderingsrapport](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Kjernefunksjoner

- Enkjerne-scheduling: 56-byte biasert teller oppgavehode, 2 KB fast klar-ring med intrusivt overflytende lenkeliste, 4 KB bitmønster-basert hierarkisk tidshjul, enkjerne-resident minne under 64 KB, null atomære instrukser på varm bane.
- Elastisk gjenvinning av fysiske sider: en tolags slot-tabell med bitkart for 4 KB-mikrosider og `PagedGenSlab` med nulldiskriminant, kombinert med en monoton nedre generasjonsgrense som forhindrer falske treff; en bufferpool med fem sidejusterte nivåer returnerer automatisk fysisk minne basert på et glidende vannivå. Sammen med den uavhengige craten `hio_idle` bruker 20 000 inaktive TCP-tilkoblinger på Linux bare 15 byte heap per tilkobling (311,2 KiB heapminne totalt, se [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) og [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Opprinnelige plattformuavhengige drivere: Linux bruker `io_uring` som standard på moderne kjerner (5.1+) med kjerneavlastning, og faller automatisk tilbake til `epoll` på eldre kjerner eller begrensede containere; kan spesifiseres via `RuntimeBuilder::backend` / `Backend` eller `HIO_LINUX_BACKEND`, og det faktiske backend slås opp via `Runtime::backend()`; macOS tilpasses big.LITTLE-tjenstesteg og hendelsesbytesvaringer; Windows integrerer nullbytes keepalive og trådløse inndata/utdata-ringer. Hver plattform pakkes uavhengig med isolert kompilering.
- Plattformadaptiv justering: Ved komprimering detekteres lav strømforsyning, cgroup-CPU-kvote og NUMA-lokale noder, og systemet bytter automatisk til avbruddsbasert venting, unngår kjernepollingstråder og allokerer ringebuffer på lokale noder; blokkerende tråder nedgraderes per plattform (macOS bakgrunnstjenstesteg, Windows EcoQoS, Linux begrenset til energieffektiv kjernesett), og kan overskrives med `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonal oppdeling av funksjoner: nettverksfundament, strømmetransport, datagrammer, lokale domenesokler, fillesing og -skriving, domenenavnoppløsning, kryptert transport og hypertekstforespørsler er frakoblet hverandre, funksjoner aktiveres etter behov, og moduler som ikke er aktivert, gir ingen kompileringsoverhead.
- Rent eierskapslån: Hele stakken er basert på en nullkopieringsmodell med eierskapslån og forvaltede vinduer, krypterte strømmer bruker kryptering og dekryptering på stedet uten dobbeltbufring og støtter kjerneavlasting, og forespørselsmotoren bruker inline-nettstednøkler og ordbreddebasert vektorskanning.

## Lagdelt pakkestruktur

Prosjektet består av 33 workspace-medlemmer: 30 kjerne-crates fordelt på sju grupper – kontrakter, fundament, POSIX-grunnlag, backends, skedulering, domener og fasader – samt evalueringspakken `hio_bench` på tvers av kjøretidsmiljøer, den uavhengige benchmarken `hio_bench_mem` for sammenligning av minnebruk i inaktiv tilstand og Ctrl+C-adapterpakken `hio_ctrl_c`.

1. Kontraktlag: `hio_trait` (buffertolkningsprotokoll, hardwaretopologi, tverrkjernevakking og ortogonale driver-egenskaper).
2. Basislage: `hio_slab` (invaderende lenkelister og mikroside-slottstabeller), `hio_buf` (råpekertolking, ikke-atomære skivebufferer, femtrinnspumpe og generiske strømkompositorer), `hio_queue` (tverrprosess låsfrie delte minneringer, sekvenslås-slottstabeller og adresseventingsynkronisering).
3. POSIX-grunnlagslag: `hio_posix` (delte POSIX-omslag for Linux- og macOS-backendene), `hio_linux_sys` (delte systemprimitiver for de to Linux-hendelseløkkene), `hio_fsblock` (blokkerende filmotor, genererer videresending av filledriver via `fs_driver_impl!`), `hio_reactor` (delte readiness-motor for begge POSIX-hendelseløkkene, genererer videresending av sokkeldriver via `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` og `uds_driver_impl!`).
4. Backend-lag: `hio_uring` (nullomslag, direkte tilkobling til `io_uring`-ringer; multi-shot-ventere deler `multishot`-tilstandsmaskin), `hio_linux` (automatisk tilpasning mellom `io_uring` og `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, rent minnebasert deterministisk kaos-testbackend `hio_mock` og bar-metasjare-backend `hio_bare`. Sokkel- og filledriverne for `hio_epoll` og `hio_mac` genereres av makroer i grunnlagslaget; det beholdes kun hendelseløkken, offentlige håndtak og plattforms-syscalls.
5. Planleggingslag: `hio_exec` (enkeltkjernehendelsessyklus og seint initiert blokkerende pulje), `hio_sync` (stakk-inlinjet null-hedgeallokering synkroniseringsprimitiver), `hio_mesh` (etter behov seint allokerende tverrkjernetunnelnett), `hio_chan` (blokkerende og asynkron låsfrie kanaler).
6. Domenelaget: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` og `hio_req`.
7. Fasadelaget: `hio_macro` (prosedyremakro som kun bruker standardbiblioteket og har null avhengigheter) og den statiske monteringsfasaden `hio` på toppnivå (både pakkenavnet og biblioteknavnet er `hio`, interne symboler for finjustering og sammenkobling er samlet bak `#[doc(hidden)]`, og featuren `idle-poll` finnes bare i dette fasadelaget).
8. Adapterlag: `hio_ctrl_c` (en `Ctrl+C`-polling-latch over fasaden, avhengig av `signal`-funksjonen i `hio`).
9. Evalueringspakken: `hio_bench` (ytelsesbenchmark på tvers av kjøretidsmiljøer) og `hio_bench_mem` (minnebevis for inaktive tilkoblinger i isolerte prosesser).

## Bruk og grensesnitt

Oppgavainndeling og arkitekturendringer – se [issue](https://atomgit.com/net3/hio/tree/main/issue). Pakkenavnet for dørpakken er `hio`, og biblioteknavnet er `hio`.

Fasaden aktiverer som standard kun `macro`; eksemplene nedenfor for enkeltkjern krever at `req`-feature er aktivert (inkluderer implisitt `tcp`, `dns`, `tls`, `fs`), og eksemplene for flerkjern krever at `tcp` er aktivert.

Minimalistisk eksempel på kjøring med én kjerne:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Opprette klient og starte HTTPS-forespørsel, lese fullt responslegeme
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Nytt grensesnitt

Fasaden `hio::tcp` har fått praktiske funksjoner som bygger på gjeldende kjerne, slik at du slipper å opprette `NetCore` manuelt:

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

- `listen` / `listen_reused`: Binder en lytteadresse i gjeldende kjøretidskjerne; sistnevnte aktiverer gjenbruk av adressen.
- `connect`: Kobler til en numerisk adresse.
- `connect_host`: Kobler direkte til IP-literaler; for domenenavn flettes A/AAAA-oppslagene sammen, og hver adresse prøves i et kappløp med forskjøvet start. En adressefamilie som ikke fungerer, eller en død adresse, medfører bare et tidstap på en brøkdel av én RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: Henter den trådlokale resolveren for gjeldende kjerne.

To nye grensesnitt er lagt til for buffering og filer:

- `hio::buf::ReadRentExt::append(buf)`: Leser direkte inn i den ledige kapasiteten til en `Vec` og utvider lengden; returnerer `Ok(0)` når ledig kapasitet er null, uten mellomliggende allokeringer.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: Posisjonert skriving bruker nå en delt mottaker; backend-en sender operasjonene til utføring med eksplisitt forskyvning, og skriving til flere ikke-overlappende områder kan være underveis samtidig.

For polling av `Ctrl+C` / `SIGTERM`, se den separate crate-en [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

Eksempel på symmetrisk lytting på flere kjerner (uten køoverhead på tvers av kjerner):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Binde og gjenbruke lytteadresse
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Mottak i forvaltet vindu, deretter nullkopiert skrivebak av originalt innhold
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
