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

Synchronisationsprimitiven (×6,6), Domainnamenaufösung (×4,4), Timer (×3,8), Signale (×3) und Task-Derivierung (×2,6) führen an; Kanäle, Netzwerk und Request-Clients haben den Baseline-Wert erreicht (×1), lediglich die Slot-Tabelle (×0,7) bleibt zurück. Verbesserungspositionen sind in [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) dokumentiert. Kategorisierte Zusammenfassungen, Szenenvergleiche und Details pro Rechner siehe [Bench-Bericht](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Kernmerkmale

- Einkern-Scheduling: 56-Byte-Bias-Zählungs-Aufgabenkopf, 2-kB-fester Bereitschaftsring in Kombination mit invasiver Overflow-Linkedlist, 4-kB-Bitmap-basiertes hierarchisches Time Wheel, Resident Memory unter 64 KB pro Kern, null atomare Instruktionen auf dem Hot Path.
- Elastische physische Seitenerholung: Die 4-KB-Mikroseiten-Bitmap-Slot-Tabelle in zwei Schichten zusammen mit der diskriminierungsfreien `PagedGenSlab` und einer monotonen Generationsobergrenze verhindern Fehltreffer; fünfstufige seitenbündige Pufferpools geben physischen Speicher anhand gleitender Wasserstände automatisch zurück. In Kombination mit dem `idle`-Modul von `hio_tcp` belegt jede der 20.000 inaktiven TCP-Verbindungen auf Linux lediglich 15 Byte Heap (insgesamt 311,2 KiB Heap-Speicher, Details in [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) und [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Native Treiber für alle Plattformen: Linux verwendet auf modernen Kerneln (5.1+) standardmäßig `io_uring` und behält Kernel-Offloading bei, wechselt auf älteren Kerneln oder in eingeschränkten Containern automatisch zu `epoll`, wobei sich das Backend mit `RuntimeBuilder::backend` / `Backend` oder `HIO_LINUX_BACKEND` festlegen und mit `Runtime::backend()` das tatsächlich verwendete Backend abfragen lässt; macOS passt sich an Serviceklassen für Performance- und Effizienzkerne sowie an Ereignis-Byte-Hinweise an; Windows kombiniert Zero-Byte-Liveness-Prüfungen mit einem threadlosen E/A-Ring. Jede Plattform wird separat paketiert und isoliert kompiliert.
- Plattformadaptive Optimierung: Beim Build werden Energiesparbetrieb, cgroup-CPU-Kontingente und lokale NUMA-Knoten erkannt, woraufhin automatisch auf Interrupt-Warten umgestellt, Kernel-Polling-Threads vermieden und Ringwarteschlangen auf dem lokalen Knoten allokiert werden; blockierende Threads werden je nach Plattform herabgestuft (Hintergrund-Serviceklasse unter macOS, EcoQoS unter Windows, Beschränkung auf den Effizienzkern-Satz unter Linux), und diese Anpassungen lassen sich mit `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` und `HIO_NO_NUMA_LOCAL` überschreiben.
- Orthogonal capability slicing: network transport, streaming, datagrams, local domain sockets, file I/O, DNS resolution, encrypted transport, and hypertext requests are fully decoupled; enable features on demand with zero compile-time overhead for unused modules.
- Pure ownership lending: the full stack is built on an ownership-lending and managed-window zero-copy model; encrypted streams use double-buffer-free in-place encryption/decryption with kernel offloading support; the request engine employs inline site keys and word-width vector scanning.

## Schichtweise Paketstruktur

Der Workspace ist nach Abhängigkeitsrichtung in Ebenen gegliedert: Vertrag, Basis, POSIX-Fundament, Backend, Scheduler, Domäne und Protokolle, Anwendungen, Fassade – zusätzlich eine Cross-Runtime-Bench-Suite. Jede Ebene hängt ausschließlich von unteren Ebenen ab; Mitglieder lassen sich unabhängig veröffentlichen.

1. Vertragsschicht: `hio_trait` (Pufferzerlegungsprotokoll, Hardwaretopologie, kernübergreifendes Aufwecken und orthogonale Treiber-Traits).
2. Fundamentschicht: `hio_slab` (intrusive verkettete Listen und Mikroseiten-Slot-Tabellen), `hio_buf` (Rohzeiger-Zerlegung, nicht atomare Slice-Puffer, fünfstufige Speicherpools und allgemeine Stream-Kombinatoren), `hio_queue` (prozessübergreifende sperrenfreie Shared-Memory-Ringe, Seqlock-Slot-Tabellen und adressbasierte Warte-Synchronisation).
3. POSIX-Basisschicht: `hio_posix` (eine von den Linux- und macOS-Backends gemeinsam genutzte POSIX-Kapselung), `hio_linux_sys` (von den beiden Linux-Ereignisschleifen gemeinsam genutzte Systemprimitive), `hio_fsblock` (blockierende Datei-Engine; mit `fs_driver_impl!` werden Dateitreiber-Weiterleitungen generiert), `hio_reactor` (gemeinsame Readiness-Engine der beiden POSIX-Ereignisschleifen; mit `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` und `uds_driver_impl!` werden Socket-Treiber-Weiterleitungen generiert).
4. Backend-Schicht: `hio_uring` (direkter Zugriff auf den `io_uring`-Ring ohne Wrapper; Multishot-Waiter teilen sich die `multishot`-Zustandsmaschine), `hio_linux` (automatische Anpassung an `io_uring` und `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, das vollständig speicherinterne, deterministische Backend für Chaos-Tests `hio_mock` und das Bare-Metal-Backend `hio_bare`. Die Socket- und Dateitreiber von `hio_epoll` und `hio_mac` werden von Makros der Basisschicht generiert, sodass nur Ereignisschleifen, öffentliche Handles und plattformspezifische Systemaufrufe verbleiben.
5. Scheduler-Schicht: `hio_exec` (Single-Core-Ereignisschleife und verzögert gestarteter Pool für blockierende Aufgaben), `hio_sync` (inline auf dem Stack gespeicherte Synchronisationsprimitive ohne Heap-Allokationen), `hio_mesh` (kernübergreifendes Kanalnetz mit bedarfsgesteuerter verzögerter Allokation), `hio_chan` (blockierende und asynchrone sperrenfreie Kanäle).
6. Domänen- und Protokollebene: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` und `hio_req` sowie das von Client und Server gemeinsam genutzte `hio_http_base` (die von HTTP/1.1, HTTP/2 und HTTP/3 gemeinsam verwendete Feldgrammatik, Huffman und Präfixganzzahlen), `hio_h2` (HPACK, RFC-9113-Frame-Codec und Single-Core-Generation-Broadcast-Gate) und `hio_http1` (SIMD-Steuerbyte-Scanning, RFC-9110-Token-Tabelle, Feldzeilenaufteilung, Pre-Read-Fenster und Chunked-Decoding).
7. Anwendungsebene: `hio_srv` (HTTP/1.1-, HTTP/2- und HTTP/3-Server), `hio_srv_mw` (universelle HTTP-Middleware: vertrauenswürdige Client-IP, CORS, Request-Body-Größenbegrenzung und Request-Dauer), `hio_restart` (unterbrechungsfreier Listening-Handover und eBPF-Traffic-Steuerung), `hio_quic` (QUIC-Transport), `hio_quic_dcid` (QUIC Target Connection ID-Layout, gemeinsam von User-Space-Stack und eBPF-Restart-Routing genutzt), `hio_h3` (HTTP/3 und QPACK), `hio_api_core` (Single-Core icode-RPC-Kern), `hio_api_cookie` (Device-Cookie-Middleware und -Extraktor), `hio_api_captcha` (Captcha-Retry-Credential-Extraktor), `hio_api_gen` (makrolose API-Scan und Codegenerierung), `hio_cert` (Single-Core dynamischer Zertifikat-Cache) und `hio_cert_trait` (Zertifikat-Ladevertrag).
8. Fassadenebene: `hio_macro` (reine Standard-Library, null Abhängigkeiten, prozedurales Makro) und die Top-Level statische Assembly-Fassade `hio` (Paket- und Library-Name beide `hio`, interne Tuning- und Wiring-Symbole über `#[doc(hidden)]` gekapselt).
9. Benchmark-Suite: `hio_bench` (Runtimeübergreifende Performance-Benchmarks) und `hio_bench_mem` (Isolierte Idle-Connection-Memory-Belege in einem separaten Prozess).

## Verwendung und Schnittstellen

Zur Aufgabenzerlegung und Architekturevolution siehe [issue](https://atomgit.com/net3/hio/tree/main/issue). Der Paketname des Fassadenpakets ist `hio`, der Bibliotheksname ist `hio`.

Die Fassade aktiviert standardmäßig `macro`, `epoll`, `uring`; das folgende Single-Core-Beispiel erfordert das `req`-Feature (implizit mitbringt `tcp`, `dns`, `tls`, `fs`), das Multi-Core-Beispiel erfordert `tcp`.

Die Fassade stellt darüber hinaus `hio::slab` als generische Slot-Tabelle, `hio::http` für die Wire-Format-Grammatik und den Codec sowie `hio::mock` als deterministisches Test-Backend bereit; Protokollimplementierungen und Tests sind direkt wiederverwendbar, ohne die unterliegenden Pakete direkt anzubinden.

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

### Komfortschnittstelle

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
- `connect_host` (erfordert `dns`-Feature): IP-Literal-Verbindung; Domains werden per A/AAAA alternierend aufgelöst und pro Adresse gestaffelt im Racing-Modus verbunden – defekte Familien oder tote Adressen kosten lediglich einen Bruchteil eines RTT.
- `hio::current_resolver` / `hio::try_current_resolver`: Zugriff auf den In-Thread-Resolver des aktuellen Cores.

Komfortschnittstellen für Puffer und Dateien:

- `hio::buf::ReadRentExt::append(buf)`: Liest direkt in die verbleibende Kapazität eines `Vec` ein und verlängert dessen Länge; bei null freier Kapazität wird `Ok(0)` zurückgegeben, ohne Zwischenzuweisungen.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: Positioniertes Schreiben wechselt zu einem geteilten Receiver; Backends übermitteln mit expliziten Offsets, und Schreibvorgänge auf nicht überlappenden Intervallen können parallel in Bearbeitung sein.

Symmetrisches Multi-Core-Listen-Beispiel (null Cross-Core-Queue-Overhead):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Listen-Adresse binden und wiederverwenden
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Verwaltetes Fenster empfangen, dann unverändert zurückschreiben (`write` adaptiert Zero-Copy an die Payload-Größe)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
