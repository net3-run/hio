# hio

Runtime asinkrone krye-platformë, një fshajë për bërthorë, me kujtesë të ulët, i projektuar veçanërisht për motorë të ruajtjes dhe transmetim rrjeti me shumë rrugë.

Çdo bërthorë ekzekutimi ekzekuton veçmas unazën private të ngjarjeve dhe pishin e kujtesës; shtegu i nxehtë eliminon operimet atomike dhe rivalizimin e bllokimeve, dhe pas zhdukjes së kulmeve me konkurrencë të lartë rikthen automatikisht kujtesën fizike bosh te sistemi operacional.

## Karakteristika kryesore

- Ndarja e një bërëse: krye detyre me numërim me zhvendje 56 bajte, unazë gati fiksë 2 KB bashkuar me listë varëse mbipopullimi intruzive, rreth kohë i hierarkizuar me bitmaps 4 KB, memoria e rezident për një bërës nën 64 KB, zero instruksione atomike në shtegun e nxeftë.
- Rikthim elastik i faqeve fizike: tabelë slotesh me bitmap dy-shkallor për faqe mikro prej 4 KB, me kufi të poshtëm monoton gjenerimi për të parandaluar goditjet e gabuara; pish bufere me përputhje faqeje në pesë nivele që rikthen automatikisht kujtesën fizike sipas nivelit rrëshqitës; kujtesa në gjendjen e përdoruesit nën 13 MB për 100 mijë lidhje bosh.
- Drejtuesi nativ për të gjitha platformat: Linux në bërthamat moderne (5.1+) përdor si parazgjedhje `io_uring` dhe ruan shkarkimin në bërthamë, ndërsa në bërthama më të vjetra ose kontejnerë të kufizuar kthehet automatikisht te `epoll`; mund të specifikohet me `RuntimeBuilder::backend` / `Backend` ose `HIO_LINUX_BACKEND`, ndërsa backend-i aktual mund të kërkohet përmes `Runtime::backend()`; macOS përshtat nivelet e shërbimit për bërthamat e mëdha dhe të vogla, si dhe indikacionet për bajtet e ngjarjeve; Windows integron kontrollet e gjallërisë me zero bajte dhe unazën I/O pa thread-e. Çdo platformë paketohet veçmas dhe kompilohet në izolim.
- Optimizim adaptiv sipas platformës: gjatë ndërtimit zbulon regjimin e konsumit të ulët, kuotat e CPU-së në cgroup dhe nyjen lokale NUMA; kalon automatikisht në pritje me ndërprerje, shmang thread-et e anketimit të bërthamës dhe alokon radhët unazore në nyjen lokale; thread-et bllokuese kalohen në regjim të reduktuar sipas platformës (nivel shërbimi në sfond në macOS, EcoQoS në Windows, kufizim në grupin e bërthamave efikase në energji në Linux) dhe mund të mbishkruhen me `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Sllicatë funksionalitetesh ortogonale: baza rrjetit, transmetimi rrjedhës, datagrame, soketa të domainit lokal, lexim-shkrim skedarësh, zgjidhje emrash domaini, transmetim i koduar dhe kërkesa hiperteksti janë të shkëputura nga njëra-tjetra; aktivizim veçorish sipas nevojës, zero kosto kompilimi për modulet e paaktivizuara.
- Kirë e pastër e pronësisë: i gjithë stacku bazuar në kirën e pronësisë dhe modelin zero-copy me dritare të menaxhuara; rrjedhat e koduara përdorin enkriptim/dekriptim në vend pa buferë dyfishtë dhe mbështesin shkarkim në bërthorë; motori i kërkesave përdor kyçe faqeje inline dhe skanim vektor me gjerësi fjalësh.

## Vlerësimi i performancës

Krahasim në të njëjtën makinë me `tokio`, `smol`, `compio`, `monoio` si dhe me librari të ndryshme kanalesh, radhitash dhe buferesh byte-ash, në 11 makina reale, duke përfshirë Linux (x86_64, aarch64), macOS dhe Windows, me gjithsej 100 skena të krahasueshme.

Raporti gjeometrik mesatar i nxitimit në krahasim me konkurentin më të mirë (më i madh se 1 do të thotë se hio është më shpejt):

| Platforma | Numri i makinave | Raporti i nxitimit |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Primitives e sinkronizimit, e analiza e emrave të domeneve, sinjalet, timerat dhe derivimi i detyrave dominojnë qartë; echi i paketeve të vogla të rrjetit dhe tabelat e vendeve janë ende në prapësi, ndryshimet dhe hapjet për përmirësim janë të regjistruara në [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Përmbledhja sipas kategorive, krahasimi skenë për skenë dhe detajet për çdo makine shihen në [raporti i vlerësimi](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Struktura e shtresave të paketeve

Projekti përmban 31 anëtarë të hapësirës së punës: gjashtë shtresat dhe shtresa bazë POSIX kanë gjithsej 30 crate thelbësore, ndërsa `hio_bench` është një paketë shtesë vlerësimi ndërmjet runtime-ve.

1. Shtresa e kontratave: `hio_trait` (protokolli i zbërthimit të buffer-ave, topologjia e hardverit, zgjimet ndërmjet bërthamave dhe tiparet ortogonale të drejtuesit).
2. Shtresa e themelit: `hio_slab` (listë e lidhur intruzive dhe tabelë slot-esh për mikrofaqe), `hio_buf` (zbërthim me pointer-a të papërpunuar, buffer-a me slice joatomike, pishina kujtese në pesë nivele dhe kombinues të përgjithshëm për rrjedha), `hio_queue` (unazë kujtese e përbashkët pa bllokime ndërmjet proceseve, tabelë slot-esh me seqlock dhe sinkronizim me pritje në adresë).
3. Shtresa bazë POSIX: `hio_posix` (mbështjellës POSIX i përbashkët nga backend-et e Linux dhe macOS), `hio_linux_sys` (primitive sistemi të përbashkëta nga dy ciklet e ngjarjeve në Linux), `hio_fsblock` (motor bllokues për skedarë), `hio_reactor` (motor gatishmërie i përbashkët nga dy ciklet e ngjarjeve POSIX).
4. Shtresa e backend-eve: `hio_uring` (lidhje direkte pa mbështjellës me unazën `io_uring`), `hio_linux` (përshtatje automatike e `io_uring` dhe `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend-i për teste kaotike deterministe tërësisht në kujtesë `hio_mock` dhe backend-i bare-metal `hio_bare`.
5. Shtresa e planifikimit: `hio_exec` (cikel ngjarjesh me një bërthamë dhe pishinë bllokimi me nisje sipas kërkesës), `hio_sync` (primitive sinkronizimi inline në stek me zero alokime në heap), `hio_mesh` (rrjet kanalësh ndërmjet bërthamave me alokim të dembel sipas kërkesës), `hio_chan` (kanale bllokuese dhe asinkrone pa bllokime).
6. Shtresa e domenit: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` dhe `hio_req`.
7. Shtresa e fasadës: `hio_macro` (makro procedurale vetëm me bibliotekën standarde dhe me zero varësi) dhe fasada e nivelit të lartë për asamblim statik `hio`.
8. Paketa e vlerësimit: `hio_bench` (vlerësim benchmark ndërmjet runtime-ve).

## Përdorimi dhe ndërfaqet

Ndarja e detyrave dhe evolucioni i arkitekturës shihen në [issue](https://atomgit.com/net3/hio/tree/main/issue). Emri i paketës së portës është `hio_runtime`, emri i librarisë është `hio`.

Façadat aktivon vetëm `macro` si parazgjedhje; shembja me bërthomë të vetme më poshtë kërkon aktivizim të veçorisë `req` (që sjell implicitisht `tcp`, `dns`, `tls`, `fs`), shembja me shumë bërthomë kërkon aktivizim të `tcp`.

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

Shembull dëgjimi simetrik me shumë bërthora (zero kosto koletesh midis-bërthorash):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Lidh dhe ripërdor adresën e dëgjimit
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Pritje te dritarja e menaxhuar, pastaj shkruaje prapa me zero-copy pa ndryshime
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
