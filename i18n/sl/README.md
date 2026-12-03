# hio

Večplatformsko asinhrono izvajalno okolje z eno niti na jedro in nizko porabo pomnilnika, zasnovano posebej za shrambene mehanizme in večpotni omrežni prenos.

Vsako izvajalno jedro neodvisno poganja zasebno zanko dogodkov in pomnilniški bazen, na vroči poti odpravlja atomske operacije in teknovanje za ključavnice, ko pa se sunki visoke vzporednosti umirjijo, samodejno vrne neuporabljen fizični pomnilnik operacijskemu sistemu.

## Ocena zmogljivosti

Nativno prevedeno na 11 pravih strojih, s primerjavo na istih strojih z `tokio`, `smol`, `compio`, `monoio` ter različnimi knjižnicami kanalov, vrst in bajtnih odbojnikov. Obseg: Linux (x86_64, aarch64), macOS in Windows, skupaj 103 primerljivih scenarijev. Geometrijska povprečna pospešitev vseh scenarijev znaša ×1,4 (vrednost > 1 pomeni, da je hio hitrejša):

| Platforma | Število strojev | Geometrično povprečno pospeševanje |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Sinhronizacijske primitive (×6,6), ločevanje domen (×4,4), časovalniki (×3,8), signali (×3) in rojstvo nalog (×2,6) vodijo; kanali, omrežje in odjemalnik za zahtevke so izenačeni s referenco (×1), le tabela slotov (×0,7) še vedno zaostaja. Izboljšave so zabeležene v [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategorizirni povzetki, primerjava po scenarijih in podrobnosti po enotah so na voljo v [poročilu o testiranju](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Ključne značilnosti

- Urejanje enojnega jedra: 56-bajtna glava naloge s števcem z odmikom, fiksni prsteneš pripravljenih nalog velikosti 2 KB v kombinaciji z invazivnim prelivnim seznamom, hijerarhijsko časovno kolo s 4-KB bitovnim grafom; rezidentni spomin enojnega jedra pod 64 KB, nič atomarnih ukazov na vročem poteku.
- Elastično sproščanje fizičnih strani: dvonivojska tabela rež z bitno sliko za mikrostrani velikosti 4 KB in `PagedGenSlab` brez diskriminatorja z monotono spodnjo mejo generacije preprečujeta lažne zadetke, petstopenjski bazeni medpomnilnikov, poravnani na meje strani, pa glede na drsečo pragovno raven samodejno vračajo fizični pomnilnik; v kombinaciji s samostojnim paketom crate `hio_idle` 20.000 nedejavnih povezav TCP v Linuxu porabi na kupu le 15 bajtov na povezavo (skupno 311,2 KiB pomnilnika na kupu; podrobnosti v [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) in [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Nativni celoplatformni gonilniki: Linux na sodobnih jedrih (5.1+) privzeto uporablja `io_uring` z jedrskim razbremenjevanjem, na starejših jedrih ali v omejenih kontejnerjih pa samodejno preklopi na `epoll`; gonilnik je mogoče določiti z `RuntimeBuilder::backend` / `Backend` ali `HIO_LINUX_BACKEND`, dejanski gonilnik pa poizvedeti prek `Runtime::backend()`; macOS je prilagojen za ravni storitve velikih in majhnih jedrov ter namige o številu bajtov v dogodkih; Windows združuje ničlo javo za preverjanje delovanja in krogli vhod/izhod brez nití. Vsaka platforma je ločeno pakirana in izolirano kompilirana.
- Platformno prilagodljivo strojnjanje: ob gradnji se zazna nizkomočni način, kvota CPU za cgroup in lokalni NUMA vozel, samodejno preklopi na čakanje na prekinitve, izogiba se nitim za vpenjanje jedra in dodeli krogovne vrste na lokalnem vozelu; blokirajoče niti se po platformi spustijo (macOS: ozadjska raven storitve, Windows: EcoQoS, Linux: omejitev na skupino jedrov za energijsko učinkovitost); prekrito se da z `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Pravokotna ločitev zmogljivosti: omrežna osnova, pretočni prenos, podatkovni paketi, lokalni domenski vtiči, branje in pisanje datotek, razreševanje imen domen, šifrirani prenos in hipertekstne zahteve so med seboj ločeni; funkcije se vključijo po potrebi, neomogočeni moduli pa nimajo nobenega prevajalnega stroška.
- Čisto lastniško izposojanje: celoten sklad temelji na modelu lastniške izposoje in ničelnega kopiranja z upravljanimi okni; šifrirani tokovi uporabljajo šifriranje in dešifriranje na mestu brez dvojnega medpomnjenja ter podpirajo preložitev na jedro, mehanizem zahtev pa uporablja vgrajene ključe spletnih mest in vektorsko pregledovanje v širini strojne besede.

## Plastnata struktura paketov

Projekt obsega 33 članov delovnega prostora: 30 osrednjih paketov crate je razdeljenih med sedem skupin, in sicer pogodbe, temeljno plast, osnove POSIX, zaledne sisteme, razporejanje, domene in fasade; poleg njih vključuje še komplet za ocenjevanje med različnimi izvajalnimi okolji `hio_bench`, samostojno primerjalno merilo porabe pomnilnika v nedejavnem stanju `hio_bench_mem` in prilagoditveni paket za Ctrl+C `hio_ctrl_c`.

1. Pogodbeni sloj: `hio_trait` (protokol razcepitve pušob, strojna topologija, prebujenje med jedri in pravokotne lastnosti gonilnikov).
2. Osnovni sloj: `hio_slab` (invazivne povezane vrste in tabele slotov mikrostrani), `hio_buf` (razcepitev goli kazalcev, neatomarne rezinske puščobe, petstopenjski pomnilniški bazeni in splošni kombinatorji toka), `hio_queue` (medprocesna brez-zatika deljena pomnilniška krogla, tabela slotov s sekvenčno zatiko in sinhronizacija čakanja na naslov).
3. POSIX osnovna plast: `hio_posix` (POSIX ovoj, skupen za backend Linux in macOS), `hio_linux_sys` (sistemski primitivi, skupni za oba Linuxova dogodkovna zanka), `hio_fsblock` (blokirajoči datotečni pogon, z `fs_driver_impl!` generira posredovanje datotečnih gonilnikov), `hio_reactor` (pripravljenostni pogon, skupen za oba POSIX dogodkovna zanka, z `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` in `uds_driver_impl!` generira posredovanje soketovih gonilnikov).
4. Backend plast: `hio_uring` (neposredna povezava s `io_uring` zanko brez ovoja, večkratni čakalnik deli `multishot` samodelevec), `hio_linux` (samodejna prilagoditev `io_uring` in `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend za čisto pomnilniško deterministično kaotično testiranje `hio_mock` in backend za golo železje `hio_bare`. Soketovi in datotečni gonilniki v `hio_epoll` in `hio_mac` so generirani z makri osnovne plasti, ohranjeni so le dogodkovna zanka, javni ročaji in sistemske klice platforme.
5. Slog razporejanja: `hio_exec` (enosedrovna zanka dogodkov in blokirajoči bazen z zamaknjim zagonom), `hio_sync` (sinkronizacijski primitivi, vgrajeni v kopček brez dodeljevanja z bala), `hio_mesh` (mreža medjedrnih kanalov z zamaknjeno dodelitvijo po potrebi), `hio_chan` (blokirajoči in asinhroni brez-zatiki kanali).
6. Domenska plast: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` in `hio_req`.
7. Fasadna plast: `hio_macro` (proceduralni makro brez odvisnosti, zgrajen izključno na standardni knjižnici) in `hio`, fasada najvišje ravni za statično sestavljanje (ime paketa in knjižnice je `hio`, simboli za notranje nastavljanje in povezovanje so skriti z `#[doc(hidden)]`, lastnost `idle-poll` pa je ohranjena samo v tej fasadni plasti).
8. Prilagoditveni sloj: `hio_ctrl_c` (zaklep za anketiranje `Ctrl+C` nad fasado, odvisen od značilnosti `signal` v `hio`).
9. Ocenjevalni komplet: `hio_bench` (primerjalne meritve zmogljivosti med različnimi izvajalnimi okolji) in `hio_bench_mem` (dokaz porabe pomnilnika nedejavnih povezav v izoliranih procesih).

## Uporaba in vmesniki

Razdelitev nalog in razvoj arhitekture glejte v [issue](https://atomgit.com/net3/hio/tree/main/issue). Ime paketa komponente 门面包 je `hio`, ime knjižnice je `hio`.

Fasada privzeto omogoča samo `macro`; spodnji enojedrni primer zahteva omogočitev značilnosti `req` (ki implicitno prinese `tcp`, `dns`, `tls`, `fs`), večjedrni primer pa zahteva omogočitev `tcp`.

Primer minimalističnega izvajanja na enem jedru:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Ustvari odjemalca in sproži HTTPS-zahtevo, prebere celotno telo odgovora
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Nov vmesnik

Fasada `hio::tcp` je pridobila nove priročne funkcije, ki temeljijo na trenutnem jedru in s tem odpravijo ročno ustvarjanje `NetCore`:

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

- `listen` / `listen_reused`: veže poslušalni naslov na trenutnem tekaškem jedru; drugi omogoča ponovno uporabo naslova.
- `connect`: vzpostavi povezavo na številski naslov.
- `connect_host`: neposredna povezava za IP literal; domensko ime se rešuje izmenično po A/AAAA, pri čemer se za vsak naslov izvaja razporejeno tekmovanje – neveljavna družina ali neaktiven naslov povzročita izgubo zgolj delčka enega RTT-ja.
- `hio::dns::current_resolver` / `try_current_resolver`: pridobi navtični reševalnik trenutnega jedra.

Na strani pušterja in datoteke sta dodana dva nova vmesnika:

- `hio::buf::ReadRentExt::append(buf)`: neposredno prebere v preostalo kapaciteto `Vec` in podaljša dolžino; kadar je preostala kapaciteta enaka nič, vrne `Ok(0)` brez vmesne alokacije.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: zapisovanje na določeno mesto zdaj upošteva skupnega prejemnika; ozadje odda na eksplicitni premik, tako da lahko več zapisov na neskladne intervale hkrati poteka.

Za opazovanje `Ctrl+C` / `SIGTERM` glejte ločeni crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

Primer simetričnega poslušanja na več jedrih (brez stroškov medjedrnih čakalnih vrst):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Veži in ponovno uporabi naslov poslušanja
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Prejem v upravljanem oknu, nato brez kopiranja zapiše nazaj nespremenjeno
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
