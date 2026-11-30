# hio

Rhedfa amhos ardduol sy'n un ffaith ar y craidd, amres isel, wedi'i dylunio ar gyfer rhwyddi storio a thransmisiwn rhwydwaith llwybr aml.

Mae pob craidd gweithredu yn rhedeg cylch digwyddiadau a phwmp amres preifat yn annibynnol, mae'r llwybr poeth yn dileu gweithrediadau atomig a gwrthdaro clwydau, ac yn awtomatig yn dychwelyd amres ffisigol wag i'r system weithredol ar ôl i donnau cydamserol uchel foddi.

## Nodweddion craidd

- Uned-dalchadu sengl: pen tasg gyda chyfrif golygiad 56 beit, cylch parod sefydlog 2 KB gyda rhestr gollwng ymddisgynol, olwyn amser haenog 4 KB â map bitiau, atgof presennol uned-dalchadu is na 64 KB, llwybr poeth heb unrhyw gorchymyn atomig.
- Adiladdu tudalennau ffisigol hyblyg: tabl slef map bit ddwy lefel ar gyfer tudalennau micro o 4 KB gyda cheo isaf genhedigaeth yn codi'n ddiweddol i atal darparu gwall, mae pwmp bfffrud ailiniad tudalennau pum graddfa yn dychwelyd amres ffisigol yn awtomatig yn ôl marc dŵr llithro, amres modd defnyddiwr o dan 13 MB ar gyfer deg mil o gysylltiadau wag.
- Gyrrwr brodorol ar bob platfform: mae Linux, ar gnewyllyn modern (5.1+), yn defnyddio `io_uring` yn ddiofyn ac yn cadw dadlwytho cnewyllyn; ar gnewyllyn hŷn neu mewn cynwysyddion cyfyngedig mae'n cwympo'n ôl yn awtomatig i `epoll`, gellir ei nodi gyda `RuntimeBuilder::backend` / `Backend` neu `HIO_LINUX_BACKEND`, ac ymholir am y gwir gefnyn trwy `Runtime::backend()`; mae macOS yn addasu lefelau gwasanaeth craidd mawr/bach ac awgrymiadau beit digwyddiad; mae Windows yn cyfuno profi byw beit-sero â chylchfa mewnbwn/allbwn heb edafau. Mae pob platfform yn cael ei becynnu ar wahân ac yn ei gwblhau ar wahân.
- Tiwneiddio ymaddasol i'r platfform: yn ystod y gwaith adeiladu, canfyddir pŵer isel, cwota CPU cgroup a nodau lleol NUMA, a newidir yn awtomatig i aros am dorcyr, osgoi edafau arolygu cnewyllyn, a dosrannu ciwiau cylch ar nodau lleol; mae edafau blocio yn diraddio yn ôl platfform (lefel gwasanaeth cefndir macOS, EcoQoS Windows, cyfyngu Linux i set o gnewyll effeithlonrwydd ynni), gellir eu golysgu gyda `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Torriadau cydraddol gallu: sylfaen rhwydwaith, trosglwyddiad strffnol, datagramau, cysylltiadau dolen lleol, darllen/ysgrifennu ffeiliau, datrys enwau parth, trosglwyddiad amgueddig a chais hyp-testun yn bwerus gennw, nodweddion yn gallu eu gweithgynu ar ofyniad, dim cost cyfuno ar gyfer modwledd heb eu gweithgynu.
- Gwrandal perthynas pur: yr haen cyfan yn seiliedig ar fodel gwrandal perthynas a phwmp bfffrud gweithredol sero, mae strffnau amgueddig yn defnyddio amgueddu/dad-amgueddu mewn lle heb bfffrud dwbl ac yn cefnogi gollwng craidd, mae peiriant cais yn defnyddio allweddion safle mewn-llinell a sganio fector lled-geir.

## Adnabod Perfformiad

Cymhariaeth ar yr un fasnach â `tokio`, `smol`, `compio`, `monoio` a llyfrau cymrydion, cyfresi a buffeir byd ar 11 fasnach go iawn, gan gwrdd Linux (x86_64, aarch64), macOS a Windows, gyda 100 senario cymharol.

Cyfradd cyflymiad cymedr geometrig yn gymharol â'r gystadlebydd gorau (mae mwy na 1 yn golygu bod hio yn gyflymach):

| Platform | Nifer y Gwestai | Cyfradd Cyflymiad |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Mae perthnau cydosod, datrys enwau rhwydwaith, signalau, timeri a genedigaeth tasgau yn arwain yn amlwg; mae echo phecynnau bach rhwydwaith a thablau slotiau dal yn ôl, gyda'r gwahaniaethau a'r eitemau gwella wedi'u cofnodo yn [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Gwelir crynhoi dosbarthiad, cymhariaeth senario wrth senario a manylion fesul gwestai yn [adroddiad perfformiad](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Cynllun pecynnau haenog

Mae'r peirianwaith yn cynnwys 31 aelod gweithle: chwe haen a haen sylfaen POSIX gyda chyfanswm o 30 craidd-crate, ynghyd â'r pecyn gwerthuso traws-runtime `hio_bench`.

1. Haen cytundeb: `hio_trait` (protocol dadansoddi byffer, topoleg caledwedd, deffroad traws-graidd a nodweddion gyrrwr orthogonal).
2. Haen sylfaen: `hio_slab` (rhestr gysylltiedig ymwthiol a thabl slot microdudalen), `hio_buf` (dadansoddi pwyntydd noeth, byffer toriad annatomaidd, pŵl cof pum lefel a chyfuniadau ffrwd cyffredinol), `hio_queue` (cylch cof a rannir heb glo traws-broses, tabl slot clo dilyniant a chysoni aros ar gyfeiriad).
3. Haen sylfaen POSIX: `hio_posix` (lapio POSIX a rennir gan gefnau Linux a macOS), `hio_linux_sys` (cynsailfoned system a rennir gan ddau ddolen ddigwyddiad Linux), `hio_fsblock` (injan ffeil flocio), `hio_reactor` (injan parodrwydd a rennir gan ddau ddolen ddigwyddiad POSIX).
4. Haen cefn: `hio_uring` (cysylltiad uniongyrchol â chylch `io_uring` heb lapio), `hio_linux` (ymaddasu awtomatig rhwng `io_uring` ac `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, cefn prawf anhrefn penderfyniadol cof-pur `hio_mock` a chefn noeth `hio_bare`.
5. Haen amserlennu: `hio_exec` (dolen ddigwyddiad un-graidd a phŵl blocio sy'n cychwyn yn ddiog), `hio_sync` (cynsailfoned cysoni â chofnod mewnlin ar y pentwr heb ddynamu ar y pentwr), `hio_mesh` (grid sianeli traws-graidd a ddyrennir yn ddiog yn ôl y galw), `hio_chan` (sianeli blocio ac async heb glo).
6. Haen parth: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` a `hio_req`.
7. Haen ffasad: `hio_macro` (macro gweithdrefnol pur llyfrgell safonol heb ddibyniaethau) a'r ffasad cydosod statig lefel uchaf `hio`.
8. Cyfres werthuso: `hio_bench` (gwerthuso meincnod traws-runtime).

## Defnydd a rhyngwyneb

Rhannu tasgau a esblygiad y golyddfa: gweler [issue](https://atomgit.com/net3/hio/tree/main/issue). Mae enw pecyn Menmianbao yn `hio`, ac mae enw'r llyfrgell yn `hio`.

Mae'r fasad yn galluogloi dim ond `macro` yn ddiofyn; mae'r enghraifft un craidd isod yn angenrhaid i `req` arall (yn cyflwyno'n awtomatig `tcp`, `dns`, `tls`, `fs`); mae'r enghraifft lluosog craidd yn angenrhaid i `tcp`.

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

Enghraiftr strwyngwyliad cymesur craidd lluosog (dim cost dorym craidd am dorym):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Rhwymo ac ailddefnyddio cyfeiriad gwrando
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Derbyn drwy ffenestr gofrestru, yna ysgrifennu'n ôl ar y cyfaint heb gopi
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
