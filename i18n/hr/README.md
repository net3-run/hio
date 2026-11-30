# hio

Krozplatformni asinkroni runtime s jednim nizom po jezgri i niskom potrošnjom memorije, namijenjen za sustave za skladištenje i višestruke mrežne kanale za prijenos.

Svaka izvršna jezgra samostalno pokreće privatni event loop i bazen memorije, u toplim stazama eliminira atomske operacije i konkurenciju za zaključavanje, a nakon povlačenja vrhunaca visoke konkurencije automatski vraća slobodnu fizičku memoriju operacijskom sustavu.

## Ključne značajke

- Zakazivanje jednog jezgra: zaglavlje posla s odmaknutim brojanjem od 56 B, fiksni spremni prsten od 2 KB u kombinaciji s invazivnim preplavnim popisom, hijerarhijski vremenski kotač s bitmapom od 4 KB, rezidentna memorija jednog jezgra ispod 64 KB, nula atomskih naredbi na vrućem putu.
- Elastično povraćanje fizičkih stranica: tablica slotova s dvostrukom bitmapom za mikrostranice od 4 KB uz monotono donju granicu generacije za sprečavanje lažnih pogotka, pet stupnjeva poravnanih bazena stranica s kliznom razinom automatski vraćaju fizičku memoriju, korisnička memorija za 100 000 neaktivnih veza ispod 13 MB.
- Nativalni pogoni za sve platforme: Linux na modernim jezgrama (5.1+) po zadanom koristi `io_uring` uz očuvanje offloada na jezgru, a na starijim jezgrama ili u ograničenim kontejnerima automatski se vraća na `epoll`; pozadinu je moguće specificirati putem `RuntimeBuilder::backend` / `Backend` ili `HIO_LINUX_BACKEND`, a stvarnu pozadinu upituje `Runtime::backend()`; macOS prilagođava razinu usluge velikih i malih jezgri te byte-level event hints; Windows integrira zero-byte provere aktivnosti i beznitne I/O prstenove. Svaka platforma ima odvojeno pakovanje i izoliranu kompilaciju.
- Platformski adaptivno podešavanje: pri gradnji detektiraju se niska potrošnja, cgroup CPU kvota i NUMA lokalni čvorovi, automatski se prelazi na čekanje prekida, izbjegavaju se kernel polling nitovi te se prstenaste redove dodjeljuju na lokalnom čvoru; blokirajuće niti se po platformama degradiraju (macOS pozadinska razina usluge, Windows EcoQoS, Linux ograničenje na skup efikasnosnih jezgri), preglasava se putem `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Ortoogonalni rezovi sposobnosti: mrežni temelj, strujno prijenos, datagrami, lokalni domenski soketovi, čitanje i pisanje datoteka, rezolucija domena, šifrirani prijenos i hipertextualni zahtjevi međusobno su odvojeni, značajke se aktiviraju po potrebi, neaktivirani moduli nose nulo troška kompilacije.
- Čisto posudbanje vlasništva: cijeli stack temeljen na posudbanju vlasništva i nultom kopiranjem u upravljanom prozoru, šifrirani tokovi koriste in-place šifriranje i dekodiranje bez dvostrukog bafera s podrškom za isključivanje u jezgri, motor zahtjeva koristi ugrađene ključeve stranice i vektorsko skeniranje širine riječi.

## Procjena performansi

Usporedba s `tokio`, `smol`, `compio`, `monoio` te raznim bibliotekama za kanale, redove i baferiranje bajtova na 11 stvarnih strojeva, pokriva Linux (x86_64, aarch64), macOS i Windows, s ukupno 100 usporedivih scenarija.

Geometrijska sredina ubrzanja u odnosu na najboljeg natjecatelja (veće od 1 znači da je hio brži):

| Platforma | Broj strojeva | Ubrzanje |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Sinkronizacijske primitive, rješavanje domenskih naziva, signali, tajmeri i izvođenje podzadataka jasno vode; odjek malih mrežnih paketa i tablica slotova i dalje zaostaju. Razlike i stavke za poboljšanje zabilježene su u [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Klasificirani sažeci, usporedba po scenariju i pojedinosti po stroju pogledajte u [izvješću o procjeni](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Hierarhijska struktura paketa

Projekt sadrži 31 član radnog prostora: šest slojeva i POSIX temeljni sloj čine ukupno 30 središnjih cratea, uz dodatni cross-runtime benchmarking set `hio_bench`.

1. Sloj ugovora: `hio_trait` (protokol dekompozicije buffera, hardverska topologija, međujezgrena buđenje i ortogonalni driverski traits).
2. Temeljni sloj: `hio_slab` (invazivni linked lists i slot tablice mikro-stranica), `hio_buf` (dekompozicija golih pokazivača, neatomski slice bufferi, petokorakni pool memorije i općeni stream kombinatori), `hio_queue` (međuprocesni bez-zaključnih shared memory prsten, sequence-lock tablice slotova i address-wait sinkronizacija).
3. POSIX temeljni sloj: `hio_posix` (POSIX wrapper zajednički za Linux i macOS pozadine), `hio_linux_sys` (sistemski primitivi zajednički za oba Linux event loopa), `hio_fsblock` (blokirska datotečni motor), `hio_reactor` (readiness engine zajednički za oba POSIX event loopa).
4. Pozadinski sloj: `hio_uring` (nulti wrapper, izravna veza na `io_uring` prsten), `hio_linux` (automatska adaptacija `io_uring` i `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, pure-memory deterministički chaos test pozadina `hio_mock` i bare-metal pozadina `hio_bare`.
5. Scheduler sloj: `hio_exec` (single-core event loop i lazy-start blok pool), `hio_sync` (stack-inline zero-heap-alloc sync primitivi), `hio_mesh` (lazy-alloc on-demand međujezgrena kanal mreža), `hio_chan` (blokirajuće i asinkrone bez-zaključnih kanale).
6. Domaćinski sloj: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` i `hio_req`.
7. Facade sloj: `hio_macro` (pure stdlib zero-deps procedurali macro) i top-level static assembly facade `hio`.
8. Benchmarking set: `hio_bench` (cross-runtime benchmarking).

## Upotreba i sučelja

Podjela zadataka i evolucija arhitekture pogledajte u [issue](https://atomgit.com/net3/hio/tree/main/issue). Naziv paketa fasade je `hio_runtime`, a naziv biblioteke je `hio`.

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
