# hio

Een platformonafhankelijke asynchrone runtime met één thread per core en een laag geheugengebruik, speciaal ontworpen voor opslagengines en multipad-netwerktransport.

Elke uitvoeringscore draait een eigen eventloop en geheugenpool, zonder atomische bewerkingen of lockcontentie in hot paths, en geeft ongebruikt fysiek geheugen automatisch aan het besturingssysteem terug nadat de piek in gelijktijdigheid is weggeëbd.

## Prestatie-evaluatie

Native compilatie op 11 fysieke machines, op dezelfde machine vergeleken met `tokio`, `smol`, `compio`, `monoio` en diverse bibliotheken voor kanalen, wachtrijen en bytebuffers, onder Linux (x86_64, aarch64), macOS en Windows, met in totaal 103 vergelijkbare scenario's. De geometrisch gemiddelde versnelling over alle scenario's bedraagt ×1.4 (een waarde groter dan 1 betekent dat hio sneller is):

| Platform | Aantal hosts | Geometrische gemiddelde versnelling |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Synchronisatieprimitieven (×6,6), domeinnaamopzoeking (×4,4), timers (×3,8), signalen (×3) en taakgeneratie (×2,6) hebben de leiding; kanalen, netwerken en verzoekclients zijn op niveau met de baseline (×1); alleen de slotentabel (×0,7) is nog achter. Verbeterpunten zijn genoteerd in [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). De categorische samenvatting, de vergelijking per scenario en de details per host zijn te vinden in het [evalueringsrapport](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Belangrijkste kenmerken

- Single-core scheduling: 56-byte offset-telling taakteller-taakheader, 2 KB vaste ready-ring met intrusieve overflow-linked list, 4 KB bitmap-gelaagde timing wheel, single-core resident geheugen onder 64 KB, hot path zonder atomaire instructies.
- Elastische herwinning van fysieke pagina's: het tweelaagse bitmap-slotregister voor 4 KB micropagina's, in combinatie met de nul-discriminator van `PagedGenSlab` en een monotoon lager generatiegrens, voorkomt valse treffers; vijf niveaus pagina-gealigneerde bufferpools geven fysiek geheugen automatisch terug aan de hand van een schuivend waterspiegel. In combinatie met de onafhankelijke crate `hio_idle` bedraagt het heapgebruik op Linux slechts 15 bytes per inactieve TCP-verbinding (311,2 KiB in totaal aan heapgeheugen, zie [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) en [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Native drivers voor alle platforms: Linux gebruikt op moderne kernels (5.1+) standaard `io_uring` met behoud van kernel-offload en valt op oudere kernels of in beperkte containers automatisch terug op `epoll`. De backend kan worden opgegeven met `RuntimeBuilder::backend` / `Backend` of `HIO_LINUX_BACKEND`; de werkelijk gebruikte backend kan worden opgevraagd via `Runtime::backend()`. macOS stemt de serviceklassen af op prestatie- en efficiëntiekernen en ondersteunt bytehints voor gebeurtenissen; Windows combineert zero-byte keepalive-controles met I/O-ringen zonder threads. Elk platform wordt afzonderlijk verpakt en geïsoleerd gecompileerd.
- Platformadaptieve optimalisatie: tijdens de build worden de energiebesparende modus, cgroup-CPU-quota en het lokale NUMA-knooppunt gedetecteerd. Vervolgens wordt automatisch overgeschakeld op wachten op interrupts, worden pollingthreads in de kernel vermeden en worden ringwachtrijen op het lokale knooppunt toegewezen. Blokkerende threads worden platformspecifiek teruggeschroefd (achtergrondserviceklasse op macOS, EcoQoS op Windows en beperking tot de verzameling efficiëntiekernen op Linux). Dit kan worden overschreven met `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` en `HIO_NO_NUMA_LOCAL`.
- Orthogonaal opgedeelde mogelijkheden: de netwerkbasis, streamingtransport, datagrammen, Unix-domeinsockets, bestands-I/O, DNS-resolutie, versleuteld transport en HTTP-verzoeken zijn onderling ontkoppeld; functies kunnen naar behoefte worden ingeschakeld en niet-ingeschakelde modules veroorzaken geen compilatieoverhead.
- Zuiver ownership en borrowing: de volledige stack is gebaseerd op ownership, borrowing en een zero-copymodel met beheerde vensters; versleutelde streams gebruiken in-place versleuteling en ontsleuteling zonder dubbele buffering en ondersteunen kernel-offloading, terwijl de requestengine inline hostkeys en woordbrede vectorscans gebruikt.

## Gelaagde pakketstructuur

Het project omvat 33 workspaceleden: 30 kern-crates, verdeeld over zeven groepen (contracten, fundering, POSIX-basis, backends, planning, domein en facades), plus de cross-runtime-evaluatiesuite `hio_bench`, de onafhankelijke inactief-geheugenvergelijkingstest `hio_bench_mem` en het Ctrl+C-aanpassingspakket `hio_ctrl_c`.

1. Contractlaag: `hio_trait` (protocol voor bufferontleding, hardwaretopologie, wake-ups tussen kernen en orthogonale driver-traits).
2. Fundamentlaag: `hio_slab` (intrusieve gekoppelde lijsten en micropagina-slottabellen), `hio_buf` (ontleding van ruwe pointers, niet-atomische slicebuffers, geheugenpools met vijf niveaus en algemene stroomcombinatoren) en `hio_queue` (lockvrije shared-memory-ringen voor meerdere processen, seqlock-slottabellen en synchronisatie door op adressen te wachten).
3. POSIX-basilay: `hio_posix` (gedeelde POSIX-omsluiting voor de Linux- en macOS-backends), `hio_linux_sys` (systeemprimitieven gedeeld door de twee Linux-eventloopen), `hio_fsblock` (blokkerende bestandsmotor; genereert bestandsdriver-doorgeleiding via `fs_driver_impl!`), `hio_reactor` (readiness-engine gedeeld door de twee POSIX-eventloopen; genereert socketdriver-doorgeleiding via `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` en `uds_driver_impl!`).
4. Backendlap: `hio_uring` (nulomsluiting met directe koppeling aan `io_uring`-ringen; multi-shot-wachters delen de `multishot`-statemachine), `hio_linux` (automatische aanpassing tussen `io_uring` en `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, puur in-geheuren deterministische chaos-testbackend `hio_mock` en bare-metal backend `hio_bare`. De socket- en bestandsdrivers in `hio_epoll` en `hio_mac` worden gegenereerd door basislaagmaatschappen en behouden alleen de eventloop, openbare handlers en platformsysteemoproepen.
5. Planningslaag: `hio_exec` (gebeurtenislus voor één kern en een blokkerende pool die lui wordt gestart), `hio_sync` (synchronisatieprimitieven met inline stackopslag en zonder heaptoewijzingen), `hio_mesh` (een kanaalraster tussen kernen dat naar behoefte en lui wordt toegewezen) en `hio_chan` (blokkerende en asynchrone lockvrije kanalen).
6. Domeinlaag: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` en `hio_req`.
7. Facedelaag: `hio_macro` (procedure-macro uitsluitend op basis van de standaardbibliotheek, nul externe dependencies) en de toplaag-statische assemblagefacade `hio` (pakketnaam en bibliotekennaam zijn beide `hio`; interne optimalisatie- en aansluksymbolen zijn ingesloten via `#[doc(hidden)]`, de `idle-poll`-feature is uitsluitend aanwezig in deze facadelaag).
8. Adaptatielaag: `hio_ctrl_c` (een polling-latch voor `Ctrl+C` boven op de facade, die afhankelijk is van de `signal`-feature van `hio`)。
9. Evaluatiesuite: `hio_bench` (prestatietests tussen diverse runtimes) en `hio_bench_mem` (geheugenbewijs voor inactieve verbindingen in een geïsoleerd proces).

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

### Nieuwe interface

De façade `hio::tcp` voert handige functies toe die gebaseerd zijn op de actuele core, zodat handmatig aanmaken van `NetCore` niet meer nodig is:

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

- `listen` / `listen_reused`: bindt een luisteradres aan de actuele runtime-core; de laatste schakelt adreshergebruik in.
- `connect`: verbindt met een numeriek adres.
- `connect_host`: rechtstreekse verbinding bij IP-literals; domeinnamen worden wisselend op A/AAAA geresolveerd, en per adres wordt gestaggerd geraced — een ongeldige familie of dood adres kost slechts een fractie van een RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: haalt de thread-lokale resolver van de actuele core op.

Twee nieuwe interfaces aan de buffer- en bestandsszijde:

- `hio::buf::ReadRentExt::append(buf)`: leest rechtstreeks in de resterende capaciteit van de `Vec` en vergroot de lengte; bij nul resterende capaciteit wordt `Ok(0)` teruggegeven zonder tussentijdse allocatie.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: gerichte schrijfbehandeling is gewijzigd naar een gedeelde ontvanger; de back-end dient expliciet af, en schrijfbehandelingen over meerdere disjuncte intervallen kunnen gelijktijdig in uitvoering zijn.

Voor polling van `Ctrl+C` / `SIGTERM`, zie het aparte crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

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
