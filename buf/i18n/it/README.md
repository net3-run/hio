[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Strato di base dei buffer del runtime hio, che fornisce al ciclo di eventi single-core storage allineato, viste compatte, proprietari locali non atomici, pool di blocchi di pagina allineati e combinatori di lettura/scrittura senza boxing.

Negli I/O completati, mentre il kernel detiene il buffer, lato utente non si può lasciare un puntatore esclusivo; al ritorno il buffer va restituito inalterato. `hio_buf` fissa questi vincoli nei tipi: l'indirizzo è stabile per tutta la durata del ciclo di vita, la proprietà viene trasferita integralmente e poi ricostruita, né fallimenti né cancellazioni provocano perdite di allocazione.

## Caratteristiche principali

- Nessun alias alla consegna: il token detiene la proprietà dell'intero blocco; durante l'uso da parte del kernel non vi sono riferimenti pendenti.
- Indirizzo stabile: il payload inline viene promosso a blocco condiviso prima della consegna al kernel; il trasferimento del token non invalida i puntatori.
- Vista compatta: gli offset sono conservati in `u32`; i tagli ripetuti non allocano.
- Conteggio non atomico: all'interno di una singola core si usa un intero normale per mantenere il numero di proprietari, evitando istruzioni atomiche.
- Zero-copy da pool: il congelamento trasferisce solo la proprietà; il blocco viene restituito quando l'ultima vista viene rilasciata.
- Recupero delle aree inattive: in base al picco attivo si decide se dissociare la mappatura o scartare le pagine residenti in loco.
- Il fallimento non perde il buffer: i combinatori restituiscono errore e buffer insieme.
- `bytes` opzionale: fornisce wrapper per `Bytes` e `BytesMut`.

## Disposizione dei file

- `src/lib.rs`: esportazione dei moduli; tutti i tipi pubblici sono importati dalla radice del crate.
- `src/error.rs`: `BufError` e la conversione verso `io::Error`.
- `src/sys.rs`: syscall privati, hint per grandi pagine, mappatura e rilascio di blocchi di pagina, scarto di pagine residenti.
- `src/raw.rs`: `IoPair` e, con la dipendenza opzionale `bytes`, `ByteBuf` e `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` e `AlignedBuf`.
- `src/slice.rs`: `Slice` e i trait di estensione per il taglio su entrambi i lati di lettura/scrittura, `IoBufExt` e `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` e i token `LocalRaw` e `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` e `CLASS_CNT`.
- `src/comb.rs`: quattro trait di combinatore, oltre a `copy_managed` e `copy_managed_pooled`.
- `examples/buf_basic.rs`: dimostrazione completa ed eseguibile.

## Utilizzo e interfacce

```rust
//! Walks the core of `hio_buf`: aligned storage and compact views, non-atomic
//! local owners, a page-aligned arena pool, and the rental stream combinators,
//! all driven by a tiny single-file executor over fragmented mock transports.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// Drives `fut` to completion on the current thread.
///
/// Every mock transport below finishes without waiting for a wake-up, so one
/// busy loop is enough.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmented source: one `read` hands out at most `frag` bytes.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    let head = buf.as_uninit().as_mut_ptr().cast::<u8>();
    // SAFETY: `take` readable bytes start at `pos` inside the payload, and the
    // destination holds `buf_cap()` writable bytes.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: the copy above initialized exactly the first `take` bytes.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// Fragmented sink: one `write` accepts at most `frag` bytes.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: the split wrote one live entry per owned buffer, and `take`
      // stays inside that readable span.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` is the one un-restored token of this call.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: `fill_buf` lends a window of at most `frag` bytes.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // Aligned storage and compact views. `slice_mut` opens a writable window,
  // `read_exact` fills it, `into_inner` returns the owner, and `slice` then
  // reads the initialized prefix without a second allocation.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Two owned buffers become one scatter/gather vector for a single call.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Local owners. A frozen prefix and the frozen tail share one allocation,
  // slicing costs no copy, and the block is recovered once it is the sole
  // owner.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // Arena pool. One block of the smallest fitting class is filled by a
  // fragmented read and frozen without copying; the block returns when the
  // frozen view drops, and the idle arena is unmapped on the next trim.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // Rental combinators. `read_exact` fills a fragmented source, `write_all`
  // drains a fragmented sink, and `copy_managed_pooled` moves a managed
  // reader's windows through one pooled block.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

Per una dimostrazione completa ed eseguibile, vedere [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Interfacce

### Storage allineato

L'indirizzo iniziale di `AlignedBuf` è allineato a `ALIGN_4K` (4096 byte); la struct occupa 24 byte ed è destinata a letture e scritture dirette. Detiene l'allocazione dell'intero blocco, può essere spostata tra thread, ma non condivide byte scrivibili.

- `try_with_cap` / `with_cap`: alloca `cap` byte con lunghezza visibile nulla; quando il layout non è rappresentabile, il primo restituisce `BufError::CapOverflow`, il secondo panica.
- `with_zeroed`: alloca `cap` byte e li inizializza a zero; la lunghezza visibile è pari alla capacità.
- `from_slice`: alloca e copia `src`; la lunghezza visibile è pari alla lunghezza della slice.
- `cap` / `len` / `is_empty`: capacità, lunghezza visibile e verifica dell'essere vuoto.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: indirizzo del primo byte e prefisso visibile.
- `clear` / `truncate` / `set_len`: nasconde tutti i byte, tronca e regola la lunghezza visibile; `set_len` è `unsafe` e, se supera la capacità, tronca alla capacità.
- `hint_hugepage`: chiede al kernel di supportare questa allocazione con grandi pagine; `false` indica non supportato, rifiutato o nessun byte da segnalare.

Il valore vuoto usa un puntatore pendente con indirizzo `ALIGN_4K`; una slice di lunghezza zero è comunque legittima. `Deref`, `AsRef` e `AsMut` puntano tutti al prefisso visibile. Il token `IoBuf` è composto da indirizzo, capacità e lunghezza; `IoBufMut` trasferisce al kernel anche l'intera capacità.

### Vista compatta

`Slice<B>` conserva `start..end` sul buffer sottostante; i due offset sono compressi in `u32`; `Slice<Vec<u8>>` è esattamente 32 byte e i tagli successivi non allocano.

- `Slice::new` / `new_mut`: verificano l'intervallo rispettivamente rispetto al prefisso inizializzato e alla capacità scrivibile; al di fuori dei limiti restituisce `BufError::SliceOutOfBound`, se l'offset finale non rientra in `u32` restituisce `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: recuperano o prendono in prestito il proprietario; le ultime due escono dalla vista.
- `start` / `end` / `range`: offset assoluti della vista nel buffer sottostante.
- `sub_slice` / `sub_slice_mut` / `flatten`: continua a tagliare, oppure fonde due livelli di vista in uno.
- `IoBufExt::try_slice` / `slice`: estrae una vista da ogni buffer di sola lettura; `slice` panica se l'intervallo è fuori limiti.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: estrae una vista scrivibile da ogni buffer scrivibile.

`Slice` implementa `IoBuf`, `IoBufMut` e `SetLen`: alla disassemblazione l'indirizzo sottostante viene portato all'inizio visibile, il token detiene l'allocazione dell'intero blocco e al restauro la stessa vista viene ricostruita dal token.

### Vettore a due segmenti

`IoPair<A, B>` è una coppia di due buffer con campi pubblici; un'unica chiamata consente di inviare entrambi i segmenti.

- `new` / `into_inner`: incapsula e recupera i due proprietari.
- `IoVecBuf`: `vec_len` è sempre 2; `total_len` è la somma delle due lunghezze inizializzate; `into_raw_vec` scrive al massimo due voci.
- `IoVecBufMut`: `total_cap` è la somma delle due capacità; `into_raw_mut_vec` scrive al massimo due voci scrivibili; `set_vec_len` riempie prima il primo segmento e poi alloca il secondo.

Dopo la disassemblazione del primo buffer, il token è tenuto da una guardia; se la disassemblazione del secondo panica, la guardia ripristina il primo, senza perdite né rilasci duplicati.

### Proprietario locale

`LocalBuf` e `LocalBufMut` appartengono a una singola core; il conteggio di riferimento è in `Cell<u32>` e i tipi sono marcati come né `Send` né `Sync`.

`LocalBuf` dispone di tre modalità di archiviazione: i payload non superiori a 23 byte (`INLINE_CAP`) sono conservati all'interno del valore; i payload statici sono riferiti tramite `&'static [u8]`; i payload più grandi vengono collocati in blocchi condivisi. I blocchi condivisi hanno due tipi di intestazione: il blocco normale accoglie i 16 byte di `RcShared` e il payload nella stessa allocazione; l'intestazione separata `DetachedShared` viene allocata in modo indipendente e punta a un blocco raw di dimensione esatta. Solo `LocalBuf` implementa `Clone`: i payload inline vengono copiati byte per byte, i payload statici sono condivisi, i blocchi condivisi incrementano il conteggio di uno.

- `new` / `from_static`: il valore vuoto non alloca; il payload statico non viene copiato.
- `copy_from_slice`: copia il payload nel valore inline o in un blocco condiviso normale.
- `from_vec`: i payload non superiori a `INLINE_CAP` vengono copiati inline; i payload più grandi rilevano direttamente l'allocazione heap del `Vec`, senza copia né riallocazione; i vettori vuoti sono trattati come copia ordinaria e rilasciati autonomamente.
- `len` / `is_empty` / `as_slice`: byte visibili.
- `slice`: il payload inline viene copiato in un nuovo valore inline; payload statici e blocchi condivisi sono condivisi senza copia; per il blocco condiviso si incrementa prima e poi si sposta il puntatore.
- `split_to` / `split_off`: divide i byte visibili in due al punto specificato; il blocco condiviso incrementa solo il riferimento e sposta il puntatore, il payload inline viene copiato in loco.
- `try_into_mut`: ha esito positivo solo quando il payload è un blocco condiviso normale o un blocco a intestazione separata con `ref_cnt == 1`; i casi inline, statici, ancora con altri proprietari e i blocchi poolizzati vengono restituiti invariati. Un blocco a intestazione separata si distacca anche dall'intestazione, ripristinandosi come buffer scrivibile senza intestazione all'indirizzo base e alla capacità originali. Al successo, se `len > 0` l'intervallo da `ptr` alla fine del blocco è interamente scrivibile; se `len == 0` il prefisso viene riciclato direttamente.

`IoBuf::into_raw` di `LocalBuf` promuove prima il payload inline non vuoto a blocco condiviso, in modo che il trasferimento del token non invalidi l'indirizzo passato al kernel; l'inline vuoto restituisce un indirizzo pendente di lunghezza zero. Il token `LocalRaw` detiene integralmente il valore originale; `from_raw` lo recupera direttamente.

`LocalBufMut` non prevede un percorso inline né implementa `Clone`: `with_cap`, quando `cap > 0`, alloca direttamente un blocco raw senza intestazione di esattamente `cap` byte, senza alcuna intestazione aggiuntiva, così una richiesta di 4 KiB corrisponde alla classe di dimensione 4 KiB dell'allocatore; con `cap == 0` non alloca, come `new`. La deallocazione esclusiva rilascia il blocco raw direttamente.

- `len` / `cap` / `is_empty` / `remaining_mut`: lunghezza visibile, capacità, verifica dell'essere vuoto e spazio scrivibile residuo.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: lettura/scrittura dei byte visibili e regolazione della lunghezza; `set_len` è `unsafe`.
- `clear`: nasconde tutti i byte e, qualora sia l'unico proprietario, accredita il prefisso liberato in testa al blocco alla capacità; un blocco a intestazione separata si distacca anche dall'intestazione, ripristinandosi in stato senza intestazione.
- `reserve`: se la capacità residua è sufficiente, non alloca; se è l'unico proprietario e l'intero blocco basta, riporta il prefisso in testa al blocco e lo ricicla; altrimenti alloca un nuovo blocco raw con capacità pari al massimo tra `len + additional`, `GROW_MIN` (64) e il doppio della capacità precedente, poi copia il prefisso.
- `put_slice` / `put_u8`: assicurano prima lo spazio, poi aggiungono.
- `split_to_frozen` / `freeze`: congela i primi `at` byte oppure l'intero segmento in un `LocalBuf` in sola lettura, condividendo lo stesso blocco con il valore mutabile a intervalli non sovrapposti; un blocco senza intestazione, alla prima condivisione, riceve un'intestazione separata; `freeze`, per payload non superiori a `INLINE_CAP`, passa a una copia inline e rilascia il blocco raw.

`LocalMutRaw` è il token passato al kernel; `into_raw` di `LocalBufMut` trasferisce il prefisso visibile, `into_raw_mut` trasferisce l'intera capacità.

### Pool di blocchi di pagina

`SizeClass` è un insieme di cinque classi di dimensione blocco; `CLASS_CNT` è 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` è rispettivamente 1, 2, 4, 16 e 64 KB.
- `block_per_arena`: le prime tre classi hanno 64 blocchi per area di pagina, `K16` ne ha 32, `K64` ne ha 16.
- `arena_byte_len`: dimensione del blocco per numero di blocchi, sempre un multiplo intero di 4 KB.
- `for_size`: la classe minima in grado di contenere la dimensione data; restituisce `None` per zero o oltre 64 KB.

`PoolCfg` descrive la strategia di recupero; `new` per impostazione predefinita non conserva aree di blocchi di pagina: si recupera solo dopo due battute consecutive inattive.

- `with_min_keep_arena` / `min_keep_arena`: numero minimo di aree di blocchi di pagina da conservare per classe a riposo.
- `with_idle_tick_min` / `idle_tick_min`: quante battute inattive consecutive sono necessarie prima di consentire il recupero.

`BufPool` detiene, all'interno di un singolo nucleo, cinque ranghi di blocchi di pagina; ogni rango è mappato direttamente dal kernel e lo stato dei blocchi è compresso in una bitmap `u64`: i bit di disponibilità dei primi 64 ranghi sono inline sul bucket, quelli successivi vanno in una bitmap supplementare. Allocazione e rilascio sono sul percorso caldo inline; al rilascio, solo quando un rango passa da completamente pieno ad avere blocchi liberi si scrive il bit di disponibilità, in tutti gli altri casi la bitmap non viene toccata. Lo stato del bucket è custodito in un `UnsafeCell`: ogni operazione prende un prestito esclusivo una sola volta all'interno della stessa chiamata e lo termina immediatamente, senza generare conflitti di prestito né pagare il controllo runtime di `RefCell`; `handle_cnt` è collocato come primo campo della struct, condividendo la prima cache line con il conteggio di `Rc` e il campo caldo del primo bucket; il percorso di rilascio lo legge prima di decidere se accedere allo stato dei liberi.

- `new` / `with_cfg` / `cfg`: crea il pool e legge o imposta la configurazione.
- `alloc` / `alloc_for`: presta un blocco della classe specificata o della classe minima per la dimensione data; quest'ultimo restituisce `None` per zero o dimensioni eccessive.
- `trim_idle_rss`: riceve letture in nanosecondi monotone, stima il picco attivo con una media mobile esponenziale pesata a interi, dissocia le mappature delle aree inattive o scarta le pagine residenti in loco; restituisce il numero di blocchi recuperati.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: blocchi attivi, aree di blocchi mappate e byte mappati.
- La clonazione incrementa solo il conteggio degli handle; quando l'ultimo handle viene rilasciato, le aree completamente inattive vengono dissociate immediatamente, mentre le aree ancora attive si liberano alla restituzione dell'ultimo blocco.
- Implementa `ReclaimHook`; `on_reclaim` inoltra a `trim_idle_rss`.

`PooledBuf` è un blocco scrivibile prestato; la distruzione, il congelamento o il rilascio del token restituiscono il blocco all'area.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: lunghezza visibile, dimensione del blocco, classe e regolazione della lunghezza.
- `as_slice` / `as_mut_slice` / `set_len`: byte visibili e regolazione `unsafe` della lunghezza.
- `freeze`: congela i byte visibili in un `LocalBuf`, sostituendo la testata con una che include un callback di rilascio personalizzato; anche se tutti gli handle del pool vengono rilasciati, la distruzione dell'ultima vista restituisce il blocco all'area corretta, mentre i valori vuoti vengono restituiti direttamente.
- Implementa `IoBuf`, `IoBufMut` e `SetLen`; il token `PooledRaw` detiene l'intero blocco.

### Combinatori

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` e `WriteAtRentExt` sono implementati automaticamente per tutti i flussi corrispondenti; restituiscono `impl Future` nativo, senza boxing.

- `read_exact`: riempie l'intervallo `0..buf_cap()`; la prima passata passa direttamente il buffer al flusso, senza avvolgerlo in `Slice`, e restituisce non appena è pieno: solo una lettura parziale o `Interrupted` fa entrare nel ciclo di ripresa; capacità zero restituisce successo direttamente, un valore superiore a `u32::MAX` viene rifiutato prima della consegna; se la sorgente termina anticipatamente si segnala `UnexpectedEof`, se il flusso riduce il buffer si segnala `InvalidData`.
- `write_all`: scrive l'intero prefisso inizializzato; la prima passata passa direttamente il buffer e restituisce se viene tutto scritto in un colpo; se il ricevente non accetta un singolo byte si segnala `WriteZero`.
- `write_vec_all`: scrive l'intero vettore secondo `total_len`; dopo una scrittura parziale, un cursore interno nasconde i byte accettati e la prossima iterazione riprende dalla posizione corretta.
- `read_exact_at`: lettura posizionata continua da `off` tramite `&self`, con avanzamento dell'offset nel progresso; se la somma degli offset supera `u64`, viene restituito `BufError::OffsetOverflow`.
- `write_all_at`: scrittura posizionata esclusiva tramite `&mut self`, per evitare incroci di scritture sullo stesso handle.

In caso di errore, il buffer viene restituito insieme all'errore.

### Copia gestita

`copy_managed` e `copy_managed_pooled` scrivono nel terminale in uscita la finestra che il lettore gestito presta a ogni ciclo: la finestra viene prima copiata in un'area di stacco, poi ritirata con `consume` e solo allora la scrittura viene inviata, in modo che il terminale in uscita non prenda in prestito il buffer circolare del lettore.

- `copy_managed`: alla prima iterazione alloca un `LocalBufMut` senza intestazione da 64 KB fissi come tampone; nelle iterazioni successive esegue `clear` e poi `put_slice`.
- `copy_managed_pooled`: al primo ciclo prende dal pool il blocco minimo in grado di contenere la finestra; se la finestra cresce sale al massimo a `K64`; se supera tutte le classi viene restituito `InvalidInput`; il blocco di stacco proviene dal pool e in caso di fallimento o cancellazione viene restituito direttamente.
- Entrambi restituiscono il numero totale di byte accettati dal terminale in uscita; se il conteggio supera `u64`, viene restituito `InvalidData`.

L'unica differenza è la provenienza dello stacco: il primo crea un proprio blocco di heap, il secondo riutilizza un blocco del pool.

### Handle di byte opzionali

Con la dipendenza opzionale `bytes` abilitata, `ByteBuf` incapsula `Bytes` immutabile e `ByteBufMut` incapsula `BytesMut`; entrambi sono `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, con conversione bidirezionale verso `Bytes`; implementa `IoBuf` e il token è proprio `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementa `IoBuf`, `IoBufMut` e `SetLen`; l'indirizzo scrivibile copre l'intera capacità.

### Errori

`BufError` ha tre varianti: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` e `OffsetOverflow { off, delta }`; in conversione verso `io::Error` vengono tutte mappate su `InvalidInput`.
