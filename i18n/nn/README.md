# hio

Plattformuavhengig, lågminne asynkron kjern med éin tråd per kjerne, designa for lagermotorar og flerbanes nettverkstransport.

Kvar køyrkjerne køyrer eigen hendingssyklus og minnepulje uavhengig av dei andre. Varmeparadene er frie for atomære operasjonar og låsekonfliktar, og fritt fysisk minne vert automatisk gjeve attende til operativsystemet når konkurrensespisset er over.

## Kjerneegenskapar

- Ein-kjernescheduling: 56-byte bias-teljing i oppgåvehode, 2 KB fastt beredskapsring med invasiv overflyttlenkeliste, 4 KB hierarkisk tidshjul med bitmap, fastt minne per kjerne under 64 KB, ingen atomære kommandoar på den varme bana.
- Elastisk gjenvinning av fysiske sider: 4 KB mikrosider med tolags bitmaskeslottabell og monoton generasjonsnedre grense mot feilvising, femtrinn sidejustert buffertankar gjev automatisk fysisk minne til operativsystemet med glidande vassstand, brukarromsminne for 100 000 inaktive tilkoplingar under 13 MB.
- Innbygde fullplattformsdtrar: Linux brukar som standard `io_uring` på moderne kjernar (5.1+) med bevart kjerneavlasting, fell automatisk tilbake til `epoll` på eldre kjernar eller avgrensa kontainerar; kan angis med `RuntimeBuilder::backend` / `Backend` eller `HIO_LINUX_BACKEND`, og den faktiske backend kan holtast med `Runtime::backend()`; macOS tilpassar tenenivå for store/små kjarnar og hendingbytes-hint; Windows smeltar saman nullbytes-livssjekk og trådlause inndata- og utdataringar. Kvart plattform pakkar eigen modul med isolert kompilering.
- Plattformadaptiv justering: Ved bygging detekterer lågstrømsmodus, cgroup-CPU-kvote og NUMA-lokal node; byttar automatisk over til bruddventing, unngår kjernepollingstrådar og allokerer ringkjø på lokal node; blokkerande trådar nedgraderast etter plattform (macOS bakgrunns-tenenivå, Windows EcoQoS, Linux avgrensa til energieffektive kjarnar), kan overstyrast med `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonale evneskive: nettverksgrunnlegg, strømsending, datagram, lokale domenetoppleggingar, fillesing og -skriving, domenenaamnauklaring, kryptert sending og hypertekstforespur er alle avkopla frå kvarandre. Aktivér funksjonar etter behov, uaktiverte modular gir null kompileringskostnad.
- Rent eigedomslei: heile stakken bygger på eigedomslei og vertskapsvindu nullkopieringsmodell, krypterte strømar brukar bufferlaus på-staden kryptering og dekryptering med støtte for kjernefrålading, forespursmotoren bruker inline stasjonsnøklar og ordbreidd vektorskanning.

## Ytningsovn

Samanlikning med `tokio`, `smol`, `compio`, `monoio` og ulike bibliotek for kanalar, køar og bytebuffer på 11 ekte maskinar (samanlikning på same maskin), dekkjande Linux (x86_64, aarch64), macOS og Windows, med i alt 100 samanliknbare scenario.

Geometrisk gjennomsnittleg forskring i forhold til den beste konkurrenten (verdi over 1 tyder at hio er raskare):

| Plattform | Tal på vertar | Forskring |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Samanhandslingsprimar, domenamnesløysing, signal, tamarar og oppgåveskaping er klart i framkant; nettverks-ekko med småpakkar og slottabel er framleis i bakslepp. Skilnadar og betretingar er dokumenterte i [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategorisert oppsummering, samanlikning per scenario og detaljar per maskin finn du i [ytningsovn](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Lagdelt pakkstruktur

Prosjektet inneheld 31 arbeidsromsmedlem: seks lag og POSIX-grunnlagslaget gir tilsamans 30 kjarnecrates, i tillegg eit tverr-runtime evalueringssett `hio_bench`.

1. Kontraktlaget: `hio_trait` (bufferoppdelingsprotokoll, hardvarettopologi, tverrkjerne vekking og ortogonale drivartrekk).
2. Grunnlagslaget: `hio_slab` (invasive lenkelister og mikrosideslottstabellar), `hio_buf` (råpeikargjenverdling, ikkje-atomære slice-buffar, femnivå minnepool og generiske straumkompositorar), `hio_queue` (tverr-prosess låslause delte minneringar, sekvenslåsslottstabellar og adresseventingssynkronisering).
3. POSIX-grunnlagslaget: `hio_posix` (POSIX-kapping delagt mellom Linux- og macOS-backend), `hio_linux_sys` (systemprimitivar delte mellom dei to Linux-hendingsyklusar), `hio_fsblock` (blokkerande filmotor), `hio_reactor` (reedskapsmotor delagt mellom dei to POSIX-hendingsyklusar).
4. Backend-laget: `hio_uring` (nollkapping, direkte til `io_uring`-ringer), `hio_linux` (automatisk tilpassing mellom `io_uring` og `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, rein minnebasert deterministisk kaos-test-backend `hio_mock` og barmaskin-backend `hio_bare`.
5. Planleggjingslaget: `hio_exec` (enkjernes hendingsyklus og lat-start blokkerande pulle), `hio_sync` (stakk-inlinerte null-happallokering-synkroniseringsprimitivar), `hio_mesh` (etter-behov lat-allokerande tverrkjernes kanalnett), `hio_chan` (blokkerande og asynkrone låslause kanalar).
6. Domenelaget: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` og `hio_req`.
7. Fasadelaget: `hio_macro` (rein standardbibliotek, null-avhengig prosessmakro) og toppnivå statisk samansetjingfasade `hio`.
8. Evalueringssett: `hio_bench` (tverr-runtime referansemåling).

## Bruk og grensesnitt

Deling av oppgåvar og utvikling av arkitekturen finn du i [issue](https://atomgit.com/net3/hio/tree/main/issue). Namnet på portkassen er `hio_runtime`, namnet på biblioteket er `hio`.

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
