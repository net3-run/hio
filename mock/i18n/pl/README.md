[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Deterministyczny backend chaosu hio — dostarcza odtwarzalną iniekcję awarii, czysto pamięciowy system plików i sieci oraz zegar z ręcznym avansowaniem dla pętli zdarzeń pojedynczego rdzenia. Umieszcza wysyłanie, ukończenie, anulowanie i odzyskiwanie operacji typu completion w jednej pętli testowej, dzięki czemu ścieżki zero-copy, wypożyczania buforów i odzyskiwania stron można wielokrotnie weryfikować bez rzeczywistego jądra.

## Główne cechy

- Iniekcja awarii w pojedynczym rdzeniu: wszystkie operacje są kolejkowane na sterowniku tego samego wątku, a na podstawie nasienia wstrzykiwane są nieuporządkowane ukończenia, skrócone transfery, wyczerpanie buforów zarządzanych oraz spóźnione ukończenia.
- Paginowana tablica slotów: `PagedSlab` pomieści 64 aktywnych slotów w stronach 4 KB; całkowicie puste strony są uwalniane podczas okresowego lub ręcznego odzyskiwania na podstawie progu progwatera wykładniczej średniej ruchomej; odzyskiwanie podnosi `gen_floor`, więc spóźnione ukończenia nie trafują w ponownie użyte sloty.
- Dwufazowe zero-copy: `tcp_send_zc` najpierw odbiera ukończenie z `MORE` (bufor nadal trzymany przez jądro), a dopiero potem `NOTIF` budzi zadanie i zwraca tę samą blokadę; gdy zadanie jest porzucane, żeton `ManuallyDrop` utrzymuje własność w slocie, a uwolnienie następuje dopiero przy nadejściu powiadomienia.
- Czysto pamięciowy backend: `MockFs` przechowuje drzewo katalogów i treści plików, `MockNet` łączy końcówki strumieniowe pierścieniami bajtów; datagramy obsługują zbiorczą komunikację, offload segmentacji i bity ECN.
- Iniekcja sygnałów w pamięci: `SignalState` utrzymuje monitorowanie `MockSignal` za pomocą wolnej listy slotów, a `inject_signal` i `inject_signal_err` utrwalają dostarczenie i awarie według bitmapy sygnałów; między kolejnymi `await` nie dochodzi do utraty zdarzeń, bez potrzeby wywołań systemowych ani instrukcji atomowych.
- Ręczny zegar: `MockClock` nie odczytuje czasu systemu operacyjnego; jest awansowany krok po kroku przez pętlę testową, a sterownik awansuje go dokładnie o 1 ms na krok.
- Odtwarzalność z nasionem: to samo nasienie `ChaosCfg` generuje identyczną sekwencję awarii, a liczniki i zmiany slotów/stron można porównywać krok po kroku.

## Układ plików

| Plik                     | Zawartość                                                                                                    |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Eksport modułów; interfejs publiczny jest importowany z korzenia pakietu.                                    |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` i strumień losowości.                              |
| `src/clock.rs`           | `MockClock` i stała liczby nanosekund na milisekundę.                                                        |
| `src/wake.rs`            | `MockWake`, rejestracja budzenia lokalna dla wątku i numer sterownika.                                       |
| `src/signal.rs`          | `SignalState`, `MockSignal` i wolna lista slotów sygnałów.                    |
| `src/topo.rs`            | `MockTopo` i stały układ 12 procesorów.                                                                      |
| `src/fs.rs`              | Czysto pamięciowe drzewo katalogów `MockFs` i uchwyty `MockFile`.                                            |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` i `MockUnboundSock`.                                  |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, kolejki operacji i różne zadania asynchroniczne.                               |
| `examples/mock_chaos.rs` | Pełna demonstracja: topologia, zero-copy, anulowanie, pliki, wypożyczone bufory, odzyskiwanie stron i zegar. |

## Użycie i interfejs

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

Pełny działający przykład znajduje się w [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Interfejs

### Sterownik i platforma

`MockPlatform` implementuje `Platform`: `probe_topo` zwraca `MockTopo`, `new_driver` zwraca sterownik i uchwyt budzenia; typy asocjacyjne `Topo`, `Wake` i `Driver` to odpowiednio `MockTopo`, `MockWake` i `MockDriver`.

`MockDriver` przechowuje stan całej pętli testowej i może być używany wyłącznie w wątku, w którym go utworzono.

- `new` / `with_chaos`: tworzy sterownik w spoczynku na podstawie `DriverCfg` albo z jawną konfiguracją chaosu; oba zwracają `Rc<Self>` i `MockWake`.
- `tick`: przenosi kolejki tymczasowe do listy operacji w toku i wykonuje jeden krok; zwraca liczbę ukończonych w tym kroku operacji.
- `advance_clock` / `now_ns`: ręczne awansowanie lub odczyt czasu symulacji.
- `chaos_stat`: pobranie snapshotu liczników.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: liczba slotów w toku, liczba stron 4 KB, dolny próg pokolenia i kumulatywna liczba odzyskanych stron.
- `tcp_pair` / `uds_pair`: utworzenie sparowanych połączonych końcówek strumieniowych.
- `set_direct_supported`: wybranie, czy akceptować otwarcie bez bufora.
- `take_wake_cnt` / `take_wake_record`: odczytanie i zerowanie lokalnego rejestru budzeń; druga zwraca dodatkowo ostatni rdzeń źródłowy zarejestrowany w wątku właścicielskim przez `wake_from_core`.
- Implementacja `Clock`: `now_ns` przekierowuje do zegara symulacji.
- Implementacja `IoDriver`: `flush_submit` przenosi kolejki tymczasowe, `submit_wait` wykonuje jeden krok, `reclaim_idle` natychmiast odzyskuje wolne strony, `local_wake` zwraca uchwyt budzenia wskazujący na bieżącą pętlę.
- Jednocześnie implementuje `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` i `FsDriver`, kolejkując żądania plików i gniazd w tej samej liście operacji w toku.

### Konfiguracja chaosu i liczniki

`ChaosCfg` opisuje wskaźniki awaryjności; pola procentowe są ograniczane do 100 przy ustawianiu przez metody `with_*`.

- `seed`: nasienie odtwarzalnego strumienia losowości.
- `reorder_pct`: procent ukończeń w nieuporządkowanej kolejności.
- `short_io_pct`: procent transferów uciętych.
- `short_max_len`: maksymalna liczba bajtów skróconego transferu.
- `enobufs_pct`: procent nieudanych alokacji buforów zarządzanych.
- `zc_notif_delay_max`: maksymalna liczba taktów opóźnienia przed powiadomieniem zero-copy.
- `stale_cqe_pct`: procent spóźnionych ukończeń.
- `reclaim_every_tick`: co ile taktów odzyskiwać wolne strony; zero oznacza wyłączenie.
- `new`: konfiguracja spoczynkowa, bez iniekcji awarii; `Default` jest równoważne `new(0)`.
- `stress`: konfiguracja o wysokim natężeniu — nieuporządkowane 40%, skrócone transfery 35%, limit skrócenia 64 B, wyczerpanie 15%, opóźnienie powiadomienia 3 takty, spóźnione 30%, odzyskiwanie co 16 taktów.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: nadpisanie odpowiednich pól po kolei.

`ChaosStat` przechowuje liczniki: `submit_cnt` — liczba wysłań, `complete_cnt` — liczba ukończeń, `reorder_cnt` — liczba nieuporządkowań, `short_io_cnt` — liczba skróconych transferów, `enobufs_cnt` — liczba wyczerpań (zarówno wyczerpanie puli, jak i wyczerpanie wstrzykowane), `zc_more_cnt` — liczba pierwszych ukończeń z `MORE`, `zc_notif_cnt` — liczba ukończeń powiadomieniowych, `cancel_cnt` — liczba porzuconych zadań w toku, `orphan_drop_cnt` — liczba uwolnionych slotów osieroconych (uwolnione przy ukończeniu sloty osierocone i uwolnione przy destrukcji nieprzyjęte końcówki), `stale_cqe_injected_cnt` — liczba wstrzykanych spóźnionych ukończeń, `stale_cqe_ignored_cnt` — liczba porzuconych spóźnionych ukończeń, `reclaim_page_cnt` — liczba odzyskanych stron.

`MOCK_ENOBUFS_MSG` to komunikat błędu towarzyszący wstrzykiwanemu wyczerpaniu; `is_enobufs` sprawdza, czy błąd pochodzi z tej iniekcji — warunek: `OutOfMemory` i komunikat zawiera `ENOBUFS`.

### Topologia

`MockTopo` symuluje 2 węzły NUMA; każdy węzeł ma 2 rdzenie wydajnościowe i 2 rdzenie energooszczędne, każdy rdzeń wydajnościowy ma 2 bratnich wątków SMT — łącznie 12 logicznych procesorów.

- `new` / `with_cpu_li` / `Default`: konstrukcja domyślnego układu lub układu na podstawie listy procesorów podanej przez wywołującego.
- `reset_pin`: wyczyszczenie zapisu przypięcia do rdzenia dla bieżącego wątku.
- `Topology`: `probe` zwraca stały układ, `allowed_cpu_li` podaje listę procesorów, `pin_current` rejestruje bieżący procesor, `pin_verify` weryfikuje zapis.

### Budzenie

`MockWake` to uchwyt budzenia międzywątkowego, implementujący `RemoteWake`.

- `wake` / `wake_from_core`: w wątku właścicielskim zwiększają licznik; `wake_from_core` dodatkowo rejestruje rdzeń źródłowy; w innym wątku oba wywołują jedynie `Thread::unpark`, bez modyfikacji rejestru.
- Budzenie nadejść po zniszczeniu sterownika nie przywraca wpisu rejestru; rejestr lokalny dla wątku nie pozostaje zawieszony.
- `MockDriver::take_wake_record` odczytuje i zeruje licznik oraz ostatni rdzeń źródłowy; `take_wake_cnt` zwraca tylko licznik, również zerując ten wpis.

### Zegar

`MockClock` to monotoniczny zegar nie odczytujący czasu systemu operacyjnego.

- `new`: zatrzymuje się w chwili zero.
- `now_ns` / `tick_cnt`: bieżąca liczba nanosekund i liczba wykonanych kroków.
- `advance` / `advance_ns`: awansowanie o przedział czasowy lub liczbę nanosekund, z nasyceniem.
- `step_tick`: awansuje o podaną liczbę nanosekund i zwiększa licznik kroków o jeden.
- `Clock::now_ns`: o tej samej nazwie co metoda inherentna, przekierowuje do tego samego odczytu.

### System plików

`MockFs` to czysto pamięciowa implementacja pod `FsDriver`: katalogiem głównym jest `/`, ścieżki są rozdzielane znakami `/` i `\` oraz redukowana `.` i `..`, każdy otwarty plik odpowiada jednemu uchwytowi, a lista katalogu jest sortowana po nazwie. `MockFile` to uchwyt z numerem, implementujący `Debug`.

- Przy otwieraniu sprawdzane są flagi `direct`, `create`, `create_new` i `truncate`; ścieżka nadrzędna musi być katalogiem, powtórne tworzenie zwraca `AlreadyExists`.
- Odczyt i zapis są kontrolowane pod kątem uprawnień zgodnie z trybem otwarcia; dołączanie zapisuje na końcu pliku; zapis rozszerza plik zerami; `file_alloc` jedynie rezerwuje pojemność; `file_set_len` zmienia długość.
- Operacje katalogowe obejmują tworzenie, rekurencyjne tworzenie, usuwanie pliku, usuwanie pustego katalogu, zmiana nazwy, synchronizację katalogu i listowanie; katalogu głównego nie można usunąć ani zmienić nazwy, a zmiana nazwy nie może przenieść katalogu do własnego poddrzewa.
- Nieprawidłowy UTF-8 w ścieżce, przekroczenie zakresu przestrzeni adresowej, nie pusty katalog i podobne sytuacje są mapowane na odpowiednie `io::ErrorKind`.

Typem asocjacyjnym `File` w `FsDriver` jest `MockFile`; metody obejmują `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` oraz `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` w `SendFileDriver` odczytuje wskazany zakres z pliku symulacji i zapisuje go do końcówki strumieniowej; zwraca faktyczną liczbę bajtów.

### Pula buforów i gniazda

`MockBufPool` tworzony przez `NetDriver::buf_pool_new` przechowuje stałą liczbę zerowatych bloków.

- `total_cap` / `buf_len` / `free_cnt`: całkowita liczba bloków, liczba bajtów na blok i bieżąca liczba wolnych.
- Nieudane pobranie bloku zgłasza `ENOBUFS`; wstrzykiwane wyczerpanie prowadzi do tego samego błędu.
- `MockManagedBuf` to wypożyczony blok: `as_slice` zwraca zainicjowany prefiks, `cap` zwraca pełną pojemność bloku; implementuje `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` i `SetLen`; przy destrukcji zwraca blok do puli.

`MockSock` to uchwyt gniazda zarejestrowany w sterowniku. `MockUnboundSock` to uchwyt otwarty przez sterownik, ale jeszcze nie przekazany pętli zdarzeń; `sock_adopt` weryfikuje sterownik i wątek właścicielski, obcy uchwyt zgłasza `Unsupported`; przyjęte, ale nieprzyjęte uchwyty są rejestrowane przy destrukcji w wątku właścicielskim, a sterownik uwalnia końcówkę przy następnym kroku.

Metody `NetDriver`: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` i `sock_close`; dwie metody przejmujące gniazda z biblioteki standardowej zwracają `Unsupported`.

`TcpDriver` obejmuje `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`; `tcp_connect_with` najpierw łączy, a następnie wysyła bufor.

`UdpDriver` obejmuje `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` i `udp_send_gso`; dostępne są też wersje nieblokujące: `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` i `try_send_gso`. Domyślny rozmiar segmentu to 1472 B; porty tymczasowe dla datagramów przydzielane od 50000.

`UdsDriver` obejmuje `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`; tabela nasłuchiwania po ścieżce gwarantuje, że dana ścieżka może zostać powiązana tylko raz; adres lokalny jest reprezentowany adresem niesprecyzowanym.

### Rozszerzenie symulacji chaosu

- `ExtChaosCfg` i `ExtChaosStat`: odpowiednio iniekcja przepełnienia monitoringu katalogów (`watch_overflow_pct`), zmiany kolejności (`watch_reorder_pct`), konfliktów blokady bajtowej (`lock_conflict_pct`), górnego limitu kwoty uchwytów UDS (`handle_quota_cap`) i obcięcia komunikatów kontrolnych (`cmsg_trunc_pct`).
- Zakres pokrycia: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, twarde dowiązania, linki symboliczne, blokady zakresowe, znaczniki czasowe i odczyt/zapis wektorowy), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` i `TtyDriver` – wszystkie działają na pojedynczym rdzeniu bez wywołań systemowych i są kompatybilne ze ścisłymi kontrolami Miri.
