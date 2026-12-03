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

Primitivat sinkronizimi（×6.6）, rezolimi i emrave domain（×4.4）, kohëmatësit（×3.8）, sinjalet（×3）dhe derivimi i detyrave（×2.6）kryesojnë; kanale, rrjetet dhe klienti i kërkesave kanë barazuar bazën（×1）; vetëm tabela e slloqeve（×0.7）mbetet ende në prapë. Përmirësimet janë të regjistruara në [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Përmbledhja e klasifikuar, krahasimi skenë për skenë dhe detajet sipas njësisë shikojini në [raportin e vlerësimit](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Karakteristika kryesore

- Ndarja e një bërëse: krye detyre me numërim me zhvendje 56 bajte, unazë gati fiksë 2 KB bashkuar me listë varëse mbipopullimi intruzive, rreth kohë i hierarkizuar me bitmaps 4 KB, memoria e rezident për një bërës nën 64 KB, zero instruksione atomike në shtegun e nxeftë.
- Reklanimi i elastic i faqeve fizike: tabela me slot me dy shtresa bitmap për mikrofaqe 4 KB me diskriminent zero `PagedGenSlab` dhe kufiri i poshtë i monoton i brezave parandalon goditjet e gabuara; rezervuari i buferëve të përputhur me faqe në pesë nivele kthen automatikisht memorien fizike sipas nivelit të rrëshqitjes; me crate-in e pavarur `hio_idle`, në Linux, 20.000 lidhje TCP push përdorin vetëm 15 bajta heap për çdo lidhje (311.2 KiB heap total, shiko detajet në [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) dhe [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Drejtuesi nativ për të gjitha platformat: Linux në bërthamat moderne (5.1+) përdor si parazgjedhje `io_uring` dhe ruan shkarkimin në bërthamë, ndërsa në bërthama më të vjetra ose kontejnerë të kufizuar kthehet automatikisht te `epoll`; mund të specifikohet me `RuntimeBuilder::backend` / `Backend` ose `HIO_LINUX_BACKEND`, ndërsa backend-i aktual mund të kërkohet përmes `Runtime::backend()`; macOS përshtat nivelet e shërbimit për bërthamat e mëdha dhe të vogla, si dhe indikacionet për bajtet e ngjarjeve; Windows integron kontrollet e gjallërisë me zero bajte dhe unazën I/O pa thread-e. Çdo platformë paketohet veçmas dhe kompilohet në izolim.
- Optimizim adaptiv sipas platformës: gjatë ndërtimit zbulon regjimin e konsumit të ulët, kuotat e CPU-së në cgroup dhe nyjen lokale NUMA; kalon automatikisht në pritje me ndërprerje, shmang thread-et e anketimit të bërthamës dhe alokon radhët unazore në nyjen lokale; thread-et bllokuese kalohen në regjim të reduktuar sipas platformës (nivel shërbimi në sfond në macOS, EcoQoS në Windows, kufizim në grupin e bërthamave efikase në energji në Linux) dhe mund të mbishkruhen me `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Sllicatë funksionalitetesh ortogonale: baza rrjetit, transmetimi rrjedhës, datagrame, soketa të domainit lokal, lexim-shkrim skedarësh, zgjidhje emrash domaini, transmetim i koduar dhe kërkesa hiperteksti janë të shkëputura nga njëra-tjetra; aktivizim veçorish sipas nevojës, zero kosto kompilimi për modulet e paaktivizuara.
- Kirë e pastër e pronësisë: i gjithë stacku bazuar në kirën e pronësisë dhe modelin zero-copy me dritare të menaxhuara; rrjedhat e koduara përdorin enkriptim/dekriptim në vend pa buferë dyfishtë dhe mbështesin shkarkim në bërthorë; motori i kërkesave përdor kyçe faqeje inline dhe skanim vektor me gjerësi fjalësh.

## Struktura e shtresave të paketeve

Projekti përmban 33 anëtarë të workspace: 30 crate-bazë të ndarë në shtatë grupe (kontratë, bazë, bazat POSIX, backend, orquestrim, sferë dhe facadë), plus suita e vlerësimit ndërrunues `hio_bench`, baza e pavarur e krahasimit të memorive push `hio_bench_mem` dhe paketa e përshtatjes Ctrl+C `hio_ctrl_c`.

1. Shtresa e kontratave: `hio_trait` (protokolli i zbërthimit të buffer-ave, topologjia e hardverit, zgjimet ndërmjet bërthamave dhe tiparet ortogonale të drejtuesit).
2. Shtresa e themelit: `hio_slab` (listë e lidhur intruzive dhe tabelë slot-esh për mikrofaqe), `hio_buf` (zbërthim me pointer-a të papërpunuar, buffer-a me slice joatomike, pishina kujtese në pesë nivele dhe kombinues të përgjithshëm për rrjedha), `hio_queue` (unazë kujtese e përbashkët pa bllokime ndërmjet proceseve, tabelë slot-esh me seqlock dhe sinkronizim me pritje në adresë).
3. Shtresa bazë POSIX: `hio_posix` (mbështjella POSIX e përbashkët nga backendet Linux dhe macOS), `hio_linux_sys` (primitive sisteme të përbashkëta nga dy cilet e ngjarjeve Linux), `hio_fsblock` (motor bllokues i skedarëve, që gjeneron transferimet e shoferëve të skedarëve me `fs_driver_impl!`), `hio_reactor` (motori i gatishmërisë i përbashkët nga dy cilet e ngjarjeve POSIX, që gjeneron transferimet e shoferëve të soketeve me `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` dhe `uds_driver_impl!`).
4. Shtresa e backendeve: `hio_uring` (lidhje direkte pa mbështjellje me unazën `io_uring`, pritësit multi-shot ndajnë automatin e gjendjeve `multishot`), `hio_linux` (përshtatje automatike mes `io_uring` dhe `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backendi i testave të kaosit përcaktues me memorie të pastër `hio_mock` dhe backendi bare-metal `hio_bare`. Soketë dhe shoferët e skedarëve për `hio_epoll` dhe `hio_mac` gjenerohen nga makrot e shtresës bazë; ruhen vetëm cili i ngjarjeve, dorezat publike dhe thirrjet sisteme të platformës.
5. Shtresa e planifikimit: `hio_exec` (cikel ngjarjesh me një bërthamë dhe pishinë bllokimi me nisje sipas kërkesës), `hio_sync` (primitive sinkronizimi inline në stek me zero alokime në heap), `hio_mesh` (rrjet kanalësh ndërmjet bërthamave me alokim të dembel sipas kërkesës), `hio_chan` (kanale bllokuese dhe asinkrone pa bllokime).
6. Sfera: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` dhe `hio_req`.
7. Facada: `hio_macro` (makro procekual me zero varësi nga libraria standarde) dhe facada e mblidhjes statike e nivelit të lartë `hio` (emri i paketas dhe emri i librit janë të njëjtë `hio`, simbolet e brendshme të rregullimit dhe lidhjeve mbyllen me `#[doc(hidden)]`, veçoria `idle-poll` ruhet vetëm në këtë nivel facada).
8. Shtresa e përshtatjes: `hio_ctrl_c` (latch-i i polling-ut `Ctrl+C` mbi fasadën, varet nga veçoria `signal` e `hio`).
9. Suita e vlerësimit: `hio_bench` (bazat e performancës ndërrunues) dhe `hio_bench_mem` (prova e memorisë së lidhjeve push në proces të izoluar).

## Përdorimi dhe ndërfaqet

Ndarja e detyrave dhe evolucioni i arkitekturës, shih [issue](https://atomgit.com/net3/hio/tree/main/issue). Emri i paketës së portës është `hio`, emri i bibliotekës është `hio`.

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

### Interface e re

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
- `connect_host`: lidhje direkte me literal IP; emrat e domeneve zgjidhen me ndërthurje A/AAAA dhe çdo adresë garon me fillim të shkallëzuar; familja e dëmtuar ose adresa e vdekur humbet vetëm një copë të një RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: merr zgjidhësin brenda-skeedash të bërthamës aktuale.

Nga ana e buferëve dhe skedarëve shtohen dy interfaqe të reja:

- `hio::buf::ReadRentExt::append(buf)`: lexon direkt në kapacitetin e mbetur të `Vec` dhe zgjat gjatësinë; kur kapaciteti i mbetur është zero, kthen `Ok(0)`, pa krijuar alokime të mesme.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: shkruarja me lokalizim ndryshon në marrës të përbashkët; sërpara dërgon me zhvendosje të eksplicite, shkruarjet për intervale që nuk kryqëzohen mund të jenë njëkohësisht në rrugë.

Për poll-in e `Ctrl+C` / `SIGTERM` shikoni craten e pavarur [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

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
