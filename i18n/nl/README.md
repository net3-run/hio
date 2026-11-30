# hio

Een platformonafhankelijke asynchrone runtime met één thread per core en een laag geheugengebruik, speciaal ontworpen voor opslagengines en multipad-netwerktransport.

Elke uitvoeringscore draait een eigen eventloop en geheugenpool, zonder atomische bewerkingen of lockcontentie in hot paths, en geeft ongebruikt fysiek geheugen automatisch aan het besturingssysteem terug nadat de piek in gelijktijdigheid is weggeëbd.

## Belangrijkste kenmerken

- Single-core scheduling: 56-byte offset-telling taakteller-taakheader, 2 KB vaste ready-ring met intrusieve overflow-linked list, 4 KB bitmap-gelaagde timing wheel, single-core resident geheugen onder 64 KB, hot path zonder atomaire instructies.
- Elastische terugwinning van fysieke pagina's: een dubbellaagse bitmap-slottabel voor micropagina's van 4 KB en een monotoon stijgende ondergrens voor generaties voorkomen foutieve treffers; een pagina-uitgelijnde bufferpool met vijf klassen geeft aan de hand van een glijdend watermerk automatisch fysiek geheugen terug, waardoor het geheugengebruik in de gebruikersruimte bij honderdduizend inactieve verbindingen onder 13 MB blijft.
- Native drivers voor alle platforms: Linux gebruikt op moderne kernels (5.1+) standaard `io_uring` met behoud van kernel-offload en valt op oudere kernels of in beperkte containers automatisch terug op `epoll`. De backend kan worden opgegeven met `RuntimeBuilder::backend` / `Backend` of `HIO_LINUX_BACKEND`; de werkelijk gebruikte backend kan worden opgevraagd via `Runtime::backend()`. macOS stemt de serviceklassen af op prestatie- en efficiëntiekernen en ondersteunt bytehints voor gebeurtenissen; Windows combineert zero-byte keepalive-controles met I/O-ringen zonder threads. Elk platform wordt afzonderlijk verpakt en geïsoleerd gecompileerd.
- Platformadaptieve optimalisatie: tijdens de build worden de energiebesparende modus, cgroup-CPU-quota en het lokale NUMA-knooppunt gedetecteerd. Vervolgens wordt automatisch overgeschakeld op wachten op interrupts, worden pollingthreads in de kernel vermeden en worden ringwachtrijen op het lokale knooppunt toegewezen. Blokkerende threads worden platformspecifiek teruggeschroefd (achtergrondserviceklasse op macOS, EcoQoS op Windows en beperking tot de verzameling efficiëntiekernen op Linux). Dit kan worden overschreven met `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` en `HIO_NO_NUMA_LOCAL`.
- Orthogonaal opgedeelde mogelijkheden: de netwerkbasis, streamingtransport, datagrammen, Unix-domeinsockets, bestands-I/O, DNS-resolutie, versleuteld transport en HTTP-verzoeken zijn onderling ontkoppeld; functies kunnen naar behoefte worden ingeschakeld en niet-ingeschakelde modules veroorzaken geen compilatieoverhead.
- Zuiver ownership en borrowing: de volledige stack is gebaseerd op ownership, borrowing en een zero-copymodel met beheerde vensters; versleutelde streams gebruiken in-place versleuteling en ontsleuteling zonder dubbele buffering en ondersteunen kernel-offloading, terwijl de requestengine inline hostkeys en woordbrede vectorscans gebruikt.

## Prestatie-evaluatie

Vergeleken met `tokio`, `smol`, `compio`, `monoio` en diverse kanalen, wachtrijen en byte-bufferbibliotheken op 11 echte machines op dezelfde machine, met dekking van Linux (x86_64, aarch64), macOS en Windows, in totaal 100 vergelijkbare scenario's.

Geometrisch gemiddelde snelheidsverhouding ten opzichte van de beste concurrent (groter dan 1 betekent dat hio sneller is):

| Platform | Aantal hosts | Snelheidsverhouding |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Synchronisatieprimitieven, domeinnaamresolutie, signalen, timers en taakafleiding lopen duidelijk voor; netwerk kleine-pakket echo en slot-tabellen lopen nog achter, de verschillen en verbeterpunten zijn vastgelegd in [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Categorie-samenvattingen, scenario-per-scenario vergelijkingen en per-machine details zijn te vinden in het [evaluatierapport](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Gelaagde pakketstructuur

Het project omvat 31 workspace-leden: de zes lagen en de POSIX-basislaag bevatten samen 30 kern-crates, aangevuld met de runtime-overstijgende benchmarktestsuite `hio_bench`.

1. Contractlaag: `hio_trait` (protocol voor bufferontleding, hardwaretopologie, wake-ups tussen kernen en orthogonale driver-traits).
2. Fundamentlaag: `hio_slab` (intrusieve gekoppelde lijsten en micropagina-slottabellen), `hio_buf` (ontleding van ruwe pointers, niet-atomische slicebuffers, geheugenpools met vijf niveaus en algemene stroomcombinatoren) en `hio_queue` (lockvrije shared-memory-ringen voor meerdere processen, seqlock-slottabellen en synchronisatie door op adressen te wachten).
3. POSIX-basislaag: `hio_posix` (POSIX-wrapper die door de Linux- en macOS-backends wordt gedeeld), `hio_linux_sys` (systeemprimitieven die door beide Linux-gebeurtenislussen worden gedeeld), `hio_fsblock` (blokkerende bestandsengine) en `hio_reactor` (gereedheidsengine die door beide POSIX-gebeurtenislussen wordt gebruikt).
4. Backendlaag: `hio_uring` (rechtstreekse koppeling met `io_uring`-ringen zonder wrapper), `hio_linux` (automatische aanpassing aan `io_uring` en `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, de volledig in het geheugen werkende backend voor deterministische chaostests `hio_mock` en de bare-metalbackend `hio_bare`.
5. Planningslaag: `hio_exec` (gebeurtenislus voor één kern en een blokkerende pool die lui wordt gestart), `hio_sync` (synchronisatieprimitieven met inline stackopslag en zonder heaptoewijzingen), `hio_mesh` (een kanaalraster tussen kernen dat naar behoefte en lui wordt toegewezen) en `hio_chan` (blokkerende en asynchrone lockvrije kanalen).
6. Domeinlaag: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` en `hio_req`.
7. Façadelaag: `hio_macro` (proceduremacro's zonder afhankelijkheden, uitsluitend op basis van de standaardbibliotheek) en de statisch samengestelde façade op het hoogste niveau `hio`.
8. Benchmarktestsuite: `hio_bench` (runtime-overstijgende benchmarks).

## Gebruik en interfaces

Zie [issue](https://atomgit.com/net3/hio/tree/main/issue) voor de taakopdeling en de architectuurevolutie. De pakketnaam van het facade-pakket is `hio` en de bibliotheeknaam is `hio`.

De facade activeert standaard alleen `macro`; voor het onderstaande single-core-voorbeeld moet de `req`-feature worden ingeschakeld (wat impliciet `tcp`, `dns`, `tls` en `fs` meesleept), en voor het multi-core-voorbeeld moet `tcp` worden ingeschakeld.

Minimalistisch voorbeeld van uitvoering op één core:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Maak een client, stuur een HTTPS-aanvraag en lees de volledige antwoorder
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Voorbeeld van symmetrische listeners op meerdere cores (zonder overhead van cross-corewachtrijen):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Bind het luisteradres en hergebruik het
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Ontvangen in een beheerd venster, daarna zero-copy ongewijzigd terugschrijven
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
