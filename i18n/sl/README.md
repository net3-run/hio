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

Soglasne primitive (×6,6), razreševanje domen (×4,4), časovniki (×3,8), signali (×3) in izpeljava nalog (×2,6) vodijo; kanali, omrežje in zahtevalni odjemalci so dosegli referenčno raven (×1), za njo pa zaostaja le tabela rež (×0,7). Izbolšave so zabeležene v [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategoriziran povzetek, primerjava po scenarijih in podrobnosti po posameznih sklopih so v [poročilu o ocenjevanju](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Ključne značilnosti

- Urejanje enojnega jedra: 56-bajtna glava naloge s števcem z odmikom, fiksni prsteneš pripravljenih nalog velikosti 2 KB v kombinaciji z invazivnim prelivnim seznamom, hijerarhijsko časovno kolo s 4-KB bitovnim grafom; rezidentni spomin enojnega jedra pod 64 KB, nič atomarnih ukazov na vročem poteku.
- Prožna ponovna pridobitev fizičnih strani: dvonivojska bitovna tabela rež za mikrostrani velikosti 4 KB in `PagedGenSlab` brez diskriminatorjev skupaj z monotonim spodnjim mejnikom generacij preprečujeta napačne zadetke; petstopenjski medpomnilnik za poravnavo strani samodejno vrača fizični pomnilnik glede na drsečo vodno gladino. V kombinaciji z modulom `idle` iz `hio_tcp` na Linuxu 20.000 praznih povezav TCP porabi le 15 bajtov pomnilnika na povezavo (skupaj 311,2 KiB; podrobnosti glej [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) in [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Nativni celoplatformni gonilniki: Linux na sodobnih jedrih (5.1+) privzeto uporablja `io_uring` z jedrskim razbremenjevanjem, na starejših jedrih ali v omejenih kontejnerjih pa samodejno preklopi na `epoll`; gonilnik je mogoče določiti z `RuntimeBuilder::backend` / `Backend` ali `HIO_LINUX_BACKEND`, dejanski gonilnik pa poizvedeti prek `Runtime::backend()`; macOS je prilagojen za ravni storitve velikih in majhnih jedrov ter namige o številu bajtov v dogodkih; Windows združuje ničlo javo za preverjanje delovanja in krogli vhod/izhod brez nití. Vsaka platforma je ločeno pakirana in izolirano kompilirana.
- Platformno prilagodljivo strojnjanje: ob gradnji se zazna nizkomočni način, kvota CPU za cgroup in lokalni NUMA vozel, samodejno preklopi na čakanje na prekinitve, izogiba se nitim za vpenjanje jedra in dodeli krogovne vrste na lokalnem vozelu; blokirajoče niti se po platformi spustijo (macOS: ozadjska raven storitve, Windows: EcoQoS, Linux: omejitev na skupino jedrov za energijsko učinkovitost); prekrito se da z `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Pravokotna ločitev zmogljivosti: omrežna osnova, pretočni prenos, podatkovni paketi, lokalni domenski vtiči, branje in pisanje datotek, razreševanje imen domen, šifrirani prenos in hipertekstne zahteve so med seboj ločeni; funkcije se vključijo po potrebi, neomogočeni moduli pa nimajo nobenega prevajalnega stroška.
- Čisto lastniško izposojanje: celoten sklad temelji na modelu lastniške izposoje in ničelnega kopiranja z upravljanimi okni; šifrirani tokovi uporabljajo šifriranje in dešifriranje na mestu brez dvojnega medpomnjenja ter podpirajo preložitev na jedro, mehanizem zahtev pa uporablja vgrajene ključe spletnih mest in vektorsko pregledovanje v širini strojne besede.

## Plastnata struktura paketov

Delovni prostor je razdeljen v sloje glede na smer odvisnosti: pogodbe, temelji, POSIX-osnovni del, zaledni del, razporejanje, domene in protokoli, aplikacije ter vmesniški sloj; poleg tega je na voljo tudi medizvrstitveni ocenjevalni komplet. Vsak sloj je odvisen samo od sloja pod njim, njegove člane pa je mogoče objavljati neodvisno.

1. Pogodbeni sloj: `hio_trait` (protokol razcepitve pušob, strojna topologija, prebujenje med jedri in pravokotne lastnosti gonilnikov).
2. Osnovni sloj: `hio_slab` (invazivne povezane vrste in tabele slotov mikrostrani), `hio_buf` (razcepitev goli kazalcev, neatomarne rezinske puščobe, petstopenjski pomnilniški bazeni in splošni kombinatorji toka), `hio_queue` (medprocesna brez-zatika deljena pomnilniška krogla, tabela slotov s sekvenčno zatiko in sinhronizacija čakanja na naslov).
3. POSIX osnovna plast: `hio_posix` (POSIX ovoj, skupen za backend Linux in macOS), `hio_linux_sys` (sistemski primitivi, skupni za oba Linuxova dogodkovna zanka), `hio_fsblock` (blokirajoči datotečni pogon, z `fs_driver_impl!` generira posredovanje datotečnih gonilnikov), `hio_reactor` (pripravljenostni pogon, skupen za oba POSIX dogodkovna zanka, z `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` in `uds_driver_impl!` generira posredovanje soketovih gonilnikov).
4. Backend plast: `hio_uring` (neposredna povezava s `io_uring` zanko brez ovoja, večkratni čakalnik deli `multishot` samodelevec), `hio_linux` (samodejna prilagoditev `io_uring` in `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend za čisto pomnilniško deterministično kaotično testiranje `hio_mock` in backend za golo železje `hio_bare`. Soketovi in datotečni gonilniki v `hio_epoll` in `hio_mac` so generirani z makri osnovne plasti, ohranjeni so le dogodkovna zanka, javni ročaji in sistemske klice platforme.
5. Slog razporejanja: `hio_exec` (enosedrovna zanka dogodkov in blokirajoči bazen z zamaknjim zagonom), `hio_sync` (sinkronizacijski primitivi, vgrajeni v kopček brez dodeljevanja z bala), `hio_mesh` (mreža medjedrnih kanalov z zamaknjeno dodelitvijo po potrebi), `hio_chan` (blokirajoči in asinhroni brez-zatiki kanali).
6. Področja in protokolska plast: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` in `hio_req`, ter skupen za odjemalce in strežnike `hio_http_base` (slovnična pravila za polja, Huffmanovo kodiranje in prefiksni cela števila, skupni za HTTP/1.1, HTTP/2 in HTTP/3), `hio_h2` (HPACK, kodiranje in dekodiranje okvirjev po RFC 9113 ter enojedrni generacijski oddajni prag) in `hio_http1` (SIMD skeniranje kontrolnih bajtov, tabela tokenov po RFC 9110, razdeljevanje vrstic polj, predčitalno okno in dekodiranje chunked).
7. Aplikacijski sloj: `hio_srv` (strežniki za HTTP/1.1, HTTP/2 in HTTP/3), `hio_srv_mw` (splošni HTTP-vmesni programi: zaupanja vredni IP odjemalcev, CORS, omejitve velikosti telesa zahteve in trajanje zahtevkov), `hio_restart` (brezprekinitevno prevzemanje poslušanja in razvrščanje s prometim eBPF), `hio_quic` (prenos QUIC), `hio_quic_dcid` (zasnova ciljnega ID-ja povezave QUIC, ki jo skupno uporabljata uporabniški kup in eBPF usmerjevalnik za ponovni zagon), `hio_h3` (HTTP/3 in QPACK), `hio_api_core` (enojedrsko jedro RPC z iCode), `hio_api_cookie` (vmesni programi in izvlečevalniki za naprave Cookie), `hio_api_captcha` (izvlečevalnik poverilnic za ponovni poskus preverjanja), `hio_api_gen` (skeniranje API-jev brez makrov in ustvarjanje kode), `hio_cert` (enojedrski dinamični predpomnilnik certifikatov) in `hio_cert_trait` (pogodba za nalaganje certifikatov).
8. Vmesniški sloj: `hio_macro` (proceduralni makroji brez odvisnosti, ki uporabljajo samo standardno knjižnico) in zgornji statično sestavljeni vmesnik `hio` (imeni paketa in knjižnice sta obe `hio`, notranje nastavitve in povezovalne oznake pa so skrite z `#[doc(hidden)]`).
9. Ocenjevalni komplet: `hio_bench` (primerjalne meritve zmogljivosti med različnimi izvajalnimi okolji) in `hio_bench_mem` (dokaz porabe pomnilnika nedejavnih povezav v izoliranih procesih).

## Uporaba in vmesniki

Razčlenitev nalog in razvoj arhitekture glejte v [issue](https://atomgit.com/net3/hio/tree/main/issue). Ime paketa fasade je `hio`, ime knjižnice pa `hio`.

Vmesnik privzeto omogoča `macro`, `epoll` in `uring`; spodnji enojedrski primer zahteva vklop funkcionalnosti `req` (ki implicitno vključuje `tcp`, `dns`, `tls` in `fs`), večjedrski primer pa vklop funkcionalnosti `tcp`.

Javni vmesnik dodatno ponuja splošno tabelo režov `hio::slab`, slovnično definicijo in kodiranje/dekodiranje žičnih formatov `hio::http` ter deterministično testno zaledje `hio::mock`; implementacije protokolov in teste je mogoče neposredno ponovno uporabiti, brez neposrednega povezovanja z nižjimi paketi.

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

### Priročni vmesniki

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
- `connect_host` (zahteva funkcionalnost `dns`): neposredna povezava z IP-jem v obliki literalne vrednosti; domene se razrešujejo izmenično kot A/AAAA, za vsak naslov pa se izvede časovno razmaknjeno hitrostno testiranje. Neveljavni ali nedosegljivi naslovi povzročijo le droben del izgube enega RTT-ja.
- `hio::current_resolver` / `hio::try_current_resolver`: pridobitev razreševalnika, ki je trenutno vezan na jedro in tekočo nit.

Priročni vmesniki za medpomnilnike in datoteke:

- `hio::buf::ReadRentExt::append(buf)`: neposredno prebere v preostalo kapaciteto `Vec` in podaljša dolžino; kadar je preostala kapaciteta enaka nič, vrne `Ok(0)` brez vmesne alokacije.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: zapisovanje na določeno mesto zdaj upošteva skupnega prejemnika; ozadje odda na eksplicitni premik, tako da lahko več zapisov na neskladne intervale hkrati poteka.

Primer simetričnega poslušanja na več jedrih (brez stroškov medjedrnih čakalnih vrst):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Veži in ponovno uporabi naslov poslušanja
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Sprejemanje podatkov v upravljanem oknu in njihovo nato povratno zapisovanje (`write` samodejno prilagodi nič-kopiranje glede na velikost podatkovnega tovor)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
