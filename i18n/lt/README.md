# hio

Visapatformis, kiekvienai šerdžiui priskirtas vienšluostis, mažos atminties asinchroninis vykdomasis laikas, sukurtas specialiai saugyklų varikliams ir daugiamarščiui tinklo duomenų perdavimui.

Kiekviena vykdymo šerdis nepriklausomai paleidžia savo privačius įvykių ciklą ir atminties rezervą; karštuose takuose atominės operacijos ir užrakstų konfliktai pašalinti, o didelio konkurencijos pikui nusėdus laisva fizinė atmintis automatiškai grąžinama operacinei sistemai.

## Darbo charakteristikų vertinimas

Natyvus kompiliavimas 11 realių įrenginių, palyginti tomis pačiomis mašinomis su `tokio`, `smol`, `compio`, `monoio` bei įvairiomis kanalo, eilės ir baitų buferio bibliotekomis, apimant Linux (x86_64, aarch64), macOS ir Windows – iš viso 103 palyginami scenarėjai. Geometrinis vidutinis greitėjimo koeficientas visuose scenarijuose – ×1.4 (didesnė už 1 reiškia, kad hio yra greičiau):

| Platforma | Įrenginių sk. | Geometrinis vid. pagreitimas |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Sinchronizavimo pirminiai operatoriai (×6,6), domeno vardo išaiškinimas (×4,4), laikmačiai (×3,8), signalai (×3) ir užduočių generavimas (×2,6) lydi, kanalai, tinklai ir užklausų klientai pasiekė bazinį lygį (×1), tik slotų lentelė (×0,7) vis dar atsilieka; tobulinimo punktai užregistruoti [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategorizuotą santrauką, scenarijais palyginimą ir išsamius duomenis pagal mazgalus žr. [vertinimo ataskaita](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Pagrindinės savybės

- Vieno branduolio valdymas: 56 baitų poslinkio skaičiavimo užduočių antraštė, 2 KB fiksuotas paruoštų žiedas su invazine perkrovių sąryšiuota sąraša, 4 KB hierarchinis bitų žemėlapio laiko ratas; vieno branduolio nuolatinė atmintis – mažiau nei 64 KB, karštajame kelyje – nulis atominių instrukcijų.
- Fizinio puslapio elastingas atgaivinimas: 4 KB mikro-puslapių dviejų sluoksnių bitų žemėlaido lizdų lentelė ir nulinio diskriminančio `PagedGenSlab` su monotoniška kartos apatine riba apsaugo nuo klaidingo atitikimo; penkių lygių puslapio lygiuotas buferinis rinkinys pagal slenkstančią vandens liniją automatiškai grąžina fizinę atmintį; kartu su nepriklausomu krepšeliu `hio_idle` – Linux'e 20 000 laisvų TCP ryšių – kiekvieno ryšio heapas užima tik 15 baitų (bendras heapas – 311,2 KiB, žr. [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) ir [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Natyvūs tarpplatforminiai vairuotojai: Linux naujuosiuose brandiniuose (5.1+) numatytai naudoja `io_uring` ir išlaiko brandinio perimtimą, senesniuose brandiniuose arba apribotuose konteineriuose automatiškai pereina prie `epoll`; galinį tašką galima nurodyti per `RuntimeBuilder::backend` / `Backend` arba `HIO_LINUX_BACKEND`, o faktinį galinį tašką – per `Runtime::backend()` užklausinti; macOS pritaikomas didelių ir mažųjų branduolių aptarnavimo lygiams bei įvykių baitų nurodymams; Windows sujungia nulinių baitų gyvumo patikrinimą ir be gsių įvesties/išvesties žiedus. Kiekviena platforma atskirai paketuojama izoliuotam kompiliavimui.
- Platformos adaptavimas ir derinimas: sukūrimo metu aptinkamas žemo energijos sąnaudų režimas, cgroup CPU kvota ir NUMA vietinis mazgas; automatiškai pereinama į trikčių laukimą, vengiama brandinio apžiūros gsys, o žiedinės eilutės priskiriamos vietiniame mazge; blokuojančiųjų gsys prioritetas pagal platformą žemėjamas (macOS – fono aptarnavimo lygis, Windows – EcoQoS, Linux – ribojama efektyvumo branduolių rinkinyje); galima perrašyti per `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Perpendikuliškos savybių pjaustymai: tinklo pagrindas, srautinis perdavimas, datagramos, vietinės srities lizdos, failų skaitymas ir rašymas, domenų vardų išskaidymas, šifruotas perdavimas bei hipertexto užklausos – viskas išskirta viena nuo kitos; funkcijos įjungiamos pagal poreikį, neįjungti moduliai netauso kompiliavimo kaštų.
- Gryna savininkystės nuoma: visa grandinė grindžiama savininkystės nuoma ir tvarkomo langelio nulio kopijavimo modeliu; šifruoti srautai – dvigubo buferio nereikščiame vietoje atliekamas šifravimas ir atšifravimas su brandinio nuėmimo palaikymu; užklausų variklis – tiesinės svetainės raktai ir žodžio pločio vektorinis skenuojimas.

## Dėmenų pakuotės struktūra

Projektas apima 33 darbo erdvės narius: 30 pagrindinių krepšelių, suskirstytų į septynias grupes – sutartys, pamatas, POSIX pagrindas, backendas, planavimas, sritis ir fasadas –, be to – tarpruntime vertinimo rinkinys `hio_bench`, nepriklausomas laisvos atminties palyginimo etalonas `hio_bench_mem` ir Ctrl+C prisitaikymo priedas `hio_ctrl_c`.

1. Sutarties sluoksnis: `hio_trait` (buferių skaidymo protokolas, hardverio topologija, tarpbranduolių pabudimas ir ortogonalūs vairuotojo bruožai).
2. Pamatinis sluoksnis: `hio_slab` (įterptiniai sąrašai ir mikro puslapių angų lentelė), `hio_buf` (bruto rodyklių skaidymas, ne atominių skiedžių buferiai, penkių lygmenų atminties baseinai ir bendri srauto kombinatoriai), `hio_queue` (tarp procesų be blokavimo bendra atminties žiedas, seklingo blokavimo angų lentelė ir adreso laukimo sinchronizavimas).
3. POSIX pagrindo sluoksnis: `hio_posix` (POSIX apvalkalis, bendras Linux ir macOS galinėms), `hio_linux_sys` (sisteminių pirmininkų rinkinys, bendras abiem Linux įvykių ciklams), `hio_fsblock` (blokuojantis failų variklis, failų variklio perdavimą generuoja `fs_driver_impl!`), `hio_reactor` (pasiruošimo variklis, bendras abiem POSIX įvykių ciklams, lizdų variklio perdavimą generuoja `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` ir `uds_driver_impl!`).
4. Galinio sluoksnis: `hio_uring` (nulinis apvalkalis, tiesioginis `io_uring` žiedas, daugiapakopis laukiklis bendrina `multishot` būsenos mašiną), `hio_linux` (`io_uring` ir `epoll` automatinis adaptavimas), `hio_epoll`, `hio_mac`, `hio_win`, grynos atminties deterministinis chaoso testavimo galinis `hio_mock` ir žali metalo galinis `hio_bare`. `hio_epoll` ir `hio_mac` lizdų bei failų varikliai generuojami pagrindo sluoksnio makromis, išlieka tik įvykių ciklas, viešieji rankenys ir platformos sisteminiai kvietimai.
5. Planavimo sluoksnis: `hio_exec` (vieno branduolio įvykių ratas ir vėluojamai paleidžiamas blokuojančiųjų gsys baseinis), `hio_sync` (stakle įterptos be krūto skirstymo sinchronizavimo pirmykštys), `hio_mesh` (poreikiui vėluojamai priskiriamas tarpbranduolių kanalo tinklas), `hio_chan` (blokuojantys ir asinchroniniai be blokavimo kanalai).
6. Srities sluoksnis: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` ir `hio_req`.
7. Fasado sluoksnis: `hio_macro` (procesinis makras be jokių priklausomybių, tik standartinė biblioteka) ir viršutinio lygio statinis surinkimo fasadas `hio` (paketo ir bibliotekos pavadinimas – `hio`, vidiniai derinimo ir prijungimo simboliai paslėpti su `#[doc(hidden)]`, savybė `idle-poll` palikta tik šiame fasado sluoksnyje).
8. Adapterio sluoksnis: `hio_ctrl_c` (`Ctrl+C` apklausos skląstis virš fasado, priklauso nuo `hio` `signal` savybės).
9. Vertinimo rinkiniai: `hio_bench` (tarpruntime našumo etalonas) ir `hio_bench_mem` (izoliuoto proceso laisvų ryšių atminties įrodymas).

## Naudojimas ir sąsajos

Informacijos apie užduočių skaidymą ir architektūros evoliuciją rasite [issue](https://atomgit.com/net3/hio/tree/main/issue). Fasado paketo pavadinimas yra `hio`, bibliotekos pavadinimas – `hio`.

Fasadas pagal numatytuosius nustatymus įjungia tik `macro`; toliau pateiktas vieno branduolio pavyzdys reikalauja įjungti `req` savybę (numanomai įtraukia `tcp`, `dns`, `tls`, `fs`), kelių branduolių pavyzdys reikalauja įjungti `tcp`.

Minimalus vienos šerdies paleidimo pavyzdys:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Sukurti klientą ir inicijuoti HTTPS užklausą, perskaityti visą atsakymo turinį
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Naujas interfeisas

`hio::tcp` fasade pridėtos dabartiniu branduoliu paremtos patogios funkcijos, todėl `NetCore` kurti rankiniu būdu nebereikia:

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

- `listen` / `listen_reused`: dabartinės vykdymo aplinkos branduolyje susieja klausymosi adresą; pastaroji funkcija įjungia adreso pakartotinį naudojimą.
- `connect`: prisijungia prie skaitmeninio adreso.
- `connect_host`: tiesiogiai jungiasi pagal IP adresą, nurodytą literalu; domenų vardai išsprendžiami pakaitomis pagal A/AAAA įrašus, o prisijungimai prie kiekvieno adreso vykdomi lenktyniavimo režimu su laiko poslinkiais – dėl netinkamos adresų šeimos ar neveikiančio adreso prarandama tik nedidelė vieno RTT dalis.
- `hio::dns::current_resolver` / `try_current_resolver`: leidžia gauti dabartinio branduolio gijos sprendiklį.

Buferiams ir failams pridėtos dvi sąsajos:

- `hio::buf::ReadRentExt::append(buf)`: tiesiogiai skaito į likusią `Vec` talpą ir padidina jo ilgį; kai laisvos talpos nėra, grąžina `Ok(0)` ir neatlieka jokių tarpinių atminties paskirstymų.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: rašymas nurodytoje pozicijoje pakeistas taip, kad naudotų bendrinamą imtuvą; galinė dalis pateikia operaciją su aiškiai nurodytu poslinkiu, todėl keli rašymai į nepersidengiančius intervalus gali būti vykdomi tuo pačiu metu.

Apie `Ctrl+C` / `SIGTERM` apklausą žr. atskiroje crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

Daugelio šerdžių simetriškos klausos pavyzdys (nulis tarpšerdžių eilės kaštų):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Susieti ir pakartotinai naudoti klausymosi adresą
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Priimti valdomame lange, tada be kopijavimo rašyti atgal taip, kaip buvo
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
