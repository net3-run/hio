# hio

Platvormideülene, iga tuuma kohta ühe lõimega ja väikese mälukasutusega asünkroonne käituskeskkond, mis on loodud spetsiaalselt salvestusmootorite ja mitmeteelise võrguandmeedastuse jaoks

Iga teostustuma töötab iseseisvalt oma sündmustsükli ja mälupulgiga; kuumadel teedel puuduvad aatomoperaatsioonid ja lukkude konkurents ning pärast kõrge paralleelkuse tipu möödaminekut tagastatakse vaba füüsiline mälu automaatselt operatsioonisüsteemile.

## Jõudluse hindamine

11 füüsilist seadet, natiivne kompileerimine; võrdlus samal masinal `tokio`, `smol`, `compio`, `monoio` ja erinevate kanalite, järjekordade ning baasbufferi teekondadega. Katte ulatus hõlmab Linuxit (x86_64, aarch64), macOS-i ja Windowsit, kokku 103 võrreldavat stsenaariumi. Kõigi stsenaariumite geomeetriline keskmine kiirendustegur on ×1.4 (suurem kui 1 tähendab, et hio on kiirem):

| Platvorm | Masinate arv | Geomeetriline keskmine kiirenemustegur |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Sünkroniseerimisprimitiivid (×6.6), domeeninimede lahendamine (×4.4), taimerid (×3.8), signaalid (×3) ja ülesannete tuletamine (×2.6) on eesotsas; kanalid, võrgustik ja päringukliendid on baasjoone (×1) saavutanud, ainult pesade tabel (×0.7) jääb maha. Paranduste kirjed on loetletud [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Klassifitseeritud kokkuvõte, stseenipõhine võrdlus ja üksikasjad iga komponenti kohta on toodud [hinnanguaruandes](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Peaomadused

- Ühekärine ajastus: 56 baidi nihkeväärtusega loenduri ülesandepea, 2 KB fikseeritud valmisolekurõngas invasiivse ülevooluliistiga, 4 KB bitimaagiga hierarhiline ajaratas; ühekärine püsiv mälukasutus alla 64 KB, kuumal teel nulli atomiinstruktsiooni.
- Füüsiliste lehekülgede paindlik taaskasutus: 4-KB mikrolehekülgede kaheastmeline bitumaskiga pesade tabel koos null-diskriminaatoriga `PagedGenSlab` ja monotoonse generatsioonialusega, et vältida ekslikke tabamusi; viie tasemega leheküljejoondusega puhverpall tagastab füüsilist mälu automaatselt libiseva veetaseme järgi; koos `hio_tcp` mooduliga `idle` hõivab Linuxis 20 000 tühja TCP-ühenduse puhul igaühenduse heap vaid 15 baiti (kokku 311,2 KiB heap-mälu; üksikasjalikult [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) ja [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Natiivne kõigi platvormide draiver: Linux kasutab kaasaegsetes tuumades (5.1+) vaikimisi `io_uring`-i ning säilitab tuuma offloadi; vanades tuumades või piiratud konteinerites lülitub automaatselt `epoll`-ile. Tagust saab määrata `RuntimeBuilder::backend` / `Backend` või `HIO_LINUX_BACKEND` abil ning tegelikku tagust pärida `Runtime::backend()` kaudu; macOS kohandab jõudlus- ja energiatõhusustuumade teenuseastmed ning sündmuste baitihinde; Windows ühendab nullbaitide elukontrolli ja niideta sisend-väljundirõngad. Iga platvorm on eraldatud pakku ja kompileeritakse eraldi.
- Platvormile kohanduv optimeerimine: kompileerimisel tuvastatakse madala energiatarbega režiim, cgroupi CPU kvoot ja NUMA kohalik sõlm; lülitatakse automaatselt katkeootusele, vältitakse tuuma polling niidud ning jagatakse tsüklilisi jadasid kohalikus sõlmes; blokeerivad niidud langetatakse platvormi järgi (macOS taustteenuse aste, Windows EcoQoS, Linux piiratud energiatõhusate tuumade hulka), katmist võimaldavad `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` ja `HIO_NO_NUMA_LOCAL`.
- Ortogonaalsed funktsioonilõigud: võrgualus, vooluvormiline ülekande, datagrammid, lokaalsed sōketti, failide lugemine-kirjutamine, domeeni lahendus, krüpteeritud ülekanded ja hüpertekstipäringud on omavahel lahutatud; funktsioonid lülitatakse sisse vajadusel, kasutamata moodulitele jääb kompileerimiskulu nulli.
- Puhas omanduslaenutus: terve stack toetub omanduslaenutamisele ja haldatud akna nullkopeerimise mudelile; krüpteeritud voogud kasutavad kahe puhvrita kohapealset krüpteerimist-dekrüpteerimist ja toetavad tuumalaaditust; päringumootor kasutab sisestatud saidivõtmeid ja sõnapikkuse vektoriskannet.

## Kihtiline pakkide struktuur

Tööruum on sõltuvussuuna järgi kihistatud: leping, alus, POSIX-i põhi, tagaosa, planeerimine, domeen ja protokollid, rakendus ning veebileht; lisaks on olemas kaarendiülene testimiskomplekt. Iga kiht sõltub ainult alumisest kihist ning liikmed saavad iseseisvalt avaldada.

1. Lepingukiht: `hio_trait` (puhvride dekompositsiooniprotokoll, riistvaratopoloogia, tuumadevaheline ärkamine ja ortogonaalsed draiveritraidud).
2. Baaskiht: `hio_slab` (sissetungiline ühendnimekiri ja mikrolehe kohatabel), `hio_buf` (paljase näidaja dekompositsioon, mitteatomaarne lõikepuhver, viieastmeline mälupool ja üldised voolukomponendid), `hio_queue` (protsessidevaheline lukuta jagatud mäluring, järjestusluku kohatabel ja aadressootmise sünkronisatsioon).
3. POSIX aluskiht: `hio_posix` (POSIX käitlus, mida jagavad Linuxi ja macOSi tagamised), `hio_linux_sys` (süsteemiprimitiivid, mida jagavad kaks Linuxi sündmuslööki), `hio_fsblock` (blokeeriv failimootor; failijuhiste suunamine tekib `fs_driver_impl!` kaudu), `hio_reactor` (valmisolekumootor, mida jagavad kaks POSIX sündmuslööki; pistikujuhiste suunamine tekib `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` ja `uds_driver_impl!` kaudu).
4. Tagamiskihid: `hio_uring` (null käitlus, otse ühendus `io_uring`tsükliga; mitme laskude ooteaja jagamiseks kasutatakse ühist `multishot` staatmasinat), `hio_linux` (automaatne kohandamine `io_uring`i ja `epoll`i vahel), `hio_epoll`, `hio_mac`, `hio_win`, puhtalt mälus toimiv deterministlik kaosekatsetamine `hio_mock` ja paljastatud tagamine `hio_bare`. `hio_epoll`i ja `hio_mac`i pistikud ja failijuhid on aluskihi makrosüsteemiga genereeritud, allesjäänud on ainult sündmuslöögi, avalikud käepidemed ja platvormisüsteemikõned.
5. Kuulutuskii: `hio_exec` (ühetuumaline sündmustsükl ja laisalt käivituv blokeerivate niitude pool), `hio_sync` (stackis sisseehitatud nullheapi sünkronisatsiooniprimitiivid), `hio_mesh` (vajadusel laisalt eraldatav tuumadevaheliste kanalite võrk), `hio_chan` (blokeerivad ja asünkroonsed lukutud kanalid).
6. Alad ja protokollitase: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` ja `hio_req`, samuti kliendi ja serveri ühine `hio_http_base` (HTTP/1.1, HTTP/2 ja HTTP/3 ühised väljade grammatika, Huffman ning eesliitega täisarvud), `hio_h2` (HPACK, RFC 9113 raamide kodeerimine ja dekodeerimine ning ühetuumaline generatsiooni levitamisvärav) ja `hio_http1` (SIMD juhtbaitide skaneerimine, RFC 9110 tokenite tabel, väljeridade lõhkumine, eelnejakaaken ja chunked-dekodeerimine).
7. Rakenduskiht: `hio_srv` (HTTP/1.1, HTTP/2 ja HTTP/3 server), `hio_srv_mw` (üldine HTTP-vahetarkvara: usaldusväärse kliendi IP, CORS, päringukeha suuruse piirang ja päringu kestus), `hio_restart` (katkestusteta kuulamise üleandmine ja eBPF suunamine), `hio_quic` (QUIC ülekanne), `hio_quic_dcid` (QUIC sihtühenduse ID paigutus, mida jagavad kasutajamoodi hunnik ja eBPF taaskäivitussuunamine), `hio_h3` (HTTP/3 ja QPACK), `hio_api_core` (ühetuumaline icode RPC-tuum), `hio_api_cookie` (seadme Cookie-vahetarkvara ja -tõmme), `hio_api_captcha` (kontrollkoodi taaskatse tõendite tõmme), `hio_api_gen` (null-makro API-skaneerimine ja koodi genereerimine), `hio_cert` (ühetuumaline dünaamiline sertifikaadipuhver) ja `hio_cert_trait` (sertifikaadi laadimisleping).
8. Veebilehekiht: `hio_macro` (puhtalt standardraamatukogust sõltumatu protseduuriline makro) ning ülemise taseme staatiline kokkupanekuvärav `hio` (paketi- ja raamatukogunimeks on mõlemad `hio`; sisemised täpsustused ja ühendussümbolid on varjatud `#[doc(hidden)]` abil).
9. Hinnangukomplekt: `hio_bench` (runtime'i läbiv jõudluspõhine) ja `hio_bench_mem` (isoleeritud protsessi vaba ühenduste mälu tõend).

## Kasutamine ja liidesed

Ülesannete jaotus ja arhitektuuri areng – vaata [issue](https://atomgit.com/net3/hio/tree/main/issue). Facaadi paketi nimi on `hio`, teeku nimi on `hio`.

Veebilehel on vaikimisi lubatud `macro`, `epoll` ja `uring`; allpool olevad ühetuumalised näited nõuavad `req` funktsiooni lubamist (mis toob kaasa `tcp`, `dns`, `tls` ja `fs`), mitmetuumalised näited aga `tcp` lubamist.

Liides avaldab lisaks `hio::slab` üldotstarbelise slotitabeli, `hio::http` jooneformaadi grammatika ja kodeerimise/dekodeerimise ning `hio::mock` deterministliku testimisbackendi; protokollirakendused ja testid on otse taaskasutatavad, ilma alumise taseme pakettidega otseühendust loomata.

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

### Mugavad liidesed

`hio::tcp` faasadis lisati mugavad funktsioonid, mis põhinevad kehtival runtime tuumal, ilma et peaks käsitsi looma `NetCore`-i:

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

- `listen` / `listen_reused`: seob kuulamisadressi kehtiva runtime tuuma; teine lubab aadressi taaskasutamise.
- `connect`: ühendus numbrilise aadressiga.
- `connect_host` (vajab `dns` funktsiooni): otseühendus IP-kirjandiga; domeeninimi lahendatakse A/AAAA järgi vaheldumisi ning iga aadressiga võisteldakse ajaliselt hajutatult, nii et kehv perekond või surnud aadress kaotab vaid ühe RTT väikese osa.
- `hio::current_resolver` / `hio::try_current_resolver`: saadakse praeguse tuuma lõimesisene lahendaja.

Puhvri- ja failipoolsed mugavad liidesed:

- `hio::buf::ReadRentExt::append(buf)`: loeb otse `Vec`-i jäänud mahtuvusse ja laiendab pikkust; kui vaba mahtuvus on null, tagastab `Ok(0)`, ilma vahealuse loomata.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: asukohastatud kirjutamine muudetud jagatud vastuvõtjaks, tagakülg kinnitab selgest nihkega; mitme mittesummuarse vahemiku kirjutised võivad olla samaaegselt käigus.

Sümmeetriline mitmekerne kuulamisnäide (null tuumadevaheliste järjekordade kulu):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Seota ja taanda kasuta kuulamisaadressi
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Majutatud akna vastuvõtt, seejärel algupärase kujuga tagasikirjutamine (`write` kohandab nullkopeerimist koormuse suuruse järgi)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
