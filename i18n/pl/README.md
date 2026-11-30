# hio

Przenośna międzyplatformowo, jednowątkowa per-rdzeń, niskozapamięciowa asynchroniczna maszyna wykonawcza, zaprojektowana specjalnie dla silników pamięci masowej i wieloshlakowych transferów sieciowych.

Każde jądro wykonawcze niezależnie uruchamia prywatną pętlę zdarzeń i pulę pamięci, eliminując operacje atomowe i walkę o blokadę na ścieżkach gorących, a po opadnięciu szczytu dużej współbieżności automatycznie zwraca wolną pamięć fizyczną systemowi operacyjnemu.

## Kluczowe cechy

- Scheduling jednowątkowy: 56-bajtowy nagłówek zadania z licznikiem przesuniętym, 2 KB stałego pierścienia gotowości z intruzywną listą wiązaną przepełnień, 4 KB warstwowego koła czasowego opartego na bitmapie, pamięć rezydentna pojedynczego rdzenia poniżej 64 KB, zero instrukcji atomowych na ścieżce gorącej.
- Elastyczna reklamacja stron fizycznych: 4 KB mikrostronicowa dwuwarstwowa tablica slotów bitmapowych z monotonicznym dolnym ograniczeniem generacji zapobiegającym fałszywym trafieniom, pięciostopniowa wypośrodkowana pula buforów stron z automatycznym zwracaniem pamięci fizycznej przez zsuwany próg, pamięć użytkownika dla stu tysięcy nieaktywnych połączeń poniżej 13 MB.
- Natywne sterowniki dla wszystkich platform: Linux na nowoczesnych jądrach (5.1+) domyślnie używa `io_uring`, zachowując odciążanie zadań przez jądro, a na starszych jądrach lub w ograniczonych kontenerach automatycznie wraca do `epoll`; backend można określić za pomocą `RuntimeBuilder::backend` / `Backend` lub `HIO_LINUX_BACKEND`, a faktycznie używany backend sprawdzić przez `Runtime::backend()`; macOS dopasowuje klasy usług do rdzeni wydajnościowych i energooszczędnych oraz obsługuje wskazówki dotyczące liczby bajtów zdarzeń; Windows łączy zerobajtowe sondowanie aktywności z bez wątkowym pierścieniem wejścia/wyjścia. Pakiety dla poszczególnych platform są kompilowane niezależnie i w izolacji.
- Automatyczne dostrajanie do platformy: podczas kompilacji wykrywany jest tryb niskiego poboru energii, limit CPU cgroup i lokalny węzeł NUMA; system automatycznie przechodzi na oczekiwanie na przerwania, unika wątków odpytywania jądra i przydziela kolejki pierścieniowe w węźle lokalnym; priorytet wątków blokujących jest obniżany zależnie od platformy (klasa usług w tle w macOS, EcoQoS w Windows, ograniczenie do zbioru rdzeni energooszczędnych w systemie Linux), a ustawienia można nadpisać za pomocą `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortogonalne segmentowanie funkcjonalności: podstawy sieciowe, transfer strumieniowy, datagramy, gniazda lokalnego obszaru, odczyt i zapis plików, rozwiązywanie nazw domen, szyfrowany transfer i żądania hiperłączy są odseparowane od siebie, funkcje włączane na żądanie, nieaktywne moduły mają zerowy koszt kompilacji.
- Czyste użyczanie własności: cała architektura oparta na modelu użyczania własności i zarządzanych okien zero-copy, szyfrowane strumienie stosują in-place szyfrowanie/odszyfrowanie bez podwójnego bufora z obsługą offloadingu do jądra, silnik żądań wykorzystuje osadzane klucze witryn i wektorowe skanowanie o szerokości słowa.

## Ocena wydajności

Porównanie z `tokio`, `smol`, `compio`, `monoio` oraz różnymi bibliotekami kanałów, kolejek i buforów bajtowych na tych samych 11 maszynach fizycznych, obejmujące Linux (x86_64, aarch64), macOS i Windows, łącznie 100 porównywalnych scenariuszy.

Średnia geometryczna przyspieszenia względem najlepszego konkurenta (wartość większa niż 1 oznacza, że hio jest szybsze):

| Platforma | Liczba hostów | Przyspieszenie |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Prymitywy synchronizacji, rozwiązywanie nazw domen, sygnały, timery i tworzenie zadań wyraźnie prowadzą; echo małych pakietów sieciowych i tablica slotów wciąż pozostają w tyle, a różnice i punkty do poprawy są zapisane w [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Zestawienie kategorii, porównania scenariusz po scenariuszu i szczegóły per maszyna znajdują się w [raporcie z oceny](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Warstwowa struktura pakietów

Projekt obejmuje 31 członków przestrzeni roboczej: sześć warstw wraz z warstwą bazową POSIX obejmuje łącznie 30 podstawowych crate’ów, a dodatkowo dostępny jest pakiet testów porównawczych różnych środowisk uruchomieniowych `hio_bench`.

1. Warstwa kontraktów: `hio_trait` (protokół dekompozycji buforów, topologia sprzętowa, wybudzanie między rdzeniami i ortogonalne cechy sterowników).
2. Warstwa fundamentu: `hio_slab` (intruzywne listy wiązane i tabele slotów mikrostron), `hio_buf` (dekompozycja surowych wskaźników, nieatomowe bufory wycinków, pięciopoziomowa pula pamięci i uniwersalne kombinatory strumieni), `hio_queue` (międzyprocesowy pierścień pamięci współdzielonej bez blokad, tabele slotów z blokadami sekwencyjnymi i synchronizacja przez oczekiwanie na adres).
3. Warstwa bazowa POSIX: `hio_posix` (opakowania POSIX wspólne dla backendów systemów Linux i macOS), `hio_linux_sys` (prymitywy systemowe wspólne dla dwóch pętli zdarzeń systemu Linux), `hio_fsblock` (blokujący silnik operacji na plikach), `hio_reactor` (silnik gotowości wspólny dla dwóch pętli zdarzeń POSIX).
4. Warstwa backendów: `hio_uring` (bezpośredni dostęp do pierścienia `io_uring` bez warstw opakowujących), `hio_linux` (automatyczny dobór `io_uring` i `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend deterministycznych testów chaosu działający wyłącznie w pamięci `hio_mock` oraz backend bare-metal `hio_bare`.
5. Warstwa planowania: `hio_exec` (jednordzeniowa pętla zdarzeń i leniwie uruchamiana pula blokująca), `hio_sync` (prymitywy synchronizacji umieszczane bezpośrednio na stosie, bez alokacji na stercie), `hio_mesh` (siatka kanałów międzyrdzeniowych alokowana leniwie, na żądanie), `hio_chan` (blokujące i asynchroniczne kanały bez blokad).
6. Warstwa domenowa: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` i `hio_req`.
7. Warstwa fasady: `hio_macro` (makra proceduralne korzystające wyłącznie z biblioteki standardowej i pozbawione zależności) oraz statycznie komponowana fasada najwyższego poziomu `hio`.
8. Pakiet testów porównawczych: `hio_bench` (testy porównawcze różnych środowisk uruchomieniowych).

## Użycie i interfejsy

Podział zadań i ewolucję architektury opisano w [issue](https://atomgit.com/net3/hio/tree/main/issue). Nazwa pakietu pakietu fasadowego to `hio_runtime`, a nazwa biblioteki to `hio`.

Fasada domyślnie aktywuje wyłącznie `macro`; poniższy przykład jednordzeniowy wymaga włączenia funkcji `req` (implikuje `tcp`, `dns`, `tls`, `fs`), przykład wielordzeniowy wymaga włączenia `tcp`.

Minimalistyczny przykład uruchomienia na jednym jądrze:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Utwórz klienta i wyślij żądanie HTTPS, odczytaj pełne ciało odpowiedzi
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Przykład symetrycznego nasłuchu wielujądrowego (zerowy koszt kolejkowania międzyjądrowego):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Powiąż i ponownie użyj adresu nasłuchu
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Odbiór w oknie hostowanym, a następnie zapis z powrotem bez kopiowania w niezmienionej postaci
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
