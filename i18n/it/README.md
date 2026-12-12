# hio

Runtime asincrono a basso consumo di memoria, un thread per core, cross-platform, progettato specificamente per storage engine e trasporto di rete multipath.

Ogni core di esecuzione fa girare in modo indipendente un proprio event loop e un pool di memoria; il percorso caldo elimina operazioni atomiche e contention di lock e, una volta rientrata la punta di picco di concorrenza, restituisce automaticamente la memoria fisica inattiva al sistema operativo.

## Benchmark delle prestazioni

Compilazione nativa su 11 macchine reali, confronto sulla stessa macchina con `tokio`, `smol`, `compio`, `monoio` e diverse librerie di canali, code e buffer di byte, con copertura di Linux (x86_64, aarch64), macOS e Windows, per un totale di 103 scenari confrontabili. Il fattore di accelerazione medio geometrico su tutti gli scenari è ×1.4 (valori > 1 indicano che hio è più veloce):

| Piattaforma | Numero di host | Rapporto di accelerazione media geometrica |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Le primitive di sincronizzazione (×6.6), la risoluzione dei nomi di dominio (×4.4), i timer (×3.8), i segnali (×3) e la derivazione di task (×2.6) sono in vantaggio; canali, rete e client di richiesta hanno raggiunto il benchmark (×1), mentre solo la tabella degli slot (×0.7) resta indietro. Le voci di miglioramento sono registrate in [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Per il riepilogo per categoria, il confronto per scenario e i dettagli per sottosistema, consultare [Report di valutazione](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Caratteristiche principali

- Pianificazione a singola core: header di task a conteggio con offset di 56 byte, anello di pronto fisso da 2 KB con lista di overflow intrusiva, ruota temporale a gerarchia con bitmap da 4 KB, memoria residente a singola core inferiore a 64 KB, zero istruzioni atomiche sul percorso critico.
- Recupero elastico delle pagine fisiche: una tabella degli slot a bitmap a due livelli per micro-pagine da 4 KB abbinata a `PagedGenSlab` senza discriminanti, con limite inferiore monotono per generazione per prevenire falsi positivi; un pool di buffer con cinque livelli di allineamento a pagina restituisce automaticamente la memoria fisica in base a un livello d'acqua scorrevole; in combinazione con il modulo `idle` di `hio_tcp`, su Linux 20.000 connessioni TCP inattive occupano solo 15 byte per connessione nell'heap (311,2 KiB di memoria heap totale; per i dettagli, consultare [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) e [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Driver nativi per tutte le piattaforme: su Linux i kernel moderni (5.1+) utilizzano di default `io_uring` mantenendo l'offload nel kernel; sui kernel più vecchi o nei container limitati si esegue automaticamente il fallback su `epoll`. Il backend può essere specificato tramite `RuntimeBuilder::backend` / `Backend` oppure `HIO_LINUX_BACKEND` e verificato con `Runtime::backend()`; macOS adatta i livelli di servizio dei core grandi e piccoli e le notifiche di byte evento; Windows integra sonde a zero byte e anelli di I/O wireless. Ogni piattaforma è compilata in pacchetti indipendenti e isolati.
- Tuning adattivo alla piattaforma: in fase di build vengono rilevati il basso consumo, la quota CPU cgroup e il nodo NUMA locale; si passa automaticamente all'attesa su interruzione, si evita il thread di polling del kernel e si allocano gli anelli di coda sul nodo locale; i thread bloccanti vengono degradati per piattaforma (macOS: livello di servizio in background, Windows: EcoQoS, Linux: limitati all'insieme di core a basso consumo). Sovrascrivibile con `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Slicing ortogonale delle capacità: base di rete, trasferimento a flusso, datagrammi, socket di dominio locale, lettura/scrittura file, risoluzione DNS, trasferimento cifrato e richieste HTTP sono mutuamente disaccoppiati; le funzionalità si abilitano on-demand e i moduli non abilitati hanno zero costo di compilazione.
- Proprietà puramente in prestito: l'intero stack si basa su un modello zero-copy a proprietà in prestito e finestre gestite; i flussi cifrati usano cifratura/decifratura in-place senza doppio buffer con supporto a offloading in kernel, e il motore di richieste adotta chiavi di sito inline e scansione vettoriale a larghezza di parola.

## Struttura dei pacchetti a strati

Lo spazio di lavoro è stratificato in base alla direzione delle dipendenze: contratto, fondamenta, base POSIX, backend, pianificazione, dominio e protocollo, applicazione e interfaccia; è inoltre presente una suite di valutazione cross-runtime. Ogni livello dipende esclusivamente dal livello sottostante e i suoi membri possono essere rilasciati indipendentemente.

1. Livello di contratto: `hio_trait` (protocollo di decomposizione dei buffer, topologia hardware, risveglio cross-core e traits di driver ortogonali).
2. Livello di base: `hio_slab` (liste invadenti e tabelle di slot per micro-pagine), `hio_buf` (decomposizione di puntatori nudi, buffer di slice non atomiche, pool di memoria a cinque livelli e combinatori di flusso generici), `hio_queue` (anelli di memoria condivisa senza lock interprocesso, tabelle di slot a sequenza-locks e sincronizzazione in attesa di indirizzo).
3. Livello di base POSIX: `hio_posix` (incapsulamento POSIX condiviso dai backend Linux e macOS), `hio_linux_sys` (primitive di sistema condivise dai due loop di eventi Linux), `hio_fsblock` (motore file in blocking, genera il forwarding del driver file tramite `fs_driver_impl!`), `hio_reactor` (motore di readiness condiviso dai due loop di eventi POSIX, genera il forwarding dei driver socket tramite `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` e `uds_driver_impl!`).
4. Livello backend: `hio_uring` (connessione diretta agli anelli `io_uring` senza incapsulamento, i watcher multishot condividono la macchina a stati `multishot`), `hio_linux` (adattamento automatico tra `io_uring` e `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, il backend per test di caos deterministici in memoria pura `hio_mock` e il backend bare-metal `hio_bare`. I driver socket e file di `hio_epoll` e `hio_mac` sono generati dalle macro del livello di base; rimangono solo il loop di eventi, i handle pubblici e le syscall della piattaforma.
5. Livello di scheduling: `hio_exec` (ciclo di eventi su singolo core e pool di thread bloccanti con avvio pigro), `hio_sync` (primitive di sincronizzazione con inlining in stack e allocazione zero in heap), `hio_mesh` (griglia di canali cross-core con allocazione pigra on-demand), `hio_chan` (canali senza lock, sia bloccanti che asincroni).
6. Livello di dominio e protocollo: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` e `hio_req`, nonché i moduli condivisi tra client e server `hio_http_base` (sintassi dei campi, Huffman e interi prefissati comuni a HTTP/1.1, HTTP/2 e HTTP/3), `hio_h2` (HPACK, codifica/decodifica dei frame RFC 9113 e gate di broadcast generazionale single-core) e `hio_http1` (scansione dei byte di controllo via SIMD, tabella token RFC 9110, suddivisione delle righe dei campi, finestra di prelettura e decodifica chunked).
7. Livello applicativo: `hio_srv` (server HTTP/1.1, HTTP/2 e HTTP/3), `hio_srv_mw` (middleware HTTP generico: IP client attendibili, CORS, limite alla dimensione del corpo della richiesta e tempo di elaborazione della richiesta), `hio_restart` (passaggio di ascolto senza interruzioni e smistamento tramite eBPF), `hio_quic` (trasporto QUIC), `hio_quic_dcid` (layout dell'ID di connessione di destinazione QUIC, condiviso tra stack in user space e routing di riavvio eBPF), `hio_h3` (HTTP/3 e QPACK), `hio_api_core` (nucleo RPC icode mononucleo), `hio_api_cookie` (middleware ed estrattore per cookie del dispositivo), `hio_api_captcha` (estrattore di credenziali per il riesame del captcha), `hio_api_gen` (scansione delle API senza macro e generazione di codice), `hio_cert` (cache dinamica di certificati mononucleo) e `hio_cert_trait` (contratto per il caricamento dei certificati).
8. Livello interfaccia: `hio_macro` (macro procedurali puramente basate sulla libreria standard, senza dipendenze) e l'interfaccia di assemblaggio statico di alto livello `hio` (sia il nome del pacchetto che quello della libreria sono `hio`; i simboli di ottimizzazione interna e di collegamento sono nascosti con `#[doc(hidden)]`).
9. Suite di valutazione: `hio_bench` (benchmark di prestazioni cross-runtime) e `hio_bench_mem` (dimostrazione della memoria delle connessioni inattive in processo isolato).

## Utilizzo e interfacce

La scomposizione delle attività e l'evoluzione dell'architettura sono descritte in [issue](https://atomgit.com/net3/hio/tree/main/issue). Il nome del pacchetto facade è `hio`, il nome della libreria è `hio`.

L'interfaccia abilita per impostazione predefinita `macro`, `epoll` e `uring`; l'esempio mononucleo seguente richiede l'attivazione della feature `req` (che include implicitamente `tcp`, `dns`, `tls` e `fs`), mentre l'esempio multinucleo richiede l'attivazione di `tcp`.

La facciata espone inoltre la tabella di slot generica `hio::slab`, la sintassi del formato wire e la codifica/decodifica di `hio::http` e il backend di test deterministico `hio::mock`; le implementazioni di protocollo e i test sono direttamente riutilizzabili, senza la necessità di accedere ai pacchetti sottostanti.

Esempio minimale di esecuzione su singolo core:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Crea il client e avvia una richiesta HTTPS, leggendo il corpo della risposta completo
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Interfacce pratiche

La facade `hio::tcp` introduce funzioni di utilità basate sul core corrente, eliminando la necessità di creare manualmente `NetCore`:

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

- `listen` / `listen_reused`: effettuano il bind dell'indirizzo di ascolto sul core del runtime corrente; la seconda abilita il riutilizzo dell'indirizzo.
- `connect`: si connette a un indirizzo numerico.
- `connect_host` (richiede la feature `dns`): connessione diretta tramite letterali IP; i nomi di dominio vengono risolti in modo alternato A/AAAA con gara sfalsata su ogni indirizzo, in modo che una famiglia difettosa o un indirizzo inattivo comporti solo una frazione di RTT persa.
- `hio::current_resolver` / `hio::try_current_resolver`: ottengono il risolutore per il thread corrente sul nucleo attuale.

Interfacce pratiche per buffer e file:

- `hio::buf::ReadRentExt::append(buf)`: legge direttamente nella capacità residua di un `Vec` ed estende la lunghezza; se la capacità disponibile è zero, restituisce `Ok(0)` senza allocazioni intermedie.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: la scrittura posizionale passa a un receiver condiviso; il backend invia l'operazione con un offset esplicito e le scritture su più intervalli disgiunti possono essere contemporaneamente in corso.

Esempio di ascolto simmetrico su multi-core (zero overhead di coda inter-core):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Legare e riutilizzare l'indirizzo di ascolto
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Ricezione tramite finestra gestita, seguita da riscrittura identica (`write` adatta automaticamente lo zero-copy in base alla dimensione del payload)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
