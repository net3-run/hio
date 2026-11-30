# hio

Runtime asincrono a basso consumo di memoria, un thread per core, cross-platform, progettato specificamente per storage engine e trasporto di rete multipath.

Ogni core di esecuzione fa girare in modo indipendente un proprio event loop e un pool di memoria; il percorso caldo elimina operazioni atomiche e contention di lock e, una volta rientrata la punta di picco di concorrenza, restituisce automaticamente la memoria fisica inattiva al sistema operativo.

## Caratteristiche principali

- Pianificazione a singola core: header di task a conteggio con offset di 56 byte, anello di pronto fisso da 2 KB con lista di overflow intrusiva, ruota temporale a gerarchia con bitmap da 4 KB, memoria residente a singola core inferiore a 64 KB, zero istruzioni atomiche sul percorso critico.
- Ripristino elastico delle pagine fisiche: tabella a slot di doppia bitmappatura per micro-pagine da 4 KB con limite inferiore di generazione monotona per evitare falsi positivi; pool di buffer a allineamento di pagina su cinque livelli che restituisce automaticamente la memoria fisica in base al livello di utilizzo scorrevole; memoria in user space per 100 000 connessioni inattive inferiore a 13 MB.
- Driver nativi per tutte le piattaforme: su Linux i kernel moderni (5.1+) utilizzano di default `io_uring` mantenendo l'offload nel kernel; sui kernel più vecchi o nei container limitati si esegue automaticamente il fallback su `epoll`. Il backend può essere specificato tramite `RuntimeBuilder::backend` / `Backend` oppure `HIO_LINUX_BACKEND` e verificato con `Runtime::backend()`; macOS adatta i livelli di servizio dei core grandi e piccoli e le notifiche di byte evento; Windows integra sonde a zero byte e anelli di I/O wireless. Ogni piattaforma è compilata in pacchetti indipendenti e isolati.
- Tuning adattivo alla piattaforma: in fase di build vengono rilevati il basso consumo, la quota CPU cgroup e il nodo NUMA locale; si passa automaticamente all'attesa su interruzione, si evita il thread di polling del kernel e si allocano gli anelli di coda sul nodo locale; i thread bloccanti vengono degradati per piattaforma (macOS: livello di servizio in background, Windows: EcoQoS, Linux: limitati all'insieme di core a basso consumo). Sovrascrivibile con `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Slicing ortogonale delle capacità: base di rete, trasferimento a flusso, datagrammi, socket di dominio locale, lettura/scrittura file, risoluzione DNS, trasferimento cifrato e richieste HTTP sono mutuamente disaccoppiati; le funzionalità si abilitano on-demand e i moduli non abilitati hanno zero costo di compilazione.
- Proprietà puramente in prestito: l'intero stack si basa su un modello zero-copy a proprietà in prestito e finestre gestite; i flussi cifrati usano cifratura/decifratura in-place senza doppio buffer con supporto a offloading in kernel, e il motore di richieste adotta chiavi di sito inline e scansione vettoriale a larghezza di parola.

## Benchmark delle prestazioni

Confrontato su 11 macchine reali con `tokio`, `smol`, `compio`, `monoio` e varie librerie di canali, code e buffer byte, su Linux (x86_64, aarch64), macOS e Windows, per un totale di 100 scenari confrontabili.

Rapporto di accelerazione medio geometrico rispetto al migliore competitor (valore > 1 indica che hio è più veloce):

| Piattaforma | N. host | Rapporto di accelerazione |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Primitivi di sincronizzazione, risoluzione DNS, segnali, timer e derivazione di task sono nettamente in vantaggio; l'eco di pacchetti di rete di piccole dimensioni e le tabelle a slot restano in ritardo; il gap e le voci di miglioramento sono documentati in [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Sintesi per categoria, confronto scenario per scenario e dettagli per macchina nel [rapporto di benchmark](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Struttura dei pacchetti a strati

Il progetto include 31 membri del workspace: 30 crate core distribuiti su sei livelli e il livello POSIX di base, più la suite di valutazione cross-runtime `hio_bench`.

1. Livello di contratto: `hio_trait` (protocollo di decomposizione dei buffer, topologia hardware, risveglio cross-core e traits di driver ortogonali).
2. Livello di base: `hio_slab` (liste invadenti e tabelle di slot per micro-pagine), `hio_buf` (decomposizione di puntatori nudi, buffer di slice non atomiche, pool di memoria a cinque livelli e combinatori di flusso generici), `hio_queue` (anelli di memoria condivisa senza lock interprocesso, tabelle di slot a sequenza-locks e sincronizzazione in attesa di indirizzo).
3. Livello POSIX di base: `hio_posix` (incapsulamento POSIX condiviso dai backend Linux e macOS), `hio_linux_sys` (primitive di sistema condivise dai due cicli di eventi Linux), `hio_fsblock` (motore di file bloccanti), `hio_reactor` (motore di readiness condiviso dai due cicli di eventi POSIX).
4. Livello backend: `hio_uring` (connettività diretta all'anello `io_uring` senza incapsulamento), `hio_linux` (adattamento automatico tra `io_uring` ed `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, il backend di test di caos deterministico a memoria pura `hio_mock` e il backend bare-metal `hio_bare`.
5. Livello di scheduling: `hio_exec` (ciclo di eventi su singolo core e pool di thread bloccanti con avvio pigro), `hio_sync` (primitive di sincronizzazione con inlining in stack e allocazione zero in heap), `hio_mesh` (griglia di canali cross-core con allocazione pigra on-demand), `hio_chan` (canali senza lock, sia bloccanti che asincroni).
6. Livello di dominio: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` e `hio_req`.
7. Livello di facciata: `hio_macro` (macro procedurali senza dipendenze, solo standard library) e la facciata di assemblaggio statico di livello superiore `hio`.
8. Suite di valutazione: `hio_bench` (benchmarks cross-runtime).

## Utilizzo e interfacce

La scomposizione delle attività e l'evoluzione dell'architettura sono descritte in [issue](https://atomgit.com/net3/hio/tree/main/issue). Il nome del pacchetto facade è `hio`, il nome della libreria è `hio`.

La facciata abilita di default solo `macro`; gli esempi single-core sottostanti richiedono l'feature `req` (che abilita implicitamente `tcp`, `dns`, `tls`, `fs`), mentre gli esempi multi-core richiedono `tcp`.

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

Esempio di ascolto simmetrico su multi-core (zero overhead di coda inter-core):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Legare e riutilizzare l'indirizzo di ascolto
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Ricezione tramite finestra gestita, poi riscrittura identica senza copia
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
