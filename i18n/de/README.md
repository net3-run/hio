# hio

Cross-Platform, per-core single-threaded, low-memory async runtime, designed specifically for storage engines and multi-path network transport.

Each execution core runs a private event loop and memory pool independently; the hot path eliminates atomic operations and lock contention, and idle physical memory is automatically returned to the OS after high-concurrency bursts subside.

## Leistungstests

Nativ kompiliert auf 11 physischen Maschinen und auf denselben Maschinen mit `tokio`, `smol`, `compio`, `monoio` sowie verschiedenen Bibliotheken für Kanäle, Warteschlangen und Bytepuffer verglichen; abgedeckt sind Linux (x86_64, aarch64), macOS und Windows, insgesamt 103 vergleichbare Szenarien. Der geometrisch gemittelte Speedup über alle Szenarien beträgt ×1.4 (Werte größer als 1 bedeuten, dass hio schneller ist):

| Plattform | Anzahl der Hosts | Geometrisch gemittelter Speedup |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Synchronisationsprimitiven (×6,6), Domainname-Auflösung (×4,4), Timer (×3,8), Signale (×3) und Task-Ableitung (×2,6) liegen vorne, Kanäle, Netzwerk und Request-Client haben das Baseline-Niveau (×1) erreicht, einzig die Slot-Tabelle (×0,7) liegt noch zurück. Die Verbesserungen sind im [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) dokumentiert. Den kategorisierten Überblick, den Szenenvergleich und die Einzelheiten je Instanz finden Sie im [Benchmark-Bericht](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Kernmerkmale

- Einkern-Scheduling: 56-Byte-Bias-Zählungs-Aufgabenkopf, 2-kB-fester Bereitschaftsring in Kombination mit invasiver Overflow-Linkedlist, 4-kB-Bitmap-basiertes hierarchisches Time Wheel, Resident Memory unter 64 KB pro Kern, null atomare Instruktionen auf dem Hot Path.
- Elastische Rückgabe von physischen Seiten: Die zweistufige Bitmap-Slot-Tabelle für 4-KB-Mikroseiten, in Kombination mit dem null-Diskriminanten-`PagedGenSlab` und einer monotonen Generationsschranke, schützt vor Fehltreffern; der fünfstufige, seitenaligierte Pufferpool gibt physischen Speicher automatisch nach gleitendem Pegel zurück. In Verbindung mit dem eigenständigen Crate `hio_idle` belegt unter Linux jede der 20.000 idle TCP-Verbindungen nur 15 Byte Heap (insgesamt 311,2 KiB Heap-Speicher; siehe [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) und [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Native Treiber für alle Plattformen: Linux verwendet auf modernen Kerneln (5.1+) standardmäßig `io_uring` und behält Kernel-Offloading bei, wechselt auf älteren Kerneln oder in eingeschränkten Containern automatisch zu `epoll`, wobei sich das Backend mit `RuntimeBuilder::backend` / `Backend` oder `HIO_LINUX_BACKEND` festlegen und mit `Runtime::backend()` das tatsächlich verwendete Backend abfragen lässt; macOS passt sich an Serviceklassen für Performance- und Effizienzkerne sowie an Ereignis-Byte-Hinweise an; Windows kombiniert Zero-Byte-Liveness-Prüfungen mit einem threadlosen E/A-Ring. Jede Plattform wird separat paketiert und isoliert kompiliert.
- Plattformadaptive Optimierung: Beim Build werden Energiesparbetrieb, cgroup-CPU-Kontingente und lokale NUMA-Knoten erkannt, woraufhin automatisch auf Interrupt-Warten umgestellt, Kernel-Polling-Threads vermieden und Ringwarteschlangen auf dem lokalen Knoten allokiert werden; blockierende Threads werden je nach Plattform herabgestuft (Hintergrund-Serviceklasse unter macOS, EcoQoS unter Windows, Beschränkung auf den Effizienzkern-Satz unter Linux), und diese Anpassungen lassen sich mit `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` und `HIO_NO_NUMA_LOCAL` überschreiben.
- Orthogonal capability slicing: network transport, streaming, datagrams, local domain sockets, file I/O, DNS resolution, encrypted transport, and hypertext requests are fully decoupled; enable features on demand with zero compile-time overhead for unused modules.
- Pure ownership lending: the full stack is built on an ownership-lending and managed-window zero-copy model; encrypted streams use double-buffer-free in-place encryption/decryption with kernel offloading support; the request engine employs inline site keys and word-width vector scanning.

## Schichtweise Paketstruktur

Das Projekt umfasst 33 Workspace-Mitglieder: 30 Kern-Crates, verteilt auf sieben Gruppen – Vertrag, Fundament, POSIX-Basis, Backend, Scheduler, Domäne und Facade – sowie die Runtimeübergreifende Benchmark-Suite `hio_bench`, das unabhängige Idle-Memory-Vergleichs-Benchmark `hio_bench_mem` und das Ctrl+C-Adapter-Paket `hio_ctrl_c`.

1. Vertragsschicht: `hio_trait` (Pufferzerlegungsprotokoll, Hardwaretopologie, kernübergreifendes Aufwecken und orthogonale Treiber-Traits).
2. Fundamentschicht: `hio_slab` (intrusive verkettete Listen und Mikroseiten-Slot-Tabellen), `hio_buf` (Rohzeiger-Zerlegung, nicht atomare Slice-Puffer, fünfstufige Speicherpools und allgemeine Stream-Kombinatoren), `hio_queue` (prozessübergreifende sperrenfreie Shared-Memory-Ringe, Seqlock-Slot-Tabellen und adressbasierte Warte-Synchronisation).
3. POSIX-Basisschicht: `hio_posix` (eine von den Linux- und macOS-Backends gemeinsam genutzte POSIX-Kapselung), `hio_linux_sys` (von den beiden Linux-Ereignisschleifen gemeinsam genutzte Systemprimitive), `hio_fsblock` (blockierende Datei-Engine; mit `fs_driver_impl!` werden Dateitreiber-Weiterleitungen generiert), `hio_reactor` (gemeinsame Readiness-Engine der beiden POSIX-Ereignisschleifen; mit `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` und `uds_driver_impl!` werden Socket-Treiber-Weiterleitungen generiert).
4. Backend-Schicht: `hio_uring` (direkter Zugriff auf den `io_uring`-Ring ohne Wrapper; Multishot-Waiter teilen sich die `multishot`-Zustandsmaschine), `hio_linux` (automatische Anpassung an `io_uring` und `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, das vollständig speicherinterne, deterministische Backend für Chaos-Tests `hio_mock` und das Bare-Metal-Backend `hio_bare`. Die Socket- und Dateitreiber von `hio_epoll` und `hio_mac` werden von Makros der Basisschicht generiert, sodass nur Ereignisschleifen, öffentliche Handles und plattformspezifische Systemaufrufe verbleiben.
5. Scheduler-Schicht: `hio_exec` (Single-Core-Ereignisschleife und verzögert gestarteter Pool für blockierende Aufgaben), `hio_sync` (inline auf dem Stack gespeicherte Synchronisationsprimitive ohne Heap-Allokationen), `hio_mesh` (kernübergreifendes Kanalnetz mit bedarfsgesteuerter verzögerter Allokation), `hio_chan` (blockierende und asynchrone sperrenfreie Kanäle).
6. Domänenschicht: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` und `hio_req`.
7. Facade-Schicht: `hio_macro` (Verfahrensmakro auf Basis der reinen Standardbibliothek ohne externe Abhängigkeiten) und die Top-Level-Statik-Assemblage-Facade `hio` (Paket- und Library-Name jeweils `hio`; interne Tuning- und Wiring-Symbole werden per `#[doc(hidden)]` kapsuliert, die `idle-poll`-Feature liegt ausschließlich in dieser Facade-Schicht).
8. Adapterschicht: `hio_ctrl_c` (ein Polling-Latch für `Ctrl+C` auf Basis der Fassade, das das `signal`-Feature von `hio` voraussetzt).
9. Benchmark-Suite: `hio_bench` (Runtimeübergreifende Performance-Benchmarks) und `hio_bench_mem` (Isolierte Idle-Connection-Memory-Belege in einem separaten Prozess).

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

### Neue Schnittstelle

Die `hio::tcp`-Fassade bietet neue Bequemlichkeitsfunktionen auf Basis des aktuellen Kernels, die das manuelle Erstellen von `NetCore` entfallen lassen:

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

- `listen` / `listen_reused`: Bindet eine Hörlaufadresse am aktuellen Laufzeitkern; Letzteres aktiviert die Adresswiederverwendung.
- `connect`: Verbindet zu einer numerischen Adresse.
- `connect_host`: Direkte Verbindung zu IP-Literalen; Domainnamen werden per A/AAAA-Wechselauflösung aufgelöst und für jede Adresse gestaffelt im Rennen ausgetragen – eine fehlerhafte Adressfamilie oder eine tote Adresse kostet lediglich einen Bruchteil eines RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: Liefert den threadlokalen Resolver des aktuellen Kernels.

Zwei neue Schnittstellen auf der Puffer- und Dateiseite:

- `hio::buf::ReadRentExt::append(buf)`: Liest direkt in die verbleibende Kapazität eines `Vec` ein und verlängert dessen Länge; bei null freier Kapazität wird `Ok(0)` zurückgegeben, ohne Zwischenzuweisungen.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: Positioniertes Schreiben wechselt zu einem geteilten Receiver; Backends übermitteln mit expliziten Offsets, und Schreibvorgänge auf nicht überlappenden Intervallen können parallel in Bearbeitung sein.

Für die `Ctrl+C` / `SIGTERM`-Abfrage siehe das eigenständige Crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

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
