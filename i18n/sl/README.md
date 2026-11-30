# hio

Večplatformsko asinhrono izvajalno okolje z eno niti na jedro in nizko porabo pomnilnika, zasnovano posebej za shrambene mehanizme in večpotni omrežni prenos.

Vsako izvajalno jedro neodvisno poganja zasebno zanko dogodkov in pomnilniški bazen, na vroči poti odpravlja atomske operacije in teknovanje za ključavnice, ko pa se sunki visoke vzporednosti umirjijo, samodejno vrne neuporabljen fizični pomnilnik operacijskemu sistemu.

## Ključne značilnosti

- Urejanje enojnega jedra: 56-bajtna glava naloge s števcem z odmikom, fiksni prsteneš pripravljenih nalog velikosti 2 KB v kombinaciji z invazivnim prelivnim seznamom, hijerarhijsko časovno kolo s 4-KB bitovnim grafom; rezidentni spomin enojnega jedra pod 64 KB, nič atomarnih ukazov na vročem poteku.
- Prožno sproščanje fizičnih strani: tabela rež za mikrostrani velikosti 4 KB z dvonivojsko bitno sliko in monotono spodnjo mejo generacij preprečuje lažne zadetke, petnivojski bazen medpomnilnikov, poravnanih s stranmi, pa na podlagi drseče meje zasedenosti samodejno vrača fizični pomnilnik; pri 100.000 prostih povezavah znaša pomnilnik v uporabniškem načinu manj kot 13 MB.
- Nativni celoplatformni gonilniki: Linux na sodobnih jedrih (5.1+) privzeto uporablja `io_uring` z jedrskim razbremenjevanjem, na starejših jedrih ali v omejenih kontejnerjih pa samodejno preklopi na `epoll`; gonilnik je mogoče določiti z `RuntimeBuilder::backend` / `Backend` ali `HIO_LINUX_BACKEND`, dejanski gonilnik pa poizvedeti prek `Runtime::backend()`; macOS je prilagojen za ravni storitve velikih in majhnih jedrov ter namige o številu bajtov v dogodkih; Windows združuje ničlo javo za preverjanje delovanja in krogli vhod/izhod brez nití. Vsaka platforma je ločeno pakirana in izolirano kompilirana.
- Platformno prilagodljivo strojnjanje: ob gradnji se zazna nizkomočni način, kvota CPU za cgroup in lokalni NUMA vozel, samodejno preklopi na čakanje na prekinitve, izogiba se nitim za vpenjanje jedra in dodeli krogovne vrste na lokalnem vozelu; blokirajoče niti se po platformi spustijo (macOS: ozadjska raven storitve, Windows: EcoQoS, Linux: omejitev na skupino jedrov za energijsko učinkovitost); prekrito se da z `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Pravokotna ločitev zmogljivosti: omrežna osnova, pretočni prenos, podatkovni paketi, lokalni domenski vtiči, branje in pisanje datotek, razreševanje imen domen, šifrirani prenos in hipertekstne zahteve so med seboj ločeni; funkcije se vključijo po potrebi, neomogočeni moduli pa nimajo nobenega prevajalnega stroška.
- Čisto lastniško izposojanje: celoten sklad temelji na modelu lastniške izposoje in ničelnega kopiranja z upravljanimi okni; šifrirani tokovi uporabljajo šifriranje in dešifriranje na mestu brez dvojnega medpomnjenja ter podpirajo preložitev na jedro, mehanizem zahtev pa uporablja vgrajene ključe spletnih mest in vektorsko pregledovanje v širini strojne besede.

## Ocena zmogljivosti

Primerjava z `tokio`, `smol`, `compio`, `monoio` ter različnimi knjižnicami kanalov, vrst in bajtnih medpomnilnikov je izvedena na 11 dejanskih napravah, ki pokrivajo Linux (x86_64, aarch64), macOS in Windows; skupaj 100 primerljivih scenarijev.

Geometska povprečna pospešitev v primerjavi z najboljšim tekmilom (vrednost > 1 pomeni, da je hio hitrejši):

| Platforma | Št. naprav | Pospešitev |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Sinhrone primitive, ločitev domenskih imen, signali, časovni izteki in razmnoževanje nalog vodijo znatno; mrežni eho majhnih paketov in tabele lok še usledujejo – razlike in izboljšave so zabeležene v [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategorizirni povzetek, primerava po scenarijih in podrobnosti po napravah so v [poročilu o ocenah](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Plastnata struktura paketov

Projekt vsebuje 31 članov delovnega prostora: šest slojev in osnovni sloj POSIX skupno 30 jedrnih crate, poleg tega pa tudi nabor za meddelovno vrednotenje `hio_bench`.

1. Pogodbeni sloj: `hio_trait` (protokol razcepitve pušob, strojna topologija, prebujenje med jedri in pravokotne lastnosti gonilnikov).
2. Osnovni sloj: `hio_slab` (invazivne povezane vrste in tabele slotov mikrostrani), `hio_buf` (razcepitev goli kazalcev, neatomarne rezinske puščobe, petstopenjski pomnilniški bazeni in splošni kombinatorji toka), `hio_queue` (medprocesna brez-zatika deljena pomnilniška krogla, tabela slotov s sekvenčno zatiko in sinhronizacija čakanja na naslov).
3. Osnovni sloj POSIX: `hio_posix` (POSIX ovoj, skupen za gonilnika Linux in macOS), `hio_linux_sys` (sistemski primitivi, skupni za dve zanki dogodkov Linux), `hio_fsblock` (blokirajoč datotečni pogon), `hio_reactor` (pogon pripravljenosti, skupen za dve zanki dogodkov POSIX).
4. Slog gonilnikov: `hio_uring` (neposredna povezava s kroglo `io_uring` brez ovija), `hio_linux` (samodejno prilagajanje med `io_uring` in `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, gonilnik za deterministično haotno testiranje v čistom pomnilniku `hio_mock` in gonilnik za golo strojno opremo `hio_bare`.
5. Slog razporejanja: `hio_exec` (enosedrovna zanka dogodkov in blokirajoči bazen z zamaknjim zagonom), `hio_sync` (sinkronizacijski primitivi, vgrajeni v kopček brez dodeljevanja z bala), `hio_mesh` (mreža medjedrnih kanalov z zamaknjeno dodelitvijo po potrebi), `hio_chan` (blokirajoči in asinhroni brez-zatiki kanali).
6. Slog področja: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` in `hio_req`.
7. Slog fasade: `hio_macro` (procesni makri iz čiste standardne knjižnice brez odvisnosti) in zgornja statična sestavinska fasada `hio`.
8. Nabor vrednotenja: `hio_bench` (meddelovni benchmark test).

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
