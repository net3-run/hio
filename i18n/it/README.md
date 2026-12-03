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

Le primitive di sincronizzazione (×6.6), la risoluzione dei nomi di dominio (×4.4), i timer (×3.8), i segnali (×3) e lo spawn di task (×2.6) sono in vantaggio; i canali, la rete e il client di richiesta hanno raggiunto la baseline (×1); solo la tabella dei slot (×0.7) è ancora indietro. Le voci di miglioramento sono documentate in [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Per il riepilogo per categoria, il confronto scenario per scenario e il dettaglio per istanza, consultare il [rapporto di valutazione](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Caratteristiche principali

- Pianificazione a singola core: header di task a conteggio con offset di 56 byte, anello di pronto fisso da 2 KB con lista di overflow intrusiva, ruota temporale a gerarchia con bitmap da 4 KB, memoria residente a singola core inferiore a 64 KB, zero istruzioni atomiche sul percorso critico.
- Reclamo elastico della memoria fisica: tabella a slot con bitmaps a doppio livello per micro-pagine da 4 KB, abbinata a `PagedGenSlab` senza discriminante e a un limite inferiore monotono delle generazioni per evitare falsi positivi; cinque livelli di pool di buffer allineati alla pagina restituiscono automaticamente la memoria fisica in base a un livello di scorrimento; in combinazione con il crate indipendente `hio_idle`, su Linux 20.000 connessioni TCP inattive richiedono solo 15 byte di heap per connessione (311,2 KiB di heap totale, cfr. [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) e [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Driver nativi per tutte le piattaforme: su Linux i kernel moderni (5.1+) utilizzano di default `io_uring` mantenendo l'offload nel kernel; sui kernel più vecchi o nei container limitati si esegue automaticamente il fallback su `epoll`. Il backend può essere specificato tramite `RuntimeBuilder::backend` / `Backend` oppure `HIO_LINUX_BACKEND` e verificato con `Runtime::backend()`; macOS adatta i livelli di servizio dei core grandi e piccoli e le notifiche di byte evento; Windows integra sonde a zero byte e anelli di I/O wireless. Ogni piattaforma è compilata in pacchetti indipendenti e isolati.
- Tuning adattivo alla piattaforma: in fase di build vengono rilevati il basso consumo, la quota CPU cgroup e il nodo NUMA locale; si passa automaticamente all'attesa su interruzione, si evita il thread di polling del kernel e si allocano gli anelli di coda sul nodo locale; i thread bloccanti vengono degradati per piattaforma (macOS: livello di servizio in background, Windows: EcoQoS, Linux: limitati all'insieme di core a basso consumo). Sovrascrivibile con `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Slicing ortogonale delle capacità: base di rete, trasferimento a flusso, datagrammi, socket di dominio locale, lettura/scrittura file, risoluzione DNS, trasferimento cifrato e richieste HTTP sono mutuamente disaccoppiati; le funzionalità si abilitano on-demand e i moduli non abilitati hanno zero costo di compilazione.
- Proprietà puramente in prestito: l'intero stack si basa su un modello zero-copy a proprietà in prestito e finestre gestite; i flussi cifrati usano cifratura/decifratura in-place senza doppio buffer con supporto a offloading in kernel, e il motore di richieste adotta chiavi di sito inline e scansione vettoriale a larghezza di parola.

## Struttura dei pacchetti a strati

Il progetto comprende 33 membri del workspace: 30 crate core suddivisi in sette gruppi (contratti, fondamenta, base POSIX, backend, scheduling, dominio e facciata), oltre alla suite di valutazione cross-runtime `hio_bench`, al benchmark indipendente di confronto della memoria inattiva `hio_bench_mem` e al pacchetto di adattamento Ctrl+C `hio_ctrl_c`.

1. Livello di contratto: `hio_trait` (protocollo di decomposizione dei buffer, topologia hardware, risveglio cross-core e traits di driver ortogonali).
2. Livello di base: `hio_slab` (liste invadenti e tabelle di slot per micro-pagine), `hio_buf` (decomposizione di puntatori nudi, buffer di slice non atomiche, pool di memoria a cinque livelli e combinatori di flusso generici), `hio_queue` (anelli di memoria condivisa senza lock interprocesso, tabelle di slot a sequenza-locks e sincronizzazione in attesa di indirizzo).
3. Livello di base POSIX: `hio_posix` (incapsulamento POSIX condiviso dai backend Linux e macOS), `hio_linux_sys` (primitive di sistema condivise dai due loop di eventi Linux), `hio_fsblock` (motore file in blocking, genera il forwarding del driver file tramite `fs_driver_impl!`), `hio_reactor` (motore di readiness condiviso dai due loop di eventi POSIX, genera il forwarding dei driver socket tramite `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` e `uds_driver_impl!`).
4. Livello backend: `hio_uring` (connessione diretta agli anelli `io_uring` senza incapsulamento, i watcher multishot condividono la macchina a stati `multishot`), `hio_linux` (adattamento automatico tra `io_uring` e `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, il backend per test di caos deterministici in memoria pura `hio_mock` e il backend bare-metal `hio_bare`. I driver socket e file di `hio_epoll` e `hio_mac` sono generati dalle macro del livello di base; rimangono solo il loop di eventi, i handle pubblici e le syscall della piattaforma.
5. Livello di scheduling: `hio_exec` (ciclo di eventi su singolo core e pool di thread bloccanti con avvio pigro), `hio_sync` (primitive di sincronizzazione con inlining in stack e allocazione zero in heap), `hio_mesh` (griglia di canali cross-core con allocazione pigra on-demand), `hio_chan` (canali senza lock, sia bloccanti che asincroni).
6. Livello di dominio: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` e `hio_req`.
7. Livello di facciata: `hio_macro` (macro procedurali con dipendenze zero, solo stdlib) e la facciata di assemblaggio statico di livello superiore `hio` (nome del pacchetto e nome della libreria entrambi `hio`, i simboli di tuning e wiring interni sono racchiusi con `#[doc(hidden)]`, la feature `idle-poll` è mantenuta solo in questo livello di facciata).
8. Livello di adattamento: `hio_ctrl_c` (latch di polling per `Ctrl+C` sopra la facade, che dipende dalla feature `signal` di `hio`).
9. Suite di valutazione: `hio_bench` (benchmark di prestazioni cross-runtime) e `hio_bench_mem` (dimostrazione della memoria delle connessioni inattive in processo isolato).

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

### Nuova interfaccia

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
- `connect_host`: connessione diretta ai letterali IP; i nomi di dominio vengono risolti alternando A/AAAA e gli indirizzi vengono provati con una gara sfalsata, così una famiglia non funzionante o un indirizzo irraggiungibile comporta la perdita di soltanto una frazione di RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: restituiscono il resolver thread-local del core corrente.

Per buffer e file sono state aggiunte due interfacce:

- `hio::buf::ReadRentExt::append(buf)`: legge direttamente nella capacità residua di un `Vec` ed estende la lunghezza; se la capacità disponibile è zero, restituisce `Ok(0)` senza allocazioni intermedie.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: la scrittura posizionale passa a un receiver condiviso; il backend invia l'operazione con un offset esplicito e le scritture su più intervalli disgiunti possono essere contemporaneamente in corso.

Per il polling di `Ctrl+C` / `SIGTERM`, vedere il crate indipendente [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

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
