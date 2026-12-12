# hio

Runtime asinkrone krye-platformë, një fshajë për bërthorë, me kujtesë të ulët, i projektuar veçanërisht për motorë të ruajtjes dhe transmetim rrjeti me shumë rrugë.

Çdo bërthorë ekzekutimi ekzekuton veçmas unazën private të ngjarjeve dhe pishin e kujtesës; shtegu i nxehtë eliminon operimet atomike dhe rivalizimin e bllokimeve, dhe pas zhdukjes së kulmeve me konkurrencë të lartë rikthen automatikisht kujtesën fizike bosh te sistemi operacional.

## Vlerësimi i performancës

Kompilim nativ në 11 pajisje reale, i krahasuar në të njëjtën makinë me `tokio`, `smol`, `compio`, `monoio` dhe të gjitha llojet e kanaleve, radhave dhe librarisë së buftimeve të byte-ve; mbulon Linux (x86_64, aarch64), macOS dhe Windows, me gjithsej 103 skena të krahasueshme. Përqilja gjeometrike mesatare e nxitimit për të gjitha skenat është ×1.4 (më e madhe se 1 do të thotë se hio është më e shpejtë):

| Platforma | Numri i makinave | Mesatarja gjeometrike e ngritjes |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Pranimet e sinkronizimit (×6.6), zblerjedhja e emrave të fushave (×4.4), kohësoret (×3.8), sinjalet (×3) dhe derivimi i detyrave (×2.6) janë në krye; kanalet, rrjetat dhe klientët e kërkesave kanë arritur bazën (×1); vetëm tabela e slloqeve (×0.7) mbetet në fund. Elementët e përmirësimit janë regjistruar në [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Përmbledhjet e klasifikuara, krahasimet skenë-për-skenë dhe detajet makinë-për-makinë shihen në [raporti i vlerësimit](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md)。

## Karakteristika kryesore

- Ndarja e një bërëse: krye detyre me numërim me zhvendje 56 bajte, unazë gati fiksë 2 KB bashkuar me listë varëse mbipopullimi intruzive, rreth kohë i hierarkizuar me bitmaps 4 KB, memoria e rezident për një bërës nën 64 KB, zero instruksione atomike në shtegun e nxeftë.
- Rikthimi elastik i faqeve fizike: tabela e slloqeve me bitmaps dy-katshtresë për faqet mikro 4 KB, e kombinuar me `PagedGenSlab` me diskriminant zero dhe kufi të poshtëm monotone të gjenerimit për të parandaluar goditje të gabuara; rezervuari i faqeve të renditura me pesë nivele rikthen automatikisht memorien fizike sipas nivelit rrëzues; e kombinuar me modulit `idle` të `hio_tcp`, në Linux 20,000 lidhje TCP bosh kanë vetëm 15 bajte stapi për lidhje (311.2 KiB stapi total, shih [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) dhe [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Drejtuesi nativ për të gjitha platformat: Linux në bërthamat moderne (5.1+) përdor si parazgjedhje `io_uring` dhe ruan shkarkimin në bërthamë, ndërsa në bërthama më të vjetra ose kontejnerë të kufizuar kthehet automatikisht te `epoll`; mund të specifikohet me `RuntimeBuilder::backend` / `Backend` ose `HIO_LINUX_BACKEND`, ndërsa backend-i aktual mund të kërkohet përmes `Runtime::backend()`; macOS përshtat nivelet e shërbimit për bërthamat e mëdha dhe të vogla, si dhe indikacionet për bajtet e ngjarjeve; Windows integron kontrollet e gjallërisë me zero bajte dhe unazën I/O pa thread-e. Çdo platformë paketohet veçmas dhe kompilohet në izolim.
- Optimizim adaptiv sipas platformës: gjatë ndërtimit zbulon regjimin e konsumit të ulët, kuotat e CPU-së në cgroup dhe nyjen lokale NUMA; kalon automatikisht në pritje me ndërprerje, shmang thread-et e anketimit të bërthamës dhe alokon radhët unazore në nyjen lokale; thread-et bllokuese kalohen në regjim të reduktuar sipas platformës (nivel shërbimi në sfond në macOS, EcoQoS në Windows, kufizim në grupin e bërthamave efikase në energji në Linux) dhe mund të mbishkruhen me `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Sllicatë funksionalitetesh ortogonale: baza rrjetit, transmetimi rrjedhës, datagrame, soketa të domainit lokal, lexim-shkrim skedarësh, zgjidhje emrash domaini, transmetim i koduar dhe kërkesa hiperteksti janë të shkëputura nga njëra-tjetra; aktivizim veçorish sipas nevojës, zero kosto kompilimi për modulet e paaktivizuara.
- Kirë e pastër e pronësisë: i gjithë stacku bazuar në kirën e pronësisë dhe modelin zero-copy me dritare të menaxhuara; rrjedhat e koduara përdorin enkriptim/dekriptim në vend pa buferë dyfishtë dhe mbështesin shkarkim në bërthorë; motori i kërkesave përdor kyçe faqeje inline dhe skanim vektor me gjerësi fjalësh.

## Struktura e shtresave të paketeve

Hapësira e punës stratifikohet sipas drejtimit të varësisë: kontratat, baza, themeli POSIX, backendet, shpërndarja, domeni dhe protokollet, aplikacionet, fasada, plus suite vlerësimi ndër-runtim. Çdo shtresë varhet vetëm nga shtresa nën; anëtaret mund të publikohen pavarësisht.

1. Shtresa e kontratave: `hio_trait` (protokolli i zbërthimit të buffer-ave, topologjia e hardverit, zgjimet ndërmjet bërthamave dhe tiparet ortogonale të drejtuesit).
2. Shtresa e themelit: `hio_slab` (listë e lidhur intruzive dhe tabelë slot-esh për mikrofaqe), `hio_buf` (zbërthim me pointer-a të papërpunuar, buffer-a me slice joatomike, pishina kujtese në pesë nivele dhe kombinues të përgjithshëm për rrjedha), `hio_queue` (unazë kujtese e përbashkët pa bllokime ndërmjet proceseve, tabelë slot-esh me seqlock dhe sinkronizim me pritje në adresë).
3. Shtresa bazë POSIX: `hio_posix` (mbështjella POSIX e përbashkët nga backendet Linux dhe macOS), `hio_linux_sys` (primitive sisteme të përbashkëta nga dy cilet e ngjarjeve Linux), `hio_fsblock` (motor bllokues i skedarëve, që gjeneron transferimet e shoferëve të skedarëve me `fs_driver_impl!`), `hio_reactor` (motori i gatishmërisë i përbashkët nga dy cilet e ngjarjeve POSIX, që gjeneron transferimet e shoferëve të soketeve me `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` dhe `uds_driver_impl!`).
4. Shtresa e backendeve: `hio_uring` (lidhje direkte pa mbështjellje me unazën `io_uring`, pritësit multi-shot ndajnë automatin e gjendjeve `multishot`), `hio_linux` (përshtatje automatike mes `io_uring` dhe `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backendi i testave të kaosit përcaktues me memorie të pastër `hio_mock` dhe backendi bare-metal `hio_bare`. Soketë dhe shoferët e skedarëve për `hio_epoll` dhe `hio_mac` gjenerohen nga makrot e shtresës bazë; ruhen vetëm cili i ngjarjeve, dorezat publike dhe thirrjet sisteme të platformës.
5. Shtresa e planifikimit: `hio_exec` (cikel ngjarjesh me një bërthamë dhe pishinë bllokimi me nisje sipas kërkesës), `hio_sync` (primitive sinkronizimi inline në stek me zero alokime në heap), `hio_mesh` (rrjet kanalësh ndërmjet bërthamave me alokim të dembel sipas kërkesës), `hio_chan` (kanale bllokuese dhe asinkrone pa bllokime).
6. Fusha dhe shtresat e protokolleve: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` dhe `hio_req`, si edhe `hio_http_base` e përbashkët për klientin dhe serverin (gramatika e përbashkët e fushave për HTTP/1.1, HTTP/2 dhe HTTP/3, Huffman dhe numrat e plotë me parashtesa), `hio_h2` (HPACK, kodimi dhe dekodimi i kuadrove sipas RFC 9113 dhe porta e transmetimit me breza për një bërthamë) dhe `hio_http1` (skanimi me SIMD i byte-ve të kontrollit, tabela e token-eve sipas RFC 9110, ndarja e rreshtave të fushave, dritarja e leximit paraprak dhe dekodimi i chunked).
7. Shtresa e aplikacionit: `hio_srv` (serverë për HTTP/1.1, HTTP/2 dhe HTTP/3), `hio_srv_mw` (middleware i përgjithshëm HTTP: IP i besueshëm klienti, CORS, kufizimi i madhësisë së trupit të kërkesës dhe kohëzgjatja e kërkesës), `hio_restart` (dorëzim i dëgjimit pa ndërprerje dhe shpërndarje e trafikut me eBPF), `hio_quic` (transmetim QUIC), `hio_quic_dcid` (struktura e ID-së së lidhjes destinuese QUIC, e përbashkët midis stivës në hapësirën e përdoruesit dhe rindërtimit të rrugëtimit me eBPF), `hio_h3` (HTTP/3 dhe QPACK), `hio_api_core` (bërthamë RPC icode me një kokë), `hio_api_cookie` (middleware dhe nxjerrës për Cookie-t e pajisjes), `hio_api_captcha` (nxjerrës i kredencialeve për ripërpjekjen e CAPTCHA-s), `hio_api_gen` (skanim API pa makro dhe gjenerim kodi), `hio_cert` (kashë dinamike certifikatash për një kokë) dhe `hio_cert_trait` (kontratë ngarkimi certifikatash).
8. Shtresa e fasadës: `hio_macro` (makro procedurale pa asnjë varësi, vetëm me bibliotekën standarde) dhe fasada statike e mbledhjes me nivel të lartë `hio` (emri i paketës dhe i bibliotekës janë të dyja `hio`; simbolet e brendshme të optimizimit dhe lidhjes mbyllen me `#[doc(hidden)]`).
9. Suita e vlerësimit: `hio_bench` (bazat e performancës ndërrunues) dhe `hio_bench_mem` (prova e memorisë së lidhjeve push në proces të izoluar).

## Përdorimi dhe ndërfaqet

Ndarja e detyrave dhe evolucioni i arkitekturës, shih [issue](https://atomgit.com/net3/hio/tree/main/issue). Emri i paketës së portës është `hio`, emri i bibliotekës është `hio`.

Fasada aktivizon me parazgjedhje `macro`, `epoll` dhe `uring`; shembulli me një kokë më poshtë kërkon aktivizimin e veçorisë `req` (që çakërton në mënyrë implicite `tcp`, `dns`, `tls`, `fs`), ndërsa shembulli me shumë koka kërkon aktivizimin e `tcp`.

Ndërfaqja zbulon gjithashtu tabelën e përgjithshme të vendeve `hio::slab`, gramatikën e formatit të linjës dhe kodimin/dekodimin e `hio::http`, si dhe backend-in përcaktues për testime `hio::mock`; zbatimet dhe testet e protokolleve mund të ripërdoren drejtpërdrejt, pa u lidhur drejtpërdrejt me paketat e shtresave të poshtme.

Shembull minimal ekzekutimi me një bërthorë:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Krijo klientin dhe nis kërkesë HTTPS, lexo trupin e plotë të përgjigjes
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Interfaca të përshtatshme

Fasadja `hio::tcp` shton funksione të reja të bazuara në bërthamën aktuale, duke u liruar nga krijimi manual i `NetCore`:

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

- `listen` / `listen_reused`: lidh adresën e dëgjeses në bërthamën aktuale të runtime-it; e dyta aktivizon përdorimin e përsëritur të adresave.
- `connect`: lidhje me adresë numerike.
- `connect_host` (kërkon veçorinë `dns`): lidhje e drejtë me literal IP; emrat e domain-it zgjidhen me ndërthurje A/AAAA dhe për çdo adresë zhvillohet garë e shkallëzuar; familja e dështuar ose adresa e vdekur humb vetëm një pjesë të vogël të një RTT.
- `hio::current_resolver` / `hio::try_current_resolver`: Marrja e zgjidhësit brenda thread-it të kokës aktuale.

Interfaca të përshtatshme për buffer-et dhe anën e skedarëve:

- `hio::buf::ReadRentExt::append(buf)`: lexon direkt në kapacitetin e mbetur të `Vec` dhe zgjat gjatësinë; kur kapaciteti i mbetur është zero, kthen `Ok(0)`, pa krijuar alokime të mesme.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: shkruarja me lokalizim ndryshon në marrës të përbashkët; sërpara dërgon me zhvendosje të eksplicite, shkruarjet për intervale që nuk kryqëzohen mund të jenë njëkohësisht në rrugë.

Shembull dëgjimi simetrik me shumë bërthora (zero kosto koletesh midis-bërthorash):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Lidh dhe ripërdor adresën e dëgjimit
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Marrje me dritare të menaxhuar, pastaj shkrim prapa siç ishte (`write` përshtat zero-copy automatikisht sipas madhësisë së ngarkesës)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
