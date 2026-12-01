# hio_ctrl_c

Interfejsy terminalowe, pętle gry czy programy renderujące zwykle nie mogą wywołać `.await` w środku klatki. Gdy proces otrzyma `Ctrl+C`, zostanie natychmiast zakończony w trakcie wypisywania, a stan terminalu nie zdąży zostać przywrócony.

`hio_ctrl_c` instaluje jednorazowy nasłuch sygnałów w runtime'ie [hio](https://crates.io/crates/hio), zapisując `Ctrl+C` (oraz `SIGTERM` w systemach Unix) do bezblokadłowego zaczepu udostępnionego między rdzeniami. Kod aplikacji aktywnie pyta o ten zaczep po zakończeniu każdej klatki.

Przechwycenie sygnału jedynie opóźnia moment zakończenia — nie eliminuje żądania wyjścia: po wykryciu sygnału to wywołujący decyduje, czy przywrócić terminal, zapisać postęp, czy zakończyć się bezpośrednio.

## Użycie

Przykładowy kod znajduje się w [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Komenda uruchomienia: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Oczekiwanie na Ctrl+C i raportowanie wyniku
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` musi być wywoływany wewnątrz runtime'u hio. Zwrócenie `false` oznacza, że nie ma aktywnego runtime'u, a domyślne zachowanie systemu operacyjnego pozostaje bez zmian.

### Cykliczne sprawdzanie w pętli klatek

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Narysowanie klatki, a następnie sprawdzenie, czy otrzymano przerwę
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` wykonuje jedynie jedno odczytanie w trybie acquire — nie alokuje i nie blokuje, więc może być wywoływane w każdej klatce na gorącej ścieżce.

### Powiadamianie między rdzeniami

`flag()` zwraca wewnętrzny `hio::signal::ShutdownFlag`; koszt sklonowania to jedno zwiększenie licznika odwołań. Znacznik można przekazać innym rdzeniom wykonawczym lub wątkom blokującym do cyklicznego sprawdzania.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Przekazanie flagi innemu rdzeniowi wymagającemu wykrywania zakończenia
  while !flag.hit() {
    // ...
  }
}
```

### Jednorazowe czyszczenie przed zakończeniem

`watch_with` wywołuje zamykany blok przy pierwszym otrzymaniu sygnału — idealny do przywracania terminala, zapisywania na dysk lub wypisywania statystyk; powtórne sygnały nie wywołują go ponownie.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Przywrócenie terminala, zapisanie postępu
  }));
  // Główna pętla
}
```

Gdy wymagane jest jednoczesne nasłuchiwanie `SIGTERM` w systemach Unix, należy użyć `watch_shutdown` lub `watch_shutdown_with`.

## Interfejs

### CtrlC

Sklonowalny zaczep oraz punkty wejścia nasłuchu.

- `CtrlC::new()`: tworzy nieaktywny zaczep, nie instalując obsłużnika sygnałów.
- `watch()`: instaluje nasłuch `Ctrl+C` w bieżącym runtime'u hio; zwraca, czy instalacja powiodła się.
- `watch_shutdown()`: dodatkowo nasłuchuje `SIGTERM` w systemach Unix; w systemie Windows nasłuchuje wyłącznie `Ctrl+C`.
- `hit()`: czy zaczep został ustawiony sygnałem lub ręcznym żądaniem.
- `set()`: ręczne ustawienie — przydatne do testów, niestandardowych skrótów klawiszowych lub przekazywania innych sygnałów zakończenia.
- `flag()`: klonuje wewnętrzny `ShutdownFlag` do cyklicznego sprawdzania przez inne rdzenie.

Każde wywołanie `watch` / `watch_shutdown` instaluje niezależne zadanie nasłuchujące, przypisane do bieżącego runtime'u, które pozostaje aktywne przez cały cykl życia tego runtime'u.

### watch_with i watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Instaluje nasłuch w bieżącym runtime'ie i wykonuje `on_signal` jednokrotnie przy pierwszym otrzymaniu sygnału. Zamykany blok działa w kontekście zadania sygnałowego i nie może blokować; jeśli wymagane jest asynchroniczne czyszczenie, należy obudzić zadanie aplikacji przez kanał.

Zwrócenie `false` oznacza brak aktywnego runtime'u hio — nasłuch nie został zainstalowany.

## Zależność od hio::signal

Zaczep bezpośrednio wykorzystuje `hio::signal::ShutdownFlag` — brak drugiego kanału ani blokady:

- `CtrlC` to cienka warstwa nad `ShutdownFlag`, odpowiedzialna za znalezienie sterownika bieżącego runtime'u podczas wywołania `watch`.
- Zaplecze sygnałów, deduplikacja i wybudzanie między rdzeniami dostarcza `hio::signal`; niniejszy crate nie rejestruje żadnego stanu globalnego.
- Obsługiwane są systemy Unix i Windows; inne cele kompilacji powodują błąd w czasie kompilacji.
