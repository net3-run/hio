# hio

Platvormideülene, iga tuuma kohta ühe lõimega ja väikese mälukasutusega asünkroonne käituskeskkond, mis on loodud spetsiaalselt salvestusmootorite ja mitmeteelise võrguandmeedastuse jaoks

Iga teostustuma töötab iseseisvalt oma sündmustsükli ja mälupulgiga; kuumadel teedel puuduvad aatomoperaatsioonid ja lukkude konkurents ning pärast kõrge paralleelkuse tipu möödaminekut tagastatakse vaba füüsiline mälu automaatselt operatsioonisüsteemile.

## Peaomadused

- Ühekärine ajastus: 56 baidi nihkeväärtusega loenduri ülesandepea, 2 KB fikseeritud valmisolekurõngas invasiivse ülevooluliistiga, 4 KB bitimaagiga hierarhiline ajaratas; ühekärine püsiv mälukasutus alla 64 KB, kuumal teel nulli atomiinstruktsiooni.
- Füüsikaliste lehtede paindlik tagasipööramine: 4 KB mikrolehe kahekihilise bitikaardiga paigutused ja moneotoonne põlvkonna alumine piir valesõlmituse vältimiseks; viie astme lehejoondatud puhverpulk tagastab füüsikalist mälku automaatselt libiseva veepiiri alusel; 100 000 vabaühende korral kasutajaosa mälu jääb alla 13 MB.
- Natiivne kõigi platvormide draiver: Linux kasutab kaasaegsetes tuumades (5.1+) vaikimisi `io_uring`-i ning säilitab tuuma offloadi; vanades tuumades või piiratud konteinerites lülitub automaatselt `epoll`-ile. Tagust saab määrata `RuntimeBuilder::backend` / `Backend` või `HIO_LINUX_BACKEND` abil ning tegelikku tagust pärida `Runtime::backend()` kaudu; macOS kohandab jõudlus- ja energiatõhusustuumade teenuseastmed ning sündmuste baitihinde; Windows ühendab nullbaitide elukontrolli ja niideta sisend-väljundirõngad. Iga platvorm on eraldatud pakku ja kompileeritakse eraldi.
- Platvormile kohanduv optimeerimine: kompileerimisel tuvastatakse madala energiatarbega režiim, cgroupi CPU kvoot ja NUMA kohalik sõlm; lülitatakse automaatselt katkeootusele, vältitakse tuuma polling niidud ning jagatakse tsüklilisi jadasid kohalikus sõlmes; blokeerivad niidud langetatakse platvormi järgi (macOS taustteenuse aste, Windows EcoQoS, Linux piiratud energiatõhusate tuumade hulka), katmist võimaldavad `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` ja `HIO_NO_NUMA_LOCAL`.
- Ortogonaalsed funktsioonilõigud: võrgualus, vooluvormiline ülekande, datagrammid, lokaalsed sōketti, failide lugemine-kirjutamine, domeeni lahendus, krüpteeritud ülekanded ja hüpertekstipäringud on omavahel lahutatud; funktsioonid lülitatakse sisse vajadusel, kasutamata moodulitele jääb kompileerimiskulu nulli.
- Puhas omanduslaenutus: terve stack toetub omanduslaenutamisele ja haldatud akna nullkopeerimise mudelile; krüpteeritud voogud kasutavad kahe puhvrita kohapealset krüpteerimist-dekrüpteerimist ja toetavad tuumalaaditust; päringumootor kasutab sisestatud saidivõtmeid ja sõnapikkuse vektoriskannet.

## Jõudluse hindamine

Võrdlus `tokio`-ga, `smol`-iga, `compio`-ga, `monoio`-ga ning erinevate kanalite, järgede ja baasbufeeri raamatukogudega 11 reaalsel seadmel, hõlmades Linuxi (x86_64, aarch64), macOS-i ja Windowsi, kokku 100 võrreldavat stsenaariumi.

Geomeetriline keskmiline kiiruse parandus parima konkurendiga võrreldes (suurem kui 1 tähendab, et hio on kiirem):

| Platform | Seadmete arv | Kiiruse parandus |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Sünkronisatsiooni primaadid, domeeninime lahutamine, signaalid, timerid ja ülesannete tuletamine on selgelt ees; võrgu väikeste pakettide ehol vastus ja slotitabelid jäävad tagasi, vahepruud ja parandusmeetmed on toodud [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Kategooriate kokkuvõte, stsenaarium ka stsenaariumile võrdlus ja seadme ka seadmele üksikasjad leiab [hindamisaruannust](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Kihtiline pakkide struktuur

Projekt sisaldab 31 tööruumi liiget: kuue kihiga ja POSIX baaskihiga kokku 30 põhikristi ning lisaks runtime'idevaheline hindamiskomplekt `hio_bench`.

1. Lepingukiht: `hio_trait` (puhvride dekompositsiooniprotokoll, riistvaratopoloogia, tuumadevaheline ärkamine ja ortogonaalsed draiveritraidud).
2. Baaskiht: `hio_slab` (sissetungiline ühendnimekiri ja mikrolehe kohatabel), `hio_buf` (paljase näidaja dekompositsioon, mitteatomaarne lõikepuhver, viieastmeline mälupool ja üldised voolukomponendid), `hio_queue` (protsessidevaheline lukuta jagatud mäluring, järjestusluku kohatabel ja aadressootmise sünkronisatsioon).
3. POSIX baaskiht: `hio_posix` (Linuxi ja macOSi tagustele jagatud POSIX kapseldus), `hio_linux_sys` (kahe Linuxi sündmustsükli jagatud süsteemiprimitiivid), `hio_fsblock` (blokeeriv failimootor), `hio_reactor` (kahe POSIX sündmustsükli jagatud valmiduse mootor).
4. Tagaskiht: `hio_uring` (nullkapseldusega otseühendus `io_uring`-rõngasse), `hio_linux` (`io_uring`i ja `epoll`i automaatne kohandamine), `hio_epoll`, `hio_mac`, `hio_win`, puhtalt mälus deterministlik kaosproovi tagas `hio_mock` ja paljasmasina tagas `hio_bare`.
5. Kuulutuskii: `hio_exec` (ühetuumaline sündmustsükl ja laisalt käivituv blokeerivate niitude pool), `hio_sync` (stackis sisseehitatud nullheapi sünkronisatsiooniprimitiivid), `hio_mesh` (vajadusel laisalt eraldatav tuumadevaheliste kanalite võrk), `hio_chan` (blokeerivad ja asünkroonsed lukutud kanalid).
6. Valdkonna kiht: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` ja `hio_req`.
7. Faasadikiht: `hio_macro` (puhtalt standardkirjastiku põhine, nullsõltuvustega protseduraalne makro) ja tippetase statiline paigutusfaasad `hio`.
8. Hindamiskomplekt: `hio_bench` (runtime'idevaheline baashinnang).

## Kasutamine ja liidesed

Ülesannete jaotamine ja arhitektuuri areng on toodud [issue](https://atomgit.com/net3/hio/tree/main/issue). Väravapakku pakunimi on `hio_runtime` ja raamatukonna nimi on `hio`。

Faasid lubab vaikimisi ainult `macro`; all toodud ühetuumaline näide nõuab `req` omaduse lubamist (mis kaasa toob `tcp`, `dns`, `tls`, `fs`), mituetuumaline näide nõuab `tcp` lubamist.

Ühetumaline minimaalne ajurakenduse näide:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Loon klient ja alusta HTTPS päringut, loe täielik vastuse keha
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Sümmeetriline mitmekerne kuulamisnäide (null tuumadevaheliste järjekordade kulu):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Seota ja taanda kasuta kuulamisaadressi
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Hosti akna vastuvõtt, seejärel nullkoopiga originaalse andme tagasikiri
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
