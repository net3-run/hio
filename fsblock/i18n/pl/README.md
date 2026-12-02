# hio_fsblock

Współdzielony silnik blokującego dostępu do plików dla backendów gotowości w hio, obsługiwany przez Linux `epoll` i macOS `kqueue`: opóźniony start pojedynczego wątku pracowniczego poola dyskowego, bezpieczne wobec anulowania międzywątkowo uchwyty plików oraz ogólna implementacja `FsDriver` i `FsExtDriver`.

Pętla gotowości nie może bezpośrednio napędzać zwykłych plików, dlatego wszystkie operacje potencjalnie blokujące są delegowane do wątku pracowniczego poola dyskowego. Po scentralizowaniu silnika w jednym miejscu oba backendy zachowują jedynie pętlę zdarzeń i tabelę gotowości, nie przechowując już osobno kodu systemu plików.

## Kluczowe cechy

- Opóźniony start poola dyskowego: `FsPool` tworzy jedyny wątek pracowniczy dopiero przy pierwszej operacji plikowej; czyste pętle sieciowe nie zajmują wątku dyskowego ani pamięci pierścieni; `start_with_hook` pozwala przy starcie wątku pracowniczego żądać klasy wykonania lub przypisania do rdzenia.
- Haki drenowania: `FsPool` implementuje jednocześnie `hio_posix::aux::AuxDrain` i `hio_trait::AuxDrain`; pętla gotowości może drenaować ukończone elementy przed uśpieniem, stosując dowolny z tych kontraktów.
- Pojedyncze sloty pierścieni w granicach wiersza cache: rdzeń i wątek pracowniczy przekazują zadania przez dwa wyśrodkowane do 128 B pierścienie single-producer/single-consumer; `FsOp`, `SubJob` i `DoneJob` są ograniczone do jednego wiersza cache.
- Uchwyty bezpieczne wobec anulowania: `BlockFile` współdzieli deskryptory przez `Rc<OwnedFd>`; operacje w toku nadal kotwiczą deskryptor nawet po późniejszym porzuceniu uchwytu; dopiero ostatni właściciel faktycznie go zamyka.
- Bufory pozostają na przypisanym rdzeniu: zdemontowane bufor są przywracane przez gwaranta [hio_slab](https://docs.rs/hio_slab) i uwalniane po zakończeniu lub anulowaniu; porzucone obciążenia oczekują przy slocie i zawsze są destruowane na rdzeniu, który je utworzył.
- Zjednoczony kontrakt plikowy: `FsBlockHost` abstrahuje pętlę backendu i pool dyskowy; moduł `op` dostarcza implementacje generyczne: open/read/write/sync/alloc/advise/stat, operacje katalogowe, odczyt/zapis hash, blokady zakresów bajtów oraz operacje linków.
- Semantyka zapisu append: zapisy hash przez uchwyty appendowe idą przez `writev`; flaga `O_APPEND` nie jest odrzucana przez `pwritev` na XNU, a parametr offsetu nie nadpisuje istniejącej zawartości.
- Skupienie różnic platformowych: różnice Linux/Darwin dotyczące `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` itd. pozostają w gałęziach `cfg` w `hio_posix`; ten pakiet odpowiada wyłącznie za harmonogramowanie i cykl życia uchwytów.

## Bramki funkcji

| Nazwa funkcji     | Włączane łącznie | Nowe możliwości                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Pusta funkcja domyślna | Brak       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost` |

Na celach innych niż Unix nie kompiluje się żadnego modułu; crate nadal buduje się poprawnie, co ułatwia sprawdzanie przekrojów całego workspace.

## Układ plików

- `src/lib.rs`: organizacja modułów i bramki platformowe.
- `src/pool.rs`: opóźniony start poola dyskowego, dwa pierścienie SPSC, przesyłanie, anulowanie, odzyskiwanie i wątek pracowniczy.
- `src/file.rs`: uchwyt `BlockFile` ze współdzielonymi między anulowaniami deskryptorami.
- `src/op.rs`: `FsBlockHost`, generyczne implementacje operacji `FsDriver`/`FsExtDriver` oraz makra `fs_driver_impl!` / `fs_ext_driver_impl!` do przekazywania w backendach.

## Użycie i interfejs

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimalny uchwyt wybudzania: po zakończeniu operacji pool dyskowy służy do wybudzania przypisanej pętli zdarzeń.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstrukcja uruchamia wątek pracowniczy; kolejne operacje plikowe są jednorodnie przesyłane do dwóch pierścieni SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Pool dyskowy

`FsPool::start` uruchamia jedyny wątek pracowniczy; `start_with_hook` pozwala przy starcie wątku pracowniczego ustawić klasę wykonania lub przypisanie do rdzenia; `submit` i `submit_batch` zwracają `FsFuture` — porzucenie future anuluje operację. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` i `worker_qos` ujawniają stan działania; `reclaim_idle` odzyskuje wolne sloty.

### Uchwyt pliku

`BlockFile::from_owned_fd` opakowuje deskryptor; `cloned_fd` — każda operacja w toku trzyma po jednym `Rc<OwnedFd>`; `detach_fd` odczepia deskryptor przed zamknięciem; `belongs_to` sprawdza, czy uchwyt należy do bieżącego drajwera.

### Operacje drajwera

`FsBlockHost` abstrahuje pętlę backendu i pool dyskowy; generyczne funkcje w `hio_fsblock::op`, takie jak `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` itd., przesyłają żądania do poola i zwracają pełne implementacje `FsDriver`/`FsExtDriver`.
