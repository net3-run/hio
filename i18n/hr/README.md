# hio

Krozplatformni asinkroni runtime s jednim nizom po jezgri i niskom potrošnjom memorije, namijenjen za sustave za skladištenje i višestruke mrežne kanale za prijenos.

Svaka izvršna jezgra samostalno pokreće privatni event loop i bazen memorije, u toplim stazama eliminira atomske operacije i konkurenciju za zaključavanje, a nakon povlačenja vrhunaca visoke konkurencije automatski vraća slobodnu fizičku memoriju operacijskom sustavu.

## Procjena performansi

Nativno kompilirano na 11 stvarnih uređaja; usporedba na istom stroju s `tokio`, `smol`, `compio`, `monoio` te raznim kanalima, redama i knjižnicama bajtnih bafera. Obuhvaća Linux (x86_64, aarch64), macOS i Windows, ukupno 103 usporediva scenarija. Geometrijska srednja brzina ubrzanja za sve scenarije iznosi ×1.4 (veće od 1 znači da je hio brži):

| Platforma | Broj domaćina | Geometrijska sredina omjera ubrzanja |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Sinkronizacijske primitive (×6.6), rezolviranje domena (×4.4), tajmeri (×3.8), signali (×3) i generiranje zadataka (×2.6) su ispred, kanali, mreža i klijent za upite izjednačeni su s bazom (×1), samo tablica slotova (×0.7) još zaostaje; stavke poboljšanja zabilježene su u [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategorizirani sažetak, usporedba po scenarijima i detalji po podjednicama pogledajte u [izvještaju o testiranju](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Ključne značajke

- Zakazivanje jednog jezgra: zaglavlje posla s odmaknutim brojanjem od 56 B, fiksni spremni prsten od 2 KB u kombinaciji s invazivnim preplavnim popisom, hijerarhijski vremenski kotač s bitmapom od 4 KB, rezidentna memorija jednog jezgra ispod 64 KB, nula atomskih naredbi na vrućem putu.
- Elastično povlačenje fizičkih stranica: dvoslojna tablica slotova bitmapa za 4 KB mikrostranice s nulom diskriminante u suradnji s `PagedGenSlab`-om i monotonim donjim granicama generacija za sprječavanje lažnih pogodaka; petoslojni bufer poravnan na stranice automatski vraća fizičku memoriju prema klizišnoj razini; u kombinaciji s neovisnim crate-om `hio_idle`, na Linuxu 20.000 slobodnih TCP veza zauzima samo 15 bajtova heapsa po vezi (311,2 KiB ukupnog heapsa, vidi [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) i [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Nativalni pogoni za sve platforme: Linux na modernim jezgrama (5.1+) po zadanom koristi `io_uring` uz očuvanje offloada na jezgru, a na starijim jezgrama ili u ograničenim kontejnerima automatski se vraća na `epoll`; pozadinu je moguće specificirati putem `RuntimeBuilder::backend` / `Backend` ili `HIO_LINUX_BACKEND`, a stvarnu pozadinu upituje `Runtime::backend()`; macOS prilagođava razinu usluge velikih i malih jezgri te byte-level event hints; Windows integrira zero-byte provere aktivnosti i beznitne I/O prstenove. Svaka platforma ima odvojeno pakovanje i izoliranu kompilaciju.
- Platformski adaptivno podešavanje: pri gradnji detektiraju se niska potrošnja, cgroup CPU kvota i NUMA lokalni čvorovi, automatski se prelazi na čekanje prekida, izbjegavaju se kernel polling nitovi te se prstenaste redove dodjeljuju na lokalnom čvoru; blokirajuće niti se po platformama degradiraju (macOS pozadinska razina usluge, Windows EcoQoS, Linux ograničenje na skup efikasnosnih jezgri), preglasava se putem `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortoogonalni rezovi sposobnosti: mrežni temelj, strujno prijenos, datagrami, lokalni domenski soketovi, čitanje i pisanje datoteka, rezolucija domena, šifrirani prijenos i hipertextualni zahtjevi međusobno su odvojeni, značajke se aktiviraju po potrebi, neaktivirani moduli nose nulo troška kompilacije.
- Čisto posudbanje vlasništva: cijeli stack temeljen na posudbanju vlasništva i nultom kopiranjem u upravljanom prozoru, šifrirani tokovi koriste in-place šifriranje i dekodiranje bez dvostrukog bafera s podrškom za isključivanje u jezgri, motor zahtjeva koristi ugrađene ključeve stranice i vektorsko skeniranje širine riječi.

## Hierarhijska struktura paketa

Projekt sadrži 33 člana radnog prostora: 30 jezgrinih crate-ova podijeljenih u sedam skupina — ugovori, temelj, POSIX osnove, backend, raspoređivanje, domena i fasada — te evaluacijski alat preko različitih runtimeova `hio_bench`, neovisni benchmarks usporedbe slobodne memorije `hio_bench_mem` i paket prilagodbe za Ctrl+C `hio_ctrl_c`.

1. Sloj ugovora: `hio_trait` (protokol dekompozicije buffera, hardverska topologija, međujezgrena buđenje i ortogonalni driverski traits).
2. Temeljni sloj: `hio_slab` (invazivni linked lists i slot tablice mikro-stranica), `hio_buf` (dekompozicija golih pokazivača, neatomski slice bufferi, petokorakni pool memorije i općeni stream kombinatori), `hio_queue` (međuprocesni bez-zaključnih shared memory prsten, sequence-lock tablice slotova i address-wait sinkronizacija).
3. POSIX osnova: `hio_posix` (POSIX omotač koji dijele Linux i macOS pozadinski sloj), `hio_linux_sys` (sistemske primitive koje dijele dva Linux ciklusa događaja), `hio_fsblock` (blokirajući datotečni pokretič, generira usmjeravanje datotečnih pogona pomoću `fs_driver_impl!`), `hio_reactor` (pokretič spremnosti koji dijele dva POSIX ciklusa događaja, generira usmjeravanje soketnih pogona pomoću `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` i `uds_driver_impl!`).
4. Pozadinski sloj: `hio_uring` (bez omotača, izravna poveznica s `io_uring` prstenom, multi-shot čekaoci dijele `multishot` automat), `hio_linux` (automatska adaptacija `io_uring` i `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, deterministički kaos-testni pozadinski sloj u čistoj memoriji `hio_mock` i bare-metal pozadinski sloj `hio_bare`. Soketni i datotečni pogoni za `hio_epoll` i `hio_mac` generirani su makrima iz osnovnog sloja; zadržavaju se samo ciklus događaja, javni handlevi i pozivi sustava platforme.
5. Scheduler sloj: `hio_exec` (single-core event loop i lazy-start blok pool), `hio_sync` (stack-inline zero-heap-alloc sync primitivi), `hio_mesh` (lazy-alloc on-demand međujezgrena kanal mreža), `hio_chan` (blokirajuće i asinkrone bez-zaključnih kanale).
6. Sloj domene: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` i `hio_req`.
7. Sloj fasade: `hio_macro` (proceduralni makro s nulom ovisnosti i čistom standardnom bibliotekom) i vrhunska statička sastavna fasada `hio` (ime paketa i ime biblioteke su oba `hio`, internim simbolima za prilagodbu i spajanje zatvoreno je s `#[doc(hidden)]`, značajka `idle-poll` zadržana je isključivo u ovom sloju fasade).
8. Prilagodbeni sloj: `hio_ctrl_c` (polling latch za `Ctrl+C` iznad fasade, ovisi o `signal` značajci od `hio`).
9. Evaluacijski alat: `hio_bench` (benchmark performansi preko različitih runtimeova) i `hio_bench_mem` (dokaz slobodne memorije veza u izoliranom procesu).

## Upotreba i sučelja

Za podjelu zadataka i razvoj arhitekture vidite [issue](https://atomgit.com/net3/hio/tree/main/issue). Naziv gateway paketa je `hio`, a naziv biblioteke je `hio`.

Facade podrazumijevano aktivira samo `macro`; donji jednijeogrinski primjer zahtijeva aktivaciju `req` funkcije (implicitno uvodi `tcp`, `dns`, `tls`, `fs`), multinijeogrinski primjer zahtijeva aktivaciju `tcp`.

Primjer pokretanja na jednoj jezgri s minimalnim postavkama:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Stvori klijent i pokreni HTTPS zahtjev, pročitaj kompletan odgovor
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Novo sučelje

`hio::tcp` fasada dodaje praktične funkcije zasnovane na trenutnoj jezgri, čime se izbjegava ručno stvaranje `NetCore`:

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

- `listen` / `listen_reused`: veže adresu za slušanje na trenutnoj runtime jezgri; drugo uključuje ponovnu upotrebu adrese.
- `connect`: povezivanje s numeričkom adresom.
- `connect_host`: direktno povezivanje s IP literalom; domena se rješava naizmjenično kroz A/AAAA obitelji, a svaka adresa se natječe s razmakom — loša obitelj ili mrtva adresa košta samo krapinu jednog RTT-a.
- `hio::dns::current_resolver` / `try_current_resolver`: dobava lokalnog rezolucije u niti za trenutnu jezgru.

Na strani međuspора i datoteka dodana su dva nova sučelja:

- `hio::buf::ReadRentExt::append(buf)`: direktno čitanje u preostali kapacitet `Vec`-a s produženjem duljine; ako je preostali kapacitet nula, vraća `Ok(0)`, bez međudodjele.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: pisanje na poziciji mijenja se u zajednički primaoc; pozadinski sloj podnosi po eksplicitnom pomaku, pisanja u više neuklopljenih intervala mogu biti istovremeno u toku.

`Ctrl+C` / `SIGTERM` praćenje vidi u zasebnom crateu [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

Primjer simetričnog slušanja na više jezgri (nulti trošak reda između jezgri):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Veži i ponovno koristi adresu slušanja
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Primanje s upravljanjem prozorom, zatim zero-copy pisanje natrog u originalnom obliku
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
