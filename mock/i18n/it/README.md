[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Backend di caos deterministico di hio, che fornisce al loop di eventi a nucleo singolo l'iniezione di guasti riproducibile, un file system e una rete in memoria pura, nonché un orologio a avanzamento manuale. Accorge la提交, la completion, la cancellazione e il reclamation delle operazioni a completamento in un unico loop di test, consentendo di verificare ripetutamente i percorsi di zero-copy, prestito di buffer e reclamation di pagine senza un kernel reale.

## Caratteristiche principali

- Iniezione di guasti a nucleo singolo: tutte le operazioni vengono accodate sul driver della stessa thread; in base al seed vengono iniettati completamenti fuori sequenza, trasferimenti abbreviati, esaurimento del buffer gestito e completamenti tardivi.
- Tabella slot a pagine: `PagedSlab` contiene 64 slot in-flight in pagine da 4 KB; le pagine completamente vuote vengono liberate durante la reclamation periodica o manuale, in base a un livello di guardia a media mobile esponenziale; la reclamation alza `gen_floor`, quindi i completamenti tardivi non colpiranno slot riutilizzati.
- Zero-copy in due fasi: `tcp_send_zc` riceve prima un completamento con `MORE`, il buffer è ancora detenuto dal kernel; successivamente `NOTIF` sveglia la task e restituisce lo stesso blocco; quando la task viene scartata, il token `ManuallyDrop` lascia la proprietà nello slot e la liberazione avviene al arrivo della notifica.
- Backend in memoria pura: `MockFs` memorizza l'albero directory e il contenuto dei file; `MockNet` collega gli endpoint di stream tramite anelli di byte; i datagram supportano invio e ricezione in batch, offload di segmentazione e bit di notifica di congestione esplicita.
- Iniezione di segnali in memoria: `SignalState` mantiene il monitoraggio di `MockSignal` tramite una free list di slot; `inject_signal` e `inject_signal_err` effettuano la consegna in latch e la segnalazione di fault in base alla maschera di bit del segnale; nessun evento va perso tra `await` consecutivi, senza chiamate di sistema né istruzioni atomiche.
- Orologio manuale: `MockClock` non legge l'ora del sistema operativo; viene avanzato a passi dal loop di test e il driver avanza di esattamente un millisecondo a ogni passo.
- Riproducibilità per seed: lo stesso seed di `ChaosCfg` genera la medesima sequenza di guasti; contatori e variazioni di slot e pagine sono confrontabili passo dopo passo.

## Layout dei file

| File                     | Contenuto                                                                                                                |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Esportazioni dei moduli; tutte le interfacce pubbliche sono importate dalla radice del crate.                            |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` e flusso casuale.                                              |
| `src/clock.rs`           | `MockClock` e costante in nanosecondi per millisecondo.                                                                  |
| `src/wake.rs`            | `MockWake`, registro di wake thread-local e identificativo del driver.                                                   |
| `src/signal.rs`          | `SignalState`, `MockSignal` e free list dei slot del segnale.                                |
| `src/topo.rs`            | `MockTopo` e layout fisso a 12 processori.                                                                               |
| `src/fs.rs`              | Albero directory in memoria pura di `MockFs` e handle di `MockFile`.                                                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` e `MockUnboundSock`.                                              |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, code di operazioni e varie task asincrone.                                                 |
| `examples/mock_chaos.rs` | Dimostrazione completa: topologia, zero-copy, cancellazione, file, buffer in prestito, reclamation di pagine e orologio. |

## Uso e interfacce

```rust
//! Drives the deterministic chaos backend on one thread: probes the simulated
//! topology, sends with the two-stage zero-copy path, cancels a future while
//! the kernel still owns its buffer, streams a mock file onto a mock socket,
//! rents managed receive buffers and shrinks the 4KB slot pages.

use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IoDriver, NetDriver, OpenOpt, Placement, Platform,
  SendFileDriver, TcpDriver, Topology,
};

/// Seed of the reproducible fault stream.
const SEED: u64 = 0x5eed_cafe;
/// Payload of the zero-copy demonstration.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Payload written to the mock file.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Payload sent to the managed receive.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nanoseconds in one simulated millisecond.
const NS_PER_MS: u64 = 1_000_000;
/// Slots submitted in the page-shrink demonstration, above two 4KB pages.
const BURST_CNT: usize = 130;

/// Polls `fut` between loop steps until it completes.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// Prints the 12-CPU, two-node topology and one core placement.
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// Runs the two-stage zero-copy send and returns the same buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // First stage: the kernel posts `MORE` and keeps the buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Second stage: `NOTIF` wakes the future and hands the same buffer back.
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// Drops a zero-copy future while the kernel still owns its buffer.
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // The future is gone, yet the slot still owns the buffer.
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// Writes a mock file, reserves space and streams it onto a mock socket.
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(driver, driver.file_open(Path::new("/mock.bin"), opt)).expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// Rents managed receive buffers and tolerates the injected exhaustion.
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// Fills several slot pages, then returns the idle pages to the allocator.
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // Let the late completions of the recycled pages arrive and be discarded.
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// Reads both clocks and advances the driver time by hand.
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// Prints the counters collected by the chaos engine.
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(2)
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

Per una dimostrazione completa e eseguibile, vedere [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Interfacce

### Driver e piattaforma

`MockPlatform` implementa `Platform`: `probe_topo` restituisce `MockTopo`, `new_driver` restituisce il driver e il handle di wake; i tipi associati `Topo`, `Wake` e `Driver` sono rispettivamente `MockTopo`, `MockWake` e `MockDriver`.

`MockDriver` detiene lo stato dell'intero loop di test e può essere utilizzato solo sulla thread che lo ha creato.

- `new` / `with_chaos`: crea un driver quieto secondo `DriverCfg`, oppure con configurazione di caos esplicita; entrambi restituiscono `Rc<Self>` e `MockWake`.
- `tick`: sposta la coda di stasione nella lista in-flight e avanza di un passo, restituendo il numero di operazioni completate in questo passo.
- `advance_clock` / `now_ns`: avanza manualmente o legge il tempo simulato.
- `chaos_stat`: restituisce un'istantanea dei contatori.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: numero di slot in-flight, numero di pagine da 4 KB, valore iniziale della generazione e pagine reclamate cumulativamente.
- `tcp_pair` / `uds_pair`: crea una coppia di endpoint di stream già connessi.
- `set_direct_supported`: seleziona se accettare aperture senza buffer.
- `take_wake_cnt` / `take_wake_record`: legge e azzera il record di wake locale; quest'ultimo restituisce anche il nucleo di origine dell'ultima registrazione in thread proprietario tramite `wake_from_core`.
- Implementa `Clock`: `now_ns` inoltra all'orologio simulato.
- Implementa `IoDriver`: `flush_submit` sposta la coda di stasione, `submit_wait` avanza di un passo, `reclaim_idle` reclama immediatamente le pagine inattive, `local_wake` restituisce il handle di wake che punta a questo loop.
- Implementa inoltre `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` e `FsDriver`, accodando richieste di file e socket nella medesima lista in-flight.

### Configurazione di caos e contatori

`ChaosCfg` descrive i tassi di guasto; i campi percentuali vengono troncatti a 100 quando impostati tramite i metodi `with_*`.

- `seed`: seed del flusso casuale riproducibile.
- `reorder_pct`: percentuale di completamenti fuori sequenza.
- `short_io_pct`: percentuale di trasferimenti abbreviati.
- `short_max_len`: massimo numero di byte per i trasferimenti abbreviati.
- `enobufs_pct`: percentuale di fallimenti nell'allocazione del buffer gestito.
- `zc_notif_delay_max`: massimo numero di tick di ritardo prima della notifica zero-copy.
- `stale_cqe_pct`: percentuale di completamenti tardivi lasciati pendenti.
- `reclaim_every_tick`: frequenza in tick per la reclamation delle pagine inattive; zero indica disattivazione.
- `new`: configurazione quieto, nessuna iniezione di guasti; `Default` è equivalente a `new(0)`.
- `stress`: configurazione ad alta intensità, fuori sequenza 40%, trasferimenti abbreviati 35%, limite trasferimenti abbreviati 64 byte, esaurimento 15%, ritardo notifica 3 tick, tardivi 30%, reclamation ogni 16 tick.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: sovrascrive singolamente i campi corrispondenti.

`ChaosStat` conserva i contatori: `submit_cnt` numero di invii, `complete_cnt` numero di completamenti, `reorder_cnt` numero di fuori sequenza, `short_io_cnt` numero di trasferimenti abbreviati, `enobufs_cnt` numero di esaurimenti (siano del pool o iniettati), `zc_more_cnt` numero di primi completamenti con `MORE`, `zc_notif_cnt` numero di completamenti di notifica, `cancel_cnt` numero di task in-flight scartate, `orphan_drop_cnt` numero di slot orfane liberate (siano slot orfane al completamento o endpoint non adottate alla distruzione), `stale_cqe_injected_cnt` numero di completamenti tardivi iniettati, `stale_cqe_ignored_cnt` numero di completamenti tardivi scartati, `reclaim_page_cnt` numero di pagine reclamate.

`MOCK_ENOBUFS_MSG` è il messaggio di errore portato dall'esaurimento iniettato; `is_enobufs` verifica se l'errore è tale iniezione, a condizione che sia `OutOfMemory` e il messaggio contenga `ENOBUFS`.

### Topologia

`MockTopo` simula 2 nodi a accesso non coerente alla memoria, ciascuno con 2 core di performance e 2 core di efficienza energetica; ogni core di performance ha 2 fratelli in hyperthreading, per un totale di 12 processori logici.

- `new` / `with_cpu_li` / `Default`: costruisce il layout predefinito oppure in base alla lista di processori fornita dal chiamante.
- `reset_pin`: cancella il record di binding del core della thread corrente.
- `Topology`: `probe` restituisce il layout fisso, `allowed_cpu_li` fornisce la lista di processori, `pin_current` registra il processore attuale, `pin_verify` verifica il record.

### Wake

`MockWake` è un handle di wake cross-thread, implementa `RemoteWake`.

- `wake` / `wake_from_core`: sulla thread proprietaria accumulano il conteggio; `wake_from_core` registra anche il nucleo di origine; su altre thread entrambi chiamano solo `Thread::unpark` senza modificare il registro.
- Le wake in arrivo dopo la distruzione del driver non ricreano le voci del registro; il registro thread-local non persiste.
- `MockDriver::take_wake_record` legge e azzera il conteggio e l'ultimo nucleo di origine; `take_wake_cnt` restituisce solo il conteggio, azzera anch'esso il record.

### Orologio

`MockClock` è un orologio monotono che non legge l'ora del sistema operativo.

- `new`: si ferma all'istante zero.
- `now_ns` / `tick_cnt`: nanosecondi correnti e numero di passi eseguiti.
- `advance` / `advance_ns`: avanza per intervallo di tempo o per numero di nanosecondi, con somma saturata.
- `step_tick`: avanza del numero di nanosecondi indicato e incrementa il conteggio dei passi di uno.
- `Clock::now_ns`: omonimo del metodo intrinseco, inoltra alla medesima lettura.

### File system

`MockFs` è l'implementazione in memoria pura dietro `FsDriver`: la directory root è `/`, i percorsi vengono suddivisi per `/` e `\` con risoluzione di `.` e `..`, ogni file aperto corrisponde a un handle, l'elenco directory è ordinato per nome. `MockFile` è un handle numerato che implementa `Debug`.

- All'apertura vengono verificati `direct`, `create`, `create_new` e `truncate`; il percorso padre deve essere una directory, la creazione duplicata restituisce `AlreadyExists`.
- La lettura e la scrittura verificano i permessi secondo la modalità di apertura; la scrittura in append va alla fine del file; la scrittura estende il file con zeri; `file_alloc` riserva solo capacità; `file_set_len` regola la lunghezza.
- Le operazioni su directory coprono creazione, creazione ricorsiva, eliminazione di file, eliminazione di directory vuote, rinomina, sincronizzazione di directory e elenco; la directory root non può essere eliminata o rinominata, e la rinomina non può spostare una directory nel proprio sottodominio.
- Percorsi non UTF-8 validi, intervalli che superano lo spazio di indirizzi, directory non vuote, ecc., vengono mappati sul corrispondente `io::ErrorKind`.

Il tipo associato `File` di `FsDriver` è `MockFile`; i metodi includono `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, nonché `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` di `SendFileDriver` legge l'intervallo specificato dal file simulato e lo scrive sull'endpoint di stream, restituendo il numero effettivo di byte.

### Pool di buffer e socket

`MockBufPool` viene creato da `NetDriver::buf_pool_new` e conserva un numero fisso di blocchi inizializzati a zero.

- `total_cap` / `buf_len` / `free_cnt`: numero totale di blocchi, byte per blocco e numero attuale di blocchi liberi.
- Il fallimento nel prelievo del blocco riporta `ENOBUFS`; l'esaurimento iniettato converge sullo stesso errore.
- `MockManagedBuf` è un blocco in prestito: `as_slice` restituisce il prefisso inizializzato, `cap` restituisce la capacità totale del blocco; implementa `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` e `SetLen`; alla distruzione restituisce il blocco al pool.

`MockSock` è un handle di socket registrato sul driver. `MockUnboundSock` è un handle aperto dal driver ma non ancora passato al loop di eventi; `sock_adopt` verifica driver e thread proprietario, un handle estraneo riporta `Unsupported`; un handle accettato ma non adottato viene registrato alla distruzione della thread proprietaria, e il driver rilascia l'endpoint al passo successivo.

I metodi di `NetDriver` sono `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` e `sock_close`; i due metodi di presa in carico da socket della stdlib restituiscono `Unsupported`.

`TcpDriver` copre `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`; `tcp_connect_with` connette prima di inviare il buffer.

`UdpDriver` copre `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` e `udp_send_gso`; sono inoltre disponibili in modalità non bloccante `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` e `try_send_gso`. Il payload di segmentazione predefinito è 1472 byte; le porte effimere per i datagram vengono assegnate a partire da 50000.

`UdsDriver` copre `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`; la tabella di ascolto per percorso garantisce che un dato percorso possa essere legato solo una volta; l'indirizzo locale è rappresentato dall'indirizzo non specificato.

### Estensione della simulazione di caos

- `ExtChaosCfg` e `ExtChaosStat`: iniezione rispettivamente di overflow del monitoraggio delle directory (`watch_overflow_pct`), disordine (`watch_reorder_pct`), conflitti di byte lock (`lock_conflict_pct`), quota massima di handle UDS (`handle_quota_cap`) e troncamento dei messaggi di controllo (`cmsg_trunc_pct`).
- Copertura del contratto: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, hard link, soft link, lock a range, timestamp e I/O vettoriale), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` e `TtyDriver`, tutti mantenuti su singolo core senza chiamate di sistema e adattati alle verifiche rigorose di Miri.
