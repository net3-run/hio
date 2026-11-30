# hio

Cross-Platform, per-core single-threaded, low-memory async runtime, designed specifically for storage engines and multi-path network transport.

Each execution core runs a private event loop and memory pool independently; the hot path eliminates atomic operations and lock contention, and idle physical memory is automatically returned to the OS after high-concurrency bursts subside.

## Kernmerkmale

- Einkern-Scheduling: 56-Byte-Bias-Zählungs-Aufgabenkopf, 2-kB-fester Bereitschaftsring in Kombination mit invasiver Overflow-Linkedlist, 4-kB-Bitmap-basiertes hierarchisches Time Wheel, Resident Memory unter 64 KB pro Kern, null atomare Instruktionen auf dem Hot Path.
- Elastic physical-page reclamation: 4 KB micro-page two-level bitmap slot tables with monotonically increasing generation lower bounds to prevent false hits; five-tier page-aligned buffer pools automatically return physical memory according to sliding watermarks; user-space memory for 100 000 idle connections below 13 MB.
- Native Treiber für alle Plattformen: Linux verwendet auf modernen Kerneln (5.1+) standardmäßig `io_uring` und behält Kernel-Offloading bei, wechselt auf älteren Kerneln oder in eingeschränkten Containern automatisch zu `epoll`, wobei sich das Backend mit `RuntimeBuilder::backend` / `Backend` oder `HIO_LINUX_BACKEND` festlegen und mit `Runtime::backend()` das tatsächlich verwendete Backend abfragen lässt; macOS passt sich an Serviceklassen für Performance- und Effizienzkerne sowie an Ereignis-Byte-Hinweise an; Windows kombiniert Zero-Byte-Liveness-Prüfungen mit einem threadlosen E/A-Ring. Jede Plattform wird separat paketiert und isoliert kompiliert.
- Plattformadaptive Optimierung: Beim Build werden Energiesparbetrieb, cgroup-CPU-Kontingente und lokale NUMA-Knoten erkannt, woraufhin automatisch auf Interrupt-Warten umgestellt, Kernel-Polling-Threads vermieden und Ringwarteschlangen auf dem lokalen Knoten allokiert werden; blockierende Threads werden je nach Plattform herabgestuft (Hintergrund-Serviceklasse unter macOS, EcoQoS unter Windows, Beschränkung auf den Effizienzkern-Satz unter Linux), und diese Anpassungen lassen sich mit `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` und `HIO_NO_NUMA_LOCAL` überschreiben.
- Orthogonal capability slicing: network transport, streaming, datagrams, local domain sockets, file I/O, DNS resolution, encrypted transport, and hypertext requests are fully decoupled; enable features on demand with zero compile-time overhead for unused modules.
- Pure ownership lending: the full stack is built on an ownership-lending and managed-window zero-copy model; encrypted streams use double-buffer-free in-place encryption/decryption with kernel offloading support; the request engine employs inline site keys and word-width vector scanning.

## Leistungstests

Gegen `tokio`, `smol`, `compio`, `monoio` sowie diverse Kanal-, Warteschlangen- und Pufferbibliotheken auf 11 physischen Maschinen verglichen – abdeckend Linux (x86_64, aarch64), macOS und Windows, insgesamt 100 vergleichbare Szenarien.

Geometrisches Mittel der Beschleunigung gegenüber dem besten Konkurrenten (Wert > 1 = hio ist schneller):

| Plattform | Hosts | Beschleunigung |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Synchronisationsprimitiven, DNS-Auflösung, Signale, Timer und Task-Spawning führen deutlich; Netzwerkecho mit kleinen Paketen und Slot-Tabellen liegen noch zurück – Differenz und Verbesserungspositionen sind in [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) dokumentiert. Kategorisierter Gesamtüberblick, Szenario-für-Szenario-Vergleich und Details pro Maschine im [Benchreport](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Schichtweise Paketstruktur

Das Projekt umfasst 31 Workspace-Mitglieder: 30 Kern-Crates in den sechs Schichten und der POSIX-Basisschicht sowie `hio_bench`, eine Benchmark-Suite für den Vergleich verschiedener Runtimes.

1. Vertragsschicht: `hio_trait` (Pufferzerlegungsprotokoll, Hardwaretopologie, kernübergreifendes Aufwecken und orthogonale Treiber-Traits).
2. Fundamentschicht: `hio_slab` (intrusive verkettete Listen und Mikroseiten-Slot-Tabellen), `hio_buf` (Rohzeiger-Zerlegung, nicht atomare Slice-Puffer, fünfstufige Speicherpools und allgemeine Stream-Kombinatoren), `hio_queue` (prozessübergreifende sperrenfreie Shared-Memory-Ringe, Seqlock-Slot-Tabellen und adressbasierte Warte-Synchronisation).
3. POSIX-Basisschicht: `hio_posix` (POSIX-Kapselung für die Linux- und macOS-Backends), `hio_linux_sys` (Systemprimitive für die beiden Linux-Ereignisschleifen), `hio_fsblock` (Engine für blockierende Dateioperationen), `hio_reactor` (Readiness-Engine für die beiden POSIX-Ereignisschleifen).
4. Backend-Schicht: `hio_uring` (direkte Anbindung an `io_uring`-Ringe ohne zusätzliche Kapselung), `hio_linux` (automatische Anpassung an `io_uring` und `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, das rein speicherinterne, deterministische Backend für Chaostests `hio_mock` und das Bare-Metal-Backend `hio_bare`.
5. Scheduler-Schicht: `hio_exec` (Single-Core-Ereignisschleife und verzögert gestarteter Pool für blockierende Aufgaben), `hio_sync` (inline auf dem Stack gespeicherte Synchronisationsprimitive ohne Heap-Allokationen), `hio_mesh` (kernübergreifendes Kanalnetz mit bedarfsgesteuerter verzögerter Allokation), `hio_chan` (blockierende und asynchrone sperrenfreie Kanäle).
6. Domänenschicht: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` und `hio_req`.
7. Fassadenschicht: `hio_macro` (prozedurale Makros ohne Abhängigkeiten, ausschließlich auf Basis der Standardbibliothek) und die statisch zusammengesetzte Top-Level-Fassade `hio`.
8. Benchmark-Suite: `hio_bench` (Benchmarks zum Vergleich verschiedener Runtimes).

## Verwendung und Schnittstellen

Zur Aufgabenzerlegung und Architekturevolution siehe [issue](https://atomgit.com/net3/hio/tree/main/issue). Der Paketname des Fassadenpakets ist `hio`, der Bibliotheksname ist `hio`.

Die Facade aktiviert standardmäßig nur `macro`; das folgende Single-Core-Beispiel erfordert die Aktivierung des `req`-Features (zieht `tcp`, `dns`, `tls`, `fs` implizit mit), das Multi-Core-Beispiel erfordert `tcp`.

Minimales Single-Core-Beispiel:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Client erstellen und HTTPS-Anfrage senden, kompletten Response-Body lesen
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Symmetrisches Multi-Core-Listen-Beispiel (null Cross-Core-Queue-Overhead):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Listen-Adresse binden und wiederverwenden
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Empfang im verwalteten Fenster, dann Zero-Copy-Rückgabe
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
