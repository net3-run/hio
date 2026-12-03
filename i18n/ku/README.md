# hio

Rûniştineke asînkron a bînavxanê kêm, li ser her çekerekê tenê-yeke, ji bo pir-platforman; bi taybetî ji bo motorên depokirinê û veguhastina tora gelek-rêyan ve hatî sêwirandin.

Her çekerek ji bo çalakiyê bi serê xwe çerxa bûyeran a xweş û koma bînavxanê dimeşîne; li ser rêyên germ operasyonên atomî û pêşengiya qûflan jê dike, û piştî wê demê ku lêdana zûra hevparîyê bilind kêm bibe, bînavxana fîzîkî ya vala bi serxweyî bide pergalê xebatê.

## Nirxandina Lezgînî

Bi 11 amûrên rast ên derxistina bingehîn, li heman pergalan wek `tokio`, `smol`, `compio`, `monoio` û pîgehanên kanal, rêz û bufferî bayan hatiye berhevkirin; li Linux (x86_64, aarch64), macOS û Windows ve e, bi tevahî 103 senaryoyên berhevdarî hene. Rêjeya bilezîna navînî geometîkî ya hemû senaryo ×1.4 e (ji 1 mezin tê wateya ku hio zûtir e):

| Platform | Hejmarê amûran | Rêjeya lezbûna navînê geometrîk |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Primitive-yên heman-dem (×6.6), çareserkirina navê dînamîk (×4.4), demxer (×3.8), sînyal (×3) û jidayîtkirina kar (×2.6) li pêş in; kanal, tor û karmendê daxwaz gihîştî bingeh (×1) ne; tenê tabloya cih (×0.7) hîn li paş mayî ye. Xalên başkirin li [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) tomar kirî ne. Komkirina bi komele, berawirdkirina bi her senaryo û hûrgilîya perwerdî li [rapora nirxandinê](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md) tê dîtin.

## Taybetmendiyên sereke

- Rêxistina kok-yekî: serê karê hejmartina veqetandî 56 bayt, xeleka amadebûna sabît 2 KB bi lîsteya zêdeyî ya derbasîner, çerxa dema perçe-perçeyî ya bit-mapa 4 KB, bîrara nîşimandî ya kok-yekî jêr 64 KB, di rêya germ de sifir emirên atomî.
- Vegerandina elastîk a rûberên fîzîkî: tabloya qutan a bîtmapa du-qat ji bo rûberên mîkro yên 4 KB bi `PagedGenSlab` a dîskrîmatîfa sifirî re, bi sînorê jêrînî yê monoton a nifşan ve ji bo pêşîlêgirtina lêkdana şaş; kûla bufirê ya rastkirina-li-gorî-rûberan a pênc-stûyî bi asta avê ya goş ve bînderê fîzîkî bi xweber vedigerîne; bi hevkariya crate a serbixwe `hio_idle` re, li ser Linux 20,000 girêdanên TCP yên bêkar her girêdan tenê 15 bayta kûpî digire (311.2 KiB bîndera kûpî ya giştî, ji bo hûrkirinên bêtir [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) û [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) binêrin).
- Ajokarên xwerû yên hemî platforman: Linux li ser kernelên nûjen (5.1+) bi awayê xweser `io_uring` bikar tîne û offloada kernelê diparêze, li ser kernelên kevn an konteynerên sînorkirî bi awayê otomatîk vedigere `epoll`; dikare bi `RuntimeBuilder::backend` / `Backend` an `HIO_LINUX_BACKEND` were diyarkirin û backend-a rastîn bi `Runtime::backend()` were lêpirsîn; macOS xwe bi astên karûbarê yên korên mezin û biçûk û tebîrên baytan ên bûyeran re adapte dike; Windows probên zindîbûnê yên sifir-bayt û ringên I/O yên bê-thread digel hev dike. Ji bo her platformê pakêtên serbixwe tên çêkirin û berhevkirin bi awayê veqetandî tê pêkanîn.
- Optimîzasyona xwe-adaptîf a platformê: Di dema avakirinê de moda hêza kêm, kotaya CPU ya cgroup û node-a herêmî ya NUMA tên tespîtkirin, bi awayê otomatîk diguheze bo bendewariya interrupt, ji threadên polling ên kernelê dûr dike û queueyên ring li node-a herêmî dabeş dike; asta threadên astengker li gor platformê tê nizmkirin (li macOS asta karûbarê ya paşxane, li Windows EcoQoS, li Linux tên sînorkirin bo kompleksa korên karîgeriyê); van sazkarî dikarin bi `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` werin guhertin.
- Qelandina qadên serbixwe: bingeha tor, veguhastina herikîn, danagram, soksitên qada cihê, xwendin-şûniya pelan, çareserkirina navê dîmenê, veguhastina şifredar û daxwazên hîper-teksî hevûdu veqetandî ne; taybetmendiyên li gorî hewcedariyê dest pêkin, modûlên ne-destpêkirî bêtirîna kompîlasyonê sifir e.
- Kirya xwedîbûnê ya saf: hemû-stêrk li ser modela kirya xwedîbûnê û pencereya qebareyî ya bê-kopyayê ye; herikên şifredar şifredan-şifrevedan li cihê xwe ya bê-du-bufer bikar tînin û piştgiriyê barkirina ji navgînê didin, motorê daxwazan mîlakên navînî yên cihê û skana vektorê bi firehiya peyv bikar tînin.

## Avahiya baskên qatî

Pêkanî 33 endamên workspace dihewîne: 30 crate yên sereke di 7 koman de hatine dabeşkirin — peyman, bingeh, bingeha POSIX, paşperde, rêzkirin, qad û rû — bi alî ve koma nirxandina nav-rûniştinan `hio_bench`, benchmark a serbixwe ya berawirdkirina bînderê bêkar `hio_bench_mem` û pakeya adaptasyona Ctrl+C `hio_ctrl_c`.

1. Qata peymanê: `hio_trait` (protokola veqetandina bufferê, topolojiya hardware, hişyarkirina di navbera koran de û traitên ajokar ên ortogonal).
2. Qata bingehê: `hio_slab` (lîsteyên zincîrî yên intruzîf û tabloyên slot ên rûpelên mîkro), `hio_buf` (vekîşandina pointerên xav, bufferên slice yên ne-atomîk, hewzên bîra pênc-ast û kombînatorên stream ên gelemperî), `hio_queue` (ringên bîra hevpar a bê-kilît a di navbera procesan de, tabloyên slot ên seqlock û senkronîzasyona bendewariya li ser navnîşanê).
3. Bingeha POSIX: `hio_posix` (pêçana POSIX a ku paşxanên Linux û macOS tevgir dike), `hio_linux_sys` (prînsîbên sîstemê ku du lingavên bûyerên Linux tevgir dike), `hio_fsblock` (motorê dosyayên astengker, bi `fs_driver_impl!` veguherîna driverê dosyayê çêdike), `hio_reactor` (motorê amadebûnê ku du lingavên bûyerên POSIX tevgir dike, bi `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` û `uds_driver_impl!` veguherîna driverên soketê çêdike).
4. Paşxan: `hio_uring` (bê pêçan, rasterast bi xvega `io_uring` ve girêdayî, çavdêrên pir-shot `multishot` makîneya rewşê tevgir dike), `hio_linux` (xişkbûna xwerû ya `io_uring` û `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, paşxana testê koseyê ya diyarker û tenê-bîr `hio_mock` û paşxana bare-metal `hio_bare`. Driverên soket û dosyayên `hio_epoll` û `hio_mac` bi makroyên bingehê tên çêkirin, tenê lingava bûyeran, desteka vekirî û bîranînên sîstema platformê dimînin.
5. Qata plankirinê: `hio_exec` (çeva bûyeran a yek-kor û hewza astengker a bi destpêkirina lazy), `hio_sync` (primitîvên senkronîzasyonê yên inline di stackê de û bê dabeşkirina heap), `hio_mesh` (tora kanalên di navbera koran de bi dabeşkirina lazy li gor hewcedariyê), `hio_chan` (kanalên astengker û async ên bê-kilît).
6. Qad: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` û `hio_req`.
7. Rû (facade): `hio_macro` (makroya prosedurek a saf-standart, bê carneyek) û rûya sereke ya komkirina statîk a `hio` (navê pakeyê û navê kûtîxaneyê her du jî `hio` ne, nîşaneyên tûnînkirinê û girêdanê yên navxweyî bi `#[doc(hidden)]` hatine girtin, taybetmendiya `idle-poll` tenê li vê rûyê (facade) maye).
8. Qata adaptekirinê: `hio_ctrl_c`（qulfa pollingê ya `Ctrl+C` li ser façadeyê, ku bi taybetmendiya `signal` ya `hio` ve girêdayî ye）。
9. Komkerên nirxandinê: `hio_bench` (benchmark a performansa nav-rûniştinan) û `hio_bench_mem` (îsbaata bînderê girêdanên bêkar di pêvajoya veqetandî de).

## Bikaranîn û Rûyên Dervayî

Li ser dabeşkirina karan û pêşveçûna arşîtecture, li [issue](https://atomgit.com/net3/hio/tree/main/issue) binêrin. Navê paka deriyê `hio` ye, navê kûrtexneyê jî `hio` ye.

Bi destpêyî tenê `macro` tê çalakirin; mînakî tenê-komputerê jêra divê taybetmendiya `req` were çalakkirin (bi xweber `tcp`, `dns`, `tls`, `fs` dihîne), mînakî pir-komputerê jêra divê `tcp` were çalakkirin.

Mînak a herî hêsan a çalakiyê bi çekerekê:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Klîentê çêbike û daxwaza HTTPS bike, gorûna bersivê bi tevahî bixwîne
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Rûniştimanê Nû

Fasadê `hio::tcp` fonksiyonên hêsanî yên li ser bingeha navendê ya niha zêde dike, ji afirandina destî ya `NetCore` derbas dibe:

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

- `listen` / `listen_reused`: navê guhdarîkarê li ser navendê runtîma niha girêdide, ya duyemîn rewîstûna navê çalak dike.
- `connect`: girêdana navê hejmarî.
- `connect_host`: navê IP rasterast tê girêdan; navê qadê bi rêya A/AAAA ya nîv-bi-nîv tê xwendin û ji bo her navê pêşbaziyek li dû hev dike, famîla xerîb an navê mirî tenê beşeke RTT-ek winda dike.
- `hio::dns::current_resolver` / `try_current_resolver`: resolver-a di nav hêla navendê ya niha de digire.

Alîya buffer û dosya du rûberên nû zêde dike:

- `hio::buf::ReadRentExt::append(buf)`: rasterast li qebareya mayî ya `Vec` dixwîne û dirêjahiyê fireh dike, dema qebareya vala sifir be `Ok(0)` vedigere, qewandina navberîn çênake.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: nivîsina li cihê diyarkirî wekî wergirê hevpar guherand, paşxane bi veguhastina diyarkirî nû dike, nivîsina navberên ji hev cuda dikarin bi hev re li ser rêyê bin.

`Ctrl+C` / `SIGTERM` lêgerîna dem-ber-dem li crate-a serbixwe [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) tê dîtin.

Mînak a guharkirina simetrîk a pir-çekerekî (bêtirîna rêzika çekerekên din sifir):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Adresa guhdarê veqetîne û dîsa bikar bîne
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Wergirtina ji bîrê ya pencereyê, paşê bê-kopî wek xwe ji nû ve binivîse
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
