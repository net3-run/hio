[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Backend de haos determinist al hio, care oferă buclei de evenimente single-core injectare de fault-uri reproductibilă, un sistem de fișiere și un stack de rețea pur în memorie, precum și un ceas avansat manual. Pune trimiterea, finalizarea, anularele și reciclarea operațiilor de tip completion în aceeași buclă de testare, permițând validarea repetată a drumurilor de zero-copy, împrumut de buffer și reciclare de pagini, fără un kernel real.

## Caracteristici principale

- Injectare de fault-uri single-core: toate operațiile sunt puse în coadă pe același driver de fir, iar completările dezordonate, transferurile scurte, epuizarea bufferelor administrate și completările întârziate sunt injectate conform seminței.
- Tabel de sloturi paginat: `PagedSlab` conține 64 de sloturi active pe pagină de 4 KB; paginile complet goale sunt eliberate la reciclarea periodică sau manuală, pe baza nivelului mediu mobil exponential; reciclarea crește `gen_floor`, iar completările întârziate nu lovesc sloturile reciclate.
- Zero-copy în două faze: `tcp_send_zc` primește mai întâi o completare cu `MORE`, bufferul fiind încă deținut de kernel, apoi `NOTIF` trezește task-ul și restituie aceeași porțiune; când task-ul este aruncat, token-ul `ManuallyDrop` păstrează proprietatea în slot, iar eliberarea are loc abia la sosirea notificării.
- Backend pur în memorie: `MockFs` păstrează arborele de directoare și conținutul fișierelor, `MockNet` conectează endpoint-urile de flux prin ineluri de byte-uri; datagramele suportă trimitere/receprimare în lot, offload de segmentare și bitul de notificare de congestie explicită.
- Injecție de semnale în starea de memorie: `SignalState` menține o listă liberă de sloturi pentru supravegherea `MockSignal`, iar `inject_signal` și `inject_signal_err` efectuează livrarea cu latch și declanșarea avariilor conform hărții de biți a semnalelor; nu se pierd evenimente între apeluri `await` consecutive, fără apeluri de sistem și fără instrucțiuni atomice.
- Ceas manual: `MockClock` nu citește timpul sistemului de operare, ci este avansat pas cu pas de bucla de testare, fiecare pas avansând fix cu un milisecundă.
- Reproductibil pe sămânță: aceeași sămânță `ChaosCfg` produce aceeași secvență de fault-uri; contoarele și modificările paginilor de sloturi pot fi comparate pas cu pas.

## Structura fișierelor

| Fișier                   | Conținut                                                                                                      |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Exportare module, interfața publică este importată din rădăcina pachetului.                                   |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` și fluxul aleatoriu.                                |
| `src/clock.rs`           | `MockClock` și constanta de nanosecunde per milisecundă.                                                      |
| `src/wake.rs`            | `MockWake`, registrul thread-local de trezire și identificatorul driverului.                                  |
| `src/signal.rs`          | `SignalState`, `MockSignal` și lista liberă a sloturilor de semnale.                                |
| `src/topo.rs`            | `MockTopo` și configurația fixă a celor 12 procesori.                                                         |
| `src/fs.rs`              | `MockFs`, arborele de directoare pur în memorie și handle-urile `MockFile`.                                   |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` și `MockUnboundSock`.                                  |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, coada de operații și diversele task-uri asincrone.                              |
| `examples/mock_chaos.rs` | Demonstrativ complet: topologie, zero-copy, anulare, fișiere, buffer împrumutat, reciclare de pagini și ceas. |

## Utilizare și interfață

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

Demonstrativ complet executabil: [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Interfață

### Driver și platformă

`MockPlatform` implementează `Platform`: `probe_topo` returnează `MockTopo`, `new_driver` returnează driverul și handle-ul de trezire; tipurile asociate `Topo`, `Wake` și `Driver` sunt `MockTopo`, `MockWake` și `MockDriver`.

`MockDriver` deține starea întregii bucle de testare și poate fi folosit doar pe firul care l-a creat.

- `new` / `with_chaos`: creează un driver calm conform `DriverCfg`, sau cu configurație haos explicită; ambele returnează `Rc<Self>` și `MockWake`.
- `tick`: mută coada de stivire în lista de operații active și avansează un pas, returnând numărul de operații finalizate în acest pas.
- `advance_clock` / `now_ns`: avansează manual sau citește timpul simulat.
- `chaos_stat`: recuperează o instanță de contoare.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: numărul de sloturi active, numărul de pagini de 4 KB, pragul de generație și numărul acumulat de pagini reciclate.
- `tcp_pair` / `uds_pair`: creează o pereche de endpoint-uri de flux conectate.
- `set_direct_supported`: alege dacă se acceptă deschiderea fără buffer.
- `take_wake_cnt` / `take_wake_record`: citește și zero-ază înregistrarea locală de trezire; al doilea returnează în același timp nucleul sursă al celei mai recente înregistrări prin `wake_from_core` pe firul deținut.
- Implementează `Clock`: `now_ns` este redirecționat către ceasul simulat.
- Implementează `IoDriver`: `flush_submit` mută coada de stivire, `submit_wait` avansează un pas, `reclaim_idle` reciclează imediat paginile libere, `local_wake` returnează handle-ul de trezire care indică la bucla curentă.
- Implementează totodată `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` și `FsDriver`, punând cererile de fișiere și de socuri în aceeași listă de operații active.

### Configurație haos și contoare

`ChaosCfg` descrie ratele de fault; câmpurile procentuale, setate prin metodele `with_*`, sunt trunchiate la 100.

- `seed`: sămâna pentru fluxul aleatoriu reproductibil.
- `reorder_pct`: procentul de completări dezordonate.
- `short_io_pct`: procentul de transferuri trunchiate.
- `short_max_len`: lungimea maximă în byte a unui transfer scurt.
- `enobufs_pct`: procentul de eșecuri de alocare a bufferelor administrate.
- `zc_notif_delay_max`: numărul maxim de bătăi de întârziere înainte de notificarea zero-copy.
- `stale_cqe_pct`: procentul de completări întârziate generate.
- `reclaim_every_tick`: la câte bătăi se reciclează o dată paginile libere, zero înseamnă dezactivat.
- `new`: configurație calmă, fără injectare de fault-uri; `Default` este echivalent cu `new(0)`.
- `stress`: configurație de intensitate mare, dezordine 40%, transfer scurt 35%, limită transfer scurt 64 byte, epuizare 15%, întârziere notificare 3 bătăi, completări întârziate 30%, reciclare la fiecare 16 bătăi.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: suprascrie individual fiecare câmp.

`ChaosStat` stochează contoare: `submit_cnt` număr de trimiteri, `complete_cnt` număr de finalizări, `reorder_cnt` număr de dezordini, `short_io_cnt` număr de transferuri scurte, `enobufs_cnt` număr de epuizări (se includ atât epuizarea pool-ului cât și cea injectată), `zc_more_cnt` număr de completări inițiale cu `MORE`, `zc_notif_cnt` număr de completări de notificare, `cancel_cnt` număr de task-uri active aruncate, `orphan_drop_cnt` număr de sloturi orfane eliberate (se includ atât sloturile orfane eliberate la finalizare cât și endpoint-urile neadopsate eliberate la distrugere), `stale_cqe_injected_cnt` număr de completări întârziate injectate, `stale_cqe_ignored_cnt` număr de completări întârziate aruncate, `reclaim_page_cnt` număr de pagini reciclate.

`MOCK_ENOBUFS_MSG` este mesajul de eroare purtat la injectarea de epuizare; `is_enobufs` verifică dacă eroarea este această injecție, condiția fiind `OutOfMemory` și mesajul conține `ENOBUFS`.

### Topologie

`MockTopo` simulează 2 noduri NUMA, fiecare având 2 nuclee de performanță și 2 nuclee de eficiență energetică, fiecare nucleu de performanță cu 2 frați hyperthread, total 12 procesori logici.

- `new` / `with_cpu_li` / `Default`: construiește configurația implicită sau o construiește pe baza listei de procesori furnizate de apelant.
- `reset_pin`: goli înregistrarea de ancorare a firului curent.
- `Topology`: `probe` returnează configurația fixă, `allowed_cpu_li` oferă lista de procesori, `pin_current` înregistrează nucleul curent, `pin_verify` verifică înregistrarea.

### Trezire

`MockWake` este un handle de trezire inter-fir, implementează `RemoteWake`.

- `wake` / `wake_from_core`: pe firul deținut adună în contor, `wake_from_core` înregistrează și nucleul sursă; pe alte fire ambele invocă doar `Thread::unpark`, fără a modifica registrul.
- Trezirile ajunse după distrugerea driverului nu reconstruiesc intrarea din registru; registrul thread-local nu rămâne rezidual.
- `MockDriver::take_wake_record` citește și zero-ază contorul și nucleul sursă recent; `take_wake_cnt` returnează doar contorul, zero-ând totuși aceeași înregistrare.

### Ceas

`MockClock` este un ceas monotonic care nu citește timpul sistemului de operare.

- `new`: pornește de la momentul zero.
- `now_ns` / `tick_cnt`: nanosecunde curente și număr de pași executați.
- `advance` / `advance_ns`: avansează după un interval de timp sau un număr de nanosecunde, adunare saturantă.
- `step_tick`: avansează un număr de nanosecune și incrementează pasul.
- `Clock::now_ns`: identic cu metoda intrinsecă, redirecționat la aceeași citire.

### Sistem de fișiere

`MockFs` este implementarea pur în memorie din spatele `FsDriver`: directorul rădăcină este `/`, căile sunt despărțite după `/` și `\` și se rezolvă `.` și `..`, fiecare fișier deschis corespunde unui handle, listarea directoarelor este sortată alfabetic. `MockFile` este un handle numerotat, implementează `Debug`.

- La deschidere se verifică `direct`, `create`, `create_new` și `truncate`; calea părinte trebuie să fie director, crearea duplicată returnează `AlreadyExists`.
- Citirea/scrierea verifică permisiile conform modului de deschidere; scrierea în append se face la capătul fișierului; scrierea extinde fișierul cu zero; `file_alloc` rezervă doar capacitate; `file_set_len` ajustează lungimea.
- Operațiile de director acoperă creare, creare recursivă, ștergere fișier, ștergere director gol, redenumire, sincronizare director și listare; directorul rădăcină nu poate fi șters sau redenumit, redenumirea nu poate muta un director în propria subarboră.
- Căi care nu sunt UTF-8 valid, depășirea spațiului de adrese, director nevidă etc. se mapează pe `io::ErrorKind` corespunzător.

Tipul asociat `File` al `FsDriver` este `MockFile`, metodele includ `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, precum `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` al `SendFileDriver` citește din fișierul simulat un interval specificat și scrie pe endpoint-ul de flux, returnând numărul real de byte-uri.

### Pool de buffere și socuri

`MockBufPool` este creat de `NetDriver::buf_pool_new`, păstrează un număr fix de blocuri zero-initializate.

- `total_cap` / `buf_len` / `free_cnt`: numărul total de blocuri, byte-uri per bloc și numărul curent liber.
- Eșecul de alocare raportează `ENOBUFS`, injectarea de epuizare merge pe aceeași eroare.
- `MockManagedBuf` este un bloc împrumutat: `as_slice` dă prefixul inițializat, `cap` dă capacitatea totală a blocului, implementează `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` și `SetLen`; la distrugere, blocul este returnat pool-ului.

`MockSock` este un handle de soc înregistrat pe driver. `MockUnboundSock` este un handle deschis de driver dar încă neîncredințat buclei de evenimente; `sock_adopt` verifică driverul și firul deținut, handle-urile străine raportează `Unsupported`; endpoint-urile acceptate dar neadopsate sunt înregistrate la distrugerea firului deținut, iar driverul eliberează endpoint-ul la pasul următor.

Metodele `NetDriver` includ `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` și `sock_close`; cele două metode de preluare de la socuri std returnează `Unsupported`.

`TcpDriver` acoperă `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` și `tcp_shutdown`; `tcp_connect_with` conectează întâi, apoi trimite bufferul.

`UdpDriver` acoperă `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` și `udp_send_gso`, plus variante non-blocante `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` și `try_send_gso`. Lungimea implicită de segment este 1472 byte, porturile temporare de datagramă pornesc de la 50000.

`UdsDriver` acoperă `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` și `uds_shutdown`; tabelul de monitorizare pe cale garantează că aceeași cale se poate lega o singură dată, adresa locală este reprezentată de adresa nespecificată.

### Extinderea simulării de haos

- `ExtChaosCfg` și `ExtChaosStat`: injectează în mod separat depășirea supravegherii directorului (`watch_overflow_pct`), dezordinea (`watch_reorder_pct`), conflictul de blocare pe octeți (`lock_conflict_pct`), limita de cotă pentru descriptorii UDS (`handle_quota_cap`) și trunchierea mesajelor de control (`cmsg_trunc_pct`).
- Acoperirea contractelor: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, linkuri dure, linkuri simbolice, blocări de interval, marcaje de timp și citire/scriere pe vectori), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` și `TtyDriver`, toate menținute pe un singur nucleu, fără apeluri de sistem și compatibile cu verificările stricte Miri.
