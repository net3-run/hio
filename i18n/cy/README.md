# hio

Rhedfa amhos ardduol sy'n un ffaith ar y craidd, amres isel, wedi'i dylunio ar gyfer rhwyddi storio a thransmisiwn rhwydwaith llwybr aml.

Mae pob craidd gweithredu yn rhedeg cylch digwyddiadau a phwmp amres preifat yn annibynnol, mae'r llwybr poeth yn dileu gweithrediadau atomig a gwrthdaro clwydau, ac yn awtomatig yn dychwelyd amres ffisigol wag i'r system weithredol ar ôl i donnau cydamserol uchel foddi.

## Adnabod Perfformiad

11 dyfais go wedi'u codi'n brodorol, wedi'u cymhariaf ar yr un ddynais gyda `tokio`, `smol`, `compio`, `monoio` a llyfrgelloedd sianelau, cerddedion a bwyfferi bythyn amrywiol, gan gynnwys Linux (x86_64, aarch64), macOS a Windows, gydag 103 senario gymharadwy i gyd. Mae cyfartaledd geofedrig cyflymiad ar draws yr holl senarios yn ×1.4 (mae gwerth uwch na 1 yn golygu bod hio yn gyflymach):

| Platfform | Nifer y peiriannau | Cymedr geometrig y gymhareb cyflymu |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Mae prifimiau cydamseru (×6.6), dadansoddi enwau parth (×4.4), timeriau (×3.8), signalau (×3) a deilliad tasgau (×2.6) ar y blaen; mae sianeli, rhwydweithiau a chleintiau gofynion wedi cyrraedd y meincnod (×1), a dim ond y tabl slotiau (×0.7) sydd ar y cefn. Mae eitemau gwella wedi'u cofnodi yn [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Gweler [adroddiad gwerthuso](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md) am grynhoi dros gategorïau, cymhariaethau pob senario a manylion pob peiriant.

## Nodweddion craidd

- Uned-dalchadu sengl: pen tasg gyda chyfrif golygiad 56 beit, cylch parod sefydlog 2 KB gyda rhestr gollwng ymddisgynol, olwyn amser haenog 4 KB â map bitiau, atgof presennol uned-dalchadu is na 64 KB, llwybr poeth heb unrhyw gorchymyn atomig.
- Ailgyllido tudalennau ffisegol hyblyg: mae tabl slotiau bitmap ddwy haen ar gyfer micro-dudalennau 4 KB yn cydweithio â `PagedGenSlab` heb synwys, gan ddefnyddio isafswm cenedlaethol monotonig i atal cyd-fyndion anghywir; mae pool byffer cysoni tudalennau pum lefel yn dychwelyd cof ffisegol yn awtomatig yn ôl lefel llifol. Gyda modiwl `idle` `hio_tcp`, mae pob un o 20,000 cysylltiad TCP gwag ar Linux yn meddiannu dim ond 15 bait ar y heap (311.2 KiB o gof heap cyfan; gweler [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) a [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) am fanylion).
- Gyrrwr brodorol ar bob platfform: mae Linux, ar gnewyllyn modern (5.1+), yn defnyddio `io_uring` yn ddiofyn ac yn cadw dadlwytho cnewyllyn; ar gnewyllyn hŷn neu mewn cynwysyddion cyfyngedig mae'n cwympo'n ôl yn awtomatig i `epoll`, gellir ei nodi gyda `RuntimeBuilder::backend` / `Backend` neu `HIO_LINUX_BACKEND`, ac ymholir am y gwir gefnyn trwy `Runtime::backend()`; mae macOS yn addasu lefelau gwasanaeth craidd mawr/bach ac awgrymiadau beit digwyddiad; mae Windows yn cyfuno profi byw beit-sero â chylchfa mewnbwn/allbwn heb edafau. Mae pob platfform yn cael ei becynnu ar wahân ac yn ei gwblhau ar wahân.
- Tiwneiddio ymaddasol i'r platfform: yn ystod y gwaith adeiladu, canfyddir pŵer isel, cwota CPU cgroup a nodau lleol NUMA, a newidir yn awtomatig i aros am dorcyr, osgoi edafau arolygu cnewyllyn, a dosrannu ciwiau cylch ar nodau lleol; mae edafau blocio yn diraddio yn ôl platfform (lefel gwasanaeth cefndir macOS, EcoQoS Windows, cyfyngu Linux i set o gnewyll effeithlonrwydd ynni), gellir eu golysgu gyda `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Torriadau cydraddol gallu: sylfaen rhwydwaith, trosglwyddiad strffnol, datagramau, cysylltiadau dolen lleol, darllen/ysgrifennu ffeiliau, datrys enwau parth, trosglwyddiad amgueddig a chais hyp-testun yn bwerus gennw, nodweddion yn gallu eu gweithgynu ar ofyniad, dim cost cyfuno ar gyfer modwledd heb eu gweithgynu.
- Gwrandal perthynas pur: yr haen cyfan yn seiliedig ar fodel gwrandal perthynas a phwmp bfffrud gweithredol sero, mae strffnau amgueddig yn defnyddio amgueddu/dad-amgueddu mewn lle heb bfffrud dwbl ac yn cefnogi gollwng craidd, mae peiriant cais yn defnyddio allweddion safle mewn-llinell a sganio fector lled-geir.

## Cynllun pecynnau haenog

Rhannir y gweithle yn haenau yn ôl cyfeiriad y dibyniaeth: contract, sylfaen, sylfeini POSIX, cefndir, amserlennu, parthau a phrotocolau, cymhwysiadau a ffasâd; mae hefyd set gwerthuso ar draws amserleni. Mae pob haen yn dibynnu ar yr haen islaw yn unig, a gall aelodau gael eu rhyddhau'n annibynnol.

1. Haen cytundeb: `hio_trait` (protocol dadansoddi byffer, topoleg caledwedd, deffroad traws-graidd a nodweddion gyrrwr orthogonal).
2. Haen sylfaen: `hio_slab` (rhestr gysylltiedig ymwthiol a thabl slot microdudalen), `hio_buf` (dadansoddi pwyntydd noeth, byffer toriad annatomaidd, pŵl cof pum lefel a chyfuniadau ffrwd cyffredinol), `hio_queue` (cylch cof a rannir heb glo traws-broses, tabl slot clo dilyniant a chysoni aros ar gyfeiriad).
3. Haen seilwaith POSIX: `hio_posix` (amlen POSIX a rennir gan gefnfeydd Linux a macOS), `hio_linux_sys` (primitifau system a rennir gan y ddwy ddolen ddigwyddiadau Linux), `hio_fsblock` (peiriant ffeiliau sy'n blocio, sy'n defnyddio `fs_driver_impl!` i gynhyrchu anfon ymlaen ar gyfer gyrrwyr ffeiliau), `hio_reactor` (peiriant parodrwydd a rennir gan y ddwy ddolen ddigwyddiadau POSIX, sy'n defnyddio `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` ac `uds_driver_impl!` i gynhyrchu anfon ymlaen ar gyfer gyrrwyr socedi).
4. Haen y cefnfeydd: `hio_uring` (cysylltiad uniongyrchol â'r cylch `io_uring` heb unrhyw amlen, gydag aroswyr aml-shot yn rhannu peiriant cyflwr `multishot`), `hio_linux` (addasu awtomatig rhwng `io_uring` ac `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, cefn pen profi anrhefn pendant yn y cof yn unig `hio_mock` a chefn pen metel noeth `hio_bare`. Cynhyrchir gyrrwyr socedi a ffeiliau `hio_epoll` a `hio_mac` gan facros yr haen sylfaen, ac ni chadwir ond y dolenni digwyddiadau, y handlenni cyhoeddus a galwadau system y platfform.
5. Haen amserlennu: `hio_exec` (dolen ddigwyddiad un-graidd a phŵl blocio sy'n cychwyn yn ddiog), `hio_sync` (cynsailfoned cysoni â chofnod mewnlin ar y pentwr heb ddynamu ar y pentwr), `hio_mesh` (grid sianeli traws-graidd a ddyrennir yn ddiog yn ôl y galw), `hio_chan` (sianeli blocio ac async heb glo).
6. Parthau a haenau protocol: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` a `hio_req`, yn ogystal â `hio_http_base` a ddefnyddir ar gyfer cwsmeriaid a gweinyddwyr (gramadeg maiddau a ddefnyddir ar y cyd gan HTTP/1.1, HTTP/2 a HTTP/3, Huffman a rhifau cyntefig), `hio_h2` (HPACK, codi a dadcodio fframiau RFC 9113 a drws darlledu generig un craidd) a `hio_http1` (scaniad baytiau rheoli SIMD, tabl tocynnau RFC 9110, rhannu llinellau maiddau, ffenestr rhagddarllen a dadcodio chwymp).
7. Haen cymhwysiadau: `hio_srv` (gweinyddwyr HTTP/1.1, HTTP/2 a HTTP/3), `hio_srv_mw` (canolrwydd HTTP cyffredinol: IP cleient hyderadwy, CORS, cyfyngiad maint corff gofyniad a amser gofyniad), `hio_restart` (trosglwyddo gwrando heb darfu a rhannu drwy eBPF), `hio_quic` (trosglwyddo QUIC), `hio_quic_dcid` (lluniad ID cysylltiad targed QUIC, i'w rannu rhwng stac modd defnyddiwr a lwythwyydd ailgychwyn eBPF), `hio_h3` (HTTP/3 a QPACK), `hio_api_core` (gronfa RPC icode ungron), `hio_api_cookie` (canolrwydd a chynhyrchwr Cookie dyfeisiau), `hio_api_captcha` (tynnydd credyd ailgeisio cod cadarnhad), `hio_api_gen` (sganio API heb ffacrôs a chynhyrchu cod), `hio_cert` (cach dynamiig ungron ar gyfer tystiolaethau) a `hio_cert_trait` (contract llwytho tystiolaethau).
8. Haen ffasâd: `hio_macro` (macrôs brosesol heb ddibyniaethau, yn defnyddio'r llyfrgell safonol yn unig) a'r ffasâd gosod statig haen uchaf `hio` (mae enw'r pecyn ac enw'r llyfrgell ill dau yn `hio`; defnyddir `#[doc(hidden)]` i guddio symbolau optimeiddio mewnol a chysylltu).
9. Set adolygu: `hio_bench` (sylfaen gweithredu cross-runtime) a `hio_bench_mem` (tystiolaeth cynhes cysylltiadau gwag mewn broses ynysedig).

## Defnydd a rhyngwyneb

Rhannu tasgau a esblygiad y golyddfa: gweler [issue](https://atomgit.com/net3/hio/tree/main/issue). Mae enw pecyn Menmianbao yn `hio`, ac mae enw'r llyfrgell yn `hio`.

Mae'r ffasâd yn galluogi `macro`, `epoll` a `uring` yn ddiofyn; mae'r enghraifft ungron isod angen galluogi'r nodwedd `req` (sy'n dod â `tcp`, `dns`, `tls` a `fs` yn ymddangosiadol), tra bod yr enghraifft amlgron angen galluogi `tcp`.

Mae'r fasad hefyd yn agor `hio::slab` (tabl slotiau cyffredinol), `hio::http` (gramadeg a chodi/dadcodio fformat llinell) a `hio::mock` (cefndir profi pendant); gellir aildefnyddio gweithrediadau protocol a phrofion yn uniongyrchol heb orfod cysylltu'n uniongyrchol â phacynnau'r haen isaf.

Enghraiftr rhedeg eithaf syml craidd sengl:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Creu cleient ac anfon cais HTTPS, darllen y corff ateb cyflawn
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Rhyngwynebau cyfleus

Mae ffasad `hio::tcp` bellach yn cynnwys swyddogaethau hwylus sy'n defnyddio'r craidd cyfredol, gan osgoi'r angen i greu `NetCore` â llaw:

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

- `listen` / `listen_reused`: yn rhwymo cyfeiriad gwrando ar graidd yr amser rhedeg cyfredol; mae'r olaf yn galluogi ailddefnyddio cyfeiriadau.
- `connect`: yn cysylltu â chyfeiriad rhifol.
- `connect_host` (angen y nodwedd `dns`): cysylltu'n uniongyrchol â llythrennau IP; dadansoddi enwau parth yn gyfartal rhwng A/AAAA a rhedeg cystadleuaeth amserol ar bob cyfeiriad, fel nad yw cyfeiriad gwael neu farw'n colli ond ychydig o ddeilliad RTT.
- `hio::current_resolver` / `hio::try_current_resolver`: cael y dadansoddwr mewn gwlith ar y craidd cyfredol.

Rhyngwynebau cyfleus ar gyfer byfferi a ffeiliau:

- `hio::buf::ReadRentExt::append(buf)`: yn darllen yn uniongyrchol i gapasiti gweddilliol y `Vec` ac yn ymestyn ei hyd; pan fo'r capasiti sbâr yn sero, mae'n dychwelyd `Ok(0)`, heb unrhyw ddyraniadau canolradd.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: mae ysgrifennu safleol bellach yn defnyddio derbynnydd a rennir; mae'r ôl-ben yn cyflwyno gydag offset penodol, a gall ysgrifenniadau i sawl ystod anorgyffwrdd fod ar y gweill ar yr un pryd.

Enghraiftr strwyngwyliad cymesur craidd lluosog (dim cost dorym craidd am dorym):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Rhwymo ac ailddefnyddio cyfeiriad gwrando
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Derbyn mewn ffenestr rheoledig, yna ysgrifennu'n ôl yn wreiddiol (mae `write` yn addasu i gopi sero yn ôl maint y llwyth)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
