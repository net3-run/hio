# hio

Visapatformis, kiekvienai šerdžiui priskirtas vienšluostis, mažos atminties asinchroninis vykdomasis laikas, sukurtas specialiai saugyklų varikliams ir daugiamarščiui tinklo duomenų perdavimui.

Kiekviena vykdymo šerdis nepriklausomai paleidžia savo privačius įvykių ciklą ir atminties rezervą; karštuose takuose atominės operacijos ir užrakstų konfliktai pašalinti, o didelio konkurencijos pikui nusėdus laisva fizinė atmintis automatiškai grąžinama operacinei sistemai.

## Pagrindinės savybės

- Vieno branduolio valdymas: 56 baitų poslinkio skaičiavimo užduočių antraštė, 2 KB fiksuotas paruoštų žiedas su invazine perkrovių sąryšiuota sąraša, 4 KB hierarchinis bitų žemėlapio laiko ratas; vieno branduolio nuolatinė atmintis – mažiau nei 64 KB, karštajame kelyje – nulis atominių instrukcijų.
- Lankus fizinės lapų atstatymas: 4 KB mikro lapų dviejų lygmenų bitų žemėlapio vietų lentelė su monotoniniu generacijos apatiniu rėžiu, apsisaugant nuo klaidingo pasiekimo; penkių lygių, lapui suvestas buferių rezervuara pagal slenkamąjį vandens ženklinimą automatiškai grąžina fizinę atmintį; šimtas tūkstančių laisvų ryšių vartotojo erdvės atmintis – mažesnė nei 13 MB.
- Natyvūs tarpplatforminiai vairuotojai: Linux naujuosiuose brandiniuose (5.1+) numatytai naudoja `io_uring` ir išlaiko brandinio perimtimą, senesniuose brandiniuose arba apribotuose konteineriuose automatiškai pereina prie `epoll`; galinį tašką galima nurodyti per `RuntimeBuilder::backend` / `Backend` arba `HIO_LINUX_BACKEND`, o faktinį galinį tašką – per `Runtime::backend()` užklausinti; macOS pritaikomas didelių ir mažųjų branduolių aptarnavimo lygiams bei įvykių baitų nurodymams; Windows sujungia nulinių baitų gyvumo patikrinimą ir be gsių įvesties/išvesties žiedus. Kiekviena platforma atskirai paketuojama izoliuotam kompiliavimui.
- Platformos adaptavimas ir derinimas: sukūrimo metu aptinkamas žemo energijos sąnaudų režimas, cgroup CPU kvota ir NUMA vietinis mazgas; automatiškai pereinama į trikčių laukimą, vengiama brandinio apžiūros gsys, o žiedinės eilutės priskiriamos vietiniame mazge; blokuojančiųjų gsys prioritetas pagal platformą žemėjamas (macOS – fono aptarnavimo lygis, Windows – EcoQoS, Linux – ribojama efektyvumo branduolių rinkinyje); galima perrašyti per `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Perpendikuliškos savybių pjaustymai: tinklo pagrindas, srautinis perdavimas, datagramos, vietinės srities lizdos, failų skaitymas ir rašymas, domenų vardų išskaidymas, šifruotas perdavimas bei hipertexto užklausos – viskas išskirta viena nuo kitos; funkcijos įjungiamos pagal poreikį, neįjungti moduliai netauso kompiliavimo kaštų.
- Gryna savininkystės nuoma: visa grandinė grindžiama savininkystės nuoma ir tvarkomo langelio nulio kopijavimo modeliu; šifruoti srautai – dvigubo buferio nereikščiame vietoje atliekamas šifravimas ir atšifravimas su brandinio nuėmimo palaikymu; užklausų variklis – tiesinės svetainės raktai ir žodžio pločio vektorinis skenuojimas.

## Darbo charakteristikų vertinimas

Atliktas tiesioginis palyginimas su `tokio`, `smol`, `compio`, `monoio` bei įvairiomis kanalo, eilės ir baitynų buferių bibliotekomis 11 realių mašinų, apimant Linux (x86_64, aarch64), macOS ir Windows – iš viso 100 palyginamų scenarijų.

Geometrinis vidutinis pagreitimo koeficientas, palyginti su geriausiu konkurentu (didesnis nei 1 reiškia, kad hio greitesnė):

| Platforma | Mašinų sk. | Pagreitimas |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Sinchronizavimo pirmykštės priemonės, domenų vardų iššifravimas, signalai, laikmačiai ir užduočių sukūrimas aiškiai lydi; tinklo mažų paketų atspindys ir laukų lentelės vis dar atsilieka – skirtumas ir tobulinimo punktai įtraukti [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategorizuota apžvalga, po scenarijų palyginimas ir išsamūs duomenys pagal mašiną – [vertinimo ataskaita](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Dėmenų pakuotės struktūra

Projektą sudaro 31 darbo erdvės narys: šeši sluoksniai ir POSIX pamatinis sluoksnis – iš viso 30 pagrindinių crate, be to – tarp veiksnių vertinimo rinkinys `hio_bench`.

1. Sutarties sluoksnis: `hio_trait` (buferių skaidymo protokolas, hardverio topologija, tarpbranduolių pabudimas ir ortogonalūs vairuotojo bruožai).
2. Pamatinis sluoksnis: `hio_slab` (įterptiniai sąrašai ir mikro puslapių angų lentelė), `hio_buf` (bruto rodyklių skaidymas, ne atominių skiedžių buferiai, penkių lygmenų atminties baseinai ir bendri srauto kombinatoriai), `hio_queue` (tarp procesų be blokavimo bendra atminties žiedas, seklingo blokavimo angų lentelė ir adreso laukimo sinchronizavimas).
3. POSIX pamatinis sluoksnis: `hio_posix` (POSIX apvalkalas, bendrinamas Linux ir macOS galiniams taškams), `hio_linux_sys` (sisteminių pirmykščių, bendrinamos dviem Linux įvykių ratams), `hio_fsblock` (blokuojantis failų variklis), `hio_reactor` (pasirengimo variklis, bendrinamas dviem POSIX įvykių ratams).
4. Galinis sluoksnis: `hio_uring` (tiesioginis be apvalkalo `io_uring` žiedas), `hio_linux` (`io_uring` ir `epoll` automatinis adaptavimas), `hio_epoll`, `hio_mac`, `hio_win`, deterministinio chaoso testavimo galinis taškas grynoje atmintyje `hio_mock` ir be metalo galinis taškas `hio_bare`.
5. Planavimo sluoksnis: `hio_exec` (vieno branduolio įvykių ratas ir vėluojamai paleidžiamas blokuojančiųjų gsys baseinis), `hio_sync` (stakle įterptos be krūto skirstymo sinchronizavimo pirmykštys), `hio_mesh` (poreikiui vėluojamai priskiriamas tarpbranduolių kanalo tinklas), `hio_chan` (blokuojantys ir asinchroniniai be blokavimo kanalai).
6. Srities sluoksnis: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` ir `hio_req`.
7. Fasado sluoksnis: `hio_macro` (be jokių priklausomybių procedūriniai makros, naudojami tik standartinė biblioteka) ir viršutinis statinis surinkimo fasadas `hio`.
8. Vertinimo rinkinys: `hio_bench` (tarp veiksnių standartiniai vertinimai).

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
