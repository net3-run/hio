[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

Strato di file system asincrono di hio.

Con una singola apertura, una coppia di trasferimenti a posizione fissa e un insieme di operazioni libere, copre tutti i requisiti del motore di storage verso il disco: lettura/scrittura per offset, persistenza a tre livelli, riservazione dello spazio, suggerimenti alla cache, creazione di directory, rinomina ed elenco.

L'intero set di interfacce non contiene alcuna compilazione condizionale a livello di sistema operativo; la stessa chiamata può pilotare sia la simulazione in memoria sia i backend kqueue, io_uring e IOCP.

Le opzioni di apertura sono vincolate a un driver specifico e restituiscono direttamente un `File`. `File` implementa i trait di noleggio a posizione fissa, per cui gli helper generici non devono specificare il tipo di driver concreto.

`DirectBufWriter` assembla slice di lunghezza arbitraria in settori completi e li scrive su file aperti in modalità non bufferizzata. `FileBufReader` e `FileBufWriter` prendono in prestito un solo blocco dal buffer pool per volta; quando l'handle è in pausa non occupa più il buffer.

`send_file` avvia il trasferimento a livello di kernel solo quando file e socket appartengono allo stesso driver; `send_file_fallback` fornisce un relay bufferizzato per i backend senza sendfile.

Tutti i parametri di percorso hanno un ciclo di vita indipendente. Un percorso locale a ciclo di vita breve può essere passato direttamente a qualsiasi operazione, senza dover estendere il prestito del driver.

## Caratteristiche principali

- Il driver è il contesto: `OpenOpt::new(driver)` memorizza il driver, `open` restituisce direttamente un `File`; `File` implementa contemporaneamente `AsyncReadAtRent`, `AsyncWriteAtRent` e `AsDriverFile`: la lettura per offset non avanza il cursore e più lettori possono condividere lo stesso handle.
- Sincronizzazione a tre livelli: `sync_data` scrive solo i dati, `sync_barrier` scrive anche i metadati a disco, `sync_all` arriva oltre la cache di scrittura del dispositivo (su macOS equivale a `F_FULLFSYNC`).
- Concatenazione automatica di settori: `DirectBufWriter` detiene internamente un buffer allineato al settore; quando un settore completo viene scritto, è subito persistito a disco. Al `flush` l'ultimo blocco viene completato secondo `FlushMode`: padding a zero o rilettura del settore originale per conservare i byte della coda. Nessun'allocazione in heap sul percorso critico.
- Lettura/scrittura stream bufferizzata: `FileBufReader` e `FileBufWriter` prendono in prestito blocchi da [BufPool](https://docs.rs/hio_buf) on demand; una volta svuotati li restituiscono subito, e gli handle inattivi non occupano memoria.
- Zero-copy senza dipendenza incrociata: `send_file` vincola solo `SendFileDriver`, `AsDriverFile` e `AsDriverSock`; prima verifica che file e socket provengano dallo stesso driver, poi delega al backend l'attivazione di `sendfile`, `SPLICE` o `TransmitFile`. Il pacchetto non dipende pertanto da alcun pacchetto di protocollo di rete.
- Ownership lineare del handle: `close` consuma il handle ed attende la chiusura asincrona del driver; la distruzione, tramite `file_drop`, rilascia il handle in modo sincrono nel thread chiamante, a zero allocazioni, senza dipendere da un esecutore.

## Struttura dei moduli

- `src/error.rs`: varianti `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` di `FsError`, alias `Result` e conversione verso `std::io::Error`.
- `src/opt.rs`: costruttore a catena `OpenOpt`, che copre lettura/scrittura, creazione, creazione esclusiva, troncamento, append, scrittura diretta, bypass cache e bit di permessi.
- `src/file.rs`: apertura, trasferimento a posizione fissa, lettura con riempimento e scrittura con svuotamento, sincronizzazione, troncamento, riservazione, suggerimenti, metadati e chiusura di `File`.
- `src/op.rs`: funzioni libere per lettura/scrittura di file interi e gestione delle directory, che ricevono driver e percorso.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` e `FileBufWriter`.
- `src/send_file.rs`: `send_file` e `send_file_fallback`.
- `examples/fs_direct.rs`: dimostrazione completa: scrittura non bufferizzata di frammenti dispari, poi rilettura e verifica tramite il lettore bufferizzato.

## Esempi di utilizzo

Il seguente esempio completo ed eseguibile corrisponde a `examples/fs_direct.rs`:

```rust
//! Writes odd-sized chunks to an unbuffered file through the sector-aligned
//! writer, then reads them back through a pooled reader.
//!
//! The mock backend keeps the whole example in memory, so it runs everywhere
//! without touching a real descriptor. Every future is driven by the tiny loop
//! below, which needs no executor crate.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Sizes of the chunks handed to the writer, none of them sector aligned.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Directory the example writes into.
const DIR: &str = "/demo";

/// Drives `fut` to completion by polling it between loop steps.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // The mock refuses unbuffered opens until the backend claims support.
  driver.set_direct_supported(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Chunks of any length, streamed into whole sectors.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Trims the zero padding of the last sector back to the logical length.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Reading back through one pooled block at a time returns exactly those bytes.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Interfaccia

### Apertura

Ogni metodo di `OpenOpt` consuma e restituisce il costruttore; `open` prende in prestito il costruttore per completare l'apertura. `direct(true)` richiede che il backend abiliti nativamente il trasferimento non bufferizzato; se il dispositivo non può soddisfarlo, l'apertura fallisce immediatamente invece di ripiegare silenziosamente sulla page cache, così il ramo di fallback del chiamante è sempre raggiungibile.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` restituisce il `hio_trait::OpenOpt` sottostante; `driver` restituisce il driver vincolato.

### Trasferimento a posizione fissa e governance dello storage

`File::read_at` e `write_at` avviano ciascuno un singolo trasferimento e restituiscono il numero di byte effettivamente trasferiti insieme al buffer. `read_exact_at` e `write_all_at` ciclano internamente, passando a ogni iterazione solo la porzione ancora non trattata come vista sullo stesso buffer, senza alcuna copia di byte lungo il percorso.

`sync_data`, `sync_barrier` e `sync_all` corrispondono a tre livelli di persistenza; `set_len` tronca o estende, `allocate` riserva spazio senza allungare il file, `advise` suggerisce il modello di accesso, `stat` legge i metadati, `close` consuma il handle ed attende il rilascio; la distruzione, tramite `file_drop`, restituisce in modo sincrono, e nessuna delle due tracce perde descrittori.

`File::open` apre in sola lettura, `File::create` apre in scrittura con troncamento, `File::from_raw` assume la proprietà di un handle già aperto dal backend.

### Scrittura per settore

`DirectBufWriter::new` usa settori da 4 KB; `with_sector` accetta qualsiasi potenza di 2 non inferiore a 4 KB; i valori non validi restituiscono `FsError::InvalidSectorSize`.

`write` accetta slice di lunghezza arbitraria; quando un settore è pieno, viene subito scritto a disco. `flush` completa l'ultimo blocco, dopodiché si può continuare a scrivere. `close` completa, tronca alla lunghezza scritta se necessario e chiude. In caso di fallimento della scrittura, il settore resta temporaneamente in interno; il successivo `write` o `flush` ritenta prima, senza che il chiamante debba risubmettere.

`flush_mode` seleziona il metodo di completamento: `FlushMode::ZeroPad` esegue solo padding a zero; `FlushMode::ReadModifyWrite` rilegge prima il settore originale per preservare i byte già salvati oltre la fine logica. `sync_on_flush` fa sì che ogni scrittura a disco attraversi la cache di scrittura del dispositivo. `exact_len` fa coincidere la lunghezza del file con la lunghezza logica scritta; è effettiva solo in modalità padding a zero — la read-modify-write serve proprio a conservare la coda del settore.

### Lettura/scrittura stream bufferizzata

`FileBufReader::new` usa blocchi da 64 KB; `with_class` specifica la `SizeClass`. `fill_buf` concede in prestito la finestra corrente, `consume` restituisce il prefisso, `read` e `read_exact` copiano direttamente nella slice del chiamante. Quando la finestra è vuota, il buffer viene restituito immediatamente; `release_idle` restituisce al buffer pool anche le finestre non ancora esaurite e riporta l'offset del file sui byte non letti, così la successiva lettura li recupererà.

`FileBufWriter::new` e `with_class` hanno lo stesso uso. `write_all` stocca i byte in blocchi del pool e li sottopone quando sono pieni; `flush` sottopone i byte rimanenti e restituisce il buffer. Una lettura breve riprende dall'offset in cui si era fermata; `Interrupted` viene ritentato internamente e il blocco del buffer non viene ripreso in prestito.

Per file non bufferizzati si consiglia `DirectBufWriter`: lo scrittore bufferizzato, al `flush`, potrebbe sottoporre una lunghezza inferiore a un intero settore.

### Trasferimento file zero-copy

`send_file` accetta `AsDriverFile` e `AsDriverSock`; dopo aver verificato che appartengano allo stesso driver, avvia in loop il trasferimento a livello di kernel fino a raggiungere la lunghezza richiesta o la fine del file, restituendo il numero di byte effettivamente trasferiti.

`send_file_fallback` si rivolge ai trasferimenti che espongono solo `AsyncWriteRent`: prende in prestito blocchi da 64 KB dal buffer pool, legge e scrive, restituendo il blocco dopo ogni commit. La scrivibilità di ogni lettura viene ristretta all'intervallo richiesto; il driver non legge oltre l'intervallo.

### Operazioni libere

`read` legge l'intero file, `write` sovrascrive l'intero file, `metadata` legge i metadati del percorso; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` e `read_dir` corrispondono alle operazioni omonime sulle directory; `list_file_li` restituisce solo i nomi dei file regolari nella directory.
